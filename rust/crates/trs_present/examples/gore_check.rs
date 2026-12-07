//! Plan 69, 7b gore data check: the port's `new_gore`, `new_gore_direct`, `new_gore_perfect` and `update_gores` against
//! vanilla's `Gore.NewGore`, `NewGoreDirect`, `NewGorePerfect` and `Gore.Update` (through `Main`'s 600 slots), run headless
//! by the probe's `GORE_DUMP` mode (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbeGore`).
//!
//! Usage: `cargo run -p trs_present --example gore_check -- <dump dir>`
//!
//! The dump holds `fixture.jsonl` (header, gore texture sizes, the tile tables, the tile window, the light per tile, the
//! player) and `run.jsonl` (the events in order: `spawn`, `clear`, `error`, then `tick` (vanilla's update of the tick is done
//! before the marker), then the `gore` and `dust` slots of that tick). The port replays the same events on the same
//! fixture: the tile window goes into the native tile grid (`terraria_rs`, the production path for the tile collision), the
//! port's collision calls go through `tile_collision_box` and `slope_collision_box`. Floats are compared by their IEEE
//! bits: the target is exact equality. Dust spawned by gore is compared too (the dust pool of the port, as the dust check's).
//!
//! Optional: `GORE_CHECK_PLANT=<tick>:<slot>` adds 1 to the port's alpha of that gore after that tick's update (the
//! planted-difference sanity check: the run must report exactly that difference).

use std::collections::{BTreeMap, HashMap, HashSet};

use trs_present::dust::{Color, Dust, DustEnv, DustPool, DustWorld, NpcView, PlayerView, ProjectileView, Rect, TileFlags, Vec2};
use trs_present::gore::{
    new_gore, new_gore_direct, new_gore_perfect, update_gores, Gore, GoreEnv, GorePool, GoreWorld,
};
use trs_world::rng::UnifiedRandom;

use terraria_rs::tile_grid::{
    slope_collision_box, tile_collision_box, trs_tile_grid_allocate, trs_tile_grid_set_closed_door_rules,
    trs_tile_grid_set_platform_rules, trs_tile_grid_set_solid_rules, TileRecord, RECORD_SIZE,
};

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

/// The gore world of the dump: the tile window and its light, the tables, the gore texture sizes and the player. The
/// tile collision goes to the native grid (`terraria_rs`), loaded with the same window before the replay.
struct GoreFixture {
    tiles: HashMap<(i32, i32), TileFlags>,
    light: HashMap<(i32, i32), Color>,
    player: PlayerView,
    max_x: i32,
    max_y: i32,
    tex: Vec<Option<(i32, i32)>>,
    wind: f32,
    world_surface: f64,
    sounds: usize,
    ripples: usize,
    add_light_calls: usize,
    add_torch_calls: usize,
}

impl DustWorld for GoreFixture {
    fn max_tiles_x(&self) -> i32 {
        self.max_x
    }
    fn max_tiles_y(&self) -> i32 {
        self.max_y
    }
    fn tile(&self, x: i32, y: i32) -> Option<TileFlags> {
        self.tiles.get(&(x, y)).copied()
    }
    fn light_color(&self, x: i32, y: i32) -> Color {
        self.light.get(&(x, y)).copied().unwrap_or_default()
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
    fn add_light(&mut self, _i: i32, _j: i32, _r: f32, _g: f32, _b: f32) {
        self.add_light_calls += 1;
    }
    fn add_light_torch(&mut self, _i: i32, _j: i32, _torch_id: i32, _amount: f32) {
        self.add_torch_calls += 1;
    }
}

impl GoreWorld for GoreFixture {
    fn gore_texture_size(&self, kind: i32) -> Option<(i32, i32)> {
        self.tex.get(kind as usize).copied().flatten()
    }
    fn wind_for_visuals(&self) -> f32 {
        self.wind
    }
    fn world_surface(&self) -> f64 {
        self.world_surface
    }
    // Vanilla's Main.timeForVisualEffects stays 0 in the probe (Main.Update is not run).
    fn time_for_visual_effects(&self) -> f64 {
        0.0
    }
    fn tile_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, fall_through: bool, fall2: bool, grav_dir: i32) -> Vec2 {
        let (x, y) = tile_collision_box(position.x, position.y, velocity.x, velocity.y, width, height, fall_through, fall2, grav_dir, self.max_x, self.max_y)
            .expect("native tile grid is loaded");
        Vec2 { x, y }
    }
    fn slope_collision(&self, position: Vec2, velocity: Vec2, width: i32, height: i32, gravity: f32, fall: bool) -> (Vec2, Vec2) {
        let o = slope_collision_box(position.x, position.y, velocity.x, velocity.y, width, height, gravity, fall, self.max_x, self.max_y)
            .expect("native tile grid is loaded");
        if std::env::var("GORE_CHECK_TRACE").is_ok() { eprintln!("[trace] slope_collision {:?} {:?} {width}x{height} g {gravity} fall {fall} -> {:?}", position, velocity, o); }
        (Vec2 { x: o[0], y: o[1] }, Vec2 { x: o[2], y: o[3] })
    }
    fn play_sound(&mut self, _sound: i32, _x: i32, _y: i32, _style: i32) {
        self.sounds += 1;
    }
    fn queue_ripple(&mut self, _position: Vec2) {
        self.ripples += 1;
    }
}

/// The gore slot's fields against vanilla's `Gore` (the `gore` line of the dump).
fn gore_diffs(v: &J, g: &Gore) -> Vec<Diff> {
    let mut out = Vec::new();
    let mut f = |name: &'static str, a: String, b: String| {
        if a != b {
            out.push((name, a, b));
        }
    };
    let vf = |j: &J| format!("{:#010x}", j.int() as i32 as u32);
    let pf = |x: f32| format!("{:#010x}", x.to_bits());
    f("active", format!("{}", v.get("active").boolean()), format!("{}", g.active));
    f("type", format!("{}", v.get("type").int()), format!("{}", g.kind));
    f("px", vf(v.get("px")), pf(g.position.x));
    f("py", vf(v.get("py")), pf(g.position.y));
    f("vx", vf(v.get("vx")), pf(g.velocity.x));
    f("vy", vf(v.get("vy")), pf(g.velocity.y));
    f("rotation", vf(v.get("rotation")), pf(g.rotation));
    f("scale", vf(v.get("scale")), pf(g.scale));
    f("alpha", format!("{}", v.get("alpha").int()), format!("{}", g.alpha));
    f("light", vf(v.get("light")), pf(g.light));
    f("sticky", format!("{}", v.get("sticky").boolean()), format!("{}", g.sticky));
    f("time_left", format!("{}", v.get("time_left").int()), format!("{}", g.time_left));
    f("behind_tiles", format!("{}", v.get("behind_tiles").boolean()), format!("{}", g.behind_tiles));
    f("frame_counter", format!("{}", v.get("frame_counter").int()), format!("{}", g.frame_counter));
    let fr: Vec<i64> = v.get("frame").arr().iter().map(|x| x.int()).collect();
    let got = [
        i64::from(g.frame.columns),
        i64::from(g.frame.rows),
        i64::from(g.frame.current_column),
        i64::from(g.frame.current_row),
        i64::from(g.frame.padding_x),
        i64::from(g.frame.padding_y),
    ];
    f("frame", format!("{fr:?}"), format!("{got:?}"));
    out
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

/// The native tile grid of the dump: the window's tiles (present, with their header bits and liquid type), the solid
/// tables by type and the platform and door rules (zero: the window has none). Outside the window a record is absent.
fn load_native_grid(tiles: &[(i32, i32, TileRecord)], max_x: i32, max_y: i32, solid: &[u8], solid_top: &[u8]) {
    let mut ptr: *mut TileRecord = std::ptr::null_mut();
    assert_eq!(trs_tile_grid_allocate(max_x, max_y, RECORD_SIZE, &mut ptr), 0, "grid allocate");
    for (x, y, rec) in tiles {
        unsafe { *ptr.add(*x as usize * max_y as usize + *y as usize) = *rec };
    }
    let zeros = vec![0u8; solid.len()];
    assert_eq!(trs_tile_grid_set_solid_rules(solid.as_ptr(), solid_top.as_ptr(), solid.len() as i32), 0, "solid rules");
    assert_eq!(trs_tile_grid_set_platform_rules(zeros.as_ptr(), zeros.len() as i32, 18), 0, "platform rules");
    assert_eq!(trs_tile_grid_set_closed_door_rules(zeros.as_ptr(), zeros.len() as i32), 0, "door rules");
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage: gore_check <dump dir>");
    let read = |name: &str| -> Vec<J> {
        std::fs::read_to_string(format!("{dir}/{name}"))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(parse_line)
            .collect()
    };
    let plant: Option<(i64, usize)> = std::env::var("GORE_CHECK_PLANT").ok().map(|s| {
        let (t, i) = s.split_once(':').expect("GORE_CHECK_PLANT=<tick>:<slot>");
        (t.parse().unwrap(), i.parse().unwrap())
    });

    // Fixture.
    let fixture = read("fixture.jsonl");
    let h = fixture[0].get("header").clone();
    let seed = h.get("seed").int() as i32;
    let ticks = h.get("ticks").int();
    let capacity = h.get("capacity").int() as usize;
    let max_draw = h.get("max_dust_to_draw").int() as i32;
    let game_menu = h.get("game_menu").boolean();
    let sp = vec2(h.get("screen_position"));
    let max_x = h.get("max_tiles_x").int() as i32;
    let max_y = h.get("max_tiles_y").int() as i32;
    let world_surface = match h.get("world_surface_bits") {
        J::Str(s) => f64::from_bits(s.parse::<i64>().expect("world_surface_bits") as u64),
        other => panic!("world_surface_bits: {other:?}"),
    };
    let wind = f32::from_bits(h.get("wind").int() as i32 as u32);
    let gore_types = h.get("gore_types").int() as usize;
    let tile_types = h.get("tile_types").int() as usize;
    let mut tex = vec![None; gore_types];
    let mut solid = vec![0u8; tile_types];
    let mut solid_top = vec![0u8; tile_types];
    let mut tiles = HashMap::new();
    let mut native = Vec::new();
    let mut light = HashMap::new();
    let mut player = PlayerView::default();
    for line in &fixture[1..] {
        if line.has("tex") {
            let t = line.get("tex").int() as usize;
            tex[t] = if matches!(line.get("size"), J::Null) {
                None
            } else {
                let s = line.get("size").arr();
                Some((s[0].int() as i32, s[1].int() as i32))
            };
        } else if line.has("table") {
            let t = line.get("table").int() as usize;
            solid[t] = line.get("solid").boolean() as u8;
            solid_top[t] = line.get("solid_top").boolean() as u8;
        } else if line.has("tile") {
            let t = line.get("tile").arr();
            let (x, y) = (t[0].int() as i32, t[1].int() as i32);
            let flags = TileFlags {
                active: line.get("active").boolean(),
                in_active: line.get("in_active").boolean(),
                solid: false,
                solid_top: false,
                half_brick: line.get("half_brick").boolean(),
                slope: line.get("slope").int() as u8,
                liquid: line.get("liquid").int() as u8,
                honey: line.get("honey").boolean(),
                lava: line.get("lava").boolean(),
            };
            let ty = line.get("type").int() as usize;
            let flags = TileFlags { solid: solid[ty] != 0, solid_top: solid_top[ty] != 0, ..flags };
            tiles.insert((x, y), flags);
            let mut rec = TileRecord {
                tile_type: ty as u16,
                wall: line.get("wall").int() as u16,
                liquid: flags.liquid,
                frame_x: line.get("frame_x").int() as i16,
                frame_y: line.get("frame_y").int() as i16,
                present: 1,
                ..TileRecord::default()
            };
            if flags.active { rec.s_header |= 0x20; }
            if line.get("in_active").boolean() { rec.s_header |= 0x40; }
            if flags.half_brick { rec.s_header |= 0x400; }
            rec.s_header |= (u16::from(flags.slope) & 7) << 12;
            rec.b_header = ((line.get("liquid_type").int() as u8) & 3) << 5;
            native.push((x, y, rec));
        } else if line.has("light") {
            let p = line.get("light").arr();
            light.insert((p[0].int() as i32, p[1].int() as i32), color_of(line.get("color")));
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
    load_native_grid(&native, max_x, max_y, &solid, &solid_top);
    let mut world = GoreFixture {
        tiles,
        light,
        player,
        max_x,
        max_y,
        tex,
        wind,
        world_surface,
        sounds: 0,
        ripples: 0,
        add_light_calls: 0,
        add_torch_calls: 0,
    };
    println!(
        "[gore_check] fixture: {} tiles in the window ({} native records), {} gore types, menu {game_menu}, maxTiles {max_x}x{max_y}, ticks {ticks}, seed {seed}",
        world.tiles.len(),
        native.len(),
        gore_types
    );

    let env = GoreEnv { server: false, game_paused: false, generating_world: false, gore_time: 600, child_safety_enabled: false };
    let dust_env = DustEnv {
        game_menu,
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
    let mut pool = GorePool::new(capacity);
    let mut dust_pool = DustPool::new(6000);
    let mut rng = UnifiedRandom::new(seed);

    let run = read("run.jsonl");
    let mut spawn_tally = Tally::default();
    let mut gore_tally = Tally::default();
    let mut dust_tally = Tally::default();
    let mut spawn_types = BTreeMap::new();
    let mut live_types = HashSet::new();
    let mut errors = 0usize;
    let mut first_error: Option<String> = None;
    let mut ticks_done = 0usize;
    let mut unlisted_mismatch = 0usize;
    let mut dust_count_mismatch = 0usize;
    // The tick whose dump lines are being read (its update has run), with the slots listed for it.
    let mut open: Option<i64> = None;
    let mut listed_gore: HashSet<usize> = HashSet::new();
    let mut vanilla_dust_active: HashMap<usize, bool> = HashMap::new();
    let mut plant_done = false;

    // Closes the open tick: a gore slot that vanilla did not list was inactive then and after, so the port must be
    // inactive too; the active dust count must equal vanilla's.
    let finalize = |open: &mut Option<i64>,
                    listed_gore: &mut HashSet<usize>,
                    pool: &GorePool,
                    vanilla_dust_active: &HashMap<usize, bool>,
                    dust_pool: &DustPool,
                    unlisted_mismatch: &mut usize,
                    dust_count_mismatch: &mut usize,
                    first: &mut Option<String>| {
        let Some(t) = open.take() else { return };
        for i in 0..capacity {
            if !listed_gore.contains(&i) && pool.gore[i].active {
                *unlisted_mismatch += 1;
                first.get_or_insert(format!("tick {t} gore slot {i} active in the port, not listed by vanilla"));
            }
        }
        let vanilla_active = vanilla_dust_active.values().filter(|a| **a).count();
        let port_active = dust_pool.dust.iter().take(6000).filter(|d| d.active).count();
        if vanilla_active != port_active {
            *dust_count_mismatch += 1;
            first.get_or_insert(format!("tick {t} active dust: vanilla {vanilla_active} port {port_active}"));
        }
        listed_gore.clear();
    };
    let mut first_unlisted: Option<String> = None;

    for line in &run {
        let ev = line.get("ev");
        let ev = match ev {
            J::Str(s) => s.as_str(),
            _ => panic!("line without an event: {line:?}"),
        };
        if ev != "gore" && ev != "dust" {
            finalize(
                &mut open,
                &mut listed_gore,
                &pool,
                &vanilla_dust_active,
                &dust_pool,
                &mut unlisted_mismatch,
                &mut dust_count_mismatch,
                &mut first_unlisted,
            );
        }
        match ev {
            "spawn" => {
                let kind = line.get("type").int() as i32;
                let a = line.get("args");
                let pos = vec2(a.get("position"));
                let vel = vec2(a.get("velocity"));
                let scale = a.get("scale").flt();
                let how = match line.get("how") {
                    J::Str(s) => s.clone(),
                    _ => unreachable!(),
                };
                let ret = match how.as_str() {
                    "perfect" => new_gore_perfect(&mut pool, &env, &mut world, &mut rng, pos, vel, kind, scale),
                    "direct" => new_gore_direct(&mut pool, &env, &mut world, &mut rng, pos, vel, kind, scale),
                    _ => new_gore(&mut pool, &env, &mut world, &mut rng, pos, vel, kind, scale),
                };
                let mut diffs: Vec<Diff> = Vec::new();
                let vret = line.get("ret").int();
                if ret as i64 != vret {
                    diffs.push(("ret", format!("{vret}"), format!("{ret}")));
                }
                diffs.extend(gore_diffs(line.get("slot"), &pool.gore[ret]));
                *spawn_types.entry(kind).or_insert(0usize) += 1;
                let where_ = format!("spawn call {} ({how})", line.get("call").int());
                if !diffs.is_empty() && std::env::var("GORE_CHECK_VERBOSE").is_ok() && spawn_tally.mismatched_slots < 6 {
                    println!("  {where_} type {kind}: {diffs:?}");
                }
                spawn_tally.record(i64::from(kind), &where_, &diffs);
            }
            "clear" => {
                for i in 0..capacity {
                    pool.gore[i].active = false;
                }
            }
            "error" => {
                errors += 1;
                first_error.get_or_insert(format!("tick {} slot {}: {}", line.get("tick").int(), line.get("i").int(), match line.get("msg") {
                    J::Str(s) => s.clone(),
                    _ => String::new(),
                }));
            }
            "tick" => {
                let t = line.get("tick").int();
                if t > 0 {
                    update_gores(&mut pool, &mut dust_pool, &dust_env, &env, &mut world, &mut rng);
                    ticks_done += 1;
                }
                if let Some((pt, ps)) = plant {
                    if pt == t && !plant_done {
                        pool.gore[ps].alpha += 1;
                        plant_done = true;
                    }
                }
                open = Some(t);
            }
            "gore" => {
                let i = line.get("i").int() as usize;
                let t = line.get("tick").int();
                listed_gore.insert(i);
                let g = &pool.gore[i];
                if line.get("active").boolean() {
                    live_types.insert(line.get("type").int());
                }
                let diffs = gore_diffs(line, g);
                if !diffs.is_empty() && std::env::var("GORE_CHECK_VERBOSE").is_ok() && gore_tally.mismatched_slots < 6 {
                    println!("  tick {t} slot {i} type {}: {diffs:?}", line.get("type").int());
                }
                gore_tally.record(line.get("type").int(), &format!("tick {t} slot {i}"), &diffs);
            }
            "dust" => {
                let i = line.get("i").int() as usize;
                let t = line.get("tick").int();
                vanilla_dust_active.insert(i, line.get("active").boolean());
                let d = &dust_pool.dust[i];
                let diffs = dust_diffs(line, d);
                dust_tally.record(line.get("type").int(), &format!("tick {t} dust slot {i}"), &diffs);
            }
            other => panic!("unknown event {other}"),
        }
    }
    finalize(
        &mut open,
        &mut listed_gore,
        &pool,
        &vanilla_dust_active,
        &dust_pool,
        &mut unlisted_mismatch,
        &mut dust_count_mismatch,
        &mut first_unlisted,
    );

    println!(
        "[gore_check] spawns: {} calls over {} types, slots compared {}, mismatched calls {}",
        spawn_tally.compared,
        spawn_types.len(),
        spawn_tally.compared,
        spawn_tally.mismatched_slots
    );
    report(&spawn_tally);
    println!(
        "[gore_check] update: {ticks_done} ticks, gore slot-ticks compared {} over {} types with live gore, mismatched slot-ticks {}",
        gore_tally.compared,
        live_types.len(),
        gore_tally.mismatched_slots
    );
    report(&gore_tally);
    println!(
        "[gore_check] dust spawned by gore: slot-ticks compared {}, mismatched {}; active-dust count mismatches {dust_count_mismatch}; unlisted gore mismatches {unlisted_mismatch}",
        dust_tally.compared, dust_tally.mismatched_slots
    );
    report(&dust_tally);
    if let Some(f) = &first_unlisted {
        println!("  first unlisted: {f}");
    }
    println!("[gore_check] vanilla errors in Gore.Update: {errors}{}", first_error.map(|e| format!(" (first: {e})")).unwrap_or_default());
    println!("[gore_check] world calls (port): play_sound {}, queue_ripple {}, add_light_torch {}", world.sounds, world.ripples, world.add_torch_calls);
    let failed = spawn_tally.mismatched_slots + gore_tally.mismatched_slots + dust_tally.mismatched_slots + unlisted_mismatch + dust_count_mismatch + errors;
    let planted = plant.is_some();
    if planted {
        println!("[gore_check] planted difference: {}", if failed > 0 { "reported" } else { "NOT reported" });
    } else {
        println!("[gore_check] {}", if failed == 0 { "PASS: 0 mismatches" } else { "FAIL" });
    }
}

fn report(t: &Tally) {
    if t.mismatched_slots == 0 && t.first.is_none() {
        return;
    }
    println!("  mismatches by field: {:?}", t.per_field);
    let worst: Vec<String> = t.per_type.iter().take(8).map(|(k, v)| format!("{k}:{v}")).collect();
    println!("  mismatched slots in {} types (first 8: {})", t.per_type.len(), worst.join(" "));
    if let Some(f) = &t.first {
        println!("  first: {f}");
    }
}
