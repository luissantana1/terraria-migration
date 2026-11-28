//! ABI 34 unit 33 `equip_func_b`. **Stub** (not ported).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * none of its own: this unit is a segment of a chained entry (below).
//!
//! Source (pristine Player.cs, ~827 lines): ApplyEquipFunctional segment B 15280-16091, ApplyWilsonBeard 16093-16107.
//!
//! Segment of the `ApplyEquipFunctional` chain (`player/equip.rs`, `player::equip_chain`): [`equip_segment`] runs the
//! phases of this segment. Entry 512 is admitted when units 32 and 33 both set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(33, 0..=999)` = 233000..=233999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit33EquipFuncB.cs` (`PresentationUnit33` / `ServiceUnit33`).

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

/// This unit's segment of `ApplyEquipFunctional` (phases 1000..=1999). **Stub**.
pub fn equip_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}

