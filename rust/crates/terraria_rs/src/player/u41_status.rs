//! ABI 35 unit 41 `status`: `StatusFromNPC` (656), `StatusToNPC` (657) and `StatusToPlayerPvP` (658) are **ported** (native
//! draws, plan and control flow). No CALL of this unit is new: the buffs on other objects reuse CALL 604 (`Main.npc[i].AddBuff`)
//! and CALL 603 (`Main.player[i].AddBuff`), and AddBuff on this player is the native `buffs::add_buff`.
//!
//! Pristine: StatusFromNPC 22513-22791, StatusToNPC 6500-6616, StatusToPlayerPvP 6618-6712.
//!
//! Each method is a plan and a drive. Phase 0 makes every `Main.rand` draw of the method in pristine order and records the
//! AddBuff calls it makes, as pairs (type, time), in `locals`: `extra[0]` is the count and `extra[1]` the next pair to apply.
//! Phase 1 applies the pairs. AddBuff itself draws nothing, and no decision after the draws reads a buff, so applying the
//! pairs after the draws leaves the same state as the pristine interleaving. A net message (client forwarding) is one
//! yield; the drive resumes at the next pair. The pairs are capped at 16 (`PLAN_MAX`); more is a native failure, which runs
//! the managed body.
//!
//! Args: ints[0] the NPC (StatusFromNPC: the NPC's whoAmI; read through `ctx.npc`), StatusToNPC / StatusToPlayerPvP: ints[0]
//! the item type, ints[1] the index of the NPC or player.

use super::buffs;
use super::*;

/// Admitted: the three entries.
pub const ADMITTED: bool = true;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED && matches!(entry, PLAYER_ENTRY_STATUS_FROM_NPC | PLAYER_ENTRY_STATUS_TO_NPC | PLAYER_ENTRY_STATUS_TO_PLAYER_PVP)
}

/// The most AddBuff pairs one method plans (locals[0..32] hold 16 pairs).
const PLAN_MAX: usize = 16;

/// `NPCID.Sets.SlimeCanContainItems` (NPCID.cs: `CreateBoolSet(1, 59, 147, 184, 537)`).
const SLIME_CAN_CONTAIN_ITEMS: [i32; 5] = [1, 59, 147, 184, 537];

/// Phase map: 0 plan; 1 drive (apply the pairs, or send the NPC / player buffs as CALLs 604 / 603); DONE after the last pair.
const P_DRIVE: u16 = 1;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = host;
    match state.args.kind as i32 {
        PLAYER_ENTRY_STATUS_FROM_NPC => status_from_npc(state, ctx, rng),
        PLAYER_ENTRY_STATUS_TO_NPC => status_to_other(state, ctx, rng, Target::Npc),
        PLAYER_ENTRY_STATUS_TO_PLAYER_PVP => status_to_other(state, ctx, rng, Target::Player),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

fn rng_err(_: ()) -> i32 {
    PLAYER_ERR_RNG
}

/// `Main.rand.Next(max)`.
fn ri(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(rng_err)
}

/// `Main.rand.Next(min, max)`.
fn rr(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(rng_err)
}

type Plan = Vec<(i32, i32)>;

/// Stores the plan in the state (pairs in locals) and starts the drive at pair 0.
fn store_plan(state: &mut PlayerState, plan: &Plan) -> Result<(), i32> {
    if plan.len() > PLAN_MAX {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    state.extra[0] = plan.len() as i32;
    state.extra[1] = 0;
    for (k, (t, time)) in plan.iter().enumerate() {
        state.locals[2 * k] = *t;
        state.locals[2 * k + 1] = *time;
    }
    Ok(())
}

fn pair(state: &PlayerState, k: i32) -> (i32, i32) {
    let k = k as usize;
    (state.locals[2 * k], state.locals[2 * k + 1])
}

// ---- StatusFromNPC (656) --------------------------------------------------------------------------------------------

fn status_from_npc(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let npc = ctx.npc(state.args.ints[0]).ok_or(PLAYER_ERR_BAD_ARGUMENT)?;
            let plan = npc_plan(npc, &state.record, ctx.input.world_flags, rng)?;
            store_plan(state, &plan)?;
            state.phase = P_DRIVE;
            drive_self(state, ctx)
        }
        P_DRIVE => drive_self(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Applies the pending pairs to this player; yields only the net message of a client forward.
fn drive_self(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    while state.extra[1] < state.extra[0] {
        let (t, time) = pair(state, state.extra[1]);
        state.extra[1] += 1;
        if let Some(c) = buffs::add_buff(&mut state.record, ctx.input, t, time, false)? {
            return yield_at(state, P_DRIVE, c);
        }
    }
    finish(state, done())
}

/// The buff plan of `StatusFromNPC` (pristine 22513-22791), in pristine order; the draws are made here.
fn npc_plan(npc: &NpcPeer, r: &PlayerRecord, world: u64, rng: &mut UnifiedRandom) -> Result<Plan, i32> {
    let mut out: Plan = Vec::new();
    let expert = world & PLAYER_WORLD_EXPERT != 0;
    let good_world = world & PLAYER_WORLD_GET_GOOD != 0;
    let t = npc.npc_type;
    let frozen = r.frozen != 0;
    let ai1 = npc.ai[1];

    // Expert: the 266 / 267 random debuffs.
    if expert && ((t == 266 && ri(rng, 3)? == 0) || t == 267) {
        let mut num = ri(rng, 9)?;
        if num == 2 || num == 4 {
            num = ri(rng, 9)?;
        }
        let num2 = rr(rng, 75, 150)? as f32 * 0.01f32;
        let entry = match num {
            0 => Some((20, (60f32 * num2 * 3.5f32) as i32)),
            1 => Some((22, (60f32 * num2 * 2f32) as i32)),
            2 => Some((23, (60f32 * num2 * 0.5f32) as i32)),
            3 => Some((30, (60f32 * num2 * 10f32) as i32)),
            4 => Some((31, (60f32 * num2 * 1f32) as i32)),
            5 => Some((32, (60f32 * num2 * 3.5f32) as i32)),
            6 => Some((33, (60f32 * num2 * 7.5f32) as i32)),
            7 => Some((35, (60f32 * num2 * 1f32) as i32)),
            8 => Some((36, ((60f32 * num2) as f64 * 6.5) as i32)),
            _ => None,
        };
        if let Some(e) = entry {
            out.push(e);
        }
    }

    // Slimes that carry items (ai[1] > 0): the item drops return at once; the other slime rewards are a chain.
    if SLIME_CAN_CONTAIN_ITEMS.contains(&t) && ai1 > 0f32 {
        if [364f32, 1104f32, 365f32, 1105f32, 366f32, 1106f32].contains(&ai1) {
            let num3 = match ri(rng, 7)? {
                0 => 31,
                1 => 35,
                2 => 23,
                3 => 32,
                4 => 80,
                5 => 33,
                6 => 36,
                other => other,
            };
            let time = rr(rng, 60, 301)?;
            out.push((num3, time));
            return Ok(out);
        }
        if ai1 == 3f32 {
            out.push((156, rr(rng, 30, 60)?));
        } else if ai1 == 150f32 {
            out.push((149, rr(rng, 30, 60)?));
        } else if ai1 == 147f32 {
            out.push((30, rr(rng, 600, 1200)?));
        } else if ai1 == 8f32 && good_world {
            out.push((24, rr(rng, 180, 300)?));
        } else if ai1 == 5395f32 {
            let mut num4 = rr(rng, 300, 600)?;
            out.push((120, num4));
            if expert {
                num4 /= 2;
            }
            out.push((20, num4));
        } else if ai1 == 174f32 {
            out.push((67, rr(rng, 60, 180)?));
        } else if ai1 == 1103f32 {
            out.push((44, rr(rng, 180, 360)?));
        } else if ai1 == 593f32 {
            out.push((44, rr(rng, 180, 360)?));
        } else if ai1 == 3347f32 {
            out.push((23, rr(rng, 60, 300)?));
        }
    }

    if t == 530 || t == 531 {
        out.push((70, rr(rng, 240, 241)?));
    }
    if t == 159 || t == 158 {
        out.push((30, rr(rng, 600, 1200)?));
    }
    if t == 525 {
        out.push((39, 240));
    }
    if t == 526 {
        out.push((69, 420));
    }
    if t == 527 {
        out.push((31, 840));
    }
    if expert && matches!(t, 49 | 93 | 51 | 152 | 634) && ri(rng, 10)? == 0 {
        out.push((148, rr(rng, 1800, 5400)?));
    }
    if expert && t == 222 {
        out.push((20, rr(rng, 60, 240)?));
    }
    if expert && (t == 210 || t == 211) {
        out.push((20, rr(rng, 60, 180)?));
    }
    if expert && t == 35 {
        out.push((30, rr(rng, 360, 600)?));
    }
    if expert && t == 36 && ri(rng, 2)? == 0 {
        out.push((32, rr(rng, 30, 60)?));
    }
    if (269..=272).contains(&t) {
        if ri(rng, 3)? == 0 {
            out.push((30, 1200));
        } else if ri(rng, 3)? == 0 {
            out.push((32, 300));
        }
    }
    if (273..=276).contains(&t) && ri(rng, 2)? == 0 {
        out.push((36, 600));
    }
    if (277..=280).contains(&t) {
        out.push((24, 600));
    }
    if t == 371 {
        out.push((103, 60 * rr(rng, 3, 8)?));
    }
    if t == 370 && expert {
        // Utils.SelectRandom<int>(Main.rand, 0, 148, 30): choices[Next(3)].
        let num5 = [0, 148, 30][ri(rng, 3)? as usize];
        if num5 != 0 {
            out.push((num5, 60 * rr(rng, 6, 21)?));
        }
    }
    if ((t == 1 && npc.net_id == -6) || t == 81 || t == 79 || t == 183 || t == 630) && ri(rng, 4)? == 0 {
        out.push((22, 900));
    }
    if (t == 23 || t == 25) && ri(rng, 3)? == 0 {
        out.push((24, 420));
    }
    if (t == 34 || t == 83 || t == 84 || t == 179 || t == 289) && ri(rng, 3)? == 0 {
        out.push((23, 240));
    }
    if (t == 104 || t == 102) && ri(rng, 5)? == 0 {
        out.push((30, 2700));
    }
    if t == 75 && ri(rng, 10)? == 0 {
        out.push((35, 420));
    }
    if (t == 163 || t == 238 || t == 236 || t == 237) && ri(rng, 10)? == 0 {
        out.push((70, 240));
    }
    if (t == 79 || t == 103 || t == 630) && ri(rng, 5)? == 0 {
        out.push((35, 420));
    }
    if (t == 75 || t == 78 || t == 82) && ri(rng, 8)? == 0 {
        out.push((32, 900));
    }
    if (t == 93 || t == 109 || t == 80) && ri(rng, 14)? == 0 {
        out.push((31, 300));
    }
    if (305..=314).contains(&t) && ri(rng, 10)? == 0 {
        out.push((33, 3600));
    }
    if t == 77 && ri(rng, 6)? == 0 {
        out.push((36, 7200));
    }
    if t == 112 && ri(rng, 20)? == 0 {
        out.push((33, 18000));
    }
    if t == 182 && ri(rng, 25)? == 0 {
        out.push((33, 7200));
    }
    if t == 141 && ri(rng, 2)? == 0 {
        out.push((20, 600));
    }
    if t == 147 && !frozen && ri(rng, 12)? == 0 {
        out.push((46, 600));
    }
    if t == 150 {
        if ri(rng, 2)? == 0 {
            out.push((46, 900));
        }
        if !frozen && ri(rng, 35)? == 0 {
            out.push((47, 60));
        } else if !frozen && expert && ri(rng, 35)? == 0 {
            out.push((47, 60));
        }
    }
    if t == 184 {
        out.push((46, 1200));
        if !frozen && ri(rng, 15)? == 0 {
            out.push((47, 60));
        } else if !frozen && expert && ri(rng, 25)? == 0 {
            out.push((47, 60));
        }
    }
    Ok(out)
}

// ---- StatusToNPC (657) and StatusToPlayerPvP (658) ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Npc,
    Player,
}

/// StatusToNPC / StatusToPlayerPvP: the plan is made in phase 0; the drive sends each AddBuff on `Main.npc[i]` (CALL 604) or on
/// `Main.player[i]` (CALL 603), one CALL per pair.
fn status_to_other(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, target: Target) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let item = state.args.ints[0];
            let plan = match target {
                Target::Npc => npc_target_plan(&state.record, item, rng)?,
                Target::Player => player_target_plan(&state.record, item, rng)?,
            };
            store_plan(state, &plan)?;
            state.phase = P_DRIVE;
            drive_other(state, target)
        }
        P_DRIVE => drive_other(state, target),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn drive_other(state: &mut PlayerState, target: Target) -> Result<PlayerCommand, i32> {
    if state.extra[1] < state.extra[0] {
        let (t, time) = pair(state, state.extra[1]);
        state.extra[1] += 1;
        let index = state.args.ints[1];
        let id = match target {
            Target::Npc => PLAYER_CALL_NPC_ADD_BUFF,
            Target::Player => PLAYER_CALL_OTHER_PLAYER_ADD_BUFF,
        };
        let mut c = call(id);
        c.ints[1] = index;
        c.ints[2] = t;
        c.ints[3] = time;
        return yield_at(state, P_DRIVE, c);
    }
    finish(state, done())
}

/// `StatusToNPC(int type, int i)` (pristine 6500-6616), the draws in order.
fn npc_target_plan(r: &PlayerRecord, item: i32, rng: &mut UnifiedRandom) -> Result<Plan, i32> {
    let mut out: Plan = Vec::new();
    if r.melee_enchant > 0 {
        if r.melee_enchant == 1 {
            out.push((70, 60 * rr(rng, 5, 10)?));
            out.push((395, 60));
        }
        if r.melee_enchant == 2 {
            out.push((39, 60 * rr(rng, 3, 7)?));
        }
        if r.melee_enchant == 3 {
            out.push((24, 60 * rr(rng, 3, 7)?));
        }
        if r.melee_enchant == 5 {
            out.push((69, 60 * rr(rng, 10, 20)?));
        }
        if r.melee_enchant == 6 {
            out.push((31, 60 * rr(rng, 1, 4)?));
        }
        if r.melee_enchant == 8 {
            out.push((20, 60 * rr(rng, 5, 10)?));
        }
        if r.melee_enchant == 4 {
            out.push((72, 120));
        }
    }
    if r.catalyst_band != 0 {
        out.push((398, 300));
    }
    if item == 2330 && ri(rng, 2)? == 0 {
        out.push((31, 60 * rr(rng, 1, 4)?));
    }
    if item == 3352 {
        out.push((30, 60 * rr(rng, 4, 7)?));
    }
    if r.frost_burn != 0 {
        out.push((324, 60 * rr(rng, 5, 15)?));
    }
    if r.magma_stone != 0 {
        if ri(rng, 4)? == 0 {
            out.push((323, 360));
        } else if ri(rng, 2)? == 0 {
            out.push((323, 240));
        } else {
            out.push((323, 120));
        }
    }
    if item == 3211 {
        out.push((69, 60 * rr(rng, 5, 10)?));
    }
    if item == 5129 {
        out.push((120, 300));
    }
    match item {
        121 if ri(rng, 2)? == 0 => out.push((24, 180)),
        3823 if ri(rng, 4)? == 0 => out.push((323, 300)),
        5382 if ri(rng, 3)? == 0 => out.push((323, 300)),
        122 if ri(rng, 10)? == 0 => out.push((24, 180)),
        190 if ri(rng, 4)? == 0 => out.push((20, 420)),
        217 if ri(rng, 5)? == 0 => out.push((24, 180)),
        1123 => out.push((31, 120)),
        _ => {}
    }
    Ok(out)
}

/// `StatusToPlayerPvP(int type, int i)` (pristine 6618-6712), the draws in order.
fn player_target_plan(r: &PlayerRecord, item: i32, rng: &mut UnifiedRandom) -> Result<Plan, i32> {
    let mut out: Plan = Vec::new();
    if r.melee_enchant > 0 {
        if r.melee_enchant == 1 {
            out.push((70, 60 * rr(rng, 5, 10)?));
        }
        if r.melee_enchant == 2 {
            out.push((39, 60 * rr(rng, 3, 7)?));
        }
        if r.melee_enchant == 3 {
            out.push((24, 60 * rr(rng, 3, 7)?));
        }
        if r.melee_enchant == 5 {
            out.push((69, 60 * rr(rng, 10, 20)?));
        }
        if r.melee_enchant == 6 {
            out.push((31, 60 * rr(rng, 1, 4)?));
        }
        if r.melee_enchant == 8 {
            out.push((20, 60 * rr(rng, 5, 10)?));
        }
    }
    if r.frost_burn != 0 {
        out.push((324, 60 * rr(rng, 1, 8)?));
    }
    if r.magma_stone != 0 {
        if ri(rng, 7)? == 0 {
            out.push((323, 360));
        } else if ri(rng, 3)? == 0 {
            out.push((323, 120));
        } else {
            out.push((323, 60));
        }
    }
    if item == 5129 {
        out.push((120, 300));
    }
    match item {
        121 if ri(rng, 2)? == 0 => out.push((24, 180)),
        3823 if ri(rng, 4)? == 0 => out.push((323, 300)),
        5382 if ri(rng, 3)? == 0 => out.push((323, 300)),
        122 if ri(rng, 10)? == 0 => out.push((24, 180)),
        190 if ri(rng, 4)? == 0 => out.push((20, 420)),
        217 if ri(rng, 5)? == 0 => out.push((24, 180)),
        1123 => out.push((31, 120)),
        _ => {}
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_41_admits_its_three_entries() {
        for entry in [PLAYER_ENTRY_STATUS_FROM_NPC, PLAYER_ENTRY_STATUS_TO_NPC, PLAYER_ENTRY_STATUS_TO_PLAYER_PVP] {
            assert!(admits(entry), "entry {entry} is ported");
        }
        assert!(!admits(PLAYER_ENTRY_ON_HIT), "unit 42 is not this unit");
    }

    fn npc(t: i32, ai1: f32, net: i32) -> NpcPeer {
        let mut n = NpcPeer::default();
        n.npc_type = t;
        let mut ai = n.ai;
        ai[1] = ai1;
        n.ai = ai;
        n.net_id = net;
        n
    }

    #[test]
    fn a_plain_npc_draws_nothing_and_plans_nothing() {
        let r = PlayerRecord::default();
        let mut rng = UnifiedRandom::new(1);
        let before = rng.peek();
        let plan = npc_plan(&npc(0, 0.0, 0), &r, 0, &mut rng).unwrap();
        assert!(plan.is_empty());
        assert_eq!(rng.peek(), before, "no Main.rand draw for an NPC with no rule");
    }

    #[test]
    fn a_fixed_rule_plans_its_buff_without_a_draw() {
        let r = PlayerRecord::default();
        let mut rng = UnifiedRandom::new(1);
        let plan = npc_plan(&npc(525, 0.0, 0), &r, 0, &mut rng).unwrap();
        assert_eq!(plan, vec![(39, 240)]);
        let plan = npc_plan(&npc(527, 0.0, 0), &r, 0, &mut rng).unwrap();
        assert_eq!(plan, vec![(31, 840)]);
    }

    #[test]
    fn the_slime_item_roll_returns_after_one_buff() {
        let r = PlayerRecord::default();
        let mut rng = UnifiedRandom::new(7);
        let plan = npc_plan(&npc(1, 364.0, 0), &r, 0, &mut rng).unwrap();
        assert_eq!(plan.len(), 1, "the item block returns before the other rules");
        assert!(matches!(plan[0].0, 31 | 35 | 23 | 32 | 80 | 33 | 36));
    }

    #[test]
    fn the_call_ids_of_units_41_are_the_existing_buff_calls() {
        assert_eq!(PLAYER_CALL_NPC_ADD_BUFF, 604);
        assert_eq!(PLAYER_CALL_OTHER_PLAYER_ADD_BUFF, 603);
        assert_eq!(PLAYER_ENTRY_STATUS_FROM_NPC, 656);
    }
}
