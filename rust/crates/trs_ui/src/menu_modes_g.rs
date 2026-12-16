//! The main menu's modes, parts 7 and 8 (plan 70, 8g1g1 and 8g1g2): the effects page (2008), the display page (111), the smart
//! cursor page (1125), the two colour pages (25, 252), the settings pages 26 and 28, the map keys page (272727), the keybinding
//! page (27) and the controls page (1127). `Main.cs` 51211-51791, in vanilla's else-if order, after `menu_modes_f`.
//!
//! The values are caller inputs ([`GInput`], and the settings in [`crate::menu::MenuSettings`]; decision 128). Every click is an
//! out event that carries the new value; the next frame reads it back from the caller. The pending display values and the key
//! being rebound (`setKey`) are client-kept UI state ([`crate::menu::MenuState`]).
//!
//! Vanilla does not reach modes 27 and 272727 (no write of either value in the pristine tree); they are ported as the code
//! stands, and the key capture is the caller's `pressed_key`. Rebinding is step 9 (decision 130): the event is the seam.

use crate::menu::{mode, FrameCtx, MenuEvent, MenuOption, PendingDisplay, Rgba};
use crate::menu_flow::hit;

/// The caller inputs of this part's pages (decision 128).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GInput {
    /// The display page's list of modes, the borderless and full screen state and the preferred back buffer.
    pub display: DisplayInput,
    /// `Main.mouseColor` and `Main.MouseBorderColor` (the client's colour options).
    pub mouse_colour: Rgba,
    pub mouse_border_colour: Rgba,
    /// The smart cursor page's values (`Player.SmartCursorSettings` and the lock-on mode, `cSmartCursorModeIsToggleAndNotHold`).
    pub smart_cursor: SmartCursorInput,
    /// The key bindings: the 14 player keys (`cUp` ... `cMount`) and the 6 map keys (`cMapStyle` ... `cMapAlphaDown`).
    pub keys: KeyInput,
    /// `PlayerInput.GetPressedKeys()[0]` as text, when a key is down this frame (`None` for none; the text `"None"` is ignored).
    pub pressed_key: Option<String>,
}

/// The display page's values (`displayWidth`, `displayHeight`, `numDisplayModes` and the graphics state).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisplayInput {
    /// `(displayWidth[i], displayHeight[i])` for `i < numDisplayModes`, in the host's order.
    pub modes: Vec<(i32, i32)>,
    /// `IsBorderlessDisplayAvailable()` (true on Windows).
    pub borderless_available: bool,
    /// `graphics.IsFullScreen`.
    pub is_full_screen: bool,
    /// `screenBorderless`.
    pub screen_borderless: bool,
    /// `graphics.PreferredBackBufferWidth` and `PreferredBackBufferHeight`.
    pub preferred_back_buffer: (i32, i32),
}

/// The smart cursor page's values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SmartCursorInput {
    /// `cSmartCursorModeIsToggleAndNotHold` (labels 121 and 122).
    pub toggle_mode: bool,
    /// `Player.SmartCursorSettings.SmartAxeAfterPickaxe` (labels 213 and 214).
    pub axe_after_pickaxe: bool,
    /// `Player.SmartCursorSettings.SmartBlocksEnabled` (labels 215 and 216).
    pub blocks_enabled: bool,
    /// `LockOnHelper.UseMode` (labels 232 to 234).
    pub lock_on: LockOnMode,
}

/// `LockOnHelper.LockOnMode` (the three modes the label switch names).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LockOnMode {
    #[default]
    FocusTarget,
    TargetClosest,
    ThreeDS,
}

/// The key bindings the key pages show. Index order: [`BINDING_NAMES`] and [`MAP_NAMES`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyInput {
    pub bindings: [String; 14],
    pub map: [String; 6],
}

impl Default for KeyInput {
    fn default() -> Self {
        Self { bindings: Default::default(), map: Default::default() }
    }
}

/// The vanilla field names of the 14 player keys (the order of `ResetKeyBindings` and the keybinding page's rows).
pub const BINDING_NAMES: [&str; 14] = [
    "cUp", "cDown", "cLeft", "cRight", "cJump", "cThrowItem", "cInv", "cHeal", "cMana", "cBuff", "cHook", "cTorch", "cSmart", "cMount",
];

/// The vanilla field names of the 6 map keys (the order of the map keys page's rows).
pub const MAP_NAMES: [&str; 6] = ["cMapStyle", "cMapFull", "cMapZoomIn", "cMapZoomOut", "cMapAlphaUp", "cMapAlphaDown"];

/// The chain's modes of this part. Returns `false` when the mode is not one of them.
pub(crate) fn run(ctx: &mut FrameCtx) -> bool {
    let m = ctx.state.menu_mode;
    if m == mode::SETTINGS_EFFECTS {
        effects(ctx);
    } else if m == mode::SETTINGS_DISPLAY {
        display(ctx);
    } else if m == mode::SETTINGS_SMART_CURSOR {
        smart_cursor(ctx);
    } else if m == mode::MOUSE_COLOUR {
        colour_page(ctx, false);
    } else if m == mode::MOUSE_BORDER_COLOUR {
        colour_page(ctx, true);
    } else if m == mode::SETTINGS_PAGE_26 {
        settings_page_26(ctx);
    } else if m == mode::SETTINGS_BACKGROUND_SCROLL {
        background_scroll(ctx);
    } else if m == mode::MAP_KEYBINDS {
        map_keybinds(ctx);
    } else if m == mode::KEYBINDS {
        keybinds(ctx);
    } else if m == mode::SETTINGS_CONTROLS {
        controls(ctx);
    } else {
        return false;
    }
    true
}

/// `Lang` text with the `{0}` argument of a formatted `Language.GetTextValue(key, arg)` call.
fn lang_fmt(ctx: &mut FrameCtx, key: &str, arg: &str) -> String {
    ctx.lang(key).replace("{0}", arg)
}

/// A row whose label is an on or off text, with a click that flips the setting (sound 12, as vanilla's toggles).
fn toggle_row(ctx: &mut FrameCtx, row: usize, text: String, click: MenuOption) {
    ctx.item(row).text = Some(text);
    if ctx.state.selected_menu == row as i32 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(click));
    }
}

/// `Language.GetTextValue("GameUI.Enabled")` or `("GameUI.Disabled")`.
fn on_off(ctx: &mut FrameCtx, on: bool) -> String {
    if on {
        ctx.lang("GameUI.Enabled")
    } else {
        ctx.lang("GameUI.Disabled")
    }
}

/// `Main.cs` 51211-51245: mode 2008, the effects page. Six toggles and the wave quality cycle (rows 1 to 6), the back row 7
/// (to the display settings page 1111 with sound 11). Row 0 is the title.
fn effects(ctx: &mut FrameCtx) {
    let input = ctx.input;
    let s = &input.settings;
    ctx.items.y_start = 210;
    ctx.items.spacing = 28;
    ctx.items.count = 9;
    for i in 0..9 {
        ctx.item(i).scale = 0.6;
    }
    ctx.item(8).y_offset = 24;

    let t = ctx.lang("UI.Effects");
    ctx.item(0).text = Some(t);
    ctx.item(0).active = true;
    ctx.item(0).scale = 0.7;
    ctx.item(0).y_offset -= 8;

    let state = on_off(ctx, s.use_storm_effects);
    let t = lang_fmt(ctx, "GameUI.StormEffects", &state);
    toggle_row(ctx, 1, t, MenuOption::UseStormEffects(!s.use_storm_effects));

    let state = on_off(ctx, s.foreground_sunlight_effects);
    let t = lang_fmt(ctx, "GameUI.ForegroundSunlightEffects", &state);
    toggle_row(ctx, 2, t, MenuOption::ForegroundSunlightEffects(!s.foreground_sunlight_effects));

    let state = on_off(ctx, s.use_heat_distortion);
    let t = lang_fmt(ctx, "GameUI.HeatDistortion", &state);
    toggle_row(ctx, 3, t, MenuOption::UseHeatDistortion(!s.use_heat_distortion));

    // WaveQuality: 1 low, 2 medium, 3 high, anything else off; the click moves to the next of four (`% 4`).
    let wq = s.wave_quality;
    let key = match wq {
        1 => "GameUI.QualityLow",
        2 => "GameUI.QualityMedium",
        3 => "GameUI.QualityHigh",
        _ => "GameUI.QualityOff",
    };
    let quality = ctx.lang(key);
    let t = lang_fmt(ctx, "GameUI.WaveQuality", &quality);
    toggle_row(ctx, 4, t, MenuOption::WaveQuality((wq + 1) % 4));

    let state = on_off(ctx, s.use_screen_shake);
    let t = lang_fmt(ctx, "GameUI.ScreenShake", &state);
    toggle_row(ctx, 5, t, MenuOption::UseScreenShake(!s.use_screen_shake));

    let key = if s.flashy_effects_world { "UI.FlashyEffectsWorldOn" } else { "UI.FlashyEffectsWorldOff" };
    let t = ctx.lang(key);
    toggle_row(ctx, 6, t, MenuOption::FlashyEffectsWorld(!s.flashy_effects_world));

    let t = ctx.menu(5);
    ctx.item(7).text = Some(t);
    if hit(ctx, 7) {
        ctx.set_mode(mode::SETTINGS_VIDEO);
        ctx.sound(11);
    }
}

/// `Main.cs` 51246-51345: mode 111, the display page. Row 0 cycles the resolution through the host's modes (sound 12), the
/// borderless row (only where available) flips the pending value, the full screen row toggles the window (no sound), the apply
/// row (134) applies the pending values when they differ from the screen (sound 11), and the back row (5) takes the screen's
/// values back into the pending state (sound 11). Rows 0 to 4 are shown; row count and offsets as vanilla.
fn display(ctx: &mut FrameCtx) {
    let input = ctx.input;
    let d = &input.g.display;
    ctx.items.y_start = 210;
    ctx.items.spacing = 55;
    for i in 0..9 {
        ctx.item(i).scale = 0.85;
    }
    let sel = ctx.state.selected_menu;
    let mut row: usize = 0;

    let p = ctx.state.pending_display;
    let t = format!("{}: {}x{}", ctx.menu(73), p.width, p.height);
    ctx.item(row).text = Some(t);
    if sel == row as i32 {
        ctx.sound(12);
        if !d.modes.is_empty() {
            let p = ctx.state.pending_display;
            let idx = d.modes.iter().position(|&(w, h)| w == p.width && h == p.height).unwrap_or(0);
            let (w, h) = d.modes[(idx + 1) % d.modes.len()];
            ctx.state.pending_display.width = w;
            ctx.state.pending_display.height = h;
        }
    }
    row += 1;

    if d.borderless_available {
        let t = ctx.menu(if ctx.state.pending_display.borderless { 245 } else { 246 });
        ctx.item(row).text = Some(t);
        if sel == row as i32 {
            ctx.sound(12);
            ctx.state.pending_display.borderless = !ctx.state.pending_display.borderless;
        }
        row += 1;
    }

    let t = ctx.menu(if d.is_full_screen { 49 } else { 50 });
    ctx.item(row).text = Some(t);
    if sel == row as i32 {
        ctx.events.push(MenuEvent::ToggleFullScreen);
    }
    row += 1;

    ctx.item(row).y_offset = 100;
    let t = ctx.menu(134);
    ctx.item(row).text = Some(t);
    if sel == row as i32 {
        let p = ctx.state.pending_display;
        if d.is_full_screen || p.borderless != d.screen_borderless || p.width != input.screen_width || p.height != input.screen_height {
            ctx.events.push(MenuEvent::ApplyDisplayMode { width: p.width, height: p.height, borderless: p.borderless });
        }
        ctx.sound(11);
        ctx.set_mode(mode::SETTINGS_VIDEO);
    }
    row += 1;

    ctx.item(row).y_offset = 100;
    let t = ctx.menu(5);
    ctx.item(row).text = Some(t);
    if hit(ctx, row as i32) {
        let (w, h) = d.preferred_back_buffer;
        ctx.state.pending_display = PendingDisplay { width: w, height: h, borderless: d.screen_borderless };
        ctx.set_mode(mode::SETTINGS_VIDEO);
        ctx.sound(11);
    }
    row += 1;

    ctx.items.count = row as i32;
}

/// The label of a smart cursor toggle row: `Lang.menu[on]` or `Lang.menu[off]`.
fn menu_pick(ctx: &mut FrameCtx, on: bool, when_on: usize, when_off: usize) -> String {
    ctx.menu(if on { when_on } else { when_off })
}

/// `Main.cs` 51346-51399: mode 1125, the smart cursor page. Row 0 and row 1 open the two colour pages (the picker takes the
/// colour, sound 10). Rows 2 to 5 toggle and cycle the smart cursor values (sound 12). Row 6 is back (sound 11).
fn smart_cursor(ctx: &mut FrameCtx) {
    let input = ctx.input;
    let sc = &input.g.smart_cursor;
    ctx.items.y_start = 232;
    ctx.items.spacing = 38;
    ctx.items.count = 7;
    for i in 0..7 {
        ctx.item(i).scale = 0.73;
    }
    ctx.item(6).y_offset = 18;
    let sel = ctx.state.selected_menu;

    let t = ctx.menu(64);
    ctx.item(0).text = Some(t);
    if sel == 0 {
        ctx.sound(10);
        ctx.state.sel_color = input.g.mouse_colour;
        ctx.set_mode(mode::MOUSE_COLOUR);
    }

    let t = ctx.menu(217);
    ctx.item(1).text = Some(t);
    if sel == 1 {
        ctx.sound(10);
        ctx.state.sel_color = input.g.mouse_border_colour;
        ctx.set_mode(mode::MOUSE_BORDER_COLOUR);
    }

    let t = menu_pick(ctx, sc.toggle_mode, 121, 122);
    toggle_row(ctx, 2, t, MenuOption::SmartCursorToggleMode(!sc.toggle_mode));

    let t = menu_pick(ctx, sc.axe_after_pickaxe, 214, 213);
    toggle_row(ctx, 3, t, MenuOption::SmartAxeAfterPickaxe(!sc.axe_after_pickaxe));

    let t = menu_pick(ctx, sc.blocks_enabled, 215, 216);
    toggle_row(ctx, 4, t, MenuOption::SmartBlocksEnabled(!sc.blocks_enabled));

    let index = match sc.lock_on {
        LockOnMode::FocusTarget => 232,
        LockOnMode::TargetClosest => 233,
        LockOnMode::ThreeDS => 234,
    };
    let t = ctx.menu(index);
    ctx.item(5).text = Some(t);
    if sel == 5 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::CycleLockOnMode);
    }

    let t = ctx.menu(5);
    ctx.item(6).text = Some(t);
    if hit(ctx, 6) {
        ctx.set_mode(mode::SETTINGS);
        ctx.sound(11);
    }
}

/// `Main.cs` 51400-51432 (mode 25) and 51433-51459 (mode 252): the mouse colour pages. The picker is on (`flag`, the tail draws
/// it, 320 is its bar y). The picked colour is `selColor`; vanilla copies it to `mouseColor` each frame, and the port writes it
/// when it differs from the caller's value. Row 2 (back) returns to 1125 with sound 11.
fn colour_page(ctx: &mut FrameCtx, border: bool) {
    let input = ctx.input;
    ctx.layout.show_colour_picker = true;
    ctx.layout.aux_y2 = 320;
    ctx.items.y_start = 200;
    ctx.items.spacing = 10;
    ctx.items.count = 3;

    let current = if border { input.g.mouse_border_colour } else { input.g.mouse_colour };
    let picked = ctx.state.sel_color;
    if picked != current {
        let option = if border { MenuOption::MouseBorderColour(picked) } else { MenuOption::MouseColour(picked) };
        ctx.events.push(MenuEvent::SetOption(option));
    }

    ctx.item(0).text = Some(String::new());
    let t = ctx.menu(if border { 217 } else { 64 });
    ctx.item(1).text = Some(t);
    ctx.item(1).active = true;
    ctx.item(1).y_offset = 10;
    ctx.item(2).y_offset = 250;
    let t = ctx.menu(5);
    ctx.item(2).text = Some(t);
    if hit(ctx, 2) {
        ctx.set_mode(mode::SETTINGS_SMART_CURSOR);
        ctx.sound(11);
    }
}

/// `Main.cs` 51460-51475: mode 26, a settings page with a back row only (row 1 is its title, `Lang.menu[65]`). Row 2 returns to
/// 11 with sound 11. Sets `flag2` for the tail.
fn settings_page_26(ctx: &mut FrameCtx) {
    ctx.layout.flag2 = true;
    ctx.items.y_start = 200;
    ctx.items.spacing = 10;
    ctx.items.count = 3;
    ctx.item(0).text = Some(String::new());
    let t = ctx.menu(65);
    ctx.item(1).text = Some(t);
    ctx.item(1).active = true;
    ctx.item(1).y_offset = 10;
    ctx.item(2).y_offset = 250;
    let t = ctx.menu(5);
    ctx.item(2).text = Some(t);
    if hit(ctx, 2) {
        ctx.set_mode(mode::SETTINGS);
        ctx.sound(11);
    }
}

/// `Main.cs` 51476-51498: mode 28, the background scroll page. `caveParallax = 1 - bgScroll / 500` (the value the video page
/// wrote; `bgScroll` is recomputed here from the caller's `caveParallax`, see the status). Sets `flag3`. Row 2 returns to 1111.
fn background_scroll(ctx: &mut FrameCtx) {
    let input = ctx.input;
    let bg_scroll = (((1.0f32 - input.cave_parallax) * 500.0f32) as f64).round_ties_even() as i32;
    let cave = 1.0f32 - (bg_scroll as f32) / 500.0f32;
    if cave != input.cave_parallax {
        ctx.events.push(MenuEvent::SetCaveParallax(cave));
    }

    ctx.layout.flag3 = true;
    ctx.items.y_start = 240;
    ctx.items.spacing = 60;
    ctx.items.count = 3;
    ctx.item(0).text = Some(String::new());
    let t = ctx.menu(52);
    ctx.item(1).text = Some(t);
    ctx.item(1).active = true;
    ctx.item(1).y_offset = 10;
    ctx.item(2).y_offset = 170;
    let t = ctx.menu(5);
    ctx.item(2).text = Some(t);
    if hit(ctx, 2) {
        ctx.set_mode(mode::SETTINGS_VIDEO);
        ctx.sound(11);
    }
}

/// Labels a key row: `Lang.menu[index]` followed by the key, or `_` while the row is the key being set (`setKey`).
fn key_row(ctx: &mut FrameCtx, row: usize, menu_index: usize, key: &str) {
    let mut label = ctx.menu(menu_index);
    if ctx.state.set_key == row as i32 {
        label.push('_');
    } else {
        label.push_str(key);
    }
    ctx.item(row).text = Some(label);
    ctx.item(row).no_hover = true;
    ctx.item(row).scale = 0.55;
    ctx.item(row).x_offset = -140;
}

/// The key capture: while a row is set (`setKey >= 0`), the first pressed key (not `None`) is written to the row's name and the
/// capture ends. A row index past `names` ends the capture without a write (vanilla writes nothing for it either).
fn capture_key(ctx: &mut FrameCtx, names: &[&'static str]) {
    if ctx.state.set_key < 0 {
        return;
    }
    let Some(text) = ctx.input.g.pressed_key.clone() else {
        return;
    };
    if text == "None" {
        return;
    }
    if let Some(name) = names.get(ctx.state.set_key as usize) {
        ctx.events.push(MenuEvent::SetKeyBinding { name, key: text });
    }
    ctx.state.set_key = -1;
}

/// `Main.cs` 51499-51543: mode 272727, the map keys page. Rows 0 to 5 are the map keys (labels from `Lang.menu[106]` to
/// `[111]`), row 6 resets them to vanilla's keys, row 7 is back to 11 (sound 11). Not reached in vanilla 1.0.
fn map_keybinds(ctx: &mut FrameCtx) {
    let input = ctx.input;
    ctx.items.y_start = 200;
    ctx.items.spacing = 30;
    ctx.items.count = 14;
    let sel = ctx.state.selected_menu;

    for i in 0..6 {
        let key = input.g.keys.map[i].clone();
        key_row(ctx, i, 106 + i, &key);
    }
    ctx.item(6).scale = 0.8;
    ctx.item(6).y_offset = 6;
    let t = ctx.menu(86);
    ctx.item(6).text = Some(t);
    ctx.item(7).scale = 1.0;
    ctx.item(7).y_offset = 16;
    let t = ctx.menu(5);
    ctx.item(7).text = Some(t);

    if hit(ctx, 7) {
        ctx.set_mode(mode::SETTINGS);
        ctx.sound(11);
    } else if sel == 6 {
        ctx.events.push(MenuEvent::ResetMapKeyBindings);
        ctx.state.set_key = -1;
        ctx.sound(11);
    } else if sel >= 0 {
        ctx.state.set_key = sel;
    }
    capture_key(ctx, &MAP_NAMES);
}

/// `Main.cs` 51544-51611: mode 27, the keybinding page (14 player keys, reset, back). Not reached in vanilla 1.0.
fn keybinds(ctx: &mut FrameCtx) {
    let input = ctx.input;
    ctx.items.y_start = 176;
    ctx.items.spacing = 22;
    ctx.items.count = 16;
    let sel = ctx.state.selected_menu;

    const MENU_INDEX: [usize; 14] = [74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 120, 130];
    for i in 0..14 {
        let key = input.g.keys.bindings[i].clone();
        key_row(ctx, i, MENU_INDEX[i], &key);
        ctx.item(i).scale = 0.45;
        ctx.item(i).x_offset = -80;
    }
    ctx.item(14).scale = 0.8;
    ctx.item(14).y_offset = 6;
    let t = ctx.menu(86);
    ctx.item(14).text = Some(t);
    ctx.item(15).scale = 0.8;
    ctx.item(15).y_offset = 16;
    let t = ctx.menu(5);
    ctx.item(15).text = Some(t);

    if hit(ctx, 15) {
        ctx.set_mode(mode::SETTINGS);
        ctx.sound(11);
    } else if sel == 14 {
        ctx.events.push(MenuEvent::ResetKeyBindings);
        ctx.state.set_key = -1;
        ctx.sound(11);
    } else if sel >= 0 {
        ctx.state.set_key = sel;
    }
    capture_key(ctx, &BINDING_NAMES);
}

/// `Main.cs` 51612-51629 (the controls page): mode 1127. Row 0 toggles the armour set bonus direction (sound 12), row 1 cycles
/// the trash options (quick trash, left shift trash can, none; sound 12), row 2 opens the controls screen (sound 10; the screen is
/// `OpenMenuUiScreen("manage_controls")`, not built in this part), row 3 is back (sound 11).
fn controls(ctx: &mut FrameCtx) {
    let input = ctx.input;
    let s = &input.settings;
    ctx.items.y_start = 250;
    ctx.items.spacing = 52;
    ctx.items.count = 4;
    for i in 0..4 {
        ctx.item(i).scale = 0.78;
    }
    ctx.item(3).y_offset = 18;
    let sel = ctx.state.selected_menu;

    let t = ctx.menu(if s.reversed_up_down_armor_set_bonuses { 220 } else { 221 });
    toggle_row(ctx, 0, t, MenuOption::ReversedUpDownArmorSetBonuses(!s.reversed_up_down_armor_set_bonuses));

    let t = if s.disable_quick_trash {
        ctx.menu(253)
    } else {
        ctx.menu(if s.disable_left_shift_trash_can { 224 } else { 223 })
    };
    ctx.item(1).text = Some(t);
    if sel == 1 {
        ctx.sound(12);
        // DisableQuickTrash -> left shift only; left shift only -> none; none -> quick trash.
        let (quick, left) = if s.disable_quick_trash {
            (false, true)
        } else if s.disable_left_shift_trash_can {
            (false, false)
        } else {
            (true, false)
        };
        ctx.events.push(MenuEvent::SetOption(MenuOption::QuickTrash { disable_quick_trash: quick, disable_left_shift_trash_can: left }));
    }

    let t = ctx.menu(222);
    ctx.item(2).text = Some(t);
    if sel == 2 {
        ctx.sound(10);
        ctx.set_mode(mode::MENU_UI_STATE);
        ctx.events.push(MenuEvent::OpenMenuUiScreen("manage_controls"));
    }

    let t = ctx.menu(5);
    ctx.item(3).text = Some(t);
    if hit(ctx, 3) {
        ctx.set_mode(mode::SETTINGS);
        ctx.sound(11);
    }
}

#[cfg(test)]
mod tests {
    use crate::menu::tests::input;
    use crate::menu::{mode, menu_frame, MenuEvent, MenuFrame, MenuInput, MenuOption, MenuSettings, MenuState};
    use crate::menu_modes_g::{DisplayInput, GInput, KeyInput, LockOnMode, SmartCursorInput};

    struct Rng;
    impl crate::menu::MenuRandom for Rng {
        fn next_max(&mut self, _max: i32) -> i32 {
            0
        }
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
    }

    fn run_at(state: &mut MenuState, i: &MenuInput, mode_value: i32, selected: i32, back: bool) -> MenuFrame {
        state.menu_mode = mode_value;
        state.selected_menu = selected;
        let mut i = i.clone();
        i.back_button_in_use = back;
        menu_frame(state, &i, &mut Rng)
    }

    fn has(f: &MenuFrame, e: &MenuEvent) -> bool {
        f.events.contains(e)
    }

    fn keyed() -> MenuInput {
        let mut i = input();
        for (k, v) in [
            ("GameUI.Enabled", "Enabled"),
            ("GameUI.Disabled", "Disabled"),
            ("GameUI.StormEffects", "Storm effects: {0}"),
            ("GameUI.ForegroundSunlightEffects", "Sunlight: {0}"),
            ("GameUI.HeatDistortion", "Heat: {0}"),
            ("GameUI.WaveQuality", "Waves: {0}"),
            ("GameUI.QualityLow", "Low"),
            ("GameUI.QualityMedium", "Medium"),
            ("GameUI.QualityHigh", "High"),
            ("GameUI.QualityOff", "Off"),
            ("GameUI.ScreenShake", "Shake: {0}"),
            ("UI.FlashyEffectsWorldOn", "Flashy on"),
            ("UI.FlashyEffectsWorldOff", "Flashy off"),
            ("UI.Effects", "Effects"),
        ] {
            i.text.keys.insert(k.into(), v.into());
        }
        for (k, v) in [(64, "Mouse colour"), (217, "Border colour"), (49, "Exit full screen"), (50, "Full screen"), (134, "Apply"), (73, "Resolution"), (245, "Borderless on"), (246, "Borderless off"), (121, "Toggle"), (122, "Hold"), (213, "Pickaxe"), (214, "Axe"), (215, "Blocks on"), (216, "Blocks off"), (232, "Focus"), (233, "Closest"), (234, "3DS"), (65, "Page 26"), (52, "Background"), (86, "Reset"), (106, "Style"), (107, "Full"), (108, "Zoom in"), (109, "Zoom out"), (110, "Up alpha"), (111, "Down alpha"), (74, "Up"), (220, "Reversed"), (221, "Normal bonus"), (223, "Trash can"), (224, "Left shift"), (253, "Quick trash"), (222, "Controls")] {
            i.text.menu.insert(k, v.into());
        }
        i
    }

    fn with_g(mut i: MenuInput, g: GInput) -> MenuInput {
        i.g = g;
        i
    }

    #[test]
    fn effects_toggle_and_wave_cycle() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.settings = MenuSettings { wave_quality: 3, use_storm_effects: true, ..MenuSettings::default() };
        let f = run_at(&mut s, &i, mode::SETTINGS_EFFECTS, 1, false);
        assert_eq!(f.items.items[1].text.as_deref(), Some("Storm effects: Enabled"));
        assert!(has(&f, &MenuEvent::SetOption(MenuOption::UseStormEffects(false))));
        let f = run_at(&mut s, &i, mode::SETTINGS_EFFECTS, 4, false);
        assert_eq!(f.items.items[4].text.as_deref(), Some("Waves: High"));
        assert!(has(&f, &MenuEvent::SetOption(MenuOption::WaveQuality(0))));
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));
    }

    #[test]
    fn effects_back_goes_to_the_video_page() {
        let mut s = MenuState::default();
        let i = keyed();
        let f = run_at(&mut s, &i, mode::SETTINGS_EFFECTS, 7, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::SETTINGS_VIDEO)));
        assert!(has(&f, &MenuEvent::PlaySound(11)));
    }

    #[test]
    fn display_cycles_the_resolution_and_applies_when_it_differs() {
        let mut s = MenuState::default();
        s.pending_display.width = 1280;
        s.pending_display.height = 720;
        let g = GInput {
            display: DisplayInput {
                modes: vec![(1280, 720), (1920, 1080)],
                borderless_available: true,
                is_full_screen: false,
                screen_borderless: false,
                preferred_back_buffer: (1280, 720),
            },
            ..GInput::default()
        };
        let i = with_g(keyed(), g);
        let f = run_at(&mut s, &i, mode::SETTINGS_DISPLAY, 0, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Resolution: 1280x720"));
        assert_eq!(s.pending_display.width, 1920);
        assert_eq!(s.pending_display.height, 1080);
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));
        // Rows: resolution, borderless, full screen, apply (y 100), back (y 100).
        assert_eq!(f.items.count, 5);
        assert_eq!(f.items.items[3].y_offset, 100);
        assert_eq!(f.items.items[4].y_offset, 100);
    }

    #[test]
    fn display_apply_only_writes_when_the_pending_values_differ() {
        let g = GInput {
            display: DisplayInput { modes: vec![], borderless_available: false, is_full_screen: false, screen_borderless: false, preferred_back_buffer: (800, 600) },
            ..GInput::default()
        };
        let mut i = with_g(keyed(), g);
        i.screen_width = 1920;
        i.screen_height = 1080;
        let mut s = MenuState::default();
        s.pending_display.width = 800;
        s.pending_display.height = 600;
        // Row 2 is the apply row when borderless is not offered (resolution, full screen, apply, back).
        let f = run_at(&mut s, &i, mode::SETTINGS_DISPLAY, 2, false);
        assert!(f.events.iter().any(|e| matches!(e, MenuEvent::ApplyDisplayMode { width: 800, height: 600, .. })));
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::SETTINGS_VIDEO)));
        // The same values as the screen: no apply, but the page still returns.
        let mut s = MenuState::default();
        s.pending_display.width = 1920;
        s.pending_display.height = 1080;
        let f = run_at(&mut s, &i, mode::SETTINGS_DISPLAY, 2, false);
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::ApplyDisplayMode { .. })));
    }

    #[test]
    fn display_full_screen_row_toggles_with_no_sound() {
        let mut s = MenuState::default();
        let g = GInput { display: DisplayInput { modes: vec![], borderless_available: false, ..DisplayInput::default() }, ..GInput::default() };
        let i = with_g(keyed(), g);
        let f = run_at(&mut s, &i, mode::SETTINGS_DISPLAY, 1, false);
        assert!(has(&f, &MenuEvent::ToggleFullScreen));
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::PlaySound(_))));
    }

    #[test]
    fn display_back_takes_the_screen_values_into_the_pending_state() {
        let mut s = MenuState::default();
        s.pending_display.width = 640;
        let g = GInput { display: DisplayInput { modes: vec![], borderless_available: false, screen_borderless: true, preferred_back_buffer: (1920, 1080), ..DisplayInput::default() }, ..GInput::default() };
        let i = with_g(keyed(), g);
        let f = run_at(&mut s, &i, mode::SETTINGS_DISPLAY, 3, false);
        assert_eq!(s.pending_display.width, 1920);
        assert_eq!(s.pending_display.height, 1080);
        assert!(s.pending_display.borderless);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::SETTINGS_VIDEO)));
    }

    #[test]
    fn smart_cursor_toggles_and_opens_the_colour_pages() {
        let mut s = MenuState::default();
        let g = GInput {
            mouse_colour: [10, 20, 30, 255],
            smart_cursor: SmartCursorInput { toggle_mode: true, axe_after_pickaxe: false, blocks_enabled: true, lock_on: LockOnMode::ThreeDS },
            ..GInput::default()
        };
        let i = with_g(keyed(), g);
        let f = run_at(&mut s, &i, mode::SETTINGS_SMART_CURSOR, 0, false);
        assert_eq!(s.menu_mode, mode::MOUSE_COLOUR);
        assert_eq!(s.sel_color, [10, 20, 30, 255]);
        assert!(has(&f, &MenuEvent::PlaySound(10)));

        let f = run_at(&mut s, &i, mode::SETTINGS_SMART_CURSOR, 2, false);
        assert!(has(&f, &MenuEvent::SetOption(MenuOption::SmartCursorToggleMode(false))));
        assert_eq!(f.items.items[2].text.as_deref(), Some("Toggle"));
        let f = run_at(&mut s, &i, mode::SETTINGS_SMART_CURSOR, 3, false);
        assert!(has(&f, &MenuEvent::SetOption(MenuOption::SmartAxeAfterPickaxe(true))));
        assert_eq!(f.items.items[3].text.as_deref(), Some("Pickaxe"));
        let f = run_at(&mut s, &i, mode::SETTINGS_SMART_CURSOR, 5, false);
        assert!(has(&f, &MenuEvent::CycleLockOnMode));
        assert_eq!(f.items.items[5].text.as_deref(), Some("3DS"));
        let f = run_at(&mut s, &i, mode::SETTINGS_SMART_CURSOR, 6, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::SETTINGS)));
    }

    #[test]
    fn colour_page_writes_the_picked_colour_once_and_returns() {
        let mut s = MenuState::default();
        s.sel_color = [1, 2, 3, 4];
        let g = GInput { mouse_colour: [0, 0, 0, 0], ..GInput::default() };
        let i = with_g(keyed(), g);
        let f = run_at(&mut s, &i, mode::MOUSE_COLOUR, -1, false);
        assert!(has(&f, &MenuEvent::SetOption(MenuOption::MouseColour([1, 2, 3, 4]))));
        assert_eq!(f.layout.aux_y2, 320);
        assert!(f.layout.show_colour_picker);
        let mut s2 = MenuState::default();
        s2.sel_color = [1, 2, 3, 4];
        let g = GInput { mouse_colour: [1, 2, 3, 4], ..GInput::default() };
        let i2 = with_g(keyed(), g);
        let f = run_at(&mut s2, &i2, mode::MOUSE_COLOUR, -1, false);
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::SetOption(_))));
        let f = run_at(&mut s2, &i2, mode::MOUSE_COLOUR, 2, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::SETTINGS_SMART_CURSOR)));
    }

    #[test]
    fn border_colour_page_writes_the_border_and_returns_to_the_smart_cursor_page() {
        let mut s = MenuState::default();
        s.sel_color = [9, 9, 9, 9];
        let g = GInput { mouse_border_colour: [0, 0, 0, 0], ..GInput::default() };
        let i = with_g(keyed(), g);
        let f = run_at(&mut s, &i, mode::MOUSE_BORDER_COLOUR, -1, false);
        assert!(has(&f, &MenuEvent::SetOption(MenuOption::MouseBorderColour([9, 9, 9, 9]))));
        assert_eq!(f.items.items[1].text.as_deref(), Some("Border colour"));
    }

    #[test]
    fn page_26_and_28_are_back_rows_and_28_writes_the_parallax() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.cave_parallax = 0.5;
        let f = run_at(&mut s, &i, mode::SETTINGS_PAGE_26, -1, false);
        assert!(f.layout.flag2);
        assert_eq!(f.items.items[1].text.as_deref(), Some("Page 26"));
        let f = run_at(&mut s, &i, mode::SETTINGS_BACKGROUND_SCROLL, -1, false);
        assert!(f.layout.flag3);
        // 1 - round(0.5 * 500) / 500 = 0.5: no write.
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::SetCaveParallax(_))));
        let f = run_at(&mut s, &i, mode::SETTINGS_BACKGROUND_SCROLL, 2, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::SETTINGS_VIDEO)));
    }

    #[test]
    fn map_keys_set_a_row_and_capture_the_pressed_key() {
        let mut s = MenuState::default();
        let g = GInput {
            keys: KeyInput { bindings: Default::default(), map: ["Tab".into(), "M".into(), "Add".into(), "Subtract".into(), "PageUp".into(), "PageDown".into()] },
            ..GInput::default()
        };
        let i = with_g(keyed(), g);
        // The click sets the row; the labels of this frame were drawn before the click (no caret yet).
        let f = run_at(&mut s, &i, mode::MAP_KEYBINDS, 1, false);
        assert_eq!(s.set_key, 1);
        assert_eq!(f.items.items[1].text.as_deref(), Some("FullM"));
        // The next frame shows the caret for the row being set.
        let f = run_at(&mut s, &i, mode::MAP_KEYBINDS, -1, false);
        assert_eq!(f.items.items[1].text.as_deref(), Some("Full_"));
        // A frame with a pressed key writes the name and ends the capture.
        let mut i2 = i.clone();
        i2.g.pressed_key = Some("N".into());
        let f = run_at(&mut s, &i2, mode::MAP_KEYBINDS, -1, false);
        assert!(has(&f, &MenuEvent::SetKeyBinding { name: "cMapFull", key: "N".into() }));
        assert_eq!(s.set_key, -1);
    }

    #[test]
    fn map_keys_reset_and_back() {
        let mut s = MenuState::default();
        let i = keyed();
        let f = run_at(&mut s, &i, mode::MAP_KEYBINDS, 6, false);
        assert!(has(&f, &MenuEvent::ResetMapKeyBindings));
        let f = run_at(&mut s, &i, mode::MAP_KEYBINDS, 7, false);
        assert!(has(&f, &MenuEvent::SetMenuMode(mode::SETTINGS)));
    }

    #[test]
    fn keybinds_capture_none_is_ignored_and_reset_row_works() {
        let mut s = MenuState::default();
        s.set_key = 0;
        let mut i = keyed();
        i.g.pressed_key = Some("None".into());
        let f = run_at(&mut s, &i, mode::KEYBINDS, -1, false);
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::SetKeyBinding { .. })));
        assert_eq!(s.set_key, 0);
        let f = run_at(&mut s, &keyed(), mode::KEYBINDS, 14, false);
        assert!(has(&f, &MenuEvent::ResetKeyBindings));
        assert_eq!(s.set_key, -1);
    }

    #[test]
    fn controls_trash_cycle_and_the_controls_screen() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.settings = MenuSettings { disable_quick_trash: true, ..MenuSettings::default() };
        let f = run_at(&mut s, &i, mode::SETTINGS_CONTROLS, 1, false);
        assert!(has(&f, &MenuEvent::SetOption(MenuOption::QuickTrash { disable_quick_trash: false, disable_left_shift_trash_can: true })));
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_CONTROLS, 2, false);
        assert!(has(&f, &MenuEvent::OpenMenuUiScreen("manage_controls")));
        assert_eq!(s.menu_mode, mode::MENU_UI_STATE);
    }

    #[test]
    fn controls_row_labels_follow_the_settings() {
        let mut s = MenuState::default();
        let mut i = keyed();
        i.settings = MenuSettings { reversed_up_down_armor_set_bonuses: true, disable_quick_trash: true, ..MenuSettings::default() };
        let f = run_at(&mut s, &i, mode::SETTINGS_CONTROLS, -1, false);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Reversed"));
        assert_eq!(f.items.items[1].text.as_deref(), Some("Quick trash"));
        assert_eq!(f.items.count, 4);
    }
}
