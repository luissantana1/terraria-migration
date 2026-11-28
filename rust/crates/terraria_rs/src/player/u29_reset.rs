//! ABI 34 unit 29 `reset`. **Partly ported**: `UpdatePermanentBoosters` (admitted per entry).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_RESET_EFFECTS` (464): `ResetEffects()`
//! * `PLAYER_ENTRY_UPDATE_PERMANENT_BOOSTERS` (465): `UpdatePermanentBoosters()` (**ported**)
//!
//! Source (pristine Player.cs, ~577 lines): ResetEffects 18389-18948, UpdatePermanentBoosters 12946-12962.
//!
//! Ids: presentation and service `player_unit_id(29, 0..=999)` = 229000..=229999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit29Reset.cs` (`PresentationUnit29` / `ServiceUnit29`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_UPDATE_PERMANENT_BOOSTERS)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_RESET_EFFECTS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_PERMANENT_BOOSTERS => update_permanent_boosters(state, host, ctx, rng),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `UpdatePermanentBoosters()` (pristine 12946). Ported (N34-001).
fn update_permanent_boosters(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.used_aegis_fruit != 0 {
        r.stat_defense += 4;
    }
    if r.used_gummy_worm != 0 {
        r.fishing_skill += 3;
    }
    if r.used_ambrosia != 0 {
        r.pick_speed -= 0.05;
        r.tile_speed += 0.05;
        r.wall_speed += 0.05;
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permanent_boosters() {
        let r = PlayerRecord { used_aegis_fruit: 1, used_ambrosia: 1, pick_speed: 1.0, ..PlayerRecord::default() };
        let (status, state, _) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_PERMANENT_BOOSTERS, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((status, state.record.stat_defense, state.record.pick_speed, state.record.fishing_skill), (0, 4, 1.0 - 0.05, 0));
    }
}
