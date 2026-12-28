//! The worlds of the server program: choosing, making and deleting one at the console, or making the one the settings ask for (`Main.DedServ`,
//! `Main.DedServ_SeedFlagsMenu`, `WorldFile.LoadWorld` with `autoGen`).

use crate::{clear, equals, parse_prefix, text, Input};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use terraria_rs::secret_seed::{check_input_for_secret_seed, option_from_seed_text, try_parse_copied_seed, MAX_USER_SEED_TEXT_LENGTH};
use trs_game::files::{self, ServerConfig};
use trs_game::game::Game;
use trs_game::given;
use trs_worldgen::create::{Failure, NewWorld};
use trs_worldgen::order::{make, order, words, Moment, SeedOptions, Wish};
use trs_worldgen::rt::Str;
use trs_worldgen::seed_options_gen::SEED_OPTIONS;

fn title(g: &Game) {
    println!("{}\n", text(g, "CLI.Server", &[g.main.version_number.get().0.as_deref().unwrap_or("")]));
}

/// A seed with the settings of the world it was copied from (`WorldFileData.TryApplyingCopiedSeed`).
fn copied(seed: &str, wish: &mut Wish, options: &mut SeedOptions, secret: &mut Vec<usize>) -> bool {
    let Some(c) = try_parse_copied_seed(seed) else { return false };
    options.copied(c.option_mask);
    *secret = c.secret_seed_indices;
    (wish.size, wish.game_mode, wish.evil) = (c.size_id, c.difficulty_id, c.evil_id - 1);
    (wish.seed, wish.secret_texts) = (c.processed_seed, c.secret_seed_texts);
    true
}

fn ordered(g: &Game, wish: &Wish, options: &SeedOptions, secret: &[usize]) -> NewWorld {
    let l = g.language.borrow();
    let words = l.as_ref().map(|l| words(l.manager.categories(), |k| l.manager.get_text_value(k).unwrap_or_default())).unwrap_or_default();
    order(wish, options, secret, &Moment::now(), words)
}

/// The world of the settings: `-autocreate` with a file that is not there.
pub fn wanted(g: &Game, c: &ServerConfig) -> NewWorld {
    let mut wish = Wish {
        name: c.world_name.clone().filter(|n| !n.is_empty()).unwrap_or("World".into()),
        size: c.auto_create.unwrap_or(1) - 1,
        game_mode: c.difficulty.unwrap_or(0),
        evil: -1,
        ..Default::default()
    };
    let (mut options, mut secret) = (SeedOptions::default(), vec![]);
    let seed = c.seed.as_deref().unwrap_or("").trim();
    if !copied(seed, &mut wish, &mut options, &mut secret) {
        let seed = given::trim_user_string(Str::new(seed), MAX_USER_SEED_TEXT_LENGTH as i32).0.as_deref().unwrap_or("").to_string();
        let option = option_from_seed_text(&seed);
        options.select(option);
        // A later line of the settings wins.
        for (i, o) in SEED_OPTIONS.iter().enumerate() {
            if c.seed_options.iter().rev().find(|(n, _)| Some(n.as_str()) == o.server_config).is_some_and(|(_, on)| *on) && !options.on(i) {
                options.toggle(o.key);
            }
        }
        wish.seed = if option.is_some() { String::new() } else { seed };
    }
    ordered(g, &wish, &options, &secret)
}

/// Makes the world and shows how far it is.
pub fn create(g: &Game, new: NewWorld, path: Result<PathBuf, &Path>) -> Result<PathBuf, String> {
    let c = &new.choices;
    println!("Creating world - Seed: {}, Width: {}, Height: {}, Evil: {}, Difficulty: {}", new.header.seed_text, c.width, c.height, c.evil, c.game_mode);
    let l = g.language.borrow();
    let l = l.as_ref();
    let passes = l.and_then(|l| l.legacy_values("gen")).unwrap_or_default();
    let message = |key: &str| match key.strip_prefix("LegacyWorldGen.").and_then(|n| passes.get(n.parse::<usize>().ok()?)) {
        Some(t) => t.clone(),
        None => l.and_then(|l| l.manager.get_text_value(key).ok()).unwrap_or_default(),
    };
    let watch = Arc::<trs_worldgen::progress::Watch>::default();
    std::thread::scope(|s| {
        let (w, without) = (watch.clone(), g.mods.loaded.no_passes());
        let made = s.spawn(move || make(&new, path, &without, w));
        let mut last = (String::new(), -1);
        while !made.is_finished() {
            let (key, part, all) = watch.now();
            // Not every tenth of a percent, as vanilla does.
            let now = (key, (part * 10.0) as i32);
            if now != last && !now.0.is_empty() {
                println!("{:.1}% - {} - {:.1}%", all * 100.0, message(&now.0).replace('%', &format!("{:.1}%", part * 100.0)), part * 100.0);
                last = now;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        match made.join() {
            Ok(Ok((path, _))) => {
                if !g.mods.loaded.mods.is_empty() {
                    trs_game::mods::saves::new_world(&path);
                }
                Ok(path)
            }
            Ok(Err(Failure::Broken(e))) => Err(e),
            Ok(Err(Failure::Stopped)) => Err("stopped".into()),
            Err(_) => Err("the generator broke down".into()),
        }
    })
}

/// A number out of a list, asked until there is one.
fn pick(g: &Game, input: &Input, rows: &[&str], question: &str) -> Option<i32> {
    loop {
        title(g);
        rows.iter().enumerate().for_each(|(i, r)| println!("{}\t{}", i + 1, text(g, r, &[])));
        println!();
        let n = input.ask(&text(g, question, &[]))?.trim().parse::<i32>();
        clear();
        if let Some(n) = n.ok().filter(|n| (1..=rows.len() as i32).contains(n)) {
            return Some(n);
        }
    }
}

/// `None`: the console has closed.
fn new_world(g: &Game, input: &Input) -> Option<()> {
    let size = pick(g, input, &["UI.WorldSizeSmall", "UI.WorldSizeMedium", "UI.WorldSizeLarge"], "CLI.ChooseSize")? - 1;
    let game_mode = pick(g, input, &["UI.Normal", "UI.Expert", "UI.Master", "UI.Creative"], "CLI.ChooseDifficulty")? - 1;
    let evil = pick(g, input, &["CLI.Random", "CLI.Corrupt", "CLI.Crimson"], "CLI.ChooseEvil")? - 2;
    title(g);
    let name = loop {
        let name = input.ask(&text(g, "CLI.EnterWorldName", &[]))?;
        if name.encode_utf16().count() >= 27 {
            println!("\n{}\n", text(g, "CLI.WorldNameLengthTooLong", &["26"]));
        } else if !name.is_empty() && name != " " {
            break name;
        }
    };
    clear();
    title(g);
    let mut wish = Wish { name, size, game_mode, evil, ..Default::default() };
    let (mut options, mut secret) = (SeedOptions::default(), vec![]);
    let seed = loop {
        let seed = input.ask(&text(g, "CLI.EnterSeed", &[]))?.trim().to_string();
        if try_parse_copied_seed(&seed).is_none() && seed.encode_utf16().count() > MAX_USER_SEED_TEXT_LENGTH {
            println!("\n{}\n", text(g, "CLI.SeedLengthTooLong", &[&MAX_USER_SEED_TEXT_LENGTH.to_string()]));
        } else if let Some((i, _)) = check_input_for_secret_seed(&seed) {
            if !secret.contains(&i) {
                secret.push(i);
            }
            println!("\n{}\n", text(g, "CLI.SecretSeedEnabled", &[]));
        } else {
            break seed;
        }
    };
    clear();
    if !copied(&seed, &mut wish, &mut options, &mut secret) {
        let option = option_from_seed_text(&seed);
        options.select(option);
        wish.seed = if option.is_some() { String::new() } else { seed };
        loop {
            title(g);
            for (i, o) in SEED_OPTIONS.iter().enumerate() {
                println!("{:<2}\t{}\t{}", i + 1, if options.on(i) { "[x]" } else { "[ ]" }, text(g, &format!("UI.{}_Title", o.key), &[]));
            }
            println!();
            let n = input.ask(&text(g, "CLI.EnterSeedToggleNumber", &[]))?;
            clear();
            if n.is_empty() {
                break;
            }
            if let Some(o) = n.trim().parse::<usize>().ok().and_then(|n| SEED_OPTIONS.get(n.checked_sub(1)?)) {
                options.toggle(o.key);
            }
        }
    }
    let folder = PathBuf::from(g.main.world_path.get().0.as_deref().unwrap_or("."));
    if let Err(e) = create(g, ordered(g, &wish, &options, &secret), Err(&folder)) {
        println!("{e}");
    }
    Some(())
}

/// What the console has chosen.
pub struct Chosen {
    pub world: String,
    pub players: Option<i32>,
    pub port: u16,
    pub password: String,
}

/// `None`: the console has closed.
pub fn choose(g: &Game, input: &Input) -> Option<Chosen> {
    loop {
        let mut worlds = files::worlds(g);
        let name = |w: &trs_worldgen::rt::Ref<trs_game::state::file_data::Object>| w.name.get().0.as_deref().unwrap_or("").to_string();
        worlds.sort_by_key(|w| name(w).to_lowercase());
        let good = |i: usize| worlds[i].world_file_data_load_status.get() == g.status_id.ok.get();
        title(g);
        for (i, w) in worlds.iter().enumerate() {
            let bad = if good(i) { String::new() } else { format!("(status {}) ", w.world_file_data_load_status.get()) };
            println!("{}\t\t{bad}{}", i + 1, name(w));
        }
        println!("{}\t\t{}", text(g, "CLI.NewWorld_Command", &[]), text(g, "CLI.NewWorld_Description", &[]));
        println!("{}\t{}\n", text(g, "CLI.DeleteWorld_Example", &[]), text(g, "CLI.DeleteWorld_Description", &[]));
        let line = input.ask(&text(g, "CLI.ChooseWorld", &[]))?;
        clear();
        let numbered = |n: &str| n.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|n| *n < worlds.len());
        if let Some(n) = parse_prefix(&line, &text(g, "CLI.DeleteWorld_Command", &[])) {
            let Some(i) = numbered(n) else { continue };
            title(g);
            println!("{}", text(g, "CLI.DeleteConfirmation", &[&name(&worlds[i])]));
            if yes(g, &input.ask(&format!("({}/{}): ", text(g, "CLI.ShortYes", &[]), text(g, "CLI.ShortNo", &[])))?) {
                if let Err(e) = files::erase_world(&worlds[i].path.get()) {
                    println!("{e}");
                }
            }
            continue;
        }
        if equals(g, &line, "CLI.NewWorld_Command") {
            new_world(g, input)?;
            continue;
        }
        let Some(i) = numbered(&line).filter(|i| good(*i)) else { continue };
        let players = loop {
            title(g);
            let n = input.ask(&text(g, "CLI.SetInitialMaxPlayers", &[]))?;
            clear();
            if let Ok(n) = if n.is_empty() { Ok(16) } else { n.trim().parse::<i32>() } {
                // A number out of the range changes nothing.
                break Some(n).filter(|n| (1..=255).contains(n));
            }
        };
        let port = loop {
            title(g);
            let n = input.ask(&text(g, "CLI.SetInitialPort", &[]))?;
            clear();
            if let Ok(n) = if n.is_empty() { Ok(7777) } else { n.trim().parse::<u16>() } {
                break n;
            }
        };
        // The answer changes nothing, as in vanilla on Linux: nobody opens a port in the router.
        loop {
            title(g);
            let a = input.ask(&text(g, "CLI.AutomaticPortForward", &[&text(g, "CLI.ShortYes", &[]), &text(g, "CLI.ShortNo", &[])]))?;
            clear();
            if a.is_empty() || yes(g, &a) || equals(g, &a, "CLI.ShortNo") || equals(g, &a, "CLI.No") {
                break;
            }
        }
        title(g);
        let password = input.ask(&text(g, "CLI.EnterServerPassword", &[]))?;
        clear();
        return Some(Chosen { world: worlds[i].path.get().0.as_deref().unwrap_or("").to_string(), players, port, password });
    }
}

fn yes(g: &Game, a: &str) -> bool {
    equals(g, a, "CLI.ShortYes") || equals(g, a, "CLI.Yes")
}
