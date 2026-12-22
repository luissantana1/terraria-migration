//! Plan 72 10b-8 part 5 (b) (unit 61, entries 990 and 991): `Player.SelectedItemState` (pristine Player.cs 399-552), `Update()` and
//! `Select(int)`, ported statement for statement over the four client-kept record fields the user approved (`selItemSelected`,
//! `selItemHotbar`, `selItemBuffered`, `selItemOverridden`; the host packs and applies them from the struct's fields).
//!
//! * **Update (990)**, called once per local Update at pristine 25411 (inside the managed `Update_ReadInput` split): `CanChangeSelectedItemImmediately`
//!   (`!UsingOrReusingItem && ItemTimeIsZero`) and the local player; the buffered, then the overridden selection; `selected >= 10` with an air held
//!   item falls back to the hotbar (`HeldItem` = inventory row `selected`); `PickItemSelectionOverride` (`Main.mouseItem` air bit, the smart-select
//!   lookup as service [`SVC_SMART_SELECT`] (a host method with state of its own), the kiting branch on the record and the item rows);
//!   `OverrideSelection`; `OnSelectionChanged` (the item time, the success flag, `controlUseItem` / `releaseUseItem` and `Main.blockMouse` as
//!   presentation [`PRES_BLOCK_MOUSE`]).
//! * **Select (991)**: the hotbar write, the remote player's plain write, the local player's air test, the buffered selection with the sound
//!   (presentation [`PRES_SELECT_SOUND`], `SoundEngine.PlaySound(12)`) and the AFK counters.
//! `Invariant.Assert(buffered == -1)` (OverrideSelection) cannot fail here (it was cleared just before); the other assertions are the local-player
//! tests. Anything the port cannot take (an item row outside the table) is an error, so the managed body runs.

use super::u14_gate::item_rec;
use super::item_use::{item_time_is_zero, using_or_reusing_item};
use super::*;

pub const SVC_SMART_SELECT: i32 = player_unit_id(63, 10);
pub const PRES_SELECT_SOUND: i32 = player_unit_id(63, 501);
pub const PRES_BLOCK_MOUSE: i32 = player_unit_id(63, 502);

const AFK_TIME_NEEDED_FOR_AUTO_KITING: i32 = 3600;

const P_SMART: u16 = 1;
const P_CHANGED: u16 = 2;
const P_SOUND: u16 = 3;
const P_BLOCK: u16 = 4;

pub fn admits(entry: i32) -> bool {
    matches!(entry, PLAYER_ENTRY_SELECTED_UPDATE | PLAYER_ENTRY_SELECTED_SELECT)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.args.kind as i32, state.phase, host) {
        (PLAYER_ENTRY_SELECTED_UPDATE, 0, None) => update(state, ctx),
        (PLAYER_ENTRY_SELECTED_UPDATE, P_SMART, Some(h)) => {
            let (found, slot) = (h.bool_value != 0, h.int_value);
            let picked = if found { Some(slot) } else { kiting(state, ctx)? };
            after_pick(state, ctx, picked)
        }
        (PLAYER_ENTRY_SELECTED_UPDATE, P_BLOCK, Some(_)) => finish(state, done()),
        (PLAYER_ENTRY_SELECTED_SELECT, 0, None) => select(state, ctx),
        (PLAYER_ENTRY_SELECTED_SELECT, P_SOUND, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn is_air(ctx: &PlayerContext, row: i32) -> Result<bool, i32> {
    if !(0..PLAYER_ITEM_ROWS as i32).contains(&row) {
        return Err(PLAYER_ERR_TABLE);
    }
    let it = item_rec(ctx, row)?;
    Ok(!(it.type_ > 0 && it.stack > 0))
}

/// `CanChangeSelectedItemImmediately`.
fn can_change(r: &PlayerRecord) -> bool {
    !using_or_reusing_item(r) && item_time_is_zero(r)
}

/// `Update()` (pristine 487).
fn update(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let local = state.record.who_am_i as i32 == ctx.input.my_player;
    if !(can_change(&state.record) && local) {
        return finish(state, done());
    }
    let r = &mut state.record;
    let num = r.sel_item_selected;
    let has_buffered = r.sel_item_buffered >= 0;
    if has_buffered {
        r.sel_item_selected = r.sel_item_buffered;
    } else if r.sel_item_overridden >= 0 {
        r.sel_item_selected = r.sel_item_overridden;
    }
    r.sel_item_buffered = -1;
    r.sel_item_overridden = -1;
    let selected = r.sel_item_selected;
    if selected >= 10 && is_air(ctx, selected)? {
        state.record.sel_item_selected = state.record.sel_item_hotbar;
    }
    state.locals[0] = num;
    state.locals[1] = has_buffered as i32;
    // PickItemSelectionOverride (17524): the mouse item, then SmartSelectLookup, then the kiting branch.
    if !ctx.input.has(PLAYER_WORLD_MOUSE_ITEM_AIR) {
        return after_pick(state, ctx, Some(58));
    }
    yield_at(state, P_SMART, service(SVC_SMART_SELECT))
}

/// The kiting branch of `PickItemSelectionOverride` (17535-17543): the slot, `controlUseItem = releaseUseItem = true` for a non-held kite item.
fn kiting(state: &mut PlayerState, ctx: &PlayerContext) -> Result<Option<i32>, i32> {
    let r = &state.record;
    if r.afk_counter_for_kiting >= AFK_TIME_NEEDED_FOR_AUTO_KITING && r.selected_kite >= 0 && r.no_items == 0 && r.is_operating_another_entity == 0 && r.spectating < 0 {
        let slot = r.selected_kite;
        if !(0..PLAYER_ITEM_ROWS as i32).contains(&slot) {
            return Err(PLAYER_ERR_TABLE);
        }
        if item_rec(ctx, slot)?.hold_style == 0 {
            state.record.control_use_item = 1;
            state.record.release_use_item = 1;
        }
        return Ok(Some(slot));
    }
    Ok(None)
}

/// `OverrideSelection(slot)` when a slot was picked, then `OnSelectionChanged` when the selection moved.
fn after_pick(state: &mut PlayerState, _ctx: &PlayerContext, picked: Option<i32>) -> Result<PlayerCommand, i32> {
    if let Some(item) = picked {
        let r = &mut state.record;
        if can_change(r) {
            if r.sel_item_buffered != -1 {
                return Err(PLAYER_ERR_BAD_STATE); // Invariant.Assert(buffered == -1)
            }
            if item != r.sel_item_selected {
                if r.sel_item_overridden == -1 {
                    r.sel_item_overridden = r.sel_item_selected;
                }
                if item == r.sel_item_overridden {
                    r.sel_item_overridden = -1;
                }
                r.sel_item_selected = item;
            }
        }
    }
    let (num, had_buffered) = (state.locals[0], state.locals[1] != 0);
    let r = &mut state.record;
    if r.sel_item_selected != num {
        let continue_auto_reuse = had_buffered && !(r.sel_item_overridden >= 0);
        r.item_time = 0;
        r.item_time_max = 0;
        r.last_item_use_attempt_success = 1;
        if r.control_use_item != 0 {
            if continue_auto_reuse {
                r.release_use_item = 1;
            } else if r.release_use_item == 0 {
                r.control_use_item = 0;
                return yield_at(state, P_BLOCK, presentation(PRES_BLOCK_MOUSE));
            }
        }
    }
    finish(state, done())
}

/// `Select(int item)` (pristine 463).
fn select(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let item = state.args.ints[0];
    let local = state.record.who_am_i as i32 == ctx.input.my_player;
    if item < 10 {
        state.record.sel_item_hotbar = item;
    }
    if !local {
        state.record.sel_item_selected = item;
        return finish(state, done());
    }
    if item >= 10 && is_air(ctx, item)? {
        return finish(state, done());
    }
    let r = &mut state.record;
    let mut sound = false;
    if r.sel_item_selected != item {
        if item != r.sel_item_overridden && item != r.sel_item_buffered {
            sound = true;
        }
        r.sel_item_buffered = item;
    } else {
        r.sel_item_buffered = -1;
        r.sel_item_overridden = -1;
    }
    r.afk_counter = 0;
    r.afk_counter_for_kiting = 0;
    if sound {
        return yield_at(state, P_SOUND, presentation(PRES_SELECT_SOUND));
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_record::ItemRecord;

    fn rows() -> Vec<PlayerItemRow> {
        let mut rows = crate::player::tests::item_table();
        for k in 0..PLAYER_ITEM_ROWS {
            if k >= rows.len() {
                rows.push(rows[0]);
            }
            rows[k].record = ItemRecord::new_item();
            rows[k].present = 1;
        }
        rows
    }

    fn run(entry: i32, rec: PlayerRecord, input: PlayerWorldInput, arg: i32, rows: &[PlayerItemRow], mut answer: impl FnMut(u16, i32) -> PlayerHostResult) -> (Vec<(u16, i32)>, PlayerState) {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = rows.iter().map(|r| std::cell::Cell::new(*r)).collect();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, entry, record: rec, ..PlayerState::default() };
        state.args = PlayerCommand { kind: entry as u16, ints: [arg, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let mut rng = UnifiedRandom::new(1);
        let (mut out, mut host) = (Vec::new(), None);
        for _ in 0..10 {
            let c = advance(&mut state, host.as_ref(), &ctx, &mut rng).unwrap_or_else(|e| panic!("error {e} after {out:?}"));
            if c.kind == PLAYER_CMD_DONE {
                return (out, state);
            }
            out.push((c.kind, c.ints[0]));
            host = Some(answer(c.kind, c.ints[0]));
        }
        panic!("no DONE {out:?}");
    }

    fn rec(selected: i32, hotbar: i32, buffered: i32, overridden: i32) -> PlayerRecord {
        PlayerRecord { who_am_i: 0, sel_item_selected: selected, sel_item_hotbar: hotbar, sel_item_buffered: buffered, sel_item_overridden: overridden, ..PlayerRecord::default() }
    }

    fn quiet(_: u16, _: i32) -> PlayerHostResult {
        PlayerHostResult::default()
    }

    #[test]
    fn select_buffers_the_choice_plays_the_sound_once_and_clears_on_the_same_slot() {
        assert!(admits(PLAYER_ENTRY_SELECTED_SELECT) && player_admitted(PLAYER_ENTRY_SELECTED_UPDATE));
        assert_eq!(player_item_rows(PLAYER_ENTRY_SELECTED_SELECT), PLAYER_ITEM_ROWS);
        let rows = rows();
        let input = PlayerWorldInput::default(); // my_player 0 = who_am_i 0
        let mut r = rec(0, 0, -1, -1);
        r.afk_counter = 9;
        r.afk_counter_for_kiting = 7;
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_SELECT, r, input, 4, &rows, quiet);
        assert_eq!(cmds, vec![(PLAYER_CMD_PRESENTATION, PRES_SELECT_SOUND)]);
        assert_eq!(({ s.record.sel_item_buffered }, { s.record.sel_item_hotbar }, { s.record.afk_counter }, { s.record.afk_counter_for_kiting }), (4, 4, 0, 0));
        // The already buffered slot: no second sound.
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_SELECT, rec(0, 4, 4, -1), input, 4, &rows, quiet);
        assert!(cmds.is_empty() && s.record.sel_item_buffered == 4);
        // The selected slot itself clears the buffered and the overridden choice.
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_SELECT, rec(4, 0, 6, 2), input, 4, &rows, quiet);
        assert!(cmds.is_empty());
        assert_eq!(({ s.record.sel_item_buffered }, { s.record.sel_item_overridden }), (-1, -1));
        // A remote player takes the value as it is, hotbar for item < 10; no sound.
        let remote = PlayerRecord { who_am_i: 3, ..rec(0, 0, -1, -1) };
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_SELECT, remote, input, 12, &rows, quiet);
        assert!(cmds.is_empty());
        assert_eq!(({ s.record.sel_item_selected }, { s.record.sel_item_hotbar }), (12, 0));
        // An empty slot >= 10 is ignored for the local player.
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_SELECT, rec(0, 0, -1, -1), input, 20, &rows, quiet);
        assert!(cmds.is_empty() && s.record.sel_item_buffered == -1);
    }

    #[test]
    fn update_applies_the_buffered_choice_and_blocks_the_mouse_for_a_held_use_button() {
        let rows = rows();
        let air = PlayerWorldInput { world_flags: PLAYER_WORLD_MOUSE_ITEM_AIR, ..PlayerWorldInput::default() };
        let smart_none = |k: u16, id: i32| if k == PLAYER_CMD_SERVICE && id == SVC_SMART_SELECT { PlayerHostResult { int_value: -1, ..PlayerHostResult::default() } } else { PlayerHostResult::default() };
        // Not allowed to change: using an item.
        let busy = PlayerRecord { item_animation: 5, ..rec(0, 0, 3, -1) };
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_UPDATE, busy, air, 0, &rows, smart_none);
        assert!(cmds.is_empty() && s.record.sel_item_buffered == 3);
        // A buffered choice with the use button down: the selection moves and the auto-reuse continues (releaseUseItem), no block.
        let held = PlayerRecord { control_use_item: 1, release_use_item: 0, item_time: 0, ..rec(0, 0, 3, -1) };
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_UPDATE, held, air, 0, &rows, smart_none);
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, SVC_SMART_SELECT)]);
        assert_eq!(({ s.record.sel_item_selected }, { s.record.sel_item_buffered }, { s.record.control_use_item }, { s.record.release_use_item }, { s.record.last_item_use_attempt_success }), (3, -1, 1, 1, 1));
        // An override (no buffered change) with the button down and not released: the mouse is blocked and the button cleared.
        let smart7 = |k: u16, id: i32| if k == PLAYER_CMD_SERVICE && id == SVC_SMART_SELECT { PlayerHostResult { bool_value: 1, int_value: 7, ..PlayerHostResult::default() } } else { PlayerHostResult::default() };
        let held = PlayerRecord { control_use_item: 1, release_use_item: 0, item_time: 0, item_time_max: 9, ..rec(0, 0, -1, -1) };
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_UPDATE, held, air, 0, &rows, smart7);
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, SVC_SMART_SELECT), (PLAYER_CMD_PRESENTATION, PRES_BLOCK_MOUSE)]);
        assert_eq!(({ s.record.sel_item_selected }, { s.record.control_use_item }, { s.record.item_time_max }), (7, 0, 0));
        // A mouse item takes slot 58 as an override of the current slot.
        let (cmds, s) = run(PLAYER_ENTRY_SELECTED_UPDATE, rec(2, 2, -1, -1), PlayerWorldInput::default(), 0, &rows, quiet);
        assert!(cmds.is_empty());
        assert_eq!(({ s.record.sel_item_selected }, { s.record.sel_item_overridden }), (58, 2));
        // The smart-select slot overrides, and overriding back to the remembered slot clears the override.
        let (_, s) = run(PLAYER_ENTRY_SELECTED_UPDATE, rec(2, 2, -1, -1), air, 0, &rows, smart7);
        assert_eq!(({ s.record.sel_item_selected }, { s.record.sel_item_overridden }), (7, 2));
        let (_, s) = run(PLAYER_ENTRY_SELECTED_UPDATE, rec(2, 2, -1, 7), air, 0, &rows, smart7);
        assert_eq!(({ s.record.sel_item_selected }, { s.record.sel_item_overridden }), (7, -1), "the override restores 7, then the pick is 7 again: unchanged");
        // An air held item at slot >= 10 falls back to the hotbar.
        let (_, s) = run(PLAYER_ENTRY_SELECTED_UPDATE, rec(30, 4, -1, -1), air, 0, &rows, smart_none);
        assert_eq!({ s.record.sel_item_selected }, 4);
    }
}
