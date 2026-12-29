//! Plan 82, 14e-1: what the Mods menu does with files.
//!
//! ```text
//! Saves/Players, Saves/Worlds          vanilla's: no mod is ever read for them
//!      /Mods                           the mods (`load`)
//!      /Mods/removed                   the ones that were deleted in the menu
//!      /Modded/Players, /Modded/Worlds, …     the same folder of saves again, for games with mods
//!      /Modded/played-with.txt         which mods were on when a character or a world of it was last played
//! ```
//!
//! A game is one with mods when its folder of saves is called `Modded`; so every program that opens a save knows it by the path alone.

use super::load::{self, Loaded};
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

pub const MODDED: &str = "Modded";

/// The folder of mods for this folder of saves; `None`: a game without mods.
pub fn mods_of(saves: &Path) -> Option<PathBuf> {
    (saves.file_name()? == MODDED).then(|| saves.parent().unwrap_or(Path::new("")).join("Mods"))
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Loaded, with what is in it.
    On(String),
    Off,
    /// It stays out, and why.
    Broken(String),
}

/// A mod in the folder, loaded or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub folder: PathBuf,
    /// Its folder's name while its own cannot be read; `known` is false then, and it cannot be switched off.
    pub name: String,
    pub known: bool,
    pub title: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub needs: Vec<String>,
    /// It has settings or keys to change.
    pub settings: bool,
    pub state: State,
}

/// Every mod in the folder, by name. Reads them all, as the game will, if something changed since the last time.
pub fn list(mods: &Path) -> Vec<Seen> {
    let mut all = load::kept(mods, false).seen.clone();
    all.sort_by(|a, b| (a.title.to_lowercase(), &a.folder).cmp(&(b.title.to_lowercase(), &b.folder)));
    all
}

/// Switches mods on or off (`disabled.txt`).
pub fn switch(mods: &Path, names: &[String], on: bool) -> Result<()> {
    let file = mods.join("disabled.txt");
    let now = std::fs::read_to_string(&file).unwrap_or_default();
    let mut off: Vec<&str> = now.lines().map(str::trim).filter(|l| !l.is_empty() && !names.iter().any(|n| n == l)).collect();
    if !on {
        off.extend(names.iter().map(String::as_str));
    }
    trs_saveguard::write(&file, off.iter().map(|l| format!("{l}\n")).collect::<String>())
}

/// A path that is not there yet: `NAME.EXT`, `NAME 2.EXT`, …
fn free(folder: &Path, name: &str, ext: &str) -> PathBuf {
    let of = |n: u32| folder.join(if n < 2 { format!("{name}{ext}") } else { format!("{name} {n}{ext}") });
    (1..).map(of).find(|p| !p.exists()).expect("numbers do not end")
}

/// Takes a mod out of the folder. It is moved, not erased.
pub fn remove(mods: &Path, folder: &Path) -> Result<PathBuf> {
    let name = folder.file_name().and_then(|n| n.to_str()).filter(|_| folder.parent() == Some(mods)).ok_or(Error::new(ErrorKind::InvalidInput, "no folder of a mod"))?;
    let to = mods.join("removed");
    trs_saveguard::create_dir_all(&to)?;
    let to = free(&to, name, "");
    trs_saveguard::rename(folder, &to)?;
    Ok(to)
}

/// The folders a game with mods needs.
pub fn prepare(saves: &Path) -> Result<PathBuf> {
    let modded = saves.join(MODDED);
    for f in [modded.join("Players"), modded.join("Worlds"), saves.join("Mods")] {
        trs_saveguard::create_dir_all(&f)?;
    }
    Ok(modded)
}

/// Copies a character (with his maps) or a world of vanilla to the saves with mods. Another one of that name there stays.
pub fn copy(file: &Path, saves: &Path) -> Result<PathBuf> {
    let modded = prepare(saves)?;
    let bad = || Error::new(ErrorKind::InvalidInput, format!("{}: no character and no world", file.display()));
    let name = file.file_stem().and_then(|n| n.to_str()).ok_or_else(bad)?;
    let (kind, ext) = match file.extension().and_then(|e| e.to_str()) {
        Some("plr") => ("Players", ".plr"),
        Some("wld") => ("Worlds", ".wld"),
        _ => return Err(bad()),
    };
    let to = free(&modded.join(kind), name, ext);
    let maps = file.with_extension("");
    if ext == ".plr" && maps.is_dir() {
        let beside = to.with_extension("");
        trs_saveguard::create_dir_all(&beside)?;
        for f in std::fs::read_dir(&maps)?.flatten().filter(|f| f.path().is_file()) {
            trs_saveguard::copy(&f.path(), &beside.join(f.file_name()))?;
        }
    }
    // The file itself last: with it the copy is there.
    trs_saveguard::copy(file, &to)?;
    Ok(to)
}

/// `NAME VERSION` of the mods that are loaded.
pub fn names(l: &Loaded) -> Vec<String> {
    l.mods.iter().map(|m| format!("{} {}", m.name, m.version)).collect()
}

/// A line for each: the file, then the mods, with tabs between.
fn record(modded: &Path) -> (PathBuf, BTreeMap<String, Vec<String>>) {
    let file = modded.join("played-with.txt");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let line = |l: &str| {
        let mut w = l.split('\t').map(String::from);
        Some((w.next().filter(|k| !k.is_empty())?, w.collect()))
    };
    (file, text.lines().filter_map(line).collect())
}
fn key(modded: &Path, save: &Path) -> String {
    save.strip_prefix(modded).unwrap_or(save).to_string_lossy().replace('\\', "/")
}
/// The mods a character or a world was last played with; `None`: never yet.
pub fn played_with(modded: &Path, save: &Path) -> Option<Vec<String>> {
    record(modded).1.remove(&key(modded, save))
}
pub fn plays(modded: &Path, saves: &[&Path], with: &[String]) -> Result<()> {
    let (file, mut t) = record(modded);
    // Those that are gone need no line.
    t.retain(|k, _| modded.join(k).exists());
    saves.iter().for_each(|s| drop(t.insert(key(modded, s), with.to_vec())));
    trs_saveguard::write(&file, t.iter().map(|(k, m)| [k].into_iter().chain(m).map(String::as_str).collect::<Vec<_>>().join("\t") + "\n").collect::<String>())
}

/// What differs for a save between then and now, in words; empty: nothing.
pub fn differs(then: &[String], now: &[String]) -> Vec<String> {
    let split = |s: &String| s.split_once(' ').map_or((s.clone(), String::new()), |(n, v)| (n.to_string(), v.to_string()));
    let (then, now): (Vec<_>, Vec<_>) = (then.iter().map(split).collect(), now.iter().map(split).collect());
    let mut all = vec![];
    for (n, v) in &then {
        match now.iter().find(|o| o.0 == *n) {
            None => all.push(format!("{n} {v} is not enabled now")),
            Some(o) if o.1 != *v => all.push(format!("{n} is {} now, it was {v}", o.1)),
            _ => {}
        }
    }
    all.extend(now.iter().filter(|o| !then.iter().any(|t| t.0 == o.0)).map(|(n, v)| format!("{n} {v} is new")));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(f: PathBuf, text: &str) {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }

    #[test]
    fn the_folder_decides() {
        assert_eq!(mods_of(Path::new("/s/Saves/Modded")), Some("/s/Saves/Mods".into()));
        assert_eq!((mods_of(Path::new("/s/Saves")), mods_of(Path::new(""))), (None, None));
    }

    #[test]
    fn switched_removed_copied_and_remembered() {
        let d = std::env::temp_dir().join(format!("trs-manage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mods = d.join("Mods");
        put(mods.join("a/mod.toml"), "name = \"first\"\nversion = \"2\"\ntitle = \"The First\"\nauthor = \"Me\"\ndescription = \"Nothing\"");
        put(mods.join("b/mod.toml"), "name = \"second\"\nneeds = [\"first\"]");
        put(mods.join("c/mod.toml"), "name = \"third\"");
        put(mods.join("c/items.toml"), "[[item]]\nname = \"x\"");
        put(mods.join("d/mod.toml"), "nothing");
        let states = || list(&mods).into_iter().map(|s| (s.name, s.known, s.state)).collect::<Vec<_>>();
        let s = states();
        assert!(matches!(&s[..], [(d, false, State::Broken(_)), (b, true, State::On(_)), (a, true, State::On(_)), (c, true, State::Broken(_))] if (d.as_str(), b.as_str(), a.as_str(), c.as_str()) == ("d", "second", "first", "third")), "{s:?}");
        let first = list(&mods).into_iter().find(|s| s.name == "first").unwrap();
        assert_eq!((first.title.as_str(), first.version.as_str(), first.author.as_str(), first.description.as_str()), ("The First", "2", "Me", "Nothing"));

        // Without the first the second stays out; one with a mistake that is off is only off.
        switch(&mods, &["first".into(), "third".into()], false).unwrap();
        let s = states();
        assert!(matches!(&s[1].2, State::Broken(why) if why.contains("needs first")), "{s:?}");
        assert_eq!((&s[2].2, &s[3].2), (&State::Off, &State::Off));
        switch(&mods, &["first".into()], true).unwrap();
        assert_eq!(std::fs::read_to_string(mods.join("disabled.txt")).unwrap(), "third\n");

        // Twice the same name: both are kept.
        remove(&mods, &mods.join("c")).unwrap();
        put(mods.join("c/mod.toml"), "name = \"third\"");
        assert!(remove(&mods, &mods.join("c")).unwrap().ends_with("removed/c 2"));
        assert!(mods.join("removed/c/items.toml").exists() && states().len() == 3);
        assert!(remove(&mods, &d).is_err());

        put(d.join("Players/Ann.plr"), "ann");
        put(d.join("Players/Ann/1.map"), "map");
        put(d.join("Worlds/W.wld"), "w");
        copy(&d.join("Players/Ann.plr"), &d).unwrap();
        let again = copy(&d.join("Players/Ann.plr"), &d).unwrap();
        let world = copy(&d.join("Worlds/W.wld"), &d).unwrap();
        let modded = d.join(MODDED);
        assert!(again == modded.join("Players/Ann 2.plr") && modded.join("Players/Ann 2/1.map").exists() && modded.join("Players/Ann.plr").exists());
        assert!(copy(&mods.join("disabled.txt"), &d).is_err() && d.join("Players/Ann.plr").exists());

        assert_eq!(played_with(&modded, &world), None);
        plays(&modded, &[&world, &again], &["first 2".into(), "old 1".into()]).unwrap();
        let then = played_with(&modded, &world).unwrap();
        assert_eq!(differs(&then, &["first 3".into(), "x 0".into()]), ["first is 3 now, it was 2", "old 1 is not enabled now", "x 0 is new"]);
        assert!(differs(&then, &then).is_empty());
        std::fs::remove_file(&again).unwrap();
        plays(&modded, &[&world], &[]).unwrap();
        assert_eq!((played_with(&modded, &again), played_with(&modded, &world)), (None, Some(vec![])));
        std::fs::remove_dir_all(d).unwrap();
    }
}
