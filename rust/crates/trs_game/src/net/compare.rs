//! Whether a player's computer has the same world as the server (plan 76, rule 10). The player asks, the server answers with a short fingerprint of what
//! that player should know, and the player's computer compares it with its own. The answer travels in order with everything else, so both sides speak of
//! the same moment, except for what the player did since. A difference therefore only counts when the next comparison finds the very same one.

use crate::game::Game;
use crate::state::*;
use std::collections::HashMap;
use trs_worldgen::io::Stream;
use trs_worldgen::rt::{Arr, Ref, Str};
use trs_worldgen::vals::{Point, Vector2};

/// Our own messages: vanilla knows no such number and passes over them.
pub const OURS: u8 = 250;
const ASK: u8 = 1;
const ANSWER: u8 = 2;
/// How far, in pixels, something that moves may be from its place at the server: both sides move it, and the answer was under way.
const NEAR: i32 = 320;

/// So much more or less life a player may have there: both sides let it grow back, and the player's own is told once a second.
const FEW: i32 = 10;

/// FNV-1a, 32 bits.
struct Hash(u32);
impl Hash {
    fn new() -> Hash {
        Hash(0x811c_9dc5)
    }
    fn add(&mut self, v: i32) {
        self.0 = (self.0 ^ v as u32).wrapping_mul(0x0100_0193);
        self.0 ^= self.0 >> 15;
    }
    fn text(&mut self, s: &Str) {
        s.0.as_deref().unwrap_or("").bytes().for_each(|b| self.add(b as i32));
        self.add(-1);
    }
    fn item(&mut self, i: &Ref<item::Object>) {
        if i.is_null() || i.type_.get() == 0 || i.stack.get() == 0 {
            return self.add(0);
        }
        [i.type_.get(), i.stack.get(), i.prefix.get() as i32].map(|v| self.add(v));
    }
    fn items(&mut self, all: &Arr<Ref<item::Object>>) {
        (0..all.len() as usize).for_each(|i| self.item(&all.at(i).get()));
    }
}

/// Vanilla's own difference: a player's computer breaks a tree, a vine or a piece of furniture when a neighbour changes and its other half lies in a part
/// of the world that has not arrived. The server still has it. So these are not compared near the border of two parts.
fn at_an_edge(g: &Game, x: i32, y: i32, kind: usize) -> bool {
    let sets = &g.tile_id_sets;
    let near = |n: i32| x % 200 < n || x % 200 >= 200 - n || y % 150 < n || y % 150 >= 150 - n;
    let of = |all: &Arr<bool>| all.at(kind).get();
    near(4) && of(&g.main.tile_frame_important.get()) || near(40) && (of(&sets.is_a_tree_trunk.get()) || of(&sets.counts_as_gem_tree.get()) || of(&sets.is_vine.get()) || matches!(kind, 72 | 80 | 323 | 571))
}

/// Two plants vanilla's server grows without a word: dye plants (`WorldGen.plantDye`), often in the place of a small plant, and the thorn that sometimes
/// comes up instead of jungle grass (WorldGen.cs:75428 asks for the grass). Whoever knew the place before sees the old one.
pub fn untold(t: [i32; 5]) -> bool {
    matches!(t[0] - 1, 69 | 227)
}
fn told(g: &Game, x: i32, y: i32) -> [i32; 5] {
    let mut t = tile(g, x, y);
    if matches!(t[0] - 1, 3 | 51 | 61 | 69 | 73 | 74 | 184 | 227) {
        (t[0], t[1], t[2]) = (0, 0, 0);
    }
    t
}

/// What a tile is, without what each computer works out by itself: the frames of plain ground and walls.
pub fn tile(g: &Game, x: i32, y: i32) -> [i32; 5] {
    let t = g.grid.at(x, y);
    let (s, b, b3) = (t.s_tile_header.get(), t.b_tile_header.get(), t.b_tile_header3.get());
    // Wires and actuators.
    let mut r = [0, 0, 0, 0, (s & 0x0b80) as i32 | ((b & 0x80) as i32) << 16];
    let kind = t.type_.get();
    // The wall behind it is compared all the same.
    if s & 0x20 != 0 && !at_an_edge(g, x, y, kind as usize) {
        r[0] = kind as i32 + 1;
        r[1] = (s & 0x747f) as i32 | ((b3 & 0xa0) as i32) << 16;
        if g.main.tile_frame_important.get().at(kind as usize).get() {
            r[2] = t.frame_x.get() as u16 as i32 | (t.frame_y.get() as i32) << 16;
        }
    }
    if t.wall.get() != 0 {
        r[3] = t.wall.get() as i32 | ((b & 0x1f) as i32) << 16 | ((b3 & 0x40) as i32) << 18 | ((s & 0x8000) as i32) << 10;
    }
    r
}
/// How much of which liquid.
pub fn liquid(g: &Game, x: i32, y: i32) -> i32 {
    let t = g.grid.at(x, y);
    let n = t.liquid.get() as i32;
    if n == 0 { 0 } else { n | ((t.b_tile_header.get() & 0x60) as i32) << 8 }
}

/// Ground, liquid, chests and signs of one part of the world.
fn section(g: &Game, sx: i32, sy: i32, holders: &HashMap<(i32, i32), [u32; 2]>) -> [u32; 4] {
    let (mut ground, mut wet) = (Hash::new(), Hash::new());
    for x in sx * 200..((sx + 1) * 200).min(g.grid.width()) {
        for y in sy * 150..((sy + 1) * 150).min(g.grid.height()) {
            told(g, x, y).map(|v| ground.add(v));
            wet.add(liquid(g, x, y));
        }
    }
    let [chests, signs] = holders.get(&(sx, sy)).copied().unwrap_or_default();
    [ground.0, wet.0, chests, signs]
}

/// The chests and signs of every part of the world, in the order of their numbers.
fn holders(g: &Game) -> HashMap<(i32, i32), [u32; 2]> {
    let mut all: HashMap<(i32, i32), [u32; 2]> = HashMap::new();
    let chests = g.main.chest.get();
    for (i, c) in (0..chests.len()).map(|i| (i, chests.at(i as usize).get())).filter(|(_, c)| !c.is_null()) {
        let mut h = Hash::new();
        [i, c.x.get(), c.y.get()].map(|v| h.add(v));
        h.text(&c.name.get());
        h.items(&c.item.get());
        let e = &mut all.entry((c.x.get() / 200, c.y.get() / 150)).or_default()[0];
        *e = e.wrapping_add(h.0);
    }
    let signs = g.main.sign.get();
    for (i, s) in (0..signs.len()).map(|i| (i, signs.at(i as usize).get())).filter(|(_, s)| !s.is_null()) {
        let mut h = Hash::new();
        [i, s.x.get(), s.y.get()].map(|v| h.add(v));
        h.text(&s.text.get());
        let e = &mut all.entry((s.x.get() / 200, s.y.get() / 150)).or_default()[1];
        *e = e.wrapping_add(h.0);
    }
    all
}

/// Something with a slot: what it is, its life, its place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Thing {
    what: u32,
    life: i32,
    at: (i32, i32),
}
pub const KINDS: [&str; 3] = ["NPC", "item", "player"];
const SLOTS: [i32; 3] = [200, 400, 255];

pub fn thing(g: &Game, kind: usize, i: i32) -> Option<Thing> {
    let place = |p: Vector2| (p.x as i32, p.y as i32);
    let mut h = Hash::new();
    match kind {
        0 => {
            let n = g.main.npc.get().at(i as usize).get();
            h.add(n.net_id.get());
            n.active.get().then(|| Thing { what: h.0, life: n.life.get(), at: place(n.position.get()) })
        }
        1 => {
            let n = g.main.item.get().at(i as usize).get();
            h.item(&n.inner.get());
            world_item::get_active(g, &n).then(|| Thing { what: h.0, life: 0, at: place(n.position.get()) })
        }
        _ => {
            let p = g.main.player.get().at(i as usize).get();
            if !p.active.get() {
                return None;
            }
            h.text(&p.name.get());
            [p.stat_life_max.get(), p.team.get(), p.dead.get() as i32].map(|v| h.add(v));
            h.items(&p.armor.get());
            h.items(&p.dye.get());
            h.item(&p.inventory.get().at(player::get_selected_item(g, &p) as usize).get());
            Some(Thing { what: h.0, life: p.stat_life.get(), at: place(p.position.get()) })
        }
    }
}

/// The world as a whole.
fn world(g: &Game) -> [i32; 8] {
    let m = &g.main;
    [m.day_time.get() as i32, m.moon_phase.get(), m.blood_moon.get() as i32, m.eclipse.get() as i32, m.hard_mode.get() as i32, m.invasion_type.get(), m.raining.get() as i32, m.time.get() as i32]
}

fn message(what: u8) -> Stream {
    let w = Stream::new();
    w.write_u16(0);
    w.write_u8(OURS);
    w.write_u8(what);
    w
}

/// A player asks.
pub fn ask(g: &Game) {
    super::send_to_server(g, message(ASK));
}

/// The server answers a player.
fn answer(g: &Game, to: i32) {
    let c = g.netplay.clients.get().at(to as usize).get();
    let w = message(ANSWER);
    world(g).map(|v| w.write_i32(v));
    let known = c.tile_sections.get();
    let (mx, my) = (g.main.max_sections_x.get(), g.main.max_sections_y.get());
    let parts: Vec<(i32, i32)> = (0..mx).flat_map(|x| (0..my).map(move |y| (x, y))).filter(|p| known.at(p.0, p.1).get()).collect();
    let holders = holders(g);
    w.write_i16(parts.len() as i16);
    for (x, y) in parts {
        w.write_u8(x as u8);
        w.write_u8(y as u8);
        section(g, x, y, &holders).map(|v| w.write_u32(v));
    }
    for (kind, n) in SLOTS.into_iter().enumerate() {
        for i in 0..n {
            let Some(t) = thing(g, kind, i) else {
                w.write_u8(0);
                continue;
            };
            let place = Point { x: t.at.0 / 3200, y: t.at.1 / 2400 };
            // What is far away is not told to that player.
            if kind != 2 && !remote_client::is_section_active(g, &c, place) {
                w.write_u8(1);
                continue;
            }
            w.write_u8(2);
            w.write_u32(t.what);
            [t.life, t.at.0, t.at.1].map(|v| w.write_i32(v));
        }
    }
    super::send_to_client(g, w, to);
}

/// What differs, and how: the server's value and ours.
type Differences = HashMap<(String, i32, i32), (i64, i64)>;

#[derive(Default)]
pub struct Comparer {
    last: Differences,
    /// Comparisons made, parts of the world and things looked at.
    pub made: usize,
    pub parts: usize,
    pub things: usize,
    /// What differed twice in the same way: what, where, the server's value and ours.
    pub found: Vec<String>,
}

impl Comparer {
    fn compare(&mut self, g: &Game, r: &Stream) {
        let mut now = Differences::new();
        let theirs: [i32; 8] = std::array::from_fn(|_| r.read_int32());
        let ours = world(g);
        for (i, name) in ["day", "moon phase", "blood moon", "eclipse", "hard mode", "invasion", "rain", "time"].iter().enumerate() {
            // The clocks run at both, and are set right every minute.
            let same = if i == 7 { theirs[0] != ours[0] || (theirs[i] - ours[i]).abs() < 120 } else { theirs[i] == ours[i] };
            if !same {
                now.insert((name.to_string(), 0, 0), (theirs[i].into(), if i == 7 { 0 } else { ours[i].into() }));
            }
        }
        let holders = holders(g);
        for _ in 0..r.read_int16() {
            let (x, y) = (r.read_byte() as i32, r.read_byte() as i32);
            let theirs: [u32; 4] = std::array::from_fn(|_| r.read_u_int32());
            let ours = section(g, x, y, &holders);
            for (i, name) in ["ground", "liquid", "chests", "signs"].iter().enumerate().filter(|(i, _)| theirs[*i] != ours[*i]) {
                now.insert((name.to_string(), x, y), (theirs[i].into(), ours[i].into()));
            }
            self.parts += 1;
        }
        // What is far from the player here is old news: the server does not tell them any more, vanilla neither.
        let me = main::get_local_player(g);
        let here = me.position.get();
        let far = |t: &Thing| (t.at.0 / 3200 - here.x as i32 / 3200).abs() > 1 || (t.at.1 / 2400 - here.y as i32 / 2400).abs() > 1;
        for (kind, n) in SLOTS.into_iter().enumerate() {
            for i in 0..n {
                let there = r.read_byte();
                let ours = thing(g, kind, i);
                let theirs = (there == 2).then(|| Thing { what: r.read_u_int32(), life: r.read_int32(), at: (r.read_int32(), r.read_int32()) });
                let mut add = |what: &str, a: i64, b: i64| drop(now.insert((format!("{} {what}", KINDS[kind]), i, 0), (a, b)));
                // Slots are used again at once: an item of the same kind elsewhere is another one.
                let which = |t: Thing| (t.what as i64) << 24 ^ if kind == 1 { (t.at.0 as i64) << 12 ^ t.at.1 as i64 } else { 0 };
                match (there, theirs, ours) {
                    (0, _, Some(o)) if kind == 2 || !far(&o) => add("only here", 0, which(o)),
                    (2, Some(t), None) => add("missing", which(t), 0),
                    (2, Some(t), Some(o)) => {
                        self.things += 1;
                        if t.what != o.what {
                            add("is another", t.what.into(), o.what.into());
                        } else if (t.life - o.life).abs() > if kind == 1 { 0 } else { FEW } {
                            add("life", t.life.into(), o.life.into());
                        } else if kind == 2 && g.main.player.get().at(i as usize).get().dead.get() {
                            // Where somebody lies who is dead is nobody's business.
                        } else if kind == 1 {
                            // Every computer moves the things on the ground by itself; vanilla's server tells the place only when they change hands, and
                            // not to who lets go (message 39).
                        } else if kind == 0 && loose(g, i, &o) {
                        } else if (t.at.0 - o.at.0).abs() > NEAR || (t.at.1 - o.at.1).abs() > NEAR {
                            // The exact place changes all the time.
                            // Not equal at once is no difference; four comparisons in a row is one. The two places are told as tiles, x y x y of four digits each.
                            let n = self.last.get(&(format!("{} place", KINDS[kind]), i, 0)).map_or(0, |v| v.0);
                            let all = [t.at.0, t.at.1, o.at.0, o.at.1].into_iter().fold(0, |a, v| a * 10_000 + v as i64 / 16);
                            add("place", n + 1, all);
                        }
                    }
                    _ => {}
                }
            }
        }
        self.made += 1;
        let mut again: Vec<_> = now.iter().filter(|(k, v)| self.last.get(*k) == Some(*v) || k.0.ends_with("place") && v.0 > 3).collect();
        again.sort();
        self.found.extend(again.iter().map(|((what, x, y), (a, b))| format!("comparison {}: {what} {x},{y}: server {a}, here {b}", self.made)));
        self.last = now;
    }
}

/// Vanilla's own looseness with an NPC's place: it stands still where the world has not arrived, and when its target is dead it has no direction, but
/// message 23 can only say left or right.
fn loose(g: &Game, i: i32, o: &Thing) -> bool {
    let target = g.main.npc.get().at(i as usize).get().target.get();
    let dead = (0..255).contains(&target) && g.main.player.get().at(target as usize).get().dead.get();
    dead || [-3, 3].iter().any(|d| !world_gen::is_tile_loaded(g, o.at.0 / 16 + d, o.at.1 / 16))
}

/// One of our own messages has arrived.
pub fn receive(g: &Game, from: i32, m: &[u8], comparer: &mut Comparer) {
    match (g.main.net_mode.get(), m.get(1)) {
        (2, Some(&ASK)) => answer(g, from),
        (1, Some(&ANSWER)) => {
            let r = Stream::foreign(m.to_vec());
            r.set_position(2);
            comparer.compare(g, &r);
        }
        _ => {}
    }
}
