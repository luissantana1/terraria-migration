//! The sim's light list on the client (plan 69, 7g6 s4; `TRS_ENTITY_LIGHTS=1` with `TRS_SNAPSHOT_DUMP`).
//!
//! The snapshot (version 36) carries every `Lighting.AddLight` call of the tick the sim recorded. The client adds that list
//! to the light engine once per simulation update, and tells the engine the update count (`Main.GameUpdateCount`, the
//! snapshot's tick), so the engine applies the list of the last update on every blur until the next update, as vanilla's
//! `LightingEngine.ApplyPerFrameLights` does: at a frame rate above 60 a blur with no new update still shows the lights.
//! No clock of the client's own: the count is the snapshot's.

use terraria_rs::sim::snapshot::{LightRow, Snapshot};
use trs_world::light::Engine;

pub struct EntityLights {
    last_tick: Option<u32>,
    /// Lights added to the engine so far (for the exit report and tests).
    pub added: u64,
}

impl EntityLights {
    pub fn from_env() -> Option<Self> {
        (crate::switches::layer_on("TRS_ENTITY_LIGHTS", &["1"])).then_some(EntityLights { last_tick: None, added: 0 })
    }

    /// The light list of one tick from the link's event queue (step 11c; those snapshots carry no list of their own).
    pub fn add(&mut self, lights: &[LightRow], engine: &mut Engine) {
        for l in lights {
            engine.add_light(l.x, l.y, [l.r, l.g, l.b]);
            self.added += 1;
        }
    }

    /// One frame: when the snapshot is a new update, add its light list; then set the engine's update count.
    pub fn advance(&mut self, snap: &Snapshot, engine: &mut Engine) {
        let tick = snap.world.tick;
        if self.last_tick != Some(tick) {
            self.add(&snap.lights, engine);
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

/// The smart cursor's two client-kept booleans as the `PlayerInput.light_bits` bits (plan 70, 8c1 part 6, decision
/// 2026-12-12): `smart_axe_after_pickaxe` is the client's `SmartCursorSettings.SmartAxeAfterPickaxe` option, and
/// `camera_tracking_object` is `Main.IsCameraTrackingObject` (the camera follows an object). Only the local player's
/// values are sent; the sim reads them as input.
pub fn smart_cursor_light_bits(smart_axe_after_pickaxe: bool, camera_tracking_object: bool) -> u8 {
    use terraria_rs::sim::input::{LB_CAMERA_TRACKING_OBJECT, LB_SMART_AXE_AFTER_PICKAXE};
    (if smart_axe_after_pickaxe { LB_SMART_AXE_AFTER_PICKAXE } else { 0 })
        | (if camera_tracking_object { LB_CAMERA_TRACKING_OBJECT } else { 0 })
}

/// The hotbar lock click as the `requests` bit of the tick (plan 70, 8d1a3, decision 29): `REQ_HOTBAR_LOCK_TOGGLE` (bit 14)
/// when `DrawHotbarLockIcon` reported a click (`LockOut::clicked`, Main.cs 43408-43409), else 0. The player module flips
/// `hbLocked` once and plays sound 22 for it. The bit is for that tick only: the caller passes this tick's click.
pub fn hotbar_lock_request_bits(clicked: bool) -> u32 {
    use terraria_rs::sim::input::REQ_HOTBAR_LOCK_TOGGLE;
    if clicked { REQ_HOTBAR_LOCK_TOGGLE } else { 0 }
}

/// The light under 0.15 at a world position (`AI_067`'s `Lighting.GetColor(...).ToVector3().Length() < 0.15`).
pub fn is_dark15(view: &trs_world::light::LightView, x: f32, y: f32) -> bool {
    let c = view.color((x as i32) / 16, (y as i32) / 16);
    let (r, g, b) = (f32::from(c[0]) / 255.0, f32::from(c[1]) / 255.0, f32::from(c[2]) / 255.0);
    (r * r + g * g + b * b).sqrt() < 0.15
}

/// The Companion Cube's reading as input fields: `(light_bits, cube_proj)` for the cube `proj` at (`cx`, `cy`) and the owner
/// at (`px`, `py`) (plan 69, 7g6; the owning client reads its own light map).
pub fn cube_input_fields(view: &trs_world::light::LightView, proj: i16, cx: f32, cy: f32, px: f32, py: f32) -> (u8, i16) {
    use terraria_rs::sim::input::{LB_CUBE_DARK, LB_CUBE_KNOWN, LB_PLAYER_DARK, LB_PLAYER_KNOWN};
    let mut b = LB_PLAYER_KNOWN | LB_CUBE_KNOWN;
    if is_dark15(view, cx, cy) {
        b |= LB_CUBE_DARK;
    }
    if is_dark15(view, px, py) {
        b |= LB_PLAYER_DARK;
    }
    (b, proj)
}

/// `Player.HeroicisWingDust`'s `Utils.Remap(Main.rgbToHsl(light).Z, 0.2, 0.4, 0, 1)` (clamped), the HSL lightness
/// (max + min) / 2 of the light at (`x`, `y`).
pub fn wing_light(view: &trs_world::light::LightView, x: f32, y: f32) -> f32 {
    let c = view.color((x as i32) / 16, (y as i32) / 16);
    let (r, g, b) = (f32::from(c[0]) / 255.0, f32::from(c[1]) / 255.0, f32::from(c[2]) / 255.0);
    let z = (r.max(g).max(b) + r.min(g).min(b)) / 2.0;
    ((z - 0.2) / (0.4 - 0.2)).clamp(0.0, 1.0)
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
    fn the_hotbar_lock_click_becomes_request_bit_14_for_its_tick() {
        use terraria_rs::sim::input::{PlayerInput, REQ_HOTBAR_LOCK_TOGGLE};
        assert_eq!(hotbar_lock_request_bits(false), 0);
        assert_eq!(hotbar_lock_request_bits(true), REQ_HOTBAR_LOCK_TOGGLE);
        assert_eq!(REQ_HOTBAR_LOCK_TOGGLE, 1 << 14);
        // The bit reads back as the lock toggle and not as a tool mode, a reading or a light bit.
        let i = PlayerInput { requests: hotbar_lock_request_bits(true), ..PlayerInput::default() };
        assert_eq!(i.tool_mode(), 0);
        assert!(!i.using_gamepad() && !i.smart_cursor_is_used());
        assert!(!i.gamepad_idle() && !i.smart_axe_after_pickaxe() && !i.camera_tracking_object());
    }

    #[test]
    fn the_smart_cursor_booleans_become_the_two_light_bits() {
        use terraria_rs::sim::input::{PlayerInput, LB_CAMERA_TRACKING_OBJECT, LB_SMART_AXE_AFTER_PICKAXE};
        assert_eq!(smart_cursor_light_bits(false, false), 0);
        let axe = smart_cursor_light_bits(true, false);
        let cam = smart_cursor_light_bits(false, true);
        let both = smart_cursor_light_bits(true, true);
        assert_eq!(axe, LB_SMART_AXE_AFTER_PICKAXE);
        assert_eq!(cam, LB_CAMERA_TRACKING_OBJECT);
        assert_eq!(both, axe | cam);
        // The bits read back through the sim's input accessors, and they never read as a light reading.
        let i = PlayerInput { light_bits: both, ..PlayerInput::default() };
        assert!(i.smart_axe_after_pickaxe() && i.camera_tracking_object());
        assert_eq!(i.wing_light(), None);
        assert_eq!(i.cube_dark(0), None);
        // A light reading's bits are untouched by the two booleans.
        let with_reading = cube_input_fields(
            &trs_world::light::LightView { area: trs_world::light::Rect { x: 0, y: 0, w: 1, h: 1 }, colors: vec![[0.0; 3]] },
            3, 8.0, 8.0, 8.0, 8.0,
        )
        .0 | both;
        let i = PlayerInput { light_bits: with_reading, cube_proj: 3, ..PlayerInput::default() };
        assert_eq!(i.cube_dark(3), Some((true, true)));
        assert!(i.smart_axe_after_pickaxe());
    }

    #[test]
    fn the_cube_and_wing_readings_follow_the_light() {
        use terraria_rs::sim::input::{LB_CUBE_DARK, LB_CUBE_KNOWN, LB_PLAYER_DARK, LB_PLAYER_KNOWN};
        use trs_world::light::{LightView, Rect};
        let area = Rect { x: 0, y: 0, w: 2, h: 1 };
        let view = LightView { area, colors: vec![[0.0; 3], [0.5, 0.5, 0.5]] };
        // The cube in the dark cell 0, the player in the lit cell 1.
        let (b, p) = cube_input_fields(&view, 3, 8.0, 8.0, 24.0, 8.0);
        assert_eq!(b, LB_PLAYER_KNOWN | LB_CUBE_KNOWN | LB_CUBE_DARK);
        assert_eq!(p, 3);
        let (b, _) = cube_input_fields(&view, 3, 24.0, 8.0, 8.0, 8.0);
        assert_eq!(b, LB_PLAYER_KNOWN | LB_CUBE_KNOWN | LB_PLAYER_DARK);
        assert_eq!(wing_light(&view, 8.0, 8.0), 0.0);
        assert!(wing_light(&view, 24.0, 8.0) > 0.0 && wing_light(&view, 24.0, 8.0) <= 1.0);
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
