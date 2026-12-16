//! The HSL picker state shared by the hair window and the dresser window (plan 70, 8e3 close-out item 19, decision 109).
//!
//! Vanilla has ONE set of these statics for both windows: `hBar`, `sBar`, `lBar`, `grabColorSlider`, `selColor`, `npcChatFocus1`
//! and `npcChatFocus2` (Main.cs). The hair window and the dresser window read and write the same values, so the port keeps one
//! struct, owned by the NPC chat layer state (`npc_chat_layers.rs`), and passes it to both windows. The other fields stay in
//! `HairState` (`hair_start`, `a_bar`, `old_hair`, `old_color`) and `DresserState` (`sel_clothes` and the rest).
//!
//! Client-kept (decision 109, items 11-18 family): none of these is a snapshot field.

use crate::chat::Rgba;

/// The shared picker values. Defaults match both windows' vanilla starting values (bars -1, `selColor` black, no slider grabbed,
/// no hover).
#[derive(Clone, Debug, PartialEq)]
pub struct PickerState {
    /// `hBar`, `sBar`, `lBar`: -1 until the open or the first draw of the picker.
    pub h_bar: f32,
    pub s_bar: f32,
    pub l_bar: f32,
    /// `selColor`: the colour the picker shows.
    pub sel_color: Rgba,
    /// `grabColorSlider`: 0 none; 1 hue, 2 saturation, 3 luminosity (hair and dresser); 4 the dresser's voice pitch bar.
    pub grab_color_slider: i32,
    /// `npcChatFocus1` and `npcChatFocus2`: the hover state of the last frame (the first and second button of the window).
    pub npc_chat_focus1: bool,
    pub npc_chat_focus2: bool,
}

impl Default for PickerState {
    fn default() -> Self {
        PickerState {
            h_bar: -1.0,
            s_bar: -1.0,
            l_bar: -1.0,
            sel_color: [0, 0, 0, 255],
            grab_color_slider: 0,
            npc_chat_focus1: false,
            npc_chat_focus2: false,
        }
    }
}

impl PickerState {
    /// The bars reset that both windows' open calls make (`OpenHairWindow` and `OpenClothesWindow` set `hBar`, `lBar`, `sBar`
    /// to -1).
    pub fn reset_bars(&mut self) {
        self.h_bar = -1.0;
        self.l_bar = -1.0;
        self.s_bar = -1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_vanilla_starting_values() {
        let p = PickerState::default();
        assert_eq!((p.h_bar, p.s_bar, p.l_bar), (-1.0, -1.0, -1.0));
        assert_eq!(p.sel_color, [0, 0, 0, 255]);
        assert_eq!(p.grab_color_slider, 0);
        assert!(!p.npc_chat_focus1 && !p.npc_chat_focus2);
    }

    #[test]
    fn reset_bars_leaves_the_colour_and_the_grab_alone() {
        let mut p = PickerState { h_bar: 0.3, s_bar: 0.4, l_bar: 0.5, sel_color: [1, 2, 3, 255], grab_color_slider: 2, ..PickerState::default() };
        p.reset_bars();
        assert_eq!((p.h_bar, p.s_bar, p.l_bar), (-1.0, -1.0, -1.0));
        assert_eq!(p.sel_color, [1, 2, 3, 255]);
        assert_eq!(p.grab_color_slider, 2);
    }
}
