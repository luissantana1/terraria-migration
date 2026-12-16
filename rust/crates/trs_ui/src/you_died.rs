//! The death screen (plan 70, 8e1k): vanilla's layer 35 `DrawInterface_35_YouDied` (pristine Main.cs 46257-46329) and
//! `DrawGamepadInstructions` (21753-21781). Ported 1:1 on `trs_render::ui::UiBatch` and `textdraw`; the caller begins the batch.
//!
//! Inputs are caller values (the sim's and the client's, the snapshot does not carry all of them, see the 8e1k status):
//! `dead`, `spectating`, `immuneAlpha` (`GetDeathAlpha`), the lost coins and their string, the respawn timer, the skip blockers
//! (`Player.AllowsRespawnTimerSkip`, Player.cs 39350), the jump trigger, and the localized strings (`Lang`, client-side).
//!
//! The respawn skip (jump on the death screen, `LocalPlayer.SkipRespawnTime()`, `respawnTimer = 1`, and `releaseJump = false`)
//! is an OUT EVENT (`YouDiedOut::skip_respawn_requested`): a player command, a decision for the user, NOT performed here.
//!
//! STOP (VALIDATION_RULES): the skip text `Game.RespawnSkip` ("{InputTrigger_Jump} to skip") has a glyph tag. Vanilla sets
//! `GlyphTagHandler.GlyphsScale` to 1.75 and `GlyphsOffset` to (0, 6 * scale) for it. The port's glyph path fixes the scale at
//! 1 (`textdraw::draw_glyph`), so the skip text is NOT drawn; its layout is computed (the timer moves by it) and the output
//! reports it (`skip_text_not_drawn`). See the 8e1k status.

use trs_render::ui::{UiBatch, UiError};

use crate::textdraw::{draw_string, draw_with_shadow, measure, FontId, TextFonts, TextInput};

const WHITE: [u8; 4] = [255, 255, 255, 255];

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)`: the lerp of the clamped lerp value (Utils.cs).
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = ((value - from_min) / (from_max - from_min)).clamp(0.0, 1.0);
    to_min + (to_max - to_min) * t
}

/// `Player.GetDeathAlpha(Color.Transparent)` (Player.cs 54982): the death colour from `immuneAlpha`, each channel a truncated
/// fraction of it (0.9, 0.5, 0.5, 0.4), alpha clamped to 0..255.
pub fn death_alpha(immune_alpha: i32) -> [u8; 4] {
    let a = immune_alpha as f64;
    let r = (a * 0.9) as i32;
    let g = (a * 0.5) as i32;
    let b = (a * 0.5) as i32;
    let alpha = ((a * 0.4) as i32).clamp(0, 255);
    [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, alpha as u8]
}

/// `(float)(int)(1f + (float)respawnTimer / 60f)`: the seconds of the respawn text (`Game.RespawnInSuffix`).
pub fn respawn_seconds(respawn_timer: i32) -> i32 {
    (1.0f32 + respawn_timer as f32 / 60.0f32) as i32
}

/// `Utils.JustBecameTrue(state, ref holder)` (Utils.cs 1253): true when `state` is true and the holder was released.
pub fn just_became_true(state: bool, holder: &mut bool) -> bool {
    let mut result = false;
    if state {
        if *holder {
            result = true;
        }
        *holder = false;
    } else {
        *holder = true;
    }
    result
}

/// The inputs of `Player.AllowsRespawnTimerSkip` (Player.cs 39350-39380), in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkipBlockers {
    /// `ghost`.
    pub ghost: bool,
    /// `pvpDeath`.
    pub pvp_death: bool,
    /// `deadTime >= DeadSkipLockoutTime` (deadTime is not in the snapshot: the caller's value).
    pub dead_time_lockout_passed: bool,
    /// `NearAnyNPCsThatBlockRespawn()` (the NPC rows: the caller's value).
    pub near_block_npc: bool,
    /// `AnyBossHindersRespawnTime()` (the boss rows: the caller's value).
    pub boss_hinders: bool,
    /// `Main.snowMoon || Main.pumpkinMoon || DD2Event.Ongoing` (the world's event state: the caller's value).
    pub moon_or_event: bool,
}

/// `Player.AllowsRespawnTimerSkip()` (Player.cs 39350).
pub fn allows_respawn_timer_skip(b: &SkipBlockers) -> bool {
    if b.ghost || b.pvp_death {
        return false;
    }
    if !b.dead_time_lockout_passed || b.near_block_npc || b.boss_hinders || b.moon_or_event {
        return false;
    }
    true
}

/// The client-kept death screen values (`_framesWithRespawnSkipAvailable` and `_respawnSkipButtonClickable`, Main.cs statics).
/// They are UI-only and new as client values (listed in the 8e1k status for the user to confirm).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct YouDiedState {
    pub frames_with_skip: i32,
    pub skip_button_clickable: bool,
}

/// `DrawGamepadInstructions` (Main.cs 21753): the gamepad hints of the layer, and the chat and settings gates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GamepadHints<'a> {
    /// `PlayerInput.SettingsForUI.ShowGamepadHints`.
    pub show: bool,
    /// `Main.drawingPlayerChat`.
    pub drawing_player_chat: bool,
    /// `Main.GamepadDisableInstructionsDisplay`.
    pub disable_display: bool,
    /// `PlayerInput.ComposeInstructionsForGamepad()` (the caller composes it).
    pub text: &'a str,
    /// `Main.gameMenu`.
    pub game_menu: bool,
    /// `Main.menuMode == 0`.
    pub menu_mode_zero: bool,
}

/// The per-frame inputs of the death screen (`DrawInterface_35_YouDied`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YouDiedIn<'a> {
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen: [i32; 2],
    /// `LocalPlayer.dead`.
    pub dead: bool,
    /// `LocalPlayer.spectating` (-1 when not spectating).
    pub spectating: i32,
    /// `player.immuneAlpha` (the snapshot's `immune_alpha`), for `GetDeathAlpha`.
    pub immune_alpha: i32,
    /// `LocalPlayer.lostCoins` (record only, not in the snapshot: a caller value).
    pub lost_coins: i32,
    /// `Language.GetTextValue("Game.DroppedCoins", lostCoinString)` (the caller's localized text).
    pub dropped_coins_text: &'a str,
    /// `Lang.inter[38]` (the death text, localized).
    pub death_text: &'a str,
    /// `player.respawnTimer` (record only, not in the snapshot: a caller value).
    pub respawn_timer: i32,
    /// `Language.GetTextValue("Game.RespawnInSuffix", respawn_seconds(respawnTimer))` (the caller's localized text).
    pub respawn_in_text: &'a str,
    /// The skip blockers of `Player.AllowsRespawnTimerSkip`.
    pub skip: SkipBlockers,
    /// `PlayerInput.Triggers.Current.Jump` (the jump trigger this frame).
    pub jump: bool,
    /// `DrawGamepadInstructions` (called when `ShowGamepadHints`).
    pub gamepad: GamepadHints<'a>,
}

/// One text draw of the layer (the draw record: the font, the text, the position, the colour and the scale).
#[derive(Clone, Debug, PartialEq)]
pub struct TextDraw {
    pub font: FontId,
    pub text: String,
    pub pos: [f32; 2],
    pub color: [u8; 4],
    pub scale: f32,
}

/// What vanilla writes besides the draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct YouDiedOut {
    /// The layer drew (false when the player is not dead).
    pub drawn: bool,
    /// The text draws, in vanilla's order.
    pub texts: Vec<TextDraw>,
    /// OUT EVENT: the skip was requested (`LocalPlayer.SkipRespawnTime()` and `releaseJump = false`). NOT performed here.
    pub skip_respawn_requested: bool,
    /// The skip text was NOT drawn (the STOP: glyph scale 1.75 is not in the port's glyph path). Its layout was computed.
    pub skip_text_not_drawn: bool,
    /// `PlayerInput.AllowExecutionOfGamepadInstructions = false` (set when the hints are not gated off).
    pub gamepad_execution_cleared: bool,
    /// A text had a blocked tag (`ChatError`): nothing was drawn for that text.
    pub blocked_text: bool,
}

fn text(
    batch: &mut UiBatch,
    fonts: &TextFonts,
    out: &mut YouDiedOut,
    font: FontId,
    value: &str,
    pos: [f32; 2],
    color: [u8; 4],
    scale: f32,
) -> Result<(), UiError> {
    draw_string(batch, fonts, font, &u16s(value), pos, color, [0.0, 0.0], [scale, scale])?;
    out.texts.push(TextDraw { font, text: value.to_string(), pos, color, scale });
    Ok(())
}

/// `DrawGamepadInstructions` (Main.cs 21753-21781): the gate, the clear of the execution flag, and the shadowed text at
/// (12, screenHeight - 35), 55 in a game menu, plus 32 in the menu mode 0.
fn draw_gamepad(batch: &mut UiBatch, fonts: &TextFonts, screen_h: i32, g: &GamepadHints, input: &TextInput, out: &mut YouDiedOut) -> Result<(), UiError> {
    if g.drawing_player_chat || !g.show {
        return Ok(());
    }
    // `AllowExecutionOfGamepadInstructions = false` runs before the display gate (Main.cs 21759).
    out.gamepad_execution_cleared = true;
    if g.disable_display || g.text.is_empty() {
        return Ok(());
    }
    let mut num = 35.0f32;
    if g.game_menu {
        num = 55.0;
    }
    if g.menu_mode_zero {
        num += 32.0;
    }
    let pos = [12.0f32, screen_h as f32 - num];
    // `DrawColorCodedStringWithShadow(..., White, 0, Zero, scale 1, maxWidth -1, spread num2 * 2 = 2)`.
    match draw_with_shadow(batch, fonts, FontId::MouseText, &u16s(g.text), pos, WHITE, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, input)? {
        Ok(()) => {}
        // A blocked tag (`ChatError`): nothing is drawn for the text, and the output says so.
        Err(_) => out.blocked_text = true,
    }
    out.texts.push(TextDraw { font: FontId::MouseText, text: g.text.to_string(), pos, color: WHITE, scale: 1.0 });
    Ok(())
}

/// `DrawInterface_35_YouDied` (Main.cs 46257-46329). Draws into the open batch.
pub fn draw_you_died(batch: &mut UiBatch, fonts: &TextFonts, state: &mut YouDiedState, i: &YouDiedIn, input: &TextInput) -> Result<YouDiedOut, UiError> {
    let mut out = YouDiedOut::default();
    if !i.dead {
        return Ok(out);
    }
    out.drawn = true;
    // `(float)(screenWidth / 2)`: an integer division, as vanilla.
    let cx = (i.screen[0] / 2) as f32;
    let cy = (i.screen[1] / 2) as f32;
    let death = death_alpha(i.immune_alpha);
    let mut num = -60.0f32;
    if i.spectating < 0 {
        let m = measure(fonts, FontId::DeathText, &u16s(i.death_text));
        text(batch, fonts, &mut out, FontId::DeathText, i.death_text, [cx - m[0] / 2.0, cy + num], death, 1.0)?;
        if i.lost_coins > 0 {
            num += 50.0;
            let m = measure(fonts, FontId::MouseText, &u16s(i.dropped_coins_text));
            text(batch, fonts, &mut out, FontId::MouseText, i.dropped_coins_text, [cx - m[0] / 2.0, cy + num], death, 1.0)?;
            num -= 26.0;
        }
    } else {
        num += 24.0;
    }
    let num2 = 0.7f32;
    // `Utils.JustBecameTrue(Triggers.Current.Jump, ref _respawnSkipButtonClickable)`: computed on every dead frame.
    let flag = just_became_true(i.jump, &mut state.skip_button_clickable);
    if allows_respawn_timer_skip(&i.skip) {
        state.frames_with_skip += 1;
        let num4 = remap(state.frames_with_skip as f32, 0.0, 60.0, 0.0, 1.0);
        let num3 = remap(num4, 0.0, 1.0, 70.0, 20.0);
        num += num3 * num4;
        // The skip text's layout is in the timer's position above; its draw is NOT done (the STOP, see the module note).
        out.skip_text_not_drawn = true;
        if flag {
            // `releaseJump = false` and `SkipRespawnTime()` (respawnTimer = 1): a player command, an OUT EVENT only.
            out.skip_respawn_requested = true;
        }
    } else {
        state.frames_with_skip = 0;
    }
    if i.respawn_timer > 1 {
        num += 70.0;
        let m = measure(fonts, FontId::DeathText, &u16s(i.respawn_in_text));
        text(batch, fonts, &mut out, FontId::DeathText, i.respawn_in_text, [cx - m[0] * num2 / 2.0, cy + num], death, num2)?;
    }
    if i.gamepad.show {
        draw_gamepad(batch, fonts, i.screen[1], &i.gamepad, input, &mut out)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_text::test_support::{assets, fonts};
    use trs_render::ui::UiCall;
    use trs_render::{Blend, SpriteSampler};

    const SCREEN: [i32; 2] = [800, 600];

    fn input() -> TextInput {
        TextInput { pulse: 0, mouse: [0.0, 0.0], glyph_time: 0.0 }
    }

    fn base<'a>() -> YouDiedIn<'a> {
        YouDiedIn {
            screen: SCREEN,
            dead: true,
            spectating: -1,
            immune_alpha: 255,
            lost_coins: 0,
            dropped_coins_text: "Dropped 5 copper",
            death_text: "You died",
            respawn_timer: 600,
            respawn_in_text: "Respawn in 11",
            skip: SkipBlockers::default(),
            jump: false,
            gamepad: GamepadHints { show: false, drawing_player_chat: false, disable_display: false, text: "", game_menu: false, menu_mode_zero: false },
        }
    }

    /// Runs the layer on a fresh batch and returns the output, the state and the number of texture draws of the batch.
    fn run(i: &YouDiedIn, st: &mut YouDiedState) -> (YouDiedOut, usize) {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let out = draw_you_died(&mut batch, &f, st, i, &input()).unwrap();
        batch.end().unwrap();
        let n = batch.calls().iter().filter(|c| matches!(c, UiCall::Text { .. } | UiCall::Texture { .. })).count();
        (out, n)
    }

    #[test]
    fn death_alpha_is_the_truncated_fractions_of_immune_alpha() {
        assert_eq!(death_alpha(255), [229, 127, 127, 102]);
        assert_eq!(death_alpha(0), [0, 0, 0, 0]);
    }

    #[test]
    fn respawn_seconds_rounds_down_like_the_int_cast() {
        assert_eq!(respawn_seconds(600), 11);
        assert_eq!(respawn_seconds(1), 1);
        assert_eq!(respawn_seconds(0), 1);
    }

    #[test]
    fn just_became_true_is_the_release_then_press_edge() {
        let mut holder = false;
        assert!(!just_became_true(true, &mut holder), "a press with no earlier release is not an edge");
        assert!(!just_became_true(false, &mut holder));
        assert!(just_became_true(true, &mut holder));
        assert!(!just_became_true(true, &mut holder), "held down is not an edge again");
    }

    #[test]
    fn normal_timer_draws_the_death_text_and_the_respawn_timer() {
        // Dead, no coins, the timer at 600 (11 seconds), no skip (the dead time lockout is not passed).
        let i = base();
        let mut st = YouDiedState::default();
        let (out, _) = run(&i, &mut st);
        assert!(out.drawn);
        assert_eq!(out.texts.len(), 2, "{:?}", out.texts);
        // The death text: DeathText, scale 1, at (400 - w / 2, 300 - 60).
        let d = &out.texts[0];
        assert_eq!((d.font, d.text.as_str(), d.scale), (FontId::DeathText, "You died", 1.0));
        assert_eq!(d.pos[1], 240.0);
        assert_eq!(d.color, death_alpha(255));
        // The respawn text: 70 more after the skip block (no skip: num is -60 + 70 = 10), at scale 0.7.
        let r = &out.texts[1];
        assert_eq!((r.font, r.text.as_str(), r.scale), (FontId::DeathText, "Respawn in 11", 0.7));
        assert_eq!(r.pos[1], 310.0);
        assert!(!out.skip_respawn_requested && !out.skip_text_not_drawn);
        assert_eq!(st.frames_with_skip, 0);
    }

    #[test]
    fn lost_coins_add_the_dropped_line_and_move_the_timer() {
        // The dropped coins line (MouseText, scale 1) at -60 + 50 = -10, then num = -36, and the timer at -36 + 70 = 34.
        let mut i = base();
        i.lost_coins = 5;
        let mut st = YouDiedState::default();
        let (out, _) = run(&i, &mut st);
        assert_eq!(out.texts.len(), 3, "{:?}", out.texts);
        assert_eq!(out.texts[0].pos[1], 240.0);
        assert_eq!((out.texts[1].font, out.texts[1].scale), (FontId::MouseText, 1.0));
        assert_eq!(out.texts[1].text, "Dropped 5 copper");
        assert_eq!(out.texts[1].pos[1], 290.0);
        assert_eq!(out.texts[2].pos[1], 334.0);
    }

    #[test]
    fn pvp_death_blocks_the_skip_so_a_jump_requests_nothing() {
        // Pvp death: AllowsRespawnTimerSkip is false, so the jump edge is not a skip request, and no skip layout runs.
        let mut i = base();
        i.skip = SkipBlockers { pvp_death: true, dead_time_lockout_passed: true, ..SkipBlockers::default() };
        let mut st = YouDiedState::default();
        i.jump = false;
        run(&i, &mut st);
        i.jump = true;
        let (out, _) = run(&i, &mut st);
        assert!(!out.skip_respawn_requested);
        assert!(!out.skip_text_not_drawn);
        assert_eq!(out.texts.len(), 2);
        assert_eq!(st.frames_with_skip, 0);
    }

    #[test]
    fn skip_available_requests_the_skip_on_a_jump_edge_and_does_not_draw_its_text() {
        // Frame 1: released. Frame 2: the jump edge: the skip is requested (an OUT EVENT), the skip text is not drawn.
        let mut i = base();
        i.skip = SkipBlockers { dead_time_lockout_passed: true, ..SkipBlockers::default() };
        let mut st = YouDiedState::default();
        let (first, _) = run(&i, &mut st);
        assert!(!first.skip_respawn_requested);
        assert!(first.skip_text_not_drawn);
        i.jump = true;
        let (out, _) = run(&i, &mut st);
        assert!(out.skip_respawn_requested);
        assert_eq!(st.frames_with_skip, 2, "the state counts the allowed frames: frame 1 and frame 2");
        // Only the death and the timer texts: the skip text is never in the record.
        assert!(out.texts.iter().all(|t| t.text != "{InputTrigger_Jump} to skip"));
        assert_eq!(out.texts.len(), 2);
    }

    #[test]
    fn spectating_skips_the_death_line_and_the_gamepad_hint_is_cleared() {
        // Spectating (>= 0): no death or coin line; the layout starts at -60 + 24. The gamepad hint is drawn at the bottom.
        let mut i = base();
        i.spectating = 3;
        i.gamepad = GamepadHints { show: true, drawing_player_chat: false, disable_display: false, text: "A Select", game_menu: false, menu_mode_zero: false };
        let mut st = YouDiedState::default();
        let (out, _) = run(&i, &mut st);
        assert!(out.gamepad_execution_cleared);
        assert_eq!(out.texts[0].text, "Respawn in 11");
        assert_eq!(out.texts[0].pos[1], 300.0 - 36.0 + 70.0);
        let g = out.texts.last().unwrap();
        assert_eq!((g.font, g.text.as_str()), (FontId::MouseText, "A Select"));
        assert_eq!(g.pos, [12.0, 600.0 - 35.0]);
    }

    #[test]
    fn not_dead_draws_nothing_and_keeps_the_state() {
        let mut i = base();
        i.dead = false;
        i.jump = true;
        let mut st = YouDiedState { frames_with_skip: 9, skip_button_clickable: true };
        let (out, n) = run(&i, &mut st);
        assert!(!out.drawn && out.texts.is_empty() && n == 0);
        assert_eq!(st, YouDiedState { frames_with_skip: 9, skip_button_clickable: true });
    }
}
