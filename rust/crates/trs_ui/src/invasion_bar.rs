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

/// `NPC.MoonEventRequiredPointsPerWaveLookup` (NPC.cs 6635-6640).
pub const MOON_EVENT_REQUIRED_POINTS: [i32; 21] = [0, 25, 40, 50, 80, 100, 160, 180, 200, 250, 300, 375, 450, 525, 675, 850, 1025, 1325, 1550, 2000, 0];

/// `NPC.GetNPCInvasionGroup` (NPC.cs 79261-79377): 0 none, 1 goblins, 2 frost legion, 3 pirates, 4 martians, -1 frost moon,
/// -2 pumpkin moon, -3 old ones army.
pub fn npc_invasion_group(npc_id: i32) -> i32 {
    match npc_id {
        26 | 27 | 28 | 29 | 111 | 471 | 472 => 1,
        143..=145 => 2,
        212..=216 | 252 | 491 | 492 | 662 => 3,
        381..=383 | 385..=391 | 394 | 395 | 520 => 4,
        338..=352 => -1,
        305..=315 | 325..=327 | 329 | 330 => -2,
        547..=549 | 551..=578 => -3,
        _ => 0,
    }
}

/// The five statics `ReportInvasionProgress` writes plus `invasionProgressNearInvasion`. The start values are vanilla's after a
/// world load or quit: `invasionProgress = -1`, `invasionProgressIcon = 0` (`WorldGen.JustQuit`, Main.cs 11147-11150).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InvasionProgress {
    pub progress: i32,
    pub progress_max: i32,
    pub icon: i32,
    pub wave: i32,
    pub near_invasion: bool,
}

impl Default for InvasionProgress {
    fn default() -> Self {
        InvasionProgress { progress: -1, progress_max: 0, icon: 0, wave: 0, near_invasion: false }
    }
}

impl InvasionProgress {
    /// The `InvasionInput` the draw reads (the rest are the caller's settings).
    pub fn to_input(self, mode: i32, game_paused: bool, screen_width: i32, screen_height: i32) -> InvasionInput {
        InvasionInput { progress: self.progress, progress_max: self.progress_max, icon: self.icon, wave: self.wave, mode, near_invasion: self.near_invasion, game_paused, screen_width, screen_height }
    }
}

/// World counters `CheckInvasionProgressDisplay` reads that the v58 snapshot does NOT carry (`Main.invasionType`,
/// `invasionSize`, `invasionSizeStart`, `NPC.waveNumber`, `NPC.waveKills`). `None` in the input means the caller has no source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InvasionCounters {
    pub invasion_type: i32,
    pub invasion_size: i32,
    pub invasion_size_start: i32,
    pub wave_number: i32,
    pub wave_kills: f32,
}

/// One active NPC row: `type`, `position`, `width`, `height`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeriveNpc {
    pub npc_type: i32,
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
}

/// Gap bits of [`DeriveOut::gaps`]: a decision the function could not take exactly for want of a field.
/// `invasionType` missing: an NPC of group 1 to 4 was seen and the `invasionType == group` test was skipped.
pub const GAP_INVASION_TYPE: u8 = 1;
/// `waveNumber`/`waveKills` (moon waves) or the invasion size counters missing: a report that would be made was skipped.
pub const GAP_COUNTERS: u8 = 2;
/// `DD2Event.Ongoing` with the status (`GetInvasionStatus`: `waveNumber`, `waveKills`, `OngoingDifficulty`, the downed latches) missing.
pub const GAP_DD2_STATUS: u8 = 4;

/// Inputs of [`derive_invasion_progress`] (all from the v58 snapshot or the client, except `counters`).
pub struct DeriveInput<'a> {
    /// `Main.invasionProgressMode` (the setting).
    pub mode: i32,
    /// `Main.screenPosition` and the screen size.
    pub screen_position: [f32; 2],
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.player[myPlayer].position.Y`.
    pub player_position_y: f32,
    /// `WorldSnap::world_surface`, `day_time` and `event_flags`.
    pub world_surface: f64,
    pub day_time: bool,
    pub event_flags: u64,
    /// The active NPC rows in slot order.
    pub npcs: &'a [DeriveNpc],
    /// The statics as they stand (client-kept: `InvasionProgress::default()` at start).
    pub prev: InvasionProgress,
    pub counters: Option<InvasionCounters>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeriveOut {
    pub values: InvasionProgress,
    /// `ReportInvasionProgress` ran: the caller sets `InvasionBarState::display_left = 160` (Main.cs 48797).
    pub reported: bool,
    /// `GAP_*` bits.
    pub gaps: u8,
}

/// `Main.CheckInvasionProgressDisplay` (Main.cs 48690-48752) as a pure function over the previous statics. Only this polled
/// path is ported: the event-driven reports (`NPC.cs` 79224, 79543, 79677, `DD2Event.cs`, `MessageBuffer.cs` 3201, the start of an
/// invasion at Main.cs 65948) are not derivable, see the plan 70 status.
pub fn derive_invasion_progress(i: &DeriveInput) -> DeriveOut {
    let mut out = DeriveOut { values: i.prev, reported: false, gaps: 0 };
    if i.mode != 2 {
        out.values.near_invasion = false;
        return out;
    }
    let snow = i.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_SNOW_MOON != 0;
    let pumpkin = i.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_PUMPKIN_MOON != 0;
    let dd2 = i.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_DD2_ONGOING != 0;
    let above_surface = !((i.player_position_y as f64) > i.world_surface * 16.0);
    let (rx, ry) = (i.screen_position[0] as i32, i.screen_position[1] as i32);
    let (rw, rh) = (i.screen_width, i.screen_height);
    let reach = 5000;
    let mut near = false;
    let mut group = 0;
    for n in i.npcs {
        group = npc_invasion_group(n.npc_type);
        if group == 0 {
            continue;
        }
        let ok = match group {
            -1 => above_surface && !i.day_time && snow,
            -2 => above_surface && !i.day_time && pumpkin,
            -3 => dd2,
            g => match i.counters {
                Some(c) => above_surface && c.invasion_type == g,
                None => {
                    out.gaps |= GAP_INVASION_TYPE;
                    false
                }
            },
        };
        if !ok {
            continue;
        }
        let (vx, vy) = ((n.x + (n.width / 2) as f32) as i32 - reach, (n.y + (n.height / 2) as f32) as i32 - reach);
        let (vw, vh) = (reach * 2, reach * 2);
        // `Rectangle.Intersects`.
        if vx < rx + rw && rx < vx + vw && vy < ry + rh && ry < vy + vh {
            near = true;
            break;
        }
    }
    out.values.near_invasion = near;
    if !near || i.prev.icon != 0 {
        return out;
    }
    let mut report = |p: i32, m: i32, icon: i32, wave: i32| {
        out.values = InvasionProgress { progress: p, progress_max: m, icon, wave, near_invasion: near };
        out.reported = true;
    };
    if snow || pumpkin {
        match i.counters.and_then(|c| MOON_EVENT_REQUIRED_POINTS.get(c.wave_number as usize).map(|m| (c, *m))) {
            Some((c, m)) => report(c.wave_kills as i32, m, if snow { 1 } else { 2 }, c.wave_number),
            None => out.gaps |= GAP_COUNTERS,
        }
        return out;
    }
    if dd2 {
        out.gaps |= GAP_DD2_STATUS;
        return out;
    }
    match i.counters {
        Some(c) => {
            let max = if c.invasion_type != 0 && c.invasion_size_start != 0 { c.invasion_size_start } else { 1 };
            report(c.invasion_size_start - c.invasion_size, max, if group < 0 { -group } else { group + 3 }, 0);
        }
        None => out.gaps |= GAP_COUNTERS,
    }
    out
}

impl DeriveOut {
    /// The side effect of `ReportInvasionProgress` on the draw's state.
    pub fn apply_report(&self, st: &mut InvasionBarState) {
        if self.reported {
            st.display_left = 160;
        }
    }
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

    // `derive_invasion_progress` fixtures (Main.cs 48690-48752).
    use terraria_rs::sim::snapshot::{SNAP_EVENT_DD2_ONGOING, SNAP_EVENT_PUMPKIN_MOON, SNAP_EVENT_SNOW_MOON};

    fn npc(t: i32) -> DeriveNpc {
        DeriveNpc { npc_type: t, x: 1000.0, y: 1000.0, width: 20, height: 40 }
    }
    fn counters(ty: i32) -> InvasionCounters {
        InvasionCounters { invasion_type: ty, invasion_size: 30, invasion_size_start: 100, wave_number: 3, wave_kills: 12.7 }
    }
    fn dinp<'a>(npcs: &'a [DeriveNpc], flags: u64, c: Option<InvasionCounters>) -> DeriveInput<'a> {
        DeriveInput {
            mode: 2, screen_position: [500.0, 500.0], screen_width: 1920, screen_height: 1080, player_position_y: 1000.0,
            world_surface: 300.0, day_time: false, event_flags: flags, npcs, prev: InvasionProgress::default(), counters: c,
        }
    }

    #[test]
    fn groups_follow_the_c_switch() {
        for (t, g) in [(26, 1), (472, 1), (143, 2), (212, 3), (662, 3), (381, 4), (520, 4), (338, -1), (352, -1), (305, -2), (330, -2), (547, -3), (578, -3), (384, 0), (550, 0), (1, 0)] {
            assert_eq!(npc_invasion_group(t), g, "type {t}");
        }
    }

    #[test]
    fn goblins_pirates_frost_legion_martians_report_size_icon_group_plus_3() {
        for (ty, t, icon) in [(1, 26, 4), (2, 143, 5), (3, 212, 6), (4, 381, 7)] {
            let n = [npc(t)];
            let o = derive_invasion_progress(&dinp(&n, 0, Some(counters(ty))));
            assert_eq!(o.values, InvasionProgress { progress: 70, progress_max: 100, icon, wave: 0, near_invasion: true }, "type {ty}");
            assert!(o.reported);
            assert_eq!(o.gaps, 0);
        }
    }

    #[test]
    fn an_npc_of_another_invasion_or_underground_player_is_not_near() {
        let n = [npc(26)];
        let o = derive_invasion_progress(&dinp(&n, 0, Some(counters(2))));
        assert!(!o.values.near_invasion && !o.reported);
        let mut i = dinp(&n, 0, Some(counters(1)));
        i.player_position_y = 300.0 * 16.0 + 1.0;
        assert!(!derive_invasion_progress(&i).values.near_invasion);
    }

    #[test]
    fn invasion_size_start_zero_gives_max_one() {
        let n = [npc(26)];
        let c = InvasionCounters { invasion_size_start: 0, invasion_size: 0, ..counters(1) };
        let o = derive_invasion_progress(&dinp(&n, 0, Some(c)));
        assert_eq!((o.values.progress, o.values.progress_max), (0, 1));
    }

    #[test]
    fn frost_and_pumpkin_moon_use_the_wave_table() {
        let n = [npc(338)];
        let o = derive_invasion_progress(&dinp(&n, SNAP_EVENT_SNOW_MOON, Some(counters(0))));
        assert_eq!(o.values, InvasionProgress { progress: 12, progress_max: 50, icon: 1, wave: 3, near_invasion: true });
        let n = [npc(305)];
        let c = InvasionCounters { wave_number: 5, ..counters(0) };
        let o = derive_invasion_progress(&dinp(&n, SNAP_EVENT_PUMPKIN_MOON, Some(c)));
        assert_eq!(o.values, InvasionProgress { progress: 12, progress_max: 100, icon: 2, wave: 5, near_invasion: true });
        // Daytime: the moon NPC does not count.
        let mut i = dinp(&n, SNAP_EVENT_PUMPKIN_MOON, Some(c));
        i.day_time = true;
        assert!(!derive_invasion_progress(&i).values.near_invasion);
    }

    #[test]
    fn old_ones_army_is_near_but_its_values_are_a_gap() {
        let n = [npc(548)];
        let o = derive_invasion_progress(&dinp(&n, SNAP_EVENT_DD2_ONGOING, None));
        assert!(o.values.near_invasion && !o.reported);
        assert_eq!(o.values.icon, 0);
        assert_eq!(o.gaps, GAP_DD2_STATUS);
    }

    #[test]
    fn eclipse_and_blood_moon_npcs_have_no_group() {
        // Mothron 477, a zombie 3, Eyezor 162: group 0 (the bar is not used by those events).
        let n = [npc(477), npc(3), npc(162)];
        let o = derive_invasion_progress(&dinp(&n, 0b110, Some(counters(1))));
        assert!(!o.values.near_invasion && !o.reported && o.gaps == 0);
    }

    #[test]
    fn a_prior_report_is_kept_and_other_modes_clear_near() {
        let n = [npc(26)];
        let mut i = dinp(&n, 0, Some(counters(1)));
        i.prev = InvasionProgress { progress: 5, progress_max: 9, icon: 4, wave: 0, near_invasion: false };
        let o = derive_invasion_progress(&i);
        assert_eq!((o.values.progress, o.values.icon, o.values.near_invasion, o.reported), (5, 4, true, false));
        i.mode = 1;
        i.prev.near_invasion = true;
        assert!(!derive_invasion_progress(&i).values.near_invasion);
    }

    #[test]
    fn off_screen_beyond_5000_is_not_near_and_missing_counters_flag_gaps() {
        let far = [DeriveNpc { x: 20000.0, ..npc(26) }];
        assert!(!derive_invasion_progress(&dinp(&far, 0, Some(counters(1)))).values.near_invasion);
        let n = [npc(26)];
        let o = derive_invasion_progress(&dinp(&n, 0, None));
        assert!(!o.values.near_invasion);
        assert_eq!(o.gaps, GAP_INVASION_TYPE);
    }

    #[test]
    fn a_report_refills_the_display_timer() {
        let n = [npc(26)];
        let o = derive_invasion_progress(&dinp(&n, 0, Some(counters(1))));
        let mut st = InvasionBarState::default();
        o.apply_report(&mut st);
        assert_eq!(st.display_left, 160);
    }
}
