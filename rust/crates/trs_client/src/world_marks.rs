//! Plan 80, V-9: the marks around the local player's pointer in the world: the rulers, the building grid, the smart cursor's target, the
//! mark over the minions' target, and the menu of the wrenches (`trs_ui::inworld` draws them; here are their inputs and what they keep).

use terraria_rs::sim::snapshot::{Snapshot, SNAP_NPC};
use trs_render::ui::{UiBatch, UiError};
use trs_render::ui::Affine2;
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::inworld::{self, HealthBarReads, NpcMark, PlayerView, Screen, SmartCursorInput, WiresInput, WiresRadial, WiresSettings};
use trs_ui::layer_driver::ui_matrix;

use crate::hud::ClientBarReads;
use crate::hud_inputs::{local_player, HudScreen};
use crate::looks::Own;

/// The layers drawn here.
pub const LAYERS: [&str; 6] = ["Vanilla: Entity Markers", "Vanilla: Smart Cursor Targets", "Vanilla: Laser Ruler", "Vanilla: Ruler", "Vanilla: Tile Grid Option", "Vanilla: Wire Selection"];

/// The screen as a layer of the world's scale sees it (`SetZoom_World`), and the matrix it is drawn with.
pub fn world_screen(s: &HudScreen, grav_dir: f32) -> (Screen, Affine2) {
    let zoom = s.zoom.max(0.01);
    let scaled = |v: i32| (v as f32 / zoom) as i32;
    (Screen { width: scaled(s.width), height: scaled(s.height), position: s.camera, mouse: s.mouse.map(scaled), grav_dir }, ui_matrix(zoom))
}

/// What a frame gives the marks.
pub struct Now<'a> {
    pub snap: &'a Snapshot,
    pub screen: &'a HudScreen,
    pub grav_dir: f32,
    pub own: Own,
    pub reads: ClientBarReads<'a>,
    /// The smart cursor is on (`SmartCursorIsUsed`), and the setting `MouseShowBuildingGrid`.
    pub smart_cursor: bool,
    pub grid: bool,
    /// A tick has passed since the last frame: what fades, fades once a tick.
    pub ticked: bool,
    pub ui: WiresInput,
}

pub struct WorldMarks {
    grid_alpha: f32,
    radial: WiresRadial,
    pub wires: WiresSettings,
    /// `Main.rulerLineDisplayValues`.
    pub ruler_values: [i32; 2],
}

impl Default for WorldMarks {
    fn default() -> Self {
        WorldMarks { grid_alpha: 0.0, radial: WiresRadial::default(), wires: WiresSettings::new(inworld::TOOL_RED), ruler_values: [0; 2] }
    }
}

impl WorldMarks {
    /// Draws one of `LAYERS`. True: the pointer is on the wire menu.
    pub fn draw(&mut self, layer: &str, n: &Now, batch: &mut UiBatch, assets: &Assets) -> Result<bool, UiError> {
        let Some((p, row)) = local_player(&n.snap.players, &n.snap.entities) else { return Ok(false) };
        let (w, time) = (&n.snap.world, n.snap.world.global_time_wrapped_hourly as f32);
        let (s, matrix) = world_screen(n.screen, n.grav_dir);
        let pv = PlayerView {
            position: [row.x, row.y],
            width: row.width,
            height: row.height,
            velocity: [row.velocity_x, row.velocity_y],
            shadow_pos2: n.own.shadow_pos2,
            ruler_line: n.own.ruler_line,
            ruler_grid: n.own.ruler_grid,
            builder_ruler: p.builder_acc_status[0] as i32,
            builder_grid: p.builder_acc_status[1] as i32,
            spectating: p.spectating,
            dead: p.dead != 0,
        };
        let wires = layer == "Vanilla: Wire Selection";
        batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(if wires { ui_matrix(n.screen.ui_scale) } else { matrix }))?;
        let mut on_menu = false;
        let done = match layer {
            "Vanilla: Entity Markers" => {
                let mut npcs = vec![NpcMark { active: false, position: [0.0; 2], width: 0, height: 0 }; 200];
                for e in n.snap.entities.iter().filter(|e| e.kind == SNAP_NPC && (0..200).contains(&{ e.index })) {
                    npcs[e.index as usize] = NpcMark { active: true, position: [e.x, e.y], width: e.width, height: e.height };
                }
                let summons = held_record(n.snap, p.selected_item).is_some_and(|i| i.summon != 0);
                inworld::entity_markers(batch, assets, &s, &pv, summons, &npcs, p.minion_attack_target_npc, time)
            }
            "Vanilla: Smart Cursor Targets" => {
                let (x, y) = (w.smart_cursor_x, w.smart_cursor_y);
                let sc = SmartCursorInput {
                    showing: w.smart_cursor_showing != 0,
                    x,
                    y,
                    locked: (w.locked_direction_set != 0).then_some([w.locked_direction_x as i32, w.locked_direction_y as i32]),
                    lighting: n.reads.lighting([x, y]),
                    locked_tile_active: !n.own.way_free,
                    locked_tile_replaceable: false,
                };
                inworld::smart_cursor_targets(batch, assets, &s, &pv, &sc, time)
            }
            "Vanilla: Laser Ruler" => inworld::laser_ruler(batch, assets, &s, &pv),
            "Vanilla: Ruler" => inworld::ruler(batch, assets, &s, &pv).map(|v| self.ruler_values = v.unwrap_or(self.ruler_values)),
            "Vanilla: Tile Grid Option" => inworld::tile_grid(batch, assets, &s, &pv, n.grid && !n.smart_cursor, false, self.grid_alpha).map(|a| {
                if n.ticked {
                    self.grid_alpha = a;
                }
            }),
            _ => {
                let mut i = WiresInput { dead: pv.dead, using_gamepad: false, ..n.ui };
                let before = self.radial.line_opacity;
                let r = inworld::wire_selection(batch, assets, &mut self.radial, &mut self.wires, &mut i, false, |_| Ok(()));
                if !n.ticked {
                    self.radial.line_opacity = before;
                }
                on_menu = i.mouse_interface && !n.ui.mouse_interface;
                r
            }
        };
        batch.end()?;
        done.map(|_| on_menu)
    }
}

/// The record of the item in hand.
fn held_record(snap: &Snapshot, selected: i32) -> Option<terraria_rs::item_record::ItemRecord> {
    crate::inventory_layer::phase_table(snap)?.inventory.get(selected.max(0) as usize).map(|s| s.item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, SNAP_PLAYER};

    fn screen(mouse: [i32; 2]) -> HudScreen {
        HudScreen { width: 1280, height: 720, camera: [1000.0, 1000.0], zoom: 1.0, ui_scale: 1.0, mouse, mouse_left: false, mouse_left_release: true, mouse_right: true, mouse_right_release: true, cursor_scale: 1.0 }
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        ["Images/Extra_2", "Images/Extra_68", "Images/MagicPixel", "Images/UI/Radial", "Images/UI/BuilderIcons"].iter().for_each(|n| {
            a.add(n, 64, 80);
        });
        (0..=10).for_each(|i| {
            a.add(&format!("Images/UI/Wires_{i}"), 40, 40);
        });
        a
    }

    #[test]
    fn the_rulers_and_the_wire_menu_follow_the_pointer() {
        let mut snap = Snapshot::default();
        snap.players.push(PlayerSnap { selected_item: 0, spectating: -1, ..Default::default() });
        snap.entities.push(EntitySnap { kind: SNAP_PLAYER, x: 1600.0, y: 1300.0, width: 20, height: 42, ..Default::default() });
        assert!(local_player(&snap.players, &snap.entities).is_some());
        let own = Own { ruler_line: true, ruler_grid: true, ..Own::default() };
        let (mut m, a) = (WorldMarks::default(), assets());
        let mut run = |m: &mut WorldMarks, layer: &str, own: Own, s: &HudScreen, held: i32| {
            let mut b = UiBatch::new();
            let ui = WiresInput { held_type: held, mouse_screen: s.mouse.map(|v| v as f32), mouse_left: s.mouse_left, mouse_left_release: s.mouse_left_release, mouse_right: s.mouse_right, mouse_right_release: s.mouse_right_release, talk_npc: -1, ..Default::default() };
            let n = Now { snap: &snap, screen: s, grav_dir: 1.0, own, reads: ClientBarReads { light: None }, smart_cursor: false, grid: true, ticked: true, ui };
            let on = m.draw(layer, &n, &mut b, &a).unwrap();
            (b.take().0.len(), on)
        };
        let s = screen([800, 400]);
        assert_eq!(run(&mut m, "Vanilla: Ruler", Own::default(), &s, 0).0, 0);
        assert!(run(&mut m, "Vanilla: Ruler", own, &s, 0).0 > 10);
        assert_eq!(m.ruler_values, [11, 4]);
        assert!(run(&mut m, "Vanilla: Laser Ruler", own, &s, 0).0 > 3000);
        assert_eq!(run(&mut m, "Vanilla: Tile Grid Option", own, &s, 0).0, 1);
        // The wrench's menu: opened by the right button, a click on its middle takes the cutter.
        assert!(run(&mut m, "Vanilla: Wire Selection", own, &s, 3625).1);
        let click = HudScreen { mouse_left: true, mouse_right: false, ..s };
        run(&mut m, "Vanilla: Wire Selection", own, &click, 3625);
        assert_eq!(m.wires.tool_mode, inworld::TOOL_RED | inworld::TOOL_CUTTER);
    }
}
