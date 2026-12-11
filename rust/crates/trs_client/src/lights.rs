//! The sim's light list on the client (plan 69, 7g6 s4; `TRS_ENTITY_LIGHTS=1` with `TRS_SNAPSHOT_DUMP`).
//!
//! The snapshot (version 36) carries every `Lighting.AddLight` call of the tick the sim recorded. The client adds that list
//! to the light engine once per simulation update, and tells the engine the update count (`Main.GameUpdateCount`, the
//! snapshot's tick), so the engine applies the list of the last update on every blur until the next update, as vanilla's
//! `LightingEngine.ApplyPerFrameLights` does: at a frame rate above 60 a blur with no new update still shows the lights.
//! No clock of the client's own: the count is the snapshot's.

use terraria_rs::sim::snapshot::Snapshot;
use trs_world::light::Engine;

pub struct EntityLights {
    last_tick: Option<u32>,
    /// Lights added to the engine so far (for the exit report and tests).
    pub added: u64,
}

impl EntityLights {
    pub fn from_env() -> Option<Self> {
        (std::env::var("TRS_ENTITY_LIGHTS").as_deref() == Ok("1")).then_some(EntityLights { last_tick: None, added: 0 })
    }

    /// One frame: when the snapshot is a new update, add its light list; then set the engine's update count.
    pub fn advance(&mut self, snap: &Snapshot, engine: &mut Engine) {
        let tick = snap.world.tick;
        if self.last_tick != Some(tick) {
            for l in &snap.lights {
                engine.add_light(l.x, l.y, [l.r, l.g, l.b]);
                self.added += 1;
            }
            self.last_tick = Some(tick);
        }
        engine.game_update_count = Some(tick);
    }
}

/// `DontStarveDarknessDamageDealer.IsPlayerSafe` on the client's presented light map (plan 69, 7g6 s6): `Lighting.GetColor`
/// at the tile of the player's centre, as a vector of the colour's bytes over 255, has a length of at least 0.1. The result
/// is what the client sends as the input bits `IN_DARK_KNOWN` and `IN_DARK_SAFE` (see [`dark_input_bits`]).
pub fn is_player_safe(view: &trs_world::light::LightView, center_x: f32, center_y: f32) -> bool {
    let c = view.color((center_x as i32) / 16, (center_y as i32) / 16);
    let (r, g, b) = (f32::from(c[0]) / 255.0, f32::from(c[1]) / 255.0, f32::from(c[2]) / 255.0);
    (r * r + g * g + b * b).sqrt() >= 0.1
}

/// The control bits that carry the reading to the sim.
pub fn dark_input_bits(safe: bool) -> u32 {
    use terraria_rs::sim::input::{IN_DARK_KNOWN, IN_DARK_SAFE};
    IN_DARK_KNOWN | if safe { IN_DARK_SAFE } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::snapshot::{LightRow, WorldSnap};

    fn snap(tick: u32, lights: Vec<LightRow>) -> Snapshot {
        Snapshot { world: WorldSnap { tick, ..WorldSnap::default() }, lights, ..Snapshot::default() }
    }

    #[test]
    fn the_darkness_reading_follows_the_light_at_the_players_centre() {
        use trs_world::light::{LightView, Rect};
        let area = Rect { x: 0, y: 0, w: 2, h: 1 };
        // Column-major: cell (0, 0) dark, cell (1, 0) lit (0.2 of the light, x1.2 x255 = 61 per channel: length 0.41).
        let view = LightView { area, colors: vec![[0.0; 3], [0.2, 0.2, 0.2]] };
        assert!(!is_player_safe(&view, 8.0, 8.0));
        assert!(is_player_safe(&view, 24.0, 8.0));
        // The edge: 0.1 / sqrt(3) of the byte range on each channel is 14.7 bytes; 14 bytes is below, 15 above.
        let dim = LightView { area, colors: vec![[14.0 / 306.0 + 0.0005; 3], [15.0 / 306.0 + 0.0005; 3]] };
        assert!(!is_player_safe(&dim, 8.0, 8.0));
        assert!(is_player_safe(&dim, 24.0, 8.0));
        let known = dark_input_bits(false);
        assert_eq!(known & terraria_rs::sim::input::IN_DARK_SAFE, 0);
        assert_ne!(dark_input_bits(true) & terraria_rs::sim::input::IN_DARK_SAFE, 0);
    }

    #[test]
    fn a_snapshot_adds_its_lights_once_and_sets_the_update_count() {
        let mut el = EntityLights { last_tick: None, added: 0 };
        let mut engine = Engine::new(1, 2, 3);
        let s = snap(5, vec![LightRow { x: 1, y: 2, r: 0.5, g: 0.25, b: 1.0 }]);
        el.advance(&s, &mut engine);
        el.advance(&s, &mut engine);
        assert_eq!(el.added, 1);
        assert_eq!(engine.per_frame_lights, vec![(1, 2, [0.5, 0.25, 1.0])]);
        assert_eq!(engine.game_update_count, Some(5));
        el.advance(&snap(6, vec![LightRow::default()]), &mut engine);
        assert_eq!(el.added, 2);
        assert_eq!(engine.game_update_count, Some(6));
    }
}
