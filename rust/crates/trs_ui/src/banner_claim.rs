//! Plan 72, 10a.6 item B1: the banner claim window's logic (`BannerClaimingUI`, pristine `UI/BannerClaimingUI.cs`): the list of
//! claimable banners, the focus and its eased offset, the row placement and fade, the hover and click, and the claim request with
//! its stack limiter (`ItemSlot.HandleItemPickupAction`, `ItemSlot.cs` 1989-2011), plus the grid toggle button (`DrawGridToggle`).
//!
//! Like the other panels here (`reforge_panel`), the window reports data and out events; the caller draws the rows with its item
//! slot draw and plays the sounds. Nothing here reads a global: the mouse, the stack split, the carried item and the texture size
//! are inputs, and the state that vanilla keeps in `BannerClaimingUI` fields is in [`BannerClaimState`].
//!
//! Inputs from the host: the banner block (plan 72, 10a.6 side block 2: `claimableBanners` and `newBanner`, both from
//! `trs_client::host_link::HostBanners`), `BannerSystem.BannerToItem` ([`banner_tables::banner_to_item`]).
//!
//! Not here (owed, named in plan 72 "10a.6 close-out"): the GRID (`DrawBannersGrid`, pristine 330-510: the 42-pixel grid, the
//! scroll buttons and their hover), the drawing itself (the item slot's background, the frame and the stack number), the sound
//! playback, `Main.TryChangePipsPage` (the toggle reports the click; the caller changes the page and flips `use_grid`), the
//! title text (the caller draws `title_pos` with `GameUI.BannersTitle`), the MouseText (`GameUI.BannersWindow`) and the
//! `UILinkPointNavigator` shortcuts.

use crate::banner_tables::banner_to_item;

/// `(float)i - offset` times this is the row's horizontal displacement, `num2` (BannerClaimingUI.cs 80).
pub const ROW_SPACING: f32 = 65.0;
/// `GetItemSlotColors`' `fadeInValue` (BannerClaimingUI.cs 80: `100f`).
pub const FADE_IN: f32 = 100.0;
/// The rows' minimum scale (`inventoryScale < 0.75` gives 0.75, BannerClaimingUI.cs 86-87).
pub const MIN_SCALE: f32 = 0.75;
/// `MathHelper.Lerp(offset, focus, 0.03f)` (BannerClaimingUI.cs 183), then `Utils.MoveTowards(..., 0.1f)`.
pub const LERP_AMOUNT: f32 = 0.03;
pub const MOVE_AMOUNT: f32 = 0.1;
/// `SoundEngine.PlaySound(12)` when the focus eases to a new whole row (BannerClaimingUI.cs 186) and the grid toggle (`12`, 282).
pub const SOUND_MOVE: i32 = 12;
/// `SoundEngine.PlaySound(7)` when a claim request is sent (BannerClaimingUI.cs 226).
pub const SOUND_CLAIM: i32 = 7;

/// One claimable banner (`Entry`, BannerClaimingUI.cs 13-19): the banner index, its item type and the claimable count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BannerEntry {
    pub index: i32,
    pub item: i32,
    pub stack: i32,
}

/// The window's fields that persist across frames (`_focusedElementIndex`, `_currentElementOffset`, `_bannerStackRequestLimiter`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BannerClaimState {
    pub focus: i32,
    pub offset: f32,
    /// -1 after a focus change (the next press does not claim), 0 when idle, else the stack still to request.
    pub limiter: i32,
}

impl Default for BannerClaimState {
    fn default() -> Self {
        Self { focus: 0, offset: 0.0, limiter: 0 }
    }
}

/// `UpdateAndGetClaimableItemsCount` (BannerClaimingUI.cs 352-372): the banners with a claimable count above zero, in index order
/// from 1 (index 0 is never listed). `item` is `BannerToItem(i)` (the generated table; a banner with no answer maps to 0, which the
/// C# never reaches for the banners the counts can be above zero for).
pub fn squash(counts: &[u16]) -> Vec<BannerEntry> {
    counts
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, &c)| c > 0)
        .map(|(i, &c)| BannerEntry { index: i as i32, item: banner_to_item(i as i32).unwrap_or(0), stack: c as i32 })
        .collect()
}

/// `Utils.Clamp` for the focus and the offset (BannerClaimingUI.cs 64-65 clamp both to `[0, count - 1]`).
fn clamp_f(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// `Utils.MoveTowards` (Utils.cs 1872-1886): steps `original` by `amount` towards `target`, not past it.
pub fn move_towards(original: f32, target: f32, amount: f32) -> f32 {
    if original == target {
        return target;
    }
    let num = if target - original > 0.0 { 1.0 } else { -1.0 };
    let num2 = original + amount * num;
    let s = if target - num2 > 0.0 {
        1.0
    } else if target - num2 < 0.0 {
        -1.0
    } else {
        0.0
    };
    if s != num {
        return target;
    }
    num2
}

/// `DrawBannersList_Move` (BannerClaimingUI.cs 176-188): clamps the focus and the offset to the list, eases the offset towards the
/// focus, and returns whether the whole row number changed (the caller plays [`SOUND_MOVE`]). `count` is the list length (at least 1).
pub fn step_move(st: &mut BannerClaimState, count: usize) -> bool {
    let hi = count as i32 - 1;
    st.focus = st.focus.clamp(0, hi.max(0));
    st.offset = clamp_f(st.offset, 0.0, (count as f32 - 1.0).max(0.0));
    let before = st.offset as i32;
    st.offset = st.offset + (st.focus as f32 - st.offset) * LERP_AMOUNT;
    st.offset = move_towards(st.offset, st.focus as f32, MOVE_AMOUNT);
    before != st.offset as i32
}

/// Where and how one row is drawn (BannerClaimingUI.cs 91-117, 137-170).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowPlace {
    /// `num3` (the slot's left edge) and `num4` (its top edge), both truncated to whole pixels as the C# `(int)` casts do.
    pub x: i32,
    pub y: i32,
    /// `inventoryScale`: `100 / (|num2| + 100)`, at least [`MIN_SCALE`].
    pub scale: f32,
    /// `inventoryAlpha` after the row's `-= 50` (clamped at 0): the background's alpha byte.
    pub back_alpha: u8,
    /// `inventoryColor`'s channel (`num`, the item's tint): the faded value of the row.
    pub tint: u8,
    /// `num2`: the row's horizontal displacement from the focus (0 for the focused row, where a click claims).
    pub displacement: f32,
}

/// `GetItemSlotColors` (BannerClaimingUI.cs 232-243) with the caller's `inventoryBack.A`: returns (alpha, tint) before the row's
/// `-= 50`. The fade starts when `|offset|` passes `middle_y - FADE_IN`.
fn slot_colors(offset: f32, middle_y: i32, back_a: u8) -> (f64, f64) {
    let mut alpha = back_a as f64 + 50.0;
    let mut num = 255.0f64;
    let edge = middle_y as f32 - FADE_IN;
    if offset.abs() > edge {
        let k = FADE_IN - (offset.abs() - edge);
        alpha = (150.0f32 * k) as f64 * 0.01;
        num = (255.0f32 * k) as f64 * 0.01;
    }
    (alpha, num)
}

/// The placement of row `i` for the eased `offset` (BannerClaimingUI.cs 91-117), or `None` when the row is off the window
/// (`|num2| > middle_y`). `adj_y` is the caller's vertical offset (`adjY`), `back_a` the `inventoryBack` alpha.
pub fn row_place(i: usize, offset: f32, middle_y: i32, adj_y: i32, back_a: u8) -> Option<RowPlace> {
    let num2 = (i as f32 - offset) * ROW_SPACING;
    if num2.abs() > middle_y as f32 {
        return None;
    }
    let mut scale = 100.0f32 / (num2.abs() + 100.0);
    if scale < MIN_SCALE {
        scale = MIN_SCALE;
    }
    let (alpha, num) = slot_colors(num2, middle_y, back_a);
    let x = (46.0f32 - 26.0f32 * scale) as i32;
    let y = (410.0f32 + num2 * scale - 30.0f32 * scale + adj_y as f32) as i32;
    let back = (alpha - 50.0).max(0.0);
    Some(RowPlace { x, y, scale, back_alpha: back.min(255.0) as u8, tint: num.clamp(0.0, 255.0) as u8, displacement: num2 })
}

/// What the caller tells the list about the mouse, the stack split and the carried item for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListInput {
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub mouse_left: bool,
    pub mouse_right: bool,
    pub mouse_left_release: bool,
    pub mouse_right_release: bool,
    /// `Main.LocalPlayer.creativeInterface` (the hover is ignored while the creative interface is open).
    pub creative_interface: bool,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `Main.mouseItem.IsAir`, and its type when it is not air.
    pub mouse_item_air: bool,
    pub mouse_item_type: i32,
    /// `Main.stackSplit` and `Main.superFastStack` (the claim amount is `min(superFastStack + 1, limiter)`).
    pub stack_split: i32,
    pub super_fast_stack: i32,
    /// `Main.PipsFastScroll` (the offset jumps to the focus once, then the flag is cleared by the caller).
    pub fast_scroll: bool,
    /// `inventoryBack.A` (the caller's background alpha for the frame).
    pub back_alpha: u8,
    /// `TextureAssets.InventoryBack` width and height (the hover box is the texture scaled by the row's scale).
    pub back_w: i32,
    pub back_h: i32,
    pub middle_y: i32,
    pub adj_y: i32,
    /// `PlayerInput.SettingsForUI.HighlightThingsForMouse`.
    pub highlight_for_mouse: bool,
}

/// One row to draw: the placement, the banner, its highlight (`ItemSlot.DrawNewAndShinyHighlightOverride`) and whether it has the
/// focus (`ItemSlot.DrawGoldBGForCraftingMaterial` when the highlight setting is on).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawRow {
    pub place: RowPlace,
    pub entry: BannerEntry,
    pub focused: bool,
    /// `IsNewBanner(index)` and not the gold background of the focus: the caller draws the new-and-shiny highlight.
    pub new_highlight: bool,
}

/// What the frame's list asks of the caller.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ListOut {
    /// `BannerSystem.ClearNewBanner(index)` for the row under the mouse (set on every hover, as vanilla does).
    pub hover_clear_new: Option<i32>,
    /// `ItemSlot.MouseHover(value, 35)` on the row under the mouse: the item type for the tooltip.
    pub hover_item: Option<i32>,
    /// `Main.craftingHide = true` and `mouseInterface = true` (the hover took the mouse).
    pub craft_hide: bool,
    pub mouse_interface: bool,
    /// The claim request (banner index, amount), `BannerSystem.RequestBannerClaim` (the caller sends kind 25 with it).
    pub claim: Option<(i32, i32)>,
    /// `Main.stackSplit` refresh (`RefreshStackSplitCooldown`) after a claim.
    pub refresh_stack_split: bool,
    /// Sounds in the order vanilla plays them.
    pub sounds: Vec<i32>,
    /// `BannerSystem.AnyNewClaimableBanners = false` (every list draw clears it).
    pub clear_any_new: bool,
    /// Where the title goes: `(76, 414 + adjY)` (`GameUI.BannersTitle`).
    pub title_pos: (i32, i32),
}

/// `ItemSlot.HandleItemPickupAction` for the banner entry (ItemSlot.cs 1989-2011): `Some(amount)` when a request is made, and the
/// limiter is updated in place. The request is made only when the carried item is air or the same type, the stack split is not
/// in use and the limiter is not -1.
fn pickup_action(limiter: &mut i32, e: &BannerEntry, input: &ListInput) -> Option<i32> {
    if !input.mouse_item_air && e.item != input.mouse_item_type {
        return None;
    }
    let flag = *limiter == -1;
    if (input.stack_split > 1) | flag {
        return None;
    }
    if *limiter == 0 {
        *limiter = e.stack;
    }
    let num = (input.super_fast_stack + 1).min(*limiter);
    *limiter -= num;
    if *limiter == 0 {
        *limiter = -1;
    }
    Some(num)
}

/// `DrawBannersList` (BannerClaimingUI.cs 89-174) for the claimable entries: moves the focus, places the rows, runs the hover and the
/// click exactly in vanilla's order (the focus is compared with the row before a click changes it), and returns the rows to draw
/// and the out events. With no entries, nothing is drawn and the caller switches to the recipes page (`Main.TryChangePipsPage`).
/// `new_banner[i]` is `BannerSystem.IsNewBanner(i)` (the banner block's bits; an index past the slice is not new). The hover
/// reports the clear through [`ListOut::hover_clear_new`]; the caller applies it to the banner block.
pub fn draw_list(st: &mut BannerClaimState, entries: &[BannerEntry], new_banner: &[bool], input: &ListInput) -> (Vec<DrawRow>, ListOut) {
    let mut out = ListOut { clear_any_new: true, title_pos: (76, 414 + input.adj_y), ..ListOut::default() };
    let n = entries.len();
    if n == 0 {
        return (Vec::new(), out);
    }
    if step_move(st, n) {
        out.sounds.push(SOUND_MOVE);
    }
    if input.fast_scroll {
        st.offset = st.focus as f32;
    }
    let flag = input.mouse_left || input.mouse_right;
    if !flag {
        st.limiter = 0;
    }
    let mut rows = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let Some(place) = row_place(i, st.offset, input.middle_y, input.adj_y, input.back_alpha) else {
            continue;
        };
        let hit = !input.creative_interface
            && input.mouse_x >= place.x
            && input.mouse_x as f32 <= place.x as f32 + input.back_w as f32 * place.scale
            && input.mouse_y >= place.y
            && input.mouse_y as f32 <= place.y as f32 + input.back_h as f32 * place.scale
            && !input.ignore_mouse_interface;
        if hit {
            out.craft_hide = true;
            out.mouse_interface = true;
            out.hover_clear_new = Some(e.index);
            if flag {
                if st.focus != i as i32 {
                    if (input.mouse_left && input.mouse_left_release) || (input.mouse_right && input.mouse_right_release) {
                        st.focus = i as i32;
                        st.limiter = -1;
                    }
                } else if place.displacement == 0.0 {
                    // TryClaimingBanner (BannerClaimingUI.cs 218-222) through HandleItemPickupAction.
                    if let Some(amount) = pickup_action(&mut st.limiter, e, input) {
                        out.claim = Some((e.index, amount));
                        out.sounds.push(SOUND_CLAIM);
                        out.refresh_stack_split = true;
                    }
                }
            }
            out.hover_item = Some(e.item);
        }
        let focused = i as i32 == st.focus;
        let gold = focused && input.highlight_for_mouse;
        let new = new_banner.get(e.index as usize).copied().unwrap_or(false);
        rows.push(DrawRow { place, entry: *e, focused, new_highlight: !gold && new });
    }
    (rows, out)
}

/// The grid toggle button (`DrawGridToggle`, BannerClaimingUI.cs 245-302): the position, the hover box (15 pixels either side,
/// strict), the frame of `TextureAssets.BannerToggle` (`2 - (banners page and grid) * 2 + hover`), and the click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToggleOut {
    /// Shown only when there are claimable banners.
    pub visible: bool,
    pub pos: (i32, i32),
    pub frame: usize,
    pub hover: bool,
    /// A left click on the toggle: the caller runs `Main.TryChangePipsPage(Banners)`, and when that is not a change flips `use_grid`.
    pub clicked: bool,
    /// The notification dot (`Utils.DrawNotificationIcon` at `(x, y - 7)`) when a claimable banner is new.
    pub notification: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToggleInput {
    pub count: usize,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ignore_mouse_interface: bool,
    pub adj_y: i32,
    /// `Main.InGuideCraftMenu` (the toggle moves up 150 pixels).
    pub guide_menu: bool,
    /// `Main.PipsCurrentPage == Main.PipPage.Banners`.
    pub on_banners_page: bool,
    pub use_grid: bool,
    pub any_new: bool,
}

pub fn grid_toggle(t: &ToggleInput) -> ToggleOut {
    let num = 128;
    let mut num2 = 450 + t.adj_y;
    if t.guide_menu {
        num2 -= 150;
    }
    if t.count == 0 {
        return ToggleOut { visible: false, pos: (num, num2), frame: 2, hover: false, clicked: false, notification: false };
    }
    let hover = t.mouse_x > num - 15 && t.mouse_x < num + 15 && t.mouse_y > num2 - 15 && t.mouse_y < num2 + 15 && !t.ignore_mouse_interface;
    let frame = 2 - (t.on_banners_page && t.use_grid) as usize * 2 + hover as usize;
    let clicked = hover && t.mouse_left && t.mouse_left_release;
    ToggleOut { visible: true, pos: (num, num2), frame, hover, clicked, notification: t.any_new }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(index: i32, item: i32, stack: i32) -> BannerEntry {
        BannerEntry { index, item, stack }
    }

    fn input() -> ListInput {
        ListInput {
            mouse_x: 0,
            mouse_y: 0,
            mouse_left: false,
            mouse_right: false,
            mouse_left_release: false,
            mouse_right_release: false,
            creative_interface: false,
            ignore_mouse_interface: false,
            mouse_item_air: true,
            mouse_item_type: 0,
            stack_split: 0,
            super_fast_stack: 0,
            fast_scroll: false,
            back_alpha: 200,
            back_w: 44,
            back_h: 44,
            middle_y: 300,
            adj_y: 0,
            highlight_for_mouse: false,
        }
    }

    #[test]
    fn squash_lists_the_claimable_banners_from_index_one_in_order() {
        let mut counts = vec![0u16; 293];
        counts[0] = 9; // index 0 is never listed
        counts[12] = 3;
        counts[40] = 1;
        let got = squash(&counts);
        // BannerToItem(12) = 1626 (banner_tables: the ramp 1614 + banner in this range; the generator checks its arms).
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], BannerEntry { index: 12, item: 1626, stack: 3 });
        assert_eq!(got[1].index, 40);
        assert_eq!(got[1].stack, 1);
        assert!(squash(&vec![0u16; 293]).is_empty());
    }

    #[test]
    fn row_placement_at_rest_matches_the_hand_computed_values() {
        // Row 0 at offset 0: num2 = 0, scale 1, num3 = (int)(46 - 26) = 20, num4 = (int)(410 + 0 - 30) = 380.
        let r0 = row_place(0, 0.0, 300, 0, 200).unwrap();
        assert_eq!((r0.x, r0.y), (20, 380));
        assert_eq!(r0.scale, 1.0);
        // Row 1: num2 = 65, scale = 100/165 = 0.606 -> 0.75; num3 = (int)(46 - 19.5) = 26; num4 = (int)(410 + 48.75 - 22.5) = 436.
        let r1 = row_place(1, 0.0, 300, 0, 200).unwrap();
        assert_eq!((r1.x, r1.y), (26, 436));
        assert_eq!(r1.scale, 0.75);
        // Row 5: num2 = 325 > 300: off the window.
        assert!(row_place(5, 0.0, 300, 0, 200).is_none());
        // adjY moves the row down whole pixels.
        assert_eq!(row_place(0, 0.0, 300, 10, 200).unwrap().y, 390);
    }

    #[test]
    fn fade_follows_vanilla_past_the_edge_and_the_background_drops_by_fifty() {
        // Not faded: alpha 200 + 50 = 250, minus 50 = 200; tint 255.
        let a = row_place(0, 0.0, 300, 0, 200).unwrap();
        assert_eq!((a.back_alpha, a.tint), (200, 255));
        // Row 4 at offset 0 has num2 = 260 (> 300 - 100 = 200, <= 300): k = 100 - (260 - 200) = 40.
        // alpha = 150 * 40 * 0.01 = 60 (then -50 = 10); tint = 255 * 40 * 0.01 = 102.
        let p = row_place(4, 0.0, 300, 0, 200).unwrap();
        assert_eq!(p.displacement, 260.0);
        assert_eq!(p.back_alpha, 10);
        assert_eq!(p.tint, 102);
    }

    #[test]
    fn easing_reaches_the_focus_and_plays_the_sound_on_a_whole_row_change() {
        let mut st = BannerClaimState { focus: 2, offset: 0.0, limiter: 0 };
        // First step: lerp 0 + 2 * 0.03 = 0.06; MoveTowards: 0.06 + 0.1 would pass 2? no: 0.16 (not past 2). int 0 == 0: no sound.
        assert!(!step_move(&mut st, 3));
        assert!((st.offset - 0.16).abs() < 1e-5, "offset {}", st.offset);
        // Near a whole row: offset 0.95 towards focus 1: the lerp gives 0.9515 and MoveTowards reaches 1.0; int 0 -> 1: sound.
        let mut st = BannerClaimState { focus: 1, offset: 0.95, limiter: 0 };
        assert!(step_move(&mut st, 3));
        assert_eq!(st.offset, 1.0);
        // The focus is clamped to the list.
        let mut st = BannerClaimState { focus: 9, offset: 0.0, limiter: 0 };
        step_move(&mut st, 2);
        assert_eq!(st.focus, 1);
    }

    #[test]
    fn move_towards_does_not_pass_its_target() {
        assert_eq!(move_towards(0.0, 1.0, 0.1), 0.1);
        assert_eq!(move_towards(0.95, 1.0, 0.1), 1.0);
        assert_eq!(move_towards(1.0, 0.0, 0.25), 0.75);
        assert_eq!(move_towards(3.0, 3.0, 0.1), 3.0);
    }

    #[test]
    fn a_click_on_the_focused_row_claims_one_item_and_the_limiter_counts_down() {
        let entries = vec![e(12, 1626, 3), e(40, 500, 1)];
        let mut st = BannerClaimState { focus: 0, offset: 0.0, limiter: 0 };
        let mut inp = input();
        // Hover the focused row's box (x 20..64, y 380..424), with the left button pressed.
        inp.mouse_x = 30;
        inp.mouse_y = 400;
        inp.mouse_left = true;
        let (rows, out) = draw_list(&mut st, &entries, &[], &inp);
        assert_eq!(rows.len(), 2);
        // limiter 0 -> stack 3; the amount is min(superFastStack + 1 = 1, 3) = 1; the limiter is 2.
        assert_eq!(out.claim, Some((12, 1)));
        assert_eq!(st.limiter, 2);
        assert_eq!(out.sounds, vec![SOUND_CLAIM]);
        assert!(out.refresh_stack_split);
        assert_eq!(out.hover_clear_new, Some(12));
        assert_eq!(out.hover_item, Some(1626));
        assert!(out.craft_hide && out.mouse_interface);
        // Holding still on the next frame, with the mouse released, resets the limiter to 0 (not claim).
        inp.mouse_left = false;
        let (_, out2) = draw_list(&mut st, &entries, &[], &inp);
        assert_eq!(st.limiter, 0);
        assert_eq!(out2.claim, None);
    }

    #[test]
    fn a_press_on_another_row_focuses_it_and_does_not_claim() {
        let entries = vec![e(12, 1626, 3), e(40, 500, 1)];
        let mut st = BannerClaimState { focus: 0, offset: 0.0, limiter: 0 };
        let mut inp = input();
        // Row 1 is at x 26, y 436 with scale 0.75: the box is 26..59, 436..469. A release on it focuses row 1.
        inp.mouse_x = 30;
        inp.mouse_y = 440;
        inp.mouse_left = true;
        inp.mouse_left_release = true;
        let (_, out) = draw_list(&mut st, &entries, &[], &inp);
        assert_eq!(st.focus, 1);
        assert_eq!(st.limiter, -1);
        assert_eq!(out.claim, None);
    }

    #[test]
    fn a_carried_item_of_another_type_blocks_the_claim_and_a_split_stack_too() {
        let entries = vec![e(12, 1626, 3)];
        let mut st = BannerClaimState { focus: 0, offset: 0.0, limiter: 0 };
        let mut inp = input();
        inp.mouse_x = 30;
        inp.mouse_y = 400;
        inp.mouse_left = true;
        inp.mouse_item_air = false;
        inp.mouse_item_type = 7;
        assert_eq!(draw_list(&mut st, &entries, &[], &inp).1.claim, None);
        inp.mouse_item_air = true;
        inp.stack_split = 2;
        assert_eq!(draw_list(&mut st, &entries, &[], &inp).1.claim, None);
    }

    #[test]
    fn the_new_highlight_is_off_for_the_gold_focus_and_on_for_other_new_rows() {
        let entries = vec![e(12, 1626, 3), e(40, 500, 1)];
        let mut st = BannerClaimState { focus: 0, offset: 0.0, limiter: 0 };
        let mut inp = input();
        inp.highlight_for_mouse = true;
        let mut new = vec![false; 41];
        new[12] = true;
        new[40] = true;
        let (rows, _) = draw_list(&mut st, &entries, &new, &inp);
        assert!(rows[0].focused && !rows[0].new_highlight);
        assert!(!rows[1].focused && rows[1].new_highlight);
    }

    #[test]
    fn no_claimable_banners_draws_nothing_and_clears_the_new_flag() {
        let mut st = BannerClaimState::default();
        let (rows, out) = draw_list(&mut st, &[], &[], &input());
        assert!(rows.is_empty());
        assert!(out.clear_any_new);
        assert_eq!(out.title_pos, (76, 414));
    }

    #[test]
    fn the_toggle_frame_and_its_hover_box_follow_vanilla() {
        let base = ToggleInput {
            count: 2,
            mouse_x: 0,
            mouse_y: 0,
            mouse_left: false,
            mouse_left_release: false,
            ignore_mouse_interface: false,
            adj_y: 0,
            guide_menu: false,
            on_banners_page: false,
            use_grid: false,
            any_new: true,
        };
        // At (128, 450); the hover box is x 114..141 and y 436..463 (strict).
        let t = grid_toggle(&ToggleInput { mouse_x: 128, mouse_y: 450, ..base });
        assert!(t.visible && t.hover);
        assert_eq!(t.frame, 3); // 2 - 0 + 1
        assert_eq!(t.pos, (128, 450));
        assert!(t.notification);
        // On the banners page with the grid on: the base frame is 0.
        let g = grid_toggle(&ToggleInput { on_banners_page: true, use_grid: true, ..base });
        assert_eq!(g.frame, 0);
        // The guide menu moves the toggle up 150 pixels.
        let guide = grid_toggle(&ToggleInput { guide_menu: true, ..base });
        assert_eq!(guide.pos, (128, 300));
        // The box is strict: x 113 is outside.
        let edge = grid_toggle(&ToggleInput { mouse_x: 113, mouse_y: 450, ..base });
        assert!(!edge.hover);
        // No claimable banners: hidden.
        let none = grid_toggle(&ToggleInput { count: 0, ..base });
        assert!(!none.visible);
    }
}
