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
use super::buffs::add_buff;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    // PLAYER_ENTRY_ROLL_BAD_LUCK_EXTREME (566) is deliberately NOT admitted: `RollBadLuckExtreme` has no caller anywhere in the
    // pristine source, so nothing can reach it. Its code is retained below, unreachable, and the un-admission is recorded in
    // plans/player-abi34-brief.md (ABI 34, entry 566). Reverse by adding the entry back here if the owner decides otherwise.
    ADMITTED
        || matches!(
            entry,
            PLAYER_ENTRY_ROLL_LUCK
                | PLAYER_ENTRY_ROLL_BAD_LUCK
                | PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK
                | PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK_EXTREME
                | PLAYER_ENTRY_UPDATE_LUCK
                | PLAYER_ENTRY_UPDATE_LUCK_FACTORS
                | PLAYER_ENTRY_RECALCULATE_LUCK
                | PLAYER_ENTRY_ADD_COIN_LUCK
                | PLAYER_ENTRY_UPDATE_SUN_SCORCH
                | PLAYER_ENTRY_UPDATE_BIOMES
        )
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_LUCK => update_luck(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_LUCK_FACTORS => update_luck_factors(state, host, ctx, rng),
        PLAYER_ENTRY_RECALCULATE_LUCK => recalculate_luck_entry(state),
        PLAYER_ENTRY_ROLL_LUCK => roll_luck(state, host, ctx, rng),
        PLAYER_ENTRY_ROLL_BAD_LUCK => roll_bad_luck(state, host, ctx, rng),
        PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK => roll_only_bad_luck(state, host, ctx, rng),
        PLAYER_ENTRY_ROLL_BAD_LUCK_EXTREME => roll_bad_luck_extreme(state, host, ctx, rng),
        PLAYER_ENTRY_ROLL_ONLY_BAD_LUCK_EXTREME => roll_only_bad_luck_extreme(state, host, ctx, rng),
        PLAYER_ENTRY_ADD_COIN_LUCK => add_coin_luck(state),
        PLAYER_ENTRY_UPDATE_SUN_SCORCH => update_sun_scorch(state, host),
        PLAYER_ENTRY_UPDATE_BIOMES => update_biomes(state, host),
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

// ---------------------------------------------------------------------------------------------------------------------
// ABI 34 gate I6 (plans/58): UpdateLuck (560), UpdateLuckFactors (561), RecalculateLuck (562), AddCoinLuck (568),
// UpdateSunScorch (569), UpdateBiomes (570). The luck arithmetic is native; `TryRecalculatingTorchLuck` (tile scan),
// the sun scorch body (sizzle sound, buffs, achievements) and the biome body (SceneMetrics reads) are managed statements:
// CALLs 652, 654 and 653. The luck sync message is CALL 655.
//
// Phases of UpdateLuck / UpdateLuckFactors: 0 ladybug time, coin decay and (owner) the torch recalculation (CALL 652), 1
// the torch change flag, 2 the broken-mirror timer (owner), 3 RecalculateLuck (UpdateLuck only, native) and the luck sync
// (CALL 655, owner, UpdateLuck only), finished.

/// The luck math shared by 560 / 561: phases 0..=2 as above; `full` = the UpdateLuck tail (recalculate and sync).
fn luck_chain(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom, full: bool) -> Result<PlayerCommand, i32> {
    loop {
        let ph0 = state.phase;
        if (100..400).contains(&ph0) {
            match super::torch::torch_step(state, host, ctx, rng)? {
                Some(c) => return Ok(c),
                None => continue,
            }
        }
        match state.phase {
            0 => {
                ladybug_luck_time(&mut state.record, state.input.day_rate);
                coin_luck_decay(&mut state.record, state.input.day_rate);
                if state.record.who_am_i == state.input.my_player {
                    // TryRecalculatingTorchLuck (native, the torch part; it returns to phase 1).
                    state.scratch_f[0] = state.record.torch_luck;
                    super::torch::begin(state, 1);
                    continue;
                }
                state.phase = 2;
            }
            1 => {
                if state.record.torch_luck != state.scratch_f[0] {
                    state.record.luck_needs_sync = 1;
                }
                state.phase = 2;
            }
            2 => {
                if state.record.who_am_i == state.input.my_player {
                    broken_mirror_luck(&mut state.record, state.input.day_rate);
                }
                if !full {
                    return finish(state, done());
                }
                state.phase = 3;
            }
            3 => {
                let input = state.input;
                recalculate_luck(&mut state.record, &input);
                state.phase = 4;
            }
            4 => {
                if state.record.luck_needs_sync != 0 && state.record.who_am_i == state.input.my_player {
                    state.record.luck_needs_sync = 0;
                    return yield_at(state, 5, call(PLAYER_CALL_SEND_LUCK_SYNC));
                }
                return finish(state, done());
            }
            5 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
        let _ = host;
    }
}

/// `UpdateLuck()` (pristine 29295).
fn update_luck(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    luck_chain(state, host, ctx, rng, true)
}

/// `UpdateLuckFactors()` (pristine 29375).
fn update_luck_factors(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    luck_chain(state, host, ctx, rng, false)
}

/// `RecalculateLuck()` (pristine 29391).
fn recalculate_luck_entry(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let input = state.input;
    recalculate_luck(&mut state.record, &input);
    finish(state, done())
}

/// `UpdateLadyBugLuckTime()` (pristine 18950).
fn ladybug_luck_time(r: &mut PlayerRecord, day_rate: i32) {
    if r.lady_bug_luck_time_left > 0 {
        r.lady_bug_luck_time_left -= day_rate;
        if r.lady_bug_luck_time_left < 0 {
            r.lady_bug_luck_time_left = 0;
        }
    } else if r.lady_bug_luck_time_left < 0 {
        r.lady_bug_luck_time_left += day_rate;
        if r.lady_bug_luck_time_left > 0 {
            r.lady_bug_luck_time_left = 0;
        }
    }
}

/// `UpdateCoinLuck()` (pristine 18217): `coinLuck *= Math.Pow(0.9999, Main.dayRate)`, cut below 0.25.
fn coin_luck_decay(r: &mut PlayerRecord, day_rate: i32) {
    if !(r.coin_luck <= 0f32) {
        r.coin_luck *= (0.9999f64.powf(day_rate as f64)) as f32;
        if (r.coin_luck as f64) < 0.25 {
            r.coin_luck = 0f32;
        }
    }
}

/// `CalculateCoinLuck()` (pristine 18229).
fn calculate_coin_luck(r: &PlayerRecord) -> f32 {
    let c = r.coin_luck;
    if c == 0f32 {
        0f32
    } else if c > 249000f32 {
        0.2f32
    } else if c > 24900f32 {
        0.175f32
    } else if c > 2490f32 {
        0.15f32
    } else if c > 249f32 {
        0.125f32
    } else if (c as f64) > 24.9 {
        0.1f32
    } else if (c as f64) > 2.49 {
        0.075f32
    } else if (c as f64) > 0.249 {
        0.05f32
    } else {
        0.025f32
    }
}

/// `GetLadyBugLuck()` (pristine 18270); NPC.ladyBugGoodLuckTime = 43200, ladyBugBadLuckTime = -10800.
fn ladybug_luck(r: &PlayerRecord) -> f32 {
    if r.lady_bug_luck_time_left > 0 {
        r.lady_bug_luck_time_left as f32 / 43200f32
    } else if r.lady_bug_luck_time_left < 0 {
        (0f32 - r.lady_bug_luck_time_left as f32) / -10800f32
    } else {
        0f32
    }
}

/// `UpdateBrokenMirrorLuck()` (pristine 29420).
fn broken_mirror_luck(r: &mut PlayerRecord, day_rate: i32) {
    let flag = r.broken_mirror_bad_luck != 0;
    if r.broken_mirror_bad_luck_time > 0 {
        r.broken_mirror_bad_luck = 1;
        r.broken_mirror_bad_luck_time -= day_rate;
        if r.broken_mirror_bad_luck_time < 0 {
            r.broken_mirror_bad_luck_time = 0;
        }
    } else {
        r.broken_mirror_bad_luck = 0;
    }
    if (r.broken_mirror_bad_luck != 0) != flag {
        r.luck_needs_sync = 1;
    }
}

/// `RecalculateLuck()` (pristine 29391), the float order of the pristine statements.
fn recalculate_luck(r: &mut PlayerRecord, input: &PlayerWorldInput) {
    r.luck = ladybug_luck(r) * 0.2f32 + r.torch_luck * 0.2f32;
    r.luck += (r.luck_potion as i32) as f32 * 0.1f32;
    r.luck += (r.kite_luck_level as i32) as f32 * 0.1f32 / 3f32;
    if r.used_galaxy_pearl != 0 {
        r.luck += 0.03f32;
    }
    if input.has(PLAYER_WORLD_LANTERNS_UP) {
        r.luck += 0.3f32;
    }
    if r.has_garden_gnome_nearby != 0 {
        r.luck += 0.2f32;
    }
    if r.stinky != 0 {
        r.luck -= 0.25f32;
    }
    r.luck += r.equipment_based_luck_bonus;
    r.luck += calculate_coin_luck(r);
    if r.broken_mirror_bad_luck != 0 {
        r.luck -= 0.25f32;
    }
}

/// `AddCoinLuck(Vector2 coinPosition, int coinAmount)` (pristine 18204).
fn add_coin_luck(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let (cx, cy) = a.vec2()?;
    let amount = a.int()?;
    let (px, py) = state.record.center();
    let (dx, dy) = (cx - px, cy - py);
    let dist = (dx * dx + dy * dy).sqrt();
    if state.record.dead == 0 && dist < 1000f32 {
        let r = &mut state.record;
        r.coin_luck += amount as f32;
        if r.coin_luck > 1000000f32 {
            r.coin_luck = 1000000f32;
        }
        r.luck_needs_sync = 1;
    }
    finish(state, done())
}

/// Zone bit positions of the biome read (CALL 661, C# PlayerBiomeCalls.cs), in the order of `UpdateBiomes`'s assignments.
pub const BIOME_BIT_GNOME: u32 = 33;
pub const BIOME_BIT_SEED: u32 = 34;
pub const BIOME_BIT_GLOWSHROOM: u32 = 14;
pub const BIOME_BIT_GRAVEYARD: u32 = 16;

/// `UpdateBiomes()` (pristine 16804). Phases: 0 the scene read (CALL 661: the zone bits lo/hi in ints[0..2], the town NPC
/// count ints[2], the wall of the center tile ints[3], `InWorld(point, 1)` ints[4] and wall>0 behind ints[5], Main.UnderworldLayer
/// floats[0]); 1 the native part and the achievement list (scratch[0] = count, scratch[1] = next index, scratch[2..=5] events);
/// 2 the zone write (CALL 662); 3 each achievement event (CALL 663), in order, then DONE.
fn update_biomes(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => yield_at(state, 1, call(PLAYER_CALL_BIOME_SCENE_READ)),
        1 => {
            let h = host.ok_or(PLAYER_ERR_BAD_HOST)?;
            let bits = (h.ints[0] as u32 as u64) | ((h.ints[1] as u32 as u64) << 32);
            let bit = |b: u32| (bits >> b) & 1 != 0;
            let in_world = h.ints[4] != 0;
            let wall = h.ints[5];
            let r = &mut state.record;
            r.town_np_cs = h.ints[2];
            r.behind_back_wall = (h.ints[6] != 0) as u8;
            if r.has_garden_gnome_nearby != bit(BIOME_BIT_GNOME) as u8 {
                r.luck_needs_sync = 1;
                r.has_garden_gnome_nearby = bit(BIOME_BIT_GNOME) as u8;
            }
            let mut events: Vec<i32> = Vec::new();
            if r.dead == 0 {
                if in_world {
                    match wall {
                        86 => events.push(12),
                        62 => events.push(13),
                        _ => {}
                    }
                }
                if r.funkytown_achievement_check_cooldown > 0 {
                    r.funkytown_achievement_check_cooldown -= 1;
                }
                if bit(BIOME_BIT_SEED) {
                    events.push(26);
                }
                let py = r.position_y / 16f32;
                let cooldown0 = r.funkytown_achievement_check_cooldown == 0;
                if py > h.floats[0] {
                    events.push(14);
                } else if cooldown0 && (py as f64) < state.input.world_surface && bit(BIOME_BIT_GLOWSHROOM) {
                    events.push(15);
                } else if cooldown0 && bit(BIOME_BIT_GRAVEYARD) {
                    events.push(18);
                }
            } else {
                r.funkytown_achievement_check_cooldown = 100;
            }
            state.scratch[0] = events.len() as i32;
            state.scratch[1] = 0;
            for (k, e) in events.iter().enumerate().take(4) {
                state.scratch[2 + k] = *e;
            }
            state.scratch[6] = (bits >> 32) as i32;
            return yield_at(state, 3, OutWriter::call(PLAYER_CALL_BIOME_ZONE_WRITE).int(bits as u32 as i32).int(state.scratch[6]).build()?);
        }
        3 => {
            let idx = state.scratch[1];
            if idx >= state.scratch[0] {
                return finish(state, done());
            }
            let ev = state.scratch[2 + idx as usize];
            state.scratch[1] = idx + 1;
            return yield_at(state, 3, OutWriter::call(PLAYER_CALL_ACHIEVEMENT_SPECIAL_EVENT).int(ev).build()?);
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `UpdateSunScorch()` (pristine 28868). Phases: 0 owner check, the exposure (CALL 667); 1 `UpdateSunScorchValues` native
/// and the sizzle (CALL 664, lerp as a float); 2 the burning test and the frame (CALL 665); 3 the immunity clear and the
/// on-fire particle (CALL 666); 4..=6 the three `AddBuff`s (native, `from_net_pvp` false); 7 `mount.TryDismount` (CALL 160);
/// 8 the wings and boots reset, DONE.
fn update_sun_scorch(state: &mut PlayerState, _host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            0 => {
                if state.record.who_am_i != state.input.my_player {
                    return finish(state, done());
                }
                return yield_at(state, 1, call(PLAYER_CALL_VAMPIRE_SUNLIGHT_EXPOSURE));
            }
            1 => {
                let r = &mut state.record;
                let num = r.sun_scorch_counter;
                state.scratch[0] = num;
                let mut dec = 6;
                if r.dead != 0 {
                    r.vampire_burning_in_sunlight = 0;
                    dec = 2;
                }
                let delta = if r.vampire_burning_in_sunlight != 0 { 1 } else { -dec };
                r.sun_scorch_counter = (r.sun_scorch_counter + delta).clamp(0, 300);
                let v = r.sun_scorch_counter as f32;
                let lerp = if v <= 0f32 {
                    0f32
                } else if v >= 120f32 {
                    1f32
                } else {
                    (v - 0f32) / (120f32 - 0f32)
                };
                return yield_at(state, 2, OutWriter::call(PLAYER_CALL_SUN_SCORCH_SIZZLE).float(lerp).build()?);
            }
            2 => {
                if state.record.vampire_burning_in_sunlight == 0 || state.record.sun_scorch_counter < 120 {
                    return finish(state, done());
                }
                if state.scratch[0] < 120 {
                    return yield_at(state, 3, OutWriter::call(PLAYER_CALL_SUN_SCORCH_FRAME).int(state.scratch[0]).build()?);
                }
                state.phase = 3;
            }
            3 => {
                state.record.buff_immune = [0u32; 13];
                if state.record.on_fire == 0 {
                    return yield_at(state, 4, call(PLAYER_CALL_VAMPIRE_ON_FIRE_PARTICLE));
                }
                state.phase = 4;
            }
            4 | 5 | 6 => {
                let t = match state.phase {
                    4 => 24,
                    5 => 23,
                    _ => 32,
                };
                let next = state.phase + 1;
                let input = state.input;
                if let Some(c) = add_buff(&mut state.record, &input, t, 3, false)? {
                    return yield_at(state, next, c);
                }
                state.phase = next;
            }
            7 => {
                if state.facts.mount_active() {
                    return yield_at(state, 8, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
                }
                state.phase = 8;
            }
            8 => {
                state.record.wings_logic = 0;
                state.record.rocket_boots = 0;
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner's UpdateLuck yields the torch row scan from the torch machine; the state must be resumable (regression:
    /// the client play test of 2026-12-01 failed entries 560/561 with BAD_STATE after one command, because the torch
    /// machine returned its command without setting `waiting`, and waiting 0 is DONE).
    #[test]
    fn the_owners_luck_chain_resumes_after_the_torch_scan() {
        // The torch scans read the native grid when one is installed (10b-8 part 4); this test is the grid-off path.
        let _g = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        *crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner()) = None;
        let record = PlayerRecord { who_am_i: 0, next_torch_luck_check_center_y: 1600.0 * 16.0, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 0, world_surface: 0.0, max_tiles_x: 4200, max_tiles_y: 2400, ..PlayerWorldInput::default() };
        let (status, mut state, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_LUCK, PlayerCommand::default(), record, PlayerFacts::default(), input);
        assert_eq!(status, 0);
        assert_eq!({ c.kind }, PLAYER_CMD_CALL, "the owner's chain yields the torch row scan");
        assert_eq!({ state.waiting }, { c.kind }, "waiting follows the yielded command");
        let (ps, ns, js) = crate::player::tests::tables_empty();
        // A null tile in the row: the torch part returns to the chain, which then runs to its end.
        let host = PlayerHostResult { rng: state.rng, bool_value: 1, ..PlayerHostResult::default() };
        let mut out = PlayerCommand::default();
        let prev = *state;
        let status = trs_player_update_resume(&prev, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, js.as_ptr(), 1000, std::ptr::null_mut(), 0, &mut *state, &mut out);
        assert_eq!(status, 0, "the resume is accepted");
    }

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

    #[test]
    fn luck_arithmetic_and_calls() {
        // Recalculate: potion 2 -> 0.2, stinky -0.25, coin tier 0.025 for coinLuck 0.1 (> 0.0 only when set).
        let mut r = PlayerRecord { luck_potion: 2, stinky: 1, coin_luck: 0.1, ..PlayerRecord::default() };
        recalculate_luck(&mut r, &PlayerWorldInput::default());
        assert!((r.luck - (0.2 - 0.25 + 0.025)).abs() < 1e-6);
        assert_eq!(calculate_coin_luck(&PlayerRecord { coin_luck: 300.0, ..PlayerRecord::default() }), 0.125);
        assert_eq!(calculate_coin_luck(&PlayerRecord::default()), 0.0);
        // Ladybug good luck: 43200 ticks left gives 1.0 weight.
        assert_eq!(ladybug_luck(&PlayerRecord { lady_bug_luck_time_left: 43200, ..PlayerRecord::default() }), 1.0);
        // Time decay steps toward zero by dayRate.
        let mut r = PlayerRecord { lady_bug_luck_time_left: 5, ..PlayerRecord::default() };
        ladybug_luck_time(&mut r, 2);
        assert_eq!({ r.lady_bug_luck_time_left }, 3);
        // AddCoinLuck near the player adds coins and asks for a sync; far away does nothing.
        let r = PlayerRecord { position_x: 0.0, position_y: 0.0, width: 20, height: 20, ..PlayerRecord::default() };
        let args = PlayerCommand { floats: [10.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ints: [5, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (status, state, _) = crate::player::tests::run_entry(PLAYER_ENTRY_ADD_COIN_LUCK, args, r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(status, 0);
        assert_eq!(({ state.record.coin_luck }, { state.record.luck_needs_sync }), (5.0, 1));
        let args = PlayerCommand { floats: [5000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ints: [5, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (_, state, _) = crate::player::tests::run_entry(PLAYER_ENTRY_ADD_COIN_LUCK, args, PlayerRecord { width: 20, height: 20, ..PlayerRecord::default() }, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!({ state.record.coin_luck }, 0.0);
        // The owner's UpdateLuckFactors asks the torch recalculation (CALL 652) first.
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_LUCK_FACTORS, PlayerCommand::default(), PlayerRecord { who_am_i: 0, ..PlayerRecord::default() }, PlayerFacts::default(), PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() });
        // ABI 34 gate I9 decision 1: the torch part is native; with no torch at the scan row the chain finishes at once.
        assert_eq!((status, { c.kind } as i32), (0, PLAYER_CMD_DONE as i32));
        // A non-owner finishes at once.
        let (_, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_LUCK_FACTORS, PlayerCommand::default(), PlayerRecord { who_am_i: 1, ..PlayerRecord::default() }, PlayerFacts::default(), PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() });
        assert_eq!({ c.kind } as i32, PLAYER_CMD_DONE as i32);
    }

    #[test]
    fn biome_and_sun_scorch_entry_phases() {
        // UpdateBiomes first reads the scene (CALL 661).
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_BIOMES, PlayerCommand::default(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((status, { c.ints }[0]), (0, PLAYER_CALL_BIOME_SCENE_READ));
        // UpdateSunScorch for a player that is not mine is done at once.
        let (_, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_SUN_SCORCH, PlayerCommand::default(), PlayerRecord { who_am_i: 1, ..PlayerRecord::default() }, PlayerFacts::default(), PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() });
        assert_eq!({ c.kind } as i32, PLAYER_CMD_DONE as i32);
        // For mine, the exposure is CALL 667 first.
        let (_, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_SUN_SCORCH, PlayerCommand::default(), PlayerRecord { who_am_i: 0, ..PlayerRecord::default() }, PlayerFacts::default(), PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() });
        assert_eq!({ c.ints }[0], PLAYER_CALL_VAMPIRE_SUNLIGHT_EXPOSURE);
    }
}
