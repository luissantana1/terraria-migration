//! The clicks on the item slots (`ItemSlot.Handle`: `OverrideHover`, `LeftClick`, `RightClick`). The client finds the slot under the
//! mouse, shows the pointer the held keys ask for, and sends the click; the game decides with vanilla's own methods
//! (`trs_game/src/commands.rs`, kinds 3, 4 and 30).

use crate::alt_click::{alternate_click_action, AltFacts};
use crate::item_inputs::StackSplitClocks;
use terraria_rs::item_record::ItemRecord;
use terraria_rs::player::PlayerLocalCommand;

/// The command of a press with a key held, and of the Journey grid (context 29, the slot is the item).
pub const SLOT_KEYS: u16 = 30;
/// The key of a hotbar slot while the pointer is on an item: context, slot, hotbar slot. The game swaps them or chooses the slot (`quality::hotbar_swap`).
pub const HOTBAR_KEY: u16 = 31;
/// `ItemSlot.Context.CreativeInfinite`.
pub const INFINITE: i32 = 29;

/// The slot under the mouse and its item.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub context: i32,
    pub slot: i32,
    pub item: ItemRecord,
}

/// `ShiftInUse`, `ControlInUse`, `Main.FavoriteKey`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Keys {
    pub shift: bool,
    pub control: bool,
    pub favourite: bool,
}

/// The windows that change what Shift does, and the two settings.
#[derive(Clone, Copy, Debug, Default)]
pub struct Windows {
    pub npc_shop: i32,
    pub chest: i32,
    pub research: bool,
    pub reforge: bool,
    pub guide: bool,
    pub disable_quick_trash: bool,
    pub disable_left_shift_trash: bool,
}

/// The mouse buttons of this frame and whether they went down in it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Buttons {
    pub left_press: bool,
    pub right: bool,
    pub right_press: bool,
}

fn air(i: &ItemRecord) -> bool {
    i.type_ <= 0 || i.stack <= 0
}

/// A free place for the item among these (a guess for the pointer; the game asks its own rules).
fn fits<'a>(item: &ItemRecord, mut places: impl Iterator<Item = &'a ItemRecord>) -> bool {
    places.any(|p| air(p) || (p.type_ == item.type_ && p.stack < p.max_stack))
}

/// What the key of a hotbar slot does over this slot; `None`: only what it does everywhere.
pub fn hotbar_key(s: &Slot, hotbar: i32) -> Option<PlayerLocalCommand> {
    (matches!(s.context, 0..=4 | 32) && !air(&s.item)).then_some(PlayerLocalCommand { kind: HOTBAR_KEY, reserved: 0, ints: [s.context, s.slot, hotbar] })
}

/// `Main.cursorOverride` as `OverrideHover` sets it.
pub fn cursor<'a>(s: &Slot, keys: Keys, w: &Windows, inventory: impl Iterator<Item = &'a ItemRecord>, chest: impl Iterator<Item = &'a ItemRecord>) -> Option<i32> {
    if air(&s.item) || s.context == 34 {
        return None;
    }
    if keys.favourite && matches!(s.context, 0..=2 | 32 | 8..=12) {
        return Some(3);
    }
    let item = &s.item;
    let facts = AltFacts {
        favorited: item.favorited != 0,
        item_type: item.type_,
        item_material: item.material != 0,
        item_can_have_prefixes: terraria_rs::item::prefix::can_have_prefixes(item.type_, item.accessory != 0, item.vanity != 0),
        control_in_use: keys.control,
        shift_in_use: keys.shift,
        disable_left_shift_trash_can: w.disable_left_shift_trash,
        disable_quick_trash: w.disable_quick_trash,
        npc_shop: w.npc_shop,
        research_menu: w.research,
        reforge_menu: w.reforge,
        guide_menu: w.guide,
        chest_open: w.chest != -1,
        chest_can_place: fits(item, chest),
        can_take_to_personal: fits(item, inventory),
        ..AltFacts::default()
    };
    alternate_click_action(s.context, &facts).map(|a| a.cursor_override())
}

/// The records of this frame's buttons over the slot. A held right button takes one more each time the split clock lets it.
pub fn clicks(s: &Slot, keys: Keys, w: &Windows, b: Buttons, clocks: &mut StackSplitClocks) -> Vec<PlayerLocalCommand> {
    let record = |kind: u16, ints: [i32; 3]| PlayerLocalCommand { kind, reserved: 0, ints };
    let held = keys.shift as i32 | (keys.control as i32) << 1 | (keys.favourite as i32) << 2 | (w.research as i32) << 3;
    let mut out = Vec::new();
    if s.context == 34 {
        return out;
    }
    if b.left_press {
        out.push(match held & 7 != 0 || s.context == INFINITE {
            true => record(SLOT_KEYS, [s.context, s.slot, held | 1 << 4]),
            false => record(3, [s.context, s.slot, 3]),
        });
        if s.context == 15 {
            // A sale sets `Main.stackSplit` to 9999 (ItemSlot.cs 1211): the held button does not buy the item back.
            clocks.stack_split = 9999;
        }
    }
    let open = clocks.split_gate_open();
    if b.right && !b.left_press && !air(&s.item) && !matches!(s.context, 6 | 15) && (open || b.right_press) {
        let (fast, delay, split) = (clocks.super_fast_stack & 0xff, clocks.stack_delay & 0xff, clocks.stack_split.clamp(0, 255));
        out.push(match s.context == INFINITE {
            true => record(SLOT_KEYS, [s.context, s.slot, held | 1 << 5 | (b.right_press as i32) << 6 | fast << 8 | split << 16]),
            false => record(4, [s.context, s.slot, 1 | (b.right_press as i32) << 1 | fast << 8 | delay << 16 | split << 24]),
        });
        if open {
            clocks.refresh_cooldown();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(context: i32) -> Slot {
        Slot { context, slot: 4, item: ItemRecord { type_: 9, stack: 5, max_stack: 9999, ..ItemRecord::default() } }
    }

    #[test]
    fn a_plain_press_is_a_left_click_and_a_key_makes_it_kind_30() {
        let (w, mut c) = (Windows { chest: -1, ..Windows::default() }, StackSplitClocks::default());
        let press = Buttons { left_press: true, ..Buttons::default() };
        let got = clicks(&slot(0), Keys::default(), &w, press, &mut c);
        assert_eq!(({ got[0].kind }, { got[0].ints }), (3, [0, 4, 3]));
        let got = clicks(&slot(3), Keys { shift: true, ..Keys::default() }, &w, press, &mut c);
        assert_eq!(({ got[0].kind }, { got[0].ints }), (30, [3, 4, 1 | 1 << 4]));
    }

    #[test]
    fn a_hotbar_key_goes_with_an_item_that_can_be_moved() {
        let got = hotbar_key(&slot(3), 9).unwrap();
        assert_eq!(({ got.kind }, { got.ints }), (31, [3, 4, 9]));
        // Not in a shop, on what is worn, or on an empty slot.
        assert!([15, 8, 29].iter().all(|c| hotbar_key(&slot(*c), 9).is_none()));
        assert!(hotbar_key(&Slot { item: ItemRecord::default(), ..slot(0) }, 9).is_none());
    }

    #[test]
    fn a_held_right_button_waits_for_the_split_clock() {
        let (w, mut c) = (Windows::default(), StackSplitClocks::default());
        let b = Buttons { right: true, right_press: true, ..Buttons::default() };
        assert_eq!(clicks(&slot(0), Keys::default(), &w, b, &mut c).len(), 1);
        assert_eq!(c.stack_split, 30);
        assert!(clicks(&slot(0), Keys::default(), &w, Buttons { right_press: false, ..b }, &mut c).is_empty());
        c.stack_split = 1;
        assert_eq!(clicks(&slot(0), Keys::default(), &w, Buttons { right_press: false, ..b }, &mut c).len(), 1);
    }

    #[test]
    fn the_pointer_follows_the_keys() {
        let w = Windows { chest: -1, disable_left_shift_trash: true, ..Windows::default() };
        let none = || std::iter::empty::<&ItemRecord>();
        let space = ItemRecord::default();
        let at = |context, keys, w: &Windows| cursor(&slot(context), keys, w, std::iter::once(&space), none());
        assert_eq!(at(0, Keys { control: true, ..Keys::default() }, &w), Some(6));
        assert_eq!(at(0, Keys { control: true, ..Keys::default() }, &Windows { npc_shop: 1, ..w }), Some(10));
        assert_eq!(at(0, Keys { favourite: true, ..Keys::default() }, &w), Some(3));
        assert_eq!(at(3, Keys { shift: true, ..Keys::default() }, &w), Some(8));
        assert_eq!(at(10, Keys { shift: true, ..Keys::default() }, &w), Some(7));
        assert_eq!(at(0, Keys { shift: true, ..Keys::default() }, &w), None);
    }

    #[test]
    fn a_sale_holds_the_split_until_the_button_is_let_go() {
        let mut c = StackSplitClocks::default();
        let press = Buttons { left_press: true, ..Buttons::default() };
        assert_eq!(clicks(&slot(15), Keys::default(), &Windows { npc_shop: 1, chest: -1, ..Windows::default() }, press, &mut c).len(), 1);
        c.update_step(true, false, false);
        assert!(!c.split_gate_open(), "the held button does not buy it back");
        c.update_step(false, false, false);
        assert!(c.split_gate_open());
    }
}
