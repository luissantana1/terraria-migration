//! NPC AI style 24: birds (pristine NPC.cs, the `aiStyle == 24` block of `AI()`, line 25478): critter birds, ducks
//! and seagulls (611 roosting owls... 611/689 the night roosters), 671..675 macaws.
//!
//! Phases:
//!   0  the poop drop: on a non-client with ai[0] == 1 and localAI[3] == 0, the host runs the whole
//!      `BirdThatCanPoop` block (service 2400) -> 1.
//!   1  `noGravity = true`; 689 at night: the host's transform check (service 2401) -> 2.
//!   2  611/689: the first-tick target, or the roost scan (service 2402, writes ai[0]) -> 3.
//!   3  ai[0] == 0 on 611/689: `Main.cloudAlpha` (service 2403) -> 4.
//!   4  the perch (ai[0] == 0), the landing (ai[0] == 2), the flight with the 15-tile ground probe, water; done.
//!
//! Ids (style 24 block):
//!   service 2400  `NPCID.Sets.BirdThatCanPoop[type]` gate, then pristine: `Player.FindClosest`, the column/CanHit
//!                 test, `RollOnlyBadLuckExtreme(50)` (draws in C#) / `IsThisCenx`, localAI[3] = 1 and projectile 1080.
//!   service 2401  type 689 (non-client, night): the closest player within 80 and CanHit -> `Transform(317)`.
//!   service 2402  611/689 with ai[0] == 1: when `cloudAlpha == 0 && !dayTime`, the NPC scan that sets ai[0]
//!                 (town NPCs below -> 2, a grounded flock mate -> 1), over fresh `Main.npc`.
//!   service 2403  `Main.cloudAlpha` -> float_value.
//!
//! Locals across yields: extra[0] = inside the `type == 611 || type == 689` block (the type may change on Transform).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_POOP: i32 = npc_family_id(24, 0);
pub const S_TRANSFORM_689: i32 = npc_family_id(24, 1);
pub const S_ROOST_SCAN: i32 = npc_family_id(24, 2);
pub const S_CLOUD_ALPHA: i32 = npc_family_id(24, 3);

const PH_START: u16 = 0;
const PH_GRAVITY: u16 = 1;
const PH_ROOST: u16 = 2;
const PH_STATES: u16 = 3;
const PH_PERCH_CLOUD: u16 = 4;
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

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

/// `Rectangle.Intersects`.
fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

fn is_owl(ty: i32) -> bool {
    ty == 611 || ty == 689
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
            let r = &state.record;
            if input.net_mode != 1 && r.ai[0] == 1.0 && r.local_ai[3] == 0.0 {
                return yield_cmd(state, PH_GRAVITY, service(S_POOP));
            }
            state.phase = PH_GRAVITY;
        }
        PH_GRAVITY => {
            state.record.no_gravity = 1;
            let ty = state.record.npc_type;
            state.extra[0] = is_owl(ty) as i32;
            if ty == 689 && input.net_mode != 1 && input.day_time == 0 {
                return yield_cmd(state, PH_ROOST, service(S_TRANSFORM_689));
            }
            state.phase = PH_ROOST;
        }
        PH_ROOST => {
            state.phase = PH_STATES;
            if state.extra[0] != 0 {
                let r = &mut state.record;
                if r.local_ai[0] == 0.0 {
                    target_closest(r, ctx, true)?;
                    r.ai[0] = 1.0;
                    r.local_ai[0] = 1.0;
                    r.net_update = 1;
                } else if r.ai[0] == 1.0 && input.day_time == 0 {
                    return yield_cmd(state, PH_STATES, service(S_ROOST_SCAN));
                }
            }
        }
        PH_STATES => {
            let r = &state.record;
            if r.ai[0] == 0.0 && is_owl(r.npc_type) && input.day_time == 0 {
                return yield_cmd(state, PH_PERCH_CLOUD, service(S_CLOUD_ALPHA));
            }
            states(state, ctx, None)?;
            return finish(state);
        }
        PH_PERCH_CLOUD => {
            let h = answer(host)?;
            states(state, ctx, Some(h.float_value))?;
            return finish(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

/// The ai[0] state arms and water. `cloud` is `Main.cloudAlpha` when the perch needed it (owls at night).
fn states(state: &mut NpcAiState, ctx: &NpcContext, cloud: Option<f32>) -> Result<(), i32> {
    let input = state.input;
    let r = &mut state.record;
    if r.ai[0] == 0.0 {
        r.no_gravity = 0;
        if is_owl(r.npc_type) && (input.day_time != 0 || cloud.is_some_and(|c| c > 0.0)) {
            r.ai[0] = 1.0;
        }
        target_closest(r, ctx, true)?;
        if input.net_mode != 1 {
            if r.release_owner != 255 || r.velocity_x != 0.0 || r.velocity_y < 0.0 || (r.velocity_y as f64) > 0.3 {
                r.ai[0] = 1.0;
                r.net_update = 1;
                r.direction = -r.direction;
            } else if !is_owl(r.npc_type) {
                let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                let pr = (p.position_x as i32, p.position_y as i32, p.width, p.height);
                let me = (r.position_x as i32 - 100, r.position_y as i32 - 100, r.width + 200, r.height + 200);
                if intersects(me, pr) || r.life < r.life_max {
                    r.ai[0] = 1.0;
                    r.velocity_y -= 6.0;
                    r.net_update = 1;
                    r.direction = -r.direction;
                }
            }
        }
    } else if r.ai[0] == 2.0 {
        r.velocity_x *= 0.98;
        if r.velocity_y == 0.0 {
            r.ai[0] = 0.0;
            r.velocity_x = 0.0;
        }
        r.velocity_y += 0.05;
        if r.velocity_y > 2.0 {
            r.velocity_y = 2.0;
        }
    } else if !ctx.player(r.target).is_some_and(|p| p.dead != 0) {
        flight(r, &input)?;
    }
    if r.wet != 0 {
        r.ai[1] = 0.0;
        if r.velocity_y > 0.0 {
            r.velocity_y *= 0.95;
        }
        r.velocity_y -= 0.5;
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
        target_closest(r, ctx, true)?;
    }
    Ok(())
}

fn flight(r: &mut NpcRecord, input: &NpcAiInput) -> Result<(), i32> {
    let num356 = if (671..=675).contains(&{ r.npc_type }) { 4.0f32 } else { 3.0 };
    if r.collide_x != 0 {
        r.direction *= -1;
        r.velocity_x = r.old_velocity_x * -0.5;
        if r.direction == -1 && r.velocity_x > 0.0 && r.velocity_x < num356 - 1.0 {
            r.velocity_x = num356 - 1.0;
        }
        if r.direction == 1 && r.velocity_x < 0.0 && r.velocity_x > -num356 + 1.0 {
            r.velocity_x = -num356 + 1.0;
        }
    }
    if r.collide_y != 0 {
        r.velocity_y = r.old_velocity_y * -0.5;
        if r.velocity_y > 0.0 && r.velocity_y < 1.0 {
            r.velocity_y = 1.0;
        }
        if r.velocity_y < 0.0 && r.velocity_y > -1.0 {
            r.velocity_y = -1.0;
        }
    }
    if r.direction == -1 && r.velocity_x > -num356 {
        r.velocity_x -= 0.1;
        if r.velocity_x > num356 {
            r.velocity_x -= 0.1;
        } else if r.velocity_x > 0.0 {
            r.velocity_x -= 0.05;
        }
        if r.velocity_x < -num356 {
            r.velocity_x = -num356;
        }
    } else if r.direction == 1 && r.velocity_x < num356 {
        r.velocity_x += 0.1;
        if r.velocity_x < -num356 {
            r.velocity_x += 0.1;
        } else if r.velocity_x < 0.0 {
            r.velocity_x += 0.05;
        }
        if r.velocity_x > num356 {
            r.velocity_x = num356;
        }
    }
    let x = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32 + r.direction;
    let y0 = ((r.position_y + r.height as f32) / 16.0) as i32;
    let mut flag38 = true;
    let mut flag39 = false;
    for y in y0..y0 + 15 {
        if !(x >= 0 && x < input.max_tiles_x && y >= 0 && y < input.max_tiles_y) {
            continue;
        }
        let hit = match crate::tile_grid::projectile_golf_cell(x, y)? {
            Some(c) => (c.nactive && c.solid) || c.liquid > 0,
            None => false,
        };
        if hit {
            if y < y0 + 5 {
                flag39 = true;
            }
            flag38 = false;
            break;
        }
    }
    if flag38 {
        r.velocity_y += 0.05;
    } else {
        r.velocity_y -= 0.1;
    }
    if flag39 {
        r.velocity_y -= 0.2;
    }
    if r.velocity_y > 2.0 {
        r.velocity_y = 2.0;
    }
    if r.velocity_y < -4.0 {
        r.velocity_y = -4.0;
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

    fn bird(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 24, position_x: 1000.0, position_y: 1000.0, width: 14, height: 14, direction: 1, target: 0, life: 5, life_max: 5, release_owner: 255, ..NpcRecord::default() }
    }

    fn run(record: NpcRecord, input: NpcAiInput, mut host: impl FnMut(&NpcCommand) -> NpcHostResult) -> (Result<NpcRecord, i32>, Vec<(u16, i32)>) {
        let (ps, ns) = tables();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 24, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = match advance(&mut state, None, &ctx, &mut rng) {
            Ok(c) => c,
            Err(e) => return (Err(e), out),
        };
        while c.kind != NPC_CMD_DONE {
            out.push((c.kind, { c.ints }[0]));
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
    fn perched_bird_stays_until_disturbed() {
        let (r, cs) = run(bird(74), NpcAiInput::default(), |_| NpcHostResult::default());
        let r = r.unwrap();
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], 0.0);
        assert_eq!({ r.no_gravity }, 0);
        let mut hurt = bird(74);
        hurt.life = 4;
        let (r, _) = run(hurt, NpcAiInput::default(), |_| NpcHostResult::default());
        let r = r.unwrap();
        assert_eq!({ r.ai }[0], 1.0);
        assert_eq!({ r.velocity_y }, -6.0);
        assert_eq!({ r.direction }, -1, "faces the player (+1), then flips");
    }

    #[test]
    fn flying_bird_asks_to_poop_and_landing_bird_settles() {
        let mut b = bird(74);
        b.ai[0] = 1.0;
        let (_, cs) = run(b, NpcAiInput::default(), |_| NpcHostResult::default());
        assert_eq!(cs.first(), Some(&(NPC_CMD_SERVICE, S_POOP)));
        let mut l = bird(74);
        l.ai[0] = 2.0;
        l.velocity_x = 1.0;
        let (r, cs) = run(l, NpcAiInput::default(), |_| NpcHostResult::default());
        let r = r.unwrap();
        assert!(cs.is_empty());
        assert_eq!(({ r.ai }[0], { r.velocity_x }, { r.velocity_y }), (0.0, 0.0, 0.05));
    }

    #[test]
    fn owl_at_night_transforms_check_then_scans_then_cloud() {
        let mut o = bird(689);
        o.local_ai[0] = 1.0;
        o.ai[0] = 1.0;
        o.local_ai[3] = 1.0;
        let (_, cs) = run(o, NpcAiInput::default(), |c| {
            // The roost scan lands the owl.
            let _ = c;
            NpcHostResult::default()
        });
        assert_eq!(cs[0], (NPC_CMD_SERVICE, S_TRANSFORM_689));
        assert_eq!(cs[1], (NPC_CMD_SERVICE, S_ROOST_SCAN));
        let mut p = bird(611);
        p.local_ai[0] = 1.0;
        let (r, cs) = run(p, NpcAiInput::default(), |_| NpcHostResult { float_value: 0.5, ..NpcHostResult::default() });
        assert_eq!(cs, vec![(NPC_CMD_SERVICE, S_CLOUD_ALPHA)]);
        assert_eq!({ r.unwrap().ai }[0], 1.0, "clouds wake the perched owl");
    }
}
