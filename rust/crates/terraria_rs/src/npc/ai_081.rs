//! NPC AI style 81, the True Eyes of Cthulhu (pristine `NPC.AI_081_TrueEyeOfCthulhu`, NPC.cs ~42932), as a phase machine
//! over the shared pump (npc.rs).
//!
//! Native: the attack table walk, movement, aim, state writes, targeting and every `Main.rand` draw outside host calls.
//! Host: the ambient and attack sounds (legacy SOUND commands), a fresh peer row of the core, `HitEffect`, the dust,
//! the projectiles and the two phantasmal-sphere projectile scans (push and release). Each branch writes its state
//! first and then yields its host commands in pristine order; none of them reads the state written (the sphere scans
//! get the velocity they need as arguments). C# side: csharp/common/PortDiag/NpcStyle81.cs.
//!
//! Locals across yields: extra[3] the pending second command (0 none, 1 sphere projectile, 2 release scan) with its
//! floats in scratch_f[0..4].

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: `HitEffect()`.
pub const P_HIT_EFFECT: i32 = npc_family_id(81, 0);
/// Presentation: the eye-charge dust, i1 = `num23` (draws in C#).
pub const P_CHARGE_DUST: i32 = npc_family_id(81, 1);
/// Presentation: the two hexagon dusts at `Center + (f0, f1)`.
pub const P_HEX_DUST: i32 = npc_family_id(81, 2);
/// Service: repack the core's peer row (NPC i1).
pub const S_REFRESH_CORE: i32 = npc_family_id(81, 0);
/// Service: every live 454 sphere of this eye (not released): `velocity += (f0, f1)`, netUpdate.
pub const S_PUSH_SPHERES: i32 = npc_family_id(81, 1);
/// Service: every live 454 sphere of this eye (not released): `ai[0] = -1`, `velocity = (f0, f1)`, netUpdate.
pub const S_RELEASE_SPHERES: i32 = npc_family_id(81, 2);

const PH_AMBIENT: u16 = 1;
const PH_CORE: u16 = 2;
const PH_KILLED: u16 = 3;
const PH_MAIN: u16 = 4;
const PH_SECOND: u16 = 5;
const PH_DONE: u16 = 6;

const PENDING_SPHERE: i32 = 1;
const PENDING_RELEASE: i32 = 2;

/// `MoonLordAttacksArray2`: attack types and durations.
const ATTACK_TYPES: [i32; 10] = [0, 1, 0, 2, 0, 3, 0, 4, 0, 2];
const ATTACK_TICKS: [i32; 10] = [53, 90, 53, 135, 53, 200, 53, 375, 53, 135];

const PI: f32 = std::f32::consts::PI;
const TAU: f32 = PI * 2.0;
const EYE: (f32, f32) = (30.0, 30.0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn sound_at_center(r: &NpcRecord, style: i32) -> NpcCommand {
    let (cx, cy) = r.center();
    sound(29, cx as i32, cy as i32, style)
}

fn decay(v: f32, by: f32) -> f32 {
    let v = v - by;
    if v < 0.0 {
        0.0
    } else {
        v
    }
}

fn stop_if_slow(r: &mut NpcRecord) {
    if len(r.velocity_x, r.velocity_y) < 1.0 {
        r.velocity_x = 0.0;
        r.velocity_y = 0.0;
    }
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            if next_max(rng, 420)? == 0 {
                let style = next_range(rng, 100, 101)?;
                let c = sound_at_center(&state.record, style);
                return yld(state, PH_AMBIENT, c);
            }
            goto(state, PH_AMBIENT)
        }
        PH_AMBIENT => {
            let core = state.record.ai[3] as i32;
            yld(state, PH_CORE, svc(S_REFRESH_CORE, &[core], &[]))
        }
        PH_CORE => {
            let core = peer(ctx, state.record.ai[3] as i32);
            if core.active == 0 || core.npc_type != 398 {
                state.record.life = 0;
                return yld(state, PH_KILLED, pres(P_HIT_EFFECT, &[], &[]));
            }
            goto(state, PH_MAIN)
        }
        PH_KILLED => {
            state.record.active = 0;
            goto(state, PH_MAIN)
        }
        PH_MAIN => {
            state.extra[3] = 0;
            let first = main(state, ctx, rng)?;
            match first {
                Some(c) => yld(state, PH_SECOND, c),
                None => goto(state, PH_SECOND),
            }
        }
        PH_SECOND => {
            let [a, b, c, d] = state.scratch_f;
            let me = state.record.who_am_i;
            let pending = state.extra[3];
            state.extra[3] = 0;
            match pending {
                PENDING_SPHERE => yld(state, PH_DONE, proj(a, b, c, d, 454, 40, 0.0, input.my_player, 30.0, me as f32)),
                PENDING_RELEASE => yld(state, PH_DONE, svc(S_RELEASE_SPHERES, &[], &[a, b])),
                _ => done(state),
            }
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The body after the core check: state writes, then the first host command (a second one is left in extra[3]).
fn main(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let r = &mut state.record;
    let mut num;
    r.ai[1] += 1.0;
    let mut i = 0usize;
    let mut num2 = 0i32;
    while i < 10 {
        num = ATTACK_TICKS[i] as f32;
        if !(num + num2 as f32 <= r.ai[1]) {
            break;
        }
        num2 += num as i32;
        i += 1;
    }
    if i == 10 {
        i = 0;
        r.ai[1] = 0.0;
        num2 = 0;
    }
    num = ATTACK_TICKS[i] as f32;
    let num3 = (r.ai[1] as i32 - num2) as f32;
    let num4 = ATTACK_TYPES[i];
    let flag = r.ai[0] == -2.0;
    if num4 as f32 != r.ai[0] && (!flag || num4 == 0) {
        r.ai[0] = num4 as f32;
        r.net_update = 1;
    }
    if r.ai[0] == -1.0 {
        r.ai[1] += 1.0;
        if r.ai[1] > 180.0 {
            r.ai[1] = 0.0;
        }
        let n5;
        if r.ai[1] < 60.0 {
            n5 = 0.75f32;
            r.local_ai[0] = 0.0;
            r.local_ai[1] = (((r.ai[1] * TAU / 15.0) as f64).sin() as f32) * 0.35;
            if r.local_ai[1] < 0.0 {
                r.local_ai[0] = PI;
            }
        } else if r.ai[1] < 120.0 {
            n5 = 1.0;
            if r.local_ai[1] < 0.5 {
                r.local_ai[1] += 0.025;
            }
            r.local_ai[0] += PI / 15.0;
        } else {
            n5 = 1.15;
            r.local_ai[1] = decay(r.local_ai[1], 0.05);
        }
        r.local_ai[2] = lerp(r.local_ai[2], n5, 0.3);
    }
    let a0 = r.ai[0];
    if a0 == 0.0 || a0 == -2.0 {
        target_closest(r, ctx, false)?;
        let p = player(ctx, r.target);
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let (vx, vy) = (pcx + p.velocity_x * 20.0 - cx, pcy + p.velocity_y * 20.0 - cy);
        r.local_ai[0] = angle_lerp(r.local_ai[0], to_rotation(vx, vy), 0.5);
        r.local_ai[1] += 0.05;
        if r.local_ai[1] > 0.7 {
            r.local_ai[1] = 0.7;
        }
        r.local_ai[2] = lerp(r.local_ai[2], 1.0, 0.2);
        let (nx, ny) = normalize(pcx - cx - 0.0, pcy - cy - 200.0);
        let (dx, dy) = (nx * 24.0, ny * 24.0);
        let n7 = 30i32;
        r.velocity_x = (r.velocity_x * (n7 - 1) as f32 + dx) / n7 as f32;
        r.velocity_y = (r.velocity_y * (n7 - 1) as f32 + dy) / n7 as f32;
        let push = 1.25f32;
        let me = r.who_am_i;
        for j in 0..NPC_SLOTS.min(ctx.npcs.len()) {
            let n = &ctx.npcs[j];
            if j as i32 != me && n.active != 0 && n.npc_type == 400 {
                let (ncx, ncy) = n.center();
                if len(cx - ncx, cy - ncy) < 100.0 {
                    if r.position_x < n.position_x {
                        r.velocity_x -= push;
                    } else {
                        r.velocity_x += push;
                    }
                    if r.position_y < n.position_y {
                        r.velocity_y -= push;
                    } else {
                        r.velocity_y += push;
                    }
                }
            }
        }
        return Ok(None);
    }
    if a0 == 1.0 {
        if num3 == 0.0 {
            target_closest(r, ctx, false)?;
            r.net_update = 1;
        }
        r.velocity_x *= 0.95;
        r.velocity_y *= 0.95;
        stop_if_slow(r);
        let p = player(ctx, r.target);
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let (vx, vy) = (pcx + p.velocity_x * 20.0 - cx, pcy + p.velocity_y * 20.0 - cy);
        if num3 < num - 14.0 - 5.0 {
            r.local_ai[0] = angle_lerp(r.local_ai[0], to_rotation(vx, vy), 0.5);
            r.local_ai[1] += 0.05;
        }
        if r.local_ai[1] > 1.0 {
            r.local_ai[1] = 1.0;
        }
        r.local_ai[2] = lerp(r.local_ai[2], if num3 < 20.0 { 1.1 } else { 0.4 }, 0.2);
        if num3 == num - 35.0 {
            return Ok(Some(sound(4, r.position_x as i32, r.position_y as i32, 6)));
        }
        if (num3 == num - 14.0 || num3 == num - 7.0 || num3 == num) && input.net_mode != 1 {
            let (ex, ey) = vector2_from_elipse(rot_vec(r.local_ai[0]), (EYE.0 * r.local_ai[1], EYE.1 * r.local_ai[1]));
            let (dx, dy) = rot_vec(r.local_ai[0]);
            return Ok(Some(proj(cx + ex, cy + ey, dx * 8.0, dy * 8.0, 462, 35, 0.0, input.my_player, 0.0, 0.0)));
        }
        return Ok(None);
    }
    if a0 == 2.0 {
        if num3 < 15.0 {
            r.local_ai[1] = decay(r.local_ai[1], 0.07);
            r.local_ai[2] = lerp(r.local_ai[2], 0.4, 0.2);
            r.velocity_x *= 0.8;
            r.velocity_y *= 0.8;
            stop_if_slow(r);
        } else if num3 < 75.0 {
            let n11 = (num3 - 15.0) / 10.0;
            let (n12, n13) = match n11 as i32 {
                0 => (0, 2),
                1 => (2, 5),
                2 => (5, 3),
                3 => (3, 1),
                4 => (1, 4),
                5 => (4, 0),
                _ => (0, 0),
            };
            let sp = (0.0f32 * -30.0, -30.0f32);
            let v1 = rotated_by(sp.0, sp.1, (n12 as f32 * TAU / 6.0) as f64);
            let v2 = rotated_by(sp.0, sp.1, (n13 as f32 * TAU / 6.0) as f64);
            let t = n11 - (n11 as i32) as f32;
            let v5 = (lerp(v1.0, v2.0, t), lerp(v1.1, v2.1, t));
            let v3 = len(v5.0, v5.1) / 30.0;
            r.local_ai[0] = to_rotation(v5.0, v5.1);
            r.local_ai[1] = lerp(r.local_ai[1], v3, 0.5);
            let dust = pres(P_HEX_DUST, &[], &[v5.0, v5.1]);
            if (num3 - 15.0) % 10.0 == 0.0 && input.net_mode != 1 {
                let (mut nx, mut ny) = normalize(v5.0, v5.1);
                if nx.is_nan() || ny.is_nan() {
                    nx = 0.0f32 * -1.0;
                    ny = -1.0;
                }
                let (cx, cy) = r.center();
                state.scratch_f = [cx + v5.0, cy + v5.1, nx * 4.0, ny * 4.0];
                state.extra[3] = PENDING_SPHERE;
            }
            return Ok(Some(dust));
        } else if num3 < 105.0 {
            r.local_ai[0] = angle_lerp(r.local_ai[0], r.ai[2] - PI / 2.0, 0.2);
            r.local_ai[2] = lerp(r.local_ai[2], 0.75, 0.2);
            let mut push = None;
            if num3 == 75.0 {
                target_closest(r, ctx, false)?;
                r.net_update = 1;
                r.velocity_x = 0.0f32 * -7.0;
                r.velocity_y = -7.0;
                push = Some(svc(S_PUSH_SPHERES, &[], &[r.velocity_x, r.velocity_y]));
            }
            r.velocity_y *= 0.96;
            let (pcx, pcy) = player(ctx, r.target).center();
            let (cx, cy) = r.center();
            r.ai[2] = to_rotation(pcx - cx, pcy - cy) + PI / 2.0;
            r.rotation = angle_towards(r.rotation, r.ai[2], PI / 30.0);
            return Ok(push);
        } else if num3 < 120.0 {
            let snd = sound_at_center(r, 102);
            if num3 == 105.0 {
                r.net_update = 1;
            }
            let (ux, uy) = rot_vec(r.ai[2] - PI / 2.0);
            let (v6x, v6y) = (ux * 12.0, uy * 12.0);
            r.velocity_x = v6x * 2.0;
            r.velocity_y = v6y * 2.0;
            state.scratch_f = [v6x, v6y, 0.0, 0.0];
            state.extra[3] = PENDING_RELEASE;
            return Ok(Some(snd));
        } else {
            r.velocity_x *= 0.92;
            r.velocity_y *= 0.92;
            r.rotation = angle_lerp(r.rotation, 0.0, 0.2);
        }
        return Ok(None);
    }
    if a0 == 3.0 {
        if num3 < 15.0 {
            r.local_ai[1] = decay(r.local_ai[1], 0.07);
            r.local_ai[2] = lerp(r.local_ai[2], 0.4, 0.2);
            r.velocity_x *= 0.9;
            r.velocity_y *= 0.9;
            stop_if_slow(r);
        } else if num3 < 45.0 {
            r.local_ai[0] = 0.0;
            r.local_ai[1] = ((((num3 - 15.0) * TAU / 15.0) as f64).sin() as f32) * 0.5;
            if r.local_ai[1] < 0.0 {
                r.local_ai[0] = PI;
            }
        } else if num3 < 185.0 {
            if num3 == 45.0 {
                let dir = if next_max(rng, 2)? == 0 { 1.0f32 } else { -1.0f32 };
                r.ai[2] = dir * TAU / 40.0;
                r.net_update = 1;
            }
            if (num3 - 15.0 - 30.0) % 40.0 == 0.0 {
                r.ai[2] *= 0.95;
            }
            r.local_ai[0] += r.ai[2];
            r.local_ai[1] += 0.05;
            if r.local_ai[1] > 1.0 {
                r.local_ai[1] = 1.0;
            }
            let (ux, uy) = rot_vec(r.local_ai[0]);
            let v7 = (ux * EYE.0 * r.local_ai[1], uy * EYE.1 * r.local_ai[1]);
            let n15 = lerp(8.0, 20.0, (num3 - 15.0 - 30.0) / 140.0);
            let (nx, ny) = normalize(v7.0, v7.1);
            r.velocity_x = nx * n15;
            r.velocity_y = ny * n15;
            r.rotation = angle_lerp(r.rotation, to_rotation(r.velocity_x, r.velocity_y) + PI / 2.0, 0.2);
            if (num3 - 15.0 - 30.0) % 10.0 == 0.0 && input.net_mode != 1 {
                let (cx, cy) = r.center();
                let el = len(EYE.0, EYE.1);
                let (v8x, v8y) = (cx + nx * el * 0.4, cy + ny * el * 0.4);
                let (v9x, v9y) = (nx * 8.0, ny * 8.0);
                let ai = (TAU * next_float(rng) - PI) / 30.0 + PI / 180.0 * r.ai[2];
                return Ok(Some(proj(v8x, v8y, v9x, v9y, 452, 35, 0.0, input.my_player, 0.0, ai)));
            }
        } else {
            r.velocity_x *= 0.88;
            r.velocity_y *= 0.88;
            r.rotation = angle_lerp(r.rotation, 0.0, 0.2);
            r.local_ai[1] = decay(r.local_ai[1], 0.07);
            r.local_ai[2] = lerp(r.local_ai[2], 1.0, 0.2);
        }
        return Ok(None);
    }
    if a0 != 4.0 {
        return Ok(None);
    }
    if num3 == 0.0 {
        target_closest(r, ctx, false)?;
        r.net_update = 1;
    }
    if num3 < 180.0 {
        r.local_ai[2] = lerp(r.local_ai[2], 1.0, 0.2);
        r.local_ai[1] = decay(r.local_ai[1], 0.05);
        r.velocity_x *= 0.95;
        r.velocity_y *= 0.95;
        stop_if_slow(r);
        if !(num3 >= 60.0) {
            return Ok(None);
        }
        return Ok(Some(pres(P_CHARGE_DUST, &[(num3 >= 120.0) as i32], &[])));
    } else if num3 < num - 15.0 {
        r.velocity_x *= 0.93;
        r.velocity_y *= 0.93;
        let mut c = None;
        if num3 == 180.0 && input.net_mode != 1 {
            target_closest(r, ctx, false)?;
            let (pcx, pcy) = player(ctx, r.target).center();
            let (cx, cy) = r.center();
            let (sx, sy) = normalize(pcx - cx, pcy - cy);
            let n27 = if sx < 0.0 { 1.0f32 } else { -1.0f32 };
            let (sx, sy) = rotated_by(sx, sy, ((0.0 - n27) * TAU / 6.0) as f64);
            c = Some(proj(cx, cy, sx, sy, 455, 50, 0.0, input.my_player, n27 * TAU / 540.0, r.who_am_i as f32));
            r.ai[2] = (to_rotation(sx, sy) + PI * 3.0) * n27;
            r.net_update = 1;
        }
        r.local_ai[1] += 0.05;
        if r.local_ai[1] > 1.0 {
            r.local_ai[1] = 1.0;
        }
        let n28 = if r.ai[2] >= 0.0 { 1.0f32 } else { -1.0f32 };
        let mut n29 = r.ai[2];
        if n29 < 0.0 {
            n29 *= -1.0;
        }
        n29 += PI * -3.0;
        n29 += n28 * TAU / 540.0;
        r.local_ai[0] = n29;
        r.ai[2] = (n29 + PI * 3.0) * n28;
        return Ok(c);
    } else {
        r.local_ai[1] = decay(r.local_ai[1], 0.07);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    fn tables_with_core() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let (ps, mut ns) = kit_tables();
        ns[2] = NpcPeer { active: 1, npc_type: 398, position_x: 1000.0, position_y: 1400.0, width: 100, height: 100, ..ns[2] };
        ns[9] = NpcPeer { active: 1, npc_type: 400, position_x: 1110.0, position_y: 1010.0, width: 40, height: 40, ..ns[9] };
        (ps, ns)
    }

    fn eye() -> NpcRecord {
        let mut r = record(81, 400);
        r.ai = [0.0, 0.0, 0.0, 2.0];
        r
    }

    #[test]
    fn eye_hovers_and_avoids_siblings() {
        let (ps, ns) = tables_with_core();
        let (r, cs) = run(81, eye(), NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert!(ids(&cs).contains(&(NPC_CMD_SERVICE, S_REFRESH_CORE)));
        assert_eq!({ r.ai }[0], 0.0);
        assert_eq!({ r.ai }[1], 1.0);
        // The sibling at the same spot pushes the eye left and up beyond the hover pull.
        assert!({ r.velocity_x } < -1.0 && { r.velocity_y } < -1.0);
    }

    #[test]
    fn eye_hexagon_spawns_dust_then_sphere() {
        let (ps, ns) = tables_with_core();
        let mut e = eye();
        e.ai[0] = 2.0;
        e.ai[1] = 53.0 + 90.0 + 53.0 + 14.0; // next tick: attack 2, num3 = 15
        let (_, cs) = run(81, e, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        let tail: Vec<_> = ids(&cs).into_iter().filter(|(k, _)| *k != NPC_CMD_SOUND).collect();
        assert_eq!(tail, vec![(NPC_CMD_SERVICE, S_REFRESH_CORE), (NPC_CMD_PRESENTATION, P_HEX_DUST), (NPC_CMD_SPAWN_PROJECTILE, 454)]);
    }
}
