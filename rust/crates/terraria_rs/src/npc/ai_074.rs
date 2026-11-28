//! NPC AI style 74, the Flying Snake / Martian Drone family (pristine NPC.cs 35579, `aiStyle == 74`: types 388, 418),
//! as a phase machine over the shared pump.
//!
//! Native: targeting, the stalk / wind-up / dash / cool-down modes, the Martian drone's explosion setup and every
//! `Main.rand` draw outside dust. Host (NpcStyle74.cs): presentation 7400..=7403 (dust, light), services 7400..=7402
//! (knockback and damage scaled by difficulty, the explosion death).
//!
//! Locals that survive a yield: scratch_f[0] knockBackResist for mode 0, extra[0] the type 418 dust loop counter.

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_TRAIL_388: i32 = npc_family_id(74, 0); // type 388 trail dust 226 at the rotated tail point
pub const P_FIRE_418: i32 = npc_family_id(74, 1); // type 418 fire dust 6, i1 = half-size of the box
pub const P_SPARK_388: i32 = npc_family_id(74, 2); // type 388 wind-up spark dust 226
pub const P_EXPLODE: i32 = npc_family_id(74, 3); // AddLight + the explosion dust loops (draws in C#)

pub const S_KNOCKBACK: i32 = npc_family_id(74, 0); // float = GetKnockbackMultiplier_ScaledByDifficulty(f0)
pub const S_DAMAGE: i32 = npc_family_id(74, 1); // int = GetAttackDamage_ScaledByDifficulty(f0)
pub const S_DIE: i32 = npc_family_id(74, 2); // SoundID.Item14 at position, life = 0, HitEffect(), active = false

const PI: f32 = std::f32::consts::PI;

const PH_START: u16 = 0;
const PH_TOP: u16 = 1;
const PH_FIRE_LOOP: u16 = 2;
const PH_MODES: u16 = 3;
const PH_TAIL: u16 = 4;
const PH_EXPLODE: u16 = 5;
const PH_EXPLODE_END: u16 = 6;
const PH_END: u16 = 7;

struct Params {
    knockback: f32,
    speed: f32,
    above: f32,
    side: f32,
    max_range: f32,
    min_range: f32,
    inertia: f32,
    windup: f32,
    windup_drag: f32,
    spread: i32,
    dash_speed: f32,
    dash_time: f32,
    dash_reach: f32,
    dash_inertia: f32,
    dash_accel: f32,
    dash_min: f32,
    explodes: bool,
}

fn params(ty: i32) -> Params {
    let mut p = Params {
        knockback: 0.4,
        speed: 10.0,
        above: 200.0,
        side: 0.0,
        max_range: 750.0,
        min_range: 0.0,
        inertia: 30.0,
        windup: 30.0,
        windup_drag: 0.95,
        spread: 50,
        dash_speed: 14.0,
        dash_time: 30.0,
        dash_reach: 100.0,
        dash_inertia: 20.0,
        dash_accel: 0.0,
        dash_min: 7.0,
        explodes: true,
    };
    if ty == 418 {
        p = Params {
            knockback: 0.3,
            speed: 8.0,
            above: 175.0,
            side: 175.0,
            max_range: 600.0,
            min_range: 80.0,
            inertia: 60.0,
            windup: 20.0,
            windup_drag: 0.75,
            spread: 0,
            dash_speed: 9.0,
            dash_time: 30.0,
            dash_reach: 150.0,
            dash_inertia: 60.0,
            dash_accel: 4.0 / 15.0,
            dash_min: 7.0,
            explodes: false,
        };
    }
    p.dash_accel *= p.dash_inertia;
    p
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let p = params(state.record.npc_type);
    match state.phase {
        PH_START => {
            // knockBackResist for mode 0 is a pure query; asked up front (ai[0] does not change before mode 0 reads it).
            if state.record.ai[0] == 0.0 {
                return yield_cmd(state, PH_TOP, service(S_KNOCKBACK, &[], &[p.knockback]));
            }
            state.phase = PH_TOP;
        }
        PH_TOP => {
            if let Some(h) = host.take() {
                state.scratch_f[0] = h.float_value;
            }
            let r = &mut state.record;
            target_closest(r, ctx, false)?;
            r.rotation = to_rotation(r.velocity_x, r.velocity_y);
            if r.rotation < -PI / 2.0 {
                r.rotation += PI;
            }
            if r.rotation > PI / 2.0 {
                r.rotation -= PI;
            }
            let sign = if r.velocity_x > 0.0 { 1 } else if r.velocity_x < 0.0 { -1 } else { 0 };
            if sign != 0 {
                r.sprite_direction = -sign;
            }
            if r.npc_type == 418 {
                r.sprite_direction = sign;
            }
            state.extra[0] = 0;
            if r.npc_type == 388 && r.ai[0] != 3.0 {
                return yield_cmd(state, PH_FIRE_LOOP, presentation(P_TRAIL_388, &[], &[]));
            }
            state.phase = PH_FIRE_LOOP;
        }
        PH_FIRE_LOOP => {
            host.take();
            let r = &state.record;
            if r.npc_type == 418 {
                while state.extra[0] < 2 {
                    state.extra[0] += 1;
                    let num1107 = if r.ai[0] != 2.0 { 1 } else { 2 };
                    let num1108 = if r.ai[0] == 2.0 { 30 } else { 20 };
                    if next_max(rng, 3)? < num1107 {
                        return yield_cmd(state, PH_FIRE_LOOP, presentation(P_FIRE_418, &[num1108], &[]));
                    }
                }
            }
            state.phase = PH_MODES;
        }
        PH_MODES => {
            let kb = state.scratch_f[0];
            let pl = *player(ctx, state.record.target)?;
            let r = &mut state.record;
            let (pcx, pcy) = pl.center();
            if r.ai[0] == 0.0 {
                r.knock_back_resist = kb;
                let (cx, cy) = r.center();
                let (mut v128x, mut v128y) = (pcx - cx, pcy - cy);
                let (mut v129x, mut v129y) = (v128x - 0.0 * p.above, v128y - 1.0 * p.above);
                let side = if v128x < 0.0 { p.side } else { -p.side };
                v129x += 1.0 * side;
                v129y += 0.0 * side;
                let num1112 = len(v128x, v128y);
                (v128x, v128y) = normalize(v128x, v128y);
                v128x *= p.speed;
                v128y *= p.speed;
                (v129x, v129y) = normalize(v129x, v129y);
                v129x *= p.speed;
                v129y *= p.speed;
                let mut flag77 = can_hit_points(cx, cy, 1, 1, pcx, pcy, 1, 1)?;
                if r.ai[3] >= 120.0 {
                    flag77 = true;
                }
                let num1113 = 8.0f32;
                let rot = to_rotation(v128x, v128y);
                flag77 = flag77 && rot > PI / num1113 && rot < PI - PI / num1113;
                let flag78 = num1112 < p.min_range;
                let flag79 = num1112 > p.max_range;
                if flag78 || flag79 || !flag77 {
                    r.velocity_x = (r.velocity_x * (p.inertia - 1.0) + v129x) / p.inertia;
                    r.velocity_y = (r.velocity_y * (p.inertia - 1.0) + v129y) / p.inertia;
                    if !flag77 {
                        if !flag78 && !flag79 {
                            r.ai[3] += 1.0;
                        }
                        if r.ai[3] == 120.0 {
                            r.net_update = 1;
                        }
                    } else {
                        r.ai[3] = 0.0;
                    }
                } else {
                    r.ai[0] = 1.0;
                    r.ai[2] = v128x;
                    r.ai[3] = v128y;
                    r.net_update = 1;
                }
            } else if r.ai[0] == 1.0 {
                r.knock_back_resist = 0.0;
                let mut flag80 = true;
                if r.npc_type == 418 {
                    flag80 = len(r.velocity_x, r.velocity_y) > 2.0;
                    if !flag80 && r.target >= 0 && pl.dead == 0 {
                        let (cx, cy) = r.center();
                        let (nx, ny) = safe_normalize(pcx - cx, pcy - cy, 0.0, 0.0);
                        let (vx, vy) = (nx * 0.1, ny * 0.1);
                        r.velocity_x = lerp(r.velocity_x, vx, 0.25);
                        r.velocity_y = lerp(r.velocity_y, vy, 0.25);
                    }
                }
                if flag80 {
                    r.velocity_x *= p.windup_drag;
                    r.velocity_y *= p.windup_drag;
                }
                r.ai[1] += 1.0;
                if r.ai[1] >= p.windup {
                    r.ai[0] = 2.0;
                    r.ai[1] = 0.0;
                    r.net_update = 1;
                    let a = next_range(rng, -p.spread, p.spread + 1)? as f32;
                    let b = next_range(rng, -p.spread, p.spread + 1)? as f32;
                    let (vx, vy) = normalize(r.ai[2] + a * 0.04, r.ai[3] + b * 0.04);
                    r.velocity_x = vx * p.dash_speed;
                    r.velocity_y = vy * p.dash_speed;
                }
                if r.npc_type == 388 && next_max(rng, 4)? == 0 {
                    return yield_cmd(state, PH_TAIL, presentation(P_SPARK_388, &[], &[]));
                }
            } else if r.ai[0] == 2.0 {
                r.knock_back_resist = 0.0;
                r.ai[1] += 1.0;
                let (cx, cy) = r.center();
                let flag81 = dist(cx, cy, pcx, pcy) > p.dash_reach && cy > pcy;
                if (r.ai[1] >= p.dash_time && flag81) || len(r.velocity_x, r.velocity_y) < p.dash_min {
                    r.ai = [0.0; 4];
                    (r.velocity_x, r.velocity_y) = div2(r.velocity_x, r.velocity_y, 2.0);
                    r.net_update = 1;
                    if r.npc_type == 418 {
                        r.ai[1] = 45.0;
                        r.ai[0] = 4.0;
                    }
                } else {
                    let (mut nx, mut ny) = normalize(pcx - cx, pcy - cy);
                    if nx.is_nan() || ny.is_nan() {
                        (nx, ny) = (r.direction as f32, 0.0);
                    }
                    let speed = len(r.velocity_x, r.velocity_y) + p.dash_accel;
                    let vx = r.velocity_x * (p.dash_inertia - 1.0) + nx * speed;
                    let vy = r.velocity_y * (p.dash_inertia - 1.0) + ny * speed;
                    (r.velocity_x, r.velocity_y) = div2(vx, vy, p.dash_inertia);
                }
                if p.explodes && solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                    r.ai = [3.0, 0.0, 0.0, 0.0];
                    r.net_update = 1;
                }
            } else if r.ai[0] == 4.0 {
                r.ai[1] -= 3.0;
                if r.ai[1] <= 0.0 {
                    r.ai[0] = 0.0;
                    r.ai[1] = 0.0;
                    r.net_update = 1;
                }
                r.velocity_x *= 0.95;
                r.velocity_y *= 0.95;
            }
            state.phase = PH_TAIL;
        }
        PH_TAIL => {
            host.take();
            let pl = *player(ctx, state.record.target)?;
            let r = &mut state.record;
            let (cx, cy) = r.center();
            let (pcx, pcy) = pl.center();
            if p.explodes && r.ai[0] != 3.0 && dist(cx, cy, pcx, pcy) < 64.0 {
                r.ai = [3.0, 0.0, 0.0, 0.0];
                r.net_update = 1;
            }
            if r.ai[0] != 3.0 {
                return finish(state);
            }
            r.position_x = cx;
            r.position_y = cy;
            r.width = 192;
            r.height = 192;
            r.position_x -= (r.width / 2) as f32;
            r.position_y -= (r.height / 2) as f32;
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
            return yield_cmd(state, PH_EXPLODE, service(S_DAMAGE, &[], &[80.0]));
        }
        PH_EXPLODE => {
            let h = answer(host)?;
            state.record.damage = h.int_value;
            state.record.alpha = 255;
            return yield_cmd(state, PH_EXPLODE_END, presentation(P_EXPLODE, &[], &[]));
        }
        PH_EXPLODE_END => {
            host.take();
            state.record.ai[1] += 1.0;
            if state.record.ai[1] >= 3.0 {
                return yield_cmd(state, PH_END, service(S_DIE, &[], &[]));
            }
            return finish(state);
        }
        PH_END => {
            host.take();
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn stalks_then_winds_up_and_dashes() {
        let _g = grid(|_, _| false);
        let w = world(300.0, 400.0);
        let r = npc(388, 74, 280.0, 150.0, 30, 30);
        let (out, cmds) = run(74, r, &w, 2, |c, _| if { c.ints }[0] == S_KNOCKBACK && c.kind == NPC_CMD_SERVICE { (0, 0.4, false) } else { (0, 0.0, false) }).unwrap();
        assert_eq!(kinds(&cmds)[0], (NPC_CMD_SERVICE, S_KNOCKBACK));
        assert_eq!({ out.knock_back_resist }, 0.4);
        assert_eq!({ out.ai[0] }, 1.0, "in range and below: wind up");
        let mut r2 = out;
        r2.ai[1] = 29.0;
        let (out2, _) = run(74, r2, &w, 3, quiet).unwrap();
        assert_eq!({ out2.ai[0] }, 2.0);
        assert!((len(out2.velocity_x, out2.velocity_y) - 14.0).abs() < 1e-3);
    }

    #[test]
    fn explodes_next_to_the_player() {
        let _g = grid(|_, _| false);
        let w = world(300.0, 400.0);
        let mut r = npc(388, 74, 290.0, 400.0, 30, 30);
        r.ai[0] = 2.0;
        r.velocity_x = 10.0;
        let (out, cmds) = run(74, r, &w, 2, |c, _| if { c.ints }[0] == S_DAMAGE && c.kind == NPC_CMD_SERVICE { (77, 0.0, false) } else { (0, 0.0, false) }).unwrap();
        assert!(kinds(&cmds).contains(&(NPC_CMD_PRESENTATION, P_EXPLODE)));
        assert_eq!(({ out.width }, { out.damage }, { out.alpha }), (192, 77, 255));
    }
}
