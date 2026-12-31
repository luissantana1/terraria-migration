//! Plan 72, 10a.6 item 1: the inventory layer's orchestration (layer 27, `DrawInterface_27_Inventory` -> `DrawInventory`, pristine
//! Main.cs 46635-46664 and 41888-42800). This module composes the draws that exist in `trs_ui`, in vanilla's order.
//!
//! Done (phases 1 and 2):
//! - phase 1: the trash slot, the 10 x 5 grid, the coin row, the ammo row and the sort button;
//! - phase 2: the PvP and team icons, the bestiary and emote buttons (`DrawPVPIcons`, `DrawBestiaryIcon`, `DrawEmoteBubblesButton`),
//!   the page icons (`DrawPageIcons`), and the equipment page content of EquipPage 0 (armour, accessories, dyes) and EquipPage 2
//!   (misc equips and dyes), with the armour's `num20` shift of the extra accessory slots folded into the layout's map push.
//!
//! Not done (owed): the hotbar lock icon, the radial dpad, the advisor card, the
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
use terraria_rs::sim::snapshot::ContainerSection;
use trs_ui::inworld::{
    chest_panel, inventory_ammo, inventory_ammo_label, inventory_coin_row, inventory_grid, inventory_sort_button, inventory_trash,
    shop_panel, ChestLang, ChestPanelOut, ChestUiState, InventorySortInput, InventorySortOut, InventorySortState, ShopPanelOut, TileRef,
};
use trs_ui::reforge_panel::{reforge_panel, ReforgeInput, ReforgeOut, ReforgeState};
use trs_ui::slot::{InvItem, SlotDrawError, SlotFrame};
use trs_ui::textdraw::{TextFonts, TextInput};

use crate::banner_frame::{draw_window, BannerStrings, BannerWindowState, PipsView, WindowIn, WindowOut};
use crate::crafting_frame::{recipe_frame, try_allowing_to_craft, CraftFacts, PersonalFit, RecipeFrame};
use terraria_rs::player::PlayerLocalCommand;
use terraria_rs::player::craft_cmd::CraftWord;
use trs_ui::crafting::{crafting_panel, CraftGate, CraftingPanelInput, CraftingPanelOut, CraftingUiState};
use trs_ui::crafting_pips::{
    draw_recipes_grid, draw_recipes_list, draw_toggle_sprite, pips_gate, ChestToggleIn, CraftingToggles, GridToggleIn, PipsEvent, PipsGateIn,
    PipsInput, PipsOut, PipsState,
};
use trs_ui::textdraw::{measure, FontId};
use crate::container_frame::{chest_name, chest_panel_input, shop_panel_input, ChestFrame, ShopFrame};
use crate::host_link::HostBanners;
use trs_ui::banner_claim::{GridInput, ListInput};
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

/// The title's position (`new Vector2(40f, 0f) + vector`, with `vector` (0, 0) at the screen origin).
pub const TITLE_POS: [f32; 2] = [40.0, 0.0];

/// `Lang.inter[4]` (the title); empty when the table has no entry 4.
pub fn title_text(inter: &[String]) -> &str {
    inter.get(4).map(|s| s.as_str()).unwrap_or("")
}

/// The title's colour: `mouseTextColor` on the three channels and the alpha (Main.cs 41904).
pub fn title_color(mouse_text: u8) -> [u8; 4] {
    [mouse_text, mouse_text, mouse_text, mouse_text]
}

/// The steps of the open path, in vanilla's order (`DrawInventory` line numbers in the names).
pub const STEPS: [(&str, StepState); 24] = [
    ("PvP and team icons (DrawPVPIcons, 41890)", StepState::Drawn),
    ("bestiary button (DrawBestiaryIcon, 41900)", StepState::Drawn),
    ("emote bubbles button (DrawEmoteBubblesButton, 41901)", StepState::Drawn),
    ("trash slot (DrawTrashItemSlot, context 6, 41902)", StepState::Drawn),
    ("title \"Inventory\" (Lang.inter[4], 41904)", StepState::Drawn),
    ("inventory grid, slots 0-49 (41917-41926)", StepState::Drawn),
    ("hotbar lock icon (DrawHotbarLockIcon, 41933)", StepState::Drawn),
    ("radial dpad (ItemSlot.DrawRadialDpad, 41935)", StepState::Owed("gamepad UI: staged last (decision 9, plan 71); no trs_ui draw yet")),
    ("achievement advisor card (41938-41942)", StepState::Owed("missing: the advisor's state and achievement inputs (plan 72 item 3 of 10a.5); achievement_advisor::inventory_card_position exists")),
    ("map icons (mapEnabled, 41944-42033)", StepState::Owed("missing: the map-enabled flag and the map icon textures in the layer; the map block is in the v58 snapshot, the icon draw is not ported (10a.7)")),
    ("page icons (DrawPageIcons, 42041)", StepState::Drawn),
    ("EquipPage 2: misc equips and dyes (42059-42177)", StepState::Drawn),
    ("EquipPage 2: buff block (42198-42252)", StepState::Owed("missing: the buff text handlers (BuffTextHandlers read owned projectile counts the snapshot does not carry, hud.rs 155) and the meleeBuff table (not ported); the BarPlayer and BarsUi inputs exist (hud_inputs)")),
    ("EquipPage 1: housing (DrawNPCHousesInUI, 42259)", StepState::Drawn),
    ("EquipPage 0: armour, accessories, dyes (42257-42411)", StepState::Drawn),
    ("reforge button (reforge_panel, 42529-42547; closed while InReforgeMenu is the caller value)", StepState::Drawn),
    ("coins label and slots 50-53 (42638-42655)", StepState::Drawn),
    ("ammo label and slots 54-57 (42656-42672)", StepState::Drawn),
    ("shop panel: grid, savings, npcShop 0 gate (42674-42711)", StepState::Drawn),
    ("chest panel, ChestUI.Draw (42712)", StepState::Drawn),
    ("quick stack to chests button (42745-42760)", StepState::Drawn),
    ("sort button (42771-42796)", StepState::Drawn),
    ("crafting window, reforge window, guide slot (42463-42635)", StepState::Owed("drawn: the crafting window (visible is the caller's, 10a.11), the reforge text, savings and slot 5, the guide slot 7 with its air and requirement lines; owed: the guide name line (Lang.inter[21] + the item name: no item-name source in the layer facts, 10a.7), the slot clicks (ItemSlot.Handle for 5 and 7, 10a.7), the savings totals are read from the side block (every tick)")),
    ("banner claim window: list, toggle and grid (42594-42635, BannerClaimingUI.cs 89-174, 245-302, 330-510)", StepState::Drawn),
];

/// The client-kept state of the layer: the coin slots (`CoinSlot`, decision 53), the sort button's and the PvP and menu buttons'
/// hover flags, and the equipment page (`Main.EquipPage`, `EquipPageSelected`).
#[derive(Default)]
pub struct InventoryState {
    pub coin: CoinSlotState,
    /// The glow of the item just crafted (`CraftingEffects`).
    pub crafting_glow: trs_ui::crafting_glow::CraftingGlow,
    pub sort: InventorySortState,
    /// The quick stack button's state (`allChestStackHover`, the stack mode; the mode's save is the caller's, plan 72 owed).
    pub stack_to_chests: trs_ui::stack_to_chests::StackToChestsState,
    /// The chest panel's client state (the button scales and hovers, the scroll row, the rename field: decisions 59 and 64).
    pub chest: ChestUiState,
    pub pvp: PvpIconsState,
    pub menu: MenuButtonsState,
    /// `EquipPage`: 0 armour, 1 housing, 2 misc equips, 3 the buffs' page of the icons.
    pub equip_page: i32,
    /// `EquipPageSelected`.
    pub equip_page_selected: i32,
    /// The reforge button's state across frames (`reforgeScale`, `mouseReforge`, `reforgeCooldown`).
    pub reforge: ReforgeState,
    pub loadouts: trs_ui::loadout_buttons::LoadoutButtonsState,
    /// `hotbarLockMouseOver`.
    pub lock_over: bool,
    /// `NewCraftingUI.Visible` (plan 72, 10a.6 item 4; the client-kept value approved 2026-12-18): false until the crafting window can open
    /// (input, 10a.11). The gate reads it as `crafting_visible`.
    pub crafting_visible: bool,
    /// The banner window's state (`BannerClaimingUI`: the focus, the eased offset, the stack limiter, the grid's scroll).
    pub banner: BannerWindowState,
    /// `Main.PipsCurrentPage` (banners), `PipsUseGrid` and `PipsFastScroll` (shared with the crafting pips).
    pub pips: PipsView,
    /// `Main.craftingAlpha` (starts at 1) and `Main.craftingHide` as the last frame left it (the hovers set it; the fade reads it).
    pub crafting_alpha: f32,
    pub crafting_hide: bool,
    /// The pip list's state (`focusRecipe`, `recStart`, the ease offsets; decision 73) and the toggles (`CraftFromNearbyChests`;
    /// `PipsUseGrid` is `pips.use_grid`, synced around the pip draws).
    pub crafting_pips: PipsState,
    pub toggles: CraftingToggles,
    /// The crafting window's selection and scroll (`NewCraftingUI`, decision 73).
    pub crafting_ui: CraftingUiState,
    /// The window's panel, search box and categories, and `GridToggleMouseOverCrafting` and the chest toggle's.
    pub crafting_window: crate::crafting_window::CraftingWindow,
    pub toggle_over: [bool; 2],
    /// The keyboard alone: its key for the crafting window was pressed (`draw_inventory` opens or closes it).
    pub ask_crafting: bool,
    /// The station whose recipes alone are shown (`NewCraftingUI._filter`, `CraftingUI._lastFilter`), and what the window is called then.
    pub station: Option<(crate::station::Station, String)>,
    /// `NewCraftingUI._openedWithoutFilter`.
    opened_without_station: bool,
    /// `Main.InGuideCraftMenu` of the last frame: the crafting window goes with it.
    in_guide: bool,
    /// The type of the item in his slot then (0: none; `None`: not in his menu). Another one empties the window's grid.
    guide_item: Option<i32>,
    /// `player.chest` of the last frame ([`InventoryState::follow_chest`]).
    last_chest: Option<i32>,
}

impl InventoryState {
    /// The layer's state at the start of a session (`craftingAlpha` is 1 in vanilla, the other fields are 0 or false).
    pub fn new() -> Self {
        Self { crafting_alpha: 1.0, ..Self::default() }
    }

    /// `NewCraftingUI.Close`.
    pub fn close_crafting(&mut self) {
        if std::mem::take(&mut self.crafting_visible) {
            self.crafting_window.close();
            self.pips.fast_scroll = true;
            self.station = None;
        }
    }

    /// `NewCraftingUI.Open`: on the recipe the list was on.
    fn open_crafting(&mut self) {
        self.crafting_visible = true;
        self.pips.page_banners = false;
        self.crafting_pips.hold.prevent = true;
        self.crafting_ui.reset();
        self.crafting_ui.selected = self.crafting_pips.recipe;
        self.crafting_window.open();
        self.opened_without_station = self.station.is_none();
    }

    /// `OpenCloseFilter` of the two kinds of crafting window, for a station that was used; `title` is what the window is called for it. Gives the
    /// sounds, and whether the inventory closes with it.
    pub fn use_station(&mut self, s: crate::station::Station, title: String, classic: bool) -> (Option<i32>, bool) {
        if classic {
            // The game opened the inventory for it already; a grid is up only when the inventory was open before.
            let open = self.pips.use_grid && !self.pips.page_banners;
            self.pips.use_grid = !open;
            self.pips.page_banners = false;
            self.station = (!open).then_some((s, title));
            return (Some(if open { 11 } else { 10 }), open);
        }
        let same = self.station.as_ref().is_some_and(|(now, _)| now.same(&s));
        if !self.crafting_visible {
            self.station = Some((s, title));
            self.open_crafting();
            return (Some(10), false);
        }
        if same && !self.opened_without_station {
            self.close_crafting();
            return (Some(11), false);
        }
        self.station = (!same).then_some((s, title));
        self.crafting_ui.reset();
        (Some(12), false)
    }

    /// `CanRemainOpen` is false: a window closes, the classic grid shows everything again.
    pub fn leave_station(&mut self) -> Option<i32> {
        self.station.take()?;
        let open = self.crafting_visible;
        self.close_crafting();
        open.then_some(11)
    }

    /// Every frame, with the inventory open or not: `Player.OpenChest` closes the crafting grid and the crafting window, which hide a chest's slots.
    pub fn follow_chest(&mut self, chest: i32) {
        if chest != -1 && self.last_chest.is_some_and(|last| last != chest) {
            self.pips.use_grid = false;
            self.close_crafting();
        }
        if self.last_chest != Some(chest) {
            self.coin.chest_replaced();
        }
        self.last_chest = Some(chest);
    }
}

/// `adjY` (`num52`) and `middleY` of the crafting section (Main.cs 42407-42425) from the screen height.
pub fn craft_layout(screen_height: i32) -> (i32, i32) {
    let mut adj = (screen_height - 600) / 2;
    let mut middle = (screen_height as f32 / 600.0 * 250.0) as i32;
    if screen_height < 700 {
        adj = (screen_height - 508) / 2;
        middle = (screen_height as f32 / 600.0 * 200.0) as i32;
    } else if screen_height < 850 {
        middle = (screen_height as f32 / 600.0 * 225.0) as i32;
    }
    (adj, middle)
}

/// One frame of `craftingAlpha` (Main.cs 42429-42441): down by 0.1 (not below 0) when `craftingHide`, else up by 0.025 (not above 1).
pub fn craft_alpha_step(alpha: f32, hide: bool) -> f32 {
    if hide {
        (alpha - 0.1).max(0.0)
    } else {
        (alpha + 0.025).min(1.0)
    }
}

/// The banner window's inputs that the snapshot does not hold: the banner block (`None` until the host sends one) and the strings.
pub struct BannerInputs<'a> {
    pub banners: Option<&'a HostBanners>,
    pub strings: &'a BannerStrings,
}

/// The player's facts that the snapshot holds (the local player's row, the owner's UI flags and difficulty).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerFacts {
    pub scalars: PlayerItemScalars,
    /// `extraAccessory` (v43).
    pub extra_accessory: bool,
    /// `Main.expertMode`, `Main.masterMode` (the world's; a mod or Journey mode can change them while playing).
    pub expert: bool,
    pub master: bool,
    /// `player.hostile` (the owner's UI flags) and `player.team`.
    pub hostile: bool,
    pub team: i32,
    /// The crafting zones `(ZoneSnow, ZoneGraveyard, unlockedBiomeTorches)` (the owner's status and flags).
    pub zones: (bool, bool, bool),
    /// `UsingOrReusingItem` (without `reuseDelay` and `pendingItemReuse`, which the snapshot does not have: the game checks them).
    pub using_item: bool,
}

/// The facts of the local player from the snapshot (`None` when there is no local player row).
pub fn player_facts(snap: &Snapshot) -> Option<PlayerFacts> {
    let (p, row) = local_player(&snap.players, &snap.entities)?;
    let owner = usize::from(snap.item_owner);
    let ui = snap.ui.players.get(owner).copied().unwrap_or_default();
    let (expert, master) = crate::info_inputs::difficulty_flags(&snap.world);
    let hostile = ui.flags & terraria_rs::sim::snapshot::UI_PLAYER_HOSTILE != 0;
    Some(PlayerFacts {
        scalars: scalars(&p),
        extra_accessory: p.extra_accessory != 0,
        expert,
        master,
        hostile,
        team: p.team,
        zones: (
            row.status & terraria_rs::sim::snapshot::SNAP_STATUS_ZONE_SNOW != 0,
            p.zone_graveyard != 0,
            p.unlocked_biome_torches != 0,
        ),
        using_item: p.item_animation > 0 || p.channel != 0,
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

/// Plan 72, 10a.9 round 3 item 1: the inventory grid's hover. Vanilla's grid loop (Main.cs 41918-41932) calls `ItemSlot.Handle`
/// (-> `MouseHover(inv, 0, slot)`, ItemSlot.cs 3176-3268) for the slot whose box holds the mouse. `Main.hoverItemName` is `Item.Name`
/// (the base name, `Lang.GetItemNameValue`, not `AffixName`) with ` (stack)` above 1, and the rarity is -12 for an expert item, as the
/// hotbar's hover. Air writes no name. Returns the (name, rare) of the slot under the mouse, or `None`. Layer 30 (the hotbar) draws
/// after this layer, so its hover replaces this one, as vanilla's later write does.
pub fn grid_hover(inventory: &[SlotInput], mouse: [i32; 2], ignore: bool, base_name: &dyn Fn(i32) -> String) -> Option<(String, i32)> {
    let slot = grid_hover_slot(mouse, ignore)?;
    item_hover(0, slot, &inventory.get(slot)?.item, base_name)
}

/// The slot of the inventory grid under the mouse (the loop of [`grid_hover`], first hit), for the hover item (`Main.HoverItem`).
pub fn grid_hover_slot(mouse: [i32; 2], ignore: bool) -> Option<usize> {
    for j in 0..5usize {
        for i in 0..10usize {
            let slot = i + j * 10;
            let pos = [(20.0f32 + (i * 56) as f32 * 0.85) as i32, (20.0f32 + (j * 56) as f32 * 0.85) as i32];
            if slot_box_hit(mouse, pos, [52, 52], 0.85, ignore) {
                return Some(slot);
            }
        }
    }
    None
}

/// The mode for the keyboard alone: a bright frame around a button of the chest (a slot is filled instead, `SlotFrame::lit`), the shade over the other side, and the word beside the title while there is one.
fn draw_highlight(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, h: &crate::keyboard_mode::Highlight, button: Option<f32>, worn: &[trs_ui::equip::EquipSlotPos], tab: [f32; 2], categories: &[[f32; 2]]) -> Result<(), trs_render::ui::UiError> {
    const DARK: [u8; 4] = [20, 16, 0, 255];
    const BRIGHT: [u8; 4] = [255, 231, 69, 255];
    let px = assets.get("Images/MagicPixel");
    use crate::keyboard_mode::{place, Darker};
    let mut shade = |[x, y]: [f32; 2], side: f32| batch.draw_at(px.id, px.size, Some([0, 0, 1, 1]), [x, y], [0, 0, 0, 120], 0.0, [0.0; 2], [side, side], 0, 0.0);
    match h.darker {
        Some(Darker::Bag) => (0..58).map(place).try_for_each(|(at, side)| shade(at, side))?,
        Some(Darker::Chest(n)) => (0..n as i32).try_for_each(|n| shade(trs_ui::inworld::chest_slot_origin(n % 10, n / 10, 258).map(|v| v as f32), 52.0 * trs_ui::inworld::CHEST_SCALE))?,
        None => {}
    }
    let ([x, y], size) = if h.cell { (h.at, [h.side; 2]) } else { ([h.at[0] - 5.0, h.at[1]], [button.unwrap_or(0.0) + 10.0, h.side]) };
    // `out` pixels around the slot, `thick` wide, inwards.
    let mut frame = |out: f32, thick: f32, colour| -> Result<(), trs_render::ui::UiError> {
        let (a, b, [wide, high]) = (x - out, y - out, size.map(|v| v + 2.0 * out));
        for (at, size) in [([a, b], [wide, thick]), ([a, b + high - thick], [wide, thick]), ([a, b], [thick, high]), ([a + wide - thick, b], [thick, high])] {
            batch.draw_at(px.id, px.size, Some([0, 0, 1, 1]), at, colour, 0.0, [0.0; 2], size, 0, 0.0)?;
        }
        Ok(())
    };
    if button.is_some() || h.cell {
        frame(3.0, 5.0, DARK)?;
        frame(2.0, 3.0, BRIGHT)?;
    }
    if let Some(l) = h.labels {
        draw_labels(batch, px, fonts, l, worn, tab, categories)?;
    }
    let word: Vec<u16> = h.word.encode_utf16().collect();
    trs_ui::textdraw::draw_string(batch, fonts, trs_ui::textdraw::FontId::MouseText, &word, [400.0, TITLE_POS[1]], BRIGHT, [0.0, 0.0], [1.0, 1.0])
}

/// The one or two letters of each place, in its corner. `row`: the first of two was chosen, and only those that go on show.
pub fn draw_places(batch: &mut UiBatch, px: trs_ui::draw::Tex, fonts: &TextFonts, names: &[&str], corners: &[[f32; 2]], row: Option<usize>) -> Result<(), trs_render::ui::UiError> {
    for (n, [x, y]) in corners.iter().enumerate() {
        let (first, second) = crate::keyboard_mode::grid_hint(n, corners.len(), names.len());
        if row.is_some_and(|r| r != first) {
            continue;
        }
        let [x, y] = [x + 9.0, y + 10.0];
        draw_label(batch, px, fonts, [x, y], names[first], if row.is_none() { [255, 231, 69, 255] } else { [120, 120, 120, 255] })?;
        if let Some(second) = second {
            draw_label(batch, px, fonts, [x + 18.0, y], names[second], [255, 231, 69, 255])?;
        }
    }
    Ok(())
}

/// The letters of the rows and the numbers of the columns, beside the slots (the hotbar has its numbers already). What is waited for is bright.
fn draw_labels(batch: &mut UiBatch, px: trs_ui::draw::Tex, fonts: &TextFonts, l: crate::keyboard_mode::Labels, worn: &[trs_ui::equip::EquipSlotPos], tab: [f32; 2], categories: &[[f32; 2]]) -> Result<(), trs_render::ui::UiError> {
    use crate::keyboard_mode::{place, ROWS};
    use trs_ui::inworld::{chest_slot_origin, CHEST_SCALE};
    const CHEST_TOP: i32 = 258;
    use crate::keyboard_mode::{grid_cells, CATEGORY_HINTS, CELL, GEAR_HINTS, HOUSE, RECIPE_HINTS, WEAR};
    if l.grid.is_none() {
        draw_label(batch, px, fonts, tab, WEAR, [255, 231, 69, 255])?;
        // The icon of the houses is 48 further left.
        draw_label(batch, px, fonts, [tab[0] - 48.0, tab[1]], HOUSE, [255, 231, 69, 255])?;
    }
    if l.houses {
        return Ok(());
    }
    // On the recipes and on what is worn: each that shows has its one or two letters in the corner. After the first of two only those that go on.
    if l.grid.is_some() || l.gear {
        let names: &[&str] = if l.gear { &GEAR_HINTS } else { &RECIPE_HINTS };
        // The categories over the recipes, not between the two letters of a recipe.
        for (name, [x, y]) in CATEGORY_HINTS.iter().zip(categories).filter(|_| l.grid.is_some() && l.row.is_none()) {
            draw_label(batch, px, fonts, [x + 9.0, y + 10.0], name, [255, 231, 69, 255])?;
        }
        let corners: Vec<[f32; 2]> = match l.grid {
            Some(g) => {
                let ((from, count), wide) = (grid_cells(&g), g.wide.max(1));
                (from..from + count).map(|n| [g.first[0] + (n % wide) as f32 * CELL, g.first[1] + (n / wide) as f32 * CELL]).collect()
            }
            None => worn.iter().map(|w| w.position.map(|v| v as f32)).collect(),
        };
        return draw_places(batch, px, fonts, names, &corners, l.row);
    }
    // The middle of each, its text, and whether it is bright.
    let mut all: Vec<([f32; 2], String, bool)> = Vec::new();
    let letter = |row: usize| (ROWS[row].to_string(), l.row.is_none_or(|r| r == row));
    for row in 1..5 {
        // In the corner of the first slot: at its left are the switches of the building tools.
        let ([x, y], _) = place(row * 10);
        let (text, on) = letter(row);
        all.push(([x + 9.0, y + 10.0], text, on));
    }
    let side = 52.0 * CHEST_SCALE;
    for row in 0..l.chest.div_ceil(10) {
        let [x, y] = chest_slot_origin(0, row as i32, CHEST_TOP).map(|v| v as f32);
        let (text, on) = letter(5 + row);
        all.push(([x + 9.0, y + 10.0], text, on));
    }
    for column in 0..l.chest.min(10) {
        let [x, y] = chest_slot_origin(column as i32, (l.chest.div_ceil(10)) as i32, CHEST_TOP).map(|v| v as f32);
        // Under the last column is the trash: its number stands at the left of it.
        let x = if column == 9 { x - 11.0 } else { x + side / 2.0 };
        all.push(([x, y + 11.0], ((column + 1) % 10).to_string(), l.row.is_some_and(|r| (5..9).contains(&r))));
    }
    // The coins and the ammunition: the letter over the title of the column, the numbers at the right.
    for (row, slot) in [(9, 50), (10, 54)] {
        let ([x, _], side) = place(slot);
        let (text, on) = letter(row);
        all.push(([x + side / 2.0, 72.0], text, on));
    }
    for n in 0..4 {
        let ([x, y], side) = place(54 + n);
        all.push(([x + side + 11.0, y + side / 2.0], (n + 1).to_string(), l.row.is_some_and(|r| (9..11).contains(&r))));
    }
    all.into_iter().try_for_each(|(at, text, on)| draw_label(batch, px, fonts, at, &text, if on { [255, 231, 69, 255] } else { [120, 120, 120, 255] }))
}

/// The keys that do something now, in the middle of the bottom of the screen; on a narrow one in more than one row.
pub fn draw_line(batch: &mut UiBatch, px: trs_ui::draw::Tex, fonts: &TextFonts, line: &crate::keyboard_mode::Line, [width, height]: [i32; 2]) -> Result<(), trs_render::ui::UiError> {
    use trs_ui::textdraw::{draw_string, measure, FontId};
    const SCALE: f32 = 0.8;
    const HIGH: f32 = 22.0;
    let part = |s: &str| {
        let units: Vec<u16> = s.encode_utf16().collect();
        let wide = measure(fonts, FontId::MouseText, &units)[0] * SCALE;
        (units, wide)
    };
    let mut rows: Vec<(Vec<_>, f32)> = vec![(Vec::new(), 0.0)];
    for (key, what) in line.iter().filter(|l| !l.0.is_empty()) {
        let (key, what) = (part(key), part(what));
        // 5 between a key and its text, 16 to the next key.
        let wide = key.1 + what.1 + 21.0;
        if rows.last().is_some_and(|r| !r.0.is_empty() && r.1 + wide > width as f32 - 20.0) {
            rows.push((Vec::new(), 0.0));
        }
        if let Some(row) = rows.last_mut() {
            row.0.push((key, what));
            row.1 += wide;
        }
    }
    rows.retain(|r| !r.0.is_empty());
    let top = height as f32 - 2.0 - HIGH * rows.len() as f32;
    for (n, (keys, wide)) in rows.into_iter().enumerate() {
        let (mut x, y) = (((width as f32 - wide) / 2.0).trunc() + 8.0, top + n as f32 * HIGH);
        batch.draw_at(px.id, px.size, Some([0, 0, 1, 1]), [x - 8.0, y], [20, 16, 0, 200], 0.0, [0.0; 2], [wide, HIGH], 0, 0.0)?;
        for ((key, key_wide), (what, what_wide)) in keys {
            draw_string(batch, fonts, FontId::MouseText, &key, [x, y + 2.0], [255, 231, 69, 255], [0.0; 2], [SCALE; 2])?;
            draw_string(batch, fonts, FontId::MouseText, &what, [x + key_wide + 5.0, y + 2.0], [255; 4], [0.0; 2], [SCALE; 2])?;
            x += key_wide + what_wide + 21.0;
        }
    }
    Ok(())
}

/// A key in its dark box, around the point `at`.
pub fn draw_label(batch: &mut UiBatch, px: trs_ui::draw::Tex, fonts: &TextFonts, [x, y]: [f32; 2], text: &str, colour: [u8; 4]) -> Result<(), trs_render::ui::UiError> {
    batch.draw_at(px.id, px.size, Some([0, 0, 1, 1]), [x - 9.0, y - 10.0], [20, 16, 0, 230], 0.0, [0.0; 2], [18.0, 20.0], 0, 0.0)?;
    let units: Vec<u16> = text.encode_utf16().collect();
    trs_ui::textdraw::draw_string(batch, fonts, trs_ui::textdraw::FontId::MouseText, &units, [x - 5.0, y - 9.0], colour, [0.0; 2], [0.8; 2])
}

/// The hover text of an equipment slot (`ItemSlot.MouseHover`, ItemSlot.cs 3176-3268) with the empty-slot names (`Lang.inter`): the
/// item's name (with ` (stack)`), or the slot's fixed name ("Helmet", "Accessory", "Dye", ...). `prior` is null (a fresh frame).
pub fn equip_slot_hover(context: i32, slot: usize, it: &ItemRecord, base_name: &dyn Fn(i32) -> String, inter: &[String]) -> Option<(String, i32)> {
    use trs_ui::slot::SlotHoverName as N;
    fn text(n: &N, base: &dyn Fn(i32) -> String, inter: &[String]) -> String {
        match n {
            N::Inter(i) => inter.get(*i).cloned().unwrap_or_default(),
            N::GameUi(_) => String::new(),
            N::Item { item_type, stack } => {
                let b = base(*item_type);
                if *stack > 1 { format!("{b} ({stack})") } else { b }
            }
            N::Joined(f, rest) => format!("{} {}", inter.get(*f).cloned().unwrap_or_default(), rest.as_ref().map(|r| text(r, base, inter)).unwrap_or_default()),
        }
    }
    let n = trs_ui::slot::slot_hover_name(context, slot as i32, it.type_, it.stack, None)?;
    let rare = if it.type_ > 0 && it.stack > 0 { if it.expert != 0 { -12 } else { it.rare } } else { 0 };
    Some((text(&n, base_name, inter), rare))
}

/// `ItemSlot.MouseHover(inv, context, slot)` for one item (ItemSlot.cs 3176-3268): the item's base name with ` (stack)` above 1 and the
/// rarity (-12 for an expert item). Air writes no name (`None`), as `slot_hover_name` gives it. Used by the inventory grid (context 0),
/// the chest and bank (3, 4, 32) and the shop (15), each with its slot index (plan 72, 10a.9 round 3 item 1).
pub fn item_hover(context: i32, slot: usize, it: &ItemRecord, base_name: &dyn Fn(i32) -> String) -> Option<(String, i32)> {
    let Some(trs_ui::slot::SlotHoverName::Item { item_type, stack }) = trs_ui::slot::slot_hover_name(context, slot as i32, it.type_, it.stack, None) else {
        return None;
    };
    let mut name = base_name(item_type);
    if stack > 1 {
        name = format!("{name} ({stack})");
    }
    let rare = if it.expert != 0 { -12 } else { it.rare };
    Some((name, rare))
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
    /// The mode for the keyboard alone (`keyboard_mode`): the highlight, and the word over the bag.
    pub highlight: Option<crate::keyboard_mode::Highlight>,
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
    /// `NewCraftingUI.Visible` (the client-kept value in [`InventoryState`]; the gate's copy is the caller's).
    pub crafting_visible: bool,
    /// `InGuideCraftMenu` (caller until the guide menu is ported, 8d6d).
    pub in_guide_craft_menu: bool,
    /// `LocalPlayer.tileEntityAnchor.InUse` (caller).
    pub tile_entity_in_use: bool,
    /// `CreativeMenu.Enabled && !CreativeMenu.Blocked` (`flag9`, caller), and `LocalPlayer.creativeInterface` (caller).
    pub creative_menu_open: bool,
    pub creative_interface: bool,
    /// `Main.mouseRight`, `mouseRightRelease`, `Main.stackSplit`, `Main.superFastStack` (caller).
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    pub stack_split: i32,
    pub super_fast_stack: i32,
    /// `PlayerInput.SettingsForUI.HighlightThingsForMouse` (caller).
    pub highlight_for_mouse: bool,
    /// `Main.GlobalTimeWrappedHourly` (the notification icon's clock, caller).
    pub time_hourly: f32,
    /// `TextureAssets.CraftUpButton` width and height (the arrows' hit boxes).
    pub button_size: [i32; 2],
    /// `Main.UIScale` (the crafting window's layout root; caller).
    pub ui_scale: f32,
    /// `reforgeItem` (the reforge slot's record, `reforge_frame::reforge_item`).
    pub reforge_item: terraria_rs::item_record::ItemRecord,
    /// `guideItem` (the guide slot's record, `reforge_frame::guide_item`).
    pub guide_item: terraria_rs::item_record::ItemRecord,
    /// `guideItem.IsAir` (the craft click's gate; caller until the guide item is in the frame).
    pub guide_air: bool,
    /// `Player.Settings.CraftingGridControl == Classic` (caller: the setting is managed).
    pub classic_grid_control: bool,
    /// `PlayerInput.Triggers.Current.Shift`-style `ShiftInUse` (caller).
    pub shift_in_use: bool,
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
    /// `hbLocked`, ten or more builder icons (`pushSideToolsUp`), `statDefense`, `Main.Difficulty`, the disco colour.
    pub hb_locked: bool,
    pub tools_up: bool,
    pub defense: i32,
    pub difficulty: f32,
    /// `LocalPlayer.difficulty == 3`: a Journey character.
    pub creative_player: bool,
    pub disco: [u8; 3],
    pub loadout_change_time: f64,
    /// `Main.FlashyEffectsInterface` (vanilla default true; the option is read at 10a.12).
    pub flashy: bool,
    /// `CaptureModeDisabled` (Main.cs 294): caller.
    pub capture_mode_disabled: bool,
    /// `Main.invBottom` (the containers' row; 210 at the start, 258 at Main.cs 6753: caller).
    pub inv_bottom: i32,
    /// `Main.OurFavoriteColor` (the hovered button's colour; caller).
    pub our_favorite_colour: [u8; 4],
    /// The reforge window's input for this frame (`reforge_frame::reforge_input`: the v60 reforge row, the caller's gate).
    pub reforge: ReforgeInput,
}

/// The open container's inputs (`player.chest`'s section and the loaded strings). `None` in [`draw_inventory`] skips the chest, the
/// bank and the shop panels (the client has no loaded `Localization` yet, or no container section).
pub struct ContainerInputs<'a> {
    /// Of a mod's chest: what it is called without a name of its own.
    pub title: Option<&'a str>,
    /// The snapshot's container section (rows, kind, the bank totals, the open chest's scalars).
    pub section: &'a ContainerSection,
    /// The loaded legacy strings (`container_frame::chest_lang`).
    pub lang: &'a ChestLang,
    /// The open chest's tile, for the default name (caller: the world read at `chestX`, `chestY`; a stand-in until it is read).
    pub tile: TileRef,
    /// `ItemSlot.Draw`'s shop buy stack-split clock (`Main.stackSplit`, client-kept, decision 36).
    pub stack_split: i32,
    /// `mouseRight` (the shop's right click).
    pub mouse_right: bool,
}

/// What the open path reports: the mouse interface, the sort button's writes, and the page and button outputs for the router.
#[derive(Clone, Debug, Default)]
pub struct InventoryOut {
    /// The steps drawn, in order.
    pub drawn: Vec<&'static str>,
    pub mouse_interface: bool,
    /// The PvP and team icons' clicks, hover and sound.
    pub pvp: Option<trs_ui::inventory_icons::PvpIconsOut>,
    /// `Player.GetAmountOfExtraAccessorySlotsToShow()` (the Settings button moves with the equipment column).
    pub extra_slots: i32,
    pub sort: InventorySortOut,
    /// The quick stack button's output (its link point 301, the sounds, and the click `quick_stack_all_chests`, sent as kind 26).
    pub quick_stack: Option<trs_ui::stack_to_chests::StackToChestsOut>,
    /// The page icons' output: the new `EquipPageSelected` and `EquipPage` the caller stores in [`InventoryState`].
    pub page: Option<trs_ui::inventory_icons::PageIconsOut>,
    /// The chest panel's and the shop panel's outputs (the clicks the router applies), when they drew.
    pub chest: Option<ChestPanelOut>,
    pub shop: Option<ShopPanelOut>,
    /// The reforge button's output (the kind 12 sender reads its click), when the block ran.
    pub reforge: Option<ReforgeOut>,
    /// The banner window's output (the rows, the toggle, the grid and the events), when the window ran.
    pub banner: Option<WindowOut>,
    /// The banner claim (banner index, amount, `clear_new` on the last copy) for the kind 25 sender (`route_outputs`).
    pub banner_claim: Option<(i32, i32, bool)>,
    /// `Main.craftingHide` as this frame's draws set it (carried to the next frame's fade).
    pub craft_hide: bool,
    /// The kind 11 records of the frame's crafts (the pip list's craft click, the crafting window's click), in the order they were made.
    pub craft_records: Vec<PlayerLocalCommand>,
    /// The pip toggles' events the managed side must perform (the new window's open and close, the grid control, the setting's save).
    pub pips_events: Vec<PipsEvent>,
    /// The crafting window's output when it drew.
    pub crafting: Option<CraftingPanelOut>,
    /// The pip list's hover (plan 72 round 4 item 4): the recipe (book index) under the mouse and, over its ingredient, the ingredient's
    /// position (`PipsOut::hovered_recipe` and `hovered_material`).
    pub pip_hover: Option<(usize, Option<usize>)>,
    /// The equipment slot under the mouse on the equipment page: `(context, slot, the item in it)` (`ItemSlot.MouseHover`, plan 72 round 4).
    pub equip_hover: Option<(i32, usize, ItemRecord)>,
    /// The slots of that page as they were drawn; none on the page of the houses.
    pub equip_slots: Vec<trs_ui::equip::EquipSlotPos>,
    /// Any other slot under the mouse (trash, grid, coins, ammunition, reforge, guide): `(context, slot, the item in it)`.
    pub slot_hover: Option<(i32, usize, ItemRecord)>,
    /// A click on the eye of an accessory, of the pet, the light or the cart: the numbers of command kind 7.
    pub eye: Option<[i32; 2]>,
    /// The hover texts of the eyes, the lock and the defence, and a click on the lock and on a loadout's button.
    pub icon_text: Option<String>,
    /// The same for the icons whose text is known by its language key.
    pub icon_key: Option<&'static str>,
    /// The banner under the mouse: the item and how many can be claimed.
    pub banner_hover: Option<(i32, i32)>,
    /// Why the recipe under the mouse cannot be made: what is missing around the player, or empty when it is materials.
    pub recipe_missing: Option<String>,
    pub lock_clicked: bool,
    pub loadout: Option<i32>,
    /// `inventoryTop` of the housing page (`num20`) when `EquipPage` is 1.
    pub housing_top: Option<i32>,
    /// The bestiary button was clicked this frame (`MenuOpen::Bestiary`): the window opens the bestiary (`bestiary_client`).
    pub open_bestiary: bool,
    /// The emote button was clicked this frame (`MenuOpen::Emotes`): the window opens the emote menu (`emote_client`, 10a.9c).
    pub open_emotes: bool,
    /// The first container row the recipe counts refused (the crafting section did not run this frame).
    pub recipe_error: Option<usize>,
    /// The sounds the frame's draws ask for, in vanilla's order (`SoundEngine.PlaySound` ids; the caller plays them).
    pub sounds: Vec<i32>,
}

/// `Main.player[myPlayer].chest` from the v60 snapshot's open chest index (plan 72, 10a.6 item 1): -1 closed, 0 to 7999 a
/// world chest, -2 to -5 a bank (piggy, safe, forge, void vault). Any other value reads as closed.
pub fn open_chest(ui_chest: i32) -> i32 {
    if (-5..8000).contains(&ui_chest) {
        ui_chest
    } else {
        -1
    }
}

/// The item rows of a container as the draws read them (the record, the colour and the animation flag).
fn container_items(rows: &[terraria_rs::sim::snapshot::ItemRow]) -> Vec<InvItem> {
    crate::container_frame::container_items(rows)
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
    cont: Option<&ContainerInputs>,
    bn: Option<&BannerInputs>,
    cr: Option<&CraftFacts>,
) -> Result<InventoryOut, SlotDrawError> {
    let mut out = InventoryOut::default();
    if !g.player_inventory {
        return Ok(out);
    }
    let pips_use_grid = state.pips.use_grid;
    let items: Vec<InvItem> = inv_items(&t.inventory).into_iter().take(INVENTORY_SLOTS).collect();
    // The equipment frame and tables (pure reads of the table and the facts), and the extra accessory slots they give (the armour
    // column's shift, `GetAmountOfExtraAccessorySlotsToShow` = the demon heart and master mode slots).
    let ef = equip_frame(f, t, pf, g);
    let et = equip_tables(t);
    let extra = demon_heart_shown(&ef, &et) as i32 + master_mode_shown(&ef, &et) as i32;
    out.extra_slots = extra;
    let shift = armour_column_shift(g.screen_height, extra);
    let chest_or_shop = chest_or_shop_visible(g.crafting_visible, pips_use_grid, g.chest, g.npc_shop);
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
    if pvp.click_sound {
        release = false;
    }
    out.pvp = Some(pvp);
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
    if bestiary.hover_text.is_some() {
        out.icon_key = Some("GameUI.Bestiary");
    }
    out.open_bestiary = bestiary.open == Some(trs_ui::inventory_icons::MenuOpen::Bestiary);
    if bestiary.consume_mouse_left_release {
        release = false;
    }
    out.drawn.push(STEPS[1].0);
    let emote = draw_emote_bubbles_button(batch, assets, &mut state.menu, &menu_in(release)).map_err(ui)?;
    out.mouse_interface |= emote.mouse_interface;
    if emote.hover_text.is_some() {
        out.icon_key = Some("GameUI.Emote");
    }
    out.open_emotes = emote.open == Some(trs_ui::inventory_icons::MenuOpen::Emotes);
    if emote.consume_mouse_left_release {
        release = false;
    }
    out.drawn.push(STEPS[2].0);

    // Trash slot (41902), the grid (41917-41926).
    let trash_pos = if chest_or_shop { [453, 426] } else { [448, 258] };
    let trash_scale = if chest_or_shop { 0.755 } else { 0.85 };
    out.mouse_interface |= slot_box_hit(g.mouse, trash_pos, back, trash_scale, g.ignore_mouse_interface);
    if slot_box_hit(g.mouse, trash_pos, back, trash_scale, g.ignore_mouse_interface) {
        out.slot_hover = Some((6, 0, t.trash.item));
    }
    inventory_trash(batch, assets, fonts, text, f, inv_item(&t.trash), [0, 0], chest_or_shop, &mut state.coin)?;
    out.drawn.push(STEPS[3].0);

    // The title (DrawInventory 41904): `Lang.inter[4]` at (40, 0) in MouseText, origin 0, scale 1, colour `mouseTextColor` on all four
    // channels. The text is the loaded legacy `inter` table, which comes with the container inputs (no title without them).
    if let Some(c) = cont {
        let units: Vec<u16> = title_text(&c.lang.inter).encode_utf16().collect();
        trs_ui::textdraw::draw_string(batch, fonts, trs_ui::textdraw::FontId::MouseText, &units, TITLE_POS, title_color(g.mouse_text_colour), [0.0, 0.0], [1.0, 1.0]).map_err(ui)?;
        out.drawn.push(STEPS[4].0);
    }

    out.mouse_interface |= grid_box_hit(g.mouse, g.ignore_mouse_interface);
    for j in 0..5 {
        for i in 0..10 {
            let pos = [(20.0f32 + (i * 56) as f32 * 0.85) as i32, (20.0f32 + (j * 56) as f32 * 0.85) as i32];
            out.mouse_interface |= slot_box_hit(g.mouse, pos, back, 0.85, g.ignore_mouse_interface);
        }
    }
    if let Some(slot) = grid_hover_slot(g.mouse, g.ignore_mouse_interface) {
        out.slot_hover = t.inventory.get(slot).map(|s| (0, slot, s.item));
    }
    inventory_grid(batch, assets, fonts, text, f, &items, &mut state.coin, None)?;
    out.drawn.push(STEPS[5].0);

    // `DrawHotbarLockIcon` (43376-43420).
    if !g.using_gamepad {
        let y = if g.tools_up { 0 } else { 21 };
        let tex = assets.get(if g.hb_locked { "Images/Lock_0" } else { "Images/Lock_1" });
        let [w, h] = [tex.size[0] as i32 / 2, tex.size[1] as i32];
        let [mx, my] = g.mouse;
        let over = mx > 0 && (mx as f32) < w as f32 * 0.9 && my > y && (my as f32) < y as f32 + h as f32 * 0.9 && !g.ignore_mouse_interface;
        batch.draw_at(tex.id, tex.size, Some([0, 0, w, h]), [0.0, y as f32], [255; 4], 0.0, [0.0; 2], [0.9; 2], 0, 0.0).map_err(ui)?;
        if over {
            out.mouse_interface = true;
            out.icon_text = cont.and_then(|c| c.lang.inter.get(if g.hb_locked { 6 } else { 5 }).cloned());
            if g.mouse_left && release {
                out.lock_clicked = true;
                out.sounds.push(22);
            }
            batch.draw_at(tex.id, tex.size, Some([w, 0, w, h]), [0.0, y as f32], g.our_favorite_colour, 0.0, [0.0; 2], [0.9; 2], 0, 0.0).map_err(ui)?;
        }
        if over && !state.lock_over {
            out.sounds.push(12);
        }
        state.lock_over = over;
        out.drawn.push(STEPS[6].0);
    }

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
    // Main.cs 43763: the page's name (the camera's when it may not be used).
    let page_word = match page.hovered {
        1 => Some(80),
        2 => Some(79),
        3 => Some(if g.capture_mode_disabled { 115 } else { 81 }),
        _ => None,
    };
    if let (Some(n), Some(c)) = (page_word, cont) {
        out.icon_text = c.lang.inter.get(n).cloned();
    }
    if page.play_sound_10 {
        out.sounds.push(10);
    }
    state.equip_page_selected = page.equip_page_selected;
    state.equip_page = page.equip_page;
    out.drawn.push(STEPS[10].0);
    out.page = Some(page);

    // The equipment page content of this frame's `EquipPage` (42059 for 2, 42257 for 0; 1 is owed).
    let lay = EquipLayout { screen_width: g.screen_width, map_push: g.mh + armour_column_shift(g.screen_height, extra), scale: 0.85 };
    let slots = match state.equip_page {
        2 => Some(trs_ui::equip::equip_page2_slots(lay)),
        0 => Some(trs_ui::equip::equip_page0_slots(&ef, &et, lay)),
        _ => None,
    };
    if let Some(slots) = slots {
        out.equip_hover = slots
            .iter()
            .find(|p| slot_box_hit(g.mouse, p.position, [52, 52], lay.scale, g.ignore_mouse_interface))
            .map(|p| (p.context, p.slot, trs_ui::equip::equip_slot_item(&et, p.context, p.slot).item));
        out.mouse_interface |= out.equip_hover.is_some();
        // The eyes lie over their slots (42105-42160, 42303-42330).
        let tick = assets.get("Images/Inventory_Tick_On").size;
        let eye = slots.iter().filter(|_| t.carried.is_air() && !g.ignore_mouse_interface).find_map(|p| {
            let [x, y] = p.position;
            let (which, hidden) = match p.context {
                10 => ([0, p.slot as i32], ef.hide_visible_accessory[p.slot]),
                19 | 20 => ([1, p.slot as i32], ef.hide_misc[p.slot]),
                18 if ef.unlocked_super_cart => ([2, 0], ef.enabled_super_cart),
                _ => return None,
            };
            let at = [x + 34, y - 2];
            let over = g.mouse[0] >= at[0] && g.mouse[0] < at[0] + tick[0] as i32 && g.mouse[1] >= at[1] && g.mouse[1] < at[1] + tick[1] as i32;
            over.then_some((which, hidden))
        });
        if let Some((which, hidden)) = eye {
            out.mouse_interface = true;
            out.equip_hover = None;
            out.icon_text = cont.and_then(|c| c.lang.inter.get(if hidden { 60 } else { 59 }).cloned()).filter(|_| which[0] != 2);
            if which[0] == 2 {
                out.icon_key = Some(if hidden { "GameUI.SuperCartEnabled" } else { "GameUI.SuperCartDisabled" });
            }
            if g.mouse_left && release {
                out.eye = Some(which);
                out.sounds.push(12);
                release = false;
            }
        }
        out.equip_slots = slots;
    }
    if state.equip_page == 0 {
        let top = 174 + lay.map_push;
        let (demon, master) = (demon_heart_shown(&ef, &et), master_mode_shown(&ef, &et));
        let buttons = trs_ui::loadout_buttons::LoadoutButtonsInput {
            inventory_top: top,
            demon_heart_slot_available: demon,
            master_mode_slot_available: master,
            screen_width: g.screen_width,
            inventory_scale: lay.scale,
            current_loadout: ef.loadout_index,
            mouse: g.mouse,
            ignore_mouse_interface: g.ignore_mouse_interface,
            mouse_text: g.mouse_text,
            mouse_left: g.mouse_left,
            mouse_left_release: release,
        };
        let b = trs_ui::loadout_buttons::draw_loadout_buttons(batch, assets, &mut state.loadouts, &buttons).map_err(ui)?;
        out.mouse_interface |= b.mouse_interface;
        if b.play_tick_sound {
            out.sounds.push(12);
        }
        out.icon_text = b.hover_text.or(out.icon_text.take());
        out.loadout = b.switch_loadout;
        // `DrawDefenseCounter` (43002) beside the last row but `num36` (42262-42269).
        let mut row = 8 + demon as i32 + master as i32 - 1;
        // `_settingsButtonIsPushedToSide`.
        if g.screen_height - 48 <= top + (47.600002f32 * (row + 1) as f32) as i32 {
            row -= 1;
        }
        let y = (top as f32 + (row * 56) as f32 * lay.scale) as i32 + 4;
        let d = trs_ui::inventory_icons::DefenseCounterInput {
            inventory_x: g.screen_width - 92,
            inventory_y: y,
            inventory_scale: lay.scale,
            defense: g.defense,
            master_mode: pf.master,
            expert_mode: pf.expert,
            difficulty: g.difficulty,
            disco: g.disco,
            global_time_wrapped_hourly: g.time_hourly,
            legendary_mode_color: [50, 205, 50, 255],
            mouse: g.mouse,
            ignore_mouse_interface: g.ignore_mouse_interface,
            text_input: *text,
        };
        let d = trs_ui::inventory_icons::draw_defense_counter(batch, assets, &d).map_err(ui)?;
        out.mouse_interface |= d.mouse_interface;
        out.icon_text = d.hover_item_name.or(out.icon_text.take());
    }
    match state.equip_page {
        2 => {
            equip_page2(batch, assets, fonts, &ef, &et, lay, text)?;
            out.drawn.push(STEPS[11].0);
        }
        0 => {
            equip_page0(batch, assets, fonts, &ef, &et, lay, text)?;
            out.drawn.push(STEPS[14].0);
        }
        // Drawn by the caller right after this layer (`town_client::TownClient::draw_page` at `housing_top`).
        1 => {
            out.housing_top = Some(174 + g.mh + shift);
            out.drawn.push(STEPS[13].0);
        }
        _ => {}
    }

    // The crafting fade (Main.cs 42427-42444): last frame's hovers (`craftingHide`) move `craftingAlpha`; the tip colour is
    // `mouseTextColor * craftingAlpha` on four channels, and `craftingHide` is cleared for this frame's hovers.
    state.crafting_alpha = craft_alpha_step(state.crafting_alpha, state.crafting_hide);
    let tip_a = (g.mouse_text_colour as f32 * state.crafting_alpha) as u8;
    let tip = [tip_a; 4];
    let (adj_y, middle_y) = craft_layout(g.screen_height);

    // The reforge window's button (42463-42547): its gate `InReforgeMenu` is the caller's (false until the menu can open, 10a.11),
    // so the panel draws nothing and runs only its close test. The reforge text and the item slot are owed (STEPS).
    let rf = reforge_panel(batch, assets, &mut state.reforge, &g.reforge)?;
    out.mouse_interface |= rf.hovered;
    if rf.hover_sound {
        out.sounds.push(trs_ui::reforge_panel::HOVER_SOUND);
    }
    if let (true, Some(c)) = (rf.hover_text, cr) {
        out.icon_text = c.inter.get(19).cloned().or(out.icon_text.take());
    }
    out.drawn.push(STEPS[15].0);
    out.reforge = Some(rf);
    // The reforge text, the savings line and the item slot (Main.cs 42527-42528, 42559, 42564-42583). The savings and the price text
    // come after the button here (vanilla draws them before it): the three do not overlap, so the pixels are the same.
    if g.reforge.in_menu && !rf.close_menu {
        if let Some(c) = cr {
            let mt = g.mouse_text_colour;
            let label = trs_ui::reforge_panel::reforge_label(c.inter, rf.has_item);
            if rf.has_item {
                // The four bank totals come from the side block every tick (item 3), so the line shows them with no bank or shop open.
                let bank = g.reforge.savings_bank;
                let savings_label = c.inter.get(66).map(String::as_str).unwrap_or("");
                trs_ui::inworld::savings_panel(batch, assets, fonts, savings_label, 180.0, 258.0, bank, true, mt, 255, [0; 3], &mut state.coin)?;
                let price_text = trs_ui::reforge_panel::reforge_savings_text(c.inter, rf.savings, mt);
                let label_w = measure(fonts, FontId::MouseText, &label.encode_utf16().collect::<Vec<u16>>())[0];
                let units: Vec<u16> = price_text.encode_utf16().collect();
                let _ = trs_ui::textdraw::draw_with_shadow(batch, fonts, FontId::MouseText, &units, [100.0 + label_w, 270.0], [255; 4], 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, text).map_err(ui)?;
            }
            let units: Vec<u16> = label.encode_utf16().collect();
            let _ = trs_ui::textdraw::draw_with_shadow(batch, fonts, FontId::MouseText, &units, [100.0, 270.0], [mt; 4], 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, text).map_err(ui)?;
            // `mouseX` in the slot's box (the scaled back texture), with the interface not ignored: the handle owes the click (10a.7).
            let back = assets.get("Images/Inventory_Back");
            let scale = 0.85_f32;
            let (mx, my) = (g.mouse[0], g.mouse[1]);
            let inside = mx >= 50 && (mx as f32) <= 50.0 + back.size[0] as f32 * scale && my >= 270 && (my as f32) <= 270.0 + back.size[1] as f32 * scale && !g.ignore_mouse_interface;
            if inside {
                out.craft_hide = true;
                out.mouse_interface = true;
                out.slot_hover = Some((5, 0, g.reforge_item));
            }
            let d = trs_ui::slot::SlotDraw {
                item: g.reforge_item,
                color: [0; 4],
                context: 5,
                slot: 0,
                position: [50.0, 270.0],
                light: [0; 4],
                scale,
                count: -1,
                animated: false,
                pulse: 0,
                glow: Default::default(),
                link_point_id: -1,
            };
            trs_ui::slot::draw_reforge_slot(batch, assets, fonts, f, &d, &trs_ui::coin::CoinDrawState::default(), text)?;
            out.drawn.push(STEPS[15].0);
        }
    }
    // The guide slot (Main.cs 42587-42592 and `DrawGuideCraftText`, 43079-43096): at (73, 331 + num52), where num52 is `adj_y`.
    let guide_slot = |batch: &mut UiBatch, state: &InventoryState, out: &mut InventoryOut, window: Option<([f32; 2], Option<usize>)>| -> Result<(), SlotDrawError> {
        if let Some(c) = cr {
            let (gx, gy) = window.map_or((73.0_f32, 331.0 + adj_y as f32), |(at, _)| (at[0], at[1] + 58.0));
            // In the window the texts lie beside the slot (`NewCraftingUI.DrawChildren`), the requirements above it.
            let (air_at, needs_at) = if window.is_some() { ([gx + 52.0, gy + 15.0], [gx + 52.0, gy - 22.0]) } else { ([gx + 50.0, gy + 12.0], [gx + 50.0, gy + 24.0]) };
            let mt = g.mouse_text_colour;
            let air = g.guide_item.type_ <= 0 || g.guide_item.stack <= 0;
            if air {
                let units: Vec<u16> = c.inter.get(24).map(String::as_str).unwrap_or("").encode_utf16().collect();
                trs_ui::textdraw::draw_string(batch, fonts, FontId::MouseText, &units, air_at, [mt; 4], [0.0, 0.0], [1.0, 1.0]).map_err(ui)?;
            } else {
                let name_at = if window.is_some() { air_at } else { [gx + 50.0, gy - 2.0] };
                let units: Vec<u16> = format!("{} {}", c.inter.get(21).map_or("", String::as_str), c.guide.1).encode_utf16().collect();
                trs_ui::textdraw::draw_string(batch, fonts, FontId::MouseText, &units, name_at, [mt; 4], [0.0, 0.0], [1.0, 1.0]).map_err(ui)?;
                let focus = state.crafting_pips.focus;
                let n = t.inventory.len().min(INVENTORY_SLOTS);
                let entry = recipe_frame(c, &t.inventory[..n]).ok().and_then(|rf| if let Some((_, shown)) = window { shown } else { rf.available.get(focus).copied() }).and_then(|i| c.book.entries.get(i));
                // The station's name is the map legend's (trs_lang::map_legend, generated from the runtime; a placeholder without it).
                let line = entry.map(|e| crate::crafting_frame::recipe_requirements_text(c.inter, e, window.is_none(), trs_lang::map_legend::built_in(), c.crimson));
                if let Some(text) = line {
                    let units: Vec<u16> = text.encode_utf16().collect();
                    trs_ui::textdraw::draw_string(batch, fonts, FontId::MouseText, &units, needs_at, [mt; 4], [0.0, 0.0], [1.0, 1.0]).map_err(ui)?;
                }
            }
            let back = assets.get("Images/Inventory_Back");
            let scale = if window.is_some() { 1.0 } else { 0.85_f32 };
            let (mx, my) = (g.mouse[0], g.mouse[1]);
            let inside = mx as f32 >= gx && mx as f32 <= gx + back.size[0] as f32 * scale && my as f32 >= gy && my as f32 <= gy + back.size[1] as f32 * scale && !g.ignore_mouse_interface;
            if inside {
                out.craft_hide = true;
                out.mouse_interface = true;
                out.slot_hover = Some((7, 0, g.guide_item));
            }
            let d = trs_ui::slot::SlotDraw {
                item: g.guide_item,
                color: [0; 4],
                context: 7,
                slot: 0,
                position: [gx, gy],
                light: [0; 4],
                scale,
                count: -1,
                animated: crate::hud_inputs::item_animated(g.guide_item.type_),
                pulse: 0,
                glow: Default::default(),
                link_point_id: -1,
            };
            trs_ui::slot::draw_reforge_slot(batch, assets, fonts, f, &d, &trs_ui::coin::CoinDrawState::default(), text)?;
            out.drawn.push(STEPS[15].0);
        }
        Ok(())
    };
    if g.in_guide_craft_menu && !g.crafting_visible {
        guide_slot(batch, state, &mut out, None)?;
    }

    // The crafting section (Main.DrawInventory 42594-42635): with the crafting window visible, `NewCraftingUI.DrawUI` draws; else the
    // pip list (`CraftingUI.DrawRecipesList`) and the pip toggles, in the `else if` that the banner window also sits in (`pips_gate`).
    // The grid (`DrawRecipesGrid`) draws after the banner window, outside that `else if`, as vanilla's `PipsUseGrid && !flag9`.
    let mut rec_frame: Option<RecipeFrame> = None;
    if let Some(c) = cr {
        let n = t.inventory.len().min(INVENTORY_SLOTS);
        match recipe_frame(c, &t.inventory[..n]) {
            Ok(mut rf) => {
                // `NewCraftingUI.GetNumRecipes`: the window is empty until the Guide has an item. With one the station does not count.
                if g.in_guide_craft_menu && g.crafting_visible && c.guide.0 <= 0 {
                    rf.available.clear();
                }
                if let (Some((s, _)), true) = (&state.station, c.guide.0 <= 0) {
                    rf.available.retain(|&r| c.book.entries.get(r).is_some_and(|e| s.accepts(e)));
                }
                rec_frame = Some(rf)
            }
            Err(i) => out.recipe_error = Some(i),
        }
    }
    if let Some(rf) = &rec_frame {
        state.crafting_pips.refocus(&rf.available);
    }
    scroll_lists(state, g, rec_frame.as_ref().map_or(0, |r| r.available.len()), &mut out.sounds);
    let mut release_right = g.mouse_right_release;
    if let (Some(c), Some(rf)) = (cr, rec_frame.as_ref()) {
        let gate = pips_gate(&PipsGateIn {
            new_visible: g.crafting_visible,
            in_reforge_menu: g.reforge.in_menu,
            tile_entity_in_use: g.tile_entity_in_use,
            creative_menu_open: g.creative_menu_open,
            page_recipes: !state.pips.page_banners,
            in_guide_craft_menu: g.in_guide_craft_menu,
            pips_use_grid,
            chest_or_shop_visible: chest_or_shop,
            gamepad: g.using_gamepad,
            num52: adj_y,
        });
        let word = CraftWord {
            stack_split: g.stack_split,
            super_fast_stack: g.super_fast_stack,
            craft_from_nearby: state.toggles.craft_from_chests,
            stack_delay: 0,
            pending: g.pending_actions,
            shift_held: g.shift_in_use,
            quick_craft: false,
        };
        let cr_entries = &c.book.entries;
        let craft_fn = |ty: i32, st: i32| crate::craft_inputs::craft_record(ty, st);
        let result_of = |r: Option<usize>| r.and_then(|r| c.book.entries.get(r)).and_then(|e| crate::craft_inputs::craft_record(e.result.0, e.result.1).ok());
        // `TryAllowingToCraftRecipe` on the carried item.
        let allowed = |r: Option<usize>| result_of(r).is_none_or(|made| try_allowing_to_craft(&t.carried.item, &ItemRecord::default(), &made, false, &mut PersonalFit::none()).allowed);
        let description = c.inter.get(25).map(|s| s.as_str()).unwrap_or("");
        let desc_units: Vec<u16> = description.encode_utf16().collect();
        if g.crafting_visible {
            // NewCraftingUI.DrawUI.
            let description_size = measure(fonts, FontId::MouseText, &desc_units);
            let place = crate::crafting_window::Place { screen: [g.screen_width as f32 * g.ui_scale, g.screen_height as f32 * g.ui_scale], ui_scale: g.ui_scale, description_size, guide: g.in_guide_craft_menu };
            let mouse = g.mouse.map(|v| v as f32);
            let w = state.crafting_window.draw(batch, assets, place, &mut state.crafting_ui, mouse, [g.mouse_left, g.mouse_right], text)?;
            out.sounds.extend(w.sounds);
            out.icon_key = w.tab_key.or(out.icon_key);
            if state.crafting_window.take_changed() {
                state.crafting_ui.reset();
            }
            let window = &state.crafting_window;
            let fits = |r: usize| cr_entries.get(r).is_some_and(|e| window.fits(e.result.0));
            let sel = state.crafting_ui.selected;
            let allowed = allowed(sel);
            let max_one = |r: Option<usize>| result_of(r).is_some_and(|i| i.max_stack == 1);
            let cpi = CraftingPanelInput {
                visible: true,
                mouse: g.mouse,
                mouse_left: g.mouse_left,
                mouse_left_release: release,
                mouse_right: g.mouse_right,
                mouse_right_release: release_right,
                ignore_mouse_interface: g.ignore_mouse_interface,
                screen: place.screen,
                ui_scale: g.ui_scale,
                description_size,
                fits: &fits,
                guide: g.in_guide_craft_menu,
                filter_count: 11,
                scroll_wheel: crate::wheel::delta(),
                inventory_back: f.inventory_back,
                inter: c.inter,
                book: c.book,
                owned: &rf.owned,
                available: &rf.available,
                env: &rf.env,
                record: &craft_fn,
                craft: CraftGate {
                    focus_recipe: sel,
                    guide_air: g.guide_air && crate::crafting_frame::is_air(&g.guide_item),
                    using_or_reusing: pf.using_item,
                    locked_from_crafting: false,
                    prevent: state.crafting_pips.hold.prevent,
                    current: state.crafting_pips.hold.current,
                    current_max_one: max_one(state.crafting_pips.hold.current),
                    stack_split: g.stack_split,
                    hover_override_click: false,
                    allowed_to_craft: allowed,
                },
                slot_points: None,
            };
            let co = crafting_panel(batch, assets, fonts, text, f, &mut state.crafting_ui, &cpi)?;
            out.mouse_interface |= co.mouse_interface;
            let hold = &mut state.crafting_pips.hold;
            if co.select_sound {
                out.sounds.push(12);
                out.pips_events.push(PipsEvent::StackSplit15);
                hold.prevent = true;
            }
            if let Some(c) = co.craft {
                hold.current = Some(c.recipe);
            }
            if co.hovered_craft {
                hold.note(g.mouse_left || g.mouse_right);
            }
            if let Some(rec) = crate::senders::craft_from_out(&co, word) {
                out.craft_records.push(rec);
                if let Some(e) = co.craft.and_then(|c| cr_entries.get(c.recipe)) {
                    state.crafting_glow.on_craft(e.result.0, false);
                }
            }
            // The list goes on where the window was.
            if let Some((i, r)) = state.crafting_ui.selected.and_then(|r| Some((rf.available.iter().position(|a| *a == r)?, r))) {
                (state.crafting_pips.focus, state.crafting_pips.recipe) = (i, Some(r));
            }
            if co.says_missing {
                out.recipe_missing = Some(crate::crafting_frame::missing_text(c.inter, &co.missing, trs_lang::map_legend::built_in(), c.crimson));
            }
            if g.in_guide_craft_menu {
                guide_slot(batch, state, &mut out, Some((co.detail, co.shown)))?;
            }
            out.crafting = Some(co);
        } else if gate.list {
            // The pip list (CraftingUI.DrawRecipesList, the recipes page or the guide menu) with the fast scroll synced.
            state.crafting_pips.fast_scroll = state.pips.fast_scroll;
            let pin = PipsInput {
                mouse: g.mouse,
                mouse_left: g.mouse_left,
                mouse_left_release: release,
                mouse_right: g.mouse_right,
                mouse_right_release: release_right,
                ignore_mouse_interface: g.ignore_mouse_interface,
                creative_interface: g.creative_interface,
                highlight_things_for_mouse: g.highlight_for_mouse,
                inventory_back: f.inventory_back,
                screen: [g.screen_width, g.screen_height],
                inter: c.inter,
                book: c.book,
                available: &rf.available,
                craft: CraftGate { guide_air: g.guide_air && crate::crafting_frame::is_air(&g.guide_item), using_or_reusing: pf.using_item, stack_split: g.stack_split, allowed_to_craft: allowed(rf.available.get(state.crafting_pips.focus).copied()), ..CraftGate::default() },
                record: &craft_fn,
            };
            if gate.in_pip_crafting {
                let po = draw_recipes_list(batch, assets, fonts, text, f, &mut state.crafting_pips, &pin, adj_y, middle_y, tip)?;
                apply_pips(&po, &mut out, &mut state.pips.page_banners, &mut release, &mut release_right, g, &word);
                if let Some(e) = po.craft_click.and_then(|r| c.book.entries.get(r)) {
                    state.crafting_glow.on_craft(e.result.0, false);
                }
            }
            state.pips.fast_scroll = state.crafting_pips.fast_scroll;
        }
        // In the window they lie over its detail (`DrawChildren`), beside the Journey menu's button.
        let (grid_toggle, chest_toggle) = if g.crafting_visible {
            let x = if g.creative_player && !g.in_guide_craft_menu { 82 } else { 42 };
            (Some([x, 285]), (!g.in_guide_craft_menu).then_some([x + 40, 285]))
        } else {
            (gate.grid_toggle, gate.chest_toggle)
        };
        // The pip toggles (CraftingUI.DrawGridToggle 11001, DrawCraftFromNearbyChestsToggle 11003): present only with the block.
        let mut over = [false; 2];
        if let Some(pos) = grid_toggle {
            let mut tg = state.toggles;
            tg.pips_use_grid = state.pips.use_grid;
            let (frame, po) = tg.grid_toggle(&GridToggleIn {
                point_id: 11001,
                mouse: g.mouse,
                pos,
                ignore_mouse_interface: g.ignore_mouse_interface,
                page_recipes: !state.pips.page_banners,
                new_visible: g.crafting_visible,
                classic: g.classic_grid_control,
                mouse_left: g.mouse_left,
                left_release: release,
                mouse_right: g.mouse_right,
                right_release: release_right,
            });
            if !state.pips.page_banners {
                trs_ui::crafting_pips::draw_selected_indicator(batch, assets, pos)?;
            }
            draw_toggle_sprite(batch, assets, "Images/UI/Craft_Toggle", pos, frame)?;
            over[0] = po.hover_key.is_some();
            apply_pips(&po, &mut out, &mut state.pips.page_banners, &mut release, &mut release_right, g, &word);
            state.toggles = tg;
            state.pips.use_grid = tg.pips_use_grid;
        }
        if let Some(pos) = chest_toggle {
            let mut tg = state.toggles;
            let (frame, po) = tg.chest_toggle(&ChestToggleIn { point_id: 11003, mouse: g.mouse, pos, ignore_mouse_interface: g.ignore_mouse_interface, mouse_left: g.mouse_left, left_release: release });
            draw_toggle_sprite(batch, assets, "Images/UI/ChestCraft", pos, frame)?;
            over[1] = po.hover_key.is_some();
            if po.events.contains(&PipsEvent::CraftFromChestsChanged) {
                state.crafting_ui.reset();
            }
            apply_pips(&po, &mut out, &mut state.pips.page_banners, &mut release, &mut release_right, g, &word);
            state.toggles = tg;
        }
        // `DoStatefulTickSound`.
        for (was, now) in state.toggle_over.iter_mut().zip(over) {
            if now && !*was {
                out.sounds.push(12);
            }
            *was = now;
        }
    }

    // The banner window (Main.DrawInventory 42594-42635): the list (when the banners page is up), the grid toggle and the grid. The
    // gates are the caller's: the block is skipped while the crafting window, the reforge menu, a tile entity or the creative menu
    // is up (vanilla's `else if`); the grid draws while the creative menu is closed (`!flag9`).
    if let Some(b) = bn {
        let back = g.back_size;
        let back_a = f.inventory_back[3];
        let li = ListInput {
            mouse_x: g.mouse[0],
            mouse_y: g.mouse[1],
            mouse_left: g.mouse_left,
            mouse_right: g.mouse_right,
            mouse_left_release: release,
            mouse_right_release: release_right,
            creative_interface: g.creative_interface,
            ignore_mouse_interface: g.ignore_mouse_interface,
            mouse_item_air: t.carried.is_air(),
            mouse_item_type: t.carried.item.type_,
            stack_split: g.stack_split,
            super_fast_stack: g.super_fast_stack,
            fast_scroll: false,
            back_alpha: back_a,
            back_w: back[0],
            back_h: back[1],
            middle_y,
            adj_y,
            highlight_for_mouse: g.highlight_for_mouse,
        };
        let gi = GridInput {
            mouse_x: g.mouse[0],
            mouse_y: g.mouse[1],
            mouse_left: g.mouse_left,
            mouse_left_release: release,
            ignore_mouse_interface: g.ignore_mouse_interface,
            screen_w: g.screen_width,
            screen_h: g.screen_height,
            back_alpha: back_a,
            back_w: back[0],
            back_h: back[1],
            button_w: g.button_size[0],
            button_h: g.button_size[1],
        };
        let wi = WindowIn {
            banners: b.banners,
            strings: b.strings,
            in_guide_menu: g.in_guide_craft_menu,
            block_allowed: !g.crafting_visible && !g.reforge.in_menu && !g.tile_entity_in_use && !g.creative_menu_open,
            grid_allowed: !g.creative_menu_open,
            list: li,
            grid: gi,
            title_colour: tip,
            time_hourly: g.time_hourly,
            toggle_adj_y: craft_adj_after_gamepad(adj_y, g, chest_or_shop),
        };
        let wo = draw_window(batch, assets, fonts, &mut state.banner, &mut state.pips, &wi, f, text)?;
        out.mouse_interface |= wo.mouse_interface;
        out.craft_hide |= wo.craft_hide;
        if wo.grid.as_ref().is_some_and(|x| x.left_release_used) {
            release = false;
        }
        out.banner_claim = crate::banner_frame::claim_of(&wo.list, b.banners);
        out.drawn.push(STEPS[23].0);
        out.sounds.extend(&wo.sounds);
        out.icon_text = wo.toggle_text.clone().or(out.icon_text.take());
        out.banner_hover = wo.grid_hover.or(wo.list.hover_item.map(|i| (i, 1)));
        out.banner = Some(wo);
    }

    // The crafting grid (`DrawRecipesGrid`, `PipsUseGrid && !flag9` and the recipes page): after the banner window, as vanilla.
    if let (Some(c), Some(rf)) = (cr, rec_frame.as_ref()) {
        let gate = pips_gate(&PipsGateIn {
            new_visible: g.crafting_visible,
            in_reforge_menu: g.reforge.in_menu,
            tile_entity_in_use: g.tile_entity_in_use,
            creative_menu_open: g.creative_menu_open,
            page_recipes: !state.pips.page_banners,
            in_guide_craft_menu: g.in_guide_craft_menu,
            pips_use_grid: state.pips.use_grid,
            chest_or_shop_visible: chest_or_shop,
            gamepad: g.using_gamepad,
            num52: adj_y,
        });
        if gate.grid {
            let word = CraftWord {
                stack_split: g.stack_split,
                super_fast_stack: g.super_fast_stack,
                craft_from_nearby: state.toggles.craft_from_chests,
                stack_delay: 0,
                pending: g.pending_actions,
                shift_held: g.shift_in_use,
                quick_craft: false,
            };
            let craft_fn = |ty: i32, st: i32| crate::craft_inputs::craft_record(ty, st);
            state.crafting_pips.fast_scroll = state.pips.fast_scroll;
            let mut tg = state.toggles;
            tg.pips_use_grid = state.pips.use_grid;
            let pin = PipsInput {
                mouse: g.mouse,
                mouse_left: g.mouse_left,
                mouse_left_release: release,
                mouse_right: g.mouse_right,
                mouse_right_release: release_right,
                ignore_mouse_interface: g.ignore_mouse_interface,
                creative_interface: g.creative_interface,
                highlight_things_for_mouse: g.highlight_for_mouse,
                inventory_back: f.inventory_back,
                screen: [g.screen_width, g.screen_height],
                inter: c.inter,
                book: c.book,
                available: &rf.available,
                // The grid only focuses.
                craft: CraftGate::default(),
                record: &craft_fn,
            };
            let po = draw_recipes_grid(batch, assets, fonts, text, f, &mut state.crafting_pips, &mut tg, &pin)?;
            apply_pips(&po, &mut out, &mut state.pips.page_banners, &mut release, &mut release_right, g, &word);
            state.toggles = tg;
            state.pips.use_grid = tg.pips_use_grid;
            state.pips.fast_scroll = state.crafting_pips.fast_scroll;
        }
    }

    // Coins and ammo (42638-42672).
    for (context, x, first) in [(1, 497, 50usize), (2, 534, 54)] {
        for n in 0..4usize {
            let y = (85.0f32 + (n * 56) as f32 * 0.6 + 20.0) as i32;
            if slot_box_hit(g.mouse, [x, y], back, 0.6, g.ignore_mouse_interface) {
                out.mouse_interface = true;
                out.slot_hover = t.inventory.get(first + n).map(|s| (context, first + n, s.item));
            }
        }
    }
    inventory_coin_row(batch, assets, fonts, text, f, &std::array::from_fn(|n| items[50 + n]), &mut state.coin)?;
    out.drawn.push(STEPS[16].0);
    inventory_ammo_label(batch, fonts, f)?;
    inventory_ammo(batch, assets, fonts, text, f, &std::array::from_fn(|n| items[54 + n]), &mut state.coin)?;
    out.drawn.push(STEPS[17].0);

    // The shop (42674-42711): its panel draws when `npcShop > 0` and the pips are not on the grid; the gate is inside `shop_panel`.
    // The chest (42712, `ChestUI.Draw`): the panel's gate is inside `chest_panel`.
    if let Some(c) = cont {
        let sf = ShopFrame {
            mouse: g.mouse,
            ignore_mouse_interface: g.ignore_mouse_interface,
            mouse_left: g.mouse_left,
            mouse_left_release: release,
            mouse_right: c.mouse_right,
            stack_split: c.stack_split,
            chest: g.chest,
            npc_shop: g.npc_shop,
            pips_use_grid,
            inv_bottom: g.inv_bottom,
            mouse_text_color: g.mouse_text_colour,
            bank_coins: c.section.bank_coins,
        };
        if g.npc_shop > 0 && !pips_use_grid {
            let si = shop_panel_input(&sf);
            let shop_items = container_items(&c.section.rows);
            let so = shop_panel(batch, assets, fonts, text, f, c.lang, &si, &shop_items, &mut state.coin)?;
            out.mouse_interface |= so.mouse_interface;
            out.shop = Some(so);
            out.drawn.push(STEPS[18].0);
        }
        if g.chest != -1 {
            let mut name = chest_name(c.section.scalars.as_ref());
            if let (true, Some(t)) = (name.is_empty(), c.title) {
                name = t.encode_utf16().collect();
            }
            let cf = ChestFrame {
                chest: g.chest,
                mouse: g.mouse,
                ignore_mouse_interface: g.ignore_mouse_interface,
                mouse_left: g.mouse_left,
                mouse_left_release: release,
                hidden_by_ui: g.crafting_visible || pips_use_grid,
                inv_bottom: g.inv_bottom,
                mouse_text_color: g.mouse_text_colour,
                our_favorite_color: g.our_favorite_colour,
                lang: c.lang,
                tile: c.tile,
            };
            // The void vault's pulse bytes (context 32) are not read yet: the pulse section is not in the frame (owed).
            let pulse: Vec<u8> = Vec::new();
            let ci = chest_panel_input(&cf, &name, &pulse);
            let chest_items = container_items(&c.section.rows);
            let co = chest_panel(batch, assets, fonts, text, f, &mut state.chest, &ci, &chest_items, &mut state.coin)?;
            out.mouse_interface |= co.mouse_interface;
            out.chest = Some(co);
            out.drawn.push(STEPS[19].0);
        }
    }
    if let Some(h) = &g.highlight {
        let button = h.button.zip(cont).map(|(id, c)| trs_ui::inworld::chest_button_width(fonts, c.lang, id));
        // In the corner of the icon of the equipment's page (`draw_page_icons`: 80 from the right, 32 over the slots).
        draw_highlight(batch, assets, fonts, h, button, &out.equip_slots, [(g.screen_width - 80) as f32 + 4.0, y_pos as f32 + 4.0], &state.crafting_window.corners).map_err(ui)?;
        // Those of the two buttons beside the bag, in their order: around them there is no room for one each.
        let colour = if h.labels.is_some() { [255, 231, 69, 255] } else { [255; 4] };
        for (n, key) in crate::keyboard_mode::BAG_KEYS.iter().enumerate().filter(|_| h.bag_keys && g.chest == -1 && g.npc_shop == 0) {
            draw_label(batch, assets.get("Images/MagicPixel"), fonts, [577.0 + n as f32 * 21.0, 259.0], key, colour).map_err(ui)?;
        }
        draw_line(batch, assets.get("Images/MagicPixel"), fonts, &h.line, [g.screen_width, g.screen_height]).map_err(ui)?;
        // The letters of the chest's options, right of the text at its largest and of the frame around it.
        for (n, key) in crate::keyboard_mode::OPTIONS.iter().enumerate().take(h.options) {
            let Some(c) = cont else { break };
            let x = 506.0 + trs_ui::inworld::chest_button_width(fonts, c.lang, n) + 20.0;
            let colour = if h.labels.is_some() { [255, 231, 69, 255] } else { [255; 4] };
            draw_label(batch, assets.get("Images/MagicPixel"), fonts, [x, (g.inv_bottom + 40 + n as i32 * 26) as f32], key, colour).map_err(ui)?;
        }
    }

    // The sort button (42771-42796): its gate (chest -1, npcShop 0) is inside `inventory_sort_button`.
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
    // The quick stack to chests button (Main.cs 42745-42760): drawn only with no chest and no shop open (`stack_to_chests`'s gate).
    // Its click (`QuickStackAllChests`) is sent as kind 26 by `route_outputs` (plan 72 10a.6 follow-up).
    let stk_in = trs_ui::stack_to_chests::StackToChestsInput {
        mouse: g.mouse,
        mouse_left: g.mouse_left,
        mouse_left_release: release,
        mouse_right: g.mouse_right,
        mouse_right_release: g.mouse_right_release,
        ignore_mouse_interface: g.ignore_mouse_interface,
        pending_actions: g.pending_actions,
        mouse_text: g.mouse_text,
        chest: g.chest,
        npc_shop: g.npc_shop,
    };
    let so = trs_ui::stack_to_chests::stack_to_chests(batch, assets, &mut state.stack_to_chests, &stk_in).map_err(ui)?;
    out.mouse_interface |= so.mouse_interface;
    out.sounds.extend(so.sounds.iter().map(|&x| x as i32));
    if so.drawn {
        out.drawn.push(STEPS[20].0);
    }
    out.icon_key = so.hover_key.or(out.icon_key);
    out.quick_stack = Some(so);
    out.sort = inventory_sort_button(batch, assets, &mut state.sort, &sort_in).map_err(ui)?;
    out.mouse_interface |= out.sort.mouse_interface;
    if out.sort.hover_text.is_some() {
        out.icon_key = Some("GameUI.SortInventory");
    }
    if out.sort.play_tick_sound {
        out.sounds.push(12);
    }
    out.drawn.push(STEPS[21].0);
    // The craft hovers of this frame carry to the next frame's fade (`craftingHide` is read before the next frame's draws).
    state.crafting_hide = out.craft_hide;
    // The window's `visible` (`NewCraftingUI.Visible`, decision 7): the pip toggles open and close it in the click (`Open`/`Close`,
    // CraftingUI.cs); the next frame's gate reads the new value, as vanilla's next draw does.
    if std::mem::take(&mut state.ask_crafting) {
        out.pips_events.push(PipsEvent::ToggleNewCrafting);
    }
    out.sounds.extend(apply_visible_events(state, &out.pips_events));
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
    cont: Option<&ContainerInputs>,
    bn: Option<&BannerInputs>,
    cr: Option<&CraftFacts>,
    ui_scale: f32,
) -> Result<InventoryOut, SlotDrawError> {
    let f = &SlotFrame { lit: g.highlight.and_then(|h| h.slot), ..*f };
    if std::mem::replace(&mut state.in_guide, g.in_guide_craft_menu) && !g.in_guide_craft_menu {
        state.close_crafting();
    }
    // `NewCraftingUI._resetForGuideItem`.
    let guide = g.in_guide_craft_menu.then(|| cr.map_or(0, |c| c.guide.0));
    if std::mem::replace(&mut state.guide_item, guide) != guide {
        state.crafting_ui.reset();
    }
    if !g.player_inventory {
        // `Player.ToggleInv`: the window goes with the inventory, and so does the grid (`DrawInterface_Resources_Buffs`), which would hide a shop.
        state.close_crafting();
        state.pips.use_grid = false;
        state.station = None;
        return Ok(InventoryOut::default());
    }
    // `RecipeFilter.GetWindowDescription` stands where "Crafting" does.
    let named: Option<Vec<String>> = cr.zip(state.station.as_ref()).map(|(c, (_, title))| c.inter.iter().enumerate().map(|(n, s)| if n == 25 { title.clone() } else { s.clone() }).collect());
    let of_station = cr.map(|c| CraftFacts { inter: named.as_deref().unwrap_or(c.inter), ..*c });
    let cr = of_station.as_ref();
    batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(ui_scale)))?;
    let out = draw_inventory(batch, assets, fonts, state, t, pf, f, text, g, cont, bn, cr)?;
    batch.end()?;
    Ok(out)
}

/// Sends the layer's outputs to the live route (plan 72, 10a.6 item 2): the chest's button (kind 8, `chest_button_from_out`), the
/// shop buy (kind 10), the sort request (kind 9, `inv_sort_record`), and the chest slot's hover (kind 23 through `route_hovered`,
/// with `container = player.chest`). The records wait in the route's queue; the host reads the queue only from 10a.11 on, and the
/// layer is closed until then, so no record is made in the running client.
pub fn route_outputs(out: &InventoryOut, g: &InventoryGate, rows: &[terraria_rs::sim::snapshot::ItemRow], live: &mut crate::route_live::LiveRoute, rf: &crate::route_live::RouteFrame) {
    if let Some(c) = &out.chest {
        if let Some(rec) = crate::senders::chest_button_from_out(c) {
            live.queue.push(rec);
        }
        if let (Some(slot), Some(context)) = (c.hovered_slot, trs_ui::inworld::container_slot_context(g.chest)) {
            if let Some(row) = rows.get(slot) {
                let h = crate::route_live::HoveredSlot { context, slot: slot as i32, item: row.rec, container: g.chest };
                live.route_hovered(g.player_inventory, Some(h), rf);
            }
        }
    }
    if let Some(s) = &out.shop {
        if let Some(rec) = crate::senders::shop_buy_from_out(s, &live.stack_split, rf.cursor_override) {
            live.queue.push(rec);
            live.stack_split.refresh_cooldown();
        }
    }
    if out.sort.sort_request {
        live.queue.push(crate::senders::inv_sort_record(g.pending_actions));
    }
    if let Some(r) = &out.reforge {
        if let Some(rec) = crate::senders::reforge_from_out(r) {
            live.queue.push(rec);
        }
    }
    if let Some(i) = out.banner.as_ref().and_then(|w| w.hover_clear_send) {
        // The hover clear first (vanilla clears on the hover before the click), as kind 25 with amount 0 and clear_new.
        crate::click_router::route_banner_claim(i, 0, true, &mut live.queue);
    }
    if let Some((index, amount, clear_new)) = out.banner_claim {
        crate::click_router::route_banner_claim(index, amount, clear_new, &mut live.queue);
        live.stack_split.refresh_cooldown();
    }
    if out.quick_stack.as_ref().is_some_and(|s| s.quick_stack_all_chests) {
        // The quick stack click (Main.cs 42741): kind 26; the click sound is the stack_to_chests output's.
        crate::click_router::route_quick_stack(&mut live.queue);
    }
    if out.pips_events.contains(&PipsEvent::StackSplit15) {
        live.stack_split.stack_split = 15;
    }
    for rec in &out.craft_records {
        live.queue.push(*rec);
        live.stack_split.refresh_cooldown();
    }
}

/// The toggle's `adjY` after the gamepad shift (`num52 -= 132` in the pip block only, Main.cs 42600-42601): the banner toggle reads it.
pub fn craft_adj_after_gamepad(adj_y: i32, g: &InventoryGate, chest_or_shop: bool) -> i32 {
    if !g.in_guide_craft_menu && !chest_or_shop && g.using_gamepad {
        adj_y - 132
    } else {
        adj_y
    }
}

/// The window's `visible`: `ToggleNewCrafting` flips it and `CloseNewCrafting` clears it (the other events leave it alone).
/// Gives the sounds of the window opening (10) and closing (11).
pub fn apply_visible_events(state: &mut InventoryState, events: &[trs_ui::crafting_pips::PipsEvent]) -> Vec<i32> {
    let mut sounds = Vec::new();
    for ev in events {
        match ev {
            trs_ui::crafting_pips::PipsEvent::CloseNewCrafting => state.close_crafting(),
            trs_ui::crafting_pips::PipsEvent::ToggleNewCrafting if state.crafting_visible => {
                state.close_crafting();
                sounds.push(11);
            }
            trs_ui::crafting_pips::PipsEvent::ToggleNewCrafting => {
                state.open_crafting();
                sounds.push(10);
            }
            _ => {}
        }
    }
    sounds
}

/// `Main.DoScrollingInInventory`: the wheel over the crafting grid, over a chest with more rows than it shows, else the crafting list.
fn scroll_lists(state: &mut InventoryState, g: &InventoryGate, recipes: usize, sounds: &mut Vec<i32>) {
    let mut notches = crate::wheel::notches();
    if notches == 0 {
        return;
    }
    let over = |r: [i32; 4]| (r[0]..r[0] + r[2]).contains(&g.mouse[0]) && (r[1]..r[1] + r[3]).contains(&g.mouse[1]);
    let banners = state.pips.page_banners;
    if state.pips.use_grid {
        let (w, h) = ((g.screen_width - 310 - 280) / 42, (g.screen_height - 340 - 20) / 42);
        if over([310, 340, w * 42, h * 42]) {
            let mut out = PipsOut::default();
            while notches != 0 {
                if banners {
                    state.banner.grid.start -= notches * w;
                    if notches > 0 {
                        sounds.push(12);
                    }
                } else {
                    state.crafting_pips.scroll_grid(notches, w, recipes as i32, &mut out);
                }
                notches -= notches.signum();
            }
            sounds.extend(out.events.iter().filter(|e| matches!(e, PipsEvent::Sound12)).map(|_| 12));
        }
    }
    let rows = state.chest.last_highest_row;
    if g.chest != -1 && rows > 0 && over([73, g.inv_bottom, 422, 169]) {
        while notches != 0 {
            let before = state.chest.starting_row;
            state.chest.starting_row = (before - notches.signum()).clamp(0, rows);
            if before != state.chest.starting_row {
                sounds.push(12);
            }
            notches -= notches.signum();
        }
        return;
    }
    if !g.crafting_visible {
        if banners {
            state.banner.list.focus += notches;
        } else {
            state.crafting_pips.scroll_focus(notches, recipes);
        }
    }
}

/// The pip draw's and the pip toggles' outputs (the sounds, the page, the release clears, the craft click, the events).
#[allow(clippy::too_many_arguments)]
fn apply_pips(po: &PipsOut, out: &mut InventoryOut, page_banners: &mut bool, release: &mut bool, release_right: &mut bool, g: &InventoryGate, word: &CraftWord) {
    if po.mouse_interface {
        out.mouse_interface = true;
    }
    if po.craft_hide {
        out.craft_hide = true;
    }
    out.icon_key = po.hover_key.or(out.icon_key);
    if let Some(r) = po.hovered_recipe {
        out.pip_hover = Some((r, po.hovered_material));
    }
    if po.left_release_used {
        *release = false;
    }
    if po.right_release_used {
        *release_right = false;
    }
    for ev in &po.events {
        match ev {
            PipsEvent::Sound12 => out.sounds.push(12),
            PipsEvent::ChangePipsPage => *page_banners = false,
            other => out.pips_events.push(other.clone()),
        }
    }
    if let Some(recipe) = po.craft_click {
        let button = if g.mouse_left { 0 } else { 1 };
        out.craft_records.push(crate::senders::craft_record(recipe as i32, button, *word));
    }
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
    fn an_empty_equip_slot_reads_its_fixed_name() {
        let inter: Vec<String> = (0..100).map(|i| format!("i{i}")).collect();
        let base = |t: i32| format!("item{t}");
        let air = ItemRecord::default();
        // Context 8 slot 0 is Lang.inter[12]; context 12 (dye) is 57; context 11 slot 13 is inter[11] + " " + inter[9].
        assert_eq!(equip_slot_hover(8, 0, &air, &base, &inter), Some(("i12".into(), 0)));
        assert_eq!(equip_slot_hover(12, 3, &air, &base, &inter), Some(("i57".into(), 0)));
        assert_eq!(equip_slot_hover(11, 13, &air, &base, &inter), Some(("i11 i9".into(), 0)));
    }

    #[test]
    fn sort_request_and_chest_button_reach_the_queue() {
        let mut live = crate::route_live::LiveRoute::new();
        let g = InventoryGate { player_inventory: true, ..gate_for_tests() };
        let rf = crate::route_live::RouteFrame::default();
        let mut out = InventoryOut::default();
        out.sort.sort_request = true;
        out.chest = Some(ChestPanelOut { clicked_button: Some(4), ..Default::default() });
        route_outputs(&out, &g, &[], &mut live, &rf);
        assert_eq!(live.queue.len(), 2, "sort (kind 9) and the chest's sort button (kind 8)");
        // Button 5 (rename) has no record.
        let mut out2 = InventoryOut::default();
        out2.chest = Some(ChestPanelOut { clicked_button: Some(5), ..Default::default() });
        route_outputs(&out2, &g, &[], &mut live, &rf);
        assert_eq!(live.queue.len(), 2);
    }

    fn gate_for_tests() -> InventoryGate {
        InventoryGate {
            player_inventory: false,
            highlight: None,
            screen_width: 800,
            screen_height: 600,
            mh: 0,
            mouse: [0, 0],
            mouse_left: false,
            mouse_left_release: false,
            ignore_mouse_interface: false,
            using_gamepad: false,
            pending_actions: false,
            mouse_text: false,
            chest: -1,
            npc_shop: 0,
            crafting_visible: false,
            in_guide_craft_menu: false,
            tile_entity_in_use: false,
            creative_menu_open: false,
            creative_interface: false,
            mouse_right: false,
            mouse_right_release: false,
            stack_split: 0,
            super_fast_stack: 0,
            highlight_for_mouse: false,
            time_hourly: 0.0,
            button_size: [0, 0],
            ui_scale: 1.0,
            reforge_item: Default::default(),
            guide_item: Default::default(),
            guide_air: true,
            classic_grid_control: false,
            shift_in_use: false,
            edit_chest: false,
            net_mode: 0,
            team_based_spawns_seed: false,
            mouse_text_colour: 255,
            back_size: [52, 52],
            mouse_item_equip_page: -1,
            time_for_visual_effects: 0.0,
            hb_locked: false,
            tools_up: false,
            defense: 0,
            difficulty: 1.0,
            creative_player: false,
            disco: [0; 3],
            loadout_change_time: 0.0,
            flashy: true,
            capture_mode_disabled: false,
            inv_bottom: 210,
            our_favorite_colour: [255, 231, 69, 255],
            reforge: ReforgeInput::default(),
        }
    }

    #[test]
    fn craft_layout_follows_the_screen_height_bands() {
        // 720 high (under 850): adjY (720 - 600) / 2 = 60; middleY (int)(720 / 600 * 225) = 270.
        assert_eq!(craft_layout(720), (60, 270));
        // 650 high (under 700): adjY (650 - 508) / 2 = 71; middleY (int)(650 / 600 * 200) = 216.
        assert_eq!(craft_layout(650), (71, 216));
        // 800 high (under 850): middleY (int)(800 / 600 * 225) = 300; adjY (800 - 600) / 2 = 100.
        assert_eq!(craft_layout(800), (100, 300));
        // 900 high: middleY (int)(900 / 600 * 250) = 375.
        assert_eq!(craft_layout(900).1, 375);
    }

    #[test]
    fn the_crafting_fade_moves_by_the_vanilla_steps_and_clamps() {
        // Hidden: down 0.1 a frame, not below 0; shown: up 0.025 a frame, not above 1 (craftingAlpha starts at 1).
        assert!((craft_alpha_step(1.0, true) - 0.9).abs() < 1e-6);
        assert_eq!(craft_alpha_step(0.05, true), 0.0);
        assert!((craft_alpha_step(0.5, false) - 0.525).abs() < 1e-6);
        assert_eq!(craft_alpha_step(0.99, false), 1.0);
        // The tip colour is mouseTextColor * craftingAlpha, truncated: 200 * 0.5 = 100.
        assert_eq!((200.0f32 * 0.5) as u8, 100);
    }

    #[test]
    fn the_banner_claim_marks_the_last_copy_for_clear_new() {
        use crate::host_link::HostBanners;
        let mut claimable = vec![0u16; 293];
        claimable[12] = 3;
        let b = HostBanners { claimable, new_banner: vec![false; 293], kill_count: vec![0; 293] };
        let list = trs_ui::banner_claim::ListOut { claim: Some((12, 1)), ..Default::default() };
        // 3 - 1 = 2 left: no clear; claiming 3 takes the last copy: clear.
        assert_eq!(crate::banner_frame::claim_of(&list, Some(&b)), Some((12, 1, false)));
        let all = trs_ui::banner_claim::ListOut { claim: Some((12, 3)), ..Default::default() };
        assert_eq!(crate::banner_frame::claim_of(&all, Some(&b)), Some((12, 3, true)));
        assert_eq!(crate::banner_frame::claim_of(&trs_ui::banner_claim::ListOut::default(), Some(&b)), None);
    }

    #[test]
    fn a_pip_craft_click_sends_kind_11_with_the_left_button_and_the_facts_word() {
        let g = InventoryGate { mouse_left: true, ..gate_for_tests() };
        let word = CraftWord { stack_split: 1, super_fast_stack: 0, craft_from_nearby: true, stack_delay: 0, pending: false, shift_held: false, quick_craft: false };
        let po = PipsOut { craft_click: Some(5), ..PipsOut::default() };
        let mut out = InventoryOut::default();
        let (mut page, mut rel, mut rel_r) = (false, true, true);
        apply_pips(&po, &mut out, &mut page, &mut rel, &mut rel_r, &g, &word);
        assert_eq!(out.craft_records.len(), 1);
        assert_eq!(out.craft_records[0], crate::senders::craft_record(5, 0, word));
        // Right button only: button 1.
        let g_right = InventoryGate { mouse_left: false, mouse_right: true, ..gate_for_tests() };
        let mut out2 = InventoryOut::default();
        apply_pips(&po, &mut out2, &mut page, &mut rel, &mut rel_r, &g_right, &word);
        assert_eq!(out2.craft_records[0], crate::senders::craft_record(5, 1, word));
    }

    #[test]
    fn the_pip_events_play_sound_12_and_change_the_page_and_the_rest_are_managed() {
        let g = gate_for_tests();
        let word = CraftWord { stack_split: 0, super_fast_stack: 0, craft_from_nearby: true, stack_delay: 0, pending: false, shift_held: false, quick_craft: false };
        let po = PipsOut { events: vec![PipsEvent::Sound12, PipsEvent::ChangePipsPage, PipsEvent::CloseNewCrafting], left_release_used: true, ..PipsOut::default() };
        let mut out = InventoryOut::default();
        let (mut page, mut rel, mut rel_r) = (true, true, true);
        apply_pips(&po, &mut out, &mut page, &mut rel, &mut rel_r, &g, &word);
        assert_eq!(out.sounds, vec![12]);
        assert!(!page, "ChangePipsPage moves the page to the recipes");
        assert!(!rel && rel_r, "the left release is consumed, the right one is not");
        assert_eq!(out.pips_events, vec![PipsEvent::CloseNewCrafting]);
    }

    #[test]
    fn the_toggle_reads_the_gamepad_shift_only_outside_the_guide_and_the_chest() {
        let g = InventoryGate { using_gamepad: true, ..gate_for_tests() };
        assert_eq!(craft_adj_after_gamepad(60, &g, false), -72, "num52 - 132");
        assert_eq!(craft_adj_after_gamepad(60, &g, true), 60, "a chest or shop shows: no shift");
        let guide = InventoryGate { in_guide_craft_menu: true, ..g };
        assert_eq!(craft_adj_after_gamepad(60, &guide, false), 60);
        assert_eq!(craft_adj_after_gamepad(60, &gate_for_tests(), false), 60, "no gamepad: no shift");
    }

    #[test]
    fn a_chest_that_opens_closes_the_crafting_grid() {
        let mut st = InventoryState::new();
        st.follow_chest(-1);
        (st.pips.use_grid, st.crafting_visible) = (true, true);
        st.follow_chest(-1);
        assert!(st.pips.use_grid && st.crafting_visible, "no chest: they stay");
        st.follow_chest(12);
        assert!(!st.pips.use_grid && !st.crafting_visible);
        assert!(chest_or_shop_visible(st.crafting_visible, st.pips.use_grid, 12, 0));
        // The grid can be opened again over an open chest; the next chest closes it, a chest that closes does not.
        st.pips.use_grid = true;
        st.follow_chest(12);
        assert!(st.pips.use_grid);
        st.follow_chest(-2);
        assert!(!st.pips.use_grid);
        st.pips.use_grid = true;
        st.follow_chest(-1);
        assert!(st.pips.use_grid);
    }

    #[test]
    fn a_station_opens_the_crafting_window_for_itself_and_closes_it_again() {
        use trs_ui::crafting_pips::PipsEvent;
        let at = |tile: i32| crate::station::Station { tile, style: 0, water: false, stands_for: vec![tile] };
        let shown = |st: &InventoryState| (st.crafting_visible, st.station.as_ref().map(|(s, _)| s.tile));
        let mut st = InventoryState::new();
        assert_eq!((st.use_station(at(16), "Anvil".into(), false), shown(&st)), ((Some(10), false), (true, Some(16))));
        assert_eq!((st.use_station(at(17), "Furnace".into(), false), shown(&st)), ((Some(12), false), (true, Some(17))), "another station");
        assert_eq!((st.use_station(at(17), "Furnace".into(), false), shown(&st)), ((Some(11), false), (false, None)), "the same again");
        // Opened by its button: the station only narrows it, and using it again shows everything.
        apply_visible_events(&mut st, &[PipsEvent::ToggleNewCrafting]);
        st.use_station(at(16), "Anvil".into(), false);
        assert_eq!((st.use_station(at(16), "Anvil".into(), false), shown(&st)), ((Some(12), false), (true, None)));
        st.use_station(at(16), "Anvil".into(), false);
        assert_eq!((st.leave_station(), shown(&st)), (Some(11), (false, None)), "out of reach");
        assert_eq!(st.leave_station(), None);
        // The classic grid closes with the inventory.
        assert_eq!((st.use_station(at(16), "Anvil".into(), true), st.pips.use_grid), ((Some(10), false), true));
        assert_eq!((st.leave_station(), st.pips.use_grid), (None, true));
        assert_eq!((st.use_station(at(17), "Furnace".into(), true), st.pips.use_grid, st.station.is_none()), ((Some(11), true), false, true));
    }

    #[test]
    fn the_window_visible_flag_follows_the_toggle_and_close_events() {
        use trs_ui::crafting_pips::PipsEvent;
        let mut st = InventoryState::new();
        assert!(!st.crafting_visible);
        apply_visible_events(&mut st, &[PipsEvent::ToggleNewCrafting]);
        assert!(st.crafting_visible, "the first toggle opens the window");
        apply_visible_events(&mut st, &[PipsEvent::Sound12, PipsEvent::ChangePipsPage]);
        assert!(st.crafting_visible, "other events leave it open");
        apply_visible_events(&mut st, &[PipsEvent::CloseNewCrafting]);
        assert!(!st.crafting_visible, "a close clears it");
        assert_eq!(apply_visible_events(&mut st, &[PipsEvent::ToggleNewCrafting]), vec![10]);
        assert_eq!(apply_visible_events(&mut st, &[PipsEvent::ToggleNewCrafting]), vec![11], "its own button leads back to the list");
        assert!(!st.crafting_visible && st.pips.fast_scroll);
    }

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
        assert!(pos("EquipPage 0") < pos("reforge button"));
        assert!(pos("reforge button") < pos("coins"));
        assert!(pos("coins") < pos("ammo"));
        assert!(pos("ammo") < pos("shop panel"));
        assert!(pos("shop panel") < pos("chest panel"));
        assert!(pos("chest panel") < pos("quick stack"));
        assert!(pos("quick stack") < pos("sort"));
    }

    #[test]
    fn drawn_steps_are_the_ones_the_code_draws() {
        let drawn: Vec<&str> = STEPS.iter().filter(|s| s.1 == StepState::Drawn).map(|s| s.0).collect();
        assert_eq!(drawn.len(), 19);
        assert!(STEPS.iter().any(|s| matches!(s.1, StepState::Owed(_))));
    }

    #[test]
    fn the_title_is_inter_4_at_forty_zero_in_the_mouse_text_colour() {
        let inter: Vec<String> = ["a", "b", "c", "d", "Inventory", "f"].iter().map(|s| s.to_string()).collect();
        assert_eq!(title_text(&inter), "Inventory", "Lang.inter[4]");
        assert_eq!(title_text(&inter[..4]), "", "no entry 4: no title");
        assert_eq!(TITLE_POS, [40.0, 0.0]);
        assert_eq!(title_color(200), [200, 200, 200, 200], "mouseTextColor on all four channels");
    }

    #[test]
    fn open_chest_is_the_snapshot_index_in_its_range() {
        // v60 (plan 72 item 1): -1 closed, 0 and 7999 world chests, -2 and -5 banks; -6 and 8000 are malformed and read as closed.
        assert_eq!([open_chest(-1), open_chest(0), open_chest(7999), open_chest(-2), open_chest(-5)], [-1, 0, 7999, -2, -5]);
        assert_eq!([open_chest(-6), open_chest(8000)], [-1, -1]);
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

#[cfg(test)]
mod emote_button_tests {
    use super::*;
    use trs_render::ui::UiBatch;
    use trs_ui::inventory_icons::{draw_emote_bubbles_button, MenuButtonInput, MenuButtonsState, MenuOpen};

    fn input(mouse: [i32; 2], blocked: bool) -> MenuButtonInput {
        MenuButtonInput {
            chest_or_shop_ui_visible: false,
            edit_chest: false,
            mouse,
            ignore_mouse_interface: false,
            local_player_has_pending_inventory_actions: blocked,
            mouse_left: true,
            mouse_left_release: true,
            mouse_text: false,
        }
    }

    #[test]
    fn the_emote_button_opens_the_emote_menu_on_a_click_and_only_when_not_blocked() {
        // Plan 72, 10a.9 part 3 item 5: the button's rectangle is (534, 278) 30 by 30 (`draw_menu_button`); a press and release on it
        // opens the emote menu (`MenuOpen::Emotes`), with sound 12. The inventory gate (the caller's `draw_inventory`) decides whether
        // the button is drawn at all: a closed inventory draws nothing (the first line of `draw_inventory`).
        let assets = crate::achievements_client::tests::assets();
        let mut batch = UiBatch::new();
        batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Point, None).unwrap();
        let mut state = MenuButtonsState::default();
        let out = draw_emote_bubbles_button(&mut batch, &assets, &mut state, &input([549, 293], false)).unwrap();
        assert_eq!(out.open, Some(MenuOpen::Emotes));
        assert!(out.click_sound, "sound 12 on the click");
        let blocked = draw_emote_bubbles_button(&mut batch, &assets, &mut state, &input([549, 293], true)).unwrap();
        assert_eq!(blocked.open, None, "a pending inventory action blocks the button");
        let away = draw_emote_bubbles_button(&mut batch, &assets, &mut state, &input([100, 100], false)).unwrap();
        assert_eq!(away.open, None, "a click outside the button does nothing");
    }

    #[test]
    fn the_bestiary_button_opens_the_bestiary_on_a_click_inside_its_rectangle() {
        // Plan 72, 10a.9 follow-up item 1: the button is at (498, 278) 30 by 30 (`draw_menu_button`, Main.cs 43272-43283). Its
        // gate is the client's `playerInventory` (`inventory_toggle`): the inventory draw returns nothing while it is closed, so
        // the button is reachable only after an Escape press has opened the inventory. This test covers the click itself.
        let assets = crate::achievements_client::tests::assets();
        let mut batch = UiBatch::new();
        batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Point, None).unwrap();
        let mut state = MenuButtonsState::default();
        let out = trs_ui::inventory_icons::draw_bestiary_icon(&mut batch, &assets, &mut state, &input([513, 293], false)).unwrap();
        assert_eq!(out.open, Some(MenuOpen::Bestiary));
        assert!(out.click_sound, "sound 12 on the click");
        let blocked = trs_ui::inventory_icons::draw_bestiary_icon(&mut batch, &assets, &mut state, &input([513, 293], true)).unwrap();
        assert_eq!(blocked.open, None, "a pending inventory action blocks the button");
        let emote_spot = trs_ui::inventory_icons::draw_bestiary_icon(&mut batch, &assets, &mut state, &input([549, 293], false)).unwrap();
        assert_eq!(emote_spot.open, None, "the emote button's rectangle is not the bestiary's");
    }

    #[test]
    fn the_inventory_gate_is_closed_until_the_escape_toggle_opens_it() {
        // The gate the draws read is the client's flag (`inventory_toggle::InventoryToggle::open`): closed at start, opened by one
        // Escape press with no window open, so the bestiary button above is reachable live.
        let mut t = crate::inventory_toggle::InventoryToggle::default();
        t.sync_host(false);
        assert!(!t.open());
        t.escape_toggle();
        assert!(t.open());
    }
}

#[cfg(test)]
mod grid_hover_tests {
    use super::*;

    fn slot(type_: i32, stack: i32, expert: u8, rare: i32) -> SlotInput {
        let item = ItemRecord { type_, stack, expert, rare, ..Default::default() };
        SlotInput { list: 0, slot: 0, item, color: [0; 4] }
    }

    fn inv(first: SlotInput) -> Vec<SlotInput> {
        let mut v = vec![slot(0, 0, 0, 0); 50];
        v[0] = first;
        v
    }

    /// `Main.cs` 41918-41932: slot 0 is at (20, 20) and its box is the back (52 by 52) at 0.85. The mouse at (30, 30) is inside.
    #[test]
    fn the_hovered_grid_slot_gives_its_base_name_with_the_stack_and_its_rarity() {
        let names = |t: i32| if t == 75 { "Base Name".to_string() } else { String::new() };
        let h = grid_hover(&inv(slot(75, 5, 0, 3)), [30, 30], false, &names);
        assert_eq!(h, Some(("Base Name (5)".to_string(), 3)), "MouseHover: Item.Name + ' (stack)' above 1, the item's rare");
        let single = grid_hover(&inv(slot(75, 1, 0, 3)), [30, 30], false, &names);
        assert_eq!(single, Some(("Base Name".to_string(), 3)), "a single item has no stack suffix");
        let expert = grid_hover(&inv(slot(75, 1, 1, 3)), [30, 30], false, &names);
        assert_eq!(expert, Some(("Base Name".to_string(), -12)), "an expert item is rarity -12 (the hotbar's rule)");
    }

    /// `ItemSlot.MouseHover` for the chest (3), bank (4) and shop (15) contexts: the same name rule for every item context.
    #[test]
    fn a_chest_or_shop_item_gives_its_name_and_air_gives_none() {
        let names = |t: i32| format!("Item {t}");
        let it = ItemRecord { type_: 9, stack: 2, rare: 1, ..Default::default() };
        assert_eq!(item_hover(3, 4, &it, &names), Some(("Item 9 (2)".to_string(), 1)));
        assert_eq!(item_hover(15, 0, &it, &names), Some(("Item 9 (2)".to_string(), 1)));
        assert_eq!(item_hover(32, 0, &ItemRecord::default(), &names), None, "air writes no name");
    }

    #[test]
    fn air_outside_the_box_and_the_ignored_mouse_give_no_hover() {
        let names = |_: i32| "N".to_string();
        assert_eq!(grid_hover(&inv(slot(0, 0, 0, 0)), [30, 30], false, &names), None, "air writes no name");
        assert_eq!(grid_hover(&inv(slot(75, 5, 0, 3)), [5, 5], false, &names), None, "outside the grid");
        assert_eq!(grid_hover(&inv(slot(75, 5, 0, 3)), [30, 30], true, &names), None, "the interface is ignored");
    }
}
