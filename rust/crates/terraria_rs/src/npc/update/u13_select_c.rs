//! ABI 31 unit 13 `select_c` (plans/npc-spawn-brief.md). **Ported**: the whole segment.
//!
//! Segment C of the select chain (entry 176, see u11_select_a.rs). Phases 2000..=2999.
//!
//! Source (pristine NPC.cs): 3623-4174 (`else if (CheckToSpawnUndergroundFairy(..))` through the corruption tiles
//! branch), with the helpers only it uses: CheckToSpawnUndergroundFairy 5827-5855, CheckToSpawnUndergroundGnomes
//! 5754-5795, CanSpawnDevourer (kit), SpawnHornet (kit `spawn_hornet`), SpawnFrog (kit `spawn_frog`),
//! Spawning_SandstoneCheck (kit). No match hands over to segment D (`spawn_kit::segment_next(state, SEGMENT_D)`).
//!
//! Phases:
//! * 2000 (entered with `host = None`): the fairy check up to `AnyHelpfulFairies` (luck roll, depth range). If it
//!   passes, yield [`S_ANY_HELPFUL_FAIRIES`] and wait in 2001; else run the rest of the chain.
//! * 2001: the fairy answer. Any helpful fairy: the check fails, run the rest of the chain. Else the fairy branch:
//!   its draws, then the kit spawn (ai2 = 2) and wait in 2002.
//! * 2002: the new fairy's index; yield [`S_TARGET_CLOSEST`] (`.TargetClosest()` on it) and wait in 2003.
//! * 2003: DONE.
//! * 2010: after the one spawn of any other branch (kit spawn, `SpawnFrog` or `SpawnHornet`): DONE.
//!
//! Locals read from segment A: `LOCAL_GNOME_CHANCE` (`gnomeChance`) and `LOCAL_MAX_VALUE` (`maxValue`).
//!
//! Ids: presentation and service `npc_unit_id(13, 0..=999)` = 163000..=163999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit13SelectC.cs` (`PresentationUnit13` / `ServiceUnit13`, which get the managed
//! `NPC.Spawner`).

use super::spawn_kit::{self, any_npcs, count_npcs, next, roll_luck};
use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = true;

/// Service: `NPC.AnyHelpfulFairies()` (bool_value; fairies' ai[2] is fresher than the peer table).
pub const S_ANY_HELPFUL_FAIRIES: i32 = npc_unit_id(13, 1);
/// Service: `Main.npc[i1].TargetClosest()` (i1 in 0..=200; pristine calls it on whatever `SpawnNPC` returned).
pub const S_TARGET_CLOSEST: i32 = npc_unit_id(13, 2);

const P_START: u16 = spawn_kit::SEGMENT_C;
const P_FAIRY_ANSWER: u16 = P_START + 1;
const P_FAIRY_SPAWNED: u16 = P_START + 2;
const P_FAIRY_TARGETED: u16 = P_START + 3;
const P_SPAWNED: u16 = P_START + 10;

/// This segment has no entry of its own: `select_chain` (update.rs) calls `advance` for phases in its range.

/// Per-entry admission.
#[allow(dead_code)]
pub fn admits(_entry: i32) -> bool {
    false
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn yield_service(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = NPC_CMD_SERVICE;
    Ok(c)
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.waiting = NPC_CMD_DONE;
    Ok(done_with(0, 0.0))
}

fn answer(state: &NpcAiState, host: Option<&NpcHostResult>) -> Result<NpcHostResult, i32> {
    let h = *host.ok_or(NPC_ERR_BAD_STATE)?;
    if h.status != 0 || state.waiting != NPC_CMD_SERVICE {
        return Err(NPC_ERR_BAD_HOST);
    }
    Ok(h)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match state.phase {
        P_START => {
            if host.is_some() {
                return Err(NPC_ERR_BAD_STATE);
            }
            if fairy_check_before_service(state, rng)? {
                return yield_service(state, P_FAIRY_ANSWER, service(S_ANY_HELPFUL_FAIRIES));
            }
            rest(state, ctx, rng)
        }
        P_FAIRY_ANSWER => {
            let h = answer(state, host)?;
            if h.bool_value != 0 {
                return rest(state, ctx, rng);
            }
            // pristine 3625-3630
            let mut type3 = spawn_kit::next_range(rng, 583, 586)?;
            if state.spawner.world.has(SPAWN_WORLD_TENTH_ANNIVERSARY) && state.input.get_good_world == 0 && next(rng, 4)? != 0 {
                type3 = 583;
            }
            let (x, y) = tile_xy(state);
            let c = spawn_kit::spawn_natural(state, rng, x * 16 + 8, y * 16, type3, 0, [0.0, 0.0, 2.0, 0.0], 255)?;
            yield_service(state, P_FAIRY_SPAWNED, c)
        }
        P_FAIRY_SPAWNED => {
            let h = answer(state, host)?;
            let mut c = service(S_TARGET_CLOSEST);
            c.ints[1] = h.int_value;
            yield_service(state, P_FAIRY_TARGETED, c)
        }
        P_FAIRY_TARGETED | P_SPAWNED => {
            answer(state, host)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// (spawnTileX, spawnTileY): the method's arguments i0 / i1.
fn tile_xy(state: &NpcAiState) -> (i32, i32) {
    let a = state.args.ints;
    (a[0], a[1])
}

/// `CheckToSpawnUndergroundFairy` (pristine 5827-5855) up to its `AnyHelpfulFairies()` call: true when only that
/// call is left to decide.
fn fairy_check_before_service(state: &NpcAiState, rng: &mut UnifiedRandom) -> Result<bool, i32> {
    let w = state.spawner.world;
    let input = state.input;
    if !w.has(SPAWN_WORLD_FAIRY_LOG) {
        return Ok(false);
    }
    let mut num = 500;
    if w.has(SPAWN_WORLD_TENTH_ANNIVERSARY) && input.get_good_world == 0 {
        num = 250;
    }
    if input.hard_mode != 0 {
        num = (num as f32 * 1.66f32) as i32;
    }
    if roll_luck(rng, state.spawner.luck, num)? != 0 {
        return Ok(false);
    }
    let (_, y) = tile_xy(state);
    let (ws, rl) = (input.world_surface, input.rock_layer);
    if (y as f64) < (ws + rl) / 2.0 || y >= input.max_tiles_y - 300 {
        return Ok(false);
    }
    Ok(true)
}

/// `CheckToSpawnUndergroundGnomes` (pristine 5754-5795).
fn gnomes_check(state: &NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, valid: bool, gnome_chance: i32) -> Result<bool, i32> {
    let input = state.input;
    if !valid {
        return Ok(false);
    }
    if input.eclipse != 0 || input.blood_moon != 0 {
        return Ok(false);
    }
    if roll_luck(rng, state.spawner.luck, gnome_chance)? != 0 {
        return Ok(false);
    }
    let mut num = input.world_surface * 0.800000011920929;
    let mut num2 = input.world_surface * 1.100000023841858;
    if input.remix_world != 0 {
        num = (input.max_tiles_y as f32 * 0.6f32) as f64;
        num *= 0.949999988079071;
        num2 = (input.max_tiles_y - 350) as f64;
    }
    let (x, y) = tile_xy(state);
    if (y as f64) < num || (y as f64) > num2 {
        return Ok(false);
    }
    if count_npcs(ctx, 624) > next(rng, 3)? {
        return Ok(false);
    }
    let tile = spawn_kit::cell_or_empty(x, y)?;
    if input.day_time != 0 && tile.wall == 0 {
        return Ok(false);
    }
    let wall = tile.wall as i32;
    if wall != 2 && wall != 63 && !(196..=199).contains(&wall) {
        return Ok(false);
    }
    Ok(true)
}

/// The chain after the fairy branch (pristine 3632-4174): one spawn command (phase 2010) or the hand-over to D.
fn rest(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match select(state, ctx, rng)? {
        Some(c) => yield_service(state, P_SPAWNED, c),
        None => spawn_kit::segment_next(state, spawn_kit::SEGMENT_D),
    }
}

#[allow(clippy::cognitive_complexity)]
fn select(state: &NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let sp = state.spawner;
    let input = state.input;
    let w = sp.world;
    let (x, y) = tile_xy(state);
    let tile_type = state.args.ints[2];
    let wall_type = state.args.ints[3];
    let luck = sp.luck;
    let gnome_chance = sp.locals[spawn_kit::LOCAL_GNOME_CHANCE];
    let max_value = sp.locals[spawn_kit::LOCAL_MAX_VALUE];

    let hard = input.hard_mode != 0;
    let remix = input.remix_world != 0;
    let day = input.day_time != 0;
    let ws = input.world_surface;
    let rl = input.rock_layer;
    let yf = y as f64;
    let water = sp.water_tile != 0;
    let no_worms = sp.no_worms != 0;
    let surface = sp.surface_spawn != 0;
    let (corrupt, crimson, hallow, jungle, snow) = (sp.zone_corrupt != 0, sp.zone_crimson != 0, sp.zone_hallow != 0, sp.zone_jungle != 0, sp.zone_snow != 0);
    let tenth = w.has(SPAWN_WORLD_TENTH_ANNIVERSARY);
    let here = || spawn_kit::cell_or_empty(x, y);

    let spawn = |rng: &mut UnifiedRandom, t: i32| -> Result<Option<NpcCommand>, i32> { spawn_kit::spawn_at_tile(state, rng, x, y, t).map(Some) };
    // SpawnNPC(x * 16 + 8, y * 16, t, 0, spawnTileX, spawnTileY)
    let spawn_ai = |rng: &mut UnifiedRandom, t: i32| -> Result<Option<NpcCommand>, i32> {
        spawn_kit::spawn_natural(state, rng, x * 16 + 8, y * 16, t, 0, [x as f32, y as f32, 0.0, 0.0], 255).map(Some)
    };
    let hornet = |rng: &mut UnifiedRandom| -> Result<Option<NpcCommand>, i32> { spawn_kit::spawn_hornet(state, rng, x, y).map(Some) };
    // The hardmode jungle/hive mix (-21 / -20 / -19 / -18 / 176).
    let hornet_mix = |rng: &mut UnifiedRandom| -> Result<Option<NpcCommand>, i32> {
        let t = if next(rng, 10)? == 0 {
            -21
        } else if next(rng, 10)? == 0 {
            -20
        } else if next(rng, 10)? == 0 {
            -19
        } else if next(rng, 10)? == 0 {
            -18
        } else {
            176
        };
        spawn(rng, t)
    };

    // 3632: surface/living tree gnomes.
    if !remix && !water && (!day || here()?.wall > 0) && sp.living_tree != 0 && input.eclipse == 0 && input.blood_moon == 0 && roll_luck(rng, luck, gnome_chance * 3)? == 0 && count_npcs(ctx, 624) <= next(rng, 3)? {
        return spawn(rng, 624);
    }
    // 3636: underground gnomes.
    if gnomes_check(state, ctx, rng, !corrupt && !crimson && !water, gnome_chance)? {
        return spawn(rng, 624);
    }
    // 3640
    if hard && tile_type == 70 && water {
        return spawn(rng, 256);
    }
    // 3644: surface mushrooms.
    if tile_type == 70 && yf <= ws && next(rng, 3)? != 0 {
        if (!hard && next(rng, 6)? == 0) || next(rng, 12)? == 0 {
            return spawn(rng, 360);
        }
        if next(rng, 3)? == 0 {
            if next(rng, 4)? == 0 && here()?.tile_type as i32 == tile_type {
                if hard && next(rng, 3)? != 0 {
                    return spawn_ai(rng, 260);
                }
                return spawn_ai(rng, 259);
            }
            if next(rng, 2)? == 0 {
                return spawn(rng, 257);
            }
            return spawn(rng, 258);
        }
        if next(rng, 2)? == 0 {
            return spawn(rng, 254);
        }
        return spawn(rng, 255);
    }
    // 3680: underground mushrooms.
    if tile_type == 70 && hard && yf >= ws && next(rng, 3)? != 0 && (!remix || input.get_good_world != 0 || y < input.max_tiles_y - 360) {
        if hard && roll_luck(rng, luck, 5)? == 0 && here()?.tile_type as i32 == tile_type {
            return spawn(rng, 374);
        }
        if (!hard && next(rng, 4)? == 0) || next(rng, 8)? == 0 {
            return spawn(rng, 360);
        }
        if next(rng, 4)? == 0 && here()?.tile_type as i32 == tile_type {
            if hard && next(rng, 3)? != 0 {
                return spawn_ai(rng, 260);
            }
            return spawn_ai(rng, 259);
        }
        if next(rng, 2)? == 0 {
            return spawn(rng, 257);
        }
        return spawn(rng, 258);
    }
    // 3713: devourer.
    if corrupt && next(rng, max_value)? == 0 && !no_worms && spawn_kit::can_spawn_devourer(&input, &w, x) {
        if hard && next(rng, 4)? != 0 {
            return spawn(rng, 98);
        }
        return spawn(rng, 7);
    }
    // 3724: remix mimics.
    if remix && !hard && yf > ws && roll_luck(rng, luck, 100)? == 0 {
        return spawn(rng, if snow { 629 } else { 85 });
    }
    // 3735: skyblock mimics.
    if w.has(SPAWN_WORLD_SKYBLOCK_LOW_TILES) && !remix && !hard && yf > rl && roll_luck(rng, luck, 100)? == 0 && !any_npcs(ctx, 85) && !any_npcs(ctx, 629) {
        return spawn(rng, if snow { 629 } else { 85 });
    }
    // 3746: hardmode mimics.
    if hard && yf > ws && roll_luck(rng, luck, if tenth { 50 } else { 75 })? == 0 {
        if next(rng, 2)? == 0 && corrupt && !any_npcs(ctx, 473) {
            return spawn(rng, 473);
        }
        if next(rng, 2)? == 0 && crimson && !any_npcs(ctx, 474) {
            return spawn(rng, 474);
        }
        if next(rng, 2)? == 0 && hallow && !any_npcs(ctx, 475) {
            return spawn(rng, 475);
        }
        if tenth && next(rng, 2)? == 0 && jungle && !any_npcs(ctx, 476) {
            return spawn(rng, 476);
        }
        return spawn(rng, if snow { 629 } else { 85 });
    }
    // 3773
    if hard && here()?.wall == 2 && next(rng, 20)? == 0 {
        return spawn(rng, 85);
    }
    // 3777: wraith.
    if hard && surface && !day && (next(rng, 20)? == 0 || (next(rng, 5)? == 0 && w.moon_phase == 4)) {
        return spawn(rng, 82);
    }
    // 3781: plantera bulb-less jungle: Dr. Man Fly.
    if tile_type == 60 && roll_luck(rng, luck, 500)? == 0 && !day {
        return spawn(rng, 52);
    }
    // 3785
    if tile_type == 60 && yf > ws && next(rng, 60)? == 0 {
        return spawn(rng, 219);
    }
    // 3789: worms (gold or plain).
    let plain_cavern = yf > ws && y < input.max_tiles_y - 210 && !snow && !crimson && !corrupt && !jungle && !hallow;
    if plain_cavern && next(rng, 8)? == 0 {
        let t = if roll_luck(rng, luck, w.gold_critter_chance)? == 0 { 448 } else { 357 };
        return spawn(rng, t);
    }
    // 3800: mice.
    if plain_cavern && next(rng, 13)? == 0 {
        let t = if roll_luck(rng, luck, w.gold_critter_chance)? == 0 { 447 } else { 300 };
        return spawn(rng, t);
    }
    // 3811
    if yf > ws && yf < (rl + input.max_tiles_y as f64) / 2.0 && !snow && !crimson && !corrupt && !hallow && next(rng, 13)? == 0 {
        return spawn(rng, 359);
    }
    // 3815: jungle surface critters.
    if surface && jungle && !crimson && !corrupt && next(rng, 7)? == 0 {
        if day && input.time < 43200.00064373016 && next(rng, 3)? != 0 {
            let t = match next(rng, 5)? {
                0 => 671,
                1 => 672,
                2 => 673,
                3 => 674,
                _ => 675,
            };
            return spawn(rng, t);
        }
        return spawn_kit::spawn_frog(state, ctx, rng, x, y).map(Some);
    }
    // 3843: hive.
    if tile_type == 225 && next(rng, 2)? == 0 {
        if hard && next(rng, 4)? != 0 {
            return hornet_mix(rng);
        }
        return hornet(rng);
    }
    // 3874: hardmode jungle.
    if tile_type == 60 && hard && next(rng, 3)? != 0 {
        if surface && !day && next(rng, 3)? == 0 {
            return spawn(rng, 152);
        }
        if surface && day && next(rng, 4)? != 0 {
            return spawn(rng, 177);
        }
        if yf > ws && next(rng, 100)? == 0 {
            return spawn(rng, 205);
        }
        if yf > ws && next(rng, 5)? == 0 {
            return spawn(rng, 236);
        }
        if yf > ws && next(rng, 4)? != 0 {
            return hornet_mix(rng);
        }
        if next(rng, 3)? == 0 && here()?.tile_type as i32 == tile_type {
            return spawn_ai(rng, 175);
        }
        return spawn(rng, 153);
    }
    // 3920: temple.
    let temple = sp.zone_lihzhard_temple != 0;
    if ((tile_type == 226 || tile_type == 232) && temple) || (remix && temple) {
        if next(rng, 3)? == 0 {
            return spawn(rng, 226);
        }
        return spawn(rng, 198);
    }
    // 3931
    if wall_type == 86 && next(rng, 8)? != 0 {
        return hornet(rng);
    }
    // 3935: deep jungle.
    if tile_type == 60 && ((!remix && yf > (ws + rl) / 2.0) || (remix && (yf < rl || next(rng, 2)? == 0))) {
        if next(rng, 4)? == 0 {
            return spawn(rng, 204);
        }
        if next(rng, 4)? == 0 && here()?.tile_type as i32 == tile_type {
            return spawn_ai(rng, 43);
        }
        return hornet(rng);
    }
    // 3950
    if tile_type == 60 && next(rng, 4)? == 0 {
        return spawn(rng, 51);
    }
    // 3954
    if tile_type == 60 && next(rng, 8)? == 0 && here()?.tile_type as i32 == tile_type {
        return spawn_ai(rng, 56);
    }
    // 3958: sandstorm.
    if w.has(SPAWN_WORLD_SANDSTORM) && sp.zone_sandstorm != 0 && spawn_kit::tile_is(tile_type, spawn_kit::TILE_CONVERSION_SAND)? && spawn_kit::sandstone_check(&input, x, y)? {
        if !w.done(SPAWN_DOWNED_BOSS1) && !hard {
            if next(rng, 2)? == 0 {
                return spawn(rng, 546);
            }
            if next(rng, 2)? == 0 {
                return spawn(rng, 61);
            }
            return spawn(rng, 69);
        }
        if hard && next(rng, 20)? == 0 && !any_npcs(ctx, 541) {
            return spawn(rng, 541);
        }
        if hard && !no_worms && next(rng, 3)? == 0 && count_npcs(ctx, 510) < 4 {
            return spawn_kit::spawn_natural(state, rng, x * 16 + 8, (y + 10) * 16, 510, 0, [0.0; 4], 255).map(Some);
        }
        if hard && !no_worms && next(rng, 2)? == 0 {
            let mut type4 = 542;
            if spawn_kit::tile_is(tile_type, spawn_kit::TILE_CORRUPT)? {
                type4 = 543;
            }
            if spawn_kit::tile_is(tile_type, spawn_kit::TILE_CRIMSON)? {
                type4 = 544;
            }
            if spawn_kit::tile_is(tile_type, spawn_kit::TILE_HALLOW)? {
                type4 = 545;
            }
            return spawn(rng, type4);
        }
        if hard && tile_type == 53 && next(rng, 3)? == 0 {
            return spawn(rng, 78);
        }
        if hard && tile_type == 112 && next(rng, 3)? == 0 {
            return spawn(rng, 79);
        }
        if hard && tile_type == 234 && next(rng, 3)? == 0 {
            return spawn(rng, 630);
        }
        if hard && tile_type == 116 && next(rng, 3)? == 0 {
            return spawn(rng, 80);
        }
        if next(rng, 2)? == 0 {
            return spawn(rng, 546);
        }
        if next(rng, 2)? == 0 {
            return spawn(rng, 580);
        }
        return spawn(rng, 581);
    }
    // 4032: mummies.
    if hard && tile_type == 53 && next(rng, 3)? == 0 {
        return spawn(rng, 78);
    }
    if hard && tile_type == 112 && next(rng, 2)? == 0 {
        return spawn(rng, 79);
    }
    if hard && tile_type == 234 && next(rng, 2)? == 0 {
        return spawn(rng, 630);
    }
    if hard && tile_type == 116 && next(rng, 2)? == 0 {
        return spawn(rng, 80);
    }
    // 4048: hallow.
    let hallow_tile = tile_type == 116 || tile_type == 117 || tile_type == 109 || tile_type == 164;
    if ((hard && sp.under_ground != 0) || (remix && next(rng, 2)? == 0)) && !water && hallow_tile {
        if w.done(SPAWN_DOWNED_PLANT_BOSS) && (remix || (!day && input.time < 16200.0)) && surface && roll_luck(rng, luck, 10)? == 0 && !any_npcs(ctx, 661) {
            return spawn(rng, 661);
        }
        if sp.raining != 0 && !any_npcs(ctx, 244) && roll_luck(rng, luck, 10)? == 0 {
            return spawn(rng, 244);
        }
        if !day && next(rng, 2)? == 0 {
            return spawn(rng, 122);
        }
        if next(rng, 10)? == 0 || (sp.zone_water_candle != 0 && next(rng, 10)? == 0) {
            return spawn(rng, 86);
        }
        return spawn(rng, 75);
    }
    // 4071
    if !no_worms && hard && next(rng, 50)? == 0 && !water && sp.deeper_than_rock_layer != 0 && hallow_tile {
        return spawn(rng, 84);
    }
    // 4075: crimson.
    if (tile_type == 204 && crimson) || tile_type == 199 || tile_type == 200 || tile_type == 203 || tile_type == 234 || tile_type == 662 || (remix && tile_type == 195) {
        let flag15 = if remix { yf <= rl } else { yf >= rl };
        if (hard & flag15) && next(rng, 40)? == 0 && !no_worms {
            return spawn(rng, 179);
        }
        if (hard & flag15) && next(rng, 5)? == 0 && !no_worms {
            return spawn(rng, 182);
        }
        if (hard & flag15) && next(rng, 2)? == 0 {
            return spawn(rng, 268);
        }
        if hard && next(rng, 3)? == 0 {
            if next(rng, 3)? == 0 {
                return spawn(rng, -24);
            }
            if next(rng, 3)? == 0 {
                return spawn(rng, -25);
            }
            return spawn(rng, 183);
        }
        if hard && (next(rng, 2)? == 0 || (yf > ws && !remix)) {
            return spawn(rng, 174);
        }
        if (here()?.wall > 0 && next(rng, 4)? != 0) || next(rng, 8)? == 0 {
            return spawn(rng, 239);
        }
        if next(rng, 2)? == 0 {
            return spawn(rng, 181);
        }
        if next(rng, 3)? == 0 {
            return spawn(rng, -22);
        }
        if next(rng, 3)? == 0 {
            return spawn(rng, -23);
        }
        return spawn(rng, 173);
    }
    // 4131: corruption.
    if (tile_type == 22 && corrupt) || tile_type == 23 || tile_type == 25 || tile_type == 112 || tile_type == 163 || tile_type == 661 || (remix && tile_type == 474) {
        let flag16 = if remix { yf <= rl } else { yf >= rl };
        if (hard & flag16) && next(rng, 40)? == 0 && !no_worms {
            return spawn(rng, 83);
        }
        if (hard & flag16) && next(rng, 3)? == 0 && here()?.tile_type as i32 == tile_type {
            return spawn_ai(rng, 101);
        }
        if hard && next(rng, 3)? == 0 {
            if next(rng, 3)? == 0 {
                return spawn(rng, 121);
            }
            return spawn(rng, 81);
        }
        // `(Main.rand.Next(2) == 0) | flag16`: the draw happens even when flag16 is true.
        if hard && {
            let d = next(rng, 2)? == 0;
            d | flag16
        } {
            return spawn(rng, 94);
        }
        if next(rng, 3)? == 0 {
            return spawn(rng, -11);
        }
        if next(rng, 3)? == 0 {
            return spawn(rng, -12);
        }
        return spawn(rng, 6);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() {
        let tiles = vec![0u32; 700];
        assert_eq!(spawn_kit::trs_npc_spawn_set_tables(tiles.as_ptr(), 700, [0u32; 400].as_ptr(), 400, [0u32; 700].as_ptr(), 700, [0i32; 70].as_ptr(), 70), 0);
    }

    fn base_state(tile_type: i32, wall: i32, y: i32) -> NpcAiState {
        let input = NpcAiInput { max_tiles_x: 64, max_tiles_y: 600, world_surface: 100.0, rock_layer: 200.0, ..NpcAiInput::default() };
        let mut state = NpcAiState { version: NPC_UPDATE_STATE_VERSION, phase: P_START, input, ..NpcAiState::default() };
        state.args.kind = NPC_ENTRY_SPAWN_AN_NPC as u16;
        state.args.ints[0] = 10;
        state.args.ints[1] = y;
        state.args.ints[2] = tile_type;
        state.args.ints[3] = wall;
        state.spawner.locals[spawn_kit::LOCAL_GNOME_CHANCE] = 10;
        state.spawner.locals[spawn_kit::LOCAL_MAX_VALUE] = 65;
        state.spawner.world.gold_critter_chance = 400;
        state.spawner.world.fire_fly_multiple = 3;
        state
    }

    /// Run the segment to its end, answering every service; returns the last command and the spawned types.
    fn run(mut state: NpcAiState, ctx: &NpcContext, seed: i32) -> (NpcCommand, Vec<i32>) {
        let mut rng = UnifiedRandom::new(seed);
        let mut host: Option<NpcHostResult> = None;
        let mut spawned = Vec::new();
        for _ in 0..8 {
            let c = advance(&mut state, host.as_ref(), ctx, &mut rng).expect("advance");
            if c.kind == spawn_kit::SEGMENT_NEXT || c.kind == NPC_CMD_DONE {
                if c.kind == spawn_kit::SEGMENT_NEXT {
                    assert_eq!({ state.phase }, spawn_kit::SEGMENT_D);
                }
                return (c, spawned);
            }
            assert_eq!({ c.kind }, NPC_CMD_SERVICE);
            let id = { c.ints }[0];
            if id == spawn_kit::KIT_S_SPAWN_NATURAL {
                spawned.push({ c.ints }[3]);
            }
            host = Some(NpcHostResult { int_value: 5, ..NpcHostResult::default() });
        }
        panic!("segment did not finish");
    }

    #[test]
    fn segment_c_spawns_or_hands_over() {
        tables();
        let _g = crate::npc::ai_118::tests::grid_tiles(64, 600, |_, _| crate::tile_grid::TileRecord { present: 1, wall: 2, tile_type: 60, s_header: 0x20, ..Default::default() });
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let mut matched = 0;
        let mut handed = 0;
        for (i, tile) in [70, 60, 225, 53, 116, 199, 23, 2, 0].iter().enumerate() {
            for hard in [0u8, 1] {
                for seed in 0..40 {
                    let mut state = base_state(*tile, if i % 2 == 0 { 86 } else { 0 }, 150 + seed * 7);
                    state.input.hard_mode = hard;
                    state.input.remix_world = (seed % 5 == 0) as u8;
                    state.spawner.zone_corrupt = (seed % 3 == 0) as u8;
                    state.spawner.zone_crimson = (seed % 4 == 0) as u8;
                    state.spawner.zone_jungle = (seed % 2 == 0) as u8;
                    state.spawner.surface_spawn = (seed % 3 == 1) as u8;
                    state.spawner.under_ground = 1;
                    state.spawner.living_tree = (seed % 6 == 0) as u8;
                    state.spawner.world.world = SPAWN_WORLD_FAIRY_LOG;
                    state.spawner.luck = if seed % 7 == 0 { 0.5 } else { 0.0 };
                    let input = state.input;
                    let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
                    let (c, spawned) = run(state, &ctx, seed);
                    if c.kind == NPC_CMD_DONE {
                        assert_eq!(spawned.len(), 1);
                        matched += 1;
                    } else {
                        assert!(spawned.is_empty());
                        handed += 1;
                    }
                }
            }
        }
        assert!(matched > 100 && handed > 0, "matched {matched}, handed {handed}");
    }

    #[test]
    fn fairy_branch_spawns_then_targets() {
        tables();
        let _g = crate::npc::ai_118::tests::grid_tiles(64, 600, |_, _| crate::tile_grid::TileRecord { present: 1, ..Default::default() });
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let mut state = base_state(0, 0, 160);
        state.spawner.world.world = SPAWN_WORLD_FAIRY_LOG;
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        // Find a seed whose RollLuck(500) hits.
        let seed = (0..20000).find(|s| UnifiedRandom::new(*s).next_max(500).unwrap() == 0).expect("seed");
        let mut rng = UnifiedRandom::new(seed);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, S_ANY_HELPFUL_FAIRIES));
        let h = NpcHostResult::default();
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.ints }[0], spawn_kit::KIT_S_SPAWN_NATURAL);
        assert!((583..586).contains(&{ c.ints }[3]));
        assert_eq!({ c.floats }[2], 2.0);
        let h = NpcHostResult { int_value: 7, ..NpcHostResult::default() };
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (S_TARGET_CLOSEST, 7));
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
    }
}
