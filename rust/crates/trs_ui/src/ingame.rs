//! Vanilla's `IngameUIWindows.CloseAll` (Terraria/UI/IngameUIWindows.cs) and `IngameFancyUI`'s state switching
//! (Terraria/UI/IngameFancyUI.cs: `CoverNextFrame`, `CanCover`, `OpenUIState`, `ClearChat`), ported in vanilla's order (plan 70,
//! 8b2 slice 3).
//!
//! The windows and the local player's fields that these methods read and write (`Main.mapFullscreen`, `talkNPC`, `chest`,
//! `playerInventory`, the sign and tile entity anchor, the chat text) are client-local state of the plan's table (window and
//! layout state is client-local). They sit behind `IngameHost`, so the port does not own them. The methods that vanilla calls
//! and that are not ported here (`IngameOptions.Close`, `IngameFancyUI.Close`, `NewCraftingUI.Close`, ...) are host methods too.
//! The order is checked by unit tests against a recording host; no vanilla run compares it (the plan's 8b2 check does not
//! cover it).

/// The state and calls `CloseAll` and `OpenUIState` use. `quiet` is vanilla's flag: the close sounds (`SoundEngine.PlaySound(11)`)
/// play only when it is false.
pub trait IngameHost {
    fn map_fullscreen(&self) -> bool;
    fn set_map_fullscreen(&mut self, value: bool);
    fn building_mode(&self) -> bool;
    fn exit_building_mode(&mut self, quiet: bool);
    fn ingame_options_open(&self) -> bool;
    fn close_ingame_options(&mut self, quiet: bool);
    fn fancy_ui_open(&self) -> bool;
    fn close_fancy_ui(&mut self, quiet: bool);
    fn set_fancy_ui(&mut self, value: bool);
    fn set_capture_inactive(&mut self);
    fn talk_npc(&self) -> i32;
    /// `SetTalkNPC(-1)`, `npcChatCornerItem = 0`, `npcChatText = ""`.
    fn end_npc_talk(&mut self);
    fn close_sign(&mut self, quiet: bool);
    fn cancel_hair_window(&mut self, quiet: bool);
    fn cancel_clothes_window(&mut self, quiet: bool);
    fn tile_entity_anchor_in_use(&self) -> bool;
    fn clear_tile_entity_anchor(&mut self);
    fn chest(&self) -> i32;
    fn set_chest(&mut self, value: i32);
    fn player_inventory(&self) -> bool;
    fn set_player_inventory(&mut self, value: bool);
    fn set_npc_shop_index_zero(&mut self);
    fn close_creative_menu(&mut self);
    fn close_new_crafting(&mut self);
    fn clear_crafting_hacks(&mut self);
    fn play_close_sound(&mut self);
    /// `Main.ClosePlayerChat()` and `chatText = ""`.
    fn clear_chat(&mut self);
}

/// `IngameUIWindows.CloseAll(quiet)`: every ingame window closes, in vanilla's order.
pub fn close_all(host: &mut impl IngameHost, quiet: bool) {
    if host.map_fullscreen() {
        host.set_map_fullscreen(false);
        if !quiet {
            host.play_close_sound();
        }
    }
    if host.building_mode() {
        host.exit_building_mode(quiet);
    }
    if host.ingame_options_open() {
        host.close_ingame_options(quiet);
    }
    if host.fancy_ui_open() {
        host.close_fancy_ui(quiet);
    }
    host.set_capture_inactive();
    if host.talk_npc() >= 0 {
        host.end_npc_talk();
        if !quiet {
            host.play_close_sound();
        }
    }
    host.close_sign(quiet);
    host.cancel_hair_window(quiet);
    host.cancel_clothes_window(quiet);
    if host.tile_entity_anchor_in_use() {
        host.clear_tile_entity_anchor();
    }
    if host.chest() != -1 {
        host.set_chest(-1);
        if !quiet {
            host.play_close_sound();
        }
    }
    if host.player_inventory() {
        host.set_player_inventory(false);
        if !quiet {
            host.play_close_sound();
        }
    }
    host.set_npc_shop_index_zero();
    host.close_creative_menu();
    host.close_new_crafting();
    host.clear_crafting_hacks();
}

/// `IngameFancyUI`'s cover flag (`CoverForOneUIFrame`) and state switching.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IngameFancyUI {
    cover_for_one_ui_frame: bool,
}

impl IngameFancyUI {
    /// `CoverNextFrame()`.
    pub fn cover_next_frame(&mut self) {
        self.cover_for_one_ui_frame = true;
    }

    /// `CanCover()`: true once after `CoverNextFrame`, and while the fancy UI is open.
    pub fn can_cover(&mut self, host: &impl IngameHost) -> bool {
        if self.cover_for_one_ui_frame {
            self.cover_for_one_ui_frame = false;
            return true;
        }
        host.fancy_ui_open()
    }

    /// `OpenUIState(uiState, closeIngameWindows)`: the cover is set, the chat is cleared, the ingame windows close (quietly)
    /// when the fancy UI was not open and they should close, the fancy UI is marked open. The caller then sets the state on
    /// the fancy `UserInterface` (`Main.InGameUI.SetState(uiState)`).
    pub fn open_ui_state(&mut self, host: &mut impl IngameHost, close_ingame_windows: bool) {
        self.cover_next_frame();
        host.clear_chat();
        let was_open = host.fancy_ui_open();
        if !was_open && close_ingame_windows {
            close_all(host, true);
        }
        host.set_fancy_ui(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host whose windows are all open, recording every call in order.
    #[derive(Default)]
    struct Recording {
        calls: Vec<String>,
        map_fullscreen: bool,
        building: bool,
        options: bool,
        fancy: bool,
        talk: i32,
        anchor: bool,
        chest: i32,
        inventory: bool,
        chat_cleared: bool,
    }

    impl IngameHost for Recording {
        fn map_fullscreen(&self) -> bool {
            self.map_fullscreen
        }
        fn set_map_fullscreen(&mut self, value: bool) {
            self.map_fullscreen = value;
            self.calls.push(format!("map_fullscreen={}", value));
        }
        fn building_mode(&self) -> bool {
            self.building
        }
        fn exit_building_mode(&mut self, quiet: bool) {
            self.calls.push(format!("exit_building quiet={}", quiet));
        }
        fn ingame_options_open(&self) -> bool {
            self.options
        }
        fn close_ingame_options(&mut self, quiet: bool) {
            self.calls.push(format!("options quiet={}", quiet));
        }
        fn fancy_ui_open(&self) -> bool {
            self.fancy
        }
        fn close_fancy_ui(&mut self, quiet: bool) {
            self.calls.push(format!("fancy quiet={}", quiet));
        }
        fn set_fancy_ui(&mut self, value: bool) {
            self.fancy = value;
            self.calls.push(format!("fancy={}", value));
        }
        fn set_capture_inactive(&mut self) {
            self.calls.push("capture off".into());
        }
        fn talk_npc(&self) -> i32 {
            self.talk
        }
        fn end_npc_talk(&mut self) {
            self.talk = -1;
            self.calls.push("npc talk end".into());
        }
        fn close_sign(&mut self, quiet: bool) {
            self.calls.push(format!("sign quiet={}", quiet));
        }
        fn cancel_hair_window(&mut self, quiet: bool) {
            self.calls.push(format!("hair quiet={}", quiet));
        }
        fn cancel_clothes_window(&mut self, quiet: bool) {
            self.calls.push(format!("clothes quiet={}", quiet));
        }
        fn tile_entity_anchor_in_use(&self) -> bool {
            self.anchor
        }
        fn clear_tile_entity_anchor(&mut self) {
            self.anchor = false;
            self.calls.push("anchor clear".into());
        }
        fn chest(&self) -> i32 {
            self.chest
        }
        fn set_chest(&mut self, value: i32) {
            self.chest = value;
            self.calls.push(format!("chest={}", value));
        }
        fn player_inventory(&self) -> bool {
            self.inventory
        }
        fn set_player_inventory(&mut self, value: bool) {
            self.inventory = value;
            self.calls.push(format!("inventory={}", value));
        }
        fn set_npc_shop_index_zero(&mut self) {
            self.calls.push("shop 0".into());
        }
        fn close_creative_menu(&mut self) {
            self.calls.push("creative".into());
        }
        fn close_new_crafting(&mut self) {
            self.calls.push("crafting".into());
        }
        fn clear_crafting_hacks(&mut self) {
            self.calls.push("hacks".into());
        }
        fn play_close_sound(&mut self) {
            self.calls.push("sound 11".into());
        }
        fn clear_chat(&mut self) {
            self.chat_cleared = true;
            self.calls.push("chat clear".into());
        }
    }

    fn all_open() -> Recording {
        Recording { map_fullscreen: true, building: true, options: true, fancy: true, talk: 3, anchor: true, chest: 5, inventory: true, ..Default::default() }
    }

    #[test]
    fn close_all_runs_in_vanillas_order_and_plays_the_sounds_unless_quiet() {
        let mut h = all_open();
        close_all(&mut h, false);
        assert_eq!(
            h.calls,
            vec![
                "map_fullscreen=false", "sound 11",
                "exit_building quiet=false",
                "options quiet=false",
                "fancy quiet=false",
                "capture off",
                "npc talk end", "sound 11",
                "sign quiet=false", "hair quiet=false", "clothes quiet=false",
                "anchor clear",
                "chest=-1", "sound 11",
                "inventory=false", "sound 11",
                "shop 0", "creative", "crafting", "hacks",
            ]
        );
    }

    #[test]
    fn close_all_quiet_has_no_sounds_and_passes_quiet_on() {
        let mut h = all_open();
        close_all(&mut h, true);
        assert!(!h.calls.iter().any(|c| c.starts_with("sound")));
        assert!(h.calls.contains(&"exit_building quiet=true".to_string()));
        assert!(h.calls.contains(&"sign quiet=true".to_string()));
    }

    #[test]
    fn close_all_with_nothing_open_only_does_the_unconditional_calls() {
        let mut h = Recording { talk: -1, chest: -1, ..Default::default() };
        close_all(&mut h, false);
        assert_eq!(h.calls, vec!["capture off", "sign quiet=false", "hair quiet=false", "clothes quiet=false", "shop 0", "creative", "crafting", "hacks"]);
    }

    #[test]
    fn open_ui_state_covers_clears_the_chat_and_closes_quietly_when_the_fancy_ui_was_closed() {
        let mut ui = IngameFancyUI::default();
        let mut h = all_open();
        h.fancy = false;
        ui.open_ui_state(&mut h, true);
        assert_eq!(h.calls.first().map(String::as_str), Some("chat clear"));
        assert!(h.calls.iter().any(|c| c == "map_fullscreen=false"));
        assert!(!h.calls.iter().any(|c| c.starts_with("sound")), "the close is quiet");
        assert_eq!(h.calls.last().map(String::as_str), Some("fancy=true"));
        assert!(ui.can_cover(&h), "the cover of the next frame");
        assert!(!ui.can_cover(&Recording::default()), "the cover is spent after one frame");
    }

    #[test]
    fn open_ui_state_does_not_close_the_windows_when_the_fancy_ui_is_already_open() {
        let mut ui = IngameFancyUI::default();
        let mut h = all_open();
        h.fancy = true;
        ui.open_ui_state(&mut h, true);
        assert!(!h.calls.iter().any(|c| c.starts_with("map_fullscreen") || c == "crafting"));
        assert!(h.chat_cleared);
    }

    #[test]
    fn open_ui_state_without_closing_keeps_the_windows() {
        let mut ui = IngameFancyUI::default();
        let mut h = all_open();
        h.fancy = false;
        ui.open_ui_state(&mut h, false);
        assert!(h.calls.iter().all(|c| c != "crafting"));
        assert!(h.map_fullscreen);
    }
}
