//! XNA input glue (plan 71, sub-step 9a2): the hand-written functions over the generated tables in `xna_gen.rs`.
//!
//! The names and values of `Keys`, `Buttons` and `ButtonState` are an API and file-format fact (the profile files store
//! the names), so they come from FNA's source at the pinned revision, never from memory. The SDL3 to XNA maps follow
//! FNA's SDL3 backend (`SDL3_FNAPlatform.cs`): the keyboard by keycode only (an unmapped keycode is `Keys::None`; no
//! scancode table, plan 71 D2 as answered 2026-12-17), the gamepad by button. No SDL type is used here: the SDL values
//! are plain numbers, and the SDL calls stay in `trs_platform` (plan 71 section 5).

pub use crate::xna_gen::{
    ButtonState, Keys, BUTTON_NAMES, SDL_GAMEPAD_BUTTON_BITS, SDL_GAMEPAD_BUTTON_NAMES, SDL_KEYCODE_KEYS,
};

/// The bits `PlayerInput.GamePadInput` skips in its button loop (vanilla `PlayerInput.cs` 1028, `int num = 2145386496`):
/// a button whose `Buttons` bit intersects this mask is not read as a player button. The mask is bits 21 to 30 (`0x7FE00000`),
/// so the stick directions, the triggers and the high extensions are skipped; the face, shoulder, stick, pad and
/// paddle bits are read.
pub const GAMEPAD_LOOP_SKIP_MASK: u32 = 0x7FE0_0000;

/// The `Keys` for an SDL3 keycode (`SDL_Keycode`, the `SDLK_*` values), as FNA's `INTERNAL_keyMap` gives it.
/// A keycode with no entry gives `Keys::None` (FNA logs a warning there and does not fall back to the key position).
pub fn keys_from_sdl_keycode(keycode: u32) -> Keys {
    match SDL_KEYCODE_KEYS.binary_search_by_key(&keycode, |&(code, _)| code) {
        Ok(index) => SDL_KEYCODE_KEYS[index].1,
        Err(_) => Keys::None,
    }
}

/// The `Buttons` bits an SDL3 gamepad button sets, as FNA's GetGamepadState sets them (`SDL_GamepadButton` value in).
/// `has_big_button` is the controller's `HasBigButton` capability: the `BigButton` bit is set for SDL's MISC1 only with it.
/// A button FNA does not map (GUIDE, MISC2 to MISC6, INVALID, and any other value) gives 0.
pub fn gamepad_buttons_for(sdl_button: u32, has_big_button: bool) -> u32 {
    let mut bits = 0;
    for &(button, bit, needs_big_button) in SDL_GAMEPAD_BUTTON_BITS {
        if button == sdl_button && (!needs_big_button || has_big_button) {
            bits |= bit;
        }
    }
    bits
}

/// The C# name of a single `Buttons` bit (`None` for a value that is not one named bit).
pub fn button_name(bit: u32) -> Option<&'static str> {
    BUTTON_NAMES.iter().find(|&&(_, value)| value == bit).map(|&(name, _)| name)
}

/// The `Buttons` bit with this C# name.
pub fn button_from_name(name: &str) -> Option<u32> {
    BUTTON_NAMES.iter().find(|&&(n, _)| n == name).map(|&(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sdl_pad(name: &str) -> u32 {
        SDL_GAMEPAD_BUTTON_NAMES
            .iter()
            .find(|&&(n, _)| n == name)
            .map(|&(_, value)| value)
            .unwrap_or_else(|| panic!("SDL gamepad button {name} missing"))
    }

    #[test]
    fn key_names_and_values_round_trip() {
        assert_eq!(Keys::ALL.len(), 160);
        for &key in Keys::ALL {
            assert_eq!(Keys::from_name(key.name()), Some(key), "name {}", key.name());
            assert_eq!(Keys::from_value(key.value()), Some(key), "value {}", key.value());
        }
        assert_eq!(Keys::None.value(), 0);
        assert_eq!(Keys::Back.value(), 0x08);
        assert_eq!(Keys::D0.value(), 0x30);
        assert_eq!(Keys::A.value(), 0x41);
        assert_eq!(Keys::from_name("NoSuchKey"), None);
        assert_eq!(Keys::from_value(0x7FFF_FFFF), None);
    }

    #[test]
    fn button_names_and_bits_round_trip() {
        assert_eq!(BUTTON_NAMES.len(), 31);
        for &(name, bit) in BUTTON_NAMES {
            assert_eq!(bit.count_ones(), 1, "{name} is one bit");
            assert_eq!(button_from_name(name), Some(bit), "name {name}");
            assert_eq!(button_name(bit), Some(name), "bit {bit:#x}");
        }
        assert_eq!(button_from_name("A"), Some(0x1000));
        assert_eq!(button_from_name("Misc1EXT"), Some(0x400));
        assert_eq!(button_from_name("LeftTrigger"), Some(0x0080_0000));
        assert_eq!(button_name(0x0000_0003), None);
    }

    #[test]
    fn button_state_values_match_fna() {
        assert_eq!(ButtonState::Released.value(), 0);
        assert_eq!(ButtonState::Pressed.value(), 1);
        assert_eq!(ButtonState::from_name("Pressed"), Some(ButtonState::Pressed));
    }

    #[test]
    fn exclusion_mask_is_the_vanilla_literal() {
        assert_eq!(GAMEPAD_LOOP_SKIP_MASK, 2_145_386_496);
        assert_eq!(GAMEPAD_LOOP_SKIP_MASK, 0x7FE0_0000);
        assert_ne!(GAMEPAD_LOOP_SKIP_MASK & button_from_name("LeftThumbstickLeft").unwrap(), 0);
        assert_ne!(GAMEPAD_LOOP_SKIP_MASK & button_from_name("RightTrigger").unwrap(), 0);
        assert_eq!(GAMEPAD_LOOP_SKIP_MASK & button_from_name("A").unwrap(), 0);
        assert_eq!(GAMEPAD_LOOP_SKIP_MASK & button_from_name("TouchPadEXT").unwrap(), 0);
        assert_eq!(GAMEPAD_LOOP_SKIP_MASK & button_from_name("Paddle4EXT").unwrap(), 0);
    }

    #[test]
    fn keycodes_map_as_fna_maps_them() {
        // Spot check of the entries FNA maps, against FNA's INTERNAL_keyMap (SDL3_FNAPlatform.cs) and SDL_keycode.h.
        let cases: &[(u32, Keys)] = &[
            (0x61, Keys::A),
            (0x7A, Keys::Z),
            (0x30, Keys::D0),
            (0x39, Keys::D9),
            (0x20, Keys::Space),
            (0x0D, Keys::Enter),
            (0x1B, Keys::Escape),
            (0x08, Keys::Back),
            (0x09, Keys::Tab),
            (0x40000050, Keys::Left),
            (0x40000052, Keys::Up),
            (0x40000051, Keys::Down),
            (0x4000004F, Keys::Right),
            (0x40000062, Keys::NumPad0),
            (0x40000058, Keys::Enter),
            (0x4000003A, Keys::F1),
            (0x40000045, Keys::F12),
            (0x40000073, Keys::F24),
            (0x400000E1, Keys::LeftShift),
            (0x400000E5, Keys::RightShift),
            (0x400000E0, Keys::LeftControl),
            (0x400000E4, Keys::RightControl),
            (0x400000E2, Keys::LeftAlt),
            (0x400000E6, Keys::RightAlt),
            (0x400000E3, Keys::LeftWindows),
            (0x40000039, Keys::CapsLock),
            (0x4000004B, Keys::PageUp),
            (0x40000049, Keys::Insert),
            (0x7F, Keys::Delete),
            (0x2C, Keys::OemComma),
            (0x2E, Keys::OemPeriod),
            (0x2D, Keys::OemMinus),
            (0x3D, Keys::OemPlus),
            (0x27, Keys::OemQuotes),
            (0x3B, Keys::OemSemicolon),
            (0x60, Keys::OemTilde),
            (0x5C, Keys::OemPipe),
            (0x2F, Keys::OemQuestion),
            (0x5B, Keys::OemOpenBrackets),
            (0x5D, Keys::OemCloseBrackets),
        ];
        assert!(cases.len() >= 30, "at least 30 spot checks");
        for &(code, key) in cases {
            assert_eq!(keys_from_sdl_keycode(code), key, "keycode {code:#x}");
        }
    }

    #[test]
    fn keycodes_from_fna_character_entries() {
        assert_eq!(keys_from_sdl_keycode(0xB2), Keys::OemTilde); // '²'
        assert_eq!(keys_from_sdl_keycode(0x7C), Keys::OemPipe); // '|'
        assert_eq!(keys_from_sdl_keycode(0x2B), Keys::OemPlus); // '+'
        assert_eq!(keys_from_sdl_keycode(0xF8), Keys::OemSemicolon); // 'ø'
        assert_eq!(keys_from_sdl_keycode(0xE6), Keys::OemQuotes); // 'æ'
        assert_eq!(keys_from_sdl_keycode(0xE9), Keys::None); // 'é' (FNA maps it to None)
    }

    #[test]
    fn keycodes_where_the_installed_dll_differs_from_the_source() {
        // Checked against the installed FNA.dll by reflection (tools/gen-input-tables.sh): '<' and KP_PERIOD/MUTE differ.
        assert_eq!(keys_from_sdl_keycode(0x3C), Keys::None); // SDLK_LESS: not in the DLL's table
        assert_eq!(keys_from_sdl_keycode(0x4000_007F), Keys::None); // SDLK_MUTE: not in the DLL's table
        assert_eq!(keys_from_sdl_keycode(0x4000_0063), Keys::OemPeriod); // SDLK_KP_PERIOD
        assert_eq!(keys_from_sdl_keycode(0x4000_00DC), Keys::Decimal); // SDLK_KP_DECIMAL
    }

    #[test]
    fn unmapped_keycodes_give_none() {
        assert_eq!(keys_from_sdl_keycode(0), Keys::None); // SDLK_UNKNOWN
        assert_eq!(keys_from_sdl_keycode(0x7FFF_FFFF), Keys::None);
        assert_eq!(keys_from_sdl_keycode(0x0000_00A0), Keys::None);
        assert_eq!(keys_from_sdl_keycode(0x4000_0001), Keys::None);
        // A scancode-mode value with no keycode entry gives None too (no scancode fallback).
        assert_eq!(keys_from_sdl_keycode(0x4000_00E8), Keys::None);
    }

    #[test]
    fn keycode_table_is_sorted_and_unique() {
        for pair in SDL_KEYCODE_KEYS.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{:#x} before {:#x}", pair[0].0, pair[1].0);
        }
        assert_eq!(SDL_KEYCODE_KEYS.len(), 129);
    }

    #[test]
    fn gamepad_buttons_map_as_fna_maps_them() {
        assert_eq!(gamepad_buttons_for(sdl_pad("SOUTH"), false), 0x1000);
        assert_eq!(gamepad_buttons_for(sdl_pad("EAST"), false), 0x2000);
        assert_eq!(gamepad_buttons_for(sdl_pad("WEST"), false), 0x4000);
        assert_eq!(gamepad_buttons_for(sdl_pad("NORTH"), false), 0x8000);
        assert_eq!(gamepad_buttons_for(sdl_pad("BACK"), false), 0x20);
        assert_eq!(gamepad_buttons_for(sdl_pad("START"), false), 0x10);
        assert_eq!(gamepad_buttons_for(sdl_pad("LEFT_STICK"), false), 0x40);
        assert_eq!(gamepad_buttons_for(sdl_pad("RIGHT_STICK"), false), 0x80);
        assert_eq!(gamepad_buttons_for(sdl_pad("LEFT_SHOULDER"), false), 0x100);
        assert_eq!(gamepad_buttons_for(sdl_pad("RIGHT_SHOULDER"), false), 0x200);
        assert_eq!(gamepad_buttons_for(sdl_pad("DPAD_UP"), false), 0x1);
        assert_eq!(gamepad_buttons_for(sdl_pad("DPAD_DOWN"), false), 0x2);
        assert_eq!(gamepad_buttons_for(sdl_pad("DPAD_LEFT"), false), 0x4);
        assert_eq!(gamepad_buttons_for(sdl_pad("DPAD_RIGHT"), false), 0x8);
        assert_eq!(gamepad_buttons_for(sdl_pad("RIGHT_PADDLE1"), false), 0x10000);
        assert_eq!(gamepad_buttons_for(sdl_pad("LEFT_PADDLE1"), false), 0x20000);
        assert_eq!(gamepad_buttons_for(sdl_pad("RIGHT_PADDLE2"), false), 0x40000);
        assert_eq!(gamepad_buttons_for(sdl_pad("LEFT_PADDLE2"), false), 0x80000);
        assert_eq!(gamepad_buttons_for(sdl_pad("TOUCHPAD"), false), 0x100000);
    }

    #[test]
    fn misc1_sets_big_button_only_with_the_capability() {
        assert_eq!(gamepad_buttons_for(sdl_pad("MISC1"), false), 0x400); // Misc1EXT always
        assert_eq!(gamepad_buttons_for(sdl_pad("MISC1"), true), 0x400 | 0x800); // plus BigButton
    }

    #[test]
    fn unmapped_gamepad_buttons_give_no_bits() {
        for &(name, value) in SDL_GAMEPAD_BUTTON_NAMES {
            let mapped = !matches!(
                name,
                "GUIDE" | "MISC2" | "MISC3" | "MISC4" | "MISC5" | "MISC6"
            );
            if !mapped {
                assert_eq!(gamepad_buttons_for(value, true), 0, "{name} is absent in FNA");
            }
        }
        assert_eq!(gamepad_buttons_for(sdl_pad("GUIDE"), true), 0);
        assert_eq!(gamepad_buttons_for(0xFFFF, true), 0);
        // Every mapped SDL button sets at least one bit.
        for &(sdl_value, bit, _) in SDL_GAMEPAD_BUTTON_BITS {
            assert_ne!(gamepad_buttons_for(sdl_value, true) & bit, 0);
        }
    }
}
