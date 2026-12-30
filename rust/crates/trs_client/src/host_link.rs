//! Plan 72, 10a.0 (decision Q1 option (a)): the local transport between the native client and the headless host (trs_host).
//!
//! The host is the `server/` build (TerrariaServer.exe under mono), started by the client from `TRS_HOST_CMD` on a scratch
//! copy. It listens on 127.0.0.1 at `TRS_HOST_PORT` (`csharp/common/PortDiag/HostTransport.cs`). Frames are a u32
//! little-endian length and the payload:
//! - down (host to client), one per tick: the snapshot dump bytes (`terraria_rs::sim::snapshot::decode_dump`, v59).
//! - up (client to host), one per tick after the first: the 80-byte `PlayerLocalInput` (`terraria_rs::player`): the
//!   input words, the command count and four command records. The layout is the existing one; nothing is added.
//!
//! Plan 72, 10a.4 (user decision: route A): tile requests. Before its input frame the client may send tile requests (a
//! 20-byte up-frame: kind 1, x, y, w, h); the host answers each at once from its `Main.tile` with a tile response (a 28-byte
//! header, then w*h 16-byte records, column-major). The 80-byte input frame is unchanged; the length tells the frames apart.
//! See [`encode_tile_request`] and [`decode_tile_response`]; the C# side is `csharp/common/PortDiag/HostTransport.cs`.
//!
//! Lock-step: [`HostLink::step`] reads a snapshot, then (with a rectangle) fetches its tiles, then writes the up-frame that
//! the host reads before its next tick.
//! The host sets `SIM_INTERFACE=1` and `TRS_HOST_PORT` itself (this module sets both on the child).

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use terraria_rs::player::{PlayerLocalCommand, PlayerLocalInput, PLAYER_LOCAL_COMMAND_SLOTS};
use terraria_rs::sim::nearby::{decode_nearby, NEARBY_KIND};
/// Plan 72, 10a.6 A2: one container of the nearby chests block (`terraria_rs::sim::nearby`).
pub use terraria_rs::sim::nearby::NearbyChest;
use terraria_rs::sim::snapshot::{decode_dump, Snapshot, SNAP_VERSION};
use terraria_rs::tile_grid::TileRecord;
use trs_world::scene_metrics::SceneWorld;
use trs_world::HeaderBg;

/// The host command (program and arguments, split on whitespace; no shell). Must point at a scratch copy.
pub const ENV_HOST_CMD: &str = "TRS_HOST_CMD";
/// The loopback port the host listens on (also set on the child).
pub const ENV_HOST_PORT: &str = "TRS_HOST_PORT";
/// The down-frame header before the dump: the host's sim tick, u64 little-endian (added at 10a.1; the dump is unchanged).
pub const TICK_HEADER_BYTES: usize = 8;
/// Plan 72, 10a.6 A1: every down-frame payload starts with a type byte. The snapshot is `SNAP_KIND` (0x80), then the tick
/// (u64, [`TICK_HEADER_BYTES`]), then the dump. The side (0x82), banner (0x83), nearby chests (0x84, `sim::nearby`) and tile
/// response (0x81) payloads start with their own kind byte too; the reader dispatches on that byte, never on the length.
pub const SNAP_KIND: u8 = 0x80;
/// The snapshot payload's header: the type byte and the tick.
pub const SNAP_HEADER_BYTES: usize = 1 + TICK_HEADER_BYTES;
/// The up-frame payload: `PlayerLocalInput` is 80 bytes.
pub const UP_PAYLOAD_BYTES: usize = 80;
/// Plan 72, 10a.4: the tile request up-frame (kind u8 = 1, three zero bytes, x, y, w, h as i32).
pub const TILE_REQUEST_BYTES: usize = 20;
pub const TILE_REQUEST_KIND: u8 = 1;
/// Plan 72, 10a.11: the aim frame (client to host), a 20-byte typed up-frame sent before the input frame: kind u8 = 0x90, three zero
/// bytes, the mouse's screen position (`Main.mouseX`, `mouseY`, i32 each) and the mouse's world position (`Main.MouseWorld`, f32
/// each). The up-frames are told apart by their first byte (1 tile request, 0x90 aim); the input frame is the 80-byte one. No bump and
/// no new command kind: the sim words carry no pointer, vanilla's `Main.mouseX` and `screenPosition` are the client's.
pub const AIM_KIND: u8 = 0x90;
pub const AIM_BYTES: usize = 20;

/// The pointer of one tick (see [`AIM_KIND`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aim {
    pub mouse: [i32; 2],
    pub world: [f32; 2],
}

/// The aim payload of `a` (little-endian, 20 bytes).
pub fn encode_aim(a: &Aim) -> Vec<u8> {
    let mut b = Vec::with_capacity(AIM_BYTES);
    b.push(AIM_KIND);
    b.extend_from_slice(&[0, 0, 0]);
    for v in a.mouse {
        b.extend_from_slice(&v.to_le_bytes());
    }
    for v in a.world {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

/// The inverse of [`encode_aim`].
pub fn decode_aim(b: &[u8]) -> Result<Aim, String> {
    if b.len() != AIM_BYTES || b[0] != AIM_KIND {
        return Err(format!("aim frame is {} bytes, kind {}; want {AIM_BYTES}, {AIM_KIND}", b.len(), b.first().copied().unwrap_or(0)));
    }
    let i = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let f = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    Ok(Aim { mouse: [i(4), i(8)], world: [f(12), f(16)] })
}
/// The tile response down-frame: kind u8 = 0x81, three zero bytes, x, y, w, h, world width and height (i32), then the records.
pub const TILE_RESPONSE_KIND: u8 = 0x81;
pub const TILE_RESPONSE_HEADER_BYTES: usize = 28;
/// One tile on the wire: the 16-byte `TileRecord` (`terraria_rs::tile_grid`), little-endian.
pub const TILE_RECORD_BYTES: usize = 16;
/// Plan 72, 10a.4 side block (user decision 2026-12-18): a down-frame before each tick's snapshot, kind u8 = 0x82. Since 10a.6
/// follow-up (item 3, no bump): 180 bytes, the four bank coin totals (i64 each) at offset 148 ([`SIDE_BANK_COINS_AT`]).
pub const SIDE_KIND: u8 = 0x82;
pub const SIDE_BYTES: usize = 180;
/// The offset of the four bank coin totals (piggy, safe, forge, void vault) in the side block: i64 LE each, 32 bytes.
pub const SIDE_BANK_COINS_AT: usize = 148;
/// Plan 72, 10a.6 side block 2 (user decision 2026-12-18, option C): the banner state, a 1799-byte down-frame after the side
/// block and before the snapshot, kind u8 = 0x83. Layout: kind, three zero bytes, `claimableBanners` u16 x 293 at offset 4,
/// the `newBanner` bits x 293 at offset 590 (bit i is byte 590 + i/8, bit i%8; bits 293-295 must be zero), `killCount` i32 x 293
/// at offset 627. Sent every tick (plan 72, "## 10a.6 side block 2 and kind 25 (status)").
pub const BANNER_KIND: u8 = 0x83;
pub const BANNER_TYPES: usize = 293;
pub const BANNER_BYTES: usize = 1799;
const BANNER_CLAIM_AT: usize = 4;
const BANNER_NEW_AT: usize = 590;
const BANNER_KILL_AT: usize = 627;
/// Plan 72, 10a.7 item 1 (user decision 1, 2026-12-18, no bump): the UI feed, a down-frame before the snapshot, kind u8 = 0x85.
/// Header (20 bytes): kind, three zero bytes, flags u8 (bit 0 `Main.signBubble`, bits 1-7 zero), three zero bytes, `signX` i32
/// (offset 8, `Main.signX`, pixels), `signY` i32 (offset 12), the chat line count u16 (offset 16, at most
/// [`UI_CHAT_MAX_LINES`]), two zero bytes. Then one record per line, newest first (`RemadeChatMonitor._messages`): `timeLeft`
/// i32 (`_timeLeft`, at least 0), `widthLimitInPixels` i32 (-1 follows the chat width), the colour r, g, b, a (u8 x 4), the
/// text length in UTF-16 units u16 (at most [`UI_CHAT_MAX_UNITS`]) and the units, little-endian. Sent every tick.
pub const UI_FEED_KIND: u8 = 0x85;
pub const UI_FEED_HEADER_BYTES: usize = 20;
/// `RemadeChatMonitor.MaxMessages` (500): the most lines the feed carries.
pub const UI_CHAT_MAX_LINES: usize = 500;
/// The longest line text the feed carries (UTF-16 units). The chat input is cut to the chat width, so a typed line is far
/// shorter; the writer cuts anything longer (a stated bound, plan 72 "## 10a.7 status").
pub const UI_CHAT_MAX_UNITS: usize = 2048;

/// One line of the host's chat monitor: the message as `ChatMessageContainer` holds it (`OriginalText`, `_color`,
/// `_widthLimitInPixels`, `_timeLeft`).
#[derive(Clone, Debug, PartialEq)]
pub struct HostChatLine {
    pub text: Vec<u16>,
    pub color: [u8; 4],
    pub width_limit_px: i32,
    pub time_left: i32,
}

/// The UI feed of one tick: the sign bubble (`Main.signBubble` and its pixel position) and the chat monitor's lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostUiFeed {
    pub sign_bubble: bool,
    pub sign_x: i32,
    pub sign_y: i32,
    /// Newest first, as `RemadeChatMonitor._messages`.
    pub chat: Vec<HostChatLine>,
}

/// Encodes a UI feed payload (the frame adds the length with [`encode_frame`]). Rejects too many lines, a text over
/// [`UI_CHAT_MAX_UNITS`], and a negative timer or a width limit below -1.
pub fn encode_ui_feed(f: &HostUiFeed) -> Result<Vec<u8>, String> {
    if f.chat.len() > UI_CHAT_MAX_LINES {
        return Err(format!("ui feed: {} chat lines, the most is {UI_CHAT_MAX_LINES}", f.chat.len()));
    }
    let mut b = vec![0u8; UI_FEED_HEADER_BYTES];
    b[0] = UI_FEED_KIND;
    b[4] = f.sign_bubble as u8;
    b[8..12].copy_from_slice(&f.sign_x.to_le_bytes());
    b[12..16].copy_from_slice(&f.sign_y.to_le_bytes());
    b[16..18].copy_from_slice(&(f.chat.len() as u16).to_le_bytes());
    for line in &f.chat {
        if line.text.len() > UI_CHAT_MAX_UNITS {
            return Err(format!("ui feed: a chat text of {} units, the most is {UI_CHAT_MAX_UNITS}", line.text.len()));
        }
        if line.time_left < 0 || line.width_limit_px < -1 {
            return Err(format!("ui feed: a chat line with time {} and width {}", line.time_left, line.width_limit_px));
        }
        b.extend_from_slice(&line.time_left.to_le_bytes());
        b.extend_from_slice(&line.width_limit_px.to_le_bytes());
        b.extend_from_slice(&line.color);
        b.extend_from_slice(&(line.text.len() as u16).to_le_bytes());
        for u in &line.text {
            b.extend_from_slice(&u.to_le_bytes());
        }
    }
    Ok(b)
}

/// Whether a payload is a UI feed (dispatch on the type byte, as the other blocks).
pub fn is_ui_feed_payload(p: &[u8]) -> bool {
    p.first() == Some(&UI_FEED_KIND)
}

/// Decodes a UI feed payload. Rejects a wrong kind, non-zero reserved bytes, flag bits above bit 0, more lines than the
/// most, a truncated record, a negative timer, a width below -1, and trailing bytes.
pub fn decode_ui_feed(b: &[u8]) -> Result<HostUiFeed, String> {
    if b.len() < UI_FEED_HEADER_BYTES {
        return Err(format!("ui feed of {} bytes, the header is {UI_FEED_HEADER_BYTES}", b.len()));
    }
    if b[0] != UI_FEED_KIND {
        return Err(format!("ui feed kind {:#x}, want {UI_FEED_KIND:#x}", b[0]));
    }
    if b[1..4] != [0, 0, 0] || b[5..8] != [0, 0, 0] || b[18..20] != [0, 0] {
        return Err("ui feed reserved bytes are not zero".into());
    }
    if b[4] & !1 != 0 {
        return Err(format!("ui feed flags {:#x} use bits the port does not know", b[4]));
    }
    let count = u16::from_le_bytes([b[16], b[17]]) as usize;
    if count > UI_CHAT_MAX_LINES {
        return Err(format!("ui feed: {count} chat lines, the most is {UI_CHAT_MAX_LINES}"));
    }
    let mut at = UI_FEED_HEADER_BYTES;
    let mut chat = Vec::with_capacity(count);
    for _ in 0..count {
        if b.len() < at + 14 {
            return Err("ui feed: a chat record is cut short".into());
        }
        let time_left = i32_at(b, at);
        let width_limit_px = i32_at(b, at + 4);
        let color = [b[at + 8], b[at + 9], b[at + 10], b[at + 11]];
        let units = u16::from_le_bytes([b[at + 12], b[at + 13]]) as usize;
        at += 14;
        if units > UI_CHAT_MAX_UNITS {
            return Err(format!("ui feed: a chat text of {units} units, the most is {UI_CHAT_MAX_UNITS}"));
        }
        if b.len() < at + 2 * units {
            return Err("ui feed: a chat text is cut short".into());
        }
        let text = (0..units).map(|i| u16::from_le_bytes([b[at + 2 * i], b[at + 2 * i + 1]])).collect();
        at += 2 * units;
        if time_left < 0 || width_limit_px < -1 {
            return Err(format!("ui feed: a chat line with time {time_left} and width {width_limit_px}"));
        }
        chat.push(HostChatLine { text, color, width_limit_px, time_left });
    }
    if at != b.len() {
        return Err(format!("ui feed: {} trailing bytes", b.len() - at));
    }
    Ok(HostUiFeed { sign_bubble: b[4] & 1 != 0, sign_x: i32_at(b, 8), sign_y: i32_at(b, 12), chat })
}

/// The largest request, a side and in tiles (the host refuses more).
pub const MAX_TILE_SIDE: i32 = 512;
pub const MAX_TILE_REQUEST_TILES: i64 = 262_144;
/// Upper bound on one frame (a snapshot dump is well under this).
pub const MAX_FRAME_BYTES: usize = 64 << 20;
/// How long the client keeps retrying the connection (the host opens its listener at its first tick).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(120);
/// Read and write timeout on the connection, in milliseconds (the host's `TRS_HOST_TIMEOUT_MS`, same default). A host that
/// goes silent for this long is an error, not a hang.
/// How long a host may take to end (it may be saving a large world).
const SAVE_TIMEOUT: Duration = Duration::from_secs(60);
pub const ENV_HOST_TIMEOUT: &str = "TRS_HOST_TIMEOUT_MS";
pub const DEFAULT_HOST_TIMEOUT_MS: u64 = 10_000;

/// A rectangle of tiles: x, y (the top-left tile), w and h (at least 1 each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl TileRect {
    /// Rejects an empty rectangle or one over the host's limits.
    pub fn validate(&self) -> Result<(), String> {
        if self.w < 1 || self.h < 1 || self.w > MAX_TILE_SIDE || self.h > MAX_TILE_SIDE || self.w as i64 * self.h as i64 > MAX_TILE_REQUEST_TILES {
            return Err(format!("tile rectangle {}x{} is outside the limits ({MAX_TILE_SIDE} a side, {MAX_TILE_REQUEST_TILES} tiles)", self.w, self.h));
        }
        Ok(())
    }

    /// The number of tiles in the rectangle.
    pub fn tiles(&self) -> usize {
        self.w.max(0) as usize * self.h.max(0) as usize
    }
}

/// The answer to one tile request: the rectangle, the world size the host reports (`Main.maxTilesX`, `maxTilesY`), and the
/// records in column-major order (record k is tile `(x + k / h, y + k % h)`). A record with `present == 0` is a null slot or
/// a tile outside the world.
#[derive(Clone, Debug, PartialEq)]
pub struct TileBlock {
    pub rect: TileRect,
    pub world_w: i32,
    pub world_h: i32,
    pub records: Vec<TileRecord>,
    /// Plan 72, 10a.11 follow-up 7d: `Some` for a delta answer ([`TILE_DELTA_KIND`]): only the changed chunks, and `records` is empty.
    pub delta: Option<Vec<DeltaChunk>>,
}

/// One chunk of a delta answer: chunk coordinates (`CHUNK` = 32 tiles), its size (clipped at the world edge) and its records, column-major.
#[derive(Clone, Debug, PartialEq)]
pub struct DeltaChunk {
    pub cx: i32,
    pub cy: i32,
    pub w: i32,
    pub h: i32,
    pub records: Vec<TileRecord>,
}

/// Plan 72, 10a.11 follow-up 7d (no bump, no command kind): the delta tile request (up, the 20 bytes of a tile request with this first
/// byte; x and y multiples of [`TILE_CHUNK`]) and its answer (down, the same first byte): kind, the changed chunk count as u24, x, y, w, h,
/// world width and height (i32), then per changed chunk cx i32, cy i32 and w*h records of 16 bytes (column-major, clipped at the world
/// edge). The host keeps a hash per chunk of what it last sent and answers only the chunks of the rectangle that differ.
pub const TILE_DELTA_KIND: u8 = 0x91;
/// Tiles per chunk side of the delta protocol.
pub const TILE_CHUNK: i32 = 32;

/// The 20-byte delta request for `rect` (x and y must be multiples of [`TILE_CHUNK`]).
pub fn encode_tile_delta_request(rect: TileRect) -> Result<Vec<u8>, String> {
    if rect.x < 0 || rect.y < 0 || rect.x % TILE_CHUNK != 0 || rect.y % TILE_CHUNK != 0 {
        return Err(format!("delta request {rect:?} is not chunk aligned"));
    }
    let mut b = encode_tile_request(rect)?;
    b[0] = TILE_DELTA_KIND;
    Ok(b)
}

/// The delta answer payload (the host's layout; the tests' stand-in host uses it).
pub fn encode_tile_delta(rect: TileRect, world_w: i32, world_h: i32, chunks: &[DeltaChunk]) -> Vec<u8> {
    let mut b = Vec::new();
    b.push(TILE_DELTA_KIND);
    b.extend_from_slice(&(chunks.len() as u32).to_le_bytes()[..3]);
    for v in [rect.x, rect.y, rect.w, rect.h, world_w, world_h] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    for c in chunks {
        b.extend_from_slice(&c.cx.to_le_bytes());
        b.extend_from_slice(&c.cy.to_le_bytes());
        for r in &c.records {
            b.extend_from_slice(&encode_record(r));
        }
    }
    b
}

/// Decodes a delta answer (a block with `delta` set and no `records`). The chunk sizes are the world's: 32 clipped at the edge.
pub fn decode_tile_delta(b: &[u8]) -> Result<TileBlock, String> {
    if b.len() < TILE_RESPONSE_HEADER_BYTES || b[0] != TILE_DELTA_KIND {
        return Err(format!("tile delta of {} bytes, kind {}", b.len(), b.first().copied().unwrap_or(0)));
    }
    let i32_at = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let count = b[1] as usize | (b[2] as usize) << 8 | (b[3] as usize) << 16;
    let rect = TileRect { x: i32_at(4), y: i32_at(8), w: i32_at(12), h: i32_at(16) };
    rect.validate()?;
    let (world_w, world_h) = (i32_at(20), i32_at(24));
    let mut at = TILE_RESPONSE_HEADER_BYTES;
    let mut chunks = Vec::with_capacity(count);
    for _ in 0..count {
        if at + 8 > b.len() {
            return Err("tile delta ends inside a chunk header".into());
        }
        let (cx, cy) = (i32_at(at), i32_at(at + 4));
        at += 8;
        let w = (world_w - cx * TILE_CHUNK).clamp(0, TILE_CHUNK);
        let h = (world_h - cy * TILE_CHUNK).clamp(0, TILE_CHUNK);
        let n = (w * h) as usize * TILE_RECORD_BYTES;
        if cx < 0 || cy < 0 || w == 0 || h == 0 || at + n > b.len() {
            return Err(format!("tile delta chunk ({cx}, {cy}) is outside the world or truncated"));
        }
        let records = b[at..at + n].chunks_exact(TILE_RECORD_BYTES).map(decode_record).collect();
        at += n;
        chunks.push(DeltaChunk { cx, cy, w, h, records });
    }
    if at != b.len() {
        return Err(format!("tile delta has {} trailing bytes", b.len() - at));
    }
    Ok(TileBlock { rect, world_w, world_h, records: Vec::new(), delta: Some(chunks) })
}

/// The 16-byte wire form of a `TileRecord` (the fields in declaration order, then `present` and `reserved`).
pub fn encode_record(r: &TileRecord) -> [u8; TILE_RECORD_BYTES] {
    let mut b = [0u8; TILE_RECORD_BYTES];
    b[0..2].copy_from_slice(&r.tile_type.to_le_bytes());
    b[2..4].copy_from_slice(&r.wall.to_le_bytes());
    b[4] = r.liquid;
    b[5..7].copy_from_slice(&r.s_header.to_le_bytes());
    b[7] = r.b_header;
    b[8] = r.b_header2;
    b[9] = r.b_header3;
    b[10..12].copy_from_slice(&r.frame_x.to_le_bytes());
    b[12..14].copy_from_slice(&r.frame_y.to_le_bytes());
    b[14] = r.present;
    b[15] = r.reserved;
    b
}

/// The inverse of [`encode_record`]. `b` must be 16 bytes.
pub fn decode_record(b: &[u8]) -> TileRecord {
    TileRecord {
        tile_type: u16::from_le_bytes([b[0], b[1]]),
        wall: u16::from_le_bytes([b[2], b[3]]),
        liquid: b[4],
        s_header: u16::from_le_bytes([b[5], b[6]]),
        b_header: b[7],
        b_header2: b[8],
        b_header3: b[9],
        frame_x: i16::from_le_bytes([b[10], b[11]]),
        frame_y: i16::from_le_bytes([b[12], b[13]]),
        present: b[14],
        reserved: b[15],
    }
}

/// The 20-byte tile request payload for `rect`.
pub fn encode_tile_request(rect: TileRect) -> Result<Vec<u8>, String> {
    rect.validate()?;
    let mut b = Vec::with_capacity(TILE_REQUEST_BYTES);
    b.push(TILE_REQUEST_KIND);
    b.extend_from_slice(&[0, 0, 0]);
    for v in [rect.x, rect.y, rect.w, rect.h] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    debug_assert_eq!(b.len(), TILE_REQUEST_BYTES);
    Ok(b)
}

/// The inverse of [`encode_tile_request`].
pub fn decode_tile_request(b: &[u8]) -> Result<TileRect, String> {
    if b.len() != TILE_REQUEST_BYTES {
        return Err(format!("tile request is {} bytes, want {TILE_REQUEST_BYTES}", b.len()));
    }
    if b[0] != TILE_REQUEST_KIND {
        return Err(format!("tile request kind {}, want {TILE_REQUEST_KIND}", b[0]));
    }
    let i32_at = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let rect = TileRect { x: i32_at(4), y: i32_at(8), w: i32_at(12), h: i32_at(16) };
    rect.validate()?;
    Ok(rect)
}

/// The tile response payload of `block` (the host's layout; the client uses it in its tests as a stand-in host).
pub fn encode_tile_response(block: &TileBlock) -> Result<Vec<u8>, String> {
    block.rect.validate()?;
    if block.records.len() != block.rect.tiles() {
        return Err(format!("{} records for {} tiles", block.records.len(), block.rect.tiles()));
    }
    let mut b = Vec::with_capacity(TILE_RESPONSE_HEADER_BYTES + TILE_RECORD_BYTES * block.records.len());
    b.push(TILE_RESPONSE_KIND);
    b.extend_from_slice(&[0, 0, 0]);
    for v in [block.rect.x, block.rect.y, block.rect.w, block.rect.h, block.world_w, block.world_h] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    for r in &block.records {
        b.extend_from_slice(&encode_record(r));
    }
    Ok(b)
}

/// Decodes a tile response payload. Rejects a wrong kind, a wrong length for the rectangle, or a rectangle over the limits.
pub fn decode_tile_response(b: &[u8]) -> Result<TileBlock, String> {
    if b.len() < TILE_RESPONSE_HEADER_BYTES {
        return Err(format!("tile response is {} bytes, shorter than its header", b.len()));
    }
    if b[0] != TILE_RESPONSE_KIND {
        return Err(format!("tile response kind {}, want {TILE_RESPONSE_KIND}", b[0]));
    }
    let i32_at = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let rect = TileRect { x: i32_at(4), y: i32_at(8), w: i32_at(12), h: i32_at(16) };
    rect.validate()?;
    let want = TILE_RESPONSE_HEADER_BYTES + TILE_RECORD_BYTES * rect.tiles();
    if b.len() != want {
        return Err(format!("tile response is {} bytes, want {want} for {}x{}", b.len(), rect.w, rect.h));
    }
    let records = b[TILE_RESPONSE_HEADER_BYTES..].chunks_exact(TILE_RECORD_BYTES).map(decode_record).collect();
    Ok(TileBlock { rect, world_w: i32_at(20), world_h: i32_at(24), records, delta: None })
}

/// Client-side tile request timing (send to the decoded response), per link.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TileStats {
    pub requests: u64,
    pub tiles: u64,
    /// Plan 72, 10a.11 follow-up 7d: the response bytes received (frames, with their length prefix).
    pub bytes: u64,
    pub sum_ms: f64,
    pub max_ms: f64,
}

impl TileStats {
    pub fn mean_ms(&self) -> f64 {
        if self.requests == 0 { 0.0 } else { self.sum_ms / self.requests as f64 }
    }
}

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
    /// Plan 72, 10a.4: the side block the host sent before this tick's snapshot (`None` when none came).
    pub side: Option<HostSide>,
    /// Plan 72, 10a.6: the banner block the host sent before this tick's snapshot (`None` when none came).
    pub banners: Option<HostBanners>,
    /// Plan 72, 10a.6 A2: the nearby chests block the host sent this tick (`None` when it sent none: the set and the contents
    /// did not change, and the client keeps the last block it read, see [`HostLink::nearby`]).
    pub nearby: Option<Vec<NearbyChest>>,
    /// Plan 72, 10a.7 item 1: the UI feed (sign bubble and chat monitor lines) the host sent this tick (`None` when none came).
    pub ui_feed: Option<HostUiFeed>,
    /// Plan 72, 10a.7 item 3: the boss feed (spawn keys and reference maxima) the host sent this tick (`None` when none came).
    pub boss: Option<HostBossFeed>,
    /// Plan 72, 10a.7 item 4: the NPC chat choices the host sent this tick (`None` when none came).
    pub npc_choices: Option<Vec<HostNpcChoice>>,
    /// Plan 72, 10a.7 item 2: the popup feed (kind 0x86) of the tick, if sent.
    pub popups: Option<HostPopupFeed>,
    /// Plan 72, 10a.7 item B: the hair feed (kind 0x89) of the tick, if sent.
    pub hair: Option<HostHairFeed>,
    /// Plan 72, 10a.7 item C: the dresser feed (kind 0x8A) of the tick, if sent.
    pub dresser: Option<HostDresserFeed>,
    /// Plan 72, 10a.7 follow-up item 3f: the visual state (kind 0x8B) of the tick, if sent.
    pub visual: Option<HostVisual>,
    /// Plan 72, 10a.8b/c: the saved characters and worlds (kind 0x8C, `menu_lists.rs`), if sent.
    pub menu_lists: Option<crate::menu_lists::HostMenuLists>,
    /// Plan 72, 10a.9 decision 2: the progress feed (kind 0x8D, `progress_feed.rs`) of the tick, if sent.
    pub progress: Option<crate::progress_feed::HostProgressFeed>,
    /// Plan 72, 10a.9 part 3 items 1-2: the creative feed (kind 0x8E, `creative_feed.rs`) of the tick, if sent.
    pub creative: Option<crate::creative_feed::HostCreativeFeed>,
    /// Plan 76, 13-6: what is said over heads and the pings (kind 0x97), in a tick that has some.
    pub others: Option<crate::online::Others>,
    /// Plan 80, V-1: what only the drawing needs (kind 0x98).
    pub looks: Option<crate::looks::Looks>,
    /// The sounds of the tick, and what the music asks (kind 0x99).
    pub heard: Option<crate::heard::Heard>,
    /// A crafting station was used or left (kind 0x9D), in a tick where that happened.
    pub station: Option<crate::station::StationNews>,
    /// Plan 72, 10a.10: the scene extras (kind 0x8F, `scene_extras.rs`) of the tick, if sent.
    pub extras: Option<crate::scene_extras::HostExtras>,
    /// Plan 72, 10a.11 follow-up items 5 and 6: the hover facts (kind 0x92, `hover_facts.rs`) of the tick, if sent.
    pub hover: Option<crate::hover_facts::HostHoverFacts>,
    /// Plan 72, visual follow-up item 13: the hit feed (kind 0x93, `hit_feed.rs`) of the tick, if sent.
    pub hits: Option<crate::hit_feed::HostHitFeed>,
    /// Plan 72, round 9: the interact feed (kind 0x94, `interact_feed.rs`) of the tick, if sent.
    pub interact: Option<crate::interact_feed::HostInteractFeed>,
    /// Plan 72, 10b-12c: the town feed (kind 0x95, `town_client.rs`) of the tick, if sent.
    pub town: Option<crate::town_client::HostTownFeed>,
}

/// Plan 72, 10a.6 side block 2: the banner state at the tick (`BannerSystem`'s claimable counts, the `newBanner` highlight and
/// the NPC kill counts that feed the claim window and the info bar's jar of souls line).
#[derive(Clone, Debug, PartialEq)]
pub struct HostBanners {
    /// `claimableBanners[i]` (ushort, 293 entries).
    pub claimable: Vec<u16>,
    /// `newBanner[i]` (the highlight).
    pub new_banner: Vec<bool>,
    /// `killCount[i]` (int, 293 entries).
    pub kill_count: Vec<i32>,
}

/// Plan 72, 10a.4 side block: the world's scene flags and header background values, as the host holds them at the tick.
/// The layout is in plan 72 ("10a.4 side block layout"); `HostSide::header_bg` is the world header's fields (the same
/// `HeaderBg` the file path reads, with `set_bg` present).
#[derive(Clone, Debug, PartialEq)]
pub struct HostSide {
    /// `Main.dungeonY`.
    pub dungeon_y: i32,
    /// Flags byte bits 0-7: `drunkWorld`, `remixWorld`, `infectedSeed`, `dualDungeonsSeed`, `WorldGen.Skyblock.lowTiles`,
    /// `tenthAnniversaryWorld`, `moreLightningSeed`, `noLightningSeed`.
    pub drunk_world: bool,
    pub remix_world: bool,
    pub infected_seed: bool,
    pub dual_dungeons_seed: bool,
    pub skyblock_low_tiles: bool,
    pub tenth_anniversary_world: bool,
    pub more_lightning_seed: bool,
    pub no_lightning_seed: bool,
    /// The header background values (`moonType`, `worldID`, the tree and cave columns and styles, the ice, jungle and hell
    /// styles, the `setBG` styles when the host sends them (always, live) and the tree-top variations `tree_tops`).
    pub header_bg: HeaderBg,
    /// The local player's four bank coin totals (piggy, safe, forge, void vault): `Utils.CoinsCount` over `bank..bank4.item`, as
    /// `ItemSlot.DrawSavings` reads them (plan 72, 10a.6 follow-up item 3). Sent every tick; never negative.
    pub bank_coins: [i64; 4],
}

impl HostSide {
    /// `SceneWorld` (the scan's `Main` and `WorldGen` statics) from this block and the snapshot's values: the surface and
    /// rock layer, `raining` and `sandstorm` (`WorldSnap`), and the update count (the tick). `isThereAWorldSurface` is
    /// `worldSurface > 50.0` (`Main.cs` 2885).
    pub fn scene_world(&self, world_surface: f64, rock_layer: f64, raining: bool, sandstorm: bool, game_update_count: u32) -> SceneWorld {
        SceneWorld {
            world_surface,
            rock_layer,
            dungeon_y: self.dungeon_y,
            drunk_world: self.drunk_world,
            is_there_a_world_surface: world_surface > 50.0,
            remix_world: self.remix_world,
            infected_seed: self.infected_seed,
            dual_dungeons_seed: self.dual_dungeons_seed,
            raining,
            sandstorm_happening: sandstorm,
            skyblock_low_tiles: self.skyblock_low_tiles,
            game_update_count,
        }
    }
}

/// Encodes a side block payload ([`SIDE_BYTES`]; the frame adds the length with [`encode_frame`]).
pub fn encode_side(s: &HostSide) -> Vec<u8> {
    let mut b = vec![0u8; SIDE_BYTES];
    b[0] = SIDE_KIND;
    b[4..8].copy_from_slice(&s.dungeon_y.to_le_bytes());
    let bits = [s.drunk_world, s.remix_world, s.infected_seed, s.dual_dungeons_seed, s.skyblock_low_tiles, s.tenth_anniversary_world, s.more_lightning_seed, s.no_lightning_seed];
    b[8] = bits.iter().enumerate().fold(0u8, |acc, (i, &on)| acc | ((on as u8) << i));
    b[9] = s.header_bg.set_bg.is_some() as u8;
    // (96..148: the tree-top variations, after the setBG bytes.)
    b[10] = s.header_bg.moon_type;
    b[11..15].copy_from_slice(&s.header_bg.world_id.to_le_bytes());
    put_i32s(&mut b, 15, &s.header_bg.tree_x);
    put_i32s(&mut b, 27, &s.header_bg.tree_style);
    put_i32s(&mut b, 43, &s.header_bg.cave_back_x);
    put_i32s(&mut b, 55, &s.header_bg.cave_back_style);
    put_i32s(&mut b, 71, &[s.header_bg.ice_back_style, s.header_bg.jungle_back_style, s.header_bg.hell_back_style]);
    if let Some(bg) = &s.header_bg.set_bg {
        b[83..96].copy_from_slice(bg);
    }
    put_i32s(&mut b, 96, &s.header_bg.tree_tops);
    for (i, c) in s.bank_coins.iter().enumerate() {
        let at = SIDE_BANK_COINS_AT + 8 * i;
        b[at..at + 8].copy_from_slice(&c.to_le_bytes());
    }
    b
}

fn put_i32s(b: &mut [u8], at: usize, v: &[i32]) {
    for (i, x) in v.iter().enumerate() {
        b[at + 4 * i..at + 4 * i + 4].copy_from_slice(&x.to_le_bytes());
    }
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Decodes a side block payload. Rejects any length other than [`SIDE_BYTES`], a kind other than [`SIDE_KIND`], non-zero
/// reserved bytes (1-3), a `set_bg` valid byte other than 0 or 1, and a negative bank coin total.
pub fn decode_side(b: &[u8]) -> Result<HostSide, String> {
    if b.len() != SIDE_BYTES {
        return Err(format!("side block of {} bytes, want {SIDE_BYTES}", b.len()));
    }
    if b[0] != SIDE_KIND {
        return Err(format!("side block kind {:#x}, want {SIDE_KIND:#x}", b[0]));
    }
    if b[1..4] != [0, 0, 0] {
        return Err("side block reserved bytes are not zero".into());
    }
    let flag = |bit: u8| b[8] & (1 << bit) != 0;
    let set_bg = match b[9] {
        0 => None,
        1 => {
            let mut bg = [0u8; 13];
            bg.copy_from_slice(&b[83..96]);
            Some(bg)
        }
        v => return Err(format!("side block set_bg valid byte {v}, want 0 or 1")),
    };
    let mut tree_tops = [0i32; 13];
    for (i, v) in tree_tops.iter_mut().enumerate() {
        *v = i32_at(b, 96 + 4 * i);
    }
    let mut bank_coins = [0i64; 4];
    for (i, c) in bank_coins.iter_mut().enumerate() {
        let at = SIDE_BANK_COINS_AT + 8 * i;
        let mut raw = [0u8; 8];
        raw.copy_from_slice(&b[at..at + 8]);
        *c = i64::from_le_bytes(raw);
        if *c < 0 {
            return Err(format!("side block bank coin total {i} is negative ({c})"));
        }
    }
    let header_bg = HeaderBg {
        tree_tops,
        world_id: i32_at(b, 11),
        moon_type: b[10],
        tree_x: [i32_at(b, 15), i32_at(b, 19), i32_at(b, 23)],
        tree_style: [i32_at(b, 27), i32_at(b, 31), i32_at(b, 35), i32_at(b, 39)],
        cave_back_x: [i32_at(b, 43), i32_at(b, 47), i32_at(b, 51)],
        cave_back_style: [i32_at(b, 55), i32_at(b, 59), i32_at(b, 63), i32_at(b, 67)],
        ice_back_style: i32_at(b, 71),
        jungle_back_style: i32_at(b, 75),
        hell_back_style: i32_at(b, 79),
        set_bg,
    };
    Ok(HostSide {
        dungeon_y: i32_at(b, 4),
        drunk_world: flag(0),
        remix_world: flag(1),
        infected_seed: flag(2),
        dual_dungeons_seed: flag(3),
        skyblock_low_tiles: flag(4),
        tenth_anniversary_world: flag(5),
        more_lightning_seed: flag(6),
        no_lightning_seed: flag(7),
        header_bg,
        bank_coins,
    })
}

/// Whether a down-frame payload is a side block (its type byte; the length is checked by [`decode_side`]).
pub fn is_side_payload(p: &[u8]) -> bool {
    p.first() == Some(&SIDE_KIND)
}

/// Whether a down-frame payload is a banner block (its type byte; the length is checked by [`decode_banners`]).
pub fn is_banner_payload(p: &[u8]) -> bool {
    p.first() == Some(&BANNER_KIND)
}

/// Encodes a banner block payload ([`BANNER_BYTES`]; the frame adds the length). Rejects vectors that are not 293 long.
pub fn encode_banners(h: &HostBanners) -> Result<Vec<u8>, String> {
    if h.claimable.len() != BANNER_TYPES || h.new_banner.len() != BANNER_TYPES || h.kill_count.len() != BANNER_TYPES {
        return Err(format!("banner block needs {BANNER_TYPES} entries per array"));
    }
    let mut b = vec![0u8; BANNER_BYTES];
    b[0] = BANNER_KIND;
    for (i, c) in h.claimable.iter().enumerate() {
        b[BANNER_CLAIM_AT + 2 * i..BANNER_CLAIM_AT + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
    }
    for (i, on) in h.new_banner.iter().enumerate() {
        if *on {
            b[BANNER_NEW_AT + i / 8] |= 1 << (i % 8);
        }
    }
    for (i, k) in h.kill_count.iter().enumerate() {
        b[BANNER_KILL_AT + 4 * i..BANNER_KILL_AT + 4 * i + 4].copy_from_slice(&k.to_le_bytes());
    }
    Ok(b)
}

/// Decodes a banner block payload. Rejects any length other than [`BANNER_BYTES`], a kind other than [`BANNER_KIND`],
/// non-zero reserved bytes (1-3), and newBanner bits 293-295 (the spare bits of the last byte).
pub fn decode_banners(b: &[u8]) -> Result<HostBanners, String> {
    if b.len() != BANNER_BYTES {
        return Err(format!("banner block of {} bytes, want {BANNER_BYTES}", b.len()));
    }
    if b[0] != BANNER_KIND {
        return Err(format!("banner block kind {:#x}, want {BANNER_KIND:#x}", b[0]));
    }
    if b[1..4] != [0, 0, 0] {
        return Err("banner block reserved bytes are not zero".into());
    }
    if b[BANNER_NEW_AT + BANNER_TYPES / 8] & (0xffu8 << (BANNER_TYPES % 8)) != 0 {
        return Err("banner block newBanner bits past 292 are not zero".into());
    }
    let claimable = (0..BANNER_TYPES).map(|i| u16::from_le_bytes([b[BANNER_CLAIM_AT + 2 * i], b[BANNER_CLAIM_AT + 2 * i + 1]])).collect();
    let new_banner = (0..BANNER_TYPES).map(|i| b[BANNER_NEW_AT + i / 8] & (1 << (i % 8)) != 0).collect();
    let kill_count = (0..BANNER_TYPES).map(|i| i32_at(b, BANNER_KILL_AT + 4 * i)).collect();
    Ok(HostBanners { claimable, new_banner, kill_count })
}

/// Reads the down-frames of one tick from `r`: the optional side, banner and nearby chests blocks (at most one of each), then
/// the snapshot. Each payload is dispatched on its type byte (A1), so a frame is never told apart by its length. The outer error
/// is an I/O failure; the inner one a protocol error (an unknown or misplaced type, a bad block, a repeated block, a bad snapshot).
pub fn read_tick_down<R: Read>(r: &mut R) -> io::Result<Result<SnapshotFrame, String>> {
    let mut side: Option<HostSide> = None;
    let mut banners: Option<HostBanners> = None;
    let mut nearby: Option<Vec<NearbyChest>> = None;
    let mut ui_feed: Option<HostUiFeed> = None;
    let mut boss: Option<HostBossFeed> = None;
    let mut npc_choices: Option<Vec<HostNpcChoice>> = None;
    let mut popups: Option<HostPopupFeed> = None;
    let mut hair: Option<HostHairFeed> = None;
    let mut dresser: Option<HostDresserFeed> = None;
    let mut visual: Option<HostVisual> = None;
    let mut menu_lists: Option<crate::menu_lists::HostMenuLists> = None;
    let mut progress: Option<crate::progress_feed::HostProgressFeed> = None;
    let mut creative: Option<crate::creative_feed::HostCreativeFeed> = None;
    let mut extras: Option<crate::scene_extras::HostExtras> = None;
    let mut others: Option<crate::online::Others> = None;
    let mut looks: Option<crate::looks::Looks> = None;
    let mut heard: Option<crate::heard::Heard> = None;
    let mut station: Option<crate::station::StationNews> = None;
    let mut hover: Option<crate::hover_facts::HostHoverFacts> = None;
    let mut hits: Option<crate::hit_feed::HostHitFeed> = None;
    let mut interact: Option<crate::interact_feed::HostInteractFeed> = None;
    let mut town: Option<crate::town_client::HostTownFeed> = None;
    loop {
        let payload = read_frame(r)?;
        let kind = match payload.first() {
            Some(&k) => k,
            None => return Ok(Err("empty down-frame (no type byte)".into())),
        };
        match kind {
            SIDE_KIND => {
                if side.is_some() {
                    return Ok(Err("two side blocks before one snapshot".into()));
                }
                match decode_side(&payload) {
                    Ok(s) => side = Some(s),
                    Err(e) => return Ok(Err(e)),
                }
            }
            BANNER_KIND => {
                if banners.is_some() {
                    return Ok(Err("two banner blocks before one snapshot".into()));
                }
                match decode_banners(&payload) {
                    Ok(h) => banners = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            NEARBY_KIND => {
                if nearby.is_some() {
                    return Ok(Err("two nearby chests blocks before one snapshot".into()));
                }
                match decode_nearby(&payload) {
                    Ok(c) => nearby = Some(c),
                    Err(e) => return Ok(Err(e)),
                }
            }
            UI_FEED_KIND => {
                if ui_feed.is_some() {
                    return Ok(Err("two ui feeds before one snapshot".into()));
                }
                match decode_ui_feed(&payload) {
                    Ok(u) => ui_feed = Some(u),
                    Err(e) => return Ok(Err(e)),
                }
            }
            BOSS_KIND => {
                if boss.is_some() {
                    return Ok(Err("two boss feeds before one snapshot".into()));
                }
                match decode_boss_feed(&payload) {
                    Ok(h) => boss = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            NPC_CHOICE_KIND => {
                if npc_choices.is_some() {
                    return Ok(Err("two npc choice lists before one snapshot".into()));
                }
                match decode_npc_choices(&payload) {
                    Ok(c) => npc_choices = Some(c),
                    Err(e) => return Ok(Err(e)),
                }
            }
            POPUP_KIND => {
                if popups.is_some() {
                    return Ok(Err("two popup feeds before one snapshot".into()));
                }
                match decode_popup_feed(&payload) {
                    Ok(h) => popups = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            HAIR_KIND => {
                if hair.is_some() {
                    return Ok(Err("two hair feeds before one snapshot".into()));
                }
                match decode_hair_feed(&payload) {
                    Ok(h) => hair = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            DRESSER_KIND => {
                if dresser.is_some() {
                    return Ok(Err("two dresser feeds before one snapshot".into()));
                }
                match decode_dresser_feed(&payload) {
                    Ok(h) => dresser = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            VISUAL_KIND => {
                if visual.is_some() {
                    return Ok(Err("two visual feeds before one snapshot".into()));
                }
                match decode_visual(&payload) {
                    Ok(h) => visual = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            crate::menu_lists::MENU_LISTS_KIND => {
                if menu_lists.is_some() {
                    return Ok(Err("two menu lists before one snapshot".into()));
                }
                match crate::menu_lists::decode_menu_lists(&payload) {
                    Ok(h) => menu_lists = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            crate::progress_feed::PROGRESS_KIND => {
                if progress.is_some() {
                    return Ok(Err("two progress feeds before one snapshot".into()));
                }
                match crate::progress_feed::decode_progress_feed(&payload) {
                    Ok(h) => progress = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            crate::town_client::TOWN_KIND => {
                if town.is_some() {
                    return Ok(Err("two town feeds before one snapshot".into()));
                }
                match crate::town_client::decode_town_feed(&payload) {
                    Ok(h) => town = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            crate::interact_feed::INTERACT_KIND => {
                if interact.is_some() {
                    return Ok(Err("two interact feeds before one snapshot".into()));
                }
                match crate::interact_feed::decode_interact_feed(&payload) {
                    Ok(h) => interact = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            crate::hit_feed::HIT_KIND => {
                if hits.is_some() {
                    return Ok(Err("two hit feeds before one snapshot".into()));
                }
                match crate::hit_feed::decode_hit_feed(&payload) {
                    Ok(h) => hits = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            crate::hover_facts::HOVER_KIND => {
                if hover.is_some() {
                    return Ok(Err("two hover facts before one snapshot".into()));
                }
                match crate::hover_facts::decode_hover_facts(&payload) {
                    Ok(h) => hover = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            crate::scene_extras::EXTRAS_KIND => {
                if extras.is_some() {
                    return Ok(Err("two scene extras before one snapshot".into()));
                }
                match crate::scene_extras::decode_extras(&payload) {
                    Ok(h) => extras = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            crate::online::STATUS_KIND => return Ok(Err(crate::online::status(&payload).map_or_else(|e| e, |(_, why)| format!("{}{why}", crate::online::ENDED)))),
            crate::online::OTHERS_KIND => match crate::online::others(&payload) {
                Ok(h) => others = Some(h),
                Err(e) => return Ok(Err(e)),
            },
            crate::looks::LOOKS_KIND => match crate::looks::decode(&payload) {
                Ok(h) => looks = Some(h),
                Err(e) => return Ok(Err(e)),
            },
            terraria_rs::item::modded::BONUS_KIND => {
                if let Err(e) = terraria_rs::item::modded::take_bonus(&payload) {
                    return Ok(Err(e));
                }
            }
            terraria_rs::item::modded::SHOW_KIND => match terraria_rs::item::modded::take_show(&payload) {
                Ok(s) => terraria_rs::item::modded::set_show(s),
                Err(e) => return Ok(Err(e)),
            },
            terraria_rs::item::modded::KIND => {
                if let Err(e) = crate::mod_items::take(&payload) {
                    return Ok(Err(e));
                }
            }
            crate::heard::HEARD_KIND => match crate::heard::decode(&payload) {
                Ok(h) => heard = Some(h),
                Err(e) => return Ok(Err(e)),
            },
            crate::station::STATION_KIND => match crate::station::decode(&payload) {
                Ok(s) => station = Some(s),
                Err(e) => return Ok(Err(e)),
            },
            crate::creative_feed::CREATIVE_KIND => {
                if creative.is_some() {
                    return Ok(Err("two creative feeds before one snapshot".into()));
                }
                match crate::creative_feed::decode_creative_feed(&payload) {
                    Ok(h) => creative = Some(h),
                    Err(e) => return Ok(Err(e)),
                }
            }
            SNAP_KIND => {
                return Ok(decode_down(&payload).map(|mut f| {
                    f.visual = visual;
                    f.progress = progress;
                    f.creative = creative;
                    f.extras = extras;
                    f.others = others;
                    f.looks = looks;
                    f.heard = heard;
                    f.station = station;
                    f.hover = hover;
                    f.hits = hits;
                    f.interact = interact;
                    f.town = town;
                    f.menu_lists = menu_lists;
                    f.npc_choices = npc_choices;
                    f.popups = popups;
                    f.hair = hair;
                    f.dresser = dresser;
                    f.side = side;
                    f.banners = banners;
                    f.nearby = nearby;
                    f.ui_feed = ui_feed;
                    f.boss = boss;
                    f
                }));
            }
            TILE_RESPONSE_KIND => return Ok(Err("tile response (0x81) in the snapshot stream: no tile request is pending".into())),
            other => return Ok(Err(format!("down-frame type {other:#x} is not known"))),
        }
    }
}

/// Plan 72, 10a.7 item 4 (NPC choices, decision 8e3e, no bump): the choice list, a down-frame before the snapshot, kind u8 = 0x88.
/// Layout (the host's `NpcChoiceFeed.Build`): the header is 8 bytes: kind, a flags byte (offset 1: bit 0 the local player is talking
/// to an NPC), two zero bytes, the choice count u16 (offset 4), two zero bytes. Then one record per choice in registry order: index
/// u16, flags u8 (bit 0 ShowExclamation, bit 1 the coin row, bit 2 the chat colour is set by TryAddCoins), tag u8 (0 generic, 1
/// the hair window, 2 the sign, 3 the shop), coin value i64, chat colour r g b a (u8 x 4, always present), text length u16 in UTF-16
/// units (at most 128), then the units.
pub const NPC_CHOICE_KIND: u8 = 0x88;

/// Bytes of the choice list header (see [`NPC_CHOICE_KIND`]).
pub const NPC_CHOICE_HEADER_BYTES: usize = 8;

/// Bytes of a choice record before its text (see [`NPC_CHOICE_KIND`]).
pub const NPC_CHOICE_RECORD_BYTES: usize = 18;

/// The most choices a list carries.
pub const NPC_CHOICE_MAX: usize = 128;

/// One choice of the host's list (see [`NPC_CHOICE_KIND`]): the registry index, the label, the flags and the coin value.
#[derive(Clone, Debug, PartialEq)]
pub struct HostNpcChoice {
    /// The registry index in `NPCInteractions.All` (the click names it).
    pub index: u16,
    /// `ShowExclamation`.
    pub show_exclamation: bool,
    /// `TryAddCoins`: the coin value (the coin row is drawn when this is above 0).
    pub coin_value: i64,
    /// The chat colour set by `TryAddCoins`, `None` for the default.
    pub chat_color: Option<[u8; 4]>,
    /// The tag: 0 generic, 1 the hair window, 2 the sign, 3 the shop.
    pub tag: u8,
    /// `GetText()` in UTF-16 units.
    pub label: Vec<u16>,
}

/// Decodes a choice list (see [`NPC_CHOICE_KIND`]). Rejects a wrong kind, a count above [`NPC_CHOICE_MAX`], an unknown flag bit, a
/// tag above 3, a length that does not match the records, and trailing bytes.
pub fn decode_npc_choices(b: &[u8]) -> Result<Vec<HostNpcChoice>, String> {
    if b.len() < NPC_CHOICE_HEADER_BYTES {
        return Err(format!("npc choice list is {} bytes, header is {NPC_CHOICE_HEADER_BYTES}", b.len()));
    }
    if b[0] != NPC_CHOICE_KIND {
        return Err(format!("npc choice list kind {:#x}, want {NPC_CHOICE_KIND:#x}", b[0]));
    }
    let count = u16::from_le_bytes([b[4], b[5]]) as usize;
    if count > NPC_CHOICE_MAX {
        return Err(format!("npc choice count {count} above {NPC_CHOICE_MAX}"));
    }
    let mut at = NPC_CHOICE_HEADER_BYTES;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if b.len() < at + NPC_CHOICE_RECORD_BYTES {
            return Err("npc choice record cut short".into());
        }
        let index = u16::from_le_bytes([b[at], b[at + 1]]);
        let flags = b[at + 2];
        if flags & !0b111 != 0 {
            return Err(format!("npc choice flags {flags:#x} have undefined bits"));
        }
        let tag = b[at + 3];
        if tag > 3 {
            return Err(format!("npc choice tag {tag} above 3"));
        }
        let coin_value = i64::from_le_bytes(b[at + 4..at + 12].try_into().unwrap());
        let c = &b[at + 12..at + 16];
        let units = u16::from_le_bytes([b[at + 16], b[at + 17]]) as usize;
        at += NPC_CHOICE_RECORD_BYTES;
        if b.len() < at + 2 * units {
            return Err("npc choice label cut short".into());
        }
        let label = (0..units).map(|u| u16::from_le_bytes([b[at + 2 * u], b[at + 2 * u + 1]])).collect();
        at += 2 * units;
        let has_color = flags & 4 != 0;
        out.push(HostNpcChoice {
            index,
            show_exclamation: flags & 1 != 0,
            coin_value,
            chat_color: has_color.then(|| [c[0], c[1], c[2], c[3]]),
            tag,
            label,
        });
    }
    if at != b.len() {
        return Err(format!("npc choice list has {} trailing bytes", b.len() - at));
    }
    Ok(out)
}

/// Plan 72, 10a.7 item 2 (popups, no bump): the popup feed, a down-frame before the snapshot, kind u8 = 0x86 (`POPUP_KIND`). Header
/// (5 bytes after the length): kind; the record count u16 at 1; the dropped count u16 at 3 (records over the host's per-tick
/// chunk, not sent). Then the records: one type byte (1 Advanced, 2 Npc, 3 Item) and the fields; the layouts are in
/// `csharp/common/PortDiag/PopupFeed.cs`.
pub const POPUP_KIND: u8 = 0x86;
/// Most records one feed carries (`PopupFeed.ChunkMax`).
pub const POPUP_MAX_RECORDS: usize = 64;
/// Most UTF-16 units of one text (`PopupFeed.TextUnits`).
pub const POPUP_TEXT_UNITS: usize = 256;

/// One record of the popup feed: the arguments of one `PopupText.NewText` call (see [`POPUP_KIND`]).
#[derive(Clone, Debug, PartialEq)]
pub enum HostPopupRecord {
    /// `NewText(AdvancedPopupRequest, position)`.
    Advanced { position: [f32; 2], text: String, velocity: [f32; 2], color: [u8; 4], duration: i32 },
    /// `NewText(context, npcNetID, position, stay5TimesLonger)`; `name` is `NPC.TypeName`.
    Npc { position: [f32; 2], context: i32, npc_net_id: i32, stay5: bool, name: String },
    /// Plan 72, 10a.7 follow-up item 1: an achievement completed on the linked scope (`Achievement.Name`, the key; `FriendlyName.Value`,
    /// the title; `GetIconIndex`). The client's popup card (`InGameNotifications`) takes these.
    Achievement { name: String, title: String, icon_index: i32 },
    /// `NewText(context, Item, position, stack, noStack, longText)`; the item's fields as the host read them.
    Item {
        position: [f32; 2],
        context: i32,
        stack: i32,
        no_stack: bool,
        long_text: bool,
        item_type: i32,
        rare: i32,
        expert: bool,
        width: i32,
        height: i32,
        name: Option<String>,
        affix_name: String,
        color: [u8; 4],
        effect_style: u8,
        effect_intensity: i32,
    },
}

/// The popup feed of one tick: the records in call order, and how many were dropped at the host's chunk limit.
#[derive(Clone, Debug, PartialEq)]
pub struct HostPopupFeed {
    pub dropped: u16,
    pub records: Vec<HostPopupRecord>,
}

/// A little reader over a payload: every read is bounded, so a short frame is an error, not a panic.
struct PopupReader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> PopupReader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.b.len() < self.at + n {
            return Err(format!("popup feed cut short at byte {} (need {n} more)", self.at));
        }
        let out = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn flag(&mut self, what: &str) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(format!("popup {what} flag {v} is not 0 or 1")),
        }
    }
    fn i32(&mut self) -> Result<i32, String> {
        let s = self.take(4)?;
        Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.i32()? as u32))
    }
    fn rgba(&mut self) -> Result<[u8; 4], String> {
        let s = self.take(4)?;
        Ok([s[0], s[1], s[2], s[3]])
    }
    fn text(&mut self) -> Result<String, String> {
        let s = self.take(2)?;
        let units = usize::from(u16::from_le_bytes([s[0], s[1]]));
        if units > POPUP_TEXT_UNITS {
            return Err(format!("popup text of {units} units is above {POPUP_TEXT_UNITS}"));
        }
        let raw = self.take(units * 2)?;
        let v: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16(&v).map_err(|_| "popup text is not UTF-16".to_string())
    }
}

/// Decodes a popup feed (see [`POPUP_KIND`]). Rejects a wrong kind, a count above [`POPUP_MAX_RECORDS`], an unknown record type,
/// a flag other than 0 or 1, an unknown effect style, a text over [`POPUP_TEXT_UNITS`] and trailing bytes.
pub fn decode_popup_feed(b: &[u8]) -> Result<HostPopupFeed, String> {
    let mut r = PopupReader { b, at: 0 };
    if r.u8()? != POPUP_KIND {
        return Err(format!("popup feed kind is not {POPUP_KIND:#x}"));
    }
    let count = { let s = r.take(2)?; usize::from(u16::from_le_bytes([s[0], s[1]])) };
    let dropped = { let s = r.take(2)?; u16::from_le_bytes([s[0], s[1]]) };
    if count > POPUP_MAX_RECORDS {
        return Err(format!("popup feed count {count} above {POPUP_MAX_RECORDS}"));
    }
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        let kind = r.u8()?;
        let position = [r.f32()?, r.f32()?];
        let rec = match kind {
            1 => {
                let text = r.text()?;
                let velocity = [r.f32()?, r.f32()?];
                let color = r.rgba()?;
                let duration = r.i32()?;
                HostPopupRecord::Advanced { position, text, velocity, color, duration }
            }
            2 => {
                let context = r.i32()?;
                let npc_net_id = r.i32()?;
                let stay5 = r.flag("stay5")?;
                let name = r.text()?;
                HostPopupRecord::Npc { position, context, npc_net_id, stay5, name }
            }
            3 => {
                let context = r.i32()?;
                let stack = r.i32()?;
                let no_stack = r.flag("noStack")?;
                let long_text = r.flag("longText")?;
                let item_type = r.i32()?;
                let rare = r.i32()?;
                let expert = r.flag("expert")?;
                let width = r.i32()?;
                let height = r.i32()?;
                let has_name = r.flag("hasName")?;
                let name_text = r.text()?;
                let affix_name = r.text()?;
                let color = r.rgba()?;
                let effect_style = r.u8()?;
                if trs_ui::item_popup::EffectStyle::from_u8(effect_style).is_none() {
                    return Err(format!("popup effect style {effect_style} is unknown"));
                }
                let effect_intensity = r.i32()?;
                HostPopupRecord::Item {
                    position,
                    context,
                    stack,
                    no_stack,
                    long_text,
                    item_type,
                    rare,
                    expert,
                    width,
                    height,
                    name: if has_name { Some(name_text) } else { None },
                    affix_name,
                    color,
                    effect_style,
                    effect_intensity,
                }
            }
            4 => {
                let name = r.text()?;
                let title = r.text()?;
                let icon_index = r.i32()?;
                HostPopupRecord::Achievement { name, title, icon_index }
            }
            other => return Err(format!("popup record type {other} is not known")),
        };
        records.push(rec);
    }
    if r.at != b.len() {
        return Err(format!("popup feed has {} trailing bytes", b.len() - r.at));
    }
    Ok(HostPopupFeed { dropped, records })
}

/// Plan 72, 10a.7 item B (hair window, no bump): the hair feed, a down-frame before the snapshot, kind u8 = 0x89 (`HAIR_KIND`).
/// Layout: kind u8; flags u8 (bit 0 Main.hairWindow, bit 1 discountAvailable); oldHairStyle i32 at 2; oldHairColor r, g, b, a at 6;
/// PriceAdjustment f32 at 10; the unlock count u16 at 14 (at most `HAIR_MAX`); the unlock ids as u16. See `csharp/common/PortDiag/HairFeed.cs`.
pub const HAIR_KIND: u8 = 0x89;
/// Bytes before the unlock ids (see [`HAIR_KIND`]).
pub const HAIR_HEADER_BYTES: usize = 16;
/// Most unlock ids one feed carries (`HairFeed.HairMax`).
pub const HAIR_MAX: usize = 256;

/// The hair feed of one tick (see [`HAIR_KIND`]).
#[derive(Clone, Debug, PartialEq)]
pub struct HostHairFeed {
    pub hair_window: bool,
    pub discount_available: bool,
    pub old_hair_style: i32,
    pub old_hair_color: [u8; 4],
    pub price_adjust: f32,
    /// `Hairstyles.AvailableHairstyles`, in the host's order.
    pub unlocks: Vec<i32>,
}

/// Decodes a hair feed (see [`HAIR_KIND`]). Rejects a wrong kind, unknown flag bits, a count above [`HAIR_MAX`], a short frame and
/// trailing bytes.
pub fn decode_hair_feed(b: &[u8]) -> Result<HostHairFeed, String> {
    if b.len() < HAIR_HEADER_BYTES {
        return Err(format!("hair feed is {} bytes, header is {HAIR_HEADER_BYTES}", b.len()));
    }
    if b[0] != HAIR_KIND {
        return Err(format!("hair feed kind {:#x}, want {HAIR_KIND:#x}", b[0]));
    }
    if b[1] & !3 != 0 {
        return Err(format!("hair feed flags {:#x} have unknown bits", b[1]));
    }
    let old_hair_style = i32::from_le_bytes([b[2], b[3], b[4], b[5]]);
    let old_hair_color = [b[6], b[7], b[8], b[9]];
    let price_adjust = f32::from_bits(u32::from_le_bytes([b[10], b[11], b[12], b[13]]));
    let count = usize::from(u16::from_le_bytes([b[14], b[15]]));
    if count > HAIR_MAX {
        return Err(format!("hair feed count {count} above {HAIR_MAX}"));
    }
    let want = HAIR_HEADER_BYTES + 2 * count;
    if b.len() != want {
        return Err(format!("hair feed is {} bytes, {count} ids need {want}", b.len()));
    }
    let unlocks = b[HAIR_HEADER_BYTES..].chunks_exact(2).map(|c| i32::from(u16::from_le_bytes([c[0], c[1]]))).collect();
    Ok(HostHairFeed { hair_window: b[1] & 1 != 0, discount_available: b[1] & 2 != 0, old_hair_style, old_hair_color, price_adjust, unlocks })
}

/// Plan 72, 10a.7 item C (dresser window, no bump): the dresser feed, a down-frame before the snapshot, kind u8 = 0x8A
/// (`DRESSER_KIND`). A fixed 20-byte frame: kind; flags (bit 0 clothesWindow, 1 in range, 2 dresser active, 3 male, 4 npcChatText
/// set, 5 playerInventory, 6 chest open, 7 npcShop open); flags2 (bit 0 talkNPC set, 1 InGuideCraftMenu); a zero byte; voiceVariant
/// i32 at 4; voicePitchOffset f32 at 8; the dresser's X at 12 and Y at 16 (i32). See `csharp/common/PortDiag/DresserFeed.cs`.
pub const DRESSER_KIND: u8 = 0x8A;
/// The dresser feed's size (see [`DRESSER_KIND`]).
pub const DRESSER_BYTES: usize = 20;

/// Plan 72, 10a.7 follow-up item 3f (visual state, no bump): the host's tick-stepped animation statics, kind u8 = 0x8B
/// (`VISUAL_KIND`), 20 bytes: DiscoR, DiscoG, DiscoB (1-3), DiscoStyle (4, 0-5), gFade (5), masterColorDir (6: 1 or 0xFF for -1),
/// a zero byte (7), masterColor, demonTorch and martianLight f32 little-endian (8-11, 12-15, 16-19, each 0 to 1). See `csharp/common/PortDiag/VisualFeed.cs`.
pub const VISUAL_KIND: u8 = 0x8B;
/// The visual state's size (see [`VISUAL_KIND`]).
pub const VISUAL_BYTES: usize = 20;

/// The visual state of one tick (see [`VISUAL_KIND`]). Vanilla's values after the update: the disco colour and its style, the
/// `gFade` byte, the master colour's direction (1 or -1) and value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostVisual {
    /// `Main.DiscoR`, `DiscoG`, `DiscoB` (0 to 255).
    pub disco: [u8; 3],
    /// `Main.instance.DiscoStyle` (0 to 5).
    pub disco_style: u8,
    /// `Main.gFade` (the choice buttons' glow fade).
    pub g_fade: u8,
    /// `Main.masterColorDir`: 1 or -1.
    pub master_dir: i8,
    /// `Main.masterColor` (0 to 1).
    pub master_color: f32,
    /// `Main.demonTorch` and `Main.martianLight` (0 to 1): the tile glows' pulses.
    pub demon_torch: f32,
    pub martian_light: f32,
}

impl HostVisual {
    /// The vanilla start values (`DiscoR` 255, the rest 0, `masterColor` 1, `masterColorDir` 1, `gFade` 0, `demonTorch` and `martianLight` 1): what the client uses
    /// before the first visual frame of a link.
    pub const START: HostVisual = HostVisual { disco: [255, 0, 0], disco_style: 0, g_fade: 0, master_dir: 1, master_color: 1.0, demon_torch: 1.0, martian_light: 1.0 };
}

/// Decodes a visual state frame (see [`VISUAL_KIND`]). Rejects a wrong size or kind, a style above 5, a direction other than 1 or
/// -1, a reserved byte that is not zero, and a master colour outside 0 to 1 (or not finite).
pub fn decode_visual(b: &[u8]) -> Result<HostVisual, String> {
    if b.len() != VISUAL_BYTES {
        return Err(format!("visual feed is {} bytes, want {VISUAL_BYTES}", b.len()));
    }
    if b[0] != VISUAL_KIND {
        return Err(format!("visual feed kind {:#x}, want {VISUAL_KIND:#x}", b[0]));
    }
    if b[4] > 5 {
        return Err(format!("visual feed disco style {} is above 5", b[4]));
    }
    let master_dir = match b[6] {
        1 => 1i8,
        0xFF => -1i8,
        other => return Err(format!("visual feed master colour direction {other:#x} is not 1 or -1")),
    };
    if b[7] != 0 {
        return Err("visual feed reserved byte is not zero".into());
    }
    let master_color = f32::from_le_bytes(b[8..12].try_into().unwrap());
    if !(0.0..=1.0).contains(&master_color) {
        return Err(format!("visual feed master colour {master_color} is outside 0 to 1"));
    }
    let pulse = |at: usize, name: &str| {
        let v = f32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        if (0.0..=1.0).contains(&v) { Ok(v) } else { Err(format!("visual feed {name} {v} is outside 0 to 1")) }
    };
    let (demon_torch, martian_light) = (pulse(12, "demon torch")?, pulse(16, "martian light")?);
    Ok(HostVisual { disco: [b[1], b[2], b[3]], disco_style: b[4], g_fade: b[5], master_dir, master_color, demon_torch, martian_light })
}

/// The dresser feed of one tick (see [`DRESSER_KIND`]).
#[derive(Clone, Debug, PartialEq)]
pub struct HostDresserFeed {
    pub window_open: bool,
    pub in_range: bool,
    pub dresser_active: bool,
    pub male: bool,
    pub npc_chat_text_set: bool,
    pub player_inventory: bool,
    pub chest_open: bool,
    pub npc_shop_open: bool,
    pub talk_npc_set: bool,
    pub in_guide_craft_menu: bool,
    pub voice_variant: i32,
    pub voice_pitch: f32,
    pub dresser_x: i32,
    pub dresser_y: i32,
}

/// Decodes a dresser feed (see [`DRESSER_KIND`]). Rejects a wrong size, a wrong kind, and unknown flag bits in flags2.
pub fn decode_dresser_feed(b: &[u8]) -> Result<HostDresserFeed, String> {
    if b.len() != DRESSER_BYTES {
        return Err(format!("dresser feed is {} bytes, want {DRESSER_BYTES}", b.len()));
    }
    if b[0] != DRESSER_KIND {
        return Err(format!("dresser feed kind {:#x}, want {DRESSER_KIND:#x}", b[0]));
    }
    if b[2] & !3 != 0 {
        return Err(format!("dresser feed flags2 {:#x} have unknown bits", b[2]));
    }
    if b[3] != 0 {
        return Err("dresser feed reserved byte is not zero".into());
    }
    let i32_at = |at: usize| i32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let f1 = b[1];
    Ok(HostDresserFeed {
        window_open: f1 & 1 != 0,
        in_range: f1 & 2 != 0,
        dresser_active: f1 & 4 != 0,
        male: f1 & 8 != 0,
        npc_chat_text_set: f1 & 16 != 0,
        player_inventory: f1 & 32 != 0,
        chest_open: f1 & 64 != 0,
        npc_shop_open: f1 & 128 != 0,
        talk_npc_set: b[2] & 1 != 0,
        in_guide_craft_menu: b[2] & 2 != 0,
        voice_variant: i32_at(4),
        voice_pitch: f32::from_bits(i32_at(8) as u32),
        dresser_x: i32_at(12),
        dresser_y: i32_at(16),
    })
}

/// Plan 72, 10a.7 item 3 (boss bars, no bump): the boss feed, a down-frame before the snapshot, kind u8 = 0x87. Header (8 bytes):
/// kind, a flags byte (offset 1: bit 0 `NPC.IsDeerclopsHostile()`, bit 1 the local player's `ZoneTowerSolar`, bit 2
/// `ZoneTowerVortex`, bit 3 `ZoneTowerNebula`, bit 4 `ZoneTowerStardust`; bits 5-7 zero), two zero bytes, the NPC slot count u16
/// (offset 4), the reference key count u16 (offset 6). Then one 20-byte row per
/// NPC slot: active u8 (0 or 1), three zero bytes, `netID` i32 (offset 4), `scale` f32 bits (offset 8),
/// `statsAreScaledForThisManyPlayers` i32 (offset 12), `difficulty` f32 bits (offset 16). Then one 56-byte key per distinct spawn
/// key of an active NPC: `scale` f32 bits, players i32, difficulty f32 bits, then the reference `lifeMax` of each of
/// [`BOSS_REFERENCE_TYPES`] (i32 x 11): `NPC.SetDefaults(type, spawnParams).lifeMax`. Sent every tick.
pub const BOSS_KIND: u8 = 0x87;
pub const BOSS_HEADER_BYTES: usize = 8;
pub const BOSS_SLOT_BYTES: usize = 20;
pub const BOSS_KEY_BYTES: usize = 56;
/// The NPC types whose reference lifeMax the bars read (`BigProgressBarSystem` and its bars, plan 72 item 3): Brain of Cthulhu's
/// creeper (267), Eater of Worlds' segment (14), the Golem's head and fist (245, 246), Moon Lord's pieces (398, 396, 397), the
/// Martian saucer's (395, 394, 393) and the Pirate ship's cannon (492).
pub const BOSS_REFERENCE_TYPES: [i32; 11] = [267, 14, 245, 246, 398, 396, 397, 395, 394, 393, 492];
/// The bound of the slot count and of the key count the decoder accepts (`Main.maxNPCs` is 200).
pub const BOSS_MAX_SLOTS: usize = 512;
pub const BOSS_MAX_KEYS: usize = 512;

/// `NPC.GetMatchingSpawnParams()`: the scale, the player count and the difficulty the reference dummies are set with.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HostSpawnKey {
    pub scale: f32,
    pub players: i32,
    pub difficulty: f32,
}

/// One NPC slot of the boss feed (index = `Main.npc` index): active, the `netID`, and the spawn key the NPC holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HostBossSlot {
    pub active: bool,
    pub net_id: i32,
    pub spawn: HostSpawnKey,
}

/// The reference lifeMax values of one spawn key, in [`BOSS_REFERENCE_TYPES`] order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HostBossKey {
    pub spawn: HostSpawnKey,
    pub life_max: [i32; BOSS_REFERENCE_TYPES.len()],
}

/// The boss feed of one tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HostBossFeed {
    pub slots: Vec<HostBossSlot>,
    pub keys: Vec<HostBossKey>,
    /// `NPC.IsDeerclopsHostile()` (header flags bit 0).
    pub deerclops_hostile: bool,
    /// The local player's `ZoneTowerSolar`, `ZoneTowerVortex`, `ZoneTowerNebula`, `ZoneTowerStardust` (header flags bits 1-4).
    pub zone_solar: bool,
    pub zone_vortex: bool,
    pub zone_nebula: bool,
    pub zone_stardust: bool,
}

/// The header flags byte of the boss feed (see [`BOSS_KIND`]'s layout).
pub const BOSS_FLAG_DEERCLOPS: u8 = 1 << 0;
pub const BOSS_FLAG_ZONE_SOLAR: u8 = 1 << 1;
pub const BOSS_FLAG_ZONE_VORTEX: u8 = 1 << 2;
pub const BOSS_FLAG_ZONE_NEBULA: u8 = 1 << 3;
pub const BOSS_FLAG_ZONE_STARDUST: u8 = 1 << 4;
const BOSS_FLAGS_MASK: u8 = 0x1f;

impl HostBossFeed {
    /// `NPC.SetDefaults(ty, spawn).lifeMax` as the host computed it: the value for `ty` under the key equal to `spawn` (bit
    /// for bit on the floats). `None` when the type is not one of [`BOSS_REFERENCE_TYPES`] or the key is not in the feed.
    pub fn reference_life_max(&self, ty: i32, spawn: HostSpawnKey) -> Option<i32> {
        let t = BOSS_REFERENCE_TYPES.iter().position(|&r| r == ty)?;
        self.keys.iter().find(|k| same_key(k.spawn, spawn)).map(|k| k.life_max[t])
    }
}

/// Bit-exact equality of two spawn keys (the host and the client compare the same float bits).
pub fn same_key(a: HostSpawnKey, b: HostSpawnKey) -> bool {
    a.scale.to_bits() == b.scale.to_bits() && a.players == b.players && a.difficulty.to_bits() == b.difficulty.to_bits()
}

/// Encodes a boss feed payload (the frame adds the length with [`encode_frame`]). Rejects more slots or keys than the bounds, a
/// row that is not 0 or 1 active, and a negative lifeMax.
pub fn encode_boss_feed(f: &HostBossFeed) -> Result<Vec<u8>, String> {
    if f.slots.len() > BOSS_MAX_SLOTS || f.keys.len() > BOSS_MAX_KEYS {
        return Err(format!("boss feed: {} slots and {} keys, the most is {BOSS_MAX_SLOTS} and {BOSS_MAX_KEYS}", f.slots.len(), f.keys.len()));
    }
    let mut b = vec![0u8; BOSS_HEADER_BYTES];
    b[0] = BOSS_KIND;
    b[1] = (if f.deerclops_hostile { BOSS_FLAG_DEERCLOPS } else { 0 })
        | (if f.zone_solar { BOSS_FLAG_ZONE_SOLAR } else { 0 })
        | (if f.zone_vortex { BOSS_FLAG_ZONE_VORTEX } else { 0 })
        | (if f.zone_nebula { BOSS_FLAG_ZONE_NEBULA } else { 0 })
        | (if f.zone_stardust { BOSS_FLAG_ZONE_STARDUST } else { 0 });
    b[4..6].copy_from_slice(&(f.slots.len() as u16).to_le_bytes());
    b[6..8].copy_from_slice(&(f.keys.len() as u16).to_le_bytes());
    for s in &f.slots {
        let mut row = [0u8; BOSS_SLOT_BYTES];
        row[0] = s.active as u8;
        row[4..8].copy_from_slice(&s.net_id.to_le_bytes());
        row[8..12].copy_from_slice(&s.spawn.scale.to_bits().to_le_bytes());
        row[12..16].copy_from_slice(&s.spawn.players.to_le_bytes());
        row[16..20].copy_from_slice(&s.spawn.difficulty.to_bits().to_le_bytes());
        b.extend_from_slice(&row);
    }
    for k in &f.keys {
        if k.life_max.iter().any(|&m| m < 0) {
            return Err("boss feed: a negative reference lifeMax".into());
        }
        b.extend_from_slice(&k.spawn.scale.to_bits().to_le_bytes());
        b.extend_from_slice(&k.spawn.players.to_le_bytes());
        b.extend_from_slice(&k.spawn.difficulty.to_bits().to_le_bytes());
        for m in &k.life_max {
            b.extend_from_slice(&m.to_le_bytes());
        }
    }
    Ok(b)
}

/// Whether a payload is a boss feed (dispatch on the type byte).
pub fn is_boss_payload(p: &[u8]) -> bool {
    p.first() == Some(&BOSS_KIND)
}

/// Decodes a boss feed payload. Checks the type byte, the zero bytes, the counts against the bounds, the exact length, the
/// active flags (0 or 1) and the lifeMax values (never negative).
pub fn decode_boss_feed(b: &[u8]) -> Result<HostBossFeed, String> {
    if b.len() < BOSS_HEADER_BYTES {
        return Err(format!("boss feed of {} bytes, the header is {BOSS_HEADER_BYTES}", b.len()));
    }
    if b[0] != BOSS_KIND {
        return Err(format!("boss feed kind {:#x}, want {BOSS_KIND:#x}", b[0]));
    }
    if b[1] & !BOSS_FLAGS_MASK != 0 {
        return Err(format!("boss feed: flags {:#x} have bits past the five defined", b[1]));
    }
    if b[2..4] != [0, 0] {
        return Err("boss feed: the reserved bytes 2-3 are not zero".into());
    }
    let slots = u16::from_le_bytes([b[4], b[5]]) as usize;
    let keys = u16::from_le_bytes([b[6], b[7]]) as usize;
    if slots > BOSS_MAX_SLOTS || keys > BOSS_MAX_KEYS {
        return Err(format!("boss feed: {slots} slots and {keys} keys, the most is {BOSS_MAX_SLOTS} and {BOSS_MAX_KEYS}"));
    }
    let want = BOSS_HEADER_BYTES + slots * BOSS_SLOT_BYTES + keys * BOSS_KEY_BYTES;
    if b.len() != want {
        return Err(format!("boss feed of {} bytes, {slots} slots and {keys} keys need {want}", b.len()));
    }
    let i32_at = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let f32_at = |o: usize| f32::from_bits(i32_at(o) as u32);
    let mut out = HostBossFeed {
        deerclops_hostile: b[1] & BOSS_FLAG_DEERCLOPS != 0,
        zone_solar: b[1] & BOSS_FLAG_ZONE_SOLAR != 0,
        zone_vortex: b[1] & BOSS_FLAG_ZONE_VORTEX != 0,
        zone_nebula: b[1] & BOSS_FLAG_ZONE_NEBULA != 0,
        zone_stardust: b[1] & BOSS_FLAG_ZONE_STARDUST != 0,
        ..HostBossFeed::default()
    };
    for i in 0..slots {
        let o = BOSS_HEADER_BYTES + i * BOSS_SLOT_BYTES;
        let active = match b[o] {
            0 => false,
            1 => true,
            other => return Err(format!("boss feed slot {i}: active flag {other}, want 0 or 1")),
        };
        if b[o + 1..o + 4] != [0, 0, 0] {
            return Err(format!("boss feed slot {i}: the reserved bytes are not zero"));
        }
        out.slots.push(HostBossSlot {
            active,
            net_id: i32_at(o + 4),
            spawn: HostSpawnKey { scale: f32_at(o + 8), players: i32_at(o + 12), difficulty: f32_at(o + 16) },
        });
    }
    let base = BOSS_HEADER_BYTES + slots * BOSS_SLOT_BYTES;
    for k in 0..keys {
        let o = base + k * BOSS_KEY_BYTES;
        let mut life_max = [0i32; BOSS_REFERENCE_TYPES.len()];
        for (t, m) in life_max.iter_mut().enumerate() {
            *m = i32_at(o + 12 + 4 * t);
            if *m < 0 {
                return Err(format!("boss feed key {k}: a negative reference lifeMax {m}"));
            }
        }
        out.keys.push(HostBossKey { spawn: HostSpawnKey { scale: f32_at(o), players: i32_at(o + 4), difficulty: f32_at(o + 8) }, life_max });
    }
    Ok(out)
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

/// Decodes one snapshot payload: the type byte [`SNAP_KIND`], the 8-byte tick, then a snapshot dump. Rejects a type other than
/// [`SNAP_KIND`] (the unprefixed layout of 10a.0 to 10a.6 A1 is one), and any version other than [`SNAP_VERSION`].
pub fn decode_down(payload: &[u8]) -> Result<SnapshotFrame, String> {
    if payload.first() != Some(&SNAP_KIND) {
        return Err(format!("snapshot frame type {:#x}, want {SNAP_KIND:#x}", payload.first().copied().unwrap_or(0)));
    }
    let (head, dump) = payload.split_at_checked(SNAP_HEADER_BYTES).ok_or("snapshot frame shorter than its header")?;
    let tick = u64::from_le_bytes(head[1..].try_into().map_err(|_| "tick header")?);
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
    Ok(SnapshotFrame { tick, version, rows, snapshot, side: None, banners: None, nearby: None, ui_feed: None, boss: None, npc_choices: None, popups: None, hair: None, dresser: None, visual: None, progress: None, menu_lists: None, creative: None, extras: None, hover: None, hits: None, interact: None, town: None, others: None, looks: None, heard: None, station: None })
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

/// The words of a host command; one in double quotes may have spaces.
pub fn cmd_words(cmd: &str) -> Vec<&str> {
    let (mut words, mut rest) = (vec![], cmd.trim_start());
    while !rest.is_empty() {
        let (word, after) = match rest.strip_prefix('"') {
            Some(r) => r.split_once('"').unwrap_or((r, "")),
            None => rest.split_once(char::is_whitespace).unwrap_or((rest, "")),
        };
        words.push(word);
        rest = after.trim_start();
    }
    words
}

/// A command that opens no console window on Windows.
pub(crate) fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    c
}

/// The mods make their places in the new world `world` of the saves `saves`; `step` hears each step, `stop` is asked meanwhile. False: stopped.
pub fn finish_world(world: &str, saves: &str, step: impl Fn(&str, i32) + Send, stop: impl Fn() -> bool) -> Result<bool, String> {
    let cmd = std::env::var(ENV_HOST_CMD).map_err(|_| format!("{ENV_HOST_CMD} is not set"))?;
    guard_scratch(world)?;
    guard_scratch(&cmd)?;
    let mut words = with_world(&cmd, world)?;
    let at = words.iter().position(|w| w == "-savedirectory").filter(|i| i + 1 < words.len()).ok_or(format!("{ENV_HOST_CMD} names no -savedirectory"))?;
    words[at + 1] = saves.to_string();
    words.push(trs_game::host::FINISH.into());
    let mut child = quiet(&words[0]).args(&words[1..]).stdin(Stdio::null()).stdout(Stdio::piped()).spawn().map_err(|e| format!("starting {}: {e}", words[0]))?;
    let lines = child.stdout.take().map(|o| io::BufRead::lines(io::BufReader::new(o)));
    std::thread::scope(|s| {
        s.spawn(move || {
            for l in lines.into_iter().flatten().map_while(Result::ok) {
                match l.strip_prefix("[STEP] ").and_then(|l| l.split_once('\t')) {
                    Some((name, n)) => step(name, n.parse().unwrap_or(1)),
                    None => eprintln!("{l}"),
                }
            }
        });
        loop {
            match child.try_wait() {
                Ok(Some(end)) if end.success() => return Ok(true),
                Ok(Some(end)) => return Err(format!("the mods did not finish the world ({end})")),
                Ok(None) if !stop() => std::thread::sleep(Duration::from_millis(50)),
                other => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return other.map(|_| false).map_err(|e| e.to_string());
                }
            }
        }
    })
}

/// The value after `flag` in a host command.
pub fn cmd_value<'a>(cmd: &'a str, flag: &str) -> Option<&'a str> {
    cmd_words(cmd).into_iter().skip_while(|w| *w != flag).nth(1)
}

/// The host command's words with `world` as its `-world`.
fn with_world(cmd: &str, world: &str) -> Result<Vec<String>, String> {
    let mut words: Vec<String> = cmd_words(cmd).into_iter().map(String::from).collect();
    let at = words.iter().position(|w| w == "-world").filter(|i| i + 1 < words.len()).ok_or(format!("{ENV_HOST_CMD} names no -world"))?;
    words[at + 1] = world.to_string();
    Ok(words)
}

/// The words with the folder of the saves of games with mods (plan 82, 14e-1) in the place of vanilla's.
fn with_mods(mut words: Vec<String>) -> Result<Vec<String>, String> {
    let at = words.iter().position(|w| w == "-savedirectory").filter(|i| i + 1 < words.len()).ok_or(format!("{ENV_HOST_CMD} names no -savedirectory"))?;
    words[at + 1] = std::path::Path::new(&words[at + 1]).join(trs_game::mods::manage::MODDED).to_string_lossy().into_owned();
    Ok(words)
}

/// The host command's words with a server and a character in place of `-world`.
fn with_join(cmd: &str, address: &str, character: &str) -> Result<Vec<String>, String> {
    let mut words = with_world(cmd, "")?;
    let at = words.iter().position(|w| w == "-world").expect("with_world has found it");
    words.splice(at..at + 2, ["-join", address, "-character", character].map(String::from));
    Ok(words)
}

/// A running host and its connection. Dropping it kills the host by its PID (the child handle; never by name).
pub struct HostLink {
    child: Child,
    stream: TcpStream,
    port: u16,
    frames: u64,
    tiles: TileStats,
    /// Plan 72, 10a.6 A2: the last nearby chests block read (kept until the host sends a new one, as the host sends only changes).
    nearby: Option<Vec<NearbyChest>>,
    /// Plan 72, 10a.11: the pointer sent before each input frame (none until the client sets one).
    aim: Option<Aim>,
    /// Plan 72, 10a.12: the profile actions queued for the next up-frame (`profile_actions.rs`).
    profile: Vec<crate::profile_actions::ProfileAction>,
    /// Plan 72, 10b-13: the client action frames (kind 0x93, `town_client.rs`) for the next up-frame.
    actions: Vec<Vec<u8>>,
    /// Plan 72, 10a.11 follow-up 7d: chunk-aligned tile requests go out as delta requests.
    tile_delta: bool,
}

impl HostLink {
    /// Queues a profile action for the next up-frame (the host runs it at the start of its next tick).
    pub fn queue_profile(&mut self, a: crate::profile_actions::ProfileAction) {
        self.profile.push(a);
    }

    /// Queues a client action frame for the next up-frame.
    pub fn queue_action(&mut self, f: Vec<u8>) {
        self.actions.push(f);
    }

    /// Sets the pointer sent with every following tick (the aim frame, [`AIM_KIND`]).
    /// Plan 72, 10a.11 follow-up 7d: from now on a chunk-aligned request goes out as a delta request (the host answers only the chunks that
    /// changed since it last sent them); the caller keeps every chunk it has ever been sent (the cache is world sized). The priming 1 x 1
    /// request is not aligned to a chunk size, so it stays a full request.
    pub fn set_tile_delta(&mut self, on: bool) {
        self.tile_delta = on;
    }

    pub fn set_aim(&mut self, a: Aim) {
        self.aim = Some(a);
    }

    /// Starts the host named by `TRS_HOST_CMD` on `port` and connects to it.
    pub fn spawn(port: u16) -> Result<Self, String> {
        let cmd = std::env::var(ENV_HOST_CMD).map_err(|_| format!("{ENV_HOST_CMD} is not set (the host command, on a scratch copy)"))?;
        Self::spawn_with(&cmd, port)
    }

    /// Plan 74, 15-9b: starts the host of `TRS_HOST_CMD` with another world; `modded`: as a game with mods.
    pub fn spawn_world(port: u16, world: &str, modded: bool) -> Result<Self, String> {
        let cmd = std::env::var(ENV_HOST_CMD).map_err(|_| format!("{ENV_HOST_CMD} is not set (the host command, on a scratch copy)"))?;
        guard_scratch(world)?;
        guard_scratch(&cmd)?;
        let words = with_world(&cmd, world)?;
        Self::spawn_args(if modded { with_mods(words)? } else { words }.into_iter(), port, "")
    }

    /// Plan 76, 13-5: a host that joins the server at `address`; returns when its world is there.
    pub fn spawn_join(port: u16, address: &str, password: &str, character: &str, modded: bool, online: &crate::online::Online) -> Result<Self, String> {
        let cmd = std::env::var(ENV_HOST_CMD).map_err(|_| format!("{ENV_HOST_CMD} is not set (the host command, on a scratch copy)"))?;
        guard_scratch(character)?;
        guard_scratch(&cmd)?;
        let words = with_join(&cmd, address, character)?;
        let words = if modded { with_mods(words)? } else { words };
        let mut link = Self::spawn_args(words.into_iter(), port, password)?;
        loop {
            let frame = match read_frame(&mut link.stream) {
                Ok(f) => f,
                Err(e) => return Err(link.host_error("joining", &e)),
            };
            if online.heard(&frame)? {
                return Ok(link);
            }
        }
    }

    /// Starts `cmd` (program and arguments, see [`cmd_words`]) on `port`, then connects.
    pub fn spawn_with(cmd: &str, port: u16) -> Result<Self, String> {
        guard_scratch(cmd)?;
        Self::spawn_args(cmd_words(cmd).into_iter().map(String::from), port, "")
    }

    fn spawn_args(mut parts: impl Iterator<Item = String>, port: u16, password: &str) -> Result<Self, String> {
        let program = parts.next().ok_or_else(|| format!("{ENV_HOST_CMD} is empty"))?;
        let why = std::env::temp_dir().join(format!("trs-host-{}-{port}.txt", std::process::id()));
        let _ = std::fs::remove_file(&why);
        let mut child = quiet(&program)
            .args(parts)
            .env("TRS_HOST_WHY", &why)
            .env(ENV_HOST_PORT, port.to_string())
            .env("SIM_INTERFACE", "1")
            .env("TRS_JOIN_PASSWORD", password)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("starting {program}: {e}"))?;
        match connect(port, &mut child) {
            Ok(stream) => Ok(Self { child, stream, port, frames: 0, tiles: TileStats::default(), nearby: None, aim: None, profile: Vec::new(), actions: Vec::new(), tile_delta: false }),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                // Why it did not start, in its own words.
                let said = std::fs::read_to_string(&why).unwrap_or_default();
                let _ = std::fs::remove_file(&why);
                Err(if said.is_empty() { e } else { said })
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

    /// Plan 72, 10a.6 A2: the nearby chests the host last sent (the containers vanilla's crafting reads; `None` until the first
    /// block). The host sends a block only when its bytes change, so this is the state at the latest tick the host reported.
    pub fn nearby(&self) -> Option<&[NearbyChest]> {
        self.nearby.as_deref()
    }

    /// The client-side tile request timing so far.
    pub fn tile_stats(&self) -> TileStats {
        self.tiles
    }

    /// Plan 72, 10a.4: asks the host for `rect` (between the snapshot read and the input write, so the host answers before its
    /// next tick). Returns the decoded block; a response for another rectangle is an error.
    pub fn fetch_tiles(&mut self, rect: TileRect) -> Result<TileBlock, String> {
        let delta = self.tile_delta && rect.x >= 0 && rect.y >= 0 && rect.x % TILE_CHUNK == 0 && rect.y % TILE_CHUNK == 0 && (rect.w > 1 || rect.h > 1);
        let request = if delta { encode_tile_delta_request(rect)? } else { encode_tile_request(rect)? };
        let frame = encode_frame(&request).map_err(|e| e.to_string())?;
        let t = Instant::now();
        if let Err(e) = self.stream.write_all(&frame).and_then(|_| self.stream.flush()) {
            return Err(self.host_error("writing a tile request", &e));
        }
        let payload = match read_frame(&mut self.stream) {
            Ok(p) => p,
            Err(e) => return Err(self.host_error("reading a tile response", &e)),
        };
        let block = if delta { decode_tile_delta(&payload)? } else { decode_tile_response(&payload)? };
        if block.rect != rect {
            return Err(format!("tile response for {:?}, asked for {:?}", block.rect, rect));
        }
        self.tiles.requests += 1;
        self.tiles.tiles += match &block.delta {
            Some(chunks) => chunks.iter().map(|c| c.records.len() as u64).sum::<u64>(),
            None => rect.tiles() as u64,
        };
        self.tiles.bytes += payload.len() as u64 + 4;
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        self.tiles.sum_ms += ms;
        self.tiles.max_ms = self.tiles.max_ms.max(ms);
        Ok(block)
    }

    /// Reads one down-frame (the snapshot of the tick that just ended).
    /// Plan 72, 10a.4: a side block, when the host sent one before the snapshot, is taken into the frame's `side`.
    pub fn read_snapshot(&mut self) -> Result<SnapshotFrame, String> {
        match read_tick_down(&mut self.stream) {
            Err(e) => Err(self.host_error("reading a snapshot frame", &e)),
            Ok(Err(e)) => Err(e),
            Ok(Ok(mut frame)) => {
                crate::online::seat(&mut frame);
                self.frames += 1;
                if let Some(c) = &frame.nearby {
                    self.nearby = Some(c.clone());
                }
                Ok(frame)
            }
        }
    }

    /// Writes one up-frame (the input for the next tick).
    pub fn write_up(&mut self, input: &PlayerLocalInput) -> Result<(), String> {
        for a in std::mem::take(&mut self.profile) {
            let f = encode_frame(&crate::profile_actions::encode_profile(&a)?).map_err(|e| e.to_string())?;
            if let Err(e) = self.stream.write_all(&f) {
                return Err(self.host_error("writing a profile frame", &e));
            }
        }
        for a in std::mem::take(&mut self.actions) {
            let f = encode_frame(&a).map_err(|e| e.to_string())?;
            if let Err(e) = self.stream.write_all(&f) {
                return Err(self.host_error("writing a client action frame", &e));
            }
        }
        if let Some(a) = self.aim {
            let aim = encode_frame(&encode_aim(&a)).map_err(|e| e.to_string())?;
            if let Err(e) = self.stream.write_all(&aim) {
                return Err(self.host_error("writing an aim frame", &e));
            }
        }
        let payload = encode_up(input)?;
        let frame = encode_frame(&payload).map_err(|e| e.to_string())?;
        match self.stream.write_all(&frame).and_then(|_| self.stream.flush()) {
            Ok(()) => Ok(()),
            Err(e) => Err(self.host_error("writing an up-frame", &e)),
        }
    }

    /// One frame of the loop: read the snapshot, then answer with `input` for the next tick.
    pub fn step(&mut self, input: &PlayerLocalInput) -> Result<SnapshotFrame, String> {
        self.step_with(input, None).map(|(frame, _)| frame)
    }

    /// One frame of the loop with an optional tile request (10a.4): the snapshot, then the tiles, then the input.
    pub fn step_with(&mut self, input: &PlayerLocalInput, tiles: Option<TileRect>) -> Result<(SnapshotFrame, Option<TileBlock>), String> {
        let frame = self.read_snapshot()?;
        let block = match tiles {
            Some(rect) => Some(self.fetch_tiles(rect)?),
            None => None,
        };
        self.write_up(input)?;
        Ok((frame, block))
    }

    /// Stops the host by its PID (the child handle) and reaps it.
    pub fn shutdown(&mut self) -> Result<ExitStatus, String> {
        let _ = self.child.kill();
        self.child.wait().map_err(|e| format!("waiting for the host: {e}"))
    }
}

impl Drop for HostLink {
    fn drop(&mut self) {
        // The host ends by itself when the connection closes, after it has written what it is saving (`HostTransport.Die`). It is stopped only
        // when that takes far longer than any save.
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
        let deadline = Instant::now() + SAVE_TIMEOUT;
        while Instant::now() < deadline {
            match self.child.try_wait() {
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                _ => return,
            }
        }
        eprintln!("[client] the host did not end within {SAVE_TIMEOUT:?}: stopped");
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

    /// Plan 74, 15-9b: another world for the same host command.
    #[test]
    fn the_host_command_takes_another_world() {
        let cmd = "/usr/bin/env A=1 host -world /s/Worlds/a.wld -savedirectory /s -port 7";
        assert_eq!((cmd_value(cmd, "-savedirectory"), cmd_value(cmd, "-nothing")), (Some("/s"), None));
        assert_eq!(with_world(cmd, "/s/Worlds/b c.wld").unwrap().join("|"), "/usr/bin/env|A=1|host|-world|/s/Worlds/b c.wld|-savedirectory|/s|-port|7");
        assert_eq!(with_join(cmd, "h:1", "/s/P l/a.plr").unwrap().join("|"), "/usr/bin/env|A=1|host|-join|h:1|-character|/s/P l/a.plr|-savedirectory|/s|-port|7");
        let quoted = "\"/a b/host\" -world \"/s/x y.wld\" -savedirectory /s";
        assert_eq!(cmd_words(quoted).join("|"), "/a b/host|-world|/s/x y.wld|-savedirectory|/s");
        assert_eq!(cmd_value(quoted, "-world"), Some("/s/x y.wld"));
        assert!(with_world("host -port 7", "b").is_err() && with_world("host -world", "b").is_err());
    }

    #[test]
    fn the_aim_frame_round_trips_and_is_20_bytes_of_kind_0x90() {
        let a = Aim { mouse: [640, -3], world: [1234.5, 99.25] };
        let b = encode_aim(&a);
        assert_eq!(b.len(), AIM_BYTES);
        assert_eq!(&b[..4], &[0x90, 0, 0, 0]);
        assert_eq!(decode_aim(&b).unwrap(), a);
        assert!(decode_aim(&b[..19]).is_err());
        let mut bad = b.clone();
        bad[0] = TILE_REQUEST_KIND;
        assert!(decode_aim(&bad).is_err());
    }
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

    /// A down-frame payload: the type byte, the tick header, then the dump.
    fn down_payload(tick: u64, dump: &[u8]) -> Vec<u8> {
        let mut p = vec![SNAP_KIND];
        p.extend_from_slice(&tick.to_le_bytes());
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
    fn down_frame_has_a_type_byte_then_eight_little_endian_tick_bytes_then_the_dump() {
        let dump = empty_dump(SNAP_VERSION);
        let payload = down_payload(7, &dump);
        assert_eq!(payload.len(), SNAP_HEADER_BYTES + dump.len());
        assert_eq!(payload[0], 0x80);
        assert_eq!(&payload[1..9], &7u64.to_le_bytes());
        assert_eq!(&payload[9..], &dump[..]);
    }

    #[test]
    fn a_down_frame_without_the_snapshot_type_byte_is_rejected() {
        // The 10a.0 to 10a.6 A1 layout (tick, then dump, no type byte) is refused, not read as a snapshot.
        let dump = empty_dump(SNAP_VERSION);
        let mut old = 7u64.to_le_bytes().to_vec();
        old.extend_from_slice(&dump);
        assert!(decode_down(&old).is_err());
        let err = read_tick_down(&mut std::io::Cursor::new(encode_frame(&old).unwrap())).unwrap().err().unwrap();
        assert!(err.contains("not known"), "{err}");
    }

    #[test]
    fn unknown_misplaced_and_empty_down_types_are_protocol_errors() {
        let dump = empty_dump(SNAP_VERSION);
        for payload in [vec![0x55u8, 1, 2, 3], vec![TILE_RESPONSE_KIND, 0, 0, 0]] {
            let err = read_tick_down(&mut std::io::Cursor::new(encode_frame(&payload).unwrap())).unwrap().err().unwrap();
            assert!(err.contains("type") || err.contains("tile response"), "{err}");
        }
        let err = read_tick_down(&mut std::io::Cursor::new(encode_frame(&[]).unwrap())).unwrap().err().unwrap();
        assert!(err.contains("empty"), "{err}");
        // A truncated snapshot (type byte but no tick) and a truncated side or banner block are errors, not a read as another kind.
        let err = read_tick_down(&mut std::io::Cursor::new(encode_frame(&[SNAP_KIND, 1, 2]).unwrap())).unwrap().err().unwrap();
        assert!(err.contains("shorter"), "{err}");
        let mut short_side = encode_side(&sample_side());
        short_side.truncate(SIDE_BYTES - 1);
        let err = read_tick_down(&mut std::io::Cursor::new(encode_frame(&short_side).unwrap())).unwrap().err().unwrap();
        assert!(err.contains("side block"), "{err}");
        let mut short_banners = encode_banners(&sample_banners()).unwrap();
        short_banners.push(0);
        let err = read_tick_down(&mut std::io::Cursor::new(encode_frame(&short_banners).unwrap())).unwrap().err().unwrap();
        assert!(err.contains("banner block"), "{err}");
        let mut snap = down_payload(2, &dump);
        snap.truncate(SNAP_HEADER_BYTES - 1);
        assert!(decode_down(&snap).is_err());
    }

    /// A block for `rect` whose records carry their tile index in the type field (so order is checked).
    fn sample_block(rect: TileRect) -> TileBlock {
        let records = (0..rect.tiles())
            .map(|k| TileRecord {
                tile_type: (k as u16).wrapping_mul(3),
                wall: k as u16,
                liquid: (k % 256) as u8,
                s_header: 0x20 | (k as u16 & 0x7f),
                b_header: 1,
                b_header2: 2,
                b_header3: 3,
                frame_x: -(k as i16),
                frame_y: 18,
                present: 1,
                reserved: 0,
            })
            .collect();
        TileBlock { rect, world_w: 4200, world_h: 1200, records, delta: None }
    }

    #[test]
    fn tile_request_layout_is_twenty_bytes_kind_one() {
        let rect = TileRect { x: -4, y: 1000, w: 60, h: 34 };
        let b = encode_tile_request(rect).unwrap();
        assert_eq!(b.len(), TILE_REQUEST_BYTES);
        assert_eq!(b[0], 1);
        assert_eq!(&b[1..4], &[0, 0, 0]);
        assert_eq!(&b[4..8], &(-4i32).to_le_bytes());
        assert_eq!(&b[16..20], &34i32.to_le_bytes());
        assert_eq!(decode_tile_request(&b).unwrap(), rect);
        // The request is not the 80-byte input frame: the host tells them apart by length.
        assert_ne!(b.len(), UP_PAYLOAD_BYTES);
    }

    #[test]
    fn tile_request_rejects_empty_and_oversize_rectangles() {
        assert!(encode_tile_request(TileRect { x: 0, y: 0, w: 0, h: 5 }).is_err());
        assert!(encode_tile_request(TileRect { x: 0, y: 0, w: 513, h: 1 }).is_err());
        assert!(encode_tile_request(TileRect { x: 0, y: 0, w: 512, h: 513 }).is_err());
        assert!(encode_tile_request(TileRect { x: 0, y: 0, w: 512, h: 512 }).is_ok());
        let mut b = encode_tile_request(TileRect { x: 0, y: 0, w: 1, h: 1 }).unwrap();
        b[0] = 9;
        assert!(decode_tile_request(&b).is_err());
    }

    #[test]
    fn tile_record_is_sixteen_bytes_and_round_trips() {
        assert_eq!(std::mem::size_of::<TileRecord>(), TILE_RECORD_BYTES);
        let r = TileRecord { tile_type: 0xBEEF, wall: 7, liquid: 255, s_header: 0x8820, b_header: 3, b_header2: 0, b_header3: 9, frame_x: -18, frame_y: 36, present: 1, reserved: 0 };
        let b = encode_record(&r);
        assert_eq!(&b[0..2], &0xBEEFu16.to_le_bytes());
        assert_eq!(b[14], 1);
        assert_eq!(decode_record(&b), r);
    }

    #[test]
    fn tile_response_round_trips_and_keeps_record_order() {
        let rect = TileRect { x: 10, y: 20, w: 5, h: 3 };
        let block = sample_block(rect);
        let payload = encode_tile_response(&block).unwrap();
        assert_eq!(payload.len(), TILE_RESPONSE_HEADER_BYTES + 15 * TILE_RECORD_BYTES);
        assert_eq!(payload[0], TILE_RESPONSE_KIND);
        let back = decode_tile_response(&payload).unwrap();
        assert_eq!(back, block);
        // Through the framing: a response is one length-prefixed frame.
        let framed = encode_frame(&payload).unwrap();
        assert_eq!(decode_tile_response(&read_frame(&mut OneByte(&framed)).unwrap()).unwrap(), block);
    }

    #[test]
    fn tile_response_rejects_wrong_kind_length_and_count() {
        let rect = TileRect { x: 0, y: 0, w: 2, h: 2 };
        let mut payload = encode_tile_response(&sample_block(rect)).unwrap();
        payload.pop();
        assert!(decode_tile_response(&payload).is_err());
        let mut payload = encode_tile_response(&sample_block(rect)).unwrap();
        payload[0] = 0x80;
        assert!(decode_tile_response(&payload).is_err());
        let short = TileBlock { rect, world_w: 1, world_h: 1, records: vec![TileRecord::default()], delta: None };
        assert!(encode_tile_response(&short).is_err());
    }

    /// A side block with every field set to a value of its own (the flags mixed, set_bg and tree tops non-zero, the bank totals set).
    fn sample_side() -> HostSide {
        HostSide {
            dungeon_y: -40,
            drunk_world: true,
            remix_world: false,
            infected_seed: true,
            dual_dungeons_seed: false,
            skyblock_low_tiles: true,
            tenth_anniversary_world: false,
            more_lightning_seed: true,
            no_lightning_seed: false,
            header_bg: trs_world::HeaderBg {
                world_id: 77,
                moon_type: 4,
                tree_x: [1, 2, 3],
                tree_style: [5, 6, 7, 8],
                cave_back_x: [9, 10, 11],
                cave_back_style: [12, 13, 14, 15],
                ice_back_style: 16,
                jungle_back_style: 17,
                hell_back_style: 18,
                set_bg: Some([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]),
                tree_tops: [20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32],
            },
            bank_coins: [1_000_005, 20_000, 0, 300],
        }
    }

    #[test]
    fn side_block_layout_is_180_bytes_with_the_offsets_of_the_plan() {
        let b = encode_side(&sample_side());
        assert_eq!(SIDE_BYTES, 180);
        assert_eq!(SIDE_BANK_COINS_AT, 148);
        assert_eq!(b.len(), SIDE_BYTES);
        assert_eq!(b[0], 0x82);
        assert_eq!(&b[1..4], &[0, 0, 0]);
        assert_eq!(&b[4..8], &(-40i32).to_le_bytes());
        assert_eq!(b[8], 0x55, "drunk, infected, skyblock and more-lightning bits");
        assert_eq!(b[9], 1);
        assert_eq!(b[10], 4);
        assert_eq!(&b[11..15], &77i32.to_le_bytes());
        assert_eq!(&b[15..19], &1i32.to_le_bytes());
        assert_eq!(&b[71..75], &16i32.to_le_bytes());
        assert_eq!(&b[83..96], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]);
        assert_eq!(&b[96..100], &20i32.to_le_bytes());
        assert_eq!(&b[144..148], &32i32.to_le_bytes());
        assert_eq!(&b[148..156], &1_000_005i64.to_le_bytes(), "piggy");
        assert_eq!(&b[156..164], &20_000i64.to_le_bytes(), "safe");
        assert_eq!(&b[164..172], &0i64.to_le_bytes(), "forge");
        assert_eq!(&b[172..180], &300i64.to_le_bytes(), "void vault");
    }

    #[test]
    fn side_block_round_trips_and_keeps_every_field() {
        let s = sample_side();
        assert_eq!(decode_side(&encode_side(&s)).unwrap(), s);
        let mut none = sample_side();
        none.header_bg.set_bg = None;
        let b = encode_side(&none);
        assert_eq!(b[9], 0);
        assert_eq!(decode_side(&b).unwrap().header_bg.set_bg, None);
    }

    #[test]
    fn side_block_decode_rejects_bad_length_kind_reserved_and_set_bg_byte() {
        let good = encode_side(&sample_side());
        assert!(decode_side(&good[..179]).unwrap_err().contains("179"));
        assert!(decode_side(&good[..147]).unwrap_err().contains("147"), "the old 148-byte block is refused");
        let mut negative = good.clone();
        negative[156..164].copy_from_slice(&(-1i64).to_le_bytes());
        assert!(decode_side(&negative).unwrap_err().contains("bank coin total 1"));
        let mut long = good.clone();
        long.push(0);
        assert!(decode_side(&long).is_err());
        let mut kind = good.clone();
        kind[0] = 0x81;
        assert!(decode_side(&kind).unwrap_err().contains("kind"));
        let mut reserved = good.clone();
        reserved[2] = 1;
        assert!(decode_side(&reserved).unwrap_err().contains("reserved"));
        let mut valid = good.clone();
        valid[9] = 2;
        assert!(decode_side(&valid).unwrap_err().contains("set_bg"));
    }

    #[test]
    fn a_tick_reads_its_side_block_before_the_snapshot() {
        let side = sample_side();
        let dump = empty_dump(SNAP_VERSION);
        let mut wire = encode_frame(&encode_side(&side)).unwrap();
        wire.extend(encode_frame(&down_payload(9, &dump)).unwrap());
        let frame = read_tick_down(&mut std::io::Cursor::new(wire)).unwrap().unwrap();
        assert_eq!(frame.tick, 9);
        assert_eq!(frame.side, Some(side));
    }

    #[test]
    fn a_snapshot_without_a_side_block_has_none_and_two_blocks_are_an_error() {
        let dump = empty_dump(SNAP_VERSION);
        let frame = read_tick_down(&mut std::io::Cursor::new(encode_frame(&down_payload(3, &dump)).unwrap())).unwrap().unwrap();
        assert_eq!(frame.side, None);
        let block = encode_frame(&encode_side(&sample_side())).unwrap();
        let mut two = block.clone();
        two.extend(block);
        two.extend(encode_frame(&down_payload(4, &dump)).unwrap());
        let err = read_tick_down(&mut std::io::Cursor::new(two)).unwrap().err().unwrap();
        assert!(err.contains("two side blocks"), "{err}");
    }

    #[test]
    fn a_tick_reads_the_nearby_block_between_the_banners_and_the_snapshot() {
        let dump = empty_dump(SNAP_VERSION);
        let nearby = terraria_rs::sim::nearby::encode_nearby(&[12, 40], 12);
        let mut wire = encode_frame(&encode_side(&sample_side())).unwrap();
        wire.extend(encode_frame(&encode_banners(&sample_banners()).unwrap()).unwrap());
        wire.extend(encode_frame(&nearby).unwrap());
        wire.extend(encode_frame(&down_payload(11, &dump)).unwrap());
        let frame = read_tick_down(&mut std::io::Cursor::new(wire)).unwrap().unwrap();
        assert_eq!(frame.tick, 11);
        assert!(frame.side.is_some() && frame.banners.is_some());
        let got = frame.nearby.expect("a nearby block");
        assert_eq!(got.iter().map(|c| (c.key, c.open, c.bank)).collect::<Vec<_>>(), vec![(12, true, false), (40, false, false)]);
        // A tick without the block has none (the client keeps its last one).
        let frame = read_tick_down(&mut std::io::Cursor::new(encode_frame(&down_payload(12, &dump)).unwrap())).unwrap().unwrap();
        assert!(frame.nearby.is_none());
        // Two nearby blocks before one snapshot are a protocol error, as for the side block.
        let block = encode_frame(&nearby).unwrap();
        let mut two = block.clone();
        two.extend(block);
        two.extend(encode_frame(&down_payload(13, &dump)).unwrap());
        let err = read_tick_down(&mut std::io::Cursor::new(two)).unwrap().err().unwrap();
        assert!(err.contains("two nearby chests"), "{err}");
    }

    #[test]
    fn a_malformed_nearby_block_is_a_protocol_error() {
        let dump = empty_dump(SNAP_VERSION);
        let mut bad = terraria_rs::sim::nearby::encode_nearby(&[12], -1);
        bad[2] = 9; // a reserved byte of the header
        let mut wire = encode_frame(&bad).unwrap();
        wire.extend(encode_frame(&down_payload(14, &dump)).unwrap());
        let err = read_tick_down(&mut std::io::Cursor::new(wire)).unwrap().err().unwrap();
        assert!(err.contains("reserved"), "{err}");
    }

    fn sample_banners() -> HostBanners {
        let mut claimable = vec![0u16; BANNER_TYPES];
        let mut new_banner = vec![false; BANNER_TYPES];
        let mut kill_count = vec![0i32; BANNER_TYPES];
        claimable[0] = 1;
        claimable[292] = 65535;
        claimable[9] = 300;
        new_banner[0] = true;
        new_banner[9] = true;
        new_banner[292] = true;
        kill_count[0] = 5;
        kill_count[292] = -7;
        kill_count[150] = 123_456;
        HostBanners { claimable, new_banner, kill_count }
    }

    #[test]
    fn banner_block_layout_is_1799_bytes_with_the_offsets_of_the_plan() {
        let b = encode_banners(&sample_banners()).unwrap();
        assert_eq!(BANNER_BYTES, 4 + 586 + 37 + 1172, "1799 payload bytes");
        assert_eq!(b.len(), BANNER_BYTES);
        assert_eq!(b[0], 0x83);
        assert_eq!(&b[1..4], &[0, 0, 0]);
        assert_eq!(&b[4..6], &1u16.to_le_bytes(), "claimable[0] at offset 4");
        assert_eq!(&b[4 + 2 * 292..4 + 2 * 292 + 2], &65535u16.to_le_bytes(), "claimable[292] at offset 588");
        assert_eq!(b[590], 0b0000_0001, "newBanner[0] is bit 0 of byte 590");
        assert_eq!(b[591], 0b0000_0010, "newBanner[9] is bit 1 of byte 591");
        assert_eq!(b[590 + 36], 0b0001_0000, "newBanner[292] is bit 4 of byte 626");
        assert_eq!(&b[627..631], &5i32.to_le_bytes(), "killCount[0] at offset 627");
        assert_eq!(&b[627 + 4 * 292..627 + 4 * 292 + 4], &(-7i32).to_le_bytes(), "killCount[292] last");
        assert_eq!(b.len(), 627 + 1172);
    }

    #[test]
    fn banner_block_round_trips_every_entry() {
        let h = sample_banners();
        assert_eq!(decode_banners(&encode_banners(&h).unwrap()).unwrap(), h);
        let mut none = sample_banners();
        none.new_banner = vec![false; BANNER_TYPES];
        assert_eq!(decode_banners(&encode_banners(&none).unwrap()).unwrap(), none);
    }

    #[test]
    fn banner_block_decode_rejects_bad_length_kind_reserved_and_spare_bits() {
        let good = encode_banners(&sample_banners()).unwrap();
        assert!(decode_banners(&good[..1798]).unwrap_err().contains("1798"));
        let mut kind = good.clone();
        kind[0] = 0x82;
        assert!(decode_banners(&kind).unwrap_err().contains("kind"));
        let mut reserved = good.clone();
        reserved[3] = 1;
        assert!(decode_banners(&reserved).unwrap_err().contains("reserved"));
        let mut spare = good.clone();
        spare[590 + 36] |= 0b0010_0000; // index 293
        assert!(decode_banners(&spare).unwrap_err().contains("newBanner"));
        assert!(encode_banners(&HostBanners { claimable: vec![0; 3], new_banner: vec![false; 3], kill_count: vec![0; 3] }).is_err());
    }

    #[test]
    fn a_tick_reads_the_banner_block_after_the_side_block_before_the_snapshot() {
        let dump = empty_dump(SNAP_VERSION);
        let mut wire = encode_frame(&encode_side(&sample_side())).unwrap();
        wire.extend(encode_frame(&encode_banners(&sample_banners()).unwrap()).unwrap());
        wire.extend(encode_frame(&down_payload(11, &dump)).unwrap());
        let frame = read_tick_down(&mut std::io::Cursor::new(wire)).unwrap().unwrap();
        assert_eq!(frame.tick, 11);
        assert_eq!(frame.side, Some(sample_side()));
        assert_eq!(frame.banners, Some(sample_banners()));
        let frame = read_tick_down(&mut std::io::Cursor::new(encode_frame(&down_payload(12, &dump)).unwrap())).unwrap().unwrap();
        assert_eq!(frame.banners, None);
        let block = encode_frame(&encode_banners(&sample_banners()).unwrap()).unwrap();
        let mut two = block.clone();
        two.extend(block);
        two.extend(encode_frame(&down_payload(13, &dump)).unwrap());
        let err = read_tick_down(&mut std::io::Cursor::new(two)).unwrap().err().unwrap();
        assert!(err.contains("two banner blocks"), "{err}");
    }

    fn sample_feed() -> HostUiFeed {
        HostUiFeed {
            sign_bubble: true,
            sign_x: 4096,
            sign_y: -48,
            chat: vec![
                HostChatLine { text: "Hi".encode_utf16().collect(), color: [255, 240, 20, 255], width_limit_px: -1, time_left: 600 },
                HostChatLine { text: "ab\u{e9}".encode_utf16().collect(), color: [1, 2, 3, 4], width_limit_px: 300, time_left: 0 },
            ],
        }
    }

    #[test]
    fn ui_feed_layout_is_a_20_byte_header_then_the_lines_at_the_offsets_of_the_plan() {
        let b = encode_ui_feed(&sample_feed()).unwrap();
        // Header: kind, zeros, flags (bit 0 set), zeros, signX 4096, signY -48, two lines.
        assert_eq!(b[0], UI_FEED_KIND);
        assert_eq!(b[1..4], [0, 0, 0]);
        assert_eq!(b[4], 1);
        assert_eq!(b[5..8], [0, 0, 0]);
        assert_eq!(i32_at(&b, 8), 4096);
        assert_eq!(i32_at(&b, 12), -48);
        assert_eq!(b[16..18], [2, 0]);
        assert_eq!(b[18..20], [0, 0]);
        // First line at 20: timeLeft 600, width -1, colour, 2 units "Hi" (H = 0x48, i = 0x69).
        assert_eq!(i32_at(&b, 20), 600);
        assert_eq!(i32_at(&b, 24), -1);
        assert_eq!(b[28..32], [255, 240, 20, 255]);
        assert_eq!(b[32..34], [2, 0]);
        assert_eq!(b[34..38], [0x48, 0, 0x69, 0]);
        // Second line at 38: timeLeft 0, width 300, 3 units.
        assert_eq!(i32_at(&b, 38), 0);
        assert_eq!(i32_at(&b, 42), 300);
        assert_eq!(b[46..50], [1, 2, 3, 4]);
        assert_eq!(b[50..52], [3, 0]);
        assert_eq!(b.len(), 52 + 6);
    }

    #[test]
    fn ui_feed_round_trips_every_field() {
        let f = sample_feed();
        assert_eq!(decode_ui_feed(&encode_ui_feed(&f).unwrap()).unwrap(), f);
        let empty = HostUiFeed::default();
        assert_eq!(encode_ui_feed(&empty).unwrap().len(), UI_FEED_HEADER_BYTES);
        assert_eq!(decode_ui_feed(&encode_ui_feed(&empty).unwrap()).unwrap(), empty);
    }

    #[test]
    fn ui_feed_decode_rejects_bad_kind_reserved_flags_counts_and_values() {
        let good = encode_ui_feed(&sample_feed()).unwrap();
        let mut b = good.clone();
        b[0] = 0x86;
        assert!(decode_ui_feed(&b).is_err(), "kind");
        for at in [1usize, 5, 18] {
            let mut b = good.clone();
            b[at] = 1;
            assert!(decode_ui_feed(&b).unwrap_err().contains("reserved"), "reserved at {at}");
        }
        let mut b = good.clone();
        b[4] = 0b10;
        assert!(decode_ui_feed(&b).unwrap_err().contains("flags"), "unknown flag bit");
        let mut b = good.clone();
        b[16..18].copy_from_slice(&501u16.to_le_bytes());
        assert!(decode_ui_feed(&b).unwrap_err().contains("chat lines"), "more than 500 lines");
        assert!(decode_ui_feed(&good[..30]).unwrap_err().contains("cut short"), "a truncated record");
        let mut b = good.clone();
        b.push(0);
        assert!(decode_ui_feed(&b).unwrap_err().contains("trailing"), "a trailing byte");
        let mut b = good.clone();
        b[20..24].copy_from_slice(&(-1i32).to_le_bytes());
        assert!(decode_ui_feed(&b).unwrap_err().contains("time"), "a negative timer");
        let mut b = good.clone();
        b[24..28].copy_from_slice(&(-2i32).to_le_bytes());
        assert!(decode_ui_feed(&b).unwrap_err().contains("width"), "a width below -1");
        let mut b = good.clone();
        b[32..34].copy_from_slice(&2049u16.to_le_bytes());
        assert!(decode_ui_feed(&b).unwrap_err().contains("units"), "a text over the bound");
        assert!(decode_ui_feed(&good[..10]).is_err(), "a short header");
        let too_many = HostUiFeed { chat: vec![HostChatLine { text: vec![], color: [0; 4], width_limit_px: -1, time_left: 0 }; 501], ..Default::default() };
        assert!(encode_ui_feed(&too_many).is_err(), "encoder: more than 500 lines");
        let long = HostUiFeed { chat: vec![HostChatLine { text: vec![65; 2049], color: [0; 4], width_limit_px: -1, time_left: 0 }], ..Default::default() };
        assert!(encode_ui_feed(&long).is_err(), "encoder: a text over the bound");
    }

    #[test]
    fn a_tick_reads_the_ui_feed_between_the_banners_and_the_snapshot() {
        let dump = empty_dump(SNAP_VERSION);
        let mut wire = encode_frame(&encode_side(&sample_side())).unwrap();
        wire.extend(encode_frame(&encode_banners(&sample_banners()).unwrap()).unwrap());
        wire.extend(encode_frame(&encode_ui_feed(&sample_feed()).unwrap()).unwrap());
        wire.extend(encode_frame(&down_payload(21, &dump)).unwrap());
        let frame = read_tick_down(&mut std::io::Cursor::new(wire)).unwrap().unwrap();
        assert_eq!(frame.tick, 21);
        assert_eq!(frame.ui_feed, Some(sample_feed()));
        let frame = read_tick_down(&mut std::io::Cursor::new(encode_frame(&down_payload(22, &dump)).unwrap())).unwrap().unwrap();
        assert_eq!(frame.ui_feed, None);
        let block = encode_frame(&encode_ui_feed(&sample_feed()).unwrap()).unwrap();
        let mut two = block.clone();
        two.extend(block);
        two.extend(encode_frame(&down_payload(23, &dump)).unwrap());
        let err = read_tick_down(&mut std::io::Cursor::new(two)).unwrap().err().unwrap();
        assert!(err.contains("two ui feeds"), "{err}");
    }

    #[test]
    fn scratch_guard_refuses_originals_and_saves() {
        assert!(guard_scratch("/home/u/.cache/ref-sandbox-1/TerrariaServer.exe").is_err());
        assert!(guard_scratch("/home/u/.local/share/Terraria/host").is_err());
        assert!(guard_scratch("/tmp/scratch/copy-1/TerrariaServer.exe").is_ok());
    }
}

#[cfg(test)]
mod npc_choice_tests {
    use super::*;

    /// One record as `NpcChoiceFeed.Build` writes it: index, flags, tag, coin, colour, text.
    fn record(index: u16, flags: u8, tag: u8, coin: i64, rgba: [u8; 4], text: &str) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&index.to_le_bytes());
        v.push(flags);
        v.push(tag);
        v.extend_from_slice(&coin.to_le_bytes());
        v.extend_from_slice(&rgba);
        let u: Vec<u16> = text.encode_utf16().collect();
        v.extend_from_slice(&(u.len() as u16).to_le_bytes());
        for x in u {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v
    }

    fn list(count: u16, recs: &[u8], talking: bool) -> Vec<u8> {
        let mut b = vec![NPC_CHOICE_KIND, talking as u8, 0, 0];
        b.extend_from_slice(&count.to_le_bytes());
        b.extend_from_slice(&[0, 0]);
        b.extend_from_slice(recs);
        b
    }

    #[test]
    fn a_list_decodes_in_registry_order_with_flags_and_labels() {
        let mut recs = record(4, 1, 0, 0, [0; 4], "Hi");
        recs.extend(record(9, 6, 3, 250, [10, 20, 30, 255], "Shop"));
        let got = decode_npc_choices(&list(2, &recs, true)).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].index, got[0].show_exclamation, got[0].chat_color), (4, true, None));
        assert_eq!(got[0].label, "Hi".encode_utf16().collect::<Vec<u16>>());
        assert_eq!((got[1].index, got[1].coin_value, got[1].tag, got[1].chat_color), (9, 250, 3, Some([10, 20, 30, 255])));
    }

    #[test]
    fn an_empty_list_is_empty_and_bad_input_is_refused() {
        assert!(decode_npc_choices(&list(0, &[], false)).unwrap().is_empty());
        assert!(decode_npc_choices(&list(1, &[], false)).unwrap_err().contains("cut short"));
        let mut bad = list(0, &[], false);
        bad[0] = 0x89;
        assert!(decode_npc_choices(&bad).unwrap_err().contains("kind"));
        assert!(decode_npc_choices(&list(0, &[1], false)).unwrap_err().contains("trailing"));
        let undefined = record(1, 0x08, 0, 0, [0; 4], "x");
        assert!(decode_npc_choices(&list(1, &undefined, false)).unwrap_err().contains("flags"));
        let tag = record(1, 0, 4, 0, [0; 4], "x");
        assert!(decode_npc_choices(&list(1, &tag, false)).unwrap_err().contains("tag"));
    }
}

#[cfg(test)]
mod boss_feed_tests {
    use super::*;

    fn key(scale: f32, players: i32, difficulty: f32) -> HostSpawnKey {
        HostSpawnKey { scale, players, difficulty }
    }

    fn sample() -> HostBossFeed {
        let normal = key(1.0, 1, 1.0);
        let expert = key(1.0, 2, 2.0);
        let mut slots = vec![HostBossSlot::default(); 3];
        slots[1] = HostBossSlot { active: true, net_id: 13, spawn: normal };
        slots[2] = HostBossSlot { active: true, net_id: 125, spawn: expert };
        HostBossFeed {
            slots,
            keys: vec![
                HostBossKey { spawn: normal, life_max: [30, 10, 40, 40, 1000, 1000, 1000, 500, 500, 500, 300] },
                HostBossKey { spawn: expert, life_max: [60, 20, 80, 80, 2000, 2000, 2000, 900, 900, 900, 600] },
            ],
            deerclops_hostile: true,
            zone_solar: false,
            zone_vortex: true,
            zone_nebula: false,
            zone_stardust: true,
        }
    }

    #[test]
    fn boss_layout_is_an_8_byte_header_then_20_byte_rows_then_56_byte_keys() {
        let b = encode_boss_feed(&sample()).unwrap();
        assert_eq!(b.len(), BOSS_HEADER_BYTES + 3 * BOSS_SLOT_BYTES + 2 * BOSS_KEY_BYTES);
        assert_eq!(b[0], BOSS_KIND);
        // Flags: bit 0 Deerclops, bit 2 vortex zone, bit 4 stardust zone.
        assert_eq!(b[1], BOSS_FLAG_DEERCLOPS | BOSS_FLAG_ZONE_VORTEX | BOSS_FLAG_ZONE_STARDUST);
        assert_eq!(&b[2..4], &[0, 0]);
        assert_eq!(u16::from_le_bytes([b[4], b[5]]), 3, "slot count at offset 4");
        assert_eq!(u16::from_le_bytes([b[6], b[7]]), 2, "key count at offset 6");
        // Slot 1 is the first active row: active at +0, netID at +4, scale bits at +8, players at +12, difficulty bits at +16.
        let r = BOSS_HEADER_BYTES + BOSS_SLOT_BYTES;
        assert_eq!(b[r], 1);
        assert_eq!(i32::from_le_bytes(b[r + 4..r + 8].try_into().unwrap()), 13);
        assert_eq!(u32::from_le_bytes(b[r + 8..r + 12].try_into().unwrap()), 1.0f32.to_bits());
        assert_eq!(i32::from_le_bytes(b[r + 12..r + 16].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(b[r + 16..r + 20].try_into().unwrap()), 1.0f32.to_bits());
        // The first key: its lifeMax of type 14 (the second reference type) is at +12 + 4.
        let k = BOSS_HEADER_BYTES + 3 * BOSS_SLOT_BYTES;
        assert_eq!(i32::from_le_bytes(b[k + 12 + 4..k + 12 + 8].try_into().unwrap()), 10);
        assert_eq!(i32::from_le_bytes(b[k + 12 + 40..k + 12 + 44].try_into().unwrap()), 300, "the last reference type (492)");
    }

    #[test]
    fn boss_feed_round_trips_every_field() {
        let f = sample();
        assert_eq!(decode_boss_feed(&encode_boss_feed(&f).unwrap()).unwrap(), f);
    }

    #[test]
    fn reference_lookup_is_by_type_and_exact_key() {
        let f = sample();
        assert_eq!(f.reference_life_max(14, key(1.0, 1, 1.0)), Some(10));
        assert_eq!(f.reference_life_max(492, key(1.0, 2, 2.0)), Some(600));
        assert_eq!(f.reference_life_max(14, key(1.0, 2, 1.0)), None, "a key not in the feed");
        assert_eq!(f.reference_life_max(13, key(1.0, 1, 1.0)), None, "a type that is not a reference type");
        // Bit for bit: a scale that differs by one ulp is another key.
        assert_eq!(f.reference_life_max(14, key(f32::from_bits(1.0f32.to_bits() + 1), 1, 1.0)), None);
    }

    #[test]
    fn a_feed_with_no_active_npc_has_no_keys() {
        let f = HostBossFeed { slots: vec![HostBossSlot::default(); 200], ..HostBossFeed::default() };
        let b = encode_boss_feed(&f).unwrap();
        assert_eq!(b.len(), BOSS_HEADER_BYTES + 200 * BOSS_SLOT_BYTES);
        assert_eq!(decode_boss_feed(&b).unwrap(), f);
    }

    #[test]
    fn decoder_rejects_each_malformed_feed() {
        let good = encode_boss_feed(&sample()).unwrap();
        let mut b = good.clone();
        b[0] = 0x86;
        assert!(decode_boss_feed(&b).unwrap_err().contains("kind"));
        let mut b = good.clone();
        b[1] = 0x20;
        assert!(decode_boss_feed(&b).unwrap_err().contains("flags"), "bit 5 is not defined");
        let mut b = good.clone();
        b[2] = 1;
        assert!(decode_boss_feed(&b).unwrap_err().contains("reserved"));
        let mut b = good.clone();
        b[BOSS_HEADER_BYTES + BOSS_SLOT_BYTES] = 2;
        assert!(decode_boss_feed(&b).unwrap_err().contains("active flag"));
        let mut b = good.clone();
        b[BOSS_HEADER_BYTES + BOSS_SLOT_BYTES + 1] = 1;
        assert!(decode_boss_feed(&b).unwrap_err().contains("reserved bytes"));
        let k = BOSS_HEADER_BYTES + 3 * BOSS_SLOT_BYTES;
        let mut b = good.clone();
        b[k + 12..k + 16].copy_from_slice(&(-5i32).to_le_bytes());
        assert!(decode_boss_feed(&b).unwrap_err().contains("negative"));
        assert!(decode_boss_feed(&good[..good.len() - 1]).unwrap_err().contains("need"), "a cut key");
        let mut b = good.clone();
        b.push(0);
        assert!(decode_boss_feed(&b).unwrap_err().contains("need"), "a trailing byte");
        let mut b = good.clone();
        b[4..6].copy_from_slice(&600u16.to_le_bytes());
        assert!(decode_boss_feed(&b).unwrap_err().contains("most"), "more slots than the bound");
        assert!(decode_boss_feed(&good[..4]).is_err());
    }

    #[test]
    fn encoder_rejects_too_many_slots_or_a_negative_maximum() {
        let f = HostBossFeed { slots: vec![HostBossSlot::default(); BOSS_MAX_SLOTS + 1], ..HostBossFeed::default() };
        assert!(encode_boss_feed(&f).is_err());
        let mut f = sample();
        f.keys[0].life_max[3] = -1;
        assert!(encode_boss_feed(&f).is_err());
    }

    #[test]
    fn the_flags_are_read_back_bit_for_bit() {
        let mut f = HostBossFeed::default();
        f.zone_solar = true;
        f.zone_nebula = true;
        let b = encode_boss_feed(&f).unwrap();
        assert_eq!(b[1], BOSS_FLAG_ZONE_SOLAR | BOSS_FLAG_ZONE_NEBULA);
        let d = decode_boss_feed(&b).unwrap();
        assert!(d.zone_solar && d.zone_nebula && !d.zone_vortex && !d.zone_stardust && !d.deerclops_hostile);
    }

    // Plan 72, 10a.7 item 2: the popup feed (kind 0x86). The builder writes the bytes as `PopupFeed.cs` does.
    fn pf_text(out: &mut Vec<u8>, t: &str) {
        let u: Vec<u16> = t.encode_utf16().collect();
        out.extend_from_slice(&(u.len() as u16).to_le_bytes());
        for c in u { out.extend_from_slice(&c.to_le_bytes()); }
    }
    fn pf_f(out: &mut Vec<u8>, v: f32) { out.extend_from_slice(&v.to_le_bytes()); }
    fn pf_feed(count: u16, dropped: u16, recs: &[u8]) -> Vec<u8> {
        let mut b = vec![POPUP_KIND];
        b.extend_from_slice(&count.to_le_bytes());
        b.extend_from_slice(&dropped.to_le_bytes());
        b.extend_from_slice(recs);
        b
    }
    fn pf_advanced() -> Vec<u8> {
        let mut r = vec![1u8];
        pf_f(&mut r, 100.0); pf_f(&mut r, 200.0);
        pf_text(&mut r, "Hi");
        pf_f(&mut r, 1.0); pf_f(&mut r, -2.0);
        r.extend_from_slice(&[9, 8, 7, 255]);
        r.extend_from_slice(&90i32.to_le_bytes());
        r
    }
    fn pf_npc(stay5: u8) -> Vec<u8> {
        let mut r = vec![2u8];
        pf_f(&mut r, 50.0); pf_f(&mut r, 50.0);
        r.extend_from_slice(&0i32.to_le_bytes());
        r.extend_from_slice(&13i32.to_le_bytes());
        r.push(stay5);
        pf_text(&mut r, "Eye");
        r
    }
    fn pf_item(effect: u8, has_name: u8) -> Vec<u8> {
        let mut r = vec![3u8];
        pf_f(&mut r, 0.0); pf_f(&mut r, 0.0);
        r.extend_from_slice(&4i32.to_le_bytes());   // context: ItemCraft
        r.extend_from_slice(&1i32.to_le_bytes());   // stack
        r.push(0); r.push(0);                       // noStack, longText
        r.extend_from_slice(&4i32.to_le_bytes());   // type
        r.extend_from_slice(&0i32.to_le_bytes());   // rare
        r.push(0);                                  // expert
        r.extend_from_slice(&10i32.to_le_bytes());  // width
        r.extend_from_slice(&10i32.to_le_bytes());  // height
        r.push(has_name);
        pf_text(&mut r, "Sword");
        pf_text(&mut r, "Sword");
        r.extend_from_slice(&[255, 255, 255, 255]);
        r.push(effect);
        r.extend_from_slice(&2i32.to_le_bytes());
        r
    }

    #[test]
    fn a_popup_feed_round_trips_all_three_record_types() {
        let mut recs = pf_advanced();
        recs.extend(pf_npc(1));
        recs.extend(pf_item(1, 1));
        let got = decode_popup_feed(&pf_feed(3, 2, &recs)).unwrap();
        assert_eq!(got.dropped, 2);
        assert_eq!(got.records.len(), 3);
        match &got.records[0] {
            HostPopupRecord::Advanced { position, text, velocity, color, duration } => {
                assert_eq!(*position, [100.0, 200.0]);
                assert_eq!(text, "Hi");
                assert_eq!(*velocity, [1.0, -2.0]);
                assert_eq!(*color, [9, 8, 7, 255]);
                assert_eq!(*duration, 90);
            }
            other => panic!("advanced expected, got {other:?}"),
        }
        match &got.records[1] {
            HostPopupRecord::Npc { npc_net_id, stay5, name, .. } => {
                assert_eq!((*npc_net_id, *stay5, name.as_str()), (13, true, "Eye"));
            }
            other => panic!("npc expected, got {other:?}"),
        }
        match &got.records[2] {
            HostPopupRecord::Item { context, effect_style, effect_intensity, name, width, .. } => {
                assert_eq!((*context, *effect_style, *effect_intensity, *width), (4, 1, 2, 10));
                assert_eq!(name.as_deref(), Some("Sword"));
            }
            other => panic!("item expected, got {other:?}"),
        }
    }

    /// An achievement record (type 4) as `PopupFeed.NewAchievement` writes it: position 0, 0, the name, the title, the icon index.
    #[test]
    fn an_achievement_record_carries_the_name_title_and_icon() {
        let mut rec = vec![4u8];
        pf_f(&mut rec, 0.0);
        pf_f(&mut rec, 0.0);
        for s in ["TIMBER", "Timber!"] {
            let u: Vec<u16> = s.encode_utf16().collect();
            rec.extend_from_slice(&(u.len() as u16).to_le_bytes());
            for c in u { rec.extend_from_slice(&c.to_le_bytes()); }
        }
        rec.extend_from_slice(&9i32.to_le_bytes());
        let got = decode_popup_feed(&pf_feed(1, 0, &rec)).unwrap();
        assert_eq!(got.records, vec![HostPopupRecord::Achievement { name: "TIMBER".into(), title: "Timber!".into(), icon_index: 9 }]);
    }

    #[test]
    fn an_empty_popup_feed_is_a_count_of_zero() {
        let got = decode_popup_feed(&pf_feed(0, 0, &[])).unwrap();
        assert!(got.records.is_empty());
        assert_eq!(got.dropped, 0);
    }

    #[test]
    fn a_bad_popup_feed_is_refused() {
        // Wrong kind, count above the chunk, cut records, trailing bytes, unknown record type, bad flag, bad effect, long text.
        let mut wrong = pf_feed(0, 0, &[]);
        wrong[0] = 0x85;
        assert!(decode_popup_feed(&wrong).unwrap_err().contains("kind"));
        assert!(decode_popup_feed(&pf_feed(65, 0, &[])).unwrap_err().contains("above"));
        let mut cut = pf_npc(0);
        cut.truncate(cut.len() - 1);
        assert!(decode_popup_feed(&pf_feed(1, 0, &cut)).unwrap_err().contains("cut short"));
        let mut tail = pf_npc(0);
        tail.push(0);
        assert!(decode_popup_feed(&pf_feed(1, 0, &tail)).unwrap_err().contains("trailing"));
        assert!(decode_popup_feed(&pf_feed(1, 0, &[9, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap_err().contains("not known"));
        assert!(decode_popup_feed(&pf_feed(1, 0, &pf_npc(7))).unwrap_err().contains("stay5"));
        assert!(decode_popup_feed(&pf_feed(1, 0, &pf_item(9, 1))).unwrap_err().contains("effect style"));
        let mut long = vec![1u8];
        pf_f(&mut long, 0.0); pf_f(&mut long, 0.0);
        long.extend_from_slice(&(257u16).to_le_bytes());
        long.extend(std::iter::repeat(0u8).take(514));
        assert!(decode_popup_feed(&pf_feed(1, 0, &long)).unwrap_err().contains("above 256"));
    }


    // Plan 72, 10a.7 item B: the hair feed (kind 0x89). The builder writes the bytes as `HairFeed.cs` does.
    fn hf_bytes(flags: u8, style: i32, color: [u8; 4], adjust: f32, ids: &[u16], count_override: Option<u16>) -> Vec<u8> {
        let mut b = vec![HAIR_KIND, flags];
        b.extend_from_slice(&style.to_le_bytes());
        b.extend_from_slice(&color);
        b.extend_from_slice(&adjust.to_le_bytes());
        b.extend_from_slice(&count_override.unwrap_or(ids.len() as u16).to_le_bytes());
        for id in ids {
            b.extend_from_slice(&id.to_le_bytes());
        }
        b
    }

    #[test]
    fn a_hair_feed_round_trips_its_flags_saved_hair_and_unlocks() {
        let got = decode_hair_feed(&hf_bytes(3, 7, [1, 2, 3, 255], 0.8, &[0, 5, 150], None)).unwrap();
        assert!(got.hair_window && got.discount_available);
        assert_eq!(got.old_hair_style, 7);
        assert_eq!(got.old_hair_color, [1, 2, 3, 255]);
        assert_eq!(got.price_adjust, 0.8);
        assert_eq!(got.unlocks, vec![0, 5, 150]);
        let closed = decode_hair_feed(&hf_bytes(0, 0, [0, 0, 0, 0], 1.0, &[], None)).unwrap();
        assert!(!closed.hair_window && !closed.discount_available && closed.unlocks.is_empty());
    }

    #[test]
    fn a_bad_hair_feed_is_refused() {
        assert!(decode_hair_feed(&hf_bytes(4, 0, [0; 4], 1.0, &[], None)).unwrap_err().contains("unknown bits"));
        assert!(decode_hair_feed(&hf_bytes(0, 0, [0; 4], 1.0, &[1], Some(2))).unwrap_err().contains("need"));
        assert!(decode_hair_feed(&hf_bytes(0, 0, [0; 4], 1.0, &vec![0; 257], None)).unwrap_err().contains("above"));
        let mut wrong = hf_bytes(0, 0, [0; 4], 1.0, &[], None);
        wrong[0] = 0x88;
        assert!(decode_hair_feed(&wrong).unwrap_err().contains("kind"));
        assert!(decode_hair_feed(&[HAIR_KIND, 0]).unwrap_err().contains("header"));
    }


    // Plan 72, 10a.7 item C: the dresser feed (kind 0x8A), 20 bytes.
    fn df_bytes(f1: u8, f2: u8, voice: i32, pitch: f32, x: i32, y: i32) -> Vec<u8> {
        let mut b = vec![DRESSER_KIND, f1, f2, 0];
        b.extend_from_slice(&voice.to_le_bytes());
        b.extend_from_slice(&pitch.to_le_bytes());
        b.extend_from_slice(&x.to_le_bytes());
        b.extend_from_slice(&y.to_le_bytes());
        b
    }

    #[test]
    fn a_dresser_feed_round_trips_its_flags_and_position() {
        let got = decode_dresser_feed(&df_bytes(0b1001_1111, 0b11, 2, 0.5, 40, 60)).unwrap();
        assert!(got.window_open && got.in_range && got.dresser_active && got.male && got.npc_chat_text_set);
        assert!(!got.player_inventory && !got.chest_open && got.npc_shop_open);
        assert!(got.talk_npc_set && got.in_guide_craft_menu);
        assert_eq!((got.voice_variant, got.voice_pitch, got.dresser_x, got.dresser_y), (2, 0.5, 40, 60));
    }

    /// A visual state frame as `VisualFeed.Build` writes it (payload only).
    fn vis_bytes(disco: [u8; 3], style: u8, g_fade: u8, dir: u8, reserved: u8, master: f32) -> Vec<u8> {
        let mut b = vec![VISUAL_KIND, disco[0], disco[1], disco[2], style, g_fade, dir, reserved];
        for v in [master, 1.0, 1.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn a_visual_frame_round_trips_the_disco_gfade_and_master_colour() {
        let got = decode_visual(&vis_bytes([10, 20, 30], 2, 150, 0xFF, 0, 0.25)).unwrap();
        assert_eq!(got, HostVisual { disco: [10, 20, 30], disco_style: 2, g_fade: 150, master_dir: -1, master_color: 0.25, demon_torch: 1.0, martian_light: 1.0 });
        let mut b = vis_bytes([0; 3], 0, 0, 1, 0, 0.5);
        b[12..16].copy_from_slice(&0.25f32.to_le_bytes());
        b[16..20].copy_from_slice(&0.75f32.to_le_bytes());
        let got = decode_visual(&b).unwrap();
        assert_eq!((got.demon_torch, got.martian_light), (0.25, 0.75));
        b[16..20].copy_from_slice(&1.5f32.to_le_bytes());
        assert!(decode_visual(&b).unwrap_err().contains("martian light"));
        // The start values of a link (vanilla's field initialisers) decode as the constant.
        let start = decode_visual(&vis_bytes([255, 0, 0], 0, 0, 1, 0, 1.0)).unwrap();
        assert_eq!(start, HostVisual::START);
    }

    #[test]
    fn a_bad_visual_frame_is_refused() {
        assert!(decode_visual(&vis_bytes([0; 3], 6, 0, 1, 0, 0.5)).unwrap_err().contains("above 5"));
        assert!(decode_visual(&vis_bytes([0; 3], 0, 0, 2, 0, 0.5)).unwrap_err().contains("not 1 or -1"));
        assert!(decode_visual(&vis_bytes([0; 3], 0, 0, 1, 1, 0.5)).unwrap_err().contains("reserved"));
        assert!(decode_visual(&vis_bytes([0; 3], 0, 0, 1, 0, 1.5)).unwrap_err().contains("outside 0 to 1"));
        assert!(decode_visual(&vis_bytes([0; 3], 0, 0, 1, 0, f32::NAN)).unwrap_err().contains("outside 0 to 1"));
        let mut kind = vis_bytes([0; 3], 0, 0, 1, 0, 0.5);
        kind[0] = 0x8A;
        assert!(decode_visual(&kind).unwrap_err().contains("kind"));
        assert!(decode_visual(&vis_bytes([0; 3], 0, 0, 1, 0, 0.5)[..19]).unwrap_err().contains("20"));
    }

    #[test]
    fn a_bad_dresser_feed_is_refused() {
        assert!(decode_dresser_feed(&df_bytes(0, 4, 0, 0.0, 0, 0)).unwrap_err().contains("unknown bits"));
        let mut reserved = df_bytes(0, 0, 0, 0.0, 0, 0);
        reserved[3] = 1;
        assert!(decode_dresser_feed(&reserved).unwrap_err().contains("reserved"));
        let mut wrong = df_bytes(0, 0, 0, 0.0, 0, 0);
        wrong[0] = 0x89;
        assert!(decode_dresser_feed(&wrong).unwrap_err().contains("kind"));
        assert!(decode_dresser_feed(&df_bytes(0, 0, 0, 0.0, 0, 0)[..19]).unwrap_err().contains("bytes"));
    }

}
