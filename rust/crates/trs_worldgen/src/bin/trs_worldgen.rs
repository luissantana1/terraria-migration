//! Makes one new world for another program: the C# host (csharp/common/PortDiag/WorldGenBridge.cs). It is a process of its own, so that a broken
//! generation cannot take the game down with it.
//! In, on stdin: lines `<key>\t<value>` (see `read`), then `go`. When stdin ends after that, the generation stops.
//! Out, on stdout: `p\t<share of the whole>\t<share of the pass>\t<localisation key>` when something changed, at the end `failed\t<why>`, `stopped` or
//! `done\t<world id>\t<bytes>` and the world file itself.

use std::io::{BufRead, Write};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::Duration;
use trs_worldgen::create::{create, Failure, NewWorld};
use trs_worldgen::progress::Watch;
use trs_worldgen::start::Choices;
use trs_worldgen::wld::{self, Header};

fn main() {
    let new = match read(&mut std::io::stdin().lock()) {
        Ok(n) => n,
        Err(e) => {
            println!("failed\t{e}");
            std::process::exit(2);
        }
    };
    let watch = Arc::new(Watch::default());
    let w = watch.clone();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        w.stop.store(true, Relaxed);
    });
    let w = watch.clone();
    let making = std::thread::spawn(move || create(&new, w, |_, _| ()));
    let mut last = Default::default();
    while !making.is_finished() {
        let now = watch.now();
        if now != last {
            println!("p\t{:.4}\t{:.4}\t{}", now.2, now.1, now.0);
            last = now;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let code = match making.join().unwrap_or_else(|_| Err(Failure::Broken("panic".into()))) {
        Ok(file) => {
            println!("done\t{}\t{}", wld::world_id(&file), file.len());
            std::io::stdout().write_all(&file).and_then(|_| std::io::stdout().flush()).is_err() as i32
        }
        Err(Failure::Stopped) => {
            println!("stopped");
            3
        }
        Err(Failure::Broken(e)) => {
            println!("failed\t{}", e.replace('\n', " "));
            1
        }
    };
    std::process::exit(code);
}

fn read(from: &mut dyn BufRead) -> Result<NewWorld, String> {
    let choices = Choices { width: 0, height: 0, seed: 0, evil: -1, game_mode: 0, special: vec![], today: (1, 1) };
    let mut n = NewWorld { choices, secret: vec![], header: Header::default(), words: Default::default() };
    for line in from.lines() {
        let line = line.map_err(|e| e.to_string())?;
        // .NET's writer puts a byte order mark in front of the first line.
        let line = line.trim_start_matches('\u{feff}');
        if line == "go" {
            let sizes = [(4200, 1200), (6400, 1800), (8400, 2400)];
            return if sizes.contains(&(n.choices.width, n.choices.height)) { Ok(n) } else { Err(format!("no world size {} x {}", n.choices.width, n.choices.height)) };
        }
        let (key, value) = line.split_once('\t').ok_or(format!("no value: {line}"))?;
        let bad = || format!("bad value: {line}");
        let number = || value.parse::<i32>().map_err(|_| bad());
        let long = || value.parse::<i64>().map_err(|_| bad());
        let names = || value.split(',').filter(|s| !s.is_empty()).map(String::from).collect::<Vec<_>>();
        match key {
            "width" => n.choices.width = number()?,
            "height" => n.choices.height = number()?,
            "seed" => n.choices.seed = number()?,
            "evil" => n.choices.evil = number()?,
            "mode" => n.choices.game_mode = number()?,
            "month" => n.choices.today.0 = number()?,
            "day" => n.choices.today.1 = number()?,
            "special" => n.choices.special = names(),
            "secret" => n.secret = names(),
            "name" => n.header.name = plain(value),
            "seedtext" => n.header.seed_text = plain(value),
            "id" => {
                let bytes: Vec<u8> = (0..value.len() / 2).filter_map(|i| u8::from_str_radix(value.get(2 * i..2 * i + 2)?, 16).ok()).collect();
                n.header.id = bytes.try_into().map_err(|_| bad())?;
            }
            "created" => n.header.created = long()?,
            "saved" => n.header.saved = long()?,
            "word" => {
                let (k, v) = value.split_once('\t').ok_or_else(bad)?;
                n.words.insert(k.into(), plain(v));
            }
            _ => return Err(format!("unknown: {line}")),
        }
    }
    Err("the choices end early".into())
}

/// `\n`, `\t` and `\\` stand for a line's end, a tab and a backslash.
fn plain(s: &str) -> String {
    let (mut out, mut c) = (String::new(), s.chars());
    while let Some(x) = c.next() {
        out.push(match x {
            '\\' => match c.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                _ => '\\',
            },
            x => x,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_read_and_nonsense_is_refused() {
        let ok = "\u{feff}width\t4200\nheight\t1200\nseed\t7\nevil\t1\nspecial\tDrunk,Remix\nsecret\t\nname\tA\\\\b\nid\t000102030405060708090a0b0c0d0e0f\nword\tEpitaph:3\tone\\ntwo\n";
        let n = read(&mut format!("{ok}go\n").as_bytes()).unwrap();
        assert_eq!((n.choices.seed, n.choices.special.len(), n.secret.len(), n.header.id[15]), (7, 2, 0, 15));
        assert_eq!((n.header.name.as_str(), n.words["Epitaph:3"].as_str()), ("A\\b", "one\ntwo"));
        assert!(read(&mut ok.as_bytes()).is_err(), "without go");
        for bad in ["seed\tx", "id\t00", "size\t1", "width\t4201", "seed"] {
            assert!(read(&mut format!("{ok}{bad}\ngo\n").as_bytes()).is_err(), "{bad}");
        }
    }
}
