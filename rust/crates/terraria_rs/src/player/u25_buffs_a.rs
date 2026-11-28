//! ABI 34 unit 25 `buffs_a`. **Stub** (not ported).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_UPDATE_BUFFS` (400): `UpdateBuffs(int i)` (segment A: the chain, see below)
//!
//! Source (pristine Player.cs, ~746 lines): UpdateBuffs segment A 9942-10687 (the prologue, the loop head, the chain branches from `buffType[j] == 1` to `== 134`).
//!
//! Segment of the `UpdateBuffs` chain (`player/buffs.rs`, `player::buffs_chain`): [`buffs_segment`] runs the phases of
//! this segment; hand over with `buffs::segment_next` / `buffs::next_buff`. Entry 400 is admitted when units 25..=27
//! all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(25, 0..=999)` = 225000..=225999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit25BuffsA.cs` (`PresentationUnit25` / `ServiceUnit25`).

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

/// This unit's segment of `UpdateBuffs` (phases 0..=999). **Stub**.
pub fn buffs_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}

