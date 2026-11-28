//! ABI 34 unit 32 `equip_func_a`. **Stub** (not ported).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_APPLY_EQUIP_FUNCTIONAL` (512): `ApplyEquipFunctional(int itemSlot, Item currentItem)` (segment A: the chain, see below)
//!
//! Source (pristine Player.cs, ~807 lines): ApplyEquipFunctional segment A 14473-15279.
//!
//! Segment of the `ApplyEquipFunctional` chain (`player/equip.rs`, `player::equip_chain`): [`equip_segment`] runs the
//! phases of this segment. Entry 512 is admitted when units 32 and 33 both set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(32, 0..=999)` = 232000..=232999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit32EquipFuncA.cs` (`PresentationUnit32` / `ServiceUnit32`).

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

/// This unit's segment of `ApplyEquipFunctional` (phases 0..=999). **Stub**.
pub fn equip_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (state, host, ctx, rng);
    Err(PLAYER_ERR_NOT_ADMITTED)
}

