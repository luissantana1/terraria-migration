//! The discovered map's tile colours (`Terraria.Map.MapHelper`, pristine `Map/MapHelper.cs` 1792-2084, plan 70 part
//! 8f3a1): `MultiplyMapColor`, `HasOption`, `TileToLookup`, `LookupCount`, `CaptureSceneState`, `MapColor`,
//! `GetMapTileXnaColor`, `IsBackground`, `CreateMapTile`, `GetTileType`, `GetWallType`, `GetBackgroundType`,
//! `CalcSkyGradient`.
//!
//! Pure functions. Everything vanilla reads from the rest of the game comes in through [`MapEnv`]: the colour and option
//! tables (the generated part 8f3a2 fills [`MapTables`]), the world layers, the scene zones and the captured scene area,
//! the discovered copy's type at a tile (`Main.Map[x, y].Type`), and the tile helpers that read the world (mushroom
//! tree, cactus type, biome influence). The tile record is the native [`Tile`] (`World::tile`).
//!
//! The tile option (`GetTileBaseOption`) is in `map_option.rs`: part 8f3a3 (cases 89-178) and part 8f3a4 (cases 184 and
//! on). Every type has an option (0 when it has no label), so [`create_map_tile`] returns a tile.
//!
//! Float rules: the colours are built in `f32` as in C#, and each `(byte)` cast of a float truncates (FNA, decision 98).
//! The `(byte)` casts here are always in range, so the Rust `as u8` (which saturates) gives the same value.

use crate::light::tile_light::paint_color;
use crate::tile::Tile;

/// `Terraria.Map.MapTile` (`Map/MapTile.cs`): the copy's record. `tile_type` is `Type`, `light` is `Light`, and `extra`
/// is the packed `_extraData` byte (the colour in the low five bits, the changed flag 0x80, the queued flag 0x40). The
/// copy part (8f3a5) reuses this type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapTile {
    pub tile_type: u16,
    pub light: u8,
    extra: u8,
}

impl MapTile {
    /// `MapTile.Create(type, light, color)`: the colour and the changed flag (0x80).
    pub fn create(tile_type: u16, light: u8, color: u8) -> Self {
        Self { tile_type, light, extra: color | 0x80 }
    }

    /// `MapTile.Color`: the low five bits of `_extraData`.
    pub fn color(&self) -> u8 {
        self.extra & 0x1F
    }

    /// The raw `_extraData` byte (for the copy and the save, 8f3a5 and 8f3b1).
    pub fn extra(&self) -> u8 {
        self.extra
    }

    /// `MapTile.IsChanged` (0x80): the tile is waiting for the texture.
    pub fn is_changed(&self) -> bool {
        self.extra & 0x80 != 0
    }

    pub fn set_changed(&mut self, on: bool) {
        if on {
            self.extra |= 0x80;
        } else {
            self.extra &= 0x7F;
        }
    }

    /// `MapTile.UpdateQueued` (0x40): the tile is in the update queue.
    pub fn update_queued(&self) -> bool {
        self.extra & 0x40 != 0
    }

    pub fn set_update_queued(&mut self, on: bool) {
        if on {
            self.extra |= 0x40;
        } else {
            self.extra &= 0xBF;
        }
    }

    /// `MapTile.WithLight(light)`: the same type and colour with `light`, and the changed flag set (`_extraData | 0x80`).
    pub fn with_light(&self, light: u8) -> Self {
        Self { tile_type: self.tile_type, light, extra: self.extra | 0x80 }
    }

    /// `MapTile.Equals`: light, type and colour. The flags are not compared.
    pub fn equals(&self, other: &MapTile) -> bool {
        self.light == other.light && self.tile_type == other.tile_type && self.color() == other.color()
    }

    /// `MapTile.EqualsWithoutLight`: type and colour.
    pub fn equals_without_light(&self, other: &MapTile) -> bool {
        self.tile_type == other.tile_type && self.color() == other.color()
    }

    /// `MapTile.Clear()`: the empty record (type 0, light 0, no flags).
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The colour and option tables of `MapHelper` (`Initialize`, 209-1791, and the static constructor 4068-4073). Generated
/// by part 8f3a2; this module only reads them. Lengths: `color_lookup` is the `colorLookup` length (`LookupCount`);
/// `tile_lookup` and `tile_option_counts` have `tile_count` entries (`TileID.Count`); `wall_lookup` and
/// `wall_option_counts` have `wall_count` entries (`WallID.Count`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapTables {
    /// `colorLookup`: the colour of each map entry, `[r, g, b, a]` (XNA `Color`).
    pub color_lookup: Vec<[u8; 4]>,
    /// `tileLookup`: the first map entry of each tile type.
    pub tile_lookup: Vec<u16>,
    /// `tileOptionCounts`: the number of options of each tile type.
    pub tile_option_counts: Vec<i32>,
    /// `wallLookup`: the first map entry of each wall type.
    pub wall_lookup: Vec<u16>,
    /// `wallOptionCounts`: the number of options of each wall type.
    pub wall_option_counts: Vec<i32>,
    /// `TileID.Count`.
    pub tile_count: i32,
    /// `WallID.Count`.
    pub wall_count: i32,
    /// `liquidPosition`: the map entry of liquid type 0; the liquid type is added.
    pub liquid_position: u16,
    /// `skyPosition`: the first sky gradient entry.
    pub sky_position: u16,
    /// `dirtPosition`: the first dirt (underground background) entry; the snow amount is added.
    pub dirt_position: u16,
    /// `rockPosition`: the first rock (cavern background) entry; the snow amount is added.
    pub rock_position: u16,
    /// `hellPosition`: the underworld entry.
    pub hell_position: u16,
    /// `snowTypes`: the tile types that count as snow for the background scan.
    pub snow_types: Vec<u16>,
    /// `wallRangeStart` and `wallRangeEnd`: the map entries of the walls that paint case 30 darkens by half.
    pub wall_range_start: u16,
    pub wall_range_end: u16,
}

impl MapTables {
    /// The vanilla tables: `MapHelper.Initialize`'s result, generated by `tools/gen-map-tables.py` (`map_tables_gen.rs`).
    pub fn vanilla() -> Self {
        crate::map_tables_gen::vanilla()
    }
}

/// `Rectangle` (XNA): the scene area. `contains` is half-open, as `Rectangle.Contains(int, int)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl MapRect {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// `SceneMetrics.ZoneScanSize`: `(1920 / 16 + 25 * 2 - 1, 1200 / 16 + 25 * 2 - 1)` (`SceneMetrics.cs` 12-16).
pub const ZONE_SCAN_SIZE: (i32, i32) = (1920 / 16 + 25 * 2 - 1, 1200 / 16 + 25 * 2 - 1);

/// `SceneMetrics.SnowTileMax` (`SceneMetrics.cs` 46).
pub const SNOW_TILE_MAX: i32 = 6000;

/// The scene state `CaptureSceneState` stores (`MapHelper.sceneArea` and `MapHelper.sceneSnowiness`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneCapture {
    pub area: MapRect,
    pub snowiness: f32,
}

/// `CaptureSceneState(metrics)` (1818-1823): the scan area centred on `metrics.TileCenter` and the snow fraction.
/// `tile_center` is `metrics.TileCenter`, `snow_tile_count` is `metrics.SnowTileCount`.
pub fn capture_scene_state(tile_center: (i32, i32), snow_tile_count: i32) -> SceneCapture {
    let (sx, sy) = ZONE_SCAN_SIZE;
    // `Utils.CenteredRectangle(Point, Point)`: integer halves.
    let area = MapRect { x: tile_center.0 - sx / 2, y: tile_center.1 - sy / 2, w: sx, h: sy };
    let snowiness = snow_tile_count as f32 / SNOW_TILE_MAX as f32;
    SceneCapture { area, snowiness }
}

/// The scene zone flags the option rules read (`Main.SceneMetrics.ZoneCorrupt`, `ZoneCrimson`, `ZoneHallow`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneZones {
    pub corrupt: bool,
    pub crimson: bool,
    pub hallow: bool,
}

/// The world layers and settings the colour rules read: `Main.maxTilesX`, `Main.worldSurface`, `Main.rockLayer`,
/// `Main.UnderworldLayer`, `Main.remixWorld`, `WorldGen.generatingWorld`, `WorldGen.beachDistance`, and
/// `DebugOptions.ShowUnbreakableWall`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldLayers {
    pub max_tiles_x: i32,
    pub world_surface: f64,
    pub rock_layer: f64,
    pub underworld_layer: i32,
    pub remix_world: bool,
    pub generating_world: bool,
    pub beach_distance: i32,
    pub show_unbreakable_wall: bool,
}

/// `WorldGen.GetCactusType`: the cactus biome flags of the tile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cactus {
    pub evil: bool,
    pub good: bool,
    pub crimson: bool,
}

/// `WorldGen.GetBiomeInfluence`: the counts of the three biomes in the scanned rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BiomeInfluence {
    pub corrupt: i32,
    pub crimson: i32,
    pub hallowed: i32,
}

/// What the colour rules read from the game. The implementor is the caller (the client's world and scene state).
pub trait MapEnv {
    /// The colour and option tables (part 8f3a2 fills them).
    fn tables(&self) -> &MapTables;
    /// The world layers and settings.
    fn layers(&self) -> WorldLayers;
    /// `Main.SceneMetrics` zone flags.
    fn zones(&self) -> SceneZones;
    /// The captured scene state (`sceneArea`, `sceneSnowiness`): see [`capture_scene_state`].
    fn scene(&self) -> SceneCapture;
    /// `Main.Map[x, y].Type`: the discovered copy's type at a tile. Vanilla reads it inside the world only for the
    /// snow scan; the caller answers the same value as the copy holds (8f3a5). Outside the copy the answer is 0, the
    /// empty record, so no snow is found there (plan 70 decision 124, a DECIDED DIFFERENCE: vanilla throws).
    fn map_type(&self, x: i32, y: i32) -> u16;
    /// `WorldGen.IsThisAMushroomTree(i, j)`.
    fn is_mushroom_tree(&self, x: i32, y: i32) -> bool;
    /// `WorldGen.GetCactusType(x, y, frameX, frameY, ...)`.
    fn cactus_type(&self, x: i32, y: i32, frame_x: i32, frame_y: i32) -> Cactus;
    /// `WorldGen.GetBiomeInfluence(startX, endX, startY, endY, ...)`.
    fn biome_influence(&self, start_x: i32, end_x: i32, start_y: i32, end_y: i32) -> BiomeInfluence;
    /// `GetTileBaseOption(x, y, tileType, tileCache)`: the option of a tile. The default is `map_option::get_tile_base_option`
    /// (parts 8f3a3 and 8f3a4).
    fn tile_base_option(&self, x: i32, y: i32, tile_type: i32, tile: &Tile) -> i32 {
        crate::map_option::get_tile_base_option(self, x, y, tile_type, tile)
    }
}

/// `MultiplyMapColor(color, multiplier)`: the colour times the multiplier, the alpha kept. The channel product is
/// truncated and clamped to 0-255 (XNA's `Color * float`; the FNA source is not in the repo, so this is the assumed rule).
pub fn multiply_map_color(color: [u8; 4], multiplier: f32) -> [u8; 4] {
    let mut out = color;
    for c in 0..3 {
        out[c] = ((color[c] as f32 * multiplier) as i32).clamp(0, 255) as u8;
    }
    out[3] = color[3];
    out
}

/// `HasOption(tileType, option)`: `option < tileOptionCounts[tileType]`.
pub fn has_option(t: &MapTables, tile_type: i32, option: i32) -> bool {
    option < t.tile_option_counts[tile_type as usize]
}

/// `TileToLookup(tileType, option)`: `tileLookup[tileType] + option`. The C# asserts are kept as `assert!`.
pub fn tile_to_lookup(t: &MapTables, tile_type: i32, option: i32) -> i32 {
    assert!((0..=t.tile_count).contains(&tile_type), "MapHelper.TileToLookup passed a bad tileType: {tile_type}");
    assert!(option >= 0, "MapHelper.TileToLookup passed a bad option: {option}");
    assert!(
        option < t.tile_option_counts[tile_type as usize],
        "MapHelper.TileToLookup passed an option for tileType {tile_type} that does not exist: {option}"
    );
    t.tile_lookup[tile_type as usize] as i32 + option
}

/// `LookupCount()`: the length of `colorLookup`.
pub fn lookup_count(t: &MapTables) -> usize {
    t.color_lookup.len()
}

/// `IsBackground(mapType)`: `mapType >= skyPosition`.
pub fn is_background(t: &MapTables, map_type: i32) -> bool {
    map_type >= t.sky_position as i32
}

/// `MapColor(type, ref oldColor, colorType)` (1824-1876): the tile's colour painted by `colorType` (the paint colour
/// of `WorldGen.paintColor`). Paint 29 darkens by the blue fraction, paint 30 inverts (half for the wall range), and any
/// other paint multiplies by the brightest channel. The alpha is not changed.
fn map_color(t: &MapTables, tile_type: u16, old: &mut [u8; 4], color_type: u8) {
    let paint = paint_color(color_type as i32);
    let mut num = old[0] as f32 / 255.0;
    let mut num2 = old[1] as f32 / 255.0;
    let mut num3 = old[2] as f32 / 255.0;
    // The C# code swaps the brightest value into `num` in two steps; `num3` may end up holding another channel.
    if num2 > num {
        std::mem::swap(&mut num, &mut num2);
    }
    if num3 > num {
        std::mem::swap(&mut num, &mut num3);
    }
    match color_type {
        29 => {
            let num7 = num3 * 0.3;
            for c in 0..3 {
                old[c] = (paint[c] as f32 * num7) as u8;
            }
        }
        30 => {
            if tile_type >= t.wall_range_start && tile_type <= t.wall_range_end {
                for c in 0..3 {
                    old[c] = ((255 - old[c] as i32) as f32 * 0.5) as u8;
                }
            } else {
                for c in 0..3 {
                    old[c] = (255 - old[c] as i32) as u8;
                }
            }
        }
        _ => {
            let num6 = num;
            for c in 0..3 {
                old[c] = (paint[c] as f32 * num6) as u8;
            }
        }
    }
}

/// `GetMapTileXnaColor(tile, i, j)` (1877-1895): the colour of a copy tile, painted and scaled by its light. The C#
/// `i` and `j` are not read, so they are not passed.
pub fn get_map_tile_xna_color(t: &MapTables, tile: &MapTile) -> [u8; 4] {
    let mut old = t.color_lookup[tile.tile_type as usize];
    let color = tile.color();
    if color > 0 {
        map_color(t, tile.tile_type, &mut old, color);
    }
    if tile.light == u8::MAX {
        return old;
    }
    let num = tile.light as f32 / 255.0;
    for c in 0..3 {
        old[c] = (old[c] as f32 * num) as u8;
    }
    old
}

/// The values `CreateMapTile` builds up: `newColor`, `newLight`, `baseType` and `baseOption`.
#[derive(Clone, Copy, Debug, Default)]
struct Acc {
    new_color: i32,
    new_light: i32,
    base_type: i32,
    base_option: i32,
}

/// `CalcSkyGradient(skyPosition, maxSkyGradients, j)` (2079-2084): the gradient entry at depth `j`.
pub fn calc_sky_gradient(sky_position: u16, max_sky_gradients: i32, j: i32, world_surface: f64) -> i32 {
    let num = ((max_sky_gradients - 1) as f64 * (j as f64 / world_surface)) as u8 as i32;
    sky_position as i32 + num
}

/// `GetBackgroundType(i, j, ref newLight)` (2028-2078): the sky, underground, cavern or underworld entry, with the snow
/// amount of the scene (or of the discovered copy around the tile, when the tile is outside the scene area).
fn get_background_type<E: MapEnv + ?Sized>(env: &E, i: i32, j: i32, new_light: &mut i32) -> i32 {
    let lay = env.layers();
    let t = env.tables();
    if (j as f64) < lay.world_surface {
        if lay.remix_world {
            *new_light = 5;
            return 100;
        }
        *new_light = 255;
        return calc_sky_gradient(t.sky_position, 256, j, lay.world_surface);
    }
    if j < lay.underworld_layer {
        let mut b: u8 = 0;
        if !lay.generating_world {
            let scene = env.scene();
            if !scene.area.contains(i, j) {
                // The scan of 49 copy tiles, 10 apart, from (i - 36, j - 36) to (i + 24, j + 24); stops at the first snow.
                'scan: for k in (i - 36..=i + 30).step_by(10) {
                    for l in (j - 36..=j + 30).step_by(10) {
                        let ty = env.map_type(k, l);
                        if t.snow_types.contains(&ty) {
                            b = u8::MAX;
                            break 'scan;
                        }
                    }
                }
            } else {
                b = (scene.snowiness.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
        if (j as f64) < lay.rock_layer {
            return t.dirt_position as i32 + b as i32;
        }
        return t.rock_position as i32 + b as i32;
    }
    t.hell_position as i32
}

/// `GetWallType(i, j, tileCache, ...)` (1988-2027).
fn get_wall_type<E: MapEnv + ?Sized>(env: &E, i: i32, tc: &Tile, acc: &mut Acc) {
    let t = env.tables();
    let flag = tc.invisible_wall();
    if tc.wall > 0 && tc.fullbright_wall() && !flag {
        acc.new_light = 255;
    }
    if tc.liquid > 32 {
        acc.base_type = t.liquid_position as i32 + tc.liquid_type() as i32;
    } else if !tc.invisible_wall() && tc.wall > 0 && (tc.wall as i32) < t.wall_count {
        let wall = tc.wall as usize;
        acc.base_type = t.wall_lookup[wall] as i32;
        acc.new_color = tc.wall_color() as i32;
        match wall {
            21 | 88 | 89 | 90 | 91 | 92 | 93 | 168 | 241 => acc.new_color = 0,
            27 => acc.base_option = i % 2,
            _ => acc.base_option = 0,
        }
    }
}

/// `GetTileType(i, j, tileCache, ...)` (1926-1987).
fn get_tile_type<E: MapEnv + ?Sized>(env: &E, i: i32, j: i32, tc: &Tile, acc: &mut Acc) {
    let lay = env.layers();
    let t = env.tables();
    if (lay.show_unbreakable_wall && tc.wall == 350) || !tc.active() {
        return;
    }
    let mut num = tc.tile_type as i32;
    acc.base_type = t.tile_lookup[num as usize] as i32;
    let flag = tc.invisible_block();
    if tc.fullbright_block() && !flag {
        acc.new_light = 255;
    }
    if flag {
        acc.base_type = 0;
        return;
    }
    match num {
        5 => {
            if env.is_mushroom_tree(i, j) {
                acc.base_option = 1;
            }
            acc.new_color = tc.color() as i32;
            return;
        }
        51 | 697 => {
            if (i + j) % 2 == 0 {
                acc.base_type = 0;
            }
        }
        19 => {
            if tc.frame_y == 864 {
                acc.base_type = 0;
            }
        }
        184 => {
            if tc.frame_x as i32 / 22 == 10 {
                num = 627;
                acc.base_type = t.tile_lookup[num as usize] as i32;
            }
        }
        _ => {}
    }
    if acc.base_type != 0 {
        acc.base_option = env.tile_base_option(i, j, num, tc);
        acc.new_color = if num == 160 { 0 } else { tc.color() as i32 };
    }
}

/// `CreateMapTile(i, j, Light, backgroundOverride)` (1901-1925): the copy's record of the tile at `(i, j)`, from the
/// native tile `tile` and the light byte `light`. `background_override` 0 means none (vanilla's default).
pub fn create_map_tile<E: MapEnv + ?Sized>(
    env: &E,
    i: i32,
    j: i32,
    tile: &Tile,
    light: u8,
    background_override: i32,
) -> MapTile {
    let mut acc = Acc { new_color: 0, new_light: light as i32, base_type: 0, base_option: 0 };
    get_tile_type(env, i, j, tile, &mut acc);
    if acc.base_type == 0 {
        get_wall_type(env, i, tile, &mut acc);
    }
    if acc.base_type == 0 {
        acc.new_color = 0;
        acc.new_light = light as i32;
        acc.base_type = if background_override == 0 {
            get_background_type(env, i, j, &mut acc.new_light)
        } else {
            background_override
        };
    }
    MapTile::create((acc.base_type + acc.base_option) as u16, acc.new_light as u8, acc.new_color as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A TEST FIXTURE, not vanilla's tables. The layout only keeps the indices apart: `tile_lookup[t] = t + 1`, walls at
    /// 1200 + w, sky 3200, dirt 3500, rock 3800, hell 4100, liquid 2400, and a colour per entry from a formula. The
    /// real values come from part 8f3a2.
    fn fixture_tables() -> MapTables {
        let tile_count = 700;
        let wall_count = 300;
        let color_len = 4200;
        let color_lookup = (0..color_len).map(|i| [(i % 256) as u8, ((i / 256) * 40) as u8, 77, 255]).collect();
        MapTables {
            color_lookup,
            tile_lookup: (0..tile_count).map(|t| (t + 1) as u16).collect(),
            tile_option_counts: vec![1; tile_count],
            wall_lookup: (0..wall_count).map(|w| (1200 + w) as u16).collect(),
            wall_option_counts: vec![1; wall_count],
            tile_count: tile_count as i32,
            wall_count: wall_count as i32,
            liquid_position: 2400,
            sky_position: 3200,
            dirt_position: 3500,
            rock_position: 3800,
            hell_position: 4100,
            snow_types: vec![147],
            wall_range_start: 1200 + 10,
            wall_range_end: 1200 + 20,
        }
    }

    /// The fixture env: flat values, with the copy's type and the option as fields.
    struct Fx {
        t: MapTables,
        layers: WorldLayers,
        zones: SceneZones,
        scene: SceneCapture,
        map_type: fn(i32, i32) -> u16,
        mushroom: bool,
    }

    impl Fx {
        fn new() -> Self {
            Self {
                t: fixture_tables(),
                layers: WorldLayers {
                    max_tiles_x: 4200,
                    world_surface: 1000.0,
                    rock_layer: 1500.0,
                    underworld_layer: 2000,
                    remix_world: false,
                    generating_world: false,
                    beach_distance: 380,
                    show_unbreakable_wall: false,
                },
                zones: SceneZones::default(),
                scene: SceneCapture { area: MapRect { x: 0, y: 0, w: 0, h: 0 }, snowiness: 0.0 },
                map_type: |_, _| 0,
                mushroom: false,
            }
        }
    }

    impl MapEnv for Fx {
        fn tables(&self) -> &MapTables {
            &self.t
        }
        fn layers(&self) -> WorldLayers {
            self.layers
        }
        fn zones(&self) -> SceneZones {
            self.zones
        }
        fn scene(&self) -> SceneCapture {
            self.scene
        }
        fn map_type(&self, x: i32, y: i32) -> u16 {
            (self.map_type)(x, y)
        }
        fn is_mushroom_tree(&self, _x: i32, _y: i32) -> bool {
            self.mushroom
        }
        fn cactus_type(&self, _x: i32, _y: i32, _fx: i32, _fy: i32) -> Cactus {
            Cactus::default()
        }
        fn biome_influence(&self, _a: i32, _b: i32, _c: i32, _d: i32) -> BiomeInfluence {
            BiomeInfluence::default()
        }
    }

    /// A tile with the given type and the active flag (s_header 0x20) and colour bits.
    fn active_tile(tile_type: u16, color: u8) -> Tile {
        let mut t = Tile { tile_type, s_header: 0x20, ..Tile::default() };
        t.s_header |= color as u16 & 0x1F;
        t
    }

    fn paint_of(color: i32) -> [u8; 4] {
        paint_color(color)
    }

    #[test]
    fn multiply_keeps_alpha_and_truncates() {
        assert_eq!(multiply_map_color([200, 100, 50, 7], 0.5), [100, 50, 25, 7]);
        // 255 * 0.3 = 76.5 truncates to 76.
        assert_eq!(multiply_map_color([255, 255, 255, 255], 0.3), [76, 76, 76, 255]);
    }

    #[test]
    fn option_counts_and_lookup() {
        let mut t = fixture_tables();
        t.tile_option_counts[5] = 3;
        assert!(has_option(&t, 5, 2));
        assert!(!has_option(&t, 5, 3));
        assert_eq!(tile_to_lookup(&t, 5, 2), 6 + 2);
        assert_eq!(lookup_count(&t), 4200);
    }

    #[test]
    #[should_panic(expected = "does not exist")]
    fn tile_to_lookup_asserts_on_missing_option() {
        let t = fixture_tables();
        tile_to_lookup(&t, 5, 1);
    }

    #[test]
    fn is_background_from_sky() {
        let t = fixture_tables();
        assert!(is_background(&t, 3200));
        assert!(!is_background(&t, 3199));
    }

    #[test]
    fn scene_capture_centres_the_scan_and_is_half_open() {
        let c = capture_scene_state((1000, 500), 3000);
        assert_eq!(c.area, MapRect { x: 916, y: 438, w: 169, h: 124 });
        assert_eq!(c.snowiness, 0.5);
        assert!(c.area.contains(916, 438));
        assert!(c.area.contains(1084, 561));
        assert!(!c.area.contains(1085, 561));
        assert!(!c.area.contains(1084, 562));
    }

    #[test]
    fn copy_colour_without_paint_and_full_light() {
        let t = fixture_tables();
        let tile = MapTile::create(9, 255, 0);
        assert_eq!(get_map_tile_xna_color(&t, &tile), t.color_lookup[9]);
    }

    #[test]
    fn copy_colour_scales_by_light_and_truncates() {
        let t = fixture_tables();
        // Colour entry 9 is [9, 0, 77, 255]; light 128 gives 9 * 128 / 255 = 4.5 -> 4, 0, 77 * 0.50196 = 38.65 -> 38.
        let tile = MapTile::create(9, 128, 0);
        assert_eq!(get_map_tile_xna_color(&t, &tile), [4, 0, 38, 255]);
    }

    #[test]
    fn paint_one_is_red_and_takes_the_brightest_channel() {
        let t = fixture_tables();
        // Entry 255 is [255, 0, 77, 255]: num = 1.0 (red is brightest), so the paint (255, 0, 0) is kept as is.
        let tile = MapTile::create(255, 255, 1);
        assert_eq!(get_map_tile_xna_color(&t, &tile), [255, 0, 0, 255]);
    }

    #[test]
    fn paint_29_uses_the_blue_channel_after_the_swap() {
        let mut t = fixture_tables();
        // The colour entry is set directly to [50, 100, 200].
        t.color_lookup[9] = [50, 100, 200, 255];
        let tile = MapTile::create(9, 255, 29);
        // num2 (100) > num (50): swap, num = 100/255, num2 = 50/255. num3 (200) > num (100): swap, num3 = 100/255.
        // So paint 29 uses num3 = 100/255 (the G channel), not the B channel.
        let num3 = 100.0f32 / 255.0;
        let p = paint_of(29);
        let num7 = num3 * 0.3f32;
        let expect = [(p[0] as f32 * num7) as u8, (p[1] as f32 * num7) as u8, (p[2] as f32 * num7) as u8, 255];
        assert_eq!(get_map_tile_xna_color(&t, &tile), expect);
    }

    #[test]
    fn paint_30_inverts_and_halves_for_the_wall_range() {
        let mut t = fixture_tables();
        t.color_lookup[9] = [100, 100, 100, 255];
        t.color_lookup[10] = [100, 100, 100, 255];
        // Tile (outside the wall range): 255 - 100 = 155.
        let tile = MapTile::create(9, 255, 30);
        assert_eq!(get_map_tile_xna_color(&t, &tile), [155, 155, 155, 255]);
        // Wall range (1210 is inside 1210..=1220): (255 - 100) * 0.5 = 77.5 -> 77.
        let mut t2 = t.clone();
        t2.color_lookup[1210] = [100, 100, 100, 255];
        let wall = MapTile::create(1210, 255, 30);
        assert_eq!(get_map_tile_xna_color(&t2, &wall), [77, 77, 77, 255]);
    }

    #[test]
    fn active_plain_tile_takes_its_lookup_and_colour() {
        let mut fx = Fx::new();
        fx.zones = SceneZones::default();
        // Tile type 4: lookup 5, option 0 (case 4 is 0), colour 3.
        let tile = active_tile(4, 3);
        let mt = create_map_tile(&fx, 10, 10, &tile, 200, 0);
        assert_eq!(mt.tile_type, 5);
        assert_eq!(mt.light, 200);
        assert_eq!(mt.color(), 3);
        assert_eq!(mt.extra(), 3 | 0x80);
    }

    #[test]
    fn tile_160_has_no_colour_and_takes_its_option() {
        let mut fx = Fx::new();
        fx.t.tile_option_counts[160] = 9;
        let tile = active_tile(160, 7);
        let mt = create_map_tile(&fx, 3, 4, &tile, 255, 0);
        // Option (3 + 4) % 9 = 7 (case 160); the colour is dropped for 160.
        assert_eq!(mt.tile_type, 161 + 7);
        assert_eq!(mt.color(), 0);
    }

    #[test]
    fn mushroom_tree_adds_option_one() {
        let mut fx = Fx::new();
        fx.mushroom = true;
        let tile = active_tile(5, 2);
        let mt = create_map_tile(&fx, 0, 0, &tile, 255, 0);
        assert_eq!(mt.tile_type, 6 + 1);
        assert_eq!(mt.color(), 2);
    }

    #[test]
    fn invisible_block_falls_through_to_the_background() {
        let fx = Fx::new();
        // Invisible block (b_header3 0x20) on an active tile: no base type, then no wall, then the sky (j < surface).
        let mut tile = active_tile(4, 0);
        tile.b_header3 = 0x20 | 0x80;
        let mt = create_map_tile(&fx, 5, 10, &tile, 40, 0);
        // Depth 10 of surface 1000: 255 * 0.01 = 2.55 -> 2.
        assert_eq!(mt.tile_type, 3200 + 2);
        // Fullbright block is not applied to an invisible block: the light is the sky's 255 anyway, check the sky
        // path keeps 255.
        assert_eq!(mt.light, 255);
    }

    #[test]
    fn fullbright_block_sets_light_when_not_invisible() {
        let fx = Fx::new();
        let mut tile = active_tile(4, 0);
        tile.b_header3 = 0x80;
        let mt = create_map_tile(&fx, 0, 0, &tile, 10, 0);
        assert_eq!(mt.light, 255);
        assert_eq!(mt.tile_type, 5);
    }

    #[test]
    fn liquid_above_32_uses_the_liquid_entry() {
        let fx = Fx::new();
        let mut tile = Tile::default();
        tile.liquid = 200;
        tile.b_header = 2 << 5; // liquid type 2 (honey)
        let mt = create_map_tile(&fx, 0, 0, &tile, 90, 0);
        assert_eq!(mt.tile_type, 2400 + 2);
        assert_eq!(mt.light, 90);
    }

    #[test]
    fn wall_with_colour_and_option_twenty_seven_uses_column_parity() {
        let fx = Fx::new();
        let mut tile = Tile { wall: 27, ..Tile::default() };
        tile.b_header = 6; // wall colour 6
        let odd = create_map_tile(&fx, 3, 0, &tile, 255, 0);
        assert_eq!(odd.tile_type, 1200 + 27 + 1);
        assert_eq!(odd.color(), 6);
        let even = create_map_tile(&fx, 4, 0, &tile, 255, 0);
        assert_eq!(even.tile_type, 1200 + 27);
    }

    #[test]
    fn wall_21_drops_its_colour() {
        let fx = Fx::new();
        let mut tile = Tile { wall: 21, ..Tile::default() };
        tile.b_header = 9;
        let mt = create_map_tile(&fx, 0, 0, &tile, 255, 0);
        assert_eq!(mt.tile_type, 1200 + 21);
        assert_eq!(mt.color(), 0);
    }

    #[test]
    fn sky_gradient_and_remix_light() {
        let mut fx = Fx::new();
        let tile = Tile::default();
        // Empty tile at depth 500 (surface 1000): sky entry 3200 + 255 * 0.5 = 127.5 -> 127, light 255.
        let mt = create_map_tile(&fx, 0, 500, &tile, 30, 0);
        assert_eq!(mt.tile_type, 3200 + 127);
        assert_eq!(mt.light, 255);
        fx.layers.remix_world = true;
        let remix = create_map_tile(&fx, 0, 500, &tile, 30, 0);
        assert_eq!(remix.tile_type, 100);
        assert_eq!(remix.light, 5);
    }

    #[test]
    fn background_override_is_used_as_is() {
        let fx = Fx::new();
        let mt = create_map_tile(&fx, 0, 500, &Tile::default(), 30, 1234);
        assert_eq!(mt.tile_type, 1234);
        assert_eq!(mt.light, 30);
    }

    #[test]
    fn underworld_is_hell_with_the_light_kept() {
        let fx = Fx::new();
        let mt = create_map_tile(&fx, 0, 2100, &Tile::default(), 33, 0);
        assert_eq!(mt.tile_type, 4100);
        assert_eq!(mt.light, 33);
    }

    #[test]
    fn underground_snow_from_the_copy_scan() {
        let mut fx = Fx::new();
        // Surface 1000, rock 1500: depth 1200 is the dirt layer. The copy holds snow (147) one tile away.
        fx.map_type = |x, _| if x == 10 + 24 { 147 } else { 0 };
        let mt = create_map_tile(&fx, 10, 1200, &Tile::default(), 20, 0);
        assert_eq!(mt.tile_type, 3500 + 255);
        // No snow in the copy: dirt + 0.
        fx.map_type = |_, _| 0;
        let none = create_map_tile(&fx, 10, 1200, &Tile::default(), 20, 0);
        assert_eq!(none.tile_type, 3500);
        // Rock layer (depth 1600) with no snow: the rock entry.
        let rock = create_map_tile(&fx, 10, 1600, &Tile::default(), 20, 0);
        assert_eq!(rock.tile_type, 3800);
    }

    #[test]
    fn scene_area_snowiness_replaces_the_scan() {
        let mut fx = Fx::new();
        fx.scene = capture_scene_state((10, 1200), 3000);
        // Inside the area: snowiness 0.5 -> 127 (truncated from 127.5).
        let inside = create_map_tile(&fx, 10, 1200, &Tile::default(), 20, 0);
        assert_eq!(inside.tile_type, 3500 + 127);
        // Outside the area the copy is scanned: with no snow there, dirt + 0.
        let outside = create_map_tile(&fx, 500, 1200, &Tile::default(), 20, 0);
        assert_eq!(outside.tile_type, 3500);
    }

    #[test]
    fn generating_world_skips_the_snow() {
        let mut fx = Fx::new();
        fx.map_type = |_, _| 147;
        fx.layers.generating_world = true;
        let mt = create_map_tile(&fx, 10, 1200, &Tile::default(), 20, 0);
        assert_eq!(mt.tile_type, 3500);
    }

    #[test]
    fn part_two_types_take_their_option_from_the_frame() {
        // Type 227 is a part 8f3a4 case (`frameX / 34`): the fixture lookup is t + 1, so 227 + 10 = 238.
        let fx = Fx::new();
        let mut tile = active_tile(227, 1);
        tile.frame_x = 340;
        assert_eq!(create_map_tile(&fx, 0, 0, &tile, 255, 0).tile_type, 238);
        // Type 184 (`frameX / 22`, frame X 66 is not the 627 case): 185 + 3 = 188.
        let mut tile = active_tile(184, 1);
        tile.frame_x = 66;
        assert_eq!(create_map_tile(&fx, 0, 0, &tile, 255, 0).tile_type, 188);
    }

    #[test]
    fn tile_184_with_frame_ten_becomes_627() {
        let fx = Fx::new();
        let mut tile = active_tile(184, 4);
        tile.frame_x = 22 * 10;
        let mt = create_map_tile(&fx, 0, 0, &tile, 255, 0);
        assert_eq!(mt.tile_type, 628);
    }

    #[test]
    fn tile_51_on_even_parity_falls_to_background() {
        let fx = Fx::new();
        let mt = create_map_tile(&fx, 2, 2, &active_tile(51, 0), 60, 0);
        assert_eq!(mt.tile_type, 3200 + 0);
        assert_eq!(mt.light, 255);
        // Odd parity keeps the tile.
        let odd = create_map_tile(&fx, 3, 2, &active_tile(51, 0), 60, 0);
        assert_eq!(odd.tile_type, 52);
    }
}

/// Checks of the generated vanilla tables (`MapTables::vanilla()`). The expected values are read from pristine
/// `Map/MapHelper.cs` by hand (the line numbers are given), not from the generator's output.
#[cfg(test)]
mod vanilla_table_tests {
    use super::*;

    /// The colour of option `opt` of tile type `tile`.
    fn tile_color(t: &MapTables, tile: i32, opt: i32) -> [u8; 4] {
        t.color_lookup[tile_to_lookup(t, tile, opt) as usize]
    }

    fn wall_color(t: &MapTables, wall: usize, opt: usize) -> [u8; 4] {
        t.color_lookup[t.wall_lookup[wall] as usize + opt]
    }

    #[test]
    fn counts_match_the_layout() {
        let t = MapTables::vanilla();
        assert_eq!(t.tile_count, 754);
        assert_eq!(t.wall_count, 367);
        assert_eq!(t.tile_option_counts.len(), 754);
        assert_eq!(t.tile_lookup.len(), 754);
        assert_eq!(t.wall_option_counts.len(), 367);
        assert_eq!(t.wall_lookup.len(), 367);
        assert_eq!(t.snow_types.len(), 6);
        let tile_total: i32 = t.tile_option_counts.iter().sum();
        let wall_total: i32 = t.wall_option_counts.iter().sum();
        // colorLookup = 1 (transparent) + the options + liquid 4 + sky 256 + dirt 256 + rock 256 + hell 1
        assert_eq!(t.color_lookup.len() as i32, 1 + tile_total + wall_total + 773);
        assert_eq!(t.color_lookup.len() as i32, t.hell_position as i32 + 1);
    }

    #[test]
    fn layer_positions_are_consecutive() {
        let t = MapTables::vanilla();
        assert_eq!(t.tile_lookup[0], 1, "tilePosition starts at 1");
        assert_eq!(t.wall_range_start, 1 + t.tile_option_counts.iter().sum::<i32>() as u16, "walls follow the tiles");
        assert_eq!(t.wall_range_end as i32, t.wall_range_start as i32 + t.wall_option_counts.iter().sum::<i32>());
        assert_eq!(t.liquid_position, t.wall_range_end);
        assert_eq!(t.sky_position, t.liquid_position + 4);
        assert_eq!(t.dirt_position, t.sky_position + 256);
        assert_eq!(t.rock_position, t.dirt_position + 256);
        assert_eq!(t.hell_position, t.rock_position + 256);
    }

    #[test]
    fn option_counts_read_by_hand() {
        let t = MapTables::vanilla();
        assert_eq!(t.tile_option_counts[0], 1, "tile 0: array[0][0] only (line 239)");
        assert_eq!(t.tile_option_counts[518], 3, "tile 518: options 0-2 (lines 222-224)");
        assert_eq!(t.tile_option_counts[519], 6, "tile 519: options 0-5 (lines 225-230)");
        assert_eq!(t.wall_option_counts[27], 2, "wall 27: options 0-1 (lines 1384-1385)");
        assert_eq!(t.wall_option_counts[158], 1, "wall 158: option 0 (line 1284)");
        assert!(t.tile_option_counts.iter().all(|&c| (0..=13).contains(&c)));
    }

    #[test]
    fn tile_colours_read_by_hand() {
        let t = MapTables::vanilla();
        assert_eq!(tile_color(&t, 0, 0), [151, 107, 75, 255], "tile 0 (line 238-239)");
        assert_eq!(tile_color(&t, 1, 0), [128, 128, 128, 255], "tile 1 (line 263-264)");
        assert_eq!(tile_color(&t, 656, 0), [21, 124, 212, 255], "tile 656 (line 216)");
        assert_eq!(tile_color(&t, 701, 0), tile_color(&t, 656, 0), "tile 701 is a copy of 656 (line 217)");
        assert_eq!(tile_color(&t, 518, 1), [48, 208, 234, 255], "tile 518 option 1 (line 223)");
        assert_eq!(tile_color(&t, 519, 3), [208, 80, 80, 255], "tile 519 option 3 (line 228)");
        assert_eq!(tile_color(&t, 751, 0), [128, 128, 128, 255], "tile 751 is Color.Gray (line 1134)");
        assert_eq!(tile_color(&t, 740, 0), [211, 211, 211, 255], "tile 740 is Color.LightGray (line 1260)");
        assert_eq!(tile_color(&t, 749, 0), [121, 121, 121, 255], "tile 749: 0.95 of tile 138's (128,128,128) (line 1269)");
    }

    #[test]
    fn wall_colours_read_by_hand() {
        let t = MapTables::vanilla();
        assert_eq!(wall_color(&t, 158, 0), [107, 49, 154, 255], "wall 158 (line 1284)");
        assert_eq!(wall_color(&t, 27, 0), [88, 61, 46, 255], "wall 27 option 0 (line 1384)");
        assert_eq!(wall_color(&t, 27, 1), [52, 52, 52, 255], "wall 27 option 1 (line 1385)");
    }

    #[test]
    fn liquid_colours_read_by_hand() {
        let t = MapTables::vanilla();
        let p = t.liquid_position as usize;
        assert_eq!(t.color_lookup[p], [9, 61, 191, 255], "water (MapHelper array3, line 1273-1277)");
        assert_eq!(t.color_lookup[p + 1], [253, 32, 3, 255], "lava");
        assert_eq!(t.color_lookup[p + 2], [254, 194, 20, 255], "honey");
        assert_eq!(t.color_lookup[p + 3], [161, 127, 255, 255], "shimmer");
    }

    #[test]
    fn gradients_read_by_hand() {
        let t = MapTables::vanilla();
        let sky = t.sky_position as usize;
        assert_eq!(t.color_lookup[sky], [50, 40, 255, 255], "sky 0 is color6 (50,40,255)");
        // num8 = 128 / 256 = 0.5: R = 50 * 0.5 + 145 * 0.5 = 97.5, G = 40 * 0.5 + 185 * 0.5 = 112.5, B = 255
        assert_eq!(t.color_lookup[sky + 128], [97, 112, 255, 255], "sky 128 (truncated halves)");
        let dirt = t.dirt_position as usize;
        assert_eq!(t.color_lookup[dirt], [88, 61, 46, 255], "dirt 0 is color8 (88,61,46)");
        // color9 is (37,78,123) when the dirt loop runs (line 1673); num11 = 1 at 255
        assert_eq!(t.color_lookup[dirt + 255], [37, 78, 123, 255], "dirt 255 is color9 (line 1673)");
        let rock = t.rock_position as usize;
        assert_eq!(t.color_lookup[rock], [74, 67, 60, 255], "rock 0 is color10 (74,67,60)");
        // color9 was reassigned to (53,70,97) at line 1682, before the rock loop
        assert_eq!(t.color_lookup[rock + 255], [53, 70, 97, 255], "rock 255 uses the reassigned color9 (line 1682)");
        assert_eq!(t.color_lookup[t.hell_position as usize], [50, 44, 38, 255], "hell is color11 (line 1717)");
    }

    #[test]
    fn snow_types_come_from_the_tile_lookup() {
        let t = MapTables::vanilla();
        for (slot, tile) in [(0usize, 147usize), (1, 161), (2, 162), (3, 163), (4, 164), (5, 200)] {
            assert_eq!(t.snow_types[slot], t.tile_lookup[tile], "snowTypes[{slot}] = tileLookup[{tile}]");
        }
    }

    #[test]
    fn every_tile_option_resolves() {
        let t = MapTables::vanilla();
        for tile in 0..t.tile_count {
            let n = t.tile_option_counts[tile as usize];
            for opt in 0..n {
                assert!(has_option(&t, tile, opt));
                let _ = tile_to_lookup(&t, tile, opt);
            }
        }
    }
}
