//! Plan 69, 7b data check: the port's `new_dust` and `update_dust` against vanilla's `Dust.NewDust` and `Dust.UpdateDust`,
//! run headless by the probe's `DUST_DUMP` mode (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbeDust`).
//!
//! Usage: `cargo run -p trs_present --example dust_check -- <dump dir>`
//!
//! The dump holds `fixture.jsonl` (the tile window, the player, the scalar header), `spawn.jsonl` (each vanilla NewDust
//! call with its arguments and the slot right after it) and `update.jsonl` (the dust after the spawns, then the statics and
//! the dust after each UpdateDust tick). Floats are compared by their IEEE bits: the target is exact equality.
//! The JSON is read by a small parser here (the format is flat: objects, arrays, numbers, booleans and strings).

use std::collections::{BTreeMap, HashMap};

use trs_present::dust::{
    new_dust, update_dust, Color, Dust, DustEnv, DustPool, DustStatics, DustWorld, NpcView, PlayerView, ProjectileView,
    Rect, Spawn, TileFlags, Vec2,
};
use trs_world::rng::UnifiedRandom;

// ---------------------------------------------------------------- minimal JSON

#[derive(Debug, Clone)]
enum J {
    Null,
    Bool(bool),
    Num(i64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    fn get(&self, key: &str) -> &J {
        match self {
            J::Obj(v) => v.iter().find(|(k, _)| k == key).map(|(_, x)| x).unwrap_or(&J::Null),
            _ => &J::Null,
        }
    }
    fn int(&self) -> i64 {
        match self {
            J::Num(n) => *n,
            J::Bool(b) => *b as i64,
            other => panic!("not a number: {other:?}"),
        }
    }
    fn flt(&self) -> f32 {
        f32::from_bits(self.int() as i32 as u32)
    }
    fn boolean(&self) -> bool {
        match self {
            J::Bool(b) => *b,
            J::Num(n) => *n != 0,
            other => panic!("not a bool: {other:?}"),
        }
    }
    fn arr(&self) -> &[J] {
        match self {
            J::Arr(v) => v,
            other => panic!("not an array: {other:?}"),
        }
    }
    fn has(&self, key: &str) -> bool {
        matches!(self, J::Obj(v) if v.iter().any(|(k, _)| k == key))
    }
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && (self.b[self.i] as char).is_whitespace() {
            self.i += 1;
        }
    }
    fn value(&mut self) -> J {
        self.ws();
        match self.b[self.i] {
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.ws();
                    if self.b[self.i] == b'}' {
                        self.i += 1;
                        break;
                    }
                    let k = match self.value() {
                        J::Str(s) => s,
                        other => panic!("object key: {other:?}"),
                    };
                    self.ws();
                    assert_eq!(self.b[self.i], b':');
                    self.i += 1;
                    let x = self.value();
                    v.push((k, x));
                    self.ws();
                    if self.b[self.i] == b',' {
                        self.i += 1;
                    }
                }
                J::Obj(v)
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.ws();
                    if self.b[self.i] == b']' {
                        self.i += 1;
                        break;
                    }
                    v.push(self.value());
                    self.ws();
                    if self.b[self.i] == b',' {
                        self.i += 1;
                    }
                }
                J::Arr(v)
            }
            b'"' => {
                self.i += 1;
                let s = self.i;
                while self.b[self.i] != b'"' {
                    self.i += 1;
                }
                let out = String::from_utf8_lossy(&self.b[s..self.i]).into_owned();
                self.i += 1;
                J::Str(out)
            }
            b't' => {
                self.i += 4;
                J::Bool(true)
            }
            b'f' => {
                self.i += 5;
                J::Bool(false)
            }
            b'n' => {
                self.i += 4;
                J::Null
            }
            _ => {
                let s = self.i;
                while self.i < self.b.len() && (self.b[self.i] == b'-' || self.b[self.i].is_ascii_digit()) {
                    self.i += 1;
                }
                J::Num(std::str::from_utf8(&self.b[s..self.i]).unwrap().parse().unwrap())
            }
        }
    }
}

fn parse_line(s: &str) -> J {
    P { b: s.as_bytes(), i: 0 }.value()
}

// ---------------------------------------------------------------- fixture world

/// The tile window, the player and the light of the dump. Vanilla's `Lighting.GetColor` returns `Color.White` on the
/// menu flag, so the light is the constant white. Tiles outside the window are null (`None`), as vanilla's would be.
struct FixtureWorld {
    tiles: HashMap<(i32, i32), TileFlags>,
    player: PlayerView,
    light: Color,
    add_light_calls: usize,
    add_torch_calls: usize,
    /// Plan 69, 7g6 s2: the `AddLight` calls of the pass in progress, torch calls resolved to their colour.
    lights: Vec<(i32, i32, [f32; 3])>,
}

impl DustWorld for FixtureWorld {
    fn max_tiles_x(&self) -> i32 {
        4200
    }
    fn max_tiles_y(&self) -> i32 {
        1200
    }
    fn tile(&self, x: i32, y: i32) -> Option<TileFlags> {
        self.tiles.get(&(x, y)).copied()
    }
    fn light_color(&self, _x: i32, _y: i32) -> Color {
        self.light
    }
    fn my_player(&self) -> usize {
        0
    }
    fn player(&self, i: usize) -> PlayerView {
        if i == 0 {
            self.player
        } else {
            PlayerView::default()
        }
    }
    fn projectile(&self, _i: usize) -> ProjectileView {
        ProjectileView::default()
    }
    fn npc(&self, _i: usize) -> NpcView {
        NpcView::default()
    }
    fn add_light(&mut self, i: i32, j: i32, r: f32, g: f32, b: f32) {
        self.add_light_calls += 1;
        self.lights.push((i, j, [r, g, b]));
    }
    fn add_light_torch(&mut self, i: i32, j: i32, torch_id: i32, amount: f32) {
        self.add_torch_calls += 1;
        self.lights.push((i, j, trs_world::light::torch_light(&trs_world::draw::DrawEnv::default(), torch_id, amount)));
    }
}

fn vec2(j: &J) -> Vec2 {
    let a = j.arr();
    Vec2 { x: a[0].flt(), y: a[1].flt() }
}

fn color_of(j: &J) -> Color {
    let a = j.arr();
    Color { r: a[0].int() as u8, g: a[1].int() as u8, b: a[2].int() as u8, a: a[3].int() as u8 }
}

fn rect_of(j: &J) -> Rect {
    let a = j.arr();
    Rect { x: a[0].int() as i32, y: a[1].int() as i32, width: a[2].int() as i32, height: a[3].int() as i32 }
}

// ---------------------------------------------------------------- comparison

/// One field that differs: (name, vanilla, port).
type Diff = (&'static str, String, String);

fn dust_diffs(v: &J, d: &Dust) -> Vec<Diff> {
    let mut out = Vec::new();
    let mut f = |name: &'static str, a: String, b: String| {
        if a != b {
            out.push((name, a, b));
        }
    };
    let vf = |j: &J| format!("{:#010x}", j.int() as i32 as u32);
    let pf = |x: f32| format!("{:#010x}", x.to_bits());
    f("active", format!("{}", v.get("active").boolean()), format!("{}", d.active));
    f("type", format!("{}", v.get("type").int()), format!("{}", d.kind));
    f("px", vf(v.get("px")), pf(d.position.x));
    f("py", vf(v.get("py")), pf(d.position.y));
    f("vx", vf(v.get("vx")), pf(d.velocity.x));
    f("vy", vf(v.get("vy")), pf(d.velocity.y));
    f("scale", vf(v.get("scale")), pf(d.scale));
    f("alpha", format!("{}", v.get("alpha").int()), format!("{}", d.alpha));
    f("rotation", vf(v.get("rotation")), pf(d.rotation));
    f("fade_in", vf(v.get("fade_in")), pf(d.fade_in));
    let fr = rect_of(v.get("frame"));
    f("frame", format!("{fr:?}"), format!("{:?}", d.frame));
    f("no_gravity", format!("{}", v.get("no_gravity").boolean()), format!("{}", d.no_gravity));
    f("no_light", format!("{}", v.get("no_light").boolean()), format!("{}", d.no_light));
    f("no_light_emittance", format!("{}", v.get("no_light_emittance").boolean()), format!("{}", d.no_light_emittance));
    f("full_bright", format!("{}", v.get("full_bright").boolean()), format!("{}", d.full_bright));
    let c = color_of(v.get("color"));
    f("color", format!("{c:?}"), format!("{:?}", d.color));
    f("first_frame", format!("{}", v.get("first_frame").boolean()), format!("{}", d.first_frame));
    out
}

#[derive(Default)]
struct Tally {
    compared: usize,
    mismatched_slots: usize,
    per_field: BTreeMap<&'static str, usize>,
    per_type: BTreeMap<i64, usize>,
    first: Option<String>,
}

impl Tally {
    fn record(&mut self, kind: i64, where_: &str, diffs: &[Diff]) {
        self.compared += 1;
        if diffs.is_empty() {
            return;
        }
        self.mismatched_slots += 1;
        *self.per_type.entry(kind).or_default() += 1;
        for (name, a, b) in diffs {
            *self.per_field.entry(name).or_default() += 1;
            if self.first.is_none() {
                self.first = Some(format!("{where_} type {kind} field {name}: vanilla {a} port {b}"));
            }
        }
    }
}

// ---------------------------------------------------------------- the check

fn main() {
    let dir = std::env::args().nth(1).expect("usage: dust_check <dump dir>");
    let read = |name: &str| -> Vec<J> {
        std::fs::read_to_string(format!("{dir}/{name}"))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(parse_line)
            .collect()
    };

    // Fixture: header, tiles, player.
    let fixture = read("fixture.jsonl");
    let header = fixture[0].get("header").clone();
    let mut tiles = HashMap::new();
    let mut player = PlayerView::default();
    for line in &fixture[1..] {
        if line.has("tile") {
            let t = line.get("tile").arr();
            let flags = TileFlags {
                active: line.get("active").boolean(),
                in_active: line.get("in_active").boolean(),
                solid: line.get("solid").boolean(),
                solid_top: line.get("solid_top").boolean(),
                half_brick: line.get("half_brick").boolean(),
                slope: line.get("slope").int() as u8,
                liquid: line.get("liquid").int() as u8,
                honey: false,
                lava: false,
            };
            tiles.insert((t[0].int() as i32, t[1].int() as i32), flags);
        } else if line.has("player") {
            let p = line.get("player");
            player = PlayerView {
                position: vec2(p.get("position")),
                old_position: vec2(p.get("old_position")),
                velocity: vec2(p.get("velocity")),
                center: vec2(p.get("center")),
                wet: p.get("wet").boolean(),
                ..PlayerView::default()
            };
        }
    }
    let seed_spawn = header.get("seed_spawn").int() as i32;
    let seed_update = header.get("seed_update").int() as i32;
    let ticks = header.get("ticks").int() as usize;
    let capacity = header.get("capacity").int() as usize;
    let max_draw = header.get("max_dust_to_draw").int() as i32;
    let sp = vec2(header.get("screen_position"));
    let mut world = FixtureWorld {
        tiles,
        player,
        light: Color { r: 255, g: 255, b: 255, a: 255 },
        add_light_calls: 0,
        add_torch_calls: 0,
        lights: Vec::new(),
    };
    println!("[dust_check] fixture: {} tiles, header ticks {ticks}, capacity {capacity}, maxDustToDraw {max_draw}", world.tiles.len());

    // Spawn path: vanilla's NewDust calls replayed on a fresh pool with the same seed.
    let spawn_env = DustEnv {
        game_menu: false,
        game_paused: false,
        generating_world: false,
        server: false,
        screen_position: sp,
        screen_width: 800,
        screen_height: 600,
        max_dust_to_draw: max_draw,
        child_safety_enabled: false,
        sandstorm_visuals: false,
    };
    let mut pool = DustPool::new(capacity);
    let mut rng = UnifiedRandom::new(seed_spawn);
    let mut spawn_tally = Tally::default();
    let mut spawn_types = std::collections::BTreeSet::new();
    let spawns = read("spawn.jsonl");
    for line in &spawns {
        let kind = line.get("type").int();
        let a = line.get("args");
        let s = Spawn {
            position: vec2(a.get("position")),
            width: a.get("width").int() as i32,
            height: a.get("height").int() as i32,
            kind: kind as i32,
            speed_x: a.get("speed").arr()[0].flt(),
            speed_y: a.get("speed").arr()[1].flt(),
            alpha: a.get("alpha").int() as i32,
            color: color_of(a.get("color")),
            scale: a.get("scale").flt(),
        };
        let ret = new_dust(&mut pool, &spawn_env, &mut world, &mut rng, s) as i64;
        let vret = line.get("ret").int();
        let mut diffs: Vec<Diff> = Vec::new();
        if ret != vret {
            diffs.push(("ret", format!("{vret}"), format!("{ret}")));
        }
        let vslot = line.get("slot");
        let rslot = &pool.dust[vret as usize];
        diffs.extend(dust_diffs(vslot, rslot));
        if !diffs.is_empty() && std::env::var("DUST_CHECK_VERBOSE").is_ok() && spawn_tally.mismatched_slots < 4 {
            println!("  spawn call {} type {kind}: ret vanilla {vret} port {ret}, diffs {:?}", line.get("call").int(), diffs);
        }
        spawn_types.insert(kind);
        spawn_tally.record(kind, &format!("spawn call {}", line.get("call").int()), &diffs);
    }
    println!(
        "[dust_check] spawn: {} NewDust calls over {} types, rng seed {seed_spawn}: slots compared {}, mismatched calls {}",
        spawns.len(),
        spawn_types.len(),
        spawn_tally.compared,
        spawn_tally.mismatched_slots
    );
    report(&spawn_tally);

    // Update path: the dump's initial dust and statics, then `ticks` UpdateDust passes with the same seed.
    let update_env = DustEnv { game_menu: true, ..spawn_env };
    let mut pool = DustPool::new(capacity);
    let mut rng = UnifiedRandom::new(seed_update);
    let updates = read("update.jsonl");
    let mut events = updates.iter();
    let init = events.next().expect("update.jsonl: no init line");
    let st = init.get("init");
    pool.statics = DustStatics {
        d_count: st.get("dCount").flt(),
        lava_bubbles: st.get("lava_bubbles").int() as i32,
        snow_dust: st.get("snow_dust").int() as i32,
        sandstorm_count: st.get("sandstorm_count").int() as i32,
    };
    // Tick 0 lines are the initial dust (they carry "i" and "tick": 0); later lines are grouped by tick.
    let mut per_tick: Vec<(i64, Option<&J>, Vec<&J>)> = Vec::new();
    for line in events {
        let t = line.get("tick").int();
        if line.has("i") {
            if t == 0 {
                let i = line.get("i").int() as usize;
                pool.dust[i] = dust_from_json(line);
            } else {
                per_tick.last_mut().expect("dust line before its tick header").2.push(line);
            }
        } else {
            per_tick.push((t, Some(line), Vec::new()));
        }
    }
    // Plan 69, 7g6 s2: vanilla's `AddLight` calls per tick (the probe's LIGHT_RECORD=<dir>/light.tsv), if recorded.
    let vanilla_lights: Option<BTreeMap<i64, Vec<(i32, i32, [f32; 3])>>> = std::fs::read_to_string(format!("{dir}/light.tsv")).ok().map(|text| {
        let mut m: BTreeMap<i64, Vec<(i32, i32, [f32; 3])>> = BTreeMap::new();
        for l in text.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() >= 9 && f[0] == "L" {
                m.entry(f[1].parse().unwrap()).or_default().push((f[4].parse().unwrap(), f[5].parse().unwrap(), [f[6].parse().unwrap(), f[7].parse().unwrap(), f[8].parse().unwrap()]));
            }
        }
        m
    });
    let (mut light_v, mut light_p, mut light_ticks_bad) = (0usize, 0usize, 0usize);
    let mut light_by_type: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    let mut light_examples: Vec<String> = Vec::new();
    let mut update_tally = Tally::default();
    let mut update_types = std::collections::BTreeSet::new();
    let mut tick_mismatch_ticks = 0usize;
    let mut first_tick_bad: Option<i64> = None;
    for (t, header_line, dust_lines) in &per_tick {
        world.lights.clear();
        update_dust(&mut pool, &update_env, &mut world, &mut rng);
        if let Some(vl) = &vanilla_lights {
            let empty = Vec::new();
            let v = vl.get(t).unwrap_or(&empty);
            let p = &world.lights;
            light_v += v.len();
            light_p += p.len();
            // Multiset difference (the float colours by bits), each side's extras attributed to the dust nearest its cell
            // in the tick's vanilla state.
            let key = |l: &(i32, i32, [f32; 3])| (l.0, l.1, l.2[0].to_bits(), l.2[1].to_bits(), l.2[2].to_bits());
            let mut counts: BTreeMap<(i32, i32, u32, u32, u32), i64> = BTreeMap::new();
            for l in v { *counts.entry(key(l)).or_default() += 1; }
            for l in p { *counts.entry(key(l)).or_default() -= 1; }
            let nearest = |x: i32, y: i32| -> i64 {
                dust_lines.iter().filter(|d| d.get("active").boolean()).min_by_key(|d| {
                    let (dx, dy) = ((d.get("px").flt() / 16.0) as i32 - x, (d.get("py").flt() / 16.0) as i32 - y);
                    dx * dx + dy * dy
                }).map_or(-1, |d| d.get("type").int())
            };
            let mut bad = false;
            for (k, n) in counts.iter().filter(|(_, n)| **n != 0) {
                bad = true;
                let ty = nearest(k.0, k.1);
                let e = light_by_type.entry(ty).or_default();
                if *n > 0 { e.0 += *n as usize } else { e.1 += (-*n) as usize }
                if light_examples.len() < 12 {
                    light_examples.push(format!("tick {t} cell ({},{}) rgb bits {:08x},{:08x},{:08x}: {} (near dust type {ty})", k.0, k.1, k.2, k.3, k.4, if *n > 0 { format!("vanilla only x{n}") } else { format!("port only x{}", -*n) }));
                }
            }
            if bad { light_ticks_bad += 1; }
        }
        let h = header_line.expect("tick header");
        let vs = h.get("statics");
        let rs = &pool.statics;
        let mut bad = false;
        let statics = [
            ("dCount", vs.get("dCount").flt().to_bits() == rs.d_count.to_bits()),
            ("lava_bubbles", vs.get("lava_bubbles").int() as i32 == rs.lava_bubbles),
            ("snow_dust", vs.get("snow_dust").int() as i32 == rs.snow_dust),
            ("sandstorm_count", vs.get("sandstorm_count").int() as i32 == rs.sandstorm_count),
        ];
        for (name, ok) in statics {
            if !ok {
                bad = true;
                *update_tally.per_field.entry(name).or_default() += 1;
                if update_tally.first.is_none() {
                    update_tally.first = Some(format!("tick {t} statics {name}"));
                }
            }
        }
        let active_r = pool.dust.iter().take(capacity).filter(|d| d.active).count() as i64;
        if active_r != h.get("active").int() {
            bad = true;
            *update_tally.per_field.entry("active_count").or_default() += 1;
            if update_tally.first.is_none() {
                update_tally.first = Some(format!("tick {t} active count: vanilla {} port {active_r}", h.get("active").int()));
            }
        }
        let mut listed = vec![false; capacity];
        for line in dust_lines {
            let i = line.get("i").int() as usize;
            listed[i] = true;
            let d = &pool.dust[i];
            let vtype = line.get("type").int();
            update_types.insert(vtype);
            let diffs = dust_diffs(line, d);
            update_tally.record(vtype, &format!("tick {t} slot {i}"), &diffs);
            if !diffs.is_empty() {
                bad = true;
            }
        }
        // Slots the dump does not list were never active in vanilla: the port must have them inactive too.
        for (i, d) in pool.dust.iter().take(capacity).enumerate() {
            if !listed[i] && d.active {
                bad = true;
                update_tally.record(d.kind as i64, &format!("tick {t} slot {i}"), &[("active", "false".into(), "true".into())]);
            }
        }
        if bad {
            tick_mismatch_ticks += 1;
            if first_tick_bad.is_none() {
                first_tick_bad = Some(*t);
            }
        }
    }
    println!(
        "[dust_check] update: {ticks} ticks from seed {seed_update}, {} types with dust, slots compared {}, mismatched slot-ticks {}, ticks with any mismatch {tick_mismatch_ticks}",
        update_types.len(),
        update_tally.compared,
        update_tally.mismatched_slots
    );
    if let Some(t) = first_tick_bad {
        println!("[dust_check] first mismatching tick: {t}");
    }
    report(&update_tally);
    println!(
        "[dust_check] world calls (port): add_light {}, add_light_torch {}",
        world.add_light_calls, world.add_torch_calls
    );
    if vanilla_lights.is_some() {
        println!("[dust_check] AddLight per tick: vanilla {light_v} calls, port {light_p} calls, ticks with a different list {light_ticks_bad}");
        for (ty, (vo, po)) in &light_by_type {
            println!("[dust_check]   dust type {ty}: vanilla-only {vo}, port-only {po}");
        }
        for e in &light_examples {
            println!("[dust_check]   {e}");
        }
    }
    let failed = spawn_tally.mismatched_slots + update_tally.mismatched_slots;
    println!("[dust_check] {}", if failed == 0 && update_tally.first.is_none() { "PASS: 0 mismatches" } else { "FAIL" });
}

fn dust_from_json(j: &J) -> Dust {
    let fr = rect_of(j.get("frame"));
    Dust {
        dust_index: j.get("i").int() as i32,
        position: Vec2 { x: j.get("px").flt(), y: j.get("py").flt() },
        velocity: Vec2 { x: j.get("vx").flt(), y: j.get("vy").flt() },
        fade_in: j.get("fade_in").flt(),
        no_gravity: j.get("no_gravity").boolean(),
        scale: j.get("scale").flt(),
        rotation: j.get("rotation").flt(),
        no_light: j.get("no_light").boolean(),
        no_light_emittance: j.get("no_light_emittance").boolean(),
        full_bright: j.get("full_bright").boolean(),
        active: j.get("active").boolean(),
        kind: j.get("type").int() as i32,
        color: color_of(j.get("color")),
        alpha: j.get("alpha").int() as i32,
        frame: fr,
        shader: None,
        custom_data: Default::default(),
        first_frame: j.get("first_frame").boolean(),
        ext: Default::default(),
    }
}

fn report(t: &Tally) {
    if t.mismatched_slots == 0 && t.first.is_none() {
        return;
    }
    println!("  mismatches by field: {:?}", t.per_field);
    println!("  mismatches by type: {:?}", t.per_type);
    if let Some(f) = &t.first {
        println!("  first: {f}");
    }
}
