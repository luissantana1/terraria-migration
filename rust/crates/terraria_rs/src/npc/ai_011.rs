//! NPC AI style 11, Skeletron's head (pristine `NPC.AI()` inline block, NPC.cs 22022), as a phase machine over the
//! shared pump (npc.rs). The batch kit in `ai_011/kit.rs` is shared with the other styles of this port batch.
//!
//! Native: targeting, the expert hand count (peer table), the skull aim (all its draws), the spin / chase / despawn
//! movement. Host: hand spawning, the skull projectile (damage scaling + timeLeft), the red-hat cursed-skull spawn loop
//! (its draws in C#), the lerped contact damage, the taunt and the dust.
//!
//! Locals that survive a yield: extra[0] = expert hand count (`num173`), extra[1] = the `player2` index.

use super::*;

pub(super) mod kit;
use kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 11 block).
pub const P_TAUNT: i32 = npc_family_id(11, 0); // ChatHelper.BroadcastChatMessage("SkeletronText.Taunt" + i1)
pub const P_DUST: i32 = npc_family_id(11, 1); // the trailing dust block (draws in C#)
// Service ids.
pub const S_SPAWN_HANDS: i32 = npc_family_id(11, 0); // the two NewNPC(36) hands with their ai / target / netUpdate
pub const S_SKULL: i32 = npc_family_id(11, 1); // projectile 270 at (f0, f1) velocity (f2, f3), damage scaled, timeLeft 300
pub const S_RED_HAT_SPAWN: i32 = npc_family_id(11, 2); // CountNPCS(32) < i1: the 1000-try cursed skull spawn (draws in C#)
pub const S_DAMAGE_LERP: i32 = npc_family_id(11, 3); // int = GetAttackDamage_LerpBetweenFinalValues(f0, f1)

const PH_SOUND1: u16 = 1;
const PH_TARGET: u16 = 2;
const PH_EXPERT: u16 = 3;
const PH_BRANCH: u16 = 4;
const PH_MOVE0: u16 = 5;
const PH_SPIN_COUNT: u16 = 6;
const PH_SPIN_SOUND: u16 = 7;
const PH_SPIN_DAMAGE: u16 = 8;
const PH_SPIN_MOVE: u16 = 9;
const PH_DUST: u16 = 10;
const PH_DUST_DONE: u16 = 11;

pub(crate) fn red_hat(r: &NpcRecord) -> bool {
    let (t, a3, l3) = (r.npc_type, r.ai[3], r.local_ai[3]);
    (t == 35 && a3 == 1.0) || (t == 36 && l3 == 1.0) || (t == 32 && l3 == 1.0) || (t == 33 && a3 == 1.0)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn far(r: &NpcRecord, p: &NpcPlayer) -> bool {
    p.dead != 0 || (r.position_x - p.position_x).abs() > 2000.0 || (r.position_y - p.position_y).abs() > 2000.0
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            r.reflects_projectiles = 0;
            r.defense = r.def_defense;
            if r.ai[0] == 0.0 && input.net_mode != 1 {
                target_closest(r, ctx, true)?;
                r.ai[0] = 1.0;
                if r.npc_type != 68 {
                    return yld(state, PH_SOUND1, svc(S_SPAWN_HANDS, &[], &[]));
                }
            }
            goto(state, PH_SOUND1)
        }
        PH_SOUND1 => {
            let r = &mut state.record;
            if (r.npc_type == 68 || input.net_mode == 1) && r.local_ai[0] == 0.0 {
                r.local_ai[0] = 1.0;
                let c = sound(15, r.position_x as i32, r.position_y as i32, 0);
                return yld(state, PH_TARGET, c);
            }
            goto(state, PH_TARGET)
        }
        PH_TARGET => {
            let r = &mut state.record;
            if far(r, &player(ctx, r.target)) {
                target_closest(r, ctx, true)?;
                if far(r, &player(ctx, r.target)) {
                    r.ai[1] = 3.0;
                }
            }
            state.extra[1] = r.target;
            let r = &mut state.record;
            if (r.npc_type == 68 || is_it_day(&input)) && r.ai[1] != 3.0 && r.ai[1] != 2.0 {
                r.ai[1] = 2.0;
                let c = sound(15, r.position_x as i32, r.position_y as i32, 0);
                return yld(state, PH_EXPERT, c);
            }
            goto(state, PH_EXPERT)
        }
        PH_EXPERT => {
            let mut hands = 0;
            if input.expert_mode != 0 {
                hands = count_npcs(ctx, state.record.npc_type + 1);
                let r = &mut state.record;
                r.defense += hands * 25;
                if (hands < 2 || (r.life as f64) < r.life_max as f64 * 0.75) && r.ai[1] == 0.0 {
                    let mut num175 = 80.0f32;
                    if hands == 0 {
                        num175 /= 2.0;
                    }
                    if input.get_good_world != 0 {
                        num175 *= 0.8;
                    }
                    if input.net_mode != 1 && r.ai[2] % num175 == 0.0 {
                        let p = player(ctx, state.extra[1]);
                        let (cx, cy) = r.center();
                        if can_hit_points(cx, cy, 1, 1, p.position_x, p.position_y, p.width, p.height)? {
                            let mut num176 = 3.0f32;
                            if hands == 0 {
                                num176 += 2.0;
                            }
                            let (pcx, pcy) = p.center();
                            let mut num177 = pcx - cx + nrange(rng, -20, 21)? as f32;
                            let mut num178 = pcy - cy + nrange(rng, -20, 21)? as f32;
                            let mut num179 = len(num177, num178);
                            if num179 <= 0.0 {
                                num179 = 1.0;
                            }
                            num179 = num176 / num179;
                            num177 *= num179;
                            num178 *= num179;
                            let vx = num177 * 1.0 + nrange(rng, -50, 51)? as f32 * 0.01;
                            let vy = num178 * 1.0 + nrange(rng, -50, 51)? as f32 * 0.01;
                            let (mut vx, mut vy) = normalize(vx, vy);
                            vx *= num176;
                            vy *= num176;
                            vx += r.velocity_x;
                            vy += r.velocity_y;
                            let sx = cx + vx * 5.0;
                            let sy = cy + vy * 5.0;
                            state.extra[0] = hands;
                            return yld(state, PH_BRANCH, svc(S_SKULL, &[], &[sx, sy, vx, vy]));
                        }
                    }
                }
            }
            state.extra[0] = hands;
            goto(state, PH_BRANCH)
        }
        PH_BRANCH => {
            let hands = state.extra[0];
            let flag21 = red_hat(&state.record);
            let r = &mut state.record;
            if r.ai[1] == 0.0 {
                r.damage = r.def_damage;
                if flag21 {
                    r.damage = (r.damage as f64 * 1.3) as i32;
                }
                r.ai[2] += 1.0;
                if flag21 {
                    r.ai[2] += 0.5;
                }
                if r.ai[2] >= 800.0 {
                    r.ai[2] = 0.0;
                    r.ai[1] = 1.0;
                    target_closest(r, ctx, true)?;
                    r.net_update = 1;
                    if flag21 {
                        let n = nrange(rng, 2, 6)?;
                        return yld(state, PH_MOVE0, pres(P_TAUNT, &[n], &[]));
                    }
                }
                goto(state, PH_MOVE0)
            } else if r.ai[1] == 1.0 {
                if input.get_good_world != 0 || flag21 {
                    if hands > 0 {
                        r.reflects_projectiles = 1;
                    }
                    if input.net_mode != 1 && (hands == 0 || flag21) {
                        let num189 = if flag21 { 4 } else { 6 };
                        if r.ai[2] % 200.0 == 0.0 {
                            return yld(state, PH_SPIN_COUNT, svc(S_RED_HAT_SPAWN, &[num189], &[]));
                        }
                    }
                }
                goto(state, PH_SPIN_COUNT)
            } else if r.ai[1] == 2.0 {
                r.damage = 9999;
                r.defense = 9999;
                r.rotation += r.direction as f32 * 0.3;
                let (cx, cy) = r.center();
                let p = player(ctx, state.extra[1]);
                let (pcx, pcy) = p.center();
                let n201 = pcx - cx;
                let n202 = pcy - cy;
                let mut n203 = len(n201, n202);
                if n203 <= 0.0 {
                    n203 = 1.0;
                }
                n203 = 8.0 / n203;
                r.velocity_x = n201 * n203;
                r.velocity_y = n202 * n203;
                goto(state, PH_DUST)
            } else {
                if r.ai[1] == 3.0 {
                    r.velocity_y += 0.1;
                    if r.velocity_y < 0.0 {
                        r.velocity_y *= 0.95;
                    }
                    r.velocity_x *= 0.95;
                    encourage_despawn(r, 50);
                }
                goto(state, PH_DUST)
            }
        }
        PH_MOVE0 => {
            let flag21 = red_hat(&state.record);
            let p = player(ctx, state.extra[1]);
            let r = &mut state.record;
            r.rotation = r.velocity_x / 15.0;
            let (mut n183, mut n184, mut n185, mut n186) = (0.02f32, 2.0f32, 0.05f32, 8.0f32);
            if input.expert_mode != 0 {
                n183 = 0.03;
                n184 = 4.0;
                n185 = 0.07;
                n186 = 9.5;
            }
            if flag21 {
                let k = 1.35f32;
                n183 *= k;
                n184 *= k;
                n185 *= k;
                n186 *= k;
            } else if input.get_good_world != 0 {
                n183 += 0.01;
                n184 += 1.0;
                n185 += 0.05;
                n186 += 2.0;
            }
            if r.position_y > p.position_y - 250.0 {
                if r.velocity_y > 0.0 {
                    r.velocity_y *= 0.98;
                }
                r.velocity_y -= n183;
                if r.velocity_y > n184 {
                    r.velocity_y = n184;
                }
            } else if r.position_y < p.position_y - 250.0 {
                if r.velocity_y < 0.0 {
                    r.velocity_y *= 0.98;
                }
                r.velocity_y += n183;
                if r.velocity_y < -n184 {
                    r.velocity_y = -n184;
                }
            }
            let pcx = p.center().0;
            if r.center().0 > pcx {
                if r.velocity_x > 0.0 {
                    r.velocity_x *= 0.98;
                }
                r.velocity_x -= n185;
                if r.velocity_x > n186 {
                    r.velocity_x = n186;
                }
            }
            if r.center().0 < pcx {
                if r.velocity_x < 0.0 {
                    r.velocity_x *= 0.98;
                }
                r.velocity_x += n185;
                if r.velocity_x < -n186 {
                    r.velocity_x = -n186;
                }
            }
            goto(state, PH_DUST)
        }
        PH_SPIN_COUNT => {
            let r = &mut state.record;
            r.defense -= 10;
            r.ai[2] += 1.0;
            if r.ai[2] == 2.0 {
                let c = sound(15, r.position_x as i32, r.position_y as i32, 0);
                return yld(state, PH_SPIN_SOUND, c);
            }
            goto(state, PH_SPIN_SOUND)
        }
        PH_SPIN_SOUND => {
            let r = &mut state.record;
            if r.ai[2] >= 400.0 {
                r.ai[2] = 0.0;
                r.ai[1] = 0.0;
            }
            r.rotation += r.direction as f32 * 0.3;
            let d = r.def_damage as f32;
            yld(state, PH_SPIN_DAMAGE, svc(S_DAMAGE_LERP, &[], &[d, d * 1.3]))
        }
        PH_SPIN_DAMAGE => {
            let dmg = answer(host)?.int_value;
            let hands = state.extra[0];
            let flag21 = red_hat(&state.record);
            let r = &mut state.record;
            let (cx, cy) = r.center();
            let p = player(ctx, state.extra[1]);
            let (pcx, pcy) = p.center();
            let n197 = pcx - cx;
            let n198 = pcy - cy;
            let mut n199 = len(n197, n198);
            if n199 <= 0.0 {
                n199 = 1.0;
            }
            let mut n200 = 1.5f32;
            r.damage = dmg;
            if flag21 {
                r.damage = (r.damage as f64 * 1.3) as i32;
            }
            if input.expert_mode != 0 {
                n200 = 3.5;
                if n199 > 150.0 {
                    n200 *= 1.05;
                }
                for limit in [200.0f32, 250.0, 300.0, 350.0, 400.0, 450.0, 500.0, 550.0, 600.0] {
                    if n199 > limit {
                        n200 *= 1.1;
                    }
                }
                match hands {
                    0 => n200 *= 1.1,
                    1 => n200 *= 1.05,
                    _ => {}
                }
            }
            if flag21 {
                n200 *= 1.4;
            } else if input.get_good_world != 0 {
                n200 *= 1.3;
            }
            n199 = n200 / n199;
            r.velocity_x = n197 * n199;
            r.velocity_y = n198 * n199;
            goto(state, PH_SPIN_MOVE)
        }
        PH_SPIN_MOVE => goto(state, PH_DUST),
        PH_DUST => {
            let hands = state.extra[0];
            let r = &state.record;
            if r.ai[1] != 2.0 && r.ai[1] != 3.0 && r.npc_type != 68 && (hands != 0 || input.expert_mode == 0) {
                return yld(state, PH_DUST_DONE, pres(P_DUST, &[], &[]));
            }
            done(state)
        }
        PH_DUST_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::kit::testkit::*;
    use super::*;

    #[test]
    fn first_tick_spawns_hands_and_moves() {
        let (ps, ns) = world(1000.0, 600.0);
        let r = npc(11, 35, 1000.0, 1000.0, 80, 102);
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let (r2, cs) = run(11, r, input, &ps, &ns, 1, ok);
        let ks = kinds(&cs);
        assert_eq!(ks.first(), Some(&(NPC_CMD_SERVICE, S_SPAWN_HANDS)));
        assert_eq!(ks.last(), Some(&(NPC_CMD_PRESENTATION, P_DUST)));
        assert_eq!({ r2.ai }[0], 1.0);
        assert_eq!({ r2.ai }[2], 1.0);
        assert!({ r2.velocity_y } < 0.0, "rises toward 250 px above the player");
    }

    #[test]
    fn spin_phase_asks_for_damage() {
        let (ps, ns) = world(1300.0, 1000.0);
        let mut r = npc(11, 35, 1000.0, 1000.0, 80, 102);
        r.ai = [1.0, 1.0, 10.0, 0.0];
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, expert_mode: 1, ..NpcAiInput::default() };
        let (r2, cs) = run(11, r, input, &ps, &ns, 2, |c, _| NpcHostResult { int_value: if c.ints[0] == S_DAMAGE_LERP { 42 } else { 0 }, ..NpcHostResult::default() });
        assert!(kinds(&cs).contains(&(NPC_CMD_SERVICE, S_DAMAGE_LERP)));
        assert_eq!({ r2.damage }, 42);
        assert!({ r2.velocity_x } > 3.0);
        assert_eq!({ r2.ai }[2], 11.0);
    }
}
