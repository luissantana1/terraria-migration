//! Plan 72, 10a.6 item 1 (phase 1): the inventory layer's orchestration (layer 27, `DrawInterface_27_Inventory` -> `DrawInventory`,
//! pristine Main.cs 46635-46664 and 41888-42800). This module is the composition of the draws that exist in `trs_ui`, in vanilla's
//! order, for the part of `DrawInventory` that is the inventory itself: the trash slot, the 10 x 5 grid (slots 0-49), the coin row
//! (slots 50-53) and the ammo row (slots 54-57), and the sort button.
//!
//! Phase 1 is the first of three commits of the item (phase 2: the equip pages and the armour, accessory and dye rows; phase 3: the
//! containers: chest, savings, shop, crafting and reforge windows, guide slot, banner claim). The map icons, the bestiary and emote
//! buttons, the title "Inventory", the page icons, the radial dpad, the hotbar lock icon and the advisor card are not in phase 1; they
//! are listed in [`PHASE1_STEPS`] and in plan 72 as owed.
//!
//! The layer is closed in the running client (the caller's `playerInventory` is false, decision 3 of 10a.6, recommended), so the
//! closed path is `DrawInterface_27`'s: nothing is drawn. The open path is the composition below; nothing opens it until 10a.11.

use terraria_rs::sim::snapshot::Snapshot;
use trs_render::ui::UiBatch;
use trs_ui::coin::CoinSlotState;
use trs_ui::draw::Assets;
use trs_ui::inworld::{
    inventory_ammo, inventory_ammo_label, inventory_coin_row, inventory_grid, inventory_sort_button, inventory_trash, InventorySortInput,
    InventorySortOut, InventorySortState,
};
use trs_ui::slot::{InvItem, SlotDrawError, SlotFrame};
use trs_ui::textdraw::{TextFonts, TextInput};

use crate::item_inputs::{item_table, ItemTableInputs, SlotInput, INVENTORY_SLOTS};

/// The steps of the phase-1 composition, in vanilla's order (`DrawInventory` 41900-41917 for the trash slot and the grid, 42638-42672
/// for the coin and ammo rows, 42770-42796 for the sort button). A test checks the order.
pub const PHASE1_STEPS: [&str; 5] = [
    "trash slot (DrawTrashItemSlot, context 6)",
    "inventory grid (slots 0-49, context 0)",
    "coins label and slots 50-53 (context 1)",
    "ammo label and slots 54-57 (context 2)",
    "sort button (534, 244)",
];

/// The client-kept state of the layer (phase 1): the coin slots' draw state (`CoinSlot`, decision 53) and the sort button's hover flag.
#[derive(Default)]
pub struct InventoryState {
    pub coin: CoinSlotState,
    pub sort: InventorySortState,
}

/// The gates and mouse of the frame that the orchestration reads (the caller's values where the client does not hold them yet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InventoryGate {
    /// `Main.playerInventory` (a caller value until 10a.11).
    pub player_inventory: bool,
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ignore_mouse_interface: bool,
    /// `LocalPlayerHasPendingInventoryActions()`.
    pub pending_actions: bool,
    /// `mouseText` (a tooltip already set earlier in the layer).
    pub mouse_text: bool,
    /// `player[myPlayer].chest` (-1 closed).
    pub chest: i32,
    /// `npcShop` (client-kept, decision 60).
    pub npc_shop: i32,
    /// `NewCraftingUI.Visible` (a caller value until the crafting window is wired, 10a.6 item 3).
    pub crafting_visible: bool,
    /// `PipsUseGrid` (a caller value).
    pub pips_use_grid: bool,
    /// `Main.mouseTextColor` (the label and the slot pulse).
    pub mouse_text_colour: u8,
    /// `TextureAssets.InventoryBack` width and height (the hit test size of the slots, scale 1 and 0.6).
    pub back_size: [i32; 2],
}

/// `ChestOrShopUIVisible` (Main.cs 3035-3049): false while the crafting window or the pip grid is up; else the chest is open, or the
/// shop is (`chest == -1` and `npcShop > 0`).
pub fn chest_or_shop_visible(crafting_visible: bool, pips_use_grid: bool, chest: i32, npc_shop: i32) -> bool {
    if crafting_visible || pips_use_grid {
        return false;
    }
    if chest == -1 {
        return npc_shop > 0;
    }
    true
}

/// The inventory's `InvItem` of a table slot (the record, its colour, and the animation flag of the draw).
pub fn inv_item(s: &SlotInput) -> InvItem {
    InvItem { item: s.item, color: s.color, animated: crate::hud_inputs::item_animated(s.item.type_) }
}

/// `DrawInventory`'s mouse box test for the grid (Main.cs 41907): `mouseX > 20 && mouseX < (int)(20 + 560 * 0.85)` and the same in y
/// with 280. The grid sets `mouseInterface` when inside this box and the gates allow it.
pub fn grid_box_hit(mouse: [i32; 2], ignore: bool) -> bool {
    let s = 0.85f32;
    mouse[0] > 20 && mouse[0] < (20.0 + 560.0 * s) as i32 && mouse[1] > 20 && mouse[1] < (20.0 + 280.0 * s) as i32 && !ignore
}

/// The hit test of one inventory slot's box (Main.cs `mouseX >= x && mouseX <= x + Width * scale`, the same in y), with the
/// InventoryBack size from the caller.
pub fn slot_box_hit(mouse: [i32; 2], pos: [i32; 2], back: [i32; 2], scale: f32, ignore: bool) -> bool {
    let (w, h) = (back[0] as f32 * scale, back[1] as f32 * scale);
    mouse[0] >= pos[0] && (mouse[0] as f32) <= pos[0] as f32 + w && mouse[1] >= pos[1] && (mouse[1] as f32) <= pos[1] as f32 + h && !ignore
}

/// What phase 1 reports: the steps drawn (in order), whether any draw set the mouse interface, and the sort button's writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phase1Out {
    pub drawn: Vec<&'static str>,
    pub mouse_interface: bool,
    pub sort: InventorySortOut,
}

/// The item table's inventory list and trash, as the draws read them: slots 0-59 (the 59 rows of list 0) and the trash.
pub fn inventory_items(t: &ItemTableInputs) -> Vec<InvItem> {
    t.inventory.iter().take(INVENTORY_SLOTS).map(inv_item).collect()
}

/// `DrawInventory` phase 1 (see the module doc): draws the trash slot, the grid, the coin and ammo rows and the sort button in vanilla's
/// order. Closed (`player_inventory` false) it draws nothing and reports nothing, as `DrawInterface_27_Inventory` does.
///
/// Not done here (phase 2 and 3): the title and the page icons, the bestiary and emote buttons, the map icons, the radial dpad, the
/// advisor card, the equip pages, the containers and the crafting and reforge windows. The slot hit tests set `mouse_interface` only
/// for the grid box, the sort button and the trash, coin and ammo slots; the item clicks are routed by `route_live` (not applied yet).
pub fn draw_phase1(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    state: &mut InventoryState,
    t: &ItemTableInputs,
    f: &SlotFrame,
    text: &TextInput,
    g: &InventoryGate,
) -> Result<Phase1Out, SlotDrawError> {
    let mut out = Phase1Out::default();
    if !g.player_inventory {
        return Ok(out);
    }
    let items = inventory_items(t);
    let chest_or_shop = chest_or_shop_visible(g.crafting_visible, g.pips_use_grid, g.chest, g.npc_shop);
    let grid_hit = grid_box_hit(g.mouse, g.ignore_mouse_interface);
    out.mouse_interface |= grid_hit;

    // 1. Trash slot (DrawTrashItemSlot(0, 0), Main.cs 41902): context 6 at (448, 258) or the moved position while a chest or shop is up.
    let trash_pos = if chest_or_shop { [453, 426] } else { [448, 258] };
    let trash_scale = if chest_or_shop { 0.755 } else { 0.85 };
    out.mouse_interface |= slot_box_hit(g.mouse, trash_pos, g.back_size, trash_scale, g.ignore_mouse_interface);
    inventory_trash(batch, assets, fonts, text, f, inv_item(&t.trash), [0, 0], chest_or_shop, &mut state.coin)?;
    out.drawn.push(PHASE1_STEPS[0]);

    // 2. Grid (Main.cs 41917-41926): 10 x 5, scale 0.85, slot i + 10 j.
    for j in 0..5 {
        for i in 0..10 {
            let pos = [(20.0f32 + (i * 56) as f32 * 0.85) as i32, (20.0f32 + (j * 56) as f32 * 0.85) as i32];
            out.mouse_interface |= slot_box_hit(g.mouse, pos, g.back_size, 0.85, g.ignore_mouse_interface);
        }
    }
    inventory_grid(batch, assets, fonts, text, f, &items, &mut state.coin, None)?;
    out.drawn.push(PHASE1_STEPS[1]);

    // 3. Coins (Main.cs 42638-42655): the label, then slots 50-53 at x 497, scale 0.6.
    let coins: [InvItem; 4] = std::array::from_fn(|n| items[50 + n]);
    for n in 0..4 {
        let pos = [497, (85.0f32 + (n * 56) as f32 * 0.6 + 20.0) as i32];
        out.mouse_interface |= slot_box_hit(g.mouse, pos, g.back_size, 0.6, g.ignore_mouse_interface);
    }
    inventory_coin_row(batch, assets, fonts, text, f, &coins, &mut state.coin)?;
    out.drawn.push(PHASE1_STEPS[2]);

    // 4. Ammo (Main.cs 42656-42672): the label, then slots 54-57 at x 534, scale 0.6.
    let ammo: [InvItem; 4] = std::array::from_fn(|n| items[54 + n]);
    inventory_ammo_label(batch, fonts, f)?;
    for n in 0..4 {
        let pos = [534, (85.0f32 + (n * 56) as f32 * 0.6 + 20.0) as i32];
        out.mouse_interface |= slot_box_hit(g.mouse, pos, g.back_size, 0.6, g.ignore_mouse_interface);
    }
    inventory_ammo(batch, assets, fonts, text, f, &ammo, &mut state.coin)?;
    out.drawn.push(PHASE1_STEPS[3]);

    // 5. Sort button (Main.cs 42771-42796): the gate (chest -1, npcShop 0) is inside `inventory_sort_button`.
    let sort_in = InventorySortInput {
        mouse: g.mouse,
        mouse_left: g.mouse_left,
        mouse_left_release: g.mouse_left_release,
        ignore_mouse_interface: g.ignore_mouse_interface,
        pending_actions: g.pending_actions,
        mouse_text: g.mouse_text,
        chest: g.chest,
        npc_shop: g.npc_shop,
    };
    out.sort = inventory_sort_button(batch, assets, &mut state.sort, &sort_in).map_err(SlotDrawError::Ui)?;
    out.mouse_interface |= out.sort.mouse_interface;
    out.drawn.push(PHASE1_STEPS[4]);
    Ok(out)
}

/// Layer 27's draw as the client calls it (`DrawInterface_27_Inventory`): the closed path draws nothing; the open path runs
/// [`draw_phase1`] inside one UI batch with the scale matrix of the screen.
pub fn draw_layer(
    state: &mut InventoryState,
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    t: &ItemTableInputs,
    f: &SlotFrame,
    text: &TextInput,
    g: &InventoryGate,
    ui_scale: f32,
) -> Result<Phase1Out, SlotDrawError> {
    if !g.player_inventory {
        return Ok(Phase1Out::default());
    }
    batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Point, Some(trs_ui::layer_driver::ui_matrix(ui_scale)))?;
    let out = draw_phase1(batch, assets, fonts, state, t, f, text, g)?;
    batch.end()?;
    Ok(out)
}

/// The phase-1 frame's item table from the snapshot (`snap.items`, `snap.item_owner`); `None` when the table does not match the layout.
pub fn phase1_table(snap: &Snapshot) -> Option<ItemTableInputs> {
    item_table(&snap.items, snap.item_owner).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_in_vanilla_order() {
        // Trash and grid come first (DrawInventory 41902 and 41917), the coins and ammo later (42638, 42656), the sort button last (42771).
        assert!(PHASE1_STEPS[0].starts_with("trash"));
        assert!(PHASE1_STEPS[1].starts_with("inventory grid"));
        assert!(PHASE1_STEPS[2].starts_with("coins"));
        assert!(PHASE1_STEPS[3].starts_with("ammo"));
        assert!(PHASE1_STEPS[4].starts_with("sort"));
    }

    #[test]
    fn chest_or_shop_follows_the_getter() {
        // Crafting or the pip grid up: never.
        assert!(!chest_or_shop_visible(true, false, -1, 4));
        assert!(!chest_or_shop_visible(false, true, 3, 0));
        // No chest: only a shop counts.
        assert!(!chest_or_shop_visible(false, false, -1, 0));
        assert!(chest_or_shop_visible(false, false, -1, 2));
        // A chest is open: always.
        assert!(chest_or_shop_visible(false, false, 5, 0));
    }

    #[test]
    fn grid_box_matches_the_vanilla_limits() {
        // (int)(20 + 560 * 0.85) = 496 and (int)(20 + 280 * 0.85) = 258: the box is exclusive at both ends.
        assert!(grid_box_hit([21, 21], false));
        assert!(!grid_box_hit([20, 21], false));
        assert!(grid_box_hit([495, 100], false));
        assert!(!grid_box_hit([496, 100], false));
        assert!(!grid_box_hit([100, 258], false));
        assert!(!grid_box_hit([100, 100], true), "IgnoreMouseInterface");
    }

    #[test]
    fn slot_box_is_inclusive_at_the_far_edge() {
        // InventoryBack 52 x 52 at scale 0.6: the far edge is 31.2, so 31 is inside (<=) and 32 is not.
        assert!(slot_box_hit([497, 105], [497, 105], [52, 52], 0.6, false));
        assert!(slot_box_hit([528, 105], [497, 105], [52, 52], 0.6, false));
        assert!(!slot_box_hit([529, 105], [497, 105], [52, 52], 0.6, false));
        assert!(!slot_box_hit([497, 105], [497, 105], [52, 52], 0.6, true));
    }
}
