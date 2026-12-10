//! Plan 69 (7e2): the player draw inputs from the snapshot. The held snapshot's player rows (the entity row, which carries
//! position, direction and `frame`, and the side-table row `PlayerSnap`, version 13) become the [`PlayerDrawInput`] of
//! `boring_setup_front`, and its result becomes the [`PlayerDrawSet`] the layers read.
//!
//! [`snapshot_rows_of`] is the inverse: a `PlayerDrawInput` written as the two rows. The checker
//! (`examples/player_drawset_check.rs`) round-trips every probe state through it, so the feed's field plumbing is checked
//! on the 303 drawn states, not only on hand-picked values.
//!
//! Stand-ins, listed in plan 69 ("7e2 status"): the draw position and the shadow are the caller's ([`DrawArgs`]); the
//! rotation is the row's `fullRotation`, which vanilla's `Main.DrawPlayers` passes to `DrawPlayer`. The colour inputs are
//! carried by the row (`hair_color`, `eye_color`, ...) but no colour is computed here: the lit hair colour and the light
//! samples are the client's light step.

use terraria_rs::sim::snapshot::{
    self, EntitySnap, PlayerSnap, Snapshot, PLAYER_SNAP_DRAW_HOLDING_CLUB, PLAYER_SNAP_DRAW_MALE, PLAYER_SNAP_DRAW_SHOULD_NOT_DRAW,
    PLAYER_SNAP_DRAW_WEARS_ROBE, PLAYER_SNAP_HELD_KITE, PLAYER_SNAP_HELD_YOYO, PLAYER_SNAP_SITTING, PLAYER_SNAP_SLEEPING,
};

use crate::player_composite::CompositeArm;
use crate::player_drawset::{boring_setup_front, CopiedIds, FrontDraw, PlayerDrawInput, PlayerDrawSet};
use crate::player_mount::MountState;

/// The arguments of `PlayerDrawSet.BoringSetup` the snapshot does not carry: the draw position (the caller's screen
/// position) and the shadow opacity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawArgs {
    pub draw_position: [f32; 2],
    pub shadow: f32,
}

/// The draw inputs of one player from its entity row and its side-table row. Every field is copied out of the packed
/// rows first (`repr(C, packed)`).
pub fn input_from_snapshot(e: &EntitySnap, p: &PlayerSnap, args: DrawArgs) -> PlayerDrawInput {
    let e = *e;
    let p = *p;
    let c = p.copied;
    let flags = p.flags;
    let df = p.draw_flags;
    let beams = p.mount_drill_beams;
    PlayerDrawInput {
        mount: MountState {
            frame: p.mount_frame,
            frame_extra: p.mount_frame_extra,
            idle_time: p.mount_idle_time,
            idle_time_next: p.mount_idle_time_next,
            ability_charge: p.mount_ability_charge,
            fishron_counter: p.mount_fishron_counter,
            extra_frame: p.mount_extra_frame,
            extra_frame_counter: p.mount_extra_frame_counter,
            diode_rotation: p.mount_diode_rotation,
            outer_ring_rotation: p.mount_outer_ring_rotation,
            drill_beams: unflat_beams(&beams),
            super_cart: p.mount_super_cart != 0,
            broom_wind: p.mount_broom_wind != 0,
            petting: p.mount_petting != 0,
            mounted_center: p.mounted_center,
            player_index: p.index,
            player_active: true,
            name_id: p.name_id,
        },
        overlay: crate::player_overlay::PlayerOverlay::from_snap(&p),
        carpet_frame: p.carpet_frame,
        stool_dye: p.stool_dye,
        stool_in_use: p.stool_in_use != 0,
        pulley_dir: p.pulley_dir,
        pulley_frame: p.pulley_frame,
        webbed: p.webbed != 0,
        shimmering: p.shimmering != 0,
        draw_position: args.draw_position,
        rotation: p.full_rotation,
        shadow: args.shadow,
        direction: e.direction as i32,
        grav_dir: p.grav_dir,
        wears_robe: df & PLAYER_SNAP_DRAW_WEARS_ROBE != 0,
        skin_variant: p.skin_variant,
        hair: p.hair,
        hair_dye: p.hair_dye,
        skin_dye_packed: p.skin_dye_packed,
        c_mount: p.c_mount,
        c_minecart: p.c_minecart,
        head: p.head,
        body: p.body,
        legs: p.legs,
        handon: p.handon,
        waist: p.waist,
        glove: crate::player_drawset::GloveInput {
            frozen: p.frozen != 0,
            pulley: p.pulley != 0,
            wet: p.wet != 0,
            item_rotation: p.item_rotation,
            held_no_use_graphic: p.held_no_use_graphic != 0,
            held_no_wet: p.held_no_wet != 0,
            held_claw: p.held_claw != 0,
            held_scale: p.held_scale,
            held_alpha: p.held_alpha,
            item_color: p.item_color,
            draw_type: p.held_draw_type,
            glow_mask: p.held_glow_mask,
            held_color: p.held_color,
            shoot: p.held_shoot,
            flame: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_FLAME != 0,
            ranged: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_RANGED_VIS != 0,
            blocked: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_BLOCKED != 0,
            can_hold: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_CAN_HOLD != 0,
            happy_torch: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_HAPPY_TORCH != 0,
            shroomite_stealth: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_SHROOMITE != 0,
            set_vortex: p.held_bits & terraria_rs::sim::snapshot::PLAYER_SNAP_HELD_VORTEX != 0,
            ess_scale: p.held_ess_scale,
            disco: p.held_disco,
            g_fade: p.held_g_fade,
            item_flame_pos: p.item_flame_pos,
        },
        handoff: p.handoff,
        face: p.face,
        face_head: p.face_head,
        mount_active: p.mount_type >= 0,
        mount_type: p.mount_type,
        mount_player_offset: p.mount_height_offset,
        mount_x_offset: p.mount_x_offset,
        gfx_off_y: p.gfx_off_y,
        mount_playeroffset: p.mount_player_offset,
        is_sitting: flags & PLAYER_SNAP_SITTING != 0,
        sitting_index: p.sitting_index,
        is_sleeping: flags & PLAYER_SNAP_SLEEPING != 0,
        offset_for_seat: p.offset_for_seat,
        sleeping_index: p.sleeping_index,
        visual_bed_offset: p.visual_bed_offset,
        held_type: p.visual_type,
        held_use_style: p.visual_use_style,
        held_hold_style: p.visual_hold_style,
        held_fishing_pole: p.visual_fishing_pole,
        hold_type: p.hold_type,
        hold_use_style: p.held_use_style,
        hold_hold_style: p.held_hold_style,
        hold_fishing_pole: p.hold_fishing_pole,
        hold_is_yoyo: flags & PLAYER_SNAP_HELD_YOYO != 0,
        hold_is_kite: flags & PLAYER_SNAP_HELD_KITE != 0,
        held_proj: p.held_proj,
        held_proj_draw_layer: p.held_proj_draw_layer,
        leinfors_hair: p.leinfors_hair != 0,
        item_animation: p.item_animation,
        item_animation_max: p.item_animation_max,
        holding_club: df & PLAYER_SNAP_DRAW_HOLDING_CLUB != 0,
        copied: CopiedIds {
            head: c[0],
            body: c[1],
            legs: c[2],
            hand_on: c[3],
            hand_off: c[4],
            back: c[5],
            front: c[6],
            shoe: c[7],
            waist: c[8],
            shield: c[9],
            neck: c[10],
            face: c[11],
            balloon: c[12],
            wings: c[13],
            carpet: c[14],
            backpack: c[15],
            tail: c[16],
            beard: c[17],
            coat: c[18],
            face_head: c[19],
            face_flower: c[20],
            face_mask: c[21],
            balloon_front: c[22],
            lein_shampoo: c[23],
            flame_waker: c[24],
        },
        male: df & PLAYER_SNAP_DRAW_MALE != 0,
        front: p.front,
        coat: p.coat,
        body_frame: [p.body_frame_x as i32, e.frame, p.body_frame_width as i32, p.body_frame_height as i32],
        front_arm: CompositeArm { enabled: p.front_arm_enabled != 0, stretch: p.front_arm_stretch, rotation: p.front_arm_rotation },
        back_arm: CompositeArm { enabled: p.back_arm_enabled != 0, stretch: p.back_arm_stretch, rotation: p.back_arm_rotation },
        width: p.width,
        height: p.height,
        player_position: p.position,
        item_location: p.item_location,
        center: p.center,
    }
}

/// The inverse of [`input_from_snapshot`]: the entity row and the side-table row that carry `i` (the fields the snapshot
/// does not carry, `cFlameWaker` and the rest of the `c*` ids after `cLeinShampoo`, are zero). Used by the checker.
/// The 8 drill beams' `curTileTarget` pairs as the snapshot's 16 ints (x, y per beam).
fn flat_beams(b: &[[i32; 2]; 8]) -> [i32; 16] {
    let mut out = [0i32; 16];
    for (k, beam) in b.iter().enumerate() {
        out[2 * k] = beam[0];
        out[2 * k + 1] = beam[1];
    }
    out
}

/// The inverse of [`flat_beams`].
fn unflat_beams(f: &[i32; 16]) -> [[i32; 2]; 8] {
    let mut out = [[0i32; 2]; 8];
    for (k, beam) in out.iter_mut().enumerate() {
        *beam = [f[2 * k], f[2 * k + 1]];
    }
    out
}

pub fn snapshot_rows_of(i: &PlayerDrawInput, index: i32) -> (EntitySnap, PlayerSnap) {
    let e = EntitySnap { kind: snapshot::SNAP_PLAYER, index, direction: i.direction as i8, frame: i.body_frame[1], ..EntitySnap::default() };
    let c = &i.copied;
    let copied = [
        c.head, c.body, c.legs, c.hand_on, c.hand_off, c.back, c.front, c.shoe, c.waist, c.shield, c.neck, c.face, c.balloon, c.wings,
        c.carpet, c.backpack, c.tail, c.beard, c.coat, c.face_head, c.face_flower, c.face_mask, c.balloon_front, c.lein_shampoo, c.flame_waker,
        0, 0, 0, 0,
    ];
    let mut flags = 0u32;
    if i.is_sleeping {
        flags |= PLAYER_SNAP_SLEEPING;
    }
    if i.is_sitting {
        flags |= PLAYER_SNAP_SITTING;
    }
    if i.hold_is_yoyo {
        flags |= PLAYER_SNAP_HELD_YOYO;
    }
    if i.hold_is_kite {
        flags |= PLAYER_SNAP_HELD_KITE;
    }
    let mut draw_flags = 0u32;
    if i.wears_robe {
        draw_flags |= PLAYER_SNAP_DRAW_WEARS_ROBE;
    }
    if i.male {
        draw_flags |= PLAYER_SNAP_DRAW_MALE;
    }
    if i.holding_club {
        draw_flags |= PLAYER_SNAP_DRAW_HOLDING_CLUB;
    }
    let p = PlayerSnap {
        index,
        full_rotation: i.rotation,
        grav_dir: i.grav_dir,
        mount_type: if i.mount_active { i.mount_type } else { -1 },
        mount_height_offset: i.mount_player_offset,
        mount_x_offset: i.mount_x_offset,
        gfx_off_y: i.gfx_off_y,
        mount_player_offset: i.mount_playeroffset,
        flags,
        draw_flags,
        skin_variant: i.skin_variant,
        hair: i.hair,
        hair_dye: i.hair_dye,
        skin_dye_packed: i.skin_dye_packed,
        c_mount: i.c_mount,
        c_minecart: i.c_minecart,
        head: i.head,
        body: i.body,
        legs: i.legs,
        handon: i.handon,
        handoff: i.handoff,
        waist: i.waist,
        frozen: u8::from(i.glove.frozen),
        pulley: u8::from(i.glove.pulley),
        item_rotation: i.glove.item_rotation,
        held_no_use_graphic: u8::from(i.glove.held_no_use_graphic),
        held_no_wet: u8::from(i.glove.held_no_wet),
        held_claw: u8::from(i.glove.held_claw),
        held_draw_type: i.glove.draw_type,
        held_glow_mask: i.glove.glow_mask,
        held_color: i.glove.held_color,
        held_shoot: i.glove.shoot,
        held_bits: u32::from(i.glove.blocked)
            | u32::from(i.glove.can_hold) << 1
            | u32::from(i.glove.happy_torch) << 2
            | u32::from(i.glove.flame) << 3
            | u32::from(i.glove.ranged) << 4
            | u32::from(i.glove.shroomite_stealth) << 5
            | u32::from(i.glove.set_vortex) << 6,
        held_ess_scale: i.glove.ess_scale,
        held_disco: i.glove.disco,
        held_g_fade: i.glove.g_fade,
        carpet_frame: i.carpet_frame,
        stool_dye: i.stool_dye,
        stool_in_use: u8::from(i.stool_in_use),
        pulley_dir: i.pulley_dir,
        pulley_frame: i.pulley_frame,
        webbed: u8::from(i.webbed),
        shimmering: u8::from(i.shimmering),
        item_flame_pos: i.glove.item_flame_pos,
        held_scale: i.glove.held_scale,
        held_alpha: i.glove.held_alpha,
        item_color: i.glove.item_color,
        face: i.face,
        face_head: i.face_head,
        front: i.front,
        coat: i.coat,
        visual_type: i.held_type,
        visual_use_style: i.held_use_style,
        visual_hold_style: i.held_hold_style,
        visual_fishing_pole: i.held_fishing_pole,
        hold_type: i.hold_type,
        held_use_style: i.hold_use_style,
        held_hold_style: i.hold_hold_style,
        hold_fishing_pole: i.hold_fishing_pole,
        held_proj: i.held_proj,
        held_proj_draw_layer: i.held_proj_draw_layer,
        leinfors_hair: u8::from(i.leinfors_hair),
        sitting_index: i.sitting_index,
        sleeping_index: i.sleeping_index,
        offset_for_seat: i.offset_for_seat,
        visual_bed_offset: i.visual_bed_offset,
        item_animation: i.item_animation,
        item_animation_max: i.item_animation_max,
        body_frame_x: i.body_frame[0] as i16,
        body_frame_width: i.body_frame[2] as i16,
        body_frame_height: i.body_frame[3] as i16,
        width: i.width,
        height: i.height,
        position: i.player_position,
        item_location: i.item_location,
        center: i.center,
        front_arm_enabled: i.front_arm.enabled as u8,
        front_arm_stretch: i.front_arm.stretch,
        front_arm_rotation: i.front_arm.rotation,
        back_arm_enabled: i.back_arm.enabled as u8,
        back_arm_stretch: i.back_arm.stretch,
        back_arm_rotation: i.back_arm.rotation,
        copied,
        mount_frame: i.mount.frame,
        mount_frame_extra: i.mount.frame_extra,
        mount_idle_time: i.mount.idle_time,
        mount_idle_time_next: i.mount.idle_time_next,
        mount_ability_charge: i.mount.ability_charge,
        mount_fishron_counter: i.mount.fishron_counter,
        mount_extra_frame: i.mount.extra_frame,
        mount_extra_frame_counter: i.mount.extra_frame_counter,
        mount_diode_rotation: i.mount.diode_rotation,
        mount_outer_ring_rotation: i.mount.outer_ring_rotation,
        mount_drill_beams: flat_beams(&i.mount.drill_beams),
        mount_super_cart: i.mount.super_cart as u8,
        mount_broom_wind: i.mount.broom_wind as u8,
        mount_petting: i.mount.petting as u8,
        mounted_center: i.mount.mounted_center,
        name_id: i.mount.name_id,
        ..PlayerSnap::default()
    };
    let mut p = p;
    i.overlay.write_snap(&mut p);
    (e, p)
}

/// The layers' draw info of one player: the fields the conditions read, from the front section's result and the inputs.
pub fn draw_set_of(input: &PlayerDrawInput, front: &FrontDraw, draw_flags: u32) -> PlayerDrawSet {
    PlayerDrawSet {
        weapon_draw_order: front.weapon_draw_order,
        draw_player_body: input.body,
        wears_robe: input.wears_robe,
        mount_handles_head_draw: front.composite.mount_handles_head_draw,
        draw_front_acc_in_neck_acc_layer: front.composite.draw_front_acc_in_neck_acc_layer,
        should_not_draw: draw_flags & PLAYER_SNAP_DRAW_SHOULD_NOT_DRAW != 0,
    }
}

/// The draw sets of the players of a snapshot, in slot order. A player without its side-table row, or whose front section
/// reports `Unported`, gets no set; the second value counts those.
pub fn draw_sets_from_snapshot(snap: &Snapshot, args: DrawArgs) -> (Vec<PlayerDrawSet>, usize) {
    let mut sets = Vec::new();
    let mut unported = 0;
    for e in snap.entities.iter().copied().filter(|e| e.kind == snapshot::SNAP_PLAYER) {
        let Some(p) = snapshot::player_of(&snap.players, e.index).copied() else {
            unported += 1;
            continue;
        };
        let input = input_from_snapshot(&e, &p, args);
        match boring_setup_front(&input) {
            Ok(front) => sets.push(draw_set_of(&input, &front, p.draw_flags)),
            Err(_) => unported += 1,
        }
    }
    (sets, unported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snapshot_fields_reach_the_draw_input() {
        let e = EntitySnap { kind: snapshot::SNAP_PLAYER, index: 1, direction: -1, frame: 56, ..EntitySnap::default() };
        // Packed rows: their fields are set by value, never by reference.
        let mut copied = [0i32; 29];
        copied[0] = 5;
        copied[13] = 77;
        copied[23] = 99;
        let p = PlayerSnap {
            index: 1,
            grav_dir: 1.0,
            full_rotation: 0.25,
            head: 5,
            body: 166,
            legs: 8,
            copied,
            draw_flags: PLAYER_SNAP_DRAW_WEARS_ROBE | PLAYER_SNAP_DRAW_MALE,
            flags: PLAYER_SNAP_SITTING,
            mount_type: -1,
            front_arm_enabled: 1,
            front_arm_stretch: 2,
            front_arm_rotation: 0.5,
            body_frame_x: 0,
            body_frame_width: 20,
            body_frame_height: 42,
            ..PlayerSnap::default()
        };
        let i = input_from_snapshot(&e, &p, DrawArgs { draw_position: [400.0, 300.0], shadow: 0.0 });
        assert_eq!(i.direction, -1);
        assert_eq!(i.rotation, 0.25);
        assert_eq!(i.grav_dir, 1.0);
        assert!(i.wears_robe && i.male && !i.holding_club);
        assert_eq!((i.head, i.body, i.legs), (5, 166, 8));
        assert!(!i.mount_active && i.is_sitting && !i.is_sleeping);
        assert_eq!(i.copied.head, 5);
        assert_eq!(i.copied.wings, 77);
        assert_eq!(i.copied.lein_shampoo, 99);
        assert_eq!(i.body_frame, [0, 56, 20, 42]);
        assert!(i.front_arm.enabled);
        assert_eq!((i.front_arm.stretch, i.front_arm.rotation), (2, 0.5));
        assert!(!i.back_arm.enabled);
        assert_eq!(i.draw_position, [400.0, 300.0]);
    }

    #[test]
    fn a_draw_input_round_trips_through_the_rows() {
        let i = PlayerDrawInput {
            draw_position: [400.0, 300.0],
            rotation: -0.5,
            direction: 1,
            grav_dir: -1.0,
            wears_robe: true,
            head: 3,
            body: 166,
            legs: 9,
            mount_active: true,
            mount_type: 17,
            mount_player_offset: 4.5,
            is_sleeping: true,
            sleeping_index: 2,
            hold_is_kite: true,
            held_proj: -1,
            body_frame: [0, 112, 20, 42],
            front_arm: CompositeArm { enabled: true, stretch: 1, rotation: 0.75 },
            width: 20,
            height: 42,
            player_position: [10.0, 20.0],
            center: [20.0, 41.0],
            mount: MountState { player_index: 4, player_active: true, ..MountState::default() },
            ..PlayerDrawInput::default()
        };
        let (e, p) = snapshot_rows_of(&i, 4);
        let args = DrawArgs { draw_position: i.draw_position, shadow: i.shadow };
        assert_eq!(input_from_snapshot(&e, &p, args), i);
    }
}
