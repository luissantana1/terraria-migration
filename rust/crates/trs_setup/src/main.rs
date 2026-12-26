//! What a player starts (plan 78): the first time it asks for their copy of Terraria and prepares the data folder, then it starts the client.
//!
//! `terraria-rs [--setup] [--from FOLDER]`
//! - `--setup`: asks again and copies again (after an update of Terraria, or for another copy). Characters and worlds stay.
//! - `--from FOLDER`: prepares from that folder without a window, then starts.
//!
//! Everything lies in one folder (`trs_assets::root::data_dir`: `~/.local/share/terraria-rs`, on Windows `%APPDATA%\terraria-rs`, or `$TRS_DATA`): `Content`, `lang`, `menu.wld`,
//! `Saves` (characters, worlds, settings) and `last-run.log`. Vanilla's own saves are not touched.
// Windows: no console window beside the game.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod prepare;
mod screen;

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
    let (mut again, mut from) = (false, None);
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--setup") => again = true,
            Some("--from") => from = Some(PathBuf::from(args.next().ok_or("--from needs a folder")?)),
            _ => return Err(format!("unknown argument {a:?}\nusage: terraria-rs [--setup] [--from FOLDER]")),
        }
    }
    let data = trs_assets::root::data_dir().ok_or("There is no home folder to keep the game's data in (HOME is not set).")?;
    let data = std::path::absolute(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    let programs = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).ok_or("The game does not find its own folder.")?;
    // In the AppImage, in the Windows folder; a build from the source tree takes the tables that `tools/gen-lang-data.sh` made.
    let ids = [programs.join("../share/terraria-rs"), programs.join("data"), data.join("lang/en-US")].into_iter().find(|p| p.join("netids.tsv").is_file());
    let ids = || ids.clone().ok_or("The package is not complete: netids.tsv is missing.");
    if let Some(folder) = from {
        let mut last = String::new();
        prepare::prepare(&prepare::look(&folder)?, &data, &ids()?, &mut |what, _| {
            if what != last {
                eprintln!("{what}");
                last = what.into();
            }
        })?;
    } else if (again || !prepare::ready(&data)) && !screen::run(&data, &ids()?)? {
        return Ok(());
    }
    play(&data, &programs)
}

/// The host's command splits at spaces outside of double quotes (`trs_client::host_link::cmd_words`).
fn host_command(host: &Path, world: &Path, saves: &Path) -> Result<String, String> {
    let quoted = |p: &Path| p.to_str().filter(|p| !p.contains('"')).map(|p| format!("\"{p}\"")).ok_or(format!("The game cannot use this folder, because of a letter in its name: {}", p.display()));
    Ok(format!("{} -world {} -savedirectory {}", quoted(host)?, quoted(world)?, quoted(saves)?))
}

fn play(data: &Path, programs: &Path) -> Result<(), String> {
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
        .envs([("TRS_MENU", "1"), ("TRS_INPUT", "1"), ("TRS_AUDIO", "1"), ("TRS_WINDOW_MODE", "config")])
        .env_remove("TRS_CONTENT")
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(second))
        .status()
        .map_err(|e| format!("The game did not start: {e}"))?;
    // 1: it ended well but with a complaint in the log.
    if matches!(end.code(), Some(0 | 1)) {
        return Ok(());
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
