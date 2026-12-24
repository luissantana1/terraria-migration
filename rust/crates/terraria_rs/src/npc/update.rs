//! ABI 30 (plans/56-npc-module-roadmap.md, N30-001): the update pump. Everything of the NPC tick except `AI()` itself
//! enters native through here: the `UpdateNPC` body, its `UpdateNPC_*` helpers, `StrikeNPC`, `checkDead`,
//! `DoDeathEvents` and the contact damage loops.
//!
//! # Shape
//!
//! The rewriter mode `npc-unit-boundaries` (tools/rewriter/Rewriter.cs) turns each managed entry method `M` into a
//! wrapper that calls `NpcBridge.RunUnit*(this, NpcEntry.X, args.., MCSharp)` (csharp/common/PortDiag/
//! NpcUpdateBridge.cs). The bridge runs the native pump when `NPC_LIVE=1` (or `RUST_LIVE=1`) and
//! `trs_npc_update_route(entry)` admits the entry, else the managed original `MCSharp`. A native failure restores the
//! NPC record and `Main.rand` and runs the managed original (logged once per entry), exactly like `RunAi`.
//!
//! The pump is the AI pump's twin: same [`NpcAiState`] (state version [`NPC_UPDATE_STATE_VERSION`], so an AI state is
//! never resumed here and vice versa), same [`NpcCommand`] kinds 0..=19 plus [`NPC_CMD_CALL`] (20), same native RNG
//! import/export, same context tables. The entry and its arguments are in `state.args` (`kind` = entry id,
//! `ints`/`floats` = arguments, table below); `state.ai_style` is the NPC's `aiStyle`. The entry's return value goes in
//! the DONE command: `ints[0]` (int or bool 0/1) and `floats[0]`.
//!
//! Every unit is a function of (state, host answer, context, rng), like an AI style: `npc/update/uN_<name>.rs` with
//! its own `ADMITTED` and `admits(entry)` (so a unit can admit a finished entry before the whole unit is done), and
//! `advance`. A unit calls managed code it does not own with [`NPC_CMD_CALL`]; the host calls the method by its
//! managed name, so a hooked method goes back through the bridge (native if admitted).
//!
//! # Entries (entry id = unit * 16 + k)
//!
//! | id  | unit | managed method (NPC unless noted)               | args                                   | DONE returns |
//! |-----|------|-------------------------------------------------|----------------------------------------|--------------|
//! | 1   | 0    | pump self-test (no managed method)              | i0 = value to echo                     | i0 = draw    |
//! | 16  | 1    | `UpdateNPC(int i)`                              | i0 = i                                 | -            |
//! | 32  | 2    | `UpdateNPC_BuffFlagsReset()`                    | -                                      | -            |
//! | 33  | 2    | `UpdateNPC_BuffSetFlags(bool lowerBuffTime)`    | i0 = lowerBuffTime                     | -            |
//! | 34  | 2    | `UpdateNPC_SoulDrainDebuff()`                   | -                                      | -            |
//! | 35  | 2    | `UpdateNPC_BuffClearExpiredBuffs()`             | -                                      | -            |
//! | 36  | 2    | `UpdateNPC_BloodMoonTransformations()`          | -                                      | -            |
//! | 37  | 2    | `UpdateNPC_BuffApplyDOTs()`                     | -                                      | -            |
//! | 38  | 2    | `CheckLifeRegen()`                              | -                                      | -            |
//! | 48  | 3    | `UpdateCollision()`                             | -                                      | -            |
//! | 64  | 4    | `Collision_WaterCollision(bool lava)`           | i0 = lava                              | i0 = bool    |
//! | 65  | 4    | `Collision_LavaCollision()`                     | -                                      | i0 = bool    |
//! | 66  | 4    | `CheckDrowning()`                               | -                                      | -            |
//! | 67  | 4    | `TryRemovingWaterPerishableEffects(bool)`       | i0 = isInLava                          | -            |
//! | 80  | 5    | `CheckActive()`                                 | -                                      | -            |
//! | 81  | 5    | `UpdateNPC_UpdateTrails()` (ported, admitted)   | -                                      | -            |
//! | 96  | 6    | `StrikeNPC_Inner(Damage, knockBack, hitDirection, crit, fromNet, owner)` | i0 Damage, i1 hitDirection, i2 crit, i3 fromNet, i4 owner, f0 knockBack | i0 = damage |
//! | 97  | 6    | `checkDead()`                                   | -                                      | -            |
//! | 112 | 7    | `DoDeathEvents(Player closestPlayer)`           | i0 = closestPlayer.whoAmI              | -            |
//! | 113 | 7    | `DoDeathEvents_BeforeLoot(Player closestPlayer)`| i0 = closestPlayer.whoAmI              | -            |
//! | 128 | 8    | `Player.Update_NPCCollision()`                  | see [`NPC_ENTRY_PLAYER_CONTACT`]       | -            |
//! | 129 | 8    | `GetHurtByOtherNPCs(bool[] acceptableNPCIDs)`   | i0 = set: 0 `AllNPCs`, 1 `HurtingBees` | -            |
//!
//! | 144 | 9    | `NPC.SpawnNPC()` (static; the whole spawn tick)  | -                                      | -            |
//! | 160 | 10   | `Spawner.FindSpawnTile(player, out x, out y, out xRange)` | i0 = player.whoAmI           | i0 = bool, i1 = x, i2 = y, i3 = xRange |
//! | 161 | 10   | `Spawner.PostCheckChosenSpawnTile(x, y, tileType, wallType)` | i0..i3                    | i0 = bool    |
//! | 162 | 10   | `Spawner.SetSpawnFlagsForChosenTile(x, y, groundTileY, tileType, wallType)` | i0..i4     | -            |
//! | 163 | 10   | `NPC.SpawnOnPlayer(plr, npcType, ai0..ai3)` (static) | i0 = plr, i1 = npcType, f0..f3     | -            |
//! | 164 | 10   | `NPC.SpawnBoss(x, y, Type, targetPlayerIndex, ai0..ai3)` (static) | i0..i3, f0..f3        | -            |
//! | 165 | 10   | `NPC.SpawnWOF(Vector2 pos)` (static)            | f0 = pos.X, f1 = pos.Y                 | -            |
//! | 166 | 10   | `NPC.SpawnSkeletron(onWho, redHatMode)` (static) | i0 = onWho, i1 = redHatMode           | -            |
//! | 176 | 11   | `Spawner.SpawnAnNPC(x, y, tileType, wallType, xRange, target)` (the select chain: units 11..=14) | i0..i5 | - |
//!
//! Spawn entries (units 9..=14, ABI 31, plans/npc-spawn-brief.md) have no NPC: the record is zero with `who_am_i` = -1,
//! and `state.spawner` ([`NpcSpawner`]) holds the managed `NPC.Spawner`'s fields (a fresh one for the static entries),
//! the packed player (`spawner.player_index`) and the world facts. The host applies the spawner's instance and
//! written-back fields before every command and repacks them (and the player and world facts) after it; the working
//! set (`player_index` .. `sub`) is native only. Kill / HIT_PLAYER / SPAWN_PROJECTILE and NPC CALLs are refused;
//! SPAWN_NPC takes sources 2..=4 only. The context tables are re-packed before a resume when a command invalidated
//! them (so `AnyNPCs` sees an NPC spawned earlier in the same entry). Shared helpers and the kit's services
//! (`165000..`) are in `update/spawn_kit.rs`.
//!
//! Presentation and service ids of unit N: `npc_unit_id(N, n)` = 150000 + N * 1000 + n, n in 0..=999.

use super::*;

pub const NPC_UPDATE_STATE_VERSION: u32 = 2;

// Units (entry >> 4).
pub const NPC_UNIT_SHARED: i32 = 0;
pub const NPC_UNIT_BODY: i32 = 1;
pub const NPC_UNIT_BUFFS: i32 = 2;
pub const NPC_UNIT_COLLISION: i32 = 3;
pub const NPC_UNIT_WATER: i32 = 4;
pub const NPC_UNIT_DESPAWN: i32 = 5;
pub const NPC_UNIT_STRIKE: i32 = 6;
pub const NPC_UNIT_DEATH: i32 = 7;
pub const NPC_UNIT_CONTACT: i32 = 8;
// ABI 31: spawning.
pub const NPC_UNIT_SPAWN_FLOW: i32 = 9;
pub const NPC_UNIT_SPAWN_TILE: i32 = 10;
pub const NPC_UNIT_SELECT_A: i32 = 11;
pub const NPC_UNIT_SELECT_B: i32 = 12;
pub const NPC_UNIT_SELECT_C: i32 = 13;
pub const NPC_UNIT_SELECT_D: i32 = 14;
pub const NPC_UNIT_COUNT: i32 = 15;

// Entries. The C# mirror is `NpcEntry` in NpcUpdateBridge.cs; the rewriter writes those names into the wrappers.
pub const NPC_ENTRY_SELFTEST: i32 = 1;
pub const NPC_ENTRY_UPDATE_NPC: i32 = 16;
pub const NPC_ENTRY_BUFF_FLAGS_RESET: i32 = 32;
pub const NPC_ENTRY_BUFF_SET_FLAGS: i32 = 33;
pub const NPC_ENTRY_SOUL_DRAIN: i32 = 34;
pub const NPC_ENTRY_BUFF_CLEAR_EXPIRED: i32 = 35;
pub const NPC_ENTRY_BLOOD_MOON: i32 = 36;
pub const NPC_ENTRY_BUFF_APPLY_DOTS: i32 = 37;
pub const NPC_ENTRY_CHECK_LIFE_REGEN: i32 = 38;
pub const NPC_ENTRY_UPDATE_COLLISION: i32 = 48;
pub const NPC_ENTRY_WATER_COLLISION: i32 = 64;
pub const NPC_ENTRY_LAVA_COLLISION: i32 = 65;
pub const NPC_ENTRY_CHECK_DROWNING: i32 = 66;
pub const NPC_ENTRY_REMOVE_WATER_PERISHABLE: i32 = 67;
pub const NPC_ENTRY_CHECK_ACTIVE: i32 = 80;
pub const NPC_ENTRY_UPDATE_TRAILS: i32 = 81;
pub const NPC_ENTRY_STRIKE: i32 = 96;
pub const NPC_ENTRY_CHECK_DEAD: i32 = 97;
pub const NPC_ENTRY_DO_DEATH_EVENTS: i32 = 112;
pub const NPC_ENTRY_DEATH_EVENTS_BEFORE_LOOT: i32 = 113;
/// `Player.Update_NPCCollision()`. No NPC record (the record is all zero, `who_am_i` = -1; the host applies nothing).
/// Args: i0 = player whoAmI; i1 = bits (0 creativeGodMode, 1 immune, 2 turtleThorns, 3 resistCold, 4 longInvince,
/// 5 cactusThorns); i2 = dash; i3 = eocHit; i4 = eocDash; i5 = shieldParryTimeLeft; i6 = direction;
/// i7 = bit k set when `hurtCooldowns[k] == 0` (k < 32); f0 = thorns; f1 = luck. The player's position and size are
/// in the player table. Anything else (npcTypeNoAggro, banner buffs, Hurt with dodgeable, AddBuff, the immunity
/// after a hit) is a service of unit 8.
pub const NPC_ENTRY_PLAYER_CONTACT: i32 = 128;
pub const NPC_ENTRY_HURT_BY_OTHER_NPCS: i32 = 129;
// ABI 31: spawning (no NPC record; see the module comment).
pub const NPC_ENTRY_SPAWN_NPC: i32 = 144;
/// Spawn pump self-test (no managed method; never routed): checks the spawner round trip through the host.
pub const NPC_ENTRY_SPAWN_SELFTEST: i32 = 145;
pub const NPC_ENTRY_FIND_SPAWN_TILE: i32 = 160;
pub const NPC_ENTRY_POST_CHECK_SPAWN_TILE: i32 = 161;
pub const NPC_ENTRY_SET_SPAWN_FLAGS_FOR_TILE: i32 = 162;
pub const NPC_ENTRY_SPAWN_ON_PLAYER: i32 = 163;
pub const NPC_ENTRY_SPAWN_BOSS: i32 = 164;
pub const NPC_ENTRY_SPAWN_WOF: i32 = 165;
pub const NPC_ENTRY_SPAWN_SKELETRON: i32 = 166;
pub const NPC_ENTRY_SPAWN_AN_NPC: i32 = 176;

/// Whether an entry belongs to a spawn unit (no NPC record; `state.spawner` in use).
pub const fn is_spawn_entry(entry: i32) -> bool {
    entry >= NPC_UNIT_SPAWN_FLOW * 16 && entry < NPC_UNIT_COUNT * 16
}

// CALL ids (NPC_CMD_CALL, i0). Numbered once here; the C# mirror is `NpcCall` in NpcUpdateBridge.cs. Each calls the
// managed method of the same name on the pumped NPC (hooked ones through their wrapper).
pub const NPC_CALL_AI: i32 = 0;
pub const NPC_CALL_BUFF_FLAGS_RESET: i32 = 1;
pub const NPC_CALL_BUFF_SET_FLAGS: i32 = 2; // i1 = lowerBuffTime
pub const NPC_CALL_SOUL_DRAIN: i32 = 3;
pub const NPC_CALL_BUFF_CLEAR_EXPIRED: i32 = 4;
pub const NPC_CALL_BUFF_APPLY_DOTS: i32 = 5;
pub const NPC_CALL_BUFF_APPLY_VFX: i32 = 6; // presentation, stays managed
pub const NPC_CALL_BLOOD_MOON: i32 = 7;
pub const NPC_CALL_CHECK_LIFE_REGEN: i32 = 8;
pub const NPC_CALL_UPDATE_COLLISION: i32 = 9;
pub const NPC_CALL_WATER_COLLISION: i32 = 10; // i1 = lava; bool_value / int_value = result
pub const NPC_CALL_LAVA_COLLISION: i32 = 11; // bool_value / int_value = result
pub const NPC_CALL_CHECK_DROWNING: i32 = 12;
pub const NPC_CALL_REMOVE_WATER_PERISHABLE: i32 = 13; // i1 = isInLava
pub const NPC_CALL_CHECK_ACTIVE: i32 = 14;
pub const NPC_CALL_UPDATE_TRAILS: i32 = 15;
pub const NPC_CALL_CHECK_DEAD: i32 = 16;
pub const NPC_CALL_HURT_BY_OTHER_NPCS: i32 = 17; // i1 = set: 0 AllNPCs, 1 HurtingBees
pub const NPC_CALL_UPDATE_NETWORK_CODE: i32 = 18; // i1 = slot (netcode stays managed)
pub const NPC_CALL_FIND_FRAME: i32 = 19; // presentation
pub const NPC_CALL_UPDATE_ALT_TEXTURE: i32 = 20;
pub const NPC_CALL_CAST_LIGHTS: i32 = 21; // presentation
pub const NPC_CALL_TELEPORT_VISUALS: i32 = 22; // presentation
pub const NPC_CALL_CRITTER_SOUNDS: i32 = 23; // presentation
pub const NPC_CALL_IDLE_SOUNDS: i32 = 24; // presentation
pub const NPC_CALL_TRY_PORTAL_JUMPING: i32 = 25;
pub const NPC_CALL_CHECK_DIALOGUE: i32 = 26; // presentation
pub const NPC_CALL_SYNC_UNIQUE_TOWN_DATA: i32 = 27; // i1 = slot (TrySyncingUniqueTownNPCData, netcode)
pub const NPC_CALL_HIT_EFFECT: i32 = 28; // i1 = hitDirection, i2/i3 = low/high 32 bits of the f64 dmg (presentation)
pub const NPC_CALL_NPC_LOOT: i32 = 29; // item drops stay managed (drop database)
pub const NPC_CALL_CATCHABLE_IMMUNITY: i32 = 30; // SubAI_HandleTemporaryCatchableNPCPlayerInvulnerability (private counter)
pub const NPC_CALL_DO_DEATH_EVENTS: i32 = 31; // i1 = closest player
pub const NPC_CALL_DEATH_EVENTS_BEFORE_LOOT: i32 = 32; // i1 = closest player
pub const NPC_CALL_UPDATE_GRAVITY: i32 = 33; // float_value = maxFallSpeed (UpdateNPC_UpdateGravity, sets NPC.gravity)
pub const NPC_CALL_SWITCH_TILES: i32 = 34; // bool: Collision.SwitchTiles(npc, position, width, height, oldPosition, 2)
pub const NPC_CALL_IS_TILE_LOADED: i32 = 35; // i1 = x, i2 = y; bool: WorldGen.IsTileLoaded(x, y)
pub const NPC_CALL_SELFTEST_NOP: i32 = 63; // int_value = i1 + 1, no managed call (plumbing self-test)
// ABI 31: spawn CALLs (Spawner methods on the pumped spawner, NPC statics). The host applies the spawner first and
// repacks it after, so a hooked method comes back native when its unit is admitted.
pub const NPC_CALL_FIND_SPAWN_TILE: i32 = 64; // i1 = player; bool_value / int_value; also writes spawner.spawn_tile_x/y and x_range
pub const NPC_CALL_POST_CHECK_SPAWN_TILE: i32 = 65; // i1..i4 = x, y, tileType, wallType; bool_value / int_value
pub const NPC_CALL_SET_SPAWN_FLAGS_FOR_TILE: i32 = 66; // i1..i5 = x, y, groundTileY, tileType, wallType
pub const NPC_CALL_SPAWN_AN_NPC: i32 = 67; // i1..i6 = x, y, tileType, wallType, xRange, target
pub const NPC_CALL_SPAWN_BOSS: i32 = 68; // i1..i4 = x, y, Type, targetPlayerIndex; f0..f3 = ai0..ai3
pub const NPC_CALL_SPAWN_SKELETRON: i32 = 69; // i1 = onWho, i2 = redHatMode

/// Split an `f64` into the (low, high) 32-bit halves NPC_CALL_HIT_EFFECT carries.
pub fn f64_to_ints(v: f64) -> (i32, i32) {
    let bits = v.to_bits();
    (bits as u32 as i32, (bits >> 32) as u32 as i32)
}

/// A DONE command carrying an entry's return value.
pub fn done_with(int_value: i32, float_value: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_DONE);
    c.ints[0] = int_value;
    c.floats[0] = float_value;
    c
}

/// A CALL command; the caller sets `phase`/`waiting` and any further args.
pub fn call(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_CALL);
    c.ints[0] = id;
    c
}

pub(crate) mod nested;
mod u1_body;
mod u2_buffs;
mod u3_collision;
mod u4_water;
mod u5_despawn;
mod u6_strike;
mod u7_death;
mod u8_contact;
// ABI 31: spawning. The kit is shared (helpers, tables, kit services); u11..=u14 are the four segments of one select
// chain (entry 176), admitted only together.
pub mod spawn_kit;
mod u9_spawn_flow;
mod u10_spawn_tile;
mod u11_select_a;
mod u12_select_b;
mod u13_select_c;
mod u14_select_d;

/// Whether the native pump runs an entry in production: the unit module's own `admits` (so parallel ports never edit
/// a shared list). The self-test entry is never routed.
pub fn npc_update_admitted(entry: i32) -> bool {
    if !(0..NPC_UNIT_COUNT * 16).contains(&entry) {
        return false;
    }
    match entry >> 4 {
        NPC_UNIT_BODY => u1_body::admits(entry),
        NPC_UNIT_BUFFS => u2_buffs::admits(entry),
        NPC_UNIT_COLLISION => u3_collision::admits(entry),
        NPC_UNIT_WATER => u4_water::admits(entry),
        NPC_UNIT_DESPAWN => u5_despawn::admits(entry),
        NPC_UNIT_STRIKE => u6_strike::admits(entry),
        NPC_UNIT_DEATH => u7_death::admits(entry),
        NPC_UNIT_CONTACT => u8_contact::admits(entry),
        NPC_UNIT_SPAWN_FLOW => u9_spawn_flow::admits(entry),
        NPC_UNIT_SPAWN_TILE => u10_spawn_tile::admits(entry),
        // The select chain is one managed method split in four segments: native only when every segment is ported.
        NPC_UNIT_SELECT_A => u11_select_a::admits(entry) && u12_select_b::ADMITTED && u13_select_c::ADMITTED && u14_select_d::ADMITTED,
        _ => false,
    }
}

#[no_mangle]
pub extern "C" fn trs_npc_update_route(entry: i32) -> i32 {
    npc_update_admitted(entry) as i32
}

fn dispatch(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let entry = state.args.kind as i32;
    if entry == NPC_ENTRY_SELFTEST {
        return selftest_advance(state, host, rng);
    }
    if entry == NPC_ENTRY_SPAWN_SELFTEST {
        return spawn_selftest_advance(state, host, rng);
    }
    match entry >> 4 {
        NPC_UNIT_BODY => u1_body::advance(state, host, ctx, rng),
        NPC_UNIT_BUFFS => u2_buffs::advance(state, host, ctx, rng),
        NPC_UNIT_COLLISION => u3_collision::advance(state, host, ctx, rng),
        NPC_UNIT_WATER => u4_water::advance(state, host, ctx, rng),
        NPC_UNIT_DESPAWN => u5_despawn::advance(state, host, ctx, rng),
        NPC_UNIT_STRIKE => u6_strike::advance(state, host, ctx, rng),
        NPC_UNIT_DEATH => u7_death::advance(state, host, ctx, rng),
        NPC_UNIT_CONTACT => u8_contact::advance(state, host, ctx, rng),
        NPC_UNIT_SPAWN_FLOW => u9_spawn_flow::advance(state, host, ctx, rng),
        NPC_UNIT_SPAWN_TILE => u10_spawn_tile::advance(state, host, ctx, rng),
        NPC_UNIT_SELECT_A => select_chain(state, host, ctx, rng),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

/// The select chain (`Spawner.SpawnAnNPC`, entry 176): one if/else-if chain split in four segments by pristine line
/// (u11 1284-2635, u12 2636-3622, u13 3623-4174, u14 4175-5250). `state.phase` picks the segment: 0..=999 u11,
/// 1000..=1999 u12, 2000..=2999 u13, 3000..=3999 u14. A segment whose branches all fail to match moves on by setting
/// `state.phase` to the next segment's base and returning [`spawn_kit::SEGMENT_NEXT`] (never sent to the host);
/// the last segment ends the chain with DONE.
fn select_chain(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let mut host = host;
    // The spawn pool (platform step 0b, `npc::hooks`): a registered entry that wins the roll spawns instead of the chain.
    if state.phase == 0 && host.is_none() && !super::hooks::NPC_SPAWN_POOL.is_empty() {
        if let Some(t) = super::hooks::choose_spawn(state, ctx, rng)? {
            let (x, y) = ({ state.args.ints }[0], { state.args.ints }[1]);
            let c = spawn_kit::spawn_at_tile(state, rng, x, y, t)?;
            state.phase = super::hooks::SPAWN_POOL_PHASE;
            state.waiting = NPC_CMD_SERVICE;
            return Ok(c);
        }
    }
    if state.phase == super::hooks::SPAWN_POOL_PHASE {
        let h = host.ok_or(NPC_ERR_BAD_HOST)?;
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
        state.phase = 999;
        state.waiting = NPC_CMD_DONE;
        return Ok(done_with(0, 0.0));
    }
    for _ in 0..8 {
        let command = match state.phase {
            0..=999 => u11_select_a::advance(state, host, ctx, rng)?,
            1000..=1999 => u12_select_b::advance(state, host, ctx, rng)?,
            2000..=2999 => u13_select_c::advance(state, host, ctx, rng)?,
            3000..=3999 => u14_select_d::advance(state, host, ctx, rng)?,
            _ => return Err(NPC_ERR_BAD_STATE),
        };
        if command.kind != spawn_kit::SEGMENT_NEXT {
            return Ok(command);
        }
        // A segment entered from the previous one starts fresh (no host answer is meant for it).
        host = None;
    }
    Err(NPC_ERR_BAD_STATE)
}

/// Update pump self-test: draw `Next(100)` natively, ask the host to echo it (SERVICE 0), then make the no-op CALL
/// with the draw (the host answers draw + 1), then finish with the draw in DONE ints[0] and the CALL answer in
/// `localAI[1]`.
fn selftest_advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let draw = rng.next_max(100).map_err(|_| NPC_ERR_RNG)?;
            state.scratch[0] = draw;
            state.phase = 1;
            state.waiting = NPC_CMD_SERVICE;
            let mut c = NpcCommand::new(NPC_CMD_SERVICE);
            c.ints[0] = NPC_SERVICE_SELFTEST_ECHO;
            c.ints[1] = draw;
            Ok(c)
        }
        (1, Some(h)) => {
            if h.status != 0 || h.int_value != state.scratch[0] {
                return Err(NPC_ERR_BAD_HOST);
            }
            state.phase = 2;
            state.waiting = NPC_CMD_CALL;
            let mut c = call(NPC_CALL_SELFTEST_NOP);
            c.ints[1] = state.scratch[0];
            Ok(c)
        }
        (2, Some(h)) => {
            if h.status != 0 || h.int_value != state.scratch[0] + 1 {
                return Err(NPC_ERR_BAD_HOST);
            }
            state.record.local_ai[1] = h.int_value as f32;
            state.phase = 3;
            state.waiting = NPC_CMD_DONE;
            Ok(done_with(state.scratch[0], 0.0))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// One step of an update entry (the walk in npc/update_all.rs drives entry 16 through this).
pub(crate) fn advance_entry(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    advance_update(state, host, ctx)
}

/// Spawn pump self-test (entry 145, args i0 = a player index): draw `Next(100)` natively, write `default_target` = 77
/// (an instance field the host applies to its managed Spawner and packs back), select the player and yield the kit's
/// select-player service; then DONE with i0 = the draw, i1 = the packed player's index, i2 = the default target seen
/// after the round trip, i3 = `world.s_width`.
fn spawn_selftest_advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            state.scratch[0] = rng.next_max(100).map_err(|_| NPC_ERR_RNG)?;
            state.spawner.default_target = 77;
            state.spawner.player_index = state.args.ints[0];
            state.phase = 1;
            state.waiting = NPC_CMD_SERVICE;
            Ok(spawn_kit::kit_service(spawn_kit::KIT_S_SELECT_PLAYER))
        }
        (1, Some(h)) => {
            if h.status != 0 {
                return Err(NPC_ERR_BAD_HOST);
            }
            state.phase = 2;
            state.waiting = NPC_CMD_DONE;
            let mut c = done_with(state.scratch[0], 0.0);
            c.ints[1] = state.spawner.player.index;
            c.ints[2] = state.spawner.default_target;
            c.ints[3] = state.spawner.world.s_width;
            Ok(c)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn advance_update(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    if state.version != NPC_UPDATE_STATE_VERSION {
        return Err(NPC_ERR_BAD_STATE);
    }
    if state.steps >= NPC_AI_MAX_STEPS {
        return Err(NPC_ERR_BAD_STATE);
    }
    state.steps += 1;
    let mut rng = state.rng.to_rng()?;
    let mut result = dispatch(state, host, ctx, &mut rng);
    // Step 1d: a presentation command becomes an effect and the entry goes on at once (sim::defer_presentation).
    let blank = NpcHostResult::default();
    while let Ok(c) = &result {
        if !crate::sim::defer_npc_presentation(state.record.who_am_i, c, &state.record) {
            break;
        }
        if state.steps >= NPC_AI_MAX_STEPS {
            return Err(NPC_ERR_BAD_STATE);
        }
        state.steps += 1;
        result = dispatch(state, Some(&blank), ctx, &mut rng);
    }
    state.rng = NpcRng::from_rng(&rng);
    result
}

/// Start one update entry. `args.kind` is the entry id (the self-test entry included; routing is the host's job).
/// Writes the state (with the advanced RNG) and the first command; returns 0 or an `NPC_ERR_*` code.
#[no_mangle]
pub extern "C" fn trs_npc_update_start(
    args: *const NpcCommand,
    record: *const NpcRecord,
    input: *const NpcAiInput,
    rng: *const NpcRng,
    players: *const NpcPlayer,
    player_count: i32,
    npcs: *const NpcPeer,
    npc_count: i32,
    state_out: *mut NpcAiState,
    command_out: *mut NpcCommand,
) -> i32 {
    if args.is_null() || record.is_null() || input.is_null() || rng.is_null() || state_out.is_null() || command_out.is_null() {
        return NPC_ERR_BAD_ARGUMENT;
    }
    let Some((ps, ns)) = (unsafe { tables(players, player_count, npcs, npc_count) }) else {
        return NPC_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let record = unsafe { std::ptr::read_unaligned(record) };
        let mut state = NpcAiState {
            version: NPC_UPDATE_STATE_VERSION,
            ai_style: record.ai_style,
            rng: unsafe { std::ptr::read_unaligned(rng) },
            input: unsafe { std::ptr::read_unaligned(input) },
            record,
            args: unsafe { std::ptr::read_unaligned(args) },
            ..NpcAiState::default()
        };
        let input = state.input;
        let ctx = NpcContext { input: &input, players: ps, npcs: ns };
        match advance_update(&mut state, None, &ctx) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, state);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// ABI 31: start one spawn entry (units 9..=14). Like `trs_npc_update_start` with no NPC (the record is zero with
/// `who_am_i` = -1) and the host's packed spawner. Resume with `trs_npc_update_resume`; before each resume the host
/// writes its repacked spawner (instance fields, player and world facts; it keeps the working set) into the state.
#[no_mangle]
pub extern "C" fn trs_npc_spawn_start(
    args: *const NpcCommand,
    spawner: *const NpcSpawner,
    input: *const NpcAiInput,
    rng: *const NpcRng,
    players: *const NpcPlayer,
    player_count: i32,
    npcs: *const NpcPeer,
    npc_count: i32,
    state_out: *mut NpcAiState,
    command_out: *mut NpcCommand,
) -> i32 {
    if args.is_null() || spawner.is_null() || input.is_null() || rng.is_null() || state_out.is_null() || command_out.is_null() {
        return NPC_ERR_BAD_ARGUMENT;
    }
    let Some((ps, ns)) = (unsafe { tables(players, player_count, npcs, npc_count) }) else {
        return NPC_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let args = unsafe { std::ptr::read_unaligned(args) };
        if !is_spawn_entry(args.kind as i32) {
            return NPC_ERR_BAD_ARGUMENT;
        }
        let mut state = NpcAiState {
            version: NPC_UPDATE_STATE_VERSION,
            ai_style: -1,
            rng: unsafe { std::ptr::read_unaligned(rng) },
            input: unsafe { std::ptr::read_unaligned(input) },
            record: NpcRecord { who_am_i: -1, ..NpcRecord::default() },
            args,
            spawner: unsafe { std::ptr::read_unaligned(spawner) },
            ..NpcAiState::default()
        };
        let input = state.input;
        let ctx = NpcContext { input: &input, players: ps, npcs: ns };
        match advance_update(&mut state, None, &ctx) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, state);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

/// ABI 31: the sizes of the spawner and of the one-call walk state (checked by the host with the other layouts).
#[no_mangle]
pub extern "C" fn trs_npc_spawn_layout(spawner_size: *mut i32, spawn_player_size: *mut i32, spawn_world_size: *mut i32, walk_state_size: *mut i32) -> i32 {
    if spawner_size.is_null() || spawn_player_size.is_null() || spawn_world_size.is_null() || walk_state_size.is_null() {
        return NPC_ERR_BAD_ARGUMENT;
    }
    unsafe {
        *spawner_size = std::mem::size_of::<NpcSpawner>() as i32;
        *spawn_player_size = std::mem::size_of::<NpcSpawnPlayer>() as i32;
        *spawn_world_size = std::mem::size_of::<NpcSpawnWorld>() as i32;
        *walk_state_size = std::mem::size_of::<super::update_all::NpcUpdateAllState>() as i32;
    }
    0
}

/// Resume an update entry after the host ran the pending command (same contract as `trs_npc_ai_resume`).
#[no_mangle]
pub extern "C" fn trs_npc_update_resume(
    state: *const NpcAiState,
    host: *const NpcHostResult,
    players: *const NpcPlayer,
    player_count: i32,
    npcs: *const NpcPeer,
    npc_count: i32,
    state_out: *mut NpcAiState,
    command_out: *mut NpcCommand,
) -> i32 {
    if state.is_null() || host.is_null() || state_out.is_null() || command_out.is_null() {
        return NPC_ERR_BAD_ARGUMENT;
    }
    let Some((ps, ns)) = (unsafe { tables(players, player_count, npcs, npc_count) }) else {
        return NPC_ERR_BAD_ARGUMENT;
    };
    guarded(move || {
        let mut state = unsafe { std::ptr::read_unaligned(state) };
        let host = unsafe { std::ptr::read_unaligned(host) };
        if state.waiting == NPC_CMD_DONE {
            return NPC_ERR_BAD_STATE;
        }
        state.rng = host.rng;
        if host.record_changed != 0 {
            state.record = host.record;
        }
        let input = state.input;
        let ctx = NpcContext { input: &input, players: ps, npcs: ns };
        match advance_update(&mut state, Some(&host), &ctx) {
            Ok(command) => {
                unsafe {
                    std::ptr::write_unaligned(state_out, state);
                    std::ptr::write_unaligned(command_out, command);
                }
                0
            }
            Err(e) => e,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables_empty() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        (vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS])
    }

    pub(super) fn run_entry(entry: i32, args: NpcCommand, record: NpcRecord, input: NpcAiInput) -> (i32, NpcAiState, NpcCommand) {
        let (ps, ns) = tables_empty();
        let rng = NpcRng::default();
        let mut state = NpcAiState::default();
        let mut command = NpcCommand::default();
        let args = NpcCommand { kind: entry as u16, ..args };
        let status = trs_npc_update_start(&args, &record, &input, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut command);
        (status, state, command)
    }

    /// A pool entry in the pool only for tile type 7777 (no other test spawns on it).
    fn pool_chance(state: &NpcAiState, _: &NpcContext) -> f32 {
        if { state.args.ints }[2] == 7777 { 1.0e9 } else { 0.0 }
    }

    #[test]
    fn the_spawn_pool_spawns_its_pick_instead_of_the_chain() {
        super::super::hooks::register_npc_spawn(super::super::hooks::NpcSpawnEntry { npc_type: 7002, chance: pool_chance });
        let mut args = NpcCommand::default();
        args.ints[0] = 10;
        args.ints[1] = 20;
        args.ints[2] = 7777;
        let (status, state, c) = run_entry(NPC_ENTRY_SPAWN_AN_NPC, args, NpcRecord::default(), NpcAiInput::default());
        assert_eq!(status, 0);
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, spawn_kit::KIT_S_SPAWN_NATURAL));
        assert_eq!(&{ c.ints }[1..4], &[10 * 16 + 8, 20 * 16, 7002]);
        let (ps, ns) = tables_empty();
        let host = NpcHostResult { rng: state.rng, record: state.record, ..NpcHostResult::default() };
        let (mut out, mut c) = (NpcAiState::default(), NpcCommand::default());
        assert_eq!(trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut out, &mut c), 0);
        assert_eq!({ c.kind }, NPC_CMD_DONE);
    }

    #[test]
    fn route_admits_only_finished_entries() {
        for entry in -1..200 {
            assert_eq!(trs_npc_update_route(entry), npc_update_admitted(entry) as i32);
        }
        assert!(!npc_update_admitted(NPC_ENTRY_SELFTEST), "the self-test is never routed");
        assert!(npc_update_admitted(NPC_ENTRY_UPDATE_TRAILS), "trails are ported (N30-006)");
    }

    #[test]
    fn unported_entries_fail_cleanly_and_short_tables_are_refused() {
        for entry in [NPC_ENTRY_UPDATE_NPC, NPC_ENTRY_STRIKE, NPC_ENTRY_PLAYER_CONTACT, 200, -5] {
            if npc_update_admitted(entry) {
                continue;
            }
            let (status, _, _) = run_entry(entry, NpcCommand::default(), NpcRecord::default(), NpcAiInput::default());
            assert_eq!(status, NPC_ERR_NOT_ADMITTED, "entry {entry}");
        }
        let (ps, ns) = tables_empty();
        let (rng, record, input) = (NpcRng::default(), NpcRecord::default(), NpcAiInput::default());
        let args = NpcCommand { kind: NPC_ENTRY_SELFTEST as u16, ..NpcCommand::default() };
        let (mut state, mut command) = (NpcAiState::default(), NpcCommand::default());
        assert_eq!(trs_npc_update_start(&args, &record, &input, &rng, ps.as_ptr(), 254, ns.as_ptr(), 200, &mut state, &mut command), NPC_ERR_BAD_ARGUMENT);
    }

    #[test]
    fn selftest_round_trips_rng_service_and_call() {
        let (ps, ns) = tables_empty();
        let mut managed = UnifiedRandom::new(7);
        let start = NpcRng::from_rng(&managed);
        let args = NpcCommand { kind: NPC_ENTRY_SELFTEST as u16, ..NpcCommand::default() };
        let (record, input) = (NpcRecord::default(), NpcAiInput::default());
        let (mut state, mut command) = (NpcAiState::default(), NpcCommand::default());
        assert_eq!(trs_npc_update_start(&args, &record, &input, &start, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut command), 0);
        let draw = managed.next_max(100).unwrap();
        assert_eq!(({ command.kind }, { command.ints }[1]), (NPC_CMD_SERVICE, draw));
        let host = NpcHostResult { int_value: draw, rng: state.rng, ..NpcHostResult::default() };
        let mut next = NpcAiState::default();
        assert_eq!(trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut command), 0);
        assert_eq!(({ command.kind }, { command.ints }[0], { command.ints }[1]), (NPC_CMD_CALL, NPC_CALL_SELFTEST_NOP, draw));
        let host = NpcHostResult { int_value: draw + 1, rng: next.rng, ..NpcHostResult::default() };
        let mut done = NpcAiState::default();
        assert_eq!(trs_npc_update_resume(&next, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut done, &mut command), 0);
        assert_eq!(({ command.kind }, { command.ints }[0]), (NPC_CMD_DONE, draw));
        assert_eq!({ done.record.local_ai }[1], (draw + 1) as f32);
        // An AI-pump state is never resumed here.
        let ai_state = NpcAiState { version: NPC_AI_STATE_VERSION, waiting: NPC_CMD_SERVICE, ..done };
        assert_eq!(trs_npc_update_resume(&ai_state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut command), NPC_ERR_BAD_STATE);
    }

    #[test]
    fn spawn_entries_start_with_a_spawner_and_stubs_fail_cleanly() {
        let (ps, ns) = tables_empty();
        let (rng, input) = (NpcRng::default(), NpcAiInput::default());
        let mut sp = NpcSpawner { player_index: -1, ..NpcSpawner::default() };
        sp.world.s_width = 1920;
        let (mut state, mut command) = (NpcAiState::default(), NpcCommand::default());
        // Not a spawn entry: refused.
        let args = NpcCommand { kind: NPC_ENTRY_UPDATE_NPC as u16, ..NpcCommand::default() };
        assert_eq!(trs_npc_spawn_start(&args, &sp, &input, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut command), NPC_ERR_BAD_ARGUMENT);
        // Unported spawn entries fail with NOT_ADMITTED (the host runs managed).
        for entry in [NPC_ENTRY_SPAWN_NPC, NPC_ENTRY_FIND_SPAWN_TILE, NPC_ENTRY_SPAWN_BOSS, NPC_ENTRY_SPAWN_AN_NPC] {
            assert!(is_spawn_entry(entry));
            if npc_update_admitted(entry) {
                continue;
            }
            let args = NpcCommand { kind: entry as u16, ..NpcCommand::default() };
            assert_eq!(trs_npc_spawn_start(&args, &sp, &input, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut command), NPC_ERR_NOT_ADMITTED, "entry {entry}");
        }
        assert!(!npc_update_admitted(NPC_ENTRY_SPAWN_SELFTEST));
        // The self-test: start, then resume with the spawner as the host repacked it.
        let mut args = NpcCommand { kind: NPC_ENTRY_SPAWN_SELFTEST as u16, ..NpcCommand::default() };
        args.ints[0] = 0;
        assert_eq!(trs_npc_spawn_start(&args, &sp, &input, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut state, &mut command), 0);
        assert_eq!(({ command.kind }, { command.ints }[0], { state.spawner.player_index }, { state.record.who_am_i }), (NPC_CMD_SERVICE, spawn_kit::KIT_S_SELECT_PLAYER, 0, -1));
        state.spawner.player.index = 0;
        let host = NpcHostResult { rng: state.rng, ..NpcHostResult::default() };
        let mut next = NpcAiState::default();
        assert_eq!(trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut command), 0);
        assert_eq!(({ command.kind }, { command.ints }[1], { command.ints }[2], { command.ints }[3]), (NPC_CMD_DONE, 0, 77, 1920));
        let mut sizes = [0i32; 4];
        let [a, b, c, d] = &mut sizes;
        assert_eq!(trs_npc_spawn_layout(a, b, c, d), 0);
        assert_eq!(sizes, [441, 64, 156, std::mem::size_of::<super::super::update_all::NpcUpdateAllState>() as i32]);
    }

    #[test]
    fn f64_halves_round_trip() {
        let (lo, hi) = f64_to_ints(123.5);
        assert_eq!(f64::from_bits((lo as u32 as u64) | ((hi as u32 as u64) << 32)), 123.5);
    }
}
