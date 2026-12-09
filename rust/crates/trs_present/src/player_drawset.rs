//! Plan 69 (7e1): the player draw info, `PlayerDrawSet` (vanilla's `DataStructures/PlayerDrawSet.cs`, 2,282 lines).
//!
//! 7e1 holds the fields the layer conditions read (`PlayerLayers` evaluates them): the weapon draw order, the wears-robe
//! and body ids, the mount's head flag, the front accessory flag, and `ShouldNotDraw`.
//!
//! Part 1 (this file, `boring_setup_front`): the front section of `BoringSetup` (the copies, position with the mount
//! offsets, weapon draw order, missing hand and arm, hair settings, packed dyes), checked against the probe's
//! `[draw-set]` lines by `examples/player_drawset_check.rs` (46 fields x 271 states, all equal). NOT ported yet
//! (part 2): the composite data (`usesComposite*`, `hidesTopSkin`/`hidesBottomSkin`, `drawFrontAccInNeckAccLayer`,
//! `mountHandlesHeadDraw`), the colours (lighting, dyes, `GetImmuneAlpha`, glow masks), `ItemLocation`, the sitting and
//! sleeping offsets, and the `DrawPlayer_TransformDrawData` / `ScaleDrawData` functions.

use crate::player_composite::{create_composite_data, CompositeArm, CompositeData, CompositeInput};

/// `Terraria.DataStructures.WeaponDrawOrder`, in vanilla's order (the enum value is the index).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeaponDrawOrder {
    #[default]
    BehindBackArm,
    BehindFrontArm,
    OverFrontArm,
}

/// The per-frame draw info of one player. Field names follow vanilla's `PlayerDrawSet`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerDrawSet {
    /// `drawInfo.weaponDrawOrder`.
    pub weapon_draw_order: WeaponDrawOrder,
    /// `drawInfo.drawPlayer.body` (the body armour id; the conditions compare it with 166).
    pub draw_player_body: i32,
    /// `drawInfo.drawPlayer.wearsRobe`.
    pub wears_robe: bool,
    /// `drawInfo.mountHandlesHeadDraw`.
    pub mount_handles_head_draw: bool,
    /// `drawInfo.drawFrontAccInNeckAccLayer`.
    pub draw_front_acc_in_neck_acc_layer: bool,
    /// `drawPlayer.ShouldNotDraw` (the head list's outer condition).
    pub should_not_draw: bool,
}

/// The player state `BoringSetup` reads for the front section (7e1 part 1). Every value is an explicit input: the probe
/// prints it on the `[draw-input]` line (csharp/spike/headless/DrawRecordProbe.cs), and `examples/player_drawset_check.rs`
/// parses it. Values that come from other subsystems (the mount and stool heights, the held item's fields) are inputs too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerDrawInput {
    /// `drawPosition` argument of `BoringSetup` (the probe passes 400,300).
    pub draw_position: [f32; 2],
    /// `rotation` and `shadowOpacity` arguments of `BoringSetup`.
    pub rotation: f32,
    pub shadow: f32,
    /// `drawPlayer.direction` and `drawPlayer.gravDir` (`Player.Directions` is `(direction, gravDir)`).
    pub direction: i32,
    pub grav_dir: f32,
    pub wears_robe: bool,
    pub skin_variant: i32,
    pub hair: i32,
    pub hair_dye: i32,
    pub skin_dye_packed: i32,
    pub head: i32,
    pub body: i32,
    pub legs: i32,
    pub handon: i32,
    pub handoff: i32,
    pub face: i32,
    pub face_head: i32,
    /// `drawPlayer.mount.Active`, `drawPlayer.mount.Type`, and the `HeightOffsetVisual` and `MountXOffset` getters.
    pub mount_active: bool,
    pub mount_type: i32,
    pub mount_player_offset: f32,
    pub mount_x_offset: f32,
    /// `drawPlayer.sitting.isSitting`, `sitting.sittingIndex`, `sleeping.isSleeping`.
    pub is_sitting: bool,
    pub sitting_index: i32,
    pub is_sleeping: bool,
    /// `lastVisualizedSelectedItem` (the held item) and the player's use fields.
    pub held_type: i32,
    pub held_use_style: i32,
    pub held_hold_style: i32,
    pub held_fishing_pole: i32,
    pub item_animation: i32,
    pub item_animation_max: i32,
    /// `GolfHelper.IsPlayerHoldingClub(player)`.
    pub holding_club: bool,
    /// `drawPlayer.cHead` ... `cCoat`: the visible armour ids the copies in `BoringSetup` take.
    pub copied: CopiedIds,
    /// `drawPlayer.Male`, the plain `front` and `coat` ids, and the body frame (`bodyFrame` x, y, width, height).
    pub male: bool,
    pub front: i32,
    pub coat: i32,
    pub body_frame: [i32; 4],
    /// `drawPlayer.compositeFrontArm` and `compositeBackArm` (enabled, stretch, rotation).
    pub front_arm: CompositeArm,
    pub back_arm: CompositeArm,
}

/// The `c*` visual ids `BoringSetup` copies from the player (vanilla's `drawPlayer.cX`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CopiedIds {
    pub head: i32,
    pub body: i32,
    pub legs: i32,
    pub hand_on: i32,
    pub hand_off: i32,
    pub back: i32,
    pub front: i32,
    pub shoe: i32,
    pub waist: i32,
    pub shield: i32,
    pub neck: i32,
    pub face: i32,
    pub balloon: i32,
    pub wings: i32,
    pub carpet: i32,
    pub backpack: i32,
    pub tail: i32,
    pub beard: i32,
    pub coat: i32,
    pub face_head: i32,
    pub face_flower: i32,
    pub face_mask: i32,
    pub balloon_front: i32,
    pub lein_shampoo: i32,
}

/// The front section of `PlayerDrawSet.BoringSetup` (vanilla `DataStructures/PlayerDrawSet.cs` 266-400, and the mount
/// adjustments 1825-1915 for the mounts the sweep covers). Fields the probe prints and this function computes. Layers
/// and colour fields are not in this struct yet (7e1 part 2).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrontDraw {
    pub position: [f32; 2],
    pub rotation: f32,
    pub shadow: f32,
    pub skin_var: i32,
    pub weapon_draw_order: WeaponDrawOrder,
    pub missing_hand: bool,
    pub missing_arm: bool,
    pub armor_adjust: i32,
    pub torso_offset: f32,
    pub full_hair: bool,
    pub hat_hair: bool,
    pub hide_hair: bool,
    pub back_hair_draw: bool,
    pub draws_back_hair_without_headgear: bool,
    pub hair_dye_packed: i32,
    pub skin_dye_packed: i32,
    pub is_sitting: bool,
    pub sitting_index: i32,
    pub is_sleeping: bool,
    pub seat_y: f32,
    pub mount_offset: f32,
    pub copied: CopiedIds,
    pub held_type: i32,
    /// The composite data and the body flags (`player_composite`, PlayerDrawSet.cs 1795-2300).
    pub composite: CompositeData,
}

/// A state the front section does not port yet (sitting, sleeping, and the mounts that force a sitting pose). Returned
/// as an error instead of a guessed value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unported(pub &'static str);

/// `ShaderConfiguration.HairShader` (`PlayerDrawHelper.PackShader`: local index + type * 1000).
const HAIR_SHADER_BASE: i32 = 1 * 1000;

/// The body ids that set `missingHand` in `BoringSetup` (the literal list of vanilla 366-368).
const MISSING_HAND_BODIES: [i32; 73] = [
    77, 103, 41, 100, 10, 11, 12, 13, 14, 43, 15, 16, 20, 39, 50, 38, 40, 57, 44, 52, 53, 68, 81, 85, 88, 98, 86, 87, 99,
    165, 166, 167, 171, 45, 168, 169, 42, 180, 181, 183, 186, 187, 188, 64, 189, 191, 192, 198, 199, 202, 203, 58, 59, 60,
    61, 62, 63, 36, 104, 184, 74, 78, 185, 196, 197, 182, 87, 76, 209, 168, 210, 211, 213,
];

/// `GetHairSettings` (vanilla `Player.cs` 16902): the head ids, grouped by the flag they set.
fn hair_settings(head: i32) -> (bool, bool, bool) {
    // (fullHair, hatHair, drawsBackHairWithoutHeadgear)
    let full: &[i32] = &[
        10, 12, 28, 42, 62, 97, 106, 113, 116, 119, 133, 138, 139, 163, 178, 181, 191, 198, 217, 218, 220, 222, 224, 225,
        228, 229, 230, 232, 235, 238, 242, 243, 244, 245, 272, 273, 274, 277, 284, 290,
    ];
    let hat: &[i32] = &[
        13, 14, 15, 16, 18, 21, 24, 25, 26, 29, 40, 44, 51, 56, 59, 60, 63, 64, 65, 67, 68, 69, 81, 92, 94, 95, 100, 114,
        121, 126, 130, 136, 140, 143, 145, 158, 159, 161, 182, 184, 190, 195, 215, 216, 219, 223, 226, 227, 231, 233, 234,
        262, 263, 264, 265, 267, 275, 279, 280, 281, 286, 289, 292,
    ];
    let back_without_headgear = head == 0 || head == 259;
    (full.contains(&head), hat.contains(&head), back_without_headgear)
}

/// The weapon draw order as vanilla's enum value (`WeaponDrawOrder`: 0 BehindBackArm, 1 BehindFrontArm, 2 OverFrontArm).
pub fn weapon_draw_order_value(o: WeaponDrawOrder) -> i32 {
    match o {
        WeaponDrawOrder::BehindBackArm => 0,
        WeaponDrawOrder::BehindFrontArm => 1,
        WeaponDrawOrder::OverFrontArm => 2,
    }
}

/// `PlayerDrawSet.BoringSetup`, the front section, as a pure function of the input. Mirrors the C# statement order: the
/// copies, the sitting and sleeping checks, the position (MountXOffset, the mount adjustment, then `Position.Y -=
/// mountOffSet`), the weapon draw order, the body id tables, the hair settings and the packed dyes.
pub fn boring_setup_front(i: &PlayerDrawInput) -> Result<FrontDraw, Unported> {
    // Sitting and sleeping need the seat and bed offset tables (PlayerSittingHelper, PlayerSleepingHelper): not ported.
    if i.is_sitting {
        return Err(Unported("sitting offsets (PlayerSittingHelper) not ported"));
    }
    if i.is_sleeping {
        return Err(Unported("sleeping offsets (PlayerSleepingHelper) not ported"));
    }
    // The mounts that force the sitting pose (BoringSetup, the three `isSitting = true` lines).
    if i.mount_active && matches!(i.mount_type, 17 | 23 | 45) {
        return Err(Unported("sitting mounts (17, 23, 45) not ported"));
    }
    // The face table PreventHairDraw (ArmorIDs.Face) is not ported; a face id above 0 needs it.
    if i.face > 0 {
        return Err(Unported("ArmorIDs.Face.Sets.PreventHairDraw not ported"));
    }

    let dir = i.direction as f32;
    let grav = i.grav_dir;

    // Copies (vanilla 275-307). cLegs takes cBody when the player wears a robe.
    let mut copied = CopiedIds {
        head: i.copied.head,
        body: i.copied.body,
        legs: i.copied.legs,
        hand_on: i.copied.hand_on,
        hand_off: i.copied.hand_off,
        back: i.copied.back,
        front: i.copied.front,
        shoe: i.copied.shoe,
        waist: i.copied.waist,
        shield: i.copied.shield,
        neck: i.copied.neck,
        face: i.copied.face,
        balloon: i.copied.balloon,
        wings: i.copied.wings,
        carpet: i.copied.carpet,
        backpack: i.copied.backpack,
        tail: i.copied.tail,
        beard: i.copied.beard,
        coat: i.copied.coat,
        face_head: i.copied.face_head,
        face_flower: i.copied.face_flower,
        face_mask: i.copied.face_mask,
        balloon_front: i.copied.balloon_front,
        lein_shampoo: i.copied.lein_shampoo,
    };
    if i.wears_robe {
        copied.legs = copied.body;
    }

    // Position (vanilla 330-352, 386-399): MountXOffset along x, then the mount adjustment, then the mount height.
    let mut pos_x = i.draw_position[0];
    let mut pos_y = i.draw_position[1];
    pos_x += i.mount_x_offset * dir;
    pos_y += 0f32;

    // Weapon draw order (vanilla 358-366): the default, the golden club and held item 4952.
    let mut weapon = WeaponDrawOrder::BehindFrontArm;
    if i.held_type == 4952 {
        weapon = WeaponDrawOrder::BehindBackArm;
    }
    if i.holding_club && i.item_animation > i.item_animation_max {
        weapon = WeaponDrawOrder::OverFrontArm;
    }

    // Mount adjustments (vanilla 1825-1915): only the position and the weapon draw order are ported. The item location
    // the wolf and velociraptor adjust is not printed and is not ported (7e1 part 2).
    if i.mount_active {
        match i.mount_type {
            52 => {
                // AdjustmentsForWolfMount
                weapon = WeaponDrawOrder::BehindBackArm;
                pos_x += -10f32 * dir;
                pos_y += 0f32 * grav;
            }
            54 => {
                // AdjustmentsForVelociraptorMount
                weapon = WeaponDrawOrder::BehindFrontArm;
                if i.held_use_style == 8 && i.item_animation > 0 {
                    weapon = WeaponDrawOrder::OverFrontArm;
                }
                pos_x += -14f32 * dir;
                pos_y += 0f32 * grav;
            }
            55 | 56 | 61 => {
                // AdjustmentsForRatMount, AdjustmentsForBatMount, AdjustmentsForPixieMount
                weapon = WeaponDrawOrder::BehindBackArm;
            }
            _ => {}
        }
    }

    // Mount height: `mountOffSet = drawPlayer.HeightOffsetVisual; Position.Y -= mountOffSet;` (after the mount adjustments).
    let mount_offset = i.mount_player_offset;
    pos_y -= mount_offset;

    // Missing hand and arm (vanilla 369-385).
    let missing_hand = MISSING_HAND_BODIES.contains(&i.body);
    let missing_arm = i.body != 83;

    // Composite data and the body flags beside it (vanilla 1795-2038; PlayerDrawSet.cs CreateCompositeData).
    let composite = create_composite_data(&CompositeInput {
        body: i.body,
        legs: i.legs,
        head: i.head,
        front: i.front,
        coat: i.coat,
        handon: i.handon,
        handoff: i.handoff,
        male: i.male,
        direction: i.direction,
        grav_dir: i.grav_dir,
        body_frame: i.body_frame,
        front_arm: i.front_arm,
        back_arm: i.back_arm,
        mount_active: i.mount_active,
        mount_type: i.mount_type,
    })
    .map_err(Unported)?;

    // Hair settings (Player.GetHairSettings) and the packed dyes (vanilla 386-392).
    let (full_hair, hat_hair, drawsback) = hair_settings(i.head);
    let mut hide_hair = false;
    if i.face_head > -1 && i.head != 0 {
        hide_hair = true;
    }
    let num = i.hair;
    let back_hair_draw = (num > 50 && (num < 56 || num > 63) && (num < 74 || num > 77) && (num < 88 || num > 89)
        && num != 94 && num != 100 && num != 104 && num != 112 && num < 116)
        || matches!(num, 133 | 134 | 146 | 162 | 6);
    let mut hair_dye_packed = i.hair_dye + HAIR_SHADER_BASE;
    if i.head == 0 && i.hair_dye == 0 {
        hair_dye_packed = 1 + HAIR_SHADER_BASE;
    }

    Ok(FrontDraw {
        position: [pos_x, pos_y],
        rotation: i.rotation,
        shadow: i.shadow,
        skin_var: i.skin_variant,
        weapon_draw_order: weapon,
        missing_hand,
        missing_arm,
        armor_adjust: 0,
        torso_offset: 0f32,
        full_hair,
        hat_hair,
        hide_hair,
        back_hair_draw,
        draws_back_hair_without_headgear: drawsback,
        hair_dye_packed,
        skin_dye_packed: i.skin_dye_packed,
        is_sitting: false,
        sitting_index: -1,
        is_sleeping: false,
        seat_y: 0f32,
        mount_offset,
        copied,
        held_type: i.held_type,
        composite,
    })
}
