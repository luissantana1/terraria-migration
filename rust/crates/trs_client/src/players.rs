//! The client's player draw layer (plan 69, 7e1). Behind `TRS_PLAYERS=1`.
//!
//! It holds vanilla's player layer registry (`trs_present::player_layers`: the full player list and the head list, in
//! vanilla's order, open to mods through [`PlayerLayer::registry_mut`]) and runs `render_all_layers` over the draw sets the
//! caller gives it each tick. The draw sets come from the snapshot, which 7e2 wires; until then the input is empty, so the
//! layer draws nothing and reports that. With the flag off nothing here runs (`from_env` returns `None`).

use trs_present::player_drawset::PlayerDrawSet;
use trs_present::player_layers::{render_all_layers, LayerList, PlayerLayerRegistry, RenderReport};

pub struct PlayerLayer {
    registry: PlayerLayerRegistry,
    /// The report of the last tick (one per player, the main list).
    pub last: Vec<RenderReport>,
}

impl PlayerLayer {
    /// The layer when `TRS_PLAYERS=1`, else `None`.
    pub fn from_env() -> Option<Self> {
        if std::env::var("TRS_PLAYERS").ok().as_deref() != Some("1") {
            return None;
        }
        let registry = PlayerLayerRegistry::vanilla();
        eprintln!(
            "[client] players on (TRS_PLAYERS=1): {} main layers, {} head layers, none drawn yet (the draw inputs are 7e2)",
            registry.list(LayerList::Main).len(),
            registry.list(LayerList::Head).len()
        );
        Some(PlayerLayer { registry, last: Vec::new() })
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
        let mut layer = PlayerLayer { registry: PlayerLayerRegistry::vanilla(), last: Vec::new() };
        layer.tick(&mut []);
        assert!(layer.last.is_empty());
    }
}
