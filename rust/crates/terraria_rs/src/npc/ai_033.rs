//! NPC AI style 33 (pristine NPC.cs 28137, the inline `aiStyle == 33` block): Skeletron's hands (type 36), which
//! follow the head (`Main.npc[ai[1]]`, aiStyle 32) and swipe at the player.
//!
//! Phases:
//!   0  service 3300 (refresh the head's context row: it may have moved this tick) -> 1.
//!   1  the leash; a dead or missing head kills the hand (`life = -1`, presentation 3300 HitEffect) -> 2, else 3.
//!   2  `active = false` -> 3.
//!   3  the hand states natively; done.
//!
//! Ids:
//!   presentation 3300  `HitEffect(i1, f0)`.
//!   service 3300       repack `Main.npc[i1]` into the context table (no answer).

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_HIT_EFFECT: i32 = npc_family_id(33, 0);
pub const S_REFRESH: i32 = npc_family_id(33, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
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
                let vx = r.position_x + r.width as f32 * 0.5;
                let vy = r.position_y + r.height as f32 * 0.5;
                let num528 = h.position_x + (h.width / 2) as f32 - 200.0 * r.ai[0] - vx;
                let num529 = h.position_y + 230.0 - vy;
                let num530 = len(num528, num529);
                if r.ai[2] != 99.0 {
                    if num530 > 800.0 {
                        r.ai[2] = 99.0;
                    }
                } else if num530 < 400.0 {
                    r.ai[2] = 0.0;
                }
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
            3 => {
                hand(&mut state.record, ctx)?;
                finish(state)
            }
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

fn chase7(r: &mut NpcRecord, num531: f32, num532: f32) {
    if r.velocity_x > num531 {
        if r.velocity_x > 0.0 {
            r.velocity_x *= 0.97;
        }
        r.velocity_x -= 0.05;
    }
    if r.velocity_x < num531 {
        if r.velocity_x < 0.0 {
            r.velocity_x *= 0.97;
        }
        r.velocity_x += 0.05;
    }
    if r.velocity_y > num532 {
        if r.velocity_y > 0.0 {
            r.velocity_y *= 0.97;
        }
        r.velocity_y -= 0.05;
    }
    if r.velocity_y < num532 {
        if r.velocity_y < 0.0 {
            r.velocity_y *= 0.97;
        }
        r.velocity_y += 0.05;
    }
}

/// The aim at the player (7 px/tick): (num531, num532).
fn aim(r: &NpcRecord, p: &NpcPlayer, speed: f32) -> (f32, f32) {
    let vx = r.position_x + r.width as f32 * 0.5;
    let vy = r.position_y + r.height as f32 * 0.5;
    let x = p.position_x + (p.width / 2) as f32 - vx;
    let y = p.position_y + (p.height / 2) as f32 - vy;
    let d = speed / len(x, y);
    (x * d, y * d)
}

fn rest_rotation(r: &mut NpcRecord, h: &NpcPeer) {
    let vx = r.position_x + r.width as f32 * 0.5;
    let vy = r.position_y + r.height as f32 * 0.5;
    let x = h.position_x + (h.width / 2) as f32 - 200.0 * r.ai[0] - vx;
    let y = h.position_y + 230.0 - vy;
    let _ = len(x, y);
    r.rotation = to_rotation(x, y) + 1.57;
}

fn hand(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    let h = npc_at(ctx, r.ai[1] as i32)?;
    let hcx = h.position_x + (h.width / 2) as f32;
    let me_x = r.position_x + (r.width / 2) as f32;
    if r.ai[2] == 99.0 {
        if r.position_y > h.position_y {
            if r.velocity_y > 0.0 {
                r.velocity_y *= 0.96;
            }
            r.velocity_y -= 0.1;
            if r.velocity_y > 8.0 {
                r.velocity_y = 8.0;
            }
        } else if r.position_y < h.position_y {
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.96;
            }
            r.velocity_y += 0.1;
            if r.velocity_y < -8.0 {
                r.velocity_y = -8.0;
            }
        }
        if me_x > hcx {
            if r.velocity_x > 0.0 {
                r.velocity_x *= 0.96;
            }
            r.velocity_x -= 0.5;
            if r.velocity_x > 12.0 {
                r.velocity_x = 12.0;
            }
        }
        if me_x < hcx {
            if r.velocity_x < 0.0 {
                r.velocity_x *= 0.96;
            }
            r.velocity_x += 0.5;
            if r.velocity_x < -12.0 {
                r.velocity_x = -12.0;
            }
        }
    } else if r.ai[2] == 0.0 || r.ai[2] == 3.0 {
        if h.ai[1] == 3.0 {
            encourage_despawn(r, 10);
        }
        if h.ai[1] != 0.0 {
            target_closest(r, ctx, true)?;
            let p = player_at(ctx, r.target)?;
            if p.dead != 0 {
                r.velocity_y += 0.1;
                if r.velocity_y > 16.0 {
                    r.velocity_y = 16.0;
                }
            } else {
                let (num531, num532) = aim(r, &p, 7.0);
                r.rotation = to_rotation(num531, num532) - 1.57;
                chase7(r, num531, num532);
            }
            r.ai[3] += 1.0;
            if r.ai[3] >= 600.0 {
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
        } else {
            r.ai[3] += 1.0;
            if r.ai[3] >= 300.0 {
                r.ai[2] += 1.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            if r.position_y > h.position_y + 320.0 {
                if r.velocity_y > 0.0 {
                    r.velocity_y *= 0.96;
                }
                r.velocity_y -= 0.04;
                if r.velocity_y > 3.0 {
                    r.velocity_y = 3.0;
                }
            } else if r.position_y < h.position_y + 260.0 {
                if r.velocity_y < 0.0 {
                    r.velocity_y *= 0.96;
                }
                r.velocity_y += 0.04;
                if r.velocity_y < -3.0 {
                    r.velocity_y = -3.0;
                }
            }
            let me_x = r.position_x + (r.width / 2) as f32;
            if me_x > hcx {
                if r.velocity_x > 0.0 {
                    r.velocity_x *= 0.96;
                }
                r.velocity_x -= 0.3;
                if r.velocity_x > 12.0 {
                    r.velocity_x = 12.0;
                }
            }
            if me_x < hcx - 250.0 {
                if r.velocity_x < 0.0 {
                    r.velocity_x *= 0.96;
                }
                r.velocity_x += 0.3;
                if r.velocity_x < -12.0 {
                    r.velocity_x = -12.0;
                }
            }
        }
        rest_rotation(r, &h);
    } else if r.ai[2] == 1.0 {
        rest_rotation(r, &h);
        r.velocity_x *= 0.95;
        r.velocity_y -= 0.1;
        if r.velocity_y < -8.0 {
            r.velocity_y = -8.0;
        }
        if r.position_y < h.position_y - 200.0 {
            target_closest(r, ctx, true)?;
            r.ai[2] = 2.0;
            let p = player_at(ctx, r.target)?;
            let (x, y) = aim(r, &p, 22.0);
            r.velocity_x = x;
            r.velocity_y = y;
            r.net_update = 1;
        }
    } else if r.ai[2] == 2.0 {
        let p = player_at(ctx, r.target)?;
        if r.position_y > p.position_y || r.velocity_y < 0.0 {
            r.ai[2] = 3.0;
        }
    } else if r.ai[2] == 4.0 {
        target_closest(r, ctx, true)?;
        let p = player_at(ctx, r.target)?;
        let (num540, num541) = aim(r, &p, 7.0);
        chase7(r, num540, num541);
        r.ai[3] += 1.0;
        if r.ai[3] >= 600.0 {
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            r.net_update = 1;
        }
        rest_rotation(r, &h);
    } else if r.ai[2] == 5.0 {
        let p = player_at(ctx, r.target)?;
        let me_x = r.position_x + (r.width / 2) as f32;
        let pcx = p.position_x + (p.width / 2) as f32;
        if (r.velocity_x > 0.0 && me_x > pcx) || (r.velocity_x < 0.0 && me_x < pcx) {
            r.ai[2] = 0.0;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn hand_follows_the_head_and_dies_without_it() {
        let mut t = world();
        t.1[3] = NpcPeer { active: 1, index: 3, npc_type: 35, ai_style: 32, position_x: 1000.0, position_y: 800.0, width: 80, height: 102, ..NpcPeer::default() };
        let mut r = npc(33, 36);
        r.ai = [-1.0, 3.0, 0.0, 0.0];
        r.position_x = 1240.0;
        r.position_y = 1030.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH)]);
        assert_eq!({ cs[0].ints }[1], 3);
        assert_eq!({ out.sprite_direction }, 1);
        assert_eq!({ out.ai }[3], 1.0);
        assert!({ out.velocity_x } < 0.0, "pulled back toward the head");
        t.1[3].active = 0;
        let (out, cs) = run(advance, out, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_REFRESH), (NPC_CMD_PRESENTATION, P_HIT_EFFECT)]);
        assert_eq!(({ out.life }, { out.active }), (-1, 0));
    }
}
