//! Plan 72, 10a.6 item 1: the inventory layer's orchestration (layer 27, `DrawInterface_27_Inventory` -> `DrawInventory`, pristine
//! Main.cs 46635-46664 and 41888-42800). This module composes the draws that exist in `trs_ui`, in vanilla's order.
//!
//! Done (phases 1 and 2):
//! - phase 1: the trash slot, the 10 x 5 grid, the coin row, the ammo row and the sort button;
//! - phase 2: the PvP and team icons, the bestiary and emote buttons (`DrawPVPIcons`, `DrawBestiaryIcon`, `DrawEmoteBubblesButton`),
//!   the page icons (`DrawPageIcons`), and the equipment page content of EquipPage 0 (armour, accessories, dyes) and EquipPage 2
//!   (misc equips and dyes), with the armour's `num20` shift of the extra accessory slots folded into the layout's map push.
//!
//! Not done (phase 3 and owed): the title "Inventory" (`Lang.inter[4]`), the hotbar lock icon, the radial dpad, the advisor card, the
//! map icons (`mapEnabled`, plan 70 8f is not drawn here), EquipPage 1 (the housing draw `DrawNPCHousesInUI`), the EquipPage 2 buff block
//! (`draw_equip_page_buffs`, needs the bar player), the containers and windows (chest, savings, shop, crafting, reforge, guide slot,
//! banner claim, creative menu). See [`STEPS`] for the full list with each step's state.
//!
//! The layer is closed in the running client (the caller's `playerInventory` is false, 10a.6 decision 3), so the closed path draws
//! nothing, as `DrawInterface_27_Inventory` does (it also resets `EquipPage` to 0, which the caller keeps). The open path runs only
//! when the caller opens it (10a.11).

use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::snapshot::Snapshot;
use trs_render::ui::UiBatch;
use trs_ui::coin::CoinSlotState;
use trs_ui::draw::Assets;
use trs_ui::equip::{demon_heart_shown, equip_page0, equip_page2, master_mode_shown, EquipFrame, EquipLayout, EquipTables, LoadoutRows};
use trs_ui::inventory_icons::{
    draw_bestiary_icon, draw_emote_bubbles_button, draw_page_icons, draw_pvp_icons, MenuButtonInput, MenuButtonsState, PageIconsInput,
    PvpIconsInput, PvpIconsState,
};
use trs_ui::inworld::{
    inventory_ammo, inventory_ammo_label, inventory_coin_row, inventory_grid, inventory_sort_button, inventory_trash, InventorySortInput,
    InventorySortOut, InventorySortState,
};
use trs_ui::slot::{InvItem, SlotDrawError, SlotFrame};
use trs_ui::textdraw::{TextFonts, TextInput};

use crate::hud_inputs::local_player;
use crate::item_inputs::{item_table, scalars, ItemTableInputs, PlayerItemScalars, SlotInput, INVENTORY_SLOTS};

/// One step of `DrawInventory` in vanilla's order, with its state in this build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    /// Drawn by [`draw_inventory`].
    Drawn,
    /// Not drawn: the owner is named (a later phase, or a caller value that is not in the snapshot yet).
    Owed(&'static str),
}

/// The steps of the open path, in vanilla's order (`DrawInventory` line numbers in the names).
pub const STEPS: [(&str, StepState); 17] = [
    ("PvP and team icons (DrawPVPIcons, 41890)", StepState::Drawn),
    ("bestiary button (DrawBestiaryIcon, 41900)", StepState::Drawn),
    ("emote bubbles button (DrawEmoteBubblesButton, 41901)", StepState::Drawn),
    ("trash slot (DrawTrashItemSlot, context 6, 41902)", StepState::Drawn),
    ("title \"Inventory\" (Lang.inter[4], 41904)", StepState::Owed("phase 3: the title is one MouseText string, not a trs_ui draw yet")),
    ("inventory grid, slots 0-49 (41917-41926)", StepState::Drawn),
    ("hotbar lock icon (DrawHotbarLockIcon, 41933)", StepState::Owed("needs the hotbar lock gate in the frame")),
    ("radial dpad (ItemSlot.DrawRadialDpad, 41935)", StepState::Owed("no trs_ui draw yet")),
    ("achievement advisor card (41938-41942)", StepState::Owed("advisor card inputs (plan 72 item 3 of 10a.5)")),
    ("map icons (mapEnabled, 41944-42033)", StepState::Owed("the map is plan 70 8f, not drawn on the inventory yet")),
    ("page icons (DrawPageIcons, 42041)", StepState::Drawn),
    ("EquipPage 2: misc equips and dyes (42059-42177)", StepState::Drawn),
    ("EquipPage 2: buff block (42198-42252)", StepState::Owed("draw_equip_page_buffs needs the BarPlayer and BarsUi of the frame")),
    ("EquipPage 1: housing (DrawNPCHousesInUI, 42259)", StepState::Owed("house banners in the inventory: 10b-12 state")),
    ("EquipPage 0: armour, accessories, dyes (42257-42411)", StepState::Drawn),
    ("coins label and slots 50-53 (42638-42655)", StepState::Drawn),
    ("ammo label and slots 54-57 (42656-42672), sort button (42771-42796)", StepState::Drawn),
];

/// The client-kept state of the layer: the coin slots (`CoinSlot`, decision 53), the sort button's and the PvP and menu buttons'
/// hover flags, and the equipment page (`Main.EquipPage`, `EquipPageSelected`).
#[derive(Default)]
pub struct InventoryState {
    pub coin: CoinSlotState,
    pub sort: InventorySortState,
    pub pvp: PvpIconsState,
    pub menu: MenuButtonsState,
    /// `EquipPage`: 0 armour, 1 housing, 2 misc equips, 3 the buffs' page of the icons.
    pub equip_page: i32,
    /// `EquipPageSelected`.
    pub equip_page_selected: i32,
}

/// The player's facts that the snapshot holds (the local player's row, the owner's UI flags and difficulty).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerFacts {
    pub scalars: PlayerItemScalars,
    /// `extraAccessory` (v43).
    pub extra_accessory: bool,
    /// `Main.expertMode`, `Main.masterMode` (the owner's `UiPlayerSlot.difficulty`: 1 expert, 2 master).
    pub expert: bool,
    pub master: bool,
    /// `player.hostile` (the owner's UI flags) and `player.team`.
    pub hostile: bool,
    pub team: i32,
}

/// The facts of the local player from the snapshot (`None` when there is no local player row).
pub fn player_facts(snap: &Snapshot) -> Option<PlayerFacts> {
    let (p, _row) = local_player(&snap.players, &snap.entities)?;
    let owner = usize::from(snap.item_owner);
    let ui = snap.ui.players.get(owner).copied().unwrap_or_default();
    let hostile = ui.flags & terraria_rs::sim::snapshot::UI_PLAYER_HOSTILE != 0;
    Some(PlayerFacts {
        scalars: scalars(&p),
        extra_accessory: p.extra_accessory != 0,
        expert: ui.difficulty >= 1,
        master: ui.difficulty >= 2,
        hostile,
        team: p.team,
    })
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

fn inv_items(v: &[SlotInput]) -> Vec<InvItem> {
    v.iter().map(inv_item).collect()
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

/// The `num20` shift of the armour column (Main.cs 42010-42030 region, `DrawInventory`): `num19 = 8 + extra slots`; with the screen
/// under 950 high and `num19 >= 10`, the column moves up by `(int)(56 * 0.85 * (num19 - 9))`. Returned as the map push it adds to `174 + mH`.
pub fn armour_column_shift(screen_height: i32, extra_slots: i32) -> i32 {
    let num19 = 8 + extra_slots;
    if screen_height < 950 && num19 >= 10 {
        -((56.0f32 * 0.85 * (num19 - 9) as f32) as i32)
    } else {
        0
    }
}

/// The caller's values of one frame (the client's states and the screen): everything that is not the snapshot's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InventoryGate {
    /// `Main.playerInventory` (a caller value until 10a.11).
    pub player_inventory: bool,
    pub screen_width: i32,
    pub screen_height: i32,
    /// `mH` (the map's push; 0 while the map is not drawn).
    pub mh: i32,
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ignore_mouse_interface: bool,
    pub using_gamepad: bool,
    /// `LocalPlayerHasPendingInventoryActions()`.
    pub pending_actions: bool,
    /// `mouseText` (a tooltip already set earlier in the layer).
    pub mouse_text: bool,
    /// `player[myPlayer].chest` (-1 closed) and `npcShop` (client-kept, decision 60).
    pub chest: i32,
    pub npc_shop: i32,
    /// `NewCraftingUI.Visible` and `PipsUseGrid` (caller values until the crafting window is wired, 10a.6 item 3).
    pub crafting_visible: bool,
    pub pips_use_grid: bool,
    /// `editChest` (the chest panel's rename state; caller).
    pub edit_chest: bool,
    /// `netMode` (0 in single player) and `teamBasedSpawnsSeed` (world flag: caller until the world flags are in the frame).
    pub net_mode: i32,
    pub team_based_spawns_seed: bool,
    /// `Main.mouseTextColor` (the label and the slot pulse).
    pub mouse_text_colour: u8,
    /// `TextureAssets.InventoryBack` width and height (the hit test size of the slots).
    pub back_size: [i32; 2],
    /// `Main.mouseItem` (the carried item, from the table) is read from the table; its page choice (`ItemSlot.SelectEquipPage`) is
    /// the caller's: -1 when it picks none (owed, see [`STEPS`] and plan 72).
    pub mouse_item_equip_page: i32,
    /// The client's visual-effects time and the loadout-change clock (decision 30; caller values until the client's clock is wired).
    pub time_for_visual_effects: f64,
    pub loadout_change_time: f64,
    /// `Main.FlashyEffectsInterface` (vanilla default true; the option is read at 10a.12).
    pub flashy: bool,
    /// `CaptureModeDisabled` (Main.cs 294): caller.
    pub capture_mode_disabled: bool,
}

/// What the open path reports: the mouse interface, the sort button's writes, and the page and button outputs for the router.
#[derive(Clone, Debug, Default)]
pub struct InventoryOut {
    /// The steps drawn, in order.
    pub drawn: Vec<&'static str>,
    pub mouse_interface: bool,
    pub sort: InventorySortOut,
    /// The page icons' output: the new `EquipPageSelected` and `EquipPage` the caller stores in [`InventoryState`].
    pub page: Option<trs_ui::inventory_icons::PageIconsOut>,
}

/// The equipment frame of the pages, from the snapshot's slot frame and the gate's values.
fn equip_frame(f: &SlotFrame, t: &ItemTableInputs, pf: &PlayerFacts, g: &InventoryGate) -> EquipFrame {
    let sc = &pf.scalars;
    EquipFrame {
        slot: *f,
        loadout_index: sc.current_loadout_index,
        extra_accessory: pf.extra_accessory,
        expert_mode: pf.expert,
        master_mode: pf.master,
        hide_visible_accessory: sc.hide_visible_accessory,
        hide_misc: sc.hide_misc,
        unlocked_super_cart: sc.unlocked_super_cart,
        enabled_super_cart: sc.enabled_super_cart,
        carried: (!t.carried.is_air()).then(|| inv_item(&t.carried)),
        cursor: g.mouse,
        ignore_mouse_interface: g.ignore_mouse_interface,
        time_for_visual_effects: g.time_for_visual_effects,
        loadout_change_time: g.loadout_change_time,
        flashy: g.flashy,
    }
}

fn equip_tables(t: &ItemTableInputs) -> EquipTables {
    EquipTables {
        armor: inv_items(&t.armor),
        dye: inv_items(&t.dye),
        misc: inv_items(&t.misc_equips),
        misc_dye: inv_items(&t.misc_dyes),
        loadouts: std::array::from_fn(|k| LoadoutRows { armor: inv_items(&t.loadouts[k].armor), dye: inv_items(&t.loadouts[k].dye) }),
    }
}

/// `DrawInventory` (the open path). Closed (`player_inventory` false) it draws nothing and reports nothing.
///
/// `f` is the slot frame of the hotbar (`SlotFrame`), `text` the text input, `pf` the player's facts, `t` the owner's item table.
/// Errors are the draws' (`SlotDrawError`).
#[allow(clippy::too_many_arguments)]
pub fn draw_inventory(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    state: &mut InventoryState,
    t: &ItemTableInputs,
    pf: &PlayerFacts,
    f: &SlotFrame,
    text: &TextInput,
    g: &InventoryGate,
) -> Result<InventoryOut, SlotDrawError> {
    let mut out = InventoryOut::default();
    if !g.player_inventory {
        return Ok(out);
    }
    let items: Vec<InvItem> = inv_items(&t.inventory).into_iter().take(INVENTORY_SLOTS).collect();
    // The equipment frame and tables (pure reads of the table and the facts), and the extra accessory slots they give (the armour
    // column's shift, `GetAmountOfExtraAccessorySlotsToShow` = the demon heart and master mode slots).
    let ef = equip_frame(f, t, pf, g);
    let et = equip_tables(t);
    let extra = demon_heart_shown(&ef, &et) as i32 + master_mode_shown(&ef, &et) as i32;
    let shift = armour_column_shift(g.screen_height, extra);
    let chest_or_shop = chest_or_shop_visible(g.crafting_visible, g.pips_use_grid, g.chest, g.npc_shop);
    let back = g.back_size;
    // The release edge is consumed by the buttons that take the click (`consume_mouse_left_release`), as vanilla's later draws read it.
    let mut release = g.mouse_left_release;
    let ui = |e: trs_render::ui::UiError| SlotDrawError::Ui(e);

    // DrawPVPIcons (41890): sets the scale 0.6 when drawn; the scale is 0.85 for the rest of the inventory.
    let pvp_in = PvpIconsInput {
        equip_page: state.equip_page,
        screen_width: g.screen_width,
        mh: g.mh,
        should_pvp_draw: g.net_mode == 1,
        team_based_spawns_seed: g.team_based_spawns_seed,
        hostile: pf.hostile,
        team: pf.team,
        team_change_allowed: true,
        net_mode: g.net_mode,
        inventory_scale: 0.85,
        mouse: g.mouse,
        ignore_mouse_interface: g.ignore_mouse_interface,
        using_gamepad: g.using_gamepad,
        mouse_left: g.mouse_left,
        mouse_left_release: release,
    };
    let pvp = draw_pvp_icons(batch, assets, &mut state.pvp, &pvp_in).map_err(ui)?;
    out.mouse_interface |= pvp.mouse_interface;
    out.drawn.push(STEPS[0].0);

    // DrawBestiaryIcon and DrawEmoteBubblesButton (41900-41901): the pivot is (0, 0), the gates are the chest's and the pending actions.
    let menu_in = |release: bool| MenuButtonInput {
        chest_or_shop_ui_visible: chest_or_shop,
        edit_chest: g.edit_chest,
        mouse: g.mouse,
        ignore_mouse_interface: g.ignore_mouse_interface,
        local_player_has_pending_inventory_actions: g.pending_actions,
        mouse_left: g.mouse_left,
        mouse_left_release: release,
        mouse_text: g.mouse_text,
    };
    let bestiary = draw_bestiary_icon(batch, assets, &mut state.menu, &menu_in(release)).map_err(ui)?;
    out.mouse_interface |= bestiary.mouse_interface;
    if bestiary.consume_mouse_left_release {
        release = false;
    }
    out.drawn.push(STEPS[1].0);
    let emote = draw_emote_bubbles_button(batch, assets, &mut state.menu, &menu_in(release)).map_err(ui)?;
    out.mouse_interface |= emote.mouse_interface;
    if emote.consume_mouse_left_release {
        release = false;
    }
    out.drawn.push(STEPS[2].0);

    // Trash slot (41902), the grid (41917-41926).
    let trash_pos = if chest_or_shop { [453, 426] } else { [448, 258] };
    let trash_scale = if chest_or_shop { 0.755 } else { 0.85 };
    out.mouse_interface |= slot_box_hit(g.mouse, trash_pos, back, trash_scale, g.ignore_mouse_interface);
    inventory_trash(batch, assets, fonts, text, f, inv_item(&t.trash), [0, 0], chest_or_shop, &mut state.coin)?;
    out.drawn.push(STEPS[3].0);

    out.mouse_interface |= grid_box_hit(g.mouse, g.ignore_mouse_interface);
    for j in 0..5 {
        for i in 0..10 {
            let pos = [(20.0f32 + (i * 56) as f32 * 0.85) as i32, (20.0f32 + (j * 56) as f32 * 0.85) as i32];
            out.mouse_interface |= slot_box_hit(g.mouse, pos, back, 0.85, g.ignore_mouse_interface);
        }
    }
    inventory_grid(batch, assets, fonts, text, f, &items, &mut state.coin, None)?;
    out.drawn.push(STEPS[5].0);

    // Page icons (42041): yPos = num20 - 32 with num20 = 174 + mH and the armour column's shift.
    let y_pos = 174 + g.mh + shift - 32;
    let page_in = PageIconsInput {
        y_pos,
        screen_width: g.screen_width,
        mouse: g.mouse,
        mouse_item_stack: t.carried.item.stack,
        mouse_item_dye: i32::from(t.carried.item.dye),
        ignore_mouse_interface: g.ignore_mouse_interface,
        mouse_left: g.mouse_left,
        mouse_left_release: release,
        equip_page: state.equip_page,
        equip_page_selected: state.equip_page_selected,
        mouse_item_equip_page: g.mouse_item_equip_page,
        capture_mode_disabled: g.capture_mode_disabled,
        using_gamepad: g.using_gamepad,
    };
    let page = draw_page_icons(batch, assets, &page_in).map_err(ui)?;
    out.mouse_interface |= page.mouse_interface;
    state.equip_page_selected = page.equip_page_selected;
    state.equip_page = page.equip_page;
    out.drawn.push(STEPS[10].0);
    out.page = Some(page);

    // The equipment page content of this frame's `EquipPage` (42059 for 2, 42257 for 0; 1 is owed).
    let lay = EquipLayout { screen_width: g.screen_width, map_push: g.mh + armour_column_shift(g.screen_height, extra), scale: 0.85 };
    match state.equip_page {
        2 => {
            equip_page2(batch, assets, fonts, &ef, &et, lay, text)?;
            out.drawn.push(STEPS[11].0);
        }
        0 => {
            equip_page0(batch, assets, fonts, &ef, &et, lay, text)?;
            out.drawn.push(STEPS[14].0);
        }
        _ => {}
    }

    // Coins and ammo (42638-42672), then the sort button (42771-42796), as vanilla orders them after the containers.
    inventory_coin_row(batch, assets, fonts, text, f, &std::array::from_fn(|n| items[50 + n]), &mut state.coin)?;
    out.drawn.push(STEPS[15].0);
    inventory_ammo_label(batch, fonts, f)?;
    inventory_ammo(batch, assets, fonts, text, f, &std::array::from_fn(|n| items[54 + n]), &mut state.coin)?;
    let sort_in = InventorySortInput {
        mouse: g.mouse,
        mouse_left: g.mouse_left,
        mouse_left_release: release,
        ignore_mouse_interface: g.ignore_mouse_interface,
        pending_actions: g.pending_actions,
        mouse_text: g.mouse_text,
        chest: g.chest,
        npc_shop: g.npc_shop,
    };
    out.sort = inventory_sort_button(batch, assets, &mut state.sort, &sort_in).map_err(ui)?;
    out.mouse_interface |= out.sort.mouse_interface;
    out.drawn.push(STEPS[16].0);
    Ok(out)
}

/// Layer 27's draw as the client calls it: the closed path draws nothing; the open path runs [`draw_inventory`] inside one UI batch
/// with the scale matrix of the screen.
#[allow(clippy::too_many_arguments)]
pub fn draw_layer(
    state: &mut InventoryState,
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    t: &ItemTableInputs,
    pf: &PlayerFacts,
    f: &SlotFrame,
    text: &TextInput,
    g: &InventoryGate,
    ui_scale: f32,
) -> Result<InventoryOut, SlotDrawError> {
    if !g.player_inventory {
        return Ok(InventoryOut::default());
    }
    batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Point, Some(trs_ui::layer_driver::ui_matrix(ui_scale)))?;
    let out = draw_inventory(batch, assets, fonts, state, t, pf, f, text, g)?;
    batch.end()?;
    Ok(out)
}

/// The owner's item table from the snapshot (`snap.items`, `snap.item_owner`); `None` when the table does not match the layout.
pub fn phase_table(snap: &Snapshot) -> Option<ItemTableInputs> {
    item_table(&snap.items, snap.item_owner).ok()
}

/// The record of the carried item, when the table holds one (for the callers that read the page's choice).
pub fn carried_record(t: &ItemTableInputs) -> Option<ItemRecord> {
    (!t.carried.is_air()).then_some(t.carried.item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_in_vanilla_order() {
        let names: Vec<&str> = STEPS.iter().map(|s| s.0).collect();
        let pos = |needle: &str| names.iter().position(|n| n.contains(needle)).unwrap();
        // DrawPVPIcons (41890) < bestiary (41900) < emote (41901) < trash (41902) < grid (41917) < page icons (42041) < equip (42257)
        // < coins (42638) < ammo (42656) < sort (42771).
        assert!(pos("PvP") < pos("bestiary"));
        assert!(pos("bestiary") < pos("emote"));
        assert!(pos("emote") < pos("trash"));
        assert!(pos("trash") < pos("grid"));
        assert!(pos("grid") < pos("page icons"));
        assert!(pos("page icons") < pos("EquipPage 0"));
        assert!(pos("EquipPage 0") < pos("coins"));
        assert!(pos("coins") < pos("ammo"));
        // The ammo row and the sort button are one entry (the sort button follows the ammo row in the same step).
        assert!(names[pos("ammo")].contains("sort"));
    }

    #[test]
    fn drawn_steps_are_the_ones_the_code_draws() {
        let drawn: Vec<&str> = STEPS.iter().filter(|s| s.1 == StepState::Drawn).map(|s| s.0).collect();
        assert_eq!(drawn.len(), 10);
        assert!(STEPS.iter().any(|s| matches!(s.1, StepState::Owed(_))));
    }

    #[test]
    fn chest_or_shop_follows_the_getter() {
        assert!(!chest_or_shop_visible(true, false, -1, 4));
        assert!(!chest_or_shop_visible(false, true, 3, 0));
        assert!(!chest_or_shop_visible(false, false, -1, 0));
        assert!(chest_or_shop_visible(false, false, -1, 2));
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

    #[test]
    fn armour_column_moves_up_only_on_a_short_screen_with_ten_or_more_slots() {
        // num19 = 8 + extra: the shift needs num19 >= 10 (two extra slots) and screenHeight < 950.
        assert_eq!(armour_column_shift(900, 1), 0);
        assert_eq!(armour_column_shift(900, 2), -(56.0f32 * 0.85 * 1.0) as i32);
        assert_eq!(armour_column_shift(900, 2), -47);
        assert_eq!(armour_column_shift(1000, 2), 0);
        assert_eq!(armour_column_shift(900, 0), 0);
    }
}
