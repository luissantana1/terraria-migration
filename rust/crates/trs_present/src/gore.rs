//! Gore (`plans/69-entities-dust-backgrounds-shaders.md`, step 7b): the record, the pool, `NewGore`, `NewGorePerfect`,
//! `NewGoreDirect` and `GetAlpha`, as ported from vanilla `Terraria/Gore.cs` (pristine, read only). The per-type update
//! (`Gore.Update`, Gore.cs 313-1156) and its helpers are ported in later blocks; see plan 69 "7b gore".
//!
//! Inputs that vanilla reads from globals come in as values: the tile grid and the light map through [`GoreWorld`], the
//! scalar frame state through [`GoreEnv`], the gore textures' sizes through [`GoreWorld::gore_texture_size`] (vanilla's
//! `TextureAssets.Gore[type].IsLoaded` and `Width()`/`Height()`), and the random draws from an injected
//! [`UnifiedRandom`] (the presentation stream in production, VALIDATION_RULES.md). The pool capacity comes from the
//! content registry (rule 1): vanilla's 600 usable slots plus the dummy at index 600 that `NewGore` returns when it
//! spawns nothing. The extension slot ([`GoreExt`], rule 5) is zero by default and vanilla never reads it.
//!
//! The per-type tables of `GoreID.Sets` that the spawn and update read (`SpecialAI`, `DisappearSpeed`, `IsDrip`) are
//! the functions [`special_ai`], [`disappear_speed`] and [`is_drip`], transcribed from `ID/GoreID.cs` 5-15.

use crate::dust::{new_dust, solid_collision, Color, DustEnv, DustPool, DustWorld, PlayerView, Rect, Spawn, TileFlags, Vec2};
use trs_world::rng::UnifiedRandom;

/// `Gore.goreTime` (vanilla's static; 600). Kept in [`GoreEnv`] so a run can change it the way vanilla's static can.
pub const GORE_TIME: i32 = 600;

/// `GoreID.Count` (ID/GoreID.cs 1602): the valid range of a gore type.
pub const GORE_ID_COUNT: i32 = 1407;

/// The extension slot (`PLATFORM_ARCHITECTURE.md` §10, rule 5). Vanilla never reads it; zero by default, copied by clone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GoreExt {
    pub slots: [i64; 4],
}

/// `SpriteFrame` (DataStructures/SpriteFrame.cs): the sheet's columns and rows, and the cell in use. The constructor
/// sets the paddings to 2 (vanilla's `PaddingX` and `PaddingY`), and they only apply to sheets with more than one
/// column or row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoreFrame {
    pub columns: u8,
    pub rows: u8,
    pub current_column: u8,
    pub current_row: u8,
    pub padding_x: i32,
    pub padding_y: i32,
}

impl GoreFrame {
    /// `new SpriteFrame(columns, rows)`.
    pub const fn new(columns: u8, rows: u8) -> Self {
        Self { columns, rows, current_column: 0, current_row: 0, padding_x: 2, padding_y: 2 }
    }

    /// `GetSourceRectangle(texture)` for a texture of `tex_w` x `tex_h` (`SpriteFrame.cs` 72-77).
    pub fn source_rect(&self, tex_w: i32, tex_h: i32) -> Rect {
        let cols = i32::from(self.columns);
        let rows = i32::from(self.rows);
        let w = tex_w / cols;
        let h = tex_h / rows;
        Rect {
            x: i32::from(self.current_column) * w,
            y: i32::from(self.current_row) * h,
            width: w - if cols != 1 { self.padding_x } else { 0 },
            height: h - if rows != 1 { self.padding_y } else { 0 },
        }
    }
}

/// `Gore`: every field vanilla uses, in vanilla's names. `frame` is `Gore.Frame` (`SpriteFrame`); the old `frame` and
/// `numFrames` properties are the row and the row count of that frame ([`Gore::set_num_frames`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Gore {
    pub gore_index: i32,
    pub position: Vec2,
    pub velocity: Vec2,
    pub rotation: f32,
    pub scale: f32,
    pub alpha: i32,
    /// `Gore.type`.
    pub kind: i32,
    pub light: f32,
    pub active: bool,
    pub sticky: bool,
    pub time_left: i32,
    pub behind_tiles: bool,
    pub frame_counter: u8,
    pub frame: GoreFrame,
    pub ext: GoreExt,
}

impl Default for Gore {
    fn default() -> Self {
        Self {
            gore_index: 0,
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            rotation: 0.0,
            scale: 0.0,
            alpha: 0,
            kind: 0,
            light: 0.0,
            active: false,
            sticky: true,
            time_left: GORE_TIME,
            behind_tiles: false,
            frame_counter: 0,
            frame: GoreFrame::new(1, 1),
            ext: GoreExt::default(),
        }
    }
}

impl Gore {
    /// `numFrames` setter: a new frame with the same columns, the new row count, and the same current cell.
    pub fn set_num_frames(&mut self, rows: u8) {
        let mut f = GoreFrame::new(self.frame.columns, rows);
        f.current_column = self.frame.current_column;
        f.current_row = self.frame.current_row;
        self.frame = f;
    }

    /// `Width` (Gore.cs 44-54): `scale` times the source rectangle's width, or 1 when the texture is not loaded.
    pub fn width(&self, world: &impl GoreWorld) -> f32 {
        match world.gore_texture_size(self.kind) {
            Some((w, h)) => self.scale * self.frame.source_rect(w, h).width as f32,
            None => 1.0,
        }
    }

    /// `Height` (Gore.cs 56-66).
    pub fn height(&self, world: &impl GoreWorld) -> f32 {
        match world.gore_texture_size(self.kind) {
            Some((w, h)) => self.scale * self.frame.source_rect(w, h).height as f32,
            None => 1.0,
        }
    }
}

/// `LiquidRenderer.GetShimmerBaseColor(worldPositionX, worldPositionY)` (LiquidRenderer.cs 803-807) at
/// `Main.timeForVisualEffects` = `time`: the wave of `GetShimmerWave` (LiquidRenderer.cs 761-764, a float sine of the
/// tile's diagonal position over the time), then `Vector4.Lerp` from (165, 130, 14/15, 1) / 255 to (205, 205, 1, 1) / 255
/// with amount `0.1 + wave * 0.4`. Float operations as in vanilla (`Vector4.Lerp` is `a + (b - a) * t`, per component).
pub fn shimmer_base_color(world_x: f32, world_y: f32, time: f64) -> [f32; 4] {
    // GetShimmerWave: (float)Math.Sin(((double)((x + y / 6f) / 10f) - time / 360.0) * 6.2831854820251465).
    let phase = f64::from((world_x + world_y / 6.0) / 10.0) - time / 360.0;
    let wave = (phase * 6.283_185_482_025_146_5).sin() as f32;
    let t = 0.1 + wave * 0.4;
    let a = [165.0f32 / 255.0, 130.0 / 255.0, 14.0 / 15.0, 1.0];
    let b = [205.0f32 / 255.0, 205.0 / 255.0, 1.0, 1.0];
    let mut out = [0.0f32; 4];
    for i in 0..4 {
        out[i] = a[i] + (b[i] - a[i]) * t;
    }
    out
}

/// The world gore reads and writes. It is a [`DustWorld`] too (the same tiles, light map, players and lights): gore that
/// spawns dust (Gore.cs 726-759) calls `NewDust` on the same world object. This trait adds the gore textures' sizes,
/// `Main.WindForVisuals` and the world size. Its implementation is the native world adapter.
pub trait GoreWorld: DustWorld {
    /// `TextureAssets.Gore[kind]`: `Some((width, height))` when loaded, `None` when not.
    fn gore_texture_size(&self, kind: i32) -> Option<(i32, i32)>;
    /// `Main.WindForVisuals`.
    fn wind_for_visuals(&self) -> f32;
    /// `Main.worldSurface` (the ground's tile row; a double in vanilla).
    fn world_surface(&self) -> f64;
    /// `Collision.TileCollision(position, velocity, width, height, fallThrough, fall2, gravDir)` (Collision.cs 2299) with
    /// the defaults of the other optional parameters (`ignoreDoors`, `ignoreAetheriumPlatforms` false, `hoik` true). The
    /// native adapter calls the tile-grid port; gore has no record of its own, so the port takes the box and the
    /// flags directly.
    fn tile_collision(
        &self,
        position: Vec2,
        velocity: Vec2,
        width: i32,
        height: i32,
        fall_through: bool,
        fall2: bool,
        grav_dir: i32,
    ) -> Vec2;
    /// `Collision.SlopeCollision(position, velocity, width, height, gravity, fall)` (Collision.cs 1796). Vanilla's
    /// `Vector4` is `(X, Y, Z, W)`: the position and the velocity, returned here as a pair.
    fn slope_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, gravity: f32, fall: bool) -> (Vec2, Vec2);
    /// `SoundEngine.PlaySound(sound, x, y, style)`. The presentation plays it; the port only records the call.
    fn play_sound(&mut self, sound: i32, x: i32, y: i32, style: i32);
    /// `Filters.Scene["WaterDistortion"].GetShader().QueueRipple(position)`. Presentation-only.
    fn queue_ripple(&mut self, position: Vec2);
    /// `Main.timeForVisualEffects` (a double; vanilla advances it in `Main.Update`).
    fn time_for_visual_effects(&self) -> f64;
    /// `LiquidRenderer.GetShimmerBaseColor(x, y)` (the `Vector4` as `[X, Y, Z, W]`), read by the shimmer drips (716, 1383).
    /// The default is the port, [`shimmer_base_color`], at the world's `timeForVisualEffects`.
    fn shimmer_base_color(&self, x: i32, y: i32) -> [f32; 4] {
        shimmer_base_color(x as f32, y as f32, self.time_for_visual_effects())
    }
}

/// The scalar state vanilla reads from `Main`, `WorldGen` and `ChildSafety` for gore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoreEnv {
    /// `Main.netMode == 2`.
    pub server: bool,
    pub game_paused: bool,
    /// `WorldGen.isGeneratingOrLoadingWorld`.
    pub generating_world: bool,
    /// `Gore.goreTime`.
    pub gore_time: i32,
    /// `!ChildSafety.Disabled`. Vanilla's default is off; the path is not ported (the spawn refuses it).
    pub child_safety_enabled: bool,
}

impl Default for GoreEnv {
    fn default() -> Self {
        Self { server: false, game_paused: false, generating_world: false, gore_time: GORE_TIME, child_safety_enabled: false }
    }
}

/// `Main.gore`: `capacity` usable slots plus the dummy slot at index `capacity` (vanilla: 600 and 601 with the dummy).
#[derive(Clone, Debug)]
pub struct GorePool {
    pub gore: Vec<Gore>,
    capacity: usize,
}

impl GorePool {
    pub fn new(capacity: usize) -> Self {
        let gore = (0..=capacity).map(|i| Gore { gore_index: i as i32, ..Gore::default() }).collect();
        Self { gore, capacity }
    }

    /// The usable slots (vanilla's loop bound, 600).
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// The index `NewGore` returns when it spawns nothing (vanilla's 600).
    pub fn dummy_index(&self) -> usize {
        self.capacity
    }
}

/// `GoreID.Sets.SpecialAI` (ID/GoreID.cs 7): the AI class of a gore type, 0 for none.
pub fn special_ai(kind: i32) -> i32 {
    match kind {
        825..=827 => 2,
        860 | 892 | 893 | 1014..=1016 => 1,
        1007..=1008 | 910..=925 | 1113..=1121 | 1248..=1255 | 1257 | 1278 => 3,
        1087..=1090 => 4,
        1091..=1093 => 5,
        1202..=1204 => 6,
        1225 => 7,
        _ => 0,
    }
}

/// `GoreID.Sets.DisappearSpeed` (ID/GoreID.cs 11): how much `timeLeft` drops per tick in the ambient AIs (default 1).
pub fn disappear_speed(kind: i32) -> i32 {
    match kind {
        1007 => 3,
        1008 => 10,
        1024..=1026 => 7,
        _ => 1,
    }
}

/// `GoreID.Sets.DisappearSpeedAlpha` (ID/GoreID.cs 13): how much `alpha` rises per tick in the fade (default 1).
pub fn disappear_speed_alpha(kind: i32) -> i32 {
    match kind {
        1007 => 3,
        1008 => 10,
        1024..=1026 => 7,
        1218 => 3,
        _ => 1,
    }
}

/// `GoreID.Sets.IsDrip` (ID/GoreID.cs 15): the drip gores (default false).
pub fn is_drip(kind: i32) -> bool {
    matches!(
        kind,
        706 | 714 | 713 | 707 | 715 | 711 | 1147 | 709 | 710 | 708 | 712 | 716 | 717 | 943 | 1160 | 1161 | 1162 | 1383
    )
}

/// `WorldGen.SolidTile(Tile)` (WorldGen.cs 70732): a null tile is solid; otherwise `nactive`, `Main.tileSolid`, not
/// `tileSolidTop`, not a half brick and no slope.
pub fn solid_tile(tile: Option<TileFlags>) -> bool {
    match tile {
        None => true,
        Some(t) => t.active && !t.in_active && t.solid && !t.solid_top && !t.half_brick && t.slope == 0,
    }
}

/// `Vector2.ToTileCoordinates()` (Utils.cs 1899): `(int)x >> 4`, `(int)y >> 4`.
pub fn to_tile_coordinates(v: Vec2) -> (i32, i32) {
    ((v.x as i32) >> 4, (v.y as i32) >> 4)
}

/// `WorldGen.InWorld(x, y)` with no fluff (WorldGen.cs 9653).
pub fn in_world(world: &impl GoreWorld, x: i32, y: i32) -> bool {
    !(x < 0 || x >= world.max_tiles_x() || y < 0 || y >= world.max_tiles_y())
}

/// `NewGorePerfect(Position, Velocity, Type, Scale)` (Gore.cs 1347): spawns with `NewGore`, then puts the exact position
/// and velocity on the gore it returned (the dummy, when nothing spawned: vanilla writes to the dummy too). Returns
/// the index.
#[allow(clippy::too_many_arguments)]
pub fn new_gore_perfect(
    pool: &mut GorePool,
    env: &GoreEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
    position: Vec2,
    velocity: Vec2,
    kind: i32,
    scale: f32,
) -> usize {
    let idx = new_gore(pool, env, world, rng, position, velocity, kind, scale);
    pool.gore[idx].position = position;
    pool.gore[idx].velocity = velocity;
    idx
}

/// `NewGoreDirect(Position, Velocity, Type, Scale)` (Gore.cs 1355): `Main.gore[NewGore(...)]`. Returns the index.
#[allow(clippy::too_many_arguments)]
pub fn new_gore_direct(
    pool: &mut GorePool,
    env: &GoreEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
    position: Vec2,
    velocity: Vec2,
    kind: i32,
    scale: f32,
) -> usize {
    new_gore(pool, env, world, rng, position, velocity, kind, scale)
}

/// `ChildSafety.DangerousGore`: blood and body parts.
fn dangerous(kind: i32) -> bool {
    !matches!(
        kind,
        11..=13 | 16 | 17 | 42 | 44 | 51..=57 | 61..=63 | 67..=69 | 99 | 106 | 120 | 130 | 131 | 147..=150 | 156 | 166..=174 | 197..=204 |
        213 | 217..=222 | 257 | 265..=269 | 276..=282 | 314..=316 | 321 | 322 | 326 | 331 | 360..=370 | 375..=377 | 406..=430 | 435..=437 |
        521..=523 | 525..=527 | 542 | 570..=572 | 580..=582 | 603..=606 | 610..=618 | 639 | 660 | 661 | 695..=721 | 728..=734 | 770 |
        825..=827 | 848..=851 | 853..=862 | 892 | 893 | 898 | 899 | 907..=926 | 939..=943 | 964..=966 | 970..=973 | 992 | 1007 | 1008 |
        1024..=1030 | 1060 | 1066 | 1087..=1093 | 1113..=1147 | 1160..=1162 | 1201..=1213 | 1218 | 1225 | 1226 | 1248..=1255 | 1257 | 1258 |
        1261 | 1269 | 1278 | 1333 | 1334 | 1346 | 1361 | 1372..=1376 | 1383 | 1394..=1402
    )
}

/// `Gore.NewGore(Position, Velocity, Type, Scale)` (Gore.cs 1360-1580): the first free slot below the capacity gets the
/// new gore, with its random offsets and the per-type setup. Returns the index, or the dummy index when none spawned.
/// Draws from `rng` in vanilla's order.
#[allow(clippy::too_many_arguments)]
pub fn new_gore(
    pool: &mut GorePool,
    env: &GoreEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
    position: Vec2,
    velocity: Vec2,
    kind: i32,
    scale: f32,
) -> usize {
    let dummy = pool.dummy_index();
    if env.server || env.game_paused || env.generating_world || kind == -1 {
        return dummy;
    }
    let Some(num) = (0..dummy).find(|&i| !pool.gore[i].active) else {
        return dummy;
    };
    let mut t = kind;
    let goretime = env.gore_time;
    {
        let g = &mut pool.gore[num];
        g.frame = GoreFrame::new(1, 1);
        g.frame_counter = 0;
        g.behind_tiles = false;
        g.light = 0.0;
        g.position = position;
        g.velocity = velocity;
        g.velocity.y -= rng.next_range(10, 31) as f32 * 0.1;
        g.velocity.x += rng.next_range(-20, 21) as f32 * 0.1;
        g.kind = t;
        g.active = true;
        g.alpha = 0;
        g.rotation = 0.0;
        g.scale = scale;
        if env.child_safety_enabled && dangerous(t) {
            t = rng.next_range(11, 14);
            g.kind = t;
            g.scale = rng.next_float() * 0.5 + 0.5;
            g.velocity.x /= 2.0;
            g.velocity.y /= 2.0;
        }
    }

    if goretime == 0
        || matches!(t, 11 | 12 | 13 | 16 | 17 | 61 | 62 | 63 | 99 | 220 | 221 | 222 | 435 | 436 | 437 | 861..=862)
    {
        pool.gore[num].sticky = false;
    } else if (375..=377).contains(&t) {
        pool.gore[num].sticky = false;
        pool.gore[num].alpha = 100;
    } else {
        pool.gore[num].sticky = true;
        pool.gore[num].time_left = goretime;
    }
    if (0..GORE_ID_COUNT).contains(&t) && is_drip(t) {
        pool.gore[num].set_num_frames(15);
        pool.gore[num].behind_tiles = true;
        pool.gore[num].time_left = goretime * 3;
    }
    if t == 16 || t == 17 {
        pool.gore[num].alpha = 100;
        pool.gore[num].scale = 0.7;
        pool.gore[num].light = 1.0;
    }
    if (570..=572).contains(&t) {
        pool.gore[num].velocity = velocity;
    }
    if t == 1201 || t == 1208 {
        pool.gore[num].frame = GoreFrame::new(1, 4);
    }
    if t == 1217 || t == 1218 {
        pool.gore[num].frame = GoreFrame::new(1, 3);
    }
    if t == 1225 {
        pool.gore[num].frame = GoreFrame::new(1, 3);
        pool.gore[num].time_left = 10 + rng.next_range(0, 6);
        pool.gore[num].sticky = false;
        if let Some((w, h)) = world.gore_texture_size(t) {
            pool.gore[num].position.x = position.x - (w / 2) as f32 * scale;
            pool.gore[num].position.y = position.y - h as f32 * scale / 2.0;
        }
    }

    let special = special_ai(t);
    if special == 3 {
        let x = (rng.next_float() - 0.5) * 1.0;
        let y = rng.next_float() * (std::f32::consts::PI * 2.0);
        pool.gore[num].velocity = Vec2::new(x, y);
        let flag = (910..=925).contains(&t)
            || (1113..=1121).contains(&t)
            || (1248..=1255).contains(&t)
            || t == 1257
            || t == 1278;
        let mut frame = GoreFrame::new(if flag { 32 } else { 1 }, 8);
        frame.current_row = rng.next_max(8) as u8;
        pool.gore[num].frame = frame;
        pool.gore[num].frame_counter = rng.next_max(8) as u8;
    }
    if special == 1 {
        let x = (rng.next_float() - 0.5) * 3.0;
        let y = rng.next_float() * (std::f32::consts::PI * 2.0);
        pool.gore[num].velocity = Vec2::new(x, y);
    }
    if (411..=430).contains(&t) {
        if let Some((w, h)) = world.gore_texture_size(t) {
            let g = &mut pool.gore[num];
            g.position.x = position.x - (w / 2) as f32 * scale;
            g.position.y = position.y - h as f32 * scale;
            g.velocity.y *= rng.next_range(90, 150) as f32 * 0.01;
            g.velocity.x *= rng.next_range(40, 90) as f32 * 0.01;
            let num3 = rng.next_max(4) * 5;
            pool.gore[num].kind += num3;
            pool.gore[num].time_left = rng.next_range(goretime / 2, goretime * 2);
            pool.gore[num].sticky = true;
            if goretime == 0 {
                pool.gore[num].time_left = rng.next_range(150, 600);
            }
        }
    }
    if (907..=909).contains(&t) {
        let g = &mut pool.gore[num];
        g.sticky = true;
        g.set_num_frames(3);
        g.frame.current_row = rng.next_max(3) as u8;
        g.frame_counter = rng.next_max(5) as u8;
        g.rotation = 0.0;
    }
    if special == 2 {
        pool.gore[num].sticky = false;
        if let Some((w, h)) = world.gore_texture_size(t) {
            let g = &mut pool.gore[num];
            g.alpha = 150;
            g.velocity = velocity;
            g.position.x = position.x - (w / 2) as f32 * scale;
            g.position.y = position.y - h as f32 * scale / 2.0;
            g.time_left = rng.next_range(goretime / 2, goretime + 1);
        }
    }
    match special {
        4 => {
            pool.gore[num].alpha = 254;
            pool.gore[num].time_left = 300;
        }
        5 => {
            pool.gore[num].alpha = 254;
            pool.gore[num].time_left = 240;
        }
        6 => {
            pool.gore[num].alpha = 254;
            pool.gore[num].time_left = 480;
        }
        _ => {}
    }

    if deactivate_if_outside_of_world(&mut pool.gore[num], world) {
        return dummy;
    }
    num
}

/// `Gore.DeactivateIfOutsideOfWorld()` (Gore.cs 297-311): off when the gore's tile is outside the world or null.
/// Returns true when it deactivated the gore.
pub fn deactivate_if_outside_of_world(g: &mut Gore, world: &impl GoreWorld) -> bool {
    let (x, y) = to_tile_coordinates(g.position);
    if !in_world(world, x, y) || world.tile(x, y).is_none() {
        g.active = false;
        return true;
    }
    false
}

/// `Gore.GetAlpha(newColor)` (Gore.cs 1380-1460): the colour a gore draws with, from the light colour and its alpha.
pub fn get_alpha(g: &Gore, new_color: Color) -> Color {
    let num = (255 - g.alpha) as f32 / 255.0;
    let t = g.kind;
    if t == 16 || t == 17 {
        return Color::new(255, 255, 255, 0);
    }
    if t == 716 || t == 1383 {
        return Color::new(255, 255, 255, 200);
    }
    if (570..=572).contains(&t) {
        let b = (255 - g.alpha) as u8;
        return Color::new(b, b, b, b / 2);
    }
    if t == 331 {
        return Color::new(255, 255, 255, 50);
    }
    if t == 1225 {
        // XNA's Color(float, float, float, float): each channel `(int)(v * 255)`.
        let c = (num * 255.0) as i32 as u8;
        return Color::new(c, c, c, c);
    }
    let r = (f32::from(new_color.r) * num) as i32;
    let gg = (f32::from(new_color.g) * num) as i32;
    let b2 = (f32::from(new_color.b) * num) as i32;
    let mut a = i32::from(new_color.a) - g.alpha;
    a = a.clamp(0, 255);
    if (1202..=1204).contains(&t) {
        return Color::new(r as u8, gg as u8, b2 as u8, if a < 20 { a } else { 20 } as u8);
    }
    Color::new(r as u8, gg as u8, b2 as u8, a as u8)
}

/// `Gore.UpdateAmbientFloorCloud()` (Gore.cs 111-155). Draws nothing.
pub fn update_ambient_floor_cloud(g: &mut Gore, world: &impl GoreWorld) {
    g.time_left -= disappear_speed(g.kind);
    if g.time_left <= 0 {
        g.active = false;
        return;
    }
    let mut flag = false;
    let (x, y) = to_tile_coordinates(g.position + Vec2::new(15.0, 0.0));
    let (t1, t2, t3) = (world.tile(x, y), world.tile(x, y + 1), world.tile(x, y + 2));
    let (Some(_), Some(_), Some(_)) = (t1, t2, t3) else {
        g.active = false;
        return;
    };
    if solid_tile(t1) || (!solid_tile(t2) && !solid_tile(t3)) {
        flag = true;
    }
    if g.time_left <= 30 {
        flag = true;
    }
    g.velocity.x = 0.4 * world.wind_for_visuals();
    if !flag {
        if g.alpha > 220 {
            g.alpha -= 1;
        }
    } else {
        g.alpha += 1;
        if g.alpha >= 255 {
            g.active = false;
            return;
        }
    }
    g.position += g.velocity;
}

/// `Gore.UpdateAmbientAirborneCloud()` (Gore.cs 157-202). Draws from `rng` as vanilla does (`Next(5)` in the
/// alpha steps, only when their condition holds).
pub fn update_ambient_airborne_cloud(g: &mut Gore, world: &impl GoreWorld, rng: &mut UnifiedRandom) {
    g.time_left -= disappear_speed(g.kind);
    if g.time_left <= 0 {
        g.active = false;
        return;
    }
    let mut flag = false;
    let (x, y) = to_tile_coordinates(g.position + Vec2::new(15.0, 0.0));
    g.rotation = (f64::from(g.velocity.y)).atan2(f64::from(g.velocity.x)) as f32;
    let Some(tile) = world.tile(x, y) else {
        g.active = false;
        return;
    };
    if solid_tile(Some(tile)) {
        flag = true;
    }
    if g.time_left <= 60 {
        flag = true;
    }
    if !flag {
        if g.alpha > 240 && rng.next_max(5) == 0 {
            g.alpha -= 1;
        }
    } else {
        if rng.next_max(5) == 0 {
            g.alpha += 1;
        }
        if g.alpha >= 255 {
            g.active = false;
            return;
        }
    }
    g.position += g.velocity;
}

/// `Gore.UpdateFogMachineCloud()` (Gore.cs 204-242). A null tile counts as solid (`WorldGen.SolidTile(null)`).
pub fn update_fog_machine_cloud(g: &mut Gore, world: &impl GoreWorld, rng: &mut UnifiedRandom) {
    g.time_left -= disappear_speed(g.kind);
    if g.time_left <= 0 {
        g.active = false;
        return;
    }
    let mut flag = false;
    let (x, y) = to_tile_coordinates(g.position + Vec2::new(15.0, 0.0));
    if solid_tile(world.tile(x, y)) {
        flag = true;
    }
    if g.time_left <= 240 {
        flag = true;
    }
    if !flag {
        if g.alpha > 225 && rng.next_max(2) == 0 {
            g.alpha -= 1;
        }
    } else {
        if rng.next_max(2) == 0 {
            g.alpha += 1;
        }
        if g.alpha >= 255 {
            g.active = false;
            return;
        }
    }
    g.position += g.velocity;
}

/// `Gore.UpdateLightningBunnySparks()` (Gore.cs 244-262): the first frame picks a row, the alpha follows the timer,
/// and the spark lights its own tile.
pub fn update_lightning_bunny_sparks(g: &mut Gore, world: &mut impl GoreWorld, rng: &mut UnifiedRandom) {
    if g.frame_counter == 0 {
        g.frame_counter = 1;
        g.frame.current_row = rng.next_max(3) as u8;
    }
    g.time_left -= disappear_speed(g.kind);
    if g.time_left <= 0 {
        g.active = false;
        return;
    }
    // MathHelper.Lerp(255f, 0f, timeLeft / 15f) = 255 + (0 - 255) * t, then (int)
    let t = g.time_left as f32 / 15.0;
    g.alpha = (255.0 + (0.0 - 255.0) * t) as i32;
    let mut num = (255.0 - g.alpha as f32) / 255.0;
    num *= g.scale;
    let centre = g.position + Vec2::new(g.width(world) / 2.0, g.height(world) / 2.0);
    world.add_light((centre.x / 16.0) as i32, (centre.y / 16.0) as i32, num * 0.4, num, num);
    g.position += g.velocity;
}

/// `Gore.ChumFloatingChunk_GetWaterLine(X, Y)` (Gore.cs 264-295): the water surface's y for a chunk at tile (x, y).
/// Vanilla creates a missing tile in place; the port reads a missing tile as liquid 0 (an empty tile), which is what the
/// created tile holds.
pub fn chum_floating_chunk_get_water_line(g: &Gore, world: &impl GoreWorld, x: i32, y: i32) -> f32 {
    let liquid = |tx: i32, ty: i32| world.tile(tx, ty).map_or(0u8, |t| t.liquid);
    let mut result = g.position.y + g.height(world);
    if liquid(x, y - 1) > 0 {
        result = (y * 16) as f32;
        result -= (liquid(x, y - 1) / 16) as f32;
    } else if liquid(x, y) > 0 {
        result = ((y + 1) * 16) as f32;
        result -= (liquid(x, y) / 16) as f32;
    } else if liquid(x, y + 1) > 0 {
        result = ((y + 2) * 16) as f32;
        result -= (liquid(x, y + 1) / 16) as f32;
    }
    result
}

/// `Main.tile[x, y].active()` for the in-world tile at (x, y). A null tile is vanilla's null reference; the port reads
/// it as inactive (tiles are never null after a world loads).
fn tile_active(world: &impl GoreWorld, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active)
}

/// `Gore.Update()` (Gore.cs 313-1156) for pool slot `i`: the head (`Main.netMode == 2` and inactive return), the sticky
/// speed clamp, the cloud and spark AIs (which return), and the per-type chain. Spawns go through [`new_gore`] with
/// the pool, so the random draws and the slots follow vanilla's order.
pub fn update_gore_slot(
    pool: &mut GorePool,
    dust_pool: &mut DustPool,
    dust_env: &DustEnv,
    i: usize,
    env: &GoreEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    if env.server || !pool.gore[i].active {
        return;
    }
    if pool.gore[i].sticky {
        if deactivate_if_outside_of_world(&mut pool.gore[i], world) {
            return;
        }
        let num = pool.gore[i].velocity.length();
        if num > 32.0 {
            pool.gore[i].velocity *= 32.0 / num;
        }
    }
    let kind = pool.gore[i].kind;
    match special_ai(kind) {
        4 => {
            update_ambient_floor_cloud(&mut pool.gore[i], &*world);
            return;
        }
        5 => {
            update_ambient_airborne_cloud(&mut pool.gore[i], &*world, rng);
            return;
        }
        6 => {
            update_fog_machine_cloud(&mut pool.gore[i], &*world, rng);
            return;
        }
        7 => {
            update_lightning_bunny_sparks(&mut pool.gore[i], world, rng);
            return;
        }
        _ => {}
    }
    {
        let g = &mut pool.gore[i];
        if (kind == 1217 || kind == 1218) && g.frame_counter == 0 {
            g.frame_counter = 1;
            g.frame.current_row = rng.next_max(3) as u8;
        }
    }
    if (276..=282).contains(&kind) {
        let g = &mut pool.gore[i];
        g.velocity.x *= 0.98;
        g.velocity.y *= 0.98;
        if g.velocity.y < g.scale {
            g.velocity.y += 0.05;
        }
        if f64::from(g.velocity.y) > 0.1 {
            if g.velocity.x > 0.0 {
                g.rotation += 0.01;
            } else {
                g.rotation -= 0.01;
            }
        }
    }
    if (570..=572).contains(&kind) {
        let g = &mut pool.gore[i];
        g.scale -= 0.001;
        if f64::from(g.scale) <= 0.01 {
            g.scale = 0.01;
            g.time_left = 0;
        }
        g.sticky = false;
        g.rotation = g.velocity.x * 0.1;
    } else if (0..GORE_ID_COUNT).contains(&kind) && is_drip(kind) {
        update_drip_gore(pool, i, env, world, rng);
    } else if matches!(kind, 11 | 12 | 13 | 61 | 62 | 63 | 99 | 220 | 221 | 222 | 375..=377 | 435..=437 | 861..=862) {
        // Gore.cs 535-545: the shrinking smoke and sparks.
        let g = &mut pool.gore[i];
        g.velocity.y *= 0.98;
        g.velocity.x *= 0.98;
        g.scale -= 0.007;
        if f64::from(g.scale) < 0.1 {
            g.scale = 0.1;
            g.alpha = 255;
        }
    } else if kind == 16 || kind == 17 {
        // Gore.cs 546-556.
        let g = &mut pool.gore[i];
        g.velocity.y *= 0.98;
        g.velocity.x *= 0.98;
        g.scale -= 0.01;
        if f64::from(g.scale) < 0.1 {
            g.scale = 0.1;
            g.alpha = 255;
        }
    } else if kind == 1201 {
        update_bubble_1201(pool, i, world, rng);
    } else if kind == 1208 {
        update_bubble_1208(pool, i, env, world, rng);
    } else if kind == 331 {
        // Gore.cs 680-686.
        let g = &mut pool.gore[i];
        g.alpha += 5;
        g.velocity.y *= 0.95;
        g.velocity.x *= 0.95;
        g.rotation = g.velocity.x * 0.1;
    } else if special_ai(kind) == 3 {
        // Gore.cs 687-699: the frame cycle of the sheet gores (four rows per band, advanced while they fall).
        let g = &mut pool.gore[i];
        g.frame_counter = g.frame_counter.wrapping_add(1);
        if g.frame_counter >= 8 && g.velocity.y > 0.2 {
            g.frame_counter = 0;
            let num15 = g.frame.current_row / 4;
            g.frame.current_row = g.frame.current_row.wrapping_add(1);
            if i32::from(g.frame.current_row) >= 4 + i32::from(num15) * 4 {
                g.frame.current_row = num15 * 4;
            }
        }
    } else if special_ai(kind) != 1 && special_ai(kind) != 2 {
        // Gore.cs 699-769: the chain of the moving types (SpecialAI 1 and 2 are skipped).
        if (907..=909).contains(&kind) {
            // Gore.cs 701-725: the rising smoke of the 907 group.
            let g = &mut pool.gore[i];
            g.rotation = 0.0;
            g.velocity.x *= 0.98;
            if g.velocity.y > 0.0 && g.velocity.y < 0.001 {
                g.velocity.y = -0.5 + rng.next_float() * -3.0;
            }
            if g.velocity.y > -1.0 {
                g.velocity.y -= 0.1;
            }
            if g.scale < 1.0 {
                g.scale += 0.1;
            }
            g.frame_counter = g.frame_counter.wrapping_add(1);
            if g.frame_counter >= 8 {
                g.frame_counter = 0;
                g.frame.current_row = g.frame.current_row.wrapping_add(1);
                if g.frame.current_row >= 3 {
                    g.frame.current_row = 0;
                }
            }
        } else if kind == 1218 {
            update_1218_arm(pool, i, dust_pool, dust_env, world, rng);
        } else if !(411..=430).contains(&kind) {
            // Gore.cs 765-768 (the 411-430 group and the SpecialAI 3 rotation are the next two arms).
            let g = &mut pool.gore[i];
            g.velocity.y += 0.2;
            g.rotation += g.velocity.x * 0.05;
        } else if special_ai(kind) != 3 {
            let g = &mut pool.gore[i];
            g.rotation += g.velocity.x * 0.1;
        }
    }
    // Gore.cs 770-774: these three keep still and stop turning.
    if (580..=582).contains(&kind) {
        let g = &mut pool.gore[i];
        g.rotation = 0.0;
        g.velocity.x *= 0.95;
    }
    if special_ai(kind) == 2 {
        update_special_ai_2(pool, i, dust_pool, dust_env, world, rng);
    }
    if (411..=430).contains(&kind) {
        update_gore_411(pool, i, dust_pool, dust_env, world, rng);
    } else if special_ai(kind) != 3 && special_ai(kind) != 1 {
        update_gore_929(pool, i, world, rng);
    }
    update_gore_tail(pool, i, dust_pool, dust_env, world, rng);
}

/// `Main.UpdateWorld_Gores` (the `UpdateGores` pass, Main.cs): every usable slot in order, `Gore.Update` on each, and
/// nothing on a server. Vanilla's `try`/`catch` (it resets a slot that throws when `ignoreErrors` is set) has no port:
/// the update does not throw.
pub fn update_gores(
    pool: &mut GorePool,
    dust_pool: &mut DustPool,
    dust_env: &DustEnv,
    env: &GoreEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    if env.server {
        return;
    }
    for i in 0..pool.capacity() {
        update_gore_slot(pool, dust_pool, dust_env, i, env, world, rng);
    }
}

/// The frame factor of the shimmer drips (Gore.cs 929-1097): the brightness by row, 0 past row 14.
fn drip_frame_factor(frame: u8) -> f32 {
    match frame {
        0 => 0.1,
        1 => 0.2,
        2 => 0.3,
        3 => 0.4,
        4 => 0.5,
        5 => 0.4,
        6 => 0.2,
        7..=10 => 0.5,
        11 => 0.4,
        12 => 0.3,
        13 => 0.2,
        14 => 0.1,
        _ => 0.0,
    }
}

/// The `else if (SpecialAI != 3 && SpecialAI != 1)` arm of `Gore.Update` (Gore.cs 929-1097): the drip collision, the
/// sticky collision and the plain fade. It is the else of the 411-430 block, so 411-430 never reach it.
fn update_gore_929(pool: &mut GorePool, i: usize, world: &mut impl GoreWorld, rng: &mut UnifiedRandom) {
    let kind = pool.gore[i].kind;
    if (0..GORE_ID_COUNT).contains(&kind) && is_drip(kind) {
        update_drip_collision(pool, i, world, rng);
    } else if pool.gore[i].sticky {
        update_sticky_collision(pool, i, world);
    } else {
        pool.gore[i].alpha += 2 * disappear_speed_alpha(kind);
    }
}

/// The drip arm (Gore.cs 929-1097): the shimmer light of 716 and 1383, the tile collision, the splash sound and the
/// water ripple, and the drip that sinks into a liquid.
fn update_drip_collision(pool: &mut GorePool, i: usize, world: &mut impl GoreWorld, rng: &mut UnifiedRandom) {
    let kind = pool.gore[i].kind;
    if kind == 716 || kind == 1383 {
        let (r, g, b, a) = if kind == 716 {
            (1.0f32, 0.5f32, 0.1f32, 0.6f32)
        } else {
            let (tx, ty) = to_tile_coordinates(pool.gore[i].position);
            let c = world.shimmer_base_color(tx, ty);
            (c[0], c[1], c[2], 0.7f32)
        };
        let a = a * drip_frame_factor(pool.gore[i].frame.current_row);
        let (r, g, b) = (r * a, g * a, b * a);
        let light = pool.gore[i].position + Vec2::new(8.0, 8.0);
        world.add_light((light.x / 16.0) as i32, (light.y / 16.0) as i32, r, g, b);
    }
    // vanilla's flag4: the splash sound is silent for 716, 717, 943 and 1160-1162.
    let kind_silent = kind == 716 || kind == 717 || kind == 943 || (1160..=1162).contains(&kind);
    let position = pool.gore[i].position;
    let before = pool.gore[i].velocity;
    let after = world.tile_collision(position, before, 16, 14, false, false, 1);
    pool.gore[i].velocity = after;
    if after != before {
        if pool.gore[i].frame.current_row < 10 {
            pool.gore[i].frame.current_row = 10;
            pool.gore[i].frame_counter = 0;
            if !kind_silent {
                let style = rng.next_max(2);
                world.play_sound(39, position.x as i32 + 8, position.y as i32 + 8, style);
            }
        }
    } else if world.wet_collision(position + after, 16, 14) {
        if pool.gore[i].frame.current_row < 10 {
            pool.gore[i].frame.current_row = 10;
            pool.gore[i].frame_counter = 0;
            if !kind_silent {
                world.play_sound(39, position.x as i32 + 8, position.y as i32 + 8, 2);
            }
            world.queue_ripple(position + Vec2::new(8.0, 8.0));
        }
        let num34 = (position.x + 8.0) as i32 / 16;
        let num35 = (position.y + 14.0) as i32 / 16;
        if let Some(t) = world.tile(num34, num35) {
            if t.liquid > 0 {
                let g = &mut pool.gore[i];
                g.velocity *= 0.0;
                g.position.y = (num35 * 16 - i32::from(t.liquid) / 16) as f32;
            }
        }
    }
}

/// The sticky arm (Gore.cs 929-1097): the collision box from the texture (4 for 1024-1026), the velocity damping on
/// the floor, and the timer or the fade.
fn update_sticky_collision(pool: &mut GorePool, i: usize, world: &mut impl GoreWorld) {
    let kind = pool.gore[i].kind;
    let flag = (1024..=1026).contains(&kind);
    let mut num36: i32 = 32;
    if let Some((w, h)) = world.gore_texture_size(kind) {
        num36 = w;
        if h < num36 {
            num36 = h;
        }
    }
    if flag {
        num36 = 4;
    }
    num36 = (num36 as f32 * 0.9) as i32;
    let scale = pool.gore[i].scale;
    let size = (num36 as f32 * scale) as i32;
    let velocity = world.tile_collision(pool.gore[i].position, pool.gore[i].velocity, size, size, false, false, 1);
    let g = &mut pool.gore[i];
    g.velocity = velocity;
    if g.velocity.y == 0.0 {
        g.velocity.x *= if flag { 0.94 } else { 0.97 };
        if f64::from(g.velocity.x) > -0.01 && f64::from(g.velocity.x) < 0.01 {
            g.velocity.x = 0.0;
        }
    }
    if g.time_left > 0 {
        g.time_left -= disappear_speed(kind);
    } else {
        g.alpha += disappear_speed_alpha(kind);
    }
}

/// `Vector2.UnitY.RotatedBy(angle)` (FNA: the double `Math.Cos`/`Math.Sin`, then the float components).
fn unit_y_rotated_by(angle: f32) -> Vec2 {
    let (sin, cos) = (f64::from(angle).sin(), f64::from(angle).cos());
    Vec2::new((cos * 0.0 - sin * 1.0) as f32, (sin * 0.0 + cos * 1.0) as f32)
}

/// `Vector2.ToRotation()`: `(float)Math.Atan2(Y, X)`.
fn to_rotation(v: Vec2) -> f32 {
    f64::from(v.y).atan2(f64::from(v.x)) as f32
}

/// The end of `Gore.Update` (Gore.cs 1098-1155): the slope collision of the 907-909 smoke, the SpecialAI 1 and 3 steps
/// (sail and leaf), the kill at full alpha and the gore light. Every other type steps by its velocity.
fn update_gore_tail(
    pool: &mut GorePool,
    i: usize,
    dust_pool: &mut DustPool,
    dust_env: &DustEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    let kind = pool.gore[i].kind;
    if (907..=909).contains(&kind) {
        // Gore.cs 1098-1109.
        let mut num37: i32 = 32;
        if let Some((w, h)) = world.gore_texture_size(kind) {
            num37 = w;
            if h < num37 {
                num37 = h;
            }
        }
        num37 = (num37 as f32 * 0.9) as i32;
        let g = &mut pool.gore[i];
        let (p, v) = world.slope_collision(g.position, g.velocity, num37, num37, 0.0, true);
        g.position = p;
        g.velocity = v;
    }
    match special_ai(kind) {
        1 => update_gore_sail(pool, i, world),
        3 => update_gore_leaf(pool, i, dust_pool, dust_env, world, rng),
        _ => {
            let v = pool.gore[i].velocity;
            pool.gore[i].position += v;
        }
    }
    if pool.gore[i].alpha >= 255 {
        pool.gore[i].active = false;
    }
    let g = &pool.gore[i];
    if g.light > 0.0 {
        let mut num38 = g.light * g.scale;
        let mut num39 = g.light * g.scale;
        let mut num40 = g.light * g.scale;
        if kind == 16 {
            num40 *= 0.3;
            num39 *= 0.8;
        } else if kind == 17 {
            num39 *= 0.6;
            num38 *= 0.3;
        }
        let (x, y) = match world.gore_texture_size(kind) {
            Some((w, h)) => (
                ((g.position.x + w as f32 * g.scale / 2.0) / 16.0) as i32,
                ((g.position.y + h as f32 * g.scale / 2.0) / 16.0) as i32,
            ),
            None => (
                ((g.position.x + 32.0 * g.scale / 2.0) / 16.0) as i32,
                ((g.position.y + 32.0 * g.scale / 2.0) / 16.0) as i32,
            ),
        };
        world.add_light(x, y, num38, num39, num40);
    }
}

/// The gore's box for the texture size (`new Rectangle(X, Y, (int)(Width * scale), (int)(Height * scale))`).
fn gore_box(g: &Gore, size: (i32, i32)) -> Rect {
    Rect {
        x: g.position.x as i32,
        y: g.position.y as i32,
        width: (size.0 as f32 * g.scale) as i32,
        height: (size.1 as f32 * g.scale) as i32,
    }
}

/// `new Rectangle((int)Main.player[i].position.X, (int)...Y, width, height)`.
fn player_box(p: &PlayerView) -> Rect {
    Rect { x: p.position.x as i32, y: p.position.y as i32, width: p.width, height: p.height }
}

/// `Gore_UpdateSail` (Gore.cs 1285-1346): the sail falls with a sway, or drifts along the floor while it is falling.
fn update_gore_sail(pool: &mut GorePool, i: usize, world: &mut impl GoreWorld) {
    let kind = pool.gore[i].kind;
    let texture_side = |world: &dyn GoreWorld| -> i32 {
        let mut num: i32 = 32;
        if let Some((w, h)) = world.gore_texture_size(kind) {
            num = w;
            if h < num {
                num = h;
            }
        }
        num
    };
    if pool.gore[i].velocity.y < 0.0 {
        let num = (texture_side(&*world) as f32 * 0.9) as i32;
        let scale = pool.gore[i].scale;
        let g = &mut pool.gore[i];
        let mut v = Vec2::new(g.velocity.x, 0.6);
        let size = (num as f32 * scale) as i32;
        v = world.tile_collision(g.position, v, size, size, false, false, 1);
        v.x *= 0.97;
        if f64::from(v.x) > -0.01 && f64::from(v.x) < 0.01 {
            v.x = 0.0;
        }
        if g.time_left > 0 {
            g.time_left -= 1;
        } else {
            g.alpha += 1;
        }
        g.velocity.x = v.x;
        return;
    }
    let g = &mut pool.gore[i];
    g.velocity.y += std::f32::consts::PI / 60.0;
    let unit = unit_y_rotated_by(g.velocity.y);
    let mut v = Vec2::new(unit.x * 2.0, unit.y.abs() * 3.0);
    v *= 2.0;
    let num2 = texture_side(&*world);
    let size = (num2 as f32 * g.scale) as i32;
    let before = v;
    v = world.tile_collision(g.position, v, size, size, false, false, 1);
    if v != before {
        g.velocity.y = -1.0;
    }
    g.position += v;
    g.rotation = to_rotation(v) + std::f32::consts::PI;
    if g.time_left > 0 {
        g.time_left -= 1;
    } else {
        g.alpha += 1;
    }
}

/// `Gore_UpdateLeaf` (Gore.cs 1158-1284): a leaf that rides the water's surface when it is in liquid, and otherwise
/// drifts and tumbles on the wind, with the tile and slope collision of its small box.
fn update_gore_leaf(
    pool: &mut GorePool,
    i: usize,
    dust_pool: &mut DustPool,
    dust_env: &DustEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    let kind = pool.gore[i].kind;
    let position = pool.gore[i].position;
    let vector = position + Vec2::new(6.0, 6.0) - Vec2::new(2.0, 2.0);
    let vector = Vec2::new(vector.x, vector.y - 4.0);
    let vector2 = position - vector;
    if pool.gore[i].velocity.y < 0.0 {
        let mut vector3 = Vec2::new(pool.gore[i].velocity.x, -0.2);
        let num: i32 = (4f32 * 0.9) as i32;
        let point = to_tile_coordinates(Vec2::new(num as f32 / 2.0, num as f32 / 2.0) + vector);
        if !in_world(world, point.0, point.1) {
            pool.gore[i].active = false;
            return;
        }
        let Some(tile) = world.tile(point.0, point.1) else {
            pool.gore[i].active = false;
            return;
        };
        let num2 = 6;
        let rectangle = Rect {
            x: point.0 * 16,
            y: point.1 * 16 + i32::from(tile.liquid) / 16,
            width: 16,
            height: 16 - i32::from(tile.liquid) / 16,
        };
        let value = Rect { x: vector.x as i32, y: vector.y as i32 + num2, width: num, height: num };
        let flag = tile.liquid > 0 && rectangle.intersects(&value);
        if flag {
            if tile.honey {
                vector3.x = 0.0;
            } else if tile.lava {
                pool.gore[i].active = false;
                for _ in 0..5 {
                    let spawn = Spawn { width: num, height: num, speed_y: -0.2, ..Spawn::at(position, 31) };
                    new_dust(dust_pool, dust_env, world, rng, spawn);
                }
            } else {
                vector3.x = world.wind_for_visuals();
            }
            if f64::from(pool.gore[i].position.y) > world.world_surface() * 16.0 {
                vector3.x = 0.0;
            }
        }
        if !solid_tile(world.tile(point.0, point.1 + 1)) && !flag {
            let g = &mut pool.gore[i];
            g.velocity.y = 0.1;
            g.time_left = 0;
            g.alpha += 20;
        }
        vector3 = world.tile_collision(vector, vector3, num, num, false, false, 1);
        let g = &mut pool.gore[i];
        if flag {
            g.rotation = to_rotation(vector3) + std::f32::consts::PI / 2.0;
        }
        vector3.x *= 0.94;
        if !flag || (f64::from(vector3.x) > -0.01 && f64::from(vector3.x) < 0.01) {
            vector3.x = 0.0;
        }
        if g.time_left > 0 {
            g.time_left -= disappear_speed(kind);
        } else {
            g.alpha += disappear_speed_alpha(kind);
        }
        g.velocity.x = vector3.x;
        g.position.x += g.velocity.x;
        return;
    }
    let g = &mut pool.gore[i];
    g.velocity.y += std::f32::consts::PI / 180.0;
    let unit = unit_y_rotated_by(g.velocity.y);
    let mut vector4 = Vec2::new(unit.x * 1.0, unit.y.abs() * 1.0);
    let num3 = 4;
    if f64::from(g.position.y) < world.world_surface() * 16.0 {
        vector4.x += world.wind_for_visuals() * 4.0;
    }
    let vector5 = vector4;
    vector4 = world.tile_collision(vector, vector4, num3, num3, false, false, 1);
    let (slope_pos, slope_vel) = world.slope_collision(vector, vector4, num3, num3, 1.0, false);
    g.position = slope_pos;
    vector4 = slope_vel;
    g.position += vector2;
    if vector4 != vector5 {
        g.velocity.y = -1.0;
    }
    let size = Vec2::new(g.width(&*world), g.height(&*world));
    let point2 = to_tile_coordinates(size * 0.5 + g.position);
    if !in_world(world, point2.0, point2.1) {
        g.active = false;
        return;
    }
    let Some(tile2) = world.tile(point2.0, point2.1) else {
        g.active = false;
        return;
    };
    let num4 = 6;
    let rectangle2 = Rect {
        x: point2.0 * 16,
        y: point2.1 * 16 + i32::from(tile2.liquid) / 16,
        width: 16,
        height: 16 - i32::from(tile2.liquid) / 16,
    };
    let value2 = Rect { x: vector.x as i32, y: vector.y as i32 + num4, width: num3, height: num3 };
    if tile2.liquid > 0 && rectangle2.intersects(&value2) {
        g.velocity.y = -1.0;
    }
    g.position += vector4;
    g.rotation = to_rotation(vector4) + std::f32::consts::PI / 2.0;
    if g.time_left > 0 {
        g.time_left -= disappear_speed(kind);
    } else {
        g.alpha += disappear_speed_alpha(kind);
    }
}

/// The `timeLeft` draws of the fading branches (Gore.cs 827-832 and 954-959): `Next(2)`, `Next(50)` and `Next(100)`.
fn tick_down_time_left(g: &mut Gore, rng: &mut UnifiedRandom) {
    if rng.next_max(2) == 0 {
        g.time_left -= 1;
    }
    if rng.next_max(50) == 0 {
        g.time_left -= 5;
    }
    if rng.next_max(100) == 0 {
        g.time_left -= 10;
    }
}

/// The `type == 1218` arm of `Gore.Update` (Gore.cs 726-759): the time is capped at 8, the speed decays, and a dust
/// falls off it while it is nearly transparent and moving, then gravity is added.
fn update_1218_arm(
    pool: &mut GorePool,
    i: usize,
    dust_pool: &mut DustPool,
    dust_env: &DustEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    {
        let g = &mut pool.gore[i];
        if g.time_left > 8 {
            g.time_left = 8;
        }
        g.velocity.x *= 0.95;
        if g.velocity.x.abs() <= 0.1 {
            g.velocity.x = 0.0;
        }
    }
    let (alpha, speed, at, row) = {
        let g = &pool.gore[i];
        (g.alpha, g.velocity.length(), g.position, g.frame.current_row)
    };
    if alpha < 100 && speed > 0.0 && rng.next_max(5) == 0 {
        let kind = match row {
            1 => 245,
            2 => 244,
            _ => 246,
        };
        let idx = new_dust(dust_pool, dust_env, world, rng, Spawn { width: 4, height: 4, ..Spawn::at(at + Vec2::new(6.0, 4.0), kind) });
        let d = &mut dust_pool.dust[idx];
        d.alpha = 255;
        d.scale = 0.8;
        d.velocity = Vec2::ZERO;
    }
    let g = &mut pool.gore[i];
    g.velocity.y += 0.2;
    g.rotation = 0.0;
}

/// The `SpecialAI == 2` block of `Gore.Update` (Gore.cs 775-855): the wind and the random sway, the fade by time, the
/// kill when a player's box touches the gore, and the dust burst when the time runs out.
fn update_special_ai_2(
    pool: &mut GorePool,
    i: usize,
    dust_pool: &mut DustPool,
    dust_env: &DustEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    let kind = pool.gore[i].kind;
    {
        let g = &mut pool.gore[i];
        if g.time_left < 60 {
            g.alpha += rng.next_range(1, 7);
        } else if g.alpha > 100 {
            g.alpha -= rng.next_range(1, 4);
        }
        if g.alpha < 0 {
            g.alpha = 0;
        }
        if g.alpha > 255 {
            g.time_left = 0;
        }
        g.velocity.x = (g.velocity.x * 50.0 + world.wind_for_visuals() * 2.0 + rng.next_range(-10, 11) as f32 * 0.1) / 51.0;
        let num18 = if g.velocity.x < 0.0 { g.velocity.x * 0.2 } else { 0.0 };
        g.velocity.y = (g.velocity.y * 50.0 + -0.35 + num18 + rng.next_range(-10, 11) as f32 * 0.2) / 51.0;
        g.rotation = g.velocity.x * 0.6;
    }
    // -1 when no player touched the gore; otherwise the speed of the player it touched (the last one).
    let mut num19 = -1.0f32;
    let size = world.gore_texture_size(kind);
    if let Some(size) = size {
        let rect = gore_box(&pool.gore[i], size);
        for p in 0..255 {
            let player = world.player(p);
            if player.active && !player.dead && rect.intersects(&player_box(&player)) {
                pool.gore[i].time_left = 0;
                num19 = player.velocity.length();
                break;
            }
        }
    }
    if pool.gore[i].time_left > 0 {
        tick_down_time_left(&mut pool.gore[i], rng);
    } else {
        pool.gore[i].alpha = 255;
        if let (Some(size), true) = (size, num19 != -1.0) {
            let (x, y, scale) = {
                let g = &pool.gore[i];
                (g.position.x, g.position.y, g.scale)
            };
            let num20 = size.0 as f32 * scale * 0.8;
            let num21 = size.0 as f32 * scale;
            let num22 = size.1 as f32 * scale;
            let mut j = 0;
            while (j as f32) < num20 {
                let idx = new_dust(
                    dust_pool,
                    dust_env,
                    world,
                    rng,
                    Spawn { width: num21 as i32, height: num22 as i32, ..Spawn::at(Vec2::new(x, y), 31) },
                );
                let d = &mut dust_pool.dust[idx];
                d.velocity *= (1.0 + num19) / 3.0;
                d.no_gravity = true;
                d.alpha = 100;
                d.scale = scale;
                j += 1;
            }
        }
    }
}

/// The 411-430 block of `Gore.Update` (Gore.cs 856-928): the alpha, the sway, the rotation, the player and solid checks,
/// and the dust burst when the time runs out (the dust type by the 416, 421 and 426 bands).
fn update_gore_411(
    pool: &mut GorePool,
    i: usize,
    dust_pool: &mut DustPool,
    dust_env: &DustEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    let kind = pool.gore[i].kind;
    let wind = world.wind_for_visuals();
    {
        let g = &mut pool.gore[i];
        g.alpha = 50;
        g.velocity.x = (g.velocity.x * 50.0 + wind * 2.0 + rng.next_range(-10, 11) as f32 * 0.1) / 51.0;
        g.velocity.y = (g.velocity.y * 50.0 + -0.25 + rng.next_range(-10, 11) as f32 * 0.2) / 51.0;
        g.rotation = g.velocity.x * 0.3;
    }
    if let Some(size) = world.gore_texture_size(kind) {
        let rect = gore_box(&pool.gore[i], size);
        for k in 0..255 {
            let player = world.player(k);
            if player.active && !player.dead && rect.intersects(&player_box(&player)) {
                pool.gore[i].time_left = 0;
            }
        }
        let (position, w, h) = {
            let g = &pool.gore[i];
            (g.position, (size.0 as f32 * g.scale) as i32, (size.1 as f32 * g.scale) as i32)
        };
        if solid_collision(&*world, position, w, h) {
            pool.gore[i].time_left = 0;
        }
    }
    if pool.gore[i].time_left > 0 {
        tick_down_time_left(&mut pool.gore[i], rng);
    } else {
        pool.gore[i].alpha = 255;
        if let Some(size) = world.gore_texture_size(kind) {
            let (x, y, scale) = {
                let g = &pool.gore[i];
                (g.position.x, g.position.y, g.scale)
            };
            let num25 = size.0 as f32 * scale * 0.8;
            let num26 = size.0 as f32 * scale;
            let num27 = size.1 as f32 * scale;
            let num28 = if (416..=420).contains(&kind) {
                177
            } else if (421..=425).contains(&kind) {
                178
            } else if (426..=430).contains(&kind) {
                179
            } else {
                176
            };
            let mut l = 0;
            while (l as f32) < num25 {
                let idx = new_dust(
                    dust_pool,
                    dust_env,
                    world,
                    rng,
                    Spawn { width: num26 as i32, height: num27 as i32, ..Spawn::at(Vec2::new(x, y), num28) },
                );
                let d = &mut dust_pool.dust[idx];
                d.no_gravity = true;
                d.alpha = 100;
                d.scale = scale;
                l += 1;
            }
        }
    }
}

/// The `type == 1208` branch of `Gore.Update` (Gore.cs 595-679): a bubble that a liquid carries to the surface. In
/// liquid it is pushed to the water line, and each few ticks it sheds a 1201 bubble. In air it falls to 15.9.
///
/// Vanilla creates an empty `Tile` where `Main.tile[x, y]` is null (inside the 1208 branch). The port's tile reads take a
/// null tile as an empty tile (no liquid, inactive), which is what the created tile holds; the creation itself is not
/// reproduced because [`GoreWorld::tile`] is read-only (see plan 69, "7b gore update 2").
fn update_bubble_1208(
    pool: &mut GorePool,
    i: usize,
    env: &GoreEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    {
        let g = &mut pool.gore[i];
        if g.frame_counter == 0 {
            g.frame_counter = 1;
            g.frame.current_row = rng.next_max(4) as u8;
        }
    }
    let (position, width, height) = {
        let g = &pool.gore[i];
        (g.position, g.width(&*world), g.height(&*world))
    };
    let vector = position + Vec2::new(width / 2.0, height / 2.0);
    let num9 = (vector.x as i32) / 16;
    let num10 = (vector.y as i32) / 16;
    let flag2 = world.tile(num9, num10).is_some_and(|t| t.liquid > 0);
    let spawn_gore: Option<f32> = {
        let g = &mut pool.gore[i];
        g.scale -= 0.0005;
        if f64::from(g.scale) < 0.1 {
            g.scale = 0.1;
            g.alpha = 255;
        }
        g.rotation += g.velocity.x * 0.1;
        if flag2 {
            g.velocity.x *= 0.9;
            if g.velocity.y > 0.0 {
                g.velocity.y *= 0.5;
            }
            let num11 = (vector.x / 16.0) as i32;
            let num12 = (vector.y / 16.0) as i32;
            let num14 = chum_floating_chunk_get_water_line(&*g, &*world, num11, num12);
            if vector.y > num14 {
                g.velocity.y -= 0.1;
                if g.velocity.y < -8.0 {
                    g.velocity.y = -8.0;
                }
                if vector.y + g.velocity.y < num14 {
                    g.velocity.y = num14 - vector.y;
                }
            } else {
                g.velocity.y = num14 - vector.y;
            }
            Some(g.scale)
        } else {
            if g.velocity.y == 0.0 {
                g.velocity.x *= 0.95;
            }
            g.velocity.x *= 0.98;
            g.velocity.y += 0.3;
            if g.velocity.y > 15.9 {
                g.velocity.y = 15.9;
            }
            None
        }
    };
    let Some(scale) = spawn_gore else {
        return;
    };
    // `bool flag3 = !flag2 && velocity.Length() < 0.8f` is false inside the liquid branch.
    let flag3 = false;
    let max_value = if flag2 { 270 } else { 15 };
    if rng.next_max(max_value) == 0 && !flag3 {
        let spawned = new_gore_direct(
            pool,
            env,
            world,
            rng,
            Vec2::new(position.x, position.y + 6.0),
            Vec2::ZERO,
            1201,
            scale * 0.7,
        );
        // The liquid branch: the bubble gets a sideways push and an upward speed (two draws, in this order).
        if flag2 {
            let direction = rng.next_float_direction();
            let up = rng.next_float();
            pool.gore[spawned].velocity = Vec2::new(direction * 0.5, up);
        }
    }
}

/// The `type == 1201` branch of `Gore.Update` (Gore.cs 557-594): a bubble that rises through water and falls through
/// air. The frame is picked on the first tick (`Next(4)`). A null tile is read as no liquid, as vanilla's null check does.
fn update_bubble_1201(pool: &mut GorePool, i: usize, world: &impl GoreWorld, rng: &mut UnifiedRandom) {
    {
        let g = &mut pool.gore[i];
        if g.frame_counter == 0 {
            g.frame_counter = 1;
            g.frame.current_row = rng.next_max(4) as u8;
        }
        g.scale -= 0.002;
        if f64::from(g.scale) < 0.1 {
            g.scale = 0.1;
            g.alpha = 255;
        }
        g.rotation += g.velocity.x * 0.1;
    }
    // (int)(position.X + 6f) / 16 and (int)(position.Y - 6f) / 16: int division truncates toward zero.
    let num6 = ((pool.gore[i].position.x + 6.0) as i32) / 16;
    let num7 = ((pool.gore[i].position.y - 6.0) as i32) / 16;
    let liquid = world.tile(num6, num7).map_or(0, |t| t.liquid);
    let g = &mut pool.gore[i];
    if liquid == 0 {
        g.velocity.y += 0.2;
        if g.velocity.y < 0.0 {
            g.velocity *= 0.92;
        }
    } else {
        g.velocity.y += 0.005;
        let num8 = g.velocity.length();
        if num8 > 1.0 {
            g.velocity *= 0.1;
        } else if num8 > 0.1 {
            g.velocity *= 0.98;
        }
    }
}

/// The drip branch of `Gore.Update` (Gore.cs 357-478): the alpha by depth, the frame timer, the per-frame spawns and
/// the falls. Frame 5 spawns a splash gore with `NewGore(Position, Velocity, type)` and sets its row to 9.
fn update_drip_gore(
    pool: &mut GorePool,
    i: usize,
    env: &GoreEnv,
    world: &mut impl GoreWorld,
    rng: &mut UnifiedRandom,
) {
    let kind = pool.gore[i].kind;
    let surface = world.world_surface();
    {
        let g = &mut pool.gore[i];
        g.alpha = if kind == 943 || (1160..=1162).contains(&kind) {
            0
        } else if f64::from(g.position.y) < surface * 16.0 + 8.0 {
            0
        } else {
            100
        };
        g.frame_counter = g.frame_counter.wrapping_add(1);
    }
    let mut num2: i32 = 4;
    let frame = pool.gore[i].frame.current_row;
    if frame <= 4 {
        let num3 = (pool.gore[i].position.x / 16.0) as i32;
        let num4 = (pool.gore[i].position.y / 16.0) as i32 - 1;
        if in_world(world, num3, num4) && !tile_active(world, num3, num4) {
            pool.gore[i].active = false;
        }
        match frame {
            0..=2 => num2 = 24 + rng.next_max(256),
            3 => num2 = 24 + rng.next_max(96),
            5 => num2 = 16 + rng.next_max(64),
            _ => {}
        }
        if kind == 716 {
            num2 *= 2;
        }
        if kind == 717 {
            num2 *= 4;
        }
        if (kind == 943 || (1160..=1162).contains(&kind)) && frame < 6 {
            num2 = 4;
        }
        let reached = {
            let g = &mut pool.gore[i];
            if i32::from(g.frame_counter) >= num2 {
                g.frame_counter = 0;
                g.frame.current_row = g.frame.current_row.wrapping_add(1);
                g.frame.current_row == 5
            } else {
                false
            }
        };
        if reached {
            let (p, v) = (pool.gore[i].position, pool.gore[i].velocity);
            let num5 = new_gore(pool, env, world, rng, p, v, kind, 1.0);
            pool.gore[num5].frame.current_row = 9;
            pool.gore[num5].velocity *= 0.0;
        }
    } else if frame <= 6 {
        num2 = 8;
        if kind == 716 {
            num2 *= 2;
        }
        if kind == 717 {
            num2 *= 3;
        }
        let g = &mut pool.gore[i];
        if i32::from(g.frame_counter) >= num2 {
            g.frame_counter = 0;
            g.frame.current_row = g.frame.current_row.wrapping_add(1);
            if g.frame.current_row == 7 {
                g.active = false;
            }
        }
    } else if frame <= 9 {
        num2 = 6;
        let g = &mut pool.gore[i];
        if kind == 716 {
            num2 = (f64::from(num2) * 1.5) as i32;
            g.velocity.y += 0.175;
        } else if kind == 717 {
            num2 *= 2;
            g.velocity.y += 0.15;
        } else if kind == 943 {
            num2 = (f64::from(num2) * 1.5) as i32;
            g.velocity.y += 0.2;
        } else {
            g.velocity.y += 0.2;
        }
        if g.velocity.y < 0.5 {
            g.velocity.y = 0.5;
        }
        if g.velocity.y > 12.0 {
            g.velocity.y = 12.0;
        }
        if i32::from(g.frame_counter) >= num2 {
            g.frame_counter = 0;
            g.frame.current_row = g.frame.current_row.wrapping_add(1);
        }
        if g.frame.current_row > 9 {
            g.frame.current_row = 7;
        }
    } else {
        let g = &mut pool.gore[i];
        if kind == 716 {
            num2 *= 2;
        } else if kind == 717 {
            num2 *= 6;
        }
        g.velocity.y += 0.1;
        if i32::from(g.frame_counter) >= num2 {
            g.frame_counter = 0;
            g.frame.current_row = g.frame.current_row.wrapping_add(1);
        }
        g.velocity *= 0.0;
        if g.frame.current_row > 14 {
            g.active = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dust::{NpcView, PlayerView, ProjectileView};

    /// A world with one tile type everywhere (`tile`), one gore texture size (`tex`) and a light sink.
    struct FakeWorld {
        tile: Option<TileFlags>,
        tex: Option<(i32, i32)>,
        wind: f32,
        lights: Vec<(i32, i32, f32, f32, f32)>,
        /// Recorded `PlaySound` calls (sound, x, y, style) and `QueueRipple` positions.
        sounds: Vec<(i32, i32, i32, i32)>,
        ripples: Vec<Vec2>,
        /// The fake's `ShimmerBaseColor` and the offset its slope collision adds to the position.
        shimmer: [f32; 4],
        slope_shift: Vec2,
    }

    impl Default for FakeWorld {
        fn default() -> Self {
            Self {
                tile: Some(TileFlags::default()),
                tex: Some((32, 52)),
                wind: 0.0,
                lights: Vec::new(),
                sounds: Vec::new(),
                ripples: Vec::new(),
                shimmer: [1.0, 1.0, 1.0, 1.0],
                slope_shift: Vec2::ZERO,
            }
        }
    }

    impl DustWorld for FakeWorld {
        fn max_tiles_x(&self) -> i32 { 4200 }
        fn max_tiles_y(&self) -> i32 { 1200 }
        fn tile(&self, _x: i32, _y: i32) -> Option<TileFlags> { self.tile }
        fn light_color(&self, _x: i32, _y: i32) -> Color { Color::default() }
        fn my_player(&self) -> usize { 0 }
        fn player(&self, _i: usize) -> PlayerView { PlayerView::default() }
        fn projectile(&self, _i: usize) -> ProjectileView { ProjectileView::default() }
        fn npc(&self, _i: usize) -> NpcView { NpcView::default() }
        fn add_light(&mut self, i: i32, j: i32, r: f32, g: f32, b: f32) { self.lights.push((i, j, r, g, b)); }
        fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {}
    }

    impl GoreWorld for FakeWorld {
        fn gore_texture_size(&self, _kind: i32) -> Option<(i32, i32)> { self.tex }
        fn wind_for_visuals(&self) -> f32 { self.wind }
        fn world_surface(&self) -> f64 { 100.0 }
        fn time_for_visual_effects(&self) -> f64 { 0.0 }
        fn tile_collision(&self, _p: Vec2, v: Vec2, _w: i32, _h: i32, _ft: bool, _f2: bool, _g: i32) -> Vec2 { v }
        fn slope_collision(&self, p: Vec2, v: Vec2, _w: i32, _h: i32, _g: f32, _f: bool) -> (Vec2, Vec2) { (p + self.slope_shift, v) }
        fn play_sound(&mut self, sound: i32, x: i32, y: i32, style: i32) { self.sounds.push((sound, x, y, style)); }
        fn queue_ripple(&mut self, position: Vec2) { self.ripples.push(position); }
        fn shimmer_base_color(&self, _x: i32, _y: i32) -> [f32; 4] { self.shimmer }
    }

    fn spawn(kind: i32, world: &mut FakeWorld, seed: i32) -> (GorePool, usize) {
        let mut pool = GorePool::new(600);
        let mut rng = UnifiedRandom::new(seed);
        let at = Vec2::new(640.0, 480.0);
        let idx = new_gore(&mut pool, &GoreEnv::default(), world, &mut rng, at, Vec2::new(1.0, 2.0), kind, 1.0);
        (pool, idx)
    }

    #[test]
    fn pool_sizes_and_dummy() {
        let pool = GorePool::new(600);
        assert_eq!(pool.gore.len(), 601);
        assert_eq!(pool.capacity(), 600);
        assert_eq!(pool.dummy_index(), 600);
        assert_eq!(pool.gore[600].gore_index, 600);
    }

    #[test]
    fn no_spawn_refuses_without_drawing() {
        let mut world = FakeWorld::default();
        let envs = [
            GoreEnv { server: true, ..GoreEnv::default() },
            GoreEnv { game_paused: true, ..GoreEnv::default() },
            GoreEnv { generating_world: true, ..GoreEnv::default() },
        ];
        for env in envs {
            let mut pool = GorePool::new(600);
            let mut rng = UnifiedRandom::new(7);
            let idx = new_gore(&mut pool, &env, &mut world, &mut rng, Vec2::ZERO, Vec2::ZERO, 1, 1.0);
            assert_eq!(idx, 600);
            assert_eq!(rng.next(), UnifiedRandom::new(7).next(), "no draw when refused");
        }
        let mut pool = GorePool::new(600);
        let mut rng = UnifiedRandom::new(7);
        assert_eq!(new_gore(&mut pool, &GoreEnv::default(), &mut world, &mut rng, Vec2::ZERO, Vec2::ZERO, -1, 1.0), 600);
    }

    #[test]
    fn first_free_slot_then_full_pool_returns_dummy() {
        let mut world = FakeWorld::default();
        let mut pool = GorePool::new(3);
        pool.gore[0].active = true;
        let mut rng = UnifiedRandom::new(1);
        let env = GoreEnv::default();
        assert_eq!(new_gore(&mut pool, &env, &mut world, &mut rng, Vec2::ZERO, Vec2::ZERO, 1, 1.0), 1);
        assert_eq!(new_gore(&mut pool, &env, &mut world, &mut rng, Vec2::ZERO, Vec2::ZERO, 1, 1.0), 2);
        let before = rng.clone().next();
        assert_eq!(new_gore(&mut pool, &env, &mut world, &mut rng, Vec2::ZERO, Vec2::ZERO, 1, 1.0), 3);
        assert_eq!(rng.next(), before, "a full pool draws nothing");
    }

    #[test]
    fn plain_gore_offsets_and_timer() {
        let mut world = FakeWorld::default();
        let (pool, idx) = spawn(1, &mut world, 11);
        let g = &pool.gore[idx];
        assert!(g.active && g.sticky);
        assert_eq!(g.time_left, GORE_TIME);
        assert_eq!((g.alpha, g.rotation, g.scale), (0, 0.0, 1.0));
        // velocity.Y -= Next(10,31) * 0.1 and velocity.X += Next(-20,21) * 0.1
        assert!(g.velocity.y <= 2.0 - 1.0 + 1e-4 && g.velocity.y > 2.0 - 3.0 - 1e-4);
        assert!(g.velocity.x >= 1.0 - 2.0 - 1e-4 && g.velocity.x <= 1.0 + 2.0 + 1e-4);
        assert_eq!(g.position, Vec2::new(640.0, 480.0));
    }

    #[test]
    fn drip_and_special_sticky_branches() {
        let mut world = FakeWorld::default();
        let (pool, idx) = spawn(706, &mut world, 3);
        let g = &pool.gore[idx];
        assert_eq!(g.frame.rows, 15);
        assert!(g.behind_tiles);
        assert_eq!(g.time_left, GORE_TIME * 3);

        let (pool, idx) = spawn(16, &mut world, 3);
        let g = &pool.gore[idx];
        assert!(!g.sticky);
        assert_eq!((g.alpha, g.scale, g.light), (100, 0.7, 1.0));

        let (pool, idx) = spawn(376, &mut world, 3);
        assert!(!pool.gore[idx].sticky && pool.gore[idx].alpha == 100);
        let (pool, idx) = spawn(11, &mut world, 3);
        assert!(!pool.gore[idx].sticky);
    }

    #[test]
    fn lightning_and_timed_types() {
        let mut world = FakeWorld::default();
        let (pool, idx) = spawn(1225, &mut world, 5);
        let g = &pool.gore[idx];
        assert_eq!(g.frame, GoreFrame::new(1, 3));
        assert!((10..16).contains(&g.time_left));
        assert!(!g.sticky);
        // position.X = X - (32/2) * scale; Y = Y - 52 * scale / 2
        assert_eq!(g.position, Vec2::new(640.0 - 16.0, 480.0 - 26.0));

        let (pool, idx) = spawn(1087, &mut world, 5);
        assert_eq!((pool.gore[idx].alpha, pool.gore[idx].time_left), (254, 300));
        let (pool, idx) = spawn(1091, &mut world, 5);
        assert_eq!((pool.gore[idx].alpha, pool.gore[idx].time_left), (254, 240));
        let (pool, idx) = spawn(1202, &mut world, 5);
        assert_eq!((pool.gore[idx].alpha, pool.gore[idx].time_left), (254, 480));
        let (pool, idx) = spawn(1008, &mut world, 5);
        assert_eq!(pool.gore[idx].alpha, 0);
        assert_eq!(pool.gore[idx].time_left, GORE_TIME);
    }

    #[test]
    fn spin_and_wander_types_draw_their_ranges() {
        let mut world = FakeWorld::default();
        let (pool, idx) = spawn(910, &mut world, 9);
        let g = &pool.gore[idx];
        assert_eq!(g.frame.columns, 32);
        assert_eq!(g.frame.rows, 8);
        assert!(g.frame.current_row < 8 && g.frame_counter < 8);
        assert!((-0.5..0.5).contains(&g.velocity.x));
        assert!((0.0..std::f32::consts::PI * 2.0).contains(&g.velocity.y));

        let (pool, idx) = spawn(860, &mut world, 9);
        assert!((-1.5..1.5).contains(&pool.gore[idx].velocity.x));
        assert_eq!(pool.gore[idx].frame, GoreFrame::new(1, 1));
    }

    #[test]
    fn sheet_types_and_texture_dependent_branches() {
        let mut world = FakeWorld::default();
        let (pool, idx) = spawn(907, &mut world, 4);
        let g = &pool.gore[idx];
        assert!(g.sticky && g.frame.rows == 3 && g.frame.current_row < 3 && g.frame_counter < 5);
        assert_eq!(g.rotation, 0.0);

        // 825 (special 2): alpha 150, velocity copied, position from the texture, timer in [300, 601).
        let (pool, idx) = spawn(825, &mut world, 4);
        let g = &pool.gore[idx];
        assert_eq!((g.alpha, g.sticky), (150, false));
        assert_eq!(g.velocity, Vec2::new(1.0, 2.0));
        assert_eq!(g.position, Vec2::new(640.0 - 16.0, 480.0 - 26.0));
        assert!((300..601).contains(&g.time_left));

        // 411: position from the texture, kind +0/5/10/15, timer in [300, 1200).
        let (pool, idx) = spawn(411, &mut world, 4);
        let g = &pool.gore[idx];
        assert!((411..=441).contains(&g.kind) && (g.kind - 411) % 5 == 0);
        assert!(g.sticky && (300..1200).contains(&g.time_left));
        assert_eq!(g.position.x, 640.0 - 16.0);
        assert_eq!(g.position.y, 480.0 - 52.0);

        // Without a loaded texture the texture branches are skipped.
        world.tex = None;
        let (pool, idx) = spawn(825, &mut world, 4);
        assert_eq!(pool.gore[idx].alpha, 0);
        assert_eq!(pool.gore[idx].position, Vec2::new(640.0, 480.0));
    }

    #[test]
    fn outside_world_or_null_tile_deactivates() {
        let mut world = FakeWorld::default();
        let mut pool = GorePool::new(600);
        let mut rng = UnifiedRandom::new(2);
        let idx = new_gore(&mut pool, &GoreEnv::default(), &mut world, &mut rng, Vec2::new(-100.0, 0.0), Vec2::ZERO, 1, 1.0);
        assert_eq!(idx, 600);
        let mut world = FakeWorld { tile: None, ..FakeWorld::default() };
        let mut pool = GorePool::new(600);
        let idx = new_gore(&mut pool, &GoreEnv::default(), &mut world, &mut rng, Vec2::new(640.0, 480.0), Vec2::ZERO, 1, 1.0);
        assert_eq!(idx, 600);
    }

    #[test]
    fn same_seed_same_gore() {
        for kind in [1, 706, 910, 411, 1225, 825] {
            let (a, ia) = spawn(kind, &mut FakeWorld::default(), 77);
            let (b, ib) = spawn(kind, &mut FakeWorld::default(), 77);
            assert_eq!((ia, &a.gore[ia]), (ib, &b.gore[ib]));
        }
    }

    #[test]
    fn perfect_sets_exact_position_and_velocity() {
        let mut world = FakeWorld::default();
        let mut pool = GorePool::new(600);
        let mut rng = UnifiedRandom::new(8);
        let p = Vec2::new(100.25, 200.5);
        let v = Vec2::new(0.5, -0.25);
        let idx = new_gore_perfect(&mut pool, &GoreEnv::default(), &mut world, &mut rng, p, v, 1, 1.0);
        assert_eq!((pool.gore[idx].position, pool.gore[idx].velocity), (p, v));
        let idx = new_gore_direct(&mut pool, &GoreEnv::default(), &mut world, &mut rng, p, v, 1, 1.0);
        assert_ne!(pool.gore[idx].velocity, v, "NewGoreDirect keeps the random offsets");
    }

    #[test]
    fn width_height_and_frame_source() {
        let mut world = FakeWorld::default();
        let (pool, idx) = spawn(1, &mut world, 1);
        let g = &pool.gore[idx];
        assert_eq!((g.width(&world), g.height(&world)), (32.0, 52.0));
        let f = GoreFrame::new(2, 4);
        // 2 columns: width 64/2 - 2 padding; 4 rows: 80/4 - 2 padding
        assert_eq!(f.source_rect(64, 80), Rect { x: 0, y: 0, width: 30, height: 18 });
        world.tex = None;
        assert_eq!((g.width(&world), g.height(&world)), (1.0, 1.0));
    }

    #[test]
    fn get_alpha_branches() {
        let base = Gore { alpha: 50, kind: 16, ..Gore::default() };
        assert_eq!(get_alpha(&base, Color::new(9, 9, 9, 9)), Color::new(255, 255, 255, 0));
        let g = Gore { alpha: 50, kind: 570, ..Gore::default() };
        assert_eq!(get_alpha(&g, Color::new(9, 9, 9, 9)), Color::new(205, 205, 205, 102));
        let g = Gore { alpha: 0, kind: 1202, ..Gore::default() };
        assert_eq!(get_alpha(&g, Color::new(255, 255, 255, 255)).a, 20);
        let g = Gore { alpha: 0, kind: 1, ..Gore::default() };
        assert_eq!(get_alpha(&g, Color::new(200, 100, 50, 255)), Color::new(200, 100, 50, 255));
        let g = Gore { alpha: 255, kind: 1, ..Gore::default() };
        assert_eq!(get_alpha(&g, Color::new(200, 100, 50, 255)), Color::new(0, 0, 0, 0));
    }

    #[test]
    fn ambient_clouds_drift_and_fade() {
        let mut world = FakeWorld { wind: 2.0, ..FakeWorld::default() };
        // Open air (no ground under it): the floor cloud drifts with the wind and starts to fade (no solid tile).
        let mut g = Gore { active: true, kind: 1, time_left: 600, position: Vec2::new(0.0, 0.0), ..Gore::default() };
        update_ambient_floor_cloud(&mut g, &world);
        assert_eq!((g.velocity.x, g.alpha), (0.8, 1));
        assert_eq!(g.position, Vec2::new(0.8, 0.0));
        // Near the end of its life it fades out and deactivates.
        let mut g = Gore { active: true, kind: 1, time_left: 20, alpha: 254, ..Gore::default() };
        update_ambient_floor_cloud(&mut g, &world);
        assert!(!g.active && g.alpha == 255);
        // A null tile below deactivates it.
        world.tile = None;
        let mut g = Gore { active: true, kind: 1, time_left: 600, ..Gore::default() };
        update_ambient_floor_cloud(&mut g, &world);
        assert!(!g.active);

        // Airborne and fog clouds: their random fades end in deactivation within a bounded number of ticks.
        let world = FakeWorld::default();
        let mut rng = UnifiedRandom::new(21);
        let mut g = Gore { active: true, kind: 1, time_left: 40, alpha: 200, velocity: Vec2::new(1.0, 1.0), ..Gore::default() };
        for _ in 0..10_000 {
            if !g.active { break; }
            update_ambient_airborne_cloud(&mut g, &world, &mut rng);
        }
        assert!(!g.active);
        assert!((g.rotation - 1.0f32.atan2(1.0)).abs() < 1e-6);
        let mut g = Gore { active: true, kind: 1, time_left: 200, alpha: 200, ..Gore::default() };
        for _ in 0..10_000 {
            if !g.active { break; }
            update_fog_machine_cloud(&mut g, &world, &mut rng);
        }
        assert!(!g.active);
    }

    #[test]
    fn lightning_sparks_light_their_tile() {
        let mut world = FakeWorld::default();
        let mut rng = UnifiedRandom::new(4);
        // A new spark picks a row below 3 and lights the tile at its centre: the timer drops to 15, so the alpha is 0.
        let mut g = Gore { active: true, kind: 1225, time_left: 16, scale: 2.0, position: Vec2::new(160.0, 320.0), velocity: Vec2::new(1.0, 0.0), ..Gore::default() };
        update_lightning_bunny_sparks(&mut g, &mut world, &mut rng);
        assert!(g.frame.current_row < 3 && g.frame_counter == 1);
        assert_eq!(g.alpha, 0);
        // centre = (160 + 32*2/2, 320 + 52*2/2) = (192, 372) -> tile (12, 23)
        assert_eq!(world.lights.len(), 1);
        let (i, j, r, gg, b) = world.lights[0];
        assert_eq!((i, j), (12, 23));
        assert!((r - 2.0 * 0.4).abs() < 1e-6 && (gg - 2.0).abs() < 1e-6 && (b - 2.0).abs() < 1e-6);
        assert_eq!(g.position, Vec2::new(161.0, 320.0));
        // At timeLeft 0 it deactivates without lighting.
        let mut g = Gore { active: true, kind: 1225, time_left: 1, ..Gore::default() };
        update_lightning_bunny_sparks(&mut g, &mut world, &mut rng);
        assert!(!g.active && world.lights.len() == 1);
    }

    #[test]
    fn water_line_from_liquid_above_or_in_tile() {
        let world = FakeWorld { tile: Some(TileFlags { liquid: 160, ..TileFlags::default() }), ..FakeWorld::default() };
        let g = Gore { position: Vec2::new(0.0, 100.0), kind: 1, scale: 1.0, ..Gore::default() };
        // liquid above (y-1): result = y*16 - 160/16 = 160 - 10
        assert_eq!(chum_floating_chunk_get_water_line(&g, &world, 5, 10), 150.0);
        let dry = FakeWorld::default();
        // no liquid: position.Y + Height (the height of the 32x52 texture at scale 1)
        assert_eq!(chum_floating_chunk_get_water_line(&g, &dry, 5, 10), 100.0 + 52.0);
    }

    #[test]
    fn tables_and_solid_tile() {
        assert_eq!(special_ai(1007), 3);
        assert_eq!(special_ai(1225), 7);
        assert_eq!(special_ai(1), 0);
        assert_eq!(disappear_speed(1008), 10);
        assert_eq!(disappear_speed(1024), 7);
        assert_eq!(disappear_speed(1), 1);
        assert!(is_drip(1383) && !is_drip(1));
        assert!(solid_tile(None));
        assert!(!solid_tile(Some(TileFlags::default())));
        assert!(solid_tile(Some(TileFlags { active: true, solid: true, ..TileFlags::default() })));
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;
    use crate::dust::{NpcView, PlayerView, ProjectileView};

    /// The dust side for the update tests: a dust pool of vanilla's size and an env with the default screen.
    fn dust_env() -> DustEnv {
        DustEnv {
            game_menu: false,
            game_paused: false,
            generating_world: false,
            server: false,
            screen_position: Vec2::new(0.0, 0.0),
            screen_width: 1920,
            screen_height: 1080,
            max_dust_to_draw: 6000,
            child_safety_enabled: false,
            sandstorm_visuals: false,
        }
    }

    /// `update_gore_slot` with a fresh dust pool (the tests here do not read dust).
    fn tick(pool: &mut GorePool, i: usize, env: &GoreEnv, world: &mut impl GoreWorld, rng: &mut UnifiedRandom) {
        let mut dust = DustPool::new(6000);
        update_gore_slot(pool, &mut dust, &dust_env(), i, env, world, rng);
    }

    /// Ground at tile row 100 (surface 1608 px), every tile active and solid-less, one gore texture, wind 0.
    struct World;

    impl DustWorld for World {
        fn max_tiles_x(&self) -> i32 { 4200 }
        fn max_tiles_y(&self) -> i32 { 1200 }
        fn tile(&self, _x: i32, _y: i32) -> Option<TileFlags> { Some(TileFlags { active: true, ..TileFlags::default() }) }
        fn light_color(&self, _x: i32, _y: i32) -> Color { Color::default() }
        fn my_player(&self) -> usize { 0 }
        fn player(&self, _i: usize) -> PlayerView { PlayerView::default() }
        fn projectile(&self, _i: usize) -> ProjectileView { ProjectileView::default() }
        fn npc(&self, _i: usize) -> NpcView { NpcView::default() }
        fn add_light(&mut self, _i: i32, _j: i32, _r: f32, _g: f32, _b: f32) {}
        fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {}
    }

    impl GoreWorld for World {
        fn gore_texture_size(&self, _kind: i32) -> Option<(i32, i32)> { Some((32, 52)) }
        fn wind_for_visuals(&self) -> f32 { 0.0 }
        fn world_surface(&self) -> f64 { 100.0 }
        fn time_for_visual_effects(&self) -> f64 { 0.0 }
        fn tile_collision(&self, _p: Vec2, v: Vec2, _w: i32, _h: i32, _ft: bool, _f2: bool, _g: i32) -> Vec2 { v }
        fn slope_collision(&self, p: Vec2, v: Vec2, _w: i32, _h: i32, _g: f32, _f: bool) -> (Vec2, Vec2) { (p, v) }
        fn play_sound(&mut self, _sound: i32, _x: i32, _y: i32, _style: i32) {}
        fn queue_ripple(&mut self, _position: Vec2) {}
        fn shimmer_base_color(&self, _x: i32, _y: i32) -> [f32; 4] { [1.0, 1.0, 1.0, 1.0] }
    }

    fn one(kind: i32, edit: impl FnOnce(&mut Gore)) -> GorePool {
        let mut pool = GorePool::new(4);
        let g = &mut pool.gore[0];
        g.active = true;
        g.kind = kind;
        g.position = Vec2::new(640.0, 500.0);
        g.scale = 1.0;
        edit(g);
        pool
    }

    #[test]
    fn inactive_or_server_does_nothing() {
        let mut pool = one(570, |g| g.active = false);
        let before = pool.gore[0].clone();
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        assert_eq!(pool.gore[0], before);
        let mut pool = one(570, |_| {});
        let env = GoreEnv { server: true, ..GoreEnv::default() };
        tick(&mut pool, 0, &env, &mut World, &mut UnifiedRandom::new(1));
        assert_eq!(pool.gore[0].scale, 1.0);
    }

    #[test]
    fn sticky_speed_is_clamped_to_32() {
        let mut pool = one(1, |g| g.velocity = Vec2::new(60.0, 0.0));
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        // Clamped to 32 first; then the chain's generic fall adds 0.2 to Y (Gore.cs 765-767), as vanilla does.
        assert_eq!(pool.gore[0].velocity, Vec2::new(32.0, 0.2));
    }

    #[test]
    fn sheet_gore_570_shrinks_and_stops_sticking() {
        let mut pool = one(570, |g| g.velocity = Vec2::new(2.0, 0.0));
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        assert!((g.scale - 0.999).abs() < 1e-6);
        assert!(!g.sticky);
        assert!((g.rotation - 0.2).abs() < 1e-6);
    }

    #[test]
    fn drip_alpha_by_depth_and_frame_step() {
        // Above the surface (y 1600 < 1608 is above the line): alpha 0 for a drip below? y 1700 is below: alpha 100.
        let mut pool = one(706, |g| {
            g.position.y = 1700.0;
            g.frame.current_row = 6;
            g.frame_counter = 10;
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        assert_eq!(g.alpha, 100);
        assert_eq!(g.frame.current_row, 7);
        assert_eq!(g.frame_counter, 0);
        assert!(!g.active); // frame 6 -> 7 switches it off (Gore.cs 438-441)
    }

    #[test]
    fn drip_last_frame_deactivates_and_zeroes_velocity() {
        let mut pool = one(706, |g| {
            g.position.y = 500.0;
            g.frame.current_row = 14;
            g.frame_counter = 20;
            g.velocity = Vec2::new(3.0, 3.0);
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        assert_eq!(g.alpha, 0);
        assert_eq!(g.frame.current_row, 15);
        assert!(!g.active);
        assert_eq!(g.velocity, Vec2::ZERO);
    }

    #[test]
    fn drip_frame_five_spawns_a_splash_at_row_nine() {
        let mut pool = one(706, |g| {
            g.position.y = 500.0;
            g.frame.current_row = 4;
            g.frame_counter = 200;
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(7));
        assert_eq!(pool.gore[0].frame.current_row, 5);
        let spawned = (1..4).find(|&i| pool.gore[i].active).expect("a splash spawned");
        assert_eq!(pool.gore[spawned].kind, 706);
        assert_eq!(pool.gore[spawned].frame.current_row, 9);
        assert_eq!(pool.gore[spawned].velocity, Vec2::ZERO);
    }

    #[test]
    fn smoke_and_sparks_shrink_and_fade_out() {
        let mut pool = one(11, |g| g.velocity = Vec2::new(1.0, 1.0));
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        assert!((g.scale - 0.993).abs() < 1e-6);
        assert!((g.velocity.x - 0.98).abs() < 1e-6);
        let mut pool = one(16, |g| g.scale = 0.105);
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        assert_eq!(pool.gore[0].scale, 0.1);
        assert_eq!(pool.gore[0].alpha, 255);
    }

    #[test]
    fn bubble_1201_picks_a_frame_and_falls_in_air() {
        let mut pool = one(1201, |g| g.velocity = Vec2::new(0.0, 0.0));
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(3));
        let g = &pool.gore[0];
        assert_eq!(g.frame_counter, 1);
        assert!(g.frame.current_row < 4);
        assert!((g.velocity.y - 0.2).abs() < 1e-6);
        assert!((g.scale - 0.998).abs() < 1e-6);
    }

    /// Every tile is water `liquid` deep (and active, so the chunk reads see a solid world).
    struct Water(u8);

    impl DustWorld for Water {
        fn max_tiles_x(&self) -> i32 { 4200 }
        fn max_tiles_y(&self) -> i32 { 1200 }
        fn tile(&self, _x: i32, _y: i32) -> Option<TileFlags> { Some(TileFlags { active: true, liquid: self.0, ..TileFlags::default() }) }
        fn light_color(&self, _x: i32, _y: i32) -> Color { Color::default() }
        fn my_player(&self) -> usize { 0 }
        fn player(&self, _i: usize) -> PlayerView { PlayerView::default() }
        fn projectile(&self, _i: usize) -> ProjectileView { ProjectileView::default() }
        fn npc(&self, _i: usize) -> NpcView { NpcView::default() }
        fn add_light(&mut self, _i: i32, _j: i32, _r: f32, _g: f32, _b: f32) {}
        fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {}
    }

    impl GoreWorld for Water {
        fn gore_texture_size(&self, _kind: i32) -> Option<(i32, i32)> { Some((32, 52)) }
        fn wind_for_visuals(&self) -> f32 { 0.0 }
        fn world_surface(&self) -> f64 { 100.0 }
        fn time_for_visual_effects(&self) -> f64 { 0.0 }
        fn tile_collision(&self, _p: Vec2, v: Vec2, _w: i32, _h: i32, _ft: bool, _f2: bool, _g: i32) -> Vec2 { v }
        fn slope_collision(&self, p: Vec2, v: Vec2, _w: i32, _h: i32, _g: f32, _f: bool) -> (Vec2, Vec2) { (p, v) }
        fn play_sound(&mut self, _sound: i32, _x: i32, _y: i32, _style: i32) {}
        fn queue_ripple(&mut self, _position: Vec2) {}
        fn shimmer_base_color(&self, _x: i32, _y: i32) -> [f32; 4] { [1.0, 1.0, 1.0, 1.0] }
    }

    #[test]
    fn bubble_1208_in_air_falls_to_the_cap() {
        let mut pool = one(1208, |g| g.velocity = Vec2::new(1.0, 0.0));
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(5));
        let g = &pool.gore[0];
        // velocity.Y == 0: X *= 0.95, then *= 0.98; Y += 0.3.
        assert!((g.velocity.x - 0.95 * 0.98).abs() < 1e-6);
        assert!((g.velocity.y - 0.3).abs() < 1e-6);
        assert!((g.scale - (1.0 - 0.0005)).abs() < 1e-6);
        let mut pool = one(1208, |g| g.velocity = Vec2::new(0.0, 20.0));
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(5));
        assert_eq!(pool.gore[0].velocity.y, 15.9);
        assert!(pool.gore[0].frame.current_row < 4);
    }

    #[test]
    fn bubble_1208_in_water_moves_to_the_water_line_and_sheds_bubbles() {
        // Liquid 160 in every tile: the water line of the tile is (y + 1) * 16 - 160 / 16 = y * 16 + 6 (see the
        // chunk helper); the bubble at y = 500 is below that line, so it is pushed up at most 0.1 per tick.
        let mut pool = one(1208, |g| g.velocity = Vec2::new(0.0, 1.0));
        tick(&mut pool, 0, &GoreEnv::default(), &mut Water(160), &mut UnifiedRandom::new(9));
        let g = &pool.gore[0];
        assert!(g.velocity.y.is_finite());
        assert!(g.velocity.y <= 0.5 + 1e-6);
        // Deterministic: the same seed gives the same gore.
        let mut again = one(1208, |g| g.velocity = Vec2::new(0.0, 1.0));
        tick(&mut again, 0, &GoreEnv::default(), &mut Water(160), &mut UnifiedRandom::new(9));
        assert_eq!(again.gore[0], pool.gore[0]);
    }

    #[test]
    fn bubble_1208_sheds_1201_bubbles_only_in_water() {
        // In water the chance is 1 in 270 per tick: over many ticks some bubble spawns; in air none does (the spawn
        // is inside the liquid branch, so the air branch draws no spawn random).
        let mut pool = GorePool::new(16);
        pool.gore[0].active = true;
        pool.gore[0].kind = 1208;
        pool.gore[0].position = Vec2::new(640.0, 500.0);
        pool.gore[0].scale = 1.0;
        let mut rng = UnifiedRandom::new(11);
        let mut bubbles = 0;
        for _ in 0..3000 {
            tick(&mut pool, 0, &GoreEnv::default(), &mut Water(160), &mut rng);
            bubbles = pool.gore.iter().filter(|g| g.active && g.kind == 1201).count().max(bubbles);
            // The water line is at the top of every tile here, so the bubble rises out of the world otherwise
            // (the position now moves, Gore.cs 1116-1127): hold it at the start, as the alpha and scale are held.
            pool.gore[0].position = Vec2::new(640.0, 500.0);
            pool.gore[0].alpha = 0;
            pool.gore[0].scale = 1.0;
        }
        assert!(bubbles >= 1);
        let mut air = GorePool::new(16);
        air.gore[0].active = true;
        air.gore[0].kind = 1208;
        air.gore[0].position = Vec2::new(640.0, 500.0);
        air.gore[0].scale = 1.0;
        let mut rng = UnifiedRandom::new(11);
        for _ in 0..3000 {
            tick(&mut air, 0, &GoreEnv::default(), &mut World, &mut rng);
            air.gore[0].scale = 1.0;
        }
        assert!(air.gore.iter().all(|g| g.kind != 1201 || !g.active));
    }

    #[test]
    fn alpha_grows_by_five_and_velocity_decays_for_331() {
        let mut pool = one(331, |g| {
            g.alpha = 10;
            g.velocity = Vec2::new(2.0, 4.0);
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        assert_eq!(g.alpha, 15);
        assert!((g.velocity.y - 3.8).abs() < 1e-5);
        assert!((g.velocity.x - 1.9).abs() < 1e-5);
        assert!((g.rotation - 0.19).abs() < 1e-5);
    }

    #[test]
    fn sheet_gore_special_3_advances_its_row_band_and_wraps() {
        // 910 is SpecialAI 3. Frame counter 7 -> 8 with falling speed: reset, row 1 (band 0 holds rows 0-3).
        let mut pool = one(910, |g| {
            g.frame_counter = 7;
            g.velocity = Vec2::new(0.0, 0.5);
            g.frame = GoreFrame::new(1, 8);
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        assert_eq!((g.frame_counter, g.frame.current_row), (0, 1));
        // Row 3 steps to 4 which is past the band (4 + 0 * 4 = 4): back to the band's first row, 0.
        let mut pool = one(910, |g| {
            g.frame_counter = 7;
            g.velocity = Vec2::new(0.0, 0.5);
            g.frame = GoreFrame::new(1, 8);
            g.frame.current_row = 3;
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        assert_eq!(pool.gore[0].frame.current_row, 0);
        // A still gore only counts: the counter grows, the row stays.
        let mut pool = one(910, |g| {
            g.frame_counter = 7;
            g.velocity = Vec2::new(0.0, 0.1);
            g.frame = GoreFrame::new(1, 8);
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        assert_eq!((pool.gore[0].frame_counter, pool.gore[0].frame.current_row), (8, 0));
    }

    #[test]
    fn rising_smoke_907_climbs_and_cycles_its_rows() {
        // Vanilla draws NextFloat only when the falling speed is in (0, 0.001); the port draws the same way.
        let mut pool = one(907, |g| {
            g.velocity = Vec2::new(1.0, 0.0005);
            g.scale = 0.5;
            g.frame_counter = 7;
            g.frame.current_row = 2;
            g.frame = GoreFrame::new(1, 3);
            g.frame.current_row = 2;
            g.rotation = 1.0;
        });
        let mut expect = UnifiedRandom::new(1);
        let mut vy = -0.5 + expect.next_float() * -3.0;
        if vy > -1.0 {
            vy -= 0.1;
        }
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        assert_eq!(g.rotation, 0.0);
        assert!((g.velocity.x - 0.98).abs() < 1e-6);
        assert_eq!(g.velocity.y, vy);
        assert!((g.scale - 0.6).abs() < 1e-6);
        assert_eq!((g.frame_counter, g.frame.current_row), (0, 0));
    }

    #[test]
    fn still_gores_580_to_582_stop_turning() {
        let mut pool = one(581, |g| {
            g.velocity = Vec2::new(2.0, 0.0);
            g.rotation = 3.0;
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        assert_eq!(pool.gore[0].rotation, 0.0);
        assert!((pool.gore[0].velocity.x - 1.9).abs() < 1e-6);
    }

    #[test]
    fn gore_1218_caps_time_decays_speed_and_falls() {
        let mut pool = one(1218, |g| {
            g.time_left = 30;
            g.velocity = Vec2::new(1.0, 0.0);
            g.alpha = 255; // no dust draw: the spawn needs alpha < 100
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut World, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        // The 1218 arm caps the time at 8; the sticky arm (Gore.cs 960-1000) then takes one step off it.
        assert_eq!(g.time_left, 7);
        assert_eq!(g.velocity, Vec2::new(0.95, 0.2));
        assert_eq!(g.rotation, 0.0);
    }

    #[test]
    fn gore_1218_drops_a_dust_while_faint_and_moving() {
        // Some seed draws Next(5) == 0 on the first draw; find it, then check the dust the arm made.
        for seed in 0..200 {
            let mut pool = one(1218, |g| {
                g.alpha = 0;
                g.velocity = Vec2::new(1.0, 0.0);
            });
            let mut dust = DustPool::new(6000);
            let mut rng = UnifiedRandom::new(seed);
            update_gore_slot(&mut pool, &mut dust, &dust_env(), 0, &GoreEnv::default(), &mut World, &mut rng);
            if dust.dust[..6000].iter().any(|d| d.alpha == 255 && d.scale == 0.8) {
                let d = dust.dust.iter().find(|d| d.alpha == 255 && d.scale == 0.8).unwrap();
                assert_eq!(d.velocity, Vec2::ZERO);
                return;
            }
        }
        panic!("no seed in 0..200 drew the dust");
    }

    /// A world for the 929-1155 arm: one tile everywhere (`tile`), a shimmer colour, a slope shift, and recorders for
    /// the light, the sound and the ripple.
    #[derive(Default)]
    struct Rec {
        tile: Option<TileFlags>,
        shimmer: [f32; 4],
        slope_shift: Vec2,
        lights: Vec<(i32, i32, f32, f32, f32)>,
        sounds: Vec<(i32, i32, i32, i32)>,
        ripples: Vec<Vec2>,
    }

    impl DustWorld for Rec {
        fn max_tiles_x(&self) -> i32 { 4200 }
        fn max_tiles_y(&self) -> i32 { 1200 }
        fn tile(&self, _x: i32, _y: i32) -> Option<TileFlags> { self.tile }
        fn light_color(&self, _x: i32, _y: i32) -> Color { Color::default() }
        fn my_player(&self) -> usize { 0 }
        fn player(&self, _i: usize) -> PlayerView { PlayerView::default() }
        fn projectile(&self, _i: usize) -> ProjectileView { ProjectileView::default() }
        fn npc(&self, _i: usize) -> NpcView { NpcView::default() }
        fn add_light(&mut self, i: i32, j: i32, r: f32, g: f32, b: f32) { self.lights.push((i, j, r, g, b)); }
        fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {}
    }

    impl GoreWorld for Rec {
        fn gore_texture_size(&self, _kind: i32) -> Option<(i32, i32)> { Some((32, 52)) }
        fn wind_for_visuals(&self) -> f32 { 0.0 }
        fn world_surface(&self) -> f64 { 100.0 }
        fn time_for_visual_effects(&self) -> f64 { 0.0 }
        fn tile_collision(&self, _p: Vec2, v: Vec2, _w: i32, _h: i32, _ft: bool, _f2: bool, _g: i32) -> Vec2 { v }
        fn slope_collision(&self, p: Vec2, v: Vec2, _w: i32, _h: i32, _g: f32, _f: bool) -> (Vec2, Vec2) { (p + self.slope_shift, v) }
        fn play_sound(&mut self, sound: i32, x: i32, y: i32, style: i32) { self.sounds.push((sound, x, y, style)); }
        fn queue_ripple(&mut self, position: Vec2) { self.ripples.push(position); }
        fn shimmer_base_color(&self, _x: i32, _y: i32) -> [f32; 4] { self.shimmer }
    }

    fn rec_with(tile: TileFlags) -> Rec {
        Rec { tile: Some(tile), shimmer: [0.2, 0.4, 0.6, 1.0], ..Rec::default() }
    }

    #[test]
    fn sticky_gore_fades_once_its_timer_is_out_and_dies_at_full_alpha() {
        let mut pool = one(1, |g| {
            g.time_left = 0;
            g.alpha = 254;
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut rec_with(TileFlags { active: true, ..TileFlags::default() }), &mut UnifiedRandom::new(1));
        assert_eq!(pool.gore[0].alpha, 255);
        assert!(!pool.gore[0].active);
    }

    #[test]
    fn slope_collision_moves_the_907_smoke_before_its_step() {
        let mut world = rec_with(TileFlags::default());
        world.slope_shift = Vec2::new(5.0, -3.0);
        let mut pool = one(907, |_| {});
        tick(&mut pool, 0, &GoreEnv::default(), &mut world, &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        // The shift lands first; the velocity (-0.1 in Y, 0 in X) is the step after it.
        assert!((g.position.x - 645.0).abs() < 1e-6);
        assert!((g.position.y - 496.9).abs() < 1e-4);
    }

    #[test]
    fn gore_light_sits_at_the_texture_centre_in_tile_units() {
        // Kind 16 (Gore.cs 546-556) shrinks the scale by 0.01 before the light: (640 + 32 * s / 2) / 16 = 41.
        let mut pool = one(16, |g| g.light = 1.0);
        let mut world = rec_with(TileFlags::default());
        tick(&mut pool, 0, &GoreEnv::default(), &mut world, &mut UnifiedRandom::new(1));
        // The light reads the position after the step (Gore.cs 1128-1155 follows the step).
        let (px, py) = (pool.gore[0].position.x, pool.gore[0].position.y);
        let s = pool.gore[0].scale;
        let (x, y, r, gr, b) = world.lights[0];
        assert_eq!(x, ((px + 32.0 * s / 2.0) / 16.0) as i32);
        assert_eq!(y, ((py + 52.0 * s / 2.0) / 16.0) as i32);
        // Kind 16 is tinted: green 0.8 and blue 0.3 of the light times the scale.
        assert!((r - s).abs() < 1e-6);
        assert!((gr - s * 0.8).abs() < 1e-6);
        assert!((b - s * 0.3).abs() < 1e-6);
    }

    #[test]
    fn drip_in_liquid_plays_the_splash_and_queues_the_ripple() {
        // Kind 1383 (shimmer drip) in liquid 160: the tile collision leaves the velocity, the wet collision hits, so
        // the splash plays with style 2 and the ripple is queued at the centre; the drip then sits on the water line
        // (num35 * 16 - liquid / 16 = 30 * 16 - 10 = 470, from y 480) with no velocity.
        let mut pool = one(1383, |g| g.position = Vec2::new(640.0, 480.0));
        let mut world = rec_with(TileFlags { active: true, liquid: 160, ..TileFlags::default() });
        tick(&mut pool, 0, &GoreEnv::default(), &mut world, &mut UnifiedRandom::new(3));
        assert_eq!(world.sounds, vec![(39, 648, 488, 2)]);
        assert_eq!(world.ripples, vec![Vec2::new(648.0, 488.0)]);
        assert_eq!(pool.gore[0].frame.current_row, 10);
        assert!((pool.gore[0].position.y - 470.0).abs() < 1e-6);
    }

    #[test]
    fn shimmer_drip_light_uses_the_shimmer_colour_scaled_by_its_row() {
        let mut pool = one(1383, |g| g.position = Vec2::new(640.0, 480.0));
        let mut world = rec_with(TileFlags::default());
        tick(&mut pool, 0, &GoreEnv::default(), &mut world, &mut UnifiedRandom::new(4));
        // Row 0 of 1383: factor 0.1 times 0.7 of the shimmer base colour; the light is at (648, 488) / 16.
        let (x, y, r, g, b) = world.lights[0];
        assert_eq!((x, y), (40, 30));
        assert!((r - 0.2 * 0.7 * 0.1).abs() < 1e-6);
        assert!((g - 0.4 * 0.7 * 0.1).abs() < 1e-6);
        assert!((b - 0.6 * 0.7 * 0.1).abs() < 1e-6);
    }

    #[test]
    fn drip_frame_factor_table() {
        assert_eq!(drip_frame_factor(0), 0.1);
        assert_eq!(drip_frame_factor(10), 0.5);
        assert_eq!(drip_frame_factor(14), 0.1);
        assert_eq!(drip_frame_factor(15), 0.0);
    }

    #[test]
    fn leaf_falling_drifts_by_its_unit_y_and_turns() {
        // Kind 910 (SpecialAI 3), velocity 0: Y gains pi / 180, the step is (-sin, cos) of it (the wind is 0), and the
        // rotation is its angle plus pi / 2.
        let mut pool = one(910, |_| {});
        let mut world = rec_with(TileFlags::default());
        tick(&mut pool, 0, &GoreEnv::default(), &mut world, &mut UnifiedRandom::new(1));
        let a = std::f32::consts::PI / 180.0;
        let g = &pool.gore[0];
        assert!((g.velocity.y - a).abs() < 1e-7);
        assert!((g.position.x - (640.0 - a.sin())).abs() < 1e-4);
        assert!((g.position.y - (500.0 + a.cos())).abs() < 1e-4);
        let r = (a.cos()).atan2(-a.sin()) + std::f32::consts::PI / 2.0;
        assert!((g.rotation - r).abs() < 1e-4);
    }

    #[test]
    fn leaf_rising_out_of_the_air_falls_and_fades() {
        // Kind 910 with velocity.Y < 0 in air: the drop speed 0.1, the timer is out so the fade takes its step (1), and
        // the sideways speed decays to zero (no liquid, so no wind).
        let mut pool = one(910, |g| {
            g.velocity = Vec2::new(2.0, -1.0);
            g.time_left = 0;
        });
        tick(&mut pool, 0, &GoreEnv::default(), &mut rec_with(TileFlags::default()), &mut UnifiedRandom::new(1));
        let g = &pool.gore[0];
        assert_eq!(g.velocity.y, 0.1);
        assert_eq!(g.velocity.x, 0.0);
        assert_eq!(g.alpha, 21);
        assert_eq!(g.position, Vec2::new(640.0, 500.0));
    }

    #[test]
    fn leaf_in_lava_dies_and_throws_five_dust() {
        let mut dust = DustPool::new(6000);
        let mut pool = one(910, |g| {
            g.velocity = Vec2::new(0.0, -1.0);
            g.position = Vec2::new(640.0, 480.0);
        });
        let mut world = rec_with(TileFlags { active: true, liquid: 100, lava: true, ..TileFlags::default() });
        let before = dust.dust.iter().filter(|d| d.active).count();
        update_gore_slot(&mut pool, &mut dust, &dust_env(), 0, &GoreEnv::default(), &mut world, &mut UnifiedRandom::new(2));
        assert!(!pool.gore[0].active);
        assert_eq!(dust.dust.iter().filter(|d| d.active).count(), before + 5);
    }

    #[test]
    fn sail_falling_steps_by_its_double_unit_vector() {
        // Kind 860 (SpecialAI 1), velocity 0: Y gains pi / 60; the step is 2 * (2 sin, 3 |cos|) of it times 2 (the
        // 2 and the 2 of vanilla's `*= 2f`), and the timer takes one step.
        let mut pool = one(860, |_| {});
        let mut world = rec_with(TileFlags::default());
        tick(&mut pool, 0, &GoreEnv::default(), &mut world, &mut UnifiedRandom::new(1));
        let a = std::f32::consts::PI / 60.0;
        let g = &pool.gore[0];
        assert!((g.velocity.y - a).abs() < 1e-7);
        assert!((g.position.x - (640.0 - a.sin() * 4.0)).abs() < 1e-3);
        assert!((g.position.y - (500.0 + a.cos().abs() * 6.0)).abs() < 1e-3);
        assert_eq!(g.time_left, GORE_TIME - 1);
    }

    #[test]
    fn update_gores_walks_every_slot_in_order_and_not_on_a_server() {
        let mut pool = GorePool::new(600);
        for i in [0usize, 5, 599] {
            pool.gore[i].active = true;
            pool.gore[i].kind = 1;
            pool.gore[i].position = Vec2::new(640.0, 480.0);
            pool.gore[i].scale = 1.0;
        }
        let mut dust = DustPool::new(6000);
        let mut world = rec_with(TileFlags::default());
        update_gores(&mut pool, &mut dust, &dust_env(), &GoreEnv::default(), &mut world, &mut UnifiedRandom::new(1));
        for i in [0usize, 5, 599] {
            assert!(pool.gore[i].position.y > 480.0, "slot {i} did not move");
        }
        assert_eq!(pool.gore[1].position, Vec2::ZERO);
        let before = pool.clone();
        let server = GoreEnv { server: true, ..GoreEnv::default() };
        update_gores(&mut pool, &mut dust, &dust_env(), &server, &mut world, &mut UnifiedRandom::new(1));
        assert_eq!(pool.gore, before.gore);
    }
}

#[cfg(test)]
mod shimmer_base_colour_tests {
    use super::*;

    #[test]
    fn origin_at_time_zero_is_the_tenth_lerp() {
        // Wave 0 at the origin, so the amount is 0.1: a + (b - a) * 0.1 per component.
        let c = shimmer_base_color(0.0, 0.0, 0.0);
        let expect = [0.647_058_8f32 + (0.803_921_6 - 0.647_058_8) * 0.1, 0.509_803_9 + (0.803_921_6 - 0.509_803_9) * 0.1, 0.933_333_3 + (1.0 - 0.933_333_3) * 0.1, 1.0];
        for i in 0..4 {
            assert!((c[i] - expect[i]).abs() < 1e-6, "component {i}: {} vs {}", c[i], expect[i]);
        }
        assert_eq!(c[3], 1.0);
    }

    #[test]
    fn wave_is_bounded_and_the_colour_stays_between_the_end_colours() {
        for x in -20..20 {
            for y in -20..20 {
                for time in [0.0, 17.5, 360.0, 1234.25] {
                    let c = shimmer_base_color(x as f32, y as f32, time);
                    // amount in [-0.3, 0.5]: the colour may leave the segment by 0.3 of its span, never more.
                    for i in 0..3 {
                        let (a, b) = ([0.647_058_8f32, 0.509_803_9, 0.933_333_3][i], [0.803_921_6f32, 0.803_921_6, 1.0][i]);
                        let (lo, hi) = (a.min(b) - 0.3 * (a - b).abs(), a.max(b) + 0.3 * (a - b).abs());
                        assert!(c[i] >= lo - 1e-6 && c[i] <= hi + 1e-6, "({x},{y},{time}) component {i} = {}", c[i]);
                    }
                }
            }
        }
    }

    #[test]
    fn the_world_hook_defaults_to_the_port_at_its_time() {
        struct Timed;
        impl DustWorld for Timed {
            fn max_tiles_x(&self) -> i32 { 4200 }
            fn max_tiles_y(&self) -> i32 { 1200 }
            fn tile(&self, _x: i32, _y: i32) -> Option<TileFlags> { None }
            fn light_color(&self, _x: i32, _y: i32) -> Color { Color::default() }
            fn my_player(&self) -> usize { 0 }
            fn player(&self, _i: usize) -> PlayerView { PlayerView::default() }
            fn projectile(&self, _i: usize) -> crate::dust::ProjectileView { crate::dust::ProjectileView::default() }
            fn npc(&self, _i: usize) -> crate::dust::NpcView { crate::dust::NpcView::default() }
            fn add_light(&mut self, _i: i32, _j: i32, _r: f32, _g: f32, _b: f32) {}
            fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {}
        }
        impl GoreWorld for Timed {
            fn gore_texture_size(&self, _kind: i32) -> Option<(i32, i32)> { None }
            fn wind_for_visuals(&self) -> f32 { 0.0 }
            fn world_surface(&self) -> f64 { 100.0 }
            fn time_for_visual_effects(&self) -> f64 { 90.0 }
            fn tile_collision(&self, _p: Vec2, v: Vec2, _w: i32, _h: i32, _ft: bool, _f2: bool, _g: i32) -> Vec2 { v }
            fn slope_collision(&self, p: Vec2, v: Vec2, _w: i32, _h: i32, _g: f32, _f: bool) -> (Vec2, Vec2) { (p, v) }
            fn play_sound(&mut self, _sound: i32, _x: i32, _y: i32, _style: i32) {}
            fn queue_ripple(&mut self, _position: Vec2) {}
        }
        let w = Timed;
        assert_eq!(w.shimmer_base_color(7, -3), shimmer_base_color(7.0, -3.0, 90.0));
        // The time moves the wave: a different time gives a different colour at the same tile.
        assert_ne!(w.shimmer_base_color(7, -3), shimmer_base_color(7.0, -3.0, 0.0));
    }
}
