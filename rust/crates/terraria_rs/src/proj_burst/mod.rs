//! Plan 72, 10b-9f part 2: a projectile's visual bursts, native. `Projectile.AI_147_Explosion` (pristine Projectile.cs 54073-54347, the
//! Celebration Mk2 rockets), `CreateGroundExplosion` (54349-54409), `DoRainbowCrystalStaffExplosion` (80335-80375), with
//! `GetCeleb2Color` (53478), `Dust.NewDustPerfect` (Dust.cs), `Main.hslToRgb`/`hue2rgb` (Main.cs 48995-49043), the Utils vector helpers and
//! FNA's `Color.Lerp`, `Vector2.Lerp`, `Distance`, `Length`, `Normalize`.
//!
//! On a dedicated server the dust and gore calls return their spare slot, but the arguments still draw `Main.rand`, so every draw is
//! made here in vanilla's order. The managed game stays behind [`BurstEnv`]: `Main.rand`, `Dust.NewDust`, `Dust.CloneDust`,
//! `Gore.NewGore`, the field reads and writes on `Main.dust[i]` and `Main.gore[i]`, `Framing.GetTileSafely`, the tile sets,
//! `WorldGen.KillTile_GetTileDustAmount` and `WorldGen.KillTile_MakeTileDust` (native since 10b-9a, reached through its hook).
//! The float arithmetic follows the game's Mono (single precision per operation); `tools/proj-burst-diff.sh` runs vanilla's text on the
//! game's own Mono with the real FNA.dll against this.

pub mod ffi;

use crate::npc::{rotated_by, xna_normalize};

/// A packed FNA `Color` (`R | G << 8 | B << 16 | A << 24`).
pub type Color = u32;

pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    r as u32 | (g as u32) << 8 | (b as u32) << 16 | (a as u32) << 24
}
fn ch(c: Color, i: u32) -> u8 {
    (c >> (8 * i)) as u8
}
pub const WHITE: Color = 0xffff_ffff;
pub const DEFAULT: Color = 0;

/// Fields of `Main.dust[i]` and `Main.gore[i]` for the get and set ops.
pub mod field {
    pub const VEL_X: i32 = 0;
    pub const VEL_Y: i32 = 1;
    /// Dust only.
    pub const SCALE: i32 = 2;
    /// Dust only.
    pub const FADE_IN: i32 = 3;
    pub const POS_X: i32 = 4;
    pub const POS_Y: i32 = 5;
}

/// The host side.
pub trait BurstEnv {
    fn rand_next(&mut self, max: i32) -> i32;
    fn rand_range(&mut self, min: i32, max: i32) -> i32;
    fn rand_double(&mut self) -> f64;
    /// `Dust.NewDust(new Vector2(x, y), w, h, ty, sx, sy, alpha, color, scale)`: the index.
    #[allow(clippy::too_many_arguments)]
    fn new_dust(&mut self, x: f32, y: f32, w: i32, h: i32, ty: i32, sx: f32, sy: f32, alpha: i32, color: Color, scale: f32) -> i32;
    fn dust_get(&mut self, i: i32, f: i32) -> f32;
    fn dust_set(&mut self, i: i32, f: i32, v: f32);
    fn dust_no_gravity(&mut self, i: i32, on: bool);
    fn dust_color(&mut self, i: i32, c: Color);
    /// `Dust.CloneDust(i)`: the clone's index.
    fn clone_dust(&mut self, i: i32) -> i32;
    /// `Gore.NewGore(new Vector2(x, y), new Vector2(vx, vy), ty, scale)`: the index (`NewGoreDirect` is `Main.gore[NewGore(...)]`).
    fn new_gore(&mut self, x: f32, y: f32, vx: f32, vy: f32, ty: i32, scale: f32) -> i32;
    fn gore_get(&mut self, i: i32, f: i32) -> f32;
    fn gore_set(&mut self, i: i32, f: i32, v: f32);
    /// `Framing.GetTileSafely(i, j)`: (active, type).
    fn tile_safely(&mut self, i: i32, j: i32) -> (bool, i32);
    /// (`Main.tileSolid[t]`, `Main.tileSolidTop[t]`, `Main.tileFrameImportant[t]`).
    fn tile_sets(&mut self, t: i32) -> (bool, bool, bool);
    /// `WorldGen.KillTile_GetTileDustAmount(fail: true, Framing.GetTileSafely(i, j))`.
    fn tile_dust_amount(&mut self, i: i32, j: i32) -> i32;
    /// `WorldGen.KillTile_MakeTileDust(i, j, Framing.GetTileSafely(i, j))`: the dust index.
    fn make_tile_dust(&mut self, i: i32, j: i32) -> i32;
    /// `SoundEngine.PlaySound(SoundID.Item129, new Vector2(x, y))`.
    fn sound_item129(&mut self, x: f32, y: f32);
    /// The hole-in-cup chat line: `ChatHelper.DisplayMessage(NetworkText.FromKey("Game.BallBounceResultGolf_Single" or "_Plural",
    /// Main.player[plr].name, NetworkText.FromKey(Lang.GetProjectileName(projid).Key)[, hits]), ChatColors.ServerMessage, 255)`.
    fn cup_text(&mut self, plr: i32, hits: i32, projid: i32);
}

/// What the bursts read from the projectile and the world.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BurstCtx {
    pub pos_x: f32,
    pub pos_y: f32,
    pub width: i32,
    pub height: i32,
    /// `Center` (the host's `position + size / 2`).
    pub center_x: f32,
    pub center_y: f32,
    pub ai0: f32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
}

const PI2: f32 = std::f32::consts::PI * 2.0;

fn next_float(env: &mut impl BurstEnv) -> f32 {
    env.rand_double() as f32
}
fn next_float_direction(env: &mut impl BurstEnv) -> f32 {
    env.rand_double() as f32 * 2.0 - 1.0
}

/// FNA `MathHelper.Lerp`.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// FNA `Color.Lerp(a, b, amount)`.
pub fn color_lerp(a: Color, b: Color, amount: f32) -> Color {
    let t = amount.clamp(0.0, 1.0);
    let c = |i| (lerp(ch(a, i) as f32, ch(b, i) as f32, t) as i32).clamp(0, 255) as u8;
    rgba(c(0), c(1), c(2), c(3))
}

/// `(byte)Math.Round(d)` on the game's Mono (an unchecked `conv.u1` of the rounded double).
fn cs_byte(d: f64) -> u8 {
    let r = d.round_ties_even();
    let i = if r.is_nan() || r >= 2147483648.0 || r < -2147483648.0 { i32::MIN } else { r as i32 };
    i as u8
}

fn hue2rgb(mut c: f64, t1: f64, t2: f64) -> f64 {
    if c < 0.0 {
        c += 1.0;
    }
    if c > 1.0 {
        c -= 1.0;
    }
    if 6.0 * c < 1.0 {
        return t1 + (t2 - t1) * 6.0 * c;
    }
    if 2.0 * c < 1.0 {
        return t2;
    }
    if 3.0 * c < 2.0 {
        return t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0;
    }
    t1
}

/// `Main.hslToRgb(hue, saturation, luminosity, a)` (pristine Main.cs 48995).
pub fn hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32, a: u8) -> Color {
    let (r, g, b);
    if saturation == 0.0 {
        let v = cs_byte(luminosity as f64 * 255.0);
        (r, g, b) = (v, v, v);
    } else {
        let num = hue as f64;
        let num2 = if !((luminosity as f64) < 0.5) { (luminosity + saturation - luminosity * saturation) as f64 } else { luminosity as f64 * (1.0 + saturation as f64) };
        let t = 2.0 * luminosity as f64 - num2;
        let c = hue2rgb(num + 1.0 / 3.0, t, num2);
        let c2 = hue2rgb(num, t, num2);
        let c3 = hue2rgb(num - 1.0 / 3.0, t, num2);
        (r, g, b) = (cs_byte(c * 255.0), cs_byte(c2 * 255.0), cs_byte(c3 * 255.0));
    }
    rgba(r, g, b, a)
}

/// C#'s `(int)f` on the game's Mono x86-64: truncation, `int.MinValue` for NaN and out-of-range values.
fn cs_int(f: f32) -> i32 {
    if f.is_nan() || f >= 2147483648.0 || f < -2147483648.0 {
        i32::MIN
    } else {
        f as i32
    }
}

/// [`cs_int`] for the other modules.
pub fn cs_int_pub(f: f32) -> i32 {
    cs_int(f)
}

/// `Utils.ToRotationVector2(f)`.
fn rotation_vector(f: f32) -> (f32, f32) {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `GolfHelper.ContactListener.EmitGolfballExplosion(Center)` (pristine GolfHelper.cs 166-226).
pub fn golf_explosion(env: &mut impl BurstEnv, cx: f32, cy: f32) {
    env.sound_item129(cx, cy);
    let mut num = 0.0f32;
    while num < 1.0 {
        let r = rotation_vector(num * PI2);
        let d = new_dust_perfect(env, cx, cy, 278, Some((r.0 * 2.0, r.1 * 0.5)), 0, DEFAULT, 1.0);
        env.dust_set(d, field::FADE_IN, 1.2);
        env.dust_no_gravity(d, true);
        let vx = env.dust_get(d, field::VEL_X) * 0.7;
        env.dust_set(d, field::VEL_X, vx);
        let vy = env.dust_get(d, field::VEL_Y) - 1.5;
        env.dust_set(d, field::VEL_Y, vy);
        let py = env.dust_get(d, field::POS_Y) + 8.0;
        env.dust_set(d, field::POS_Y, py);
        let vx = env.dust_get(d, field::VEL_X) * 2.0;
        env.dust_set(d, field::VEL_X, vx);
        let h = next_float(env);
        env.dust_color(d, hsl_to_rgb(h, 1.0, 0.5, 255));
        num += 0.085;
    }
    let num2 = next_float(env);
    let num3 = env.rand_range(5, 10) as f32;
    let mut i = 0;
    while (i as f32) < num3 {
        let num4 = env.rand_range(5, 22);
        let r = rotation_vector((i as f32 - num3 / 2.0) * PI2 / 256.0 - std::f32::consts::PI / 2.0);
        let k = 0.25 + next_float(env) * 0.05;
        let value = (r.0 * 5.0 * k, r.1 * 1.0 * k);
        let mut color = hsl_to_rgb((num2 + i as f32 / num3) % 1.0, 0.7, 0.7, 255);
        color = (color & 0x00ff_ffff) | (127 << 24);
        let at = (cx + (i as f32 - num3 / 2.0) * 2.0, cy + 0.0 * 2.0);
        for j in 0..num4 {
            let d = new_dust_perfect(env, at.0, at.1, 278, Some(value), 0, DEFAULT, 1.0);
            env.dust_set(d, field::FADE_IN, 0.7);
            env.dust_set(d, field::SCALE, 0.7);
            env.dust_no_gravity(d, true);
            let py = env.dust_get(d, field::POS_Y) + -1.0;
            env.dust_set(d, field::POS_Y, py);
            scale_dust_vel(env, d, j as f32);
            let s = env.dust_get(d, field::SCALE) + (0.2 - j as f32 * 0.03);
            env.dust_set(d, field::SCALE, s);
            let u = rotation_vector(0.0 + PI2 * next_float(env));
            let f = next_float(env);
            let add = (u.0 * 0.05 * f, u.1 * 0.05 * f);
            let v = dust_vel(env, d);
            set_dust_vel(env, d, (v.0 + add.0, v.1 + add.1));
            env.dust_color(d, color);
        }
        i += 1;
    }
    let mut num5 = 0.0f32;
    while num5 < 1.0 {
        let r = rotation_vector(num5 * PI2);
        let d = new_dust_perfect(env, cx, cy, 278, Some((r.0 * 1.0, r.1 * 0.5)), 0, DEFAULT, 1.0);
        env.dust_set(d, field::FADE_IN, 1.2);
        env.dust_no_gravity(d, true);
        let vx = env.dust_get(d, field::VEL_X) * 0.7;
        env.dust_set(d, field::VEL_X, vx);
        let vy = env.dust_get(d, field::VEL_Y) - 0.5;
        env.dust_set(d, field::VEL_Y, vy);
        let py = env.dust_get(d, field::POS_Y) + 8.0;
        env.dust_set(d, field::POS_Y, py);
        let vx = env.dust_get(d, field::VEL_X) * 2.0;
        env.dust_set(d, field::VEL_X, vx);
        let h = next_float(env);
        env.dust_color(d, hsl_to_rgb(h, 1.0, 0.3, 255));
        num5 += 0.2;
    }
    let num6 = next_float_direction(env);
    let mut num7 = 0.0f32;
    while num7 < 1.0 {
        let r = rotation_vector(num6 + num7 * PI2);
        let d = new_dust_perfect(env, cx, cy, 278, Some((r.0 * 4.0, r.1 * 4.0)), 0, DEFAULT, 1.0);
        env.dust_set(d, field::FADE_IN, 1.5);
        scale_dust_vel(env, d, 0.5 + num7 * 0.8);
        env.dust_no_gravity(d, true);
        let vx = env.dust_get(d, field::VEL_X) * 0.35;
        env.dust_set(d, field::VEL_X, vx);
        let vy = env.dust_get(d, field::VEL_Y) * 2.0;
        env.dust_set(d, field::VEL_Y, vy);
        let vy = env.dust_get(d, field::VEL_Y) - 1.0;
        env.dust_set(d, field::VEL_Y, vy);
        let vy = env.dust_get(d, field::VEL_Y);
        env.dust_set(d, field::VEL_Y, 0.0 - vy.abs());
        let v = dust_vel(env, d);
        let px = env.dust_get(d, field::POS_X) + v.0 * 3.0;
        let py = env.dust_get(d, field::POS_Y) + v.1 * 3.0;
        env.dust_set(d, field::POS_X, px);
        env.dust_set(d, field::POS_Y, py);
        let h = next_float(env);
        let l = 0.6 + next_float(env) * 0.2;
        env.dust_color(d, hsl_to_rgb(h, 1.0, l, 255));
        num7 += 0.15;
    }
}

/// `GolfHelper.ContactListener.PutBallInCup_TextAndEffects(hitLocation, plr, numberOfHits, projid)` (pristine GolfHelper.cs 117-135).
pub fn put_ball_in_cup_text_and_effects(env: &mut impl BurstEnv, hx: i32, hy: i32, plr: i32, hits: i32, projid: i32) {
    if hits != 0 {
        golf_explosion(env, (hx as f32) * 16.0 + 8.0, (hy as f32) * 16.0 + 0.0);
        env.cup_text(plr, hits, projid);
    }
}

/// `Projectile.GetCeleb2Color()` (pristine 53478).
pub fn celeb2_color(ai0: f32) -> Color {
    match cs_int(ai0) {
        0 => rgba(255, 0, 0, 255),
        1 => rgba(255, 140, 0, 255),
        2 => rgba(255, 215, 0, 255),
        3 => rgba(50, 205, 50, 255),
        4 => rgba(65, 105, 225, 255),
        5 => rgba(80, 20, 180, 255),
        6 => rgba(255, 105, 180, 255),
        _ => rgba(0, 0, 0, 0),
    }
}

/// `Dust.NewDustPerfect(new Vector2(x, y), ty, velocity, alpha, color, scale)` (Dust.cs): the index of `Main.dust[NewDust(...)]`.
#[allow(clippy::too_many_arguments)]
fn new_dust_perfect(env: &mut impl BurstEnv, x: f32, y: f32, ty: i32, vel: Option<(f32, f32)>, alpha: i32, color: Color, scale: f32) -> i32 {
    let d = env.new_dust(x, y, 0, 0, ty, 0.0, 0.0, alpha, color, scale);
    env.dust_set(d, field::POS_X, x);
    env.dust_set(d, field::POS_Y, y);
    if let Some((vx, vy)) = vel {
        env.dust_set(d, field::VEL_X, vx);
        env.dust_set(d, field::VEL_Y, vy);
    }
    d
}

fn dust_vel(env: &mut impl BurstEnv, d: i32) -> (f32, f32) {
    (env.dust_get(d, field::VEL_X), env.dust_get(d, field::VEL_Y))
}
fn set_dust_vel(env: &mut impl BurstEnv, d: i32, v: (f32, f32)) {
    env.dust_set(d, field::VEL_X, v.0);
    env.dust_set(d, field::VEL_Y, v.1);
}
/// `Main.dust[d].velocity *= k`.
fn scale_dust_vel(env: &mut impl BurstEnv, d: i32, k: f32) {
    let (x, y) = dust_vel(env, d);
    set_dust_vel(env, d, (x * k, y * k));
}

/// The shared gore of the bursts: `Gore.NewGore(position + new Vector2((float)(width * Main.rand.Next(100)) / 100f, (float)(height *
/// Main.rand.Next(100)) / 100f) - Vector2.One * 10f, default, Main.rand.Next(61, 64))`, then its velocity scaled and jittered.
fn smoke_gore(c: &BurstCtx, env: &mut impl BurstEnv) {
    let ox = (c.width.wrapping_mul(env.rand_next(100))) as f32 / 100.0;
    let oy = (c.height.wrapping_mul(env.rand_next(100))) as f32 / 100.0;
    let (x, y) = ((c.pos_x + ox) - 10.0, (c.pos_y + oy) - 10.0);
    let ty = env.rand_range(61, 64);
    let g = env.new_gore(x, y, 0.0, 0.0, ty, 1.0);
    let (vx, vy) = (env.gore_get(g, field::VEL_X) * 0.3, env.gore_get(g, field::VEL_Y) * 0.3);
    env.gore_set(g, field::VEL_X, vx);
    env.gore_set(g, field::VEL_Y, vy);
    let jx = env.rand_range(-10, 11) as f32 * 0.05;
    let vx = env.gore_get(g, field::VEL_X) + jx;
    env.gore_set(g, field::VEL_X, vx);
    let jy = env.rand_range(-10, 11) as f32 * 0.05;
    let vy = env.gore_get(g, field::VEL_Y) + jy;
    env.gore_set(g, field::VEL_Y, vy);
}

/// `Dust.NewDust(new Vector2(position.X, position.Y), width, height, ty, 0f, 0f, alpha, color, scale)`.
fn box_dust(c: &BurstCtx, env: &mut impl BurstEnv, ty: i32, alpha: i32, color: Color, scale: f32) -> i32 {
    env.new_dust(c.pos_x, c.pos_y, c.width, c.height, ty, 0.0, 0.0, alpha, color, scale)
}

/// Two dust of `ty` per step, the inner (`k1`, scale `s1`) and outer (`k2`, `s2`) rings of cases 0 and 2.
fn ring_pairs(c: &BurstCtx, env: &mut impl BurstEnv, n: i32, ty: i32, s1: f32, k1: f32, s2: f32, k2: f32) {
    for _ in 0..n {
        let d = box_dust(c, env, ty, 200, DEFAULT, s1);
        env.dust_no_gravity(d, true);
        scale_dust_vel(env, d, k1);
        let d = box_dust(c, env, ty, 200, DEFAULT, s2);
        scale_dust_vel(env, d, k2);
        env.dust_no_gravity(d, true);
    }
}

fn add(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (a.0 + b.0, a.1 + b.1)
}
fn sub(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (a.0 - b.0, a.1 - b.1)
}
fn mul(a: (f32, f32), k: f32) -> (f32, f32) {
    (a.0 * k, a.1 * k)
}
fn vlerp(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t))
}
/// FNA `Vector2.Distance` / `Length`.
fn length(v: (f32, f32)) -> f32 {
    ((v.0 * v.0 + v.1 * v.1) as f64).sqrt() as f32
}
/// `Utils.SafeNormalize(v, Vector2.Zero)`.
fn safe_normalize(v: (f32, f32)) -> (f32, f32) {
    if (v.0 == 0.0 && v.1 == 0.0) || v.0.is_nan() || v.1.is_nan() {
        (0.0, 0.0)
    } else {
        xna_normalize(v.0, v.1)
    }
}
fn rot(v: (f32, f32), radians: f64) -> (f32, f32) {
    rotated_by(v.0, v.1, radians)
}

/// `Projectile.AI_147_Explosion()` (pristine 54073).
pub fn ai_147_explosion(c: &BurstCtx, env: &mut impl BurstEnv) {
    let center = (c.center_x, c.center_y);
    match cs_int(c.ai0) {
        0 => {
            for _ in 0..4 {
                box_dust(c, env, 31, 100, DEFAULT, 1.5);
            }
            ring_pairs(c, env, 20, 130, 1.2, 3.0, 0.5, 1.2);
            smoke_gore(c, env);
        }
        1 => {
            let color = celeb2_color(c.ai0);
            next_float(env);
            let mut t = 0.0f32;
            while t < 1.0 {
                let col = color_lerp(color, WHITE, next_float(env) * 0.6);
                let d = new_dust_perfect(env, center.0, center.1, 278, None, 200, col, 1.0);
                env.dust_set(d, field::SCALE, 1.1);
                env.dust_set(d, field::FADE_IN, 1.3);
                let k = next_float(env) * 2.0 + 2.0;
                scale_dust_vel(env, d, k);
                if env.dust_get(d, field::VEL_Y) > 0.0 {
                    scale_dust_vel(env, d, 0.3);
                }
                scale_dust_vel(env, d, 2.0);
                t += 0.0125;
            }
            for _ in 0..3 {
                smoke_gore(c, env);
            }
            create_ground_explosion(c, env, 40.0, 20, 100, 2, 10, 2);
        }
        2 => {
            let color = celeb2_color(c.ai0);
            let (mut num9, mut num10) = (0.05f32, 0.13f32);
            let flag = env.rand_next(4) == 0;
            if flag {
                num9 = 0.1;
                num10 = 0.1;
            }
            let num11 = next_float_direction(env);
            let step = PI2 / 5.0;
            let sp = (0.0f32, -100.0f32);
            let mut num12 = 0.0f32;
            while num12 < 5.0 {
                let v4 = add(center, rot(sp, (num11 + num12 * step) as f64));
                let v5 = add(center, rot(sp, (num11 + (num12 + 1.0) * step) as f64));
                let v6 = add(center, mul(rot(sp, (num11 + (num12 + 0.5) * step) as f64), 0.4));
                for num13 in 0..2 {
                    let (a, b) = if num13 == 1 { (v6, v5) } else { (v4, v6) };
                    let mut num14 = 0.0f32;
                    while num14 < 1.0 {
                        let v7 = vlerp(a, b, num14);
                        let v8 = vlerp(v7, center, 0.9);
                        let v9 = safe_normalize(sub(v7, v8));
                        let d = new_dust_perfect(env, v8.0, v8.1, 267, Some((0.0, 0.0)), 0, color, 0.5);
                        env.dust_set(d, field::FADE_IN, 1.2);
                        env.dust_no_gravity(d, true);
                        let dist = length(sub(v7, v8));
                        set_dust_vel(env, d, mul(mul(v9, dist), num9));
                        num14 += num10;
                    }
                }
                num12 += 1.0;
            }
            for _ in 0..4 {
                box_dust(c, env, 31, 100, DEFAULT, 1.5);
            }
            if flag {
                ring_pairs(c, env, 60, 228, 2.5, 8.0, 1.5, 4.2);
            } else {
                ring_pairs(c, env, 40, 228, 2.5, 4.0, 1.5, 2.2);
            }
            smoke_gore(c, env);
        }
        3 => {
            let color = celeb2_color(c.ai0);
            for _ in 0..4 {
                box_dust(c, env, 31, 100, DEFAULT, 1.5);
            }
            let num28 = next_float(env) * PI2;
            for _ in 0..40 {
                let col = color_lerp(color, WHITE, next_float(env) * 0.3);
                let d = new_dust_perfect(env, center.0, center.1, 278, None, 100, col, 1.0);
                let len = length(dust_vel(env, d));
                env.dust_set(d, field::SCALE, 1.3 * (len / 2.0));
                let len = length(dust_vel(env, d));
                env.dust_set(d, field::FADE_IN, 1.5 * (len / 2.0));
                env.dust_no_gravity(d, true);
                scale_dust_vel(env, d, 6.0);
                let (vx, vy) = dust_vel(env, d);
                if vx.abs() > vy.abs() {
                    env.dust_set(d, field::VEL_Y, vy * 0.1);
                } else {
                    env.dust_set(d, field::VEL_X, vx * 0.1);
                }
                let v = dust_vel(env, d);
                set_dust_vel(env, d, rot(v, num28 as f64));
            }
            smoke_gore(c, env);
        }
        4 => {
            next_float(env);
            let mut t = 0.0f32;
            while t < 1.0 {
                let d = new_dust_perfect(env, center.0, center.1, 132, None, 200, DEFAULT, 1.0);
                env.dust_set(d, field::SCALE, 1.1);
                env.dust_set(d, field::FADE_IN, 1.5);
                let k = next_float(env) * 2.0 + 2.0;
                scale_dust_vel(env, d, k);
                if env.dust_get(d, field::VEL_Y) > 0.0 {
                    scale_dust_vel(env, d, 0.3);
                }
                scale_dust_vel(env, d, 2.0);
                t += 0.025;
            }
            for _ in 0..3 {
                smoke_gore(c, env);
            }
        }
        5 => {
            let color = celeb2_color(c.ai0);
            for _ in 0..20 {
                let col = color_lerp(color, WHITE, next_float(env) * 0.4);
                let d = box_dust(c, env, 278, 200, col, 2.5);
                env.dust_set(d, field::FADE_IN, 1.3);
                env.dust_set(d, field::SCALE, 1.1);
                scale_dust_vel(env, d, 2.0);
                let d = box_dust(c, env, 27, 200, color, 2.5);
                scale_dust_vel(env, d, 1.2);
                env.dust_no_gravity(d, true);
            }
        }
        6 => {
            let color = celeb2_color(c.ai0);
            for _ in 0..4 {
                box_dust(c, env, 31, 100, DEFAULT, 1.5);
            }
            // (step, jitter, dust type, noGravity, scale, fadeIn, speed)
            for (step, jitter, ty, no_grav, scale, fade, speed) in [(0.015f32, 0.1f32, 134, false, 1.4f32, None, 5.0f32), (0.025, 0.2, 267, true, 0.4, Some(1.2f32), 4.0), (0.07, 0.3, 267, true, 0.4, Some(1.3), 7.0)] {
                let mut t = 0.0f32;
                while t < 1.0 {
                    let unit = rot((0.0, 1.0), (t * PI2) as f64);
                    let v = mul(unit, 1.0 + next_float_direction(env) * jitter);
                    let at = add(center, v);
                    let d = new_dust_perfect(env, at.0, at.1, ty, Some((0.0, 0.0)), 0, color, 1.0);
                    if no_grav {
                        env.dust_no_gravity(d, true);
                    }
                    env.dust_set(d, field::SCALE, scale);
                    if let Some(f) = fade {
                        env.dust_set(d, field::FADE_IN, f);
                    }
                    set_dust_vel(env, d, mul(v, speed));
                    let vy = env.dust_get(d, field::VEL_Y) + -3.0;
                    env.dust_set(d, field::VEL_Y, vy);
                    scale_dust_vel(env, d, 2.0);
                    t += step;
                }
            }
            smoke_gore(c, env);
        }
        _ => {}
    }
}

/// `WorldGen.InWorld(x, y, fluff)`.
fn in_world(c: &BurstCtx, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= c.max_tiles_x - fluff || y < fluff || y >= c.max_tiles_y - fluff)
}

/// `Projectile.CreateGroundExplosion(MAX_SPREAD, fluff, distFluff, layerStart, layerEnd, layerJump)` (pristine 54349).
#[allow(clippy::too_many_arguments)]
pub fn create_ground_explosion(c: &BurstCtx, env: &mut impl BurstEnv, max_spread: f32, fluff: i32, dist_fluff: i32, layer_start: i32, layer_end: i32, layer_jump: i32) {
    let mut p1 = (cs_int(c.pos_x) >> 4, cs_int(c.pos_y) >> 4);
    let mut p2 = (cs_int(c.pos_x + c.width as f32) >> 4, cs_int(c.pos_y + c.height as f32) >> 4);
    p1.0 -= fluff;
    p1.1 -= fluff;
    p2.0 += fluff;
    p2.1 += fluff;
    let num = p1.0 / 2 + p2.0 / 2;
    let num2 = c.width / 2 + dist_fluff;
    let mut i = layer_start;
    while i < layer_end {
        let num3 = i;
        for j in p1.0..=p2.0 {
            for k in p1.1..=p2.1 {
                if !in_world(c, j, k, 10) {
                    return;
                }
                if length(sub((c.center_x, c.center_y), ((j * 16) as f32, (k * 16) as f32))) > num2 as f32 {
                    continue;
                }
                let (active, ty) = env.tile_safely(j, k);
                if !active {
                    continue;
                }
                let (solid, solid_top, frame_important) = env.tile_sets(ty);
                if !solid || solid_top || frame_important {
                    continue;
                }
                let (active2, ty2) = env.tile_safely(j, k - 1);
                if active2 {
                    let (solid2, top2, _) = env.tile_sets(ty2);
                    if solid2 && !top2 {
                        continue;
                    }
                }
                let num4 = env.tile_dust_amount(j, k);
                for _ in 0..num4 {
                    let d = env.make_tile_dust(j, k);
                    let vy = env.dust_get(d, field::VEL_Y) - (3.0 + num3 as f32 * 1.5);
                    env.dust_set(d, field::VEL_Y, vy);
                    let vy = env.dust_get(d, field::VEL_Y) * next_float(env);
                    env.dust_set(d, field::VEL_Y, vy);
                    let s = env.dust_get(d, field::SCALE) + num3 as f32 * 0.03;
                    env.dust_set(d, field::SCALE, s);
                }
                if num3 >= 2 {
                    for _ in 0..num4 - 1 {
                        let d = env.make_tile_dust(j, k);
                        let vy = env.dust_get(d, field::VEL_Y) - (1.0 + num3 as f32);
                        env.dust_set(d, field::VEL_Y, vy);
                        let vy = env.dust_get(d, field::VEL_Y) * next_float(env);
                        env.dust_set(d, field::VEL_Y, vy);
                    }
                }
                if num4 > 0 && env.rand_next(3) != 0 {
                    let num5 = (num - j).wrapping_abs() as f32 / (max_spread / 2.0);
                    let ty = 61 + env.rand_next(3);
                    let g = env.new_gore(c.pos_x, c.pos_y, 0.0, 0.0, ty, 1.0 - num3 as f32 * 0.15 + num5 * 0.5);
                    let vy = env.gore_get(g, field::VEL_Y) - (0.1 + num3 as f32 * 0.5 + num5 * num3 as f32 * 1.0);
                    env.gore_set(g, field::VEL_Y, vy);
                    let vy = env.gore_get(g, field::VEL_Y) * next_float(env);
                    env.gore_set(g, field::VEL_Y, vy);
                    env.gore_set(g, field::POS_X, (j * 16 + 20) as f32);
                    env.gore_set(g, field::POS_Y, (k * 16 + 20) as f32);
                }
            }
        }
        i += layer_jump;
    }
}

/// `Projectile.DoRainbowCrystalStaffExplosion()` (pristine 80335). `max_dust_to_draw` is `Main.maxDustToDraw` (6000).
pub fn rainbow_crystal_explosion(c: &BurstCtx, env: &mut impl BurstEnv, max_dust_to_draw: i32) {
    let max = 3.1415927410125732f64;
    let a = env.rand_double() * max;
    let b = env.rand_double() * max;
    let sp = rot((0.0, -3.0), a - b);
    let num = env.rand_range(7, 13) as f32;
    let vector = (2.1f32, 2.0f32);
    let mut color = hsl_to_rgb(c.ai0, 1.0, 0.5, 255);
    color = (color & 0x00ff_ffff) | 0xff00_0000;
    let center = (c.center_x, c.center_y);
    for pass in 0..2 {
        let mut n2 = 0.0f32;
        while n2 < num {
            let d = env.new_dust(center.0, center.1, 0, 0, 267, 0.0, 0.0, 0, color, 1.0);
            env.dust_set(d, field::POS_X, center.0);
            env.dust_set(d, field::POS_Y, center.1);
            let r = rot(sp, (PI2 * n2 / num) as f64);
            let k = 0.8 + next_float(env) * 0.4;
            set_dust_vel(env, d, mul((r.0 * vector.0, r.1 * vector.1), k));
            if pass == 1 {
                let k = next_float(env) * 0.8;
                scale_dust_vel(env, d, k);
            }
            env.dust_no_gravity(d, true);
            if pass == 0 {
                env.dust_set(d, field::SCALE, 2.0);
            } else {
                let s = next_float(env) * 1.0;
                env.dust_set(d, field::SCALE, s);
            }
            let f = next_float(env) * 2.0;
            env.dust_set(d, field::FADE_IN, f);
            if d != max_dust_to_draw {
                let e = env.clone_dust(d);
                let s = env.dust_get(e, field::SCALE) / 2.0;
                env.dust_set(e, field::SCALE, s);
                let f = env.dust_get(e, field::FADE_IN) / 2.0;
                env.dust_set(e, field::FADE_IN, f);
                env.dust_color(e, WHITE);
            }
            n2 += 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_matches_known_values() {
        assert_eq!(hsl_to_rgb(0.0, 1.0, 0.5, 255), rgba(255, 0, 0, 255));
        assert_eq!(hsl_to_rgb(1.0 / 3.0, 1.0, 0.5, 255), rgba(0, 255, 0, 255));
        assert_eq!(hsl_to_rgb(0.5, 0.0, 0.5, 7), rgba(128, 128, 128, 7));
    }

    #[test]
    fn color_lerp_truncates() {
        // FNA (checked on the game's Mono): Lerp(Red, White, 0.37) = (255, 94, 94, 255).
        assert_eq!(color_lerp(rgba(255, 0, 0, 255), WHITE, 0.37), rgba(255, 94, 94, 255));
        assert_eq!(color_lerp(rgba(255, 0, 0, 255), WHITE, 7.0), WHITE);
    }

    #[test]
    fn celeb_colors() {
        assert_eq!(celeb2_color(2.9), rgba(255, 215, 0, 255));
        assert_eq!(celeb2_color(f32::NAN), 0);
    }
}
