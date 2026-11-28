//! ABI 34 unit 35 `luck`. **Partly ported**: `RollLuck`, `RollBadLuck`, `RollOnlyBadLuck`, `RollBadLuckExtreme`, `RollOnlyBadLuckExtreme` (admitted per entry).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_UPDATE_LUCK` (560): `UpdateLuck()`
//! * `PLAYER_ENTRY_UPDATE_LUCK_FACTORS` (561): `UpdateLuckFactors()`
//! * `PLAYER_ENTRY_RECALCULATE_LUCK` (562): `RecalculateLuck()`
//! * `PLAYER_ENTRY_ROLL_LUCK` (563): `RollLuck(int range) -> int` (**ported**)
//! * `PLAYER_ENTRY_ROLL_BAD_LUCK` (564): `RollBadLuck(int range) -> int` (**ported**)
//! * `PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK` (565): `RollOnlyBadLuck(int range) -> int` (**ported**)
//! * `PLAYER_ENTRY_ROLL_BAD_LUCK_EXTREME` (566): `RollBadLuckExtreme(int range) -> int` (**ported, un-admitted: no caller in pristine**)
//! * `PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK_EXTREME` (567): `RollOnlyBadLuckExtreme(int range) -> int` (**ported**)
//! * `PLAYER_ENTRY_ADD_COIN_LUCK` (568): `AddCoinLuck(Vector2 coinPosition, int coinAmount)`
//! * `PLAYER_ENTRY_UPDATE_SUN_SCORCH` (569): `UpdateSunScorch()`
//! * `PLAYER_ENTRY_UPDATE_BIOMES` (570): `UpdateBiomes()`
//!
//! Source (pristine Player.cs, ~770 lines): UpdateLuck 29295-29304, UpdateLuckFactors 29375-29389, RecalculateLuck 29391-29418, UpdateBrokenMirrorLuck 29420-29440, UpdateLadyBugLuckTime 18950-18968, EndOngoingTorchGodEvent 17832-17843, TryRecalculatingTorchLuck 17845-17909, RelightTorches 17911-17925, TorchAttack 17927-18024, UpdateTorchLuck_ConsumeCountersAndCalculate 18026-18202, AddCoinLuck 18204-18215, UpdateCoinLuck 18217-18227, CalculateCoinLuck 18229-18268, GetLadyBugLuck 18270-18281, the luck rolls 18302-18325 (GameContent/Luck.cs), UpdateSunScorchValues 28818-28846, UpdateSunScorch 28868-28913, VampireSeedSunlightExposure 28915-28962, UpdateBiomes 16804-16891.
//!
//! Ids: presentation and service `player_unit_id(35, 0..=999)` = 235000..=235999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit35Luck.cs` (`PresentationUnit35` / `ServiceUnit35`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    // PLAYER_ENTRY_ROLL_BAD_LUCK_EXTREME (566) is deliberately NOT admitted: `RollBadLuckExtreme` has no caller anywhere in the
    // pristine source, so nothing can reach it. Its code is retained below, unreachable, and the un-admission is recorded in
    // plans/player-abi34-brief.md (ABI 34, entry 566). Reverse by adding the entry back here if the owner decides otherwise.
    ADMITTED || matches!(entry, PLAYER_ENTRY_ROLL_LUCK | PLAYER_ENTRY_ROLL_BAD_LUCK | PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK | PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK_EXTREME)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_LUCK => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_LUCK_FACTORS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_RECALCULATE_LUCK => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_ROLL_LUCK => roll_luck(state, host, ctx, rng),
        PLAYER_ENTRY_ROLL_BAD_LUCK => roll_bad_luck(state, host, ctx, rng),
        PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK => roll_only_bad_luck(state, host, ctx, rng),
        PLAYER_ENTRY_ROLL_BAD_LUCK_EXTREME => roll_bad_luck_extreme(state, host, ctx, rng),
        PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK_EXTREME => roll_only_bad_luck_extreme(state, host, ctx, rng),
        PLAYER_ENTRY_ADD_COIN_LUCK => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_SUN_SCORCH => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_BIOMES => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Ported entries (N34-001): the luck rolls (`Player.RollLuck` .. = `GameContent/Luck.cs` with `luck`), on the native
// RNG in pristine's draw order.

fn nf(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

fn next_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| PLAYER_ERR_RNG)
}

fn next_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| PLAYER_ERR_RNG)
}

/// `Luck.RollLuck(luck, range)`.
pub fn roll_luck_value(luck: f32, range: i32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    if luck > 0.0 && nf(rng) < luck {
        let m = next_range(rng, range / 2, range)?;
        return next_max(rng, m);
    }
    if luck < 0.0 && nf(rng) < -luck {
        let m = next_range(rng, range, range.wrapping_mul(2))?;
        return next_max(rng, m);
    }
    next_max(rng, range)
}

/// `Luck.RollBadLuck(luck, range)`.
pub fn roll_bad_luck_value(luck: f32, range: i32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    if luck > 0.0 && nf(rng) < luck {
        let m = next_range(rng, range, range.wrapping_mul(2))?;
        return next_max(rng, m);
    }
    if luck < 0.0 && nf(rng) < -luck {
        let m = next_range(rng, range / 2, range)?;
        return next_max(rng, m);
    }
    next_max(rng, range)
}

/// `Luck.RollOnlyBadLuck(luck, range)`.
pub fn roll_only_bad_luck_value(luck: f32, range: i32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    if luck < 0.0 && nf(rng) < -luck {
        let m = next_range(rng, range / 2, range)?;
        return next_max(rng, m);
    }
    next_max(rng, range)
}

/// `Luck.RollBadLuckExtreme(luck, range)`.
pub fn roll_bad_luck_extreme_value(luck: f32, range: i32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    if luck > 0.0 && nf(rng) < luck {
        return next_max(rng, range.wrapping_mul(10));
    }
    if luck < 0.0 && nf(rng) < -luck {
        return next_max(rng, range / 10);
    }
    next_max(rng, range)
}

/// `Luck.RollOnlyBadLuckExtreme(luck, range)`.
pub fn roll_only_bad_luck_extreme_value(luck: f32, range: i32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    if luck < 0.0 && nf(rng) < -luck {
        return next_max(rng, range / 10);
    }
    Ok(-1)
}

fn roll(state: &mut PlayerState, rng: &mut UnifiedRandom, f: fn(f32, i32, &mut UnifiedRandom) -> Result<i32, i32>) -> Result<PlayerCommand, i32> {
    let range = ArgReader::args(state).int()?;
    let v = f(state.record.luck, range, rng)?;
    finish(state, OutWriter::done().int(v).build()?)
}

fn roll_luck(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    roll(state, rng, roll_luck_value)
}

fn roll_bad_luck(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    roll(state, rng, roll_bad_luck_value)
}

fn roll_only_bad_luck(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    roll(state, rng, roll_only_bad_luck_value)
}

fn roll_bad_luck_extreme(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    roll(state, rng, roll_bad_luck_extreme_value)
}

fn roll_only_bad_luck_extreme(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    roll(state, rng, roll_only_bad_luck_extreme_value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_follow_the_managed_draw_order() {
        // Reference: the same formulas on a second stream (Luck.cs draws NextFloat, then Next(a, b), then Next(m)).
        for (luck, range) in [(0.0f32, 100), (0.5, 100), (-0.5, 100), (1.0, 7), (-1.0, 40)] {
            let mut a = UnifiedRandom::new(11);
            let mut b = UnifiedRandom::new(11);
            let v = roll_luck_value(luck, range, &mut a).unwrap();
            let expected = if luck > 0.0 && (b.next_double() as f32) < luck {
                let m = b.next_range(range / 2, range).unwrap();
                b.next_max(m).unwrap()
            } else if luck < 0.0 && (b.next_double() as f32) < -luck {
                let m = b.next_range(range, range * 2).unwrap();
                b.next_max(m).unwrap()
            } else {
                b.next_max(range).unwrap()
            };
            assert_eq!(v, expected, "luck {luck} range {range}");
            assert_eq!(a.next(), b.next(), "same number of draws");
        }
        let mut rng = UnifiedRandom::new(3);
        assert_eq!(roll_only_bad_luck_extreme_value(0.5, 100, &mut rng), Ok(-1));
        let args = PlayerCommand { ints: [50, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_ROLL_LUCK, args, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert!(status == 0 && (0..50).contains(&{ c.ints }[0]));
    }
}
