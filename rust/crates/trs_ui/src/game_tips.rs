//! The game tips (plan 70, 8g9d): `GameContent/UI/GameTipsProvider.cs` (52: the three tip lists, the roll that never repeats the
//! last tip and skips tips whose conditions fail) and `GameContent/UI/GameTipsDisplay.cs` (196: the tip timing, the slide
//! in and out, and the draw of the tip text at the bottom of the screen).
//!
//! The state is client-kept: [`GameTipsProvider`] (the last tip) and [`GameTipsDisplay`] (the live tips). Neither is in the
//! snapshot, and the simulation never reads them.
//!
//! Caller inputs (none is read from the game):
//! - the tip texts (`Language.FindAll` of the three `LoadingTips_*` prefixes, and `Language.GetText` of a key): [`LocalizedTip`]
//!   lists and a `lookup` closure. The text is the caller's (English only, decision 4 of 2026-12-11).
//! - the roll (`Main.rand.Next(n)`): a `next_below` closure that returns a value in `0..n`. The caller picks the stream.
//! - the gamepad flag (`PlayerInput.UsingGamepad`), the time (`Main.gameTimeCache.TotalGameTime.TotalSeconds`, a double).
//! - the world flags for the text (`Main.vampireSeed`, `WorldGen.getGoodWorldGen`, `WorldGen.drunkWorldGenText`), as a
//!   [`TipWorldMode`]; the drunk text itself is the caller's closure (it draws `Main.rand`).
//! - the screen size, `WorldGen.tenthAnniversaryWorldGen && !Main.zenithWorld` (the hot pink flag).
//! - the wrap (`DynamicSpriteFont.CreateWrappedText`) and the measure (`MeasureString` of `FontAssets.MouseText`): closures.
//!
//! The draw is a list of [`TipDraw`] records (one `DrawColorCodedStringWithShadow` each, in list order); [`draw_tips`] puts
//! them on the batch.

use trs_render::ui::{UiBatch, UiError};

use crate::textdraw::{draw_with_shadow, FontId, TextFonts, TextInput};

/// `GameTip.DURATION`: the life of one tip, in seconds.
pub const DURATION: f32 = 11.5;
/// `GameTip.APPEAR_FROM`: the screen anchor (in screen widths) before the tip slides in.
pub const APPEAR_FROM: f32 = 2.5;
/// `GameTip.APPEAR_TO`: the rest anchor (the centre of the screen is 0.5).
pub const APPEAR_TO: f32 = 0.5;
/// `GameTip.DISAPPEAR_TO`: the anchor the tip slides out to.
pub const DISAPPEAR_TO: f32 = -1.5;
/// The fallback key when the rolled tip has no text (`Language.Exists` is false).
pub const UI_BACK_KEY: &str = "UI.Back";

/// One tip as the caller reads it from the language files: its key, its text (the `Value`), and `ConditionsMet`.
/// `LocalizedText.Empty` is the tip with an empty key and text whose conditions are met.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalizedTip {
    pub key: String,
    pub text: String,
    pub conditions_met: bool,
}

impl LocalizedTip {
    /// `LocalizedText.Empty`: key "", text "", conditions met (so the roll always ends on it when no tip is left).
    pub fn empty() -> Self {
        LocalizedTip { key: String::new(), text: String::new(), conditions_met: true }
    }
}

/// `GameTipsProvider`: the three lists and the last tip (`_lastTip`; `None` is the C# null before the first roll).
#[derive(Clone, Debug, Default)]
pub struct GameTipsProvider {
    pub default: Vec<LocalizedTip>,
    pub gamepad: Vec<LocalizedTip>,
    pub keyboard: Vec<LocalizedTip>,
    pub last_tip: Option<LocalizedTip>,
}

impl GameTipsProvider {
    /// `new GameTipsProvider()`: the lists come from the caller; the last tip starts as null.
    pub fn new(default: Vec<LocalizedTip>, gamepad: Vec<LocalizedTip>, keyboard: Vec<LocalizedTip>) -> Self {
        GameTipsProvider { default, gamepad, keyboard, last_tip: None }
    }

    /// `RollAvailableTip()`. The list is the defaults plus the gamepad or the keyboard list. Each pass removes the last tip
    /// (the first match, by key: the C# `Remove` by reference, and keys are unique across the lists), picks one with
    /// `next_below(count)` (`Main.rand.Next(list.Count)`, called only when the list is not empty), and repeats while the pick's
    /// conditions are not met. An empty list gives [`LocalizedTip::empty`].
    pub fn roll_available_tip(&mut self, using_gamepad: bool, next_below: &mut dyn FnMut(i32) -> i32) -> LocalizedTip {
        let mut list: Vec<LocalizedTip> = self.default.clone();
        list.extend(if using_gamepad { self.gamepad.clone() } else { self.keyboard.clone() });
        loop {
            if let Some(last) = &self.last_tip {
                if let Some(pos) = list.iter().position(|t| t.key == last.key) {
                    list.remove(pos);
                }
            }
            let pick = if list.is_empty() {
                LocalizedTip::empty()
            } else {
                let i = next_below(list.len() as i32);
                list[i as usize].clone()
            };
            self.last_tip = Some(pick.clone());
            if pick.conditions_met {
                return pick;
            }
        }
    }
}

/// `Utils.GetLerpValue(double, double, double, clamped)` (Utils.cs 740-767): the double overload, which every call here uses.
pub fn get_lerp_value_f64(from: f64, to: f64, t: f64, clamped: bool) -> f64 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

/// `MathHelper.SmoothStep(v1, v2, amount)` (FNA: clamp, then the Hermite curve with zero tangents, in double). The same
/// algorithm as `terraria_rs::npc::ai_078::smooth_step`, which is private to that crate, so it is repeated here.
pub fn smooth_step(v1: f32, v2: f32, amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    if amount == 0.0 {
        return v1;
    }
    if amount == 1.0 {
        return v2;
    }
    let (a, b, s) = (v1 as f64, v2 as f64, amount as f64);
    ((2.0 * a - 2.0 * b) * (s * s * s) + (3.0 * b - 3.0 * a) * (s * s) + a) as f32
}

/// `GameTipsDisplay.GameTip` (the private class): one tip on screen. `screen_anchor_x` starts at [`APPEAR_FROM`].
#[derive(Clone, Debug, PartialEq)]
pub struct GameTip {
    /// The key that was shown (`UI.Back` when the rolled key has no text).
    pub text_key: String,
    /// The text (`_textKey.Value`, formatted at construction).
    pub text: String,
    pub screen_anchor_x: f32,
    pub spawn_time: f64,
}

impl GameTip {
    /// `new GameTip(textKey, spawnTime)`.
    pub fn new(text_key: String, text: String, spawn_time: f64) -> Self {
        GameTip { text_key, text, screen_anchor_x: APPEAR_FROM, spawn_time }
    }

    /// `IsExpired(currentTime)`: `currentTime >= SpawnTime + Duration`.
    pub fn is_expired(&self, now: f64) -> bool {
        now >= self.spawn_time + DURATION as f64
    }

    /// `IsExpiring(currentTime)`: `currentTime >= SpawnTime + Duration - 1.0`.
    pub fn is_expiring(&self, now: f64) -> bool {
        now >= self.spawn_time + DURATION as f64 - 1.0
    }

    /// `Update(currentTime)`: slides in over 0.5 s (2.5 to 0.5), rests at 0.5, slides out over the last second (0.5 to -1.5).
    pub fn update(&mut self, now: f64) {
        let num = now - self.spawn_time;
        if num < 0.5 {
            self.screen_anchor_x = smooth_step(APPEAR_FROM, APPEAR_TO, get_lerp_value_f64(0.0, 0.5, num, true) as f32);
        } else if num >= (DURATION - 1.0) as f64 {
            let lerp = get_lerp_value_f64((DURATION - 1.0) as f64, DURATION as f64, num, true);
            self.screen_anchor_x = smooth_step(APPEAR_TO, DISAPPEAR_TO, lerp as f32);
        } else {
            self.screen_anchor_x = APPEAR_TO;
        }
    }
}

/// The world text mode of the draw (`Main.vampireSeed`, then `WorldGen.getGoodWorldGen`, then `WorldGen.drunkWorldGenText`:
/// the C# `else if` order). The caller resolves the flags with [`TipWorldMode::from_flags`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TipWorldMode {
    /// The tip text as it is.
    Plain,
    /// `Main.vampireSeed`: the text is `Language.GetTextValue("Misc.Vampirism")` (the caller's text).
    Vampirism(String),
    /// `WorldGen.getGoodWorldGen`: the wrapped text reversed, UTF-16 unit by unit (as the C# loop does).
    Reversed,
    /// `WorldGen.drunkWorldGenText`: the caller's closure gives the text (it draws `Main.rand` once per tip draw).
    Drunk,
}

impl TipWorldMode {
    /// The C# `if / else if / else if` of the draw, as one value.
    pub fn from_flags(vampire_seed: bool, good_world_gen: bool, drunk_world_gen_text: bool, vampirism_text: &str) -> Self {
        if vampire_seed {
            TipWorldMode::Vampirism(vampirism_text.to_string())
        } else if good_world_gen {
            TipWorldMode::Reversed
        } else if drunk_world_gen_text {
            TipWorldMode::Drunk
        } else {
            TipWorldMode::Plain
        }
    }
}

/// Inputs of one [`GameTipsDisplay::draw_records`] call (per frame).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TipDrawInput {
    /// `Main.screenWidth`.
    pub screen_width: i32,
    /// `Main.screenHeight`.
    pub screen_height: i32,
    /// `WorldGen.tenthAnniversaryWorldGen && !Main.zenithWorld`: the text is hot pink instead of white.
    pub hot_pink: bool,
    /// The world text mode.
    pub world: TipWorldMode,
}

/// One `DrawColorCodedStringWithShadow` of the tip: the text (after the world mode), the position (top-left), the colour and
/// the scale (`num4`, the shrink for a text taller than 110 px).
#[derive(Clone, Debug, PartialEq)]
pub struct TipDraw {
    pub text: String,
    pub position: [f32; 2],
    pub color: [u8; 4],
    pub scale: f32,
}

/// `GameTipsDisplay` (the state: the live tips and `TipOffsetY`).
#[derive(Clone, Debug, PartialEq)]
pub struct GameTipsDisplay {
    current: Vec<GameTip>,
    /// `TipOffsetY`: the distance above the bottom of the screen (default -150).
    pub tip_offset_y: f32,
}

impl Default for GameTipsDisplay {
    fn default() -> Self {
        GameTipsDisplay { current: Vec::new(), tip_offset_y: -150.0 }
    }
}

impl GameTipsDisplay {
    /// `new GameTipsDisplay(tipProvider)` with `TipOffsetY = -150`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The live tips, oldest first.
    pub fn tips(&self) -> &[GameTip] {
        &self.current
    }

    /// `Update()`: drops the expired tips; when every live tip is expiring (or there is none), adds a new tip (`AddNewTip`);
    /// then updates every tip's anchor. `roll` is one `RollAvailableTip()` (the caller's closure over its provider and roll);
    /// `lookup` is `Language.Exists` and `Language.GetText` in one: `Some(text)` when the key exists.
    pub fn update(&mut self, now: f64, roll: &mut dyn FnMut() -> LocalizedTip, lookup: &dyn Fn(&str) -> Option<String>) {
        self.current.retain(|t| !t.is_expired(now));
        let all_expiring = self.current.iter().all(|t| t.is_expiring(now));
        if all_expiring {
            self.add_new_tip(now, roll, lookup);
        }
        for t in &mut self.current {
            t.update(now);
        }
    }

    /// `ClearTips()`.
    pub fn clear_tips(&mut self) {
        self.current.clear();
    }

    /// `AddNewTip(currentTime)`: the rolled key if it has text, else `UI.Back`. The fallback text of a missing `UI.Back` is the
    /// key itself (as I recall `Language.GetText` does for a missing key; not checked against the pristine `Language` class).
    fn add_new_tip(&mut self, now: f64, roll: &mut dyn FnMut() -> LocalizedTip, lookup: &dyn Fn(&str) -> Option<String>) {
        let key = roll().key;
        let (text_key, text) = match lookup(&key) {
            Some(text) => (key, text),
            None => {
                let text = lookup(UI_BACK_KEY).unwrap_or_else(|| UI_BACK_KEY.to_string());
                (UI_BACK_KEY.to_string(), text)
            }
        };
        self.current.push(GameTip::new(text_key, text, now));
    }

    /// `Draw()` as records, in list order. A tip whose anchor is outside `-0.5..=1.5` is not drawn. `wrap(text, width)` is
    /// `CreateWrappedText`; `measure(text)` is `MeasureString` of the mouse-text font. `drunk_text` is called once per drawn tip
    /// in [`TipWorldMode::Drunk`] (the C# draws `Main.rand` there).
    pub fn draw_records(
        &self,
        input: &TipDrawInput,
        wrap: &dyn Fn(&str, f32) -> String,
        measure: &dyn Fn(&str) -> [f32; 2],
        drunk_text: &mut dyn FnMut() -> String,
    ) -> Vec<TipDraw> {
        let num = input.screen_width as f32;
        let y = input.screen_height as f32 + self.tip_offset_y;
        let num2 = input.screen_width as f32 * 0.5;
        let mut out = Vec::new();
        for tip in &self.current {
            if tip.screen_anchor_x < -0.5 || tip.screen_anchor_x > 1.5 {
                continue;
            }
            let mut text = wrap(&tip.text, num2);
            // `text.Split('\n').Length > 2`: two or more line breaks.
            if text.matches('\n').count() >= 2 {
                text = wrap(&tip.text, num2 * 1.5f32 - 50.0);
            }
            match &input.world {
                TipWorldMode::Plain => {}
                TipWorldMode::Vampirism(t) => text = t.clone(),
                TipWorldMode::Reversed => {
                    let mut units: Vec<u16> = text.encode_utf16().collect();
                    units.reverse();
                    text = String::from_utf16_lossy(&units);
                }
                TipWorldMode::Drunk => text = drunk_text(),
            }
            let vector = measure(&text);
            let mut num4 = 1.1f32;
            let num5 = 110f32;
            if vector[1] > num5 {
                num4 = num5 / vector[1];
            }
            let position = [num * tip.screen_anchor_x - vector[0] * num4 * 0.5, y - vector[1] * num4 * 0.5];
            let color = if input.hot_pink { [255, 105, 180, 255] } else { [255, 255, 255, 255] };
            out.push(TipDraw { text, position, color, scale: num4 });
        }
        out
    }
}

/// Puts the tip records on the batch: one `DrawColorCodedStringWithShadow` of `FontAssets.MouseText` per record (rotation 0,
/// origin zero, no maximum width, shadow spread 2, the default of the C# overload).
pub fn draw_tips(batch: &mut UiBatch, fonts: &TextFonts, draws: &[TipDraw]) -> Result<(), UiError> {
    for d in draws {
        let units: Vec<u16> = d.text.encode_utf16().collect();
        // A tip with a blocked tag draws nothing, as elsewhere.
        let _ = draw_with_shadow(batch, fonts, FontId::MouseText, &units, d.position, d.color, 0.0, [0.0, 0.0], [d.scale, d.scale], -1.0, 2.0, &TextInput::default())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tip(key: &str, ok: bool) -> LocalizedTip {
        LocalizedTip { key: key.to_string(), text: format!("text {key}"), conditions_met: ok }
    }

    /// The fixed font of the tests: 6 px a character, 10 px high.
    fn measure6(text: &str) -> [f32; 2] {
        [6.0 * text.chars().count() as f32, 10.0]
    }

    fn no_wrap(text: &str, _width: f32) -> String {
        text.to_string()
    }

    #[test]
    fn appear_and_disappear_anchors_match_the_fixture() {
        let mut t = GameTip::new("k".into(), "x".into(), 0.0);
        assert_eq!(t.screen_anchor_x, 2.5);
        t.update(0.0);
        assert_eq!(t.screen_anchor_x, 2.5);
        t.update(0.25);
        assert!((t.screen_anchor_x - 1.5).abs() < 1e-6, "{}", t.screen_anchor_x);
        t.update(0.5);
        assert_eq!(t.screen_anchor_x, 0.5);
        t.update(10.4);
        assert_eq!(t.screen_anchor_x, 0.5);
        t.update(11.0);
        assert!((t.screen_anchor_x + 0.5).abs() < 1e-6, "{}", t.screen_anchor_x);
    }

    #[test]
    fn expiring_and_expired_boundaries() {
        let t = GameTip::new("k".into(), "x".into(), 2.0);
        assert!(!t.is_expiring(12.49));
        assert!(t.is_expiring(12.5));
        assert!(!t.is_expired(13.49));
        assert!(t.is_expired(13.5));
    }

    #[test]
    fn roll_never_repeats_the_last_tip_and_walks_the_list() {
        let mut p = GameTipsProvider::new(vec![tip("d0", true), tip("d1", true), tip("d2", true)], vec![], vec![tip("k0", true), tip("k1", true)]);
        let mut first = |n: i32| {
            assert!(n > 0);
            0
        };
        // The list is rebuilt on every roll; with pick 0 each time, the last tip is removed and the next one is taken.
        assert_eq!(p.roll_available_tip(false, &mut first).key, "d0");
        assert_eq!(p.roll_available_tip(false, &mut first).key, "d1");
        assert_eq!(p.roll_available_tip(false, &mut first).key, "d0");
        // The last tip (d0) is removed, so the list is [d1, d2, k0, k1] and pick 2 is k0.
        let mut pick_two = |_n: i32| 2;
        assert_eq!(p.roll_available_tip(false, &mut pick_two).key, "k0");
    }

    #[test]
    fn roll_uses_the_gamepad_list_and_skips_failed_conditions() {
        let mut p = GameTipsProvider::new(vec![], vec![tip("g0", false), tip("g1", true)], vec![tip("k0", true)]);
        let mut first = |_n: i32| 0;
        assert_eq!(p.roll_available_tip(true, &mut first).key, "g1");
        let mut p2 = GameTipsProvider::new(vec![], vec![tip("g0", false)], vec![tip("k0", true)]);
        assert_eq!(p2.roll_available_tip(false, &mut first).key, "k0");
    }

    #[test]
    fn empty_list_gives_the_empty_tip_without_a_roll() {
        let mut p = GameTipsProvider::new(vec![], vec![], vec![]);
        let mut never = |_n: i32| panic!("no roll on an empty list");
        let t = p.roll_available_tip(false, &mut never);
        assert_eq!(t, LocalizedTip::empty());
    }

    #[test]
    fn display_adds_a_tip_only_when_all_live_tips_are_expiring() {
        let mut d = GameTipsDisplay::new();
        let mut provider = GameTipsProvider::new(vec![tip("d0", true), tip("d1", true)], vec![], vec![]);
        let lookup = |k: &str| -> Option<String> { if k.is_empty() { None } else { Some(format!("T:{k}")) } };
        let mut rng = |_n: i32| 0;
        {
            let mut roll = || provider.roll_available_tip(false, &mut rng);
            d.update(0.0, &mut roll, &lookup);
        }
        assert_eq!(d.tips().len(), 1);
        assert_eq!(d.tips()[0].text, "T:d0");
        {
            let mut roll = || provider.roll_available_tip(false, &mut rng);
            d.update(0.6, &mut roll, &lookup);
        }
        assert_eq!(d.tips().len(), 1, "the tip is not expiring yet");
        {
            let mut roll = || provider.roll_available_tip(false, &mut rng);
            d.update(10.6, &mut roll, &lookup);
        }
        assert_eq!(d.tips().len(), 2, "both expiring: a new tip");
        assert_eq!(d.tips()[1].text_key, "d1");
        {
            let mut roll = || provider.roll_available_tip(false, &mut rng);
            d.update(11.5, &mut roll, &lookup);
        }
        assert_eq!(d.tips().len(), 1, "the first tip expired");
        assert_eq!(d.tips()[0].spawn_time, 10.6);
    }

    #[test]
    fn missing_text_falls_back_to_ui_back() {
        let mut d = GameTipsDisplay::new();
        let lookup = |k: &str| -> Option<String> { if k == UI_BACK_KEY { Some("Back".into()) } else { None } };
        let mut roll = || tip("missing", true);
        d.update(0.0, &mut roll, &lookup);
        assert_eq!(d.tips()[0].text_key, UI_BACK_KEY);
        assert_eq!(d.tips()[0].text, "Back");
    }

    #[test]
    fn draw_records_place_the_tip_at_the_bottom_centre() {
        let mut d = GameTipsDisplay::new();
        let lookup = |_k: &str| -> Option<String> { Some("ab".into()) };
        let mut roll = || tip("x", true);
        d.update(0.0, &mut roll, &lookup);
        d.update(0.5, &mut roll, &lookup);
        let input = TipDrawInput { screen_width: 1280, screen_height: 720, hot_pink: false, world: TipWorldMode::Plain };
        let mut drunk = || String::new();
        let draws = d.draw_records(&input, &no_wrap, &measure6, &mut drunk);
        assert_eq!(draws.len(), 1);
        let r = &draws[0];
        assert_eq!(r.text, "ab");
        assert_eq!(r.color, [255, 255, 255, 255]);
        assert!((r.scale - 1.1).abs() < 1e-6);
        // x: 1280 * 0.5 - (12 * 1.1) * 0.5 = 633.4; y: 720 - 150 - (10 * 1.1) * 0.5 = 564.5
        assert!((r.position[0] - 633.4).abs() < 1e-3, "{:?}", r.position);
        assert!((r.position[1] - 564.5).abs() < 1e-3, "{:?}", r.position);
    }

    #[test]
    fn off_screen_tips_are_not_drawn_and_hot_pink_and_modes_apply() {
        let mut d = GameTipsDisplay::new();
        let lookup = |_k: &str| -> Option<String> { Some("ab".into()) };
        let mut roll = || tip("x", true);
        d.update(0.0, &mut roll, &lookup); // anchor 2.5: off screen
        let input = TipDrawInput { screen_width: 1280, screen_height: 720, hot_pink: true, world: TipWorldMode::Plain };
        let mut drunk = || String::new();
        assert!(d.draw_records(&input, &no_wrap, &measure6, &mut drunk).is_empty());
        d.update(0.5, &mut roll, &lookup); // anchor 0.5 (the tip was spawned at 0.0)
        let draws = d.draw_records(&input, &no_wrap, &measure6, &mut drunk);
        assert_eq!(draws[0].color, [255, 105, 180, 255]);
        let rev = TipDrawInput { world: TipWorldMode::Reversed, ..input.clone() };
        assert_eq!(d.draw_records(&rev, &no_wrap, &measure6, &mut drunk)[0].text, "ba");
        let vamp = TipDrawInput { world: TipWorldMode::Vampirism("X".into()), ..input.clone() };
        assert_eq!(d.draw_records(&vamp, &no_wrap, &measure6, &mut drunk)[0].text, "X");
        let mut calls = 0;
        let mut counting = || {
            calls += 1;
            "9".to_string()
        };
        let dr = TipDrawInput { world: TipWorldMode::Drunk, ..input };
        assert_eq!(d.draw_records(&dr, &no_wrap, &measure6, &mut counting)[0].text, "9");
        assert_eq!(calls, 1);
    }

    #[test]
    fn world_mode_precedence_follows_the_c_sharp_else_chain() {
        assert_eq!(TipWorldMode::from_flags(true, true, true, "V"), TipWorldMode::Vampirism("V".into()));
        assert_eq!(TipWorldMode::from_flags(false, true, true, "V"), TipWorldMode::Reversed);
        assert_eq!(TipWorldMode::from_flags(false, false, true, "V"), TipWorldMode::Drunk);
        assert_eq!(TipWorldMode::from_flags(false, false, false, "V"), TipWorldMode::Plain);
    }

    #[test]
    fn two_line_wrap_rewraps_narrower_and_tall_text_shrinks() {
        let mut d = GameTipsDisplay::new();
        let lookup = |_k: &str| -> Option<String> { Some("long".into()) };
        let mut roll = || tip("x", true);
        d.update(0.0, &mut roll, &lookup);
        d.update(0.5, &mut roll, &lookup);
        let wrap = |_t: &str, w: f32| -> String {
            if w < 700.0 { "a\nb\nc".to_string() } else { "a\nb".to_string() }
        };
        let measure = |t: &str| -> [f32; 2] { [10.0, if t.contains('\n') { 220.0 } else { 10.0 }] };
        let input = TipDrawInput { screen_width: 1280, screen_height: 720, hot_pink: false, world: TipWorldMode::Plain };
        let mut drunk = || String::new();
        let draws = d.draw_records(&input, &wrap, &measure, &mut drunk);
        assert_eq!(draws[0].text, "a\nb", "three lines rewrap at 1.5 * width - 50");
        assert!((draws[0].scale - 0.5).abs() < 1e-6, "110 / 220");
    }
}
