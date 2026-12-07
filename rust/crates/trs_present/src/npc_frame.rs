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
    /// `spriteDirection` of the fighter group (draw-only there). The caller seeds it from the NPC's `spriteDirection` when
    /// the slot gets the NPC; the other groups leave it alone.
    pub sprite_direction: i32,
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
    /// `TextureAssets.Npc[type].IsLoaded`. Vanilla returns before any frame change while the sheet is not loaded.
    pub texture_loaded: bool,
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

/// The armed zombies (NPC.cs 71793-71865 `case 430:` ... `case 591:`): the fighter's walk frames, after a swing check on
/// `ai[2]`. Their facing comes from the snapshot (`frame_sim` owns it), the frame part is draw-only.
const ZOMBIE_GROUP: [i32; 8] = [430, 431, 432, 433, 434, 435, 436, 591];

/// The flyer group of vanilla's `case 2:` whose frame part this step ports.
const FLYER_GROUP: [i32; 9] = [2, 169, 190, 191, 192, 193, 194, 317, 318];

/// Faeling (677), its own `case 677:` (NPC.cs 73655-73666): the 4x5 sheet's cell row `frame.Y` (0..4, not pixels) and the
/// `spriteDirection` from `direction`. Draw-only (no AI reads its frame; see the plan's 7c part 3 status).
const FAELING_GROUP: [i32; 1] = [677];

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
    if FAELING_GROUP.contains(&input.npc_type) {
        if input.texture_loaded {
            faeling_group(input, state);
        }
        return true;
    }
    false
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(npc_type: i32, ai_action: i32, vx: f32, vy: f32) -> FrameInput {
        FrameInput { npc_type, ai_action, velocity: [vx, vy], direction: 1, ai2: 0.0, texture_loaded: true }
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
        let mut st = FrameState { frame: 1, frame_counter: 3.0, sprite_direction: 1 };
        assert!(!advance(&input(9999, 0, 1.0, 0.0), &mut st));
        assert_eq!(st, FrameState { frame: 1, frame_counter: 3.0, sprite_direction: 1 });
        let unloaded = FrameInput { texture_loaded: false, ..input(2, 0, 0.0, 0.0) };
        assert!(advance(&unloaded, &mut st));
        assert_eq!(st, FrameState { frame: 1, frame_counter: 3.0, sprite_direction: 1 });
    }

    fn fighter(vx: f32, vy: f32, direction: i32) -> FrameInput {
        FrameInput { npc_type: 3, ai_action: 0, velocity: [vx, vy], direction, ai2: 0.0, texture_loaded: true }
    }

    #[test]
    fn fighter_walks_through_the_cycle_and_is_airborne_on_frame_two() {
        // 1.5 per tick, moving with its direction: 0 until 8 units, 1 until 16, 2 until 24, 1 until 32, then reset.
        let mut st = FrameState { frame: 0, frame_counter: 0.0, sprite_direction: 1 };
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
                advance(&FrameInput { npc_type: 677, ai_action: 0, velocity: [0.0, 0.0], direction: 1, ai2: 0.0, texture_loaded: true }, &mut st);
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
        let mut st = FrameState { frame: 1, frame_counter: 3.0, sprite_direction: 1 };
        let swing = |ai2: f32| FrameInput { npc_type: 430, ai_action: 0, velocity: [1.5, 0.0], direction: 1, ai2, texture_loaded: true };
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
        let mut st = FrameState { frame: 0, frame_counter: 0.0, sprite_direction: 1 };
        advance(&fighter(0.0, 0.0, -1), &mut st);
        assert_eq!(st.sprite_direction, -1);
        advance(&fighter(0.0, 1.0, 1), &mut st); // airborne: unchanged
        assert_eq!(st.sprite_direction, -1);
        advance(&fighter(0.0, 0.0, 0), &mut st); // direction 0: unchanged
        assert_eq!(st.sprite_direction, -1);
        advance(&fighter(0.0, 0.0, 0), &mut st);
        assert_eq!(st.frame, 0);
    }
}
