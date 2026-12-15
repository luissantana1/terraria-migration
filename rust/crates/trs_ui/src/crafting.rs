//! Plan 70, 8d6a: the crafting window's recipe grid and the selected recipe's detail (NewCraftingUI.cs: the grid class 46-95,
//! `DrawChildren` 397-456 and `DrawRecipeSlot`/`HandleCraftSlot` 457-530). Read-only except the selection click (client-kept, no
//! command): the craft click (`CraftingRequests.CraftItem`, Main.cs 43180) is 8d6c.
//!
//! NOT ported here (the window's element tree, decision 73 and the 8d6a status): the panel and search bar geometry, the filters,
//! the scroll bar and wheel, the grid's cell layout (`UIDynamicItemCollection`), the grid highlight of the selected cell
//! (`DrawSelectionHighlightForGridSlot`, ItemSlot.cs 2355), the gold background of the crafting material (`DrawGoldBGForCraftingMaterial`),
//! the gamepad path, the guide menu (8d6d) and the toggles (8d6b). The caller gives the positions (`CraftingPanelInput`).

use std::collections::HashMap;

use terraria_rs::item::recipe::RecipeBook;
use terraria_rs::item::recipe_avail::{available_item_count, player_meets_environment, Environment, Missing};
use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Dst, UiBatch};

use crate::coin::CoinDrawState;
use crate::draw::Assets;
use crate::slot::{draw_inventory_slot, SlotDraw, SlotDrawError, SlotFrame};
use crate::textdraw::{draw_colored_string_shadow, FontId, TextFonts, TextInput};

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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CraftingUiState {
    pub selected: Option<usize>,
    pub seen: Vec<usize>,
    pub scroll_row: i32,
    pub hovered_grid: Option<usize>,
    pub hovered_result: bool,
    pub hovered_material: Option<usize>,
}

impl CraftingUiState {
    /// `NewCraftingUI.ResetRecipes` (Visible-independent): the grid empties and the selection goes with it (the next `UpdateContents`
    /// finds no entry for it); the scroll returns to the top. Vanilla calls it on a search or filter change and on a guide item change.
    pub fn reset(&mut self) {
        self.seen.clear();
        self.selected = None;
        self.scroll_row = 0;
        self.hovered_grid = None;
        self.hovered_result = false;
        self.hovered_material = None;
    }

    /// `NewCraftingUI.UpdateContents` (lines 672-700): each available recipe, in `Main.availableRecipe` order, joins the grid the first
    /// time it is seen (no filter in this part: every recipe fits). A selection that is not in the grid is dropped.
    pub fn note_available(&mut self, available: &[usize]) {
        for &r in available {
            if !self.seen.contains(&r) {
                self.seen.push(r);
            }
        }
        if let Some(s) = self.selected {
            if !self.seen.contains(&s) {
                self.selected = None;
            }
        }
    }
}

/// The grid of recipe cells, as the caller lays it out (the element layout is not ported): `columns` by `rows` cells of `step` pixels
/// from `origin`, each drawn at `scale`. The scroll row is the first visible row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLayout {
    pub origin: [f32; 2],
    pub columns: usize,
    pub rows: usize,
    pub step: [f32; 2],
    pub scale: f32,
}

impl GridLayout {
    /// The top-left corner of the cell at `cell` (0 is the first visible cell, row-major).
    pub fn cell_position(&self, cell: usize) -> [f32; 2] {
        let cols = self.columns.max(1);
        let (c, r) = (cell % cols, cell / cols);
        [self.origin[0] + c as f32 * self.step[0], self.origin[1] + r as f32 * self.step[1]]
    }
}

/// The grid's indices (into `CraftingUiState::seen`) that are visible at `scroll_row`.
pub fn visible_range(total: usize, scroll_row: i32, grid: &GridLayout) -> std::ops::Range<usize> {
    let cols = grid.columns.max(1);
    let start = (scroll_row.max(0) as usize).saturating_mul(cols).min(total);
    let end = (start + cols * grid.rows).min(total);
    start..end
}

/// The scroll row clamped to `0 ..= (total rows - visible rows)`, with no scroll when everything fits.
pub fn clamp_scroll(scroll_row: i32, total: usize, grid: &GridLayout) -> i32 {
    let cols = grid.columns.max(1);
    let total_rows = total.div_ceil(cols);
    let max = total_rows.saturating_sub(grid.rows) as i32;
    scroll_row.clamp(0, max)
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
    /// The window's rectangle `(x, y, w, h)`: the mouse interface is taken inside it (`IsMouseHovering`).
    pub panel: [f32; 4],
    /// `GetInnerDimensions().TopLeft` of the window (the caller's layout).
    pub inner_origin: [f32; 2],
    /// The description text's corner (the UIText inside the search bar, the caller's layout).
    pub description_position: [f32; 2],
    pub inter: &'a [String],
    pub book: &'a RecipeBook,
    /// `Recipe.GetAvailableItemCount` values (`owned_for_player`, recipe_avail.rs).
    pub owned: &'a HashMap<i32, i32>,
    /// `Main.availableRecipe` for this frame (`Recipe.UpdateRecipeList`, recipe_avail.rs).
    pub available: &'a [usize],
    /// The environment of the local player (for the missing-conditions list of an unavailable recipe).
    pub env: &'a Environment,
    pub grid: GridLayout,
    pub record: &'a dyn Fn(i32, i32) -> ItemRecord,
}

/// What one draw reports back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CraftingPanelOut {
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
}

fn hit(m: [i32; 2], pos: [f32; 2], size: [f32; 2]) -> bool {
    let (x, y) = (m[0] as f32, m[1] as f32);
    x >= pos[0] && x < pos[0] + size[0] && y >= pos[1] && y < pos[1] + size[1]
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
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
    let [mx, my] = input.mouse;
    let p = input.panel;
    if (mx as f32) >= p[0] && (mx as f32) < p[0] + p[2] && (my as f32) >= p[1] && (my as f32) < p[1] + p[3] {
        // `IsMouseHovering` on the window takes the mouse (vanilla does not check `IgnoreMouseInterface` here).
        out.mouse_interface = true;
    }
    state.note_available(input.available);
    state.scroll_row = clamp_scroll(state.scroll_row, state.seen.len(), &input.grid);

    let desc = input.inter.get(25).map(String::as_str).unwrap_or("");
    draw_colored_string_shadow(batch, fonts, FontId::MouseText, &utf16(desc), input.description_position, WHITE, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 1.0)?;

    // The grid: each visible cell is `ItemSlot.Draw` in context 41, light White when available (else disabled); hover and the click
    // select it (HandleCraftSlot: a click on an entry that is not the selected one selects it).
    let back = assets.get("Images/Inventory_Back");
    let gs = input.grid.scale;
    let (bw, bh) = (back.size[0] as f32 * gs, back.size[1] as f32 * gs);
    let click = (input.mouse_left && input.mouse_left_release) || (input.mouse_right && input.mouse_right_release);
    let range = visible_range(state.seen.len(), state.scroll_row, &input.grid);
    let mut hovered_grid = None;
    for (cell, k) in range.enumerate() {
        let r = state.seen[k];
        let entry = &input.book.entries[r];
        let avail = input.available.contains(&r);
        let pos = input.grid.cell_position(cell);
        if hit(input.mouse, pos, [bw, bh]) {
            hovered_grid = Some(r);
            if click && state.selected != Some(r) {
                state.selected = Some(r);
                out.select_sound = true;
            }
        }
        let rec = (input.record)(entry.result.0, entry.result.1);
        let d = SlotDraw {
            item: rec,
            color: [0; 4],
            context: GRID_CONTEXT,
            slot: k as i32,
            position: pos,
            light: if avail { WHITE } else { DISABLED_SLOT_COLOR },
            scale: gs,
            count: -1,
            animated: false,
            pulse: 0,
            glow: Default::default(),
        };
        draw_inventory_slot(batch, assets, fonts, f, &d, &CoinDrawState::default(), input_text)?;
    }
    out.hovered_grid = hovered_grid;

    // The detail: the hovered cell, else the selection (read after the grid, so a click this frame shows).
    let shown = hovered_grid.or(state.selected);
    out.shown = shown;
    if let Some(r) = shown {
        let entry = &input.book.entries[r];
        let avail = input.available.contains(&r);
        let layout = detail_layout(input.inner_origin, entry.ingredients.len().min(MAX_REQUIREMENTS));
        let light = if avail { WHITE } else { DISABLED_SLOT_COLOR };

        let rec = (input.record)(entry.result.0, entry.result.1);
        let d = SlotDraw {
            item: rec,
            color: [0; 4],
            context: RESULT_CONTEXT,
            slot: 0,
            position: layout.result,
            light,
            scale: 1.0,
            count: -1,
            animated: false,
            pulse: 0,
            glow: Default::default(),
        };
        draw_inventory_slot(batch, assets, fonts, f, &d, &CoinDrawState::default(), input_text)?;
        if hit(input.mouse, layout.result, [back.size[0] as f32, back.size[1] as f32]) {
            out.hovered_result = true;
        }
        let arrow = assets.get("Images/UI/Craft");
        batch.draw(arrow.id, arrow.size, None, Dst::Pos(layout.craft_arrow), WHITE, 0.0, [0.0, 0.0], [CRAFT_ARROW_SCALE, CRAFT_ARROW_SCALE], 0, 0.0)?;

        for (j, (m, &(t, stack))) in layout.materials.iter().zip(entry.ingredients.iter()).enumerate() {
            let key = input.book.lookups[r][j].key;
            let owned_n = available_item_count(key, input.owned);
            let enough = owned_n >= stack;
            let mrec = (input.record)(t, stack);
            let md = SlotDraw {
                item: mrec,
                color: [0; 4],
                context: MATERIAL_CONTEXT,
                slot: j as i32,
                position: m.position,
                light: if enough { WHITE } else { DISABLED_SLOT_COLOR },
                scale: m.scale,
                count: -1,
                animated: false,
                pulse: 0,
                glow: Default::default(),
            };
            draw_inventory_slot(batch, assets, fonts, f, &md, &CoinDrawState::default(), input_text)?;
            if hit(input.mouse, m.position, [back.size[0] as f32 * m.scale, back.size[1] as f32 * m.scale]) {
                out.hovered_material = Some(j);
            }
            // DrawOwnedItemCount: "999+" above 999; green when enough, else red.
            let text = if owned_n > 999 { "999+".to_string() } else { owned_n.to_string() };
            let colour = if enough { ENOUGH_COLOR } else { SHORT_COLOR };
            draw_colored_string_shadow(batch, fonts, FontId::ItemStack, &utf16(&text), m.owned_position, colour, 0.0, [0.0, 0.0], [m.owned_scale, m.owned_scale], -1.0, 1.0)?;
        }

        if !avail {
            let mut missing = Vec::new();
            player_meets_environment(entry, input.env, Some(&mut missing));
            out.missing = missing;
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

    fn grid() -> GridLayout {
        GridLayout { origin: [100.0, 200.0], columns: 4, rows: 2, step: [56.0, 56.0], scale: 0.75 }
    }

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
    fn scroll_clamps_to_the_rows_that_do_not_fit() {
        let g = grid();
        // 10 recipes, 4 columns: 3 rows, 2 visible, so the scroll goes to row 1 at most.
        assert_eq!(clamp_scroll(5, 10, &g), 1);
        assert_eq!(clamp_scroll(-3, 10, &g), 0);
        assert_eq!(clamp_scroll(2, 4, &g), 0, "everything fits: no scroll");
        assert_eq!(visible_range(10, 1, &g), 4..10);
        assert_eq!(visible_range(10, 0, &g), 0..8);
    }

    #[test]
    fn grid_cells_are_row_major_from_the_origin() {
        let g = grid();
        assert_eq!(g.cell_position(0), [100.0, 200.0]);
        assert_eq!(g.cell_position(5), [156.0, 256.0]);
    }

    #[test]
    fn first_seen_order_is_kept_across_frames_and_reset_clears_it() {
        let mut s = CraftingUiState::default();
        s.note_available(&[7, 3, 9]);
        s.note_available(&[3, 12]);
        s.note_available(&[9]);
        assert_eq!(s.seen, vec![7, 3, 9, 12], "a recipe keeps its first place; a new one goes to the end");
        s.selected = Some(3);
        s.scroll_row = 1;
        s.reset();
        assert!(s.seen.is_empty() && s.selected.is_none() && s.scroll_row == 0);
    }

    #[test]
    fn selection_is_dropped_when_it_leaves_the_grid() {
        let mut s = CraftingUiState { selected: Some(5), ..Default::default() };
        s.note_available(&[1, 2]);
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
        let glyph = a.add("Images/UI/Glyphs_0", 1, 1);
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
        for n in ["Images/Inventory_Back", "Images/Inventory_Back18", "Images/UI/Craft", "Images/Trash", "Images/Inventory_Back9", "Images/Inventory_Back7", "Images/Inventory_Back5", "Images/Inventory_Back2", "Images/Inventory_Back6", "Images/Inventory_Back19", "Images/Inventory_Back10", "Images/Inventory_Back13", "Images/Inventory_Back21", "Images/Inventory_Back15", "Images/Inventory_Back20", "Images/Coin_0"] {
            a.add(n, 52, 52);
        }
        a.add("Images/UI/Glyphs_0", 1, 1);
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
            r
        };
        let input = CraftingPanelInput {
            visible: false,
            mouse: [0, 0],
            mouse_left: false,
            mouse_left_release: false,
            mouse_right: false,
            mouse_right_release: false,
            ignore_mouse_interface: false,
            panel: [0.0, 0.0, 10.0, 10.0],
            inner_origin: [0.0, 0.0],
            description_position: [0.0, 0.0],
            inter: &inter,
            book: &book,
            owned: &owned,
            available: &[0],
            env: &env,
            grid: grid(),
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
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 0,
            mana_potion_delay: 0,
        };
        let out = crafting_panel(&mut b, &a, &fonts, &TextInput::default(), &frame, &mut st, &input).unwrap();
        assert!(!out.drawn && !out.mouse_interface);
        assert_eq!(st.hovered_grid, None);
        assert!(st.seen.is_empty(), "a hidden window keeps no grid order");
    }
}
