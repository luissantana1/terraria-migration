//! Plan 69 (7f7a part D1b): the BG_AMB scope's lines of the background sweep log, read for the sky registry.
//!
//! The probe (`BG_AMB=1`, DrawRecordProbe.cs ProbeBgSweepAll) writes, per state, `[bg-amb-in]` (the ambient inputs, the
//! fields of `[amb-in]`), `[bg-amb-spawn]` (the seed, the type, whether the sky activated), and per tick `[bg-amb-state]`
//! (the sky's active flag after `SkyManager.Update`). `[amb-size]` gives the ambient texture sizes once per run. The
//! `SkyWorld` builder is the one of amb_sweep_check.rs (the same fields, read from the BG state's line).

use std::collections::BTreeMap;

use trs_present::sky_ambient::{Sizes, SkyEntityType};
use trs_present::sky_registry::{SkyPlayer, SkyWorld};

pub type Fields = BTreeMap<String, String>;

pub struct Spawn {
    pub seed: i32,
    pub ty: SkyEntityType,
    pub active: bool,
}

#[derive(Default)]
pub struct BgAmb {
    /// `[bg-amb-in]` by state label.
    pub input: BTreeMap<String, Fields>,
    /// `[bg-amb-spawn]` by state label.
    pub spawn: BTreeMap<String, Spawn>,
    /// `[bg-amb-state]` active flags by (label, tick).
    pub active: BTreeMap<(String, u32), bool>,
    /// `[amb-size]` by texture name.
    pub sizes: BTreeMap<&'static str, (i32, i32)>,
}

fn kv(line: &str) -> Fields {
    let mut m = BTreeMap::new();
    for tok in line.split_whitespace() {
        if let Some((k, v)) = tok.split_once('=') {
            m.insert(k.to_string(), v.to_string());
        }
    }
    m
}

fn int(m: &Fields, k: &str) -> i32 {
    m.get(k).unwrap_or_else(|| panic!("field {k}")).parse().expect("int")
}

fn flag(m: &Fields, k: &str) -> bool {
    int(m, k) != 0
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

/// `Color.PackedValue` (XNA: R in the low byte) to the port's RGBA bytes.
fn unpack(p: u32) -> [u8; 4] {
    [(p & 0xff) as u8, ((p >> 8) & 0xff) as u8, ((p >> 16) & 0xff) as u8, (p >> 24) as u8]
}

pub fn type_of(v: i32) -> SkyEntityType {
    use SkyEntityType::*;
    const ALL: [SkyEntityType; 19] = [
        BirdsV, Wyvern, Airship, AirBalloon, Eyeball, Meteor, BoneSerpent, Bats, Butterflies, LostKite, Vulture, PixiePosse,
        Seagulls, SlimeBalloons, Gastropods, Pegasus, EaterOfSouls, Crimera, Hellbats,
    ];
    ALL[v as usize]
}

pub fn read(path: &str) -> BgAmb {
    let text = std::fs::read_to_string(path).expect("read the bg sweep log");
    let mut out = BgAmb::default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("[amb-size] ") {
            let mut parts = rest.split(' ');
            let name: &'static str = Box::leak(parts.next().unwrap().to_string().into_boxed_str());
            let w: i32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            let h: i32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            out.sizes.insert(name, (w, h));
        } else if let Some(rest) = line.strip_prefix("[bg-amb-in] ") {
            let label = rest.split(' ').next().unwrap().to_string();
            out.input.insert(label, kv(rest));
        } else if let Some(rest) = line.strip_prefix("[bg-amb-spawn] ") {
            let label = rest.split(' ').next().unwrap().to_string();
            let f = kv(rest);
            out.spawn.insert(
                label,
                Spawn { seed: f["seed"].parse().expect("seed"), ty: type_of(int(&f, "type")), active: flag(&f, "active") },
            );
        } else if let Some(rest) = line.strip_prefix("[bg-amb-state] ") {
            let label = rest.split(' ').next().unwrap().to_string();
            let f = kv(rest);
            let tick: u32 = f["t"].parse().expect("tick");
            out.active.insert((label, tick), flag(&f, "active"));
        }
    }
    out
}

/// The sizes as the `AmbientSky` port reads them (`Sizes`).
pub fn sizes(amb: &BgAmb) -> Sizes {
    Sizes(amb.sizes.clone())
}

/// The `SkyWorld` of one state, from its `[bg-amb-in]` fields (the builder of amb_sweep_check.rs).
pub fn world(f: &Fields) -> SkyWorld {
    let center = hex_vec(&f["plC"]);
    // The probe's player is the BG state's player: its centre is logged (`plC`), the box is the one of the ambient probe.
    let player = SkyPlayer { active: true, position: [center[0] - 10.0, center[1] - 21.0], center, ..Default::default() };
    SkyWorld {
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
    }
}
