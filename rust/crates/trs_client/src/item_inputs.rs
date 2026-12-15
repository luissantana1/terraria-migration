//! The item slots, the hotbar and the inventory panel's inputs, produced from the v44 item table (plan 70, 8d1 part 0, decision 27).
//! The layers (8d1a1 onward) take these as data; this module is the producer and holds no layer code.
//!
//! What comes from the snapshot: the owner's item table ([`ItemRow`], 191 rows in the fixed layout of [`ITEM_TABLE_ROWS`]: inventory
//! 0-58, armour 0-19, dye 0-9, misc equips 0-4, misc dyes 0-4, trash, then the loadouts' armour and dye, then the carried item
//! (`Main.mouseItem`, version 48)), and the player scalars of
//! [`PlayerSnap`] (`selected_item`, the hotbar, the potion delays, the loadout index, the hide toggles, the owned counts, the owner's
//! hotbar counts). Other players' tables are not sent, so the table is only the owner's (`ITEM_OWNER_NONE` when no player is active).
//!
//! What the client keeps and this module does not produce (decision 27): `essScale` (the hotbar's scale animation is the client's),
//! `inventoryChestStack` (client-side until 8d2), and the hotbar lock input (not in v44: still open). The blocked-slot pulse comes
//! from the snapshot's pulse section (version 50, decision 52): [`inventory_pulse`] and [`bag_pulse`] give each slot's `SlotDraw::pulse`.

use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::snapshot::{PlayerSnap, ItemRow, PulseSection, ITEM_LIST_CARRIED, ITEM_LIST_LOADOUT_BASE, ITEM_OWNER_NONE, ITEM_TABLE_ROWS, PULSE_INV_SLOTS};

/// The number of hotbar slots (`Main.InventorySlots` in the hotbar: slots 0-9).
pub const HOTBAR_SLOTS: usize = 10;
/// The inventory's item slots (`inventory[0..58]`).
pub const INVENTORY_SLOTS: usize = 59;

/// One slot's item as the draw reads it: the record and the colour, with the list and the slot it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotInput {
    pub list: u8,
    pub slot: u8,
    pub item: ItemRecord,
    /// `Item.color` as RGBA bytes (the dye tint reads it through `Item.GetColor`).
    pub color: [u8; 4],
}

impl SlotInput {
    /// vanilla `Item.IsAir` (Item.cs 386): `type` is not positive, or the stack is not positive.
    pub fn is_air(&self) -> bool {
        let (t, s) = (self.item.type_, self.item.stack);
        t <= 0 || s <= 0
    }

    pub fn type_id(&self) -> i32 {
        self.item.type_
    }

    pub fn stack(&self) -> i32 {
        self.item.stack
    }

    pub fn favorited(&self) -> bool {
        self.item.favorited != 0
    }

    pub fn new_and_shiny(&self) -> bool {
        self.item.new_and_shiny != 0
    }

    pub fn expert(&self) -> bool {
        self.item.expert != 0
    }

    pub fn expert_only(&self) -> bool {
        self.item.expert_only != 0
    }

    pub fn potion(&self) -> bool {
        self.item.potion != 0
    }

    pub fn accessory(&self) -> bool {
        self.item.accessory != 0
    }

    pub fn vanity(&self) -> bool {
        self.item.vanity != 0
    }
}

/// One loadout's armour (20) and dye (10) rows (`EquipmentLoadout.Armor` and `.Dye`).
#[derive(Clone, Debug, PartialEq)]
pub struct LoadoutInputs {
    pub armor: Vec<SlotInput>,
    pub dye: Vec<SlotInput>,
}

/// The owner's item table, split into the lists the draws read.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemTableInputs {
    /// The owner's slot, or `None` when no player was active (`ITEM_OWNER_NONE`; the rows are then all air).
    pub owner: Option<u8>,
    pub inventory: Vec<SlotInput>,
    pub armor: Vec<SlotInput>,
    pub dye: Vec<SlotInput>,
    pub misc_equips: Vec<SlotInput>,
    pub misc_dyes: Vec<SlotInput>,
    pub trash: SlotInput,
    /// The carried item (`Main.mouseItem`, version 48): the sim owns it, so it is read from its row.
    pub carried: SlotInput,
    pub loadouts: [LoadoutInputs; 3],
}

/// The (list, slot) of each of the 191 rows, in the order the host packs them (Decisions 27 and 33).
fn layout() -> Vec<(u8, u8)> {
    let mut v = Vec::with_capacity(ITEM_TABLE_ROWS);
    v.extend((0..59).map(|k| (0u8, k as u8)));
    v.extend((0..20).map(|k| (1u8, k as u8)));
    v.extend((0..10).map(|k| (2u8, k as u8)));
    v.extend((0..5).map(|k| (3u8, k as u8)));
    v.extend((0..5).map(|k| (4u8, k as u8)));
    v.push((5u8, 0u8));
    for l in 0..3u8 {
        let armor = ITEM_LIST_LOADOUT_BASE + 2 * l;
        v.extend((0..20).map(|k| (armor, k as u8)));
        v.extend((0..10).map(|k| (armor + 1, k as u8)));
    }
    v.push((ITEM_LIST_CARRIED, 0u8));
    v
}

/// Build the owner's item table from the snapshot's rows. Fails when the row count is not [`ITEM_TABLE_ROWS`] or a row is not at
/// the (list, slot) its position in [`layout`] names (the producer checks the host's order instead of trusting it).
pub fn item_table(rows: &[ItemRow], owner: u8) -> Result<ItemTableInputs, String> {
    if rows.len() != ITEM_TABLE_ROWS {
        return Err(format!("item table has {} rows, not {ITEM_TABLE_ROWS}", rows.len()));
    }
    let expected = layout();
    let mut t = ItemTableInputs {
        owner: if owner == ITEM_OWNER_NONE { None } else { Some(owner) },
        inventory: Vec::with_capacity(INVENTORY_SLOTS),
        armor: Vec::with_capacity(20),
        dye: Vec::with_capacity(10),
        misc_equips: Vec::with_capacity(5),
        misc_dyes: Vec::with_capacity(5),
        trash: SlotInput { list: 5, slot: 0, item: ItemRecord::default(), color: [0; 4] },
        carried: SlotInput { list: ITEM_LIST_CARRIED, slot: 0, item: ItemRecord::default(), color: [0; 4] },
        loadouts: [
            LoadoutInputs { armor: Vec::with_capacity(20), dye: Vec::with_capacity(10) },
            LoadoutInputs { armor: Vec::with_capacity(20), dye: Vec::with_capacity(10) },
            LoadoutInputs { armor: Vec::with_capacity(20), dye: Vec::with_capacity(10) },
        ],
    };
    for (k, row) in rows.iter().enumerate() {
        let (list, slot) = expected[k];
        let (got_list, got_slot) = (row.list, row.slot);
        if got_list != list || got_slot != slot {
            return Err(format!("row {k} is (list {got_list}, slot {got_slot}), expected (list {list}, slot {slot})"));
        }
        let input = SlotInput { list, slot, item: row.rec, color: row.color };
        match list {
            0 => t.inventory.push(input),
            1 => t.armor.push(input),
            2 => t.dye.push(input),
            3 => t.misc_equips.push(input),
            4 => t.misc_dyes.push(input),
            5 => t.trash = input,
            12 => t.carried = input,
            6..=11 => {
                let l = ((list - ITEM_LIST_LOADOUT_BASE) / 2) as usize;
                if (list - ITEM_LIST_LOADOUT_BASE) % 2 == 0 {
                    t.loadouts[l].armor.push(input)
                } else {
                    t.loadouts[l].dye.push(input)
                }
            }
            _ => return Err(format!("row {k} has list {list}, which the layout does not have")),
        }
    }
    Ok(t)
}

/// The slot of `(list, slot)` in the table, or `None` when the table has no such slot.
pub fn slot_of(t: &ItemTableInputs, list: u8, slot: u8) -> Option<&SlotInput> {
    let found = match list {
        0 => t.inventory.get(slot as usize),
        1 => t.armor.get(slot as usize),
        2 => t.dye.get(slot as usize),
        3 => t.misc_equips.get(slot as usize),
        4 => t.misc_dyes.get(slot as usize),
        5 => (slot == 0).then_some(&t.trash),
        12 => (slot == 0).then_some(&t.carried),
        6..=11 => {
            let l = ((list - ITEM_LIST_LOADOUT_BASE) / 2) as usize;
            if (list - ITEM_LIST_LOADOUT_BASE) % 2 == 0 {
                t.loadouts[l].armor.get(slot as usize)
            } else {
                t.loadouts[l].dye.get(slot as usize)
            }
        }
        _ => None,
    };
    found.filter(|s| s.list == list && s.slot == slot)
}

/// The row at (list, slot), a copy of its record and colour, or `None` when the row does not exist. The carried item is
/// `carried_from(t, ITEM_LIST_CARRIED, 0)` (version 48: the sim owns `Main.mouseItem`; decision 33 reverses decision F).
pub fn carried_from(t: &ItemTableInputs, list: u8, slot: u8) -> Option<SlotInput> {
    slot_of(t, list, slot).copied()
}

/// One hotbar slot: the inventory item and the count text (`None` when the count rule shows no count, or when the owner's counts are
/// not known because the player is not the owner).
#[derive(Clone, Debug, PartialEq)]
pub struct HotbarSlot {
    pub item: SlotInput,
    pub count: Option<i32>,
}

/// The hotbar's inputs: the ten slots, the selected item and the hotbar state (decision 27 and `SelectedItemState`).
#[derive(Clone, Debug, PartialEq)]
pub struct HotbarInputs {
    pub slots: Vec<HotbarSlot>,
    /// `selectedItemState.Selected` (`selected_item`): the inventory index that is selected.
    pub selected: i32,
    /// `selectedItemState.Hotbar`.
    pub hotbar: i32,
    /// `selectedItemState.HasActiveOverride`.
    pub overridden: bool,
    /// `hbLocked`: the hotbar lock (v42), drawn by the lock icon.
    pub locked: bool,
}

/// The hotbar inputs of the player `p`. The counts are the host's (`hotbar_count`), known only for the owner of the table.
pub fn hotbar(p: &PlayerSnap, t: &ItemTableInputs) -> HotbarInputs {
    let owns = t.owner.map(i32::from) == Some(p.index);
    let slots = (0..HOTBAR_SLOTS)
        .map(|k| {
            let count = (owns && p.hotbar_count[k] >= 0).then_some(p.hotbar_count[k]);
            HotbarSlot { item: t.inventory[k], count }
        })
        .collect();
    HotbarInputs {
        slots,
        selected: p.selected_item,
        hotbar: p.selected_hotbar,
        overridden: p.selected_overridden != 0,
        locked: p.hb_locked != 0,
    }
}

/// The selected-item overlay (ItemSlot.Draw context 36, Main.cs 44517 and the hotbar's selected draw): `inventory[selectedItem]`
/// when the selection has an active override or is past the hotbar (`selectedItem >= 10`), else `None`.
pub fn selected_overlay(p: &PlayerSnap, t: &ItemTableInputs) -> Option<SlotInput> {
    let sel = p.selected_item;
    let shown = p.selected_overridden != 0 || sel >= HOTBAR_SLOTS as i32;
    if !shown || sel < 0 || sel as usize >= INVENTORY_SLOTS {
        return None;
    }
    Some(t.inventory[sel as usize])
}

/// The player scalars the slot draws read beside the table (decision 27).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerItemScalars {
    pub potion_delay: i32,
    pub potion_delay_time: i32,
    pub mana_potion_delay: i32,
    pub current_loadout_index: i32,
    /// `AnyoneToSpectate()` (the owner's value; false for the other players).
    pub any_to_spectate: bool,
    /// `hideVisibleAccessory[0..9]`.
    pub hide_visible_accessory: [bool; 10],
    /// `hideMisc[0..4]` (v46, decision 31): the misc equip slots' hide bits (`miscEquips[k]` hidden when set).
    pub hide_misc: [bool; 5],
    /// `unlockedSuperCart` and `enabledSuperCart` (v47, decision 32: bits 0 and 1 of the snapshot byte).
    pub unlocked_super_cart: bool,
    pub enabled_super_cart: bool,
    /// `ownedProjectileCounts[1098]` and `[1123]` (the item icon's draw, ItemSlot.cs 2955).
    pub owned_1098: i32,
    pub owned_1123: i32,
}

/// The scalars of `p` (see [`PlayerItemScalars`]).
pub fn scalars(p: &PlayerSnap) -> PlayerItemScalars {
    let mut hide = [false; 10];
    for (k, h) in hide.iter_mut().enumerate() {
        *h = p.hide_visible_accessory[k] != 0;
    }
    PlayerItemScalars {
        potion_delay: p.potion_delay,
        potion_delay_time: p.potion_delay_time,
        mana_potion_delay: p.mana_potion_delay,
        current_loadout_index: p.current_loadout_index,
        any_to_spectate: p.any_to_spectate != 0,
        hide_visible_accessory: hide,
        hide_misc: std::array::from_fn(|k| p.hide_misc & (1 << k) != 0),
        unlocked_super_cart: p.super_cart & 1 != 0,
        enabled_super_cart: p.super_cart & 2 != 0,
        owned_1098: i32::from(p.owned_counts[2]),
        owned_1123: i32::from(p.owned_counts[3]),
    }
}

/// The hover gate's inputs of the hotbar layer and the lock icon (plan 70, 8d1a3, decision 29). `channel` is the snapshot's
/// `Player.channel` (v45, `LocalPlayer.channel` read by the hover gate, Main.cs 44531). `control_torch`, `block_mouse` and
/// `ignore_mouse_interface` are client values the caller passes: `controlTorch` is the named step 9 gap (no keybinding layer
/// yet), and the other two are the client's UI state, as vanilla keeps them (`Main.blockMouse`, `PlayerInput.IgnoreMouseInterface`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HoverGate {
    pub control_torch: bool,
    pub channel: bool,
    pub block_mouse: bool,
    pub ignore_mouse_interface: bool,
}

/// The hover gate of the player `p` with the client's values.
pub fn hover_gate(p: &PlayerSnap, control_torch: bool, block_mouse: bool, ignore_mouse_interface: bool) -> HoverGate {
    HoverGate { control_torch, channel: p.channel != 0, block_mouse, ignore_mouse_interface }
}

/// Writes the gate into the hotbar layer's inputs (`control_torch`, `channel`, `block_mouse`, `ignore_mouse_interface`).
pub fn apply_hotbar_gate(h: &mut trs_ui::inworld::HotbarInput<'_>, g: HoverGate) {
    h.control_torch = g.control_torch;
    h.channel = g.channel;
    h.block_mouse = g.block_mouse;
    h.ignore_mouse_interface = g.ignore_mouse_interface;
}

/// Writes the gate into the lock icon's input (`ignore_mouse_interface`, the hover test of `DrawHotbarLockIcon`).
pub fn apply_lock_gate(l: &mut trs_ui::inworld::LockIcon, g: HoverGate) {
    l.ignore_mouse_interface = g.ignore_mouse_interface;
}

/// The client-kept loadout-change clock (plan 70, 8d1b2, decision 30). Vanilla's `ItemSlot._lastTimeForVisualEffectsThatLoadoutWasChanged`
/// is set by `RecordLoadoutChange` at the switch; the native client sees the switch as a change of `current_loadout_index` in the
/// snapshot, and records its own visual-effects time then. The first snapshot seeds the index and records nothing (the clock starts
/// at 0, as vanilla's static does). Not in the snapshot; no bump.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadoutClock {
    seen: Option<i32>,
    last_change: f64,
}

impl LoadoutClock {
    /// Looks at the snapshot's loadout index; `now` is the client's visual-effects time (vanilla `Main.timeForVisualEffects`).
    pub fn observe(&mut self, current_loadout_index: i32, now: f64) {
        if let Some(prev) = self.seen {
            if prev != current_loadout_index {
                self.last_change = now;
            }
        }
        self.seen = Some(current_loadout_index);
    }

    /// `_lastTimeForVisualEffectsThatLoadoutWasChanged`.
    pub fn last_change(&self) -> f64 {
        self.last_change
    }
}

/// The client-kept stack-split clocks (plan 70, 8d2a, decision 36: approved as client-kept, not in the snapshot). Vanilla keeps
/// them in `Main` (`stackSplit`, `stackDelay`, `stackCounter`, `timesTriedToFastStack`, `superFastStack`, `quickCraftStackSplit`).
/// The draw-time part is `Main.DoDraw` 63129-63174, the update-time part is `Main.DoUpdate` 63842-63848, and the cooldown is
/// `ItemSlot.RefreshStackSplitCooldown` 1752-1762. Each click the sim receives is one command (decision 36); the split gate
/// is vanilla's `Main.stackSplit > 1` (ItemSlot.cs 1678, 1996).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackSplitClocks {
    pub stack_split: i32,
    pub stack_delay: i32,
    pub stack_counter: i32,
    pub times_tried_to_fast_stack: i32,
    pub super_fast_stack: i32,
    pub quick_craft_stack_split: bool,
}

impl Default for StackSplitClocks {
    /// Vanilla's start values: `stackSplit` 0, `stackDelay` 7 (Main.cs 1778), the counters 0.
    fn default() -> Self {
        StackSplitClocks { stack_split: 0, stack_delay: 7, stack_counter: 0, times_tried_to_fast_stack: 0, super_fast_stack: 0, quick_craft_stack_split: false }
    }
}

impl StackSplitClocks {
    /// `Main.DoDraw`'s part (Main.cs 63129-63174): the repeat clock of a held split.
    pub fn draw_step(&mut self) {
        if self.stack_split == 0 {
            self.times_tried_to_fast_stack = 0;
            self.stack_counter = 0;
            self.stack_delay = 7;
            self.super_fast_stack = 0;
            return;
        }
        self.stack_counter += 1;
        let period = match self.stack_delay {
            7 => 30,
            6 => 25,
            5 => 20,
            4 => 15,
            3 => 10,
            _ => 5,
        };
        if self.stack_counter >= period {
            self.stack_delay -= 1;
            if self.stack_delay < 2 {
                self.stack_delay = 2;
                self.super_fast_stack += 1;
            }
            if self.times_tried_to_fast_stack < 10 {
                self.super_fast_stack = 0;
            }
            self.times_tried_to_fast_stack += 1;
            self.stack_counter = 0;
        }
    }

    /// `Main.DoUpdate`'s part (Main.cs 63842-63848): the split ends when no mouse button and no grapple is held (unless a quick
    /// craft split holds it), then the cooldown counts down to 0. `mouse_left`, `mouse_right` and `grapple` are this tick's
    /// `PlayerInput.Triggers.Current` readings.
    pub fn update_step(&mut self, mouse_left: bool, mouse_right: bool, grapple: bool) {
        if !mouse_right && !mouse_left && (!self.quick_craft_stack_split || !grapple) {
            self.stack_split = 0;
        }
        if self.stack_split > 0 {
            self.stack_split -= 1;
        }
        if self.stack_split == 0 {
            self.quick_craft_stack_split = false;
        }
    }

    /// `ItemSlot.RefreshStackSplitCooldown` (ItemSlot.cs 1752-1762): 30 when no split runs, else `stackDelay`.
    pub fn refresh_cooldown(&mut self) {
        self.stack_split = if self.stack_split == 0 { 30 } else { self.stack_delay };
    }

    /// The split gate of vanilla's pick code (`Main.stackSplit > 1` returns, ItemSlot.cs 1678, 1996): open when the cooldown is 1
    /// or less.
    pub fn split_gate_open(&self) -> bool {
        self.stack_split <= 1
    }
}

/// The first owner inventory slot that quick stack can refuse (`Inventory0 + 10`; hotbar slots 0-9 never pulse).
pub const PULSE_FIRST_INV_SLOT: usize = 10;

/// The blocked-slot pulse byte (`SlotDraw::pulse`, decision 52) of the owner's inventory slot `slot` (0-58): byte `slot - 10` of the
/// snapshot's pulse section for slots 10-49, and 0 for every other slot, and 0 while no pulse is active.
pub fn inventory_pulse(pulse: &PulseSection, slot: usize) -> u8 {
    match pulse.times {
        Some(t) if (PULSE_FIRST_INV_SLOT..PULSE_FIRST_INV_SLOT + PULSE_INV_SLOTS).contains(&slot) => t[slot - PULSE_FIRST_INV_SLOT],
        _ => 0,
    }
}

/// The blocked-slot pulse byte of the void-bag slot `Bank4_0 + k` (k 0-39): byte `40 + k` of the pulse section; 0 while no pulse is
/// active. Context 32 (the void bag's draw) is not drawn by the client yet, so nothing reads it yet.
pub fn bag_pulse(pulse: &PulseSection, k: usize) -> u8 {
    match pulse.times {
        Some(t) if k < PULSE_INV_SLOTS => t[PULSE_INV_SLOTS + k],
        _ => 0,
    }
}

/// Version 52 (plan 70 8d5b, decision 65): the open container's kind of a decoded snapshot's section (`CONTAINER_NONE` 0,
/// `CONTAINER_CHEST` 1, `CONTAINER_BANK` 2, `CONTAINER_SHOP` 3).
pub fn open_container_kind(c: &terraria_rs::sim::snapshot::ContainerSection) -> u8 {
    c.kind
}

/// Version 52: the bank index (0 piggy, 1 safe, 2 defender's forge, 3 void vault) of an open bank; `None` for any other kind.
pub fn open_bank(c: &terraria_rs::sim::snapshot::ContainerSection) -> Option<u8> {
    (c.kind == terraria_rs::sim::snapshot::CONTAINER_BANK).then_some(c.bank)
}

/// Version 52: the open bank's rows (its 40 store rows); empty for any other kind.
pub fn bank_rows(c: &terraria_rs::sim::snapshot::ContainerSection) -> &[terraria_rs::sim::snapshot::ItemRow] {
    if c.kind == terraria_rs::sim::snapshot::CONTAINER_BANK { &c.rows } else { &[] }
}

/// Version 52: the open NPC shop's rows (`shop[npcShop].item`, up to 40); empty unless the kind is the shop.
pub fn shop_rows(c: &terraria_rs::sim::snapshot::ContainerSection) -> &[terraria_rs::sim::snapshot::ItemRow] {
    if c.kind == terraria_rs::sim::snapshot::CONTAINER_SHOP { &c.rows } else { &[] }
}

/// Version 52: `Main.npcShop` as the snapshot carries it: the shop index, 0 with no shop (always present, also with nothing open).
pub fn npc_shop(c: &terraria_rs::sim::snapshot::ContainerSection) -> i32 {
    c.npc_shop
}

/// Version 53 (plan 70 8d5d, decision 68): the savings totals of the owner's four banks (piggy, safe, defender's forge, void vault),
/// as `ItemSlot.DrawSavings` reads them; zeros with nothing open (always present, also at rest).
pub fn bank_coins(c: &terraria_rs::sim::snapshot::ContainerSection) -> [i64; 4] {
    c.bank_coins
}

/// Version 54 (plan 70 8d6e, decision 74): `Player.adjTile[tile]` of the item owner, as the crafting stations carry it (the recipe
/// list's station check); false for a tile that no recipe names.
pub fn station_adj_tile(st: &terraria_rs::sim::snapshot::StationsSection, tile: i32) -> bool {
    st.adj_tile(tile)
}

/// Version 54: one of the station flags (`STATION_FLAG_WATER`, `_HONEY`, `_LAVA`, `_MECHDUSA`) of the item owner.
pub fn station_flag(st: &terraria_rs::sim::snapshot::StationsSection, flag: u8) -> bool {
    st.flags & flag != 0
}

/// Version 53 (plan 70 8d5d, decision 68): the open NPC shop's `shopCustomPrice` per row (one entry per shop row, `None` where the
/// row has none); empty unless the section is the shop with rows (the custom prices ride only with the shop's rows).
pub fn shop_custom_prices(c: &terraria_rs::sim::snapshot::ContainerSection) -> Vec<Option<i32>> {
    match c.custom_prices {
        Some(p) => (0..c.rows.len()).map(|k| p.price(k)).collect(),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pulse_bytes_map_to_the_refusable_slots_only() {
        // Byte k is the owner's inventory slot 10 + k (k < 40), and the void bag's k is byte 40 + k.
        let mut times = [0u8; 80];
        times[0] = 1;
        times[39] = 40;
        times[40] = 7;
        times[79] = 9;
        let on = PulseSection { times: Some(times) };
        assert_eq!(inventory_pulse(&on, 10), 1);
        assert_eq!(inventory_pulse(&on, 49), 40);
        assert_eq!(inventory_pulse(&on, 9), 0, "hotbar slots are never refused");
        assert_eq!(inventory_pulse(&on, 50), 0, "slots 50-58 are not quick stack sources");
        assert_eq!(bag_pulse(&on, 0), 7);
        assert_eq!(bag_pulse(&on, 39), 9);
        assert_eq!(bag_pulse(&on, 40), 0);
        // Closed (no pulse section): every slot is 0.
        let off = PulseSection::default();
        assert_eq!(inventory_pulse(&off, 10), 0);
        assert_eq!(bag_pulse(&off, 0), 0);
    }

    #[test]
    fn a_packed_pulse_section_feeds_the_draw_input() {
        // pack_pulse is the snapshot's own rule: an all-zero read is closed, and an active one keeps its bytes for the draw.
        let mut bytes = [0u8; 80];
        bytes[5] = 3; // time 2 of inventory slot 15
        assert_eq!(inventory_pulse(&terraria_rs::sim::snapshot::pack_pulse(&[0u8; 80]), 15), 0);
        let section = terraria_rs::sim::snapshot::pack_pulse(&bytes);
        assert_eq!(inventory_pulse(&section, 15), 3);
        assert_eq!(inventory_pulse(&section, 14), 0);
    }


    #[test]
    fn the_loadout_clock_records_the_clients_time_when_the_index_changes() {
        let mut c = LoadoutClock::default();
        assert_eq!(c.last_change(), 0.0);
        c.observe(0, 50.0); // the first snapshot seeds the index, records nothing
        assert_eq!(c.last_change(), 0.0);
        c.observe(0, 60.0); // no change
        assert_eq!(c.last_change(), 0.0);
        c.observe(2, 61.5); // the switch: the client's time at the change
        assert_eq!(c.last_change(), 61.5);
        c.observe(1, 70.0);
        assert_eq!(c.last_change(), 70.0);
    }

    #[test]
    fn the_hide_misc_bits_are_read_from_the_snapshot_byte() {
        let p = PlayerSnap { hide_misc: 0b1_0100, ..PlayerSnap::default() };
        assert_eq!(scalars(&p).hide_misc, [false, false, true, false, true]);
    }

    #[test]
    fn the_super_cart_bits_are_read_from_the_snapshot_byte() {
        let p = PlayerSnap { super_cart: 0b10, ..PlayerSnap::default() };
        let s = scalars(&p);
        assert!(!s.unlocked_super_cart && s.enabled_super_cart);
        let p = PlayerSnap { super_cart: 0b11, ..PlayerSnap::default() };
        let s = scalars(&p);
        assert!(s.unlocked_super_cart && s.enabled_super_cart);
    }

    fn row(list: u8, slot: u8, type_: i32, stack: i32) -> ItemRow {
        ItemRow { list, slot, rec: ItemRecord { type_, stack, ..ItemRecord::new_item() }, color: [0; 4] }
    }

    /// A fixture of the 190 rows in the host's order: every row is air except the ones the tests name.
    fn fixture() -> Vec<ItemRow> {
        let mut rows: Vec<ItemRow> = layout().into_iter().map(|(l, s)| row(l, s, 0, 0)).collect();
        let at = |list: u8, slot: u8| layout().iter().position(|&(l, s)| l == list && s == slot).unwrap();
        rows[at(0, 0)] = row(0, 0, 5, 3); // a torch-like stack
        rows[at(0, 0)].rec.favorited = 1;
        rows[at(0, 2)] = row(0, 2, 40, 100); // arrows, ammo 1 below
        rows[at(0, 2)].rec.ammo = 1;
        rows[at(0, 3)] = row(0, 3, 39, 1); // a bow, useAmmo 1
        rows[at(0, 3)].rec.use_ammo = 1;
        rows[at(0, 12)] = row(0, 12, 1, 0); // a type with stack 0: air
        rows[at(1, 0)] = row(1, 0, 2, 1);
        rows[at(2, 0)] = row(2, 0, 3, 1);
        rows[at(2, 0)].color = [9, 8, 7, 6];
        rows[at(5, 0)] = row(5, 0, 99, 10);
        rows[at(6, 0)] = row(6, 0, 4, 1); // loadout 0, armour
        rows[at(9, 1)] = row(9, 1, 7, 1); // loadout 1, dye 1
        rows
    }

    fn owned_player(rows: &[ItemRow]) -> (PlayerSnap, ItemTableInputs) {
        let t = item_table(rows, 0).unwrap();
        let p = PlayerSnap { index: 0, ..PlayerSnap::default() };
        (p, t)
    }

    #[test]
    fn the_table_needs_its_190_rows_in_layout_order() {
        let rows = fixture();
        assert!(item_table(&rows, 0).is_ok());
        assert!(item_table(&rows[..189], 0).is_err());
        let mut swapped = rows.clone();
        swapped.swap(0, 1);
        assert!(item_table(&swapped, 0).unwrap_err().contains("expected (list 0, slot 0)"));
    }

    #[test]
    fn each_list_takes_its_rows_and_has_its_length() {
        let t = item_table(&fixture(), 0).unwrap();
        assert_eq!(t.inventory.len(), 59);
        assert_eq!(t.armor.len(), 20);
        assert_eq!(t.dye.len(), 10);
        assert_eq!((t.misc_equips.len(), t.misc_dyes.len()), (5, 5));
        assert_eq!({ t.trash.item.type_ }, 99);
        assert_eq!({ t.trash.item.stack }, 10);
        assert_eq!((t.loadouts[0].armor.len(), t.loadouts[0].dye.len()), (20, 10));
        assert_eq!({ t.loadouts[1].dye[1].item.type_ }, 7);
        assert_eq!({ t.loadouts[0].armor[0].item.type_ }, 4);
        assert_eq!({ t.inventory[3].item.type_ }, 39);
        assert_eq!({ t.armor[0].item.type_ }, 2);
        assert_eq!({ t.dye[0].item.type_ }, 3);
        assert_eq!(t.dye[0].color, [9, 8, 7, 6]);
        assert_eq!(t.owner, Some(0));
    }

    #[test]
    fn no_owner_means_no_owner_and_only_air() {
        let rows: Vec<ItemRow> = layout().into_iter().map(|(l, s)| row(l, s, 0, 0)).collect();
        let t = item_table(&rows, ITEM_OWNER_NONE).unwrap();
        assert_eq!(t.owner, None);
        assert!(t.inventory.iter().all(SlotInput::is_air));
        assert!(t.loadouts.iter().all(|l| l.armor.iter().chain(l.dye.iter()).all(SlotInput::is_air)));
        assert!(t.trash.is_air());
    }

    #[test]
    fn air_is_a_type_or_stack_that_is_not_positive() {
        let t = item_table(&fixture(), 0).unwrap();
        assert!(t.inventory[12].is_air(), "type 1 with stack 0 is air");
        assert!(t.inventory[1].is_air(), "type 0 is air");
        assert!(!t.inventory[2].is_air(), "arrows are not air");
        assert!(!t.trash.is_air());
    }

    #[test]
    fn flags_and_the_colour_pass_through_from_the_row() {
        let t = item_table(&fixture(), 0).unwrap();
        assert!(t.inventory[0].favorited());
        assert!(!t.inventory[0].new_and_shiny());
        assert!(!t.inventory[0].expert() && !t.inventory[0].expert_only() && !t.inventory[0].potion());
        assert!(!t.inventory[0].accessory() && !t.inventory[0].vanity());
        assert_eq!(t.inventory[2].stack(), 100);
        assert_eq!(t.inventory[2].type_id(), 40);
    }

    #[test]
    fn the_hotbar_counts_are_the_owners_and_shown_only_when_not_minus_one() {
        let rows = fixture();
        let (mut p, t) = owned_player(&rows);
        p.hotbar_count = [-1, -1, -1, 100, -1, -1, -1, -1, -1, -1];
        let h = hotbar(&p, &t);
        assert_eq!(h.slots.len(), HOTBAR_SLOTS);
        assert_eq!(h.slots[3].count, Some(100));
        assert_eq!({ h.slots[3].item.item.type_ }, 39);
        assert_eq!(h.slots[0].count, None);
        // Another player's counts are not known to this table.
        p.index = 1;
        assert!(hotbar(&p, &t).slots.iter().all(|s| s.count.is_none()));
    }

    #[test]
    fn the_selected_overlay_follows_the_draw_rule() {
        let rows = fixture();
        let (mut p, t) = owned_player(&rows);
        p.selected_item = 3;
        assert_eq!(selected_overlay(&p, &t), None, "a hotbar selection without an override is not overlaid");
        p.selected_overridden = 1;
        assert_eq!(selected_overlay(&p, &t).map(|s| s.item.type_), Some(39));
        p.selected_overridden = 0;
        p.selected_item = 12;
        assert_eq!(selected_overlay(&p, &t).map(|s| s.item.stack), Some(0), "past the hotbar: inventory[12] is shown");
        p.selected_item = 58;
        assert!(selected_overlay(&p, &t).is_some());
        p.selected_item = -1;
        assert_eq!(selected_overlay(&p, &t), None);
    }

    #[test]
    fn the_scalars_and_the_owned_counts_map_one_to_one() {
        let rows = fixture();
        let (mut p, _) = owned_player(&rows);
        p.potion_delay = 60;
        p.potion_delay_time = 1800;
        p.mana_potion_delay = 12;
        p.current_loadout_index = 2;
        p.any_to_spectate = 1;
        p.hide_visible_accessory = [0, 1, 0, 0, 0, 0, 0, 0, 0, 1];
        p.owned_counts = [0, 0, 3, 4];
        let s = scalars(&p);
        assert_eq!((s.potion_delay, s.potion_delay_time, s.mana_potion_delay, s.current_loadout_index), (60, 1800, 12, 2));
        assert!(s.any_to_spectate);
        assert_eq!(s.hide_visible_accessory, [false, true, false, false, false, false, false, false, false, true]);
        assert_eq!((s.owned_1098, s.owned_1123), (3, 4));
    }

    #[test]
    fn the_carried_item_is_a_copy_of_its_row() {
        let t = item_table(&fixture(), 0).unwrap();
        let carried = carried_from(&t, 0, 3).unwrap();
        assert_eq!((carried.list, carried.slot, carried.item.type_), (0, 3, 39));
        assert_eq!(carried_from(&t, 0, 59), None, "no inventory slot 59");
        assert_eq!(carried_from(&t, 5, 1), None, "the trash has one slot");
        assert_eq!(carried_from(&t, 12, 0).map(|s| s.list), Some(12), "the carried row is list 12 (version 48)");
        assert_eq!(carried_from(&t, 12, 1), None, "the carried item has one slot");
        assert_eq!(carried_from(&t, 13, 0), None, "no such list");
    }

    #[test]
    fn the_hover_gate_reads_the_channel_and_keeps_the_client_values() {
        use trs_ui::inworld::{HotbarInput, HotbarItem, LockIcon};
        let mut p = PlayerSnap::default();
        let g = hover_gate(&p, true, false, true);
        assert_eq!(g, HoverGate { control_torch: true, channel: false, block_mouse: false, ignore_mouse_interface: true });
        p.channel = 1;
        assert!(hover_gate(&p, false, false, false).channel);
        // The lock icon takes the interface flag; the hotbar takes all four.
        let mut lock = LockIcon { pivot: [0, 0], push_side_tools_up: false, hb_locked: false, mouse: [0, 0], mouse_left: false, mouse_left_release: false, ignore_mouse_interface: false };
        apply_lock_gate(&mut lock, g);
        assert!(lock.ignore_mouse_interface);
        let slots: [HotbarItem; 10] = std::array::from_fn(|_| HotbarItem { item: Default::default(), color: [0; 4], count: -1, animated: false, affix_name: String::new() });
        let mut h = HotbarInput {
            player_inventory: false, ghost: false, spectating: -1, slots, selected: None, fallback_name: "", mouse: [0, 0], mouse_left: false,
            hb_locked: false, ignore_mouse_interface: false, control_torch: false, channel: false, block_mouse: false,
        };
        apply_hotbar_gate(&mut h, hover_gate(&p, true, true, false));
        assert_eq!((h.control_torch, h.channel, h.block_mouse, h.ignore_mouse_interface), (true, true, true, false));
    }

    #[test]
    fn the_stack_split_clocks_follow_vanilla_steps() {
        let mut c = StackSplitClocks::default();
        assert_eq!((c.stack_split, c.stack_delay), (0, 7));
        // The cooldown starts at 30 (no split ran) and then holds `stackDelay`.
        c.refresh_cooldown();
        assert_eq!(c.stack_split, 30);
        c.refresh_cooldown();
        assert_eq!(c.stack_split, 7, "a split is running: the cooldown is stackDelay");
        assert!(!c.split_gate_open());
        // The repeat accelerates: the delay drops every 30 draws at 7, then 25 at 6, and so on, down to 2.
        c.stack_split = 9999;
        for _ in 0..30 {
            c.draw_step();
        }
        assert_eq!((c.stack_delay, c.stack_counter, c.times_tried_to_fast_stack), (6, 0, 1));
        for _ in 0..25 + 20 + 15 + 10 + 5 + 5 + 5 {
            c.draw_step();
        }
        assert_eq!(c.stack_delay, 2 + 0, "the delay reaches its floor of 2");
        assert_eq!(c.super_fast_stack, 0, "fast stacking counts only after the tenth try");
        for _ in 0..5 * 40 {
            c.draw_step();
        }
        assert!(c.super_fast_stack > 0 && c.stack_delay == 2);
        // With no split the draw step resets the repeat.
        c.stack_split = 0;
        c.draw_step();
        assert_eq!((c.stack_delay, c.super_fast_stack, c.times_tried_to_fast_stack, c.stack_counter), (7, 0, 0, 0));
        // The update ends a split at once when no button is held (vanilla sets 0 first), and counts down while one is.
        c.stack_split = 3;
        c.update_step(false, false, false);
        assert_eq!(c.stack_split, 0);
        c.stack_split = 3;
        c.update_step(true, false, false);
        assert_eq!(c.stack_split, 2);
        c.update_step(true, false, false);
        assert_eq!(c.stack_split, 1, "a held button keeps the split running");
        assert!(c.split_gate_open());
        // A quick craft split holds through a grapple; without one, the split ends and the quick craft flag clears.
        c.stack_split = 5;
        c.quick_craft_stack_split = true;
        c.update_step(false, false, true);
        assert_eq!((c.stack_split, c.quick_craft_stack_split), (4, true), "the grapple keeps a quick craft split");
        c.update_step(false, false, false);
        assert_eq!((c.stack_split, c.quick_craft_stack_split), (0, false));
    }
}


/// The kind C record (`SLOT_RIGHT`, decision 33) for a right click on the owner's inventory slot (contexts 0 and 2): the
/// client builds it from its own input and clocks and the sim applies it as entry `PLAYER_ENTRY_SLOT_RIGHT`. The client keeps
/// `stackSplit`, `stackDelay` and `superFastStack` (decision 36) and sends them in the record; the click's gate
/// ([`StackSplitClocks::split_gate_open`]) stays with the client too. No live driver yet (8d2a-4a): nothing sends it.
pub fn slot_right_record(context: i32, slot: i32, flags: i32, clocks: &StackSplitClocks) -> terraria_rs::player::PlayerLocalCommand {
    terraria_rs::player::PlayerLocalCommand {
        kind: terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_RIGHT,
        reserved: 0,
        ints: [context, slot, terraria_rs::player::u56_slot::pack_right_word(flags, clocks.super_fast_stack, clocks.stack_delay, clocks.stack_split)],
    }
}

/// The kind B record (`SLOT_LEFT`, decision 33) for a left click on the owner's inventory slot (contexts 0 and 2), plan 70
/// 8d2a-4b. `flags` are the `u56_slot::SLOT_L_FLAG_*` bits; the shift and control bits come from the owner's keys
/// (`requests` bits 15 and 16, decision 36). No live driver yet (8d2a-4b): nothing sends it.
pub fn slot_left_record(context: i32, slot: i32, flags: i32) -> terraria_rs::player::PlayerLocalCommand {
    terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_LEFT, reserved: 0, ints: [context, slot, flags] }
}

/// The kind D record (`SLOT_ALT`, decision 33) for the alternate click's trash action on the owner's inventory slot (contexts 0
/// and 2), plan 70 8d2b. `action` is the cursor value the client's `GetAlternateClickAction` chose (6 = trash); `flags` are the
/// `u56_slot::SLOT_ALT_FLAG_*` bits. The client's choice (its options, its keys, its favourite test) stays on the client; the
/// shift bit that the gamepad hint's `ShiftForcedOn` changes is folded into `SLOT_ALT_FLAG_SHIFT_TILE_ENTITY` (`ShiftInUse`).
/// No live driver yet (8d2b): nothing sends it.
pub fn slot_alt_record(context: i32, slot: i32, action: i32, flags: i32) -> terraria_rs::player::PlayerLocalCommand {
    terraria_rs::player::PlayerLocalCommand {
        kind: terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_ALT,
        reserved: 0,
        ints: [context, slot, terraria_rs::player::u56_slot::pack_alt_word(action, flags)],
    }
}

/// The kind A record (`SLOT_TOGGLE`, decision 33) for the favourite toggle on the owner's inventory slot (contexts 0 and 2), plan 70
/// 8d2b. The client's choice (the favourite key held, `OverrideHover`'s cursor 3) stays on the client; `flags` are the
/// `u56_slot::SLOT_T_FLAG_*` bits. No live driver yet (8d2b): nothing sends it.
pub fn slot_toggle_record(context: i32, slot: i32, flags: i32) -> terraria_rs::player::PlayerLocalCommand {
    terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_TOGGLE, reserved: 0, ints: [context, slot, flags] }
}

/// The kind E record (`EQUIP_SWAP`, decision 33) for the equipment branches of RightClick (TryItemSwap, SwapEquip) on the owner's
/// inventory slot, context 0, plan 70 8d2c. `flags` are the `u56_slot::SLOT_E_FLAG_*` bits. The client's gamepad and bag tests
/// are flags; the swap bodies run on the host. No live driver yet (8d2c): nothing sends it.
pub fn slot_equip_record(context: i32, slot: i32, flags: i32) -> terraria_rs::player::PlayerLocalCommand {
    terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_EQUIP, reserved: 0, ints: [context, slot, flags] }
}

/// The kind F record (`HIDE_TOGGLE`, decision 33) for a click on a hide icon of the equipment pages (plan 70 8d2d): `toggle` is
/// `u56_slot::SLOT_H_TOGGLE_*` (accessory, misc, super cart), `flags` the `u56_slot::SLOT_H_FLAG_*` bits (the client's hit test
/// and the mouse state). The client's `mouseLeftRelease = false` after a misc or cart click stays on the client. No live driver
/// yet (8d2d): nothing sends it.
pub fn slot_hide_record(toggle: i32, slot: i32, flags: i32) -> terraria_rs::player::PlayerLocalCommand {
    terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_HIDE, reserved: 0, ints: [toggle, slot, flags] }
}

/// The kind G record (`CHEST_BUTTON`, decision 43, plan 70 8d2e E-a) for one of the open container's panel buttons: `button` is
/// the `u56_slot::CHEST_BUTTON_*` id (0 loot all, 1 deposit all, 2 quick stack, 3 restock, 4 sort). The words after the button
/// are reserved and zero. Nothing sends it yet (no live driver, Q5).
pub fn chest_button_record(button: i32) -> terraria_rs::player::PlayerLocalCommand {
    terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_CHEST_BUTTON, reserved: 0, ints: [button, 0, 0] }
}

#[cfg(test)]
mod chest_button_record_tests {
    use super::*;

    #[test]
    fn the_chest_button_record_round_trips_into_the_entry_args() {
        use terraria_rs::player::u56_slot::*;
        for button in [CHEST_BUTTON_LOOT_ALL, CHEST_BUTTON_DEPOSIT_ALL, CHEST_BUTTON_QUICK_STACK, CHEST_BUTTON_RESTOCK, CHEST_BUTTON_SORT] {
            let rec = chest_button_record(button);
            assert_eq!({ rec.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_CHEST_BUTTON);
            assert_eq!(terraria_rs::player::PLAYER_LOCAL_CMD_CHEST_BUTTON, 8);
            let a = chest_button_entry_args(&rec);
            assert_eq!({ a.ints }[..3], [button, 0, 0]);
        }
    }
}

#[cfg(test)]
mod slot_equip_tests {
    use super::*;

    #[test]
    fn the_equip_record_becomes_the_entry_args() {
        use terraria_rs::player::u56_slot::*;
        let flags = SLOT_E_FLAG_MOUSE_RIGHT | SLOT_E_FLAG_MOUSE_RIGHT_RELEASE | SLOT_E_FLAG_EQUIP;
        let rec = slot_equip_record(0, 12, flags);
        assert_eq!({ rec.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_EQUIP);
        let a = equip_entry_args(&rec);
        assert_eq!({ a.ints }[..3], [0, 12, flags]);
    }
}

#[cfg(test)]
mod slot_toggle_tests {
    use super::*;

    #[test]
    fn the_favourite_record_becomes_the_entry_args() {
        use terraria_rs::player::u56_slot::*;
        let flags = SLOT_T_FLAG_MOUSE_LEFT | SLOT_T_FLAG_MOUSE_LEFT_RELEASE | SLOT_T_FLAG_CAN_FAVORITE;
        let rec = slot_toggle_record(0, 12, flags);
        assert_eq!({ rec.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_TOGGLE);
        let a = toggle_entry_args(&rec);
        assert_eq!({ a.ints }[..3], [0, 12, flags]);
    }
}

#[cfg(test)]
mod slot_alt_tests {
    use super::*;

    #[test]
    fn the_alt_click_record_becomes_the_entry_args() {
        use terraria_rs::player::u56_slot::*;
        let flags = SLOT_ALT_FLAG_MOUSE_LEFT | SLOT_ALT_FLAG_MOUSE_LEFT_RELEASE | SLOT_ALT_FLAG_SHIFT_TILE_ENTITY;
        let rec = slot_alt_record(0, 12, SLOT_ALT_ACTION_TRASH, flags);
        assert_eq!({ rec.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_ALT);
        let a = alt_entry_args(&rec);
        assert_eq!({ a.ints }[..4], [0, 12, 6, flags]);
    }
}

#[cfg(test)]
mod slot_left_tests {
    use super::*;

    #[test]
    fn the_left_click_record_becomes_the_entry_args() {
        use terraria_rs::player::u56_slot::*;
        let flags = SLOT_L_FLAG_MOUSE_LEFT | SLOT_L_FLAG_MOUSE_LEFT_RELEASE | SLOT_L_FLAG_SHIFT_HELD;
        let rec = slot_left_record(2, 54, flags);
        assert_eq!({ rec.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_LEFT);
        let a = left_entry_args(&rec);
        assert_eq!({ a.ints }[..3], [2, 54, flags]);
    }
}

#[cfg(test)]
mod slot_right_tests {
    use super::*;

    #[test]
    fn the_right_click_record_carries_the_clocks_and_becomes_the_entry_args() {
        use terraria_rs::player::u56_slot::*;
        let clocks = StackSplitClocks { stack_split: 7, stack_delay: 5, super_fast_stack: 2, ..StackSplitClocks::default() };
        let rec = slot_right_record(0, 12, SLOT_FLAG_MOUSE_RIGHT | SLOT_FLAG_MOUSE_RIGHT_RELEASE, &clocks);
        assert_eq!({ rec.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_RIGHT);
        let a = right_entry_args(&rec);
        assert_eq!({ a.ints }[..6], [0, 12, 3, 7, 2, 5]);
    }
}

#[cfg(test)]
mod slot_hide_tests {
    use super::*;

    #[test]
    fn the_hide_record_becomes_the_entry_args() {
        use terraria_rs::player::u56_slot::*;
        let flags = SLOT_H_FLAG_MOUSE_LEFT | SLOT_H_FLAG_MOUSE_LEFT_RELEASE | SLOT_H_FLAG_MOUSE_AIR | SLOT_H_FLAG_ON_ICON;
        let rec = slot_hide_record(SLOT_H_TOGGLE_MISC, 1, flags);
        assert_eq!({ rec.kind }, terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_HIDE);
        let a = hide_entry_args(&rec);
        assert_eq!({ a.ints }[..3], [1, 1, flags]);
    }
}

#[cfg(test)]
mod container52_tests {
    use super::*;
    use terraria_rs::sim::snapshot::{pack_container, pack_shop, ContainerScalars, ItemRow, ShopCustomPrices, CONTAINER_NONE};

    fn scalars() -> ContainerScalars {
        ContainerScalars { chest_x: 0, chest_y: 0, name_len: 0, name: [0; 20], disable_void_bag: 0, void_vault: 0, chest_stack: 0 }
    }

    #[test]
    fn the_accessors_read_each_kind_of_the_section() {
        let store = terraria_rs::chest_store::ChestStore::new();
        let closed = pack_container(&store, 0, -1, 0, scalars(), &[]);
        assert_eq!((open_container_kind(&closed), open_bank(&closed), npc_shop(&closed)), (CONTAINER_NONE, None, 0));
        assert!(bank_rows(&closed).is_empty() && shop_rows(&closed).is_empty());

        let shop = pack_shop(0, 5, &[ItemRow::default(); 3], ShopCustomPrices::none());
        assert_eq!((open_container_kind(&shop), open_bank(&shop), npc_shop(&shop)), (3, None, 5));
        assert_eq!(shop_rows(&shop).len(), 3);
        assert!(bank_rows(&shop).is_empty(), "a shop's rows are not bank rows");

        let mut bank = pack_container(&store, 0, -4, 0, scalars(), &[]);
        bank.kind = 2;
        bank.bank = 2;
        bank.rows = vec![ItemRow::default(); 2];
        assert_eq!((open_container_kind(&bank), open_bank(&bank)), (2, Some(2)));
        assert_eq!(bank_rows(&bank).len(), 2);
        assert!(shop_rows(&bank).is_empty());
    }

    #[test]
    fn the_crafting_stations_read_the_v54_fields() {
        use terraria_rs::sim::snapshot::{pack_stations, StationsSection, STATION_FLAG_LAVA, STATION_FLAG_MECHDUSA, STATION_FLAG_WATER};
        let mut adj = vec![0u8; 700];
        adj[18] = 1; // a station (the workbench's tile is 18)
        adj[19] = 1; // not a station: never reported
        let st = pack_stations(0, STATION_FLAG_WATER | STATION_FLAG_MECHDUSA, &adj);
        assert!(station_adj_tile(&st, 18) && !station_adj_tile(&st, 19));
        assert!(station_flag(&st, STATION_FLAG_WATER) && station_flag(&st, STATION_FLAG_MECHDUSA) && !station_flag(&st, STATION_FLAG_LAVA));
        assert!(!station_adj_tile(&StationsSection::none(), 18));
    }

    #[test]
    fn the_bank_totals_and_the_shop_custom_prices_read_the_v53_fields() {
        let store = terraria_rs::chest_store::ChestStore::new();
        let closed = pack_container(&store, 0, -1, 0, scalars(), &[]);
        assert_eq!((bank_coins(&closed), shop_custom_prices(&closed)), ([0; 4], Vec::new()));

        // A shop with three rows: row 0 and row 2 have a custom price, the mask's bit 7 is past the rows and is cut.
        let mut custom = ShopCustomPrices::none();
        custom.mask = 0b101 | (1 << 7);
        custom.prices[0] = 11;
        custom.prices[2] = -4;
        let mut shop = pack_shop(0, 5, &[ItemRow::default(); 3], custom);
        shop.bank_coins = [1_000_005, 20_000, 0, 300];
        assert_eq!(bank_coins(&shop), [1_000_005, 20_000, 0, 300]);
        assert_eq!(shop_custom_prices(&shop), vec![Some(11), None, Some(-4)]);

        // A shop with no custom prices in its rows: the section has the mask 0 and every row reads None.
        let plain = pack_shop(0, 5, &[ItemRow::default(); 2], ShopCustomPrices::none());
        assert_eq!(shop_custom_prices(&plain), vec![None, None]);

        // A bank has no custom prices.
        let bank = pack_container(&store, 0, -2, 0, scalars(), &[]);
        assert!(shop_custom_prices(&bank).is_empty());
    }
}
