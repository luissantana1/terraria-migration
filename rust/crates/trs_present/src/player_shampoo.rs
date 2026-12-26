//! Plan 69 (7e8-s3): the shampoo layer 07, `DrawPlayer_07_LeinforsHairShampoo` (PlayerDrawLayers.cs 398-439). It queues no
//! quads: it spawns dust (type 204) into `Main.dust` and records each slot in `drawinfo.DustCache`. Three branches, each with a
//! `Main.rand` draw and a `Dust.NewDust` call; the dust gets `fadeIn = 1`, `velocity *= 0.1`, `noLight = true` and the dye's
//! id as its shader value (the dye itself is not applied: 7g).
//!
//! The random draws come from the body's stream (`BodyEnv::rand`), the client's own `UnifiedRandom`, not vanilla's shared
//! `Main.rand` (VALIDATION_RULES.md, the 2026-12-10 row). The dust slots come from the caller through [`BodyDust`]: the client
//! keeps its `DustPool` in `effects.rs`, the checker keeps one of its own.

use super::dust::{Color, Dust, Spawn, Vec2};
use super::player_body::{hair_settings, BodyDraw, BodyEnv};
use super::player_colour::Rgba;
use terraria_rs::unified_random::UnifiedRandom;

/// `Dust.NewDust` type of the shampoo dust (vanilla 204).
pub const SHAMPOO_DUST_TYPE: i32 = 204;

/// The dust slots the shampoo layer spawns into: `Dust.NewDust` (the pool, its environment and its world, all kept by the
/// implementer) and `Main.dust[i]`. `new_dust` draws from `rng` (the body's stream) in vanilla's order, as
/// [`super::dust::new_dust`] does, and returns the slot (vanilla's dummy slot when it spawns nothing).
pub trait BodyDust {
    fn new_dust(&mut self, s: Spawn, rng: &mut UnifiedRandom) -> usize;
    fn dust(&mut self, i: usize) -> &mut Dust;
    /// A `Gore.NewGore` of the body (hearts, ogre spit); a caller without gore drops it.
    fn new_gore(&mut self, _g: BodyGore) {}
}

/// The arguments of `Gore.NewGore`, and what is done to the gore afterwards: its velocity times `keep`, less `up`; `sticky` false takes that away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyGore {
    pub position: Vec2,
    pub velocity: Vec2,
    pub kind: i32,
    pub scale: f32,
    pub keep: f32,
    pub up: f32,
    pub sticky: bool,
}

/// `Main.rgbToHsl(c).Z` (Main.cs 49049): the lightness, `(max + min) / 2` in single precision.
pub fn hsl_lightness(c: Rgba) -> f32 {
    let num = c.r as f32 / 255f32;
    let num2 = c.g as f32 / 255f32;
    let num3 = c.b as f32 / 255f32;
    let val = num.max(num2).max(num3);
    let val2 = num.min(num2).min(num3);
    (val + val2) / 2f32
}

/// `Utils.CenteredRectangle(center, size)` (Utils.cs 961): the `(int)` truncations of vanilla, as (x, y, width, height).
fn centred_rectangle(center: [f32; 2], size: [f32; 2]) -> (i32, i32, i32, i32) {
    ((center[0] - size[0] / 2f32) as i32, (center[1] - size[1] / 2f32) as i32, size[0] as i32, size[1] as i32)
}

/// `Dust.NewDust(r.TopLeft(), r.Width, r.Height, 204, 0, 0, 150, default, 0.3f)` and the four field writes after it.
fn spawn_shampoo_dust(b: &mut BodyDraw, dust: &mut dyn BodyDust, rng: &mut UnifiedRandom, rect: (i32, i32, i32, i32)) {
    let (x, y, w, h) = rect;
    let spawn = Spawn {
        position: Vec2::new(x as f32, y as f32),
        width: w,
        height: h,
        kind: SHAMPOO_DUST_TYPE,
        speed_x: 0f32,
        speed_y: 0f32,
        alpha: 150,
        color: Color::TRANSPARENT,
        scale: 0.3f32,
    };
    let i = dust.new_dust(spawn, rng);
    let lein = b.copied.lein_shampoo;
    let d = dust.dust(i);
    d.fade_in = 1f32;
    d.velocity.x *= 0.1f32;
    d.velocity.y *= 0.1f32;
    d.no_light = true;
    // `GameShaders.Armor.GetSecondaryShader(cLeinShampoo, player)`: null for id 0. The dye is not applied (7g); the id is kept.
    d.shader = if lein != 0 { Some(lein as u32) } else { None };
    b.dust_cache.push(i);
}

/// `DrawPlayer_07_LeinforsHairShampoo` (PlayerDrawLayers.cs 398-439).
pub fn draw_07_leinfors_hair_shampoo(b: &mut BodyDraw, env: &mut BodyEnv<'_>) {
    let hs = hair_settings(b.head, b.hair, b.face, b.face_head);
    let gate = b.leinfors_hair
        && (hs.full_hair || hs.hat_hair || hs.draws_back_hair_without_headgear || b.head == -1 || b.head == 0)
        && b.hair != 12
        && b.shadow == 0f32
        && hsl_lightness(b.color_head) > 0.2f32;
    if !gate {
        return;
    }
    let size = [b.width as f32, b.height as f32];
    // `drawinfo.Position + drawPlayer.Size / 2f` (then the branch offset), left to right as vanilla adds them.
    let base = [b.position[0] + size[0] / 2f32, b.position[1] + size[1] / 2f32];
    let grav = b.grav_dir;
    let dir = b.direction;
    let Some(dust) = env.dust.as_deref_mut() else {
        // No dust pool in this caller (the client without TRS_DUST): the spawn cannot be recorded.
        b.unported.push("DrawPlayer_07_LeinforsHairShampoo (no dust pool)");
        return;
    };
    // Branch a: `Main.rand.Next(20) == 0` is drawn first (short-circuit order of vanilla's `&&`), then `!hatHair`.
    if env.rand.next_max(20).unwrap_or(0) == 0 && !hs.hat_hair {
        let c = [base[0], base[1] + grav * -20f32];
        let r = centred_rectangle(c, [20f32, 14f32]);
        spawn_shampoo_dust(b, dust, env.rand, r);
    }
    // Branch b: `Main.rand.Next(40) == 0 && hatHair`.
    if env.rand.next_max(40).unwrap_or(0) == 0 && hs.hat_hair {
        let c = [base[0] + (dir * -10) as f32, base[1] + grav * -10f32];
        let r = centred_rectangle(c, [5f32, 5f32]);
        spawn_shampoo_dust(b, dust, env.rand, r);
    }
    // Branch c: `velocity.X != 0 && backHairDraw && Main.rand.Next(15) == 0`.
    if b.velocity_x != 0f32 && hs.back_hair_draw && env.rand.next_max(15).unwrap_or(0) == 0 {
        let c = [base[0] + (dir * -14) as f32, base[1]];
        let r = centred_rectangle(c, [4f32, 30f32]);
        spawn_shampoo_dust(b, dust, env.rand, r);
    }
}
