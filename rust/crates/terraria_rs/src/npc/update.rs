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
pub const NPC_UNIT_COUNT: i32 = 9;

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

mod u1_body;
mod u2_buffs;
mod u3_collision;
mod u4_water;
mod u5_despawn;
mod u6_strike;
mod u7_death;
mod u8_contact;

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
    match entry >> 4 {
        NPC_UNIT_BODY => u1_body::advance(state, host, ctx, rng),
        NPC_UNIT_BUFFS => u2_buffs::advance(state, host, ctx, rng),
        NPC_UNIT_COLLISION => u3_collision::advance(state, host, ctx, rng),
        NPC_UNIT_WATER => u4_water::advance(state, host, ctx, rng),
        NPC_UNIT_DESPAWN => u5_despawn::advance(state, host, ctx, rng),
        NPC_UNIT_STRIKE => u6_strike::advance(state, host, ctx, rng),
        NPC_UNIT_DEATH => u7_death::advance(state, host, ctx, rng),
        NPC_UNIT_CONTACT => u8_contact::advance(state, host, ctx, rng),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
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

fn advance_update(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    if state.version != NPC_UPDATE_STATE_VERSION {
        return Err(NPC_ERR_BAD_STATE);
    }
    if state.steps >= NPC_AI_MAX_STEPS {
        return Err(NPC_ERR_BAD_STATE);
    }
    state.steps += 1;
    let mut rng = state.rng.to_rng()?;
    let result = dispatch(state, host, ctx, &mut rng);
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
    fn f64_halves_round_trip() {
        let (lo, hi) = f64_to_ints(123.5);
        assert_eq!(f64::from_bits((lo as u32 as u64) | ((hi as u32 as u64) << 32)), 123.5);
    }
}
