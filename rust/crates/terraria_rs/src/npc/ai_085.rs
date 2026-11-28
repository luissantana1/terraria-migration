//! NPC AI style 85: the star cell (405) and the brain suckler (421), pristine `NPC.AI()` inline block (NPC.cs 37324).
//!
//! Phases:
//!   0  the ai[0] state machine 0..4 natively (line-of-sight probes with the native collision); state 5 (latched on
//!      the player's head) is the host's: service 8500 -> 1.
//!   1  the per-type tail: 405 / 421 push away from overlapping peers of the same type; done.
//!
//! Ids:
//!   service 8500  the `ai[0] == 5` branch verbatim: release when the target is inactive or dead, else snap Center to
//!                 the player's Top/Bottom (by gravDir) plus direction * 4, copy gfxOffY, zero velocity and AddBuff(163,
//!                 59) unless creativeGodMode.
//! No scratch state: nothing crosses the yield.
//!
//! Approximation: the peer table is packed once per tick (with each native NPC's own row refreshed after its AI), so
//! the latch check and the separation push read peers as of that packing.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_LATCHED: i32 = npc_family_id(85, 0);

const PH_START: u16 = 0;
const PH_TAIL: u16 = 1;
const PH_DONE: u16 = 2;

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn can_hit(a: (f32, f32), b: (f32, f32)) -> Result<bool, i32> {
    can_hit_points(a.0, a.1, 1, 1, b.0, b.1, 1, 1)
}

/// `(velocity * (n - 1) + v) / n`.
fn blend(r: &mut NpcRecord, v: (f32, f32), n: f32) {
    r.velocity_x = fna_div(r.velocity_x * (n - 1.0) + v.0, n);
    r.velocity_y = fna_div(r.velocity_y * (n - 1.0) + v.1, n);
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    match state.phase {
        PH_START => {
            state.record.no_tile_collide = 0;
            if state.record.ai[0] == 5.0 {
                state.phase = PH_TAIL;
                state.waiting = NPC_CMD_SERVICE;
                let mut c = NpcCommand::new(NPC_CMD_SERVICE);
                c.ints[0] = S_LATCHED;
                return Ok(c);
            }
            states(state, ctx)?;
            tail(state, ctx)
        }
        PH_TAIL => tail(state, ctx),
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn states(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let input = state.input;
    let a0 = state.record.ai[0];
    if a0 == 0.0 {
        target_closest(&mut state.record, ctx, true)?;
        let r = &mut state.record;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let c = r.center();
        let pc = p.center();
        if can_hit(c, pc)? {
            r.ai[0] = 1.0;
        } else {
            let mut v155 = (pc.0 - c.0, pc.1 - c.1);
            v155.1 -= (p.height / 4) as f32;
            let num1256 = len(v155.0, v155.1);
            if num1256 > 800.0 {
                r.ai[0] = 2.0;
            } else {
                let center32 = (pc.0, c.1);
                let v156 = (center32.0 - c.0, center32.1 - c.1);
                if len(v156.0, v156.1) > 8.0 && can_hit(c, center32)? {
                    r.ai[0] = 3.0;
                    r.ai[1] = center32.0;
                    r.ai[2] = center32.1;
                    let center33 = (c.0, pc.1);
                    if len(v156.0, v156.1) > 8.0 && can_hit(c, center33)? && can_hit(center33, (p.position_x, p.position_y))? {
                        r.ai[0] = 3.0;
                        r.ai[1] = center33.0;
                        r.ai[2] = center33.1;
                    }
                } else {
                    let center32 = (c.0, pc.1);
                    if len(center32.0 - c.0, center32.1 - c.1) > 8.0 && can_hit(c, center32)? {
                        r.ai[0] = 3.0;
                        r.ai[1] = center32.0;
                        r.ai[2] = center32.1;
                    }
                }
                if r.ai[0] == 0.0 {
                    r.local_ai[0] = 0.0;
                    let (nx, ny) = xna_normalize(v155.0, v155.1);
                    r.velocity_x += nx * 0.5;
                    r.velocity_y += ny * 0.5;
                    r.ai[0] = 4.0;
                    r.ai[1] = 0.0;
                }
            }
        }
    } else if a0 == 1.0 {
        let r = &mut state.record;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        r.rotation += r.direction as f32 * 0.3;
        let c = r.center();
        let pc = p.center();
        let mut v = (pc.0 - c.0, pc.1 - c.1);
        if r.npc_type == 421 {
            v = (p.position_x + p.width as f32 / 2.0 - c.0, p.position_y - c.1);
        }
        let num1257 = len(v.0, v.1);
        let mut num1258 = 5.5f32;
        if r.npc_type == 405 {
            num1258 = 8.0;
        }
        num1258 += num1257 / 100.0;
        let (nx, ny) = xna_normalize(v.0, v.1);
        blend(r, (nx * num1258, ny * num1258), 50.0);
        if !can_hit(c, pc)? {
            r.ai[0] = 0.0;
            r.ai[1] = 0.0;
        }
        if r.npc_type == 421 && num1257 < 40.0 && p.active != 0 && p.dead == 0 {
            let mut flag97 = true;
            for i in 0..NPC_SLOTS.min(ctx.npcs.len()) {
                let (active, ty, ai0, target) = if i as i32 == r.who_am_i {
                    (r.active, r.npc_type, r.ai[0], r.target)
                } else {
                    let n = &ctx.npcs[i];
                    (n.active, n.npc_type, n.ai[0], n.target)
                };
                if active != 0 && ty == r.npc_type && ai0 == 5.0 && target == r.target {
                    flag97 = false;
                    break;
                }
            }
            if flag97 {
                let top = (p.position_x + p.width as f32 / 2.0, p.position_y);
                r.position_x = top.0 - r.width as f32 / 2.0;
                r.position_y = top.1 - r.height as f32 / 2.0;
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.ai[0] = 5.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
            }
        }
    } else if a0 == 2.0 {
        let r = &mut state.record;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        r.rotation = r.velocity_x * 0.1;
        r.no_tile_collide = 1;
        let c = r.center();
        let pc = p.center();
        let v = (pc.0 - c.0, pc.1 - c.1);
        let num1261 = len(v.0, v.1);
        let mut num1262 = 3f32;
        if r.npc_type == 405 {
            num1262 = 6.0;
        }
        let (nx, ny) = xna_normalize(v.0, v.1);
        blend(r, (nx * num1262, ny * num1262), 3.0);
        if num1261 < 600.0 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
            r.ai[0] = 0.0;
        }
    } else if a0 == 3.0 {
        let r = &mut state.record;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        r.rotation = r.velocity_x * 0.1;
        let c = r.center();
        let v = (r.ai[1] - c.0, r.ai[2] - c.1);
        let num1264 = len(v.0, v.1);
        let mut num1265 = 2f32;
        if r.npc_type == 405 {
            num1265 = 3.0;
        }
        let (nx, ny) = xna_normalize(v.0, v.1);
        blend(r, (nx * num1265, ny * num1265), 3.0);
        if r.collide_x != 0 || r.collide_y != 0 {
            r.ai[0] = 4.0;
            r.ai[1] = 0.0;
        }
        if num1264 < num1265 || num1264 > 800.0 || can_hit(c, p.center())? {
            r.ai[0] = 0.0;
        }
    } else if a0 == 4.0 {
        let r = &mut state.record;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        r.rotation = r.velocity_x * 0.1;
        if r.collide_x != 0 {
            r.velocity_x *= -0.8;
        }
        if r.collide_y != 0 {
            r.velocity_y *= -0.8;
        }
        let c = r.center();
        let pc = p.center();
        if r.velocity_x == 0.0 && r.velocity_y == 0.0 {
            let mut v = (pc.0 - c.0, pc.1 - c.1);
            v.1 -= (p.height / 4) as f32;
            let (nx, ny) = xna_normalize(v.0, v.1);
            r.velocity_x = nx * 0.1;
            r.velocity_y = ny * 0.1;
        }
        let mut num1267 = 2f32;
        if r.npc_type == 405 {
            num1267 = 3.0;
        }
        let (nx, ny) = xna_normalize(r.velocity_x, r.velocity_y);
        blend(r, (nx * num1267, ny * num1267), 20.0);
        r.ai[1] += 1.0;
        if r.ai[1] > 180.0 {
            r.ai[0] = 0.0;
            r.ai[1] = 0.0;
        }
        if can_hit(c, pc)? {
            r.ai[0] = 0.0;
        }
        r.local_ai[0] += 1.0;
        if r.local_ai[0] >= 5.0 && !solid_collision(r.position_x - 10.0, r.position_y - 10.0, r.width + 20, r.height + 20, false, &input)? {
            r.local_ai[0] = 0.0;
            let center34 = (pc.0, c.1);
            if can_hit(c, center34)? && can_hit(c, center34)? && can_hit(pc, center34)? {
                r.ai[0] = 3.0;
                r.ai[1] = center34.0;
                r.ai[2] = center34.1;
            } else {
                let center34 = (c.0, pc.1);
                if can_hit(c, center34)? && can_hit(pc, center34)? {
                    r.ai[0] = 3.0;
                    r.ai[1] = center34.0;
                    r.ai[2] = center34.1;
                }
            }
        }
    }
    Ok(())
}

fn tail(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let r = &mut state.record;
    if r.npc_type == 405 {
        r.rotation = 0.0;
    } else if r.npc_type == 421 {
        r.hide = (r.ai[0] == 5.0) as u8;
        r.rotation = r.velocity_x * 0.1;
    } else {
        return done(state);
    }
    for i in 0..NPC_SLOTS.min(ctx.npcs.len()) {
        let n = &ctx.npcs[i];
        if i as i32 != r.who_am_i && n.active != 0 && n.npc_type == r.npc_type && (r.position_x - n.position_x).abs() + (r.position_y - n.position_y).abs() < r.width as f32 {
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
    done(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 3000.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        ns[3] = NpcPeer { active: 1, index: 3, npc_type: 405, position_x: 1005.0, position_y: 1002.0, ..NpcPeer::default() };
        (ps, ns)
    }

    fn cell(ty: i32, ai0: f32) -> NpcRecord {
        NpcRecord { active: 1, who_am_i: 1, npc_type: ty, ai_style: 85, position_x: 1000.0, position_y: 1000.0, width: 30, height: 30, ai: [ai0, 0.0, 0.0, 0.0], target: 0, old_target: 0, direction: 1, ..NpcRecord::default() }
    }

    fn run(record: NpcRecord) -> (NpcRecord, Vec<NpcCommand>, Result<(), i32>) {
        let (ps, ns) = tables();
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(5);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 85, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = match advance(&mut state, None, &ctx, &mut rng) {
            Ok(c) => c,
            Err(e) => return (state.record, out, Err(e)),
        };
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).expect("resume");
        }
        (state.record, out, Ok(()))
    }

    #[test]
    fn latched_state_asks_the_host_then_separates() {
        let (r, cs, res) = run(cell(405, 5.0));
        assert!(res.is_ok());
        assert_eq!(cs.len(), 1);
        assert_eq!({ cs[0].ints }[0], S_LATCHED);
        // Peer 3 overlaps: pushed left and up.
        assert_eq!(({ r.velocity_x }, { r.velocity_y }), (-0.05, -0.05));
        assert_eq!({ r.rotation }, 0.0);
    }

    #[test]
    fn far_state_homes_without_collision() {
        let (r, cs, res) = run(cell(421, 2.0));
        // No tile grid in unit tests: solid_collision errors only when the distance check passes (2000 px > 600).
        assert!(res.is_ok());
        assert!(cs.is_empty());
        assert_eq!({ r.no_tile_collide }, 1);
        assert!({ r.velocity_x } > 0.9);
        assert_eq!({ r.hide }, 0);
    }
}
