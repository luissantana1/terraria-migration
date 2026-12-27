//! The minimap and layer 16 (plan 70, 8f1d): `Main.DrawInterface_16_MapOrMinimap` (Main.cs 46767-46795), `Main.UpdateMinimapAnchors`
//! (56421-56432), the minimap branch of `Main.DrawMap` (the non-fullscreen setup 56487-56500, the style 1 branch 56673-56719, the
//! clip and the `MapRenderer.DrawMap` call 56752-56786, the icon and overlay calls 56787-56958 for `!mapFullscreen`), and
//! `MapRenderer.DrawMap` (MapRenderer.cs 393-462, the tile pieces).
//!
//! Order, as vanilla: `mH = 0`; return when the map is disabled (no clamp then); when not fullscreen and style 1, `mH = 256` and
//! `DrawMap` (which returns when the map is not ready); the zoom reset is the caller's; then `mH` is clamped to
//! `screenHeight - RecommendedEquipmentAreaPushUp`. The `mH` value is the equipment layout's `map_push`.
//!
//! Inside the minimap: the anchors, the clamped scale and alpha, the mouse scaled by `1 / MapScale` (vanilla writes the scaled
//! `Main.mouseX`/`mouseY` and later code reads them: the out value `mouse`), the frame's background (`DrawTo`), the tile pieces,
//! the overlay layers (`MapIcons`, 8f1b), the minimap's NPC heads (`DrawNPCMapIcons2`), the players (`DrawPlayerMapIcon_CanBeSeen`
//! loop with heads and death markers), and the frame's foreground. The death text (`Game.PlayerDeathTime`) is the caller's, given as
//! a function of the player index.
//!
//! Caller inputs: the map texture (`map`, a texture whose pixel `(x, y)` is tile `(x, y)`, of the size of the world in tiles; `None`
//! draws no tiles, as a fixture), the screen and the real screen size, the screen position, `MapScale`, the mouse (raw and screen),
//! the client settings (`mapEnabled`, `mapReady`, `mapStyle`, `mapFullscreen`, `mapMinimapScale`, `mapMinimapAlpha`, the frame
//! name), the player and NPC icon lists, the head textures, and the overlay layers (`MapIcons`, built by the caller).
//!
//! The misc icons (`DrawMiscMapIcons`, 8f2b) and the revenge markers (`map_revenge.rs`, decision 6) are drawn after the overlay
//! layers, with the clip of the minimap, and the revenge hover clears the text when no death text is shown (vanilla's order).
//!
//! Not here: `DebugMapOverlays` (43 lines, decision 7), the fullscreen
//! and style 2 paths (8f2d, 8f2e), the `Begin`/`End` sequence and the matrices of vanilla (the caller opens the batch in the
//! space of `transformMatrix2`, scaled by `MapScale`), and `MapRenderer.CheckMapTargets` (8f3a6). See the status in plan 70.

use trs_render::SpriteSampler;
use trs_render::ui::{UiBatch, UiError};

use crate::draw::{Assets, Tex};
use crate::map_icons::{draw_minimap_players, draw_misc_map_icons, draw_npc_icons2, HeadContext, IconPlace, MapHeads, MinimapPlayersIn, MiscIcons, NpcIcon, NpcMinimapIn, PlayerIcon};
use crate::map_revenge::{draw_revenge_markers, revenge_hover_out, MoneyHover, RevengeIcon};
use crate::map_layers::MapIconOverlay;
use crate::map_pylons::PylonOut;
use crate::map_overlay::cs_int;
use crate::minimap_frame::{self, MinimapButtonState, MinimapIn, MinimapOut};

/// `Main.DrawMap` minimap size: `miniMapWidth = miniMapHeight = 240`.
pub const MINIMAP_SIZE: i32 = 240;
/// `MapRenderer.textureMaxWidth` and `textureMaxHeight` (MapRenderer.cs 62-63): the pieces of the map texture.
pub const TEXTURE_MAX_WIDTH: i32 = 2000;
pub const TEXTURE_MAX_HEIGHT: i32 = 1800;
/// `Main.mapStyle` of the minimap.
pub const MAP_STYLE_MINIMAP: i32 = 1;
/// `mH` of the minimap (`DrawInterface_16_MapOrMinimap`, 46776).
pub const MH_MINIMAP: i32 = 256;

/// `UpdateMinimapAnchors` (56421-56432): the distance of the minimap from the right edge (`52 + (int)(240 * MapScale)`) and from
/// the top (90). The other two assignments of the method are overwritten and not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchors {
    pub towards_left: i32,
    pub towards_bottom: i32,
}

pub fn anchors(map_scale: f32) -> Anchors {
    Anchors { towards_left: 52 + cs_int(240.0 * map_scale), towards_bottom: 90 }
}

/// The clamps of the minimap's scale (0.2 to 3) and alpha (0.01 to 1), in vanilla's order.
pub fn clamp_minimap(scale: f32, alpha: f32) -> (f32, f32) {
    let mut s = scale;
    if s < 0.2 {
        s = 0.2;
    }
    if s > 3.0 {
        s = 3.0;
    }
    let mut a = alpha;
    if a < 0.01 {
        a = 0.01;
    }
    if a > 1.0 {
        a = 1.0;
    }
    (s, a)
}

/// `(byte)(255f * alpha)` after the clamp (`cs_int`, then the low byte; the values are in 2 to 255).
pub fn alpha_byte(alpha: f32) -> u8 {
    cs_int(255.0 * alpha) as u8
}

/// The most pieces of the map (plan 72, 10a.9 item 2): 8400 by 2400 tiles is 5 columns by 2 rows.
pub const MAP_PIECE_SLOTS: usize = 16;

/// The map's pieces for the full-map and view layers (vanilla draws one `TextureAssets.Map`; the client holds the pieces of
/// `TEXTURE_MAX_WIDTH` by `TEXTURE_MAX_HEIGHT` texels). `tex[j * cols + i]` is the texture of column `i`, row `j`, `None` when the
/// client has not put it on the renderer. `Copy`, so the layers' inputs keep their derives.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct MapPieces {
    pub cols: i32,
    pub rows: i32,
    pub tex: [Option<Tex>; MAP_PIECE_SLOTS],
}

impl MapPieces {
    /// One whole texture as the only piece (the tests' map).
    pub fn single(tex: Tex) -> Self {
        let mut tex_slots = [None; MAP_PIECE_SLOTS];
        tex_slots[0] = Some(tex);
        MapPieces { cols: 1, rows: 1, tex: tex_slots }
    }

    /// The texture of column `i`, row `j` (`None` outside the grid or when it is not on the client).
    pub fn get(&self, i: i32, j: i32) -> Option<Tex> {
        if i < 0 || j < 0 || i >= self.cols || j >= self.rows {
            return None;
        }
        self.tex[(j * self.cols + i) as usize]
    }
}

/// One tile piece of `MapRenderer.DrawMap`: the source rectangle in the map texture and the screen position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapPiece {
    pub src: [i32; 4],
    pub pos: [f32; 2],
}

/// `MapRenderer.DrawMap` (MapRenderer.cs 393-462): the pieces of the map that fall in the rectangle `[minSizeX, maxSizeX]` by
/// `[minSizeY, maxSizeY]` (the parameters as vanilla names them: `maxSizeX` and `maxSizeY` are the far edges of the visible
/// rectangle, and the piece's width is clipped to them). The pieces are 2000 by 1800 tiles; `max_tiles` is `Main.maxTilesX`,
/// `Main.maxTilesY`. The sources are in the whole map texture (piece `(i, j)` starts at `(i * 2000, j * 1800)`).
///
/// Quirk kept: vanilla computes the piece position, then overwrites its x with the running `num4`, which starts at `x` and grows by
/// each column's width (`num5`), set on each row that is drawn.
#[allow(clippy::too_many_arguments)]
pub fn map_pieces(x: f32, y: f32, min_size_x: f32, max_size_x: f32, min_size_y: f32, max_size_y: f32, x_off: f32, y_off: f32, scale: f32, max_tiles: [i32; 2]) -> Vec<MapPiece> {
    let w = TEXTURE_MAX_WIDTH;
    let h = TEXTURE_MAX_HEIGHT;
    let num = max_tiles[1] / h;
    let num3 = h as f32 * scale;
    let mut num4 = x;
    let mut num5 = 0.0f32;
    let mut out = Vec::new();
    for i in 0..=4 {
        if (((i + 1) * w) as f32) <= min_size_x || ((i * w) as f32) >= min_size_x + max_size_x {
            continue;
        }
        for j in 0..=num {
            if (((j + 1) * h) as f32) > min_size_y && ((j * h) as f32) < min_size_y + max_size_y {
                let mut num7 = y + cs_int(j as f32 * num3) as f32;
                let num8 = (i * w) as f32;
                let num9 = (j * h) as f32;
                let mut num10 = 0.0f32;
                let mut num11 = 0.0f32;
                if num8 < min_size_x {
                    num10 = min_size_x - num8;
                }
                if num9 < min_size_y {
                    num11 = min_size_y - num9;
                    num7 = y;
                } else {
                    num7 -= min_size_y * scale;
                }
                // Vanilla's x is the running num4 (the x of the piece above, set to the column's width by num5); its earlier
                // assignment of num6 is overwritten before it is read, so it is not kept here.
                let num6 = num4;
                let mut num12 = w as f32;
                let mut num13 = h as f32;
                let num14 = ((i + 1) * w) as f32;
                let num15 = ((j + 1) * h) as f32;
                if num14 >= max_size_x {
                    num12 -= num14 - max_size_x;
                }
                if num15 >= max_size_y {
                    num13 -= num15 - max_size_y;
                }
                if num12 > num10 {
                    let (sx, sy) = (cs_int(num10), cs_int(num11));
                    let src = [i * w + sx, j * h + sy, cs_int(num12) - sx, cs_int(num13) - sy];
                    out.push(MapPiece { src, pos: [num6 + x_off, num7 + y_off] });
                }
                num5 = (cs_int(num12) - cs_int(num10)) as f32 * scale;
            }
            if j == num {
                num4 += num5;
            }
        }
    }
    out
}

/// The per-frame inputs of layer 16 (the client settings, the screen, the mouse and the map texture).
#[derive(Clone, Copy)]
pub struct MinimapLayerIn<'a> {
    /// `Main.mapEnabled`, `Main.mapReady`.
    pub map_enabled: bool,
    pub map_ready: bool,
    /// `Main.mapStyle`, `Main.mapFullscreen`.
    pub map_style: i32,
    pub fullscreen: bool,
    /// `Main.MapScale` (the UI zoom of the map).
    pub map_scale: f32,
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen: [i32; 2],
    /// `PlayerInput.RealScreenWidth`, `RealScreenHeight`.
    pub real_screen: [i32; 2],
    /// `Main.screenPosition`.
    pub screen_position: [f32; 2],
    /// `Main.maxTilesX`, `Main.maxTilesY`.
    pub max_tiles: [i32; 2],
    /// `Main.mouseX`, `Main.mouseY` before the minimap scales them, and `Main.MouseScreen` for the overlay.
    pub mouse: [i32; 2],
    pub mouse_screen: [f32; 2],
    /// `Main.mapMinimapScale`, `Main.mapMinimapAlpha` (client settings; the clamp is applied here).
    pub map_minimap_scale: f32,
    pub map_minimap_alpha: f32,
    /// `RecommendedEquipmentAreaPushUp` (600, or 610 plus 30 per the setting when an accessory can be shown).
    pub push_up: i32,
    /// The map's pieces (`None` draws no tiles): the texture of piece `(column, row)` of vanilla's `TextureMaxWidth` by
    /// `TextureMaxHeight` grid, `None` when that piece is not on the client (plan 72, 10a.9 item 1).
    pub map: Option<&'a dyn Fn(i32, i32) -> Option<Tex>>,
    /// `MinimapFrame` (the frame name; an unknown name falls back to the first frame).
    pub frame: &'a str,
    /// `LocalPlayer.controlTorch`, `Main.mouseLeft`, `Main.mouseLeftRelease`, `PlayerInput.IgnoreMouseInterface`.
    pub control_torch: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ignore_mouse_interface: bool,
    /// The clock in seconds (the overlay's pings).
    pub now: f64,
    /// The misc icons (`DrawMiscMapIcons`, 8f2b): the potion of return's portals and the last golf ball.
    pub misc: MiscIcons<'a>,
    /// The NPC revenge markers of the v58 list, in list order (`NPC.RevengeManager`, part c).
    pub revenge: &'a [RevengeIcon],
}

/// What layer 16 produces: `mH` (the equipment layout's push), the minimap's clamped scale and alpha (the caller stores them), the
/// mouse as the minimap left it (scaled), the anchors (when the minimap ran), the frame's out values, and the hover text.
#[derive(Clone, Debug, PartialEq)]
pub struct MinimapLayerOut {
    pub map_push: i32,
    pub map_minimap_scale: f32,
    pub map_minimap_alpha: f32,
    pub mouse: [i32; 2],
    pub anchors: Option<Anchors>,
    pub minimap: Option<MinimapOut>,
    pub text: Option<String>,
    /// The pylon layer's out values (8f2f): the click for kind 19, the pan, the sound (the pylons' close is the caller's).
    pub pylon: PylonOut,
    /// The revenge marker under the mouse: the coins row to draw (`UseMouseOver`, the caller's fonts); the text is cleared.
    pub revenge_money: Option<MoneyHover>,
}

/// `DrawInterface_16_MapOrMinimap` (Main.cs 46767-46795) with the minimap branch of `DrawMap`. The caller opens and closes the batch
/// (`PlayerInput.SetZoom_UI()` is the caller's, after this call). `death_text` gives the death-time text of a player whose marker
/// is under the mouse (`Game.PlayerDeathTime`).
#[allow(clippy::too_many_arguments)]
pub fn draw_map_layer(
    batch: &mut UiBatch,
    assets: &Assets,
    input: &MinimapLayerIn,
    heads: &dyn MapHeads,
    ctx: &HeadContext,
    players: &[PlayerIcon],
    npcs: &[NpcIcon],
    icons: Option<&mut MapIconOverlay>,
    frame_state: &mut MinimapButtonState,
    death_text: &dyn Fn(usize) -> String,
) -> Result<MinimapLayerOut, UiError> {
    let mut out = MinimapLayerOut {
        map_push: 0,
        map_minimap_scale: input.map_minimap_scale,
        map_minimap_alpha: input.map_minimap_alpha,
        mouse: input.mouse,
        anchors: None,
        minimap: None,
        text: None,
        pylon: PylonOut::default(),
        revenge_money: None,
    };
    if !input.map_enabled {
        // vanilla returns before the clamp, so mH stays 0.
        return Ok(out);
    }
    if !input.fullscreen && input.map_style == MAP_STYLE_MINIMAP {
        out.map_push = MH_MINIMAP;
        draw_minimap(batch, assets, input, heads, ctx, players, npcs, icons, frame_state, death_text, &mut out)?;
    }
    if out.map_push + input.push_up > input.screen[1] {
        out.map_push = input.screen[1] - input.push_up;
    }
    Ok(out)
}

/// The minimap branch of `DrawMap` (the `mapStyle == 1` and `!mapFullscreen` parts). Returns when the map is not ready.
#[allow(clippy::too_many_arguments)]
fn draw_minimap(
    batch: &mut UiBatch,
    assets: &Assets,
    input: &MinimapLayerIn,
    heads: &dyn MapHeads,
    ctx: &HeadContext,
    players: &[PlayerIcon],
    npcs: &[NpcIcon],
    icons: Option<&mut MapIconOverlay>,
    frame_state: &mut MinimapButtonState,
    death_text: &dyn Fn(usize) -> String,
    out: &mut MinimapLayerOut,
) -> Result<(), UiError> {
    if !input.map_ready {
        return Ok(());
    }
    let map_scale = input.map_scale;
    let num16 = 1.0 / map_scale;
    let an = anchors(map_scale);
    out.anchors = Some(an);
    let mini_x = cs_int((input.screen[0] - an.towards_left) as f32 * num16);
    let mini_y = cs_int(an.towards_bottom as f32 * num16);
    let mouse = [cs_int(input.mouse[0] as f32 * num16), cs_int(input.mouse[1] as f32 * num16)];
    out.mouse = mouse;
    let (scale, alpha) = clamp_minimap(input.map_minimap_scale, input.map_minimap_alpha);
    // vanilla writes the clamped values back to Main.mapMinimapScale and mapMinimapAlpha here.
    out.map_minimap_scale = scale;
    out.map_minimap_alpha = alpha;
    let b = alpha_byte(alpha);
    let num5 = scale;
    let num = mini_x as f32;
    let num2 = mini_y as f32;
    let num3 = num;
    let num4 = num2;

    // The screen position within a tile: the fractional part of the centre (`num10`, `num11`) and the tile centre (`num12`, `num13`).
    let [rw, rh] = input.real_screen;
    let sp = input.screen_position;
    let half_w = (rw / 2) as f32;
    let half_h = (rh / 2) as f32;
    let num31 = (sp[0] + half_w) / 16.0;
    let num32 = (sp[1] + half_h) / 16.0;
    let num10 = (0.0 - (num31 - cs_int((sp[0] + half_w) / 16.0) as f32)) * num5;
    let num11 = (0.0 - (num32 - cs_int((sp[1] + half_h) / 16.0) as f32)) * num5;
    let num14 = MINIMAP_SIZE as f32 / num5;
    let num15 = MINIMAP_SIZE as f32 / num5;
    let num12 = cs_int(num31) as f32 - num14 / 2.0;
    let num13 = cs_int(num32) as f32 - num15 / 2.0;

    // DrawTo: the frame at (miniMapX - 6 + 10, miniMapY - 6 + 10), the background drawn; the clicks are out values.
    let frame_pos = [(num3 - 6.0) + 10.0, (num4 - 6.0) + 10.0];
    let mo = minimap_frame::draw_to(
        batch,
        assets,
        &MinimapIn {
            active_frame: input.frame,
            position: frame_pos,
            mouse,
            mouse_left: input.mouse_left,
            mouse_left_release: input.mouse_left_release,
            ignore_mouse_interface: input.ignore_mouse_interface,
            control_torch: input.control_torch,
            map_minimap_scale: scale,
            map_minimap_alpha: alpha,
        },
        frame_state,
    )?;
    // A click on a zoom button writes the new scale for the next frame (this frame used `scale`).
    if let Some(s) = mo.map_minimap_scale {
        out.map_minimap_scale = s;
    }
    out.minimap = Some(mo);

    // The clip of the map to the minimap: the edges move by the tile centre's offset when the view is past the start.
    let mut x = num;
    let mut y = num2;
    let mut num6 = 10.0f32;
    let mut num7 = 10.0f32;
    let mut num8 = (input.max_tiles[0] - 10) as f32;
    let mut num9 = (input.max_tiles[1] - 19) as f32;
    if num12 < num6 {
        x -= (num12 - num6) * num5;
    }
    if num13 < num7 {
        y -= (num13 - num7) * num5;
    }
    let num14b = num14 + num12;
    let num15b = num15 + num13;
    if num12 > num6 {
        num6 = num12;
    }
    if num13 > num7 {
        num7 = num13;
    }
    if num14b < num8 {
        num8 = num14b;
    }
    if num15b < num9 {
        num9 = num15b;
    }

    if let Some(piece_tex) = input.map {
        for p in map_pieces(x, y, num6, num8, num7, num9, num10, num11, num5, input.max_tiles) {
            // `src` is in world texels; the piece of column `i` and row `j` starts at `i * TEXTURE_MAX_WIDTH`, `j * TEXTURE_MAX_HEIGHT`
            // (the piece's own x is below its width: `map_pieces` takes `sx` under one piece's width).
            let (i, j) = (p.src[0] / TEXTURE_MAX_WIDTH, p.src[1] / TEXTURE_MAX_HEIGHT);
            if let Some(tex) = piece_tex(i, j) {
                let local = [p.src[0] - i * TEXTURE_MAX_WIDTH, p.src[1] - j * TEXTURE_MAX_HEIGHT, p.src[2], p.src[3]];
                batch.draw_at(tex.id, tex.size, Some(local), p.pos, [b, b, b, b], 0.0, [0.0, 0.0], [num5, num5], 0, 0.0)?;
            }
        }
    }

    // The icons: the overlay (MapIcons), the NPC heads, the players; the frame's foreground last.
    let num48 = {
        let v = (num5 * 0.25 * 2.0 + 1.0) / 3.0;
        if v > 1.0 {
            1.0
        } else {
            v
        }
    };
    let rect = [mini_x, mini_y, MINIMAP_SIZE, MINIMAP_SIZE];
    // Main.cs 56784: smoothed above the map's own size, and the heads always (56882).
    if num5 > 1.0 {
        batch.set_sampler(SpriteSampler::Linear)?;
    }
    if let Some(icons) = icons {
        icons.draw(batch, assets, [num12, num13], [num3 + num10, num4 + num11], Some(rect), num5, num48, b as i32, input.mouse_screen, input.screen, input.now, &mut out.text)?;
        out.pylon = icons.pylons.clone();
    }
    // vanilla: the revenge markers (56798-style: `DrawMapIcons` at 56879), then DrawMiscMapIcons (56880), before DrawNPCMapIcons2.
    let misc_place = IconPlace { top_left: [num12, num13], offset: [num3 + num10, num4 + num11], map_scale: num5, draw_scale: num48, rect: Some(rect), mouse: input.mouse_screen };
    let revenge_hit = draw_revenge_markers(batch, assets, input.revenge, &misc_place)?;
    draw_misc_map_icons(batch, assets, &input.misc, &misc_place, &mut out.text)?;
    let m = NpcMinimapIn { x2: num3, y2: num4, scale: num5, alpha: b, x_off: num10, y_off: num11, left: num12, top: num13, head_scale: num48, rect };
    batch.set_sampler(SpriteSampler::Linear)?;
    draw_npc_icons2(batch, heads, npcs, mouse, &m, &mut out.text)?;
    let players_in = MinimapPlayersIn { top_left: [num12, num13], scale: num5, base: [num3, num4], pan: [num10, num11], rect, head_scale: num48, alpha: b };
    if let Some(j) = draw_minimap_players(batch, assets, heads, ctx, players, mouse, &players_in, &mut out.text)? {
        out.text = Some(death_text(j));
    } else if let Some(money) = revenge_hover_out(input.revenge, revenge_hit, input.mouse_screen, 1.0) {
        // vanilla: `revengeMarker?.UseMouseOver(spriteBatch, ref text)` (drawScale 1) clears the text and draws the coins row.
        out.text = None;
        out.revenge_money = Some(money);
    }
    batch.set_sampler(SpriteSampler::Point)?;
    minimap_frame::draw_foreground(batch, assets, input.frame, frame_pos, frame_state)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, TextureId};

    struct NoHeads;

    impl MapHeads for NoHeads {
        fn town_head(&self, _h: i32) -> Option<crate::map_icons::MapHeadTex> {
            None
        }
        fn boss_head(&self, _h: i32) -> Option<crate::map_icons::MapHeadTex> {
            None
        }
        fn player_head(&self, _p: usize, _b: [u8; 4]) -> Option<Tex> {
            None
        }
    }

    const COLOURS: [[u8; 4]; 6] = [[0, 0, 0, 255]; 6];

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add("Images/MagicPixel", 1, 1);
        a.add(&minimap_frame::frame_asset("Default"), 200, 250);
        a.add(&minimap_frame::button_asset("Default", minimap_frame::ButtonId::ZoomIn), 20, 20);
        a.add(&minimap_frame::button_asset("Default", minimap_frame::ButtonId::ZoomOut), 20, 20);
        a.add(&minimap_frame::button_asset("Default", minimap_frame::ButtonId::Reset), 20, 20);
        a.add(crate::map_icons::MAP_DEATH, 14, 14);
        a
    }

    fn input() -> MinimapLayerIn<'static> {
        MinimapLayerIn {
            map_enabled: true,
            map_ready: true,
            map_style: 1,
            fullscreen: false,
            map_scale: 1.0,
            screen: [1280, 720],
            real_screen: [1280, 720],
            screen_position: [0.0, 0.0],
            max_tiles: [4200, 1200],
            mouse: [-500, -500],
            mouse_screen: [-500.0, -500.0],
            map_minimap_scale: 1.0,
            map_minimap_alpha: 1.0,
            push_up: 600,
            map: None,
            frame: "Default",
            control_torch: false,
            mouse_left: false,
            mouse_left_release: false,
            ignore_mouse_interface: false,
            now: 0.0,
            misc: MiscIcons::default(),
            revenge: &[],
        }
    }

    fn run(inp: &MinimapLayerIn, colours: &[[u8; 4]; 6]) -> (UiBatch, MinimapLayerOut) {
        let a = assets();
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let ctx = HeadContext { local: 0, net_mode: 0, team_colors: colours };
        let mut st = MinimapButtonState::default();
        let death = |_: usize| String::new();
        let out = draw_map_layer(&mut b, &a, inp, &NoHeads, &ctx, &[], &[], None, &mut st, &death).unwrap();
        (b, out)
    }

    #[test]
    fn anchors_follow_the_scale() {
        assert_eq!(anchors(1.0), Anchors { towards_left: 292, towards_bottom: 90 });
        assert_eq!(anchors(0.5), Anchors { towards_left: 172, towards_bottom: 90 });
    }

    #[test]
    fn map_height_is_256_and_clamped_to_the_screen_above_the_equipment() {
        // 1280 by 720: 256 + 600 is past 720, so mH = 720 - 600 = 120.
        let (_, out) = run(&input(), &COLOURS);
        assert_eq!(out.map_push, 120);
        // 1080: 256 + 600 fits, so mH stays 256.
        let mut tall = input();
        tall.screen = [1280, 1080];
        let (_, out) = run(&tall, &COLOURS);
        assert_eq!(out.map_push, 256);
    }

    #[test]
    fn disabled_map_has_mh_zero_and_no_clamp() {
        let mut off = input();
        off.map_enabled = false;
        let (b, out) = run(&off, &COLOURS);
        assert_eq!(out.map_push, 0);
        assert!(b.sprites().is_empty());
        assert!(out.anchors.is_none());
    }

    #[test]
    fn overlay_style_and_fullscreen_leave_mh_zero_before_the_clamp() {
        let mut overlay = input();
        overlay.map_style = 2;
        let (_, out) = run(&overlay, &COLOURS);
        assert_eq!(out.map_push, 0, "0 + 600 is not past 720, so no clamp");
        let mut full = input();
        full.fullscreen = true;
        let (_, out) = run(&full, &COLOURS);
        assert_eq!(out.map_push, 0);
    }

    #[test]
    fn the_background_is_drawn_at_the_frame_position_minus_six() {
        let (b, out) = run(&input(), &COLOURS);
        // Minimap x = 1280 - 292 = 988; the frame is drawn at 988 + 4 = 992; the background at 992 - 6 = 986, 244 wide.
        let rect_call = b.calls().iter().find_map(|c| match c {
            UiCall::Texture { dst: trs_render::ui::Dst::Rect(r), .. } => Some(*r),
            _ => None,
        });
        assert_eq!(rect_call, Some([986, 88, 244, 244]));
        assert_eq!(out.anchors, Some(Anchors { towards_left: 292, towards_bottom: 90 }));
    }

    #[test]
    fn the_mouse_is_scaled_by_the_inverse_of_the_map_scale() {
        let mut inp = input();
        inp.map_scale = 2.0;
        inp.mouse = [640, 360];
        let (_, out) = run(&inp, &COLOURS);
        assert_eq!(out.mouse, [320, 180]);
        assert_eq!(out.anchors, Some(Anchors { towards_left: 52 + 480, towards_bottom: 90 }));
    }

    #[test]
    fn the_scale_and_alpha_are_clamped_and_written_back() {
        let mut inp = input();
        inp.map_minimap_scale = 9.0;
        inp.map_minimap_alpha = 0.0;
        let (_, out) = run(&inp, &COLOURS);
        assert_eq!(out.map_minimap_scale, 3.0);
        assert_eq!(out.map_minimap_alpha, 0.01);
        assert_eq!(alpha_byte(0.5), 127);
    }

    #[test]
    fn tile_pieces_cover_the_visible_rectangle_once() {
        // Visible x 0..100, y 0..100 on a 4200 by 1200 map: one piece, cut to 100 by 100 from the origin.
        let p = map_pieces(0.0, 0.0, 0.0, 100.0, 0.0, 100.0, 0.0, 0.0, 1.0, [4200, 1200]);
        assert_eq!(p, vec![MapPiece { src: [0, 0, 100, 100], pos: [0.0, 0.0] }]);
    }

    #[test]
    fn tile_pieces_split_at_the_texture_edge() {
        // Visible x 1990..2010 (edge), so the piece 0 gives 10 columns from 1990, and piece 1 the next 10 from 2000.
        let p = map_pieces(0.0, 0.0, 1990.0, 2010.0, 0.0, 100.0, 0.0, 0.0, 1.0, [4200, 1200]);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].src, [1990, 0, 10, 100]);
        assert_eq!(p[1].src, [2000, 0, 10, 100]);
        // The second piece starts where the first ends: 10 columns at scale 1.
        assert_eq!(p[1].pos, [10.0, 0.0]);
    }

    #[test]
    fn the_map_texture_adds_its_pieces_when_given() {
        let mut inp = input();
        // The piece of column 0, row 0 is texture 5 (the world is 4200 by 1200: three columns, one row, Main.cs 56433 block).
        let piece = |i: i32, j: i32| if (i, j) == (0, 0) { Some(Tex { id: TextureId(5), size: [2000, 1200] }) } else { None };
        inp.map = Some(&piece);
        let (b, _) = run(&inp, &COLOURS);
        let tiles = b.calls().iter().filter(|c| matches!(c, UiCall::Texture { texture: TextureId(5), .. })).count();
        assert!(tiles >= 1, "the map is drawn when its texture is given");
    }

    #[test]
    fn map_pieces_is_the_grid_of_its_columns_and_rows() {
        // Plan 72, 10a.9 item 2: 8400 by 2400 tiles is 5 by 2 pieces; a piece outside the grid, or not on the client, is None.
        let t = |id: u32| Tex { id: TextureId(id), size: [2000, 1800] };
        let mut p = MapPieces { cols: 5, rows: 2, tex: [None; MAP_PIECE_SLOTS] };
        p.tex[1 * 5 + 3] = Some(t(9));
        assert_eq!(p.get(3, 1), Some(t(9)));
        assert_eq!(p.get(2, 1), None, "not on the client");
        assert_eq!(p.get(5, 0), None, "outside the columns");
        assert_eq!(p.get(0, 2), None, "outside the rows");
        assert_eq!(p.get(-1, 0), None);
        assert_eq!(MapPieces::single(t(4)).get(0, 0), Some(t(4)));
    }
}
