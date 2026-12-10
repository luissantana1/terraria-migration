//! Plan 69, 7b part 2: the port's dust and gore draw lists (`trs_present::dust_draw`, `gore_draw`) against vanilla's
//! recorded `SpriteBatch.Draw` calls (`DRAW_RECORD`), for the same pools under the same constant light (white: the
//! `Main.gameMenu` path of `Lighting.GetColor`, the stub both sides use).
//!
//! Usage: `cargo run -p trs_present --example dust_draw_check -- <check dir> <record.jsonl>`
//!
//! The check dir comes from the probe's `DRAW_CHECK` mode (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbeDrawCheck`):
//! `dust.jsonl` (header and the dust before the draw), `dust_after.jsonl` (the dust after it: the active flags) and
//! `gore.jsonl` (header, the sheet sizes, the gore before the draw). The record holds the marks `dust`, `gore` and
//! `gore behind` and the draws of `DrawDust`, `DrawGore` and `DrawGoreBehind`. Compared field by field: texture, source
//! rectangle, position, size (source times scale), rotation, origin, colour (bytes), effects, and the order (the index).
//! The state dump's floats are IEEE bits; the record's are decimal (read back to f32).

use std::collections::BTreeMap;

use trs_present::dust::{Color, Dust, DustPool, Rect, Vec2};
use trs_present::dust_draw::{draw_dust, DrawEnv, DustSprite};
use trs_present::gore::{Gore, GoreFrame, GorePool};
use trs_present::gore_draw::{draw_gore, draw_gore_behind, GoreDrawEnv};
use trs_render::{Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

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
        shader: match j.get("dye").int() { 0 => None, d => Some(d as u32) },
        custom_data: Default::default(),
        first_frame: j.get("first_frame").boolean(),
        ext: Default::default(),
    }
}

const DUST_TEX: TextureId = TextureId(1);

fn gore_tex(kind: i32) -> TextureId {
    TextureId(1000 + kind as u32)
}

/// The constant light of `Lighting.GetColor` under `Main.gameMenu`: `Color.White`.
fn white(_x: i32, _y: i32) -> Color {
    Color::new(255, 255, 255, 255)
}

fn lines(path: &str) -> Vec<J> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(parse_line)
        .collect()
}

fn gore_from_json(j: &J) -> Gore {
    let fr = j.get("frame").arr();
    Gore {
        gore_index: j.get("i").int() as i32,
        position: Vec2 { x: j.get("px").flt(), y: j.get("py").flt() },
        velocity: Vec2 { x: j.get("vx").flt(), y: j.get("vy").flt() },
        rotation: j.get("rotation").flt(),
        scale: j.get("scale").flt(),
        alpha: j.get("alpha").int() as i32,
        kind: j.get("type").int() as i32,
        light: j.get("light").flt(),
        active: j.get("active").boolean(),
        sticky: j.get("sticky").boolean(),
        time_left: j.get("time_left").int() as i32,
        behind_tiles: j.get("behind_tiles").boolean(),
        frame_counter: j.get("frame_counter").int() as u8,
        frame: GoreFrame {
            columns: fr[0].int() as u8,
            rows: fr[1].int() as u8,
            current_column: fr[2].int() as u8,
            current_row: fr[3].int() as u8,
            padding_x: fr[4].int() as i32,
            padding_y: fr[5].int() as i32,
        },
        ext: Default::default(),
    }
}

// The record is JSON with decimal floats, so it is read by key rather than by the state parser.
fn raw<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":");
    let at = line.find(&pat)? + pat.len();
    let rest = &line[at..];
    if rest.starts_with('[') {
        Some(&rest[..rest.find(']')? + 1])
    } else {
        let end = rest.find(|c| c == ',' || c == '}').unwrap_or(rest.len());
        Some(&rest[..end])
    }
}

fn nums(s: &str) -> Vec<f64> {
    s.trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.trim().parse::<f64>().expect("number"))
        .collect()
}

#[derive(Debug)]
struct Draw {
    caller: String,
    tex: String,
    src: [f32; 4],
    pos: [f32; 2],
    scale: [f32; 2],
    rot: f32,
    origin: [f32; 2],
    color: [u8; 4],
    fx: i64,
    /// The record's `"shader"`: the registry index of the dust's dye, 0 none, -1 outside the registry (team armour).
    shader: i64,
}

/// The record split by its marks: (mark, draws) in order.
fn record(path: &str) -> Vec<(String, Vec<Draw>)> {
    let mut out: Vec<(String, Vec<Draw>)> = Vec::new();
    for line in std::fs::read_to_string(path).expect("record").lines() {
        if let Some(m) = raw(line, "mark") {
            out.push((m.trim_matches('"').to_string(), Vec::new()));
            continue;
        }
        let Some(section) = out.last_mut() else { continue };
        let f32s = |k: &str| nums(raw(line, k).expect(k)).iter().map(|v| *v as f32).collect::<Vec<f32>>();
        let src = f32s("src");
        let pos = f32s("dst");
        let scale = f32s("scale");
        let origin = f32s("origin");
        let color = nums(raw(line, "color").expect("color"));
        section.1.push(Draw {
            caller: raw(line, "caller").expect("caller").trim_matches('"').to_string(),
            tex: raw(line, "tex").expect("tex").trim_matches('"').to_string(),
            src: [src[0], src[1], src[2], src[3]],
            pos: [pos[0], pos[1]],
            scale: [scale[0], scale[1]],
            rot: f32s("rot")[0],
            origin: [origin[0], origin[1]],
            color: [color[0] as u8, color[1] as u8, color[2] as u8, color[3] as u8],
            fx: raw(line, "fx").expect("fx").parse().expect("fx int"),
            shader: raw(line, "shader").map_or(0, |v| v.parse().expect("shader int")),
        });
    }
    out
}

#[derive(Default)]
struct Tally {
    draws: usize,
    mismatched: usize,
    fields: BTreeMap<&'static str, usize>,
    first: Vec<String>,
}

impl Tally {
    fn check(&mut self, idx: usize, field: &'static str, ok: bool, detail: impl FnOnce() -> String) -> bool {
        if !ok {
            *self.fields.entry(field).or_default() += 1;
            if self.first.len() < 12 {
                self.first.push(format!("#{idx} {field}: {}", detail()));
            }
        }
        ok
    }

    fn print(&self, name: &str) {
        println!("[{name}] draws {}, draws with a mismatch {}", self.draws, self.mismatched);
        for (f, n) in &self.fields {
            println!("[{name}]   {f}: {n} mismatches");
        }
        for s in &self.first {
            println!("[{name}]   first: {s}");
        }
    }
}

/// Compares one port sprite with one record draw, field by field.
fn compare(idx: usize, port: &Sprite, shader: Option<u32>, rec: &Draw, tex_name: &str, t: &mut Tally) {
    let mut bad = false;
    bad |= !t.check(idx, "texture", port.texture == TextureId(0) || rec.tex == tex_name, || rec.tex.clone());
    bad |= !t.check(idx, "src", port.src == rec.src, || format!("port {:?} rec {:?}", port.src, rec.src));
    bad |= !t.check(idx, "position", port.dst[0] == rec.pos[0] && port.dst[1] == rec.pos[1], || {
        format!("port {:?} rec {:?}", &port.dst[..2], rec.pos)
    });
    let size_ok = port.dst[2] == rec.src[2] * rec.scale[0] && port.dst[3] == rec.src[3] * rec.scale[1];
    bad |= !t.check(idx, "size (src * scale)", size_ok, || format!("port {:?} rec src {:?} scale {:?}", &port.dst[2..], rec.src, rec.scale));
    bad |= !t.check(idx, "rotation", port.rot == rec.rot, || format!("port {} rec {}", port.rot, rec.rot));
    bad |= !t.check(idx, "origin", port.origin == rec.origin, || format!("port {:?} rec {:?}", port.origin, rec.origin));
    let bytes: [u8; 4] = [0, 1, 2, 3].map(|k| (port.color[k] * 255.0).round() as u8);
    bad |= !t.check(idx, "colour", bytes == rec.color, || format!("port {:?} rec {:?} (port f32 {:?})", bytes, rec.color, port.color));
    let fx_ok = (rec.fx == 0) == (!port.flip_x && !port.flip_y);
    bad |= !t.check(idx, "effects", fx_ok, || format!("rec fx {}", rec.fx));
    // The dye: the record's registry index against the port's (plan 69, 7g3 g item 5). A team dye's secondary shader is outside
    // the registry (-1 in the record) and the port draws it plain; the port's own dye is the pass `dust_dye` gives the index.
    let want = match (rec.shader, shader) {
        (0, None) => Some(trs_render::ShaderId::NONE),
        (-1, Some(_)) => Some(trs_render::ShaderId::NONE),
        (r, Some(p)) if r == p as i64 => Some(trs_present::dust_dye::dust_shader_id(p)),
        _ => None,
    };
    bad |= !t.check(idx, "shader", want.is_some(), || format!("record {} port {:?}", rec.shader, shader));
    if let (Some(w), Some(p)) = (want, shader) {
        let got = trs_present::dust_dye::dust_shader_id(p);
        bad |= !t.check(idx, "shader pass", w == got, || format!("want {w:?} got {got:?}"));
    }
    t.draws += 1;
    if bad {
        t.mismatched += 1;
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("usage: dust_draw_check <check dir> <record.jsonl>");
    let rec_path = args.next().expect("usage: dust_draw_check <check dir> <record.jsonl>");
    let rec = record(&rec_path);
    let sections: BTreeMap<String, &Vec<Draw>> = rec.iter().map(|(m, d)| (m.clone(), d)).collect();
    let dust_rec: Vec<&Draw> = sections["dust"].iter().collect();
    assert!(sections["dust"].iter().all(|d| d.caller == "DrawDust"), "dust section holds other callers");
    assert!(sections.get("gore").into_iter().chain(sections.get("gore behind")).flat_map(|v| v.iter()).all(|d| d.caller.starts_with("DrawGore")), "gore section holds other callers");
    let gore_rec: Vec<&Draw> = sections["gore"].iter().chain(sections.get("gore behind").into_iter().flat_map(|v| v.iter())).collect();

    // Dust: the pool before the draw, the draw, the active flags after it.
    let dust_lines = lines(&format!("{dir}/dust.jsonl"));
    let header = dust_lines[0].get("header");
    let env = DrawEnv {
        screen_position: Vec2 { x: header.get("screen_position").arr()[0].flt(), y: header.get("screen_position").arr()[1].flt() },
        screen_width: header.get("screen_width").int() as i32,
        screen_height: header.get("screen_height").int() as i32,
        max_dust_to_draw: header.get("max_dust_to_draw").int() as i32,
        mouse_text_color: header.get("mouse_text_color").int() as u8,
        day_time: header.get("day_time").boolean(),
        disco: [0, 0, 0],
        dust_texture: DUST_TEX,
    };
    let mut pool = DustPool::new(6000);
    for j in &dust_lines[1..] {
        let i = j.get("i").int() as usize;
        pool.dust[i] = dust_from_json(j);
    }
    // The light: the probe's light.jsonl when it was run with DRAW_LIGHT (the engine's light per tile), else white.
    let missing = std::cell::Cell::new(0usize);
    let light_map: Option<std::collections::HashMap<(i32, i32), Color>> = std::fs::read_to_string(format!("{dir}/light.jsonl"))
        .ok()
        .map(|s| {
            s.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| {
                    let j = parse_line(l);
                    ((j.get("x").int() as i32, j.get("y").int() as i32), color_of(j.get("color")))
                })
                .collect()
        });
    let light = |x: i32, y: i32| -> Color {
        match &light_map {
            Some(m) => m.get(&(x, y)).copied().unwrap_or_else(|| {
                missing.set(missing.get() + 1);
                Color::TRANSPARENT
            }),
            None => white(x, y),
        }
    };
    println!("[light] {}", if light_map.is_some() { "engine light from light.jsonl" } else { "constant white (gameMenu path)" });
    let mut rng = UnifiedRandom::new(1);
    let mut dust_out: Vec<DustSprite> = Vec::new();
    draw_dust(&mut pool, &env, &light, &mut rng, &mut dust_out);
    let mut t = Tally::default();
    for (idx, (ds, rd)) in dust_out.iter().zip(dust_rec.iter()).enumerate() {
        compare(idx, &ds.sprite, ds.shader, rd, "Images/Dust", &mut t);
    }
    t.check(0, "count", dust_out.len() == dust_rec.len(), || format!("port {} rec {}", dust_out.len(), dust_rec.len()));
    t.print("dust");
    let shader_count = dust_out.iter().filter(|d| d.shader.is_some()).count();
    println!("[dust] sprites with a dye (shader): {shader_count}");

    // Active flags after DrawDust (vanilla deactivates a dust outside the budget rectangle or with a black colour).
    let after: std::collections::BTreeSet<usize> = lines(&format!("{dir}/dust_after.jsonl"))
        .iter()
        .map(|j| j.get("i").int() as usize)
        .collect();
    let port_after: std::collections::BTreeSet<usize> = (0..6000).filter(|&i| pool.dust[i].active).collect();
    let active_diff = after.symmetric_difference(&port_after).count();
    println!("[dust] active flags after the draw: {active_diff} mismatches ({} vanilla active, {} port active)", after.len(), port_after.len());

    // Gore: the pool before the draws, then DrawGore and DrawGoreBehind in that order.
    let gore_lines = lines(&format!("{dir}/gore.jsonl"));
    let mut sizes: Vec<Option<(i32, i32)>> = vec![None; 1407];
    let mut gpool = GorePool::new(600);
    for j in &gore_lines {
        if !j.has("tex") {
            continue;
        }
        let t_id = j.get("tex").int() as usize;
        sizes[t_id] = match j.get("size") {
            J::Null => None,
            a => Some((a.arr()[0].int() as i32, a.arr()[1].int() as i32)),
        };
    }
    for j in gore_lines.iter().filter(|j| j.has("i")) {
        let i = j.get("i").int() as usize;
        gpool.gore[i] = gore_from_json(j);
    }
    let genv = GoreDrawEnv { screen_position: env.screen_position };
    let texture = |k: i32| gore_tex(k);
    let size = |k: i32| sizes.get(k as usize).copied().flatten();
    let mut gore_out: Vec<Sprite> = Vec::new();
    let res = draw_gore(&gpool, &genv, &light, &texture, &size, &mut gore_out);
    let n_front = gore_out.len();
    draw_gore_behind(&gpool, &genv, &light, &texture, &size, &mut gore_out);
    println!("[gore] drip gores left for the behind pass (drawBackGore): {}", res.draw_back_gore);
    let mut g = Tally::default();
    for (idx, (s, rd)) in gore_out.iter().zip(gore_rec.iter()).enumerate() {
        let k = (s.texture.0 - 1000) as i32;
        compare(idx, s, None, rd, &format!("Images/Gore_{k}"), &mut g);
    }
    g.check(0, "count", gore_out.len() == gore_rec.len(), || format!("port {} rec {}", gore_out.len(), gore_rec.len()));
    g.print("gore");
    println!("[light] lookups outside the dump: {}", missing.get());
    println!("[gore] port draws: {} in DrawGore, {} in DrawGoreBehind; record: {} and {}", n_front, gore_out.len() - n_front,
        sections["gore"].len(), sections.get("gore behind").map_or(0, |v| v.len()));
}
