//! ABI 32 unit 2 `body_b`: segment B of `Player.Update(int i)` (entry 16), phases 1000..=1999. **Ported** (the entry is
//! admitted when units 1..=5 all set `ADMITTED`).
//!
//! Source: pristine Player.cs 25672-26497: `bool flag9 = pStone` .. ResetEffects / UpdateDyes / buffs / equips / armor
//! sets (CALLs), merman / werewolf, stealth (3106, shroomite, vortex), stat caps, debuff speed factors, regen (CALLs), run
//! speeds, UpdateJumpHeight (CALL), rope and pulley prelude, grapple count, brain of gravity, forced gravity.
//! Ends with `body::segment_next(state, SEGMENT_C)` (see `player/body.rs`).
//!
//! Locals across yields: `flag9` = `locals[16]`, `flag10` = `locals[17]` (this segment's block); loop indices, the
//! scene-metric bits, the vortex `flag11` and the pulley locals (`num31`, `num32`, `flag12`, `num33`, `flag14`, `num35`,
//! `y2`) live in `scratch` / `scratch_f` (cleared at the hand-over).
//!
//! Draws (native, in pristine order): vortex stealth `Main.rand.Next(2)` twice (the dust bodies with their own draws are
//! presentations), chlorophyte spore `Main.rand.Next(60)` (the spore body with its draws is a presentation).
//!
//! Ids: presentation and service `player_unit_id(2, 0..=999)` = 202000..=202999; the C# host side is
//! `csharp/common/PortDiag/PlayerUnit2BodyB.cs` (`PresentationUnit2` / `ServiceUnit2`).
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 202000 | service      | local-player scene facts: int_value bits 0 ZoneWaterCandle, 1 ZonePeaceCandle, 2 ZoneShadowCandle, 3 HasCampfire, 4 HasCatBast, 5 HasStarInBottle, 6 HasHeartLantern, 7 HasSunflower, 8 hasBanner (`Player.SceneMetrics`), 9 `ZoneSandstorm` (a `zone3` BitsByte bit, not in the record) |
//! | 202001 | service      | gem scan (pristine 25850-25862): `ownedLargeGems = 0`, the inventory loop (`TurnToAir`, `gem`, `ownedLargeGems`); native has set `gem = -1`, `gemCount = 0` |
//! | 202002 | service      | the `i == Main.myPlayer` achievements block (25865-25881) |
//! | 202003 | service      | `DD2Event.FindArenaHitbox()`; bool_value = `DD2Event.ShouldBlockBuilding(Center)` |
//! | 202004 | service      | `movementAbilitiesCache.CopyFrom(this)` (i1 = 1) / `PasteInto(this)` (i1 = 0) (a struct with private fields) |
//! | 202005 | service      | bool_value = `WorldGen.IsRope(i1, i2)` |
//! | 202006 | service      | `Main.cameraX = Main.cameraX + f0 - (float)i1` (the pulley rope hop of the local player) |
//! | 202007 | service      | int_value = `NPC.brainOfGravity` |
//! | 202100 | presentation | vortex stealth dust 229 (the body of the first `if (Main.rand.Next(2) == 0)`, its draws included) |
//! | 202101 | presentation | vortex stealth dust 240 (the second one) |
//! | 202102 | presentation | chlorophyte spore cloud particle (the body after `Main.rand.Next(60) == 0`, its draws included) |
//!
//! Notes: `Item.potionDelay` / `restorationDelay` / `mushroomDelay` are statics pristine never writes (3600, 2700, 1800);
//! `ItemID.Sets.BonusMeleeSpeedMultiplier` is a four-entry table, written out here. The two
//! `WorldGen.IsRope(num34, num32 -/+ 1)` checks in the pulley hop are skipped: both branches assign the same `y2`
//! and `IsRope` has no side effects; the `Main.tile[..] == null` fills have no native meaning.

use super::body::{segment_next, SEGMENT_C};
use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = true;

pub const S_SCENE: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 0);
pub const S_GEM_SCAN: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 1);
pub const S_ACHIEVEMENTS: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 2);
pub const S_DD2_BLOCK_BUILDING: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 3);
pub const S_MOVEMENT_CACHE: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 4);
pub const S_IS_ROPE: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 5);
pub const S_CAMERA_X: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 6);
pub const S_BRAIN_OF_GRAVITY: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 7);
pub const P_VORTEX_DUST_A: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 100);
pub const P_VORTEX_DUST_B: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 101);
pub const P_SPORE_CLOUD: i32 = player_unit_id(PLAYER_UNIT_BODY_B, 102);

/// `flag9` (pristine 25672): `pStone` before ResetEffects.
const L_FLAG9: usize = 16;
/// `flag10` (pristine 25771): wet, not lava, no slime mount.
const L_FLAG10: usize = 17;

/// `Item.potionDelay`, `Item.restorationDelay`, `Item.mushroomDelay` (statics, never written by pristine).
const ITEM_POTION_DELAY: i32 = 3600;
const ITEM_RESTORATION_DELAY: i32 = 2700;
const ITEM_MUSHROOM_DELAY: i32 = 1800;
/// `Player.PhilosopherStoneDurationMultiplier`.
const PSTONE_MULT: f32 = 0.75;
/// `Main.maxNPCs`.
const MAX_NPCS: i32 = 200;

/// The candle / scene buffs (pristine 25713-25752) in order: (scene bit, buff type).
const SCENE_BUFFS: [(i32, i32); 10] = [(0, 86), (1, 157), (2, 350), (3, 87), (4, 215), (5, 158), (6, 89), (7, 146), (8, 147), (9, 194)];
const SCENE_SANDSTORM_BIT: i32 = 9;

// Phases.
const P_START: u16 = 1000;
const P_RESET_EFFECTS: u16 = 1001;
const P_UPDATE_DYES: u16 = 1002;
const P_AFK: u16 = 1003;
const P_SCENE_ANSWER: u16 = 1004;
const P_SCENE_LOOP: u16 = 1005;
const P_BUFF_IMMUNE: u16 = 1010;
const P_UPDATE_BUFFS: u16 = 1011;
const P_PET: u16 = 1012;
const P_PET_LIGHT: u16 = 1013;
const P_OPERATING: u16 = 1014;
const P_MERMAN: u16 = 1015;
const P_WEREWOLF: u16 = 1016;
const P_WOLF_RESET: u16 = 1017;
const P_DEL_EXPIRED: u16 = 1018;
const P_ARMOR: u16 = 1019;
const P_EQUIPS: u16 = 1020;
const P_SUN_SCORCH: u16 = 1021;
const P_WALL_SCAN: u16 = 1022;
const P_DISCOUNT: u16 = 1023;
const P_BOOSTERS: u16 = 1024;
const P_LUCK: u16 = 1025;
const P_SHIMMER_HELPER: u16 = 1026;
const P_STOOL: u16 = 1027;
const P_PORTAL: u16 = 1028;
const P_GEMS: u16 = 1029;
const P_ARMOR_LIGHTS: u16 = 1030;
const P_ARMOR_SETS: u16 = 1031;
const P_ACHIEVEMENTS: u16 = 1032;
const P_SHADOW_DODGE: u16 = 1033;
const P_TURRETS: u16 = 1034;
const P_TURRETS_OLD: u16 = 1035;
const P_STEALTH: u16 = 1036;
const P_STEALTH_3106_TAIL: u16 = 1040;
const P_STEALTH_SHROOMITE_TAIL: u16 = 1041;
const P_STEALTH_VORTEX_TAIL: u16 = 1042;
const P_VORTEX_DUST_1: u16 = 1043;
const P_VORTEX_DUST_2: u16 = 1044;
const P_STATS: u16 = 1050;
const P_DD2_ANSWER: u16 = 1051;
const P_PICK_SPEED: u16 = 1052;
const P_LIFE_REGEN: u16 = 1053;
const P_SPORE: u16 = 1054;
const P_MANA_REGEN: u16 = 1055;
const P_RUN_SPEEDS: u16 = 1056;
const P_DEL_IMMUNE_START: u16 = 1057;
const P_DEL_IMMUNE: u16 = 1058;
const P_ARMOR_DEBUFFS: u16 = 1059;
const P_DOUBLE_JUMPS: u16 = 1060;
const P_CARPET: u16 = 1061;
const P_PETTING: u16 = 1062;
const P_SITTING: u16 = 1063;
const P_SLEEPING: u16 = 1064;
const P_EYE_HELPER: u16 = 1065;
/// The resume phases of the inline sitting and sleeping updates (`u62_helpers`): base + the helper's sub-phase.
const SIT_BASE: u16 = 1900;
const SLP_BASE: u16 = 1920;
const P_PULLEY: u16 = 1066;
const P_PULLEY_DIR: u16 = 1070;
const P_PULLEY_FORWARD: u16 = 1071;
const P_PULLEY_HOP: u16 = 1072;
const P_PULLEY_HOP_PLACE: u16 = 1073;
const P_PULLEY_RELEASE: u16 = 1074;
const P_PULLEY_TAIL: u16 = 1075;
const P_GRAVITY: u16 = 1090;
const P_BRAIN_ANSWER: u16 = 1091;
/// Plan 72 10b-8 last stop: DoUnbreakableWallScan(force) native (was CALL 80): the scan's answer, the broadcast.
const P_WALL_ANSWER: u16 = 1095;
const P_WALL_BROADCAST: u16 = 1096;

/// One step of the segment: continue at a phase, yield a command (resume at a phase) or hand over.
enum Step {
    Next(u16),
    Yield(u16, PlayerCommand),
    /// A command a nested entry (`nested.rs`) already left the state ready for: returned as it is, no phase set.
    Raw(PlayerCommand),
    HandOver,
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    // A state inside a nested entry (plan 72 10b-8, `nested.rs`) is not this unit's.
    if let Some(r) = super::nested::intercept(state, host, ctx, rng) {
        return r;
    }
    if let Some(h) = host {
        if { h.status } != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    let mut host = host;
    for _ in 0..512 {
        let h = host.take();
        match step(state, h, ctx, rng)? {
            Step::Next(phase) => state.phase = phase,
            Step::Yield(phase, c) => return yield_at(state, phase, c),
            Step::Raw(c) => return Ok(c),
            Step::HandOver => return segment_next(state, SEGMENT_C),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

fn helper_step(s: super::u62_helpers::HStep, base: u16, next: u16) -> Step {
    match s {
        super::u62_helpers::HStep::Done => Step::Next(next),
        super::u62_helpers::HStep::Yield(sub, c) => Step::Yield(base + sub, c),
    }
}

fn b(v: u8) -> bool {
    v != 0
}

fn call_i(id: i32, i1: i32) -> PlayerCommand {
    let mut c = call(id);
    c.ints[1] = i1;
    c
}

fn add_buff(kind: i32, time: i32) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_ADD_BUFF);
    c.ints[1] = kind;
    c.ints[2] = time;
    c.ints[3] = 0;
    c
}

/// `NetMessage.SendData(84, -1, -1, null, whoAmI)` (stealth sync).
fn net_stealth(who: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = 84;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = who;
    c
}

fn service_ii(id: i32, i1: i32, i2: i32) -> PlayerCommand {
    let mut c = service(id);
    c.ints[1] = i1;
    c.ints[2] = i2;
    c
}

/// `ItemID.Sets.BonusMeleeSpeedMultiplier[type]` (pristine ItemID.cs 1168).
fn bonus_melee_speed_multiplier(item_type: i32) -> f32 {
    match item_type {
        1827 => 0.5,
        3013 => 0.25,
        3106 => 0.33,
        757 => 0.75,
        _ => 1.0,
    }
}

/// `Utils.GetLerpValue(from, to, t, clamped: true)`.
fn get_lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
    if from < to {
        if t < from {
            return 0.0;
        }
        if t > to {
            return 1.0;
        }
    } else {
        if t < to {
            return 1.0;
        }
        if t > from {
            return 0.0;
        }
    }
    (t - from) / (to - from)
}

/// `Utils.Remap(float ..., clamped: true)` = `MathHelper.Lerp(toMin, toMax, GetLerpValue(fromMin, fromMax, value, true))`.
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = get_lerp_value_clamped(from_min, from_max, value);
    to_min + (to_max - to_min) * t
}

/// `Player.CCed`.
fn cced(r: &PlayerRecord) -> bool {
    b(r.frozen) || b(r.webbed) || b(r.stoned)
}

fn step(state: &mut PlayerState, h: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<Step, i32> {
    let i = { state.args.ints }[0];
    let my = ctx.input.my_player;
    let f = state.facts;
    let r = &mut state.record;
    Ok(match state.phase {
        P_START => {
            if h.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let flag9 = b(r.p_stone);
            state.locals[L_FLAG9] = flag9 as i32;
            r.potion_delay_time = ITEM_POTION_DELAY;
            r.restoration_delay_time = ITEM_RESTORATION_DELAY;
            r.mushroom_delay_time = ITEM_MUSHROOM_DELAY;
            if b(r.p_stone) {
                r.potion_delay_time = (r.potion_delay_time as f32 * PSTONE_MULT) as i32;
                r.restoration_delay_time = (r.restoration_delay_time as f32 * PSTONE_MULT) as i32;
                r.mushroom_delay_time = (r.mushroom_delay_time as f32 * PSTONE_MULT) as i32;
            }
            if r.yoraiz0r_eye > 0 {
                match super::u59_visuals::inline_presentation(PLAYER_ENTRY_YORAIZ0R_EYE, r, &f, ctx.input) {
                    Some(c) => Step::Yield(P_RESET_EFFECTS, c),
                    None => Step::Next(P_RESET_EFFECTS),
                }
            } else {
                Step::Next(P_RESET_EFFECTS)
            }
        }
        P_RESET_EFFECTS => Step::Yield(P_UPDATE_DYES, call(PLAYER_CALL_RESET_EFFECTS)),
        P_UPDATE_DYES => Step::Yield(P_AFK, call(PLAYER_CALL_UPDATE_DYES)),
        P_AFK => {
            if f.helper(PLAYER_HELPER_GOD_MODE) {
                r.creative_god_mode = 1;
            }
            let standing_still = (r.velocity_x.abs() as f64) < 0.05 && (r.velocity_y.abs() as f64) < 0.05;
            if standing_still
                && (r.item_animation == 0 || f.held(PLAYER_HELD_IS_A_KITE))
                && !b(r.control_up)
                && !b(r.control_down)
                && !b(r.control_left)
                && !b(r.control_right)
                && !b(r.control_jump)
                && !b(r.control_torch)
            {
                r.afk_counter = r.afk_counter.wrapping_add(1);
                r.afk_counter_for_kiting = r.afk_counter_for_kiting.wrapping_add(1);
            } else {
                r.afk_counter = 0;
                r.afk_counter_for_kiting = 0;
            }
            if i == r.who_am_i && !ctx.input.has(PLAYER_WORLD_MOUSE_ITEM_AIR) {
                r.afk_counter_for_kiting = 0;
            }
            if f.helper(PLAYER_HELPER_PETTING) || f.helper(PLAYER_HELPER_SITTING) || f.helper(PLAYER_HELPER_SLEEPING) {
                r.afk_counter_for_kiting = 0;
            }
            r.melee_crit = r.melee_crit.wrapping_add(f.held_crit);
            r.magic_crit = r.magic_crit.wrapping_add(f.held_crit);
            r.ranged_crit = r.ranged_crit.wrapping_add(f.held_crit);
            if r.who_am_i == my {
                Step::Yield(P_SCENE_ANSWER, service(S_SCENE))
            } else {
                Step::Next(P_BUFF_IMMUNE)
            }
        }
        P_SCENE_ANSWER => {
            let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
            state.scratch[0] = h.int_value;
            state.scratch[1] = 0;
            Step::Next(P_SCENE_LOOP)
        }
        P_SCENE_LOOP => {
            let bits = state.scratch[0];
            let mut k = state.scratch[1].max(0) as usize;
            let mut out = Step::Next(P_BUFF_IMMUNE);
            while k < SCENE_BUFFS.len() {
                let (bit, buff) = SCENE_BUFFS[k];
                k += 1;
                let mut on = bits & (1 << bit) != 0;
                if bit == SCENE_SANDSTORM_BIT {
                    on = !b(r.behind_back_wall) && on;
                }
                if on {
                    out = Step::Yield(P_SCENE_LOOP, add_buff(buff, 2));
                    break;
                }
            }
            state.scratch[1] = k as i32;
            out
        }
        P_BUFF_IMMUNE => {
            // `for (j < BuffID.Count) buffImmune[j] = false`: every bit of the record's set (bits past the count are 0).
            let mut words = r.buff_immune;
            words.fill(0);
            r.buff_immune = words;
            Step::Yield(P_UPDATE_BUFFS, call_i(PLAYER_CALL_UPDATE_PROJECTILE_CACHES, i))
        }
        P_UPDATE_BUFFS => Step::Yield(P_PET, call_i(PLAYER_CALL_UPDATE_BUFFS, i)),
        P_PET => {
            if r.who_am_i == my {
                if !b(r.on_fire) && !b(r.poisoned) {
                    r.trap_debuff_source = 0;
                }
                Step::Yield(P_PET_LIGHT, call_i(PLAYER_CALL_UPDATE_PET, i))
            } else {
                Step::Next(P_MERMAN)
            }
        }
        P_PET_LIGHT => Step::Yield(P_OPERATING, call_i(PLAYER_CALL_UPDATE_PET_LIGHT, i)),
        P_OPERATING => {
            r.is_operating_another_entity = (r.owned_projectile_count(1020) > 0 || r.owned_projectile_count(1105) > 0) as u8;
            Step::Next(P_MERMAN)
        }
        P_MERMAN => {
            let flag10 = b(r.wet) && !b(r.lava_wet) && (!f.mount_active() || !f.mount(PLAYER_MOUNT_SLIME));
            state.locals[L_FLAG10] = flag10 as i32;
            if b(r.acc_merman) & flag10 {
                r.release_jump = 1;
                r.wings = 0;
                r.merman = 1;
                r.acc_flipper = 1;
                Step::Yield(P_WEREWOLF, add_buff(34, 2))
            } else {
                r.merman = 0;
                Step::Next(P_WEREWOLF)
            }
        }
        P_WEREWOLF => {
            let flag10 = state.locals[L_FLAG10] != 0;
            if !flag10 && b(r.force_werewolf) {
                r.force_merman = 0;
            }
            if b(r.force_merman) & flag10 {
                r.wings = 0;
            }
            r.acc_merman = 0;
            r.hide_merman = 0;
            r.force_merman = 0;
            if b(r.wolf_acc) && !b(r.merman) && !ctx.input.has(PLAYER_WORLD_DAY_TIME) && !b(r.were_wolf) {
                Step::Yield(P_WOLF_RESET, add_buff(28, 60))
            } else {
                Step::Next(P_WOLF_RESET)
            }
        }
        P_WOLF_RESET => {
            r.wolf_acc = 0;
            r.hide_wolf = 0;
            r.force_werewolf = 0;
            if r.who_am_i == my {
                state.scratch[2] = 0;
                Step::Next(P_DEL_EXPIRED)
            } else {
                Step::Next(P_ARMOR)
            }
        }
        P_DEL_EXPIRED => {
            let mut k = state.scratch[2].max(0);
            let mut out = Step::Next(P_ARMOR);
            while k < PLAYER_BUFF_SLOTS as i32 {
                let slot = k;
                k += 1;
                if r.buff_type_at(slot) > 0 && r.buff_time_at(slot) <= 0 {
                    out = Step::Yield(P_DEL_EXPIRED, call_i(PLAYER_CALL_DEL_BUFF, slot));
                    break;
                }
            }
            state.scratch[2] = k;
            out
        }
        P_ARMOR => {
            r.beetle_defense = 0;
            r.beetle_offense = 0;
            r.set_solar = 0;
            let slots = { f.armor_slot };
            r.head = slots[0];
            r.body = slots[1];
            r.legs = slots[2];
            super::u59_visuals::reset_visible_accessories(r);
            Step::Next(P_EQUIPS)
        }
        P_EQUIPS => {
            if r.mount_fishron_special_counter > 0.0 {
                r.mount_fishron_special_counter -= 1.0;
            }
            if r.portal_physics_time > 0 {
                r.portal_physics_time -= 1;
            }
            Step::Yield(P_SUN_SCORCH, call_i(PLAYER_CALL_UPDATE_EQUIPS, i))
        }
        P_SUN_SCORCH => Step::Yield(P_WALL_SCAN, call(PLAYER_CALL_UPDATE_SUN_SCORCH)),
        // DoUnbreakableWallScan(force: true) (28848): the scan and the broadcast are services; the guard (Main.dualDungeonsSeed,
        // netMode != 1) is the first service's `int_value` 0.
        P_WALL_SCAN => {
            if ctx.input.net_mode == 1 {
                Step::Next(P_DISCOUNT)
            } else {
                let c = r.center();
                let mut cmd = service(super::u63_small::S63_WALL_SCAN);
                cmd.ints[1] = (c.0 as i32) >> 4;
                cmd.ints[2] = (c.1 as i32) >> 4;
                Step::Yield(P_WALL_ANSWER, cmd)
            }
        }
        P_WALL_ANSWER => {
            let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.int_value == 0 {
                Step::Next(P_DISCOUNT) // Main.dualDungeonsSeed is off
            } else {
                let center = r.center();
                let was = r.inside_unbreakable_walls;
                r.inside_unbreakable_walls = (h.bool_value != 0) as u8;
                r.unbreakable_wall_scan_cooldown = 20;
                r.unbreakable_wall_scan_last_position_x = center.0;
                r.unbreakable_wall_scan_last_position_y = center.1;
                if r.inside_unbreakable_walls != was && ctx.input.net_mode == 2 {
                    Step::Yield(P_DISCOUNT, service(super::u63_small::S63_WALL_BROADCAST))
                } else {
                    Step::Next(P_DISCOUNT)
                }
            }
        }
        P_DISCOUNT => {
            if ctx.input.npc_shop <= 0 {
                r.discount_available = r.discount_equipped;
            }
            if (state.locals[L_FLAG9] != 0) != b(r.p_stone) {
                Step::Yield(P_BOOSTERS, call(PLAYER_CALL_ADJUST_POTION_SICKNESS))
            } else {
                Step::Next(P_BOOSTERS)
            }
        }
        P_BOOSTERS => Step::Yield(P_LUCK, call(PLAYER_CALL_UPDATE_PERMANENT_BOOSTERS)),
        P_LUCK => Step::Yield(P_SHIMMER_HELPER, call(PLAYER_CALL_UPDATE_LUCK)),
        // Plan 72 10b-8 part 6: `shimmerUnstuckHelper.Update(this)` inline (was CALL 176).
        P_SHIMMER_HELPER => match super::u62_helpers::shimmer_update(r) {
            Some(c) => Step::Yield(P_STOOL, c),
            None => Step::Next(P_STOOL),
        },
        P_STOOL => Step::Yield(P_PORTAL, call(PLAYER_CALL_UPDATE_PORTABLE_STOOL)),
        P_PORTAL => {
            if r.velocity_y == 0.0 || b(r.control_jump) {
                r.portal_physics_flag = 0;
            }
            if f.held_type == 3384 || b(r.portal_physics_flag) {
                r.portal_physics_time = 30;
            }
            if f.mount_active() {
                Step::Yield(P_GEMS, call(PLAYER_CALL_MOUNT_UPDATE_EFFECTS))
            } else {
                Step::Next(P_GEMS)
            }
        }
        P_GEMS => {
            r.gem_count = r.gem_count.wrapping_add(1);
            if r.gem_count >= 10 {
                r.gem = -1;
                r.gem_count = 0;
                Step::Yield(P_ARMOR_LIGHTS, service(S_GEM_SCAN))
            } else {
                Step::Next(P_ARMOR_LIGHTS)
            }
        }
        P_ARMOR_LIGHTS => match super::u59_visuals::inline_presentation(PLAYER_ENTRY_UPDATE_ARMOR_LIGHTS, r, &f, ctx.input) {
            Some(c) => Step::Yield(P_ARMOR_SETS, c),
            None => Step::Next(P_ARMOR_SETS),
        },
        P_ARMOR_SETS => Step::Yield(P_ACHIEVEMENTS, call_i(PLAYER_CALL_UPDATE_ARMOR_SETS, i)),
        P_ACHIEVEMENTS => {
            if i == my {
                Step::Yield(P_SHADOW_DODGE, service(S_ACHIEVEMENTS))
            } else {
                Step::Next(P_SHADOW_DODGE)
            }
        }
        P_SHADOW_DODGE => {
            if b(r.shadow_dodge) && !b(r.on_hit_dodge) {
                Step::Yield(P_TURRETS, call_i(PLAYER_CALL_CLEAR_BUFF, 59))
            } else {
                Step::Next(P_TURRETS)
            }
        }
        P_TURRETS => {
            if r.max_turrets_old != r.max_turrets {
                Step::Yield(P_TURRETS_OLD, call(PLAYER_CALL_UPDATE_MAX_TURRETS))
            } else {
                Step::Next(P_STEALTH)
            }
        }
        P_TURRETS_OLD => {
            r.max_turrets_old = r.max_turrets;
            Step::Next(P_STEALTH)
        }
        P_STEALTH => stealth_head(state, f, ctx),
        P_STEALTH_3106_TAIL => {
            if r.stealth > 1.0 {
                r.stealth = 1.0;
            }
            r.melee_damage += (1.0 - r.stealth) * 3.0;
            r.melee_crit = r.melee_crit.wrapping_add(((1.0 - r.stealth) * 30.0) as i32);
            if r.melee_crit > 100 {
                r.melee_crit = 100;
            }
            r.aggro = r.aggro.wrapping_sub(((1.0 - r.stealth) * 750.0) as i32);
            if r.stealth_timer > 0 {
                r.stealth_timer -= 1;
            }
            Step::Next(P_STATS)
        }
        P_STEALTH_SHROOMITE_TAIL => {
            let num26 = remap(r.stealth, 1.0, 0.75, 1.0, 0.0);
            r.ranged_damage += (1.0 - num26) * 0.5;
            r.ranged_crit = r.ranged_crit.wrapping_add(((1.0 - num26) * 10.0) as i32);
            r.aggro = r.aggro.wrapping_sub(((1.0 - num26) * 750.0) as i32);
            if r.stealth_timer > 0 {
                r.stealth_timer -= 1;
            }
            Step::Next(P_STATS)
        }
        P_STEALTH_VORTEX_TAIL => {
            // scratch[4] = 1: the vortexStealthActive branch, whose tail follows its NET_SEND.
            if state.scratch[4] == 1 {
                r.ranged_damage += (1.0 - r.stealth) * 0.8;
                r.ranged_crit = r.ranged_crit.wrapping_add(((1.0 - r.stealth) * 20.0) as i32);
                r.aggro = r.aggro.wrapping_sub(((1.0 - r.stealth) * 1200.0) as i32);
                r.acc_run_speed *= 0.3;
                r.max_run_speed *= 0.3;
                if f.mount_active() {
                    r.vortex_stealth_active = 0;
                }
            }
            Step::Next(P_VORTEX_DUST_1)
        }
        P_VORTEX_DUST_1 => {
            // scratch[3] = flag11.
            if state.scratch[3] != 0 && rng.next_max(2).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                Step::Yield(P_VORTEX_DUST_2, presentation(P_VORTEX_DUST_A))
            } else {
                Step::Next(P_VORTEX_DUST_2)
            }
        }
        P_VORTEX_DUST_2 => {
            if state.scratch[3] != 0 && rng.next_max(2).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                Step::Yield(P_STATS, presentation(P_VORTEX_DUST_B))
            } else {
                Step::Next(P_STATS)
            }
        }
        P_STATS => {
            if b(r.mana_sick) {
                r.magic_damage *= 1.0 - r.mana_sick_reduction;
            }
            // `if (0f == 0f)`: always the multiply.
            r.magic_damage *= r.mana_heat;
            let mut num29 = r.melee_speed - 1.0;
            num29 *= bonus_melee_speed_multiplier(f.held_type);
            r.melee_speed = 1.0 + num29;
            if r.tile_speed > 3.0 {
                r.tile_speed = 3.0;
            }
            r.tile_speed = 1.0 / r.tile_speed;
            if r.wall_speed > 3.0 {
                r.wall_speed = 3.0;
            }
            r.wall_speed = 1.0 / r.wall_speed;
            if r.stat_mana_max2 > 400 {
                r.stat_mana_max2 = 400;
            }
            if r.stat_defense < 0 {
                r.stat_defense = 0;
            }
            if b(r.slow_ogre_spit) {
                r.strongest_move_speed_debuff = cs_min_f32(r.strongest_move_speed_debuff, 1.0 / 3.0);
                if r.velocity_y == 0.0 && r.velocity_x.abs() > 1.0 {
                    r.velocity_x /= 2.0;
                }
            }
            if b(r.dazed) {
                r.strongest_move_speed_debuff = cs_min_f32(r.strongest_move_speed_debuff, 1.0 / 3.0);
            }
            if b(r.burned) {
                r.strongest_move_speed_debuff = cs_min_f32(r.strongest_move_speed_debuff, 0.5);
            }
            if b(r.slow) {
                r.strongest_move_speed_debuff = cs_min_f32(r.strongest_move_speed_debuff, 0.5);
            }
            if b(r.chilled) {
                r.strongest_move_speed_debuff = cs_min_f32(r.strongest_move_speed_debuff, 0.75);
            }
            if b(r.shield_raised) {
                r.strongest_move_speed_debuff = cs_min_f32(r.strongest_move_speed_debuff, 1.0 / 3.0);
                if r.velocity_y == 0.0 && r.velocity_x.abs() > 3.0 {
                    r.velocity_x /= 2.0;
                }
            }
            if ctx.input.has(PLAYER_WORLD_DD2_ONGOING) {
                Step::Yield(P_DD2_ANSWER, service(S_DD2_BLOCK_BUILDING))
            } else {
                Step::Next(P_PICK_SPEED)
            }
        }
        P_DD2_ANSWER => {
            let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.bool_value != 0 {
                r.no_building = 1;
                Step::Yield(P_PICK_SPEED, add_buff(199, 3))
            } else {
                Step::Next(P_PICK_SPEED)
            }
        }
        P_PICK_SPEED => {
            if (r.pick_speed as f64) < 0.3 {
                r.pick_speed = 0.3;
            }
            Step::Yield(P_LIFE_REGEN, call(PLAYER_CALL_CAP_ATTACK_SPEEDS))
        }
        // Plan 72 10b-8 nested driver, group 3: `UpdateLifeRegen()` runs inside the Update pump (was CALL 70). UpdateBuffs (67) and
        // UpdateEquips (68) stay CALLs: their entries read the 101-row item table, which the Update entry does not have.
        P_LIFE_REGEN => Step::Raw(super::nested::begin(state, ctx, rng, PLAYER_ENTRY_UPDATE_LIFE_REGEN, [0; 8], P_SPORE, call(PLAYER_CALL_UPDATE_LIFE_REGEN))?),
        P_SPORE => {
            if b(r.chlorophyte_spore) && rng.next_max(60).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                Step::Yield(P_MANA_REGEN, presentation(P_SPORE_CLOUD))
            } else {
                Step::Next(P_MANA_REGEN)
            }
        }
        P_MANA_REGEN => {
            r.soul_drain = 0;
            Step::Yield(P_RUN_SPEEDS, call(PLAYER_CALL_UPDATE_MANA_REGEN))
        }
        P_RUN_SPEEDS => {
            if r.mana_regen_count < 0 {
                r.mana_regen_count = 0;
            }
            if r.stat_mana > r.stat_mana_max2 {
                r.stat_mana = r.stat_mana_max2;
            }
            r.move_speed *= r.strongest_move_speed_debuff;
            r.run_acceleration *= r.move_speed;
            r.max_run_speed *= r.move_speed;
            if !b(r.old_style_parkour) {
                r.acc_run_speed *= r.strongest_move_speed_debuff;
            }
            Step::Yield(P_DEL_IMMUNE_START, call(PLAYER_CALL_UPDATE_JUMP_HEIGHT))
        }
        P_DEL_IMMUNE_START => {
            state.scratch[2] = 0;
            Step::Next(P_DEL_IMMUNE)
        }
        P_DEL_IMMUNE => {
            let mut k = state.scratch[2].max(0);
            let mut out = Step::Next(P_ARMOR_DEBUFFS);
            while k < PLAYER_BUFF_SLOTS as i32 {
                let slot = k;
                k += 1;
                let t = r.buff_type_at(slot);
                if t > 0 && r.buff_time_at(slot) > 0 && r.buff_immune_bit(t) {
                    out = Step::Yield(P_DEL_IMMUNE, call_i(PLAYER_CALL_DEL_BUFF, slot));
                    break;
                }
            }
            state.scratch[2] = k;
            out
        }
        P_ARMOR_DEBUFFS => {
            if b(r.broken_armor) {
                r.stat_defense /= 2;
            }
            if b(r.withered_armor) {
                r.stat_defense /= 2;
            }
            if b(r.withered_weapon) {
                r.melee_damage *= 0.5;
                r.ranged_damage *= 0.5;
                r.magic_damage *= 0.5;
                r.minion_damage *= 0.5;
                r.ranged_mult_damage *= 0.5;
            }
            r.last_tile_range_x = state.statics.tile_range_x;
            r.last_tile_range_y = state.statics.tile_range_y;
            let mut c = service(S_MOVEMENT_CACHE);
            c.ints[1] = f.mount_active() as i32;
            Step::Yield(P_DOUBLE_JUMPS, c)
        }
        P_DOUBLE_JUMPS => {
            if f.mount_active() && f.mount(PLAYER_MOUNT_BLOCK_EXTRA_JUMPS) {
                r.can_jump_again_cloud = 0;
                r.can_jump_again_sandstorm = 0;
                r.can_jump_again_blizzard = 0;
                r.can_jump_again_fart = 0;
                r.can_jump_again_sail = 0;
                r.can_jump_again_unicorn = 0;
                r.can_jump_again_santank = 0;
                r.can_jump_again_wall_of_flesh_goat = 0;
                r.can_jump_again_basilisk = 0;
                Step::Next(P_CARPET)
            } else if r.velocity_y == 0.0 || b(r.sliding) {
                Step::Yield(P_CARPET, call(PLAYER_CALL_REFRESH_DOUBLE_JUMPS))
            } else {
                if !b(r.has_jump_option_cloud) {
                    r.can_jump_again_cloud = 0;
                }
                if !b(r.has_jump_option_sandstorm) {
                    r.can_jump_again_sandstorm = 0;
                }
                if !b(r.has_jump_option_blizzard) {
                    r.can_jump_again_blizzard = 0;
                }
                if !b(r.has_jump_option_fart) {
                    r.can_jump_again_fart = 0;
                }
                if !b(r.has_jump_option_sail) {
                    r.can_jump_again_sail = 0;
                }
                if !b(r.has_jump_option_unicorn) {
                    r.can_jump_again_unicorn = 0;
                }
                if !b(r.has_jump_option_santank) {
                    r.can_jump_again_santank = 0;
                }
                if !b(r.has_jump_option_wall_of_flesh_goat) {
                    r.can_jump_again_wall_of_flesh_goat = 0;
                }
                if !b(r.has_jump_option_basilisk) {
                    r.can_jump_again_basilisk = 0;
                }
                Step::Next(P_CARPET)
            }
        }
        P_CARPET => {
            if !b(r.carpet) {
                r.can_carpet = 0;
                r.carpet_frame = -1;
            } else if r.velocity_y == 0.0 || b(r.sliding) {
                r.can_carpet = 1;
                r.carpet_time = 0;
                r.carpet_frame = -1;
                r.carpet_frame_counter = 0.0;
            }
            if r.grav_dir == -1.0 {
                r.can_carpet = 0;
            }
            if r.rope_count > 0 {
                r.rope_count -= 1;
            }
            if !b(r.pulley) && !cced(r) && !b(r.control_jump) && r.grav_dir == 1.0 && r.rope_count == 0 && r.grappling_at(0) == -1 && !b(r.tongued) && !f.mount_active() {
                Step::Yield(P_PETTING, call(PLAYER_CALL_FIND_PULLEY))
            } else {
                Step::Next(P_PETTING)
            }
        }
        P_PETTING => Step::Yield(P_SITTING, call(PLAYER_CALL_UPDATE_PETTING_ANIMAL)),
        // Plan 72 10b-8 part 6: `sitting.UpdateSitting(this)` and `sleeping.UpdateState(this)` inline (were CALLs 171, 172).
        P_SITTING => helper_step(super::u62_helpers::sitting(state, None, ctx, 0)?, SIT_BASE, P_SLEEPING),
        1901..=1915 => helper_step(super::u62_helpers::sitting(state, h, ctx, { state.phase } - SIT_BASE)?, SIT_BASE, P_SLEEPING),
        P_SLEEPING => helper_step(super::u62_helpers::sleeping(state, None, ctx, 0)?, SLP_BASE, P_EYE_HELPER),
        1921..=1935 => helper_step(super::u62_helpers::sleeping(state, h, ctx, { state.phase } - SLP_BASE)?, SLP_BASE, P_EYE_HELPER),
        P_EYE_HELPER => Step::Yield(P_PULLEY, call(PLAYER_CALL_EYE_HELPER_UPDATE)),
        P_PULLEY => {
            if b(r.pulley) {
                if f.mount_active() {
                    r.pulley = 0;
                }
                r.sand_storm = 0;
                Step::Yield(P_PULLEY_DIR, call_i(PLAYER_CALL_CANCEL_JUMP_VISUALS, 1))
            } else {
                Step::Next(P_GRAVITY)
            }
        }
        P_PULLEY_DIR => pulley_dir(state, ctx)?,
        P_PULLEY_FORWARD => {
            let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
            let flag13 = h.bool_value != 0;
            let (num31, num32, flag12, num33) = (state.scratch[0], state.scratch[1], state.scratch[2] != 0, state.scratch[3]);
            if (b(r.control_left) && r.direction == -1) & flag13 {
                r.instant_movement_accumulated_this_frame_x += -1.0;
            }
            if (b(r.control_right) && r.direction == 1) & flag13 {
                r.instant_movement_accumulated_this_frame_x += 1.0;
            }
            state.scratch[4] = 0; // flag14
            if !flag12 && ((b(r.control_left) && (b(r.release_left) || r.left_timer == 0)) || (b(r.control_right) && (b(r.release_right) || r.right_timer == 0))) {
                let num34 = num31.wrapping_add(num33);
                Step::Yield(P_PULLEY_HOP, service_ii(S_IS_ROPE, num34, num32))
            } else {
                Step::Next(P_PULLEY_RELEASE)
            }
        }
        P_PULLEY_HOP => {
            let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.bool_value == 0 {
                Step::Next(P_PULLEY_RELEASE)
            } else {
                let (num31, num32, num33) = (state.scratch[0], state.scratch[1], state.scratch[3]);
                let num34 = num31.wrapping_add(num33);
                r.pulley_dir = 1;
                r.direction = num33;
                let mut num35 = num34 * 16 + 8 - r.width / 2;
                // `y2 = position.Y; y2 = num32 * 16 + 22;` and the IsRope(num34, num32 -/+ 1) branch assigns the same.
                let y2 = (num32 * 16 + 22) as f32;
                if solid_collision(num35 as f32, y2, r.width, r.height, false, ctx.input)? {
                    r.pulley_dir = 2;
                    r.direction = -num33;
                    num35 = if r.direction != 1 { num34 * 16 + 8 - r.width / 2 + -6 } else { num34 * 16 + 8 - r.width / 2 + 6 };
                }
                state.scratch[5] = num35;
                state.scratch_f[0] = y2;
                if i == my {
                    let mut c = service(S_CAMERA_X);
                    c.ints[1] = num35;
                    c.floats[0] = r.position_x;
                    Step::Yield(P_PULLEY_HOP_PLACE, c)
                } else {
                    Step::Next(P_PULLEY_HOP_PLACE)
                }
            }
        }
        P_PULLEY_HOP_PLACE => {
            let (num35, y2) = (state.scratch[5], state.scratch_f[0]);
            r.position_x = num35 as f32;
            r.gfx_off_y = r.position_y - y2;
            r.position_y = y2;
            state.scratch[4] = 1; // flag14
            Step::Next(P_PULLEY_RELEASE)
        }
        P_PULLEY_RELEASE => {
            let (num31, num32, flag12, flag14) = (state.scratch[0], state.scratch[1], state.scratch[2] != 0, state.scratch[4] != 0);
            if !flag14 && !flag12 && !b(r.control_up) && ((b(r.control_left) && b(r.release_left)) || (b(r.control_right) && b(r.release_right))) {
                r.pulley = 0;
                if b(r.control_left) && r.velocity_x == 0.0 {
                    r.velocity_x = -1.0;
                }
                if b(r.control_right) && r.velocity_x == 0.0 {
                    r.velocity_x = 1.0;
                }
            }
            if r.velocity_x != 0.0 {
                r.pulley = 0;
            }
            Step::Yield(P_PULLEY_TAIL, service_ii(S_IS_ROPE, num31, num32))
        }
        P_PULLEY_TAIL => {
            let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.bool_value == 0 {
                r.pulley = 0;
            }
            if r.grav_dir != 1.0 {
                r.pulley = 0;
            }
            if cced(r) {
                r.pulley = 0;
            }
            if !b(r.pulley) {
                r.velocity_y -= r.gravity;
            }
            if b(r.control_jump) {
                r.pulley = 0;
                r.jump = state.statics.jump_height;
                r.velocity_y = 0.0 - state.statics.jump_speed;
            }
            Step::Next(P_GRAVITY)
        }
        P_GRAVITY => {
            if r.grap_count > 0 {
                r.pulley = 0;
            }
            Step::Yield(P_BRAIN_ANSWER, service(S_BRAIN_OF_GRAVITY))
        }
        P_BRAIN_ANSWER => {
            let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
            let brain = h.int_value;
            if (0..MAX_NPCS).contains(&brain) {
                let npc = ctx.npc(brain).ok_or(PLAYER_ERR_TABLE)?;
                let (ax, ay) = r.center();
                let (bx, by) = npc.center();
                let (dx, dy) = (ax - bx, ay - by);
                let distance = ((dx * dx + dy * dy) as f64).sqrt() as f32;
                if distance < 4000.0 {
                    r.forced_gravity = 10;
                }
            }
            if r.forced_gravity > 0 {
                r.grav_dir = -1.0;
            }
            Step::HandOver
        }
        _ => return Err(PLAYER_ERR_BAD_STATE),
    })
}

/// The stealth `if / else if` chain (pristine 25917-26084) up to each branch's NET_SEND.
fn stealth_head(state: &mut PlayerState, f: PlayerFacts, ctx: &PlayerContext) -> Step {
    let r = &mut state.record;
    if b(r.shield_raised) {
        r.stat_defense = r.stat_defense.wrapping_add(20);
    }
    let flag10 = state.locals[L_FLAG10] != 0;
    if (b(r.merman) || b(r.force_merman)) & flag10 {
        r.wings = 0;
    }
    if b(r.invis) {
        if r.item_animation == 0 && r.aggro > -750 {
            r.aggro = -750;
        } else if r.aggro > -250 {
            r.aggro = -250;
        }
    }
    let client = ctx.input.net_mode == 1;
    if f.held_type == 3106 {
        let mut send = false;
        if r.item_animation > 0 {
            r.stealth_timer = 15;
            if r.stealth > 0.0 {
                r.stealth += 0.1;
            }
        } else if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 && (r.velocity_y as f64) > -0.1 && (r.velocity_y as f64) < 0.1 && !f.mount_active() {
            if r.stealth_timer == 0 && r.stealth > 0.0 {
                r.stealth -= 0.02;
                if (r.stealth as f64) <= 0.0 {
                    r.stealth = 0.0;
                    send = client;
                }
            }
        } else {
            if r.stealth > 0.0 {
                r.stealth += 0.1;
            }
            if f.mount_active() {
                r.stealth = 1.0;
            }
        }
        if send {
            Step::Yield(P_STEALTH_3106_TAIL, net_stealth(r.who_am_i))
        } else {
            Step::Next(P_STEALTH_3106_TAIL)
        }
    } else if b(r.shroomite_stealth) {
        let mut send = false;
        let num24 = r.max_run_speed - 0.1;
        if r.velocity_x > 0.0 - num24 && r.velocity_x < num24 && r.velocity_y > 0.0 - num24 && r.velocity_y < num24 && !f.mount_active() {
            if r.stealth > 0.0 {
                r.stealth -= 0.015;
                r.stealth_timer = 30;
                if (r.stealth as f64) <= 0.0 {
                    r.stealth = 0.0;
                    send = client;
                }
            }
        } else {
            let num25 = r.velocity_x.abs() + r.velocity_y.abs();
            r.stealth += num25 * 0.0075;
            if r.stealth > 1.0 {
                r.stealth = 1.0;
            }
            if f.mount_active() {
                r.stealth = 1.0;
            }
        }
        if send {
            Step::Yield(P_STEALTH_SHROOMITE_TAIL, net_stealth(r.who_am_i))
        } else {
            Step::Next(P_STEALTH_SHROOMITE_TAIL)
        }
    } else if b(r.set_vortex) {
        let mut flag11 = false;
        let send;
        if b(r.vortex_stealth_active) {
            state.scratch[4] = 1;
            let num27 = r.stealth;
            r.stealth -= 0.04;
            if r.stealth < 0.0 {
                r.stealth = 0.0;
            } else {
                flag11 = true;
            }
            send = r.stealth == 0.0 && num27 != r.stealth && client;
        } else {
            state.scratch[4] = 0;
            let num28 = r.stealth;
            r.stealth += 0.04;
            if r.stealth > 1.0 {
                r.stealth = 1.0;
            } else {
                flag11 = true;
            }
            send = r.stealth == 1.0 && num28 != r.stealth && client;
        }
        state.scratch[3] = flag11 as i32;
        if send {
            Step::Yield(P_STEALTH_VORTEX_TAIL, net_stealth(r.who_am_i))
        } else {
            Step::Next(P_STEALTH_VORTEX_TAIL)
        }
    } else {
        r.stealth = 1.0;
        Step::Next(P_STATS)
    }
}

/// Pulley direction handling (pristine 26340-26388) after `CancelAllJumpVisualEffects()`, then the
/// `CanMoveForwardOnRope(num33, num31, num32)` CALL. scratch: 0 num31, 1 num32, 2 flag12, 3 num33.
fn pulley_dir(state: &mut PlayerState, ctx: &PlayerContext) -> Result<Step, i32> {
    let r = &mut state.record;
    let num31 = (r.position_x + (r.width / 2) as f32) as i32 / 16;
    let num32 = (r.position_y - 8.0) as i32 / 16;
    let mut flag12 = false;
    if r.pulley_dir == 0 {
        r.pulley_dir = 1;
    }
    if r.pulley_dir == 1 {
        if r.direction == -1 && b(r.control_left) && (b(r.release_left) || r.left_timer == 0) {
            r.pulley_dir = 2;
            flag12 = true;
        } else if (r.direction == 1 && b(r.control_right) && b(r.release_right)) || r.right_timer == 0 {
            r.pulley_dir = 2;
            flag12 = true;
        } else {
            if r.direction == 1 && b(r.control_left) {
                r.direction = -1;
                flag12 = true;
            }
            if r.direction == -1 && b(r.control_right) {
                r.direction = 1;
                flag12 = true;
            }
        }
    } else if r.pulley_dir == 2 {
        if r.direction == 1 && b(r.control_left) {
            flag12 = true;
            let x = (num31 * 16 + 8 - r.width / 2) as f32;
            if !solid_collision(x, r.position_y, r.width, r.height, false, ctx.input)? {
                r.pulley_dir = 1;
                r.direction = -1;
                flag12 = true;
            }
        }
        if r.direction == -1 && b(r.control_right) {
            flag12 = true;
            let x = (num31 * 16 + 8 - r.width / 2) as f32;
            if !solid_collision(x, r.position_y, r.width, r.height, false, ctx.input)? {
                r.pulley_dir = 1;
                r.direction = 1;
                flag12 = true;
            }
        }
    }
    let mut num33 = 1;
    if b(r.control_left) {
        num33 = -1;
    }
    state.scratch[0] = num31;
    state.scratch[1] = num32;
    state.scratch[2] = flag12 as i32;
    state.scratch[3] = num33;
    let mut c = call(PLAYER_CALL_CAN_MOVE_FORWARD_ON_ROPE);
    c.ints[1] = num33;
    c.ints[2] = num31;
    c.ints[3] = num32;
    Ok(Step::Yield(P_PULLEY_FORWARD, c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::tables_empty;

    /// Run segment B alone from `phase` with `host`, on empty tables.
    fn run(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
        let (ps, ns, js) = tables_empty();
        let input = state.input;
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = state.rng.to_rng().expect("rng");
        let c = advance(state, host, &ctx, &mut rng);
        state.rng = PlayerRng::from_rng(&rng);
        c
    }

    /// Drive the segment to the hand-over, answering every command with `answer(command)`; returns the CALL / SERVICE /
    /// PRESENTATION ids in order.
    fn drive(state: &mut PlayerState, answer: impl Fn(&PlayerCommand) -> PlayerHostResult) -> Vec<(u16, i32)> {
        let mut seen = Vec::new();
        let mut c = run(state, None).expect("segment B start");
        for _ in 0..200 {
            if c.kind == body::SEGMENT_NEXT {
                return seen;
            }
            seen.push((c.kind, { c.ints }[0]));
            let h = answer(&c);
            c = run(state, Some(&h)).expect("segment B resume");
        }
        panic!("segment B did not hand over");
    }

    fn start_state(r: PlayerRecord, f: PlayerFacts, input: PlayerWorldInput) -> Box<PlayerState> {
        let rng = PlayerRng::from_rng(&UnifiedRandom::new(5));
        let mut s = Box::new(PlayerState { version: PLAYER_STATE_VERSION, phase: P_START, record: r, facts: f, input, rng, ..PlayerState::default() });
        s.args.kind = PLAYER_ENTRY_UPDATE as u16;
        s
    }

    #[test]
    fn remote_idle_player_runs_the_calls_in_order_and_hands_over() {
        let r = PlayerRecord { who_am_i: 3, p_stone: 1, gem_count: 9, grav_dir: 1.0, tile_speed: 2.0, wall_speed: 4.0, melee_speed: 1.0, move_speed: 1.0, strongest_move_speed_debuff: 1.0, max_run_speed: 3.0, run_acceleration: 0.08, acc_run_speed: 3.0, mana_heat: 1.0, magic_damage: 1.0, pick_speed: 0.1, stat_mana: 500, stat_mana_max2: 600, grappling: [-1; 20], ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let mut s = start_state(r, PlayerFacts::default(), input);
        s.args.ints[0] = 3;
        let seen = drive(&mut s, |_| PlayerHostResult { int_value: -1, ..PlayerHostResult::default() });
        let calls: Vec<i32> = seen.iter().map(|&(_, id)| id).collect();
        assert_eq!(
            calls,
            vec![
                PLAYER_CALL_RESET_EFFECTS,
                PLAYER_CALL_UPDATE_DYES,
                PLAYER_CALL_UPDATE_PROJECTILE_CACHES,
                PLAYER_CALL_UPDATE_BUFFS,
                PLAYER_CALL_UPDATE_EQUIPS,
                PLAYER_CALL_UPDATE_SUN_SCORCH,
                super::u63_small::S63_WALL_SCAN,
                PLAYER_CALL_UPDATE_PERMANENT_BOOSTERS,
                PLAYER_CALL_UPDATE_LUCK,
                PLAYER_CALL_UPDATE_PORTABLE_STOOL,
                S_GEM_SCAN,
                super::super::u59_visuals::PV_ARMOR_LIGHTS, // inline presentation (was CALL 102)
                PLAYER_CALL_UPDATE_ARMOR_SETS,
                PLAYER_CALL_CAP_ATTACK_SPEEDS,
                PLAYER_CALL_REGEN_SCENE_READ, // UpdateLifeRegen runs as the nested entry 576: its first CALL replaces CALL 70
                PLAYER_CALL_UPDATE_MANA_REGEN,
                PLAYER_CALL_UPDATE_JUMP_HEIGHT,
                S_MOVEMENT_CACHE,
                PLAYER_CALL_REFRESH_DOUBLE_JUMPS,
                PLAYER_CALL_FIND_PULLEY,
                PLAYER_CALL_UPDATE_PETTING_ANIMAL,
                PLAYER_CALL_EYE_HELPER_UPDATE,
                S_BRAIN_OF_GRAVITY,
            ]
        );
        assert_eq!({ s.phase }, SEGMENT_C);
        let rec = s.record;
        assert_eq!(({ rec.potion_delay_time }, { rec.restoration_delay_time }, { rec.mushroom_delay_time }), (2700, 2025, 1350));
        assert_eq!(({ rec.gem }, { rec.gem_count }, { rec.afk_counter }), (-1, 0, 1));
        assert_eq!(({ rec.tile_speed }, { rec.wall_speed }, { rec.pick_speed }, { rec.stat_mana }), (0.5, 1.0 / 3.0, 0.3, 400));
        assert_eq!({ rec.stealth }, 1.0);
        assert_eq!({ rec.forced_gravity }, 0);
    }

    #[test]
    fn local_scene_buffs_and_expired_buffs_yield_in_order() {
        let mut r = PlayerRecord { who_am_i: 0, grav_dir: 1.0, behind_back_wall: 1, grappling: [-1; 20], ..PlayerRecord::default() };
        let mut types = { r.buff_type };
        let mut times = { r.buff_time };
        types[2] = 5;
        times[2] = 0;
        r.buff_type = types;
        r.buff_time = times;
        let input = PlayerWorldInput { my_player: 0, world_flags: PLAYER_WORLD_MOUSE_ITEM_AIR, ..PlayerWorldInput::default() };
        let mut s = start_state(r, PlayerFacts::default(), input);
        // Scene: water candle, campfire, sandstorm (blocked by the back wall).
        let seen = drive(&mut s, |c| {
            let mut h = PlayerHostResult { int_value: -1, ..PlayerHostResult::default() };
            if { c.ints }[0] == S_SCENE {
                h.int_value = 1 | (1 << 3) | (1 << 9);
            }
            h
        });
        assert_eq!(seen.iter().filter(|&&(_, id)| id == PLAYER_CALL_ADD_BUFF).count(), 2);
        let ids: Vec<i32> = seen.iter().map(|&(_, id)| id).collect();
        let pos = |id: i32| ids.iter().position(|&x| x == id).unwrap();
        assert!(pos(S_SCENE) < pos(PLAYER_CALL_UPDATE_PROJECTILE_CACHES));
        assert!(pos(PLAYER_CALL_UPDATE_PET) < pos(PLAYER_CALL_UPDATE_PET_LIGHT));
        assert!(!ids.contains(&PLAYER_CALL_RESET_VISIBLE_ACCESSORIES), "ResetVisibleAccessories runs inline (no CALL)");
        assert!(ids.contains(&S_ACHIEVEMENTS));
    }

    #[test]
    fn vortex_stealth_draws_natively_and_remap_matches_pristine() {
        assert_eq!(remap(1.0, 1.0, 0.75, 1.0, 0.0), 1.0);
        assert_eq!(remap(0.5, 1.0, 0.75, 1.0, 0.0), 0.0);
        assert_eq!(remap(0.875, 1.0, 0.75, 1.0, 0.0), 0.5);
        let r = PlayerRecord { who_am_i: 1, set_vortex: 1, stealth: 0.5, grav_dir: 1.0, grappling: [-1; 20], ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let mut s = start_state(r, PlayerFacts::default(), input);
        let seen = drive(&mut s, |_| PlayerHostResult { int_value: -1, ..PlayerHostResult::default() });
        assert!((({ s.record.stealth }) - 0.54).abs() < 1e-6);
        // Two Next(2) draws from seed 5 decide the dust presentations; whichever came, they are in order A then B.
        let dust: Vec<i32> = seen.iter().filter(|&&(k, _)| k == PLAYER_CMD_PRESENTATION).map(|&(_, id)| id).collect();
        let mut rng = UnifiedRandom::new(5);
        // UpdateArmorLights (CALL 102 before; now an inline presentation) runs before the vortex draws.
        let mut expect = vec![super::super::u59_visuals::PV_ARMOR_LIGHTS];
        if rng.next_max(2).unwrap() == 0 {
            expect.push(P_VORTEX_DUST_A);
        }
        if rng.next_max(2).unwrap() == 0 {
            expect.push(P_VORTEX_DUST_B);
        }
        assert_eq!(dust, expect);
    }

    #[test]
    fn pulley_lets_go_when_the_tile_is_no_rope() {
        // Pulley with no input: only CALLs and IsRope services; the rope answer says no rope, so the pulley lets go.
        let r = PlayerRecord { who_am_i: 1, pulley: 1, pulley_dir: 1, direction: 1, right_timer: 5, grav_dir: 1.0, gravity: 0.4, width: 20, height: 42, position_x: 160.0, position_y: 160.0, grappling: [-1; 20], ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let mut s = start_state(r, PlayerFacts::default(), input);
        let seen = drive(&mut s, |_| PlayerHostResult { int_value: -1, ..PlayerHostResult::default() });
        let ids: Vec<i32> = seen.iter().map(|&(_, id)| id).collect();
        assert!(ids.contains(&PLAYER_CALL_CANCEL_JUMP_VISUALS) && ids.contains(&PLAYER_CALL_CAN_MOVE_FORWARD_ON_ROPE) && ids.contains(&S_IS_ROPE));
        assert_eq!(({ s.record.pulley }, { s.record.velocity_y }), (0, -0.4));
    }

    #[test]
    fn brain_of_gravity_flips_gravity_near_the_brain() {
        let (ps, mut ns, js) = tables_empty();
        ns[7] = crate::npc::NpcPeer { active: 1, position_x: 100.0, position_y: 100.0, width: 10, height: 10, ..Default::default() };
        let r = PlayerRecord { grav_dir: 1.0, position_x: 120.0, position_y: 100.0, width: 20, height: 42, ..PlayerRecord::default() };
        let mut s = start_state(r, PlayerFacts::default(), PlayerWorldInput::default());
        s.phase = P_BRAIN_ANSWER;
        let input = s.input;
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(1);
        let h = PlayerHostResult { int_value: 7, ..PlayerHostResult::default() };
        let c = advance(&mut s, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { s.record.forced_gravity }, { s.record.grav_dir }), (body::SEGMENT_NEXT, 10, -1.0));
    }
}
