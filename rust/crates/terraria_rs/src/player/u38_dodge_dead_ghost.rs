//! ABI 35 unit 38 `dodge_dead_ghost`: `ShadowDodge` (608), `BrainOfConfusionDodge` (609), `NinjaDodge` (610), `UpdateDead` (611),
//! `Ghost` (612) and `SetOrRequestSpectating` (613).
//!
//! Brief: plans/player-abi35-brief.md. Pristine: ShadowDodge 38382-38398, BrainOfConfusionDodge 38405-38414, NinjaDodge
//! 38478-38524, UpdateDead 17035-17194, Ghost 6714-6849, SetOrRequestSpectating 17344-17387, and the helper
//! UpdateSunScorchValues 28818-28847 (UpdateDead's last statement; it is unit 38's, not an admitted entry of its own).
//!
//! Native: the record reads and writes, the arithmetic, the Main.rand draws (none here: the dust and gore draws are in a CALL).
//! CALLs (769..=783, player.rs; executors in `csharp/common/PortDiag/PlayerDodgeCalls.cs`): the netcode, the dust and gore,
//! the input blocks, the managed fields (shimmerUnstuckHelper, tileEntityAnchor), the spectating helpers and the statics.
//! Existing CALLs: 551 SetImmuneTimeForAllTypes, 65 ResetEffects, 104 ResetVisibleAccessories; entry CALLs 1000 + 624 (Spawn),
//! 1000 + 199 (UpdateNetOffset), 1000 + 608..610 are the dodge wrappers.
//!
//! Locals: none across phases except the sun scorch lerp (locals_f[0]) and the spectating target (locals[0]).

use super::super::player::PLAYER_CALL_ENTRY_BASE;
use super::buffs;
use super::u12_tiles::reset_floor_flags;
use super::*;

/// Admitted: every entry of the unit is ported (the six entries of the split).
pub const ADMITTED: bool = true;

/// Per-entry admission: every entry of the unit.
pub fn admits(entry: i32) -> bool {
    ADMITTED && matches!(entry, PLAYER_ENTRY_SHADOW_DODGE | PLAYER_ENTRY_BRAIN_OF_CONFUSION_DODGE | PLAYER_ENTRY_NINJA_DODGE | PLAYER_ENTRY_UPDATE_DEAD | PLAYER_ENTRY_GHOST | PLAYER_ENTRY_SET_OR_REQUEST_SPECTATING)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        PLAYER_ENTRY_SHADOW_DODGE => shadow_dodge(state, host, ctx),
        PLAYER_ENTRY_BRAIN_OF_CONFUSION_DODGE => brain_of_confusion_dodge(state, host, ctx),
        PLAYER_ENTRY_NINJA_DODGE => ninja_dodge(state, host, ctx),
        PLAYER_ENTRY_UPDATE_DEAD => update_dead(state, host, ctx),
        PLAYER_ENTRY_GHOST => ghost(state, host, ctx),
        PLAYER_ENTRY_SET_OR_REQUEST_SPECTATING => set_or_request_spectating(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---- helpers ----------------------------------------------------------------------------------------------------

fn owner(state: &PlayerState) -> bool {
    state.record.who_am_i == state.input.my_player
}

fn ans(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

use super::u37_hurt::set_immune_time_for_all_types;

/// The argument of `SetImmuneTimeForAllTypes(longInvince ? 120 : 80)` (the dodges).
fn immune_time_arg(state: &PlayerState) -> i32 {
    if state.record.long_invince != 0 { 120 } else { 80 }
}

/// A CALL with its arguments from ints[1..] and floats[0..].
fn call_args(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = call(id);
    for (k, v) in ints.iter().enumerate() {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().enumerate() {
        c.floats[k] = *v;
    }
    c
}

fn call_at(state: &mut PlayerState, phase: u16, id: i32, ints: &[i32]) -> Result<PlayerCommand, i32> {
    yield_at(state, phase, call_args(id, ints, &[]))
}

/// `NetMessage.SendData(62, -1, -1, null, whoAmI, value)` (the dodges' owner message).
fn net_send_62(state: &mut PlayerState, phase: u16, value: f32) -> Result<PlayerCommand, i32> {
    yield_at(state, phase, call_args(PLAYER_CALL_DODGE_NET_SEND, &[], &[value]))
}

/// `AddBuff(type, time)` (fromNetPvP false): yields the NET_SEND when it forwards.
fn add_buff_at(state: &mut PlayerState, ctx: &PlayerContext, t: i32, time: i32, resume: u16) -> Result<Option<PlayerCommand>, i32> {
    match buffs::add_buff(&mut state.record, ctx.input, t, time, false)? {
        Some(c) => Ok(Some(yield_at(state, resume, c)?)),
        None => Ok(None),
    }
}

fn clamp_i32(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

// ---- ShadowDodge (entry 608) -----------------------------------------------------------------------------------

/// `ShadowDodge()` (pristine 38382): the immune time, then (owner only) the Shadow Dodge buff goes, the hallowed set bonus
/// cooldown and the netcode message.
fn shadow_dodge(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx);
    match state.phase {
        0 => {
            // SetImmuneTimeForAllTypes is native (audit, ABI 35 phase D): the record write, then phase 1.
            let t = immune_time_arg(state);
            set_immune_time_for_all_types(&mut state.record, t);
            state.phase = 1;
            shadow_dodge(state, host, ctx)
        }
        1 => {
            if !owner(state) {
                return finish(state, done());
            }
            for i in 0..PLAYER_BUFF_SLOTS {
                if state.record.buff_time[i] > 0 && state.record.buff_type[i] == 59 {
                    buffs::del_buff(&mut state.record, i as i32)?;
                }
            }
            state.record.shadow_dodge_timer = 1800; // PutHallowedArmorSetBonusOnCooldown
            net_send_62(state, 2, 2f32)
        }
        2 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- BrainOfConfusionDodge (entry 609) -----------------------------------------------------------------------------

/// `BrainOfConfusionDodge()` (pristine 38405): the immune time, the animation counter, and (owner) the Brain of Confusion
/// buff and the netcode message.
fn brain_of_confusion_dodge(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = host;
    match state.phase {
        0 => {
            // SetImmuneTimeForAllTypes is native (audit, ABI 35 phase D): the record write, then phase 1.
            let t = immune_time_arg(state);
            set_immune_time_for_all_types(&mut state.record, t);
            state.phase = 1;
            brain_of_confusion_dodge(state, host, ctx)
        }
        1 => {
            state.record.brain_of_confusion_dodge_animation_counter = 300;
            if owner(state) {
                if let Some(c) = add_buff_at(state, ctx, 321, 240, 2)? {
                    return Ok(c);
                }
            }
            state.phase = 2;
            brain_of_confusion_dodge(state, host, ctx)
        }
        2 => {
            if owner(state) {
                return net_send_62(state, 3, 4f32);
            }
            finish(state, done())
        }
        3 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- NinjaDodge (entry 610) ---------------------------------------------------------------------------------------

/// `NinjaDodge()` (pristine 38478): the immune time, the dust and gore (CALL 770: the draws are in C#, in order), and (owner) the
/// netcode message.
fn ninja_dodge(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx);
    match state.phase {
        0 => {
            // SetImmuneTimeForAllTypes is native (audit, ABI 35 phase D): the record write, then phase 1.
            let t = immune_time_arg(state);
            set_immune_time_for_all_types(&mut state.record, t);
            state.phase = 1;
            ninja_dodge(state, host, ctx)
        }
        1 => call_at(state, 2, PLAYER_CALL_DODGE_NINJA_EFFECTS, &[]),
        2 => {
            if owner(state) {
                return net_send_62(state, 3, 1f32);
            }
            finish(state, done())
        }
        3 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---- UpdateSunScorchValues (helper of UpdateDead, pristine 28818) ---------------------------------------------------

/// The sun scorch counter and the sizzle sound's volume. The counter is native; the sound (a tracked looped sound on the
/// managed object) is CALL 776 with the lerp in floats[0]. Phase `resume` is the phase after the sound.
fn sun_scorch_values(state: &mut PlayerState, resume: u16) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    let mut num = 6;
    if r.dead != 0 {
        r.vampire_burning_in_sunlight = 0;
        num = 2;
    }
    let step = if r.vampire_burning_in_sunlight != 0 { 1 } else { -num };
    r.sun_scorch_counter = clamp_i32(r.sun_scorch_counter + step, 0, 300);
    // Utils.GetLerpValue(0, 120, counter, clamped: true)
    let lerp = ((r.sun_scorch_counter as f32 - 0f32) / (120f32 - 0f32)).clamp(0f32, 1f32);
    Ok(yield_at(state, resume, call_args(PLAYER_CALL_DEAD_SUN_SCORCH_SOUND, &[], &[lerp]))?)
}

// ---- UpdateDead (entry 611) -------------------------------------------------------------------------------------

// Phase map: 0 the first block, then CALL 771 (1); 1 ResetVisibleAccessories (CALL 104, then 2); 2 the debuffs and buffs, then
// owner chat (CALL 772, then 3); 3 the minions and SetTalkNPC (CALL 773, then 4); 4 the mining anchor (CALL 783, then 5); 5 the
// motion; hardcore check (CALL 778 when it reads Main.surviveHardcoreDeath, then 6); 6 the respawn arm; 7 the owner's spawn
// (CALL 774, then Spawn through 1000 + 624, then 8); 8 the input block (CALL 775, then 9); 9 the release flags; 10 the sun scorch
// (CALL 776, then 11); 11 DONE.
fn update_dead(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let net = ctx.input.net_mode;
    loop {
        match state.phase {
            0 => {
                let r = &mut state.record;
                r.dead_time += 1;
                r.is_performing_jump_down_dash = 0;
                r.time_shimmering = 0;
                r.forced_gravity = 0;
                r.portal_physics_time = 0;
                r.mount_fishron_special_counter = 0f32;
                r.gem = -1;
                
                r.brain_of_confusion_dodge_animation_counter = 0;
                reset_floor_flags(r);
                r.wings = 0;
                r.wings_logic = 0;
                r.has_wings = 0;
                state.phase = 1;
                return yield_at(state, 1, call(PLAYER_CALL_DEAD_CLEAR));
            }
            1 => {
                // ResetVisibleAccessories is a record function (unit 59): inline, no CALL 104 (plan 72 10b-8 nested driver, group 4).
                super::u59_visuals::reset_visible_accessories(&mut state.record);
                state.phase = 2;
            }
            2 => {
                dead_debuffs_and_buffs(state)?;
                state.phase = 3;
                if owner(state) {
                    return yield_at(state, 3, call(PLAYER_CALL_DEAD_OWNER_CHAT));
                }
            }
            3 => {
                let r = &mut state.record;
                r.num_minions = 0;
                r.slots_minions = 0f32;
                r.grappling[0] = -1;
                r.grappling[1] = -1;
                r.grappling[2] = -1;
                r.sign = -1;
                state.phase = 4;
                return yield_at(state, 4, call(PLAYER_CALL_DEAD_SET_TALK_NPC));
            }
            4 => {
                let r = &mut state.record;
                r.stat_life = 0;
                r.channel = 0;
                r.potion_delay = 0;
                r.mana_potion_delay = 0;
                r.chest = -1;
                state.phase = 5;
                return yield_at(state, 5, call(PLAYER_CALL_DEAD_TILE_ANCHOR_CLEAR));
            }
            5 => {
                dead_motion(state);
                let r = &state.record;
                if r.difficulty == 2 && (r.stat_life_max <= 0) {
                    state.phase = 6;
                    state.locals[0] = 1; // hardcore arm, no answer needed
                } else if r.difficulty == 2 {
                    state.phase = 6;
                    state.locals[0] = 0;
                    return yield_at(state, 6, call(PLAYER_CALL_SURVIVE_HARDCORE));
                } else {
                    state.phase = 6;
                    state.locals[0] = 0;
                }
            }
            6 => {
                // The branch: hardcore when difficulty == 2 and (statLifeMax <= 0 or !Main.surviveHardcoreDeath).
                let hardcore = if state.locals[0] == 1 {
                    true
                } else if state.record.difficulty == 2 {
                    ans(host)?.int_value == 0
                } else {
                    false
                };
                let r = &mut state.record;
                if hardcore {
                    if r.respawn_timer > 0 {
                        r.respawn_timer = clamp_i32(r.respawn_timer - 1, 0, 3600);
                    } else if r.who_am_i == ctx.input.my_player || net == 2 {
                        r.ghost = 1;
                    }
                    state.phase = 8;
                } else {
                    r.respawn_timer = clamp_i32(r.respawn_timer - 1, 0, 3600);
                    if r.respawn_timer <= 0 && r.who_am_i == ctx.input.my_player {
                        state.phase = 7;
                        return yield_at(state, 7, call(PLAYER_CALL_DEAD_MOUSE_INVENTORY));
                    }
                    state.phase = 8;
                }
            }
            7 => {
                state.phase = 8;
                return yield_at(state, 8, call_spawn());
            }
            8 => {
                state.phase = 9;
                if owner(state) {
                    return yield_at(state, 9, call(PLAYER_CALL_DEAD_INPUT));
                }
            }
            9 => {
                // releaseRight = !controlRight; releaseLeft = !controlLeft (inside the owner's input block, when it ran)
                if owner(state) && ans_opt(host).map(|h| h.int_value != 0).unwrap_or(false) {
                    let r = &mut state.record;
                    r.release_right = (r.control_right == 0) as u8;
                    r.release_left = (r.control_left == 0) as u8;
                }
                state.phase = 10;
                return sun_scorch_values(state, 11);
            }
            11 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

fn ans_opt(host: Option<&PlayerHostResult>) -> Option<&PlayerHostResult> {
    host
}

/// Pristine 17045-17084 (the debuff and buff resets of UpdateDead, after the wings): the buff loop keeps the persistent buffs.
fn dead_debuffs_and_buffs(state: &mut PlayerState) -> Result<(), i32> {
    let r = &mut state.record;
    r.poisoned = 0;
    r.accelerate_poisons = 0;
    r.blue_lightning = 0;
    r.red_lightning = 0;
    r.honey = 0;
    r.venom = 0;
    r.chlorophyte_spore = 0;
    r.on_fire = 0;
    r.dripping = 0;
    r.dripping_slime = 0;
    r.dripping_sparkle_slime = 0;
    r.slow_ogre_spit = 0;
    r.hungry = 0;
    r.hearty_meal = 0;
    r.starving = 0;
    r.burned = 0;
    r.suffocating = 0;
    r.on_fire2 = 0;
    r.on_fire3 = 0;
    r.on_frost_burn = 0;
    r.on_frost_burn2 = 0;
    r.shimmering = 0;
    r.blind = 0;
    r.blackout = 0;
    r.love_struck = 0;
    r.dryad_ward = 0;
    r.stinky = 0;
    r.resist_cold = 0;
    r.electrified = 0;
    r.moon_leech = 0;
    r.headcovered = 0;
    r.vortex_debuff = 0;
    r.wind_pushed = 0;
    r.set_forbidden = 0;
    r.set_monk_t3 = 0;
    r.set_huntress_t3 = 0;
    r.set_apprentice_t3 = 0;
    r.set_squire_t3 = 0;
    r.set_forbidden_cooldown_locked = 0;
    r.set_solar = 0;
    r.set_vortex = 0;
    r.set_nebula = 0;
    r.set_stardust = 0;
    r.set_chlorophyte = 0;
    r.nebula_level_damage = 0;
    r.nebula_level_life = 0;
    r.nebula_level_mana = 0;
    r.trap_debuff_source = 0;
    r.yoraiz0r_eye = 0;
    r.yoraiz0r_darkness = 0;
    r.has_floating_tube = 0;
    r.has_unicorn_horn = 0;
    r.has_angel_halo = 0;
    r.has_rainbow_cursor = 0;
    r.leinfors_hair = 0;
    r.music_box = -1;
    r.music_box_silence = 0;
    r.override_fishing_bobber = -1;
    r.grav_dir = 1f32;
    r.killing_card_fire_type = 0;
    r.mana_sick = 0;
    r.mana_heat = 1f32;
    for i in 0..PLAYER_BUFF_SLOTS {
        let t = r.buff_type[i];
        let keep = t > 0 && buffs::buff_info(t)?.has(buffs::BUFF_PERSISTENT);
        if !keep {
            r.buff_time[i] = 0;
            r.buff_type[i] = 0;
        }
    }
    Ok(())
}

/// Pristine 17104-17123 (the motion and the net offset of the dead body): the rotations, the velocities and the aggro table.
fn dead_motion(state: &mut PlayerState) {
    let r = &mut state.record;
    r.change_item = -1;
    r.item_animation = 0;
    r.immune_alpha = clamp_i32(r.immune_alpha + 2, i32::MIN, 255);
    r.head_position_x += r.head_velocity_x;
    r.head_position_y += r.head_velocity_y;
    r.body_position_x += r.body_velocity_x;
    r.body_position_y += r.body_velocity_y;
    r.leg_position_x += r.leg_velocity_x;
    r.leg_position_y += r.leg_velocity_y;
    r.head_rotation += r.head_velocity_x * 0.1f32;
    r.body_rotation += r.body_velocity_x * 0.1f32;
    r.leg_rotation += r.leg_velocity_x * 0.1f32;
    r.head_velocity_y += 0.1f32;
    r.body_velocity_y += 0.1f32;
    r.leg_velocity_y += 0.1f32;
    r.head_velocity_x *= 0.99f32;
    r.body_velocity_x *= 0.99f32;
    r.leg_velocity_x *= 0.99f32;
    r.npc_type_no_aggro = [0; 22];
}

fn call_spawn() -> PlayerCommand {
    // Spawn(PlayerSpawnContext.ReviveFromDeath): the wrapper of entry 624 with the context (0).
    let mut c = call(PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_SPAWN);
    c.ints[1] = 0;
    c
}

// ---- Ghost (entry 612) ---------------------------------------------------------------------------------------------

// Phase map: 0 the flags, then ResetEffects (CALL 65, 1); 1 ResetVisibleAccessories (CALL 104, 2); 2 the owner's control flags
// and the input block (CALL 777, then 3); 3 the motion, then UpdateNetOffset(true, true) (entry 199, then 4); 4 DONE.
fn ghost(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = host;
    loop {
        match state.phase {
            0 => {
                state.record.spectating = -1;
                state.record.immune = 0;
                state.record.immune_alpha = 0;
                state.phase = 1;
                return yield_at(state, 1, call(PLAYER_CALL_RESET_EFFECTS));
            }
            1 => {
                // ResetVisibleAccessories is a record function (unit 59): inline, no CALL 104 (plan 72 10b-8 nested driver, group 4).
                super::u59_visuals::reset_visible_accessories(&mut state.record);
                state.phase = 2;
            }
            2 => {
                state.phase = 3;
                if owner(state) {
                    let r = &mut state.record;
                    r.control_up = 0;
                    r.control_left = 0;
                    r.control_down = 0;
                    r.control_right = 0;
                    r.control_jump = 0;
                    return yield_at(state, 3, call(PLAYER_CALL_GHOST_INPUT));
                }
            }
            3 => {
                ghost_physics(state, ctx);
                let mut c = call(PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_UPDATE_NET_OFFSET);
                c.ints[1] = 1;
                c.ints[2] = 1;
                state.phase = 4;
                return yield_at(state, 4, c);
            }
            4 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---- SetOrRequestSpectating (entry 613) -------------------------------------------------------------------------

// Phase map: 0 the target; 1 CanSpectate answer (CALL 779, netMode 2); 2 the next closest (CALL 780); 3 CheckSection (CALL 781);
// 4 the netcode message (CALL 782); 5 DONE. Locals: locals[0] the target.
fn set_or_request_spectating(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let net = ctx.input.net_mode;
    loop {
        match state.phase {
            0 => {
                let mut target = state.args.ints[0];
                if target == state.record.who_am_i {
                    target = -1;
                }
                if target == state.record.spectating {
                    return finish(state, done());
                }
                state.locals[0] = target;
                if net == 1 {
                    if owner(state) {
                        if target == -1 {
                            state.record.spectating = target;
                        } else if state.record.spectating < 0 {
                            state.record.spectating = state.record.who_am_i;
                        }
                        state.phase = 4;
                        return yield_at(state, 4, call_args(PLAYER_CALL_SPECTATE_NET, &[target], &[]));
                    }
                    return finish(state, done());
                }
                if net != 2 {
                    return finish(state, done());
                }
                state.record.spectating = target;
                state.phase = 1;
                return yield_at(state, 1, call_args(PLAYER_CALL_SPECTATE_CAN, &[target], &[]));
            }
            1 => {
                if ans(host)?.int_value == 0 {
                    // SpectateNextClosestPlayer(): the closest spectatable player (getter 842), then SetOrRequestSpectating (entry 613).
                    state.phase = 5;
                    return yield_at(state, 5, call(PLAYER_CALL_SPECTATE_CLOSEST));
                }
                if state.record.spectating >= 0 {
                    state.phase = 3;
                    return yield_at(state, 3, call_args(PLAYER_CALL_SPECTATE_CHECK_SECTION, &[state.record.spectating], &[]));
                }
                state.phase = 4;
                return yield_at(state, 4, call_args(PLAYER_CALL_SPECTATE_NET, &[state.locals[0]], &[]));
            }
            2 => return finish(state, done()),
            3 => {
                state.phase = 4;
                return yield_at(state, 4, call_args(PLAYER_CALL_SPECTATE_NET, &[state.locals[0]], &[]));
            }
            4 => return finish(state, done()),
            5 => {
                // SetOrRequestSpectating(closest) (pristine 17344): the nested native entry; then SpectateNext returns.
                let target = ans(host)?.int_value;
                state.phase = 2;
                return yield_at(state, 2, call_args(PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_SET_OR_REQUEST_SPECTATING, &[target], &[]));
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// The ghost's motion (pristine 6714-6849): the velocity damping, the drift and the world limits.
fn ghost_physics(state: &mut PlayerState, ctx: &PlayerContext) {
    let input = ctx.input;
    let r = &mut state.record;
    let num: f32 = 7f32;
    let num2: f32 = 0.2f32;
    if r.control_up != 0 || r.control_jump != 0 {
        if r.velocity_y > 0f32 {
            r.velocity_y *= 0.9f32;
        }
        r.velocity_y -= num2;
        if r.velocity_y < 0f32 - num {
            r.velocity_y = 0f32 - num;
        }
    } else if r.control_down != 0 {
        if r.velocity_y < 0f32 {
            r.velocity_y *= 0.9f32;
        }
        r.velocity_y += num2;
        if r.velocity_y > num {
            r.velocity_y = num;
        }
    } else if (r.velocity_y as f64) < -0.1 || (r.velocity_y as f64) > 0.1 {
        r.velocity_y *= 0.9f32;
    } else {
        r.velocity_y = 0f32;
    }
    if r.control_left != 0 && r.control_right == 0 {
        if r.velocity_x > 0f32 {
            r.velocity_x *= 0.9f32;
        }
        r.velocity_x -= num2;
        if r.velocity_x < 0f32 - num {
            r.velocity_x = 0f32 - num;
        }
    } else if r.control_right != 0 && r.control_left == 0 {
        if r.velocity_x < 0f32 {
            r.velocity_x *= 0.9f32;
        }
        r.velocity_x += num2;
        if r.velocity_x > num {
            r.velocity_x = num;
        }
    } else if r.velocity_x < 0f32 - num2 || r.velocity_x > num2 {
        r.velocity_x *= 0.9f32;
    } else {
        r.velocity_x = 0f32;
    }
    r.position_x += r.velocity_x;
    r.position_y += r.velocity_y;
    r.ghost_frame_counter += 1;
    if r.velocity_x < 0f32 {
        r.direction = -1;
    } else if r.velocity_x > 0f32 {
        r.direction = 1;
    }
    if r.ghost_frame_counter >= 8 {
        r.ghost_frame_counter = 0;
        r.ghost_frame += 1;
        if r.ghost_frame >= 4 {
            r.ghost_frame = 0;
        }
    }
    let num3: f32 = 640f32;
    let num4 = input.left_world + num3;
    if r.position_x < num4 {
        r.position_x = num4;
        r.velocity_x = 0f32;
    }
    let num5 = input.right_world - num3 - r.width as f32;
    if r.position_x > num5 {
        r.position_x = num5;
        r.velocity_x = 0f32;
    }
    let num6 = input.top_world + num3;
    if r.position_y < num6 {
        r.position_y = num6;
        if r.velocity_y < -0.1f32 {
            r.velocity_y = -0.1f32;
        }
    }
    let num7 = input.bottom_world - num3 - r.height as f32;
    if r.position_y > num7 {
        r.position_y = num7;
        r.velocity_y = 0f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_38_admits_its_six_entries() {
        for entry in [PLAYER_ENTRY_SHADOW_DODGE, PLAYER_ENTRY_BRAIN_OF_CONFUSION_DODGE, PLAYER_ENTRY_NINJA_DODGE, PLAYER_ENTRY_UPDATE_DEAD, PLAYER_ENTRY_GHOST, PLAYER_ENTRY_SET_OR_REQUEST_SPECTATING] {
            assert!(admits(entry), "entry {entry} is ported");
        }
        assert!(!admits(PLAYER_ENTRY_HURT), "unit 37 is not this unit");
    }

    #[test]
    fn call_ids_are_the_block_769_to_783() {
        assert_eq!(PLAYER_CALL_DODGE_NET_SEND, 769);
        assert_eq!(PLAYER_CALL_DEAD_TILE_ANCHOR_CLEAR, 783);
    }

    #[test]
    fn the_immune_time_is_120_with_longinvince_else_80() {
        let mut state = PlayerState::default();
        state.record.long_invince = 1;
        assert_eq!(immune_time_arg(&state), 120);
        state.record.long_invince = 0;
        assert_eq!(immune_time_arg(&state), 80);
    }

    #[test]
    fn the_respawn_countdown_is_clamped_to_3600() {
        assert_eq!(clamp_i32(-5, 0, 3600), 0);
        assert_eq!(clamp_i32(3700, 0, 3600), 3600);
    }
}
