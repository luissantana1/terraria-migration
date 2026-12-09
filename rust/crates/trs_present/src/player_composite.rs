//! Plan 69 (7e1 part 2): the composite data of `PlayerDrawSet` (vanilla `DataStructures/PlayerDrawSet.cs`
//! `CreateCompositeData` 1916-2038, `CreateCompositeData_DetermineShoulderOffsets` 2040-2170, `CreateCompositeFrameRect`,
//! `UpdateCompositeArm` 2280-2300), and the flags `BoringSetup` sets next to it (hidesTopSkin, hidesBottomSkin,
//! drawFrontAccInNeckAccLayer, mountHandlesHeadDraw; PlayerDrawSet.cs 1795-1822).
//!
//! Ported literally: the same statement order, the same float operations (`Vector2` products are componentwise f32), and
//! the same integer division of the body frame (`bodyFrame.Y / bodyFrame.Height`). The framing sets come from
//! `armor_framing` (generated from the pristine `ArmorIDs.cs` by `tools/gen-armor-framing-sets.py`).

use crate::armor_framing as af;

/// `Player.CompositeArmData` (vanilla `Player.cs` 214): `enabled`, the stretch (`CompositeArmStretchAmount`: 0 Full,
/// 1 None, 2 Quarter, 3 ThreeQuarters, the enum's declaration order) and the rotation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CompositeArm {
    pub enabled: bool,
    pub stretch: i32,
    pub rotation: f32,
}

/// The body frame (`Rectangle`): x, y, width, height.
pub type RectI = [i32; 4];

/// The inputs the composite code reads from the player and its draw info.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompositeInput {
    pub body: i32,
    pub legs: i32,
    pub head: i32,
    pub front: i32,
    pub coat: i32,
    pub handon: i32,
    pub handoff: i32,
    pub male: bool,
    pub direction: i32,
    pub grav_dir: f32,
    pub body_frame: RectI,
    pub front_arm: CompositeArm,
    pub back_arm: CompositeArm,
    pub mount_active: bool,
    pub mount_type: i32,
}

/// What `CreateCompositeData` and the flags of `BoringSetup` set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompositeData {
    pub uses_composite_torso: bool,
    pub uses_composite_front_hand_acc: bool,
    pub uses_composite_back_hand_acc: bool,
    pub comp_shoulder_over_front_arm: bool,
    pub hide_composite_shoulders: bool,
    pub front_shoulder_offset: [f32; 2],
    pub back_shoulder_offset: [f32; 2],
    pub composite_front_arm_rotation: f32,
    pub composite_back_arm_rotation: f32,
    pub comp_back_shoulder_frame: RectI,
    pub comp_front_shoulder_frame: RectI,
    pub comp_back_arm_frame: RectI,
    pub comp_front_arm_frame: RectI,
    pub comp_torso_frame: RectI,
    pub hides_top_skin: bool,
    pub hides_bottom_skin: bool,
    pub draw_front_acc_in_neck_acc_layer: bool,
    pub mount_handles_head_draw: bool,
}

/// `Point`: x, y.
type Pt = [i32; 2];

/// `CreateCompositeFrameRect`: `new Rectangle(pt.X * 40, pt.Y * 56, 40, 56)`.
pub fn create_composite_frame_rect(pt: Pt) -> RectI {
    [pt[0] * 40, pt[1] * 56, 40, 56]
}

/// `UpdateCompositeArm`: when the arm is enabled, takes its rotation and picks the frame cell by its stretch; otherwise
/// the rotation is 0 and the frame index is kept.
fn update_composite_arm(data: CompositeArm, rotation: &mut f32, frame_index: &mut Pt, target_x: i32) {
    if data.enabled {
        *rotation = data.rotation;
        match data.stretch {
            0 => {
                frame_index[0] = target_x;
                frame_index[1] = 0;
            }
            3 => {
                frame_index[0] = target_x;
                frame_index[1] = 1;
            }
            2 => {
                frame_index[0] = target_x;
                frame_index[1] = 2;
            }
            1 => {
                frame_index[0] = target_x;
                frame_index[1] = 3;
            }
            _ => {}
        }
    } else {
        *rotation = 0f32;
    }
}

/// `CreateCompositeData_DetermineShoulderOffsets(armor, targetFrameNumber)`: adds the front shoulder's x offset for the
/// armour sets that move it (the literal table of vanilla 2040-2170).
fn determine_shoulder_offsets(armor: i32, target: i32, front: &mut [f32; 2]) {
    let num = match armor {
        55 => 1,
        71 => 2,
        204 => 3,
        183 => 4,
        201 => 5,
        101 => 6,
        207 => 7,
        _ => 0,
    };
    match num {
        1 | 2 => match target {
            6 => front[0] = -2f32,
            7..=10 => front[0] = -4f32,
            11..=14 => front[0] = -2f32,
            18 | 19 => front[0] = -2f32,
            15..=17 => {}
            _ => {}
        },
        3 => match target {
            7..=9 => front[0] = -2f32,
            15..=17 => front[0] = 2f32,
            _ => {}
        },
        4 => match target {
            6 => front[0] = -2f32,
            7..=10 => front[0] = -4f32,
            11..=13 => front[0] = -2f32,
            15 | 16 => front[0] = 2f32,
            18 | 19 => front[0] = -2f32,
            14 | 17 => {}
            _ => {}
        },
        5 => match target {
            7..=10 => front[0] = -2f32,
            15 | 16 => front[0] = 2f32,
            _ => {}
        },
        6 => match target {
            7..=10 => front[0] = -2f32,
            14..=17 => front[0] = 2f32,
            _ => {}
        },
        7 => match target {
            6..=10 => front[0] = -2f32,
            11..=14 => front[0] = -2f32,
            18 | 19 => front[0] = -2f32,
            15..=17 => {}
            _ => {}
        },
        _ => {}
    }
}

/// `PlayerDrawSet.CreateCompositeData` (vanilla 1916-2038) with the flags of `BoringSetup` (1795-1816) that it sits
/// beside. Returns `Err` only where vanilla would divide by a zero body frame height (an exception there).
pub fn create_composite_data(i: &CompositeInput) -> Result<CompositeData, &'static str> {
    let mut d = CompositeData::default();
    // Flags of BoringSetup (1795-1816). They read the body, legs, front and mount; the neck-layer test reads the frame.
    d.hides_top_skin = i.body == 82 || i.body == 83 || i.body == 93 || i.body == 21 || i.body == 22;
    d.hides_bottom_skin = i.body == 93 || i.legs == 20 || i.legs == 21 || i.legs == 216 || i.legs == 214 || i.legs == 215;
    d.draw_front_acc_in_neck_acc_layer = false;
    if i.front > 0 && i.front < af::FRONT_COUNT {
        if af::contains(af::FRONT_DRAWS_IN_NECK_LAYER_REGARDLESS_OF_PLAYER_FRAME, i.front) {
            d.draw_front_acc_in_neck_acc_layer = true;
        } else {
            let h = i.body_frame[3];
            if h == 0 {
                return Err("bodyFrame.Height is 0 (vanilla's integer division throws)");
            }
            if i.body_frame[1] / h == 5 && af::contains(af::FRONT_DRAWS_IN_NECK_LAYER, i.front) {
                d.draw_front_acc_in_neck_acc_layer = true;
            }
        }
    }
    d.mount_handles_head_draw = i.mount_active && i.mount_type == 54;

    // CreateCompositeData (1916-1930).
    d.front_shoulder_offset = [0f32, 0f32];
    d.back_shoulder_offset = [0f32, 0f32];
    d.uses_composite_torso = i.body > 0 && i.body < af::BODY_COUNT && af::contains(af::BODY_USES_NEW_FRAMING_CODE, i.body);
    d.uses_composite_front_hand_acc =
        i.handon > 0 && i.handon < af::HANDON_COUNT && af::contains(af::HANDON_USES_NEW_FRAMING_CODE, i.handon);
    d.uses_composite_back_hand_acc =
        i.handoff > 0 && i.handoff < af::HANDOFF_COUNT && af::contains(af::HANDOFF_USES_NEW_FRAMING_CODE, i.handoff);
    if i.body < 1 {
        d.uses_composite_torso = true;
    }
    if !d.uses_composite_torso {
        return Ok(d);
    }

    let mut pt = [1, 1];
    let mut pt2 = [0, 1];
    let mut pt3: Pt = [0, 0];
    let mut frame_index: Pt = [0, 0];
    let mut frame_index2: Pt = [0, 0];
    let h = i.body_frame[3];
    if h == 0 {
        return Err("bodyFrame.Height is 0 (vanilla's integer division throws)");
    }
    let num = i.body_frame[1] / h;
    d.comp_shoulder_over_front_arm = true;
    d.hide_composite_shoulders = false;
    let mut flag = true;
    if i.body > 0 {
        flag = af::contains(af::BODY_SHOWS_SHOULDERS_WHILE_JUMPING, i.body);
    }
    if i.coat > 0 {
        d.hide_composite_shoulders = true;
    }
    if i.front > 0 && af::contains(af::FRONT_HIDES_COMPOSITE_SHOULDERS, i.front) {
        d.hide_composite_shoulders = true;
    }
    let mut flag2 = false;
    if i.handon > 0 {
        flag2 = af::contains(af::HANDON_USES_OLD_FRAMING_TEXTURES_FOR_WALKING, i.handon);
    }
    let mut flag3 = !flag2;
    match num {
        0 => {
            frame_index2[0] = 2;
            flag3 = true;
        }
        1 => {
            frame_index2[0] = 3;
            d.comp_shoulder_over_front_arm = false;
            flag3 = true;
        }
        2 => {
            frame_index2[0] = 4;
            d.comp_shoulder_over_front_arm = false;
            flag3 = true;
        }
        3 => {
            frame_index2[0] = 5;
            d.comp_shoulder_over_front_arm = true;
            flag3 = true;
        }
        4 => {
            frame_index2[0] = 6;
            d.comp_shoulder_over_front_arm = true;
            flag3 = true;
        }
        5 => {
            frame_index2[0] = 2;
            frame_index2[1] = 1;
            pt3[0] = 1;
            d.comp_shoulder_over_front_arm = false;
            flag3 = true;
            if !flag {
                d.hide_composite_shoulders = true;
            }
        }
        6 => {
            frame_index2[0] = 3;
            frame_index2[1] = 1;
        }
        7..=10 => {
            frame_index2[0] = 4;
            frame_index2[1] = 1;
        }
        11..=13 => {
            frame_index2[0] = 3;
            frame_index2[1] = 1;
        }
        14 => {
            frame_index2[0] = 5;
            frame_index2[1] = 1;
        }
        15 | 16 => {
            frame_index2[0] = 6;
            frame_index2[1] = 1;
        }
        17 => {
            frame_index2[0] = 5;
            frame_index2[1] = 1;
        }
        18 | 19 => {
            frame_index2[0] = 3;
            frame_index2[1] = 1;
        }
        _ => {}
    }
    determine_shoulder_offsets(i.body, num, &mut d.front_shoulder_offset);
    // backShoulderOffset *= new Vector2(direction, gravDir); frontShoulderOffset *= ... (componentwise f32 products).
    let dir = i.direction as f32;
    let grav = i.grav_dir;
    d.back_shoulder_offset = [d.back_shoulder_offset[0] * dir, d.back_shoulder_offset[1] * grav];
    d.front_shoulder_offset = [d.front_shoulder_offset[0] * dir, d.front_shoulder_offset[1] * grav];
    if i.body > 0 && af::contains(af::BODY_SHOULDERS_ARE_ALWAYS_IN_THE_BACK, i.body) {
        d.comp_shoulder_over_front_arm = false;
    }
    d.uses_composite_front_hand_acc = flag3;
    frame_index[0] = frame_index2[0];
    frame_index[1] = frame_index2[1] + 2;
    let mut front_rot = 0f32;
    let mut back_rot = 0f32;
    update_composite_arm(i.front_arm, &mut front_rot, &mut frame_index2, 7);
    update_composite_arm(i.back_arm, &mut back_rot, &mut frame_index, 8);
    d.composite_front_arm_rotation = front_rot;
    d.composite_back_arm_rotation = back_rot;
    if !i.male {
        pt[1] += 2;
        pt2[1] += 2;
        pt3[1] += 2;
    }
    d.comp_back_shoulder_frame = create_composite_frame_rect(pt);
    d.comp_front_shoulder_frame = create_composite_frame_rect(pt2);
    d.comp_back_arm_frame = create_composite_frame_rect(frame_index);
    d.comp_front_arm_frame = create_composite_frame_rect(frame_index2);
    d.comp_torso_frame = create_composite_frame_rect(pt3);
    Ok(d)
}

#[cfg(test)]
mod tests {
    //! Hand-computed from the vanilla source (PlayerDrawSet.cs 1916-2300): the table cases the probe's fresh players do
    //! not reach (their body frame is row 0 and their arms are off), plus the flags of BoringSetup.
    use super::*;

    fn base() -> CompositeInput {
        CompositeInput {
            body: 0,
            legs: 0,
            head: 0,
            front: 0,
            coat: 0,
            handon: 0,
            handoff: 0,
            male: true,
            direction: 1,
            grav_dir: 1.0,
            body_frame: [0, 0, 40, 56],
            front_arm: CompositeArm::default(),
            back_arm: CompositeArm::default(),
            mount_active: false,
            mount_type: 0,
        }
    }

    #[test]
    fn no_body_row0_male() {
        // body < 1: torso is composite. num 0: frameIndex2 = (2, 0); back arm frameIndex = (2, 2).
        let d = create_composite_data(&base()).unwrap();
        assert!(d.uses_composite_torso);
        assert!(d.uses_composite_front_hand_acc);
        assert!(d.comp_shoulder_over_front_arm);
        assert!(!d.hide_composite_shoulders);
        assert_eq!(d.comp_front_arm_frame, [80, 0, 40, 56]);
        assert_eq!(d.comp_back_arm_frame, [80, 112, 40, 56]);
        assert_eq!(d.comp_back_shoulder_frame, [40, 56, 40, 56]);
        assert_eq!(d.comp_front_shoulder_frame, [0, 56, 40, 56]);
        assert_eq!(d.comp_torso_frame, [0, 0, 40, 56]);
        assert_eq!(d.composite_front_arm_rotation, 0.0);
    }

    #[test]
    fn female_shifts_the_shoulder_and_torso_rows_by_two() {
        let mut i = base();
        i.male = false;
        let d = create_composite_data(&i).unwrap();
        assert_eq!(d.comp_back_shoulder_frame, [40, 168, 40, 56]);
        assert_eq!(d.comp_front_shoulder_frame, [0, 168, 40, 56]);
        assert_eq!(d.comp_torso_frame, [0, 112, 40, 56]);
        // The arm frames are not shifted.
        assert_eq!(d.comp_front_arm_frame, [80, 0, 40, 56]);
    }

    #[test]
    fn enabled_front_arm_takes_rotation_and_stretch_row() {
        // num 3 (bodyFrame.Y 168): frameIndex2.X = 5, shoulder over the front arm. Front arm enabled, Quarter stretch
        // (row 2), rotation 0.5: frameIndex2 = (7, 2). The back arm is off: frameIndex = (5, 0 + 2) = (5, 2) (taken before the front arm's update), rotation 0.
        let mut i = base();
        i.body_frame = [0, 168, 40, 56];
        i.front_arm = CompositeArm { enabled: true, stretch: 2, rotation: 0.5 };
        let d = create_composite_data(&i).unwrap();
        assert!(d.comp_shoulder_over_front_arm);
        assert_eq!(d.comp_front_arm_frame, [280, 112, 40, 56]);
        assert_eq!(d.comp_back_arm_frame, [200, 112, 40, 56]);
        assert_eq!(d.composite_front_arm_rotation, 0.5);
        assert_eq!(d.composite_back_arm_rotation, 0.0);
    }

    #[test]
    fn back_arm_full_stretch_uses_row_zero_and_x_eight() {
        // num 0: frameIndex = (2, 2); the back arm enabled with Full stretch: (8, 0) -> rect (320, 0).
        let mut i = base();
        i.back_arm = CompositeArm { enabled: true, stretch: 0, rotation: -1.25 };
        let d = create_composite_data(&i).unwrap();
        assert_eq!(d.comp_back_arm_frame, [320, 0, 40, 56]);
        assert_eq!(d.composite_back_arm_rotation, -1.25);
    }

    #[test]
    fn shoulder_offset_table_and_direction_product() {
        // body 55 is armour set 1; num 7 (bodyFrame.Y 392) targets case 7..10 of set 1: frontShoulderOffset.X = -4.
        // frameIndex2 = (4, 1). Facing left (direction -1, gravDir 1): the offset is (-4 * -1, 0 * 1) = (4, 0).
        let mut i = base();
        i.body = 55;
        i.body_frame = [0, 392, 40, 56];
        i.direction = -1;
        let d = create_composite_data(&i).unwrap();
        assert_eq!(d.front_shoulder_offset, [4.0, 0.0]);
        assert_eq!(d.comp_front_arm_frame, [160, 56, 40, 56]);
        assert_eq!(d.comp_back_arm_frame, [160, 168, 40, 56]);
    }

    #[test]
    fn old_hand_framing_clears_front_hand_flag_on_case_six() {
        // handon 8 uses old framing for walking (flag2), so flag3 = false; num 6 does not set flag3 back to true.
        let mut i = base();
        i.body = 1;
        i.handon = 8;
        i.body_frame = [0, 336, 40, 56];
        let d = create_composite_data(&i).unwrap();
        assert!(d.uses_composite_torso);
        assert!(!d.uses_composite_front_hand_acc);
    }

    #[test]
    fn non_framed_body_skips_the_composite_frames() {
        // body 130 is not in UsesNewFramingCode (the list is 1-106 and 165-261) and is not 0: no composite torso, the frames stay zero.
        let mut i = base();
        i.body = 130;
        let d = create_composite_data(&i).unwrap();
        assert!(!d.uses_composite_torso);
        assert_eq!(d.comp_torso_frame, [0, 0, 0, 0]);
        assert_eq!(d.comp_front_arm_frame, [0, 0, 0, 0]);
    }

    #[test]
    fn body_flags_and_neck_layer() {
        let mut i = base();
        i.body = 82;
        assert!(create_composite_data(&i).unwrap().hides_top_skin);
        i.body = 1;
        i.legs = 214;
        let d = create_composite_data(&i).unwrap();
        assert!(d.hides_bottom_skin);
        assert!(!d.hides_top_skin);
        // Front 13 draws in the neck layer whatever the frame.
        let mut f = base();
        f.front = 13;
        assert!(create_composite_data(&f).unwrap().draw_front_acc_in_neck_acc_layer);
        // Front 6 draws in the neck layer on frame row 5 only.
        let mut g = base();
        g.front = 6;
        g.body_frame = [0, 280, 40, 56];
        assert!(create_composite_data(&g).unwrap().draw_front_acc_in_neck_acc_layer);
        g.body_frame = [0, 0, 40, 56];
        assert!(!create_composite_data(&g).unwrap().draw_front_acc_in_neck_acc_layer);
        // A zero body frame height is vanilla's division by zero: an error, not a guess.
        g.body_frame = [0, 0, 40, 0];
        assert!(create_composite_data(&g).is_err());
    }

    #[test]
    fn mount_54_handles_the_head_draw() {
        let mut i = base();
        i.mount_active = true;
        i.mount_type = 54;
        assert!(create_composite_data(&i).unwrap().mount_handles_head_draw);
        i.mount_type = 52;
        assert!(!create_composite_data(&i).unwrap().mount_handles_head_draw);
    }

    #[test]
    fn frame_rect_is_cell_times_size() {
        assert_eq!(create_composite_frame_rect([3, 2]), [120, 112, 40, 56]);
    }
}
