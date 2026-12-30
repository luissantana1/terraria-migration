//! Plan 76, 13-3: a server and its players in one program, over a line with delay. They join, play by script, chat and leave; the players' computers ask
//! the server for fingerprints of the world all the while (`net/compare.rs`), and at the end, when everything has arrived, every tile and
//! chest the players know is compared directly.
//!   game_pair_check SCENE WORLD.wld PLAYER.plr [--ticks=N] [--delay=N] [--jitter=N] [--seed=N] [--mistake] [--log] [--watch=X,Y]
//! Scenes: work (digging, building, chests, items, chat), fight (NPCs, a boss, shots, death), doors (passwords, a full server, cuts, joining again),
//! wire (the same over TCP), hostile (guests who send rubbish). `--tcp` plays work and fight over TCP. `visit HOST:PORT` joins a `trs_server`.
//! `traffic [--players=4,16,64] [--sleeper]` measures what a server with many players sends (`traffic.rs`).
//! World and character are only read, but give copies. The last line has a fingerprint of the run: the same arguments give the same one. `--mistake`
//! changes one tile at a player's computer: it must be found. PAIR_TRACE=1 shows where a panic came from. Exit 0: everything is equal.

mod traffic;

use std::time::Instant;
use trs_game::game::Game;
use trs_game::net::client::Joined;
use trs_game::net::compare;
use trs_game::net::server::Server;
use trs_game::net::stage::Stage;
use trs_game::state::{chest, entity_source_wiring, host_write, npc, player};
use trs_game::{achievements, chat, commands, effects, files, given, input};
use trs_game::net::{slot_of, VERSION};
use trs_net::hello::{Me, Refusal};
use trs_net::memory::{pair, Clock, Line};
use trs_net::tcp::{Door, Joining, Tcp};
use trs_net::{Connection, Message};
use trs_worldgen::rt::{Rand, Ref, Str};
use trs_worldgen::vals::Vector2;

const LEFT: u32 = 1 << 2;
const RIGHT: u32 = 1 << 3;
const JUMP: u32 = 1 << 4;
const THROW: u32 = 1 << 14;
const USE: u32 = 1 << 16;
const CLICK: u32 = 1 << 17;

struct Options {
    world: String,
    player: String,
    ticks: u32,
    line: Line,
    seed: i32,
    log: bool,
    tcp: bool,
    /// So many NPCs at least in `traffic`.
    npcs: usize,
    /// A tile to follow.
    watch: Option<(i32, i32)>,
}

/// One player's computer.
struct Seat {
    g: Game,
    j: Joined,
    slot: i32,
    /// What is held down, and where the pointer is from the middle of the view.
    held: (u32, i32, i32),
    plays: bool,
    lines: Vec<String>,
    pings: Vec<[f64; 2]>,
    sky: Vec<[f64; 3]>,
    worst: f64,
    ticks: i64,
}

/// Where the games look for mods: `TRS_PAIR_SAVES`, a folder called `Modded` with `Mods` beside it (plan 82).
fn saves() -> String {
    std::env::var("TRS_PAIR_SAVES").unwrap_or_else(|_| "/nonexistent".into())
}

fn computer(o: &Options, name: &str, seed: i32) -> Game {
    let g = Game::start(&saves());
    let home = std::env::var("HOME").unwrap_or_default();
    *g.language.borrow_mut() = Some(trs_lang::data::load_english(&std::path::Path::new(&home).join(".local/share/terraria-rs/lang/en-US")).expect("the English texts"));
    g.initialize(Rand::new(seed));
    g.main.unpaused_update_seed.set(seed as u64);
    // An error in a tick is a finding here, not something to pass over.
    g.main.ignore_errors.set(false);
    g.main.my_player.set(0);
    g.main.net_mode.set(0);
    g.main.ded_serv.set(false);
    g.main.screen_width.set(1920);
    g.main.screen_height.set(1080);
    input::initialize(&g);
    achievements::load(&g);
    let d = files::load_player(&g, &Str::new(&o.player));
    let p = d.player_file_data_player.get();
    assert!(p.load_status.get() == g.status_id.ok.get(), "{} does not load", o.player);
    p.name.set(Str::new(name));
    g.main.active_player_file_data.set(d);
    g
}

fn ground(g: &Game) -> Vec<u16> {
    (0..g.grid.width()).flat_map(|x| g.grid.column(x).iter().map(|t| if t.s_tile_header.get() & 0x20 != 0 { t.type_.get() + 1 } else { 0 } ^ t.wall.get() << 11 ^ (t.liquid.get() as u16) << 8)).collect()
}

struct Room {
    clock: Clock,
    s: Server,
    seats: Vec<Option<Seat>>,
    cutters: Vec<Box<dyn Fn()>>,
    /// Over TCP instead of the line in memory; then the password is the door's.
    door: Option<Door>,
    bad: Vec<String>,
    line: Line,
    log: bool,
    watch: Option<(i32, i32)>,
    server_ms: Vec<f64>,
    /// The ground at the beginning, to say how much was changed.
    ground: Vec<u16>,
    came_back: bool,
    asked: u64,
}

impl Room {
    fn new(o: &Options, password: &str, most: i32) -> Room {
        let door = o.tcp.then(|| Door::open("127.0.0.1:0", me(password), slot_of).expect("a port"));
        let s = Server::start(&o.world, &saves(), if o.tcp { "" } else { password }, most, Rand::new(o.seed)).unwrap_or_else(|e| panic!("{e}"));
        s.g.main.unpaused_update_seed.set(o.seed as u64);
        s.g.main.ignore_errors.set(false);
        let ground = ground(&s.g);
        Room { clock: Clock::default(), s, seats: vec![], cutters: vec![], door, bad: vec![], line: o.line, log: o.log, watch: o.watch, server_ms: vec![], ground, came_back: false, asked: 0 }
    }
    fn connect(&mut self, o: &Options, name: &str, password: Option<&str>) -> usize {
        let n = self.seats.len();
        let g = computer(o, name, o.seed + 100 + n as i32);
        self.sit(g, password)
    }
    /// A computer joins, for the first time or again.
    fn sit(&mut self, g: Game, password: Option<&str>) -> usize {
        let n = self.seats.len();
        if self.door.is_some() {
            let (here, slot) = self.knock(me(password.unwrap_or(""))).unwrap_or_else(|e| panic!("not let in: {e}"));
            self.cutters.push(Box::new(here.cutter()));
            let j = Joined::start(&g, Box::new(here), None);
            self.seats.push(Some(Seat { g, j, slot, held: (0, 40, 0), plays: false, lines: vec![], pings: vec![], sky: vec![], worst: 0.0, ticks: 0 }));
            return n;
        }
        let (here, there, cutter) = pair(&self.clock, Line { seed: self.line.seed + 10 * n as u64, ..self.line });
        let slot = self.s.accept(Box::new(there)).unwrap_or(-1);
        let j = Joined::start(&g, Box::new(here), password);
        self.seats.push(Some(Seat { g, j, slot, held: (0, 40, 0), plays: false, lines: vec![], pings: vec![], sky: vec![], worst: 0.0, ticks: 0 }));
        self.cutters.push(Box::new(move || cutter.cut()));
        n
    }
    /// To the door of the server and through it: the player's end, and the slot.
    fn knock(&mut self, me: Me) -> Result<(Tcp, i32), Refusal> {
        let door = self.door.as_ref().expect("a door");
        let j = Joining::start(&door.address.to_string(), me, slot_of);
        let here = loop {
            match j.poll() {
                Some(r) => break r,
                None => std::thread::sleep(std::time::Duration::from_millis(1)),
            }
        };
        let there = loop {
            match door.next() {
                Some(r) => break r,
                None => std::thread::sleep(std::time::Duration::from_millis(1)),
            }
        };
        let (here, _) = here?;
        let slot = self.s.accept(Box::new(there.expect("both sides agree").wire)).unwrap_or(-1);
        Ok((here, slot))
    }
    fn seat(&mut self, i: usize) -> &mut Seat {
        self.seats[i].as_mut().expect("a player who is there")
    }
    fn me(&self, i: usize) -> Ref<player::Object> {
        let g = &self.seats[i].as_ref().unwrap().g;
        g.main.player.get().at(g.main.my_player.get() as usize).get()
    }

    fn tick(&mut self) {
        self.clock.tick();
        if self.door.is_some() {
            // The threads of the connections need a moment, a tick takes none here.
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        for (i, s) in self.seats.iter_mut().enumerate() {
            let Some(s) = s else { continue };
            if s.g.netplay.disconnect.get() {
                continue;
            }
            let t = Instant::now();
            let watched = |g: &Game| self.watch.filter(|w| w.0 < g.grid.width()).map(|w| compare::tile(g, w.0, w.1));
            let was = watched(&s.g);
            s.plays = s.j.before(&mut s.g);
            let arrived = watched(&s.g);
            if s.plays {
                s.ticks += 1;
                let g = &s.g;
                let me = g.main.player.get().at(g.main.my_player.get() as usize).get();
                let (held, ticks) = (s.held, s.ticks);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    input::hold(g, &me, held.0, held.1, held.2);
                    host_write::clocks(g, ticks);
                    host_write::tick(g);
                }));
                if let Err(e) = r {
                    self.bad.push(format!("player {i}, tick {ticks}: {}", trs_game::host::why(e)));
                }
                effects::sweep(g);
                for e in g.effects.take() {
                    match e.what {
                        "ping" => s.pings.push([e.numbers[0], e.numbers[1]]),
                        "sky" => s.sky.push([e.numbers[0], e.numbers[1], e.numbers[2]]),
                        _ => {}
                    }
                }
                g.tell.clear();
            }
            if was != watched(&s.g) {
                println!("  {:6} player {i}: the tile is {was:?}, after what arrived {arrived:?}, after the tick {:?}", self.clock.now(), watched(&s.g));
            }
            s.lines.extend(s.g.sync.take().into_iter().filter_map(|e| e.text));
            s.j.after(&s.g);
            s.worst = s.worst.max(t.elapsed().as_secs_f64() * 1e3);
            for l in s.j.log.drain(..) {
                self.bad.push(format!("player {i}: {l}"));
            }
        }
        let t = Instant::now();
        let watched = |s: &Server| self.watch.map(|w| compare::tile(&s.g, w.0, w.1));
        let was = watched(&self.s);
        self.s.tick();
        if was != watched(&self.s) {
            println!("  {:6} server: the tile is {was:?}, after the tick {:?}", self.clock.now(), watched(&self.s));
        }
        self.server_ms.push(t.elapsed().as_secs_f64() * 1e3);
        for l in self.s.log.drain(..) {
            if self.log {
                println!("  {:6} server: {l}", self.clock.now());
            }
            if l.contains("message") || l.contains("EXCEPTION") {
                self.bad.push(l);
            }
        }
    }
    /// There and back over the line, and a little more.
    fn answer(&mut self) {
        self.run(2 * (self.line.delay + self.line.jitter) as u32 + 10);
    }
    fn run(&mut self, n: u32) {
        (0..n).for_each(|_| self.tick());
    }
    /// Until it is so; a complaint if it takes too long.
    fn until(&mut self, what: &str, most: u32, so: impl Fn(&Room) -> bool) -> bool {
        for _ in 0..most {
            if so(self) {
                return true;
            }
            self.tick();
        }
        self.expect(what, false);
        false
    }
    fn expect(&mut self, what: &str, so: bool) {
        if !so {
            self.bad.push(format!("tick {}: not so: {what}", self.clock.now()));
        } else if self.log {
            println!("  {:6} {what}", self.clock.now());
        }
    }
    fn stage(&self, i: usize) -> Stage {
        let s = self.seats[i].as_ref().unwrap();
        s.j.stage(&s.g)
    }
    fn wait_playing(&mut self, i: usize) -> bool {
        self.until(&format!("player {i} is in the world"), 1200, |r| r.seats[i].as_ref().unwrap().plays)
    }
    fn why(&self, i: usize) -> String {
        self.seats[i].as_ref().unwrap().g.net.status.borrow().clone().unwrap_or_default()
    }
    fn heard(&self, i: usize, words: &str) -> bool {
        self.seats[i].as_ref().unwrap().lines.iter().any(|l| l.contains(words))
    }

    /// An item in a slot of the bag, as if it had always been there.
    fn give(&mut self, i: usize, slot: usize, kind: i32, n: i32) {
        let it = self.me(i).inventory.get().at(slot).get();
        let g = &self.seat(i).g;
        given::item_set_defaults(g, &it, kind, Default::default());
        it.stack.set(n);
    }
    fn select(&mut self, i: usize, slot: i32) {
        let p = self.me(i);
        let g = &self.seat(i).g;
        let mut s = p.selected_item_state.get();
        trs_game::state::player_selected_item_state::select(g, &mut s, slot);
        p.selected_item_state.set(s);
    }
    /// The pointer on a tile.
    fn aim(&mut self, i: usize, x: i32, y: i32, keys: u32) {
        let p = self.me(i);
        let s = self.seat(i);
        let c = player::entity_get_center(&s.g, &p);
        s.held = (keys, x * 16 + 8 - c.x as i32, y * 16 + 8 - c.y as i32);
    }
    fn hands_off(&mut self) {
        self.seats.iter_mut().flatten().for_each(|s| s.held = (0, 40, 0));
    }
    /// His own computer says where a player is: his feet on this tile.
    fn go(&mut self, i: usize, x: i32, y: i32) {
        let p = self.me(i);
        self.until("the player lives", 2400, |_| !p.dead.get());
        p.position.set(Vector2 { x: (x * 16 + 8 - p.width.get() / 2) as f32, y: ((y + 1) * 16 - p.height.get()) as f32 });
        p.velocity.set(Vector2::zero());
        p.fall_start.set(y - 2);
        // A place is only told with new keys, and now and then.
        let me = self.seat(i).slot;
        trs_game::state::net_message::send_data(&self.seat(i).g, 13, -1, -1, Str::default(), me, 0.0, 0.0, 0.0, 0, 0, 0);
    }
    fn feet(&self, i: usize) -> (i32, i32) {
        let p = self.me(i);
        ((p.position.get().x as i32 + 10) / 16, (p.position.get().y as i32 + 42) / 16)
    }
    /// All players ask for a fingerprint.
    fn ask(&mut self) {
        // Two in a row must lie further apart than a message and its answer.
        let now = self.clock.now();
        if now < self.asked + 2 * (self.line.delay + self.line.jitter) + 20 {
            return;
        }
        self.asked = now;
        if self.log {
            self.lost_items();
        }
        self.seats.iter().flatten().filter(|s| s.plays).for_each(|s| compare::ask(&s.g));
    }

    /// The things on the ground that lie elsewhere for a player.
    fn lost_items(&self) {
        for (n, s) in self.seats.iter().enumerate().filter_map(|(n, s)| Some((n, s.as_ref()?))) {
            for k in 0..400 {
                let one = |g: &Game| g.main.item.get().at(k).get();
                let (a, b) = (one(&self.s.g), one(&s.g));
                let (p, q) = (a.position.get(), b.position.get());
                let kind = |i: &Ref<trs_game::state::world_item::Object>| i.inner.get().type_.get();
                if kind(&a) != 0 && kind(&a) == kind(&b) && (p.x - q.x).abs() + (p.y - q.y).abs() > 200.0 {
                    let say = |i: &Ref<trs_game::state::world_item::Object>| format!("{:.0},{:.0} speed {:.1},{:.1} of {} keeps {} delay {} of {}", i.position.get().x, i.position.get().y, i.velocity.get().x, i.velocity.get().y, i.player_index_the_item_is_reserved_for.get(), i.time_to_keep_reservation.get(), i.grab_delay_time.get(), i.grab_delay_player.get());
                    println!("  {:6} player {n} (slot {}): thing {k}, kind {}: server {}; here {}", self.clock.now(), s.slot, kind(&a), say(&a), say(&b));
                }
            }
        }
    }

    /// Everything has arrived: tile by tile, chest by chest, slot by slot.
    /// The world goes on while messages are on their way: what differs must differ three times in the same way.
    fn same(&mut self) {
        let mut bad = self.differences();
        for _ in 0..2 {
            self.answer();
            let now: std::collections::HashSet<_> = self.differences().into_iter().collect();
            bad.retain(|b| now.contains(b));
        }
        println!("compared with the server directly: {} tiles, chests or other things differ and stay so", bad.len());
        self.bad.extend(bad.into_iter().take(24));
    }
    fn differences(&self) -> Vec<String> {
        let mut found = vec![];
        for i in 0..self.seats.len() {
            let Some(s) = self.seats[i].as_ref().filter(|s| s.plays) else { continue };
            let (g, h, mut bad) = (&self.s.g, &s.g, vec![]);
            let known = g.netplay.clients.get().at(s.slot as usize).get().tile_sections.get();
            let (mut tiles, mut chests, mut flowing) = (0, 0, 0);
            for sx in 0..g.main.max_sections_x.get() {
                for sy in (0..g.main.max_sections_y.get()).filter(|sy| known.at(sx, *sy).get()) {
                    for x in sx * 200..(sx + 1) * 200 {
                        for y in sy * 150..(sy + 1) * 150 {
                            tiles += 1;
                            let (a, b) = (compare::tile(g, x, y), compare::tile(h, x, y));
                            // Liquid flows on; that it ends up equal is for the fingerprints.
                            flowing += (compare::liquid(g, x, y) != compare::liquid(h, x, y)) as i32;
                            if a != b {
                                bad.push(format!("tile {x},{y}: server {a:?}, player {b:?}"));
                            }
                        }
                    }
                }
            }
            for k in 0..8000 {
                let (a, b) = (g.main.chest.get().at(k).get(), h.main.chest.get().at(k).get());
                if a.is_null() || !known.at(a.x.get() / 200, a.y.get() / 150).get() {
                    continue;
                }
                chests += 1;
                let all = |c: &Ref<chest::Object>| {
                    let l = c.item.get();
                    (0..l.len() as usize).map(|i| l.at(i).get()).map(|i| if i.is_null() || i.type_.get() == 0 { (0, 0, 0) } else { (i.type_.get(), i.stack.get(), i.prefix.get()) }).collect::<Vec<_>>()
                };
                if b.is_null() || all(&a) != all(&b) || a.name.get() != b.name.get() {
                    bad.push(format!("chest {k} at {},{}", a.x.get(), a.y.get()));
                }
            }
            println!("player {i}: {tiles} tiles and {chests} chests compared with the server, {} differ at this moment, liquid in {flowing}", bad.len());
            found.extend(bad.iter().map(|b| format!("player {i}: {b}")));
        }
        found
    }
}

/// Digging, building, chests, things on the ground, chat.
fn work(r: &mut Room, o: &Options) {
    let (a, b) = (r.connect(o, "Anna", None), r.connect(o, "Boris", None));
    if !r.wait_playing(a) || !r.wait_playing(b) {
        return;
    }
    r.run(120);
    let (sa, sb) = (r.seat(a).slot, r.seat(b).slot);
    r.expect("each sees the other", {
        let there = |i: usize, k: i32| r.seats[i].as_ref().unwrap().g.main.player.get().at(k as usize).get();
        there(a, sb).active.get() && there(b, sa).active.get() && there(a, sb).name.get() == Str::new("Boris")
    });
    chat::say(&r.seat(a).g, "hello over there");
    r.answer();
    r.expect("the line reached the other", r.heard(b, "hello over there"));
    let kit = [(0, 3509, 1), (1, 9, 200), (2, 30, 200), (3, 8, 50), (4, 48, 3), (5, 206, 1), (6, 171, 2), (7, 3507, 1), (8, 207, 1)];
    for i in [a, b] {
        kit.map(|(slot, kind, n)| r.give(i, slot, kind, n));
    }
    r.run(30);
    let mut round = 0;
    let end = o.ticks;
    while r.clock.now() < end as u64 {
        for i in [a, b] {
            let p = r.me(i);
            p.stat_life_max.set(400);
            p.stat_life.set(if p.dead.get() { 0 } else { 400 });
            let (x, y) = r.feet(i);
            let side = if i == a { -1 } else { 1 } * if round / 4 % 2 == 0 { 1 } else { -1 };
            match round % 8 {
                // Dig beside the feet, then a row of wood, a wall, a torch.
                0 | 1 => {
                    r.select(i, 0);
                    r.aim(i, x + 2 * side, y + round % 2, USE);
                }
                2 => {
                    r.select(i, 1);
                    r.aim(i, x + 3 * side, y - 1, USE);
                }
                3 => {
                    r.select(i, 2);
                    r.aim(i, x + 2 * side, y - 3, USE);
                }
                4 => {
                    r.select(i, 3);
                    r.aim(i, x - side, y - 2, USE);
                }
                5 => {
                    r.select(i, 5);
                    r.aim(i, x + 4 * side, y - 4, USE);
                }
                6 => {
                    r.select(i, 4);
                    r.aim(i, x - 3 * side, y - 1, USE);
                }
                _ => r.seat(i).held = (if side < 0 { LEFT } else { RIGHT } | if r.clock.now() % 40 < 20 { JUMP } else { 0 }, side * 60, 0),
            }
        }
        for t in 0..60 {
            if t == 30 {
                r.ask();
            }
            r.tick();
        }
        r.hands_off();
        r.run(5);
        if round % 4 == 2 {
            let home = r.feet(a);
            chests(r, a, b);
            r.go(a, home.0, home.1 - 1);
        }
        if round % 8 == 3 {
            // Boris throws a torch to Anna.
            let (x, y) = r.feet(a);
            r.go(b, x + 6, y - 2);
            let p = r.me(b);
            r.until("Boris' hands are free", 200, |_| p.item_animation.get() == 0 && p.item_time.get() == 0);
            r.give(b, 9, 8, 7);
            r.select(b, 9);
            r.run(2);
            r.aim(b, x, y - 1, THROW);
            r.run(2);
            r.hands_off();
            let gone = p.inventory.get().at(9).get().type_.get() == 0;
            let item = |g: &Game| (0..400).filter(|k| { let i = g.main.item.get().at(*k).get().inner.get(); i.type_.get() == 8 && i.stack.get() > 0 }).count();
            // Anna may pick it up as soon as she sees it.
            let mut most = [0; 3];
            for _ in 0..2 * (r.line.delay + r.line.jitter) + 10 {
                r.tick();
                for (m, n) in most.iter_mut().zip([item(&r.seat(b).g), item(&r.s.g), item(&r.seat(a).g)]) {
                    *m = n.max(*m);
                }
            }
            r.expect(&format!("the torch is thrown, {most:?} lay there for each"), gone && most[0] > 0 && most[0] == most[1] && most[1] == most[2]);
        }
        if round % 8 == 7 {
            // To the surface of a part of the world far away: it arrives while he stands there.
            let g = &r.s.g;
            let x = (g.main.spawn_tile_x.get() + [900, -1200, 1700, -2100][round as usize / 8 % 4]).clamp(300, g.main.max_tiles_x.get() - 300);
            let y = (60..g.main.max_tiles_y.get() - 60).find(|y| { let t = g.grid.at(x, *y); t.s_tile_header.get() & 0x20 != 0 && g.main.tile_solid.get().at(t.type_.get() as usize).get() }).unwrap_or(300);
            r.go(b, x, y - 1);
            r.run(1);
            r.answer();
            r.go(b, x, y - 1);
            let slot = r.seat(b).slot as usize;
            let known = r.s.g.netplay.clients.get().at(slot).get().tile_sections.get().at(x / 200, y / 150).get();
            r.expect("the server sent the part Boris went to", known);
        }
        round += 1;
    }
    r.hands_off();
}

/// The nearest chest: one puts something in, the other must have it on their computer too.
fn chests(r: &mut Room, a: usize, b: usize) {
    // Beside one of the chests this computer knows, a different one every time.
    let g = &r.seat(a).g;
    let all: Vec<_> = (0..8000).map(|k| g.main.chest.get().at(k).get()).filter(|c| !c.is_null()).map(|c| (c.x.get(), c.y.get())).filter(|c| !chest::is_locked_i32_i32(g, c.0, c.1)).collect();
    if all.is_empty() {
        return r.expect("there is a chest", false);
    }
    let (x, y) = all[r.clock.now() as usize / 60 % all.len()];
    r.go(b, x + 2, y + 1);
    r.go(a, x, y + 1);
    r.give(a, 1, 9, 200);
    // The part of the world must be there before anybody can click on something in it.
    r.answer();
    r.answer();
    r.go(b, x + 2, y + 1);
    r.go(a, x, y + 1);
    let g = &r.seat(a).g;
    let near = (0..8000).filter_map(|k| {
        let c = g.main.chest.get().at(k).get();
        (!c.is_null() && (c.x.get() - x).abs() < 6 && (c.y.get() - y).abs() < 5).then(|| (k, c.x.get(), c.y.get()))
    });
    let Some((k, cx, cy)) = near.min_by_key(|c| (c.1 - x).abs()) else { return };
    r.aim(a, cx, cy, CLICK);
    r.run(2);
    r.hands_off();
    let p = r.me(a);
    r.until("the hands are free", 200, |_| p.item_animation.get() == 0 && p.item_time.get() == 0);
    r.answer();
    let opened = r.me(a).chest.get() == k as i32;
    if r.me(a).dead.get() {
        return; // Something down there was quicker.
    }
    r.expect(&format!("chest {k} opens"), opened);
    if !opened {
        return;
    }
    let p = r.me(a);
    let g = &r.seat(a).g;
    // A slot of the bag goes to the hand, the hand into the chest.
    let before = g.main.chest.get().at(k).get().item.get();
    let free = (0..before.len()).find(|i| before.at(*i as usize).get().type_.get() == 0).unwrap_or(0);
    commands::run(g, &p, 3, [0, 1, 3]);
    commands::run(g, &p, 3, [3, free, 3]);
    r.answer();
    let kind = |g: &Game| {
        let i = g.main.chest.get().at(k).get().item.get().at(free as usize).get();
        (i.type_.get(), i.stack.get())
    };
    let (here, server, there) = (kind(&r.seat(a).g), kind(&r.s.g), kind(&r.seat(b).g));
    r.expect(&format!("what was put in is everywhere: {here:?} {server:?} {there:?}"), here.0 != 0 && here == server && here == there);
    // The key of a hotbar slot over it, with that option on (plan 85; TRS_PAIR_SAVES says so): the two change places for everybody.
    if trs_game::mods::settings::setting(&r.seat(a).g, "quality_of_life:hotbar_swap") == Ok(1.0) {
        let p = r.me(a);
        let of = |i: trs_worldgen::rt::Ref<trs_game::state::item::Object>| (i.type_.get(), i.stack.get());
        r.give(a, 3, 3, 77);
        r.run(20);
        commands::run(&r.seat(a).g, &p, 31, [3, free, 3]);
        r.answer();
        r.run(20);
        let (h, s, t) = (kind(&r.seat(a).g), kind(&r.s.g), kind(&r.seat(b).g));
        r.expect(&format!("the swap is everywhere: {h:?} {s:?} {t:?}"), h == (3, 77) && h == s && h == t);
        let slot = r.seats[a].as_ref().unwrap().slot as usize;
        let third = |g: &Game| of(g.main.player.get().at(slot).get().inventory.get().at(3).get());
        let bar = [third(&r.seat(a).g), third(&r.s.g)];
        r.expect(&format!("the hotbar has what was in the chest: {bar:?}"), bar == [here; 2]);
    }
    let p = r.me(a);
    p.chest.set(-1);
    r.run(20);
}

/// NPCs, shots, a boss, death and coming back.
fn fight(r: &mut Room, o: &Options) {
    let (a, b) = (r.connect(o, "Anna", None), r.connect(o, "Boris", None));
    if !r.wait_playing(a) || !r.wait_playing(b) {
        return;
    }
    r.run(60);
    for i in [a, b] {
        [(0, 3507, 1), (1, 95, 1), (2, 97, 999), (3, 39, 1), (4, 40, 999), (5, 3506, 1), (6, 55, 1)].map(|(slot, kind, n)| r.give(i, slot, kind, n));
        let p = r.me(i);
        p.stat_life_max.set(400);
        p.stat_life.set(400);
    }
    r.run(60);
    let kinds = [1, 3, 2, 6, 21, 42, 73, 16];
    let (mut round, mut died, mut most) = (0usize, false, 0);
    while r.clock.now() < o.ticks as u64 {
        let g = &r.s.g;
        let at = g.main.player.get().at(r.seats[a].as_ref().unwrap().slot as usize).get().position.get();
        if round % 6 == 0 {
            for k in 0..4 {
                npc::new_npc(g, entity_source_wiring::new(g, 0, 0), at.x as i32 + 200 * (k % 2 * 2 - 1) + 40 * k, at.y as i32 - 60, kinds[(round / 6 + k as usize) % kinds.len()], 0, 0.0, 0.0, 0.0, 0.0, 255);
            }
        }
        if round == 8 {
            g.main.day_time.set(false);
            g.main.time.set(0.0);
            trs_game::state::net_message::send_data(g, 7, -1, -1, Str::default(), 0, 0.0, 0.0, 0.0, 0, 0, 0);
            npc::spawn_on_player(g, r.seats[a].as_ref().unwrap().slot, 4, 0.0, 0.0, 0.0, 0.0);
        }
        for i in [a, b] {
            r.select(i, [1, 0, 3, 6][(round + i) % 4]);
            // At the nearest enemy this computer sees.
            let p = r.me(i);
            let s = r.seat(i);
            let c = player::entity_get_center(&s.g, &p);
            let all = s.g.main.npc.get();
            let enemy = (0..200).map(|k| all.at(k).get()).filter(|n| n.active.get() && !n.friendly.get() && n.life_max.get() > 5).map(|n| (n.position.get().x - c.x + n.width.get() as f32 / 2.0, n.position.get().y - c.y + n.height.get() as f32 / 2.0));
            let (x, y) = enemy.min_by(|m, n| (m.0.hypot(m.1)).total_cmp(&n.0.hypot(n.1))).unwrap_or((80.0, 0.0));
            s.held = (USE | if x < 0.0 { LEFT } else { RIGHT } | if round % 3 == 0 { JUMP } else { 0 }, x.clamp(-900.0, 900.0) as i32, y.clamp(-500.0, 500.0) as i32);
        }
        if round == 5 {
            let p = r.me(b);
            commands::scene(&r.seat(b).g, &p, 100, 0, 0);
            r.expect("he is dead", r.me(b).dead.get());
            died = true;
        }
        for t in 0..60 {
            if t == 30 {
                r.ask();
            }
            r.tick();
            r.came_back |= died && !r.me(b).dead.get() && r.s.g.main.player.get().at(r.seats[b].as_ref().unwrap().slot as usize).get().stat_life.get() > 0;
            most = most.max((0..200).filter(|k| r.s.g.main.npc.get().at(*k).get().active.get()).count());
        }
        if round == 6 {
            let slot = r.seat(b).slot as usize;
            let (dead, seen) = (r.s.g.main.player.get().at(slot).get().dead.get(), r.seats[a].as_ref().unwrap().g.main.player.get().at(slot).get().dead.get());
            r.expect("the server and the other know of the death", dead && seen && r.heard(a, "Boris"));
        }
        round += 1;
    }
    r.hands_off();
    let back = r.came_back;
    r.expect("somebody died and came back", died && back);
    println!("up to {most} NPCs at once");
}

/// Joining in every way that fails, and leaving in every way there is.
fn doors(r: &mut Room, o: &Options) {
    let a = r.connect(o, "Anna", Some("key"));
    if !r.wait_playing(a) {
        return;
    }
    let wrong = r.connect(o, "Wrong", Some("lock"));
    r.until("a wrong password is refused", 600, |r| r.stage(wrong) == Stage::Closing);
    println!("wrong password: {:?}", r.why(wrong));
    r.expect("with its reason", !r.why(wrong).is_empty());
    let asked = r.connect(o, "Boris", None);
    r.until("without a password the player is asked", 600, |r| r.stage(asked) == Stage::Password);
    let s = r.seats[asked].as_mut().unwrap();
    s.j.password(&s.g, "key");
    r.wait_playing(asked);
    r.run(60);
    // The third seat of three.
    let c = r.connect(o, "Clara", Some("key"));
    r.wait_playing(c);
    let full = r.connect(o, "Dora", Some("key"));
    r.until("a full server refuses", 600, |r| r.stage(full) == Stage::Closing);
    println!("full: {:?}", r.why(full));
    r.expect("with its reason", !r.why(full).is_empty());
    let there = |r: &Room, i: usize, name: &str| (0..255).any(|k| {
        let p = r.seats[i].as_ref().unwrap().g.main.player.get().at(k).get();
        p.active.get() && p.name.get() == Str::new(name)
    });
    // Leaving in order, and joining again with the same computer.
    let s = r.seats[asked].as_mut().unwrap();
    s.j.leave(&s.g);
    r.until("the others see that Boris left", 600, |r| !there(r, a, "Boris") && !there(r, c, "Boris"));
    r.run(30);
    r.expect("and are told", r.heard(a, "Boris has left"));
    let g = r.seats[asked].take().unwrap().g;
    let again = r.sit(g, Some("key"));
    r.wait_playing(again);
    r.until("Boris is back", 600, |r| there(r, a, "Boris") && there(r, c, "Boris"));
    // A line that breaks.
    r.cutters[c]();
    r.until("Clara's computer notices", 600, |r| r.stage(c) == Stage::Closing);
    println!("cut: {:?}", r.why(c));
    r.until("and the others", 600, |r| !there(r, a, "Clara"));
    // One who connects and says nothing, and one the server throws out.
    let (_quiet, wire, _cut) = pair(&r.clock, r.line);
    let slot = r.s.accept(Box::new(wire)).expect("a free place");
    r.until("silence ends", 3000, |r| r.s.stage(slot).is_none());
    let boris = r.seat(again).slot;
    trs_game::state::net_message::boot_player(&r.s.g, boris, given::text(&r.s.g, &Str::new("CLI.KickMessage"), &[]));
    r.until("Boris is thrown out", 600, |r| r.stage(again) == Stage::Closing);
    println!("thrown out: {:?}", r.why(again));
    r.until("and gone", 600, |r| !there(r, a, "Boris"));
    // While somebody was coming and going, Anna played on.
    r.expect("Anna still plays", r.stage(a) == Stage::Playing);
    for _ in 0..4 {
        r.ask();
        r.run(60);
    }
    let left = r.seat(a).lines.len();
    r.expect("lines of the chat came", left > 4);
}

fn me(password: &str) -> Me {
    Me { version: trs_game::mods::wire::version(&trs_game::mods::load::of(&saves())), password: password.into(), abilities: Default::default() }
}
fn there(r: &Room, i: usize, name: &str) -> bool {
    (0..255).any(|k| {
        let p = r.seats[i].as_ref().unwrap().g.main.player.get().at(k).get();
        p.active.get() && p.name.get() == Str::new(name)
    })
}

/// 13-4: joining, leaving, joining again, a cut and a kick over TCP.
fn wire(r: &mut Room, o: &Options) {
    let refused = |r: &mut Room, me: Me| r.knock(me).err();
    let (wrong, none, old) = (refused(r, me("lock")), refused(r, me("")), refused(r, Me { version: "Terraria1".into(), ..me("key") }));
    println!("refused: {wrong:?}, {none:?}, {old:?}");
    r.expect("each is refused for its reason", wrong == Some(Refusal::WrongPassword) && none == Some(Refusal::PasswordNeeded) && old == Some(Refusal::Version(VERSION.into())));
    let (a, b) = (r.connect(o, "Anna", Some("key")), r.connect(o, "Boris", Some("key")));
    if !r.wait_playing(a) || !r.wait_playing(b) {
        return;
    }
    r.run(120);
    chat::say(&r.seat(a).g, "hello over there");
    r.until("the line reached the other", 600, |r| r.heard(b, "hello over there"));
    r.ask();
    r.run(200);
    let s = r.seats[b].as_mut().unwrap();
    s.j.leave(&s.g);
    r.until("Anna sees that Boris left", 600, |r| !there(r, a, "Boris"));
    let g = r.seats[b].take().unwrap().g;
    let b = r.sit(g, Some("key"));
    r.wait_playing(b);
    r.until("Boris is back", 600, |r| there(r, a, "Boris"));
    r.cutters[b]();
    r.until("Boris' computer notices the cut", 600, |r| r.stage(b) == Stage::Closing);
    println!("cut: {:?}", r.why(b));
    r.until("and Anna", 600, |r| !there(r, a, "Boris"));
    // What a cut is called is no failure here.
    r.bad.retain(|l| !l.contains("the connection:"));
    let g = r.seats[b].take().unwrap().g;
    let b = r.sit(g, Some("key"));
    r.wait_playing(b);
    r.s.kick(r.seats[b].as_ref().unwrap().slot, given::text(&r.s.g, &Str::new("CLI.KickMessage"), &[]));
    r.until("Boris is thrown out", 600, |r| r.stage(b) == Stage::Closing);
    println!("thrown out: {:?}", r.why(b));
    r.expect("with the reason", !r.why(b).is_empty() && r.why(b) != given::text(&r.s.g, &Str::new("Net.LostConnection"), &[]).0.as_deref().unwrap_or(""));
    r.until("and gone", 600, |r| !there(r, a, "Boris"));
    r.expect("Anna still plays", r.stage(a) == Stage::Playing);
    for _ in 0..4 {
        r.ask();
        r.run(60);
    }
}

/// 13-4: guests who send rubbish, from the beginning or once they play. The server and the one who plays go on.
fn hostile(r: &mut Room, o: &Options) {
    let a = r.connect(o, "Anna", Some("key"));
    if !r.wait_playing(a) {
        return;
    }
    r.s.g.main.ignore_errors.set(true);
    r.seat(a).g.main.ignore_errors.set(true);
    let mut seed = o.seed as u64 * 2 + 1;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed >> 11
    };
    let mut rubbish = move || -> Message {
        // Often small numbers: they are what gets past the first question.
        let n = 3 + next() as usize % if next() % 8 == 0 { 3000 } else { 60 };
        let small = next() % 2 == 0;
        let mut m: Vec<u8> = (0..n).map(|_| if small && next() % 4 != 0 { (next() % 3) as u8 } else { next() as u8 }).collect();
        m[..2].copy_from_slice(&(n as u16).to_le_bytes());
        m[2] = (next() % 162) as u8;
        m.into()
    };
    for _ in 0..3 {
        let (mut w, slot) = r.knock(me("key")).unwrap_or_else(|e| panic!("{e}"));
        w.send(&rubbish());
        r.until("rubbish instead of hello ends it", 600, |r| r.s.stage(slot).is_none());
    }
    let (mut sent, mut guest) = (0, None);
    for round in 0..o.ticks / 300 {
        let g = guest.take().unwrap_or_else(|| computer(o, "Rubbish", 77));
        g.main.ignore_errors.set(true);
        let b = r.sit(g, Some("key"));
        if !r.wait_playing(b) {
            return;
        }
        for _ in 0..300 {
            if r.stage(b) == Stage::Closing {
                break;
            }
            for _ in 0..6 {
                let m = rubbish();
                r.seat(b).j.wire().send(&m);
                sent += 1;
            }
            r.tick();
        }
        println!("guest {round}: {} messages so far, {:?} {:?}", sent, r.stage(b), r.why(b));
        let s = r.seats[b].as_mut().unwrap();
        s.j.leave(&s.g);
        let slot = s.slot;
        r.until("the guest is gone", 600, |r| r.s.stage(slot).is_none());
        guest = Some(r.seats[b].take().unwrap().g);
    }
    r.run(120);
    // Rubbish fails, that is no finding; what the server's own tick says is worth reading.
    let odd: std::collections::BTreeSet<String> = r.bad.iter().filter(|b| b.contains("EXCEPTION")).cloned().collect();
    odd.iter().take(10).for_each(|b| println!("  seen: {b}"));
    r.bad.retain(|b| b.contains("not so"));
    r.expect("Anna still plays", r.stage(a) == Stage::Playing);
    let was = r.s.g.main.time.get();
    r.run(60);
    r.expect("the server's world goes on", r.s.g.main.time.get() != was);
}

/// What two players do among each other, each thing once: team, hostile, a ping, a banner, the Journey powers, research, a pylon far away.
fn among(r: &mut Room, o: &Options) {
    trs_game::state::main::set_game_mode(&r.s.g, 3);
    let [a, b] = [("Anna", 100), ("Bert", 101)].map(|(name, n)| {
        let g = computer(o, name, o.seed + n);
        g.main.active_player_file_data.get().player_file_data_player.get().difficulty.set(3);
        r.sit(g, None)
    });
    if !r.wait_playing(a) || !r.wait_playing(b) {
        return;
    }
    r.run(60);
    let slot = r.seat(a).slot as usize;
    let anna = |g: &Game| g.main.player.get().at(slot).get();
    let act = |r: &mut Room, i: usize, f: &dyn Fn(&Game, &Ref<player::Object>)| {
        let p = r.me(i);
        f(&r.seat(i).g, &p);
        r.answer();
        r.answer();
    };
    let journey = trs_game::state::main::get_is_journey_mode(&r.seats[a].as_ref().unwrap().g);
    r.expect("the players know it is a Journey world", journey);
    let me = r.me(a);
    act(r, a, &|g, p| commands::change_team(g, p, 3));
    let (at_b, at_s) = (anna(&r.seat(b).g), anna(&r.s.g));
    r.expect("Anna's team is known", at_b.team.get() == 3 && at_s.team.get() == 3);
    act(r, a, &|g, p| commands::toggle_hostile(g, p));
    r.expect("Anna is hostile for all", at_b.hostile.get() && at_s.hostile.get() && me.hostile.get());
    act(r, a, &|g, _| commands::ping(g, Vector2 { x: 100.0, y: 200.0 }));
    let heard = r.seat(b).pings.clone();
    r.expect("Bert sees the ping, once", heard == [[100.0, 200.0]]);
    let own = r.seat(a).pings.len();
    r.expect("Anna's own does not come back", own == 0);
    // What crosses the sky is the server's choice, and the same for both.
    let bird = trs_game::state::ambience_server_ambience_spawn_info::Struct { sky_entity_type: 3, target_player: r.seat(b).slot };
    r.s.g.main.ambience_server.get().forced_spawns.get().add(bird);
    r.answer();
    let skies = (r.seat(a).sky.clone(), r.seat(b).sky.clone());
    let of_bert = r.seat(b).slot as f64;
    r.expect(&format!("a balloon comes by for both: {skies:?}"), skies.0 == skies.1 && skies.0.iter().any(|s| s[0] == of_bert && s[2] == 3.0));
    // Banners.
    r.s.g.banner_system.claimable_banners.get().at(5).set(9);
    r.seats.iter().flatten().for_each(|s| s.g.banner_system.claimable_banners.get().at(5).set(9));
    act(r, a, &|g, p| drop(commands::run(g, p, 25, [5, 2, 0])));
    let left = |g: &Game| g.banner_system.claimable_banners.get().at(5).get();
    let lefts = (left(&r.s.g), left(&r.seat(a).g), left(&r.seat(b).g));
    r.expect(&format!("two banners are claimed: {lefts:?} left"), lefts == (7, 7, 7));
    // The powers, by their number: every one that takes what it is given.
    let powers = r.s.g.creative_power_manager.instance.get().powers_by_id.get();
    let ids: Vec<u16> = (0..32).filter(|i| powers.contains_key(i)).collect();
    let mut done = 0;
    for id in ids {
        let (toggle, slider) = (1, 0.5f32.to_bits() as i32);
        let p = r.me(a);
        let took = [toggle, slider].into_iter().any(|v| commands::run(&r.seat(a).g, &p, 21, [id as i32, v, 0]));
        r.answer();
        r.answer();
        done += took as u32;
        let state = |g: &Game| {
            let p = g.creative_power_manager.instance.get().powers_by_id.get().get(&id);
            (p.creative_powers_a_shared_toggle_power_enabled.get(), p.creative_powers_a_shared_slider_power_slider_current_value_cache.get().to_bits())
        };
        let states = (state(&r.s.g), state(&r.seat(b).g));
        r.expect(&format!("power {id}: taken {took}, server and Bert {states:?}"), states.0 == states.1);
    }
    r.expect(&format!("{done} powers were used"), done >= 10);
    let frozen = r.s.g.creative_power_manager.instance.get().powers_by_id.get().get(&0).creative_powers_a_shared_toggle_power_enabled.get();
    r.expect("the server's time stands", frozen);
    // Research reaches the team.
    act(r, b, &|g, p| commands::change_team(g, p, 3));
    let kind = 2;
    let i = r.seat(a).g.main.creative_menu.get().item_slots_for_ui.get().at(0).get();
    given::item_set_defaults(&r.seat(a).g, &i, kind, Default::default());
    i.stack.set(10);
    let p = r.me(a);
    let took = commands::run(&r.seat(a).g, &p, 22, [kind, 10, 0]);
    r.expect("the research is taken", took);
    r.answer();
    r.answer();
    let known = |g: &Game| trs_game::state::main::get_local_player_creative_tracker(g).item_sacrifices.get().sacrifice_count_by_item_persistent_id.get().to_vec().iter().map(|k| k.1).sum::<i32>();
    let counts = (known(&r.seat(a).g), known(&r.seat(b).g));
    r.expect(&format!("Bert, in her team, knows it too: {counts:?}"), counts.0 > 0 && counts.0 == counts.1);
    // A pylon nobody stands at: the server says no, to her alone.
    let mut pylon = trs_game::state::teleport_pylon_info::Struct::default();
    pylon.position_in_tiles.x = 300;
    pylon.position_in_tiles.y = 300;
    r.seat(a).g.main.pylon_system.get().pylons.get().add(pylon);
    act(r, a, &|g, p| drop(commands::run(g, p, 19, [0, 0, 0])));
    let no = r.seats[a].as_ref().unwrap().lines.iter().any(|l| l.to_lowercase().contains("pylon"));
    r.expect("the server answers about the pylon", no);
}

/// A player at a server that is another program: walks about, says a line, leaves.
fn visit(o: &Options, name: &str, password: &str) -> i32 {
    let mut g = computer(o, if name.is_empty() { "Visitor" } else { name }, o.seed + 100);
    let door = Joining::start(&o.world, me(password), slot_of);
    let wire = loop {
        match door.poll() {
            Some(Ok((w, _))) => break w,
            Some(Err(e)) => {
                println!("visit: refused: {e}");
                return 1;
            }
            None => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
    };
    let mut j = Joined::start(&g, Box::new(wire), None);
    let (begin, mut ticks, mut lines, mut seen) = (Instant::now(), 0u32, vec![], None);
    let mut next = Instant::now();
    while ticks < o.ticks && begin.elapsed().as_secs() < 30 + o.ticks as u64 / 30 {
        if j.before(&mut g) {
            ticks += 1;
            if ticks == 1 {
                println!("visit: in the world after {:.1} s", begin.elapsed().as_secs_f64());
            }
            if ticks == 60 {
                chat::say(&g, "hello from a visitor");
            }
            let me = g.main.player.get().at(g.main.my_player.get() as usize).get();
            match ticks {
                90 => commands::change_team(&g, &me, 1),
                120 => commands::toggle_hostile(&g, &me),
                t if t > 120 && t % 240 == 0 => commands::ping(&g, Vector2 { x: me.position.get().x / 16.0 + 12.0, y: me.position.get().y / 16.0 }),
                _ => {}
            }
            input::hold(&g, &me, if ticks / 120 % 2 == 0 { RIGHT } else { LEFT }, 40, 0);
            host_write::clocks(&g, ticks as i64);
            host_write::tick(&g);
            effects::sweep(&g);
            for e in g.effects.take() {
                if e.what == "ping" {
                    lines.push(format!("(a ping at {:.0}, {:.0})", e.numbers[0], e.numbers[1]));
                }
            }
            for p in (0..255).filter(|i| *i != g.main.my_player.get() as usize).map(|i| g.main.player.get().at(i).get()).filter(|p| p.active.get()) {
                let now = format!("({} is on team {}, {})", p.name.get().0.as_deref().unwrap_or(""), p.team.get(), if p.hostile.get() { "hostile" } else { "peaceful" });
                if seen.as_ref() != Some(&now) {
                    lines.push(now.clone());
                    seen = Some(now);
                }
            }
            g.tell.clear();
            lines.extend(g.sync.take().into_iter().filter_map(|e| e.text));
        }
        if !j.after(&g) {
            break;
        }
        next += std::time::Duration::from_micros(16_667);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    let ended = g.netplay.disconnect.get();
    println!("visit: {ticks} ticks, {}, status {:?}, log {:?}", if ended { "sent away" } else { "leaves" }, g.net.status.borrow(), j.log);
    lines.iter().for_each(|l| println!("  heard: {l}"));
    if !ended {
        j.leave(&g);
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    (ticks == 0) as i32
}

fn check() -> i32 {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let number = |name: &str, or: u64| a.iter().find_map(|x| x.strip_prefix(name)).and_then(|v| v.parse().ok()).unwrap_or(or);
    let words: Vec<&String> = a.iter().filter(|x| !x.starts_with("--")).collect();
    let [scene, world, character] = words[..] else {
        eprintln!("game_pair_check work|fight|doors|among|wire|hostile|traffic WORLD.wld PLAYER.plr, or visit HOST:PORT PLAYER.plr [--name=X] [--password=X]   [--tcp] [--ticks=N] [--delay=N] [--jitter=N] [--seed=N] [--mistake] [--log] [--watch=X,Y]");
        return 2;
    };
    let seed = number("--seed=", 1);
    let line = Line { delay: number("--delay=", 5), jitter: number("--jitter=", 3), seed, local: false };
    let has = |x: &str| a.iter().any(|y| y == x);
    given::FIXED.store(seed as u64 + 1, std::sync::atomic::Ordering::Relaxed);
    let o = Options { world: world.clone(), player: character.clone(), ticks: number("--ticks=", 3600) as u32, line, seed: seed as i32, log: has("--log"), npcs: number("--npcs=", 0) as usize, tcp: has("--tcp") || matches!(scene.as_str(), "wire" | "hostile"), watch: a.iter().find_map(|x| x.strip_prefix("--watch=")?.split_once(',')).map(|w| (w.0.parse().unwrap_or(0), w.1.parse().unwrap_or(0))) };
    if scene == "visit" {
        let word = |name: &str| a.iter().find_map(|x| x.strip_prefix(name)).unwrap_or("").to_string();
        return visit(&o, &word("--name="), &word("--password="));
    }
    if scene == "traffic" {
        let players: Vec<usize> = a.iter().find_map(|x| x.strip_prefix("--players=")).unwrap_or("4,16,64").split(',').filter_map(|n| n.parse().ok()).collect();
        return traffic::traffic(&o, &players, has("--sleeper"));
    }
    let begin = Instant::now();
    let doors_scene = matches!(scene.as_str(), "doors" | "wire" | "hostile");
    let mut r = Room::new(&o, if doors_scene { "key" } else { "" }, if doors_scene { 3 } else { 255 });
    println!("{scene}: server ready after {:.1} s", begin.elapsed().as_secs_f64());
    match scene.as_str() {
        "work" => work(&mut r, &o),
        "fight" => fight(&mut r, &o),
        "doors" => doors(&mut r, &o),
        "among" => among(&mut r, &o),
        "wire" => wire(&mut r, &o),
        "hostile" => {
            hostile(&mut r, &o);
            r.bad.iter().take(20).for_each(|b| println!("  {b}"));
            println!("hostile: {} in {:.0} s", if r.bad.is_empty() { "the server stands" } else { "FAILED" }, begin.elapsed().as_secs_f64());
            return !r.bad.is_empty() as i32;
        }
        _ => return 2,
    }
    r.hands_off();
    if has("--mistake") {
        // The ground under the first player, at their computer only.
        let (x, y) = r.feet(0);
        let t = r.seat(0).g.grid.at(x, y + 1);
        t.type_.set(t.type_.get() ^ 1);
        t.s_tile_header.set(t.s_tile_header.get() | 0x20);
    }
    for _ in 0..3 {
        r.run(100);
        r.ask();
    }
    r.run(40);
    r.same();
    let now = ground(&r.s.g);
    println!("{} tiles of the server's world have changed", now.iter().zip(&r.ground).filter(|(a, b)| a != b).count());
    let mut print = 0u32;
    for (i, s) in r.seats.iter().enumerate().filter_map(|(i, s)| Some((i, s.as_ref()?))).collect::<Vec<_>>() {
        println!("player {i}: {} comparisons, {} parts of the world, {} things, {} differ; slowest tick {:.0} ms", s.j.comparer.made, s.j.comparer.parts, s.j.comparer.things, s.j.comparer.found.len(), s.worst);
        r.bad.extend(s.j.comparer.found.iter().take(12).map(|f| format!("player {i}: {f}")));
    }
    for g in std::iter::once(&r.s.g).chain(r.seats.iter().flatten().map(|s| &s.g)) {
        for x in 0..g.grid.width() {
            g.grid.column(x).iter().for_each(|t| print = print.rotate_left(5).wrapping_mul(0x0100_0193) ^ (t.type_.get() as u32 + ((t.liquid.get() as u32) << 16)));
        }
        for i in 0..200 {
            let n = g.main.npc.get().at(i).get();
            let v: Vector2 = n.position.get();
            print = print.rotate_left(5).wrapping_mul(0x0100_0193) ^ v.x.to_bits() ^ v.y.to_bits().rotate_left(9) ^ n.life.get() as u32;
        }
        print = print.wrapping_mul(0x0100_0193) ^ g.rand().next() as u32;
    }
    let mut ms = std::mem::take(&mut r.server_ms);
    ms.sort_by(f64::total_cmp);
    println!("server: {} ticks, middle {:.1} ms, one in a hundred over {:.1} ms, slowest {:.0} ms", ms.len(), ms[ms.len() / 2], ms[ms.len() * 99 / 100], ms[ms.len() - 1]);
    let (n, mut seen) = (r.bad.len(), std::collections::HashSet::new());
    r.bad.iter().filter(|b| seen.insert((*b).clone())).take(40).for_each(|b| println!("  {b}"));
    println!("{scene}: {} after {} ticks in {:.0} s; the run's fingerprint {print:08x}", if n == 0 { "everything is equal".to_string() } else { format!("{n} differences or failures") }, r.clock.now(), begin.elapsed().as_secs_f64());
    (n != 0) as i32
}

fn main() {
    // An exception of the game is no message on the screen.
    std::panic::set_hook(Box::new(|i| {
        if std::env::var_os("PAIR_TRACE").is_some() {
            eprintln!("{i}\n{}", std::backtrace::Backtrace::force_capture());
        }
    }));
    let code = std::thread::Builder::new().stack_size(1 << 30).spawn(check).unwrap().join().unwrap_or_else(|e| {
        println!("ended by: {}", trs_game::host::why(e));
        101
    });
    std::process::exit(code);
}
