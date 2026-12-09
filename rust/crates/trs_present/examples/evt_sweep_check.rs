//! Plan 69 (7f7b): the event and boss sky sweep. Vanilla's event and boss skies (the probe's `EVT_SWEEP=1` phase, `[evt-*]`
//! lines of `reports/tmp-7c/probe-bg/evt-sweep-<label>.log`) against the port: per state the inputs (`[evt-in]`), then per tick
//! the state (`[evt-st]`), the element digest (`[evt-arr]`), the element lines at the full ticks (`[evt-e]`) and the draw digest
//! (`[evt-draw]`).
//!
//! The port runs through `SkyRegistry` (vanilla's `SkyManager` order: activate, deactivate at tick 110, update, the four draw
//! calls with the depth tracker reset). Every field the probe prints is compared; each mismatch is listed with its field and
//! both values. A field the probe reports as `missing` is counted as not modelled, not skipped silently. Aurora's draw is the
//! shader pass (7g5): its state is compared, its sprite draws are not ported.
//!
//! Usage: evt_sweep_check <evt-sweep log> [--list N]

use std::collections::BTreeMap;

use trs_present::bg_draw::digest;
use trs_present::sky_ambient::Sizes;
use trs_present::sky_events::{AuroraSky, BlizzardSky, MoonLordSky, NebulaSky, SandstormSky, SolarSky, StardustSky, VortexSky};
use trs_present::sky_events_drift::{LanternSky, MartianSky, PartySky, SlimeSky, UfoCtl};
use trs_present::sky_registry::{CustomSky, SkyPlayer, SkyRegistry, SkyWorld};
use trs_world::rng::UnifiedRandom;

type Fields = BTreeMap<String, String>;

const TICKS: usize = 160;
const DEACTIVATE_AT: usize = 110;

fn kv(text: &str) -> Fields {
    text.split_whitespace().filter_map(|t| t.split_once('=').map(|(k, v)| (k.to_string(), v.to_string()))).collect()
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

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn vb(v: [f32; 2]) -> String {
    format!("{},{}", bits(v[0]), bits(v[1]))
}

fn b(v: bool) -> String {
    if v { "1" } else { "0" }.to_string()
}

fn unpack(p: u32) -> [u8; 4] {
    [(p & 0xff) as u8, ((p >> 8) & 0xff) as u8, ((p >> 16) & 0xff) as u8, (p >> 24) as u8]
}

/// `Color.PackedValue` of RGBA bytes (XNA: R in the low byte), as the probe prints `tile=`.
fn packed(c: [u8; 4]) -> String {
    (u32::from(c[0]) | (u32::from(c[1]) << 8) | (u32::from(c[2]) << 16) | (u32::from(c[3]) << 24)).to_string()
}

/// FNV-1a 64 over each line plus a newline: the probe's `EvtFnv`.
fn fnv(lines: &[String]) -> String {
    let mut h: u64 = 14695981039346656037;
    for line in lines {
        for byte in format!("{line}\n").bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(1099511628211);
        }
    }
    format!("{h:016x}")
}

/// The vanilla class: the Monolith names are the same skies.
fn canon(name: &str) -> &str {
    name.strip_prefix("Monolith").unwrap_or(name)
}

/// One state's probe output, keyed by the label `evt.<name>.v<variant>`.
#[derive(Default)]
struct Probe {
    name: String,
    inputs: Fields,
    st: BTreeMap<usize, Fields>,
    arr: BTreeMap<usize, (usize, String)>,
    elem: BTreeMap<(usize, usize), String>,
    draw: BTreeMap<usize, (usize, String)>,
    throws: Vec<String>,
}

fn read(path: &str) -> (Vec<String>, BTreeMap<String, Probe>, BTreeMap<String, (i32, i32)>) {
    let text = std::fs::read_to_string(path).expect("read the evt sweep log");
    let mut order = Vec::new();
    let mut states: BTreeMap<String, Probe> = BTreeMap::new();
    let mut sizes: BTreeMap<String, (i32, i32)> = BTreeMap::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("[evt-size] ") {
            // The texture path may hold spaces: the last two tokens are the size.
            let parts: Vec<&str> = rest.rsplitn(3, ' ').collect();
            if parts.len() == 3 {
                if let (Ok(h), Ok(w)) = (parts[0].parse::<i32>(), parts[1].parse::<i32>()) {
                    sizes.insert(parts[2].to_string(), (w, h));
                }
            }
        } else if let Some(rest) = line.strip_prefix("[evt-in] ") {
            let label = rest.split(' ').next().unwrap().to_string();
            let p = Probe { name: label.split('.').nth(1).unwrap().to_string(), inputs: kv(rest), ..Default::default() };
            order.push(label.clone());
            states.insert(label, p);
        } else if let Some(rest) = line.strip_prefix("[evt-camp] ") {
            // `Main.screenPosition` (the sky code's camera): the probe's `sp`, merged into the state's inputs.
            let label = rest.split(' ').next().unwrap();
            let f = kv(rest);
            states.get_mut(label).expect("state").inputs.insert("sp".into(), f["sp"].clone());
        } else if let Some(rest) = line.strip_prefix("[evt-st] ") {
            let label = rest.split(' ').next().unwrap();
            let f = kv(rest);
            let t: usize = f["t"].parse().unwrap();
            states.get_mut(label).expect("state").st.insert(t, f);
        } else if let Some(rest) = line.strip_prefix("[evt-arr] ") {
            let label = rest.split(' ').next().unwrap();
            let f = kv(rest);
            let t: usize = f["t"].parse().unwrap();
            states.get_mut(label).expect("state").arr.insert(t, (f["n"].parse().unwrap(), f["fnv"].clone()));
        } else if let Some(rest) = line.strip_prefix("[evt-e] ") {
            let mut it = rest.splitn(4, ' ');
            let label = it.next().unwrap();
            let t: usize = it.next().unwrap()[2..].parse().unwrap();
            let i: usize = it.next().unwrap()[2..].parse().unwrap();
            let body = it.next().unwrap_or("").to_string();
            states.get_mut(label).expect("state").elem.insert((t, i), body);
        } else if let Some(rest) = line.strip_prefix("[evt-draw] ") {
            let label = rest.split(' ').next().unwrap();
            let f = kv(rest);
            let t: usize = f["t"].parse().unwrap();
            states.get_mut(label).expect("state").draw.insert(t, (f["n"].parse().unwrap(), f["fnv"].clone()));
        } else if let Some(rest) = line.strip_prefix("[evt-throw] ") {
            let label = rest.split(' ').next().unwrap();
            if let Some(p) = states.get_mut(label) {
                p.throws.push(rest.to_string());
            }
        }
    }
    (order, states, sizes)
}

fn world(f: &Fields) -> SkyWorld {
    let ml = f["mlint"].as_str();
    SkyWorld {
        day_time: int(f, "day") != 0,
        wind_speed_current: hex_f32(&f["wind"]),
        cloud_alpha: hex_f32(&f["cloud"]),
        sandstorm_severity: hex_f32(&f["sev"]),
        global_time_wrapped_hourly: hex_f32(&f["gtw"]),
        lanterns_up: int(f, "lup") != 0,
        moon_lord_sky_intensity: if ml == "null" { None } else { Some(hex_f32(ml)) },
        max_tiles_x: int(f, "mtx"),
        max_tiles_y: int(f, "mty"),
        world_surface: hex_f64(&f["ws"]),
        camera_unscaled: hex_vec(&f["sp"]),
        max_screen: [int(f, "maxW") as f32, int(f, "maxH") as f32],
        screen_width: int(f, "scrW"),
        screen_height: int(f, "scrH"),
        day_rate: int(f, "dayRate"),
        color_of_the_skies: unpack(f["color"].parse().expect("packed color")),
        background_enabled: true,
        players: vec![SkyPlayer { active: true, ..Default::default() }],
        ..Default::default()
    }
}

fn make_sky(name: &str, sizes: &BTreeMap<String, (i32, i32)>, inputs: &Fields) -> Box<dyn CustomSky> {
    let seed_main = int(inputs, "seedMain");
    let seed_sky = int(inputs, "seedSky");
    let seed_ufo = int(inputs, "seedUfo");
    let map = || {
        let m: BTreeMap<&'static str, (i32, i32)> = sizes.iter().map(|(k, v)| (Box::leak(k.clone().into_boxed_str()) as &'static str, *v)).collect();
        Sizes(m)
    };
    match canon(name) {
        "Aurora" => Box::new(AuroraSky::new()),
        "Blizzard" => Box::new(BlizzardSky::new()),
        "Sandstorm" => Box::new(SandstormSky::new()),
        "MoonLord" => Box::new(MoonLordSky::new(name.starts_with("Monolith"))),
        "Lantern" => {
            let mut s = LanternSky::new();
            s.sizes = map();
            s.rng = UnifiedRandom::new(seed_sky);
            Box::new(s)
        }
        "Martian" => {
            let mut s = MartianSky::new();
            s.sizes = map();
            s.main_rand = UnifiedRandom::new(seed_main);
            s.ufo_rand = UnifiedRandom::new(seed_ufo);
            Box::new(s)
        }
        "Party" => {
            let mut s = PartySky::new();
            s.sizes = map();
            s.rng = UnifiedRandom::new(seed_sky);
            Box::new(s)
        }
        "Slime" => {
            let mut s = SlimeSky::new();
            s.sizes = map();
            s.rng = UnifiedRandom::new(seed_sky);
            Box::new(s)
        }
        "Nebula" => {
            let mut s = NebulaSky::new();
            s.sizes = map();
            s.rng = UnifiedRandom::new(seed_sky);
            Box::new(s)
        }
        "Solar" => {
            let mut s = SolarSky::new();
            s.sizes = map();
            s.rng = UnifiedRandom::new(seed_sky);
            Box::new(s)
        }
        "Stardust" => {
            let mut s = StardustSky::new();
            s.sizes = map();
            s.rng = UnifiedRandom::new(seed_sky);
            Box::new(s)
        }
        "Vortex" => {
            let mut s = VortexSky::new();
            s.sizes = map();
            s.rng = UnifiedRandom::new(seed_sky);
            Box::new(s)
        }
        other => panic!("no port sky for {other}"),
    }
}

/// The port's view of one sky: the probe's keys (`act`, `cloud`, `tile`, then the state fields under the probe's names) and
/// the canonical element lines in the probe's format.
fn port_view(reg: &mut SkyRegistry, name: &str) -> (Vec<(String, String)>, Vec<String>) {
    let (act, cloud, tile) = {
        let s = reg.get(name).expect("bound");
        (b(s.is_active()), bits(s.cloud_alpha()), packed(s.on_tile_color([100, 150, 200, 255])))
    };
    let mut v: Vec<(String, String)> = vec![("act".into(), act), ("cloud".into(), cloud), ("tile".into(), tile)];
    let mut e: Vec<String> = Vec::new();
    let mut push = |v: &mut Vec<(String, String)>, k: &str, x: String| v.push((k.to_string(), x));
    match canon(name) {
        "Aurora" => {
            let s = reg.get_as_mut::<AuroraSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_isLeaving", b(s.leaving));
            push(&mut v, "_opacity", bits(s.opacity));
        }
        "Blizzard" => {
            let s = reg.get_as_mut::<BlizzardSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_isLeaving", b(s.leaving));
            push(&mut v, "_opacity", bits(s.opacity));
        }
        "Sandstorm" => {
            let s = reg.get_as_mut::<SandstormSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_isLeaving", b(s.leaving));
            push(&mut v, "_opacity", bits(s.opacity));
        }
        "MoonLord" => {
            let s = reg.get_as_mut::<MoonLordSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_fadeOpacity", bits(s.fade));
        }
        "Nebula" => {
            let s = reg.get_as_mut::<NebulaSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_fadeOpacity", bits(s.fade));
            e = s.pillars.iter().map(|p| format!("p={} d={}", vb(p.pos), bits(p.depth))).collect();
        }
        "Solar" => {
            let s = reg.get_as_mut::<SolarSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_fadeOpacity", bits(s.fade));
            e = s
                .meteors
                .iter()
                .map(|m| format!("p={} d={} fc={} sc={} sx={}", vb(m.pos), bits(m.depth), m.frame_counter, bits(m.scale), bits(m.start_x)))
                .collect();
        }
        "Stardust" => {
            let s = reg.get_as_mut::<StardustSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_fadeOpacity", bits(s.fade));
            e = s
                .stars
                .iter()
                .map(|t| {
                    format!(
                        "p={} d={} t={} sin={} af={} aa={}",
                        vb(t.pos),
                        bits(t.depth),
                        t.texture_index,
                        bits(t.sin_offset),
                        bits(t.alpha_frequency),
                        bits(t.alpha_amplitude)
                    )
                })
                .collect();
        }
        "Vortex" => {
            let s = reg.get_as_mut::<VortexSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_fadeOpacity", bits(s.fade));
            push(&mut v, "_ticksUntilNextBolt", s.ticks_until_next_bolt.to_string());
            e = s.bolts.iter().map(|k| format!("a={} p={} d={} l={}", b(k.alive), vb(k.pos), bits(k.depth), k.life)).collect();
        }
        "Lantern" => {
            let s = reg.get_as_mut::<LanternSky>(name).unwrap();
            push(&mut v, "_active", b(s.active));
            push(&mut v, "_leaving", b(s.leaving));
            push(&mut v, "_opacity", bits(s.opacity));
            push(&mut v, "_lanternsDrawing", s.lanterns_drawing.to_string());
            e = s
                .lanterns
                .iter()
                .map(|l| {
                    format!(
                        "a={} v={} p={} d={} r={} s={} t={},{}",
                        b(l.active),
                        l.variant,
                        vb(l.pos),
                        bits(l.depth),
                        bits(l.rotation),
                        bits(l.speed),
                        l.time_until_float,
                        l.time_until_float_max
                    )
                })
                .collect();
        }
        "Martian" => {
            let s = reg.get_as_mut::<MartianSky>(name).unwrap();
            push(&mut v, "_active", b(s.active));
            push(&mut v, "_leaving", b(s.leaving));
            push(&mut v, "_activeUfos", s.active_ufos.to_string());
            push(&mut v, "_maxUfos", s.max_ufos.to_string());
            e = s
                .ufos
                .iter()
                .map(|u| {
                    let c = match u.ctl {
                        None => "-".to_string(),
                        Some(UfoCtl::Zip { speed, ticks, max_ticks }) => format!("z:{},{},{}", vb(speed), ticks, max_ticks),
                        Some(UfoCtl::Hover { ticks, max_ticks }) => format!("h:{ticks},{max_ticks}"),
                    };
                    format!(
                        "a={} f={} sm={} gl={} p={} d={} o={} r={} sc={} c={}",
                        b(u.active),
                        u.frame,
                        b(u.small),
                        if u.small { 91 } else { 90 },
                        vb(u.position),
                        bits(u.depth),
                        bits(u.opacity),
                        bits(u.rotation),
                        bits(u.scale),
                        c
                    )
                })
                .collect();
        }
        "Party" => {
            let s = reg.get_as_mut::<PartySky>(name).unwrap();
            push(&mut v, "_active", b(s.active));
            push(&mut v, "_leaving", b(s.leaving));
            push(&mut v, "_balloonsDrawing", s.balloons_drawing.to_string());
            push(&mut v, "Opacity", bits(s.opacity));
            push(&mut v, "MultipleSkyWorkaroundFix", b(s.multiple_sky_workaround_fix));
            e = s
                .balloons
                .iter()
                .map(|k| format!("a={} v={} p={} d={} s={} f={} t={}", b(k.active), k.variant, vb(k.pos), bits(k.depth), bits(k.speed), k.frame, k.tex))
                .collect();
        }
        "Slime" => {
            let s = reg.get_as_mut::<SlimeSky>(name).unwrap();
            push(&mut v, "_isActive", b(s.active));
            push(&mut v, "_isLeaving", b(s.leaving));
            push(&mut v, "_slimesRemaining", s.slimes_remaining.to_string());
            e = s.slimes.iter().map(|k| format!("a={} p={} d={} s={} f={} t={}", b(k.active), vb(k.pos), bits(k.depth), bits(k.speed), k.frame, k.tex)).collect();
        }
        other => panic!("no port view for {other}"),
    }
    (v, e)
}

struct Fail {
    label: String,
    tick: usize,
    what: String,
    field: String,
    vanilla: String,
    port: String,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: evt_sweep_check <evt-sweep log> [--list N]").clone();
    let list: usize = args.iter().position(|a| a == "--list").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(40);
    // `--dump <label> <tick>`: the port's canonical draw lines and element lines for one state and tick.
    let dump: Option<(String, usize)> = args.iter().position(|a| a == "--dump").map(|i| (args[i + 1].clone(), args[i + 2].parse().unwrap()));

    let (order, states, sizes) = read(&path);
    let mut fails: Vec<Fail> = Vec::new();
    let mut fields_checked = 0usize;
    let mut not_modelled = 0usize;
    let mut ticks_pass = 0usize;
    let mut ticks_total = 0usize;
    let mut per_sky: BTreeMap<String, (usize, usize)> = BTreeMap::new();

    for label in &order {
        let p = &states[label];
        let fails_before = fails.len();
        if let Some(first) = p.throws.first() {
            // One fail per state: the throw repeats every tick of a draw that vanilla cannot run headless.
            fails.push(Fail { label: label.clone(), tick: 0, what: "vanilla throw".into(), field: format!("{} throws", p.throws.len()), vanilla: first.clone(), port: "-".into() });
        }
        let w = world(&p.inputs);
        let mut reg = SkyRegistry::new();
        reg.bind(&p.name, make_sky(&p.name, &sizes, &p.inputs));
        reg.reset();
        reg.activate_with(&p.name, &w, [0.0, 0.0]).expect("activate");

        for k in 0..TICKS {
            if k == DEACTIVATE_AT {
                reg.deactivate(&p.name).expect("deactivate");
            }
            reg.update(&w);
            ticks_total += 1;
            let before = fails.len();

            if let Some(vf) = p.st.get(&k) {
                let (pv, pe) = port_view(&mut reg, &p.name);
                for (key, port) in &pv {
                    match vf.get(key) {
                        None => not_modelled += 1,
                        Some(v) if v == "missing" => not_modelled += 1,
                        Some(v) => {
                            fields_checked += 1;
                            if v != port {
                                fails.push(Fail { label: label.clone(), tick: k, what: "state".into(), field: key.clone(), vanilla: v.clone(), port: port.clone() });
                            }
                        }
                    }
                }
                if let Some((vn, vh)) = p.arr.get(&k) {
                    let ph = fnv(&pe);
                    if *vn != pe.len() {
                        fails.push(Fail { label: label.clone(), tick: k, what: "elements".into(), field: "count".into(), vanilla: vn.to_string(), port: pe.len().to_string() });
                    }
                    if *vh != ph {
                        let mut shown = false;
                        for (i, line) in pe.iter().enumerate() {
                            if let Some(vl) = p.elem.get(&(k, i)) {
                                if vl != line {
                                    fails.push(Fail { label: label.clone(), tick: k, what: format!("element {i}"), field: "line".into(), vanilla: vl.clone(), port: line.clone() });
                                    shown = true;
                                    break;
                                }
                            }
                        }
                        if !shown {
                            fails.push(Fail { label: label.clone(), tick: k, what: "elements".into(), field: "digest".into(), vanilla: vh.clone(), port: ph });
                        }
                    }
                }
            }

            // Draws: the four depth-band calls of SkyManager.
            let mut out = Vec::new();
            reg.reset_depth_tracker();
            reg.draw_to_depth(&w, 6.0, &mut out);
            reg.draw_to_depth(&w, 4.5, &mut out);
            reg.draw_to_depth(&w, 3.0, &mut out);
            reg.draw_remaining_depth(&w, &mut out);
            let (pn, ph) = digest(&out);
            if let Some((dl, dt)) = &dump {
                if dl == label && *dt == k {
                    for d in &out {
                        println!("[port-draw] {}", d.canonical());
                    }
                    let (_, pe) = port_view(&mut reg, &p.name);
                    for l in &pe {
                        println!("[port-elem] {l}");
                    }
                }
            }
            let ph = format!("{ph:016x}");
            match p.draw.get(&k) {
                Some((vn, vh)) => {
                    if *vn != pn {
                        fails.push(Fail { label: label.clone(), tick: k, what: "draws".into(), field: "count".into(), vanilla: vn.to_string(), port: pn.to_string() });
                    }
                    if *vh != ph {
                        fails.push(Fail { label: label.clone(), tick: k, what: "draws".into(), field: "digest".into(), vanilla: vh.clone(), port: ph });
                    }
                }
                None => fails.push(Fail { label: label.clone(), tick: k, what: "draws".into(), field: "line".into(), vanilla: "missing".into(), port: format!("{pn}/{ph}") }),
            }
            if fails.len() == before {
                ticks_pass += 1;
            }
        }
        let entry = per_sky.entry(canon(&p.name).to_string()).or_insert((0, 0));
        entry.1 += 1;
        if fails.len() == fails_before {
            entry.0 += 1;
        }
    }

    let states_pass: usize = per_sky.values().map(|v| v.0).sum();
    println!(
        "event sky states PASS {}/{}, ticks PASS {}/{}, fields checked {}, fields not modelled {}",
        states_pass,
        order.len(),
        ticks_pass,
        ticks_total,
        fields_checked,
        not_modelled
    );
    for (name, (pass, total)) in &per_sky {
        println!("  {name} PASS {pass}/{total}");
    }
    println!("mismatches {}", fails.len());
    for f in fails.iter().take(list) {
        println!("  FAIL {} t={} {} field={} vanilla={} port={}", f.label, f.tick, f.what, f.field, f.vanilla, f.port);
    }
    if fails.is_empty() {
        println!("evt sweep PASS");
    }
}
