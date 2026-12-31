//! The connection to the client (trs_client/src/host_link.rs has the other end): a TCP socket on this computer. Every tick the client sends its input,
//! before that whatever else it wants (tiles, its pointer, actions), and gets the frames of the tick. Every frame has its length in front (u32).

use crate::game::Game;
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};
use trs_worldgen::tile::{Tile, TileRef};

/// Why the host ends: its exit code and the reason.
pub struct End(pub i32, pub String);
pub const TIMEOUT: i32 = 3;
pub const LOST: i32 = 4;
pub const LISTEN: i32 = 5;
pub const PROTOCOL: i32 = 6;

const CHUNK: i32 = 32;
/// The longest side of a request and the most tiles.
const SIDE: i32 = 512;
const TILES: i32 = 262_144;
/// The status of a game with others (kind 0x96): how joining goes, and why it ended. Alone it is never sent.
const STATUS: u8 = 0x96;
/// What the status says besides its text.
pub const JOINING: u8 = 0;
pub const PASSWORD: u8 = 1;
pub const JOINED: u8 = 2;
pub const ENDED: u8 = 3;
/// Frames before the input of one tick.
const FRAMES: usize = 64;

pub struct Aim {
    pub mouse: (i32, i32),
    pub world: (f32, f32),
}

/// What the client sent for a tick.
pub struct Up {
    pub input: [u8; 80],
    /// Profile (0x92) and client (0x93) actions, 1024 bytes each, in their order.
    pub actions: Vec<Vec<u8>>,
}

pub struct Link {
    stream: TcpStream,
    /// The chunks as the client has them.
    sent: HashMap<(i32, i32), u64>,
    pub aim: Option<Aim>,
    pub ticks: u64,
}

fn number<const N: usize>(b: &[u8], at: usize) -> [u8; N] {
    b[at..at + N].try_into().unwrap()
}
pub fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(number(b, at))
}
pub fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(number(b, at))
}

/// One tile in 16 bytes.
fn tile(t: TileRef<'_>) -> [u8; 16] {
    let mut b = [0; 16];
    if t.is_null() {
        return b;
    }
    let d = t.data();
    b[0..2].copy_from_slice(&d.type_.to_le_bytes());
    b[2..4].copy_from_slice(&d.wall.to_le_bytes());
    b[4] = d.liquid;
    b[5..7].copy_from_slice(&d.header.to_le_bytes());
    [b[7], b[8], b[9]] = [d.b1, d.b2, d.b3];
    b[10..12].copy_from_slice(&d.frame_x.to_le_bytes());
    b[12..14].copy_from_slice(&d.frame_y.to_le_bytes());
    b[14] = 1;
    b
}

/// A number for the tiles of a chunk, another one as soon as one of them changes: four sums side by side, 32 bytes at a time.
struct Marks([u64; 4]);
impl Default for Marks {
    fn default() -> Self {
        Marks([0xcbf29ce484222325, 0x9e3779b97f4a7c15, 0xc2b2ae3d27d4eb4f, 0x165667b19e3779f9])
    }
}
impl Marks {
    fn add(&mut self, all: &[Tile]) {
        // SAFETY: a tile is 14 bytes of plain numbers without gaps (`repr(C)`), and nothing writes the grid while this runs: it is not `Sync`.
        let b = unsafe { std::slice::from_raw_parts(all.as_ptr() as *const u8, std::mem::size_of_val(all)) };
        let step = |h: &mut u64, v: &[u8]| {
            *h = (*h ^ u64::from_le_bytes(v.try_into().unwrap())).wrapping_mul(0x9e3779b185ebca87);
            *h ^= *h >> 32;
        };
        let mut parts = b.chunks_exact(32);
        for p in &mut parts {
            (0..4).for_each(|k| step(&mut self.0[k], &p[k * 8..k * 8 + 8]));
        }
        let rest = parts.remainder();
        if !rest.is_empty() {
            let mut last = [0; 32];
            last[..rest.len()].copy_from_slice(rest);
            (0..4).for_each(|k| step(&mut self.0[k], &last[k * 8..k * 8 + 8]));
        }
    }
    fn end(&self) -> u64 {
        self.0.iter().fold(0, |h, v| (h ^ v).wrapping_mul(0x100000001b3).rotate_left(29))
    }
}

impl Link {
    /// Waits for the client on `port`.
    pub fn accept(port: u16, wait: Duration) -> Result<Link, End> {
        let listen = |e: std::io::Error| End(LISTEN, format!("cannot listen on 127.0.0.1:{port}: {e}"));
        let l = TcpListener::bind(("127.0.0.1", port)).map_err(listen)?;
        l.set_nonblocking(true).map_err(listen)?;
        println!("[HOST] listening on 127.0.0.1:{port}, waiting for the client (timeout {} ms)", wait.as_millis());
        let start = Instant::now();
        let stream = loop {
            match l.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() != ErrorKind::WouldBlock => return Err(End(LOST, format!("accepting the client failed: {e}"))),
                Err(_) if start.elapsed() > wait => return Err(End(TIMEOUT, format!("no client connected within {} ms", wait.as_millis()))),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        };
        // A client that ends closes the connection; one that is only slow (its first pictures, a busy computer) gets a minute.
        let wait = wait.max(Duration::from_secs(60));
        let set = stream.set_nonblocking(false).and_then(|_| stream.set_nodelay(true)).and_then(|_| stream.set_read_timeout(Some(wait))).and_then(|_| stream.set_write_timeout(Some(wait)));
        set.map_err(|e| End(LOST, format!("accepting the client failed: {e}")))?;
        println!("[HOST] client connected");
        Ok(Link { stream, sent: HashMap::new(), aim: None, ticks: 0 })
    }

    fn failed(&self, what: &str, e: std::io::Error) -> End {
        match e.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => End(TIMEOUT, format!("{what}: the client did not answer in time (after {} ticks)", self.ticks)),
            ErrorKind::UnexpectedEof => End(LOST, format!("client closed the transport after {} ticks", self.ticks)),
            _ => End(LOST, format!("{what} after {} ticks: {e}", self.ticks)),
        }
    }

    pub fn send(&mut self, bytes: &[u8]) -> Result<(), End> {
        self.stream.write_all(bytes).and_then(|_| self.stream.flush()).map_err(|e| self.failed("sending to the client failed", e))
    }

    pub fn status(&mut self, stage: u8, text: &str) -> Result<(), End> {
        let mut b = (text.len() as u32 + 4).to_le_bytes().to_vec();
        b.extend([STATUS, stage, 0, 0]);
        b.extend(text.as_bytes());
        self.send(&b)
    }

    fn read(&mut self, n: usize) -> Result<Vec<u8>, End> {
        let mut b = vec![0; n];
        self.stream.read_exact(&mut b).map_err(|e| self.failed("reading from the client failed", e))?;
        Ok(b)
    }

    /// Everything up to the input of the next tick. Questions about tiles are answered at once.
    pub fn receive(&mut self, g: &Game) -> Result<Up, End> {
        let mut actions = Vec::new();
        for _ in 0..=FRAMES {
            let n = u32::from_le_bytes(number(&self.read(4)?, 0));
            match n {
                20 => {
                    let b = self.read(20)?;
                    match b[0] {
                        0x90 => self.aim = Some(Aim { mouse: (i32_at(&b, 4), i32_at(&b, 8)), world: (f32_at(&b, 12), f32_at(&b, 16)) }),
                        1 | 0x91 => self.tiles(g, &b)?,
                        k => return Err(End(PROTOCOL, format!("a request of kind {k}"))),
                    }
                }
                1024 => actions.push(self.read(1024)?),
                80 => {
                    let b = self.read(80)?;
                    if b[13] > 4 {
                        return Err(End(PROTOCOL, format!("{} commands, there is room for 4", b[13])));
                    }
                    return Ok(Up { input: number(&b, 0), actions });
                }
                n => return Err(End(PROTOCOL, format!("a frame of {n} bytes"))),
            }
        }
        Err(End(PROTOCOL, format!("more than {FRAMES} requests before the input")))
    }

    fn tiles(&mut self, g: &Game, ask: &[u8]) -> Result<(), End> {
        let b = tiles(&mut self.sent, g, ask)?;
        self.send(&b)
    }
}

/// Kind 1: the rectangle. Kind 0x91: those of its chunks that changed since the client got them (`sent`).
pub fn tiles(sent: &mut HashMap<(i32, i32), u64>, g: &Game, ask: &[u8]) -> Result<Vec<u8>, End> {
    let [x, y, w, h] = [4, 8, 12, 16].map(|at| i32_at(ask, at));
    let delta = ask[0] == 0x91;
    let aligned = x >= 0 && y >= 0 && x % CHUNK == 0 && y % CHUNK == 0;
    if !(1..=SIDE).contains(&w) || !(1..=SIDE).contains(&h) || w * h > TILES || delta && !aligned {
        return Err(End(PROTOCOL, format!("a request for the tiles {x},{y} {w}x{h}")));
    }
    let (width, height) = (g.grid.width(), g.grid.height());
    let mut b = vec![0; 4];
    b.extend([if delta { 0x91 } else { 0x81 }, 0, 0, 0]);
    [x, y, w, h, width, height].map(|v| b.extend(v.to_le_bytes()));
    if delta {
        let mut n = 0u32;
        for cx in x / CHUNK..((x + w + CHUNK - 1) / CHUNK).min((width + CHUNK - 1) / CHUNK) {
            for cy in y / CHUNK..((y + h + CHUNK - 1) / CHUNK).min((height + CHUNK - 1) / CHUNK) {
                let (rows, columns) = (cy * CHUNK..((cy + 1) * CHUNK).min(height), cx * CHUNK..((cx + 1) * CHUNK).min(width));
                // The tiles as they lie in memory: they are written out only when something changed.
                let mut hash = Marks::default();
                for tx in columns.clone() {
                    hash.add(&g.grid.column(tx)[rows.start as usize..rows.end as usize]);
                }
                let hash = hash.end();
                if sent.insert((cx, cy), hash) != Some(hash) {
                    n += 1;
                    b.extend(cx.to_le_bytes());
                    b.extend(cy.to_le_bytes());
                    for tx in columns {
                        for ty in rows.clone() {
                            b.extend(tile(g.grid.at(tx, ty)));
                        }
                    }
                }
            }
        }
        b[5..8].copy_from_slice(&n.to_le_bytes()[..3]);
    } else {
        for tx in x..x + w {
            for ty in y..y + h {
                let inside = tx >= 0 && ty >= 0 && tx < width && ty < height;
                b.extend(if inside { tile(g.grid.at(tx, ty)) } else { [0; 16] });
            }
        }
    }
    let n = b.len() as u32 - 4;
    b[..4].copy_from_slice(&n.to_le_bytes());
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_of_every_tile_counts() {
        let of = |all: &[Tile]| {
            let mut m = Marks::default();
            m.add(all);
            m.end()
        };
        let all: Vec<Tile> = (0..32).map(|_| Tile::default()).collect();
        let mut seen = std::collections::HashSet::from([of(&all)]);
        for t in &all {
            t.type_.set(1);
            assert!(seen.insert(of(&all)));
            t.type_.set(0);
            t.frame_y.set(18);
            assert!(seen.insert(of(&all)));
            t.frame_y.set(0);
            t.b_tile_header3.set(1);
            assert!(seen.insert(of(&all)));
            t.b_tile_header3.set(0);
        }
        assert!(!seen.insert(of(&all)));
    }
}
