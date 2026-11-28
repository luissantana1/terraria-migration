//! ABI 31 unit 11 `select_a` (plans/npc-spawn-brief.md): segment A of the select chain, entry 176
//! `Spawner.SpawnAnNPC(x, y, tileType, wallType, xRange, target)` (args i0..i5). The chain (npc/update.rs
//! `select_chain`) is admitted only when units 11..=14 are all `ADMITTED`.
//!
//! Source (pristine NPC.cs): 1284-1296 the prologue (GetZombieSettings 5602-5626, GetGnomeChance = kit, maxValue,
//! tooWindyForButterflies, the wind flag; stored in `spawner.locals` at the `spawn_kit::LOCAL_*` slots for the later
//! segments), 1297-2635 the chain from `if (ZoneTowerNebula)` through the `else if (spawnFriendly)` block (towers,
//! sky, invasions, statue mimic, dual dungeon, living tree, bartender, spiders, underground desert, the water
//! branches, the bound town NPCs, the friendly critters), SharkSpawnChance 5565-5583 (the tile walk natively, the
//! projectile scan a service) and CheckToSpawnSpider 5797-5808. No match hands over to segment B.
//!
//! # Phases (0..=999)
//!
//! | phase | resumes after                                        |
//! |-------|------------------------------------------------------|
//! | 0     | start: prologue, then the chain from the towers      |
//! | 1     | service AnyDanger (sky branch, `flag5`)              |
//! | 2     | service IsThisAGoodPlaceForAStatueMimic              |
//! | 3     | service WorldGen.checkUnderground (underground desert) |
//! | 4, 5  | service SharkSpawnChance scan (first / hardmode second; ocean num16/num17 in scratch[0..2]) |
//! | 10    | a terminal spawn: DONE                               |
//! | 11    | the gnome (624) spawn: service timeLeft *= 10        |
//! | 12    | the timeLeft service: DONE                           |
//! | 13    | a spawn of a follow-up list (cattail dragonflies, fireflies, stink bugs, butterflies; extra[0..5]) |
//! | 14    | a spawn of the frog loop (612/613; extra[0], extra[3..5]) |
//! | 15    | a spawn of the kit's lava bait sub-machine           |
//! | 999   | DONE sent                                            |
//!
//! Ids: services `npc_unit_id(11, n)` = 161000.. (below); the C# host side is
//! `csharp/common/PortDiag/NpcUnit11SelectA.cs`.

use super::spawn_kit::{self as kit, any_npcs, cell_or_empty, count_npcs, next, next_range, roll_bad_luck, roll_bad_luck_extreme, roll_luck, solid_tile, Sub, LOCAL_CATTAIL_X, LOCAL_CATTAIL_Y, LOCAL_GNOME_CHANCE, LOCAL_MAGGOT_ZOMBIE_CHANCE, LOCAL_MAX_VALUE, LOCAL_SPAWN_ARMED_ZOMBIES, LOCAL_TOO_WINDY_FOR_BUTTERFLIES, LOCAL_TORCH_ZOMBIE_CHANCE, LOCAL_WINDY, LOCAL_ZOMBIE_STYLE};
use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = true;

/// Per-entry admission.
#[allow(dead_code)]
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == NPC_ENTRY_SPAWN_AN_NPC
}

/// `NPC.AnyDanger()` (no draws): int_value = bool.
pub const U11_S_ANY_DANGER: i32 = npc_unit_id(11, 0);
/// `NPC.IsThisAGoodPlaceForAStatueMimic(i1, i2)`: int_value = bool.
pub const U11_S_STATUE_MIMIC_PLACE: i32 = npc_unit_id(11, 1);
/// `WorldGen.checkUnderground(i1, i2)`: int_value = bool.
pub const U11_S_CHECK_UNDERGROUND: i32 = npc_unit_id(11, 2);
/// The projectile scan of `SharkSpawnChance` at the walked-up tile (i1, i2): int_value = 2 when an active
/// projectile 820 can hit `(i1 * 16 + 8, i2 * 16)`, else 10.
pub const U11_S_SHARK_SCAN: i32 = npc_unit_id(11, 3);
/// `Main.npc[i1].timeLeft *= 10` (the gnome spawned under a living tree).
pub const U11_S_TIME_LEFT_X10: i32 = npc_unit_id(11, 4);

const PH_START: u16 = 0;
const PH_DANGER: u16 = 1;
const PH_MIMIC: u16 = 2;
const PH_UNDERGROUND: u16 = 3;
const PH_SHARK1: u16 = 4;
const PH_SHARK2: u16 = 5;
const PH_SPAWNED: u16 = 10;
const PH_GNOME_SPAWNED: u16 = 11;
const PH_GNOME_TIME_LEFT: u16 = 12;
const PH_TAIL: u16 = 13;
const PH_FROGS: u16 = 14;
const PH_LAVA: u16 = 15;
const PH_DONE: u16 = 999;

/// The entry's arguments.
#[derive(Clone, Copy)]
struct A {
    x: i32,
    y: i32,
    tile_type: i32,
    wall_type: i32,
    x_range: bool,
}

impl A {
    fn of(state: &NpcAiState) -> Self {
        let i = { state.args.ints };
        Self { x: i[0], y: i[1], tile_type: i[2], wall_type: i[3], x_range: i[4] != 0 }
    }
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if state.args.kind as i32 != NPC_ENTRY_SPAWN_AN_NPC {
        return Err(NPC_ERR_BAD_STATE);
    }
    let a = A::of(state);
    match state.phase {
        PH_START => {
            if host.is_some() {
                return Err(NPC_ERR_BAD_STATE);
            }
            prologue(state, ctx, rng)?;
            chain_start(state, ctx, rng, &a)
        }
        PH_DANGER => {
            let flag5 = answer(host)?.int_value == 0;
            sky_rest(state, ctx, rng, &a, flag5)
        }
        PH_MIMIC => {
            if answer(host)?.int_value != 0 {
                return spawn_end(state, rng, a.x * 16 + 2, a.y * 16, 690);
            }
            after_mimic(state, ctx, rng, &a)
        }
        PH_UNDERGROUND => {
            if answer(host)?.int_value != 0 {
                return underground_desert(state, ctx, rng, &a);
            }
            after_desert(state, ctx, rng, &a)
        }
        PH_SHARK1 => {
            let chance = answer(host)?.int_value;
            if next(rng, chance)? == 0 {
                return at(state, rng, &a, 65);
            }
            if state.input.hard_mode != 0 {
                return shark_scan(state, &a, PH_SHARK2);
            }
            ocean_rest(state, rng, &a)
        }
        PH_SHARK2 => {
            let chance = answer(host)?.int_value;
            if next(rng, chance)? == 0 {
                return at(state, rng, &a, 692);
            }
            ocean_rest(state, rng, &a)
        }
        PH_SPAWNED | PH_GNOME_TIME_LEFT => {
            answer(host)?;
            Ok(finish(state))
        }
        PH_GNOME_SPAWNED => {
            let index = answer(host)?.int_value;
            Ok(service(state, U11_S_TIME_LEFT_X10, PH_GNOME_TIME_LEFT, index, 0))
        }
        PH_TAIL => {
            answer(host)?;
            run_tail(state, rng, &a)
        }
        PH_FROGS => {
            answer(host)?;
            run_frogs(state, rng)
        }
        PH_LAVA => {
            answer(host)?;
            run_lava(state, host, rng, &a)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Commands.

fn answer(host: Option<&NpcHostResult>) -> Result<&NpcHostResult, i32> {
    let h = host.ok_or(NPC_ERR_BAD_HOST)?;
    if h.status != 0 {
        return Err(NPC_ERR_BAD_HOST);
    }
    Ok(h)
}

fn finish(state: &mut NpcAiState) -> NpcCommand {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    done_with(0, 0.0)
}

fn service(state: &mut NpcAiState, id: i32, phase: u16, i1: i32, i2: i32) -> NpcCommand {
    let mut c = kit::kit_service(id);
    c.ints[1] = i1;
    c.ints[2] = i2;
    state.phase = phase;
    state.waiting = NPC_CMD_SERVICE;
    c
}

/// `SpawnNPC(px, py, t, start)`, resuming at `phase`.
fn spawn_cmd(state: &mut NpcAiState, rng: &mut UnifiedRandom, px: i32, py: i32, t: i32, start: i32, phase: u16) -> Result<NpcCommand, i32> {
    let c = kit::spawn_natural(state, rng, px, py, t, start, [0.0; 4], 255)?;
    state.phase = phase;
    state.waiting = NPC_CMD_SERVICE;
    Ok(c)
}

/// A spawn that ends the entry.
fn spawn_end(state: &mut NpcAiState, rng: &mut UnifiedRandom, px: i32, py: i32, t: i32) -> Result<NpcCommand, i32> {
    spawn_cmd(state, rng, px, py, t, 0, PH_SPAWNED)
}

/// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, t)`, ending the entry.
fn at(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A, t: i32) -> Result<NpcCommand, i32> {
    spawn_end(state, rng, a.x * 16 + 8, a.y * 16, t)
}

/// `SpawnNPC(spawnTileX * 16 + 8, tileY * 16, t)`, ending the entry.
fn at_y(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A, tile_y: i32, t: i32) -> Result<NpcCommand, i32> {
    spawn_end(state, rng, a.x * 16 + 8, tile_y * 16, t)
}

fn luck(state: &NpcAiState) -> f32 {
    state.spawner.luck
}

fn gold(state: &NpcAiState, rng: &mut UnifiedRandom) -> Result<bool, i32> {
    Ok(roll_luck(rng, luck(state), state.spawner.world.gold_critter_chance)? == 0)
}

// ---------------------------------------------------------------------------------------------------------------------
// Follow-up spawns (a first spawn, then a fixed list of `Main.rand.Next(max) ==/!= 0` tests, each spawning on success).

const TAIL_CATTAIL: i32 = 1; // dragonflies (RollDragonflyType after the test) at -16 / +16
const TAIL_FIREFLY: i32 = 2; // Next(fireFlyMultiple) == 0 at -16x, +16x, -16y, +16y
const TAIL_PAIR4: i32 = 3; // Next(4) == 0 at -16x, +16x (stink bugs, butterflies)
const TAIL_WINDY: i32 = 4; // Next(3) != 0, Next(2) == 0, Next(3) == 0, Next(4) == 0, same spot (windy butterflies)

/// (max, test is `!= 0`, dx, dy).
fn tail_step(kind: i32, i: i32, world: &NpcSpawnWorld) -> Option<(i32, bool, i32, i32)> {
    let m = world.fire_fly_multiple;
    let steps: &[(i32, bool, i32, i32)] = match kind {
        TAIL_CATTAIL => &[(3, false, -16, 0), (3, false, 16, 0)],
        TAIL_FIREFLY => &[(-1, false, -16, 0), (-1, false, 16, 0), (-1, false, 0, -16), (-1, false, 0, 16)],
        TAIL_PAIR4 => &[(4, false, -16, 0), (4, false, 16, 0)],
        TAIL_WINDY => &[(3, true, 0, 0), (2, false, 0, 0), (3, false, 0, 0), (4, false, 0, 0)],
        _ => &[],
    };
    let (max, ne, dx, dy) = *steps.get(usize::try_from(i).ok()?)?;
    Some((if max < 0 { m } else { max }, ne, dx, dy))
}

/// Spawn the first NPC of a follow-up list; the list runs on resume (phase 13).
#[allow(clippy::too_many_arguments)]
fn start_tail(state: &mut NpcAiState, rng: &mut UnifiedRandom, kind: i32, px: i32, py: i32, first: i32, then: i32) -> Result<NpcCommand, i32> {
    state.extra[0] = kind;
    state.extra[1] = 0;
    state.extra[2] = then;
    state.extra[3] = px;
    state.extra[4] = py;
    spawn_cmd(state, rng, px, py, first, 0, PH_TAIL)
}

fn run_tail(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    loop {
        let (kind, i) = (state.extra[0], state.extra[1]);
        let world = { state.spawner.world };
        let Some((max, ne, dx, dy)) = tail_step(kind, i, &world) else {
            return Ok(finish(state));
        };
        state.extra[1] = i + 1;
        if (next(rng, max)? != 0) == ne {
            let t = if kind == TAIL_CATTAIL { kit::dragonfly_type(rng, a.tile_type)? } else { state.extra[2] };
            let (px, py) = (state.extra[3] + dx, state.extra[4] + dy);
            return spawn_cmd(state, rng, px, py, t, 0, PH_TAIL);
        }
    }
}

/// `int n = Main.rand.Next(1, 4); for (..) { SpawnNPC(x * 16 + 8 + Main.rand.Next(-16, 17), py, RollLuck(gold) == 0 ? 613 : 612); }`
fn start_frogs(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A, py: i32) -> Result<NpcCommand, i32> {
    state.extra[0] = next_range(rng, 1, 4)?;
    state.extra[3] = a.x * 16 + 8;
    state.extra[4] = py;
    run_frogs(state, rng)
}

fn run_frogs(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if state.extra[0] <= 0 {
        return Ok(finish(state));
    }
    state.extra[0] -= 1;
    let t = if gold(state, rng)? { 613 } else { 612 };
    let px = state.extra[3] + next_range(rng, -16, 17)?;
    let py = state.extra[4];
    spawn_cmd(state, rng, px, py, t, 0, PH_FROGS)
}

fn run_lava(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    match kit::lava_bait_critters(state, host, rng, a.x, a.y)? {
        Sub::Yield(c) => {
            state.phase = PH_LAVA;
            state.waiting = NPC_CMD_SERVICE;
            Ok(c)
        }
        Sub::Done(_) => Ok(finish(state)),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Prologue (pristine 1286-1296).

fn prologue(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<(), i32> {
    let sp = state.spawner;
    let w = sp.world;
    let input = state.input;
    // GetZombieSettings (5602-5626).
    let low = w.has(SPAWN_WORLD_SKYBLOCK_LOW_TILES);
    let downed_any = w.has(SPAWN_WORLD_DOWNED_ANY_PRE_HARDMODE_BOSS);
    let mut zombie_style = next(rng, 7)?;
    let mut armed = true;
    let mut torch = 12;
    let maggot = 20;
    if low && !downed_any && zombie_style != 4 && zombie_style != 5 && next(rng, 3)? == 0 {
        zombie_style = if next(rng, 3)? == 0 { 4 } else { 5 };
    }
    if sp.player_has_starting_health != 0 {
        torch = 5;
        torch -= sp.number_of_active_players / 2;
        if torch < 2 {
            torch = 2;
        }
    }
    if low && !downed_any {
        armed = false;
    }
    let gnome = kit::gnome_chance(ctx, &input, &w);
    let mut max_value = 65;
    if input.remix_world != 0 && (sp.p_y as f64) < input.world_surface && (sp.zone_corrupt != 0 || sp.zone_crimson != 0) {
        max_value = 25;
    }
    let too_windy = w.has(SPAWN_WORLD_TOO_WINDY_FOR_BUTTERFLIES);
    let wind = w.wind_speed_target as f64;
    let windy = wind < -0.45 || wind > 0.45;
    let mut l = { state.spawner.locals };
    l[LOCAL_ZOMBIE_STYLE] = zombie_style;
    l[LOCAL_SPAWN_ARMED_ZOMBIES] = armed as i32;
    l[LOCAL_TORCH_ZOMBIE_CHANCE] = torch;
    l[LOCAL_MAGGOT_ZOMBIE_CHANCE] = maggot;
    l[LOCAL_GNOME_CHANCE] = gnome;
    l[LOCAL_MAX_VALUE] = max_value;
    l[LOCAL_TOO_WINDY_FOR_BUTTERFLIES] = too_windy as i32;
    l[LOCAL_WINDY] = windy as i32;
    l[LOCAL_CATTAIL_X] = 0;
    l[LOCAL_CATTAIL_Y] = 0;
    state.spawner.locals = l;
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// The chain.

fn select_from<const N: usize>(rng: &mut UnifiedRandom, choices: [i32; N]) -> Result<i32, i32> {
    Ok(choices[next(rng, N as i32)? as usize])
}

/// Pristine 1297-1577: towers, sky, invasions.
fn chain_start(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let (px, py) = (a.x * 16 + 8, a.y * 16);
    if sp.zone_tower_nebula != 0 {
        let mut guard = 0;
        let t = loop {
            guard += 1;
            if guard > 100_000 {
                return Err(NPC_ERR_BAD_STATE);
            }
            let t = select_from(rng, [424, 424, 424, 423, 423, 423, 421, 421, 421, 420, 420])?;
            if !((t == 424 || t == 423 || t == 420) && count_npcs(ctx, t) >= 3) {
                break t;
            }
        };
        return spawn_cmd(state, rng, px, py, t, 1, PH_SPAWNED);
    }
    if sp.zone_tower_vortex != 0 {
        let mut guard = 0;
        let t = loop {
            guard += 1;
            if guard > 100_000 {
                return Err(NPC_ERR_BAD_STATE);
            }
            let t = select_from(rng, [429, 429, 429, 429, 427, 427, 425, 425, 426])?;
            let retry = ((t == 425 || t == 426) && count_npcs(ctx, t) >= 3) || (t == 429 && count_npcs(ctx, t) >= 4);
            if !retry {
                break t;
            }
        };
        return spawn_cmd(state, rng, px, py, t, 1, PH_SPAWNED);
    }
    if sp.zone_tower_stardust != 0 {
        let t = select_from(rng, [411, 411, 411, 409, 409, 407, 402, 405])?;
        return spawn_cmd(state, rng, px, py, t, 1, PH_SPAWNED);
    }
    if sp.zone_tower_solar != 0 {
        let mut guard = 0;
        let t = loop {
            guard += 1;
            if guard > 100_000 {
                return Err(NPC_ERR_BAD_STATE);
            }
            let mut t = select_from(rng, [518, 419, 418, 412, 417, 416, 415])?;
            if t == 418 && next(rng, 2)? == 0 {
                t = select_from(rng, [415, 416, 419, 417])?;
            }
            let retry = (t == 518 && count_npcs(ctx, t) >= 2) || (t == 412 && count_npcs(ctx, t) >= 1);
            if !retry {
                break t;
            }
        };
        return spawn_cmd(state, rng, px, py, t, 1, PH_SPAWNED);
    }
    if sp.sky_mob != 0 {
        let half = state.input.max_tiles_x / 2;
        let flag5 = ((a.x - half).wrapping_abs() as f32 / half as f32) > 0.33f32 && sp.sky_behind_player != 0;
        if flag5 {
            return Ok(service(state, U11_S_ANY_DANGER, PH_DANGER, 0, 0));
        }
        return sky_rest(state, ctx, rng, a, false);
    }
    if sp.invaders != 0 {
        return invaders(state, ctx, rng, a);
    }
    let w = sp.world;
    if w.done(SPAWN_DOWNED_BOSS3) && sp.zone_graveyard != 0 && sp.no_worms == 0 && roll_bad_luck_extreme(rng, luck(state), 25)? == 0 && !any_npcs(ctx, 690) {
        return Ok(service(state, U11_S_STATUE_MIMIC_PLACE, PH_MIMIC, a.x, a.y));
    }
    after_mimic(state, ctx, rng, a)
}

/// The sky branch after `flag5 && AnyDanger()` (pristine 1398-1440).
fn sky_rest(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, a: &A, flag5: bool) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let w = sp.world;
    let candle = sp.zone_water_candle != 0;
    let (m2, m3) = if candle { (3, 10) } else { (8, 30) };
    let hm = state.input.hard_mode != 0;
    let golem = w.done(SPAWN_DOWNED_GOLEM_BOSS);
    let martians = w.done(SPAWN_DOWNED_MARTIANS);
    if sp.invaders != 0 && w.invasion_type == 4 {
        return at(state, rng, a, 388);
    }
    if flag5 && hm && golem && ((!martians && next(rng, m2)? == 0) || next(rng, m3)? == 0) && !any_npcs(ctx, 399) {
        return at(state, rng, a, 399);
    }
    if flag5 && hm && golem && ((!martians && next(rng, m2)? == 0) || next(rng, m3)? == 0) && !any_npcs(ctx, 399) && candle {
        return at(state, rng, a, 399);
    }
    if hm && !any_npcs(ctx, 87) && sp.no_worms == 0 && next(rng, 10)? == 0 {
        return at(state, rng, a, 87);
    }
    if hm && !any_npcs(ctx, 87) && sp.no_worms == 0 && next(rng, 10)? == 0 && candle {
        return at(state, rng, a, 87);
    }
    if !w.done(SPAWN_UNLOCKED_SLIME_PURPLE) && roll_luck(rng, luck(state), 25)? == 0 && !any_npcs(ctx, 686) {
        return at(state, rng, a, 686);
    }
    at(state, rng, a, 48)
}

/// Pristine 1441-1577.
fn invaders(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let w = state.spawner.world;
    let hm = state.input.hard_mode != 0;
    match w.invasion_type {
        1 => {
            let t = if hm && !any_npcs(ctx, 471) && next(rng, 30)? == 0 {
                471
            } else if next(rng, 9)? == 0 {
                29
            } else if next(rng, 5)? == 0 {
                26
            } else if next(rng, 3)? == 0 {
                111
            } else if next(rng, 3)? == 0 {
                27
            } else {
                28
            };
            at(state, rng, a, t)
        }
        2 => {
            let t = if next(rng, 7)? == 0 {
                145
            } else if next(rng, 3)? == 0 {
                143
            } else {
                144
            };
            at(state, rng, a, t)
        }
        3 => {
            if w.invasion_size < w.invasion_size_start / 2 && next(rng, 20)? == 0 && !any_npcs(ctx, 491) && !kit::solid_tiles(a.x - 20, a.x + 20, a.y - 40, a.y - 10)? {
                return at_y(state, rng, a, a.y - 10, 491);
            }
            let t = if next(rng, 30)? == 0 && !any_npcs(ctx, 216) {
                216
            } else if next(rng, 11)? == 0 {
                215
            } else if next(rng, 9)? == 0 {
                252
            } else if next(rng, 7)? == 0 {
                214
            } else if next(rng, 3)? == 0 {
                213
            } else {
                212
            };
            at(state, rng, a, t)
        }
        4 => {
            let mut num5 = 0;
            let num6 = next(rng, 7)?;
            let flag6 = (w.invasion_size_start - w.invasion_size) as f32 / w.invasion_size_start as f32 >= 0.3f32 && !any_npcs(ctx, 395);
            if (next(rng, 45)? == 0) & flag6 {
                num5 = 395;
            } else if num6 >= 6 {
                if (next(rng, 20)? == 0) & flag6 {
                    num5 = 395;
                } else {
                    let num7 = next(rng, 2)?;
                    if num7 == 0 {
                        num5 = 390;
                    }
                    if num7 == 1 {
                        num5 = 386;
                    }
                }
            } else if num6 >= 4 {
                let num8 = next(rng, 5)?;
                num5 = if num8 < 2 {
                    382
                } else if num8 >= 4 {
                    388
                } else {
                    381
                };
            } else {
                let mut num9 = next(rng, 4)?;
                if num9 == 3 {
                    if !any_npcs(ctx, 520) {
                        num5 = 520;
                    } else {
                        num9 = next(rng, 3)?;
                    }
                }
                if num9 == 0 {
                    num5 = 385;
                }
                if num9 == 1 {
                    num5 = 389;
                }
                if num9 == 2 {
                    num5 = 383;
                }
            }
            if num5 != 0 {
                return spawn_cmd(state, rng, a.x * 16 + 8, a.y * 16, num5, 1, PH_SPAWNED);
            }
            Ok(finish(state))
        }
        _ => Ok(finish(state)),
    }
}

/// `CheckToSpawnSpider(spawnTileX, spawnTileY)` (pristine 5797-5808).
fn check_to_spawn_spider(state: &NpcAiState, rng: &mut UnifiedRandom, y: i32) -> Result<bool, i32> {
    let w = state.spawner.world;
    if w.has(SPAWN_WORLD_NOT_THE_BEES) && state.input.get_good_world != 0 && !w.has(SPAWN_WORLD_TENTH_ANNIVERSARY) {
        if y >= w.underworld_layer {
            return Ok(next(rng, 5)? == 0);
        }
        return Ok(true);
    }
    Ok(true)
}

/// Pristine 1582-1680: dual dungeon, living tree, bartender, spiders, then the underground desert test.
fn after_mimic(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let w = sp.world;
    let input = state.input;
    let hm = input.hard_mode != 0;
    let water = sp.water_tile != 0;
    if sp.tresspassing_dual_dungeon != 0 && roll_bad_luck(rng, luck(state), 15)? == 0 {
        return spawn_end(state, rng, a.x * 16 + 2, a.y * 16, if hm { 82 } else { 316 });
    }
    if a.wall_type == 244 && input.remix_world == 0 {
        return living_tree(state, rng, a);
    }
    if !w.done(SPAWN_SAVED_BARTENDER) && w.has(SPAWN_WORLD_DD2_FIND_BARTENDER) && !any_npcs(ctx, 579) && next(rng, 80)? == 0 && !water {
        return at(state, rng, a, 579);
    }
    let wall = cell_or_empty(a.x, a.y)?.wall;
    if (wall == 62 || sp.spawn_spider != 0) && check_to_spawn_spider(state, rng, a.y)? {
        let mut flag7 = sp.deeper_than_rock_layer != 0 && a.y < input.max_tiles_y - 210;
        if w.has(SPAWN_WORLD_DONT_STARVE) {
            flag7 = a.y < input.max_tiles_y - 210;
        }
        if ((cell_or_empty(a.x, a.y)?.wall == 62 && next(rng, 8)? == 0 && !water) & flag7) && !w.done(SPAWN_SAVED_STYLIST) && !any_npcs(ctx, 354) {
            return at(state, rng, a, 354);
        }
        if hm && next(rng, 10)? != 0 {
            return at(state, rng, a, 163);
        }
        return at(state, rng, a, 164);
    }
    if kit::spawn_tile_or_above_has_wall(&input, a.x, a.y, kit::WALL_UNDERGROUND_DESERT)? || sp.spawn_underground_desert != 0 {
        return Ok(service(state, U11_S_CHECK_UNDERGROUND, PH_UNDERGROUND, a.x, a.y));
    }
    after_desert(state, ctx, rng, a)
}

/// `wallType == 244` (pristine 1592-1669).
fn living_tree(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let w = sp.world;
    if sp.water_tile != 0 {
        let t = if gold(state, rng)? { 592 } else { 55 };
        return at(state, rng, a, t);
    }
    if a.y as f64 > state.input.world_surface {
        if next(rng, 3)? == 0 {
            let t = if gold(state, rng)? { 447 } else { 300 };
            return at(state, rng, a, t);
        }
        if next(rng, 2)? == 0 {
            return at(state, rng, a, 359);
        }
        if gold(state, rng)? {
            return at(state, rng, a, 448);
        }
        if next(rng, 3)? != 0 {
            return at(state, rng, a, 357);
        }
        return Ok(finish(state));
    }
    let gnome = sp.locals[LOCAL_GNOME_CHANCE];
    if roll_luck(rng, luck(state), 1 + gnome / 10)? == 0 {
        return spawn_cmd(state, rng, a.x * 16 + 8, a.y * 16, 624, 0, PH_GNOME_SPAWNED);
    }
    if gold(state, rng)? {
        return at(state, rng, a, 443);
    }
    if gold(state, rng)? {
        return at(state, rng, a, 539);
    }
    if w.has(SPAWN_WORLD_HALLOWEEN) && next(rng, 3)? != 0 {
        return at(state, rng, a, 303);
    }
    if w.has(SPAWN_WORLD_XMAS) && next(rng, 3)? != 0 {
        return at(state, rng, a, 337);
    }
    if w.has(SPAWN_WORLD_PARTY_UP) && next(rng, 3)? != 0 {
        return at(state, rng, a, 540);
    }
    if next(rng, 3)? == 0 {
        let t = select_from(rng, [299, 538])?;
        return at(state, rng, a, t);
    }
    at(state, rng, a, 46)
}

/// The underground desert branch after `WorldGen.checkUnderground` (pristine 1690-1765).
fn underground_desert(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let input = state.input;
    let hm = input.hard_mode != 0;
    let mut num10 = 1.3f32;
    if a.y as f64 > (input.rock_layer * 2.0 + input.max_tiles_y as f64) / 3.0 {
        num10 *= 0.5;
    } else if a.y as f64 > input.rock_layer {
        num10 *= 0.85;
    }
    let deep = a.y as f64 > input.world_surface + 100.0;
    if next(rng, 20)? == 0 && sp.water_tile == 0 && !sp.world.done(SPAWN_SAVED_GOLFER) && !any_npcs(ctx, 589) {
        return at(state, rng, a, 589);
    }
    if hm && next(rng, (50f32 * num10) as i32)? == 0 && sp.no_worms == 0 && deep {
        return at(state, rng, a, 510);
    }
    if next(rng, (50f32 * num10) as i32)? == 0 && sp.no_worms == 0 && deep && count_npcs(ctx, 513) == 0 {
        return at(state, rng, a, 513);
    }
    if hm && next(rng, 5)? != 0 {
        let mut list: Vec<i32> = Vec::with_capacity(9);
        let (corrupt, crimson) = (sp.zone_corrupt != 0, sp.zone_crimson != 0);
        if corrupt {
            list.extend([525, 525]);
        }
        if crimson {
            list.extend([526, 526]);
        }
        if sp.zone_hallow != 0 {
            list.extend([527, 527]);
        }
        if list.is_empty() {
            list.extend([524, 524]);
        }
        if corrupt || crimson {
            list.extend([533, 529]);
        } else {
            list.extend([530, 528]);
        }
        list.push(532);
        let t = list[next(rng, list.len() as i32)? as usize];
        return at(state, rng, a, t);
    }
    let mut num11 = select_from(rng, [69, 580, 580, 580, 581])?;
    if next(rng, 15)? == 0 {
        num11 = 537;
    } else if next(rng, 10)? == 0 {
        match num11 {
            580 => num11 = 508,
            581 => num11 = 509,
            _ => {}
        }
    }
    at(state, rng, a, num11)
}

/// `for (n = y - 1; n > y - 50; n--) if (tile[x, n].liquid == 0 && !SolidTile(x, n) && !SolidTile(x, n + 1) &&
/// !SolidTile(x, n + 2)) return n + 2;` then -1 (the caller clamps to y).
fn air_above(x: i32, y: i32) -> Result<Option<i32>, i32> {
    let mut n = y - 1;
    while n > y - 50 {
        if cell_or_empty(x, n)?.liquid == 0 && !solid_tile(x, n)? && !solid_tile(x, n + 1)? && !solid_tile(x, n + 2)? {
            return Ok(Some(n + 2));
        }
        n -= 1;
    }
    Ok(None)
}

/// The usual surface search, clamped: `num = -1; <loop>; if (num > y) num = y;`.
fn surface_y(x: i32, y: i32) -> Result<i32, i32> {
    let r = air_above(x, y)?.unwrap_or(-1);
    Ok(if r > y { y } else { r })
}

fn wall_house(x: i32, y: i32) -> Result<bool, i32> {
    kit::wall_is(cell_or_empty(x, y)?.wall as i32, kit::WALL_HOUSE)
}

/// Pristine 1766-2016 and onwards: the water branches, the bound town NPCs, `spawnFriendly`; no match goes to
/// segment B.
fn after_desert(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let w = sp.world;
    let input = state.input;
    let hm = input.hard_mode != 0;
    let water = sp.water_tile != 0;
    let remix = input.remix_world != 0;
    let ws = input.world_surface;
    let yf = a.y as f64;
    let windy = sp.locals[LOCAL_WINDY] != 0;
    let raining = sp.raining != 0;
    let day = input.day_time != 0;
    if hm && water && sp.zone_jungle != 0 && next(rng, 3)? != 0 {
        return at(state, rng, a, 157);
    }
    if hm && water && sp.zone_crimson != 0 && next(rng, 3)? != 0 {
        return at(state, rng, a, 242);
    }
    if hm && water && sp.zone_crimson != 0 && next(rng, 3)? != 0 {
        return at(state, rng, a, 241);
    }
    if !remix && !w.has(SPAWN_WORLD_HAS_SURFACE) && !w.done(SPAWN_SAVED_ANGLER) && !any_npcs(ctx, 376) && water && next(rng, 20)? == 0 {
        let num12 = surface_y(a.x, a.y)?;
        if num12 > 0 && !a.x_range {
            return at_y(state, rng, a, num12, 376);
        }
        return Ok(finish(state));
    }
    if (sp.spawn_friendly == 0 || (!w.done(SPAWN_SAVED_ANGLER) && !any_npcs(ctx, 376))) && water && sp.is_ocean != 0 {
        return ocean(state, ctx, rng, a);
    }
    if !water && !w.done(SPAWN_SAVED_ANGLER) && !any_npcs(ctx, 376) && (a.x < w.beach_distance || a.x > input.max_tiles_x - w.beach_distance) && kit::tile_is(a.tile_type, kit::TILE_SAND)? && (yf < ws || remix) {
        return at(state, rng, a, 376);
    }
    if sp.spawn_friendly == 0 && water && ((sp.deeper_than_rock_layer != 0 && next(rng, 2)? == 0) || a.tile_type == 60) {
        let mut flag9 = false;
        if a.tile_type == 60 && sp.surface_spawn != 0 && a.y > 50 && next(rng, 3)? == 0 && day {
            let num22 = surface_y(a.x, a.y)?;
            if num22 > 0 && !a.x_range {
                flag9 = true;
                if next(rng, 4)? == 0 {
                    return at_y(state, rng, a, num22, 617);
                } else if !windy && !raining {
                    return start_frogs(state, rng, a, num22 * 16 - 16);
                }
            }
        }
        if !flag9 {
            if hm && next(rng, 3)? > 0 {
                return at(state, rng, a, 102);
            }
            return at(state, rng, a, 58);
        }
        return Ok(finish(state));
    }
    if sp.spawn_friendly == 0 && water && yf > ws && next(rng, 3)? == 0 {
        if hm && next(rng, 3)? > 0 {
            return at(state, rng, a, 103);
        }
        return at(state, rng, a, 63);
    }
    if water && next(rng, 4)? == 0 && ((a.x > w.ocean_distance && a.x < input.max_tiles_x - w.ocean_distance) || yf > ws + 50.0) {
        if sp.zone_corrupt != 0 {
            return at(state, rng, a, 57);
        }
        if sp.zone_crimson != 0 {
            return at(state, rng, a, 465);
        }
        if yf < ws && a.y > 50 && next(rng, 3)? != 0 && day {
            let num25 = surface_y(a.x, a.y)?;
            if num25 > 0 && !a.x_range {
                if next(rng, 5)? == 0 && (a.tile_type == 2 || a.tile_type == 477) {
                    return at_y(state, rng, a, num25, 616);
                }
                if a.tile_type == 53 {
                    if next(rng, 2)? == 0 && !windy && !raining {
                        return start_frogs(state, rng, a, num25 * 16 - 16);
                    }
                    return at_y(state, rng, a, num25, 608);
                }
                if next(rng, 2)? == 0 {
                    return at_y(state, rng, a, num25, 362);
                }
                return at_y(state, rng, a, num25, 364);
            }
            if a.tile_type == 53 && a.x > w.beach_distance && a.x < input.max_tiles_x - w.beach_distance {
                return at_y(state, rng, a, num25, 607);
            }
            let t = if gold(state, rng)? { 592 } else { 55 };
            return at(state, rng, a, t);
        }
        if a.tile_type == 53 && a.x > w.beach_distance && a.x < input.max_tiles_x - w.beach_distance {
            return at(state, rng, a, 607);
        }
        let t = if gold(state, rng)? { 592 } else { 55 };
        return at(state, rng, a, t);
    }
    let deep_ok = |sp: &NpcSpawner| !water && sp.deeper_than_rock_layer != 0 && a.y < input.max_tiles_y - 210;
    if w.done(SPAWN_DOWNED_GOBLINS) && roll_luck(rng, luck(state), 20)? == 0 && deep_ok(&sp) && !w.done(SPAWN_SAVED_GOBLIN) && !any_npcs(ctx, 105) {
        return at(state, rng, a, 105);
    }
    if hm && roll_luck(rng, luck(state), 20)? == 0 && deep_ok(&sp) && !w.done(SPAWN_SAVED_WIZARD) && !any_npcs(ctx, 106) {
        return at(state, rng, a, 106);
    }
    if w.done(SPAWN_DOWNED_BOSS3) && roll_luck(rng, luck(state), 20)? == 0 && deep_ok(&sp) && !w.done(SPAWN_UNLOCKED_SLIME_OLD) && !any_npcs(ctx, 685) {
        return at(state, rng, a, 685);
    }
    if sp.spawn_friendly != 0 {
        return spawn_friendly(state, ctx, rng, a);
    }
    kit::segment_next(state, kit::SEGMENT_B)
}

/// The ocean branch (pristine 1798-1923).
fn ocean(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let w = sp.world;
    let input = state.input;
    let remix = input.remix_world != 0;
    let ws = input.world_surface;
    let yf = a.y as f64;
    if !w.done(SPAWN_SAVED_ANGLER) && !any_npcs(ctx, 376) && (yf < ws - 10.0 || remix) {
        let num14 = surface_y(a.x, a.y)?;
        if num14 > 0 && !a.x_range {
            // flag8: the entry ends after this spawn.
            return at_y(state, rng, a, num14, 376);
        }
    }
    if a.x_range {
        return Ok(finish(state));
    }
    let mut num16 = -1;
    let mut num17 = -1;
    if (yf < ws || remix) && a.y > 50 {
        if let Some(n) = air_above(a.x, a.y)? {
            num16 = n;
            if !solid_tile(a.x, num16 + 1)? && !solid_tile(a.x, num16 + 2)? && !wall_house(a.x, num16 + 2)? {
                num17 = num16 + 2;
            }
            if wall_house(a.x, num16)? {
                num16 = -1;
            }
        }
        if num16 > a.y {
            num16 = a.y;
        }
        if num17 > a.y {
            num17 = a.y;
        }
    }
    if num16 > 0 && !a.x_range && next(rng, 10)? == 0 {
        return at_y(state, rng, a, num16, 602);
    }
    state.scratch[0] = num16;
    state.scratch[1] = num17;
    shark_scan(state, a, PH_SHARK1)
}

/// `SharkSpawnChance(x, y)` (pristine 5565-5583): the tile walk natively, then the projectile scan service.
fn shark_scan(state: &mut NpcAiState, a: &A, phase: u16) -> Result<NpcCommand, i32> {
    let x = a.x;
    let mut y = a.y - 1;
    let mut guard = 0;
    while !kit::solid_tile3(x, y)? && cell_or_empty(x, y)?.liquid > 0 {
        y -= 1;
        guard += 1;
        if guard > 100_000 {
            return Err(NPC_ERR_BAD_STATE);
        }
    }
    y += 1;
    Ok(service(state, U11_S_SHARK_SCAN, phase, x, y))
}

/// The ocean branch after the shark tests (pristine 1872-1922).
fn ocean_rest(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let (num16, num17) = (state.scratch[0], state.scratch[1]);
    if next(rng, 10)? == 0 {
        return beach_critter(state, rng, a, num16, num17);
    }
    if next(rng, 40)? == 0 {
        return at(state, rng, a, 220);
    }
    if next(rng, 18)? == 0 {
        return at(state, rng, a, 221);
    }
    if next(rng, 3)? == 0 {
        return at(state, rng, a, 67);
    }
    at(state, rng, a, 64)
}

/// `int n = Main.rand.Next(4)`: 625 at the surface, 615 above it, the seahorse (627/626) or 688 (pristine 1875-1913,
/// 2152-2191).
fn beach_critter(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A, surf: i32, above: i32) -> Result<NpcCommand, i32> {
    let n = next(rng, 4)?;
    if n == 0 && surf > 0 {
        return at_y(state, rng, a, surf, 625);
    }
    if n == 1 && above > 0 {
        return at_y(state, rng, a, above, 615);
    }
    let ty = if above > 0 { above } else { a.y };
    match n {
        2 => {
            let t = if gold(state, rng)? { 627 } else { 626 };
            at_y(state, rng, a, ty, t)
        }
        3 => at_y(state, rng, a, ty, 688),
        _ => Ok(finish(state)),
    }
}

/// `else if (spawnFriendly)` (pristine 2032-2635).
fn spawn_friendly(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let w = sp.world;
    let input = state.input;
    let water = sp.water_tile != 0;
    let remix = input.remix_world != 0;
    let ws = input.world_surface;
    let yf = a.y as f64;
    let windy = sp.locals[LOCAL_WINDY] != 0;
    let too_windy = sp.locals[LOCAL_TOO_WINDY_FOR_BUTTERFLIES] != 0;
    let raining = sp.raining != 0;
    let day = input.day_time != 0;
    let beach_x = a.x > w.beach_distance && a.x < input.max_tiles_x - w.beach_distance;
    if sp.zone_graveyard != 0 {
        if !water {
            let t = if next(rng, 2)? == 0 { 606 } else { 610 };
            return at(state, rng, a, t);
        }
        return Ok(finish(state));
    }
    if !a.x_range && sp.is_beach != 0 {
        if !water {
            return at(state, rng, a, 602);
        }
        let mut num28 = -1;
        let mut num29 = -1;
        if (yf < ws || remix) && a.y > 50 {
            if let Some(n) = air_above(a.x, a.y)? {
                num28 = n;
                if !solid_tile(a.x, num28 + 1)? && !solid_tile(a.x, num28 + 2)? {
                    num29 = num28 + 2;
                }
            }
            if num28 > a.y {
                num28 = a.y;
            }
            if num29 > a.y {
                num29 = a.y;
            }
        }
        if next(rng, 2)? == 0 {
            return beach_critter(state, rng, a, num28, num29);
        }
        if num28 > 0 && !a.x_range {
            return at_y(state, rng, a, num28, 602);
        }
        return Ok(finish(state));
    }
    let tt = a.tile_type;
    if (tt == 2 || tt == 477 || tt == 53) && !too_windy && raining && day && next(rng, 2)? == 0 && (yf <= ws || remix) {
        let (found, cx, cy) = kit::find_cattail_top(rng, &input, a.x, a.y)?;
        state.spawner.locals[LOCAL_CATTAIL_X] = cx;
        state.spawner.locals[LOCAL_CATTAIL_Y] = cy;
        if found {
            let first = if gold(state, rng)? { 601 } else { kit::dragonfly_type(rng, tt)? };
            return start_tail(state, rng, TAIL_CATTAIL, cx * 16 + 8, cy * 16, first, 0);
        }
    }
    if water {
        if sp.surface_spawn != 0 && a.y > 50 && next(rng, 3)? != 0 && day {
            let num34 = surface_y(a.x, a.y)?;
            if num34 > 0 && !a.x_range {
                return match tt {
                    60 => {
                        if next(rng, 3)? != 0 && !windy && !raining {
                            start_frogs(state, rng, a, num34 * 16 - 16)
                        } else {
                            at_y(state, rng, a, num34, 617)
                        }
                    }
                    53 => {
                        if next(rng, 3)? != 0 && !windy && !raining {
                            start_frogs(state, rng, a, num34 * 16 - 16)
                        } else {
                            at_y(state, rng, a, num34, 608)
                        }
                    }
                    _ => {
                        if next(rng, 5)? == 0 && (tt == 2 || tt == 477) {
                            at_y(state, rng, a, num34, 616)
                        } else if next(rng, 2)? == 0 {
                            at_y(state, rng, a, num34, 362)
                        } else {
                            at_y(state, rng, a, num34, 364)
                        }
                    }
                };
            }
        }
        if tt == 53 && beach_x {
            return at(state, rng, a, 607);
        }
        let t = if gold(state, rng)? { 592 } else { 55 };
        return at(state, rng, a, t);
    }
    match tt {
        147 | 161 => {
            let t = if next(rng, 2)? == 0 { 148 } else { 149 };
            at(state, rng, a, t)
        }
        60 => {
            if day && next(rng, 3)? != 0 {
                let t = match next(rng, 5)? {
                    0 => 671,
                    1 => 672,
                    2 => 673,
                    3 => 674,
                    _ => 675,
                };
                return at(state, rng, a, t);
            }
            let c = kit::spawn_frog(state, ctx, rng, a.x, a.y)?;
            state.phase = PH_SPAWNED;
            state.waiting = NPC_CMD_SERVICE;
            Ok(c)
        }
        53 => {
            let t = next_range(rng, 366, 368)?;
            at(state, rng, a, t)
        }
        2 | 109 | 477 | 492 => grass(state, rng, a),
        _ => {
            if !(yf > ws) {
                return Ok(finish(state));
            }
            grass(state, rng, a)
        }
    }
}

/// Grass and the default below the surface (`case 2, 109, 477, 492`; pristine 2408-2632).
fn grass(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let sp = state.spawner;
    let w = sp.world;
    let input = state.input;
    let flag10 = sp.surface_spawn != 0;
    let raining = sp.raining != 0;
    let day = input.day_time != 0;
    let too_windy = sp.locals[LOCAL_TOO_WINDY_FOR_BUTTERFLIES] != 0;
    let deeper = sp.deeper_than_rock_layer != 0;
    let yf = a.y as f64;
    let (px, py) = (a.x * 16 + 8, a.y * 16);
    if raining && a.y <= w.underworld_layer {
        if deeper && next(rng, 5)? == 0 {
            let t = kit::gem_squirrel(rng)?;
            return at(state, rng, a, t);
        }
        if deeper && next(rng, 5)? == 0 {
            let t = kit::gem_bunny(rng)?;
            return at(state, rng, a, t);
        }
        if gold(state, rng)? {
            return at(state, rng, a, 448);
        }
        if next(rng, 3)? != 0 {
            return at(state, rng, a, 357);
        }
        if gold(state, rng)? {
            return at(state, rng, a, 593);
        }
        return at(state, rng, a, 230);
    }
    if ((!day && w.num_clouds <= 55 && !w.has(SPAWN_WORLD_CLOUD_BG_ACTIVE) && w.starfall_boost > 3.0) & flag10) && roll_luck(rng, luck(state), 2)? == 0 {
        return at(state, rng, a, 484);
    }
    if (!too_windy && !day && next(rng, w.fire_fly_friendly)? == 0) & flag10 {
        let t = if a.tile_type == 109 { 358 } else { 355 };
        return start_tail(state, rng, TAIL_FIREFLY, px, py, t, t);
    }
    if (!raining && !day && next(rng, 5)? == 0) & flag10 {
        let t = if roll_bad_luck_extreme(rng, luck(state), 100)? == 0 { 689 } else { 611 };
        return at(state, rng, a, t);
    }
    if (day && input.time < 18000.0 && next(rng, 3)? != 0) & flag10 {
        return bird(state, rng, a);
    }
    if (!too_windy && !raining && day && next(rng, w.stink_bug_chance)? == 0) & flag10 {
        return start_tail(state, rng, TAIL_PAIR4, px, py, 669, 669);
    }
    if (!too_windy && !raining && day && next(rng, w.butterfly_chance)? == 0) & flag10 {
        let first = if gold(state, rng)? { 444 } else { 356 };
        return start_tail(state, rng, TAIL_PAIR4, px, py, first, 356);
    }
    if (too_windy && !raining && day && next(rng, w.butterfly_chance / 2)? == 0) & flag10 {
        let first = if gold(state, rng)? { 605 } else { 604 };
        return start_tail(state, rng, TAIL_WINDY, px, py, first, 604);
    }
    if (next(rng, 2)? == 0) & flag10 {
        return bird(state, rng, a);
    }
    let mut flag11 = yf >= input.rock_layer && a.y <= w.underworld_layer;
    if input.remix_world != 0 {
        flag11 = yf > input.world_surface && yf < input.rock_layer;
    }
    if a.y > w.underworld_layer {
        if sp.in_remix_starting_area != 0 && next(rng, 2)? == 0 {
            let t = if next(rng, 2)? == 0 { kit::gem_squirrel(rng)? } else { kit::gem_bunny(rng)? };
            return at(state, rng, a, t);
        }
        return run_lava(state, None, rng, a);
    }
    if gold(state, rng)? {
        return at(state, rng, a, 443);
    }
    if gold(state, rng)? & flag10 {
        return at(state, rng, a, 539);
    }
    if !flag11 && w.has(SPAWN_WORLD_HALLOWEEN) && next(rng, 3)? != 0 {
        return at(state, rng, a, 303);
    }
    if !flag11 && w.has(SPAWN_WORLD_XMAS) && next(rng, 3)? != 0 {
        return at(state, rng, a, 337);
    }
    if !flag11 && w.has(SPAWN_WORLD_PARTY_UP) && next(rng, 3)? != 0 {
        return at(state, rng, a, 540);
    }
    if next(rng, 3)? == 0 {
        if flag11 {
            if next(rng, 5)? == 0 {
                let t = kit::gem_squirrel(rng)?;
                return at(state, rng, a, t);
            }
        } else if flag10 {
            let t = select_from(rng, [299, 538])?;
            return at(state, rng, a, t);
        }
        return Ok(finish(state));
    }
    if flag11 {
        if next(rng, 5)? == 0 {
            let t = kit::gem_bunny(rng)?;
            return at(state, rng, a, t);
        }
        return Ok(finish(state));
    }
    at(state, rng, a, 46)
}

/// `int n = Main.rand.Next(4); if (RollLuck(gold) == 0) 442; else 297 / 298 / 74` (pristine 2490-2509, 2575-2594).
fn bird(state: &mut NpcAiState, rng: &mut UnifiedRandom, a: &A) -> Result<NpcCommand, i32> {
    let n = next(rng, 4)?;
    if gold(state, rng)? {
        return at(state, rng, a, 442);
    }
    let t = match n {
        0 => 297,
        1 => 298,
        _ => 74,
    };
    at(state, rng, a, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() {
        let tiles = vec![0u32; 700];
        let walls = vec![0u32; 400];
        let npcs = vec![0u32; 700];
        assert_eq!(kit::trs_npc_spawn_set_tables(tiles.as_ptr(), 700, walls.as_ptr(), 400, npcs.as_ptr(), 700, [0i32; 70].as_ptr(), 70), 0);
    }

    fn state_for(sp: NpcSpawner, input: NpcAiInput, x: i32, y: i32, tile_type: i32, wall_type: i32, seed: i32) -> NpcAiState {
        let mut args = NpcCommand::new(NPC_ENTRY_SPAWN_AN_NPC as u16);
        args.ints = [x, y, tile_type, wall_type, 0, 255, 0, 0];
        NpcAiState { version: NPC_UPDATE_STATE_VERSION, args, input, spawner: sp, record: NpcRecord { who_am_i: -1, ..NpcRecord::default() }, rng: NpcRng::from_rng(&UnifiedRandom::new(seed)), ..NpcAiState::default() }
    }

    /// Drive the segment to DONE (or the hand-over), answering every command with a fresh index; returns the spawned
    /// types and the last command.
    fn drive(state: &mut NpcAiState, seed: i32, svc: impl Fn(i32) -> i32) -> (Vec<i32>, NpcCommand) {
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut spawned = Vec::new();
        let mut c = advance(state, None, &ctx, &mut rng).expect("start");
        for _ in 0..64 {
            if c.kind == NPC_CMD_DONE || c.kind == kit::SEGMENT_NEXT {
                return (spawned, c);
            }
            assert_eq!({ c.kind }, NPC_CMD_SERVICE);
            let id = { c.ints }[0];
            let value = if id == kit::KIT_S_SPAWN_NATURAL {
                spawned.push({ c.ints }[3]);
                spawned.len() as i32
            } else {
                svc(id)
            };
            let host = NpcHostResult { int_value: value, ..NpcHostResult::default() };
            c = advance(state, Some(&host), &ctx, &mut rng).expect("resume");
        }
        panic!("no end");
    }

    #[test]
    fn nebula_tower_draws_after_the_prologue() {
        tables();
        let mut sp = NpcSpawner::default();
        sp.zone_tower_nebula = 1;
        let input = NpcAiInput { max_tiles_x: 200, max_tiles_y: 200, ..NpcAiInput::default() };
        let mut state = state_for(sp, input, 50, 60, 0, 0, 3);
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let (mut rng, mut check) = (UnifiedRandom::new(9), UnifiedRandom::new(9));
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        let style = check.next_max(7).unwrap();
        let t = [424, 424, 424, 423, 423, 423, 421, 421, 421, 420, 420][check.next_max(11).unwrap() as usize];
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3], { c.ints }[4]), (NPC_CMD_SERVICE, kit::KIT_S_SPAWN_NATURAL, 808, 960, t, 1));
        assert_eq!({ state.spawner.locals }[kit::LOCAL_ZOMBIE_STYLE], style);
        assert_eq!({ state.spawner.locals }[kit::LOCAL_MAX_VALUE], 65);
        let host = NpcHostResult { int_value: 7, ..NpcHostResult::default() };
        assert_eq!({ advance(&mut state, Some(&host), &ctx, &mut rng).unwrap().kind }, NPC_CMD_DONE);
    }

    #[test]
    fn sky_asks_any_danger_then_spawns() {
        tables();
        let mut sp = NpcSpawner::default();
        sp.sky_mob = 1;
        sp.sky_behind_player = 1;
        let input = NpcAiInput { max_tiles_x: 200, max_tiles_y: 200, ..NpcAiInput::default() };
        let mut state = state_for(sp, input, 10, 20, 0, 0, 5);
        let (spawned, c) = drive(&mut state, 4, |id| {
            assert_eq!(id, U11_S_ANY_DANGER);
            1
        });
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!(spawned.len(), 1);
        assert!([686, 48].contains(&spawned[0]));
    }

    #[test]
    fn invasion_and_no_match_hand_over() {
        tables();
        let _grid = crate::npc::ai_118::tests::grid_tiles(120, 120, |_, _| crate::tile_grid::TileRecord::default());
        let input = NpcAiInput { max_tiles_x: 120, max_tiles_y: 120, world_surface: 40.0, rock_layer: 60.0, ..NpcAiInput::default() };
        // Goblin army: always one spawn.
        let mut sp = NpcSpawner::default();
        sp.invaders = 1;
        sp.world.invasion_type = 1;
        let mut state = state_for(sp, input, 60, 30, 2, 0, 1);
        let (spawned, c) = drive(&mut state, 8, |_| 0);
        assert_eq!(({ c.kind }, spawned.len()), (NPC_CMD_DONE, 1));
        // Nothing matches: segment B starts.
        let mut state = state_for(NpcSpawner::default(), input, 60, 30, 2, 0, 1);
        let (spawned, c) = drive(&mut state, 8, |_| 0);
        assert_eq!(({ c.kind }, { state.phase }, spawned.len()), (kit::SEGMENT_NEXT, kit::SEGMENT_B, 0));
        // Friendly critters on grass, over many seeds: every run ends with DONE (tails, frogs, lava included).
        for seed in 0..200 {
            let mut sp = NpcSpawner::default();
            sp.spawn_friendly = 1;
            sp.surface_spawn = 1;
            sp.world.fire_fly_friendly = 2;
            sp.world.fire_fly_multiple = 2;
            sp.world.butterfly_chance = 2;
            sp.world.stink_bug_chance = 2;
            sp.world.gold_critter_chance = 3;
            sp.world.underworld_layer = 100;
            sp.water_tile = (seed % 3 == 0) as u8;
            sp.raining = (seed % 5 == 0) as u8;
            let input = NpcAiInput { day_time: (seed % 2) as u8, ..input };
            let y = if seed % 7 == 0 { 110 } else { 30 };
            let mut state = state_for(sp, input, 60, y, [2, 60, 53, 109][(seed % 4) as usize], 0, seed);
            let (_, c) = drive(&mut state, seed, |_| 0);
            assert_eq!({ c.kind }, NPC_CMD_DONE, "seed {seed}");
        }
        // The ocean: shark scans answered with 2.
        for seed in 0..50 {
            let mut sp = NpcSpawner::default();
            sp.water_tile = 1;
            sp.is_ocean = 1;
            sp.world.progress = SPAWN_SAVED_ANGLER;
            sp.world.gold_critter_chance = 3;
            let input = NpcAiInput { hard_mode: 1, ..input };
            let mut state = state_for(sp, input, 60, 30, 53, 0, seed);
            let (spawned, c) = drive(&mut state, seed, |id| {
                assert_eq!(id, U11_S_SHARK_SCAN);
                2
            });
            assert_eq!({ c.kind }, NPC_CMD_DONE, "seed {seed}");
            assert!(spawned.len() <= 1);
        }
    }
}
