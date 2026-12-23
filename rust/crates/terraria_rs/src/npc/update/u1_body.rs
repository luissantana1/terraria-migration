//! ABI 30 unit 1 `body`: the `UpdateNPC` body (the skeleton of the tick). **Ported, admitted** (N30-002).
//!
//! Entries (npc/update.rs):
//! * entry 16 `UpdateNPC(int i)`
//!
//! Source: pristine NPC.cs 91548-91798 `UpdateNPC` (netOffset smoothing, the bottom-of-world strike of town NPCs, the buff
//! helper calls, the gravity application, gfxOffY easing, the extraValue dust, `immune[]` countdown, the friendly
//! hurt checks, the noTileCollide move, `SwitchTiles`), 92175-92254 `UpdateNPC_UpdateGravity` (inlined here; the
//! result is published to `NPC.gravity` with shared service 1 right where pristine writes it), 91814-91838
//! `SubAI_HandleTemporaryCatchableNPCPlayerInvulnerability` (private counter: CALL 30). Everything the body calls is a
//! CALL (`NPC_CALL_*`): the helpers of the other units (they come back native through their wrappers when admitted),
//! AI, FindFrame, the VFX/sound/light presentation, UpdateNetworkCode, CheckDialogue, TryPortalJumping, IdleSounds.
//!
//! Ids: presentation and service `npc_unit_id(1, 0..=999)` = 151000..=151999; the C# host side
//! is `csharp/common/PortDiag/NpcUnit1Body.cs` (`PresentationUnit1` / `ServiceUnit1`).
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 151000 | presentation | extraValue dust: `Dust.NewDust(position, width, height, i1, 0, 0, 254, default, 0.25f)`, velocity *= 0.1 (position already has netOffset added) |
//! | 151000 | service      | `DebugOptions.FakeNetOffset`: float_value = X, int_value = bits of Y |
//! | 151001 | service      | `NPC.travelNPC = true` (static) |
//! | 151002 | service      | SkipUpdateInUnsyncedTiles check at tile (i1, i2): bool = some probed `Main.tile` is null (or threw) |
//! | 151003 | service      | `StrikeNPCNoInteraction(9999, 0f, 0)` on this NPC (aiStyle 7 below the world) |
//! | 151004 | service      | `Collision.WetCollision(position, width, height)`: bool |
//! | 151005 | service      | the type-flag bits (`NPC_TYPE_*`) of the current type, after a blood-moon transform changed it |
//!
//! One pass, a phase per resume point (the phase is the label the next resume runs from). One native draw: the
//! extraValue dust roll. Locals across yields: `scratch[0]` = type at entry, `scratch[1]` = type flags,
//! `scratch_f[0]` = maxFallSpeed, `scratch_f[1]` = gravity (the value of the private static).

use super::*;

/// The whole unit is ported (the route admits all its entries).
pub const ADMITTED: bool = true;

pub const P_EXTRA_VALUE_DUST: i32 = npc_unit_id(NPC_UNIT_BODY, 0);
pub const S_FAKE_NET_OFFSET: i32 = npc_unit_id(NPC_UNIT_BODY, 0);
pub const S_SET_TRAVEL_NPC: i32 = npc_unit_id(NPC_UNIT_BODY, 1);
pub const S_UNSYNCED_TILES: i32 = npc_unit_id(NPC_UNIT_BODY, 2);
pub const S_STRIKE_SELF: i32 = npc_unit_id(NPC_UNIT_BODY, 3);
pub const S_WET_COLLISION: i32 = npc_unit_id(NPC_UNIT_BODY, 4);
pub const S_TYPE_FLAGS: i32 = npc_unit_id(NPC_UNIT_BODY, 5);

/// Per-entry admission: a finished entry may be admitted before the rest of the unit.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == NPC_ENTRY_UPDATE_NPC
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match state.args.kind as i32 {
        NPC_ENTRY_UPDATE_NPC => update_npc(state, host, ctx, rng),
        _ => Err(NPC_ERR_NOT_ADMITTED),
    }
}

// Resume labels (state.phase). 0 is the start; DONE_LABEL means DONE was yielded.
const L_START: u16 = 0;
const L_FAKE_NET_OFFSET: u16 = 1;
const L_ALT_TEXTURE: u16 = 2; // after CALL UpdateAltTexture
const L_TRAVEL: u16 = 3; // after the travelNPC service
const L_CAST_LIGHTS: u16 = 4; // CastLights done (or skipped): run TeleportVisuals
const L_TELEPORT: u16 = 5;
const L_CRITTER: u16 = 6;
const L_SYNC_TOWN: u16 = 7;
const L_STRIKE: u16 = 8; // after the bottom-of-world strike (or skipped): the unsynced-tiles check
const L_UNSYNCED: u16 = 9;
const L_BUFF_RESET: u16 = 10; // run CALL BuffFlagsReset
const L_BUFF_SET: u16 = 11;
const L_SOUL: u16 = 12;
const L_CLEAR: u16 = 13;
const L_DOTS: u16 = 14;
const L_VFX: u16 = 15;
const L_BLOOD: u16 = 16;
const L_TYPE_FLAGS: u16 = 17;
const L_GRAVITY_SET: u16 = 18;
const L_DEAD_NET: u16 = 19;
const L_PORTAL: u16 = 20;
const L_IDLE: u16 = 21;
const L_AI: u16 = 22;
const L_CATCHABLE: u16 = 23;
const L_DUST: u16 = 24;
const L_IMMUNE: u16 = 25; // immune countdown and the tile-loaded check
const L_TILE_LOADED: u16 = 26;
const L_GRAVITY_ZERO: u16 = 27;
const L_FALL: u16 = 28; // gravity application and the friendly hurt checks
const L_DROWNING: u16 = 29;
const L_LIFE_REGEN: u16 = 30;
const L_HURT_ALL: u16 = 31;
const L_HURT_BEES: u16 = 32;
const L_MOVE: u16 = 33; // UpdateCollision or the noTileCollide move
const L_WET: u16 = 34;
const L_SWITCH: u16 = 35; // SwitchTiles check
const L_SWITCH_DONE: u16 = 36;
const L_DIALOGUE: u16 = 37; // run CALL CheckDialogue
const L_FIND_FRAME: u16 = 38;
const L_TRAILS: u16 = 39;
const L_NET: u16 = 40;
const L_CHECK_ACTIVE: u16 = 41;
const L_FINISH: u16 = 42;
const L_DONE: u16 = 43;

fn yield_cmd(state: &mut NpcAiState, next: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = next;
    state.waiting = c.kind;
    Ok(c)
}

fn yield_call(state: &mut NpcAiState, next: u16, id: i32, a1: i32) -> Result<NpcCommand, i32> {
    let mut c = call(id);
    c.ints[1] = a1;
    yield_cmd(state, next, c)
}

fn yield_service(state: &mut NpcAiState, next: u16, id: i32, a1: i32, a2: i32, f0: f32) -> Result<NpcCommand, i32> {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = a1;
    c.ints[2] = a2;
    c.floats[0] = f0;
    yield_cmd(state, next, c)
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    yield_cmd(state, L_DONE, done_with(0, 0.0))
}

/// FNA `Vector2.Length()`: `(float)Math.Sqrt(X * X + Y * Y)`.
fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// FNA `Vector2.Normalize()`.
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)
}

/// The netOffset smoothing of a client (pristine 91563-91584), once `FakeNetOffset` is known to be zero.
fn smooth_net_offset(r: &mut NpcRecord, range: i32) {
    let (mut ox, mut oy) = (r.net_offset_x, r.net_offset_y);
    if ox == 0.0 && oy == 0.0 {
        return;
    }
    let mut num = 2.0f32;
    let num2 = range as f32;
    let mut num3 = length(ox, oy);
    if num3 > num2 {
        (ox, oy) = normalize(ox, oy);
        ox *= num2;
        oy *= num2;
        num3 = length(ox, oy);
    }
    num += num3 / num2 * num;
    let (vx, vy) = normalize(ox, oy);
    let (vx, vy) = (vx * num, vy * num);
    ox -= vx;
    oy -= vy;
    if length(ox, oy) < num {
        ox *= 0.0;
        oy *= 0.0;
    }
    if r.town_npc != 0 {
        let hx = r.home_tile_x.wrapping_mul(16).wrapping_add(8).wrapping_sub(r.width / 2) as f32;
        let hy = r.home_tile_y.wrapping_mul(16).wrapping_sub(r.height) as f32 - 0.1f32;
        let (dx, dy) = (r.position_x - hx, r.position_y - hy);
        if (((dx * dx + dy * dy) as f64).sqrt() as f32) < 1.0 {
            ox *= 0.0;
            oy *= 0.0;
        }
    }
    r.net_offset_x = ox;
    r.net_offset_y = oy;
}

/// `UpdateNPC_UpdateGravity(out maxFallSpeed)` (pristine 92175): (gravity, maxFallSpeed); clamps velocity.Y.
fn update_gravity(r: &mut NpcRecord, input: &NpcAiInput) -> (f32, f32) {
    let mut max_fall = 10.0f32;
    let mut g = 0.3f32;
    let ai = r.ai;
    let t = r.npc_type;
    if t == 258 {
        g = 0.1;
        if r.velocity_y > 3.0 {
            r.velocity_y = 3.0;
        }
    } else if t == 425 && ai[2] == 1.0 {
        g = 0.1;
    } else if (t == 576 || t == 577) && ai[0] > 0.0 && ai[1] == 2.0 {
        g = 0.45;
        if r.velocity_y > 32.0 {
            r.velocity_y = 32.0;
        }
    } else if t == 427 && ai[2] == 1.0 {
        g = 0.1;
        if r.velocity_y > 4.0 {
            r.velocity_y = 4.0;
        }
    } else if t == 426 {
        g = 0.1;
        if r.velocity_y > 3.0 {
            r.velocity_y = 3.0;
        }
    } else if t == 541 {
        g = 0.0;
    } else if r.ai_style == 7 && ai[0] == 25.0 {
        g = 0.0;
    }
    let mut num = input.max_tiles_x as f32 / 4200.0f32;
    num *= num;
    let mut num2 = ((r.position_y / 16.0f32 - (60.0f32 + 10.0f32 * num)) as f64 / (input.world_surface / 6.0)) as f32;
    if (num2 as f64) < 0.25 {
        num2 = 0.25;
    }
    if num2 > 1.0 {
        num2 = 1.0;
    }
    g *= num2;
    if r.wet != 0 {
        if r.shimmer_wet != 0 {
            g = 0.15;
            max_fall = 5.5;
        } else if r.honey_wet != 0 {
            g = 0.1;
            max_fall = 4.0;
        } else {
            g = 0.2;
            max_fall = 7.0;
        }
    }
    (g, max_fall)
}

fn tile_center(r: &NpcRecord) -> (i32, i32) {
    ((r.position_x + (r.width / 2) as f32) as i32 / 16, (r.position_y + (r.height / 2) as f32) as i32 / 16)
}

/// `UpdateNPC(int i)` (pristine NPC.cs 91548).
fn update_npc(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (L_START, None) => {}
        (p, Some(_)) if p > L_START && p < L_DONE => {}
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let input = ctx.input;
    let i = state.args.ints[0];
    let mut at = state.phase;
    let mut h = host;
    loop {
        match at {
            L_START => {
                state.scratch[0] = state.record.npc_type;
                state.scratch[1] = input.type_flags as i32;
                let r = &mut state.record;
                r.who_am_i = i;
                if r.active == 0 {
                    return finish(state);
                }
                let flags = input.type_flags;
                let ai0 = { r.ai }[0];
                if input.net_mode == 2
                    || input.off_set_delay_time > 0
                    || input.multiplayer_npc_smoothing_range <= 0
                    || flags & NPC_TYPE_NO_MP_SMOOTHING_BY_TYPE != 0
                    || flags & NPC_TYPE_NO_MP_SMOOTHING_BY_AI != 0
                    || (r.town_npc != 0 && ai0 == 25.0)
                {
                    r.net_offset_x *= 0.0;
                    r.net_offset_y *= 0.0;
                    return yield_call(state, L_ALT_TEXTURE, NPC_CALL_UPDATE_ALT_TEXTURE, 0);
                }
                return yield_service(state, L_FAKE_NET_OFFSET, S_FAKE_NET_OFFSET, 0, 0, 0.0);
            }
            L_FAKE_NET_OFFSET => {
                let hr = h.take().ok_or(NPC_ERR_BAD_STATE)?;
                let fx = hr.float_value;
                let fy = f32::from_bits(hr.int_value as u32);
                let r = &mut state.record;
                if fx != 0.0 || fy != 0.0 {
                    r.net_offset_x = fx;
                    r.net_offset_y = fy;
                } else {
                    smooth_net_offset(r, input.multiplayer_npc_smoothing_range);
                }
                return yield_call(state, L_ALT_TEXTURE, NPC_CALL_UPDATE_ALT_TEXTURE, 0);
            }
            L_ALT_TEXTURE => {
                if state.record.npc_type == 368 {
                    return yield_service(state, L_TRAVEL, S_SET_TRAVEL_NPC, 0, 0, 0.0);
                }
                at = L_TRAVEL;
            }
            L_TRAVEL => {
                if input.net_mode != 2 {
                    return yield_call(state, L_CAST_LIGHTS, NPC_CALL_CAST_LIGHTS, 0);
                }
                at = L_CAST_LIGHTS;
            }
            // 10b-10d: these four CALLs are skipped when the method would return at its first test.
            L_CAST_LIGHTS => {
                if state.record.teleport_time > 0.0 {
                    return yield_call(state, L_TELEPORT, NPC_CALL_TELEPORT_VISUALS, 0);
                }
                at = L_TELEPORT;
            }
            L_TELEPORT => {
                if input.net_mode != 2 {
                    return yield_call(state, L_CRITTER, NPC_CALL_CRITTER_SOUNDS, 0);
                }
                at = L_CRITTER;
            }
            L_CRITTER => {
                let r = &mut state.record;
                if r.look_for_home_timeout > 0 {
                    r.look_for_home_timeout -= 1;
                }
                return yield_call(state, L_SYNC_TOWN, NPC_CALL_SYNC_UNIQUE_TOWN_DATA, i);
            }
            L_SYNC_TOWN => {
                let r = &state.record;
                if r.ai_style == 7 && r.position_y > input.bottom_world - 640.0f32 + r.height as f32 && input.net_mode != 1 {
                    return yield_service(state, L_STRIKE, S_STRIKE_SELF, 0, 0, 0.0);
                }
                at = L_STRIKE;
            }
            L_STRIKE => {
                if input.net_mode == 1 && input.type_flags & NPC_TYPE_SKIP_UPDATE_UNSYNCED != 0 {
                    let (x, y) = tile_center(&state.record);
                    return yield_service(state, L_UNSYNCED, S_UNSYNCED_TILES, x, y, 0.0);
                }
                at = L_BUFF_RESET;
            }
            L_UNSYNCED => {
                let hr = h.take().ok_or(NPC_ERR_BAD_STATE)?;
                if hr.bool_value != 0 {
                    return finish(state);
                }
                at = L_BUFF_RESET;
            }
            L_BUFF_RESET => return yield_call(state, L_BUFF_SET, NPC_CALL_BUFF_FLAGS_RESET, 0),
            L_BUFF_SET => return yield_call(state, L_SOUL, NPC_CALL_BUFF_SET_FLAGS, 1),
            L_SOUL => return yield_call(state, L_CLEAR, NPC_CALL_SOUL_DRAIN, 0),
            L_CLEAR => return yield_call(state, L_DOTS, NPC_CALL_BUFF_CLEAR_EXPIRED, 0),
            L_DOTS => return yield_call(state, L_VFX, NPC_CALL_BUFF_APPLY_DOTS, 0),
            L_VFX => return yield_call(state, L_BLOOD, NPC_CALL_BUFF_APPLY_VFX, 0),
            L_BLOOD => return yield_call(state, L_TYPE_FLAGS, NPC_CALL_BLOOD_MOON, 0),
            L_TYPE_FLAGS => {
                // A blood-moon transformation changes the type: refresh the type flags the rest of the body reads.
                if let Some(hr) = h.take() {
                    if state.waiting == NPC_CMD_SERVICE {
                        state.scratch[1] = hr.int_value;
                        state.scratch[0] = state.record.npc_type;
                    }
                }
                if state.record.npc_type != state.scratch[0] {
                    return yield_service(state, L_TYPE_FLAGS, S_TYPE_FLAGS, 0, 0, 0.0);
                }
                let (g, max_fall) = update_gravity(&mut state.record, input);
                state.scratch_f[0] = max_fall;
                state.scratch_f[1] = g;
                return yield_service(state, L_GRAVITY_SET, NPC_SERVICE_SET_GRAVITY, 0, 0, g);
            }
            L_GRAVITY_SET => {
                let r = &mut state.record;
                if r.sound_delay > 0 {
                    r.sound_delay -= 1;
                }
                if r.life <= 0 {
                    r.active = 0;
                    return yield_call(state, L_DEAD_NET, NPC_CALL_UPDATE_NETWORK_CODE, i);
                }
                r.old_target = r.target;
                r.old_direction = r.direction;
                r.old_direction_y = r.direction_y;
                let num6 = 1.0f32 + r.velocity_x.abs() / 3.0f32;
                if r.gfx_off_y > 0.0 {
                    r.gfx_off_y -= num6 * r.step_speed;
                    if r.gfx_off_y < 0.0 {
                        r.gfx_off_y = 0.0;
                    }
                } else if r.gfx_off_y < 0.0 {
                    r.gfx_off_y += num6 * r.step_speed;
                    if r.gfx_off_y > 0.0 {
                        r.gfx_off_y = 0.0;
                    }
                }
                if r.gfx_off_y > 16.0 {
                    r.gfx_off_y = 16.0;
                }
                if r.gfx_off_y < -16.0 {
                    r.gfx_off_y = -16.0;
                }
                // TryPortalJumping()'s condition.
                if state.record.town_npc != 0 && input.net_mode != 1 {
                    return yield_call(state, L_PORTAL, NPC_CALL_TRY_PORTAL_JUMPING, 0);
                }
                at = L_PORTAL;
            }
            L_DEAD_NET => {
                let r = &mut state.record;
                r.net_update = 0;
                r.just_hit = 0;
                return finish(state);
            }
            L_PORTAL => return yield_call(state, L_IDLE, NPC_CALL_IDLE_SOUNDS, 0),
            L_IDLE => return yield_call(state, L_AI, NPC_CALL_AI, 0),
            L_AI => return yield_call(state, L_CATCHABLE, NPC_CALL_CATCHABLE_IMMUNITY, 0),
            L_CATCHABLE => {
                let r = &mut state.record;
                if input.net_mode != 2 && r.extra_value > 0 {
                    let mut num7 = 244;
                    let mut num8 = 30.0f32;
                    if r.extra_value >= 1_000_000 {
                        num7 = 247;
                        num8 *= 0.25;
                    } else if r.extra_value >= 10_000 {
                        num7 = 246;
                        num8 *= 0.5;
                    } else if r.extra_value >= 100 {
                        num7 = 245;
                        num8 *= 0.75;
                    }
                    if rng.next_max(num8 as i32).map_err(|_| NPC_ERR_RNG)? == 0 {
                        r.position_x += r.net_offset_x;
                        r.position_y += r.net_offset_y;
                        let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                        c.ints[0] = P_EXTRA_VALUE_DUST;
                        c.ints[1] = num7;
                        return yield_cmd(state, L_DUST, c);
                    }
                }
                at = L_IMMUNE;
            }
            L_DUST => {
                let r = &mut state.record;
                r.position_x -= r.net_offset_x;
                r.position_y -= r.net_offset_y;
                at = L_IMMUNE;
            }
            L_IMMUNE => {
                let r = &mut state.record;
                let mut immune = r.immune;
                for v in immune.iter_mut() {
                    if *v > 0 {
                        *v -= 1;
                    }
                }
                r.immune = immune;
                if r.no_gravity == 0 && r.no_tile_collide == 0 {
                    let (x, y) = tile_center(r);
                    let mut c = call(NPC_CALL_IS_TILE_LOADED);
                    c.ints[1] = x;
                    c.ints[2] = y;
                    return yield_cmd(state, L_TILE_LOADED, c);
                }
                at = L_FALL;
            }
            L_TILE_LOADED => {
                let hr = h.take().ok_or(NPC_ERR_BAD_STATE)?;
                if hr.bool_value == 0 {
                    state.scratch_f[1] = 0.0;
                    let r = &mut state.record;
                    r.velocity_x = 0.0;
                    r.velocity_y = 0.0;
                    return yield_service(state, L_GRAVITY_ZERO, NPC_SERVICE_SET_GRAVITY, 0, 0, 0.0);
                }
                at = L_FALL;
            }
            L_GRAVITY_ZERO => at = L_FALL,
            L_FALL => {
                let (max_fall, g) = (state.scratch_f[0], state.scratch_f[1]);
                let flags = state.scratch[1] as u32;
                let r = &mut state.record;
                if r.no_gravity == 0 {
                    r.velocity_y += g;
                    if r.velocity_y > max_fall {
                        r.velocity_y = max_fall;
                    }
                }
                if (r.velocity_x as f64) < 0.005 && (r.velocity_x as f64) > -0.005 {
                    r.velocity_x = 0.0;
                }
                if input.net_mode != 1 && r.npc_type != 37 && (r.friendly != 0 || flags & NPC_TYPE_TAKES_DAMAGE_FROM_HOSTILES != 0) {
                    if r.town_npc != 0 {
                        return yield_call(state, L_DROWNING, NPC_CALL_CHECK_DROWNING, 0);
                    }
                    at = L_DROWNING;
                } else {
                    at = L_HURT_ALL;
                }
            }
            L_DROWNING => return yield_call(state, L_LIFE_REGEN, NPC_CALL_CHECK_LIFE_REGEN, 0),
            L_LIFE_REGEN => return yield_call(state, L_HURT_ALL, NPC_CALL_HURT_BY_OTHER_NPCS, 0),
            L_HURT_ALL => {
                let flags = state.scratch[1] as u32;
                let r = &state.record;
                let ai1 = { r.ai }[1];
                if input.net_mode != 1
                    && input.world_flags & NPC_WORLD_BEES_FOUND != 0
                    && flags & NPC_TYPE_CAN_BE_HURT_BY_BEES != 0
                    && (r.npc_type != 1 || (ai1 != 1124.0 && ai1 != 1125.0))
                {
                    return yield_call(state, L_HURT_BEES, NPC_CALL_HURT_BY_OTHER_NPCS, 1);
                }
                at = L_HURT_BEES;
            }
            L_HURT_BEES => at = L_MOVE,
            L_MOVE => {
                let r = &mut state.record;
                if r.no_tile_collide == 0 {
                    return yield_call(state, L_SWITCH, NPC_CALL_UPDATE_COLLISION, 0);
                }
                r.old_position_x = r.position_x;
                r.old_position_y = r.position_y;
                r.old_direction = r.direction;
                r.position_x += r.velocity_x;
                r.position_y += r.velocity_y;
                return yield_service(state, L_WET, S_WET_COLLISION, 0, 0, 0.0);
            }
            L_WET => {
                let hr = h.take().ok_or(NPC_ERR_BAD_STATE)?;
                if hr.bool_value != 0 {
                    return yield_call(state, L_SWITCH, NPC_CALL_REMOVE_WATER_PERISHABLE, 0);
                }
                at = L_SWITCH;
            }
            L_SWITCH => {
                let r = &state.record;
                if input.net_mode != 1 && r.no_tile_collide == 0 && r.life_max > 1 {
                    return yield_call(state, L_SWITCH_DONE, NPC_CALL_SWITCH_TILES, 0);
                }
                at = L_DIALOGUE;
            }
            L_SWITCH_DONE => {
                let hr = h.take().ok_or(NPC_ERR_BAD_STATE)?;
                let r = &mut state.record;
                let t = r.npc_type;
                if hr.bool_value != 0
                    && matches!(t, 46 | 148 | 149 | 303 | 361 | 362 | 364 | 366 | 367 | 442..=448 | 602 | 608 | 614 | 687)
                {
                    let mut ai = r.ai;
                    ai[0] = 1.0;
                    ai[1] = 400.0;
                    ai[2] = 0.0;
                    r.ai = ai;
                }
                at = L_DIALOGUE;
            }
            L_DIALOGUE => {
                if input.net_mode != 2 {
                    return yield_call(state, L_FIND_FRAME, NPC_CALL_CHECK_DIALOGUE, 0);
                }
                at = L_FIND_FRAME;
            }
            L_FIND_FRAME => {
                // NPC_FRAME_SIM=1: the types of frame_sim (the gameplay part of FindFrame) run natively; every other type,
                // and 656 (its cross-NPC localAI write is not ported), keeps the managed FindFrame call.
                let (npc_type, ai_style) = (state.record.npc_type, state.record.ai_style);
                if crate::npc::frame_sim::enabled() && crate::npc::frame_sim::covers(npc_type, ai_style) {
                    let tick = ctx.input.game_update_count;
                    crate::npc::frame_sim::dump("before", tick, &state.record);
                    let step = crate::npc::frame_sim::apply(&mut state.record);
                    crate::npc::frame_sim::dump("after", tick, &state.record);
                    if step {
                        let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                        c.ints[0] = crate::npc::frame_sim::P_DEERCLOPS_STEP;
                        return yield_cmd(state, L_TRAILS, c);
                    }
                    at = L_TRAILS;
                } else {
                    return yield_call(state, L_TRAILS, NPC_CALL_FIND_FRAME, 0);
                }
            }
            L_TRAILS => return yield_call(state, L_NET, NPC_CALL_UPDATE_TRAILS, 0),
            L_NET => return yield_call(state, L_CHECK_ACTIVE, NPC_CALL_UPDATE_NETWORK_CODE, i),
            L_CHECK_ACTIVE => return yield_call(state, L_FINISH, NPC_CALL_CHECK_ACTIVE, 0),
            L_FINISH => {
                let r = &mut state.record;
                r.net_update = 0;
                r.just_hit = 0;
                return finish(state);
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc() -> NpcRecord {
        NpcRecord { active: 1, life: 50, life_max: 50, npc_type: 1, ai_style: 1, width: 20, height: 20, position_x: 1600.0, position_y: 3200.0, step_speed: 1.0, ..NpcRecord::default() }
    }

    fn input() -> NpcAiInput {
        NpcAiInput { net_mode: 0, max_tiles_x: 4200, max_tiles_y: 1200, world_surface: 300.0, bottom_world: 19200.0, multiplayer_npc_smoothing_range: 300, ..NpcAiInput::default() }
    }

    fn args(i: i32) -> NpcCommand {
        let mut a = NpcCommand::default();
        a.ints[0] = i;
        a
    }

    /// Drive the entry to DONE, answering every command with `answer`; returns the commands seen and the final state.
    fn drive(record: NpcRecord, input: NpcAiInput, answer: impl Fn(&NpcCommand) -> (i32, f32, u8)) -> (Vec<NpcCommand>, NpcAiState) {
        let (status, mut state, mut command) = super::super::tests::run_entry(NPC_ENTRY_UPDATE_NPC, args(7), record, input);
        assert_eq!(status, 0);
        let (ps, ns) = (vec![NpcPlayer::default(); PLAYER_SLOTS], vec![NpcPeer::default(); NPC_SLOTS]);
        let mut seen = vec![];
        while { command.kind } != NPC_CMD_DONE {
            seen.push(command);
            assert!(seen.len() < 100);
            let (iv, fv, bv) = answer(&command);
            let host = NpcHostResult { int_value: iv, float_value: fv, bool_value: bv, rng: state.rng, record: state.record, record_changed: 1, ..NpcHostResult::default() };
            let mut next = NpcAiState::default();
            assert_eq!(trs_npc_update_resume(&state, &host, ps.as_ptr(), 255, ns.as_ptr(), 200, &mut next, &mut command), 0);
            state = next;
        }
        (seen, state)
    }

    fn calls(seen: &[NpcCommand]) -> Vec<i32> {
        seen.iter().filter(|c| { c.kind } == NPC_CMD_CALL).map(|c| { c.ints }[0]).collect()
    }

    #[test]
    fn inactive_finishes_at_once_with_who_am_i() {
        let (status, state, command) = super::super::tests::run_entry(NPC_ENTRY_UPDATE_NPC, args(9), NpcRecord::default(), input());
        assert_eq!(status, 0);
        assert_eq!({ command.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.who_am_i }, 9);
    }

    #[test]
    fn full_tick_calls_in_pristine_order_and_falls() {
        let (seen, state) = drive(npc(), input(), |c| if { c.kind } == NPC_CMD_CALL && { c.ints }[0] == NPC_CALL_IS_TILE_LOADED { (1, 0.0, 1) } else { (0, 0.0, 0) });
        assert_eq!(
            calls(&seen),
            vec![
                NPC_CALL_UPDATE_ALT_TEXTURE,
                NPC_CALL_CAST_LIGHTS,
                NPC_CALL_CRITTER_SOUNDS,
                NPC_CALL_SYNC_UNIQUE_TOWN_DATA,
                NPC_CALL_BUFF_FLAGS_RESET,
                NPC_CALL_BUFF_SET_FLAGS,
                NPC_CALL_SOUL_DRAIN,
                NPC_CALL_BUFF_CLEAR_EXPIRED,
                NPC_CALL_BUFF_APPLY_DOTS,
                NPC_CALL_BUFF_APPLY_VFX,
                NPC_CALL_BLOOD_MOON,
                NPC_CALL_IDLE_SOUNDS,
                NPC_CALL_AI,
                NPC_CALL_CATCHABLE_IMMUNITY,
                NPC_CALL_IS_TILE_LOADED,
                NPC_CALL_UPDATE_COLLISION,
                NPC_CALL_SWITCH_TILES,
                NPC_CALL_CHECK_DIALOGUE,
                NPC_CALL_FIND_FRAME,
                NPC_CALL_UPDATE_TRAILS,
                NPC_CALL_UPDATE_NETWORK_CODE,
                NPC_CALL_CHECK_ACTIVE,
            ]
        );
        // Gravity: 0.3 scaled by depth (y = 200 tiles: (200 - 70) / 50 > 1, so 1).
        let gravity = seen.iter().find(|c| { c.kind } == NPC_CMD_SERVICE && { c.ints }[0] == NPC_SERVICE_SET_GRAVITY).unwrap();
        assert_eq!({ gravity.floats }[0], 0.3);
        assert_eq!({ state.record.velocity_y }, 0.3);
        assert_eq!({ state.record.who_am_i }, 7);
    }

    #[test]
    fn teleport_portal_critter_and_dialogue_calls_run_only_past_their_first_test() {
        let host = |c: &NpcCommand| if { c.kind } == NPC_CMD_CALL && { c.ints }[0] == NPC_CALL_IS_TILE_LOADED { (1, 0.0, 1) } else { (0, 0.0, 0) };
        let mut r = npc();
        r.teleport_time = 0.5;
        r.town_npc = 1;
        let (seen, _) = drive(r, input(), host);
        assert!(calls(&seen).contains(&NPC_CALL_TELEPORT_VISUALS) && calls(&seen).contains(&NPC_CALL_TRY_PORTAL_JUMPING));
        let mut inp = input();
        inp.net_mode = 1;
        let (seen, _) = drive(r, inp, host);
        assert!(!calls(&seen).contains(&NPC_CALL_TRY_PORTAL_JUMPING) && calls(&seen).contains(&NPC_CALL_CHECK_DIALOGUE));
        inp.net_mode = 2;
        let (seen, _) = drive(r, inp, host);
        assert!(!calls(&seen).contains(&NPC_CALL_CRITTER_SOUNDS) && !calls(&seen).contains(&NPC_CALL_CHECK_DIALOGUE));
        assert!(calls(&seen).contains(&NPC_CALL_TRY_PORTAL_JUMPING));
    }

    #[test]
    fn dead_npc_deactivates_and_syncs() {
        let mut r = npc();
        r.life = 0;
        r.just_hit = 1;
        let (seen, state) = drive(r, input(), |_| (0, 0.0, 0));
        assert_eq!(*calls(&seen).last().unwrap(), NPC_CALL_UPDATE_NETWORK_CODE);
        assert_eq!(({ state.record.active }, { state.record.just_hit }), (0, 0));
    }

    #[test]
    fn unloaded_tile_zeroes_gravity_and_velocity() {
        let mut r = npc();
        r.velocity_x = 2.0;
        let (seen, state) = drive(r, input(), |_| (0, 0.0, 0));
        let sets: Vec<f32> = seen.iter().filter(|c| { c.kind } == NPC_CMD_SERVICE && { c.ints }[0] == NPC_SERVICE_SET_GRAVITY).map(|c| { c.floats }[0]).collect();
        assert_eq!(sets, vec![0.3, 0.0]);
        assert_eq!(({ state.record.velocity_x }, { state.record.velocity_y }), (0.0, 0.0));
    }

    #[test]
    fn no_tile_collide_moves_and_asks_wet() {
        let mut r = npc();
        r.no_tile_collide = 1;
        r.no_gravity = 1;
        r.velocity_x = 1.5;
        r.immune = [3; NPC_IMMUNE_SLOTS];
        let (seen, state) = drive(r, input(), |c| if { c.kind } == NPC_CMD_SERVICE && { c.ints }[0] == S_WET_COLLISION { (1, 0.0, 1) } else { (0, 0.0, 0) });
        assert!(calls(&seen).contains(&NPC_CALL_REMOVE_WATER_PERISHABLE));
        assert!(!calls(&seen).contains(&NPC_CALL_SWITCH_TILES));
        assert_eq!({ state.record.position_x }, 1601.5);
        assert_eq!({ state.record.immune }[255], 2);
    }

    #[test]
    fn net_offset_smoothing_and_extra_value_dust() {
        let mut r = npc();
        r.net_offset_x = 10.0;
        r.extra_value = 50;
        let (seen, state) = drive(r, input(), |_| (0, 0.0, 0));
        assert_eq!({ seen[0].ints }[0], S_FAKE_NET_OFFSET);
        // num = 2 + 10/300*2; 10 - num.
        let num = 2.0f32 + 10.0f32 / 300.0 * 2.0;
        assert_eq!({ state.record.net_offset_x }, 10.0 - num);
        // The dust draw is native; the position is restored after the presentation.
        assert_eq!({ state.record.position_x }, 1600.0);
    }

    #[test]
    fn server_skips_lights_and_zeroes_net_offset() {
        let mut r = npc();
        r.net_offset_y = 4.0;
        let mut inp = input();
        inp.net_mode = 2;
        let (seen, state) = drive(r, inp, |_| (1, 0.0, 1));
        assert!(!calls(&seen).contains(&NPC_CALL_CAST_LIGHTS));
        assert_eq!({ state.record.net_offset_y }, 0.0);
    }

    #[test]
    fn unchanged_type_needs_no_flag_refresh() {
        let (seen, _) = drive(npc(), input(), |c| {
            (0, 0.0, if { c.kind } == NPC_CMD_CALL && { c.ints }[0] == NPC_CALL_IS_TILE_LOADED { 1 } else { 0 })
        });
        assert!(!seen.iter().any(|c| { c.kind } == NPC_CMD_SERVICE && { c.ints }[0] == S_TYPE_FLAGS));
    }

    #[test]
    fn only_update_npc_is_admitted() {
        assert!(admits(NPC_ENTRY_UPDATE_NPC));
        assert!(!admits(17));
    }
}
