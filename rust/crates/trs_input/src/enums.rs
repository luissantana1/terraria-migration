//! The small enums of `Terraria.GameInput` (plan 71, 9a1): `InputMode` (InputMode.cs 1-10), `CursorMode`
//! (CursorMode.cs 1-7) and `PresetProfiles` (PresetProfiles.cs 1-10). Variant order is vanilla's, so the
//! discriminants equal the C# enum values.

/// `InputMode`: which device last produced a trigger (the keyboard, mouse or gamepad, and the UI variant of each).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum InputMode {
    Keyboard = 0,
    KeyboardUI = 1,
    Mouse = 2,
    XBoxGamepad = 3,
    XBoxGamepadUI = 4,
}

impl InputMode {
    /// Every variant, in C# order.
    pub const ALL: [InputMode; 5] = [
        InputMode::Keyboard,
        InputMode::KeyboardUI,
        InputMode::Mouse,
        InputMode::XBoxGamepad,
        InputMode::XBoxGamepadUI,
    ];

    /// The C# identifier of the variant.
    pub fn name(self) -> &'static str {
        match self {
            InputMode::Keyboard => "Keyboard",
            InputMode::KeyboardUI => "KeyboardUI",
            InputMode::Mouse => "Mouse",
            InputMode::XBoxGamepad => "XBoxGamepad",
            InputMode::XBoxGamepadUI => "XBoxGamepadUI",
        }
    }

    /// The variant with this C# identifier, if any.
    pub fn from_name(name: &str) -> Option<InputMode> {
        InputMode::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// `CursorMode`: the mouse cursor or the gamepad's cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CursorMode {
    Mouse = 0,
    Gamepad = 1,
}

impl CursorMode {
    /// Every variant, in C# order.
    pub const ALL: [CursorMode; 2] = [CursorMode::Mouse, CursorMode::Gamepad];

    /// The C# identifier of the variant.
    pub fn name(self) -> &'static str {
        match self {
            CursorMode::Mouse => "Mouse",
            CursorMode::Gamepad => "Gamepad",
        }
    }

    /// The variant with this C# identifier, if any.
    pub fn from_name(name: &str) -> Option<CursorMode> {
        CursorMode::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// `PresetProfiles`: the four vanilla presets, plus `None` (a player's own bindings).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum PresetProfiles {
    None = 0,
    Redigit = 1,
    Yoraiz0r = 2,
    ConsolePS = 3,
    ConsoleXBox = 4,
}

impl PresetProfiles {
    /// Every variant, in C# order.
    pub const ALL: [PresetProfiles; 5] = [
        PresetProfiles::None,
        PresetProfiles::Redigit,
        PresetProfiles::Yoraiz0r,
        PresetProfiles::ConsolePS,
        PresetProfiles::ConsoleXBox,
    ];

    /// The C# identifier of the variant.
    pub fn name(self) -> &'static str {
        match self {
            PresetProfiles::None => "None",
            PresetProfiles::Redigit => "Redigit",
            PresetProfiles::Yoraiz0r => "Yoraiz0r",
            PresetProfiles::ConsolePS => "ConsolePS",
            PresetProfiles::ConsoleXBox => "ConsoleXBox",
        }
    }

    /// The variant with this C# identifier, if any.
    pub fn from_name(name: &str) -> Option<PresetProfiles> {
        PresetProfiles::ALL.into_iter().find(|m| m.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discriminants_follow_csharp_order() {
        for (i, m) in InputMode::ALL.iter().enumerate() {
            assert_eq!(*m as i32, i as i32);
        }
        for (i, m) in CursorMode::ALL.iter().enumerate() {
            assert_eq!(*m as i32, i as i32);
        }
        for (i, m) in PresetProfiles::ALL.iter().enumerate() {
            assert_eq!(*m as i32, i as i32);
        }
        assert_eq!(InputMode::ALL.len(), 5);
        assert_eq!(CursorMode::ALL.len(), 2);
        assert_eq!(PresetProfiles::ALL.len(), 5);
    }

    #[test]
    fn names_round_trip() {
        for m in InputMode::ALL {
            assert_eq!(InputMode::from_name(m.name()), Some(m));
        }
        for m in CursorMode::ALL {
            assert_eq!(CursorMode::from_name(m.name()), Some(m));
        }
        for m in PresetProfiles::ALL {
            assert_eq!(PresetProfiles::from_name(m.name()), Some(m));
        }
        assert_eq!(InputMode::from_name("Gamepad"), None);
        assert_eq!(CursorMode::from_name("XBoxGamepad"), None);
        assert_eq!(PresetProfiles::from_name("none"), None);
    }
}
