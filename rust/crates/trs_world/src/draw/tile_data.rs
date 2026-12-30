//! `TileDrawing.GetTileDrawData` (plans/67-world-layers.md, 5d): per tile, the frame, size, offsets, flip and glow the
//! tile draws with, ported branch for branch from `TileDrawing.cs` (lines 4567-6632) with the world-reading helpers it
//! calls (`GetTreeBiome`, `GetPalmTreeBiome`, `InAPlaceWithWind`, the critter-cage frame helpers, and from `WorldGen`
//! `SolidTile`, `GetCactusType`, `GetBiomeInfluence`). Out-of-world reads see an empty tile.
//!
//! Animation and effect state that [`DrawEnv`] does not hold yet lives in [`DrawAnim`], whose default is vanilla's
//! resting value for each kind (see its fields). Vanilla reads no `Main.rand` here.
//!
//! Colours follow FNA (the pristine build links FNA.dll): `Color * float` is `new Color((int)(R * s), …)` per channel,
//! clamped to 0-255 by the constructor; `Color.Lerp` is `(int)MathHelper.Lerp(a, b, clamp(amount, 0, 1))` per channel.

use std::collections::HashMap;

use super::{DrawEnv, Tex};
use crate::tables::{main, tile_sets, wall_sets};
use crate::{Tile, World};

/// The outputs of `GetTileDrawData`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileDrawData {
    /// `tileFrameX` / `tileFrameY` after the method's adjustments (it takes them by `ref`).
    pub frame_x: i16,
    pub frame_y: i16,
    pub width: i32,
    pub height: i32,
    pub top: i32,
    pub half_brick_height: i32,
    pub add_fr_x: i32,
    pub add_fr_y: i32,
    /// `tileSpriteEffect == SpriteEffects.FlipHorizontally`.
    pub flip_x: bool,
    /// `glowTexture`, `glowSourceRect`, `glowColor` (0-255 RGBA), when the method sets a glow texture.
    pub glow: Option<(Tex, [i32; 4], [u8; 4])>,
    /// The method's write to `Main.tileShine2[type]` (types 185 and 186 only): vanilla flips the global flag per
    /// tile, and the same `DrawSingleTile` reads it back in `ShouldTileShine`, so it is this tile's shine flag.
    /// `None` when the method does not write it.
    pub shine2: Option<bool>,
    /// The method set `Main.critterCage = true` (any critter cage or jar was drawn this frame).
    pub critter_cage: bool,
}

/// `Main.cageFrames`.
pub const CAGE_FRAMES: i32 = 25;

/// `WorldGen.beachDistance`.
const BEACH_DISTANCE: i32 = 380;

/// The critter-cage frame tables `GetTileDrawData` reads (`Main.bunnyCageFrame`, …). Two-dimensional ones
/// (`scorpionCageFrame`, `slugCageFrame`, `butterflyCageFrame`, `dragonflyJarFrame`, `jellyfishCageFrame`) use the
/// row argument of [`DrawAnim::cage_frame`]; the others use row 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cage {
    Bunny,
    Turtle,
    Owl,
    Squirrel,
    Mallard,
    Duck,
    Grebe,
    Seagull,
    Bird,
    BlueBird,
    RedBird,
    Macaw,
    Scorpion,
    Penguin,
    Seahorse,
    Pufferfish,
    Snail,
    Snail2,
    Frog,
    Grasshopper,
    Mouse,
    Worm,
    Slug,
    Maggot,
    Rat,
    Ladybug,
    WaterStrider,
    FishBowl,
    LavaFishBowl,
    FairyJar,
    Butterfly,
    DragonflyJar,
    Jellyfish,
}

/// [`DrawEnv::anim`]: the animation and effect state `GetTileDrawData` reads that `DrawEnv`
/// does not have yet. `Default` is vanilla's resting value for each.
#[derive(Clone, Debug)]
pub struct DrawAnim {
    /// `Main.*CageFrame[row, i]` and the jar/bowl frames; missing entries are 0 (vanilla's arrays start zeroed).
    pub cage_frames: HashMap<(Cage, i32, i32), i32>,
    /// `Chest.frame` (1 half open, 2 open) of the chests that are not shut, by their top left tile.
    pub chest_lids: HashMap<(i32, i32), i32>,
    /// `Main.weatherVaneBobframe` (0-7); vanilla starts at 0.
    pub weather_vane_bobframe: i32,
    /// `LiquidRenderer._frameState` and `_waterfallFrameState` (0-16).
    pub liquid_state: [f32; 2],
    /// `Main.wFrCounter`, `wFrame`: the surface of the simple water.
    pub simple_water: [f32; 2],
    /// `WaterfallManager.CheckForWaterfall`: where the falls of the last search begin.
    pub waterfalls: std::collections::HashSet<(i32, i32)>,
    /// `Main.mouseTextColor` (pulses 190-255 in `DoUpdate_AnimateCursorColors`); default 255, the top of the pulse.
    pub mouse_text_color: u8,
    /// `Main.martianLight` (0-1, `DoUpdate_AnimateTileGlows`); vanilla starts at 1. `_martianGlow` is derived from it
    /// as `PreDrawTiles` does.
    pub martian_light: f32,
    /// `Main.demonTorch` (0-1, `DoUpdate_AnimateTileGlows`); vanilla starts at 1. The tile light reads it.
    pub demon_torch: f32,
    /// `Main.timeForVisualEffects`; 0.
    pub time_for_visual_effects: f64,
    /// `Main.TileFrameSeed`: the flames' jitter; the client steps it once per drawn frame.
    pub tile_frame_seed: super::flames::TileFrameSeed,
    /// `Main.dayTime`, `Main.time` and `Main.raining` (the tile light: the herbs and the lamps that glow by the hour); vanilla
    /// starts at true, 13500 and false.
    pub day_time: bool,
    pub time: f64,
    pub raining: bool,
    /// `Main.DiscoR/G/B`; vanilla starts at (255, 0, 0).
    pub disco: [i32; 3],
    /// `Main.GlobalTimeWrappedHourly` (seconds); 0.
    pub global_time_wrapped_hourly: f32,
    /// `Main.LocalPlayer.Center.X` (world pixels): type 579 picks its frame by which side of it the player stands; 0.
    pub local_player_center_x: f32,
    /// `BirthdayParty.PartyIsUp`; false.
    pub party_is_up: bool,
    /// `Main.remixWorld` (a world flag: wind blows below the surface instead); false.
    pub remix_world: bool,
    /// `TileDrawing._treeWindCounter`: the tree sway's phase, advanced once per frame by the update (`Update`, 1/240 s
    /// plus a term for `|WindForVisuals|`); 0 is vanilla's start value.
    pub tree_wind_counter: f64,
    /// `_grassWindCounter`, `_sunflowerWindCounter` and `_vineWindCounter`, likewise ([`DrawAnim::advance_wind`]).
    pub grass_wind_counter: f64,
    pub sunflower_wind_counter: f64,
    pub vine_wind_counter: f64,
    /// `TileDrawing._windGrid`.
    pub wind_grid: super::specials::WindGrid,
    /// `Main.sunCircle`: the turn of the orb over the lihzahrd altar.
    pub sun_circle: f32,
    /// `Main.moonPhase`, `Main.bloodMoon` and `Main.cloudAlpha` (the herbs in bloom, the moondial's glow).
    pub moon_phase: i32,
    pub blood_moon: bool,
    pub cloud_alpha: f32,
    /// `Main.sundialCooldown == 0` and `Main.moondialCooldown == 0`: they glow when they can be used.
    pub dials_ready: [bool; 2],
    /// What the local player's potions show.
    pub sight: super::sight::Sight,
    /// `Main.SettingsEnabled_TilesSwayInWind` (the option, on by default; off makes `GetWindCycle` return 0).
    pub tiles_sway_in_wind: bool,
    /// `WorldGen.hallowBG` (the hallow background style, 0-4; `GetHollowTreeFoliageStyle` reads it). The caller sets it
    /// from the header's `setBG(4, style)` byte (`header_bg.set_bg[4]`) when the file has one; 0 otherwise.
    pub hallow_bg: i32,
    /// `Animation.GetTemporaryFrame(x, y)`: running temporary animations by top-left tile; none.
    pub temporary_frames: HashMap<(i32, i32), i32>,
    /// `PressurePlateHelper.PressurePlatesPressed` keys; none pressed.
    pub pressure_plates_pressed: std::collections::HashSet<(i32, i32)>,
}

impl Default for DrawAnim {
    fn default() -> Self {
        Self {
            cage_frames: HashMap::new(),
            chest_lids: HashMap::new(),
            weather_vane_bobframe: 0,
            liquid_state: [0.0; 2],
            simple_water: [0.0, 1.0],
            waterfalls: Default::default(),
            mouse_text_color: 255,
            martian_light: 1.0,
            demon_torch: 1.0,
            time_for_visual_effects: 0.0,
            tile_frame_seed: Default::default(),
            day_time: true,
            time: 13500.0,
            raining: false,
            disco: [255, 0, 0],
            global_time_wrapped_hourly: 0.0,
            local_player_center_x: 0.0,
            party_is_up: false,
            remix_world: false,
            tree_wind_counter: 0.0,
            grass_wind_counter: 0.0,
            sunflower_wind_counter: 0.0,
            vine_wind_counter: 0.0,
            wind_grid: Default::default(),
            sun_circle: 0.0,
            moon_phase: 0,
            blood_moon: false,
            cloud_alpha: 0.0,
            dials_ready: [false; 2],
            sight: Default::default(),
            tiles_sway_in_wind: true,
            hallow_bg: 0,
            temporary_frames: HashMap::new(),
            pressure_plates_pressed: Default::default(),
        }
    }
}

impl DrawAnim {
    /// `TileDrawing.Update` for one tick (TileDrawing.cs 371): the counters of the sway, and the grid of who walked where.
    pub fn advance_wind(&mut self, wind: f32, walkers: impl Iterator<Item = ([f32; 2], [i32; 2], [f32; 2])>) {
        let num = f64::from(((wind.abs() - 0.08) / (1.2 - 0.08)).clamp(0.0, 1.0));
        for (counter, slow, more) in [
            (&mut self.tree_wind_counter, 240.0, 2.0),
            (&mut self.grass_wind_counter, 180.0, 4.0),
            (&mut self.sunflower_wind_counter, 420.0, 5.0),
            (&mut self.vine_wind_counter, 120.0, 0.4000000059604645),
        ] {
            *counter += 1.0 / slow + 1.0 / slow * num * more;
        }
        if self.tiles_sway_in_wind {
            self.wind_grid.update(walkers);
        }
        // `Main.DoDraw`, once per frame there.
        self.sun_circle += 0.01;
        if f64::from(self.sun_circle) > 6.285 {
            self.sun_circle -= 6.285;
        }
    }

    /// `LiquidRenderer.Update` (LiquidRenderer.cs 841) for one tick.
    pub fn advance_liquids(&mut self, wind: f32) {
        let mut speed = wind * 25.0;
        speed += if speed < 0.0 { -6.0 } else { 6.0 };
        let [flow, fall] = &mut self.liquid_state;
        *flow += speed / 60.0;
        if *flow < 0.0 {
            *flow += 16.0;
        }
        *flow %= 16.0;
        *fall = (*fall + 0.5 / 60.0) % 16.0;
        // `DoUpdate_AnimateWaterfalls`.
        let [count, frame] = &mut self.simple_water;
        *count += wind * 2.0;
        if *count > 4.0 {
            *count = 0.0;
            *frame += 1.0;
        }
        if *count < 0.0 {
            *count = 4.0;
            *frame -= 1.0;
        }
        if *frame > 16.0 {
            *frame = 1.0;
        }
        if *frame < 1.0 {
            *frame = 16.0;
        }
    }

    pub fn liquid_frame(&self) -> i32 {
        self.liquid_state[0] as i32
    }

    pub fn waterfall_frame(&self) -> i32 {
        self.liquid_state[1] as i32
    }

    pub fn cage_frame(&self, cage: Cage, row: i32, i: i32) -> i32 {
        self.cage_frames.get(&(cage, row, i)).copied().unwrap_or(0)
    }

    /// `Animation.GetTemporaryFrame(x, y, out frame)`.
    pub fn temporary_frame(&self, x: i32, y: i32) -> Option<i32> {
        self.temporary_frames.get(&(x, y)).copied()
    }

    /// `_martianGlow = new Color(b, b, b, 0)` with `b = (byte)(100f + 150f * Main.martianLight)` (`PreDrawTiles`).
    pub fn martian_glow(&self) -> [u8; 4] {
        let b = (100.0 + 150.0 * self.martian_light) as i32 as u8;
        [b, b, b, 0]
    }
}

/// `Color.White`.
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// `_meteorGlow`.
pub(super) const METEOR_GLOW: [u8; 4] = [100, 100, 100, 0];
/// `_lavaMossGlow`, `_kryptonMossGlow`, `_xenonMossGlow`, `_argonMossGlow`, `_violetMossGlow` (constant fields).
pub(super) const LAVA_MOSS_GLOW: [u8; 4] = [150, 100, 50, 0];
pub(super) const KRYPTON_MOSS_GLOW: [u8; 4] = [0, 200, 0, 0];
pub(super) const XENON_MOSS_GLOW: [u8; 4] = [0, 180, 250, 0];
pub(super) const ARGON_MOSS_GLOW: [u8; 4] = [225, 0, 125, 0];
pub(super) const VIOLET_MOSS_GLOW: [u8; 4] = [150, 0, 250, 0];

/// FNA `Color * float`.
fn color_mul(c: [u8; 4], s: f32) -> [u8; 4] {
    c.map(|v| ((v as f32 * s) as i32).clamp(0, 255) as u8)
}

/// FNA `Color.Lerp`.
fn color_lerp(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let t = amount.clamp(0.0, 1.0);
    let mut out = [0u8; 4];
    for i in 0..4 {
        let (va, vb) = (a[i] as f32, b[i] as f32);
        out[i] = ((va + (vb - va) * t) as i32).clamp(0, 255) as u8;
    }
    out
}

/// `Framing.GetTileSafely`: the tile, or an empty one outside the world.
fn tile_safe(world: &World, x: i32, y: i32) -> Tile {
    if world.in_bounds(x, y) {
        *world.tile(x, y)
    } else {
        Tile::default()
    }
}

/// `WorldGen.InWorld(x, y, fluff)`.
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= world.width as i32 - fluff || y < fluff || y >= world.height as i32 - fluff)
}

/// `WorldGen.SolidTile(i, j)` (`noDoors = false`); outside the world vanilla's index throws inside its `try`, giving
/// false.
fn solid_tile(world: &World, i: i32, j: i32) -> bool {
    if !world.in_bounds(i, j) {
        return false;
    }
    let t = world.tile(i, j);
    let ty = t.tile_type as u32;
    t.active()
        && main::TILE_SOLID.has(ty)
        && !main::TILE_SOLID_TOP.has(ty)
        && !t.half_brick()
        && t.slope() == 0
        && !t.in_active()
}

/// `WorldGen.InAPlaceWithWind(x, y, width, height)` with `DoesWindBlowAtThisHeight`.
pub(super) fn in_a_place_with_wind(world: &World, anim: &DrawAnim, x: i32, y: i32, width: i32, height: i32) -> bool {
    let mut blows = (y as f64) < world.world_surface;
    if anim.remix_world {
        blows = !blows;
    }
    if !blows {
        return false;
    }
    for i in 0..width {
        for j in 0..height {
            if in_world(world, x + i, y + j, 0) {
                let t = world.tile(x + i, y + j);
                if t.liquid > 0 || (t.wall > 0 && !wall_sets::ALLOWS_WIND.has(t.wall as u32)) {
                    return false;
                }
            }
        }
    }
    true
}

/// `TileDrawing.GetTreeBiome`.
pub(crate) fn get_tree_biome(world: &World, tile_x: i32, tile_y: i32, frame_x: i32, frame_y: i32) -> i32 {
    let mut num = tile_x;
    let mut i = tile_y;
    let ty = tile_safe(world, num, i).tile_type;
    if frame_x == 66 && frame_y <= 45 {
        num += 1;
    }
    if frame_x == 88 && (66..=110).contains(&frame_y) {
        num -= 1;
    }
    if frame_y >= 198 {
        match frame_x {
            66 => num -= 1,
            44 => num += 1,
            _ => {}
        }
    } else if frame_y >= 132 {
        match frame_x {
            22 => num -= 1,
            44 => num += 1,
            _ => {}
        }
    }
    loop {
        let t = tile_safe(world, num, i);
        if !(t.active() && t.tile_type == ty) {
            break;
        }
        i += 1;
    }
    get_tree_variant(world, num, i)
}

/// `TileDrawing.GetTreeVariant`.
fn get_tree_variant(world: &World, x: i32, y: i32) -> i32 {
    let t = tile_safe(world, x, y);
    if !t.active() {
        return -1;
    }
    match t.tile_type {
        23 | 661 => 0,
        60 => {
            if !(y as f64 > world.world_surface) {
                1
            } else {
                5
            }
        }
        70 => 6,
        109 | 492 => 2,
        147 => 3,
        199 | 662 => 4,
        _ => -1,
    }
}

/// `TileDrawing.GetPalmTreeBiome`.
pub(crate) fn get_palm_tree_biome(world: &World, tile_x: i32, tile_y: i32) -> i32 {
    let mut i = tile_y;
    loop {
        let t = tile_safe(world, tile_x, i);
        if !(t.active() && t.tile_type == 323) {
            break;
        }
        i += 1;
    }
    get_palm_tree_variant(world, tile_x, i)
}

/// `TileDrawing.GetPalmTreeVariant`.
fn get_palm_tree_variant(world: &World, x: i32, y: i32) -> i32 {
    let t = tile_safe(world, x, y);
    let mut num = -1;
    if t.active() && t.tile_type == 53 {
        num = 0;
    }
    if t.active() && t.tile_type == 234 {
        num = 1;
    }
    if t.active() && t.tile_type == 116 {
        num = 2;
    }
    if t.active() && t.tile_type == 112 {
        num = 3;
    }
    // `WorldGen.IsPalmOasisTree`.
    if x >= BEACH_DISTANCE && x <= world.width as i32 - BEACH_DISTANCE {
        num += 4;
    }
    num
}

/// `WorldGen.GetCactusType`: (evil, good, crimson).
fn get_cactus_type(world: &World, tile_x: i32, tile_y: i32, frame_x: i32, frame_y: i32) -> (bool, bool, bool) {
    let (mut evil, mut good, mut crimson) = (false, false, false);
    let mut num = tile_x;
    if frame_x == 36 {
        num -= 1;
    }
    if frame_x == 54 {
        num += 1;
    }
    if frame_x == 108 {
        num = if frame_y != 18 { num + 1 } else { num - 1 };
    }
    let mut num2 = tile_y;
    let mut flag = false;
    if !in_world(world, num, num2, 2) {
        return (evil, good, crimson);
    }
    let mut tile = *world.tile(num, num2);
    if tile.tile_type == 80 && tile.active() {
        flag = true;
    }
    while !tile.active() || !main::TILE_SOLID.has(tile.tile_type as u32) || !flag {
        if tile.tile_type == 80 && tile.active() {
            flag = true;
        }
        num2 += 1;
        if num2 > tile_y + 20 || !in_world(world, num, num2, 2) {
            break;
        }
        tile = *world.tile(num, num2);
    }
    if tile.active() {
        if tile.tile_type == 112 {
            evil = true;
        }
        if tile.tile_type == 116 {
            good = true;
        }
        if tile.tile_type == 234 {
            crimson = true;
        }
    }
    (evil, good, crimson)
}

/// `WorldGen.GetBiomeInfluence`: (corrupt, crimson, hallowed) counts over the inclusive rectangle.
fn get_biome_influence(world: &World, start_x: i32, end_x: i32, start_y: i32, end_y: i32) -> (i32, i32, i32) {
    let (mut corrupt, mut crimson, mut hallowed) = (0, 0, 0);
    for i in start_x..=end_x {
        for j in start_y..=end_y {
            let ty = tile_safe(world, i, j).tile_type as u32;
            if tile_sets::CORRUPT.has(ty) {
                corrupt += 1;
            }
            if tile_sets::CRIMSON.has(ty) {
                crimson += 1;
            }
            if tile_sets::HALLOW.has(ty) {
                hallowed += 1;
            }
        }
    }
    (corrupt, crimson, hallowed)
}

/// `TileDrawing.GetWaterAnimalCageFrame`.
pub(super) fn water_animal_cage_frame(x: i32, y: i32, frame_x: i32, frame_y: i32) -> i32 {
    let num = x - frame_x / 18;
    let num2 = y - frame_y / 18;
    num / 2 * (num2 / 3) % CAGE_FRAMES
}

/// `TileDrawing.GetSmallAnimalCageFrame`.
fn small_animal_cage_frame(x: i32, y: i32, frame_x: i32, frame_y: i32) -> i32 {
    let num = x - frame_x / 18;
    let num2 = y - frame_y / 18;
    num / 3 * (num2 / 3) % CAGE_FRAMES
}

/// `TileDrawing.GetBigAnimalCageFrame`.
fn big_animal_cage_frame(x: i32, y: i32, frame_x: i32, frame_y: i32) -> i32 {
    let num = x - frame_x / 18;
    let num2 = y - frame_y / 18;
    num / 6 * (num2 / 4) % CAGE_FRAMES
}

/// `GetTileDrawData(x, y, Main.tile[x, y], type, ref frameX, ref frameY, out ...)`, with the animation state
/// [`DrawEnv`] does not have yet at its resting default ([`DrawAnim::default`]).
pub fn tile_draw_data(world: &World, env: &DrawEnv, x: i32, y: i32) -> TileDrawData {
    tile_draw_data_with(world, env, &env.anim, x, y)
}

/// `TileDrawing.GetTileDrawData` (TileDrawing.cs 4567-6632) with the animation state given separately (tests).
pub fn tile_draw_data_with(world: &World, env: &DrawEnv, anim: &DrawAnim, x: i32, y: i32) -> TileDrawData {
    let tile_cache = *world.tile(x, y);
    let type_cache = tile_cache.tile_type;
    let mut fx: i16 = tile_cache.frame_x;
    let mut fy: i16 = tile_cache.frame_y;

    let mut top: i32 = 0;
    let mut width: i32 = 16;
    let mut height: i32 = 16;
    let mut half_brick_height: i32 = 0;
    let mut add_y: i32 = env.tile_frame(type_cache) * 38;
    let mut add_x: i32 = 0;
    let mut flip = false;
    let mut glow: Option<(Tex, [i32; 4], [u8; 4])> = None;
    let mut shine2: Option<bool> = None;
    let mut critter_cage = false;
    let color = env.light(x, y);
    let martian_glow = anim.martian_glow();
    let tile_frame = env.tile_frame(type_cache);
    let tile_frame_counter = env.tile_frame_counter(type_cache);

    match type_cache {
        752 => {
            height = 38;
            width = 36;
            top = 2;
        }
        751 => {
            height = 46;
            width = 56;
            let num3 = (x + y * 2) % 7;
            fy = fy.wrapping_add((num3 * 46) as i16);
        }
        739 | 748 => {
            add_y = tile_frame * 90;
        }
        726 => {
            fx = 0;
            fy = 0;
            width = 20;
            height = 20;
        }
        719 => {
            let num33 = (x + y + (anim.global_time_wrapped_hourly * 15.0) as i32) % 14;
            let num34 = num33 / 4;
            let num35 = num33 % 4;
            add_x += 288 * num34;
            add_y += 270 * num35;
        }
        443 => {
            top = if fx as i32 / 36 >= 2 { -2 } else { 2 };
        }
        571 => {
            if x % 2 == 0 {
                flip = true;
            }
            top = 2;
        }
        698 => {
            width = 36;
            let num61 = fx as i32 / 18;
            fx = (num61 * 38) as i16;
            height = 44;
        }
        136 => {
            if fx == 0 {
                top = 2;
            }
        }
        561 => {
            top -= 2;
            height = 20;
            add_y = fy as i32 / 18 * 4;
        }
        518 => {
            let mut num27 = tile_cache.liquid as i32 / 16;
            num27 -= 3;
            if solid_tile(world, x, y - 1) && num27 > 8 {
                num27 = 8;
            }
            if tile_cache.liquid == 0 {
                let below = tile_safe(world, x, y + 1);
                if below.nactive() {
                    match below.block_type() {
                        1 => num27 = -16 + 8.max(below.liquid as i32 / 16),
                        2 | 3 => num27 -= 4,
                        _ => {}
                    }
                }
            }
            top -= num27;
        }
        330..=333 => {
            top += 2;
        }
        129 => {
            add_y = 0;
            if fx >= 324 {
                let num55 = (fx as i32 - 324) / 18;
                let num56 = (num55 + tile_frame) % 6 - num55;
                add_x = num56 * 18;
            }
        }
        5 => {
            width = 20;
            height = 20;
            let tree_biome = get_tree_biome(world, x, y, fx as i32, fy as i32);
            fx = fx.wrapping_add((176 * (tree_biome + 1)) as i16);
        }
        583 | 584 | 585 | 586 | 587 | 588 | 589 | 596 | 616 | 634 => {
            width = 20;
            height = 20;
        }
        476 => {
            width = 20;
            height = 18;
        }
        323 => {
            width = 20;
            height = 20;
            let palm_tree_biome = get_palm_tree_biome(world, x, y);
            fy = (22 * palm_tree_biome) as i16;
        }
        4 => {
            width = 20;
            height = 20;
            if solid_tile(world, x, y - 1) {
                top = 4;
            }
        }
        78 | 85 | 133 | 134 | 173 | 210 | 233 | 254 | 283 | 378 | 457 | 466 | 520 | 651 | 652 => {
            top = 2;
        }
        100 => {
            top = 2;
            let num57 = fy as i32 / 2016;
            add_y -= 2016 * num57;
            add_x += 72 * num57;
        }
        530 => {
            let num50 = y - fy as i32 % 36 / 18 + 2;
            let num51 = x - fx as i32 % 54 / 18;
            let (corrupt, crimson, hallowed) = get_biome_influence(world, num51, num51 + 3, num50, num50);
            let mut num52 = corrupt;
            if num52 < crimson {
                num52 = crimson;
            }
            if num52 < hallowed {
                num52 = hallowed;
            }
            let num53 = if corrupt != 0 || crimson != 0 || hallowed != 0 {
                if hallowed == num52 {
                    1
                } else if crimson != num52 {
                    3
                } else {
                    2
                }
            } else {
                0
            };
            add_y += 36 * num53;
            top = 2;
        }
        705 => {
            top = 2;
        }
        485 => {
            top = 2;
            let mut num14 = tile_frame_counter;
            num14 /= 5;
            let num15 = y - fy as i32 / 18;
            let num16 = x - fx as i32 / 18;
            num14 += num15 + num16;
            num14 %= 4;
            add_y = num14 * 36;
        }
        489 => {
            top = 2;
            let num46 = y - fy as i32 / 18;
            let num47 = x - fx as i32 / 18;
            if in_a_place_with_wind(world, anim, num47, num46, 2, 3) {
                let mut num48 = tile_frame_counter;
                num48 /= 5;
                num48 += num46 + num47;
                num48 %= 16;
                add_y = num48 * 54;
            }
        }
        490 => {
            top = 2;
            let y2 = y - fy as i32 / 18;
            let x2 = x - fx as i32 / 18;
            let flag = in_a_place_with_wind(world, anim, x2, y2, 2, 2);
            let mut num20 = if flag { tile_frame } else { 0 };
            let mut num21 = 0;
            if flag {
                if env.wind_for_visuals.abs() > 0.5 {
                    num21 = match anim.weather_vane_bobframe {
                        0 => 0,
                        1 => 1,
                        2 => 2,
                        3 => 1,
                        4 => 0,
                        5 => -1,
                        6 => -2,
                        7 => -1,
                        _ => num21,
                    };
                } else {
                    num21 = match anim.weather_vane_bobframe {
                        0 => 0,
                        1 => 1,
                        2 => 0,
                        3 => -1,
                        4 => 0,
                        5 => 1,
                        6 => 0,
                        7 => -1,
                        _ => num21,
                    };
                }
            }
            num20 += num21;
            if num20 < 0 {
                num20 += 12;
            }
            num20 %= 12;
            add_y = num20 * 36;
        }
        33 | 49 | 174 | 372 | 646 => {
            height = 20;
            top = -4;
        }
        529 => {
            let num37 = y + 1;
            let (corrupt, crimson, hallowed) = get_biome_influence(world, x, x, num37, num37);
            let mut num38 = corrupt;
            if num38 < crimson {
                num38 = crimson;
            }
            if num38 < hallowed {
                num38 = hallowed;
            }
            let num39 = if corrupt == 0 && crimson == 0 && hallowed == 0 {
                if x < BEACH_DISTANCE || x > world.width as i32 - BEACH_DISTANCE {
                    1
                } else {
                    0
                }
            } else if hallowed == num38 {
                2
            } else if crimson != num38 {
                4
            } else {
                3
            };
            add_y += 34 * num39 - fy as i32;
            height = 32;
            top = -14;
            if x % 2 == 0 {
                flip = true;
            }
        }
        3 | 24 | 61 | 71 | 110 | 201 | 637 | 703 => {
            height = 20;
            if x % 2 == 0 {
                flip = true;
            }
        }
        20 | 590 | 595 => {
            height = 18;
            if x % 2 == 0 {
                flip = true;
            }
        }
        615 => {
            height = 18;
            if x % 2 == 0 {
                flip = true;
            }
        }
        16 | 17 | 26 | 32 | 69 | 72 | 77 | 124 | 137 | 138 | 352 | 462 | 487 | 488 | 574 | 575 | 576 | 577 | 578
        | 664 | 695 | 704 | 712 | 713 | 714 | 715 | 716 => {
            height = 18;
        }
        79 => {
            height = 18;
            let num32 = fy as i32 / 2016;
            add_y -= 2016 * num32;
            add_x += 144 * num32;
        }
        90 => {
            let num31 = fy as i32 / 2016;
            add_y -= 2016 * num31;
            add_x += 144 * num31;
        }
        18 => {
            let num30 = fx as i32 / 2016;
            add_x -= 2016 * num30;
            add_y += 20 * num30;
        }
        711 => {
            if fx > 0 {
                width = 18;
            }
            height = 20;
            // glowColor stays Color.Transparent.
            glow = Some((
                Tex::Tile(711),
                [fx as i32 + add_x, fy as i32 + add_y, width, height],
                [0, 0, 0, 0],
            ));
        }
        654 => {
            top += 2;
        }
        14 | 21 | 411 | 467 | 469 => {
            if fy == 18 {
                height = 18;
            }
        }
        15 | 497 => {
            if fy % 40 == 18 {
                height = 18;
            }
        }
        172 | 376 => {
            if fy % 38 == 18 {
                height = 18;
            }
        }
        27 => {
            if fy % 74 == 54 {
                height = 18;
            }
        }
        132 | 135 => {
            top = 2;
            height = 18;
        }
        82..=84 => {
            height = 20;
            top = -2;
            if x % 2 == 0 {
                flip = true;
            }
        }
        324 => {
            width = 20;
            height = 20;
            top = -2;
            if x % 2 == 0 {
                flip = true;
            }
        }
        494 => {
            top = 2;
        }
        52 | 62 | 115 | 205 | 382 | 528 | 636 | 638 => {
            top = -2;
            if x % 2 == 0 {
                flip = true;
            }
        }
        80 | 142 | 143 => {
            top = 2;
        }
        139 => {
            top = 2;
            let num5 = fy as i32 / 2016;
            add_y -= 2016 * num5;
            add_x += 72 * num5;
        }
        73 | 74 | 113 => {
            top = -12;
            height = 32;
            if x % 2 == 0 {
                flip = true;
            }
        }
        388 | 389 => {
            let num58 = 94;
            top = -2;
            let fyi = fy as i32;
            if fyi == num58 - 20 || fyi == num58 * 2 - 20 || fyi == 0 || fyi == num58 {
                height = 18;
            }
            if fyi != 0 && fyi != num58 {
                top = 0;
            }
        }
        227 => {
            width = 32;
            height = 38;
            if fx == 238 {
                top -= 6;
            } else {
                top -= 20;
            }
            if fx == 204 {
                let (evil, good, crimson) = get_cactus_type(world, x, y, fx as i32, fy as i32);
                if good {
                    fx = fx.wrapping_add(238);
                }
                if evil {
                    fx = fx.wrapping_add(204);
                }
                if crimson {
                    fx = fx.wrapping_add(272);
                }
            }
            if x % 2 == 0 {
                flip = true;
            }
        }
        624 | 700 => {
            width = 20;
            height = 16;
            top += 2;
            if x % 2 == 0 {
                flip = true;
            }
        }
        656 | 701 => {
            width = 24;
            height = 34;
            top -= 16;
            if x % 2 == 0 {
                flip = true;
            }
        }
        579 => {
            width = 20;
            height = 20;
            top -= 2;
            let flag2 = (x * 16 + 8) as f32 > anim.local_player_center_x;
            if fx > 0 {
                add_y = if flag2 { 22 } else { 0 };
            } else if flag2 {
                add_y = 0;
            } else {
                add_y = 22;
            }
        }
        567 => {
            width = 26;
            height = 18;
            if fy == 0 {
                top = -2;
            }
            if x % 2 == 0 {
                flip = true;
            }
        }
        185..=187 => {
            top = 2;
            match type_cache {
                185 => {
                    shine2 = Some(fy == 18 && fx >= 576 && fx <= 882);
                    if fy == 18 {
                        let num26 = fx as i32 / 1908;
                        add_x -= 1908 * num26;
                        add_y += 18 * num26;
                    }
                }
                186 => {
                    shine2 = Some(fx >= 864 && fx <= 1170);
                }
                187 => {
                    let num25 = fx as i32 / 1890;
                    add_x -= 1890 * num25;
                    add_y += 36 * num25;
                }
                _ => {}
            }
        }
        650 => {
            top = 2;
        }
        649 => {
            top = 2;
            let num24 = fx as i32 / 1908;
            add_x -= 1908 * num24;
            add_y += 18 * num24;
        }
        647 | 706 => {
            top = 2;
        }
        648 => {
            top = 2;
            let num23 = fx as i32 / 1890;
            add_x -= 1890 * num23;
            add_y += 36 * num23;
        }
        178 => {
            if fy <= 36 {
                top = 2;
            }
        }
        184 => {
            width = 20;
            if fy <= 36 {
                top = 2;
            } else if fy <= 108 {
                top = -2;
            }
        }
        519 => {
            top = 2;
            if x % 2 == 0 {
                flip = true;
            }
        }
        493 => {
            if fy == 0 {
                let mut num6 = tile_frame_counter;
                let mut num7 = env.wind_for_visuals.abs();
                let num8 = y - fy as i32 / 18;
                let num9 = x - fx as i32 / 18;
                // Vanilla passes `x`, not `num9`, here.
                if !in_a_place_with_wind(world, anim, x, num8, 1, 1) {
                    num7 = 0.0;
                }
                if !(num7 < 0.1) {
                    if num7 < 0.5 {
                        num6 /= 20;
                        num6 += num8 + num9;
                        num6 %= 6;
                        num6 = if !(env.wind_for_visuals < 0.0) {
                            num6 + 1
                        } else {
                            6 - num6
                        };
                        add_y = num6 * 36;
                    } else {
                        num6 /= 10;
                        num6 += num8 + num9;
                        num6 %= 6;
                        num6 = if !(env.wind_for_visuals < 0.0) {
                            num6 + 7
                        } else {
                            12 - num6
                        };
                        add_y = num6 * 36;
                    }
                }
            }
            top = 2;
        }
        28 | 105 | 470 | 475 | 506 | 547 | 548 | 552 | 560 | 597 | 613 | 621 | 622 | 623 | 653 | 699 => {
            top = 2;
        }
        617 => {
            top = 2;
            fy %= 144;
            fx %= 54;
        }
        614 => {
            add_x = tile_frame * 54;
            add_y = 0;
            top = 2;
        }
        81 => {
            top -= 8;
            height = 26;
            width = 24;
            if x % 2 == 0 {
                flip = true;
            }
        }
        272 => {
            add_y = 0;
        }
        106 => {
            add_y = tile_frame * 54;
        }
        300..=308 | 354 | 355 | 499 => {
            add_y = tile_frame * 54;
            top = 2;
        }
        377 => {
            add_y = tile_frame * 38;
            top = 2;
        }
        463 | 464 => {
            add_y = tile_frame * 72;
            top = 2;
        }
        491 => {
            top = 2;
            add_x = 54;
        }
        379 => {
            add_y = tile_frame * 90;
        }
        349 => {
            top = 2;
            let num62 = fx as i32 % 36;
            let num63 = fy as i32 % 54;
            if let Some(frame) = anim.temporary_frame(x - num62 / 18, y - num63 / 18) {
                fx = (36 * frame + num62) as i16;
            }
        }
        441 | 468 => {
            if fy == 18 {
                height = 18;
            }
            let num59 = fx as i32 % 36;
            let num60 = fy as i32 % 38;
            if let Some(frame) = anim.temporary_frame(x - num59 / 18, y - num60 / 18) {
                fy = (38 * frame + num60) as i16;
            }
        }
        390 => {
            add_y = tile_frame * 36;
        }
        412 => {
            add_y = 0;
            top = 2;
        }
        36 => {
            top = 2;
        }
        406 => {
            height = 16;
            if fy % 54 >= 36 {
                height = 18;
            }
            let mut num54 = tile_frame;
            if fy >= 108 {
                num54 = 6 - fy as i32 / 54;
            } else if fy >= 54 {
                num54 = tile_frame - 1;
            }
            add_y = num54 * 56;
            add_y += fy as i32 / 54 * 2;
        }
        452 => {
            let mut num49 = tile_frame;
            if fx >= 54 {
                num49 = 0;
            }
            add_y = num49 * 54;
        }
        455 => {
            // Vanilla sets `addFrY = 0` first; it is overwritten below.
            top = 2;
            let mut num45 = 1 + tile_frame;
            if !anim.party_is_up {
                num45 = 0;
            }
            add_y = num45 * 54;
        }
        454 => {
            add_y = tile_frame * 54;
        }
        453 => {
            let mut num43 = tile_frame_counter;
            num43 /= 20;
            let num44 = y - fy as i32 / 18;
            num43 += num44 + x;
            num43 %= 3;
            add_y = num43 * 54;
        }
        456 => {
            let mut num40 = tile_frame_counter;
            num40 /= 20;
            let num41 = y - fy as i32 / 18;
            let num42 = x - fx as i32 / 18;
            num40 += num41 + num42;
            num40 %= 4;
            add_y = num40 * 54;
        }
        405 => {
            height = 16;
            if fy > 0 {
                height = 18;
            }
            let mut num36 = tile_frame;
            if fx >= 54 {
                num36 = 0;
            }
            add_y = num36 * 38;
        }
        12 | 31 | 96 | 639 | 665 | 696 => {
            add_y = tile_frame * 36;
        }
        238 => {
            top = 2;
            add_y = tile_frame * 36;
        }
        593 => {
            if fx >= 18 {
                add_x = -18;
            }
            top = 2;
            if let Some(frame) = anim.temporary_frame(x, y) {
                add_y = (18 * frame) as i16 as i32;
            } else if fx < 18 {
                add_y = tile_frame * 18;
            } else {
                add_y = 0;
            }
        }
        594 => {
            if fx >= 36 {
                add_x = -36;
            }
            top = 2;
            let num28 = fx as i32 % 36;
            let num29 = fy as i32 % 36;
            if let Some(frame) = anim.temporary_frame(x - num28 / 18, y - num29 / 18) {
                add_y = (36 * frame) as i16 as i32;
            } else if fx < 36 {
                add_y = tile_frame * 36;
            } else {
                add_y = 0;
            }
        }
        592 => {
            add_y = tile_frame * 54;
        }
        228 | 231 | 243 | 247 => {
            top = 2;
            add_y = tile_frame * 54;
        }
        244 => {
            top = 2;
            add_y = if fx < 54 { tile_frame * 36 } else { 0 };
        }
        565 => {
            top = 2;
            add_y = if fx < 36 { tile_frame * 36 } else { 0 };
        }
        235 => {
            add_y = tile_frame * 18;
        }
        217 | 218 | 564 => {
            add_y = tile_frame * 36;
            top = 2;
        }
        219 | 220 | 642 => {
            add_y = tile_frame * 54;
            top = 2;
        }
        270 | 271 | 581 => {
            let mut num22 = tile_frame + x % 6;
            if x % 2 == 0 {
                num22 += 3;
            }
            if x % 3 == 0 {
                num22 += 3;
            }
            if x % 4 == 0 {
                num22 += 3;
            }
            while num22 > 5 {
                num22 -= 6;
            }
            add_x = num22 * 18;
            add_y = 0;
            if x % 2 == 0 {
                flip = true;
            }
        }
        660 => {
            let mut num18 = tile_frame + x % 5;
            if x % 2 == 0 {
                num18 += 3;
            }
            if x % 3 == 0 {
                num18 += 3;
            }
            if x % 4 == 0 {
                num18 += 3;
            }
            while num18 > 4 {
                num18 -= 5;
            }
            add_x = num18 * 18;
            add_y = 0;
            if x % 2 == 0 {
                flip = true;
            }
        }
        572 => {
            let mut num17 = tile_frame + x % 4;
            while num17 > 3 {
                num17 -= 4;
            }
            add_x = num17 * 18;
            add_y = 0;
            if x % 2 == 0 {
                flip = true;
            }
        }
        428 => {
            top += 4;
            if anim.pressure_plates_pressed.contains(&(x, y)) {
                add_x += 18;
            }
        }
        442 => {
            width = 20;
            height = 20;
            match fx as i32 / 22 {
                1 => top = -4,
                2 => {
                    top = -2;
                    width = 24;
                }
                3 => top = -2,
                _ => {}
            }
        }
        275..=281
        | 296
        | 297
        | 309
        | 358
        | 359
        | 413
        | 414
        | 542
        | 550
        | 551
        | 553
        | 554
        | 558
        | 559
        | 599..=612
        | 632
        | 640
        | 643
        | 644
        | 645
        | 710 => {
            top = 2;
            critter_cage = true;
            let f = big_animal_cage_frame(x, y, fx as i32, fy as i32);
            let cage = |c: Cage| anim.cage_frame(c, 0, f);
            match type_cache {
                275 | 359 | 599..=605 => add_y = cage(Cage::Bunny) * 54,
                550 | 551 => add_y = cage(Cage::Turtle) * 54,
                542 => add_y = cage(Cage::Owl) * 54,
                276 | 413 | 414 | 606..=612 => add_y = cage(Cage::Squirrel) * 54,
                277 => add_y = cage(Cage::Mallard) * 54,
                278 => add_y = cage(Cage::Duck) * 54,
                553 => add_y = cage(Cage::Grebe) * 54,
                554 => add_y = cage(Cage::Seagull) * 54,
                279 | 358 => add_y = cage(Cage::Bird) * 54,
                280 => add_y = cage(Cage::BlueBird) * 54,
                281 => add_y = cage(Cage::RedBird) * 54,
                632 | 640 | 643 | 644 | 645 => add_y = cage(Cage::Macaw) * 54,
                // `Main.scorpionCageFrame[0, frame]`.
                296 | 297 => add_y = cage(Cage::Scorpion) * 54,
                309 => add_y = cage(Cage::Penguin) * 54,
                558 | 559 => add_y = cage(Cage::Seahorse) * 54,
                710 => {
                    let p = cage(Cage::Pufferfish);
                    let num13 = p / 33;
                    add_x = 108 * num13;
                    add_y = (p - num13 * 33) * 54;
                }
                _ => {}
            }
        }
        285
        | 286
        | 298
        | 299
        | 310
        | 339
        | 361..=364
        | 391..=394
        | 532
        | 533
        | 538
        | 544
        | 555
        | 556
        | 582
        | 619
        | 629 => {
            top = 2;
            critter_cage = true;
            let f = small_animal_cage_frame(x, y, fx as i32, fy as i32);
            let cage = |c: Cage| anim.cage_frame(c, 0, f);
            match type_cache {
                285 => add_y = cage(Cage::Snail) * 36,
                286 | 582 => add_y = cage(Cage::Snail2) * 36,
                298 | 361 => add_y = cage(Cage::Frog) * 36,
                339 | 362 => add_y = cage(Cage::Grasshopper) * 36,
                299 | 363 => add_y = cage(Cage::Mouse) * 36,
                310 | 364 | 391 | 619 => add_y = cage(Cage::Worm) * 36,
                392..=394 => add_y = anim.cage_frame(Cage::Slug, type_cache as i32 - 392, f) * 36,
                532 => add_y = cage(Cage::Maggot) * 36,
                533 => add_y = cage(Cage::Rat) * 36,
                538 | 544 | 629 => add_y = cage(Cage::Ladybug) * 36,
                555 | 556 => add_y = cage(Cage::WaterStrider) * 36,
                _ => {}
            }
        }
        282 | 505 | 543 => {
            top = 2;
            critter_cage = true;
            let f = water_animal_cage_frame(x, y, fx as i32, fy as i32);
            add_y = anim.cage_frame(Cage::FishBowl, 0, f) * 36;
        }
        598 => {
            top = 2;
            critter_cage = true;
            let f = water_animal_cage_frame(x, y, fx as i32, fy as i32);
            add_y = anim.cage_frame(Cage::LavaFishBowl, 0, f) * 36;
        }
        568..=570 => {
            top = 2;
            critter_cage = true;
            let f = water_animal_cage_frame(x, y, fx as i32, fy as i32);
            add_y = anim.cage_frame(Cage::FairyJar, 0, f) * 36;
        }
        288..=295 | 360 | 580 | 620 => {
            top = 2;
            critter_cage = true;
            let f = water_animal_cage_frame(x, y, fx as i32, fy as i32);
            let mut num12 = type_cache as i32 - 288;
            if type_cache == 360 || type_cache == 580 || type_cache == 620 {
                num12 = 8;
            }
            add_y = anim.cage_frame(Cage::Butterfly, num12, f) * 36;
        }
        521..=527 => {
            top = 2;
            critter_cage = true;
            let f = water_animal_cage_frame(x, y, fx as i32, fy as i32);
            let num11 = type_cache as i32 - 521;
            add_y = anim.cage_frame(Cage::DragonflyJar, num11, f) * 36;
        }
        316..=318 => {
            top = 2;
            critter_cage = true;
            let f = small_animal_cage_frame(x, y, fx as i32, fy as i32);
            let num10 = type_cache as i32 - 316;
            add_y = anim.cage_frame(Cage::Jellyfish, num10, f) * 36;
        }
        207 => {
            top = 2;
            if fy >= 72 {
                add_y = tile_frame;
                let mut num4 = x;
                if fx % 36 != 0 {
                    num4 -= 1;
                }
                add_y += num4 % 6;
                if add_y >= 6 {
                    add_y -= 6;
                }
                add_y *= 72;
            } else {
                add_y = 0;
            }
        }
        410 => {
            if fy == 36 {
                height = 18;
            }
            if fy >= 56 {
                add_y = tile_frame;
                add_y *= 56;
            } else {
                add_y = 0;
            }
        }
        480 | 509 | 657 | 720 | 721 | 725 => {
            top = 2;
            if fy >= 54 {
                add_y = tile_frame;
                add_y *= 54;
            } else {
                add_y = 0;
            }
        }
        658 => {
            top = 2;
            match fy as i32 / 54 {
                1 => {
                    add_y = tile_frame;
                    add_y *= 54;
                    add_y += 486;
                }
                2 => {
                    add_y = tile_frame;
                    add_y *= 54;
                    add_y += 972;
                }
                _ => {
                    add_y = tile_frame;
                    add_y *= 54;
                }
            }
        }
        733 => {
            top = 2;
            if fy < 54 {
                add_x += 54;
            }
            fx %= 54;
            fy %= 54;
        }
        326..=329 | 345 | 351 | 421 | 422 | 458 | 459 | 708 => {
            add_y = tile_frame * 90;
        }
        541 => {
            add_y = if !env.show_invisible { 90 } else { 0 };
        }
        507 | 508 => {
            let num = 20;
            let num2 = (tile_frame_counter + x * 11 + y * 27) % (num * 8);
            add_y = 90 * (num2 / num);
        }
        336 | 340..=344 => {
            add_y = tile_frame * 90;
            top = 2;
        }
        89 => {
            top = 2;
        }
        102 => {
            top = 2;
        }
        753 => {
            top = 2;
        }
        _ => {}
    }

    if tile_sets::CAMPFIRES.has(tile_cache.tile_type as u32) {
        if fy < 36 {
            add_y = tile_frame * 36;
        } else {
            add_y = 252;
        }
        top = 2;
    }
    if tile_cache.half_brick() {
        half_brick_height = 8;
    }

    let (fxi, fyi) = (fx as i32, fy as i32);
    match type_cache {
        412 => {
            glow = Some((Tex::Glow(202), [fxi, fyi + add_y, width, height], [255, 255, 255, 255]));
        }
        657 => {
            if fy >= 54 {
                glow = Some((Tex::Glow(330), [fxi, fyi + add_y, width, height], WHITE));
            }
        }
        656 | 701 => {
            let c = color_mul([255, 255, 255, 0], anim.mouse_text_color as i32 as f32 / 255.0);
            glow = Some((Tex::Glow(329), [fxi, fyi + add_y, width, height], c));
        }
        634 => {
            glow = Some((Tex::Glow(315), [fxi, fyi + add_y, width, height], WHITE));
        }
        637 => {
            // `GetTileDrawTexture(tileCache, x, y)`: the tile's own (paint-variant) texture; paint is not ported yet.
            glow = Some((
                Tex::Tile(637),
                [fxi + add_x, fyi + add_y, width, height],
                color_lerp(WHITE, color, 0.75),
            ));
        }
        638 => {
            let rect = [fxi + add_x, fyi + add_y, width, height - half_brick_height];
            glow = Some((Tex::Glow(327), rect, color_lerp(WHITE, color, 0.75)));
        }
        568 => {
            glow = Some((Tex::Glow(268), [fxi, fyi + add_y, width, height], WHITE));
        }
        569 => {
            glow = Some((Tex::Glow(269), [fxi, fyi + add_y, width, height], WHITE));
        }
        570 => {
            glow = Some((Tex::Glow(270), [fxi, fyi + add_y, width, height], WHITE));
        }
        580 => {
            glow = Some((Tex::Glow(289), [fxi, fyi + add_y, width, height], [225, 110, 110, 0]));
        }
        564 => {
            if tile_cache.frame_x < 36 {
                let c = color_mul([200, 200, 200, 0], anim.mouse_text_color as i32 as f32 / 255.0);
                glow = Some((Tex::Glow(267), [fxi, fyi + add_y, width, height], c));
            }
            add_y = 0;
        }
        184 => {
            let rect = [fxi, fyi, width, height];
            let moss = match tile_cache.frame_x {
                110 => Some(LAVA_MOSS_GLOW),
                132 => Some(KRYPTON_MOSS_GLOW),
                154 => Some(XENON_MOSS_GLOW),
                176 => Some(ARGON_MOSS_GLOW),
                198 => Some(VIOLET_MOSS_GLOW),
                220 => {
                    let [r, g, b] = anim.disco;
                    Some([r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, 255])
                }
                _ => None,
            };
            if let Some(c) = moss {
                glow = Some((Tex::Glow(127), rect, c));
            }
        }
        463 => {
            glow = Some((Tex::Glow(243), [fxi, fyi + add_y, width, height], [127, 127, 127, 0]));
        }
        19 => {
            let num64 = fyi / 18;
            if num64 == 26 {
                glow = Some((Tex::Glow(65), [fxi, fyi % 18, width, height], martian_glow));
            }
            if num64 == 27 {
                glow = Some((Tex::Glow(112), [fxi, fyi % 18, width, height], METEOR_GLOW));
            }
        }
        90 => {
            let num64 = fyi / 36;
            if num64 == 27 {
                glow = Some((Tex::Glow(52), [fxi, fyi % 36, width, height], martian_glow));
            }
            if num64 == 28 {
                glow = Some((Tex::Glow(113), [fxi, fyi % 36, width, height], METEOR_GLOW));
            }
        }
        79 => {
            let num64 = fyi / 36;
            if num64 == 27 {
                glow = Some((Tex::Glow(53), [fxi, fyi % 36, width, height], martian_glow));
            }
            if num64 == 28 {
                glow = Some((Tex::Glow(114), [fxi, fyi % 36, width, height], METEOR_GLOW));
            }
        }
        89 => {
            let num64 = fxi / 54;
            let num67 = fxi / 1998;
            add_x -= 1998 * num67;
            add_y += 36 * num67;
            if num64 == 29 {
                glow = Some((Tex::Glow(66), [fxi % 54, fyi, width, height], martian_glow));
            }
            if num64 == 30 {
                glow = Some((Tex::Glow(123), [fxi % 54, fyi, width, height], METEOR_GLOW));
            }
        }
        100 => {
            if fxi / 36 == 0 {
                let num64 = fyi / 36;
                if num64 == 27 {
                    glow = Some((Tex::Glow(68), [fxi, fyi % 36, width, height], martian_glow));
                }
            }
        }
        33 => {
            if fxi / 18 == 0 {
                let num64 = fyi / 22;
                if num64 == 26 {
                    glow = Some((Tex::Glow(61), [fxi, fyi % 22, width, height], martian_glow));
                }
            }
        }
        15 | 497 => {
            let num64 = fyi / 40;
            let num71 = num64 / 51;
            add_y -= 2040 * num71;
            add_x += 36 * num71;
            if type_cache == 15 {
                if num64 == 32 {
                    glow = Some((Tex::Glow(54), [fxi, fyi % 40, width, height], martian_glow));
                }
                if num64 == 33 {
                    glow = Some((Tex::Glow(116), [fxi, fyi % 40, width, height], METEOR_GLOW));
                }
            }
        }
        34 => {
            if fxi / 54 == 0 {
                let num64 = fyi / 54;
                if num64 == 33 {
                    glow = Some((Tex::Glow(55), [fxi, fyi % 54, width, height], martian_glow));
                }
            }
        }
        21 | 467 => {
            let num64 = fxi / 36;
            // The lid (`CacheSpecialDraws_Part2`).
            let lid = (x - i32::from(fxi % 36 != 0), y - i32::from(fyi % 36 != 0));
            add_y += 38 * anim.chest_lids.get(&lid).copied().unwrap_or(0);
            let fyi = fyi + add_y;
            if num64 == 48 {
                glow = Some((Tex::Glow(56), [fxi % 36, fyi, width, height], martian_glow));
            }
            if num64 == 49 {
                glow = Some((Tex::Glow(117), [fxi % 36, fyi, width, height], METEOR_GLOW));
            }
        }
        441 | 468 => {
            let num64 = fxi / 36;
            if num64 == 48 {
                glow = Some((Tex::Glow(56), [fxi % 36, fyi, width, height], martian_glow));
            }
            if num64 == 49 {
                glow = Some((Tex::Glow(117), [fxi % 36, fyi, width, height], METEOR_GLOW));
            }
        }
        10 => {
            let num64 = fyi / 54;
            if fxi < 54 && num64 == 32 {
                glow = Some((Tex::Glow(57), [fxi, fyi % 54, width, height], martian_glow));
            }
        }
        11 => {
            let num64 = fyi / 54;
            if fxi < 54 {
                if num64 == 32 {
                    glow = Some((Tex::Glow(58), [fxi, fyi % 54, width, height], martian_glow));
                }
                if num64 == 33 {
                    glow = Some((Tex::Glow(119), [fxi, fyi % 54, width, height], METEOR_GLOW));
                }
            }
        }
        88 => {
            let num64 = fxi / 54;
            let num73 = fxi / 1998;
            add_x -= 1998 * num73;
            add_y += 36 * num73;
            if num64 == 24 {
                glow = Some((Tex::Glow(59), [fxi % 54, fyi, width, height], martian_glow));
            }
            if num64 == 25 {
                glow = Some((Tex::Glow(120), [fxi % 54, fyi, width, height], METEOR_GLOW));
            }
        }
        42 => {
            let num64 = fyi / 36;
            let num72 = fyi / 2016;
            add_y -= 2016 * num72;
            add_x += 36 * num72;
            if num64 == 33 {
                glow = Some((Tex::Glow(63), [fxi, fyi % 36, width, height], martian_glow));
            }
        }
        87 => {
            let num64 = fxi / 54;
            let num70 = fxi / 1998;
            add_x -= 1998 * num70;
            add_y += 36 * num70;
            if num64 == 26 {
                glow = Some((Tex::Glow(64), [fxi % 54, fyi, width, height], martian_glow));
            }
            if num64 == 27 {
                glow = Some((Tex::Glow(121), [fxi % 54, fyi, width, height], METEOR_GLOW));
            }
        }
        14 => {
            let num64 = fxi / 54;
            if num64 == 31 {
                glow = Some((Tex::Glow(67), [fxi % 54, fyi, width, height], martian_glow));
            }
            if num64 == 32 {
                glow = Some((Tex::Glow(124), [fxi % 54, fyi, width, height], METEOR_GLOW));
            }
        }
        93 => {
            let num64 = fyi / 54;
            let num69 = fyi / 1998;
            add_y -= 1998 * num69;
            add_x += 36 * num69;
            top += 2;
            if num64 == 27 {
                glow = Some((Tex::Glow(62), [fxi, fyi % 54, width, height], martian_glow));
            }
        }
        18 => {
            let num64 = fxi / 36;
            if num64 == 27 {
                glow = Some((Tex::Glow(69), [fxi % 36, fyi, width, height], martian_glow));
            }
            if num64 == 28 {
                glow = Some((Tex::Glow(125), [fxi % 36, fyi, width, height], METEOR_GLOW));
            }
        }
        101 => {
            let num64 = fxi / 54;
            let num68 = fxi / 1998;
            add_x -= 1998 * num68;
            add_y += 72 * num68;
            if num64 == 28 {
                glow = Some((Tex::Glow(60), [fxi % 54, fyi, width, height], martian_glow));
            }
            if num64 == 29 {
                glow = Some((Tex::Glow(115), [fxi % 54, fyi, width, height], METEOR_GLOW));
            }
        }
        104 => {
            let num64 = fxi / 36;
            let num66 = fxi / 2016;
            add_x -= 2016 * num66;
            add_y += 90 * num66;
            top = 2;
            if num64 == 24 {
                glow = Some((Tex::Glow(51), [fxi % 36, fyi, width, height], martian_glow));
            }
            if num64 == 25 {
                glow = Some((Tex::Glow(118), [fxi % 36, fyi, width, height], METEOR_GLOW));
            }
        }
        172 => {
            let num64 = fyi / 38;
            let num65 = fyi / 2014;
            add_y -= 2014 * num65;
            add_x += 36 * num65;
            if num64 == 28 {
                glow = Some((Tex::Glow(88), [fxi, fyi % 38, width, height], martian_glow));
            }
            if num64 == 29 {
                glow = Some((Tex::Glow(122), [fxi, fyi % 38, width, height], METEOR_GLOW));
            }
        }
        _ => {}
    }

    TileDrawData {
        frame_x: fx,
        frame_y: fy,
        width,
        height,
        top,
        half_brick_height,
        add_fr_x: add_x,
        add_fr_y: add_y,
        flip_x: flip,
        glow,
        shine2,
        critter_cage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with(ty: u16, x: i32, y: i32, frame_x: i16, frame_y: i16) -> World {
        let mut w = World::new(64, 64);
        let t = w.tile_mut(x, y);
        t.tile_type = ty;
        t.set_active(true);
        t.frame_x = frame_x;
        t.frame_y = frame_y;
        w
    }

    #[test]
    fn plain_block_is_16_with_tile_frame_times_38() {
        let w = world_with(1, 10, 10, 18, 36);
        let mut env = DrawEnv::default();
        env.tile_frame.insert(1, 2);
        let d = tile_draw_data(&w, &env, 10, 10);
        assert_eq!((d.width, d.height, d.top, d.add_fr_x, d.add_fr_y), (16, 16, 0, 0, 76));
        assert_eq!((d.frame_x, d.frame_y, d.flip_x, d.glow), (18, 36, false, None));
    }

    #[test]
    fn anvil_is_18_tall_and_half_brick_is_8() {
        let mut w = world_with(16, 10, 10, 0, 0);
        w.tile_mut(10, 10).set_half_brick(true);
        let d = tile_draw_data(&w, &DrawEnv::default(), 10, 10);
        assert_eq!((d.height, d.half_brick_height), (18, 8));
    }

    #[test]
    fn grass_plants_flip_on_even_columns() {
        let w = world_with(3, 10, 10, 0, 0);
        let d = tile_draw_data(&w, &DrawEnv::default(), 10, 10);
        assert!(d.flip_x);
        assert_eq!(d.height, 20);
        let w = world_with(3, 11, 10, 0, 0);
        assert!(!tile_draw_data(&w, &DrawEnv::default(), 11, 10).flip_x);
    }

    #[test]
    fn vines_sit_2_up() {
        let w = world_with(52, 11, 10, 0, 0);
        let d = tile_draw_data(&w, &DrawEnv::default(), 11, 10);
        assert_eq!((d.top, d.flip_x), (-2, false));
    }

    #[test]
    fn torch_under_a_solid_block_drops_4_and_is_safe_at_the_edge() {
        let mut w = world_with(4, 10, 10, 0, 0);
        w.tile_mut(10, 9).tile_type = 1;
        w.tile_mut(10, 9).set_active(true);
        assert_eq!(tile_draw_data(&w, &DrawEnv::default(), 10, 10).top, 4);
        let w = world_with(4, 10, 0, 0, 0);
        assert_eq!(tile_draw_data(&w, &DrawEnv::default(), 10, 0).top, 0);
    }

    #[test]
    fn tree_on_corrupt_grass_uses_biome_column_0() {
        let mut w = world_with(5, 10, 10, 0, 0);
        w.tile_mut(10, 11).tile_type = 23;
        w.tile_mut(10, 11).set_active(true);
        let d = tile_draw_data(&w, &DrawEnv::default(), 10, 10);
        assert_eq!((d.width, d.height, d.frame_x), (20, 20, 176));
    }

    #[test]
    fn glows() {
        let w = world_with(412, 10, 10, 18, 0);
        let d = tile_draw_data(&w, &DrawEnv::default(), 10, 10);
        assert_eq!(d.glow, Some((Tex::Glow(202), [18, 0, 16, 16], WHITE)));
        assert_eq!(d.add_fr_y, 0);

        // A martian door (type 10, style 32): `_martianGlow` with `martianLight = 1` is 250.
        let w = world_with(10, 10, 10, 0, 32 * 54 + 18);
        let d = tile_draw_data(&w, &DrawEnv::default(), 10, 10);
        assert_eq!(d.glow, Some((Tex::Glow(57), [0, 18, 16, 16], [250, 250, 250, 0])));
    }

    #[test]
    fn fna_color_math() {
        assert_eq!(color_mul([255, 255, 255, 0], 190.0 / 255.0), [190, 190, 190, 0]);
        assert_eq!(color_mul([200, 200, 200, 0], 0.5), [100, 100, 100, 0]);
        assert_eq!(color_lerp(WHITE, [0, 0, 0, 255], 0.75), [63, 63, 63, 255]);
    }

    #[test]
    fn cages_flag_critter_cage_and_shine2_follows_frames() {
        let w = world_with(285, 10, 10, 0, 0);
        let d = tile_draw_data(&w, &DrawEnv::default(), 10, 10);
        assert!(d.critter_cage);
        assert_eq!((d.top, d.add_fr_y), (2, 0));

        let w = world_with(186, 10, 10, 900, 0);
        assert_eq!(tile_draw_data(&w, &DrawEnv::default(), 10, 10).shine2, Some(true));
        let w = world_with(1, 10, 10, 900, 0);
        assert_eq!(tile_draw_data(&w, &DrawEnv::default(), 10, 10).shine2, None);
    }
}
