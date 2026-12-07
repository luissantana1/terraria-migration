//! Dust (`plans/69-entities-dust-backgrounds-shaders.md`, step 7b part 1): the record, the pool, `NewDust` and
//! `UpdateDust` as ported from vanilla `Terraria/Dust.cs` (pristine, read only).
//!
//! Inputs that vanilla reads from globals come in as values: the tile grid, the light map and the entities through
//! [`DustWorld`]; the scalar frame state (screen, pause, max dust to draw) through [`DustEnv`]; the random draws from
//! an injected [`UnifiedRandom`] (the presentation stream in production, VALIDATION_RULES.md).
//!
//! Not ported yet (the update is ported block by block, in the order of vanilla's `UpdateDust`; see the plan's 7b
//! status for the list): the `ChildSafety` path (vanilla's default is `Disabled = true`, so the path is off and
//! [`new_dust`] refuses to run with it on), and the type blocks after the last one in [`update_dust`].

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

    /// `Vector2.Normalize()`: divides by the length (zero gives NaN, as in the C# code).
    pub fn normalize(&mut self) {
        let n = (self.x * self.x + self.y * self.y).sqrt();
        self.x /= n;
        self.y /= n;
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
    /// `Collision.WetCollision(position, width, height)`.
    fn wet_collision(&mut self, position: Vec2, width: i32, height: i32) -> bool;
    /// `Main.myPlayer`.
    fn my_player(&self) -> usize;
    /// `Main.player[i]`: (position, oldPosition, velocity, center, wet).
    fn player(&self, i: usize) -> PlayerView;
    /// `Main.projectile[i]`: (active, position, oldPosition).
    fn projectile(&self, i: usize) -> ProjectileView;
    /// `Main.npc[i]`: (position, oldPos[1]).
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
    /// `!ChildSafety.Disabled`. Vanilla's default is off; the path is not ported (see the module doc).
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

/// `Dust.NewDust`. Returns the index of the new dust, or the dummy index when none was spawned. Draws from `rng`
/// in vanilla's order (the pool-density rolls, the offsets, the velocity, the frame, the scale, the type tweaks).
pub fn new_dust(pool: &mut DustPool, env: &DustEnv, world: &mut impl DustWorld, rng: &mut UnifiedRandom, s: Spawn) -> usize {
    let dummy = pool.dummy_index();
    if env.game_menu || env.game_paused || env.generating_world || env.server {
        return dummy;
    }
    assert!(!env.child_safety_enabled, "dust: the ChildSafety path is not ported");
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
            if rng.next_max(4) != 0 {
                return dummy;
            }
        } else if fi > max * 0.8 {
            if rng.next_max(3) != 0 {
                return dummy;
            }
        } else if fi > max * 0.7 {
            if rng.next_max(2) == 0 {
                return dummy;
            }
        } else if fi > max * 0.6 {
            if rng.next_max(4) == 0 {
                return dummy;
            }
        } else if fi > max * 0.5 {
            if rng.next_max(5) == 0 {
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
        dust.position.x = s.position.x + rng.next_max(num2 - 4) as f32 + 4.0;
        dust.position.y = s.position.y + rng.next_max(num3 - 4) as f32 + 4.0;
        dust.velocity.x = rng.next_range(-20, 21) as f32 * 0.1 + s.speed_x;
        dust.velocity.y = rng.next_range(-20, 21) as f32 * 0.1 + s.speed_y;
        dust.frame.x = 10 * s.kind;
        dust.frame.y = 10 * rng.next_max(3);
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
        dust.scale = 1.0 + rng.next_range(-20, 21) as f32 * 0.01;
        dust.scale *= s.scale;
        dust.no_light = false;
        dust.first_frame = true;
        new_dust_type_tweaks(pool, i, world, rng);
        break;
    }
    result
}

/// The per-type spawn tweaks at the end of `NewDust` (vanilla `Dust.cs` 216-258).
fn new_dust_type_tweaks(pool: &mut DustPool, i: usize, world: &mut impl DustWorld, rng: &mut UnifiedRandom) {
    let dust = &mut pool.dust[i];
    let t = dust.kind;
    if matches!(t, 228 | 279 | 269 | 135 | 6 | 242 | 75 | 169 | 29 | 59..=65 | 158 | 293 | 294 | 295 | 296 | 297 | 298 | 302 | 307 | 310) {
        dust.velocity.y = rng.next_range(-10, 6) as f32 * 0.1;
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
