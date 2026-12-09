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
use trs_present::player_feed::{input_from_snapshot, snapshot_rows_of, DrawArgs};
use trs_present::player_composite::CompositeArm;
use trs_present::player_drawset::{boring_setup_front, weapon_draw_order_value, CopiedIds, FrontDraw, PlayerDrawInput};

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

/// Builds the port's input from the `[draw-input]` key/values (and the probe's fixed BoringSetup arguments).
fn build_input(m: &Kv) -> PlayerDrawInput {
    PlayerDrawInput {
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
        head: int(m, "head"),
        body: int(m, "body"),
        legs: int(m, "legs"),
        handon: int(m, "handon"),
        handoff: int(m, "handoff"),
        face: int(m, "face"),
        face_head: int(m, "faceHead"),
        mount_active: flag(m, "mountActive"),
        mount_type: int(m, "mountType"),
        mount_player_offset: float(m, "mountPlayerOffset"),
        mount_x_offset: float(m, "mountXOffset"),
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
fn build_colour_input(m: &Kv) -> ColourInput {
    ColourInput {
        hair_color_in: packed(m, "hairColorIn"),
        eye_color: packed(m, "eyeColor"),
        skin_color: packed(m, "skinColor"),
        shirt_color: packed(m, "shirtColor"),
        under_shirt_color: packed(m, "underShirtColor"),
        pants_color: packed(m, "pantsColor"),
        shoe_color: packed(m, "shoeColor"),
        immune_alpha: int(m, "immuneAlpha"),
        shimmer_transparency: float(m, "shimmerTransparency"),
        mouse_text_color: int(m, "mouseTextColor"),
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("usage: player_drawset_check <player-sweep.log> <status.json>");
        std::process::exit(2);
    }
    let text = fs::read_to_string(&args[0]).expect("read log");
    let mut inputs: BTreeMap<String, Kv> = BTreeMap::new();
    let mut draws: BTreeMap<String, Kv> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with("[draw-input] player ") {
            if let Some((label, kv)) = parse_line(line) {
                order.push(label.clone());
                inputs.insert(label, kv);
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
    for label in &order {
        let Some(draw) = draws.get(label) else { continue };
        let want = build_input(&inputs[label]);
        let (row_e, row_p) = snapshot_rows_of(&want, round_trip_states as i32);
        let fed = input_from_snapshot(&row_e, &row_p, DrawArgs { draw_position: want.draw_position, shadow: want.shadow });
        round_trip_states += 1;
        let same = fed == want;
        if same {
            round_trip_equal += 1;
        } else {
            println!("round trip differs: {label}");
        }
        let (ok, checked, mut fails) = check_state(label, &inputs[label], &fed, draw);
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
    println!("states={} pass={pass} fail={fail}", per_state.len());
    println!("snapshot round trip: states={round_trip_states} equal={round_trip_equal}");
    for (k, v) in &unported_counts {
        println!("not ported: {k} in {v} states");
    }
    for (k, v) in &mismatch_counts {
        println!("port mismatch: {k} in {v} states");
    }
}
