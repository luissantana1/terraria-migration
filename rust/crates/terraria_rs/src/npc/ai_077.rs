//! NPC AI style 77, `NPC.AI_077_MoonLordCore` (pristine NPC.cs 41619): the Moon Lord's core (type 398): the spawn
//! roar, the parts check, following the player, the death drama and the despawn.
//!
//! Phases:
//!   0  the idle groan (`Next(200)`, `Next(93, 100)` native, SOUND 29) -> 1.
//!   1..3  ai[0] == -2 (re-spawn after a teleport): count, roar at 30 (SOUND 29/92), light below 60 (presentation
//!         7700), reset at 60.
//!   4..6  ai[0] == -1 (spawn): the same, and at 60 service 7700 (spawn the hands and the head) -> 7.
//!   7  ai[0] == 0: follow; on a non-client service 7701 (refresh the three parts' context rows) -> 8.
//!   8  a missing part kills the core (`life = 0`, presentation 7701 HitEffect) -> 9.
//!   9  `active = false` after a kill; all parts at ai[0] == -2 wake the core -> 20.
//!   10 ai[0] == 1 follow -> 20; ai[0] == 2 the death drama (11..16); ai[0] == 3 the despawn (30, 31).
//!   11..16 light, service 7702 (kill the leftover projectiles and eyes) at 60, presentation 7702 (the explosion
//!          dust, draws in C#) every 3 ticks, service 7703 (the death bolts, draws in C#) every 15, the death sound
//!          (presentation 7703) at 1, the closing light, and at 600 `life = 0`, presentation 7701 (HitEffect 1337)
//!          and service 7704 (`checkDead`); done.
//!   30, 31 light, service 7705 at 40 (deactivate projectiles, eyes and gores), service 7706 at 60 (deactivate
//!          everything, `LunarApocalypseIsUp = false`); done.
//!   20 the alive-player check and the 2400 px relocation (service 7707 moves the parts) -> 21; done.
//!
//! Ids:
//!   presentation 7700  `MoonlordDeathDrama.RequestLight(f0, Center)`.
//!   presentation 7701  `HitEffect(i1, f0)`.
//!   presentation 7702  the `ai[1] % 3 == 0` death-explosion block.
//!   presentation 7703  `SoundEngine.PlaySound(SoundID.NPCDeath61, Center)`.
//!   service 7700       spawn the two hands (397) and the head (396), link them, store them in localAI[0..2].
//!   service 7701       repack `Main.npc[i1..=i3]` into the context table (no answer).
//!   service 7702       kill projectiles 452/454/455/456/462 and the true eyes (400).
//!   service 7703       the `ai[1] % 15 == 0` phantasmal bolt (622) block.
//!   service 7704       `checkDead()`.
//!   service 7705       the despawn at ai[1] == 40.
//!   service 7706       the despawn at ai[1] >= 60.
//!   service 7707       move the parts and the true eyes by (f0, f1).
//! Scratch: extra[0] = the core was killed by the parts check, extra[1] = the branch taken at phase 7.

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(77, 0);
pub const P_HIT_EFFECT: i32 = npc_family_id(77, 1);
pub const P_DEATH_FX: i32 = npc_family_id(77, 2);
pub const P_DEATH_SOUND: i32 = npc_family_id(77, 3);
pub const S_SPAWN_PARTS: i32 = npc_family_id(77, 0);
pub const S_REFRESH: i32 = npc_family_id(77, 1);
pub const S_CLEAR_ATTACKS: i32 = npc_family_id(77, 2);
pub const S_DEATH_BOLT: i32 = npc_family_id(77, 3);
pub const S_CHECK_DEAD: i32 = npc_family_id(77, 4);
pub const S_DESPAWN_40: i32 = npc_family_id(77, 5);
pub const S_DESPAWN_60: i32 = npc_family_id(77, 6);
pub const S_RELOCATE: i32 = npc_family_id(77, 7);

fn light(v: f32) -> NpcCommand {
    pres(P_LIGHT).f(0, v)
}

fn center_sound(r: &NpcRecord, style: i32) -> NpcCommand {
    let (cx, cy) = r.center();
    sound(29, cx as i32, cy as i32, style)
}

/// The follow movement of ai[0] 0 and 1.
fn follow(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    target_closest(r, ctx, false)?;
    let p = player_at(ctx, r.target)?;
    let (pcx, pcy) = p.center();
    let (cx, cy) = r.center();
    let (vx, vy) = (pcx - cx + 0.0, pcy - cy + 130.0);
    if len(vx, vy) > 20.0 {
        let (nx, ny) = xna_normalize(vx - r.velocity_x, vy - r.velocity_y);
        let (dx, dy) = (nx * 8.0, ny * 8.0);
        let (ox, oy) = (r.velocity_x, r.velocity_y);
        simple_fly_movement(r, dx, dy, 0.5);
        r.velocity_x = lerp(r.velocity_x, ox, 0.5);
        r.velocity_y = lerp(r.velocity_y, oy, 0.5);
    }
    Ok(())
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| {
        let input = state.input;
        match state.phase {
            0 => {
                state.extra[0] = 0;
                let r = &state.record;
                if r.ai[0] != -1.0 && r.ai[0] != 2.0 && d_max(rng, 200)? == 0 {
                    let style = d_range(rng, 93, 100)?;
                    let c = center_sound(r, style);
                    return yield_to(state, 1, c);
                }
                go(state, 1)
            }
            // ai[0] == -2 and ai[0] == -1 share the count / roar / light steps.
            1 | 4 => {
                let want = if state.phase == 1 { -2.0 } else { -1.0 };
                let next = state.phase + 1;
                let r = &mut state.record;
                if state.phase == 1 && r.local_ai[3] == 0.0 {
                    r.net_update = 1;
                    r.local_ai[3] = 1.0;
                    r.ai[0] = -1.0;
                }
                if r.ai[0] == want {
                    r.dont_take_damage = 1;
                    r.ai[1] += 1.0;
                    if r.ai[1] == 30.0 {
                        let c = center_sound(r, 92);
                        return yield_to(state, next, c);
                    }
                }
                go(state, next)
            }
            2 | 5 => {
                let want = if state.phase == 2 { -2.0 } else { -1.0 };
                let next = state.phase + 1;
                let r = &state.record;
                if r.ai[0] == want && r.ai[1] < 60.0 {
                    let v = r.ai[1] / 30.0;
                    return yield_to(state, next, light(v));
                }
                go(state, next)
            }
            3 => {
                let r = &mut state.record;
                if r.ai[0] == -2.0 && r.ai[1] == 60.0 {
                    r.ai[1] = 0.0;
                    r.ai[0] = 0.0;
                    if input.net_mode != 1 && r.npc_type == 398 {
                        r.ai[2] = d_max(rng, 3)? as f32;
                        r.ai[2] = 0.0;
                        r.net_update = 1;
                    }
                }
                go(state, 4)
            }
            6 => {
                let r = &mut state.record;
                if r.ai[0] == -1.0 && r.ai[1] == 60.0 {
                    r.ai[1] = 0.0;
                    r.ai[0] = 0.0;
                    if input.net_mode != 1 && r.npc_type == 398 {
                        r.ai[2] = 0.0;
                        r.net_update = 1;
                        return yield_to(state, 7, svc(S_SPAWN_PARTS));
                    }
                }
                go(state, 7)
            }
            7 => {
                let r = &mut state.record;
                let a0 = r.ai[0];
                state.extra[1] = a0 as i32;
                if a0 == 0.0 {
                    r.dont_take_damage = 1;
                    follow(r, ctx)?;
                    if input.net_mode != 1 {
                        let (a, b, c) = (r.local_ai[0] as i32, r.local_ai[1] as i32, r.local_ai[2] as i32);
                        return yield_to(state, 8, svc(S_REFRESH).i(1, a).i(2, b).i(3, c));
                    }
                    return go(state, 20);
                }
                if a0 == 1.0 {
                    r.dont_take_damage = 0;
                    follow(r, ctx)?;
                    return go(state, 20);
                }
                if a0 == 2.0 {
                    r.dont_take_damage = 1;
                    r.velocity_x = lerp(r.velocity_x, 0.0, 0.98);
                    r.velocity_y = lerp(r.velocity_y, -0.5, 0.98);
                    r.ai[1] += 1.0;
                    if r.ai[1] < 60.0 {
                        let v = r.ai[1] / 60.0;
                        return yield_to(state, 11, light(v));
                    }
                    return go(state, 11);
                }
                if a0 == 3.0 {
                    r.dont_take_damage = 1;
                    let d = r.direction as f32;
                    r.velocity_x = lerp(r.velocity_x, d, 0.98);
                    r.velocity_y = lerp(r.velocity_y, -0.5, 0.98);
                    r.ai[1] += 1.0;
                    if r.ai[1] < 60.0 {
                        let v = r.ai[1] / 40.0;
                        return yield_to(state, 30, light(v));
                    }
                    return go(state, 30);
                }
                go(state, 20)
            }
            8 => {
                let r = &mut state.record;
                let mut flag = false;
                if r.local_ai[0] < 0.0 || r.local_ai[1] < 0.0 || r.local_ai[2] < 0.0 {
                    flag = true;
                } else {
                    let a = npc_at(ctx, r.local_ai[0] as i32)?;
                    let b = npc_at(ctx, r.local_ai[1] as i32)?;
                    let c = npc_at(ctx, r.local_ai[2] as i32)?;
                    if a.active == 0 || a.npc_type != 397 || b.active == 0 || b.npc_type != 397 || c.active == 0 || c.npc_type != 396 {
                        flag = true;
                    }
                }
                if flag {
                    r.life = 0;
                    state.extra[0] = 1;
                    return yield_to(state, 9, pres(P_HIT_EFFECT).i(1, 0).f(0, 10.0));
                }
                go(state, 9)
            }
            9 => {
                if state.extra[0] != 0 {
                    state.record.active = 0;
                }
                let r = &mut state.record;
                let mut flag2 = true;
                for k in 0..3 {
                    if npc_at(ctx, r.local_ai[k] as i32)?.ai[0] != -2.0 {
                        flag2 = false;
                    }
                }
                if flag2 {
                    r.ai[0] = 1.0;
                    r.dont_take_damage = 0;
                    r.net_update = 1;
                }
                go(state, 20)
            }
            11 => {
                if state.record.ai[1] == 60.0 {
                    return yield_to(state, 12, svc(S_CLEAR_ATTACKS));
                }
                go(state, 12)
            }
            12 => {
                let a1 = state.record.ai[1];
                if a1 % 3.0 == 0.0 && a1 < 580.0 && a1 > 60.0 {
                    return yield_to(state, 13, pres(P_DEATH_FX));
                }
                go(state, 13)
            }
            13 => {
                let a1 = state.record.ai[1];
                if a1 % 15.0 == 0.0 && a1 < 480.0 && a1 >= 90.0 && input.net_mode != 1 {
                    return yield_to(state, 14, svc(S_DEATH_BOLT));
                }
                go(state, 14)
            }
            14 => {
                if state.record.ai[1] == 1.0 {
                    return yield_to(state, 15, pres(P_DEATH_SOUND));
                }
                go(state, 15)
            }
            15 => {
                let a1 = state.record.ai[1];
                if a1 >= 480.0 {
                    return yield_to(state, 16, light((a1 - 480.0) / 120.0));
                }
                go(state, 16)
            }
            16 => {
                if state.record.ai[1] >= 600.0 {
                    state.record.life = 0;
                    return yield_to(state, 17, pres(P_HIT_EFFECT).i(1, 0).f(0, 1337.0));
                }
                go(state, 20)
            }
            17 => yield_to(state, 18, svc(S_CHECK_DEAD)),
            18 => finish(state),
            30 => {
                if state.record.ai[1] == 40.0 {
                    return yield_to(state, 31, svc(S_DESPAWN_40));
                }
                go(state, 31)
            }
            31 => {
                if state.record.ai[1] >= 60.0 {
                    return yield_to(state, 18, svc(S_DESPAWN_60));
                }
                go(state, 20)
            }
            20 => {
                let r = &mut state.record;
                let a0 = r.ai[0];
                let mut flag6 = a0 == -2.0 || a0 == -1.0 || a0 == 2.0 || a0 == 3.0;
                let p = player_at(ctx, r.target)?;
                if p.active != 0 && p.dead == 0 {
                    flag6 = true;
                }
                if !flag6 {
                    flag6 = ctx.players.iter().take(255).any(|q| q.active != 0 && q.dead == 0);
                }
                if !flag6 {
                    r.ai[0] = 3.0;
                    r.ai[1] = 0.0;
                    r.net_update = 1;
                }
                let (cx, cy) = r.center();
                let (pcx, pcy) = p.center();
                if !(r.ai[0] >= 0.0) || !(r.ai[0] < 2.0) || input.net_mode == 1 || !(len(cx - pcx, cy - pcy) > 2400.0) {
                    return finish(state);
                }
                r.ai[0] = -2.0;
                r.net_update = 1;
                let (v8x, v8y) = (pcx - 0.0 - cx, pcy - 150.0 - cy);
                r.position_x += v8x;
                r.position_y += v8y;
                yield_to(state, 21, svc(S_RELOCATE).f(0, v8x).f(1, v8y))
            }
            21 => finish(state),
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn spawn_roar_then_parts_spawn_at_sixty() {
        let t = world();
        let mut r = npc(77, 398);
        r.target = 0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(({ out.ai }[0], { out.ai }[1], { out.local_ai }[3]), (-1.0, 1.0, 1.0));
        assert!(ids(&cs).contains(&(NPC_CMD_PRESENTATION, P_LIGHT)));
        let mut r = out;
        r.ai[1] = 59.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, |c, rec| {
            if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_SPAWN_PARTS {
                rec.local_ai = [10.0, 11.0, 12.0, 1.0];
            }
            NpcHostResult::default()
        });
        let got = ids(&cs);
        assert!(got.contains(&(NPC_CMD_SERVICE, S_SPAWN_PARTS)));
        assert!(got.contains(&(NPC_CMD_SERVICE, S_REFRESH)));
        // The parts are not in the (stale) context table: the core dies.
        assert!(got.contains(&(NPC_CMD_PRESENTATION, P_HIT_EFFECT)));
        assert_eq!(({ out.active }, { out.ai }[0]), (0, 0.0));
    }

    #[test]
    fn death_drama_ends_with_check_dead() {
        let t = world();
        let mut r = npc(77, 398);
        r.target = 0;
        r.local_ai[3] = 1.0;
        r.ai = [2.0, 599.0, 0.0, 0.0];
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        let got = ids(&cs);
        assert_eq!(got.last(), Some(&(NPC_CMD_SERVICE, S_CHECK_DEAD)));
        assert!(got.contains(&(NPC_CMD_PRESENTATION, P_HIT_EFFECT)));
        assert_eq!({ out.life }, 0);
    }
}
