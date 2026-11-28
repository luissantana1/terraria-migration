//! ABI 34 unit 36 `regen`. **Partly ported**: `ApplyManaRegenerationDelay` (admitted per entry).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_UPDATE_LIFE_REGEN` (576): `UpdateLifeRegen()`
//! * `PLAYER_ENTRY_UPDATE_MANA_REGEN` (577): `UpdateManaRegen()`
//! * `PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY` (578): `ApplyManaRegenerationDelay()` (**ported**)
//! * `PLAYER_ENTRY_HURT_LIFE_REGEN` (579): `HurtLifeRegen(int dmg)`
//!
//! Source (pristine Player.cs, ~655 lines): UpdateLifeRegen 19056-19505, HurtLifeRegen 19507-19513, ApplyManaRegenerationDelay 19515-19537, UpdateManaRegen 19539-19688, ApplyNebulaBuffMana 19690-19710.
//!
//! Ids: presentation and service `player_unit_id(36, 0..=999)` = 236000..=236999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit36Regen.cs` (`PresentationUnit36` / `ServiceUnit36`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_LIFE_REGEN => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_MANA_REGEN => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY => apply_mana_regeneration_delay(state, host, ctx, rng),
        PLAYER_ENTRY_HURT_LIFE_REGEN => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `ApplyManaRegenerationDelay()` (pristine 19515). Ported (N34-001).
fn apply_mana_regeneration_delay(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mana_v2 = state.input.has(PLAYER_WORLD_MANA_V2);
    let r = &mut state.record;
    let mut num = (1.0f32 - r.stat_mana as f32 / r.stat_mana_max2 as f32) * 60.0 * 4.0 + 45.0;
    num *= 0.7;
    r.mana_regen_delay = (num as i32) as f32;
    if r.mana_regen_buff != 0 && r.mana_regen_delay > 20.0 {
        r.mana_regen_delay = 20.0;
    }
    if mana_v2 {
        let num2 = 4;
        let num3 = 4;
        if r.mana_regen_delay > num3 as f32 {
            r.mana_regen_delay = num3 as f32;
        }
        if r.stat_mana > 0 {
            r.mana_regen_delay = num2 as f32;
        }
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mana_regeneration_delay() {
        let r = PlayerRecord { stat_mana: 50, stat_mana_max2: 100, ..PlayerRecord::default() };
        let (status, state, _) = crate::player::tests::run_entry(PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
        // (1 - 0.5) * 240 + 45 = 165, * 0.7 = 115.5 -> 115.
        assert_eq!((status, state.record.mana_regen_delay), (0, 115.0));
        let r = PlayerRecord { mana_regen_buff: 1, ..r };
        let (_, state, _) = crate::player::tests::run_entry(PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!({ state.record.mana_regen_delay }, 20.0);
    }
}
