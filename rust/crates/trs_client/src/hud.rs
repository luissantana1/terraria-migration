//! Plan 72, 10a.5 (part 2): the HUD layers the client draws, starting with layer 25 (Resource Bars: the classic set, the breath
//! bubbles and the buff row). The inputs come from [`crate::hud_inputs`] (the snapshot and the frame's values); the text comes
//! from `trs_lang` (the labels of the bars, [`HudLabels`]); the client-kept values are [`HudState`] (`Main.buffAlpha`, the cursor
//! pulse, the button edges), which the user approved as UI-only client values (decision 22 of plan 70).

use trs_lang::manager::LanguageManager;
use trs_render::ui::{UiBatch, UiError};
use trs_ui::cursor::CursorColor;
use trs_ui::draw::Assets;
use trs_ui::inworld::{bars_layer_runs, BarLabels, ResourceSet};
use trs_ui::resource_bars_layer::resource_bars_layer;
use trs_ui::textdraw::TextFonts;

use terraria_rs::sim::snapshot::Snapshot;

use crate::hud_inputs::{bar_player, bars_ui, buff_flags, local_player, HudScreen};

/// `Main.mouseColor` at start-up (Main.cs 68135). The other value it takes, `selColor` (Main.cs 51439), is set only by a colour
/// picker; the client does not have one yet, so the default stands.
pub const DEFAULT_MOUSE_COLOR: [u8; 4] = [255, 50, 95, 255];

/// The bars' strings from `trs_lang` (`LegacyInterface.0` "Life:", `LegacyInterface.2` "Mana", and the short units of
/// `Lang.LocalizedDuration`: `Misc.ShortDays`, `ShortHours`, `ShortMinutes`, `ShortSeconds`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudLabels {
    pub life: String,
    pub mana: String,
    pub days: String,
    pub hours: String,
    pub minutes: String,
    pub seconds: String,
}

/// The keys of [`HudLabels`], in field order.
pub const LABEL_KEYS: [&str; 6] = ["LegacyInterface.0", "LegacyInterface.2", "Misc.ShortDays", "Misc.ShortHours", "Misc.ShortMinutes", "Misc.ShortSeconds"];

impl HudLabels {
    /// Reads the six strings from the English tables. A missing key is an error (vanilla has every one of them).
    pub fn from_manager(m: &LanguageManager) -> Result<Self, String> {
        let get = |k: &str| m.get_text_value(k).map_err(|e| format!("{k}: {e:?}"));
        Ok(HudLabels {
            life: get(LABEL_KEYS[0])?,
            mana: get(LABEL_KEYS[1])?,
            days: get(LABEL_KEYS[2])?,
            hours: get(LABEL_KEYS[3])?,
            minutes: get(LABEL_KEYS[4])?,
            seconds: get(LABEL_KEYS[5])?,
        })
    }

    pub fn bar_labels(&self) -> BarLabels<'_> {
        BarLabels { life: &self.life, mana: &self.mana, days: &self.days, hours: &self.hours, minutes: &self.minutes, seconds: &self.seconds }
    }
}

/// The client-kept values of the HUD layers. `buff_alpha` is `Main.buffAlpha` (zero until the first draw), `cursor` is the cursor
/// pulse (`Main.CursorColor`, one step per sim tick). `prev_left`/`prev_right` give the release edges.
pub struct HudState {
    pub buff_alpha: [f32; 44],
    pub cursor: CursorColor,
    last_tick: Option<u64>,
    prev_left: bool,
    prev_right: bool,
    /// The bars' draws that ran (for the exit line).
    pub bars_drawn: u64,
}

impl Default for HudState {
    fn default() -> Self {
        Self::new()
    }
}

impl HudState {
    pub fn new() -> Self {
        HudState { buff_alpha: [0.0; 44], cursor: CursorColor::default(), last_tick: None, prev_left: false, prev_right: false, bars_drawn: 0 }
    }

    /// One frame's tick: the cursor pulse steps once per new sim tick when linked (`sim_tick` is the latest tick), and once per
    /// frame when there is no link (`None`).
    pub fn tick(&mut self, sim_tick: Option<u64>) {
        let step = match sim_tick {
            Some(t) => {
                let new = self.last_tick != Some(t);
                self.last_tick = Some(t);
                new
            }
            None => true,
        };
        if step {
            self.cursor.update(DEFAULT_MOUSE_COLOR);
        }
    }

    /// The buttons of this frame, with the release edges (`mouseLeftRelease` and `mouseRightRelease`): (left, right, left release,
    /// right release). Keeps the previous state for the next frame.
    pub fn buttons(&mut self, left: bool, right: bool) -> (bool, bool, bool, bool) {
        let out = (left, right, self.prev_left && !left, self.prev_right && !right);
        self.prev_left = left;
        self.prev_right = right;
        out
    }
}

/// Layer 25 "Resource Bars" (`DrawInterface_25_ResourceBars`): the local player's bars, the breath and the buffs. Returns whether
/// the layer drew (false when there is no snapshot or no local player, or the player is spectating). The set is the classic one,
/// the default until the settings (10a.12) pick another.
pub fn draw_resource_bars(
    state: &mut HudState,
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    labels: &BarLabels,
    snap: &Snapshot,
    screen: &HudScreen,
) -> Result<bool, UiError> {
    let Some((p, row)) = local_player(&snap.players, &snap.entities) else { return Ok(false) };
    if !bars_layer_runs(p.spectating) {
        return Ok(false);
    }
    let bp = bar_player(&p, &row);
    let flags = |t: i32| buff_flags(t);
    let ui = bars_ui(screen, &snap.world, &flags);
    // The buff text handlers (`BuffTextHandlers`) read owned projectile counts the snapshot does not carry (plan 70, 8c2a part 2):
    // no handler text yet.
    let no_handler = |_: i32| None;
    resource_bars_layer(batch, assets, fonts, ResourceSet::Classic, &bp, &ui, labels, &mut state.buff_alpha, &no_handler)?;
    state.bars_drawn += 1;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud_inputs::NO_TIME_DISPLAY;

    #[test]
    fn label_keys_are_the_legacy_and_misc_names() {
        assert_eq!(LABEL_KEYS[0], "LegacyInterface.0");
        assert_eq!(LABEL_KEYS[1], "LegacyInterface.2");
        assert!(LABEL_KEYS[2..].iter().all(|k| k.starts_with("Misc.Short")));
    }

    #[test]
    fn the_cursor_pulse_steps_once_per_new_tick() {
        let mut s = HudState::new();
        s.tick(Some(5));
        let a = s.cursor.alpha;
        s.tick(Some(5));
        assert_eq!(s.cursor.alpha, a, "the same tick does not step");
        s.tick(Some(6));
        assert_ne!(s.cursor.alpha, a, "a new tick steps");
        let mut u = HudState::new();
        u.tick(None);
        u.tick(None);
        assert!(u.cursor.alpha > 0.6, "without a link each frame steps");
    }

    #[test]
    fn release_edges_follow_the_buttons() {
        let mut s = HudState::new();
        assert_eq!(s.buttons(true, false), (true, false, false, false));
        assert_eq!(s.buttons(false, false), (false, false, true, false), "left released this frame");
        assert_eq!(s.buttons(false, true), (false, true, false, false), "right pressed this frame");
        assert_eq!(s.buttons(false, false), (false, false, false, true), "right released this frame");
        assert_eq!(s.buttons(false, false), (false, false, false, false));
    }

    #[test]
    fn the_no_time_table_is_sorted_and_unique() {
        assert!(NO_TIME_DISPLAY.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(NO_TIME_DISPLAY.len(), 124);
    }
}
