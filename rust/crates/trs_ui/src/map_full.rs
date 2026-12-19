//! The full-map layers (plan 70, 8f2e): the style 2 (overlay) branch of `Main.DrawMap` (Main.cs 56720-56751, and its icon pass for
//! `!mapFullscreen` 56787-56830 and 56830-56870), the fullscreen layers (56959-57227: the tile hover, the NPC and player heads
//! with their hover and the unity (team teleport) hover, the death markers, the overlay icons, the worm-hole close 57184-57190, the
//! close button 57218 and its cursor), the end of `DrawMap` (57228-57261: the post-fullscreen hook and the mouse text), and the
//! `Main.Draw` callers at Main.cs 63515-63550 (fullscreen) and 63599-63603 (style 2), plus the unity reset at 63551.
//!
//! The misc icons (`DrawMiscMapIcons`, 8f2b) are drawn in both branches, in vanilla's order (`FullData::misc`).
//!
//! The NPC revenge markers (`NPC.RevengeManager.DrawMapIcons` and `UseMouseOver`, decision 6) are drawn from `map_revenge.rs`.
//! Left out (named in the status): `DrawDebugMapOverlays` (decision 7), the debug tile description (`UIWorldGenDebug`, Right Shift), the
//! pylon layer (8f2f), the chest names and the tile type names (the `tile_text` closure: the tile table is 8f3a2, the chest names
//! 8f2b), and the batch and matrix sequence of vanilla (the caller's). The map texture is a caller input (`FullMapIn::map`).
//!
//! Client-kept state: `FullMapState` (`unityMouseOver`, the only new value); `MapViewState` (8f2d) is updated in place by the
//! close paths (`close_fullscreen`, the one write of the close, as in 8f2d). Every other write and every out event (the sounds,
//! the unity teleport, `mouseLeftRelease = false`, `cancelWormHole = false`, the cursor, the hook) is returned in `MapFullOut`.
//!
//! Order of the calls per frame (the caller's): `map_view::draw_map_view` (the fullscreen block, 8f2d), then `draw_full_map`
//! (this part), then the mouse text (`MapFullOut::text`). `minimap::draw_map_layer` is layer 16's own (8f1d) and runs for style 1.
//!
//! Float rules: C# `float` in `f32`, `(int)` through `cs_int`. The head scale for the overlay is `(num5 * 0.2 * 2 + 1) / 3`, at most
//! 1, times `UIScale`; the fullscreen head scale is `UIScale`.

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{Assets, Tex};
use crate::map_icons::{draw_misc_map_icons, draw_npc_icons, draw_npc_icons3, draw_player_death_marker, head_borders_colour, player_can_be_seen, HeadContext, IconPlace, MapHeads, MiscIcons, NpcIcon, PlayerIcon};
use crate::map_layers::MapIconOverlay;
use crate::map_overlay::cs_int;
use crate::map_pylons::PylonOut;
use crate::map_revenge::{draw_revenge_markers, revenge_hover_out, MoneyHover, RevengeIcon};
use crate::map_view::{close_fullscreen, icon_asset, map_origin, MapViewState};
use crate::minimap::{alpha_byte, map_pieces, TEXTURE_MAX_HEIGHT, TEXTURE_MAX_WIDTH};

/// `Main.mapStyle == 2`: the overlay style (the style 1 minimap is 8f1d).
pub const MAP_STYLE_OVERLAY: i32 = 2;
/// `PlaySound(10)`: the close button.
pub const SOUND_CLOSE: u16 = 10;
/// `PlaySound(12)`: the unity hover (on entering only).
pub const SOUND_UNITY: u16 = 12;
/// `Main.OurFavoriteColor` (255, 231, 69): the border of the unity hover's head.
pub const OUR_FAVORITE_COLOUR: [u8; 4] = [255, 231, 69, 255];
/// The close button: `x = 10`, `y = screenHeight - 40` (minus 15 with the frame rate shown), 32 by 30, both ends included.
pub const CLOSE_X: i32 = 10;
pub const CLOSE_W: i32 = 32;
pub const CLOSE_H: i32 = 30;
/// The tile hover shows a tile only when its light is above 40 (`Map[x, y].Light > 40`).
pub const HOVER_LIGHT: u8 = 40;

/// The client-kept value of the full map: `unityMouseOver` (true while the mouse is on a unity hover; set by the hover, cleared at
/// the end of the fullscreen draw and by the non-fullscreen draw of `Main.Draw`, 63551).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FullMapState {
    pub unity_mouse_over: bool,
}

/// How the fullscreen map was closed this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseBy {
    /// The unity (team) teleport click, 57184-57190.
    WormHole,
    /// The close button, 57218.
    Button,
    /// The on-screen click on a pylon (8f2f): `mapFullscreen = false` in `TeleportPylonsMapLayer.Draw`; the teleport is the kind 19 request.
    Pylon,
}

/// The caller's per-frame inputs of the full map (the client settings, the screen, the mouse and the map texture).
#[derive(Clone, Copy, Debug)]
pub struct FullMapIn {
    /// `Main.mapEnabled` and `Main.mapReady`: `DrawMap` returns when either is false.
    pub enabled: bool,
    pub ready: bool,
    /// `Main.mapStyle`.
    pub map_style: i32,
    /// `Main.mapOverlayScale` and `mapOverlayAlpha` (client settings; the clamped values are written back in the out value).
    pub overlay_scale: f32,
    pub overlay_alpha: f32,
    /// `GameViewMatrix.RenderZoom.X` (the overlay scale's ceiling is `16 * RenderZoom.X`).
    pub render_zoom_x: f32,
    /// `Main.screenPosition`, `screenWidth` and `screenHeight`.
    pub screen_position: [f32; 2],
    pub screen: [i32; 2],
    /// `Main.maxTilesX` and `maxTilesY`.
    pub max_tiles: [i32; 2],
    /// `TextureAssets.Map` (the caller's world map, in pieces); `None` draws no tiles.
    pub map: Option<crate::minimap::MapPieces>,
    /// `Main.mouseX` and `mouseY` (raw), and `Main.MouseScreen`.
    pub mouse: [i32; 2],
    pub mouse_screen: [f32; 2],
    /// `Main.mouseLeft`; `Main.mouseLeftRelease` (the press frame in vanilla's naming).
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `Main.UIScale`.
    pub ui_scale: f32,
    /// The clock in seconds (the overlay's pings).
    pub now: f64,
    /// `LocalPlayer.HasUnityPotion()`.
    pub unity_potion: bool,
    /// `Main.cancelWormHole` (read here, reset by the part, as vanilla does).
    pub cancel_worm_hole: bool,
    /// `Main.showFrameRate` (the close button is 15 px higher).
    pub show_frame_rate: bool,
    /// `UIWorldGenDebug.IsActive` (vanilla then draws no close button).
    pub world_gen_debug: bool,
    /// `Main.gameMenu` and `InGameUI.IsVisible` (the cursor is drawn when both are off).
    pub game_menu: bool,
    pub in_game_ui_visible: bool,
}

/// The caller's per-frame data of the icons: the heads, the players and the NPCs, and the closures for the values the port does not
/// have yet (the tile light, the tile names, the death and teleport texts).
pub struct FullData<'a> {
    pub heads: &'a dyn MapHeads,
    /// The local slot, the net mode and the team colours.
    pub ctx: HeadContext<'a>,
    /// One per slot (`Main.player`, 255 slots in vanilla).
    pub players: &'a [PlayerIcon],
    /// `Player.position.Y` per slot (the overlay's player head and death use the raw Y, not the map centre).
    pub raw_y: &'a [f32],
    pub npcs: &'a [NpcIcon],
    /// `Map[x, y].Light` (the copy of 8f3a5; the caller's). Called only inside the world bounds.
    pub light: &'a dyn Fn(i32, i32) -> u8,
    /// The hover text of a revealed tile (the vanilla type rules, 8f3a2 and the chest names of 8f2b). `None` keeps the text.
    pub tile_text: &'a dyn Fn(i32, i32) -> Option<String>,
    /// `Game.PlayerDeathTime` of a player (localised by the caller).
    pub death_text: &'a dyn Fn(usize) -> String,
    /// `Game.TeleportTo` of a player (localised by the caller).
    pub teleport_text: &'a dyn Fn(&str) -> String,
    /// The misc icons (8f2b): the potion of return's portals and the last golf ball.
    pub misc: MiscIcons<'a>,
    /// The NPC revenge markers of the v58 list, in list order (`NPC.RevengeManager`, part c).
    pub revenge: &'a [RevengeIcon],
}

/// What the part produces: the overlay's clamped values (the caller stores them), the scale and the alpha byte the layers used,
/// the hover text (drawn with `MouseText` by the caller), the sounds in order, and the out events.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapFullOut {
    /// `mapOverlayScale` and `mapOverlayAlpha` after the clamp (style 2 only).
    pub overlay_scale: Option<f32>,
    pub overlay_alpha: Option<f32>,
    /// `num5` (the scale the layers used) and `b` (the alpha byte).
    pub scale: f32,
    pub alpha: u8,
    /// The hover text (`text`), not empty.
    pub text: Option<String>,
    pub sounds: Vec<u16>,
    /// `LocalPlayer.mouseInterface = true` (a hovered unity head or close button).
    pub mouse_interface: bool,
    /// The worm-hole click: the caller calls `UnityTeleport` to this slot and `TakeUnityPotion` (not performed here).
    pub unity_teleport: Option<usize>,
    /// `mouseLeftRelease = false` (the worm-hole click writes it).
    pub mouse_left_release_clear: bool,
    /// `cancelWormHole = false` (the fullscreen draw always resets it).
    pub cancel_worm_hole_clear: bool,
    /// The pylon layer's out values (8f2f): the click (for kind 19), the off-screen pan, the sound. Its close is in `closed`.
    pub pylon: PylonOut,
    /// The revenge marker under the mouse: the coins row to draw (`UseMouseOver`, the caller's fonts); the text is cleared.
    pub revenge_money: Option<MoneyHover>,
    /// The fullscreen map closed this frame (the state is already `fullscreen == false`).
    pub closed: Option<CloseBy>,
    /// `DrawCursor(DrawThickCursor())` is due (not on the game menu or the in-game UI).
    pub cursor: bool,
    /// `OnPostFullscreenMapDraw(new Vector2(num, num2), num5)`: the origin the hook gets (only while the map stays fullscreen).
    pub post_fullscreen: Option<[f32; 2]>,
}

/// The overlay style's setup (Main.cs 56720-56751): the clamped scale and alpha, the alpha byte and the origin of the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlaySetup {
    pub scale: f32,
    pub alpha: u8,
    pub origin: [f32; 2],
    pub overlay_scale: f32,
    pub overlay_alpha: f32,
}

/// `mapOverlayScale` (at least `screenWidth / maxTilesX`, at most `16 * RenderZoom.X`), `mapOverlayAlpha` (0.01 to 1), the alpha byte,
/// and the origin: `num = -(pos.X * scale) + screenWidth / 2 + 10 * scale` with `pos` the screen centre in tiles.
pub fn overlay_setup(input: &FullMapIn) -> OverlaySetup {
    let min = input.screen[0] as f32 / input.max_tiles[0] as f32;
    let mut s = input.overlay_scale;
    if s < min {
        s = min;
    }
    let cap = 16.0 * input.render_zoom_x;
    if s > cap {
        s = cap;
    }
    let mut a = input.overlay_alpha;
    if a < 0.01 {
        a = 0.01;
    }
    if a > 1.0 {
        a = 1.0;
    }
    let pos = [
        (input.screen_position[0] + (input.screen[0] / 2) as f32) / 16.0,
        (input.screen_position[1] + (input.screen[1] / 2) as f32) / 16.0,
    ];
    OverlaySetup { scale: s, alpha: alpha_byte(a), origin: map_origin(pos, s, input.screen[0], input.screen[1]), overlay_scale: s, overlay_alpha: a }
}

/// The overlay's head scale (Main.cs 56697-56701 for the style 2 icons): `(num5 * 0.2 * 2 + 1) / 3`, at most 1, times `UIScale`.
pub fn overlay_head_scale(scale: f32, ui_scale: f32) -> f32 {
    let mut v = (scale * 0.2 * 2.0 + 1.0) / 3.0;
    if v > 1.0 {
        v = 1.0;
    }
    v * ui_scale
}

/// The tile under the mouse in the fullscreen map (Main.cs 56959-56968): `(int)((0 - origin + mouse) / scale + min)`, then the bounds
/// `[min, max)` of `num6`, `num8` (x) and `num7`, `num9` (y). `None` outside the bounds.
pub fn tile_under_mouse(origin: [f32; 2], scale: f32, mouse: [i32; 2], min: [f32; 2], max: [f32; 2]) -> Option<[i32; 2]> {
    let tx = cs_int((0.0 - origin[0] + mouse[0] as f32) / scale + min[0]);
    let ty = cs_int((0.0 - origin[1] + mouse[1] as f32) / scale + min[1]);
    let (fx, fy) = (tx as f32, ty as f32);
    if fx < min[0] || fx >= max[0] || fy < min[1] || fy >= max[1] {
        None
    } else {
        Some([tx, ty])
    }
}

/// The far edges the layers use after `DrawMap`'s min (Main.cs 56474-56475 and 56481-56482): `maxTilesX - 11` and `maxTilesY - 20`;
/// the near edges stay at 10 (`num6`, `num7`).
pub fn far_edges(max_tiles: [i32; 2]) -> [f32; 2] {
    [(max_tiles[0] - 11) as f32, (max_tiles[1] - 20) as f32]
}

fn draw_head(batch: &mut UiBatch, heads: &dyn MapHeads, index: usize, border: [u8; 4], pos: [f32; 2], scale: f32) -> Result<(), UiError> {
    if let Some(tex) = heads.player_head(index, border) {
        let origin = [tex.size[0] as f32 / 2.0, tex.size[1] as f32 / 2.0];
        batch.draw_at(tex.id, tex.size, None, pos, [255, 255, 255, 255], 0.0, origin, [scale, scale], 0, 0.0)?;
    }
    Ok(())
}

/// The style 2 (overlay) branch of `DrawMap` (Main.cs 56720-56751 setup, 56752-56786 tiles, 56787-56870 icons for `!mapFullscreen`).
/// The batch is the caller's. Icons of the overlay: the overlay layers (8f1b), the NPC heads (no hover, `DrawNPCMapIcons3`), the
/// players' heads and their death markers. The revenge markers and the misc icons are drawn after the layers.
fn draw_overlay(batch: &mut UiBatch, assets: &Assets, input: &FullMapIn, data: &FullData, icons: Option<&mut MapIconOverlay<'_>>, out: &mut MapFullOut) -> Result<(), UiError> {
    let s = overlay_setup(input);
    out.overlay_scale = Some(s.overlay_scale);
    out.overlay_alpha = Some(s.overlay_alpha);
    out.scale = s.scale;
    out.alpha = s.alpha;
    let num5 = s.scale;
    let b = s.alpha;
    let [num, num2] = s.origin;
    let max = input.max_tiles;
    let far = far_edges(max);
    if let Some(pieces) = input.map {
        for p in map_pieces(num, num2, 10.0, far[0], 10.0, far[1], 0.0, 0.0, num5, max) {
            // `src` is in world texels: the piece of column `i` and row `j` is cut from its own texture (plan 72, 10a.9 item 2).
            let (i, j) = (p.src[0] / TEXTURE_MAX_WIDTH, p.src[1] / TEXTURE_MAX_HEIGHT);
            if let Some(tex) = pieces.get(i, j) {
                let local = [p.src[0] - i * TEXTURE_MAX_WIDTH, p.src[1] - j * TEXTURE_MAX_HEIGHT, p.src[2], p.src[3]];
                batch.draw_at(tex.id, tex.size, Some(local), p.pos, [b, b, b, b], 0.0, [0.0, 0.0], [num5, num5], 0, 0.0)?;
            }
        }
    }

    let num39 = overlay_head_scale(num5, input.ui_scale);
    let off = [num - 10.0 * num5, num2 - 10.0 * num5];
    if let Some(icons) = icons {
        icons.draw(batch, assets, [0.0, 0.0], off, None, num5, num39, b as i32, input.mouse_screen, input.screen, input.now, &mut out.text)?;
        out.pylon = icons.pylons.clone();
    }
    // vanilla: DrawMiscMapIcons (56798-56799 style 2, after the layers and the revenge markers), then DrawNPCMapIcons3.
    let place = IconPlace { top_left: [0.0, 0.0], offset: off, map_scale: num5, draw_scale: num39, rect: None, mouse: input.mouse_screen };
    let revenge_hit = draw_revenge_markers(batch, assets, data.revenge, &place)?;
    draw_misc_map_icons(batch, assets, &data.misc, &place, &mut out.text)?;
    // vanilla: `revengeMarker.UseMouseOver(spriteBatch, ref text, num39)` after the misc icons: the text is cleared, the coins drawn.
    if let Some(m) = revenge_hover_out(data.revenge, revenge_hit, input.mouse_screen, num39) {
        out.text = None;
        out.revenge_money = Some(m);
    }
    draw_npc_icons3(batch, data.heads, data.npcs, num, num2, num5, b, num39)?;

    let ctx = data.ctx;
    let local_team = data.players.get(ctx.local).map_or(0, |p| p.team);
    for (i, p) in data.players.iter().enumerate() {
        if !p.active || !player_can_be_seen(&ctx, data.players, i) {
            continue;
        }
        if !p.dead && i != ctx.local {
            // Vanilla: x = (position.X + width / 2) / 16 * num5 + num - 6 - 10 * num5; y uses position.Y (not the map centre).
            let mut x = p.map_centre[0] / 16.0 * num5;
            x += num;
            x -= 6.0;
            x -= 10.0 * num5;
            let mut y = data.raw_y.get(i).copied().unwrap_or(0.0) / 16.0 * num5;
            y += num2;
            y -= 2.0;
            y -= 2.0 - num5 / 5.0 * 2.0;
            y -= 10.0 * num5;
            let border = head_borders_colour(&ctx, local_team, p);
            draw_head(batch, data.heads, p.index, border, [x, y], num39)?;
        }
        if p.show_last_death {
            // The death marker's sprite and its maths are the same as the full map's (`DrawPlayerDeathMarker` with left and top 0);
            // the style 2 hover box is not used (vanilla keeps `num19` for the style 1 text only).
            draw_player_death_marker(batch, assets, input.mouse, num, num2, num5, 0.0, 0.0, num39, b as i32, p.last_death)?;
        }
    }
    Ok(())
}

/// The fullscreen layers (Main.cs 56959-57227), then the end of the fullscreen block (57228-57261). Writes `st` (the close) and `fs`.
#[allow(clippy::too_many_arguments)]
fn draw_fullscreen(batch: &mut UiBatch, assets: &Assets, input: &FullMapIn, data: &FullData, st: &mut MapViewState, fs: &mut FullMapState, icons: Option<&mut MapIconOverlay<'_>>, out: &mut MapFullOut) -> Result<(), UiError> {
    let scale = st.fullscreen_scale;
    let origin = map_origin(st.fullscreen_pos, scale, input.screen[0], input.screen[1]);
    let [num, num2] = origin;
    let max = input.max_tiles;
    let far = far_edges(max);
    let num79 = input.ui_scale;
    let mouse = input.mouse;
    let (mx, my) = (mouse[0] as f32, mouse[1] as f32);
    out.scale = scale;
    out.alpha = 255;

    // The tile under the mouse: its name when the light is above 40 (the debug description is not built).
    if let Some([tx, ty]) = tile_under_mouse(origin, scale, mouse, [10.0, 10.0], [far[0], far[1]]) {
        if (data.light)(tx, ty) > HOVER_LIGHT {
            if let Some(t) = (data.tile_text)(tx, ty) {
                out.text = Some(t);
            }
        }
    }

    // vanilla: the revenge markers (57106), then DrawMiscMapIcons (57107), then DrawNPCMapIcons.
    let misc_place = IconPlace { top_left: [0.0, 0.0], offset: [num - 10.0 * scale, num2 - 10.0 * scale], map_scale: scale, draw_scale: num79, rect: None, mouse: input.mouse_screen };
    let revenge_hit = draw_revenge_markers(batch, assets, data.revenge, &misc_place)?;
    draw_misc_map_icons(batch, assets, &data.misc, &misc_place, &mut out.text)?;

    // The NPC heads with their hover.
    draw_npc_icons(batch, data.heads, data.npcs, mouse, num, num2, scale, 255, num79, &mut out.text)?;

    // The player heads: the hover shows the name; a teammate under the mouse, with the unity potion in a network game, is a team
    // teleport target (the unity head in OurFavoriteColor).
    let ctx = data.ctx;
    let local_team = data.players.get(ctx.local).map_or(0, |p| p.team);
    let mut flag3 = false;
    let mut teleport_to: Option<usize> = None;
    for (k, p) in data.players.iter().enumerate() {
        if !player_can_be_seen(&ctx, data.players, k) || p.dead {
            continue;
        }
        let mut x = p.map_centre[0] / 16.0 * scale;
        x += num;
        x -= 6.0;
        x -= 10.0 * scale;
        let mut y = p.map_centre[1] / 16.0 * scale;
        y += num2;
        y -= 2.0;
        y -= 2.0 - scale / 5.0 * 2.0;
        y -= 10.0 * scale;
        let border = head_borders_colour(&ctx, local_team, p);
        draw_head(batch, data.heads, p.index, border, [x, y], num79)?;
        let hx0 = x + 4.0 - 14.0 * num79;
        let hy0 = y + 2.0 - 14.0 * num79;
        let hx1 = hx0 + 28.0 * num79;
        let hy1 = hy0 + 28.0 * num79;
        if mx >= hx0 && mx <= hx1 && my >= hy0 && my <= hy1 {
            out.text = Some(p.name.clone());
            if k != ctx.local && local_team > 0 && local_team == p.team && ctx.net_mode == 1 && input.unity_potion && !flag3 && !input.cancel_worm_hole {
                flag3 = true;
                if !fs.unity_mouse_over {
                    out.sounds.push(SOUND_UNITY);
                }
                fs.unity_mouse_over = true;
                draw_head(batch, data.heads, p.index, OUR_FAVORITE_COLOUR, [x, y], num79 + 0.5)?;
                out.text = Some((data.teleport_text)(&p.name));
                if input.mouse_left && input.mouse_left_release {
                    teleport_to = Some(k);
                }
            }
        }
    }

    // The death markers: the last one under the mouse gives the death text (it replaces the text of the heads).
    let mut hovered_death: Option<usize> = None;
    for (l, p) in data.players.iter().enumerate() {
        if player_can_be_seen(&ctx, data.players, l) && p.show_last_death {
            if draw_player_death_marker(batch, assets, mouse, num, num2, scale, 0.0, 0.0, num79, 255, p.last_death)? {
                hovered_death = Some(l);
            }
        }
    }
    if let Some(l) = hovered_death {
        out.text = Some((data.death_text)(l));
    } else if let Some(m) = revenge_hover_out(data.revenge, revenge_hit, input.mouse_screen, num79) {
        // vanilla: `else if (revengeMarker != null) revengeMarker.UseMouseOver(spriteBatch, ref text, num79)`.
        out.text = None;
        out.revenge_money = Some(m);
    }

    // The overlay's icons (the layers of 8f1b, and the pylons of 8f2f) come last and may replace the text.
    if let Some(icons) = icons {
        icons.draw(batch, assets, [0.0, 0.0], [num - 10.0 * scale, num2 - 10.0 * scale], None, scale, num79, 255, input.mouse_screen, input.screen, input.now, &mut out.text)?;
        out.pylon = icons.pylons.clone();
    }
    // The pylon click (8f2f): its on-screen branch closes the map (`mapFullscreen = false`), its sounds and release are out values.
    if out.pylon.close_map {
        close_fullscreen(st);
        out.closed = Some(CloseBy::Pylon);
    }
    out.mouse_left_release_clear |= out.pylon.mouse_left_release_clear;
    out.sounds.extend(out.pylon.sounds.iter().copied());

    // The worm-hole click (57184-57190): the map leaves fullscreen, the release is cleared; the teleport is the caller's. A pylon's
    // hover this frame sets `cancelWormHole` before this test (vanilla's layers run before it).
    if !(input.cancel_worm_hole || out.pylon.cancel_worm_hole) {
        if let Some(k) = teleport_to {
            out.mouse_left_release_clear = true;
            out.unity_teleport = Some(k);
            close_fullscreen(st);
            out.closed = Some(CloseBy::WormHole);
        }
    }
    // cancelWormHole = false (57192), then unityMouseOver is cleared when no unity hover is active (57193-57195).
    out.cancel_worm_hole_clear = true;
    if !flag3 && fs.unity_mouse_over {
        fs.unity_mouse_over = false;
    }

    // The close button (57204-57225): drawn unless the world gen debug UI is active; the click closes the map (57218).
    if !input.world_gen_debug {
        let y = input.screen[1] - 40 - if input.show_frame_rate { 15 } else { 0 };
        let mut alpha = 130u8;
        let mut icon = 0;
        if mouse[0] >= CLOSE_X && mouse[0] <= CLOSE_X + CLOSE_W && mouse[1] >= y && mouse[1] <= y + CLOSE_H {
            alpha = 255;
            icon += 4;
            out.mouse_interface = true;
            if input.mouse_left && input.mouse_left_release {
                out.sounds.push(SOUND_CLOSE);
                close_fullscreen(st);
                out.closed = Some(CloseBy::Button);
            }
        }
        let tex = assets.get(&icon_asset(icon));
        batch.draw_at(tex.id, tex.size, None, [CLOSE_X as f32, y as f32], [alpha, alpha, alpha, alpha], 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }
    if !input.game_menu && !input.in_game_ui_visible {
        out.cursor = true;
    }

    // The end of `DrawMap`: the hook gets the origin after vanilla's restore (`num += (0 - 10) * num5`), only while still fullscreen.
    if st.fullscreen {
        out.post_fullscreen = Some([num - 10.0 * scale, num2 - 10.0 * scale]);
    }
    Ok(())
}

/// The map layers of this part, by vanilla's gates: `DrawMap` returns when the map is disabled or not ready; the fullscreen layers run
/// when `mapFullscreen`, else the style 2 overlay runs when `mapStyle == 2`. The fullscreen block (8f2d) runs first, by the caller.
/// Writes `st` (the close paths) and `fs`; returns the out events. The text is `MapFullOut::text` (empty is `None`).
pub fn draw_full_map(batch: &mut UiBatch, assets: &Assets, input: &FullMapIn, data: &FullData, st: &mut MapViewState, fs: &mut FullMapState, icons: Option<&mut MapIconOverlay<'_>>) -> Result<MapFullOut, UiError> {
    let mut out = MapFullOut::default();
    if !input.enabled || !input.ready {
        return Ok(out);
    }
    if st.fullscreen {
        draw_fullscreen(batch, assets, input, data, st, fs, icons, &mut out)?;
    } else if input.map_style == MAP_STYLE_OVERLAY {
        draw_overlay(batch, assets, input, data, icons, &mut out)?;
    }
    if out.text.as_deref() == Some("") {
        out.text = None;
    }
    Ok(out)
}

/// The `Main.Draw` fullscreen caller (63515-63550): the inventory is closed when a chat, a sign or the inventory is open (outside a
/// capture), then `DrawMap`, and at the end `mouseLeftRelease` is `!mouseLeft`. The draws of the rest of the frame are the caller's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainDrawFullscreenIn {
    /// `player.talkNPC`, `player.sign`.
    pub talk_npc: i32,
    pub sign: i32,
    /// `playerInventory` and `CaptureManager.Instance.Active`.
    pub player_inventory: bool,
    pub capture_active: bool,
    /// `Main.mouseLeft`.
    pub mouse_left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainDrawFullscreenOut {
    /// `player.ToggleInv()` is due.
    pub toggle_inventory: bool,
    /// `mouseLeftRelease` at the end of the fullscreen frame.
    pub mouse_left_release: bool,
}

pub fn main_draw_fullscreen(input: &MainDrawFullscreenIn) -> MainDrawFullscreenOut {
    MainDrawFullscreenOut {
        toggle_inventory: input.talk_npc >= 0 || input.sign >= 0 || (input.player_inventory && !input.capture_active),
        mouse_left_release: !input.mouse_left,
    }
}

/// The `Main.Draw` style 2 caller (63599): `DrawMap` runs in the world draw when the map is not fullscreen and the style is 2.
pub fn style2_draw_gate(map_fullscreen: bool, map_style: i32) -> bool {
    !map_fullscreen && map_style == MAP_STYLE_OVERLAY
}

/// The non-fullscreen frame of `Main.Draw` (63551): `unityMouseOver = false`.
pub fn main_draw_after_fullscreen(fs: &mut FullMapState) {
    fs.unity_mouse_over = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_icons::MapHeadTex;
    use trs_render::{Blend, SpriteSampler};

    /// The head textures: one 20 by 20 texture for every head.
    struct Heads {
        tex: Tex,
    }

    impl MapHeads for Heads {
        fn town_head(&self, _h: i32) -> Option<MapHeadTex> {
            Some(MapHeadTex { raw_size: [24, 24], outlined: Some(self.tex) })
        }
        fn boss_head(&self, _h: i32) -> Option<MapHeadTex> {
            None
        }
        fn player_head(&self, _p: usize, _b: [u8; 4]) -> Option<Tex> {
            Some(self.tex)
        }
    }

    const COLOURS: [[u8; 4]; 6] = [[1, 2, 3, 255], [10, 20, 30, 255], [40, 50, 60, 255], [0, 0, 0, 255], [0, 0, 0, 255], [0, 0, 0, 255]];

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add("Images/MagicPixel", 1, 1);
        a.add(MAP_DEATH_ASSET, 14, 14);
        a.add(&icon_asset(0), 32, 30);
        a.add(&icon_asset(4), 32, 30);
        a
    }

    const MAP_DEATH_ASSET: &str = crate::map_icons::MAP_DEATH;

    fn input() -> FullMapIn {
        FullMapIn {
            enabled: true,
            ready: true,
            map_style: 2,
            overlay_scale: 1.0,
            overlay_alpha: 1.0,
            render_zoom_x: 1.0,
            screen_position: [0.0, 0.0],
            screen: [1280, 720],
            max_tiles: [4200, 1200],
            map: None,
            mouse: [-500, -500],
            mouse_screen: [-500.0, -500.0],
            mouse_left: false,
            mouse_left_release: false,
            ui_scale: 1.0,
            now: 0.0,
            unity_potion: false,
            cancel_worm_hole: false,
            show_frame_rate: false,
            world_gen_debug: false,
            game_menu: false,
            in_game_ui_visible: false,
        }
    }

    fn player(index: usize, team: i32, centre: [f32; 2], death: bool) -> PlayerIcon {
        PlayerIcon {
            index,
            active: true,
            should_not_draw: false,
            hostile: false,
            team,
            dead: false,
            ghost: false,
            show_last_death: death,
            name: format!("p{index}"),
            map_centre: centre,
            last_death: centre,
        }
    }

    fn no_light(_x: i32, _y: i32) -> u8 {
        255
    }
    fn no_text(_x: i32, _y: i32) -> Option<String> {
        Some("Dirt".into())
    }
    fn death(i: usize) -> String {
        format!("died {i}")
    }
    fn teleport(name: &str) -> String {
        format!("Teleport to {name}")
    }

    fn run(inp: &FullMapIn, st: &mut MapViewState, players: &[PlayerIcon], raw_y: &[f32], fs: &mut FullMapState, light: &dyn Fn(i32, i32) -> u8, tile: &dyn Fn(i32, i32) -> Option<String>) -> (UiBatch, MapFullOut) {
        let a = assets();
        let heads_tex = a.get(&icon_asset(0));
        let heads = Heads { tex: heads_tex };
        let ctx = HeadContext { local: 0, net_mode: 1, team_colors: &COLOURS };
        let data = FullData { heads: &heads, ctx, players, raw_y, npcs: &[], light, tile_text: tile, death_text: &death, teleport_text: &teleport, misc: MiscIcons::default(), revenge: &[] };
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let out = draw_full_map(&mut b, &a, inp, &data, st, fs, None).unwrap();
        (b, out)
    }

    fn fullscreen_state() -> MapViewState {
        MapViewState { fullscreen: true, fullscreen_scale: 4.0, fullscreen_pos: [100.0, 50.0], ..MapViewState::default() }
    }

    #[test]
    fn overlay_setup_clamps_scale_and_alpha() {
        let mut i = input();
        i.overlay_scale = 0.1;
        let s = overlay_setup(&i);
        assert!((s.scale - 1280.0 / 4200.0).abs() < 1e-6, "the scale is at least the screen over the world width");
        i.overlay_scale = 40.0;
        assert_eq!(overlay_setup(&i).scale, 16.0);
        i.overlay_scale = 1.0;
        i.overlay_alpha = 0.0;
        assert_eq!(overlay_setup(&i).alpha, alpha_byte(0.01));
        i.overlay_alpha = 3.0;
        assert_eq!(overlay_setup(&i).overlay_alpha, 1.0);
    }

    #[test]
    fn overlay_origin_is_the_screen_centre_in_tiles() {
        // Scale 1, screen 1280 by 720 at (0, 0): the centre is (40, 22.5) tiles, so the origin is (-40 + 640 + 10, -22.5 + 360 + 10).
        let s = overlay_setup(&input());
        assert_eq!(s.origin, [610.0, 347.5]);
    }

    #[test]
    fn disabled_or_not_ready_map_draws_nothing() {
        let mut i = input();
        i.enabled = false;
        let mut st = MapViewState::default();
        let mut fs = FullMapState::default();
        let (b, out) = run(&i, &mut st, &[], &[], &mut fs, &no_light, &no_text);
        assert!(b.sprites().is_empty());
        assert_eq!(out, MapFullOut::default());
    }

    #[test]
    fn style2_draws_a_players_death_marker_at_the_overlay_position() {
        // Scale 1, origin (610, 347.5): the death at (160, 320) is x = 10 + 610 - 10, y = 20 + 347.5 - 1.6 - 10.
        let players = vec![player(0, 0, [160.0, 320.0], true)];
        let mut st = MapViewState::default();
        let mut fs = FullMapState::default();
        let (b, out) = run(&input(), &mut st, &players, &[320.0], &mut fs, &no_light, &no_text);
        assert_eq!(b.sprites().len(), 1, "the local player has no head in the overlay, only the death marker");
        let d = b.sprites()[0].dst;
        assert!((d[0] - 610.0).abs() < 1e-3 && (d[1] - 355.9).abs() < 1e-3, "death at {d:?}");
        assert_eq!(out.scale, 1.0);
        assert_eq!(out.alpha, 255);
        assert_eq!(out.overlay_scale, Some(1.0));
        assert!(out.closed.is_none());
    }

    #[test]
    fn style2_draws_no_fullscreen_hook_and_no_cursor() {
        let mut st = MapViewState::default();
        let mut fs = FullMapState::default();
        let (_, out) = run(&input(), &mut st, &[], &[], &mut fs, &no_light, &no_text);
        assert!(out.post_fullscreen.is_none());
        assert!(!out.cursor);
    }

    #[test]
    fn style1_is_not_drawn_here() {
        let mut i = input();
        i.map_style = 1;
        let mut st = MapViewState::default();
        let mut fs = FullMapState::default();
        let (b, out) = run(&i, &mut st, &[], &[], &mut fs, &no_light, &no_text);
        assert!(b.sprites().is_empty());
        assert_eq!(out, MapFullOut::default());
    }

    #[test]
    fn fullscreen_tile_hover_shows_the_name_above_light_40() {
        // Origin (280, 200) at scale 4. The mouse (300, 210) is tile (15, 12).
        let mut st = fullscreen_state();
        let mut fs = FullMapState::default();
        let mut i = input();
        i.mouse = [300, 210];
        let (_, out) = run(&i, &mut st, &[], &[], &mut fs, &|_, _| 41, &|x, y| Some(format!("tile {x},{y}")));
        assert_eq!(out.text.as_deref(), Some("tile 15,12"));
        let (_, dark) = run(&i, &mut st, &[], &[], &mut fs, &|_, _| 40, &no_text);
        assert!(dark.text.is_none(), "light 40 is not above 40");
    }

    #[test]
    fn fullscreen_post_hook_gets_the_restored_origin() {
        // Origin (280, 200) at scale 4: the hook gets (280 - 40, 200 - 40).
        let mut st = fullscreen_state();
        let mut fs = FullMapState::default();
        let (_, out) = run(&input(), &mut st, &[], &[], &mut fs, &no_light, &no_text);
        assert_eq!(out.post_fullscreen, Some([240.0, 160.0]));
        assert!(out.cursor, "no game menu and no in-game UI: the cursor is drawn");
        assert!(st.fullscreen);
    }

    #[test]
    fn close_button_closes_the_map_with_its_sound() {
        // The button's box is x 10 to 42 and y 680 to 710 (screen height 720).
        let mut st = fullscreen_state();
        let mut fs = FullMapState::default();
        let mut i = input();
        i.mouse = [20, 690];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let (b, out) = run(&i, &mut st, &[], &[], &mut fs, &no_light, &no_text);
        assert!(!st.fullscreen, "the button closes the map");
        assert_eq!(out.closed, Some(CloseBy::Button));
        assert_eq!(out.sounds, vec![SOUND_CLOSE]);
        assert!(out.mouse_interface);
        assert!(out.post_fullscreen.is_none(), "no hook once the map is closed");
        let icon = b.sprites().last().unwrap();
        assert!((icon.color[3] - 1.0).abs() < 1e-6, "the hovered icon is drawn at alpha 255");
    }

    #[test]
    fn close_button_is_drawn_at_130_when_not_hovered() {
        let mut st = fullscreen_state();
        let mut fs = FullMapState::default();
        let (b, out) = run(&input(), &mut st, &[], &[], &mut fs, &no_light, &no_text);
        assert!(st.fullscreen);
        assert!(out.closed.is_none());
        assert!((b.sprites().last().unwrap().color[3] - 130.0 / 255.0).abs() < 1e-6, "the idle icon is drawn at alpha 130 (premultiplied tint)");
    }

    #[test]
    fn unity_hover_on_a_teammate_teleports_on_click() {
        // Origin (280, 200) at scale 4. Player 1 at tile (110, 55) has its head at (674, 377.6), the hover box (664..692, 365.6..393.6).
        let players = vec![player(0, 1, [0.0, 0.0], false), player(1, 1, [1760.0, 880.0], false)];
        let raw_y = [0.0, 880.0];
        let mut st = fullscreen_state();
        let mut fs = FullMapState::default();
        let mut i = input();
        i.mouse = [680, 380];
        i.mouse_left = true;
        i.mouse_left_release = true;
        i.unity_potion = true;
        let (_, out) = run(&i, &mut st, &players, &raw_y, &mut fs, &no_light, &no_text);
        assert_eq!(out.unity_teleport, Some(1));
        assert_eq!(out.closed, Some(CloseBy::WormHole));
        assert!(out.mouse_left_release_clear);
        assert!(!st.fullscreen);
        assert_eq!(out.sounds, vec![SOUND_UNITY]);
        assert_eq!(out.text.as_deref(), Some("Teleport to p1"));
        assert!(out.cancel_worm_hole_clear);
        assert!(fs.unity_mouse_over, "a unity hover ran this frame (flag3), so the state is not cleared");
    }

    #[test]
    fn unity_hover_without_the_potion_is_a_plain_name_hover() {
        let players = vec![player(0, 1, [0.0, 0.0], false), player(1, 1, [1760.0, 880.0], false)];
        let raw_y = [0.0, 880.0];
        let mut st = fullscreen_state();
        let mut fs = FullMapState::default();
        let mut i = input();
        i.mouse = [680, 380];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let (_, out) = run(&i, &mut st, &players, &raw_y, &mut fs, &no_light, &no_text);
        assert!(out.unity_teleport.is_none());
        assert!(st.fullscreen);
        assert_eq!(out.text.as_deref(), Some("p1"));
        assert!(out.sounds.is_empty());
    }

    #[test]
    fn cancel_worm_hole_stops_the_teleport_and_is_reset() {
        let players = vec![player(0, 1, [0.0, 0.0], false), player(1, 1, [1760.0, 880.0], false)];
        let raw_y = [0.0, 880.0];
        let mut st = fullscreen_state();
        let mut fs = FullMapState::default();
        let mut i = input();
        i.mouse = [680, 380];
        i.mouse_left = true;
        i.mouse_left_release = true;
        i.unity_potion = true;
        i.cancel_worm_hole = true;
        let (_, out) = run(&i, &mut st, &players, &raw_y, &mut fs, &no_light, &no_text);
        assert!(out.unity_teleport.is_none());
        assert!(st.fullscreen);
        assert!(out.cancel_worm_hole_clear);
    }

    #[test]
    fn unity_mouse_over_is_cleared_when_no_unity_hover_runs() {
        let mut st = fullscreen_state();
        let mut fs = FullMapState { unity_mouse_over: true };
        let _ = run(&input(), &mut st, &[], &[], &mut fs, &no_light, &no_text);
        assert!(!fs.unity_mouse_over);
    }

    #[test]
    fn caller_gates_match_main_draw() {
        let mut i = MainDrawFullscreenIn { talk_npc: -1, sign: -1, player_inventory: false, capture_active: false, mouse_left: true };
        assert_eq!(main_draw_fullscreen(&i), MainDrawFullscreenOut { toggle_inventory: false, mouse_left_release: false });
        i.talk_npc = 3;
        assert!(main_draw_fullscreen(&i).toggle_inventory);
        i.talk_npc = -1;
        i.player_inventory = true;
        assert!(main_draw_fullscreen(&i).toggle_inventory);
        i.capture_active = true;
        assert!(!main_draw_fullscreen(&i).toggle_inventory, "a capture keeps the inventory");
        assert!(style2_draw_gate(false, 2));
        assert!(!style2_draw_gate(true, 2));
        assert!(!style2_draw_gate(false, 1));
        let mut fs = FullMapState { unity_mouse_over: true };
        main_draw_after_fullscreen(&mut fs);
        assert!(!fs.unity_mouse_over);
    }

    #[test]
    fn tile_under_mouse_uses_the_bounds_of_the_layers() {
        // The far edge is maxTilesX - 11 for 4200 tiles: 4189.
        let far = far_edges([4200, 1200]);
        assert_eq!(far, [4189.0, 1180.0]);
        assert_eq!(tile_under_mouse([280.0, 200.0], 4.0, [300, 210], [10.0, 10.0], far), Some([15, 12]));
        assert_eq!(tile_under_mouse([280.0, 200.0], 4.0, [-300, 210], [10.0, 10.0], far), None, "left of the map is not a tile");
    }
}
