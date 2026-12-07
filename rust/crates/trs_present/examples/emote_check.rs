//! Plan 69, 7c part 3: the port's emote bubbles (`trs_present::emote`) against vanilla's `EmoteBubble` on the probe's
//! `EMOTE_CHECK` fixture (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbeEmoteCheck`): the same seven spawns, the same
//! entities (poses from the header), the same ticks. Compared per tick: the live bubbles (id, emote, lifetime, its start,
//! frame, frame counter) and the draws (texture, source rectangle, position, rotation, origin, colour, effects) against the
//! record's marks `emote <t>`.
//!
//! Usage: `cargo run -p trs_present --example emote_check -- <check dir> <record.jsonl>`
//! where `<check dir>` holds `emote.jsonl`. `EMOTE_CONTROL=1` plants a difference (reversed gravity on the port side); the
//! run must then report mismatches (negative control).

use trs_present::dust::Vec2;
use trs_present::draw_list::DrawList;
use trs_present::emote::{Anchor, EmoteEnv, EmotePool, EmoteSheet, EntityKind, EntityPose};
use trs_render::{Sprite, TextureId};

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

fn lines(path: &str) -> Vec<J> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(parse_line)
        .collect()
}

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
        });
    }
    out
}


// ---------------------------------------------------------------- the fixture (mirrors ProbeEmoteCheck)

fn spawn_fixture(pool: &mut EmotePool) {
    let npc = |index| Anchor::Entity { kind: EntityKind::Npc, index };
    let player = Anchor::Entity { kind: EntityKind::Player, index: 0 };
    pool.new_bubble(89, npc(0), 90);
    pool.new_bubble(3, player, 180);
    pool.new_bubble(16, npc(1), 120);
    pool.new_bubble(87, npc(0), 100);
    pool.new_bubble(5, Anchor::Pos([6000.0, 4300.0]), 60);
    // WorldUIAnchor(380, 270, 2, 2): the centre of the 2x2 tile box, (381, 271) * 16, and its size in pixels.
    pool.new_bubble(2, Anchor::Tile { pos: [6096.0, 4336.0], size: [32.0, 32.0] }, 45);
    pool.new_bubble(89, player, 360);
}

fn f(j: &J) -> f32 {
    j.flt()
}

fn pose_of(j: &J) -> EntityPose {
    EntityPose { top_x: f(j.get("top_x")), visual_y: f(j.get("visual_y")), direction: j.get("direction").int() as i32, width: j.get("width").int() as i32 }
}

fn fx_bits(s: &Sprite) -> i64 {
    (s.flip_x as i64) | ((s.flip_y as i64) << 1)
}

#[derive(Default)]
struct Tally {
    state_checked: usize,
    state_mismatch: usize,
    draws_checked: usize,
    draw_count_mismatch: usize,
    field_mismatch: usize,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (dir, record_path) = (&args[1], &args[2]);
    let dump = lines(&format!("{dir}/emote.jsonl"));
    let header = dump[0].get("header").clone();
    let ticks = header.get("ticks").int() as usize;
    let sp = header.get("screen_position").arr();
    let env_reverse = header.get("reverse_gravity").boolean();
    let control = std::env::var("EMOTE_CONTROL").is_ok();
    let env = EmoteEnv {
        screen_position: Vec2::new(f(&sp[0]), f(&sp[1])),
        screen_width: header.get("screen_width").int() as i32,
        screen_height: header.get("screen_height").int() as i32,
        reverse_gravity: env_reverse ^ control,
    };
    let entities = header.get("entities").clone();
    let (npc0, npc1, player) = (pose_of(entities.get("npc0")), pose_of(entities.get("npc1")), pose_of(entities.get("player")));
    let poses = move |kind: EntityKind, index: usize| match (kind, index) {
        (EntityKind::Npc, 0) => Some(npc0),
        (EntityKind::Npc, 1) => Some(npc1),
        (EntityKind::Player, 0) => Some(player),
        _ => None,
    };
    // Sheet: TextureAssets.Extra[48], 272 x 1092 (the record's tex_size).
    let sheet = EmoteSheet { texture: TextureId(7), width: 272, height: 1092 };
    let no_heads = |_: i32| None;

    let mut pool = EmotePool::new(151);
    spawn_fixture(&mut pool);
    assert_eq!(pool.vertical_frames(), 39);
    let rec = record(record_path);
    let mut t = Tally::default();

    for tick in 0..ticks {
        if tick > 0 {
            pool.update_all();
        }
        // The state: the vanilla dump of this tick against the port's live bubbles, matched by id.
        let want: Vec<&J> = dump[1..].iter().filter(|j| j.get("tick").int() as usize == tick).collect();
        if want.len() != pool.bubbles.len() {
            t.state_mismatch += 1;
        }
        for b in &pool.bubbles {
            t.state_checked += 1;
            let Some(w) = want.iter().find(|j| j.get("id").int() as i32 == b.id) else {
                t.state_mismatch += 1;
                continue;
            };
            let same = w.get("emote").int() as i32 == b.emote
                && w.get("life").int() as i32 == b.life_time
                && w.get("life_start").int() as i32 == b.life_time_start
                && w.get("frame").int() as i32 == b.frame
                && w.get("frame_counter").int() as i32 == b.frame_counter;
            if !same {
                t.state_mismatch += 1;
                if t.state_mismatch <= 5 {
                    eprintln!("state tick {tick} id {}: port {:?} vanilla {:?}", b.id, b, w);
                }
            }
        }
        // The draws of this tick: the record's section for the mark `emote <tick>`.
        let mark = format!("emote {tick}");
        let want_draws = rec.iter().find(|(m, _)| *m == mark).map(|(_, d)| d.as_slice()).unwrap_or(&[]);
        let mut list = DrawList::default();
        pool.draw_all(&mut list, 0, &env, &sheet, &poses, &no_heads);
        let mut got = Vec::new();
        list.append_sorted(&mut got);
        if got.len() != want_draws.len() {
            t.draw_count_mismatch += 1;
            if t.draw_count_mismatch <= 5 {
                eprintln!("draws tick {tick}: port {} vanilla {}", got.len(), want_draws.len());
            }
        }
        for (s, r) in got.iter().zip(want_draws.iter()) {
            t.draws_checked += 1;
            let color = [(s.color[0] * 255.0).round() as u8, (s.color[1] * 255.0).round() as u8, (s.color[2] * 255.0).round() as u8, (s.color[3] * 255.0).round() as u8];
            let scale_ok = s.dst[2] == s.src[2] * r.scale[0] && s.dst[3] == s.src[3] * r.scale[1];
            let ok = s.src == r.src
                && [s.dst[0], s.dst[1]] == r.pos
                && s.rot == r.rot
                && s.origin == r.origin
                && color == r.color
                && fx_bits(s) == r.fx
                && r.tex == "Images/Extra_48"
                && scale_ok;
            if !ok {
                t.field_mismatch += 1;
                if t.field_mismatch <= 5 {
                    eprintln!("draw tick {tick}: port {:?} dst {:?} fx {} vanilla {:?}", s.src, s.dst, fx_bits(s), r);
                }
            }
        }
    }

    println!(
        "[emote-check] ticks {ticks}, bubbles checked {}, state mismatches {}, draws checked {}, draw count mismatches {}, field mismatches {}{}",
        t.state_checked,
        t.state_mismatch,
        t.draws_checked,
        t.draw_count_mismatch,
        t.field_mismatch,
        if control { " (control: reversed gravity planted)" } else { "" }
    );
    if t.state_mismatch + t.draw_count_mismatch + t.field_mismatch > 0 {
        std::process::exit(1);
    }
}
