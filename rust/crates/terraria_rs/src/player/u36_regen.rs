//! ABI 34 unit 36 `regen`. **Ported** (integration gate I7): `UpdateLifeRegen` (576), `UpdateManaRegen` (577),
//! `HurtLifeRegen` (579) and `ApplyManaRegenerationDelay` (578).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_UPDATE_LIFE_REGEN` (576): `UpdateLifeRegen()` (**ported**, phases 0..=26 and 40..=43)
//! * `PLAYER_ENTRY_UPDATE_MANA_REGEN` (577): `UpdateManaRegen()` (**ported**)
//! * `PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY` (578): `ApplyManaRegenerationDelay()` (**ported**)
//! * `PLAYER_ENTRY_HURT_LIFE_REGEN` (579): `HurtLifeRegen(int dmg)` (**ported**)
//!
//! Source (pristine Player.cs): UpdateLifeRegen 19056-19505, HurtLifeRegen 19507-19513, ApplyManaRegenerationDelay 19515-19537,
//! UpdateManaRegen 19539-19688, ApplyNebulaBuffMana 19690-19710.
//!
//! Managed statements (CALLs): the scene getter 668 (vampire seed, campfire, heart lantern, desert and snow zones, the mana
//! estimate flag, the sitting toilet), `TryToPoop` (570), the flag and crimson dust (671, 672), `HurtLifeRegen`'s damage tracker
//! (669) and combat text with `SetOrRequestSpectating(-1)` (670), `KillMe` (146), the mana star sound and dust (673), and the
//! debug mana estimate block is not a call: it has no state effect (see `update_mana_regen`).
//!
//! Ids: presentation and service `player_unit_id(36, 0..=999)` = 236000..=236999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit36Regen.cs` (`PresentationUnit36` / `ServiceUnit36`).

use super::*;
use super::u12_tiles::kill_me;
use super::u30_equips::standing_still;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = ctx;
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_LIFE_REGEN => update_life_regen(state, host, rng),
        PLAYER_ENTRY_UPDATE_MANA_REGEN => update_mana_regen(state, host, rng),
        PLAYER_ENTRY_APPLY_MANA_REGENERATION_DELAY => apply_mana_regeneration_delay(state, host, ctx, rng),
        PLAYER_ENTRY_HURT_LIFE_REGEN => hurt_life_regen_entry(state),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// Scene getter bits (CALL 668), see the C# `PlayerRegenCalls.cs`.
pub const REGEN_BIT_VAMPIRE_SEED: u32 = 0;
pub const REGEN_BIT_CAMPFIRE: u32 = 1;
pub const REGEN_BIT_HEART_LANTERN: u32 = 2;
pub const REGEN_BIT_ZONE_DESERT: u32 = 3;
pub const REGEN_BIT_ZONE_SNOW: u32 = 4;
pub const REGEN_BIT_DRAW_MANA_ESTIMATES: u32 = 5;
pub const REGEN_BIT_SITTING_TOILET: u32 = 6;

/// Bit `b` of the scene read stashed in `extra[11]` (CALL 669's answer, resumed at phase 1).
fn stashed(state: &PlayerState, b: u32) -> bool {
    ((state.extra[11] as u32) >> b) & 1 != 0
}

/// `if (lifeRegen > 0) lifeRegen = 0; lifeRegenTime = 0f; lifeRegen -= dmg; if (drippingSlime) lifeRegen -= drip;`
fn dot(r: &mut PlayerRecord, dmg: i32, drip: i32) {
    if r.life_regen > 0 {
        r.life_regen = 0;
    }
    r.life_regen_time = 0f32;
    r.life_regen -= dmg;
    if r.dripping_slime != 0 {
        r.life_regen -= drip;
    }
}

// Phases of `UpdateLifeRegen` (state.phase): 0 the scene read (CALL 669); 1 the debuffs and the regeneration time (native; the
// sitting toilet's TryToPoop is CALL 570 at the end, then 2); 2 the numbers, the regeneration count and the flag dust (CALL
// 675, then 3); 3..=4 the 120-count loop (crimson dust CALL 676 at 4); 5 the choice of the damage loop; 6 the burn/suffocate
// damage loop; 10..=11 the starving loop; 20 the normal damage loop; 40..=43 `HurtLifeRegen` (returns to scratch-held phase).
// Locals: locals_f[0] = num5, extra[1] = flag, extra[2] / [3] = starving numbers, extra[4] = dmg, extra[5] = reason,
// extra[6] = the phase to return to after a hurt.

fn update_life_regen(state: &mut PlayerState, host: Option<&PlayerHostResult>, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            0 => return yield_at(state, 1, call(PLAYER_CALL_REGEN_SCENE_READ)),
            1 => {
                state.extra[11] = host.map(|h| h.ints[0]).unwrap_or(0);
                let input = state.input;
                let facts = state.facts;
                let who_mine = state.record.who_am_i == input.my_player;
                let campfire = who_mine && stashed(state, REGEN_BIT_CAMPFIRE);
                let heart = who_mine && stashed(state, REGEN_BIT_HEART_LANTERN);
                let r = &mut state.record;
                let flag = r.shiny_stone != 0 && standing_still(r) && r.item_animation == 0;
                state.extra[1] = flag as i32;
                if r.poisoned != 0 {
                    dot(r, 4, 0);
                }
                if r.venom != 0 {
                    dot(r, 30, 0);
                }
                if r.chlorophyte_spore != 0 {
                    dot(r, 30, 0);
                }
                if r.on_fire != 0 {
                    if r.life_regen > 0 {
                        r.life_regen = 0;
                    }
                    r.life_regen_time = 0f32;
                    if (state.extra[11] as u32 >> REGEN_BIT_VAMPIRE_SEED) & 1 != 0 {
                        r.life_regen -= 100;
                        if r.dripping_slime != 0 {
                            r.life_regen -= 100;
                        }
                    } else {
                        r.life_regen -= 8;
                        if r.dripping_slime != 0 {
                            r.life_regen -= 8;
                        }
                    }
                }
                if r.on_fire3 != 0 {
                    dot(r, 8, 8);
                }
                if r.on_frost_burn != 0 {
                    dot(r, 16, 16);
                }
                if r.on_frost_burn2 != 0 {
                    dot(r, 16, 16);
                }
                if r.on_fire2 != 0 {
                    dot(r, 24, 24);
                }
                if r.burned != 0 {
                    dot(r, 60, 60);
                }
                if r.suffocating != 0 {
                    dot(r, 40, 0);
                }
                if r.electrified != 0 {
                    if r.life_regen > 0 {
                        r.life_regen = 0;
                    }
                    r.life_regen_time = 0f32;
                    r.life_regen -= 8;
                    if r.control_left != 0 || r.control_right != 0 {
                        r.life_regen -= 32;
                    }
                }
                if r.tongued != 0 && input.has(PLAYER_WORLD_EXPERT) {
                    if r.life_regen > 0 {
                        r.life_regen = 0;
                    }
                    r.life_regen_time = 0f32;
                    r.life_regen -= 100;
                }
                if r.honey != 0 && r.life_regen < 0 {
                    r.life_regen += 4;
                    if r.life_regen > 0 {
                        r.life_regen = 0;
                    }
                }
                if r.life_regen < 0 && r.nebula_level_life > 0 {
                    r.life_regen = 0;
                }
                if flag && r.life_regen < 0 {
                    r.life_regen /= 2;
                }
                r.life_regen_time += 1f32;
                if r.used_aegis_crystal != 0 {
                    r.life_regen_time += 0.2f32;
                }
                if r.crimson_regen != 0 {
                    r.life_regen_time += 1f32;
                }
                if r.soul_drain > 0 {
                    r.life_regen_time += 2f32;
                }
                if flag {
                    if r.life_regen_time > 90f32 && r.life_regen_time < 1800f32 {
                        r.life_regen_time = 1800f32;
                    }
                    r.life_regen_time += 4f32;
                    r.life_regen += 4;
                }
                if r.honey != 0 {
                    r.life_regen_time += 2f32;
                    r.life_regen += 2;
                }
                if r.starving != 0 {
                    if r.life_regen > 0 {
                        r.life_regen = 0;
                    }
                    if r.life_regen_count > 0 {
                        r.life_regen_count = 0;
                    }
                    if r.life_regen_time > 0f32 {
                        r.life_regen_time = 0f32;
                    }
                    let mut num2 = 120 * r.stat_life_max2 / 3000;
                    if num2 < 4 {
                        num2 = 4;
                    }
                    r.life_regen = -num2;
                }
                if r.soul_drain > 0 {
                    let num3 = (5 + r.soul_drain) / 2;
                    r.life_regen_time += num3 as f32;
                    r.life_regen += num3;
                }
                if r.hearty_meal != 0 {
                    r.life_regen += 3 * 120 / 60;
                }
                if campfire {
                    r.life_regen += 1;
                }
                if heart {
                    r.life_regen += 2;
                }
                if r.bleed != 0 {
                    r.life_regen_time = 0f32;
                }
                let mut num5 = 0f32;
                for t in [300f32, 600.0, 900.0, 1200.0, 1500.0, 1800.0, 2400.0, 3000.0] {
                    if r.life_regen_time >= t {
                        num5 += 1f32;
                    }
                }
                if flag {
                    let mut num6 = r.life_regen_time - 3000f32;
                    num6 /= 300f32;
                    if num6 > 0f32 {
                        if num6 > 30f32 {
                            num6 = 30f32;
                        }
                        num5 += num6;
                    }
                } else if r.life_regen_time >= 3600f32 {
                    num5 += 1f32;
                    r.life_regen_time = 3600f32;
                }
                if (facts.helper_flags & PLAYER_HELPER_SITTING != 0) || (facts.helper_flags & PLAYER_HELPER_SLEEPING != 0) {
                    r.life_regen_time += 3f32;
                    num5 *= 1.3f32;
                }
                state.locals_f[0] = num5;
                if facts.helper_flags & PLAYER_HELPER_SITTING != 0 && stashed(state, REGEN_BIT_SITTING_TOILET) {
                    state.phase = 2;
                    return yield_at(state, 2, call(PLAYER_CALL_TRY_TO_POOP));
                }
                state.phase = 2;
            }
            2 => {
                let input = state.input;
                let facts = state.facts;
                let who_mine = state.record.who_am_i == input.my_player;
                let campfire = who_mine && stashed(state, REGEN_BIT_CAMPFIRE);
                let r = &mut state.record;
                let flag = state.extra[1] != 0;
                let mut num5 = state.locals_f[0];
                num5 = if r.velocity_x != 0f32 && r.grappling[0] < 0 { num5 * 0.5f32 } else { num5 * 1.25f32 };
                if r.crimson_regen != 0 {
                    num5 *= 1.5f32;
                }
                if r.shiny_stone != 0 {
                    num5 *= 1.1f32;
                }
                if campfire {
                    num5 *= 1.1f32;
                }
                if input.has(PLAYER_WORLD_EXPERT) && r.well_fed == 0 {
                    num5 = if r.shiny_stone == 0 { num5 / 2f32 } else { num5 * 0.75f32 };
                }
                if r.rabid != 0 {
                    num5 = if r.shiny_stone == 0 { num5 / 2f32 } else { num5 * 0.75f32 };
                }
                let num7 = r.stat_life_max2 as f32 / 400f32 * 0.85f32 + 0.15f32;
                num5 *= num7;
                r.life_regen += (num5 as f64).round_ties_even() as i32;
                r.life_regen_count += r.life_regen;
                if r.palladium_regen != 0 {
                    r.life_regen_count += 4;
                }
                let _ = facts;
                if flag && r.life_regen > 0 && r.stat_life < r.stat_life_max2 {
                    r.life_regen_count += 1;
                    let first = rng.next_range(0, 30000).map_err(|_| PLAYER_ERR_RNG)? as f32;
                    let dust = first < r.life_regen_time || rng.next_range(0, 30).map_err(|_| PLAYER_ERR_RNG)? == 0;
                    if dust {
                        state.phase = 3;
                        return yield_at(state, 3, call(PLAYER_CALL_REGEN_FLAG_DUST));
                    }
                }
                state.phase = 3;
            }
            3 => {
                if state.record.life_regen_count >= 120 {
                    state.record.life_regen_count -= 120;
                    if state.record.stat_life < state.record.stat_life_max2 {
                        state.record.stat_life += 1;
                        if state.record.crimson_regen != 0 {
                            return yield_at(state, 4, call(PLAYER_CALL_CRIMSON_REGEN_DUST));
                        }
                    }
                    if state.record.stat_life > state.record.stat_life_max2 {
                        state.record.stat_life = state.record.stat_life_max2;
                    }
                    continue;
                }
                state.phase = 5;
            }
            4 => {
                if state.record.stat_life > state.record.stat_life_max2 {
                    state.record.stat_life = state.record.stat_life_max2;
                }
                state.phase = 3;
            }
            5 => {
                let r = &state.record;
                let input = state.input;
                if r.burned != 0 || r.suffocating != 0 || (r.tongued != 0 && input.has(PLAYER_WORLD_EXPERT)) {
                    state.phase = 6;
                } else {
                    state.phase = 9;
                }
            }
            6 => {
                if state.record.life_regen_count <= -600 {
                    state.record.life_regen_count += 600;
                    let reason = if state.record.suffocating != 0 {
                        7
                    } else if state.record.tongued != 0 {
                        12
                    } else {
                        8
                    };
                    hurt_setup(state, 6, 5, reason);
                    continue;
                }
                return finish(state, done());
            }
            9 => {
                if state.record.starving != 0 {
                    state.phase = 10;
                } else {
                    state.phase = 20;
                }
            }
            10 => {
                let input = state.input;
                let _ = input;
                let r = &state.record;
                let num12 = (r.stat_life_max2 / 50).max(2);
                let dmg = if stashed(state, REGEN_BIT_ZONE_DESERT) || stashed(state, REGEN_BIT_ZONE_SNOW) { num12 * 2 } else { num12 };
                state.extra[2] = 120 * num12;
                state.extra[3] = dmg;
                state.phase = 11;
            }
            11 => {
                if state.record.life_regen_count <= -state.extra[2] {
                    state.record.life_regen_count += state.extra[2];
                    let dmg = state.extra[3];
                    hurt_setup(state, 11, dmg, 18);
                    continue;
                }
                return finish(state, done());
            }
            20 => {
                if state.record.life_regen_count <= -120 {
                    let num14 = (state.record.life_regen_count / -120).min(4);
                    state.record.life_regen_count += 120 * num14;
                    let r = &state.record;
                    let reason = if r.vampire_burning_in_sunlight != 0 {
                        22
                    } else if r.poisoned != 0 || r.venom != 0 {
                        9
                    } else if r.electrified != 0 {
                        10
                    } else if r.chlorophyte_spore != 0 {
                        23
                    } else {
                        8
                    };
                    hurt_setup(state, 20, num14, reason);
                    continue;
                }
                return finish(state, done());
            }
            40 => return yield_at(state, 41, OutWriter::call(PLAYER_CALL_HURT_LIFE_REGEN_TRACKER).int(state.extra[4]).build()?),
            41 => {
                state.record.stat_life -= state.extra[4];
                return yield_at(state, 42, OutWriter::call(PLAYER_CALL_HURT_LIFE_REGEN_TEXT).int(state.extra[4]).build()?);
            }
            42 => {
                if state.record.stat_life <= 0 && state.record.who_am_i == state.input.my_player {
                    state.phase = 43;
                    return yield_at(state, 43, kill_me(state.extra[5]));
                }
                state.phase = state.extra[6] as u16;
            }
            43 => state.phase = state.extra[6] as u16,
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `HurtLifeRegen(dmg)` (pristine 19507): the state of the hurt sub-machine (phase 40), returning to `ret`.
fn hurt_setup(state: &mut PlayerState, ret: u16, dmg: i32, reason: i32) {
    state.extra[4] = dmg;
    state.extra[5] = reason;
    state.extra[6] = ret as i32;
    state.phase = 40;
}

/// `HurtLifeRegen(int dmg)` entry (pristine 19507): the tracker, `statLife -= dmg`, the combat text and the spectating reset.
fn hurt_life_regen_entry(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let dmg = ArgReader::args(state).int()?;
            state.extra[4] = dmg;
            yield_at(state, 1, OutWriter::call(PLAYER_CALL_HURT_LIFE_REGEN_TRACKER).int(dmg).build()?)
        }
        1 => {
            state.record.stat_life -= state.extra[4];
            yield_at(state, 2, OutWriter::call(PLAYER_CALL_HURT_LIFE_REGEN_TEXT).int(state.extra[4]).build()?)
        }
        2 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// `UpdateManaRegen()` (pristine 19539). Phases: 0 the scene read (CALL 668); 1 the native part up to the loop (the debug
// estimate block is skipped, see there); 2 the loop; 3 the star sound and dust (CALL 673), 4 after it.
// Locals: extra[7] = flag (itemAnimation or reuseDelay), extra[8] = flag2, extra[9] = flag3, extra[10] = the estimate flag.

fn update_mana_regen(state: &mut PlayerState, host: Option<&PlayerHostResult>, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            0 => return yield_at(state, 1, call(PLAYER_CALL_REGEN_SCENE_READ)),
            1 => {
                let input = state.input;
                let r = &mut state.record;
                let flag = r.item_animation > 0 || r.reuse_delay > 0;
                state.extra[7] = flag as i32;
                // ApplyNebulaBuffMana (pristine 19690).
                if r.nebula_level_mana > 0 {
                    let num = 6;
                    r.nebula_mana_counter += r.nebula_level_mana;
                    if r.nebula_mana_counter >= num {
                        r.nebula_mana_counter -= num;
                        r.stat_mana += 1;
                        if r.stat_mana >= r.stat_mana_max2 {
                            r.stat_mana = r.stat_mana_max2;
                        }
                    }
                } else {
                    r.nebula_mana_counter = 0;
                }
                if r.mana_regen_delay > 0f32 {
                    r.mana_regen_delay -= 1f32;
                    r.mana_regen_delay -= r.mana_regen_delay_bonus;
                    let stand = standing_still(r);
                    if stand || r.grappling[0] >= 0 || r.mana_regen_buff != 0 {
                        r.mana_regen_delay -= 1f32;
                    }
                    if r.used_arcane_crystal != 0 {
                        r.mana_regen_delay -= 0.05f32;
                    }
                }
                let mut flag2 = r.mana_regen_delay <= 0f32;
                let mut flag3 = false;
                let mana_v2 = input.has(PLAYER_WORLD_MANA_V2);
                if mana_v2 && !flag2 && r.mana_regen_delay < 4f32 {
                    flag2 = true;
                    flag3 = true;
                }
                if flag2 {
                    let num5i = r.stat_mana_max2 / 3 + r.mana_regen_bonus + 1;
                    r.mana_regen = num5i;
                    if standing_still(r) || r.grappling[0] >= 0 || r.mana_regen_buff != 0 {
                        r.mana_regen += num5i;
                    }
                    if r.used_arcane_crystal != 0 {
                        r.mana_regen += r.stat_mana_max2 / 50;
                    }
                    let num6 = r.stat_mana as f32 / r.stat_mana_max2 as f32;
                    let num9 = if r.mana_regen_buff != 0 { 1f32 } else { 0.5f32 };
                    let mut num10 = num9 + (1f32 - num9) * num6;
                    num10 = if r.mana_regen_buff == 0 { num10 * 1f32 } else { num10 * 1f32 };
                    if mana_v2 && flag3 {
                        num10 *= 0.05f32;
                    }
                    r.mana_regen = ((r.mana_regen as f32) * num10) as i32;
                    if r.mana_regen < 2 {
                        r.mana_regen = 2;
                    }
                } else {
                    r.mana_regen = 0;
                }
                state.extra[8] = flag2 as i32;
                state.extra[9] = flag3 as i32;
                // The debug estimate block of pristine 19583-19627 is skipped: it computes locals and discards a formatted
                // string (`f.ToString("F2")`), so it has no state effect (DebugOptions.DrawManaEstimates is true by default).
                state.extra[11] = host.map(|h| h.ints[0]).unwrap_or(0);
                state.phase = 2;
            }
            2 => {
                let r = &mut state.record;
                r.mana_regen_count += r.mana_regen;
                if r.mana_regen_count >= 120 {
                    state.phase = 3;
                } else {
                    return finish(state, done());
                }
            }
            3 => {
                let flag = state.extra[7] != 0;
                let mana_v2 = state.input.has(PLAYER_WORLD_MANA_V2);
                let r = &mut state.record;
                if r.mana_regen_count < 120 {
                    return finish(state, done());
                }
                let mut flag4 = false;
                r.mana_regen_count -= 120;
                if r.stat_mana < r.stat_mana_max2 {
                    r.stat_mana += 1;
                    flag4 = true;
                }
                if mana_v2 && flag {
                    flag4 = false;
                }
                if r.stat_mana < r.stat_mana_max2 {
                    continue;
                }
                if r.who_am_i == state.input.my_player && flag4 {
                    state.phase = 4;
                    return yield_at(state, 4, call(PLAYER_CALL_MANA_STAR_BURST));
                }
                state.record.stat_mana = state.record.stat_mana_max2;
            }
            4 => {
                state.record.stat_mana = state.record.stat_mana_max2;
                state.phase = 3;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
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

    #[test]
    fn life_and_mana_entries_start_with_the_scene_read_and_hurt_calls() {
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_LIFE_REGEN, PlayerCommand::default(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((status, { c.ints }[0]), (0, PLAYER_CALL_REGEN_SCENE_READ));
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_MANA_REGEN, PlayerCommand::default(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((status, { c.ints }[0]), (0, PLAYER_CALL_REGEN_SCENE_READ));
        let args = PlayerCommand { ints: [5, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_HURT_LIFE_REGEN, args, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((status, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CALL_HURT_LIFE_REGEN_TRACKER, 5));
    }

    #[test]
    fn dot_writes_the_pristine_pair() {
        let mut r = PlayerRecord { life_regen: 3, life_regen_time: 9.0, dripping_slime: 1, ..PlayerRecord::default() };
        dot(&mut r, 4, 8);
        assert_eq!(({ r.life_regen }, { r.life_regen_time }), (-12, 0.0));
    }
}
