//! NPC AI style 7, `NPC.AI_007_TownEntities` and its helpers (pristine NPC.cs 53376..56420): town NPCs, town critters,
//! town pets and town slimes. Idle/wander/rest, door use, chatting pairs, sitting, fleeing danger, the four attack
//! kinds (throw, shoot, magic, swing), the nurse heal, the shimmer transformation.
//!
//! Native: the control flow, every `Main.rand` draw that is not inside a host call, the own-record arithmetic, the
//! movement (StepUp/StepDown on the native grid), the tile probes that are plain tile reads (doors, jump checks,
//! `Collision.SolidTiles`, `GetWaterLine`), the player-table checks and the constant `NPCID.Sets` tables.
//! Host: anything that reads other NPCs' fields the peer table lacks, world statics (downed flags, weather, party,
//! combat books), housing (`UpdateHomeTileState`, `FindGoodRestingSpot`, `TeleportToHome`, `QuickFindHome`), sitting,
//! doors, chat partners, attacks (projectiles, the swing strike loop), the shimmer landing, light and dust.
//!
//! Submodules: `head` (prelude to the state dispatch, and the shimmer state 25), `states` (the `ai[0]` machine),
//! `tail` (water, the social / attack selection, lights). The C# handlers are csharp/common/PortDiag/NpcStyle7.cs.
//!
//! Ids (style 7 block 700..=799):
//!   service 700  prelude: the stat / weather block through `UpdateSavedStates` (minus the 148/149 draw): the
//!                ShimmeredTownNPCs write, Andrew/Slimefors, defense and lifeMax scaling, the 142 strike, the 124
//!                projectile check, the critter Transform, the saved-state statics. int = bits (FLAG / FLAG2 / STOP /
//!                PARTY), float = num3 (attack-chance multiplier); num2 (damage multiplier) is kept host-side.
//!   service 701  `UpdateHomeTileState(i1 != 0, i2, i3)`.
//!   service 702  setup: `taxCollector` for 441, `AI_007_FindGoodRestingSpot(i1, i2)`, the talkNPC player scan (unless
//!                i3 = flag6), IsTileLoaded / tile 666 / tileDungeon at (i1, i2). int = (floorX + 1) | (floorY + 1) << 15,
//!                float = num8, bool bits = flag5 | loaded << 1 | tile666 << 2 | dungeon << 3.
//!   service 703  death: `HitEffect()` and, for 37/54, the legacy sound 15/0.
//!   service 704  old man: `UpdateHomeTileState(false, dungeonX, dungeonY)`; bool = `NPC.downedBoss3`.
//!   service 705  critter turn: `Player.FindClosest` + CanHit + `RollOnlyBadLuckExtreme(3000) == 0 || IsThisCenx()`.
//!   service 706  `TryAddingRepeatedBuff(120, 180)`.
//!   service 707  `AI_007_TownEntities_TeleportToHome(i1, i2)` (draws in C#).
//!   service 708  the danger scan (NPC loop, then the stinky-player loop unless i1 = flag5) with ranges f0 = num11,
//!                f1 = num10. int = flag16 | flag17 << 1 | flag18 << 2 | (num15 + 1) << 3 | (num16 + 1) << 12 |
//!                (num14 formula == 1) << 21; float = num19.
//!   service 709  `AI_007_TownEntities_GetWalkPrediction(i1, i2, i3 & 1, i3 & 2, i4, i5)`, then with i3 & 4
//!                `Collision.DrownCollision(position, width, height, 1f, true)`. int = keepwalking | avoidFalling << 1 |
//!                drown << 2.
//!   service 710  the chat partner `Main.npc[i1]` is released (ai 1, `120 + Next(120)`, direction i2).
//!   service 711  `AI_007_TryForcingSitting(i1, i2)` (draws in C#).
//!   service 712  `Collision.DrownCollision(position, width, height, 1f, true)` -> bool.
//!   service 713  the closeDoor block (CloseDoor / ShiftTallGate and their SendData).
//!   service 714  the door-open chain at (i1, i2) -> bool opened (sets closeDoor, doorX/Y, ai[1] += 80).
//!   service 715  `NPC.gravity` -> float.
//!   service 716  `Main.sittingManager.AddNPC(whoAmI, (i1, i2))`.
//!   service 717  player i1 is no longer a listener (CanBeTalkedTo, distance, CanHitLine) -> bool.
//!   service 718..721  the throw / shoot / heal / magic shots (aim, spread draws, NewProjectile, npcProj flags).
//!   service 722  the swing strike loop (GetSwingStats, StrikeNPCNoInteraction).
//!   service 723  the swing follow-up target: int = num87, bool = left of it.
//!   service 724  attack target pick: int = index, bool = left of it, float = DirectionTo(center).Y.
//!   service 725  the Dryad's ward scan -> bool.
//!   service 726  chat partner search (i1 = 3 or 16, i2 = duration; the 16 draws happen in C#).
//!   service 727  player pick for ai 6 / 18 / 7 (i1, duration i2, range i3).
//!   service 728  sitting spot check at (i1, i2) -> bool, int = direction from the chair's frameX.
//!   service 729  `Utils.PlotTileLine(Top, Bottom, width, SearchAvoidedByNPCs)` -> bit0, the interactable tile at
//!                `Center + (direction * 10, 0)` -> bit1.
//!   service 730  the nurse's patient scan: int = index, bool = left of it.
//!   service 731  `AI_007_TownEntities_Shimmer_TeleportToLandingSpot()`.
//!   service 732  the shimmer finish: SendData 56, `Teleport(position, 12)`, the particle, the achievement.
//!   presentation 700  shimmer: the light, i1 = 1 the dust (f0 = num5; draws in C#).
//!   presentation 701  shimmer: the three ShimmerBlock particles (draws in C#).
//!   presentation 702  `Lighting.AddLight(Center, GetMagicAuraColor())` (magic attack, f0 = num67; state 24).
//!   presentation 703  the 681 / 683 / 687 lights.

use super::*;

mod head;
mod states;
mod tail;
#[cfg(test)]
mod tests;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_PRELUDE: i32 = npc_family_id(7, 0);
pub const S_HOME: i32 = npc_family_id(7, 1);
pub const S_SETUP: i32 = npc_family_id(7, 2);
pub const S_DIE: i32 = npc_family_id(7, 3);
pub const S_OLD_MAN: i32 = npc_family_id(7, 4);
pub const S_CRITTER_TURN: i32 = npc_family_id(7, 5);
pub const S_BUFF_666: i32 = npc_family_id(7, 6);
pub const S_TELEPORT_HOME: i32 = npc_family_id(7, 7);
pub const S_DANGER: i32 = npc_family_id(7, 8);
pub const S_WALK_PREDICT: i32 = npc_family_id(7, 9);
pub const S_PARTNER_RELEASE: i32 = npc_family_id(7, 10);
pub const S_TRY_SIT: i32 = npc_family_id(7, 11);
pub const S_DROWN: i32 = npc_family_id(7, 12);
pub const S_CLOSE_DOOR: i32 = npc_family_id(7, 13);
pub const S_OPEN_DOOR: i32 = npc_family_id(7, 14);
pub const S_GRAVITY: i32 = npc_family_id(7, 15);
pub const S_SIT_ADD: i32 = npc_family_id(7, 16);
pub const S_LISTENER_LOST: i32 = npc_family_id(7, 17);
pub const S_FIRE_THROW: i32 = npc_family_id(7, 18);
pub const S_FIRE_SHOOT: i32 = npc_family_id(7, 19);
pub const S_FIRE_HEAL: i32 = npc_family_id(7, 20);
pub const S_FIRE_MAGIC: i32 = npc_family_id(7, 21);
pub const S_SWING: i32 = npc_family_id(7, 22);
pub const S_SWING_NEXT: i32 = npc_family_id(7, 23);
pub const S_PICK_TARGET: i32 = npc_family_id(7, 24);
pub const S_DRYAD_SCAN: i32 = npc_family_id(7, 25);
pub const S_CHAT_PARTNER: i32 = npc_family_id(7, 26);
pub const S_PLAYER_PICK: i32 = npc_family_id(7, 27);
pub const S_SIT_CHECK: i32 = npc_family_id(7, 28);
pub const S_PLOT_AVOIDED: i32 = npc_family_id(7, 29);
pub const S_NURSE_SCAN: i32 = npc_family_id(7, 30);
pub const S_SHIMMER_LAND: i32 = npc_family_id(7, 31);
pub const S_SHIMMER_DONE: i32 = npc_family_id(7, 32);
pub const P_SHIMMER_FX: i32 = npc_family_id(7, 0);
pub const P_SHIMMER_PARTICLES: i32 = npc_family_id(7, 1);
pub const P_AURA: i32 = npc_family_id(7, 2);
pub const P_LIGHTS: i32 = npc_family_id(7, 3);

// Prelude answer bits.
pub const PRE_FLAG: i32 = 1;
pub const PRE_FLAG2: i32 = 2;
pub const PRE_STOP: i32 = 4;
pub const PRE_PARTY: i32 = 8;

// Phases.
pub(super) mod ph {
    pub const START: u16 = 0;
    pub const PRELUDE: u16 = 1;
    pub const SETUP: u16 = 2;
    pub const AFTER_SETUP: u16 = 3;
    pub const DIE_END: u16 = 4;
    pub const OLD_MAN: u16 = 5;
    pub const OLD_MAN_B: u16 = 6;
    pub const MERCHANT: u16 = 7;
    pub const MERCHANT_B: u16 = 8;
    pub const ANGLER: u16 = 9;
    pub const ANGLER_B: u16 = 10;
    pub const CRITTER: u16 = 11;
    pub const CRITTER_B: u16 = 12;
    pub const LOADED: u16 = 13;
    pub const REST: u16 = 14;
    pub const DANGER: u16 = 15;
    pub const DANGER_B: u16 = 16;
    pub const FLEE: u16 = 17;
    pub const FLEE_WALK: u16 = 18;
    pub const FLEE_SET: u16 = 19;
    pub const STATE: u16 = 20;
    pub const IDLE: u16 = 21;
    pub const IDLE_PET: u16 = 22;
    pub const IDLE_WALK: u16 = 23;
    pub const IDLE_END: u16 = 24;
    pub const TALK_B: u16 = 25;
    pub const STAY_B: u16 = 26;
    pub const WALK: u16 = 30;
    pub const WALK_B: u16 = 31;
    pub const WALK_C: u16 = 32;
    pub const WALK_D: u16 = 33;
    pub const WALK_DOOR: u16 = 34;
    pub const WALK_STUCK: u16 = 36;
    pub const WALK_STUCK_B: u16 = 37;
    pub const SHIM: u16 = 40;
    pub const SHIM_B: u16 = 41;
    pub const SHIM_C: u16 = 42;
    pub const SHIM_D: u16 = 43;
    pub const ATK10: u16 = 50;
    pub const ATK10_B: u16 = 51;
    pub const ATK12: u16 = 52;
    pub const ATK12_B: u16 = 53;
    pub const ATK13: u16 = 54;
    pub const ATK13_B: u16 = 55;
    pub const ATK14: u16 = 56;
    pub const ATK14_B: u16 = 57;
    pub const ATK14_C: u16 = 58;
    pub const ATK15: u16 = 59;
    pub const TAIL: u16 = 60;
    pub const ATK15_B: u16 = 61;
    pub const ATK15_C: u16 = 62;
    pub const ATK24_B: u16 = 63;
    pub const SOCIAL: u16 = 65;
    pub const SIT_B: u16 = 66;
    pub const PLOT_B: u16 = 67;
    pub const NURSE: u16 = 70;
    pub const NURSE_B: u16 = 71;
    pub const ATTACK: u16 = 72;
    pub const ATTACK_SET: u16 = 73;
    pub const LIGHTS: u16 = 80;
    pub const END: u16 = 81;
}

// Bits of `L::bits` (extra[0]).
pub(super) mod b {
    pub const FLAG: u32 = 1 << 0;
    pub const FLAG2: u32 = 1 << 1;
    pub const PARTY: u32 = 1 << 2;
    pub const FLAG5: u32 = 1 << 3;
    pub const LOADED: u32 = 1 << 4;
    pub const TILE666: u32 = 1 << 5;
    pub const DUNGEON: u32 = 1 << 6;
    pub const F16: u32 = 1 << 7;
    pub const F17: u32 = 1 << 8;
    pub const F18: u32 = 1 << 9;
    pub const N14_POS: u32 = 1 << 10;
    pub const F22: u32 = 1 << 11;
    pub const F32: u32 = 1 << 16;
    pub const F30: u32 = 1 << 18;
    pub const F31: u32 = 1 << 19;
}

/// The locals of `AI_007_TownEntities` that survive yields, kept in the state slots.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct L {
    pub bits: u32,
    pub num6: i32,
    pub num7: i32,
    pub floor_x: i32,
    pub floor_y: i32,
    pub num8: i32,
    pub num14: i32,
    pub num15: i32,
    pub num16: i32,
    pub num3: f32,
    pub num19: f32,
    /// Per-block temporaries (tile coordinates, the attack kind, a loop value).
    pub t: [i32; 4],
    pub tf: [f32; 2],
}

impl L {
    pub fn load(s: &NpcAiState) -> Self {
        let e = s.extra;
        let sc = s.scratch;
        let sf = s.scratch_f;
        L {
            bits: e[0] as u32,
            num6: e[1],
            num7: e[2],
            floor_x: e[3],
            floor_y: e[4],
            num8: e[5] & 0xff,
            num14: (e[5] >> 8) & 0xff,
            num15: (e[7] & 0xffff) - 1,
            num16: ((e[7] >> 16) & 0xffff) - 1,
            num3: sf[0],
            num19: sf[1],
            t: [e[6], sc[1], sc[2], sc[3]],
            tf: [sf[2], sf[3]],
        }
        .fix_signs()
    }

    fn fix_signs(mut self) -> Self {
        // num8 and num14 are -1, 0 or 1, stored as bytes.
        self.num8 = self.num8 as u8 as i8 as i32;
        self.num14 = self.num14 as u8 as i8 as i32;
        self
    }

    pub fn store(&self, s: &mut NpcAiState) {
        s.extra = [
            self.bits as i32,
            self.num6,
            self.num7,
            self.floor_x,
            self.floor_y,
            (self.num8 as i8 as u8 as i32) | ((self.num14 as i8 as u8 as i32) << 8),
            self.t[0],
            ((self.num15 + 1) & 0xffff) | (((self.num16 + 1) & 0xffff) << 16),
        ];
        s.scratch = [s.scratch[0], self.t[1], self.t[2], self.t[3]];
        s.scratch_f = [self.num3, self.num19, self.tf[0], self.tf[1]];
    }

    pub fn has(&self, bit: u32) -> bool {
        self.bits & bit != 0
    }

    pub fn set(&mut self, bit: u32, on: bool) {
        if on {
            self.bits |= bit;
        } else {
            self.bits &= !bit;
        }
    }
}

/// What a phase does next.
pub(super) enum Flow {
    Go(u16),
    Yield(u16, NpcCommand),
    Done,
}

pub(super) fn svc(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    for (i, v) in ints.iter().enumerate().take(7) {
        c.ints[i + 1] = *v;
    }
    for (i, v) in floats.iter().enumerate().take(8) {
        c.floats[i] = *v;
    }
    c
}

pub(super) fn pres(id: i32, ints: &[i32], floats: &[f32]) -> NpcCommand {
    let mut c = svc(id, ints, floats);
    c.kind = NPC_CMD_PRESENTATION;
    c
}

pub(super) fn next_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}

pub(super) fn next_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

pub(super) fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

pub(super) fn dir_int(b: bool) -> i32 {
    if b {
        1
    } else {
        -1
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// NPCID.Sets tables (pristine ID/NPCID.cs 4446..4865), constant for the session.

pub(super) fn town_critter(t: i32) -> bool {
    matches!(
        t,
        46 | 148 | 149 | 230 | 299 | 300 | 303 | 337 | 361 | 362 | 364 | 366 | 367 | 443 | 445 | 447 | 538 | 539 | 540 | 583 | 584 | 585 | 592 | 593 | 602 | 607 | 608 | 610 | 616 | 617 | 625 | 626 | 627 | 639..=652 | 687 | 688
    )
}

pub(super) fn is_town_slime(t: i32) -> bool {
    matches!(t, 670 | 678..=684)
}

pub(super) fn is_town_pet(t: i32) -> bool {
    matches!(t, 637 | 638 | 656 | 670 | 678..=684)
}

pub(super) fn critter_can_turn(t: i32) -> bool {
    matches!(t, 639..=645 | 299 | 539 | 538)
}

/// Pairs (type, value) of an `IntSet`.
fn int_set(pairs: &[(i32, i32)], default: i32, t: i32) -> i32 {
    pairs.iter().find(|(k, _)| *k == t).map(|(_, v)| *v).unwrap_or(default)
}

const PETS_AND_SLIMES: [i32; 11] = [638, 637, 656, 670, 678, 679, 680, 681, 682, 683, 684];

pub(super) fn danger_detect_range(t: i32) -> i32 {
    if PETS_AND_SLIMES.contains(&t) {
        return 250;
    }
    int_set(
        &[
            (38, 300), (17, 320), (107, 300), (19, 900), (22, 700), (124, 800), (228, 800), (178, 900), (18, 300), (229, 1000), (209, 1000),
            (54, 700), (108, 700), (160, 700), (20, 1200), (369, 300), (453, 300), (368, 900), (207, 60), (227, 800), (208, 400), (142, 500),
            (441, 50), (353, 60), (633, 100), (550, 120), (588, 120), (663, 700),
        ],
        -1,
        t,
    )
}

pub(super) fn attack_time(t: i32) -> i32 {
    if PETS_AND_SLIMES.contains(&t) {
        return -1;
    }
    int_set(
        &[
            (38, 34), (17, 34), (107, 60), (19, 40), (22, 30), (124, 34), (228, 40), (178, 24), (18, 34), (229, 60), (209, 60), (54, 60),
            (108, 30), (160, 60), (20, 600), (369, 34), (453, 34), (368, 60), (207, 15), (227, 60), (208, 34), (142, 34), (441, 15), (353, 12),
            (633, 12), (550, 34), (588, 20), (663, 60),
        ],
        -1,
        t,
    )
}

pub(super) fn attack_average_chance(t: i32) -> i32 {
    if PETS_AND_SLIMES.contains(&t) {
        return 1;
    }
    int_set(
        &[
            (38, 40), (17, 30), (107, 60), (19, 30), (22, 30), (124, 30), (228, 50), (178, 50), (18, 60), (229, 40), (209, 30), (54, 30),
            (108, 30), (160, 60), (20, 60), (369, 50), (453, 30), (368, 40), (207, 1), (227, 30), (208, 50), (142, 50), (441, 1), (353, 1),
            (633, 1), (550, 40), (588, 20), (663, 1),
        ],
        1,
        t,
    )
}

pub(super) fn attack_type(t: i32) -> i32 {
    if PETS_AND_SLIMES.contains(&t) {
        return -1;
    }
    int_set(
        &[
            (38, 0), (17, 0), (107, 0), (19, 1), (22, 1), (124, 0), (228, 1), (178, 1), (18, 0), (229, 1), (209, 1), (54, 2), (108, 2), (160, 2),
            (20, 2), (369, 0), (453, 0), (368, 1), (207, 3), (227, 1), (208, 0), (142, 0), (441, 3), (353, 3), (633, 0), (550, 0), (588, 0),
            (663, 2),
        ],
        -1,
        t,
    )
}

pub(super) fn pretty_safe(t: i32) -> i32 {
    int_set(&[(19, 300), (22, 200), (124, 200), (228, 300), (178, 300), (229, 300), (209, 300), (54, 100), (108, 100), (160, 100), (20, 200), (368, 200), (227, 200)], -1, t)
}

// ---------------------------------------------------------------------------------------------------------------------
// Native tile probes.

/// `Framing.GetTileSafely(x, y)`; an absent or out-of-range tile is a fresh empty tile.
pub(super) fn tile_safely(x: i32, y: i32) -> Result<crate::tile_grid::GolfCell, i32> {
    Ok(crate::tile_grid::projectile_golf_cell(x, y)?.unwrap_or_default())
}

/// `Collision.SolidTiles(startX, endX, startY, endY)`.
pub(super) fn solid_tiles(input: &NpcAiInput, sx: i32, ex: i32, sy: i32, ey: i32) -> Result<bool, i32> {
    if sx < 0 || ex >= input.max_tiles_x || sy < 0 || ey >= input.max_tiles_y - 40 {
        return Ok(true);
    }
    for i in sx..ex + 1 {
        for j in sy..ey + 1 {
            let Some(c) = crate::tile_grid::projectile_golf_cell(i, j)? else {
                return Ok(false);
            };
            if c.nactive && c.solid && !c.solid_top {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// `Collision.SolidTilesVersatile`.
pub(super) fn solid_tiles_versatile(input: &NpcAiInput, mut sx: i32, mut ex: i32, mut sy: i32, mut ey: i32) -> Result<bool, i32> {
    if sx > ex {
        std::mem::swap(&mut sx, &mut ex);
    }
    if sy > ey {
        std::mem::swap(&mut sy, &mut ey);
    }
    solid_tiles(input, sx, ex, sy, ey)
}

/// `Collision.GetWaterLine(X, Y, out waterLineHeight)`.
pub(super) fn get_water_line(input: &NpcAiInput, x: i32, y: i32) -> Result<Option<f32>, i32> {
    if x < 10 || x >= input.max_tiles_x - 10 || y < 10 || y >= input.max_tiles_y - 10 {
        return Ok(None);
    }
    let liq = |yy: i32| -> Result<i32, i32> { Ok(crate::tile_grid::projectile_tile_liquid(x, yy)?.1 as i32) };
    if liq(y - 2)? > 0 {
        return Ok(None);
    }
    for (row, base) in [(y - 1, y), (y, y + 1), (y + 1, y + 2)] {
        let l = liq(row)?;
        if l > 0 {
            let mut h = (base * 16) as f32;
            h -= (l / 16) as f32;
            return Ok(Some(h));
        }
    }
    Ok(None)
}

// ---------------------------------------------------------------------------------------------------------------------
// Own-record helpers.

/// `NPC.isLikeATownNPC`.
pub(super) fn like_town(r: &NpcRecord) -> bool {
    r.npc_type == 453 || r.town_npc != 0
}

/// `AI_007_TownEntities_IsInAGoodRestingSpot`.
pub(super) fn good_resting_spot(r: &NpcRecord, input: &NpcAiInput, tx: i32, ty: i32, rx: i32, ry: i32) -> bool {
    if input.day_time == 0 && r.ai[0] == 5.0 {
        return (tx - rx).abs() <= 7 && (ty - ry).abs() <= 7;
    }
    let t = r.npc_type;
    if (t == 361 || t == 445 || t == 687) && r.wet != 0 {
        return false;
    }
    tx == rx && ty == ry
}

/// `AI_007_AttemptToPlayIdleAnimationsForPets`.
pub(super) fn pet_idle(r: &mut NpcRecord, input: &NpcAiInput, rng: &mut UnifiedRandom, chance: i32) -> Result<(), i32> {
    if r.velocity_x == 0.0 && input.net_mode != 1 && next_max(rng, chance)? == 0 {
        let t = r.npc_type;
        let mut num = 3;
        if t == 638 {
            num = 2;
        }
        if is_town_slime(t) {
            num = 0;
        }
        r.ai[0] = if num == 0 { 20.0 } else { next_range(rng, 20, 20 + num)? as f32 };
        r.ai[1] = (200 + next_max(rng, 300)?) as f32;
        if r.ai[0] == 20.0 && t == 637 {
            r.ai[1] = (500 + next_max(rng, 200)?) as f32;
        }
        if r.ai[0] == 21.0 && t == 638 {
            r.ai[1] = (100 + next_max(rng, 100)?) as f32;
        }
        if r.ai[0] == 22.0 && t == 656 {
            r.ai[1] = (200 + next_max(rng, 200)?) as f32;
        }
        if r.ai[0] == 20.0 && is_town_slime(t) {
            r.ai[1] = (180 + next_max(rng, 240)?) as f32;
        }
        r.ai[2] = 0.0;
        r.local_ai[3] = 0.0;
        r.net_update = 1;
    }
    Ok(())
}

/// The tile column the walk probes look at: `((position.X + width / 2 + 15 * direction) / 16, (position.Y + height -
/// 16) / 16)`.
pub(super) fn probe_tile(r: &NpcRecord) -> (i32, i32) {
    let x = ((r.position_x + (r.width / 2) as f32 + (15 * r.direction) as f32) / 16.0) as i32;
    let y = ((r.position_y + r.height as f32 - 16.0) / 16.0) as i32;
    (x, y)
}

// ---------------------------------------------------------------------------------------------------------------------
// The pump.

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == ph::START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let mut answer = host.copied();
    let mut l = if state.phase == ph::START { L::default() } else { L::load(state) };
    let mut phase = state.phase;
    let mut guard = 0;
    loop {
        guard += 1;
        if guard > 256 {
            return Err(NPC_ERR_BAD_STATE);
        }
        let ans = answer.take();
        let flow = match phase {
            ph::START..=ph::STATE => head::step(phase, state, &mut l, ans, ctx, rng)?,
            ph::SHIM..=ph::SHIM_D => head::step(phase, state, &mut l, ans, ctx, rng)?,
            ph::IDLE..=ph::WALK_STUCK_B | ph::ATK10..=ph::ATK14_C | ph::ATK15 | ph::ATK15_B | ph::ATK15_C | ph::ATK24_B => states::step(phase, state, &mut l, ans, ctx, rng)?,
            ph::TAIL | ph::SOCIAL..=ph::END => tail::step(phase, state, &mut l, ans, ctx, rng)?,
            _ => return Err(NPC_ERR_BAD_STATE),
        };
        match flow {
            Flow::Go(p) => phase = p,
            Flow::Yield(p, c) => {
                l.store(state);
                state.phase = p;
                state.waiting = c.kind;
                return Ok(c);
            }
            Flow::Done => {
                l.store(state);
                state.phase = ph::END;
                state.waiting = NPC_CMD_DONE;
                return Ok(NpcCommand::new(NPC_CMD_DONE));
            }
        }
    }
}
