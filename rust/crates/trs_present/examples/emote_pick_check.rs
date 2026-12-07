//! Plan 69, 7c part 4: the port's `PickNPCEmote` (`trs_present::emote_pick`) on the fixtures of
//! `csharp/spike/headless/emote_pick_fixtures.txt`, compared with vanilla's output from the probe (`EMOTE_PICK` in
//! `DrawRecordProbe.cs`: `name seed emote next` per line, seeds 1..N).
//!
//! Usage: `emote_pick_check <fixtures.txt> <vanilla.out> [seeds]` (seeds default 300; must match `EMOTE_PICK_SEEDS`).
//! Prints the mismatch count per fixture (emote, or the random stream's position after the call) and the total. A
//! mismatch is a candidate-list difference or a gate-order difference; the same seed gives the same draws on both sides.

use std::collections::HashMap;
use std::str::FromStr;

use trs_present::emote_pick::{pick_npc_emote, EmoteContext, EmoteNpc, EmotePlayer, EmoteWorld};
use trs_world::rng::UnifiedRandom;

fn num<T: FromStr + Default>(kv: &HashMap<&str, &str>, k: &str) -> T {
    kv.get(k).and_then(|v| v.parse::<T>().ok()).unwrap_or_default()
}

fn flag(kv: &HashMap<&str, &str>, k: &str) -> bool {
    num::<f64>(kv, k) != 0.0
}

fn ints(kv: &HashMap<&str, &str>, k: &str) -> Vec<i32> {
    match kv.get(k) {
        Some(v) if !v.is_empty() => v.split('+').map(|t| t.parse().expect("type")).collect(),
        _ => Vec::new(),
    }
}

fn strs<'a>(kv: &HashMap<&'a str, &'a str>, k: &str) -> Vec<&'a str> {
    match kv.get(k) {
        Some(v) if !v.is_empty() => v.split('+').collect(),
        _ => Vec::new(),
    }
}

/// The downed flags, by the probe's NPC field names.
fn set_downed(w: &mut EmoteWorld, name: &str) {
    match name {
        "downedBoss1" => w.downed_boss1 = true,
        "downedBoss2" => w.downed_boss2 = true,
        "downedBoss3" => w.downed_boss3 = true,
        "downedQueenBee" => w.downed_queen_bee = true,
        "downedMechBossAny" => w.downed_mech_boss_any = true,
        "downedMechBoss1" => w.downed_mech_boss1 = true,
        "downedMechBoss2" => w.downed_mech_boss2 = true,
        "downedMechBoss3" => w.downed_mech_boss3 = true,
        "downedPlantBoss" => w.downed_plant_boss = true,
        "downedGolemBoss" => w.downed_golem_boss = true,
        "downedAncientCultist" => w.downed_ancient_cultist = true,
        "downedMoonlord" => w.downed_moonlord = true,
        "downedGoblins" => w.downed_goblins = true,
        "downedFrost" => w.downed_frost = true,
        "downedPirates" => w.downed_pirates = true,
        "downedMartians" => w.downed_martians = true,
        "downedHalloweenKing" => w.downed_halloween_king = true,
        "downedHalloweenTree" => w.downed_halloween_tree = true,
        "downedChristmasIceQueen" => w.downed_christmas_ice_queen = true,
        "downedChristmasSantank" => w.downed_christmas_santank = true,
        "downedChristmasTree" => w.downed_christmas_tree = true,
        "downedEmpressOfLight" => w.downed_empress_of_light = true,
        "downedQueenSlime" => w.downed_queen_slime = true,
        "downedDeerclops" => w.downed_deerclops = true,
        other => panic!("unknown downed flag {other}"),
    }
}

fn context(kv: &HashMap<&str, &str>) -> EmoteContext {
    let px: f32 = num(kv, "px");
    let py: f32 = num(kv, "py");
    let cx: f32 = num(kv, "cx");
    let cy: f32 = num(kv, "cy");
    let zones = strs(kv, "zones");
    let has = |z: &str| zones.contains(&z);
    let mut world = EmoteWorld {
        day_time: flag(kv, "day"),
        time: num(kv, "time"),
        blood_moon: flag(kv, "blood"),
        eclipse: flag(kv, "eclipse"),
        hard_mode: flag(kv, "hard"),
        pumpkin_moon: flag(kv, "pumpkin"),
        snow_moon: flag(kv, "snow"),
        crimson: flag(kv, "crimson"),
        spawn_meteor: flag(kv, "meteor"),
        dd2_ongoing: flag(kv, "dd2"),
        cloud_bg_active: num(kv, "cloud_bg"),
        cloud_alpha: num(kv, "cloud_alpha"),
        max_tiles_x: num(kv, "maxx"),
        max_tiles_y: num(kv, "maxy"),
        world_surface: num(kv, "surface"),
        rock_layer: num(kv, "rock"),
        ..EmoteWorld::default()
    };
    for k in kv.keys() {
        if k.starts_with("downed") && flag(kv, k) {
            set_downed(&mut world, k);
        }
    }
    let npc_type: i32 = num(kv, "npc");
    let other = if kv.contains_key("other") { Some(num::<i32>(kv, "other")) } else { None };
    let others = ints(kv, "others");
    let bosses = ints(kv, "bosses");
    let mut active = vec![npc_type];
    active.extend(other);
    active.extend(others.iter().copied());
    active.extend(bosses.iter().copied());
    EmoteContext {
        player: EmotePlayer {
            position: [px, py],
            // Player.Center = position + (width / 2, height / 2) for the fixture's 20 x 42 player.
            center: [px + 10.0, py + 21.0],
            zone_snow: has("snow"),
            zone_hallow: has("hallow"),
            zone_corrupt: has("corrupt"),
            zone_crimson: has("crimson"),
            zone_jungle: has("jungle"),
            zone_desert: has("desert"),
            on_fire: flag(kv, "pfire"),
            on_fire2: flag(kv, "pfire2"),
            poisoned: flag(kv, "ppoison"),
            selected_item_type: num(kv, "item"),
            stat_life: num(kv, "life"),
            stat_life_max2: num(kv, "life_max2"),
        },
        npc: EmoteNpc {
            npc_type,
            center: [cx, cy],
            position_y: num(kv, "ptop"),
            on_fire: flag(kv, "npcfire"),
            poisoned: flag(kv, "npcpoison"),
        },
        other_type: other,
        world,
        active_npc_types: active,
        boss_active: !bosses.is_empty(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: emote_pick_check <fixtures.txt> <vanilla.out> [seeds]");
        std::process::exit(2);
    }
    let seeds: i32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(300);
    let spec = std::fs::read_to_string(&args[1]).expect("fixtures");
    let vanilla = std::fs::read_to_string(&args[2]).expect("vanilla output");
    let vanilla: Vec<&str> = vanilla.lines().collect();

    let mut port: Vec<String> = Vec::new();
    for raw in spec.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let name = parts.next().expect("name");
        let kv: HashMap<&str, &str> = parts.filter_map(|p| p.split_once('=')).collect();
        let ctx = context(&kv);
        for seed in 1..=seeds {
            let mut rng = UnifiedRandom::new(seed);
            let emote = pick_npc_emote(&ctx, &mut rng).unwrap_or(0);
            let next = rng.next();
            port.push(format!("{name} {seed} {emote} {next}"));
        }
    }

    println!("lines: vanilla {} port {}", vanilla.len(), port.len());
    let mut per: Vec<(String, usize, usize)> = Vec::new();
    let mut total = 0usize;
    for (i, p) in port.iter().enumerate() {
        let name = p.split_whitespace().next().unwrap().to_string();
        let v = vanilla.get(i).copied().unwrap_or("<missing>");
        if v != p.as_str() {
            total += 1;
            if total <= 8 {
                println!("mismatch: vanilla `{v}` port `{p}`");
            }
        }
        match per.last_mut() {
            Some(last) if last.0 == name => {
                last.2 += 1;
                if v != p.as_str() {
                    last.1 += 1;
                }
            }
            _ => per.push((name, usize::from(v != p.as_str()), 1)),
        }
    }
    for (name, bad, n) in &per {
        println!("{name}: {bad} of {n}");
    }
    println!("total mismatches: {total} of {}", port.len());
}
