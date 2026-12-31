//! Mods (plans/82-step-14-mod-loader.md). `load` reads their folder, `content` is what they change and add without code, `apply` does it, `saves` keeps
//! their things beside the saves. Their code: `hooks` is what it can do and what the translated code calls (where `tools/worldgen-translate/ModSource.cs`
//! says), `wasm` runs a mod's module, `reach` is what that reaches of the game, `baked` holds the mods that are built into the game.
//!
//! What mods registered does not change during play, so with none of them a hook is one question.

use crate::game::Game;

pub mod apply;
pub mod baked;
pub mod biomes;
mod blows;
mod uses;
pub mod check;
pub mod content;
#[cfg(feature = "wasm")]
pub mod facts;
pub mod fields;
pub mod gear;
pub mod hooks;
pub mod load;
pub mod manage;
pub mod npcs;
pub mod objects;
pub mod pylons;
pub mod reach;
pub mod saves;
pub mod settings;
pub mod share;
pub mod show;
pub mod tiles;
#[cfg(feature = "wasm")]
pub mod wasm;
pub mod wire;

#[derive(Default)]
pub struct Mods {
    /// What the mods' files say; there from the start of the game.
    pub loaded: std::sync::Arc<load::Loaded>,
    /// Items that found no place in the saves that were read.
    pub waiting: std::cell::RefCell<saves::Waiting>,
    /// What was seen while the changes were made, for the report.
    pub notes: std::cell::RefCell<Vec<String>>,
    pub hit: std::cell::Cell<hooks::Hit>,
    /// The last answer of `reach::act` that has more parts than fit into one.
    pub answer: std::cell::Cell<[f32; 6]>,
    /// Empty until the hooks are known, then never changed.
    hooks: std::cell::OnceCell<hooks::Table>,
    wearing: hooks::Wearing,
    /// The recipes that ask for Shimmer, or for certain worlds.
    asks: std::cell::RefCell<Vec<(trs_worldgen::rt::Ref<crate::state::recipe::Object>, bool, Vec<(content::Seed, bool)>)>>,
    /// The bag of vanilla that is being opened.
    opening: std::cell::Cell<i32>,
    /// Items of the mods' code that lie nowhere (`new Item()`), by their number.
    pub loose: std::cell::RefCell<Vec<trs_worldgen::rt::Ref<crate::state::item::Object>>>,
    /// Vanilla's lists mods have asked for (`reach::marked_so`).
    lists: std::cell::RefCell<std::collections::HashMap<String, trs_worldgen::rt::Arr<bool>>>,
    /// Who came into a world last, of those who play here.
    entered: std::cell::RefCell<hooks::Player>,
    npcs: npcs::Npcs,
    pub tiles: tiles::Tiles,
    pub pylons: pylons::State,
    pub gear: gear::State,
    objects: objects::Objects,
    pub around: biomes::Around,
    pub settings: settings::State,
    pub quality: crate::quality::State,
    pub shown: show::Shown,
    pub wire: wire::Known,
    /// What a command or a message says, while the mod is asked.
    heard: std::cell::RefCell<Vec<u8>>,
    /// What has happened in this world, by `mod:name`: bosses that are beaten and what code sets. Kept with the world (`saves`).
    pub marks: std::cell::RefCell<std::collections::BTreeMap<String, i32>>,
    /// Counts up when they change: the code of a mod keeps what it was told until then.
    pub marks_changed: std::cell::Cell<u32>,
    /// Mods whose code was switched off since the start.
    pub failed: std::cell::RefCell<Vec<String>>,
    /// Functions that were left out since the start: the mod, and what was said of it.
    pub lame: std::cell::RefCell<Vec<(String, String)>>,
    pub share: share::Share,
    /// Texts for the chat, said with the next tick.
    said: std::cell::RefCell<Vec<String>>,
}

/// Whether this is the number of a mod's item.
pub fn own_item(kind: i32) -> bool {
    kind >= terraria_rs::item::defaults_table::VANILLA_ITEM_COUNT as i32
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
    biomes::tick(g);
    wire::tick(g);
    if g.main.net_mode.get() != 1 {
        g.mods.each_world(|m| m.world_tick(g));
    }
}

/// `ItemID.Search.GetName` of an item: a mod's is called `mod:name`.
pub fn item_key(g: &Game, id: i32) -> trs_worldgen::rt::Str {
    match g.mods.loaded.item(id) {
        Some(i) => trs_worldgen::rt::Str::new(&i.key),
        None => crate::state::item_id::search_name(id),
    }
}

pub use apply::{by_shimmer, drops, may_make, projectile_numbers, recipes, shop};
pub use gear::{class_crit, class_damage, equip, equip_prefix, grab_range, grab_style, item_tick, pickup, mount_ability, mount_frame, mount_like, mount_number, mount_off, mount_on, mount_tick, rolls, player_dies, player_hurt, player_start, player_tick, prefix_count, prefix_part, projectile_crit, reset_player};
pub use crate::quality::{bank_items, goes_home, most_stack, quality, stacks_with, runs_out, vein_after, vein_before};
pub use uses::{blade, enter_bag, kept_out, leave_bag, may_strike, open_item, tile_explodes, tile_wire, use_style, use_time, uses_ammo, uses_up};
pub use blows::{item_modify_hit, modify_strike, player_blow, player_died, player_dodges, player_was_hurt};
pub use hooks::*;
pub use npcs::*;
pub use biomes::{banner_item, banner_kill, banner_kills, banner_near, banner_npc, npc_banner};
pub use settings::{talk_do, talk_has, talk_text, talks};
pub use wire::{send_break, send_container};
pub use objects::{enter_object, leave_object, point_at, tile_like};
pub use tiles::{
    enter_tile, enter_tile_at, enter_wall, frame_tile, hit_tile, leave_tile, may_place, placed, shift_click, leave_tile_at, leave_wall, pick_damage, tile_broken, tile_drop, tile_tick, use_tile, wall_drop,
};

/// After each tick, where somebody plays.
pub fn after(g: &Game) {
    show::tick(g);
    settings::tick(g);
    pylons::tick(g);
}

/// The classes have started: a mod's things stand in vanilla's lists where the ones they are like stand, and the mods' code listens from now on.
pub fn start(g: &Game) {
    apply::sets(g);
    npcs::attacks(g);
    settings::start(g);
    // Which words (prefixes) an item can have goes by lists of kinds.
    let s = &g.prefix_legacy_item_sets;
    let lists = [&s.swords_hammers_axes_picks, &s.spears_maces_chainsaws_drills_punch_cannon, &s.guns_bows, &s.magic, &s.summon, &s.boomerangs_chakrams, &s.items_that_can_have_legendary2, &g.item_id_sets.can_get_prefixes];
    for (id, i) in g.mods.loaded.items() {
        lists.iter().map(|l| l.get()).for_each(|l| l.at(id as usize).set(l.at(i.like as usize).get()));
    }
    // The game's letters are read at the first question about them, which takes about a second: not out of the time a mod's step has.
    if g.mods.loaded.mods.iter().any(|m| m.code.is_some()) {
        terraria_rs::item::modded::size_of_text("a");
    }
    let mut all = vec![];
    for m in &g.mods.loaded.mods {
        all.extend(baked::of(g, &m.name));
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
