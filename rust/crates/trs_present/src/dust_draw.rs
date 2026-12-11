//! Dust drawing (`plans/69-entities-dust-backgrounds-shaders.md`, step 7b part 2): `Main.DrawDust` (pristine `Main.cs`
//! 39679-39897), `Dust.GetAlpha` (`Dust.cs` 2497-2800) and `Dust.GetColor` (2801-2846), as draw-list sprites.
//!
//! The lighting is an input (`light`, vanilla's `Lighting.GetColor(x, y)`); the texture is an input (`Images/Dust`, the
//! renderer's id). Vanilla's `SpriteBatch.Draw` calls become [`DustSprite`]s in the same order, with the same
//! arguments: `sprite.dst` is where the origin lands (`pos`), and its size is the source size times the scale, as the
//! [`trs_render::Sprite`] contract says. `shader` is the dust's dye (`Dust.shader`): vanilla ends the batch and draws
//! that dust immediately with the dye applied; the port records it for the dye path (7g).
//!
//! Colours: XNA's `Color` operators and constructors are modelled by the `ci`, `mul`, `lerp` and `unit_byte` helpers.
//! Which rounding and clamping they use is decided by the draw record (the example `dust_draw_check`), see the plan.

use trs_render::{Blend, Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::dust::{Color, Dust, DustPool, Rect, Vec2};

/// The scalar state `DrawDust` reads from `Main` (screen, the dust budget, the day and the disco colours) and the texture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawEnv {
    pub screen_position: Vec2,
    pub screen_width: i32,
    pub screen_height: i32,
    pub max_dust_to_draw: i32,
    /// `Main.mouseTextColor` (a byte), read by `GetAlpha` for type 157.
    pub mouse_text_color: u8,
    /// `Main.dayTime`; at night type 327 draws from `Main.rand` (`rng`).
    pub day_time: bool,
    /// `Main.DiscoR`, `DiscoG`, `DiscoB`.
    pub disco: [i32; 3],
    /// `Images/Dust`.
    pub dust_texture: TextureId,
}

/// One `SpriteBatch.Draw` of `DrawDust`, in call order, with the dust's dye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DustSprite {
    pub sprite: Sprite,
    /// `Dust.shader` as the item id, `None` for no dye.
    pub shader: Option<u32>,
}

const WHITE: Color = Color::new(255, 255, 255, 255);

/// The int constructor `Color(int, int, int, int)`: each channel clamped to 0..255. The draw record decides this one:
/// wrapping to the low byte (`v & 255`) gives 531 mismatches (type 264 has G + 127 = 343), so the clamp is vanilla's.
fn ci(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

fn color_i(r: i32, g: i32, b: i32, a: i32) -> Color {
    Color::new(ci(r), ci(g), ci(b), ci(a))
}

/// `Color * float` (XNA): each channel `(int)((float)channel * scale)`, through the int constructor. Truncation is decided
/// by the record: rounding gives 38 mismatches with the engine light.
pub fn mul(c: Color, s: f32) -> Color {
    color_i(
        (f32::from(c.r) * s) as i32,
        (f32::from(c.g) * s) as i32,
        (f32::from(c.b) * s) as i32,
        (f32::from(c.a) * s) as i32,
    )
}

/// `Color.Lerp(a, b, amount)` (XNA): `amount` clamped to 0..1, each channel `(int)(a + (b - a) * amount)`. Truncation is
/// decided by the record: rounding gives 85 mismatches with the engine light.
pub fn lerp(a: Color, b: Color, amount: f32) -> Color {
    let t = amount.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as i32;
    color_i(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

/// One channel of `Color(Vector3)` / `Color(Vector4)`: `value * 255`, truncated and clamped. Not decided by the record:
/// with the constant white light the product is exact, and with the engine light (the `DRAW_LIGHT` run) rounding gives
/// the same 0 mismatches. Truncation is kept, as XNA's float-to-byte conversion; the record does not show otherwise.
fn unit_byte(v: f32) -> u8 {
    ((v * 255.0) as i32).clamp(0, 255) as u8
}

/// `Color.ToVector3()` / `ToVector4()` channel: `channel / 255f`.
fn unit(c: u8) -> f32 {
    f32::from(c) / 255f32
}

/// `Lighting.GetColor((int)((double)X + 4.0) / 16, (int)((double)Y + 4.0) / 16)`: the light at a dust's centre.
fn light_at_double(light: &dyn Fn(i32, i32) -> Color, p: Vec2) -> Color {
    light((((f64::from(p.x)) + 4.0) as i32) / 16, (((f64::from(p.y)) + 4.0) as i32) / 16)
}

/// `Dust.GetVisualRotation()`.
pub fn visual_rotation(d: &Dust) -> f32 {
    if d.kind == 304 { 0f32 } else { d.rotation }
}

/// `Dust.GetVisualScale()`.
pub fn visual_scale(d: &Dust) -> f32 {
    if d.kind == 304 { 1f32 } else { d.scale }
}

/// `Dust.GetColor(newColor)` (Dust.cs 2801-2846).
pub fn get_color(d: &Dust, new_color: Color) -> Color {
    if d.kind == 284 {
        return Color::TRANSPARENT;
    }
    let ch = |own: u8, n: u8| (i32::from(own) - (255 - i32::from(n))).clamp(0, 255);
    color_i(
        ch(d.color.r, new_color.r),
        ch(d.color.g, new_color.g),
        ch(d.color.b, new_color.b),
        ch(d.color.a, new_color.a),
    )
}

/// `Dust.GetAlpha(newColor)` (Dust.cs 2497-2800). `rng` is the presentation stream (vanilla's `Main.rand`, type 327 at
/// night only).
pub fn get_alpha(d: &Dust, new_color: Color, env: &DrawEnv, rng: &mut UnifiedRandom) -> Color {
    if d.full_bright {
        return WHITE;
    }
    let num = (255 - d.alpha) as f32 / 255f32;
    let t = d.kind;
    let c = d.color;
    match t {
        323 => return WHITE,
        308 | 309 => return Color::new(225, 200, 250, 190),
        324 => return mul(Color::new(225, 200, 250, 190), num),
        299 => return Color::new(50, 255, 50, 200),
        300 => return Color::new(50, 200, 255, 255),
        301 => return Color::new(255, 50, 125, 200),
        305 => return Color::new(200, 50, 200, 200),
        _ => {}
    }
    if t == 304 {
        return mul(WHITE, num);
    }
    if t == 306 {
        return mul(c, num);
    }
    if t == 292 {
        return WHITE;
    }
    if t == 259 {
        return Color::new(230, 230, 230, 230);
    }
    if t == 261 {
        return Color::new(230, 230, 230, 115);
    }
    if t == 254 || t == 255 {
        return Color::new(255, 255, 255, 0);
    }
    if t == 258 {
        return Color::new(150, 50, 50, 0);
    }
    if t == 263 || t == 264 {
        let col = color_i(i32::from(c.r) / 2 + 127, i32::from(c.g) + 127, i32::from(c.b) + 127, i32::from(c.a) / 8);
        return mul(col, 0.5f32);
    }
    if t == 235 {
        return Color::new(255, 255, 255, 0);
    }
    if ((86..=91).contains(&t) || t == 262 || t == 286 || t == 138 || t == 325) && !d.no_light {
        return Color::new(255, 255, 255, 0);
    }
    if t == 213 || t == 260 {
        let n = (d.scale / 2.5f32 * 255f32) as i32;
        return color_i(n, n, n, n);
    }
    if t == 64 && d.alpha == 255 && d.no_light {
        return Color::new(255, 255, 255, 0);
    }
    if t == 197 {
        return Color::new(250, 250, 250, 150);
    }
    if (110..=114).contains(&t) || t == 311 || t == 312 || t == 313 {
        return Color::new(200, 200, 200, 0);
    }
    if t == 204 {
        return Color::new(255, 255, 255, 0);
    }
    if t == 181 {
        return Color::new(200, 200, 200, 0);
    }
    if t == 182 || t == 206 {
        return Color::new(255, 255, 255, 0);
    }
    if t == 159 {
        return Color::new(250, 250, 250, 50);
    }
    if t == 163 || t == 205 {
        return Color::new(250, 250, 250, 0);
    }
    if t == 170 {
        return Color::new(200, 200, 200, 100);
    }
    if t == 180 {
        return Color::new(200, 200, 200, 0);
    }
    if t == 175 {
        return Color::new(200, 200, 200, 0);
    }
    if t == 183 {
        return Color::new(50, 0, 0, 0);
    }
    if t == 172 {
        return Color::new(250, 250, 250, 150);
    }
    if t == 160 || t == 162 || t == 164 || t == 173 {
        let n = (250f32 * d.scale) as i32;
        return color_i(n, n, n, 0);
    }
    if t == 92 || t == 106 || t == 107 {
        return Color::new(255, 255, 255, 0);
    }
    if t == 185 {
        return Color::new(200, 200, 255, 125);
    }
    if t == 127 || t == 187 {
        return Color::new(new_color.r, new_color.g, new_color.b, 25);
    }
    if t == 156 || t == 230 || t == 234 {
        return Color::new(255, 255, 255, 0);
    }
    if t == 270 {
        return color_i(
            i32::from(new_color.r) / 2 + 127,
            i32::from(new_color.g) / 2 + 127,
            i32::from(new_color.b) / 2 + 127,
            25,
        );
    }
    if t == 271 {
        return color_i(
            i32::from(new_color.r) / 2 + 127,
            i32::from(new_color.g) / 2 + 127,
            i32::from(new_color.b) / 2 + 127,
            127,
        );
    }
    let plain25 = [6, 242, 174, 135, 75, 20, 21, 231, 169, 158, 293, 294, 295, 296, 297, 298, 307, 310];
    if plain25.contains(&t) || (130..=134).contains(&t) {
        return Color::new(new_color.r, new_color.g, new_color.b, 25);
    }
    if t == 278 {
        let mut result = Color::new(
            unit_byte(unit(new_color.r) * unit(c.r)),
            unit_byte(unit(new_color.g) * unit(c.g)),
            unit_byte(unit(new_color.b) * unit(c.b)),
            0,
        );
        result.a = 25;
        return result;
    }
    if (219..=223).contains(&t) {
        let nc = lerp(new_color, WHITE, 0.5f32);
        return Color::new(nc.r, nc.g, nc.b, 25);
    }
    if t == 226 || t == 272 {
        let nc = lerp(new_color, WHITE, 0.8f32);
        return Color::new(nc.r, nc.g, nc.b, 25);
    }
    if t == 228 {
        let nc = lerp(new_color, WHITE, 0.8f32);
        return Color::new(nc.r, nc.g, nc.b, 25);
    }
    if t == 279 {
        let a = new_color.a;
        let nc = lerp(new_color, WHITE, 0.8f32);
        return mul(Color::new(nc.r, nc.g, nc.b, a), d.scale.min(1f32));
    }
    if t == 229 || t == 269 {
        let nc = lerp(new_color, WHITE, 0.6f32);
        return Color::new(nc.r, nc.g, nc.b, 25);
    }
    if (t == 68 || t == 70) && d.no_gravity {
        return Color::new(255, 255, 255, 0);
    }
    if t == 157 {
        // Main.mouseTextColor is a byte; the constructor receives negative values for it (-1.6 at 0).
        let num7 = f32::from(env.mouse_text_color) / 100f32 - 1.6f32;
        let mut n4 = (255f32 * num7) as i32;
        let mut n5 = (255f32 * num7) as i32;
        let mut n6 = (255f32 * num7) as i32;
        let n8 = (100f32 * num7) as i32;
        n4 += 50;
        if n4 > 255 {
            n4 = 255;
        }
        n5 += 50;
        if n5 > 255 {
            n5 = 255;
        }
        n6 += 50;
        if n6 > 255 {
            n6 = 255;
        }
        return color_i(n4, n5, n6, n8);
    }
    if t == 284 {
        let mut result = Color::new(
            unit_byte(unit(new_color.r) * unit(c.r)),
            unit_byte(unit(new_color.g) * unit(c.g)),
            unit_byte(unit(new_color.b) * unit(c.b)),
            unit_byte(unit(new_color.a) * unit(c.a)),
        );
        result.a = c.a;
        return result;
    }
    if t == 327 && !env.day_time {
        let mut nc = new_color;
        let disco = env.disco;
        let n4 = ((rng.next_float() * 0.04f32 + 0.1f32 + disco[0] as f32 / 800f32) as i32) * 255;
        let n5 = ((rng.next_float() * 0.04f32 + 0.1f32 + disco[1] as f32 / 800f32) as i32) * 255;
        let n6 = ((rng.next_float() * 0.04f32 + 0.1f32 + disco[2] as f32 / 800f32) as i32) * 255;
        if n4 > i32::from(nc.r) {
            nc.r = n4 as u8;
        }
        if n5 > i32::from(nc.g) {
            nc.g = n5 as u8;
        }
        if n6 > i32::from(nc.b) {
            nc.b = n6 as u8;
        }
        return nc;
    }
    if t == 58 {
        return Color::new(255, 255, 255, 0);
    }
    let mut num = num;
    if matches!(t, 15 | 274 | 20 | 21 | 29 | 35 | 41 | 44 | 27 | 45 | 55 | 56 | 57 | 58 | 73 | 74) {
        num = (num + 3f32) / 4f32;
    } else if t == 43 {
        num = (num + 9f32) / 10f32;
    } else {
        if (244..=247).contains(&t) {
            return Color::new(255, 255, 255, 0);
        }
        if t == 66 {
            return Color::new(new_color.r, new_color.g, new_color.b, 0);
        }
        if t == 267 {
            return Color::new(c.r, c.g, c.b, 0);
        }
        if t == 71 {
            return Color::new(200, 200, 200, 0);
        }
        if t == 72 {
            return Color::new(200, 200, 200, 200);
        }
    }
    let n4 = (f32::from(new_color.r) * num) as i32;
    let n5 = (f32::from(new_color.g) * num) as i32;
    let n6 = (f32::from(new_color.b) * num) as i32;
    let n9 = (i32::from(new_color.a) - d.alpha).clamp(0, 255);
    color_i(n4, n5, n6, n9)
}

fn emit(out: &mut Vec<DustSprite>, shader: Option<u32>, sprite: Sprite) {
    out.push(DustSprite { sprite, shader });
}

fn sprite(tex: TextureId, src: Rect, pos: Vec2, color: Color, rot: f32, origin: Vec2, scale: f32) -> Sprite {
    Sprite {
        texture: tex,
        src: [src.x as f32, src.y as f32, src.width as f32, src.height as f32],
        dst: [pos.x, pos.y, src.width as f32 * scale, src.height as f32 * scale],
        color: [unit(color.r), unit(color.g), unit(color.b), unit(color.a)],
        corners: None,
        rot,
        origin: [origin.x, origin.y],
        flip_x: false,
        flip_y: false,
        blend: Blend::Alpha,
        shader: trs_render::ShaderId::NONE,
        params: [0.0; 8],
        dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point,
    }
}

/// `Main.DrawDust()`: the dust pool drawn in vanilla's order. Dust outside the screen's budget rectangle is deactivated
/// as vanilla does (`dust.active = false`), and so is a dust whose colour comes out black. Returns the draws in order.
pub fn draw_dust(
    pool: &mut DustPool,
    env: &DrawEnv,
    light: &dyn Fn(i32, i32) -> Color,
    rng: &mut UnifiedRandom,
    out: &mut Vec<DustSprite>,
) {
    let sp = env.screen_position;
    let rect = Rect {
        x: sp.x as i32 - 1000,
        y: sp.y as i32 - 1050,
        width: env.screen_width + 2000,
        height: env.screen_height + 2100,
    };
    let tex = env.dust_texture;
    let count = (env.max_dust_to_draw.max(0) as usize).min(pool.dust.len());
    for i in 0..count {
        let d = &mut pool.dust[i];
        if !d.active {
            continue;
        }
        let touches = Rect { x: d.position.x as i32, y: d.position.y as i32, width: 4, height: 4 }.intersects(&rect);
        if !touches {
            d.active = false;
            continue;
        }
        let shader = d.shader;
        let kind = d.kind;
        let frame = d.frame;
        let mut scale = visual_scale(d);
        let vel = d.velocity;
        let pos = d.position;
        let rot = visual_rotation(d);
        if (130..=134).contains(&kind) {
            let mut num = (vel.x.abs() + vel.y.abs()) * 0.3f32 * 10f32;
            if num > 10f32 {
                num = 10f32;
            }
            let mut j = 0;
            while (j as f32) < num {
                let v = pos - vel * (j as f32);
                let scale2 = d.scale * (1f32 - j as f32 / 10f32);
                let col = get_alpha(d, light_at_double(light, pos), env, rng);
                emit(out, shader, sprite(tex, frame, v - sp, col, rot, Vec2::new(4.0, 4.0), scale2));
                j += 1;
            }
        } else if kind == 278 {
            let mut num = (vel.x.abs() + vel.y.abs()) * 0.3f32 * 10f32;
            if num > 10f32 {
                num = 10f32;
            }
            let origin = Vec2::new(4.0, 4.0);
            let mut k = 0;
            while (k as f32) < num {
                let v = pos - vel * (k as f32);
                let scale3 = d.scale * (1f32 - k as f32 / 10f32);
                let lc = light(((pos.x + 4f32) as i32) / 16, ((pos.y + 4f32) as i32) / 16);
                let col = get_alpha(d, lc, env, rng);
                emit(out, shader, sprite(tex, frame, v - sp, col, rot, origin, scale3));
                k += 1;
            }
        } else if (219..=223).contains(&kind) && d.fade_in == 0f32 {
            let mut num = (vel.x.abs() + vel.y.abs()) * 0.3f32 * 10f32;
            if num > 10f32 {
                num = 10f32;
            }
            let mut l = 0;
            while (l as f32) < num {
                let v = pos - vel * (l as f32);
                let scale4 = d.scale * (1f32 - l as f32 / 10f32);
                let col = get_alpha(d, light_at_double(light, pos), env, rng);
                emit(out, shader, sprite(tex, frame, v - sp, col, rot, Vec2::new(4.0, 4.0), scale4));
                l += 1;
            }
        } else if kind == 264 && d.fade_in == 0f32 {
            let mut num = (vel.x.abs() + vel.y.abs()) * 10f32;
            if num > 10f32 {
                num = 10f32;
            }
            let mut m = 0;
            while (m as f32) < num {
                let v = pos - vel * (m as f32);
                let scale5 = d.scale * (1f32 - m as f32 / 10f32);
                let lc = light_at_double(light, pos);
                let col = mul(get_alpha(d, lc, env, rng), 0.3f32);
                emit(out, shader, sprite(tex, frame, v - sp, col, rot, Vec2::new(5.0, 5.0), scale5));
                let col2 = get_color(d, col);
                emit(out, shader, sprite(tex, frame, v - sp, col2, rot, Vec2::new(5.0, 5.0), scale5));
                m += 1;
            }
        } else if (kind == 226 || kind == 272) && d.fade_in == 0f32 {
            let mut num = (vel.x.abs() + vel.y.abs()) * 0.3f32 * 10f32;
            if num > 10f32 {
                num = 10f32;
            }
            let mut n = 0;
            while (n as f32) < num {
                let v = pos - vel * (n as f32);
                let scale6 = d.scale * (1f32 - n as f32 / 10f32);
                let mut col = get_alpha(d, light_at_double(light, pos), env, rng);
                if let crate::dust::CustomData::Color(_) = d.custom_data {
                    col = get_color(d, col);
                }
                emit(out, shader, sprite(tex, frame, v - sp, col, rot, Vec2::new(4.0, 4.0), scale6));
                n += 1;
            }
        } else if kind == 331 && d.fade_in == 0f32 {
            let mut num = (vel.x.abs() + vel.y.abs()) * 0.3f32 * 10f32;
            if num > 10f32 {
                num = 10f32;
            }
            let mut white = get_alpha(d, WHITE, env, rng);
            white = get_color(d, white);
            let mut q = 0;
            while (q as f32) < num {
                let v = pos - vel * (q as f32);
                let scale7 = d.scale * (1f32 - q as f32 / 10f32);
                emit(out, shader, sprite(tex, frame, v - sp, white, rot, Vec2::new(4.0, 4.0), scale7));
                q += 1;
            }
        }
        let mut new_color = light_at_double(light, pos);
        if kind == 6 || kind == 15 || (59..=64).contains(&kind) {
            new_color = WHITE;
        }
        new_color = get_alpha(d, new_color, env, rng);
        if kind == 213 {
            scale = 1f32;
        }
        if kind == 331 {
            let num8 = 2f32;
            for num9 in 0..4 {
                let mut zero = Vec2::ZERO;
                match num9 {
                    0 => zero.x = num8,
                    1 => zero.x = -num8,
                    2 => zero.y = num8,
                    _ => zero.y = -num8,
                }
                let col = get_alpha(d, d.color, env, rng);
                emit(out, shader, sprite(tex, frame, pos - sp + zero, col, visual_rotation(d), Vec2::new(4.0, 4.0), scale));
            }
            emit(out, shader, sprite(tex, frame, pos - sp, WHITE, visual_rotation(d), Vec2::new(4.0, 4.0), scale));
        } else {
            emit(out, shader, sprite(tex, frame, pos - sp, new_color, rot, Vec2::new(4.0, 4.0), scale));
            let own = d.color;
            if own != Color::TRANSPARENT {
                let color6 = get_color(d, new_color);
                if color6 != Color::TRANSPARENT {
                    emit(out, shader, sprite(tex, frame, pos - sp, color6, visual_rotation(d), Vec2::new(4.0, 4.0), scale));
                }
            }
        }
        if new_color == Color::new(0, 0, 0, 255) {
            d.active = false;
        }
    }
}
