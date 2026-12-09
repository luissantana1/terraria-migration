//! Plan 69 (7f7a): the ambient sky sweep. Vanilla's `AmbientSky` (the probe's `AMB_SWEEP=1` phase, `[amb-*]` lines of
//! `reports/tmp-7c/probe-bg/amb-sweep-<label>.log`) against the port: for each state, the inputs (`[amb-in]`), the spawn
//! (`[amb-spawn]`), then per tick the entity dump (`[amb-e]`, one line per entity in slot order, after the sky's update)
//! and the digest of the sky's draws (`[amb-draw]`, the four depth-band calls of `SkyManager`).
//!
//! The port runs through `SkyRegistry` (the vanilla `SkyManager` semantics: the update, the depth tracker and the active
//! list). Every field the probe prints is compared; each mismatch is listed with its field and both values. Nothing is
//! masked: a probe field the port does not model is reported as `not modelled`, not skipped.
//!
//! Usage: amb_sweep_check <amb-sweep log> [--list N]

use std::collections::BTreeMap;

use trs_present::bg_draw::{digest, BgDraw};
use trs_present::sky_ambient::{AmbientSky, Kind, Sizes, SkyEntity, SkyEntityType};
use trs_present::sky_registry::{SkyPlayer, SkyRegistry, SkyWorld};

/// One state's `[amb-in]` line.
type Fields = BTreeMap<String, String>;

fn kv(line: &str) -> Fields {
    let mut m = BTreeMap::new();
    for tok in line.split_whitespace() {
        if let Some((k, v)) = tok.split_once('=') {
            m.insert(k.to_string(), v.to_string());
        }
    }
    m
}

fn hex_f32(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).expect("hex f32"))
}

fn hex_f64(s: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(s, 16).expect("hex f64"))
}

fn hex_vec(s: &str) -> [f32; 2] {
    let (a, b) = s.split_once(',').expect("vector");
    [hex_f32(a), hex_f32(b)]
}

fn int(m: &Fields, k: &str) -> i32 {
    m.get(k).unwrap_or_else(|| panic!("field {k}")).parse().expect("int")
}

fn flag(m: &Fields, k: &str) -> bool {
    int(m, k) != 0
}

/// `Color.PackedValue` (XNA: R in the low byte) to the port's RGBA bytes.
fn unpack(p: u32) -> [u8; 4] {
    [(p & 0xff) as u8, ((p >> 8) & 0xff) as u8, ((p >> 16) & 0xff) as u8, (p >> 24) as u8]
}

fn bits32(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn vec_bits(v: [f32; 2]) -> String {
    format!("{},{}", bits32(v[0]), bits32(v[1]))
}

/// The vanilla class of each port kind (the probe prints `e.GetType().Name`).
fn class_name(k: Kind) -> &'static str {
    match k {
        Kind::Butterflies => "ButterfliesSkyEntity",
        Kind::LostKite => "LostKiteSkyEntity",
        Kind::Pegasus => "PegasusSkyEntity",
        Kind::Vulture => "VultureSkyEntity",
        Kind::PixiePosse => "PixiePosseSkyEntity",
        Kind::BirdsPack => "BirdsPackSkyEntity",
        Kind::Seagull => "SeagullsGroupSkyEntity",
        Kind::Gastropod => "GastropodGroupSkyEntity",
        Kind::SlimeBalloon => "SlimeBalloonGroupSkyEntity",
        Kind::HellBat => "HellBatsGoupSkyEntity",
        Kind::Bat => "BatsGroupSkyEntity",
        Kind::Wyvern => "WyvernSkyEntity",
        Kind::Airship => "AirshipSkyEntity",
        Kind::AirBalloon => "AirBalloonSkyEntity",
        Kind::Eoc => "EOCSkyEntity",
        Kind::Crimera => "CrimeraSkyEntity",
        Kind::Eos => "EOSSkyEntity",
        Kind::Meteor => "MeteorSkyEntity",
    }
}

fn type_of(v: i32) -> SkyEntityType {
    use SkyEntityType::*;
    const ALL: [SkyEntityType; 19] = [
        BirdsV, Wyvern, Airship, AirBalloon, Eyeball, Meteor, BoneSerpent, Bats, Butterflies, LostKite, Vulture, PixiePosse,
        Seagulls, SlimeBalloons, Gastropods, Pegasus, EaterOfSouls, Crimera, Hellbats,
    ];
    ALL[v as usize]
}

/// The port's value of each probe field, in the probe's own format. `None` when the port does not model the field.
fn port_value(e: &SkyEntity, field: &str) -> Option<String> {
    Some(match field {
        "kind" => class_name(e.kind).to_string(),
        "tex" => e.tex.to_string(),
        "pos" => vec_bits(e.pos),
        "depth" => bits32(e.depth),
        "fx" => if e.fx == 0 { "None" } else { "FlipHorizontally" }.to_string(),
        "act" => if e.active { "1" } else { "0" }.to_string(),
        "rot" => bits32(e.rotation),
        "fr" => format!("{},{},{},{}", e.frame.cur_col, e.frame.cur_row, e.frame.cols, e.frame.rows),
        "life" => e.life_time.to_string(),
        "vel" => vec_bits(e.vel),
        "framing" => e.framing.to_string(),
        "tspawn" => e.t_spawn.to_string(),
        "op" => bits32(e.opacity),
        "bright" => bits32(e.bright),
        "final" => bits32(e.final_mul),
        "fin" => bits32(e.fade_in),
        "fout" => bits32(e.fade_out),
        "foff" => e.frame_offset.to_string(),
        "mag" => vec_bits(e.mag_acc),
        "mt" => vec_bits(e.mag_target),
        "pvm" => vec_bits(e.pos_vs_mag),
        "vvm" => vec_bits(e.vel_vs_mag),
        "est" => e.eoc_state.to_string(),
        "edir" => e.eoc_dir.to_string(),
        "wav" => bits32(e.waviness),
        "ptype" => e.pixie_type.to_string(),
        _ => return None,
    })
}

const ENTITY_FIELDS: [&str; 26] = [
    "kind", "tex", "pos", "depth", "fx", "act", "rot", "fr", "life", "vel", "framing", "tspawn", "op", "bright", "final", "fin",
    "fout", "foff", "mag", "mt", "pvm", "vvm", "est", "edir", "wav", "ptype",
];

struct Fail {
    label: String,
    tick: String,
    what: String,
    field: String,
    vanilla: String,
    port: String,
}

struct Tally {
    states_pass: usize,
    states_fail: usize,
    ticks_pass: usize,
    ticks_fail: usize,
    entities_checked: usize,
    fields_checked: usize,
    fields_not_modelled: usize,
    fails: Vec<Fail>,
}

/// One `[amb-e]` line: the label, the tick, the slot index and the probe's fields.
struct EntityLine {
    tick: String,
    index: usize,
    fields: Fields,
}

fn read(path: &str) -> (Vec<(String, Fields, Vec<EntityLine>, Vec<String>)>, Vec<Fields>, Vec<(String, String, Fields)>) {
    let text = std::fs::read_to_string(path).expect("read the amb sweep log");
    let mut states: Vec<(String, Fields, Vec<EntityLine>, Vec<String>)> = Vec::new();
    let mut sizes: Vec<Fields> = Vec::new();
    let mut spawns: Vec<(String, String, Fields)> = Vec::new();
    let mut by_label: BTreeMap<String, usize> = BTreeMap::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("[amb-size] ") {
            let mut parts = rest.split(' ');
            let name = parts.next().unwrap().to_string();
            let mut m = BTreeMap::new();
            m.insert("name".to_string(), name);
            m.insert("w".to_string(), parts.next().unwrap_or("0").to_string());
            m.insert("h".to_string(), parts.next().unwrap_or("0").to_string());
            sizes.push(m);
        } else if let Some(rest) = line.strip_prefix("[amb-in] ") {
            let label = rest.split(' ').next().unwrap().to_string();
            by_label.insert(label.clone(), states.len());
            states.push((label, kv(rest), Vec::new(), Vec::new()));
        } else if let Some(rest) = line.strip_prefix("[amb-spawn] ") {
            let label = rest.split(' ').next().unwrap().to_string();
            spawns.push((label, "spawn".to_string(), kv(rest)));
        } else if let Some(rest) = line.strip_prefix("[amb-e] ") {
            let label = rest.split(' ').next().unwrap().to_string();
            let idx = by_label[&label];
            let f = kv(rest);
            let tick = f["t"].clone();
            let index: usize = f["i"].parse().expect("slot index");
            states[idx].2.push(EntityLine { tick, index, fields: f });
        } else if let Some(rest) = line.strip_prefix("[amb-draw] ") {
            let label = rest.split(' ').next().unwrap().to_string();
            let idx = by_label[&label];
            states[idx].3.push(rest.to_string());
        } else if line.starts_with("[amb-throw]") {
            let label = line.split(' ').nth(1).unwrap_or("?").to_string();
            if let Some(&idx) = by_label.get(&label) {
                states[idx].3.push(format!("THROW {line}"));
            }
        }
    }
    let _ = sizes.len();
    (states, sizes, spawns)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: amb_sweep_check <amb-sweep log> [--list N]").clone();
    let list: usize = args.iter().position(|a| a == "--list").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(40);

    let (states, sizes, spawns) = read(&path);
    let mut size_map: BTreeMap<&'static str, (i32, i32)> = BTreeMap::new();
    for s in &sizes {
        let name: &'static str = Box::leak(s["name"].clone().into_boxed_str());
        size_map.insert(name, (s["w"].parse().unwrap(), s["h"].parse().unwrap()));
    }
    let _ = spawns;

    let mut t = Tally {
        states_pass: 0,
        states_fail: 0,
        ticks_pass: 0,
        ticks_fail: 0,
        entities_checked: 0,
        fields_checked: 0,
        fields_not_modelled: 0,
        fails: Vec::new(),
    };

    for (label, f, ents, draws) in &states {
        let fail_before = t.fails.len();
        let ty = type_of(int(f, "type"));
        let center = hex_vec(&f["plC"]);
        // The probe's player stands at `Center - (10, 21)` (a 20 x 42 box).
        let player = SkyPlayer { active: true, position: [center[0] - 10.0, center[1] - 21.0], center, ..Default::default() };
        let w = SkyWorld {
            local_player: 0,
            players: vec![player],
            max_screen: [int(f, "maxW") as f32, int(f, "maxH") as f32],
            camera_center: hex_vec(&f["camC"]),
            camera_unscaled: hex_vec(&f["camU"]),
            day_time: flag(f, "dayTime"),
            eclipse: flag(f, "eclipse"),
            raining: hex_f32(&f["cloudAlpha"]) > 0.0,
            storming: flag(f, "storm"),
            happy_windy_day: flag(f, "happy"),
            blood_moon: flag(f, "blood"),
            pumpkin_moon: flag(f, "pumpkin"),
            snow_moon: flag(f, "snow"),
            hard_mode: flag(f, "hm"),
            wind_for_visuals: hex_f32(&f["wind"]),
            world_surface: hex_f64(&f["ws"]),
            underworld_layer: int(f, "under"),
            net_mode: 0,
            game_menu: false,
            game_paused: false,
            background_enabled: flag(f, "bgEnabled"),
            remix_world: flag(f, "remix"),
            day_rate: int(f, "dayRate"),
            atmo: hex_f32(&f["atmo"]),
            color_of_the_skies: unpack(f["color"].parse().expect("packed color")),
            bg_alpha_front_layer: {
                let mut a = [0f32; 16];
                for (i, s) in f["alpha"].split(',').enumerate() {
                    a[i] = hex_f32(s);
                }
                a
            },
            ocean_line_y: hex_vec(&f["ocean"])[0],
            ocean_opacity: hex_vec(&f["ocean"])[1],
            too_windy_for_butterflies: flag(f, "tooWindy"),
            butterfly_chance: int(f, "butterfly"),
            ..Default::default()
        };

        let mut reg = SkyRegistry::new();
        let mut amb = AmbientSky::new();
        amb.sizes = Sizes(size_map.clone());
        reg.bind("Ambience", Box::new(amb));
        reg.reset();

        // The spawn: the probe's seed (the one `[amb-spawn]` logs), `AmbientSky.Spawn(player, type, seed)`, then the
        // activation the port returns (vanilla's `SkyManager.Activate` on "Ambience").
        let seed: i32 = {
            let line = spawns.iter().find(|(l, _, _)| l == label).expect("spawn line");
            line.2["seed"].parse().expect("seed")
        };
        let lookup_snapshot = reg.snapshot_lookup();
        let activate = {
            let sky = reg.get_as_mut::<AmbientSky>("Ambience").expect("bound sky");
            sky.spawn(&w, 0, ty, seed, &|n| lookup_snapshot.get(n))
        };
        if activate {
            reg.activate("Ambience", [0.0, 0.0]).expect("activate");
        }
        let spawn_active = reg.is_active("Ambience");
        let vanilla_active = spawns.iter().find(|(l, _, _)| l == label).map(|l| l.2["active"] == "1").unwrap_or(false);
        if spawn_active != vanilla_active {
            t.fails.push(Fail {
                label: label.clone(),
                tick: "spawn".into(),
                what: "activation".into(),
                field: "active".into(),
                vanilla: vanilla_active.to_string(),
                port: spawn_active.to_string(),
            });
        }

        // Per tick: the update, the entity dump, the draw digest.
        let mut ticks = BTreeMap::<String, Vec<&EntityLine>>::new();
        for e in ents {
            ticks.entry(e.tick.clone()).or_default().push(e);
        }
        let draw_lines: BTreeMap<String, &String> = draws
            .iter()
            .filter(|d| !d.starts_with("THROW"))
            .map(|d| {
                let tk = d.split(' ').find(|p| p.starts_with("t=")).unwrap()[2..].to_string();
                (tk, d)
            })
            .collect();
        let tick_count = ticks.len().max(draw_lines.len());
        for k in 0..tick_count {
            let tk = k.to_string();
            let before = t.fails.len();
            reg.update(&w);
            // The port's entities, in slot order.
            let port_ents: Vec<SkyEntity> = {
                let sky = reg.get_as_mut::<AmbientSky>("Ambience").expect("bound sky");
                sky.entities().cloned().collect()
            };
            let vanilla_ents = ticks.get(&tk).cloned().unwrap_or_default();
            let vanilla_n = vanilla_ents.len();
            if vanilla_n != port_ents.len() {
                t.fails.push(Fail {
                    label: label.clone(),
                    tick: tk.clone(),
                    what: "entity count".into(),
                    field: "n".into(),
                    vanilla: vanilla_n.to_string(),
                    port: port_ents.len().to_string(),
                });
            }
            for (i, ve) in vanilla_ents.iter().enumerate() {
                t.entities_checked += 1;
                let Some(pe) = port_ents.get(i) else { continue };
                let _ = ve.index;
                for field in ENTITY_FIELDS {
                    let Some(vv) = ve.fields.get(field) else { continue };
                    if vv == "missing" {
                        continue;
                    }
                    let Some(pv) = port_value(pe, field) else {
                        t.fields_not_modelled += 1;
                        continue;
                    };
                    t.fields_checked += 1;
                    if *vv != pv {
                        t.fails.push(Fail {
                            label: label.clone(),
                            tick: tk.clone(),
                            what: format!("entity {i}"),
                            field: field.to_string(),
                            vanilla: vv.clone(),
                            port: pv,
                        });
                    }
                }
            }
            // The draws: the four depth-band calls of SkyManager (DrawToDepth 6, 4.5, 3, then DrawRemainingDepth).
            let mut out: Vec<BgDraw> = Vec::new();
            reg.reset_depth_tracker();
            reg.draw_to_depth(&w, 6.0, &mut out);
            reg.draw_to_depth(&w, 4.5, &mut out);
            reg.draw_to_depth(&w, 3.0, &mut out);
            reg.draw_remaining_depth(&w, &mut out);
            let (pn, ph) = digest(&out);
            match draw_lines.get(&tk) {
                Some(line) => {
                    let f = kv(line);
                    let vn: usize = f["n"].parse().expect("draw count");
                    let vh = f["fnv"].clone();
                    if vn != pn {
                        t.fails.push(Fail {
                            label: label.clone(),
                            tick: tk.clone(),
                            what: "draws".into(),
                            field: "draw count".into(),
                            vanilla: vn.to_string(),
                            port: pn.to_string(),
                        });
                    }
                    let ph_hex = format!("{ph:016x}");
                    if vh != ph_hex {
                        t.fails.push(Fail {
                            label: label.clone(),
                            tick: tk.clone(),
                            what: "draws".into(),
                            field: "draw digest".into(),
                            vanilla: vh,
                            port: ph_hex,
                        });
                    }
                }
                None => t.fails.push(Fail {
                    label: label.clone(),
                    tick: tk.clone(),
                    what: "draws".into(),
                    field: "draw line".into(),
                    vanilla: "missing".into(),
                    port: format!("{pn}/{ph:016x}"),
                }),
            }
            if t.fails.len() == before {
                t.ticks_pass += 1;
            } else {
                t.ticks_fail += 1;
            }
        }
        for d in draws.iter().filter(|d| d.starts_with("THROW")) {
            t.fails.push(Fail {
                label: label.clone(),
                tick: "-".into(),
                what: "vanilla throw".into(),
                field: "throw".into(),
                vanilla: d.clone(),
                port: "-".into(),
            });
        }
        if t.fails.len() == fail_before {
            t.states_pass += 1;
        } else {
            t.states_fail += 1;
        }
    }

    let total_states = states.len();
    println!(
        "ambient sky states PASS {}/{}, ticks PASS {}/{}, entities checked {}, fields checked {}, fields not modelled {}",
        t.states_pass,
        total_states,
        t.ticks_pass,
        t.ticks_pass + t.ticks_fail,
        t.entities_checked,
        t.fields_checked,
        t.fields_not_modelled
    );
    println!("mismatches {}", t.fails.len());
    // By field: the count, the states and one example (the first one found).
    let mut by_field: BTreeMap<String, (usize, BTreeMap<String, usize>, String)> = BTreeMap::new();
    for f in &t.fails {
        let e = by_field.entry(format!("{} {}", f.what, f.field)).or_insert((0, BTreeMap::new(), format!("{} t={} vanilla={} port={}", f.label, f.tick, f.vanilla, f.port)));
        e.0 += 1;
        *e.1.entry(f.label.split('.').nth(1).unwrap_or("?").to_string()).or_insert(0) += 1;
    }
    for (k, (n, kinds, ex)) in &by_field {
        println!("  by-field {k}: {n} (types {}) e.g. {ex}", kinds.keys().cloned().collect::<Vec<_>>().join("/"));
    }
    for f in t.fails.iter().take(list) {
        println!("  FAIL {} t={} {} field={} vanilla={} port={}", f.label, f.tick, f.what, f.field, f.vanilla, f.port);
    }
    if t.fails.is_empty() {
        println!("amb sweep PASS");
    }
}
