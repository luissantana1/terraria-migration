//! The menus' text boxes (plan 72, 10a.8 follow-up item 3; decision 127: the OS keyboard types into the caller's box).
//!
//! Vanilla opens a `UIVirtualKeyboard` (UICharacterCreation 1665/1676, UIWorldCreation 690-709) with a label, an empty start
//! text, a submit and a cancel action, and `allowEmpty`. The port keeps the box's state here: the typed text (committed text
//! only, from the window's text events; no composition), Backspace, Enter (submit) and Escape (cancel). Vanilla's on-screen
//! keyboard panel is dropped (decision 127), so the box has no key panel; its label and text are the screen's to draw (owed).
//! Paste is not in these boxes (vanilla's `UIVirtualKeyboard` has no clipboard key): the clipboard serves the creation paste
//! buttons and the world copy-seed item only.

/// `UICharacterCreation.MAX_NAME_LENGTH` (also the box's default `maxLength` 20).
pub const CHARACTER_NAME_MAX: usize = 20;
/// `UIWorldCreation.MAX_NAME_LENGTH` (the world name box is given 27).
pub const WORLD_NAME_MAX: usize = 27;
/// The seed box is given `int.MaxValue` (no limit in the box; the seed is trimmed to 40 when it is set, `WorldFileData`).
pub const SEED_BOX_NO_LIMIT: usize = usize::MAX;

/// SDL keycodes of the keys the box reads (SDL's keycodes are the ASCII codes for these).
pub const KEY_BACKSPACE: u32 = 8;
pub const KEY_RETURN: u32 = 13;
pub const KEY_ESCAPE: u32 = 27;

/// Where the submitted text goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryTarget {
    /// `UICharacterCreation.OnFinishedNaming` (`and_create` false) or `OnFinishedNamingAndCreating` (true).
    CharacterName { and_create: bool },
    /// `UIWorldCreation.OnFinishedSettingName` (`creating` false) or `OnFinishedNamingAndCreating` (true).
    WorldName { creating: bool },
    /// `UIWorldCreation.OnFinishedSettingSeed`.
    WorldSeed,
    /// A rename of a saved character or world (the `.plr`/`.wld` write is the host's, owed 10a.12; the text is kept here).
    Rename { world: bool, id: String },
    /// The bestiary's search box (`UISearchBar`, plan 72 10a.9b): its text is the screen's search, kept by `bestiary_client`.
    BestiarySearch,
}

impl EntryTarget {
    /// `allowEmpty`: what is made at once needs a name.
    pub fn allows_empty(&self) -> bool {
        !matches!(self, EntryTarget::CharacterName { and_create: true } | EntryTarget::WorldName { creating: true })
    }
}

/// One open text box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEntry {
    pub target: EntryTarget,
    /// The label (`Lang.menu[45]`, `Lang.menu[48]`, `UI.EnterSeed`, the rename label).
    pub title: String,
    pub text: String,
    /// The most UTF-16 units the box takes.
    pub max_units: usize,
}

impl TextEntry {
    /// A box with an empty start text (every vanilla box here starts empty).
    pub fn new(target: EntryTarget, title: String, max_units: usize) -> Self {
        Self { target, title, text: String::new(), max_units }
    }

    /// The text in UTF-16 units (C#'s `string.Length`).
    pub fn units(&self) -> usize {
        self.text.encode_utf16().count()
    }

    /// Appends committed text: control characters are dropped, and the text stops at the limit (the box does not take a
    /// character that would pass it).
    pub fn type_text(&mut self, typed: &str) {
        for c in typed.chars() {
            if c.is_control() {
                continue;
            }
            if self.units() + c.len_utf16() > self.max_units {
                break;
            }
            self.text.push(c);
        }
    }

    /// Backspace: the last character goes (C#'s `RemoveLastCharacter`, a whole character here).
    pub fn backspace(&mut self) {
        self.text.pop();
    }
}

/// The result of one frame's keys for an open box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryKey {
    Submit,
    Cancel,
}

/// Feeds one frame's committed text and key presses (edges, in order) to a box. Typed text comes first, then the keys in
/// their order; the first Enter or Escape ends the box (`Some` with the result), so later keys are not read.
pub fn feed(entry: &mut TextEntry, typed: &str, keys: &[u32]) -> Option<EntryKey> {
    entry.type_text(typed);
    for k in keys {
        match *k {
            KEY_BACKSPACE => entry.backspace(),
            KEY_RETURN => return Some(EntryKey::Submit),
            KEY_ESCAPE => return Some(EntryKey::Cancel),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_box() -> TextEntry {
        TextEntry::new(EntryTarget::CharacterName { and_create: false }, "Name your character".into(), CHARACTER_NAME_MAX)
    }

    #[test]
    fn typed_text_stops_at_the_limit_in_utf16_units() {
        let mut e = name_box();
        e.type_text("abcdefghijklmnopqrstuvwxyz");
        assert_eq!(e.text, "abcdefghijklmnopqrst");
        assert_eq!(e.units(), CHARACTER_NAME_MAX);
        // An astral character takes two units: with 19 units used, it does not fit.
        let mut f = TextEntry::new(EntryTarget::WorldName { creating: false }, String::new(), 19);
        f.type_text("abcdefghijklmnopqrs");
        f.type_text("\u{1F600}");
        assert_eq!(f.units(), 19);
    }

    #[test]
    fn control_characters_are_dropped_and_backspace_removes_one_character() {
        let mut e = name_box();
        e.type_text("ab\tc\n");
        assert_eq!(e.text, "abc");
        e.backspace();
        assert_eq!(e.text, "ab");
        e.backspace();
        e.backspace();
        e.backspace();
        assert_eq!(e.text, "");
    }

    #[test]
    fn enter_submits_and_escape_cancels_and_later_keys_are_not_read() {
        let mut e = name_box();
        assert_eq!(feed(&mut e, "Ann", &[KEY_BACKSPACE]), None);
        assert_eq!(e.text, "An");
        assert_eq!(feed(&mut e, "x", &[KEY_RETURN, KEY_BACKSPACE]), Some(EntryKey::Submit));
        assert_eq!(e.text, "Anx", "the backspace after Enter is not read");
        assert_eq!(feed(&mut e, "", &[KEY_ESCAPE]), Some(EntryKey::Cancel));
    }

    #[test]
    fn seed_box_has_no_practical_limit() {
        let mut s = TextEntry::new(EntryTarget::WorldSeed, "UI.EnterSeed".into(), SEED_BOX_NO_LIMIT);
        s.type_text(&"9".repeat(300));
        assert_eq!(s.units(), 300);
    }
}
