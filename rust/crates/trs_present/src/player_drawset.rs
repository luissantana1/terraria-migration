//! Plan 69 (7e1): the player draw info, `PlayerDrawSet` (vanilla's `DataStructures/PlayerDrawSet.cs`, 2,282 lines).
//!
//! 7e1 holds the fields the layer conditions read (`PlayerLayers` evaluates them): the weapon draw order, the wears-robe
//! and body ids, the mount's head flag, the front accessory flag, and `ShouldNotDraw`.
//!
//! `boring_setup_front` (part 1, 2a and 2b): the front section of `BoringSetup`, checked against the probe's `[draw-set]`,
//! `[draw-comp]` and `[draw-loc]` lines by `examples/player_drawset_check.rs`: the copies, the sitting and sleeping offsets
//! (`PlayerSittingHelper.GetSittingOffsetInfo`, `PlayerSleepingHelper.GetSleepingOffsetInfo`), the mounts (17, 23 and 45
//! force the sitting pose; 52 the wolf, 54 the velociraptor, 55 the rat, 56 the bat and 61 the pixie adjust the position,
//! the item location and the flags that hide the player), the item location, the weapon draw order, the composite data
//! (`player_composite`), the hair settings and the packed dyes. The colours are in `player_colour`.
//!
//! Not in this module: the layers, `TransformDrawData` and `ScaleDrawData` (7e1 part 3), and the dust and gore branches
//! of BoringSetup (their flags are off in the probe; they are listed in plan 69).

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

/// The player state `BoringSetup` reads for the front section. Every value is an explicit input: the probe prints it on the
/// `[draw-input]` line (csharp/spike/headless/DrawRecordProbe.cs), and `examples/player_drawset_check.rs` parses it. Values
/// that come from other subsystems (the mount and stool heights, the held item's fields) are inputs too.
/// The bladed glove's inputs (plan 69 7e5-s6c, snapshot v25): `frozen`, `pulley`, `wet`, `itemRotation`, the held item's
/// `noUseGraphic`, `noWet`, `Item.claw`, `GetAdjustedItemScale`, `alpha`, and `itemColor` (the lit colour, a snapshot value).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GloveInput {
    pub frozen: bool,
    pub pulley: bool,
    pub wet: bool,
    pub item_rotation: f32,
    pub held_no_use_graphic: bool,
    pub held_no_wet: bool,
    pub held_claw: bool,
    pub held_scale: f32,
    pub held_alpha: i32,
    pub item_color: [u8; 4],
    /// Plan 69 7e6-a (snapshot v26), the visual held item (`PlayerDrawSet.heldItem`) for `DrawPlayer_27_HeldItem`:
    /// The draw type after the biome torch swap (`useStyle` and `holdStyle` are `PlayerDrawInput::held_use_style`/`held_hold_style`), `glowMask`, `color`, `shoot`, the flags
    /// `flame` and `ranged`, the layer's player conditions (`blocked`, `can_hold`, `happy_torch`) and the stealth flags.
    pub draw_type: i32,
    pub glow_mask: i32,
    pub held_color: [u8; 4],
    pub shoot: i32,
    pub flame: bool,
    pub ranged: bool,
    pub blocked: bool,
    pub can_hold: bool,
    pub happy_torch: bool,
    pub shroomite_stealth: bool,
    pub set_vortex: bool,
    /// `Main.essScale`, `Main.DiscoR/G/B` and `Main.gFade` (client globals the layer reads through `GetItemLight` and `GetAlpha`).
    pub ess_scale: f32,
    pub disco: [i32; 3],
    pub g_fade: u8,
    /// `PlayerSnap::item_flame_pos` (the flame offsets of `itemFlamePos`).
    pub item_flame_pos: [[f32; 2]; 7],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerDrawInput {
    /// Version 27 (7e6-b): `carpetFrame`, `cPortableStool`, `portableStoolInfo.IsInUse`, `pulleyDir`, `pulleyFrame`, `webbed`, `shimmering`.
    /// Version 30 (7e7-s1): the overlay inputs of the layers in `player_overlay`.
    pub overlay: crate::player_overlay::PlayerOverlay,
    pub carpet_frame: i32,
    pub stool_dye: i32,
    pub stool_in_use: bool,
    pub pulley_dir: u8,
    pub pulley_frame: i32,
    pub webbed: bool,
    pub shimmering: bool,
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
    /// `cMount` (the velociraptor's eyelid shader, 7g3 g; the snapshot's `c_mount`).
    pub c_mount: i32,
    /// `cMinecart` (Mount.currentShader on a cart, plan 69 7g3 g item 3).
    pub c_minecart: i32,
    pub head: i32,
    pub body: i32,
    pub legs: i32,
    pub handon: i32,
    pub handoff: i32,
    /// Version 24 (7e5-s6): the waist accessory id (`Player.waist`).
    pub waist: i32,
    /// Version 25 (7e5-s6c): the bladed glove's inputs.
    pub glove: GloveInput,
    pub face: i32,
    pub face_head: i32,
    /// `drawPlayer.mount.Active`, `drawPlayer.mount.Type`, and the `HeightOffsetVisual` and `MountXOffset` getters.
    pub mount_active: bool,
    pub mount_type: i32,
    pub mount_player_offset: f32,
    pub mount_x_offset: f32,
    /// `gfxOffY` and `mount.PlayerOffset` (the snapshot's `PlayerSnap`; `RotatedRelativePoint`, the meowcart trail 7e6-e).
    pub gfx_off_y: f32,
    pub mount_playeroffset: i32,
    /// `drawPlayer.sitting.isSitting`, `sitting.sittingIndex`, `sleeping.isSleeping`.
    pub is_sitting: bool,
    pub sitting_index: i32,
    pub is_sleeping: bool,
    /// `sitting.offsetForSeat` (the seat's offset), `sleeping.sleepingIndex` and `sleeping.visualOffsetOfBedBase`.
    pub offset_for_seat: [f32; 2],
    pub sleeping_index: i32,
    pub visual_bed_offset: [f32; 2],
    /// `lastVisualizedSelectedItem` (the held item) and the player's use fields.
    pub held_type: i32,
    pub held_use_style: i32,
    pub held_hold_style: i32,
    pub held_fishing_pole: i32,
    /// `HeldItem` (`inventory[selectedItem]`, not the last visualized item): the velociraptor's `ApplyItemPositionOffsetFromMount`
    /// reads these. `hold_is_yoyo` and `hold_is_kite` are `ItemID.Sets.Yoyo[type]` and `ItemID.Sets.IsAKite[type]` (type > 0).
    pub hold_type: i32,
    pub hold_use_style: i32,
    pub hold_hold_style: i32,
    pub hold_fishing_pole: i32,
    pub hold_is_yoyo: bool,
    pub hold_is_kite: bool,
    /// `heldProj` (`-1` when no projectile is held: `SelectedDrawnProjectile` is set when it is not -1).
    pub held_proj: i32,
    /// Version 31 (7e7-m): the held projectile's draw layer (`drawLayer`; -1 when none), read by `DrawPlayer_31_ProjectileOverArm`.
    pub held_proj_draw_layer: i32,
    /// Version 33 (7e8-s3): `leinforsHair`, read by the shampoo layer 07.
    pub leinfors_hair: bool,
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
    /// `drawPlayer.width` and `height` (a mount can change them; the lighting samples and the rotation origin read them).
    pub width: i32,
    pub height: i32,
    /// `drawPlayer.position` and `itemLocation`, and `drawPlayer.Center` (the velociraptor's item offset reads it).
    pub player_position: [f32; 2],
    pub item_location: [f32; 2],
    pub center: [f32; 2],
    /// The mount draw's state (plan 69, 7e6-c3): the mount's private draw fields, the drill and extra-frame data, the petting
    /// pose and the owner's identity. Carried by the snapshot (version 28 and 29).
    pub mount: crate::player_mount::MountState,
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
    /// `cFlameWaker` (the copied id after `cLeinShampoo`; the shoes 22 and 23 read it).
    pub flame_waker: i32,
}

/// The front section of `PlayerDrawSet.BoringSetup` (vanilla `DataStructures/PlayerDrawSet.cs` 266-430, the mount
/// adjustments 1825-1915, and the composite data beside them). Fields the probe prints and this function computes.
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
    /// `cMount` (7g3 g).
    pub c_mount: i32,
    /// `cMinecart` (Mount.currentShader on a cart, plan 69 7g3 g item 3).
    pub c_minecart: i32,
    pub is_sitting: bool,
    pub sitting_index: i32,
    pub is_sleeping: bool,
    pub seat_y: f32,
    pub mount_offset: f32,
    pub copied: CopiedIds,
    pub held_type: i32,
    /// `ItemLocation`, `rotationOrigin`, and the flags the mounts set (`hideEntirePlayer`,
    /// `hideEntirePlayerExceptHelmetsAndFaceAccessories`).
    pub item_location: [f32; 2],
    pub rotation_origin: [f32; 2],
    pub hide_entire_player: bool,
    pub hide_except_helmets: bool,
    /// The composite data and the body flags (`player_composite`, PlayerDrawSet.cs 1795-2300).
    pub composite: CompositeData,
}

/// A state the front section does not port (kept for the error type; the front section ports every path it reads).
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

/// The weapon draw order as vanilla's enum value (`WeaponDrawOrder`: 0 BehindBackArm, 1 BehindFrontArm, 2 OverFrontArm).
pub fn weapon_draw_order_value(o: WeaponDrawOrder) -> i32 {
    match o {
        WeaponDrawOrder::BehindBackArm => 0,
        WeaponDrawOrder::BehindFrontArm => 1,
        WeaponDrawOrder::OverFrontArm => 2,
    }
}

/// `PlayerSittingHelper.GetSittingOffsetInfo` (PlayerSittingHelper.cs 18-31): the seat's position offset and the seat
/// adjustment (`seatYOffset`). Both are zero unless the helper is sitting.
pub fn sitting_offset_info(is_sitting: bool, sitting_index: i32, offset_for_seat: [f32; 2], direction: i32, grav: f32) -> ([f32; 2], f32) {
    if !is_sitting {
        return ([0f32, 0f32], 0f32);
    }
    let si = sitting_index;
    // new Vector2(sittingIndex * player.direction * 8, (float)sittingIndex * player.gravDir * -4f)
    let mut pos = [(si * direction * 8) as f32, (si as f32) * grav * -4f32];
    let mut seat = -4f32;
    seat += (offset_for_seat[1] as i32) as f32;
    // posOffset += offsetForSeat * player.Directions (componentwise)
    pos[0] += offset_for_seat[0] * direction as f32;
    pos[1] += offset_for_seat[1] * grav;
    (pos, seat)
}

/// `PlayerSleepingHelper.GetSleepingOffsetInfo` (PlayerSleepingHelper.cs 33-40): the bed's offset, when sleeping.
pub fn sleeping_offset_info(is_sleeping: bool, bed: [f32; 2], sleeping_index: i32, direction: i32, grav: f32) -> [f32; 2] {
    if !is_sleeping {
        return [0f32, 0f32];
    }
    // visualOffsetOfBedBase * player.Directions + new Vector2(0f, (float)sleepingIndex * player.gravDir * -4f)
    [bed[0] * direction as f32, bed[1] * grav + ((sleeping_index as f32) * grav * -4f32)]
}

/// `Player.ApplyItemPositionOffsetFromMount` (Player.cs 52105-52262), for the velociraptor (mount 54): the item location
/// moves by the held item's offsets. Only the branches the probe's states reach are ported literally; the rotation branch
/// (held item 186 with `holdStyle == 2` while swinging) is ported as the source writes it and is not covered by the sweep.
pub fn apply_item_position_offset_from_mount(pos: [f32; 2], i: &PlayerDrawInput) -> [f32; 2] {
    if !i.mount_active {
        return pos;
    }
    let num = i.body_frame[1] / i.body_frame[3];
    let dirs = [i.direction as f32, i.grav_dir];
    let mut zero = [0f32, 0f32];
    let flag = i.item_animation > 0;
    let flag2 = !flag && i.hold_hold_style > 0;
    if !flag && !flag2 {
        return pos;
    }
    let flag3 = i.hold_use_style == 5;
    let flag4 = i.hold_use_style == 2;
    let flag5 = i.hold_use_style == 9;
    let flag6 = i.hold_fishing_pole != 0;
    let flag7 = i.hold_use_style == 14;
    let flag8 = i.hold_use_style == 8;
    let flag9 = i.hold_is_yoyo;
    let flag10 = i.hold_use_style == 11;
    let flag11 = i.hold_type == 3542;
    let flag12 = i.hold_is_kite;
    let flag13 = i.hold_hold_style == 1;
    let flag14 = i.hold_hold_style == 2;
    let flag15 = i.hold_hold_style == 5;
    // add(x, y) * Directions
    let add = |z: &mut [f32; 2], x: f32, y: f32| {
        z[0] += x * dirs[0];
        z[1] += y * dirs[1];
    };
    if flag4 {
        if flag {
            add(&mut zero, 7f32, -4f32);
        } else {
            add(&mut zero, 3f32, 2f32);
        }
    } else if flag6 {
        add(&mut zero, -2f32, 0f32);
    } else if flag5 {
        if flag {
            add(&mut zero, 14f32, -10f32);
        } else {
            add(&mut zero, 3f32, 2f32);
        }
    } else if flag10 {
        if flag {
            add(&mut zero, 4f32, 0f32);
        } else {
            add(&mut zero, 1f32, 0f32);
        }
    } else if flag8 {
        add(&mut zero, 6f32, 0f32);
    } else if flag7 {
        if flag {
            add(&mut zero, -6f32, 6f32);
        } else {
            add(&mut zero, -10f32, 10f32);
        }
    } else if flag12 {
        add(&mut zero, 4f32, -4f32);
    } else if flag15 {
        add(&mut zero, 6f32, 0f32);
    } else if flag13 && !flag {
        add(&mut zero, 1f32, 4f32);
    } else if flag14 {
        if flag && i.hold_type == 186 {
            // zero += new Vector2(-4f, 0f).RotatedBy((pos - Center).ToRotation(), Vector2.Zero)
            let dx = (pos[0] - i.center[0]) as f64;
            let dy = (pos[1] - i.center[1]) as f64;
            let rot = dy.atan2(dx) as f32;
            let cos = (rot as f64).cos() as f32;
            let sin = (rot as f64).sin() as f32;
            let (x, y) = (-4f32, 0f32);
            zero[0] += cos * x - sin * y;
            zero[1] += sin * x + cos * y;
        } else {
            add(&mut zero, 6f32, 0f32);
        }
    } else if flag9 {
        match num {
            2 => add(&mut zero, 10f32, -10f32),
            3 => add(&mut zero, 8f32, 0f32),
            4 => add(&mut zero, 2f32, 2f32),
            _ => {}
        }
    } else if flag11 {
        match num {
            2 => add(&mut zero, -10f32, 0f32),
            3 => add(&mut zero, 10f32, 0f32),
            4 => add(&mut zero, 10f32, 0f32),
            _ => {}
        }
    } else if flag3 {
        add(&mut zero, 4f32, 0f32);
    } else {
        match num {
            1 => add(&mut zero, 1f32, -1f32),
            2 => add(&mut zero, 4f32, 2f32),
            3 => add(&mut zero, 2f32, 0f32),
            _ => {}
        }
    }
    [pos[0] + zero[0], pos[1] + zero[1]]
}

/// `PlayerDrawSet.BoringSetup`, the front section, as a pure function of the input. Mirrors the C# statement order: the
/// sitting and sleeping offsets (318-357), the position (341-370), the weapon draw order, the item location (368), the
/// mount adjustments (1825-1915, the wolf, the velociraptor, and the flags of the rat, bat and pixie), the mount height
/// (`Position.Y -= mountOffSet`), the body id tables, the composite data, and the hair settings and the packed dyes.
pub fn boring_setup_front(i: &PlayerDrawInput) -> Result<FrontDraw, Unported> {
    let dir = i.direction as f32;
    let grav = i.grav_dir;
    let dirs = [dir, grav]; // Player.Directions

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
        flame_waker: i.copied.flame_waker,
    };
    if i.wears_robe {
        copied.legs = copied.body;
    }

    // Sitting (vanilla 318-341): the helper's offsets follow its own isSitting; the local copy then takes the mounts 17, 23
    // and 45, which force the sitting pose (their helper offsets are zero unless the helper sits).
    let (seat_offset, seat_y) = sitting_offset_info(i.is_sitting, i.sitting_index, i.offset_for_seat, i.direction, grav);
    let mut is_sitting = i.is_sitting;
    let mut sitting_index = 0;
    if is_sitting {
        sitting_index = i.sitting_index;
    }
    if i.mount_active && matches!(i.mount_type, 17 | 23 | 45) {
        is_sitting = true;
    }
    let is_sleeping = i.is_sleeping;

    // Position (vanilla 341-365): drawPosition, MountXOffset, the sitting offset (and torsoOffset), the sleeping offset.
    let mut pos = i.draw_position;
    pos[0] += i.mount_x_offset * dir;
    let mut torso_offset = 0f32;
    if is_sitting {
        torso_offset = seat_y;
        pos[0] += seat_offset[0];
        pos[1] += seat_offset[1];
    } else {
        sitting_index = -1;
    }
    // rotationOrigin: the probe passes Size / 2 (the argument), and a sleeping player takes Size / 2 again (vanilla 355).
    let size_half = [i.width as f32 / 2f32, i.height as f32 / 2f32];
    let mut rotation_origin = size_half;
    if is_sleeping {
        rotation_origin = size_half;
        let off2 = sleeping_offset_info(true, i.visual_bed_offset, i.sleeping_index, i.direction, grav);
        pos[0] += off2[0];
        pos[1] += off2[1];
    }

    // Weapon draw order (vanilla 358-366): the default, held item 4952, and the golf club while it swings.
    let mut weapon = WeaponDrawOrder::BehindFrontArm;
    if i.held_type == 4952 {
        weapon = WeaponDrawOrder::BehindBackArm;
    }
    if i.holding_club && i.item_animation > i.item_animation_max {
        weapon = WeaponDrawOrder::OverFrontArm;
    }

    // ItemLocation (vanilla 368): Position + (itemLocation - position).
    let mut item_location = [
        pos[0] + (i.item_location[0] - i.player_position[0]),
        pos[1] + (i.item_location[1] - i.player_position[1]),
    ];

    // Mount adjustments (vanilla 395-416, the methods 1825-1915). Each one moves Position by VisualPositionOffset.
    let mut hide_entire_player = false;
    let mut hide_except_helmets = false;
    if i.mount_active {
        match i.mount_type {
            52 => {
                // AdjustmentsForWolfMount (1825-1882).
                hide_entire_player = true;
                weapon = WeaponDrawOrder::BehindBackArm;
                let vector = [(10 + i.direction * 14) as f32, 12f32];
                let vector2 = [pos[0] + vector[0], pos[1] + vector[1]];
                let vis = [-10f32 * dirs[0], 0f32 * dirs[1]];
                pos[0] += vis[0];
                pos[1] += vis[1];
                let flag = i.held_use_style == 5 || i.held_proj != -1;
                let flag2 = i.held_use_style == 2;
                let flag3 = i.held_use_style == 9;
                let flag4 = i.item_animation > 0;
                let flag5 = i.held_fishing_pole != 0;
                let flag6 = i.held_use_style == 14;
                let flag7 = i.held_use_style == 8;
                let flag8 = i.held_hold_style == 1;
                let flag9 = i.held_hold_style == 2;
                let flag10 = i.held_hold_style == 5;
                let il = &mut item_location;
                if flag2 {
                    il[0] += (i.direction * 14) as f32;
                    il[1] += -4f32;
                } else if !flag5 {
                    if flag3 {
                        if flag4 {
                            il[0] += (i.direction * 18) as f32;
                            il[1] += -4f32;
                        } else {
                            il[0] += (i.direction * 14) as f32;
                            il[1] += -18f32;
                        }
                    } else if flag10 {
                        il[0] += (i.direction * 17) as f32;
                        il[1] += -8f32;
                    } else if flag8 && i.item_animation == 0 {
                        il[0] += (i.direction * 14) as f32;
                        il[1] += -6f32;
                    } else if flag9 && i.item_animation == 0 {
                        il[0] += (i.direction * 17) as f32;
                        il[1] += 4f32;
                    } else if flag7 {
                        il[0] = vector2[0] + (i.direction * 12) as f32;
                        il[1] = vector2[1] + 2f32;
                    } else if flag6 {
                        il[0] += (i.direction * 5) as f32;
                        il[1] += -2f32;
                    } else if flag {
                        il[0] += (i.direction * 4) as f32;
                        il[1] += -4f32;
                    } else {
                        *il = vector2;
                    }
                }
            }
            54 => {
                // AdjustmentsForVelociraptorMount (1884-1896).
                hide_except_helmets = true;
                weapon = WeaponDrawOrder::BehindFrontArm;
                let vis = [-14f32 * dirs[0], 0f32 * dirs[1]];
                pos[0] += vis[0];
                pos[1] += vis[1];
                if i.held_use_style == 8 && i.item_animation > 0 {
                    weapon = WeaponDrawOrder::OverFrontArm;
                }
                item_location = apply_item_position_offset_from_mount(item_location, i);
            }
            55 | 56 | 61 => {
                // AdjustmentsForRatMount, AdjustmentsForBatMount, AdjustmentsForPixieMount (1898-1915).
                hide_entire_player = true;
                weapon = WeaponDrawOrder::BehindBackArm;
            }
            _ => {}
        }
    }

    // Mount height (vanilla 430): mountOffSet = HeightOffsetVisual; Position.Y -= mountOffSet.
    let mount_offset = i.mount_player_offset;
    pos[1] -= mount_offset;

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

    // Hair settings (Player.GetHairSettings) and the packed dyes (vanilla 386-392). hideHair is also set by the
    // hideEntirePlayerExceptHelmetsAndFaceAccessories block (1688-1690).
    // Player.GetHairSettings (7e4): the full tables, the face rule (PreventHairDraw) and the face head rule.
    let hs = crate::player_body::hair_settings(i.head, i.hair, i.face, i.face_head);
    let (full_hair, hat_hair, drawsback) = (hs.full_hair, hs.hat_hair, hs.draws_back_hair_without_headgear);
    let mut hide_hair = hs.hide_hair;
    if hide_except_helmets {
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
        position: pos,
        rotation: i.rotation,
        shadow: i.shadow,
        skin_var: i.skin_variant,
        weapon_draw_order: weapon,
        missing_hand,
        missing_arm,
        armor_adjust: 0,
        torso_offset,
        full_hair,
        hat_hair,
        hide_hair,
        back_hair_draw,
        draws_back_hair_without_headgear: drawsback,
        hair_dye_packed,
        skin_dye_packed: i.skin_dye_packed,
        c_mount: i.c_mount,
        c_minecart: i.c_minecart,
        is_sitting,
        sitting_index,
        is_sleeping,
        seat_y,
        mount_offset,
        copied,
        held_type: i.held_type,
        item_location,
        rotation_origin,
        hide_entire_player,
        hide_except_helmets,
        composite,
    })
}
