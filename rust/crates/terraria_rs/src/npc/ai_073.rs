//! NPC AI style 73 (pristine NPC.cs 35460, the `aiStyle == 73` block of `AI()`): the Martian Turret (387): brake, warm
//! up, and fire a lightning bolt (projectile 435) every 180 ticks while the target is in firing range.
//!
//! Phases:
//!   0  TargetClosest(false), brake, the range check; 387 warm-up: the spinning dust and light (presentation 7300) ->
//!      done; warmed up: the light (presentation 7301) -> 1.
//!   1  the timer; the shot: aim draws natively, then service 7300 (damage + spawn) -> 2; done.
//!   2  done after the shot.
//!
//! Ids:
//!   presentation 7300  387 warm-up: 8 x `Dust.NewDust(Center, 0, 0, 226, ...)` on the spinning point (f0 =
//!                      `ai[1] / 60`), then `Lighting.AddLight` scaled by f0.
//!   presentation 7301  387 warmed up: `Lighting.AddLight(Center tile, 0.1, 0.5, 0.7)`.
//!   service 7300       `NewProjectile(f0, f1, f2, f3, 435, GetAttackDamage_ForProjectiles(35, 35 * f4), 0, myPlayer)`.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_WARMUP: i32 = npc_family_id(73, 0);
pub const P_LIGHT: i32 = npc_family_id(73, 1);
pub const S_FIRE: i32 = npc_family_id(73, 0);

const PH_START: u16 = 0;
const PH_TIMER: u16 = 1;
const PH_DONE: u16 = 2;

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

/// `NPC.AI_GlobalFiringDistanceCheck`: the shooter inside the max world view (1920 x 1200) around the target, shrunk
/// by 50 on every side.
fn firing_distance_ok(shoot: (f32, f32), target: (f32, f32)) -> bool {
    let (tx, ty) = (target.0 as i32, target.1 as i32);
    let (x, y, w, h) = (tx - 1920 / 2 + 50, ty - 1200 / 2 + 50, 1920 - 100, 1200 - 100);
    let (px, py) = (shoot.0 as i32, shoot.1 as i32);
    x <= px && px < x + w && y <= py && py < y + h
}

fn draw(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            target_closest(r, ctx, false)?;
            r.sprite_direction = r.direction;
            r.velocity_x *= 0.93;
            if r.velocity_x > -0.1 && r.velocity_x < 0.1 {
                r.velocity_x = 0.0;
            }
            let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let in_range = p.active != 0 && p.dead == 0 && firing_distance_ok(r.center(), p.center());
            state.extra[0] = in_range as i32;
            if r.npc_type == 387 {
                let (full, half) = (120.0f32, 60.0f32);
                if r.ai[1] < full {
                    r.ai[1] += 1.0;
                    if r.ai[1] > 60.0 {
                        let t = (r.ai[1] - half) / (full - half);
                        r.alpha = ((1.0 - t) * 255.0) as i32;
                    } else {
                        r.alpha = 255;
                    }
                    r.dont_take_damage = 1;
                    r.frame_counter = 0.0;
                    r.frame_y = 0;
                    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                    c.ints[0] = P_WARMUP;
                    c.floats[0] = r.ai[1] / half;
                    return wait(state, PH_DONE, c);
                }
                if r.ai[1] == full {
                    r.ai[1] += 1.0;
                    r.net_update = 1;
                }
                let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                c.ints[0] = P_LIGHT;
                return wait(state, PH_TIMER, c);
            }
            timer(state, ctx, rng)
        }
        PH_TIMER => {
            let r = &mut state.record;
            r.dont_take_damage = 0;
            r.alpha = 0;
            timer(state, ctx, rng)
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn timer(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let in_range = state.extra[0] != 0;
    let r = &mut state.record;
    if r.ai[0] == 0.0 && !in_range {
        r.ai[0] = -120.0;
    }
    if r.ai[0] < 60.0 {
        r.ai[0] += 1.0;
    }
    if r.just_hit != 0 {
        r.ai[0] = -30.0;
        r.net_update = 1;
    }
    if r.ai[0] == 60.0 && state.input.net_mode != 1 {
        r.ai[0] = -120.0;
        r.net_update = 1;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let (px, py) = p.center();
        let (cx, cy) = r.center();
        let (ox, oy) = (cx, cy - 10.0);
        let mut vx = px - ox;
        let mut vy = py - oy;
        vx += draw(rng, -100, 101)? as f32;
        vy += draw(rng, -100, 101)? as f32;
        vx *= draw(rng, 70, 131)? as f32 * 0.01;
        vy *= draw(rng, 70, 131)? as f32 * 0.01;
        let (mut nx, mut ny) = xna_normalize(vx, vy);
        if nx.is_nan() || ny.is_nan() {
            nx = 0.0;
            ny = -1.0;
        }
        nx *= 14.0;
        ny *= 14.0;
        let t = r.npc_type;
        let mult = if (381..=392).contains(&t) { 0.8f32 } else { 1.0 };
        let mut c = NpcCommand::new(NPC_CMD_SERVICE);
        c.ints[0] = S_FIRE;
        c.floats[0] = ox;
        c.floats[1] = oy;
        c.floats[2] = nx;
        c.floats[3] = ny;
        c.floats[4] = mult;
        return wait(state, PH_DONE, c);
    }
    done(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(r: NpcRecord) -> (NpcRecord, Vec<NpcCommand>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1300.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(9);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 73, input, record: r, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 8);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn turret(t: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, ai_style: 73, position_x: 1000.0, position_y: 1000.0, width: 30, height: 30, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn warm_up_then_fire() {
        let mut t = turret(387);
        t.ai[1] = 10.0;
        let (r, cs) = run(t);
        assert_eq!(cs.len(), 1);
        assert_eq!(({ cs[0].ints }[0], { r.alpha }, { r.dont_take_damage }), (P_WARMUP, 255, 1));
        let mut t = turret(387);
        t.ai = [59.0, 121.0, 0.0, 0.0];
        let (r, cs) = run(t);
        assert_eq!(cs.iter().map(|c| c.ints[0]).collect::<Vec<_>>(), vec![P_LIGHT, S_FIRE]);
        assert_eq!({ r.ai }[0], -120.0);
        let v = cs[1].floats;
        assert!(((v[2] * v[2] + v[3] * v[3]).sqrt() - 14.0).abs() < 1e-3);
        assert_eq!(v[4], 0.8);
    }

    #[test]
    fn out_of_range_waits() {
        let mut t = turret(381);
        t.position_x = 5000.0;
        let (r, cs) = run(t);
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], -119.0);
    }
}
