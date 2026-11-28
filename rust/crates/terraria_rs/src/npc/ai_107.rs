//! NPC AI style 107: `NPC.AI_107_ImprovedWalkers` (pristine NPC.cs 63674): the Old One's Army walkers (goblins,
//! javelin throwers, bombers, ogres, kobolds, drakins, wither beasts, etherian wyverns) and type 620.
//!
//! The pristine method keeps ~60 locals. Most are a per-type configuration set by the big `switch (type)`; here that
//! configuration is a pure function ([`cfg`]) of the type, the inputs, the facts service and a snapshot taken when the
//! switch ends (`ai[1]`, `localAI[3]`, `direction`, `wet`, two branch bits). Every phase after the switch recomputes
//! it, so only the few locals the body mutates later live in the state (bits in extra[3]). `targetData` is
//! `GetTargetData()` of the current target: pristine refreshes it after every retarget, and the one place that reads
//! a stale copy (the type 620 swim) takes it before retargeting.
//!
//! Phases:
//!   0      service 10700 (facts: the target sets, `DD2Event.EnemiesShouldChasePlayers`, the target crystal check,
//!          the difficulty-scaled damages) -> 1.
//!   1, 2   the crystal retarget (service 10701 for the Old One's Army types) and the portal-appear flag; then the
//!          type case.
//!   10     ogres: the attack picker and its tracked sounds.             11  drakins: tracked sounds.
//!   20..28 kobolds: the sound slots (service 10702), the explosion (presentation 10701, HitEffect service 10704),
//!          the fuse dusts (presentations 10702/10703).
//!   30..35 wither beasts: slots and sounds (service 10703), the dusts (10704/10705), the local player's buff,
//!          the heal (presentation 10706).
//!   40, 41 javelin throwers / bombers: tracked sounds.
//!   50..52 etherian wyverns: the light (10707), the rise dusts (10708/10709), the gore (10710).
//!   60..64 type 620: tracked sounds, the netOffset dusts (10711..10713), the jump at a target above.
//!   90     the switch ends: snapshot, then the portal fade-in (100..102: sound, dust 10714).
//!   110    type 620 in water: the swim (ends the call). The attack timer; the projectile attack (retarget -> 111,
//!          the shot -> 113).
//!   113    the stuck counter; the teleport (dust 10715, ends the call).
//!   115..117 the idle sound and the retarget.                         118..120 the ranged attack (retarget -> 119,
//!          shot -> 1191).
//!   121    the floor probe, StepUp, the jumps, the portal float; done.
//!
//! Ids: services 10700..10704, presentations 10700..10715 (listed at their constants; C# in NpcStyle107.cs).

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_FACTS: i32 = npc_family_id(107, 0); // i1 mode (1: f0 = ScaledByDifficulty), f0..f3 damage pairs -> int bits | dmgB << 8, float dmgA
pub const S_TARGET: i32 = npc_family_id(107, 1); // NPCUtils.TargetClosestOldOnesInvasion(npc, i1 != 0)
pub const S_KOBOLD: i32 = npc_family_id(107, 2); // i1 = 0 slots invalid, 1 stop both, 2 ignite block, 3 loop sounds
pub const S_WITHER: i32 = npc_family_id(107, 3); // i1 = 0 slot invalid, 1 HitSound + aura pulse, 2 the local player's buff
pub const S_HIT_EFFECT: i32 = npc_family_id(107, 4); // HitEffect()

pub const P_SOUND: i32 = npc_family_id(107, 0); // PlayTrackedSound(SoundID[i1], Center), codes below
pub const P_KOBOLD_BOOM: i32 = npc_family_id(107, 1); // the explosion dust and gore
pub const P_KOBOLD_DUST3: i32 = npc_family_id(107, 2); // fuse dust 213 (its draws in C#)
pub const P_KOBOLD_DUST4: i32 = npc_family_id(107, 3); // fuse dust 6
pub const P_WITHER_DUST7: i32 = npc_family_id(107, 4); // dust 271
pub const P_WITHER_DUST8: i32 = npc_family_id(107, 5); // aura dust 27 at (f0, f1)
pub const P_HEAL: i32 = npc_family_id(107, 6); // HealEffect(i1)
pub const P_WYVERN_LIGHT: i32 = npc_family_id(107, 7); // PlotTileLine(Top, Bottom, width, CastLightOpen)
pub const P_WYVERN_DUST_A: i32 = npc_family_id(107, 8); // dust 236 (localAI[3] >= 100)
pub const P_WYVERN_DUST_B: i32 = npc_family_id(107, 9); // dust 27 (localAI[3] < 100)
pub const P_WYVERN_GORE: i32 = npc_family_id(107, 10); // gore 971/972
pub const P_620_BURST: i32 = npc_family_id(107, 11); // 35 dust 5
pub const P_620_TRAIL: i32 = npc_family_id(107, 12); // 2 dust 5
pub const P_620_SPECK: i32 = npc_family_id(107, 13); // 1 dust 5
pub const P_PORTAL_DUST: i32 = npc_family_id(107, 14); // portal fade-in dust 27
pub const P_TELEPORT_DUST: i32 = npc_family_id(107, 15); // stuck-teleport dust 27

// Sound codes for P_SOUND (NpcStyle107.cs maps them to SoundID).
pub const SND_OGRE_ATTACK: i32 = 0;
pub const SND_OGRE_GROUND_POUND: i32 = 1;
pub const SND_OGRE_SPIT: i32 = 2;
pub const SND_DRAKIN_SHOT: i32 = 3;
pub const SND_DRAKIN_BREATH_IN: i32 = 4;
pub const SND_JAVELIN_ATTACK: i32 = 5;
pub const SND_BOMBER_THROW: i32 = 6;
pub const SND_PORTAL_SPAWN: i32 = 7;
pub const SND_KOBOLD_EXPLOSION: i32 = 8;
pub const SND_OGRE_ROAR: i32 = 9;
pub const SND_GOBLIN_SCREAM: i32 = 10;
pub const SND_JAVELIN_TAUNT: i32 = 11;
pub const SND_BOMBER_SCREAM: i32 = 12;

// Facts bits (extra[0]).
const F_OOA: i32 = 1;
const F_PORTAL: i32 = 2;
const F_CHASE: i32 = 4;
const F_CRYSTAL: i32 = 8;

// Body bits (extra[3]).
const B_FLAG: i32 = 1 << 0;
const B_FLAG2: i32 = 1 << 1;
const B_FLAG25: i32 = 1 << 2;
const B_F18: i32 = 1 << 3;
const B_F19: i32 = 1 << 4;
const B_F20: i32 = 1 << 5;
const B_F22: i32 = 1 << 6;
const B_F24: i32 = 1 << 7;
const B_HVT: i32 = 1 << 8;
const B_KOBOLD: i32 = 1 << 9;
const B_F33: i32 = 1 << 10;
const B_WET: i32 = 1 << 11;

const NUM21: i32 = 30;
const NUM27: i32 = 1;
const PI: f32 = std::f32::consts::PI;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn bit(state: &NpcAiState, b: i32) -> bool {
    state.extra[3] & b != 0
}
fn set_bit(state: &mut NpcAiState, b: i32, on: bool) {
    if on {
        state.extra[3] |= b;
    } else {
        state.extra[3] &= !b;
    }
}
fn fact(state: &NpcAiState, f: i32) -> bool {
    state.extra[0] & f != 0
}

/// The per-type configuration the pristine `switch (type)` leaves in its locals.
#[derive(Clone, Copy)]
struct Cfg {
    num: i32,
    num2: i32,
    num3: f32,
    flag3: bool,
    flag4: bool,
    flag5: bool,
    num4: f32,
    num5: i32,
    num6: i32,
    num7: f32,
    flag12: bool,
    flag15: bool,
    num8: i32,
    num9: i32,
    num10: f32,
    vector: (f32, f32),
    num11: i32,
    num12: i32,
    num13: f32,
    num15: f32,
    num16: f32,
    num18: f32,
    flag16: bool,
    num19: f32,
    num20: f32,
    flag20: bool,
    flag21: bool,
    flag23: bool,
    style: i32,
    num22: i32,
    flag24: bool,
    num23: f32,
    num24: f32,
    num25: f32,
    num26: f32,
    flag27: bool,
    flag30: bool,
}

/// The damage pairs the facts service evaluates (pair A, pair B) and whether pair A is `ScaledByDifficulty(f0)`.
fn damage_pairs(ty: i32) -> (i32, [f32; 4]) {
    match ty {
        576 | 577 => (0, [60.0, 40.0, 40.0, 30.0]),
        570 => (0, [35.0, 25.0, 0.0, 0.0]),
        571 => (0, [60.0, 45.0, 0.0, 0.0]),
        572 | 573 => (1, [80.0, 0.0, 0.0, 0.0]),
        561 => (0, [15.0, 10.0, 0.0, 0.0]),
        562 => (0, [30.0, 20.0, 0.0, 0.0]),
        563 => (0, [45.0, 30.0, 0.0, 0.0]),
        555 => (0, [20.0, 15.0, 0.0, 0.0]),
        556 => (0, [30.0, 25.0, 0.0, 0.0]),
        557 => (0, [40.0, 35.0, 0.0, 0.0]),
        620 => (0, [40.0, 30.0, 0.0, 0.0]),
        _ => (0, [0.0; 4]),
    }
}

fn ramp(la3: f32) -> f32 {
    0.01 + la3 / 60.0 * 0.05
}

fn cfg(state: &NpcAiState) -> Cfg {
    let r = &state.record;
    let input = &state.input;
    let ai1 = state.scratch_f[0];
    let la3 = state.scratch_f[1];
    let dir = state.extra[4];
    let dmg_a = state.extra[1];
    let dmg_b = state.extra[2];
    let chase = fact(state, F_CHASE);
    let mut c = Cfg {
        num: 32,
        num2: 15,
        num3: 9.0,
        flag3: false,
        flag4: false,
        flag5: false,
        num4: 40.0,
        num5: 30,
        num6: 0,
        num7: 0.9,
        flag12: false,
        flag15: true,
        num8: 70,
        num9: 35,
        num10: 11.0,
        vector: (0.0, 0.0),
        num11: 1,
        num12: 81,
        num13: 700.0,
        num15: 0.1,
        num16: 0.5,
        num18: 1.0,
        flag16: false,
        num19: 30.0,
        num20: 0.0,
        flag20: false,
        flag21: false,
        flag23: false,
        style: -1,
        num22: 0,
        flag24: false,
        num23: 1.0,
        num24: 0.07,
        num25: 0.8,
        num26: (r.width / 2 + 6) as f32,
        flag27: false,
        flag30: true,
    };
    match r.npc_type {
        576 | 577 => {
            c.num22 = 700;
            c.style = SND_OGRE_ROAR;
            c.num26 -= 32.0;
            c.flag5 = true;
            c.num6 = 60;
            c.num4 = 130.0;
            c.num5 = 44;
            c.flag21 = chase;
            c.num7 = 0.7;
            match ai1 as i32 {
                0 => c.num5 = 44,
                2 => {
                    c.num5 = 90;
                    c.num4 = 250.0;
                    c.flag4 = true;
                    c.num11 = dmg_a;
                    c.num9 = 36;
                    c.num = 56;
                    c.num2 = 41;
                    c.num3 = 13.0;
                    c.flag3 = true;
                    c.num12 = 683;
                    c.flag15 = false;
                    c.vector = ((-dir * 20) as f32, (r.height / 2 - 1) as f32);
                }
                1 => {
                    c.flag3 = true;
                    c.num5 = 90;
                    c.num4 = 1000.0;
                    c.num6 = 240;
                    c.num11 = dmg_b;
                    c.flag15 = false;
                    c.vector = ((dir * 30) as f32, -70.0);
                    c.num12 = 676;
                }
                _ => {}
            }
        }
        552..=554 => {
            c.style = SND_GOBLIN_SCREAM;
            c.num22 = 1000;
            c.flag5 = true;
            c.flag21 = chase;
            if r.npc_type == 553 {
                c.num24 += 0.01;
                c.num23 += 0.2;
            }
            if r.npc_type == 554 {
                c.num24 += 0.02;
                c.num23 += 0.4;
            }
            if !(la3 >= 60.0) {
                c.num24 = ramp(la3);
            }
        }
        570 | 571 => {
            c.flag21 = chase;
            c.flag24 = true;
            c.flag12 = true;
            c.flag15 = ai1 > 40.0;
            c.num8 = 60;
            c.num9 = 40;
            if r.npc_type == 571 && ai1 > 10.0 && ai1 <= 40.0 && ai1 as i32 % 6 == 0 {
                c.num9 = ai1 as i32 - 1;
            }
            if r.npc_type == 570 && ai1 > 10.0 && ai1 <= 40.0 && ai1 as i32 % 9 == 0 {
                c.num9 = ai1 as i32 - 1;
            }
            c.num12 = 671;
            c.vector.0 += (22 * dir) as f32;
            c.num15 = 0.15;
            c.num16 = 1.5;
            c.num13 = 600.0;
            c.num10 = 13.0;
            c.num18 = 0.0;
            if r.npc_type == 570 {
                c.num16 = 2.5;
            }
            c.num11 = dmg_a;
            c.num23 = 0.77;
            if !(la3 >= 60.0) {
                c.num13 = 1.0;
                c.num24 = ramp(la3);
            }
        }
        572 | 573 => {
            c.flag21 = chase;
            c.num23 = 0.88;
            c.flag5 = true;
            if bit(state, B_KOBOLD) {
                c.num5 = 40;
                c.num4 = 64.0;
                c.num24 = 0.3;
                c.num23 = 4.0;
            } else {
                c.num5 = 40;
                c.num4 = 700.0;
            }
            if !(la3 >= 60.0) {
                c.num24 = ramp(la3);
            }
        }
        568 | 569 => {
            c.num5 = 110;
            c.num24 = 0.16;
            c.num25 = 0.7;
            c.num23 = 1.4;
            c.flag5 = true;
            c.num4 = 600.0;
            c.flag21 = chase;
            if !(la3 >= 60.0) {
                c.num24 = ramp(la3);
            }
        }
        561..=563 => {
            let flag32 = la3 >= 60.0;
            if ai1 == 82.0 {
                c.num22 = 7;
                c.style = SND_JAVELIN_TAUNT;
            }
            c.flag21 = chase;
            c.flag24 = true;
            c.flag12 = true;
            c.flag15 = ai1 > 82.0;
            c.num8 = 90;
            c.num9 = 82;
            c.num12 = if r.npc_type == 563 { 685 } else { 662 };
            c.vector.1 -= 14.0;
            c.num15 = 0.0;
            c.num16 = 0.5;
            c.num13 = 600.0;
            c.num10 = 13.0;
            if !flag32 {
                c.num13 = 1.0;
                c.num24 = ramp(la3);
            }
            match r.npc_type {
                561 => {
                    c.num23 = 0.88;
                    c.num16 = 0.6;
                    c.num11 = dmg_a;
                    c.num10 = 11.5;
                    c.num13 -= 100.0;
                }
                562 => {
                    c.num23 = 0.94;
                    c.num16 = 0.5;
                    c.num11 = dmg_a;
                    c.num10 = 12.2;
                    c.num13 -= 50.0;
                }
                _ => {
                    c.num23 = 1.0;
                    c.num16 = 0.4;
                    c.num11 = dmg_a;
                }
            }
        }
        555..=557 => {
            c.num22 = 800;
            c.style = SND_BOMBER_SCREAM;
            let flag31 = la3 >= 60.0;
            c.flag21 = chase;
            c.flag24 = true;
            c.flag12 = true;
            c.flag15 = ai1 > 18.0;
            c.num8 = 42;
            c.num9 = 18;
            c.num12 = 681;
            c.num11 = 10;
            c.vector.1 -= 14.0;
            c.num15 = 0.4;
            c.num16 = 0.5;
            c.num13 = 280.0;
            c.num10 = 6.0;
            if !flag31 {
                c.num13 = 1.0;
                c.num24 = ramp(la3);
            }
            match r.npc_type {
                555 | 556 => {
                    c.num23 = 0.88;
                    c.num16 = 0.6;
                }
                _ => {
                    c.num23 = 1.12;
                    c.num16 = 0.4;
                }
            }
            c.num11 = dmg_a;
        }
        566 | 567 => {
            c.flag21 = chase;
            let flag33 = bit(state, B_F33);
            if !flag33 {
                c.num24 = 0.0;
                c.flag24 = true;
                c.flag20 = true;
            }
        }
        620 => {
            c.flag27 = bit(state, B_WET);
            c.flag30 = false;
            c.flag16 = true;
            c.num20 = 150.0;
            c.num19 = 20.0;
            c.flag21 = input.day_time == 0;
            c.flag24 = true;
            c.flag12 = true;
            c.flag15 = ai1 > 40.0;
            c.num8 = 60;
            c.num9 = 40;
            if ai1 > 10.0 && ai1 <= 40.0 && ai1 as i32 % 5 == 0 {
                c.num9 = ai1 as i32 - 1;
            }
            c.num12 = 811;
            c.vector.0 -= (4 * dir) as f32;
            c.vector.1 -= 20.0;
            c.num15 = 0.15;
            c.num16 = 2.5;
            c.num13 = 600.0;
            c.num10 = 13.0;
            c.num18 = 0.0;
            c.num11 = dmg_a;
            c.num23 = 8.0;
            c.num24 *= 3.0;
            c.num25 = 0.9;
            if input.day_time != 0 {
                c.flag12 = false;
                c.flag24 = false;
                c.flag23 = true;
            }
        }
        _ => {}
    }
    c
}

/// `GetTargetData()`: (position, size, valid, is an NPC) with the default (zero, invalid) target.
#[derive(Clone, Copy, Default)]
struct Td {
    x: f32,
    y: f32,
    w: i32,
    h: i32,
    valid: bool,
    npc: bool,
}

impl Td {
    fn center(&self) -> (f32, f32) {
        (self.x + fna_div(self.w as f32, 2.0), self.y + fna_div(self.h as f32, 2.0))
    }
    /// `Hitbox` as (x, y, w, h).
    fn hitbox(&self) -> (i32, i32, i32, i32) {
        if self.valid {
            (self.x as i32, self.y as i32, self.w, self.h)
        } else {
            (0, 0, 0, 0)
        }
    }
}

fn td(r: &NpcRecord, ctx: &NpcContext) -> Td {
    match target_data(r, ctx) {
        Some(t) => Td { x: t.0, y: t.1, w: t.2, h: t.3, valid: true, npc: t.4 },
        None => Td::default(),
    }
}

fn hitbox(r: &NpcRecord) -> (i32, i32, i32, i32) {
    (r.position_x as i32, r.position_y as i32, r.width, r.height)
}

fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    len(a.0 - b.0, a.1 - b.1)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn sign_i(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// `nPCTargetingMethod(this, faceTarget, null)`: the Old One's Army search runs in the host (service 10701), the
/// common one natively; either way the next phase is `resume`.
fn retarget(state: &mut NpcAiState, ctx: &NpcContext, face: bool, resume: u16) -> Result<Option<NpcCommand>, i32> {
    if fact(state, F_OOA) {
        return wait(state, resume, svc(S_TARGET, &[face as i32], &[]));
    }
    target_closest(&mut state.record, ctx, face)?;
    goto(state, resume)
}

fn snd(code: i32) -> NpcCommand {
    pres(P_SOUND, &[code], &[])
}

/// Yield `c` and continue at `resume`, or continue directly.
fn maybe(state: &mut NpcAiState, c: Option<NpcCommand>, resume: u16) -> Result<Option<NpcCommand>, i32> {
    match c {
        Some(c) => wait(state, resume, c),
        None => goto(state, resume),
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let server = input.net_mode != 1;
    match state.phase {
        0 => {
            let r = &state.record;
            let flag = r.velocity_x == 0.0 && r.velocity_y == 0.0 && r.just_hit == 0;
            let flag25 = r.direction_y < 0;
            state.extra = [0; 8];
            set_bit(state, B_FLAG, flag);
            set_bit(state, B_FLAG25, flag25);
            let (mode, pairs) = damage_pairs(state.record.npc_type);
            wait(state, 1, svc(S_FACTS, &[mode], &pairs))
        }
        1 => {
            let h = answer(host)?;
            state.extra[0] = h.int_value & 0xff;
            state.extra[2] = h.int_value >> 8;
            state.extra[1] = h.float_value as i32;
            let t = td(&state.record, ctx);
            if t.valid && t.npc && fact(state, F_CRYSTAL) {
                return retarget(state, ctx, true, 2);
            }
            goto(state, 2)
        }
        2 => {
            *host = None;
            let portal = fact(state, F_PORTAL);
            let r = &mut state.record;
            let t = td(r, ctx);
            let mut flag2 = false;
            if portal {
                if t.valid {
                    let c = r.center();
                    let tc = t.center();
                    flag2 = !can_hit(c.0, c.1, 0, 0, tc.0, tc.1, 0, 0)? && (r.direction == sign_i(tc.0 - c.0) || (r.no_gravity != 0 && dist(c, tc) > 50.0 && c.1 > tc.1));
                }
                flag2 &= r.ai[0] <= 0.0;
            }
            if flag2 {
                let tc = t.center();
                if r.velocity_y == 0.0 || (tc.1 - r.center().1).abs() > 800.0 {
                    r.no_gravity = 1;
                    r.no_tile_collide = 1;
                }
            } else {
                r.no_gravity = 0;
                r.no_tile_collide = 0;
            }
            set_bit(state, B_FLAG2, flag2);
            let next = match state.record.npc_type {
                576 | 577 => 10,
                570 | 571 => 11,
                572 | 573 => 20,
                568 | 569 => 30,
                561..=563 => 40,
                555..=557 => 41,
                566 | 567 => 50,
                620 => 60,
                _ => 90,
            };
            goto(state, next)
        }
        // ---- ogres
        10 => {
            let t = td(&state.record, ctx);
            let r = &mut state.record;
            if r.local_ai[0] > 0.0 {
                r.local_ai[0] -= 1.0;
            }
            if r.ai[0] <= 0.0 {
                let num33 = r.ai[1];
                let num34 = dist(r.center(), t.center());
                let num4 = 130.0f32;
                if r.local_ai[3] >= 60.0 {
                    if num34 <= num4 + 300.0 && r.local_ai[0] <= 0.0 {
                        r.ai[1] = 2.0;
                    } else if num34 > num4 + 30.0 {
                        r.ai[1] = 1.0;
                    } else if !(num34 > num4) {
                        r.ai[1] = 0.0;
                        if num33 == 1.0 {
                            r.ai[0] = 0.0;
                        }
                    }
                }
                if num33 != r.ai[1] {
                    r.net_update = 1;
                }
            } else if r.ai[1] == 2.0 {
                r.local_ai[0] = 300.0;
            }
            let mut sound = None;
            let mut num6 = 60;
            match r.ai[1] as i32 {
                0 if r.ai[0] == 40.0 => sound = Some(snd(SND_OGRE_ATTACK)),
                2 if r.ai[0] == 40.0 => sound = Some(snd(SND_OGRE_GROUND_POUND)),
                1 => {
                    num6 = 240;
                    if r.ai[0] == 80.0 {
                        sound = Some(snd(SND_OGRE_SPIT));
                    }
                }
                _ => {}
            }
            if r.ai[0] < -num6 as f32 {
                r.ai[0] = -num6 as f32;
            }
            maybe(state, sound, 90)
        }
        // ---- drakins
        11 => {
            let r = &state.record;
            let mut sound = None;
            if r.ai[0] > 0.0 {
                if r.ai[1] == 40.0 {
                    sound = Some(snd(SND_DRAKIN_SHOT));
                } else if r.ai[1] == 60.0 {
                    sound = Some(snd(SND_DRAKIN_BREATH_IN));
                }
            }
            maybe(state, sound, 90)
        }
        // ---- kobolds
        20 => {
            let c = (state.record.local_ai[3] == 0.0).then(|| svc(S_KOBOLD, &[0], &[]));
            maybe(state, c, 21)
        }
        21 => {
            *host = None;
            if state.record.ai[1] == 2.0 {
                return wait(state, 22, svc(S_KOBOLD, &[1], &[]));
            }
            goto(state, 25)
        }
        22 => {
            answer(host)?;
            let dmg = state.extra[1];
            let r = &mut state.record;
            let (cx, cy) = r.center();
            r.position_x = cx;
            r.position_y = cy;
            r.width = 192;
            r.height = 192;
            let (px, py) = (r.position_x, r.position_y);
            set_center(r, px, py);
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
            r.damage = dmg;
            r.alpha = 255;
            wait(state, 23, pres(P_KOBOLD_BOOM, &[], &[]))
        }
        23 => {
            answer(host)?;
            state.record.ai[0] += 1.0;
            if state.record.ai[0] >= 3.0 {
                return wait(state, 24, snd(SND_KOBOLD_EXPLOSION));
            }
            finish(state)
        }
        24 => {
            answer(host)?;
            state.record.life = 0;
            wait(state, 245, svc(S_HIT_EFFECT, &[], &[]))
        }
        245 => {
            answer(host)?;
            state.record.active = 0;
            finish(state)
        }
        25 => {
            let r = &state.record;
            let c = (r.ai[0] > 0.0 && r.ai[1] == 0.0 && r.life > 0).then(|| svc(S_KOBOLD, &[2], &[]));
            maybe(state, c, 26)
        }
        26 => {
            *host = None;
            let r = &mut state.record;
            if r.ai[0] > 0.0 && r.ai[1] == 1.0 {
                r.ai[0] = 0.0;
                r.ai[1] = 2.0;
                r.net_update = 1;
                return finish(state);
            }
            if r.ai[0] == 1.0 {
                r.ai[1] = 1.0;
            }
            let c = (r.ai[0] == 0.0 && r.ai[1] == 1.0).then(|| svc(S_KOBOLD, &[3], &[]));
            maybe(state, c, 27)
        }
        27 => {
            *host = None;
            let r = &state.record;
            if r.ai[1] > 0.0 && r.ai[0] == 0.0 {
                set_bit(state, B_KOBOLD, true);
                let c = (draw_max(rng, 6)? == 0).then(|| pres(P_KOBOLD_DUST3, &[], &[]));
                return maybe(state, c, 28);
            }
            set_bit(state, B_KOBOLD, false);
            goto(state, 90)
        }
        28 => {
            *host = None;
            let c = (draw_max(rng, 12)? == 0).then(|| pres(P_KOBOLD_DUST4, &[], &[]));
            maybe(state, c, 90)
        }
        // ---- wither beasts
        30 => {
            let c = (state.record.ai[0] == 0.0).then(|| svc(S_WITHER, &[0], &[]));
            maybe(state, c, 31)
        }
        31 => {
            *host = None;
            if state.record.ai[0] != 1.0 {
                return goto(state, 90);
            }
            state.record.ai[0] += 1.0;
            let c = (draw_max(rng, 10)? == 0).then(|| pres(P_WITHER_DUST7, &[], &[]));
            maybe(state, c, 32)
        }
        32 => {
            *host = None;
            wait(state, 33, svc(S_WITHER, &[1], &[]))
        }
        33 => {
            answer(host)?;
            let r = &mut state.record;
            r.local_ai[0] += 1.0;
            let mut c = None;
            if r.local_ai[0] > 60.0 && draw_max(rng, 10)? == 0 {
                let a = next_float(rng) * (PI * 2.0);
                let (rx, ry) = ((a as f64).cos() as f32, (a as f64).sin() as f32);
                let m = 0.3 + 0.7 * next_float(rng);
                let (cx, cy) = r.center();
                let vec = (cx + rx * 400.0 * m, cy + ry * 400.0 * m);
                let (px, py) = ((vec.0 as i32) >> 4, (vec.1 as i32) >> 4);
                if !solid_tile(px, py)? {
                    c = Some(pres(P_WITHER_DUST8, &[], &[vec.0, vec.1]));
                }
            }
            maybe(state, c, 34)
        }
        34 => {
            *host = None;
            let c = (input.net_mode != 2).then(|| svc(S_WITHER, &[2], &[]));
            maybe(state, c, 35)
        }
        35 => {
            *host = None;
            let r = &mut state.record;
            if r.ai[1] > 0.0 {
                r.ai[1] -= 1.0;
            }
            if !(r.ai[1] <= 0.0) {
                return goto(state, 90);
            }
            r.ai[1] = 60.0;
            if server {
                let mut num48 = r.life_max / 20;
                if num48 > r.life_max - r.life {
                    num48 = r.life_max - r.life;
                }
                if num48 > 0 {
                    r.life += num48;
                    r.net_update = 1;
                    return wait(state, 90, pres(P_HEAL, &[num48], &[]));
                }
            }
            goto(state, 90)
        }
        // ---- javelin throwers, bombers
        40 => {
            let c = (state.record.ai[1] == 82.0).then(|| snd(SND_JAVELIN_ATTACK));
            maybe(state, c, 90)
        }
        41 => {
            let c = (state.record.ai[1] == 18.0).then(|| snd(SND_BOMBER_THROW));
            maybe(state, c, 90)
        }
        // ---- etherian wyverns
        50 => wait(state, 51, pres(P_WYVERN_LIGHT, &[], &[])),
        51 => {
            answer(host)?;
            let flag33 = state.record.local_ai[3] >= 120.0;
            set_bit(state, B_F33, flag33);
            let r = &mut state.record;
            if flag33 {
                r.dont_take_damage = 0;
                return goto(state, 90);
            }
            r.dont_take_damage = 1;
            r.velocity_x = 0.0;
            r.ai[3] = 0.0;
            if r.local_ai[3] == 0.0 {
                r.alpha = 255;
            }
            r.local_ai[3] += 1.0;
            if r.local_ai[3] >= 110.0 {
                r.alpha -= 26;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
            }
            state.extra[5] = 0;
            goto(state, 52)
        }
        52 => {
            *host = None;
            let num41 = state.record.local_ai[3];
            loop {
                let k = state.extra[5];
                let more = if num41 >= 100.0 {
                    let num42 = state.record.local_ai[3] as i32 / 20;
                    k < num42 * 2
                } else {
                    let num45 = state.record.local_ai[3] as i32 / 10;
                    (k as f32) < num45 as f32 * 1.3
                };
                if !more {
                    break;
                }
                state.extra[5] = k + 1;
                if draw_max(rng, 5)? == 0 {
                    let id = if num41 >= 100.0 { P_WYVERN_DUST_A } else { P_WYVERN_DUST_B };
                    return wait(state, 52, pres(id, &[], &[]));
                }
            }
            let c = (num41 > 100.0 && num41 as i32 % 4 == 0).then(|| pres(P_WYVERN_GORE, &[], &[]));
            maybe(state, c, 90)
        }
        // ---- type 620
        60 => {
            let r = &state.record;
            let mut c = None;
            if r.ai[0] > 0.0 {
                if r.ai[1] == 40.0 {
                    c = Some(snd(SND_DRAKIN_SHOT));
                } else if r.ai[1] == 60.0 {
                    c = Some(snd(SND_DRAKIN_BREATH_IN));
                }
            }
            maybe(state, c, 61)
        }
        61 => {
            *host = None;
            let r = &mut state.record;
            r.position_x += r.net_offset_x;
            r.position_y += r.net_offset_y;
            if r.alpha == 255 {
                r.sprite_direction = r.direction;
                r.velocity_y = -6.0;
                r.net_update = 1;
                return wait(state, 62, pres(P_620_BURST, &[], &[]));
            }
            goto(state, 62)
        }
        62 => {
            *host = None;
            let r = &mut state.record;
            r.alpha -= 15;
            if r.alpha < 0 {
                r.alpha = 0;
            }
            let c = (r.alpha != 0).then(|| pres(P_620_TRAIL, &[], &[]));
            maybe(state, c, 63)
        }
        63 => {
            *host = None;
            let c = (draw_max(rng, 3)? == 0).then(|| pres(P_620_SPECK, &[], &[]));
            maybe(state, c, 64)
        }
        64 => {
            *host = None;
            let t = td(&state.record, ctx);
            let r = &mut state.record;
            r.position_x -= r.net_offset_x;
            r.position_y -= r.net_offset_y;
            if input.day_time == 0 {
                let th = t.hitbox();
                let tb = th.1 + th.3;
                let mh = hitbox(r);
                let jump = r.velocity_y == 0.0
                    && (tb as f32) < top(r).1
                    && (r.center().0 - (th.0 + th.2 / 2) as f32).abs() < (r.width * 3) as f32
                    && can_hit(mh.0 as f32, mh.1 as f32, mh.2, mh.3, th.0 as f32, th.1 as f32, th.2, th.3)?;
                if jump {
                    let num32 = ((bottom(r).1 - 16.0 - tb as f32) / 16.0) as i32;
                    if num32 < 27 {
                        r.velocity_y = if num32 < 11 {
                            -11.0
                        } else if num32 < 15 {
                            -13.0
                        } else if num32 < 19 {
                            -14.0
                        } else {
                            -15.9
                        };
                    }
                }
            }
            goto(state, 90)
        }
        // ---- the switch ends
        90 => {
            *host = None;
            state.scratch_f[0] = state.record.ai[1];
            state.scratch_f[1] = state.record.local_ai[3];
            state.extra[4] = state.record.direction;
            let wet = state.record.wet != 0;
            set_bit(state, B_WET, wet);
            let c = cfg(state);
            set_bit(state, B_F18, true);
            set_bit(state, B_F19, false);
            set_bit(state, B_F20, c.flag20);
            set_bit(state, B_F22, false);
            set_bit(state, B_F24, c.flag24);
            if !fact(state, F_PORTAL) {
                return goto(state, 110);
            }
            let r = &mut state.record;
            if r.local_ai[3] == 0.0 {
                r.alpha = 255;
            }
            let c = (r.local_ai[3] == 30.0).then(|| snd(SND_PORTAL_SPAWN));
            maybe(state, c, 101)
        }
        101 => {
            *host = None;
            let r = &mut state.record;
            if r.local_ai[3] < 60.0 {
                r.local_ai[3] += 1.0;
                r.alpha -= 5;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
                state.extra[5] = 0;
                state.extra[6] = r.local_ai[3] as i32 / 10;
                return goto(state, 102);
            }
            goto(state, 110)
        }
        102 => {
            *host = None;
            let maxv = if matches!(state.record.npc_type, 576 | 577) { 1 } else { 5 };
            while state.extra[5] < state.extra[6] {
                state.extra[5] += 1;
                if draw_max(rng, maxv)? == 0 {
                    return wait(state, 102, pres(P_PORTAL_DUST, &[], &[]));
                }
            }
            goto(state, 110)
        }
        110 => {
            *host = None;
            let c = cfg(state);
            if c.flag27 {
                swim_620(state, ctx)?;
                return finish(state);
            }
            let t = td(&state.record, ctx);
            let mut flag = bit(state, B_FLAG);
            let mut flag18 = bit(state, B_F18);
            let mut flag22 = bit(state, B_F22);
            let mut flag24 = bit(state, B_F24);
            let mut flag20 = bit(state, B_F20);
            let r = &mut state.record;
            if (c.flag12 | c.flag5) && r.ai[0] > 0.0 {
                flag18 = false;
            }
            if c.flag12 && r.ai[1] > 0.0 {
                flag22 = true;
            }
            if c.flag5 && r.ai[0] > 0.0 {
                flag22 = true;
            }
            if c.flag5 {
                if r.ai[0] < 0.0 {
                    r.ai[0] += 1.0;
                    flag = false;
                }
                if r.ai[0] == 0.0 && r.velocity_y == 0.0 && t.valid {
                    let tc = t.center();
                    let c2 = r.center();
                    let sees = can_hit(r.position_x, r.position_y, r.width, r.height, t.x, t.y, t.w, t.h)?
                        || crate::tile_grid::projectile_can_hit_line(r.position_x, r.position_y, r.width, r.height, t.x, t.y, t.w, t.h, input.max_tiles_x, input.max_tiles_y)?;
                    if sees && len(tc.0 - c2.0, tc.1 - c2.1) < c.num4 {
                        r.ai[0] = c.num5 as f32;
                        r.net_update = 1;
                    }
                }
                if r.ai[0] > 0.0 {
                    r.sprite_direction = r.direction * NUM27;
                    r.velocity_x *= c.num7;
                    flag24 = true;
                    flag20 = true;
                    r.ai[3] = 0.0;
                    r.net_update = 1;
                    r.ai[0] -= 1.0;
                    if r.ai[0] == 0.0 {
                        r.ai[0] = -c.num6 as f32;
                        r.net_update = 1;
                    }
                }
            }
            let attack = c.flag3 && r.ai[0] > 0.0;
            set_bit(state, B_FLAG, flag);
            set_bit(state, B_F18, flag18);
            set_bit(state, B_F22, flag22);
            set_bit(state, B_F24, flag24);
            set_bit(state, B_F20, flag20);
            if attack {
                if c.flag15 {
                    return retarget(state, ctx, true, 112);
                }
                return goto(state, 112);
            }
            goto(state, 113)
        }
        112 => {
            *host = None;
            let c = cfg(state);
            if state.record.ai[0] == c.num9 as f32 {
                let (cmd, _) = aim_and_shoot(state, ctx, rng, &c, false)?;
                return maybe(state, cmd, 113);
            }
            goto(state, 113)
        }
        113 => {
            *host = None;
            let c = cfg(state);
            let t = td(&state.record, ctx);
            let mut flag19 = bit(state, B_F19);
            let flag18 = bit(state, B_F18);
            let r = &mut state.record;
            if c.flag4 && r.ai[0] > 0.0 {
                if r.velocity_y != 0.0 && r.ai[0] < c.num2 as f32 {
                    r.ai[0] = c.num2 as f32;
                }
                if r.ai[0] == c.num as f32 {
                    r.velocity_y = -c.num3;
                }
            }
            if flag18 {
                if r.velocity_y == 0.0 && r.velocity_x * (r.direction as f32) < 0.0 {
                    flag19 = true;
                }
                if (r.position_x == r.old_position_x || r.ai[3] >= NUM21 as f32) | flag19 {
                    r.ai[3] += 1.0;
                } else if r.velocity_x.abs() > 0.9 && r.ai[3] > 0.0 {
                    r.ai[3] -= 1.0;
                }
                if r.ai[3] > (NUM21 * 10) as f32 {
                    r.ai[3] = 0.0;
                }
                if r.just_hit != 0 && !c.flag30 {
                    r.ai[3] = 0.0;
                }
                if intersects(t.hitbox(), hitbox(r)) {
                    r.ai[3] = 0.0;
                }
                if r.ai[3] == NUM21 as f32 {
                    r.net_update = 1;
                    if c.flag30 {
                        r.no_gravity = 1;
                        r.no_tile_collide = 1;
                        r.position_x += (r.direction * r.width * 2) as f32;
                        set_bit(state, B_F19, flag19);
                        state.extra[5] = 0;
                        return goto(state, 114);
                    }
                }
            }
            set_bit(state, B_F19, flag19);
            goto(state, 115)
        }
        114 => {
            *host = None;
            let maxv = if matches!(state.record.npc_type, 576 | 577) { 1 } else { 5 };
            while state.extra[5] < 20 {
                state.extra[5] += 1;
                if draw_max(rng, maxv)? == 0 {
                    return wait(state, 114, pres(P_TELEPORT_DUST, &[], &[]));
                }
            }
            finish(state)
        }
        115 => {
            *host = None;
            let c = cfg(state);
            if !bit(state, B_F20) {
                if (state.record.ai[3] < NUM21 as f32) & c.flag21 {
                    let s = (c.num22 > 0 && draw_max(rng, c.num22)? == 0).then(|| snd(c.style));
                    return maybe(state, s, 116);
                } else if !bit(state, B_F22) {
                    let r = &mut state.record;
                    if c.flag23 {
                        if r.time_left > 10 {
                            r.time_left = 10;
                        }
                        r.despawn_encouraged = 1;
                    }
                    if r.velocity_x == 0.0 {
                        if r.velocity_y == 0.0 {
                            r.ai[2] += 1.0;
                            if r.ai[2] >= 2.0 {
                                r.direction *= -1;
                                r.sprite_direction = r.direction * NUM27;
                                r.ai[2] = 0.0;
                                r.net_update = 1;
                            }
                        }
                    } else if r.ai[2] != 0.0 {
                        r.ai[2] = 0.0;
                        r.net_update = 1;
                    }
                    if r.direction == 0 {
                        r.direction = 1;
                    }
                }
            }
            goto(state, 118)
        }
        116 => {
            *host = None;
            let hvt = has_valid_target(&state.record, ctx);
            set_bit(state, B_HVT, hvt);
            retarget(state, ctx, true, 117)
        }
        117 => {
            *host = None;
            if bit(state, B_HVT) != has_valid_target(&state.record, ctx) {
                state.record.net_update = 1;
            }
            goto(state, 118)
        }
        118 => {
            *host = None;
            let c = cfg(state);
            let flag24 = bit(state, B_F24);
            let r = &mut state.record;
            if !flag24 {
                walk(r, &c);
            }
            if !c.flag12 {
                return goto(state, 121);
            }
            if r.confused != 0 {
                r.ai[0] = 0.0;
                return goto(state, 121);
            }
            if r.ai[1] > 0.0 {
                r.ai[1] -= 1.0;
            }
            if r.just_hit != 0 {
                r.ai[1] = c.num19;
                r.ai[0] = 0.0;
            }
            if r.ai[0] > 0.0 {
                if c.flag15 {
                    return retarget(state, ctx, true, 119);
                }
                return goto(state, 119);
            }
            goto(state, 120)
        }
        119 => {
            *host = None;
            let c = cfg(state);
            let mut cmd = None;
            if state.record.ai[1] == c.num9 as f32 {
                let (shot_cmd, v9) = aim_and_shoot(state, ctx, rng, &c, true)?;
                cmd = shot_cmd;
                let r = &mut state.record;
                set_attack_dir(r, v9, &c);
            }
            maybe(state, cmd, 1191)
        }
        1191 => {
            *host = None;
            let c = cfg(state);
            let r = &mut state.record;
            if r.velocity_y != 0.0 || r.ai[1] <= 0.0 {
                let flag37 = c.num20 != 0.0 && r.ai[1] <= 0.0;
                r.ai[0] = 0.0;
                r.ai[1] = if flag37 { c.num20 } else { 0.0 };
            } else {
                r.velocity_x *= 0.9;
                r.sprite_direction = r.direction * NUM27;
            }
            goto(state, 120)
        }
        120 => {
            *host = None;
            let c = cfg(state);
            let t = td(&state.record, ctx);
            let r = &mut state.record;
            if r.ai[0] <= 0.0 && r.velocity_y == 0.0 && r.ai[1] <= 0.0 && t.valid && can_hit(r.position_x, r.position_y, r.width, r.height, t.x, t.y, t.w, t.h)? {
                let tc = t.center();
                let cc = r.center();
                let v12 = (tc.0 - cc.0, tc.1 - cc.1);
                if len(v12.0, v12.1) < c.num13 {
                    r.net_update = 1;
                    r.velocity_x *= 0.5;
                    r.ai[0] = 3.0;
                    r.ai[1] = c.num8 as f32;
                    set_attack_dir(r, v12, &c);
                }
            }
            if r.ai[0] <= 0.0 {
                let flag38 = dist(r.center(), t.center()) < 0.0;
                if flag38 && crate::tile_grid::projectile_can_hit_line(r.position_x, r.position_y, r.width, r.height, t.x, t.y, t.w, t.h, input.max_tiles_x, input.max_tiles_y)? {
                    r.ai[3] = 0.0;
                }
                if (r.velocity_x < -c.num23 || r.velocity_x > c.num23) | flag38 {
                    if r.velocity_y == 0.0 {
                        r.velocity_x *= c.num25;
                    }
                } else if (r.velocity_x < c.num23 && r.direction == 1) || (r.velocity_x > -c.num23 && r.direction == -1) {
                    r.velocity_x = (r.velocity_x + c.num24 * r.direction as f32).clamp(-c.num23, c.num23);
                }
            }
            goto(state, 121)
        }
        121 => {
            *host = None;
            ground(state, ctx)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The aimed shot shared by the two projectile attacks; `ranged` is the flag12 form (spawn offset by the spread
/// vector) rather than the flag3 form (offset by the aim). Answers the spawn (None on a client) and the aim vector.
fn aim_and_shoot(state: &NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, c: &Cfg, ranged: bool) -> Result<(Option<NpcCommand>, (f32, f32)), i32> {
    let r = &state.record;
    let (cx, cy) = r.center();
    let origin = (cx + c.vector.0, cy + c.vector.1);
    let (tx, ty) = td(r, ctx).center();
    let mut v = (tx - origin.0, ty - origin.1);
    v.1 -= v.0.abs() * c.num15;
    let n = if (v.0 == 0.0 && v.1 == 0.0) || v.0.is_nan() || v.1.is_nan() { (0.0, -1.0) } else { normalize(v.0, v.1) };
    let aim = (n.0 * c.num10, n.1 * c.num10);
    // num17 is 1 for every type of this style; vector2 is always null: one shot with a RandomVector2 spread.
    let span = c.num16 - -c.num16;
    let rx = span * rng.next_double() as f32 + -c.num16;
    let ry = span * rng.next_double() as f32 + -c.num16;
    let vel = (aim.0 + rx, aim.1 + ry);
    let pos = if ranged { (origin.0 + vel.0 * c.num18, origin.1 + vel.1 * c.num18) } else { (origin.0 + aim.0 * c.num18, origin.1 + aim.1 * c.num18) };
    let cmd = (state.input.net_mode != 1).then(|| projectile(pos.0, pos.1, vel.0, vel.1, c.num12, c.num11, 0.0, state.input.my_player, 0.0, 0.0));
    Ok((cmd, aim))
}

/// The attack pose from an aim vector (`ai[0]` 1..5) and, with flag16, the facing.
fn set_attack_dir(r: &mut NpcRecord, v: (f32, f32), c: &Cfg) {
    if v.1.abs() > v.0.abs() * 2.0 {
        r.ai[0] = if v.1 > 0.0 { 1.0 } else { 5.0 };
    } else if v.0.abs() > v.1.abs() * 2.0 {
        r.ai[0] = 3.0;
    } else {
        r.ai[0] = if v.1 > 0.0 { 2.0 } else { 4.0 };
    }
    if c.flag16 {
        r.direction = if v.0 > 0.0 { 1 } else { -1 };
    }
}

/// The `!flag24` walk.
fn walk(r: &mut NpcRecord, c: &Cfg) {
    if r.velocity_x < -c.num23 || r.velocity_x > c.num23 {
        if r.velocity_y == 0.0 {
            r.velocity_x *= c.num25;
            r.velocity_y *= c.num25;
        }
    } else if (r.velocity_x < c.num23 && r.direction == 1) || (r.velocity_x > -c.num23 && r.direction == -1) {
        r.velocity_x = (r.velocity_x + c.num24 * r.direction as f32).clamp(-c.num23, c.num23);
    }
}

/// Type 620 in water (flag27): swim at the target it had before this retarget; ends the call.
fn swim_620(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let t = td(&state.record, ctx);
    let r = &mut state.record;
    r.no_gravity = 1;
    target_closest(r, ctx, false)?;
    if r.collide_x != 0 {
        r.velocity_x = -r.old_velocity_x;
    }
    if r.velocity_x != 0.0 {
        r.direction = r.direction.signum();
    }
    let (num28, num29, num30) = (5.0f32, 3.0f32, 8.0f32);
    if can_hit(r.position_x, r.position_y, r.width, r.height, t.x, t.y, t.w, t.h)? {
        let tc = t.center();
        let cc = r.center();
        let (nx, ny) = normalize(tc.0 - cc.0, tc.1 - cc.1);
        let (vx, vy) = (nx * num28, ny * num28);
        r.velocity_x = lerp(r.velocity_x, vx, 0.05);
        r.velocity_y = lerp(r.velocity_y, vy, 0.05);
        return Ok(());
    }
    let mut num53 = num28;
    if r.velocity_y > 0.0 {
        num53 = num29;
    }
    if r.velocity_y < 0.0 {
        num53 = num30;
    }
    let (nx, ny) = normalize(r.direction as f32, -1.0);
    let (vx, vy) = (nx * num53, ny * num53);
    let amount = if num53 < num28 { 0.04 } else { 0.1 };
    r.velocity_x = lerp(r.velocity_x, vx, amount);
    r.velocity_y = lerp(r.velocity_y, vy, amount);
    Ok(())
}

/// `Framing.GetTileSafely`-style cell: (nactive, solid, top slope); an absent or outside cell is an empty tile.
fn cell(x: i32, y: i32) -> Result<(bool, bool, bool), i32> {
    Ok(match crate::tile_grid::projectile_golf_cell(x, y)? {
        Some(c) => (c.nactive, c.solid, c.slope == 1 || c.slope == 2),
        None => (false, false, false),
    })
}

/// The floor probe, StepUp, the obstacle jumps and the portal float.
fn ground(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let input = state.input;
    let c = cfg(state);
    let flag = bit(state, B_FLAG);
    let flag2 = bit(state, B_FLAG2);
    let flag25 = bit(state, B_FLAG25);
    let portal = fact(state, F_PORTAL);
    let t = td(&state.record, ctx);
    let r = &mut state.record;
    let mut flag35 = false;
    if r.velocity_y == 0.0 {
        let mut num59 = (bottom(r).1 + 7.0) as i32 / 16;
        let num60 = r.position_x as i32 / 16;
        let num61 = (r.position_x + r.width as f32) as i32 / 16;
        let mut x = num60;
        while x <= num61 {
            x = x.clamp(0, input.max_tiles_x);
            num59 = num59.clamp(0, input.max_tiles_y);
            match crate::tile_grid::projectile_golf_cell(x, num59)? {
                None => return Ok(()),
                Some(cl) => {
                    if cl.nactive && cl.solid {
                        flag35 = true;
                        break;
                    }
                }
            }
            x += 1;
        }
    }
    let (pcx, pcy) = r.center();
    let (tx, ty) = ((pcx as i32) >> 4, (pcy as i32) >> 4);
    if in_world(&input, tx, ty, 5) && r.no_gravity == 0 {
        step_up(r, &input, 1, false, 0)?;
    }
    if flag35 {
        let num63 = (r.center().0 + c.num26 * r.direction as f32) as i32 / 16;
        let num64 = (bottom(r).1 as i32 - 15) / 16;
        let flag39 = r.position_y + r.height as f32 - (num64 * 16) as f32 > 20.0;
        let t1 = cell(num63 + r.direction, num64 + 1)?;
        let t2 = cell(num63, num64 + 1)?;
        let t3 = cell(num63, num64)?;
        let t4 = cell(num63, num64 - 1)?;
        let t5 = cell(num63, num64 - 2)?;
        let t6 = cell(num63, num64 - 3)?;
        let num66 = r.sprite_direction * NUM27;
        if r.velocity_x * num66 as f32 > 0.0 {
            if r.height >= 32 && t5.0 && t5.1 {
                r.net_update = 1;
                r.velocity_y = -7.0;
                if t6.0 && t6.1 {
                    r.velocity_y = -8.0;
                }
            } else if t4.0 && t4.1 {
                r.velocity_y = -6.0;
                r.net_update = 1;
            } else if flag39 && t3.0 && !t3.2 && t3.1 {
                r.velocity_y = -5.0;
                r.net_update = 1;
            } else if flag25 && (!t2.0 || !t2.1) && (!t1.0 || !t1.1) {
                r.velocity_x *= 1.5;
                r.velocity_y = -8.0;
                r.net_update = 1;
            }
            if (r.velocity_y == 0.0) & flag && r.ai[3] == 1.0 {
                r.velocity_y = -5.0;
                r.net_update = 1;
            }
        }
    }
    if !flag2 || r.no_tile_collide == 0 {
        return Ok(());
    }
    r.wet = 0;
    if portal {
        if r.alpha < 60 {
            r.alpha += 20;
        }
        r.local_ai[3] = 40.0;
    }
    let flag43 = r.velocity_y == 0.0;
    let tc = t.center();
    if (r.center().0 - tc.0).abs() > 200.0 {
        r.direction = if tc.0 > r.center().0 { 1 } else { -1 };
        r.sprite_direction = r.direction;
        r.velocity_x = lerp(r.velocity_x, r.direction as f32, 0.05);
    }
    let num67 = 80;
    let num68 = r.height;
    let v14 = (r.center().0 - (num67 / 2) as f32, r.position_y + r.height as f32 - num68 as f32);
    let flag44 = r.position_y + (r.height as f32) < t.y + t.h as f32 - 16.0;
    let cc = r.center();
    if flag44 {
        r.velocity_y += 0.5;
    } else if solid_collision(v14.0, v14.1, num67, num68, false, &input)? || tc.1 - cc.1 < -100.0 || (tc.1 - cc.1 < 10.0 && (tc.0 - cc.0).abs() < 60.0) {
        if r.velocity_y > 0.0 {
            r.velocity_y = 0.0;
        }
        if (r.velocity_y as f64) > -0.2 {
            r.velocity_y -= 0.025;
        } else {
            r.velocity_y -= 0.2;
        }
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
    } else {
        if r.velocity_y < 0.0 {
            r.velocity_y = 0.0;
        }
        if (r.velocity_y as f64) < 0.1 {
            r.velocity_y += 0.025;
        } else {
            r.velocity_y += 0.5;
        }
    }
    if r.velocity_y > 10.0 {
        r.velocity_y = 10.0;
    }
    if flag43 {
        r.velocity_y = 0.0;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    fn facts(bits: i32, dmg_a: f32, dmg_b: i32) -> impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult {
        move |c, _| {
            if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_FACTS {
                NpcHostResult { int_value: bits | dmg_b << 8, float_value: dmg_a, ..NpcHostResult::default() }
            } else {
                NpcHostResult::default()
            }
        }
    }

    fn walker(ty: i32) -> NpcRecord {
        let mut n = npc(107, ty);
        n.width = 18;
        n.height = 40;
        n.local_ai[3] = 60.0;
        n
    }

    #[test]
    fn goblin_walks_toward_the_target() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = walker(552);
            n.velocity_x = 0.5;
            n.velocity_y = 0.5;
            let (r, cs) = run(advance, n, input(), &ps, &ns, 1, facts(F_OOA | F_PORTAL | F_CHASE, 0.0, 0)).unwrap();
            let k = ids(&cs);
            assert_eq!(k[0], (NPC_CMD_SERVICE, S_FACTS));
            assert!(k.contains(&(NPC_CMD_SERVICE, S_TARGET)), "the OOA retarget runs in the host: {k:?}");
            assert!({ r.velocity_x } > 0.5, "accelerates toward the target on the right");
        });
    }

    #[test]
    fn javelin_thrower_throws_on_its_frame() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = walker(561);
            n.ai = [3.0, 83.0, 0.0, 0.0];
            let (r, cs) = run(advance, n, input(), &ps, &ns, 2, facts(F_OOA | F_CHASE, 12.0, 0)).unwrap();
            let shot = cs.iter().find(|c| c.kind == NPC_CMD_SPAWN_PROJECTILE).expect("throws");
            assert_eq!(({ shot.ints }[0], { shot.ints }[1]), (662, 12));
            assert!({ shot.floats }[2] > 0.0);
            assert_eq!({ r.ai }[1], 82.0);
        });
    }

    #[test]
    fn kobold_explodes() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = walker(572);
            n.ai = [2.0, 2.0, 0.0, 0.0];
            let (r, cs) = run(advance, n, input(), &ps, &ns, 3, facts(F_OOA, 50.0, 0)).unwrap();
            let k = ids(&cs);
            assert!(k.ends_with(&[(NPC_CMD_SERVICE, S_KOBOLD), (NPC_CMD_PRESENTATION, P_KOBOLD_BOOM), (NPC_CMD_PRESENTATION, P_SOUND), (NPC_CMD_SERVICE, S_HIT_EFFECT)]), "{k:?}");
            assert_eq!(({ r.width }, { r.damage }, { r.active }, { r.life }), (192, 50, 0, 0));
        });
    }

    #[test]
    fn wyvern_rises_with_dust_and_portal_fades() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = walker(566);
            n.local_ai[3] = 105.0;
            let (r, cs) = run(advance, n, input(), &ps, &ns, 4, facts(F_OOA | F_PORTAL, 0.0, 0)).unwrap();
            assert_eq!(ids(&cs)[1], (NPC_CMD_PRESENTATION, P_WYVERN_LIGHT));
            assert_eq!({ r.local_ai }[3], 106.0);
            assert_eq!({ r.dont_take_damage }, 1);
        });
    }

    #[test]
    fn blood_moon_620_dusts_and_drifts() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = walker(620);
            n.alpha = 255;
            let (r, cs) = run(advance, n, input(), &ps, &ns, 5, facts(0, 30.0, 0)).unwrap();
            let k = ids(&cs);
            assert!(k.contains(&(NPC_CMD_PRESENTATION, P_620_BURST)) && k.contains(&(NPC_CMD_PRESENTATION, P_620_TRAIL)));
            assert!(!k.contains(&(NPC_CMD_SERVICE, S_TARGET)), "type 620 targets natively");
            assert_eq!({ r.alpha }, 240);
            assert_eq!(({ r.position_x }, { r.velocity_y }), (400.0, -6.0));
        });
    }
}
