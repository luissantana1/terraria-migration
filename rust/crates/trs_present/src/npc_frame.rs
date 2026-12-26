//! Draw-time NPC frame selection (plan 69, 7c part 3): the part of vanilla's `NPC.FindFrame` that only drawing reads,
//! run by the presentation side from the snapshot, once per draw tick per NPC, with the presentation state kept per
//! NPC slot (the decision of 2026-12-06 and the 7c audit, 2026-12-07: `frame` and `frameCounter` of draw-only types are
//! not simulated).
//!
//! Source: pristine `NPC.cs` `FindFrame` (67547-78323), the `switch (type)` cases below; index units (`num` is 1, as on a
//! server: `frame.Y` is the frame index). Each case group is one entry in [`advance`], keyed by the type list vanilla
//! writes (mod-readiness rule 3: a mod adds a group by adding a function and one arm).
//!
//! Ported in this step:
//! * the walk group of `case 1:` (NPC.cs 71715-71760): types 1, 16, 59, 71, 81, 138, 147, 183, 184, 204, 225, 333-336, 535,
//!   537, 658, 659, 667, 676. Not 302 and 304 (their `spriteDirection = direction` is drawn too: not in this step).
//! * the flyer frame of `case 2:` (NPC.cs 74941-75010): types 2, 23, 121, 169, 190-194, 317, 318, 660. The frame part only:
//!   the rotation and `spriteDirection` of the group are drawn at draw time too and are not in this step, and neither is
//!   the `localAI[0]` write of 121 and 660 (it reads the AI's `localAI`, which the presentation does not own), so 121, 660
//!   and 23 (dust) are not in this step either. Types in this step: 2, 169, 190-194, 317, 318.
//!
//! What it needs from the snapshot: `velocity` and `ai_action`. `ai_action` is set by the AI (`AI_001_Slimes` sets it to 1
//! for the walk group's type 1), so the snapshot must carry it: that is a snapshot layout change (version 3, the host
//! packs it) and is not made yet, see the plan's 7c part 3 status. Until then the caller passes `ai_action` from its own
//! record and the check marks the gap.

use crate::cantalk::talk_row;
use crate::npc_frame_count::frame_count;
use crate::npc_town_sets::town_row;
use trs_world::rng::UnifiedRandom;

/// What the town block's effect branches spawn in one call (NPC.cs 69815-69856 for `ai[0]` 11, 69884-69891 for 6, 70077-70083
/// for 24): the spawns are presentation, made by the caller from the presentation stream (plan 69, 7c part 3). The random
/// draws are made here, from the presentation `rng`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameEffects {
    /// `Dust.NewDust(..., 216, ...)` calls this tick: 0, or `3 + Main.rand.Next(4)` at `frameCounter` 50 (`ai[0]` 11). The
    /// caller places them at `Center + UnitX * -direction * 8 - One * 5 + UnitY * 8`, size 3x6, speed `-direction`, then
    /// halves the velocity and sets the scale to 0.8.
    pub dust: u32,
    /// `Gore.NewGore(..., Main.rand.Next(580, 583))` this tick (1 in 30 at `frameCounter` 50, `ai[0]` 11).
    pub gore_type: Option<i32>,
    /// `EmoteBubble.NewBubble(emote, ..., time)` this tick: `(emote, time)`. `ai[0]` 11 gives (89, 90) at `frameCounter` 20 on
    /// frame 0; `ai[0]` 24 gives (87, 60) at 60 and (3, 90) at 150. The anchor is the NPC.
    pub emote: Option<(i32, i32)>,
    /// `ai[0]` 6's dust burst this tick (NPC.cs 69884-69891), if any.
    pub burst: Option<DustBurst>,
    /// `EmoteBubble.NewBubbleNPC(anchor = this NPC, time)` this tick, with the emote picked by `PickNPCEmote` (no other
    /// anchor): the time (112 or 60). `ai[0]` 7/19 (NPC.cs 69898-69932) at frameCounter 16 and 160. The caller picks the
    /// emote with `emote::new_bubble_npc` right after the call (no other draw of this NPC comes between).
    pub pick_bubble: Option<PickBubble>,
    /// `EmoteBubble.NewBubble` x2 of `ai[0]` 16 (NPC.cs 70366-70367, 70374-70375): the emote of the NPC itself and the
    /// neighbour's emote, both at `time` (45 or 75). The emotes are fixed (36-38, 33-35 at the 160 frame), not picked.
    pub pair: Option<EmotePair>,
    /// 574/575's flame dust this tick (NPC.cs 68790-68840), if any.
    pub flame: Option<FlameDust>,
    /// 23's dust this call (NPC.cs 74955-74961): `Dust.NewDust(position - velocity, width, height, 6, velocity * 0.2, 100,
    /// default, 2f)`, no gravity, its velocity times 0.3.
    pub meteor_dust: bool,
    /// A `Dust.NewDust` call of the snapshot-data singles (plan 69, 7c part 5): 60's and 151's dust every call, 150's and
    /// 634's one in ten, 589's four at frame 9. Not compared by the sweep (the probe counts the kinds 139-142 and 216 only).
    pub npc_dust: Option<FrameDust>,
}

/// One `Dust.NewDust(position + offset, size, kind, speed, alpha, default, scale)` call of a draw-time `FindFrame` (`count`
/// times), then `noGravity`, `noLight` and the dust velocity times `slow`. `size` `None` is the NPC's own `width`/`height`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameDust {
    pub offset: [f32; 2],
    pub size: Option<(i32, i32)>,
    pub kind: i32,
    pub speed: [f32; 2],
    pub alpha: i32,
    pub scale: f32,
    pub no_gravity: bool,
    pub no_light: bool,
    pub slow: f32,
    pub count: u32,
}

/// 574/575's flame dust (NPC.cs 68790-68840), at `vector4 = Center + offset`. `burst`: the 8 dust (kind 6, alpha 100,
/// velocity * 3, scale 0.6, fadeIn 1.2, no gravity, no light) when the frame reaches 9. `pair_max`: the two
/// `Main.rand.Next(max) == 0` dust after it (kind 6, alpha 50, scale 0.3, fadeIn 1.5, no gravity, no light) at
/// `Lerp(vector4 + (oldPos[3] - position), vector4, n / 10 + 0.1)` for n = 0, 1; the caller draws them from its stream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlameDust {
    /// `new Vector2(56 * spriteDirection, -30).RotatedBy(rotation)`.
    pub offset: [f32; 2],
    pub burst: bool,
    pub pair_max: Option<i32>,
}

/// A `NewBubbleNPC` call of the `ai[0]` 3/4 exchange or the 7/19 branch: its time, the anchor (the neighbour when
/// `on_neighbour`, else the NPC) and whether it has the other anchor (the NPC on the other side; the emote is picked with
/// that anchor's type, `PickNPCEmote(other)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickBubble {
    pub time: i32,
    pub on_neighbour: bool,
    pub with_other: bool,
}

/// The two fixed emotes of `ai[0]` 16 (`NewBubble`): `this` on the NPC and `neighbour` on the neighbour, both for `time`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmotePair {
    pub this: i32,
    pub neighbour: i32,
    pub time: i32,
    /// The side the call took (vanilla's `num106`): 0 when the neighbour's `localAI[3]` moved, 1 for `localAI[2]`, 2 for
    /// neither (the emote draws only). A diagnostic for the probe check; the presentation does not read it.
    pub side: i32,
}

/// `ai[0]` 6's burst of eight dust (NPC.cs 69880-69892). The caller spawns them as vanilla does, per dust `i`:
/// `Dust.NewDust(Center + offset, 0, 0, kinds[i], speed[0], speed[1], 0, default, 1.2)`, then `velocity.X += direction * 1.5`,
/// `position -= 4`, `velocity *= 2`, and `scale = scales[i]` (vanilla's scale write after the call).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DustBurst {
    /// `new Vector2(10 * direction, -4)`, added to the NPC's `Center`.
    pub offset: [f32; 2],
    /// `(velocity.X + direction, velocity.Y - 2.5)`.
    pub speed: [f32; 2],
    pub direction: i32,
    /// `Main.rand.Next(139, 143)` for each of the eight dust.
    pub kinds: [i32; 8],
    /// `0.7 + Main.rand.NextFloat() * 0.3` for each of the eight dust.
    pub scales: [f32; 8],
}

/// The presentation state of one NPC slot for one type: vanilla's `frame.Y` (index) and `frameCounter`. Reset when the
/// slot gets a new NPC (spawn, or a different type in the slot).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    pub frame: i32,
    pub frame_counter: f64,
    /// `spriteDirection` of the fighter group (draw-only there). The caller seeds it from the NPC's `spriteDirection` when
    /// the slot gets the NPC; the other groups leave it alone.
    pub sprite_direction: i32,
    /// `rotation` of the types whose draw-time `FindFrame` turns it from its own last value (574, 575: `AngleTowards`). The
    /// caller seeds it from the NPC's `rotation` when the slot gets the NPC and draws it for those types ([`turns_rotation`]).
    pub rotation: f32,
}

/// What the frame selection reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameInput {
    pub npc_type: i32,
    /// `aiAction` (0 normal, 1 for the slime jump in AI_001_Slimes).
    pub ai_action: i32,
    pub velocity: [f32; 2],
    /// `direction` (-1, 0 or 1): the fighter group turns its `spriteDirection` from it.
    pub direction: i32,
    /// `ai[2]`: the armed zombies' swing timer (the zombie group shows the swing frames while it is above 0).
    pub ai2: f32,
    /// `ai[0]`: the fighter AI's state (0, or 1000 and up while the fighter holds its attack; plan 69 7c part 3, types 21,
    /// 31, 73).
    pub ai0: f32,
    /// `ai[1]`: the town block's `ai[0]` 9, 15 and 18 read it (the attack's progress, the swing timer of the town attacks).
    pub ai1: f32,
    /// `TextureAssets.Npc[type].IsLoaded`. Vanilla returns before any frame change while the sheet is not loaded.
    pub texture_loaded: bool,
    /// The emote exchange's inputs (`ai[0]` 3, 4, 16, 17 with `CanTalk`); see [`Talk`].
    pub talk: Talk,
    /// `Main.npc[ai[0]]` for 416 (the vortexian's crystal); `None` for the other types and when there is no such NPC.
    pub host: Option<Host>,
    /// `ai[3]` (471, 122 read it), `localAI[0]` (168, 470, 222) and `localAI[3]` (32), from the snapshot row.
    pub ai3: f32,
    pub local_ai0: f32,
    /// `localAI[2]` (355, 358, 654).
    pub local_ai2: f32,
    pub local_ai3: f32,
    /// `wet` (the snapshot row's `SNAP_STATUS_WET`): the swimmers' frames and facing (plan 69, 7c part 5, the wet group).
    pub wet: bool,
    /// The snapshot-data inputs (plan 69, 7c part 5): see [`FrameExtra`].
    pub extra: FrameExtra,
}

/// What the snapshot-data singles read (plan 69, 7c part 5, snapshot version 9).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameExtra {
    /// `localAI[0..3]` on entry to this `FindFrame` call: the snapshot row's `local_ai_pre` (when `SNAP_STATUS_FRAME_PRE` is set;
    /// else its `local_ai`). Read by 121/660 (`[0]`, the start frame), 144 (`[3]`, the idle counter), 221 (`[0]` and `[2]`), 516
    /// (`[1]`, the random start) and 628 (`[0]`). Vanilla's `FindFrame` writes some of them; the presentation does not keep them.
    pub local_ai_pre: [f32; 4],
    /// `life` and `lifeMax` (133, 262).
    pub life: i32,
    pub life_max: i32,
    /// `Main.WindForVisuals` (`Main.windSpeedCurrent`, the snapshot world's `wind_speed`): 628.
    pub wind: f32,
    /// `NPC.IsMechQueenUp` (the snapshot's `SNAP_EVENT_MECH_QUEEN_UP`): 127.
    pub mech_queen_up: bool,
    /// `noGravity` (the snapshot row's `SNAP_STATUS_NO_GRAVITY`, a plain server value): 657.
    pub no_gravity: bool,
}

/// What the emote exchange of `ai[0]` 3/4 and 16/17 reads (NPC.cs 70095-70400). `can_talk` is `NPC.CanTalk` of this NPC
/// (`cantalk::can_talk` with its `aiStyle` and `velocity.Y`). `local_ai` is this NPC's
/// `localAI[2]` and `localAI[3]` as the snapshot row carries them (the emote counters; the simulation writes them, and the
/// presentation only reads them: it keeps no counters of its own). `neighbour` is `Main.npc[ai[2]]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Talk {
    pub can_talk: bool,
    pub local_ai: [i32; 2],
    pub neighbour: Option<Neighbour>,
}

/// `Main.npc[ai[2]]` for the emote exchange: its type, its `CanTalk`, and its counters (`localAI[2]`, `localAI[3]`, from its row).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Neighbour {
    pub npc_type: i32,
    pub can_talk: bool,
    pub local_ai: [i32; 2],
}

/// The walk group of vanilla's `case 1:` (types that take the walk frames of `num2`).
const WALK_GROUP: [i32; 21] = [
    1, 16, 59, 71, 81, 138, 147, 183, 184, 204, 225, 333, 334, 335, 336, 535, 537, 658, 659, 667, 676,
];

/// The fighter group of vanilla's `case 3:` (NPC.cs 77275-77320): the walk frames of the fighter types, with the
/// `spriteDirection` writes of the group (draw-only: no AI reads them in this group; see the plan's 7c part 3 status).
const FIGHTER_GROUP: [i32; 23] = [
    3, 52, 53, 132, 161, 186, 187, 188, 189, 200, 223, 251, 254, 255, 319, 320, 321, 331, 332, 342, 536, 590, 691,
];

/// The armored bones (NPC.cs 76776-76813, `case 269:` ... `case 280:`: the Rusty, Blue and Hell armored bones). Their
/// own walk cycle (2 to the last frame, wrapping to 2; step at more than 6 with `|vx|` 2 + 1), frame 0 standing and airborne.
const ARMORED_BONES_GROUP: [i32; 12] = [269, 270, 271, 272, 273, 274, 275, 276, 277, 278, 279, 280];

/// The salamanders (NPC.cs 70763-70800, `case 498:` ... `case 506:`): the walk cycle of frames 0 to 7, and the attack frames 8
/// and 9 while `ai[2]` is above 0 (their `ai[1]` picks 9 between 12 and 34).
const SALAMANDER_GROUP: [i32; 9] = [498, 499, 500, 501, 502, 503, 504, 505, 506];

/// The desert ghouls (NPC.cs 70822-70859, `case 524:` ... `case 527:`) and the desert lamias (70860-70890, `case 528:` and
/// `case 529:`): their own walk cycles, frame 2 on for the ghouls and frame 1 to the last but one for the lamias.
const DESERT_GHOUL_GROUP: [i32; 4] = [524, 525, 526, 527];
const DESERT_LAMIA_GROUP: [i32; 2] = [528, 529];

/// The fast walkers (NPC.cs 70981-71015, `case 508:`, `532`, `580`, `582`): frame 1 in the air, 0 standing, a walk cycle from
/// frame 2 that steps at more than 6 with `1 + |vx| / 2`.
const WALKER_GROUP: [i32; 4] = [508, 532, 580, 582];

/// The armed zombies (NPC.cs 71793-71865 `case 430:` ... `case 591:`): the fighter's walk frames, after a swing check on
/// `ai[2]`. Their facing comes from the snapshot (`frame_sim` owns it), the frame part is draw-only.
const ZOMBIE_GROUP: [i32; 8] = [430, 431, 432, 433, 434, 435, 436, 591];

/// The scarecrows (NPC.cs 73527-73550, `case 305:` ... `case 309:`): the frame follows `velocity.Y`, the facing `direction` when standing.
const SCARECROW_GROUP: [i32; 5] = [305, 306, 307, 308, 309];

/// The crawdads (NPC.cs 70571-70648, `case 494:`, `495:`).
const CRAWDAD_GROUP: [i32; 2] = [494, 495];

/// The bone throwers (NPC.cs 72315-72381, `case 449:` ... `case 452:`).
const BONE_THROWER_GROUP: [i32; 4] = [449, 450, 451, 452];
const THROWER_WALK_GROUP: [i32; 2] = [468, 481];
const LAND_WALK_520_GROUP: [i32; 1] = [520];

/// The frame cycle of the emote exchange's `ai[0]` 3 (`num92`) and its bubble events at `frameCounter` 216 (this NPC, time
/// 70), 320 (this NPC, time 100). Returns the frame index and the bubble, if any (NPC.cs 70095-70131, 70133-70150 with
/// the netMode 0 branches).
fn exchange_frames_3(fc: f64, n: i32) -> (i32, Option<i32>) {
    if fc < 10.0 {
        (0, None)
    } else if fc < 16.0 {
        (n - 5, None)
    } else if fc < 46.0 {
        (n - 4, None)
    } else if fc < 60.0 {
        (n - 5, None)
    } else if fc < 216.0 {
        (0, None)
    } else if fc == 216.0 {
        (0, Some(70))
    } else if fc < 286.0 {
        (if fc % 12.0 < 6.0 { n - 2 } else { 0 }, None)
    } else if fc < 320.0 {
        (0, None)
    } else if fc != 320.0 {
        (if fc < 420.0 && fc % 16.0 < 8.0 { n - 2 } else { 0 }, None)
    } else {
        (0, Some(100))
    }
}

/// The frame cycle of `ai[0]` 4 (`num93`), and the neighbour's bubble of `ai[0]` 3 at `frameCounter` 70 (`num95`, time 90):
/// returns the frame index and that bubble's time. `ai[0]` 4 spawns no bubble (NPC.cs `if (flag5)`).
fn exchange_frames_4(fc: f64, n: i32) -> (i32, Option<i32>) {
    if fc < 70.0 {
        (0, None)
    } else if fc == 70.0 {
        (0, Some(90))
    } else if fc < 160.0 {
        (if fc % 16.0 < 8.0 { n - 2 } else { 0 }, None)
    } else if fc < 166.0 {
        (n - 5, None)
    } else if fc < 186.0 {
        (n - 4, None)
    } else if fc < 200.0 {
        (n - 5, None)
    } else if fc < 320.0 {
        (0, None)
    } else if fc < 326.0 {
        (n - 1, None)
    } else {
        (0, None)
    }
}

/// NPC.cs 70095-70190: the emote exchange of `ai[0]` 3 (the NPC says the emote, its neighbour answers) and 4 (the same
/// cycle, no bubbles), with `CanTalk`. The bubbles are `NewBubbleNPC` with the other anchor (`PickBubble::with_other`).
fn talk_exchange(input: &FrameInput, state: &mut FrameState, num60: i32, fx: &mut FrameEffects) {
    state.frame_counter += 1.0;
    let num91 = state.frame;
    let num62 = num60 - num91;
    if !matches!(num62, 1 | 2) && !matches!(num62, 4 | 5) && num91 != 0 {
        state.frame = 0;
        state.frame_counter = 0.0;
    }
    let fc = state.frame_counter;
    let is3 = input.ai0 == 3.0;
    let (index, this_time, neighbour_time) = if is3 {
        let (i, t) = exchange_frames_3(fc, num60);
        let (_, nt) = exchange_frames_4(fc, num60);
        (i, t, nt)
    } else {
        (exchange_frames_4(fc, num60).0, None, None)
    };
    if is3 {
        if let Some(time) = this_time {
            fx.pick_bubble = Some(PickBubble { time, on_neighbour: false, with_other: true });
        }
        if let (Some(time), Some(nb)) = (neighbour_time, input.talk.neighbour) {
            if nb.can_talk {
                fx.pick_bubble = Some(PickBubble { time, on_neighbour: true, with_other: true });
            }
        }
    }
    state.frame = index;
    if state.frame_counter >= 420.0 {
        state.frame_counter = 0.0;
    }
}

/// The frame cycle of `ai[0]` 16 and 17 (`num97`) and the emote times at `frameCounter` 40 and 100 (45) and 160 (75).
fn pair_frames(fc: f64, n: i32) -> (i32, Option<i32>) {
    let idx = if fc < 10.0 {
        0
    } else if fc < 16.0 {
        n - 5
    } else if fc < 22.0 {
        n - 4
    } else if fc < 28.0 {
        n - 5
    } else if fc < 34.0 {
        n - 4
    } else if fc < 40.0 {
        n - 5
    } else if fc == 40.0 {
        return (0, Some(45));
    } else if fc < 70.0 {
        n - 4
    } else if fc < 76.0 {
        n - 5
    } else if fc < 82.0 {
        n - 4
    } else if fc < 88.0 {
        n - 5
    } else if fc < 94.0 {
        n - 4
    } else if fc < 100.0 {
        n - 5
    } else if fc == 100.0 {
        return (0, Some(45));
    } else if fc < 130.0 {
        n - 4
    } else if fc < 136.0 {
        n - 5
    } else if fc < 142.0 {
        n - 4
    } else if fc < 148.0 {
        n - 5
    } else if fc < 154.0 {
        n - 4
    } else if fc < 160.0 {
        n - 5
    } else if fc == 160.0 {
        return (0, Some(75));
    } else if fc < 220.0 {
        n - 4
    } else if fc < 226.0 {
        n - 5
    } else {
        0
    };
    (idx, None)
}

/// NPC.cs 70195-70400: `ai[0]` 16 (the two NPCs say a fixed emote, 36-38, each to the other's bubble, the picks by the
/// `localAI[2]`/`localAI[3]` counters of the pair) and 17 (the frame cycle only), with `CanTalk`. The counters are the
/// inputs (the snapshot's); the increments vanilla makes on the neighbour's counter (`Main.npc[ai[2]].localAI`) are the
/// simulation's, not this function's.
fn talk_pair(input: &FrameInput, state: &mut FrameState, num60: i32, rng: &mut UnifiedRandom, fx: &mut FrameEffects) {
    state.frame_counter += 1.0;
    let num96 = state.frame;
    let num62 = num60 - num96;
    if !matches!(num62, 1 | 2) && !matches!(num62, 4 | 5) && num96 != 0 {
        state.frame = 0;
        state.frame_counter = 0.0;
    }
    let fc = state.frame_counter;
    let (index, time) = pair_frames(fc, num60);
    if let (true, Some(time), Some(nb)) = (input.ai0 == 16.0, time, input.talk.neighbour) {
        // num99/num100: this NPC's localAI[2]/[3]; num102/num101: the neighbour's localAI[2]/[3].
        let num99 = input.talk.local_ai[0];
        let num100 = input.talk.local_ai[1];
        let mut num102 = nb.local_ai[0];
        let mut num101 = nb.local_ai[1];
        let num103 = 3 - num99 - num100;
        let num104 = if fc == 40.0 {
            1
        } else if fc == 100.0 {
            2
        } else if fc == 160.0 {
            3
        } else {
            0
        };
        let num105 = 3 - num104;
        let mut num106: i32 = -1;
        let mut tries = 0;
        while num106 < 0 {
            tries += 1;
            if tries >= 100 {
                break;
            }
            num106 = rng.next_max(2);
            if num106 == 0 && num102 >= num100 {
                num106 = -1;
            }
            if num106 == 1 && num101 >= num99 {
                num106 = -1;
            }
            if num106 == -1 && num105 <= num103 {
                num106 = 2;
            }
        }
        // The increments are local to this call: the check below reads them (vanilla does the same on the same call).
        if num106 == 0 {
            num101 += 1;
        }
        if num106 == 1 {
            num102 += 1;
        }
        let mut num108 = [38, 37, 36][rng.next_max(3) as usize];
        let mut num109 = num108;
        match num106 {
            0 => {
                num109 = match num108 {
                    38 => 37,
                    37 => 36,
                    _ => 38,
                }
            }
            1 => {
                num109 = match num108 {
                    38 => 36,
                    37 => 38,
                    _ => 37,
                }
            }
            _ => {}
        }
        if num105 == 0 {
            if num101 >= 2 {
                num108 -= 3;
            }
            if num102 >= 2 {
                num109 -= 3;
            }
        }
        fx.pair = Some(EmotePair { this: num108, neighbour: num109, time, side: num106 });
    }
    state.frame = index;
    if state.frame_counter >= 420.0 {
        state.frame_counter = 0.0;
    }
}

/// The town block's branch for types 21, 31 and 73 (NPC.cs 69425-70570: the `case 21:`/`31:`/`73:` labels share the
/// block's body; these types take the grounded `velocity.X` branches and the airborne tail, and the `ai[0] == 1001`
/// hold). Their `ai[0]` is 0 or 1000-1299 under the fighter AI (AI_003_Fighters). Not town NPCs, so `CanTalk` is false.
const SKELETON_GROUP: [i32; 3] = [21, 31, 73];

/// The `ai[0]` values with their own branch in the town block (NPC.cs 69540-70194, 70403). 1001 is ported; the others
/// are not reached by these types under the fighter AI, so the group leaves them alone and reports them as not handled.
fn ai0_has_own_branch(ai0: f32) -> bool {
    matches!(
        ai0 as i32,
        2 | 3 | 4 | 5 | 6 | 7 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 | 20 | 21 | 22 | 23 | 24 | 25
    ) && ai0.fract() == 0.0
}

/// The town block's plain types (NPC.cs 69425-70572): the types with no `type ==` test in the block's shared path (checked
/// per type: the `ai[0]` branches 0, 2, 5, 6, 9, 10/13, 11, 12, 14/24, 15, 18, 25 and 1001, the grounded idle and walk tail,
/// and the airborne tail, whose only type tests are for 21, 31, 44, 77, 120, 140, 159, 167, 197, 201, 202, 294-296, 326,
/// 462, 489, 534, 632, 633, 637, 638 and 656), and no `IsTownSlime` (`flag4`). The first five are the Merchant (17), the
/// Nurse (18), the Guide (22), the Demolitionist (38) and the Goblin Tinkerer (107); the rest were added in plan 69 7c part 3
/// (the batch of 2026-12-07). `GetShootingFrame` (`ai[0]` 12) tests 22, 209, 228, 229 and 368, and is ported with the type.
/// `num59` (`ExtraFramesCount`) counts only for the town-like types (`isLikeATownNPC`, `talk_row`).
///
/// `ai[0]` 3/4 and 16/17 (CanTalk: the emote exchange, `NewBubbleNPC`) and 7/19 (`NewBubbleNPC` at frameCounter 16 and 160)
/// need `PickNPCEmote`, which is not ported: those states leave the frame alone and are not handled.
const TOWN_PLAIN_GROUP: [i32; 59] = [17, 18, 22, 38, 107, 19, 20, 26, 27, 28, 37, 54, 78, 79, 80, 104, 108, 124, 142, 160, 162, 178, 181, 185, 196, 198, 203, 207, 208, 209, 212, 213, 227, 228, 229, 287, 310, 311, 312, 313, 314, 322, 323, 324, 338, 339, 340, 353, 368, 369, 441, 453, 460, 463, 550, 588, 630, 635, 663];

/// The town pets and slimes (`NPCID.Sets.IsTownPet`: 637, 638, 656 and the town slimes 670, 678-684; `IsTownSlime` is 670 and
/// 678-684). They take the block's shared branches with their own frame cycles (`ai[0]` 20-22, 5 for 637), their own tails
/// and their own airborne frames (plan 69 7c part 3, town step 2). `CanTalk` is false for them (`IsTownPet`), and the
/// `ai[0]` 7/19 branch skips them, so their `ai[0]` 3, 4, 7, 16, 17 and 19 take the grounded tail.
const TOWN_PET_SLIME_GROUP: [i32; 11] = [637, 638, 656, 670, 678, 679, 680, 681, 682, 683, 684];

/// The block's types with a `type ==` test on the shared path that this step ports (plan 69, 7c part 3, town step 3): the
/// airborne frame 0 of 44, 77, 120, 140, 159, 167, 197, 201, 202, 294-296, 326, 489 (NPC.cs 70561-70564); the idle frame 1
/// of 140 and 489 (70424-70433); 489's walk step (`|vx|` + 0.5, step 8); 462's walk step 9 and its airborne frames 1 and 2
/// (70502-70514); 632's and 534's walk step 12 (70438-70443); 633's `ai[0]` 10/13 cycle, shorter (num80 0, num81 2: 70008-70015).
/// Of these only 633 is town-like (`CanTalk` true, its `ai[0]` 3/4/16/17 need the emote); the others take the tail.
const TOWN_EXTRA_GROUP: [i32; 18] = [44, 77, 120, 140, 159, 167, 197, 201, 202, 294, 295, 296, 326, 462, 489, 534, 632, 633];

/// The town block's types whose airborne frame is 0 (NPC.cs 70561-70564; 21 and 31 are in the skeleton group).
const TOWN_AIRBORNE_ZERO: [i32; 14] = [44, 77, 120, 140, 159, 167, 197, 201, 202, 294, 295, 296, 326, 489];

/// The town slimes (`NPCID.Sets.IsTownSlime`): their grounded facing flips every tick, and their airborne frames cycle 2 to 3
/// (rising) and 3 to 6 (falling).
const TOWN_SLIME_GROUP: [i32; 8] = [670, 678, 679, 680, 681, 682, 683, 684];

/// The flyer group of vanilla's `case 2:` whose frame part this step ports.
const FLYER_GROUP: [i32; 10] = [2, 23, 169, 190, 191, 192, 193, 194, 317, 318];

/// Faeling (677), its own `case 677:` (NPC.cs 73655-73666): the 4x5 sheet's cell row `frame.Y` (0..4, not pixels) and the
/// `spriteDirection` from `direction`. Draw-only (no AI reads its frame; see the plan's 7c part 3 status).
const FAELING_GROUP: [i32; 1] = [677];

/// The frame index for `num2` (NPC.cs 67560-67574): the walk cycle's motion state.
pub(crate) fn motion_state(input: &FrameInput) -> i32 {
    if input.ai_action == 0 {
        if input.velocity[1] < 0.0 {
            2
        } else if input.velocity[1] > 0.0 {
            3
        } else if input.velocity[0] != 0.0 {
            1
        } else {
            0
        }
    } else if input.ai_action == 1 {
        4
    } else {
        0
    }
}

/// Advances the frame of one NPC by one draw tick. Returns `false` when the type is not in this step (the state is
/// left as it is; the caller falls back to the existing draw path for it). A state that spawns effects (`ai[0]` 11) is
/// not handled here: use [`advance_fx`].
pub fn advance(input: &FrameInput, state: &mut FrameState) -> bool {
    advance_with(input, state, None)
}

/// [`advance`] with the effects of the town block's `ai[0] == 11` branch: the random draws come from the presentation
/// stream `rng` (vanilla's `Main.rand`), and the spawns are written to `fx`.
pub fn advance_fx(input: &FrameInput, state: &mut FrameState, rng: &mut UnifiedRandom, fx: &mut FrameEffects) -> bool {
    advance_with(input, state, Some((rng, fx)))
}

fn advance_with(input: &FrameInput, state: &mut FrameState, mut effects: Option<(&mut UnifiedRandom, &mut FrameEffects)>) -> bool {
    if crate::npc_frame_singles::covers(input.npc_type) {
        return match effects {
            Some((rng, fx)) => crate::npc_frame_singles::advance_rng(input, state, Some(fx), Some(rng)),
            None => crate::npc_frame_singles::advance(input, state, None),
        };
    }
    if WALK_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            walk_group(input, state);
        }
        return true;
    }
    if FLYER_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            // 23 (NPC.cs 74955-74961): one dust a call, before the frame (see `FrameEffects::meteor_dust`).
            if input.npc_type == 23 {
                if let Some((_, fx)) = effects.as_mut() {
                    fx.meteor_dust = true;
                }
            }
            flyer_group(input, state);
        }
        return true;
    }
    if FIGHTER_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            fighter_group(input, state);
        }
        return true;
    }
    if ZOMBIE_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            zombie_group(input, state);
        }
        return true;
    }
    if SALAMANDER_GROUP.contains(&input.npc_type) || DESERT_GHOUL_GROUP.contains(&input.npc_type) || DESERT_LAMIA_GROUP.contains(&input.npc_type) || WALKER_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            if SALAMANDER_GROUP.contains(&input.npc_type) {
                salamander_group(input, state);
            } else if DESERT_GHOUL_GROUP.contains(&input.npc_type) {
                desert_ghoul_group(input, state);
            } else if DESERT_LAMIA_GROUP.contains(&input.npc_type) {
                desert_lamia_group(input, state);
            } else {
                walker_group(input, state);
            }
        }
        return true;
    }
    if ARMORED_BONES_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            armored_bones_group(input, state);
        }
        return true;
    }
    if SCARECROW_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            scarecrow_group(input, state);
        }
        return true;
    }
    if CRAWDAD_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            crawdad_group(input, state);
        }
        return true;
    }
    if BONE_THROWER_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            bone_thrower_group(input, state);
        }
        return true;
    }
    if LAND_WALK_520_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            land_walk_520_group(input, state);
        }
        return true;
    }
    if THROWER_WALK_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            thrower_walk_group(input, state);
        }
        return true;
    }
    if VORTEX_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            vortex_group(input, state);
        }
        return true;
    }
    if FAELING_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            faeling_group(input, state);
        }
        return true;
    }
    if TOWN_PLAIN_GROUP.contains(&input.npc_type) || TOWN_PET_SLIME_GROUP.contains(&input.npc_type) || TOWN_EXTRA_GROUP.contains(&input.npc_type) {
        if !town_ai0_handled(input, effects.is_some()) {
            return false;
        }
        if input.texture_loaded {
            match effects.as_mut() {
                Some((rng, fx)) => town_plain_group(input, state, Some((rng, fx))),
                None => town_plain_group(input, state, None),
            }
        }
        return true;
    }
    if SKELETON_GROUP.contains(&input.npc_type) {
        if ai0_has_own_branch(input.ai0) {
            return false;
        }
        if input.texture_loaded {
            skeleton_group(input, state);
        }
        return true;
    }
    false
}

/// Whether the town block's `ai[0]` value is handled for a plain type, a pet or a slime. Pets and slimes take the grounded
/// tail for `ai[0]` 3, 4, 7, 16, 17 and 19 (`CanTalk` and the 7/19 branch both leave them out), so those are handled.
fn town_ai0_handled(input: &FrameInput, with_effects: bool) -> bool {
    let ai0 = input.ai0;
    let npc_type = input.npc_type;
    if ai0.fract() == 0.0 && matches!(ai0 as i32, 3 | 4 | 16 | 17) {
        // With `CanTalk` the emote exchange runs (it draws emotes and needs the neighbour); without it the tail runs.
        return if input.talk.can_talk { with_effects && input.talk.neighbour.is_some() } else { true };
    }
    if ai0.fract() == 0.0 && TOWN_PET_SLIME_GROUP.contains(&npc_type) && matches!(ai0 as i32, 7 | 19) {
        return true;
    }
    plain_ai0_handled(ai0, with_effects)
}

/// Whether a call can take the block's branch for this `ai[0]`. The branches 6, 11 and 24 spawn effects, so they need the effects
/// (`advance_fx`). A value without a branch of its own (1, the walk; 8) takes the idle and walk tail, as vanilla's `else` does.
fn plain_ai0_handled(ai0: f32, with_effects: bool) -> bool {
    with_effects || !(ai0.fract() == 0.0 && matches!(ai0 as i32, 6 | 11 | 24))
}

/// NPC.cs 69527-69534 (the grounded facing), 70089-70093 (the `ai[0] == 1001` hold: frame `num60 - 1`, the last frame, with
/// `num60` = `npcFrameCount` less `AttackFrameCount`, 0 for these types), 70403-70434 (idle: frame 0), 70435-70499 (walk:
/// `frameCounter` += 2 |vx| + 1, frame from 2 to the last, wrapping to 2; step at more than 6), and the airborne tail
/// 70502-70561 (frame 1, and 0 for 21 and 31). Draw-only: none of these writes is read by the AI, and none of the branches
/// spawns dust, gore or an emote (those are the `ai[0]` 6 and 11 branches, not taken here).
fn skeleton_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        if input.direction == 1 {
            state.sprite_direction = 1;
        }
        if input.direction == -1 {
            state.sprite_direction = -1;
        }
        let last = frame_count(input.npc_type) - 1;
        if input.ai0 == 1001.0 {
            state.frame = last;
            state.frame_counter = 0.0;
            return;
        }
        let vx = input.velocity[0];
        if vx == 0.0 {
            state.frame = 0;
            state.frame_counter = 0.0;
            return;
        }
        state.frame_counter += f64::from(vx.abs()) * 2.0 + 1.0;
        if state.frame < 2 {
            state.frame = 2;
        }
        if state.frame_counter > 6.0 {
            state.frame += 1;
            state.frame_counter = 0.0;
        }
        if state.frame > last {
            state.frame = 2;
        }
        return;
    }
    state.frame_counter = 0.0;
    state.frame = if input.npc_type == 73 { 1 } else { 0 };
}

/// NPC.cs 69527-69534 (facing), the grounded branches of the block's `velocity.Y == 0` chain (69796-70093: `ai[0]` 2, 11, 5,
/// 6, 9, 18, 10/13, 15, 25, 12, 14/24 and 1001), the idle and walk tail (70403-70499, with `num59` the town-like
/// `ExtraFramesCount` and the walk's step at more than 6), and the airborne tail (70502-70516, 70556-70560: frame 1).
/// `num60` = `npcFrameCount` less `AttackFrameCount`. Only the `ai[0]` values of [`plain_ai0_handled`] reach this function.
fn town_plain_group(input: &FrameInput, state: &mut FrameState, mut effects: Option<(&mut UnifiedRandom, &mut FrameEffects)>) {
    let t = input.npc_type;
    if input.velocity[1] != 0.0 {
        town_airborne(input, state);
        return;
    }
    if input.direction == 1 {
        state.sprite_direction = 1;
    }
    if input.direction == -1 {
        state.sprite_direction = -1;
    }
    // NPC.cs 69535-69537: a town slime's grounded facing flips on every grounded tick (after the direction).
    if TOWN_SLIME_GROUP.contains(&t) {
        state.sprite_direction *= -1;
    }
    let row = town_row(t).expect("a town-block type has a row (TOWN_PLAIN_GROUP)");
    let num60 = frame_count(t) - row.attack_frame_count;
    let ai0 = input.ai0;
    if ai0 == 2.0 {
        state.frame_counter += 1.0;
        if state.frame == num60 - 1 && state.frame_counter >= 5.0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        } else if state.frame == 0 && state.frame_counter >= 40.0 {
            state.frame = num60 - 1;
            state.frame_counter = 0.0;
        } else if state.frame != 0 && state.frame != num60 - 1 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        return;
    }
    if ai0 == 5.0 {
        // NPC.cs 69857-69865: 637 holds frame 19.
        state.frame = if t == 637 { 19 } else { num60 - 3 };
        state.frame_counter = 0.0;
        return;
    }
    if (ai0 == 7.0 || ai0 == 19.0) && !talk_row(t).is_some_and(|r| r.is_town_pet) {
        // NPC.cs 69898-69932: the frame counter's walk-and-pause cycle; the bubbles at 16 (112) and 160 (60) are picked by
        // PickNPCEmote when the caller has the effects (`advance_fx`); the frame part runs either way.
        state.frame_counter += 1.0;
        let num73 = state.frame;
        let num62 = num60 - num73;
        if !matches!(num62, 1 | 2) && !matches!(num62, 4 | 5) && num73 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        let fc = state.frame_counter;
        let mut num74 = 0;
        if fc < 16.0 {
        } else if fc == 16.0 {
            if let Some((_, fx)) = effects.as_mut() {
                fx.pick_bubble = Some(PickBubble { time: 112, on_neighbour: false, with_other: false });
            }
        } else if fc < 128.0 {
            num74 = if fc % 16.0 < 8.0 { num60 - 2 } else { 0 };
        } else if fc < 160.0 {
        } else if fc != 160.0 {
            num74 = if fc < 220.0 { if fc % 12.0 < 6.0 { num60 - 2 } else { 0 } } else { 0 };
        } else if let Some((_, fx)) = effects.as_mut() {
            fx.pick_bubble = Some(PickBubble { time: 60, on_neighbour: false, with_other: false });
        }
        state.frame = num74;
        if state.frame_counter >= 220.0 {
            state.frame_counter = 0.0;
        }
        return;
    }
    if input.talk.can_talk && (ai0 == 3.0 || ai0 == 4.0) {
        // NPC.cs 70095-70190 (`CanTalk`). The gate guarantees the effects and the neighbour.
        if let Some((_, fx)) = effects.as_mut() {
            talk_exchange(input, state, num60, fx);
        }
        return;
    }
    if input.talk.can_talk && (ai0 == 16.0 || ai0 == 17.0) {
        // NPC.cs 70195-70400 (`CanTalk`): the random draws come from the presentation stream.
        if let Some((rng, fx)) = effects {
            talk_pair(input, state, num60, rng, fx);
        }
        return;
    }
    if ai0 == 11.0 {
        // NPC.cs 69815-69856. Without effects (`advance`) the state is left alone: the caller uses `advance_fx`.
        let Some((rng, fx)) = effects else { return };
        state.frame_counter += 1.0;
        if state.frame == num60 - 1 && state.frame_counter >= 50.0 {
            if state.frame_counter == 50.0 {
                // Main.rand.Next(4): three to six dust; then Main.rand.Next(30) == 0: one gore of type 580 to 582.
                let extra = rng.next_max(4);
                fx.dust = 3 + extra as u32;
                if rng.next_max(30) == 0 {
                    fx.gore_type = Some(rng.next_range(580, 583));
                }
            }
            if state.frame_counter >= 100.0 && rng.next_max(20) == 0 {
                state.frame = 0;
                state.frame_counter = 0.0;
            }
        } else if state.frame == 0 && state.frame_counter >= 20.0 {
            state.frame = num60 - 1;
            state.frame_counter = 0.0;
            fx.emote = Some((89, 90));
        } else if state.frame != 0 && state.frame != num60 - 1 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        return;
    }
    if ai0 == 6.0 {
        // NPC.cs 69866-69898: the sway of `frameCounter`, and the dust burst as the sway passes from frame 5 to frame 4.
        let Some((rng, fx)) = effects else { return };
        state.frame_counter += 1.0;
        let num69 = state.frame;
        if !matches!(num60 - num69, 1 | 2 | 4 | 5) && num69 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        let num70 = ai6_frame(state.frame_counter, num60);
        if num70 == num60 - 4 && num69 == num60 - 5 {
            fx.burst = Some(dust_burst(input, rng));
        }
        state.frame = num70;
        if state.frame_counter >= 300.0 {
            state.frame_counter = 0.0;
        }
        return;
    }
    if ai0 == 9.0 {
        // NPC.cs 69940-69961.
        state.frame_counter += 1.0;
        let num75 = state.frame;
        if !matches!(num60 - num75, 1 | 2 | 4 | 5) && num75 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        let mut num76 = if state.frame_counter < 10.0 {
            0
        } else if state.frame_counter < 16.0 {
            num60 - 5
        } else {
            num60 - 4
        };
        if input.ai1 < 16.0 {
            num76 = num60 - 5;
        }
        if input.ai1 < 10.0 {
            num76 = 0;
        }
        state.frame = num76;
        return;
    }
    if ai0 == 18.0 {
        // NPC.cs 69962-69995. The `ai[1]` picks are overwritten by the last assignment (`npcFrameCount - 2`).
        state.frame_counter += 1.0;
        let num77 = state.frame;
        if !matches!(num60 - num77, 1 | 2 | 4 | 5) && num77 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        state.frame = frame_count(t) - 2;
        return;
    }
    if ai0 == 10.0 || ai0 == 13.0 {
        // NPC.cs 69996-70016: 10 and 6 for the cycle's lengths; 633 has 0 and 2 (num80, num81).
        let (num80, num81) = if t == 633 { (0.0, 2.0) } else { (10.0, 6.0) };
        state.frame_counter += 1.0;
        let num79 = state.frame;
        if !(0..=3).contains(&(num79 - num60)) && num79 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        let fc = state.frame_counter;
        state.frame = if fc < num80 {
            0
        } else if fc < num80 + num81 {
            num60
        } else if fc < num80 + 2.0 * num81 {
            num60 + 1
        } else if fc < num80 + 3.0 * num81 {
            num60 + 2
        } else if fc < num80 + 4.0 * num81 {
            num60 + 3
        } else {
            0
        };
        return;
    }
    if ai0 == 15.0 {
        // NPC.cs 70017-70042: the attack's progress `ai[1] / AttackTime`.
        state.frame_counter += 1.0;
        let num83 = state.frame;
        if !(0..=3).contains(&(num83 - num60)) && num83 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        let progress = input.ai1 / row.attack_time as f32;
        state.frame = if progress > 0.65 {
            num60
        } else if progress > 0.5 {
            num60 + 1
        } else if progress > 0.35 {
            num60 + 2
        } else if progress > 0.0 {
            num60 + 3
        } else {
            0
        };
        return;
    }
    if ai0 == 25.0 {
        // NPC.cs 70043-70046.
        state.frame = 1;
        return;
    }
    if ai0 == 12.0 {
        // NPC.cs 70047-70059: the shooting cycle from `ai[2]`.
        state.frame_counter += 1.0;
        let num86 = state.frame;
        if !(0..=4).contains(&(num86 - num60)) && num86 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        state.frame = num60 + shooting_frame(t, input.ai2);
        return;
    }
    if ai0 == 14.0 || ai0 == 24.0 {
        // NPC.cs 70060-70088: the two-frame cycle; `ai[0]` 24 also says two lines (87 at 60, 3 at 150) and ends at 240.
        state.frame_counter += 1.0;
        let num88 = state.frame;
        if !(0..=1).contains(&(num88 - num60)) && num88 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        let fc = state.frame_counter;
        state.frame = if (fc % 12.0) * 2.0 < 12.0 { num60 } else { num60 + 1 };
        if ai0 == 24.0 {
            if let Some((_, fx)) = effects.as_mut() {
                if fc == 60.0 {
                    fx.emote = Some((87, 60));
                }
                if fc == 150.0 {
                    fx.emote = Some((3, 90));
                }
            }
            if fc >= 240.0 {
                state.frame = 0;
            }
        }
        return;
    }
    if ai0 == 20.0 || ai0 == 21.0 || ai0 == 22.0 {
        // NPC.cs 69558-69795: the 20-22 cycles are for the slimes (`IsTownSlime`, 20 only), 656, 637 and 638 only. A plain
        // type breaks out of the switch, and `frame.Y = num64 * num` writes its own frame back: the state stays as it is.
        cycle_20_to_22(t, ai0 as i32, input.ai1, TOWN_SLIME_GROUP.contains(&t), state);
        return;
    }
    if ai0 == 23.0 {
        // NPC.cs 69540-69556: `num60` - 5 while `frameCounter` is below 6 (and always when `ai[1]` is below 6), else
        // `num60` - 4. The frame is reset to 0 first when it is not `num60` - 1, `num60` - 2, `num60` - 4 or `num60` - 5
        // (and not 0).
        state.frame_counter += 1.0;
        let num61 = state.frame;
        if !matches!(num60 - num61, 1 | 2 | 4 | 5) && num61 != 0 {
            state.frame = 0;
            state.frame_counter = 0.0;
        }
        let mut num63 = if state.frame_counter < 6.0 { num60 - 5 } else { num60 - 4 };
        if input.ai1 < 6.0 {
            num63 = num60 - 5;
        }
        state.frame = num63;
        return;
    }
    if ai0 == 1001.0 {
        // NPC.cs 70089-70093: the last frame of the attack, and the counter cleared.
        state.frame = num60 - 1;
        state.frame_counter = 0.0;
        return;
    }
    // ai[0] 0 and the states that fall through (NPC.cs 70403-70499): the idle and walk tail.
    let vx = input.velocity[0];
    if vx == 0.0 {
        if t == 638 {
            // NPC.cs 70405-70423: the 638 idle cycles frames 0 to 7, four ticks per frame.
            let mut n = state.frame;
            if n > 7 {
                n = 0;
            }
            state.frame_counter += 1.0;
            if state.frame_counter > 4.0 {
                state.frame_counter = 0.0;
                n += 1;
                if n > 7 {
                    n = 0;
                }
            }
            state.frame = n;
            return;
        }
        // NPC.cs 70424-70433: 140 and 489 hold frame 1; the others frame 0.
        state.frame = if t == 140 || t == 489 { 1 } else { 0 };
        state.frame_counter = 0.0;
        return;
    }
    let num59 = if talk_row(t).is_some() { row.extra_frames_count } else { 0 };
    // NPC.cs 70435-70499: the walk's step (`num111`) and the first walk frame (`num112`): 638 has 12 and frame 9, 656 and
    // the slimes 12 and frame 1, the others 6 and frame 2.
    let (num111, num112) = match t {
        638 => (12.0, 9),
        656 => (12.0, 1),
        _ if TOWN_SLIME_GROUP.contains(&t) => (12.0, 1),
        632 | 534 => (12.0, 2),
        462 => (9.0, 2),
        489 => (8.0, 2),
        _ => (6.0, 2),
    };
    if t == 489 {
        // NPC.cs 70444-70446: 489's counter takes `|vx|` (not twice) and a half.
        state.frame_counter += f64::from(vx.abs()) + 0.5;
    } else {
        state.frame_counter += f64::from(vx.abs()) * 2.0 + 1.0;
    }
    if state.frame < num112 {
        state.frame = num112;
    }
    if state.frame_counter > num111 {
        state.frame += 1;
        state.frame_counter = 0.0;
    }
    if state.frame >= frame_count(t) - num59 {
        state.frame = num112;
    }
}

/// NPC.cs 70502-70569 (the airborne tail for the block's types): the town slimes cycle their frames by the sign of
/// `velocity.Y` and face `-direction`; 638 holds frame 8; the others hold frame 1 (`num`). Only the pets and the slimes of
/// the town block reach this part of the plain group; the plain types' airborne frame is 1.
fn town_airborne(input: &FrameInput, state: &mut FrameState) {
    let vy = input.velocity[1];
    if input.npc_type == 462 {
        // NPC.cs 70502-70514: frame 1 while rising, 2 while falling; the counter cleared.
        state.frame_counter = 0.0;
        state.frame = if vy < 0.0 { 1 } else { 2 };
        return;
    }
    if TOWN_SLIME_GROUP.contains(&input.npc_type) {
        state.sprite_direction = -input.direction;
        let mut n = state.frame;
        if vy < 0.0 {
            if !(2..=3).contains(&n) {
                n = 2;
                state.frame_counter = -1.0;
            }
            state.frame_counter += 1.0;
            if state.frame_counter >= 4.0 {
                state.frame_counter = 0.0;
                n += 1;
                if n >= 3 {
                    n = 3;
                }
            }
        } else if vy > 0.0 {
            if !(3..=6).contains(&n) {
                n = 3;
                state.frame_counter = -1.0;
            }
            state.frame_counter += 1.0;
            if state.frame_counter >= 4.0 {
                state.frame_counter = 0.0;
                n += 1;
                if n >= 6 {
                    n = 6;
                }
            }
        }
        state.frame = n;
        return;
    }
    state.frame_counter = 0.0;
    state.frame = if input.npc_type == 638 {
        8
    } else if TOWN_AIRBORNE_ZERO.contains(&input.npc_type) {
        // NPC.cs 70561-70564: the airborne frame 0 (the list of the types that hold their first frame in the air).
        0
    } else {
        1
    };
}

/// NPC.cs 69558-69795 (`ai[0]` 20, 21, 22): the frame cycles of the slimes (20 only), 656, 637 and 638, on the frame index
/// `num64` and `frameCounter`, with the hold rules of `ai[1]` (above 30, or 40 for 656's 22). A type with no cycle for the
/// `ai[0]` value leaves the state as it is.
fn cycle_20_to_22(t: i32, ai0: i32, ai1: f32, slime: bool, state: &mut FrameState) {
    let mut n = state.frame;
    let c = &mut state.frame_counter;
    let num65 = frame_count(t);
    match ai0 {
        20 => {
            if slime {
                if ai1 > 30.0 && (n < 8 || n > 13) {
                    n = 8;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c >= 12.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 13 && ai1 > 30.0 {
                        n = 8;
                    }
                    if n > 13 {
                        n = 0;
                    }
                }
            }
            if t == 656 {
                if ai1 > 30.0 && (n < 7 || n > 9) {
                    n = 7;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c > 4.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 8 && ai1 > 30.0 {
                        n = 8;
                    }
                    if n > 9 {
                        n = 0;
                    }
                }
            }
            if t == 637 {
                if ai1 > 30.0 && (n < 10 || n > 16) {
                    n = 10;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c > 4.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 13 && ai1 > 30.0 {
                        n = 13;
                    }
                    if n > 16 {
                        n = 0;
                    }
                }
            }
            if t == 638 {
                if ai1 > 30.0 && (n < 23 || n > 27) {
                    n = 23;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c > 4.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 26 && ai1 > 30.0 {
                        n = 24;
                    }
                    if n > 27 {
                        n = 0;
                    }
                }
            }
        }
        21 => {
            if t == 656 {
                if ai1 > 30.0 && (n < 10 || n > 16) {
                    n = 10;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c > 4.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 13 && ai1 > 30.0 {
                        n = 13;
                    }
                    if n > 16 {
                        n = 0;
                    }
                }
            }
            if t == 637 {
                if ai1 > 30.0 && (n < 17 || n > 21) {
                    n = 17;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c > 4.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 19 && ai1 > 30.0 {
                        n = 19;
                    }
                    if n > 21 {
                        n = 0;
                    }
                }
            }
            if t == 638 {
                if ai1 > 30.0 && (n < 17 || n > 22) {
                    n = 17;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c > 4.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 21 && ai1 > 30.0 {
                        n = 18;
                    }
                    if n > 22 {
                        n = 0;
                    }
                }
            }
        }
        22 => {
            if t == 656 {
                if ai1 > 40.0 && (n < 17 || n >= num65) {
                    n = 17;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c > 4.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 20 && ai1 > 40.0 {
                        n = 19;
                    }
                    if n >= num65 {
                        n = 0;
                    }
                }
            }
            if t == 637 {
                if ai1 > 30.0 && (n < 17 || n > 27) {
                    n = 17;
                }
                if n > 0 {
                    *c += 1.0;
                }
                if *c > 4.0 {
                    *c = 0.0;
                    n += 1;
                    if n > 27 {
                        n = if ai1 > 30.0 { 22 } else { 20 };
                    } else if ai1 <= 30.0 && n == 22 {
                        n = 0;
                    } else if ai1 > 30.0 && n > 19 && n < 22 {
                        n = 22;
                    }
                }
            }
        }
        _ => {}
    }
    state.frame = n;
}

/// NPC.cs 69884-69898 (`ai[0]` 6): the frame index for `frameCounter` in the sway, from the cut-points of vanilla's nested
/// conditional (`Some(offset)`: `num60` plus the offset; `None`: frame 0). Above 300 the frame is 0 (the counter wraps after).
fn ai6_frame(counter: f64, num60: i32) -> i32 {
    const SWAY: [(f64, Option<i32>); 24] = [
        (10.0, None),
        (16.0, Some(-5)),
        (46.0, Some(-4)),
        (60.0, Some(-5)),
        (66.0, None),
        (72.0, Some(-5)),
        (102.0, Some(-4)),
        (108.0, Some(-5)),
        (114.0, None),
        (120.0, Some(-5)),
        (150.0, Some(-4)),
        (156.0, Some(-5)),
        (162.0, None),
        (168.0, Some(-5)),
        (198.0, Some(-4)),
        (204.0, Some(-5)),
        (210.0, None),
        (216.0, Some(-5)),
        (246.0, Some(-4)),
        (252.0, Some(-5)),
        (258.0, None),
        (264.0, Some(-5)),
        (294.0, Some(-4)),
        (300.0, Some(-5)),
    ];
    for (upper, offset) in SWAY {
        if counter < upper {
            return offset.map_or(0, |o| num60 + o);
        }
    }
    0
}

/// NPC.cs 69880-69892: the eight dust of `ai[0]` 6, drawn from the presentation stream in vanilla's order per dust.
fn dust_burst(input: &FrameInput, rng: &mut UnifiedRandom) -> DustBurst {
    let direction = input.direction;
    let mut kinds = [0; 8];
    let mut scales = [0.0; 8];
    for l in 0..8 {
        kinds[l] = rng.next_range(139, 143);
        scales[l] = 0.7 + rng.next_float() * 0.3;
    }
    DustBurst {
        offset: [10.0 * direction as f32, -4.0],
        speed: [input.velocity[0] + direction as f32, input.velocity[1] - 2.5],
        direction,
        kinds,
        scales,
    }
}

/// NPC.cs 67313-67346 (`GetShootingFrame`): the frame offset of the shooting cycle for `circleY` (`ai[2]`). Types 22, 209,
/// 228, 229 and 368 shift it by the same rule.
fn shooting_frame(npc_type: i32, circle_y: f32) -> i32 {
    let mut num = -4;
    if circle_y < -0.3 {
        num = 1;
    }
    if circle_y < -0.1 {
        num = 0;
    }
    if circle_y > 0.1 {
        num = 2;
    }
    if circle_y > 0.3 {
        num = 3;
    }
    if matches!(npc_type, 22 | 209 | 228 | 229 | 368) {
        if num == -4 {
            num = 1;
        }
        if circle_y >= -0.1 {
            num += 1;
        }
    }
    num
}

/// NPC.cs 71801-71820: while `ai[2]` is above 0 the swing frame is 3 (below 5), 4 (below 10), 5 (below 15) or 6, and the
/// walk state is left alone (no counter or facing change). Otherwise the fighter group (NPC.cs 71821-71865 is the same
/// walk and turn code as `case 3:`).
fn zombie_group(input: &FrameInput, state: &mut FrameState) {
    if input.ai2 > 0.0 {
        state.frame = if input.ai2 < 5.0 {
            3
        } else if input.ai2 < 10.0 {
            4
        } else if input.ai2 < 15.0 {
            5
        } else {
            6
        };
        return;
    }
    fighter_group(input, state);
}

/// NPC.cs 73655-73666 (`case 677:`): `spriteDirection = direction`, then `frameCounter` goes up by 2 a tick and at 6 it
/// resets and `frame.Y` moves to the next of the 5 cell rows (wrapping at 5).
fn faeling_group(input: &FrameInput, state: &mut FrameState) {
    state.sprite_direction = input.direction;
    state.frame_counter += 2.0;
    if state.frame_counter >= 6.0 {
        state.frame_counter = 0.0;
        state.frame += 1;
        if state.frame >= 5 {
            state.frame = 0;
        }
    }
}

/// NPC.cs 70571-70648 (`case 494:`, `495:`, the crawdads): `ai[2]` above 0 holds the attack frames 5, 6 or 7 (by `ai[2]` under
/// 7, 14, 20; above 20 the frame stays). Grounded: facing from `direction`; airborne or walking against the facing: frame 2 rising,
/// 3 falling; standing 0; walking steps the frame by |vx| per tick over 8, 16, 24, 32 and 39 (frame 4 from 32 up, then reset).
fn crawdad_group(input: &FrameInput, state: &mut FrameState) {
    let ai2 = input.ai2;
    if ai2 > 0.0 {
        if ai2 < 7.0 {
            state.frame = 5;
        } else if ai2 < 14.0 {
            state.frame = 6;
        } else if ai2 < 20.0 {
            state.frame = 7;
        }
        return;
    }
    if input.velocity[1] == 0.0 {
        if input.direction == 1 {
            state.sprite_direction = 1;
        }
        if input.direction == -1 {
            state.sprite_direction = -1;
        }
    }
    let vx = input.velocity[0];
    if input.velocity[1] != 0.0 || (input.direction == -1 && vx > 0.0) || (input.direction == 1 && vx < 0.0) {
        state.frame_counter = 0.0;
        state.frame = if input.velocity[1] < 0.0 { 2 } else { 3 };
        return;
    }
    if vx == 0.0 {
        state.frame_counter = 0.0;
        state.frame = 0;
        return;
    }
    state.frame_counter += f64::from(vx.abs());
    state.frame = if state.frame_counter < 8.0 {
        0
    } else if state.frame_counter < 16.0 {
        1
    } else if state.frame_counter < 24.0 {
        2
    } else if state.frame_counter < 32.0 {
        3
    } else if state.frame_counter < 39.0 {
        4
    } else {
        state.frame_counter = 0.0;
        4
    };
}

/// NPC.cs 72315-72381 (`case 449:` ... `case 452:`, the bone throwers). Grounded: facing from `direction`; `ai[2]` above 0 holds
/// the throw frames `frame_count - 5 + n` (n from `ai[1]`: 1 from 50, 2 from 43, 3 from 36, 4 from 29, else 0) and resets the
/// counter; standing 0; walking holds frame 2 at least, steps by 2|vx| a tick past 6 and wraps to 2 at 15. Airborne: frame 1.
fn bone_thrower_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        if input.direction == 1 {
            state.sprite_direction = 1;
        }
        if input.direction == -1 {
            state.sprite_direction = -1;
        }
        if input.ai2 > 0.0 {
            state.sprite_direction = input.direction;
            let ai1 = input.ai1;
            let n = if ai1 >= 50.0 {
                1
            } else if ai1 >= 43.0 {
                2
            } else if ai1 >= 36.0 {
                3
            } else if ai1 >= 29.0 {
                4
            } else {
                0
            };
            state.frame = frame_count(input.npc_type) - 5 + n;
            state.frame_counter = 0.0;
            return;
        }
        if input.velocity[0] == 0.0 {
            state.frame = 0;
            return;
        }
        if state.frame < 2 {
            state.frame = 2;
        }
        state.frame_counter += f64::from(input.velocity[0].abs() * 2.0);
        if state.frame_counter > 6.0 {
            state.frame += 1;
            state.frame_counter = 0.0;
        }
        if state.frame >= 15 {
            state.frame = 2;
        }
    } else {
        state.frame_counter = 0.0;
        state.frame = 1;
    }
}

/// NPC.cs 72371-72432 (`case 481:`) and 72433-72495 (`case 468:`), the two thrower walks. Grounded: the facing follows
/// `direction`; with `ai[2]` above 0 the frame is `15 + k` (k from `ai[1]`: -14 or -15 below 22, 3 below 28, 2 below 34, 1
/// below 40, else 0; 481 and 468 differ only in the first value) and the counter resets. Standing still: 1 for 481, 0 for
/// 468. Walking: at least frame 2, the counter goes up by 2 |vx| a tick, past 6 the frame steps, and it wraps to 2 at 15.
/// Airborne: the counter resets; frame 0 for 481, 1 for 468. Draw-only.
fn thrower_walk_group(input: &FrameInput, state: &mut FrameState) {
    let is_481 = input.npc_type == 481;
    if input.velocity[1] == 0.0 {
        if input.direction == 1 {
            state.sprite_direction = 1;
        }
        if input.direction == -1 {
            state.sprite_direction = -1;
        }
        if input.ai2 > 0.0 {
            state.sprite_direction = input.direction;
            let ai1 = input.ai1;
            let k = if ai1 < 22.0 {
                if is_481 { -14 } else { -15 }
            } else if ai1 < 28.0 {
                3
            } else if ai1 < 34.0 {
                2
            } else if ai1 < 40.0 {
                1
            } else {
                0
            };
            state.frame = 15 + k;
            state.frame_counter = 0.0;
        } else if input.velocity[0] == 0.0 {
            state.frame = if is_481 { 1 } else { 0 };
        } else {
            if state.frame < 2 {
                state.frame = 2;
            }
            state.frame_counter += f64::from(input.velocity[0].abs() * 2.0);
            if state.frame_counter > 6.0 {
                state.frame += 1;
                state.frame_counter = 0.0;
            }
            if state.frame >= 15 {
                state.frame = 2;
            }
        }
    } else {
        state.frame_counter = 0.0;
        state.frame = if is_481 { 0 } else { 1 };
    }
}

/// NPC.cs 72830-72858 (`case 520:`). Grounded: the facing follows `direction`; the counter goes up by |vx| a tick, and past
/// 6 the frame steps by one (to 0 when |vx| is under 0.2); at the last frame it wraps to 1; standing still is frame 0.
/// Airborne: the counter resets and the frame is 1. Draw-only.
fn land_walk_520_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        state.sprite_direction = input.direction;
        let vx = input.velocity[0];
        state.frame_counter += f64::from(vx.abs());
        if state.frame_counter > 6.0 {
            if vx.abs() < 0.2 {
                state.frame = 0;
            } else {
                state.frame += 1;
            }
            state.frame_counter = 0.0;
        }
        if state.frame >= frame_count(input.npc_type) {
            state.frame = 1;
        }
        if vx == 0.0 {
            state.frame = 0;
        }
    } else {
        state.frame_counter = 0.0;
        state.frame = 1;
    }
}

/// The vortex and stardust types (NPC.cs 71034-71672, `case 409:` ... `case 429:`, without 412-414 (no case in FindFrame) and
/// 422 (throws in vanilla's setup)). 416 (the vortexian's crystal) takes the frame of `Main.npc[ai[0]]` (type 415, the
/// vortexian): see [`Host`]. The `ai[]` branches are ported as written; the sweep covers `ai[0]` 0 with `ai[1]`/`ai[2]` 0 only.
const VORTEX_GROUP: [i32; 17] = [409, 410, 411, 415, 416, 417, 418, 419, 420, 421, 423, 424, 425, 426, 427, 428, 429];

/// `Main.npc[ai[0]]` for 416: the vortexian's slot. `texture_loaded` is `TextureAssets.Npc[type].IsLoaded` of that type; `frame`
/// is its frame index (its draw-time frame, `frame.Y / (Height / frameCount)`). `None` when there is no such active NPC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Host {
    pub npc_type: i32,
    pub texture_loaded: bool,
    pub frame: i32,
}

/// The vortex and stardust group (see [`VORTEX_GROUP`]). Frames are indices (vanilla's `frame.Y / num`); `return` is vanilla's
/// `break` (nothing follows the switch). Draw-only: no AI reads these states.
fn vortex_group(input: &FrameInput, state: &mut FrameState) {
    let n = frame_count(input.npc_type);
    let vx = input.velocity[0];
    let vy = input.velocity[1];
    let dir = input.direction;
    let ai0 = input.ai0;
    let ai1 = input.ai1;
    let fc = &mut state.frame_counter;
    let frame = &mut state.frame;
    let facing = &mut state.sprite_direction;
    match input.npc_type {
        415 => {
            if input.ai2 < 0.0 {
                if *frame != 8 && *frame != 9 && *frame != 0 {
                    *fc = 0.0;
                }
                *fc += 1.0;
                let mut num128 = 0;
                if *fc > 10.0 {
                    num128 = 8 + (*fc as i32) / 4 % 2;
                }
                if *fc > 42.0 {
                    num128 = 0;
                    *fc = 0.0;
                }
                *frame = num128;
            } else if vy == 0.0 {
                if dir != 0 {
                    *facing = dir;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs() * 0.5);
                if *fc >= 8.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n - 2 {
                    *frame = 2;
                }
                if vx == 0.0 {
                    *frame = 0;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        416 => {
            // Vanilla's client branch: the vortexian's frame, when that NPC is active and its sheet is loaded.
            if let Some(h) = input.host {
                if h.texture_loaded && h.npc_type == 415 {
                    *frame = h.frame;
                }
            }
        }
        417 => {
            if ai0 == 0.0 {
                if vy == 0.0 {
                    *facing = dir;
                } else if vy < 0.0 {
                    *fc = 0.0;
                }
                *fc += f64::from(vx.abs() * 1.1_f32);
                *frame = (*fc / 6.0) as i32;
                if *fc >= 48.0 {
                    *fc = 0.0;
                }
            } else if ai0 == 1.0 {
                *fc = 0.0;
                *frame = 9 + (ai1 / 6.0) as i32;
            } else if ai0 == 5.0 {
                *fc = 0.0;
                *frame = 13 - (ai1 / 6.0) as i32;
            } else {
                *fc = 0.0;
                *frame = 14;
            }
        }
        418 => {
            if ai0 == 0.0 || ai0 == 1.0 || ai0 == -1.0 {
                *fc += 1.0;
                if *fc > 6.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame > 4 {
                    *frame = 0;
                }
            } else if ai0 == 2.0 {
                *frame = if ai1 < 10.0 {
                    5
                } else if ai1 < 20.0 {
                    6
                } else {
                    7
                };
            } else if ai0 == -2.0 {
                *fc += 1.0;
                if *fc > 12.0 {
                    *fc = 0.0;
                    *frame += 1;
                }
                if *frame > 7 {
                    *frame = 5;
                }
            }
        }
        419 => {
            if input.ai2 < 0.0 {
                if dir != 0 {
                    *facing = dir;
                }
                if *frame >= 9 {
                    *frame = 2;
                    *fc = 0.0;
                }
                if *frame < 2 {
                    *frame = 2;
                    *fc = 0.0;
                }
                *fc += 1.0;
                if *fc >= 10.0 {
                    *fc = 8.0;
                }
                *frame = if *fc < 6.0 { (2.0 + *fc / 3.0) as i32 } else { (4.0 + (*fc - 6.0)) as i32 };
            } else if vy == 0.0 {
                if dir != 0 {
                    *facing = dir;
                }
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return;
                }
                *fc += f64::from(vx.abs());
                *fc += 1.0;
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 9;
                }
                if *frame < 9 {
                    *frame = 9;
                }
            } else {
                *frame = 1;
                *fc = 0.0;
            }
        }
        420 => {
            *fc += 1.0;
            if *fc >= 5.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        421 => {
            if ai0 == 5.0 {
                *fc += 1.0;
            }
            *fc += 1.0;
            if *fc >= 5.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        423 => {
            if input.ai2 == 1.0 {
                let num41 = if ai1 >= 30.0 && ai1 < 45.0 { 3 } else { 2 };
                *frame = num41;
                return;
            }
            if vy != 0.0 {
                *frame = 1;
                return;
            }
            if vx == 0.0 {
                *frame = 0;
                return;
            }
            *facing = if -vx > 0.0 { 1 } else { -1 };
            if *frame < 4 {
                *frame = 4;
            }
            *fc += f64::from(1.0 + vx.abs() / 2.0);
            if *fc > 6.0 {
                *frame += 1;
                *fc = 0.0;
            }
            if *frame >= n {
                *frame = 4;
            }
        }
        424 => {
            if vy == 0.0 {
                if dir != 0 {
                    *facing = -dir;
                }
                if input.ai2 > 0.0 {
                    *frame = if ai1 > 90.0 { n - 2 } else { n - 1 };
                    *fc = 0.0;
                    return;
                }
                if vx == 0.0 {
                    *frame = 0;
                    return;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs());
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n - 2 {
                    *frame = 2;
                }
            } else {
                *fc = 0.0;
                *frame = 1;
            }
        }
        425 => {
            if dir != 0 {
                *facing = -dir;
            }
            if input.ai2 == 1.0 {
                *fc += 1.0;
                if *fc >= 3.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 12 || *frame < 10 {
                    *frame = 10;
                }
            } else if vy != 0.0 {
                *fc = 0.0;
                *frame = 1;
            } else if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
            } else {
                *fc += f64::from(vx.abs());
                if *fc >= 8.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 9 || *frame < 2 {
                    *frame = 2;
                }
            }
        }
        426 => {
            if dir != 0 {
                *facing = dir;
            }
            if ai1 >= 45.0 {
                if vy == 0.0 {
                    *frame = 8;
                    return;
                }
                *fc += 1.0;
                if *fc >= 2.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= 15 || *frame < 12 {
                    *frame = 12;
                }
            } else if vy != 0.0 {
                *fc += 1.0;
                if *fc >= 2.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= 12 || *frame < 9 {
                    *frame = 9;
                }
            } else if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
            } else {
                *fc += f64::from(vx.abs());
                if *fc >= 10.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 7 || *frame < 1 {
                    *frame = 1;
                }
            }
        }
        427 => {
            if dir != 0 {
                *facing = dir;
            }
            if vy != 0.0 {
                *fc += 1.0;
                if *fc >= 2.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= 9 || *frame < 6 {
                    *frame = 6;
                }
            } else if vx == 0.0 {
                *fc = 0.0;
                *frame = 0;
            } else {
                *fc += f64::from(vx.abs());
                if *fc >= 8.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame > 5 || *frame < 1 {
                    *frame = 1;
                }
            }
        }
        428 => {
            if vy == 0.0 {
                if dir != 0 {
                    *facing = dir;
                }
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return;
                }
                *fc += f64::from(vx.abs());
                *fc += 1.0;
                if *fc > 10.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n - 1 {
                    *frame = 0;
                }
            } else if *frame != 4 {
                if *fc > 0.0 {
                    *fc = 0.0;
                }
                *fc -= 1.0;
                if *fc < -10.0 || vy > 0.6 {
                    *frame = 4;
                    *fc = 0.0;
                }
            }
        }
        429 => {
            if vy == 0.0 {
                if dir != 0 {
                    *facing = dir;
                }
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs());
                *fc += 1.0;
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n {
                    *frame = 2;
                }
            } else {
                *frame = 1;
                *fc = 0.0;
            }
        }
        409 => {
            if vy == 0.0 && ai1 <= 30.0 && ai1 > 0.0 {
                *frame = n - 1;
                *fc = 0.0;
                return;
            }
            if vy == 0.0 {
                *facing = dir;
            }
            *fc += 1.0;
            if *fc >= 6.0 {
                *fc = 0.0;
                *frame += 1;
                if *frame >= n - 2 {
                    *frame = 0;
                }
            }
        }
        410 => {
            *fc += f64::from(vx.abs());
            if *fc >= 10.0 {
                *fc -= 10.0;
                *frame += 1;
                if *frame >= n {
                    *frame = 0;
                }
            }
        }
        411 => {
            if ai1 >= 120.0 && ai1 < 240.0 {
                *facing = -dir;
                *frame = n - 1;
                *fc = 0.0;
            } else if vy == 0.0 {
                if dir != 0 {
                    *facing = -dir;
                }
                if vx == 0.0 {
                    *frame = 0;
                    *fc = 0.0;
                    return;
                }
                if *frame < 2 {
                    *frame = 2;
                }
                *fc += f64::from(vx.abs());
                *fc += 1.0;
                if *fc > 6.0 {
                    *frame += 1;
                    *fc = 0.0;
                }
                if *frame >= n - 1 {
                    *frame = 2;
                }
            } else {
                *frame = 1;
                *fc = 0.0;
            }
        }
        _ => {}
    }
}

/// NPC.cs 73527-73550 (`case 305:` ... `case 309:`, the scarecrows): `spriteDirection = direction` while standing; the frame is
/// 5 for `velocity.Y` below -3, 0 for -3 up to 0, 3 for 0 up to 2 and 1 from 2 up. `rotation` is the snapshot's (drawn).
fn scarecrow_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        state.sprite_direction = input.direction;
    }
    let vy = input.velocity[1];
    state.frame = if vy < -3.0 {
        5
    } else if vy <= 0.0 {
        0
    } else if vy < 2.0 {
        3
    } else {
        1
    };
}

/// NPC.cs 76776-76813 (`case 269:` ... `case 280:`, the armored bones). Grounded: the facing follows `direction`; standing
/// (`vx` 0) is frame 0; otherwise the frame is at least 2, `frameCounter` goes up by 2 |vx| + 1 a tick, and at more than 6
/// the frame steps (wrapping to 2 at the last frame). Airborne: frame 0 and the counter reset. Draw-only.
fn armored_bones_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        if input.direction == 1 {
            state.sprite_direction = 1;
        }
        if input.direction == -1 {
            state.sprite_direction = -1;
        }
        if input.velocity[0] == 0.0 {
            state.frame_counter = 0.0;
            state.frame = 0;
            return;
        }
        if state.frame < 2 {
            state.frame = 2;
        }
        state.frame_counter += f64::from(input.velocity[0].abs() * 2.0);
        state.frame_counter += 1.0;
        if state.frame_counter > 6.0 {
            state.frame += 1;
            state.frame_counter = 0.0;
        }
        if state.frame >= frame_count(input.npc_type) {
            state.frame = 2;
        }
    } else {
        state.frame_counter = 0.0;
        state.frame = 0;
    }
}

/// NPC.cs 70763-70800 (`case 498:` ... `case 506:`, the salamanders). Grounded: the facing follows `direction`; while `ai[2]` is
/// above 0 the attack frame is 8 (9 for `ai[1]` 12 to 34) and the counter is 0; standing (`vx` 0) is frame 0; walking steps
/// the frame at more than 4 with `|vx|` a tick and wraps to 0 past frame 7. Airborne: frame 10. Draw-only.
fn salamander_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        if input.direction == 1 {
            state.sprite_direction = 1;
        }
        if input.direction == -1 {
            state.sprite_direction = -1;
        }
        if input.ai2 > 0.0 {
            state.sprite_direction = input.direction;
            state.frame = if input.ai1 < 12.0 {
                8
            } else if input.ai1 < 34.0 {
                9
            } else {
                8
            };
            state.frame_counter = 0.0;
            return;
        }
        if input.velocity[0] == 0.0 {
            state.frame = 0;
            return;
        }
        state.frame_counter += f64::from(input.velocity[0].abs());
        if state.frame_counter > 4.0 {
            state.frame += 1;
            state.frame_counter = 0.0;
        }
        if state.frame > 7 {
            state.frame = 0;
        }
    } else {
        state.frame_counter = 0.0;
        state.frame = 10;
    }
}

/// NPC.cs 70826-70859 (`case 524:` ... `case 527:`, the desert ghouls). Grounded: the facing follows `direction` when it is
/// not 0; standing is frame 0; a walk from frame 2 (1 and 0 move up to it) steps at more than 9 with `|vx|` + 1 a tick and
/// wraps to 2. Airborne: frame 1. Draw-only.
fn desert_ghoul_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        if input.direction != 0 {
            state.sprite_direction = input.direction;
        }
        if input.velocity[0] == 0.0 {
            state.frame = 0;
            state.frame_counter = 0.0;
            return;
        }
        if state.frame <= 1 {
            state.frame = 2;
        }
        state.frame_counter += f64::from(input.velocity[0].abs());
        state.frame_counter += 1.0;
        if state.frame_counter > 9.0 {
            state.frame += 1;
            state.frame_counter = 0.0;
        }
        if state.frame >= frame_count(input.npc_type) {
            state.frame = 2;
        }
    } else {
        state.frame = 1;
        state.frame_counter = 0.0;
    }
}

/// NPC.cs 70860-70890 (`case 528:` and `case 529:`, the desert lamias). As the ghouls, but the walk wraps to frame 1 at the
/// last but one frame, and the air frame is the last one.
fn desert_lamia_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        if input.direction != 0 {
            state.sprite_direction = input.direction;
        }
        if input.velocity[0] == 0.0 {
            state.frame = 0;
            state.frame_counter = 0.0;
            return;
        }
        state.frame_counter += f64::from(input.velocity[0].abs());
        state.frame_counter += 1.0;
        if state.frame_counter > 9.0 {
            state.frame += 1;
            state.frame_counter = 0.0;
        }
        if state.frame >= frame_count(input.npc_type) - 1 {
            state.frame = 1;
        }
    } else {
        state.frame = frame_count(input.npc_type) - 1;
        state.frame_counter = 0.0;
    }
}

/// NPC.cs 70981-71015 (`case 508:`, `532`, `580`, `582`). Airborne: frame 1; standing: frame 0. Grounded: the facing turns
/// with the walk's direction when `direction` and `vx` agree; a walk from frame 2 steps at more than 6 with `1 + |vx| / 2`.
fn walker_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] != 0.0 {
        state.frame = 1;
        return;
    }
    if input.velocity[0] == 0.0 {
        state.frame = 0;
        return;
    }
    if input.direction < 0 && input.velocity[0] < 0.0 {
        state.sprite_direction = -1;
    }
    if input.direction > 0 && input.velocity[0] > 0.0 {
        state.sprite_direction = 1;
    }
    if state.frame < 2 {
        state.frame = 2;
    }
    let step = 1.0f32 + input.velocity[0].abs() / 2.0f32;
    state.frame_counter += f64::from(step);
    if state.frame_counter > 6.0 {
        state.frame += 1;
        state.frame_counter = 0.0;
    }
    if state.frame >= frame_count(input.npc_type) {
        state.frame = 2;
    }
}

/// NPC.cs 77275-77320 (`case 3:` fighter group). Frame 0 standing, 1 and 3 the walk cycle (8-unit steps by |velocity.X|),
/// 2 while airborne or turning; the `spriteDirection` follows `direction` while grounded.
fn fighter_group(input: &FrameInput, state: &mut FrameState) {
    if input.velocity[1] == 0.0 {
        if input.direction == 1 {
            state.sprite_direction = 1;
        }
        if input.direction == -1 {
            state.sprite_direction = -1;
        }
    }
    let vx = input.velocity[0];
    if input.velocity[1] != 0.0
        || (input.direction == -1 && vx > 0.0)
        || (input.direction == 1 && vx < 0.0)
    {
        state.frame_counter = 0.0;
        state.frame = 2;
        return;
    }
    if vx == 0.0 {
        state.frame_counter = 0.0;
        state.frame = 0;
        return;
    }
    state.frame_counter += f64::from(vx.abs());
    if state.frame_counter < 8.0 {
        state.frame = 0;
    } else if state.frame_counter < 16.0 {
        state.frame = 1;
    } else if state.frame_counter < 24.0 {
        state.frame = 2;
    } else if state.frame_counter < 32.0 {
        state.frame = 1;
    } else {
        state.frame_counter = 0.0;
    }
}

/// NPC.cs 71715-71760 (`case 1:` walk group).
fn walk_group(input: &FrameInput, state: &mut FrameState) {
    let num2 = motion_state(input);
    state.frame_counter += 1.0;
    if num2 > 0 {
        state.frame_counter += 1.0;
    }
    if num2 == 4 {
        state.frame_counter += 1.0;
    }
    if state.frame_counter >= 8.0 {
        state.frame += 1;
        state.frame_counter = 0.0;
    }
    if state.frame >= frame_count(input.npc_type) {
        state.frame = 0;
    }
}

/// NPC.cs 74990-75010 (`case 2:` flyer frame). The 8-tick step; 660 (6) is not in this group.
fn flyer_group(input: &FrameInput, state: &mut FrameState) {
    state.frame_counter += 1.0;
    if state.frame_counter >= 8.0 {
        state.frame += 1;
        state.frame_counter = 0.0;
    }
    if state.frame >= frame_count(input.npc_type) {
        state.frame = 0;
    }
    // Vanilla's case 2 (NPC.cs 75001-75006): `spriteDirection` from the velocity for 2, 190-194, 317 and 318 (1 to the
    // right, -1 to the left, unchanged at 0). Found by the all-types sweep (plan 69, 7c part 5): these types' facing was
    // not in the frame layer. 169 and 121/660 take the other branch and are not changed here.
    if FLYER_DIR_GROUP.contains(&input.npc_type) {
        if input.velocity[0] > 0.0 {
            state.sprite_direction = 1;
        } else if input.velocity[0] < 0.0 {
            state.sprite_direction = -1;
        }
    }
}

/// `rotation` as the frame layer sets it (draw-time `FindFrame` writes); the other types keep the snapshot's (drawn).
/// * 417 SolarSroller: upright at `ai[0]` 0 (NPC.cs 71113, `rotation = 0`).
/// * 473-476 (the mimics): `rotation = 0` at `ai[0]` 0, 7, 1, 8, 2, 6, 3 and 4.1, and at 4 with `ai[2] == 1` (NPC.cs 72076-72230).
/// * 356, 444, 653, 661: `rotation = velocity.X * 0.3f` (NPC.cs 73691).
/// * 558-560: along the velocity at `ai[0]` 2, else `velocity.X * 0.1f` (NPC.cs 68715).
/// * `rotation = velocity.X * k` every call: 61, 252, 301, 74, 297, 298, 442, 671-675, 62, 66, 156, 75, 152, 158, 226 and the bat
///   block 48, 49, 51, 93, 316, 664 (k 0.1); 210, 211 (0.2); 122 (0.05); 330, 490 (0.15) (NPC.cs 74484-75850).
pub fn frame_rotation(npc_type: i32, ai: [f32; 4], velocity: [f32; 2], rotation: f32, wet: bool) -> f32 {
    let ai0 = ai[0];
    match npc_type {
        // 363/365/609 and 603 (NPC.cs 74719-74830): 0 while wet or standing, else `velocity.X * 0.1f`.
        363 | 365 | 609 | 603 => {
            if wet || (velocity[0] == 0.0 && velocity[1] == 0.0) {
                0.0
            } else {
                velocity[0] * 0.1
            }
        }
        417 if ai0 == 0.0 => 0.0,
        473..=476 if [0.0, 7.0, 1.0, 8.0, 2.0, 6.0, 3.0, 4.1].contains(&ai0) || (ai0 == 4.0 && ai[2] == 1.0) => 0.0,
        356 | 444 | 653 | 661 => velocity[0] * 0.3,
        // 558-560 (NPC.cs 68715): along the velocity (turned by pi when moving left) at `ai[0]` 2, else `velocity.X * 0.1f`.
        558..=560 => {
            if ai0 == 2.0 {
                let mut r = f64::from(velocity[1]).atan2(f64::from(velocity[0])) as f32;
                if velocity[0] < 0.0 {
                    r += std::f32::consts::PI;
                }
                r
            } else {
                velocity[0] * 0.1
            }
        }
        578 | 583 | 584 | 585 | 61 | 252 | 301 | 74 | 297 | 298 | 442 | 671..=675 | 62 | 66 | 156 | 75 | 152 | 158 | 226 | 48 | 49 | 51 | 93 | 316 | 664 | 82 | 137 | 182 | 253 | 662 => velocity[0] * 0.1,
        210 | 211 => velocity[0] * 0.2,
        122 => velocity[0] * 0.05,
        330 | 490 => velocity[0] * 0.15,
        _ => rotation,
    }
}

/// The types whose drawn `rotation` is the frame state's (`FrameState::rotation`), not the snapshot's: 574, 575.
pub fn turns_rotation(npc_type: i32) -> bool {
    matches!(npc_type, 574 | 575)
}

/// The flyers whose facing the frame layer owns (vanilla's first `case 2:` branch, NPC.cs 75001-75006): the client draws
/// their `spriteDirection` from the frame state, not the snapshot. Also 626/627, whose block turns them by the velocity too
/// (NPC.cs 77733).
pub fn flyer_turns(npc_type: i32) -> bool {
    FLYER_DIR_GROUP.contains(&npc_type) || matches!(npc_type, 626 | 627)
}

const FLYER_DIR_GROUP: [i32; 8] = [2, 190, 191, 192, 193, 194, 317, 318];

#[cfg(test)]
mod tests {
    use super::*;

    fn input(npc_type: i32, ai_action: i32, vx: f32, vy: f32) -> FrameInput {
        FrameInput { npc_type, ai_action, velocity: [vx, vy], direction: 1, ai2: 0.0, ai0: 0.0, ai1: 0.0, texture_loaded: true, talk: Talk::default(), host: None, ai3: 0.0, local_ai0: 0.0, local_ai2: 0.0, local_ai3: 0.0, wet: false, extra: Default::default() }
    }

    /// Runs `ticks` draw ticks and returns the frame index after each one.
    fn run(i: FrameInput, ticks: usize) -> Vec<i32> {
        let mut st = FrameState::default();
        (0..ticks).map(|_| {
            advance(&i, &mut st);
            st.frame
        }).collect()
    }

    #[test]
    fn slime_idle_steps_every_eight_ticks_and_wraps_at_its_frame_count() {
        // Type 1 has 2 frames (npcFrameCount[1]): frame 1 at tick 8, back to 0 at tick 16.
        let f = run(input(1, 0, 0.0, 0.0), 16);
        assert_eq!(f[6], 0);
        assert_eq!(f[7], 1);
        assert_eq!(f[14], 1);
        assert_eq!(f[15], 0);
    }

    #[test]
    fn walking_counts_two_per_tick_and_a_jump_three() {
        // Grounded and moving: num2 = 1, two per tick: the step comes at tick 4.
        let walk = run(input(1, 0, 1.0, 0.0), 4);
        assert_eq!(walk[2], 0);
        assert_eq!(walk[3], 1);
        // aiAction 1 (the jump): num2 = 4, three per tick: the step comes at tick 3.
        let jump = run(input(1, 1, 0.0, 0.0), 3);
        assert_eq!(jump[1], 0);
        assert_eq!(jump[2], 1);
    }

    #[test]
    fn flyer_steps_every_eight_ticks_and_ignores_velocity() {
        // Type 2 (Demon Eye): 2 frames; the velocity does not change the frame counter.
        let still = run(input(2, 0, 0.0, 0.0), 8);
        let moving = run(input(2, 0, 5.0, -3.0), 8);
        assert_eq!(still, moving);
        assert_eq!(still[7], 1);
    }

    #[test]
    fn unlisted_type_and_unloaded_sheet_leave_the_state_alone() {
        let mut st = FrameState { frame: 1, frame_counter: 3.0, sprite_direction: 1, rotation: 0.0 };
        assert!(!advance(&input(9999, 0, 1.0, 0.0), &mut st));
        assert_eq!(st, FrameState { frame: 1, frame_counter: 3.0, sprite_direction: 1, rotation: 0.0 });
        let unloaded = FrameInput { texture_loaded: false, ..input(2, 0, 0.0, 0.0) };
        assert!(advance(&unloaded, &mut st));
        assert_eq!(st, FrameState { frame: 1, frame_counter: 3.0, sprite_direction: 1, rotation: 0.0 });
    }

    fn fighter(vx: f32, vy: f32, direction: i32) -> FrameInput {
        FrameInput { npc_type: 3, ai_action: 0, velocity: [vx, vy], direction, ai2: 0.0, ai0: 0.0, ai1: 0.0, texture_loaded: true, talk: Talk::default(), host: None, ai3: 0.0, local_ai0: 0.0, local_ai2: 0.0, local_ai3: 0.0, wet: false, extra: Default::default() }
    }

    #[test]
    fn fighter_walks_through_the_cycle_and_is_airborne_on_frame_two() {
        // 1.5 per tick, moving with its direction: 0 until 8 units, 1 until 16, 2 until 24, 1 until 32, then reset.
        let mut st = FrameState { frame: 0, frame_counter: 0.0, sprite_direction: 1, rotation: 0.0 };
        let f: Vec<i32> = (0..24)
            .map(|_| {
                advance(&fighter(1.5, 0.0, 1), &mut st);
                st.frame
            })
            .collect();
        assert_eq!(f[4], 0); // 6 units
        assert_eq!(f[5], 1); // 9 units
        assert_eq!(f[10], 2); // 16.5 units
        assert_eq!(f[21], 1); // 33 units: the counter resets and the frame is held at 1 (31.5 units before)
        // Airborne (vy != 0) and turning (direction -1 moving right) both give frame 2 and reset the counter.
        advance(&fighter(1.5, -2.0, 1), &mut st);
        assert_eq!((st.frame, st.frame_counter), (2, 0.0));
        advance(&fighter(1.5, 0.0, -1), &mut st);
        assert_eq!((st.frame, st.frame_counter), (2, 0.0));
    }

    #[test]
    fn faeling_steps_its_cell_row_every_three_ticks() {
        // frameCounter goes up by 2 a tick: the row changes at tick 3, then every 3 ticks, wrapping at 5.
        let mut st = FrameState::default();
        let rows: Vec<i32> = (0..16)
            .map(|_| {
                advance(&FrameInput { npc_type: 677, ai_action: 0, velocity: [0.0, 0.0], direction: 1, ai2: 0.0, ai0: 0.0, ai1: 0.0, texture_loaded: true, talk: Talk::default(), host: None, ai3: 0.0, local_ai0: 0.0, local_ai2: 0.0, local_ai3: 0.0, wet: false, extra: Default::default() }, &mut st);
                st.frame
            })
            .collect();
        assert_eq!(rows[1], 0);
        assert_eq!(rows[2], 1);
        assert_eq!(rows[5], 2);
        assert_eq!(rows[14], 0); // 15 ticks: five rows, back at 0
        assert_eq!(st.sprite_direction, 1);
    }

    #[test]
    fn zombie_swing_frames_follow_ai2_and_leave_the_walk_alone() {
        let mut st = FrameState { frame: 1, frame_counter: 3.0, sprite_direction: 1, rotation: 0.0 };
        let swing = |ai2: f32| FrameInput { npc_type: 430, ai_action: 0, velocity: [1.5, 0.0], direction: 1, ai2, ai0: 0.0, ai1: 0.0, texture_loaded: true, talk: Talk::default(), host: None, ai3: 0.0, local_ai0: 0.0, local_ai2: 0.0, local_ai3: 0.0, wet: false, extra: Default::default() };
        advance(&swing(4.0), &mut st);
        assert_eq!((st.frame, st.frame_counter), (3, 3.0));
        advance(&swing(9.0), &mut st);
        assert_eq!(st.frame, 4);
        advance(&swing(14.0), &mut st);
        assert_eq!(st.frame, 5);
        advance(&swing(20.0), &mut st);
        assert_eq!(st.frame, 6);
        // ai[2] back to 0: the walk resumes from the counter it kept (3 + 1.5 = 4.5 units, frame 0).
        advance(&swing(0.0), &mut st);
        assert_eq!((st.frame, st.frame_counter), (0, 4.5));
    }

    #[test]
    fn fighter_faces_its_direction_only_while_grounded() {
        let mut st = FrameState { frame: 0, frame_counter: 0.0, sprite_direction: 1, rotation: 0.0 };
        advance(&fighter(0.0, 0.0, -1), &mut st);
        assert_eq!(st.sprite_direction, -1);
        advance(&fighter(0.0, 1.0, 1), &mut st); // airborne: unchanged
        assert_eq!(st.sprite_direction, -1);
        advance(&fighter(0.0, 0.0, 0), &mut st); // direction 0: unchanged
        assert_eq!(st.sprite_direction, -1);
        advance(&fighter(0.0, 0.0, 0), &mut st);
        assert_eq!(st.frame, 0);
    }

    fn skeleton(npc_type: i32, ai0: f32, vx: f32, vy: f32, direction: i32) -> FrameInput {
        FrameInput { npc_type, ai_action: 0, velocity: [vx, vy], direction, ai2: 0.0, ai0, ai1: 0.0, texture_loaded: true, talk: Talk::default(), host: None, ai3: 0.0, local_ai0: 0.0, local_ai2: 0.0, local_ai3: 0.0, wet: false, extra: Default::default() }
    }

    #[test]
    fn skeleton_hold_airborne_and_walk_follow_the_town_block() {
        // 21 (15 frames): the airborne tail sets frame 0 (21 and 31 are the only ones with `frame.Y = 0`); 73 sets 1.
        let mut st = FrameState::default();
        assert!(advance(&skeleton(21, 0.0, 0.0, -3.0, 1), &mut st));
        assert_eq!(st.frame, 0);
        assert!(advance(&skeleton(73, 0.0, 0.0, -3.0, 1), &mut st));
        assert_eq!(st.frame, 1);
        // The ai[0] 1001 hold (grounded): the last frame, the counter cleared.
        assert!(advance(&skeleton(21, 1001.0, 2.0, 0.0, 1), &mut st));
        assert_eq!((st.frame, st.frame_counter), (14, 0.0));
        // Walking adds 2|vx| + 1 per tick (3 at vx 1), steps at more than 6, and wraps to frame 2 past the last frame.
        let mut st = FrameState::default();
        for _ in 0..2 {
            advance(&skeleton(31, 0.0, 1.0, 0.0, 1), &mut st);
        }
        assert_eq!((st.frame, st.frame_counter), (2, 6.0));
        advance(&skeleton(31, 0.0, 1.0, 0.0, 1), &mut st);
        assert_eq!((st.frame, st.frame_counter), (3, 0.0));
        // An ai[0] value with its own branch (5, the 5 hold) is not handled and leaves the state alone.
        let before = st;
        assert!(!advance(&skeleton(31, 5.0, 1.0, 0.0, 1), &mut st));
        assert_eq!(st, before);
    }

    #[test]
    fn town_block_sets_known_values() {
        use crate::npc_town_sets::town_row;
        // Membership of the block (NPC.cs FindFrame case labels).
        assert!(town_row(17).is_some() && town_row(22).is_some() && town_row(637).is_some() && town_row(684).is_some());
        assert!(town_row(1).is_none() && town_row(-1).is_none() && town_row(9999).is_none());
        // Per-type sets (pristine NPCID.Sets: AttackFrameCount, ExtraFramesCount, IsTownSlime, IsTownPet).
        let r22 = town_row(22).unwrap();
        assert_eq!((r22.attack_frame_count, r22.extra_frames_count), (5, 10));
        assert!(!r22.is_town_slime && !r22.is_town_pet);
        let r637 = town_row(637).unwrap();
        assert_eq!((r637.attack_frame_count, r637.extra_frames_count), (0, 18));
        assert!(r637.is_town_pet && !r637.is_town_slime); // a pet, not a slime
        let r670 = town_row(670).unwrap();
        assert!(r670.is_town_slime && r670.is_town_pet);
        assert_eq!(frame_count(22), 26);
    }

    fn town(npc_type: i32, ai0: f32, vx: f32, vy: f32, direction: i32) -> FrameInput {
        FrameInput { npc_type, ai_action: 0, velocity: [vx, vy], direction, ai2: 0.0, ai0, ai1: 0.0, texture_loaded: true, talk: Talk::default(), host: None, ai3: 0.0, local_ai0: 0.0, local_ai2: 0.0, local_ai3: 0.0, wet: false, extra: Default::default() }
    }

    #[test]
    fn town_sway_bursts_once_per_cycle_for_a_plain_type() {
        // NPC.cs 69880-69892: `ai[0]` 6 spawns the eight-dust burst when the sway passes from frame num60-5 to num60-4
        // (frameCounter 16 of each 300-tick cycle, from the start at frame 0). A plain type with a loaded sheet gets one.
        let mut rng = UnifiedRandom::new(7);
        let mut state = FrameState::default();
        let input = FrameInput { ai0: 6.0, ..town(37, 6.0, 0.0, 0.0, 1) };
        let mut bursts = 0;
        for _ in 0..60 {
            let mut fx = FrameEffects::default();
            assert!(advance_fx(&input, &mut state, &mut rng, &mut fx));
            if let Some(b) = fx.burst {
                assert_eq!(b.kinds.len(), 8);
                assert!(b.kinds.iter().all(|k| (139..143).contains(k)));
                bursts += 1;
            }
        }
        assert!(bursts >= 1, "no burst in 60 ticks");
    }

    #[test]
    fn town_plain_ai2_holds_the_last_frame_then_the_first() {
        // 22 (26 frames, attack 5): num60 = 21. From frame 0, the counter reaches 40 at the 40th tick: frame 20 (the last).
        let mut st = FrameState::default();
        for _ in 0..40 {
            assert!(advance(&town(22, 2.0, 0.0, 0.0, 1), &mut st));
        }
        assert_eq!((st.frame, st.frame_counter), (20, 0.0));
        // On the last frame the counter runs to 5 and the frame goes back to 0.
        for _ in 0..5 {
            advance(&town(22, 2.0, 0.0, 0.0, 1), &mut st);
        }
        assert_eq!((st.frame, st.frame_counter), (0, 0.0));
    }

    #[test]
    fn town_plain_ai5_holds_frame_num60_minus_three_and_idle_and_walk_follow() {
        let mut st = FrameState { frame: 7, frame_counter: 9.0, sprite_direction: 1, rotation: 0.0 };
        advance(&town(38, 5.0, 0.0, 0.0, 1), &mut st);
        assert_eq!((st.frame, st.frame_counter), (18, 0.0)); // npcFrameCount 25, attack 4: num60 21, frame num60 - 3
        // Airborne: frame 1 whatever ai[0] is.
        advance(&town(38, 0.0, 0.0, -2.0, 1), &mut st);
        assert_eq!((st.frame, st.frame_counter), (1, 0.0));
        // Idle (ai[0] 0, no velocity): frame 0.
        advance(&town(107, 0.0, 0.0, 0.0, 1), &mut st);
        assert_eq!(st.frame, 0);
        // Walking at 1.5: counter +4 a tick; frame 2 at once, step at more than 6 (tick 2), frame 3.
        let mut st = FrameState::default();
        advance(&town(22, 0.0, 1.5, 0.0, 1), &mut st);
        assert_eq!((st.frame, st.frame_counter), (2, 4.0));
        advance(&town(22, 0.0, 1.5, 0.0, 1), &mut st);
        assert_eq!((st.frame, st.frame_counter), (3, 0.0));
    }

    #[test]
    fn town_plain_1001_holds_the_last_frame_without_effects() {
        let mut st = FrameState { frame: 2, frame_counter: 9.0, sprite_direction: 1, rotation: 0.0 };
        assert!(advance(&town(22, 1001.0, 1.0, 0.0, 1), &mut st));
        assert_eq!((st.frame, st.frame_counter), (frame_count(22) - 5 - 1, 0.0), "num60 less one: npcFrameCount less AttackFrameCount 5");
    }

    /// `ai[0]` 1 is the walk of `AI_007_TownEntities`; it and 8 have no branch of their own.
    #[test]
    fn townspeople_walk() {
        for (npc_type, ai0) in [(22, 1.0), (17, 1.0), (637, 1.0), (22, 8.0)] {
            let mut st = FrameState::default();
            let mut seen = std::collections::BTreeSet::new();
            for _ in 0..60 {
                assert!(advance(&town(npc_type, ai0, 1.0, 0.0, 1), &mut st));
                seen.insert(st.frame);
            }
            assert!(seen.len() > 5, "type {npc_type} at ai[0] {ai0}: frames {seen:?}");
        }
    }

    #[test]
    fn town_emote_without_effects_is_not_handled() {
        let mut st = FrameState::default();
        let i = town(22, 11.0, 0.0, 0.0, 1);
        assert!(!advance(&i, &mut st), "ai[0] 11 spawns effects: advance does not run it");
        assert_eq!(st, FrameState::default(), "and leaves the state alone");
    }

    #[test]
    fn town_emote_spawns_on_frame_zero_at_twenty_then_dust_at_fifty() {
        let mut rng = UnifiedRandom::new(7);
        let mut fx_all = Vec::new();
        for t in [17, 18, 22, 38, 107] {
            let row = town_row(t).expect("town row");
            let num60 = frame_count(t) - row.attack_frame_count;
            let mut st = FrameState::default();
            let i = town(t, 11.0, 0.0, 0.0, 1);
            let mut emote_at = Vec::new();
            let mut dust_at = Vec::new();
            for tk in 1..=80 {
                let mut fx = FrameEffects::default();
                assert!(advance_fx(&i, &mut st, &mut rng, &mut fx));
                if fx.emote.is_some() {
                    emote_at.push(tk);
                    assert_eq!(st.frame, num60 - 1, "the emote holds the last frame (type {t})");
                }
                if fx.dust > 0 {
                    dust_at.push(tk);
                    assert!((3..=6).contains(&fx.dust), "three to six dust");
                }
                if let Some(g) = fx.gore_type {
                    assert!((580..583).contains(&g));
                }
                fx_all.push(fx);
            }
            assert_eq!(emote_at, vec![20], "the first emote after twenty ticks on frame 0 (type {t})");
            assert_eq!(dust_at, vec![50 + 20], "dust at frameCounter 50, which is 30 ticks after the emote (type {t})");
        }
    }

    #[test]
    fn merchant_and_nurse_join_the_plain_town_group() {
        for t in [17, 18] {
            let mut st = FrameState::default();
            assert!(advance(&town(t, 0.0, 0.0, 0.0, 1), &mut st), "type {t} is handled for ai[0] 0");
            let mut st2 = FrameState::default();
            assert!(advance(&town(t, 2.0, 0.0, 0.0, 1), &mut st2), "type {t} is handled for ai[0] 2");
            assert!(advance(&town(t, 3.0, 0.0, 0.0, 1), &mut st2), "ai[0] 3 without CanTalk takes the tail");
        }
    }

    #[test]
    fn town_grounded_ai0_7_pauses_and_bubbles_at_16_and_160() {
        // Type 22 (the Guide, not a pet): frameCounter 16 asks for the bubble of 112, 160 for the bubble of 60.
        let mut rng = UnifiedRandom::new(3);
        let mut st = FrameState::default();
        let i = town(22, 7.0, 0.0, 0.0, 1);
        let num60 = frame_count(22) - town_row(22).expect("row").attack_frame_count;
        let (mut at, mut times) = (Vec::new(), Vec::new());
        for tk in 1..=440 {
            let mut fx = FrameEffects::default();
            assert!(advance_fx(&i, &mut st, &mut rng, &mut fx));
            assert!((0..num60).contains(&st.frame), "frame {} in range (tick {tk})", st.frame);
            if let Some(PickBubble { time: t, .. }) = fx.pick_bubble {
                at.push(tk);
                times.push(t);
            }
        }
        assert_eq!(times, vec![112, 60, 112, 60], "two bubbles per cycle of 220 ticks");
        assert_eq!(at, vec![16, 160, 236, 380]);
        // Without effects the frame still runs, and no bubble is asked for.
        let mut st2 = FrameState::default();
        for _ in 0..20 {
            assert!(advance(&i, &mut st2));
        }
        assert_eq!(st2.frame_counter, 20.0, "the counter runs without effects");
    }

    #[test]
    fn town_plain_leaves_unported_states_alone() {
        let mut st = FrameState { frame: 4, frame_counter: 3.0, sprite_direction: 1, rotation: 0.0 };
        let before = st;
        // 6, 11 and 24 (the spawns, without effects) are not handled: false, and the state is left alone. (7 and 19 are
        // handled without effects; only their bubble needs `advance_fx`.) 3/4 and 16/17 without CanTalk take the tail.
        for ai0 in [6.0, 11.0, 24.0] {
            assert!(!advance(&town(22, ai0, 1.0, 0.0, 1), &mut st));
            assert_eq!(st, before);
        }
    }

    fn talking(ai0: f32, nb_can_talk: bool) -> FrameInput {
        let talk = Talk {
            can_talk: true,
            local_ai: [0, 0],
            neighbour: Some(Neighbour { npc_type: 22, can_talk: nb_can_talk, local_ai: [0, 0] }),
        };
        FrameInput { talk, ..town(22, ai0, 0.0, 0.0, 1) }
    }

    #[test]
    fn talk_exchange_3_says_at_216_and_320_and_the_neighbour_answers_at_70() {
        let mut rng = UnifiedRandom::new(5);
        let mut st = FrameState::default();
        let i = talking(3.0, true);
        let mut got = Vec::new();
        for tk in 1..=320 {
            let mut fx = FrameEffects::default();
            assert!(advance_fx(&i, &mut st, &mut rng, &mut fx));
            assert!((0..(frame_count(22) - town_row(22).expect("row").attack_frame_count)).contains(&st.frame));
            if let Some(b) = fx.pick_bubble {
                got.push((tk, b));
            }
        }
        let b = |time, on_neighbour| PickBubble { time, on_neighbour, with_other: true };
        assert_eq!(got, vec![(70, b(90, true)), (216, b(70, false)), (320, b(100, false))]);
    }

    #[test]
    fn talk_exchange_neighbour_that_cannot_talk_gets_no_bubble_and_ai0_4_none() {
        let mut rng = UnifiedRandom::new(6);
        for ai0 in [3.0, 4.0] {
            let i = talking(ai0, false);
            let mut st2 = FrameState::default();
            for _ in 0..320 {
                let mut fx = FrameEffects::default();
                advance_fx(&i, &mut st2, &mut rng, &mut fx);
                if ai0 == 4.0 {
                    assert!(fx.pick_bubble.is_none(), "ai[0] 4 spawns no bubble");
                }
                if let Some(b) = fx.pick_bubble {
                    assert!(!b.on_neighbour && b.time != 90, "a non-talking neighbour does not answer");
                }
            }
        }
    }

    #[test]
    fn talk_pair_16_says_fixed_emotes_at_40_100_160_and_17_says_nothing() {
        let mut rng = UnifiedRandom::new(7);
        let mut st = FrameState::default();
        let i = talking(16.0, true);
        let mut got = Vec::new();
        for tk in 1..=320 {
            let mut fx = FrameEffects::default();
            assert!(advance_fx(&i, &mut st, &mut rng, &mut fx));
            if let Some(p) = fx.pair {
                got.push((tk, p.time));
                assert!([36, 37, 38, 33, 34, 35].contains(&p.this) && [36, 37, 38, 33, 34, 35].contains(&p.neighbour));
            }
        }
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), vec![40, 100, 160]);
        assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>(), vec![45, 45, 75]);
        let mut st17 = FrameState::default();
        let j = talking(17.0, true);
        for _ in 0..320 {
            let mut fx = FrameEffects::default();
            assert!(advance_fx(&j, &mut st17, &mut rng, &mut fx));
            assert!(fx.pair.is_none() && fx.pick_bubble.is_none());
        }
    }

    #[test]
    fn talk_pair_is_a_function_of_its_inputs_and_takes_the_counters_it_is_given() {
        // The counters come from the snapshot and nothing is kept between calls: the same inputs and the same stream give the
        // same effects, and the counter values are read (with both at 0 the pair picks 2 for both sides, so the emote set
        // is the same; the side rule only changes the ids).
        let run = |local_ai: [i32; 2]| {
            let mut rng = UnifiedRandom::new(11);
            let mut st = FrameState { frame_counter: 39.0, ..FrameState::default() };
            let mut i = talking(16.0, true);
            i.talk.local_ai = local_ai;
            let mut fx = FrameEffects::default();
            assert!(advance_fx(&i, &mut st, &mut rng, &mut fx));
            fx
        };
        assert_eq!(run([0, 1]), run([0, 1]), "no hidden state between calls");
        let p = run([0, 1]).pair.expect("frameCounter 40 makes the pair");
        assert!([36, 37, 38, 33, 34, 35].contains(&p.this) && [36, 37, 38, 33, 34, 35].contains(&p.neighbour));
    }

    #[test]
    fn talk_pair_needs_the_effects_and_the_neighbour_when_it_talks() {
        let mut st = FrameState::default();
        let mut rng = UnifiedRandom::new(8);
        assert!(!advance(&talking(16.0, true), &mut st), "CanTalk without effects is not handled");
        let no_nb = FrameInput { talk: Talk { neighbour: None, ..talking(3.0, true).talk }, ..talking(3.0, true) };
        let mut fx = FrameEffects::default();
        assert!(!advance_fx(&no_nb, &mut st, &mut rng, &mut fx), "no neighbour, no frame");
    }

    #[test]
    fn vortex_crystal_takes_the_vortexian_frame_and_stardust_branches_follow_ai0() {
        let base = |t: i32, ai0: f32| FrameInput {
            npc_type: t,
            ai_action: 0,
            velocity: [0.0, 0.0],
            direction: 1,
            ai2: 0.0,
            ai0,
            ai1: 0.0,
            texture_loaded: true,
            talk: Talk::default(),
            host: None,
            ai3: 0.0,
            local_ai0: 0.0,
            local_ai2: 0.0,
            local_ai3: 0.0,
            wet: false,
            extra: Default::default(),
        };
        let mut st = FrameState { frame: 3, ..Default::default() };
        advance(&FrameInput { host: Some(Host { npc_type: 415, texture_loaded: true, frame: 5 }), ..base(416, 0.0) }, &mut st);
        assert_eq!(st.frame, 5);
        let mut st = FrameState { frame: 3, ..Default::default() };
        advance(&base(416, 0.0), &mut st);
        assert_eq!(st.frame, 3, "no vortexian: the frame stays");
        let mut st = FrameState::default();
        advance(&base(417, 2.0), &mut st);
        assert_eq!(st.frame, 14);
        let mut st = FrameState::default();
        advance(&FrameInput { ai1: 12.0, ..base(417, 1.0) }, &mut st);
        assert_eq!(st.frame, 9 + 2);
    }
}
