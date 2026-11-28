//! NPC AI style 116, `NPC.AI_116_WaterStriders` (pristine NPC.cs 48096), as a phase machine over the shared pump.
//!
//! Native: the surface-skimming arithmetic and the hop timer with its draws. Host (NpcStyle116.cs): service 11600 for
//! `Collision.GetWaterLine` (bool = found, float = waterLineHeight).

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_WATER_LINE: i32 = npc_family_id(116, 0); // Collision.GetWaterLine(new Point(i1, i2), out float)

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, _ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            let (cx, cy) = state.record.center();
            yield_cmd(state, 1, service(S_WATER_LINE, &[(cx as i32) >> 4, (cy as i32) >> 4], &[]))
        }
        1 => {
            let h = answer(host)?;
            let r = &mut state.record;
            let mut flag = false;
            if h.bool_value != 0 {
                let water_line = h.float_value;
                let num = r.position_y + r.height as f32 - 1.0;
                if r.center().1 > water_line {
                    r.velocity_y -= 0.8;
                    if r.velocity_y < -4.0 {
                        r.velocity_y = -4.0;
                    }
                    if num + r.velocity_y < water_line {
                        r.velocity_y = water_line - num;
                    }
                } else {
                    let cap = water_line - num;
                    r.velocity_y = if r.velocity_y < cap { r.velocity_y } else { cap };
                    flag = true;
                }
            } else if r.wet != 0 {
                r.velocity_y -= 0.3;
            }
            if r.ai[0] as i32 != 0 {
                return finish(state);
            }
            r.ai[1] += 1.0;
            r.velocity_x *= 0.9;
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.6;
            }
            let flag2 = r.wet != 0 || flag;
            let flag3 = flag2 || r.velocity_y == 0.0;
            let mut num2 = next_range(rng, 120, 241)?;
            if !flag2 {
                num2 = next_range(rng, 60, 241)?;
            }
            if !flag3 || !(r.ai[1] >= num2 as f32) {
                return finish(state);
            }
            r.ai[1] = 0.0;
            r.velocity_x = next_float_direction(rng) * 5.0;
            r.net_update = 1;
            if !flag2 {
                if r.velocity_y == 0.0 {
                    r.velocity_y = -2.0;
                }
                r.ai[1] = 60.0;
            }
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn skims_up_to_the_water_line_and_hops() {
        let w = world(0.0, 0.0);
        let mut r = npc(593, 116, 100.0, 200.0, 20, 10);
        r.ai[1] = 500.0;
        let (out, cmds) = run(116, r, &w, 9, |c, _| if { c.ints }[0] == S_WATER_LINE { (0, 210.0, true) } else { (0, 0.0, false) }).unwrap();
        assert_eq!(kinds(&cmds), vec![(NPC_CMD_SERVICE, S_WATER_LINE)]);
        assert_eq!({ out.velocity_y }, 0.0, "held on the surface");
        assert_eq!({ out.ai[1] }, 0.0, "hopped");
        assert_eq!({ out.net_update }, 1);
    }
}
