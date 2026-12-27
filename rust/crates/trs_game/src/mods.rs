//! Mods' hooks (plans/82-step-14-mod-loader.md). The translated code calls them where `tools/worldgen-translate/ModSource.cs` says. So far 14-0, the trial:
//! the AI of NPCs, filled only by the measurement (`trs_host --mod-trial`) and the tests.
//!
//! Since 14a `load` reads the mods' folder and `saves` keeps their items beside the saves.
//!
//! What mods registered does not change during play, so with none of them a hook is one question.

use crate::game::Game;
use crate::state::npc;
use trs_worldgen::rt::Ref;

pub mod load;
pub mod saves;
pub mod trial;
#[cfg(feature = "wasm")]
pub mod wasm;

/// What a mod does with an NPC.
pub trait NpcHooks {
    /// Whether vanilla's AI runs.
    fn pre_ai(&self, _: &Game, _: &Ref<npc::Object>) -> bool {
        true
    }
    fn post_ai(&self, _: &Game, _: &Ref<npc::Object>) {}
}

/// Who listens, by the NPC's kind.
#[derive(Default)]
pub struct Table {
    pub npcs: Vec<Vec<std::rc::Rc<dyn NpcHooks>>>,
}

#[derive(Default)]
pub struct Mods {
    /// What the mods' files say; there from the start of the game.
    pub loaded: std::sync::Arc<load::Loaded>,
    /// Items that found no place in the saves that were read.
    pub waiting: std::cell::RefCell<saves::Waiting>,
    /// Empty until the hooks are known, then never changed.
    hooks: std::cell::OnceCell<Table>,
}

impl Mods {
    pub fn freeze(&self, t: Table) {
        assert!(self.hooks.set(t).is_ok(), "the mods are loaded already");
    }
    #[inline]
    fn npc(&self, n: &Ref<npc::Object>) -> &[std::rc::Rc<dyn NpcHooks>] {
        self.hooks.get().and_then(|t| t.npcs.get(n.type_.get() as usize)).map_or(&[], |v| v)
    }
}

/// Every mod is asked, also after one has said no (as in tModLoader).
#[inline]
pub fn pre_ai(g: &Game, n: Ref<npc::Object>) -> bool {
    g.mods.npc(&n).iter().fold(true, |vanilla, m| m.pre_ai(g, &n) && vanilla)
}

#[inline]
pub fn post_ai(g: &Game, n: Ref<npc::Object>) {
    g.mods.npc(&n).iter().for_each(|m| m.post_ai(g, &n));
}

/// `ItemID.Search.GetName` of an item: a mod's is called `mod:name`.
pub fn item_key(g: &Game, id: i32) -> trs_worldgen::rt::Str {
    match g.mods.loaded.item(id) {
        Some(i) => trs_worldgen::rt::Str::new(&i.key),
        None => crate::state::item_id::search_name(id),
    }
}

/// What the window must know of the mods' items (kind 0x9A); nothing without them.
pub fn item_frame(g: &Game) -> Option<Vec<u8>> {
    use terraria_rs::item::modded::{frame, ModItem};
    let rows: Vec<ModItem> = g.mods.loaded.items().map(|(id, i)| {
        let it = crate::state::item::new(g);
        crate::given::item_set_defaults(g, &it, id, Default::default());
        let c = it.color.get();
        let image = i.image.as_ref().map_or(String::new(), |p| p.0.to_string_lossy().into_owned());
        ModItem { key: i.key.clone(), like: i.like, record: it.record(), color: [c.r(), c.g(), c.b(), c.a()], title: i.title.clone(), tooltip: i.tooltip.clone(), image }
    }).collect();
    (!rows.is_empty()).then(|| frame(&rows))
}

/// Which words (prefixes) an item can have goes by lists of kinds: a mod's item stands where the one it is like stands.
pub fn same_lists(g: &Game) {
    let s = &g.prefix_legacy_item_sets;
    let lists = [&s.swords_hammers_axes_picks, &s.spears_maces_chainsaws_drills_punch_cannon, &s.guns_bows, &s.magic, &s.summon, &s.boomerangs_chakrams, &s.items_that_can_have_legendary2, &g.item_id_sets.can_get_prefixes];
    for (id, i) in g.mods.loaded.items() {
        lists.iter().map(|l| l.get()).for_each(|l| l.at(id as usize).set(l.at(i.like as usize).get()));
    }
}
