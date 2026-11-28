//! NPC AI style 109, `NPC.AI_109_DarkMage` (pristine NPC.cs 66644), as a phase machine over the shared pump.
//!
//! Native: the Dark Mage's cast timers and their choice (the injured-ally count over the context table, the line of
//! sight), the portal fade-in with its dust draws, the stuck detection, the column scans and the hover movement.
//! Host (NpcStyle109.cs): presentation 10900..=10904 (the light line, the three tracked sounds, the portal dust),
//! services 10900..=10903 (`DD2Event.RaiseGoblins`, the heal-rune ground search and spawn, `CanRaiseGoblinsHere`,
//! `NPCUtils.TargetClosestOldOnesInvasion`). The skeleton portal and the bolt are SPAWN_PROJECTILE commands.
//!
//! Locals that survive a yield: extra[0] the stuck flag `flag`, extra[1] `flag6` (casting: only drift), extra[2]
//! `flag7` (retarget), extra[3] the portal dust loop counter, scratch_f[0] `num12` (the casting drag).

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT_LINE: i32 = npc_family_id(109, 0); // Utils.PlotTileLine(Top, Bottom, width, CastLightOpen), purple
pub const P_SOUND_SUMMON: i32 = npc_family_id(109, 1); // PlayTrackedSound(DD2_DarkMageSummonSkeleton, Center)
pub const P_SOUND_HEAL: i32 = npc_family_id(109, 2); // PlayTrackedSound(DD2_DarkMageCastHeal, Center)
pub const P_SOUND_PORTAL: i32 = npc_family_id(109, 3); // PlayTrackedSound(DD2_EtherianPortalSpawnEnemy, Center)
pub const P_PORTAL_DUST: i32 = npc_family_id(109, 4); // dust 27 while fading in; f0 = the size factor num16

pub const S_RAISE_GOBLINS: i32 = npc_family_id(109, 0); // DD2Event.RaiseGoblins(this, Center)
pub const S_HEAL_RUNE: i32 = npc_family_id(109, 1); // WorldUtils.Find down from Center + 240 * direction, spawn 674
pub const S_CAN_RAISE: i32 = npc_family_id(109, 2); // bool = DD2Event.CanRaiseGoblinsHere(Center)
pub const S_TARGET_OOA: i32 = npc_family_id(109, 3); // NPCUtils.TargetClosestOldOnesInvasion(this)

const PH_START: u16 = 0;
const PH_CAST: u16 = 1;
const PH_CAST_PORTAL: u16 = 2;
const PH_CAST_RAISE: u16 = 3;
const PH_CAST_BOLT: u16 = 4;
const PH_CAST_HEAL_SOUND: u16 = 5;
const PH_CAST_HEAL: u16 = 6;
const PH_CAST_END: u16 = 7;
const PH_IDLE: u16 = 8;
const PH_IDLE_CHOICE: u16 = 9;
const PH_FADE_IN: u16 = 10;
const PH_FADE_DUST: u16 = 11;
const PH_COMMON: u16 = 12;
const PH_MOVE: u16 = 13;
const PH_FADE_STEP: u16 = 14;

fn is_mage(ty: i32) -> bool {
    ty == 564 || ty == 565
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

/// `GetTargetData().Center`, with the default (zero) target for an invalid one.
fn target_center(r: &NpcRecord, ctx: &NpcContext) -> (f32, f32) {
    target_data(r, ctx).map_or((0.0, 0.0), |t| t.center())
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let net_client = input.net_mode == 1;
    let ty = state.record.npc_type;
    match state.phase {
        PH_START => {
            state.extra = [0; 8];
            state.extra[2] = 1;
            state.scratch_f[0] = 0.96;
            if is_mage(ty) {
                let r = &mut state.record;
                r.rotation = r.velocity_x * 0.04;
                r.sprite_direction = if r.direction > 0 { 1 } else { -1 };
                r.local_ai[2] = 0.0;
                return yield_cmd(state, PH_CAST, presentation(P_LIGHT_LINE, &[], &[]));
            }
            state.phase = PH_COMMON;
        }
        PH_CAST => {
            host.take();
            let r = &mut state.record;
            if r.ai[0] < 0.0 {
                let v = r.ai[0] + 1.0;
                r.ai[0] = if v < 0.0 { v } else { 0.0 };
            }
            if r.ai[0] > 0.0 {
                state.extra[2] = 0;
                state.extra[1] = 1;
                state.scratch_f[0] = 0.9;
                r.ai[0] -= 1.0;
                if r.ai[0] == 80.0 && r.ai[1] == 2.0 {
                    return yield_cmd(state, PH_CAST_PORTAL, presentation(P_SOUND_SUMMON, &[], &[]));
                }
                state.phase = PH_CAST_PORTAL;
            } else {
                state.phase = PH_IDLE;
            }
        }
        PH_CAST_PORTAL => {
            host.take();
            let r = &state.record;
            if r.ai[1] == 2.0 && r.ai[0] == 64.0 && !net_client {
                let (cx, cy) = r.center();
                let c = projectile(&input, cx + (r.direction * 24) as f32, cy + -40.0, 0.0, 0.0, 673, 0, 0.0, 0.0, 0.0, 0.0);
                return yield_cmd(state, PH_CAST_RAISE, c);
            }
            state.phase = PH_CAST_BOLT;
        }
        PH_CAST_RAISE => {
            host.take();
            return yield_cmd(state, PH_CAST_BOLT, service(S_RAISE_GOBLINS, &[], &[]));
        }
        PH_CAST_BOLT => {
            host.take();
            let (tx, tyy) = target_center(&state.record, ctx);
            let r = &mut state.record;
            if r.ai[1] == 0.0 && r.ai[0] == 32.0 {
                let (cx, cy) = r.center();
                let (ox, oy) = (cx + (r.direction * 10) as f32, cy + -16.0);
                let (nx, ny) = safe_normalize(tx - ox, tyy - oy, 0.0, 1.0);
                let (vx, vy) = (nx * 14.0, ny * 14.0);
                r.direction = if vx > 0.0 { 1 } else { -1 };
                if !net_client {
                    let (ox, oy) = (cx + (r.direction * 10) as f32, cy + -16.0);
                    return yield_cmd(state, PH_CAST_HEAL_SOUND, projectile(&input, ox, oy, vx, vy, 675, 40, 0.0, 0.0, 0.0, 0.0));
                }
            }
            state.phase = PH_CAST_HEAL_SOUND;
        }
        PH_CAST_HEAL_SOUND => {
            host.take();
            let r = &state.record;
            if r.ai[0] == 126.0 && r.ai[1] == 1.0 {
                return yield_cmd(state, PH_CAST_HEAL, presentation(P_SOUND_HEAL, &[], &[]));
            }
            state.phase = PH_CAST_HEAL;
        }
        PH_CAST_HEAL => {
            host.take();
            let r = &state.record;
            if r.ai[1] == 1.0 && !net_client && (r.ai[0] == 40.0 || r.ai[0] == 48.0 || r.ai[0] == 56.0) {
                return yield_cmd(state, PH_CAST_END, service(S_HEAL_RUNE, &[], &[]));
            }
            state.phase = PH_CAST_END;
        }
        PH_CAST_END => {
            host.take();
            let r = &mut state.record;
            if r.ai[0] <= 0.0 {
                let num13 = r.ai[1];
                r.ai[1] += 1.0;
                if r.ai[1] >= 3.0 {
                    r.ai[1] = 0.0;
                }
                r.ai[0] = -120.0;
                if num13 == 0.0 {
                    r.ai[0] = -20.0;
                }
                r.net_update = 1;
            }
            state.phase = PH_IDLE;
        }
        PH_IDLE => {
            let r = &mut state.record;
            if r.ai[0] == 0.0 && r.local_ai[3] >= 60.0 {
                let mut flag8 = false;
                let (cx, cy) = r.center();
                let (minx, miny, maxx, maxy) = (cx + -600.0, cy + -200.0, cx + 600.0, cy + 200.0);
                let mut num14 = 0;
                for n in ctx.npcs.iter() {
                    if n.active != 0 && n.life_max != n.life {
                        let (nx, ny) = n.center();
                        if nx >= minx && nx <= maxx && ny >= miny && ny <= maxy {
                            num14 += 1;
                            if num14 >= 2 {
                                flag8 = true;
                                break;
                            }
                        }
                    }
                }
                if !flag8 {
                    r.ai[1] = 2.0;
                }
                if r.ai[1] == 2.0 {
                    return yield_cmd(state, PH_IDLE_CHOICE, service(S_CAN_RAISE, &[], &[]));
                }
                state.phase = PH_IDLE_CHOICE;
            } else {
                state.phase = PH_FADE_IN;
            }
        }
        PH_IDLE_CHOICE => {
            let (tx, tyy) = target_center(&state.record, ctx);
            let r = &mut state.record;
            if let Some(h) = host.take() {
                if h.bool_value == 0 {
                    r.ai[1] = 0.0;
                }
            }
            let mut flag9 = true;
            if r.ai[1] == 0.0 {
                let (cx, cy) = r.center();
                if dist(cx, cy, tx, tyy) >= 1000.0 || !can_hit_line(&input, cx, cy, 0, 0, tx, tyy, 0, 0)? {
                    flag9 = false;
                }
            }
            if flag9 {
                match r.ai[1] as i32 {
                    0 => r.ai[0] = 97.0,
                    1 => r.ai[0] = 127.0,
                    2 => r.ai[0] = 183.0,
                    _ => {}
                }
                r.net_update = 1;
                state.extra[1] = 1;
            }
            state.phase = PH_FADE_IN;
        }
        PH_FADE_IN => {
            let r = &mut state.record;
            if r.local_ai[3] == 0.0 {
                r.alpha = 255;
            }
            if r.local_ai[3] == 30.0 {
                return yield_cmd(state, PH_FADE_STEP, presentation(P_SOUND_PORTAL, &[], &[]));
            }
            state.phase = PH_FADE_STEP;
        }
        PH_FADE_STEP => {
            host.take();
            let r = &mut state.record;
            if r.local_ai[3] < 60.0 {
                r.local_ai[3] += 1.0;
                r.alpha -= 5;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
                state.extra[3] = 0;
                state.phase = PH_FADE_DUST;
            } else {
                state.phase = PH_COMMON;
            }
        }
        PH_FADE_DUST => {
            host.take();
            // extra[3] counts the dust loop iterations done.
            let r = &state.record;
            let num15 = r.local_ai[3] as i32 / 10;
            let num16 = len(r.width as f32, r.height as f32) / 2.0 / 20.0;
            let max_value = if ty == 576 || ty == 577 { 1 } else { 5 };
            while state.extra[3] < num15 {
                state.extra[3] += 1;
                if next_max(rng, max_value)? == 0 {
                    return yield_cmd(state, PH_FADE_DUST, presentation(P_PORTAL_DUST, &[], &[num16]));
                }
            }
            state.phase = PH_COMMON;
        }
        PH_COMMON => {
            host.take();
            let (tx, _) = target_center(&state.record, ctx);
            let flag7 = state.extra[2] != 0;
            let r = &mut state.record;
            if r.just_hit != 0 {
                r.local_ai[2] = 0.0;
            }
            if r.local_ai[2] >= 0.0 {
                let mut num17 = 16.0f32;
                let mut flag10 = false;
                let mut flag11 = false;
                if r.position_x > r.local_ai[0] - num17 && r.position_x < r.local_ai[0] + num17 {
                    flag10 = true;
                } else if (r.velocity_x < 0.0 && r.direction > 0) || (r.velocity_x > 0.0 && r.direction < 0) {
                    flag10 = true;
                    num17 += 24.0;
                }
                if r.position_y > r.local_ai[1] - num17 && r.position_y < r.local_ai[1] + num17 {
                    flag11 = true;
                }
                if flag10 && flag11 {
                    r.local_ai[2] += 1.0;
                    if r.local_ai[2] >= 30.0 && num17 == 16.0 {
                        state.extra[0] = 1;
                    }
                    if r.local_ai[2] >= 60.0 {
                        r.local_ai[2] = -180.0;
                        r.direction *= -1;
                        r.velocity_x *= -1.0;
                        r.collide_x = 0;
                    }
                } else {
                    r.local_ai[0] = r.position_x;
                    r.local_ai[1] = r.position_y;
                    r.local_ai[2] = 0.0;
                }
                if flag7 {
                    return yield_cmd(state, PH_MOVE, service(S_TARGET_OOA, &[], &[]));
                }
            } else {
                r.local_ai[2] += 1.0;
                r.direction = if tx > r.center().0 { 1 } else { -1 };
            }
            state.phase = PH_MOVE;
        }
        PH_MOVE => {
            host.take();
            movement(state)?;
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

/// From the scan columns to the end: all native.
fn movement(state: &mut NpcAiState) -> Result<(), i32> {
    let input = state.input;
    let mage = is_mage(state.record.npc_type);
    let mut flag = state.extra[0] != 0;
    let flag6 = state.extra[1] != 0;
    let num12 = state.scratch_f[0];
    let (num, num2) = (4, 3);
    let (num3, num4, num5, num6, num7, flag5, num8, num9, num10, num11) =
        if mage { (2, 0.05f32, 0.2f32, -0.05f32, -0.4f32, false, 0.5f32, 0.1f32, 0.5f32, 0.02f32) } else { (0, 0.2, 2.0, -0.2, -4.0, true, 2.0, 0.1, 1.0, 0.04) };
    let r = &mut state.record;
    let num18 = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32 + r.direction * 2;
    let num19 = ((r.position_y + r.height as f32) / 16.0) as i32;
    let num20 = (r.position_y + r.height as f32) as i32 / 16;
    let num21 = (r.position_x + r.width as f32 / 2.0) as i32 / 16;
    if flag6 {
        r.velocity_x *= num12;
        r.velocity_y *= num12;
        return Ok(());
    }
    let mut flag3 = true;
    let mut flag4 = false;
    for k in num19..num19 + num {
        if solid_or_liquid(&input, num18, k)? {
            if k <= num19 + 1 {
                flag4 = true;
            }
            flag3 = false;
            break;
        }
    }
    for l in num20..num20 + num3 {
        if solid_or_liquid(&input, num21, l)? {
            flag4 = true;
            flag3 = false;
            break;
        }
    }
    if flag5 {
        for m in num19 - num2..num19 {
            if solid_or_liquid(&input, num18, m)? {
                flag4 = false;
                flag = true;
                break;
            }
        }
    }
    if flag {
        flag4 = false;
        flag3 = true;
    }
    if flag3 {
        r.velocity_y += num4;
        if r.velocity_y > num5 {
            r.velocity_y = num5;
        }
    } else {
        if (r.direction_y < 0 && r.velocity_y > 0.0) || flag4 {
            r.velocity_y += num6;
        }
        if r.velocity_y < num7 {
            r.velocity_y = num7;
        }
    }
    if r.collide_x != 0 {
        r.velocity_x = r.old_velocity_x * -0.4;
        if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < 1.0 {
            r.velocity_x = 1.0;
        }
        if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -1.0 {
            r.velocity_x = -1.0;
        }
    }
    if r.collide_y != 0 {
        r.velocity_y = r.old_velocity_y * -0.25;
        if r.velocity_y > 0.0 && r.velocity_y < 1.0 {
            r.velocity_y = 1.0;
        }
        if r.velocity_y < 0.0 && r.velocity_y > -1.0 {
            r.velocity_y = -1.0;
        }
    }
    if r.direction == -1 && r.velocity_x > -num8 {
        r.velocity_x -= num9;
        if r.velocity_x > num8 {
            r.velocity_x -= num9;
        } else if r.velocity_x > 0.0 {
            r.velocity_x += num9 / 2.0;
        }
        if r.velocity_x < -num8 {
            r.velocity_x = -num8;
        }
    } else if r.direction == 1 && r.velocity_x < num8 {
        r.velocity_x += num9;
        if r.velocity_x < -num8 {
            r.velocity_x += num9;
        } else if r.velocity_x < 0.0 {
            r.velocity_x -= num9 / 2.0;
        }
        if r.velocity_x > num8 {
            r.velocity_x = num8;
        }
    }
    if r.direction_y == -1 && r.velocity_y > -num10 {
        r.velocity_y -= num11;
        if r.velocity_y > num10 {
            r.velocity_y -= num11 * 1.25;
        } else if r.velocity_y > 0.0 {
            r.velocity_y += num11 * 0.75;
        }
        if r.velocity_y < -num10 {
            r.velocity_y = -num8;
        }
    } else if r.direction_y == 1 && r.velocity_y < num10 {
        r.velocity_y += num11;
        if r.velocity_y < -num10 {
            r.velocity_y += num11 * 1.25;
        } else if r.velocity_y < 0.0 {
            r.velocity_y -= num11 * 0.75;
        }
        if r.velocity_y > num10 {
            r.velocity_y = num10;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn fades_in_and_drifts() {
        let _g = grid(|_, y| y >= 40);
        let w = world(500.0, 560.0);
        let mut r = npc(564, 109, 300.0, 560.0, 40, 50);
        r.local_ai[3] = 30.0;
        r.alpha = 100;
        let (out, cmds) = run(109, r, &w, 5, quiet).unwrap();
        let k = kinds(&cmds);
        assert_eq!(k[0], (NPC_CMD_PRESENTATION, P_LIGHT_LINE));
        assert_eq!(k[1], (NPC_CMD_PRESENTATION, P_SOUND_PORTAL));
        assert_eq!(*k.last().unwrap(), (NPC_CMD_SERVICE, S_TARGET_OOA));
        assert_eq!(({ out.local_ai[3] }, { out.alpha }), (31.0, 95));
        assert_eq!(({ out.local_ai[0] }, { out.local_ai[1] }), (300.0, 560.0));
    }

    #[test]
    fn casts_the_bolt_on_its_frame() {
        let _g = grid(|_, y| y >= 40);
        let w = world(500.0, 560.0);
        let mut r = npc(564, 109, 300.0, 560.0, 40, 50);
        r.local_ai[3] = 60.0;
        r.ai[0] = 33.0;
        r.ai[1] = 0.0;
        r.velocity_x = 1.0;
        let (out, cmds) = run(109, r, &w, 5, quiet).unwrap();
        let shot = cmds.iter().find(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).expect("bolt");
        assert_eq!({ shot.ints }[0..2], [675, 40]);
        assert!((len({ shot.floats }[2], { shot.floats }[3]) - 14.0).abs() < 1e-3);
        assert_eq!({ out.velocity_x }, 0.9, "casting: drag only");
    }
}
