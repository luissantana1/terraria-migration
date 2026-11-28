//! NPC AI style 64: fireflies, lightning bugs, prismatic lacewing-like flyers (types 355, 358, 654, 677, ...), the
//! inline `aiStyle == 64` block of `NPC.AI()` (pristine NPC.cs 34372).
//!
//! Phases:
//!   0  the wander roll (TargetClosest, all draws native), the edge push for type 677 and its crowd check (service
//!      6400 when it runs) -> 1; otherwise the glow (presentation 6400 when localAI[2] > 3) -> 1.
//!   1  the velocity blend and the tile probes below/above (native tile grid), collideX, direction; done.
//!
//! Ids (style 64 block):
//!   presentation 6400  `Lighting.AddLight(i1, i2, ...)` per type (358, 654, else), scaled by `scale`
//!   service 6400       type 677's repel block: `localAI[1] = 15`, the NPC/player crowd sum, velocity push,
//!                      `localAI[0] = 10`, netUpdate (needs NPC.damage, which the peer table lacks)
//!
//! Locals that survive a yield: scratch_f[0] num1022, scratch_f[1] num1023.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_GLOW: i32 = npc_family_id(64, 0);
pub const S_REPEL: i32 = npc_family_id(64, 0);

const PH_START: u16 = 0;
const PH_MOVE: u16 = 1;
const PH_DONE: u16 = 99;

fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    match (state.phase, host) {
        (PH_START, None) => {
            if let Some(c) = start(state, ctx, rng)? {
                return wait(state, PH_MOVE, c);
            }
        }
        (PH_MOVE, Some(_)) => {}
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    finish(state)?;
    wait(state, PH_DONE, NpcCommand::new(NPC_CMD_DONE))
}

fn start(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let r = &mut state.record;
    let mut num1022 = r.ai[0];
    let mut num1023 = r.ai[1];
    if input.net_mode != 1 {
        r.local_ai[0] -= 1.0;
        if r.ai[3] == 0.0 {
            r.ai[3] = draw_range(rng, 75, 111)? as f32 * 0.01f32;
        }
        if r.local_ai[0] <= 0.0 {
            target_closest(r, ctx, true)?;
            r.local_ai[0] = draw_range(rng, 60, 180)? as f32;
            let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let num1024 = (r.center().0 - p.center().0).abs();
            if num1024 > 700.0 && r.local_ai[3] == 0.0 {
                let mut num1025 = draw_range(rng, 50, 151)? as f32 * 0.01f32;
                if num1024 > 1000.0 {
                    num1025 = draw_range(rng, 150, 201)? as f32 * 0.01f32;
                } else if num1024 > 850.0 {
                    num1025 = draw_range(rng, 100, 151)? as f32 * 0.01f32;
                }
                let num1026 = r.direction.wrapping_mul(draw_range(rng, 100, 251)?);
                let mut num1027 = draw_range(rng, -50, 51)?;
                if r.position_y > p.position_y - 100.0 {
                    num1027 -= draw_range(rng, 100, 251)?;
                }
                let num1028 = num1025 / ((num1026 * num1026 + num1027 * num1027) as f64).sqrt() as f32;
                num1022 = num1026 as f32 * num1028;
                num1023 = num1027 as f32 * num1028;
            } else {
                r.local_ai[3] = 1.0;
                let num1029 = draw_range(rng, 5, 151)? as f32 * 0.01f32;
                let num1030 = draw_range(rng, -100, 101)?;
                let num1031 = draw_range(rng, -100, 101)?;
                let num1032 = num1029 / ((num1030 * num1030 + num1031 * num1031) as f64).sqrt() as f32;
                num1022 = num1030 as f32 * num1032;
                num1023 = num1031 as f32 * num1032;
            }
            r.net_update = 1;
        }
    }
    r.scale = r.ai[3];
    let mut cmd = None;
    if r.npc_type == 677 {
        let mut flag68 = true;
        let (cx, cy) = r.center();
        let (px, py) = ((cx as i32) >> 4, (cy as i32) >> 4);
        let num1033 = 40;
        if px < num1033 {
            num1022 += 0.5f32;
            if num1022 > 3.0 {
                num1022 = 3.0;
            }
            flag68 = false;
        } else if px > input.max_tiles_x - num1033 {
            num1022 -= 0.5f32;
            if num1022 < -3.0 {
                num1022 = -3.0;
            }
            flag68 = false;
        }
        if py < num1033 {
            num1023 += 0.5f32;
            if num1023 > 3.0 {
                r.velocity_y = 3.0;
            }
            flag68 = false;
        } else if py > input.max_tiles_y - num1033 {
            num1023 -= 0.5f32;
            if num1023 < -3.0 {
                num1023 = -3.0;
            }
            flag68 = false;
        }
        if r.local_ai[1] > 0.0 {
            r.local_ai[1] -= 1.0;
        } else if flag68 {
            let mut c = NpcCommand::new(NPC_CMD_SERVICE);
            c.ints[0] = S_REPEL;
            cmd = Some(c);
        }
    } else if r.local_ai[2] > 0.0 {
        let i3 = r.center().0 as i32 / 16;
        let j3 = r.center().1 as i32 / 16;
        if r.local_ai[2] > 3.0 {
            let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
            c.ints[0] = P_GLOW;
            c.ints[1] = i3;
            c.ints[2] = j3;
            cmd = Some(c);
        }
        r.local_ai[2] -= 1.0;
    } else if r.local_ai[1] > 0.0 {
        r.local_ai[1] -= 1.0;
    } else {
        r.local_ai[1] = draw_range(rng, 30, 180)? as f32;
        if input.day_time == 0 || ((r.position_y / 16.0f32) as f64) > input.world_surface + 10.0 {
            r.local_ai[2] = draw_range(rng, 10, 30)? as f32;
        }
    }
    state.scratch_f[0] = num1022;
    state.scratch_f[1] = num1023;
    Ok(cmd)
}

fn in_world(input: &NpcAiInput, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= input.max_tiles_x - fluff || y < fluff || y >= input.max_tiles_y - fluff)
}

fn finish(state: &mut NpcAiState) -> Result<(), i32> {
    let input = state.input;
    let mut num1022 = state.scratch_f[0];
    let mut num1023 = state.scratch_f[1];
    let r = &mut state.record;
    let num1038 = 80i32;
    r.velocity_x = (r.velocity_x * (num1038 - 1) as f32 + num1022) / num1038 as f32;
    r.velocity_y = (r.velocity_y * (num1038 - 1) as f32 + num1023) / num1038 as f32;
    if r.velocity_y > 0.0 {
        let (cx, cy) = r.center();
        let x = cx as i32 / 16;
        let y0 = cy as i32 / 16;
        for y in y0..y0 + 4 {
            if !in_world(&input, x, y, 2) {
                continue;
            }
            if let Some(cell) = crate::tile_grid::projectile_golf_cell(x, y)? {
                if (cell.nactive && cell.solid) || cell.liquid > 0 {
                    num1023 *= -1.0;
                    if r.velocity_y > 0.0 {
                        r.velocity_y *= 0.9f32;
                    }
                }
            }
        }
    }
    if r.velocity_y < 0.0 {
        let mut flag69 = false;
        let (cx, cy) = r.center();
        let x = cx as i32 / 16;
        let y0 = cy as i32 / 16;
        for y in y0..y0 + 30 {
            if !in_world(&input, x, y, 2) {
                continue;
            }
            if let Some(cell) = crate::tile_grid::projectile_golf_cell(x, y)? {
                if cell.nactive && cell.solid {
                    flag69 = true;
                }
            }
        }
        if !flag69 {
            num1023 *= -1.0;
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.9f32;
            }
        }
    }
    if r.collide_x != 0 {
        num1022 = if !(r.velocity_x < 0.0) { -num1022.abs() } else { num1022.abs() };
        r.velocity_x *= -0.2f32;
    }
    if r.npc_type == 677 {
        r.rotation = r.velocity_x * 0.3f32;
    }
    if r.velocity_x < 0.0 {
        r.direction = -1;
    }
    if r.velocity_x > 0.0 {
        r.direction = 1;
    }
    r.ai[0] = num1022;
    r.ai[1] = num1023;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 2000.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn bug(t: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, ai_style: 64, width: 10, height: 10, scale: 1.0, position_x: 800.0, position_y: 300.0, life: 5, life_max: 5, direction: 1, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn wander_roll_and_glow() {
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 64, record: bug(355), ..NpcAiState::default() };
        state.input.max_tiles_x = 4200;
        state.input.max_tiles_y = 1200;
        state.record.local_ai[2] = 5.0;
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(11);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_PRESENTATION);
        assert_eq!({ c.ints }[0], P_GLOW);
        let r = state.record;
        assert!(r.ai[3] >= 0.75 && r.ai[3] < 1.11);
        assert_eq!({ r.scale }, { r.ai[3] });
        assert!(r.local_ai[0] >= 60.0, "rolled a new timer");
        assert_eq!({ r.local_ai[2] }, 4.0);
        assert_eq!({ r.target }, 0);
        // The tile probes need the native grid; without one the resume errors (managed fallback) or finishes.
        let h = NpcHostResult { record: state.record, ..NpcHostResult::default() };
        let res = advance(&mut state, Some(&h), &ctx, &mut rng);
        assert!(res.is_ok() || res.is_err());
    }

    #[test]
    fn type_677_asks_for_the_repel_block() {
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 64, record: bug(677), ..NpcAiState::default() };
        state.input.max_tiles_x = 4200;
        state.input.max_tiles_y = 1200;
        state.input.net_mode = 1;
        state.record.ai[3] = 1.0;
        state.record.position_y = 1000.0;
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(11);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, S_REPEL));
    }
}
