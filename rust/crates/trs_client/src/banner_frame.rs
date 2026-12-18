//! Plan 72, 10a.6 item B1: the banner claim window's frame (`trs_ui::banner_claim`) fed from the host's banner block (plan 72,
//! 10a.6 side block 2: `HostBanners`, the `claimableBanners` counts and the `newBanner` bits), and the claim it asks for routed to
//! the live queue as command kind 25 (`route_banner_claim`, the sender `claim_banner_record`).
//!
//! The window's state ([`BannerClaimState`]: focus, eased offset, stack limiter) is the caller's, like the other panels' state.
//! The mouse, the stack split and the carried item are the caller's facts ([`BannerFacts`]).
//!
//! The window (item 1 and 2): [`draw_window`] runs vanilla's order inside the inventory layer's craft section: the list (the title,
//! the rows as item slot draws), the grid toggle, then the grid (`DrawBannersGrid`) when the grid is on. The page and the grid
//! flag are the caller's [`PipsView`] (`Main.PipsCurrentPage`, `PipsUseGrid`, `PipsFastScroll`), the strings are [`BannerStrings`].
//!
//! The hover's `newBanner` clear: vanilla clears the highlight on every hover (`BannerSystem.ClearNewBanner`). The port sends it as
//! kind 25 with amount 0 and `clear_new`, once per hover of a new banner ([`hover_clear_step`], [`WindowOut::hover_clear_send`]),
//! reusing kind 25 (user decision 1, 2026-12-18; plan 72 accepted difference row 4 dropped). The `SelectedCraftingBarIndicator` and the sounds'
//! playback are the caller's (the sound ids are in [`WindowOut::sounds`]).

use trs_lang::data::Localization;
use trs_render::ui::UiBatch;
use trs_ui::banner_claim::{
    draw_grid, draw_list, draw_rows, draw_title, draw_toggle, grid_frame, grid_toggle, BannerClaimState, BannerEntry, DrawRow, GridInput,
    GridOut, GridState, ListInput, ListOut, ToggleInput, ToggleOut,
};
use trs_ui::draw::Assets;
use trs_ui::slot::{SlotDrawError, SlotFrame};
use trs_ui::textdraw::{TextFonts, TextInput};

use crate::host_link::HostBanners;
use crate::route_live::LiveRoute;
use crate::click_router::route_banner_claim;

/// `GameUI.BannersTitle` (the list's title) and `GameUI.BannersWindow` (the toggle's tooltip), from the loaded localization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerStrings {
    pub title: String,
    pub window: String,
}

/// The strings of the window from the loaded English table (`Language.GetTextValue`).
pub fn banner_strings(loc: &Localization) -> Result<BannerStrings, String> {
    let key = |k: &str| loc.manager.get_text_value(k).map_err(|e| format!("{k}: {e:?}"));
    Ok(BannerStrings { title: key("GameUI.BannersTitle")?, window: key("GameUI.BannersWindow")? })
}

/// The pip page and the grid flag, client-kept (`Main.PipsCurrentPage == Banners`, `Main.PipsUseGrid`, `Main.PipsFastScroll`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PipsView {
    pub page_banners: bool,
    pub use_grid: bool,
    pub fast_scroll: bool,
}

/// The window's own state (`_focusedElementIndex` and the offset and limiter are in `list`; the grid's scroll in `grid`).
/// `hover_sent` is the banner whose hover clear (kind 25, amount 0, `clear_new`) was already queued for the current hover
/// (client-kept; see [`hover_clear_step`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BannerWindowState {
    pub list: BannerClaimState,
    pub grid: GridState,
    pub hover_sent: Option<i32>,
}

/// The hover clear of the banner window (user decision 1, 2026-12-18): vanilla calls `BannerSystem.ClearNewBanner` on every frame
/// the mouse is over a row or a grid cell, and the effect is only "newBanner = false". The port sends one kind 25 with amount 0 and
/// `clear_new` (no grant) when the hovered banner is new in the block, and not again for the same hover: `sent` is the banner
/// already cleared for this hover; it is reset when nothing is hovered. A block that still shows the bit after the host applied the
/// clear (one tick of latency) does not send again, and a new kill during the same hover is cleared when the hover moves on.
/// Returns the banner to clear this frame.
pub fn hover_clear_step(sent: &mut Option<i32>, hovered: Option<i32>, is_new: bool) -> Option<i32> {
    match hovered {
        None => {
            *sent = None;
            None
        }
        Some(i) if is_new && *sent != Some(i) => {
            *sent = Some(i);
            Some(i)
        }
        Some(_) => None,
    }
}

/// What the layer gives one frame of the window.
pub struct WindowIn<'a> {
    pub banners: Option<&'a HostBanners>,
    pub strings: &'a BannerStrings,
    /// `InGuideCraftMenu`: the list is not the banners page then (`InPipBanner`), and the toggle moves up.
    pub in_guide_menu: bool,
    /// The list, the toggle and the title's gate (`!NewCraftingUI.Visible && !InReforgeMenu && !tileEntityAnchor.InUse && !flag9`).
    pub block_allowed: bool,
    /// The grid's gate (`!flag9`: the creative menu is not open).
    pub grid_allowed: bool,
    /// The list's mouse and layout inputs (`fast_scroll` is ignored: it comes from [`PipsView`]).
    pub list: ListInput,
    /// The grid's mouse and layout inputs.
    pub grid: GridInput,
    /// `craftingTipColor` (the title's colour, the fade of the crafting window).
    pub title_colour: [u8; 4],
    /// `Main.GlobalTimeWrappedHourly` (the notification icon's clock).
    pub time_hourly: f32,
    /// The toggle's `adjY` (`num52` after the gamepad shift of the pip block; the list reads the unshifted one).
    pub toggle_adj_y: i32,
}

/// What one frame of the window produced.
#[derive(Clone, Debug, Default)]
pub struct WindowOut {
    /// The list's out events (the claim, the hover, the mouse interface, the sounds of the list).
    pub list: ListOut,
    /// The list's rows (empty when the list did not run).
    pub rows: Vec<DrawRow>,
    /// The grid's output when the grid drew.
    pub grid: Option<GridOut>,
    /// The toggle as drawn (`visible` false when there are no claimable banners).
    pub toggle: Option<ToggleOut>,
    /// `GameUI.BannersWindow` when the toggle is hovered (the caller shows it as the mouse text).
    pub toggle_text: Option<String>,
    /// The hovered grid cell's `(item, stack)` (the tooltip's item; the list's hover is in `list.hover_item`).
    pub grid_hover: Option<(i32, i32)>,
    /// The sounds in vanilla's order (`PlaySound` ids).
    pub sounds: Vec<i32>,
    /// `Main.craftingHide`, `mouseInterface` for the frame.
    pub craft_hide: bool,
    pub mouse_interface: bool,
    /// The `newBanner` clear of a hover (`BannerSystem.ClearNewBanner`) for the hovered row or cell.
    pub hover_clear_new: Option<i32>,
    /// The hover clear to queue this frame as kind 25 with amount 0 and `clear_new` (see [`hover_clear_step`]).
    pub hover_clear_send: Option<i32>,
    /// `Main.stackSplit` refresh (`RefreshStackSplitCooldown`) after a claim.
    pub refresh_stack_split: bool,
}

/// The claimable entries and the `newBanner` bits of the banner block (`squash`, BannerClaimingUI.cs 352-372). With no block
/// (the host sent none yet), the window has nothing to show.
pub fn entries_of(banners: Option<&HostBanners>) -> (Vec<BannerEntry>, Vec<bool>) {
    match banners {
        Some(b) => (trs_ui::banner_claim::squash(&b.claimable), b.new_banner.clone()),
        None => (Vec::new(), Vec::new()),
    }
}

/// One frame of the window in vanilla's order (`Main.DrawInventory` 42594-42635):
/// 1. the list, when the banners page is up and the block is allowed: the title and the rows; with no claimable banners it switches the
///    page to the recipes and turns the grid off (`TryChangePipsPage(Recipes)`);
/// 2. the grid toggle (allowed with the block): the sprite, its hover (the tooltip) and the click (`TryChangePipsPage(Banners)` or the
///    flip of the grid), with the count-zero rule (the banners page's grid is turned off);
/// 3. the grid, when the grid is on (after step 2) and the banners page is up (`DrawBannersGrid`).
pub fn draw_window(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    st: &mut BannerWindowState,
    pips: &mut PipsView,
    w: &WindowIn,
    f: &SlotFrame,
    text: &TextInput,
) -> Result<WindowOut, SlotDrawError> {
    let (entries, new) = entries_of(w.banners);
    let mut out = WindowOut::default();
    let in_pip_banner = pips.page_banners && !w.in_guide_menu;
    let mut list_ran = false;
    if w.block_allowed {
        if in_pip_banner {
            let mut li = w.list;
            li.fast_scroll = pips.fast_scroll;
            let (rows, lo) = draw_list(&mut st.list, &entries, &new, &li);
            if entries.is_empty() {
                // TryChangePipsPage(Recipes) (DrawBannersList 91-95): the page changes and the grid turns off.
                pips.page_banners = false;
                pips.use_grid = false;
            } else {
                list_ran = true;
                draw_title(batch, fonts, &w.strings.title, (76, 414 + w.list.adj_y), w.title_colour)?;
                draw_rows(batch, assets, fonts, f, &rows, text)?;
                // `Main.PipsFastScroll` is read and cleared inside the list (BannerClaimingUI.cs 101-104).
                pips.fast_scroll = false;
            }
            out.sounds.extend(lo.sounds.iter().copied());
            out.craft_hide |= lo.craft_hide;
            out.mouse_interface |= lo.mouse_interface;
            out.hover_clear_new = lo.hover_clear_new;
            out.refresh_stack_split |= lo.refresh_stack_split;
            out.rows = rows;
            out.list = lo;
        }
        // DrawGridToggle (BannerClaimingUI.cs 245-302). `AnyNewClaimableBanners` is cleared by the list's draw this frame; without
        // it the host's new bits stand (the window's flag is the block's `newBanner`).
        let any_new = !list_ran && new.iter().any(|&b| b);
        let t_in = ToggleInput {
            count: entries.len(),
            mouse_x: w.list.mouse_x,
            mouse_y: w.list.mouse_y,
            mouse_left: w.list.mouse_left,
            mouse_left_release: w.list.mouse_left_release,
            ignore_mouse_interface: w.list.ignore_mouse_interface,
            adj_y: w.toggle_adj_y,
            guide_menu: w.in_guide_menu,
            on_banners_page: pips.page_banners,
            use_grid: pips.use_grid,
            any_new,
        };
        let t = grid_toggle(&t_in);
        if entries.is_empty() && pips.page_banners {
            pips.use_grid = false;
        }
        draw_toggle(batch, assets, &t, w.time_hourly)?;
        if t.visible && t.hover {
            out.mouse_interface = true;
            out.toggle_text = Some(w.strings.window.clone());
            if t.clicked {
                // TryChangePipsPage(Banners): a page change turns the grid off; otherwise the grid flips.
                if !pips.page_banners {
                    pips.page_banners = true;
                    pips.use_grid = false;
                } else {
                    pips.use_grid = !pips.use_grid;
                }
                out.sounds.push(12);
            }
        }
        out.toggle = Some(t);
    }
    // DrawBannersGrid (outside the block, as vanilla's `if (PipsUseGrid && !flag9)`).
    if pips.use_grid && w.grid_allowed && pips.page_banners && !w.in_guide_menu {
        let g = grid_frame(&mut st.grid, &entries, &new, &w.grid);
        draw_grid(batch, assets, fonts, f, &g, text)?;
        out.sounds.extend(g.sounds.iter().copied());
        if let Some(i) = g.focus {
            // `_focusedElementIndex = i` is the list's focus (one variable in vanilla).
            st.list.focus = i;
        }
        if g.fast_scroll {
            pips.fast_scroll = true;
        }
        if g.use_grid_off {
            pips.use_grid = false;
        }
        out.mouse_interface |= g.mouse_interface;
        out.craft_hide |= g.craft_hide;
        out.grid_hover = g.hover;
        if g.hover_clear_new.is_some() {
            out.hover_clear_new = g.hover_clear_new;
        }
        out.grid = Some(g);
    }
    // The hover clear: the hovered banner's bit in the block decides (vanilla clears it on every hover; see hover_clear_step).
    let is_new = out.hover_clear_new.is_some_and(|i| new.get(i as usize).copied().unwrap_or(false));
    out.hover_clear_send = hover_clear_step(&mut st.hover_sent, out.hover_clear_new, is_new);
    Ok(out)
}

/// The claim of a list's out events: `(banner index, amount, clear_new)`, where `clear_new` is set when the claim takes the last
/// claimable copy (the count in the block less the amount is 0 or below).
pub fn claim_of(list: &ListOut, banners: Option<&HostBanners>) -> Option<(i32, i32, bool)> {
    let (index, amount) = list.claim?;
    let left = banners.and_then(|b| b.claimable.get(index as usize).copied()).unwrap_or(0) as i32 - amount;
    Some((index, amount, left <= 0))
}

/// The routed claim of a list's out events: kind 25 with `clear_new` on the last copy.
pub fn route_claim_list(list: &ListOut, banners: Option<&HostBanners>, live: &mut LiveRoute) -> bool {
    match claim_of(list, banners) {
        Some((index, amount, clear_new)) => route_banner_claim(index, amount, clear_new, &mut live.queue),
        None => false,
    }
}

/// The caller's facts for one frame of the window (the mouse, the stack split, the carried item, the layout values).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BannerFacts {
    pub input: ListInput,
}

/// What one frame of the window produced.
pub struct BannerFrame {
    /// The rows to draw (placement, banner, highlight, focus).
    pub rows: Vec<DrawRow>,
    /// The out events (hover, claim request, sounds, title position).
    pub out: ListOut,
}

/// One frame of the window: the entries from the banner block, then `draw_list`.
pub fn run_frame(state: &mut BannerClaimState, banners: Option<&HostBanners>, facts: &BannerFacts) -> BannerFrame {
    let (entries, new_banner) = entries_of(banners);
    let (rows, out) = draw_list(state, &entries, &new_banner, &facts.input);
    BannerFrame { rows, out }
}

/// Queues the claim the frame asked for, as command kind 25 (`route_banner_claim`). `clear_new` is set when the claim takes the
/// banner's last claimable copy (vanilla's `HandleBannerClaimResponse` clears `newBanner` at a count of 0). Returns whether a
/// record was queued. The count is read from the banner block the frame was run on (`banners`), so the flag matches it.
pub fn route_claim(frame: &BannerFrame, banners: Option<&HostBanners>, live: &mut LiveRoute) -> bool {
    route_claim_list(&frame.out, banners, live)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_link::BANNER_TYPES;
    use crate::senders::claim_banner_record;
    use terraria_rs::player::PlayerLocalInput;
    use trs_ui::banner_claim::ListInput;

    /// The queued records, in order (the queue has no accessor; `fill` moves them into an input frame).
    fn queued(live: &mut LiveRoute) -> Vec<terraria_rs::player::PlayerLocalCommand> {
        let mut inp = PlayerLocalInput::default();
        let n = live.queue.fill(&mut inp);
        inp.commands[..n].to_vec()
    }

    fn facts(mouse_x: i32, mouse_y: i32, left: bool, release: bool) -> BannerFacts {
        BannerFacts {
            input: ListInput {
                mouse_x,
                mouse_y,
                mouse_left: left,
                mouse_right: false,
                mouse_left_release: release,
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
            },
        }
    }

    fn block(claim: &[(usize, u16)], new: &[usize]) -> HostBanners {
        let mut claimable = vec![0u16; BANNER_TYPES];
        for &(i, c) in claim {
            claimable[i] = c;
        }
        let mut new_banner = vec![false; BANNER_TYPES];
        for &i in new {
            new_banner[i] = true;
        }
        HostBanners { claimable, new_banner, kill_count: vec![0; BANNER_TYPES] }
    }

    #[test]
    fn no_block_means_no_rows_and_no_claim() {
        let mut st = BannerClaimState::default();
        let f = run_frame(&mut st, None, &facts(30, 400, true, true));
        assert!(f.rows.is_empty());
        assert_eq!(f.out.claim, None);
    }

    #[test]
    fn a_claim_from_the_block_queues_kind_25_with_clear_new_only_for_the_last_copy() {
        // Banner 12 has 3 claimable copies and is new; the focused row (index 0 of the squashed list) is at (20, 380).
        let banners = block(&[(12, 3)], &[12]);
        let mut st = BannerClaimState::default();
        let f = run_frame(&mut st, Some(&banners), &facts(30, 400, true, false));
        assert_eq!(f.out.claim, Some((12, 1)));
        let mut live = LiveRoute::default();
        assert!(route_claim(&f, Some(&banners), &mut live));
        assert_eq!(live.queue.len(), 1);
        // The record is kind 25 with banner 12, amount 1, and clear_new off (2 copies left): the sender's own record.
        assert_eq!(queued(&mut live), vec![claim_banner_record(12, 1, false)]);
    }

    #[test]
    fn the_last_copy_sets_clear_new() {
        let banners = block(&[(12, 1)], &[12]);
        let mut st = BannerClaimState::default();
        let f = run_frame(&mut st, Some(&banners), &facts(30, 400, true, false));
        let mut live = LiveRoute::default();
        assert!(route_claim(&f, Some(&banners), &mut live));
        assert_eq!(queued(&mut live), vec![claim_banner_record(12, 1, true)]);
    }

    #[test]
    fn no_claim_queues_nothing() {
        let banners = block(&[(12, 3)], &[]);
        let mut st = BannerClaimState::default();
        // The mouse is over nothing: no claim.
        let f = run_frame(&mut st, Some(&banners), &facts(500, 40, true, false));
        let mut live = LiveRoute::default();
        assert!(!route_claim(&f, Some(&banners), &mut live));
        assert!(live.queue.is_empty());
    }

    #[test]
    fn hover_clear_is_sent_once_per_hover_of_a_new_banner() {
        let mut sent = None;
        // Hover a new banner: one clear, then nothing while the hover lasts (the block shows the bit until the host applies it).
        assert_eq!(hover_clear_step(&mut sent, Some(12), true), Some(12));
        assert_eq!(hover_clear_step(&mut sent, Some(12), true), None, "the same hover does not repeat");
        assert_eq!(hover_clear_step(&mut sent, Some(12), false), None);
        // Leaving the rows resets the memory: the next hover sends again if the bit is set.
        assert_eq!(hover_clear_step(&mut sent, None, false), None);
        assert_eq!(sent, None);
        assert_eq!(hover_clear_step(&mut sent, Some(12), true), Some(12), "a new hover");
    }

    #[test]
    fn hover_over_a_banner_that_is_not_new_sends_nothing() {
        let mut sent = None;
        assert_eq!(hover_clear_step(&mut sent, Some(3), false), None);
        assert_eq!(sent, None);
        // Moving from a new banner to a non-new one keeps the memory of the new one until the mouse leaves the rows.
        assert_eq!(hover_clear_step(&mut sent, Some(12), true), Some(12));
        assert_eq!(hover_clear_step(&mut sent, Some(3), false), None);
        assert_eq!(sent, Some(12));
        // Moving to another new banner sends its clear.
        assert_eq!(hover_clear_step(&mut sent, Some(4), true), Some(4));
    }
}
