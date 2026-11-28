//! NPC AI style 91, the Granite Elemental (pristine `NPC.AI()` inline block, NPC.cs 39043): line-of-sight pathing with
//! axis-aligned waypoints, a bounce search and an expert-mode shield. Fully native (no host commands).

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn hit(a: (f32, f32), b: (f32, f32)) -> Result<bool, i32> {
    can_hit_points(a.0, a.1, 1, 1, b.0, b.1, 1, 1)
}

/// `velocity = (velocity * (k - 1) + v) / k`.
fn blend(r: &mut NpcRecord, v: (f32, f32), k: f32) {
    let (x, y) = vdiv(r.velocity_x * (k - 1.0) + v.0, r.velocity_y * (k - 1.0) + v.1, k);
    r.velocity_x = x;
    r.velocity_y = y;
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    if state.phase != 0 {
        return Err(NPC_ERR_BAD_STATE);
    }
    let r = &mut state.record;
    r.no_gravity = 1;
    r.no_tile_collide = 0;
    r.dont_take_damage = 0;
    if r.just_hit != 0 && input.net_mode != 1 && input.expert_mode != 0 && nmax(rng, 6)? == 0 {
        r.net_update = 1;
        r.ai[0] = -1.0;
        r.ai[1] = 0.0;
    }
    if r.ai[0] == -1.0 {
        r.dont_take_damage = 1;
        r.no_gravity = 0;
        r.velocity_x *= 0.98;
        r.ai[1] += 1.0;
        if r.ai[1] >= 120.0 {
            r.ai = [0.0; 4];
        }
    } else if r.ai[0] == 0.0 {
        target_closest(r, ctx, true)?;
        let p = player(ctx, r.target);
        let pc = p.center();
        let c = r.center();
        if hit(c, pc)? {
            r.ai[0] = 1.0;
            return done(state);
        }
        let mut v184 = (pc.0 - c.0, pc.1 - c.1);
        v184.1 -= (p.height / 4) as f32;
        let c37 = (pc.0, c.1);
        let v185 = (c37.0 - c.0, c37.1 - c.1);
        if len(v185.0, v185.1) > 8.0 && hit(c, c37)? {
            r.ai[0] = 3.0;
            r.ai[1] = c37.0;
            r.ai[2] = c37.1;
            let c38 = (c.0, pc.1);
            if len(v185.0, v185.1) > 8.0 && hit(c, c38)? && can_hit_points(c38.0, c38.1, 1, 1, p.position_x, p.position_y, 1, 1)? {
                r.ai[0] = 3.0;
                r.ai[1] = c38.0;
                r.ai[2] = c38.1;
            }
        } else {
            let c37 = (c.0, pc.1);
            if len(c37.0 - c.0, c37.1 - c.1) > 8.0 && hit(c, c37)? {
                r.ai[0] = 3.0;
                r.ai[1] = c37.0;
                r.ai[2] = c37.1;
            }
        }
        if r.ai[0] == 0.0 {
            r.local_ai[0] = 0.0;
            let (nx, ny) = normalize(v184.0, v184.1);
            r.velocity_x += nx * 0.5;
            r.velocity_y += ny * 0.5;
            r.ai[0] = 4.0;
            r.ai[1] = 0.0;
        }
    } else if r.ai[0] == 1.0 {
        let p = player(ctx, r.target);
        let (pc, c) = (p.center(), r.center());
        let v = (pc.0 - c.0, pc.1 - c.1);
        let d = len(v.0, v.1);
        let mut speed = 2.0f32;
        speed += d / 200.0;
        let (nx, ny) = normalize(v.0, v.1);
        blend(r, (nx * speed, ny * speed), 50.0);
        if !hit(r.center(), pc)? {
            r.ai[0] = 0.0;
            r.ai[1] = 0.0;
        }
    } else if r.ai[0] == 2.0 {
        r.no_tile_collide = 1;
        let p = player(ctx, r.target);
        let (pc, c) = (p.center(), r.center());
        let v = (pc.0 - c.0, pc.1 - c.1);
        let d = len(v.0, v.1);
        let (nx, ny) = normalize(v.0, v.1);
        blend(r, (nx * 2.0, ny * 2.0), 4.0);
        if d < 600.0 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
            r.ai[0] = 0.0;
        }
    } else if r.ai[0] == 3.0 {
        let c = r.center();
        let v = (r.ai[1] - c.0, r.ai[2] - c.1);
        let d = len(v.0, v.1);
        let num1348 = 1.0f32;
        let (nx, ny) = normalize(v.0, v.1);
        blend(r, (nx * num1348, ny * num1348), 3.0);
        if r.collide_x != 0 || r.collide_y != 0 {
            r.ai[0] = 4.0;
            r.ai[1] = 0.0;
        }
        let pc = player(ctx, r.target).center();
        if d < num1348 || d > 800.0 || hit(r.center(), pc)? {
            r.ai[0] = 0.0;
        }
    } else if r.ai[0] == 4.0 {
        if r.collide_x != 0 {
            r.velocity_x *= -0.8;
        }
        if r.collide_y != 0 {
            r.velocity_y *= -0.8;
        }
        let p = player(ctx, r.target);
        if r.velocity_x == 0.0 && r.velocity_y == 0.0 {
            let c = r.center();
            let pc = p.center();
            let mut v = (pc.0 - c.0, pc.1 - c.1);
            v.1 -= (p.height / 4) as f32;
            let (nx, ny) = normalize(v.0, v.1);
            r.velocity_x = nx * 0.1;
            r.velocity_y = ny * 0.1;
        }
        let (nx, ny) = normalize(r.velocity_x, r.velocity_y);
        blend(r, (nx * 1.5, ny * 1.5), 20.0);
        r.ai[1] += 1.0;
        if r.ai[1] > 180.0 {
            r.ai[0] = 0.0;
            r.ai[1] = 0.0;
        }
        let pc = p.center();
        if hit(r.center(), pc)? {
            r.ai[0] = 0.0;
        }
        r.local_ai[0] += 1.0;
        if !(r.local_ai[0] >= 5.0) || solid_collision(r.position_x - 10.0, r.position_y - 10.0, r.width + 20, r.height + 20, false, &input)? {
            return done(state);
        }
        r.local_ai[0] = 0.0;
        let c = r.center();
        let c39 = (pc.0, c.1);
        if hit(c, c39)? && hit(c, c39)? && hit(pc, c39)? {
            r.ai[0] = 3.0;
            r.ai[1] = c39.0;
            r.ai[2] = c39.1;
            return done(state);
        }
        let c39 = (c.0, pc.1);
        if hit(c, c39)? && hit(pc, c39)? {
            r.ai[0] = 3.0;
            r.ai[1] = c39.0;
            r.ai[2] = c39.1;
        }
    }
    done(state)
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn sees_the_player_and_chases() {
        let _g = grid(300, 100, |_, y| y >= 90);
        let (ps, ns) = world(1700.0, 1000.0);
        let mut r = npc(91, 483, 1500.0, 1000.0, 20, 32);
        let input = NpcAiInput { max_tiles_x: 300, max_tiles_y: 100, ..NpcAiInput::default() };
        let (r2, cs) = run(91, r, input, &ps, &ns, 1, ok);
        assert!(cs.is_empty());
        assert_eq!({ r2.ai }[0], 1.0, "clear line of sight");
        r.ai[0] = 1.0;
        let (r3, _) = run(91, r, input, &ps, &ns, 1, ok);
        assert!({ r3.velocity_x } > 0.0);
    }
}
