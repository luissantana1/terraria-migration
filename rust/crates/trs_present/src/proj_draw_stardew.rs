//! Plan 69, L4 (projectile 995): `_stardewAnimation.Draw(spriteBatch, (int)proj.ai[0], proj.Center - screenPosition)` (Main.cs
//! 28693-28697), the Stardew Valley animation (`GameContent/Animations/StardewValleyAnimation.cs`, `Segments.cs`, `Actions.cs`).
//!
//! Only the parts of the animation that 995's two segments use are ported; the animation has no state of its own (its draw is a
//! function of `ai[0]` and the anchor), so the port keeps none and needs no client clock:
//! * segment 1: `Extra_247` (the whole texture), `OutCircleScale` to 0 at once, to 1 over 60 frames from 0, then to 0 over 60
//!   frames from 360 (the times after the segment's start at 128); drawn with the `StardewValleyFade` misc pass (the `MaskedFade`
//!   pass of `DyeInitializer.cs` 437, mask `Extra_248`, `uShaderSpecificData` = (1/8, frame/8, pan x, pan y) with the frame
//!   `(t / 4) % 8`, the pan x -0.4 + 0.55 over 240 frames from 128, the pan y 0);
//! * segment 2: `Extra_249` (eight frames, one every 4 frames, looping), the same scale actions; drawn plain.
//!
//! Both segments run from 128 to 548 (their dedicated time is 420 frames); outside that window they draw nothing. The generic
//! sprite of the projectile is drawn after them (vanilla clears `flag4` but does not return, Main.cs 28695 and 28701).
//!
//! The segment 1 quad is returned as a [`Sprite`] whose `shader` is the misc pass `MaskedFade` and whose `params[0..4]` are the
//! pass's `uShaderSpecificData`: the client draws it as a misc quad (`trs_client::projectiles`), in order with the sprites.

use trs_render::{ShaderId, Sprite};

use crate::misc_draw::misc_pass_index;
use crate::npc_draw::Rgba;
use crate::proj_draw::{ProjDraw, ProjEnv};
use crate::proj_draw_cases_a::{center, frame, put, rf, sheet};

/// The first frame of the animation's segments (`_targetTime`, Main.cs 28693's animation).
pub const START: i32 = 128;
/// The last frame drawn: `START` plus the dedicated time of 420 frames (`!(t > 548)`).
pub const END: i32 = 548;
const WHITE: Rgba = [255, 255, 255, 255];
const NONE: (bool, bool) = (false, false);
/// The misc pass of the first segment (`StardewValleyFade`, the `MaskedFade` pass).
pub const MASK_PASS: &str = "MaskedFade";
/// The mask image of the first segment (`DyeInitializer.cs` 438: `UseImage1("Images/Extra_" + 248)`).
pub const MASK_IMAGE: u16 = 248;

/// `Utils.GetLerpValue(0, to, x, clamped: true)`.
fn lerp_clamped(to: f32, x: f32) -> f32 {
    if x < 0.0 {
        0.0
    } else if x > to {
        1.0
    } else {
        x / to
    }
}

/// `Actions.Sprites.OutCircleScale.GetProgress` with the action's duration (the quarter circle).
fn out_circle_progress(duration: i32, x: f32) -> f32 {
    let mut l = lerp_clamped(duration as f32, x);
    l -= 1.0;
    ((1.0f32 - l * l) as f64).sqrt() as f32
}

/// `OutCircleScale.ApplyTo` on one component: `delay` and `duration` are the action's, `local` the time since the segment's start.
/// A duration of 0 sets the target at once; otherwise the scale moves towards the target (`Vector2.Lerp`).
fn out_circle(scale: f32, target: f32, duration: i32, delay: f32, local: f32) -> f32 {
    if local < delay {
        return scale;
    }
    if duration == 0 {
        return target;
    }
    let mut num = local - delay;
    if num > duration as f32 {
        num = duration as f32;
    }
    let progress = out_circle_progress(duration, num);
    scale + (target - scale) * progress
}

/// The scale of both segments (their actions are the same: zero at once, one over 60 frames, zero over 60 frames from 360).
/// `local` is the time since the segment's start (`t - 128`).
pub fn scale_at(local: f32) -> f32 {
    let s = out_circle(1.0, 0.0, 0, 0.0, local);
    let s = out_circle(s, 1.0, 60, 0.0, local);
    out_circle(s, 0.0, 60, 360.0, local)
}

/// `Actions.Sprites.SetFrameSequence` of segment 2: frame `(int)(local % 32) / 4`, the last one at most (eight frames).
pub fn seg2_frame(local: f32) -> i32 {
    let n = ((local % 32.0) as i32) / 4;
    n.min(7)
}

/// `Panning.GetPanAmount`: `StartAmount + clamp((time - Delay) / Duration, 0, 1) * AmountOverTime` (a `MathHelper.Clamp`).
fn pan(time: f32, delay: f32, duration: f32, start: f32, amount: f32) -> f32 {
    let mut n = (time - delay) / duration;
    if n < 0.0 {
        n = 0.0;
    } else if n > 1.0 {
        n = 1.0;
    }
    start + n * amount
}

/// `uShaderSpecificData` of segment 1's `MaskedFadeEffect` at animation time `t`: (x = 1 / frames, y = frame / frames, z = pan
/// x, w = pan y). The frame is `(t / wait) % frames` in integers (wait 4, 8 frames).
pub fn mask_data(t: i32) -> [f32; 4] {
    let frame_index = (t / 4) % 8;
    [
        1f32 / 8f32,
        frame_index as f32 / 8f32,
        pan(t as f32, 128f32, 240f32, -0.4f32, 0.55f32),
        pan(t as f32, 0f32, 0f32, 0f32, 0f32),
    ]
}

/// The projectile's sprites for `ai[0]` = `t` (vanilla's `(int)proj.ai[0]`), in vanilla's order: segment 1 (its misc quad, see the
/// module docs), segment 2, then nothing else: the generic sprite follows in the caller. `Err` while a texture is not loaded.
pub fn draw(p: &ProjDraw, env: &ProjEnv, out: &mut Vec<Sprite>) -> Result<(), ()> {
    let t = p.ai[0] as i32;
    if t < START || t > END {
        return Ok(());
    }
    let local = (t - START) as f32;
    let anchor = [center(p)[0] - p.screen[0], center(p)[1] - p.screen[1]];
    let (tex1, (w1, h1)) = sheet(env, "Images/Extra_247").ok_or(())?;
    let (tex2, size2) = sheet(env, "Images/Extra_249").ok_or(())?;
    let mask_idx = misc_pass_index(MASK_PASS).ok_or(())?;

    // Segment 1: the whole texture, origin at its centre (`val.Frame()` times 0.5), the `MaskedFade` misc quad.
    let s1 = scale_at(local);
    put(out, tex1, rf([0, 0, w1, h1]), anchor, WHITE, 0f32, [w1 as f32 * 0.5, h1 as f32 * 0.5], [s1, s1], NONE);
    let quad = out.last_mut().ok_or(())?;
    quad.shader = ShaderId::misc(mask_idx as u16);
    let d = mask_data(t);
    quad.params = [d[0], d[1], d[2], d[3], 0.0, 0.0, 0.0, 0.0];

    // Segment 2: one frame of the eight (`Frame(1, 8)`), origin at the frame's centre.
    let fr = frame(size2, 1, 8, 0, seg2_frame(local));
    let s2 = scale_at(local);
    let fw = size2.0 as f32;
    let fh = (size2.1 / 8) as f32;
    put(out, tex2, rf(fr), anchor, WHITE, 0f32, [fw * 0.5, fh * 0.5], [s2, s2], NONE);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // The values of the vanilla record (reports/tmp-7c/probe-sweep/proj-record-h15.jsonl, projectile 995, the states s0 (t 128)
    // and sa (t 540)): scale 0 at 128; 0.008928776 at 540; the frame of segment 2 at 540 is row 7 (y 728 of 104).
    #[test]
    fn scale_matches_the_recorded_vanilla_values() {
        assert_eq!(scale_at(0.0), 0.0);
        assert!((scale_at(412.0) - 0.008928776).abs() < 1e-6, "{}", scale_at(412.0));
        assert_eq!(scale_at(60.0), 1.0);
    }

    #[test]
    fn frame_matches_the_recorded_vanilla_row() {
        assert_eq!(seg2_frame(412.0), 7);
        assert_eq!(seg2_frame(0.0), 0);
        assert_eq!(seg2_frame(31.0), 7);
    }

    #[test]
    fn mask_data_matches_the_recorded_pan_at_the_start() {
        // t 128: the pan x starts at -0.4; the pan y is 0 (its duration is 0 and its amount is 0).
        let d = mask_data(128);
        assert!((d[2] + 0.4).abs() < 1e-6, "{}", d[2]);
        assert_eq!(d[3], 0.0);
        assert_eq!(d[0], 0.125);
    }
}
