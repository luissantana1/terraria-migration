//! Plan 82: mods whose code is built into the game: the same `Hooks` as those in WASM, without a wall in between. A baked mod still has its folder with
//! `mod.toml`; its code here counts only when that is loaded. None yet (14g).

use super::hooks::{Hooks, Of};
use std::rc::Rc;

/// What the mod of this name listens to.
pub fn of(_name: &str) -> Vec<(Of, Option<i32>, Rc<dyn Hooks>)> {
    vec![]
}
