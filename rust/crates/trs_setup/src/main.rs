//! What a player starts (plan 78): the first time it asks for their copy of Terraria and prepares the data folder, then it starts the client.
//!
//! `terraria-rs [--setup] [--translate] [--from FOLDER] [--to FOLDER]`
//! - `--setup`: asks again and copies again (after an update of Terraria, or for another copy). Characters and worlds stay.
//! - `--translate`: first the page that turns mods of tModLoader into mods of the port ([`translate`]); the Mods menu of the game opens it too.
//! - `--from FOLDER`: prepares from that folder without a window, then starts.
//!
//! - `--to FOLDER`: where the port's own folder goes (with `--from`).
//!
//! Everything lies in one folder: `Terraria-port-data` beside the AppImage or `terraria-rs.exe`, or where the player chose ([`place`]), or `$TRS_DATA`: `Content`, `lang`, `menu.wld`,
//! `Saves` (characters, worlds, settings) and `last-run.log`. Vanilla's own saves are not touched.
// Windows: no console window beside the game.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod place;
mod prepare;
mod screen;
mod tmods;
mod translate;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use trs_platform::simple::error_box;

const NAME: &str = "Terraria port";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            error_box(NAME, &e);
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let (mut again, mut translating, mut from, mut to) = (false, false, None, None);
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--setup") => again = true,
            Some("--translate") => translating = true,
            Some("--from") => from = Some(PathBuf::from(args.next().ok_or("--from needs a folder")?)),
            Some("--to") => to = Some(PathBuf::from(args.next().ok_or("--to needs a folder")?)),
            _ => return Err(format!("unknown argument {a:?}\nusage: terraria-rs [--setup] [--translate] [--from FOLDER] [--to FOLDER]")),
        }
    }
    let programs = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).ok_or("The game does not find its own folder.")?;
    // In the AppImage, in the Windows folder; a build from the source tree takes the tables that `tools/gen-lang-data.sh` made.
    let places = place::Places { program: place::program_folder(&programs), user: trs_assets::root::data_dir() };
    // `TRS_DATA` is an order: nothing else is looked at or written down.
    let fixed = std::env::var_os("TRS_DATA").filter(|p| !p.is_empty()).map(PathBuf::from);
    let mut place = match (&to, &fixed) {
        (Some(t), _) => place::Place { data: place::within(t), old: None },
        (None, Some(f)) => place::Place { data: f.clone(), old: None },
        (None, None) => places.find(),
    };
    place.data = std::path::absolute(&place.data).map_err(|e| format!("{}: {e}", place.data.display()))?;
    let ids = [programs.join("../share/terraria-rs"), programs.join("data"), place.data.join("lang/en-US")].into_iter().find(|p| p.join("netids.tsv").is_file());
    let ids = || ids.clone().ok_or("The package is not complete: netids.tsv is missing.");
    if let Some(folder) = from {
        place::check(&place.data)?;
        let mut last = String::new();
        prepare::prepare(&prepare::look(&folder)?, &place.data, &ids()?, &mut |what, _| {
            if what != last {
                eprintln!("{what}");
                last = what.into();
            }
        })?;
        if let Some(old) = &place.old {
            place::bring_saves(old, &place.data)?;
        }
    } else if again || place.old.is_some() || !prepare::ready(&place.data) {
        match screen::run(&place, fixed.is_none(), &ids()?)? {
            Some(data) => place.data = data,
            None => return Ok(()),
        }
    }
    if fixed.is_none() {
        places.remember(&place.data)?;
    }
    loop {
        if translating && !translate::run(&place.data, &programs, &places.program)? {
            return Ok(());
        }
        translating = play(&place.data, &programs)?;
        if !translating {
            return Ok(());
        }
    }
}

/// The host's command splits at spaces outside of double quotes (`trs_client::host_link::cmd_words`).
fn host_command(host: &Path, world: &Path, saves: &Path) -> Result<String, String> {
    let quoted = |p: &Path| p.to_str().filter(|p| !p.contains('"')).map(|p| format!("\"{p}\"")).ok_or(format!("The game cannot use this folder, because of a letter in its name: {}", p.display()));
    Ok(format!("{} -world {} -savedirectory {}", quoted(host)?, quoted(world)?, quoted(saves)?))
}

/// How the client ends when the player wants to translate mods (`trs_client::menu_client::TRANSLATE_EXIT`).
const TRANSLATE_EXIT: i32 = 77;

/// Whether the page that translates mods is wanted next.
fn play(data: &Path, programs: &Path) -> Result<bool, String> {
    let saves = prepare::saves(data);
    // Free now, so that a second game beside this one gets another.
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(|e| format!("no local port: {e}"))?.port();
    let log = data.join("last-run.log");
    let file = std::fs::File::create(&log).map_err(|e| format!("{}: {e}", log.display()))?;
    let second = file.try_clone().map_err(|e| format!("{}: {e}", log.display()))?;
    let end = Command::new(programs.join("trs_client"))
        .current_dir(data)
        .env("TRS_DATA", data)
        .env("TRS_SAVE_DIR", &saves)
        .env("TRS_CONFIG", saves.join("config.json"))
        .env("TRS_HOST_CMD", host_command(&programs.join("trs_host"), &prepare::menu_world(data), &saves)?)
        .env("TRS_HOST_PORT", port.to_string())
        .envs([("TRS_MENU", "1"), ("TRS_INPUT", "1"), ("TRS_AUDIO", "1"), ("TRS_WINDOW_MODE", "config"), ("TRS_LAUNCHER", "1")])
        .env_remove("TRS_CONTENT")
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(second))
        .status()
        .map_err(|e| format!("The game did not start: {e}"))?;
    // 1: it ended well but with a complaint in the log.
    match end.code() {
        Some(0 | 1) => return Ok(false),
        Some(TRANSLATE_EXIT) => return Ok(true),
        _ => {}
    }
    let text = std::fs::read(&log).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    Err(format!("The game ended unexpectedly ({end}).\n\n{}\n\nAll of it: {}", lines[lines.len().saturating_sub(6)..].join("\n"), log.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_with_spaces_are_quoted() {
        let c = host_command(Path::new("/a b/trs_host"), Path::new("/d/menu.wld"), Path::new("/d/Saves")).unwrap();
        assert_eq!(c, "\"/a b/trs_host\" -world \"/d/menu.wld\" -savedirectory \"/d/Saves\"");
        assert!(host_command(Path::new("/a\"b"), Path::new("/d"), Path::new("/d")).is_err());
    }
}
