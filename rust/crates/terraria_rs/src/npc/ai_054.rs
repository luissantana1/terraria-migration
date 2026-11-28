//! NPC AI style 54 (pristine NPC.cs 32648, the `aiStyle == 54` block of `AI()`): the Brain of Cthulhu (266). Phase one
//! (`ai[0] >= 0`) creeps toward the target and blinks around it while creepers live; phase two (`ai[0] < 0`) charges
//! and teleports with a fade.
//!
//! Phases:
//!   0  first tick: the creeper ring (service 5400) -> 1.
//!   1  TargetClosest and the 6000 px leash (KILL with the sync flag, `life = 0`) -> 2.
//!   2  phase two reveal (presentation 5400) -> 3.
//!   3  the movement and blink machines natively (the teleport searches use the native WorldGen.SolidTile and
//!      Collision.CanHit); `NetUpdateIgnoreSpamLimit` and the teleport sound are service 5401 -> 4.
//!   4  the end of the tick: service 5402 (statics + `ZoneCrimson`) -> 5.
//!   5  the out-of-crimson drift; done.
//!
//! Ids:
//!   service 5400       `NPC.crimsonBoss = whoAmI`, then the creeper loop: `GetBrainOfCthuluCreepersCount()` x
//!                      (`Next(-width, width)`, `Next(-height, height)`, NewNPC 267, velocity draws, netUpdate).
//!   presentation 5400  the reveal: sound 3, gores 392..395, 20 dust 5, sound 15/0 (all draws in C#).
//!   service 5401       i1 bit0 `SoundEngine.PlaySound(SoundID.Item8, Center)`, bit1 `NetUpdateIgnoreSpamLimit()`.
//!   service 5402       `NPC.crimsonBoss = whoAmI`, i1 = 1 also `NPC.brainOfGravity = whoAmI`; bool_value =
//!                      `Main.player[target].ZoneCrimson` (asked only when the target is alive, i2 = 1).
//!
//! `crimsonBoss` is written at the end of the tick (and before the creeper spawn): nothing in between reads it, and
//! the creepers that read it run later in the NPC loop. Creepers are counted from the peer table.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_CREEPERS: i32 = npc_family_id(54, 0);
pub const P_REVEAL: i32 = npc_family_id(54, 0);
pub const S_HOST_FX: i32 = npc_family_id(54, 1);
pub const S_END: i32 = npc_family_id(54, 2);

const PH_START: u16 = 0;
const PH_LEASH: u16 = 1;
const PH_REVEAL: u16 = 2;
const PH_MOVE: u16 = 3;
const PH_END: u16 = 4;
const PH_DRIFT: u16 = 5;
const PH_DONE: u16 = 6;

const FX_SOUND: i32 = 1;
const FX_NET: i32 = 2;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn service(id: i32, i1: i32, i2: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    c.ints[2] = i2;
    c
}

fn draw_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}

fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Vector2.SafeNormalize(default)`.
fn safe_normalize(x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        return (dx, dy);
    }
    xna_normalize(x, y)
}

/// The teleport search loop shared by both phases: up to 101 tries of a random offset `min..=max` tiles from the
/// target, pushed further along the target's motion. `accept(try, x, y)` decides; returns the tile or the last try.
fn teleport_search(p: &NpcPlayer, rng: &mut UnifiedRandom, min: i32, max: i32, mut accept: impl FnMut(i32, i32, i32) -> Result<bool, i32>) -> Result<Option<(i32, i32)>, i32> {
    let mut tries = 0;
    loop {
        tries += 1;
        let (pcx, pcy) = p.center();
        let mut tx = pcx as i32 / 16;
        let mut ty = pcy as i32 / 16;
        let mut ox = draw_range(rng, min, max + 1)?;
        let mut oy = draw_range(rng, min, max + 1)?;
        if draw_max(rng, 2)? == 0 {
            ox *= -1;
        }
        if draw_max(rng, 2)? == 0 {
            oy *= -1;
        }
        let (mut vx, mut vy) = ((ox * 16) as f32, (oy * 16) as f32);
        let (ax, ay) = safe_normalize(p.velocity_x, p.velocity_y, 0.0, 1.0);
        let (bx, by) = safe_normalize(vx, vy, 0.0, 1.0);
        if ax * bx + ay * by > 0.0 {
            let (nx, ny) = safe_normalize(vx, vy, 0.0, 0.0);
            let speed = length(p.velocity_x, p.velocity_y);
            vx += nx * 16.0 * speed;
            vy += ny * 16.0 * speed;
        }
        tx += (vx / 16.0) as i32;
        ty += (vy / 16.0) as i32;
        if accept(tries, tx, ty)? {
            return Ok(Some((tx, ty)));
        }
        if tries > 100 {
            return Ok(None);
        }
    }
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
                state.extra = [0; 8];
                let r = &mut state.record;
                if input.net_mode != 1 && r.local_ai[0] == 0.0 {
                    r.local_ai[0] = 1.0;
                    return wait(state, PH_LEASH, service(S_CREEPERS, 0, 0));
                }
                phase = PH_LEASH;
            }
            PH_LEASH => {
                let r = &mut state.record;
                if input.net_mode != 1 {
                    target_closest(r, ctx, true)?;
                    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                    let (cx, cy) = r.center();
                    let (px, py) = p.center();
                    if (cx - px).abs() + (cy - py).abs() > 6000.0 {
                        r.life = 0;
                        let mut c = NpcCommand::new(NPC_CMD_KILL);
                        c.ints[0] = 1;
                        return wait(state, PH_REVEAL, c);
                    }
                }
                phase = PH_REVEAL;
            }
            PH_REVEAL => {
                let r = &mut state.record;
                if r.ai[0] < 0.0 {
                    if input.get_good_world != 0 {
                        state.extra[0] = 1; // brainOfGravity
                    }
                    if r.local_ai[2] == 0.0 {
                        r.local_ai[2] = 1.0;
                        let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                        c.ints[0] = P_REVEAL;
                        return wait(state, PH_MOVE, c);
                    }
                }
                phase = PH_MOVE;
            }
            PH_MOVE => {
                let fx = movement(state, ctx, rng)?;
                if fx != 0 {
                    return wait(state, PH_END, service(S_HOST_FX, fx, 0));
                }
                phase = PH_END;
            }
            PH_END => {
                let r = &state.record;
                let alive = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?.dead == 0;
                state.extra[1] = alive as i32;
                return wait(state, PH_DRIFT, service(S_END, state.extra[0], alive as i32));
            }
            PH_DRIFT => {
                let h = host.ok_or(NPC_ERR_BAD_STATE)?;
                let alive = state.extra[1] != 0;
                let r = &mut state.record;
                if !alive || h.bool_value == 0 {
                    if r.local_ai[3] < 120.0 {
                        r.local_ai[3] += 1.0;
                    }
                    if r.local_ai[3] > 60.0 {
                        r.velocity_y += (r.local_ai[3] - 60.0) * 0.25;
                    }
                    r.ai[0] = 2.0;
                    r.alpha = 10;
                } else if r.local_ai[3] > 0.0 {
                    r.local_ai[3] -= 1.0;
                }
                phase = PH_DONE;
            }
            PH_DONE => {
                state.phase = PH_DONE;
                state.waiting = NPC_CMD_DONE;
                return Ok(NpcCommand::new(NPC_CMD_DONE));
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

/// Everything from `dontTakeDamage = false` (phase two) / the creep (phase one) to the end of the blink machines.
/// Returns the host effects to run (FX_*), in pristine order a sound always precedes the net update.
fn movement(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let input = state.input;
    let r = &mut state.record;
    let mut fx = 0;
    if r.ai[0] < 0.0 {
        r.dont_take_damage = 0;
        target_closest(r, ctx, true)?;
        let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let (cx, cy) = r.center();
        let (px, py) = p.center();
        let mut dx = px - cx;
        let mut dy = py - cy;
        let mut d = length(dx, dy);
        d = 8.0 / d;
        dx *= d;
        dy *= d;
        r.velocity_x = (r.velocity_x * 50.0 + dx) / 51.0;
        r.velocity_y = (r.velocity_y * 50.0 + dy) / 51.0;
        if r.ai[0] == -1.0 {
            if input.net_mode != 1 {
                r.local_ai[1] += 1.0;
                if r.just_hit != 0 {
                    r.local_ai[1] -= draw_max(rng, 5)? as f32;
                }
                let mut limit = 60 + draw_max(rng, 120)?;
                if input.net_mode != 0 {
                    limit += draw_range(rng, 30, 90)?;
                }
                if r.local_ai[1] >= limit as f32 {
                    r.local_ai[1] = 0.0;
                    target_closest(r, ctx, true)?;
                    let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                    let found = teleport_search(&p, rng, 10, 12, |tries, x, y| Ok(tries > 100 || !crate::tile_grid::projectile_worldgen_solid_tile(x, y)?))?;
                    if let Some((x, y)) = found {
                        r.ai[3] = 0.0;
                        r.ai[0] = -2.0;
                        r.ai[1] = x as f32;
                        r.ai[2] = y as f32;
                        fx |= FX_NET;
                    }
                }
            }
        } else if r.ai[0] == -2.0 {
            r.velocity_x *= 0.9;
            r.velocity_y *= 0.9;
            r.ai[3] += if input.net_mode != 0 { 15.0 } else { 25.0 };
            if r.ai[3] >= 255.0 {
                r.ai[3] = 255.0;
                r.position_x = r.ai[1] * 16.0 - (r.width / 2) as f32;
                r.position_y = r.ai[2] * 16.0 - (r.height / 2) as f32;
                fx |= FX_SOUND | FX_NET;
                r.ai[0] = -3.0;
            }
            r.alpha = r.ai[3] as i32;
        } else if r.ai[0] == -3.0 {
            r.ai[3] -= if input.net_mode != 0 { 15.0 } else { 25.0 };
            if r.ai[3] <= 0.0 {
                r.ai[3] = 0.0;
                r.ai[0] = -1.0;
                fx |= FX_NET;
            }
            r.alpha = r.ai[3] as i32;
        }
    } else {
        target_closest(r, ctx, true)?;
        let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let (cx, cy) = r.center();
        let (px, py) = p.center();
        let dx = px - cx;
        let dy = py - cy;
        let mut d = length(dx, dy);
        let mut speed = 1.0f32;
        if input.get_good_world != 0 {
            speed *= 3.0;
        }
        if d < speed {
            r.velocity_x = dx;
            r.velocity_y = dy;
        } else {
            d = speed / d;
            r.velocity_x = dx * d;
            r.velocity_y = dy * d;
        }
        if r.ai[0] == 0.0 {
            if input.net_mode != 1 {
                let creepers = ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == 267).count();
                if creepers == 0 {
                    r.ai[0] = -1.0;
                    r.local_ai[1] = 0.0;
                    r.alpha = 0;
                    r.net_update = 1;
                }
                r.local_ai[1] += 1.0;
                if r.local_ai[1] >= (120 + draw_max(rng, 300)?) as f32 {
                    r.local_ai[1] = 0.0;
                    target_closest(r, ctx, true)?;
                    let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                    let found = teleport_search(&p, rng, 12, 40, |tries, x, y| {
                        if tries > 100 {
                            return Ok(true);
                        }
                        if crate::tile_grid::projectile_worldgen_solid_tile(x, y)? {
                            return Ok(false);
                        }
                        Ok(tries > 75 || can_hit_points((x * 16) as f32, (y * 16) as f32, 1, 1, p.position_x, p.position_y, p.width, p.height)?)
                    })?;
                    if let Some((x, y)) = found {
                        r.ai[0] = 1.0;
                        r.ai[1] = x as f32;
                        r.ai[2] = y as f32;
                        r.net_update = 1;
                    }
                }
            }
        } else if r.ai[0] == 1.0 {
            r.alpha += 5;
            if r.alpha >= 255 {
                fx |= FX_SOUND;
                r.alpha = 255;
                r.position_x = r.ai[1] * 16.0 - (r.width / 2) as f32;
                r.position_y = r.ai[2] * 16.0 - (r.height / 2) as f32;
                r.ai[0] = 2.0;
            }
        } else if r.ai[0] == 2.0 {
            r.alpha -= 5;
            if r.alpha <= 0 {
                r.alpha = 0;
                r.ai[0] = 0.0;
            }
        }
    }
    Ok(fx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(r: NpcRecord, ns: &[NpcPeer], zone: bool) -> (NpcRecord, Vec<NpcCommand>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 600.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let input = NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: ns };
        let mut rng = UnifiedRandom::new(21);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 54, input, record: r, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 8);
            let h = NpcHostResult { bool_value: zone as u8, ..NpcHostResult::default() };
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn brain() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 266, ai_style: 54, who_am_i: 1, position_x: 300.0, position_y: 300.0, width: 160, height: 110, life: 1000, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    fn ids(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, c.ints[0])).collect()
    }

    #[test]
    fn first_tick_spawns_creepers_and_creeps() {
        let _g = super::super::ai_118::tests::grid(64, 64, |_, _| 0);
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        ns[5] = NpcPeer { active: 1, npc_type: 267, ..NpcPeer::default() };
        let (r, cs) = run(brain(), &ns, true);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_CREEPERS), (NPC_CMD_SERVICE, S_END)]);
        assert_eq!({ r.local_ai }[0], 1.0);
        assert!(({ r.velocity_x } - 1.0).abs() < 0.02, "creeps at speed 1 toward the player");
        assert_eq!({ r.ai }[0], 0.0);
    }

    #[test]
    fn no_creepers_reveals_and_charges() {
        let _g = super::super::ai_118::tests::grid(64, 64, |_, _| 0);
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let mut b = brain();
        b.local_ai[0] = 1.0;
        let (r, cs) = run(b, &ns, true);
        assert_eq!({ r.ai }[0], -1.0, "no creepers: phase two");
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_END)]);
        let (r, cs) = run(r, &ns, false);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_REVEAL), (NPC_CMD_SERVICE, S_END)]);
        assert_eq!(({ r.ai }[0], { r.alpha }, { r.local_ai }[3]), (2.0, 10, 1.0), "out of the crimson");
    }

    #[test]
    fn phase_two_blink_fades_and_moves() {
        let _g = super::super::ai_118::tests::grid(64, 64, |_, _| 0);
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let mut b = brain();
        b.local_ai = [1.0, 0.0, 1.0, 0.0];
        b.ai = [-2.0, 30.0, 20.0, 240.0];
        let (r, cs) = run(b, &ns, true);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_HOST_FX), (NPC_CMD_SERVICE, S_END)]);
        assert_eq!({ cs[0].ints }[1], FX_SOUND | FX_NET);
        assert_eq!(({ r.ai }[0], { r.alpha }, { r.position_x }), (-3.0, 255, 400.0));
    }
}
