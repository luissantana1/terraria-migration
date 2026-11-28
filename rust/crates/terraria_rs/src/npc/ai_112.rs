//! NPC AI style 112, fairy critters (pristine `NPC.AI_112_FairyCritter`, NPC.cs ~48667), as a phase machine over the
//! shared pump (npc.rs).
//!
//! Native: the whole state machine, targeting (`GetTargetData`), the bird-flight and ground probes (native tile grid),
//! the circle dance and every `Main.rand` draw outside host calls. Host: the treasure search
//! (`GetFairyTreasureCoords`, a private tile scan; the service writes the resulting ai fields), the chime sounds
//! (legacy SOUND commands), the vanish at the end of a dance (`FairyEffects` / SendData), and the per-tick tail (the
//! sparkle dust with its draw, the light and the bestiary achievement check). Each case writes its state first and
//! then yields its one host command, which reads none of it; the shared tail runs after. C# side:
//! csharp/common/PortDiag/NpcStyle112.cs.
//!
//! Locals across yields: extra[0] `flag` (sprite direction set by the case).

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: the tail: the sparkle dust (on even `timeForVisualEffects`), the light, the bestiary achievement.
pub const P_TAIL: i32 = npc_family_id(112, 0);
/// Service: `GetFairyTreasureCoords`; found: `ai[0..2] = coords`, `ai[2] = 3`, `ai[3] = 0`, netUpdate; not found and
/// i1 == 0 (the lure case): `ai[2] = 6`, `ai[3] = 0`, netUpdate.
pub const S_TREASURE: i32 = npc_family_id(112, 0);
/// Service: the vanish after a dance (inactive; FairyEffects in singleplayer, the kill + effect messages on a server).
pub const S_VANISH: i32 = npc_family_id(112, 1);

const PH_TAIL: u16 = 1;
const PH_DONE: u16 = 2;

const PI: f32 = std::f32::consts::PI;
const TAU: f32 = PI * 2.0;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            let (flag, c) = body(state, ctx, rng)?;
            state.extra[0] = flag as i32;
            match c {
                Some(c) => yld(state, PH_TAIL, c),
                None => goto(state, PH_TAIL),
            }
        }
        PH_TAIL => {
            tail(&mut state.record, ctx, state.extra[0] != 0);
            yld(state, PH_DONE, pres(P_TAIL, &[], &[]))
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `NPC.GetTargetData()` (tank pets ignored): (is a player, centre, width, height).
struct Aimed {
    player: bool,
    cx: f32,
    cy: f32,
    w: i32,
    h: i32,
}

fn target_data(r: &NpcRecord, ctx: &NpcContext) -> Aimed {
    if !has_valid_target(r, ctx) {
        return Aimed { player: false, cx: 0.0, cy: 0.0, w: 0, h: 0 };
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        let n = peer(ctx, r.translated_target_index());
        let (cx, cy) = (n.position_x + n.width as f32 / 2.0, n.position_y + n.height as f32 / 2.0);
        return Aimed { player: false, cx, cy, w: n.width, h: n.height };
    }
    let p = player(ctx, r.target);
    let (cx, cy) = (p.position_x + p.width as f32 / 2.0, p.position_y + p.height as f32 / 2.0);
    Aimed { player: true, cx, cy, w: p.width, h: p.height }
}

/// `Utils.CenteredRectangle(Vector2 center, Vector2 size)`.
fn centered_rect(cx: f32, cy: f32, sx: f32, sy: f32) -> (i32, i32, i32, i32) {
    ((cx - sx / 2.0) as i32, (cy - sy / 2.0) as i32, sx as i32, sy as i32)
}

/// `Rectangle.ClosestPointInRect(point)`.
fn closest_point(rect: (i32, i32, i32, i32), p: (f32, f32)) -> (f32, f32) {
    let (mut x, mut y) = p;
    if x < rect.0 as f32 {
        x = rect.0 as f32;
    }
    if x > (rect.0 + rect.2) as f32 {
        x = (rect.0 + rect.2) as f32;
    }
    if y < rect.1 as f32 {
        y = rect.1 as f32;
    }
    if y > (rect.1 + rect.3) as f32 {
        y = (rect.1 + rect.3) as f32;
    }
    (x, y)
}

/// `Entity.DirectionTo(dest)`.
fn direction_to(r: &NpcRecord, dx: f32, dy: f32) -> (f32, f32) {
    let (cx, cy) = r.center();
    normalize(dx - cx, dy - cy)
}

/// `Entity.Distance(dest)`.
fn distance(r: &NpcRecord, dx: f32, dy: f32) -> f32 {
    let (cx, cy) = r.center();
    len(cx - dx, cy - dy)
}

/// `Vector2.ToTileCoordinates`.
fn tile_coords(x: f32, y: f32) -> (i32, i32) {
    ((x as i32) >> 4, (y as i32) >> 4)
}

/// `(tile.nactive() && Main.tileSolid[tile.type]) || tile.liquid > 0`.
fn blocks(x: i32, y: i32) -> Result<bool, i32> {
    let (nactive, _, solid, _, _) = crate::tile_grid::projectile_hook_tile(x, y)?;
    if nactive && solid {
        return Ok(true);
    }
    let (_, liquid, _) = crate::tile_grid::projectile_tile_liquid(x, y)?;
    Ok(liquid > 0)
}

/// `NPC.GetBirdFlightRecommendation`: (goDownwards, goUpwards).
fn bird_flight(r: &NpcRecord, input: &NpcAiInput, down: i32, up: i32, t: (i32, i32)) -> Result<(bool, bool), i32> {
    let x = t.0 + r.direction;
    let (mut go_down, mut go_up) = (true, false);
    let mut i = t.1;
    while i < t.1 + down && in_world(input, x, i) {
        if blocks(x, i)? {
            if i < t.1 + up {
                go_up = true;
            }
            go_down = false;
            break;
        }
        i += 1;
    }
    Ok((go_down, go_up))
}

fn in_world(input: &NpcAiInput, x: i32, y: i32) -> bool {
    !(x < 0 || x >= input.max_tiles_x || y < 0 || y >= input.max_tiles_y)
}

/// `NPC.GetFairyCircleOffset`.
fn circle_offset(r: &NpcRecord, elapsed: f32, rotation: f32, height: f32) -> (f32, f32) {
    let (ux, uy) = rot_vec(TAU * elapsed + PI / 2.0);
    let (x, y) = ((ux + 0.0) * (6 * -r.direction) as f32, (uy + -1.0) * height);
    rotated_by(x, y, rotation as f64)
}

fn turn_back(r: &mut NpcRecord, toward_x: f32) {
    let (cx, _) = r.center();
    r.ai[2] = 1.0;
    r.direction = if !(toward_x > cx) { 1 } else { -1 };
    if r.velocity_x * (r.direction as f32) < 0.0 {
        r.velocity_x = (r.direction * 2) as f32;
    }
    r.ai[3] = 0.0;
    r.net_update = 1;
}

fn drift_home(r: &mut NpcRecord, vx: f32, vy: f32) {
    if len(vx, vy) > 20.0 {
        let (sx, sy) = (if vx > 0.0 { 1.0f32 } else { -1.0 }, if vy > 0.0 { 1.0f32 } else { -1.0 });
        r.velocity_x += sx * 0.04;
        r.velocity_y += sy * 0.04;
        if r.velocity_y.abs() > 2.0 {
            r.velocity_y *= 0.95;
        }
    }
}

fn face_player(r: &mut NpcRecord, ctx: &NpcContext) {
    let (pcx, _) = player(ctx, r.target).center();
    let (cx, _) = r.center();
    r.sprite_direction = if pcx > cx { -1 } else { 1 };
}

fn chime(r: &NpcRecord) -> NpcCommand {
    sound(27, r.position_x as i32, r.position_y as i32, 1)
}

/// The head and the switch: (flag, the case's host command).
fn body(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<(bool, Option<NpcCommand>), i32> {
    let input = state.input;
    let client = input.net_mode == 1;
    let r = &mut state.record;
    let mut flag = false;
    r.lava_immune = 1;
    if !client && r.ai[2] > 1.0 {
        r.local_ai[1] += 1.0;
        if r.local_ai[1] >= 18000.0 {
            r.ai[2] = 7.0;
            let (pcx, _) = player(ctx, r.target).center();
            let (cx, _) = r.center();
            r.direction = if pcx < cx { 1 } else { -1 };
            r.net_update = 1;
        }
    }
    let mut cmd = None;
    match r.ai[2] as i32 {
        0 => {
            r.lava_immune = 0;
            r.no_tile_collide = 0;
            if r.ai[0] == 0.0 && r.ai[1] == 0.0 {
                let (cx, cy) = r.center();
                r.ai[0] = cx;
                r.ai[1] = cy;
            }
            if r.local_ai[0] == 0.0 {
                r.local_ai[0] = 1.0;
                let a = lerp(2.0, 4.0, next_float(rng)) * (next_max(rng, 2)? * 2 - 1) as f32;
                let b = lerp(1.0, 2.0, next_float(rng)) * (next_max(rng, 2)? * 2 - 1) as f32;
                r.velocity_x = a * 0.7;
                r.velocity_y = b * 0.7;
                r.net_update = 1;
            }
            let (cx, cy) = r.center();
            drift_home(r, r.ai[0] - cx, r.ai[1] - cy);
            target_closest(r, ctx, true)?;
            let p = player(ctx, r.target);
            let (pcx, pcy) = p.center();
            let (cx, cy) = r.center();
            if p.dead == 0 && len(pcx - cx, pcy - cy) < 250.0 {
                turn_back(r, pcx);
            }
        }
        1 => {
            r.lava_immune = 0;
            r.no_tile_collide = 0;
            if r.collide_x != 0 {
                r.direction *= -1;
                r.velocity_x = (r.direction * 2) as f32;
            }
            if r.collide_y != 0 {
                r.velocity_y = if r.old_velocity_y > 0.0 { 1.0 } else { -1.0 };
            }
            let cap = 4.5f32;
            let dir = r.direction as f32;
            let sign_vx = if r.velocity_x > 0.0 {
                1
            } else if r.velocity_x < 0.0 {
                -1
            } else {
                0
            };
            if sign_vx != r.direction || r.velocity_x.abs() < cap {
                r.velocity_x += dir * 0.04;
                if r.velocity_x * dir < 0.0 {
                    if r.velocity_x.abs() > cap {
                        r.velocity_x += dir * 0.4;
                    } else {
                        r.velocity_x += dir * 0.2;
                    }
                } else if r.velocity_x.abs() > cap {
                    r.velocity_x = dir * cap;
                }
            }
            let mut x0 = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32;
            let span = 20;
            if r.direction < 0 {
                x0 -= span;
            }
            let y0 = ((r.position_y + r.height as f32) / 16.0) as i32;
            let (mut open, mut close) = (true, false);
            let depth = 8;
            for i in x0..=x0 + span {
                for j in y0..y0 + depth {
                    if blocks(i, j)? {
                        if j < y0 + 5 {
                            close = true;
                        }
                        open = false;
                        break;
                    }
                }
            }
            if open {
                r.velocity_y += 0.05;
            } else {
                r.velocity_y -= 0.2;
            }
            if close {
                r.velocity_y -= 0.3;
            }
            if r.velocity_y > 3.0 {
                r.velocity_y = 3.0;
            }
            if r.velocity_y < -5.0 {
                r.velocity_y = -5.0;
            }
        }
        2 => {
            r.no_tile_collide = 1;
            let t = target_data(r, ctx);
            let dead = t.player && player(ctx, r.target).dead != 0;
            if dead {
                turn_back(r, t.cx);
            } else {
                let rect = centered_rect(t.cx, t.cy, (t.w + 60) as f32, (t.h / 2) as f32);
                if !client && intersects(hitbox(r), rect) {
                    cmd = Some(svc(S_TREASURE, &[0], &[]));
                } else {
                    let (dx, dy) = closest_point(rect, r.center());
                    let (mut vx, mut vy) = direction_to(r, dx, dy);
                    vx *= 2.0;
                    vy *= 2.0;
                    let d = distance(r, dx, dy);
                    if d > 150.0 {
                        vx *= 2.0;
                        vy *= 2.0;
                    } else if d > 80.0 {
                        vx *= 1.5;
                        vy *= 1.5;
                    }
                    r.velocity_x = lerp(r.velocity_x, vx, 0.07);
                    r.velocity_y = lerp(r.velocity_y, vy, 0.07);
                    let (cx, cy) = r.center();
                    let point = tile_coords(cx, cy);
                    if r.ai[3] < 300.0 {
                        let (down, up) = bird_flight(r, &input, 6, 3, point)?;
                        if down {
                            r.velocity_y += 0.05;
                        }
                        if up {
                            r.velocity_y -= 0.02;
                        }
                        if r.velocity_y > 2.0 {
                            r.velocity_y = 2.0;
                        }
                        if r.velocity_y < -4.0 {
                            r.velocity_y = -4.0;
                        }
                    }
                    if in_world(&input, point.0, point.1) {
                        if crate::tile_grid::projectile_worldgen_solid_tile(point.0, point.1)? {
                            r.ai[3] = (r.ai[3] + 2.0).min(400.0);
                        } else {
                            r.ai[3] = (r.ai[3] - 1.0).max(0.0);
                        }
                    }
                }
            }
        }
        3 => {
            r.no_tile_collide = 1;
            if r.ai[3] == 15.0 {
                cmd = Some(chime(r));
            }
            if r.ai[3] <= 15.0 {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
            } else {
                face_player(r, ctx);
                flag = true;
                let mut rot = 0.0f32;
                let t = r.ai[3] - 15.0;
                let mut height = 22.0f32;
                if t <= 65.0 {
                    rot = PI / 8.0;
                    height = 14.0;
                } else if t <= 130.0 {
                    rot = -PI / 8.0;
                    height = 18.0;
                }
                rot *= r.direction as f32;
                let a = circle_offset(r, t / 65.0, rot, height);
                let b = circle_offset(r, t / 65.0 + 1.0 / 65.0, rot, height);
                r.velocity_x = b.0 - a.0;
                r.velocity_y = b.1 - a.1;
            }
            r.ai[3] += 1.0;
            if r.ai[3] >= 210.0 {
                r.ai[2] = 4.0;
                target_closest(r, ctx, true)?;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
        }
        6 => {
            r.no_tile_collide = 1;
            let (pcx, pcy) = player(ctx, r.target).center();
            let (cx, cy) = r.center();
            let (vx, vy) = (pcx - cx, pcy - cy);
            if len(vx, vy) > 100.0 {
                r.ai[2] = 2.0;
                target_closest(r, ctx, true)?;
                r.ai[3] = 0.0;
                r.net_update = 1;
            } else {
                if !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                    r.no_tile_collide = 0;
                    if r.collide_x != 0 {
                        r.velocity_x *= -1.0;
                    }
                    if r.collide_y != 0 {
                        r.velocity_y *= -1.0;
                    }
                }
                drift_home(r, vx, vy);
                if !client {
                    cmd = Some(svc(S_TREASURE, &[1], &[]));
                }
            }
        }
        4 => {
            r.no_tile_collide = 1;
            let t = target_data(r, ctx);
            let dead = t.player && player(ctx, r.target).dead != 0;
            if dead {
                turn_back(r, t.cx);
            } else {
                let r2 = centered_rect(r.ai[0] * 16.0 + 8.0, r.ai[1] * 16.0 + 8.0, 1.0 * 5.0, 1.0 * 5.0);
                if intersects(hitbox(r), r2) {
                    r.ai[2] = 5.0;
                    r.ai[3] = 0.0;
                    r.net_update = 1;
                } else {
                    let d9 = distance(r, t.cx, t.cy);
                    let leash = 300.0f32;
                    if d9 > leash {
                        if d9 < leash + 100.0 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                            r.no_tile_collide = 0;
                            if r.collide_x != 0 {
                                r.velocity_x *= -1.0;
                            }
                            if r.collide_y != 0 {
                                r.velocity_y *= -1.0;
                            }
                        }
                        flag = true;
                        face_player(r, ctx);
                        let (cx, cy) = r.center();
                        let (fx, fy) = normalize(cx - t.cx, cy - t.cy);
                        if d9 > leash + 60.0 {
                            r.velocity_x += fx * -0.1;
                            r.velocity_y += fy * -0.1;
                            if next_max(rng, 30)? == 0 {
                                cmd = Some(chime(r));
                            }
                        } else if d9 < leash + 30.0 {
                            let (dx, dy) = closest_point(r2, r.center());
                            let (tx, ty) = direction_to(r, dx, dy);
                            r.velocity_x += tx * 0.1;
                            r.velocity_y += ty * 0.1;
                        }
                        let v = len(r.velocity_x, r.velocity_y);
                        if v > 1.0 {
                            let k = 1.0 / v;
                            r.velocity_x *= k;
                            r.velocity_y *= k;
                        }
                    } else {
                        let (dx, dy) = closest_point(r2, r.center());
                        let (mut vx, mut vy) = direction_to(r, dx, dy);
                        let d11 = distance(r, dx, dy);
                        if d11 > 150.0 {
                            vx *= 3.0;
                            vy *= 3.0;
                        } else if d11 > 80.0 {
                            vx *= 2.0;
                            vy *= 2.0;
                        }
                        let (cx, cy) = r.center();
                        let point = tile_coords(cx, cy);
                        r.velocity_x = lerp(r.velocity_x, vx, 0.07);
                        r.velocity_y = lerp(r.velocity_y, vy, 0.07);
                        if r.ai[3] < 300.0 {
                            let (down, up) = bird_flight(r, &input, 4, 2, point)?;
                            if down {
                                r.velocity_y += 0.05;
                            }
                            if up {
                                r.velocity_y -= 0.05;
                            }
                            if r.velocity_y > 1.0 {
                                r.velocity_y = 1.0;
                            }
                            if r.velocity_y < -1.0 {
                                r.velocity_y = -1.0;
                            }
                        }
                        if crate::tile_grid::projectile_worldgen_solid_tile(point.0, point.1)? {
                            r.ai[3] = (r.ai[3] + 2.0).min(400.0);
                        } else {
                            r.ai[3] = (r.ai[3] - 1.0).max(0.0);
                        }
                    }
                }
            }
        }
        5 => {
            r.local_ai[1] = 0.0;
            r.no_tile_collide = 1;
            // Pristine computes an unused ore-finder check of the treasure tile here.
            if r.ai[3] == 15.0 {
                cmd = Some(chime(r));
            }
            if r.ai[3] <= 15.0 {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
            } else {
                flag = true;
                let t = r.ai[3] - 15.0;
                let n5 = (t / 50.0) as i32;
                let mut rot = (((n5 as f32 * 1.0) as f64).cos() as f32) * TAU / 16.0;
                let height = (((n5 as f32 * 2.0) as f64).cos() as f32) * 10.0 + 8.0;
                rot *= r.direction as f32;
                let a = circle_offset(r, t / 50.0, rot, height);
                let b = circle_offset(r, t / 50.0 + 0.02, rot, height);
                r.velocity_x = b.0 - a.0;
                r.velocity_y = b.1 - a.1;
                face_player(r, ctx);
            }
            r.ai[3] += 1.0;
            if !client && r.ai[3] > 200.0 {
                cmd = Some(svc(S_VANISH, &[], &[]));
            }
        }
        7 => {
            r.no_tile_collide = 1;
            r.velocity_x += 0.05 * r.direction as f32;
            r.velocity_x = clamp(r.velocity_x, -10.0, 10.0);
            r.velocity_y -= 0.025;
            r.velocity_y = clamp(r.velocity_y, -5.0, 5.0);
            encourage_despawn(r, 10);
        }
        _ => {}
    }
    Ok((flag, cmd))
}

fn tail(r: &mut NpcRecord, ctx: &NpcContext, flag: bool) {
    let shielded = (r.ai[2] > 1.0) as u8;
    r.dont_take_damage = shielded;
    r.dont_take_damage_from_hostiles = shielded;
    let me = r.who_am_i;
    for k in 0..NPC_SLOTS.min(ctx.npcs.len()) {
        let n = &ctx.npcs[k];
        if k as i32 != me && n.active != 0 && n.ai_style == 112 && (r.position_x - n.position_x).abs() + (r.position_y - n.position_y).abs() < r.width as f32 * 1.5 {
            if r.position_y < n.position_y {
                r.velocity_y -= 0.05;
            } else {
                r.velocity_y += 0.05;
            }
        }
    }
    if !flag {
        r.direction = if r.velocity_x >= 0.0 { 1 } else { -1 };
        r.sprite_direction = -r.direction;
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    #[test]
    fn idle_fairy_starts_wandering_and_notices_the_player() {
        let (ps, ns) = kit_tables();
        let r = record(112, 583);
        let (r, cs) = run(112, r, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_TAIL)]);
        assert_eq!({ r.local_ai }[0], 1.0);
        // The player is ~150 px away: the fairy flees (case 1).
        assert_eq!({ r.ai }[2], 1.0);
        assert_eq!({ r.direction }, { -r.sprite_direction });
    }

    #[test]
    fn dancing_fairy_vanishes_after_200() {
        let (ps, ns) = kit_tables();
        let mut r = record(112, 584);
        r.ai = [60.0, 60.0, 5.0, 200.0];
        let (r, cs) = run(112, r, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_VANISH), (NPC_CMD_PRESENTATION, P_TAIL)]);
        assert_eq!({ r.dont_take_damage }, 1);
    }

    #[test]
    fn circle_offset_starts_at_rest() {
        let r = record(112, 583);
        let (x, y) = circle_offset(&r, 0.0, 0.0, 22.0);
        assert!(x.abs() < 1e-5 && y.abs() < 1e-5);
    }
}
