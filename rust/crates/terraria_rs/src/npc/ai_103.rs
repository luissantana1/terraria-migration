//! NPC AI style 103 (pristine NPC.cs 40980, the `aiStyle == 103` block of `AI()`): the sand sharks (542..545). They
//! swim through sand (and water), leap at a target that is on the ground and close, and fall when out of sand.
//!
//! One native pass over the tile grid (`Framing.GetTileSafely` with the sand conversion sets); the host is needed only
//! for the two legacy sounds, which are SOUND commands:
//!   * `SoundEngine.PlaySound(15, Center, 4)` (the swim roar, every `soundDelay`) -> phase 1;
//!   * `SoundEngine.PlaySound(14, Center, 542)` (the leap) -> phase 2.
//! Phases: 0 up to the roar; 1 the swim / leap block up to the leap sound; 2 the leap velocity and the rest; 3 done.
//! Locals across yields: extra[0] flag123 (chase), extra[1] flag124 (sand above), extra[2] the leap pending.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

const PH_START: u16 = 0;
const PH_SWIM: u16 = 1;
const PH_LEAP: u16 = 2;
const PH_DONE: u16 = 3;

/// `TileID.Sets.Conversion.Sand / Sandstone / HardenedSand`.
fn is_sand(t: u16) -> bool {
    let t = t as i32;
    use crate::content_sets::tile::{CONVERSION_HARDENED_SAND, CONVERSION_SAND, CONVERSION_SANDSTONE};
    CONVERSION_SAND.get(t) != 0 || CONVERSION_SANDSTONE.get(t) != 0 || CONVERSION_HARDENED_SAND.get(t) != 0
}

/// `Framing.GetTileSafely(x, y)`: (nactive, type, liquid); an absent or out-of-range tile is a fresh empty tile.
fn tile_safely(x: i32, y: i32) -> Result<(bool, u16, u8), i32> {
    Ok(match crate::tile_grid::projectile_golf_cell(x, y)? {
        Some(c) => (c.nactive, c.tile_type, c.liquid),
        None => (false, 0, 0),
    })
}

fn sandy(x: i32, y: i32) -> Result<bool, i32> {
    let (on, t, _) = tile_safely(x, y)?;
    Ok(on && is_sand(t))
}

fn to_tile(x: f32, y: f32) -> (i32, i32) {
    ((x as i32) >> 4, (y as i32) >> 4)
}

fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn sound(r: &NpcRecord, ty: i32, style: i32) -> NpcCommand {
    let (cx, cy) = r.center();
    let mut c = NpcCommand::new(NPC_CMD_SOUND);
    c.ints[0] = ty;
    c.ints[1] = cx as i32;
    c.ints[2] = cy as i32;
    c.ints[3] = style;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// `targetRect.Center.ToVector2()`.
fn target_point(r: &NpcRecord) -> (f32, f32) {
    ((r.target_rect_x + r.target_rect_width / 2) as f32, (r.target_rect_y + r.target_rect_height / 2) as f32)
}

fn distance(r: &NpcRecord, p: (f32, f32)) -> f32 {
    let (cx, cy) = r.center();
    length(cx - p.0, cy - p.1)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let mut phase = state.phase;
    loop {
        match phase {
            PH_START => {
                let r = &mut state.record;
                if r.direction == 0 {
                    target_closest(r, ctx, true)?;
                }
                let (cx, cy) = r.center();
                let (tx, ty) = to_tile(cx, cy);
                let in_sand = sandy(tx, ty)? || r.wet != 0;
                target_closest(r, ctx, false)?;
                let tp = target_point(r);
                let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                let chase = p.velocity_y > -0.1 && p.dead == 0 && distance(r, tp) > 150.0;
                if r.local_ai[0] == -1.0 && !in_sand {
                    r.local_ai[0] = 20.0;
                }
                if r.local_ai[0] > 0.0 {
                    r.local_ai[0] -= 1.0;
                }
                state.extra[0] = chase as i32;
                state.scratch_f[0] = tp.0;
                state.scratch_f[1] = tp.1;
                if !in_sand {
                    fall(r, ctx, chase)?;
                    phase = PH_DONE;
                    continue;
                }
                if r.sound_delay == 0 {
                    let mut d = distance(r, tp) / 40.0;
                    if d < 10.0 {
                        d = 10.0;
                    }
                    if d > 20.0 {
                        d = 20.0;
                    }
                    r.sound_delay = d as i32;
                    let c = sound(r, 15, 4);
                    return wait(state, PH_SWIM, c);
                }
                phase = PH_SWIM;
            }
            PH_SWIM => {
                let chase = state.extra[0] != 0;
                let remix = state.input.remix_world != 0;
                let r = &mut state.record;
                let (cx, cy) = r.center();
                let (px, py) = to_tile(cx, cy + 24.0);
                let above = sandy(px, py - 2)?;
                state.extra[1] = above as i32;
                r.ai[1] = above as i32 as f32;
                if r.ai[2] < 30.0 {
                    r.ai[2] += 1.0;
                }
                if chase {
                    target_closest(r, ctx, true)?;
                    r.velocity_x += r.direction as f32 * 0.15;
                    r.velocity_y += r.direction_y as f32 * 0.15;
                    r.velocity_x = r.velocity_x.clamp(-5.0, 5.0);
                    r.velocity_y = r.velocity_y.clamp(-3.0, 3.0);
                    let (cx, cy) = r.center();
                    let (nx, ny) = safe_normalize(r.velocity_x, r.velocity_y);
                    let size = length(r.width as f32, r.height as f32);
                    let ahead_x = cx + fna_div(nx * size, 2.0) + r.velocity_x;
                    let ahead_y = cy + fna_div(ny * size, 2.0) + r.velocity_y;
                    let (ax, ay) = to_tile(ahead_x, ahead_y);
                    let (on, t, liquid) = tile_safely(ax, ay)?;
                    let mut solid_ahead = on && is_sand(t);
                    if !solid_ahead && r.wet != 0 {
                        solid_ahead = liquid > 0;
                    }
                    let reach = if remix { 700.0 } else { 400.0 };
                    let sign = if r.velocity_x > 0.0 { 1 } else if r.velocity_x < 0.0 { -1 } else { 0 };
                    let tp = (state.scratch_f[0], state.scratch_f[1]);
                    if !solid_ahead && sign == r.direction && distance(r, tp) < reach && (r.ai[2] >= 30.0 || r.ai[2] < 0.0) {
                        state.extra[2] = 1;
                        if r.local_ai[0] == 0.0 {
                            let c = sound(r, 14, 542);
                            r.local_ai[0] = -1.0;
                            return wait(state, PH_LEAP, c);
                        }
                    }
                    phase = PH_LEAP;
                    continue;
                }
                swim(r, above);
                phase = PH_DONE;
            }
            PH_LEAP => {
                if state.extra[2] != 0 {
                    let r = &mut state.record;
                    r.ai[2] = -30.0;
                    let (tx, ty) = (state.scratch_f[0], state.scratch_f[1]);
                    let (cx, cy) = r.center();
                    let (dx, dy) = xna_normalize(tx - cx, ty + -80.0 - cy);
                    r.velocity_x = dx * 12.0;
                    r.velocity_y = dy * 12.0;
                }
                phase = PH_DONE;
            }
            PH_DONE => {
                let r = &mut state.record;
                r.rotation = (r.velocity_y * r.direction as f32 * 0.1).clamp(-0.2, 0.2);
                state.phase = 99;
                state.waiting = NPC_CMD_DONE;
                return Ok(NpcCommand::new(NPC_CMD_DONE));
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

/// `Vector2.SafeNormalize(Vector2.Zero)`.
fn safe_normalize(x: f32, y: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        return (0.0, 0.0);
    }
    xna_normalize(x, y)
}

/// The cruising branch (in sand, not chasing).
fn swim(r: &mut NpcRecord, above: bool) {
    if r.collide_x != 0 {
        r.velocity_x *= -1.0;
        r.direction *= -1;
        r.net_update = 1;
    }
    if r.collide_y != 0 {
        r.net_update = 1;
        r.velocity_y *= -1.0;
        r.direction_y = if r.velocity_y > 0.0 { 1 } else if r.velocity_y < 0.0 { -1 } else { 0 };
        r.ai[0] = r.direction_y as f32;
    }
    let max = 6.0f32;
    r.velocity_x += r.direction as f32 * 0.1;
    if r.velocity_x < -max || r.velocity_x > max {
        r.velocity_x *= 0.95;
    }
    r.ai[0] = if above { -1.0 } else { 1.0 };
    let (bob, step) = (0.06f32, 0.01f32);
    if r.ai[0] == -1.0 {
        r.velocity_y -= step;
        if r.velocity_y < -bob {
            r.ai[0] = 1.0;
        }
    } else {
        r.velocity_y += step;
        if r.velocity_y > bob {
            r.ai[0] = -1.0;
        }
    }
    if r.velocity_y > 0.4 || r.velocity_y < -0.4 {
        r.velocity_y *= 0.95;
    }
}

/// Out of sand: walk on the ground, fall.
fn fall(r: &mut NpcRecord, ctx: &NpcContext, chase: bool) -> Result<(), i32> {
    if r.velocity_y == 0.0 {
        if chase {
            target_closest(r, ctx, true)?;
        }
        let max = 1.0f32;
        r.velocity_x += r.direction as f32 * 0.1;
        if r.velocity_x < -max || r.velocity_x > max {
            r.velocity_x *= 0.95;
        }
    }
    r.velocity_y += 0.3;
    if r.velocity_y > 10.0 {
        r.velocity_y = 10.0;
    }
    r.ai[0] = 1.0;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(r: NpcRecord) -> (NpcRecord, Vec<NpcCommand>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 700.0, position_y: 400.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 103, input, record: r, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 8);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn shark() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 542, ai_style: 103, position_x: 400.0, position_y: 600.0, width: 100, height: 24, direction: 1, target: 255, old_target: 255, sound_delay: 5, ..NpcRecord::default() }
    }

    fn sand_grid() -> std::sync::MutexGuard<'static, ()> {
        // Sand from row 35 down (y >= 560 px).
        super::super::ai_118::tests::grid_tiles(64, 64, |_, y| crate::tile_grid::TileRecord {
            present: 1,
            tile_type: if y >= 35 { 53 } else { 0 },
            s_header: if y >= 35 { 0x20 } else { 0 },
            ..crate::tile_grid::TileRecord::default()
        })
    }

    #[test]
    fn falls_out_of_sand() {
        let _g = super::super::ai_118::tests::grid(64, 64, |_, _| 0);
        let (r, cs) = run(shark());
        assert!(cs.is_empty());
        assert!(({ r.velocity_y } - 0.3).abs() < 1e-6);
        assert_eq!({ r.ai }[0], 1.0);
    }

    #[test]
    fn swims_and_leaps_at_a_grounded_target() {
        let _g = sand_grid();
        let mut s = shark();
        s.sound_delay = 0;
        s.ai[2] = 30.0;
        s.velocity_x = 4.0;
        let (r, cs) = run(s);
        assert_eq!(cs.iter().map(|c| (c.kind, c.ints[0], c.ints[3])).collect::<Vec<_>>(), vec![(NPC_CMD_SOUND, 15, 4)]);
        assert!({ r.sound_delay } >= 10);
        // Sand ahead too: no leap, just the chase acceleration.
        assert!({ r.velocity_x } > 4.0);
    }
}
