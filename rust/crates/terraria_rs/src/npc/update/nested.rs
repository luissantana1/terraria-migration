//! Step 11f (plans/73): the CALLs of the one-call walk that need nothing from the host are answered here.
//!
//! The `UpdateNPC` body asks the host for about 25 CALLs a tick. Each one costs the host a copy of the record and of
//! `Main.rand` in both directions, and the entries of the other units come straight back to Rust with a pump of their
//! own. [`answer`] runs such an entry on a copy of the record and of the stream:
//!
//! * the entry finishes without asking for anything: its record, stream and return value are what the round trip gives;
//! * the entry asks for something only the host has (a service, a strike, a sound, dust, a net message): the copy is
//!   thrown away and the CALL goes to the host as before, which starts the entry again from the same record and stream.
//!   Nothing of the copy is visible, so an entry may only be tried here if it touches nothing but its record and stream.
//!
//! The effect methods the host keeps (lights, sounds, buff effects) are skipped when their first tests would return.
//!
//! `TRS_NPC_NESTED=0` sends every CALL to the host again, for comparisons.

use super::*;
use crate::npc_hit::coverage::is_gold_critter;
use crate::npc_vfx::has_idle_sound;

/// Steps of one nested entry (the longest, UpdateCollision, needs three).
const MAX_NESTED_STEPS: usize = 64;

pub(crate) fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("TRS_NPC_NESTED").map_or(true, |v| v != "0"))
}

/// The update entry a CALL runs, for the entries that may be tried here.
fn entry_of(call: i32) -> Option<i32> {
    Some(match call {
        NPC_CALL_BUFF_FLAGS_RESET => NPC_ENTRY_BUFF_FLAGS_RESET,
        NPC_CALL_BUFF_SET_FLAGS => NPC_ENTRY_BUFF_SET_FLAGS,
        NPC_CALL_SOUL_DRAIN => NPC_ENTRY_SOUL_DRAIN,
        NPC_CALL_BUFF_CLEAR_EXPIRED => NPC_ENTRY_BUFF_CLEAR_EXPIRED,
        NPC_CALL_BUFF_APPLY_DOTS => NPC_ENTRY_BUFF_APPLY_DOTS,
        NPC_CALL_BLOOD_MOON => NPC_ENTRY_BLOOD_MOON,
        NPC_CALL_CHECK_LIFE_REGEN => NPC_ENTRY_CHECK_LIFE_REGEN,
        NPC_CALL_UPDATE_COLLISION => NPC_ENTRY_UPDATE_COLLISION,
        NPC_CALL_WATER_COLLISION => NPC_ENTRY_WATER_COLLISION,
        NPC_CALL_LAVA_COLLISION => NPC_ENTRY_LAVA_COLLISION,
        NPC_CALL_CHECK_DROWNING => NPC_ENTRY_CHECK_DROWNING,
        NPC_CALL_REMOVE_WATER_PERISHABLE => NPC_ENTRY_REMOVE_WATER_PERISHABLE,
        NPC_CALL_UPDATE_TRAILS => NPC_ENTRY_UPDATE_TRAILS,
        _ => return None,
    })
}

/// Whether the method behind `call` returns at its first tests, with no effect and no draw.
fn does_nothing(call: i32, r: &NpcRecord, input: &NpcAiInput) -> bool {
    let ty = r.npc_type;
    match call {
        NPC_CALL_UPDATE_ALT_TEXTURE => r.town_npc == 0,
        NPC_CALL_CAST_LIGHTS => !(ty >= 0 && is_gold_critter(ty)) && !matches!(ty, 44 | 160 | 209 | 254..=261 | 634 | 635),
        NPC_CALL_CRITTER_SOUNDS => {
            !matches!(ty, 74 | 297 | 298 | 300 | 361..=365 | 442 | 445 | 447 | 602 | 603 | 610 | 611 | 671..=675 | 687 | 689)
        }
        NPC_CALL_SOUL_DRAIN => r.soul_drain == 0,
        NPC_CALL_BLOOD_MOON => input.net_mode == 1 || input.blood_moon == 0,
        NPC_CALL_BUFF_CLEAR_EXPIRED => {
            let (types, times) = (r.buff_type, r.buff_time);
            input.net_mode == 1 || !types.iter().zip(times).any(|(ty, time)| *ty > 0 && time <= 0)
        }
        NPC_CALL_SYNC_UNIQUE_TOWN_DATA => input.net_mode != 1,
        // The method moves the NPC by netOffset and back, which can round the position: only without an offset.
        NPC_CALL_BUFF_APPLY_VFX => r.net_offset_x == 0.0 && r.net_offset_y == 0.0 && r.shimmering == 0 && !(r.shimmer_transparency > 0.0) && !shows_a_buff(r),
        NPC_CALL_IDLE_SOUNDS => r.shimmer_transparency > 0.0 || !has_idle_sound(ty),
        NPC_CALL_CATCHABLE_IMMUNITY => input.type_flags & NPC_TYPE_CATCHABLE == 0,
        // whoAmI is already the slot; an active NPC only sends, and only a server does.
        NPC_CALL_UPDATE_NETWORK_CODE => r.active != 0 && input.net_mode != 2,
        _ => false,
    }
}

/// The flags `UpdateNPC_BuffApplyVFX` reads (npc_vfx `buff::*`).
fn shows_a_buff(r: &NpcRecord) -> bool {
    [
        r.marked_by_eel_whip, r.blue_lightning, r.red_lightning, r.marked_by_scythe_whip, r.poisoned, r.venom, r.chlorophyte_spore,
        r.potent_acid, r.bleeding, r.hemorrhage, r.shadow_flame, r.on_fire, r.on_fire3, r.daybreak, r.betsys_curse, r.oiled,
        r.dryad_ward, r.dryad_bane, r.love_struck, r.stinky, r.dripping, r.tipsy, r.dripping_slime, r.dripping_sparkle_slime,
        r.on_frost_burn, r.on_frost_burn2, r.on_fire2,
    ]
    .iter()
    .any(|f| *f != 0)
}

/// UpdateCollision looks for the rider of these two mounts in the NPC table (`get_tile_collision_parameters`).
fn reads_peers(call: i32, r: &NpcRecord) -> bool {
    call == NPC_CALL_UPDATE_COLLISION && matches!(r.npc_type, 391 | 415)
}

/// Answer the CALL `c` of an NPC with `record` and `rng`: its return value, with both advanced; or None, with both as they
/// were, when the host must run it. `input` is the input the host
/// would build now. `ctx.npcs` is empty when the host's NPC table is out of date: a lookup then fails and the host runs the CALL.
pub(crate) fn answer(c: &NpcCommand, record: &mut NpcRecord, rng: &mut NpcRng, input: &NpcAiInput, ctx: &NpcContext) -> Option<i32> {
    let (id, a1) = ({ c.ints }[0], { c.ints }[1]);
    if does_nothing(id, record, input) {
        return Some(0);
    }
    if id == NPC_CALL_SWITCH_TILES {
        let r = record;
        let quiet = crate::collision_remaining::switches_nothing(
            r.position_x, r.position_y, r.width, r.height, r.old_position_x, r.old_position_y, 2, input.net_mode, input.my_player, input.max_tiles_x, input.max_tiles_y,
        );
        return quiet.then_some(0);
    }
    let entry = entry_of(id)?;
    if !npc_update_admitted(entry) || (ctx.npcs.is_empty() && reads_peers(id, record)) {
        return None;
    }
    let mut args = NpcCommand::new(entry as u16);
    args.ints[0] = a1;
    let mut state = NpcAiState {
        version: NPC_UPDATE_STATE_VERSION,
        ai_style: record.ai_style,
        rng: *rng,
        input: *input,
        record: *record,
        args,
        ..NpcAiState::default()
    };
    let ctx = NpcContext { input, players: ctx.players, npcs: ctx.npcs };
    let mut host: Option<NpcHostResult> = None;
    for _ in 0..MAX_NESTED_STEPS {
        let mut stream = state.rng.to_rng().ok()?;
        state.steps += 1;
        let command = dispatch(&mut state, host.as_ref(), &ctx, &mut stream).ok()?;
        state.rng = NpcRng::from_rng(&stream);
        match command.kind {
            NPC_CMD_DONE => {
                *record = state.record;
                *rng = state.rng;
                return Some({ command.ints }[0]);
            }
            NPC_CMD_CALL => {
                let (mut r, mut s) = (state.record, state.rng);
                let value = answer(&command, &mut r, &mut s, input, &ctx)?;
                state.record = r;
                state.rng = s;
                host = Some(host_result(value));
            }
            _ => return None,
        }
    }
    None
}

/// What the host answers to a CALL that returned `value` (`SetBool`, or zero). The record and the stream are already in the state.
pub(crate) fn host_result(value: i32) -> NpcHostResult {
    NpcHostResult { int_value: value, bool_value: (value != 0) as u8, ..NpcHostResult::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 1, ai_style: 1, life: 20, life_max: 20, width: 24, height: 18, target: 255, trail_length: 10, ..NpcRecord::default() }
    }

    fn run(id: i32, a1: i32, r: &NpcRecord, input: &NpcAiInput) -> Option<(NpcRecord, NpcRng, i32)> {
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let mut c = call(id);
        c.ints[1] = a1;
        let (mut record, mut rng) = (*r, NpcRng::from_rng(&UnifiedRandom::new(5)));
        let value = answer(&c, &mut record, &mut rng, input, &NpcContext { input, players: &ps, npcs: &ns });
        if value.is_none() {
            assert!(record == *r && rng == NpcRng::from_rng(&UnifiedRandom::new(5)), "a refused call leaves everything as it was");
        }
        value.map(|v| (record, rng, v))
    }

    #[test]
    fn a_quiet_entry_gives_the_same_record_as_its_own_pump() {
        let mut r = npc();
        r.poisoned = 1;
        r.life_regen = -4;
        r.buff_type[0] = 20;
        r.buff_time[0] = 60;
        let input = NpcAiInput { trailing_mode: -1, ..NpcAiInput::default() };
        for (id, entry, a1) in [(NPC_CALL_BUFF_FLAGS_RESET, NPC_ENTRY_BUFF_FLAGS_RESET, 0), (NPC_CALL_BUFF_SET_FLAGS, NPC_ENTRY_BUFF_SET_FLAGS, 1), (NPC_CALL_SOUL_DRAIN, NPC_ENTRY_SOUL_DRAIN, 0)] {
            let a = run(id, a1, &r, &input).expect("no host needed");
            let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
            let ns = vec![NpcPeer::default(); NPC_SLOTS];
            let mut args = NpcCommand::new(entry as u16);
            args.ints[0] = a1;
            let rng = NpcRng::from_rng(&UnifiedRandom::new(5));
            let (mut s, mut c) = (NpcAiState::default(), NpcCommand::default());
            assert_eq!(trs_npc_update_start(&args, &r, &input, &rng, ps.as_ptr(), PLAYER_SLOTS as i32, ns.as_ptr(), NPC_SLOTS as i32, &mut s, &mut c), 0);
            assert_eq!({ c.kind }, NPC_CMD_DONE);
            assert!(a.0 == { s.record } && a.1 == { s.rng }, "entry {entry}");
        }
    }

    #[test]
    fn an_entry_that_needs_the_host_is_left_to_it() {
        // A lost buff on a server is a net message.
        let mut r = npc();
        r.buff_type[0] = 20;
        let input = NpcAiInput { net_mode: 2, ..NpcAiInput::default() };
        assert!(run(NPC_CALL_BUFF_CLEAR_EXPIRED, 0, &r, &input).is_none());
        for id in [NPC_CALL_AI, NPC_CALL_FIND_FRAME, NPC_CALL_CHECK_ACTIVE, NPC_CALL_HURT_BY_OTHER_NPCS] {
            assert!(run(id, 0, &npc(), &NpcAiInput::default()).is_none(), "call {id}");
        }
    }

    #[test]
    fn effect_methods_are_skipped_only_when_they_return_at_once() {
        let input = NpcAiInput::default();
        let quiet = |id: i32, r: &NpcRecord| run(id, 0, r, &input).is_some();
        for id in [NPC_CALL_UPDATE_ALT_TEXTURE, NPC_CALL_CAST_LIGHTS, NPC_CALL_CRITTER_SOUNDS, NPC_CALL_BUFF_APPLY_VFX, NPC_CALL_IDLE_SOUNDS, NPC_CALL_CATCHABLE_IMMUNITY, NPC_CALL_UPDATE_NETWORK_CODE] {
            assert!(quiet(id, &npc()), "call {id}");
        }
        assert!(!quiet(NPC_CALL_UPDATE_ALT_TEXTURE, &NpcRecord { town_npc: 1, ..npc() }));
        assert!(!quiet(NPC_CALL_CAST_LIGHTS, &NpcRecord { npc_type: 44, ..npc() }));
        assert!(!quiet(NPC_CALL_CRITTER_SOUNDS, &NpcRecord { npc_type: 300, ..npc() }));
        assert!(!quiet(NPC_CALL_IDLE_SOUNDS, &NpcRecord { npc_type: 239, ..npc() }));
        assert!(!quiet(NPC_CALL_BUFF_APPLY_VFX, &NpcRecord { on_fire: 1, ..npc() }));
        assert!(!quiet(NPC_CALL_BUFF_APPLY_VFX, &NpcRecord { net_offset_x: 0.5, ..npc() }));
        assert!(!quiet(NPC_CALL_BUFF_APPLY_VFX, &NpcRecord { shimmer_transparency: 0.5, ..npc() }));
        assert!(!quiet(NPC_CALL_UPDATE_NETWORK_CODE, &NpcRecord { active: 0, ..npc() }));
    }
}
