//! NPC AI style 44: the flying fish / flutter slimes / blood squid family (types 509, 581, 587 and the plain fliers;
//! pristine NPC.cs 31110).
//!
//! Phases:
//!   0  wall and floor bounces. Type 587: `position += netOffset`, at alpha 255 the burst (presentation 4400) -> 1.
//!   1  type 587: fade in, while still visible the trail dust (presentation 4401) -> 2.
//!   2  type 587: `Main.rand.Next(3) == 0` the speck dust (presentation 4402) -> 3.
//!   3  type 587: `position -= netOffset`. Retargeting needs the target's `wet` for the plain fliers (service 4400)
//!      -> 4, else 4 inline.
//!   4  steering; done.
//!
//! Ids:
//!   presentation 4400/4401/4402  the type 587 dust loops (15 burst, 2 trail, 1 speck; their draws in C#).
//!   service 4400                 bool = `Main.player[i1].wet`.
//! Scratch: extra[0] = the old target, extra[1] = the old direction (the netUpdate filter).

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_BURST: i32 = npc_family_id(44, 0);
pub const P_TRAIL: i32 = npc_family_id(44, 1);
pub const P_SPECK: i32 = npc_family_id(44, 2);
pub const S_PLAYER_WET: i32 = npc_family_id(44, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            let r = &mut state.record;
            r.no_gravity = 1;
            if r.collide_x != 0 {
                r.direction = if r.old_velocity_x > 0.0 { -1 } else { 1 };
                r.velocity_x = r.direction as f32;
            }
            if r.collide_y != 0 {
                r.direction_y = if r.old_velocity_y > 0.0 { -1 } else { 1 };
                r.velocity_y = r.direction_y as f32;
            }
            if r.npc_type != 587 {
                return goto(state, 3);
            }
            r.position_x += r.net_offset_x;
            r.position_y += r.net_offset_y;
            if r.alpha == 255 {
                r.velocity_y = -6.0;
                r.net_update = 1;
                return wait(state, 1, pres(P_BURST, &[], &[]));
            }
            goto(state, 1)
        }
        1 => {
            *host = None;
            let r = &mut state.record;
            r.alpha -= 15;
            if r.alpha < 0 {
                r.alpha = 0;
            }
            if r.alpha != 0 {
                return wait(state, 2, pres(P_TRAIL, &[], &[]));
            }
            goto(state, 2)
        }
        2 => {
            *host = None;
            if draw_max(rng, 3)? == 0 {
                return wait(state, 30, pres(P_SPECK, &[], &[]));
            }
            goto(state, 30)
        }
        30 => {
            *host = None;
            let r = &mut state.record;
            r.position_x -= r.net_offset_x;
            r.position_y -= r.net_offset_y;
            goto(state, 3)
        }
        3 => {
            let r = &state.record;
            state.extra[0] = r.target;
            state.extra[1] = r.direction;
            if r.target != 255 && r.npc_type != 587 {
                let t = r.target;
                return wait(state, 4, svc(S_PLAYER_WET, &[t], &[]));
            }
            state.scratch[0] = 0;
            goto(state, 40)
        }
        4 => {
            state.scratch[0] = answer(host)?.bool_value as i32;
            goto(state, 40)
        }
        40 => {
            steer(state, ctx)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn steer(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let input = state.input;
    let target_wet = state.scratch[0] != 0;
    let (num708, num709) = (state.extra[0], state.extra[1]);
    let r = &mut state.record;
    let retarget = r.target == 255 || {
        let p = player_at(ctx, r.target);
        (r.npc_type != 587 && target_wet) || p.dead != 0 || {
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            can_hit(cx, cy, 1, 1, px, py, 1, 1)?
        }
    };
    if retarget {
        r.ai[0] = 90.0;
        target_closest(r, ctx, true)?;
    } else if r.ai[0] > 0.0 {
        r.ai[0] -= 1.0;
        target_closest(r, ctx, true)?;
    }
    if r.net_update != 0 && num708 == r.target && num709 == r.direction {
        r.net_update = 0;
    }
    let mut num710 = 0.05f32;
    let mut num711 = 0.01f32;
    let mut num712 = 3.0f32;
    let mut num713 = 1.0f32;
    let mut num714 = 30.0f32;
    let mut num715 = 100.0f32;
    let p = player_at(ctx, r.target);
    let num716 = (r.position_x + (r.width / 2) as f32 - (p.position_x + (p.width / 2) as f32)).abs();
    let mut num717 = p.position_y - (r.height / 2) as f32;
    if r.npc_type == 509 || r.npc_type == 581 {
        if r.npc_type == 509 {
            num710 = 0.08;
            num711 = 0.03;
            num712 = 4.5;
        } else {
            num710 = 0.06;
            num711 = 0.02;
            num712 = 4.0;
        }
        num713 = 2.0;
        num714 = 40.0;
        num715 = 150.0;
        num717 = p.center().1 - (r.height / 2) as f32;
        r.rotation = r.velocity_x * 0.1;
        for n in ctx.npcs.iter().take(NPC_SLOTS) {
            if n.index != r.who_am_i
                && n.active != 0
                && n.npc_type == r.npc_type
                && (r.position_x - n.position_x).abs() + (r.position_y - n.position_y).abs() < r.width as f32
            {
                if r.position_x < n.position_x {
                    r.velocity_x -= 0.05;
                } else {
                    r.velocity_x += 0.05;
                }
                if r.position_y < n.position_y {
                    r.velocity_y -= 0.05;
                } else {
                    r.velocity_y += 0.05;
                }
            }
        }
    } else if r.npc_type == 587 {
        num710 = 0.13;
        num711 = 0.09;
        num712 = 6.5;
        num713 = 3.5;
        num714 = 0.0;
        num715 = 250.0;
        num717 = p.position_y;
        if input.day_time != 0 {
            num717 = 0.0;
            r.direction *= -1;
        }
    }
    if r.ai[0] <= 0.0 {
        num712 *= 0.8;
        num710 *= 0.7;
        num717 = r.center().1 + (r.direction_y * 1000) as f32;
        if r.velocity_x < 0.0 {
            r.direction = -1;
        } else if r.velocity_x > 0.0 || r.direction == 0 {
            r.direction = 1;
        }
    }
    if num716 > num714 {
        if r.direction == -1 && r.velocity_x > -num712 {
            r.velocity_x -= num710;
            if r.velocity_x > num712 {
                r.velocity_x -= num710;
            } else if r.velocity_x > 0.0 {
                r.velocity_x -= num710 / 2.0;
            }
            if r.velocity_x < -num712 {
                r.velocity_x = -num712;
            }
        } else if r.direction == 1 && r.velocity_x < num712 {
            r.velocity_x += num710;
            if r.velocity_x < -num712 {
                r.velocity_x += num710;
            } else if r.velocity_x < 0.0 {
                r.velocity_x += num710 / 2.0;
            }
            if r.velocity_x > num712 {
                r.velocity_x = num712;
            }
        }
    }
    if num716 > num715 {
        num717 -= num715 / 2.0;
    }
    if r.position_y < num717 {
        r.velocity_y += num711;
        if r.velocity_y < 0.0 {
            r.velocity_y += num711;
        }
    } else {
        r.velocity_y -= num711;
        if r.velocity_y > 0.0 {
            r.velocity_y -= num711;
        }
    }
    if r.velocity_y < -num713 {
        r.velocity_y = -num713;
    }
    if r.velocity_y > num713 {
        r.velocity_y = num713;
    }
    if r.npc_type != 587 && r.wet != 0 {
        if r.velocity_y > 0.0 {
            r.velocity_y *= 0.95;
        }
        r.velocity_y -= 0.5;
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn flier_asks_wet_and_steers() {
        with_grid(|| {
            let (ps, ns) = world();
            let (r, cs) = run(advance, npc(44, 49), input(), &ps, &ns, 1, ok).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_PLAYER_WET)]);
            assert_eq!({ r.ai }[0], 90.0, "the player is in sight on the empty grid");
            assert!({ r.velocity_x } > 0.0);
        });
    }

    #[test]
    fn blood_squid_fades_in_with_dust() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = npc(44, 587);
            n.alpha = 255;
            let (r, cs) = run(advance, n, input(), &ps, &ns, 1, ok).unwrap();
            assert_eq!(&ids(&cs)[..2], &[(NPC_CMD_PRESENTATION, P_BURST), (NPC_CMD_PRESENTATION, P_TRAIL)]);
            assert_eq!({ r.alpha }, 240);
            assert_eq!(({ r.position_x }, { r.position_y }), (400.0, 400.0));
        });
    }
}
