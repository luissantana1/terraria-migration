//! NPC AI style 5 (N28-004): `NPC.AI_005_EaterOfSouls` (pristine NPC.cs 50840): the flying homers -- 5 (servant of
//! Cthulhu), 6 and 173 (eater of souls, crimera), 23 (meteor head), 42/176/231..235 (hornets), 94 (corruptor), 139
//! (probe), 205 (moth), 210/211 (bees), 252 (parrot), 619 (blood squid).
//!
//! Phases (locals that survive a yield are in the scratch slots, see `Saved`):
//!   0  targeting: bees ask the host for `NPCUtils.TargetClosestNonBees` (service 500) -> 1; the rest `TargetClosest`.
//!   1  blood squid (619): day push, `position += netOffset`, the spawn burst (presentation 500) -> 2.
//!   2  619: fade-in, the fade dust (presentation 501) -> 3.
//!   3  619: `position -= netOffset`; the probe asks for `NPC.IsMechQueenUp` (service 501) -> 4.
//!   4  target data, speeds, the homing vector, the wobble; movement, or the probe's ride on the mech queen (service
//!      502) -> 5.
//!   5  rotation; the probe's laser (service 503) -> 6.
//!   6  the probe's light (presentation 502) -> 7.
//!   7  the probe's rotation; wall bounce; dust (presentations 503/504 inside the netOffset shift -> 8, 505 -> 9).
//!   8  `position -= netOffset` -> 9.
//!   9  water; hornets: the stinger sound (presentation 506) -> 10.
//!   10 hornets: charge draws; the player idle check (service 504) -> 11.
//!   11 hornets: fire (service 505: the stinger with timeLeft 300) -> 20 (ai[1] = 101) -> 12.
//!   12 the probe's dash and mech queen leash; `AnyNPCs(13)` for the getGoodWorld eater (service 506) -> 13.
//!   13 the eater's vile spit (SPAWN_NPC 666) -> 21 -> 14.
//!   14 the corruptor's vile spit (SPAWN_NPC 112) -> 22 -> 15.
//!   15 the blood squid's dash and shot (SPAWN_PROJECTILE 811) -> 16.
//!   16 daytime despawn, net update; done.
//!
//! Ids:
//!   presentation 500  619 spawn burst: 35 x `Dust.NewDustDirect(position, w, h, 5)` (scale/fadeIn draws, + velocity * 0.5).
//!   presentation 501  619 fade dust: 2 x the same with + velocity * 0.3.
//!   presentation 502  the probe's light: `WorldGen.InWorld && !SolidTile` at its centre tile -> `Lighting.AddLight`.
//!   presentation 503  619 trail dust: `Dust.NewDust(position, w, h, 5, v * 0.2, alpha 100)`, velocity * 0.5.
//!   presentation 504  trail dust of dust type i1 (18 or 5) with the NPC's colour and scale.
//!   presentation 505  the plain eye dust (type 5), no netOffset shift.
//!   presentation 506  `SoundID.Item17` at the position.
//!   service 500  `NPCUtils.TargetClosestNonBees(npc)`, then refreshes the target NPC's peer row.
//!   service 501  `NPC.IsMechQueenUp` -> bool_value.
//!   service 502  the probe's ride block (the `IsMechQueenUp` arm of `type == 139 && ai[3] != 0`), run by the host.
//!   service 503  the probe's laser: `NewProjectile(f0, f1, f2, f3, 84, GetAttackDamage_ForProjectiles(25, 22), 0, myPlayer)`.
//!   service 504  `Main.player[target]` idle: `stealth == 0f && itemAnimation == 0` -> bool_value.
//!   service 505  the hornet stinger: `NewProjectile(f0, f1, f2, f3, 55, i1, 0, myPlayer)`, then its `timeLeft = 300`.
//!   service 506  `NPC.AnyNPCs(13)` -> bool_value.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const PRESENTATION_SQUID_BURST: i32 = npc_family_id(5, 0);
pub const PRESENTATION_SQUID_FADE: i32 = npc_family_id(5, 1);
pub const PRESENTATION_PROBE_LIGHT: i32 = npc_family_id(5, 2);
pub const PRESENTATION_SQUID_DUST: i32 = npc_family_id(5, 3);
pub const PRESENTATION_TRAIL_DUST: i32 = npc_family_id(5, 4);
pub const PRESENTATION_PLAIN_DUST: i32 = npc_family_id(5, 5);
pub const PRESENTATION_STINGER_SOUND: i32 = npc_family_id(5, 6);
pub const SERVICE_TARGET_NON_BEES: i32 = npc_family_id(5, 0);
pub const SERVICE_MECH_QUEEN_UP: i32 = npc_family_id(5, 1);
pub const SERVICE_PROBE_RIDE: i32 = npc_family_id(5, 2);
pub const SERVICE_PROBE_LASER: i32 = npc_family_id(5, 3);
pub const SERVICE_PLAYER_IDLE: i32 = npc_family_id(5, 4);
pub const SERVICE_STINGER: i32 = npc_family_id(5, 5);
pub const SERVICE_ANY_EOW: i32 = npc_family_id(5, 6);

const FLAG_DEAD: i32 = 1; // `flag`: the target player is dead
const FLAG_IN_RANGE: i32 = 2; // `flag2`: AI_GlobalFiringDistanceCheck
const FLAG_FAR: i32 = 4; // `flag3`: farther than 600
const FLAG_MECH_QUEEN: i32 = 8; // IsMechQueenUp (probe only)

/// `NPCAimedTarget` (kind 0 none, 1 player, 2 NPC).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Aimed {
    kind: i32,
    x: f32,
    y: f32,
    w: i32,
    h: i32,
    vx: f32,
    vy: f32,
}

impl Aimed {
    /// `Position + Size / 2f` (FNA reciprocal division).
    fn center(&self) -> (f32, f32) {
        (self.x + fna_div(self.w as f32, 2.0), self.y + fna_div(self.h as f32, 2.0))
    }
}

/// `NPC.GetTargetData()`.
fn target_data(r: &NpcRecord, ctx: &NpcContext) -> Result<Aimed, i32> {
    if !has_valid_target(r, ctx) {
        return Ok(Aimed::default());
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        let n = ctx.npc(r.translated_target_index()).ok_or(NPC_ERR_TABLE)?;
        return Ok(Aimed { kind: 2, x: n.position_x, y: n.position_y, w: n.width, h: n.height, vx: n.velocity_x, vy: n.velocity_y });
    }
    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    Ok(Aimed { kind: 1, x: p.position_x, y: p.position_y, w: p.width, h: p.height, vx: p.velocity_x, vy: p.velocity_y })
}

/// `NPC.AI_GlobalFiringDistanceCheck`: the shooter inside the max world view (1920 x 1200) around the target, shrunk
/// by 50 on every side.
fn firing_distance_ok(shoot: (f32, f32), target: (f32, f32)) -> bool {
    let (tx, ty) = (target.0 as i32, target.1 as i32);
    let (x, y, w, h) = (tx - 1920 / 2 + 50, ty - 1200 / 2 + 50, 1920 - 100, 1200 - 100);
    let (px, py) = (shoot.0 as i32, shoot.1 as i32);
    x <= px && px < x + w && y <= py && py < y + h
}

fn can_hit_aimed(r: &NpcRecord, t: &Aimed) -> Result<bool, i32> {
    can_hit_points(r.position_x, r.position_y, r.width, r.height, t.x, t.y, t.w, t.h)
}

/// The locals of the main block, kept in the scratch slots across yields.
#[derive(Clone, Copy, Debug, Default)]
struct Saved {
    flags: i32,
    num2: f32,
    num4: f32,
    num5: f32,
    vector_x: f32,
    vector_y: f32,
    aimed: Aimed,
}

impl Saved {
    fn store(&self, s: &mut NpcAiState) {
        s.scratch[0] = self.flags;
        s.scratch_f = [self.num2, self.num4, self.num5, self.vector_x];
        let a = self.aimed;
        s.extra = [self.vector_y.to_bits() as i32, a.kind, a.x.to_bits() as i32, a.y.to_bits() as i32, a.w, a.h, a.vx.to_bits() as i32, a.vy.to_bits() as i32];
    }
    fn load(s: &NpcAiState) -> Self {
        let e = s.extra;
        let f = |i: usize| f32::from_bits(e[i] as u32);
        let sf = s.scratch_f;
        Saved {
            flags: s.scratch[0],
            num2: sf[0],
            num4: sf[1],
            num5: sf[2],
            vector_x: sf[3],
            vector_y: f(0),
            aimed: Aimed { kind: e[1], x: f(2), y: f(3), w: e[4], h: e[5], vx: f(6), vy: f(7) },
        }
    }
    fn has(&self, flag: i32) -> bool {
        self.flags & flag != 0
    }
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn presentation(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = id;
    c
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn spawn_npc(r: &NpcRecord, npc_type: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
    c.ints[0] = (r.position_x + (r.width / 2) as f32 + r.velocity_x) as i32;
    c.ints[1] = (r.position_y + (r.height / 2) as f32 + r.velocity_y) as i32;
    c.ints[2] = npc_type;
    c.ints[3] = 0;
    c.ints[4] = 255;
    c.ints[5] = 0;
    c
}

fn rng_err<T, E>(r: Result<T, E>) -> Result<T, i32> {
    r.map_err(|_| NPC_ERR_RNG)
}

fn is_hornet(t: i32) -> bool {
    t == 42 || (231..=235).contains(&t)
}

fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn encourage_despawn(r: &mut NpcRecord, time: i32) {
    if r.time_left > time {
        r.time_left = time;
    }
    r.despawn_encouraged = 1;
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    // The phase whose command the host just answered (its result is read only there).
    let resumed = host.map(|_| state.phase);
    let answer = |p: u16| if resumed == Some(p) { host } else { None };
    if host.is_none() && state.phase != 0 {
        return Err(NPC_ERR_BAD_STATE);
    }
    let mut phase = state.phase;
    let t = state.record.npc_type;
    loop {
        match phase {
            0 => {
                if resumed.is_some() {
                    return Err(NPC_ERR_BAD_STATE);
                }
                state.scratch = [0; 4];
                if t == 210 || t == 211 {
                    return wait(state, 1, service(SERVICE_TARGET_NON_BEES));
                }
                let target = state.record.target;
                if target > 255 {
                    // `Main.player[target].dead` past the player array: pristine throws.
                    return Err(NPC_ERR_BAD_STATE);
                }
                target_closest(&mut state.record, ctx, true)?;
                phase = 1;
            }
            1 => {
                if t != 619 {
                    phase = 3;
                    continue;
                }
                let r = &mut state.record;
                if ctx.input.day_time != 0 {
                    r.velocity_y -= 0.3;
                    encourage_despawn(r, 60);
                }
                r.position_x += r.net_offset_x;
                r.position_y += r.net_offset_y;
                if r.alpha == 255 {
                    r.sprite_direction = r.direction;
                    r.velocity_y = -6.0;
                    return wait(state, 2, presentation(PRESENTATION_SQUID_BURST));
                }
                phase = 2;
            }
            2 => {
                let r = &mut state.record;
                r.alpha -= 15;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
                if r.alpha != 0 {
                    return wait(state, 3, presentation(PRESENTATION_SQUID_FADE));
                }
                phase = 3;
            }
            3 => {
                if t == 619 {
                    let r = &mut state.record;
                    r.position_x -= r.net_offset_x;
                    r.position_y -= r.net_offset_y;
                }
                if t == 139 {
                    return wait(state, 4, service(SERVICE_MECH_QUEEN_UP));
                }
                phase = 4;
            }
            4 => {
                let mq = answer(4).is_some_and(|h| h.bool_value != 0);
                if let Some(c) = main_block(state, ctx, mq)? {
                    return wait(state, 5, c);
                }
                phase = 5;
            }
            5 => {
                if let Some(c) = rotation(state, ctx)? {
                    return wait(state, 6, c);
                }
                phase = 6;
            }
            6 => {
                if t == 139 {
                    return wait(state, 7, presentation(PRESENTATION_PROBE_LIGHT));
                }
                phase = 7;
            }
            7 => {
                let s = Saved::load(state);
                let r = &mut state.record;
                if t == 139 {
                    if s.num4 > 0.0 {
                        r.sprite_direction = 1;
                        r.rotation = (s.num5 as f64).atan2(s.num4 as f64) as f32;
                    }
                    if s.num4 < 0.0 {
                        r.sprite_direction = -1;
                        r.rotation = (s.num5 as f64).atan2(s.num4 as f64) as f32 + 3.14f32;
                    }
                }
                let listed = matches!(t, 6 | 619 | 23 | 42 | 94 | 139 | 173 | 176 | 205 | 210 | 211) || (231..=235).contains(&t);
                if listed {
                    let num15 = if t == 6 || t == 173 { 0.4f32 } else { 0.7f32 };
                    if r.collide_x != 0 {
                        r.net_update = 1;
                        r.velocity_x = r.old_velocity_x * -num15;
                        if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < 2.0 {
                            r.velocity_x = 2.0;
                        }
                        if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -2.0 {
                            r.velocity_x = -2.0;
                        }
                    }
                    if r.collide_y != 0 {
                        r.net_update = 1;
                        r.velocity_y = r.old_velocity_y * -num15;
                        if r.velocity_y > 0.0 && r.velocity_y < 1.5 {
                            r.velocity_y = 2.0;
                        }
                        if r.velocity_y < 0.0 && r.velocity_y > -1.5 {
                            r.velocity_y = -2.0;
                        }
                    }
                    r.position_x += r.net_offset_x;
                    r.position_y += r.net_offset_y;
                    if t == 619 {
                        return wait(state, 8, presentation(PRESENTATION_SQUID_DUST));
                    }
                    if !matches!(t, 42 | 139 | 176 | 205 | 210 | 211 | 252) && !(231..=235).contains(&t) && rng_err(rng.next_max(20))? == 0 {
                        let mut c = presentation(PRESENTATION_TRAIL_DUST);
                        c.ints[1] = if t == 173 { 5 } else { 18 };
                        return wait(state, 8, c);
                    }
                    phase = 8;
                } else {
                    if t != 252 && rng_err(rng.next_max(40))? == 0 {
                        return wait(state, 9, presentation(PRESENTATION_PLAIN_DUST));
                    }
                    phase = 9;
                }
            }
            8 => {
                let r = &mut state.record;
                r.position_x -= r.net_offset_x;
                r.position_y -= r.net_offset_y;
                phase = 9;
            }
            9 => {
                let r = &mut state.record;
                if matches!(t, 6 | 94 | 173 | 619) && r.wet != 0 {
                    if r.velocity_y > 0.0 {
                        r.velocity_y *= 0.95f32;
                    }
                    r.velocity_y -= 0.3;
                    if r.velocity_y < -2.0 {
                        r.velocity_y = -2.0;
                    }
                }
                if t == 205 && r.wet != 0 {
                    if r.velocity_y > 0.0 {
                        r.velocity_y *= 0.95f32;
                    }
                    r.velocity_y -= 0.5;
                    if r.velocity_y < -4.0 {
                        r.velocity_y = -4.0;
                    }
                    target_closest(r, ctx, true)?;
                }
                if !(t == 42 || t == 176 || (231..=235).contains(&t)) {
                    phase = 12;
                    continue;
                }
                if r.wet != 0 {
                    if r.velocity_y > 0.0 {
                        r.velocity_y *= 0.95f32;
                    }
                    r.velocity_y -= 0.5;
                    if r.velocity_y < -4.0 {
                        r.velocity_y = -4.0;
                    }
                    target_closest(r, ctx, true)?;
                }
                if r.ai[1] == 101.0 {
                    r.ai[1] = 0.0;
                    return wait(state, 10, presentation(PRESENTATION_STINGER_SOUND));
                }
                phase = 10;
            }
            10 => {
                if ctx.input.net_mode == 1 {
                    phase = 12;
                    continue;
                }
                let input = ctx.input;
                let r = &mut state.record;
                r.ai[1] += rng_err(rng.next_range(5, 20))? as f32 * 0.1f32 * r.scale;
                if t == 176 {
                    r.ai[1] += rng_err(rng.next_range(5, 20))? as f32 * 0.1f32 * r.scale;
                }
                if input.get_good_world != 0 {
                    r.ai[1] += rng_err(rng.next_range(5, 20))? as f32 * 0.1f32 * r.scale;
                }
                if Saved::load(state).aimed.kind == 1 {
                    return wait(state, 11, service(SERVICE_PLAYER_IDLE));
                }
                phase = 11;
            }
            11 => {
                if answer(11).is_some_and(|h| h.bool_value != 0) {
                    state.record.ai[1] = 0.0;
                }
                phase = 12;
                if state.record.ai[1] >= 130.0 {
                    let s = Saved::load(state);
                    let r = &mut state.record;
                    if s.aimed.kind != 0 && s.has(FLAG_IN_RANGE) && can_hit_aimed(r, &s.aimed)? {
                        let num20 = 8.0f32;
                        let v4x = r.position_x + r.width as f32 * 0.5f32;
                        let v4y = r.position_y + (r.height / 2) as f32;
                        let (tcx, tcy) = s.aimed.center();
                        let mut num21 = tcx - v4x + rng_err(rng.next_range(-20, 21))? as f32;
                        let mut num22 = tcy - v4y + rng_err(rng.next_range(-20, 21))? as f32;
                        if (num21 < 0.0 && r.velocity_x < 0.0) || (num21 > 0.0 && r.velocity_x > 0.0) {
                            let mut num23 = ((num21 * num21 + num22 * num22) as f64).sqrt() as f32;
                            num23 = num20 / num23;
                            num21 *= num23;
                            num22 *= num23;
                            let mut num24 = (10.0f32 * r.scale) as i32;
                            if t == 176 {
                                num24 = (30.0f32 * r.scale) as i32;
                            }
                            let mut c = service(SERVICE_STINGER);
                            c.ints[1] = num24;
                            c.floats[0] = v4x;
                            c.floats[1] = v4y;
                            c.floats[2] = num21;
                            c.floats[3] = num22;
                            return wait(state, 20, c);
                        }
                        r.ai[1] = 0.0;
                    } else {
                        r.ai[1] = 0.0;
                    }
                }
            }
            20 => {
                state.record.ai[1] = 101.0;
                state.record.net_update = 1;
                phase = 12;
            }
            12 => {
                let s = Saved::load(state);
                let r = &mut state.record;
                if t == 139 && s.has(FLAG_FAR) {
                    if (r.velocity_x > 0.0 && s.num4 > 0.0) || (r.velocity_x < 0.0 && s.num4 < 0.0) {
                        let num27 = if s.has(FLAG_MECH_QUEEN) { 5 } else { 12 };
                        if r.velocity_x.abs() < num27 as f32 {
                            r.velocity_x *= 1.05f32;
                        }
                    } else {
                        r.velocity_x *= 0.9f32;
                    }
                }
                if t == 139 && s.has(FLAG_MECH_QUEEN) && r.ai[2] == 0.0 {
                    let (tcx, tcy) = target_data(r, ctx)?.center();
                    let (cx, cy) = r.center();
                    let (v2x, v2y) = (tcx - cx, tcy - cy);
                    let num28 = 120i32;
                    if length(v2x, v2y) < num28 as f32 {
                        let (nx, ny) = safe_normalize_unit_y(v2x, v2y);
                        let (ncx, ncy) = (tcx - nx * num28 as f32, tcy - ny * num28 as f32);
                        set_center(r, ncx, ncy);
                    }
                }
                if ctx.input.net_mode == 1 {
                    phase = 16;
                    continue;
                }
                if ctx.input.get_good_world != 0 && t == 6 {
                    return wait(state, 13, service(SERVICE_ANY_EOW));
                }
                phase = 14;
            }
            13 => {
                phase = 14;
                if answer(13).is_some_and(|h| h.bool_value != 0) {
                    let s = Saved::load(state);
                    let r = &mut state.record;
                    if r.just_hit != 0 {
                        r.local_ai[0] = 0.0;
                    }
                    r.local_ai[0] += 1.0;
                    if r.local_ai[0] == 60.0 {
                        if s.aimed.kind != 0 && s.has(FLAG_IN_RANGE) && can_hit_aimed(r, &s.aimed)? {
                            let c = spawn_npc(r, 666);
                            return wait(state, 21, c);
                        }
                        r.local_ai[0] = 0.0;
                    }
                }
            }
            21 => {
                state.record.local_ai[0] = 0.0;
                phase = 14;
            }
            14 => {
                phase = 15;
                let s = Saved::load(state);
                if t == 94 && !s.has(FLAG_DEAD) {
                    let r = &mut state.record;
                    if r.just_hit != 0 {
                        r.local_ai[0] = 0.0;
                    }
                    r.local_ai[0] += 1.0;
                    if r.local_ai[0] == 180.0 {
                        if s.aimed.kind != 0 && s.has(FLAG_IN_RANGE) && can_hit_aimed(r, &s.aimed)? {
                            let c = spawn_npc(r, 112);
                            return wait(state, 22, c);
                        }
                        r.local_ai[0] = 0.0;
                    }
                }
            }
            22 => {
                state.record.local_ai[0] = 0.0;
                phase = 15;
            }
            15 => {
                phase = 16;
                let s = Saved::load(state);
                if t == 619 && !s.has(FLAG_DEAD) {
                    let my_player = ctx.input.my_player;
                    let r = &mut state.record;
                    if r.just_hit != 0 {
                        r.local_ai[0] += 10.0;
                    }
                    r.local_ai[0] += 1.0;
                    if r.local_ai[0] >= 120.0 {
                        if s.aimed.kind != 0 && s.has(FLAG_IN_RANGE) && can_hit_aimed(r, &s.aimed)? {
                            let (cx, cy) = r.center();
                            let (tcx, tcy) = s.aimed.center();
                            if length(cx - tcx, cy - tcy) < 400.0 {
                                let (v5x, v5y) = xna_normalize(tcx - cx, s.aimed.y - cy);
                                r.velocity_x = -v5x * 5.0;
                                r.velocity_y = -v5y * 5.0;
                                r.net_update = 1;
                                r.local_ai[0] = 0.0;
                                let dx = tcx + rng_err(rng.next_range(-100, 101))? as f32;
                                let dy = s.aimed.y + rng_err(rng.next_range(-100, 101))? as f32;
                                let (cx, cy) = r.center();
                                let (v5x, v5y) = xna_normalize(dx - cx, dy - cy);
                                let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
                                c.floats[0] = cx;
                                c.floats[1] = cy;
                                c.floats[2] = v5x * 15.0;
                                c.floats[3] = v5y * 15.0;
                                c.floats[4] = 1.0;
                                c.ints[0] = 811;
                                c.ints[1] = 35;
                                c.ints[2] = my_player;
                                c.ints[3] = 0;
                                return wait(state, 16, c);
                            }
                            r.local_ai[0] = 50.0;
                        } else {
                            r.local_ai[0] = 50.0;
                        }
                    }
                }
            }
            16 => {
                let s = Saved::load(state);
                let input = ctx.input;
                let r = &mut state.record;
                let is_it_day = input.remix_world == 0 && input.day_time != 0;
                let exempt = matches!(t, 173 | 619 | 6 | 23 | 42 | 94 | 176 | 205 | 210 | 211 | 252) || (231..=235).contains(&t);
                if (is_it_day && !exempt) | s.has(FLAG_DEAD) {
                    r.velocity_y -= s.num2 * 2.0;
                    encourage_despawn(r, 10);
                }
                if ((r.velocity_x > 0.0 && r.old_velocity_x < 0.0)
                    || (r.velocity_x < 0.0 && r.old_velocity_x > 0.0)
                    || (r.velocity_y > 0.0 && r.old_velocity_y < 0.0)
                    || (r.velocity_y < 0.0 && r.old_velocity_y > 0.0))
                    && r.just_hit == 0
                {
                    r.net_update = 1;
                }
                state.phase = 99;
                state.waiting = NPC_CMD_DONE;
                return Ok(NpcCommand::new(NPC_CMD_DONE));
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

/// `v.SafeNormalize(Vector2.UnitY)`.
fn safe_normalize_unit_y(x: f32, y: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        return (0.0, 1.0);
    }
    xna_normalize(x, y)
}

/// `Entity.Center = value`.
fn set_center(r: &mut NpcRecord, x: f32, y: f32) {
    r.position_x = x - r.width as f32 / 2.0;
    r.position_y = y - r.height as f32 / 2.0;
}

/// Phase 4: target data, speeds, the homing vector, the wobble and the movement. Returns the probe ride service when
/// the probe rides the mech queen.
fn main_block(state: &mut NpcAiState, ctx: &NpcContext, mq: bool) -> Result<Option<NpcCommand>, i32> {
    let input = ctx.input;
    let aimed = target_data(&state.record, ctx)?;
    let r = &mut state.record;
    let t = r.npc_type;
    let mut flags = if mq { FLAG_MECH_QUEEN } else { 0 };
    let mut flag = false;
    let mut flag2 = true;
    if aimed.kind == 1 {
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        flag = p.dead != 0;
        flag2 = firing_distance_ok(r.center(), p.center());
    }
    let mut num = 6.0f32;
    let mut num2 = 0.05f32;
    if t == 6 || t == 173 {
        num = 4.0;
        num2 = 0.02;
        if t == 6 && input.expert_mode != 0 {
            num2 = 0.035;
        }
        if input.remix_world != 0 {
            num2 = 0.06;
            num = 5.0;
        }
    } else if t == 94 {
        num = 4.2;
        num2 = 0.022;
    } else if t == 619 {
        num = 6.0;
        num2 = 0.1;
    } else if t == 252 {
        if aimed.kind != 0 && can_hit_aimed(r, &aimed)? {
            num = 6.0;
            num2 = 0.1;
        } else {
            num2 = 0.01;
            num = 2.0;
        }
    } else if is_hornet(t) {
        num = 3.5;
        num2 = 0.021;
        if t == 231 {
            num = 3.0;
            num2 = 0.017;
        }
        num *= 2.0 - r.scale;
        num2 *= 2.0 - r.scale;
        if ((r.position_y / 16.0) as f64) < input.world_surface {
            let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            if p.position_y - r.position_y > 300.0 && r.velocity_y < 0.0 {
                r.velocity_y *= 0.97f32;
            }
            if p.position_y - r.position_y < 80.0 && r.velocity_y > 0.0 {
                r.velocity_y *= 0.97f32;
            }
        }
    } else if t == 205 {
        num = 3.25;
        num2 = 0.018;
    } else if t == 176 {
        num = 4.0;
        num2 = 0.017;
    } else if t == 23 {
        num = 1.0;
        num2 = 0.03;
    } else if t == 5 {
        num = 5.0;
        num2 = 0.03;
    } else if t == 210 || t == 211 {
        r.ai[1] += 1.0;
        let mut num3 = (r.ai[1] - 60.0) / 60.0;
        if num3 > 1.0 {
            num3 = 1.0;
        } else {
            if r.velocity_x > 6.0 {
                r.velocity_x = 6.0;
            }
            if r.velocity_x < -6.0 {
                r.velocity_x = -6.0;
            }
            if r.velocity_y > 6.0 {
                r.velocity_y = 6.0;
            }
            if r.velocity_y < -6.0 {
                r.velocity_y = -6.0;
            }
        }
        num = 5.0;
        num2 = 0.1;
        num2 *= num3;
    } else if t == 139 && input.zenith_world != 0 {
        num = 3.0;
    }
    let mut vector_x = r.position_x + r.width as f32 * 0.5f32;
    let mut vector_y = r.position_y + r.height as f32 * 0.5f32;
    let mut num4 = aimed.x + (aimed.w / 2) as f32;
    let mut num5 = aimed.y + (aimed.h / 2) as f32;
    num4 = ((num4 / 8.0) as i32 * 8) as f32;
    num5 = ((num5 / 8.0) as i32 * 8) as f32;
    vector_x = ((vector_x / 8.0) as i32 * 8) as f32;
    vector_y = ((vector_y / 8.0) as i32 * 8) as f32;
    num4 -= vector_x;
    num5 -= vector_y;
    let mut num6 = ((num4 * num4 + num5 * num5) as f64).sqrt() as f32;
    let num7 = num6;
    if num6 > 600.0 {
        flags |= FLAG_FAR;
    }
    if num6 == 0.0 {
        num4 = r.velocity_x;
        num5 = r.velocity_y;
    } else {
        num6 = num / num6;
        num4 *= num6;
        num5 *= num6;
    }
    let num8 = matches!(t, 6 | 139 | 173 | 205);
    let flag4 = matches!(t, 42 | 94 | 619 | 176 | 210 | 211) || (231..=235).contains(&t);
    let flag5 = t != 173 && t != 6 && t != 42 && !(231..=235).contains(&t) && t != 94 && t != 139 && t != 619;
    if num8 | flag4 {
        if (num7 > 100.0) | flag4 {
            r.ai[0] += 1.0;
            if r.ai[0] > 0.0 {
                r.velocity_y += 0.023;
            } else {
                r.velocity_y -= 0.023;
            }
            if r.ai[0] < -100.0 || r.ai[0] > 100.0 {
                r.velocity_x += 0.023;
            } else {
                r.velocity_x -= 0.023;
            }
            if r.ai[0] > 200.0 {
                r.ai[0] = -200.0;
            }
        }
        if num7 < 150.0 && matches!(t, 6 | 94 | 173 | 619) {
            r.velocity_x += num4 * 0.007f32;
            r.velocity_y += num5 * 0.007f32;
        }
    }
    if flag {
        num4 = r.direction as f32 * num / 2.0;
        num5 = -num / 2.0;
    } else if t == 619 && r.center().1 > aimed.center().1 - 200.0 {
        r.velocity_y -= 0.3;
    }
    if flag {
        flags |= FLAG_DEAD;
    }
    if flag2 {
        flags |= FLAG_IN_RANGE;
    }
    let mut ride = None;
    if t == 139 && r.ai[3] != 0.0 {
        if mq {
            ride = Some(service(SERVICE_PROBE_RIDE));
        } else {
            r.dont_take_damage = 0;
            if r.ai[3] > 0.0 {
                r.net_update = 1;
            }
            r.ai[3] = 0.0;
        }
    } else {
        if t == 139 {
            r.dont_take_damage = 0;
        }
        if r.velocity_x < num4 {
            r.velocity_x += num2;
            if flag5 && r.velocity_x < 0.0 && num4 > 0.0 {
                r.velocity_x += num2;
            }
        } else if r.velocity_x > num4 {
            r.velocity_x -= num2;
            if flag5 && r.velocity_x > 0.0 && num4 < 0.0 {
                r.velocity_x -= num2;
            }
        }
        if r.velocity_y < num5 {
            r.velocity_y += num2;
            if flag5 && r.velocity_y < 0.0 && num5 > 0.0 {
                r.velocity_y += num2;
            }
        } else if r.velocity_y > num5 {
            r.velocity_y -= num2;
            if flag5 && r.velocity_y > 0.0 && num5 < 0.0 {
                r.velocity_y -= num2;
            }
        }
    }
    Saved { flags, num2, num4, num5, vector_x, vector_y, aimed }.store(state);
    Ok(ride)
}

/// Phase 5: rotation (all but the probe's, which follows its light), the probe's timer and laser.
fn rotation(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let s = Saved::load(state);
    let r = &mut state.record;
    let t = r.npc_type;
    let (num4, num5) = (s.num4, s.num5);
    if t == 23 {
        if num4 > 0.0 {
            r.sprite_direction = 1;
            r.rotation = (num5 as f64).atan2(num4 as f64) as f32;
        } else if num4 < 0.0 {
            r.sprite_direction = -1;
            r.rotation = (num5 as f64).atan2(num4 as f64) as f32 + 3.14f32;
        }
    } else if t == 139 {
        r.local_ai[0] += 1.0;
        if r.ai[3] != 0.0 {
            r.local_ai[0] += 2.0;
        }
        if r.just_hit != 0 {
            r.local_ai[0] = 0.0;
        }
        let mq = s.has(FLAG_MECH_QUEEN);
        let num10 = if mq { 360.0f32 } else { 120.0f32 };
        if ctx.input.net_mode != 1 && r.local_ai[0] >= num10 {
            r.local_ai[0] = 0.0;
            if s.aimed.kind != 0 && s.has(FLAG_IN_RANGE) && can_hit_aimed(r, &s.aimed)? {
                let (mut v3x, mut v3y) = (num4, num5);
                if mq {
                    let (tcx, tcy) = s.aimed.center();
                    let (cx, cy) = r.center();
                    let vx = tcx - cx - s.aimed.vx * 20.0;
                    let vy = tcy - cy - s.aimed.vy * 20.0;
                    let (nx, ny) = safe_normalize_unit_y(vx, vy);
                    v3x = nx * 8.0;
                    v3y = ny * 8.0;
                }
                let mut c = service(SERVICE_PROBE_LASER);
                c.floats[0] = s.vector_x;
                c.floats[1] = s.vector_y;
                c.floats[2] = v3x;
                c.floats[3] = v3y;
                return Ok(Some(c));
            }
        }
    } else if matches!(t, 6 | 94 | 173 | 619) {
        r.rotation = (num5 as f64).atan2(num4 as f64) as f32 - 1.57f32;
    } else if t == 42 || t == 176 || t == 205 || (231..=235).contains(&t) {
        r.sprite_direction = if r.velocity_x > 0.0 { 1 } else { -1 };
        r.rotation = r.velocity_x * 0.1f32;
    } else {
        r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32 - 1.57f32;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        ps: Vec<NpcPlayer>,
        ns: Vec<NpcPeer>,
    }

    fn world() -> World {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 900.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        World { ps, ns: vec![NpcPeer::default(); NPC_SLOTS] }
    }

    fn flyer(t: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, ai_style: 5, width: 30, height: 30, scale: 1.0, position_x: 600.0, position_y: 300.0, life: 60, life_max: 60, direction: 1, time_left: 750, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    fn drive(state: &mut NpcAiState, w: &World, rng: &mut UnifiedRandom, answer: impl Fn(u16, i32) -> NpcHostResult) -> Result<Vec<(u16, i32)>, i32> {
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &w.ps, npcs: &w.ns };
        let mut seen = vec![];
        let mut c = advance(state, None, &ctx, rng)?;
        while c.kind != NPC_CMD_DONE {
            seen.push((c.kind, c.ints[0]));
            let mut h = answer(c.kind, c.ints[0]);
            h.record = state.record;
            c = advance(state, Some(&h), &ctx, rng)?;
            assert!(seen.len() < 30);
        }
        Ok(seen)
    }

    #[test]
    fn eater_of_souls_homes_on_the_player() {
        let w = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 5, record: flyer(6), input: NpcAiInput { net_mode: 2, ..NpcAiInput::default() }, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(11);
        drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default()).unwrap();
        assert_eq!({ state.record.target }, 0);
        // The wobble (-0.023) outweighs one step of acceleration (+0.02) on the first tick.
        assert_eq!({ state.record.velocity_x }, -0.023f32 + 0.02f32);
        assert_eq!({ state.record.ai }[0], 1.0);
        assert!({ state.record.rotation } != 0.0);
    }

    #[test]
    fn servant_of_cthulhu_flees_by_day_and_bees_ask_for_targets() {
        let w = world();
        let input = NpcAiInput { net_mode: 2, day_time: 1, ..NpcAiInput::default() };
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 5, record: flyer(5), input, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(11);
        drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default()).unwrap();
        assert_eq!({ state.record.time_left }, 10);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 5, record: flyer(210), input, ..NpcAiState::default() };
        let seen = drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default()).unwrap();
        assert_eq!(seen[0], (NPC_CMD_SERVICE, SERVICE_TARGET_NON_BEES));
        assert_eq!({ state.record.ai }[1], 1.0);
    }

    #[test]
    fn blood_squid_bursts_in_and_probe_asks_for_the_mech_queen() {
        let w = world();
        let input = NpcAiInput { net_mode: 2, ..NpcAiInput::default() };
        let mut r = flyer(619);
        r.alpha = 255;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 5, record: r, input, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(5);
        let seen = drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default()).unwrap();
        assert_eq!(&seen[..3], &[(NPC_CMD_PRESENTATION, PRESENTATION_SQUID_BURST), (NPC_CMD_PRESENTATION, PRESENTATION_SQUID_FADE), (NPC_CMD_PRESENTATION, PRESENTATION_SQUID_DUST)]);
        assert_eq!({ state.record.alpha }, 240);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 5, record: flyer(139), input, ..NpcAiState::default() };
        let seen = drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default()).unwrap();
        assert_eq!(seen[0], (NPC_CMD_SERVICE, SERVICE_MECH_QUEEN_UP));
        assert!(seen.contains(&(NPC_CMD_PRESENTATION, PRESENTATION_PROBE_LIGHT)));
        assert_eq!({ state.record.local_ai }[0], 1.0);
    }

    #[test]
    fn hornet_charges_and_npc_targets_past_the_players_are_refused() {
        let w = world();
        let input = NpcAiInput { net_mode: 2, world_surface: 10.0, ..NpcAiInput::default() };
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 5, record: flyer(42), input, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(5);
        let seen = drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default()).unwrap();
        assert_eq!(seen, vec![(NPC_CMD_SERVICE, SERVICE_PLAYER_IDLE)]);
        assert!({ state.record.ai }[1] >= 0.5);
        let mut r = flyer(6);
        r.target = 310;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 5, record: r, input, ..NpcAiState::default() };
        assert_eq!(drive(&mut state, &w, &mut rng, |_, _| NpcHostResult::default()), Err(NPC_ERR_BAD_STATE));
    }

    #[test]
    fn firing_distance_box() {
        assert!(firing_distance_ok((100.0, 100.0), (100.0, 100.0)));
        assert!(firing_distance_ok((100.0 + 909.0, 100.0), (100.0, 100.0)));
        assert!(!firing_distance_ok((100.0 + 910.0, 100.0), (100.0, 100.0)));
        assert!(!firing_distance_ok((100.0, 100.0 - 551.0), (100.0, 100.0)));
    }
}
