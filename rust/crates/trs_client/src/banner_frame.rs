//! Plan 72, 10a.6 item B1: the banner claim window's frame (`trs_ui::banner_claim`) fed from the host's banner block (plan 72,
//! 10a.6 side block 2: `HostBanners`, the `claimableBanners` counts and the `newBanner` bits), and the claim it asks for routed to
//! the live queue as command kind 25 (`route_banner_claim`, the sender `claim_banner_record`).
//!
//! The window's state ([`BannerClaimState`]: focus, eased offset, stack limiter) is the caller's, like the other panels' state.
//! The mouse, the stack split and the carried item are the caller's facts ([`BannerFacts`]).
//!
//! Not here (owed, plan 72 "10a.6 close-out"): the draw (the rows go to the item slot draw as `SlotDraw`s, not yet built here), the
//! grid (`DrawBannersGrid`), the call from the inventory layer's draw path, and the hover's `newBanner` clear: vanilla clears the
//! highlight on every hover (`BannerSystem.ClearNewBanner`), and kind 25 carries that only with a claim (`clear_new`). A hover-only
//! clear needs its own command or a decision; it is reported, not sent.

use trs_ui::banner_claim::{draw_list, BannerClaimState, BannerEntry, DrawRow, ListInput, ListOut};

use crate::host_link::HostBanners;
use crate::route_live::LiveRoute;
use crate::click_router::route_banner_claim;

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

/// The claimable entries and the `newBanner` bits of the banner block (`squash`, BannerClaimingUI.cs 352-372). With no block
/// (the host sent none yet), the window has nothing to show.
pub fn entries_of(banners: Option<&HostBanners>) -> (Vec<BannerEntry>, Vec<bool>) {
    match banners {
        Some(b) => (trs_ui::banner_claim::squash(&b.claimable), b.new_banner.clone()),
        None => (Vec::new(), Vec::new()),
    }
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
    let Some((index, amount)) = frame.out.claim else {
        return false;
    };
    let left = banners.and_then(|b| b.claimable.get(index as usize).copied()).unwrap_or(0) as i32 - amount;
    route_banner_claim(index, amount, left <= 0, &mut live.queue)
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
}
