//! NPC AI style 68: ducks and other water birds (pristine NPC.cs, `aiStyle == 68` block of `AI()`, ~34977).
//!
//! Phases:
//!   0  the bird poop check (server, `ai[0] == 1`, `BirdThatCanPoop`, `localAI[3] == 0`: service 6800) -> 1.
//!   1  `ai[0] == 0` (swimming): TargetClosest keeping the old direction, then the wet swim block (service 6801,
//!      only when wet) -> 2; `ai[0] != 0` (flying): the native flight, which may yield the transform back to the
//!      swimming type (`Next(200)` natively, service 6802 -> 4: netUpdate, done) or the ground probe (service 6803) -> 3.
//!   2  swimming tail: take-off checks against the target, done.
//!   3  flying tail: apply the probe flags, clamp, done.
//!
//! Ids:
//!   service 6800  the poop block verbatim: FindClosest, the above-the-player and CanHit checks,
//!                 `RollOnlyBadLuckExtreme(50)` / IsThisCenx (draws in C#), `localAI[3] = 1` and projectile 1080.
//!   service 6801  the `wet && WorldGen.InWorld(...)` swim block verbatim (tile and liquid probes; writes velocity,
//!                 direction, spriteDirection, noGravity).
//!   service 6802  `Transform(i1, 0, i2)` (the `200 + Main.rand.Next(200)` is drawn natively, before the call).
//!   service 6803  the 15-tile ground/liquid probe below the bird: int bit0 = `flag73` (nothing found), bit1 =
//!                 `flag74` (found within 5 tiles).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_POOP: i32 = npc_family_id(68, 0);
pub const S_SWIM: i32 = npc_family_id(68, 1);
pub const S_TRANSFORM: i32 = npc_family_id(68, 2);
pub const S_PROBE: i32 = npc_family_id(68, 3);

const PH_START: u16 = 0;
const PH_MAIN: u16 = 1;
const PH_SWIM_TAIL: u16 = 2;
const PH_FLY_TAIL: u16 = 3;
const PH_AFTER_TRANSFORM: u16 = 4;
const PH_DONE: u16 = 99;

/// `NPCID.Sets.BirdThatCanPoop`.
fn bird_that_can_poop(t: i32) -> bool {
    matches!(t, 74 | 297 | 298 | 442 | 363 | 365 | 603 | 609 | 671 | 672 | 673 | 674 | 675)
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

/// `Rectangle.Intersects`.
fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let input = state.input;
    let mut phase = state.phase;
    loop {
        match phase {
            PH_START => {
                let r = &state.record;
                if input.net_mode != 1 && r.ai[0] == 1.0 && bird_that_can_poop(r.npc_type) && r.local_ai[3] == 0.0 {
                    return wait(state, PH_MAIN, service(S_POOP));
                }
                phase = PH_MAIN;
            }
            PH_MAIN => {
                state.record.no_gravity = 1;
                if state.record.ai[0] == 0.0 {
                    state.record.no_gravity = 0;
                    let num1063 = state.record.direction;
                    let num1064 = state.record.target;
                    target_closest(&mut state.record, ctx, true)?;
                    if num1064 >= 0 && num1063 != 0 {
                        state.record.direction = num1063;
                    }
                    if state.record.wet != 0 {
                        return wait(state, PH_SWIM_TAIL, service(S_SWIM));
                    }
                    phase = PH_SWIM_TAIL;
                } else {
                    return fly(state, ctx, rng);
                }
            }
            PH_SWIM_TAIL => {
                if input.net_mode == 1 {
                    return done(state);
                }
                let r = &mut state.record;
                if r.wet == 0 {
                    r.ai[0] = 1.0;
                    r.net_update = 1;
                    r.direction = -r.direction;
                    return done(state);
                }
                let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                let rect = (p.position_x as i32, p.position_y as i32, p.width, p.height);
                let own = (r.position_x as i32 - 100, r.position_y as i32 - 100, r.width + 200, r.height + 200);
                if intersects(own, rect) || r.life < r.life_max {
                    r.ai[0] = 1.0;
                    r.velocity_y -= 6.0;
                    r.net_update = 1;
                    r.direction = -r.direction;
                }
                return done(state);
            }
            PH_FLY_TAIL => {
                let h = host.ok_or(NPC_ERR_BAD_STATE)?;
                let flag73 = h.int_value & 1 != 0;
                let flag74 = h.int_value & 2 != 0;
                let r = &mut state.record;
                if flag73 {
                    r.velocity_y += 0.1;
                } else {
                    r.velocity_y -= 0.1;
                }
                if flag74 {
                    r.velocity_y -= 0.2;
                }
                if r.velocity_y > 3.0 {
                    r.velocity_y = 3.0;
                }
                if r.velocity_y < -4.0 {
                    r.velocity_y = -4.0;
                }
                return done(state);
            }
            PH_AFTER_TRANSFORM => {
                state.record.net_update = 1;
                return done(state);
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

fn fly(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let input = state.input;
    let dead = ctx.player(state.record.target).ok_or(NPC_ERR_TABLE)?.dead != 0;
    if dead {
        return done(state);
    }
    let r = &mut state.record;
    r.ai[1] += 1.0;
    let flag72 = r.ai[1] >= 300.0;
    if flag72 {
        if r.velocity_y == 0.0 || r.collide_y != 0 || r.wet != 0 {
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
            r.ai[0] = 0.0;
            r.ai[1] = 0.0;
            if input.net_mode != 1 {
                let t = r.npc_type;
                if (t == 363 || t == 365 || t == 603 || t == 609) && r.wet == 0 {
                    let draw = rng.next_max(200).map_err(|_| NPC_ERR_RNG)?;
                    let mut c = service(S_TRANSFORM);
                    c.ints[1] = t - 1;
                    c.ints[2] = 200 + draw;
                    // netUpdate is set on the resume, on the transformed (repacked) NPC.
                    return wait(state, PH_AFTER_TRANSFORM, c);
                }
                r.net_update = 1;
            }
        } else {
            r.velocity_x *= 0.98;
            r.velocity_y += 0.1;
            if r.velocity_y > 2.0 {
                r.velocity_y = 2.0;
            }
        }
        return done(state);
    }
    if r.collide_x != 0 {
        r.direction *= -1;
        r.velocity_x = r.old_velocity_x * -0.5;
        if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < 2.0 {
            r.velocity_x = 2.0;
        }
        if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -2.0 {
            r.velocity_x = -2.0;
        }
    }
    if r.collide_y != 0 {
        r.velocity_y = r.old_velocity_y * -0.5;
        if r.velocity_y > 0.0 && r.velocity_y < 1.0 {
            r.velocity_y = 1.0;
        }
        if r.velocity_y < 0.0 && r.velocity_y > -1.0 {
            r.velocity_y = -1.0;
        }
    }
    if r.direction == -1 && r.velocity_x > -3.0 {
        r.velocity_x -= 0.1;
        if r.velocity_x > 3.0 {
            r.velocity_x -= 0.1;
        } else if r.velocity_x > 0.0 {
            r.velocity_x -= 0.05;
        }
        if r.velocity_x < -3.0 {
            r.velocity_x = -3.0;
        }
    } else if r.direction == 1 && r.velocity_x < 3.0 {
        r.velocity_x += 0.1;
        if r.velocity_x < -3.0 {
            r.velocity_x += 0.1;
        } else if r.velocity_x < 0.0 {
            r.velocity_x += 0.05;
        }
        if r.velocity_x > 3.0 {
            r.velocity_x = 3.0;
        }
    }
    let mut c = service(S_PROBE);
    c.ints[1] = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32 + r.direction;
    c.ints[2] = ((r.position_y + r.height as f32) / 16.0) as i32;
    wait(state, PH_FLY_TAIL, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 1050.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn duck(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 68, position_x: 2000.0, position_y: 1000.0, width: 18, height: 20, direction: 1, target: 0, life: 5, life_max: 5, ..NpcRecord::default() }
    }

    fn run(record: NpcRecord, mut answer: impl FnMut(&NpcCommand) -> NpcHostResult) -> (NpcRecord, Vec<(u16, i32)>) {
        let (ps, ns) = tables();
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(5);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 68, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push((c.kind, c.ints[0]));
            assert!(out.len() < 10);
            let h = answer(&c);
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    #[test]
    fn dry_duck_takes_off() {
        let (r, cs) = run(duck(362), |_| NpcHostResult::default());
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], 1.0);
        assert_eq!({ r.direction }, -1);
        assert_eq!({ r.no_gravity }, 0);
    }

    #[test]
    fn swimming_duck_flees_a_near_player() {
        let mut d = duck(362);
        d.wet = 1;
        d.position_x = 1000.0;
        let (r, cs) = run(d, |_| NpcHostResult::default());
        assert_eq!(cs, vec![(NPC_CMD_SERVICE, S_SWIM)]);
        assert_eq!({ r.ai }[0], 1.0);
        assert_eq!({ r.velocity_y }, -6.0);
    }

    #[test]
    fn flying_duck_poops_probes_and_lands() {
        let mut d = duck(363);
        d.ai[0] = 1.0;
        let (r, cs) = run(d, |c| NpcHostResult { int_value: if c.ints[0] == S_PROBE { 1 } else { 0 }, ..NpcHostResult::default() });
        assert_eq!(cs, vec![(NPC_CMD_SERVICE, S_POOP), (NPC_CMD_SERVICE, S_PROBE)]);
        assert_eq!({ r.no_gravity }, 1);
        assert!(({ r.velocity_x } - 0.1).abs() < 1e-6);
        assert!(({ r.velocity_y } - 0.1).abs() < 1e-6);
        let mut d = duck(363);
        d.ai = [1.0, 299.0, 0.0, 0.0];
        d.local_ai[3] = 1.0;
        d.collide_y = 1;
        let (r, cs) = run(d, |_| NpcHostResult::default());
        assert_eq!(cs, vec![(NPC_CMD_SERVICE, S_TRANSFORM)]);
        assert_eq!({ r.ai }[0], 0.0);
    }
}
