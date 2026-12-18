//! Plan 72, 10a.0 (decision Q1 option (a)): the local transport between the native client and the headless managed host.
//!
//! The host is the `server/` build (TerrariaServer.exe under mono), started by the client from `TRS_HOST_CMD` on a scratch
//! copy. It listens on 127.0.0.1 at `TRS_HOST_PORT` (`csharp/common/PortDiag/HostTransport.cs`). Frames are a u32
//! little-endian length and the payload:
//! - down (host to client), one per tick: the snapshot dump bytes (`terraria_rs::sim::snapshot::decode_dump`, v59).
//! - up (client to host), one per tick after the first: the 80-byte `PlayerLocalInput` (`terraria_rs::player`): the
//!   input words, the command count and four command records. The layout is the existing one; nothing is added.
//!
//! Lock-step: [`HostLink::step`] reads a snapshot, then writes the up-frame that the host reads before its next tick.
//! The host sets `SIM_INTERFACE=1` and `TRS_HOST_PORT` itself (this module sets both on the child).

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use terraria_rs::player::{PlayerLocalCommand, PlayerLocalInput, PLAYER_LOCAL_COMMAND_SLOTS};
use terraria_rs::sim::snapshot::{decode_dump, Snapshot, SNAP_VERSION};

/// The host command (program and arguments, split on whitespace; no shell). Must point at a scratch copy.
pub const ENV_HOST_CMD: &str = "TRS_HOST_CMD";
/// The loopback port the host listens on (also set on the child).
pub const ENV_HOST_PORT: &str = "TRS_HOST_PORT";
/// The down-frame header before the dump: the host's sim tick, u64 little-endian (added at 10a.1; the dump is unchanged).
pub const TICK_HEADER_BYTES: usize = 8;
/// The up-frame payload: `PlayerLocalInput` is 80 bytes.
pub const UP_PAYLOAD_BYTES: usize = 80;
/// Upper bound on one frame (a snapshot dump is well under this).
pub const MAX_FRAME_BYTES: usize = 64 << 20;
/// How long the client keeps retrying the connection (the host opens its listener at its first tick).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(120);
/// Read and write timeout on the connection, in milliseconds (the host's `TRS_HOST_TIMEOUT_MS`, same default). A host that
/// goes silent for this long is an error, not a hang.
pub const ENV_HOST_TIMEOUT: &str = "TRS_HOST_TIMEOUT_MS";
pub const DEFAULT_HOST_TIMEOUT_MS: u64 = 10_000;

/// Paths the host must never run from: the sandbox originals and the real saves (CLAUDE.md, saves and processes).
const FORBIDDEN_PATHS: [&str; 2] = ["ref-sandbox-1", ".local/share/Terraria"];

/// One decoded down-frame.
pub struct SnapshotFrame {
    /// The host's sim tick at this snapshot (the down-frame header; `Main.GameUpdateCount` at the tick's start).
    pub tick: u64,
    /// The snapshot version from the dump header (must be [`SNAP_VERSION`]).
    pub version: u32,
    /// Active entity rows (players, NPCs, projectiles, items).
    pub rows: usize,
    pub snapshot: Snapshot,
}

/// Wraps a payload in a frame: u32 little-endian length, then the payload.
pub fn encode_frame(payload: &[u8]) -> io::Result<Vec<u8>> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "frame over the size limit"));
    }
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Reads one frame. Partial reads are looped by `read_exact`; a short stream is an error.
pub fn read_frame<R: Read>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    if n > MAX_FRAME_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("frame length {n} over the limit")));
    }
    let mut payload = vec![0u8; n];
    r.read_exact(&mut payload)?;
    Ok(payload)
}

/// The 80-byte up-frame payload of `input` (the `PlayerLocalInput` layout, little-endian, no padding).
pub fn encode_up(input: &PlayerLocalInput) -> Result<Vec<u8>, String> {
    let count = input.command_count as usize;
    if count > PLAYER_LOCAL_COMMAND_SLOTS {
        return Err(format!("command_count {count} is over the {PLAYER_LOCAL_COMMAND_SLOTS} records of the channel"));
    }
    let commands = input.commands;
    let mut b = Vec::with_capacity(UP_PAYLOAD_BYTES);
    b.extend_from_slice(&input.player.to_le_bytes());
    b.extend_from_slice(&input.controls.to_le_bytes());
    b.extend_from_slice(&input.requests.to_le_bytes());
    b.push(input.light_bits);
    b.push(input.command_count);
    b.extend_from_slice(&input.reserved);
    for c in commands.iter() {
        b.extend_from_slice(&c.kind.to_le_bytes());
        b.extend_from_slice(&c.reserved.to_le_bytes());
        for v in c.ints {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    debug_assert_eq!(b.len(), UP_PAYLOAD_BYTES);
    Ok(b)
}

/// The inverse of [`encode_up`]. Rejects a wrong length or a command count over the channel's four records.
pub fn decode_up(b: &[u8]) -> Result<PlayerLocalInput, String> {
    if b.len() != UP_PAYLOAD_BYTES {
        return Err(format!("up-frame is {} bytes, want {UP_PAYLOAD_BYTES}", b.len()));
    }
    let i32_at = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let u32_at = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let count = b[13];
    if count as usize > PLAYER_LOCAL_COMMAND_SLOTS {
        return Err(format!("up-frame command count {count} is over {PLAYER_LOCAL_COMMAND_SLOTS}"));
    }
    let mut commands = [PlayerLocalCommand::default(); PLAYER_LOCAL_COMMAND_SLOTS];
    for (k, slot) in commands.iter_mut().enumerate() {
        let o = 16 + 16 * k;
        *slot = PlayerLocalCommand {
            kind: u16::from_le_bytes([b[o], b[o + 1]]),
            reserved: u16::from_le_bytes([b[o + 2], b[o + 3]]),
            ints: [i32_at(o + 4), i32_at(o + 8), i32_at(o + 12)],
        };
    }
    Ok(PlayerLocalInput {
        player: i32_at(0),
        controls: u32_at(4),
        requests: u32_at(8),
        light_bits: b[12],
        command_count: count,
        reserved: [b[14], b[15]],
        commands,
    })
}

/// Decodes one down-frame payload: the 8-byte tick header, then a snapshot dump. Rejects any version other than
/// [`SNAP_VERSION`].
pub fn decode_down(payload: &[u8]) -> Result<SnapshotFrame, String> {
    let (head, dump) = payload.split_at_checked(TICK_HEADER_BYTES).ok_or("snapshot frame shorter than its tick header")?;
    let tick = u64::from_le_bytes(head.try_into().map_err(|_| "tick header")?);
    let version_bytes = dump.get(8..12).ok_or("snapshot frame shorter than its header")?;
    let version = u32::from_le_bytes([version_bytes[0], version_bytes[1], version_bytes[2], version_bytes[3]]);
    if version != SNAP_VERSION {
        return Err(format!("snapshot version {version}, this build reads {SNAP_VERSION}"));
    }
    let mut snapshot = decode_dump(dump)?;
    // The dump's own `WorldSnap.tick` reads 0 in every v59 snapshot (10a.0 live test). The transport's header is the tick:
    // carry it in the world part, where the light list's once-per-tick check reads it (`lights.rs`).
    snapshot.world.tick = tick as u32;
    let rows = snapshot.entities.len();
    Ok(SnapshotFrame { tick, version, rows, snapshot })
}

/// Refuses a host command that names the sandbox originals or the real saves.
pub fn guard_scratch(cmd: &str) -> Result<(), String> {
    for forbidden in FORBIDDEN_PATHS {
        if cmd.contains(forbidden) {
            return Err(format!("{ENV_HOST_CMD} names {forbidden}; point it at a scratch copy"));
        }
    }
    Ok(())
}

/// A running host and its connection. Dropping it kills the host by its PID (the child handle; never by name).
pub struct HostLink {
    child: Child,
    stream: TcpStream,
    port: u16,
    frames: u64,
}

impl HostLink {
    /// Starts the host named by `TRS_HOST_CMD` on `port` and connects to it.
    pub fn spawn(port: u16) -> Result<Self, String> {
        let cmd = std::env::var(ENV_HOST_CMD).map_err(|_| format!("{ENV_HOST_CMD} is not set (the host command, on a scratch copy)"))?;
        Self::spawn_with(&cmd, port)
    }

    /// Starts `cmd` (program and arguments, split on whitespace) on `port`, then connects.
    pub fn spawn_with(cmd: &str, port: u16) -> Result<Self, String> {
        guard_scratch(cmd)?;
        let mut parts = cmd.split_whitespace();
        let program = parts.next().ok_or_else(|| format!("{ENV_HOST_CMD} is empty"))?;
        let mut child = Command::new(program)
            .args(parts)
            .env(ENV_HOST_PORT, port.to_string())
            .env("SIM_INTERFACE", "1")
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("starting {program}: {e}"))?;
        match connect(port, &mut child) {
            Ok(stream) => Ok(Self { child, stream, port, frames: 0 }),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(e)
            }
        }
    }

    /// The read and write timeout from `TRS_HOST_TIMEOUT_MS` (default 10 s).
    pub fn timeout() -> Duration {
        let ms = std::env::var(ENV_HOST_TIMEOUT).ok().and_then(|s| s.parse::<u64>().ok()).filter(|&v| v > 0).unwrap_or(DEFAULT_HOST_TIMEOUT_MS);
        Duration::from_millis(ms)
    }

    /// The error for a failed read or write. If the host has exited, its status is part of the message (it is the
    /// real cause: a host that timed out or lost the client exits with a code and a line on its stderr).
    fn host_error(&mut self, what: &str, e: &io::Error) -> String {
        let timed_out = matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock);
        match self.child.try_wait() {
            Ok(Some(status)) => format!("{what}: the host exited ({status}) after {} snapshots: {e}", self.frames),
            _ if timed_out =>format!("{what}: no reply from the host within {:?} (host still running): {e}", Self::timeout()),
            _ => format!("{what}: {e}"),
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Snapshot frames read so far.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// Reads one down-frame (the snapshot of the tick that just ended).
    pub fn read_snapshot(&mut self) -> Result<SnapshotFrame, String> {
        let payload = match read_frame(&mut self.stream) {
            Ok(p) => p,
            Err(e) => return Err(self.host_error("reading a snapshot frame", &e)),
        };
        self.frames += 1;
        decode_down(&payload)
    }

    /// Writes one up-frame (the input for the next tick).
    pub fn write_up(&mut self, input: &PlayerLocalInput) -> Result<(), String> {
        let payload = encode_up(input)?;
        let frame = encode_frame(&payload).map_err(|e| e.to_string())?;
        match self.stream.write_all(&frame).and_then(|_| self.stream.flush()) {
            Ok(()) => Ok(()),
            Err(e) => Err(self.host_error("writing an up-frame", &e)),
        }
    }

    /// One frame of the loop: read the snapshot, then answer with `input` for the next tick.
    pub fn step(&mut self, input: &PlayerLocalInput) -> Result<SnapshotFrame, String> {
        let frame = self.read_snapshot()?;
        self.write_up(input)?;
        Ok(frame)
    }

    /// Stops the host by its PID (the child handle) and reaps it.
    pub fn shutdown(&mut self) -> Result<ExitStatus, String> {
        let _ = self.child.kill();
        self.child.wait().map_err(|e| format!("waiting for the host: {e}"))
    }
}

impl Drop for HostLink {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn connect(port: u16, child: &mut Child) -> Result<TcpStream, String> {
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => {
                stream.set_nodelay(true).map_err(|e| format!("setting up the connection: {e}"))?;
                let timeout = HostLink::timeout();
                stream.set_read_timeout(Some(timeout)).map_err(|e| format!("setting the read timeout: {e}"))?;
                stream.set_write_timeout(Some(timeout)).map_err(|e| format!("setting the write timeout: {e}"))?;
                return Ok(stream);
            }
            Err(e) => {
                if let Ok(Some(status)) = child.try_wait() {
                    return Err(format!("the host exited before it connected: {status}"));
                }
                if Instant::now() >= deadline {
                    return Err(format!("no connection on 127.0.0.1:{port} after {CONNECT_TIMEOUT:?}: {e}"));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::snapshot::{DUMP_MAGIC, WorldSnap};

    /// A reader that returns at most one byte per call (partial reads).
    struct OneByte<'a>(&'a [u8]);
    impl Read for OneByte<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() || buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self.0[0];
            self.0 = &self.0[1..];
            Ok(1)
        }
    }

    fn sample() -> PlayerLocalInput {
        PlayerLocalInput {
            player: 3,
            controls: 0x8000_0021,
            requests: 1 << 6,
            light_bits: 0b1010_0001,
            command_count: 2,
            reserved: [0, 0],
            commands: [
                PlayerLocalCommand { kind: 8, reserved: 0, ints: [4, -1, 0x7fff_0001] },
                PlayerLocalCommand { kind: 23, reserved: 0, ints: [2, 39, 1] },
                PlayerLocalCommand::default(),
                PlayerLocalCommand::default(),
            ],
        }
    }

    #[test]
    fn frame_round_trip_and_back_to_back() {
        let a = encode_frame(b"abc").unwrap();
        let b = encode_frame(&[7u8; 5]).unwrap();
        let mut both = a.clone();
        both.extend_from_slice(&b);
        let mut r = &both[..];
        assert_eq!(read_frame(&mut r).unwrap(), b"abc");
        assert_eq!(read_frame(&mut r).unwrap(), vec![7u8; 5]);
        assert!(read_frame(&mut r).is_err());
    }

    #[test]
    fn partial_reads_still_give_whole_frames() {
        let frame = encode_frame(&(0..200u8).collect::<Vec<u8>>()).unwrap();
        let got = read_frame(&mut OneByte(&frame)).unwrap();
        assert_eq!(got, (0..200u8).collect::<Vec<u8>>());
    }

    #[test]
    fn truncated_frame_is_an_error() {
        let frame = encode_frame(&[1u8; 10]).unwrap();
        let err = read_frame(&mut &frame[..7]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn oversize_length_is_rejected_before_allocating() {
        let head = ((MAX_FRAME_BYTES as u32) + 1).to_le_bytes();
        let err = read_frame(&mut &head[..]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn layouts_match_the_channel() {
        assert_eq!(std::mem::size_of::<PlayerLocalInput>(), UP_PAYLOAD_BYTES);
        assert_eq!(std::mem::size_of::<PlayerLocalCommand>(), 16);
    }

    #[test]
    fn up_frame_round_trips() {
        let input = sample();
        let payload = encode_up(&input).unwrap();
        assert_eq!(payload.len(), UP_PAYLOAD_BYTES);
        assert_eq!(decode_up(&payload).unwrap(), input);
        // Through the framing too, one byte at a time.
        let framed = encode_frame(&payload).unwrap();
        let back = read_frame(&mut OneByte(&framed)).unwrap();
        assert_eq!(decode_up(&back).unwrap(), input);
    }

    #[test]
    fn no_op_up_frame_is_all_zeros() {
        let payload = encode_up(&PlayerLocalInput::default()).unwrap();
        assert_eq!(payload, vec![0u8; UP_PAYLOAD_BYTES]);
    }

    #[test]
    fn up_frame_rejects_bad_counts_and_lengths() {
        let mut over = sample();
        over.command_count = 5;
        assert!(encode_up(&over).is_err());
        let mut payload = encode_up(&sample()).unwrap();
        payload[13] = 5;
        assert!(decode_up(&payload).is_err());
        assert!(decode_up(&payload[..79]).is_err());
    }

    /// An empty v59 dump with the given version field.
    fn empty_dump(version: u32) -> Vec<u8> {
        let mut dump = vec![0u8; 16 + std::mem::size_of::<WorldSnap>()];
        dump[..8].copy_from_slice(DUMP_MAGIC);
        dump[8..12].copy_from_slice(&version.to_le_bytes());
        dump
    }

    /// A down-frame payload: the tick header, then the dump.
    fn down_payload(tick: u64, dump: &[u8]) -> Vec<u8> {
        let mut p = tick.to_le_bytes().to_vec();
        p.extend_from_slice(dump);
        p
    }

    #[test]
    fn down_frame_rejects_short_and_old_versions() {
        assert!(decode_down(&[0u8; 4]).is_err());
        assert!(decode_down(&[0u8; 8]).is_err());
        let err = decode_down(&down_payload(5, &empty_dump(4))).err().unwrap();
        assert!(err.contains("snapshot version 4"));
    }

    #[test]
    fn down_frame_decodes_an_empty_v59_dump_with_its_tick() {
        let frame = decode_down(&down_payload(0x0123_4567_89ab_cdef, &empty_dump(SNAP_VERSION))).unwrap();
        assert_eq!(frame.tick, 0x0123_4567_89ab_cdef);
        assert_eq!(frame.version, SNAP_VERSION);
        assert_eq!(frame.rows, 0);
    }

    #[test]
    fn down_frame_tick_header_is_eight_little_endian_bytes_before_the_dump() {
        let dump = empty_dump(SNAP_VERSION);
        let payload = down_payload(7, &dump);
        assert_eq!(payload.len(), TICK_HEADER_BYTES + dump.len());
        assert_eq!(&payload[..8], &7u64.to_le_bytes());
        assert_eq!(&payload[8..], &dump[..]);
    }

    #[test]
    fn scratch_guard_refuses_originals_and_saves() {
        assert!(guard_scratch("/home/u/.cache/ref-sandbox-1/TerrariaServer.exe").is_err());
        assert!(guard_scratch("/home/u/.local/share/Terraria/host").is_err());
        assert!(guard_scratch("/tmp/scratch/copy-1/TerrariaServer.exe").is_ok());
    }
}
