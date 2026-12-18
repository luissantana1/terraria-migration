//! Plan 72, 10a.6b: the open container's inputs from the snapshot and the loaded strings: the chest panel (`ChestUI.Draw`,
//! pristine UI/ChestUI.cs, called from `DrawInventory` at Main.cs 42712), the bank's rows (piggy, safe, forge, void vault) and the
//! chest's kind 8 click (`senders::chest_button_from_out`).
//!
//! The draws are `trs_ui::inworld::chest_panel` (ChestPanelInput, ChestUiState) with fixture compares from 8d5; this module only
//! builds their inputs. Nothing calls it in the running client yet: the chest panel is drawn from the inventory layer's
//! orchestration (10a.6, part 3), which needs the open state (a caller value until 10a.11).
//!
//! Chest slot clicks (kinds B and C on contexts 3, 4, 32) are NOT routed: the sim's native paths cover contexts 0 and 2 only
//! (`player/u56_slot.rs`), and the managed fallback for the container contexts is not verified. Hover clears (kind 23) are routed
//! by `route_live` for these contexts.

use terraria_rs::sim::snapshot::{ContainerScalars, ItemRow};
use trs_lang::data::Localization;
use trs_ui::inworld::{ChestLang, ChestPanelInput, ShopPanelInput, TileRef};
use trs_ui::slot::InvItem;

use terraria_rs::item::stacking::can_stack;
use terraria_rs::item_record::ItemRecord;

use crate::hud_inputs::item_animated;

/// `ChestUI.IsBlockedFromTransferIntoChest` (ChestUI.cs 1186-1202): a favourited Piggy Bank (3213) or Void Vault item (4131, 5325)
/// does not go into the bank it is kept in (piggy -2, void vault -5). `chest` is `player.chest`.
pub fn blocked_from_transfer(item: &ItemRecord, chest: i32) -> bool {
    (item.type_ == 3213 && item.favorited != 0 && chest == -2) || ((item.type_ == 4131 || item.type_ == 5325) && item.favorited != 0 && chest == -5)
}

/// `ChestUI.TryPlacingInChest(inv, slot, justCheck: true, context)` (ChestUI.cs 1205-1260): whether `item` would go into the open
/// container. The first stack that can take some of the item ends the stack pass (vanilla's `break`), and a stack of the item
/// needs a free slot after it. `rows` are the container's rows (the stacks and the free slots); `chest` is `player.chest`.
pub fn can_place_in_chest(item: &ItemRecord, rows: &[ItemRow], chest: i32) -> bool {
    if blocked_from_transfer(item, chest) {
        return false;
    }
    let mut placed = false;
    if item.max_stack > 1 {
        for row in rows {
            let c = &row.rec;
            if c.stack >= c.max_stack || !can_stack(item.type_, item.prefix, c.type_, c.prefix) {
                continue;
            }
            let num = if item.stack + c.stack > c.max_stack { c.max_stack - c.stack } else { item.stack };
            placed = placed || num > 0;
            break;
        }
    }
    if !placed && item.stack > 0 {
        placed = rows.iter().any(|r| r.rec.stack == 0);
    }
    placed
}

/// The inputs of the chest panel that the client reads from the frame (the mouse, the gates, the open chest's id and the tile).
#[derive(Clone, Copy, Debug)]
pub struct ChestFrame<'a> {
    /// `player[myPlayer].chest`: -1 closed, a world chest > -1, a bank -2..-5.
    pub chest: i32,
    pub mouse: [i32; 2],
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub hidden_by_ui: bool,
    pub inv_bottom: i32,
    pub mouse_text_color: u8,
    pub our_favorite_color: [u8; 4],
    pub lang: &'a ChestLang,
    pub tile: TileRef,
}

/// `Lang.inter`, `chestType`, `chestType2`, `dresserType` and the bank names from the loaded legacy tables (ChestUI.cs 135-158).
/// `item_3988`, `3813` and `4076` are the item names (`Lang.GetItemNameValue`, the manager's text by key).
pub fn chest_lang(loc: &Localization) -> Result<ChestLang, String> {
    let legacy = |k: &str| loc.lang.legacy.get(k).cloned().ok_or_else(|| format!("no legacy table {k}"));
    let inter = legacy("inter")?;
    let item = |id: i32| -> String {
        let key = loc.lang.item_name(&loc.manager, id).key().to_string();
        loc.manager.get_text_value(&key).unwrap_or(key)
    };
    let at = |v: &[String], i: usize| v.get(i).cloned().unwrap_or_default();
    Ok(ChestLang {
        bank_name: [at(&inter, 32), at(&inter, 33), item(3813), item(4076)],
        item_3988: item(3988),
        chest_type: legacy("chestType")?,
        chest_type2: legacy("chestType2")?,
        dresser_type: legacy("dresserType")?,
        inter,
    })
}

/// The container's rows as the draw reads them (`ItemSlot.Draw` contexts 3, 4, 32 and 15): the record and its colour, and the
/// animation flag the icon draw uses (`item_animated`, the hotbar's rule).
pub fn container_items(rows: &[ItemRow]) -> Vec<InvItem> {
    rows.iter().map(|r| InvItem { item: r.rec, color: r.color, animated: item_animated(r.rec.type_) }).collect()
}

/// The open chest's name units (`name_len` of them, the snapshot's `name`); empty when the section has no scalars.
pub fn chest_name(s: Option<&ContainerScalars>) -> Vec<u16> {
    match s {
        Some(s) => {
            let (len, name) = ({ s.name_len } as usize, { s.name });
            name[..len.min(name.len())].to_vec()
        }
        None => Vec::new(),
    }
}

/// Builds the chest panel's input from the frame and the section: the name, the void vault's pulse bytes (context 32 only, read by
/// the caller from the item rows; `pulse` is empty otherwise) and no glow (the glow draw is 8d5e, owned by the caller).
/// `name` and `pulse` are borrowed, so the caller keeps them alive for the draw.
pub fn chest_panel_input<'a>(f: &ChestFrame<'a>, name: &'a [u16], pulse: &'a [u8]) -> ChestPanelInput<'a> {
    ChestPanelInput {
        mouse: f.mouse,
        ignore_mouse_interface: f.ignore_mouse_interface,
        mouse_left: f.mouse_left,
        mouse_left_release: f.mouse_left_release,
        chest: f.chest,
        hidden_by_ui: f.hidden_by_ui,
        inv_bottom: f.inv_bottom,
        mouse_text_color: f.mouse_text_color,
        our_favorite_color: f.our_favorite_color,
        name,
        tile: f.tile,
        lang: f.lang,
        pulse,
        glow: None,
    }
}

/// The shop panel's inputs (10a.6c, `ItemSlot`/`DrawInventory` shop block, Main.cs 42663-42700): the frame's mouse and gates, the
/// client's `Main.stackSplit` (the buy gate; `stack_split` is the caller's), the snapshot's `npc_shop`, the four bank totals and the
/// chest id. `custom_currency` is -1 (no custom currency path yet: 8g9b is owed) and `pips_use_grid` is the caller's.
#[derive(Clone, Copy, Debug)]
pub struct ShopFrame {
    pub mouse: [i32; 2],
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub mouse_right: bool,
    pub stack_split: i32,
    pub chest: i32,
    pub npc_shop: i32,
    pub pips_use_grid: bool,
    pub inv_bottom: i32,
    pub mouse_text_color: u8,
    pub bank_coins: [i64; 4],
}

/// Builds the shop panel's input from the frame and the container section (its rows are the shop's, see [`container_items`]).
pub fn shop_panel_input(f: &ShopFrame) -> ShopPanelInput {
    ShopPanelInput {
        mouse: f.mouse,
        ignore_mouse_interface: f.ignore_mouse_interface,
        mouse_left: f.mouse_left,
        mouse_left_release: f.mouse_left_release,
        mouse_right: f.mouse_right,
        stack_split: f.stack_split,
        chest: f.chest,
        npc_shop: f.npc_shop,
        pips_use_grid: f.pips_use_grid,
        inv_bottom: f.inv_bottom,
        mouse_text_color: f.mouse_text_color,
        custom_currency: -1,
        bank_coins: f.bank_coins,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack_row(t: i32, stack: i32, max: i32) -> ItemRow {
        ItemRow { list: 3, slot: 0, rec: ItemRecord { type_: t, stack, max_stack: max, ..ItemRecord::default() }, color: [0; 4] }
    }

    fn free() -> ItemRow {
        stack_row(0, 0, 0)
    }

    #[test]
    fn placement_needs_a_stack_or_a_free_slot() {
        let item = ItemRecord { type_: 5, stack: 3, max_stack: 99, ..ItemRecord::default() };
        // A free slot is enough for a stackable item.
        assert!(can_place_in_chest(&item, &[stack_row(9, 1, 1), free()], 0));
        // A matching partial stack takes the item even with no free slot.
        assert!(can_place_in_chest(&item, &[stack_row(5, 10, 99)], 0));
        // Full stacks and no free slot: no.
        assert!(!can_place_in_chest(&item, &[stack_row(5, 99, 99)], 0));
        // Unstackable (max stack 1) needs a free slot.
        let tool = ItemRecord { type_: 5, stack: 1, max_stack: 1, ..ItemRecord::default() };
        assert!(!can_place_in_chest(&tool, &[stack_row(5, 1, 1)], 0));
        assert!(can_place_in_chest(&tool, &[stack_row(5, 1, 1), free()], 0));
        // An air item (stack 0) never goes in.
        let air = ItemRecord { type_: 5, stack: 0, max_stack: 99, ..ItemRecord::default() };
        assert!(!can_place_in_chest(&air, &[free()], 0));
    }

    #[test]
    fn favourited_bank_items_stay_in_their_bank() {
        let piggy = ItemRecord { type_: 3213, stack: 1, max_stack: 1, favorited: 1, ..ItemRecord::default() };
        assert!(blocked_from_transfer(&piggy, -2));
        assert!(!blocked_from_transfer(&piggy, -3));
        assert!(!can_place_in_chest(&piggy, &[free()], -2));
        let unfav = ItemRecord { favorited: 0, ..piggy };
        assert!(!blocked_from_transfer(&unfav, -2));
        let vault = ItemRecord { type_: 4131, stack: 1, max_stack: 1, favorited: 1, ..ItemRecord::default() };
        assert!(blocked_from_transfer(&vault, -5));
    }

    fn row(t: i32, stack: i32) -> ItemRow {
        ItemRow { list: 3, slot: 0, rec: ItemRecord { type_: t, stack, ..ItemRecord::default() }, color: [1, 2, 3, 4] }
    }

    #[test]
    fn rows_become_draw_items_with_colour_and_animation() {
        let items = container_items(&[row(1, 5), row(0, 0)]);
        assert_eq!(items.len(), 2);
        assert_eq!({ items[0].item.stack }, 5);
        assert_eq!(items[0].color, [1, 2, 3, 4]);
        assert!(!items[0].animated);
    }

    #[test]
    fn name_is_the_snapshot_units_up_to_name_len() {
        let mut s = ContainerScalars { chest_x: 0, chest_y: 0, name_len: 3, name: [0; 20], disable_void_bag: 0, void_vault: 0, chest_stack: 0 };
        s.name[0] = 'A' as u16;
        s.name[1] = 'B' as u16;
        s.name[2] = 'C' as u16;
        s.name[3] = 'D' as u16;
        assert_eq!(chest_name(Some(&s)), vec!['A' as u16, 'B' as u16, 'C' as u16]);
        assert!(chest_name(None).is_empty());
    }

    #[test]
    fn panel_input_carries_the_frame_and_no_glow() {
        let lang = ChestLang::default();
        let f = ChestFrame {
            chest: -2,
            mouse: [10, 20],
            ignore_mouse_interface: false,
            mouse_left: true,
            mouse_left_release: false,
            hidden_by_ui: false,
            inv_bottom: 300,
            mouse_text_color: 255,
            our_favorite_color: [9, 9, 9, 255],
            lang: &lang,
            tile: TileRef { tile_type: 21, frame_x: 0 },
        };
        let name: Vec<u16> = Vec::new();
        let pulse: Vec<u8> = Vec::new();
        let p = chest_panel_input(&f, &name, &pulse);
        assert_eq!(p.chest, -2);
        assert_eq!(p.mouse, [10, 20]);
        assert!(p.mouse_left && !p.mouse_left_release);
        assert_eq!(p.inv_bottom, 300);
        assert!(p.glow.is_none());
    }
}

#[cfg(test)]
mod shop_tests {
    use super::*;

    #[test]
    fn shop_input_takes_the_snapshot_coins_and_no_custom_currency() {
        let f = ShopFrame {
            mouse: [100, 200],
            ignore_mouse_interface: false,
            mouse_left: true,
            mouse_left_release: true,
            mouse_right: false,
            stack_split: 1,
            chest: -1,
            npc_shop: 4,
            pips_use_grid: false,
            inv_bottom: 300,
            mouse_text_color: 200,
            bank_coins: [1, 2, 3, 4],
        };
        let p = shop_panel_input(&f);
        assert_eq!(p.npc_shop, 4);
        assert_eq!(p.custom_currency, -1);
        assert_eq!(p.bank_coins, [1, 2, 3, 4]);
        assert!(p.mouse_left && p.mouse_left_release && !p.mouse_right);
        assert_eq!(p.chest, -1);
    }
}

