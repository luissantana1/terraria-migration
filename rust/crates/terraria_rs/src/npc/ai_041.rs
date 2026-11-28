//! NPC AI style 41 (pristine NPC.cs 30117, the inline `aiStyle == 41` block): the hoppers -- the derpling (177) and
//! the others, including type 378, which explodes next to the player or in water.
//!
//! Phases:
//!   0  ai[2] countdown and first-tick targeting; type 378's fuse spark (`Next(3)`, presentation 4100) -> 1.
//!   1  type 378 exploding (ai[1] == 5): grow to 160x160, `position += netOffset`, the blast (presentation 4101)
//!      -> 2; otherwise the hop logic -> 4.
//!   2  on the last tick (ai[2] == 1) `life = -1` and presentation 4102 (HitEffect) -> 3, else 3.
//!   3  `active = false` on the last tick, `position -= netOffset`; done.
//!   4  the hop / air control natively; type 378's jump plays SOUND 29/124 -> 5.
//!   5  done.
//!
//! Ids:
//!   presentation 4100  the 378 fuse dust 6 at `Center + (-6 * spriteDirection, -10)` (with the netOffset shift).
//!   presentation 4101  the 378 blast: dust 31/6, gores 61..63, and on ai[2] == 9 `SoundID.Item14` (draws in C#).
//!   presentation 4102  `HitEffect(i1, f0)`.

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_FUSE: i32 = npc_family_id(41, 0);
pub const P_BLAST: i32 = npc_family_id(41, 1);
pub const P_HIT_EFFECT: i32 = npc_family_id(41, 2);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| match state.phase {
        0 => {
            let r = &mut state.record;
            if r.ai[2] > 1.0 {
                r.ai[2] -= 1.0;
            }
            if r.ai[2] == 0.0 {
                r.ai[0] = -100.0;
                r.ai[2] = 1.0;
                target_closest(r, ctx, true)?;
                r.sprite_direction = r.direction;
            }
            if r.npc_type == 378 && r.ai[1] != 5.0 && d_max(rng, 3)? == 0 {
                return yield_to(state, 1, pres(P_FUSE));
            }
            go(state, 1)
        }
        1 => {
            let r = &mut state.record;
            if r.npc_type == 378 && r.ai[1] == 5.0 {
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.position_x += (r.width / 2) as f32;
                r.position_y += (r.height / 2) as f32;
                r.width = 160;
                r.height = 160;
                r.position_x -= (r.width / 2) as f32;
                r.position_y -= (r.height / 2) as f32;
                r.dont_take_damage = 1;
                add_net_offset(r);
                if r.ai[2] > 7.0 {
                    return yield_to(state, 2, pres(P_BLAST));
                }
                return go(state, 2);
            }
            go(state, 4)
        }
        2 => {
            let r = &mut state.record;
            if r.ai[2] == 1.0 {
                r.life = -1;
                return yield_to(state, 3, pres(P_HIT_EFFECT).i(1, 0).f(0, 10.0));
            }
            go(state, 3)
        }
        3 => {
            let r = &mut state.record;
            if r.ai[2] == 1.0 {
                r.active = 0;
            }
            sub_net_offset(r);
            finish(state)
        }
        4 => {
            let sound = hop(&mut state.record, ctx)?;
            if sound {
                let r = &state.record;
                let c = sound_cmd(r);
                return yield_to(state, 5, c);
            }
            finish(state)
        }
        5 => finish(state),
        _ => Err(NPC_ERR_BAD_STATE),
    })
}

fn sound_cmd(r: &NpcRecord) -> NpcCommand {
    sound(29, r.position_x as i32, r.position_y as i32, 124)
}

/// The hop logic after the 378 explosion block; true when type 378 jumped (its sound is played last: nothing after it
/// draws or changes state). The position used for the sound is the one at the jump, which nothing changes after.
fn hop(r: &mut NpcRecord, ctx: &NpcContext) -> Result<bool, i32> {
    let ty = r.npc_type;
    if ty == 378 && r.ai[1] != 5.0 {
        let p = player_at(ctx, r.target)?;
        let (cx, cy) = r.center();
        let (pcx, pcy) = p.center();
        if r.wet != 0 || len(cx - pcx, cy - pcy) < 64.0 {
            r.ai[1] = 5.0;
            r.ai[2] = 10.0;
            r.net_update = 1;
            return Ok(false);
        }
    } else if r.wet != 0 && ty != 177 {
        if r.collide_x != 0 {
            r.direction *= -r.direction;
            r.sprite_direction = r.direction;
        }
        if r.collide_y != 0 {
            target_closest(r, ctx, true)?;
            if r.old_velocity_y < 0.0 {
                r.velocity_y = 5.0;
            } else {
                r.velocity_y -= 2.0;
            }
            r.sprite_direction = r.direction;
        }
        if r.velocity_y > 4.0 {
            r.velocity_y *= 0.95;
        }
        r.velocity_y -= 0.3;
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
    }
    let mut sound = false;
    if r.velocity_y == 0.0 {
        if r.ai[3] == r.position_x {
            r.direction *= -1;
            r.ai[2] = 300.0;
        }
        r.ai[3] = 0.0;
        r.velocity_x *= 0.8;
        if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
            r.velocity_x = 0.0;
        }
        if ty == 177 {
            r.ai[0] += 2.0;
        } else {
            r.ai[0] += 5.0;
        }
        let p = player_at(ctx, r.target)?;
        let vx = r.position_x + r.width as f32 * 0.5;
        let vy = r.position_y + r.height as f32 * 0.5;
        let num650 = p.position_x + p.width as f32 * 0.5 - vx;
        let num651 = p.position_y + p.height as f32 * 0.5 - vy;
        let num652 = len(num650, num651);
        let mut num653 = 400.0 / num652;
        num653 = if ty != 177 { num653 * 10.0 } else { num653 * 5.0 };
        if num653 > 30.0 {
            num653 = 30.0;
        }
        r.ai[0] += (num653 as i32) as f32;
        if r.ai[0] >= 0.0 {
            r.net_update = 1;
            if r.ai[2] == 1.0 {
                target_closest(r, ctx, true)?;
            }
            let near = num652 < 350.0 && num652 > 200.0;
            if ty == 177 {
                if r.ai[1] == 2.0 {
                    r.velocity_y = -11.5;
                    r.velocity_x += 2.0 * r.direction as f32;
                    if near {
                        r.velocity_x += r.direction as f32;
                    }
                    r.ai[0] = -200.0;
                    r.ai[1] = 0.0;
                    r.ai[3] = r.position_x;
                } else {
                    r.velocity_y = -7.5;
                    r.velocity_x += (4 * r.direction) as f32;
                    if near {
                        r.velocity_x += r.direction as f32;
                    }
                    r.ai[0] = -120.0;
                    r.ai[1] += 1.0;
                }
            } else {
                sound = ty == 378;
                if r.ai[1] == 3.0 {
                    r.velocity_y = -9.0;
                    r.velocity_x += (3 * r.direction) as f32;
                    if near {
                        r.velocity_x += r.direction as f32;
                    }
                    r.ai[0] = -200.0;
                    r.ai[1] = 0.0;
                    r.ai[3] = r.position_x;
                } else {
                    r.velocity_y = -5.0;
                    r.velocity_x += (5 * r.direction) as f32;
                    if near {
                        r.velocity_x += r.direction as f32;
                    }
                    r.ai[0] = -120.0;
                    r.ai[1] += 1.0;
                }
            }
        } else if r.ai[0] >= -30.0 {
            r.ai_action = 1;
        }
        r.sprite_direction = r.direction;
    } else {
        if r.target >= 255 {
            return Ok(false);
        }
        let p = player_at(ctx, r.target)?;
        if ty == 177 {
            let mut flag50 = false;
            if r.position_y + (r.height as f32) < p.position_y && r.position_x + r.width as f32 > p.position_x && r.position_x < p.position_x + p.width as f32 {
                flag50 = true;
                r.velocity_x *= 0.92;
                if r.velocity_y < 0.0 {
                    r.velocity_y *= 0.9;
                    r.velocity_y += 0.1;
                }
            }
            if !flag50 && ((r.direction == 1 && r.velocity_x < 4.0) || (r.direction == -1 && r.velocity_x > -4.0)) {
                if (r.direction == -1 && (r.velocity_x as f64) < 0.1) || (r.direction == 1 && (r.velocity_x as f64) > -0.1) {
                    r.velocity_x += 0.2 * r.direction as f32;
                } else {
                    r.velocity_x *= 0.93;
                }
            }
        } else if (r.direction == 1 && r.velocity_x < 3.0) || (r.direction == -1 && r.velocity_x > -3.0) {
            if (r.direction == -1 && (r.velocity_x as f64) < 0.1) || (r.direction == 1 && (r.velocity_x as f64) > -0.1) {
                r.velocity_x += 0.2 * r.direction as f32;
            } else {
                r.velocity_x *= 0.93;
            }
        }
    }
    Ok(sound)
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn derpling_counts_down_and_jumps() {
        let t = world();
        let mut r = npc(41, 177);
        r.ai = [-3.0, 2.0, 1.0, 0.0];
        r.target = 0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(cs.is_empty());
        assert_eq!({ out.velocity_y }, -11.5);
        assert_eq!({ out.ai }[0], -200.0);
        assert_eq!({ out.ai }[3], 1000.0);
    }

    #[test]
    fn jack_explodes_over_ten_ticks() {
        let t = world();
        let mut r = npc(41, 378);
        r.ai = [0.0, 5.0, 10.0, 0.0];
        r.target = 0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_BLAST)]);
        assert_eq!(({ out.width }, { out.ai }[2], { out.dont_take_damage }), (160, 9.0, 1));
        let mut r = out;
        r.ai[2] = 2.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_HIT_EFFECT)]);
        assert_eq!(({ out.active }, { out.life }), (0, -1));
    }
}
