//! ABI 34 unit 31 `armor`. **Stub** (not ported).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_GRANT_ARMOR_BENEFITS` (496): `GrantArmorBenefits(Item armorPiece)`
//!
//! Source (pristine Player.cs, ~850 lines): GrantArmorBenefits 13201-14050.
//!
//! Ids: presentation and service `player_unit_id(31, 0..=999)` = 231000..=231999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit31Armor.cs` (`PresentationUnit31` / `ServiceUnit31`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_GRANT_ARMOR_BENEFITS => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

