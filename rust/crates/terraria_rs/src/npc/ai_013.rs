//! NPC AI style 13: the anchored plants (man eater 43, snatcher 56, clinger 101, angry trapper 175, the fungi bulbs
//! 259/260), pristine `NPC.AI()` inline block (NPC.cs 22736).
//!
//! Phases:
//!   0  `WorldGen.InWorld(ai[0], ai[1], 5)` natively (out of the world: done); service 1300 checks the anchor tile
//!      (kills the NPC when it is gone, else `FixExploitManEaters.ProtectSpot`) -> 1.
//!   1  bool false: done. TargetClosest, the tether steering, rotation, wall bounce; net client: done. Type 101's
//!      shot (two `Next(-10, 11)` draws native, service 1301 spawns) -> 2.
//!   2  type 260's spore spawn (two draws native, service 1302 spawns NPC 261) -> 3; 3 done.
//!
//! Ids:
//!   service 1300  anchor tile: `Main.tile[i1, i2]` null -> new Tile; inactive -> life = -1, HitEffect(), active =
//!                 false, bool = 0; else ProtectSpot(i1, i2), bool = 1.
//!   service 1301  clinger shot: `Projectile.NewProjectile(f0, f1, f2, f3, 96, GetAttackDamage_ForProjectiles(22,
//!                 17.6))`, then that projectile's timeLeft = 300.
//!   service 1302  `NewNPC(ProjectileNPC source, (int)Center.X, (int)Center.Y, 261)` with velocity (f0, f1), netUpdate.
//! Scratch: scratch_f[0] = `num222` (the tether y offset; type 260 reads its sign after the 101 block).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_ANCHOR: i32 = npc_family_id(13, 0);
pub const S_SHOOT_101: i32 = npc_family_id(13, 1);
pub const S_SPAWN_261: i32 = npc_family_id(13, 2);

const PH_START: u16 = 0;
const PH_ANCHOR: u16 = 1;
const PH_260: u16 = 2;
const PH_DONE: u16 = 3;

fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn in_world(input: &NpcAiInput, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= input.max_tiles_x - fluff || y < fluff || y >= input.max_tiles_y - fluff)
}

fn sqrt_f(v: f32) -> f32 {
    (v as f64).sqrt() as f32
}

/// `NPC.AI_GlobalFiringDistanceCheck`: the shooter inside the max world view (1920 x 1200) around the target, shrunk
/// by 50 on every side.
fn firing_distance_ok(shoot: (f32, f32), target: (f32, f32)) -> bool {
    let (tx, ty) = (target.0 as i32, target.1 as i32);
    let (x, y, w, h) = (tx - 1920 / 2 + 50, ty - 1200 / 2 + 50, 1920 - 100, 1200 - 100);
    let (px, py) = (shoot.0 as i32, shoot.1 as i32);
    x <= px && px < x + w && y <= py && py < y + h
}

fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    // MathHelper.Clamp: value > max ? max : value < min ? min : value
    if v > hi {
        hi
    } else if v < lo {
        lo
    } else {
        v
    }
}

/// `(!SolidCollision(position, width, height) & flag23) && Collision.CanHit(this, player)`.
fn can_shoot(r: &NpcRecord, p: &NpcPlayer, input: &NpcAiInput) -> Result<bool, i32> {
    let solid = solid_collision(r.position_x, r.position_y, r.width, r.height, false, input)?;
    let in_range = firing_distance_ok(r.center(), p.center());
    if !(!solid & in_range) {
        return Ok(false);
    }
    can_hit_player(r, p)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let input = state.input;
    match state.phase {
        PH_START => {
            let (x, y) = (state.record.ai[0] as i32, state.record.ai[1] as i32);
            if !in_world(&input, x, y, 5) {
                return done(state);
            }
            let mut c = service(S_ANCHOR);
            c.ints[1] = x;
            c.ints[2] = y;
            wait(state, PH_ANCHOR, c)
        }
        PH_ANCHOR => {
            if host.map(|h| h.bool_value).unwrap_or(0) == 0 {
                return done(state);
            }
            target_closest(&mut state.record, ctx, true)?;
            let r = &mut state.record;
            let num217 = r.ai[0] as i32;
            let num218 = r.ai[1] as i32;
            let mut num219 = 0.035f32;
            let mut num220 = 150f32;
            let t = r.npc_type;
            if t == 43 {
                num220 = if input.get_good_world == 0 { 250.0 } else { 350.0 };
            }
            if t == 101 {
                num220 = 175.0;
            }
            if t == 259 {
                num220 = 100.0;
            }
            if t == 175 {
                num220 = 500.0;
                num219 = 0.05;
            }
            if t == 260 {
                num220 = 350.0;
                num219 = 0.15;
            }
            r.ai[2] += 1.0;
            if r.ai[2] > 300.0 {
                num220 = ((num220 as f64) * 1.3) as i32 as f32;
                if r.ai[2] > 450.0 {
                    r.ai[2] = 0.0;
                }
            }
            let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let (pcx, pcy) = p.center();
            let vx = (num217 * 16 + 8) as f32;
            let vy = (num218 * 16 + 8) as f32;
            let mut num221 = pcx - (r.width / 2) as f32 - vx;
            let mut num222 = pcy - (r.height / 2) as f32 - vy;
            let mut num223 = sqrt_f(num221 * num221 + num222 * num222);
            if num223 > num220 {
                num223 = num220 / num223;
                num221 *= num223;
                num222 *= num223;
            }
            if r.position_x < vx + num221 {
                r.velocity_x += num219;
                if r.velocity_x < 0.0 && num221 > 0.0 {
                    r.velocity_x += num219 * 1.5;
                }
            } else if r.position_x > vx + num221 {
                r.velocity_x -= num219;
                if r.velocity_x > 0.0 && num221 < 0.0 {
                    r.velocity_x -= num219 * 1.5;
                }
            }
            if r.position_y < vy + num222 {
                r.velocity_y += num219;
                if r.velocity_y < 0.0 && num222 > 0.0 {
                    r.velocity_y += num219 * 1.5;
                }
            } else if r.position_y > vy + num222 {
                r.velocity_y -= num219;
                if r.velocity_y > 0.0 && num222 < 0.0 {
                    r.velocity_y -= num219 * 1.5;
                }
            }
            let lim = if t == 43 {
                if input.get_good_world != 0 {
                    3.5
                } else {
                    3.0
                }
            } else if t == 175 {
                4.0
            } else {
                2.0
            };
            r.velocity_x = clamp(r.velocity_x, -lim, lim);
            r.velocity_y = clamp(r.velocity_y, -lim, lim);
            if t == 259 || t == 260 {
                r.rotation = ((num222 as f64).atan2(num221 as f64)) as f32 + 1.57;
            } else {
                if num221 > 0.0 {
                    r.sprite_direction = 1;
                    r.rotation = ((num222 as f64).atan2(num221 as f64)) as f32;
                }
                if num221 < 0.0 {
                    r.sprite_direction = -1;
                    r.rotation = ((num222 as f64).atan2(num221 as f64)) as f32 + 3.14;
                }
            }
            if r.collide_x != 0 {
                r.net_update = 1;
                r.velocity_x = r.old_velocity_x * -0.7;
                if r.velocity_x > 0.0 && r.velocity_x < 2.0 {
                    r.velocity_x = 2.0;
                }
                if r.velocity_x < 0.0 && r.velocity_x > -2.0 {
                    r.velocity_x = -2.0;
                }
            }
            if r.collide_y != 0 {
                r.net_update = 1;
                r.velocity_y = r.old_velocity_y * -0.7;
                if r.velocity_y > 0.0 && r.velocity_y < 2.0 {
                    r.velocity_y = 2.0;
                }
                if r.velocity_y < 0.0 && r.velocity_y > -2.0 {
                    r.velocity_y = -2.0;
                }
            }
            state.scratch_f[0] = num222;
            if input.net_mode == 1 {
                return done(state);
            }
            let r = &mut state.record;
            if t == 101 && p.dead == 0 {
                if r.just_hit != 0 {
                    r.local_ai[0] = 0.0;
                }
                r.local_ai[0] += 1.0;
                if r.local_ai[0] >= 120.0 {
                    if can_shoot(r, p, &input)? {
                        let num224 = 10f32;
                        let ox = r.position_x + r.width as f32 * 0.5;
                        let oy = r.position_y + r.height as f32 * 0.5;
                        let mut dx = p.position_x + p.width as f32 * 0.5 - ox + draw_range(rng, -10, 11)? as f32;
                        let mut dy = p.position_y + p.height as f32 * 0.5 - oy + draw_range(rng, -10, 11)? as f32;
                        let mut d = sqrt_f(dx * dx + dy * dy);
                        d = num224 / d;
                        dx *= d;
                        dy *= d;
                        r.local_ai[0] = 0.0;
                        let mut c = service(S_SHOOT_101);
                        c.floats[0] = ox;
                        c.floats[1] = oy;
                        c.floats[2] = dx;
                        c.floats[3] = dy;
                        return wait(state, PH_260, c);
                    } else {
                        r.local_ai[0] = 100.0;
                    }
                }
            }
            state.phase = PH_260;
            run_260(state, ctx, rng)
        }
        PH_260 => run_260(state, ctx, rng),
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn run_260(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let input = state.input;
    let num222_old = state.scratch_f[0];
    let r = &mut state.record;
    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    if r.npc_type != 260 || p.dead != 0 {
        return done(state);
    }
    if r.just_hit != 0 {
        r.local_ai[0] = 0.0;
    }
    r.local_ai[0] += 1.0;
    if !(r.local_ai[0] >= 150.0) {
        return done(state);
    }
    if can_shoot(r, p, &input)? {
        let num227 = 14f32;
        let ox = r.position_x + r.width as f32 * 0.5;
        let oy = r.position_y + r.height as f32 * 0.5;
        let mut dx = p.position_x + p.width as f32 * 0.5 - ox + draw_range(rng, -10, 11)? as f32;
        let mut num228 = (dx * 0.1).abs();
        if num222_old > 0.0 {
            num228 = 0.0;
        }
        let mut dy = p.position_y + p.height as f32 * 0.5 - oy + draw_range(rng, -10, 11)? as f32 - num228;
        let mut d = sqrt_f(dx * dx + dy * dy);
        d = num227 / d;
        dx *= d;
        dy *= d;
        r.local_ai[0] = 0.0;
        let mut c = service(S_SPAWN_261);
        c.floats[0] = dx;
        c.floats[1] = dy;
        return wait(state, PH_DONE, c);
    }
    r.local_ai[0] = 130.0;
    done(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 1600.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn plant(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 13, position_x: 1000.0, position_y: 1000.0, width: 30, height: 30, ai: [62.0, 63.0, 0.0, 0.0], target: 255, old_target: 255, life: 100, life_max: 100, ..NpcRecord::default() }
    }

    fn run(record: NpcRecord, anchor: bool) -> (NpcRecord, Vec<NpcCommand>, Result<(), i32>) {
        let (ps, ns) = tables();
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(5);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 13, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            let h = NpcHostResult { bool_value: anchor as u8, ..NpcHostResult::default() };
            match advance(&mut state, Some(&h), &ctx, &mut rng) {
                Ok(n) => c = n,
                Err(e) => return (state.record, out, Err(e)),
            }
        }
        (state.record, out, Ok(()))
    }

    #[test]
    fn missing_anchor_stops_after_the_service() {
        let (r, cs, res) = run(plant(43), false);
        assert!(res.is_ok());
        assert_eq!(cs.len(), 1);
        assert_eq!({ cs[0].ints }[0], S_ANCHOR);
        assert_eq!(({ cs[0].ints }[1], { cs[0].ints }[2]), (62, 63));
        assert_eq!({ r.velocity_x }, 0.0);
    }

    #[test]
    fn man_eater_steers_toward_the_player() {
        let (r, cs, res) = run(plant(43), true);
        // No tile grid in the unit test: the steering runs, no shot is attempted for type 43.
        assert!(res.is_ok());
        assert_eq!(cs.len(), 1);
        assert_eq!({ r.target }, 0);
        assert!({ r.velocity_x } > 0.0);
        assert_eq!({ r.ai }[2], 1.0);
        assert_eq!({ r.sprite_direction }, 1);
    }

    #[test]
    fn out_of_world_is_a_no_op() {
        let mut p = plant(43);
        p.ai[0] = 2.0;
        let (r, cs, res) = run(p, true);
        assert!(res.is_ok() && cs.is_empty());
        assert_eq!(r, p);
    }
}
