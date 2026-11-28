//! NPC AI style 60 (pristine NPC.cs 33699, inline in `AI()`): the Ice Queen (345). Pure flight and attack timers;
//! the only host calls are the projectile spawns.
//!
//! Phases:
//!   0  day flee, or the state arm of ai[0] (0 chase + ice bolt 348, 1 hover + frost wave 349, 2 spin + shards 349);
//!      a shot yields SPAWN_PROJECTILE -> 1 / 2 / 3.
//!   1..3  the tail of each arm after its shot (the ai[1] timer draw).
//!   4  `ai[0] == -1`: pick the next attack; done.
//!
//! No presentation or service ids.

use super::ai_006::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

const PH_START: u16 = 0;
const PH_TAIL0: u16 = 1;
const PH_TAIL1: u16 = 2;
const PH_TAIL2: u16 = 3;
const PH_PICK: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn below(r: &NpcRecord, f: f64) -> bool {
    (r.life as f64) < r.life_max as f64 * f
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            if input.day_time != 0 {
                if r.velocity_x > 0.0 {
                    r.velocity_x += 0.25;
                } else {
                    r.velocity_x -= 0.25;
                }
                r.velocity_y -= 0.1;
                r.rotation = r.velocity_x * 0.05;
                return goto(state, PH_PICK);
            }
            if r.ai[0] == 0.0 {
                return arm0(state, ctx);
            }
            if r.ai[0] == 1.0 {
                return arm1(state, ctx, rng);
            }
            if r.ai[0] == 2.0 {
                return arm2(state, ctx, rng);
            }
            goto(state, PH_PICK)
        }
        PH_TAIL0 => {
            let num957 = state.scratch_f[0];
            if input.net_mode != 1 {
                let r = &mut state.record;
                r.ai[1] += draw_range(rng, 1, 4)? as f32;
                if r.ai[1] > 800.0 && num957 < 600.0 {
                    r.ai[0] = -1.0;
                }
            }
            goto(state, PH_PICK)
        }
        PH_TAIL1 => {
            if input.net_mode != 1 {
                let r = &mut state.record;
                r.ai[1] += draw_range(rng, 1, 4)? as f32;
                if r.ai[1] > 600.0 {
                    r.ai[0] = -1.0;
                }
            }
            goto(state, PH_PICK)
        }
        PH_TAIL2 => {
            if input.net_mode != 1 {
                let r = &mut state.record;
                r.ai[1] += draw_range(rng, 1, 4)? as f32;
                if r.ai[1] > 500.0 {
                    r.ai[0] = -1.0;
                }
            }
            goto(state, PH_PICK)
        }
        PH_PICK => {
            if state.record.ai[0] == -1.0 {
                let mut num979 = draw_max(rng, 3)?;
                let r = &mut state.record;
                target_closest(r, ctx, true)?;
                let pcx = target_player(r, ctx)?.center().0;
                if (r.center().0 - pcx).abs() > 1000.0 {
                    num979 = 0;
                }
                r.ai[0] = num979 as f32;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
            }
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn arm0(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let r = &mut state.record;
    if r.ai[2] == 0.0 {
        target_closest(r, ctx, true)?;
        r.ai[2] = if r.center().0 < target_player(r, ctx)?.center().0 { 1.0 } else { -1.0 };
    }
    target_closest(r, ctx, true)?;
    let p = *target_player(r, ctx)?;
    let (pcx, pcy) = p.center();
    let num956 = 800;
    let cx = r.center().0;
    let num957 = (cx - pcx).abs();
    state.scratch_f[0] = num957;
    if cx < pcx && r.ai[2] < 0.0 && num957 > num956 as f32 {
        r.ai[2] = 0.0;
    }
    if cx > pcx && r.ai[2] > 0.0 && num957 > num956 as f32 {
        r.ai[2] = 0.0;
    }
    let (mut num958, mut num959) = (0.45f32, 7.0f32);
    if below(r, 0.75) {
        (num958, num959) = (0.55, 8.0);
    }
    if below(r, 0.5) {
        (num958, num959) = (0.7, 10.0);
    }
    if below(r, 0.25) {
        (num958, num959) = (0.8, 11.0);
    }
    r.velocity_x += r.ai[2] * num958;
    if r.velocity_x > num959 {
        r.velocity_x = num959;
    }
    if r.velocity_x < -num959 {
        r.velocity_x = -num959;
    }
    let num960 = p.position_y - (r.position_y + r.height as f32);
    if num960 < 150.0 {
        r.velocity_y -= 0.2;
    }
    if num960 > 200.0 {
        r.velocity_y += 0.2;
    }
    r.velocity_y = r.velocity_y.clamp(-8.0, 8.0);
    r.rotation = r.velocity_x * 0.05;
    if (num957 < 500.0 || r.ai[3] < 0.0) && r.position_y < p.position_y {
        r.ai[3] += 1.0;
        let mut num961 = 13;
        if below(r, 0.75) {
            num961 = 12;
        }
        if below(r, 0.5) {
            num961 = 11;
        }
        if below(r, 0.25) {
            num961 = 10;
        }
        num961 += 1;
        if r.ai[3] > num961 as f32 {
            r.ai[3] = -num961 as f32;
        }
        if r.ai[3] == 0.0 && input.net_mode != 1 {
            let (mut vx, vy) = r.center();
            vx += r.velocity_x * 7.0;
            let mut num962 = p.position_x + p.width as f32 * 0.5 - vx;
            let mut num963 = pcy - vy;
            let mut num964 = len(num962, num963);
            let mut num965 = 6.0f32;
            if below(r, 0.75) {
                num965 = 7.0;
            }
            if below(r, 0.5) {
                num965 = 8.0;
            }
            if below(r, 0.25) {
                num965 = 9.0;
            }
            num964 = num965 / num964;
            num962 *= num964;
            num963 *= num964;
            return yield_cmd(state, PH_TAIL0, projectile(vx, vy, num962, num963, 348, 42, 0.0, input.my_player, [0.0; 3]));
        }
    } else if r.ai[3] < 0.0 {
        r.ai[3] += 1.0;
    }
    goto(state, PH_TAIL0)
}

fn arm1(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let r = &mut state.record;
    target_closest(r, ctx, true)?;
    let p = *target_player(r, ctx)?;
    let pcx = p.center().0;
    let (mut num967, mut num968) = (0.15f32, 7.0f32);
    if below(r, 0.75) {
        (num967, num968) = (0.17, 8.0);
    }
    if below(r, 0.5) {
        (num967, num968) = (0.2, 9.0);
    }
    if below(r, 0.25) {
        (num967, num968) = (0.25, 10.0);
    }
    num967 -= 0.05;
    num968 -= 1.0;
    let cx = r.center().0;
    if cx < pcx {
        r.velocity_x += num967;
        if r.velocity_x < 0.0 {
            r.velocity_x *= 0.98;
        }
    }
    if cx > pcx {
        r.velocity_x -= num967;
        if r.velocity_x > 0.0 {
            r.velocity_x *= 0.98;
        }
    }
    if r.velocity_x > num968 || r.velocity_x < -num968 {
        r.velocity_x *= 0.95;
    }
    let num969 = p.position_y - (r.position_y + r.height as f32);
    if num969 < 180.0 {
        r.velocity_y -= 0.1;
    }
    if num969 > 200.0 {
        r.velocity_y += 0.1;
    }
    r.velocity_y = r.velocity_y.clamp(-6.0, 6.0);
    r.rotation = r.velocity_x * 0.01;
    if input.net_mode != 1 {
        r.ai[3] += 1.0;
        let mut num970 = 15;
        if below(r, 0.75) {
            num970 = 14;
        }
        if below(r, 0.5) {
            num970 = 12;
        }
        if below(r, 0.25) {
            num970 = 10;
        }
        if below(r, 0.1) {
            num970 = 8;
        }
        num970 += 3;
        if r.ai[3] >= num970 as f32 {
            r.ai[3] = 0.0;
            let (vx, vy) = (r.center().0, r.position_y + r.height as f32 - 14.0);
            if !solid_tile((vx / 16.0) as i32, (vy / 16.0) as i32)? {
                let mut num971 = r.velocity_y;
                if num971 < 0.0 {
                    num971 = 0.0;
                }
                num971 += 3.0;
                let speed_x = r.velocity_x * 0.25;
                let ai0 = draw_max(rng, 5)? as f32;
                return yield_cmd(state, PH_TAIL1, projectile(vx, vy, speed_x, num971, 349, 37, 0.0, input.my_player, [ai0, 0.0, 0.0]));
            }
        }
    }
    goto(state, PH_TAIL1)
}

fn arm2(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    target_closest(&mut state.record, ctx, true)?;
    let (cx, cy) = state.record.center();
    let (mut vx, mut vy) = (cx, cy - 20.0);
    let mut num973 = draw_range(rng, -1000, 1001)? as f32;
    let mut num974 = draw_range(rng, -1000, 1001)? as f32;
    let r = &mut state.record;
    let mut num975 = len(num973, num974);
    let num976 = 15.0f32;
    r.velocity_x *= 0.95;
    r.velocity_y *= 0.95;
    num975 = num976 / num975;
    num973 *= num975;
    num974 *= num975;
    r.rotation += 0.2;
    vx += num973 * 4.0;
    vy += num974 * 4.0;
    r.ai[3] += 1.0;
    let mut num977 = 7;
    if below(r, 0.75) {
        num977 -= 1;
    }
    if below(r, 0.5) {
        num977 -= 2;
    }
    if below(r, 0.25) {
        num977 -= 3;
    }
    if below(r, 0.1) {
        num977 -= 4;
    }
    if r.ai[3] > num977 as f32 {
        r.ai[3] = 0.0;
        return yield_cmd(state, PH_TAIL2, projectile(vx, vy, num973, num974, 349, 35, 0.0, input.my_player, [0.0; 3]));
    }
    goto(state, PH_TAIL2)
}

#[cfg(test)]
mod tests {
    use super::super::ai_006::kit::test_support::*;
    use super::*;

    fn queen() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 345, ai_style: 60, position_x: 3800.0, position_y: 700.0, width: 100, height: 100, target: 0, life: 1000, life_max: 1000, ..NpcRecord::default() }
    }

    #[test]
    fn chase_arm_fires_an_ice_bolt_and_draws_the_timer() {
        let (ps, ns) = test_tables();
        let mut q = queen();
        q.ai = [0.0, 0.0, 1.0, -1.0];
        let (r, cs) = run(60, q, NpcAiInput::default(), &ps, &ns, 4, ok).unwrap();
        assert_eq!(cs.len(), 1);
        assert_eq!({ cs[0].ints }[0], 348);
        assert!((1.0..4.0).contains(&{ r.ai }[1]));
    }

    #[test]
    fn spin_arm_and_pick() {
        let (ps, ns) = test_tables();
        let mut q = queen();
        q.ai = [2.0, 499.0, 0.0, 7.0];
        let (r, cs) = run(60, q, NpcAiInput::default(), &ps, &ns, 4, ok).unwrap();
        assert_eq!(cs.len(), 1);
        assert_eq!({ cs[0].ints }[0], 349);
        // 499 + Next(1, 4) > 500 ends the arm, then a new one is picked and the counters reset.
        assert_eq!({ r.ai }[1], 0.0);
        assert!((0.0..3.0).contains(&{ r.ai }[0]));
    }
}
