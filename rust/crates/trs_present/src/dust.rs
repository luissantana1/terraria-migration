//! Dust (`plans/69-entities-dust-backgrounds-shaders.md`, step 7b part 1): the record, the pool, `NewDust` and
//! `UpdateDust` as ported from vanilla `Terraria/Dust.cs` (pristine, read only).
//!
//! Inputs that vanilla reads from globals come in as values: the tile grid, the light map and the entities through
//! [`DustWorld`]; the scalar frame state (screen, pause, max dust to draw) through [`DustEnv`]; the random draws from
//! an injected [`UnifiedRandom`] (the presentation stream in production, VALIDATION_RULES.md).
//!
//! `UpdateDust` is ported in full ([`update_dust`]); the one path not ported is `ChildSafety` (vanilla's default is
//! `Disabled = true`, so the path is off, and [`new_dust`] and [`update_dust`] refuse to run with it on).

use trs_world::rng::UnifiedRandom;

/// `Microsoft.Xna.Framework.Vector2` in single precision (the same operations as the C# code).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };
    pub const ONE: Vec2 = Vec2 { x: 1.0, y: 1.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// `Vector2.Length()`: `(float)Math.Sqrt(X*X + Y*Y)`.
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    /// `Vector2.Normalize()` (XNA/FNA): `1f / (float)Math.Sqrt(X*X + Y*Y)`, then each component is multiplied by it. A
    /// zero vector gives NaN, as in the C# code.
    pub fn normalize(&mut self) {
        let factor = 1f32 / (self.x * self.x + self.y * self.y).sqrt();
        self.x *= factor;
        self.y *= factor;
    }
}

impl std::ops::Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}

impl std::ops::Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}

impl std::ops::Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}

impl std::ops::Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

impl std::ops::Mul for Vec2 {
    type Output = Vec2;
    fn mul(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x * o.x, self.y * o.y)
    }
}

/// XNA divides by multiplying with the inverse.
impl std::ops::Div<f32> for Vec2 {
    type Output = Vec2;
    fn div(self, s: f32) -> Vec2 {
        self * (1.0 / s)
    }
}

impl std::ops::AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        self.x += o.x;
        self.y += o.y;
    }
}

impl std::ops::SubAssign for Vec2 {
    fn sub_assign(&mut self, o: Vec2) {
        self.x -= o.x;
        self.y -= o.y;
    }
}

impl std::ops::MulAssign<f32> for Vec2 {
    fn mul_assign(&mut self, s: f32) {
        self.x *= s;
        self.y *= s;
    }
}

impl std::ops::DivAssign<f32> for Vec2 {
    fn div_assign(&mut self, s: f32) {
        self.x /= s;
        self.y /= s;
    }
}

/// `Microsoft.Xna.Framework.Color` (RGBA bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// `Color.Transparent` is (0, 0, 0, 0) in XNA/FNA.
    pub const TRANSPARENT: Color = Color { r: 0, g: 0, b: 0, a: 0 };

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

impl std::ops::Mul<f32> for Color {
    type Output = Color;
    fn mul(self, s: f32) -> Color {
        crate::dust_draw::mul(self, s)
    }
}

/// `Microsoft.Xna.Framework.Rectangle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// `Rectangle.Intersects`: strict overlap on both axes.
    pub fn intersects(&self, o: &Rect) -> bool {
        o.x < self.x + self.width && self.x < o.x + o.width && o.y < self.y + self.height && self.y < o.y + o.height
    }
}

/// `Dust.customData`: vanilla stores any object here and the update tests its type (`is Player`, `is Projectile`,
/// `is NPC`, `is Vector2`, `is float`, `is int`). Entities are referenced by their index in the entity array.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum CustomData {
    #[default]
    None,
    Player(usize),
    Projectile(usize),
    Npc(usize),
    Vector2(Vec2),
    Float(f32),
    Int(i32),
    /// `Color` (type 226 reads it for its light).
    Color(Color),
    /// Any other object: no vanilla update reads it.
    Other,
}

/// The extension slot (`PLATFORM_ARCHITECTURE.md` §10, rule 5). Vanilla never reads it; zero by default, copied by
/// clone. A mod's per-dust data goes here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DustExt {
    pub slots: [i64; 4],
}

/// `Dust`: every field vanilla uses, in vanilla's names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dust {
    pub dust_index: i32,
    pub position: Vec2,
    pub velocity: Vec2,
    pub fade_in: f32,
    pub no_gravity: bool,
    pub scale: f32,
    pub rotation: f32,
    pub no_light: bool,
    pub no_light_emittance: bool,
    pub full_bright: bool,
    pub active: bool,
    /// `Dust.type`.
    pub kind: i32,
    pub color: Color,
    pub alpha: i32,
    pub frame: Rect,
    /// `ArmorShaderData shader`: the dye's item id, `None` for null.
    pub shader: Option<u32>,
    pub custom_data: CustomData,
    pub first_frame: bool,
    pub ext: DustExt,
}

/// The tile flags `Collision` reads, from `Tile` (`active()`, `inActive()`, `Main.tileSolid`, `Main.tileSolidTop`,
/// `halfBrick()`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileFlags {
    pub active: bool,
    pub in_active: bool,
    pub solid: bool,
    pub solid_top: bool,
    pub half_brick: bool,
    /// `slope()`: 0 for no slope (`WorldGen.SolidTile` and `WetCollision` read it).
    pub slope: u8,
    /// `Tile.liquid` (0-255); `WetCollision` reads it.
    pub liquid: u8,
    /// `Tile.honey()` (the liquid type is honey); the leaf gore reads it.
    pub honey: bool,
    /// `Tile.lava()` (the liquid type is lava); the leaf gore reads it.
    pub lava: bool,
}

/// The read side of the world for dust: tiles, the light map (`Lighting.GetColor`), the entities that dust follows
/// and the light sink (`Lighting.AddLight`). Writes to the light map are recorded by the implementation.
pub trait DustWorld {
    fn max_tiles_x(&self) -> i32;
    fn max_tiles_y(&self) -> i32;
    /// `Main.tile[x, y]` as flags; `None` where vanilla's tile is null.
    fn tile(&self, x: i32, y: i32) -> Option<TileFlags>;
    /// `Lighting.GetColor(x, y)`.
    fn light_color(&self, x: i32, y: i32) -> Color;
    /// `Collision.WetCollision(position, width, height)`. The default is [`wet_collision_on_tiles`] over this trait's
    /// tiles (a port of vanilla's function); an implementation may override it.
    fn wet_collision(&mut self, position: Vec2, width: i32, height: i32) -> bool {
        wet_collision_on_tiles(&*self, position, width, height)
    }
    /// `Main.myPlayer`.
    fn my_player(&self) -> usize;
    /// `Main.player[i]`: (position, oldPosition, velocity, center, wet).
    fn player(&self, i: usize) -> PlayerView;
    /// `Main.projectile[i]`: (active, position, oldPosition).
    fn projectile(&self, i: usize) -> ProjectileView;
    /// `Main.npc[i]`: (position, oldPos[1], oldPosition).
    fn npc(&self, i: usize) -> NpcView;
    /// `Lighting.AddLight(i, j, r, g, b)`.
    fn add_light(&mut self, i: i32, j: i32, r: f32, g: f32, b: f32);
    /// `Lighting.AddLight(i, j, torchID, lightAmount)`.
    fn add_light_torch(&mut self, i: i32, j: i32, torch_id: i32, amount: f32);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerView {
    pub position: Vec2,
    pub old_position: Vec2,
    pub velocity: Vec2,
    pub center: Vec2,
    pub wet: bool,
    /// `Main.player[i].active`.
    pub active: bool,
    /// `Main.player[i].dead`.
    pub dead: bool,
    /// `Main.player[i].width` and `.height` (the hit box, in pixels).
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProjectileView {
    pub active: bool,
    pub position: Vec2,
    pub old_position: Vec2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcView {
    pub position: Vec2,
    /// `npc.oldPos[1]`.
    pub old_position_1: Vec2,
    /// `npc.oldPosition` (type 31 reads this one).
    pub old_position: Vec2,
}

/// The scalar state vanilla reads from `Main` and the statics of `Dust` and `Collision`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DustEnv {
    pub game_menu: bool,
    pub game_paused: bool,
    pub generating_world: bool,
    /// `Main.netMode == 2`.
    pub server: bool,
    pub screen_position: Vec2,
    pub screen_width: i32,
    pub screen_height: i32,
    pub max_dust_to_draw: i32,
    /// `!ChildSafety.Disabled`. Vanilla's default is off.
    pub child_safety_enabled: bool,
    /// `Sandstorm.ShowSandstormVisuals()`.
    pub sandstorm_visuals: bool,
}

/// The dust statics: `dCount`, `lavaBubbles`, `Main.snowDust`, `SandStormCount`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DustStatics {
    pub d_count: f32,
    pub lava_bubbles: i32,
    pub snow_dust: i32,
    pub sandstorm_count: i32,
}

/// `Main.dust`: `capacity` usable slots plus the dummy slot at index `capacity` (vanilla: 6,000 and 6,001 with the
/// dummy). The capacity comes from the content registry (rule 1), never from a constant here.
#[derive(Clone, Debug)]
pub struct DustPool {
    pub dust: Vec<Dust>,
    pub statics: DustStatics,
    capacity: usize,
}

impl DustPool {
    pub fn new(capacity: usize) -> Self {
        let dust = (0..=capacity)
            .map(|i| Dust { dust_index: i as i32, ..Dust::default() })
            .collect();
        Self { dust, statics: DustStatics::default(), capacity }
    }

    /// The usable slots (vanilla's loop bound, 6,000).
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// The index `NewDust` returns when it spawns nothing (vanilla's 6,000).
    pub fn dummy_index(&self) -> usize {
        self.capacity
    }
}

/// `Collision.WetCollision(Position, Width, Height)` (`Collision.cs` 1575), the boolean result: does the box touch a
/// liquid surface, either a tile with `liquid > 0` (its surface from `(256 - liquid) / 32` down) or the liquid of the
/// tile above a sloped, active tile. The honey and shimmer flags vanilla sets on its statics are not read by dust.
/// Ported from vanilla, not shared with `terraria_rs::tile_grid::wet_collision` (trs_present does not depend on it).
pub fn wet_collision_on_tiles<W: DustWorld + ?Sized>(world: &W, position: Vec2, width: i32, height: i32) -> bool {
    // the sample box: 10 wide (at most the width), half the height (at most the height), centred
    let mut num = 10;
    let mut num2 = height / 2;
    if num > width {
        num = width;
    }
    if num2 > height {
        num2 = height;
    }
    let sample_x = position.x + (width / 2) as f32 - (num / 2) as f32;
    let sample_y = position.y + (height / 2) as f32 - (num2 / 2) as f32;
    let value = (position.x / 16f32) as i32 - 1;
    let value2 = ((position.x + width as f32) / 16f32) as i32 + 2;
    let value3 = (position.y / 16f32) as i32 - 1;
    let value4 = ((position.y + height as f32) / 16f32) as i32 + 2;
    let x0 = value.clamp(0, world.max_tiles_x() - 1);
    let x1 = value2.clamp(0, world.max_tiles_x() - 1);
    let y0 = value3.clamp(0, world.max_tiles_y() - 40);
    let y1 = value4.clamp(0, world.max_tiles_y() - 40);
    for i in x0..x1 {
        for j in y0..y1 {
            let Some(t) = world.tile(i, j) else { continue };
            if t.liquid > 0 {
                let mut top = (j * 16) as f32;
                let num5 = (256 - t.liquid as i32) as f32 / 32f32;
                top += num5 * 2f32;
                let num4 = 16 - (num5 * 2f32) as i32;
                let left = (i * 16) as f32;
                if sample_x + num as f32 > left
                    && sample_x < left + 16f32
                    && sample_y + num2 as f32 > top
                    && sample_y < top + num4 as f32
                {
                    return true;
                }
            } else {
                if !t.active || t.slope == 0 || j <= 0 {
                    continue;
                }
                let Some(above) = world.tile(i, j - 1) else { continue };
                if above.liquid <= 0 {
                    continue;
                }
                let left = (i * 16) as f32;
                let top = (j * 16) as f32;
                if sample_x + num as f32 > left
                    && sample_x < left + 16f32
                    && sample_y + num2 as f32 > top
                    && sample_y < top + 16f32
                {
                    return true;
                }
            }
        }
    }
    false
}

/// `Dust.NewDust` arguments (vanilla's parameter names).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spawn {
    pub position: Vec2,
    pub width: i32,
    pub height: i32,
    pub kind: i32,
    pub speed_x: f32,
    pub speed_y: f32,
    pub alpha: i32,
    pub color: Color,
    pub scale: f32,
}

impl Spawn {
    /// `NewDust(Position, 0, 0, Type)`: the defaults of vanilla's optional parameters.
    pub fn at(position: Vec2, kind: i32) -> Self {
        Self {
            position,
            width: 0,
            height: 0,
            kind,
            speed_x: 0.0,
            speed_y: 0.0,
            alpha: 0,
            color: Color::default(),
            scale: 1.0,
        }
    }
}

/// The two random draws the spawn path makes (`Main.rand.Next(max)` and `Main.rand.Next(min, max)`), so that `new_dust` can draw
/// from either stream type: the presentation stream ([`trs_world::rng::UnifiedRandom`]) or the player body's own
/// ([`terraria_rs::unified_random::UnifiedRandom`], whose draws return a `Result` for an invalid range; the spawn's ranges are
/// always valid, so the error is never taken).
pub trait DustRandom {
    fn draw_max(&mut self, max: i32) -> i32;
    fn draw_range(&mut self, min: i32, max: i32) -> i32;
}

impl DustRandom for UnifiedRandom {
    fn draw_max(&mut self, max: i32) -> i32 {
        self.next_max(max)
    }
    fn draw_range(&mut self, min: i32, max: i32) -> i32 {
        self.next_range(min, max)
    }
}

impl DustRandom for terraria_rs::unified_random::UnifiedRandom {
    fn draw_max(&mut self, max: i32) -> i32 {
        self.next_max(max).unwrap_or(0)
    }
    fn draw_range(&mut self, min: i32, max: i32) -> i32 {
        self.next_range(min, max).unwrap_or(0)
    }
}

/// `Collision.SolidCollision(Position, Width, Height)` (the three-argument overload, `Collision.cs` 2713): does the
/// box touch an active, solid, non-top tile, with the half-brick's top eight pixels free.
pub fn solid_collision(world: &impl DustWorld, position: Vec2, width: i32, height: i32) -> bool {
    let value = (position.x / 16f32) as i32 - 1;
    let value2 = ((position.x + width as f32) / 16f32) as i32 + 2;
    let value3 = (position.y / 16f32) as i32 - 1;
    let value4 = ((position.y + height as f32) / 16f32) as i32 + 2;
    let num = value.clamp(0, world.max_tiles_x() - 1);
    let value2 = value2.clamp(0, world.max_tiles_x() - 1);
    let value3 = value3.clamp(0, world.max_tiles_y() - 40);
    let value4 = value4.clamp(0, world.max_tiles_y() - 40);
    for i in num..value2 {
        for j in value3..value4 {
            let Some(t) = world.tile(i, j) else { continue };
            if !t.in_active && t.active && t.solid && !t.solid_top {
                let x = (i * 16) as f32;
                let mut y = (j * 16) as f32;
                let mut num2 = 16f32;
                if t.half_brick {
                    y += 8f32;
                    num2 -= 8f32;
                }
                if position.x + width as f32 > x
                    && position.x < x + 16f32
                    && position.y + height as f32 > y
                    && position.y < y + num2
                {
                    return true;
                }
            }
        }
    }
    false
}

/// `ChildSafety.DangerousDust`: blood.
fn dangerous(kind: i32) -> bool {
    matches!(kind, 5 | 227 | 237 | 248..=251 | 273)
}

/// The smoke that stands for blood while `ChildSafety` is on.
fn into_smoke<R: DustRandom + ?Sized>(dust: &mut Dust, rng: &mut R) {
    dust.first_frame = false;
    dust.kind = 16;
    dust.scale = rng.draw_max(i32::MAX) as f32 / i32::MAX as f32 * 1.6 + 0.3;
    dust.color = Default::default();
    dust.frame.x = 160;
    dust.frame.y = 10 * rng.draw_max(3);
    dust.no_gravity = true;
}

/// `Dust.NewDust`. Returns the index of the new dust, or the dummy index when none was spawned. Draws from `rng`
/// in vanilla's order (the pool-density rolls, the offsets, the velocity, the frame, the scale, the type tweaks).
pub fn new_dust<R: DustRandom + ?Sized>(pool: &mut DustPool, env: &DustEnv, world: &mut impl DustWorld, rng: &mut R, s: Spawn) -> usize {
    let dummy = pool.dummy_index();
    if env.game_menu || env.game_paused || env.generating_world || env.server {
        return dummy;
    }
    let num = (400f32 * (1f32 - pool.statics.d_count)) as i32;
    let rectangle = Rect {
        x: (env.screen_position.x - num as f32) as i32,
        y: (env.screen_position.y - num as f32) as i32,
        width: env.screen_width + num * 2,
        height: env.screen_height + num * 2,
    };
    let value = Rect { x: s.position.x as i32, y: s.position.y as i32, width: 10, height: 10 };
    if !rectangle.intersects(&value) {
        return dummy;
    }
    let max = env.max_dust_to_draw as f64;
    let mut result = dummy;
    for i in 0..pool.capacity() {
        if pool.dust[i].active {
            continue;
        }
        let fi = i as f64;
        if fi > max * 0.9 {
            if rng.draw_max(4) != 0 {
                return dummy;
            }
        } else if fi > max * 0.8 {
            if rng.draw_max(3) != 0 {
                return dummy;
            }
        } else if fi > max * 0.7 {
            if rng.draw_max(2) == 0 {
                return dummy;
            }
        } else if fi > max * 0.6 {
            if rng.draw_max(4) == 0 {
                return dummy;
            }
        } else if fi > max * 0.5 {
            if rng.draw_max(5) == 0 {
                return dummy;
            }
        } else {
            pool.statics.d_count = 0.0;
        }
        let mut num2 = s.width;
        let mut num3 = s.height;
        if num2 < 5 {
            num2 = 5;
        }
        if num3 < 5 {
            num3 = 5;
        }
        result = i;
        let dust = &mut pool.dust[i];
        dust.fade_in = 0.0;
        dust.active = true;
        dust.kind = s.kind;
        dust.no_gravity = false;
        dust.color = s.color;
        dust.alpha = s.alpha;
        dust.position.x = s.position.x + rng.draw_max(num2 - 4) as f32 + 4.0;
        dust.position.y = s.position.y + rng.draw_max(num3 - 4) as f32 + 4.0;
        dust.velocity.x = rng.draw_range(-20, 21) as f32 * 0.1 + s.speed_x;
        dust.velocity.y = rng.draw_range(-20, 21) as f32 * 0.1 + s.speed_y;
        dust.frame.x = 10 * s.kind;
        dust.frame.y = 10 * rng.draw_max(3);
        dust.shader = None;
        dust.custom_data = CustomData::None;
        dust.no_light_emittance = false;
        dust.full_bright = false;
        let mut num4 = s.kind;
        while num4 >= 100 {
            num4 -= 100;
            dust.frame.x -= 1000;
            dust.frame.y += 30;
        }
        dust.frame.width = 8;
        dust.frame.height = 8;
        dust.rotation = 0.0;
        dust.scale = 1.0 + rng.draw_range(-20, 21) as f32 * 0.01;
        dust.scale *= s.scale;
        dust.no_light = false;
        dust.first_frame = true;
        // `ChildSafety.DangerousDust`: half of the blood does not come, the other half is smoke.
        if env.child_safety_enabled && dangerous(dust.kind) {
            if rng.draw_max(2) != 0 {
                dust.active = false;
                return dummy;
            }
            into_smoke(dust, rng);
        }
        new_dust_type_tweaks(pool, i, world, rng);
        break;
    }
    result
}

/// The per-type spawn tweaks at the end of `NewDust` (vanilla `Dust.cs` 216-258).
fn new_dust_type_tweaks<R: DustRandom + ?Sized>(pool: &mut DustPool, i: usize, world: &mut impl DustWorld, rng: &mut R) {
    let dust = &mut pool.dust[i];
    let t = dust.kind;
    if matches!(t, 228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158 | 293 | 294 | 295 | 296 | 297 | 298 | 302 | 307 | 310) {
        dust.velocity.y = rng.draw_range(-10, 6) as f32 * 0.1;
        dust.velocity.x *= 0.3;
        dust.scale *= 0.7;
    }
    if t == 127 || t == 187 {
        dust.velocity *= 0.3;
        dust.scale *= 0.7;
    }
    if t == 308 {
        dust.velocity *= 0.5;
        dust.velocity.y += 1.0;
    }
    if matches!(t, 33 | 52 | 266 | 98 | 99 | 100 | 101 | 102 | 103 | 104 | 105) {
        dust.alpha = 170;
        dust.velocity *= 0.5;
        dust.velocity.y += 1.0;
    }
    if t == 41 {
        dust.velocity *= 0.0;
    }
    if t == 80 {
        dust.alpha = 50;
    }
    if matches!(t, 34 | 35 | 152) {
        dust.velocity *= 0.1;
        dust.velocity.y = -0.5;
        if t == 34 {
            let probe = Vec2::new(dust.position.x, dust.position.y - 8.0);
            if !world.wet_collision(probe, 4, 4) {
                dust.active = false;
            }
        }
    }
}

/// `Math.Min(float, float)`: NaN in either argument gives NaN (`f32::min` would return the other one).
fn cs_min(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if b.is_nan() {
        b
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.Max(float, float)`: NaN in either argument gives NaN.
fn cs_max(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        a
    } else if b.is_nan() {
        b
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Lighting.AddLight(Vector2 position, float r, float g, float b)`: the tile under `position` (`(int)(x / 16f)`).
fn add_light_at(world: &mut impl DustWorld, position: Vec2, r: f32, g: f32, b: f32) {
    world.add_light((position.x / 16f32) as i32, (position.y / 16f32) as i32, r, g, b);
}

/// `Lighting.AddLight(int i, int j, int torchID, float lightAmount)` at the tile under `position`.
fn add_torch_at(world: &mut impl DustWorld, position: Vec2, torch_id: i32, amount: f32) {
    world.add_light_torch((position.x / 16f32) as i32, (position.y / 16f32) as i32, torch_id, amount);
}

/// `if (num > max) num = max;` (the C# comparison: a NaN is left as it is).
fn clamp_to(x: f32, max: f32) -> f32 {
    if x > max { max } else { x }
}

/// `Math.Sign(float)` as a float. Vanilla throws on NaN; this returns 0 for it (a known difference, see the plan).
fn cs_sign(x: f32) -> f32 {
    if x > 0f32 { 1f32 } else if x < 0f32 { -1f32 } else { 0f32 }
}

/// The types of the gravity group in vanilla's `UpdateDust` (`Dust.cs` ~ 1,010-1,015 "else if (dust.type == 228 || ...)").
fn gravity_group(t: i32) -> bool {
    matches!(
        t,
        228 | 279 | 229 | 6 | 242 | 135 | 127 | 187 | 75 | 169 | 29 | 59..=65 | 158 | 293..=298 | 302 | 307 | 310
    )
}

/// Whether vanilla's `if (dust.type == 235)` chain (`Dust.cs` 883, and the `else if`s after it to 1,889) has a branch
/// for `t`.
/// Types 258-174 are independent `if`s in vanilla and are not in it, so a dust of those types with gravity also gets
/// the chain's final `else if (!dust.noGravity ...)` (`velocity.Y += 0.1`).
fn in_chain_from_235(t: i32) -> bool {
    t == 235
        || gravity_group(t)
        || matches!(
            t,
            306 | 269 | 159 | 164 | 173 | 304 | 184 | 160 | 162 | 168 | 139..=142
                | 326 | 327 | 328 | 14 | 16 | 31 | 46 | 124 | 186 | 188 | 303
                | 32 | 244..=247 | 43 | 15 | 57 | 58 | 274 | 292 | 204 | 110..=114
                | 311..=313 | 66 | 267 | 20 | 21 | 231 | 27 | 45 | 55 | 56 | 73 | 74
                | 71 | 72 | 76 | 270 | 271 | 268
        )
}

/// The counters that vanilla's `UpdateDust` resets at its head, once per pass (`Dust.cs` 432-433): `lavaBubbles`,
/// `Main.snowDust` and `SandStormCount`. The sandstorm flag (`bool flag = Sandstorm.ShowSandstormVisuals()`) is the
/// `env.sandstorm_visuals` input, read by the blocks that need it. The pass that calls this is not written yet.
#[cfg_attr(not(test), allow(dead_code))]
fn begin_update(statics: &mut DustStatics) {
    statics.lava_bubbles = 0;
    statics.snow_dust = 0;
    statics.sandstorm_count = 0;
}

/// `dust.position += other.position - other.oldPosition` (the entity-follow step of several type blocks).
fn follow_delta(position: Vec2, now: Vec2, old: Vec2) -> Vec2 {
    position + (now - old)
}

/// The per-dust part of vanilla's `UpdateDust` loop, for the blocks ported so far, in vanilla's order (`Dust.cs`
/// 423-~1,138: the head, then the type blocks 258, 309, 325, 86-92/286, 262, 240, 329, 259/6/158/135, 263/264, 230,
/// 154/218, 172, 182 to 269, with the gravity group's light). The next block is 159 (`Dust.cs` ~1,139). Draws the
/// random numbers of vanilla's `Main.rand` calls (type 235 draws two, `Next(-100, 101)`), from `rng`; the scale kill
/// runs before the head's type blocks, as in vanilla. `ChildSafety` is off (see the module doc), so its block is not
/// run.
///
/// The head and the blocks up to 1,903 of vanilla's `UpdateDust` body; [`update_dust_slot`] runs the rest after it.
///
/// It takes the pool and the dust's index, not a lone `&mut Dust`: vanilla's blocks spawn dust in place (`NewDust`
/// takes the first free slot, which can be this one or a later one), so a block that spawns must reach `Main.dust`.
/// The blocks up to 269 never spawn; they run in [`update_dust_blocks_to_269`], and the rest in
/// [`update_dust_blocks_from_159`].
#[cfg_attr(not(test), allow(dead_code))]
fn update_dust_blocks_partial(pool: &mut DustPool, i: usize, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    update_dust_blocks_to_269(pool, i, world, rng);
    update_dust_blocks_from_159(pool, i, env, world, rng);
}

/// The head and the type blocks up to 269 (`Dust.cs` 423-1,138). Only the dust at `i` is touched; the statics are
/// `pool.statics`.
#[cfg_attr(not(test), allow(dead_code))]
fn update_dust_blocks_to_269(pool: &mut DustPool, i: usize, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    let DustPool { dust, statics, .. } = pool;
    let d = &mut dust[i];
    if d.scale > 10f32 {
        d.active = false;
    }
    let t = d.kind;
    if t.wrapping_sub(299) as u32 <= 2 || t == 305 {
        d.scale *= 0.96f32;
        d.velocity.y -= 0.01f32;
    }
    if t == 35 {
        statics.lava_bubbles += 1;
    }
    d.position += d.velocity;
    if t == 258 {
        d.no_gravity = true;
        d.scale += 0.015f32;
    }
    if t == 309 {
        let r = d.color.r as f32 / 255f32 * d.scale;
        let g = d.color.g as f32 / 255f32 * d.scale;
        let b = d.color.b as f32 / 255f32 * d.scale;
        add_light_at(world, d.position, r, g, b);
        d.scale *= 0.97f32;
    }
    if t == 325 {
        if !d.no_light && !d.no_light_emittance {
            let mut num4 = d.scale * 0.6f32;
            if num4 > 1f32 {
                num4 = 1f32;
            }
            let num5 = num4 * 1.05f32;
            let num6 = num4 * 0.1f32;
            let num7 = num4 * 0.4f32;
            world.add_light((d.position.x / 16f32) as i32, (d.position.y / 16f32) as i32, num4 * num5, num4 * num6, num4 * num7);
        }
        match d.custom_data {
            CustomData::Player(p) => {
                let pl = world.player(p);
                d.position = follow_delta(d.position, pl.position, pl.old_position);
            }
            CustomData::Projectile(p) => {
                let pr = world.projectile(p);
                if pr.active {
                    d.position = follow_delta(d.position, pr.position, pr.old_position);
                }
            }
            _ => {}
        }
    }
    if (86..=92).contains(&t) || t == 286 {
        if !d.no_light && !d.no_light_emittance {
            let mut num8 = d.scale * 0.6f32;
            if num8 > 1f32 {
                num8 = 1f32;
            }
            let (mut num10, mut num11, mut num12) = (num8, num8, num8);
            match t - 85 {
                3 => {
                    num10 *= 0f32;
                    num11 *= 0.1f32;
                    num12 *= 1.3f32;
                }
                5 => {
                    num10 *= 1f32;
                    num11 *= 0.1f32;
                    num12 *= 0.1f32;
                }
                4 => {
                    num10 *= 0f32;
                    num11 *= 1f32;
                    num12 *= 0.1f32;
                }
                1 => {
                    num10 *= 0.9f32;
                    num11 *= 0f32;
                    num12 *= 0.9f32;
                }
                6 => {
                    num10 *= 1.3f32;
                    num11 *= 1.3f32;
                    num12 *= 1.3f32;
                }
                2 => {
                    num10 *= 0.9f32;
                    num11 *= 0.9f32;
                    num12 *= 0f32;
                }
                _ => {}
            }
            world.add_light((d.position.x / 16f32) as i32, (d.position.y / 16f32) as i32, num8 * num10, num8 * num11, num8 * num12);
        }
        match d.custom_data {
            CustomData::Player(p) => {
                let pl = world.player(p);
                d.position = follow_delta(d.position, pl.position, pl.old_position);
            }
            CustomData::Projectile(p) => {
                let pr = world.projectile(p);
                if pr.active {
                    d.position = follow_delta(d.position, pr.position, pr.old_position);
                }
            }
            _ => {}
        }
    }
    if t == 262 && !d.no_light {
        // new Vector3(0.9f, 0.6f, 0f) * scale * 0.6f
        let r = 0.9f32 * d.scale * 0.6f32;
        let g = 0.6f32 * d.scale * 0.6f32;
        let b = 0f32 * d.scale * 0.6f32;
        add_light_at(world, d.position, r, g, b);
    }
    if t == 240 {
        if let CustomData::Projectile(p) = d.custom_data {
            let pr = world.projectile(p);
            if pr.active {
                d.position = follow_delta(d.position, pr.position, pr.old_position);
            }
        }
    }
    if t == 329 && solid_collision(&*world, d.position, 4, 4) {
        d.scale *= 0.8f32;
    }
    if t == 259 || t == 6 || t == 158 || t == 135 {
        if let CustomData::Int(mode) = d.custom_data {
            if mode == 0 {
                if solid_collision(&*world, d.position - Vec2::new(5f32, 5f32), 10, 10) && d.fade_in == 0f32 {
                    d.scale *= 0.9f32;
                    d.velocity *= 0.25f32;
                }
            } else if mode == 1 {
                d.scale *= 0.98f32;
                d.velocity.y *= 0.98f32;
                if solid_collision(&*world, d.position - Vec2::new(5f32, 5f32), 10, 10) && d.fade_in == 0f32 {
                    d.scale *= 0.9f32;
                    d.velocity *= 0.25f32;
                }
            }
        }
    }
    if t == 263 || t == 264 {
        if !d.no_light {
            let c = d.color;
            let r = c.r as f32 / 255f32 * d.scale * 0.4f32;
            let g = c.g as f32 / 255f32 * d.scale * 0.4f32;
            let b = c.b as f32 / 255f32 * d.scale * 0.4f32;
            add_light_at(world, d.position, r, g, b);
        }
        match d.custom_data {
            CustomData::Player(p) => {
                let pl = world.player(p);
                d.position = follow_delta(d.position, pl.position, pl.old_position);
                d.custom_data = CustomData::None;
            }
            CustomData::Projectile(p) => {
                let pr = world.projectile(p);
                d.position = follow_delta(d.position, pr.position, pr.old_position);
            }
            _ => {}
        }
    }
    if t == 230 {
        let num13 = d.scale * 0.6f32;
        let num14 = num13 * 0.5f32;
        let num15 = num13 * 0.9f32;
        let num16 = num13 * 1f32;
        d.scale += 0.02f32;
        world.add_light((d.position.x / 16f32) as i32, (d.position.y / 16f32) as i32, num13 * num14, num13 * num15, num13 * num16);
        if let CustomData::Player(p) = d.custom_data {
            let center = world.player(p).center;
            let mut v = d.position - center;
            let num17 = v.length();
            v /= num17;
            d.scale = cs_min(d.scale, num17 / 24f32 - 1f32);
            d.velocity -= v * (100f32 / cs_max(50f32, num17));
        }
    }
    if t == 154 || t == 218 {
        d.rotation += d.velocity.x * 0.3f32;
        d.scale -= 0.03f32;
    }
    if t == 172 {
        let mut num18 = d.scale * 0.5f32;
        if num18 > 1f32 {
            num18 = 1f32;
        }
        let num19 = num18 * 0f32;
        let num20 = num18 * 0.25f32;
        let num21 = num18 * 1f32;
        world.add_light((d.position.x / 16f32) as i32, (d.position.y / 16f32) as i32, num18 * num19, num18 * num20, num18 * num21);
    }
    update_dust_blocks_182_to_269(d, world, rng);
}

/// The type blocks 182 to 269 (`Dust.cs` 685-1,138), in vanilla's order. Continues [`update_dust_blocks_partial`].
fn update_dust_blocks_182_to_269(d: &mut Dust, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    let t = d.kind;
    if t == 182 {
        d.rotation += 1f32;
        if !d.no_light {
            let num22 = clamp_to(d.scale * 0.25f32, 1f32);
            let num23 = num22 * 1f32;
            let num24 = num22 * 0.2f32;
            let num25 = num22 * 0.1f32;
            add_light_at(world, d.position, num22 * num23, num22 * num24, num22 * num25);
        }
        if let CustomData::Player(p) = d.custom_data {
            let pl = world.player(p);
            d.position = follow_delta(d.position, pl.position, pl.old_position);
            d.custom_data = CustomData::None;
        }
    }
    if t == 261 {
        if !d.no_light && !d.no_light_emittance {
            let num26 = clamp_to(d.scale * 0.3f32, 1f32);
            add_light_at(world, d.position, 0.4f32 * num26, 0.6f32 * num26, 0.7f32 * num26);
        }
        if d.no_gravity {
            d.velocity *= 0.93f32;
            if d.fade_in == 0f32 {
                d.scale += 0.0025f32;
            }
        }
        d.velocity.x *= 0.97f32;
        d.velocity.y *= 0.99f32;
        d.scale -= 0.0025f32;
        if let CustomData::Player(p) = d.custom_data {
            let pl = world.player(p);
            d.position = follow_delta(d.position, pl.position, pl.old_position);
        }
    }
    if t == 254 {
        let num27 = clamp_to(d.scale * 0.35f32, 1f32);
        let num28 = num27 * 0.9f32;
        let num29 = num27 * 0.1f32;
        let num30 = num27 * 0.75f32;
        add_light_at(world, d.position, num27 * num28, num27 * num29, num27 * num30);
    }
    if t == 255 {
        let num31 = clamp_to(d.scale * 0.25f32, 1f32);
        let num32 = num31 * 0.9f32;
        let num33 = num31 * 0.1f32;
        let num34 = num31 * 0.75f32;
        add_light_at(world, d.position, num31 * num32, num31 * num33, num31 * num34);
    }
    if t == 211 && d.no_light && solid_collision(&*world, d.position, 4, 4) {
        d.active = false;
    }
    if t == 284 && solid_collision(&*world, d.position - Vec2::new(4f32, 4f32), 8, 8) && d.fade_in == 0f32 {
        d.velocity *= 0.25f32;
    }
    if t == 213 || t == 260 {
        d.rotation = 0f32;
        let mut num35 = d.scale / 2.5f32 * 0.2f32;
        let (mut x, mut y, mut z) = match t {
            213 => (255f32, 217f32, 48f32),
            260 => (255f32, 48f32, 48f32),
            _ => (0f32, 0f32, 0f32),
        };
        x /= 255f32;
        y /= 255f32;
        z /= 255f32;
        num35 = clamp_to(num35, 1f32);
        x *= num35;
        y *= num35;
        z *= num35;
        add_light_at(world, d.position, x, y, z);
    }
    if t == 157 {
        let num36 = d.scale * 0.2f32;
        add_light_at(world, d.position, num36 * (num36 * 0.25f32), num36 * (num36 * 1f32), num36 * (num36 * 0.5f32));
    }
    if t == 206 {
        d.scale -= 0.1f32;
        let num40 = d.scale * 0.4f32;
        add_light_at(world, d.position, num40 * (num40 * 0.1f32), num40 * (num40 * 0.6f32), num40 * (num40 * 1f32));
    }
    if t == 163 {
        let num44 = d.scale * 0.25f32;
        add_light_at(world, d.position, num44 * (num44 * 0.25f32), num44 * (num44 * 1f32), num44 * (num44 * 0.05f32));
    }
    if t == 205 {
        let num48 = d.scale * 0.25f32;
        add_light_at(world, d.position, num48 * (num48 * 1f32), num48 * (num48 * 0.05f32), num48 * (num48 * 1f32));
    }
    if t == 170 {
        let num52 = d.scale * 0.5f32;
        add_light_at(world, d.position, num52 * (num52 * 1f32), num52 * (num52 * 1f32), num52 * (num52 * 0.05f32));
    }
    if t == 156 {
        let num56 = d.scale * 0.6f32;
        add_torch_at(world, d.position, 12, num56);
    }
    if t == 234 && !d.no_light_emittance {
        let light_amount = d.scale * 0.6f32;
        add_torch_at(world, d.position, 13, light_amount);
    }
    if t == 175 {
        d.scale -= 0.05f32;
    }
    if t == 174 {
        d.scale -= 0.01f32;
        let num59 = clamp_to(d.scale * 1f32, 0.6f32);
        add_light_at(world, d.position, num59, num59 * 0.4f32, 0f32);
    }
    if t == 235 {
        // vanilla builds a random vector from two Main.rand.Next(-100, 101) draws, normalizes it and scales it by 15;
        // the result is never read, so only the draws matter.
        let _x = rng.next_range(-100, 101);
        let _y = rng.next_range(-100, 101);
        d.scale -= 0.01f32;
    } else if gravity_group(t) {
        if !d.no_gravity {
            d.velocity.y += 0.05f32;
        }
        if t == 229 || t == 228 || t == 279 {
            match d.custom_data {
                CustomData::Npc(n) => {
                    let npc = world.npc(n);
                    d.position = follow_delta(d.position, npc.position, npc.old_position_1);
                }
                CustomData::Player(p) => {
                    let pl = world.player(p);
                    d.position = follow_delta(d.position, pl.position, pl.old_position);
                }
                CustomData::Vector2(target) => {
                    let mut v4 = target - d.position;
                    if v4 != Vec2::ZERO {
                        v4.normalize();
                    }
                    let mut nv = d.velocity * 4f32 + v4 * d.velocity.length();
                    nv /= 5f32;
                    d.velocity = nv;
                }
                _ => {}
            }
        }
        if !d.no_light && !d.no_light_emittance {
            let mut num60 = d.scale * 1.4f32;
            match t {
                29 => {
                    num60 = clamp_to(num60, 1f32);
                    add_light_at(world, d.position, num60 * 0.1f32, num60 * 0.4f32, num60);
                }
                75 => {
                    num60 = clamp_to(num60, 1f32);
                    match d.custom_data {
                        CustomData::Float(f) => add_torch_at(world, d.position, 8, num60 * f),
                        _ => add_torch_at(world, d.position, 8, num60),
                    }
                }
                169 => {
                    num60 = clamp_to(num60, 1f32);
                    add_torch_at(world, d.position, 11, num60);
                }
                135 => {
                    num60 = clamp_to(num60, 1f32);
                    add_torch_at(world, d.position, 9, num60);
                }
                158 => {
                    num60 = clamp_to(num60, 1f32);
                    add_torch_at(world, d.position, 10, num60);
                }
                228 => {
                    num60 = clamp_to(num60, 1f32);
                    add_light_at(world, d.position, num60 * 0.7f32, num60 * 0.65f32, num60 * 0.3f32);
                }
                229 => {
                    num60 = clamp_to(num60, 1f32);
                    add_light_at(world, d.position, num60 * 0.3f32, num60 * 0.65f32, num60 * 0.7f32);
                }
                242 => {
                    num60 = clamp_to(num60, 1f32);
                    add_torch_at(world, d.position, 15, num60);
                }
                293 => {
                    num60 = clamp_to(num60, 1f32);
                    num60 *= 0.95f32;
                    add_torch_at(world, d.position, 16, num60);
                }
                294 => {
                    num60 = clamp_to(num60, 1f32);
                    add_torch_at(world, d.position, 17, num60);
                }
                59..=65 => {
                    num60 = clamp_to(num60, 0.8f32);
                    add_torch_at(world, d.position, 1 + t - 59, num60);
                }
                127 => {
                    num60 *= 1.3f32;
                    num60 = clamp_to(num60, 1f32);
                    add_light_at(world, d.position, num60, num60 * 0.45f32, num60 * 0.2f32);
                }
                187 => {
                    num60 *= 1.3f32;
                    num60 = clamp_to(num60, 1f32);
                    add_light_at(world, d.position, num60 * 0.2f32, num60 * 0.45f32, num60);
                }
                295 | 296 | 297 | 298 | 307 | 310 => {
                    num60 = clamp_to(num60, 1f32);
                    let torch_id = match t {
                        295 => 18,
                        296 => 19,
                        297 => 20,
                        298 => 21,
                        307 => 22,
                        _ => 23,
                    };
                    add_torch_at(world, d.position, torch_id, num60);
                }
                _ => {
                    num60 = clamp_to(num60, 0.6f32);
                    add_light_at(world, d.position, num60, num60 * 0.65f32, num60 * 0.4f32);
                }
            }
        }
    } else if t == 306 {
        if !d.no_gravity {
            d.velocity.y += 0.05f32;
        }
        d.scale -= 0.04f32;
        if solid_collision(&*world, d.position - Vec2::new(5f32, 5f32), 10, 10) && d.fade_in == 0f32 {
            d.scale *= 0.9f32;
            d.velocity *= 0.25f32;
        }
    } else if t == 269 {
        if !d.no_light {
            let num61 = clamp_to(d.scale * 1.4f32, 1f32);
            add_light_at(world, d.position, 0.7f32 * num61, 0.65f32 * num61, 0.3f32 * num61);
        }
        if let CustomData::Vector2(target) = d.custom_data {
            let v5 = target - d.position;
            d.velocity.x += 1f32 * cs_sign(v5.x) * d.scale;
        }
    }
}

/// `MathHelper.Lerp(a, b, amount)`.
fn cs_lerp(a: f32, b: f32, amount: f32) -> f32 {
    a + (b - a) * amount
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` with the default `clamped: true`.
fn cs_remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = if from_min < from_max {
        if v < from_min {
            0f32
        } else if v > from_max {
            1f32
        } else {
            (v - from_min) / (from_max - from_min)
        }
    } else if v < from_max {
        1f32
    } else if v > from_min {
        0f32
    } else {
        (v - from_min) / (from_max - from_min)
    };
    cs_lerp(to_min, to_max, t)
}

/// The blocks from 159 (`Dust.cs` 1,139 on), in vanilla's `else if` order. They may spawn dust (`NewDust`), so they
/// work on the pool: a spawn that takes slot `i` itself, or a later one, is visible through `pool.dust[i]` after it,
/// as vanilla's `dust` reference sees `Main.dust[i]`. Each block reads the dust's fields after its own draws and
/// spawns, the way the C# does.
#[cfg_attr(not(test), allow(dead_code))]
fn update_dust_blocks_from_159(pool: &mut DustPool, i: usize, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    let t = pool.dust[i].kind;
    if t == 159 {
        let d = &mut pool.dust[i];
        let mut num62 = d.scale * 1.3f32;
        if num62 > 1f32 {
            num62 = 1f32;
        }
        add_light_at(world, d.position, num62, num62, num62 * 0.1f32);
        if d.no_gravity {
            if d.scale < 0.7f32 {
                d.velocity *= 1.075f32;
            } else if rng.next_max(2) == 0 {
                d.velocity *= -0.95f32;
            } else {
                d.velocity *= 1.05f32;
            }
            d.scale -= 0.03f32;
        } else {
            d.scale += 0.005f32;
            d.velocity *= 0.9f32;
            d.velocity.x += rng.next_range(-10, 11) as f32 * 0.02f32;
            d.velocity.y += rng.next_range(-10, 11) as f32 * 0.02f32;
            if rng.next_max(5) == 0 {
                let pos = d.position;
                spawn_child(pool, i, env, world, rng, pos, 4, 4, t, 2.5f32);
            }
        }
    } else if t == 164 {
        let d = &mut pool.dust[i];
        let mut num64 = d.scale;
        if num64 > 1f32 {
            num64 = 1f32;
        }
        add_light_at(world, d.position, num64, num64 * 0.1f32, num64 * 0.8f32);
        if d.no_gravity {
            if d.scale < 0.7f32 {
                d.velocity *= 1.075f32;
            } else if rng.next_max(2) == 0 {
                d.velocity *= -0.95f32;
            } else {
                d.velocity *= 1.05f32;
            }
            d.scale -= 0.03f32;
        } else {
            d.scale -= 0.005f32;
            d.velocity *= 0.9f32;
            d.velocity.x += rng.next_range(-10, 11) as f32 * 0.02f32;
            d.velocity.y += rng.next_range(-10, 11) as f32 * 0.02f32;
            if rng.next_max(5) == 0 {
                let pos = d.position;
                spawn_child(pool, i, env, world, rng, pos, 4, 4, t, 2.5f32);
            }
        }
    } else if t == 173 {
        let d = &mut pool.dust[i];
        let mut num66 = d.scale;
        if num66 > 1f32 {
            num66 = 1f32;
        }
        add_light_at(world, d.position, num66 * 0.4f32, num66 * 0.1f32, num66);
        if d.no_gravity {
            d.velocity *= 0.8f32;
            d.velocity.x += rng.next_range(-20, 21) as f32 * 0.01f32;
            d.velocity.y += rng.next_range(-20, 21) as f32 * 0.01f32;
            d.scale -= 0.01f32;
        } else {
            d.scale -= 0.015f32;
            d.velocity *= 0.8f32;
            d.velocity.x += rng.next_range(-10, 11) as f32 * 0.005f32;
            d.velocity.y += rng.next_range(-10, 11) as f32 * 0.005f32;
            // vanilla: Main.rand.Next(10) == 10, which never holds; the draw still happens.
            if rng.next_max(10) == 10 {
                let pos = d.position;
                spawn_child(pool, i, env, world, rng, pos, 4, 4, t, 1f32);
            }
        }
    } else if t == 304 {
        let d = &mut pool.dust[i];
        d.velocity.y = (d.rotation as f64).sin() as f32 / 5f32;
        d.rotation += 0.015f32;
        if d.scale < 1.15f32 {
            d.alpha = (d.alpha - 20).max(0);
            d.scale += 0.0015f32;
        } else {
            d.alpha += 6;
            if d.alpha >= 255 {
                d.active = false;
            }
        }
        if let CustomData::Player(p) = d.custom_data {
            let pl = world.player(p);
            let num68 = cs_remap(d.scale, 1f32, 1.05f32, 1f32, 0f32);
            if num68 > 0f32 {
                d.position += pl.velocity * num68;
            }
            let num69 = pl.center.x - d.position.x;
            if num69.abs() > 20f32 {
                let value = num69 * 0.01f32;
                d.velocity.x = cs_lerp(d.velocity.x, value, num68 * 0.2f32);
            }
        }
    } else if t == 184 {
        let d = &mut pool.dust[i];
        if !d.no_gravity {
            d.velocity *= 0f32;
            d.scale -= 0.01f32;
        }
    } else if t == 160 || t == 162 {
        let d = &mut pool.dust[i];
        let mut num70 = d.scale * 1.3f32;
        if num70 > 1f32 {
            num70 = 1f32;
        }
        if t == 162 {
            add_light_at(world, d.position, num70, num70 * 0.7f32, num70 * 0.1f32);
        } else {
            add_light_at(world, d.position, num70 * 0.1f32, num70, num70);
        }
        if d.no_gravity {
            d.velocity *= 0.8f32;
            d.velocity.x += rng.next_range(-20, 21) as f32 * 0.04f32;
            d.velocity.y += rng.next_range(-20, 21) as f32 * 0.04f32;
            d.scale -= 0.1f32;
        } else {
            d.scale -= 0.1f32;
            d.velocity.x += rng.next_range(-10, 11) as f32 * 0.02f32;
            d.velocity.y += rng.next_range(-10, 11) as f32 * 0.02f32;
            if (d.scale as f64) > 0.3 && rng.next_max(50) == 0 {
                let pos = Vec2::new(d.position.x - 4f32, d.position.y - 4f32);
                spawn_child(pool, i, env, world, rng, pos, 1, 1, t, 1.5f32);
            }
        }
    } else if t == 168 {
        let d = &mut pool.dust[i];
        let mut num72 = d.scale * 0.8f32;
        if (num72 as f64) > 0.55 {
            num72 = 0.55f32;
        }
        add_light_at(world, d.position, num72, 0f32, num72 * 0.8f32);
        d.scale += 0.03f32;
        d.velocity.x += rng.next_range(-10, 11) as f32 * 0.02f32;
        d.velocity.y += rng.next_range(-10, 11) as f32 * 0.02f32;
        d.velocity *= 0.99f32;
    } else if (139..143).contains(&t) {
        let d = &mut pool.dust[i];
        d.velocity.x *= 0.98f32;
        d.velocity.y *= 0.98f32;
        if d.velocity.y < 1f32 {
            d.velocity.y += 0.05f32;
        }
        d.scale += 0.009f32;
        d.rotation -= d.velocity.x * 0.4f32;
        if d.velocity.x > 0f32 {
            d.rotation += 0.005f32;
        } else {
            d.rotation -= 0.005f32;
        }
    } else if matches!(t, 326 | 327 | 328 | 14 | 16 | 31 | 46 | 124 | 186 | 188 | 303) {
        let d = &mut pool.dust[i];
        d.velocity.y *= 0.98f32;
        d.velocity.x *= 0.98f32;
        if t == 31 {
            match d.custom_data {
                CustomData::Float(f) => d.velocity.y += f,
                _ => {}
            }
            if let CustomData::Npc(n) = d.custom_data {
                let npc = world.npc(n);
                d.position = follow_delta(d.position, npc.position, npc.old_position);
                if d.no_gravity {
                    d.velocity *= 1.02f32;
                }
                d.alpha -= 70;
                if d.alpha < 0 {
                    d.alpha = 0;
                }
                d.scale *= 0.97f32;
                if d.scale <= 0.01f32 {
                    d.scale = 0.0001f32;
                    d.alpha = 255;
                }
            } else if d.no_gravity {
                d.velocity *= 1.02f32;
                d.scale += 0.02f32;
                d.alpha += 4;
                if d.alpha > 255 {
                    d.scale = 0.0001f32;
                    d.alpha = 255;
                }
            }
        }
        if t == 303 && d.no_gravity {
            d.velocity *= 1.02f32;
            d.scale += 0.03f32;
            if d.alpha < 90 {
                d.alpha = 90;
            }
            d.alpha += 4;
            if d.alpha > 255 {
                d.scale = 0.0001f32;
                d.alpha = 255;
            }
        }
    } else if t == 32 {
        let d = &mut pool.dust[i];
        d.scale -= 0.01f32;
        d.velocity.x *= 0.96f32;
        if !d.no_gravity {
            d.velocity.y += 0.1f32;
        }
    } else if (244..=247).contains(&t) {
        let d = &mut pool.dust[i];
        d.rotation += 0.1f32 * d.scale;
        let c = world.light_color((d.position.x / 16f32) as i32, (d.position.y / 16f32) as i32);
        let b2 = ((c.r as i32 + c.g as i32 + c.b as i32) / 3) as u8;
        let mut num74 = ((b2 as f32 / 270f32) + 1f32) / 2f32;
        let mut num75 = ((b2 as f32 / 270f32) + 1f32) / 2f32;
        let mut num76 = ((b2 as f32 / 270f32) + 1f32) / 2f32;
        num74 *= d.scale * 0.9f32;
        num75 *= d.scale * 0.9f32;
        num76 *= d.scale * 0.9f32;
        if d.alpha < 255 {
            d.scale += 0.09f32;
            if d.scale >= 1f32 {
                d.scale = 1f32;
                d.alpha = 255;
            }
        } else {
            if (d.scale as f64) < 0.8 {
                d.scale -= 0.01f32;
            }
            if (d.scale as f64) < 0.5 {
                d.scale -= 0.01f32;
            }
        }
        let num77;
        match t {
            244 => {
                num74 *= 226f32 / 255f32;
                num75 *= 118f32 / 255f32;
                num76 *= 76f32 / 255f32;
                num77 = 0.9f32;
            }
            245 => {
                num74 *= 131f32 / 255f32;
                num75 *= 172f32 / 255f32;
                num76 *= 173f32 / 255f32;
                num77 = 1f32;
            }
            246 => {
                num74 *= 0.8f32;
                num75 *= 181f32 / 255f32;
                num76 *= 72f32 / 255f32;
                num77 = 1.1f32;
            }
            _ => {
                num74 *= 0.6f32;
                num75 *= 172f32 / 255f32;
                num76 *= 185f32 / 255f32;
                num77 = 1.2f32;
            }
        }
        num74 *= num77;
        num75 *= num77;
        num76 *= num77;
        if !d.no_light_emittance {
            add_light_at(world, d.position, num74, num75, num76);
        }
    } else if t == 43 {
        let d = &mut pool.dust[i];
        d.rotation += 0.1f32 * d.scale;
        let c = world.light_color((d.position.x / 16f32) as i32, (d.position.y / 16f32) as i32);
        let mut num78 = c.r as f32 / 270f32;
        let mut num79 = c.g as f32 / 270f32;
        let mut num80 = c.b as f32 / 270f32;
        let num81 = d.color.r as f32 / 255f32;
        let num82 = d.color.g as f32 / 255f32;
        let num83 = d.color.b as f32 / 255f32;
        num78 *= d.scale * 1.07f32 * num81;
        num79 *= d.scale * 1.07f32 * num82;
        num80 *= d.scale * 1.07f32 * num83;
        if d.alpha < 255 {
            d.scale += 0.09f32;
            if d.scale >= 1f32 {
                d.scale = 1f32;
                d.alpha = 255;
            }
        } else {
            // `(double)dust.scale < 0.8`: the comparison is in double, as in vanilla.
            if (d.scale as f64) < 0.8 {
                d.scale -= 0.01f32;
            }
            if (d.scale as f64) < 0.5 {
                d.scale -= 0.01f32;
            }
        }
        if (num78 as f64) < 0.05 && (num79 as f64) < 0.05 && (num80 as f64) < 0.05 {
            d.active = false;
        } else if !d.no_light_emittance {
            add_light_at(world, d.position, num78, num79, num80);
        }
        if let CustomData::Player(p) = d.custom_data {
            let pl = world.player(p);
            d.position = follow_delta(d.position, pl.position, pl.old_position);
        }
    } else if matches!(t, 15 | 57 | 58 | 274 | 292) {
        let d = &mut pool.dust[i];
        d.velocity.y *= 0.98f32;
        d.velocity.x *= 0.98f32;
        if !d.no_light_emittance {
            let mut num84 = d.scale;
            if t != 15 {
                num84 = d.scale * 0.8f32;
            }
            if d.no_light {
                d.velocity *= 0.95f32;
            }
            num84 = clamp_to(num84, 1f32);
            if t == 15 {
                add_light_at(world, d.position, num84 * 0.45f32, num84 * 0.55f32, num84);
            } else if t == 57 {
                add_light_at(world, d.position, num84 * 0.95f32, num84 * 0.95f32, num84 * 0.45f32);
            } else if t == 58 {
                add_light_at(world, d.position, num84, num84 * 0.55f32, num84 * 0.75f32);
            }
        }
    } else if t == 204 {
        let d = &mut pool.dust[i];
        if d.fade_in > d.scale {
            d.scale += 0.02f32;
        } else {
            d.scale -= 0.02f32;
        }
        d.velocity *= 0.95f32;
    } else if t == 110 {
        let d = &mut pool.dust[i];
        let num85 = clamp_to(d.scale * 0.1f32, 1f32);
        add_light_at(world, d.position, num85 * 0.2f32, num85, num85 * 0.5f32);
    } else if t == 111 {
        let d = &mut pool.dust[i];
        let num86 = clamp_to(d.scale * 0.125f32, 1f32);
        add_light_at(world, d.position, num86 * 0.2f32, num86 * 0.7f32, num86);
    } else if t == 112 {
        let d = &mut pool.dust[i];
        let num87 = clamp_to(d.scale * 0.1f32, 1f32);
        add_light_at(world, d.position, num87 * 0.8f32, num87 * 0.2f32, num87 * 0.8f32);
    } else if t == 113 {
        let d = &mut pool.dust[i];
        let num88 = clamp_to(d.scale * 0.1f32, 1f32);
        add_light_at(world, d.position, num88 * 0.2f32, num88 * 0.3f32, num88 * 1.3f32);
    } else if t == 114 {
        let d = &mut pool.dust[i];
        let num89 = clamp_to(d.scale * 0.1f32, 1f32);
        add_light_at(world, d.position, num89 * 1.2f32, num89 * 0.5f32, num89 * 0.4f32);
    } else if t == 311 {
        let d = &mut pool.dust[i];
        let num90 = clamp_to(d.scale * 0.1f32, 1f32);
        add_torch_at(world, d.position, 16, num90);
    } else if t == 312 {
        let d = &mut pool.dust[i];
        let num91 = clamp_to(d.scale * 0.1f32, 1f32);
        add_torch_at(world, d.position, 9, num91);
    } else if t == 313 {
        let d = &mut pool.dust[i];
        let num92 = clamp_to(d.scale * 0.25f32, 1f32);
        add_light_at(world, d.position, num92 * 1f32, num92 * 0.8f32, num92 * 0.6f32);
    } else if t == 66 {
        let d = &mut pool.dust[i];
        if d.velocity.x < 0f32 {
            d.rotation -= 1f32;
        } else {
            d.rotation += 1f32;
        }
        d.velocity.y *= 0.98f32;
        d.velocity.x *= 0.98f32;
        d.scale += 0.02f32;
        // vanilla's `dust.type != 15` is always true in the type-66 block, so the factor is 0.8
        let num93 = clamp_to(d.scale * 0.8f32, 1f32);
        let (r, g, b) = (d.color.r as f32 / 255f32, d.color.g as f32 / 255f32, d.color.b as f32 / 255f32);
        add_light_at(world, d.position, num93 * r, num93 * g, num93 * b);
    } else if t == 267 {
        let d = &mut pool.dust[i];
        if d.velocity.x < 0f32 {
            d.rotation -= 1f32;
        } else {
            d.rotation += 1f32;
        }
        if let CustomData::Player(p) = d.custom_data {
            let pl = world.player(p);
            d.position = follow_delta(d.position, pl.position, pl.old_position);
        }
        d.velocity.y *= 0.98f32;
        d.velocity.x *= 0.98f32;
        d.scale += 0.02f32;
        let num94 = clamp_to(d.scale * 0.8f32, 1f32);
        if d.no_light {
            d.no_light = false;
        }
        if !d.no_light && !d.no_light_emittance {
            let (r, g, b) = (d.color.r as f32 / 255f32, d.color.g as f32 / 255f32, d.color.b as f32 / 255f32);
            add_light_at(world, d.position, num94 * r, num94 * g, num94 * b);
        }
    } else if matches!(t, 20 | 21 | 231) {
        let d = &mut pool.dust[i];
        d.scale += 0.005f32;
        d.velocity.y *= 0.94f32;
        d.velocity.x *= 0.94f32;
        let mut num95 = clamp_to(d.scale * 0.8f32, 1f32);
        if t == 21 && !d.no_light_emittance {
            num95 = d.scale * 0.4f32;
            add_light_at(world, d.position, num95 * 0.8f32, num95 * 0.3f32, num95);
        } else if t == 231 {
            num95 = d.scale * 0.4f32;
            add_light_at(world, d.position, num95, num95 * 0.5f32, num95 * 0.3f32);
        } else {
            // type 20, and type 21 with `noLightEmittance` set: the default light (vanilla has no outer check here)
            add_light_at(world, d.position, num95 * 0.3f32, num95 * 0.6f32, num95);
        }
    } else if t == 27 || t == 45 {
        let me = world.my_player();
        let mp = world.player(me);
        let d = &mut pool.dust[i];
        if t == 27 && d.fade_in >= 100f32 {
            // `(double)` comparisons, as in vanilla
            if (d.scale as f64) >= 1.5 {
                d.scale -= 0.01f32;
            } else {
                d.scale -= 0.05f32;
            }
            if (d.scale as f64) <= 0.5 {
                d.scale -= 0.05f32;
            }
            if (d.scale as f64) <= 0.25 {
                d.scale -= 0.05f32;
            }
        }
        d.velocity *= 0.94f32;
        d.scale += 0.002f32;
        let mut num96 = d.scale;
        if d.no_light {
            num96 *= 0.1f32;
            d.scale -= 0.06f32;
            if d.scale < 1f32 {
                d.scale -= 0.06f32;
            }
            if mp.wet {
                d.position += mp.velocity * 0.5f32;
            } else {
                d.position += mp.velocity;
            }
        }
        num96 = clamp_to(num96, 1f32);
        add_light_at(world, d.position, num96 * 0.6f32, num96 * 0.2f32, num96);
    } else if matches!(t, 55 | 56 | 73 | 74) {
        let d = &mut pool.dust[i];
        d.velocity *= 0.98f32;
        if !d.no_light_emittance {
            let mut num97 = d.scale * 0.8f32;
            if t == 55 {
                num97 = clamp_to(num97, 1f32);
                add_light_at(world, d.position, num97, num97, num97 * 0.6f32);
            } else if t == 73 {
                num97 = clamp_to(num97, 1f32);
                add_light_at(world, d.position, num97, num97 * 0.35f32, num97 * 0.5f32);
            } else if t == 74 {
                num97 = clamp_to(num97, 1f32);
                add_light_at(world, d.position, num97 * 0.35f32, num97, num97 * 0.5f32);
            } else {
                num97 = d.scale * 1.2f32;
                num97 = clamp_to(num97, 1f32);
                add_light_at(world, d.position, num97 * 0.35f32, num97 * 0.5f32, num97);
            }
        }
    } else if matches!(t, 71 | 72) {
        let d = &mut pool.dust[i];
        d.velocity *= 0.98f32;
        let num98 = clamp_to(d.scale, 1f32);
        add_light_at(world, d.position, num98 * 0.2f32, 0f32, num98 * 0.1f32);
    } else if t == 76 {
        pool.statics.snow_dust += 1;
        let y = world.player(world.my_player()).velocity.y;
        let d = &mut pool.dust[i];
        d.scale += 0.009f32;
        if y > 0f32 && d.fade_in == 0f32 && d.velocity.y < y {
            d.velocity.y = cs_lerp(d.velocity.y, y, 0.04f32);
        }
        if !d.no_light && y > 0f32 {
            d.position.y += world.player(world.my_player()).velocity.y * 0.2f32;
        }
        if solid_collision(&*world, d.position - Vec2::new(5f32, 5f32), 10, 10) && d.fade_in == 0f32 {
            d.scale *= 0.9f32;
            d.velocity *= 0.25f32;
        }
    } else if t == 270 {
        let d = &mut pool.dust[i];
        d.velocity *= 1.0050251f32;
        d.scale += 0.01f32;
        d.rotation = 0f32;
        if solid_collision(&*world, d.position - Vec2::new(5f32, 5f32), 10, 10) && d.fade_in == 0f32 {
            d.scale *= 0.95f32;
            d.velocity *= 0.25f32;
        } else {
            d.velocity.y = ((d.position.x * 0.0043982295f32) as f64).sin() as f32 * 2f32;
            d.velocity.y -= 3f32;
            d.velocity.y /= 20f32;
        }
    } else if t == 271 {
        let d = &mut pool.dust[i];
        d.velocity *= 1.0050251f32;
        d.scale += 0.003f32;
        d.rotation = 0f32;
        d.velocity.y -= 4f32;
        d.velocity.y /= 6f32;
    } else if t == 268 {
        pool.statics.sandstorm_count += 1;
        let y2 = world.player(world.my_player()).velocity.y;
        let d = &mut pool.dust[i];
        d.velocity *= 1.0050251f32;
        d.scale += 0.01f32;
        if !env.sandstorm_visuals {
            d.scale -= 0.05f32;
        }
        d.rotation = 0f32;
        if y2 > 0f32 && d.fade_in == 0f32 && d.velocity.y < y2 {
            d.velocity.y = cs_lerp(d.velocity.y, y2, 0.04f32);
        }
        if !d.no_light && y2 > 0f32 {
            d.position.y += y2 * 0.2f32;
        }
        if solid_collision(&*world, d.position - Vec2::new(5f32, 5f32), 10, 10) && d.fade_in == 0f32 {
            d.scale *= 0.9f32;
            d.velocity *= 0.25f32;
        } else {
            d.velocity.y = ((d.position.x * 0.0043982295f32) as f64).sin() as f32 * 2f32;
            d.velocity.y += 3f32;
        }
    } else if !pool.dust[i].no_gravity && !matches!(t, 41 | 44 | 309) && !in_chain_from_235(t) {
        let d = &mut pool.dust[i];
        if t == 107 {
            d.velocity *= 0.9f32;
        } else {
            d.velocity.y += 0.1f32;
        }
    }
    // a separate `if` in vanilla (after the chain above), not part of it
    if (t == 5 || t == 273) && pool.dust[i].no_gravity {
        pool.dust[i].scale -= 0.04f32;
    }
}

/// The type blocks 308 to 70 (`Dust.cs` 1904-2077), in vanilla's order: the sand/grass group, the chain of 35/152/
/// 67/92/185/107/34, and the standalone lights of 68 and 70. Continues [`update_dust_blocks_from_159`].
#[cfg_attr(not(test), allow(dead_code))]
fn update_dust_blocks_308_to_70(d: &mut Dust, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    let t = d.kind;
    if matches!(t, 308 | 33 | 52 | 266 | 98..=105 | 123 | 288) {
        if d.velocity.x == 0f32 {
            if solid_collision(&*world, d.position, 2, 2) {
                d.scale = 0f32;
            }
            d.rotation += 0.5f32;
            d.scale -= 0.01f32;
        }
        if world.wet_collision(Vec2::new(d.position.x, d.position.y), 4, 4) {
            d.alpha += 20;
            d.scale -= 0.1f32;
        }
        d.alpha += 2;
        d.scale -= 0.005f32;
        if d.alpha > 255 {
            d.scale = 0f32;
        }
        if d.velocity.y > 4f32 {
            d.velocity.y = 4f32;
        }
        if d.no_gravity {
            if d.velocity.x < 0f32 {
                d.rotation -= 0.2f32;
            } else {
                d.rotation += 0.2f32;
            }
            d.scale += 0.03f32;
            d.velocity.x *= 1.05f32;
            d.velocity.y += 0.15f32;
        }
    }
    if t == 35 && d.no_gravity {
        d.scale += 0.03f32;
        if d.scale < 1f32 {
            d.velocity.y += 0.075f32;
        }
        d.velocity.x *= 1.08f32;
        if d.velocity.x > 0f32 {
            d.rotation += 0.01f32;
        } else {
            d.rotation -= 0.01f32;
        }
        let mut num99 = d.scale * 0.6f32;
        if num99 > 1f32 {
            num99 = 1f32;
        }
        world.add_light(
            (d.position.x / 16f32) as i32,
            (d.position.y / 16f32 + 1f32) as i32,
            num99,
            num99 * 0.3f32,
            num99 * 0.1f32,
        );
    } else if t == 152 && d.no_gravity {
        d.scale += 0.03f32;
        if d.scale < 1f32 {
            d.velocity.y += 0.075f32;
        }
        d.velocity.x *= 1.08f32;
        if d.velocity.x > 0f32 {
            d.rotation += 0.01f32;
        } else {
            d.rotation -= 0.01f32;
        }
    } else if t == 67 || t == 92 {
        let mut num100 = d.scale;
        if num100 > 1f32 {
            num100 = 1f32;
        }
        if d.no_light {
            num100 *= 0.1f32;
        }
        add_light_at(world, d.position, 0f32, num100 * 0.8f32, num100);
    } else if t == 185 {
        let mut num101 = d.scale;
        if num101 > 1f32 {
            num101 = 1f32;
        }
        if d.no_light {
            num101 *= 0.1f32;
        }
        add_light_at(world, d.position, num101 * 0.1f32, num101 * 0.7f32, num101);
    } else if t == 107 {
        let mut num102 = d.scale * 0.5f32;
        if num102 > 1f32 {
            num102 = 1f32;
        }
        if !d.no_light_emittance {
            add_light_at(world, d.position, num102 * 0.1f32, num102, num102 * 0.4f32);
        }
    } else if t == 34 || t == 35 || t == 152 {
        if !world.wet_collision(Vec2::new(d.position.x, d.position.y - 8f32), 4, 4) {
            d.scale = 0f32;
        } else {
            d.alpha += rng.next_max(2);
            if d.alpha > 255 {
                d.scale = 0f32;
            }
            d.velocity.y = -0.5f32;
            if t == 34 {
                d.scale += 0.005f32;
            } else {
                d.alpha += 1;
                d.scale -= 0.01f32;
                d.velocity.y = -0.2f32;
            }
            d.velocity.x += rng.next_range(-10, 10) as f32 * 0.002f32;
            if (d.velocity.x as f64) < -0.25 {
                d.velocity.x = -0.25f32;
            }
            if (d.velocity.x as f64) > 0.25 {
                d.velocity.x = 0.25f32;
            }
        }
        if t == 35 {
            let mut num103 = d.scale * 0.3f32 + 0.4f32;
            if num103 > 1f32 {
                num103 = 1f32;
            }
            add_light_at(world, d.position, num103, num103 * 0.5f32, num103 * 0.3f32);
        }
    }
    if t == 68 {
        let mut num104 = d.scale * 0.3f32;
        if num104 > 1f32 {
            num104 = 1f32;
        }
        add_light_at(world, d.position, num104 * 0.1f32, num104 * 0.2f32, num104);
    }
    if t == 70 {
        let mut num105 = d.scale * 0.3f32;
        if num105 > 1f32 {
            num105 = 1f32;
        }
        add_light_at(world, d.position, num105 * 0.5f32, 0f32, num105);
    }
}

/// The type blocks 41 to the fade-in (`Dust.cs` 2078-2199): the 41/44 velocity jitter, the 322 shrink, the spin, and
/// the `fadeIn` step (the 235 pull towards its player, the 46/213/260 steps). Continues [`update_dust_blocks_308_to_70`].
#[cfg_attr(not(test), allow(dead_code))]
fn update_dust_blocks_41_to_fade(d: &mut Dust, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    let t = d.kind;
    if t == 41 {
        d.velocity.x += rng.next_range(-10, 11) as f32 * 0.01f32;
        d.velocity.y += rng.next_range(-10, 11) as f32 * 0.01f32;
        if (d.velocity.x as f64) > 0.75 {
            d.velocity.x = 0.75f32;
        }
        if (d.velocity.x as f64) < -0.75 {
            d.velocity.x = -0.75f32;
        }
        if (d.velocity.y as f64) > 0.75 {
            d.velocity.y = 0.75f32;
        }
        if (d.velocity.y as f64) < -0.75 {
            d.velocity.y = -0.75f32;
        }
        d.scale += 0.007f32;
        let mut num106 = d.scale * 0.7f32;
        if num106 > 1f32 {
            num106 = 1f32;
        }
        add_light_at(world, d.position, num106 * 0.4f32, num106 * 0.9f32, num106);
    } else if t == 44 {
        d.velocity.x += rng.next_range(-10, 11) as f32 * 0.003f32;
        d.velocity.y += rng.next_range(-10, 11) as f32 * 0.003f32;
        if (d.velocity.x as f64) > 0.35 {
            d.velocity.x = 0.35f32;
        }
        if (d.velocity.x as f64) < -0.35 {
            d.velocity.x = -0.35f32;
        }
        if (d.velocity.y as f64) > 0.35 {
            d.velocity.y = 0.35f32;
        }
        if (d.velocity.y as f64) < -0.35 {
            d.velocity.y = -0.35f32;
        }
        d.scale += 0.0085f32;
        let mut num107 = d.scale * 0.7f32;
        if num107 > 1f32 {
            num107 = 1f32;
        }
        add_light_at(world, d.position, num107 * 0.7f32, num107, num107 * 0.8f32);
    } else if t != 304 {
        d.velocity.x *= 0.99f32;
    }
    if t == 322 && !d.no_gravity {
        d.scale *= 0.98f32;
    }
    if t != 79 && t != 268 && t != 304 {
        d.rotation += d.velocity.x * 0.5f32;
    }
    if d.fade_in > 0f32 && d.fade_in < 100f32 {
        if t == 235 {
            d.scale += 0.007f32;
            let num108 = d.fade_in as i32 - 1;
            if (0..=255).contains(&num108) {
                let center = world.player(num108 as usize).center;
                let mut v = d.position - center;
                let mut num109 = v.length();
                num109 = 100f32 - num109;
                if num109 > 0f32 {
                    d.scale -= num109 * 0.0015f32;
                }
                v.normalize();
                let num110 = (1f32 - d.scale) * 20f32;
                let s = 0f32 - num110;
                v *= s;
                // `(dust.velocity * 4f + vector6) / 5f`, per component
                d.velocity = Vec2::new((d.velocity.x * 4f32 + v.x) / 5f32, (d.velocity.y * 4f32 + v.y) / 5f32);
            }
        } else if t == 46 {
            d.scale += 0.1f32;
        } else if t == 213 || t == 260 {
            d.scale += 0.1f32;
        } else {
            d.scale += 0.03f32;
        }
        if d.scale > d.fade_in {
            d.fade_in = 0f32;
        }
    } else if t != 304 {
        if t == 213 || t == 260 {
            d.scale -= 0.2f32;
        } else {
            d.scale -= 0.01f32;
        }
    }
}

/// `Dust.cs` 2200-2370: the chain that starts at the 130-134 block and holds 278, 219-223, 226, 331 and 272, and its
/// final `else if (type != 304 && noGravity)`. Continues [`update_dust_blocks_41_to_fade`].
#[cfg_attr(not(test), allow(dead_code))]
fn update_dust_blocks_130_to_272(d: &mut Dust, world: &mut impl DustWorld, _rng: &mut UnifiedRandom) {
    let t = d.kind;
    if (130..=134).contains(&t) {
        let mut num111 = d.scale;
        if num111 > 1f32 {
            num111 = 1f32;
        }
        if t == 130 {
            add_light_at(world, d.position, num111 * 1f32, num111 * 0.5f32, num111 * 0.4f32);
        }
        if t == 131 {
            add_light_at(world, d.position, num111 * 0.4f32, num111 * 1f32, num111 * 0.6f32);
        }
        if t == 132 {
            add_light_at(world, d.position, num111 * 0.3f32, num111 * 0.5f32, num111 * 1f32);
        }
        if t == 133 {
            add_light_at(world, d.position, num111 * 0.9f32, num111 * 0.9f32, num111 * 0.3f32);
        }
        if d.no_gravity {
            d.velocity *= 0.93f32;
            if d.fade_in == 0f32 {
                d.scale += 0.0025f32;
            }
        } else if t == 131 {
            d.velocity *= 0.98f32;
            d.velocity.y -= 0.1f32;
            d.scale += 0.0025f32;
        } else {
            d.velocity *= 0.95f32;
            d.scale -= 0.0025f32;
        }
    } else if t == 278 {
        let mut num112 = d.scale;
        if num112 > 1f32 {
            num112 = 1f32;
        }
        if !d.no_light && !d.no_light_emittance {
            let c = d.color;
            let r = c.r as f32 / 255f32 * num112;
            let g = c.g as f32 / 255f32 * num112;
            let b = c.b as f32 / 255f32 * num112;
            add_light_at(world, d.position, r, g, b);
        }
        if d.no_gravity {
            d.velocity *= 0.93f32;
            if d.fade_in == 0f32 {
                d.scale += 0.0025f32;
            }
        } else {
            d.velocity *= 0.95f32;
            d.scale -= 0.0025f32;
        }
        if world_solid_tile_safely(&*world, d.position) && d.fade_in == 0f32 && !d.no_gravity {
            d.scale *= 0.9f32;
            d.velocity *= 0.25f32;
        }
    } else if (219..=223).contains(&t) {
        let mut num113 = d.scale;
        if num113 > 1f32 {
            num113 = 1f32;
        }
        if !d.no_light {
            match t {
                219 => add_light_at(world, d.position, num113 * 1f32, num113 * 0.5f32, num113 * 0.4f32),
                220 => add_light_at(world, d.position, num113 * 0.4f32, num113 * 1f32, num113 * 0.6f32),
                221 => add_light_at(world, d.position, num113 * 0.3f32, num113 * 0.5f32, num113 * 1f32),
                222 => add_light_at(world, d.position, num113 * 0.9f32, num113 * 0.9f32, num113 * 0.3f32),
                _ => {}
            }
        }
        if d.no_gravity {
            d.velocity *= 0.93f32;
            if d.fade_in == 0f32 {
                d.scale += 0.0025f32;
            }
        }
        d.velocity.x *= 0.97f32;
        d.velocity.y *= 0.99f32;
        d.scale -= 0.0025f32;
        if let CustomData::Player(p) = d.custom_data {
            let pl = world.player(p);
            d.position = follow_delta(d.position, pl.position, pl.old_position);
        }
    } else if t == 226 {
        let mut num114 = d.scale;
        if num114 > 1f32 {
            num114 = 1f32;
        }
        if !d.no_light {
            add_light_at(world, d.position, num114 * 0.2f32, num114 * 0.7f32, num114 * 1f32);
        }
        if d.no_gravity {
            d.velocity *= 0.93f32;
            if d.fade_in == 0f32 {
                d.scale += 0.0025f32;
            }
        }
        d.velocity.x *= 0.97f32;
        d.velocity.y *= 0.99f32;
        if let CustomData::Player(p) = d.custom_data {
            let pl = world.player(p);
            d.position = follow_delta(d.position, pl.position, pl.old_position);
        }
        if let CustomData::Color(c) = d.custom_data {
            if !d.no_light_emittance {
                add_light_at(
                    world,
                    d.position,
                    num114 * c.r as f32 / 255f32,
                    num114 * c.g as f32 / 255f32,
                    num114 * c.b as f32 / 255f32,
                );
            }
        }
        d.scale -= 0.01f32;
    } else if t == 331 {
        let mut num115 = d.scale;
        if num115 > 1f32 {
            num115 = 1f32;
        }
        if d.no_gravity {
            d.velocity *= 0.93f32;
            if d.fade_in == 0f32 {
                d.scale += 0.0025f32;
            }
        }
        d.velocity.x *= 0.97f32;
        d.velocity.y *= 0.99f32;
        let c = d.color;
        if !d.no_light_emittance {
            add_light_at(
                world,
                d.position,
                num115 * c.r as f32 / 255f32,
                num115 * c.g as f32 / 255f32,
                num115 * c.b as f32 / 255f32,
            );
        }
        d.scale -= 0.01f32;
    } else if t == 272 {
        let mut num116 = d.scale;
        if num116 > 1f32 {
            num116 = 1f32;
        }
        if !d.no_light {
            add_light_at(world, d.position, num116 * 0.5f32, num116 * 0.2f32, num116 * 0.8f32);
        }
        if d.no_gravity {
            d.velocity *= 0.93f32;
            if d.fade_in == 0f32 {
                d.scale += 0.0025f32;
            }
        }
        d.velocity.x *= 0.97f32;
        d.velocity.y *= 0.99f32;
        match d.custom_data {
            CustomData::Player(p) => {
                let pl = world.player(p);
                d.position = follow_delta(d.position, pl.position, pl.old_position);
            }
            CustomData::Npc(n) => {
                let npc = world.npc(n);
                d.position = follow_delta(d.position, npc.position, npc.old_position);
            }
            _ => {}
        }
        d.scale -= 0.01f32;
    } else if t != 304 && d.no_gravity {
        d.velocity *= 0.92f32;
        if d.fade_in == 0f32 {
            d.scale -= 0.04f32;
        }
    }
}

/// `Framing.GetTileSafely(position)` read by `WorldGen.SolidTile`: an out-of-world position reads an empty tile.
fn world_solid_tile_safely(world: &impl DustWorld, position: Vec2) -> bool {
    let x = (position.x / 16f32) as i32;
    let y = (position.y / 16f32) as i32;
    let t = if x < 0 || y < 0 || x >= world.max_tiles_x() || y >= world.max_tiles_y() {
        TileFlags::default()
    } else {
        world.tile(x, y).unwrap_or_default()
    };
    // WorldGen.SolidTile(Tile): nactive && tileSolid && !tileSolidTop && !halfBrick && slope == 0
    t.active && !t.in_active && t.solid && !t.solid_top && !t.half_brick && t.slope == 0
}

/// The end of vanilla's per-dust body (`Dust.cs` 2420-2460): the fall-off below the screen, the scale steps and the
/// threshold kill for the `dCount` levels. `d_count` is `dCount` as it stands in the pass (a float, compared as a
/// double against the double literals, as in the C#). Continues [`update_dust_blocks_130_to_272`].
#[cfg_attr(not(test), allow(dead_code))]
fn update_dust_tail(d: &mut Dust, env: &DustEnv, d_count: f32) {
    if d.position.y > env.screen_position.y + env.screen_height as f32 {
        d.active = false;
    }
    let mut num117 = 0.1f32;
    let dc = d_count as f64;
    if dc == 0.5 {
        d.scale -= 0.001f32;
    }
    if dc == 0.6 {
        d.scale -= 0.0025f32;
    }
    if dc == 0.7 {
        d.scale -= 0.005f32;
    }
    if dc == 0.8 {
        d.scale -= 0.01f32;
    }
    if dc == 0.9 {
        d.scale -= 0.02f32;
    }
    if dc == 0.5 {
        num117 = 0.11f32;
    }
    if dc == 0.6 {
        num117 = 0.13f32;
    }
    if dc == 0.7 {
        num117 = 0.16f32;
    }
    if dc == 0.8 {
        num117 = 0.22f32;
    }
    if dc == 0.9 {
        num117 = 0.25f32;
    }
    if d.scale < num117 {
        d.active = false;
    }
}

/// One active slot of the pass: the blocks ported so far, in vanilla's order, then the body's tail.
#[cfg_attr(not(test), allow(dead_code))]
fn update_dust_slot(pool: &mut DustPool, i: usize, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    update_dust_blocks_partial(pool, i, env, world, rng);
    let d_count = pool.statics.d_count;
    let d = &mut pool.dust[i];
    update_dust_blocks_308_to_70(d, world, rng);
    update_dust_blocks_41_to_fade(d, world, rng);
    update_dust_blocks_130_to_272(d, world, rng);
    update_dust_tail(d, env, d_count);
}

/// Vanilla's `UpdateDust` (`Dust.cs` 423-2,496): one pass over the pool. Does nothing on a server (`Main.netMode == 2`).
/// Resets the head counters, then for each slot below `Main.maxDustToDraw` skips the inactive ones, counts the active
/// ones into `dCount` and runs the body; the slots at or above it are switched off. Then `dCount` is set from the
/// count `num`, which vanilla never increments, so it is 0 after every pass (unless `maxDustToDraw` is negative).
///
/// The dummy slot (index `capacity`) is never visited, as in vanilla (the loop runs to 6,000).
#[cfg_attr(not(test), allow(dead_code))]
pub fn update_dust(pool: &mut DustPool, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    if env.server {
        return;
    }
    begin_update(&mut pool.statics);
    for i in 0..pool.capacity() {
        if (i as i64) < env.max_dust_to_draw as i64 {
            if !pool.dust[i].active {
                continue;
            }
            pool.statics.d_count += 1f32;
            let d = &mut pool.dust[i];
            if d.first_frame && env.child_safety_enabled && dangerous(d.kind) {
                if rng.draw_max(2) == 0 {
                    into_smoke(d, rng);
                } else {
                    d.active = false;
                }
            }
            update_dust_slot(pool, i, env, world, rng);
        } else {
            pool.dust[i].active = false;
        }
    }
    // `int num = 0` at the head, never incremented in vanilla's UpdateDust (`num118 = num`).
    let num118 = 0i32;
    let max = env.max_dust_to_draw as f64;
    pool.statics.d_count = if num118 as f64 > max * 0.9 {
        0.9
    } else if num118 as f64 > max * 0.8 {
        0.8
    } else if num118 as f64 > max * 0.7 {
        0.7
    } else if num118 as f64 > max * 0.6 {
        0.6
    } else if num118 as f64 > max * 0.5 {
        0.5
    } else {
        0.0
    };
}


/// `Dust.CloneDust(Dust rf)` on the pool slot `source` (vanilla's `CloneDust(int dustIndex)` reads `Main.dust[i]`).
/// Returns the slot of the copy, or `source` itself when the source's `dustIndex` is `maxDustToDraw` (vanilla returns
/// `rf`). The copy is `NewDust(rf.position, 0, 0, rf.type)` with the fields vanilla copies, then `DustExt` (the mod
/// slot, copied here by design; see the module doc). A full pool spawns into the dummy slot, which the copy fills, as
/// vanilla's `Main.dust[6000]` does. The copy reads the source after the spawn, as vanilla's `rf` does.
pub fn clone_dust(pool: &mut DustPool, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom, source: usize) -> usize {
    if pool.dust[source].dust_index == env.max_dust_to_draw {
        return source;
    }
    let (position, kind) = (pool.dust[source].position, pool.dust[source].kind);
    let num = new_dust(pool, env, world, rng, Spawn::at(position, kind));
    let rf = pool.dust[source].clone();
    let obj = &mut pool.dust[num];
    obj.position = rf.position;
    obj.velocity = rf.velocity;
    obj.fade_in = rf.fade_in;
    obj.no_gravity = rf.no_gravity;
    obj.scale = rf.scale;
    obj.rotation = rf.rotation;
    obj.no_light = rf.no_light;
    obj.active = rf.active;
    obj.kind = rf.kind;
    obj.color = rf.color;
    obj.alpha = rf.alpha;
    obj.frame = rf.frame;
    obj.shader = rf.shader;
    obj.custom_data = rf.custom_data;
    obj.ext = rf.ext;
    num
}

/// `Dust.QuickDust(Vector2 pos, Color color)`: a `NewDust` of type 267 at `pos`, still and unlit, with `fadeIn` 1.
/// Returns the slot.
pub fn quick_dust(pool: &mut DustPool, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom, pos: Vec2, color: Color) -> usize {
    let num = new_dust(pool, env, world, rng, Spawn::at(pos, 267));
    let obj = &mut pool.dust[num];
    obj.position = pos;
    obj.velocity = Vec2::ZERO;
    obj.fade_in = 1f32;
    obj.no_light = true;
    obj.no_gravity = true;
    obj.color = color;
    num
}

/// `Dust.QuickDust(int x, int y, Color)` and `QuickDust(Point, Color)`: the tile's world position,
/// `Point.ToWorldCoordinates()` (`x * 16 + 8`, `y * 16 + 8`).
pub fn quick_dust_tile(pool: &mut DustPool, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom, x: i32, y: i32, color: Color) -> usize {
    let pos = Vec2::new(x as f32 * 16f32 + 8f32, y as f32 * 16f32 + 8f32);
    quick_dust(pool, env, world, rng, pos, color)
}

/// `Dust.QuickDustSmall(Vector2 pos, Color color, bool floorPositionValues)`: a `QuickDust` with `fadeIn` 0 and scale
/// 0.35; with `floor_position_values` the position is floored per component (`Vector2.Floor`).
pub fn quick_dust_small(pool: &mut DustPool, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom, pos: Vec2, color: Color, floor_position_values: bool) -> usize {
    let num = quick_dust(pool, env, world, rng, pos, color);
    let dust = &mut pool.dust[num];
    dust.fade_in = 0f32;
    dust.scale = 0.35f32;
    if floor_position_values {
        dust.position = Vec2::new(dust.position.x.floor(), dust.position.y.floor());
    }
    num
}

/// `Dust.QuickDustLine(start, end, splits, color)`: a scale-0.3 `QuickDust` at each end, and one at each
/// `Vector2.Lerp(start, end, t)` for `t` = 0, 1/splits, 2/splits, ... while `t < 1` (the float accumulation of the C#
/// loop, so a split count that is not exact in binary adds a step at a rounded `t`).
pub fn quick_dust_line(pool: &mut DustPool, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom, start: Vec2, end: Vec2, splits: f32, color: Color) {
    let set_scale = |pool: &mut DustPool, n: usize| pool.dust[n].scale = 0.3f32;
    let n = quick_dust(pool, env, world, rng, start, color);
    set_scale(pool, n);
    let n = quick_dust(pool, env, world, rng, end, color);
    set_scale(pool, n);
    let step = 1f32 / splits;
    let mut num2 = 0f32;
    while num2 < 1f32 {
        let p = Vec2::new(cs_lerp(start.x, end.x, num2), cs_lerp(start.y, end.y, num2));
        let n = quick_dust(pool, env, world, rng, p, color);
        set_scale(pool, n);
        num2 += step;
    }
}

/// `int n = NewDust(pos, width, height, type); Main.dust[n].noGravity = true; Main.dust[n].scale = dust.scale * factor;`, where `dust` is `Main.dust[i]` read after the spawn (so a spawn into slot `i` is seen, as
/// in vanilla).
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(test), allow(dead_code))]
fn spawn_child(
    pool: &mut DustPool,
    i: usize,
    env: &DustEnv,
    world: &mut impl DustWorld,
    rng: &mut UnifiedRandom,
    pos: Vec2,
    width: i32,
    height: i32,
    kind: i32,
    factor: f32,
) {
    let spawn = Spawn { width, height, ..Spawn::at(pos, kind) };
    let n = new_dust(pool, env, world, rng, spawn);
    pool.dust[n].no_gravity = true;
    pool.dust[n].scale = pool.dust[i].scale * factor;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world with no tiles, no light and no liquid (WetCollision is false), for the spawn tests.
    #[derive(Default)]
    struct FakeWorld {
        lights: Vec<(i32, i32, f32, f32, f32)>,
    }

    impl DustWorld for FakeWorld {
        fn max_tiles_x(&self) -> i32 { 4200 }
        fn max_tiles_y(&self) -> i32 { 1200 }
        fn tile(&self, _x: i32, _y: i32) -> Option<TileFlags> { Some(TileFlags::default()) }
        fn light_color(&self, _x: i32, _y: i32) -> Color { Color::default() }
        fn wet_collision(&mut self, _p: Vec2, _w: i32, _h: i32) -> bool { false }
        fn my_player(&self) -> usize { 0 }
        fn player(&self, _i: usize) -> PlayerView { PlayerView::default() }
        fn projectile(&self, _i: usize) -> ProjectileView { ProjectileView::default() }
        fn npc(&self, _i: usize) -> NpcView { NpcView::default() }
        fn add_light(&mut self, i: i32, j: i32, r: f32, g: f32, b: f32) { self.lights.push((i, j, r, g, b)); }
        fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {}
    }

    fn env() -> DustEnv {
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

    #[test]
    fn pool_has_dummy_slot() {
        let pool = DustPool::new(6000);
        assert_eq!(pool.dust.len(), 6001);
        assert_eq!(pool.dummy_index(), 6000);
        assert_eq!(pool.dust[6000].dust_index, 6000);
    }

    #[test]
    fn new_dust_returns_dummy_when_paused_or_off_screen() {
        let mut pool = DustPool::new(6000);
        let mut rng = UnifiedRandom::new(1);
        let mut e = env();
        e.game_paused = true;
        let mut w = FakeWorld::default();
        assert_eq!(new_dust(&mut pool, &e, &mut w, &mut rng, Spawn::at(Vec2::new(100.0, 100.0), 6)), 6000);
        e.game_paused = false;
        assert_eq!(new_dust(&mut pool, &e, &mut w, &mut rng, Spawn::at(Vec2::new(-5000.0, 100.0), 6)), 6000);
        assert!(pool.dust.iter().all(|d| !d.active));
    }

    #[test]
    fn new_dust_spawns_first_free_slot_with_vanilla_fields() {
        let mut pool = DustPool::new(6000);
        let mut rng = UnifiedRandom::new(7);
        let i = new_dust(&mut pool, &env(), &mut FakeWorld::default(), &mut rng, Spawn::at(Vec2::new(200.0, 200.0), 6));
        assert_eq!(i, 0);
        let d = &pool.dust[0];
        assert!(d.active && d.first_frame && !d.no_gravity && !d.no_light);
        assert_eq!(d.kind, 6);
        assert_eq!(d.frame.width, 8);
        assert_eq!(d.frame.x, 60);
        assert_eq!(d.frame.y % 10, 0);
    }

    #[test]
    fn type_tweak_sets_alpha_for_water_dust() {
        let mut pool = DustPool::new(6000);
        let mut rng = UnifiedRandom::new(3);
        let i = new_dust(&mut pool, &env(), &mut FakeWorld::default(), &mut rng, Spawn::at(Vec2::new(200.0, 200.0), 33));
        assert_eq!(pool.dust[i].alpha, 170);
    }

    #[derive(Default)]
    struct Grid {
        tiles: Vec<((i32, i32), TileFlags)>,
    }

    impl DustWorld for Grid {
        fn max_tiles_x(&self) -> i32 { 4200 }
        fn max_tiles_y(&self) -> i32 { 1200 }
        fn tile(&self, x: i32, y: i32) -> Option<TileFlags> {
            Some(self.tiles.iter().find(|(p, _)| *p == (x, y)).map(|(_, f)| *f).unwrap_or_default())
        }
        fn light_color(&self, _x: i32, _y: i32) -> Color { Color::default() }
        fn wet_collision(&mut self, _p: Vec2, _w: i32, _h: i32) -> bool { false }
        fn my_player(&self) -> usize { 0 }
        fn player(&self, _i: usize) -> PlayerView { PlayerView::default() }
        fn projectile(&self, _i: usize) -> ProjectileView { ProjectileView::default() }
        fn npc(&self, _i: usize) -> NpcView { NpcView::default() }
        fn add_light(&mut self, _i: i32, _j: i32, _r: f32, _g: f32, _b: f32) {}
        fn add_light_torch(&mut self, _i: i32, _j: i32, _t: i32, _a: f32) {}
    }

    fn solid() -> TileFlags {
        TileFlags { active: true, solid: true, ..TileFlags::default() }
    }

    #[test]
    fn solid_collision_full_and_half_blocks() {
        let g = Grid { tiles: vec![((10, 10), solid())] };
        // Overlaps the tile (x 160..176, y 160..176).
        assert!(solid_collision(&g, Vec2::new(158.0, 170.0), 4, 4));
        // Just to the right, not touching (x must be < 176 and > 176 - not overlapping at 176).
        assert!(!solid_collision(&g, Vec2::new(176.0, 170.0), 4, 4));
        let half = Grid { tiles: vec![((10, 10), TileFlags { half_brick: true, ..solid() })] };
        // A half brick only covers y 168..176: a box above it (y 160..168) is clear.
        assert!(!solid_collision(&half, Vec2::new(165.0, 150.0), 4, 4));
        assert!(solid_collision(&half, Vec2::new(165.0, 170.0), 4, 4));
    }

    #[test]
    fn vec2_length_and_normalize() {
        let mut v = Vec2::new(3.0, 4.0);
        assert_eq!(v.length(), 5.0);
        v.normalize();
        assert_eq!(v, Vec2::new(0.6, 0.8));
    }
}

#[cfg(test)]
mod block_tests {
    use super::*;

    fn env() -> DustEnv {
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

    /// Runs the per-dust update on a small pool that holds `d` at slot 0, then copies the dust and the statics back.
    fn run_block(d: &mut Dust, s: &mut DustStatics, w: &mut BlockWorld, rng: &mut UnifiedRandom) {
        let mut pool = DustPool::new(4);
        pool.dust[0] = d.clone();
        pool.statics = *s;
        update_dust_blocks_partial(&mut pool, 0, &env(), w, rng);
        *d = pool.dust[0].clone();
        *s = pool.statics;
    }

    /// Runs one slot through the whole per-dust body (the blocks ported so far and the tail), on a small pool.
    fn run_slot(d: &mut Dust, w: &mut BlockWorld, rng: &mut UnifiedRandom) {
        let mut pool = DustPool::new(4);
        pool.dust[0] = d.clone();
        update_dust_slot(&mut pool, 0, &env(), w, rng);
        *d = pool.dust[0].clone();
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    /// A world with one player and one projectile, and a light log.
    #[derive(Default)]
    struct BlockWorld {
        lights: Vec<(i32, i32, f32, f32, f32)>,
        torches: Vec<(i32, i32, i32, f32)>,
        /// What `Lighting.GetColor` returns for every tile.
        light: Color,
        player: PlayerView,
        projectile: ProjectileView,
        /// What `Collision.WetCollision` returns.
        wet: bool,
        tiles: Vec<((i32, i32), TileFlags)>,
    }

    impl DustWorld for BlockWorld {
        fn max_tiles_x(&self) -> i32 { 4200 }
        fn max_tiles_y(&self) -> i32 { 1200 }
        fn tile(&self, x: i32, y: i32) -> Option<TileFlags> {
            Some(self.tiles.iter().find(|(p, _)| *p == (x, y)).map(|(_, f)| *f).unwrap_or_default())
        }
        fn light_color(&self, _x: i32, _y: i32) -> Color { self.light }
        fn wet_collision(&mut self, _p: Vec2, _w: i32, _h: i32) -> bool { self.wet }
        fn my_player(&self) -> usize { 0 }
        fn player(&self, _i: usize) -> PlayerView { self.player }
        fn projectile(&self, _i: usize) -> ProjectileView { self.projectile }
        fn npc(&self, _i: usize) -> NpcView { NpcView::default() }
        fn add_light(&mut self, i: i32, j: i32, r: f32, g: f32, b: f32) { self.lights.push((i, j, r, g, b)); }
        fn add_light_torch(&mut self, i: i32, j: i32, t: i32, a: f32) { self.torches.push((i, j, t, a)); }
    }

    fn dust(kind: i32) -> Dust {
        Dust { kind, scale: 1.0, active: true, ..Dust::default() }
    }

    #[test]
    fn scale_over_ten_kills_and_299_shrinks_before_the_move() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { scale: 11.0, ..dust(300) };
        d.velocity = Vec2::new(1.0, 2.0);
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert!(!d.active);
        // type 300 is an independent `if` (not in the 235 chain), so it also falls: `velocity.Y += 0.1` after the move
        assert_eq!(d.velocity.y, (2.0f32 - 0.01f32) + 0.1f32);
        assert_eq!(d.scale, 11.0 * 0.96);
        assert_eq!(d.position, Vec2::new(1.0, 2.0 - 0.01));
    }

    #[test]
    fn type_35_counts_lava_bubbles() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        run_block(&mut dust(35), &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(s.lava_bubbles, 1);
    }

    #[test]
    fn type_258_grows_and_hangs() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = dust(258);
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert!(d.no_gravity);
        assert_eq!(d.scale, 1.0 + 0.015);
    }

    #[test]
    fn type_309_lights_at_the_position_and_shrinks() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { color: Color::new(255, 0, 255, 0), position: Vec2::new(33.0, 50.0), ..dust(309) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.lights, vec![(2, 3, 1.0, 0.0, 1.0)]);
        assert_eq!(d.scale, 0.97);
    }

    #[test]
    fn type_325_lights_and_follows_its_projectile_only_when_active() {
        let mut w = BlockWorld {
            projectile: ProjectileView { active: true, position: Vec2::new(10.0, 0.0), old_position: Vec2::new(4.0, 0.0) },
            ..BlockWorld::default()
        };
        let mut s = DustStatics::default();
        let mut d = Dust { custom_data: CustomData::Projectile(0), ..dust(325) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.lights.len(), 1);
        assert_eq!(d.position, Vec2::new(6.0, 0.0));
    }

    #[test]
    fn type_263_absorbs_player_and_clears_custom_data() {
        let mut w = BlockWorld {
            player: PlayerView { position: Vec2::new(8.0, 8.0), old_position: Vec2::new(6.0, 8.0), ..PlayerView::default() },
            ..BlockWorld::default()
        };
        let mut s = DustStatics::default();
        let mut d = Dust { custom_data: CustomData::Player(0), position: Vec2::new(0.0, 0.0), ..dust(263) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.position, Vec2::new(2.0, 0.0));
        assert_eq!(d.custom_data, CustomData::None);
    }

    #[test]
    fn type_230_is_pushed_away_from_the_player_centre_and_shrinks_to_distance() {
        let mut w = BlockWorld {
            player: PlayerView { center: Vec2::new(0.0, 0.0), ..PlayerView::default() },
            ..BlockWorld::default()
        };
        let mut s = DustStatics::default();
        let mut d = Dust { position: Vec2::new(30.0, 0.0), custom_data: CustomData::Player(0), ..dust(230) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        // scale 1.0 + 0.02 after the increment; the distance is 30, so the cap is 30 / 24 - 1 = 0.25
        assert_eq!(d.scale, 30f32 / 24f32 - 1f32);
        // velocity -= (1, 0) * (100 / max(50, 30)) = -2 in x
        // type 230 is an independent `if`, so the chain's gravity `else if` also adds 0.1 to y (no noGravity)
        assert_eq!(d.velocity, Vec2::new(-2.0, 0.1));
    }

    #[test]
    fn type_172_light_is_blue_and_green_only() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        run_block(&mut dust(172), &mut s, &mut w, &mut UnifiedRandom::new(1));
        // vanilla multiplies the scaled colour by num18 again: num18 * (num18 * 0.25), num18 * (num18 * 1)
        assert_eq!(w.lights, vec![(0, 0, 0.0, 0.5 * (0.5 * 0.25), 0.5 * 0.5)]);
    }

    #[test]
    fn type_182_turns_and_follows_its_player_once() {
        let mut w = BlockWorld { player: PlayerView { position: Vec2::new(10.0, 10.0), old_position: Vec2::new(9.0, 8.0), ..PlayerView::default() }, ..BlockWorld::default() };
        let mut s = DustStatics::default();
        let mut d = Dust { custom_data: CustomData::Player(0), ..dust(182) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.rotation, 1.0);
        assert_eq!(d.position, Vec2::new(1.0, 2.0));
        assert_eq!(d.custom_data, CustomData::None);
        // scale 1: num22 = 0.25, light (0.25*0.25, 0.25*0.05, 0.25*0.025)
        assert_eq!(w.lights, vec![(0, 0, 0.25 * (0.25 * 1.0), 0.25 * (0.25 * 0.2), 0.25 * (0.25 * 0.1))]);
    }

    #[test]
    fn type_213_and_260_light_is_their_colour_scaled() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { scale: 2.5, rotation: 3.0, ..dust(213) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.rotation, 0.0);
        // num35 = 2.5 / 2.5 * 0.2 = 0.2
        let n = 2.5f32 / 2.5f32 * 0.2f32;
        assert_eq!(w.lights, vec![(0, 0, 1.0 * n, (217f32 / 255f32) * n, (48f32 / 255f32) * n)]);
        let mut w = BlockWorld::default();
        run_block(&mut dust(260), &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.lights.len(), 1);
        // scale 1 here: num35 = 1 / 2.5 * 0.2
        let n = 1f32 / 2.5f32 * 0.2f32;
        assert_eq!(w.lights, vec![(0, 0, 1.0 * n, (48f32 / 255f32) * n, (48f32 / 255f32) * n)]);
    }

    #[test]
    fn type_235_draws_two_numbers_from_the_stream_and_shrinks() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut r = UnifiedRandom::new(9);
        let mut expect = UnifiedRandom::new(9);
        let mut d = dust(235);
        run_block(&mut d, &mut s, &mut w, &mut r);
        expect.next_range(-100, 101);
        expect.next_range(-100, 101);
        assert_eq!(r.next_range(0, 1000), expect.next_range(0, 1000));
        assert_eq!(d.scale, 1.0 - 0.01);
    }

    #[test]
    fn type_75_float_custom_data_scales_its_torch_light() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { custom_data: CustomData::Float(0.5), ..dust(75) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        // num60 = 1 * 1.4, clamped to 1, times the float 0.5
        assert_eq!(w.torches, vec![(0, 0, 8, 1.0 * 0.5)]);
        assert_eq!(d.velocity.y, 0.05);
    }

    #[test]
    fn type_229_steers_its_velocity_toward_a_point_and_lights_its_own_colour() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { velocity: Vec2::new(0.0, 5.0), custom_data: CustomData::Vector2(Vec2::new(10.0, 5.0)), ..dust(229) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        // the head moves the dust to (0, 5); then gravity (vy = 5.05); then the target (10, 5) is unit (1, 0) away;
        // velocity = (v * 4 + unit * |v|) / 5
        let vy = 5f32 + 0.05f32;
        let len = vy;
        let mut expect = Vec2::new(0.0, vy) * 4f32 + Vec2::new(1.0, 0.0) * len;
        expect /= 5f32;
        assert_eq!(d.velocity, expect);
        // light: num60 = 1.4 clamped to 1; type 229 branch: (0.3, 0.65, 0.7)
        assert_eq!(w.lights, vec![(0, 0, 0.3, 0.65, 0.7)]);
    }

    #[test]
    fn type_306_gains_gravity_and_sinks_its_scale() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { velocity: Vec2::new(4.0, 4.0), ..dust(306) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.scale, 1.0 - 0.04);
        assert_eq!(d.velocity.y, 4.0 + 0.05);
    }

    #[test]
    fn type_159_killed_dust_spawns_into_its_own_slot_and_reads_the_new_scale() {
        // scale 11 is killed by the head (active = false); the spawn then takes slot 0, the first free slot, which
        // is the dust being updated. vanilla's `dust.scale * 2.5f` reads the new dust's scale.
        let mut spawned = 0;
        for seed in 1..200 {
            let mut pool = DustPool::new(8);
            pool.dust[0] = Dust { kind: 159, scale: 11.0, active: true, position: Vec2::new(200.0, 200.0), ..Dust::default() };
            let mut w = BlockWorld::default();
            update_dust_blocks_partial(&mut pool, 0, &env(), &mut w, &mut UnifiedRandom::new(seed));
            let d = &pool.dust[0];
            if d.active && d.no_gravity {
                spawned += 1;
                assert_eq!(d.kind, 159);
                // NewDust's scale is 1 + Next(-20, 21) * 0.01, in [0.8, 1.2]; the copy is 2.5 times that.
                let base = d.scale / 2.5;
                assert!((0.8..=1.2).contains(&base), "seed {seed}: base {base}");
            }
        }
        assert!(spawned > 0, "no seed in 1..200 spawned");
    }

    #[test]
    fn type_164_and_173_are_the_same_shape_as_159() {
        // no spawn needed: scale 0.5 keeps the dust alive, and the light is the scale-based colour
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = dust(164);
        d.scale = 0.5;
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.lights, vec![(0, 0, 0.5, 0.5 * 0.1, 0.5 * 0.8)]);
        assert!(d.scale < 0.5 && d.active);
    }

    #[test]
    fn type_184_stops_a_dust_that_has_gravity() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { velocity: Vec2::new(3.0, 3.0), ..dust(184) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        // the head adds the velocity to the position first; the block then zeroes the velocity
        assert_eq!(d.velocity, Vec2::ZERO);
        assert_eq!(d.scale, 1.0 - 0.01);
    }

    #[test]
    fn type_304_fades_in_while_small_and_out_when_large() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { alpha: 50, scale: 1.0, ..dust(304) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.alpha, 30);
        assert_eq!(d.scale, 1.0 + 0.0015);
        let mut d = Dust { alpha: 250, scale: 1.2, ..dust(304) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.alpha, 256); // vanilla adds 6 with no cap; the kill is at >= 255
        assert!(!d.active);
    }

    #[test]
    fn type_160_light_is_cyan_and_162_is_orange() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        run_block(&mut dust(160), &mut s, &mut w, &mut UnifiedRandom::new(1));
        run_block(&mut dust(162), &mut s, &mut w, &mut UnifiedRandom::new(1));
        // scale 1 * 1.3 clamped to 1 (the scale is then drawn down by 0.1 in the block, after the light)
        assert_eq!(w.lights, vec![(0, 0, 0.1, 1.0, 1.0), (0, 0, 1.0, 0.7, 0.1)]);
    }

    #[test]
    fn type_244_light_follows_the_tile_brightness_and_fades_in() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { alpha: 100, scale: 0.5, ..dust(244) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        // alpha < 255: scale 0.5 + 0.09
        assert_eq!(d.scale, 0.5 + 0.09);
        assert_eq!(w.lights.len(), 1);
    }

    #[test]
    fn type_32_sinks_and_falls_only_when_it_has_gravity() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { velocity: Vec2::new(2.0, 0.0), ..dust(32) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.scale, 1.0 - 0.01);
        assert_eq!(d.velocity.x, 2.0 * 0.96);
        assert_eq!(d.velocity.y, 0.1);
    }

    #[test]
    fn type_168_grows_and_is_damped() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        run_block(&mut dust(168), &mut s, &mut w, &mut UnifiedRandom::new(1));
        // scale 1: num72 = 0.8, capped to 0.55
        assert_eq!(w.lights, vec![(0, 0, 0.55, 0.0, 0.55 * 0.8)]);
    }

    #[test]
    fn type_43_light_is_the_tile_colour_scaled_and_dies_when_dark() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        // opaque (alpha 255) and small: scale 0.5 drops twice (below 0.8, then below 0.5); the light uses the
        // scale before the drop
        let mut d = Dust { alpha: 255, scale: 0.5, color: Color::new(255, 255, 255, 255), ..dust(43) };
        w.light = Color::new(255, 255, 255, 255);
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        let n = (255f32 / 270f32) * 0.5f32 * 1.07f32 * 1f32;
        assert_eq!(w.lights, vec![(0, 0, n, n, n)]);
        assert_eq!(d.scale, 0.5f32 - 0.01f32 - 0.01f32);
        assert!(d.active);
        // a black tile: every channel below 0.05 kills the dust and adds no light
        w.lights.clear();
        w.light = Color::new(0, 0, 0, 255);
        let mut d = Dust { alpha: 255, scale: 0.5, color: Color::new(255, 255, 255, 255), ..dust(43) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert!(!d.active);
        assert!(w.lights.is_empty());
    }

    #[test]
    fn type_15_and_58_light_and_damping() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { velocity: Vec2::new(1.0, 1.0), ..dust(15) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.velocity.x, 1.0f32 * 0.98f32);
        assert_eq!(w.lights, vec![(0, 0, 1.0 * 0.45, 1.0 * 0.55, 1.0)]);
        let mut w = BlockWorld::default();
        let mut d = Dust { scale: 0.5, ..dust(58) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        let n = 0.5f32 * 0.8f32;
        assert_eq!(w.lights, vec![(0, 0, n, n * 0.55, n * 0.75)]);
    }

    #[test]
    fn type_204_grows_toward_fade_in_and_damps_velocity() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { fade_in: 2.0, velocity: Vec2::new(4.0, 0.0), ..dust(204) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.scale, 1.0f32 + 0.02f32);
        assert_eq!(d.velocity.x, 4.0f32 * 0.95f32);
    }

    #[test]
    fn type_311_and_312_use_the_torch_overload() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        run_block(&mut dust(311), &mut s, &mut w, &mut UnifiedRandom::new(1));
        run_block(&mut dust(312), &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.torches, vec![(0, 0, 16, 0.1f32), (0, 0, 9, 0.1f32)]);
        assert!(w.lights.is_empty());
    }

    #[test]
    fn type_110_and_313_lights_are_clamped_to_one() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { scale: 20.0, ..dust(110) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        // scale 20 is over 10: killed by the head, but the light still uses the (clamped) value
        assert!(!d.active);
        assert_eq!(w.lights, vec![(0, 0, 1.0f32 * 0.2f32, 1.0f32, 1.0f32 * 0.5f32)]);
        w.lights.clear();
        // 313 at scale 1: 0.25 (not clamped), with the three colour factors
        run_block(&mut dust(313), &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.lights, vec![(0, 0, 0.25f32 * 1f32, 0.25f32 * 0.8f32, 0.25f32 * 0.6f32)]);
    }

    #[test]
    fn type_66_spins_with_its_velocity_and_lights_its_colour() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { velocity: Vec2::new(-1.0, 0.0), color: Color::new(255, 255, 255, 255), ..dust(66) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.rotation, -1.0);
        let n = (1f32 + 0.02f32) * 0.8f32;
        assert_eq!(w.lights, vec![(0, 0, n * 1f32, n * 1f32, n * 1f32)]);
    }

    #[test]
    fn type_267_clears_no_light_and_follows_its_player() {
        let mut w = BlockWorld { player: PlayerView { position: Vec2::new(10.0, 0.0), old_position: Vec2::new(4.0, 0.0), ..Default::default() }, ..Default::default() };
        let mut s = DustStatics::default();
        let mut d = Dust { position: Vec2::new(100.0, 100.0), no_light: true, custom_data: CustomData::Player(0), ..dust(267) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert!(!d.no_light);
        assert_eq!(d.position, Vec2::new(106.0, 100.0));
        assert_eq!(w.lights.len(), 1);
    }

    #[test]
    fn type_20_uses_the_default_light_and_21_with_no_emittance_too() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        run_block(&mut dust(20), &mut s, &mut w, &mut UnifiedRandom::new(1));
        let n = (1f32 + 0.005f32) * 0.8f32;
        assert_eq!(w.lights, vec![(0, 0, n * 0.3f32, n * 0.6f32, n)]);
        let mut w = BlockWorld::default();
        run_block(&mut Dust { no_light_emittance: true, ..dust(21) }, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.lights, vec![(0, 0, n * 0.3f32, n * 0.6f32, n)]);
        let mut w = BlockWorld::default();
        run_block(&mut dust(21), &mut s, &mut w, &mut UnifiedRandom::new(1));
        let m = (1f32 + 0.005f32) * 0.4f32;
        assert_eq!(w.lights, vec![(0, 0, m * 0.8f32, m * 0.3f32, m)]);
    }

    #[test]
    fn type_27_big_fading_dust_shrinks_then_lights() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { fade_in: 100.0, scale: 2.0, ..dust(27) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(d.scale, (2f32 - 0.01f32) + 0.002f32);
        assert_eq!(w.lights, vec![(0, 0, 0.6f32, 0.2f32, 1f32)]);
    }

    #[test]
    fn type_55_and_73_light_colours() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        run_block(&mut dust(55), &mut s, &mut w, &mut UnifiedRandom::new(1));
        run_block(&mut dust(73), &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.lights, vec![(0, 0, 0.8f32, 0.8f32, 0.8f32 * 0.6f32), (0, 0, 0.8f32, 0.8f32 * 0.35f32, 0.8f32 * 0.5f32)]);
    }

    #[test]
    fn begin_update_restarts_the_three_counters() {
        let mut s = DustStatics { d_count: 0.5, lava_bubbles: 3, snow_dust: 2, sandstorm_count: 7 };
        begin_update(&mut s);
        assert_eq!((s.lava_bubbles, s.snow_dust, s.sandstorm_count), (0, 0, 0));
        assert_eq!(s.d_count, 0.5, "dCount is not reset here (vanilla's dCount is set by NewDust and the head's tail)");
    }

    #[test]
    fn type_76_counts_snow_and_is_pulled_by_the_player_fall() {
        let mut w = BlockWorld { player: PlayerView { velocity: Vec2::new(0.0, 2.0), ..PlayerView::default() }, ..BlockWorld::default() };
        let mut s = DustStatics::default();
        let mut d = Dust { position: Vec2::new(100.0, 100.0), ..dust(76) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(s.snow_dust, 1);
        assert_eq!(d.scale, 1.0f32 + 0.009f32);
        assert_eq!(d.velocity.y, 0f32 + (2f32 - 0f32) * 0.04f32);
        assert_eq!(d.position.y, 100f32 + 2f32 * 0.2f32);
    }

    #[test]
    fn type_71_and_270_and_271_shapes() {
        let mut w = BlockWorld::default();
        let mut s = DustStatics::default();
        let mut d = Dust { velocity: Vec2::new(1.0, 0.0), ..dust(71) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(w.lights, vec![(0, 0, 0.2f32, 0.0, 0.1f32)]);
        assert_eq!(d.velocity.x, 1f32 * 0.98f32);

        // 270 with no solid tile: velocity.Y = (sin(x * k) * 2 - 3) / 20, the position at x = 100
        let mut d = Dust { position: Vec2::new(100.0, 100.0), ..dust(270) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        let sin = ((100f32 * 0.0043982295f32) as f64).sin() as f32 * 2f32;
        // the gravity `else if` is not reached for 270 (it is in the chain), so y is the sine value only
        assert_eq!(d.velocity.y, (sin - 3f32) / 20f32);

        let mut d = Dust { velocity: Vec2::new(0.0, 8.0), ..dust(271) };
        run_block(&mut d, &mut s, &mut w, &mut UnifiedRandom::new(1));
        // the velocity is first scaled by 1.0050251 (both axes), then Y takes -4 and is divided by 6
        assert_eq!(d.velocity.y, ((8f32 * 1.0050251f32) - 4f32) / 6f32);
    }

    #[test]
    fn type_268_counts_sandstorm_dust_and_shrinks_only_without_the_visuals() {
        let mut w = BlockWorld::default();
        let mut e = env();
        e.sandstorm_visuals = false;
        let mut pool = DustPool::new(4);
        pool.dust[0] = dust(268);
        update_dust_blocks_partial(&mut pool, 0, &e, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(pool.statics.sandstorm_count, 1);
        assert_eq!(pool.dust[0].scale, 1f32 + 0.01f32 - 0.05f32);

        e.sandstorm_visuals = true;
        let mut pool = DustPool::new(4);
        pool.dust[0] = dust(268);
        update_dust_blocks_partial(&mut pool, 0, &e, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(pool.statics.sandstorm_count, 1);
        assert_eq!(pool.dust[0].scale, 1f32 + 0.01f32);
    }

    #[test]
    fn sand_group_fades_faster_in_liquid() {
        let mut w = BlockWorld { wet: true, ..BlockWorld::default() };
        let mut d = Dust { velocity: Vec2::new(1.0, 0.0), ..dust(33) };
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(1));
        // wet: alpha +20 and scale -0.1; then alpha +2 and scale -0.005; then the body's fade-out scale -0.01
        assert_eq!(d.alpha, 22);
        assert!(near(d.scale, 1.0 - 0.1 - 0.005 - 0.01), "scale {}", d.scale);
    }

    #[test]
    fn type_34_dies_outside_liquid_and_lives_in_it() {
        let mut w = BlockWorld::default();
        let mut d = dust(34);
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(1));
        // not wet: scale = 0, then the body's -0.01
        assert!(!d.active);
        assert!(near(d.scale, -0.01), "scale {}", d.scale);

        let mut w = BlockWorld { wet: true, ..BlockWorld::default() };
        let mut d = dust(34);
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(1));
        // wet: scale +0.005, then the body's -0.01
        assert!(d.active);
        assert!(near(d.scale, 1.0 + 0.005 - 0.01), "scale {}", d.scale);
    }

    #[test]
    fn type_41_clamps_its_velocity_and_lights_the_tile() {
        let mut w = BlockWorld::default();
        let mut d = Dust { velocity: Vec2::new(0.9, -0.9), ..dust(41) };
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(5));
        // the jitter is within +-0.1, so both components end at the clamp
        assert_eq!(d.velocity, Vec2::new(0.75, -0.75));
        assert!(near(d.scale, 1.0 + 0.007 - 0.01), "scale {}", d.scale);
        assert_eq!(w.lights.len(), 1);
        assert_eq!((w.lights[0].0, w.lights[0].1), (0, 0));
    }

    #[test]
    fn type_130_without_gravity_drifts_and_grows_a_little() {
        let mut w = BlockWorld::default();
        let mut d = Dust { velocity: Vec2::new(1.0, 2.0), no_gravity: true, ..dust(130) };
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(1));
        // the 41/44 chain's `velocity.X *= 0.99` runs first (the dust is not 41, 44 or 304), then the block's 0.93
        assert!(near(d.velocity.x, 0.99 * 0.93) && near(d.velocity.y, 1.86), "velocity {:?}", d.velocity);
        // the fade-in block's -0.01 comes before the 130 chain, then the block's +0.0025
        assert!(near(d.scale, 1.0 - 0.01 + 0.0025), "scale {}", d.scale);
        assert_eq!(w.lights.len(), 1);
    }

    #[test]
    fn type_226_lights_by_its_color_custom_data() {
        let mut w = BlockWorld::default();
        let mut d = Dust {
            position: Vec2::new(32.0, 16.0),
            custom_data: CustomData::Color(Color::new(255, 0, 0, 255)),
            ..dust(226)
        };
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(1));
        // the fade-in block's -0.01 runs first (scale 0.99), then the tile light (0.2, 0.7, 1.0) and the colour
        // light (scale * 255 / 255, 0, 0) at the same tile (2, 1)
        assert!(w.lights.contains(&(2, 1, 0.99, 0.0, 0.0)), "{:?}", w.lights);
        assert!(near(d.scale, 1.0 - 0.01 - 0.01), "scale {}", d.scale);
    }

    #[test]
    fn type_278_shrinks_faster_on_a_solid_tile() {
        let mut w = BlockWorld { tiles: vec![((2, 1), TileFlags { active: true, solid: true, ..TileFlags::default() })], ..BlockWorld::default() };
        let mut d = Dust { position: Vec2::new(32.0, 16.0), ..dust(278) };
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(1));
        // the fade-in block's -0.01, then the 278 block's -0.0025 and the solid tile's * 0.9
        assert!(near(d.scale, (1.0 - 0.01 - 0.0025) * 0.9), "scale {}", d.scale);

        let mut w = BlockWorld::default();
        let mut d = Dust { position: Vec2::new(32.0, 16.0), ..dust(278) };
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(1));
        assert!(near(d.scale, 1.0 - 0.01 - 0.0025), "scale {}", d.scale);
    }

    #[test]
    fn type_235_pulls_towards_its_player_while_fading_in() {
        let mut w = BlockWorld {
            player: PlayerView { center: Vec2::new(100.0, 100.0), ..PlayerView::default() },
            ..BlockWorld::default()
        };
        // fadeIn 1 names player 0; the dust is 50 below the player's centre
        let mut d = Dust { position: Vec2::new(100.0, 150.0), fade_in: 1.0, ..dust(235) };
        run_slot(&mut d, &mut w, &mut UnifiedRandom::new(1));
        // the 235 block's -0.01 (scale 0.99), then +0.007 and the pull (100 - 50) * 0.0015; then the pull:
        // v = (0, 1) * -((1 - s) * 20), velocity = (v*4 + pull) / 5 with the velocity 0 before
        let s = 1.0f32 - 0.01 + 0.007 - (100.0 - 50.0) * 0.0015;
        let v = -((1.0 - s) * 20.0);
        assert!(near(d.scale, s), "scale {}", d.scale);
        assert!(near(d.velocity.y, (0.0 * 4.0 + v) / 5.0), "velocity {:?}", d.velocity);
    }

    #[test]
    fn dust_count_steps_adjust_the_threshold_for_the_body_tail() {
        let env = env();
        // at dCount 0.5 the scale steps by -0.001 and the kill threshold is 0.11
        let mut d = Dust { scale: 0.105, active: true, ..Dust::default() };
        update_dust_tail(&mut d, &env, 0.5);
        assert!(!d.active);
        // 0.6 as a float is not the double literal 0.6, so the C# `(double)dCount == 0.6` never matches
        let mut d = Dust { scale: 0.105, active: true, ..Dust::default() };
        update_dust_tail(&mut d, &env, 0.6);
        assert!(d.active);
        assert_eq!(d.scale, 0.105);
    }

    #[test]
    fn dust_below_the_screen_is_switched_off() {
        let mut e = env();
        e.screen_position = Vec2::new(0.0, 0.0);
        e.screen_height = 100;
        let mut d = Dust { position: Vec2::new(0.0, 101.0), active: true, scale: 1.0, ..Dust::default() };
        update_dust_tail(&mut d, &e, 0.0);
        assert!(!d.active);
    }

    #[test]
    fn update_dust_runs_a_small_pool_over_several_ticks() {
        let mut w = BlockWorld::default();
        let mut e = env();
        e.max_dust_to_draw = 2;
        let mut pool = DustPool::new(4);
        // slot 0: a plain dust, shrinking 0.01 a tick; slot 1: too small, so killed in the first pass;
        // slot 2: above maxDustToDraw, so switched off; slot 3: inactive and never touched
        pool.dust[0] = dust(1);
        pool.dust[1] = Dust { scale: 0.05, ..dust(1) };
        pool.dust[2] = dust(1);
        pool.dust[3] = Dust { active: false, ..dust(1) };
        let mut rng = UnifiedRandom::new(9);
        for _ in 0..3 {
            update_dust(&mut pool, &e, &mut w, &mut rng);
        }
        assert!(pool.dust[0].active);
        assert!(near(pool.dust[0].scale, 0.97), "scale {}", pool.dust[0].scale);
        assert!(!pool.dust[1].active);
        assert!(!pool.dust[2].active);
        assert!(!pool.dust[3].active);
        // after the pass dCount is 0 (num is never incremented in vanilla)
        assert_eq!(pool.statics.d_count, 0.0);
    }

    #[test]
    fn update_dust_does_nothing_on_a_server() {
        let mut w = BlockWorld::default();
        let mut e = env();
        e.server = true;
        let mut pool = DustPool::new(2);
        pool.dust[0] = dust(1);
        let before = pool.dust[0].clone();
        update_dust(&mut pool, &e, &mut w, &mut UnifiedRandom::new(1));
        assert_eq!(pool.dust[0], before);
    }

    #[test]
    fn quick_dust_is_a_still_unlit_type_267_at_the_position() {
        let mut w = BlockWorld::default();
        let mut pool = DustPool::new(8);
        let c = Color::new(10, 20, 30, 255);
        let n = quick_dust(&mut pool, &env(), &mut w, &mut UnifiedRandom::new(1), Vec2::new(100.0, 120.0), c);
        assert_eq!(n, 0);
        let d = &pool.dust[n];
        assert!(d.active);
        assert_eq!(d.kind, 267);
        assert_eq!(d.position, Vec2::new(100.0, 120.0));
        assert_eq!(d.velocity, Vec2::ZERO);
        assert_eq!(d.fade_in, 1.0);
        assert!(d.no_light && d.no_gravity);
        assert_eq!(d.color, c);
    }

    #[test]
    fn quick_dust_small_and_tile_coordinates() {
        let mut w = BlockWorld::default();
        let mut pool = DustPool::new(8);
        // Point.ToWorldCoordinates: 3 * 16 + 8, 4 * 16 + 8
        let n = quick_dust_tile(&mut pool, &env(), &mut w, &mut UnifiedRandom::new(1), 3, 4, Color::default());
        assert_eq!(pool.dust[n].position, Vec2::new(56.0, 72.0));

        let n = quick_dust_small(&mut pool, &env(), &mut w, &mut UnifiedRandom::new(1), Vec2::new(10.7, 20.2), Color::default(), true);
        let d = &pool.dust[n];
        assert_eq!(d.position, Vec2::new(10.0, 20.0));
        assert_eq!(d.scale, 0.35);
        assert_eq!(d.fade_in, 0.0);
        let n = quick_dust_small(&mut pool, &env(), &mut w, &mut UnifiedRandom::new(1), Vec2::new(10.7, 20.2), Color::default(), false);
        assert_eq!(pool.dust[n].position, Vec2::new(10.7, 20.2));
    }

    #[test]
    fn quick_dust_line_puts_scale_03_dust_at_both_ends_and_the_lerps() {
        let mut w = BlockWorld::default();
        let mut pool = DustPool::new(8);
        quick_dust_line(&mut pool, &env(), &mut w, &mut UnifiedRandom::new(1), Vec2::new(0.0, 0.0), Vec2::new(16.0, 0.0), 2.0, Color::default());
        let active: Vec<&Dust> = pool.dust.iter().filter(|d| d.active).collect();
        // start, end, then t = 0 and t = 0.5 (t = 1 stops the loop)
        let positions: Vec<Vec2> = active.iter().map(|d| d.position).collect();
        assert_eq!(positions, vec![Vec2::new(0.0, 0.0), Vec2::new(16.0, 0.0), Vec2::new(0.0, 0.0), Vec2::new(8.0, 0.0)]);
        assert!(active.iter().all(|d| d.scale == 0.3));
    }

    #[test]
    fn clone_dust_copies_the_vanilla_fields_and_the_ext_slot() {
        let mut w = BlockWorld::default();
        let mut pool = DustPool::new(4);
        pool.dust[0] = Dust {
            position: Vec2::new(40.0, 50.0),
            velocity: Vec2::new(1.0, -2.0),
            fade_in: 0.5,
            no_gravity: true,
            scale: 0.8,
            rotation: 0.25,
            no_light: true,
            active: true,
            color: Color::new(1, 2, 3, 4),
            alpha: 9,
            frame: Rect { x: 10, y: 20, width: 8, height: 8 },
            shader: Some(7),
            custom_data: CustomData::Int(5),
            ext: DustExt { slots: [1, 2, 3, 4] },
            ..dust(42)
        };
        // slot 0 is active, so the copy goes to slot 1
        let n = clone_dust(&mut pool, &env(), &mut w, &mut UnifiedRandom::new(1), 0);
        assert_eq!(n, 1);
        let c = &pool.dust[1];
        assert_eq!(c.kind, 42);
        assert_eq!(c.position, Vec2::new(40.0, 50.0));
        assert_eq!(c.velocity, Vec2::new(1.0, -2.0));
        assert_eq!(c.scale, 0.8);
        assert_eq!(c.rotation, 0.25);
        assert_eq!(c.color, Color::new(1, 2, 3, 4));
        assert_eq!(c.alpha, 9);
        assert_eq!(c.frame, Rect { x: 10, y: 20, width: 8, height: 8 });
        assert_eq!(c.shader, Some(7));
        assert_eq!(c.custom_data, CustomData::Int(5));
        assert_eq!(c.ext, DustExt { slots: [1, 2, 3, 4] });
        assert!(c.no_light && c.no_gravity && c.active);
        assert_eq!(c.fade_in, 0.5);
    }

    #[test]
    fn clone_dust_into_a_full_pool_fills_the_dummy_slot() {
        let mut w = BlockWorld::default();
        let mut pool = DustPool::new(2);
        pool.dust[0] = Dust { active: true, scale: 0.5, ..dust(3) };
        pool.dust[1] = Dust { active: true, ..dust(3) };
        let n = clone_dust(&mut pool, &env(), &mut w, &mut UnifiedRandom::new(1), 0);
        assert_eq!(n, pool.dummy_index());
        assert_eq!(pool.dust[n].scale, 0.5);
    }

    fn tiles_world(tiles: Vec<((i32, i32), TileFlags)>) -> BlockWorld {
        BlockWorld { tiles, ..BlockWorld::default() }
    }

    #[test]
    fn wet_collision_sees_a_liquid_surface_and_the_liquid_above_a_slope() {
        let liquid = TileFlags { liquid: 254, ..TileFlags::default() };
        let sloped = TileFlags { active: true, slope: 1, ..TileFlags::default() };
        // the liquid tile (12, 20) has its surface at y 320.125; the slope tile (12, 21) is under it
        let w = tiles_world(vec![((12, 20), liquid), ((12, 21), sloped)]);
        assert!(wet_collision_on_tiles(&w, Vec2::new(192.0, 336.0), 16, 16));
        // without the slope the tile is not sampled
        let w = tiles_world(vec![((12, 20), liquid), ((12, 21), TileFlags { slope: 0, ..sloped })]);
        assert!(!wet_collision_on_tiles(&w, Vec2::new(192.0, 336.0), 16, 16));
        let w = tiles_world(vec![((12, 20), liquid), ((12, 21), TileFlags { active: false, ..sloped })]);
        assert!(!wet_collision_on_tiles(&w, Vec2::new(192.0, 336.0), 16, 16));
    }

    #[test]
    fn wet_collision_uses_the_surface_height_of_a_liquid_tile() {
        // a full tile (liquid 255): the surface is at 320 + 1/16 and the sample (y 314..322) reaches it
        let w = tiles_world(vec![((12, 20), TileFlags { liquid: 255, ..TileFlags::default() })]);
        assert!(wet_collision_on_tiles(&w, Vec2::new(192.0, 310.0), 16, 16));
        // the same tile, with the box higher: its sample (y 304..312) does not reach the surface
        assert!(!wet_collision_on_tiles(&w, Vec2::new(192.0, 300.0), 16, 16));
        // an empty world is never wet
        assert!(!wet_collision_on_tiles(&tiles_world(vec![]), Vec2::new(192.0, 310.0), 16, 16));
    }

    #[test]
    fn wet_collision_default_method_goes_through_the_tiles() {
        // the default trait method, on a world with no override (the Grid in these tests has none; BlockWorld does)
        struct Plain(BlockWorld);
        impl DustWorld for Plain {
            fn max_tiles_x(&self) -> i32 { self.0.max_tiles_x() }
            fn max_tiles_y(&self) -> i32 { self.0.max_tiles_y() }
            fn tile(&self, x: i32, y: i32) -> Option<TileFlags> { self.0.tile(x, y) }
            fn light_color(&self, x: i32, y: i32) -> Color { self.0.light_color(x, y) }
            fn my_player(&self) -> usize { 0 }
            fn player(&self, i: usize) -> PlayerView { self.0.player(i) }
            fn projectile(&self, i: usize) -> ProjectileView { self.0.projectile(i) }
            fn npc(&self, i: usize) -> NpcView { self.0.npc(i) }
            fn add_light(&mut self, i: i32, j: i32, r: f32, g: f32, b: f32) { self.0.add_light(i, j, r, g, b) }
            fn add_light_torch(&mut self, i: i32, j: i32, t: i32, a: f32) { self.0.add_light_torch(i, j, t, a) }
        }
        let mut p = Plain(tiles_world(vec![((12, 20), TileFlags { liquid: 255, ..TileFlags::default() })]));
        assert!(p.wet_collision(Vec2::new(192.0, 310.0), 16, 16));
        assert!(!p.wet_collision(Vec2::new(192.0, 300.0), 16, 16));
    }
}
