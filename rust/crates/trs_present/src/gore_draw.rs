//! Gore drawing (`plans/69-entities-dust-backgrounds-shaders.md`, step 7b part 2): `Main.DrawGore`, `Main.DrawGoreBehind`
//! (pristine `Main.cs` 22249-22310 and 22280-22330) as draw-list sprites, in vanilla's order.
//!
//! Lighting is an input (`light`, `Lighting.GetColor(x, y)`), and so are the sheet sizes (`sizes`, the texture's width
//! and height, `null` when vanilla's `LoadGore` has not loaded the sheet) and the renderer's texture ids (`texture`).
//! `Gore.GetAlpha` is [`crate::gore::get_alpha`].

use trs_render::{Blend, Sprite, TextureId};

use crate::dust::{Color, Vec2};
use crate::gore::{get_alpha, is_drip, Gore, GorePool};

/// The scalar state the gore draws read from `Main`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoreDrawEnv {
    pub screen_position: Vec2,
}

/// What `DrawGore` returns to `Main` through `drawBackGore`: whether a drip gore was skipped for the behind pass.
pub struct GoreDrawResult {
    pub draw_back_gore: bool,
}

fn sprite(tex: TextureId, src: [f32; 4], pos: Vec2, color: Color, rot: f32, origin: Vec2, scale: f32) -> Sprite {
    Sprite {
        texture: tex,
        src,
        dst: [pos.x, pos.y, src[2] * scale, src[3] * scale],
        color: [
            f32::from(color.r) / 255f32,
            f32::from(color.g) / 255f32,
            f32::from(color.b) / 255f32,
            f32::from(color.a) / 255f32,
        ],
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

/// One gore's `SpriteBatch.Draw` (the multi-cell or the single-sheet branch of vanilla's loop). The multi-cell position
/// has `- 2f` in both loops; `extra_1217` is `DrawGore`'s extra 4 for type 1217 (`DrawGoreBehind` has none).
fn draw_one(
    g: &Gore,
    env: &GoreDrawEnv,
    light: &dyn Fn(i32, i32) -> Color,
    tex: TextureId,
    (tw, th): (i32, i32),
    extra_1217: bool,
    out: &mut Vec<Sprite>,
) {
    let sp = env.screen_position;
    if g.frame.columns > 1 || g.frame.rows > 1 {
        let src = g.frame.source_rect(tw, th);
        let mut vector = Vec2::ZERO;
        if extra_1217 && g.kind == 1217 {
            vector.y += 4f32;
        }
        let lc = light(
            ((f64::from(g.position.x) + f64::from(src.width) * 0.5) as i32) / 16,
            ((f64::from(g.position.y) + f64::from(src.height) * 0.5) / 16.0) as i32,
        );
        let alpha = get_alpha(g, lc);
        let pos = Vec2::new(
            g.position.x - sp.x + (src.width / 2) as f32,
            g.position.y - sp.y + (src.height / 2) as f32 - 2f32,
        ) + vector;
        let origin = Vec2::new((src.width / 2) as f32, (src.height / 2) as f32);
        out.push(sprite(
            tex,
            [src.x as f32, src.y as f32, src.width as f32, src.height as f32],
            pos,
            alpha,
            g.rotation,
            origin,
            g.scale,
        ));
    } else {
        let lc = light(
            ((f64::from(g.position.x) + f64::from(tw) * 0.5) as i32) / 16,
            ((f64::from(g.position.y) + f64::from(th) * 0.5) / 16.0) as i32,
        );
        let alpha = get_alpha(g, lc);
        let pos = Vec2::new(g.position.x - sp.x + (tw / 2) as f32, g.position.y - sp.y + (th / 2) as f32);
        let origin = Vec2::new((tw / 2) as f32, (th / 2) as f32);
        out.push(sprite(tex, [0.0, 0.0, tw as f32, th as f32], pos, alpha, g.rotation, origin, g.scale));
    }
}

/// `Main.DrawGore()`: every active gore with a type above 0, in slot order. A drip gore outside frames 7-9 is left for
/// the behind pass (`drawBackGore`).
pub fn draw_gore(
    pool: &GorePool,
    env: &GoreDrawEnv,
    light: &dyn Fn(i32, i32) -> Color,
    texture: &dyn Fn(i32) -> TextureId,
    sizes: &dyn Fn(i32) -> Option<(i32, i32)>,
    out: &mut Vec<Sprite>,
) -> GoreDrawResult {
    let mut draw_back_gore = false;
    for g in &pool.gore {
        if !g.active || g.kind <= 0 {
            continue;
        }
        if is_drip(g.kind) && (g.frame.current_row < 7 || g.frame.current_row > 9) {
            draw_back_gore = true;
            continue;
        }
        let Some(size) = sizes(g.kind) else { continue };
        draw_one(g, env, light, texture(g.kind), size, true, out);
    }
    GoreDrawResult { draw_back_gore }
}

/// `Main.DrawGoreBehind()`: the drip gores outside frames 7-9 (the ones `draw_gore` left).
pub fn draw_gore_behind(
    pool: &GorePool,
    env: &GoreDrawEnv,
    light: &dyn Fn(i32, i32) -> Color,
    texture: &dyn Fn(i32) -> TextureId,
    sizes: &dyn Fn(i32) -> Option<(i32, i32)>,
    out: &mut Vec<Sprite>,
) {
    for g in &pool.gore {
        if !g.active || g.kind <= 0 {
            continue;
        }
        if !(is_drip(g.kind) && (g.frame.current_row < 7 || g.frame.current_row > 9)) {
            continue;
        }
        let Some(size) = sizes(g.kind) else { continue };
        draw_one(g, env, light, texture(g.kind), size, false, out);
    }
}
