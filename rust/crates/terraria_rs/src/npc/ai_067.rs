//! NPC AI style 67 (pristine NPC.cs 34702, inline in `AI()`): the snails (359 snail, 360 glowing snail, 655 magma
//! snail) that crawl along walls and ceilings and drop off now and then.
//!
//! Phases:
//!   0  start: the shimmer check on the centre tile (native grid; a shimmer tile with liquid > 30 yields service 6700,
//!      which runs `GetShimmered()`, and the AI ends); the type 359 scale (`Next(80, 111)` natively); the light of 360 /
//!      655 (presentation 6700) -> 1, else 1 inline.
//!   1  the crawl / fall state machine (`Next(7200)` natively, slope probes on the native grid); done.
//!   2  after the shimmer service: done.
//!
//! Ids:
//!   presentation 6700  `Lighting.AddLight(i1, i2, f0, f1, f2)`.
//!   service 6700       `GetShimmered()` (private, by reflection).
//! No locals survive a yield.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(67, 0);
pub const S_SHIMMERED: i32 = npc_family_id(67, 0);

const PH_START: u16 = 0;
const PH_CRAWL: u16 = 1;
const PH_SHIMMERED: u16 = 2;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

/// `Main.tile[x, y]` slope bits: (present, topSlope, bottomSlope). Outside the grid pristine throws: an error here.
fn slope_bits(x: i32, y: i32) -> Result<(bool, bool, bool), i32> {
    let (present, _, _, _, slope, _) = crate::tile_grid::projectile_tile_bits(x, y)?;
    Ok((present, slope == 1 || slope == 2, slope == 3 || slope == 4))
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match (state.phase, host) {
        (PH_START, None) => {}
        (PH_CRAWL, Some(_)) => return crawl(state, ctx, rng),
        (PH_SHIMMERED, Some(_)) => return done(state),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let input = state.input;
    if input.net_mode != 1 {
        let (cx, cy) = state.record.center();
        let x = ((cx / 16.0) as i32 as f32).clamp(0.0, input.max_tiles_x as f32) as i32;
        let y = ((cy / 16.0) as i32 as f32).clamp(0.0, input.max_tiles_y as f32) as i32;
        let (present, liquid, liquid_type) = crate::tile_grid::projectile_tile_liquid(x, y)?;
        if present && liquid_type == 3 && liquid > 30 {
            let mut c = NpcCommand::new(NPC_CMD_SERVICE);
            c.ints[0] = S_SHIMMERED;
            return wait(state, PH_SHIMMERED, c);
        }
    }
    let r = &mut state.record;
    if r.npc_type == 359 {
        if r.ai[3] != 0.0 {
            r.scale = r.ai[3];
            let w = (12.0f32 * r.scale) as i32;
            let h = (12.0f32 * r.scale) as i32;
            if w != r.width {
                r.position_x = r.position_x + (r.width / 2) as f32 - w as f32 - 2.0;
                r.width = w;
            }
            if h != r.height {
                r.position_y = r.position_y + r.height as f32 - h as f32;
                r.height = h;
            }
        }
        if r.ai[3] == 0.0 && input.net_mode != 1 {
            r.ai[3] = rng.next_range(80, 111).map_err(|_| NPC_ERR_RNG)? as f32 * 0.01f32;
            r.net_update = 1;
        }
    }
    let light = match r.npc_type {
        360 => Some((0.1f32, 0.2f32, 0.7f32)),
        655 => Some((0.6, 0.3, 0.1)),
        _ => None,
    };
    if let Some((lr, lg, lb)) = light {
        let (cx, cy) = r.center();
        let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
        c.ints[0] = P_LIGHT;
        c.ints[1] = cx as i32 / 16;
        c.ints[2] = cy as i32 / 16;
        c.floats[0] = lr;
        c.floats[1] = lg;
        c.floats[2] = lb;
        return wait(state, PH_CRAWL, c);
    }
    crawl(state, ctx, rng)
}

fn crawl(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let input = state.input;
    let r = &mut state.record;
    let mut num1055 = 0.3f32;
    if r.npc_type == 360 || r.npc_type == 655 {
        num1055 = 0.6;
    }
    if r.ai[0] == 0.0 {
        target_closest(r, ctx, true)?;
        r.direction_y = 1;
        r.ai[0] = 1.0;
        if r.direction > 0 {
            r.sprite_direction = 1;
        }
    }
    let mut flag71 = false;
    if input.net_mode != 1 {
        if r.ai[2] == 0.0 && rng.next_max(7200).map_err(|_| NPC_ERR_RNG)? == 0 {
            r.ai[2] = 2.0;
            r.net_update = 1;
        }
        if r.collide_x == 0 && r.collide_y == 0 {
            r.local_ai[3] += 1.0;
            if r.local_ai[3] > 5.0 {
                r.ai[2] = 2.0;
                r.net_update = 1;
            }
        } else {
            r.local_ai[3] = 0.0;
        }
    }
    if r.ai[2] > 0.0 {
        r.ai[1] = 0.0;
        r.ai[0] = 1.0;
        r.direction_y = 1;
        if r.velocity_y > num1055 {
            r.rotation += r.direction as f32 * 0.1f32;
        } else {
            r.rotation = 0.0;
        }
        r.sprite_direction = r.direction;
        r.velocity_x = num1055 * r.direction as f32;
        r.no_gravity = 0;
        let (cx, _) = r.center();
        let mut x = (cx + (r.width / 2 * -r.direction) as f32) as i32 / 16;
        let mut y = (r.position_y + r.height as f32 + 8.0) as i32 / 16;
        let (present, top, _) = slope_bits(x, y)?;
        if present && !top && r.collide_y != 0 {
            r.ai[2] -= 1.0;
        }
        y = (r.position_y + r.height as f32 - 4.0) as i32 / 16;
        x = (cx + (r.width / 2 * r.direction) as f32) as i32 / 16;
        let (present, _, bottom) = slope_bits(x, y)?;
        if present && bottom {
            r.direction *= -1;
        }
        if r.collide_x != 0 && r.velocity_y == 0.0 {
            flag71 = true;
            r.ai[2] = 0.0;
            r.direction_y = -1;
            r.ai[1] = 1.0;
        }
        if r.velocity_y == 0.0 {
            if r.local_ai[1] == r.position_x {
                r.local_ai[2] += 1.0;
                if r.local_ai[2] > 10.0 {
                    r.direction = 1;
                    r.velocity_x = r.direction as f32 * num1055;
                    r.local_ai[2] = 0.0;
                }
            } else {
                r.local_ai[2] = 0.0;
                r.local_ai[1] = r.position_x;
            }
        }
    }
    if r.ai[2] != 0.0 {
        return done(state);
    }
    r.no_gravity = 1;
    let (cx, cy) = (r.collide_x != 0, r.collide_y != 0);
    if r.ai[1] == 0.0 {
        if cy {
            r.ai[0] = 2.0;
        }
        if !cy && r.ai[0] == 2.0 {
            r.direction = -r.direction;
            r.ai[1] = 1.0;
            r.ai[0] = 1.0;
        }
        if cx {
            r.direction_y = -r.direction_y;
            r.ai[1] = 1.0;
        }
    } else {
        if cx {
            r.ai[0] = 2.0;
        }
        if !cx && r.ai[0] == 2.0 {
            r.direction_y = -r.direction_y;
            r.ai[1] = 0.0;
            r.ai[0] = 1.0;
        }
        if cy {
            r.direction = -r.direction;
            r.ai[1] = 0.0;
        }
    }
    if !flag71 {
        let num1058 = r.rotation;
        if r.direction_y < 0 {
            if r.direction < 0 {
                if cx {
                    r.rotation = 1.57;
                    r.sprite_direction = -1;
                } else if cy {
                    r.rotation = 3.14;
                    r.sprite_direction = 1;
                }
            } else if cy {
                r.rotation = 3.14;
                r.sprite_direction = -1;
            } else if cx {
                r.rotation = 4.71;
                r.sprite_direction = 1;
            }
        } else if r.direction < 0 {
            if cy {
                r.rotation = 0.0;
                r.sprite_direction = -1;
            } else if cx {
                r.rotation = 1.57;
                r.sprite_direction = 1;
            }
        } else if cx {
            r.rotation = 4.71;
            r.sprite_direction = -1;
        } else if cy {
            r.rotation = 0.0;
            r.sprite_direction = 1;
        }
        let num1059 = r.rotation;
        r.rotation = num1058;
        if (r.rotation as f64) > 6.28 {
            r.rotation -= 6.28f32;
        }
        if r.rotation < 0.0 {
            r.rotation += 6.28f32;
        }
        let num1060 = (r.rotation - num1059).abs();
        let num1061 = 0.1f32;
        if r.rotation > num1059 {
            if (num1060 as f64) > 3.14 {
                r.rotation += num1061;
            } else {
                r.rotation -= num1061;
                if r.rotation < num1059 {
                    r.rotation = num1059;
                }
            }
        }
        if r.rotation < num1059 {
            if (num1060 as f64) > 3.14 {
                r.rotation -= num1061;
            } else {
                r.rotation += num1061;
                if r.rotation > num1059 {
                    r.rotation = num1059;
                }
            }
        }
    }
    r.velocity_x = num1055 * r.direction as f32;
    r.velocity_y = num1055 * r.direction_y as f32;
    done(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 900.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn snail(t: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, ai_style: 67, width: 12, height: 12, scale: 1.0, position_x: 600.0, position_y: 300.0, direction: 1, target: 255, old_target: 255, collide_y: 1, ..NpcRecord::default() }
    }

    #[test]
    fn crawling_snail_follows_the_floor() {
        // Client mode skips the tile probes (no native grid in unit tests) and the draws.
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 67, record: snail(360), ..NpcAiState::default() };
        state.input.net_mode = 1;
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(5);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_PRESENTATION, P_LIGHT));
        let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        let r = state.record;
        assert_eq!({ r.target }, 0);
        assert_eq!({ r.ai }[0], 2.0, "collideY on the floor");
        assert_eq!({ r.velocity_x }, 0.6);
        assert_eq!({ r.no_gravity }, 1);
    }

    #[test]
    fn server_snail_without_a_grid_errors_cleanly() {
        let (ps, ns) = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 67, record: snail(359), ..NpcAiState::default() };
        state.input.max_tiles_x = 100;
        state.input.max_tiles_y = 100;
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(5);
        // Either the grid is absent (error -> managed) or it answers; neither panics.
        let _ = advance(&mut state, None, &ctx, &mut rng);
    }
}
