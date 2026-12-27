//! Plan 72, 10a.9 follow-up item 4 (2026-12-19): the `Vanilla: Mouse Text` layer (layer 33, `DrawInterface_33_MouseText`,
//! Main.cs 46346-46376) and the deferred pass `DrawPendingMouseText` (Main.cs 45954-45969), in the client's draw order.
//!
//! Order (vanilla): `MouseOversClear` at the start of the draw (Main.cs 17223, 47511: the cache is invalid until a hover sets
//! it), the layers in order (the hover producers before layer 33: the hotbar at layer 30, and the others as they are wired),
//! layer 33 (the hover name sets the cache, the ruler text, the instrument text), then `DrawPendingMouseText` after the last
//! layer (the box, then the cursor again unless the map is full screen).
//!
//! Hover producers wired here: the hotbar's `hoverItemName` and `rare` (`HotbarOut::hover_name`). Round 4 (the other producers are
//! in `main.rs` with the item tooltip, `item_tooltip_client`). Not yet (owed): the inventory
//! slots' hovers (`ItemSlot.MouseHover` through the inventory layer), the chests, shops, bestiary, emote and map hovers, and the
//! NPC and boss names under the cursor (`mouseNPCType`), the item tooltip (`HoverItem`, 8e1c) and the buff tooltip.
//!
//! Inputs not in the snapshot (named gaps): `Main.ThickMouse` (a client setting, false), `SettingsEnabled_OpaqueBoxBehindTooltips`
//! (client setting, false), `rulerLine` (not in the snapshot, off), `musicDist` (the instrument text is off: the selected
//! instrument type is passed as 0), `signHover` (-1), `cursorItemIconID` (0), `DiscoR/G/B` (zeros), `HoverItem` (air).

use trs_render::ui::{UiBatch, UiError};
use trs_ui::cursor::CursorColor;
use trs_ui::layer_driver::ui_matrix;
use trs_ui::cursor::CursorEnv;
use trs_ui::draw::Assets;
use trs_ui::mouse_text::{
    self, BoxEnv, InstrumentIn, Layer33In, Layer33Out, MouseTextError, MouseTextState, PendingOut, RulerIn,
    HC_COLOR, MC_COLOR,
};
use trs_ui::textdraw::{TextFonts, TextInput};

/// The client-kept mouse text state (`_mouseTextCache`, `instrumentMouseFixHack`, `masterColor`), kept across frames.
#[derive(Default)]
pub struct MouseTextClient {
    pub state: MouseTextState,
}

/// The inputs one frame gives the layer and the pending pass (the values of this frame, not stored).
pub struct FrameFacts {
    /// `Main.mouseX`, `Main.mouseY` and the screen size.
    pub mouse: [i32; 2],
    pub screen: [i32; 2],
    /// `Main.hoverItemName` and `rare` (the hover producers of this frame; `None` when no hover ran).
    pub hover: Option<(String, i32)>,
    /// The carried item's stack (`Main.mouseItem.stack`) and whether the display item is air (`MouseDisplayItem.IsAir`).
    pub mouse_item_stack: i32,
    pub display_item_air: bool,
    /// The selected item of the local player (`selectedItem`) and the item type in its slot (0 when none is read).
    pub selected_item: i32,
    pub selected_item_type: i32,
    pub mouse_interface: bool,
    /// `Main.mapFullscreen`: the pending pass does not draw the cursor again.
    pub map_fullscreen: bool,
    /// `Main.HoverItem.type` of this frame's hover (0 for air): an item tooltip takes the box (plan 72 round 4 item 4).
    pub hover_item_type: i32,
}

impl MouseTextClient {
    /// `MouseOversClear` (Main.cs 47511-47512): the cache's valid and no-override flags are cleared at the start of the draw.
    pub fn frame_start(&mut self) {
        self.state.cache.clear();
    }

    /// `Main.cs` 17223 runs once per drawn frame; the master colour steps once per tick (`DoUpdate_AnimateCursorColors`, 18424).
    pub fn tick(&mut self) {
        self.state.master.update();
    }

    /// The layer 33 inputs of this frame (`DrawInterface_33_MouseText`).
    pub fn layer_in(&self, f: &FrameFacts) -> Layer33In {
        Layer33In {
            mouse: f.mouse,
            mouse_screen: [f.mouse[0] as f32, f.mouse[1] as f32],
            mouse_item_stack: f.mouse_item_stack,
            display_item_air: f.display_item_air,
            hover_name: f.hover.clone(),
            opaque_box: false,
            ruler: RulerIn { on: false, builder_acc0: 0, spectating: -1, velocity: [0.0; 2], values: [0; 2] },
            instrument: InstrumentIn {
                sign_hover: -1,
                cursor_item_icon_id: 0,
                selected_item: f.selected_item,
                selected_item_type: f.selected_item_type,
                ruler_builder: false,
                mouse_interface: f.mouse_interface,
                music_dist: 0.0,
            },
        }
    }

    /// Layer 33: the hover name, the ruler text and the instrument text, in vanilla's order. Draws under the UI matrix.
    pub fn draw_layer(&mut self, batch: &mut UiBatch, fonts: &TextFonts, input: &TextInput, layer: &Layer33In, resolve: &dyn Fn(&str) -> String, ui_scale: f32) -> Result<Layer33Out, UiError> {
        batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(ui_matrix(ui_scale)))?;
        let out = mouse_text::draw_mouse_text_layer(batch, fonts, &mut self.state, layer, resolve, input)?;
        batch.end()?;
        Ok(out)
    }

    /// `DrawPendingMouseText`: the box (when the cache is valid), then the cursor again unless the map is full screen.
    /// A box that needs an item or buff tooltip (not ported) is skipped and the error is returned for the caller to name.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_pending(&mut self, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &FrameFacts, cursor_env: &CursorEnv, cc: &CursorColor, input: &TextInput, ui_scale: f32, extras: &mouse_text::BoxExtras) -> Result<PendingOut, MouseTextError> {
        let env = BoxEnv {
            mouse: f.mouse,
            screen: f.screen,
            thick_mouse: cursor_env.border != [0; 4],
            mouse_item_air: f.display_item_air,
            mouse_npc_type: -1,
            hover_item_type: f.hover_item_type,
            master_color: self.state.master.value,
            disco: [0, 0, 0],
            mc_color: MC_COLOR,
            hc_color: HC_COLOR,
        };
        batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(ui_matrix(ui_scale))).map_err(MouseTextError::Draw)?;
        let out = mouse_text::draw_pending_mouse_text_with(batch, assets, fonts, &mut self.state, &env, cursor_env, cc, f.map_fullscreen, input, extras);
        batch.end().map_err(MouseTextError::Draw)?;
        out
    }
}

/// This frame's facts from the snapshot and the screen: the mouse, the carried item (`Main.mouseItem`, the layer's
/// `MouseDisplayItem` is the same item here), the selected item of the local player, and the hover of this frame.
pub fn mouse_text_facts(snap: &terraria_rs::sim::snapshot::Snapshot, screen: &crate::hud_inputs::HudScreen, hover: Option<(String, i32)>) -> FrameFacts {
    let carried = crate::inventory_layer::phase_table(snap).and_then(|t| crate::inventory_layer::carried_record(&t));
    let selected = crate::hud_inputs::local_player(&snap.players, &snap.entities).map_or(0, |(p, _)| p.selected_item);
    FrameFacts {
        mouse: screen.mouse,
        screen: [screen.width, screen.height],
        hover,
        mouse_item_stack: carried.as_ref().map_or(0, |c| c.stack),
        display_item_air: carried.is_none(),
        selected_item: selected,
        selected_item_type: 0,
        mouse_interface: false,
        map_fullscreen: false,
        hover_item_type: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(hover: Option<(String, i32)>) -> FrameFacts {
        FrameFacts { mouse: [100, 120], screen: [800, 600], hover, mouse_item_stack: 0, display_item_air: true, selected_item: 0, selected_item_type: 0, mouse_interface: false, map_fullscreen: false, hover_item_type: 0 }
    }

    #[test]
    fn the_cache_is_invalid_at_the_start_of_each_draw() {
        let mut c = MouseTextClient::default();
        c.state.cache.text("Iron Pickaxe", 1, 0);
        assert!(c.state.cache.is_valid);
        c.frame_start();
        assert!(!c.state.cache.is_valid, "MouseOversClear (Main.cs 47511) invalidates the cache first");
    }

    #[test]
    fn a_hover_name_sets_the_cache_with_the_mouse_plus_nothing_and_the_rarity() {
        let c = MouseTextClient::default();
        let l = c.layer_in(&facts(Some(("Wood".to_string(), 0))));
        assert_eq!(l.hover_name, Some(("Wood".to_string(), 0)));
        assert_eq!(l.mouse, [100, 120]);
        assert!(!l.opaque_box, "the opaque box setting is a client setting, off here");
    }

    #[test]
    fn a_carried_item_blocks_the_hover_name() {
        // Layer 33 sets the cache only when `MouseDisplayItem.IsAir` (Main.cs 46350); the input carries that fact.
        let mut f = facts(Some(("Wood".to_string(), 0)));
        f.display_item_air = false;
        let c = MouseTextClient::default();
        assert!(!c.layer_in(&f).display_item_air);
    }

    #[test]
    fn the_master_colour_steps_once_per_tick_between_zero_and_one() {
        let mut c = MouseTextClient::default();
        c.tick();
        assert_eq!((c.state.master.value, c.state.master.dir), (1.0, -1), "the first step passes 1.0, clamps there and turns down (Main.cs 18424-18434)");
        for _ in 0..40 {
            c.tick();
        }
        assert!(c.state.master.value >= 0.0 && c.state.master.value <= 1.0);
    }

    #[test]
    fn the_instrument_gate_is_closed_without_an_instrument_type() {
        let c = MouseTextClient::default();
        let l = c.layer_in(&facts(None));
        assert_eq!(l.instrument.selected_item_type, 0, "no instrument type is read: the instrument text stays off (musicDist is not in the snapshot)");
    }
}
