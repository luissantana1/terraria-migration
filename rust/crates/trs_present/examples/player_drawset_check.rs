//! Plan 69 (7e1 part 1): the per-state check of the player draw info. Reads a player sweep log (`[draw-input]` and
//! `[draw-set]` lines, `PLAYER_SWEEP_ALL` in csharp/spike/headless/DrawRecordProbe.cs), runs
//! `trs_present::player_drawset::boring_setup_front` on each input, and compares every printed field of the `[draw-set]`
//! line with the port. Floats compare by bit pattern (both sides are parsed as f32). Every printed field is either compared
//! or listed as not ported; nothing is masked. Usage:
//!   player_drawset_check <player-sweep-<label>.log> <status.json>
//! Writes the per-state PASS/FAIL with the failing fields and reasons to <status.json>, and prints the summary.

use std::collections::BTreeMap;
use std::fs;

use trs_present::player_colour::{colours, sample_tiles, ColourArgs, ColourInput};
use trs_present::player_shampoo::BodyDust;
use trs_present::dust::{Color as DColor, Dust, DustEnv, DustPool, DustWorld, NpcView, PlayerView, ProjectileView, Spawn, TileFlags, Vec2 as DVec2};
use trs_present::player_feed::{input_from_snapshot, snapshot_rows_of, DrawArgs};
use trs_present::player_mount::MountState;
use trs_present::player_composite::CompositeArm;
use trs_present::player_drawset::{boring_setup_front, weapon_draw_order_value, CopiedIds, FrontDraw, GloveInput, PlayerDrawInput};

/// Printed by the probe but not computed by the port: none since 7e1 part 2b (the colours are compared below). Kept as an
/// empty list, so a new printed field that the port does not yet compute can be listed here with its reason.
const NOT_PORTED: [&str; 0] = [];
const NOT_PORTED_REASON: &str = "not ported yet";

type Kv = BTreeMap<String, String>;

/// Splits a probe line `[tag] player <label> k=v k=v ...` into the label and the key/value pairs.
fn parse_line(line: &str) -> Option<(String, Kv)> {
    let mut it = line.split_whitespace();
    it.next()?; // [tag]
    if it.next()? != "player" {
        return None;
    }
    let label = it.next()?.to_string();
    let mut kv = Kv::new();
    for tok in it {
        if let Some((k, v)) = tok.split_once('=') {
            kv.insert(k.to_string(), v.to_string());
        }
    }
    Some((label, kv))
}

/// `gBits` of the `[draw-held]` line (plan 69, 7e6-a): the held layer's player conditions and the item's flags.
fn held_bit(m: &Kv, bit: u32) -> bool {
    (int(m, "gBits") as u32 >> bit) & 1 != 0
}

/// The biome-swapped draw type of the held item (`gDraw` on the `[draw-held]` line).
fn held_draw_type(m: &Kv) -> i32 {
    int(m, "gDraw")
}

/// `itemFlamePos[0..7]` from `gFlame` (x and y bits, in order).
fn held_flame_pos(m: &Kv) -> [[f32; 2]; 7] {
    let raw = m.get("gFlame").expect("input key gFlame missing");
    let v: Vec<f32> = raw.split(',').map(|t| f32::from_bits(t.parse::<i64>().expect("gFlame bits") as u32)).collect();
    let mut out = [[0f32; 2]; 7];
    for i in 0..7 {
        out[i] = [v[2 * i], v[2 * i + 1]];
    }
    out
}

fn int(m: &Kv, k: &str) -> i32 {
    m.get(k).unwrap_or_else(|| panic!("input key {k} missing")).parse().unwrap_or_else(|_| panic!("input {k} not an int"))
}
fn float(m: &Kv, k: &str) -> f32 {
    m.get(k).unwrap_or_else(|| panic!("input key {k} missing")).parse().unwrap_or_else(|_| panic!("input {k} not a float"))
}
fn flag(m: &Kv, k: &str) -> bool {
    int(m, k) != 0
}
/// The composite arm of the probe's `frontArm*` / `backArm*` keys (enabled, stretch, rotation).
fn arm(m: &Kv, which: &str) -> CompositeArm {
    let (en, st, rot) = if which == "front" {
        ("frontArmEnabled", "frontArmStretch", "frontArmRotation")
    } else {
        ("backArmEnabled", "backArmStretch", "backArmRotation")
    };
    CompositeArm { enabled: flag(m, en), stretch: int(m, st), rotation: float(m, rot) }
}
/// Two float keys (`xKey`, `yKey`) as a vector.
fn pair(m: &Kv, xk: &str, yk: &str) -> [f32; 2] {
    [float(m, xk), float(m, yk)]
}
/// A printed `x:y` pair of IEEE bit patterns (signed 32-bit integers, the probe's `<name>Bits`).
fn bits_pair(m: &Kv, k: &str) -> (i32, i32) {
    let v = m.get(k).unwrap_or_else(|| panic!("draw key {k} missing"));
    let mut it = v.split(':').map(|x| x.parse::<i32>().unwrap_or_else(|_| panic!("{k} not a bit pair")));
    (it.next().unwrap_or(0), it.next().unwrap_or(0))
}
/// A printed `x:y:w:h` rectangle, as integers.
fn rect(m: &Kv, k: &str) -> [i32; 4] {
    let v = m.get(k).unwrap_or_else(|| panic!("draw key {k} missing"));
    let parts: Vec<i32> = v.split(':').map(|x| x.parse().unwrap_or_else(|_| panic!("{k} not a rect"))).collect();
    assert!(parts.len() == 4, "{k} not a rect");
    [parts[0], parts[1], parts[2], parts[3]]
}

/// The probe's `itemFlamePosBits` (seven x, y pairs of float bits).
fn flame_pos(m: &Kv) -> [[f32; 2]; 7] {
    let v = m.get("itemFlamePosBits").expect("itemFlamePosBits missing");
    let bits: Vec<u32> = v.split(',').map(|x| x.parse::<i32>().expect("flame bits") as u32).collect();
    assert!(bits.len() == 14, "itemFlamePosBits needs 14 values");
    let mut out = [[0f32; 2]; 7];
    for i in 0..7 {
        out[i] = [f32::from_bits(bits[2 * i]), f32::from_bits(bits[2 * i + 1])];
    }
    out
}

/// `advShadowPosBits`: the 62 float bits of `GetAdvancedShadow(k).Position` (x, y for k = 0..30).
fn adv_shadow_pos(m: &Kv) -> [[f32; 2]; 31] {
    let v = m.get("advShadowPosBits").expect("advShadowPosBits missing");
    let bits: Vec<u32> = v.split(',').map(|x| x.parse::<i32>().expect("shadow bits") as u32).collect();
    assert!(bits.len() == 62, "advShadowPosBits needs 62 values");
    let mut out = [[0f32; 2]; 31];
    for i in 0..31 {
        out[i] = [f32::from_bits(bits[2 * i]), f32::from_bits(bits[2 * i + 1])];
    }
    out
}

/// Builds the port's input from the `[draw-input]` key/values (and the probe's fixed BoringSetup arguments).
/// The mount draw's inputs of a state (the `[draw-mount]` line, plan 69, 7e6-c3).
fn mount_of(m: &Kv) -> MountState {
    if !m.contains_key("mtBeams") {
        // A state without the mount line (no mount): the feed always reads the owner as active.
        return MountState { player_active: true, ..MountState::default() };
    }
    let f = |k: &str| f32::from_bits(int(m, k) as u32);
    let beams: Vec<i32> = m.get("mtBeams").expect("mtBeams").split(',').map(|x| x.parse().expect("beam")).collect();
    let mut drill_beams = [[0i32; 2]; 8];
    for k in 0..8 {
        drill_beams[k] = [beams[2 * k], beams[2 * k + 1]];
    }
    MountState {
        frame: int(m, "mtFrame") as i32,
        frame_extra: int(m, "mtFrameExtra") as i32,
        idle_time: int(m, "mtIdle") as i32,
        idle_time_next: int(m, "mtIdleNext") as i32,
        ability_charge: int(m, "mtCharge") as i32,
        fishron_counter: f("mtFishron"),
        extra_frame: int(m, "mtExFrame") as i32,
        extra_frame_counter: f("mtExCounter"),
        diode_rotation: f("mtDiode"),
        outer_ring_rotation: f("mtOuter"),
        drill_beams,
        super_cart: int(m, "mtSuperCart") != 0,
        broom_wind: int(m, "mtBroom") != 0,
        petting: int(m, "mtPetting") != 0,
        mounted_center: [f("mtMcX"), f("mtMcY")],
        player_index: int(m, "mtWhoAmI") as i32,
        player_active: int(m, "mtActive") != 0,
        name_id: int(m, "mtNameId") as u8,
    }
}

/// `Main.liquidAlpha` of a state (the `[draw-mount]` line's `mtLiq`).
fn liquid_alpha_of(m: &Kv) -> [f32; 15] {
    if !m.contains_key("mtLiq") {
        let mut d = [0f32; 15];
        d[0] = 1f32;
        return d;
    }
    let v: Vec<u32> = m.get("mtLiq").expect("mtLiq").split(',').map(|x| x.parse::<i64>().expect("liq") as u32).collect();
    let mut out = [0f32; 15];
    for (i, b) in v.iter().enumerate().take(15) {
        out[i] = f32::from_bits(*b);
    }
    out
}

fn build_input(m: &Kv) -> PlayerDrawInput {
    PlayerDrawInput {
        mount: mount_of(m),
        held_proj_draw_layer: int(m, "heldProjDrawLayer"),
        leinfors_hair: int(m, "leinforsHair") != 0,
        overlay: overlay_of(m),
        carpet_frame: int(m, "carpetFrame") as i32,
        stool_dye: int(m, "stoolDye") as i32,
        stool_in_use: int(m, "stoolInUse") != 0,
        pulley_dir: int(m, "pulleyDir") as u8,
        pulley_frame: int(m, "pulleyFrame") as i32,
        webbed: int(m, "webbed") != 0,
        shimmering: int(m, "shimmering") != 0,
        draw_position: [400.0, 300.0],
        rotation: 0.0,
        shadow: 0.0,
        direction: int(m, "direction"),
        grav_dir: float(m, "gravDir"),
        wears_robe: flag(m, "wearsRobe"),
        skin_variant: int(m, "skinVariant"),
        hair: int(m, "hair"),
        hair_dye: int(m, "hairDye"),
        skin_dye_packed: int(m, "skinDyePacked"),
        // cMount (7g3 g): absent in the records before it; the mount-54 eyelid shader, 0 when no dye.
        c_mount: m.get("cMount").map_or(0, |v| v.parse().unwrap_or(0)),
        // cMinecart (7g3 g item 3): the mount draws' shader on a cart; absent in the older records, 0 then.
        c_minecart: m.get("cMinecart").map_or(0, |v| v.parse().unwrap_or(0)),
        head: int(m, "head"),
        body: int(m, "body"),
        legs: int(m, "legs"),
        handon: int(m, "handon"),
        handoff: int(m, "handoff"),
        waist: int(m, "waist"),
        glove: GloveInput {
            frozen: int(m, "frozen") != 0,
            pulley: int(m, "pulley") != 0,
            wet: int(m, "gWet") != 0,
            item_rotation: f32::from_bits(int(m, "itemRot") as u32),
            held_no_use_graphic: int(m, "noUseG") != 0,
            held_no_wet: int(m, "noWet") != 0,
            held_claw: int(m, "claw") != 0,
            held_scale: f32::from_bits(int(m, "gScale") as u32),
            held_alpha: int(m, "gAlpha"),
            item_color: [int(m, "gIcR") as u8, int(m, "gIcG") as u8, int(m, "gIcB") as u8, int(m, "gIcA") as u8],
            draw_type: held_draw_type(m),
            glow_mask: int(m, "gGlow"),
            held_color: [int(m, "gColR") as u8, int(m, "gColG") as u8, int(m, "gColB") as u8, int(m, "gColA") as u8],
            shoot: int(m, "gShoot"),
            flame: held_bit(m, 3),
            ranged: held_bit(m, 4),
            blocked: held_bit(m, 0),
            can_hold: held_bit(m, 1),
            happy_torch: held_bit(m, 2),
            shroomite_stealth: held_bit(m, 5),
            set_vortex: held_bit(m, 6),
            ess_scale: f32::from_bits(int(m, "gEss") as u32),
            disco: [int(m, "gDiscoR"), int(m, "gDiscoG"), int(m, "gDiscoB")],
            g_fade: int(m, "gGFade") as u8,
            item_flame_pos: held_flame_pos(m),
        },
        face: int(m, "face"),
        face_head: int(m, "faceHead"),
        mount_active: flag(m, "mountActive"),
        mount_type: int(m, "mountType"),
        mount_player_offset: float(m, "mountPlayerOffset"),
        mount_x_offset: float(m, "mountXOffset"),
        // Not in the probe's kv lines: the port's input takes them from the snapshot row (plan 69, 7e6-e).
        gfx_off_y: 0f32,
        mount_playeroffset: 0,
        is_sitting: flag(m, "isSitting"),
        sitting_index: int(m, "sittingIndex"),
        is_sleeping: flag(m, "isSleeping"),
        held_type: int(m, "heldType"),
        held_use_style: int(m, "heldUseStyle"),
        held_hold_style: int(m, "heldHoldStyle"),
        held_fishing_pole: int(m, "heldFishingPole"),
        item_animation: int(m, "itemAnimation"),
        item_animation_max: int(m, "itemAnimationMax"),
        holding_club: flag(m, "holdingClub"),
        male: flag(m, "male"),
        front: int(m, "front"),
        coat: int(m, "coat"),
        body_frame: [int(m, "bodyFrameX"), int(m, "bodyFrameY"), int(m, "bodyFrameW"), int(m, "bodyFrameH")],
        front_arm: arm(m, "front"),
        back_arm: arm(m, "back"),
        width: int(m, "width"),
        height: int(m, "height"),
        player_position: pair(m, "playerX", "playerY"),
        item_location: pair(m, "itemLocationX", "itemLocationY"),
        center: pair(m, "centerX", "centerY"),
        offset_for_seat: pair(m, "offsetForSeatX", "offsetForSeatY"),
        sleeping_index: int(m, "sleepingIndex"),
        visual_bed_offset: pair(m, "visualBedX", "visualBedY"),
        hold_type: int(m, "holdType"),
        hold_use_style: int(m, "holdUseStyle"),
        hold_hold_style: int(m, "holdHoldStyle"),
        hold_fishing_pole: int(m, "holdFishingPole"),
        hold_is_yoyo: flag(m, "holdIsYoyo"),
        hold_is_kite: flag(m, "holdIsKite"),
        held_proj: int(m, "heldProj"),
        copied: CopiedIds {
            head: int(m, "cHead"),
            body: int(m, "cBody"),
            legs: int(m, "cLegs"),
            hand_on: int(m, "cHandOn"),
            hand_off: int(m, "cHandOff"),
            back: int(m, "cBack"),
            front: int(m, "cFront"),
            shoe: int(m, "cShoe"),
            waist: int(m, "cWaist"),
            shield: int(m, "cShield"),
            neck: int(m, "cNeck"),
            face: int(m, "cFace"),
            balloon: int(m, "cBalloon"),
            wings: int(m, "cWings"),
            carpet: int(m, "cCarpet"),
            backpack: int(m, "cBackpack"),
            tail: int(m, "cTail"),
            beard: int(m, "cBeard"),
            coat: int(m, "cCoat"),
            face_head: int(m, "cFaceHead"),
            face_flower: int(m, "cFaceFlower"),
            face_mask: int(m, "cFaceMask"),
            balloon_front: int(m, "cBalloonFront"),
            lein_shampoo: int(m, "cLeinShampoo"),
            flame_waker: int(m, "cFlameWaker"),
        },
    }
}

/// A packed colour (`PackedValue`, unsigned) from the probe's `[draw-input]` key.
fn packed(m: &Kv, k: &str) -> u32 {
    m.get(k).unwrap_or_else(|| panic!("input key {k} missing")).parse().unwrap_or_else(|_| panic!("input {k} not a packed colour"))
}
/// A printed `x:y:z` float vector (a raw light value), parsed as f32 (`"R"` round-trip text).
fn vec3(m: &Kv, k: &str) -> [f32; 3] {
    let v = m.get(k).unwrap_or_else(|| panic!("input key {k} missing"));
    let parts: Vec<f32> = v.split(':').map(|x| x.parse().unwrap_or_else(|_| panic!("{k} not a vector"))).collect();
    assert!(parts.len() == 3, "{k} not a vector");
    [parts[0], parts[1], parts[2]]
}
/// The colour inputs of the probe's `[draw-input]` line (plan 69, 7e1 part 2b).
/// `Main.mouseTextColor` through the snapshot round trip (plan 69, 7e8-s2): the probe's byte is written into the world part
/// (`WorldSnap`, as the server packs it) and read back; the port's input is the read value, not the probe's own.
fn mouse_text_via_snapshot(m: &Kv) -> i32 {
    use terraria_rs::sim::snapshot::WorldSnap;
    let world = WorldSnap { mouse_text_color: int(m, "mouseTextColor") as u8, ..WorldSnap::default() };
    let bytes = unsafe { std::mem::transmute::<WorldSnap, [u8; std::mem::size_of::<WorldSnap>()]>(world) };
    let back: WorldSnap = unsafe { std::ptr::read_unaligned(bytes.as_ptr() as *const WorldSnap) };
    i32::from(back.mouse_text_color)
}

fn build_colour_input(m: &Kv) -> ColourInput {
    ColourInput {
        stealth: 1.0,
        g_fade: 255,
        buff_tint: None,
        hair_color_unlit: packed(m, "hairColorIn"),
        hair_color_in: packed(m, "hairColorIn"),
        eye_color: packed(m, "eyeColor"),
        skin_color: packed(m, "skinColor"),
        shirt_color: packed(m, "shirtColor"),
        under_shirt_color: packed(m, "underShirtColor"),
        pants_color: packed(m, "pantsColor"),
        shoe_color: packed(m, "shoeColor"),
        immune_alpha: int(m, "immuneAlpha"),
        shimmer_transparency: float(m, "shimmerTransparency"),
        mouse_text_color: mouse_text_via_snapshot(m),
        ghost_fade: float(m, "ghostFade"),
        is_hat_rack_doll: flag(m, "isHatRackDoll"),
        is_display_doll: flag(m, "isDisplayDoll"),
        is_fullbright: flag(m, "isFullbright"),
        light_eye: vec3(m, "lightEye"),
        light_body: vec3(m, "lightBody"),
        light_legs: vec3(m, "lightLegs"),
        light_armor_head: vec3(m, "lightArmorHead"),
        light_armor_body: vec3(m, "lightArmorBody"),
        light_armor_legs: vec3(m, "lightArmorLegs"),
        social_ghost: flag(m, "socialGhost"),
        social_ignore_light: flag(m, "socialIgnoreLight"),
        opacity_for_animation: float(m, "opacityForAnimation"),
        shroomite_stealth: flag(m, "shroomiteStealth"),
        set_vortex: flag(m, "setVortex"),
        held_type: int(m, "heldType"),
    }
}

/// `held_proj != -1` as the probe prints selectedDrawnProjectile: 1 when the input's key is not `none`.
fn input_flag(m: &Kv, k: &str, none: i32) -> bool {
    int(m, k) != none
}
fn b(x: bool) -> i64 {
    if x {
        1
    } else {
        0
    }
}

fn same_float(got: f32, want: &str) -> bool {
    match want.parse::<f32>() {
        Ok(w) => got.to_bits() == w.to_bits(),
        Err(_) => false,
    }
}

fn check_state(label: &str, input: &Kv, pin: &PlayerDrawInput, draw: &Kv) -> (bool, usize, Vec<(String, String, String, String)>) {
    // (field, got, want, reason)
    let mut fails: Vec<(String, String, String, String)> = Vec::new();
    let mut checked = 0usize;
    // The input is the one the snapshot feed gives (7e2), not the text's own: see the round trip in main.
    let port: Result<FrontDraw, _> = boring_setup_front(pin);
    let port = match port {
        Ok(p) => p,
        Err(e) => {
            fails.push(("*".into(), "-".into(), "-".into(), format!("unported path: {}", e.0)));
            return (false, 0, fails);
        }
    };
    let _ = label;
    let int_field = |name: &str, got: i64, fails: &mut Vec<_>, checked: &mut usize| {
        *checked += 1;
        let want = draw.get(name).cloned().unwrap_or_default();
        if want.parse::<i64>().ok() != Some(got) {
            fails.push((name.to_string(), got.to_string(), want, "port mismatch".into()));
        }
    };
    let b = |x: bool| if x { 1i64 } else { 0 };
    let c = &port.copied;
    int_field("skinVar", port.skin_var as i64, &mut fails, &mut checked);
    int_field("weaponDrawOrder", weapon_draw_order_value(port.weapon_draw_order) as i64, &mut fails, &mut checked);
    int_field("missingHand", b(port.missing_hand), &mut fails, &mut checked);
    int_field("missingArm", b(port.missing_arm), &mut fails, &mut checked);
    int_field("armorAdjust", port.armor_adjust as i64, &mut fails, &mut checked);
    int_field("fullHair", b(port.full_hair), &mut fails, &mut checked);
    int_field("hatHair", b(port.hat_hair), &mut fails, &mut checked);
    int_field("hideHair", b(port.hide_hair), &mut fails, &mut checked);
    int_field("backHairDraw", b(port.back_hair_draw), &mut fails, &mut checked);
    int_field("drawsBackHairWithoutHeadgear", b(port.draws_back_hair_without_headgear), &mut fails, &mut checked);
    int_field("hairDye", port.hair_dye_packed as i64, &mut fails, &mut checked);
    int_field("skinDye", port.skin_dye_packed as i64, &mut fails, &mut checked);
    int_field("isSitting", b(port.is_sitting), &mut fails, &mut checked);
    int_field("sittingIndex", port.sitting_index as i64, &mut fails, &mut checked);
    int_field("isSleeping", b(port.is_sleeping), &mut fails, &mut checked);
    int_field("heldType", port.held_type as i64, &mut fails, &mut checked);
    for (name, v) in [
        ("cHead", c.head),
        ("cBody", c.body),
        ("cLegs", c.legs),
        ("cHandOn", c.hand_on),
        ("cHandOff", c.hand_off),
        ("cBack", c.back),
        ("cFront", c.front),
        ("cShoe", c.shoe),
        ("cWaist", c.waist),
        ("cShield", c.shield),
        ("cNeck", c.neck),
        ("cFace", c.face),
        ("cBalloon", c.balloon),
        ("cWings", c.wings),
        ("cCarpet", c.carpet),
        ("cBackpack", c.backpack),
        ("cTail", c.tail),
        ("cBeard", c.beard),
        ("cCoat", c.coat),
        ("cFaceHead", c.face_head),
        ("cFaceFlower", c.face_flower),
        ("cFaceMask", c.face_mask),
        ("cBalloonFront", c.balloon_front),
        ("cLeinShampoo", c.lein_shampoo),
    ] {
        int_field(name, v as i64, &mut fails, &mut checked);
    }
    // Composite data and the body flags (plan 69, 7e1 part 2): the flags from [draw-set], the frames and offsets from [draw-comp].
    let comp = &port.composite;
    int_field("usesCompositeTorso", b(comp.uses_composite_torso), &mut fails, &mut checked);
    int_field("usesCompositeFrontHandAcc", b(comp.uses_composite_front_hand_acc), &mut fails, &mut checked);
    int_field("usesCompositeBackHandAcc", b(comp.uses_composite_back_hand_acc), &mut fails, &mut checked);
    int_field("hidesTopSkin", b(comp.hides_top_skin), &mut fails, &mut checked);
    int_field("hidesBottomSkin", b(comp.hides_bottom_skin), &mut fails, &mut checked);
    int_field("drawFrontAccInNeckAccLayer", b(comp.draw_front_acc_in_neck_acc_layer), &mut fails, &mut checked);
    int_field("mountHandlesHeadDraw", b(comp.mount_handles_head_draw), &mut fails, &mut checked);
    int_field("compShoulderOverFrontArm", b(comp.comp_shoulder_over_front_arm), &mut fails, &mut checked);
    int_field("hideCompositeShoulders", b(comp.hide_composite_shoulders), &mut fails, &mut checked);
    for (name, got) in [
        ("frontShoulderOffsetX", comp.front_shoulder_offset[0]),
        ("frontShoulderOffsetY", comp.front_shoulder_offset[1]),
        ("backShoulderOffsetX", comp.back_shoulder_offset[0]),
        ("backShoulderOffsetY", comp.back_shoulder_offset[1]),
        ("compositeFrontArmRotation", comp.composite_front_arm_rotation),
        ("compositeBackArmRotation", comp.composite_back_arm_rotation),
    ] {
        checked += 1;
        let key = match name {
            "frontShoulderOffsetX" | "frontShoulderOffsetY" => "frontShoulderOffset",
            "backShoulderOffsetX" | "backShoulderOffsetY" => "backShoulderOffset",
            _ => name,
        };
        if let Some(bits_key) = match key {
            "frontShoulderOffset" => Some("frontShoulderOffsetBits"),
            "backShoulderOffset" => Some("backShoulderOffsetBits"),
            _ => None,
        } {
            // The bit patterns (plan 69 7e1 part 2b): the printed text cannot tell -0 from 0 here.
            let (wx, wy) = bits_pair(draw, bits_key);
            let want_bits = if name.ends_with('X') { wx } else { wy };
            checked += 1;
            if got.to_bits() as i64 != want_bits as u32 as i64 {
                fails.push((name.to_string(), format!("{got:?}"), format!("bits {want_bits}"), "port mismatch (float bits)".into()));
            }
            continue;
        }
        let want_all = draw.get(key).cloned().unwrap_or_default();
        let want = match key {
            "frontShoulderOffset" | "backShoulderOffset" => {
                let idx = if name.ends_with('X') { 0 } else { 1 };
                want_all.split(',').nth(idx).unwrap_or("").to_string()
            }
            _ => want_all.clone(),
        };
        if !same_float(got, &want) {
            fails.push((name.to_string(), format!("{got:?}"), want, "port mismatch (float bits)".into()));
        }
    }
    for (name, got) in [
        ("compBackShoulderFrame", comp.comp_back_shoulder_frame),
        ("compFrontShoulderFrame", comp.comp_front_shoulder_frame),
        ("compBackArmFrame", comp.comp_back_arm_frame),
        ("compFrontArmFrame", comp.comp_front_arm_frame),
        ("compTorsoFrame", comp.comp_torso_frame),
    ] {
        checked += 1;
        let want = rect(draw, name);
        if got != want {
            fails.push((name.to_string(), format!("{got:?}"), format!("{want:?}"), "port mismatch".into()));
        }
    }
    // Floats: compared by bits.
    let float_fields = [
        ("rot", port.rotation),
        ("shadow", port.shadow),
        ("torsoOffset", port.torso_offset),
        ("seatY", port.seat_y),
        ("mountOffSet", port.mount_offset),
    ];
    for (name, got) in float_fields {
        checked += 1;
        let want = draw.get(name).cloned().unwrap_or_default();
        if !same_float(got, &want) {
            fails.push((name.to_string(), format!("{got:?}"), want, "port mismatch (float bits)".into()));
        }
    }
    checked += 1;
    let want_pos = draw.get("pos").cloned().unwrap_or_default();
    let got_pos = format!("{:?},{:?}", port.position[0], port.position[1]);
    let parts: Vec<&str> = want_pos.split(',').collect();
    let pos_ok = parts.len() == 2 && same_float(port.position[0], parts[0]) && same_float(port.position[1], parts[1]);
    if !pos_ok {
        fails.push(("pos".into(), got_pos, want_pos, "port mismatch (float bits)".into()));
    }
    // Item location, rotation origin, the hide flags and the stealth and selected projectile (plan 69, 7e1 part 2b): [draw-loc].
    // Compared by bit pattern (the probe prints `<name>Bits`: a negative zero must not read as zero).
    for (name, got, key) in [
        ("itemLocation", port.item_location, "itemLocationBits"),
        ("rotationOrigin", port.rotation_origin, "rotationOriginBits"),
    ] {
        let (wx, wy) = bits_pair(draw, key);
        checked += 2;
        if got[0].to_bits() as i64 != wx as u32 as i64 {
            fails.push((format!("{name}.x"), format!("{:?}", got[0]), format!("bits {wx}"), "port mismatch (float bits)".into()));
        }
        if got[1].to_bits() as i64 != wy as u32 as i64 {
            fails.push((format!("{name}.y"), format!("{:?}", got[1]), format!("bits {wy}"), "port mismatch (float bits)".into()));
        }
    }
    for (name, got) in [
        ("hideEntirePlayer", b(port.hide_entire_player)),
        ("hideEntirePlayerExceptHelmetsAndFaceAccessories", b(port.hide_except_helmets)),
        ("selectedDrawnProjectile", b(input_flag(input, "heldProj", -1))),
    ] {
        int_field(name, got, &mut fails, &mut checked);
    }
    // stealth is 1 unless a stealth branch runs (those are guarded in player_colour): the constant is vanilla's `stealth = 1f`.
    checked += 1;
    let want_stealth = draw.get("stealth").cloned().unwrap_or_default();
    if !same_float(1f32, &want_stealth) {
        fails.push(("stealth".into(), "1.0".into(), want_stealth, "port mismatch (float bits)".into()));
    }

    // Colours (plan 69, 7e1 part 2b). The sample tiles are the probe's BoringSetup expressions, computed from the port's
    // position; the colours are compared as packed bytes (exact). The hair colour is the probe's GetHairColor() output (its
    // dye shader is 7g), so the check covers the immune step, not the shader.
    let width = int(input, "width");
    let height = int(input, "height");
    let samples = sample_tiles(port.position, width, height);
    for (name, got) in [
        ("sampleX", samples.x),
        ("sampleEyeY", samples.eye_y),
        ("sampleBodyY", samples.body_y),
        ("sampleLegsY", samples.legs_y),
        ("sampleArmorHeadY", samples.armor_head_y),
        ("sampleArmorBodyY", samples.armor_body_y),
        ("sampleArmorLegsY", samples.armor_legs_y),
    ] {
        checked += 1;
        let want = input.get(name).cloned().unwrap_or_default();
        if want.parse::<i64>().ok() != Some(got as i64) {
            fails.push((name.to_string(), got.to_string(), want, "port mismatch (sample tile)".into()));
        }
    }
    let colour_args = ColourArgs {
        position: port.position,
        width,
        height,
        shadow: port.shadow,
        head: int(input, "head"),
        body: int(input, "body"),
        legs: int(input, "legs"),
        hide_entire_player: port.hide_entire_player,
        hide_except_helmets: port.hide_except_helmets,
    };
    match colours(&build_colour_input(input), &colour_args) {
        Err(e) => fails.push(("*".into(), "-".into(), "-".into(), format!("unported colours: {}", e.0))),
        Ok(c) => {
            for (name, got) in [
                ("colorHair", c.hair),
                ("colorBodySkin", c.body_skin),
                ("colorArmorHead", c.armor_head),
                ("colorArmorBody", c.armor_body),
                ("colorArmorLegs", c.armor_legs),
                ("colorMount", c.mount),
                ("colorHead", c.head),
                ("colorEyeWhites", c.eye_whites),
                ("colorEyes", c.eyes),
                ("colorLegs", c.legs),
                ("colorShirt", c.shirt),
                ("colorUnderShirt", c.under_shirt),
                ("colorPants", c.pants),
                ("colorShoes", c.shoes),
                ("floatingTubeColor", c.floating_tube),
                ("colorDisplayDollSkin", c.display_doll_skin),
            ] {
                checked += 1;
                let want = draw.get(name).cloned().unwrap_or_default();
                if want.parse::<u32>().ok() != Some(got.packed()) {
                    fails.push((name.to_string(), got.packed().to_string(), want, "port mismatch (colour)".into()));
                }
            }
        }
    }
    // Printed by the probe but not ported yet: none (the list is empty since 7e1 part 2b; see NOT_PORTED).
    for name in NOT_PORTED {
        if draw.contains_key(name) {
            checked += 1;
            fails.push((name.to_string(), "-".into(), draw[name].clone(), NOT_PORTED_REASON.into()));
        }
    }
    (fails.is_empty(), checked, fails)
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

// ---- Plan 69 (7e3): the body layers against the probe's draw record (the per-quad check) ----

use std::collections::BTreeMap as Map;
use terraria_rs::unified_random::UnifiedRandom;
use trs_present::player_body::{body_call_order, body_fn, BodyDraw, BodyEnv, BodyRaw, BODY_LAYERS_NOT_PORTED, PARTIAL_LAYERS};
use trs_present::player_colour::Rgba;
use trs_present::player_quad::Quad;

/// One vertex of a recorded quad: the bits of x, y, z, the colour bytes, and the bits of u and v.
#[derive(Clone, Debug, PartialEq)]
struct RecVertex {
    pos: [u32; 3],
    color: [u8; 4],
    uv: [u32; 2],
}

/// One `buf` line of the record: the layer that added it, its index in that layer's cache, the texture and its size, and
/// its four vertices.
#[derive(Clone, Debug)]
struct RecQuad {
    layer: String,
    k: usize,
    tex: String,
    w: i32,
    h: i32,
    /// The quad's shader id (`DrawData.shader`, the record's "sh").
    sh: i32,
    v: [RecVertex; 4],
}

/// The record of the probe: the quads of each state (by its label) and the size of every texture named in it.
#[derive(Default)]
struct RecordData {
    by_label: Map<String, Vec<RecQuad>>,
    sizes: Map<String, (i32, i32)>,
    /// `{"proj31":{"start":N}}`: the draw cache count at the call of DrawPlayer_31_ProjectileOverArm, per state (7e7-m).
    proj31: Map<String, i32>,
}

fn json_field<'a>(line: &'a str, key: &str) -> &'a str {
    let i = line.find(key).unwrap_or_else(|| panic!("record key {key} missing")) + key.len();
    let rest = &line[i..];
    let end = rest.find(|c: char| c == ',' || c == '}' || c == '"').unwrap_or(rest.len());
    &rest[..end]
}

fn json_string<'a>(line: &'a str, key: &str) -> &'a str {
    let i = line.find(key).unwrap_or_else(|| panic!("record key {key} missing")) + key.len();
    let rest = &line[i..];
    &rest[..rest.find('"').unwrap_or(rest.len())]
}

/// Reads `player-record-<label>.jsonl`: `{"mark":"player <label>"}` then one `{"buf":{...}}` line per quad.
fn load_record(path: &str) -> RecordData {
    let text = fs::read_to_string(path).expect("read record");
    let mut data = RecordData::default();
    let mut label = String::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("{\"mark\":\"player ") {
            label = rest.trim_end_matches("\"}").to_string();
        } else if let Some(rest) = line.strip_prefix("{\"proj31\":{\"start\":") {
            data.proj31.insert(label.clone(), rest.trim_end_matches("}}").parse().expect("proj31 start"));
        } else if line.starts_with("{\"buf\":{") {
            let layer = json_string(line, "\"layer\":\"").to_string();
            let k: usize = json_field(line, "\"k\":").parse().expect("k");
            let tex = json_string(line, "\"tex\":\"").replace("\\\\", "\\");
            let w: i32 = json_field(line, "\"w\":").parse().expect("w");
            let h: i32 = json_field(line, "\"h\":").parse().expect("h");
            let sh: i32 = json_field(line, "\"sh\":").parse().expect("sh");
            // The vertex array: 4 vertices of 9 tokens (x, y, z hex; r, g, b, a decimal; u, v hex), then "]]}}".
            let vstart = line.find("\"v\":[").expect("v") + 5;
            let body = line[vstart..].trim_end_matches('}');
            let tokens: Vec<&str> = body.split(|c| c == '[' || c == ']' || c == ',').filter(|t| !t.is_empty()).collect();
            assert_eq!(tokens.len(), 36, "record vertices in {label}/{layer}");
            let hex = |t: &str| u32::from_str_radix(t, 16).expect("hex bits");
            let dec = |t: &str| t.parse::<u8>().expect("colour byte");
            let mut v = Vec::with_capacity(4);
            for n in 0..4 {
                let t = &tokens[n * 9..n * 9 + 9];
                v.push(RecVertex {
                    pos: [hex(t[0]), hex(t[1]), hex(t[2])],
                    color: [dec(t[3]), dec(t[4]), dec(t[5]), dec(t[6])],
                    uv: [hex(t[7]), hex(t[8])],
                });
            }
            data.sizes.insert(tex.clone(), (w, h));
            data.by_label.entry(label.clone()).or_default().push(RecQuad {
                layer,
                k,
                tex,
                w,
                h,
                sh,
                v: [v[0].clone(), v[1].clone(), v[2].clone(), v[3].clone()],
            });
        }
    }
    data
}

/// The outcome of one state's body check.
enum BodyOutcome {
    /// Every compared layer matches, and the state reached no unported path.
    Pass { layers: Vec<(String, usize, usize)> },
    /// A compared layer differs (the detail is the first mismatch).
    Fail { layers: Vec<(String, usize, usize)>, detail: String },
    /// The state reaches a path that is not ported (the reasons); not comparable.
    NotComparable { reasons: Vec<&'static str>, layers: Vec<(String, usize, usize)> },
    /// The record has no quads for this label.
    NoRecord,
}

fn input_bool(m: &Kv, k: &str) -> bool {
    int(m, k) != 0
}

/// The reason a not-ported layer's state is not comparable.
fn port_missing_reason(name: &str) -> &'static str {
    match name {
        "DrawPlayer_13_ArmorBackCoat" => "13_ArmorBackCoat not ported",
        "DrawPlayer_15_SkinLongCoat" => "15_SkinLongCoat not ported",
        "DrawPlayer_16_ArmorLongCoat" => "16_ArmorLongCoat not ported",
        "DrawPlayer_28_ArmOverItem" => "28_ArmOverItem not ported",
        _ => "body layer not ported",
    }
}

/// The screen position the probe draws with (`screenPosition = new Vector2(6000f, 4500f)`, DrawRecordProbe.cs 567).
const PROBE_SCREEN: [f32; 2] = [6000.0, 4500.0];
/// The shampoo layer's call name (PlayerDrawLayers.cs 398).
const SHAMPOO_LAYER: &str = "DrawPlayer_07_LeinforsHairShampoo";

fn quad_bits_equal(port: &Quad, rec: &RecQuad) -> Result<(), String> {
    if port.tex != rec.tex || port.w != rec.w || port.h != rec.h {
        return Err(format!("texture {} {}x{} vs record {} {}x{}", port.tex, port.w, port.h, rec.tex, rec.w, rec.h));
    }
    for (i, (pv, rv)) in port.v.iter().zip(rec.v.iter()).enumerate() {
        let pos = [pv.pos[0].to_bits(), pv.pos[1].to_bits(), pv.pos[2].to_bits()];
        let color = [pv.color.r, pv.color.g, pv.color.b, pv.color.a];
        let uv = [pv.uv[0].to_bits(), pv.uv[1].to_bits()];
        if pos != rv.pos || color != rv.color || uv != rv.uv {
            return Err(format!("vertex {i}: pos {pos:08x?} colour {color:?} uv {uv:08x?} vs record {:08x?} {:?} {:08x?}", rv.pos, rv.color, rv.uv));
        }
    }
    Ok(())
}

/// The face sub-draw of `DrawPlayer_21_Head` by texture (7e4-a): the skin, eye whites, eyes and eyelid of the skin sheet
/// (Players[skin, 0|1|2|15]), the darkness sheet (Extra_67) and the face sheets (Acc_Face_k).
fn is_face_tex(tex: &str) -> bool {
    if tex == "Images/Extra_67" || tex.starts_with("Images/Acc_Face_") {
        return true;
    }
    if let Some(rest) = tex.strip_prefix("Images/Player_") {
        if let Some((skin, k)) = rest.rsplit_once('_') {
            return skin.chars().all(|c| c.is_ascii_digit()) && matches!(k, "0" | "1" | "2" | "15");
        }
    }
    false
}

/// The hair sub-draw of `DrawPlayer_21_Head` by texture (7e4-b): Players' hair (Player_Hair_k) and the hat hair (Player_HairAlt_k).
fn is_hair_tex(tex: &str) -> bool {
    tex.starts_with("Images/Player_Hair_") || tex.starts_with("Images/Player_HairAlt_")
}

/// The armour sub-draw of `DrawPlayer_21_Head` (7e4-c): the head armour sheets (Armor_Head_k).
fn is_armour_tex(tex: &str) -> bool {
    tex.starts_with("Images/Armor_Head_")
}

/// The glow sub-draw of `DrawPlayer_21_Head` (7e4-c): the head glow masks (Glow_k).
fn is_glow_tex(tex: &str) -> bool {
    tex.starts_with("Images/Glow_")
}

/// The extra-overlay sub-draw of `DrawPlayer_21_Head` (7e4-d3/d4): the overlay sheets Extra_k (not the darkness sheet
/// Extra_67, which is the face's) and the jack-o-lantern hat and flames (JackHat).
fn is_extra_tex(tex: &str) -> bool {
    (tex.starts_with("Images/Extra_") && tex != "Images/Extra_67") || tex == "Images/JackHat"
}

/// Plan 69 (7e8-s3): the probe's shampoo dust (`[draw-dust-n]` and `[draw-dust]` lines of the sweep log, per state).
#[derive(Default)]
struct DustRecs {
    /// `[draw-light] player <label> top=.. topVec=.. topBytes=.. mount=.. mountVec=.. mountWhite=.. mountMaroon=..` (plan 69, 7e8-s4).
    light: BTreeMap<String, Kv>,
    /// `[draw-dust-n] player <label> n=<count> base=<x bits>:<y bits>`: the layer ran; `base` is the world Position it used.
    n: BTreeMap<String, Kv>,
    /// `[draw-dust] player <label> idx=...`, in the layer's cache order.
    lines: BTreeMap<String, Vec<Kv>>,
}

fn load_dust(text: &str) -> DustRecs {
    let mut d = DustRecs::default();
    for line in text.lines() {
        if line.starts_with("[draw-dust-n] player ") {
            if let Some((l, kv)) = parse_line(line) {
                d.n.insert(l, kv);
            }
        } else if line.starts_with("[draw-light] player ") {
            if let Some((l, kv)) = parse_line(line) {
                d.light.insert(l, kv);
            }
        } else if line.starts_with("[draw-hairlight] player ") {
            // Plan 69, 7g3 g item 2: the hair dye 2863's sample, merged into the label's light record.
            if let Some((l, kv)) = parse_line(line) {
                d.light.entry(l).or_default().extend(kv);
            }
        } else if line.starts_with("[draw-dust] player ") {
            if let Some((l, kv)) = parse_line(line) {
                d.lines.entry(l).or_default().push(kv);
            }
        }
    }
    d
}

/// `x:y` of two printed float bit patterns (signed decimal, as the probe's `FloatBitsPair` prints them).
fn bits_colon(s: &str) -> (i32, i32) {
    let (a, b) = s.split_once(':').expect("x:y bits");
    (a.parse::<i64>().expect("x bits") as i32, b.parse::<i64>().expect("y bits") as i32)
}

/// `x:y` of two decimal integers (the probe's tile of a `[draw-light]` sample).
fn tile_of(m: &Kv, k: &str) -> (i32, i32) {
    bits_colon(m.get(k).unwrap_or_else(|| panic!("light key {k} missing")))
}

/// The light the layers read in one state (plan 69, 7e8-s4): the probe's raw engine vectors at the two sample tiles, the
/// eyebrella's tile (`topVec`) and the mounted centre's tile (`mountVec`). Any other tile reads zero. `None` when the state
/// has no `[draw-light]` line (the layers then record that they have no sample).
fn light_fn_of(kv: Option<&Kv>) -> Option<Box<dyn Fn(i32, i32) -> [f32; 3]>> {
    let k = kv?;
    let (top, top_v) = (tile_of(k, "top"), vec3(k, "topVec"));
    let (mt, mt_v) = (tile_of(k, "mount"), vec3(k, "mountVec"));
    let mut samples = vec![(top, top_v), (mt, mt_v)];
    // The hair dye 2863's tile (7g3 g item 2), when the state has a `[draw-hairlight]` sample.
    if k.contains_key("hairVec") {
        samples.push((tile_of(k, "hair"), vec3(k, "hairVec")));
    }
    Some(Box::new(move |x, y| samples.iter().find(|(t, _)| *t == (x, y)).map_or([0.0; 3], |(_, v)| *v)))
}

/// Plan 69, 7g3 g item 2: the hair dye 2863's colour as the client computes it (`hair_dye::lit_colour`, the sample from the
/// probe's `[draw-hairlight]` record, the raw hair colour `hairRaw`), packed as `hairColorIn` is. `None` for any other dye.
fn hair_2863_colour(input: &Kv, light: Option<&Kv>) -> Option<u32> {
    let kv = light?;
    if int(input, "hairDye") != 11 || !kv.contains_key("hairVec") {
        return None;
    }
    let raw = Rgba::from_packed(kv.get("hairRaw")?.parse::<u32>().ok()?);
    let lf = light_fn_of(Some(kv))?;
    let inp = trs_present::hair_dye::HairInputs {
        hair_color: raw,
        position: [float(kv, "hairX"), float(kv, "hairY")],
        width: int(kv, "hairW"),
        height: int(kv, "hairH"),
        ..trs_present::hair_dye::HairInputs::default()
    };
    let c = trs_present::hair_dye::lit_colour(2863, &inp, Some(lf.as_ref()))?;
    Some(u32::from_le_bytes([c.r, c.g, c.b, c.a]))
}

/// The world's stand-in for the shampoo dust's `NewDust`: no tiles, white light, no entities (the type-204 spawn reads none).
struct DustStandIn;

impl DustWorld for DustStandIn {
    fn max_tiles_x(&self) -> i32 {
        8400
    }
    fn max_tiles_y(&self) -> i32 {
        2400
    }
    fn tile(&self, _x: i32, _y: i32) -> Option<TileFlags> {
        None
    }
    fn light_color(&self, _x: i32, _y: i32) -> DColor {
        DColor::new(255, 255, 255, 255)
    }
    fn my_player(&self) -> usize {
        0
    }
    fn player(&self, _i: usize) -> PlayerView {
        PlayerView::default()
    }
    fn projectile(&self, _i: usize) -> ProjectileView {
        ProjectileView::default()
    }
    fn npc(&self, _i: usize) -> NpcView {
        NpcView::default()
    }
    fn add_light(&mut self, _i: i32, _j: i32, _r: f32, _g: f32, _b: f32) {}
    fn add_light_torch(&mut self, _i: i32, _j: i32, _torch_id: i32, _amount: f32) {}
}

/// The `BodyDust` of one state: a fresh `Main.dust` (6000 slots), the screen of the probe (6000, 4500; 800 x 600) and the stand-in world.
struct ShampooDustSink {
    pool: DustPool,
    env: DustEnv,
    world: DustStandIn,
}

impl ShampooDustSink {
    fn new() -> Self {
        Self {
            pool: DustPool::new(6000),
            env: DustEnv {
                game_menu: false,
                game_paused: false,
                generating_world: false,
                server: false,
                screen_position: DVec2::new(PROBE_SCREEN[0], PROBE_SCREEN[1]),
                screen_width: 800,
                screen_height: 600,
                max_dust_to_draw: 6000,
                child_safety_enabled: false,
                sandstorm_visuals: false,
            },
            world: DustStandIn,
        }
    }
}

impl BodyDust for ShampooDustSink {
    fn new_dust(&mut self, s: Spawn, rng: &mut UnifiedRandom) -> usize {
        trs_present::dust::new_dust(&mut self.pool, &self.env, &mut self.world, rng, s)
    }
    fn dust(&mut self, i: usize) -> &mut Dust {
        &mut self.pool.dust[i]
    }
}

/// One spawned shampoo dust against the probe's line: every field the probe prints (float bits compared exactly).
fn shampoo_dust_eq(i: usize, d: &Dust, slot: usize, line: &Kv) -> Result<(), String> {
    let bad = |f: &str| Err(format!("dust {i} {f} differs"));
    if int(line, "idx") != slot as i32 {
        return bad("idx");
    }
    if int(line, "type") != d.kind {
        return bad("type");
    }
    let (px, py) = bits_colon(line.get("pos").map(String::as_str).unwrap_or(""));
    if (d.position.x.to_bits() as i32, d.position.y.to_bits() as i32) != (px, py) {
        return bad("pos");
    }
    let (vx, vy) = bits_colon(line.get("vel").map(String::as_str).unwrap_or(""));
    if (d.velocity.x.to_bits() as i32, d.velocity.y.to_bits() as i32) != (vx, vy) {
        return bad("vel");
    }
    let hex = |k: &str| u32::from_str_radix(line.get(k).map(String::as_str).unwrap_or("x"), 16).unwrap_or(u32::MAX);
    if hex("scale") != d.scale.to_bits() {
        return bad("scale");
    }
    if hex("fadeIn") != d.fade_in.to_bits() {
        return bad("fadeIn");
    }
    if int(line, "alpha") != d.alpha {
        return bad("alpha");
    }
    let packed = (d.color.r as u32) | (d.color.g as u32) << 8 | (d.color.b as u32) << 16 | (d.color.a as u32) << 24;
    if line.get("color").and_then(|c| c.parse::<u64>().ok()) != Some(packed as u64) {
        return bad("color");
    }
    if (line.get("noLight").map(String::as_str) == Some("1")) != d.no_light {
        return bad("noLight");
    }
    let shader = match d.shader {
        None => -1i64,
        Some(id) => id as i64,
    };
    if line.get("shader").and_then(|c| c.parse::<i64>().ok()) != Some(shader) {
        return bad("shader");
    }
    Ok(())
}

fn body_check(label: &str, input: &Kv, pin: &PlayerDrawInput, draw: &Kv, rec: &RecordData, dust: &DustRecs) -> BodyOutcome {
    let Some(recs) = rec.by_label.get(label) else { return BodyOutcome::NoRecord };
    let Ok(front) = boring_setup_front(pin) else { return BodyOutcome::NotComparable { reasons: vec!["front section unported"], layers: Vec::new() } };
    let ci = build_colour_input(input);
    let width = int(input, "width");
    let height = int(input, "height");
    let args = ColourArgs {
        position: front.position,
        width,
        height,
        shadow: front.shadow,
        head: int(input, "head"),
        body: int(input, "body"),
        legs: int(input, "legs"),
        hide_entire_player: front.hide_entire_player,
        hide_except_helmets: front.hide_except_helmets,
    };
    let Ok(colours) = colours(&ci, &args) else { return BodyOutcome::NotComparable { reasons: vec!["colours unported"], layers: Vec::new() } };
    let bits = |m: &Kv, k: &str| {
        let (x, y) = bits_pair(m, k);
        [f32::from_bits(x as u32), f32::from_bits(y as u32)]
    };
    let hex = |m: &Kv, k: &str| {
        let v = m.get(k).unwrap_or_else(|| panic!("draw key {k} missing"));
        f32::from_bits(u32::from_str_radix(v, 16).expect("hex bits"))
    };
    let mut under = Rgba::from_packed(ci.under_shirt_color);
    under.a = 180;
    let raw = BodyRaw {
        leg_frame: rect(draw, "legFrame"),
        body_position: bits(draw, "bodyPositionBits"),
        leg_position: bits(draw, "legPositionBits"),
        body_rotation: hex(draw, "bodyRotationBits"),
        leg_rotation: hex(draw, "legRotationBits"),
        shoe: int(input, "shoe"),
        balloon_front: int(input, "balloonFront"),
        invis: int(draw, "invis") != 0,
        dead: int(draw, "dead") != 0,
        has_floating_tube: int(draw, "hasFloatingTube") != 0,
        drawing_football: int(draw, "drawingFootball") != 0,
        misc_counter: int(draw, "miscCounter"),
        wings: int(draw, "wings"),
        wing_frame: int(draw, "wingFrame"),
        wings_always_animated: int(draw, "wingsAlways") != 0,
        grappling0: int(draw, "grap0"),
        velocity_x: f32::from_bits(int(draw, "velXBits") as u32),
        velocity_y: f32::from_bits(int(draw, "velYBits") as u32),
        owned_902: int(draw, "own902"),
        back_id: int(draw, "back"),
        backpack_id: int(draw, "backpack"),
        tail_id: int(draw, "tail"),
        front_id: int(draw, "front"),
        held_type: int(draw, "heldType"),
        balloon_id: int(draw, "balloon"),
        balloon_frame: 0,
        shield_id: int(draw, "shieldId"),
        shield_raised: int(draw, "shieldRaised") != 0,
        shield_parry: int(draw, "parry"),
        solar_shields: int(draw, "solarShields"),
        solar_pos0: [f32::from_bits(int(draw, "solarX") as u32), f32::from_bits(int(draw, "solarY") as u32)],
        mount_cart: int(draw, "cart") != 0,
        mount_active: int(draw, "mountActive") != 0,
        turtle_armor: int(draw, "turtle") != 0,
        mouse_text_color: mouse_text_via_snapshot(input),
        arkhalis_color: under,
        immune_alpha: ci.immune_alpha,
        shimmer_transparency: ci.shimmer_transparency,
        head_position: bits(draw, "headPositionBits"),
        head_rotation: hex(draw, "headRotationBits"),
        eye_frame: int(draw, "eyeFrame"),
        yoraiz0r_darkness: int(draw, "yoraiz0rDarkness") != 0,
        eff_head_type: [int(draw, "effHead0Type"), int(draw, "effHead10Type")],
        eff_head_stack: [int(draw, "effHead0Stack"), int(draw, "effHead10Stack")],
        baby_bird: int(draw, "babyBird") != 0,
        rabbit_order_frame: int(draw, "rabbitOrderFrame"),
        mount_frame: int(draw, "mountFrame"),
        display_doll: int(draw, "displayDoll") != 0,
        stealth: f32::from_bits(int(draw, "stealthBits") as u32),
        tv: trs_present::player_body::TvInputs {
            stat_life: int(draw, "tvStatLife"),
            stat_life_max: int(draw, "tvStatLifeMax"),
            wet: flag(draw, "tvWet"),
            zone_corrupt: flag(draw, "tvZoneCorrupt"),
            zone_crimson: flag(draw, "tvZoneCrimson"),
            zone_graveyard: flag(draw, "tvZoneGraveyard"),
            town_npcs: int(draw, "tvTownNpcs"),
            any_danger: flag(draw, "tvAnyDanger"),
            lantern_up: flag(draw, "tvLanternUp"),
            party_up: flag(draw, "tvPartyUp"),
        },
        item_flame_pos: flame_pos(draw),
        face_mask: int(draw, "faceMask"),
        face_flower: int(draw, "faceFlower"),
        neck: int(draw, "neck"),
        has_unicorn_horn: flag(draw, "hasUnicornHorn"),
        has_angel_halo: flag(draw, "hasAngelHalo"),
        player_position: [f32::from_bits(int(draw, "playerPosBits0") as u32), f32::from_bits(int(draw, "playerPosBits1") as u32)],
        adv_shadow_count: int(draw, "advShadowCount"),
        adv_shadow_pos: adv_shadow_pos(draw),
        c_head: int(draw, "cHead"),
        c_face: int(draw, "cFace"),
        c_face_head: int(draw, "cFaceHead"),
        c_face_mask: int(draw, "cFaceMask"),
        c_face_flower: int(draw, "cFaceFlower"),
        c_neck: int(draw, "cNeck"),
        c_unicorn_horn: int(draw, "cUnicornHorn"),
        c_angel_halo: int(draw, "cAngelHalo"),
        hair_dye_packed: { let hd = int(input, "hairDye"); if int(input, "head") == 0 && hd == 0 { 1 + 1000 } else { hd + 1000 } },
    };
    // The probe's `rand = new UnifiedRandom(seed)` of this state (DrawRecordProbe.cs 1497), read from the body line.
    let seed = int(draw, "randSeed");
    let mut rng = UnifiedRandom::new(seed);
    let sizes = &rec.sizes;
    let size = |name: &str| sizes.get(name).copied().unwrap_or((0, 0));
    // Main.GlobalTimeWrappedHourly of the probe (the float bits of the body line).
    let global_time = f32::from_bits(int(draw, "globalTimeBits") as u32);
    // Main.timeForVisualEffects of the probe (the double bits of the body line), the glitter's clock.
    let time_for_visual_effects = f64::from_bits(draw.get("timeForVisualEffectsBits").expect("timeForVisualEffectsBits").parse::<i64>().expect("tfve bits") as u64);
    let lf = light_fn_of(dust.light.get(label));
    let mut sink = ShampooDustSink::new();
    let mut env = BodyEnv { screen: PROBE_SCREEN, size: &size, rand: &mut rng, global_time, wind: f32::from_bits(int(draw, "windBits") as u32), liquid_alpha: liquid_alpha_of(input), time_for_visual_effects, mouse_text_color: mouse_text_via_snapshot(input), dust: Some(&mut sink as &mut dyn BodyDust), light: lf.as_deref(), lit_colours: false, extra: Default::default() };
    let mut b = BodyDraw::from_setup(pin, &front, &colours, &raw);
    let mut layers = Vec::new();
    let mut detail = String::new();
    // A state with records for a body layer that is not ported is not comparable (no pass by omission).
    let mut missing: Vec<&'static str> = Vec::new();
    let order = body_call_order(input_bool(input, "wearsRobe"), int(input, "body"));
    let mut extra: Vec<&'static str> = Vec::new();
    // A record layer the body order does not port is not comparable: no pass by omission.
    let mut seen_layers: Vec<&str> = Vec::new();
    for r in recs.iter() {
        if seen_layers.contains(&r.layer.as_str()) {
            continue;
        }
        seen_layers.push(r.layer.as_str());
        let partial = PARTIAL_LAYERS.contains(&r.layer.as_str());
        if !partial && !order.iter().any(|n| n.split('#').next() == Some(r.layer.as_str())) {
            if r.layer.is_empty() {
                extra.push("held projectile quads (drawn through DrawProjDirect, the 7d projectile path, not in the player cache)");
            } else {
                extra.push(Box::leak(format!("{} not ported", r.layer).into_boxed_str()));
            }
        }
    }
    // A partial layer (21_Head): only its face sub-draw is ported; any other record quad makes the state not comparable.
    for p in PARTIAL_LAYERS {
        if recs.iter().any(|r| r.layer == *p && !is_face_tex(&r.tex) && !is_hair_tex(&r.tex) && !is_armour_tex(&r.tex) && !is_glow_tex(&r.tex) && !is_extra_tex(&r.tex)) {
            extra.push(Box::leak(format!("{p} quads outside the face, hair, armour and glow sub-draws not ported").into_boxed_str()));
        }
    }
    for n in BODY_LAYERS_NOT_PORTED {
        if recs.iter().any(|r| r.layer == *n) {
            missing.push(n);
        }
    }
    // A layer called more than once (`DrawPlayer_27_HeldItem#1..#3`): the record names the layer without the suffix. Only the
    // call of the state's weapon draw order draws, so a call with no quads is skipped and the others compare to the record.
    let mut cum_layers: usize = 0;
    let mut occurrence_drew = false;
    let record_has_occurrence_layer = |base: &str| recs.iter().any(|r| r.layer == base);
    for name in order.iter().copied() {
        let Some(f) = body_fn(name) else { continue };
        if name.starts_with("bracket:") {
            b.layers_before = cum_layers;
            f(&mut b, &mut env);
            cum_layers += b.cache.len();
            continue;
        }
        let base: &str = name.split('#').next().unwrap_or(name);
        b.cache.clear();
        b.layers_before = cum_layers;
        // Plan 69 (7e8-s3): layer 07 spawns dust at the world Position (vanilla's drawinfo.Position, the probe's `base`, moved by
        // the torso bracket before it: base.y + torsoOffset). The draw's own Position is the screen-relative one, so it is swapped
        // for the call only. The dust is compared with the probe's `[draw-dust]` lines of the state.
        if name == SHAMPOO_LAYER {
            let saved = b.position;
            let base = dust.n.get(label).and_then(|kv| kv.get("base")).map(|v| bits_colon(v));
            match base {
                Some((x, y)) => b.position = [f32::from_bits(x as u32), f32::from_bits(y as u32) + b.torso_offset],
                None => extra.push("DrawPlayer_07 dust: no [draw-dust-n] record"),
            }
            f(&mut b, &mut env);
            b.position = saved;
            let want_lines: Vec<&Kv> = dust.lines.get(label).map(|v| v.iter().collect()).unwrap_or_default();
            let n_probe = dust.n.get(label).and_then(|kv| kv.get("n")).and_then(|v| v.parse::<usize>().ok());
            let sink_ref = env.dust.as_deref_mut().expect("the shampoo sink");
            let mut ok = n_probe == Some(b.dust_cache.len()) && want_lines.len() == b.dust_cache.len();
            let mut why = String::new();
            if !ok {
                why = format!("count port {} vs probe {:?}", b.dust_cache.len(), n_probe);
            } else {
                for (k, &slot) in b.dust_cache.iter().enumerate() {
                    let d = sink_ref.dust(slot).clone();
                    if let Err(e) = shampoo_dust_eq(k, &d, slot, want_lines[k]) {
                        ok = false;
                        why = e;
                        break;
                    }
                }
            }
            if !ok && detail.is_empty() {
                detail = format!("{label} {name} (dust) {why}");
            }
            layers.push((format!("{name} (dust)"), ok as usize, 1));
            cum_layers += b.cache.len();
            continue;
        }
        f(&mut b, &mut env);
        cum_layers += b.cache.len();
        let got: Vec<Quad> = b.cache.iter().filter_map(|d| d.quad()).collect();
        if name.contains('#') {
            if got.is_empty() {
                continue;
            }
            occurrence_drew = true;
        }
        // The port's shader id of each quad, in the same order (the shader rows below do not gate PASS).
        let got_sh_all: Vec<i32> = b.cache.iter().filter(|d| d.quad().is_some()).map(|d| d.shader).collect();
        // A partial layer compares each ported sub-draw on its own (face, hair); other layers compare all their quads.
        let partial = PARTIAL_LAYERS.contains(&name);
        let all: fn(&str) -> bool = |_| true;
        let subs: Vec<(&str, fn(&str) -> bool)> = if partial { vec![("face", is_face_tex), ("hair", is_hair_tex), ("armour", is_armour_tex), ("glow", is_glow_tex), ("extra", is_extra_tex)] } else { vec![("", all)] };
        for (sub, pred) in subs {
            let want: Vec<&RecQuad> = recs.iter().filter(|r| r.layer == base && pred(&r.tex)).collect();
            let got_sub: Vec<&Quad> = got.iter().filter(|g| pred(&g.tex)).collect();
            let got_sub_sh: Vec<i32> = got.iter().zip(got_sh_all.iter()).filter(|(g, _)| pred(&g.tex)).map(|(_, s)| *s).collect();
            let mut sh_ok = 0usize;
            // Plan 69, 7g3 f: both the record's packed id and the port's go through vanilla's SetShaderForData rule
            // (`player_dye::shader_id`, with the state's player.head and cHead) and the pass ids are compared.
            let (head, c_head) = (int(input, "head"), int(draw, "cHead"));
            let pass_of = |raw: i32| trs_present::player_dye::shader_id(raw, head, c_head);
            for (i, w) in want.iter().enumerate() {
                if got_sub_sh.get(i).map(|g| pass_of(*g)) == Some(pass_of(w.sh)) {
                    sh_ok += 1;
                } else {
                    // Plan 69, 7g3 g item 1: every unequal shader row is printed (state, layer, quad index, the port's and
                    // vanilla's raw shader ids, and the pass ids they map to). Never hidden: the rows are counted as FAIL in
                    // the shader group.
                    let got_raw = got_sub_sh.get(i).copied();
                    // Rows with no port quad are the missing-quad failures already reported by the body states.
                    if got_raw.is_some() { println!(
                        "SHROW state={label} layer={name} sub={} quad={} got_shader={:?} want_shader={} got_pass={:?} want_pass={:?} head={head} cHead={c_head} tex={}",
                        if sub.is_empty() { "-" } else { sub },
                        w.k,
                        got_raw,
                        w.sh,
                        got_raw.map(|g| pass_of(g)),
                        pass_of(w.sh),
                        w.tex
                    ); }
                    if std::env::var("LAYER_DEBUG").map_or(false, |l| l == name) {
                        eprintln!("SHDBG {label} {name} {sub} k={} port shader {:?} vs record {}", w.k, got_raw, w.sh);
                    }
                }
            }
            let name_label: String = if partial { format!("{name} ({sub})") } else { name.to_string() };
            let mut ok = 0usize;
            for (i, w) in want.iter().enumerate() {
                match got_sub.get(i) {
                    Some(g) => match quad_bits_equal(g, w) {
                        Ok(()) => ok += 1,
                        Err(e) => {
                            // LAYER_DEBUG=<layer call name>: every mismatch of that layer, with its state (diagnosis only).
                            if std::env::var("LAYER_DEBUG").map_or(false, |l| l == name) {
                                eprintln!("LAYERDBG {label} {name} k={} {e}", w.k);
                            }
                            if partial && sub != "face" && std::env::var("HAIR_DEBUG").is_ok() {
                                eprintln!("HAIR {label} k={} {e}", w.k);
                            }
                            if detail.is_empty() {
                                detail = format!("{label} {name} {sub} k={} {e}", w.k);
                            }
                        }
                    },
                    None => {
                        if detail.is_empty() {
                            detail = format!("{label} {name} {sub} k={} missing in port", w.k);
                        }
                    }
                }
            }
            if partial && sub != "face" && std::env::var("HAIR_DEBUG").is_ok() && got_sub.len() != want.len() {
                eprintln!("HAIRCOUNT {label} got={} want={} recs={:?}", got_sub.len(), want.len(), want.iter().map(|w| (w.tex.clone(), w.k, w.w, w.h)).collect::<Vec<_>>());
            }
            if got_sub.len() != want.len() && detail.is_empty() {
                detail = format!("{label} {name} {sub} port quads {} vs record {}", got_sub.len(), want.len());
            }
            layers.push((name_label.clone(), ok, want.len().max(got_sub.len())));
            layers.push((format!("{name_label} (shader)"), sh_ok, want.len().max(got_sub.len())));
        }
    }
    // Held item quads in the record while no call of the layer drew: a failure, never a pass by omission.
    if record_has_occurrence_layer("DrawPlayer_27_HeldItem") && !occurrence_drew {
        if detail.is_empty() {
            detail = format!("{label} DrawPlayer_27_HeldItem quads in the record, none in the port");
        }
        layers.push(("DrawPlayer_27_HeldItem (no call drew)".to_string(), 0, 1));
    }
    // DrawPlayer_31_ProjectileOverArm (7e7-m): the port's projectileDrawPosition against vanilla's, which is the draw cache count
    // at the call (the record's `proj31`) when the selected drawn projectile has drawLayer 8 and no shadow, -1 otherwise.
    {
        let held = pin.held_proj != -1;
        let expected = if held && pin.held_proj_draw_layer == 8 && b.shadow == 0f32 { rec.proj31.get(label).copied().unwrap_or(-2) } else { -1 };
        let ok = (b.projectile_draw_position == expected) as usize;
        layers.push(("DrawPlayer_31_ProjectileOverArm (index)".to_string(), ok, 1));
        if ok == 0 {
            return BodyOutcome::Fail { layers, detail: format!("{label} DrawPlayer_31 index port {} vs vanilla {expected}", b.projectile_draw_position) };
        }
    }
    if !missing.is_empty() {
        return BodyOutcome::NotComparable { reasons: missing.iter().map(|n| port_missing_reason(n)).chain(extra.iter().copied()).collect(), layers };
    }
    if !extra.is_empty() || !b.unported.is_empty() {
        let mut reasons = b.unported.clone();
        reasons.extend(extra.iter().copied());
        return BodyOutcome::NotComparable { reasons, layers };
    }
    if layers.iter().filter(|(n, _, _)| !n.ends_with("(shader)")).all(|(_, ok, total)| ok == total) {
        BodyOutcome::Pass { layers }
    } else {
        BodyOutcome::Fail { layers, detail }
    }
}

/// One quad of a head-only draw (the `seq` draw line of the recorder after a `headonly` mark).
#[derive(Clone, Debug)]
struct SeqQuad {
    tex: String,
    src: [i32; 4],
    dst: [f32; 2],
    rot: f32,
    origin: [f32; 2],
    scale: [f32; 2],
    color: [i32; 4],
    fx: u8,
}

/// The head-only inputs of one state (the `headonly` mark: hmo, hairU, skin, eye) and its quads in record order.
#[derive(Clone, Debug)]
struct HeadRec {
    hmo: i32,
    hair_u: Option<u32>,
    skin: u32,
    eye: u32,
    /// The player's headPosition and headRotation after the body draw (the probe's `hpx`, `hpy`, `hrot` bits).
    head_pos: Option<[f32; 2]>,
    head_rot: Option<f32>,
    quads: Vec<SeqQuad>,
}

fn json_arr<'a>(line: &'a str, key: &str) -> Vec<&'a str> {
    let i = line.find(key).unwrap_or_else(|| panic!("record key {key} missing")) + key.len();
    let rest = &line[i..];
    let end = rest.find(']').unwrap_or(rest.len());
    rest[1..end].split(',').collect()
}

/// Reads the `headonly` marks of the record and the `seq` lines after each mark.
fn load_head_only(path: &str) -> BTreeMap<String, HeadRec> {
    let text = fs::read_to_string(path).expect("read record");
    let mut out: BTreeMap<String, HeadRec> = BTreeMap::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("{\"mark\":\"headonly ") {
            let body = rest.trim_end_matches("\"}");
            let mut parts = body.split(' ');
            let label = parts.next().unwrap_or("").to_string();
            let mut rec = HeadRec { hmo: 0, hair_u: None, skin: 0, eye: 0, head_pos: None, head_rot: None, quads: Vec::new() };
            let (mut hpx, mut hpy): (Option<i32>, Option<i32>) = (None, None);
            for kv in parts {
                if let Some((k, v)) = kv.split_once('=') {
                    match k {
                        "hmo" => rec.hmo = v.parse().expect("hmo"),
                        "hairU" => rec.hair_u = Some(v.parse().expect("hairU")),
                        "skin" => rec.skin = v.parse().expect("skin"),
                        "eye" => rec.eye = v.parse().expect("eye"),
                        "hpx" => hpx = Some(v.parse::<i32>().expect("hpx")),
                        "hpy" => hpy = Some(v.parse::<i32>().expect("hpy")),
                        "hrot" => rec.head_rot = Some(f32::from_bits(v.parse::<i32>().expect("hrot") as u32)),
                        _ => {}
                    }
                }
            }
            if let (Some(x), Some(y)) = (hpx, hpy) {
                rec.head_pos = Some([f32::from_bits(x as u32), f32::from_bits(y as u32)]);
            }
            out.insert(label.clone(), rec);
            cur = Some(label);
        } else if line.starts_with("{\"mark\":") {
            cur = None;
        } else if line.starts_with("{\"seq\":") {
            let Some(label) = cur.clone() else { continue };
            let tex = json_string(line, "\"tex\":\"").to_string();
            let src: Vec<i32> = json_arr(line, "\"src\":").iter().map(|x| x.parse().expect("src")).collect();
            let dst: Vec<f32> = json_arr(line, "\"dst\":").iter().map(|x| x.parse().expect("dst")).collect();
            let origin: Vec<f32> = json_arr(line, "\"origin\":").iter().map(|x| x.parse().expect("origin")).collect();
            let scale: Vec<f32> = json_arr(line, "\"scale\":").iter().map(|x| x.parse().expect("scale")).collect();
            let color: Vec<i32> = json_arr(line, "\"color\":").iter().map(|x| x.parse().expect("color")).collect();
            let rot: f32 = json_field(line, "\"rot\":").parse().expect("rot");
            let fx: u8 = json_field(line, "\"fx\":").parse().expect("fx");
            let q = SeqQuad {
                tex,
                src: [src[0], src[1], src[2], src[3]],
                dst: [dst[0], dst[1]],
                rot,
                origin: [origin[0], origin[1]],
                scale: [scale[0], scale[1]],
                color: [color[0], color[1], color[2], color[3]],
                fx,
            };
            out.get_mut(&label).expect("seq after headonly mark").quads.push(q);
        }
    }
    out
}

/// Compares one port quad with one record `seq` quad: texture, source, position, colour, rotation, origin, scale, effect.
fn head_quad_eq(d: &trs_present::player_quad::DrawData, r: &SeqQuad) -> Result<(), String> {
    let name = d.texture.as_ref().map(|t| t.name.clone()).unwrap_or_default();
    if name != r.tex {
        return Err(format!("tex {name} vs {}", r.tex));
    }
    if d.source != Some(r.src) {
        return Err(format!("src {:?} vs {:?}", d.source, r.src));
    }
    if d.position != r.dst {
        return Err(format!("dst {:?} vs {:?}", d.position, r.dst));
    }
    let c = [d.color.r as i32, d.color.g as i32, d.color.b as i32, d.color.a as i32];
    if c != r.color {
        return Err(format!("color {c:?} vs {:?}", r.color));
    }
    if d.rotation != r.rot {
        return Err(format!("rot {} vs {}", d.rotation, r.rot));
    }
    if d.origin != r.origin {
        return Err(format!("origin {:?} vs {:?}", d.origin, r.origin));
    }
    if d.scale != r.scale {
        return Err(format!("scale {:?} vs {:?}", d.scale, r.scale));
    }
    if d.effect != r.fx {
        return Err(format!("effect {} vs {}", d.effect, r.fx));
    }
    Ok(())
}

/// Plan 69 (7e4-g): the head-only draw (`PlayerDrawHeadLayers` 00-08 on `BoringSetup`) against the `headonly` record of the
/// state: the quads in order; the layers are counted on the port side (the record has no layer tag).
fn head_only_check(label: &str, input: &Kv, pin: &PlayerDrawInput, draw: &Kv, rec: &RecordData, head: &HeadRec, light: Option<&Kv>) -> BodyOutcome {
    let Ok(front) = boring_setup_front(pin) else { return BodyOutcome::NotComparable { reasons: vec!["front section unported"], layers: Vec::new() } };
    let ci = build_colour_input(input);
    let width = int(input, "width");
    let height = int(input, "height");
    let args = ColourArgs {
        position: front.position,
        width,
        height,
        shadow: front.shadow,
        head: int(input, "head"),
        body: int(input, "body"),
        legs: int(input, "legs"),
        hide_entire_player: front.hide_entire_player,
        hide_except_helmets: front.hide_except_helmets,
    };
    let Ok(colours) = colours(&ci, &args) else { return BodyOutcome::NotComparable { reasons: vec!["colours unported"], layers: Vec::new() } };
    let bits = |m: &Kv, k: &str| {
        let (x, y) = bits_pair(m, k);
        [f32::from_bits(x as u32), f32::from_bits(y as u32)]
    };
    let hex = |m: &Kv, k: &str| {
        let v = m.get(k).unwrap_or_else(|| panic!("draw key {k} missing"));
        f32::from_bits(u32::from_str_radix(v, 16).expect("hex bits"))
    };
    let mut under = Rgba::from_packed(ci.under_shirt_color);
    under.a = 180;
    let raw = BodyRaw {
        leg_frame: rect(draw, "legFrame"),
        body_position: bits(draw, "bodyPositionBits"),
        leg_position: bits(draw, "legPositionBits"),
        body_rotation: hex(draw, "bodyRotationBits"),
        leg_rotation: hex(draw, "legRotationBits"),
        shoe: int(input, "shoe"),
        balloon_front: int(input, "balloonFront"),
        invis: int(draw, "invis") != 0,
        dead: int(draw, "dead") != 0,
        has_floating_tube: int(draw, "hasFloatingTube") != 0,
        drawing_football: int(draw, "drawingFootball") != 0,
        misc_counter: int(draw, "miscCounter"),
        wings: int(draw, "wings"),
        wing_frame: int(draw, "wingFrame"),
        wings_always_animated: int(draw, "wingsAlways") != 0,
        grappling0: int(draw, "grap0"),
        velocity_x: f32::from_bits(int(draw, "velXBits") as u32),
        velocity_y: f32::from_bits(int(draw, "velYBits") as u32),
        owned_902: int(draw, "own902"),
        back_id: int(draw, "back"),
        backpack_id: int(draw, "backpack"),
        tail_id: int(draw, "tail"),
        front_id: int(draw, "front"),
        held_type: int(draw, "heldType"),
        balloon_id: int(draw, "balloon"),
        balloon_frame: 0,
        shield_id: int(draw, "shieldId"),
        shield_raised: int(draw, "shieldRaised") != 0,
        shield_parry: int(draw, "parry"),
        solar_shields: int(draw, "solarShields"),
        solar_pos0: [f32::from_bits(int(draw, "solarX") as u32), f32::from_bits(int(draw, "solarY") as u32)],
        mount_cart: int(draw, "cart") != 0,
        mount_active: int(draw, "mountActive") != 0,
        turtle_armor: int(draw, "turtle") != 0,
        mouse_text_color: mouse_text_via_snapshot(input),
        arkhalis_color: under,
        immune_alpha: ci.immune_alpha,
        shimmer_transparency: ci.shimmer_transparency,
        head_position: bits(draw, "headPositionBits"),
        head_rotation: hex(draw, "headRotationBits"),
        eye_frame: int(draw, "eyeFrame"),
        yoraiz0r_darkness: int(draw, "yoraiz0rDarkness") != 0,
        eff_head_type: [int(draw, "effHead0Type"), int(draw, "effHead10Type")],
        eff_head_stack: [int(draw, "effHead0Stack"), int(draw, "effHead10Stack")],
        baby_bird: int(draw, "babyBird") != 0,
        rabbit_order_frame: int(draw, "rabbitOrderFrame"),
        mount_frame: int(draw, "mountFrame"),
        display_doll: int(draw, "displayDoll") != 0,
        stealth: f32::from_bits(int(draw, "stealthBits") as u32),
        tv: trs_present::player_body::TvInputs {
            stat_life: int(draw, "tvStatLife"),
            stat_life_max: int(draw, "tvStatLifeMax"),
            wet: flag(draw, "tvWet"),
            zone_corrupt: flag(draw, "tvZoneCorrupt"),
            zone_crimson: flag(draw, "tvZoneCrimson"),
            zone_graveyard: flag(draw, "tvZoneGraveyard"),
            town_npcs: int(draw, "tvTownNpcs"),
            any_danger: flag(draw, "tvAnyDanger"),
            lantern_up: flag(draw, "tvLanternUp"),
            party_up: flag(draw, "tvPartyUp"),
        },
        item_flame_pos: flame_pos(draw),
        face_mask: int(draw, "faceMask"),
        face_flower: int(draw, "faceFlower"),
        neck: int(draw, "neck"),
        has_unicorn_horn: flag(draw, "hasUnicornHorn"),
        has_angel_halo: flag(draw, "hasAngelHalo"),
        player_position: [f32::from_bits(int(draw, "playerPosBits0") as u32), f32::from_bits(int(draw, "playerPosBits1") as u32)],
        adv_shadow_count: int(draw, "advShadowCount"),
        adv_shadow_pos: adv_shadow_pos(draw),
        c_head: int(draw, "cHead"),
        c_face: int(draw, "cFace"),
        c_face_head: int(draw, "cFaceHead"),
        c_face_mask: int(draw, "cFaceMask"),
        c_face_flower: int(draw, "cFaceFlower"),
        c_neck: int(draw, "cNeck"),
        c_unicorn_horn: int(draw, "cUnicornHorn"),
        c_angel_halo: int(draw, "cAngelHalo"),
        hair_dye_packed: { let hd = int(input, "hairDye"); if int(input, "head") == 0 && hd == 0 { 1 + 1000 } else { hd + 1000 } },
    };
    // The probe's `rand = new UnifiedRandom(seed)` of this state (DrawRecordProbe.cs 1497), read from the body line.
    let seed = int(draw, "randSeed");
    let mut rng = UnifiedRandom::new(seed);
    let sizes = &rec.sizes;
    let size = |name: &str| sizes.get(name).copied().unwrap_or((0, 0));
    // Main.GlobalTimeWrappedHourly of the probe (the float bits of the body line).
    let global_time = f32::from_bits(int(draw, "globalTimeBits") as u32);
    // Main.timeForVisualEffects of the probe (the double bits of the body line), the glitter's clock.
    let time_for_visual_effects = f64::from_bits(draw.get("timeForVisualEffectsBits").expect("timeForVisualEffectsBits").parse::<i64>().expect("tfve bits") as u64);
    let lf = light_fn_of(light);
    let mut env = BodyEnv { screen: PROBE_SCREEN, size: &size, rand: &mut rng, global_time, wind: f32::from_bits(int(draw, "windBits") as u32), liquid_alpha: liquid_alpha_of(input), time_for_visual_effects, mouse_text_color: mouse_text_via_snapshot(input), dust: None, light: lf.as_deref(), lit_colours: false, extra: Default::default() };
    let mut b = BodyDraw::from_setup(pin, &front, &colours, &raw);
    if let Some(hp) = head.head_pos {
        b.head_position = hp;
    }
    if let Some(hr) = head.head_rot {
        b.head_rotation = hr;
    }
    let inp = trs_present::player_head_only::HeadOnlyInputs {
        // The probe's head-only draw position (DrawRecordProbe.cs: pos = (400, 300) for the player states).
        x: 400.0,
        y: 300.0,
        height_map_offset: head.hmo as f32,
        skin: Rgba::from_packed(head.skin),
        eye: Rgba::from_packed(head.eye),
        hair_unlit: head.hair_u.map(Rgba::from_packed),
    };
    let out = trs_present::player_head_only::head_only(&b, &env, &inp);
    let mut layers: Map<String, (usize, usize)> = Map::new();
    let mut detail: Option<String> = None;
    for (i, q) in out.quads.iter().enumerate() {
        let e = layers.entry(q.layer.to_string()).or_default();
        e.1 += 1;
        match head.quads.get(i) {
            None => {
                detail.get_or_insert(format!("port quad {i} ({}) has no record quad", q.layer));
            }
            Some(r) => match head_quad_eq(&q.draw, r) {
                Ok(()) => e.0 += 1,
                Err(why) => {
                    detail.get_or_insert(format!("quad {i} ({}): {why}", q.layer));
                }
            },
        }
    }
    let extra = head.quads.len().saturating_sub(out.quads.len());
    if extra > 0 {
        detail.get_or_insert(format!("record has {extra} extra quads"));
    }
    let layers: Vec<(String, usize, usize)> = layers.into_iter().map(|(k, (a, t))| (k, a, t)).collect();
    if !out.unported.is_empty() {
        return BodyOutcome::NotComparable { reasons: out.unported.clone(), layers };
    }
    match detail {
        Some(d) => BodyOutcome::Fail { layers, detail: format!("{label}: {d}") },
        None => BodyOutcome::Pass { layers },
    }
}

/// The body results of all states, for the summary.
#[derive(Default)]
struct BodySummary {
    pass: usize,
    fail: usize,
    not_comparable: usize,
    no_record: usize,
    layers: Map<String, (usize, usize)>,
    fail_details: Vec<String>,
    reasons: Map<String, usize>,
    /// Not-comparable states: label, reasons, and their layer totals (kept apart: their quads are not compared).
    nc_states: Vec<(String, Vec<&'static str>, Vec<(String, usize, usize)>)>,
}

impl BodySummary {
    fn add(&mut self, label: &str, o: BodyOutcome) {
        let add_layers = |me: &mut Self, ls: &[(String, usize, usize)]| {
            for (n, ok, total) in ls {
                let e = me.layers.entry(n.clone()).or_default();
                e.0 += ok;
                e.1 += total;
            }
        };
        match o {
            BodyOutcome::Pass { layers } => {
                add_layers(self, &layers);
                self.pass += 1;
            }
            BodyOutcome::Fail { layers, detail } => {
                add_layers(self, &layers);
                self.fail += 1;
                self.fail_details.push(detail);
            }
            BodyOutcome::NotComparable { reasons, layers } => {
                self.not_comparable += 1;
                for r in &reasons {
                    *self.reasons.entry(r.to_string()).or_default() += 1;
                }
                self.nc_states.push((label.to_string(), reasons, layers));
            }
            BodyOutcome::NoRecord => self.no_record += 1,
        }
    }

    fn print(&self, tag: &str) {
        println!(
            "{tag} states={} pass={} fail={} not_comparable={} no_record={}",
            self.pass + self.fail + self.not_comparable + self.no_record,
            self.pass,
            self.fail,
            self.not_comparable,
            self.no_record
        );
        for (n, (ok, total)) in &self.layers {
            println!("{tag} layer {n}: quads equal {ok} of {total} (comparable states only)");
        }
        for (label, reasons, layers) in &self.nc_states {
            let q: Vec<String> = layers.iter().map(|(n, _, t)| format!("{n}={t}")).collect();
            println!("{tag} unported state {label}: {} | quads by layer: {}", reasons.join("; "), q.join(" "));
        }
        // The layers of the states whose only gap is the mount-54 eyelid (21_Head): that gap touches only 21_Head, so the
        // other layers compare there (no pass by omission: 21_Head itself is left out).
        let mut eyelid_layers: Map<String, (usize, usize)> = Map::new();
        for (_label, reasons, layers) in &self.nc_states {
            if reasons.iter().all(|r| r.starts_with("21_Head eyelid on mount 54")) {
                for (n, ok, t) in layers {
                    if n.starts_with("DrawPlayer_21_Head") {
                        continue;
                    }
                    let e = eyelid_layers.entry(n.clone()).or_default();
                    e.0 += ok;
                    e.1 += t;
                }
            }
        }
        for (n, (ok, total)) in &eyelid_layers {
            println!("{tag} layer {n} (states gapped only by the mount-54 eyelid): quads equal {ok} of {total}");
        }
        for (r, c) in &self.reasons {
            println!("{tag} not comparable: {r} in {c} states");
        }
        for d in self.fail_details.iter().take(12) {
            println!("{tag} FAIL {d}");
        }
    }
}


fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 && args.len() != 3 {
        eprintln!("usage: player_drawset_check <player-sweep.log> <status.json> [player-record.jsonl]");
        std::process::exit(2);
    }
    let text = fs::read_to_string(&args[0]).expect("read log");
    let dust_recs = load_dust(&text);
    // Derivation check (plan 69, 7e8-s4): the port's Lighting.GetColor and GetColorClamped on the probe's raw vectors give the
    // engine's own Color bytes, printed by the probe.
    let (mut dv_ok, mut dv_n) = (0usize, 0usize);
    for kv in dust_recs.light.values() {
        let bytes = |k: &str| -> [u8; 4] {
            let v: Vec<u8> = kv[k].split(':').map(|x| x.parse().expect("byte")).collect();
            [v[0], v[1], v[2], v[3]]
        };
        let to = |c: Rgba| [c.r, c.g, c.b, c.a];
        let top = to(trs_present::player_colour::lighting_get_color(vec3(kv, "topVec")));
        let mw = to(trs_present::player_colour::color_clamped(vec3(kv, "mountVec"), trs_present::player_colour::WHITE));
        let mm = to(trs_present::player_colour::color_clamped(vec3(kv, "mountVec"), Rgba { r: 158, g: 92, b: 67, a: 255 }));
        dv_n += 3;
        dv_ok += usize::from(top == bytes("topBytes")) + usize::from(mw == bytes("mountWhite")) + usize::from(mm == bytes("mountMaroon"));
        if kv.contains_key("hairVec") {
            dv_n += 1;
            dv_ok += usize::from(to(trs_present::player_colour::lighting_get_color(vec3(kv, "hairVec"))) == bytes("hairBytes"));
        }
    }
    println!("light derivation (lighting_get_color, color_clamped vs the probe's Color bytes): equal {dv_ok} of {dv_n}");
    let mut inputs: BTreeMap<String, Kv> = BTreeMap::new();
    let mut draws: BTreeMap<String, Kv> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with("[draw-input] player ") {
            if let Some((label, kv)) = parse_line(line) {
                order.push(label.clone());
                inputs.entry(label).or_default().extend(kv);
            }
        } else if line.starts_with("[draw-misc] player ") {
            // The carpet, stool, pulley and debuff inputs of the same state (plan 69, 7e6-b): merged into the state's inputs.
            if let Some((label, kv)) = parse_line(line) {
                inputs.entry(label).or_default().extend(kv);
            }
        } else if line.starts_with("[draw-mount] player ") {
            // The mount draw's inputs of the same state (plan 69, 7e6-c3): merged into the state's inputs.
            if let Some((label, kv)) = parse_line(line) {
                inputs.entry(label).or_default().extend(kv);
            }
        } else if line.starts_with("[draw-held] player ") {
            // The held item layer's inputs of the same state (plan 69, 7e6-a): merged into the state's inputs.
            if let Some((label, kv)) = parse_line(line) {
                inputs.entry(label).or_default().extend(kv);
            }
        } else if line.starts_with("[draw-set] player ") {
            if let Some((label, kv)) = parse_line(line) {
                draws.insert(label, kv);
            }
        } else if line.starts_with("[draw-loc] player ") {
            // The item location and hide line of the same state (plan 69, 7e1 part 2b): merged into the state's draw keys.
            if let Some((label, kv)) = parse_line(line) {
                draws.entry(label).or_default().extend(kv);
            }
        } else if line.starts_with("[draw-body] player ") {
            // The body line of the same state (plan 69, 7e3): the frames, positions, rotations, flags and the seed of `Main.rand`.
            if let Some((label, kv)) = parse_line(line) {
                draws.entry(label).or_default().extend(kv);
            }
        } else if line.starts_with("[draw-color] player ") {
            // The colour line of the same state (plan 69, 7e1 part 2b): merged into the state's draw keys.
            if let Some((label, kv)) = parse_line(line) {
                draws.entry(label).or_default().extend(kv);
            }
        } else if line.starts_with("[draw-comp] player ") {
            // The composite line of the same state (plan 69, 7e1 part 2): merged into the state's draw keys.
            if let Some((label, kv)) = parse_line(line) {
                draws.entry(label).or_default().extend(kv);
            }
        }
    }

    let mut json = String::new();
    let mut pass = 0usize;
    let mut fail = 0usize;
    let mut unported_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut mismatch_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_state = Vec::new();
    // The snapshot round trip (plan 69, 7e2): each state's input is written as the two player rows and read back by the
    // feed (`input_from_snapshot`); the draw check runs on the fed input. A state whose round trip differs is a FAIL.
    let mut round_trip_states = 0usize;
    let mut round_trip_equal = 0usize;
    let record = args.get(2).map(|p| load_record(p));
    let mut body = BodySummary::default();
    let mut head_body = BodySummary::default();
    let head_recs = args.get(2).map(|p| load_head_only(p)).unwrap_or_default();
    let (mut h2863_n, mut h2863_ok) = (0usize, 0usize);
    for label in &order {
        let Some(draw) = draws.get(label) else { continue };
        // The held item is the one the vanilla draw used: PlayerDrawSet.heldItem (set from lastVisualizedSelectedItem
        // while the draw set is built), which the [draw-body] line prints. The [draw-input] line reads it before the draw
        // and can be stale for a state whose visual item changes during the frame (held states, plan 69 7e5), so the
        // draw's value is fed to the port.
        let mut input_kv = inputs[label].clone();
        // Plan 69, 7g3 g item 2: the port's 2863 colour (the delegate with the tile sample) replaces the probe's dyed
        // `hairColorIn` as the client does; the probe's own value is the vanilla check.
        if let Some(c) = hair_2863_colour(&input_kv, dust_recs.light.get(label)) {
            h2863_n += 1;
            h2863_ok += usize::from(c == packed(&input_kv, "hairColorIn"));
            input_kv.insert("hairColorIn".to_string(), c.to_string());
        }
        if let Some(h) = draw.get("heldType") {
            input_kv.insert("heldType".to_string(), h.clone());
        }
        let want = build_input(&input_kv);
        let (row_e, row_p) = snapshot_rows_of(&want, want.mount.player_index);
        let fed = input_from_snapshot(&row_e, &row_p, DrawArgs { draw_position: want.draw_position, shadow: want.shadow });
        round_trip_states += 1;
        let same = fed == want;
        if same {
            round_trip_equal += 1;
        } else {
            println!("round trip differs: {label}");
            if round_trip_states < 3 || std::env::var("RT_DEBUG").is_ok() {
                println!("RT want.mount={:?}\nRT fed.mount={:?}", want.mount, fed.mount);
            }
        }
        let (ok, checked, mut fails) = check_state(label, &inputs[label], &fed, draw);
        if let Some(rec) = &record {
            let outcome = body_check(label, &inputs[label], &fed, draw, rec, &dust_recs);
            // The labels of the states that are not comparable (the reasons are counted in the summary).
            if let BodyOutcome::NotComparable { reasons, .. } = &outcome {
                println!("body state {label} not comparable: {}", reasons.join("; "));
            }
            if let BodyOutcome::Fail { detail, .. } = &outcome {
                println!("body state {label} FAIL: {detail}");
            }
            body.add(label, outcome);
            if let Some(hr) = head_recs.get(label) {
                let ho = head_only_check(label, &inputs[label], &fed, draw, rec, hr, dust_recs.light.get(label));
                if let BodyOutcome::NotComparable { reasons, .. } = &ho {
                    println!("head state {label} not comparable: {}", reasons.join("; "));
                }
                if let BodyOutcome::Fail { detail, .. } = &ho {
                    println!("head state {label} FAIL: {detail}");
                }
                head_body.add(label, ho);
            }
        }
        if !same {
            fails.push(("roundTrip".into(), "differs".into(), "same".into(), "snapshot feed differs from the text input".into()));
        }
        let ok = ok && same;
        if ok {
            pass += 1;
        } else {
            fail += 1;
        }
        for (f, _, _, reason) in &fails {
            if reason == NOT_PORTED_REASON {
                *unported_counts.entry(f.clone()).or_default() += 1;
            } else if f != "*" {
                *mismatch_counts.entry(f.clone()).or_default() += 1;
            }
        }
        let mut entry = format!(
            "    {{\"state\": {}, \"status\": {}, \"fieldsChecked\": {}, \"failing\": [",
            json_str(label),
            json_str(if ok { "PASS" } else { "FAIL" }),
            checked
        );
        let items: Vec<String> = fails
            .iter()
            .map(|(f, got, want, reason)| {
                format!(
                    "{{\"field\": {}, \"got\": {}, \"want\": {}, \"reason\": {}}}",
                    json_str(f),
                    json_str(got),
                    json_str(want),
                    json_str(reason)
                )
            })
            .collect();
        entry.push_str(&items.join(", "));
        entry.push_str("]}");
        per_state.push(entry);
    }
    json.push_str("{\n");
    json.push_str(&format!("  \"log\": {},\n", json_str(&args[0])));
    json.push_str(&format!("  \"states\": {},\n", per_state.len()));
    json.push_str(&format!("  \"pass\": {pass},\n  \"fail\": {fail},\n"));
    json.push_str(&format!(
        "  \"notPortedFields\": [{}],\n",
        unported_counts.keys().map(|k| json_str(k)).collect::<Vec<_>>().join(", ")
    ));
    json.push_str(&format!(
        "  \"mismatchFieldCounts\": {{{}}},\n",
        mismatch_counts.iter().map(|(k, v)| format!("{}: {v}", json_str(k))).collect::<Vec<_>>().join(", ")
    ));
    json.push_str("  \"perState\": [\n");
    json.push_str(&per_state.join(",\n"));
    json.push_str("\n  ]\n}\n");
    fs::write(&args[1], json).expect("write status");
    println!("hair dye 2863 (lit by the tile sample): equal {h2863_ok} of {h2863_n} states against the probe's dyed hairColorIn");
    println!("states={} pass={pass} fail={fail}", per_state.len());
    println!("snapshot round trip: states={round_trip_states} equal={round_trip_equal}");
    if let Some(_) = &record {
        body.print("body");
        head_body.print("head");
    }
    for (k, v) in &unported_counts {
        println!("not ported: {k} in {v} states");
    }
    for (k, v) in &mismatch_counts {
        println!("port mismatch: {k} in {v} states");
    }
}

/// The overlay inputs of a state (the `[draw-misc]` line, plan 69, 7e7-s1); `beetlePosN`/`beetleVelN` are `x:y` float bits.
fn overlay_of(m: &Kv) -> trs_present::player_overlay::PlayerOverlay {
    let f = |k: &str| {
        let (x, y) = bits_pair(m, k);
        [f32::from_bits(x as u32), f32::from_bits(y as u32)]
    };
    trs_present::player_overlay::PlayerOverlay {
        electrified: int(m, "electrified") != 0,
        ice_barrier: int(m, "iceBarrier") != 0,
        ice_barrier_frame: int(m, "iceBarrierFrame") as u8,
        owned_large_gems: int(m, "ownedLargeGems") as u8,
        set_forbidden: int(m, "setForbidden") != 0,
        set_forbidden_cooldown_locked: int(m, "setForbiddenCooldownLocked") != 0,
        eyebrella_cloud: int(m, "eyebrellaCloud") != 0,
        beetle_offense: int(m, "beetleOffense") != 0,
        beetle_defense: int(m, "beetleDefense") != 0,
        beetle_orbs: int(m, "beetleOrbs") as i32,
        beetle_frame: int(m, "beetleFrame") as i32,
        beetle_pos: [f("beetlePos0"), f("beetlePos1"), f("beetlePos2")],
        beetle_vel: [f("beetleVel0"), f("beetleVel1"), f("beetleVel2")],
    }
}
