//! NPC AI style 79, the Moon Lord's head (pristine `NPC.AI_079_MoonLordHead`, NPC.cs ~42552), as a phase machine over
//! the shared pump (npc.rs).
//!
//! Native: the attack table walk, the eye aim, every state write, targeting. Host: a fresh peer row of the core (it
//! updates earlier in the tick), `HitEffect`, `PopAllAttachedProjectilesAndTakeDamageForThem`, the eye-charge dust,
//! the projectiles, the attack-2 world scans (deathray per player, phantasmal sphere spawns from the projectile list)
//! and the getGoodWorld bolt burst (its draws in C#). The branch's state writes happen before its one host command,
//! which reads none of them (only spawns and dust). C# side: csharp/common/PortDiag/NpcStyle79.cs.
//!
//! Locals across yields: extra[1] `num3`, extra[2] `num4` (the eye/mouth openness targets of the tail).

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: `HitEffect()`.
pub const P_HIT_EFFECT: i32 = npc_family_id(79, 0);
/// Presentation: the eye-charge dust, i1 = `num9` (0 or 1; draws in C#).
pub const P_CHARGE_DUST: i32 = npc_family_id(79, 1);
/// Service: repack the core's peer row (NPC i1).
pub const S_REFRESH_CORE: i32 = npc_family_id(79, 0);
/// Service: `PopAllAttachedProjectilesAndTakeDamageForThem()`.
pub const S_POP: i32 = npc_family_id(79, 1);
/// Service: the getGoodWorld burst of thirty projectile 1021 (draws in C#).
pub const S_GOOD_WORLD_BURST: i32 = npc_family_id(79, 2);
/// Service: attack 2 at tick i1: 0 = deathray sweep per nearby player (projectile 456), 120/180/240 = a phantasmal
/// sphere NPC 401 per 456 projectile on a buffed player.
pub const S_ATTACK2: i32 = npc_family_id(79, 3);

const PH_CORE: u16 = 1;
const PH_KILLED: u16 = 2;
const PH_POP: u16 = 3;
const PH_MAIN: u16 = 4;
const PH_TAIL: u16 = 5;

/// `MoonLordAttacksArray[2, 0..2, 0..5]`: the head's attack types and their durations.
const ATTACK_TYPES: [i32; 5] = [3, 0, 2, 3, 1];
const ATTACK_TICKS: [i32; 5] = [180, 30, 435, 180, 375];

const PI: f32 = std::f32::consts::PI;
const TAU: f32 = PI * 2.0;
const EYE: (f32, f32) = (27.0, 59.0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let core = state.record.ai[3] as i32;
            yld(state, PH_CORE, svc(S_REFRESH_CORE, &[core], &[]))
        }
        PH_CORE => {
            let core = peer(ctx, state.record.ai[3] as i32);
            if core.active == 0 || core.npc_type != 398 {
                state.record.life = 0;
                return yld(state, PH_KILLED, pres(P_HIT_EFFECT, &[], &[]));
            }
            goto(state, PH_POP)
        }
        PH_KILLED => {
            state.record.active = 0;
            goto(state, PH_POP)
        }
        PH_POP => {
            if state.record.local_ai[3] == 13.0 && state.record.dont_take_damage == 0 {
                return yld(state, PH_MAIN, svc(S_POP, &[], &[]));
            }
            goto(state, PH_MAIN)
        }
        PH_MAIN => {
            let core = peer(ctx, state.record.ai[3] as i32);
            let r = &mut state.record;
            r.dont_take_damage = (r.local_ai[3] >= 15.0) as u8;
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
            let (ccx, ccy) = core.center();
            set_center(r, ccx + 0.0, ccy + -400.0);
            let mut num = 0.0f32;
            let mut num2;
            let (mut num3, mut num4) = (0i32, 0i32);
            r.ai[1] += 1.0;
            let mut i = 0usize;
            let mut num6 = 0i32;
            loop {
                if i >= 5 {
                    break;
                }
                num2 = ATTACK_TICKS[i] as f32;
                if !(num2 + num6 as f32 <= r.ai[1]) {
                    break;
                }
                num6 += num2 as i32;
                i += 1;
            }
            if i == 5 {
                i = 0;
                r.ai[1] = 0.0;
                num6 = 0;
            }
            num2 = ATTACK_TICKS[i] as f32;
            if r.ai[0] >= 0.0 {
                let num7 = r.ai[0];
                r.ai[0] = ATTACK_TYPES[i] as f32;
                num = (r.ai[1] as i32 - num6) as f32;
                if r.ai[0] != num7 {
                    r.net_update = 1;
                }
            }
            let mut command: Option<NpcCommand> = None;
            let a0 = r.ai[0];
            if a0 == -3.0 {
                r.damage = 0;
                r.dont_take_damage = 1;
                r.rotation = lerp(r.rotation, PI / 12.0, 0.07);
                r.ai[2] += 1.0;
                if r.ai[2] >= 32.0 {
                    r.ai[2] = 0.0;
                }
                if r.ai[2] < 0.0 {
                    r.ai[2] = 0.0;
                }
                if r.local_ai[2] < 14.0 {
                    r.local_ai[2] += 1.0;
                }
            } else if a0 == -2.0 {
                if core.ai[0] == 2.0 {
                    r.ai[0] = -3.0;
                    return done(state);
                }
                r.damage = 0;
                r.dont_take_damage = 1;
                r.ai[2] += 1.0;
                if r.ai[2] >= 32.0 {
                    r.ai[2] = 0.0;
                }
                if r.ai[2] < 0.0 {
                    r.ai[2] = 0.0;
                }
            } else if a0 == 0.0 {
                num4 = 3;
                target_closest(r, ctx, false)?;
                let (pcx, pcy) = player(ctx, r.target).center();
                let (cx, cy) = r.center();
                let (vx, vy) = (pcx - cx - 0.0, pcy - cy - -22.0);
                let mut n8 = len(vx, vy) / 500.0;
                if n8 > 1.0 {
                    n8 = 1.0;
                }
                n8 = 1.0 - n8;
                n8 *= 2.0;
                if n8 > 1.0 {
                    n8 = 1.0;
                }
                r.local_ai[0] = to_rotation(vx, vy);
                r.local_ai[1] = n8;
                r.local_ai[2] = lerp(r.local_ai[2], 1.0, 0.2);
            }
            let a0 = r.ai[0];
            if a0 == 1.0 {
                if num == 3.0 {
                    target_closest(r, ctx, false)?;
                }
                if num < 180.0 {
                    r.local_ai[1] -= 0.05;
                    if r.local_ai[1] < 0.0 {
                        r.local_ai[1] = 0.0;
                    }
                    if num >= 60.0 {
                        command = Some(pres(P_CHARGE_DUST, &[(num >= 120.0) as i32], &[]));
                    }
                } else if num < num2 - 15.0 {
                    if num == 180.0 && input.net_mode != 1 {
                        let (pcx, pcy) = player(ctx, r.target).center();
                        let (cx, cy) = r.center();
                        let (sx, sy) = normalize(pcx - cx, pcy - cy);
                        let n13 = if sx < 0.0 { 1.0f32 } else { -1.0f32 };
                        let (sx, sy) = rotated_by(sx, sy, ((0.0 - n13) * TAU / 6.0) as f64);
                        command = Some(proj(cx, cy, sx, sy, 455, 75, 0.0, input.my_player, n13 * TAU / 540.0, r.who_am_i as f32));
                        r.ai[2] = (to_rotation(sx, sy) + PI * 3.0) * n13;
                        r.net_update = 1;
                    }
                    r.local_ai[1] += 0.05;
                    if r.local_ai[1] > 1.0 {
                        r.local_ai[1] = 1.0;
                    }
                    let n14 = if r.ai[2] >= 0.0 { 1.0f32 } else { -1.0f32 };
                    let mut n15 = r.ai[2];
                    if n15 < 0.0 {
                        n15 *= -1.0;
                    }
                    n15 += PI * -3.0;
                    n15 += n14 * TAU / 540.0;
                    r.local_ai[0] = n15;
                    r.ai[2] = (n15 + PI * 3.0) * n14;
                } else {
                    r.local_ai[1] -= 0.07;
                    if r.local_ai[1] < 0.0 {
                        r.local_ai[1] = 0.0;
                        if input.net_mode != 1 && input.get_good_world != 0 {
                            command = Some(svc(S_GOOD_WORLD_BURST, &[], &[]));
                        }
                    }
                    num4 = 3;
                }
            } else if a0 == 2.0 {
                num3 = 2;
                num4 = 3;
                if input.net_mode != 1 && (num == 0.0 || num == 120.0 || num == 180.0 || num == 240.0) {
                    command = Some(svc(S_ATTACK2, &[num as i32], &[]));
                }
            } else if a0 == 3.0 {
                if num as f64 == 1.0 {
                    target_closest(r, ctx, false)?;
                    r.net_update = 1;
                }
                let p = player(ctx, r.target);
                let (pcx, pcy) = p.center();
                let (cx, cy) = r.center();
                let (vx, vy) = (pcx + p.velocity_x * 20.0 - cx, pcy + p.velocity_y * 20.0 - cy);
                if num < num2 - 14.0 - 5.0 {
                    r.local_ai[0] = angle_lerp(r.local_ai[0], to_rotation(vx, vy), 0.5);
                    r.local_ai[1] += 0.05;
                }
                if r.local_ai[1] > 1.0 {
                    r.local_ai[1] = 1.0;
                }
                if num == num2 - 35.0 {
                    command = Some(sound(4, r.position_x as i32, r.position_y as i32, 6));
                }
                if (num == num2 - 14.0 || num == num2 - 7.0 || num == num2) && input.net_mode != 1 {
                    let (ex, ey) = vector2_from_elipse(rot_vec(r.local_ai[0]), (EYE.0 * r.local_ai[1], EYE.1 * r.local_ai[1]));
                    let (dx, dy) = rot_vec(r.local_ai[0]);
                    command = Some(proj(cx + ex, cy + ey, dx * 8.0, dy * 8.0, 462, 30, 0.0, input.my_player, 0.0, 0.0));
                }
            }
            state.extra[1] = num3;
            state.extra[2] = num4;
            match command {
                Some(c) => yld(state, PH_TAIL, c),
                None => goto(state, PH_TAIL),
            }
        }
        PH_TAIL => {
            let (num3, num4) = (state.extra[1], state.extra[2]);
            let r = &mut state.record;
            let n19 = num3 * 7;
            if (n19 as f32) > r.local_ai[2] {
                r.local_ai[2] += 1.0;
            }
            if (n19 as f32) < r.local_ai[2] {
                r.local_ai[2] -= 1.0;
            }
            if r.local_ai[2] < 0.0 {
                r.local_ai[2] = 0.0;
            }
            if r.local_ai[2] > 14.0 {
                r.local_ai[2] = 14.0;
            }
            let n20 = num4 * 5;
            if (n20 as f32) > r.local_ai[3] {
                r.local_ai[3] += 1.0;
            }
            if (n20 as f32) < r.local_ai[3] {
                r.local_ai[3] -= 1.0;
            }
            // Pristine clamps localAI[2] here, not localAI[3].
            if r.local_ai[3] < 0.0 {
                r.local_ai[2] = 0.0;
            }
            if r.local_ai[3] > 15.0 {
                r.local_ai[2] = 15.0;
            }
            done(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    fn tables_with_core() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let (ps, mut ns) = kit_tables();
        ns[2] = NpcPeer { active: 1, npc_type: 398, position_x: 1000.0, position_y: 1400.0, width: 100, height: 100, ..ns[2] };
        (ps, ns)
    }

    fn head() -> NpcRecord {
        let mut r = record(79, 397);
        r.ai = [0.0, 0.0, 0.0, 2.0];
        r
    }

    #[test]
    fn head_walks_the_attack_table() {
        let (ps, ns) = tables_with_core();
        let (r, cs) = run(79, head(), NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH_CORE)]);
        // ai[1] = 1 is inside the first entry (attack 3, 180 ticks): num = 1 targets.
        assert_eq!({ r.ai }[0], 3.0);
        assert_eq!({ r.ai }[1], 1.0);
        assert_eq!(r.center(), (1050.0, 1050.0));
    }

    #[test]
    fn head_without_core_dies() {
        let (ps, ns) = kit_tables();
        let (r, cs) = run(79, head(), NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!({ cs[1].ints }[0], P_HIT_EFFECT);
        assert_eq!({ r.active }, 0);
    }

    #[test]
    fn head_fires_the_bolt_burst() {
        let (ps, ns) = tables_with_core();
        let mut h = head();
        h.ai[1] = 165.0; // num = 166 = 180 - 14 on the next tick
        let (_, cs) = run(79, h, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(cs.last().map(|c| (c.kind, c.ints[0])), Some((NPC_CMD_SPAWN_PROJECTILE, 462)));
    }
}
