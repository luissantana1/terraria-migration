//! ABI 34 unit 27 `buffs_c`. **Stub** (not ported).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * none of its own: this unit is a segment of a chained entry (below).
//!
//! Source (pristine Player.cs, ~762 lines): UpdateBuffs segment C 11394-12155 (the chain branches from `buffType[j] == 40` to the end of the chain, then the epilogue 12080-12155).
//!
//! Segment of the `UpdateBuffs` chain (`player/buffs.rs`, `player::buffs_chain`): [`buffs_segment`] runs the phases of
//! this segment; hand over with `buffs::segment_next` / `buffs::next_buff`. Entry 400 is admitted when units 25..=27
//! all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(27, 0..=999)` = 227000..=227999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit27BuffsC.cs` (`PresentationUnit27` / `ServiceUnit27`).

use super::*;

/// Every entry of the unit is ported (and its segment, for a chained unit).
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// This unit's segment of `UpdateBuffs` (phases 2000..=2999). **Stub**.
pub fn buffs_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}

