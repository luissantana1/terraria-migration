//! The two texts one writes in the world: a sign's (`Main.editSign`) and a chest's name (`Main.editChest`). The game gets the finished text
//! (client action 7); while it is being written it is only here. Also the small actions beside them: the sign's Close (8), the builder
//! toggles (9) and the hidden info lines (10).

use trs_platform::Event;
use trs_ui::inworld::ChestRenameField;
use trs_ui::npc_chat_buttons::Choice;
use trs_ui::npc_chat_sign::{sign_edit_update, SignCaret, SignEditIn};

use crate::town_client::{ACTION_BYTES, ACTION_KIND};

/// The sign's buttons, as `Choice::kind`; an NPC's choices count from 0.
pub const CLOSE: i32 = -2;
pub const EDIT: i32 = -3;

/// `Main.GetInputText` on the window's events: the typed text, Backspace (with the keyboard's repeat), Ctrl+V and Ctrl+Z.
pub fn type_into(old: &[u16], events: &[Event], ctrl: bool, lines: bool, clipboard: &dyn Fn() -> String) -> Vec<u16> {
    let mut t = old.to_vec();
    let clean = |s: &str| s.chars().filter(|c| !c.is_control() || (lines && *c == '\n')).collect::<String>();
    for e in events {
        match e {
            Event::Text { utf8 } => t.extend(clean(utf8).encode_utf16()),
            Event::Key { scancode: 42, pressed: true, .. } => {
                if t.pop().is_some_and(|u| (0xDC00..0xE000).contains(&u)) && t.last().is_some_and(|u| (0xD800..0xDC00).contains(u)) {
                    t.pop();
                }
            }
            Event::Key { scancode: 25, pressed: true, .. } if ctrl => t.extend(clean(&clipboard()).encode_utf16()),
            Event::Key { scancode: 29, pressed: true, repeat: false, .. } if ctrl => t.clear(),
            _ => {}
        }
    }
    t
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Sign = 1,
    Chest = 2,
}

/// The text in as many action frames as it needs; all but the last say that more comes.
pub fn text_actions(which: Which, text: &[u16]) -> Vec<Vec<u8>> {
    let text = String::from_utf16_lossy(text);
    let parts: Vec<&[u8]> = if text.is_empty() { vec![&[]] } else { text.as_bytes().chunks(ACTION_BYTES - 6).collect() };
    let last = parts.len() - 1;
    let frame = |(i, p): (usize, &&[u8])| {
        let mut b = vec![ACTION_KIND, 7, which as u8, u8::from(i < last)];
        b.extend((p.len() as u16).to_le_bytes());
        b.extend_from_slice(p);
        b.resize(ACTION_BYTES, 0);
        b
    };
    parts.iter().enumerate().map(frame).collect()
}

fn small(b: [u8; 4]) -> Vec<u8> {
    let mut b = b.to_vec();
    b.resize(ACTION_BYTES, 0);
    b
}
/// `Main.CloseNPCChatOrSign`.
pub fn close_sign_action() -> Vec<u8> {
    small([ACTION_KIND, 8, 0, 0])
}
/// `builderAccStatus[slot] = value`.
pub fn builder_action(slot: usize, value: u8) -> Vec<u8> {
    small([ACTION_KIND, 9, slot as u8, value])
}
/// `hideInfo[line] = !hideInfo[line]`.
pub fn info_action(line: usize) -> Vec<u8> {
    small([ACTION_KIND, 10, line as u8, 0])
}

/// What a frame or a click asks for: sounds and actions for the game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub sounds: Vec<i32>,
    pub actions: Vec<Vec<u8>>,
}

#[derive(Default)]
pub struct GameText {
    /// The sign being written, and its text so far.
    sign: Option<(i32, Vec<u16>)>,
    pub caret: SignCaret,
    /// The chest being named, its name when it began, and what it is called without one.
    chest: (i32, Vec<u16>, Vec<u16>),
    ctrl: bool,
}

impl GameText {
    pub fn on_sign(&self) -> bool {
        self.sign.is_some()
    }
    /// The text of sign `index` while it is being written.
    pub fn sign_text(&self, index: i32) -> Option<&[u16]> {
        self.sign.as_ref().filter(|s| s.0 == index).map(|s| &s.1[..])
    }

    /// The sign's buttons in the order of `NPCInteractions.All`: `Lang.inter` 52, then 47 while writing, else 48.
    pub fn sign_choices(&self, inter: &[String]) -> Vec<Choice> {
        let of = |kind, n: usize| Choice { kind, label: inter.get(n).map_or(vec![], |s| s.encode_utf16().collect()), show_exclamation: false, coin_value: 0, chat_color: None };
        vec![of(CLOSE, 52), of(EDIT, if self.on_sign() { 47 } else { 48 })]
    }

    /// A click on one of the sign's buttons. The game makes the sounds of Save and Close.
    pub fn sign_click(&mut self, kind: i32, index: i32, text: &[u16]) -> Asked {
        let mut a = Asked::default();
        match (kind, self.sign.take()) {
            (CLOSE, _) => a.actions.push(close_sign_action()),
            (EDIT, Some((_, t))) => a.actions = text_actions(Which::Sign, &t),
            (EDIT, None) => {
                self.sign = Some((index, text.to_vec()));
                a.sounds.push(12);
            }
            (_, s) => self.sign = s,
        }
        a
    }

    /// `ChestUI.RenameChest`: begins, or takes the name.
    pub fn rename_click(&mut self, field: &mut ChestRenameField, chest: i32, name: &[u16], default: &str) -> Asked {
        if field.active {
            return self.name_chest(field);
        }
        let default: Vec<u16> = default.encode_utf16().collect();
        *field = ChestRenameField { active: true, text: if name.is_empty() { default.clone() } else { name.to_vec() }, ..Default::default() };
        self.chest = (chest, name.to_vec(), default);
        Asked { sounds: vec![12], actions: vec![] }
    }
    /// `ChestUI.RenameChestCancel`.
    pub fn rename_cancel(field: &mut ChestRenameField) -> Asked {
        *field = Default::default();
        Asked { sounds: vec![12], actions: vec![] }
    }
    /// `ChestUI.RenameChestSubmit`: the name without one is no name.
    fn name_chest(&mut self, field: &mut ChestRenameField) -> Asked {
        let mut text = std::mem::take(field).text;
        if text == self.chest.2 {
            text.clear();
        }
        Asked { sounds: vec![12], actions: if text == self.chest.1 { vec![] } else { text_actions(Which::Chest, &text) } }
    }

    /// One frame: the keys go into what is being written. `sign` and `chest` are the open ones (-1 none), `saved` the sign's text.
    pub fn frame(&mut self, events: &[Event], sign: i32, saved: &[u16], chest: i32, field: &mut ChestRenameField, clipboard: &dyn Fn() -> String) -> Asked {
        let (mut enter, mut escape) = (false, false);
        for e in events {
            match e {
                Event::Key { scancode: 40 | 88, pressed: true, repeat: false, .. } => enter = true,
                Event::Key { scancode: 41, pressed: true, repeat: false, .. } => escape = true,
                Event::Key { scancode: 224 | 228, pressed, .. } => self.ctrl = *pressed,
                _ => {}
            }
        }
        if let Some((index, text)) = self.sign.take() {
            let typed = type_into(&text, events, self.ctrl, true, clipboard);
            let edit = SignEditIn { edit_sign: true, sign_open: sign == index, sign_text: saved, npc_chat_text: &text, typed: Some(&typed), keyboard_blocks: false, input_enter: enter, input_escape: escape };
            let out = sign_edit_update(&edit);
            if !out.close_edit {
                self.sign = out.npc_chat_text.map(|t| (index, t));
            }
        } else if field.active {
            if chest != self.chest.0 {
                *field = Default::default();
                // Another chest was opened: `editChest` ends with a sound (Player.cs 33204).
                return Asked { sounds: if chest == -1 { vec![] } else { vec![12] }, actions: vec![] };
            }
            field.text = type_into(&field.text, events, self.ctrl, false, clipboard);
            if enter {
                return self.name_chest(field);
            }
            if escape {
                return Self::rename_cancel(field);
            }
        }
        Asked::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    fn typed(s: &str) -> Event {
        Event::Text { utf8: s.into() }
    }
    fn key(scancode: u32) -> Event {
        Event::Key { scancode, keycode: 0, pressed: true, repeat: false }
    }
    fn no_clip() -> String {
        String::new()
    }

    #[test]
    fn a_sign_is_written_with_lines_and_saved() {
        let mut t = GameText::default();
        assert_eq!(t.sign_click(EDIT, 4, &u("a")).sounds, vec![12]);
        let mut f = ChestRenameField::default();
        t.frame(&[typed("b"), key(40)], 4, &u("a"), -1, &mut f, &no_clip);
        t.frame(&[typed("c")], 4, &u("a"), -1, &mut f, &no_clip);
        assert_eq!(t.sign_text(4), Some(&u("ab\nc")[..]));
        let a = t.sign_click(EDIT, 4, &u("a"));
        assert_eq!((a.actions.len(), &a.actions[0][..10], t.on_sign()), (1, &[0x93, 7, 1, 0, 4, 0, b'a', b'b', b'\n', b'c'][..], false));
    }

    #[test]
    fn a_sign_left_or_escaped_keeps_its_text() {
        let mut f = ChestRenameField::default();
        for (events, open) in [(vec![key(41)], 4), (vec![], -1)] {
            let mut t = GameText::default();
            t.sign_click(EDIT, 4, &u("a"));
            assert_eq!(t.frame(&events, open, &u("a"), -1, &mut f, &no_clip), Asked::default());
            assert!(!t.on_sign());
        }
    }

    #[test]
    fn a_chest_gets_a_name_by_enter_and_loses_it_with_its_own() {
        let (mut t, mut f) = (GameText::default(), ChestRenameField::default());
        t.rename_click(&mut f, 7, &[], "Chest");
        assert_eq!(f.text, u("Chest"));
        let a = t.frame(&[typed("s"), key(40)], -1, &[], 7, &mut f, &no_clip);
        assert_eq!((&a.actions[0][..12], f.active), (&[0x93, 7, 2, 0, 6, 0, b'C', b'h', b'e', b's', b't', b's'][..], false));
        // The name is the default again: none is sent for a chest without one.
        t.rename_click(&mut f, 7, &[], "Chest");
        assert!(t.frame(&[key(40)], -1, &[], 7, &mut f, &no_clip).actions.is_empty());
        t.rename_click(&mut f, 7, &u("Ore"), "Chest");
        t.frame(&[], -1, &[], -1, &mut f, &no_clip);
        assert!(!f.active, "the chest was closed");
    }

    #[test]
    fn a_long_text_goes_in_parts() {
        let a = text_actions(Which::Sign, &u(&"ä".repeat(700)));
        assert_eq!((a.len(), a[0][3], a[1][3]), (2, 1, 0));
        let bytes: Vec<u8> = a.iter().flat_map(|b| b[6..6 + u16::from_le_bytes([b[4], b[5]]) as usize].to_vec()).collect();
        assert_eq!(String::from_utf8(bytes).unwrap(), "ä".repeat(700));
    }
}
