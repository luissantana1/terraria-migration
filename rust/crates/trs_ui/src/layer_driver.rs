//! Plan 72, 10a.2: the layer driver. `DrawInterface` (Main.cs 45856-45877) as a per-frame call over the [`LayerTable`]:
//! every layer of vanilla's 43 is visited in order, the chain stops at the first layer whose draw returns false, and then
//! `PendingMouseText` is drawn under the UI scale matrix. A layer whose draw is not wired to client data is still visited,
//! and its visit is recorded with its wiring status (nothing is dropped silently; the table lists each layer and the sub-step
//! that owns it).
//!
//! The draws come from the caller: [`LayerDriver::draw_interface`] calls the caller's `draw` only for the layers the caller
//! has wired ([`LayerDriver::mark_wired`]); the rest return true as a no-op. Mods' hooks (`LayerHooks`) run around both.

use std::collections::BTreeSet;

use trs_render::ui::Affine2;

use crate::layers::{Layer, LayerHooks, LayerTable, ScaleType};

/// How a vanilla layer's draw is connected in this build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wiring {
    /// A trs_ui draw exists for the layer (the module named), but the client does not call it yet.
    Ported(&'static str),
    /// No trs_ui draw yet; the sub-step named owns it.
    Stub(&'static str),
}

impl Wiring {
    pub fn is_ported(self) -> bool {
        matches!(self, Wiring::Ported(_))
    }
}

/// The wiring of each of vanilla's 43 layers, in vanilla's order (names as in `Main.SetupDrawInterfaceLayers`).
/// `LayerTable::vanilla()` and this list must agree (a test checks it).
pub fn vanilla_wiring() -> Vec<(&'static str, Wiring)> {
    use Wiring::{Ported, Stub};
    vec![
        ("Vanilla: Interface Logic 1", Stub("10a.11 (the input order of the frame)")),
        ("Vanilla: MP Player Names", Stub("wired by the client (online.rs)")),
        ("Vanilla: Emote Bubbles", Stub("10a.9 (emotes)")),
        ("Vanilla: Entity Markers", Stub("10a.4 (world and entities)")),
        ("Vanilla: Smart Cursor Targets", Stub("10a.5 (smart cursor)")),
        ("Vanilla: Laser Ruler", Stub("10a.5 (rulers)")),
        ("Vanilla: Ruler", Stub("10a.5 (rulers)")),
        ("Vanilla: Gamepad Lock On", Stub("10a.11 (gamepad)")),
        ("Vanilla: Tile Grid Option", Stub("10a.4 (world layers)")),
        ("Vanilla: Town NPC House Banners", Ported("house_banners")),
        ("Vanilla: Hide UI Toggle", Stub("10a.11 (input)")),
        ("Vanilla: Wire Selection", Stub("10a.4 (wiring overlay)")),
        ("Vanilla: Capture Manager Check", Stub("10a.11 (input)")),
        ("Vanilla: Ingame Options", Ported("ingame_options")),
        ("Vanilla: Fancy UI", Stub("10a.5 (HUD)")),
        ("Vanilla: Achievement Complete Popups", Ported("in_game_popups")),
        ("Vanilla: Entity Health Bars", Stub("10a.5 (health bars)")),
        ("Vanilla: Invasion Progress Bars", Ported("invasion_bar")),
        ("Vanilla: Map / Minimap", Ported("minimap")),
        ("Vanilla: Diagnose Net", Stub("10a.11 (debug overlay)")),
        ("Vanilla: Sign Tile Bubble", Ported("sign_bubble")),
        ("Vanilla: Hair Window", Ported("hair_window")),
        ("Vanilla: Dresser Window", Ported("dresser_window")),
        ("Vanilla: NPC / Sign Dialog", Ported("npc_chat_sign")),
        ("Vanilla: Interface Logic 2", Stub("10a.2 (logic, no draw port yet)")),
        ("Vanilla: Resource Bars", Stub("10a.5 (HUD)")),
        ("Vanilla: Interface Logic 3", Ported("interface_logic")),
        ("Vanilla: Inventory", Stub("10a.6 (inventory)")),
        ("Vanilla: Info Accessories Bar", Stub("10a.5 (HUD)")),
        ("Vanilla: Settings Button", Stub("10a.9 (settings)")),
        ("Vanilla: Control Hints", Stub("10a.11 (gamepad hints)")),
        ("Vanilla: Hotbar", Ported("inworld::hotbar_layer")),
        ("Vanilla: Builder Accessories Bar", Stub("10a.5 (HUD)")),
        ("Vanilla: Radial Hotbars", Ported("radial_hotbars")),
        ("Vanilla: Mouse Text", Ported("mouse_text")),
        ("Vanilla: Player Chat", Ported("chat_layer")),
        ("Vanilla: Death Text", Stub("10a.7 (death screen)")),
        ("Vanilla: Cursor", Ported("cursor")),
        ("Vanilla: Debug Stuff", Stub("10a.11 (debug overlay)")),
        ("Vanilla: Mouse Item / NPC Head", Ported("mouse item: the NPC head only (10b-12c)")),
        ("Vanilla: Mouse Over", Ported("mouse_over")),
        ("Vanilla: Interact Item Icon", Ported("interact_icon")),
        ("Vanilla: Interface Logic 4", Ported("interface_logic")),
    ]
}

/// One visit of a layer by [`LayerDriver::draw_interface`].
#[derive(Clone, Debug, PartialEq)]
pub struct LayerRun {
    pub name: String,
    pub scale: ScaleType,
    /// The wiring of the layer in this build.
    pub wiring: Wiring,
    /// Whether the caller's draw ran for this layer (false: a no-op visit).
    pub drawn: bool,
    /// What the layer's `Draw()` returned (a no-op returns true).
    pub result: bool,
}

/// The result of one `DrawInterface`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InterfaceFrame {
    /// The layers visited, in order (the one that returned false included).
    pub runs: Vec<LayerRun>,
    /// Whether `PendingMouseText` was drawn (always, after the chain, as vanilla does).
    pub pending_mouse_text: bool,
}

impl InterfaceFrame {
    pub fn drawn(&self) -> usize {
        self.runs.iter().filter(|r| r.drawn).count()
    }
}

/// The UI scale matrix (`Main.UIScaleMatrix` after `PlayerInput.SetZoom_UI`): a uniform scale of the interface.
pub fn ui_matrix(ui_scale: f32) -> Affine2 {
    Affine2::scale(ui_scale)
}

/// The layer table with its hooks and the set of wired layers.
pub struct LayerDriver {
    table: LayerTable,
    hooks: LayerHooks,
    wiring: Vec<(&'static str, Wiring)>,
    wired: BTreeSet<String>,
}

impl LayerDriver {
    /// Vanilla's 43 layers, no hooks, nothing wired.
    pub fn vanilla() -> Self {
        LayerDriver { table: LayerTable::vanilla(), hooks: LayerHooks::new(), wiring: vanilla_wiring(), wired: BTreeSet::new() }
    }

    pub fn table(&self) -> &LayerTable {
        &self.table
    }

    /// The number of wired layers (the caller's draws run for them).
    pub fn wired_count(&self) -> usize {
        self.wired.len()
    }

    pub fn hooks_mut(&mut self) -> &mut LayerHooks {
        &mut self.hooks
    }

    /// The wiring of a layer by name: its table entry, or `None` for a layer that is not in the vanilla list (a mod's).
    pub fn wiring_of(&self, name: &str) -> Option<Wiring> {
        self.wiring.iter().find(|(n, _)| *n == name).map(|(_, w)| *w)
    }

    /// Marks a layer as wired: the caller's draw runs for it from now on. False when the name is not a vanilla layer.
    pub fn mark_wired(&mut self, name: &str) -> bool {
        if self.wiring_of(name).is_none() {
            return false;
        }
        self.wired.insert(name.to_string());
        true
    }

    /// `DrawInterface`: the layers in order, each through the hooks; the caller's `draw` runs for the wired layers only, and
    /// the chain stops at the first layer that returns false. Then `pending_mouse_text` runs under the UI matrix (`ui_matrix`).
    pub fn draw_interface(
        &mut self,
        draw: &mut dyn FnMut(&Layer) -> bool,
        pending_mouse_text: &mut dyn FnMut(Affine2),
        ui_scale: f32,
    ) -> InterfaceFrame {
        let mut runs: Vec<LayerRun> = Vec::with_capacity(self.table.layers().len());
        let wiring = &self.wiring;
        let wired = &self.wired;
        let table = &self.table;
        let hooks = &mut self.hooks;
        table.draw_all(|layer| {
            let w = wiring.iter().find(|(n, _)| *n == layer.name).map(|(_, w)| *w).unwrap_or(Wiring::Stub("mod layer"));
            let is_wired = wired.contains(&layer.name);
            let result = hooks.draw_layer(layer, &mut |l: &Layer| if is_wired { draw(l) } else { true });
            runs.push(LayerRun { name: layer.name.clone(), scale: layer.scale, wiring: w, drawn: is_wired, result });
            result
        });
        pending_mouse_text(ui_matrix(ui_scale));
        InterfaceFrame { runs, pending_mouse_text: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wiring_table_lists_every_vanilla_layer_in_order() {
        let table = LayerTable::vanilla();
        let w = vanilla_wiring();
        assert_eq!(w.len(), 43);
        let names: Vec<&str> = w.iter().map(|(n, _)| *n).collect();
        let layers: Vec<&str> = table.layers().iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, layers);
        let unique: BTreeSet<&str> = names.iter().copied().collect();
        assert_eq!(unique.len(), 43, "no duplicate names");
    }

    #[test]
    fn a_frame_visits_all_43_in_order_when_every_draw_returns_true() {
        let mut d = LayerDriver::vanilla();
        let mut seen = Vec::new();
        let mut mt = Vec::new();
        let f = d.draw_interface(&mut |l| { seen.push(l.name.clone()); true }, &mut |m| mt.push(m), 1.0);
        assert_eq!(f.runs.len(), 43);
        assert!(seen.is_empty(), "nothing is wired yet: the caller's draws do not run");
        assert_eq!(f.drawn(), 0);
        assert!(f.runs.iter().all(|r| r.result));
        assert_eq!(mt.len(), 1, "PendingMouseText is drawn once per frame");
        assert!(f.pending_mouse_text);
    }

    #[test]
    fn wired_layers_run_their_draw_in_order_and_a_false_stops_the_chain() {
        let mut d = LayerDriver::vanilla();
        assert!(d.mark_wired("Vanilla: Hotbar"));
        assert!(d.mark_wired("Vanilla: Cursor"));
        assert!(!d.mark_wired("Mod: Nope"));
        let mut seen = Vec::new();
        let mut mt = Vec::new();
        let f = d.draw_interface(
            &mut |l| {
                seen.push(l.name.clone());
                l.name != "Vanilla: Hotbar"
            },
            &mut |m| mt.push(m),
            1.0,
        );
        // Hotbar (32nd) returns false: the chain stops there, so Cursor (38th) is not visited.
        assert_eq!(seen, ["Vanilla: Hotbar"]);
        assert_eq!(f.runs.len(), d.table().position("Vanilla: Hotbar").unwrap() + 1);
        assert_eq!(f.runs.last().unwrap().result, false);
        assert_eq!(mt.len(), 1, "PendingMouseText still draws after a stop");
    }

    #[test]
    fn every_visit_records_its_scale_and_wiring() {
        let mut d = LayerDriver::vanilla();
        let f = d.draw_interface(&mut |_| true, &mut |_| {}, 1.0);
        for r in &f.runs {
            let w = d.wiring_of(&r.name).unwrap();
            assert_eq!(r.wiring, w);
        }
        let hot = f.runs.iter().find(|r| r.name == "Vanilla: Hotbar").unwrap();
        assert_eq!(hot.scale, ScaleType::Ui);
        assert_eq!(hot.wiring, Wiring::Ported("inworld::hotbar_layer"));
        let stubs = f.runs.iter().filter(|r| matches!(r.wiring, Wiring::Stub(_))).count();
        let ported = f.runs.iter().filter(|r| r.wiring.is_ported()).count();
        assert_eq!(stubs + ported, 43);
    }

    #[test]
    fn pending_mouse_text_gets_the_ui_matrix() {
        let mut d = LayerDriver::vanilla();
        let mut got = None;
        d.draw_interface(&mut |_| true, &mut |m| got = Some(m), 2.0);
        assert_eq!(got, Some(ui_matrix(2.0)));
    }
}
