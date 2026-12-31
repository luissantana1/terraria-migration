//! Plan 70, 8d6a: the crafting window's recipe grid and the selected recipe's detail (NewCraftingUI.cs: the grid class 46-95,
//! `DrawChildren` 397-456 and `DrawRecipeSlot`/`HandleCraftSlot` 457-530). Read-only except the selection click (client-kept, no
//! command): the craft click (`CraftingRequests.CraftItem`, Main.cs 43180) is 8d6c.
//!
//! The window's rectangles come from `crafting_layout` (8d6a2: the element tree, the grid cells, the scroll bar and wheel, the
//! filters). The grid highlight of the selected cell (ItemSlot.cs 2355) is drawn here. NOT ported here: the gold background of the
//! crafting material (`DrawGoldBGForCraftingMaterial`: set only by the pip list `CraftingUI.cs` 211, so it is 8d6b's), the gamepad path,
//! the guide menu (8d6d) and the toggles (8d6b).
//!
//! Plan 71, 9e2: the craft click is an out event (`CraftingPanelOut.craft`, [`craft_click`]: `HoverOverCraftingItemButton`,
//! Main.cs 43147-43193). The sender of kind 11 is `trs_client::senders::craft_record`.

use std::collections::HashMap;

use terraria_rs::item::recipe::RecipeBook;
use terraria_rs::item::recipe_avail::{available_item_count, player_meets_environment, Environment, Missing};
use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Dst, UiBatch};

use crate::coin::CoinDrawState;
use crate::crafting_layout::{build as build_layout, wheel_view, CraftingLayout, LayoutInput, GRID_SCALE};
use crate::draw::Assets;
use crate::link_points::LinkPointOut;
use crate::list;
use crate::slot::{draw_inventory_slot_linked, SlotDraw, SlotDrawError, SlotFrame};
use crate::textdraw::{draw_with_shadow, FontId, TextFonts, TextInput};

/// The ItemSlot contexts of the window: 41 the grid cell (`ItemGrid.DrawSlot`), 42 the selected recipe's result, 43 its materials.
pub const GRID_CONTEXT: i32 = 41;
pub const RESULT_CONTEXT: i32 = 42;
pub const MATERIAL_CONTEXT: i32 = 43;
/// `NewCraftingUI.DisabledSlotColor` (line 228): the light colour of an unavailable recipe's slot.
pub const DISABLED_SLOT_COLOR: [u8; 4] = [160, 160, 160, 255];
/// `Recipe.maxRequirements` (Recipe.cs 56).
pub const MAX_REQUIREMENTS: usize = 15;

const WHITE: [u8; 4] = [255, 255, 255, 255];
const ENOUGH_COLOR: [u8; 4] = [144, 238, 144, 255];
const SHORT_COLOR: [u8; 4] = [255, 140, 160, 255];
/// `DrawChildren`: `GetInnerDimensions().TopLeft + (24, 73)` (line 440).
const DETAIL_OFFSET: [f32; 2] = [24.0, 73.0];
/// `vector += (72, 22)` before the materials (line 465 area).
const RESULT_TO_MATERIALS: [f32; 2] = [72.0, 22.0];
/// `vector + (j * 34, -16) * num` (the material positions).
const MATERIAL_STEP: [f32; 2] = [34.0, -16.0];
/// The craft arrow image's offset from the detail origin (line 452), drawn at 0.8.
const CRAFT_ARROW_OFFSET: [f32; 2] = [47.0, 13.0];
const CRAFT_ARROW_SCALE: f32 = 0.8;
/// `DrawOwnedItemCount`: offset `(3, 32) * mscale`, scale `0.8 * mscale`.
const OWNED_OFFSET: [f32; 2] = [3.0, 32.0];

/// The client-kept state of the window (decision 73, client-kept): the selection (`_selectedRecipeIndex`, a recipe index), the
/// grid's first-seen order (`_filteredRecipes`: a recipe joins it the first time it is available, and stays), the scroll row, and
/// the hover flags of the last draw (recomputed on every draw; kept so the next frame can read them).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CraftingUiState {
    pub selected: Option<usize>,
    pub seen: Vec<usize>,
    /// `UIScrollbar.ViewPosition` of the grid's list (pixels, clamped by the layout). Kept across `reset` (vanilla's
    /// `ResetRecipes` does not touch the bar).
    pub view: f32,
    pub hovered_grid: Option<usize>,
    pub hovered_result: bool,
    pub hovered_material: Option<usize>,
    /// `_recipeListLookup`: every recipe that was available since the last reset, the grid's filters aside.
    pub known: std::collections::BTreeSet<usize>,
    /// The bar's `ViewSize` and `MaxViewSize` as the last draw laid them out.
    pub bar: [f32; 2],
}

impl CraftingUiState {
    /// `NewCraftingUI.ResetRecipes` (Visible-independent): the grid empties; the selection stays as long as its recipe can still
    /// be made (the next `UpdateContents` drops it otherwise); the scroll bar is kept (ResetRecipes does not touch it). Vanilla calls it on a search or filter change and on a guide item change.
    pub fn reset(&mut self) {
        self.seen.clear();
        self.known.clear();
        self.hovered_grid = None;
        self.hovered_result = false;
        self.hovered_material = None;
    }

    /// `NewCraftingUI.UpdateContents` (lines 672-700): each available recipe, in `Main.availableRecipe` order, joins the grid the first
    /// time it is seen, when it `fits` the search and the category. A selection that is not known is dropped.
    pub fn note_available(&mut self, available: &[usize], fits: &dyn Fn(usize) -> bool) {
        for &r in available {
            if self.known.insert(r) && fits(r) {
                self.seen.push(r);
            }
        }
        if let Some(s) = self.selected {
            if !self.known.contains(&s) {
                self.selected = None;
            }
        }
    }
}

/// One material's positions: the slot's corner, its scale, and the owned count's corner and scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailSlot {
    pub position: [f32; 2],
    pub scale: f32,
    pub owned_position: [f32; 2],
    pub owned_scale: f32,
}

/// The selected recipe's detail (`DrawChildren`): the result slot, the craft arrow, and the material slots.
#[derive(Clone, Debug, PartialEq)]
pub struct DetailLayout {
    pub result: [f32; 2],
    pub craft_arrow: [f32; 2],
    pub materials: Vec<DetailSlot>,
}

/// The detail's positions for `materials` ingredients, from the window's inner top-left (`GetInnerDimensions().TopLeft`).
/// `num = Math.Min(11 / i, 1)` (line 474; with no material it is 1), the materials at `base + (j * 34, -16) * num`, their slots at
/// `0.7 * num` and their counts at `(3, 32) * num` with scale `0.8 * num`.
pub fn detail_layout(inner_origin: [f32; 2], materials: usize) -> DetailLayout {
    let vector = [inner_origin[0] + DETAIL_OFFSET[0], inner_origin[1] + DETAIL_OFFSET[1]];
    let base = [vector[0] + RESULT_TO_MATERIALS[0], vector[1] + RESULT_TO_MATERIALS[1]];
    let num = if materials == 0 { 1.0 } else { (11.0 / materials as f32).min(1.0) };
    let materials = (0..materials)
        .map(|j| {
            let p = [base[0] + j as f32 * MATERIAL_STEP[0] * num, base[1] + MATERIAL_STEP[1] * num];
            DetailSlot {
                position: p,
                scale: 0.7 * num,
                owned_position: [p[0] + OWNED_OFFSET[0] * num, p[1] + OWNED_OFFSET[1] * num],
                owned_scale: 0.8 * num,
            }
        })
        .collect();
    DetailLayout {
        result: vector,
        craft_arrow: [vector[0] + CRAFT_ARROW_OFFSET[0], vector[1] + CRAFT_ARROW_OFFSET[1]],
        materials,
    }
}

/// The gamepad point ids of the window's slots (plan 71, 9c5b): `ItemSlot.GetGamepadPointForSlot` for contexts 41, 42 and 43
/// (ItemSlot.cs 3100-3112) and the grid's highlight flag (NewCraftingUI.cs 61-68). The ids are the caller's (trs_ui does not depend
/// on trs_input): `point::FANCY_UI0`, `point::NEW_CRAFTING_UI_CRAFT_SLOT`, `point::NEW_CRAFTING_UI_MATERIAL0`, and the navigator's
/// `CurrentPoint` as it is when the grid draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftSlotPoints {
    /// `FANCY_UI0 + slot`; the grid's slot is 0 (`DrawRecipeSlot` and `ItemSlot.Draw` without a slot).
    pub grid: i32,
    /// `UILinkPointNavigator.CurrentPoint`.
    pub grid_current: i32,
    /// `PlayerInput.UsingGamepad && IsGridPoint(CurrentPoint)` (NewCraftingUI.cs 61): the cell that is hovered takes the current point.
    pub grid_gamepad_highlight: bool,
    /// `NEW_CRAFTING_UI_CRAFT_SLOT`, the result slot (context 42).
    pub result: i32,
    /// `NEW_CRAFTING_UI_MATERIAL0 + NewCraftingUI_MaterialIndex`: the material `j` is `material0 + j` (context 43, NewCraftingUI.cs 476).
    pub material0: i32,
}

/// The point id of a grid cell (ItemSlot.cs 3100-3106): the current point when the highlight flag is set for this cell, which it is
/// only for the hovered cell under the gamepad rule (`ItemSlotShouldHighlightAsSelected = hovering`, NewCraftingUI.cs 63); else the
/// fixed `FANCY_UI0` point.
pub fn grid_slot_point(p: &CraftSlotPoints, hovering: bool) -> i32 {
    if p.grid_gamepad_highlight && hovering {
        p.grid_current
    } else {
        p.grid
    }
}

/// The inputs of one draw. `record` gives the item record of a (type, stack) recipe item (the caller builds it, `item::defaults`).
/// `inter` is `Lang.inter` (English); `inter[25]` is the window's description when no filter is set.
pub struct CraftingPanelInput<'a> {
    /// `NewCraftingUI.Visible`: a hidden window draws nothing.
    pub visible: bool,
    /// `Main.MouseScreen` (screen pixels).
    pub mouse: [i32; 2],
    /// `Main.mouseLeft`, `mouseLeftRelease`, `mouseRight`, `mouseRightRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    /// `PlayerInput.IgnoreMouseInterface` (the window does not take the mouse then).
    pub ignore_mouse_interface: bool,
    /// The screen size and `Main.UIScale` (the root of the layout is the screen over the scale).
    pub screen: [f32; 2],
    pub ui_scale: f32,
    /// The description text's outer size (measured by the caller with the font; it sets the search bar's width).
    pub description_size: [f32; 2],
    /// `_filterer.AvailableFilters.Count` (11).
    pub filter_count: usize,
    /// `ScrollWheelValue` of this frame (`PlayerInput.ScrollWheelValue`; 0 for none).
    pub scroll_wheel: i32,
    /// `Main.inventoryBack` (the colour of the grid highlight, ItemSlot.cs 2357): the caller's value.
    pub inventory_back: [u8; 4],
    pub inter: &'a [String],
    pub book: &'a RecipeBook,
    /// `Recipe.GetAvailableItemCount` values (`owned_for_player`, recipe_avail.rs).
    pub owned: &'a HashMap<i32, i32>,
    /// `Main.availableRecipe` for this frame (`Recipe.UpdateRecipeList`, recipe_avail.rs).
    pub available: &'a [usize],
    /// The environment of the local player (for the missing-conditions list of an unavailable recipe).
    pub env: &'a Environment,
    pub record: &'a dyn Fn(i32, i32) -> Result<ItemRecord, SlotDrawError>,
    /// `FitsFilter`: whether the recipe passes the search and the category.
    pub fits: &'a dyn Fn(usize) -> bool,
    /// `Main.InGuideCraftMenu`: the grid leaves room for his slot, and the materials are not counted.
    pub guide: bool,
    /// The craft click's Main values (plan 71 9e2).
    pub craft: CraftGate,
    /// The slots' gamepad point ids (plan 71, 9c5b); `None` gives no point (-1) and no record.
    pub slot_points: Option<CraftSlotPoints>,
}

/// Where the grid's cells lie, for who walks on them without the mouse: the corner of the first at the view `view`, how many there are and how many in a row, and the top and the
/// bottom of the list, beyond which nothing shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridPlace {
    pub first: [f32; 2],
    pub wide: usize,
    pub count: usize,
    pub list: [f32; 2],
    pub view: f32,
}

/// What one draw reports back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CraftingPanelOut {
    pub grid: GridPlace,
    /// The window drew (`NewCraftingUI.Visible`).
    pub drawn: bool,
    /// `Main.LocalPlayer.mouseInterface = true` (the mouse is on the window).
    pub mouse_interface: bool,
    /// The recipe index under the mouse in the grid, and on the detail's result and material slots.
    pub hovered_grid: Option<usize>,
    pub hovered_result: bool,
    pub hovered_material: Option<usize>,
    /// The recipe shown in the detail: the hovered grid cell, else the selection (`_hoveredEntry ?? SelectedEntry`).
    pub shown: Option<usize>,
    /// `SoundEngine.PlaySound(12)` from `HandleCraftSlot` when a click selected a new recipe.
    pub select_sound: bool,
    /// `PlayerMeetsEnvironmentConditions`' missing list of the shown recipe when it is not available (the caller's text, `Lang`).
    pub missing: Vec<Missing>,
    /// The mouse is on a recipe that cannot be made now: its tooltip says why (`_missingRequirementsTooltipText`).
    pub says_missing: bool,
    /// The detail's top left (the Guide's slot lies under it).
    pub detail: [f32; 2],
    /// The gamepad points of the slots this draw (plan 71, 9c5b): one record per drawn slot, in the order the slots are drawn (the
    /// grid cells, then the result, then the materials), each `ItemSlot.Draw`'s `SetPosition` (ItemSlot.cs 2778-2781). Empty when
    /// `CraftingPanelInput::slot_points` is `None`.
    pub link_points: Vec<LinkPointOut>,
    /// The craft click of the shown recipe (plan 71 9e2): `CraftingRequests.CraftItem(recipe, num2)` is called for it. Set only
    /// when the mouse is on the result slot and [`craft_click`] accepts the click.
    pub craft: Option<CraftClick>,
    /// The mouse is on a slot that crafts (`HoverOverCraftingItemButton` ran).
    pub hovered_craft: bool,
}

/// The craft click of one recipe: the book index and the button (0 left, 1 right; `CraftItem` takes no button, the kind 11
/// record carries it anyway). The bulk count `num2` is not here: the sender's word carries `superFastStack` and `ShiftInUse`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftClick {
    pub recipe: usize,
    pub button: i32,
}

/// The Main values the craft click reads (`HoverOverCraftingItemButton`, Main.cs 43147-43193). The caller fills them from the
/// client's state (`focusRecipe` is the window's selection, as a book index; `_currentRecipeBeingCrafted` is `current`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CraftGate {
    /// `focusRecipe` (the selection, a book index).
    pub focus_recipe: Option<usize>,
    /// `guideItem.IsAir`.
    pub guide_air: bool,
    /// `LocalPlayer.UsingOrReusingItem`.
    pub using_or_reusing: bool,
    /// `player.IsLockedFromCrafting()`.
    pub locked_from_crafting: bool,
    /// `_preventCraftingBecauseClickWasUsedToChangeFocusedRecipe`.
    pub prevent: bool,
    /// `_currentRecipeBeingCrafted` (a book index, `None` for -1).
    pub current: Option<usize>,
    /// `Main.recipe[_currentRecipeBeingCrafted].createItem.maxStack == 1`.
    pub current_max_one: bool,
    /// `Main.stackSplit`.
    pub stack_split: i32,
    /// `ItemSlot.HoverOverrideClick(recipe.createItem, 22)` returned true (the click went to the slot's own override).
    pub hover_override_click: bool,
    /// `TryAllowingToCraftRecipe(...)` returned true without moving an item (the managed gate; the caller evaluates it).
    pub allowed_to_craft: bool,
}

/// The craft click (Main.cs 43147-43193). `held` is `mouseLeft || mouseRight` (a held button, not the release). The result is the
/// click `CraftItem` runs for; the `else if` that changes the focus is the selection, not a craft.
pub fn craft_click(recipe: usize, held: bool, left: bool, g: &CraftGate) -> Option<CraftClick> {
    if g.hover_override_click || g.focus_recipe != Some(recipe) || !g.guide_air {
        return None;
    }
    let flag3 = !g.using_or_reusing && !g.locked_from_crafting && !g.prevent;
    let other_current = g.current.is_some() && g.current != Some(recipe);
    let flag4 = g.current.is_some() && g.current_max_one;
    let flag5 = other_current || flag4;
    if !(held && !flag5 && flag3 && g.stack_split <= 1 && g.allowed_to_craft) {
        return None;
    }
    Some(CraftClick { recipe, button: if left { 0 } else { 1 } })
}

fn hit(m: [i32; 2], pos: [f32; 2], size: [f32; 2]) -> bool {
    let (x, y) = (m[0] as f32, m[1] as f32);
    x >= pos[0] && x < pos[0] + size[0] && y >= pos[1] && y < pos[1] + size[1]
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The window's layout at a view position and an entry count (`crafting_layout::build`).
fn grid_layout(input: &CraftingPanelInput, view: f32, items: usize) -> CraftingLayout {
    build_layout(&LayoutInput {
        screen: input.screen,
        ui_scale: input.ui_scale,
        description_size: input.description_size,
        filter_count: input.filter_count,
        items,
        view,
        guide: input.guide,
    })
}

/// `NewCraftingUI.Draw` / `DrawChildren` (397-456) and the grid's `DrawSlot` (the cells), read-only except the selection click.
/// Order as vanilla: the description, the grid cells (hover and the click select on each), then the detail of the hovered or
/// the selected recipe (the result, the craft arrow, the materials with their counts).
#[allow(clippy::too_many_arguments)]
pub fn crafting_panel(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    input_text: &TextInput,
    f: &SlotFrame,
    state: &mut CraftingUiState,
    input: &CraftingPanelInput,
) -> Result<CraftingPanelOut, SlotDrawError> {
    let mut out = CraftingPanelOut::default();
    if !input.visible {
        state.hovered_grid = None;
        state.hovered_result = false;
        state.hovered_material = None;
        return Ok(out);
    }
    out.drawn = true;
    state.note_available(input.available, input.fits);
    let n = state.seen.len();
    let mut lay = grid_layout(input, state.view, n);
    // `IsMouseHovering` on the window takes the mouse (vanilla does not check `IgnoreMouseInterface` here).
    if lay.window_contains(input.mouse) {
        out.mouse_interface = true;
    }
    // `UIList.ScrollWheel`: the wheel moves the view when the mouse is on the list, and the cells are laid out again at that view.
    if input.scroll_wheel != 0 && lay.list_contains(input.mouse) {
        let view = wheel_view(lay.view, lay.view_size, lay.content_height, input.scroll_wheel);
        if view != lay.view {
            lay = grid_layout(input, view, n);
        }
    }
    state.view = lay.view;
    state.bar = [lay.view_size, lay.content_height];
    let (first, list) = (lay.cell_rect(0), lay.list_rect.to_rectangle());
    out.grid = GridPlace { first: [first.x as f32, first.y as f32], wide: lay.items_per_line.max(1) as usize, count: n, list: [list.y as f32, (list.y + list.height) as f32], view: lay.view };
    out.detail = [lay.inner_origin[0] + DETAIL_OFFSET[0], lay.inner_origin[1] + DETAIL_OFFSET[1]];

    let desc = input.inter.get(25).map(String::as_str).unwrap_or("");
    // `UIText.DrawSelf`: the shadow spread is 1.5.
    let _ = draw_with_shadow(batch, fonts, FontId::MouseText, &utf16(desc), lay.description.position(), WHITE, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 1.5, input_text)?;

    // The grid: each visible cell is `ItemSlot.Draw` in context 41 at `GRID_SCALE`, light White when available (else disabled), drawn
    // inside the list's clip (the list is OverflowHidden, as `UIElement.Draw`). Hover and the click select it (HandleCraftSlot: a
    // click on an entry that is not the selected one selects it).
    let gs = GRID_SCALE;
    let click = (input.mouse_left && input.mouse_left_release) || (input.mouse_right && input.mouse_right_release);
    let hovered_cell = lay.hovered_cell(input.mouse, input.ignore_mouse_interface);
    let saved = batch.device_scissor();
    batch.end()?;
    let clip = list::clipping_rectangle(&lay.tree, lay.list, saved);
    list::begin_overflow(&lay.tree, batch, Some(clip))?;
    let mut hovered_grid = None;
    for k in lay.visible_cells() {
        let r = state.seen[k];
        let entry = &input.book.entries[r];
        let avail = input.available.contains(&r);
        let cell = lay.cell_rect(k);
        let pos = [cell.x as f32, cell.y as f32];
        // DrawSelectionHighlightForGridSlot is set from the selection before HandleCraftSlot runs (NewCraftingUI.cs 66-67).
        let highlighted = state.selected == Some(r);
        if hovered_cell == Some(k) {
            hovered_grid = Some(r);
            if click && state.selected != Some(r) {
                state.selected = Some(r);
                out.select_sound = true;
            } else if avail && state.selected == Some(r) {
                // `HandleCraftSlot` is the grid's too: the selected recipe is made from its cell.
                out.hovered_craft = true;
                out.craft = craft_click(r, input.mouse_left || input.mouse_right, input.mouse_left, &input.craft);
            }
        }
        let rec = (input.record)(entry.result.0, entry.result.1)?;
        let point = input.slot_points.map_or(-1, |p| grid_slot_point(&p, hovered_cell == Some(k)));
        let d = SlotDraw {
            link_point_id: point,
            item: rec,
            color: [0; 4],
            context: GRID_CONTEXT,
            slot: k as i32,
            position: pos,
            light: if avail { WHITE } else { DISABLED_SLOT_COLOR },
            scale: gs,
            count: -1,
            animated: crate::slot::item_animated(rec.type_),
            pulse: 0,
            glow: Default::default(),
        };
        let hl = highlighted.then_some(input.inventory_back);
        if let Some(l) = draw_inventory_slot_linked(batch, assets, fonts, f, &d, &CoinDrawState::default(), input_text, hl)? {
            out.link_points.push(l);
        }
    }
    batch.end()?;
    list::begin_overflow(&lay.tree, batch, saved)?;
    out.hovered_grid = hovered_grid;

    // The detail: the hovered cell, else the selection (read after the grid, so a click this frame shows).
    let shown = hovered_grid.or(state.selected);
    out.shown = shown;
    // `DrawRecipeSlot`: `inventoryBack` is `Color.White * (191f / 255f)` for these slots.
    let f = &SlotFrame { inventory_back: [191; 4], ..*f };
    if let Some(r) = shown {
        let entry = &input.book.entries[r];
        let avail = input.available.contains(&r);
        let back = assets.get("Images/Inventory_Back");
        let layout = detail_layout(lay.inner_origin, entry.ingredients.len().min(MAX_REQUIREMENTS));
        let light = if avail { WHITE } else { DISABLED_SLOT_COLOR };

        let rec = (input.record)(entry.result.0, entry.result.1)?;
        let d = SlotDraw {
            link_point_id: input.slot_points.map_or(-1, |p| p.result),
            item: rec,
            color: [0; 4],
            context: RESULT_CONTEXT,
            slot: 0,
            position: layout.result,
            light,
            scale: 1.0,
            count: -1,
            animated: crate::slot::item_animated(rec.type_),
            pulse: 0,
            glow: Default::default(),
        };
        if let Some(l) = draw_inventory_slot_linked(batch, assets, fonts, f, &d, &CoinDrawState::default(), input_text, None)? {
            out.link_points.push(l);
        }
        if hit(input.mouse, layout.result, [back.size[0] as f32, back.size[1] as f32]) {
            out.hovered_result = true;
            let held = input.mouse_left || input.mouse_right;
            if avail && state.selected == Some(r) {
                out.hovered_craft = true;
                out.craft = craft_click(r, held, input.mouse_left, &input.craft);
            }
        }
        let arrow = assets.get("Images/UI/Craft");
        batch.draw(arrow.id, arrow.size, None, Dst::Pos(layout.craft_arrow), WHITE, 0.0, [0.0, 0.0], [CRAFT_ARROW_SCALE, CRAFT_ARROW_SCALE], 0, 0.0)?;

        for (j, (m, &(t, stack))) in layout.materials.iter().zip(entry.ingredients.iter()).enumerate() {
            let key = input.book.lookups[r][j].key;
            let owned_n = available_item_count(key, input.owned);
            let enough = input.guide || owned_n >= stack;
            let mrec = (input.record)(t, stack)?;
            let md = SlotDraw {
                link_point_id: input.slot_points.map_or(-1, |p| p.material0 + j as i32),
                item: mrec,
                color: [0; 4],
                context: MATERIAL_CONTEXT,
                slot: j as i32,
                position: m.position,
                light: if enough { WHITE } else { DISABLED_SLOT_COLOR },
                scale: m.scale,
                count: -1,
                animated: crate::slot::item_animated(mrec.type_),
                pulse: 0,
                glow: Default::default(),
            };
            if let Some(l) = draw_inventory_slot_linked(batch, assets, fonts, f, &md, &CoinDrawState::default(), input_text, None)? {
                out.link_points.push(l);
            }
            if hit(input.mouse, m.position, [back.size[0] as f32 * m.scale, back.size[1] as f32 * m.scale]) {
                out.hovered_material = Some(j);
            }
            if input.guide {
                continue;
            }
            // DrawOwnedItemCount: "999+" above 999; green when enough, else red.
            let text = if owned_n > 999 { "999+".to_string() } else { owned_n.to_string() };
            let colour = if enough { ENOUGH_COLOR } else { SHORT_COLOR };
            let _ = draw_with_shadow(batch, fonts, FontId::ItemStack, &utf16(&text), m.owned_position, colour, 0.0, [0.0, 0.0], [m.owned_scale, m.owned_scale], -1.0, 1.0, input_text)?;
        }

        if !avail {
            let mut missing = Vec::new();
            player_meets_environment(entry, input.env, Some(&mut missing));
            out.missing = missing;
            out.says_missing = out.hovered_grid.is_some() || out.hovered_result;
        }
    }

    state.hovered_grid = out.hovered_grid;
    state.hovered_result = out.hovered_result;
    state.hovered_material = out.hovered_material;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::item::recipe::RecipeBook;
    use terraria_rs::item::recipe_table::RECIPE_GROUPS;
    use trs_render::{Blend, SpriteSampler};

    #[test]
    fn detail_layout_follows_the_vanilla_offsets() {
        // Two materials: num = min(11 / 2, 1) = 1, so the materials step by 34 and sit 16 above the base row.
        let l = detail_layout([10.0, 20.0], 2);
        assert_eq!(l.result, [34.0, 93.0]);
        assert_eq!(l.craft_arrow, [81.0, 106.0]);
        assert_eq!(l.materials[0].position, [106.0, 99.0]);
        assert_eq!(l.materials[1].position, [140.0, 99.0]);
        assert!((l.materials[0].scale - 0.7).abs() < 1e-6);
        assert!((l.materials[0].owned_scale - 0.8).abs() < 1e-6);
        assert_eq!(l.materials[0].owned_position, [109.0, 131.0]);
    }

    #[test]
    fn detail_layout_shrinks_long_lists() {
        // Fifteen materials: num = 11 / 15, every offset and scale is multiplied by it.
        let l = detail_layout([0.0, 0.0], 15);
        let num = 11.0 / 15.0;
        // Base x = 0 + 24 + 72 = 96 from the origin (0, 0).
        assert!((l.materials[1].position[0] - (96.0 + 34.0 * num)).abs() < 1e-4);
        assert!((l.materials[0].scale - 0.7 * num).abs() < 1e-6);
        // No material: num = 1 (vanilla's 11 / 0 is infinity, min 1).
        assert_eq!(detail_layout([0.0, 0.0], 0).materials.len(), 0);
    }

    #[test]
    fn first_seen_order_is_kept_across_frames_and_reset_clears_it() {
        let mut s = CraftingUiState::default();
        s.note_available(&[7, 3, 9], &|_| true);
        s.note_available(&[3, 12, 40], &|r| r != 40);
        s.note_available(&[9, 40], &|_| true);
        assert_eq!(s.seen, vec![7, 3, 9, 12], "a recipe keeps its first place; a new one goes to the end; what did not fit stays out");
        s.selected = Some(3);
        s.view = 96.0;
        s.reset();
        assert!(s.seen.is_empty() && s.selected == Some(3) && s.view == 96.0, "the bar is not reset (ResetRecipes)");
        s.note_available(&[3], &|_| false);
        assert!(s.seen.is_empty() && s.selected == Some(3), "the search hides the chosen recipe from the grid only");
    }

    #[test]
    fn selection_is_dropped_when_it_leaves_the_grid() {
        let mut s = CraftingUiState { selected: Some(5), ..Default::default() };
        s.note_available(&[1, 2], &|_| true);
        assert_eq!(s.selected, None);
    }

    #[test]
    fn the_recipe_list_of_a_fixture_inventory_is_the_available_one() {
        // A fixture with wood (type 9) and the wood group: the list is the book order of the recipes that are affordable and
        // whose conditions hold with no station, every one of them checked against `collected_enough`.
        use terraria_rs::item::recipe_avail::{add_fake_counts, collected_enough, update_recipe_list};
        let book = RecipeBook::build().unwrap();
        let mut owned: HashMap<i32, i32> = [(9, 40), (23, 2)].into_iter().collect();
        add_fake_counts(&mut owned, RECIPE_GROUPS);
        let env = Environment::default();
        let list = update_recipe_list(&book, &owned, &env, |_| true);
        assert!(!list.is_empty());
        assert!(list.windows(2).all(|w| w[0] < w[1]), "book order");
        for &r in &list {
            assert!(collected_enough(&book.lookups[r], &owned));
        }
        let empty = update_recipe_list(&book, &HashMap::new(), &env, |_| true);
        for &r in &empty {
            assert!(book.entries[r].ingredients.is_empty(), "with nothing owned only recipes with no ingredients are listed");
        }
    }

    /// Five empty fonts (no glyphs): the hidden-window path draws no text.
    fn empty_fonts(a: &mut Assets) -> std::rc::Rc<TextFonts> {
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                crate::textdraw::FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        for n in ["Images/Inventory_Back", "Images/Inventory_Back18", "Images/UI/Craft", "Images/Trash", "Images/Inventory_Back9", "Images/Inventory_Back7", "Images/Inventory_Back5", "Images/Inventory_Back2", "Images/Inventory_Back6", "Images/Inventory_Back19", "Images/Inventory_Back10", "Images/Inventory_Back13", "Images/Inventory_Back21", "Images/Inventory_Back15", "Images/Inventory_Back20"] {
            a.add(n, 52, 52);
        }
        a.add("Images/Coin_0", 12, 112);
        a.add("Images/UI/Glyphs_0", 700, 84);
        a
    }

    #[test]
    fn a_hidden_window_draws_nothing_and_keeps_no_hover() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let book = RecipeBook::build().unwrap();
        let owned = HashMap::new();
        let env = Environment::default();
        let inter: Vec<String> = Vec::new();
        let rec = |t: i32, s: i32| {
            let mut r = ItemRecord::default();
            r.type_ = t;
            r.stack = s;
            r.glow_mask = -1;
            Ok(r)
        };
        let input = CraftingPanelInput {
            visible: false,
            mouse: [0, 0],
            mouse_left: false,
            mouse_left_release: false,
            mouse_right: false,
            mouse_right_release: false,
            ignore_mouse_interface: false,
            screen: [1920.0, 1080.0],
            ui_scale: 1.0,
            description_size: [0.0, 0.0],
            filter_count: 11,
            scroll_wheel: 0,
            inventory_back: [255; 4],
            inter: &inter,
            book: &book,
            owned: &owned,
            available: &[0],
            env: &env,
            craft: CraftGate::default(),
            fits: &|_| true,
            guide: false,
            slot_points: None,
            record: &rec,
        };
        let mut st = CraftingUiState { hovered_grid: Some(0), ..Default::default() };
        let frame = SlotFrame {
            selected_item: 0,
            hotbar: 0,
            has_override: false,
            inventory_back: [255; 4],
            mouse_text_colour: 0,
            ess_scale: 1.0,
            g_fade: 255,
            disco: [0; 3],
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 0,
            mana_potion_delay: 0,
            item_ticks: 0,
        };
        let out = crafting_panel(&mut b, &a, &fonts, &TextInput::default(), &frame, &mut st, &input).unwrap();
        assert!(!out.drawn && !out.mouse_interface);
        assert_eq!(st.hovered_grid, None);
        assert!(st.seen.is_empty(), "a hidden window keeps no grid order");
    }

    /// The slot points of a visible window with recipe 0 shown (plan 71, 9c5b). Hand values: `ItemSlot.Draw` records
    /// `position + size * scale * 0.75` (ItemSlot.cs 2778-2781; `vector = value.Size() * inventoryScale`, cs 2483). The fixture
    /// backgrounds are 52 px; the grid draws at `GRID_SCALE` (3465 / 4095, so 52 * 3465 / 4095 = 44 exactly and 0.75 * 44 = 33),
    /// the result at 1.0 (39), the materials at 0.7 * num (num = 1 up to 11 materials: 52 * 0.7 * 0.75 = 27.3).
    fn points_input<'a>(
        inter: &'a [String],
        book: &'a RecipeBook,
        owned: &'a HashMap<i32, i32>,
        env: &'a Environment,
        available: &'a [usize],
        record: &'a dyn Fn(i32, i32) -> Result<ItemRecord, SlotDrawError>,
        points: Option<CraftSlotPoints>,
        mouse: [i32; 2],
    ) -> CraftingPanelInput<'a> {
        CraftingPanelInput {
            fits: &|_| true,
            guide: false,
            visible: true,
            mouse,
            mouse_left: false,
            mouse_left_release: false,
            mouse_right: false,
            mouse_right_release: false,
            ignore_mouse_interface: false,
            screen: [1920.0, 1080.0],
            ui_scale: 1.0,
            description_size: [0.0, 0.0],
            filter_count: 11,
            scroll_wheel: 0,
            inventory_back: [255; 4],
            inter,
            book,
            owned,
            available,
            env,
            craft: CraftGate::default(),
            slot_points: points,
            record,
        }
    }

    fn air_record(_: i32, _: i32) -> Result<ItemRecord, SlotDrawError> {
        Ok(ItemRecord::default())
    }

    fn frame() -> SlotFrame {
        SlotFrame {
            selected_item: 0,
            hotbar: 0,
            has_override: false,
            inventory_back: [255; 4],
            mouse_text_colour: 0,
            ess_scale: 1.0,
            g_fade: 255,
            disco: [0; 3],
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 0,
            mana_potion_delay: 0,
            item_ticks: 0,
        }
    }

    const GRID_OFFSET: f32 = 33.0;
    const RESULT_OFFSET: f32 = 39.0;

    #[test]
    fn the_grid_cell_point_is_the_current_point_only_for_the_hovered_cell_under_the_gamepad() {
        let fixed = CraftSlotPoints { grid: 3000, grid_current: 3001, grid_gamepad_highlight: true, result: 20000, material0: 20001 };
        assert_eq!(grid_slot_point(&fixed, true), 3001, "the hovered cell takes CurrentPoint (ItemSlot.cs 3103-3105)");
        assert_eq!(grid_slot_point(&fixed, false), 3000, "the other cells keep FANCY_UI0 + 0");
        let mouse = CraftSlotPoints { grid_gamepad_highlight: false, ..fixed };
        assert_eq!(grid_slot_point(&mouse, true), 3000, "no gamepad: the flag is false (NewCraftingUI.cs 67-68)");
    }

    #[test]
    fn the_slot_points_are_recorded_at_the_hand_positions_at_three_ui_scales() {
        let mut a = assets();
        a.add("Images/Inventory_Back24", 52, 52);
        let fonts = empty_fonts(&mut a);
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let book = RecipeBook::build().unwrap();
        let owned = HashMap::new();
        let env = Environment::default();
        let inter: Vec<String> = Vec::new();
        let pts = CraftSlotPoints { grid: 3000, grid_current: 3001, grid_gamepad_highlight: false, result: 20000, material0: 20001 };
        let mut st = CraftingUiState { selected: Some(0), ..Default::default() };
        let input = points_input(&inter, &book, &owned, &env, &[0], &air_record, Some(pts), [-1000, -1000]);
        let out = crafting_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &input).unwrap();

        let n = book.entries[0].ingredients.len().min(MAX_REQUIREMENTS);
        assert!(n >= 1 && n <= 11, "the fixture recipe has 1 to 11 materials, so num = 1 (got {n})");
        assert_eq!(out.link_points.len(), 2 + n, "one grid cell, the result, then the materials");

        let lay = grid_layout(&input, 0.0, 1);
        let cell = lay.cell_rect(0);
        let detail = detail_layout(lay.inner_origin, n);
        let mut want: Vec<(i32, [f32; 2])> = vec![(3000, [cell.x as f32 + GRID_OFFSET, cell.y as f32 + GRID_OFFSET])];
        want.push((20000, [detail.result[0] + RESULT_OFFSET, detail.result[1] + RESULT_OFFSET]));
        for (j, m) in detail.materials.iter().enumerate() {
            want.push((20001 + j as i32, [m.position[0] + 27.3, m.position[1] + 27.3]));
        }
        for (got, (id, pos)) in out.link_points.iter().zip(&want) {
            assert_eq!(got.id, *id);
            assert!((got.position[0] - pos[0]).abs() < 1e-3 && (got.position[1] - pos[1]).abs() < 1e-3, "id {id}: {:?} vs {pos:?}", got.position);
            for scale in [1.0f32, 1.5, 2.0] {
                let s = got.stored(scale);
                assert!((s[0] - pos[0] * scale).abs() < 1e-2 && (s[1] - pos[1] * scale).abs() < 1e-2, "id {id} at scale {scale}");
            }
        }
    }

    #[test]
    fn the_hovered_cell_records_the_current_point_under_the_gamepad_rule() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let book = RecipeBook::build().unwrap();
        let owned = HashMap::new();
        let env = Environment::default();
        let inter: Vec<String> = Vec::new();
        let pts = CraftSlotPoints { grid: 3000, grid_current: 3001, grid_gamepad_highlight: true, result: 20000, material0: 20001 };
        let lay = grid_layout(&points_input(&inter, &book, &owned, &env, &[0], &air_record, None, [0, 0]), 0.0, 1);
        let cell = lay.cell_rect(0);
        let hover = [cell.x + 5, cell.y + 5];
        let mut st = CraftingUiState::default();
        let input = points_input(&inter, &book, &owned, &env, &[0], &air_record, Some(pts), hover);
        let out = crafting_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &input).unwrap();
        assert_eq!(out.hovered_grid, Some(0));
        assert_eq!(out.link_points[0].id, 3001, "the hovered cell sets CurrentPoint");
        assert_eq!(out.link_points[0].position, [cell.x as f32 + GRID_OFFSET, cell.y as f32 + GRID_OFFSET]);
    }

    #[test]
    fn no_slot_points_means_no_records() {
        let mut a = assets();
        a.add("Images/Inventory_Back24", 52, 52);
        let fonts = empty_fonts(&mut a);
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let book = RecipeBook::build().unwrap();
        let owned = HashMap::new();
        let env = Environment::default();
        let inter: Vec<String> = Vec::new();
        let mut st = CraftingUiState { selected: Some(0), ..Default::default() };
        let input = points_input(&inter, &book, &owned, &env, &[0], &air_record, None, [-1000, -1000]);
        let out = crafting_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &input).unwrap();
        assert!(out.drawn);
        assert!(out.link_points.is_empty(), "None: the slots keep the id -1 and record nothing");
    }
}

#[cfg(test)]
mod craft_click_tests {
    use super::*;

    /// A gate for recipe 3, focused, with the guide slot empty and nothing blocking: the craft runs on a held left click.
    fn open() -> CraftGate {
        CraftGate { focus_recipe: Some(3), guide_air: true, allowed_to_craft: true, ..Default::default() }
    }

    #[test]
    fn a_held_click_on_the_focused_recipe_crafts_with_its_button() {
        assert_eq!(craft_click(3, true, true, &open()), Some(CraftClick { recipe: 3, button: 0 }));
        assert_eq!(craft_click(3, true, false, &open()), Some(CraftClick { recipe: 3, button: 1 }));
        assert_eq!(craft_click(3, false, false, &open()), None, "no button held, no craft");
    }

    #[test]
    fn an_unfocused_recipe_or_a_guide_item_does_not_craft() {
        assert_eq!(craft_click(4, true, true, &open()), None);
        let g = CraftGate { guide_air: false, ..open() };
        assert_eq!(craft_click(3, true, true, &g), None);
        let g = CraftGate { hover_override_click: true, ..open() };
        assert_eq!(craft_click(3, true, true, &g), None);
    }

    #[test]
    fn the_blocking_flags_and_the_split_stop_the_craft() {
        for g in [
            CraftGate { using_or_reusing: true, ..open() },
            CraftGate { locked_from_crafting: true, ..open() },
            CraftGate { prevent: true, ..open() },
            CraftGate { stack_split: 2, ..open() },
            CraftGate { allowed_to_craft: false, ..open() },
        ] {
            assert_eq!(craft_click(3, true, true, &g), None);
        }
    }

    #[test]
    fn another_recipe_being_crafted_or_a_stack_one_recipe_blocks_it() {
        let other = CraftGate { current: Some(7), ..open() };
        assert_eq!(craft_click(3, true, true, &other), None);
        let same = CraftGate { current: Some(3), ..open() };
        assert_eq!(craft_click(3, true, true, &same), Some(CraftClick { recipe: 3, button: 0 }));
        let one = CraftGate { current: Some(3), current_max_one: true, ..open() };
        assert_eq!(craft_click(3, true, true, &one), None, "flag4: the current recipe's result stacks to one");
    }
}
