//! Plan 69, 7g4 s3: the vertex strips of the projectile drawers (pristine `Graphics/*Drawer.cs`, `FinalFractalHelper.cs`): the
//! strip each drawer builds for one projectile state, with vanilla's colour and width functions. The misc pass name is the
//! registration's pass (`MagicMissile` for the four registrations that share it, `FinalFractalVertex` for the fractal and the
//! blade), which the record prints as `misc`. The uniforms (`uColor`, `uOpacity`, ...) are 7g4 s4's, not here.
//!
//! `Utils.GetLerpValue(from, to, t)` is unclamped unless the call says `clamped: true` (XNA default false): each call below
//! keeps vanilla's flag. EmpressBladeDrawer (946) is not here: its colours come from `Projectile.GetFairyQueenWeaponsColor`,
//! which needs the owner's name and `Player.maxMinions` (plan 69, 7g4 s3 status).

use crate::npc_draw::{clerp, cmul, hsl_to_rgb, lerp_value, Rgba};
use crate::vertex_strip::{StripVertex, VertexStrip, V2};

/// What a drawer's `Draw` puts on the screen for one projectile: the misc pass and the strip's vertices and indices.
#[derive(Debug)]
pub struct StripDraw {
    pub misc: &'static str,
    pub uni: Uniforms,
    pub verts: Vec<StripVertex>,
    pub indices: Vec<i16>,
}

/// The `MiscShaderData` uniforms the drawer sets with `Use*` (vanilla's record prints them as `u`): `uColor`, `uSecondaryColor`,
/// `uSaturation`, `uOpacity`, `uShaderSpecificData`. The defaults are `One`, `One`, 1, 1 and `Zero`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uniforms {
    pub col: [f32; 3],
    pub sec: [f32; 3],
    pub sat: f32,
    pub op: f32,
    pub ssd: [f32; 4],
}

impl Uniforms {
    fn plain() -> Self {
        Uniforms { col: [1.0; 3], sec: [1.0; 3], sat: 1.0, op: 1.0, ssd: [0.0; 4] }
    }
}

/// The projectile fields a strip reads: `oldPos`, `oldRot`, `Size`, `Main.screenPosition`, `ai[1]`, `localAI[0]`, and
/// `Main.GlobalTimeWrappedHourly` (the snapshot's clock).
pub struct StripState<'a> {
    pub type_id: i32,
    pub old_pos: &'a [V2],
    pub old_rot: &'a [f32],
    pub size: V2,
    pub screen: V2,
    pub ai1: f32,
    pub local_ai0: f32,
    pub gt: f32,
    /// `EmpressBladeDrawer`'s `ColorStart` and `ColorEnd` (946 only; `proj_draw_methods::empress_colours`).
    pub empress: Option<(Rgba, Rgba)>,
}

const WHITE: Rgba = [255, 255, 255, 255];
const VIOLET: Rgba = [238, 130, 238, 255];
const PURPLE: Rgba = [128, 0, 128, 255];
const ORANGE: Rgba = [255, 165, 0, 255];
const RED: Rgba = [255, 0, 0, 255];
const LIME_GREEN: Rgba = [50, 205, 50, 255];
const GREEN: Rgba = [0, 128, 0, 255];
const ORANGE_RED: Rgba = [255, 69, 0, 255];
const DARK_ORANGE: Rgba = [255, 140, 0, 255];
const SILVER: Rgba = [192, 192, 192, 255];
/// `Main.OurFavoriteColor` (the default; a user option the port keeps at vanilla's default).
const OUR_FAVORITE: Rgba = [255, 231, 69, 255];

/// `MathHelper.Lerp(a, b, t)`.
fn lerpf(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.GetLerpValue(from, to, t, clamped)`.
fn glv(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    lerp_value(from, to, t, clamped)
}

/// The strip of the procedural-padding drawers (MagicMissile, FlameLash, LightDisc, RainbowRod, the gem staff shots):
/// `PrepareStripWithProceduralPadding(oldPos, oldRot, colours, widths, -screenPosition + Size / 2)`, then `DrawTrail`.
fn procedural(s: &StripState, misc: &'static str, uni: Uniforms, colour: &dyn Fn(f32) -> Rgba, width: &dyn Fn(f32) -> f32) -> Option<StripDraw> {
    let offset = [-s.screen[0] + s.size[0] / 2.0, -s.screen[1] + s.size[1] / 2.0];
    let mut strip = VertexStrip::new();
    strip.prepare_strip_procedural(s.old_pos, s.old_rot, colour, width, offset, false);
    finish(&strip, misc, uni)
}

fn finish(strip: &VertexStrip, misc: &'static str, uni: Uniforms) -> Option<StripDraw> {
    strip.trail().map(|(v, i)| StripDraw { misc, uni, verts: v.to_vec(), indices: i.to_vec() })
}

/// The uniforms of a procedural drawer: its saturation and opacity (the `Use*` calls of its `Draw`).
fn uni_so(sat: f32, op: f32) -> Uniforms {
    Uniforms { sat, op, ..Uniforms::plain() }
}

/// MagicMissileDrawer (16).
fn magic_missile(s: &StripState) -> Option<StripDraw> {
    let colour = |p: f32| {
        let mut r = clerp(WHITE, VIOLET, glv(0.0, 0.7, p, true));
        r = cmul(r, 1.0 - glv(0.0, 0.98, p, false));
        r[3] /= 2;
        r
    };
    let width = |p: f32| lerpf(26.0, 32.0, glv(0.0, 0.2, p, true)) * glv(0.0, 0.07, p, true);
    procedural(s, "MagicMissile", uni_so(-2.8, 2.0), &colour, &width)
}

/// FlameLashDrawer (34). `transitToDark` from `localAI[0]`.
fn flame_lash(s: &StripState) -> Option<StripDraw> {
    let transit = glv(0.0, 6.0, s.local_ai0, true);
    let uni = uni_so(-2.0, lerpf(4.0, 8.0, transit));
    let colour = move |p: f32| {
        let lv = glv(0.0 - 0.1 * transit, 0.7 - 0.2 * transit, p, true);
        let mut r = cmul(clerp(clerp(WHITE, ORANGE, transit * 0.5), RED, lv), 1.0 - glv(0.0, 0.98, p, false));
        r[3] /= 8;
        r
    };
    let width = move |p: f32| {
        let mut lv = glv(0.0, 0.06 + transit * 0.01, p, true);
        lv = 1.0 - (1.0 - lv) * (1.0 - lv);
        lerpf(24.0 + transit * 16.0, 8.0, glv(0.0, 1.0, p, true)) * lv
    };
    procedural(s, "MagicMissile", uni, &colour, &width)
}

/// LightDiscDrawer (106).
fn light_disc(s: &StripState) -> Option<StripDraw> {
    let colour = |p: f32| {
        let num = 1.0 - p;
        let mut r = cmul(cmul([48, 63, 150, 255], num * num * num * num), 0.5);
        r[3] = 0;
        r
    };
    let width = |_p: f32| 16.0;
    procedural(s, "MagicMissile", uni_so(-2.8, 2.0), &colour, &width)
}

/// RainbowRodDrawer (79): the hue runs with the snapshot clock.
fn rainbow_rod(s: &StripState) -> Option<StripDraw> {
    let gt = s.gt;
    let colour = move |p: f32| {
        let value = hsl_to_rgb((p * 1.6 - gt) % 1.0, 1.0, 0.5);
        let mut r = cmul(clerp(WHITE, value, glv(-0.2, 0.5, p, true)), 1.0 - glv(0.0, 0.98, p, false));
        r[3] = 0;
        r
    };
    let width = |p: f32| {
        let lv = glv(0.0, 0.2, p, true);
        let num = 1.0 * (1.0 - (1.0 - lv) * (1.0 - lv));
        lerpf(0.0, 32.0, num)
    };
    procedural(s, "MagicMissile", uni_so(-2.8, 4.0), &colour, &width)
}

/// GemStaffShotDrawer with its `RainbowRod` pass (121-126, 597, 1120): the colours of Main.cs 28715-28753.
fn gem_staff(s: &StripState) -> Option<StripDraw> {
    // The three trail colours (`color4`, `trailColor`, `trailColor2`); the intensity is the `UseOpacity` of the shot (2, or 3 for 123).
    let intensity = if s.type_id == 123 { 3.0 } else { 2.0 };
    let (c1, c2, c3): (Rgba, Rgba, Rgba) = match s.type_id {
        122 | 1120 => (ORANGE, ORANGE, WHITE),
        123 => {
            let mut c4 = [60, 90, 255, 255];
            let mut trail = c4;
            let mut trail2 = c4;
            trail2[3] /= 2;
            trail[3] /= 2;
            c4[3] /= 2;
            (c4, trail, trail2)
        }
        124 => (LIME_GREEN, GREEN, WHITE),
        597 => (ORANGE_RED, DARK_ORANGE, WHITE),
        125 => (RED, RED, WHITE),
        126 => (SILVER, SILVER, WHITE),
        _ => (VIOLET, PURPLE, WHITE),
    };
    let colour = move |p: f32| {
        let value = clerp(c1, c2, p);
        cmul(clerp(c3, value, glv(-0.2, 0.5, p, true)), 1.0 - glv(0.0, 0.98, p, false))
    };
    let width = |_p: f32| 16.0;
    procedural(s, "MagicMissile", uni_so(-2.8, intensity), &colour, &width)
}

/// The fractal profiles of FinalFractalHelper.cs: (`fullBladeLength`, colour) by sword id (`ai[1]`).
pub(crate) fn fractal_profile(sword: i32) -> (f32, Rgba) {
    match sword {
        65 => (60.0, [236, 62, 192, 255]),
        1123 => (75.0, OUR_FAVORITE),
        46 => (65.0, [122, 66, 191, 255]),
        121 => (110.0, [254, 158, 35, 255]),
        190 => (105.0, [107, 203, 0, 255]),
        368 | 674 => (75.0, [236, 200, 19, 255]),
        273 | 675 => (70.0, [179, 54, 201, 255]),
        2880 => (70.0, [84, 234, 245, 255]),
        989 => (48.0, [91, 158, 232, 255]),
        1826 => (76.0, [252, 95, 4, 255]),
        3063 => (76.0, [254, 194, 250, 255]),
        3065 => (70.0, [237, 63, 133, 255]),
        757 => (70.0, [80, 222, 122, 255]),
        155 => (70.0, [56, 78, 210, 255]),
        795 => (72.0, [237, 28, 36, 255]),
        3018 => (75.0, [143, 215, 29, 255]),
        4144 => (45.0, [178, 255, 180, 255]),
        3507 => (45.0, [235, 166, 135, 255]),
        4956 => (86.0, [178, 255, 180, 255]),
        _ => (50.0, WHITE),
    }
}

/// FinalFractalHelper.Draw (933, 1100): the profile's colour and width, `PrepareStrip` with `oldPos.Length` pairs and
/// backsides, `DrawTrail` (the `FinalFractal` pass reads `FinalFractalVertex`).
fn final_fractal(s: &StripState) -> Option<StripDraw> {
    let (full, trail_color) = fractal_profile(s.ai1 as i32);
    let trail_width = full / 2.0;
    let colour = move |p: f32| {
        let mut r = cmul(trail_color, 1.0 - glv(0.0, 0.98, p, false));
        r[3] /= 2;
        r
    };
    let width = move |_p: f32| trail_width;
    let offset = [-s.screen[0] + s.size[0] / 2.0, -s.screen[1] + s.size[1] / 2.0];
    let mut strip = VertexStrip::new();
    strip.prepare_strip(s.old_pos, s.old_rot, &colour, &width, offset, Some(s.old_pos.len()), true);
    // The `Use*` calls of FinalFractalHelper.Draw: ShaderSpecificData (4, 0, 0, 4); saturation and opacity stay at their defaults.
    let uni = Uniforms { ssd: [4.0, 0.0, 0.0, 4.0], ..Uniforms::plain() };
    finish(&strip, "FinalFractalVertex", uni)
}

/// EmpressBladeDrawer (946): `PrepareStrip` with `oldPos.Length` pairs and backsides, width 36; the colour lerps `ColorStart` to
/// `ColorEnd` (clamped), fades to the tail (clamped) and halves its alpha. The `Use*` calls: ShaderSpecificData (1, 0, 0, 0.6).
fn empress_blade(s: &StripState) -> Option<StripDraw> {
    let (start, end) = s.empress?;
    let colour = move |p: f32| {
        let mut r = clerp(start, end, glv(0.0, 0.7, p, true));
        r = cmul(r, 1.0 - glv(0.0, 0.98, p, true));
        r[3] /= 2;
        r
    };
    let width = |_p: f32| 36.0;
    let offset = [-s.screen[0] + s.size[0] / 2.0, -s.screen[1] + s.size[1] / 2.0];
    let mut strip = VertexStrip::new();
    strip.prepare_strip(s.old_pos, s.old_rot, &colour, &width, offset, Some(s.old_pos.len()), true);
    let uni = Uniforms { ssd: [1.0, 0.0, 0.0, 0.6], ..Uniforms::plain() };
    finish(&strip, "FinalFractalVertex", uni)
}

/// The strip of one projectile state, when its drawer builds one (the 15 types of the 7g4 s3 check; 946 and 995 are not
/// here). `None`: the drawer draws no strip for this state (fewer than three vertices, as `DrawTrail`).
pub fn strip_draw(s: &StripState) -> Option<StripDraw> {
    match s.type_id {
        16 => magic_missile(s),
        34 => flame_lash(s),
        79 => rainbow_rod(s),
        106 => light_disc(s),
        121 | 122 | 123 | 124 | 125 | 126 | 597 | 1120 => gem_staff(s),
        933 | 1100 => final_fractal(s),
        946 => empress_blade(s),
        _ => None,
    }
}

/// The types of the strip check (7g4 s3): the 14 projectile types with a strip here (946 is not: its colours are open).
pub const STRIP_TYPES: [i32; 15] = [16, 34, 79, 106, 121, 122, 123, 124, 125, 126, 597, 1120, 933, 1100, 946];

/// One strip in the record's format (`DrawRecorder.Strip`): `{"strip":{"misc","u","n","v","i"}}`, floats as quoted IEEE bits.
pub fn strip_json(d: &StripDraw) -> String {
    let q = |f: f32| format!("\"{:08x}\"", f.to_bits());
    let u = &d.uni;
    let v: Vec<String> = d
        .verts
        .iter()
        .map(|x| {
            let c = x.color;
            format!("[{},{},{},{},{},{},{},{},{}]", q(x.pos[0]), q(x.pos[1]), c[0], c[1], c[2], c[3], q(x.uv[0]), q(x.uv[1]), q(x.uv[2]))
        })
        .collect();
    let i: Vec<String> = d.indices.iter().map(|x| x.to_string()).collect();
    format!(
        "{{\"strip\":{{\"misc\":\"{}\",\"u\":{{\"col\":[{},{},{}],\"sec\":[{},{},{}],\"sat\":{},\"op\":{},\"ssd\":[{},{},{},{}]}},\"n\":{},\"v\":[{}],\"i\":[{}]}}}}",
        d.misc,
        q(u.col[0]), q(u.col[1]), q(u.col[2]), q(u.sec[0]), q(u.sec[1]), q(u.sec[2]), q(u.sat), q(u.op),
        q(u.ssd[0]), q(u.ssd[1]), q(u.ssd[2]), q(u.ssd[3]),
        d.verts.len(), v.join(","), i.join(",")
    )
}

/// The `Images/Extra_N` the drawer's registration binds as `UseImage0..2` (DyeInitializer 461-484; `FinalFractalHelper.Draw`
/// rebinds 0 and 1 to Extra 201 and 193): MagicMissile 192/194/193, FlameLash 191/189/190, RainbowRod (79 and the gem staff
/// shots) 195/197/196, LightDisc 195/195/252, EmpressBlade 209/210.
pub fn strip_images(type_id: i32) -> [Option<u16>; 3] {
    match type_id {
        16 => [Some(192), Some(194), Some(193)],
        34 => [Some(191), Some(189), Some(190)],
        79 | 121..=126 | 597 | 1120 => [Some(195), Some(197), Some(196)],
        106 => [Some(195), Some(195), Some(252)],
        933 | 1100 => [Some(201), Some(193), None],
        946 => [Some(209), Some(210), None],
        _ => [None; 3],
    }
}

/// A strip as the GPU takes it (`trs_render::MiscDraw` minus the matrix, images and placement, which are the caller's).
pub struct StripMisc {
    /// The misc pass (`trs_render::ShaderId::misc(pass)`).
    pub pass: usize,
    pub registers: [[f32; 4]; 16],
    pub vertices: Vec<trs_render::MiscVertex>,
    pub indices: Vec<u16>,
}

/// `MiscShaderData.Apply` for a strip (no `DrawData`): the registers of its pass from the drawer's uniforms, `uTime` the
/// snapshot clock `time`, `uSourceRect` (0, 0, 4, 4), and the sizes of `UseImage0` and `UseImage1` (`image_sizes`). The vertices
/// are `VertexStrip.CustomVertexInfo` as `MiscVertex` (z 0); the indices are XNA's `short`s read as `u16`.
pub fn strip_misc(d: &StripDraw, time: f32, image_sizes: [(i32, i32); 2]) -> Result<StripMisc, String> {
    let pass = crate::misc_draw::misc_pass_index(d.misc).ok_or_else(|| format!("no misc pass {}", d.misc))?;
    let params = crate::misc_draw::MiscParams {
        color: d.uni.col,
        secondary_color: d.uni.sec,
        saturation: d.uni.sat,
        opacity: d.uni.op,
        shader_specific_data: d.uni.ssd,
        time,
        source_rect: [0.0, 0.0, 4.0, 4.0],
        draw_position: [0.0; 2],
        image_size0: [image_sizes[0].0 as f32, image_sizes[0].1 as f32],
        image_size1: [image_sizes[1].0 as f32, image_sizes[1].1 as f32],
    };
    let registers = crate::misc_draw::misc_registers(pass, &params)?;
    let vertices = d.verts.iter().map(|v| trs_render::MiscVertex { position: [v.pos[0], v.pos[1], 0.0], color: v.color, uv: v.uv }).collect();
    let indices = d.indices.iter().map(|&i| i as u16).collect();
    Ok(StripMisc { pass, registers, vertices, indices })
}

/// `MatrixTransform` of a strip (`UseProjectionMatrix`: `Main.GameViewMatrix.NormalizedTransformationMatrix`,
/// `SpriteViewMatrix.Rebuild`: `zoom * T(1/256, 1/256) * T(-0.5, -0.5) * OrthographicOffCenter(0, w, h, 0, 0, 1)`) for a `w` x
/// `h` viewport at `zoom` about the view's top left (as the client's `zoomed` scales its sprites), as XNA's row-vector `Matrix`
/// (`m[row][col]`). The `-0.5` is the half-pixel correction that matches the strip to the SpriteBatch quads, whose own
/// transform carries the same `-0.5` and the same `1/256` (`_transformationMatrix`); the client's sprite pass has neither
/// (pixel centres at the half), so the strip drops them too and stays aligned with its sprites: the relative offset is 0 in both.
pub fn normalized_view_matrix(w: f32, h: f32, zoom: f32) -> [[f32; 4]; 4] {
    // OrthographicOffCenter(0, w, h, 0, 0, 1): M11 2/w, M22 -2/h, M33 -1, M41 -1, M42 1, M43 0.
    [[zoom * (2.0 / w), 0.0, 0.0, 0.0], [0.0, zoom * (-2.0 / h), 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [-1.0, 1.0, 0.0, 1.0]]
}

#[cfg(test)]
mod strip_misc_tests {
    use super::*;

    #[test]
    fn view_matrix_maps_the_corners_of_the_viewport() {
        let m = normalized_view_matrix(200.0, 100.0, 1.0);
        let x = |px: f32, py: f32| (px * m[0][0] + py * m[1][0] + m[3][0], px * m[0][1] + py * m[1][1] + m[3][1]);
        assert_eq!(x(0.0, 0.0), (-1.0, 1.0));
        assert_eq!(x(200.0, 100.0), (1.0, -1.0));
        let z = normalized_view_matrix(200.0, 100.0, 2.0);
        assert_eq!(z[0][0], 2.0 * m[0][0]);
    }

    #[test]
    fn every_strip_type_has_its_images_and_a_pass() {
        for t in STRIP_TYPES {
            let im = strip_images(t);
            assert!(im[0].is_some() && im[1].is_some(), "{t}");
        }
        assert_eq!(strip_images(1), [None; 3]);
    }
}
