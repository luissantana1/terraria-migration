//! Mods' hooks (plans/82-step-14-mod-loader.md). The translated code calls them where `tools/worldgen-translate/ModSource.cs` says. So far 14-0, the trial:
//! the AI of NPCs, filled only by the measurement (`trs_host --mod-trial`) and the tests.
//!
//! What mods registered does not change during play, so with none of them a hook is one question.

use crate::game::Game;
use crate::state::npc;
use trs_worldgen::rt::Ref;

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

/// Empty until the mods are loaded, then never changed.
#[derive(Default)]
pub struct Mods(std::cell::OnceCell<Table>);

impl Mods {
    pub fn freeze(&self, t: Table) {
        assert!(self.0.set(t).is_ok(), "the mods are loaded already");
    }
    #[inline]
    fn npc(&self, n: &Ref<npc::Object>) -> &[std::rc::Rc<dyn NpcHooks>] {
        self.0.get().and_then(|t| t.npcs.get(n.type_.get() as usize)).map_or(&[], |v| v)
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
