//! NPC AI style 94: the lunar pillars (solar 517, vortex 422, nebula 507, stardust 493), pristine `NPC.AI()` inline
//! block (NPC.cs 39388).
//!
//! Phases:
//!   0  start. `ai[2] == 1` (dying): the rise and fade natively, then presentation 9400 (all its dust and sounds) -> 10.
//!      Otherwise service 9402 (shield sounds and `dontTakeDamage` from `ShieldStrengthTower*`) -> 1.
//!   10 dying: `ai[1] >= 180` -> service 9401 (death) -> 99; else done.
//!   1  TargetClosest(false), the far-away heal, the bobbing velocity; service 9403 (the ground-hover tile search,
//!      which moves position.Y on the host and answers `Main.isThereAWorldSurface`) -> 2.
//!   2  the world-edge and surface clamps, the ai[0] cycle; per type presentation 9404 (the idle dust) -> 3.
//!   3  the per-type attack: 493 service 9405 (stardust mark), 422 service 9406 (both vortex attack blocks), 517
//!      service 9407 (solar fragment spawn) -> 99; 99 done.
//!
//! Ids:
//!   presentation 9400  the dying dust / gore-sound block verbatim (draws in C#).
//!   presentation 9401  unused.
//!   presentation 9404  the idle dust: `Next(5)` dust 241, then three `Next(5)` dusts of type i1 (i2 = 1: Color.Black).
//!   service 9401  `life = 0; HitEffect(0, 1337.0); checkDead()`.
//!   service 9402  the `ai[3] > 0` shield sound block and the `dontTakeDamage = ShieldStrengthTower* != 0` switch.
//!   service 9403  the WorldUtils.Find hover block on position.Y; bool = Main.isThereAWorldSurface.
//!   service 9405  `SpawnStardustMark_StardustTower()` (reflection; draws in C#).
//!   service 9406  the two vortex attack blocks verbatim, guarded natively by `netMode != 1 && ai[1] <= 0 && target
//!                 alive` (the C# re-checks the rest; draws in C#).
//!   service 9407  the solar spawn body (draws, NewNPC 519, velocity, `ai[1] = 60`).
//! Scratch: none crosses a yield except the phase (the surface flag is consumed in the phase that receives it).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_DYING: i32 = npc_family_id(94, 0);
pub const P_IDLE_DUST: i32 = npc_family_id(94, 4);
pub const S_DEATH: i32 = npc_family_id(94, 1);
pub const S_SHIELD: i32 = npc_family_id(94, 2);
pub const S_HOVER: i32 = npc_family_id(94, 3);
pub const S_STARDUST: i32 = npc_family_id(94, 5);
pub const S_VORTEX: i32 = npc_family_id(94, 6);
pub const S_SOLAR: i32 = npc_family_id(94, 7);

const PH_START: u16 = 0;
const PH_TARGET: u16 = 1;
const PH_CLAMP: u16 = 2;
const PH_ATTACK: u16 = 3;
const PH_DYING_END: u16 = 10;
const PH_DONE: u16 = 99;

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn cmd(kind: u16, id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    c
}

fn mh_clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v > hi {
        hi
    } else if v < lo {
        lo
    } else {
        v
    }
}

fn set_center(r: &mut NpcRecord, x: f32, y: f32) {
    r.position_x = x - r.width as f32 / 2.0;
    r.position_y = y - r.height as f32 / 2.0;
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let input = state.input;
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            if r.ai[2] == 1.0 {
                let l = len(r.velocity_x, r.velocity_y);
                r.velocity_x = 0.0 * l;
                r.velocity_y = 1.0 * l;
                if r.velocity_y < 0.25 {
                    r.velocity_y += 0.02;
                }
                if r.velocity_y > 0.25 {
                    r.velocity_y -= 0.02;
                }
                r.dont_take_damage = 1;
                r.ai[1] += 1.0;
                if r.ai[1] > 120.0 {
                    let opacity = 1.0 - (r.ai[1] - 120.0) / 60.0;
                    r.alpha = mh_clamp((1.0 - opacity) * 255.0, 0.0, 255.0) as i32;
                }
                return wait(state, PH_DYING_END, cmd(NPC_CMD_PRESENTATION, P_DYING));
            }
            wait(state, PH_TARGET, cmd(NPC_CMD_SERVICE, S_SHIELD))
        }
        PH_DYING_END => {
            if state.record.ai[1] >= 180.0 {
                return wait(state, PH_DONE, cmd(NPC_CMD_SERVICE, S_DEATH));
            }
            done(state)
        }
        PH_TARGET => {
            target_closest(&mut state.record, ctx, false)?;
            let r = &mut state.record;
            let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let (pcx, pcy) = p.center();
            let (cx, cy) = r.center();
            if len(pcx - cx, pcy - cy) > 2000.0 {
                r.local_ai[0] += 1.0;
            }
            if r.local_ai[0] >= 60.0 && input.net_mode != 1 {
                r.local_ai[0] = 0.0;
                r.net_update = 1;
                r.life = mh_clamp((r.life + 200) as f32, 0.0, r.life_max as f32) as i32;
            } else {
                r.local_ai[0] = 0.0;
            }
            let arg = std::f32::consts::PI * 2.0 * r.ai[0] / 300.0;
            r.velocity_x = 0.0;
            r.velocity_y = ((arg as f64).sin() as f32) * 0.5;
            wait(state, PH_CLAMP, cmd(NPC_CMD_SERVICE, S_HOVER))
        }
        PH_CLAMP => {
            let surface = host.map(|h| h.bool_value != 0).unwrap_or(true);
            let r = &mut state.record;
            let num1379 = input.max_tiles_x * 16;
            let num1380 = input.max_tiles_x * 16;
            let num1381 = 60 * 16;
            let num1382 = 80;
            if r.center().0 < num1381 as f32 {
                let cy = r.center().1;
                set_center(r, (num1381 + num1382) as f32, cy);
                r.net_update = 1;
            }
            if r.center().0 > (num1379 - num1381) as f32 {
                let cy = r.center().1;
                set_center(r, (num1379 - num1381 - num1382) as f32, cy);
                r.net_update = 1;
            }
            if r.center().1 < num1381 as f32 {
                let cx = r.center().0;
                set_center(r, cx, (num1381 + num1382) as f32);
                r.net_update = 1;
            }
            if r.center().1 > (num1380 - num1381) as f32 {
                let cx = r.center().0;
                set_center(r, cx, (num1380 - num1381 - num1382) as f32);
                r.net_update = 1;
            }
            if !surface {
                if r.position_y < 640.0 {
                    r.position_y = input.rock_layer as f32 * 16.0;
                    r.net_update = 1;
                }
            } else if input.remix_world == 0 && input.get_good_world == 0 && ((r.position_y + r.height as f32) as f64) > input.world_surface * 16.0 - 100.0 {
                r.position_y = input.world_surface as f32 * 16.0 - r.height as f32 - 100.0;
            }
            r.ai[0] += 1.0;
            if r.ai[0] >= 300.0 {
                r.ai[0] = 0.0;
                r.net_update = 1;
            }
            let (dust, black) = match r.npc_type {
                493 => (135, 0),
                507 => (242, 1),
                422 => (229, 1),
                517 => (6, 0),
                _ => return done(state),
            };
            let mut c = cmd(NPC_CMD_PRESENTATION, P_IDLE_DUST);
            c.ints[1] = dust;
            c.ints[2] = black;
            wait(state, PH_ATTACK, c)
        }
        PH_ATTACK => {
            let r = &mut state.record;
            let t = r.npc_type;
            if t == 507 {
                return done(state);
            }
            if r.ai[1] > 0.0 {
                r.ai[1] -= 1.0;
            }
            let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let alive = input.net_mode != 1 && r.ai[1] <= 0.0 && p.active != 0 && p.dead == 0;
            if !alive {
                return done(state);
            }
            let (pcx, pcy) = p.center();
            let (cx, cy) = r.center();
            let dist = len(cx - pcx, cy - pcy);
            let dy = p.position_y - r.position_y;
            match t {
                493 if dist < 1080.0 && dy < 400.0 => wait(state, PH_DONE, cmd(NPC_CMD_SERVICE, S_STARDUST)),
                422 => wait(state, PH_DONE, cmd(NPC_CMD_SERVICE, S_VORTEX)),
                517 if dist < 1080.0 && dy < 700.0 => wait(state, PH_DONE, cmd(NPC_CMD_SERVICE, S_SOLAR)),
                _ => done(state),
            }
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 20000.0, position_y: 5000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn pillar(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 94, position_x: 20200.0, position_y: 4500.0, width: 130, height: 270, target: 0, old_target: 0, life: 1000, life_max: 20000, ai: [10.0, 0.0, 0.0, 0.0], ..NpcRecord::default() }
    }

    fn run(record: NpcRecord) -> (NpcRecord, Vec<(u16, i32)>) {
        let (ps, ns) = tables();
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, world_surface: 300.0, rock_layer: 400.0, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(5);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 94, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push((c.kind, c.ints[0]));
            assert!(out.len() < 16);
            let h = NpcHostResult { bool_value: 1, ..NpcHostResult::default() };
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    #[test]
    fn solar_pillar_idles_and_attacks() {
        let (r, cs) = run(pillar(517));
        assert_eq!(cs, vec![(NPC_CMD_SERVICE, S_SHIELD), (NPC_CMD_SERVICE, S_HOVER), (NPC_CMD_PRESENTATION, P_IDLE_DUST), (NPC_CMD_SERVICE, S_SOLAR)]);
        assert_eq!({ r.ai }[0], 11.0);
        // Above the surface limit (300 * 16 - 100): clamped down onto it.
        assert_eq!({ r.position_y }, 300.0 * 16.0 - 270.0 - 100.0);
        let expected = ((std::f32::consts::PI * 2.0 * 10.0 / 300.0) as f64).sin() as f32 * 0.5;
        assert_eq!({ r.velocity_y }, expected);
    }

    #[test]
    fn nebula_pillar_has_no_attack() {
        let (_, cs) = run(pillar(507));
        assert_eq!(cs.len(), 3);
    }

    #[test]
    fn dying_pillar_fades_and_dies_at_180() {
        let mut p = pillar(422);
        p.ai = [0.0, 179.0, 1.0, 0.0];
        p.velocity_x = 3.0;
        p.velocity_y = 4.0;
        let (r, cs) = run(p);
        assert_eq!(cs, vec![(NPC_CMD_PRESENTATION, P_DYING), (NPC_CMD_SERVICE, S_DEATH)]);
        assert_eq!({ r.velocity_y }, 4.98);
        assert_eq!({ r.velocity_x }, 0.0);
        assert_eq!({ r.alpha }, 255);
        assert_eq!({ r.dont_take_damage }, 1);
    }
}
