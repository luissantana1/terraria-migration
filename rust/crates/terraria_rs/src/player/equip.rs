//! ABI 34 shared equipment code (plans/player-abi34-brief.md): the `ApplyEquipFunctional` segment chain (units 32..=33)
//! and small helpers the equipment units share.
//!
//! # The `ApplyEquipFunctional` chain (entry 512)
//!
//! `ApplyEquipFunctional(int itemSlot, Item currentItem)` (pristine 14473-16091) is one 1,619-line method: a run of
//! independent `if (currentItem.type == X)` statements. It is split by pristine line:
//! * segment A (unit 32, phases 0..=999): 14473-15279 (up to the `currentItem.type == 5044` statement);
//! * segment B (unit 33, phases 1000..=1999): 15280-16091 (from `currentItem.type == 908 || == 5000` to the end; it also
//!   owns `ApplyWilsonBeard` 16093).
//!
//! A reaches its end with [`segment_next`]`(state, SEGMENT_B)`; B ends the entry with DONE; an early `return` anywhere is
//! DONE from that segment. Both read their arguments with `ArgReader::args(state)` (`itemSlot`, then `currentItem`'s
//! item-table row: for the equipped item it is its equipment row, [`armor_row`]`(itemSlot)`). Locals that cross the
//! boundary go in `state.locals[`[`EQUIP_CROSS`]`..]`; each segment owns a block of `locals` / `locals_f` for its own
//! locals across a yield ([`A_LOCALS`], [`B_LOCALS`]).

use super::*;

/// A command kind never sent to the host: "the segment ended, run the next one" (`player::equip_chain`).
pub const SEGMENT_NEXT: u16 = 0xFFFC;
pub const SEGMENT_A: u16 = 0;
pub const SEGMENT_B: u16 = 1000;

/// `state.locals` slots A writes for B (none needed by pristine today: every statement re-reads the item and the
/// record; kept for a porter who finds one).
pub const EQUIP_CROSS: usize = 0;
/// `state.locals` / `locals_f` blocks each segment may use for its own locals across a yield (12 ints, 8 floats each).
pub const A_LOCALS: (usize, usize) = (4, 0);
pub const B_LOCALS: (usize, usize) = (16, 8);

/// End segment A and continue with segment B. Clears the per-segment scratch slots; `locals` are kept.
pub fn segment_next(state: &mut PlayerState, phase: u16) -> Result<PlayerCommand, i32> {
    if phase != SEGMENT_B {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    state.phase = phase;
    state.waiting = 0;
    state.scratch = [0; 8];
    state.scratch_f = [0.0; 8];
    state.extra = [0; 16];
    Ok(PlayerCommand::new(SEGMENT_NEXT))
}

/// The entry's arguments: (`itemSlot`, `currentItem`'s row, its record).
pub fn args(state: &PlayerState, ctx: &PlayerContext) -> Result<(i32, i32, ItemRecord), i32> {
    let mut a = ArgReader::args(state);
    let slot = a.int()?;
    let row = a.item()?;
    let item = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    Ok((slot, row, item))
}

/// `hideVisibleAccessory[k]` (a `bool[10]` outside the record: the facts carry it as bits; false out of range).
pub fn hide_visible_accessory(state: &PlayerState, k: i32) -> bool {
    (0..32).contains(&k) && state.facts.hide_visible_accessory & (1u32 << k) != 0
}

/// `Main.rand.Next(max)` on the record's generator (the managed draw order is kept by the caller's order of calls).
pub fn draw(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| PLAYER_ERR_BAD_STATE)
}

/// `currentItem`'s record, read at each use: a CALL (SetDefaults) may change the item between two statements.
pub fn cur_item(ctx: &PlayerContext, row: i32) -> Result<ItemRecord, i32> {
    ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)
}

/// `Main.player[index]` from the context (the other players), or an error when the index is not in the table.
pub fn player_at<'a>(ctx: &PlayerContext<'a>, index: i32) -> Result<&'a NpcPlayer, i32> {
    ctx.player(index).ok_or(PLAYER_ERR_TABLE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_next_goes_to_b_only() {
        let mut state = PlayerState { phase: 40, extra: [1; 16], ..PlayerState::default() };
        let c = segment_next(&mut state, SEGMENT_B).unwrap();
        assert_eq!(({ c.kind }, { state.phase }, { state.extra }[0]), (SEGMENT_NEXT, SEGMENT_B, 0));
        assert_eq!(segment_next(&mut state, 2000), Err(PLAYER_ERR_BAD_STATE));
    }
}
