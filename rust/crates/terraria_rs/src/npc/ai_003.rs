//! NPC AI style 3, `NPC.AI_003_Fighters` and `AI_003_Gnomes_ShouldTurnToStone` (pristine NPC.cs 56482..60992), as a
//! phase machine over the shared pump (npc.rs). Every walking fighter: zombies, skeletons, goblins, armored enemies and
//! the event enemies with ranged attacks.
//!
//! The method is split by pristine line range into submodules (ai_003/*.rs); each owns a block of phases:
//!   pre    (phases    0..)  56497..57691: the gnome, the per-type pre-blocks (466 .. 111)
//!   mid    (phases 1000..)  57692..58079: transforms, the stuck counter, 463/460/469/462/624, despawn and targeting
//!   walk   (phases 2000..)  58080..59525: the per-type walking speeds, lights, 415/258/425/427/426/185/428
//!   attack (phases 3000..)  59526..60523: 159, expert spit, wall-stick transforms, 243/251/386/389, the ranged block, 109
//!   tail   (phases 4000..)  60524..60991: ground probe, step-up, doors and jumps, the 120 teleport
//! Pristine `return` ends the call (DONE).
//!
//! Native: all simulation, `TargetClosest`, tile reads on the native grid, collision probes, and every `Main.rand` draw
//! that is not inside a host call. Host: dust, light and styled sounds (presentation ids 300..=313), legacy sounds
//! (SOUND), spawns, and the services 300..=320 for world facts and world-touching blocks (ids below; the C# side is
//! csharp/common/PortDiag/NpcStyle3.cs).
//!
//! Locals that survive a yield: extra[0] the flags `flag` (jump), `flag5`, `flag6`, `flag8` (bits F_*); per-block
//! values in scratch / scratch_f / extra[1..] as documented at their phases.

use super::*;

mod attack;
mod mid;
mod pre;
mod tail;
mod util;
mod walk;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 3 block, npc.rs).
pub const P_GNOME_DUST: i32 = npc_family_id(3, 0); // i1 dust-43 puffs (1, or 6 with the solid floor)
pub const P_586_FX: i32 = npc_family_id(3, 1); // i1 = 1 the alpha-255 burst; then the fade dusts and the Next(3) dust
pub const P_480_CHARGE: i32 = npc_family_id(3, 2); // i1 bit0 sound 4/17, bit1 the 228 dusts (f0 = num26); light
pub const P_480_GAZE_FX: i32 = npc_family_id(3, 3); // light + the Next(3)-gated 228 dust (f0 = num29)
pub const P_471_DUST: i32 = npc_family_id(3, 4); // the two 27 dusts around (f0, f1)
pub const P_415_DUST: i32 = npc_family_id(3, 5); // twenty 259 dusts
pub const P_428_DUST: i32 = npc_family_id(3, 6); // one 229 dust (type 428)
pub const P_427_DUST: i32 = npc_family_id(3, 7); // one 229 dust (type 427)
pub const P_590: i32 = npc_family_id(3, 8); // the whole type 590 torch block
pub const P_591: i32 = npc_family_id(3, 9); // the whole type 591 torch block
pub const P_120_TELE: i32 = npc_family_id(3, 10); // Item8 + the two 71 dust rings
pub const P_LIGHT: i32 = npc_family_id(3, 11); // AddLight for type i1 (277..280, 520, 525, 526, 527)
pub const P_425_DUST: i32 = npc_family_id(3, 12); // the Next(3)-gated 229 dust
pub const P_426_DUST: i32 = npc_family_id(3, 13); // the three dust blocks (draws in C#)

// Service ids.
pub const S_WIND: i32 = npc_family_id(3, 0); // bool = WorldGen.InAPlaceWithWind(position, width, height)
pub const S_GNOME_PLACE: i32 = npc_family_id(3, 1); // CanPlace/PlaceTile 567 at (i1, i2 - 1) and the kill; bool = placed
pub const S_PEER_LOCALAI: i32 = npc_family_id(3, 2); // Main.npc[i1].localAI[0] == 0 -> 1
pub const S_383_SPAWN: i32 = npc_family_id(3, 3); // the 384 spawn block (sets ai[2], localAI[0], the child's ai[0])
pub const S_KB: i32 = npc_family_id(3, 4); // knockBackResist = GetKnockbackMultiplier_ScaledByDifficulty(f0)
pub const S_480_GAZE: i32 = npc_family_id(3, 5); // the local player's petrification check (AddBuff 156)
pub const S_TRANSFORM: i32 = npc_family_id(3, 6); // Transform(i1, 0, 0, 0, 0, withReposition: i2 != 0)
pub const S_NOT_DISCOURAGED: i32 = npc_family_id(3, 7); // bool = DespawnEncouragement_AIStyle3_Fighters_NotDiscouraged
pub const S_463_BURST: i32 = npc_family_id(3, 8); // localAI[3] = 30 and the 498 volley (draws in C#)
pub const S_460_KB: i32 = npc_family_id(3, 9); // the type 460 knockBackResist (gravity + difficulty)
pub const S_GRAVITY: i32 = npc_family_id(3, 10); // float = NPC.gravity
pub const S_SEPARATE: i32 = npc_family_id(3, 11); // same-type overlap push of f0 on velocity (fresh positions)
pub const S_425_BURST: i32 = npc_family_id(3, 12); // the four 577 shots (chase + draws in C#)
pub const S_ATTACK_DAMAGE: i32 = npc_family_id(3, 13); // int = GetAttackDamage_ForProjectiles(f0, f1)
pub const S_WALL_STICK: i32 = npc_family_id(3, 14); // NPCCanStickToWalls(i1) && TryMove... -> Transform(i1, no reposition)
pub const S_PLAYER_FACTS: i32 = npc_family_id(3, 15); // int bits of Main.player[i1] (FACT_*)
pub const S_386_SPAWN: i32 = npc_family_id(3, 16); // the 387 spawn search (draws in C#)
pub const S_409_SPAWN: i32 = npc_family_id(3, 17); // NewNPC 410 at Center, velocity (f0, -6 + f1)
pub const S_109_BOMB: i32 = npc_family_id(3, 18); // projectile 75 at (f0, f1) with (f2, f3), timeLeft 300
pub const S_DOOR: i32 = npc_family_id(3, 19); // KillTile(fail) at (i1, i2), then the door/gate opening when i3
pub const S_120_TELEPORT: i32 = npc_family_id(3, 20); // AI_AttemptToFindTeleportSpot and the move

// S_PLAYER_FACTS bits.
pub const FACT_FROZEN: i32 = 1;
pub const FACT_GRAVEYARD: i32 = 2;
pub const FACT_UNBREAKABLE_WALLS: i32 = 4;
pub const FACT_STEALTH_ZERO: i32 = 8;

// extra[0] flag bits.
const F_JUMP: i32 = 1; // `flag`
const F5: i32 = 2; // `flag5`
const F6: i32 = 4; // `flag6`
const F8: i32 = 8; // `flag8`

const PH_DONE: u16 = 9999;
const MAX_ITERATIONS: u32 = 20000;

/// What a phase did: continue at a phase, yield a command and resume at a phase, or finish (pristine `return`).
pub(crate) enum Flow {
    Go(u16),
    Yield(u16, NpcCommand),
    Done,
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    if state.phase == 0 {
        // Pristine reaches AI_003_Fighters only through `aiStyle == 3` (and TargetClosest special-cases that style); the
        // host always passes the record's own style, so another record is a caller error.
        if state.record.ai_style != 3 {
            return Err(NPC_ERR_NOT_ADMITTED);
        }
        state.extra = [0; 8];
        state.scratch = [0; 4];
        state.scratch_f = [0.0; 4];
    }
    let mut iterations = 0u32;
    loop {
        iterations += 1;
        if iterations > MAX_ITERATIONS {
            return Err(NPC_ERR_BAD_STATE);
        }
        let phase = state.phase;
        let flow = match phase / 1000 {
            0 => pre::step(state, &mut host, ctx, rng)?,
            1 => mid::step(state, &mut host, ctx, rng)?,
            2 => walk::step(state, &mut host, ctx, rng)?,
            3 => attack::step(state, &mut host, ctx, rng)?,
            4 => tail::step(state, &mut host, ctx, rng)?,
            _ => return Err(NPC_ERR_BAD_STATE),
        };
        // Every resume phase takes the host answer; one left over means a phase did not expect it.
        if host.is_some() {
            return Err(NPC_ERR_BAD_STATE);
        }
        match flow {
            Flow::Go(next) => state.phase = next,
            Flow::Yield(next, c) => {
                state.phase = next;
                state.waiting = c.kind;
                return Ok(c);
            }
            Flow::Done => {
                state.phase = PH_DONE;
                state.waiting = NPC_CMD_DONE;
                return Ok(NpcCommand::new(NPC_CMD_DONE));
            }
        }
    }
}

#[cfg(test)]
mod tests;
