//! What a server with many players sends, and what that costs it (plan 76, 13-8). One player is played for real and what their computer sends is written
//! down; then many copies of them join a fresh server and send the same, each a little later than the one before. A copy only counts what it gets, so 64
//! of them fit in one program. They all stand near each other: the most a server of that size ever has to send.

use super::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

/// From the beginning of the first join until all are in the world, and then so long is measured.
const SETTLED: u64 = 240;
const MEASURED: u64 = 600;
/// Between one player's joining and the next one's.
const APART: u64 = 4;

/// A connection that writes down what is sent.
struct Recorder {
    wire: Box<dyn Connection>,
    clock: Clock,
    sent: Rc<RefCell<Vec<(u64, Message)>>>,
}
impl Connection for Recorder {
    fn send(&mut self, m: &Message) {
        self.sent.borrow_mut().push((self.clock.now(), m.clone()));
        self.wire.send(m);
    }
    fn receive(&mut self) -> Option<Message> {
        self.wire.receive()
    }
    fn is_open(&self) -> bool {
        self.wire.is_open()
    }
    fn close(&mut self) {
        self.wire.close()
    }
    fn is_local(&self) -> bool {
        self.wire.is_local()
    }
}

/// Anna joins, walks, digs, builds, shoots and swings.
fn recorded(o: &Options, ticks: u64) -> Vec<(u64, Message)> {
    let mut r = Room::new(o, "", 255);
    let g = computer(o, "Anna", o.seed + 100);
    let (here, there, _) = pair(&r.clock, Line { delay: 2, jitter: 0, ..o.line });
    let slot = r.s.accept(Box::new(there)).unwrap();
    let sent = Rc::new(RefCell::new(vec![]));
    let wire = Recorder { wire: Box::new(here), clock: r.clock.clone(), sent: sent.clone() };
    let j = Joined::start(&g, Box::new(wire), None);
    r.seats.push(Some(Seat { g, j, slot, held: (0, 40, 0), plays: false, lines: vec![], pings: vec![], sky: vec![], worst: 0.0, ticks: 0 }));
    r.wait_playing(0);
    [(0, 3509, 1), (1, 9, 900), (2, 30, 900), (3, 8, 90), (4, 95, 1), (5, 97, 999), (6, 3507, 1)].map(|(slot, kind, n)| r.give(0, slot, kind, n));
    let mut round = 0;
    while r.clock.now() < ticks {
        let p = r.me(0);
        p.stat_life_max.set(400);
        p.stat_life.set(if p.dead.get() { 0 } else { 400 });
        let (x, y) = r.feet(0);
        let side = if round / 6 % 2 == 0 { 1 } else { -1 };
        match round % 6 {
            0 => (r.select(0, 0), r.aim(0, x + 2 * side, y + 1, USE)),
            1 => (r.select(0, 1), r.aim(0, x + 3 * side, y - 1, USE)),
            2 => (r.select(0, 4), r.aim(0, x + 20 * side, y - 4, USE)),
            3 => (r.select(0, 3), r.aim(0, x - side, y - 2, USE)),
            4 => (r.select(0, 6), r.aim(0, x + 3 * side, y - 1, USE)),
            _ => ((), r.seat(0).held = (if side < 0 { LEFT } else { RIGHT } | if r.clock.now() % 40 < 20 { JUMP } else { 0 }, side * 60, 0)),
        };
        r.run(40);
        round += 1;
    }
    if !r.bad.is_empty() {
        println!("  while recording: {:?}", &r.bad[..r.bad.len().min(3)]);
    }
    sent.take()
}

struct Copy {
    wire: Box<dyn Connection>,
    slot: i32,
    begins: u64,
    at: usize,
    name: String,
    /// Never looks at what arrives.
    asleep: bool,
}

/// What one player got.
#[derive(Default)]
struct Got {
    kinds: BTreeMap<u8, (usize, usize)>,
    ticks: Vec<Vec<u8>>,
}

fn sorted(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(f64::total_cmp);
    let n = v.len().max(1);
    (v.iter().sum::<f64>() / n as f64, v.get(n * 99 / 100).copied().unwrap_or(0.0), v.last().copied().unwrap_or(0.0))
}
/// The processor time of the whole program, in ms.
fn processor() -> f64 {
    let all = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let part = |n: usize| all.rsplit(')').next().and_then(|s| s.split_whitespace().nth(n)).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    (part(11) + part(12)) * 10.0
}

/// How small one player's bytes get when every tick's are packed as one, and what that costs.
fn packed(ticks: &[Vec<u8>], level: u32) -> (usize, usize, f64) {
    let t = Instant::now();
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(level));
    ticks.iter().filter(|b| !b.is_empty()).for_each(|b| {
        z.write_all(b).unwrap();
        z.flush().unwrap();
    });
    (ticks.iter().map(Vec::len).sum(), z.finish().unwrap().len(), t.elapsed().as_secs_f64() * 1e3)
}

fn many(o: &Options, n: usize, script: &[(u64, Message)], sleeper: bool) -> bool {
    let clock = Clock::default();
    let mut s = Server::start(&o.world, &super::saves(), "", 255, Rand::new(o.seed)).unwrap_or_else(|e| panic!("{e}"));
    let door = o.tcp.then(|| Door::open("127.0.0.1:0", me(""), slot_of).expect("a port"));
    let mut all: Vec<Copy> = vec![];
    let (joined, end) = (n as u64 * APART + SETTLED, n as u64 * APART + SETTLED + MEASURED);
    let (mut joining, mut playing, mut whole) = (vec![], vec![], Got::default());
    let (mut first, mut arrived, mut lost) = (Got::default(), Got::default(), vec![]);
    let (mut used, mut next, mut raw) = (0.0, Instant::now(), Vec::<Vec<u8>>::new());
    let (mut behind, mut slow, mut line) = (0, vec![], 0);
    for now in 0..end {
        clock.tick();
        if now == joined {
            used = processor();
            line = all.iter().map(|c| c.wire.on_line().1).sum::<u64>();
        }
        if all.len() < n && now % APART == 0 {
            let i = all.len();
            let (here, there): (Box<dyn Connection>, Box<dyn Connection>) = match &door {
                Some(d) => {
                    let j = Joining::start(&d.address.to_string(), me(""), slot_of);
                    let wait = || std::thread::sleep(Duration::from_micros(200));
                    let here = loop { if let Some(r) = j.poll() { break r.unwrap().0; } wait() };
                    let there = loop { if let Some(r) = d.next() { break r.unwrap().wire; } wait() };
                    (Box::new(here), Box::new(there))
                }
                None => {
                    let (a, b, _) = pair(&clock, Line::default());
                    (Box::new(a), Box::new(b))
                }
            };
            let slot = s.accept(there).expect("a slot");
            all.push(Copy { wire: here, slot, begins: now, at: 0, name: format!("B{i:03}"), asleep: sleeper && i == 1 });
        }
        let mut told = vec![];
        for (i, c) in all.iter_mut().enumerate() {
            while let Some((_, m)) = script.get(c.at).filter(|m| m.0 <= now - c.begins) {
                let mut m = m.to_vec();
                // Message 4 has the name.
                if m[2] == 4 {
                    let at = m.windows(4).position(|w| w == b"Anna").expect("the name");
                    m[at..at + 4].copy_from_slice(c.name.as_bytes());
                }
                told.push(m[2]);
                c.wire.send(&m.into());
                c.at += 1;
            }
            if c.asleep {
                continue;
            }
            let mut bytes = vec![];
            while let Some(m) = c.wire.receive() {
                for got in [Some(&mut whole).filter(|_| now >= joined), Some(&mut arrived).filter(|_| now < joined), Some(&mut first).filter(|_| i == 0 && now >= joined)].into_iter().flatten() {
                    let k = got.kinds.entry(m[2]).or_default();
                    *k = (k.0 + 1, k.1 + m.len());
                }
                if m[2] == 10 {
                    use std::io::Read;
                    let mut r = vec![];
                    flate2::read::DeflateDecoder::new(&m[3..]).read_to_end(&mut r).expect("a part of the world");
                    if raw.len() < 200 {
                        raw.push(r);
                    }
                }
                if i == 0 {
                    bytes.extend_from_slice(&m);
                }
            }
            if i == 0 {
                if now >= joined { first.ticks.push(bytes) } else { arrived.ticks.push(bytes) }
            }
        }
        // A crowd that does not go away: flying eyes, slimes, zombies, bats.
        if o.npcs > 0 && now + 60 > joined && now % 4 == 0 {
            let g = &s.g;
            let alive = (0..200).filter(|i| g.main.npc.get().at(*i).get().active.get()).count();
            if alive < o.npcs {
                let at = g.main.player.get().at(0).get().position.get();
                let x = at.x as i32 + (now as i32 / 4 % 100 - 50) * 16;
                npc::new_npc(g, entity_source_wiring::new(g, 0, 0), x, at.y as i32 - 160, [2, 1, 3, 49][now as usize / 4 % 4], 0, 0.0, 0.0, 0.0, 0.0, 255);
            }
        }
        let t = Instant::now();
        s.tick();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if now < joined {
            joining.push(ms);
            told.sort();
            told.dedup();
            slow.push((ms, now, told));
        } else { playing.push(ms) }
        lost.extend(s.log.drain(..).filter(|l| !l.contains(" has joined")).map(|l| format!("tick {now}: {l}")));
        if door.is_some() {
            next += Duration::from_micros(16_667);
            let left = next.saturating_duration_since(Instant::now());
            behind += left.is_zero() as u32;
            if left.is_zero() {
                next = Instant::now();
            }
            std::thread::sleep(left);
        }
    }
    let used = (processor() - used) / MEASURED as f64;
    let inside = all.iter().filter(|c| s.stage(c.slot) == Some(Stage::Playing)).count();
    let (mean, most, worst) = sorted(playing);
    let (jm, _, jw) = sorted(joining);
    let sum = |g: &Got| g.kinds.values().fold((0, 0), |a, k| (a.0 + k.0, a.1 + k.1));
    let (count, bytes) = sum(&whole);
    let per = (n - sleeper as usize) as f64 * MEASURED as f64;
    println!("== {n} players{}, {inside} in the world at the end", if o.tcp { " over TCP" } else { "" });
    println!("  the server's tick: {mean:.2} ms, 99 of 100 under {most:.2}, worst {worst:.2}; while they join {jm:.2}, worst {jw:.2}; {} NPCs", (0..200).filter(|i| s.g.main.npc.get().at(*i).get().active.get()).count());
    println!("  one player gets {:.1} messages and {:.0} bytes a tick, {:.1} KB/s; the server sends {:.2} MB/s", count as f64 / per, bytes as f64 / per, bytes as f64 / per * 60.0 / 1024.0, bytes as f64 / MEASURED as f64 * 60.0 / 1048576.0);
    if o.tcp {
        let line = all.iter().map(|c| c.wire.on_line().1).sum::<u64>() - line;
        println!("  on the line that is {:.0}% of the bytes, {:.1} KB/s for each player", line as f64 * 100.0 / bytes as f64, line as f64 / per * 60.0 / 1024.0);
        println!("  the whole program with the players' ends uses {used:.2} ms of processor a tick; {behind} ticks were late");
    }
    slow.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("  the slowest while they join, with what had arrived: {}", slow.iter().take(3).map(|(ms, at, m)| format!("{ms:.1} ms in tick {at} {m:?}")).collect::<Vec<_>>().join(", "));
    let mut kinds: Vec<_> = whole.kinds.iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1 .1));
    println!("  by kind: {}", kinds.iter().take(9).map(|(k, v)| format!("{k}: {:.0}% ({:.1} a tick, {} bytes)", v.1 as f64 * 100.0 / bytes as f64, v.0 as f64 / per, v.1 / v.0)).collect::<Vec<_>>().join(", "));
    if let Some(p) = arrived.kinds.get(&10) {
        println!("  parts of the world: {} with {} bytes on average; one player's joining {:.0} KB", p.0, p.1 / p.0, arrived.ticks.iter().map(Vec::len).sum::<usize>() as f64 / 1024.0);
    }
    if !raw.is_empty() {
        let t = Instant::now();
        let small: usize = raw.iter().map(|r| { let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(1)); z.write_all(r).unwrap(); z.finish().unwrap().len() }).sum();
        let n = raw.len();
        println!("  unpacked they have {} bytes on average, the largest {}; packing one at level 1 takes {:.2} ms and leaves {}", raw.iter().map(Vec::len).sum::<usize>() / n, raw.iter().map(Vec::len).max().unwrap(), t.elapsed().as_secs_f64() * 1e3 / n as f64, small / n);
    }
    if !o.tcp {
        for level in [1, 3, 6] {
            let (a, b, ms) = packed(&first.ticks, level);
            println!("  packed at level {level}: {:.0}% of the bytes, {:.0} us a tick for each player", b as f64 * 100.0 / a.max(1) as f64, ms * 1e3 / MEASURED as f64);
        }
    }
    lost.iter().take(6).for_each(|l| println!("  {l}"));
    let slow_gone = sleeper.then(|| s.stage(all[1].slot).is_none());
    if let Some(gone) = slow_gone {
        println!("  the player who never reads: {}", if gone { "let go" } else { "still waited for" });
    }
    inside >= n - sleeper as usize
}

/// `--players=4,16,64`; `--sleeper`: the second player never reads (over TCP).
pub fn traffic(o: &Options, players: &[usize], sleeper: bool) -> i32 {
    let most = *players.iter().max().unwrap_or(&4) as u64;
    let script = recorded(o, most * APART + SETTLED + MEASURED);
    let last = script.last().map_or(0, |l| l.0);
    println!("recorded: {} messages, {} bytes in {last} ticks", script.len(), script.iter().map(|m| m.1.len()).sum::<usize>());
    let good = players.iter().map(|n| many(o, *n, &script, sleeper)).filter(|ok| !ok).count();
    println!("traffic: {}", if good == 0 { "everybody stayed" } else { "SOMEBODY WAS LOST" });
    (good != 0) as i32
}
