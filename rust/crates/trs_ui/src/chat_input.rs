//! The chat input as a pure state machine (8e2j). Pristine: `Main.DoUpdate_HandleChat` (Main.cs 18498-18570, run
//! before the Enter toggle, Main.cs 17353-17354), `Main.DoUpdate_Enter_ToggleChat` (18463-18479), `OpenPlayerChat`
//! and `ClosePlayerChat` (18481-18495). The keyboard text itself (`GetInputText`, 20212-20317) is the platform's and
//! reaches this module as a caller closure (8e2 scope, decision 8 / 9).
//!
//! Each frame the caller fills `InputEvents` and calls `step`. The machine changes `ChatInputState` (client-kept UI
//! values, listed below) and returns `ChatInputOut::events`. Every effect outside the state is an event:
//! - `PlaySound(id)`: `SoundEngine.PlaySound` (10 open, 12 edit, 11 send);
//! - `ScrollMonitor(n)` / `ResetMonitorScroll`: `chatMonitor.Offset(n)` / `chatMonitor.ResetOffset()` (`ChatMonitor`);
//! - `SendChat(text)`: the text that `DoUpdate_HandleChat` hands to `ChatManager.Commands.CreateOutgoingMessage` and
//!   then to `ChatHelper.SendChatMessageFromClient` (netMode 1) or `ProcessIncomingMessage` (netMode 0). The send is an
//!   OUT EVENT only: no command kind is added here (8e2 scope, decision 1);
//! - `ClearPlayerReleases`: `player[myPlayer].releaseHook = false; releaseThrow = false` (ClosePlayerChat);
//! - `SetWritingText(b)`: `PlayerInput.WritingText` (ClosePlayerChat sets it false).
//!
//! Client-kept values (UI only, never in the snapshot): `drawing_player_chat` (decision 4 of 8e2, to confirm),
//! `chat_text` (`Main.chatText`), `chat_release` (`Main.chatRelease`), and the three mirrors of platform flags that the
//! previous `GetInputText` call left behind: `input_text_enter`, `input_text_escape` (`Main.inputTextEnter/Escape`,
//! shared with the sign and other text UI) and `ime_composition_active` (`Main.imeCompositionActive`).
//!
//! Caller inputs per frame: `ChatGates` (the game-state gates), `ChatKeys` (the held keys), the chat width limit
//! (`chat_monitor::chat_line_width_limit`), a text-width function (`ChatManager.GetStringSize(MouseText, s, One).X`),
//! and the `get_input_text` closure (`GetInputText`, which returns `None` where vanilla returns early without touching
//! the flags, i.e. `FocusHelper.AllowInputProcessing` false).

/// `SoundEngine.PlaySound(10)`: the chat opens (Main.cs 18472).
pub const SOUND_OPEN: u16 = 10;
/// `SoundEngine.PlaySound(12)`: the text was edited or trimmed (Main.cs 18559).
pub const SOUND_EDIT: u16 = 12;
/// `SoundEngine.PlaySound(11)`: the chat text was submitted (Main.cs 18569).
pub const SOUND_SEND: u16 = 11;

/// The result of `GetInputText` for one call (the platform's text input, a caller value).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextEdit {
    /// The returned text.
    pub text: Vec<u16>,
    /// `inputTextEnter` (the Enter key was typed in this call).
    pub enter: bool,
    /// `inputTextEscape` (the Escape key was typed in this call).
    pub escape: bool,
    /// `imeCompositionActive` (`!string.IsNullOrEmpty(CompositionString)`).
    pub composing: bool,
}

/// The client-kept chat input state (see the module doc for each value's origin).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatInputState {
    /// `Main.drawingPlayerChat`: the chat box is open.
    pub drawing_player_chat: bool,
    /// `Main.chatText`: the text being typed.
    pub chat_text: Vec<u16>,
    /// `Main.chatRelease`: the Enter key was released since the last open or submit.
    pub chat_release: bool,
    /// `Main.inputTextEnter` as left by the last `GetInputText`.
    pub input_text_enter: bool,
    /// `Main.inputTextEscape` as left by the last `GetInputText` (or cleared by `clrInput`).
    pub input_text_escape: bool,
    /// `Main.imeCompositionActive` as left by the last `GetInputText`.
    pub ime_composition_active: bool,
}

/// The game-state gates read by the open and handle rules (caller inputs, per frame).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChatGates {
    /// `CurrentInputTextTakerOverride != null`.
    pub text_taker_override: bool,
    /// `editSign`.
    pub edit_sign: bool,
    /// `editChest`.
    pub edit_chest: bool,
    /// `CaptureManager.Instance.Active`.
    pub capture_active: bool,
    /// `ingameOptionsWindow`.
    pub ingame_options_window: bool,
    /// `gameMenu`.
    pub game_menu: bool,
    /// `inFancyUI`.
    pub in_fancy_ui: bool,
    /// `menuChat`.
    pub menu_chat: bool,
    /// `PlayerInput.UsingGamepad`.
    pub using_gamepad: bool,
    /// `DebugOptions.ForceGamepad`.
    pub force_gamepad: bool,
}

/// The keys read by the chat rules, held this frame (`keyState.IsKeyDown`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChatKeys {
    pub enter: bool,
    pub left_alt: bool,
    pub right_alt: bool,
    pub escape: bool,
    pub up: bool,
    pub down: bool,
}

/// Everything `step` reads from the caller for one frame.
pub struct InputEvents<'a> {
    pub gates: ChatGates,
    pub keys: ChatKeys,
    /// `ChatLineWidthLimit` (`chat_monitor::chat_line_width_limit`).
    pub chat_line_width_limit: i32,
    /// `ChatManager.GetStringSize(FontAssets.MouseText.Value, s, Vector2.One).X`.
    pub text_width: &'a dyn Fn(&[u16]) -> f32,
    /// `GetInputText(oldString)`: called only where vanilla calls it (chat open, after the escape rule).
    pub get_input_text: &'a dyn Fn(&[u16]) -> Option<TextEdit>,
}

/// One effect the caller must apply (see the module doc).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatInputEvent {
    PlaySound(u16),
    ScrollMonitor(i32),
    ResetMonitorScroll,
    SendChat(Vec<u16>),
    ClearPlayerReleases,
    SetWritingText(bool),
}

/// The output of one `step`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatInputOut {
    pub events: Vec<ChatInputEvent>,
}

/// `Utils.TrimUserString(s, length)` on UTF-16 units: a cut that would leave a lone high surrogate drops it too.
/// A negative length is not reached by the trim loop at real widths (see the gap in the 8e2j status).
fn trim_user_string(s: &[u16], length: i64) -> Vec<u16> {
    if (s.len() as i64) <= length {
        return s.to_vec();
    }
    let mut len = length.max(0) as usize;
    if len > 0 && (0xD800..=0xDBFF).contains(&s[len - 1]) {
        len -= 1;
    }
    s[..len].to_vec()
}

/// `OpenPlayerChat()` (Main.cs 18481-18488): only without a text-taker override; `clrInput` clears the escape flag
/// (its `keyCount` reset is the platform's).
fn open_player_chat(state: &mut ChatInputState, gates: &ChatGates) {
    if !gates.text_taker_override {
        state.drawing_player_chat = true;
        state.input_text_escape = false;
    }
}

/// `ClosePlayerChat()` (Main.cs 18490-18496).
fn close_player_chat(state: &mut ChatInputState, out: &mut ChatInputOut) {
    state.drawing_player_chat = false;
    out.events.push(ChatInputEvent::SetWritingText(false));
    out.events.push(ChatInputEvent::ClearPlayerReleases);
}

/// The trim loop of `DoUpdate_HandleChat` (Main.cs 18538-18546): while the text is wider than `limit - 10`, cut by
/// `max(0, (int)(x - num) / 100) + 1` characters. The loop stops early on an empty string, which vanilla would not
/// reach at real widths (it would throw on the negative `Substring`).
fn trim_to_width(text: &mut Vec<u16>, limit: i32, width: &dyn Fn(&[u16]) -> f32) {
    let num = (limit - 10) as f32;
    let mut x = width(text);
    while x > num {
        if text.is_empty() {
            break;
        }
        let num2 = (((x - num) as i32) / 100).max(0) as i64;
        *text = trim_user_string(text, text.len() as i64 - 1 - num2);
        x = width(text);
    }
}

/// `DoUpdate_HandleChat` (Main.cs 18498-18570).
fn handle_chat(state: &mut ChatInputState, input: &InputEvents, out: &mut ChatInputOut) {
    let g = &input.gates;
    if g.text_taker_override {
        state.drawing_player_chat = false;
        return;
    }
    if g.edit_sign {
        state.drawing_player_chat = false;
    }
    if g.using_gamepad && !g.force_gamepad {
        state.drawing_player_chat = false;
    }
    if !state.drawing_player_chat {
        out.events.push(ChatInputEvent::ResetMonitorScroll);
        return;
    }
    if !state.ime_composition_active {
        let lines_offset = if input.keys.up {
            1
        } else if input.keys.down {
            -1
        } else {
            0
        };
        out.events.push(ChatInputEvent::ScrollMonitor(lines_offset));
    }
    if state.input_text_escape && !state.ime_composition_active {
        state.drawing_player_chat = false;
    }
    // Vanilla keeps going after the escape rule: the text, the sound and the Enter submit still run.
    let before = state.chat_text.clone();
    if let Some(edit) = (input.get_input_text)(&before) {
        state.chat_text = edit.text;
        state.input_text_enter = edit.enter;
        state.input_text_escape = edit.escape;
        state.ime_composition_active = edit.composing;
    }
    if before != state.chat_text {
        let mut text = state.chat_text.clone();
        trim_to_width(&mut text, input.chat_line_width_limit, input.text_width);
        state.chat_text = text;
    }
    if before != state.chat_text {
        out.events.push(ChatInputEvent::PlaySound(SOUND_EDIT));
    }
    if !state.input_text_enter || !state.chat_release {
        return;
    }
    // The text goes to the caller, which runs the debug commands first and then the outgoing-message path (8e2l).
    if !state.chat_text.is_empty() {
        out.events.push(ChatInputEvent::SendChat(state.chat_text.clone()));
    }
    state.chat_text.clear();
    close_player_chat(state, out);
    state.chat_release = false;
    out.events.push(ChatInputEvent::PlaySound(SOUND_SEND));
}

/// `DoUpdate_Enter_ToggleChat` (Main.cs 18463-18479): Enter opens the chat when it was released, and Alt+Enter is
/// not a toggle (it counts as a release).
fn enter_toggle(state: &mut ChatInputState, input: &InputEvents, out: &mut ChatInputOut) {
    let g = &input.gates;
    let k = &input.keys;
    if k.enter && !k.left_alt && !k.right_alt {
        if state.chat_release
            && !state.drawing_player_chat
            && !g.edit_sign
            && !g.edit_chest
            && !g.capture_active
            && !g.ingame_options_window
            && ((!g.game_menu && !g.in_fancy_ui) || g.menu_chat)
            && !k.escape
        {
            out.events.push(ChatInputEvent::PlaySound(SOUND_OPEN));
            open_player_chat(state, g);
            state.chat_text.clear();
        }
        state.chat_release = false;
    } else {
        state.chat_release = true;
    }
}

/// One frame of the chat input: `DoUpdate_HandleChat`, then `DoUpdate_Enter_ToggleChat` (the vanilla order, Main.cs
/// 17353-17354).
pub fn step(state: &mut ChatInputState, input: &InputEvents) -> ChatInputOut {
    let mut out = ChatInputOut::default();
    handle_chat(state, input, &mut out);
    enter_toggle(state, input, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character is 10 px wide (the fixture; the real widths come from the font in the caller).
    fn width10(s: &[u16]) -> f32 {
        s.len() as f32 * 10.0
    }

    /// `GetInputText` fixture: the typed text is appended, with the given flags.
    fn typed(extra: &str, enter: bool, escape: bool) -> impl Fn(&[u16]) -> Option<TextEdit> + '_ {
        move |old: &[u16]| {
            let mut t = old.to_vec();
            t.extend(extra.encode_utf16());
            Some(TextEdit { text: t, enter, escape, composing: false })
        }
    }

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn run(
        state: &mut ChatInputState,
        gates: ChatGates,
        keys: ChatKeys,
        limit: i32,
        get: &dyn Fn(&[u16]) -> Option<TextEdit>,
    ) -> Vec<ChatInputEvent> {
        let input = InputEvents {
            gates,
            keys,
            chat_line_width_limit: limit,
            text_width: &width10,
            get_input_text: get,
        };
        step(state, &input).events
    }

    fn none(_: &[u16]) -> Option<TextEdit> {
        None
    }

    /// The events without the monitor scroll (every open frame emits `ScrollMonitor`, 0 when no arrow key is held).
    fn no_scroll(ev: Vec<ChatInputEvent>) -> Vec<ChatInputEvent> {
        ev.into_iter().filter(|e| !matches!(e, ChatInputEvent::ScrollMonitor(_))).collect()
    }

    #[test]
    fn enter_opens_the_chat_after_a_release_and_clears_the_text() {
        let mut st = ChatInputState { chat_text: units("old"), chat_release: true, ..Default::default() };
        let keys = ChatKeys { enter: true, ..Default::default() };
        let ev = run(&mut st, ChatGates::default(), keys, 1000, &none);
        assert!(st.drawing_player_chat);
        assert!(st.chat_text.is_empty());
        assert!(!st.chat_release);
        assert_eq!(ev, vec![ChatInputEvent::ResetMonitorScroll, ChatInputEvent::PlaySound(SOUND_OPEN)]);
    }

    #[test]
    fn held_enter_without_release_does_not_open_and_alt_enter_is_a_release() {
        let mut st = ChatInputState { chat_release: false, ..Default::default() };
        let held = ChatKeys { enter: true, ..Default::default() };
        run(&mut st, ChatGates::default(), held, 1000, &none);
        assert!(!st.drawing_player_chat);
        assert!(!st.chat_release);
        // Enter released: the next Enter may open.
        run(&mut st, ChatGates::default(), ChatKeys::default(), 1000, &none);
        assert!(st.chat_release);
        let alt = ChatKeys { enter: true, left_alt: true, ..Default::default() };
        run(&mut st, ChatGates::default(), alt, 1000, &none);
        assert!(!st.drawing_player_chat, "Alt+Enter does not open");
        assert!(st.chat_release, "Alt+Enter counts as a release");
    }

    #[test]
    fn open_gates_block_the_open() {
        for gates in [
            ChatGates { edit_sign: true, ..Default::default() },
            ChatGates { edit_chest: true, ..Default::default() },
            ChatGates { capture_active: true, ..Default::default() },
            ChatGates { ingame_options_window: true, ..Default::default() },
            ChatGates { game_menu: true, ..Default::default() },
            ChatGates { in_fancy_ui: true, ..Default::default() },
        ] {
            let mut st = ChatInputState { chat_release: true, ..Default::default() };
            let keys = ChatKeys { enter: true, ..Default::default() };
            run(&mut st, gates, keys, 1000, &none);
            assert!(!st.drawing_player_chat, "{gates:?}");
        }
        // menuChat lets the chat open in the game menu.
        let mut st = ChatInputState { chat_release: true, ..Default::default() };
        let gates = ChatGates { game_menu: true, menu_chat: true, ..Default::default() };
        run(&mut st, gates, ChatKeys { enter: true, ..Default::default() }, 1000, &none);
        assert!(st.drawing_player_chat);
    }

    #[test]
    fn a_text_taker_override_closes_and_blocks_the_open() {
        let mut st = ChatInputState { drawing_player_chat: true, ..Default::default() };
        let gates = ChatGates { text_taker_override: true, ..Default::default() };
        let ev = run(&mut st, gates, ChatKeys::default(), 1000, &none);
        assert!(!st.drawing_player_chat);
        assert!(ev.is_empty(), "no scroll and no reset: the handle returns first");
        let mut closed = ChatInputState { chat_release: true, ..Default::default() };
        run(&mut closed, gates, ChatKeys { enter: true, ..Default::default() }, 1000, &none);
        assert!(!closed.drawing_player_chat);
    }

    #[test]
    fn gamepad_closes_unless_forced() {
        let mut st = ChatInputState { drawing_player_chat: true, ..Default::default() };
        let gates = ChatGates { using_gamepad: true, ..Default::default() };
        run(&mut st, gates, ChatKeys::default(), 1000, &none);
        assert!(!st.drawing_player_chat);
        let mut forced = ChatInputState { drawing_player_chat: true, ..Default::default() };
        let gates = ChatGates { using_gamepad: true, force_gamepad: true, ..Default::default() };
        run(&mut forced, gates, ChatKeys::default(), 1000, &none);
        assert!(forced.drawing_player_chat);
    }

    #[test]
    fn closed_chat_resets_the_monitor_scroll_and_reads_no_text() {
        let mut st = ChatInputState::default();
        let called = std::cell::Cell::new(false);
        let get = |_: &[u16]| -> Option<TextEdit> {
            called.set(true);
            None
        };
        let ev = run(&mut st, ChatGates::default(), ChatKeys { up: true, ..Default::default() }, 1000, &get);
        assert_eq!(ev, vec![ChatInputEvent::ResetMonitorScroll]);
        assert!(!called.get(), "GetInputText is not called while closed");
    }

    #[test]
    fn up_and_down_scroll_one_line_and_ime_blocks_the_scroll() {
        let mut st = ChatInputState { drawing_player_chat: true, ..Default::default() };
        let up = ChatKeys { up: true, ..Default::default() };
        let down = ChatKeys { down: true, ..Default::default() };
        let ev = run(&mut st, ChatGates::default(), up, 1000, &none);
        assert_eq!(ev[0], ChatInputEvent::ScrollMonitor(1));
        let ev = run(&mut st, ChatGates::default(), down, 1000, &none);
        assert_eq!(ev[0], ChatInputEvent::ScrollMonitor(-1));
        let ev = run(&mut st, ChatGates::default(), ChatKeys { up: true, down: true, ..Default::default() }, 1000, &none);
        assert_eq!(ev[0], ChatInputEvent::ScrollMonitor(1), "Up wins over Down");
        st.ime_composition_active = true;
        let ev = run(&mut st, ChatGates::default(), up, 1000, &none);
        assert!(!ev.iter().any(|e| matches!(e, ChatInputEvent::ScrollMonitor(_))));
    }

    #[test]
    fn typing_emits_the_edit_sound_and_send_on_enter_closes_the_chat() {
        let mut st = ChatInputState { drawing_player_chat: true, chat_release: true, ..Default::default() };
        let t = typed("hi", false, false);
        let ev = run(&mut st, ChatGates::default(), ChatKeys::default(), 1000, &t);
        assert_eq!(st.chat_text, units("hi"));
        assert_eq!(no_scroll(ev), vec![ChatInputEvent::PlaySound(SOUND_EDIT)]);
        let e = typed("", true, false);
        let ev = run(&mut st, ChatGates::default(), ChatKeys { enter: true, ..Default::default() }, 1000, &e);
        assert_eq!(
            no_scroll(ev),
            vec![
                ChatInputEvent::SendChat(units("hi")),
                ChatInputEvent::SetWritingText(false),
                ChatInputEvent::ClearPlayerReleases,
                ChatInputEvent::PlaySound(SOUND_SEND),
            ]
        );
        assert!(!st.drawing_player_chat);
        assert!(st.chat_text.is_empty());
        assert!(!st.chat_release);
    }

    #[test]
    fn enter_on_an_empty_line_closes_without_a_send() {
        let mut st = ChatInputState { drawing_player_chat: true, chat_release: true, ..Default::default() };
        let e = typed("", true, false);
        let ev = run(&mut st, ChatGates::default(), ChatKeys { enter: true, ..Default::default() }, 1000, &e);
        assert!(!ev.iter().any(|e| matches!(e, ChatInputEvent::SendChat(_))));
        assert_eq!(ev.last(), Some(&ChatInputEvent::PlaySound(SOUND_SEND)));
        assert!(!st.drawing_player_chat);
    }

    #[test]
    fn enter_held_from_the_open_press_does_not_send() {
        // The Enter that opened the chat leaves chat_release false, so the same frame's submit does not run.
        let mut st = ChatInputState { chat_release: true, ..Default::default() };
        let e = typed("", true, false);
        let ev = run(&mut st, ChatGates::default(), ChatKeys { enter: true, ..Default::default() }, 1000, &e);
        assert!(st.drawing_player_chat);
        assert!(!ev.iter().any(|e| matches!(e, ChatInputEvent::SendChat(_))));
    }

    #[test]
    fn the_trim_cuts_to_the_width_limit_minus_ten() {
        // Limit 100: the text may be 90 px wide. 20 characters (200 px) are cut to 9 (90 px).
        let mut st = ChatInputState { drawing_player_chat: true, ..Default::default() };
        let long = "abcdefghijklmnopqrst";
        let t = typed(long, false, false);
        let ev = run(&mut st, ChatGates::default(), ChatKeys::default(), 100, &t);
        assert_eq!(st.chat_text, units("abcdefghi"));
        assert_eq!(no_scroll(ev), vec![ChatInputEvent::PlaySound(SOUND_EDIT)]);
    }

    #[test]
    fn the_trim_drops_a_lone_high_surrogate_at_the_cut() {
        // Two characters and one surrogate pair (2 units): a cut that ends on the high half moves back past it.
        let mut text: Vec<u16> = units("ab");
        text.extend("\u{1F600}".encode_utf16());
        let trimmed = trim_user_string(&text, 3);
        assert_eq!(trimmed, units("ab"));
    }

    #[test]
    fn escape_closes_but_the_enter_submit_of_the_same_frame_still_runs() {
        // Vanilla does not return after the escape rule: the Enter branch below it still submits.
        let mut st = ChatInputState {
            drawing_player_chat: true,
            chat_release: true,
            input_text_escape: true,
            chat_text: units("x"),
            ..Default::default()
        };
        let e = typed("", true, false);
        let ev = run(&mut st, ChatGates::default(), ChatKeys::default(), 1000, &e);
        assert!(ev.contains(&ChatInputEvent::SendChat(units("x"))));
        assert!(!st.drawing_player_chat);
    }

    #[test]
    fn escape_alone_closes_without_a_send() {
        let mut st = ChatInputState {
            drawing_player_chat: true,
            chat_release: true,
            input_text_escape: true,
            chat_text: units("x"),
            ..Default::default()
        };
        let e = typed("", false, true);
        let ev = run(&mut st, ChatGates::default(), ChatKeys::default(), 1000, &e);
        assert!(!st.drawing_player_chat);
        assert!(!ev.iter().any(|e| matches!(e, ChatInputEvent::SendChat(_))));
    }

    #[test]
    fn a_platform_none_leaves_the_flags_and_the_text_alone() {
        let mut st = ChatInputState {
            drawing_player_chat: true,
            chat_text: units("keep"),
            input_text_enter: true,
            chat_release: true,
            ..Default::default()
        };
        let ev = run(&mut st, ChatGates::default(), ChatKeys::default(), 1000, &none);
        assert!(st.input_text_enter, "not touched: vanilla returns before the flags");
        assert!(ev.contains(&ChatInputEvent::SendChat(units("keep"))), "the kept text is sent");
        assert!(st.chat_text.is_empty(), "the submit clears the text");
    }
}
