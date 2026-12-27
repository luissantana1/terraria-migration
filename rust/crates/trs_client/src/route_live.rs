//! Plan 72, 10a.6a (owed item 9, the owner's inventory part): the live producer for the click router. Each frame it takes the
//! hovered slot (from the inventory grid's hit test, [`grid_slot_at`], or a chest, bank or shop slot's hover), builds the
//! router's facts from the slot's item record (`ItemSlot` helpers: `CanBeEquipped` Item.cs 1160-1177, `canFavoriteAt`,
//! `canItemSwapAt`, `ItemID.Sets.HasItemSwap`, `OpenableBag`), pushes the records of [`ClickRouter::route_slot`] into a
//! [`CommandQueue`], and copies at most [`RECORDS_PER_TICK`] of them into the tick's up-frame ([`fill_up`]).
//!
//! The host does NOT apply the up-frame commands yet (10a.11): this is the producer side only. It is tested against the up-frame
//! encoder ([`crate::host_link::encode_up`] and `decode_up`). Nothing calls [`LiveRoute::route_hovered`] in the running client
//! yet: the owner's inventory is open only under the input layer (10a.11), so the driver stays off until the open state has a
//! live owner (the caller passes `inventory_open`).
//!
//! Client-kept values here: the router's click clocks and its hover-clear key ([`ClickRouter`]), the stack-split clocks (the
//! caller's). No new command kind and no input bit: kinds 2-7 and 23 exist (plans 70 and 71).

use terraria_rs::item::id_sets::{HAS_ITEM_SWAP, OPENABLE_BAG};
use terraria_rs::item::native_lookups::{light_pet, proj_hook, vanity_pet};
use terraria_rs::item_record::ItemRecord;
use terraria_rs::player::{PlayerLocalInput, PLAYER_LOCAL_COMMAND_SLOTS};

use crate::click_router::{ClickRouter, RouteInput, SlotFacts};
use crate::item_inputs::StackSplitClocks;
use crate::senders::CommandQueue;

/// `Main.inventoryScale` while the inventory draws (DrawInventory 41910 sets 0.85 before the grid).
pub const INVENTORY_SCALE: f32 = 0.85;

/// The grid's columns and rows (DrawInventory's `i < 10`, `j < 5`), the slot index `i + j * 10` (`num9`).
pub const GRID_COLUMNS: i32 = 10;
pub const GRID_ROWS: i32 = 5;

/// The hit test of the inventory grid (DrawInventory 41919-41926 and the cell loop): the slot under `mouse`, or None. The cell
/// origin is `(int)(20 + i * 56 * 0.85)` (`num7`, `num8`; the offsets `num` and `num2` are 0), and a cell holds the mouse inclusively
/// while it lies within `origin` to `origin + size * 0.85`, where `size` is the inventory back texture's size (the real texture
/// size, from the asset dims). `ignore_mouse_interface` (`PlayerInput.IgnoreMouseInterface`) turns the test off.
pub fn grid_slot_at(mouse: [i32; 2], back_size: [f32; 2], ignore_mouse_interface: bool) -> Option<i32> {
    if ignore_mouse_interface {
        return None;
    }
    let [mx, my] = mouse;
    for i in 0..GRID_COLUMNS {
        for j in 0..GRID_ROWS {
            let x = (20.0 + (i * 56) as f32 * INVENTORY_SCALE) as i32;
            let y = (20.0 + (j * 56) as f32 * INVENTORY_SCALE) as i32;
            let inside_x = mx >= x && (mx as f32) <= x as f32 + back_size[0] * INVENTORY_SCALE;
            let inside_y = my >= y && (my as f32) <= y as f32 + back_size[1] * INVENTORY_SCALE;
            if inside_x && inside_y {
                return Some(i + j * GRID_COLUMNS);
            }
        }
    }
    None
}

/// `canFavoriteAt[context]` (ItemSlot.cs 358-364): the contexts whose items can be favourited.
pub fn can_favorite_at(context: i32) -> bool {
    matches!(context, 0 | 1 | 2 | 32)
}

/// `canItemSwapAt[context]` (ItemSlot.cs 423-428): the contexts where an item swap applies.
pub fn can_item_swap_at(context: i32) -> bool {
    matches!(context, 0 | 3 | 4 | 8 | 10 | 32)
}

/// `Item.CanBeEquipped()` (Item.cs 1160-1177): not a head, body, leg, accessory, hook, mount, or a buff item (a vanity
/// pet, or a light pet, is not equipped as a buff item's effect).
pub fn can_be_equipped(it: &ItemRecord) -> bool {
    let plain = it.head_slot < 0 && it.body_slot < 0 && it.leg_slot < 0 && it.accessory == 0 && (it.shoot <= 0 || !proj_hook(it.shoot)) && it.mount_type < 0;
    if !plain {
        return true;
    }
    if it.buff_type > 0 {
        if !vanity_pet(it.buff_type) {
            return light_pet(it.buff_type);
        }
        return true;
    }
    false
}

/// The router's facts of one slot: `inv[slot]` read from its item record, in `context`.
pub fn slot_facts(context: i32, it: &ItemRecord) -> SlotFacts {
    SlotFacts {
        stack: it.stack,
        can_be_equipped: can_be_equipped(it),
        dye: it.dye > 0,
        openable_bag: OPENABLE_BAG.get(it.type_) == 1,
        has_item_swap: HAS_ITEM_SWAP.get(it.type_) == 1,
        can_favorite: can_favorite_at(context),
        can_item_swap_at: can_item_swap_at(context),
        new_and_shiny: it.new_and_shiny != 0,
    }
}

/// The hovered slot of this tick: its context, slot, item record and the container key (`player.chest`, -1 none) of the clear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoveredSlot {
    pub context: i32,
    pub slot: i32,
    pub item: ItemRecord,
    pub container: i32,
}

/// The tick's values the router reads that are not the hovered slot's (the mouse and the flags of the frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteFrame {
    pub mouse_left: bool,
    pub mouse_right: bool,
    /// `Main.cursorOverride` (-1 when none).
    pub cursor_override: i32,
    pub shift_held: bool,
    pub control_held: bool,
    pub gamepad_ui: bool,
    pub pending_actions: bool,
    /// `Main.mouseItem.IsAir || !Item.CanStack(inv[slot], Main.mouseItem)`.
    pub mouse_item_cannot_stack: bool,
    pub item_animation: bool,
    pub item_time: bool,
    pub mouse_fits_ammo: bool,
    pub shift_tile_entity: bool,
    pub menu_open: bool,
    pub journey: bool,
}

impl Default for RouteFrame {
    fn default() -> Self {
        RouteFrame {
            mouse_left: false,
            mouse_right: false,
            cursor_override: -1,
            shift_held: false,
            control_held: false,
            gamepad_ui: false,
            pending_actions: false,
            mouse_item_cannot_stack: false,
            item_animation: false,
            item_time: false,
            mouse_fits_ammo: false,
            shift_tile_entity: false,
            menu_open: false,
            journey: false,
        }
    }
}

/// The live route: the router (with its clocks), the queue of records waiting for the sim, and the stack-split clocks.
#[derive(Clone, Debug, Default)]
pub struct LiveRoute {
    pub router: ClickRouter,
    pub queue: CommandQueue,
    pub stack_split: StackSplitClocks,
    /// The chest and the shop of the last frame (`None` before the first).
    windows: Option<(i32, i32)>,
}

impl LiveRoute {
    /// A chest that opens or closes sets `Main.stackSplit` to 600 (Player.cs 33225-33563), a shop that opens to 9999 (`OpenShop`): the
    /// button that did it takes or buys nothing until it is let go.
    pub fn note_windows(&mut self, chest: i32, shop: i32) {
        let (was_chest, was_shop) = self.windows.replace((chest, shop)).unwrap_or((chest, shop));
        if shop != was_shop && shop != 0 {
            self.stack_split.stack_split = 9999;
        } else if chest != was_chest {
            self.stack_split.stack_split = 600;
        }
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// Routes the hovered slot for this tick and queues its records. Does nothing while the inventory is closed (the grid is not
    /// drawn, so no slot is hovered; `inventory_open` is the caller's value). Returns the number of records pushed.
    pub fn route_hovered(&mut self, inventory_open: bool, hovered: Option<HoveredSlot>, frame: &RouteFrame) -> usize {
        if !inventory_open {
            return 0;
        }
        let Some(h) = hovered else {
            return 0;
        };
        let input = RouteInput {
            context: h.context,
            slot: h.slot,
            facts: slot_facts(h.context, &h.item),
            mouse_left: frame.mouse_left,
            mouse_right: frame.mouse_right,
            cursor_override: frame.cursor_override,
            shift_held: frame.shift_held,
            control_held: frame.control_held,
            gamepad_ui: frame.gamepad_ui,
            pending_actions: frame.pending_actions,
            container: h.container,
            mouse_item_cannot_stack: frame.mouse_item_cannot_stack,
            item_animation: frame.item_animation,
            item_time: frame.item_time,
            mouse_fits_ammo: frame.mouse_fits_ammo,
            shift_tile_entity: frame.shift_tile_entity,
            menu_open: frame.menu_open,
            journey: frame.journey,
        };
        self.router.route_slot(&input, &self.stack_split, &mut self.queue)
    }

    /// Copies the queued records into the tick's up-frame, at most [`RECORDS_PER_TICK`] in total (the rest stay queued for the
    /// next tick). Returns the number copied.
    pub fn fill_up(&mut self, input: &mut PlayerLocalInput) -> usize {
        self.queue.fill(input)
    }

    /// Ends the frame's draw: the release clocks (`ClickClocks::end_draw`), as the frame's mouse left them.
    pub fn end_draw(&mut self, mouse_left: bool, mouse_right: bool) {
        self.router.clocks.end_draw(mouse_left, mouse_right);
    }
}

/// The records one up-frame carries at most (the channel's slots; the producer side never writes more).
pub const UP_RECORDS: usize = PLAYER_LOCAL_COMMAND_SLOTS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_link::{decode_up, encode_up};
    use crate::senders::RECORDS_PER_TICK;
    use terraria_rs::player::{PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, PLAYER_LOCAL_CMD_SLOT_LEFT};

    fn item(t: i32, stack: i32) -> ItemRecord {
        ItemRecord { type_: t, stack, head_slot: -1, body_slot: -1, leg_slot: -1, mount_type: -1, ..ItemRecord::default() }
    }

    fn hovered(context: i32, slot: i32, it: ItemRecord) -> Option<HoveredSlot> {
        Some(HoveredSlot { context, slot, item: it, container: -1 })
    }

    #[test]
    fn grid_hit_test_finds_the_cell_under_the_mouse() {
        // Cell (0, 0) spans x 20..=20+52*0.85 (= 64.2), y the same; slot 0.
        assert_eq!(grid_slot_at([25, 25], [52.0, 52.0], false), Some(0));
        // Column 1 starts at (int)(20 + 56 * 0.85) = 67; row 1 at 67.
        assert_eq!(grid_slot_at([70, 70], [52.0, 52.0], false), Some(11));
        // The last cell: column 9, row 4 (slot 49).
        let x = (20.0 + 9.0 * 56.0 * 0.85) as i32 + 5;
        let y = (20.0 + 4.0 * 56.0 * 0.85) as i32 + 5;
        assert_eq!(grid_slot_at([x, y], [52.0, 52.0], false), Some(49));
        // The gap between cells and the outside are no slot; the ignore gate turns the test off.
        assert_eq!(grid_slot_at([66, 25], [52.0, 52.0], false), None);
        assert_eq!(grid_slot_at([25, 25], [52.0, 52.0], true), None);
    }

    #[test]
    fn favourite_and_swap_contexts_match_the_tables() {
        for c in [0, 1, 2, 32] {
            assert!(can_favorite_at(c));
        }
        assert!(!can_favorite_at(3));
        for c in [0, 3, 4, 8, 10, 32] {
            assert!(can_item_swap_at(c));
        }
        assert!(!can_item_swap_at(1));
    }

    #[test]
    fn can_be_equipped_follows_the_item_slots() {
        assert!(!can_be_equipped(&item(1, 1)));
        let armor = ItemRecord { head_slot: 3, ..item(1, 1) };
        assert!(can_be_equipped(&armor));
        let acc = ItemRecord { accessory: 1, ..item(1, 1) };
        assert!(can_be_equipped(&acc));
        let mount = ItemRecord { mount_type: 2, ..item(1, 1) };
        assert!(can_be_equipped(&mount));
    }

    #[test]
    fn slot_facts_read_the_record_and_the_context() {
        let it = ItemRecord { dye: 2, new_and_shiny: 1, ..item(1, 7) };
        let f = slot_facts(0, &it);
        assert_eq!(f.stack, 7);
        assert!(f.dye);
        assert!(f.new_and_shiny);
        assert!(f.can_favorite);
        assert!(f.can_item_swap_at);
        let f3 = slot_facts(3, &ItemRecord { new_and_shiny: 0, ..item(1, 1) });
        assert!(!f3.can_favorite);
        assert!(f3.can_item_swap_at);
        assert!(!f3.new_and_shiny);
    }

    #[test]
    fn closed_inventory_routes_nothing() {
        let mut r = LiveRoute::new();
        let it = ItemRecord { new_and_shiny: 1, ..item(1, 1) };
        assert_eq!(r.route_hovered(false, hovered(0, 3, it), &RouteFrame::default()), 0);
        assert!(r.queue.is_empty());
    }

    #[test]
    fn a_left_press_edge_queues_one_kind_b_record_and_the_up_frame_carries_it() {
        let mut r = LiveRoute::new();
        r.router.clocks.mouse_left_release = true;
        let frame = RouteFrame { mouse_left: true, ..RouteFrame::default() };
        let n = r.route_hovered(true, hovered(0, 3, item(1, 1)), &frame);
        assert_eq!(n, 1);
        let mut up = PlayerLocalInput { player: 0, ..PlayerLocalInput::default() };
        assert_eq!(r.fill_up(&mut up), 1);
        assert_eq!(up.command_count, 1);
        let kind = { up.commands[0].kind };
        assert_eq!(kind, PLAYER_LOCAL_CMD_SLOT_LEFT);
        // The up-frame encoder carries the record and decodes back to the same input.
        let payload = encode_up(&up).expect("encodes");
        let back = decode_up(&payload).expect("decodes");
        assert_eq!(back.command_count, 1);
        assert_eq!({ back.commands[0].kind }, PLAYER_LOCAL_CMD_SLOT_LEFT);
        assert_eq!({ back.commands[0].ints }[..2], [0, 3]);
    }

    #[test]
    fn a_new_and_shiny_slot_is_cleared_once_per_hover() {
        let mut r = LiveRoute::new();
        let it = ItemRecord { new_and_shiny: 1, ..item(1, 1) };
        let frame = RouteFrame::default();
        assert_eq!(r.route_hovered(true, hovered(0, 5, it), &frame), 1);
        // The same hover next tick: the clear is not sent again.
        assert_eq!(r.route_hovered(true, hovered(0, 5, it), &frame), 0);
        let mut up = PlayerLocalInput::default();
        r.fill_up(&mut up);
        assert_eq!({ up.commands[0].kind }, PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY);
    }

    #[test]
    fn the_up_frame_takes_four_records_and_keeps_the_rest_queued() {
        let mut r = LiveRoute::new();
        for k in 0..6 {
            r.queue.push(slot_record(k));
        }
        let mut up = PlayerLocalInput::default();
        assert_eq!(r.fill_up(&mut up), RECORDS_PER_TICK);
        assert_eq!(up.command_count as usize, UP_RECORDS);
        assert_eq!(r.queue.len(), 2);
        let mut next = PlayerLocalInput::default();
        assert_eq!(r.fill_up(&mut next), 2);
        assert_eq!({ next.commands[0].ints }[1], 4);
    }

    fn slot_record(k: i32) -> terraria_rs::player::PlayerLocalCommand {
        crate::item_inputs::slot_left_record(0, k, 0)
    }

    #[test]
    fn the_button_that_opens_a_chest_or_a_shop_waits_until_it_is_let_go() {
        let mut r = LiveRoute::new();
        r.note_windows(-1, 0);
        assert!(r.stack_split.split_gate_open());
        r.note_windows(12, 0);
        assert_eq!(r.stack_split.stack_split, 600);
        r.stack_split.update_step(false, false, false);
        r.note_windows(12, 0);
        assert!(r.stack_split.split_gate_open(), "let go: the next press works");
        r.note_windows(-1, 4);
        assert_eq!(r.stack_split.stack_split, 9999);
        r.stack_split.update_step(false, false, false);
        r.note_windows(-1, 0);
        assert!(r.stack_split.split_gate_open(), "a shop that closes sets nothing");
    }

    #[test]
    fn stack_split_clocks_default_to_the_open_gate() {
        let r = LiveRoute::new();
        assert_eq!(r.stack_split, StackSplitClocks::default());
    }
}
