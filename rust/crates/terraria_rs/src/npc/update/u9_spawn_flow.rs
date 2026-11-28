//! ABI 31 unit 9 `spawn_flow` (plans/npc-spawn-brief.md): ported and admitted.
//!
//! Entries (npc/update.rs):
//! * entry 144 `NPC.SpawnNPC()` (static): the whole spawn tick.
//!
//! Source (pristine NPC.cs): 81154-81163 `NPC.SpawnNPC` (noSpawnCycle, `RevengeManager.CheckRespawns` = kit service
//! 165002, `new Spawner().SpawnNPC()`); 264-288 the Spawner constructor (`numberOfActivePlayers` =
//! `world.active_players`, the invasion boss cap over the NPC slots; the host already packed a fresh Spawner, so
//! the constructor's fields are recomputed natively after CheckRespawns and written back); 290-307 `Spawner.SpawnNPC`
//! (the player loop; for each candidate set `spawner.player_index` and yield kit 165003 to get its facts); 309-343
//! `TrySpawnAnNPC` (FindSpawnTile = CALL 64, CheckNotSpawningOnScreen / FindGroundTile / GetSpawnWallType = kit
//! helpers, PostCheckChosenSpawnTile = CALL 65, SetSpawnFlagsForChosenTile = CALL 66, SpawnAnNPC = CALL 67,
//! SyncNewlySpawnedNPCs = kit 165001 on a server); 345-364 `CanSpawnEnemiesNear`; 366-426 `SetSpawnFlags`;
//! 443-472 `ShouldSpawnInvasionEnemies`; 474-930 `GetSpawnRate`; 5912-5976 `SlimeRainSpawns`.
//!
//! # Phases (entry 144)
//!
//! | phase | waiting for                    | then |
//! |-------|--------------------------------|------|
//! | 0     | start                          | noSpawnCycle: clear it, DONE; else kit 165002 CheckRespawns |
//! | 1     | CheckRespawns                  | service 159000 (the invasion-boss npcSlots sum) |
//! | 2     | npcSlots sum                   | the constructor's two fields; first candidate player (kit 165003) |
//! | 3     | the candidate's facts          | CanSpawnEnemiesNear; SlimeRainSpawns (SPAWN_NPC -> 4); TrySpawnAnNPC up to CALL 64 -> 5 |
//! | 4     | the slime rain spawn           | TrySpawnAnNPC up to CALL 64 -> 5 |
//! | 5     | CALL 64 FindSpawnTile          | on screen, ground, wall; CALL 65 -> 6 |
//! | 6     | CALL 65 PostCheckChosenSpawnTile | CALL 66 -> 7 |
//! | 7     | CALL 66 SetSpawnFlagsForChosenTile | CALL 67 -> 8 |
//! | 8     | CALL 67 SpawnAnNPC             | server: kit 165001 -> 9; else DONE |
//! | 9     | SyncNewlySpawnedNPCs           | DONE |
//!
//! A candidate whose TrySpawnAnNPC returns false moves on to the next player (phase 3 again, through kit 165003).
//! `scratch[0]` is the candidate's index. The player loop only selects players the context table shows active and
//! alive (one select per candidate instead of 255 round trips); `CanSpawnEnemiesNear` then re-checks the packed facts.
//!
//! `Main.tile` reads: kit `cell`; `Main.wallHouse` / `wallLight`: kit tables. `player.Center` is the packed player's
//! `center()`. `player.nearbyActiveNPCs` and `player.townNPCs` come from the packed player.
//!
//! Ids: presentation and service `npc_unit_id(9, 0..=999)` = 159000..=159999; the C# host side is
//! `csharp/common/PortDiag/NpcUnit9SpawnFlow.cs` (`PresentationUnit9` / `ServiceUnit9`, which get the managed
//! `NPC.Spawner`).
//! * service 159000: float_value = the sum of `npcSlots` over the active NPCs of types 315, 325, 327, 328, 344, 345,
//!   346 (the Spawner constructor's `num`, summed in slot order in float).

use super::spawn_kit::{self, cell_or_empty, next, next_range, wall_is, WALL_HOUSE, WALL_LIGHT};
use super::*;

/// Set to true when every entry of the unit is ported (and, for a select segment, the whole segment).
pub const ADMITTED: bool = true;

/// Service: the constructor's invasion-boss npcSlots sum (float_value).
pub const U9_S_INVASION_BOSS_SLOTS: i32 = 159000;

/// `Player.AFKTimeNeededForNoWormSpawns`.
const AFK_TIME_NEEDED_FOR_NO_WORM_SPAWNS: i32 = 300;

/// Per-entry admission.
#[allow(dead_code)]
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == NPC_ENTRY_SPAWN_NPC
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match state.args.kind as i32 {
        NPC_ENTRY_SPAWN_NPC => spawn_npc(state, host, ctx, rng),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn yield_cmd(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 100;
    state.waiting = NPC_CMD_DONE;
    Ok(super::done_with(0, 0.0))
}

fn host_ok(host: Option<&NpcHostResult>) -> Result<&NpcHostResult, i32> {
    match host {
        Some(h) if h.status == 0 => Ok(h),
        _ => Err(NPC_ERR_BAD_HOST),
    }
}

fn host_bool(h: &NpcHostResult) -> bool {
    h.bool_value != 0 || h.int_value != 0
}

fn spawn_npc(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match state.phase {
        0 => {
            if host.is_some() {
                return Err(NPC_ERR_BAD_STATE);
            }
            // NPC.SpawnNPC (81154).
            if state.spawner.world.has(SPAWN_WORLD_NO_SPAWN_CYCLE) {
                state.spawner.world.world &= !SPAWN_WORLD_NO_SPAWN_CYCLE;
                return done(state);
            }
            yield_cmd(state, 1, spawn_kit::kit_service(spawn_kit::KIT_S_REVENGE_CHECK_RESPAWNS))
        }
        1 => {
            host_ok(host)?;
            yield_cmd(state, 2, service(U9_S_INVASION_BOSS_SLOTS))
        }
        2 => {
            let h = host_ok(host)?;
            // The Spawner constructor (264-288).
            let sp = &mut state.spawner;
            sp.number_of_active_players = sp.world.active_players;
            let num = h.float_value;
            let num2 = (sp.world.default_max_spawns as f32 * (2.0f32 + 0.3f32 * sp.number_of_active_players as f32)) as i32;
            sp.reached_invasion_boss_cap = (num >= sp.number_of_active_players.wrapping_mul(num2) as f32) as u8;
            next_player(state, ctx, 0)
        }
        3 => {
            host_ok(host)?;
            let i = state.scratch[0];
            if state.spawner.player.index != i {
                return Err(NPC_ERR_BAD_HOST);
            }
            if !can_spawn_enemies_near(&state.spawner.player) {
                return next_player(state, ctx, i + 1);
            }
            if state.spawner.world.has(SPAWN_WORLD_SLIME_RAIN) {
                if let Some(c) = slime_rain_spawns(state, rng)? {
                    return yield_cmd(state, 4, c);
                }
            }
            try_spawn_begin(state, ctx, rng)
        }
        4 => {
            host_ok(host)?;
            try_spawn_begin(state, ctx, rng)
        }
        5 => {
            let h = host_ok(host)?;
            let i = state.scratch[0];
            if !host_bool(h) {
                return next_player(state, ctx, i + 1);
            }
            let (x, y) = (state.spawner.spawn_tile_x, state.spawner.spawn_tile_y);
            if !spawn_kit::check_not_spawning_on_screen(ctx, &state.spawner.world, x, y) {
                return next_player(state, ctx, i + 1);
            }
            let ground = spawn_kit::find_ground_tile(x, y)?;
            let tile_type = cell_or_empty(x, ground)?.tile_type as i32;
            let wall_type = spawn_kit::get_spawn_wall_type(x, y)?;
            let sp = &mut state.spawner;
            sp.ground_tile_y = ground;
            sp.tile_type = tile_type;
            sp.wall_type = wall_type;
            let mut c = super::call(super::NPC_CALL_POST_CHECK_SPAWN_TILE);
            c.ints[1] = x;
            c.ints[2] = y;
            c.ints[3] = tile_type;
            c.ints[4] = wall_type;
            yield_cmd(state, 6, c)
        }
        6 => {
            let h = host_ok(host)?;
            if !host_bool(h) {
                let i = state.scratch[0];
                return next_player(state, ctx, i + 1);
            }
            let sp = &state.spawner;
            let mut c = super::call(super::NPC_CALL_SET_SPAWN_FLAGS_FOR_TILE);
            c.ints[1] = sp.spawn_tile_x;
            c.ints[2] = sp.spawn_tile_y;
            c.ints[3] = sp.ground_tile_y;
            c.ints[4] = sp.tile_type;
            c.ints[5] = sp.wall_type;
            yield_cmd(state, 7, c)
        }
        7 => {
            host_ok(host)?;
            let sp = &state.spawner;
            let mut c = super::call(super::NPC_CALL_SPAWN_AN_NPC);
            c.ints[1] = sp.spawn_tile_x;
            c.ints[2] = sp.spawn_tile_y;
            c.ints[3] = sp.tile_type;
            c.ints[4] = sp.wall_type;
            c.ints[5] = (sp.x_range != 0) as i32;
            c.ints[6] = sp.player.index;
            yield_cmd(state, 8, c)
        }
        8 => {
            host_ok(host)?;
            if state.input.net_mode == 2 {
                return yield_cmd(state, 9, spawn_kit::kit_service(spawn_kit::KIT_S_SYNC_NEWLY_SPAWNED));
            }
            // TrySpawnAnNPC returned true: the player loop breaks.
            done(state)
        }
        9 => {
            host_ok(host)?;
            done(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The player loop of `Spawner.SpawnNPC` (290-307) from player `from`: select the next candidate, or DONE.
fn next_player(state: &mut NpcAiState, ctx: &NpcContext, from: i32) -> Result<NpcCommand, i32> {
    let mut i = from.max(0);
    while i < 255 {
        if ctx.player(i).is_some_and(|p| p.active != 0 && p.dead == 0) {
            state.scratch[0] = i;
            state.spawner.player_index = i;
            return yield_cmd(state, 3, spawn_kit::kit_service(spawn_kit::KIT_S_SELECT_PLAYER));
        }
        i += 1;
    }
    done(state)
}

/// `Spawner.CanSpawnEnemiesNear(player)` (345-364) on the packed facts.
fn can_spawn_enemies_near(p: &NpcSpawnPlayer) -> bool {
    if !p.flag(SPAWN_PLAYER_ACTIVE) || p.flag(SPAWN_PLAYER_DEAD) {
        return false;
    }
    // Main.IsJourneyMode && slider unlocked && GetShouldDisableSpawnsFor (the host packs the bit only then).
    if p.flag(SPAWN_PLAYER_JOURNEY_NO_SPAWNS) {
        return false;
    }
    if p.flag(SPAWN_PLAYER_NEAR_MOON_LORD) {
        return false;
    }
    true
}

/// `TrySpawnAnNPC` (309-343) up to the FindSpawnTile CALL: SetSpawnFlags, GetSpawnRate, the max-spawns check and the
/// spawn-rate draw. A false return moves on to the next player.
fn try_spawn_begin(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let input = state.input;
    set_spawn_flags(&mut state.spawner, ctx, &input, rng)?;
    let (spawn_rate, max_spawns) = get_spawn_rate(&mut state.spawner, &input, rng)?;
    state.spawner.spawn_rate = spawn_rate;
    state.spawner.max_spawns = max_spawns;
    let i = state.scratch[0];
    if state.spawner.player.nearby_active_npcs >= max_spawns as f32 {
        return next_player(state, ctx, i + 1);
    }
    if next(rng, spawn_rate)? != 0 {
        return next_player(state, ctx, i + 1);
    }
    let mut c = super::call(super::NPC_CALL_FIND_SPAWN_TILE);
    c.ints[1] = state.spawner.player.index;
    yield_cmd(state, 5, c)
}

/// `Spawner.SetSpawnFlags(player)` (366-426).
fn set_spawn_flags(sp: &mut NpcSpawner, ctx: &NpcContext, input: &NpcAiInput, rng: &mut UnifiedRandom) -> Result<(), i32> {
    let p = sp.player;
    let (cx, cy) = p.center();
    sp.p_x = (cx as i32) / 16;
    sp.p_y = (cy as i32) / 16;
    sp.luck = p.luck;
    sp.day_time = (input.day_time != 0) as u8;
    sp.raining = sp.world.has(SPAWN_WORLD_RAINING) as u8;
    sp.sky_mob = 0;
    sp.spawn_friendly = 0;
    sp.ignore_safe_walls = 0;
    sp.water_tile = 0;
    sp.near_granite = 0;
    sp.near_marble = 0;
    sp.spawn_spider = 0;
    sp.spawn_underground_desert = 0;
    sp.hard_dungeon = (sp.world.done(SPAWN_DOWNED_PLANT_BOSS) && input.hard_mode != 0) as u8;
    let z = |bit: u32| p.zone(bit) as u8;
    sp.zone_corrupt = z(SPAWN_ZONE_CORRUPT);
    sp.zone_crimson = z(SPAWN_ZONE_CRIMSON);
    sp.zone_hallow = z(SPAWN_ZONE_HALLOW);
    sp.zone_jungle = z(SPAWN_ZONE_JUNGLE);
    sp.zone_snow = z(SPAWN_ZONE_SNOW);
    sp.zone_glowshroom = z(SPAWN_ZONE_GLOWSHROOM);
    sp.zone_meteor = z(SPAWN_ZONE_METEOR);
    sp.zone_graveyard = z(SPAWN_ZONE_GRAVEYARD);
    sp.zone_dungeon = z(SPAWN_ZONE_DUNGEON);
    sp.zone_lihzhard_temple = z(SPAWN_ZONE_LIHZHARD_TEMPLE);
    sp.zone_sandstorm = z(SPAWN_ZONE_SANDSTORM);
    sp.zone_tower_solar = z(SPAWN_ZONE_TOWER_SOLAR);
    sp.zone_tower_vortex = z(SPAWN_ZONE_TOWER_VORTEX);
    sp.zone_tower_nebula = z(SPAWN_ZONE_TOWER_NEBULA);
    sp.zone_tower_stardust = z(SPAWN_ZONE_TOWER_STARDUST);
    sp.zone_old_one_army = z(SPAWN_ZONE_OLD_ONE_ARMY);
    sp.zone_water_candle = z(SPAWN_ZONE_WATER_CANDLE);
    sp.zone_peace_candle = z(SPAWN_ZONE_PEACE_CANDLE);
    sp.zone_shadow_candle = z(SPAWN_ZONE_SHADOW_CANDLE);
    sp.dual_dungeons_spawn_rules = sp.world.has(SPAWN_WORLD_DUAL_DUNGEONS) as u8;
    sp.in_dual_dungeon = (sp.dual_dungeons_spawn_rules != 0 && p.flag(SPAWN_PLAYER_INSIDE_UNBREAKABLE_WALLS)) as u8;
    // The host packs DUNGEON_TRESPASS as `GetProgressPlayerCanSafelyMatch() < GetProgressPlayerNeedsToMatch(player)`.
    sp.tresspassing_dual_dungeon = (sp.in_dual_dungeon != 0 && p.flag(SPAWN_PLAYER_DUNGEON_TRESPASS)) as u8;
    sp.invaders = should_spawn_invasion_enemies(ctx, input, &sp.world, p.position_x, p.position_y, rng)? as u8;
    if sp.zone_tower_solar != 0 || sp.zone_tower_nebula != 0 || sp.zone_tower_vortex != 0 || sp.zone_tower_stardust != 0 {
        sp.invaders = 1;
        sp.ignore_safe_walls = 1;
    }
    sp.town_npcs = p.town_npcs;
    let (px, py) = (sp.p_x, sp.p_y);
    let in_world = spawn_kit::in_world(input, px, py, 0);
    let wall = if in_world { cell_or_empty(px, py)?.wall as i32 } else { 0 };
    sp.no_worms = (in_world && wall_is(wall, WALL_HOUSE)?) as u8;
    sp.no_ground_worms = (p.afk_counter >= AFK_TIME_NEEDED_FOR_NO_WORM_SPAWNS) as u8;
    sp.sky_behind_player = (in_world && (wall_is(wall, WALL_LIGHT)? || wall == 73)) as u8;
    sp.living_tree = (in_world && wall == 244) as u8;
    let tx = (cx / 16.0f32) as f64;
    sp.in_remix_starting_area =
        (input.remix_world != 0 && tx > input.max_tiles_x as f64 * 0.39 + 50.0 && tx < input.max_tiles_x as f64 * 0.61) as u8;
    sp.player_has_starting_health = (p.stat_life_max <= 100) as u8;
    let (head, body) = (p.armor_head_type, p.armor_body_type);
    sp.offensive_to_tim = ((body == 4256 || (1282..=1287).contains(&body)) && head != 238) as u8;
    if sp.zone_shadow_candle != 0 {
        sp.no_worms = 0;
        sp.no_ground_worms = 0;
        sp.town_npcs = 0;
    }
    Ok(())
}

/// `Spawner.ShouldSpawnInvasionEnemies(position)` (443-472).
fn should_spawn_invasion_enemies(ctx: &NpcContext, input: &NpcAiInput, world: &NpcSpawnWorld, pos_x: f32, pos_y: f32, rng: &mut UnifiedRandom) -> Result<bool, i32> {
    if world.invasion_type <= 0 || world.invasion_delay != 0 || world.invasion_size <= 0 {
        return Ok(false);
    }
    if (pos_y as f64) < input.world_surface * 16.0 + world.s_height as f64 || input.spawn_tile_y as f64 > input.world_surface {
        let num = 3000;
        if pos_x as f64 > world.invasion_x * 16.0 - num as f64 && (pos_x as f64) < world.invasion_x * 16.0 + num as f64 {
            return Ok(true);
        }
        if world.invasion_x >= (input.max_tiles_x / 2 - 5) as f64 && world.invasion_x <= (input.max_tiles_x / 2 + 5) as f64 {
            for n in ctx.npcs.iter().take(NPC_SLOTS) {
                if n.town_npc != 0 && (pos_x - n.center().0).abs() < num as f32 {
                    if next(rng, 3)? == 0 {
                        break;
                    }
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// `(int)((double)v * k)`.
fn md(v: i32, k: f64) -> i32 {
    (v as f64 * k) as i32
}
/// `(int)((float)v * k)`.
fn mf(v: i32, k: f32) -> i32 {
    (v as f32 * k) as i32
}
/// `(int)((double)(float)v * k)`.
fn mfd(v: i32, k: f64) -> i32 {
    (v as f32 as f64 * k) as i32
}

/// `Spawner.GetSpawnRate(player, out spawnRate, out maxSpawns)` (474-930): (spawnRate, maxSpawns). Writes `noWorms` and
/// `spawnFriendly`; draws as pristine.
fn get_spawn_rate(sp: &mut NpcSpawner, input: &NpcAiInput, rng: &mut UnifiedRandom) -> Result<(i32, i32), i32> {
    let p = sp.player;
    let w = sp.world;
    let default_spawn_rate = w.default_spawn_rate;
    let default_max_spawns = w.default_max_spawns;
    let hard_mode = input.hard_mode != 0;
    let remix = input.remix_world != 0;
    let day_time = input.day_time != 0;
    let blood_moon = input.blood_moon != 0;
    let eclipse = input.eclipse != 0;
    let pumpkin_or_snow = w.has(SPAWN_WORLD_PUMPKIN_MOON) || w.has(SPAWN_WORLD_SNOW_MOON);
    let world_surface = input.world_surface;
    let rock_layer = input.rock_layer;
    let s_height = w.s_height as f64;
    let pos_y = p.position_y;
    let underworld_y = (w.underworld_layer.wrapping_mul(16)) as f32;

    let mut spawn_rate = default_spawn_rate;
    let mut max_spawns = default_max_spawns;
    if hard_mode {
        spawn_rate = md(default_spawn_rate, 0.9);
        max_spawns = default_max_spawns + 1;
    }
    if pos_y > underworld_y {
        max_spawns = mf(max_spawns, 2.0);
    } else if pos_y as f64 > rock_layer * 16.0 + s_height {
        if remix {
            if hard_mode {
                spawn_rate = md(spawn_rate, 0.45);
                max_spawns = mf(max_spawns, 1.8);
            } else {
                spawn_rate = md(spawn_rate, 0.5);
                max_spawns = mf(max_spawns, 1.7);
            }
        } else {
            spawn_rate = md(spawn_rate, 0.4);
            max_spawns = mf(max_spawns, 1.9);
        }
    } else if pos_y as f64 > world_surface * 16.0 + s_height {
        if remix {
            spawn_rate = md(spawn_rate, 0.4);
            max_spawns = mf(max_spawns, 1.9);
        } else if hard_mode {
            spawn_rate = md(spawn_rate, 0.45);
            max_spawns = mf(max_spawns, 1.8);
        } else {
            spawn_rate = md(spawn_rate, 0.5);
            max_spawns = mf(max_spawns, 1.7);
        }
    } else if remix {
        if !day_time {
            spawn_rate = md(spawn_rate, 0.6);
            max_spawns = mf(max_spawns, 1.3);
        }
    } else if !day_time {
        spawn_rate = md(spawn_rate, 0.6);
        max_spawns = mf(max_spawns, 1.3);
        if blood_moon {
            spawn_rate = md(spawn_rate, 0.3);
            max_spawns = mf(max_spawns, 1.8);
        }
        if pumpkin_or_snow && (pos_y as f64) < world_surface * 16.0 {
            spawn_rate = md(spawn_rate, 0.2);
            max_spawns = max_spawns.wrapping_mul(2);
        }
    } else if day_time && eclipse {
        spawn_rate = md(spawn_rate, 0.2);
        max_spawns = mf(max_spawns, 1.9);
    }
    if remix {
        if !day_time {
            if blood_moon {
                spawn_rate = md(spawn_rate, 0.3);
                max_spawns = mf(max_spawns, 1.8);
                if pos_y as f64 > rock_layer * 16.0 + s_height {
                    spawn_rate = md(spawn_rate, 0.6);
                }
            }
            if pumpkin_or_snow {
                spawn_rate = md(spawn_rate, 0.2);
                max_spawns = max_spawns.wrapping_mul(2);
                if pos_y as f64 > rock_layer * 16.0 + s_height {
                    spawn_rate = md(spawn_rate, 0.6);
                }
            }
        } else if day_time && eclipse {
            spawn_rate = md(spawn_rate, 0.2);
            max_spawns = mf(max_spawns, 1.9);
        }
    }
    if sp.zone_snow != 0 && ((pos_y / 16.0f32) as f64) < world_surface {
        let cloud_alpha = w.cloud_alpha;
        max_spawns = (max_spawns as f32 + max_spawns as f32 * cloud_alpha) as i32;
        spawn_rate = (spawn_rate as f32 * (1.0f32 - cloud_alpha + 1.0f32) / 2.0f32) as i32;
    }
    if w.has(SPAWN_WORLD_DRUNK) && cell_or_empty(sp.p_x, sp.p_y)?.wall == 86 {
        spawn_rate = md(spawn_rate, 0.3);
        max_spawns = mf(max_spawns, 1.8);
    }
    if sp.in_dual_dungeon != 0 || sp.zone_dungeon != 0 {
        spawn_rate = md(spawn_rate, 0.3);
        max_spawns = mf(max_spawns, 1.8);
    } else if sp.zone_sandstorm != 0 {
        spawn_rate = mf(spawn_rate, if hard_mode { 0.4 } else { 0.9 });
        max_spawns = mf(max_spawns, if hard_mode { 1.5 } else { 1.2 });
    } else if p.zone(SPAWN_ZONE_UNDERGROUND_DESERT) {
        spawn_rate = mf(spawn_rate, 0.2);
        max_spawns = mf(max_spawns, 3.0);
    } else if sp.zone_jungle != 0 {
        if sp.town_npcs == 0 {
            spawn_rate = md(spawn_rate, 0.4);
            max_spawns = mf(max_spawns, 1.5);
        } else if sp.town_npcs == 1 {
            spawn_rate = md(spawn_rate, 0.55);
            max_spawns = md(max_spawns, 1.4);
        } else if sp.town_npcs == 2 {
            spawn_rate = md(spawn_rate, 0.7);
            max_spawns = mf(max_spawns, 1.3);
        } else {
            spawn_rate = md(spawn_rate, 0.85);
            max_spawns = mf(max_spawns, 1.2);
        }
    } else if sp.zone_corrupt != 0 || sp.zone_crimson != 0 {
        spawn_rate = md(spawn_rate, 0.65);
        max_spawns = mf(max_spawns, 1.3);
    } else if sp.zone_meteor != 0 {
        spawn_rate = md(spawn_rate, 0.4);
        max_spawns = mf(max_spawns, 1.1);
    }
    if sp.zone_lihzhard_temple != 0 {
        spawn_rate = mf(spawn_rate, 0.8);
        max_spawns = mf(max_spawns, 1.2);
        if remix {
            spawn_rate = md(spawn_rate, 0.4);
            max_spawns = mf(max_spawns, 1.5);
        }
    }
    let evil = sp.zone_corrupt != 0 || sp.zone_crimson != 0;
    if remix && evil && ((pos_y / 16.0f32) as f64) < world_surface {
        spawn_rate = md(spawn_rate, 0.5);
        max_spawns = max_spawns.wrapping_mul(2);
    }
    if sp.zone_hallow != 0 && pos_y as f64 > rock_layer * 16.0 + s_height {
        spawn_rate = md(spawn_rate, 0.65);
        max_spawns = mf(max_spawns, 1.3);
    }
    if sp.tresspassing_dual_dungeon != 0 {
        spawn_rate = mf(spawn_rate, 0.6);
        max_spawns = mf(max_spawns, 1.3);
    }
    if w.wof_npc_index >= 0 && pos_y > underworld_y {
        max_spawns = mf(max_spawns, 0.3);
        spawn_rate = spawn_rate.wrapping_mul(3);
    }
    let nearby = p.nearby_active_npcs as f64;
    if nearby < max_spawns as f64 * 0.2 {
        spawn_rate = mf(spawn_rate, 0.6);
    } else if nearby < max_spawns as f64 * 0.4 {
        spawn_rate = mf(spawn_rate, 0.7);
    } else if nearby < max_spawns as f64 * 0.6 {
        spawn_rate = mf(spawn_rate, 0.8);
    } else if nearby < max_spawns as f64 * 0.8 {
        spawn_rate = mf(spawn_rate, 0.9);
    }
    if (pos_y / 16.0f32) as f64 > (world_surface + rock_layer) / 2.0 || evil {
        if nearby < max_spawns as f64 * 0.2 {
            spawn_rate = mf(spawn_rate, 0.7);
        } else if nearby < max_spawns as f64 * 0.4 {
            spawn_rate = mf(spawn_rate, 0.9);
        }
    }
    if remix && ((pos_y / 16.0f32) as f64) < world_surface && evil {
        spawn_rate = md(spawn_rate, 0.8);
        max_spawns = max_spawns.wrapping_mul(2);
    }
    if p.flag(SPAWN_PLAYER_INVIS) {
        spawn_rate = mf(spawn_rate, 1.2);
        max_spawns = mf(max_spawns, 0.8);
    }
    if p.flag(SPAWN_PLAYER_CALMED) {
        spawn_rate = mf(spawn_rate, 1.65);
        max_spawns = mf(max_spawns, 0.6);
    }
    if p.flag(SPAWN_PLAYER_SUNFLOWER) {
        spawn_rate = mf(spawn_rate, 1.2);
        max_spawns = mf(max_spawns, 0.8);
    }
    if p.flag(SPAWN_PLAYER_ANGLER_SET) {
        spawn_rate = mf(spawn_rate, 1.3);
        max_spawns = mf(max_spawns, 0.7);
    }
    if p.flag(SPAWN_PLAYER_ENEMY_SPAWNS) {
        spawn_rate = md(spawn_rate, 0.5);
        max_spawns = mf(max_spawns, 2.0);
    }
    if sp.zone_water_candle != 0 {
        if sp.zone_peace_candle == 0 {
            spawn_rate = md(spawn_rate, 0.75);
            max_spawns = mf(max_spawns, 1.5);
        }
    } else if sp.zone_peace_candle != 0 {
        spawn_rate = md(spawn_rate, 1.3);
        max_spawns = mf(max_spawns, 0.7);
    }
    if sp.zone_water_candle != 0 && ((pos_y / 16.0f32) as f64) < world_surface * 0.3499999940395355 {
        spawn_rate = md(spawn_rate, 0.5);
    }
    if p.flag(SPAWN_PLAYER_NEAR_FAIRY) {
        spawn_rate = mf(spawn_rate, 1.2);
        max_spawns = mf(max_spawns, 0.8);
    }
    if (spawn_rate as f64) < default_spawn_rate as f64 * 0.1 {
        spawn_rate = md(default_spawn_rate, 0.1);
    }
    if max_spawns > default_max_spawns.wrapping_mul(3) {
        max_spawns = default_max_spawns.wrapping_mul(3);
    }
    if input.get_good_world != 0 {
        spawn_rate = mf(spawn_rate, 0.8);
        max_spawns = mf(max_spawns, 1.2);
    }
    // Main.IsJourneyMode && slider unlocked && GetRemappedSliderValueFor (the host packs the bit only then).
    if p.flag(SPAWN_PLAYER_JOURNEY_REMAP) {
        let value = p.journey_remap;
        spawn_rate = (spawn_rate as f32 / value) as i32;
        max_spawns = (max_spawns as f32 * value) as i32;
    }
    let invasion_cap = (default_max_spawns as f64 * (2.0 + 0.3 * sp.number_of_active_players as f64)) as i32;
    if pumpkin_or_snow && (remix || (pos_y as f64) < world_surface * 16.0) {
        max_spawns = invasion_cap;
        spawn_rate = 20;
    }
    if w.has(SPAWN_WORLD_DD2_ONGOING) && sp.zone_old_one_army != 0 {
        max_spawns = default_max_spawns;
        spawn_rate = default_spawn_rate;
    }
    if sp.invaders != 0 {
        max_spawns = invasion_cap;
        spawn_rate = 20;
    }
    if sp.zone_dungeon != 0 && !w.done(SPAWN_DOWNED_BOSS3) {
        spawn_rate = 10;
    }
    let low_tiles = w.has(SPAWN_WORLD_SKYBLOCK_LOW_TILES);
    if low_tiles {
        spawn_rate /= 2;
    }
    let mut flag = sp.zone_corrupt != 0 || sp.zone_crimson != 0;
    if w.has(SPAWN_WORLD_INFECTED) {
        flag = false;
    }
    if sp.invaders == 0
        && ((!blood_moon && !pumpkin_or_snow) || day_time)
        && (!eclipse || !day_time)
        && !flag
        && sp.zone_crimson == 0
        && sp.zone_meteor == 0
        && sp.zone_old_one_army == 0
    {
        let graveyard = sp.zone_graveyard != 0;
        let peace = sp.zone_peace_candle != 0;
        if p.center().1 / 16.0f32 > w.underworld_layer as f32 && sp.in_remix_starting_area == 0 {
            if sp.town_npcs == 1 {
                if !low_tiles {
                    if next(rng, 2)? == 0 {
                        sp.no_worms = 1;
                    }
                    if next(rng, 10)? == 0 {
                        sp.spawn_friendly = 1;
                        max_spawns = mfd(max_spawns, 0.5);
                    } else {
                        spawn_rate = mfd(spawn_rate, 1.25);
                    }
                }
            } else if sp.town_npcs == 2 {
                if next(rng, 4)? != 0 {
                    sp.no_worms = 1;
                }
                if next(rng, 5)? == 0 {
                    sp.spawn_friendly = 1;
                    max_spawns = mfd(max_spawns, 0.5);
                } else {
                    spawn_rate = mfd(spawn_rate, 1.5);
                }
            } else if sp.town_npcs >= 3 {
                if next(rng, 10)? != 0 {
                    sp.no_worms = 1;
                }
                if next(rng, 3)? == 0 {
                    sp.spawn_friendly = 1;
                    max_spawns = mfd(max_spawns, 0.5);
                } else {
                    spawn_rate = mf(spawn_rate, 2.0);
                }
            }
        } else if sp.town_npcs == 1 {
            sp.no_worms = 1;
            if !low_tiles {
                if graveyard && (!peace || next(rng, 3)? == 0) {
                    spawn_rate = mfd(spawn_rate, 1.66);
                    if next(rng, 9)? == 1 {
                        sp.spawn_friendly = 1;
                        max_spawns = mfd(max_spawns, 0.6);
                    }
                } else if next(rng, 3)? == 1 {
                    sp.spawn_friendly = 1;
                    max_spawns = mfd(max_spawns, 0.6);
                } else {
                    spawn_rate = mf(spawn_rate, 2.0);
                }
            }
        } else if sp.town_npcs == 2 {
            sp.no_worms = 1;
            if graveyard && (!peace || next(rng, 3)? == 0) {
                spawn_rate = mfd(spawn_rate, 2.33);
                if next(rng, 6)? == 1 {
                    sp.spawn_friendly = 1;
                    max_spawns = mfd(max_spawns, 0.6);
                }
            } else if next(rng, 3)? != 0 {
                sp.spawn_friendly = 1;
                max_spawns = mfd(max_spawns, 0.6);
            } else {
                spawn_rate = mf(spawn_rate, 3.0);
            }
        } else if sp.town_npcs >= 3 {
            sp.no_worms = 1;
            if graveyard && (!peace || next(rng, 3)? == 0) {
                spawn_rate = mf(spawn_rate, 3.0);
                if next(rng, 3)? == 1 {
                    sp.spawn_friendly = 1;
                    max_spawns = mfd(max_spawns, 0.6);
                }
            } else {
                if input.expert_mode == 0 || next(rng, 30)? != 0 {
                    sp.spawn_friendly = 1;
                }
                max_spawns = mfd(max_spawns, 0.6);
            }
        }
    }
    if sp.spawn_friendly == 0 && spawn_kit::roll_only_bad_luck_extreme(rng, sp.luck, 50)? == 0 {
        spawn_rate = mf(spawn_rate, 0.85);
        max_spawns = mf(max_spawns, 1.15);
    }
    Ok((spawn_rate, max_spawns))
}

/// `Spawner.SlimeRainSpawns(player)` (5912-5976): the draws, then the SPAWN_NPC command (natural source, no luck
/// draws: pristine calls `NewNPC` directly) or None when nothing spawns.
fn slime_rain_spawns(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let p = state.spawner.player;
    let w = state.spawner.world;
    let y = w.max_world_view_y;
    let x = w.max_world_view_x;
    let num = 15.0f32;
    if p.position_y as f64 > input.world_surface * 16.0 + (y / 2) as f64 || p.nearby_active_npcs > num {
        return Ok(None);
    }
    let num2 = p.nearby_active_npcs / num;
    let mut num3 = 45 + (450.0f32 * num2) as i32;
    if input.expert_mode != 0 {
        num3 = (num3 as f64 * 0.85) as i32;
    }
    if p.flag(SPAWN_PLAYER_JOURNEY_REMAP) {
        num3 = (num3 as f32 / p.journey_remap) as i32;
    }
    if next(rng, num3)? != 0 {
        return Ok(None);
    }
    let (cx, cy) = p.center();
    let num4 = (cx - x as f32) as i32;
    let max_value = num4.wrapping_add(x.wrapping_mul(2));
    let min_value = (cy as f64 - y as f64 * 1.5) as i32;
    let max_value2 = (cy as f64 - y as f64 * 0.75) as i32;
    let mut num5 = next_range(rng, num4, max_value)?;
    let mut num6 = next_range(rng, min_value, max_value2)?;
    num5 /= 16;
    num6 /= 16;
    if num5 < 10
        || num5 > input.max_tiles_x + 10
        || (num6 as f64) < input.world_surface * 0.3
        || num6 as f64 > input.world_surface
        || spawn_kit::solid_tiles(num5 - 3, num5 + 3, num6 - 5, num6 + 2)?
        || wall_is(cell_or_empty(num5, num6)?.wall as i32, WALL_HOUSE)?
    {
        return Ok(None);
    }
    let mut npc_type = 1;
    if next(rng, 200)? == 0 {
        npc_type = -4;
    } else if input.expert_mode != 0 {
        if next(rng, 7)? == 0 {
            npc_type = -7;
        } else if next(rng, 3)? == 0 {
            npc_type = -3;
        }
    } else if next(rng, 10)? == 0 {
        npc_type = -7;
    } else if next(rng, 5)? < 2 {
        npc_type = -3;
    }
    // NewNPC(GetSpawnSourceForNaturalSpawn(), num5 * 16 + 8, num6 * 16, type): Start 0, ai 0, Target 255.
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
    c.ints[0] = num5 * 16 + 8;
    c.ints[1] = num6 * 16;
    c.ints[2] = npc_type;
    c.ints[3] = 0;
    c.ints[4] = 255;
    c.ints[5] = 2;
    Ok(Some(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0].active = 1;
        ps[0].index = 0;
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn upload_tables() {
        let tiles = vec![0u32; 700];
        let walls = vec![0u32; 400];
        let npcs = vec![0u32; 700];
        let ids = vec![1i32; 70];
        assert_eq!(spawn_kit::trs_npc_spawn_set_tables(tiles.as_ptr(), 700, walls.as_ptr(), 400, npcs.as_ptr(), 700, ids.as_ptr(), 70), 0);
    }

    fn player0() -> NpcSpawnPlayer {
        NpcSpawnPlayer {
            index: 0,
            flags: SPAWN_PLAYER_ACTIVE,
            position_x: 50.0 * 16.0,
            position_y: 20.0 * 16.0,
            width: 20,
            height: 42,
            luck: 0.0,
            stat_life_max: 100,
            ..NpcSpawnPlayer::default()
        }
    }

    fn spawner() -> NpcSpawner {
        let mut sp = NpcSpawner { player_index: -1, default_target: 255, ..NpcSpawner::default() };
        sp.player.index = -1;
        sp.world.s_width = 1920;
        sp.world.s_height = 1080;
        sp.world.default_max_spawns = 5;
        sp.world.default_spawn_rate = 600;
        sp.world.active_players = 1;
        sp.world.underworld_layer = 180;
        sp.world.wof_npc_index = -1;
        sp.world.max_world_view_x = 1920;
        sp.world.max_world_view_y = 1200;
        sp
    }

    fn input() -> NpcAiInput {
        NpcAiInput { max_tiles_x: 100, max_tiles_y: 200, world_surface: 40.0, rock_layer: 80.0, day_time: 1, spawn_tile_y: 30, ..NpcAiInput::default() }
    }

    /// Drive entry 144 with a fake host: `answer(command, state)` gives each host answer and may edit the spawner as
    /// the host's repack would. Returns the command kinds/ids seen and the final state.
    fn drive(sp: NpcSpawner, seed: i32, mut answer: impl FnMut(&NpcCommand, &mut NpcAiState) -> NpcHostResult) -> (Vec<(u16, i32)>, NpcAiState) {
        let (ps, ns) = tables();
        let rng = NpcRng::from_rng(&UnifiedRandom::new(seed));
        let args = NpcCommand { kind: NPC_ENTRY_SPAWN_NPC as u16, ..NpcCommand::default() };
        let inp = input();
        let (mut state, mut command) = (NpcAiState::default(), NpcCommand::default());
        assert_eq!(super::super::trs_npc_spawn_start(&args, &sp, &inp, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut command), 0);
        let mut seen = vec![];
        for _ in 0..64 {
            seen.push(({ command.kind }, { command.ints }[0]));
            if command.kind == NPC_CMD_DONE {
                return (seen, state);
            }
            let mut host = answer(&command, &mut state);
            host.rng = state.rng;
            let mut next = NpcAiState::default();
            let status = super::super::trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut command);
            assert_eq!(status, 0, "resume after {seen:?}");
            state = next;
        }
        panic!("no DONE: {seen:?}");
    }

    fn default_answer(c: &NpcCommand, state: &mut NpcAiState) -> NpcHostResult {
        // The select-player repack.
        if c.kind == NPC_CMD_SERVICE && { c.ints }[0] == spawn_kit::KIT_S_SELECT_PLAYER {
            state.spawner.player = if state.spawner.player_index == 0 { player0() } else { NpcSpawnPlayer { index: state.spawner.player_index, ..NpcSpawnPlayer::default() } };
        }
        NpcHostResult::default()
    }

    #[test]
    fn admitted_and_routed() {
        assert!(admits(NPC_ENTRY_SPAWN_NPC));
        assert!(super::super::npc_update_admitted(NPC_ENTRY_SPAWN_NPC));
    }

    #[test]
    fn no_spawn_cycle_clears_and_returns() {
        let mut sp = spawner();
        sp.world.world |= SPAWN_WORLD_NO_SPAWN_CYCLE;
        let (seen, state) = drive(sp, 1, default_answer);
        assert_eq!(seen, vec![(NPC_CMD_DONE, 0)]);
        assert!(!state.spawner.world.has(SPAWN_WORLD_NO_SPAWN_CYCLE));
    }

    #[test]
    fn tick_runs_the_flow_and_ends() {
        let _g = crate::npc::ai_118::tests::grid_tiles(100, 200, |_, _| crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() });
        upload_tables();
        // Try many seeds: some reach FindSpawnTile (answer false -> next player -> DONE), all must finish cleanly.
        let mut reached_find = false;
        for seed in 0..200 {
            let (seen, state) = drive(spawner(), seed, |c, st| {
                let h = default_answer(c, st);
                if c.kind == NPC_CMD_SERVICE && { c.ints }[0] == U9_S_INVASION_BOSS_SLOTS {
                    return NpcHostResult { float_value: 0.0, ..h };
                }
                h
            });
            assert_eq!(seen[0], (NPC_CMD_SERVICE, spawn_kit::KIT_S_REVENGE_CHECK_RESPAWNS));
            assert_eq!(seen[1], (NPC_CMD_SERVICE, U9_S_INVASION_BOSS_SLOTS));
            assert_eq!(seen[2], (NPC_CMD_SERVICE, spawn_kit::KIT_S_SELECT_PLAYER));
            assert_eq!(seen.last().unwrap().0, NPC_CMD_DONE);
            assert_eq!({ state.spawner.number_of_active_players }, 1);
            assert_eq!({ state.spawner.p_x }, (50 * 16 + 10) / 16);
            assert_eq!({ state.spawner.player_has_starting_health }, 1);
            if seen.iter().any(|&(k, id)| k == NPC_CMD_CALL && id == super::super::NPC_CALL_FIND_SPAWN_TILE) {
                reached_find = true;
            }
        }
        assert!(reached_find, "the spawn-rate draw passes for some seed");
    }

    #[test]
    fn full_chain_reaches_spawn_an_npc() {
        let _g = crate::npc::ai_118::tests::grid_tiles(100, 200, |_, _| crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() });
        upload_tables();
        let mut done_chain = false;
        for seed in 0..400 {
            let (seen, _) = drive(spawner(), seed, |c, st| {
                let h = default_answer(c, st);
                if c.kind == NPC_CMD_CALL {
                    let id = { c.ints }[0];
                    if id == super::super::NPC_CALL_FIND_SPAWN_TILE {
                        // Far away from the only player, so not on screen.
                        st.spawner.spawn_tile_x = 99;
                        st.spawner.spawn_tile_y = 190;
                        st.spawner.x_range = 1;
                    }
                    return NpcHostResult { bool_value: 1, int_value: 1, ..h };
                }
                h
            });
            if seen.iter().any(|&(k, id)| k == NPC_CMD_CALL && id == super::super::NPC_CALL_SPAWN_AN_NPC) {
                let n = seen.len();
                assert_eq!(seen[n - 4..n - 1].iter().map(|s| s.1).collect::<Vec<_>>(), vec![super::super::NPC_CALL_POST_CHECK_SPAWN_TILE, super::super::NPC_CALL_SET_SPAWN_FLAGS_FOR_TILE, super::super::NPC_CALL_SPAWN_AN_NPC]);
                done_chain = true;
                break;
            }
        }
        assert!(done_chain);
    }

    #[test]
    fn spawn_rate_basics() {
        let mut sp = spawner();
        sp.player = player0();
        let inp = input();
        let mut rng = UnifiedRandom::new(3);
        let (rate, max) = get_spawn_rate(&mut sp, &inp, &mut rng).unwrap();
        // Day surface, nobody nearby: 600 * 0.6 = 360, then maybe the luck roll (luck 0: no change).
        assert_eq!((rate, max), (360, 5));
        sp.zone_dungeon = 1;
        let (rate, _) = get_spawn_rate(&mut sp, &inp, &mut rng).unwrap();
        assert_eq!(rate, 10, "dungeon before Skeletron");
    }

    #[test]
    fn slime_rain_draws_and_spawns_or_not() {
        let _g = crate::npc::ai_118::tests::grid_tiles(100, 200, |_, _| crate::tile_grid::TileRecord { present: 1, ..crate::tile_grid::TileRecord::default() });
        upload_tables();
        let mut spawned = 0;
        for seed in 0..2000 {
            let mut state = NpcAiState { input: input(), spawner: spawner(), ..NpcAiState::default() };
            state.spawner.world.max_world_view_y = 400;
            state.spawner.player = NpcSpawnPlayer { position_y: 800.0, ..player0() };
            let mut rng = UnifiedRandom::new(seed);
            if let Some(c) = slime_rain_spawns(&mut state, &mut rng).unwrap() {
                assert_eq!(({ c.kind }, { c.ints }[5]), (NPC_CMD_SPAWN_NPC, 2));
                assert!([1, -3, -4, -7].contains(&{ c.ints }[2]));
                spawned += 1;
            }
        }
        assert!(spawned > 0);
    }
}
