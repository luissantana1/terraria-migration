//! The client's player draw layer (plan 69, 7e1, 7e2). Behind `TRS_PLAYERS=1`.
//!
//! It holds vanilla's player layer registry (`trs_present::player_layers`: the full player list and the head list, in
//! vanilla's order, open to mods through [`PlayerLayer::registry_mut`]) and runs `render_all_layers` over the draw sets the
//! caller gives it each tick. Since 7e2 the draw sets come from the held snapshot dump (`TRS_SNAPSHOT_DUMP`): each
//! player's entity row and side-table row (`PlayerSnap`, version 13) become a [`PlayerDrawInput`] (`input_from_snapshot`),
//! which `boring_setup_front` turns into the [`PlayerDrawSet`] the layers read (`draw_sets_from_snapshot`). The layers
//! draw nothing yet (7e3-7e7). With the flag off nothing here runs (`from_env` returns `None`).
//!
//! The mapping from the rows is `trs_present::player_feed` (checked by `player_drawset_check` on the 303 drawn states). The
//! stand-ins are listed there and in plan 69, "7e2 status": the draw position and the shadow are the caller's arguments
//! (`main.rs` passes the zero position until the camera transform is wired); no colour is computed (the light step).

use terraria_rs::sim::snapshot::Snapshot;
use trs_present::player_feed::{draw_sets_from_snapshot, DrawArgs};
use trs_present::player_drawset::PlayerDrawSet;
use trs_present::player_layers::{render_all_layers, LayerList, PlayerLayerRegistry, RenderReport};

pub struct PlayerLayer {
    registry: PlayerLayerRegistry,
    /// The report of the last tick (one per player, the main list).
    pub last: Vec<RenderReport>,
    /// Players of the last snapshot whose front section reports `Unported` (no draw set for them).
    pub unported: usize,
}

impl PlayerLayer {
    /// The layer when `TRS_PLAYERS=1`, else `None`.
    pub fn from_env() -> Option<Self> {
        if std::env::var("TRS_PLAYERS").ok().as_deref() != Some("1") {
            return None;
        }
        let registry = PlayerLayerRegistry::vanilla();
        eprintln!(
            "[client] players on (TRS_PLAYERS=1): {} main layers, {} head layers; draw sets from TRS_SNAPSHOT_DUMP (7e2); the layers draw nothing yet (7e3-7e7)",
            registry.list(LayerList::Main).len(),
            registry.list(LayerList::Head).len()
        );
        Some(PlayerLayer { registry, last: Vec::new(), unported: 0 })
    }

    /// The registry, for a mod to insert its layers (`insert_before` / `insert_after`).
    pub fn registry_mut(&mut self) -> &mut PlayerLayerRegistry {
        &mut self.registry
    }

    pub fn registry(&self) -> &PlayerLayerRegistry {
        &self.registry
    }

    /// One client tick: runs the main list for each player's draw set, in the given order.
    pub fn tick(&mut self, players: &mut [PlayerDrawSet]) {
        self.last.clear();
        for d in players.iter_mut() {
            self.last.push(render_all_layers(&self.registry, LayerList::Main, d));
        }
    }

    /// One client tick from a snapshot: the draw sets of its players (`draw_sets_from_snapshot`), then `tick`.
    pub fn tick_snapshot(&mut self, snap: &Snapshot, args: DrawArgs) {
        let (mut sets, unported) = draw_sets_from_snapshot(snap, args);
        self.unported = unported;
        self.tick(&mut sets);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_without_the_flag() {
        // The test binary does not set TRS_PLAYERS: the layer is absent and nothing is read.
        if std::env::var("TRS_PLAYERS").is_err() {
            assert!(PlayerLayer::from_env().is_none());
        }
    }

    #[test]
    fn tick_with_no_players_draws_nothing() {
        let mut layer = PlayerLayer { registry: PlayerLayerRegistry::vanilla(), last: Vec::new(), unported: 0 };
        layer.tick(&mut []);
        assert!(layer.last.is_empty());
    }
}
