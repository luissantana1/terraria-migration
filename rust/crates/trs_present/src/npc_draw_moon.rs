//! The Moon Lord (Main.cs 25073-25412, plan 80, V-2): the core with the body and the upper arms (398), the hands (397), the head (396) and the
//! eyes that fly free (400), with the glint and the ray before a shot.

use crate::npc_draw::{clerp, cmul, remap, sprite, star_sparkle, NpcDraw, Rgba};
use crate::npc_draw_echo::Named;
use trs_render::Sprite;

const PI: f32 = std::f32::consts::PI;
const WHITE: Rgba = [255; 4];
const CYAN: Rgba = [0, 255, 255, 255];
const WHITE0: Rgba = [255, 255, 255, 0];
const CYAN0: Rgba = [0, 255, 255, 0];
/// `Images/Black_Tile`: `Utils.DrawLine` draws with it.
pub const BLACK_TILE: &str = "Images/Black_Tile";

/// How long each attack takes (`NPC.MoonLordAttacksArray[i, 1, ..]`: the left hand, the right one, the head).
const ATTACKS: [[i32; 5]; 3] = [[50, 70, 330, 60, 90], [70, 50, 90, 60, 330], [180, 30, 435, 180, 375]];
/// `NPC.MoonLordAttacksArray2[1, ..]`: the free eyes.
const EYE_ATTACKS: [i32; 10] = [53, 90, 53, 135, 53, 200, 53, 375, 53, 135];
/// `GetMoonlordSmolBulletWarningTimes`.
const WARNING: (f32, f32) = (40.0, 10.0);

pub fn covers(t: i32) -> bool {
    matches!(t, 396..=398 | 400)
}

pub fn textures_of(t: i32) -> &'static [&'static str] {
    match t {
        398 => &["Images/Extra_13", "Images/Extra_14", "Images/Extra_16"],
        397 => &["Images/Extra_15", "Images/Extra_17", "Images/Extra_19", "Images/Extra_26", "Images/Extra_98", BLACK_TILE],
        396 => &["Images/Extra_18", "Images/Extra_19", "Images/Extra_25", "Images/Extra_26", "Images/Extra_29", "Images/Extra_98", BLACK_TILE],
        400 => &["Images/Extra_19", "Images/Extra_98", BLACK_TILE],
        _ => &[],
    }
}

/// What the draw reads of the other parts: the middle of the left and the right hand (398), of the core (397).
#[derive(Clone, Copy, Debug, Default)]
pub struct Parts {
    pub hands: [Option<[f32; 2]>; 2],
    pub core: [f32; 2],
    /// `MoonLordScreenShaderData.LatestFilterStrength`.
    pub filter: f32,
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: [f32; 2], k: f32) -> [f32; 2] {
    [a[0] * k, a[1] * k]
}
fn turned(v: [f32; 2], a: f32) -> [f32; 2] {
    let (s, c) = (f64::from(a).sin() as f32, f64::from(a).cos() as f32);
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}
fn angle(v: [f32; 2]) -> f32 {
    f64::from(v[1]).atan2(f64::from(v[0])) as f32
}

/// `Utils.Vector2FromElipse(angle.ToRotationVector2(), sizes)`: where the pupil is.
fn on_ellipse(a: f32, sizes: [f32; 2]) -> [f32; 2] {
    if sizes == [0.0; 2] {
        return [0.0; 2];
    }
    let v = [f64::from(a).cos() as f32, f64::from(a).sin() as f32];
    let len = (sizes[0] * sizes[0] + sizes[1] * sizes[1]).sqrt();
    let one = [1.0 / (sizes[0] / len), 1.0 / (sizes[1] / len)];
    let w = [v[0] * one[0], v[1] * one[1]];
    let l = (w[0] * w[0] + w[1] * w[1]).sqrt();
    [w[0] / l * sizes[0] / 2.0, w[1] / l * sizes[1] / 2.0]
}

/// `Utils.DrawLine(spriteBatch, start, end, colorStart, colorEnd, width)` (Utils.cs 2859): up to five pieces that change colour.
pub fn draw_line(named: Named, screen: [f32; 2], start: [f32; 2], end: [f32; 2], from: Rgba, to: Rgba, width: f32, out: &mut Vec<Sprite>) {
    let Some((tex, (w, h))) = named(BLACK_TILE) else { return };
    let d = sub(end, start);
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    let n = if from == to { 1 } else { 5.min(len as i32) };
    for i in 0..n {
        let at = sub(add(start, mul(d, i as f32 / n as f32)), screen);
        let mut s = sprite(tex, [0.0, 0.0, w as f32, h as f32], at, clerp(from, to, (i as f32 + 0.5) / n as f32), angle(d), [0.0, 8.0], 1.0, false);
        s.dst[2] = w as f32 * (len / n as f32 / 16.0);
        s.dst[3] = h as f32 * (width / 16.0);
        out.push(s);
    }
}

/// Into which attack `time` falls: how far in, and how long that one is.
fn attack(time: f32, all: &[i32]) -> (i32, f32) {
    let (mut before, mut length) = (0, 0f32);
    for a in all {
        length = *a as f32;
        if length + before as f32 > time {
            break;
        }
        before += *a;
    }
    (time as i32 - before, length)
}

struct Eye<'a> {
    named: Named<'a>,
    screen: [f32; 2],
    /// The NPC's middle, and the pupil from there.
    middle: [f32; 2],
    pupil: [f32; 2],
    beside: [f32; 2],
}
impl Eye<'_> {
    #[allow(clippy::too_many_arguments)]
    fn star(&self, white: Rgba, cyan: Rgba, k: f32, fade_in: f32, turn: f32, scale: [f32; 2], fat: [f32; 2], out: &mut Vec<Sprite>) {
        if let Some((sheet, size)) = (self.named)("Images/Extra_98") {
            let at = add(add(sub(self.middle, self.screen), self.pupil), self.beside);
            star_sparkle(sheet, size, 1.0, at, white, cyan, k, [0.0, fade_in, 0.9, 1.0], turn, scale, fat, out);
        }
    }
    /// The glint that closes and the ray that opens in the last ticks before a small shot.
    fn warn(&self, (now, length): (i32, f32), white: Rgba, cyan: Rgba, out: &mut Vec<Sprite>) {
        let turn = now as f32 * (PI * 2.0 / length) * 3.0;
        let (from, to) = (length - WARNING.1 - WARNING.0, length - WARNING.1);
        let (left, k) = (remap(now as f32, from, to, 1.0, 0.0), remap(now as f32, from, to, 0.0, 1.0));
        self.star(white, cyan, k, 0.5, turn * k * k, [10.0 * left * left, 6.0 * left * left], [3.0; 2], out);
        let at = add(self.middle, self.beside);
        draw_line(self.named, self.screen, add(at, self.pupil), add(at, mul(self.pupil, 30.0)), cmul(CYAN, k), [0; 4], 16.0 * left, out);
    }
}

/// `sheet` is the NPC's own; `n.frame` its cell (for 396 `y` is the cell's number).
pub fn moon_draw(n: &NpcDraw, sheet: (trs_render::TextureId, (i32, i32)), parts: &Parts, named: Named, out: &mut Vec<Sprite>) {
    let color = clerp(WHITE, [183, 255, 255, 255], parts.filter);
    let flip = n.sprite_direction == 1;
    let middle = [n.position[0] + n.width as f32 / 2.0, n.position[1] + n.height as f32 / 2.0];
    let at = sub(middle, n.screen);
    let whole = |s: (i32, i32)| [0.0, 0.0, s.0 as f32, s.1 as f32];
    let own = [n.frame[0] as f32, n.frame[1] as f32, n.frame[2] as f32, n.frame[3] as f32];
    let mut put = |name: &str, cells: Option<(i32, i32)>, at: [f32; 2], rot: f32, origin: &dyn Fn(f32, f32) -> [f32; 2], scale: f32, flip: bool| {
        let Some((tex, size)) = named(name) else { return };
        let mut src = whole(size);
        if let Some((k, of)) = cells {
            let h = size.1 / of;
            (src[1], src[3]) = ((h * k) as f32, h as f32);
        }
        out.push(sprite(tex, src, at, color, rot, origin(src[2], src[3]), scale, flip));
    };
    let half: &dyn Fn(f32, f32) -> [f32; 2] = &|w, h| [w / 2.0, h / 2.0];
    let floor = |v: [f32; 2]| v.map(f32::floor);
    let pupil = |sizes: [f32; 2]| on_ellipse(n.local_ai[0], mul(sizes, n.local_ai[1]));
    match n.npc_type {
        398 => {
            for (i, side) in [(0, -1.0f32), (1, 1.0)] {
                let Some(hand) = parts.hands[i] else { continue };
                let shoulder = [middle[0] + 220.0 * side, middle[1] - 60.0];
                let arm = mul(sub(add(hand, [0.0, 76.0]), shoulder), 0.5);
                let bend = f64::from((arm[0] * arm[0] + arm[1] * arm[1]).sqrt() / 340.0).acos() as f32 * -side;
                let origin = |w: f32, _: f32| if i == 0 { [76.0, 66.0] } else { [w - 76.0, 66.0] };
                put("Images/Extra_14", None, sub(shoulder, n.screen), angle(arm) - bend - PI / 2.0, &origin, 1.0, i == 1);
            }
            put("Images/Extra_13", None, at, 0.0, &|w, _| [w, 278.0], 1.0, false);
            put("Images/Extra_13", None, at, 0.0, &|_, _| [0.0, 278.0], 1.0, true);
            put("Images/Extra_16", None, at, 0.0, &|_, _| [112.0, 101.0], 1.0, false);
            out.push(sprite(sheet.0, own, at, color, 0.0, [own[2] / 2.0, own[3] / 2.0], 1.0, false));
        }
        397 => {
            let left = n.ai2 == 0.0;
            let side = if left { -1.0 } else { 1.0 };
            let of = |v: [f32; 2]| move |w: f32, _: f32| if left { v } else { [w - v[0], v[1]] };
            let shoulder = [parts.core[0] + 220.0 * side, parts.core[1] - 60.0];
            let elbow = add(middle, [0.0, 76.0]);
            let arm = mul(sub(shoulder, elbow), 0.5);
            let bend = f64::from((arm[0] * arm[0] + arm[1] * arm[1]).sqrt() / 340.0).acos() as f32 * -side;
            put("Images/Extra_15", None, sub(elbow, n.screen), angle(arm) + bend - PI / 2.0, &of([60.0, 30.0]), 1.0, flip);
            let eye = Eye { named, screen: n.screen, middle, pupil: pupil([30.0, 66.0]), beside: [-side, 3.0] };
            if n.ai0 == -2.0 {
                let w = named("Images/Extra_17").map_or(0.0, |t| t.1 .0 as f32);
                let o = if left { 26.0 } else { w - 26.0 };
                put("Images/Extra_26", Some((n.ai1 as i32 / 8, 4)), at, 0.0, &|_, _| [o - 4.0, 38.0], 1.0, flip);
            } else {
                put("Images/Extra_17", None, at, 0.0, &of([26.0, 42.0]), 1.0, flip);
                put("Images/Extra_19", None, add(add(at, eye.pupil), eye.beside), 0.0, half, 1.0, false);
            }
            let x = if left { 120.0 } else { sheet.1 .0 as f32 - 120.0 };
            out.push(sprite(sheet.0, own, at, color, 0.0, [x, 180.0], 1.0, flip));
            if n.ai0 == 3.0 {
                eye.warn(attack(n.ai1, &ATTACKS[!left as usize]), WHITE, CYAN, out);
            }
        }
        396 => {
            let eye = Eye { named, screen: n.screen, middle, pupil: pupil([27.0, 59.0]), beside: [0.0; 2] };
            if n.ai0 < 0.0 {
                put("Images/Extra_26", Some((n.ai2 as i32 / 8, 4)), at, n.rotation, &|_, _| [23.0, 38.0], 1.0, flip);
            } else {
                put("Images/Extra_18", None, at, n.rotation, &|_, _| [19.0, 34.0], 1.0, flip);
                put("Images/Extra_19", None, add(at, eye.pupil), n.rotation, half, 1.0, false);
            }
            let (w, h) = (sheet.1 .0 / 3, sheet.1 .1 / 3);
            let cell = n.frame[1];
            let src = [(w * (cell / 3)) as f32, (h * (cell % 3)) as f32, w as f32, h as f32];
            put_own(out, sheet.0, src, at, color, n.rotation, flip);
            let mut put = |name: &str, (k, of): (i32, i32), beside: [f32; 2]| {
                let Some((tex, size)) = named(name) else { return };
                let h = size.1 / of;
                let src = [0.0, (h * k) as f32, size.0 as f32, h as f32];
                out.push(sprite(tex, src, floor(add(at, turned(beside, n.rotation))), color, n.rotation, [src[2] / 2.0, src[3] / 2.0], 1.0, flip));
            };
            put("Images/Extra_29", ((n.local_ai[3] / 5.0) as i32, 4), [0.0, 4.0]);
            put("Images/Extra_25", ((n.local_ai[2] / 7.0) as i32, 3), [0.0, 214.0]);
            let now = attack(n.ai1, &ATTACKS[2]);
            if n.ai0 == 3.0 {
                eye.warn(now, WHITE0, CYAN0, out);
            }
            if n.ai0 == 1.0 {
                // Vanilla draws it twice.
                let k = remap(now.0 as f32, 0.0, 180.0, 0.0, 1.0);
                let s = k + 0.1 + 0.05 * f64::from(k * (PI * 2.0) * 18.0).sin() as f32;
                for _ in 0..2 {
                    eye.star(WHITE0, CYAN0, k, 0.3, k * k * (PI * 2.0) * 5.0, [5.0 * s, 3.6 * s], [3.0; 2], out);
                }
            }
        }
        400 => {
            out.push(sprite(sheet.0, own, at, color, n.rotation, [40.0; 2], 1.0, flip));
            let eye = Eye { named, screen: n.screen, middle, pupil: pupil([30.0, 30.0]), beside: [0.0; 2] };
            if let Some((tex, size)) = named("Images/Extra_19") {
                out.push(sprite(tex, whole(size), add(at, eye.pupil), color, n.rotation, [size.0 as f32 / 2.0, size.1 as f32 / 2.0], n.local_ai[2], false));
            }
            let now = attack(n.ai1, &EYE_ATTACKS);
            if n.ai0 == 1.0 {
                eye.warn(now, WHITE0, CYAN0, out);
            }
            if n.ai0 == 4.0 {
                let k = remap(now.0 as f32, 0.0, 180.0, 0.0, 1.0);
                let s = k + 0.1 + 0.05 * f64::from(k * (PI * 2.0) * 18.0).sin() as f32;
                eye.star(WHITE0, CYAN0, k, 0.5, 0.0, [5.0 * 1.25 * s, 3.0 * 1.25 * s], [3.0; 2], out);
                eye.star(WHITE0, CYAN0, k, 0.5, k * k * (PI * 2.0) * 3.0, [5.0 * 0.85 * s; 2], [3.0 * 0.85; 2], out);
            }
        }
        _ => {}
    }
}

fn put_own(out: &mut Vec<Sprite>, tex: trs_render::TextureId, src: [f32; 4], at: [f32; 2], color: Rgba, rot: f32, flip: bool) {
    out.push(sprite(tex, src, at, color, rot, [95.5, 65.0], 2.0, flip));
}

/// `MoonLordScreenShaderData.UpdateMoonLordIndex` and `Apply`: how strongly the Moon Lord colours the world, from the core (its middle, `ai[0]`,
/// `ai[1]`), the free eyes that look (their middle and `ai[1]`), and the middle of the view.
pub fn filter_strength(core: Option<([f32; 2], f32, f32)>, eyes: &[([f32; 2], f32)], centre: [f32; 2]) -> f32 {
    let Some(target) = filter_target(core, eyes) else { return 0.0 };
    let d = sub(target, centre);
    remap((d[0] * d[0] + d[1] * d[1]).sqrt(), 4000.0, 8000.0, 1.0, 0.0)
}

/// The light in the dark: what the filter is centred on.
pub fn filter_target(core: Option<([f32; 2], f32, f32)>, eyes: &[([f32; 2], f32)]) -> Option<[f32; 2]> {
    let (core, ai0, ai1) = core?;
    let lerp = |a: [f32; 2], b: [f32; 2], k: f32| add(a, mul(sub(b, a), k));
    let (mut most, mut at) = (0f32, [0.0; 2]);
    for (eye, time) in eyes {
        let (now, _) = attack(*time, &EYE_ATTACKS);
        let k = remap(now as f32, 0.0, 180.0, 0.0, 1.0) * remap(now as f32, 340.0, 360.0, 1.0, 0.0);
        if k > most {
            (most, at) = (k, *eye);
        }
    }
    let mut target = lerp(core, at, most);
    if ai0 == -2.0 {
        target = lerp(target, core, remap(ai1, 55.0, 60.0, 1.0, 0.0));
    }
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_attack_is_found_by_the_time() {
        assert_eq!(attack(0.0, &ATTACKS[0]), (0, 50.0));
        assert_eq!(attack(50.0, &ATTACKS[0]), (0, 70.0));
        assert_eq!(attack(130.0, &ATTACKS[0]), (10, 330.0));
    }

    #[test]
    fn the_filter_fades_from_4000_to_8000_pixels() {
        assert_eq!(filter_strength(None, &[], [0.0; 2]), 0.0);
        assert_eq!(filter_strength(Some(([6000.0, 0.0], 0.0, 0.0)), &[], [0.0; 2]), 0.5);
        assert_eq!(filter_strength(Some(([100.0, 0.0], 0.0, 0.0)), &[], [0.0; 2]), 1.0);
    }

    /// The body: two upper arms, the spine twice, the chest and the eye in it.
    #[test]
    fn the_core_draws_six_sheets_with_both_hands() {
        let n = NpcDraw {
            dummy: false,
            npc_type: 398, position: [0.0; 2], width: 46, height: 66, scale: 1.0, rotation: 0.0, sprite_direction: 1, gfx_offset_y: 0.0, alpha: 0, color: [0; 4], frame: [0, 0, 46, 66],
            light: [255; 4], shimmer: 0.0, num45: 0.0, num46: 0.0, num47: 0.0, screen: [0.0; 2], ai0: 0.0, ai1: 0.0, ai3: 0.0, visual_time: 0.0, wet: false, ai2: 0.0, local_ai: [0.0; 4],
            velocity: [0.0; 2], global_time: 0.0,
        };
        let t = trs_render::TextureId(3);
        let parts = Parts { hands: [Some([-300.0, 100.0]), Some([300.0, 100.0])], ..Parts::default() };
        let mut out = Vec::new();
        moon_draw(&n, (t, (46, 330)), &parts, &|_| Some((t, (200, 300))), &mut out);
        assert_eq!(out.len(), 6);
        assert!(out.iter().all(|s| s.rot.is_finite()));
    }
}
