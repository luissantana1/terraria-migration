//! Plan 72, 10a.4 (user decision: route A): the client's tile cache for the live world. The host answers tile requests
//! (`host_link::TileRect`) from its managed `Main.tile`; this module keeps the answers in a world-sized `trs_world::World`
//! and says which rectangle to ask for each frame.
//!
//! Cache policy (the simplest correct one):
//! - The cache is chunked: 32 x 32 tiles per chunk, keyed by chunk coordinates. A chunk records the frame of its last refresh.
//! - Each frame the client asks for the chunk-aligned rectangle of the view, grown by [`MARGIN_CHUNKS`] chunks on each side
//!   (the lighting and the tile framing read a little beyond the view). The host answers from the tick the frame's snapshot
//!   came from (lock-step), so every chunk the frame draws is refreshed at most one tick old.
//! - A chunk outside the request keeps its last tiles. It is stale after [`STALE_FRAMES`] frames without a refresh (counted in
//!   [`TileFeed::stale_chunks`]); it is redrawn only once it is back in view and refreshed.
//! - The request is never larger than the host's limit: the chunk rectangle is at most a few hundred tiles a side, below
//!   [`crate::host_link::MAX_TILE_SIDE`] for the view sizes used (a 4K view at zoom 1 is about 240 x 135 tiles plus the margin).
//!   A larger view is clipped to the host's limit (the outer tiles stay as they were).
//!
//! Tile conversions: a `TileRecord` holds the nine `Terraria.Tile` data fields; `trs_world::Tile` holds the same nine, so the
//! mapping is field for field (`tile_from_record`, `record_from_tile`).

use terraria_rs::tile_grid::TileRecord;
use trs_world::draw::Area;
use trs_world::{Tile, World};

use crate::frame::{SimLink, TickSource};
use crate::host_link::{HostSide, TileBlock, TileRect, MAX_TILE_SIDE};

/// Tiles per chunk side.
pub const CHUNK: i32 = 32;
/// Chunks of margin requested around the view.
pub const MARGIN_CHUNKS: i32 = 2;
/// Frames without a refresh after which a chunk counts as stale (5 seconds at 60 Hz).
pub const STALE_FRAMES: u64 = 300;

/// The world tile of a host record (field for field).
pub fn tile_from_record(r: &TileRecord) -> Tile {
    Tile {
        tile_type: r.tile_type,
        wall: r.wall,
        liquid: r.liquid,
        s_header: r.s_header,
        b_header: r.b_header,
        b_header2: r.b_header2,
        b_header3: r.b_header3,
        frame_x: r.frame_x,
        frame_y: r.frame_y,
    }
}

/// The host record of a world tile (the stand-in host of the tests; the real host packs `Main.tile` itself).
pub fn record_from_tile(t: &Tile) -> TileRecord {
    TileRecord {
        tile_type: t.tile_type,
        wall: t.wall,
        liquid: t.liquid,
        s_header: t.s_header,
        b_header: t.b_header,
        b_header2: t.b_header2,
        b_header3: t.b_header3,
        frame_x: t.frame_x,
        frame_y: t.frame_y,
        present: 1,
        reserved: 0,
    }
}

/// A tile rectangle the feed wrote that needs framing (plan 72, 10a visual follow-up item 5): the host's tiles are unframed (its
/// `Main.tile` holds frame 0 for every tile that is not frame-important), and vanilla's client frames what it receives
/// (`WorldGen.SectionTileFrame`). Ends exclusive. `reset` is vanilla's `resetFrame`: true for tiles the cache had never held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRegion {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub reset: bool,
}

/// What a record puts into the world: a tile or wall of a mod becomes the one it is like, its own number goes beside.
fn taken(r: &TileRecord) -> (Tile, (u16, u16)) {
    use terraria_rs::item::modded::{VANILLA_TILES, VANILLA_WALLS};
    if r.present == 0 {
        return (Tile::default(), (0, 0));
    }
    let (mut t, mut own) = (tile_from_record(r), (0, 0));
    if t.tile_type >= VANILLA_TILES as u16 || t.wall >= VANILLA_WALLS as u16 {
        let all = terraria_rs::item::modded::all().1;
        if let Some(m) = t.tile_type.checked_sub(VANILLA_TILES as u16) {
            own.0 = t.tile_type;
            t.tile_type = all.tiles.get(m as usize).map_or(0, |m| m.like as u16);
        }
        if let Some(m) = t.wall.checked_sub(VANILLA_WALLS as u16) {
            own.1 = t.wall;
            t.wall = all.walls.get(m as usize).map_or(0, |m| m.like as u16);
        }
    }
    (t, own)
}

/// The tile a host record writes over `old`: the host's fields, with the client's own frame numbers (the random variant of a block
/// or wall, which the host never rolls; the framing rolls it for chunks the cache never held) kept while the tile and wall are what
/// they were. A tile placed over another one takes the host's number (variant 0) until its chunk is framed fresh.
fn merge_framed(old: &Tile, new: Tile) -> Tile {
    let mut t = new;
    if t.active() && old.active() && old.tile_type == t.tile_type {
        t.set_frame_number(old.frame_number());
    }
    if t.wall != 0 && old.wall == t.wall {
        t.set_wall_frame_number(old.wall_frame_number());
    }
    t
}

/// The chunk cache over a world of `width` x `height` tiles.
pub struct TileFeed {
    width: i32,
    height: i32,
    chunks_x: i32,
    chunks_y: i32,
    /// Per chunk (`cx * chunks_y + cy`): the frame of its last refresh, 0 when never refreshed.
    refreshed: Vec<u64>,
    /// The frame counter; [`TileFeed::begin_frame`] advances it once per drawn frame.
    frame: u64,
    /// Tiles written from host answers so far.
    pub tiles_applied: u64,
    /// Rectangles written and not yet framed (see [`FrameRegion`]); the caller drains them with [`TileFeed::take_frame_regions`].
    regions: Vec<FrameRegion>,
}

impl TileFeed {
    pub fn new(width: i32, height: i32) -> Self {
        let chunks_x = (width + CHUNK - 1) / CHUNK;
        let chunks_y = (height + CHUNK - 1) / CHUNK;
        Self { width, height, chunks_x, chunks_y, refreshed: vec![0; (chunks_x * chunks_y).max(0) as usize], frame: 0, tiles_applied: 0, regions: Vec::new() }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    /// Starts a frame: the chunk ages count from here.
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    /// The rectangles written since the last call, to be framed (`WorldView::frame_regions`).
    pub fn take_frame_regions(&mut self) -> Vec<FrameRegion> {
        std::mem::take(&mut self.regions)
    }

    /// The chunks the host has sent so far.
    pub fn seen(&self) -> Vec<FrameRegion> {
        let all = (0..self.chunks_x).flat_map(|cx| (0..self.chunks_y).map(move |cy| (cx, cy)));
        all.filter(|(cx, cy)| self.chunk_seen(*cx, *cy))
            .map(|(cx, cy)| (cx * CHUNK, cy * CHUNK))
            .map(|(x0, y0)| FrameRegion { x0, y0, x1: (x0 + CHUNK).min(self.width), y1: (y0 + CHUNK).min(self.height), reset: false })
            .collect()
    }

    fn chunk_seen(&self, cx: i32, cy: i32) -> bool {
        self.refreshed[(cx * self.chunks_y + cy) as usize] != 0
    }

    /// The rectangle to request for a view covering `view` (tiles): chunk-aligned, grown by the margin, clipped to the world.
    pub fn request_rect(&self, view: Area) -> TileRect {
        let x0 = (view.x0.max(0) / CHUNK - MARGIN_CHUNKS).max(0);
        let y0 = (view.y0.max(0) / CHUNK - MARGIN_CHUNKS).max(0);
        let x1 = ((view.x1.min(self.width) + CHUNK - 1) / CHUNK + MARGIN_CHUNKS).min(self.chunks_x);
        let y1 = ((view.y1.min(self.height) + CHUNK - 1) / CHUNK + MARGIN_CHUNKS).min(self.chunks_y);
        let (x, y) = (x0 * CHUNK, y0 * CHUNK);
        let mut w = (x1 * CHUNK).min(self.width) - x;
        let mut h = (y1 * CHUNK).min(self.height) - y;
        // The host's limit: a side of at most MAX_TILE_SIDE tiles (a larger view keeps its outer tiles as they were).
        w = w.clamp(1, MAX_TILE_SIDE);
        h = h.clamp(1, MAX_TILE_SIDE);
        TileRect { x, y, w, h }
    }

    /// Writes a host answer into `world` and refreshes the chunks it covers.
    pub fn apply(&mut self, world: &mut World, block: &TileBlock) -> Result<usize, String> {
        let r = block.rect;
        r.validate()?;
        let mods = terraria_rs::item::modded::all().1;
        if world.own_lights.len() != mods.tiles.len() {
            world.own_lights = mods.tiles.iter().map(|t| t.light).collect();
            world.own_pylons = mods.tiles.iter().map(|t| (t.pylon, t.crystal_size)).collect();
            world.own_looks = mods.tiles.iter().map(|t| (t.light_below, !t.glow.is_empty())).collect();
        }
        if let Some(chunks) = &block.delta {
            return self.apply_delta(world, block, chunks);
        }
        if block.records.len() != r.tiles() {
            return Err(format!("{} records for {} tiles", block.records.len(), r.tiles()));
        }
        if (block.world_w, block.world_h) != (self.width, self.height) || (world.width as i32, world.height as i32) != (self.width, self.height) {
            return Err(format!("tile answer for a {}x{} world, the feed is {}x{}", block.world_w, block.world_h, self.width, self.height));
        }
        if r.x < 0 || r.y < 0 || r.x + r.w > self.width || r.y + r.h > self.height {
            return Err(format!("tile rectangle {r:?} is outside the {}x{} world", self.width, self.height));
        }
        let h = r.h as usize;
        // One region per chunk the answer covers (reset where the chunk is new), so a re-sent chunk keeps its variants.
        let mut fresh = std::collections::HashSet::new();
        for cx in r.x / CHUNK..=(r.x + r.w - 1) / CHUNK {
            for cy in r.y / CHUNK..=(r.y + r.h - 1) / CHUNK {
                if !self.chunk_seen(cx, cy) {
                    fresh.insert((cx, cy));
                }
            }
        }
        for (k, rec) in block.records.iter().enumerate() {
            let x = r.x + (k / h) as i32;
            let y = r.y + (k % h) as i32;
            let (new, own) = taken(rec);
            world.set_own(x, y, own);
            *world.tile_mut(x, y) = merge_framed(world.tile(x, y), new);
        }
        for cx in r.x / CHUNK..=(r.x + r.w - 1) / CHUNK {
            for cy in r.y / CHUNK..=(r.y + r.h - 1) / CHUNK {
                self.refreshed[(cx * self.chunks_y + cy) as usize] = self.frame;
                let (x0, y0) = ((cx * CHUNK).max(r.x), (cy * CHUNK).max(r.y));
                let (x1, y1) = (((cx + 1) * CHUNK).min(r.x + r.w), ((cy + 1) * CHUNK).min(r.y + r.h));
                self.regions.push(FrameRegion { x0, y0, x1, y1, reset: fresh.contains(&(cx, cy)) });
            }
        }
        self.tiles_applied += r.tiles() as u64;
        Ok(r.tiles())
    }

    /// Plan 72, 10a.11 follow-up 7d: a delta answer. Only the chunks the host sent are written (they changed since the host last sent
    /// them, and the cache keeps everything it was ever sent); every chunk of the request is then as fresh as a full refresh would make it.
    fn apply_delta(&mut self, world: &mut World, block: &TileBlock, chunks: &[crate::host_link::DeltaChunk]) -> Result<usize, String> {
        let r = block.rect;
        if (block.world_w, block.world_h) != (self.width, self.height) || (world.width as i32, world.height as i32) != (self.width, self.height) {
            return Err(format!("tile answer for a {}x{} world, the feed is {}x{}", block.world_w, block.world_h, self.width, self.height));
        }
        if r.x < 0 || r.y < 0 || r.x % CHUNK != 0 || r.y % CHUNK != 0 || r.x + r.w > self.width || r.y + r.h > self.height {
            return Err(format!("tile delta rectangle {r:?} is not chunk aligned inside the {}x{} world", self.width, self.height));
        }
        let mut written = 0usize;
        for c in chunks {
            if c.cx < r.x / CHUNK || c.cx > (r.x + r.w - 1) / CHUNK || c.cy < r.y / CHUNK || c.cy > (r.y + r.h - 1) / CHUNK {
                return Err(format!("delta chunk ({}, {}) is outside the request {r:?}", c.cx, c.cy));
            }
            if c.records.len() != (c.w * c.h) as usize {
                return Err(format!("delta chunk ({}, {}): {} records for {}x{}", c.cx, c.cy, c.records.len(), c.w, c.h));
            }
            let (x0, y0) = (c.cx * CHUNK, c.cy * CHUNK);
            let reset = !self.chunk_seen(c.cx, c.cy);
            for (k, rec) in c.records.iter().enumerate() {
                let x = x0 + (k / c.h as usize) as i32;
                let y = y0 + (k % c.h as usize) as i32;
                let (new, own) = taken(rec);
                world.set_own(x, y, own);
                *world.tile_mut(x, y) = merge_framed(world.tile(x, y), new);
            }
            self.regions.push(FrameRegion { x0, y0, x1: x0 + c.w, y1: y0 + c.h, reset });
            written += c.records.len();
        }
        for cx in r.x / CHUNK..=(r.x + r.w - 1) / CHUNK {
            for cy in r.y / CHUNK..=(r.y + r.h - 1) / CHUNK {
                self.refreshed[(cx * self.chunks_y + cy) as usize] = self.frame;
            }
        }
        self.tiles_applied += written as u64;
        Ok(written)
    }

    /// Whether every chunk the tile rectangle touches has been refreshed at least once (the client's copy of those tiles is the host's,
    /// not the empty placeholder of a chunk still on its way). The map's reveal waits for this (10a.visual round 2): vanilla's world is
    /// complete when `Map.Update` runs, and the light of a tile column whose chunks are missing floods down through air and would stay
    /// in the discovered map for good (`max(old light, light)`).
    pub fn covers_tiles(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return true;
        }
        let (x0, y0) = (x.max(0) / CHUNK, y.max(0) / CHUNK);
        let (x1, y1) = (((x + w).min(self.width) - 1).max(0) / CHUNK, ((y + h).min(self.height) - 1).max(0) / CHUNK);
        (x0..=x1).all(|cx| (y0..=y1).all(|cy| self.chunk_seen(cx, cy)))
    }

    /// The age of chunk (cx, cy) in frames since its last refresh; `None` when never refreshed.
    pub fn chunk_age(&self, cx: i32, cy: i32) -> Option<u64> {
        match self.refreshed.get((cx * self.chunks_y + cy) as usize).copied().unwrap_or(0) {
            0 => None,
            f => Some(self.frame - f),
        }
    }

    /// Chunks refreshed before, and not within [`STALE_FRAMES`] frames.
    pub fn stale_chunks(&self) -> usize {
        self.refreshed.iter().filter(|&&f| f != 0 && self.frame - f > STALE_FRAMES).count()
    }
}

/// Plan 72, 10a.4 side block: writes the world header of `side` into `world`, the fields the file path reads (`header_bg`,
/// `tenth_anniversary_world`, `more_lightning_seed`, `no_lightning_seed`). Called every tick with the tick's block.
pub fn apply_side(world: &mut World, side: &HostSide) {
    world.header_bg = side.header_bg.clone();
    world.tenth_anniversary_world = side.tenth_anniversary_world;
    world.more_lightning_seed = side.more_lightning_seed;
    world.no_lightning_seed = side.no_lightning_seed;
}

/// Opens the live world over the host link (10a.4): one priming tick asks for the world size (a 1 x 1 request), then the world
/// is sized to the host's and its header scalars come from the priming snapshot (`WorldSnap.world_surface`, `rock_layer`;
/// the spawn from the UI section's map scalars) and its side block (plan 72, 10a.4: the background styles, the tenth-anniversary
/// flag and the lightning seeds).
pub fn open_live_world<S: TickSource + Send + 'static>(sim: &mut SimLink<S>) -> Result<(World, TileFeed), String> {
    sim.tick_with(Some(TileRect { x: 0, y: 0, w: 1, h: 1 }))?;
    let block = sim.events().iter().find_map(|e| e.tiles.as_ref()).ok_or("the host did not answer the priming tile request")?;
    let (w, h) = (block.world_w, block.world_h);
    if w < 1 || h < 1 {
        return Err(format!("the host reports a {w}x{h} world"));
    }
    let mut world = World::new(w as usize, h as usize);
    let snap = sim.snapshot().ok_or("no snapshot after the priming tick")?;
    world.world_surface = snap.world.world_surface;
    world.rock_layer = snap.world.rock_layer;
    world.spawn = (snap.ui.map.spawn_tile[0], snap.ui.map.spawn_tile[1]);
    if let Some(side) = sim.side() {
        apply_side(&mut world, side);
    }
    let mut feed = TileFeed::new(w, h);
    feed.begin_frame();
    feed.apply(&mut world, block)?;
    Ok((world, feed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_world::draw::{draw_tiles, DrawEnv};
    use trs_world::frame::Framer;

    /// A world with varied tiles over a region: solid, half-brick, painted, liquid, walls and frames.
    fn varied_world(w: usize, h: usize) -> World {
        let mut world = World::new(w, h);
        for x in 0..w as i32 {
            for y in 0..h as i32 {
                let t = world.tile_mut(x, y);
                if (x * 7 + y * 3) % 5 == 0 {
                    continue;
                }
                t.set_active(true);
                t.tile_type = ((x + 2 * y) % 40) as u16;
                t.wall = ((x * y) % 9) as u16;
                t.liquid = if y > 40 { ((x + y) % 256) as u8 } else { 0 };
                t.frame_x = ((x % 6) * 18) as i16;
                t.frame_y = ((y % 4) * 18) as i16;
                t.b_header = (x % 4) as u8;
                t.set_color((y % 12) as u8);
            }
        }
        world
    }

    /// The stand-in host: answers `rect` from `world` exactly as the host does (column-major records, a null slot as zero).
    fn answer(world: &World, rect: TileRect) -> TileBlock {
        let mut records = Vec::with_capacity(rect.tiles());
        for i in 0..rect.w {
            for j in 0..rect.h {
                let (x, y) = (rect.x + i, rect.y + j);
                let r = if x < 0 || y < 0 || x >= world.width as i32 || y >= world.height as i32 {
                    TileRecord::default()
                } else {
                    record_from_tile(world.tile(x, y))
                };
                records.push(r);
            }
        }
        TileBlock { rect, world_w: world.width as i32, world_h: world.height as i32, records, delta: None }
    }

    /// The stand-in host of the delta protocol, as `HostTransport.ServeTilesDelta` does it: a hash per chunk of what it last sent, only the
    /// chunks that differ are answered. Goes through the wire codec both ways.
    struct DeltaHost {
        sent: std::collections::HashMap<(i32, i32), u64>,
        chunks_sent: usize,
        chunks_seen: usize,
    }

    impl DeltaHost {
        fn chunk_of(world: &World, cx: i32, cy: i32) -> crate::host_link::DeltaChunk {
            let w = (world.width as i32 - cx * CHUNK).min(CHUNK);
            let h = (world.height as i32 - cy * CHUNK).min(CHUNK);
            let mut records = Vec::new();
            for i in 0..w {
                for j in 0..h {
                    records.push(record_from_tile(world.tile(cx * CHUNK + i, cy * CHUNK + j)));
                }
            }
            crate::host_link::DeltaChunk { cx, cy, w, h, records }
        }

        fn answer(&mut self, world: &World, rect: TileRect) -> TileBlock {
            use std::hash::{Hash, Hasher};
            let req = crate::host_link::encode_tile_delta_request(rect).unwrap();
            assert_eq!(req[0], crate::host_link::TILE_DELTA_KIND);
            let cw = (world.width as i32 + CHUNK - 1) / CHUNK;
            let ch = (world.height as i32 + CHUNK - 1) / CHUNK;
            let mut out = Vec::new();
            for cx in rect.x / CHUNK..((rect.x + rect.w + CHUNK - 1) / CHUNK).min(cw) {
                for cy in rect.y / CHUNK..((rect.y + rect.h + CHUNK - 1) / CHUNK).min(ch) {
                    self.chunks_seen += 1;
                    let c = Self::chunk_of(world, cx, cy);
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    for r in &c.records {
                        crate::host_link::encode_record(r).hash(&mut hasher);
                    }
                    let h = hasher.finish();
                    if self.sent.get(&(cx, cy)) != Some(&h) {
                        self.sent.insert((cx, cy), h);
                        out.push(c);
                    }
                }
            }
            self.chunks_sent += out.len();
            let wire = crate::host_link::encode_tile_delta(rect, world.width as i32, world.height as i32, &out);
            crate::host_link::decode_tile_delta(&wire).unwrap()
        }
    }

    /// Plan 72, 10a.11 follow-up 7d: the delta feed gives the picture of the full refresh. A world that changes between frames and a
    /// view that scrolls: after every frame the delta cache equals the host's world over the whole request (and so equals a full-refresh
    /// cache), a repeated view asks for no chunks, and a tile change re-sends exactly its chunk.
    #[test]
    fn a_delta_fed_world_equals_the_full_refresh_every_frame() {
        let mut truth = varied_world(300, 200);
        let mut full = (TileFeed::new(300, 200), World::new(300, 200));
        let mut delta = (TileFeed::new(300, 200), World::new(300, 200));
        let mut host = DeltaHost { sent: Default::default(), chunks_sent: 0, chunks_seen: 0 };
        let mut seed = 12345u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as i32
        };
        let mut still_chunks = None;
        for frame in 0..40 {
            // The view scrolls for 25 frames, then stays put.
            let (vx, vy) = if frame < 25 { (20 + frame * 5, 10 + frame * 3) } else { (20 + 24 * 5, 10 + 24 * 3) };
            let view = Area { x0: vx, x1: vx + 70, y0: vy, y1: vy + 40 };
            // Some tiles change this frame (never on the still frames 30-34, so they must ask for nothing).
            if !(30..35).contains(&frame) {
                for _ in 0..(next() % 6) {
                    let (x, y) = (next() % 300, next() % 200);
                    let t = truth.tile_mut(x, y);
                    t.tile_type = (next() % 400) as u16;
                    t.frame_x = (next() % 90) as i16;
                }
            }
            full.0.begin_frame();
            delta.0.begin_frame();
            let rect = full.0.request_rect(view);
            full.0.apply(&mut full.1, &answer(&truth, rect)).unwrap();
            let before = host.chunks_sent;
            delta.0.apply(&mut delta.1, &host.answer(&truth, rect)).unwrap();
            if (31..35).contains(&frame) {
                assert_eq!(host.chunks_sent, before, "an unchanged view asks for no chunks (frame {frame})");
                still_chunks = Some(host.chunks_seen);
            }
            for x in rect.x..rect.x + rect.w {
                for y in rect.y..rect.y + rect.h {
                    assert_eq!(delta.1.tile(x, y), full.1.tile(x, y), "frame {frame} tile {x},{y}");
                    assert_eq!(delta.1.tile(x, y), truth.tile(x, y));
                }
            }
        }
        assert!(still_chunks.is_some());
        assert!(host.chunks_sent < host.chunks_seen / 3, "the delta sends a fraction of the chunks it sees ({} of {})", host.chunks_sent, host.chunks_seen);
        // One change re-sends one chunk.
        let rect = delta.0.request_rect(Area { x0: 100, x1: 170, y0: 60, y1: 100 });
        delta.0.begin_frame();
        delta.0.apply(&mut delta.1, &host.answer(&truth, rect)).unwrap();
        let before = host.chunks_sent;
        truth.tile_mut(130, 70).tile_type = 77;
        delta.0.apply(&mut delta.1, &host.answer(&truth, rect)).unwrap();
        assert_eq!(host.chunks_sent, before + 1);
        assert_eq!(delta.1.tile(130, 70).tile_type, 77);
    }

    #[test]
    fn a_delta_answer_outside_its_request_is_refused() {
        let mut feed = TileFeed::new(300, 200);
        let mut world = World::new(300, 200);
        let rect = TileRect { x: 64, y: 64, w: 64, h: 64 };
        let host = DeltaHost { sent: Default::default(), chunks_sent: 0, chunks_seen: 0 };
        let c = DeltaHost::chunk_of(&world, 0, 0);
        let wire = crate::host_link::encode_tile_delta(rect, 300, 200, &[c]);
        let block = crate::host_link::decode_tile_delta(&wire).unwrap();
        assert!(feed.apply(&mut world, &block).is_err());
        let _ = host;
    }

    #[test]
    fn a_live_fed_region_equals_the_file_world_for_tiles_and_draws() {
        let file = varied_world(200, 150);
        let mut feed = TileFeed::new(200, 150);
        let mut live = World::new(200, 150);
        // Two overlapping views, as two frames of a scroll.
        let views = [Area { x0: 40, x1: 110, y0: 30, y1: 80 }, Area { x0: 70, x1: 150, y0: 50, y1: 120 }];
        for view in views {
            feed.begin_frame();
            let rect = feed.request_rect(view);
            let block = answer(&file, rect);
            feed.apply(&mut live, &block).unwrap();
        }
        // Every tile of the requested region equals the file's tile.
        let last = feed.request_rect(views[1]);
        for x in last.x..last.x + last.w {
            for y in last.y..last.y + last.h {
                assert_eq!(live.tile(x, y), file.tile(x, y), "tile {x},{y}");
            }
        }
        // And the world's draw over the view equals the file world's draw (the same DrawEnv, the same area).
        let area = Area { x0: 80, x1: 130, y0: 60, y1: 100 };
        let (mut a, mut b) = (Vec::new(), Vec::new());
        draw_tiles(&file, &DrawEnv::default(), area, false, 0, &mut a);
        draw_tiles(&live, &DrawEnv::default(), area, false, 0, &mut b);
        assert!(!a.is_empty());
        assert_eq!(a, b);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        draw_tiles(&file, &DrawEnv::default(), area, true, 0, &mut a);
        draw_tiles(&live, &DrawEnv::default(), area, true, 0, &mut b);
        assert_eq!(a, b);
    }

    /// Plan 72, 10a.4 side block: a world whose header came over the side block (encoded, decoded, applied) has the same
    /// header, the same background inputs and the same tile draws as the file world with that header and the same tiles.
    #[test]
    fn a_live_header_gives_the_same_background_inputs_as_the_file_header() {
        use crate::background::{world_ids, BgInputs};
        use crate::host_link::{decode_side, encode_side};
        use trs_world::HeaderBg;
        let header = HeaderBg {
            world_id: 3,
            moon_type: 2,
            tree_x: [10, 20, 30],
            tree_style: [1, 2, 3, 4],
            cave_back_x: [5, 6, 7],
            cave_back_style: [8, 9, 10, 11],
            ice_back_style: 1,
            jungle_back_style: 2,
            hell_back_style: 3,
            set_bg: Some([0, 1, 2, 3, 4, 5, 6, 7, 1, 0, 2, 1, 0]),
            tree_tops: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13],
        };
        let mut file = varied_world(60, 40);
        file.header_bg = header.clone();
        file.tenth_anniversary_world = true;
        file.more_lightning_seed = true;
        let side = HostSide {
            bank_coins: [0; 4],
            dungeon_y: 180,
            drunk_world: false,
            remix_world: true,
            infected_seed: false,
            dual_dungeons_seed: true,
            skyblock_low_tiles: false,
            tenth_anniversary_world: true,
            more_lightning_seed: true,
            no_lightning_seed: false,
            header_bg: header,
        };
        let decoded = decode_side(&encode_side(&side)).unwrap();
        assert_eq!(decoded, side);
        let mut live = varied_world(60, 40);
        apply_side(&mut live, &decoded);
        assert_eq!(live.header_bg, file.header_bg);
        assert_eq!(
            (live.tenth_anniversary_world, live.more_lightning_seed, live.no_lightning_seed),
            (file.tenth_anniversary_world, file.more_lightning_seed, file.no_lightning_seed)
        );
        let ids = world_ids(&file).expect("the file header has setBG");
        assert_eq!(world_ids(&live), Some(ids.clone()));
        assert_eq!(BgInputs::from_world(&live, &ids), BgInputs::from_world(&file, &ids));
        // The scene side: the block's flags as a SceneWorld (the surface from the snapshot's value).
        let scene = decoded.scene_world(150.0, 250.0, false, false, 9);
        assert!(scene.remix_world && scene.dual_dungeons_seed && !scene.infected_seed && scene.dungeon_y == 180 && scene.is_there_a_world_surface);
    }

    #[test]
    fn request_rect_is_chunk_aligned_grown_and_clipped() {
        let feed = TileFeed::new(4200, 1200);
        // A 60 x 34 view at (1000, 500).
        let r = feed.request_rect(Area { x0: 1000, x1: 1060, y0: 500, y1: 534 });
        assert_eq!(r.x % CHUNK, 0);
        assert_eq!(r.y % CHUNK, 0);
        assert!(r.x <= 1000 && r.x + r.w >= 1060);
        assert!(r.y <= 500 && r.y + r.h >= 534);
        // x 1000 is chunk 31: the request starts at chunk 29 and ends after chunk 33 (60 tiles reach x 1060, chunk 33).
        assert_eq!(r.x, 29 * CHUNK);
        assert_eq!(r.x + r.w, 36 * CHUNK);
        // Clipped at the world's edge.
        let edge = feed.request_rect(Area { x0: 4150, x1: 4200, y0: 1150, y1: 1200 });
        assert_eq!(edge.x + edge.w, 4200);
        assert_eq!(edge.y + edge.h, 1200);
        // A view larger than the host's side limit is clipped to it.
        let big = feed.request_rect(Area { x0: 0, x1: 1000, y0: 0, y1: 40 });
        assert!(big.w <= MAX_TILE_SIDE);
        assert!(big.validate().is_ok());
    }

    #[test]
    fn apply_refreshes_the_chunks_it_covers_and_ages_the_rest() {
        let file = varied_world(128, 128);
        let mut feed = TileFeed::new(128, 128);
        let mut live = World::new(128, 128);
        feed.begin_frame();
        feed.apply(&mut live, &answer(&file, TileRect { x: 0, y: 0, w: 40, h: 40 })).unwrap();
        assert_eq!(feed.chunk_age(0, 0), Some(0));
        assert_eq!(feed.chunk_age(1, 1), Some(0));
        assert_eq!(feed.chunk_age(3, 3), None);
        for _ in 0..(STALE_FRAMES + 1) {
            feed.begin_frame();
        }
        assert_eq!(feed.chunk_age(0, 0), Some(STALE_FRAMES + 1));
        assert_eq!(feed.stale_chunks(), 4);
        feed.begin_frame();
        feed.apply(&mut live, &answer(&file, TileRect { x: 0, y: 0, w: 32, h: 32 })).unwrap();
        assert_eq!(feed.chunk_age(0, 0), Some(0));
        assert_eq!(feed.stale_chunks(), 3);
    }

    #[test]
    fn apply_rejects_a_block_for_another_world_or_outside_it() {
        let file = varied_world(64, 64);
        let mut feed = TileFeed::new(64, 64);
        let mut live = World::new(64, 64);
        let mut block = answer(&file, TileRect { x: 0, y: 0, w: 4, h: 4 });
        block.world_w = 65;
        assert!(feed.apply(&mut live, &block).is_err());
        let mut out = answer(&file, TileRect { x: 0, y: 0, w: 4, h: 4 });
        out.rect.x = 62;
        assert!(feed.apply(&mut live, &out).is_err());
    }

    /// The user's run: the dirt under the grass was drawn as a comb of single columns, because the host's tiles arrive unframed (frame 0,0)
    /// and nothing framed them after the feed wrote them (the section framing ran once, before most chunks had arrived). Fed chunks are
    /// framed as they are written: the frame columns equal a world framed whole, and no tile of the dirt keeps the unframed (0, 0).
    #[test]
    fn fed_chunks_are_framed_like_a_world_framed_whole() {
        let (w, h) = (160usize, 128usize);
        let mut raw = World::new(w, h);
        for x in 0..w as i32 {
            for y in 60..h as i32 {
                let t = raw.tile_mut(x, y);
                t.set_active(true);
                t.tile_type = if y == 60 { 2 } else { 0 };
            }
        }
        // The feed: one full answer, then the framing of what it wrote.
        let mut view = crate::world_view::WorldView::new(World::new(w, h), 1);
        let mut feed = TileFeed::new(w as i32, h as i32);
        feed.begin_frame();
        let rect = TileRect { x: 0, y: 0, w: w as i32, h: h as i32 };
        feed.apply(&mut view.world, &answer(&raw, rect)).unwrap();
        // Before the framing the dirt is unframed.
        assert_eq!((view.world.tile(80, 90).frame_x, view.world.tile(80, 90).frame_y), (0, 0));
        view.frame_regions(&feed.take_frame_regions());
        // The reference: the same tiles framed in one pass with the variants the feed rolled (`reset_frame` false keeps them).
        let mut reference = raw.clone();
        for x in 0..w as i32 {
            for y in 0..h as i32 {
                let n = view.world.tile(x, y).frame_number();
                reference.tile_mut(x, y).set_frame_number(n);
            }
        }
        Framer::new(&mut reference, trs_world::rng::UnifiedRandom::new(1)).frame_rect(0, w as i32, 0, h as i32, false);
        let mut interior = 0;
        for x in 10..w as i32 - 10 {
            for y in 58..h as i32 - 10 {
                let (a, b) = (view.world.tile(x, y), reference.tile(x, y));
                assert_eq!((a.frame_x, a.frame_y), (b.frame_x, b.frame_y), "frame at ({x}, {y})");
                if y > 62 {
                    interior += 1;
                    assert!((a.frame_x, a.frame_y) != (0, 0), "dirt at ({x}, {y}) is still unframed");
                }
            }
        }
        assert!(interior > 1000);
        // A second answer for the same chunks keeps the variants it rolled (no flicker) and frames again.
        let before: Vec<u8> = (0..w as i32).map(|x| view.world.tile(x, 90).frame_number()).collect();
        feed.begin_frame();
        feed.apply(&mut view.world, &answer(&raw, rect)).unwrap();
        view.frame_regions(&feed.take_frame_regions());
        let after: Vec<u8> = (0..w as i32).map(|x| view.world.tile(x, 90).frame_number()).collect();
        assert_eq!(before, after);
    }
}
