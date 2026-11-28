//! NPC AI style 9 (pristine NPC.cs 21467, the `aiStyle == 9` block of `AI()`): straight-flying hostile spells and
//! fireballs: burning sphere (25), water sphere (33), chaos ball (30/665), vile spit (112/666) and the solar flare
//! (516).
//!
//! Phases:
//!   0  type 516 opening (alpha, the first-tick launch with RotatedByRandom + NextFloat drawn natively), then its
//!      collide / proximity check -> STRIKE_NPC (StrikeNPCNoInteraction(9999, 0, direction)) -> 1, else 1 inline.
//!   1  getGoodWorld facts (service 900, only with getGoodWorld for types 25/33) -> 2, else 2 inline.
//!   2  target == 255 launch, the getGoodWorld dontTakeDamage, the 112/666 damage (type 666: service 901) -> 3.
//!   3  112/666: ai[0] counter; on ai[0] == 2 position += velocity, SOUND 4/9, dust burst (presentation 900) -> 4.
//!   4  112/666 inside tiles: STRIKE_NPC (9999, 0, 0) -> 5.
//!   5  EncourageDespawn(100); type 516 homing, done; else the trail dust loop (presentation 901) -> 6.
//!   6  rotation += 0.4 * direction; done.
//! Ids:
//!   presentation 900  the 20 dust 18 burst of 112/666 (draws in C#).
//!   presentation 901  the two-pass trail loop (alpha = 255 for 30/665, dusts, the 33 Next(5) extra dust, the default
//!                     AddLight), with `position += netOffset` / `-= netOffset` around it, verbatim (draws in C#).
//!   service 900       int bit0 = AnyNPCs(35), bit1 = AnyNPCs(113).
//!   service 901       int = GetAttackDamage_CappedAtMaster(f0).
//! Locals over yields: extra[0] the service 900 bits.
//! Approximation: a type 516 targeting player 255 (Main.player[255], the server dummy, is not in the context table) uses
//! a default 20x42 player at (0, 0).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_BURST: i32 = npc_family_id(9, 0);
pub const P_TRAIL: i32 = npc_family_id(9, 1);
pub const S_ANY: i32 = npc_family_id(9, 0);
pub const S_DAMAGE_CAPPED: i32 = npc_family_id(9, 1);

fn player_or_dummy(ctx: &NpcContext, t: i32) -> Result<NpcPlayer, i32> {
    match ctx.player(t) {
        Some(p) => Ok(*p),
        None if t == 255 => Ok(NpcPlayer { width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, index: 255, ..NpcPlayer::default() }),
        None => Err(NPC_ERR_TABLE),
    }
}

fn red_hat(r: &NpcRecord) -> bool {
    let (t, ai3, l3) = (r.npc_type, r.ai[3], r.local_ai[3]);
    if (t != 35 || ai3 != 1.0) && (t != 36 || l3 != 1.0) && (t != 32 || l3 != 1.0) {
        if t == 33 {
            return ai3 == 1.0;
        }
        return false;
    }
    true
}

fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn has_nans(x: f32, y: f32) -> bool {
    x.is_nan() || y.is_nan()
}

fn strike(r: &NpcRecord, hit_direction: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_STRIKE_NPC);
    c.ints[0] = r.who_am_i;
    c.ints[1] = 9999;
    c.ints[2] = hit_direction;
    c.ints[3] = 1;
    c.floats[0] = 0.0;
    c
}

fn cmd(kind: u16, id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    c
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(Some(c))
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    loop {
        if let Some(c) = step(state, &mut host, ctx, rng)? {
            return Ok(c);
        }
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let r = &mut state.record;
            if r.npc_type == 516 {
                if r.alpha < 220 {
                    r.alpha += 40;
                }
                let p = player_or_dummy(ctx, r.target)?;
                if r.ai[0] == 0.0 {
                    r.ai[0] = 1.0;
                    let (pcx, pcy) = p.center();
                    let (cx, cy) = r.center();
                    let (mut x, mut y) = xna_normalize(pcx - cx, pcy - cy);
                    if has_nans(x, y) {
                        x = 0.0;
                        y = -1.0;
                    }
                    let max = 1.5707963705062866f64;
                    let a = rng.next_double() * max - rng.next_double() * max;
                    (x, y) = rotated_by(x, y, a);
                    (x, y) = rotated_by(x, y, -0.7853981852531433);
                    if y > 0.2 {
                        y = 0.2;
                    }
                    let s = 6.0 + rng.next_double() as f32 * 4.0;
                    r.velocity_x = x * s;
                    r.velocity_y = y * s;
                }
                let (pcx, pcy) = p.center();
                let (cx, cy) = r.center();
                let (dx, dy) = (pcx - cx, pcy - cy);
                if r.collide_x != 0 || r.collide_y != 0 || length(dx, dy) < 20.0 {
                    let c = strike(r, r.direction);
                    return wait(state, 1, c);
                }
            }
            state.phase = 1;
        }
        1 => {
            host.take();
            let t = state.record.npc_type;
            state.extra[0] = 0;
            if input.get_good_world != 0 && (t == 25 || t == 33) {
                return wait(state, 2, cmd(NPC_CMD_SERVICE, S_ANY));
            }
            state.phase = 2;
        }
        2 => {
            if let Some(h) = host.take() {
                state.extra[0] = h.int_value;
            }
            let any35 = state.extra[0] & 1 != 0;
            let any113 = state.extra[0] & 2 != 0;
            let flag9 = red_hat(&state.record);
            let r = &mut state.record;
            if r.target == 255 {
                target_closest(r, ctx, true)?;
                let mut num125 = 6;
                if r.npc_type == 25 {
                    num125 = 5;
                }
                if r.npc_type == 112 || r.npc_type == 666 {
                    num125 = 7;
                }
                if input.get_good_world != 0 {
                    if r.npc_type == 33 && any35 {
                        num125 = 10;
                        if flag9 {
                            num125 = 8;
                        }
                    }
                    if r.npc_type == 25 && any113 {
                        num125 = 14;
                    }
                    if r.npc_type == 666 {
                        num125 = 10;
                    }
                }
                let p = player_or_dummy(ctx, r.target)?;
                let (cx, cy) = r.center();
                let (pcx, pcy) = p.center();
                let num126 = pcx - cx;
                let num127 = pcy - cy;
                let mut num128 = length(num126, num127);
                if num128 <= 0.0 {
                    num128 = 1.0;
                }
                num128 = num125 as f32 / num128;
                r.velocity_x = num126 * num128;
                r.velocity_y = num127 * num128;
            }
            if input.get_good_world != 0 && r.dont_take_damage == 0 {
                if r.npc_type == 33 && any35 {
                    r.dont_take_damage = 1;
                } else if r.npc_type == 25 && any113 {
                    r.dont_take_damage = 1;
                } else if r.npc_type == 666 && ((r.center().1 / 16.0) as f64) < input.world_surface {
                    r.dont_take_damage = 1;
                }
            }
            if r.npc_type == 112 || r.npc_type == 666 {
                r.damage = r.def_damage;
                if r.npc_type == 666 {
                    let mut c = cmd(NPC_CMD_SERVICE, S_DAMAGE_CAPPED);
                    c.floats[0] = 32.0;
                    return wait(state, 3, c);
                }
            }
            state.phase = 3;
        }
        3 => {
            if let Some(h) = host.take() {
                state.record.damage = h.int_value;
            }
            let r = &mut state.record;
            state.phase = 4;
            if r.npc_type == 112 || r.npc_type == 666 {
                r.ai[0] += 1.0;
                if r.ai[0] > 3.0 {
                    r.ai[0] = 3.0;
                }
                if r.ai[0] == 2.0 {
                    r.position_x += r.velocity_x;
                    r.position_y += r.velocity_y;
                    let mut c = NpcCommand::new(NPC_CMD_SOUND);
                    c.ints[0] = 4;
                    c.ints[1] = r.position_x as i32;
                    c.ints[2] = r.position_y as i32;
                    c.ints[3] = 9;
                    c.floats[0] = 1.0;
                    c.floats[1] = 0.0;
                    return wait(state, 30, c);
                }
            }
        }
        30 => {
            host.take();
            return wait(state, 4, cmd(NPC_CMD_PRESENTATION, P_BURST));
        }
        4 => {
            host.take();
            let r = &state.record;
            if (r.npc_type == 112 || r.npc_type == 666) && solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                let c = strike(r, 0);
                return wait(state, 5, c);
            }
            state.phase = 5;
        }
        5 => {
            host.take();
            let r = &mut state.record;
            if r.time_left > 100 {
                r.time_left = 100;
            }
            r.despawn_encouraged = 1;
            if r.npc_type == 516 {
                r.rotation += 0.1 * r.direction as f32;
                let num131 = 15.0f32;
                let num132 = 1.0f32 / 12.0;
                let p = player_or_dummy(ctx, r.target)?;
                let (cx, cy) = r.center();
                let (pcx, pcy) = p.center();
                let (mut x, mut y) = xna_normalize(pcx - cx, pcy - cy);
                if has_nans(x, y) {
                    x = r.direction as f32;
                    y = 0.0;
                }
                let len = length(r.velocity_x, r.velocity_y) + num132;
                let nx = r.velocity_x * (num131 - 1.0) + x * len;
                let ny = r.velocity_y * (num131 - 1.0) + y * len;
                r.velocity_x = fna_div(nx, num131);
                r.velocity_y = fna_div(ny, num131);
                if length(r.velocity_x, r.velocity_y) < 6.0 {
                    r.velocity_x *= 1.05;
                    r.velocity_y *= 1.05;
                }
                return finish(state);
            }
            return wait(state, 6, cmd(NPC_CMD_PRESENTATION, P_TRAIL));
        }
        6 => {
            host.take();
            let r = &mut state.record;
            r.rotation += 0.4 * r.direction as f32;
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(record: NpcRecord, input: NpcAiInput) -> (NpcRecord, Vec<NpcCommand>) {
        let (r, out, end) = run_any(record, input);
        end.expect("pump");
        (r, out)
    }

    /// Like `run`, but a pump error (no tile grid in a unit test) ends the run instead of failing it.
    fn run_any(record: NpcRecord, input: NpcAiInput) -> (NpcRecord, Vec<NpcCommand>, Result<(), i32>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1400.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(5);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 9, input, record, ..NpcAiState::default() };
        let mut out = vec![];
        let mut c = match advance(&mut state, None, &ctx, &mut rng) {
            Ok(c) => c,
            Err(e) => return (state.record, out, Err(e)),
        };
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 16);
            let h = NpcHostResult { int_value: if c.ints[0] == S_DAMAGE_CAPPED && c.kind == NPC_CMD_SERVICE { 77 } else { 0 }, ..NpcHostResult::default() };
            c = match advance(&mut state, Some(&h), &ctx, &mut rng) {
                Ok(c) => c,
                Err(e) => return (state.record, out, Err(e)),
            };
        }
        (state.record, out, Ok(()))
    }

    fn ball(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 9, position_x: 1000.0, position_y: 1000.0, width: 16, height: 16, direction: 1, target: 255, old_target: 255, time_left: 750, def_damage: 30, ..NpcRecord::default() }
    }

    #[test]
    fn burning_sphere_launches_at_the_target() {
        let (r, cs) = run(ball(25), NpcAiInput::default());
        assert_eq!(cs.iter().map(|c| (c.kind, c.ints[0])).collect::<Vec<_>>(), vec![(NPC_CMD_PRESENTATION, P_TRAIL)]);
        assert!(({ r.velocity_x } - 5.0).abs() < 0.1);
        assert_eq!(({ r.target }, { r.time_left }, { r.despawn_encouraged }), (0, 100, 1));
        assert_eq!({ r.rotation }, 0.4);
    }

    #[test]
    fn vile_spit_666_asks_damage_and_bursts_on_the_second_tick() {
        let input = NpcAiInput { world_surface: 10.0, ..NpcAiInput::default() };
        let mut s = ball(666);
        s.ai[0] = 1.0;
        // The tile probe after the burst needs the native grid; without one the pump stops there (managed fallback).
        let (r, cs, _) = run_any(s, input);
        let kinds: Vec<u16> = cs.iter().take(3).map(|c| c.kind).collect();
        assert_eq!(kinds, vec![NPC_CMD_SERVICE, NPC_CMD_SOUND, NPC_CMD_PRESENTATION]);
        assert_eq!(({ r.damage }, { r.ai }[0]), (77, 2.0));
    }

    #[test]
    fn solar_flare_launches_with_native_draws_and_homes() {
        let mut s = ball(516);
        s.target = 0;
        let (r, cs) = run(s, NpcAiInput::default());
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], 1.0);
        let speed = ({ r.velocity_x } * { r.velocity_x } + { r.velocity_y } * { r.velocity_y }).sqrt();
        assert!(speed > 5.0 && speed < 11.0, "{speed}");
        assert_eq!({ r.alpha }, 40);
    }
}
