//! Plan 82: mods whose code is built into the game: the same `Hooks` as those in WASM, without a wall in between. A baked mod still has its folder with
//! `mod.toml` and its files; its code here counts only when that is loaded. What a program bakes in it says with `add` before its first game starts.

use super::hooks::{Hooks, Of};
use crate::game::Game;
use std::rc::Rc;
use std::sync::Mutex;

/// What a mod listens to: of what, of which kind (`None`: all), and who.
pub type Listens = Vec<(Of, Option<i32>, Rc<dyn Hooks>)>;
pub type Make = fn(&Game) -> Listens;

static ALL: Mutex<Vec<(String, Make)>> = Mutex::new(vec![]);

pub fn add(name: &str, make: Make) {
    ALL.lock().unwrap_or_else(|e| e.into_inner()).push((name.to_string(), make));
}
/// What the mod of this name listens to.
pub(super) fn of(g: &Game, name: &str) -> Listens {
    let all: Vec<Make> = ALL.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|a| a.0 == name).map(|a| a.1).collect();
    all.iter().flat_map(|m| m(g)).collect()
}
