//! ABI 31 unit 14 `select_d` (plans/npc-spawn-brief.md): segment D of the select chain (entry 176, see
//! u11_select_a.rs and update.rs `select_chain`). Phases 3000..=3999.
//!
//! Source (pristine NPC.cs): 4175-5250 (`else if (surfaceSpawn)` through the final `else`), with
//! CheckToSpawnRockGolem 5810-5825. GetBasicSlimeToSpawn, the dragonflies, FindCattailTop, the sandstone check and the
//! lava bait critters are the kit's. Ends the chain with DONE (`done_with(0, 0.0)`) whichever branch runs.
//!
//! # Phases
//!
//! | phase | what                                                                                             |
//! |-------|--------------------------------------------------------------------------------------------------|
//! | 3000  | segment start (from segment C, `host = None`): the whole decision, up to the first host command   |
//! | 3001  | after [`S_ANY_DANGER`] (surface: `flag17 && AnyDanger()`), continues the surface branch           |
//! | 3002  | after [`S_FAIRY_ITEMS`] (`Player.HasItem(5663/5664)`): RollLuck(100), then the fairy-dragon spawn |
//! | 3003  | after [`S_CAVERN_MONSTER_TYPE`] (`cavernMonsterType[a, b]`, draws native): the spawn              |
//! | 3010  | a spawn sequence (several `SpawnNPC` with draws in between; `locals[10..15]`, see [`run_seq`])    |
//! | 3020  | the kit's `lava_bait_critters` sub-machine                                                        |
//! | 3998  | after the last host command of the branch: DONE                                                   |
//! | 3999  | finished (DONE sent)                                                                              |
//!
//! Locals (`spawner.locals`, this segment's own slots 10..=15): 10 sequence id, 11 next step, 12/13 sequence base
//! (pixels), 14 sequence stored type, 15 unused. The cattail out values go to `LOCAL_CATTAIL_X/Y`.
//!
//! # Ids (`npc_unit_id(14, n)` = 164000..; C# `csharp/common/PortDiag/NpcUnit14SelectD.cs`)
//!
//! | id     | kind    | what                                                                                       |
//! |--------|---------|--------------------------------------------------------------------------------------------|
//! | 164000 | service | `NPC.AnyDanger()` -> int_value / bool_value 0/1                                           |
//! | 164001 | service | i1 = player: int_value bit 0 `HasItem(5663)`, bit 1 `HasItem(5664)`                        |
//! | 164002 | service | `NPC.SpawnOnPlayer(i1, i2)` (unit 10's entry through its wrapper)                          |
//! | 164003 | service | `NPC.cavernMonsterType[i1, i2]` -> int_value                                               |

use super::spawn_kit::{self as kit, Sub, LOCAL_CATTAIL_X, LOCAL_CATTAIL_Y, LOCAL_MAGGOT_ZOMBIE_CHANCE, LOCAL_SPAWN_ARMED_ZOMBIES, LOCAL_TOO_WINDY_FOR_BUTTERFLIES, LOCAL_TORCH_ZOMBIE_CHANCE, LOCAL_ZOMBIE_STYLE};
use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = true;

/// Per-entry admission (this segment has no entry of its own: `select_chain` calls `advance` for 3000..=3999).
#[allow(dead_code)]
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == NPC_ENTRY_SPAWN_AN_NPC
}

pub const S_ANY_DANGER: i32 = npc_unit_id(NPC_UNIT_SELECT_D, 0);
pub const S_FAIRY_ITEMS: i32 = npc_unit_id(NPC_UNIT_SELECT_D, 1);
pub const S_SPAWN_ON_PLAYER: i32 = npc_unit_id(NPC_UNIT_SELECT_D, 2);
pub const S_CAVERN_MONSTER_TYPE: i32 = npc_unit_id(NPC_UNIT_SELECT_D, 3);

const PH_START: u16 = 3000;
const PH_AFTER_DANGER: u16 = 3001;
const PH_AFTER_FAIRY_ITEMS: u16 = 3002;
const PH_AFTER_CAVERN_TYPE: u16 = 3003;
const PH_SEQ: u16 = 3010;
const PH_LAVA: u16 = 3020;
const PH_AFTER_LAST: u16 = 3998;
const PH_FINISHED: u16 = 3999;

const L_SEQ: usize = 10;
const L_STEP: usize = 11;
const L_BASE_X: usize = 12;
const L_BASE_Y: usize = 13;
const L_TYPE: usize = 14;

// ---------------------------------------------------------------------------------------------------------------------
// Spawn sequences: a first `SpawnNPC` at the base, then optional ones, each behind its own draw (made after the
// previous spawn, as pristine).

#[derive(Clone, Copy)]
enum Cond {
    Always,
    /// `Main.rand.Next(n) == 0`.
    Eq0(i32),
    /// `Main.rand.Next(n) != 0`.
    Ne0(i32),
    /// `Main.rand.Next(fireFlyMultiple) == 0`.
    FireFly,
}

#[derive(Clone, Copy)]
enum Ty {
    /// `locals[L_TYPE]`.
    Stored,
    Fixed(i32),
    /// `RollDragonflyType(tileType)` (drawn after the condition).
    Dragonfly,
}

type Step = (Cond, i32, i32, Ty);

const SEQ_STINK_BUG: i32 = 0;
const SEQ_BUTTERFLY: i32 = 1;
const SEQ_WINDY_BUTTERFLY: i32 = 2;
const SEQ_DRAGONFLY: i32 = 3;
const SEQ_FIREFLY: i32 = 4;
const SEQ_THEN_STORED: i32 = 5;

fn seq_steps(id: i32) -> Option<&'static [Step]> {
    const STINK: &[Step] = &[(Cond::Eq0(4), -16, 0, Ty::Stored), (Cond::Eq0(4), 16, 0, Ty::Stored)];
    const BUTTERFLY: &[Step] = &[(Cond::Eq0(4), -16, 0, Ty::Fixed(356)), (Cond::Eq0(4), 16, 0, Ty::Fixed(356))];
    const WINDY: &[Step] = &[(Cond::Ne0(3), 0, 0, Ty::Fixed(604)), (Cond::Eq0(2), 0, 0, Ty::Fixed(604)), (Cond::Eq0(3), 0, 0, Ty::Fixed(604)), (Cond::Eq0(4), 0, 0, Ty::Fixed(604))];
    const DRAGONFLY: &[Step] = &[(Cond::Eq0(3), -16, 0, Ty::Dragonfly), (Cond::Eq0(3), 16, 0, Ty::Dragonfly)];
    const FIREFLY: &[Step] = &[(Cond::FireFly, -16, 0, Ty::Stored), (Cond::FireFly, 16, 0, Ty::Stored), (Cond::FireFly, 0, -16, Ty::Stored), (Cond::FireFly, 0, 16, Ty::Stored)];
    const THEN_STORED: &[Step] = &[(Cond::Always, 0, 0, Ty::Stored)];
    Some(match id {
        SEQ_STINK_BUG => STINK,
        SEQ_BUTTERFLY => BUTTERFLY,
        SEQ_WINDY_BUTTERFLY => WINDY,
        SEQ_DRAGONFLY => DRAGONFLY,
        SEQ_FIREFLY => FIREFLY,
        SEQ_THEN_STORED => THEN_STORED,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Small helpers.

/// The arguments of `SpawnAnNPC(spawnTileX, spawnTileY, tileType, wallType, xRange, target)`.
#[derive(Clone, Copy)]
struct Args {
    x: i32,
    y: i32,
    tile_type: i32,
    wall_type: i32,
    x_range: bool,
    target: i32,
}

fn args(state: &NpcAiState) -> Args {
    let i = state.args.ints;
    Args { x: i[0], y: i[1], tile_type: i[2], wall_type: i[3], x_range: i[4] != 0, target: i[5] }
}

fn host_ok(host: Option<&NpcHostResult>) -> Result<&NpcHostResult, i32> {
    let h = host.ok_or(NPC_ERR_BAD_HOST)?;
    if h.status != 0 {
        return Err(NPC_ERR_BAD_HOST);
    }
    Ok(h)
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_FINISHED;
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(0, 0.0))
}

fn yield_service(state: &mut NpcAiState, c: NpcCommand, next_phase: u16) -> Result<NpcCommand, i32> {
    state.phase = next_phase;
    state.waiting = NPC_CMD_SERVICE;
    Ok(c)
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

/// `SpawnNPC(x, y, t)` (pixels) as the branch's last command.
fn spawn_px_done(state: &mut NpcAiState, rng: &mut UnifiedRandom, x: i32, y: i32, t: i32) -> Result<NpcCommand, i32> {
    let c = kit::spawn_natural(state, rng, x, y, t, 0, [0.0; 4], 255)?;
    yield_service(state, c, PH_AFTER_LAST)
}

/// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, t)` as the branch's last command.
fn spawn_done(state: &mut NpcAiState, rng: &mut UnifiedRandom, t: i32) -> Result<NpcCommand, i32> {
    let a = args(state);
    spawn_px_done(state, rng, a.x * 16 + 8, a.y * 16, t)
}

/// The first spawn of a sequence at the base (pixels), then [`run_seq`] on each answer.
#[allow(clippy::too_many_arguments)]
fn spawn_seq(state: &mut NpcAiState, rng: &mut UnifiedRandom, base_x: i32, base_y: i32, first: i32, seq: i32, stored: i32) -> Result<NpcCommand, i32> {
    let mut l = state.spawner.locals;
    l[L_SEQ] = seq;
    l[L_STEP] = 0;
    l[L_BASE_X] = base_x;
    l[L_BASE_Y] = base_y;
    l[L_TYPE] = stored;
    state.spawner.locals = l;
    let c = kit::spawn_natural(state, rng, base_x, base_y, first, 0, [0.0; 4], 255)?;
    yield_service(state, c, PH_SEQ)
}

/// The rest of a sequence: draw each step's condition in order, spawn on the first hit (then wait), DONE at the end.
fn run_seq(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let steps = seq_steps(state.spawner.locals[L_SEQ]).ok_or(NPC_ERR_BAD_STATE)?;
    let mut i = usize::try_from(state.spawner.locals[L_STEP]).map_err(|_| NPC_ERR_BAD_STATE)?;
    while i < steps.len() {
        let (cond, dx, dy, ty) = steps[i];
        let hit = match cond {
            Cond::Always => true,
            Cond::Eq0(n) => kit::next(rng, n)? == 0,
            Cond::Ne0(n) => kit::next(rng, n)? != 0,
            Cond::FireFly => kit::next(rng, state.spawner.world.fire_fly_multiple)? == 0,
        };
        i += 1;
        if hit {
            let t = match ty {
                Ty::Stored => state.spawner.locals[L_TYPE],
                Ty::Fixed(t) => t,
                Ty::Dragonfly => kit::dragonfly_type(rng, args(state).tile_type)?,
            };
            state.spawner.locals[L_STEP] = i as i32;
            let (bx, by) = (state.spawner.locals[L_BASE_X], state.spawner.locals[L_BASE_Y]);
            let c = kit::spawn_natural(state, rng, bx + dx, by + dy, t, 0, [0.0; 4], 255)?;
            return yield_service(state, c, PH_SEQ);
        }
    }
    finish(state)
}

fn lava(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = args(state);
    match kit::lava_bait_critters(state, host, rng, a.x, a.y)? {
        Sub::Yield(c) => yield_service(state, c, PH_LAVA),
        Sub::Done(_) => finish(state),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The segment.

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match state.phase {
        PH_START => {
            if host.is_some() {
                return Err(NPC_ERR_BAD_STATE);
            }
            start(state, ctx, rng)
        }
        PH_AFTER_DANGER => {
            let danger = host_ok(host)?.int_value != 0;
            // `if (flag17 && AnyDanger()) flag17 = false;` (asked only when flag17 was true).
            surface(state, ctx, rng, !danger)
        }
        PH_AFTER_FAIRY_ITEMS => {
            let bits = host_ok(host)?.int_value;
            let (flag18, flag19) = (bits & 1 != 0, bits & 2 != 0);
            let mut flag20 = kit::roll_luck(rng, state.spawner.luck, 100)? < 40;
            if !flag19 & flag18 {
                flag20 = true;
            }
            if !flag18 & flag19 {
                flag20 = false;
            }
            spawn_done(state, rng, if flag20 { 696 } else { 695 })
        }
        PH_AFTER_CAVERN_TYPE => {
            let t = host_ok(host)?.int_value;
            spawn_done(state, rng, t)
        }
        PH_SEQ => {
            host_ok(host)?;
            run_seq(state, rng)
        }
        PH_LAVA => {
            host_ok(host)?;
            lava(state, host, rng)
        }
        PH_AFTER_LAST => {
            host_ok(host)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn start(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = args(state);
    let input = state.input;
    if state.spawner.surface_spawn != 0 {
        let half = input.max_tiles_x / 2;
        let flag17 = (a.x - half).abs() as f32 / half as f32 > 0.33f32;
        if flag17 {
            return yield_service(state, service(S_ANY_DANGER), PH_AFTER_DANGER);
        }
        return surface(state, ctx, rng, false);
    }
    if state.spawner.under_ground != 0 {
        return underground(state, rng);
    }
    if a.y > input.max_tiles_y - 190 {
        return underworld(state, ctx, rng);
    }
    if check_to_spawn_rock_golem(state, rng, a.x, a.y, a.tile_type)? {
        return spawn_done(state, rng, 631);
    }
    cavern(state, ctx, rng)
}

/// `else if (surfaceSpawn)` (pristine 4175-4844), after `flag17` and its AnyDanger check.
fn surface(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, flag17: bool) -> Result<NpcCommand, i32> {
    let a = args(state);
    let sp = state.spawner;
    let input = state.input;
    let w = sp.world;
    let luck = sp.luck;
    let hard = input.hard_mode != 0;
    let day = input.day_time != 0;
    let expert = input.expert_mode != 0;
    let blood = input.blood_moon != 0;
    let graveyard = sp.zone_graveyard != 0;
    let water = sp.water_tile != 0;
    let raining = sp.raining != 0;
    let snow = sp.zone_snow != 0;
    let halloween = w.has(SPAWN_WORLD_HALLOWEEN);
    let xmas = w.has(SPAWN_WORLD_XMAS);
    let tt = a.tile_type;
    let armed = sp.locals[LOCAL_SPAWN_ARMED_ZOMBIES] != 0;
    let zombie_style = sp.locals[LOCAL_ZOMBIE_STYLE];

    if graveyard && !water && (tt == 2 || tt == 477) && kit::next(rng, 10)? == 0 {
        let t = if kit::next(rng, 2)? == 0 { 606 } else { 610 };
        return spawn_done(state, rng, t);
    }
    if snow && hard && raining && !kit::any_npcs(ctx, 243) && kit::roll_luck(rng, luck, 20)? == 0 {
        return spawn_done(state, rng, 243);
    }
    if !snow && hard && raining && kit::count_npcs(ctx, 250) < 2 && kit::next(rng, 10)? == 0 {
        return spawn_done(state, rng, 250);
    }
    if flag17 && hard && w.done(SPAWN_DOWNED_GOLEM_BOSS) && ((!w.done(SPAWN_DOWNED_MARTIANS) && kit::next(rng, 100)? == 0) || kit::next(rng, 400)? == 0) && !kit::any_npcs(ctx, 399) {
        return spawn_done(state, rng, 399);
    }
    if !graveyard && day {
        return surface_day(state, ctx, rng);
    }
    if graveyard {
        state.spawner.default_target = a.target;
    }
    if !graveyard && sp.locals[LOCAL_TOO_WINDY_FOR_BUTTERFLIES] == 0 && matches!(tt, 2 | 477 | 109 | 492) && !raining && kit::next(rng, w.fire_fly_chance)? == 0 && (a.y as f64) <= input.world_surface {
        let t6 = if tt == 109 { 358 } else { 355 };
        return spawn_seq(state, rng, a.x * 16 + 8, a.y * 16, t6, SEQ_FIREFLY, t6);
    }
    if (halloween || graveyard) && kit::next(rng, 12)? == 0 {
        return spawn_done(state, rng, 301);
    }
    if graveyard && kit::next(rng, 30)? == 0 {
        return spawn_done(state, rng, 316);
    }
    if (halloween || graveyard) && hard && kit::next(rng, 10)? == 0 {
        return spawn_done(state, rng, 304);
    }
    if kit::next(rng, 6)? == 0 || (w.moon_phase == 4 && kit::next(rng, 2)? == 0) {
        if hard && kit::next(rng, 3)? == 0 {
            return spawn_done(state, rng, 133);
        }
        if halloween && kit::next(rng, 2)? == 0 {
            let t = kit::next_range(rng, 317, 319)?;
            return spawn_done(state, rng, t);
        }
        if kit::next(rng, 2)? == 0 {
            let t = if kit::next(rng, 4)? == 0 { -43 } else { 2 };
            return spawn_done(state, rng, t);
        }
        let (neg, pos) = match kit::next(rng, 5)? {
            0 => (-38, 190),
            1 => (-39, 191),
            2 => (-40, 192),
            3 => (-41, 193),
            _ => (-42, 194),
        };
        if kit::next(rng, 3)? == 0 {
            return spawn_seq(state, rng, a.x * 16 + 8, a.y * 16, neg, SEQ_THEN_STORED, pos);
        }
        return spawn_done(state, rng, pos);
    }
    if hard && kit::next(rng, 50)? == 0 && blood && !kit::any_npcs(ctx, 109) {
        return spawn_done(state, rng, 109);
    }
    if kit::roll_only_bad_luck(rng, luck, 300)? == 0 && (blood || graveyard) {
        return spawn_done(state, rng, 53);
    }
    if kit::roll_only_bad_luck(rng, luck, 300)? == 0 && (blood || graveyard) {
        return spawn_done(state, rng, 536);
    }
    if !day && w.moon_phase == 0 && hard && kit::next(rng, 3)? != 0 {
        return spawn_done(state, rng, 104);
    }
    if !day && hard && kit::next(rng, 3)? == 0 {
        return spawn_done(state, rng, 140);
    }
    if blood && kit::next(rng, 5)? < 2 {
        let t = if kit::next(rng, 2)? == 0 { 489 } else { 490 };
        return spawn_done(state, rng, t);
    }
    if kit::tile_is(tt, kit::TILE_ICES_SNOW)? || tt == 162 {
        let t = if !graveyard && hard && kit::next(rng, 4)? == 0 {
            169
        } else if !graveyard && hard && kit::next(rng, 3)? == 0 {
            155
        } else if armed && expert && kit::next(rng, 2)? == 0 {
            431
        } else {
            161
        };
        return spawn_done(state, rng, t);
    }
    if raining && kit::next(rng, 2)? == 0 {
        let t = if kit::next(rng, 3)? != 0 {
            223
        } else if kit::next(rng, 2)? == 0 {
            -54
        } else {
            -55
        };
        return spawn_done(state, rng, t);
    }
    if !graveyard && !water && w.has(SPAWN_WORLD_SKYBLOCK_LOW_TILES) && !w.has(SPAWN_WORLD_DOWNED_ANY_PRE_HARDMODE_BOSS) && kit::next(rng, 3)? == 0 {
        let t = if kit::next(rng, 2)? == 0 {
            if armed && expert && kit::next(rng, 2)? == 0 {
                591
            } else {
                590
            }
        } else {
            let spawn_dist = (a.x - input.spawn_tile_x).abs();
            kit::basic_slime(rng, &input, &w, true, tt, spawn_dist)?
        };
        return spawn_done(state, rng, t);
    }
    if graveyard && kit::roll_only_bad_luck_extreme(rng, luck, 30)? == 0 {
        return spawn_done(state, rng, 691);
    }
    if graveyard && kit::next(rng, sp.locals[LOCAL_MAGGOT_ZOMBIE_CHANCE])? == 0 {
        return spawn_done(state, rng, 632);
    }
    if kit::next(rng, sp.locals[LOCAL_TORCH_ZOMBIE_CHANCE])? == 0 {
        let t = if armed && expert && kit::next(rng, 2)? == 0 { 591 } else { 590 };
        return spawn_done(state, rng, t);
    }
    if halloween && kit::next(rng, 2)? == 0 {
        let t = kit::next_range(rng, 319, 322)?;
        return spawn_done(state, rng, t);
    }
    if xmas && kit::next(rng, 2)? == 0 {
        let t = kit::next_range(rng, 331, 333)?;
        return spawn_done(state, rng, t);
    }
    if armed && zombie_style != 1 && expert && kit::next(rng, 3)? == 0 {
        let type7 = match zombie_style {
            2 => 432,
            3 => 433,
            4 => 434,
            5 => 435,
            6 => 436,
            _ => 430,
        };
        return spawn_done(state, rng, type7);
    }
    let (mut type8, num54, num55) = match zombie_style {
        1 => (132, -28, -29),
        2 => (186, -30, -31),
        3 => (187, -32, -33),
        4 => (188, -34, -35),
        5 => (189, -36, -37),
        6 => (200, -44, -45),
        _ => (3, -26, -27),
    };
    if kit::next(rng, 3)? == 0 {
        type8 = if kit::next(rng, 2)? != 0 { num55 } else { num54 };
    }
    spawn_done(state, rng, type8)
}

/// `if (!ZoneGraveyard && Main.dayTime) { .. return; }` (pristine 4198-4434).
fn surface_day(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = args(state);
    let sp = state.spawner;
    let input = state.input;
    let w = sp.world;
    let luck = sp.luck;
    let gold = w.gold_critter_chance;
    let day = input.day_time != 0;
    let water = sp.water_tile != 0;
    let raining = sp.raining != 0;
    let surface_spawn = sp.surface_spawn != 0;
    let too_windy = sp.locals[LOCAL_TOO_WINDY_FOR_BUTTERFLIES] != 0;
    let remix = input.remix_world != 0;
    let tt = a.tile_type;
    let mtx = input.max_tiles_x;
    let below_surface = (a.y as f64) <= input.world_surface;
    let (px, py) = (a.x * 16 + 8, a.y * 16);
    let num45 = (a.x - input.spawn_tile_x).abs();

    if !water && num45 < mtx / 2 && kit::next(rng, 15)? == 0 && matches!(tt, 2 | 477 | 109 | 492 | 147 | 161) {
        if tt == 147 || tt == 161 {
            let t = if kit::next(rng, 2)? == 0 { 148 } else { 149 };
            return spawn_done(state, rng, t);
        }
        if !too_windy && !raining && day && kit::next(rng, w.stink_bug_chance)? == 0 && surface_spawn {
            return spawn_seq(state, rng, px, py, 669, SEQ_STINK_BUG, 669);
        }
        if !too_windy && !raining && day && kit::next(rng, w.butterfly_chance)? == 0 && surface_spawn {
            let t = if kit::roll_luck(rng, luck, gold)? == 0 { 444 } else { 356 };
            return spawn_seq(state, rng, px, py, t, SEQ_BUTTERFLY, 356);
        }
        if too_windy && !raining && day && kit::next(rng, w.butterfly_chance / 2)? == 0 && surface_spawn {
            let t = if kit::roll_luck(rng, luck, gold)? == 0 { 605 } else { 604 };
            return spawn_seq(state, rng, px, py, t, SEQ_WINDY_BUTTERFLY, 604);
        }
        if kit::roll_luck(rng, luck, gold)? == 0 {
            return spawn_done(state, rng, 443);
        }
        if kit::roll_luck(rng, luck, gold)? == 0 && below_surface {
            return spawn_done(state, rng, 539);
        }
        if w.has(SPAWN_WORLD_HALLOWEEN) && kit::next(rng, 3)? != 0 {
            return spawn_done(state, rng, 303);
        }
        if w.has(SPAWN_WORLD_XMAS) && kit::next(rng, 3)? != 0 {
            return spawn_done(state, rng, 337);
        }
        if w.has(SPAWN_WORLD_PARTY_UP) && kit::next(rng, 3)? != 0 {
            return spawn_done(state, rng, 540);
        }
        if kit::next(rng, 3)? == 0 && below_surface {
            // Utils.SelectRandom(Main.rand, 299, 538).
            let t = [299, 538][kit::next(rng, 2)? as usize];
            return spawn_done(state, rng, t);
        }
        return spawn_done(state, rng, 46);
    }
    if !water && a.x > w.beach_distance && a.x < mtx - w.beach_distance && kit::next(rng, 12)? == 0 && tt == 53 {
        let t = kit::next_range(rng, 366, 368)?;
        return spawn_done(state, rng, t);
    }
    if (tt == 2 || tt == 477 || tt == 53) && !too_windy && !raining && day && kit::next(rng, 3)? != 0 && (below_surface || remix) {
        let (found, cx, cy) = kit::find_cattail_top(rng, &input, a.x, a.y)?;
        state.spawner.locals[LOCAL_CATTAIL_X] = cx;
        state.spawner.locals[LOCAL_CATTAIL_Y] = cy;
        if found {
            let t = if kit::roll_luck(rng, luck, gold)? == 0 { 601 } else { kit::dragonfly_type(rng, tt)? };
            return spawn_seq(state, rng, cx * 16 + 8, cy * 16, t, SEQ_DRAGONFLY, 0);
        }
    }
    if !water
        && num45 < mtx / 3
        && day
        && input.time < 18000.0
        && matches!(tt, 2 | 477 | 109 | 492)
        && kit::next(rng, 4)? == 0
        && below_surface
        && kit::count_npcs(ctx, 74) + kit::count_npcs(ctx, 297) + kit::count_npcs(ctx, 298) < 6
    {
        return bird(state, rng);
    }
    if !water && num45 < mtx / 3 && kit::next(rng, 15)? == 0 && matches!(tt, 2 | 477 | 109 | 492 | 147) {
        return bird(state, rng);
    }
    if !water && num45 > mtx / 3 && tt == 2 && kit::next(rng, 300)? == 0 && !kit::any_npcs(ctx, 50) {
        let mut c = service(S_SPAWN_ON_PLAYER);
        c.ints[1] = a.target;
        c.ints[2] = 50;
        return yield_service(state, c, PH_AFTER_LAST);
    }
    if !water && num45 > mtx / 8 && matches!(tt, 2 | 147 | 60 | 161) && kit::next(rng, 160)? == 0 && !kit::any_npcs(ctx, 696) && !kit::any_npcs(ctx, 695) {
        let mut c = service(S_FAIRY_ITEMS);
        c.ints[1] = a.target;
        return yield_service(state, c, PH_AFTER_FAIRY_ITEMS);
    }
    if !a.x_range && tt == 53 && (a.x < w.beach_distance || a.x > mtx - w.beach_distance) {
        if !water && kit::next(rng, 10)? == 0 {
            return spawn_done(state, rng, 602);
        }
        if !water {
            return finish(state);
        }
        return beach_water(state, rng);
    }
    if !water && tt == 53 && kit::next(rng, 5)? == 0 && kit::sandstone_check(&input, a.x, a.y)? && !water {
        return spawn_done(state, rng, 69);
    }
    if tt == 53 && !water {
        return spawn_done(state, rng, 61);
    }
    if !water && (num45 > mtx / 3 || remix) && (kit::next(rng, 15)? == 0 || (!w.done(SPAWN_DOWNED_GOBLINS) && w.has(SPAWN_WORLD_SHADOW_ORB_SMASHED) && kit::next(rng, 7)? == 0)) {
        return spawn_done(state, rng, 73);
    }
    if raining && kit::next(rng, 4)? == 0 {
        return spawn_done(state, rng, 224);
    }
    if !water && raining && kit::next(rng, 2)? == 0 {
        return spawn_done(state, rng, 225);
    }
    let windy_day = w.has(SPAWN_WORLD_HAPPY_WINDY_DAY);
    let wind_dir = sp.is_spawning_in_wind_direction != 0;
    if !water && a.wall_type == 0 && windy_day && wind_dir && kit::next(rng, 3)? != 0 {
        return spawn_done(state, rng, 594);
    }
    if !water && a.wall_type == 0 && (tt == 2 || tt == 477) && windy_day && wind_dir && kit::next(rng, 10)? != 0 && kit::cell_or_empty(a.x, a.y)?.tile_type as i32 == tt {
        return spawn_done(state, rng, 628);
    }
    if !water {
        let t = kit::basic_slime(rng, &input, &w, true, tt, num45)?;
        return spawn_done(state, rng, t);
    }
    finish(state)
}

/// The two bird branches (pristine 4300-4337): `Next(4)`, then the gold bird roll, then the kind.
fn bird(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let n = kit::next(rng, 4)?;
    if kit::roll_luck(rng, state.spawner.luck, state.spawner.world.gold_critter_chance)? == 0 {
        return spawn_done(state, rng, 442);
    }
    let t = match n {
        0 => 297,
        1 => 298,
        _ => 74,
    };
    spawn_done(state, rng, t)
}

/// The water half of the ocean-edge branch (pristine 4366-4433): find the surface above, then the sea critters.
fn beach_water(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = args(state);
    let (x, y) = (a.x, a.y);
    let mut num48 = -1;
    let mut num49 = -1;
    if (y as f64) < state.input.world_surface && y > 50 {
        let mut num50 = y - 1;
        while num50 > y - 50 {
            if kit::cell_or_empty(x, num50)?.liquid == 0 && !kit::solid_tile(x, num50)? && !kit::solid_tile(x, num50 + 1)? && !kit::solid_tile(x, num50 + 2)? {
                num48 = num50 + 2;
                if !kit::solid_tile(x, num48 + 1)? && !kit::solid_tile(x, num48 + 2)? {
                    num49 = num48 + 2;
                }
                break;
            }
            num50 -= 1;
        }
        if num48 > y {
            num48 = y;
        }
        if num49 > y {
            num49 = y;
        }
    }
    if kit::next(rng, 10)? != 0 {
        return finish(state);
    }
    let num51 = kit::next(rng, 4)?;
    if num51 == 0 && num48 > 0 {
        return spawn_px_done(state, rng, x * 16 + 8, num48 * 16, 625);
    }
    if num51 == 1 && num49 > 0 {
        return spawn_px_done(state, rng, x * 16 + 8, num49 * 16, 615);
    }
    match num51 {
        2 => {
            let num53 = if num49 > 0 { num49 } else { y };
            let t = if kit::roll_luck(rng, state.spawner.luck, state.spawner.world.gold_critter_chance)? == 0 { 627 } else { 626 };
            spawn_px_done(state, rng, x * 16 + 8, num53 * 16, t)
        }
        3 => {
            let num52 = if num49 > 0 { num49 } else { y };
            spawn_px_done(state, rng, x * 16 + 8, num52 * 16, 688)
        }
        _ => finish(state),
    }
}

/// `else if (underGround)` (pristine 4845-4890).
fn underground(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = args(state);
    let sp = state.spawner;
    let input = state.input;
    let hard = input.hard_mode != 0;
    let snow = sp.zone_snow != 0;
    let tt = a.tile_type;
    let t = if sp.no_worms == 0 && kit::next(rng, 50)? == 0 && !snow {
        if hard && kit::next(rng, 3)? != 0 {
            95
        } else {
            10
        }
    } else if hard && kit::next(rng, 3)? == 0 {
        140
    } else if hard && kit::next(rng, 2)? == 0 {
        141
    } else if input.remix_world != 0 {
        if matches!(tt, 147 | 161 | 163 | 164 | 162) || snow {
            147
        } else if kit::next(rng, 3)? == 0 {
            -9
        } else {
            -8
        }
    } else if tt == 147 || tt == 161 || snow {
        147
    } else {
        kit::basic_slime(rng, &input, &sp.world, false, tt, -1)?
    };
    spawn_done(state, rng, t)
}

/// `else if (spawnTileY > Main.maxTilesY - 190)` (pristine 4891-4938).
fn underworld(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = args(state);
    let input = state.input;
    let w = state.spawner.world;
    let hard = input.hard_mode != 0;
    let mech = w.done(SPAWN_DOWNED_MECH_BOSS_ANY);
    let mtx = input.max_tiles_x as f64;
    let t = if input.remix_world != 0 && (a.x as f64) > mtx * 0.38 + 50.0 && (a.x as f64) < mtx * 0.62 {
        59
    } else if hard && !w.done(SPAWN_SAVED_TAX_COLLECTOR) && kit::next(rng, 20)? == 0 && !kit::any_npcs(ctx, 534) {
        534
    } else if kit::next(rng, 8)? == 0 {
        if state.spawner.sub_phase != 0 {
            return Err(NPC_ERR_BAD_STATE);
        }
        return lava(state, None, rng);
    } else if kit::next(rng, 40)? == 0 && !kit::any_npcs(ctx, 39) {
        39
    } else if kit::next(rng, 14)? == 0 {
        24
    } else if kit::next(rng, 7)? == 0 {
        if kit::next(rng, 10)? == 0 {
            66
        } else if hard && mech && kit::next(rng, 5)? != 0 {
            156
        } else {
            62
        }
    } else if kit::next(rng, 3)? == 0 {
        59
    } else if hard && mech && kit::next(rng, 5)? != 0 {
        151
    } else {
        60
    };
    spawn_done(state, rng, t)
}

/// `Spawner.CheckToSpawnRockGolem(spawnTileX, spawnTileY, spawnTileType)` (pristine 5810-5825).
fn check_to_spawn_rock_golem(state: &NpcAiState, rng: &mut UnifiedRandom, x: i32, y: i32, tile_type: i32) -> Result<bool, i32> {
    if state.input.hard_mode == 0 || (tile_type != 1 && !kit::tile_is(tile_type, kit::TILE_CONVERSION_MOSS)?) || state.spawner.zone_snow != 0 {
        return Ok(false);
    }
    if kit::next(rng, 50)? != 0 {
        return Ok(false);
    }
    if kit::solid_tile(x - 1, y - 4)? || kit::solid_tile(x, y - 4)? || kit::solid_tile(x + 1, y - 4)? {
        return Ok(false);
    }
    Ok(true)
}

/// The cavern layer after the rock golem (pristine 4943-5249).
fn cavern(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = args(state);
    let sp = state.spawner;
    let hard = state.input.hard_mode != 0;
    let snow = sp.zone_snow != 0;
    let hallow = sp.zone_hallow != 0;
    let no_worms = sp.no_worms != 0;
    let tt = a.tile_type;
    let snowy_tile = matches!(tt, 147 | 161 | 162 | 163 | 164 | 200);
    let ice = tt == 147 || tt == 161 || tt == 162;

    let t = if kit::next(rng, 60)? == 0 {
        if snow {
            218
        } else {
            217
        }
    } else if matches!(tt, 116 | 117 | 164) && hard && !no_worms && kit::next(rng, 8)? == 0 {
        120
    } else if snowy_tile && !no_worms && hard && sp.zone_corrupt != 0 && kit::next(rng, 30)? == 0 {
        170
    } else if snowy_tile && !no_worms && hard && hallow && kit::next(rng, 30)? == 0 {
        171
    } else if snowy_tile && !no_worms && hard && sp.zone_crimson != 0 && kit::next(rng, 30)? == 0 {
        180
    } else if hard && snow && kit::next(rng, 10)? == 0 {
        154
    } else if !no_worms && kit::next(rng, 100)? == 0 && !hallow {
        if hard {
            95
        } else if snow {
            185
        } else {
            10
        }
    } else if snow && kit::next(rng, 20)? == 0 {
        185
    } else if (!hard && kit::next(rng, 10)? == 0) || (hard && kit::next(rng, 20)? == 0) {
        if snow || tt == 161 || tt == 147 {
            184
        } else if kit::next(rng, 3)? == 0 {
            -6
        } else {
            16
        }
    } else if (!hard || sp.world.has(SPAWN_WORLD_SKYBLOCK_LOW_TILES)) && kit::next(rng, 4)? == 0 {
        if sp.zone_jungle != 0 {
            -10
        } else if snow || tt == 161 || tt == 147 {
            184
        } else {
            -6
        }
    } else if kit::next(rng, 2)? == 0 {
        return cavern_monsters(state, ctx, rng);
    } else if hard && hallow_and_draw(rng, hallow)? {
        138
    } else if sp.zone_jungle != 0 {
        51
    } else if sp.zone_glowshroom != 0 && (tt == 70 || tt == 190) {
        634
    } else if hard && hallow {
        137
    } else if hard && kit::next(rng, 6)? > 0 {
        if kit::next(rng, 3)? == 0 && ice {
            150
        } else {
            93
        }
    } else if ice {
        if hard {
            169
        } else {
            150
        }
    } else {
        49
    };
    spawn_done(state, rng, t)
}

/// `ZoneHallow & (Main.rand.Next(2) == 0)`: not short-circuit, the draw happens whatever the zone.
fn hallow_and_draw(rng: &mut UnifiedRandom, hallow: bool) -> Result<bool, i32> {
    let d = kit::next(rng, 2)? == 0;
    Ok(hallow & d)
}

/// `else if (Main.rand.Next(2) == 0) { .. }` of the cavern layer (pristine 5012-5194).
fn cavern_monsters(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let a = args(state);
    let sp = state.spawner;
    let input = state.input;
    let hard = input.hard_mode != 0;
    let snow = sp.zone_snow != 0;
    let halloween = sp.world.has(SPAWN_WORLD_HALLOWEEN);
    let tt = a.tile_type;
    let deep = input.remix_world != 0 || (a.y as f64) > (input.rock_layer + input.max_tiles_y as f64) / 2.0;

    if kit::next(rng, 35)? == 0 && sp.zone_shadow_candle == 0 && sp.water_tile == 0 && kit::count_npcs(ctx, 453) == 0 {
        return spawn_done(state, rng, 453);
    }
    if kit::next(rng, 80)? == 0 {
        return spawn_done(state, rng, 195);
    }
    if hard && deep && kit::next(rng, 200)? == 0 {
        return spawn_done(state, rng, 172);
    }
    if deep && (kit::next(rng, 200)? == 0 || (sp.offensive_to_tim != 0 && kit::next(rng, 50)? == 0)) {
        return spawn_done(state, rng, 45);
    }
    if sp.near_marble != 0 && kit::next(rng, 4)? != 0 {
        let t = if kit::next(rng, 6)? != 0 && !kit::any_npcs(ctx, 480) && hard { 480 } else { 481 };
        return spawn_done(state, rng, t);
    }
    if sp.near_granite != 0 && kit::next(rng, 5)? != 0 {
        let t = if kit::next(rng, 6)? != 0 && !kit::any_npcs(ctx, 483) { 483 } else { 482 };
        return spawn_done(state, rng, t);
    }
    if hard && kit::next(rng, 10)? != 0 {
        let t = if kit::next(rng, 2)? == 0 {
            if snow {
                197
            } else if deep && kit::next(rng, 5)? == 0 {
                -15
            } else {
                77
            }
        } else if snow {
            206
        } else {
            110
        };
        return spawn_done(state, rng, t);
    }
    if sp.no_worms == 0 && (halloween || sp.zone_graveyard != 0) && kit::next(rng, 30)? == 0 {
        return spawn_done(state, rng, 316);
    }
    if kit::next(rng, 20)? == 0 {
        return spawn_done(state, rng, 44);
    }
    if tt == 147 || tt == 161 || tt == 162 {
        let t = if kit::next(rng, 15)? == 0 { 185 } else { 167 };
        return spawn_done(state, rng, t);
    }
    if snow {
        return spawn_done(state, rng, 185);
    }
    if kit::next(rng, 3)? == 0 {
        // cavernMonsterType[Main.rand.Next(2), Main.rand.Next(3)]: the draws here, the table read on the host.
        let i = kit::next(rng, 2)?;
        let j = kit::next(rng, 3)?;
        let mut c = service(S_CAVERN_MONSTER_TYPE);
        c.ints[1] = i;
        c.ints[2] = j;
        return yield_service(state, c, PH_AFTER_CAVERN_TYPE);
    }
    if sp.zone_glowshroom != 0 && (tt == 70 || tt == 190) {
        return spawn_done(state, rng, 635);
    }
    if halloween && kit::next(rng, 2)? == 0 {
        let t = kit::next_range(rng, 322, 325)?;
        return spawn_done(state, rng, t);
    }
    if input.expert_mode != 0 && kit::next(rng, 3)? == 0 {
        // Pristine tests `num56 == 0` three times: only 449 or 452.
        let t = if kit::next(rng, 4)? == 0 { 449 } else { 452 };
        return spawn_done(state, rng, t);
    }
    let (first, second, third) = match kit::next(rng, 4)? {
        0 => (21, -47, -46),
        1 => (201, -49, -48),
        2 => (202, -51, -50),
        _ => (203, -53, -52),
    };
    let t = if kit::next(rng, 3)? != 0 {
        first
    } else if kit::next(rng, 2)? == 0 {
        second
    } else {
        third
    };
    spawn_done(state, rng, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() {
        // Several units share the global tables; this one only needs them present.
        if kit::tile_bits(0).is_err() {
            assert_eq!(kit::trs_npc_spawn_set_tables([0u32].as_ptr(), 1, [0u32].as_ptr(), 1, [0u32].as_ptr(), 1, [0i32; 70].as_ptr(), 70), 0);
        }
    }

    /// Run segment D from its start, answering every command (int_value = `answer`), until DONE. Returns the
    /// commands' (service id, type) list.
    fn drive(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, answer: i32) -> Vec<(i32, i32)> {
        let mut log = Vec::new();
        let mut c = advance(state, None, ctx, rng).expect("start");
        for _ in 0..16 {
            if c.kind == NPC_CMD_DONE {
                assert_eq!({ state.waiting }, NPC_CMD_DONE);
                return log;
            }
            assert_eq!({ c.kind }, NPC_CMD_SERVICE);
            log.push(({ c.ints }[0], { c.ints }[3]));
            let h = NpcHostResult { int_value: answer, ..NpcHostResult::default() };
            c = advance(state, Some(&h), ctx, rng).expect("resume");
        }
        panic!("segment D did not finish");
    }

    fn base_state(x: i32, y: i32, tile_type: i32, max_y: i32) -> NpcAiState {
        let mut state = NpcAiState { phase: kit::SEGMENT_D, ..NpcAiState::default() };
        state.input.max_tiles_x = 64;
        state.input.max_tiles_y = max_y;
        state.input.world_surface = 40.0;
        state.input.rock_layer = 50.0;
        state.input.spawn_tile_x = 32;
        let mut a = NpcCommand::new(NPC_ENTRY_SPAWN_AN_NPC as u16);
        a.ints = [x, y, tile_type, 0, 0, 0, 0, 0];
        state.args = a;
        state.spawner.locals[LOCAL_TORCH_ZOMBIE_CHANCE] = 30;
        state.spawner.locals[LOCAL_MAGGOT_ZOMBIE_CHANCE] = 15;
        let w = &mut state.spawner.world;
        w.gold_critter_chance = 400;
        w.fire_fly_chance = 3;
        w.fire_fly_multiple = 2;
        w.butterfly_chance = 4;
        w.stink_bug_chance = 4;
        w.beach_distance = 10;
        state
    }

    #[test]
    fn every_layer_ends_in_done_for_many_seeds() {
        tables();
        let _grid = crate::npc::ai_118::tests::grid_tiles(64, 64, |x, y| crate::tile_grid::TileRecord {
            present: 1,
            tile_type: if y > 30 { 2 } else { 0 },
            s_header: if y > 30 { 0x20 } else { 0 },
            liquid: if x < 4 && y > 25 { 255 } else { 0 },
            ..crate::tile_grid::TileRecord::default()
        });
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let mut kinds = std::collections::BTreeSet::new();
        for seed in 0..300 {
            for scenario in 0..8 {
                let mut state = match scenario {
                    // surface day (grass), surface night, surface ocean edge in water, graveyard
                    0 | 1 | 2 | 3 => base_state(if scenario == 2 { 2 } else { 32 }, 30, if scenario == 2 { 53 } else { 2 }, 1200),
                    // underground, underworld, cavern, cavern hardmode
                    4 => base_state(32, 30, 1, 1200),
                    5 => base_state(32, 30, 1, 200),
                    _ => base_state(32, 30, 1, 1200),
                };
                let sp = &mut state.spawner;
                match scenario {
                    0 => {
                        sp.surface_spawn = 1;
                        state.input.day_time = 1;
                    }
                    1 => {
                        sp.surface_spawn = 1;
                        state.input.hard_mode = 1;
                        state.input.blood_moon = (seed % 2) as u8;
                        sp.locals[LOCAL_SPAWN_ARMED_ZOMBIES] = 1;
                        sp.locals[LOCAL_ZOMBIE_STYLE] = seed % 7;
                        state.input.expert_mode = 1;
                    }
                    2 => {
                        sp.surface_spawn = 1;
                        sp.water_tile = 1;
                        state.input.day_time = 1;
                    }
                    3 => {
                        sp.surface_spawn = 1;
                        sp.zone_graveyard = 1;
                        sp.raining = 1;
                    }
                    4 => sp.under_ground = 1,
                    5 => state.input.hard_mode = (seed % 2) as u8,
                    6 => sp.zone_snow = (seed % 3 == 0) as u8,
                    _ => {
                        state.input.hard_mode = 1;
                        sp.zone_hallow = 1;
                        state.input.expert_mode = 1;
                    }
                }
                let input = state.input;
                let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
                let mut rng = UnifiedRandom::new(seed * 31 + scenario);
                let log = drive(&mut state, &ctx, &mut rng, 1);
                for (id, _) in &log {
                    kinds.insert(*id);
                }
            }
        }
        assert!(kinds.contains(&kit::KIT_S_SPAWN_NATURAL));
        assert!(kinds.contains(&S_CAVERN_MONSTER_TYPE), "{kinds:?}");
    }

    #[test]
    fn firefly_sequence_spawns_around_the_base_then_finishes() {
        tables();
        let mut state = base_state(10, 20, 2, 1200);
        state.spawner.world.fire_fly_multiple = 1; // Next(1) == 0 always
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let c = spawn_seq(&mut state, &mut rng, 168, 320, 355, SEQ_FIREFLY, 355).unwrap();
        let mut spots = vec![({ c.ints }[1], { c.ints }[2], { c.ints }[3])];
        let h = NpcHostResult::default();
        loop {
            let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
            if c.kind == NPC_CMD_DONE {
                break;
            }
            spots.push(({ c.ints }[1], { c.ints }[2], { c.ints }[3]));
        }
        assert_eq!(spots, vec![(168, 320, 355), (152, 320, 355), (184, 320, 355), (168, 304, 355), (168, 336, 355)]);
    }

    #[test]
    fn surface_far_from_center_asks_any_danger_first() {
        tables();
        let mut state = base_state(2, 30, 2, 1200);
        state.spawner.surface_spawn = 1;
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(3);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { state.phase }), (NPC_CMD_SERVICE, S_ANY_DANGER, PH_AFTER_DANGER));
        // A host answer at the start or no answer later is a bad state.
        assert!(advance(&mut state, None, &ctx, &mut rng).is_err());
    }
}
