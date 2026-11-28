//! NPC AI style 21 (pristine NPC.cs 24761, the inline `aiStyle == 21` block): the blazing wheel (type 72), which
//! crawls along walls and ceilings.
//!
//! Phases:
//!   0  the whole movement natively, then the light (presentation 2100) -> 1.
//!   1  done.
//!
//! Ids:
//!   presentation 2100  `Lighting.AddLight(i1, i2, 0.9f, 0.3f + (270 - Main.mouseTextColor) / 400f, 0.2f)`.

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(21, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| match state.phase {
        0 => {
            let r = &mut state.record;
            if r.ai[0] == 0.0 {
                target_closest(r, ctx, true)?;
                r.direction_y = 1;
                r.ai[0] = 1.0;
            }
            let num307 = 6;
            if r.ai[1] == 0.0 {
                r.rotation += (r.direction * r.direction_y) as f32 * 0.13;
                if r.collide_y != 0 {
                    r.ai[0] = 2.0;
                }
                if r.collide_y == 0 && r.ai[0] == 2.0 {
                    r.direction = -r.direction;
                    r.ai[1] = 1.0;
                    r.ai[0] = 1.0;
                }
                if r.collide_x != 0 {
                    r.direction_y = -r.direction_y;
                    r.ai[1] = 1.0;
                }
            } else {
                r.rotation -= (r.direction * r.direction_y) as f32 * 0.13;
                if r.collide_x != 0 {
                    r.ai[0] = 2.0;
                }
                if r.collide_x == 0 && r.ai[0] == 2.0 {
                    r.direction_y = -r.direction_y;
                    r.ai[1] = 0.0;
                    r.ai[0] = 1.0;
                }
                if r.collide_y != 0 {
                    r.direction = -r.direction;
                    r.ai[1] = 0.0;
                }
            }
            r.velocity_x = (num307 * r.direction) as f32;
            r.velocity_y = (num307 * r.direction_y) as f32;
            let x = (r.position_x + (r.width / 2) as f32) as i32 / 16;
            let y = (r.position_y + (r.height / 2) as f32) as i32 / 16;
            yield_to(state, 1, pres(P_LIGHT).i(1, x).i(2, y))
        }
        1 => finish(state),
        _ => Err(NPC_ERR_BAD_STATE),
    })
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn wheel_crawls_and_flips_on_walls() {
        let t = world();
        let mut r = npc(21, 72);
        r.target = 0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_LIGHT)]);
        assert_eq!({ out.ai }[0], 1.0);
        assert_eq!(({ out.velocity_x }, { out.velocity_y }), (6.0, 6.0));
        let mut r = out;
        r.collide_x = 1;
        let (out, _) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!({ out.direction_y }, -1);
        assert_eq!({ out.ai }[1], 1.0);
        assert_eq!({ out.velocity_y }, -6.0);
    }
}
