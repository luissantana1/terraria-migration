//! Mods (plans/82-step-14-mod-loader.md). `load` reads their folder, `content` is what they change and add without code, `apply` does it, `saves` keeps
//! their things beside the saves. Their code: `hooks` is what it can do and what the translated code calls (where `tools/worldgen-translate/ModSource.cs`
//! says), `wasm` runs a mod's module, `reach` is what that reaches of the game, `baked` holds the mods that are built into the game.
//!
//! What mods registered does not change during play, so with none of them a hook is one question.

use crate::game::Game;

pub mod apply;
pub mod baked;
pub mod content;
pub mod gear;
pub mod hooks;
pub mod load;
pub mod manage;
pub mod npcs;
pub mod reach;
pub mod saves;
pub mod tiles;
#[cfg(feature = "wasm")]
pub mod wasm;

#[derive(Default)]
pub struct Mods {
    /// What the mods' files say; there from the start of the game.
    pub loaded: std::sync::Arc<load::Loaded>,
    /// Items that found no place in the saves that were read.
    pub waiting: std::cell::RefCell<saves::Waiting>,
    /// What was seen while the changes were made, for the report.
    pub notes: std::cell::RefCell<Vec<String>>,
    /// Empty until the hooks are known, then never changed.
    hooks: std::cell::OnceCell<hooks::Table>,
    wearing: hooks::Wearing,
    npcs: npcs::Npcs,
    pub tiles: tiles::Tiles,
    pub gear: gear::State,
    /// What has happened in this world, by `mod:name`: bosses that are beaten and what code sets. Kept with the world (`saves`).
    pub marks: std::cell::RefCell<std::collections::BTreeMap<String, i32>>,
    /// Texts for the chat, said with the next tick.
    said: std::cell::RefCell<Vec<String>>,
}

impl Mods {
    pub fn freeze(&self, t: hooks::Table) {
        assert!(self.hooks.set(t).is_ok(), "the mods are loaded already");
    }
}

/// Says something on the console and, with the next tick, in the chat.
pub fn tell(g: &Game, text: String) {
    println!("[MODS] {text}");
    g.mods.said.borrow_mut().push(text);
}

/// Before each tick.
pub fn tick(g: &Game) {
    let said = std::mem::take(&mut *g.mods.said.borrow_mut());
    said.iter().for_each(|t| crate::sync::new_text_in(g, trs_worldgen::rt::Str::new(t), trs_worldgen::vals::Color::new_i32_i32_i32(255, 240, 20)));
    g.mods.each_world(|m| m.world_tick(g));
}

/// `ItemID.Search.GetName` of an item: a mod's is called `mod:name`.
pub fn item_key(g: &Game, id: i32) -> trs_worldgen::rt::Str {
    match g.mods.loaded.item(id) {
        Some(i) => trs_worldgen::rt::Str::new(&i.key),
        None => crate::state::item_id::search_name(id),
    }
}

pub use apply::{drops, projectile_numbers, recipes, shop};
pub use gear::{class_crit, class_damage, equip, equip_prefix, mount_like, mount_number, player_dies, player_hurt, player_tick, prefix_count, prefix_part, projectile_crit, reset_player};
pub use hooks::*;
pub use npcs::*;
pub use tiles::{
    enter_tile, enter_tile_at, enter_wall, frame_tile, leave_tile, leave_tile_at, leave_wall, pick_damage, tile_broken, tile_drop, tile_tick, use_tile, wall_drop,
};

/// The classes have started: a mod's things stand in vanilla's lists where the ones they are like stand, and the mods' code listens from now on.
pub fn start(g: &Game) {
    apply::sets(g);
    // Which words (prefixes) an item can have goes by lists of kinds.
    let s = &g.prefix_legacy_item_sets;
    let lists = [&s.swords_hammers_axes_picks, &s.spears_maces_chainsaws_drills_punch_cannon, &s.guns_bows, &s.magic, &s.summon, &s.boomerangs_chakrams, &s.items_that_can_have_legendary2, &g.item_id_sets.can_get_prefixes];
    for (id, i) in g.mods.loaded.items() {
        lists.iter().map(|l| l.get()).for_each(|l| l.at(id as usize).set(l.at(i.like as usize).get()));
    }
    let mut all = vec![];
    for m in &g.mods.loaded.mods {
        all.extend(baked::of(&m.name));
        #[cfg(feature = "wasm")]
        if let Some((code, exports)) = &m.code {
            match code.start(&m.name, exports) {
                Ok(h) => all.extend(h),
                Err(e) => g.mods.notes.borrow_mut().push(format!("{}: its code does not start: {e}", m.name)),
            }
        }
    }
    if !all.is_empty() {
        g.mods.freeze(hooks::Table::new(g, all));
    }
}
