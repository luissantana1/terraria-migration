//! The discovered map, client-kept (`Terraria.Map.WorldMap`, `Map/WorldMap.cs` 1-176; `Map/MapUpdateQueue.cs`; plan 70 part
//! 8f3a5; decision 117: the copy is client-kept in Rust, revealed from the native client light, no snapshot field).
//!
//! The copy is one [`MapTile`] per tile of the world (`maxTilesX` by `maxTilesY`, no margin: vanilla's `new MapTile[w, h]`
//! and its indexer, so a tile outside the world panics here as the C# indexer throws). A tile is revealed when its light
//! byte is above zero ([`WorldMap::is_revealed`]).
//!
//! Inputs, nothing read from the game: the native world ([`World`], the tile record of `CreateMapTile`), the colour rules
//! ([`MapEnv`], the tables and the scene zones), the light (a closure returning the native RGB of a tile, turned into the
//! byte by [`light_byte`]), the section-loaded flag (`TileLoaded`), the solid-tile test (`WorldGen.SolidTile`), and the
//! `enabled` gate of `MapUpdateQueue.Add` (`!dedServ && !generatingWorld && mapEnabled`).
//!
//! The copy's `MapTile` flags: `IsChanged` (0x80, the texture's pending change, consumed by the fill in `map_render.rs`)
//! and `UpdateQueued` (0x40, the queue's dedupe). Both are on the record in `map_colour.rs`.
//!
//! Not in this part: `Clear` and `ClearEdges` and the load and save (8f3b4 and 8f3b1), the debug draw of unbreakable
//! walls. The lighting modes other than the default (`LegacyLighting`, white, retro, trippy) write the same copy with
//! their own byte rule; only the default engine rule (`LightingEngine` 255-270) is ported (see the status in plan 70).

use crate::map_colour::{create_map_tile, is_background, BiomeInfluence, Cactus, MapEnv, MapRect, MapTables, MapTile, SceneCapture, SceneZones, WorldLayers};
use crate::World;

/// `MapUpdateQueue.MAX_QUEUED_UPDATES` (262144): the tile queue stops growing at this count (the tile stays flagged).
pub const MAX_QUEUED_UPDATES: usize = 262_144;

/// `WorldMap`: the copy. Column-major like [`World`]: the tile `(x, y)` is at `x * height + y`.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldMap {
    width: usize,
    height: usize,
    tiles: Vec<MapTile>,
}

/// `CreateMapTile` with the copy as `Main.Map`: the rules of `map_colour` read the copy's type through `map_type` (the snow
/// scan), so the copy answers from itself and the other inputs come from the caller's [`MapEnv`].
struct CopyView<'a, E: MapEnv + ?Sized> {
    env: &'a E,
    map: &'a WorldMap,
}

impl<E: MapEnv + ?Sized> MapEnv for CopyView<'_, E> {
    fn tables(&self) -> &MapTables {
        self.env.tables()
    }
    fn layers(&self) -> WorldLayers {
        self.env.layers()
    }
    fn zones(&self) -> SceneZones {
        self.env.zones()
    }
    fn scene(&self) -> SceneCapture {
        self.env.scene()
    }
    fn map_type(&self, x: i32, y: i32) -> u16 {
        // DECIDED DIFFERENCE (plan 70 decision 124): vanilla's snow scan reads `Main.Map[x, y]` without a bound and throws
        // IndexOutOfRangeException near the edges; here a tile outside the copy is empty (type 0), so the scan finds no snow.
        if self.map.in_bounds(x, y) {
            self.map.tile(x, y).tile_type
        } else {
            0
        }
    }
    fn is_mushroom_tree(&self, x: i32, y: i32) -> bool {
        self.env.is_mushroom_tree(x, y)
    }
    fn cactus_type(&self, x: i32, y: i32, frame_x: i32, frame_y: i32) -> Cactus {
        self.env.cactus_type(x, y, frame_x, frame_y)
    }
    fn biome_influence(&self, start_x: i32, end_x: i32, start_y: i32, end_y: i32) -> BiomeInfluence {
        self.env.biome_influence(start_x, end_x, start_y, end_y)
    }
    fn tile_base_option(&self, x: i32, y: i32, tile_type: i32, tile: &crate::Tile) -> i32 {
        self.env.tile_base_option(x, y, tile_type, tile)
    }
}

/// `MapHelper.Light`-style byte of the native light: `(byte)Math.Min(255, (int)(max(r, g, b) * 255f))` (LightingEngine.cs
/// 262-264). The native light is RGB in 0..1; the byte is the largest channel.
pub fn light_byte(rgb: [f32; 3]) -> u8 {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    ((max * 255.0f32) as i32).min(255).max(0) as u8
}

/// `Rectangle.Right` and `Rectangle.Bottom` of a [`MapRect`].
pub fn rect_right(r: MapRect) -> i32 {
    r.x + r.w
}

pub fn rect_bottom(r: MapRect) -> i32 {
    r.y + r.h
}

/// `Rectangle.Intersect`: the overlap, or an empty rectangle (`0, 0, 0, 0`) when there is none.
pub fn rect_intersect(a: MapRect, b: MapRect) -> MapRect {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = rect_right(a).min(rect_right(b));
    let bottom = rect_bottom(a).min(rect_bottom(b));
    if right <= left || bottom <= top {
        return MapRect::default();
    }
    MapRect { x: left, y: top, w: right - left, h: bottom - top }
}

/// `Rectangle.Inflate(dx, dy)` of a rectangle (both sides by `dx` and `dy`, so the width shrinks by `2 * dx`).
pub fn rect_inflate(r: MapRect, dx: i32, dy: i32) -> MapRect {
    MapRect { x: r.x - dx, y: r.y - dy, w: r.w + 2 * dx, h: r.h + 2 * dy }
}

/// `Utils.Clamp(value, min, max)`.
fn clamp_i(value: i32, lo: i32, hi: i32) -> i32 {
    value.max(lo).min(hi)
}

/// `WorldUtils.ClampToWorld(rect)` (fluff 0): the rectangle cut to `[0, maxTilesX] x [0, maxTilesY]`.
pub fn clamp_to_world(r: MapRect, max_x: i32, max_y: i32) -> MapRect {
    let left = clamp_i(r.x, 0, max_x);
    let top = clamp_i(r.y, 0, max_y);
    let right = clamp_i(rect_right(r), 0, max_x);
    let bottom = clamp_i(rect_bottom(r), 0, max_y);
    MapRect { x: left, y: top, w: right - left, h: bottom - top }
}

impl WorldMap {
    /// `new WorldMap(maxWidth, maxHeight)`: every tile empty (type 0, light 0, no flags).
    pub fn new(max_tiles_x: usize, max_tiles_y: usize) -> Self {
        Self { width: max_tiles_x, height: max_tiles_y, tiles: vec![MapTile::default(); max_tiles_x * max_tiles_y] }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Whether `(x, y)` is inside the copy. There is no margin (the constructor makes exactly `maxTilesX` by `maxTilesY`).
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height
    }

    fn index(&self, x: i32, y: i32) -> usize {
        assert!(
            self.in_bounds(x, y),
            "map copy index ({x}, {y}) is outside the {} by {} copy (vanilla's indexer throws IndexOutOfRangeException here)",
            self.width,
            self.height
        );
        x as usize * self.height + y as usize
    }

    /// `WorldMap.this[x, y]`. Panics outside the copy, as the C# indexer throws.
    pub fn tile(&self, x: i32, y: i32) -> &MapTile {
        &self.tiles[self.index(x, y)]
    }

    /// `WorldMap.SetTile(x, y, ref tile)`.
    pub fn set_tile(&mut self, x: i32, y: i32, tile: MapTile) {
        let i = self.index(x, y);
        self.tiles[i] = tile;
    }

    /// `WorldMap.IsRevealed(x, y)`: `Light > 0`.
    pub fn is_revealed(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).light > 0
    }

    /// `WorldMap.Clear()` (Map/WorldMap.cs 256-265): every tile empty.
    pub fn clear(&mut self) {
        for t in self.tiles.iter_mut() {
            t.clear();
        }
    }

    /// `WorldMap.ClearEdges()` (Map/WorldMap.cs 267-298): the black border of `BlackEdgeWidth` (40) tiles. The four C# loops
    /// cover exactly the tiles with `x < 40`, `x >= width - 40`, `y < 40` or `y >= height - 40`. On a copy narrower or
    /// shorter than 80 tiles vanilla's last loops start below zero and throw; here every tile is cleared.
    pub fn clear_edges(&mut self) {
        const BLACK_EDGE_WIDTH: usize = 40;
        let (w, h) = (self.width, self.height);
        for x in 0..w {
            for y in 0..h {
                if x < BLACK_EDGE_WIDTH || x + BLACK_EDGE_WIDTH >= w || y < BLACK_EDGE_WIDTH || y + BLACK_EDGE_WIDTH >= h {
                    self.tiles[x * h + y].clear();
                }
            }
        }
    }

    /// `WorldMap.ConsumeUpdate(x, y)`: the texture has taken the tile's change.
    pub fn consume_update(&mut self, x: i32, y: i32) {
        let i = self.index(x, y);
        self.tiles[i].set_changed(false);
    }

    /// `CreateMapTile(x, y, light, backgroundOverride)` against this copy: the native tile of `world` at `(x, y)`.
    fn build<E: MapEnv + ?Sized>(&self, env: &E, world: &World, x: i32, y: i32, light: u8, background_override: i32) -> MapTile {
        let view = CopyView { env, map: self };
        create_map_tile(&view, x, y, world.tile(x, y), light, background_override)
    }

    /// `WorldMap.Update(x, y, light)`: the tile is rebuilt with `light` (unconditionally).
    pub fn update<E: MapEnv + ?Sized>(&mut self, env: &E, world: &World, x: i32, y: i32, light: u8) {
        let t = self.build(env, world, x, y, light, 0);
        self.set_tile(x, y, t);
    }

    /// `WorldMap.UpdateLighting(x, y, light)`: keeps the larger of the stored and the new light. Returns whether the tile
    /// changed.
    pub fn update_lighting<E: MapEnv + ?Sized>(&mut self, env: &E, world: &World, x: i32, y: i32, light: u8) -> bool {
        let other = *self.tile(x, y);
        if light == 0 && other.light == 0 {
            return false;
        }
        let t = self.build(env, world, x, y, other.light.max(light), 0);
        if t.equals(&other) {
            return false;
        }
        self.set_tile(x, y, t);
        true
    }

    /// `WorldMap.UpdateType(x, y)`: a queued tile is rebuilt with its light and, when it is a background, its type kept.
    /// `loaded` is `Main.sectionManager.TileLoaded(x, y)`. The queued flag is cleared whether or not the tile changes.
    /// Returns whether the tile changed.
    pub fn update_type<E: MapEnv + ?Sized>(&mut self, env: &E, world: &World, x: i32, y: i32, loaded: bool) -> bool {
        let i = self.index(x, y);
        let mut mt = self.tiles[i];
        if !mt.update_queued() {
            return false;
        }
        mt.set_update_queued(false);
        self.tiles[i] = mt;
        if mt.light == 0 || !loaded {
            return false;
        }
        let bg = if is_background(env.tables(), mt.tile_type as i32) { mt.tile_type as i32 } else { 0 };
        let t2 = self.build(env, world, x, y, mt.light, bg);
        if t2.equals(&mt) {
            return false;
        }
        self.tiles[i] = t2;
        true
    }

    /// `WorldMap.QueueUpdate(x, y)`: flags the tile as queued. False when the tile has no light or is already queued (the
    /// queue then skips it).
    pub fn queue_update(&mut self, x: i32, y: i32) -> bool {
        let i = self.index(x, y);
        let t = &mut self.tiles[i];
        if t.light == 0 || t.update_queued() {
            return false;
        }
        t.set_update_queued(true);
        true
    }

    /// The default lighting's pass (`LightingEngine` 255-270): for each tile of `area`, cut to the world inset by 40 tiles
    /// (`Inflate(-40, -40)`) and to `scene` (`MapHelper.sceneArea`), the byte of `light(x, y)` goes to `UpdateLighting`.
    /// Returns how many tiles changed.
    pub fn light_pass<E: MapEnv + ?Sized>(
        &mut self,
        env: &E,
        world: &World,
        light: &dyn Fn(i32, i32) -> [f32; 3],
        area: MapRect,
        scene: MapRect,
        mode: crate::light::LightMode,
    ) -> usize {
        let world_rect = rect_inflate(MapRect { x: 0, y: 0, w: self.width as i32, h: self.height as i32 }, -40, -40);
        let area = rect_intersect(rect_intersect(area, world_rect), scene);
        let mut changed = 0;
        for i in area.x..rect_right(area) {
            for j in area.y..rect_bottom(area) {
                let c = light(i, j);
                let b = if mode == crate::light::LightMode::Color {
                    light_byte(c)
                } else {
                    // `LegacyLighting.TryUpdatingMapWithLight`.
                    let b = light_byte(if mode.retro() { c } else { c.map(|v| v * 1.5) });
                    let t = world.tile(i, j);
                    let sky = (j as f64) < world.world_surface as f64 && !t.active() && t.wall == 0 && t.liquid == 0;
                    let known = self.tiles[self.index(i, j)].light > 0;
                    if sky || (b > 18 || known) && b < 22 { 22 } else { b }
                };
                if self.update_lighting(env, world, i, j, b) {
                    changed += 1;
                }
            }
        }
        changed
    }

    /// `WorldMap.UnlockMapSection(sectionX, sectionY)` (the debug unlock, `DebugOptions.unlockMap`): the 200 by 150 tiles of
    /// the section, cut to 40 tiles from the edges. `pretty` is `unlockMap == 2` (`UnlockMapTilePretty` per tile), otherwise
    /// every tile gets the full light 255.
    pub fn unlock_map_section<E: MapEnv + ?Sized>(
        &mut self,
        env: &E,
        world: &World,
        section_x: i32,
        section_y: i32,
        pretty: bool,
        solid: &dyn Fn(i32, i32) -> bool,
    ) {
        let max_x = self.width as i32;
        let max_y = self.height as i32;
        let x0 = clamp_i(section_x * 200, 40, max_x - 40);
        let x1 = clamp_i(section_x * 200 + 200, 40, max_x - 40);
        let y0 = clamp_i(section_y * 150, 40, max_y - 40);
        let y1 = clamp_i(section_y * 150 + 150, 40, max_y - 40);
        for i in x0..x1 {
            for j in y0..y1 {
                if pretty {
                    self.unlock_map_tile_pretty(env, world, i, j, solid);
                } else {
                    self.update_lighting(env, world, i, j, 255);
                }
            }
        }
    }

    /// `WorldMap.UnlockMapTilePretty(x, y)`: a 5-tile lamp around `(x, y)`, dimmer under walls and below the surface. Tiles
    /// in water (not lava), outside the 12-tile margin, or solid do nothing.
    pub fn unlock_map_tile_pretty<E: MapEnv + ?Sized>(
        &mut self,
        env: &E,
        world: &World,
        x: i32,
        y: i32,
        solid: &dyn Fn(i32, i32) -> bool,
    ) {
        let max_x = self.width as i32;
        let max_y = self.height as i32;
        let in_world = !(x < 12 || x >= max_x - 12 || y < 12 || y >= max_y - 12);
        if !in_world || solid(x, y) {
            return;
        }
        let num = 5i32;
        let mut num2 = 255f32;
        let tile = world.tile(x, y);
        if tile.liquid > 0 && !tile.lava() {
            return;
        }
        if tile.wall > 0 {
            num2 *= 0.8f32;
        }
        if (y as f64) >= world.world_surface {
            num2 *= 0.7f32;
        }
        for i in -num..=num {
            for j in -num..=num {
                let x2 = x + i;
                let y2 = y + j;
                let num3 = (num - i.abs() - j.abs()) as f32;
                if num3 >= 0.0 {
                    let light = (num2 * (num3 / num as f32)) as u8;
                    self.update_lighting(env, world, x2, y2, light);
                }
            }
        }
    }
}

/// `MapUpdateQueue` (static in vanilla; here one value owned by the client). The tile queue holds `(x, y)` in insertion
/// order; the area queue holds rectangles. Both are drained by [`MapUpdateQueue::update`] once a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapUpdateQueue {
    tile_queue: Vec<(i32, i32)>,
    area_queue: Vec<MapRect>,
}

impl MapUpdateQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// `MapUpdateQueue.Add(Rectangle)`: clamps the area to the world, keeps it, and flags every tile of it as queued (the
    /// tiles are then processed by the area pass, not the tile queue). `enabled` is `!dedServ && !generatingWorld &&
    /// mapEnabled`; when false nothing happens.
    pub fn add_area(&mut self, map: &mut WorldMap, area: MapRect, enabled: bool) {
        if !enabled {
            return;
        }
        let area = clamp_to_world(area, map.width() as i32, map.height() as i32);
        self.area_queue.push(area);
        for i in area.x..rect_right(area) {
            for j in area.y..rect_bottom(area) {
                map.queue_update(i, j);
            }
        }
    }

    /// `MapUpdateQueue.Add(x, y)`: queues one tile, once. The flag is set even when the queue is full (vanilla returns after
    /// the flag), so such a tile stays flagged until an area pass reaches it.
    pub fn add_tile(&mut self, map: &mut WorldMap, x: i32, y: i32, enabled: bool) {
        if !enabled || !map.queue_update(x, y) {
            return;
        }
        if self.tile_queue.len() >= MAX_QUEUED_UPDATES {
            return;
        }
        self.tile_queue.push((x, y));
    }

    /// Tiles waiting in the tile queue and rectangles waiting in the area queue.
    pub fn pending(&self) -> (usize, usize) {
        (self.tile_queue.len(), self.area_queue.len())
    }

    /// `MapUpdateQueue.Update()`: the tile queue in insertion order, then the areas in order (each tile of each area). Returns
    /// the tiles that changed, in processing order, for the texture (`MapRenderer.QueueChange`, `map_render.rs`).
    pub fn update<E: MapEnv + ?Sized>(
        &mut self,
        map: &mut WorldMap,
        env: &E,
        world: &World,
        loaded: &dyn Fn(i32, i32) -> bool,
    ) -> Vec<(i32, i32)> {
        let mut changed = Vec::new();
        for (x, y) in std::mem::take(&mut self.tile_queue) {
            if map.update_type(env, world, x, y, loaded(x, y)) {
                changed.push((x, y));
            }
        }
        for area in std::mem::take(&mut self.area_queue) {
            for i in area.x..rect_right(area) {
                for j in area.y..rect_bottom(area) {
                    if map.update_type(env, world, i, j, loaded(i, j)) {
                        changed.push((i, j));
                    }
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixture environment: the generated vanilla tables, the layers of a small world, and a scene area that covers the
    /// whole world (so the snow scan is skipped, as in vanilla when the tile is in the scene).
    struct Env {
        tables: MapTables,
        layers: WorldLayers,
        scene: SceneCapture,
    }

    impl Env {
        fn new(w: usize, h: usize) -> Self {
            Env {
                tables: MapTables::vanilla(),
                layers: WorldLayers {
                    max_tiles_x: w as i32,
                    world_surface: 20.0,
                    rock_layer: 30.0,
                    underworld_layer: (h as i32) - 10,
                    remix_world: false,
                    generating_world: false,
                    beach_distance: 380,
                    show_unbreakable_wall: false,
                },
                scene: SceneCapture {
                    area: MapRect { x: 0, y: 0, w: w as i32, h: h as i32 },
                    snowiness: 0.0,
                },
            }
        }
    }

    impl MapEnv for Env {
        fn tables(&self) -> &MapTables {
            &self.tables
        }
        fn layers(&self) -> WorldLayers {
            self.layers
        }
        fn zones(&self) -> SceneZones {
            SceneZones::default()
        }
        fn scene(&self) -> SceneCapture {
            self.scene
        }
        fn map_type(&self, _x: i32, _y: i32) -> u16 {
            0
        }
        fn is_mushroom_tree(&self, _x: i32, _y: i32) -> bool {
            false
        }
        fn cactus_type(&self, _x: i32, _y: i32, _fx: i32, _fy: i32) -> Cactus {
            Cactus::default()
        }
        fn biome_influence(&self, _a: i32, _b: i32, _c: i32, _d: i32) -> BiomeInfluence {
            BiomeInfluence::default()
        }
    }

    fn world(w: usize, h: usize) -> World {
        let mut world = World::new(w, h);
        world.world_surface = 20.0;
        world.rock_layer = 30.0;
        world
    }

    fn all_solid_false(_x: i32, _y: i32) -> bool {
        false
    }

    #[test]
    fn light_byte_is_the_largest_channel_truncated() {
        assert_eq!(light_byte([0.5, 0.2, 0.1]), 127, "0.5 * 255 = 127.5 truncates to 127");
        assert_eq!(light_byte([1.0, 0.0, 0.0]), 255);
        assert_eq!(light_byte([2.0, 0.0, 0.0]), 255, "clamped to 255");
        assert_eq!(light_byte([0.0, 0.0, 0.0]), 0);
        assert_eq!(light_byte([0.1, 0.9, 0.3]), 229, "0.9 * 255 = 229.5 truncates");
    }

    #[test]
    fn reveal_is_light_above_zero_and_light_only_grows() {
        let env = Env::new(100, 100);
        let w = world(100, 100);
        let mut m = WorldMap::new(100, 100);
        assert!(!m.is_revealed(50, 50), "an empty copy shows nothing");
        assert!(m.update_lighting(&env, &w, 50, 50, 5), "a light of 5 changes the tile");
        assert!(m.is_revealed(50, 50));
        assert!(!m.update_lighting(&env, &w, 50, 50, 0), "light 0 on a lit tile changes nothing");
        assert!(m.is_revealed(50, 50), "the light is kept: the larger of the two");
        assert!(!m.update_lighting(&env, &w, 50, 50, 3), "a smaller light does not lower the tile");
        assert!(!m.update_lighting(&env, &w, 10, 10, 0), "an unlit tile given light 0 is not built");
        assert!(!m.is_revealed(10, 10));
    }

    #[test]
    fn the_copy_has_no_margin_and_indexing_outside_panics() {
        let m = WorldMap::new(100, 60);
        assert!(m.in_bounds(0, 0) && m.in_bounds(99, 59));
        assert!(!m.in_bounds(-1, 0) && !m.in_bounds(100, 0) && !m.in_bounds(0, 60));
        let _ = m.tile(99, 59);
    }

    #[test]
    #[should_panic(expected = "outside the 100 by 60 copy")]
    fn reading_one_tile_past_the_edge_panics_as_the_indexer_throws() {
        let m = WorldMap::new(100, 60);
        let _ = m.tile(100, 0);
    }

    #[test]
    #[should_panic(expected = "outside the 100 by 60 copy")]
    fn reading_a_negative_tile_panics() {
        let m = WorldMap::new(100, 60);
        let _ = m.tile(-1, 0);
    }

    #[test]
    fn the_light_pass_only_reaches_the_inset_world_and_the_scene() {
        let env = Env::new(100, 100);
        let w = world(100, 100);
        let mut m = WorldMap::new(100, 100);
        let lit = |_x: i32, _y: i32| [1.0f32, 1.0, 1.0];
        // The inset world is 40..60 on each axis (inflate -40 of the 100-tile world): 20 by 20 tiles.
        let n = m.light_pass(&env, &w, &lit, MapRect { x: 0, y: 0, w: 100, h: 100 }, MapRect { x: 0, y: 0, w: 100, h: 100 }, crate::light::LightMode::Color);
        assert_eq!(n, 400, "the inset area is 20 by 20 tiles");
        assert!(m.is_revealed(40, 40) && m.is_revealed(59, 59));
        assert!(!m.is_revealed(39, 50), "the 40-tile border is never lit by the pass");
        assert!(!m.is_revealed(60, 50));
        // The scene area cuts the pass as well.
        let mut m2 = WorldMap::new(100, 100);
        let n2 = m2.light_pass(&env, &w, &lit, MapRect { x: 0, y: 0, w: 100, h: 100 }, MapRect { x: 40, y: 40, w: 5, h: 5 }, crate::light::LightMode::Color);
        assert_eq!(n2, 25);
        assert!(!m2.is_revealed(50, 50));
    }

    #[test]
    fn the_queue_keeps_insertion_order_and_dedupes_a_tile() {
        let env = Env::new(100, 100);
        let w = world(100, 100);
        let mut m = WorldMap::new(100, 100);
        // Stale records (type 0, light 9) so the rebuild changes them.
        for &(x, y) in &[(50, 50), (45, 45), (55, 46)] {
            m.set_tile(x, y, MapTile::create(0, 9, 0));
        }
        let mut q = MapUpdateQueue::new();
        q.add_tile(&mut m, 50, 50, true);
        q.add_tile(&mut m, 45, 45, true);
        q.add_tile(&mut m, 50, 50, true);
        q.add_tile(&mut m, 55, 46, true);
        assert_eq!(q.pending(), (3, 0), "the second add of (50, 50) is skipped: it is already queued");
        let changed = q.update(&mut m, &env, &w, &|_, _| true);
        assert_eq!(changed, vec![(50, 50), (45, 45), (55, 46)], "processed in insertion order");
        assert_eq!(q.pending(), (0, 0));
        assert!(!m.tile(50, 50).update_queued(), "the queued flag is cleared");
    }

    #[test]
    fn a_disabled_queue_does_nothing() {
        let mut m = WorldMap::new(20, 20);
        m.set_tile(5, 5, MapTile::create(0, 9, 0));
        let mut q = MapUpdateQueue::new();
        q.add_tile(&mut m, 5, 5, false);
        q.add_area(&mut m, MapRect { x: 0, y: 0, w: 20, h: 20 }, false);
        assert_eq!(q.pending(), (0, 0));
        assert!(!m.tile(5, 5).update_queued());
    }

    #[test]
    fn an_area_flags_its_tiles_and_the_area_pass_does_not_repeat_a_tile() {
        let env = Env::new(100, 100);
        let w = world(100, 100);
        let mut m = WorldMap::new(100, 100);
        for x in 50..52 {
            for y in 50..52 {
                m.set_tile(x, y, MapTile::create(0, 9, 0));
            }
        }
        let mut q = MapUpdateQueue::new();
        q.add_area(&mut m, MapRect { x: 50, y: 50, w: 2, h: 2 }, true);
        q.add_tile(&mut m, 50, 50, true);
        assert_eq!(q.pending(), (0, 1), "the tile is already flagged by the area: not queued again");
        let changed = q.update(&mut m, &env, &w, &|_, _| true);
        assert_eq!(changed.len(), 4, "each of the four tiles changes once");
        assert_eq!(q.pending(), (0, 0));
    }

    #[test]
    fn an_unloaded_section_clears_the_flag_and_keeps_the_tile() {
        let env = Env::new(100, 100);
        let w = world(100, 100);
        let mut m = WorldMap::new(100, 100);
        m.set_tile(50, 50, MapTile::create(0, 9, 0));
        let mut q = MapUpdateQueue::new();
        q.add_tile(&mut m, 50, 50, true);
        let changed = q.update(&mut m, &env, &w, &|_, _| false);
        assert!(changed.is_empty());
        assert!(!m.tile(50, 50).update_queued(), "the flag is cleared even when the tile is not loaded");
        assert_eq!(m.tile(50, 50).tile_type, 0, "the record is not rebuilt");
    }

    #[test]
    fn a_rebuild_with_the_same_colour_is_not_a_change() {
        let env = Env::new(100, 100);
        let w = world(100, 100);
        let mut m = WorldMap::new(100, 100);
        m.update(&env, &w, 50, 50, 200);
        assert!(m.queue_update(50, 50));
        assert!(!m.update_type(&env, &w, 50, 50, true), "the same type and colour: no change");
    }

    #[test]
    fn a_pretty_unlock_stays_inside_the_margin() {
        let env = Env::new(100, 100);
        let w = world(100, 100);
        let mut m = WorldMap::new(100, 100);
        m.unlock_map_tile_pretty(&env, &w, 5, 5, &all_solid_false);
        assert!(!m.is_revealed(5, 5), "outside the 12-tile margin: nothing is lit");
        m.unlock_map_tile_pretty(&env, &w, 50, 50, &|x: i32, y: i32| (x, y) == (50, 50));
        assert!(!m.is_revealed(50, 50), "a solid tile does nothing");
        m.unlock_map_tile_pretty(&env, &w, 50, 50, &all_solid_false);
        assert!(m.is_revealed(50, 50) && m.is_revealed(46, 50), "the lamp lights the tiles at Manhattan distance 4 and less");
        assert!(!m.is_revealed(45, 50), "distance 5 gets light 0 and stays unrevealed");
    }

    #[test]
    fn the_snow_scan_reads_the_copy_through_the_margin_rule() {
        // The copy answers map_type from itself and panics outside, like the C# indexer.
        let m = WorldMap::new(100, 60);
        let env = Env::new(100, 60);
        let view = CopyView { env: &env, map: &m };
        assert_eq!(view.map_type(99, 59), 0);
    }

    #[test]
    fn the_snow_scan_reads_outside_the_copy_as_empty() {
        // Decision 124: outside the copy is empty, so no snow there (vanilla would throw). Inside, the copy's type.
        let mut m = WorldMap::new(100, 60);
        m.set_tile(0, 0, MapTile::create(7, 255, 0));
        let env = Env::new(100, 60);
        let view = CopyView { env: &env, map: &m };
        assert_eq!(view.map_type(-1, 0), 0);
        assert_eq!(view.map_type(0, -36), 0);
        assert_eq!(view.map_type(100, 0), 0);
        assert_eq!(view.map_type(0, 60), 0);
        assert_eq!(view.map_type(0, 0), 7);
    }

    #[test]
    fn an_update_at_the_left_edge_does_not_panic_and_finds_no_snow() {
        // The scene area excludes the tile, so the snow scan of 49 copy tiles runs from x = -36: the edge reads are empty.
        let mut env = Env::new(100, 100);
        env.scene = SceneCapture { area: MapRect { x: 40, y: 40, w: 20, h: 20 }, snowiness: 0.0 };
        let w = world(100, 100);
        let mut m = WorldMap::new(100, 100);
        m.update(&env, &w, 0, 50, 200);
        let rock = u16::try_from(crate::map_colour::MapEnv::tables(&env).rock_position).unwrap();
        assert_eq!(m.tile(0, 50).tile_type, rock, "no snow: the rock entry (rock_position + 0)");
    }

    #[test]
    fn the_empty_tile_record_is_the_cleared_record() {
        let mut t = MapTile::create(3, 9, 7);
        t.clear();
        assert_eq!(t, MapTile::default());
        assert!(!t.is_changed() && !t.update_queued());
    }
}
