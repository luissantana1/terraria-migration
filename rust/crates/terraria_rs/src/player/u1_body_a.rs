//! ABI 32 unit 1 `body_a`: segment A of `Player.Update(int i)` (entry 16), phases 0..=999. **Ported.**
//!
//! Source: pristine Player.cs 24542-25671: prologue: per-tick defaults, liquid speed factors, timers, gravity scaling by
//! depth, social shadow and teleport visuals (CALL), ghost / dead early returns (CALL Ghost / UpdateDead), faelings, the
//! local input block (one CALL: PLAYER_CALL_READ_INPUT; pristine 24957-25486 stay managed), fall tracking (25487-25578),
//! chest events, tile target, UpdateParticles / UpdateImmunity, cooldown timers, ResetFloorFlags.
//! Ends with `body::segment_next(state, SEGMENT_B)` (see `player/body.rs` for the hand-over, the shared local slots and this
//! segment's own `locals` block). The entry is admitted only when units 1..=5 all set `ADMITTED`.
//!
//! The phase machine follows pristine statement order; every host call is one yield, resumed at the next phase:
//!
//! | phase | pristine | what |
//! |-------|----------|------|
//! | 0..=2 | 24544-24555 | LockOnHelper / DontStarve darkness (local player only, CALL 178 / 179), the pending-inventory lock + `chatOverhead` tick (service 201000) |
//! | 3     | 24556-24639 | defaults, liquid gravity, local prologue (service 201001) |
//! | 4..=6 | 24640-24735 | ghostDmg, lifeSteal, `ResizeHitbox` (unit 12's native helper), mount 0 lights, out-of-range test (native grid), UpdateBuffs / PlayerFrame |
//! | 7..=14 | 24736-24762 | tankPet, void vault (service), local accessory ticks (CALLs 119, 120, 122, 124, 123, 118) |
//! | 14..=21 | 24763-24873 | snapping-stone lights, early return, TagEffectStack / IntentionGuesser / hair dye / misc counter, counters, mana heat dust (draws), depth gravity |
//! | 21..=31 | 24874-24940 | social shadow, teleport visuals, DD2 crystals, portals, doors, delays, failed dismount, trash, biomes, minion target, spectating, ghost / dead returns |
//! | 31..=38 | 24941-24957 | faelings, Lucy, fatigue recovery, `Update_ReadInput` (CALL 64) |
//! | 39..=48 | 25487-25578 | fall tracking and fall damage (local player only) |
//! | 49..=56 | 25579-25671 | ChestChangeEvents, tile target, display jars, interactables, smart cursor, particles, immunity, timers, ResetFloorFlags |
//!
//! Locals that live across a yield (this segment's block, body.rs): `locals[8]` = `flag` (out of range), `locals[9]` =
//! `num10`, `locals[10]` = `num11`, `locals[11]` = the mana-heat loop counter `k`, `locals[12]` = 1 when the fall damage
//! came from `stoned`; `locals_f[0]` = `num6` (depth gravity factor, read again by the fall block), `locals_f[1]` = `num4`.
//!
//! Ids: presentation and service `player_unit_id(1, 0..=999)` = 201000..=201999; the C# host side is
//! `csharp/common/PortDiag/PlayerUnit1BodyA.cs` (`PresentationUnit1` / `ServiceUnit1`).

use super::body::{segment_next, SEGMENT_B};
use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = true;

// Services (SERVICE, i0 = id).
/// `if (Main.LocalPlayerHasPendingInventoryActions()) LockGamepadTileInteractions();` and `if (chatOverhead.timeLeft > 0)
/// chatOverhead.timeLeft--;` (24552, 24746: neither reads what the native code between them writes).
pub const SVC_HOST_TICKS: i32 = player_unit_id(1, 0);
/// Local player: `TileObject.objectPreview.Reset()`, `downedDD2EventAnyDifficulty` from `DD2Event.DownedInvasionAnyDifficulty`,
/// `autoReuseAllWeapons = Main.SettingsEnabled_AutoReuseAllItems` (24634-24639).
pub const SVC_LOCAL_PROLOGUE: i32 = player_unit_id(1, 1);
/// Local player: `IsVoidVaultEnabled = HasItem(4131)` (voidVaultInfo is a BitsByte, not in the record).
pub const SVC_VOID_VAULT: i32 = player_unit_id(1, 2);
/// Local player: `doorHelper.Update(this)`.
pub const SVC_DOOR_HELPER: i32 = player_unit_id(1, 3);
/// Local player: the `trashItem` clean-up (types 1522..=1527 and 3643 become air).
pub const SVC_TRASH_ITEM: i32 = player_unit_id(1, 4);
/// Server, `spectating >= 0`: `if (!CanSpectate(spectating)) SpectateNextClosestPlayer();`.
pub const SVC_SPECTATE: i32 = player_unit_id(1, 5);
/// Local player with Lucy: `LucyAxeMessage.TryPlayingIdleMessage()`.
pub const SVC_LUCY_IDLE: i32 = player_unit_id(1, 6);
// 201007 (Minecart.OnTrack) is native since ABI 42 unit 47 (`minecart::player_on_track`).
/// Fall cloud scan (25525-25537): any active tile at x in i1..=i2, y = i3 with `TileID.Sets.Clouds[type] || type == 666 ||
/// (type == 19 && frameY / 18 == 49)` -> bool_value.
pub const SVC_FALL_CLOUD_SCAN: i32 = player_unit_id(1, 8);
/// `AchievementsHelper.HandleSpecialEvent(this, 8)`.
pub const SVC_FALL_ACHIEVEMENT: i32 = player_unit_id(1, 9);
/// `Main.tile[x, y] == null` -> `new Tile()` for (i1 - 1, i2), (i1 + 1, i2), (i1, i2), in pristine order.
pub const SVC_ENSURE_TARGET_TILES: i32 = player_unit_id(1, 10);
/// The smart-cursor try/catch (25609-25620): `SmartCursorLookup` unless the camera tracks an object (plan 70, 8c1 part 11:
/// `SmartInteractLookup` is its own service, [`SVC_SMART_INTERACT`]). Still the active path until the sim owns the lookup.
pub const SVC_SMART_CURSOR: i32 = player_unit_id(1, 11);
/// `Player.SmartInteractLookup()` (Player.cs 17488), per call, after the lookup and only when the lookup ran to its end
/// (plan 70, 8c1 part 11, decision C; Host-table row in plan 63; retire when ported, 8d).
pub const SVC_SMART_INTERACT: i32 = player_unit_id(1, 13);
/// `Chest.CanDestroyChest(ints[1], ints[2])` for the smart cursor's chest origins (tiles 21, 467, 88; the chest's items are
/// managed state). Per call, answered as `bool_value` (plan 70, 8c1 part 10, decision 2026-12-12; host Host-table row in plan 63).
pub const SVC_CHEST_CAN_DESTROY: i32 = player_unit_id(1, 12);

// Presentation (PRESENTATION, i0 = id).
/// Mount type 0: three `Lighting.AddLight(i1 + i3 * k, i2, 0.5f, 0.2f, 0.05f)`, k = 0, 1, 2.
pub const PRES_MOUNT_LIGHTS: i32 = player_unit_id(1, 500);
/// Snapping stone / pyroclast / armlet lights at Center (f0, f1); i1 bits 1 / 2 / 4.
pub const PRES_SNAPPING_LIGHTS: i32 = player_unit_id(1, 501);
/// One mana-heat dust pair (24818-24840), with its `Main.rand` draws (Next(10, 26), the dust's own, two NextFloat).
pub const PRES_MANA_HEAT_DUST: i32 = player_unit_id(1, 502);

const L_FLAG: usize = 8;
const L_NUM10: usize = 9;
const L_NUM11: usize = 10;
const L_K: usize = 11;
const L_STONED: usize = 12;
/// Plan 72 10b-8 last stop: the zone answer carried from service 263000 to the `_wasInShimmerZone` write.
const L_ZONE: usize = 20;
const LF_NUM6: usize = 0;
const LF_NUM4: usize = 1;

fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

/// `Utils.GetLerpValue(from, to, t, clamped: true)`.
fn get_lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
    if from < to {
        if t < from {
            return 0.0;
        }
        if t > to {
            return 1.0;
        }
    } else {
        if t < to {
            return 1.0;
        }
        if t > from {
            return 0.0;
        }
    }
    (t - from) / (to - from)
}

/// `Utils.Remap(float, ..)` (clamped): `MathHelper.Lerp(toMin, toMax, GetLerpValue(..))`.
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    to_min + (to_max - to_min) * get_lerp_value_clamped(from_min, from_max, v)
}

/// `Main.tile[x, y]` from the native grid: None for a null slot or outside the grid; no grid is `PLAYER_ERR_GRID`.
fn tile_at(x: i32, y: i32) -> Result<Option<crate::tile_grid::TileRecord>, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
        return Ok(None);
    }
    let t = grid.records[x as usize * grid.height + y as usize];
    Ok(if t.present == 0 { None } else { Some(t) })
}

/// `(x, y)` of the world chest at `index` (`Main.chest[index] != null`).
fn chest_xy(index: i32) -> Option<(i32, i32)> {
    crate::chest_store::with_store(|st| st.get(index).ok().map(|c| (c.x, c.y)))
}

fn tile_active(t: &crate::tile_grid::TileRecord) -> bool {
    t.s_header & 0x20 != 0
}

/// UpdateTeleportVisuals (pristine Player.cs 16727): the state part, in pristine order. Returns the visual payload
/// `(style, teleportTime at the dust, lastPortalColorIndex, lastTeleportPylonStyleUsed)` when the dust part runs (styles
/// 0, 1, 4 and 9 draw; 2 and 3 and the others only write). The dust's rolls do not decide any state, so they stay with
/// the deferred part. `None` when the handler returns at once (teleportTime not above 0) or draws nothing.
fn teleport_visual_write(r: &mut PlayerRecord) -> Option<(i32, f32, i32, i32)> {
    if !(r.teleport_time > 0f32) {
        return None;
    }
    match r.teleport_style {
        2 | 3 => r.teleport_time = 0.005f32,
        4 => r.teleport_time -= 0.02f32,
        _ => {}
    }
    let visual = match r.teleport_style {
        0 | 1 | 4 | 9 => Some((r.teleport_style, r.teleport_time, r.last_portal_color_index, r.last_teleport_pylon_style_used)),
        _ => None,
    };
    r.teleport_time -= 0.005f32;
    visual
}

/// `SoundEngine.PlaySound(22)` (plan 70, 8d1a3): the overload with no position (x = y = -1, style 1, volume 1, pitch 0).
fn hotbar_lock_sound() -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = 22;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

fn call_i(id: i32, a1: i32) -> PlayerCommand {
    let mut c = call(id);
    c.ints[1] = a1;
    c
}

/// `Hurt(PlayerDeathReason.ByOther(reason), damage, 0)` (pvp, quiet, crit false; cooldownCounter -1).
fn hurt_by_other(reason: i32, damage: i32) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_HURT_BY_OTHER);
    c.ints[1] = reason;
    c.ints[2] = damage;
    c.ints[3] = 0;
    c.ints[4] = 0;
    c.ints[5] = 0;
    c.ints[6] = 0;
    c.ints[7] = -1;
    c
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    // A half-native body cannot fall back to managed mid-method: until all five segments are admitted the segment refuses
    // to start (the host never routes entry 16 then; this keeps a direct start side-effect free).
    if state.phase == 0 && !player_admitted(PLAYER_ENTRY_UPDATE) {
        return Err(PLAYER_ERR_NOT_ADMITTED);
    }
    run(state, host, ctx, rng)
}

/// Segment A's phase machine (without the admission gate of [`advance`]).
fn run(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    // A state inside a nested entry (plan 72 10b-8, `nested.rs`) is not this unit's.
    if let Some(r) = super::nested::intercept(state, host, ctx, rng) {
        return r;
    }
    if state.phase == 0 {
        if host.is_some() {
            return Err(PLAYER_ERR_BAD_STATE);
        }
    } else {
        let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
        if h.status != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    let input = *ctx.input;
    let i = state.args.ints[0];
    let my = input.my_player;
    let me = i == my;
    let mut phase = state.phase;
    loop {
        match phase {
            // ---------------------------------------------------------------------------------------------- 24544-24555
            0 => {
                if me && input.net_mode != 2 {
                    return yield_at(state, 1, call(PLAYER_CALL_LOCK_ON_HELPER_UPDATE));
                }
                phase = 1;
            }
            1 => {
                if me && input.has(PLAYER_WORLD_DONT_STARVE) {
                    return yield_at(state, 2, call(PLAYER_CALL_DONT_STARVE_DARKNESS));
                }
                phase = 2;
            }
            2 => return yield_at(state, 3, service(SVC_HOST_TICKS)),
            // ---------------------------------------------------------------------------------------------- 24556-24639
            3 => {
                let f = state.facts;
                let st = &mut state.statics;
                let r = &mut state.record;
                r.max_fall_speed = 10.0;
                r.gravity = st.default_gravity;
                st.jump_height = 15;
                st.jump_speed = 5.01;
                r.max_run_speed = st.original_run_speed;
                r.run_acceleration = 0.08;
                r.run_slowdown = 0.2;
                r.acc_run_speed = r.max_run_speed;
                if !f.mount_active() || !f.mount(PLAYER_MOUNT_CART) {
                    r.on_wrong_ground = 0;
                }
                r.held_proj = -1;
                r.instant_movement_accumulated_this_frame_x = 0.0;
                r.instant_movement_accumulated_this_frame_y = 0.0;
                // PortalPhysicsEnabled
                if r.portal_physics_time > 0 && !f.mount_active() {
                    r.max_fall_speed = 35.0;
                }
                if r.shimmering == 0 && r.wet != 0 && r.is_performing_jump_down_dash != 0 {
                    r.gravity *= 0.85;
                    r.max_fall_speed *= 0.85;
                } else if r.shimmer_wet != 0 || r.shimmering != 0 {
                    if r.shimmering != 0 {
                        r.gravity *= 0.9;
                        r.max_fall_speed *= 0.9;
                    } else {
                        r.gravity = 0.15;
                        st.jump_height = 23;
                        st.jump_speed = 5.51;
                    }
                } else if r.wet != 0 {
                    if r.honey_wet != 0 {
                        r.gravity = 0.1;
                        r.max_fall_speed = 3.0;
                    } else if r.merman != 0 {
                        r.gravity = 0.3;
                        r.max_fall_speed = 7.0;
                    } else if r.trident != 0 && r.lava_wet == 0 {
                        r.gravity = 0.25;
                        r.max_fall_speed = 6.0;
                        st.jump_height = 25;
                        st.jump_speed = 5.51;
                        if r.control_up != 0 {
                            r.gravity = 0.1;
                            r.max_fall_speed = 2.0;
                        }
                    } else {
                        r.gravity = 0.2;
                        r.max_fall_speed = 5.0;
                        st.jump_height = 30;
                        st.jump_speed = 6.01;
                    }
                }
                if r.vortex_debuff != 0 {
                    r.gravity = 0.0;
                }
                r.max_fall_speed += 0.01;
                state.locals[L_FLAG] = 0;
                if my == i {
                    if input.has(PLAYER_WORLD_MAP_FULLSCREEN) {
                        r.quick_grapple_cooldown = 3; // GamepadEnableGrappleCooldown
                    } else if r.quick_grapple_cooldown > 0 {
                        r.quick_grapple_cooldown -= 1;
                    }
                    return yield_at(state, 4, service(SVC_LOCAL_PROLOGUE));
                }
                phase = 4;
            }
            // ---------------------------------------------------------------------------------------------- 24640-24735
            4 => {
                let r = &mut state.record;
                if r.emote_time > 0 {
                    r.emote_time -= 1;
                }
                if r.ghost_dmg > 0.0 {
                    r.ghost_dmg -= 6.6666665;
                }
                if r.ghost_dmg < 0.0 {
                    r.ghost_dmg = 0.0;
                }
                if input.has(PLAYER_WORLD_EXPERT) {
                    if r.life_steal < 70.0 {
                        r.life_steal += 0.5;
                    }
                    if r.life_steal > 70.0 {
                        r.life_steal = 70.0;
                    }
                } else {
                    if r.life_steal < 80.0 {
                        r.life_steal += 0.6;
                    }
                    if r.life_steal > 80.0 {
                        r.life_steal = 80.0;
                    }
                }
                // ResizeHitbox() (entry 200, ported by unit 12).
                super::u12_tiles::resize_hitbox(r, &state.facts);
                if state.facts.mount_active() && state.facts.mount_type == 0 {
                    let num = (r.position_x + (r.width / 2) as f32) as i32 / 16;
                    let j = (r.position_y + (r.height / 2) as f32 - 14.0) as i32 / 16;
                    let mut c = presentation(PRES_MOUNT_LIGHTS);
                    c.ints[1] = num;
                    c.ints[2] = j;
                    c.ints[3] = r.direction;
                    return yield_at(state, 5, c);
                }
                phase = 5;
            }
            5 => {
                let r = &mut state.record;
                r.out_of_range = 0;
                let mut flag = false;
                if r.who_am_i != my {
                    let num2 = (r.position_x + (r.width / 2) as f32) as i32 / 16;
                    let num3 = (r.position_y + (r.height / 2) as f32) as i32 / 16;
                    // WorldGen.InWorld(num2, num3, 4)
                    if num2 < 4 || num2 >= input.max_tiles_x - 4 || num3 < 4 || num3 >= input.max_tiles_y - 4 {
                        flag = true;
                    } else {
                        for (x, y) in [(num2, num3), (num2 - 3, num3), (num2 + 3, num3), (num2, num3 - 3), (num2, num3 + 3)] {
                            if tile_at(x, y)?.is_none() {
                                flag = true;
                                break;
                            }
                        }
                    }
                    if flag {
                        r.out_of_range = 1;
                        r.num_minions = 0;
                        r.slots_minions = 0.0;
                        r.item_animation = 0;
                        r.net_offset_x = 0.0;
                        r.net_offset_y = 0.0;
                        state.locals[L_FLAG] = 1;
                        return yield_at(state, 6, call_i(PLAYER_CALL_UPDATE_BUFFS, i));
                    }
                }
                phase = 7;
            }
            // Plan 72 10b-8 nested driver, group 1: `PlayerFrame()` runs as the nested entry 929 (was CALL 89 through the wrapper).
            6 => return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_PLAYER_FRAME, [0; 8], 7, call(PLAYER_CALL_PLAYER_FRAME)),
            // ---------------------------------------------------------------------------------------------- 24736-24762
            7 => {
                let r = &mut state.record;
                if r.tank_pet >= 0 {
                    if r.tank_pet_reset == 0 {
                        r.tank_pet_reset = 1;
                    } else {
                        r.tank_pet = -1;
                    }
                }
                if me {
                    return yield_at(state, 8, service(SVC_VOID_VAULT));
                }
                phase = 8;
            }
            8 => {
                // chatOverhead.timeLeft was ticked by SVC_HOST_TICKS.
                if my == i {
                    let r = &mut state.record;
                    if r.snow_ball_launcher_interaction_cooldown > 0 {
                        r.snow_ball_launcher_interaction_cooldown -= 1;
                    }
                    // Plan 72 10b-8 last stop: Update_SnappingStone native; the recharge tick (sound, particles) is the managed one.
                    if super::u63_small::snapping_stone(&mut state.record) {
                        return yield_at(state, 9, call(PLAYER_CALL_UPDATE_SNAPPING_STONE));
                    }
                    phase = 9;
                } else {
                    phase = 14;
                }
            }
            // Plan 72 10b-8 last stop: Update_HarpyCharm (the spent-cooldown tick, HarpyCharmEffect, is the managed CALL), Update_AmmoCycler, Update_SnakeBand,
            // Update_SentryBackpack and Update_TimerCrit run natively (were CALLs 120, 122, 124, 123, 118).
            9 => {
                if super::u63_small::harpy_charm(&mut state.record) {
                    return yield_at(state, 10, call(PLAYER_CALL_UPDATE_HARPY_CHARM));
                }
                phase = 10;
            }
            10 => {
                super::u63_small::ammo_cycler(&mut state.record);
                super::u63_small::snake_band(&mut state.record);
                super::u63_small::sentry_backpack(&mut state.record);
                phase = 13;
            }
            13 => {
                if super::u63_small::timer_crit(&mut state.record) {
                    return yield_at(state, 14, call(PLAYER_CALL_UPDATE_TIMER_CRIT));
                }
                phase = 14;
            }
            // ---------------------------------------------------------------------------------------------- 24763-24873
            14 => {
                let r = &state.record;
                // accSnappingStoneLightUp => accSnappingStoneCooldown == 0
                if r.acc_snapping_stone_cooldown == 0 {
                    let bits = (r.acc_snapping_stone != 0) as i32 | ((r.acc_pyroclast != 0) as i32) << 1 | ((r.acc_armlet_of_ruin != 0) as i32) << 2;
                    if bits != 0 {
                        let (cx, cy) = r.center();
                        let mut c = presentation(PRES_SNAPPING_LIGHTS);
                        c.ints[1] = bits;
                        c.floats[0] = cx;
                        c.floats[1] = cy;
                        return yield_at(state, 15, c);
                    }
                }
                phase = 15;
            }
            15 => {
                let r = &mut state.record;
                r.environment_buff_immunity_timer = 0.max(r.environment_buff_immunity_timer - 1);
                if state.locals[L_FLAG] != 0 {
                    state.phase = 999;
                    return finish(state, done());
                }
                return yield_at(state, 16, call(PLAYER_CALL_TAG_EFFECT_STACK_UPDATE));
            }
            // Plan 72 10b-8 part 6: `IntentionGuesser.Update(this)` inline (was CALL 175).
            16 => {
                super::u62_helpers::intention_update(&mut state.record, &state.facts, ctx.input.my_player);
                phase = 17;
            }
            17 => {
                if let Some(c) = super::u59_visuals::inline_presentation(PLAYER_ENTRY_UPDATE_HAIR_DYE_DUST, &state.record, &state.facts, ctx.input) {
                    return yield_at(state, 18, c);
                }
                phase = 18;
            }
            18 => {
                // UpdateMiscCounter (pristine 29549), inline: the entry 980 runs the same function.
                super::u61_misc::update_misc_counter(&mut state.record);
                phase = 19;
            }
            19 => {
                let f = state.facts;
                let r = &mut state.record;
                r.inferno_counter += 1;
                if r.inferno_counter >= 180 {
                    r.inferno_counter = 0;
                }
                r.time_since_last_dash_started += 1;
                if r.time_since_last_dash_started >= 300 {
                    r.time_since_last_dash_started = 300;
                }
                if r.is_performing_jump_down_dash != 0 && f.mount_active() {
                    r.is_performing_jump_down_dash = 0;
                }
                if r.is_performing_jump_down_dash != 0 {
                    r.down_dash_time += 1;
                } else {
                    r.down_dash_time = 0;
                }
                r.frames_left_eligible_for_deadmans_chest_death_achievement -= 1;
                if r.frames_left_eligible_for_deadmans_chest_death_achievement < 0 {
                    r.frames_left_eligible_for_deadmans_chest_death_achievement = 0;
                }
                if r.titanium_storm_cooldown > 0 {
                    r.titanium_storm_cooldown -= 1;
                }
                if r.star_cloak_cooldown > 0 {
                    r.star_cloak_cooldown -= 1;
                }
                if r.mana_heat != 1.0 {
                    let mut num4 = 0.3f32;
                    if me {
                        num4 = remap(r.mana_heat, 1.3, 1.0, 1.0, 0.0);
                    }
                    state.locals_f[LF_NUM4] = num4;
                    state.locals[L_K] = 0;
                    phase = 20;
                } else {
                    phase = 21;
                }
            }
            20 => {
                // for (int k = 0; k < 2; k++) if (Main.rand.NextFloat() * 6f < num4) { dust pair }
                let mut yielded = None;
                while state.locals[L_K] < 2 {
                    state.locals[L_K] += 1;
                    if next_float(rng) * 6.0 < state.locals_f[LF_NUM4] {
                        yielded = Some(presentation(PRES_MANA_HEAT_DUST));
                        break;
                    }
                }
                if let Some(c) = yielded {
                    return yield_at(state, 20, c);
                }
                phase = 21;
            }
            21 => {
                let r = &mut state.record;
                r.time_since_last_immune_get += 1;
                if r.time_since_last_immune_get >= 10000 {
                    r.time_since_last_immune_get = 10000;
                }
                let mut num5 = input.max_tiles_x as f32 / 4200.0;
                num5 *= num5;
                let remix = input.has(PLAYER_WORLD_REMIX);
                let depth = (r.position_y / 16.0 - (60.0 + 10.0 * num5)) as f64;
                let mut num6 = (depth / (input.world_surface / 6.0)) as f32;
                if remix {
                    num6 = (depth / (input.world_surface / 1.0)) as f32;
                }
                if remix {
                    if (num6 as f64) < 0.1 {
                        num6 = 0.1;
                    }
                } else if (num6 as f64) < 0.25 {
                    num6 = 0.25;
                }
                if num6 > 1.0 {
                    num6 = 1.0;
                }
                r.gravity *= num6;
                state.locals_f[LF_NUM6] = num6;
                super::u59_visuals::update_social_shadow(&mut state.record);
                phase = 22;
            }
            // ---------------------------------------------------------------------------------------------- 24874-24940
            22 => {
                // Step 1d part 7: UpdateTeleportVisuals' state writes run here; its dust and random draws are the
                // deferred presentation CALL PLAYER_CALL_TELEPORT_DUST (playback: the C# handler, player_presentation).
                if let Some((style, time, portal, pylon)) = teleport_visual_write(&mut state.record) {
                    let mut c = call(PLAYER_CALL_TELEPORT_DUST);
                    c.ints[1] = style;
                    c.ints[2] = portal;
                    c.ints[3] = pylon;
                    c.floats[0] = time;
                    return yield_at(state, 23, c);
                }
                phase = 23;
            }
            23 => {
                state.record.who_am_i = i;
                if state.record.who_am_i == my {
                    if !input.has(PLAYER_WORLD_DD2_ONGOING) {
                        return yield_at(state, 24, call(PLAYER_CALL_PURGE_DD2_CRYSTALS));
                    }
                    phase = 24;
                } else {
                    phase = 26;
                }
            }
            24 => return yield_at(state, 25, call(PLAYER_CALL_TRY_PORTAL_JUMPING)),
            25 => {
                if state.record.who_am_i == my {
                    return yield_at(state, 26, service(SVC_DOOR_HELPER));
                }
                phase = 26;
            }
            26 => {
                let r = &mut state.record;
                if r.run_sound_delay > 0 {
                    r.run_sound_delay -= 1;
                }
                if r.attack_cd > 0 {
                    r.attack_cd -= 1;
                }
                if r.item_animation == 0 {
                    r.attack_cd = 0;
                }
                if r.potion_delay > 0 {
                    r.potion_delay -= 1;
                }
                if r.mana_potion_delay > 0 {
                    r.mana_potion_delay -= 1;
                }
                if me {
                    // ABI 42 unit 48: UpdateFailedDismount natively (was CALL 117).
                    let active = state.statics.mount.is_active();
                    let r = &mut state.record;
                    let tile = ((r.position_x / 16.0) as i32, (r.position_y / 16.0) as i32);
                    if r.failed_no_space_count > 0 && (r.dead != 0 || !active || (r.failed_no_space_location_x, r.failed_no_space_location_y) != tile) {
                        r.failed_no_space_count = 0;
                    }
                    return yield_at(state, 28, service(SVC_TRASH_ITEM));
                }
                phase = 30;
            }
            27 => return Err(PLAYER_ERR_BAD_STATE),
            28 => return yield_at(state, 29, call(PLAYER_CALL_UPDATE_BIOMES)),
            29 => return yield_at(state, 30, call(PLAYER_CALL_UPDATE_MINION_TARGET)),
            30 => {
                if input.net_mode == 2 && state.record.spectating >= 0 {
                    return yield_at(state, 31, service(SVC_SPECTATE));
                }
                phase = 31;
            }
            31 => {
                if state.record.ghost != 0 {
                    // Plan 72 10b-8 nested driver, group 4: Ghost and UpdateDead run inside the Update pump (were CALLs 87, 86).
                    return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_GHOST, [0; 8], 32, call(PLAYER_CALL_GHOST));
                }
                if state.record.dead != 0 {
                    return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_UPDATE_DEAD, [0; 8], 33, call(PLAYER_CALL_UPDATE_DEAD));
                }
                // Plan 72 10b-8 last stop: TrySpawningFaelings native (ZoneShimmer is host state: a service; was CALL 114).
                return yield_at(state, 70, service(super::u63_small::S63_ZONE_SHIMMER));
            }
            32 | 35 => {
                state.phase = 999;
                return finish(state, done());
            }
            33 => return yield_at(state, 34, call(PLAYER_CALL_RESET_PROJECTILE_CACHES)),
            34 => return yield_at(state, 35, call_i(PLAYER_CALL_UPDATE_PROJECTILE_CACHES, i)),
            // ---------------------------------------------------------------------------------------------- 24941-24957
            70 => {
                let zone = host.is_some_and(|h| h.bool_value != 0);
                state.locals[L_ZONE] = zone as i32;
                if state.record.was_in_shimmer_zone == 0 && zone && input.net_mode != 1 {
                    return yield_at(state, 71, service(super::u63_small::S63_SPAWN_FAELINGS));
                }
                phase = 71;
            }
            71 => {
                state.record.was_in_shimmer_zone = (state.locals[L_ZONE] != 0) as u8;
                phase = 36;
            }
            36 => {
                if me && state.record.has_lucy_the_axe != 0 {
                    return yield_at(state, 37, service(SVC_LUCY_IDLE));
                }
                phase = 37;
            }
            37 => {
                if state.record.velocity_y == 0.0 {
                    // ABI 42: mount.FatigueRecovery() runs natively on the packed mount (was CALL 164).
                    let mut mount = state.statics.mount;
                    mount.fatigue_recovery();
                    state.statics.mount = mount;
                }
                phase = 38;
            }
            38 => {
                if me && !state.facts.helper(PLAYER_HELPER_CONTROLLED_BY_FILM) {
                    return yield_at(state, 39, call_i(PLAYER_CALL_READ_INPUT, i));
                }
                phase = 39;
            }
            // ---------------------------------------------------------------------------------------------- 25487-25578
            39 => {
                if !me {
                    phase = 49;
                    continue;
                }
                let f = state.facts;
                let r = &mut state.record;
                if r.velocity_y <= 0.0 {
                    r.fall_start2 = (r.position_y / 16.0) as i32;
                }
                if r.velocity_y != 0.0 {
                    phase = 48;
                    continue;
                }
                let mut num10 = 25;
                num10 += r.extra_fall;
                if f.mount_active() {
                    num10 += f.mount_extra_fall;
                }
                let mut num11 = (r.position_y / 16.0) as i32 - r.fall_start;
                if f.mount(PLAYER_MOUNT_CAN_FLY) {
                    num11 = 0;
                }
                state.locals[L_NUM10] = num10;
                state.locals[L_NUM11] = num11;
                // ABI 42 unit 47: Minecart.OnTrack natively (was service SVC_ON_TRACK).
                if f.mount(PLAYER_MOUNT_ANY_TRACK_RIDER) && super::minecart::player_on_track(&state.record, &state.facts)? {
                    state.locals[L_NUM11] = 0;
                }
                phase = 41;
            }
            41 => {
                // mount.Type == 1 (an inactive mount's type is -1; the facts carry 0 then: neither is 1).
                if state.facts.mount_active() && state.facts.mount_type == 1 {
                    state.locals[L_NUM11] = 0;
                }
                if state.record.is_performing_jump_down_dash != 0 {
                    state.locals[L_NUM11] = 0;
                    return yield_at(state, 42, call(PLAYER_CALL_DEAD_CELLS_GROUND_POUND));
                }
                phase = 42;
            }
            42 => {
                let r = &state.record;
                let num11 = state.locals[L_NUM11];
                if num11 > 0 || (r.grav_dir == -1.0 && num11 < 0) {
                    let num12 = (r.position_x / 16.0) as i32;
                    let num13 = ((r.position_x + r.width as f32) / 16.0) as i32;
                    let mut num14 = ((r.position_y + r.height as f32 + 1.0) / 16.0) as i32;
                    if r.grav_dir == -1.0 {
                        num14 = ((r.position_y - 1.0) / 16.0) as i32;
                    }
                    let mut c = service(SVC_FALL_CLOUD_SCAN);
                    c.ints[1] = num12;
                    c.ints[2] = num13;
                    c.ints[3] = num14;
                    return yield_at(state, 43, c);
                }
                phase = 44;
            }
            43 => {
                if host.is_some_and(|h| h.bool_value != 0) {
                    state.locals[L_NUM11] = 0;
                }
                phase = 44;
            }
            44 => {
                let f = state.facts;
                let r = &mut state.record;
                let (num10, num11) = (state.locals[L_NUM10], state.locals[L_NUM11]);
                state.locals[L_STONED] = 0;
                if r.stoned != 0 {
                    let num16 = ((num11 as f32 * r.grav_dir - 2.0) * 20.0) as i32;
                    if num16 > 0 {
                        state.locals[L_STONED] = 1;
                        return yield_at(state, 45, hurt_by_other(5, num16));
                    }
                } else if ((r.grav_dir == 1.0 && num11 > num10) || (r.grav_dir == -1.0 && num11 < -num10)) && r.no_fall_dmg == 0 && r.has_wings == 0 {
                    r.immune = 0;
                    let mut num17 = (num11 as f32 * r.grav_dir - num10 as f32) as i32 * 10;
                    if f.mount_active() {
                        num17 = (num17 as f32 * f.mount_fall_damage) as i32;
                    }
                    if num17 > 0 {
                        return yield_at(state, 45, hurt_by_other(0, num17));
                    }
                }
                phase = 47;
            }
            45 => {
                let r = &mut state.record;
                if state.locals[L_STONED] != 0 {
                    r.immune = 0;
                }
                if r.dead == 0 && r.stat_life <= r.stat_life_max2 / 10 {
                    return yield_at(state, 47, service(SVC_FALL_ACHIEVEMENT));
                }
                phase = 47;
            }
            47 => {
                let r = &mut state.record;
                r.fall_start = (r.position_y / 16.0) as i32;
                phase = 48;
            }
            48 => {
                let r = &mut state.record;
                if r.jump > 0 || r.rocket_delay > 0 || r.wet != 0 || r.slow_fall != 0 || (state.locals_f[LF_NUM6] as f64) < 0.8 || r.tongued != 0 {
                    r.fall_start = (r.position_y / 16.0) as i32;
                }
                phase = 49;
            }
            // ---------------------------------------------------------------------------------------------- 25579-25671
            49 => {
                // Plan 70 8d5g (decision 71): the glow-clear flag of ChestChangeEvents, from the pre-call record (the managed call
                // sets lastChest after this; the record is repacked after the CALL). The managed call runs the rest.
                let r = &state.record;
                let exists = crate::chest_store::with_store(|st| st.get(r.chest).is_ok());
                if super::u56_slot::chest_change_clears_glows(r.last_chest, r.chest, exists) {
                    super::u56_slot::queue_clear_chest_glows_fx(r.who_am_i as i32);
                }
                // Plan 72 10b-8 last stop: the rest of ChestChangeEvents native (was CALL 127): the two checks are services.
                if input.net_mode == 1 {
                    phase = 50;
                } else {
                    let (chest, last) = (state.record.chest, state.record.last_chest);
                    if chest == -1 && last >= 0 {
                        if let Some((x, y)) = chest_xy(last) {
                            let mut c = service(super::u63_small::S63_BIG_MIMIC);
                            c.ints[1] = x;
                            c.ints[2] = y;
                            return yield_at(state, 72, c);
                        }
                    }
                    phase = 72;
                }
            }
            72 => {
                let (chest, last) = (state.record.chest, state.record.last_chest);
                if last != chest && chest >= 0 {
                    if let Some((x, y)) = chest_xy(chest) {
                        let mut c = service(super::u63_small::S63_GAS_TRAP);
                        c.ints[1] = x;
                        c.ints[2] = y;
                        return yield_at(state, 73, c);
                    }
                }
                phase = 73;
            }
            73 => {
                state.record.last_chest = state.record.chest;
                phase = 50;
            }
            50 => {
                let r = &mut state.record;
                if r.mouse_interface != 0 {
                    r.delay_use_item = 1;
                }
                let st = &mut state.statics;
                st.tile_target_x = ((input.mouse_x as f32 + input.screen_position_x) / 16.0) as i32;
                st.tile_target_y = ((input.mouse_y as f32 + input.screen_position_y) / 16.0) as i32;
                if r.grav_dir == -1.0 {
                    st.tile_target_y = ((input.screen_position_y + input.screen_height as f32 - input.mouse_y as f32) / 16.0) as i32;
                }
                if st.tile_target_x >= input.max_tiles_x - 5 {
                    st.tile_target_x = input.max_tiles_x - 5;
                }
                if st.tile_target_y >= input.max_tiles_y - 5 {
                    st.tile_target_y = input.max_tiles_y - 5;
                }
                if st.tile_target_x < 5 {
                    st.tile_target_x = 5;
                }
                if st.tile_target_y < 5 {
                    st.tile_target_y = 5;
                }
                let (tx, ty) = (st.tile_target_x, st.tile_target_y);
                if tile_at(tx - 1, ty)?.is_none() || tile_at(tx + 1, ty)?.is_none() || tile_at(tx, ty)?.is_none() {
                    let mut c = service(SVC_ENSURE_TARGET_TILES);
                    c.ints[1] = tx;
                    c.ints[2] = ty;
                    return yield_at(state, 51, c);
                }
                phase = 51;
            }
            51 => {
                let f = state.facts;
                let (tx, ty) = (state.statics.tile_target_x, state.statics.tile_target_y);
                if f.held_axe > 0 && f.held_create_wall <= 0 && (f.held_hammer <= 0 || f.held_axe != 0) {
                    let target_active = tile_at(tx, ty)?.is_some_and(|t| tile_active(&t));
                    if !target_active {
                        let left = tile_at(tx - 1, ty)?.unwrap_or_default();
                        let right = tile_at(tx + 1, ty)?.unwrap_or_default();
                        if tile_active(&left) && left.tile_type == 323 {
                            if { left.frame_y } > 4 {
                                state.statics.tile_target_x -= 1;
                            }
                        } else if tile_active(&right) && right.tile_type == 323 && { right.frame_y } < -4 {
                            state.statics.tile_target_x += 1;
                        }
                    }
                }
                // Plan 72 10b-8 last stop: Update_AdjustTileTargetForDisplayJars native (was CALL 121).
                let (tx, ty) = (state.statics.tile_target_x, state.statics.tile_target_y); // after the tree adjustment above
                if me && f.held_stack > 0 && state.record.control_use_tile != 0 && !tile_at(tx, ty)?.is_some_and(|t| tile_active(&t)) {
                    'jars: for j in -1..=1 {
                        for k in -1..=1 {
                            let (x, y) = (tx + j, ty + k);
                            let t = tile_at(x, y)?.ok_or(PLAYER_ERR_BAD_STATE)?; // a null tile throws in pristine: the managed run
                            let (dx, dy) = ((tx - x) as f32, (ty - y) as f32);
                            if tile_active(&t) && t.tile_type == 698 && { t.frame_y } % 36 != 0 && (dx * dx + dy * dy).sqrt() <= 1.2 {
                                state.statics.tile_target_x = x;
                                state.statics.tile_target_y = y;
                                break 'jars;
                            }
                        }
                    }
                }
                phase = 52;
            }
            52 => {
                if me {
                    return yield_at(state, 53, call(PLAYER_CALL_UPDATE_NEARBY_INTERACTABLE_PROJECTILES));
                }
                phase = 53;
            }
            53 => {
                if state.record.who_am_i == my {
                    return yield_at(state, 57, service(SVC_SMART_CURSOR));
                }
                phase = 54;
            }
            57 => return yield_at(state, 58, service(SVC_SMART_INTERACT)),
            58 => phase = 54,
            54 => {
                if let Some(c) = super::u59_visuals::inline_presentation(PLAYER_ENTRY_UPDATE_PARTICLES, &state.record, &state.facts, ctx.input) {
                    return yield_at(state, 55, c);
                }
                phase = 55;
            }
            55 => return yield_at(state, 56, call(PLAYER_CALL_UPDATE_IMMUNITY)),
            56 => {
                let r = &mut state.record;
                if r.petal_timer > 0 {
                    r.petal_timer -= 1;
                }
                if r.shadow_dodge_timer > 0 {
                    r.shadow_dodge_timer -= 1;
                }
                if r.bone_glove_timer > 0 {
                    r.bone_glove_timer -= 1;
                }
                if r.crystal_leaf_cooldown > 0 {
                    r.crystal_leaf_cooldown -= 1;
                }
                if r.jump > 0 || r.velocity_y != 0.0 {
                    // ResetFloorFlags() (entry 203, ported by unit 12).
                    super::u12_tiles::reset_floor_flags(r);
                }
                // Plan 70, 8d1a3 (decision 29): the hotbar lock click of the local player's channel. The click is read by
                // the same gate as ReadInput (a player controlled by a film reads no input), so a stale channel is not applied.
                if input.local.player == state.record.who_am_i && input.local.hotbar_lock_toggle() && !state.facts.helper(PLAYER_HELPER_CONTROLLED_BY_FILM) {
                    return yield_at(state, 59, hotbar_lock_sound());
                }
                return segment_next(state, SEGMENT_B);
            }
            // Plan 70, 8d1a3: DrawHotbarLockIcon's click, after `SoundEngine.PlaySound(22)`: `hbLocked = !hbLocked` (Main.cs 43408-43409).
            59 => {
                state.record.hb_locked ^= 1;
                return segment_next(state, SEGMENT_B);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(i: i32) -> PlayerCommand {
        let mut a = PlayerCommand::default();
        a.ints[0] = i;
        a
    }

    fn remote_input() -> PlayerWorldInput {
        PlayerWorldInput { net_mode: 2, my_player: 255, max_tiles_x: 60, max_tiles_y: 60, world_surface: 300.0, ..PlayerWorldInput::default() }
    }

    /// Segment A alone (the chain is not admitted until all five segments are): the commands up to the hand-over or DONE,
    /// each answered with an empty host result. Returns the (kind, id) pairs seen, the last state and the status.
    fn drive(record: PlayerRecord, facts: PlayerFacts, input: PlayerWorldInput) -> (Vec<(u16, i32)>, Box<PlayerState>, i32) {
        drive_with_statics(record, facts, input, PlayerStatics::default())
    }

    fn base_record() -> PlayerRecord {
        PlayerRecord { who_am_i: 3, position_x: 400.0, position_y: 400.0, width: 20, height: 42, grav_dir: 1.0, mana_heat: 1.0, tank_pet: -1, acc_snapping_stone_cooldown: 5, spectating: -1, ..PlayerRecord::default() }
    }

    #[test]
    fn remote_player_runs_the_idle_path_and_hands_over_to_b() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let mut r = base_record();
        r.ghost_dmg = 10.0;
        r.potion_delay = 2;
        r.velocity_y = 0.0;
        r.jump = 1;
        r.slippy = 1;
        let statics_default_gravity = 0.4f32;
        let input = remote_input();
        let (seen, state, status) = {
            let mut st = PlayerStatics::default();
            st.default_gravity = statics_default_gravity;
            st.original_run_speed = 3.0;
            drive_with_statics(r, PlayerFacts::default(), input, st)
        };
        assert_eq!(status, 0, "{seen:?}");
        let ids: Vec<i32> = seen.iter().map(|s| s.1).collect();
        assert_eq!(
            ids,
            vec![
                SVC_HOST_TICKS,
                PLAYER_CALL_TAG_EFFECT_STACK_UPDATE,
                super::u63_small::S63_ZONE_SHIMMER, // TrySpawningFaelings native; ChestChangeEvents and the jars adjust need no host here
                PLAYER_CALL_UPDATE_IMMUNITY,
                0, // SEGMENT_NEXT carries no id
            ]
        );
        assert_eq!(seen.last().unwrap().0, body::SEGMENT_NEXT);
        assert_eq!({ state.phase }, SEGMENT_B);
        let r = state.record;
        assert!((({ r.ghost_dmg }) - (10.0 - 6.6666665)).abs() < 1e-6);
        assert_eq!(({ r.potion_delay }, { r.slippy }, { r.held_proj }, { r.out_of_range }), (1, 0, -1, 0));
        assert_eq!({ state.statics.jump_height }, 15);
        // num6 = clamp((400/16 - 60 - 10*(60/4200)^2) / (300/6), 0.25, 1) = 0.25
        assert!((({ r.gravity }) - 0.4 * 0.25).abs() < 1e-6);
    }

    /// The local player's world input (`my_player` 3, the record's `who_am_i`) with the channel words `local`.
    fn local_input(local: PlayerLocalInput) -> PlayerWorldInput {
        PlayerWorldInput { net_mode: 0, my_player: 3, max_tiles_x: 60, max_tiles_y: 60, world_surface: 300.0, local, ..PlayerWorldInput::default() }
    }

    #[test]
    fn the_hotbar_lock_click_plays_sound_22_and_flips_hb_locked_once() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let click = PlayerLocalInput { player: 3, requests: crate::sim::input::REQ_HOTBAR_LOCK_TOGGLE, ..PlayerLocalInput::default() };
        let (seen, state, status) = drive(base_record(), PlayerFacts::default(), local_input(click));
        assert_eq!(status, 0, "{seen:?}");
        assert_eq!(seen.iter().filter(|s| *s == &(PLAYER_CMD_SOUND, 22)).count(), 1, "{seen:?}");
        assert_eq!({ state.record.hb_locked }, 1);
    }

    #[test]
    fn a_tick_without_the_lock_bit_does_nothing() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let none = PlayerLocalInput { player: 3, requests: crate::sim::input::REQ_SMART_CURSOR_IS_USED, ..PlayerLocalInput::default() };
        let (seen, state, status) = drive(base_record(), PlayerFacts::default(), local_input(none));
        assert_eq!(status, 0, "{seen:?}");
        assert!(!seen.iter().any(|s| s.0 == PLAYER_CMD_SOUND), "{seen:?}");
        assert_eq!({ state.record.hb_locked }, 0);
    }

    #[test]
    fn the_toggle_command_record_flips_once_and_bit_plus_record_still_flip_once() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let mut cmd = PlayerLocalInput { player: 3, command_count: 1, ..PlayerLocalInput::default() };
        cmd.commands[0].kind = PLAYER_LOCAL_CMD_TOGGLE_HB_LOCK;
        let (seen, state, status) = drive(base_record(), PlayerFacts::default(), local_input(cmd));
        assert_eq!(status, 0, "{seen:?}");
        assert_eq!({ state.record.hb_locked }, 1);
        // The bit and the record in the same tick: one flip.
        cmd.requests = crate::sim::input::REQ_HOTBAR_LOCK_TOGGLE;
        let (seen, state, status) = drive(base_record(), PlayerFacts::default(), local_input(cmd));
        assert_eq!(status, 0, "{seen:?}");
        assert_eq!({ state.record.hb_locked }, 1);
        assert_eq!(seen.iter().filter(|s| *s == &(PLAYER_CMD_SOUND, 22)).count(), 1, "{seen:?}");
    }

    #[test]
    fn another_players_channel_and_an_unused_command_slot_do_not_toggle() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let other = PlayerLocalInput { player: 4, requests: crate::sim::input::REQ_HOTBAR_LOCK_TOGGLE, ..PlayerLocalInput::default() };
        let (_, state, status) = drive(base_record(), PlayerFacts::default(), local_input(other));
        assert_eq!(status, 0);
        assert_eq!({ state.record.hb_locked }, 0);
        // A toggle record beyond command_count is not read.
        let mut unused = PlayerLocalInput { player: 3, command_count: 0, ..PlayerLocalInput::default() };
        unused.commands[0].kind = PLAYER_LOCAL_CMD_TOGGLE_HB_LOCK;
        let (_, state, status) = drive(base_record(), PlayerFacts::default(), local_input(unused));
        assert_eq!(status, 0);
        assert_eq!({ state.record.hb_locked }, 0);
    }

    #[test]
    fn the_channel_layout_is_80_bytes_and_the_world_input_grows_by_64() {
        assert_eq!(std::mem::size_of::<PlayerLocalCommand>(), 16);
        assert_eq!(std::mem::size_of::<PlayerLocalInput>(), 80);
        assert_eq!(std::mem::size_of::<PlayerLocalInput>() % 8, 0);
        // The 24-byte world input before decision 29 had reserved[4] (16 bytes) after moon_phase and cloud_alpha: 156 bytes.
        assert_eq!(std::mem::size_of::<PlayerWorldInput>(), 156 - 16 + 80);
    }

    fn drive_with_statics(record: PlayerRecord, facts: PlayerFacts, input: PlayerWorldInput, statics: PlayerStatics) -> (Vec<(u16, i32)>, Box<PlayerState>, i32) {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut state = Box::new(PlayerState { version: PLAYER_STATE_VERSION, entry: PLAYER_ENTRY_UPDATE, input, facts, statics, record, args: PlayerCommand { kind: PLAYER_ENTRY_UPDATE as u16, ..args(3) }, ..PlayerState::default() });
        let mut rng = UnifiedRandom::new(11);
        let mut seen = Vec::new();
        let mut host: Option<PlayerHostResult> = None;
        for _ in 0..200 {
            match run(&mut state, host.as_ref(), &ctx, &mut rng) {
                Ok(c) => {
                    let id = { c.ints }[0];
                    seen.push((c.kind, if c.kind == body::SEGMENT_NEXT { 0 } else { id }));
                    if c.kind == body::SEGMENT_NEXT || c.kind == PLAYER_CMD_DONE {
                        return (seen, state, 0);
                    }
                    host = Some(PlayerHostResult::default());
                }
                Err(e) => return (seen, state, e),
            }
        }
        (seen, state, PLAYER_ERR_BAD_STATE)
    }

    #[test]
    fn out_of_range_remote_player_returns_after_buffs_and_frame() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let mut r = base_record();
        r.position_x = 8.0; // tile 0: outside InWorld(.., 4)
        let (seen, state, status) = drive(r, PlayerFacts::default(), remote_input());
        assert_eq!(status, 0);
        let ids: Vec<i32> = seen.iter().map(|s| s.1).collect();
        // `PlayerFrame` runs as the nested entry 929: its services and the set-dust presentation take the place of CALL 89 (plan 72 10b-8).
        use super::super::u58_player_frame as pf;
        assert_eq!(
            ids,
            vec![SVC_HOST_TICKS, PLAYER_CALL_UPDATE_BUFFS, pf::PF_SVC_VISIBLE_ACCESSORIES, pf::PF_SVC_SET_MATCH, pf::PF_SVC_SET_MATCH, pf::PF_SVC_SET_MATCH, pf::PF_SVC_ARMOR_EFFECTS, pf::PF_SVC_SOUND_DUST, pf::PF_PRESENT_SET_DUST, pf::PF_SVC_FOOTBALL, 0]
        );
        assert_eq!(seen.last().unwrap().0, PLAYER_CMD_DONE);
        assert_eq!(({ state.record.out_of_range }, { state.waiting }), (1, PLAYER_CMD_DONE));
    }

    #[test]
    fn dead_player_returns_after_update_dead_and_caches() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let mut r = base_record();
        r.dead = 1;
        let (seen, _, status) = drive(r, PlayerFacts::default(), remote_input());
        assert_eq!(status, 0);
        let tail: Vec<i32> = seen.iter().rev().take(4).map(|s| s.1).collect();
        assert_eq!(tail, vec![0, PLAYER_CALL_UPDATE_PROJECTILE_CACHES, PLAYER_CALL_RESET_PROJECTILE_CACHES, PLAYER_CALL_DEAD_SUN_SCORCH_SOUND]); // UpdateDead runs as the nested entry 611: its last CALL stands where CALL 86 was
    }

    /// Step 1d part 7: UpdateTeleportVisuals' writes happen natively; the dust is the deferred payload.
    #[test]
    fn teleport_visual_write_splits_state_from_dust() {
        let mut r = base_record();
        // Style 0 with teleportTime 0.5: no state write but the decrement; the dust carries the time before it.
        r.teleport_time = 0.5;
        r.teleport_style = 0;
        assert_eq!(teleport_visual_write(&mut r), Some((0, 0.5, r.last_portal_color_index, r.last_teleport_pylon_style_used)));
        assert_eq!({ r.teleport_time }, 0.5 - 0.005);
        // Style 4 writes -0.02 first, and the dust carries the value after that write.
        r.teleport_time = 0.5;
        r.teleport_style = 4;
        r.last_portal_color_index = 3;
        let (style, time, portal, _) = teleport_visual_write(&mut r).expect("style 4 draws");
        assert_eq!((style, portal), (4, 3));
        assert_eq!(time, 0.5f32 - 0.02f32);
        assert_eq!({ r.teleport_time }, 0.5f32 - 0.02f32 - 0.005f32);
        // Styles 2 and 3 only write (0.005, then the decrement): no dust is deferred.
        for style in [2, 3] {
            r.teleport_time = 0.9;
            r.teleport_style = style;
            assert_eq!(teleport_visual_write(&mut r), None);
            assert_eq!({ r.teleport_time }, 0.005f32 - 0.005f32);
        }
        // Not above zero: the handler returns at once, nothing changes.
        r.teleport_time = 0.0;
        r.teleport_style = 0;
        assert_eq!(teleport_visual_write(&mut r), None);
        assert_eq!({ r.teleport_time }, 0.0);
    }

    #[test]
    fn mana_heat_draws_twice_and_yields_dust_in_order() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let mut r = base_record();
        r.mana_heat = 1.2;
        let (seen, _, status) = drive(r, PlayerFacts::default(), remote_input());
        assert_eq!(status, 0);
        // Remote player: num4 = 0.3; the same seed decides how many dust pairs are presented.
        let mut rng = UnifiedRandom::new(11);
        let expected = (0..2).filter(|_| next_float(&mut rng) * 6.0 < 0.3).count();
        assert_eq!(seen.iter().filter(|s| s.1 == PRES_MANA_HEAT_DUST).count(), expected);
    }

    #[test]
    fn local_fall_damage_hurts_after_the_input_call() {
        let _g = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let mut r = base_record();
        r.fall_start = 0; // 25 tiles fallen at y = 400
        let mut input = remote_input();
        input.my_player = 3;
        input.net_mode = 1;
        let (seen, state, status) = drive(r, PlayerFacts::default(), input);
        assert_eq!(status, 0, "{seen:?}");
        let ids: Vec<i32> = seen.iter().map(|s| s.1).collect();
        let read = ids.iter().position(|&x| x == PLAYER_CALL_READ_INPUT).unwrap();
        // num11 = 25 > 0: the cloud scan, then fall damage 0 (25 - 25) is not > 0: no Hurt.
        assert_eq!(ids[read + 1], SVC_FALL_CLOUD_SCAN);
        assert!(!ids.contains(&PLAYER_CALL_HURT_BY_OTHER));
        assert_eq!({ state.record.fall_start }, 25);
        let mut r = base_record();
        r.fall_start = -10;
        let (seen, _, _) = drive(r, PlayerFacts::default(), input);
        let ids: Vec<i32> = seen.iter().map(|s| s.1).collect();
        let scan = ids.iter().position(|&x| x == SVC_FALL_CLOUD_SCAN).unwrap();
        assert_eq!(ids[scan + 1], PLAYER_CALL_HURT_BY_OTHER);
    }

    #[test]
    fn no_native_grid_fails_cleanly() {
        let _g = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        // Another test may have left a grid; this only checks the error path when there is none.
        let empty = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner()).is_none();
        if empty {
            let (_, _, status) = drive(base_record(), PlayerFacts::default(), remote_input());
            assert_eq!(status, PLAYER_ERR_GRID);
        }
    }
}
