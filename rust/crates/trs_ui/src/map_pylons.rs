//! The teleport pylon layer of the map (plan 70, 8f2f): `Map/TeleportPylonsMapLayer.cs` (1-121: `Draw`, `DrawLine`, `IsRevealed`),
//! the layer of `Main.MapIcons` between the team spawn and the pings (Main.cs 366-376).
//!
//! Draw: a pylon is drawn for each revealed pylon of the list, in list order, with its kind's frame of the pylon sheet
//! (`Extra[182]`, 11 by 1). Its colour is white when the local player is near a pylon, else grey at half (`Color.Gray * 0.5f`,
//! truncated per channel, as `color_mul`). On the fullscreen map the pylon is pinned to the border when it is off screen
//! (`DrawClamped`, the arrow of `Extra[299]`, the border 10, scale 0.5 off screen); on the overlay it is drawn with `Draw`.
//! In fullscreen, when `MapPylonTile` is set, a line (black 6 px under white 2 px) links it to every other revealed pylon.
//!
//! Hover: the hover text is the pylon's item name (the caller's `PylonIcon::name`) and `cancelWormHole = true` (an out value).
//!
//! Click (the last hovered pylon of the list when the mouse is released with the left button): an OUT event `PylonClick`, with the
//! facts that kind 19's facts word needs (`PylonClick::facts_word`: map open, revealed, on screen, click, listed). The on-screen
//! click is the teleport: the map closes, the release is cleared, the teleport sound 11 is queued (the request itself is the
//! kind 19 command, sent by the caller; never performed here). The off-screen click is a pan of the fullscreen map to the pylon
//! (`PylonOut::pan`, UI only: the kind 19 path declines it). Nothing is written to the sim.
//!
//! Caller inputs: the pylon list (`TeleportPylonsSystem.Pylons` as the v58 snapshot carries it: the tile, the kind, the names
//! from `Lang.GetItemNameValue(TETeleportationPylon.GetPylonItemTypeFromTileStyle(kind))`), `IsRevealed` per pylon (the team
//! seed and `Main.Map.IsRevealed`, a client fact), `IsPlayerNearAPylon(LocalPlayer)`, `Main.mapFullscreen`, `Main.MapPylonTile`
//! (`None` when `-1, -1`), and the mouse (`mouseLeft`, `mouseLeftRelease`; the screen mouse is in the draw context).
//!
//! Not built: `Main.LockGamepadButtons` is reported as a flag (`lock_mouse_left`), not performed.

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{color_mul, Assets, Tex};
use crate::map_overlay::{cs_int, MapOverlayDrawContext, SpriteFrame, WHITE};
use crate::style::Alignment;

/// `TextureAssets.Extra[182]` (`Images\Extra_182`): the pylons, an 11 by 1 sheet by pylon kind.
pub const PYLON_SHEET: &str = "Images/Extra_182";
/// `TextureAssets.Extra[299]` (`Images\Extra_299`): the arrow of an off-screen pylon, a 3 by 3 sheet (`DrawClamped`, cell 2, 1).
pub const PYLON_OFFSCREEN: &str = "Images/Extra_299";
/// `TextureAssets.BlackTile` (`Images\Black_Tile`): the line's piece.
pub const BLACK_TILE: &str = "Images/Black_Tile";
/// `TeleportPylonsMapLayer.BorderSize`: the clamp border of `DrawClamped`.
pub const BORDER_SIZE: i32 = 10;
/// `SoundEngine.PlaySound(11)` on the on-screen click.
pub const SOUND_TELEPORT: u16 = 11;
/// `Gray` at half (`Color.Gray * 0.5f`) for a pylon when the local player is not near one.
const FAR_COLOUR: [u8; 4] = [128, 128, 128, 255];

/// One pylon of the list: the tile of `PositionInTiles`, the kind (`TypeOfPylon`, 0 to 10), whether `IsRevealed` holds, and the
/// item name shown on hover (the caller's localisation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PylonIcon<'a> {
    pub tile: [i32; 2],
    pub kind: u8,
    pub revealed: bool,
    pub name: &'a str,
}

/// The layer's per-frame inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PylonsIn<'a> {
    pub pylons: &'a [PylonIcon<'a>],
    /// `TeleportPylonsSystem.IsPlayerNearAPylon(Main.LocalPlayer)`: a colour only.
    pub near: bool,
    /// `Main.mapFullscreen`.
    pub map_fullscreen: bool,
    /// `Main.MapPylonTile` (`None` when it is `(-1, -1)`).
    pub map_pylon_tile: Option<[i32; 2]>,
    /// `Main.mouseLeft`, `Main.mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
}

/// The click on a pylon, as the kind 19 request's facts (`PylonWord`, see `facts_word`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PylonClick {
    /// The index in the list (`num2`).
    pub index: usize,
    /// `Main.mapFullscreen` at the click.
    pub map_open: bool,
    /// The pylon is revealed (the layer draws only revealed pylons, so this is always true).
    pub revealed: bool,
    /// The draw context's `onScreen` (`flag`); the on-screen click is the teleport.
    pub on_screen: bool,
    /// `mouseLeft && mouseLeftRelease` over the pylon.
    pub click: bool,
    /// The index is in the pushed list (the caller's list, so true here).
    pub listed: bool,
}

impl PylonClick {
    /// The kind 19 facts word (`PylonWord`): bit 0 `map_open`, bit 1 `revealed`, bit 2 `on_screen`, bit 3 `click`, bit 4 `listed`.
    pub fn facts_word(&self) -> i32 {
        (self.map_open as i32) | ((self.revealed as i32) << 1) | ((self.on_screen as i32) << 2) | ((self.click as i32) << 3) | ((self.listed as i32) << 4)
    }
}

/// The layer's out events. Each is a request or a client-kept write the caller performs (or reports), never a sim write.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PylonOut {
    /// The click on a pylon (the last hovered one that was clicked, vanilla's `num2`), in both branches.
    pub click: Option<PylonClick>,
    /// The off-screen click pans the fullscreen map to the pylon's tile (`PanTargetMapFullscreenEnd`, in tiles).
    pub pan: Option<[f32; 2]>,
    /// `cancelWormHole = true` (a hover over any revealed pylon).
    pub cancel_worm_hole: bool,
    /// `mouseLeftRelease = false` (a click with a target).
    pub mouse_left_release_clear: bool,
    /// `mapFullscreen = false` (the on-screen click, the teleport branch).
    pub close_map: bool,
    /// The sounds of the click (`PlaySound(11)` on the teleport branch).
    pub sounds: Vec<u16>,
    /// `PlayerInput.LockGamepadButtons("MouseLeft")` on a click with a target (not performed here).
    pub lock_mouse_left: bool,
}

/// The kinds from here on are of mods.
const OWN_KINDS: u8 = 11;
fn sheet(assets: &Assets, kind: u8) -> Tex {
    if kind < OWN_KINDS { assets.get(PYLON_SHEET) } else { assets.get(&format!("Images/PylonSign_{kind}")) }
}

/// `Frame`: the pylon sheet's cell of `kind` (`new SpriteFrame(11, 1, kind, 0) { PaddingY = 0 }`).
/// A mod's has a sheet of its own ([`sheet`]).
fn pylon_frame(kind: u8) -> SpriteFrame {
    if kind >= OWN_KINDS {
        return SpriteFrame::new(1, 1);
    }
    SpriteFrame { columns: 11, rows: 1, column: kind as i32, row: 0, padding: [2, 0] }
}

/// `new Vector2(1.5f, 2f)` of the pylon's tile, in map tiles.
fn pylon_position(tile: [i32; 2]) -> [f32; 2] {
    [tile[0] as f32 + 1.5, tile[1] as f32 + 2.0]
}

/// `Rectangle.Center` (`X + Width / 2`, `Y + Height / 2`, integer halves).
fn centre_of(r: [i32; 4]) -> [i32; 2] {
    [r[0] + r[2] / 2, r[1] + r[3] / 2]
}

/// `TeleportPylonsMapLayer.DrawLine` (21-35): `min(5, (int)distance)` pieces of the black tile along the line, each a whole-frame
/// draw rotated to the line (`ToRotation`), its origin at the left middle, scaled by the piece length and the width (`/ 16`).
fn draw_line(batch: &mut UiBatch, tex: Tex, start: [f32; 2], end: [f32; 2], col: [u8; 4], width: f32) -> Result<(), UiError> {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let num = (dx * dx + dy * dy).sqrt();
    let rotation = dy.atan2(dx);
    let num2 = 5.min(cs_int(num));
    let origin = [0.0, tex.size[0] as f32 * 0.5];
    for i in 0..num2 {
        let t = i as f32 / num2 as f32;
        let p = [start[0] + dx * t, start[1] + dy * t];
        let scale = [num / num2 as f32 / 16.0, width / 16.0];
        batch.draw_at(tex.id, tex.size, None, p, col, rotation, origin, scale, 0, 0.0)?;
    }
    Ok(())
}

/// `TeleportPylonsMapLayer.Draw` (18-112): the lines, the pylons with their hovers, and the click (the teleport or the pan).
pub fn draw_pylon_layer(batch: &mut UiBatch, assets: &Assets, ctx: &MapOverlayDrawContext, input: &PylonsIn, text: &mut Option<String>, out: &mut PylonOut) -> Result<(), UiError> {
    let tex = assets.get(PYLON_SHEET);
    let offscreen = assets.get(PYLON_OFFSCREEN);
    let color = if input.near { WHITE } else { color_mul(FAR_COLOUR, 0.5) };

    // The lines (`Main.mapFullscreen` and `MapPylonTile` set): every revealed pylon except the one at `MapPylonTile`.
    if let (true, Some(mp)) = (input.map_fullscreen, input.map_pylon_tile) {
        let black_tile = assets.get(BLACK_TILE);
        let centre = centre_of(ctx.unclamped_draw_region(tex, pylon_position(mp), pylon_frame(0), 1.0, Alignment::CENTER));
        for p in input.pylons.iter().filter(|p| p.revealed && p.tile != mp) {
            let other = centre_of(ctx.unclamped_draw_region(sheet(assets, p.kind), pylon_position(p.tile), pylon_frame(p.kind), 1.0, Alignment::CENTER));
            let (a, b) = ([centre[0] as f32, centre[1] as f32], [other[0] as f32, other[1] as f32]);
            draw_line(batch, black_tile, a, b, [0, 0, 0, 255], 6.0)?;
            draw_line(batch, black_tile, a, b, WHITE, 2.0)?;
        }
    }

    // The pylons, in list order; the last clicked one wins (vanilla's `num2`, with its `flag`).
    let mut clicked: Option<usize> = None;
    let mut clicked_on_screen = false;
    for (j, p) in input.pylons.iter().enumerate() {
        if !p.revealed {
            continue;
        }
        let pos = pylon_position(p.tile);
        let (tex, frame) = (sheet(assets, p.kind), pylon_frame(p.kind));
        if tex.size[0] == 0 {
            continue;
        }
        let (hover, on_screen) = if input.map_fullscreen {
            let c = ctx.draw_clamped(batch, tex, offscreen, pos, color, frame, 1.0, 2.0, 0.5, Alignment::CENTER, BORDER_SIZE)?;
            (c.result.is_mouse_over, c.on_screen)
        } else {
            (ctx.draw_colored(batch, tex, pos, color, frame, 1.0, 2.0, Alignment::CENTER)?.is_mouse_over, true)
        };
        if hover {
            out.cancel_worm_hole = true;
            *text = Some(p.name.to_string());
            if input.mouse_left && input.mouse_left_release {
                clicked_on_screen = on_screen;
                clicked = Some(j);
            }
        }
    }

    // The click (`num2 != -1 && mouseLeft && mouseLeftRelease`): both branches release the mouse and lock the gamepad button.
    if let Some(k) = clicked {
        out.mouse_left_release_clear = true;
        out.lock_mouse_left = true;
        out.click = Some(PylonClick { index: k, map_open: input.map_fullscreen, revealed: true, on_screen: clicked_on_screen, click: true, listed: true });
        if clicked_on_screen {
            out.close_map = true;
            out.sounds.push(SOUND_TELEPORT);
        } else {
            let t = input.pylons[k].tile;
            out.pan = Some([t[0] as f32, t[1] as f32]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_layers::{MapIconOverlay, MapLayer};
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add(PYLON_SHEET, 110, 20);
        a.add(PYLON_OFFSCREEN, 30, 30);
        a.add(BLACK_TILE, 4, 4);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    /// Screen 800 by 600, map at the origin, scale 1: a tile `t` is at `t + (1.5, 2)`.
    fn ctx(mouse: [f32; 2]) -> MapOverlayDrawContext {
        MapOverlayDrawContext { map_position: [0.0, 0.0], map_offset: [0.0, 0.0], clipping_rect: None, map_scale: 1.0, draw_scale: 1.0, opacity: 1.0, mouse_screen: mouse, screen: [800, 600] }
    }

    fn pylon<'a>(tile: [i32; 2], kind: u8, revealed: bool, name: &'a str) -> PylonIcon<'a> {
        PylonIcon { tile, kind, revealed, name }
    }

    fn input<'a>(pylons: &'a [PylonIcon<'a>], fullscreen: bool) -> PylonsIn<'a> {
        PylonsIn { pylons, near: true, map_fullscreen: fullscreen, map_pylon_tile: None, mouse_left: false, mouse_left_release: false }
    }

    /// The hover rectangle of the pylon's sprite, as the draw computes it (the clamped one in fullscreen).
    fn hit_point(c: &MapOverlayDrawContext, tile: [i32; 2], kind: u8, fullscreen: bool) -> [f32; 2] {
        let a = assets();
        let tex = a.get(PYLON_SHEET);
        let r = if fullscreen {
            c.clamped_draw_region(tex, pylon_position(tile), pylon_frame(kind), 1.0, Alignment::CENTER, BORDER_SIZE)
        } else {
            c.unclamped_draw_region(tex, pylon_position(tile), pylon_frame(kind), 1.0, Alignment::CENTER)
        };
        [(r[0] + r[2] / 2) as f32, (r[1] + r[3] / 2) as f32]
    }

    #[test]
    fn facts_word_packs_the_five_bits_of_kind_19() {
        let click = PylonClick { index: 0, map_open: true, revealed: true, on_screen: false, click: true, listed: true };
        assert_eq!(click.facts_word(), 1 + 2 + 8 + 16);
        let overlay = PylonClick { map_open: false, on_screen: true, ..click };
        assert_eq!(overlay.facts_word(), 2 + 4 + 8 + 16);
    }

    #[test]
    fn unrevealed_pylons_are_neither_drawn_nor_hovered() {
        let a = assets();
        let list = [pylon([10, 10], 0, false, "Hidden")];
        let c = ctx(pylon_centre_mouse());
        let mut b = begun();
        let mut text = None;
        let mut out = PylonOut::default();
        draw_pylon_layer(&mut b, &a, &c, &input(&list, false), &mut text, &mut out).unwrap();
        assert_eq!(b.sprites().len(), 0);
        assert!(text.is_none());
        assert_eq!(out, PylonOut::default());
    }

    fn pylon_centre_mouse() -> [f32; 2] {
        [11.5, 12.0]
    }

    #[test]
    fn hover_sets_the_name_and_cancels_the_worm_hole_without_a_click() {
        let a = assets();
        let list = [pylon([10, 10], 0, true, "Pylon A"), pylon([50, 50], 1, true, "Pylon B")];
        let c = ctx(pylon_centre_mouse());
        let mut b = begun();
        let mut text = None;
        let mut out = PylonOut::default();
        draw_pylon_layer(&mut b, &a, &c, &input(&list, false), &mut text, &mut out).unwrap();
        assert_eq!(b.sprites().len(), 2, "both pylons are drawn");
        assert_eq!(text.as_deref(), Some("Pylon A"));
        assert!(out.cancel_worm_hole);
        assert!(out.click.is_none() && out.pan.is_none() && !out.close_map);
    }

    #[test]
    fn overlay_click_on_screen_is_the_teleport_request_with_its_facts_and_the_sound() {
        let a = assets();
        let list = [pylon([10, 10], 0, true, "Pylon A")];
        let c = ctx(pylon_centre_mouse());
        let mut b = begun();
        let mut text = None;
        let mut out = PylonOut::default();
        let mut i = input(&list, false);
        i.mouse_left = true;
        i.mouse_left_release = true;
        draw_pylon_layer(&mut b, &a, &c, &i, &mut text, &mut out).unwrap();
        let click = out.click.expect("the click");
        assert_eq!(click.index, 0);
        assert!(click.on_screen && !click.map_open && click.click && click.listed);
        assert_eq!(click.facts_word(), 30);
        assert!(out.close_map, "the teleport branch closes the map (a no-op on the overlay)");
        assert_eq!(out.sounds, vec![SOUND_TELEPORT]);
        assert!(out.mouse_left_release_clear && out.lock_mouse_left);
        assert!(out.pan.is_none());
    }

    #[test]
    fn fullscreen_off_screen_click_pans_and_does_not_teleport() {
        let a = assets();
        let list = [pylon([1000, 1000], 2, true, "Far")];
        let mouse = hit_point(&ctx([0.0, 0.0]), [1000, 1000], 2, true);
        let c = ctx(mouse);
        let mut b = begun();
        let mut text = None;
        let mut out = PylonOut::default();
        let mut i = input(&list, true);
        i.mouse_left = true;
        i.mouse_left_release = true;
        draw_pylon_layer(&mut b, &a, &c, &i, &mut text, &mut out).unwrap();
        let click = out.click.expect("the click");
        assert!(!click.on_screen && click.map_open);
        assert_eq!(out.pan, Some([1000.0, 1000.0]));
        assert!(!out.close_map && out.sounds.is_empty());
        assert!(out.mouse_left_release_clear, "the release is cleared in the pan branch too");
    }

    #[test]
    fn fullscreen_on_screen_click_closes_the_map_and_plays_the_sound() {
        let a = assets();
        // (100, 100) is well inside the 10 px clamp border; a pylon inside the border is off screen (an arrow and no teleport).
        let list = [pylon([100, 100], 0, true, "Pylon A")];
        let mouse = hit_point(&ctx([0.0, 0.0]), [100, 100], 0, true);
        let c = ctx(mouse);
        let mut b = begun();
        let mut text = None;
        let mut out = PylonOut::default();
        let mut i = input(&list, true);
        i.mouse_left = true;
        i.mouse_left_release = true;
        draw_pylon_layer(&mut b, &a, &c, &i, &mut text, &mut out).unwrap();
        let click = out.click.expect("the click");
        assert!(click.on_screen && click.map_open);
        assert!(out.close_map);
        assert_eq!(out.sounds, vec![SOUND_TELEPORT]);
        assert!(out.pan.is_none());
    }

    #[test]
    fn lines_link_the_map_pylon_to_the_other_revealed_pylons_in_fullscreen_only() {
        let a = assets();
        // The map pylon (100, 100) and a revealed one (180, 100): the centres are 80 apart (101, 102) and (181, 102), so 5 pieces of
        // each of the two lines (10). The unrevealed one (150, 150) gets no line.
        let list = [pylon([100, 100], 0, true, "A"), pylon([180, 100], 1, true, "B"), pylon([150, 150], 2, false, "C")];
        let c = ctx([-500.0, -500.0]);
        let mut i = input(&list, true);
        i.map_pylon_tile = Some([100, 100]);
        let mut b = begun();
        let mut text = None;
        let mut out = PylonOut::default();
        draw_pylon_layer(&mut b, &a, &c, &i, &mut text, &mut out).unwrap();
        assert_eq!(b.sprites().len(), 12, "10 line pieces, then the two pylons");
        assert_eq!(b.sprites()[0].rot, 0.0, "the line is horizontal");
        assert_eq!(b.sprites()[0].origin, [0.0, 2.0], "the origin is the left middle of the 4 px tile");
        assert_eq!(b.sprites()[0].dst[..2], [101.0, 102.0], "the first piece starts at the map pylon's centre (101, 102)");

        // Overlay: no lines.
        let mut b2 = begun();
        let mut out2 = PylonOut::default();
        draw_pylon_layer(&mut b2, &a, &c, &input(&list, false), &mut text, &mut out2).unwrap();
        assert_eq!(b2.sprites().len(), 2, "no lines on the overlay");
    }

    #[test]
    fn far_pylons_are_grey_at_half_and_near_ones_are_white() {
        let a = assets();
        let list = [pylon([10, 10], 0, true, "A")];
        let c = ctx([-500.0, -500.0]);
        let mut near = input(&list, false);
        near.near = true;
        let mut far = input(&list, false);
        far.near = false;
        let mut b = begun();
        let mut text = None;
        let mut out = PylonOut::default();
        draw_pylon_layer(&mut b, &a, &c, &near, &mut text, &mut out).unwrap();
        let mut b2 = begun();
        draw_pylon_layer(&mut b2, &a, &c, &far, &mut text, &mut out).unwrap();
        assert_eq!(b.sprites()[0].color[3], 1.0, "white is opaque");
        assert!(b2.sprites()[0].color[3] < 1.0, "grey at half has alpha 127 of 255 (truncated)");
    }

    #[test]
    fn the_layer_runs_through_the_overlay_and_reports_its_out_values() {
        let a = assets();
        let list = [pylon([10, 10], 0, true, "A")];
        let mut i = input(&list, false);
        i.mouse_left = true;
        i.mouse_left_release = true;
        let mut overlay = MapIconOverlay::new().add_layer(MapLayer::Pylons(i));
        let mut b = begun();
        let mut text = None;
        overlay.draw(&mut b, &a, [0.0, 0.0], [0.0, 0.0], None, 1.0, 1.0, 255, pylon_centre_mouse(), [800, 600], 0.0, &mut text).unwrap();
        assert_eq!(overlay.pylons.click.map(|c| c.index), Some(0));
        assert_eq!(text.as_deref(), Some("A"));
    }
}
