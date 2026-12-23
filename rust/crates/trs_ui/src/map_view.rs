//! The fullscreen map view and the map buttons (plan 70, 8f2d): `Main.DrawMap` gate and setup (pristine `Main.cs` 56433-56486),
//! its fullscreen block (56501-56672, `if (mapFullscreen)`), and the four map buttons drawn in the interface (41943-41995).
//!
//! The non-fullscreen map (the minimap and the style 2 map) is NOT here: 8f1d (the minimap) and 8f2e (the full-map layers).
//!
//! Client-kept UI state: `MapViewState` (below): `mapFullscreen`, `mapFullscreenScale`, `mapFullscreenPos`, `resetMapFull`, the
//! pan target (`PanTargetMapFullscreen` and its end), the drag origin (`grabMapX`, `grabMapY`), `MapPylonTile`,
//! `mapStyleMouseOver`, and the ping double-click memory (`_lastPingMouseDownTime`, `_lastPingMousePosition`). None is in the
//! snapshot. The client settings `mapStyle`, `mapOverlayScale` and `mapMinimapScale` are caller inputs; a button click writes
//! `mapStyle` as an out value.
//!
//! Out events (never performed here, see `MapViewOut`): the sounds (10 on open, 12 on a style click and on a hover change);
//! `mouseInterface = true`; `mapStyle` (the caller stores it); `TriggerPing` (the caller calls `map_layers::trigger_ping`); the
//! fullscreen open's `playerInventory = false`, `SetTalkNPC(-1)` (gap 9, a named gap: the client closes its own chat only,
//! recommended option a, undecided), and `npcChatCornerItem = 0`.
//!
//! The batch (`spriteBatch.End` and `Begin`, with PointClamp, and the transform matrices) is the caller's: the fullscreen draws
//! land in the caller's open batch, and `MapViewOut::batch_default` says where vanilla switches to the default batch (scale
//! below 1). `CheckMapTargets` (the render targets) is the texture pipeline's (8f3a6), a caller duty.
//!
//! Caller inputs per frame are in `MapViewIn` and `ButtonsIn`. The map texture (`TextureAssets.Map`) is a caller input: the
//! port builds no map storage (decision 1 of plan 70's 8f scope is open).
//!
//! Float rules: C# `float` arithmetic in `f32`, `(int)` through `cs_int`, `(float)(screenWidth / 2)` is an integer division.

use trs_render::ui::{Dst, UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};

use crate::draw::{Assets, Tex};
use crate::map_background::{draw_map_fullscreen_background, BgIn};
use crate::map_overlay::{cs_int, WHITE};
use crate::minimap::{map_pieces, TEXTURE_MAX_HEIGHT, TEXTURE_MAX_WIDTH};

/// `PlaySound(10)`: the fullscreen open.
pub const SOUND_OPEN: u16 = 10;
/// `PlaySound(12)`: a style click and a hover change of the buttons.
pub const SOUND_TICK: u16 = 12;
/// `mapFullscreenScale = 2.5f` on open.
pub const FULLSCREEN_START_SCALE: f32 = 2.5;
/// The zoom limits: a scale above 31.2 becomes 31.18 (vanilla does not clamp to 31.2 itself).
pub const MAX_SCALE: f32 = 31.2;
pub const MAX_SCALE_CLAMP: f32 = 31.18;
/// The drag factor of the mouse drag (`0.06255f`) and the pan ease (`0.15f`), with the snap distance (1 tile).
pub const DRAG_FACTOR: f32 = 0.06255;
pub const PAN_EASE: f32 = 0.15;
pub const PAN_SNAP: f32 = 1.0;
/// The ping double-click: two presses within 0.5 s and 2 px.
pub const PING_DOUBLE_SECONDS: f64 = 0.5;
pub const PING_DOUBLE_DISTANCE: f32 = 2.0;
/// The buttons' layout: below this screen width they stack vertically (`screenWidth < 940`).
pub const NARROW_WIDTH: i32 = 940;
/// The button size (the hover box is `[x, x + 32] by [y, y + 30]`, both ends included) and the step between buttons.
pub const BUTTON_W: i32 = 32;
pub const BUTTON_H: i32 = 30;
pub const BUTTON_COUNT: i32 = 4;

/// The client-kept fullscreen state (`Main` statics, listed in the status). Defaults as vanilla's field initialisers:
/// `mapFullscreenScale = 4f`, `mapFullscreenPos = (-1, -1)`, `mapStyleMouseOver = -1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapViewState {
    /// `Main.mapFullscreen`.
    pub fullscreen: bool,
    /// `Main.mapFullscreenScale`.
    pub fullscreen_scale: f32,
    /// `Main.mapFullscreenPos` (tile units).
    pub fullscreen_pos: [f32; 2],
    /// `Main.resetMapFull`: the view is centred on the screen at the next draw.
    pub reset: bool,
    /// `PanTargetMapFullscreen` (set) and `PanTargetMapFullscreenEnd` (the value): `None` when the flag is off.
    pub pan_target: Option<[f32; 2]>,
    /// `grabMapX`, `grabMapY`: the mouse position of the last drag step.
    pub grab: [f32; 2],
    /// `Main.MapPylonTile` (Point16): `(-1, -1)` when none is selected (set on open).
    pub pylon_tile: [i16; 2],
    /// `mapStyleMouseOver`: the button under the mouse last frame, `-1` for none.
    pub style_mouse_over: i32,
    /// `_lastPingMouseDownTime` (seconds) and `_lastPingMousePosition` (screen pixels) for the double-click ping.
    pub last_ping_time: f64,
    pub last_ping_pos: [f32; 2],
}

impl Default for MapViewState {
    fn default() -> Self {
        Self {
            fullscreen: false,
            fullscreen_scale: 4.0,
            fullscreen_pos: [-1.0, -1.0],
            reset: false,
            pan_target: None,
            grab: [0.0, 0.0],
            pylon_tile: [0, 0],
            style_mouse_over: -1,
            last_ping_time: 0.0,
            last_ping_pos: [0.0, 0.0],
        }
    }
}

/// The caller's inputs of the map view (the gate, the setup and the fullscreen block).
#[derive(Clone, Copy, Debug)]
pub struct MapViewIn {
    /// `Main.mapEnabled` and `Main.mapReady`: the gate of `DrawMap` (vanilla returns when either is false).
    pub enabled: bool,
    pub ready: bool,
    /// `Main.mapStyle` (a client setting), `mapOverlayScale` and `mapMinimapScale` (client settings).
    pub map_style: i32,
    pub map_overlay_scale: f32,
    pub map_minimap_scale: f32,
    /// `Main.screenPosition`, `screenWidth`, `screenHeight`.
    pub screen_position: [f32; 2],
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.maxTilesX` and `maxTilesY`.
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    /// `TextureAssets.Map` (the caller's world map, in pieces); `None` draws no map (the view still updates its state).
    pub map: Option<crate::minimap::MapPieces>,
    /// `Main.mouseX` and `Main.mouseY` (raw screen pixels).
    pub mouse: [i32; 2],
    /// `Main.MouseScreen` (the ping's position).
    pub mouse_screen: [f32; 2],
    /// `Main.mouseLeft`; `Main.mouseLeftRelease` (the press frame in vanilla's naming).
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `CaptureManager.Instance.UsingMap`: the drag does not move the map while the capture uses it.
    pub capture_using_map: bool,
    /// `gameTime.TotalGameTime.TotalSeconds` (the ping double-click).
    pub time: f64,
    /// The background's inputs (8f2c).
    pub background: BgIn,
}

/// The caller's inputs of the four map buttons (`Main.cs` 41943-41995, in the interface draw).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonsIn {
    /// `mapEnabled`: the buttons are drawn only when the map is enabled.
    pub enabled: bool,
    pub screen_width: i32,
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ignore_mouse_interface: bool,
    /// `Main.mapStyle`.
    pub map_style: i32,
}

/// The out events and the writes that are not the client-kept state (which the functions update in place).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapViewOut {
    /// `LocalPlayer.mouseInterface = true`.
    pub mouse_interface: bool,
    /// The sounds, in vanilla's order.
    pub sounds: Vec<u16>,
    /// The new `Main.mapStyle` after a style click (the caller stores it).
    pub map_style: Option<i32>,
    /// `TriggerPing(position)` in map units (the caller calls `map_layers::trigger_ping`).
    pub ping: Option<[f32; 2]>,
    /// `Player.SetTalkNPC(-1)` on the fullscreen open: gap 9 (the client closes its own chat only, option a, undecided).
    pub set_talk_npc_none: bool,
    /// `playerInventory = false` on the fullscreen open.
    pub close_inventory: bool,
    /// `npcChatCornerItem = 0` on the fullscreen open.
    pub clear_npc_chat_corner_item: bool,
    /// The fullscreen opened from a button this frame.
    pub opened_fullscreen: bool,
    /// The scale the rest of the map draws with (`num5` at the end of the part).
    pub scale: f32,
    /// Vanilla ends the fullscreen batch with `Begin()` (the default state) because the scale is below 1.
    pub batch_default: bool,
}

/// The texture of map icon `i` (`TextureAssets.MapIcon[i]`, AssetInitializer.cs 687: `Images\Map_` + i). 0-3 are the buttons
/// (idle), 4-7 the same buttons hovered.
pub fn icon_asset(i: i32) -> String {
    format!("Images/Map_{i}")
}

/// `num5` of the setup (Main.cs 56460-56466): the fullscreen scale when fullscreen, else the overlay scale (style not 1) or
/// the minimap scale.
pub fn view_scale(st: &MapViewState, input: &MapViewIn) -> f32 {
    if st.fullscreen {
        st.fullscreen_scale
    } else if input.map_style != 1 {
        input.map_overlay_scale
    } else {
        input.map_minimap_scale
    }
}

/// The zoom clamp of the fullscreen block (Main.cs 56539-56548): the minimum is the screen width over the world width times
/// 0.599, and a scale above 31.2 becomes 31.18.
pub fn clamp_fullscreen_scale(scale: f32, screen_width: i32, max_tiles_x: i32) -> f32 {
    let min = screen_width as f32 / max_tiles_x as f32 * 0.599;
    let mut s = scale;
    if s < min {
        s = min;
    }
    if s > MAX_SCALE {
        s = MAX_SCALE_CLAMP;
    }
    s
}

/// The position clamp (Main.cs 56549-56560): x in `[10, maxTilesX - 10]`, y in `[10, maxTilesY - 19]`, each side in vanilla's order.
pub fn clamp_fullscreen_pos(pos: [f32; 2], max_tiles_x: i32, max_tiles_y: i32) -> [f32; 2] {
    let max_x = (max_tiles_x - 10) as f32;
    let max_y = (max_tiles_y - 19) as f32;
    let mut p = pos;
    if p[0] < 10.0 {
        p[0] = 10.0;
    }
    if p[0] > max_x {
        p[0] = max_x;
    }
    if p[1] < 10.0 {
        p[1] = 10.0;
    }
    if p[1] > max_y {
        p[1] = max_y;
    }
    p
}

/// The drag step (Main.cs 56503-56520): a press (`release` is vanilla's press frame) sets the grab; a hold moves the view by
/// the mouse delta times `0.06255`, times `16 / scale`, opposite to the mouse. Returns the new position and grab.
pub fn drag(pos: [f32; 2], grab: [f32; 2], scale: f32, mouse: [f32; 2], press: bool) -> ([f32; 2], [f32; 2]) {
    if press {
        return (pos, mouse);
    }
    let mut dx = mouse[0] - grab[0];
    let mut dy = mouse[1] - grab[1];
    dx *= DRAG_FACTOR;
    dy *= DRAG_FACTOR;
    let p = [pos[0] - dx * (16.0 / scale), pos[1] - dy * (16.0 / scale)];
    (p, mouse)
}

/// The pan towards the target (Main.cs 56521-56541). `release` cancels the pan (the press frame, as vanilla). A pan closer than
/// one tile snaps and ends; otherwise it eases by 0.15, or by `1 / distance` when that step is under one tile.
pub fn pan(pos: [f32; 2], target: Option<[f32; 2]>, cancel: bool) -> ([f32; 2], Option<[f32; 2]>) {
    let Some(end) = target else {
        return (pos, None);
    };
    if cancel {
        return (pos, None);
    }
    let dx = end[0] - pos[0];
    let dy = end[1] - pos[1];
    let d = (dx * dx + dy * dy).sqrt();
    if d < PAN_SNAP {
        return (end, None);
    }
    let mut amount = PAN_EASE;
    if d * PAN_EASE < 1.0 {
        amount = 1.0 / d;
    }
    ([pos[0] + dx * amount, pos[1] + dy * amount], Some(end))
}

/// `num` and `num2` of the block (Main.cs 56559-56565): the screen offset of the map origin at `pos` and `scale`, with the
/// 10 tile border.
pub fn map_origin(pos: [f32; 2], scale: f32, screen_width: i32, screen_height: i32) -> [f32; 2] {
    let num24 = pos[0] * scale;
    let num25 = pos[1] * scale;
    let mut num = (0.0 - num24) + (screen_width / 2) as f32;
    let mut num2 = (0.0 - num25) + (screen_height / 2) as f32;
    num += 10.0 * scale;
    num2 += 10.0 * scale;
    [num, num2]
}

/// The map texture's rectangle (Main.cs 56566-56660): the per-world-size correction for 8400, 6400, 6300 and 4200 tiles, with
/// the integer `maxTilesX / 840` factor. `map` is the texture's size.
pub fn map_dst(origin: [f32; 2], scale: f32, max_tiles_x: i32, map: [u32; 2]) -> [i32; 4] {
    let mut num26 = (max_tiles_x / 840) as f32;
    num26 *= scale;
    let mut num27 = origin[0];
    let mut num28 = origin[1];
    let mut num29 = map[0] as f32;
    let mut num30 = map[1] as f32;
    match max_tiles_x {
        8400 => {
            num26 *= 0.999;
            num27 -= 40.6 * num26;
            num28 = origin[1] - 5.0 * num26;
            num29 -= 8.045;
            num29 *= num26;
            num30 += 0.12;
            num30 *= num26;
            if (num26 as f64) < 1.2 {
                num30 += 1.0;
            }
        }
        6400 => {
            num26 *= 1.09;
            num27 -= 38.8 * num26;
            num28 = origin[1] - 3.85 * num26;
            num29 -= 13.6;
            num29 *= num26;
            num30 -= 6.92;
            num30 *= num26;
            if (num26 as f64) < 1.2 {
                num30 += 2.0;
            }
        }
        6300 => {
            num26 *= 1.09;
            num27 -= 39.8 * num26;
            num28 = origin[1] - 4.08 * num26;
            num29 -= 26.69;
            num29 *= num26;
            num30 -= 6.92;
            num30 *= num26;
            if (num26 as f64) < 1.2 {
                num30 += 2.0;
            }
        }
        4200 => {
            num26 *= 0.998;
            num27 -= 37.3 * num26;
            num28 -= 1.7 * num26;
            num29 -= 16.0;
            num29 *= num26;
            num30 -= 8.31;
            num30 *= num26;
        }
        _ => {}
    }
    [cs_int(num27), cs_int(num28), cs_int(num29), cs_int(num30)]
}

/// The double-click ping (Main.cs 56657-56665, the `if (mouseLeft && mouseLeftRelease)` after the map draw): two presses
/// within 0.5 s and 2 px give a ping at `(MouseScreen - (num - 10 * scale, num2 - 10 * scale)) / scale`. The press is always
/// remembered.
fn ping_press(st: &mut MapViewState, input: &MapViewIn, origin: [f32; 2], scale: f32) -> Option<[f32; 2]> {
    let mut ping = None;
    let dt = input.time - st.last_ping_time;
    let dx = input.mouse_screen[0] - st.last_ping_pos[0];
    let dy = input.mouse_screen[1] - st.last_ping_pos[1];
    if dt < PING_DOUBLE_SECONDS && (dx * dx + dy * dy).sqrt() < PING_DOUBLE_DISTANCE {
        let px = input.mouse_screen[0] - (origin[0] - 10.0 * scale);
        let py = input.mouse_screen[1] - (origin[1] - 10.0 * scale);
        ping = Some([px / scale, py / scale]);
    }
    st.last_ping_time = input.time;
    st.last_ping_pos = input.mouse_screen;
    ping
}

/// The fullscreen open (Main.cs 41986-41991): the inventory closes, the chat's corner item clears, sound 10, the scale is 2.5,
/// the pylon tile is `(-1, -1)`, and the map is fullscreen with a reset. `SetTalkNPC(-1)` is an out event (gap 9).
fn open_fullscreen(st: &mut MapViewState, out: &mut MapViewOut) {
    out.close_inventory = true;
    out.set_talk_npc_none = true;
    out.clear_npc_chat_corner_item = true;
    out.sounds.push(SOUND_OPEN);
    st.fullscreen_scale = FULLSCREEN_START_SCALE;
    st.pylon_tile = [-1, -1];
    st.fullscreen = true;
    st.reset = true;
    out.opened_fullscreen = true;
}

/// The one write of the close paths (Main.cs 57187, 57218, in the fullscreen layers of 8f2e, and 17095 on the game menu): the
/// map leaves fullscreen. The close button itself is 8f2e's and is not built here.
pub fn close_fullscreen(st: &mut MapViewState) {
    st.fullscreen = false;
}

/// The fullscreen block (Main.cs 56501-56672) with the ping (56657-56665) and the background (8f2c, 56653). Runs only when the
/// map is fullscreen. Writes the client-kept state in place and returns its out events in `out`.
fn draw_fullscreen(batch: &mut UiBatch, assets: &Assets, input: &MapViewIn, st: &mut MapViewState, out: &mut MapViewOut) -> Result<(), UiError> {
    let mouse = [input.mouse[0] as f32, input.mouse[1] as f32];
    if input.mouse_left && !input.capture_using_map {
        let (p, g) = drag(st.fullscreen_pos, st.grab, st.fullscreen_scale, mouse, input.mouse_left_release);
        st.fullscreen_pos = p;
        st.grab = g;
    }
    if st.pan_target.is_some() {
        let (p, t) = pan(st.fullscreen_pos, st.pan_target, input.mouse_left && input.mouse_left_release);
        st.fullscreen_pos = p;
        st.pan_target = t;
    }
    out.mouse_interface = true;
    let scale = clamp_fullscreen_scale(st.fullscreen_scale, input.screen_width, input.max_tiles_x);
    st.fullscreen_scale = scale;
    let mut pos = clamp_fullscreen_pos(st.fullscreen_pos, input.max_tiles_x, input.max_tiles_y);
    if st.reset {
        st.pan_target = None;
        st.reset = false;
        pos = [
            (input.screen_position[0] + (input.screen_width / 2) as f32) / 16.0,
            (input.screen_position[1] + (input.screen_height / 2) as f32) / 16.0,
        ];
    }
    st.fullscreen_pos = pos;
    let origin = map_origin(pos, scale, input.screen_width, input.screen_height);
    draw_map_fullscreen_background(batch, assets, &input.background, input.screen_position, input.screen_width, input.screen_height)?;
    // `TextureAssets.Map` is the parchment sheet behind the map (`Images\\Map`), in the world size's own rectangle.
    let sheet = assets.get("Images/Map");
    batch.draw(sheet.id, sheet.size, None, Dst::Rect(map_dst(origin, scale, input.max_tiles_x, sheet.size)), WHITE, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    if input.mouse_left && input.mouse_left_release {
        out.ping = ping_press(st, input, origin, scale);
    }
    out.scale = scale;
    if scale < 1.0 {
        // `spriteBatch.Begin()`: the default sampler from here.
        out.batch_default = true;
        batch.end()?;
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None)?;
    }
    // `MapRenderer.DrawMap`: the discovered map, one texel per tile, its pieces between the 10-tile border and the far edges.
    if let Some(pieces) = input.map {
        let max = [input.max_tiles_x, input.max_tiles_y];
        let far = crate::map_full::far_edges(max);
        for p in map_pieces(origin[0], origin[1], 10.0, far[0], 10.0, far[1], 0.0, 0.0, scale, max) {
            let (i, j) = (p.src[0] / TEXTURE_MAX_WIDTH, p.src[1] / TEXTURE_MAX_HEIGHT);
            if let Some(tex) = pieces.get(i, j) {
                let local = [p.src[0] - i * TEXTURE_MAX_WIDTH, p.src[1] - j * TEXTURE_MAX_HEIGHT, p.src[2], p.src[3]];
                batch.draw_at(tex.id, tex.size, Some(local), p.pos, WHITE, 0.0, [0.0, 0.0], [scale, scale], 0, 0.0)?;
            }
        }
    }
    Ok(())
}

/// `DrawMap`'s gate and setup, then the fullscreen block when the map is fullscreen (Main.cs 56433-56486 and 56501-56672). The
/// non-fullscreen map is not drawn here (8f1d, 8f2e). Writes `st` and `out`.
pub fn draw_map_view(batch: &mut UiBatch, assets: &Assets, input: &MapViewIn, st: &mut MapViewState, out: &mut MapViewOut) -> Result<(), UiError> {
    if !input.enabled || !input.ready {
        return Ok(());
    }
    out.scale = view_scale(st, input);
    if st.fullscreen {
        draw_fullscreen(batch, assets, input, st, out)?;
    }
    Ok(())
}

/// The four buttons' positions (Main.cs 41893-41917): from the right at `screenWidth - 440 + 32k` and `y = 40`, or, below width
/// 940, at `x = screenWidth - 40` and `y = -200 + 32k` (vanilla's `num6 = 0`, so the narrow stack starts above the screen).
pub fn button_pos(screen_width: i32, k: i32) -> [i32; 2] {
    if screen_width < NARROW_WIDTH {
        [screen_width - 40, -200 + 32 * k]
    } else {
        [screen_width - 440 + 32 * k, 40]
    }
}

/// The four map buttons (Main.cs 41943-41995): button k=0 opens the fullscreen map; k=1, 2 and 3 set the style 0, 1 and 2. A
/// button is highlighted (alpha 200) when its style is the current one, and hovered (alpha 255, the icon `k + 4`) under the
/// mouse. The hover change plays sound 12 (`DoStatefulTickSound`).
pub fn draw_buttons(batch: &mut UiBatch, assets: &Assets, input: &ButtonsIn, st: &mut MapViewState, out: &mut MapViewOut) -> Result<(), UiError> {
    if !input.enabled {
        return Ok(());
    }
    let mut style = input.map_style;
    let mut state: i32 = -1;
    for k in 0..BUTTON_COUNT {
        let [x, y] = button_pos(input.screen_width, k);
        let mut alpha: i32 = 120;
        let mut icon = k;
        if k > 0 && style == k - 1 {
            alpha = 200;
        }
        let hovered = input.mouse[0] >= x
            && input.mouse[0] <= x + BUTTON_W
            && input.mouse[1] >= y
            && input.mouse[1] <= y + BUTTON_H
            && !input.ignore_mouse_interface;
        if hovered {
            alpha = 255;
            icon += 4;
            out.mouse_interface = true;
            state = k;
            if input.mouse_left && input.mouse_left_release {
                if k == 0 {
                    open_fullscreen(st, out);
                } else {
                    style = k - 1;
                    out.map_style = Some(style);
                    out.sounds.push(SOUND_TICK);
                }
            }
        }
        let tex = assets.get(&icon_asset(icon));
        let a = alpha as u8;
        batch.draw_at(tex.id, tex.size, None, [x as f32, y as f32], [a, a, a, a], 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }
    if state != st.style_mouse_over {
        st.style_mouse_over = state;
        if state != -1 {
            out.sounds.push(SOUND_TICK);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_background::BgZones;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = Assets::new();
        for n in 1..=41 {
            a.add(&format!("Images/MapBG{n}"), 1600, 900);
        }
        for i in 0..8 {
            a.add(&icon_asset(i), 30, 30);
        }
        a.add("Map", 2000, 1800);
        a.add("Images/Map", 840, 240);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn bg() -> BgIn {
        BgIn {
            player_wall: Some(0),
            zones: BgZones::default(),
            max_tiles_x: 8400,
            max_tiles_y: 2400,
            world_surface: 300.0,
            blood_moon: false,
            sky_colour: [100, 150, 200, 255],
        }
    }

    fn view(a: &Assets, sw: i32, sh: i32) -> MapViewIn {
        MapViewIn {
            enabled: true,
            ready: true,
            map_style: 0,
            map_overlay_scale: 1.0,
            map_minimap_scale: 1.05,
            screen_position: [6000.0, 0.0],
            screen_width: sw,
            screen_height: sh,
            max_tiles_x: 8400,
            max_tiles_y: 2400,
            map: Some(crate::minimap::MapPieces::single(a.get("Map"))),
            mouse: [0, 0],
            mouse_screen: [0.0, 0.0],
            mouse_left: false,
            mouse_left_release: false,
            ignore_mouse_interface: false,
            capture_using_map: false,
            time: 0.0,
            background: bg(),
        }
    }

    fn buttons(sw: i32, mouse: [i32; 2], style: i32) -> ButtonsIn {
        ButtonsIn { enabled: true, screen_width: sw, mouse, mouse_left: false, mouse_left_release: false, ignore_mouse_interface: false, map_style: style }
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_zoom_clamp_at_three_starts_and_the_world_width_minimum() {
        // The minimum at 8400 tiles: 1024 / 8400 * 0.599 = 0.07302; at 1920 and 2560: 0.13692 and 0.18253.
        assert!(approx(clamp_fullscreen_scale(0.01, 1024, 8400), 1024.0 / 8400.0 * 0.599));
        assert!(approx(clamp_fullscreen_scale(0.01, 1920, 8400), 1920.0 / 8400.0 * 0.599));
        assert!(approx(clamp_fullscreen_scale(0.01, 2560, 8400), 2560.0 / 8400.0 * 0.599));
        // The open value 2.5 stays; 40 is clamped to 31.18; exactly 31.2 is not above 31.2 and stays.
        assert_eq!(clamp_fullscreen_scale(2.5, 1024, 8400), 2.5);
        assert_eq!(clamp_fullscreen_scale(40.0, 1024, 8400), MAX_SCALE_CLAMP);
        assert_eq!(clamp_fullscreen_scale(31.2, 1024, 8400), 31.2);
    }

    #[test]
    fn the_position_clamp_keeps_the_view_inside_the_border() {
        assert_eq!(clamp_fullscreen_pos([0.0, 0.0], 8400, 2400), [10.0, 10.0]);
        assert_eq!(clamp_fullscreen_pos([9000.0, 9000.0], 8400, 2400), [8390.0, 2381.0]);
        assert_eq!(clamp_fullscreen_pos([4200.0, 1200.0], 8400, 2400), [4200.0, 1200.0]);
    }

    #[test]
    fn open_click_sets_the_fullscreen_state_and_the_out_events() {
        let a = assets();
        let mut st = MapViewState::default();
        let mut out = MapViewOut::default();
        let mut b = begun();
        // Button 0 at (1024 - 440, 40) = (584, 40), the hover box to (616, 70). A press inside it at (600, 60).
        let mut input = buttons(1024, [600, 60], -1);
        input.mouse_left = true;
        input.mouse_left_release = true;
        draw_buttons(&mut b, &a, &input, &mut st, &mut out).unwrap();
        assert!(st.fullscreen && st.reset);
        assert_eq!(st.fullscreen_scale, FULLSCREEN_START_SCALE);
        assert_eq!(st.pylon_tile, [-1, -1]);
        assert!(out.opened_fullscreen && out.close_inventory && out.set_talk_npc_none && out.clear_npc_chat_corner_item);
        assert!(out.mouse_interface);
        // The open sound, then the hover change sound (state -1 to 0).
        assert_eq!(out.sounds, vec![SOUND_OPEN, SOUND_TICK]);
        assert_eq!(b.sprites().len(), 4, "four buttons");
        assert_eq!(b.sprites()[0].color.map(|c| (c * 255.0).round() as u8)[3], 255, "button 0 hovered: alpha 255");
        assert_eq!(st.style_mouse_over, 0);
    }

    #[test]
    fn a_button_just_outside_the_hover_boxes_does_nothing() {
        let a = assets();
        let mut st = MapViewState::default();
        let mut out = MapViewOut::default();
        let mut b = begun();
        // Below the boxes (y 70 is the last row, 71 is outside): no hover, no sound.
        let mut input = buttons(1024, [617, 71], -1);
        input.mouse_left = true;
        input.mouse_left_release = true;
        draw_buttons(&mut b, &a, &input, &mut st, &mut out).unwrap();
        assert!(!st.fullscreen && !out.opened_fullscreen && out.sounds.is_empty());
    }

    #[test]
    fn the_shared_edge_column_hits_two_buttons_as_in_vanilla() {
        // The hit boxes are inclusive: x 616 is the right edge of button 0 and the left edge of button 1 (vanilla's `<=`).
        let a = assets();
        let mut st = MapViewState::default();
        let mut out = MapViewOut::default();
        let mut input = buttons(1024, [616, 60], 0);
        input.mouse_left = true;
        input.mouse_left_release = true;
        draw_buttons(&mut begun(), &a, &input, &mut st, &mut out).unwrap();
        assert!(st.fullscreen, "button 0 opens");
        assert_eq!(out.map_style, Some(0), "button 1 sets style 0 too");
    }

    #[test]
    fn style_buttons_are_highlighted_at_200_and_a_click_writes_the_style() {
        let a = assets();
        let mut st = MapViewState { style_mouse_over: 3, ..Default::default() };
        let mut out = MapViewOut::default();
        let mut b = begun();
        // Style 1 (the minimap style): button k=2 is highlighted (200), the others 120.
        draw_buttons(&mut b, &a, &buttons(1024, [0, 0], 1), &mut st, &mut out).unwrap();
        let alphas: Vec<u8> = b.sprites().iter().map(|s| (s.color[3] * 255.0).round() as u8).collect();
        assert_eq!(alphas, vec![120, 120, 200, 120]);
        assert_eq!(st.style_mouse_over, -1, "no hover: the state changes to -1 with no sound");
        assert!(out.sounds.is_empty());
        // Click button k=3 (x = 584 + 96 = 680): style 2, sound 12 for the click and for the hover change.
        let mut click = buttons(1024, [685, 45], 1);
        click.mouse_left = true;
        click.mouse_left_release = true;
        let mut out2 = MapViewOut::default();
        let mut b2 = begun();
        draw_buttons(&mut b2, &a, &click, &mut st, &mut out2).unwrap();
        assert_eq!(out2.map_style, Some(2));
        assert_eq!(out2.sounds, vec![SOUND_TICK, SOUND_TICK]);
        assert!(!out2.opened_fullscreen);
    }

    #[test]
    fn the_hover_sound_plays_once_on_entering_and_not_on_leaving() {
        let a = assets();
        let mut st = MapViewState::default();
        let mut sounds = Vec::new();
        for mouse in [[620, 45], [621, 46], [0, 0]] {
            let mut out = MapViewOut::default();
            let mut b = begun();
            draw_buttons(&mut b, &a, &buttons(1024, mouse, 0), &mut st, &mut out).unwrap();
            sounds.push(out.sounds);
        }
        assert_eq!(sounds, vec![vec![SOUND_TICK], vec![], vec![]]);
        assert_eq!(st.style_mouse_over, -1);
    }

    #[test]
    fn a_narrow_screen_stacks_the_buttons_from_above_the_screen() {
        assert_eq!(button_pos(800, 0), [760, -200]);
        assert_eq!(button_pos(800, 3), [760, -104]);
        assert_eq!(button_pos(1024, 2), [648, 40]);
        let a = assets();
        let mut st = MapViewState::default();
        let mut out = MapViewOut::default();
        let mut b = begun();
        draw_buttons(&mut b, &a, &buttons(800, [0, 0], -1), &mut st, &mut out).unwrap();
        assert_eq!([b.sprites()[0].dst[0], b.sprites()[0].dst[1]], [760.0, -200.0]);
        assert_eq!([b.sprites()[3].dst[0], b.sprites()[3].dst[1]], [760.0, -104.0]);
    }

    #[test]
    fn the_drag_moves_the_view_against_the_mouse_and_a_press_only_sets_the_grab() {
        let a = assets();
        let mut st = MapViewState { fullscreen: true, fullscreen_scale: 4.0, fullscreen_pos: [500.0, 300.0], grab: [100.0, 100.0], ..Default::default() };
        let mut input = view(&a, 1024, 768);
        input.mouse = [110, 100];
        input.mouse_left = true;
        let mut out = MapViewOut::default();
        let mut b = begun();
        draw_map_view(&mut b, &a, &input, &mut st, &mut out).unwrap();
        // dx = 10 * 0.06255 * (16 / 4) = 2.502 to the left.
        assert!(approx(st.fullscreen_pos[0], 497.498), "got {}", st.fullscreen_pos[0]);
        assert_eq!(st.grab, [110.0, 100.0]);
        assert!(out.mouse_interface);
        // A press frame sets the grab and does not move.
        let mut press = view(&a, 1024, 768);
        press.mouse = [200, 200];
        press.mouse_left = true;
        press.mouse_left_release = true;
        let mut out2 = MapViewOut::default();
        let mut b2 = begun();
        draw_map_view(&mut b2, &a, &press, &mut st, &mut out2).unwrap();
        assert!(approx(st.fullscreen_pos[0], 497.498));
        assert_eq!(st.grab, [200.0, 200.0]);
    }

    #[test]
    fn a_captured_map_is_not_dragged() {
        let a = assets();
        let mut st = MapViewState { fullscreen: true, fullscreen_scale: 4.0, fullscreen_pos: [500.0, 300.0], grab: [100.0, 100.0], ..Default::default() };
        let mut input = view(&a, 1024, 768);
        input.mouse = [150, 100];
        input.mouse_left = true;
        input.capture_using_map = true;
        let mut out = MapViewOut::default();
        draw_map_view(&mut begun(), &a, &input, &mut st, &mut out).unwrap();
        assert_eq!(st.fullscreen_pos, [500.0, 300.0]);
    }

    #[test]
    fn the_pan_eases_by_015_and_snaps_within_a_tile() {
        // 10 tiles away: the step is 0.15 of the distance, 1.5 tiles.
        let (p, t) = pan([500.0, 300.0], Some([510.0, 300.0]), false);
        assert!(approx(p[0], 501.5) && p[1] == 300.0 && t == Some([510.0, 300.0]));
        // 1.2 tiles away: 0.15 of it is under one tile, so the step is 1 / distance and lands one tile on.
        let (p2, _) = pan([500.0, 300.0], Some([501.2, 300.0]), false);
        assert!(approx(p2[0], 501.0), "got {}", p2[0]);
        // Half a tile away: it snaps to the target and the pan ends.
        assert_eq!(pan([500.0, 300.0], Some([500.5, 300.0]), false), ([500.5, 300.0], None));
        // A press cancels the pan.
        assert_eq!(pan([500.0, 300.0], Some([510.0, 300.0]), true), ([500.0, 300.0], None));
    }

    #[test]
    fn the_reset_centres_the_view_on_the_screen() {
        let a = assets();
        let mut st = MapViewState { fullscreen: true, reset: true, pan_target: Some([9.0, 9.0]), ..Default::default() };
        let mut input = view(&a, 1024, 768);
        input.screen_position = [1600.0, 800.0];
        let mut out = MapViewOut::default();
        draw_map_view(&mut begun(), &a, &input, &mut st, &mut out).unwrap();
        // (1600 + 512) / 16 = 132 and (800 + 384) / 16 = 74.
        assert_eq!(st.fullscreen_pos, [132.0, 74.0]);
        assert!(!st.reset && st.pan_target.is_none());
    }

    #[test]
    fn the_map_rectangle_at_8400_tiles_and_scale_1() {
        // origin: -4200 + 512 + 10 = -3678 and -1200 + 384 + 10 = -806. num26 = 10 * 1 * 0.999 = 9.99.
        assert_eq!(map_origin([4200.0, 1200.0], 1.0, 1024, 768), [-3678.0, -806.0]);
        let dst = map_dst([-3678.0, -806.0], 1.0, 8400, [2000, 1800]);
        assert_eq!(dst[0], -4083, "-3678 - 40.6 * 9.99 = -4083.59, truncated");
        assert_eq!(dst[1], -855, "-806 - 5 * 9.99 = -855.95, truncated");
        assert_eq!(dst[2], 19899, "(2000 - 8.045) * 9.99 = 19899.6");
        assert_eq!(dst[3], 17983, "(1800 + 0.12) * 9.99 = 17983.2");
    }

    #[test]
    fn the_map_is_drawn_after_the_background_and_before_the_pings() {
        let a = assets();
        let mut st = MapViewState { fullscreen: true, fullscreen_scale: 4.0, fullscreen_pos: [500.0, 300.0], ..Default::default() };
        let input = view(&a, 1024, 768);
        let mut b = begun();
        let mut out = MapViewOut::default();
        draw_map_view(&mut b, &a, &input, &mut st, &mut out).unwrap();
        assert!(b.sprites().len() >= 3, "the background, the sheet, then the map's pieces");
        assert_eq!(b.sprites()[0].texture, a.get("Images/MapBG1").id);
        assert_eq!(b.sprites()[1].texture, a.get("Images/Map").id);
        assert_eq!(b.sprites()[2].texture, a.get("Map").id);
        assert_eq!(out.scale, 4.0);
        assert!(!out.batch_default);
    }

    #[test]
    fn the_gate_draws_nothing_when_the_map_is_disabled_or_not_ready() {
        let a = assets();
        for (enabled, ready) in [(false, true), (true, false)] {
            let mut st = MapViewState { fullscreen: true, ..Default::default() };
            let mut input = view(&a, 1024, 768);
            input.enabled = enabled;
            input.ready = ready;
            let mut b = begun();
            let mut out = MapViewOut::default();
            draw_map_view(&mut b, &a, &input, &mut st, &mut out).unwrap();
            assert!(b.sprites().is_empty());
            assert!(!out.mouse_interface);
        }
    }

    #[test]
    fn two_presses_within_half_a_second_give_a_ping_at_the_map_position() {
        let a = assets();
        // Scale 2, pos (500, 300) on a 1000 by 800 screen: origin = (-1000 + 500 + 20, -600 + 400 + 20) = (-480, -180).
        let mut st = MapViewState { fullscreen: true, fullscreen_scale: 2.0, fullscreen_pos: [500.0, 300.0], ..Default::default() };
        let mut first = view(&a, 1000, 800);
        first.mouse_screen = [100.0, 100.0];
        first.mouse_left = true;
        first.mouse_left_release = true;
        first.time = 1.0;
        let mut out1 = MapViewOut::default();
        draw_map_view(&mut begun(), &a, &first, &mut st, &mut out1).unwrap();
        assert_eq!(out1.ping, None, "the first press only records");
        let mut second = first;
        second.mouse_screen = [101.0, 100.0];
        second.time = 1.3;
        let mut out2 = MapViewOut::default();
        draw_map_view(&mut begun(), &a, &second, &mut st, &mut out2).unwrap();
        // ((101 + 500) / 2, (100 + 200) / 2)
        assert_eq!(out2.ping, Some([300.5, 150.0]));
        let mut late = second;
        late.time = 3.0;
        let mut out3 = MapViewOut::default();
        draw_map_view(&mut begun(), &a, &late, &mut st, &mut out3).unwrap();
        assert_eq!(out3.ping, None, "a press after half a second is not a double");
    }

    #[test]
    fn a_scale_below_one_ends_the_batch_on_the_default_state() {
        let a = assets();
        // The minimum at 8400 tiles on 1024 wide is 0.073: a stored 0.5 stays and is below 1.
        let mut st = MapViewState { fullscreen: true, fullscreen_scale: 0.5, fullscreen_pos: [500.0, 300.0], ..Default::default() };
        let mut out = MapViewOut::default();
        draw_map_view(&mut begun(), &a, &view(&a, 1024, 768), &mut st, &mut out).unwrap();
        assert!(out.batch_default);
        assert_eq!(out.scale, 0.5);
    }

    #[test]
    fn close_is_the_one_write_of_the_close_paths() {
        let mut st = MapViewState { fullscreen: true, ..Default::default() };
        close_fullscreen(&mut st);
        assert!(!st.fullscreen);
    }
}
