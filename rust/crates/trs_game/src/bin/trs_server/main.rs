//! The server program (plan 76, 13-4 and 13-7; vanilla: `LaunchInitializer`, `Main.LoadDedConfig`, `Main.DedServ`):
//!   trs_server [-config FILE] [-world FILE.wld] [-autocreate 1|2|3] [-worldname NAME] [-seed SEED] [-port 7777] [-ip ADDRESS] [-password WORD]
//!              [-players 255] [-motd TEXT] [-banlist FILE] [-secure] [-worldrollbackstokeep 2] [-forcepriority 0..5] [-savedirectory FOLDER]
//!              [-autoshutdown]
//! The config file is vanilla's `serverconfig.txt` and wins over the command line, but for `-seed`, `-password` and `-forcepriority`. Without a world the
//! console asks for one, among `Worlds` in the save directory (the current folder if none is named). `help` at the console lists the commands.
//! `-autoshutdown` (Host & Play): the program ends when whoever started it closes its input or ends; the password may come in `TRS_JOIN_PASSWORD`.
//! The world is saved every ten minutes, when the last player leaves, at `exit`, and when the program is asked to end (Ctrl+C).

mod console;
mod worlds;

use std::collections::HashMap;
use std::io::{BufRead, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use trs_game::files::ServerConfig;
use trs_game::game::Game;
use trs_game::given;
use trs_game::net::server::Server;
use trs_game::net::slot_of;
use trs_net::hello::Me;
use trs_net::tcp::Door;
use trs_worldgen::rt::{Exception, NotPorted, Rand, Str};

const TICK: Duration = Duration::from_nanos(16_666_667);
const SAVE_EVERY: Duration = Duration::from_secs(600);

static END: AtomicBool = AtomicBool::new(false);

extern "C" fn ended(_: i32) {
    END.store(true, SeqCst);
}
unsafe extern "C" {
    fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
    #[cfg(unix)]
    fn setpriority(which: i32, who: u32, nice: i32) -> i32;
}

/// A text of the language's table, with its words.
fn text(g: &Game, key: &str, words: &[&str]) -> String {
    let words: Vec<_> = words.iter().map(|w| ("", Str::new(w))).collect();
    given::text(g, &Str::new(key), &words).0.as_deref().unwrap_or("").to_string()
}
/// `LocalizedText.EqualsCommand`.
fn equals(g: &Game, line: &str, key: &str) -> bool {
    line.to_lowercase() == text(g, key, &[])
}
/// `Utils.ParseCommandPrefix`: what comes after the word.
fn parse_prefix<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let rest = line.get(..word.len()).filter(|w| w.eq_ignore_ascii_case(word)).map(|_| &line[word.len()..])?;
    if rest.is_empty() { Some("") } else { rest.strip_prefix(' ') }
}
fn clear() {
    if std::io::stdout().is_terminal() {
        print!("\x1b[2J\x1b[H");
    }
}

/// The lines of the console.
pub struct Input(Receiver<String>);

impl Input {
    /// `None`: the console has closed.
    pub fn ask(&self, question: &str) -> Option<String> {
        print!("{question}");
        let _ = std::io::stdout().flush();
        let line = self.0.recv().ok();
        if !std::io::stdin().is_terminal() {
            println!();
        }
        line
    }
}

/// `Utils.ParseArguements`: a name with `-` or `+`, then everything up to the next one.
fn arguments(all: impl Iterator<Item = String>) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let mut name = None;
    for a in all.filter(|a| !a.is_empty()) {
        if a.starts_with(['-', '+']) {
            let n = a.to_lowercase();
            found.insert(n.clone(), String::new());
            name = Some(n);
        } else if let Some(v) = name.as_ref().and_then(|n| found.get_mut(n)) {
            if !v.is_empty() {
                v.push(' ');
            }
            v.push_str(&a);
        }
    }
    found
}

/// The command line as lines of a config file, around the real one: a later line wins.
fn settings(a: &HashMap<String, String>, file: &str) -> ServerConfig {
    let line = |names: &[&str], key: &str| names.iter().find_map(|n| a.get(*n)).map(|v| format!("{key}={v}\n")).unwrap_or_default();
    let mut all = String::new();
    for (names, key) in [
        (&["-p", "-port"][..], "port"),
        (&["-maxplayers", "-players"], "maxplayers"),
        (&["-lang"], "lang"),
        (&["-language"], "language"),
        (&["-worldname"], "worldname"),
        (&["-motd"], "motd"),
        (&["-banlist"], "banlist"),
        (&["-worldrollbackstokeep"], "worldrollbackstokeep"),
        (&["-autocreate"], "autocreate"),
        (&["-world"], "world"),
    ] {
        all += &line(names, key);
    }
    if a.contains_key("-secure") {
        all += "secure=1\n";
    }
    all += file;
    all += "\n";
    all += &line(&["-seed"], "seed");
    all += &line(&["-pass", "-password"], "password");
    ServerConfig::parse(&all)
}

/// The classes of vanilla as Linux knows them; only root may go below 0.
fn set_priority(class: i32) {
    #[cfg(unix)]
    unsafe {
        setpriority(0, 0, [-20, -10, -5, 0, 10, 19][class.clamp(0, 5) as usize]);
    }
}

fn save(s: &Server) {
    let t = Instant::now();
    match s.save() {
        Ok(()) => println!("world saved in {} ms", t.elapsed().as_millis()),
        Err(e) => println!("WORLD NOT SAVED: {e}"),
    }
}

fn run() -> i32 {
    match serve() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn serve() -> Result<(), String> {
    let a = arguments(std::env::args().skip(1));
    let file = match a.get("-config") {
        Some(f) => std::fs::read_to_string(f).unwrap_or_else(|e| {
            println!("the config file {f} is not used: {e}");
            String::new()
        }),
        None => String::new(),
    };
    let c = settings(&a, &file);
    let bound = a.contains_key("-autoshutdown");
    set_priority(a.get("-forcepriority").map(|p| p.parse().unwrap_or(1)).or(c.priority).unwrap_or(1));
    let (to, lines) = channel();
    std::thread::spawn(move || {
        std::io::stdin().lock().lines().map_while(Result::ok).all(|l| to.send(l).is_ok());
        if bound {
            END.store(true, SeqCst);
        }
    });
    let input = Input(lines);

    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() as i32 ^ d.as_secs() as i32);
    let g = Server::prepare(a.get("-savedirectory").map_or(".", |f| f), Rand::new(seed & i32::MAX))?;
    c.apply(&g);
    if let Some(l) = c.language.as_deref().filter(|l| *l != "en-US").or(c.language_number.filter(|n| *n != 1).map(|_| "with that number")) {
        println!("the language {l} is not here: English");
    }
    g.netplay.spam_check.set(c.secure);
    if let Some(f) = &c.ban_list {
        g.netplay.ban_file_path.set(Str::new(f));
    }
    let mut port = c.port.unwrap_or(7777);
    let mut password = c.password.clone().or_else(|| std::env::var("TRS_JOIN_PASSWORD").ok()).unwrap_or_default();
    let world = match &c.world {
        Some(w) => {
            if !std::path::Path::new(w).exists() && c.auto_create.is_some_and(|n| n > 0) {
                worlds::create(&g, worlds::wanted(&g, &c), Ok(w.into()))?;
            }
            w.clone()
        }
        None if bound => return Err("no world".into()),
        None => {
            let w = worlds::choose(&g, &input).ok_or("no world was chosen")?;
            if let Some(n) = w.players {
                g.main.max_net_players.set(n);
            }
            port = w.port as i32;
            password = w.password;
            w.world
        }
    };
    let port = u16::try_from(port).map_err(|_| format!("{port} is no port"))?;
    let mut s = Server::open(g, &world, "")?;
    let ip = a.get("-ip").map_or("0.0.0.0", |i| i);
    let me = Me { version: trs_game::mods::wire::version(&s.g.mods.loaded), password: password.clone(), abilities: [("mods' settings".to_string(), trs_game::mods::settings::shared(&s.g))].into() };
    let door = Door::open((ip, port), me, slot_of).map_err(|e| format!("cannot listen on {ip}:{port}: {e}"))?;
    println!("{}\n", text(&s.g, "CLI.Server", &[s.g.main.version_number.get().0.as_deref().unwrap_or("")]));
    println!("listening on {}\n{}\n", door.address, text(&s.g, "CLI.HelpHint", &[]));
    // Both numbers are the same on every Linux.
    [2, 15].map(|n| unsafe { signal(n, ended) });

    let (mut next, mut saved, mut played) = (Instant::now(), Instant::now(), false);
    let mut keep = true;
    while !END.load(SeqCst) {
        while let Some(who) = door.next() {
            match who {
                Ok(a) => {
                    println!("{}", text(&s.g, "Net.ClientConnecting", &[&a.from.to_string()]));
                    s.accept(Box::new(a.wire));
                }
                Err(e) => println!("not let in: {e}"),
            }
        }
        for l in input.0.try_iter() {
            match console::line(&mut s, &door, &mut password, &l) {
                console::After::Go => {}
                console::After::Exit => END.store(true, SeqCst),
                console::After::ExitNoSave => {
                    keep = false;
                    END.store(true, SeqCst);
                }
            }
        }
        s.tick();
        s.log.drain(..).for_each(|l| println!("{l}"));
        let plays = s.playing();
        if !plays && !played {
            // The clock of the world stands still, so does this one.
            saved = Instant::now();
        }
        // With Host & Play the end comes right after, and saves.
        if played && !plays && !bound || saved.elapsed() > SAVE_EVERY {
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
        println!("{}", text(&s.g, "Net.ServerSavingOnExit", &[]));
        save(&s);
    }
    drop(s);
    // The ends of the connections go out.
    std::thread::sleep(Duration::from_millis(300));
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_and_the_file_go_together_as_in_vanilla() {
        let a = arguments("-port 1 -World /a b.wld -players 9 -seed x -secure -password k%20".split(' ').map(String::from));
        let c = settings(&a, "port=2\nseed=y\npassword=no\nmotd=Hi");
        assert_eq!((c.port, c.max_players, c.secure), (Some(2), Some(9), true));
        let all = [&c.world, &c.seed, &c.password, &c.motd].map(|t| t.as_deref().unwrap_or(""));
        assert_eq!(all, ["/a b.wld", "x", "k ", "Hi"]);
    }

    #[test]
    fn a_command_is_a_whole_word() {
        assert_eq!([parse_prefix("Say hi  you", "say"), parse_prefix("say", "say"), parse_prefix("sayhi", "say")], [Some("hi  you"), Some(""), None]);
    }
}
