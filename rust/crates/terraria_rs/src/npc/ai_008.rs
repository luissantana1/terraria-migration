//! NPC AI style 8 (pristine NPC.cs 20882, the inline `aiStyle == 8` block): the teleporting casters -- goblin
//! sorcerer (29), dark caster (32), fire imp (24), tim (45), rune wizard (172), the dungeon casters (281..286), 533
//! and 693.
//!
//! Phases:
//!   0  red-hat check, TargetClosest, friction, init; a pending teleport (ai[2], ai[3] != 0): `position +=
//!      netOffset`, presentation 800 (vanish: sound + dust) -> 1.
//!   1  `position -= netOffset`, move to the target tile, presentation 800 (appear) -> 2.
//!   2  the cast timer per type natively; at 650 on a non-client service 800 (teleport spot search) -> 3.
//!   3  the cast: 533 service 801 (sound + spawn search); 24 presentation 801 (Item8) -> 4 (SPAWN_NPC 25);
//!      281..286 service 802 (the aimed shot); 29/45/32 presentation 801 -> 5 (SPAWN_NPC); 693 presentation 801
//!      -> 6 (service 803, the book bolt); 172 the aimed bolt (draws native, service 804) -> 7.
//!   4..6 the spawns after the sound -> 7.
//!   7  presentation 802 (the ambient dust/light per type, every draw in C#) -> 8.
//!   8  done.
//!
//! Ids:
//!   presentation 800  i1 = 0 vanish / 1 appear: `SoundEngine.PlaySound(SoundID.Item8, position)` and the 50 dusts
//!                     of the type (draws in C#).
//!   presentation 801  `SoundEngine.PlaySound(SoundID.Item8, position)`.
//!   presentation 802  the per-type ambient block (`position += netOffset` ... `position -= netOffset`).
//!   service 800       the `ai[0] >= 650` teleport block (`AI_AttemptToFindTeleportSpot[NearBooks]`, i1 = num91).
//!   service 801       type 533: Item8 sound and the projectile 596 placement loop (draws in C#).
//!   service 802       types 281..286: the aimed shot (draws, damage scaling and the projectile modifiers in C#).
//!   service 803       type 693: the book search and projectile 1092 (draws in C#).
//!   service 804       type 172: projectile 129 at (f0, f1) with velocity (f2, f3), damage 40, then `timeLeft = 300`.
//! Scratch: extra[0] = flag4 (red-hat adjustments).

use super::*;

pub(super) mod kit;
use kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_TELEPORT_FX: i32 = npc_family_id(8, 0);
pub const P_ITEM8: i32 = npc_family_id(8, 1);
pub const P_AMBIENT: i32 = npc_family_id(8, 2);
pub const S_TELEPORT_SEARCH: i32 = npc_family_id(8, 0);
pub const S_SPIRIT_CAST: i32 = npc_family_id(8, 1);
pub const S_SKELETON_SHOT: i32 = npc_family_id(8, 2);
pub const S_BOOK_BOLT: i32 = npc_family_id(8, 3);
pub const S_RUNE_BOLT: i32 = npc_family_id(8, 4);

/// `RedHatSkeletronAdjustmentsEnabled()`.
fn red_hat(r: &NpcRecord) -> bool {
    let t = r.npc_type;
    if (t != 35 || r.ai[3] != 1.0) && (t != 36 || r.local_ai[3] != 1.0) && (t != 32 || r.local_ai[3] != 1.0) {
        if t == 33 {
            return r.ai[3] == 1.0;
        }
        return false;
    }
    true
}

/// `AI_GlobalFiringDistanceCheck(shootPos, targetPos)`.
fn firing_distance_check(sx: f32, sy: f32, tx: f32, ty: f32) -> bool {
    let (cx, cy) = (tx as i32, ty as i32);
    let (mut x, mut y, mut w, mut h) = (cx - 1920 / 2, cy - 1200 / 2, 1920, 1200);
    x += 50;
    y += 50;
    w -= 100;
    h -= 100;
    let (px, py) = (sx as i32, sy as i32);
    x <= px && px < x + w && y <= py && py < y + h
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| {
        let input = state.input;
        match state.phase {
            0 => {
                let r = &mut state.record;
                let mut flag4 = red_hat(r);
                if r.npc_type == 32 {
                    let num70 = find_first_npc(ctx, 35);
                    if num70 >= 0 && npc_at(ctx, num70)?.ai[3] == 1.0 {
                        r.local_ai[3] = 1.0;
                        flag4 = true;
                    }
                }
                state.extra[0] = flag4 as i32;
                let r = &mut state.record;
                target_closest(r, ctx, true)?;
                r.velocity_x *= 0.93;
                if r.velocity_x > -0.1 && r.velocity_x < 0.1 {
                    r.velocity_x = 0.0;
                }
                if r.ai[0] == 0.0 {
                    r.ai[0] = 500.0;
                    if r.npc_type == 693 {
                        r.local_ai[1] = 150.0;
                    }
                }
                if r.npc_type == 172 {
                    if r.alpha < 255 {
                        r.alpha += 1;
                    }
                    if r.just_hit != 0 {
                        r.alpha = 0;
                    }
                }
                if r.ai[2] != 0.0 && r.ai[3] != 0.0 {
                    add_net_offset(r);
                    if r.npc_type == 172 {
                        r.alpha = 255;
                    }
                    return yield_to(state, 1, pres(P_TELEPORT_FX).i(1, 0));
                }
                go(state, 2)
            }
            1 => {
                let r = &mut state.record;
                sub_net_offset(r);
                r.position_x = r.ai[2] * 16.0 - (r.width / 2) as f32 + 8.0;
                r.position_y = r.ai[3] * 16.0 - r.height as f32;
                r.net_offset_x *= 0.0;
                r.net_offset_y *= 0.0;
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                yield_to(state, 2, pres(P_TELEPORT_FX).i(1, 1))
            }
            2 => {
                let flag4 = state.extra[0] != 0;
                let r = &mut state.record;
                let ty = r.npc_type;
                r.ai[0] += 1.0;
                if ty == 693 {
                    r.local_ai[0] += 1.0;
                    if r.local_ai[2] > 0.0 {
                        r.local_ai[2] -= 1.0;
                    }
                    if r.local_ai[3] == 0.0 && r.local_ai[0] > 1.0 {
                        r.local_ai[3] = r.direction as f32;
                    }
                }
                let p = player_at(ctx, r.target)?;
                let (cx, cy) = r.center();
                let (pcx, pcy) = p.center();
                let mut flag5 = firing_distance_check(cx, cy, pcx, pcy);
                if ty == 29 {
                    flag5 = true;
                }
                let a0 = r.ai[0];
                if ty == 283 || ty == 284 {
                    if flag5 && (a0 == 100.0 || a0 == 150.0 || a0 == 200.0 || a0 == 250.0 || a0 == 300.0) {
                        r.ai[1] = 30.0;
                        r.net_update = 1;
                    }
                    if r.ai[0] >= 450.0 {
                        r.ai[0] = 700.0;
                    }
                } else if ty == 172 {
                    if flag5 && (a0 == 75.0 || a0 == 150.0 || a0 == 225.0 || a0 == 300.0 || a0 == 375.0 || a0 == 450.0) {
                        r.ai[1] = 30.0;
                        r.net_update = 1;
                    }
                } else if ty == 533 {
                    if flag5 && a0 == 180.0 {
                        r.ai[1] = 181.0;
                        r.net_update = 1;
                    }
                } else if ty == 281 || ty == 282 {
                    if flag5 && [100.0, 120.0, 140.0, 200.0, 220.0, 240.0, 300.0, 320.0, 340.0].contains(&a0) {
                        r.ai[1] = 30.0;
                        r.net_update = 1;
                    }
                    if r.ai[0] >= 540.0 {
                        r.ai[0] = 700.0;
                    }
                } else {
                    if input.get_good_world != 0 && ty == 24 && find_first_npc(ctx, 113) >= 0 {
                        r.ai[0] += 1.0;
                        if r.ai[0] % 2.0 == 1.0 {
                            r.ai[0] -= 1.0;
                        }
                    }
                    if flag4 {
                        r.ai[0] += 1.0;
                        if r.ai[0] % 2.0 == 1.0 {
                            r.ai[0] -= 1.0;
                        }
                    }
                    let a0 = r.ai[0];
                    if flag5 && (a0 == 100.0 || a0 == 200.0 || a0 == 300.0) {
                        r.ai[1] = 30.0;
                        r.net_update = 1;
                    }
                }
                if (ty == 285 || ty == 286) && r.ai[0] > 400.0 {
                    r.ai[0] = 650.0;
                }
                if ty == 533 && r.ai[0] >= 360.0 {
                    r.ai[0] = 650.0;
                }
                if r.ai[0] >= 650.0 && input.net_mode != 1 {
                    r.ai[0] = 1.0;
                    let num91 = if ty == 24 { 5 } else { 20 };
                    return yield_to(state, 3, svc(S_TELEPORT_SEARCH).i(1, num91));
                }
                go(state, 3)
            }
            3 => cast(state, ctx, rng),
            4 => {
                let r = &state.record;
                if input.net_mode != 1 {
                    let c = spawn_npc(r.position_x as i32 + r.width / 2 + r.direction * 8, r.position_y as i32 + 20, 25, 0, 1);
                    return yield_to(state, 7, c);
                }
                go(state, 7)
            }
            5 => {
                let flag4 = state.extra[0] != 0;
                let r = &state.record;
                if input.net_mode != 1 {
                    let (x, y) = (r.position_x as i32 + r.width / 2, r.position_y as i32 - 8);
                    let c = match r.npc_type {
                        29 => Some(spawn_npc(x, y, 30, 0, 1)),
                        45 => Some(spawn_npc(x, y, 665, 0, 1)),
                        32 => Some(spawn_npc(x, y, 33, 0, 1).f(3, if flag4 { 1.0 } else { 0.0 })),
                        _ => None,
                    };
                    if let Some(c) = c {
                        return yield_to(state, 7, c);
                    }
                }
                go(state, 7)
            }
            6 => {
                if input.net_mode != 1 {
                    return yield_to(state, 7, svc(S_BOOK_BOLT));
                }
                go(state, 7)
            }
            7 => yield_to(state, 8, pres(P_AMBIENT)),
            8 => finish(state),
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

fn cast(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let r = &mut state.record;
    if r.ai[1] <= 0.0 {
        return go(state, 7);
    }
    let num92 = 25.0f32;
    r.ai[1] -= 1.0;
    let ty = r.npc_type;
    if ty == 533 {
        if r.ai[1] % 30.0 == 0.0 && r.ai[1] / 30.0 < 5.0 {
            return yield_to(state, 7, svc(S_SPIRIT_CAST));
        }
        return go(state, 7);
    }
    if ty == 24 {
        if r.ai[1] == 10.0 {
            return yield_to(state, 4, pres(P_ITEM8));
        }
        return go(state, 7);
    }
    if r.ai[1] != num92 {
        return go(state, 7);
    }
    if (281..=286).contains(&ty) {
        if input.net_mode != 1 {
            return yield_to(state, 7, svc(S_SKELETON_SHOT));
        }
        return go(state, 7);
    }
    if ty == 693 {
        return yield_to(state, 6, pres(P_ITEM8));
    }
    if ty == 172 {
        if input.net_mode != 1 {
            let p = player_at(ctx, r.target)?;
            let num107 = 10.0f32;
            let v14x = r.position_x + r.width as f32 * 0.5;
            let v14y = r.position_y + r.height as f32 * 0.5;
            let mut num108 = p.position_x + p.width as f32 * 0.5 - v14x + d_range(rng, -10, 11)? as f32;
            let mut num109 = p.position_y + p.height as f32 * 0.5 - v14y + d_range(rng, -10, 11)? as f32;
            let mut num110 = len(num108, num109);
            num110 = num107 / num110;
            num108 *= num110;
            num109 *= num110;
            r.local_ai[0] = 0.0;
            return yield_to(state, 7, svc(S_RUNE_BOLT).f(0, v14x).f(1, v14y).f(2, num108).f(3, num109));
        }
        return go(state, 7);
    }
    yield_to(state, 5, pres(P_ITEM8))
}

#[cfg(test)]
mod tests {
    use super::kit::test::*;
    use super::*;

    #[test]
    fn caster_counts_up_and_casts_a_spawn() {
        let t = world();
        let mut r = npc(8, 29);
        r.ai = [99.0, 0.0, 0.0, 0.0];
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_AMBIENT)]);
        assert_eq!(({ out.ai }[0], { out.ai }[1]), (100.0, 29.0));
        let mut r = out;
        r.ai[1] = 26.0;
        let (_, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(cs.iter().map(|c| c.kind).collect::<Vec<_>>(), vec![NPC_CMD_PRESENTATION, NPC_CMD_SPAWN_NPC, NPC_CMD_PRESENTATION]);
        assert_eq!({ cs[1].ints }[2], 30);
    }

    #[test]
    fn pending_teleport_moves_and_search_runs_at_650() {
        let t = world();
        let mut r = npc(8, 32);
        r.ai = [649.0, 0.0, 70.0, 60.0];
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_TELEPORT_FX), (NPC_CMD_PRESENTATION, P_TELEPORT_FX), (NPC_CMD_SERVICE, S_TELEPORT_SEARCH), (NPC_CMD_PRESENTATION, P_AMBIENT)]);
        assert_eq!(({ out.position_x }, { out.position_y }), (70.0 * 16.0 - 15.0 + 8.0, 60.0 * 16.0 - 30.0));
        assert_eq!(({ out.ai }[0], { out.ai }[2]), (1.0, 0.0));
    }

    #[test]
    fn firing_check_box() {
        assert!(firing_distance_check(100.0, 100.0, 120.0, 90.0));
        assert!(!firing_distance_check(1000.0, 100.0, 0.0, 100.0));
    }
}
