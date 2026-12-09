//! Plan 69 (7e1 part 1): the per-state check of the player draw info. Reads a player sweep log (`[draw-input]` and
//! `[draw-set]` lines, `PLAYER_SWEEP_ALL` in csharp/spike/headless/DrawRecordProbe.cs), runs
//! `trs_present::player_drawset::boring_setup_front` on each input, and compares every printed field of the `[draw-set]`
//! line with the port. Floats compare by bit pattern (both sides are parsed as f32). Every printed field is either compared
//! or listed as not ported; nothing is masked. Usage:
//!   player_drawset_check <player-sweep-<label>.log> <status.json>
//! Writes the per-state PASS/FAIL with the failing fields and reasons to <status.json>, and prints the summary.

use std::collections::BTreeMap;
use std::fs;

use trs_present::player_drawset::{boring_setup_front, weapon_draw_order_value, CopiedIds, FrontDraw, PlayerDrawInput};

/// Printed by the probe but not computed by the front section yet (7e1 part 2): composite data, the skin side flags and
/// the colours. They are listed as failures of every state, with this reason.
const NOT_PORTED: [&str; 13] = [
    "usesCompositeTorso",
    "usesCompositeFrontHandAcc",
    "usesCompositeBackHandAcc",
    "hidesTopSkin",
    "hidesBottomSkin",
    "drawFrontAccInNeckAccLayer",
    "mountHandlesHeadDraw",
    "colorHair",
    "colorBodySkin",
    "colorArmorHead",
    "colorArmorBody",
    "colorArmorLegs",
    "colorMount",
];
const NOT_PORTED_REASON: &str = "not ported yet (7e1 part 2: composite data, colours)";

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

fn same_float(got: f32, want: &str) -> bool {
    match want.parse::<f32>() {
        Ok(w) => got.to_bits() == w.to_bits(),
        Err(_) => false,
    }
}

fn check_state(label: &str, input: &Kv, draw: &Kv) -> (bool, usize, Vec<(String, String, String, String)>) {
    // (field, got, want, reason)
    let mut fails: Vec<(String, String, String, String)> = Vec::new();
    let mut checked = 0usize;
    let port: Result<FrontDraw, _> = boring_setup_front(&build_input(input));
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
    // Printed by the probe but not ported yet: every state fails on these (listed, not masked).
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
        }
    }

    let mut json = String::new();
    let mut pass = 0usize;
    let mut fail = 0usize;
    let mut unported_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut mismatch_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_state = Vec::new();
    for label in &order {
        let Some(draw) = draws.get(label) else { continue };
        let (ok, checked, fails) = check_state(label, &inputs[label], draw);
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
    for (k, v) in &unported_counts {
        println!("not ported: {k} in {v} states");
    }
    for (k, v) in &mismatch_counts {
        println!("port mismatch: {k} in {v} states");
    }
}
