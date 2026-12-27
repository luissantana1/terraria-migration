//! Plan 72, 10a.11 (a): the client's input of one tick as the host reads it. The words are the input harness's (`controls` and
//! `requests`: `controls_from_triggers`), with the two requests only the draws know OR-ed in (`REQ_MOUSE_INTERFACE`, bit 17, from the
//! last frame's layers; `REQ_BLOCK_MOUSE`, bit 18, `Main.blockMouse`), the hotbar key or wheel step as a kind 24 record, and the queued
//! command records (`LiveRoute::fill_up`, four a tick). No new kind, no new bit: both request bits and kind 24 exist.
//!
//! Gaps: `save_settings` is a memory-only no-op until 10a.12 (the hook is [`save_settings_hook`], called at the vanilla sites that
//! persist the settings); the text input path (typing in the chat or a sign) is the client's own and sends nothing here (chat send is
//! deferred, 8e2m).

use terraria_rs::player::PlayerLocalInput;
use terraria_rs::sim::input::{REQ_BLOCK_MOUSE, REQ_MOUSE_INTERFACE};

use crate::input_harness::HotbarInput;
use crate::route_live::LiveRoute;
use crate::senders::hotbar_select_record;

/// The facts of the frame the hotbar rules read.
#[derive(Clone, Copy, Debug, Default)]
pub struct HotbarFacts {
    /// `selectedItem` of the local player (the last snapshot).
    pub selected: i32,
    pub hb_locked: bool,
    /// `Main.playerInventory` (the wheel scrolls the inventory, not the hotbar, then).
    pub inventory_open: bool,
    /// The options window or a page takes the wheel.
    pub page_open: bool,
}

/// The hotbar slot a key or a wheel step selects, or `None` (Player.cs 25287-25298 and 32094-32097; the wheel only with the inventory
/// closed, `hotbar_controls_run`). `prev_key` keeps the held key so one press sends one record.
pub fn hotbar_choice(h: HotbarInput, f: HotbarFacts, prev_key: &mut Option<i32>) -> Option<i32> {
    let edge = h.key.filter(|k| Some(*k) != *prev_key);
    *prev_key = h.key;
    if let Some(k) = edge {
        return Some(k);
    }
    let steps = h.step + if f.page_open { 0 } else { h.wheel_steps };
    if !f.inventory_open && steps != 0 {
        return Some(trs_input::hotbar_controls::clamp_hotbar_offset(f.selected.min(9) + steps));
    }
    None
}

/// The up-frame input of one tick. `words` are the harness's `(controls, requests)`; `mouse_interface` is the OR of the last frame's
/// layers' `mouse_interface`, `block_mouse` is `Main.blockMouse`.
pub fn build_input(words: (u32, u32), mouse_interface: bool, block_mouse: bool, hotbar: Option<i32>, hb_locked: bool, route: &mut LiveRoute) -> PlayerLocalInput {
    let mut input = PlayerLocalInput::default();
    input.controls = words.0;
    let mut req = words.1;
    if mouse_interface {
        req |= REQ_MOUSE_INTERFACE;
    }
    if block_mouse {
        req |= REQ_BLOCK_MOUSE;
    }
    input.requests = req;
    if let Some(slot) = hotbar {
        route.queue.push(hotbar_select_record(slot, hb_locked));
    }
    route.fill_up(&mut input);
    input
}

/// `Main.blockMouse` as the client keeps it (plan 72 10a.11 item 4, bit 18). The client-side sources are the title menu: a frame of
/// `Main.DrawMenu` sets it (pristine Main.cs 52434 on a mode change, 52448 with the button up), so a click that leaves the menu enters
/// the world with it set; the capture mode's (43956) is not ported. `TriggersSet` clears it whenever the left button is up
/// (TriggersSet.cs 846 and 903), which the first world frame after a release does. The host's own item-use sources
/// (Player.cs) set it inside its tick, after reading the bit.
#[derive(Clone, Copy, Debug, Default)]
pub struct BlockMouse {
    value: bool,
}

impl BlockMouse {
    /// A menu frame ran.
    pub fn menu_frame(&mut self) {
        self.value = true;
    }
    /// A world frame with the left button `mouse_left`; returns the value to send.
    pub fn world_frame(&mut self, mouse_left: bool) -> bool {
        if !mouse_left {
            self.value = false;
        }
        self.value
    }
}

/// The settings are memory-only until 10a.12: vanilla's `Main.SaveSettings()` sites (the options toggles, the controls and the volume
/// sliders) call this and nothing is written. 10a.12 replaces the body with the host's config persistence.
pub fn save_settings_hook() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> HotbarFacts {
        HotbarFacts { selected: 2, hb_locked: false, inventory_open: false, page_open: false }
    }

    #[test]
    fn a_click_out_of_the_menu_blocks_the_mouse_until_the_button_is_released() {
        let mut b = BlockMouse::default();
        assert!(!b.world_frame(false));
        b.menu_frame();
        assert!(b.world_frame(true));
        assert!(b.world_frame(true));
        assert!(!b.world_frame(false));
        assert!(!b.world_frame(true));
    }

    #[test]
    fn a_held_key_selects_once_and_the_wheel_steps_with_the_inventory_closed() {
        let mut prev = None;
        let key = HotbarInput { key: Some(4), step: 0, wheel_steps: 0 };
        assert_eq!(hotbar_choice(key, facts(), &mut prev), Some(4));
        assert_eq!(hotbar_choice(key, facts(), &mut prev), None);
        assert_eq!(hotbar_choice(HotbarInput::default(), facts(), &mut prev), None);
        // The wheel: one notch up is -1 in vanilla's sign (`/ -120`), the slot wraps through ClampHotbarOffset.
        assert_eq!(hotbar_choice(HotbarInput { key: None, step: 0, wheel_steps: -1 }, facts(), &mut prev), Some(1));
        assert_eq!(hotbar_choice(HotbarInput { key: None, step: 0, wheel_steps: -3 }, facts(), &mut prev), Some(9));
        let page = HotbarFacts { page_open: true, ..facts() };
        assert_eq!(hotbar_choice(HotbarInput { wheel_steps: 1, ..Default::default() }, page, &mut prev), None);
        assert_eq!(hotbar_choice(HotbarInput { step: 1, ..Default::default() }, facts(), &mut prev), Some(3));
        let open = HotbarFacts { inventory_open: true, ..facts() };
        assert_eq!(hotbar_choice(HotbarInput { key: None, step: 0, wheel_steps: 1 }, open, &mut prev), None);
    }

    #[test]
    fn the_input_carries_the_words_the_two_request_bits_and_the_records() {
        let mut route = LiveRoute::new();
        let i = build_input((0x30, 0x40), true, true, Some(5), false, &mut route);
        let (c, r, n) = (i.controls, i.requests, i.command_count);
        assert_eq!(c, 0x30);
        assert_eq!(r, 0x40 | REQ_MOUSE_INTERFACE | REQ_BLOCK_MOUSE);
        assert_eq!(n, 1);
        let k = i.commands[0].kind;
        assert_eq!(k, terraria_rs::player::PLAYER_LOCAL_CMD_HOTBAR_SELECT);
        let i = build_input((0, 0), false, false, None, false, &mut route);
        let (r, n) = (i.requests, i.command_count);
        assert_eq!((r, n), (0, 0));
    }
}
