//! Plan 72, 10a.9 decision 4 (2026-12-19): the Escape key is vanilla's Inventory trigger on the keyboard. Its press runs
//! `Player.ToggleInv` (pristine Player.cs 4961-5070, reached from `Main.DoUpdate_WhilePaused` on the press edge, Main.cs
//! 17531-17560). That function closes the topmost open UI first and only then opens the inventory:
//! 1. the fullscreen map (`Main.mapFullscreen`, sound 11),
//! 2. the building mode (`PlayerInput.InBuildingMode`, not in the client),
//! 3. the in-game options window (`Main.ingameOptionsWindow`, `IngameOptions.Close`),
//! 4. the fancy UI (`Main.inFancyUI`: bestiary, emotes, achievements, creative powers; `IngameFancyUI.Close`),
//! 5. the capture (not in the client), 6. the NPC talk (`talkNPC`), 7. the sign, 8. the clothes window, 9. the crafting
//!    window (`NewCraftingUI.Visible`), 10. the inventory (open when it is closed, else closed).
//!
//! This module decides the first group, which the client owns (map, options, fancy UI). A press that no client window takes
//! is passed to the host (the Inventory bit, `IN_INV`), where the host's own `ToggleInv` runs steps 6-10 on its state. Chat
//! (`drawingPlayerChat`, Main.cs 18467, and the chat's Escape, Main.cs 20012) comes before all of these in vanilla; the client has
//! client-kept flag `ChatFrame::drawing_player_chat` (item 6 of plan 72's 10a.9 batch): the chat closes first and the press ends
//! there. Nothing opens the chat yet (the Enter path is chat send, 8e2m), so until then the flag stays false.

/// The client's open UI facts at the press (the host's facts are not here: they are passed on, see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EscapeFacts {
    /// The chat box is taking text (`drawingPlayerChat`, client-kept in `ChatFrame::drawing_player_chat`).
    pub chat_open: bool,
    /// `Main.mapFullscreen` (client-kept in `MapClient::fullscreen`).
    pub map_fullscreen: bool,
    /// `Main.ingameOptionsWindow` (client-kept in `OptionsClient`).
    pub options_open: bool,
    /// `Main.inFancyUI` for the screens the client owns (bestiary, emotes, achievements, creative powers).
    pub fancy_open: bool,
}

/// What one Escape press does (the first true fact of the vanilla order above; `PassToHost` leaves the press to the host).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeTarget {
    Chat,
    Map,
    Options,
    Fancy,
    PassToHost,
}

/// The target of one press: the first open window in vanilla's `ToggleInv` order.
pub fn target(f: EscapeFacts) -> EscapeTarget {
    if f.chat_open {
        EscapeTarget::Chat
    } else if f.map_fullscreen {
        EscapeTarget::Map
    } else if f.options_open {
        EscapeTarget::Options
    } else if f.fancy_open {
        EscapeTarget::Fancy
    } else {
        EscapeTarget::PassToHost
    }
}

/// The Escape key's press edge: a key down that is not an auto-repeat (vanilla's `JustPressed`). A release does nothing.
pub fn is_press(pressed: bool, repeat: bool) -> bool {
    pressed && !repeat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_comes_before_the_options_and_the_fancy_ui() {
        let all = EscapeFacts { chat_open: false, map_fullscreen: true, options_open: true, fancy_open: true };
        assert_eq!(target(all), EscapeTarget::Map, "ToggleInv closes the map first (Player.cs 4964)");
        let no_map = EscapeFacts { map_fullscreen: false, ..all };
        assert_eq!(target(no_map), EscapeTarget::Options, "the options window is next (Player.cs 4978)");
        let fancy_only = EscapeFacts { options_open: false, ..no_map };
        assert_eq!(target(fancy_only), EscapeTarget::Fancy, "the fancy UI is next (Player.cs 4989)");
    }

    #[test]
    fn a_press_with_no_client_window_goes_to_the_host() {
        assert_eq!(target(EscapeFacts::default()), EscapeTarget::PassToHost);
    }

    #[test]
    fn the_chat_is_first_when_it_takes_text() {
        let f = EscapeFacts { chat_open: true, map_fullscreen: true, options_open: true, fancy_open: true };
        assert_eq!(target(f), EscapeTarget::Chat, "vanilla skips ToggleInv while drawingPlayerChat (Main.cs 17531)");
    }

    #[test]
    fn the_chat_closing_press_does_not_reach_the_other_windows() {
        // Vanilla: `DoUpdate_HandleChat` closes the box on the Escape (inputTextEscape), and the Inventory trigger of that press was
        // not read (WritingText). So `target` names the chat alone, and nothing else on that press is run.
        let f = EscapeFacts { chat_open: true, map_fullscreen: false, options_open: false, fancy_open: false };
        assert_eq!(target(f), EscapeTarget::Chat);
        assert_eq!(target(EscapeFacts { chat_open: false, ..f }), EscapeTarget::PassToHost, "with the chat closed the next press goes on");
    }

    #[test]
    fn only_the_press_edge_counts() {
        assert!(is_press(true, false));
        assert!(!is_press(true, true), "an auto-repeat is not a new press");
        assert!(!is_press(false, false), "the release does nothing (the old release toggle is gone)");
    }
}
