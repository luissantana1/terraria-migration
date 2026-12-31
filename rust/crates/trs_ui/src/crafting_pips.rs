//! Plan 70, 8d6b-2: the pip list, the default inventory crafting view (CraftingUI.cs: `DrawRecipesList` 161-266, `DrawRecipesGrid`
//! 446-603 with the scrolling 572-603, the toggles `DrawGridToggle` 267-335 and `DrawCraftFromNearbyChestsToggle` 336-429, and the
//! gating of `Main.DrawInventory` 42584-42610 and 42627).
//!
//! Client-kept state (decision 73, no snapshot field, no bump, no input bit): `PipsState` (`Main.focusRecipe`, `Main.recStart`,
//! `Main.PipsFastScroll`, `CraftingUI.availableRecipeY`) and `CraftingToggles` (`Main.PipsUseGrid` and
//! `Player.Settings.CraftFromNearbyChests`). Everything that vanilla does outside this view (the setting's save, the new crafting
//! window's open and close, the gamepad page and point changes, the craft itself, the stack split cooldown) is returned as a
//! `PipsEvent` for the caller; nothing is performed here.
//!
//! NOT ported here (named in the 8d6b-2 status): the gamepad paths, the tooltip text (`MouseTextNoOverride`, `Lang`), the
//! `DoStatefulTickSound` hover sounds, the selected-page indicator (`Utils.DrawSelectedCraftingBarIndicator`), the filter's
//! description (`RecipeFilterHack`), the craft on a focused recipe's click (8d6c: returned as `PipsOut::craft_click`), and the
//! guide menu (8d6d).

use terraria_rs::item::recipe::{RecipeBook, MAX_RECIPES};
use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Dst, UiBatch};

use crate::coin::CoinDrawState;
use crate::crafting::{craft_click, CraftGate, MAX_REQUIREMENTS};
use crate::draw::Assets;
use crate::link_points::LinkPointOut;
use crate::slot::{draw_pip_slot, SlotDraw, SlotDrawError, SlotFrame};
use crate::textdraw::{draw_string, FontId, TextFonts, TextInput};

/// The pip list's slot context (`ItemSlot.Context.CraftingMaterial`).
const CONTEXT: i32 = 22;
/// `Recipe`-list step: `availableRecipeY[i] = 65 * i` at the start, and the snap moves by `65 / 10` per step (line 1-27).
const STEP: f32 = 65.0;
/// `GetItemSlotColors(middleY, 100f, ...)`: the fade-in width.
const FADE_IN: f32 = 100.0;
/// The smallest scale of a list entry (`inventoryScale` clamp), and the scale of every entry while a fast scroll runs.
const LIST_MIN_SCALE: f32 = 0.75;
/// The description's position (`new Vector2(76, 414 + adjY)`).
const DESCRIPTION_X: i32 = 76;
const DESCRIPTION_Y: i32 = 414;
/// The ingredients of the focused recipe: `(80 + j * 40, 380 + adjY)`, drawn at scale 0.6 (`inventoryScale = 0.6f`, line 210).
const INGREDIENT_X: i32 = 80;
const INGREDIENT_STEP_X: i32 = 40;
const INGREDIENT_Y: i32 = 380;
const INGREDIENT_SCALE: f32 = 0.6;
/// The grid: cells 42 apart at scale 0.75, from `(310, 340)`; the right reserve 280 and the bottom reserve 20 (lines 455-460).
pub const GRID_STEP: i32 = 42;
pub const GRID_SCALE: f32 = 0.75;
pub const GRID_ORIGIN: [i32; 2] = [310, 340];
const GRID_RIGHT_RESERVE: i32 = 280;
const GRID_BOTTOM_RESERVE: i32 = 20;
/// The scroll buttons: x 290, the up button at y 342, the down button 20 lower (lines 463-470).
const BUTTON_X: i32 = 290;
const BUTTON_UP_Y: i32 = 342;
const BUTTON_DOWN_DY: i32 = 20;
/// The toggles: x 94; the grid toggle at `(guide ? 300 : 450) + y`, the chest toggle 40 below it (Main.cs 42600-42603).
pub const TOGGLE_X: i32 = 94;
const TOGGLE_GRID_Y: i32 = 450;
const TOGGLE_GUIDE_Y: i32 = 300;
const TOGGLE_CHEST_DY: i32 = 40;
/// The gamepad offset of the list's y (`num52 -= 132`, Main.cs 42595).
const GAMEPAD_Y_OFFSET: i32 = 132;

/// The client-kept state of the pip list and the grid (decision 73).
#[derive(Clone, Debug, PartialEq)]
pub struct PipsState {
    /// `Main.focusRecipe`: the index into the available list (`Main.availableRecipe`) of the focused recipe.
    pub focus: usize,
    /// `Main.recStart`: the first grid cell's index in the available list.
    pub rec_start: i32,
    /// `Main.PipsFastScroll` (`recFastScroll`): the list jumps to the focus without the ease.
    pub fast_scroll: bool,
    /// `CraftingUI.availableRecipeY`: each entry's pixel offset from the focus (`Recipe.maxRecipes` entries; `65 * i` at the start).
    pub offsets: Vec<f32>,
    /// The focused recipe (a book index) of the last frame: `Recipe.TryRefocusingRecipe` keeps the focus on it when the list changes.
    pub recipe: Option<usize>,
    /// The craft of a held button.
    pub hold: CraftHold,
}

/// `Main._preventCraftingBecauseClickWasUsedToChangeFocusedRecipe` and `_currentRecipeBeingCrafted` (a book index): what the press of
/// the held button was for. The list and the crafting window share it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CraftHold {
    pub prevent: bool,
    pub current: Option<usize>,
}

impl CraftHold {
    /// The end of `HoverOverCraftingItemButton` (Main.cs 43198-43202): no button held.
    pub fn note(&mut self, held: bool) {
        if !held {
            *self = CraftHold::default();
        }
    }
}

impl Default for PipsState {
    fn default() -> Self {
        PipsState { focus: 0, rec_start: 0, fast_scroll: false, offsets: (0..MAX_RECIPES).map(|i| (STEP as i32 * i as i32) as f32).collect(), recipe: None, hold: CraftHold::default() }
    }
}

/// The two toggles' state (decision 73). `pips_use_grid` is `Main.PipsUseGrid` (false at the start); `craft_from_chests` is
/// `Player.Settings.CraftFromNearbyChests` (true at the start, `Player.cs` 355). The save of the setting is the managed side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftingToggles {
    pub pips_use_grid: bool,
    pub craft_from_chests: bool,
}

impl Default for CraftingToggles {
    fn default() -> Self {
        CraftingToggles { pips_use_grid: false, craft_from_chests: true }
    }
}

/// What the caller must do for vanilla's side effects that are not in this view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PipsEvent {
    /// `SoundEngine.PlaySound(12)`.
    Sound12,
    /// `Main.stackSplit = 15` (the focus click, `HoverOverCraftingItemButton`): the craft command's cooldown (8d6c).
    StackSplit15,
    /// `Main.TryChangePipsPage(Recipes)` changed the page (and set `PipsUseGrid` false): the managed page state.
    ChangePipsPage,
    /// `NewCraftingUI.Close(quiet: true, returnToInventory: true)` (the classic grid toggle).
    CloseNewCrafting,
    /// `NewCraftingUI.ToggleInInventory()` (the modern grid toggle).
    ToggleNewCrafting,
    /// `Player.Settings.CraftingGridControl` set to Classic (true) or Modern (false): the setting is managed.
    SetGridControlClassic(bool),
    /// `Player.Settings.CraftFromNearbyChests` flipped: `NewCraftingUI.RefreshGrid()` and `Main.SaveSettings()` (managed).
    CraftFromChestsChanged,
}

/// The result of one draw or one click.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PipsOut {
    /// `Main.LocalPlayer.mouseInterface = true`.
    pub mouse_interface: bool,
    /// The text under the pointer of a toggle (`MouseTextNoOverride`), by language key.
    pub hover_key: Option<&'static str>,
    /// `Main.craftingHide = true` (the tooltip's hide flag).
    pub craft_hide: bool,
    /// The recipe (book index) under the mouse: the tooltip's item (`HoverItem`).
    pub hovered_recipe: Option<usize>,
    /// The ingredient (position in the recipe) under the mouse: `SetRecipeMaterialDisplayName`'s item.
    pub hovered_material: Option<usize>,
    /// A press or a held button on the focused recipe's icon: the craft (`CraftingRequests.CraftItem`, 8d6c). Not performed here.
    pub craft_click: Option<usize>,
    /// The focused recipe was drawn with the gold background (`DrawGoldBGForCraftingMaterial`).
    pub gold: bool,
    /// `Main.mouseLeftRelease` / `mouseRightRelease` were set false by a click handled here.
    pub left_release_used: bool,
    pub right_release_used: bool,
    pub events: Vec<PipsEvent>,
    /// The gamepad points set by the toggles of this draw (plan 71, 9c5b): `SetPosition(point, (craftX, craftY))` (CraftingUI.cs
    /// 273, 338), the position unscaled. Empty for the list and the grid draws.
    pub link_points: Vec<LinkPointOut>,
}

/// The inputs of the list and the grid draws.
pub struct PipsInput<'a> {
    /// `Main.MouseScreen`.
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `Main.LocalPlayer.creativeInterface` (the list takes no hover then).
    pub creative_interface: bool,
    /// `PlayerInput.SettingsForUI.HighlightThingsForMouse`: the focused recipe gets the gold background.
    pub highlight_things_for_mouse: bool,
    /// `Main.inventoryBack` (the caller's colour; its alpha is the fade of the whole view).
    pub inventory_back: [u8; 4],
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen: [i32; 2],
    /// `Lang.inter` (English); `inter[25]` is the list's description.
    pub inter: &'a [String],
    pub book: &'a RecipeBook,
    /// `Main.availableRecipe` for this frame (`numAvailableRecipes` is its length).
    pub available: &'a [usize],
    /// The craft's gate: the caller's facts (`guide_air`, `using_or_reusing`, `locked_from_crafting`, `stack_split`, and `allowed_to_craft`
    /// for the focused recipe). The focus and the hold are the list's own.
    pub craft: CraftGate,
    /// The item record of a (type, stack) recipe item (the caller builds it with `item::defaults`).
    pub record: &'a dyn Fn(i32, i32) -> Result<ItemRecord, SlotDrawError>,
}

/// The entry of the list: its scale, its top-left corner, its background alpha and its light colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListEntry {
    pub scale: f32,
    pub position: [i32; 2],
    pub alpha: u8,
    pub light: [u8; 4],
}

/// `GetItemSlotColors` (CraftingUI.cs 358-369) with `fadeInValue` 100: the alpha before the list's `-50` (as a double, as vanilla)
/// and the light colour. Inside `middle_y - 100` the alpha is `Main.inventoryBack.A + 50` and the light is White.
pub fn item_slot_colors(back_a: u8, middle_y: i32, offset: f32) -> (f64, [u8; 4]) {
    let mut alpha = back_a as f64 + 50.0;
    let mut num = 255.0f64;
    let edge = middle_y as f32 - FADE_IN;
    if offset.abs() > edge {
        let k = FADE_IN - (offset.abs() - edge);
        alpha = (150.0f32 * k) as f64 * 0.01;
        num = (255.0f32 * k) as f64 * 0.01;
    }
    let light = num.clamp(0.0, 255.0) as u8;
    (alpha, [light, light, light, light])
}

/// The list entry at `offset` (`availableRecipeY[i]`), or `None` when `|offset| > middle_y` (the loop's skip). The scale is
/// `100 / (|offset| + 100)` clamped to 0.75 (and 0.75 while the fast scroll runs); the corner is `(46 - 26 s, 410 + offset s - 30 s + adjY)`
/// truncated as C# `(int)`; the alpha is the colour's alpha less 50 (clamped at 0).
pub fn list_entry(offset: f32, middle_y: i32, back_a: u8, adj_y: i32, fast: bool) -> Option<ListEntry> {
    if offset.abs() > middle_y as f32 {
        return None;
    }
    let mut scale = 100.0 / (offset.abs() + 100.0);
    if scale < LIST_MIN_SCALE {
        scale = LIST_MIN_SCALE;
    }
    if fast {
        scale = LIST_MIN_SCALE;
    }
    let x = (46.0f32 - 26.0 * scale) as i32;
    let y = (410.0f32 + offset * scale - 30.0 * scale + adj_y as f32) as i32;
    let (a, light) = item_slot_colors(back_a, middle_y, offset);
    let alpha = (a - 50.0).max(0.0).min(255.0) as u8;
    Some(ListEntry { scale, position: [x, y], alpha, light })
}

/// The ingredient `j`'s corner: `(80 + 40 j, 380 + adjY)`.
pub fn ingredient_position(j: usize, adj_y: i32) -> [i32; 2] {
    [INGREDIENT_X + INGREDIENT_STEP_X * j as i32, INGREDIENT_Y + adj_y]
}

/// The ingredients' background alpha: `num5 = (A + 50) - |focus offset| * 2`, then `-50` (clamped at 0). `None` when `num5` is exactly 0
/// before the `-50`: the loop stops there (CraftingUI.cs 232-258).
pub fn ingredient_alpha(back_a: u8, focus_offset: f32) -> Option<u8> {
    let n = (back_a as f32 + 50.0) - focus_offset.abs() * 2.0;
    if n == 0.0 {
        return None;
    }
    Some((n as f64 - 50.0).max(0.0).min(255.0) as u8)
}

/// The grid's cell counts for a screen: `(screenWidth - 310 - 280) / 42` per row and `(screenHeight - 340 - 20) / 42` per column.
pub fn grid_dims(screen: [i32; 2]) -> (i32, i32) {
    ((screen[0] - GRID_ORIGIN[0] - GRID_RIGHT_RESERVE) / GRID_STEP, (screen[1] - GRID_ORIGIN[1] - GRID_BOTTOM_RESERVE) / GRID_STEP)
}

/// Cell `k` of the grid (row-major, `per_row` cells a row): its top-left corner.
pub fn grid_cell(k: usize, per_row: i32) -> [i32; 2] {
    let k = k as i32;
    [GRID_ORIGIN[0] + (k % per_row) * GRID_STEP, GRID_ORIGIN[1] + (k / per_row) * GRID_STEP]
}

/// `recStart` clamped to the last page (DrawRecipesGrid 452-458): above `n - cells` it becomes `n - cells`, and not below 0.
pub fn grid_clamp_start(rec_start: i32, n: i32, cells: i32) -> i32 {
    let last = n - cells;
    if rec_start > last {
        last.max(0)
    } else {
        rec_start
    }
}

/// Whether the mouse is in `pos .. pos + size` (inclusive at both ends, as the draw's `<=` tests).
fn within(m: [i32; 2], pos: [i32; 2], size: [f32; 2]) -> bool {
    let (x, y) = (m[0] as f32, m[1] as f32);
    let (px, py) = (pos[0] as f32, pos[1] as f32);
    x >= px && x <= px + size[0] && y >= py && y <= py + size[1]
}

/// The toggles' hit box: the centre is 15 pixels each way, strict (`mouseX > x - 15 && mouseX < x + 15`).
fn toggle_hover(m: [i32; 2], pos: [i32; 2], ignore: bool) -> bool {
    m[0] > pos[0] - 15 && m[0] < pos[0] + 15 && m[1] > pos[1] - 15 && m[1] < pos[1] + 15 && !ignore
}

/// `Utils.MoveTowards`: the value moves toward the target by at most `max`.
fn move_towards(current: f32, target: f32, max: f32) -> f32 {
    if (target - current).abs() <= max {
        target
    } else {
        current + (target - current).signum() * max
    }
}

/// `HoverOverCraftingItemButton` (Main.cs 43144-43203) on the recipe at available index `i`. On the focused recipe a held button crafts
/// each time the split cooldown is over (returned as `craft_click`), but not with the press that focused it, nor when the press was
/// for another recipe. A click on another recipe focuses it (`StackSplit15`, the sound). `click` is the left or right press.
pub fn focus_click(st: &mut PipsState, i: usize, click: bool, held: bool, gate: &CraftGate, max_one: bool, out: &mut PipsOut, book_index: usize) {
    if st.focus == i && gate.guide_air {
        let g = CraftGate { focus_recipe: Some(book_index), prevent: st.hold.prevent, current: st.hold.current, current_max_one: max_one, ..*gate };
        if craft_click(book_index, held, true, &g).is_some() {
            st.hold.current = Some(book_index);
            out.craft_click = Some(book_index);
        }
    } else if click {
        st.focus = i;
        st.recipe = Some(book_index);
        st.hold.prevent = true;
        out.events.push(PipsEvent::StackSplit15);
        out.events.push(PipsEvent::Sound12);
    }
    st.hold.note(held);
}

impl PipsState {
    /// `Recipe.TryRefocusingRecipe` (Recipe.cs 477-495) and `CraftingUI.VisuallyRepositionRecipes`: the focus stays on its recipe when
    /// the list changed, at the same place on the screen; a recipe that left the list leaves the focus where it is, inside the list.
    pub fn refocus(&mut self, available: &[usize]) {
        let old = self.focus;
        if available.get(old).copied() != self.recipe {
            if let Some(i) = self.recipe.and_then(|r| available.iter().position(|&a| a == r)) {
                self.focus = i;
            }
        }
        self.focus = self.focus.min(available.len().saturating_sub(1));
        if self.focus != old && old < self.offsets.len() && self.focus < self.offsets.len() {
            self.offsets[self.focus] = self.offsets[old];
        }
        self.recipe = available.get(self.focus).copied().or(self.recipe);
    }

    /// `DrawInterface_Resources_ClearBuffs`: `recStart` goes to 0 when the grid is not shown.
    pub fn clear_buffs(&mut self, pips_use_grid: bool) {
        if !pips_use_grid {
            self.rec_start = 0;
        }
    }

    /// `CraftingUI.ScrollCraftingList`: the wheel moves the focus, clamped to the list (an empty list gives 0).
    pub fn scroll_focus(&mut self, wheel: i32, n: usize) {
        let hi = n as i32 - 1;
        let f = (self.focus as i32 + wheel).min(hi).max(0);
        self.focus = f as usize;
        self.recipe = None;
    }

    /// `CraftingUI.ScrollCraftingGrid(wheel, width)`: up moves `recStart` back by `width` (not below 0); down forward (sound 12), not
    /// past `n - width` (no lower clamp there, as vanilla).
    pub fn scroll_grid(&mut self, wheel: i32, width: i32, n: i32, out: &mut PipsOut) {
        if wheel < 0 {
            self.rec_start = (self.rec_start - width).max(0);
            return;
        }
        self.rec_start += width;
        out.events.push(PipsEvent::Sound12);
        if self.rec_start > n - width {
            self.rec_start = n - width;
        }
    }

    /// `DrawRecipes_AdjustRecipeOffsetSnappy` (CraftingUI.cs 396-428): the focus's offset eases to 0 (by 6.5 a step, or at once on a
    /// fast scroll), the others follow at `65` a step from it; the sound 12 when the snap crosses a step; the fast scroll ends when
    /// the focus was at 0. `n` is the list length.
    pub fn adjust_offsets(&mut self, n: usize, out: &mut PipsOut) {
        // Mods can have more recipes than vanilla has room for.
        for i in self.offsets.len()..n {
            self.offsets.push((STEP as i32 * i as i32) as f32);
        }
        if self.focus >= self.offsets.len() {
            return;
        }
        let num2 = self.offsets[self.focus];
        let mut original = num2 * 0.97;
        original = move_towards(original, 0.0, STEP / 10.0);
        if self.fast_scroll {
            original = 0.0;
        }
        self.offsets[self.focus] = original;
        if (num2 / STEP) as i32 != (original / STEP) as i32 {
            out.events.push(PipsEvent::Sound12);
        }
        for i in 0..n.min(self.offsets.len()) {
            self.offsets[i] = original + ((i as i32 - self.focus as i32) * STEP as i32) as f32;
        }
        if num2 == 0.0 {
            self.fast_scroll = false;
        }
    }
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn tex_size(assets: &Assets, name: &str) -> [f32; 2] {
    let t = assets.get(name);
    [t.size[0] as f32, t.size[1] as f32]
}

/// The click handling of one hovered list entry: `HoverOverCraftingItemButton` (the mouse is taken, the tooltip and the focus click).
fn hover_entry(st: &mut PipsState, inp: &PipsInput, i: usize, out: &mut PipsOut) -> Result<(), SlotDrawError> {
    out.mouse_interface = true;
    out.craft_hide = true;
    let r = inp.available[i];
    out.hovered_recipe = Some(r);
    let click = (inp.mouse_left_release && inp.mouse_left) || (inp.mouse_right_release && inp.mouse_right);
    let max_one = match st.hold.current.and_then(|c| inp.book.entries.get(c)) {
        Some(e) => (inp.record)(e.result.0, e.result.1)?.max_stack == 1,
        None => false,
    };
    focus_click(st, i, click, inp.mouse_left || inp.mouse_right, &inp.craft, max_one, out, r);
    Ok(())
}

/// `CraftingUI.DrawRecipesList` (161-266): the description, the snap of the offsets, then each recipe near the middle (its icon in
/// context 22, scaled and faded by its offset; the focused one gets the gold background when the setting is on), then the focused
/// recipe's ingredients (scale 0.6) with their hover. `adj_y` is `num52`, `middle_y` the list's middle (both caller values).
#[allow(clippy::too_many_arguments)]
pub fn draw_recipes_list(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    input_text: &TextInput,
    f: &SlotFrame,
    st: &mut PipsState,
    inp: &PipsInput,
    adj_y: i32,
    middle_y: i32,
    tip_colour: [u8; 4],
) -> Result<PipsOut, SlotDrawError> {
    let mut out = PipsOut::default();
    let n = inp.available.len();
    if n > 0 {
        let desc = inp.inter.get(25).map(String::as_str).unwrap_or("");
        draw_string(batch, fonts, FontId::MouseText, &utf16(desc), [DESCRIPTION_X as f32, (DESCRIPTION_Y + adj_y) as f32], tip_colour, [0.0, 0.0], [1.0, 1.0])?;
    }
    st.adjust_offsets(n, &mut out);
    let back = tex_size(assets, "Images/Inventory_Back");
    let back_a = inp.inventory_back[3];
    let mut lf = *f;
    let ignore = inp.ignore_mouse_interface;
    for i in 0..n.min(st.offsets.len()) {
        let Some(e) = list_entry(st.offsets[i], middle_y, back_a, adj_y, st.fast_scroll) else { continue };
        let size = [back[0] * e.scale, back[1] * e.scale];
        if !inp.creative_interface && within(inp.mouse, e.position, size) && !ignore {
            hover_entry(st, inp, i, &mut out)?;
        }
        // The focused entry: the gold background (CraftingUI.cs 209-212, consumed by its own draw).
        let gold = i == st.focus && inp.highlight_things_for_mouse;
        let r = inp.available[i];
        let entry = &inp.book.entries[r];
        let rec = (inp.record)(entry.result.0, entry.result.1)?;
        lf.inventory_back = [e.alpha; 4];
        let d = SlotDraw {
            link_point_id: -1,
            item: rec,
            color: [0; 4],
            context: CONTEXT,
            slot: i as i32,
            position: [e.position[0] as f32, e.position[1] as f32],
            light: e.light,
            scale: e.scale,
            count: -1,
            animated: crate::slot::item_animated(rec.type_),
            pulse: 0,
            glow: Default::default(),
        };
        draw_pip_slot(batch, assets, fonts, &lf, &d, &CoinDrawState::default(), input_text, gold)?;
        if gold {
            out.gold = true;
        }
    }
    // The ingredients of the focused recipe (vanilla reads `availableRecipe[focusRecipe]`; a focus past the list is not drawn here).
    if n == 0 || st.focus >= n {
        return Ok(out);
    }
    let entry = &inp.book.entries[inp.available[st.focus]];
    let focus_offset = st.offsets[st.focus];
    for (j, &(t, stack)) in entry.ingredients.iter().enumerate().take(MAX_REQUIREMENTS) {
        let Some(a) = ingredient_alpha(back_a, focus_offset) else { break };
        let pos = ingredient_position(j, adj_y);
        let size = [back[0] * INGREDIENT_SCALE, back[1] * INGREDIENT_SCALE];
        if within(inp.mouse, pos, size) && !ignore {
            out.craft_hide = true;
            out.mouse_interface = true;
            out.hovered_material = Some(j);
        }
        let rec = (inp.record)(t, stack)?;
        lf.inventory_back = [a; 4];
        let d = SlotDraw {
            link_point_id: -1,
            item: rec,
            color: [0; 4],
            context: CONTEXT,
            slot: j as i32,
            position: [pos[0] as f32, pos[1] as f32],
            light: [0; 4],
            scale: INGREDIENT_SCALE,
            count: -1,
            animated: crate::slot::item_animated(rec.type_),
            pulse: 0,
            glow: Default::default(),
        };
        draw_pip_slot(batch, assets, fonts, &lf, &d, &CoinDrawState::default(), input_text, false)?;
    }
    Ok(out)
}

/// `CraftingUI.DrawRecipesGrid` (446-603): the page buttons (up at `recStart > 0`, down while more pages follow; a click moves a page
/// and is a sound 12), then the cells from `recStart` (a click focuses the recipe, turns the grid off and fast-scrolls the list).
pub fn draw_recipes_grid(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    input_text: &TextInput,
    f: &SlotFrame,
    st: &mut PipsState,
    toggles: &mut CraftingToggles,
    inp: &PipsInput,
) -> Result<PipsOut, SlotDrawError> {
    let mut out = PipsOut::default();
    let n = inp.available.len() as i32;
    let (per_row, per_col) = grid_dims(inp.screen);
    let cells = per_row * per_col;
    st.rec_start = grid_clamp_start(st.rec_start, n, cells);
    let ignore = inp.ignore_mouse_interface;
    let mut left_release = inp.mouse_left_release;
    let colour = [200, 200, 200, 200];

    // The up button (recStart > 0): a click moves back one row of cells.
    if st.rec_start > 0 {
        let pos = [BUTTON_X, BUTTON_UP_Y];
        let size = tex_size(assets, "Images/RecUp");
        if within(inp.mouse, pos, size) && !ignore {
            out.mouse_interface = true;
            if left_release && inp.mouse_left {
                st.rec_start = (st.rec_start - per_row).max(0);
                out.events.push(PipsEvent::Sound12);
                left_release = false;
                out.left_release_used = true;
            }
        }
        let t = assets.get("Images/RecUp");
        batch.draw(t.id, t.size, None, Dst::Pos([pos[0] as f32, pos[1] as f32]), colour, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }
    // The down button (more pages follow): a click moves forward, not past the last full page.
    if st.rec_start < n - cells {
        let pos = [BUTTON_X, BUTTON_UP_Y + BUTTON_DOWN_DY];
        let size = tex_size(assets, "Images/RecDown");
        if within(inp.mouse, pos, size) && !ignore {
            out.mouse_interface = true;
            if left_release && inp.mouse_left {
                st.rec_start += per_row;
                out.events.push(PipsEvent::Sound12);
                if st.rec_start > n - per_row {
                    st.rec_start = n - per_row;
                }
                left_release = false;
                out.left_release_used = true;
            }
        }
        let t = assets.get("Images/RecDown");
        batch.draw(t.id, t.size, None, Dst::Pos([pos[0] as f32, pos[1] as f32]), colour, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }

    let back = tex_size(assets, "Images/Inventory_Back");
    let back_a = inp.inventory_back[3];
    let mut lf = *f;
    let ignore = inp.ignore_mouse_interface;
    for k in 0..cells.max(0) as usize {
        let i = st.rec_start + k as i32;
        if i < 0 || i >= n {
            break;
        }
        let i = i as usize;
        let pos = grid_cell(k, per_row);
        if within(inp.mouse, pos, [back[0] * GRID_SCALE, back[1] * GRID_SCALE]) && !ignore {
            out.mouse_interface = true;
            let r = inp.available[i];
            if left_release && inp.mouse_left {
                st.focus = i;
                st.recipe = Some(r);
                st.fast_scroll = true;
                toggles.pips_use_grid = false;
                out.events.push(PipsEvent::Sound12);
                left_release = false;
                out.left_release_used = true;
            }
            out.craft_hide = true;
            out.hovered_recipe = Some(r);
        }
        let entry = &inp.book.entries[inp.available[i]];
        let rec = (inp.record)(entry.result.0, entry.result.1)?;
        lf.inventory_back = [back_a; 4];
        let d = SlotDraw {
            link_point_id: -1,
            item: rec,
            color: [0; 4],
            context: CONTEXT,
            slot: k as i32,
            position: [pos[0] as f32, pos[1] as f32],
            light: [0; 4],
            scale: GRID_SCALE,
            count: -1,
            animated: crate::slot::item_animated(rec.type_),
            pulse: 0,
            glow: Default::default(),
        };
        draw_pip_slot(batch, assets, fonts, &lf, &d, &CoinDrawState::default(), input_text, false)?;
    }
    Ok(out)
}

/// The input of the grid toggle (`DrawGridToggle`, CraftingUI.cs 267-335).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridToggleIn {
    /// The gamepad point of the toggle (`gamepadPointId`: 11001 in the pip list, 20030 in the new window).
    pub point_id: i32,
    pub mouse: [i32; 2],
    /// `(craftX, craftY)` (the gate's position).
    pub pos: [i32; 2],
    pub ignore_mouse_interface: bool,
    /// `Main.PipsCurrentPage == Recipes`.
    pub page_recipes: bool,
    /// `NewCraftingUI.Visible`.
    pub new_visible: bool,
    /// `Player.Settings.CraftingGridControl == Classic`.
    pub classic: bool,
    pub mouse_left: bool,
    pub left_release: bool,
    pub mouse_right: bool,
    pub right_release: bool,
}

/// The input of the craft-from-chests toggle (`DrawCraftFromNearbyChestsToggle`, CraftingUI.cs 336-429).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestToggleIn {
    /// The gamepad point of the toggle (`gamepadPointId`: 11003 in the pip list, 20031 in the new window).
    pub point_id: i32,
    pub mouse: [i32; 2],
    pub pos: [i32; 2],
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub left_release: bool,
}

impl CraftingToggles {
    /// `DrawGridToggle`'s click and frame. The sprite frame (`CraftToggle[n]`, 0 to 5) is read before the click, as vanilla draws
    /// first: the base is 2 (4 while the new window is visible, 0 when the recipe grid is on), plus 1 when hovered. The click:
    /// a page change when not on the recipes page (`TryChangePipsPage`, which turns the grid off); else classic toggles the grid and
    /// closes the new window, modern turns the grid off and toggles the new window (`ToggleInInventory`). A right release flips the
    /// grid control (managed). Returns the frame and the result.
    pub fn grid_toggle(&mut self, t: &GridToggleIn) -> (usize, PipsOut) {
        let mut out = PipsOut::default();
        // `UILinkPointNavigator.SetPosition(gamepadPointId, new Vector2(craftX, craftY))` (CraftingUI.cs 273), before the hover.
        out.link_points.push(LinkPointOut { id: t.point_id, position: [t.pos[0] as f32, t.pos[1] as f32] });
        let hover = toggle_hover(t.mouse, t.pos, t.ignore_mouse_interface);
        let mut base = 2usize;
        if t.new_visible {
            base = 4;
        }
        if t.page_recipes && self.pips_use_grid {
            base = 0;
        }
        let frame = base + hover as usize;
        if hover {
            out.hover_key = Some(if t.classic { "GameUI.CraftingWindowClassicTip" } else { "GameUI.CraftingWindowTip" });
            out.mouse_interface = true;
            if t.mouse_left && t.left_release {
                if !t.page_recipes {
                    out.events.push(PipsEvent::ChangePipsPage);
                    self.pips_use_grid = false;
                } else {
                    if t.classic {
                        out.events.push(PipsEvent::CloseNewCrafting);
                        self.pips_use_grid = !self.pips_use_grid;
                    } else {
                        self.pips_use_grid = false;
                        out.events.push(PipsEvent::ToggleNewCrafting);
                    }
                    out.left_release_used = true;
                }
                out.events.push(PipsEvent::Sound12);
            }
            if t.mouse_right && t.right_release {
                out.right_release_used = true;
                out.events.push(PipsEvent::Sound12);
                out.events.push(PipsEvent::SetGridControlClassic(!t.classic));
            }
        }
        (frame, out)
    }

    /// `DrawCraftFromNearbyChestsToggle`'s click and frame: `2 - 2 * setting + hover` (the setting on gives 0 and 1, off gives 2 and 3).
    /// A left click flips the setting (managed side: refresh and save) and plays sound 12; the release is not consumed (vanilla).
    pub fn chest_toggle(&mut self, t: &ChestToggleIn) -> (usize, PipsOut) {
        let mut out = PipsOut::default();
        // `UILinkPointNavigator.SetPosition(gamepadPointId, new Vector2(toggleNearbyX, toggleNearbyY))` (CraftingUI.cs 338).
        out.link_points.push(LinkPointOut { id: t.point_id, position: [t.pos[0] as f32, t.pos[1] as f32] });
        let hover = toggle_hover(t.mouse, t.pos, t.ignore_mouse_interface);
        let frame = (if self.craft_from_chests { 0 } else { 2 }) + hover as usize;
        if hover {
            out.hover_key = Some(if self.craft_from_chests { "GameUI.CraftFromNearbyChestsOn" } else { "GameUI.CraftFromNearbyChestsOff" });
            out.mouse_interface = true;
            if t.mouse_left && t.left_release {
                self.craft_from_chests = !self.craft_from_chests;
                out.events.push(PipsEvent::CraftFromChestsChanged);
                out.events.push(PipsEvent::Sound12);
            }
        }
        (frame, out)
    }
}

/// Draws one toggle sprite (`Images/UI/Craft_Toggle_n` or `Images/UI/ChestCraft_n`) centred on `pos`, at scale 1, as vanilla.
pub fn draw_toggle_sprite(batch: &mut UiBatch, assets: &Assets, name: &str, pos: [i32; 2], frame: usize) -> Result<(), SlotDrawError> {
    draw_toggle_texture(batch, assets, &format!("{name}_{frame}"), pos)
}

/// A toggle sprite by its full texture name (the caller's literal names, for the static sheet list), at its centre.
pub fn draw_toggle_texture(batch: &mut UiBatch, assets: &Assets, full_name: &str, pos: [i32; 2]) -> Result<(), SlotDrawError> {
    let t = assets.get(full_name);
    let origin = [t.size[0] as f32 / 2.0, t.size[1] as f32 / 2.0];
    batch.draw(t.id, t.size, None, Dst::Pos([pos[0] as f32, pos[1] as f32]), [255; 4], 0.0, origin, [1.0, 1.0], 0, 0.0)?;
    Ok(())
}

/// `Utils.DrawSelectedCraftingBarIndicator`: the glowing line under the toggle of the page that is shown.
pub fn draw_selected_indicator(batch: &mut UiBatch, assets: &Assets, pos: [i32; 2]) -> Result<(), SlotDrawError> {
    let t = assets.get(crate::map_pylons::BLACK_TILE);
    let gold = crate::sliders::OUR_FAVORITE_COLOR;
    for n in (1..=16).rev() {
        let c = crate::draw::color_mul(gold, (1.0 - n as f32 / 16.0) * 0.6);
        batch.draw_rect(t.id, t.size, None, [pos[0] - 16, pos[1] + 16 - n, 32, 2], c)?;
    }
    batch.draw_rect(t.id, t.size, None, [pos[0] - 16, pos[1] + 16, 32, 4], gold)?;
    Ok(())
}

/// The inputs of the gate (Main.cs 42584-42610 and 42627): the state of the new window, the menus, the page, and the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipsGateIn {
    /// `NewCraftingUI.Visible`.
    pub new_visible: bool,
    pub in_reforge_menu: bool,
    /// `Main.LocalPlayer.tileEntityAnchor.InUse`.
    pub tile_entity_in_use: bool,
    /// `flag9`: `CreativeMenu.Enabled && !CreativeMenu.Blocked`.
    pub creative_menu_open: bool,
    /// `Main.PipsCurrentPage == Recipes`.
    pub page_recipes: bool,
    pub in_guide_craft_menu: bool,
    pub pips_use_grid: bool,
    pub chest_or_shop_visible: bool,
    /// `PlayerInput.UsingGamepad || PlayerInput.SteamDeckIsUsed`.
    pub gamepad: bool,
    /// `num52`: the caller's y of the block.
    pub num52: i32,
}

/// Which pieces the frame draws (the result of the gate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipsGate {
    /// `NewCraftingUI.DrawUI` (the window draws instead of the pip block).
    pub new_ui: bool,
    /// `CraftingUI.DrawRecipesList` (the pip block and `InPipCrafting`).
    pub list: bool,
    /// `InPipCrafting`: the recipes page, or the guide menu on another page.
    pub in_pip_crafting: bool,
    /// The grid toggle's position (drawn in the pip block, whatever the page).
    pub grid_toggle: Option<[i32; 2]>,
    /// The craft-from-chests toggle's position (the pip block, not the guide menu, while `InPipCrafting`).
    pub chest_toggle: Option<[i32; 2]>,
    /// `DrawRecipesGrid`: `PipsUseGrid` and not the creative menu (it does not look at the new window: vanilla draws both then).
    pub grid: bool,
    /// The y after the gamepad offset (`num52 -= 132` in the pip block only).
    pub num52: i32,
}

/// The gate of the inventory's crafting views, as Main.cs draws them.
pub fn pips_gate(i: &PipsGateIn) -> PipsGate {
    let in_pip = if i.page_recipes { true } else { i.in_guide_craft_menu };
    let mut g = PipsGate { new_ui: i.new_visible, list: false, in_pip_crafting: in_pip, grid_toggle: None, chest_toggle: None, grid: false, num52: i.num52 };
    if !i.new_visible && !i.in_reforge_menu && !i.tile_entity_in_use && !i.creative_menu_open {
        g.list = in_pip;
        if !i.in_guide_craft_menu && !i.chest_or_shop_visible && i.gamepad {
            g.num52 -= GAMEPAD_Y_OFFSET;
        }
        let grid_y = (if i.in_guide_craft_menu { TOGGLE_GUIDE_Y } else { TOGGLE_GRID_Y }) + g.num52;
        g.grid_toggle = Some([TOGGLE_X, grid_y]);
        if !i.in_guide_craft_menu && in_pip {
            g.chest_toggle = Some([TOGGLE_X, grid_y + TOGGLE_CHEST_DY]);
        }
    }
    g.grid = i.pips_use_grid && !i.creative_menu_open && in_pip;
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate_in() -> PipsGateIn {
        PipsGateIn {
            new_visible: false,
            in_reforge_menu: false,
            tile_entity_in_use: false,
            creative_menu_open: false,
            page_recipes: true,
            in_guide_craft_menu: false,
            pips_use_grid: false,
            chest_or_shop_visible: false,
            gamepad: false,
            num52: 0,
        }
    }

    fn toggle_in(mouse: [i32; 2], pos: [i32; 2]) -> GridToggleIn {
        GridToggleIn {
            point_id: 11001,
            mouse,
            pos,
            ignore_mouse_interface: false,
            page_recipes: true,
            new_visible: false,
            classic: true,
            mouse_left: false,
            left_release: false,
            mouse_right: false,
            right_release: false,
        }
    }

    #[test]
    fn list_entry_at_the_focus_is_full_size_at_the_top_corner() {
        let e = list_entry(0.0, 300, 255, 0, false).unwrap();
        assert_eq!(e.scale, 1.0);
        assert_eq!(e.position, [20, 380]);
        assert_eq!(e.alpha, 255);
        assert_eq!(e.light, [255; 4]);
    }

    #[test]
    fn list_entry_one_step_away_is_clamped_to_the_minimum_scale() {
        // 100 / (65 + 100) = 0.606 is below 0.75, so the scale is 0.75: x = 46 - 19.5 = 26.5 -> 26; y = 410 + 48.75 - 22.5 = 436.25 -> 436.
        let e = list_entry(65.0, 300, 255, 0, false).unwrap();
        assert_eq!(e.scale, 0.75);
        assert_eq!(e.position, [26, 436]);
    }

    #[test]
    fn a_fast_scroll_draws_every_entry_at_the_minimum_scale_and_adjy_moves_it() {
        assert_eq!(list_entry(0.0, 300, 255, 0, true).unwrap().scale, 0.75);
        // y = 410 + 0 - 22.5 + 10 = 397.5 -> 397.
        assert_eq!(list_entry(0.0, 300, 255, 10, true).unwrap().position, [26, 397]);
    }

    #[test]
    fn list_entry_past_the_middle_is_skipped_and_the_fade_is_at_the_edge() {
        assert!(list_entry(301.0, 300, 255, 0, false).is_none());
        // Offset 250 with middle 300: edge 200, k = 100 - (250 - 200) = 50; light 255 * 50 * 0.01 = 127.5 -> 127; alpha 150*50*0.01 - 50 = 25.
        let e = list_entry(250.0, 300, 255, 0, false).unwrap();
        assert_eq!(e.light, [127; 4]);
        assert_eq!(e.alpha, 25);
    }

    #[test]
    fn ingredient_slots_sit_on_a_row_forty_apart_and_stop_at_zero_alpha() {
        assert_eq!(ingredient_position(0, 0), [80, 380]);
        assert_eq!(ingredient_position(2, 10), [160, 390]);
        assert_eq!(ingredient_alpha(255, 0.0), Some(255));
        assert_eq!(ingredient_alpha(0, 25.0), None, "num5 = 50 - 50 = 0 stops the loop");
        assert_eq!(ingredient_alpha(0, 0.0), Some(0));
    }

    #[test]
    fn grid_cells_are_row_major_at_the_origin_and_fit_the_screen() {
        // 1920 x 1080: (1920 - 310 - 280) / 42 = 31 per row; (1080 - 340 - 20) / 42 = 17 rows.
        assert_eq!(grid_dims([1920, 1080]), (31, 17));
        assert_eq!(grid_cell(0, 31), [310, 340]);
        assert_eq!(grid_cell(31, 31), [310, 382]);
        assert_eq!(grid_cell(32, 31), [352, 382]);
    }

    #[test]
    fn grid_start_clamps_to_the_last_page_and_not_below_zero() {
        assert_eq!(grid_clamp_start(600, 1000, 527), 473);
        assert_eq!(grid_clamp_start(5, 10, 527), 0);
        assert_eq!(grid_clamp_start(100, 1000, 527), 100);
    }

    #[test]
    fn the_focus_moves_by_the_wheel_and_stays_in_the_list() {
        let mut st = PipsState::default();
        st.scroll_focus(5, 3);
        assert_eq!(st.focus, 2);
        st.scroll_focus(-9, 3);
        assert_eq!(st.focus, 0);
        st.scroll_focus(1, 0);
        assert_eq!(st.focus, 0, "an empty list keeps the focus at 0");
    }

    #[test]
    fn the_grid_scroll_moves_a_page_with_a_sound_down_and_clamps() {
        let mut st = PipsState { rec_start: 10, ..Default::default() };
        let mut out = PipsOut::default();
        st.scroll_grid(-1, 31, 50, &mut out);
        assert_eq!(st.rec_start, 0);
        assert!(out.events.is_empty(), "up is silent");
        st.scroll_grid(1, 31, 50, &mut out);
        assert_eq!(st.rec_start, 19, "down from 0 would be 31, clamped to n - width");
        st.scroll_grid(1, 31, 50, &mut out);
        assert_eq!(st.rec_start, 19, "down stays at n - width");
        assert_eq!(out.events, vec![PipsEvent::Sound12, PipsEvent::Sound12]);
    }

    #[test]
    fn the_snap_eases_the_focus_to_zero_and_sounds_across_a_step() {
        let mut st = PipsState { focus: 2, ..Default::default() };
        let mut out = PipsOut::default();
        st.adjust_offsets(4, &mut out);
        // 130 * 0.97 = 126.1; move_towards by 6.5 gives 119.6. The step changes from 2 to 1, so a sound.
        assert!((st.offsets[2] - 119.6).abs() < 0.01, "focus offset {}", st.offsets[2]);
        assert!((st.offsets[0] - (119.6 - 130.0)).abs() < 0.01);
        assert_eq!(out.events, vec![PipsEvent::Sound12]);
        assert!(!st.fast_scroll);
    }

    #[test]
    fn a_fast_scroll_snaps_at_once_and_ends_when_the_focus_is_at_zero() {
        let mut st = PipsState { focus: 0, fast_scroll: true, ..Default::default() };
        let mut out = PipsOut::default();
        st.adjust_offsets(3, &mut out);
        assert_eq!(st.offsets[0], 0.0);
        assert_eq!(st.offsets[1], 65.0);
        assert!(!st.fast_scroll, "the focus was at 0, so the fast scroll ends");
    }

    fn open() -> CraftGate {
        CraftGate { guide_air: true, allowed_to_craft: true, ..CraftGate::default() }
    }

    #[test]
    fn a_click_on_another_recipe_focuses_it_and_only_the_next_press_crafts() {
        let mut st = PipsState::default();
        let mut out = PipsOut::default();
        focus_click(&mut st, 2, true, true, &open(), false, &mut out, 7);
        assert_eq!((st.focus, st.recipe), (2, Some(7)));
        assert_eq!(out.events, vec![PipsEvent::StackSplit15, PipsEvent::Sound12]);
        focus_click(&mut st, 2, false, true, &open(), false, &mut out, 7);
        assert_eq!(out.craft_click, None, "the press that focused it does not craft");
        focus_click(&mut st, 2, false, false, &open(), false, &mut out, 7);
        focus_click(&mut st, 2, true, true, &open(), false, &mut out, 7);
        assert_eq!(out.craft_click, Some(7));
        let mut none = PipsOut::default();
        focus_click(&mut st, 0, false, false, &open(), false, &mut none, 3);
        assert_eq!((st.focus, none.events.len(), none.craft_click), (2, 0, None), "a hover alone changes nothing");
    }

    #[test]
    fn a_held_button_crafts_whenever_the_cooldown_is_over() {
        let mut st = PipsState::default();
        let crafts = |st: &mut PipsState, split: i32, max_one: bool, recipe: usize| {
            let mut out = PipsOut::default();
            focus_click(st, 0, false, true, &CraftGate { stack_split: split, ..open() }, max_one, &mut out, recipe);
            out.craft_click.is_some()
        };
        assert!(crafts(&mut st, 0, false, 7));
        assert!(!crafts(&mut st, 2, false, 7), "the cooldown runs");
        assert!(crafts(&mut st, 1, false, 7), "held: again");
        assert!(!crafts(&mut st, 1, true, 7), "an item that does not stack is made once a press");
        assert!(!crafts(&mut st, 1, false, 8), "the press was for another recipe");
    }

    #[test]
    fn the_focus_stays_on_its_recipe_when_the_list_changes() {
        let mut st = PipsState { focus: 2, ..Default::default() };
        st.offsets = vec![-130.0, -65.0, 0.0, 65.0];
        st.refocus(&[4, 5, 9, 12]);
        assert_eq!((st.focus, st.recipe), (2, Some(9)));
        st.refocus(&[5, 9, 12]);
        assert_eq!((st.focus, st.recipe, st.offsets[1]), (1, Some(9), 0.0));
        st.refocus(&[5]);
        assert_eq!((st.focus, st.recipe), (0, Some(5)), "the recipe is gone: the focus stays inside the list");
        st.refocus(&[]);
        assert_eq!(st.focus, 0);
    }

    #[test]
    fn the_gate_draws_the_pip_block_on_the_recipes_page() {
        let g = pips_gate(&gate_in());
        assert!(g.list && g.in_pip_crafting && !g.new_ui && !g.grid);
        assert_eq!(g.grid_toggle, Some([94, 450]));
        assert_eq!(g.chest_toggle, Some([94, 490]));
    }

    #[test]
    fn the_gate_with_the_grid_on_draws_the_grid_and_keeps_the_list_block() {
        let g = pips_gate(&PipsGateIn { pips_use_grid: true, ..gate_in() });
        assert!(g.grid && g.list);
    }

    #[test]
    fn the_gate_on_the_guide_menu_moves_the_toggles_up() {
        let g = pips_gate(&PipsGateIn { page_recipes: false, in_guide_craft_menu: true, ..gate_in() });
        assert!(g.list && g.in_pip_crafting);
        assert_eq!(g.grid_toggle, Some([94, 300]));
        assert_eq!(g.chest_toggle, None, "the craft-from-chests toggle is not in the guide menu");
    }

    #[test]
    fn the_gate_off_the_page_draws_no_list_but_keeps_the_grid_toggle() {
        let g = pips_gate(&PipsGateIn { page_recipes: false, ..gate_in() });
        assert!(!g.list && !g.in_pip_crafting && !g.grid);
        assert_eq!(g.grid_toggle, Some([94, 450]));
        assert_eq!(g.chest_toggle, None);
    }

    #[test]
    fn the_gate_with_the_new_window_or_a_menu_open_draws_no_pip_block() {
        let new = pips_gate(&PipsGateIn { new_visible: true, ..gate_in() });
        assert!(new.new_ui && !new.list && new.grid_toggle.is_none());
        let reforge = pips_gate(&PipsGateIn { in_reforge_menu: true, ..gate_in() });
        assert!(!reforge.list && reforge.grid_toggle.is_none());
        let creative = pips_gate(&PipsGateIn { creative_menu_open: true, pips_use_grid: true, ..gate_in() });
        assert!(!creative.list && !creative.grid);
        // The grid block does not look at the new window (vanilla draws both then).
        let both = pips_gate(&PipsGateIn { new_visible: true, pips_use_grid: true, ..gate_in() });
        assert!(both.new_ui && both.grid);
    }

    #[test]
    fn the_gamepad_moves_the_list_block_up_only_outside_the_guide_and_shops() {
        let g = pips_gate(&PipsGateIn { gamepad: true, num52: 10, ..gate_in() });
        assert_eq!(g.num52, -122);
        assert_eq!(g.grid_toggle, Some([94, 450 - 122]));
        let shop = pips_gate(&PipsGateIn { gamepad: true, chest_or_shop_visible: true, num52: 10, ..gate_in() });
        assert_eq!(shop.num52, 10);
    }

    #[test]
    fn the_grid_toggle_frame_follows_the_state_before_the_click() {
        let mut t = CraftingToggles::default();
        assert_eq!(t.grid_toggle(&toggle_in([0, 0], [94, 450])).0, 2, "grid off: base 2");
        t.pips_use_grid = true;
        assert_eq!(t.grid_toggle(&toggle_in([0, 0], [94, 450])).0, 0, "grid on on the page: base 0");
        assert_eq!(t.grid_toggle(&toggle_in([94, 450], [94, 450])).0, 1, "hover adds 1");
        let visible = GridToggleIn { new_visible: true, ..toggle_in([0, 0], [94, 450]) };
        t.pips_use_grid = false;
        assert_eq!(t.grid_toggle(&visible).0, 4, "the new window visible: base 4");
    }

    #[test]
    fn a_classic_click_closes_the_new_window_and_flips_the_grid() {
        let mut t = CraftingToggles::default();
        let click = GridToggleIn { mouse_left: true, left_release: true, ..toggle_in([94, 450], [94, 450]) };
        let (_, out) = t.grid_toggle(&click);
        assert!(t.pips_use_grid);
        assert_eq!(out.events, vec![PipsEvent::CloseNewCrafting, PipsEvent::Sound12]);
        assert!(out.left_release_used && out.mouse_interface);
    }

    #[test]
    fn a_modern_click_turns_the_grid_off_and_toggles_the_new_window() {
        let mut t = CraftingToggles { pips_use_grid: true, craft_from_chests: true };
        let click = GridToggleIn { classic: false, mouse_left: true, left_release: true, ..toggle_in([94, 450], [94, 450]) };
        let (_, out) = t.grid_toggle(&click);
        assert!(!t.pips_use_grid);
        assert_eq!(out.events, vec![PipsEvent::ToggleNewCrafting, PipsEvent::Sound12]);
    }

    #[test]
    fn a_click_off_the_recipes_page_changes_the_page_and_keeps_the_release() {
        let mut t = CraftingToggles { pips_use_grid: true, craft_from_chests: true };
        let click = GridToggleIn { page_recipes: false, mouse_left: true, left_release: true, ..toggle_in([94, 450], [94, 450]) };
        let (_, out) = t.grid_toggle(&click);
        assert!(!t.pips_use_grid);
        assert_eq!(out.events, vec![PipsEvent::ChangePipsPage, PipsEvent::Sound12]);
        assert!(!out.left_release_used, "TryChangePipsPage changed the page, so the release stays");
    }

    #[test]
    fn a_right_click_flips_the_grid_control_and_a_hover_outside_does_nothing() {
        let mut t = CraftingToggles::default();
        let right = GridToggleIn { mouse_right: true, right_release: true, classic: true, ..toggle_in([94, 450], [94, 450]) };
        let (_, out) = t.grid_toggle(&right);
        assert_eq!(out.events, vec![PipsEvent::Sound12, PipsEvent::SetGridControlClassic(false)]);
        assert!(out.right_release_used);
        // Strictly inside 15 pixels: 15 away is outside.
        let edge = GridToggleIn { mouse_left: true, left_release: true, ..toggle_in([109, 450], [94, 450]) };
        let (_, none) = t.grid_toggle(&edge);
        assert!(none.events.is_empty() && !none.mouse_interface);
        assert!(!t.pips_use_grid);
    }

    #[test]
    fn the_chest_toggle_flips_the_setting_and_keeps_the_release() {
        let mut t = CraftingToggles::default();
        assert!(t.craft_from_chests, "the setting starts on");
        let (frame, _) = t.chest_toggle(&ChestToggleIn { point_id: 11003, mouse: [0, 0], pos: [94, 490], ignore_mouse_interface: false, mouse_left: false, left_release: false });
        assert_eq!(frame, 0);
        let click = ChestToggleIn { point_id: 11003, mouse: [94, 490], pos: [94, 490], ignore_mouse_interface: false, mouse_left: true, left_release: true };
        let (frame, out) = t.chest_toggle(&click);
        assert!(!t.craft_from_chests);
        assert_eq!(frame, 1, "the frame is read before the click: on, hovered");
        assert_eq!(out.events, vec![PipsEvent::CraftFromChestsChanged, PipsEvent::Sound12]);
        assert!(!out.left_release_used);
        let (off_frame, _) = t.chest_toggle(&ChestToggleIn { point_id: 11003, mouse: [0, 0], pos: [94, 490], ignore_mouse_interface: true, mouse_left: false, left_release: false });
        assert_eq!(off_frame, 2, "the setting off gives frames 2 and 3");
    }

    /// `SetPosition(gamepadPointId, new Vector2(craftX, craftY))` (CraftingUI.cs 273) and the craft-from-chests one (338): the
    /// pip list's grid toggle is at (94, 450) with point 11001 (Main.cs 42617, the gate test above), the chests' toggle at
    /// (94, 490) with 11003 (Main.cs 42620, `num67 + 40`). The new window's toggles are (42, 285) for 20030 and (82, 285) for
    /// 20031 (NewCraftingUI.cs 491-498: `num2` 42, `+ 40` for the chests). Positions are not multiplied by `UIScale`.
    #[test]
    fn the_toggles_record_their_unscaled_positions_at_three_ui_scales() {
        let mut t = CraftingToggles::default();
        let (_, grid) = t.grid_toggle(&toggle_in([0, 0], [94, 450]));
        assert_eq!(grid.link_points, vec![LinkPointOut { id: 11001, position: [94.0, 450.0] }]);
        let (_, chest) = t.chest_toggle(&ChestToggleIn { point_id: 11003, mouse: [0, 0], pos: [94, 490], ignore_mouse_interface: false, mouse_left: false, left_release: false });
        assert_eq!(chest.link_points, vec![LinkPointOut { id: 11003, position: [94.0, 490.0] }]);
        let (_, new_grid) = t.grid_toggle(&GridToggleIn { point_id: 20030, ..toggle_in([0, 0], [42, 285]) });
        assert_eq!(new_grid.link_points, vec![LinkPointOut { id: 20030, position: [42.0, 285.0] }]);
        let (_, new_chest) = t.chest_toggle(&ChestToggleIn { point_id: 20031, mouse: [0, 0], pos: [82, 285], ignore_mouse_interface: false, mouse_left: false, left_release: false });
        assert_eq!(new_chest.link_points, vec![LinkPointOut { id: 20031, position: [82.0, 285.0] }]);
        for (p, want) in [(grid.link_points[0], [94.0f32, 450.0]), (chest.link_points[0], [94.0, 490.0])] {
            assert_eq!(p.stored(1.5), [want[0] * 1.5, want[1] * 1.5]);
            assert_eq!(p.stored(2.0), [want[0] * 2.0, want[1] * 2.0]);
        }
    }

    /// Ignored; the E3c dump of the two toggles (group 2 probe, `LinkPointScaleProbe3.cs` "toggles": craftX 1000, craftY 300,
    /// toggleNearbyX 1000, toggleNearbyY 340, mouse at (0, 0)). Run with `TRS_LINKPOINT3_DUMP=<file> cargo test --release --lib
    /// -p trs_ui -- --ignored write_toggle_dump`. Prints the `[lp] scale=<s> id=<id> pos=<x>,<y>` lines of the probe.
    #[test]
    #[ignore]
    fn write_toggle_dump() {
        let Ok(path) = std::env::var("TRS_LINKPOINT3_DUMP") else { return };
        let mut text = String::new();
        for s in [1.0f32, 1.5, 2.0] {
            let mut t = CraftingToggles::default();
            let (_, grid) = t.grid_toggle(&GridToggleIn { point_id: 11001, ..toggle_in([0, 0], [1000, 300]) });
            let (_, chest) = t.chest_toggle(&ChestToggleIn { point_id: 11003, mouse: [0, 0], pos: [1000, 340], ignore_mouse_interface: false, mouse_left: false, left_release: false });
            for p in grid.link_points.iter().chain(chest.link_points.iter()) {
                let q = p.stored(s);
                text.push_str(&format!("[lp] scale={} id={} pos={},{}\n", s, p.id, q[0], q[1]));
            }
        }
        std::fs::write(path, text).unwrap();
    }
}
