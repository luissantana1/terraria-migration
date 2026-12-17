//! `Main.DrawInvasionProgress` (Main.cs 48800-48985), the first half of the layer "Vanilla: Invasion Progress Bars"
//! (`DrawInterface_15_InvasionProgressBars` calls it, then `BigBossProgressBar.Draw` when `HealthBarDrawSettings != 0`: that half
//! is `big_progress_bar.rs`, 8g10, and the caller composes the two). Plan 70, `## 8i follow-up status`.
//!
//! Caller inputs: [`InvasionInput`] (the five invasion values the snapshot lacks, see the status proposal, the setting
//! `invasionProgressMode`, `gamePaused`, the screen), [`InvasionStrings`] (the localized texts by their vanilla keys), the texture
//! sizes and the `MouseText` measure (closures). Client-kept state: [`InvasionBarState`] (`invasionProgressDisplayLeft`,
//! `invasionProgressAlpha`: statics `DrawInvasionProgress` itself updates). Out events: none.

use crate::draw::color_mul;
use crate::in_game_popups::centered_rect;
use crate::layer_draws::{LayerDraw, FX_NONE};

/// `Main.invasionProgressDisplayLeft` and `Main.invasionProgressAlpha`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InvasionBarState {
    pub display_left: i32,
    pub alpha: f32,
}

/// The values `DrawInvasionProgress` reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InvasionInput {
    /// `Main.invasionProgress` (-1: no invasion reported), `invasionProgressMax`, `invasionProgressIcon`, `invasionProgressWave`.
    pub progress: i32,
    pub progress_max: i32,
    pub icon: i32,
    pub wave: i32,
    /// `Main.invasionProgressMode` (the setting: 0 never, 1 on report, 2 also when near the invasion).
    pub mode: i32,
    /// `Main.invasionProgressNearInvasion`.
    pub near_invasion: bool,
    /// `Main.gamePaused`.
    pub game_paused: bool,
    pub screen_width: i32,
    pub screen_height: i32,
}

/// Localized texts by vanilla key. `Lang.inter[83..88]` are `inter83` to `inter88`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvasionStrings {
    pub inter83: String,
    pub inter84: String,
    pub inter85: String,
    pub inter86: String,
    pub inter87: String,
    pub inter88: String,
    /// `DungeonDefenders2.InvasionProgressTitle`.
    pub dd2_title: String,
    /// `Game.WaveMessage` (`{0}` wave, `{1}` progress), `Game.InvasionPoints` (`{0}`), `Game.WaveCleared` (`{0}`).
    pub wave_message: String,
    pub invasion_points: String,
    pub wave_cleared: String,
}

fn fmt(t: &str, args: &[&str]) -> String {
    let mut s = t.to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}

fn clamp01(v: f32) -> f32 {
    // `MathHelper.Clamp`: a NaN passes through.
    let v = if v > 1.0 { 1.0 } else { v };
    if v < 0.0 { 0.0 } else { v }
}

/// The texture and the panel colour of an icon (`Main.cs` 48838-48880), and its title.
fn icon_data(icon: i32, s: &InvasionStrings) -> (&'static str, String, [u8; 4]) {
    match icon {
        1 => ("Images/Extra_8", s.inter83.clone(), color_mul([64, 109, 164, 255], 0.5)),
        2 => ("Images/Extra_12", s.inter84.clone(), color_mul([112, 86, 114, 255], 0.5)),
        3 => ("Images/Extra_79", s.dd2_title.clone(), color_mul([88, 0, 160, 255], 0.5)),
        7 => ("Images/Extra_10", s.inter85.clone(), color_mul([165, 160, 155, 255], 0.5)),
        6 => ("Images/Extra_11", s.inter86.clone(), color_mul([148, 122, 72, 255], 0.5)),
        5 => ("Images/Extra_7", s.inter87.clone(), color_mul([173, 135, 140, 255], 0.5)),
        4 => ("Images/Extra_9", s.inter88.clone(), color_mul([94, 72, 131, 255], 0.5)),
        _ => ("Images/Extra_9", String::new(), [255, 255, 255, 255]),
    }
}

const WHITE: [u8; 4] = [255, 255, 255, 255];

/// `DrawInvasionProgress`. Updates the state as vanilla does, returns the draw records. `tex_size` is a texture's size by asset
/// path (`Extra_n`, `ColorBar`); `measure` is `FontAssets.MouseText.MeasureString`.
pub fn invasion_progress(
    st: &mut InvasionBarState,
    i: &InvasionInput,
    strings: &InvasionStrings,
    tex_size: &dyn Fn(&str) -> [u32; 2],
    measure: &dyn Fn(&str) -> [f32; 2],
) -> Vec<LayerDraw> {
    let mut out = Vec::new();
    if i.progress == -1 {
        return out;
    }
    if i.mode == 2 && i.near_invasion && st.display_left < 160 {
        st.display_left = 160;
    }
    if !i.game_paused && st.display_left > 0 {
        st.display_left -= 1;
    }
    if st.display_left > 0 {
        st.alpha += 0.05;
    } else {
        st.alpha -= 0.05;
    }
    if i.mode == 0 {
        st.display_left = 0;
        st.alpha = 0.0;
    }
    if st.alpha < 0.0 {
        st.alpha = 0.0;
    }
    if st.alpha > 1.0 {
        st.alpha = 1.0;
    }
    if st.alpha <= 0.0 {
        return out;
    }
    let alpha = st.alpha;
    let num = 0.5 + alpha * 0.5;
    let (icon_tex, text, c) = icon_data(i.icon, strings);
    let (sw, sh) = (i.screen_width, i.screen_height);
    let panel = color_mul([63, 65, 151, 255], 0.785);
    let bar = "Images/ColorBar";
    let bar_size = tex_size(bar);
    let bar_origin = [(bar_size[0] / 2) as f32, 0.0];
    let white_a = color_mul(WHITE, alpha);
    let px = |pos: [f32; 2], color: [u8; 4], origin: [f32; 2], scale: [f32; 2]| LayerDraw::Sprite {
        tex: "Images/MagicPixel".to_string(),
        src: Some([0, 0, 1, 1]),
        pos,
        color,
        rotation: 0.0,
        origin,
        scale,
        effects: FX_NONE,
    };
    let progress_pct = |p: i32, m: i32| format!("{}%", (p as f32 * 100.0 / m as f32) as i32);
    let rect_for = |num: f32| {
        let w = (200.0 * num) as i32;
        let h = (45.0 * num) as i32;
        let v = [(sw - 120) as f32, (sh - 40) as f32];
        (v, [v[0] as i32 - w / 2, v[1] as i32 - h / 2, w, h])
    };
    if i.wave > 0 {
        let (vector, rect) = rect_for(num);
        out.push(LayerDraw::InvBg { rect, color: panel });
        let arg1 = if i.progress_max != 0 { progress_pct(i.progress, i.progress_max) } else { fmt(&strings.invasion_points, &[&i.progress.to_string()]) };
        let text2 = fmt(&strings.wave_message, &[&i.wave.to_string(), &arg1]);
        let mut num4 = clamp01(i.progress as f32 / i.progress_max as f32);
        if i.progress_max == 0 {
            num4 = 1.0;
        }
        let num5 = 169.0 * num;
        let num6 = 8.0 * num;
        let mut v2 = [vector[0] + 1.0, vector[1] + num6];
        out.push(LayerDraw::BorderString { text: text2, pos: v2, color: white_a, scale: num, anchor: [0.5, 1.0] });
        out.push(LayerDraw::Sprite { tex: bar.to_string(), src: None, pos: vector, color: white_a, rotation: 0.0, origin: bar_origin, scale: [num, num], effects: FX_NONE });
        v2[0] += (num4 - 0.5) * num5;
        out.push(px(v2, color_mul([255, 241, 51, 255], alpha), [1.0, 0.5], [num5 * num4, num6]));
        out.push(px(v2, color_mul([255, 165, 0, 127], alpha), [1.0, 0.5], [2.0, num6]));
        out.push(px(v2, color_mul([0, 0, 0, 255], alpha), [0.0, 0.5], [num5 * (1.0 - num4), num6]));
    } else {
        let (vector, rect) = rect_for(num);
        out.push(LayerDraw::InvBg { rect, color: panel });
        let t = if i.progress_max != 0 { progress_pct(i.progress, i.progress_max) } else { i.progress.to_string() };
        let text3 = fmt(&strings.wave_cleared, &[&t]);
        if i.progress_max != 0 {
            out.push(LayerDraw::Sprite { tex: bar.to_string(), src: None, pos: vector, color: white_a, rotation: 0.0, origin: bar_origin, scale: [num, num], effects: FX_NONE });
            let num9 = clamp01(i.progress as f32 / i.progress_max as f32);
            let m = measure(&text3);
            let mut num10 = num;
            if m[1] > 22.0 {
                num10 *= 22.0 / m[1];
            }
            let num11 = 169.0 * num;
            let num12 = 8.0 * num;
            let mut v5 = [vector[0] + 1.0, vector[1] + num12];
            out.push(LayerDraw::BorderString { text: text3, pos: [v5[0], v5[1] - 4.0], color: white_a, scale: num10, anchor: [0.5, 1.0] });
            v5[0] += (num9 - 0.5) * num11;
            out.push(px(v5, color_mul([255, 241, 51, 255], alpha), [1.0, 0.5], [num11 * num9, num12]));
            out.push(px(v5, color_mul([255, 165, 0, 127], alpha), [1.0, 0.5], [2.0, num12]));
            out.push(px(v5, color_mul([0, 0, 0, 255], alpha), [0.0, 0.5], [num11 * (1.0 - num9), num12]));
        }
    }
    let m = measure(&text);
    let isz = tex_size(icon_tex);
    let mut num13 = 120.0f32;
    if m[0] > 200.0 {
        num13 += m[0] - 200.0;
    }
    let size = [(m[0] + (isz[0] as f32 + 12.0)) * num, (m[1] + 6.0) * num];
    let r = centered_rect([sw as f32 - num13, (sh - 80) as f32], size);
    out.push(LayerDraw::InvBg { rect: [r.x, r.y, r.width, r.height], color: c });
    // `r.Left()` is (X, Y + Height / 2) with integer division; `r.Right()` adds the width.
    let left = [r.x as f32, (r.y + r.height / 2) as f32];
    let right = [(r.x + r.width) as f32, (r.y + r.height / 2) as f32];
    out.push(LayerDraw::Sprite {
        tex: icon_tex.to_string(),
        src: None,
        pos: [left[0] + num * 8.0, left[1]],
        color: white_a,
        rotation: 0.0,
        origin: [0.0, (isz[1] / 2) as f32],
        scale: [num * 0.8, num * 0.8],
        effects: FX_NONE,
    });
    out.push(LayerDraw::BorderString { text, pos: [right[0] + num * -22.0, right[1]], color: white_a, scale: num * 0.9, anchor: [1.0, 0.4] });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(n: &str) -> [u32; 2] {
        if n == "Images/ColorBar" { [200, 20] } else { [30, 30] }
    }
    fn meas(t: &str) -> [f32; 2] {
        [t.chars().count() as f32 * 8.0, 20.0]
    }
    fn strings() -> InvasionStrings {
        InvasionStrings {
            inter83: "Frost Moon".into(),
            wave_message: "Wave {0}: {1}".into(),
            invasion_points: "{0} points".into(),
            wave_cleared: "Wave cleared! {0}".into(),
            ..Default::default()
        }
    }
    fn inp() -> InvasionInput {
        InvasionInput { progress: 50, progress_max: 100, icon: 1, wave: 3, mode: 1, near_invasion: false, game_paused: false, screen_width: 1920, screen_height: 1080 }
    }

    #[test]
    fn no_report_draws_nothing_and_keeps_the_state() {
        let mut st = InvasionBarState { display_left: 5, alpha: 0.5 };
        let i = InvasionInput { progress: -1, ..inp() };
        assert!(invasion_progress(&mut st, &i, &strings(), &sizes, &meas).is_empty());
        assert_eq!(st, InvasionBarState { display_left: 5, alpha: 0.5 });
    }

    #[test]
    fn state_steps_alpha_up_while_the_display_counts_down() {
        let mut st = InvasionBarState { display_left: 160, alpha: 0.0 };
        let d = invasion_progress(&mut st, &inp(), &strings(), &sizes, &meas);
        assert_eq!(st.display_left, 159);
        assert_eq!(st.alpha, 0.05);
        assert!(!d.is_empty());
    }

    #[test]
    fn mode_zero_zeroes_the_state_and_draws_nothing() {
        let mut st = InvasionBarState { display_left: 100, alpha: 1.0 };
        assert!(invasion_progress(&mut st, &InvasionInput { mode: 0, ..inp() }, &strings(), &sizes, &meas).is_empty());
        assert_eq!(st, InvasionBarState::default());
    }

    #[test]
    fn near_invasion_in_mode_two_refills_the_display_timer() {
        let mut st = InvasionBarState { display_left: 3, alpha: 0.5 };
        invasion_progress(&mut st, &InvasionInput { mode: 2, near_invasion: true, ..inp() }, &strings(), &sizes, &meas);
        assert_eq!(st.display_left, 159);
    }

    #[test]
    fn a_wave_bar_draws_panel_text_bar_three_pixels_panel_icon_title() {
        let mut st = InvasionBarState { display_left: 160, alpha: 1.0 };
        let d = invasion_progress(&mut st, &inp(), &strings(), &sizes, &meas);
        // InvBg, text, bar, three fill rects, InvBg, icon, title.
        assert_eq!(d.len(), 9);
        assert!(matches!(d[0], LayerDraw::InvBg { rect, .. } if rect == [1800 - 100, 1040 - 22, 200, 45]));
        assert!(matches!(&d[1], LayerDraw::BorderString { text, .. } if text == "Wave 3: 50%"));
        // The fill is half of 169.
        if let LayerDraw::Sprite { scale, .. } = &d[3] {
            assert_eq!(scale[0], 169.0 * 0.5);
        } else {
            panic!()
        }
        assert!(matches!(&d[8], LayerDraw::BorderString { text, .. } if text == "Frost Moon"));
    }

    #[test]
    fn a_wave_with_no_max_shows_points_and_a_full_bar() {
        let mut st = InvasionBarState { display_left: 160, alpha: 1.0 };
        let d = invasion_progress(&mut st, &InvasionInput { progress_max: 0, progress: 7, ..inp() }, &strings(), &sizes, &meas);
        assert!(matches!(&d[1], LayerDraw::BorderString { text, .. } if text == "Wave 3: 7 points"));
        if let LayerDraw::Sprite { scale, .. } = &d[5] {
            assert_eq!(scale[0], 0.0, "a full bar leaves no black part");
        } else {
            panic!()
        }
    }

    #[test]
    fn the_cleared_message_without_max_draws_no_bar() {
        let mut st = InvasionBarState { display_left: 160, alpha: 1.0 };
        let d = invasion_progress(&mut st, &InvasionInput { wave: 0, progress_max: 0, ..inp() }, &strings(), &sizes, &meas);
        // InvBg, then the icon panel, icon and title.
        assert_eq!(d.len(), 4);
    }

    #[test]
    fn the_cleared_message_with_max_draws_text_and_three_rects() {
        let mut st = InvasionBarState { display_left: 160, alpha: 1.0 };
        let d = invasion_progress(&mut st, &InvasionInput { wave: 0, ..inp() }, &strings(), &sizes, &meas);
        assert_eq!(d.len(), 9);
        assert!(matches!(&d[2], LayerDraw::BorderString { text, pos, .. } if text == "Wave cleared! 50%" && pos[1] == 1040.0 + 8.0 - 4.0));
    }

    #[test]
    fn an_unknown_icon_uses_extra_9_with_a_white_panel_and_no_title() {
        let (t, title, c) = icon_data(0, &strings());
        assert_eq!((t, title.as_str(), c), ("Images/Extra_9", "", [255, 255, 255, 255]));
    }
}
