//! Plan 82, 14e: what a player can set of a mod (`settings.toml`), and the keys and the buttons in talks it has.
//!
//! ```text
//! settings.toml     [[setting]] name = "embers", title = "…", tooltip = "…", default = true
//!                               default = 5, min = 1, max = 10, step = 1            default = "warm", choices = ["cold", "warm"]
//!                               shared = true: with others the server's counts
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
use std::path::Path;
use toml::{Table, Value};
use trs_worldgen::rt::Str;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Switch,
    Number { min: f64, max: f64, step: f64 },
    Choice(Vec<String>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub key: String,
    pub title: String,
    pub tooltip: String,
    pub kind: Kind,
    /// 1 or 0 of a switch, the place in the list of a choice.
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
    /// The bits of the keys now, and those that have just gone down.
    down: Cell<u64>,
    fresh: Cell<u64>,
}

pub(super) fn read_setting(owner: &str, mut t: Table) -> Result<Setting, String> {
    let name = good_name(&mut t)?;
    let said = |e: String| format!("{name}: {e}");
    let title = text(&mut t, "title").map_err(said)?.unwrap_or_else(|| name.clone());
    let tooltip = text(&mut t, "tooltip").map_err(said)?.unwrap_or_default();
    let shared = maybe(&mut t, "shared").map_err(said)?.unwrap_or(false);
    let (kind, default) = match t.remove("default").ok_or(format!("{name}: no default"))? {
        Value::Boolean(b) => (Kind::Switch, b as i32 as f64),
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
    nothing_left(&t).map_err(said)?;
    Ok(Setting { key: format!("{owner}:{name}"), title, tooltip, kind, default, shared })
}
pub(super) fn read_key(owner: &str, mut t: Table) -> Result<Key, String> {
    let name = good_name(&mut t)?;
    let title = text(&mut t, "title")?.unwrap_or_else(|| name.clone());
    let default = needed(&mut t, "default").map_err(|e| format!("{name}: {e}"))?;
    nothing_left(&t).map_err(|e| format!("{name}: {e}"))?;
    Ok(Key { key: format!("{owner}:{name}"), title, default })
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

impl Setting {
    /// What is written in the file.
    pub fn written(&self, v: f64) -> String {
        match &self.kind {
            Kind::Switch => (v != 0.0).to_string(),
            Kind::Number { .. } => v.to_string(),
            Kind::Choice(all) => all.get(v as usize).cloned().unwrap_or_default(),
        }
    }
    /// `None`: it cannot be that.
    pub fn read(&self, s: &str) -> Option<f64> {
        match &self.kind {
            Kind::Switch => s.parse::<bool>().ok().map(|b| b as i32 as f64),
            Kind::Number { min, max, .. } => s.parse().ok().filter(|v| (*min..=*max).contains(v)),
            Kind::Choice(all) => all.iter().position(|c| c == s).map(|n| n as f64),
        }
    }
}

const FILE: &str = "settings.txt";

/// What is in the file, as it is written.
pub fn saved(mods: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(mods.join(FILE)).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
/// `None`: as the mod says it. What belongs to a mod that is off stays.
pub fn save(mods: &Path, key: &str, v: Option<String>) -> std::io::Result<()> {
    let mut all = saved(mods);
    match v {
        Some(v) => drop(all.insert(key.to_string(), v)),
        None => drop(all.remove(key)),
    }
    trs_saveguard::write(&mods.join(FILE), all.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect::<String>())
}
/// The value of each setting, with what was saved.
pub fn values(l: &Loaded, saved: &BTreeMap<String, String>) -> BTreeMap<String, f64> {
    l.settings().map(|s| (s.key.clone(), saved.get(&s.key).and_then(|v| s.read(v)).unwrap_or(s.default))).collect()
}
pub fn keys(l: &Loaded, saved: &BTreeMap<String, String>) -> Vec<(String, String)> {
    l.keys().map(|k| (k.key.clone(), saved.get(&k.key).cloned().unwrap_or_else(|| k.default.clone()))).collect()
}

fn of_file(g: &Game) -> BTreeMap<String, String> {
    let saves = g.save_path();
    super::manage::mods_of(Path::new(saves.0.as_deref().unwrap_or_default())).map(|m| saved(&m)).unwrap_or_default()
}
/// The keys as they are set.
pub fn now(g: &Game) -> Vec<(String, String)> {
    keys(&g.mods.loaded, &of_file(g))
}
/// The game starts.
pub fn start(g: &Game) {
    g.mods.settings.values.replace(values(&g.mods.loaded, &of_file(g)));
}
pub fn setting(g: &Game, key: &str) -> Result<f64, String> {
    g.mods.settings.values.borrow().get(key).copied().ok_or(format!("there is no setting {key}"))
}
/// What a server says to the one who joins, and he takes.
pub fn shared(g: &Game) -> Vec<u8> {
    let all = g.mods.settings.values.borrow();
    g.mods.loaded.settings().filter(|s| s.shared).map(|s| format!("{}\t{}\n", s.key, s.written(all[&s.key]))).collect::<String>().into_bytes()
}
pub fn take_shared(g: &Game, b: &[u8]) {
    let text = String::from_utf8_lossy(b);
    let theirs: BTreeMap<&str, &str> = text.lines().filter_map(|l| l.split_once('\t')).collect();
    let mut all = g.mods.settings.values.borrow_mut();
    for s in g.mods.loaded.settings().filter(|s| s.shared) {
        if let Some(v) = theirs.get(s.key.as_str()).and_then(|v| s.read(v)) {
            all.insert(s.key.clone(), v);
        }
    }
}

// ---- Keys

/// The window says which are down, by their place among `Loaded::keys`.
pub fn pressed(g: &Game, down: u64) {
    let s = &g.mods.settings;
    s.fresh.set(s.fresh.get() | down & !s.down.get());
    s.down.set(down);
}
/// After a tick: what was new is not any more.
pub fn tick(g: &Game) {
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
