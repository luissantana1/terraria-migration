//! NPC AI style 18: jellyfish and sharks (pristine NPC.cs, the `aiStyle == 18` block of `AI()`, line 24292): 63/64/103
//! jellyfish, 221 shark, 242 blood jelly (expert sting phase), the generic swimmer drift.
//!
//! Phases:
//!   0  `flag26` (wet && ai[1] == 1), the expert jellyfish sting timer; asks `Main.player[target].wet && !dead`
//!      (service 1800) -> 1.
//!   1  the sting timer body (CanHit + distance 150 natively) -> 2.
//!   2  the jellyfish glow (presentation 1800) -> 3.
//!   3  `direction == 0` TargetClosest; flag26 returns; the wet swim: slope bounce, collide flips, TargetClosest(false)
//!      and the target's wet check (service 1800) -> 4; dry: tumble and fall, done.
//!   4  `flag27` charge, or the drift with the liquid probes above/below; done.
//!
//! Ids (style 18 block):
//!   presentation 1800  `Lighting.AddLight(i1, i2, f0, f1, f2)`.
//!   service 1800  `Main.player[i1]`: `wet && !dead` -> bool_value (players carry no wet flag in the context table).
//!
//! Locals across yields: extra[0] flag26, extra[1] the wet answer.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(18, 0);
pub const S_PLAYER_WET: i32 = npc_family_id(18, 0);

const PH_START: u16 = 0;
const PH_EXPERT: u16 = 1;
const PH_LIGHT: u16 = 2;
const PH_BODY: u16 = 3;
const PH_SWIM: u16 = 4;
const PH_DONE: u16 = 99;

fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

fn yield_cmd(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

fn service(id: i32, i1: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    c
}

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Main.tile[x, y]` as (active, slope, liquid); a null or out-of-grid cell reads as an empty tile.
fn cell(x: i32, y: i32) -> Result<(bool, u8, u8), i32> {
    Ok(match crate::tile_grid::projectile_golf_cell(x, y)? {
        Some(c) => (c.active, c.slope, c.liquid),
        None => (false, 0, 0),
    })
}

fn top_slope(slope: u8) -> bool {
    slope == 1 || slope == 2
}
fn left_slope(slope: u8) -> bool {
    slope == 1 || slope == 3
}

fn can_hit_target(r: &NpcRecord, ctx: &NpcContext) -> Result<bool, i32> {
    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    can_hit_player(r, p)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = rng;
    let mut host = host.copied();
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    loop {
        if let Some(c) = step(state, &mut host, ctx)? {
            return Ok(c);
        }
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            let flag26 = r.wet != 0 && r.ai[1] == 1.0;
            if !flag26 {
                r.dont_take_damage = 0;
            }
            state.extra[0] = flag26 as i32;
            state.extra[1] = 0;
            if input.expert_mode != 0 && matches!(r.npc_type, 63 | 64 | 103 | 242) {
                if r.wet != 0 {
                    if r.target >= 0 {
                        let t = r.target;
                        return yield_cmd(state, PH_EXPERT, service(S_PLAYER_WET, t));
                    }
                    state.phase = PH_EXPERT;
                    expert_body(state, ctx)?;
                } else {
                    r.ai[1] = 0.0;
                    r.ai[2] = 0.0;
                }
            }
            state.phase = PH_LIGHT;
        }
        PH_EXPERT => {
            let h = answer(host)?;
            state.extra[1] = (h.bool_value != 0) as i32;
            expert_body(state, ctx)?;
            state.phase = PH_LIGHT;
        }
        PH_LIGHT => {
            let r = &state.record;
            let mut num276 = 1.0f32;
            if state.extra[0] != 0 {
                num276 += 0.5;
            }
            let rgb = match r.npc_type {
                63 => Some((0.05f32, 0.15f32, 0.4f32)),
                103 => Some((0.05, 0.45, 0.1)),
                221 | 242 => None,
                _ => Some((0.35, 0.05, 0.2)),
            };
            if let Some((cr, cg, cb)) = rgb {
                let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                c.ints[0] = P_LIGHT;
                c.ints[1] = (r.position_x + (r.height / 2) as f32) as i32 / 16;
                c.ints[2] = (r.position_y + (r.height / 2) as f32) as i32 / 16;
                c.floats[0] = cr * num276;
                c.floats[1] = cg * num276;
                c.floats[2] = cb * num276;
                return yield_cmd(state, PH_BODY, c);
            }
            state.phase = PH_BODY;
        }
        PH_BODY => {
            if state.record.direction == 0 {
                target_closest(&mut state.record, ctx, true)?;
            }
            if state.extra[0] != 0 {
                return finish(state);
            }
            let r = &mut state.record;
            if r.wet == 0 {
                r.rotation += r.velocity_x * 0.1;
                if r.velocity_y == 0.0 {
                    r.velocity_x *= 0.98;
                    if (r.velocity_x as f64) > -0.01 && (r.velocity_x as f64) < 0.01 {
                        r.velocity_x = 0.0;
                    }
                }
                r.velocity_y += 0.2;
                if r.velocity_y > 10.0 {
                    r.velocity_y = 10.0;
                }
                r.ai[0] = 1.0;
                return finish(state);
            }
            let (cx, _) = r.center();
            let x = cx as i32 / 16;
            let y = (r.position_y + r.height as f32) as i32 / 16;
            let (_, s0, _) = cell(x, y)?;
            let bounce = if top_slope(s0) {
                Some(left_slope(s0))
            } else {
                let (_, s1, _) = cell(x, y + 1)?;
                if top_slope(s1) {
                    Some(left_slope(s1))
                } else {
                    None
                }
            };
            match bounce {
                Some(true) => {
                    r.direction = -1;
                    r.velocity_x = r.velocity_x.abs() * -1.0;
                }
                Some(false) => {
                    r.direction = 1;
                    r.velocity_x = r.velocity_x.abs();
                }
                None => {}
            }
            if r.collide_x != 0 {
                r.velocity_x *= -1.0;
                r.direction *= -1;
            }
            if r.collide_y != 0 {
                if r.velocity_y > 0.0 {
                    r.velocity_y = r.velocity_y.abs() * -1.0;
                    r.direction_y = -1;
                    r.ai[0] = -1.0;
                } else if r.velocity_y < 0.0 {
                    r.velocity_y = r.velocity_y.abs();
                    r.direction_y = 1;
                    r.ai[0] = 1.0;
                }
            }
            if r.friendly == 0 {
                target_closest(r, ctx, false)?;
                let t = r.target;
                return yield_cmd(state, PH_SWIM, service(S_PLAYER_WET, t));
            }
            state.extra[1] = 0;
            swim(state, ctx)?;
            return finish(state);
        }
        PH_SWIM => {
            let h = answer(host)?;
            state.extra[1] = (h.bool_value != 0 && can_hit_target(&state.record, ctx)?) as i32;
            swim(state, ctx)?;
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

/// The `wet` arm of the expert sting timer; extra[1] = the target's `wet && !dead` answer.
fn expert_body(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let flag26 = state.extra[0] != 0;
    let r = &mut state.record;
    if state.extra[1] != 0 && can_hit_target(r, ctx)? {
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let (px, py) = p.center();
        let (cx, cy) = r.center();
        if len(px - cx, py - cy) < 150.0 {
            if r.ai[1] == 0.0 {
                r.ai[2] += 2.0;
            } else {
                r.ai[2] -= 0.25;
            }
        }
    }
    if flag26 {
        r.dont_take_damage = 1;
        r.ai[2] += 1.0;
        if r.ai[2] >= 120.0 {
            r.ai[1] = 0.0;
        }
    } else {
        r.ai[2] += 1.0;
        if r.ai[2] >= 420.0 {
            r.ai[1] = 1.0;
            r.ai[2] = 0.0;
        }
    }
    Ok(())
}

/// After `flag27` (extra[1]) is known: the charge or the drift.
fn swim(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let flag27 = state.extra[1] != 0;
    let r = &mut state.record;
    if flag27 {
        r.local_ai[2] = 1.0;
        r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32 + 1.57;
        r.velocity_x *= 0.98;
        r.velocity_y *= 0.98;
        let mut num279 = 0.2f32;
        match r.npc_type {
            103 => {
                r.velocity_x *= 0.98;
                r.velocity_y *= 0.98;
                num279 = 0.6;
            }
            221 => {
                r.velocity_x *= 0.99;
                r.velocity_y *= 0.99;
                num279 = 1.0;
            }
            242 => {
                r.velocity_x *= 0.995;
                r.velocity_y *= 0.995;
                num279 = 3.0;
            }
            _ => {}
        }
        if r.velocity_x > -num279 && r.velocity_x < num279 && r.velocity_y > -num279 && r.velocity_y < num279 {
            if r.npc_type == 221 {
                r.local_ai[0] = 1.0;
            }
            target_closest(r, ctx, true)?;
            let num280 = if r.npc_type == 103 { 9.0f32 } else { 7.0 };
            let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let vx = r.position_x + r.width as f32 * 0.5;
            let vy = r.position_y + r.height as f32 * 0.5;
            let mut dx = p.position_x + (p.width / 2) as f32 - vx;
            let mut dy = p.position_y + (p.height / 2) as f32 - vy;
            let d = num280 / len(dx, dy);
            dx *= d;
            dy *= d;
            r.velocity_x = dx;
            r.velocity_y = dy;
        }
        return Ok(());
    }
    r.local_ai[2] = 0.0;
    r.velocity_x += r.direction as f32 * 0.02;
    r.rotation = r.velocity_x * 0.4;
    if r.velocity_x < -1.0 || r.velocity_x > 1.0 {
        r.velocity_x *= 0.95;
    }
    if r.ai[0] == -1.0 {
        r.velocity_y -= 0.01;
        if r.velocity_y < -1.0 {
            r.ai[0] = 1.0;
        }
    } else {
        r.velocity_y += 0.01;
        if r.velocity_y > 1.0 {
            r.ai[0] = -1.0;
        }
    }
    let x = (r.position_x + (r.width / 2) as f32) as i32 / 16;
    let y = (r.position_y + (r.height / 2) as f32) as i32 / 16;
    let (_, _, above) = cell(x, y - 1)?;
    if above > 128 {
        if cell(x, y + 1)?.0 || cell(x, y + 2)?.0 {
            r.ai[0] = -1.0;
        }
    } else {
        r.ai[0] = 1.0;
    }
    if (r.velocity_y as f64) > 1.2 || (r.velocity_y as f64) < -1.2 {
        r.velocity_y *= 0.99;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 4000.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn jelly(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 18, position_x: 1000.0, position_y: 1000.0, width: 26, height: 26, direction: 1, target: 0, life: 50, life_max: 50, scale: 1.0, ..NpcRecord::default() }
    }

    fn run(record: NpcRecord, input: NpcAiInput, mut host: impl FnMut(&NpcCommand) -> NpcHostResult) -> (Result<NpcRecord, i32>, Vec<NpcCommand>) {
        let (ps, ns) = tables();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 18, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = match advance(&mut state, None, &ctx, &mut rng) {
            Ok(c) => c,
            Err(e) => return (Err(e), out),
        };
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 16);
            let h = host(&c);
            c = match advance(&mut state, Some(&h), &ctx, &mut rng) {
                Ok(c) => c,
                Err(e) => return (Err(e), out),
            };
        }
        (Ok(state.record), out)
    }

    #[test]
    fn dry_jellyfish_glows_and_falls() {
        let mut j = jelly(63);
        j.velocity_x = 1.0;
        let (r, cs) = run(j, NpcAiInput::default(), |_| NpcHostResult::default());
        let r = r.unwrap();
        assert_eq!(cs.len(), 1);
        assert_eq!(({ cs[0].kind }, { cs[0].ints }[0]), (NPC_CMD_PRESENTATION, P_LIGHT));
        assert_eq!({ cs[0].ints }[1], (1000.0f32 + 13.0) as i32 / 16);
        assert_eq!({ r.velocity_y }, 0.2);
        assert_eq!({ r.velocity_x }, 0.98);
        assert_eq!({ r.ai }[0], 1.0);
    }

    #[test]
    fn shark_has_no_light_and_expert_resets_dry_timer() {
        let mut s = jelly(242);
        s.ai = [0.0, 1.0, 50.0, 0.0];
        let input = NpcAiInput { expert_mode: 1, ..NpcAiInput::default() };
        let (r, cs) = run(s, input, |_| NpcHostResult::default());
        let r = r.unwrap();
        assert!(cs.is_empty());
        assert_eq!(({ r.ai }[1], { r.ai }[2]), (0.0, 0.0));
    }

    #[test]
    fn wet_sting_phase_returns_after_the_light() {
        let mut j = jelly(64);
        j.wet = 1;
        j.ai = [0.0, 1.0, 10.0, 0.0];
        let input = NpcAiInput { expert_mode: 1, ..NpcAiInput::default() };
        // The target is not wet: no CanHit probe (no grid needed); flag26 holds the sting.
        let (r, cs) = run(j, input, |_| NpcHostResult::default());
        let r = r.unwrap();
        assert_eq!(cs.iter().map(|c| ({ c.kind }, { c.ints }[0])).collect::<Vec<_>>(), vec![(NPC_CMD_SERVICE, S_PLAYER_WET), (NPC_CMD_PRESENTATION, P_LIGHT)]);
        assert_eq!({ r.dont_take_damage }, 1);
        assert_eq!({ r.ai }[2], 11.0);
    }

    #[test]
    fn wet_swim_asks_for_the_target_and_never_panics() {
        let mut j = jelly(221);
        j.wet = 1;
        // With no tile grid the probes answer an error (managed fallback); with one, the drift completes.
        let (_, cs) = run(j, NpcAiInput::default(), |_| NpcHostResult::default());
        assert!(cs.len() <= 1);
        assert!(cs.iter().all(|c| { c.ints }[0] == S_PLAYER_WET));
    }
}
