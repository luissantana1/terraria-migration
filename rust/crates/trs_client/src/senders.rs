//! Plan 71, 9e1: the live senders of command kinds 8-10 and the per-tick command queue (kinds 2-10 share it).
//!
//! The UI writes out events (`ChestPanelOut`, `InventorySortOut`, `ShopPanelOut`); this module turns them into
//! `PlayerLocalCommand` records. The records are pushed into a [`CommandQueue`] and copied into the local player's
//! [`PlayerLocalInput`] at most [`RECORDS_PER_TICK`] (4) per tick; the rest waits for the next tick and is never dropped
//! (plan 71 risk 3; a larger channel would be an ABI change).
//!
//! The wire formats are fixed in `terraria_rs::player` (kinds 8 to 10, `player.rs` 1837-1842); no layout is changed here.
//! Kinds 2-7 (slot clicks) are built by `item_inputs.rs` and chosen by `click_router.rs`.

use std::collections::VecDeque;

use terraria_rs::player::u56_slot::SLOT_FLAG_PENDING_ACTIONS;
use terraria_rs::player::{PlayerLocalCommand, PlayerLocalInput, PLAYER_LOCAL_CMD_INV_SORT, PLAYER_LOCAL_CMD_SHOP_BUY, PLAYER_LOCAL_COMMAND_SLOTS};
use trs_ui::inworld::{ChestPanelOut, ShopButton, ShopPanelOut};

use crate::item_inputs::{chest_button_record, StackSplitClocks};

/// Command records the sim takes per tick (`PlayerLocalInput.commands`, [`PLAYER_LOCAL_COMMAND_SLOTS`]).
pub const RECORDS_PER_TICK: usize = PLAYER_LOCAL_COMMAND_SLOTS;

/// The chest panel's button ids that are native commands (kind 8): 0 loot all, 1 deposit all, 2 quick stack, 3 restock,
/// 4 sort. Ids 5 and 6 are the client's rename (`RenameChest`, `RenameChestCancel`): no record.
pub const CHEST_NATIVE_BUTTONS: usize = 5;

/// Records waiting for the sim channel, in push order. Filled by the UI's out events during a frame, drained once per tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandQueue {
    pending: VecDeque<PlayerLocalCommand>,
}

impl CommandQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a record at the back of the queue.
    pub fn push(&mut self, rec: PlayerLocalCommand) {
        self.pending.push_back(rec);
    }

    /// Records still waiting (after the last [`CommandQueue::fill`]).
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Copies waiting records into the free command slots of `input` (those after its `command_count`), in push order, up to
    /// [`RECORDS_PER_TICK`] in total. Records that do not fit stay queued for the next tick. Returns how many were copied.
    pub fn fill(&mut self, input: &mut PlayerLocalInput) -> usize {
        let mut n = (input.command_count as usize).min(RECORDS_PER_TICK);
        let start = n;
        while n < RECORDS_PER_TICK {
            let Some(rec) = self.pending.pop_front() else { break };
            input.commands[n] = rec;
            n += 1;
        }
        input.command_count = n as u8;
        n - start
    }
}

/// The client facts of the shop buy word (kind 10, `ints[2]`): bits 0..8 `Main.stackSplit`, bits 8..16 `Main.superFastStack`,
/// bit 16 `Main.cursorOverride == 2` (`PLAYER_LOCAL_CMD_SHOP_BUY` doc, `player.rs`). Bits 17..32 are zero.
pub fn shop_facts_word(clocks: &StackSplitClocks, cursor_override: i32) -> i32 {
    (clocks.stack_split & 0xFF) | ((clocks.super_fast_stack & 0xFF) << 8) | (((cursor_override == 2) as i32) << 16)
}

/// The kind 10 record (`SHOP_BUY`) for a buy click: `ints` are the shop slot (0..=39), the button (0 left, 1 right) and the facts
/// word of [`shop_facts_word`]. Vanilla: `ItemSlot.HandleShopSlot` (context 15), reached from `RightClick` and `LeftClick`.
pub fn shop_buy_record(slot: i32, button: ShopButton, clocks: &StackSplitClocks, cursor_override: i32) -> PlayerLocalCommand {
    let button = match button {
        ShopButton::Left => 0,
        ShopButton::Right => 1,
    };
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SHOP_BUY, reserved: 0, ints: [slot, button, shop_facts_word(clocks, cursor_override)] }
}

/// The kind 10 record for the shop panel's out event, if it made a buy candidate (`ShopPanelOut.buy`).
pub fn shop_buy_from_out(out: &ShopPanelOut, clocks: &StackSplitClocks, cursor_override: i32) -> Option<PlayerLocalCommand> {
    out.buy.map(|c| shop_buy_record(c.slot as i32, c.button, clocks, cursor_override))
}

/// The kind 9 record (`INV_SORT`) for a click on the sort button: `ints[0]` is `SLOT_FLAG_PENDING_ACTIONS` when
/// `Main.LocalPlayerHasPendingInventoryActions()` holds (the only bit the sim reads), `ints[1]` and `ints[2]` are zero.
pub fn inv_sort_record(pending_actions: bool) -> PlayerLocalCommand {
    let flags = if pending_actions { SLOT_FLAG_PENDING_ACTIONS } else { 0 };
    PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_INV_SORT, reserved: 0, ints: [flags, 0, 0] }
}

/// The kind 8 record (`CHEST_BUTTON`) for the chest panel's clicked button, if it is one of the five native buttons.
pub fn chest_button_from_out(out: &ChestPanelOut) -> Option<PlayerLocalCommand> {
    match out.clicked_button {
        Some(b) if b < CHEST_NATIVE_BUTTONS => Some(chest_button_record(b as i32)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::player::u56_slot::{CHEST_BUTTON_QUICK_STACK, CHEST_BUTTON_SORT};
    use terraria_rs::player::{PLAYER_LOCAL_CMD_CHEST_BUTTON, PLAYER_ENTRY_SHOP_BUY};
    use trs_ui::inworld::ShopClick;

    fn rec(kind: u16, n: i32) -> PlayerLocalCommand {
        PlayerLocalCommand { kind, reserved: 0, ints: [n, 0, 0] }
    }

    #[test]
    fn the_queue_copies_at_most_four_records_and_carries_the_rest() {
        let mut q = CommandQueue::new();
        for i in 0..6 {
            q.push(rec(3, i));
        }
        let mut input = PlayerLocalInput::default();
        assert_eq!(q.fill(&mut input), 4, "the sim channel holds four");
        assert_eq!(input.command_count, 4);
        let first: Vec<i32> = input.commands.iter().map(|c| { let ints = c.ints; ints[0] }).collect();
        assert_eq!(first, vec![0, 1, 2, 3], "push order");
        assert_eq!(q.len(), 2, "the overflow waits, nothing is dropped");

        // The next tick: the two carried records come first, then the new one.
        q.push(rec(3, 6));
        let mut next = PlayerLocalInput::default();
        assert_eq!(q.fill(&mut next), 3);
        let order: Vec<i32> = next.commands[..3].iter().map(|c| { let ints = c.ints; ints[0] }).collect();
        assert_eq!(order, vec![4, 5, 6]);
        assert!(q.is_empty());
    }

    #[test]
    fn the_queue_fills_only_the_free_slots_after_records_already_in_the_input() {
        let mut q = CommandQueue::new();
        for i in 0..5 {
            q.push(rec(8, i));
        }
        let mut input = PlayerLocalInput { command_count: 3, ..Default::default() };
        assert_eq!(q.fill(&mut input), 1, "three slots are taken already");
        assert_eq!(input.command_count, 4);
        assert_eq!({ input.commands[3].ints }[0], 0);
        assert_eq!(q.len(), 4);
    }

    #[test]
    fn the_shop_word_packs_the_client_facts() {
        let clocks = StackSplitClocks { stack_split: 5, super_fast_stack: 3, ..StackSplitClocks::default() };
        assert_eq!(shop_facts_word(&clocks, 2), 0x1_0000 | (3 << 8) | 5, "cursor override 2 sets bit 16");
        assert_eq!(shop_facts_word(&clocks, 3), (3 << 8) | 5);
        let r = shop_buy_record(3, ShopButton::Right, &clocks, 2);
        assert_eq!({ r.kind }, PLAYER_LOCAL_CMD_SHOP_BUY);
        assert_eq!({ r.ints }, [3, 1, 0x1_0000 | (3 << 8) | 5]);
        assert_eq!(PLAYER_ENTRY_SHOP_BUY, 904);
    }

    #[test]
    fn a_shop_buy_candidate_becomes_the_kind_10_record_with_the_same_facts_the_fixture_uses() {
        // The fixture of `shop_buy.rs` (kind 10 test in u56_slot.rs): slot 3, right button, stackSplit 5, cursor override 2.
        let clocks = StackSplitClocks { stack_split: 5, ..StackSplitClocks::default() };
        let out = ShopPanelOut { buy: Some(ShopClick { slot: 3, button: ShopButton::Right }), ..Default::default() };
        let r = shop_buy_from_out(&out, &clocks, 2).expect("a candidate");
        assert_eq!({ r.ints }, [3, 1, 0x1_0005]);
        assert!(shop_buy_from_out(&ShopPanelOut::default(), &clocks, 0).is_none());
    }

    #[test]
    fn the_sort_record_carries_only_the_pending_flag() {
        let idle = inv_sort_record(false);
        assert_eq!(({ idle.kind }, { idle.ints }), (PLAYER_LOCAL_CMD_INV_SORT, [0, 0, 0]));
        assert_eq!(PLAYER_LOCAL_CMD_INV_SORT, 9);
        let busy = inv_sort_record(true);
        assert_eq!({ busy.ints }, [SLOT_FLAG_PENDING_ACTIONS, 0, 0]);
    }

    #[test]
    fn the_chest_out_maps_the_five_native_buttons_and_no_others() {
        for b in 0..CHEST_NATIVE_BUTTONS {
            let out = ChestPanelOut { clicked_button: Some(b), ..Default::default() };
            let r = chest_button_from_out(&out).expect("native");
            assert_eq!({ r.kind }, PLAYER_LOCAL_CMD_CHEST_BUTTON);
            assert_eq!({ r.ints }[0], b as i32);
        }
        assert_eq!(chest_button_from_out(&ChestPanelOut { clicked_button: Some(CHEST_NATIVE_BUTTONS), ..Default::default() }), None, "rename is the client's");
        assert_eq!(chest_button_from_out(&ChestPanelOut { clicked_button: Some(6), ..Default::default() }), None);
        assert_eq!(chest_button_from_out(&ChestPanelOut::default()), None);
        assert_eq!(CHEST_BUTTON_QUICK_STACK, 2);
        assert_eq!(CHEST_BUTTON_SORT, 4);
    }
}
