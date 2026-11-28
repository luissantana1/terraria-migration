//! NPC AI style 70 (pristine NPC.cs 35242, inline in `AI()`): the Spore Bat's / Spore Skeleton's spore cloud (type
//! 378 family): drift toward the target with the wind, burst on contact or after 150 ticks.
//!
//! Phases:
//!   0  ask `Main.windSpeedCurrent` (service 7000) -> 1.
//!   1  first-tick aim, homing, wind drift, contact / timer; the burst calls `HitEffect` (service 7001) -> done.
//!
//! Ids: service 7000 float = `Main.windSpeedCurrent`; service 7001 `HitEffect()` (life is already 0; the native side
//! sets `active = false` after it).

use super::ai_006::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_WIND: i32 = npc_family_id(70, 0);
pub const S_HIT_EFFECT: i32 = npc_family_id(70, 1);

const PH_START: u16 = 0;
const PH_MAIN: u16 = 1;
const PH_BURST: u16 = 2;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        PH_START => yield_cmd(state, PH_MAIN, service(S_WIND, &[], &[])),
        PH_MAIN => {
            let wind = answer(host)?.float_value;
            main(state, ctx, rng, wind)
        }
        PH_BURST => {
            state.record.active = 0;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn main(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, wind: f32) -> Result<Option<NpcCommand>, i32> {
    let r = &mut state.record;
    if r.target == 255 {
        target_closest(r, ctx, true)?;
        r.ai[3] = draw_range(rng, 80, 121)? as f32 / 100.0;
        let num1074 = draw_range(rng, 165, 265)? as f32 / 15.0;
        let (pcx, pcy) = target_player(r, ctx)?.center();
        let (cx, cy) = r.center();
        let ox = draw_range(rng, -100, 101)? as f32;
        let oy = draw_range(rng, -100, 101)? as f32;
        let (nx, ny) = normalize(pcx - cx + ox, pcy - cy + oy);
        r.velocity_x = nx * num1074;
        r.velocity_y = ny * num1074;
        r.net_update = 1;
    }
    let (pcx, pcy) = target_player(r, ctx)?.center();
    let (cx, cy) = r.center();
    let (hx, hy) = normalize(pcx - cx, pcy - cy);
    r.velocity_x = fna_div(r.velocity_x * 40.0 + hx * 20.0, 41.0);
    r.velocity_y = fna_div(r.velocity_y * 40.0 + hy * 20.0, 41.0);
    r.scale = r.ai[3];
    r.alpha -= 30;
    if r.alpha < 50 {
        r.alpha = 50;
    }
    r.alpha = 50;
    r.velocity_x = (r.velocity_x * 50.0 + wind * 2.0 + draw_range(rng, -10, 11)? as f32 * 0.1) / 51.0;
    r.velocity_y = (r.velocity_y * 50.0 + -0.25 + draw_range(rng, -10, 11)? as f32 * 0.2) / 51.0;
    if r.velocity_y > 0.0 {
        r.velocity_y -= 0.04;
    }
    if r.ai[0] == 0.0 {
        let num1075 = 40;
        let rx = r.position_x as i32 - (num1075 + r.width / 2);
        let ry = r.position_y as i32 - (num1075 + r.height / 2);
        let rw = r.width + num1075 * 2;
        let rh = r.height + num1075 * 2;
        for p in ctx.players.iter().take(255) {
            if p.active != 0 && p.dead == 0 {
                let (px, py) = (p.position_x as i32, p.position_y as i32);
                if px < rx + rw && rx < px + p.width && py < ry + rh && ry < py + p.height {
                    r.ai[0] = 1.0;
                    r.ai[1] = 4.0;
                    r.net_update = 1;
                    break;
                }
            }
        }
    }
    if r.ai[0] == 0.0 {
        r.ai[1] += 1.0;
        if r.ai[1] >= 150.0 {
            r.ai[0] = 1.0;
            r.ai[1] = 4.0;
        }
    }
    if r.ai[0] == 1.0 {
        r.ai[1] -= 1.0;
        if r.ai[1] <= 0.0 {
            r.life = 0;
            return yield_cmd(state, PH_BURST, service(S_HIT_EFFECT, &[], &[]));
        }
    }
    if r.just_hit != 0 || r.ai[0] == 1.0 {
        r.dont_take_damage = 1;
        let (cx, cy) = r.center();
        r.position_x = cx;
        r.position_y = cy;
        r.width = 100;
        r.height = 100;
        r.position_x -= (r.width / 2) as f32;
        r.position_y -= (r.height / 2) as f32;
        encourage_despawn(r, 3);
    }
    finish(state)
}

#[cfg(test)]
mod tests {
    use super::super::ai_006::kit::test_support::*;
    use super::*;

    fn spore() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 378, ai_style: 70, position_x: 3000.0, position_y: 900.0, width: 16, height: 16, target: 255, life: 1, life_max: 1, alpha: 255, time_left: 750, ..NpcRecord::default() }
    }

    #[test]
    fn first_tick_aims_and_drifts_then_bursts() {
        let (ps, ns) = test_tables();
        let wind = |c: &NpcCommand, _: &mut NpcRecord| NpcHostResult { float_value: if { c.ints }[0] == S_WIND { 0.5 } else { 0.0 }, ..NpcHostResult::default() };
        let (r, cs) = run(70, spore(), NpcAiInput::default(), &ps, &ns, 9, wind).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_WIND)]);
        assert_eq!({ r.target }, 0);
        assert!((0.8..=1.2).contains(&{ r.scale }));
        assert_eq!({ r.alpha }, 50);
        assert!({ r.velocity_x } > 0.0, "toward the player at x 4000");
        let mut s = r;
        s.ai = [1.0, 1.0, 0.0, 1.0];
        let (r, cs) = run(70, s, NpcAiInput::default(), &ps, &ns, 9, wind).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_WIND), (NPC_CMD_SERVICE, S_HIT_EFFECT)]);
        assert_eq!(({ r.life }, { r.active }), (0, 0));
    }
}
