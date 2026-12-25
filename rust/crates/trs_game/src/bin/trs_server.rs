//! The server program, in its simplest form (plan 76, 13-4; config file, bans and the rest come with 13-7):
//!   trs_server -world FILE.wld [-port 7777] [-ip ADDRESS] [-password WORD] [-players 8] [-savedirectory FOLDER] [-autoshutdown]
//! `-autoshutdown` (Host & Play): the program ends when whoever started it closes its input or ends; the password may come in `TRS_JOIN_PASSWORD`.
//! Lines at the console: help, playing, say TEXT, kick NAME, save, exit, exit-nosave. The world is saved every ten minutes, when the last player leaves,
//! at `exit`, and when the program is asked to end (Ctrl+C).

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use trs_game::net::server::Server;
use trs_game::net::{slot_of, VERSION};
use trs_game::{given, sync};
use trs_net::hello::Me;
use trs_net::tcp::Door;
use trs_worldgen::rt::{Exception, NotPorted, Rand, Str};
use trs_worldgen::vals::Color;

const TICK: Duration = Duration::from_nanos(16_666_667);
const SAVE_EVERY: Duration = Duration::from_secs(600);

static END: AtomicBool = AtomicBool::new(false);

extern "C" fn ended(_: i32) {
    END.store(true, SeqCst);
}
unsafe extern "C" {
    fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
}

fn save(s: &Server) {
    let t = Instant::now();
    match s.save() {
        Ok(()) => println!("world saved in {} ms", t.elapsed().as_millis()),
        Err(e) => println!("WORLD NOT SAVED: {e}"),
    }
}

fn run() -> i32 {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let of = |name: &str| a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)).cloned();
    let (Some(world), Ok(port), Ok(players)) = (of("-world"), of("-port").unwrap_or("7777".into()).parse::<u16>(), of("-players").unwrap_or("8".into()).parse()) else {
        eprintln!("trs_server -world FILE.wld [-port 7777] [-ip ADDRESS] [-password WORD] [-players 8] [-savedirectory FOLDER]");
        return 2;
    };
    let (ip, password) = (of("-ip").unwrap_or("0.0.0.0".into()), of("-password").or_else(|| std::env::var("TRS_JOIN_PASSWORD").ok()).unwrap_or_default());
    let bound = a.iter().any(|x| x == "-autoshutdown");
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() as i32 ^ d.as_secs() as i32);
    let mut s = match Server::start(&world, &of("-savedirectory").unwrap_or(".".into()), "", players, Rand::new(seed & i32::MAX)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let door = match Door::open((ip.as_str(), port), Me { version: VERSION.into(), password, abilities: Default::default() }, slot_of) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("cannot listen on {ip}:{port}: {e}");
            return 1;
        }
    };
    println!("listening on {}", door.address);
    // Both numbers are the same on every Linux.
    [2, 15].map(|n| unsafe { signal(n, ended) });
    let (to, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        std::io::stdin().lock().lines().map_while(Result::ok).all(|l| to.send(l).is_ok());
        if bound {
            END.store(true, SeqCst);
        }
    });

    let (mut next, mut saved, mut played) = (Instant::now(), Instant::now(), false);
    let mut keep = true;
    while !END.load(SeqCst) {
        while let Some(who) = door.next() {
            match who {
                Ok(a) => {
                    let slot = s.accept(Box::new(a.wire));
                    println!("{} comes in{}", a.from, slot.map_or(String::new(), |i| format!(", slot {i}")));
                }
                Err(e) => println!("not let in: {e}"),
            }
        }
        for l in lines.try_iter() {
            let (word, rest) = l.trim().split_once(' ').unwrap_or((l.trim(), ""));
            match word {
                "" => {}
                "playing" => s.names().iter().for_each(|(i, n)| println!("{i}: {n}")),
                "say" => sync::broadcast_chat_message(&s.g, Str::new(&format!("<Server> {rest}")), Color::new_i32_i32_i32(255, 240, 20), -1),
                "save" => save(&s),
                "kick" => match s.names().into_iter().find(|(_, n)| n.eq_ignore_ascii_case(rest.trim())) {
                    Some((i, _)) => s.kick(i, given::text(&s.g, &Str::new("CLI.KickMessage"), &[])),
                    None => println!("nobody is called {rest}"),
                },
                "exit" => END.store(true, SeqCst),
                "exit-nosave" => {
                    keep = false;
                    END.store(true, SeqCst);
                }
                _ => println!("help, playing, say TEXT, kick NAME, save, exit, exit-nosave"),
            }
        }
        s.tick();
        s.log.drain(..).for_each(|l| println!("{l}"));
        s.g.sync.take().into_iter().filter_map(|e| e.text).for_each(|t| println!("{t}"));
        let plays = s.playing();
        if !plays && !played {
            // The clock of the world stands still, so does this one.
            saved = Instant::now();
        }
        if played && !plays || saved.elapsed() > SAVE_EVERY {
            save(&s);
            saved = Instant::now();
        }
        played = plays;
        next += TICK;
        let now = Instant::now();
        // Far behind (a save, a slow computer): those ticks are not made up for.
        if next + 10 * TICK < now {
            next = now;
        }
        std::thread::sleep(next.saturating_duration_since(now));
    }
    if keep {
        save(&s);
    }
    drop(s);
    // The ends of the connections go out.
    std::thread::sleep(Duration::from_millis(300));
    0
}

fn main() {
    // Vanilla's exceptions are panics here, and most of them are caught where vanilla catches them.
    let shown = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if !p.payload().is::<Exception>() && !p.payload().is::<NotPorted>() {
            shown(p);
        }
    }));
    std::process::exit(std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap_or(101));
}
