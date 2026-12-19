//! Plan 71, 9e1: the click router. It turns the mouse state of a tick and the hovered slot into command records (kinds 2-7 for
//! the owner's inventory and kind 9 for the sort button), following the branch order of vanilla's `ItemSlot.LeftClick`,
//! `ItemSlot.RightClick` and `ItemSlot.OverrideLeftClick` (pristine `UI/ItemSlot.cs` 702-740, 886-925, 1614-1680).
//!
//! The router decides only which record the C# branch would start (the kind is the client's choice in the wire design:
//! kinds A, D, E); the branch bodies run in the sim. The flags carry the C# booleans as they are (`mouseLeft`,
//! `mouseLeftRelease`, `Main.cursorOverride`, the pending check), so the sim re-derives the edge.
//!
//! Client-kept clocks (UI only, not in the snapshot, list in the status): [`ClickClocks`] (`Main.mouseLeftRelease`,
//! `Main.mouseRightRelease`). `Main.stackSplit`, `stackDelay` and `superFastStack` are [`crate::item_inputs::StackSplitClocks`],
//! `Main.cursorOverride` is a caller value (set by the hover code, `ItemSlot.OverrideHover`).

use terraria_rs::player::clear_new_cmd::CHEST_LAST_SLOT;
use terraria_rs::player::u56_slot::*;
use trs_input::raw_input::RawInput;
use trs_input::xna_gen::Keys;
use trs_ui::inworld::{InventorySortOut, INVENTORY_SORT_POS, INVENTORY_SORT_SIZE};

use crate::item_inputs::{slot_alt_record, slot_equip_record, slot_left_record, slot_right_record, slot_toggle_record, StackSplitClocks};
use crate::senders::{claim_banner_record, clear_new_record, hotbar_select_record, inv_sort_record, npc_interact_record, quick_stack_record, CommandQueue};

/// `Main.mouseLeftRelease` (Main.cs 1764) and `Main.mouseRightRelease` (Main.cs 1766): the buttons were NOT held at the end of the
/// last draw. A press is `mouseLeft && mouseLeftRelease`, so it is an edge: held now, free at the last draw. The static bools start
/// `false` (no press before the first draw).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClickClocks {
    pub mouse_left_release: bool,
    pub mouse_right_release: bool,
}

impl ClickClocks {
    /// The end of `Main.DoDraw`'s normal path (Main.cs 63830-63838): `mouseLeftRelease = !mouseLeft`, `mouseRightRelease = !mouseRight`.
    /// The UI-only and fullscreen-map returns (63508, 63546) set the same values.
    pub fn end_draw(&mut self, mouse_left: bool, mouse_right: bool) {
        self.mouse_left_release = !mouse_left;
        self.mouse_right_release = !mouse_right;
    }

    /// The pause path (Main.cs 17323-17324): both release flags are cleared while the game is paused.
    pub fn pause(&mut self) {
        self.mouse_left_release = false;
        self.mouse_right_release = false;
    }

    /// `mouseLeft && mouseLeftRelease`: a left press edge this tick.
    pub fn left_press(&self, mouse_left: bool) -> bool {
        mouse_left && self.mouse_left_release
    }

    /// `mouseRight && mouseRightRelease`: a right press edge this tick.
    pub fn right_press(&self, mouse_right: bool) -> bool {
        mouse_right && self.mouse_right_release
    }

    /// `mouseLeftRelease = false` after a click the UI consumed (the sort button, Main.cs 42778-42780).
    pub fn consume_left(&mut self) {
        self.mouse_left_release = false;
    }
}

/// The buttons as the router reads them from the raw device state: index 0 is XNA's left, 1 the right. Vanilla's `mouseLeft` is
/// `Triggers.Current.MouseLeft` (PlayerInput.cs 905), which also holds the bound keys; the 9f1 harness passes that value instead.
/// Kind 24 (plan 72 10a.6): the hotbar layer's click (`HotbarOut.change_item`, Some(slot) when the layer accepted a click). Pushes
/// one `HOTBAR_SELECT` record and returns true; nothing when there is no click. The layer already applied vanilla's `!hbLocked` and
/// `!blockMouse` gate, so the record's locked bit is `hb_locked` as the caller reads it.
pub fn route_hotbar_click(change_item: Option<i32>, hb_locked: bool, q: &mut CommandQueue) -> bool {
    match change_item {
        Some(slot) => {
            q.push(hotbar_select_record(slot, hb_locked));
            true
        }
        None => false,
    }
}

/// Plan 72 10a.6 (user decisions 2026-12-18): the banner claim click (BannerClaimingUI's `TryClaimingBanner`) queues kind 25 for
/// `amount` of banner `banner` (1..=65535). Amount 0 is sent only with `clear_new`: the hover's clear of the highlight, no grant
/// (user decision 1, item 1). Any other amount is not sent. Returns whether a record was queued.
pub fn route_banner_claim(banner: i32, amount: i32, clear_new: bool, q: &mut CommandQueue) -> bool {
    if !(0..=65535).contains(&amount) || (amount == 0 && !clear_new) {
        return false;
    }
    q.push(claim_banner_record(banner, amount, clear_new));
    true
}

/// Plan 72 10a.6 follow-up (user decision 2): the quick stack button's click (`QuickStackAllChests`) queues kind 26. The click's sound
/// (12) is the caller's (`stack_to_chests` plays it). Returns whether a record was queued (always, on a click).
pub fn route_quick_stack(q: &mut CommandQueue) -> bool {
    q.push(quick_stack_record());
    true
}

/// Plan 72 10a.7 item 4 (decision 8e3e): an NPC chat choice's click (`NPCChatPanel.DrawButtons`) queues kind 27 with the choice's
/// registry index. Returns whether a record was queued (always, on a click).
pub fn route_npc_interact(index: i32, q: &mut CommandQueue) -> bool {
    q.push(npc_interact_record(index));
    true
}

pub fn mouse_buttons(raw: &RawInput) -> (bool, bool) {
    (raw.mouse.buttons[0], raw.mouse.buttons[1])
}

/// `requests` bit 15 (`Keyboard` shift, `Main.keyState.PressingShift()`): either shift key.
pub fn shift_held(keys: &[Keys]) -> bool {
    keys.iter().any(|k| matches!(k, Keys::LeftShift | Keys::RightShift))
}

/// `requests` bit 16 (`Main.keyState.PressingControl()`): either control key.
pub fn control_held(keys: &[Keys]) -> bool {
    keys.iter().any(|k| matches!(k, Keys::LeftControl | Keys::RightControl))
}

/// The facts of the hovered item that the C# branch tests (`inv[slot]` and the item sets). The caller reads them from the
/// owner's inventory row (`item_inputs::SlotInput`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotFacts {
    pub stack: i32,
    /// `inv[slot].CanBeEquipped()`.
    pub can_be_equipped: bool,
    /// `inv[slot].dye > 0`.
    pub dye: bool,
    /// `ItemID.Sets.OpenableBag[inv[slot].type]`.
    pub openable_bag: bool,
    /// `ItemID.Sets.HasItemSwap[inv[slot].type]`.
    pub has_item_swap: bool,
    /// `canFavoriteAt[context]`.
    pub can_favorite: bool,
    /// `canItemSwapAt[context]`.
    pub can_item_swap_at: bool,
    /// `inv[slot].newAndShiny` (the new-item sparkle): the hover clear (kind 23) is sent while it is set.
    pub new_and_shiny: bool,
}

/// The per-tick inputs of one slot's click routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteInput {
    /// The slot the mouse is over (`ItemSlot.Handle` runs on it). Only contexts 0 and 2 (the owner's inventory) are routed.
    pub context: i32,
    pub slot: i32,
    pub facts: SlotFacts,
    /// `Main.mouseLeft` and `Main.mouseRight` (the trigger readings of this tick).
    pub mouse_left: bool,
    pub mouse_right: bool,
    /// `Main.cursorOverride` (set by `ItemSlot.OverrideHover`; -1 when none).
    pub cursor_override: i32,
    /// `requests` bits 15 and 16 (decision 36).
    pub shift_held: bool,
    pub control_held: bool,
    /// `PlayerInput.UsingGamepadUI`.
    pub gamepad_ui: bool,
    /// `Main.LocalPlayerHasPendingInventoryActions()`.
    pub pending_actions: bool,
    /// `Player.chest` (-1 none, 0.. a world chest, -2 piggy, -3 safe, -4 forge, -5 void vault): the container the hovered slot
    /// belongs to. It is part of the hover key of the clear (kind 23), so the same slot of another container sends again.
    pub container: i32,
    /// `Main.mouseItem.IsAir || !Item.CanStack(inv[slot], Main.mouseItem)`.
    pub mouse_item_cannot_stack: bool,
    /// `player.itemAnimation != 0` (LeftClick) or `> 0` (RightClick; the flag is the same test for both here).
    pub item_animation: bool,
    /// `player.itemTime != 0` (LeftClick).
    pub item_time: bool,
    /// `Main.mouseItem.FitsAmmoSlot()` (context 2).
    pub mouse_fits_ammo: bool,
    /// `tileEntityAnchor.IsInValidUseTileEntity() && ShiftInUse` (OverrideLeftClick's first branch).
    pub shift_tile_entity: bool,
    /// A chest, the shop, the research menu, the reforge menu or the guide craft menu is open (kind D's `SLOT_ALT_FLAG_MENU`).
    pub menu_open: bool,
    /// `Main.IsJourneyMode` (kind D's `SLOT_ALT_FLAG_JOURNEY`).
    pub journey: bool,
}

/// The router. It holds the client-kept click clocks; the stack-split clocks are passed in (they belong to the draw).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClickRouter {
    pub clocks: ClickClocks,
    /// The slot whose hover clear (kind 23) was sent during the current hover (`(context, container, slot)`), so a hovered slot whose
    /// flag is still set in the snapshot is sent once. A tick with the flag clear forgets it (the snapshot shows the clear), so a
    /// later hover of the flagged item sends again. The router is not called off the slots, so a hover that ends elsewhere
    /// keeps the key until the next hovered tick (`route_slot` for a different slot or a clear flag resets it).
    pub clear_sent: Option<(i32, i32, i32)>,
}

/// `Main.cursorOverride` values that make `ItemSlot.OverrideLeftClick` act (vanilla: 2, 3, 6, 7, 8, 9, 10). The host declines
/// a release with them (`SLOT_L_FLAG_OVERRIDE_CURSOR`).
fn cursor_override_acts(cursor: i32) -> bool {
    matches!(cursor, 2 | 3 | 6 | 7 | 8 | 9 | 10)
}

/// The kind C flag word (`SLOT_FLAG_*`) of the right click. `release` is `mouseRightRelease` at this tick.
fn right_flags(r: &RouteInput, f: SlotFacts, release: bool) -> i32 {
    (if r.mouse_right { SLOT_FLAG_MOUSE_RIGHT } else { 0 })
        | (if release { SLOT_FLAG_MOUSE_RIGHT_RELEASE } else { 0 })
        | (if r.gamepad_ui { SLOT_FLAG_GAMEPAD_UI } else { 0 })
        | (if f.can_item_swap_at { SLOT_FLAG_CAN_ITEM_SWAP_AT } else { 0 })
        | (if f.openable_bag { SLOT_FLAG_OPENABLE_BAG } else { 0 })
        | (if f.has_item_swap { SLOT_FLAG_HAS_ITEM_SWAP } else { 0 })
        | (if f.can_be_equipped { SLOT_FLAG_CAN_BE_EQUIPPED } else { 0 })
}

impl ClickRouter {
    /// The hover clear (vanilla's `inv[slot].newAndShiny = false`, the first write after the pending return of `LeftClick` and
    /// `RightClick`, so every hovered tick clears it). Sent once per hover while the flag is set; it comes before the branch
    /// records of the tick, as the write comes before the branches. Returns 1 when it pushed the record.
    fn hover_clear(&mut self, r: &RouteInput, q: &mut CommandQueue) -> usize {
        let key = Some((r.context, r.container, r.slot));
        if r.facts.new_and_shiny {
            if self.clear_sent != key {
                q.push(clear_new_record(r.context, r.slot, r.pending_actions));
                self.clear_sent = key;
                return 1;
            }
        } else if self.clear_sent == key {
            self.clear_sent = None;
        }
        0
    }

    /// Routes the hovered slot's clicks for this tick and pushes only the records whose vanilla branch would act. Returns the
    /// number pushed. A hovered slot with no button pushes nothing. The hover clear also covers the chest and bank contexts
    /// (3, 4, 32), where it is the only record.
    ///
    /// Pending actions: `LeftClick` and `RightClick` return at once (before `newAndShiny` and every branch), so nothing is pushed.
    ///
    /// Left (`LeftClick`): acts only on a press edge (`mouseLeft && mouseLeftRelease`; for contexts 0 and 2 the held case is
    /// `PickItemMovementAction` -1 or 0 with `!flag`, which returns). On the edge: with `cursorOverride == 3` and a favouritable
    /// item, kind A (`SLOT_TOGGLE`); with `cursorOverride == 6`, kind D (`SLOT_ALT`, trash); with `cursorOverride == 2` the click is
    /// the chat's (`ChatManager.AddChatText`), not routed; otherwise kind B (`SLOT_LEFT`). Vanilla's LeftClick never clears
    /// `mouseLeftRelease` itself, so a left record leaves the clock as it is.
    ///
    /// Right (`RightClick`): acts only while the button is held and no item animates. The release-gated branches (openable bag,
    /// item swap, equipment) act only on the release edge (`mouseRightRelease`): kind E (`SLOT_EQUIP`) for the equipment branch
    /// (context 0, `stack == 1`, equippable or dyed, mouse item cannot stack, no bag, no swap), kind C (`SLOT_RIGHT`) for the bag and
    /// the swap, which then clear `mouseRightRelease` (`TryOpenContainer` 1780 and `AfterItemSwap` 1986). The plain pickup (kind C)
    /// acts on a held button when the split gate is open (`stackSplit <= 1`) and the slot holds an item; it uses the stack-split
    /// clocks, and the sim returns the new `stackSplit` in DONE.
    pub fn route_slot(&mut self, r: &RouteInput, clocks: &StackSplitClocks, q: &mut CommandQueue) -> usize {
        if r.pending_actions {
            return 0;
        }
        // The open chest and the banks (contexts 3, 4 and 32): the hover clear only. The other branches are the owner's inventory's
        // (the chest's clicks are not routed yet). Slots 0..=39 (`clear_new_cmd::CHEST_LAST_SLOT`).
        if r.context == 3 || r.context == 4 || r.context == 32 {
            if !(0..=CHEST_LAST_SLOT).contains(&r.slot) {
                return 0;
            }
            return self.hover_clear(r, q);
        }
        if r.context != 0 && r.context != 2 {
            return 0;
        }
        let f = r.facts;
        let mut pushed = self.hover_clear(r, q);

        // Left: a press edge only.
        if self.clocks.left_press(r.mouse_left) {
            if r.cursor_override == 3 && f.can_favorite {
                let flags = (if r.mouse_left { SLOT_T_FLAG_MOUSE_LEFT } else { 0 })
                    | (if self.clocks.mouse_left_release { SLOT_T_FLAG_MOUSE_LEFT_RELEASE } else { 0 })
                    | SLOT_T_FLAG_CAN_FAVORITE;
                q.push(slot_toggle_record(r.context, r.slot, flags));
                pushed += 1;
            } else if r.cursor_override == 6 {
                let flags = (if r.mouse_left { SLOT_ALT_FLAG_MOUSE_LEFT } else { 0 })
                    | (if self.clocks.mouse_left_release { SLOT_ALT_FLAG_MOUSE_LEFT_RELEASE } else { 0 })
                    | (if r.menu_open { SLOT_ALT_FLAG_MENU } else { 0 })
                    | (if r.shift_tile_entity { SLOT_ALT_FLAG_SHIFT_TILE_ENTITY } else { 0 })
                    | (if r.journey { SLOT_ALT_FLAG_JOURNEY } else { 0 });
                q.push(slot_alt_record(r.context, r.slot, SLOT_ALT_ACTION_TRASH, flags));
                pushed += 1;
            } else if r.cursor_override == 2 {
                // Shift-click chat link: a client effect (no record). Step 8e2m owns the chat text.
            } else {
                let flags = (if r.mouse_left { SLOT_L_FLAG_MOUSE_LEFT } else { 0 })
                    | (if self.clocks.mouse_left_release { SLOT_L_FLAG_MOUSE_LEFT_RELEASE } else { 0 })
                    | (if r.mouse_fits_ammo && r.context == 2 { SLOT_L_FLAG_MOUSE_FITS_AMMO } else { 0 })
                    | (if cursor_override_acts(r.cursor_override) { SLOT_L_FLAG_OVERRIDE_CURSOR } else { 0 })
                    | (if r.shift_tile_entity { SLOT_L_FLAG_SHIFT_TILE_ENTITY } else { 0 })
                    | (if r.shift_held { SLOT_L_FLAG_SHIFT_HELD } else { 0 })
                    | (if r.control_held { SLOT_L_FLAG_CONTROL_HELD } else { 0 });
                q.push(slot_left_record(r.context, r.slot, flags));
                pushed += 1;
            }
        }

        // Right: a held button, no animation.
        if r.mouse_right && !r.item_animation {
            let openable_here = r.context == 0 && f.openable_bag && !r.gamepad_ui && r.mouse_item_cannot_stack;
            let swap_here = !r.gamepad_ui && f.can_item_swap_at && f.stack == 1 && f.has_item_swap && r.mouse_item_cannot_stack;
            let equip_here = r.context == 0
                && !r.gamepad_ui
                && r.mouse_item_cannot_stack
                && !openable_here
                && !swap_here
                && f.stack == 1
                && (f.can_be_equipped || f.dye);
            let release_branch = openable_here || swap_here || equip_here;
            if release_branch {
                // The bag, the swap and the equipment act on the release edge only; a held button returns (no pickup).
                if self.clocks.right_press(r.mouse_right) {
                    if equip_here {
                        let flags = SLOT_E_FLAG_MOUSE_RIGHT
                            | SLOT_E_FLAG_MOUSE_RIGHT_RELEASE
                            | SLOT_E_FLAG_MOUSE_CANNOT_STACK
                            | SLOT_E_FLAG_EQUIP
                            | (if r.item_animation { SLOT_E_FLAG_ITEM_ANIMATION } else { 0 });
                        q.push(slot_equip_record(0, r.slot, flags));
                    } else {
                        let flags = right_flags(r, f, self.clocks.mouse_right_release);
                        q.push(slot_right_record(r.context, r.slot, flags, clocks));
                        if openable_here || swap_here {
                            self.clocks.mouse_right_release = false;
                        }
                    }
                    pushed += 1;
                }
            } else if clocks.split_gate_open() && f.stack > 0 {
                let flags = right_flags(r, f, self.clocks.mouse_right_release);
                q.push(slot_right_record(r.context, r.slot, flags, clocks));
                pushed += 1;
            }
        }
        pushed
    }

    /// The sort button (`Main.DrawInventory` 42771-42796): on a press inside the 30 x 30 box at (534, 244) (inclusive, vanilla's
    /// test) with the gate open (`out.drawn`, `!ignore_mouse_interface`), the click consumes the left release flag when the draw
    /// says so (`out.consume_mouse_left_release`, false while `pending_actions` holds: vanilla's hover needs `!pending`), and kind 9
    /// is pushed with the pending flag.
    /// Returns true when a record was pushed.
    pub fn route_inventory_sort(&mut self, out: &InventorySortOut, mouse: [i32; 2], mouse_left: bool, ignore_mouse_interface: bool, pending_actions: bool, q: &mut CommandQueue) -> bool {
        if !out.drawn || !self.clocks.left_press(mouse_left) {
            return false;
        }
        let [x, y] = INVENTORY_SORT_POS;
        let s = INVENTORY_SORT_SIZE;
        let [mx, my] = mouse;
        let inside = mx >= x && mx <= x + s && my >= y && my <= y + s;
        if !inside || ignore_mouse_interface {
            return false;
        }
        // The release decision is the draw's (`InventorySortOut::consume_mouse_left_release`, set only on a non-pending click);
        // the router only applies it to its clock and pushes the record (pending-flagged when the lock holds).
        if out.consume_mouse_left_release {
            self.clocks.consume_left();
        }
        q.push(inv_sort_record(pending_actions));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::player::{PlayerLocalCommand, PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, PLAYER_LOCAL_CMD_INV_SORT, PLAYER_LOCAL_CMD_SLOT_LEFT};

    #[test]
    fn hotbar_click_queues_one_kind_24_record_only_on_a_click() {
        // Plan 72, 10a.6 item 2: `HotbarOut.change_item` (Some slot) becomes one HOTBAR_SELECT record; none on no click.
        let mut q = crate::senders::CommandQueue::new();
        assert!(!route_hotbar_click(None, false, &mut q));
        assert_eq!(q.len(), 0);
        assert!(route_hotbar_click(Some(3), false, &mut q));
        assert_eq!(q.len(), 1);
        let mut input = terraria_rs::player::PlayerLocalInput::default();
        assert_eq!(q.fill(&mut input), 1);
        assert!(input.has_command(terraria_rs::player::PLAYER_LOCAL_CMD_HOTBAR_SELECT));
        assert_eq!({ input.commands[0].ints }, [3, 0, 0], "slot 3, unlocked word 0");
    }

    #[test]
    fn banner_claim_queues_one_kind_25_record_only_for_an_amount() {
        let mut q = CommandQueue::default();
        assert!(!route_banner_claim(5, 0, false, &mut q), "amount 0 without clear_new is not sent");
        assert!(!route_banner_claim(5, -1, true, &mut q), "a negative amount is not sent");
        assert!(!route_banner_claim(5, 65536, false, &mut q));
        assert_eq!(q.len(), 0);
        assert!(route_banner_claim(5, 2, true, &mut q));
        assert_eq!(q.len(), 1);
        let mut input = terraria_rs::player::PlayerLocalInput::default();
        assert_eq!(q.fill(&mut input), 1);
        assert!(input.has_command(terraria_rs::player::PLAYER_LOCAL_CMD_CLAIM_BANNER));
        assert_eq!({ input.commands[0].ints }, [5, 2, 1]);
        // The hover clear: amount 0 with clear_new, the highlight only.
        assert!(route_banner_claim(5, 0, true, &mut q));
        let mut clear = terraria_rs::player::PlayerLocalInput::default();
        assert_eq!(q.fill(&mut clear), 1);
        assert_eq!({ clear.commands[0].ints }, [5, 0, 1], "amount 0, clear_new");
    }

    #[test]
    fn a_quick_stack_click_queues_one_kind_26_record() {
        let mut q = CommandQueue::default();
        assert!(route_quick_stack(&mut q));
        assert_eq!(q.len(), 1);
        let mut input = terraria_rs::player::PlayerLocalInput::default();
        assert_eq!(q.fill(&mut input), 1);
        assert!(input.has_command(terraria_rs::player::PLAYER_LOCAL_CMD_QUICK_STACK));
        assert_eq!({ input.commands[0].ints }, [0, 0, 0]);
    }

    fn held_clocks() -> ClickRouter {
        // A draw ended with the left and right buttons free: the next press is an edge.
        let mut r = ClickRouter::default();
        r.clocks.end_draw(false, false);
        r
    }

    fn base(context: i32, slot: i32) -> RouteInput {
        RouteInput {
            context,
            slot,
            facts: SlotFacts { stack: 5, ..Default::default() },
            mouse_left: false,
            mouse_right: false,
            cursor_override: -1,
            shift_held: false,
            control_held: false,
            gamepad_ui: false,
            pending_actions: false,
            container: -1,
            mouse_item_cannot_stack: false,
            item_animation: false,
            item_time: false,
            mouse_fits_ammo: false,
            shift_tile_entity: false,
            menu_open: false,
            journey: false,
        }
    }

    /// The first record of the tick (the left one: `route_slot` pushes it before the right one).
    fn first(q: &mut CommandQueue) -> PlayerLocalCommand {
        let mut pl = terraria_rs::player::PlayerLocalInput::default();
        assert!(q.fill(&mut pl) >= 1, "at least the left record");
        pl.commands[0]
    }

    #[test]
    fn the_clocks_make_a_press_an_edge_only_after_a_free_draw() {
        let mut c = ClickClocks::default();
        assert!(!c.left_press(true), "no press before the first draw (the static starts false)");
        c.end_draw(false, false);
        assert!(c.left_press(true), "held now, free at the last draw");
        assert!(!c.left_press(false));
        c.end_draw(true, false);
        assert!(!c.left_press(true), "still held at the last draw: a hold, not a press");
        c.end_draw(false, false);
        assert!(c.left_press(true), "a second press after a release is a new edge (no double-click window in vanilla)");
        c.consume_left();
        assert!(!c.left_press(true), "a consumed click is not a press again this frame");
        c.pause();
        assert_eq!(c, ClickClocks { mouse_left_release: false, mouse_right_release: false });
    }

    #[test]
    fn a_plain_left_press_is_kind_b_with_the_flags_of_the_booleans() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(0, 12);
        r.mouse_left = true;
        r.shift_held = true;
        let n = router.route_slot(&r, &StackSplitClocks::default(), &mut q);
        assert_eq!(n, 1, "the press edge gives the left record; no right button, so no right record");
        let got = first(&mut q);
        let flags = SLOT_L_FLAG_MOUSE_LEFT | SLOT_L_FLAG_MOUSE_LEFT_RELEASE | SLOT_L_FLAG_SHIFT_HELD;
        assert_eq!(got, slot_left_record(0, 12, flags), "the item_inputs builder with the same fixture");
    }

    #[test]
    fn the_favourite_click_is_kind_a_and_needs_the_edge_and_the_cursor() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(0, 3);
        r.mouse_left = true;
        r.cursor_override = 3;
        r.facts.can_favorite = true;
        router.route_slot(&r, &StackSplitClocks::default(), &mut q);
        let got = first(&mut q);
        let flags = SLOT_T_FLAG_MOUSE_LEFT | SLOT_T_FLAG_MOUSE_LEFT_RELEASE | SLOT_T_FLAG_CAN_FAVORITE;
        assert_eq!(got, slot_toggle_record(0, 3, flags));

        // Held (no edge): vanilla's LeftClick does not act, so no record at all.
        router.clocks.consume_left();
        let mut q2 = CommandQueue::new();
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q2), 0);
        assert!(q2.is_empty());
    }

    #[test]
    fn the_trash_click_is_kind_d_with_action_six() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(2, 40);
        r.mouse_left = true;
        r.cursor_override = 6;
        r.menu_open = true;
        router.route_slot(&r, &StackSplitClocks::default(), &mut q);
        let got = first(&mut q);
        let flags = SLOT_ALT_FLAG_MOUSE_LEFT | SLOT_ALT_FLAG_MOUSE_LEFT_RELEASE | SLOT_ALT_FLAG_MENU;
        assert_eq!(got, slot_alt_record(2, 40, SLOT_ALT_ACTION_TRASH, flags));
    }

    #[test]
    fn the_chat_click_pushes_nothing() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(0, 1);
        r.mouse_left = true;
        r.cursor_override = 2;
        // The chat click pushes nothing, and no right button is held: nothing at all.
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 0);
        assert!(q.is_empty());
    }

    #[test]
    fn a_right_click_is_kind_c_with_the_stack_split_clocks() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(0, 12);
        r.mouse_right = true;
        let clocks = StackSplitClocks { stack_split: 1, stack_delay: 5, super_fast_stack: 2, ..StackSplitClocks::default() };
        assert_eq!(router.route_slot(&r, &clocks, &mut q), 1, "the held button with the split gate open: one right record");
        let mut pl = terraria_rs::player::PlayerLocalInput::default();
        assert_eq!(q.fill(&mut pl), 1);
        let right = pl.commands[0];
        assert_eq!({ right.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_RIGHT);
        let expect = slot_right_record(0, 12, SLOT_FLAG_MOUSE_RIGHT | SLOT_FLAG_MOUSE_RIGHT_RELEASE, &clocks);
        assert_eq!({ right.ints }, { expect.ints });
    }

    #[test]
    fn an_equippable_single_item_with_a_free_mouse_item_is_kind_e() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(0, 12);
        r.mouse_right = true;
        r.mouse_item_cannot_stack = true;
        r.facts = SlotFacts { stack: 1, can_be_equipped: true, ..Default::default() };
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 1);
        let mut pl = terraria_rs::player::PlayerLocalInput::default();
        q.fill(&mut pl);
        let right = pl.commands[0];
        assert_eq!({ right.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_EQUIP);
        let flags = SLOT_E_FLAG_MOUSE_RIGHT | SLOT_E_FLAG_MOUSE_RIGHT_RELEASE | SLOT_E_FLAG_MOUSE_CANNOT_STACK | SLOT_E_FLAG_EQUIP;
        assert_eq!({ right.ints }, { slot_equip_record(0, 12, flags).ints });
    }

    #[test]
    fn contexts_other_than_the_owner_inventory_push_nothing() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(5, 1);
        r.mouse_left = true;
        r.mouse_right = true;
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 0);
        assert!(q.is_empty());
    }


    fn right_held_base(context: i32, slot: i32) -> RouteInput {
        RouteInput { mouse_right: true, ..base(context, slot) }
    }

    #[test]
    fn a_hovered_slot_without_a_click_pushes_nothing() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        // Hovered for many ticks with no button: no record, the clocks stay free.
        for _ in 0..30 {
            router.clocks.end_draw(false, false);
            assert_eq!(router.route_slot(&base(0, 12), &StackSplitClocks::default(), &mut q), 0);
        }
        assert!(q.is_empty());
        // A pending action: nothing even with a button (vanilla returns before every branch).
        let mut pending = RouteInput { mouse_left: true, pending_actions: true, ..right_held_base(0, 12) };
        pending.facts.stack = 5;
        assert_eq!(router.route_slot(&pending, &StackSplitClocks::default(), &mut q), 0);
    }

    #[test]
    fn one_left_click_is_one_record_and_a_held_button_is_not_repeated() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(0, 12);
        r.mouse_left = true;
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 1, "the press edge");
        // The button stays down: at the end of the draw the release clock is false, so the next tick is no edge.
        router.clocks.end_draw(true, false);
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 0, "held, not a new press");
        // Vanilla's LeftClick never clears mouseLeftRelease itself (the sim does not write it back either).
        assert!(!router.clocks.mouse_left_release);
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn a_bag_or_swap_click_clears_the_release_clock_and_a_held_button_does_not_act() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = right_held_base(0, 20);
        r.mouse_item_cannot_stack = true;
        r.facts = SlotFacts { stack: 1, can_item_swap_at: true, has_item_swap: true, ..Default::default() };
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 1, "the release edge: the swap record");
        assert!(!router.clocks.mouse_right_release, "AfterItemSwap clears mouseRightRelease (ItemSlot.cs 1986)");
        // Held after the swap (no edge): the release-gated branch returns; no pickup either.
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 0);

        // An openable bag: the same release-gated shape.
        let mut router2 = held_clocks();
        let mut q2 = CommandQueue::new();
        let mut b = right_held_base(0, 21);
        b.mouse_item_cannot_stack = true;
        b.facts = SlotFacts { stack: 1, openable_bag: true, ..Default::default() };
        assert_eq!(router2.route_slot(&b, &StackSplitClocks::default(), &mut q2), 1);
        assert!(!router2.clocks.mouse_right_release, "TryOpenContainer clears it when the bag opens (ItemSlot.cs 1780)");
    }

    #[test]
    fn a_held_right_button_follows_the_stack_split_timing() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let r = right_held_base(0, 12);
        // The cooldown runs (30): the pickup does not act on this tick.
        let cooling = StackSplitClocks { stack_split: 30, ..StackSplitClocks::default() };
        assert_eq!(router.route_slot(&r, &cooling, &mut q), 0);
        // The cooldown is at 2: still closed (the gate is stackSplit <= 1).
        let almost = StackSplitClocks { stack_split: 2, ..StackSplitClocks::default() };
        assert_eq!(router.route_slot(&r, &almost, &mut q), 0);
        // At 1 the gate opens: one record each tick the button stays held and the gate is open.
        let open = StackSplitClocks { stack_split: 1, ..StackSplitClocks::default() };
        assert_eq!(router.route_slot(&r, &open, &mut q), 1);
        assert_eq!(router.route_slot(&r, &open, &mut q), 1, "still held, gate open: the sim picks again");
        // An empty slot never picks (vanilla returns at IsAir).
        let mut empty = right_held_base(0, 12);
        empty.facts.stack = 0;
        assert_eq!(router.route_slot(&empty, &open, &mut q), 0);
        assert_eq!(q.len(), 2);
    }

    fn flagged_base(context: i32, slot: i32) -> RouteInput {
        let mut r = base(context, slot);
        r.facts.new_and_shiny = true;
        r
    }

    fn clear_kinds(q: &mut CommandQueue) -> Vec<PlayerLocalCommand> {
        let mut pl = terraria_rs::player::PlayerLocalInput::default();
        let n = q.fill(&mut pl);
        pl.commands[..n].to_vec()
    }

    #[test]
    fn a_hovered_flagged_slot_sends_one_clear_per_hover() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let r = flagged_base(0, 3);
        // Hovered for 30 ticks with no button and the flag still set in the snapshot: one record, not one per tick.
        for _ in 0..30 {
            router.clocks.end_draw(false, false);
            router.route_slot(&r, &StackSplitClocks::default(), &mut q);
        }
        let recs = clear_kinds(&mut q);
        assert_eq!(recs.len(), 1, "once per hover while the flag is set");
        assert_eq!({ recs[0].kind }, PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY);
        assert_eq!({ recs[0].ints }, [0, 3, 0], "context, slot, facts word (pending 0)");
        assert_eq!(router.clear_sent, Some((0, -1, 3)));
    }

    #[test]
    fn a_hovered_slot_without_the_flag_sends_nothing() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        for _ in 0..5 {
            router.clocks.end_draw(false, false);
            assert_eq!(router.route_slot(&base(0, 3), &StackSplitClocks::default(), &mut q), 0);
        }
        assert!(q.is_empty());
        assert_eq!(router.clear_sent, None);
    }

    #[test]
    fn a_flag_seen_clear_resets_the_hover_so_a_new_flag_sends_again() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        assert_eq!(router.route_slot(&flagged_base(0, 3), &StackSplitClocks::default(), &mut q), 1);
        // The next snapshot shows the flag cleared: the key is forgotten, nothing is sent.
        assert_eq!(router.route_slot(&base(0, 3), &StackSplitClocks::default(), &mut q), 0);
        assert_eq!(router.clear_sent, None);
        // A new item in the same slot gets its sparkle, and the hover sends again.
        assert_eq!(router.route_slot(&flagged_base(0, 3), &StackSplitClocks::default(), &mut q), 1);
        assert_eq!(clear_kinds(&mut q).len(), 2);
    }

    #[test]
    fn a_different_hovered_slot_gets_its_own_clear() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        assert_eq!(router.route_slot(&flagged_base(0, 3), &StackSplitClocks::default(), &mut q), 1);
        assert_eq!(router.route_slot(&flagged_base(0, 4), &StackSplitClocks::default(), &mut q), 1);
        // Back on slot 3 while its flag is still set in a stale snapshot: the key is slot 4, so slot 3 sends again.
        assert_eq!(router.route_slot(&flagged_base(0, 3), &StackSplitClocks::default(), &mut q), 1);
        let recs = clear_kinds(&mut q);
        assert_eq!(recs.iter().map(|r| { r.ints }[1]).collect::<Vec<_>>(), vec![3, 4, 3]);
        // The ammo context (2) is routed the same way.
        assert_eq!(router.route_slot(&flagged_base(2, 54), &StackSplitClocks::default(), &mut q), 1);
        assert_eq!({ clear_kinds(&mut q)[0].ints }, [2, 54, 0]);
    }

    #[test]
    fn pending_actions_send_no_clear_and_other_contexts_send_none() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let pending = RouteInput { pending_actions: true, ..flagged_base(0, 3) };
        assert_eq!(router.route_slot(&pending, &StackSplitClocks::default(), &mut q), 0, "vanilla returns before the clear");
        assert_eq!(router.clear_sent, None);
        assert_eq!(router.route_slot(&flagged_base(1, 3), &StackSplitClocks::default(), &mut q), 0, "not the owner's inventory");
        assert_eq!(router.route_slot(&flagged_base(5, 3), &StackSplitClocks::default(), &mut q), 0, "armour and the other arrays");
        assert_eq!(router.route_slot(&flagged_base(3, 40), &StackSplitClocks::default(), &mut q), 0, "a chest slot past 39");
        assert_eq!(router.route_slot(&flagged_base(4, -1), &StackSplitClocks::default(), &mut q), 0, "a negative bank slot");
        assert!(q.is_empty());
    }

    #[test]
    fn a_chest_or_bank_hover_sends_its_clear_and_nothing_else() {
        for context in [3, 4, 32] {
            let mut router = held_clocks();
            let mut q = CommandQueue::new();
            // A press edge on a chest slot pushes the clear only: the chest's clicks are not routed.
            let mut r = flagged_base(context, 12);
            r.mouse_left = true;
            r.mouse_right = true;
            r.container = if context == 3 { 7 } else { -2 };
            assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 1, "context {context}: the clear only");
            let recs = clear_kinds(&mut q);
            assert_eq!({ recs[0].kind }, PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY);
            assert_eq!({ recs[0].ints }, [context, 12, 0], "context, slot, facts word (pending 0)");
            assert_eq!(router.clear_sent, Some((context, r.container, 12)));
            // Held for many ticks: one record per hover.
            for _ in 0..10 {
                router.clocks.end_draw(false, false);
                assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 0);
            }
            assert!(q.is_empty());
        }
    }

    #[test]
    fn a_chest_hover_without_the_flag_sends_nothing_and_pending_blocks_it() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = base(3, 0);
        r.container = 2;
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 0);
        assert_eq!(router.clear_sent, None);
        let pending = RouteInput { pending_actions: true, ..flagged_base(4, 0) };
        assert_eq!(router.route_slot(&pending, &StackSplitClocks::default(), &mut q), 0, "vanilla returns before the clear");
        assert!(q.is_empty());
    }

    #[test]
    fn the_same_slot_of_another_container_sends_its_own_clear() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut piggy = flagged_base(4, 5);
        piggy.container = -2;
        let mut safe = flagged_base(4, 5);
        safe.container = -3;
        // Piggy's slot 5 cleared, then the safe's slot 5 (flagged in the next snapshot) sends again.
        assert_eq!(router.route_slot(&piggy, &StackSplitClocks::default(), &mut q), 1);
        assert_eq!(router.route_slot(&safe, &StackSplitClocks::default(), &mut q), 1);
        assert_eq!(clear_kinds(&mut q).len(), 2);
    }

    #[test]
    fn the_clear_comes_before_the_click_records_of_its_tick() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let mut r = flagged_base(0, 12);
        r.mouse_left = true;
        assert_eq!(router.route_slot(&r, &StackSplitClocks::default(), &mut q), 2, "the clear and the press edge");
        let recs = clear_kinds(&mut q);
        assert_eq!({ recs[0].kind }, PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY, "the write comes first in vanilla");
        assert_eq!({ recs[1].kind }, PLAYER_LOCAL_CMD_SLOT_LEFT);
    }

    #[test]
    fn the_sort_button_pushes_kind_9_on_a_press_in_the_box_and_consumes_the_release() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        // The draw's click output (trs_ui: a click with the release requests the sort and consumes the release).
        let out = InventorySortOut { drawn: true, sort_request: true, consume_mouse_left_release: true, ..Default::default() };
        // Outside the box: nothing, and the release is kept.
        assert!(!router.route_inventory_sort(&out, [0, 0], true, false, false, &mut q));
        assert!(router.clocks.mouse_left_release);
        // Inside the box at the inclusive corner (534, 244), a press edge: kind 9, release consumed.
        assert!(router.route_inventory_sort(&out, [534, 244], true, false, false, &mut q));
        assert!(!router.clocks.mouse_left_release, "the click consumed the release (Main.cs 42778)");
        // Held on the next tick (no edge): nothing.
        assert!(!router.route_inventory_sort(&out, [534, 244], true, false, false, &mut q));
        let mut pl = terraria_rs::player::PlayerLocalInput::default();
        assert_eq!(q.fill(&mut pl), 1);
        assert_eq!({ pl.commands[0].kind }, PLAYER_LOCAL_CMD_INV_SORT);
        assert_eq!({ pl.commands[0].ints }[0], 0);
    }

    #[test]
    fn a_sort_click_with_pending_actions_keeps_the_release_and_flags_the_record() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        // With pending actions the draw's hover is off: no consume request (trs_ui), the record is still pushed flagged.
        let out = InventorySortOut { drawn: true, sort_request: false, consume_mouse_left_release: false, ..Default::default() };
        assert!(router.route_inventory_sort(&out, [540, 250], true, false, true, &mut q));
        assert!(router.clocks.mouse_left_release, "vanilla does not reach the click with pending actions");
        let mut pl = terraria_rs::player::PlayerLocalInput::default();
        q.fill(&mut pl);
        assert_eq!({ pl.commands[0].ints }[0], SLOT_FLAG_PENDING_ACTIONS);
    }

    #[test]
    fn the_sort_button_is_closed_when_the_gate_or_the_mouse_interface_says_so() {
        let mut router = held_clocks();
        let mut q = CommandQueue::new();
        let closed = InventorySortOut { drawn: false, ..Default::default() };
        assert!(!router.route_inventory_sort(&closed, [534, 244], true, false, false, &mut q));
        let open = InventorySortOut { drawn: true, ..Default::default() };
        assert!(!router.route_inventory_sort(&open, [534, 244], true, true, false, &mut q), "IgnoreMouseInterface");
        assert!(q.is_empty());
    }
}
