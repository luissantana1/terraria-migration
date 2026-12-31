//! Plan 82, 14e: what a player can set of a mod (`settings.toml`), and the keys and the buttons in talks it has.
//!
//! ```text
//! settings.toml     [[setting]] name = "embers", title = "…", tooltip = "…", default = true
//!                               default = 5, min = 1, max = 10, step = 1            default = "warm", choices = ["cold", "warm"]
//!                               of = "tiles", default = ["Copper", "mod:ore"]       a list of items, tiles, npcs, projectiles or buffs
//!                               shared = true: with others the server's counts    group = "…": the words over it and the next of the group
//!                               titles = ["Cold", "Very warm"]: what the player reads for its choices
//!                   [[key]] name = "dash", title = "…", default = "G"
//! talks.toml        [[talk]] name = "story", npc = "Guide" (or "mod:npc"), text = "Tell me more", when = "hardmode"
//! Mods/settings.txt what is not as the mods say it: `mod:name`, a tab, and the value
//! ```

use super::content::{names, needed, when_of, When};
use super::hooks::{Of, Player};
use super::load::{good_name, maybe, nothing_left, part, text, Loaded, What};
use crate::game::Game;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use crate::state::{buff_id, item_id, npcid, projectile_id, tile_id};
use std::path::Path;
use std::sync::Mutex;
use toml::{Table, Value};
use terraria_rs::item::defaults_table::VANILLA_ITEM_COUNT;
use terraria_rs::item::modded::{VANILLA_BUFFS, VANILLA_NPCS, VANILLA_TILES};
use trs_worldgen::rt::Str;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Switch,
    Number { min: f64, max: f64, step: f64 },
    Choice(Vec<String>),
    /// The names of things; what is in it at first.
    List(What, Vec<String>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub key: String,
    pub title: String,
    pub tooltip: String,
    /// The words over this and the next ones of the same.
    pub group: String,
    /// What the player reads for the choices, or nothing.
    pub titles: Vec<String>,
    pub kind: Kind,
    /// 1 or 0 of a switch, the place in the list of a choice, 0 of a list.
    pub default: f64,
    pub shared: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub key: String,
    pub title: String,
    /// As vanilla's settings call it (`G`, `LeftShift`).
    pub default: String,
}
#[derive(Debug)]
pub struct Talk {
    pub key: String,
    npc: String,
    text: String,
    when: Option<When>,
}

/// What has been set and which keys are down, in a game.
#[derive(Default)]
pub struct State {
    values: RefCell<BTreeMap<String, f64>>,
    /// The settings that are lists: the names, and the numbers of those that are there.
    lists: RefCell<BTreeMap<String, (Vec<String>, Vec<i32>)>>,
    /// How many times something had been saved, and how the file was, when they were read.
    seen: Cell<(u64, Stamp)>,
    /// Ticks until the file is looked at.
    look: Cell<u32>,
    /// The bits of the keys now, and those that have just gone down.
    down: Cell<u64>,
    fresh: Cell<u64>,
}

pub(super) fn read_setting(owner: &str, mut t: Table) -> Result<Setting, String> {
    let name = good_name(&mut t)?;
    let said = |e: String| format!("{name}: {e}");
    let title = text(&mut t, "title").map_err(said)?.unwrap_or_else(|| name.clone());
    let tooltip = text(&mut t, "tooltip").map_err(said)?.unwrap_or_default();
    let group = text(&mut t, "group").map_err(said)?.unwrap_or_default();
    let titles = if t.contains_key("titles") { names(&mut t, "titles").map_err(said)? } else { vec![] };
    let shared = maybe(&mut t, "shared").map_err(said)?.unwrap_or(false);
    let (kind, default) = match t.remove("default").ok_or(format!("{name}: no default"))? {
        Value::Boolean(b) => (Kind::Switch, b as i32 as f64),
        Value::Array(all) => {
            let of = needed(&mut t, "of").map_err(said)?;
            let what = LISTS.iter().find(|l| l.0 == of).ok_or(format!("{name}: of: {of:?} is not items, tiles, npcs, projectiles or buffs"))?.1;
            let all = all.into_iter().map(|v| v.try_into::<String>().map_err(|_| format!("{name}: default is not a list of names"))).collect::<Result<_, _>>()?;
            (Kind::List(what, all), 0.0)
        }
        Value::String(s) => {
            let all = names(&mut t, "choices").map_err(said)?;
            let n = all.iter().position(|c| *c == s).ok_or(format!("{name}: {s:?} is none of its choices"))?;
            (Kind::Choice(all), n as f64)
        }
        v => {
            let n = part(&v).map_err(|e| format!("{name}: default {e}"))? as f64;
            let mut of = |key: &str, none: f64| t.remove(key).map_or(Ok(none), |v| part(&v).map(f64::from)).map_err(|e| format!("{name}: {key} {e}"));
            let (min, max, step) = (of("min", 0.0)?, of("max", 100.0)?, of("step", 1.0)?);
            if !(min < max && step > 0.0 && (min..=max).contains(&n)) {
                return Err(format!("{name}: the default is not between min and max, or step is not above 0"));
            }
            (Kind::Number { min, max, step }, n)
        }
    };
    if !titles.is_empty() && !matches!(&kind, Kind::Choice(all) if all.len() == titles.len()) {
        return Err(format!("{name}: titles are not as many as choices"));
    }
    nothing_left(&t).map_err(said)?;
    Ok(Setting { key: format!("{owner}:{name}"), title, tooltip, group, titles, kind, default, shared })
}
pub(super) fn read_key(owner: &str, mut t: Table) -> Result<Key, String> {
    let name = good_name(&mut t)?;
    let title = text(&mut t, "title")?.unwrap_or_else(|| name.clone());
    let default = needed(&mut t, "default").map_err(|e| format!("{name}: {e}"))?;
    nothing_left(&t).map_err(|e| format!("{name}: {e}"))?;
    Ok(Key { key: format!("{owner}:{name}"), title, default })
}
/// The port's own options, written as a mod's (`crate::quality`).
pub fn built_in(owner: &str, text: &str) -> Result<(Vec<Setting>, Vec<Key>), String> {
    let mut all: Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let mut rows = |name: &str| -> Result<Vec<Table>, String> { all.remove(name).map_or(Ok(vec![]), |v| v.try_into().map_err(|e: toml::de::Error| e.to_string())) };
    let (settings, keys) = (rows("setting")?, rows("key")?);
    Ok((settings.into_iter().map(|t| read_setting(owner, t)).collect::<Result<_, _>>()?, keys.into_iter().map(|t| read_key(owner, t)).collect::<Result<_, _>>()?))
}
pub(super) fn read_talk(owner: &str, mut t: Table) -> Result<Talk, String> {
    let name = good_name(&mut t)?;
    let said = |e: String| format!("{name}: {e}");
    let (npc, words) = (needed(&mut t, "npc").map_err(said)?, needed(&mut t, "text").map_err(said)?);
    let when = text(&mut t, "when").map_err(said)?.map(|w| when_of(&w)).transpose().map_err(said)?;
    nothing_left(&t).map_err(said)?;
    Ok(Talk { key: format!("{owner}:{name}"), npc, text: words, when })
}
pub(super) fn known(t: &Talk, id: &super::content::Reader) -> Result<(), String> {
    id.known(What::Npc, &t.npc).map(drop).map_err(|e| format!("talks.toml, {}: {e}", t.key))
}

/// What is in the lists at first is there.
pub(super) fn known_list(s: &Setting, id: &super::content::Reader) -> Result<(), String> {
    let Kind::List(what, all) = &s.kind else { return Ok(()) };
    all.iter().try_for_each(|n| id.known(*what, n).map(drop)).map_err(|e| format!("settings.toml, {}: {e}", s.key))
}

/// What a list can be of, as `settings.toml` calls it.
const LISTS: [(&str, What); 5] = [("items", What::Item), ("tiles", What::Tile), ("npcs", What::Npc), ("projectiles", What::Projectile), ("buffs", What::Buff)];

/// The things of a kind that mods have, by number and name, with their title.
fn of_mods(l: &Loaded, what: What) -> Vec<(i32, String, String)> {
    macro_rules! all { ($f:ident) => { l.$f().map(|(n, t)| (n, t.key.clone(), t.title.clone())).collect() }; }
    match what {
        What::Item => all!(items),
        What::Tile => all!(tiles),
        What::Npc => all!(npcs),
        What::Projectile => all!(projectiles),
        What::Buff => all!(buffs),
        _ => vec![],
    }
}
/// The numbers of vanilla's things of a kind.
fn of_vanilla(what: What) -> std::ops::Range<i32> {
    match what {
        What::Item => 1..VANILLA_ITEM_COUNT,
        What::Tile => 0..VANILLA_TILES,
        What::Npc => -65..VANILLA_NPCS,
        What::Projectile => 1..terraria_rs::projectile::PROJECTILE_TYPES as i32,
        What::Buff => 1..VANILLA_BUFFS,
        _ => 0..0,
    }
}
/// Vanilla's name of a number, as the mods' files have it; empty: there is none.
fn vanilla_name(what: What, n: i32) -> String {
    if !of_vanilla(what).contains(&n) || what == What::Npc && n == 0 {
        return String::new();
    }
    let name = match what {
        What::Item => item_id::search_name(n),
        What::Tile => tile_id::search_name(n),
        What::Npc => npcid::search_name(n),
        What::Projectile => projectile_id::search_name(n),
        _ => buff_id::search_name(n),
    };
    name.0.as_deref().unwrap_or_default().to_string()
}
/// `CopperOre`: Copper Ore.
pub fn spaced(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &k) in c.iter().enumerate() {
        // `2x3` is one word.
        let size = k.is_ascii_digit() && i > 1 && c[i - 2].is_ascii_digit();
        let after = |p: char| !size && (p.is_lowercase() || k.is_ascii_digit() && p.is_alphabetic()) || k.is_uppercase() && (p.is_ascii_digit() || c.get(i + 1).is_some_and(|n| n.is_lowercase()));
        if i > 0 && (k.is_uppercase() || k.is_ascii_digit()) && !c[i - 1].is_whitespace() && after(c[i - 1]) {
            out.push(' ');
        }
        out.push(if k == '_' { ' ' } else { k });
    }
    out
}
/// All a list can have: the name, and what the player reads.
pub fn things(l: &Loaded, what: What) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = of_vanilla(what).map(|n| vanilla_name(what, n)).filter(|n| !n.is_empty() && n != "None").map(|n| (n.clone(), spaced(&n))).collect();
    all.extend(of_mods(l, what).into_iter().map(|(_, k, t)| (k, t)));
    all
}
/// The numbers of those that are there: what a mod that is off has is not.
fn numbers(l: &Loaded, what: What, names: &[String]) -> Vec<i32> {
    let mods = if names.iter().any(|n| n.contains(':')) { of_mods(l, what) } else { vec![] };
    let id = |_: What, name: &str| mods.iter().find(|m| m.1 == name).map(|m| m.0);
    names.iter().filter_map(|n| super::content::Reader { id: &id }.known(what, n).ok()).collect()
}

impl Setting {
    /// What is written in the file.
    pub fn written(&self, v: f64) -> String {
        match &self.kind {
            Kind::Switch => (v != 0.0).to_string(),
            Kind::Number { .. } => v.to_string(),
            Kind::Choice(all) => all.get(v as usize).cloned().unwrap_or_default(),
            Kind::List(..) => String::new(),
        }
    }
    /// What the player reads for it.
    pub fn shown(&self, v: f64) -> String {
        self.titles.get(v as usize).cloned().unwrap_or_else(|| self.written(v))
    }
    /// `None`: it cannot be that.
    pub fn read(&self, s: &str) -> Option<f64> {
        match &self.kind {
            Kind::Switch => s.parse::<bool>().ok().map(|b| b as i32 as f64),
            Kind::Number { min, max, .. } => s.parse().ok().filter(|v| (*min..=*max).contains(v)),
            Kind::Choice(all) => all.iter().position(|c| c == s).map(|n| n as f64),
            Kind::List(..) => Some(0.0),
        }
    }
    /// What is in a list, with what was saved: the names with commas between.
    pub fn names(&self, saved: Option<&str>) -> Vec<String> {
        match (&self.kind, saved) {
            (Kind::List(..), Some(s)) => s.split(',').filter(|n| !n.is_empty()).map(String::from).collect(),
            (Kind::List(_, all), None) => all.clone(),
            _ => vec![],
        }
    }
}

const FILE: &str = "settings.txt";

/// What is in the file, as it is written.
pub fn saved(mods: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(mods.join(FILE)).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
/// When a file was written, and how long it is.
type Stamp = Option<(std::time::SystemTime, u64)>;
/// The window with the settings is a program of its own beside the one that plays: only the file tells of what was set there.
fn stamp(g: &Game) -> Stamp {
    let saves = g.save_path();
    let m = std::fs::metadata(folder(saves.0.as_deref().unwrap_or_default())?.join(FILE)).ok()?;
    Some((m.modified().ok()?, m.len()))
}
fn times() -> u64 {
    *SAVED.lock().unwrap_or_else(|e| e.into_inner())
}
/// How many times this program saved something: a game that runs reads it anew then. A mod's code writes from a thread of its own.
static SAVED: Mutex<u64> = Mutex::new(0);

/// `None`: as the mod says it. What belongs to a mod that is off stays.
pub fn save(mods: &Path, key: &str, v: Option<String>) -> std::io::Result<()> {
    let mut times = SAVED.lock().unwrap_or_else(|e| e.into_inner());
    *times += 1;
    let mut all = saved(mods);
    match v {
        Some(v) => drop(all.insert(key.to_string(), v)),
        None => drop(all.remove(key)),
    }
    trs_saveguard::create_dir_all(mods)?;
    trs_saveguard::write(&mods.join(FILE), all.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect::<String>())
}
/// The value of each setting, with what was saved.
pub fn values(l: &Loaded, saved: &BTreeMap<String, String>) -> BTreeMap<String, f64> {
    l.settings().map(|s| (s.key.clone(), saved.get(&s.key).and_then(|v| s.read(v)).unwrap_or(s.default))).collect()
}
pub fn keys(l: &Loaded, saved: &BTreeMap<String, String>) -> Vec<(String, String)> {
    l.keys().map(|k| (k.key.clone(), saved.get(&k.key).cloned().unwrap_or_else(|| k.default.clone()))).collect()
}

/// Where they are kept, of a game that has these saves: the same place with mods and without.
pub fn folder(saves: &str) -> Option<std::path::PathBuf> {
    let saves = Path::new(saves);
    (!saves.as_os_str().is_empty()).then(|| super::manage::mods_of(saves).unwrap_or_else(|| saves.join("Mods")))
}
fn of_file(g: &Game) -> BTreeMap<String, String> {
    let saves = g.save_path();
    folder(saves.0.as_deref().unwrap_or_default()).map(|m| saved(&m)).unwrap_or_default()
}
/// The keys as they are set.
pub fn now(g: &Game) -> Vec<(String, String)> {
    keys(&g.mods.loaded, &of_file(g))
}
/// The game starts.
pub fn start(g: &Game) {
    read(g, false);
}
/// `joined`: what the server's counts for stays as it said it.
fn read(g: &Game, joined: bool) {
    let (l, s) = (&g.mods.loaded, &g.mods.settings);
    s.seen.set((times(), stamp(g)));
    let file = of_file(g);
    let mut new = values(l, &file);
    for i in l.settings().filter(|i| !(joined && i.shared)) {
        if let Kind::List(what, _) = &i.kind {
            let names = i.names(file.get(&i.key).map(String::as_str));
            let there = numbers(l, *what, &names);
            s.lists.borrow_mut().insert(i.key.clone(), (names, there));
        }
    }
    for i in l.settings().filter(|i| joined && i.shared) {
        new.insert(i.key.clone(), s.values.borrow().get(&i.key).copied().unwrap_or(i.default));
    }
    s.values.replace(new);
    crate::quality::changed(g);
}
/// What a kind of tile is called in the lists.
pub fn tile_title(g: &Game, kind: i32) -> String {
    let of_a_mod = of_mods(&g.mods.loaded, What::Tile).into_iter().find(|m| m.0 == kind).map(|m| m.2);
    of_a_mod.unwrap_or_else(|| spaced(&vanilla_name(What::Tile, kind)))
}
/// The numbers in a setting that is a list.
pub fn list(g: &Game, key: &str) -> Result<Vec<i32>, String> {
    g.mods.settings.lists.borrow().get(key).map(|l| l.1.clone()).ok_or(format!("there is no setting {key} that is a list"))
}
/// The mod's code changes one: it is saved as if the player had done it. In someone else's game what the server's counts for is only changed there.
pub fn set_list(g: &Game, key: &str, all: &[i32]) -> Result<(), String> {
    let (l, s) = (&g.mods.loaded, &g.mods.settings);
    let i = l.settings().find(|i| i.key == key).ok_or(format!("there is no setting {key}"))?;
    let Kind::List(what, first) = &i.kind else { return Err(format!("{key} is no list")) };
    let mods = of_mods(l, *what);
    // Those of mods that are off now are not lost.
    let mut names: Vec<String> = s.lists.borrow().get(key).map(|o| o.0.clone()).unwrap_or_default().into_iter().filter(|n| numbers(l, *what, std::slice::from_ref(n)).is_empty()).collect();
    for n in all {
        let name = mods.iter().find(|m| m.0 == *n).map_or_else(|| vanilla_name(*what, *n), |m| m.1.clone());
        if name.is_empty() {
            return Err(format!("{key}: there is no number {n}"));
        }
        names.push(name);
    }
    if s.lists.borrow().get(key).is_some_and(|o| o.0 == names) {
        return Ok(());
    }
    s.lists.borrow_mut().insert(key.to_string(), (names.clone(), all.to_vec()));
    if i.shared && g.main.net_mode.get() == 1 {
        return Ok(());
    }
    let saves = g.save_path();
    if let Some(mods) = folder(saves.0.as_deref().unwrap_or_default()) {
        if let Err(e) = save(&mods, key, (names != *first).then(|| names.join(","))) {
            eprintln!("[MODS] the setting {key} was not saved: {e}");
        }
    }
    Ok(())
}
/// A mod's code has changed it: it counts at once, and is saved with `keep`.
pub fn change(g: &Game, key: &str, v: f64) -> Result<(), String> {
    let s = g.mods.loaded.settings().find(|s| s.key == key).ok_or(format!("there is no setting {key}"))?;
    let v = match &s.kind {
        Kind::List(..) => return Err(format!("{key} is a list")),
        Kind::Switch => (v != 0.0) as i32 as f64,
        Kind::Choice(all) => v.clamp(0.0, all.len() as f64 - 1.0).trunc(),
        Kind::Number { min, max, .. } => v.clamp(*min, *max),
    };
    g.mods.settings.values.borrow_mut().insert(key.to_string(), v);
    Ok(())
}
/// What the code of mod `of` has changed goes into the file.
pub fn keep(g: &Game, of: &str) {
    let saves = g.save_path();
    let Some(mods) = folder(saves.0.as_deref().unwrap_or_default()) else { return };
    let was = values(&g.mods.loaded, &saved(&mods));
    for s in g.mods.loaded.settings().filter(|s| s.key.split_once(':').is_some_and(|k| k.0 == of) && !matches!(s.kind, Kind::List(..)) && !(s.shared && g.main.net_mode.get() == 1)) {
        let Some(now) = g.mods.settings.values.borrow().get(&s.key).copied().filter(|v| was.get(&s.key) != Some(v)) else { continue };
        if let Err(e) = save(&mods, &s.key, (now != s.default).then(|| s.written(now))) {
            eprintln!("[MODS] the setting {} was not saved: {e}", s.key);
        }
    }
}
pub fn setting(g: &Game, key: &str) -> Result<f64, String> {
    g.mods.settings.values.borrow().get(key).copied().ok_or(format!("there is no setting {key}"))
}
/// What a server says to the one who joins, and he takes.
pub fn shared(g: &Game) -> Vec<u8> {
    let (all, lists) = (g.mods.settings.values.borrow(), g.mods.settings.lists.borrow());
    let of = |s: &Setting| lists.get(&s.key).map_or_else(|| s.written(all[&s.key]), |l| l.0.join(","));
    g.mods.loaded.settings().filter(|s| s.shared).map(|s| format!("{}\t{}\n", s.key, of(s))).collect::<String>().into_bytes()
}
pub fn take_shared(g: &Game, b: &[u8]) {
    let text = String::from_utf8_lossy(b);
    let theirs: BTreeMap<&str, &str> = text.lines().filter_map(|l| l.split_once('\t')).collect();
    let mut all = g.mods.settings.values.borrow_mut();
    for s in g.mods.loaded.settings().filter(|s| s.shared) {
        if let (Kind::List(what, _), Some(v)) = (&s.kind, theirs.get(s.key.as_str())) {
            let names = s.names(Some(v));
            let there = numbers(&g.mods.loaded, *what, &names);
            g.mods.settings.lists.borrow_mut().insert(s.key.clone(), (names, there));
        }
        if let Some(v) = theirs.get(s.key.as_str()).and_then(|v| s.read(v)) {
            all.insert(s.key.clone(), v);
        }
    }
    drop(all);
    crate::quality::changed(g);
}

// ---- Keys

/// What the player reads for a key's name (`OemTilde`).
pub fn key_title(name: &str) -> String {
    match name {
        "OemTilde" => "~",
        "OemMinus" => "-",
        "OemPlus" => "=",
        "OemOpenBrackets" => "[",
        "OemCloseBrackets" => "]",
        "OemPipe" => "\\",
        "OemSemicolon" => ";",
        "OemQuotes" => "'",
        "OemComma" => ",",
        "OemPeriod" => ".",
        "OemQuestion" => "/",
        "Mouse3" => "Middle Mouse",
        n if n.len() == 2 && n.starts_with('D') && n.as_bytes()[1].is_ascii_digit() => &n[1..],
        // F1 to F24 are names already.
        n if n.starts_with('F') && n[1..].parse::<u8>().is_ok() => n,
        n => return spaced(n),
    }
    .to_string()
}

/// The window says which are down, by their place among `Loaded::keys`.
pub fn pressed(g: &Game, down: u64) {
    let s = &g.mods.settings;
    s.fresh.set(s.fresh.get() | down & !s.down.get());
    s.down.set(down);
}
/// After a tick: what was new is not any more, and what the player has set meanwhile counts.
pub fn tick(g: &Game) {
    let s = &g.mods.settings;
    let (times_then, stamp_then) = s.seen.get();
    // The file four times a second.
    let look = s.look.get() == 0;
    s.look.set(if look { 14 } else { s.look.get() - 1 });
    if times_then != times() || look && stamp_then != stamp(g) {
        read(g, g.main.net_mode.get() == 1);
    }
    g.mods.settings.fresh.set(0);
}
/// 0: up, 1: down, 3: it has gone down since the last tick. Only of the one who plays here.
pub fn key(g: &Game, p: &Player, key: &str) -> Result<i32, String> {
    let n = g.mods.loaded.keys().position(|k| k.key == key).ok_or(format!("there is no key {key}"))?;
    if g.main.net_mode.get() == 2 || p.who_am_i.get() != g.main.my_player.get() {
        return Ok(0);
    }
    let (s, bit) = (&g.mods.settings, 1u64.checked_shl(n as u32).unwrap_or(0));
    // One that was only touched counts for its tick.
    let fresh = s.fresh.get() & bit != 0;
    Ok(if fresh { 3 } else { (s.down.get() & bit != 0) as i32 })
}

// ---- Buttons in talks

pub fn talks(g: &Game) -> i32 {
    g.mods.loaded.talks().count() as i32
}
fn with<R>(g: &Game, n: i32, f: impl FnOnce(&Talk) -> R) -> R {
    f(g.mods.loaded.talks().nth(n as usize).expect("as many as `talks` says"))
}
fn partner(g: &Game) -> Option<(Player, super::hooks::Npc)> {
    let p = g.main.player.get().at(g.main.my_player.get() as usize).get();
    let n = usize::try_from(p.talk_npc.get()).ok().filter(|n| *n < 200)?;
    Some((p, g.main.npc.get().at(n).get()))
}
pub fn talk_has(g: &Game, n: i32) -> bool {
    let Some((_, npc)) = partner(g) else { return false };
    with(g, n, |t| super::npcs::npc_number(g, &t.npc) == Some(super::npcs::npc_kind(g, &npc)) && t.when.as_ref().is_none_or(|w| super::apply::holds(g, w)))
}
pub fn talk_text(g: &Game, n: i32) -> Str {
    with(g, n, |t| Str::new(&t.text))
}
pub fn talk_do(g: &Game, n: i32) {
    let Some((p, npc)) = partner(g) else { return };
    let key = with(g, n, |t| t.key.clone());
    let (of, name) = key.split_once(':').unwrap_or_default();
    g.mods.npcs.talk.take();
    g.mods.who(Of::Player, 0).iter().filter(|h| h.name() == of).for_each(|h| h.talk(g, &p, &npc, name));
    if let Some(said) = g.mods.npcs.talk.take() {
        g.main.npc_chat_text.set(Str::new(&said));
    }
}

// ---- Commands: a line of the chat that begins with a word a mod knows (`command_NAME`).

fn command_of<'a>(g: &Game, line: &'a str) -> Option<(std::rc::Rc<dyn super::hooks::Hooks>, &'a str, &'a str)> {
    let (name, rest) = line.strip_prefix('/').map(|l| l.split_once(' ').unwrap_or((l, "")))?;
    g.mods.who(Of::Player, 0).iter().find(|h| h.commands().iter().any(|c| c == name)).map(|h| (h.clone(), name, rest.trim()))
}
pub fn commands(g: &Game) -> Vec<String> {
    g.mods.who(Of::Player, 0).iter().flat_map(|h| h.commands().to_vec()).collect()
}
pub fn is_command(g: &Game, line: &str) -> bool {
    command_of(g, line).is_some()
}
/// Where the world is: at the server, or alone.
pub fn command(g: &Game, who: i32, line: &str) {
    if let Some((h, name, rest)) = command_of(g, line) {
        h.command(g, &g.main.player.get().at(who as usize).get(), name, rest);
    }
}
