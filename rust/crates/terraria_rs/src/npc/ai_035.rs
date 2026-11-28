//! NPC AI style 35 (pristine NPC.cs 28722, the inline `aiStyle == 35` block): Skeletron Prime's cannon arm (type
//! 128), which hovers by the head (`Main.npc[ai[1]]`, aiStyle 32) and lobs bombs (projectile 102).
//!
//! Phases:
//!   0  service 3500 (refresh the head's context row) -> 1.
//!   1  a dead or missing head kills the arm (`life = -1`, presentation 3500 HitEffect) -> 2, else 3.
//!   2  `active = false` -> 3.
//!   3  the hover and fire modes natively (`Main.rand.Next(-40, 41)` aim jitter native, SPAWN_PROJECTILE 102) -> 4.
//!   4  done.
//!
//! Ids:
//!   presentation 3500  `HitEffect(i1, f0)`.
//!   service 3500       repack `Main.npc[i1]` into the context table (no answer).

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_HIT_EFFECT: i32 = npc_family_id(35, 0);
pub const S_REFRESH: i32 = npc_family_id(35, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| {
        let input = state.input;
        match state.phase {
            0 => {
                let i = state.record.ai[1] as i32;
                yield_to(state, 1, svc(S_REFRESH).i(1, i))
            }
            1 => {
                let r = &mut state.record;
                let h = npc_at(ctx, r.ai[1] as i32)?;
                r.sprite_direction = -(r.ai[0] as i32);
                if h.active == 0 || h.ai_style != 32 {
                    r.ai[2] += 10.0;
                    if r.ai[2] > 50.0 || input.net_mode != 2 {
                        r.life = -1;
                        return yield_to(state, 2, pres(P_HIT_EFFECT).i(1, 0).f(0, 10.0));
                    }
                }
                go(state, 3)
            }
            2 => {
                state.record.active = 0;
                go(state, 3)
            }
            3 => arm(state, ctx, rng),
            4 => finish(state),
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

fn arm(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let r = &mut state.record;
    let h = npc_at(ctx, r.ai[1] as i32)?;
    let hcx = h.position_x + (h.width / 2) as f32;
    if r.ai[2] == 0.0 {
        if h.ai[1] == 3.0 {
            encourage_despawn(r, 10);
        }
        let me_x = r.position_x + (r.width / 2) as f32;
        if h.ai[1] != 0.0 {
            r.local_ai[0] += 2.0;
            if r.position_y > h.position_y - 100.0 {
                if r.velocity_y > 0.0 {
                    r.velocity_y *= 0.96;
                }
                r.velocity_y -= 0.07;
                if r.velocity_y > 6.0 {
                    r.velocity_y = 6.0;
                }
            } else if r.position_y < h.position_y - 100.0 {
                if r.velocity_y < 0.0 {
                    r.velocity_y *= 0.96;
                }
                r.velocity_y += 0.07;
                if r.velocity_y < -6.0 {
                    r.velocity_y = -6.0;
                }
            }
            if me_x > hcx - 120.0 * r.ai[0] {
                if r.velocity_x > 0.0 {
                    r.velocity_x *= 0.96;
                }
                r.velocity_x -= 0.1;
                if r.velocity_x > 8.0 {
                    r.velocity_x = 8.0;
                }
            }
            if me_x < hcx - 120.0 * r.ai[0] {
                if r.velocity_x < 0.0 {
                    r.velocity_x *= 0.96;
                }
                r.velocity_x += 0.1;
                if r.velocity_x < -8.0 {
                    r.velocity_x = -8.0;
                }
            }
        } else {
            r.ai[3] += 1.0;
            if r.ai[3] >= 1100.0 {
                r.local_ai[0] = 0.0;
                r.ai[2] = 1.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            if r.position_y > h.position_y - 150.0 {
                if r.velocity_y > 0.0 {
                    r.velocity_y *= 0.96;
                }
                r.velocity_y -= 0.04;
                if r.velocity_y > 3.0 {
                    r.velocity_y = 3.0;
                }
            } else if r.position_y < h.position_y - 150.0 {
                if r.velocity_y < 0.0 {
                    r.velocity_y *= 0.96;
                }
                r.velocity_y += 0.04;
                if r.velocity_y < -3.0 {
                    r.velocity_y = -3.0;
                }
            }
            if me_x > hcx + 200.0 {
                if r.velocity_x > 0.0 {
                    r.velocity_x *= 0.96;
                }
                r.velocity_x -= 0.2;
                if r.velocity_x > 8.0 {
                    r.velocity_x = 8.0;
                }
            }
            if me_x < hcx + 160.0 {
                if r.velocity_x < 0.0 {
                    r.velocity_x *= 0.96;
                }
                r.velocity_x += 0.2;
                if r.velocity_x < -8.0 {
                    r.velocity_x = -8.0;
                }
            }
        }
        let mut v59x = r.position_x + r.width as f32 * 0.5;
        let mut v59y = r.position_y + r.height as f32 * 0.5;
        let mut num558 = hcx - 200.0 * r.ai[0] - v59x;
        let mut num559 = h.position_y + 230.0 - v59y;
        let mut num560 = len(num558, num559);
        r.rotation = to_rotation(num558, num559) + 1.57;
        if input.net_mode != 1 {
            r.local_ai[0] += 1.0;
            if r.local_ai[0] > 140.0 {
                r.local_ai[0] = 0.0;
                let num561 = 12.0f32;
                num560 = num561 / num560;
                num558 = -num558 * num560;
                num559 = -num559 * num560;
                num558 += d_range(rng, -40, 41)? as f32 * 0.01;
                num559 += d_range(rng, -40, 41)? as f32 * 0.01;
                v59x += num558 * 4.0;
                v59y += num559 * 4.0;
                return yield_to(state, 4, proj(v59x, v59y, num558, num559, 102, 0, 0.0, input.my_player));
            }
        }
        return finish(state);
    }
    if r.ai[2] != 1.0 {
        return finish(state);
    }
    r.ai[3] += 1.0;
    if r.ai[3] >= 300.0 {
        r.local_ai[0] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
        r.net_update = 1;
    }
    let p = player_at(ctx, r.target)?;
    let v60x = r.position_x + r.width as f32 * 0.5;
    let v60y = r.position_y + r.height as f32 * 0.5;
    let mut num565 = hcx - v60x;
    let mut num566 = p.position_y + (p.height / 2) as f32 - 80.0 - v60y;
    let mut num567 = len(num565, num566);
    num567 = 6.0 / num567;
    num565 *= num567;
    num566 *= num567;
    if r.velocity_x > num565 {
        if r.velocity_x > 0.0 {
            r.velocity_x *= 0.9;
        }
        r.velocity_x -= 0.04;
    }
    if r.velocity_x < num565 {
        if r.velocity_x < 0.0 {
            r.velocity_x *= 0.9;
        }
        r.velocity_x += 0.04;
    }
    if r.velocity_y > num566 {
        if r.velocity_y > 0.0 {
            r.velocity_y *= 0.9;
        }
        r.velocity_y -= 0.08;
    }
    if r.velocity_y < num566 {
        if r.velocity_y < 0.0 {
            r.velocity_y *= 0.9;
        }
        r.velocity_y += 0.08;
    }
    target_closest(r, ctx, true)?;
    let p = player_at(ctx, r.target)?;
    let mut v60x = r.position_x + r.width as f32 * 0.5;
    let mut v60y = r.position_y + r.height as f32 * 0.5;
    let mut num565 = p.position_x + (p.width / 2) as f32 - v60x;
    let mut num566 = p.position_y + (p.height / 2) as f32 - v60y;
    let mut num567 = len(num565, num566);
    r.rotation = to_rotation(num565, num566) - 1.57;
    if input.net_mode != 1 {
        r.local_ai[0] += 1.0;
        if r.local_ai[0] > 40.0 {
            r.local_ai[0] = 0.0;
            let num568 = 10.0f32;
            num567 = num568 / num567;
            num565 *= num567;
            num566 *= num567;
            num565 += d_range(rng, -40, 41)? as f32 * 0.01;
            num566 += d_range(rng, -40, 41)? as f32 * 0.01;
            v60x += num565 * 4.0;
            v60y += num566 * 4.0;
            return yield_to(state, 4, proj(v60x, v60y, num565, num566, 102, 0, 0.0, input.my_player));
        }
    }
    finish(state)
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn cannon_hovers_and_fires_on_its_timer() {
        let mut t = world();
        t.1[3] = NpcPeer { active: 1, index: 3, npc_type: 127, ai_style: 32, position_x: 1000.0, position_y: 800.0, width: 80, height: 102, ..NpcPeer::default() };
        let mut r = npc(35, 128);
        r.ai = [-1.0, 3.0, 0.0, 0.0];
        r.local_ai[0] = 140.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 2, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH), (NPC_CMD_SPAWN_PROJECTILE, 102)]);
        assert_eq!({ out.local_ai }[0], 0.0);
        assert_eq!({ out.ai }[3], 1.0);
        let mut r = out;
        r.ai[2] = 1.0;
        r.target = 0;
        let (out, _) = run(advance, r, NpcAiInput::default(), &t, 2, ok);
        assert_eq!({ out.local_ai }[0], 1.0);
    }
}
