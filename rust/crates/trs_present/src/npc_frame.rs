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
//! for the walk group's type 1), so the snapshot must carry it: that is a snapshot layout change (version 3, the C# host
//! packs it) and is not made yet, see the plan's 7c part 3 status. Until then the caller passes `ai_action` from its own
//! record and the check marks the gap.

use crate::npc_frame_count::frame_count;

/// The presentation state of one NPC slot for one type: vanilla's `frame.Y` (index) and `frameCounter`. Reset when the
/// slot gets a new NPC (spawn, or a different type in the slot).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameState {
    pub frame: i32,
    pub frame_counter: f64,
}

/// What the frame selection reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameInput {
    pub npc_type: i32,
    /// `aiAction` (0 normal, 1 for the slime jump in AI_001_Slimes).
    pub ai_action: i32,
    pub velocity: [f32; 2],
    /// `TextureAssets.Npc[type].IsLoaded`. Vanilla returns before any frame change while the sheet is not loaded.
    pub texture_loaded: bool,
}

/// The walk group of vanilla's `case 1:` (types that take the walk frames of `num2`).
const WALK_GROUP: [i32; 21] = [
    1, 16, 59, 71, 81, 138, 147, 183, 184, 204, 225, 333, 334, 335, 336, 535, 537, 658, 659, 667, 676,
];

/// The flyer group of vanilla's `case 2:` whose frame part this step ports.
const FLYER_GROUP: [i32; 9] = [2, 169, 190, 191, 192, 193, 194, 317, 318];

/// The frame index for `num2` (NPC.cs 67560-67574): the walk cycle's motion state.
fn motion_state(input: &FrameInput) -> i32 {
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
/// left as it is; the caller falls back to the existing draw path for it).
pub fn advance(input: &FrameInput, state: &mut FrameState) -> bool {
    if WALK_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            walk_group(input, state);
        }
        return true;
    }
    if FLYER_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            flyer_group(input, state);
        }
        return true;
    }
    false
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(npc_type: i32, ai_action: i32, vx: f32, vy: f32) -> FrameInput {
        FrameInput { npc_type, ai_action, velocity: [vx, vy], texture_loaded: true }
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
        let mut st = FrameState { frame: 1, frame_counter: 3.0 };
        assert!(!advance(&input(9999, 0, 1.0, 0.0), &mut st));
        assert_eq!(st, FrameState { frame: 1, frame_counter: 3.0 });
        let unloaded = FrameInput { texture_loaded: false, ..input(2, 0, 0.0, 0.0) };
        assert!(advance(&unloaded, &mut st));
        assert_eq!(st, FrameState { frame: 1, frame_counter: 3.0 });
    }
}
