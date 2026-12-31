//! The in-world and overlay layers of vanilla's `DrawInterface` (plan 70, 8c1). Each function is one layer's draw, ported 1:1 from
//! pristine `Main.cs` (the method named in its doc line), on `trs_render::ui::UiBatch` (8b1). The layers read vanilla's statics:
//! the values that are not in the snapshot or the client yet are inputs (`Screen`, `PlayerView`, the flags), and each one says
//! where its value comes from in the plan (plan 70, 8c1 status). Nothing here is a new clock or a new local-player value.
//!
//! The mouse is the value the layer sees after `PlayerInput`'s zoom setter (`Main.mouseX`/`mouseY`, the world transform of
//! `SetZoom_World`): the caller passes that value. Textures are named assets (`Assets`), as vanilla's `TextureAssets.Extra[n]`.

use trs_render::ui::{UiBatch, UiError, Dst};
use trs_render::ui::Affine2;
use trs_render::{Blend, SpriteSampler};
use crate::textdraw::{draw_border_string_four_way, draw_string, draw_with_shadow, measure, FontId, TextFonts, TextInput};
use crate::slot::draw_item_coin;

use crate::draw::{color_mul, Assets, Tex};
use crate::link_points::LinkPointOut;

/// The screen and camera values a layer reads, as `Main` has them when the layer runs: `screenWidth`, `screenHeight`,
/// `screenPosition` (the camera), `mouseX`/`mouseY` after the zoom setter, and `player[myPlayer].gravDir`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub width: i32,
    pub height: i32,
    pub position: [f32; 2],
    pub mouse: [i32; 2],
    pub grav_dir: f32,
}

/// The local player's values the in-world layers read (`Player` and `Entity` fields).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerView {
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub velocity: [f32; 2],
    /// `shadowPos[2]`: the laser ruler's distance is taken from it (`Main.DrawInterface_3_LaserRuler`).
    pub shadow_pos2: [f32; 2],
    pub ruler_line: bool,
    pub ruler_grid: bool,
    /// `builderAccStatus[0]` (the ruler toggle) and `builderAccStatus[1]` (the laser ruler toggle); 0 is on.
    pub builder_ruler: i32,
    pub builder_grid: i32,
    /// `spectating`: the ruler is not drawn while a player is spectated (>= 0).
    pub spectating: i32,
    pub dead: bool,
}

impl PlayerView {
    /// `Entity.Center`.
    pub fn center(&self) -> [f32; 2] {
        [self.position[0] + self.width as f32 / 2.0, self.position[1] + self.height as f32 / 2.0]
    }

    fn speed(&self) -> f32 {
        (self.velocity[0] * self.velocity[0] + self.velocity[1] * self.velocity[1]).sqrt()
    }
}

/// `Vector2.Length`/`Distance` in f32 (XNA uses single precision).
fn length(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

/// `MathHelper.Lerp` (`a + (b - a) * t`).
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `MathHelper.Clamp`.
fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// `new Color(float r, float g, float b, float a)`: each channel is the value times 255, truncated.
fn color_f(r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    let m = |v: f32| ((v * 255.0) as i32).clamp(0, 255) as u8;
    [m(r), m(g), m(b), m(a)]
}

/// `Main.MouseWorld` (gravity normal, and reversed: the mouse's Y is taken from the bottom of the screen).
pub fn mouse_world(s: &Screen) -> [f32; 2] {
    let mut r = [s.mouse[0] as f32 + s.position[0], s.mouse[1] as f32 + s.position[1]];
    if s.grav_dir == -1.0 {
        r[1] = s.position[1] + s.height as f32 - s.mouse[1] as f32;
    }
    r
}

/// `Vector2.ToTileCoordinates` (`(int)x >> 4`, `(int)y >> 4`).
fn tile_of(v: [f32; 2]) -> [i32; 2] {
    [(v[0] as i32) >> 4, (v[1] as i32) >> 4]
}

/// `Main.ReverseGravitySupport(Vector2, float)`.
fn reverse_gravity(s: &Screen, pos: [f32; 2], height: f32) -> [f32; 2] {
    if s.grav_dir != -1.0 {
        return pos;
    }
    [pos[0], s.height as f32 - pos[1] - height]
}

fn draw_at(batch: &mut UiBatch, tex: Tex, src: Option<[i32; 4]>, pos: [f32; 2], color: [u8; 4], origin: [f32; 2]) -> Result<(), UiError> {
    batch.draw(tex.id, tex.size, src, Dst::Pos(pos), color, 0.0, origin, [1.0, 1.0], 0, 0.0)
}

/// `Main.DrawInterface_4_Ruler`: the ruler line from the player's tile to the mouse's tile, drawn as tiles of `Extra[2]`
/// (16 px rectangles, fading with the speed). Returns `rulerLineDisplayValues` when vanilla sets it (the ruler's distance text
/// reads it), or `None` where vanilla returns early.
pub fn ruler(batch: &mut UiBatch, assets: &Assets, s: &Screen, p: &PlayerView) -> Result<Option<[i32; 2]>, UiError> {
    if p.spectating >= 0 || !p.ruler_line || p.builder_ruler != 0 {
        return Ok(None);
    }
    let num = p.speed();
    let num2 = 6.0f32;
    let num3 = 2.0f32;
    if !(num <= num2) {
        return Ok(None);
    }
    let mut num4 = 1.0f32;
    if num >= num3 {
        num4 = 1.0 - (num - num3) / num2;
    }
    let mut num5 = 1i32;
    if s.mouse[0] as f32 + s.position[0] < p.center()[0] {
        num5 = -1;
    }
    let mut num6 = ((p.position[0] + (p.width / 2) as f32) as i32) / 16;
    let mut num7 = ((p.position[1] + p.height as f32 - 2.0) as i32) / 16;
    if s.grav_dir == -1.0 {
        num7 -= 1;
    }
    let mut mw = mouse_world(s);
    if (num6 - (mouse_world(s)[0] / 16.0) as i32).abs() > 0 {
        num6 += num5;
    }
    if s.grav_dir == -1.0 {
        mw[1] += 16.0;
    }
    let mw = [mw[0] / 16.0, mw[1] / 16.0];
    let mut num8 = mw[0] as i32 - num6;
    let mut num9 = mw[1] as i32 - num7;
    let display = [num8, num9];
    if num8 == 0 && num9 == 0 {
        return Ok(Some(display));
    }
    let tex = assets.get("Images/Extra_2");
    let mut src = [0i32, 0, 16, 16];
    let mut num10 = num6;
    let mut num11 = num7;
    if s.grav_dir == -1.0 {
        num11 -= 1;
    }
    let (r, g, b, alpha) = (0.24f32, 0.8f32, 0.9f32, 1.0f32);
    let num12 = 0.8f32;
    let col = |n4: f32| color_mul(color_mul(color_f(r, g, b, alpha), num12), n4);
    let tile_pos = |x: i32, y: i32| reverse_gravity(s, [x as f32 * 16.0 - s.position[0], y as f32 * 16.0 - s.position[1]], 16.0);
    draw_at(batch, tex, Some(src), tile_pos(num10, num11), col(num4), [0.0, 0.0])?;
    if num8 != 0 {
        let num13 = num8.signum();
        src[1] = if num13 == 1 { 16 } else { 32 };
        while num8 != 0 {
            num8 -= num13;
            num10 += num13;
            if num8 == 0 {
                src[1] = 0;
            }
            draw_at(batch, tex, Some(src), tile_pos(num10, num11), col(num4), [0.0, 0.0])?;
        }
    }
    if num9 == 0 {
        return Ok(Some(display));
    }
    let num14 = num9.signum();
    src[1] = if num14 == 1 { 48 } else { 64 };
    while num9 != 0 {
        num9 -= num14;
        num11 += num14;
        if num9 == 0 {
            src[1] = 0;
        }
        draw_at(batch, tex, Some(src), tile_pos(num10, num11), col(num4), [0.0, 0.0])?;
    }
    Ok(Some(display))
}

/// `Main.DrawInterface_3_LaserRuler`: the grid around the mouse's tile and the lines through it, drawn over the screen's
/// tiles (`Extra[68]`). The distance is `shadowPos[2]` to the player (vanilla overwrites the speed with it).
pub fn laser_ruler(batch: &mut UiBatch, assets: &Assets, s: &Screen, p: &PlayerView) -> Result<(), UiError> {
    if !p.ruler_grid || p.builder_grid != 0 {
        return Ok(());
    }
    let num = [p.position[0] - p.shadow_pos2[0], p.position[1] - p.shadow_pos2[1]];
    let num = length(num);
    let num2 = 6.0f32;
    let tex = assets.get("Images/Extra_68");
    let num3 = lerp(0.2, 0.7, clamp(1.0 - num / num2, 0.0, 1.0));
    // vec = screenPosition - 50, to the tile, times 16.
    let t = tile_of([s.position[0] - 50.0, s.position[1] - 50.0]);
    let mut vec = [t[0] as f32 * 16.0, t[1] as f32 * 16.0];
    let num4 = (s.width + 100) / 16;
    let num5 = (s.height + 100) / 16;
    let mt = tile_of(mouse_world(s));
    let point = [mt[0] - (vec[0] as i32) / 16, mt[1] - (vec[1] as i32) / 16];
    let color = color_mul(color_mul(color_f(0.24, 0.8, 0.9, 0.5), 0.4), num3);
    let color2 = color_mul(color_mul(color_f(1.0, 0.8, 0.9, 0.5), 0.5), num3);
    let mut rect = [0i32, 18, 18, 18];
    vec[0] -= 1.0;
    vec[1] -= 1.0;
    for i in 0..num4 {
        for j in 0..num5 {
            let mut zero = [0.0f32, 0.0];
            if i != point[0] && j != point[1] {
                if i != point[0] + 1 {
                    rect[0] = 0;
                    rect[2] = 16;
                } else {
                    rect[0] = 2;
                    rect[2] = 14;
                    zero[0] = 2.0;
                }
                if j != point[1] + 1 {
                    rect[1] = 18;
                    rect[3] = 16;
                } else {
                    rect[1] = 2;
                    rect[3] = 14;
                    zero[1] = 2.0;
                }
                let pos = reverse_gravity(s, [i as f32 * 16.0 - s.position[0] + vec[0] + zero[0], j as f32 * 16.0 - s.position[1] + vec[1] + zero[1]], 16.0);
                draw_at(batch, tex, Some(rect), pos, color, [0.0, 0.0])?;
            }
        }
    }
    rect = [0, 0, 16, 18];
    for k in 0..num4 {
        if k == point[0] {
            let pos = reverse_gravity(s, [k as f32 * 16.0 - s.position[0] + vec[0], point[1] as f32 * 16.0 - s.position[1] + vec[1]], 16.0);
            draw_at(batch, tex, Some([0, 0, 16, 16]), pos, color2, [0.0, 0.0])?;
        } else {
            let pos = reverse_gravity(s, [k as f32 * 16.0 - s.position[0] + vec[0], point[1] as f32 * 16.0 - s.position[1] + vec[1]], 16.0);
            draw_at(batch, tex, Some(rect), pos, color2, [0.0, 0.0])?;
        }
    }
    rect = [0, 0, 18, 16];
    for l in 0..num5 {
        if l != point[1] {
            let pos = reverse_gravity(s, [point[0] as f32 * 16.0 - s.position[0] + vec[0], l as f32 * 16.0 - s.position[1] + vec[1]], 16.0);
            draw_at(batch, tex, Some(rect), pos, color2, [0.0, 0.0])?;
        }
    }
    Ok(())
}

/// `Main.DrawInterface_6_TileGridOption`: the build grid cursor, a radial texture on the mouse's tile that fades with the
/// player's speed. `grid_on` is `MouseShowBuildingGrid && !SmartCursorIsUsed`; `cursor_busy` is `PlayerInput.CursorIsBusy`.
/// `alpha` is `Main.MouseBuildingGridAlpha` (the fade the layer keeps between frames). Returns the new alpha.
pub fn tile_grid(batch: &mut UiBatch, assets: &Assets, s: &Screen, p: &PlayerView, grid_on: bool, cursor_busy: bool, alpha: f32) -> Result<f32, UiError> {
    if grid_on && !p.dead && !cursor_busy {
        let num = p.speed();
        let num2 = 6.0f32;
        let value = lerp(0.0, 0.7, clamp(1.0 - num / num2, 0.0, 1.0));
        let alpha = lerp(alpha, value, 0.2);
        let value = alpha;
        if value > 0.0 {
            let t = tile_of(mouse_world(s));
            let mut position = [t[0] as f32 * 16.0, t[1] as f32 * 16.0];
            position[0] -= s.position[0];
            position[1] -= s.position[1];
            position[0] += 8.0;
            position[1] += 8.0;
            if s.grav_dir == -1.0 {
                position[1] = s.height as f32 - position[1];
            }
            let tex = assets.get("Images/UI/Radial");
            let half = [tex.size[0] as f32 / 2.0, tex.size[1] as f32 / 2.0];
            let color = color_mul(color_mul([255, 255, 255, 255], 0.5), value);
            draw_at(batch, tex, None, position, color, half)?;
        }
        Ok(alpha)
    } else {
        Ok(clamp(alpha - 0.05, 0.0, 1.0))
    }
}

/// `Main.DrawInterface_19_SignTileBubble`: the speech bubble over the sign that is being read (`Images/Chat2`), on the side of
/// the sign away from the player. `sign` is `signBubble` with `signX`/`signY` (world pixels); `text_color` is `mouseTextColor`.
pub fn sign_bubble(batch: &mut UiBatch, assets: &Assets, s: &Screen, p: &PlayerView, sign: Option<[i32; 2]>, text_color: u8) -> Result<(), UiError> {
    let Some([sign_x, sign_y]) = sign else { return Ok(()) };
    let tex = assets.get("Images/Chat2");
    let mut num = (sign_x as f32 - s.position[0]) as i32;
    let mut num2 = (sign_y as f32 - s.position[1]) as i32;
    if s.grav_dir == -1.0 {
        num2 = s.height - (sign_y as f32 - s.position[1]) as i32 - 32;
    }
    let mut fx = 0u8;
    if sign_x as f32 > p.position[0] + p.width as f32 {
        fx = 1;
        num += -8 - tex.size[0] as i32;
    } else {
        num += 8;
    }
    num2 -= 22;
    let c = text_color;
    batch.draw(
        tex.id,
        tex.size,
        Some([0, 0, tex.size[0] as i32, tex.size[1] as i32]),
        Dst::Pos([num as f32, num2 as f32]),
        [c, c, c, c],
        0.0,
        [0.0, 0.0],
        [1.0, 1.0],
        fx,
        0.0,
    )
}

/// `Main.DrawInterface_0_InterfaceLogic1`: the logic part of layer 0 (no draw). A selected item 58 in use keeps the left
/// release from being seen (`mouseLeftRelease` false). Returns the new value of `mouseLeftRelease`.
pub fn interface_logic1(selected_item: i32, using_or_reusing: bool, mouse_left_release: bool) -> bool {
    if selected_item == 58 && using_or_reusing {
        false
    } else {
        mouse_left_release
    }
}

/// `Main.DrawInterface_8_CheckF11UIHideToggle`: returns whether the layers after it run (`false` stops `DrawInterface`), and
/// sets `maxQ` (true) when the UI is hidden.
pub fn hide_ui_toggle(hide_ui: bool, max_q: &mut bool) -> bool {
    if hide_ui {
        *max_q = true;
        return false;
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------------------
// Layer 9, Wire Selection (`Main.DrawInterface_9_WireSelection`, Main.cs 47198, and `WiresUI.HandleWiresUI`, WiresUI.cs).
// ---------------------------------------------------------------------------------------------------------------------------

/// `WiresUI.Settings.MultiToolMode` flags.
pub const TOOL_RED: u32 = 1;
pub const TOOL_GREEN: u32 = 2;
pub const TOOL_BLUE: u32 = 4;
pub const TOOL_YELLOW: u32 = 8;
pub const TOOL_ACTUATOR: u32 = 0x10;
pub const TOOL_CUTTER: u32 = 0x20;

/// `WiresUI.Settings`' two statics: `ToolMode` (the multitool's selected modes; the radial toggles them) and
/// `_lastActuatorEnabled` (set by reading `DrawToolAllowActuators` with item 3611 or 3625 held). Client UI state of the layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct WiresSettings {
    pub tool_mode: u32,
    last_actuator_enabled: i32,
}

/// `WiresUI.WiresRadial`: the flower's state (`position`, `active`, `OnWiresMenu`) and the cursor area's fade (`_lineOpacity`).
/// Client UI state the layer keeps between frames (the same kind as the tile grid's alpha, decision 18).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct WiresRadial {
    pub position: [f32; 2],
    pub active: bool,
    pub on_wires_menu: bool,
    pub line_opacity: f32,
}

/// What `WiresUI` reads from vanilla's statics at one frame. The source of each is named in the plan (8c1 status, layer 9):
/// the held item is the snapshot's `hold_type` (and the stack), the rest is client input and client UI state.
/// `mouse_interface` is read and written (the radial sets it when an icon is hovered).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct WiresInput {
    /// `HeldItem.type` (`inventory[selectedItem].type`) and `HeldItem.IsAir`.
    pub held_type: i32,
    pub held_is_air: bool,
    pub drawing_player_chat: bool,
    pub dead: bool,
    /// `Main.mouseItem.type`.
    pub mouse_item_type: i32,
    pub cursor_item_icon_enabled: bool,
    pub cursor_item_icon_id: i32,
    pub using_gamepad: bool,
    pub mouse_interface: bool,
    pub last_mouse_interface: bool,
    pub ingame_options_window: bool,
    /// `Main.InGameUI.IsVisible`.
    pub ingame_ui_visible: bool,
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    pub lock_gamepad_tile_use_button: bool,
    pub no_throw: i32,
    pub hovering_over_npc: bool,
    pub talk_npc: i32,
    pub smart_interact_showing_genuine: bool,
    pub smart_cursor_wanted: bool,
    pub screen: [i32; 2],
    /// `Main.MouseScreen` after the UI zoom setter.
    pub mouse_screen: [f32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub thumbstick_left: [f32; 2],
    pub thumbstick_right: [f32; 2],
    pub gamepad_cursor_alpha: f32,
}

impl WiresSettings {
    /// `ToolMode` as given, `_lastActuatorEnabled` at its start value 0.
    pub fn new(tool_mode: u32) -> Self {
        WiresSettings { tool_mode, last_actuator_enabled: 0 }
    }

    /// `Settings.DrawToolModeUI`.
    fn draw_tool_mode_ui(&self, i: &WiresInput) -> bool {
        !i.held_is_air && (i.held_type == 3611 || i.held_type == 3625)
    }

    /// `Settings.DrawToolAllowActuators` (it keeps the last wrench held).
    fn draw_tool_allow_actuators(&mut self, i: &WiresInput) -> bool {
        if i.held_type == 3611 {
            self.last_actuator_enabled = 2;
        }
        if i.held_type == 3625 {
            self.last_actuator_enabled = 1;
        }
        self.last_actuator_enabled == 2
    }
}

fn sign_f(v: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// `Vector2.Distance` (single precision).
fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    length([a[0] - b[0], a[1] - b[1]])
}

/// `Utils.RotatedBy` of `Vector2.UnitX` times `scale` (the cosine and sine are taken in double and cut to single).
fn unit_x_rotated(radians: f32, scale: f32) -> [f32; 2] {
    let c = (radians as f64).cos() as f32;
    let s = (radians as f64).sin() as f32;
    [c * scale, s * scale]
}

/// `MathHelper.WrapAngle`.
fn wrap_angle(angle: f32) -> f32 {
    let pi = std::f32::consts::PI;
    if angle > -pi && angle <= pi {
        return angle;
    }
    let a = angle % std::f32::consts::TAU;
    if a <= -pi {
        a + std::f32::consts::TAU
    } else if a > pi {
        a - std::f32::consts::TAU
    } else {
        a
    }
}

/// `Utils.AngleTowards`.
fn angle_towards(cur: f32, target: f32, max_change: f32) -> f32 {
    let pi = std::f32::consts::PI;
    let mut cur = wrap_angle(cur);
    let target = wrap_angle(target);
    if cur < target {
        if target - cur > pi {
            cur += pi * 2.0;
        }
    } else if cur - target > pi {
        cur -= pi * 2.0;
    }
    cur += clamp(target - cur, 0.0 - max_change, max_change);
    wrap_angle(cur)
}

/// `Color.Lerp` (FNA: the amount is clamped, each channel is `(int)MathHelper.Lerp`).
fn color_lerp(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let t = clamp(t, 0.0, 1.0);
    let ch = |x: u8, y: u8| (lerp(x as f32, y as f32, t) as i32).clamp(0, 255) as u8;
    [ch(a[0], b[0]), ch(a[1], b[1]), ch(a[2], b[2]), ch(a[3], b[3])]
}

impl WiresRadial {
    /// `WiresRadial.Update`: `FlowerUpdate` then `LineUpdate`.
    pub fn update(&mut self, settings: &mut WiresSettings, i: &WiresInput) {
        self.flower_update(settings, i);
        self.line_update(settings, i);
    }

    fn line_update(&mut self, settings: &mut WiresSettings, i: &WiresInput) {
        let mut value = true;
        let mut min = 0.75f32;
        if !settings.draw_tool_mode_ui(i) || i.drawing_player_chat {
            value = false;
            min = 0.0;
        }
        if i.dead || i.mouse_item_type > 0 {
            self.line_opacity = 0.0;
            return;
        }
        if i.cursor_item_icon_enabled && i.cursor_item_icon_id != 0 && i.cursor_item_icon_id != 3625 {
            self.line_opacity = 0.0;
            return;
        }
        if (!i.cursor_item_icon_enabled
            && ((!i.using_gamepad && !settings.draw_tool_allow_actuators(i)) || i.mouse_interface || i.last_mouse_interface))
            || i.ingame_options_window
            || i.ingame_ui_visible
        {
            self.line_opacity = 0.0;
            return;
        }
        let num = clamp(self.line_opacity + 0.05 * if value { 1.0 } else { -1.0 }, min, 1.0);
        self.line_opacity += 0.05 * sign_f(num - self.line_opacity);
        if (self.line_opacity - num).abs() < 0.05 {
            self.line_opacity = num;
        }
    }

    fn flower_update(&mut self, settings: &mut WiresSettings, i: &WiresInput) {
        if !settings.draw_tool_mode_ui(i) {
            self.active = false;
            return;
        }
        if (i.mouse_interface || i.last_mouse_interface) && !self.on_wires_menu {
            self.active = false;
            return;
        }
        if i.dead || i.mouse_item_type > 0 {
            self.active = false;
            self.on_wires_menu = false;
            return;
        }
        self.on_wires_menu = false;
        if !i.mouse_right
            || !i.mouse_right_release
            || i.lock_gamepad_tile_use_button
            || i.no_throw != 0
            || i.hovering_over_npc
            || i.talk_npc != -1
        {
            return;
        }
        if self.active {
            self.active = false;
        } else if !i.smart_interact_showing_genuine {
            self.active = true;
            self.position = i.mouse_screen;
            if i.using_gamepad && i.smart_cursor_wanted {
                self.position = [i.screen[0] as f32 / 2.0, i.screen[1] as f32 / 2.0];
            }
        }
    }

    /// `WiresRadial.Draw`: the flower, then the cursor area.
    pub fn draw(&mut self, batch: &mut UiBatch, assets: &Assets, settings: &mut WiresSettings, i: &mut WiresInput) -> Result<(), UiError> {
        self.draw_flower(batch, assets, settings, i)?;
        self.draw_cursor_area(batch, assets, settings, i)
    }

    fn draw_flower(&mut self, batch: &mut UiBatch, assets: &Assets, settings: &mut WiresSettings, i: &mut WiresInput) -> Result<(), UiError> {
        if !self.active {
            return Ok(());
        }
        let mut vector = i.mouse_screen;
        let vector2 = self.position;
        if i.using_gamepad && i.smart_cursor_wanted {
            vector = if i.thumbstick_right != [0.0, 0.0] {
                [self.position[0] + i.thumbstick_right[0] * 40.0, self.position[1] + i.thumbstick_right[1] * 40.0]
            } else if i.thumbstick_left != [0.0, 0.0] {
                [self.position[0] + i.thumbstick_left[0] * 40.0, self.position[1] + i.thumbstick_left[1] * 40.0]
            } else {
                self.position
            };
        }
        let vector3 = [vector[0] - vector2[0], vector[1] - vector2[1]];
        let num = (vector3[1] as f64).atan2(vector3[0] as f64) as f32;
        let num2 = length(vector3);
        let mut flag = false;
        let allow = settings.draw_tool_allow_actuators(i);
        let num3 = 4.0 + if allow { 1.0 } else { 0.0 };
        let num4 = if allow { 11.0f32 } else { -0.5f32 };
        let pi = std::f32::consts::PI;
        for k in 0..6i32 {
            if !allow && k == 5 {
                continue;
            }
            let mut flag2 = (settings.tool_mode & (1u32 << k)) != 0;
            if k == 5 {
                flag2 = settings.tool_mode & TOOL_ACTUATOR != 0;
            }
            let mut vector4 = [vector2[0] + 45.0 * (k as f32 - 1.5), vector2[1]];
            match k {
                0..=3 => {
                    let mut num5 = k as f32;
                    if k == 0 {
                        num5 = 3.0;
                    }
                    if k == 3 {
                        num5 = 0.0;
                    }
                    let r = unit_x_rotated(num5 * (pi * 2.0) / num3 - pi / num4, 45.0);
                    vector4 = [vector2[0] + r[0], vector2[1] + r[1]];
                }
                5 => {
                    let r = unit_x_rotated((k - 1) as f32 * (pi * 2.0) / num3 - pi / num4, 45.0);
                    vector4 = [vector2[0] + r[0], vector2[1] + r[1]];
                }
                4 => {
                    flag2 = false;
                    vector4 = vector2;
                }
                _ => {}
            }
            let mut flag3 = false;
            match k {
                4 => flag3 = num2 < 20.0,
                0 | 1 | 2 | 3 | 5 => {
                    let d = [vector4[0] - vector2[0], vector4[1] - vector2[1]];
                    let rot = (d[1] as f64).atan2(d[0] as f64) as f32;
                    let value = angle_towards(rot, num, pi * 2.0 / (num3 * 2.0)) - num;
                    if num2 >= 20.0 && value.abs() < 0.01 {
                        flag3 = true;
                    }
                }
                _ => {}
            }
            if !i.using_gamepad {
                flag3 = distance(vector4, vector) < 19.0;
            }
            if flag {
                flag3 = false;
            }
            if flag3 {
                flag = true;
            }
            let cutter = settings.tool_mode & TOOL_CUTTER != 0;
            let value2 = assets.get(&format!("Images/UI/Wires_{}", (if cutter { 8 } else { 0 }) + flag3 as i32));
            let tex2 = match k {
                0..=3 => assets.get(&format!("Images/UI/Wires_{}", 2 + k)),
                4 => assets.get(&format!("Images/UI/Wires_{}", if cutter { 7 } else { 6 })),
                _ => assets.get("Images/UI/Wires_10"),
            };
            let mut color = [255u8, 255, 255, 255];
            let mut color2 = [255u8, 255, 255, 255];
            if !flag2 && k != 4 {
                if flag3 {
                    color2 = [120, 120, 120, 255];
                    color = [200, 200, 200, 255];
                } else {
                    color2 = [80, 80, 80, 255];
                    color = [100, 100, 100, 255];
                }
            }
            if flag3 {
                if i.mouse_left && i.mouse_left_release {
                    settings.tool_mode ^= match k {
                        0 => TOOL_RED,
                        1 => TOOL_GREEN,
                        2 => TOOL_BLUE,
                        3 => TOOL_YELLOW,
                        4 => TOOL_CUTTER,
                        _ => TOOL_ACTUATOR,
                    };
                }
                i.mouse_interface = true;
                self.on_wires_menu = true;
            }
            let half = |t: Tex| [t.size[0] as f32 / 2.0, t.size[1] as f32 / 2.0];
            batch.draw(value2.id, value2.size, None, Dst::Pos(vector4), color, 0.0, half(value2), [1.0, 1.0], 0, 0.0)?;
            batch.draw(tex2.id, tex2.size, None, Dst::Pos(vector4), color2, 0.0, half(tex2), [1.0, 1.0], 0, 0.0)?;
        }
        if i.mouse_left && i.mouse_left_release && !flag {
            self.active = false;
        }
        Ok(())
    }

    fn draw_cursor_area(&mut self, batch: &mut UiBatch, assets: &Assets, settings: &mut WiresSettings, i: &WiresInput) -> Result<(), UiError> {
        if self.active || self.line_opacity == 0.0 {
            return Ok(());
        }
        let gp = if i.using_gamepad { 1.0f32 } else { 0.0 };
        let mut vector = [i.mouse_screen[0] + (10.0 - 9.0 * gp), i.mouse_screen[1] + 25.0];
        let color = [50u8, 50, 50, 255];
        let allow = settings.draw_tool_allow_actuators(i);
        if !allow {
            if !i.using_gamepad {
                vector = [vector[0] - 20.0, vector[1] + 10.0];
            } else {
                vector = [vector[0], vector[1] + 10.0];
            }
        }
        let tex = assets.get("Images/UI/BuilderIcons");
        let rect = [140, 2, 6, 6];
        let rect2 = [148, 2, 6, 6];
        let rect3 = [128, 0, 10, 10];
        let num = 1.0f32;
        let mut num2 = self.line_opacity;
        if i.using_gamepad {
            num2 *= i.gamepad_cursor_alpha;
        }
        for k in 0..5i32 {
            if !allow && k == 4 {
                continue;
            }
            let num3 = num2;
            let mut vec = [vector[0] + 45.0 * (k as f32 - 1.5), vector[1]];
            let num4 = match k {
                0 => 3,
                1 => 2,
                2 => 1,
                3 => 0,
                _ => 5,
            };
            let mut num5 = num4;
            match num5 {
                2 => num5 = 1,
                1 => num5 = 2,
                _ => {}
            }
            let mut flag2 = (settings.tool_mode & (1u32 << num5)) != 0;
            if num5 == 5 {
                flag2 = settings.tool_mode & TOOL_ACTUATOR != 0;
            }
            let mut color2 = [255u8, 105, 180, 255]; // Color.HotPink
            match num4 {
                0 => color2 = [253, 58, 61, 255],
                1 => color2 = [83, 180, 253, 255],
                2 => color2 = [83, 253, 153, 255],
                3 => color2 = [253, 254, 83, 255],
                5 => color2 = [245, 245, 245, 255], // Color.WhiteSmoke
                _ => {}
            }
            if !flag2 {
                color2 = color_lerp(color2, [0, 0, 0, 255], 0.65);
            }
            if allow {
                match num4 {
                    0 => vec = [vector[0] + -12.0 * num, vector[1] + 0.0 * num],
                    3 => vec = [vector[0] + 12.0 * num, vector[1] + 0.0 * num],
                    1 => vec = [vector[0] + -6.0 * num, vector[1] + 12.0 * num],
                    2 => vec = [vector[0] + 6.0 * num, vector[1] + 12.0 * num],
                    5 => vec = [vector[0] + 0.0 * num, vector[1] + 0.0 * num],
                    _ => {}
                }
            } else {
                let num6 = 0.7f32;
                match num4 {
                    0 => vec = [vector[0] + 0.0 * num * num6, vector[1] + -12.0 * num * num6],
                    3 => vec = [vector[0] + 12.0 * num * num6, vector[1] + 0.0 * num * num6],
                    1 => vec = [vector[0] + -12.0 * num * num6, vector[1] + 0.0 * num * num6],
                    2 => vec = [vector[0] + 0.0 * num * num6, vector[1] + 12.0 * num * num6],
                    _ => {}
                }
            }
            vec = [(vec[0] as i32) as f32, (vec[1] as i32) as f32]; // Utils.Floor: a cast to int (truncates)
            let origin = |r: [i32; 4]| [r[2] as f32 / 2.0, r[3] as f32 / 2.0];
            batch.draw(tex.id, tex.size, Some(rect3), Dst::Pos(vec), color_mul(color, num3), 0.0, origin(rect3), [1.0, 1.0], 0, 0.0)?;
            batch.draw(tex.id, tex.size, Some(rect), Dst::Pos(vec), color_mul(color2, num3), 0.0, origin(rect), [1.0, 1.0], 0, 0.0)?;
            if settings.tool_mode & TOOL_CUTTER != 0 {
                batch.draw(tex.id, tex.size, Some(rect2), Dst::Pos(vec), color_mul(color, num3), 0.0, origin(rect2), [1.0, 1.0], 0, 0.0)?;
            }
        }
        Ok(())
    }
}

/// `Main.DrawInterface_9_WireSelection`: when the UI is not hidden the golf power bar and the golf ball indicator draw first
/// (`golf` is that part: 8c2 ports it; it draws nothing without a golf club), then `WiresUI.HandleWiresUI` (update, draw).
pub fn wire_selection(
    batch: &mut UiBatch,
    assets: &Assets,
    radial: &mut WiresRadial,
    settings: &mut WiresSettings,
    input: &mut WiresInput,
    hide_ui: bool,
    golf: impl FnOnce(&mut UiBatch) -> Result<(), UiError>,
) -> Result<(), UiError> {
    if !hide_ui {
        golf(batch)?;
    }
    radial.update(settings, input);
    radial.draw(batch, assets, settings, input)
}

// ---------------------------------------------------------------------------------------------------------------------------
// Layer 12, Fancy UI (`Main.DrawInterface_12_IngameFancyUI`, Main.cs 47150, and `IngameFancyUI.Draw`, IngameFancyUI.cs).
// ---------------------------------------------------------------------------------------------------------------------------

/// The parts of the fancy UI layer that other steps own. Every method is a call vanilla makes from `IngameFancyUI.Draw`;
/// the layer calls them in vanilla's order. The bars (`GUIBarsDraw`) are 8c2, `DrawMouseOver` and `DrawCursor` 8e1, the
/// virtual keyboard state 8g4b; `GUIChatDraw` is 8b4's chat (host side).
pub trait FancyUiHost {
    /// `Main.inFancyUI`.
    fn in_fancy_ui(&self) -> bool;
    /// `Main.gameMenu`.
    fn game_menu(&self) -> bool;
    /// `UIVirtualKeyboard.KeyboardContext` when the current state is a `UIVirtualKeyboard`, else `None`.
    fn virtual_keyboard_context(&self) -> Option<i32>;
    fn screen_width(&self) -> i32;
    fn using_gamepad(&self) -> bool;
    /// `Main.mouseText = false`.
    fn clear_mouse_text(&mut self);
    /// `player.mouseInterface = true` (the interface has an element under the mouse).
    fn set_mouse_interface(&mut self);
    fn gui_bars_draw(&mut self, batch: &mut UiBatch) -> Result<(), UiError>;
    fn gui_chat_draw(&mut self, batch: &mut UiBatch) -> Result<(), UiError>;
    fn draw_mouse_over(&mut self, batch: &mut UiBatch) -> Result<(), UiError>;
    /// `Main.DrawCursor(Main.DrawThickCursor())`.
    fn draw_cursor(&mut self, batch: &mut UiBatch) -> Result<(), UiError>;
    /// `Main.InGameUI.SetState(null)`.
    fn clear_ingame_ui_state(&mut self);
}

/// `IngameFancyUI.Draw`. Returns vanilla's result (true only while a virtual keyboard shows, a gamepad screen of 1705 or
/// more, or no gamepad). `ui_under_mouse` is `Main.InGameUI.IsElementUnderMouse()`. `begin` re-opens the batch the way the
/// layer does (`Begin(Deferred, AlphaBlend, SamplerStateForCursor, ..., UIScaleMatrix)`).
pub fn ingame_fancy_ui_draw(
    batch: &mut UiBatch,
    host: &mut impl FancyUiHost,
    ui_under_mouse: bool,
    begin: impl Fn(&mut UiBatch) -> Result<(), UiError>,
) -> Result<bool, UiError> {
    let mut result = false;
    let keyboard = host.virtual_keyboard_context().filter(|c| *c > 0);
    if keyboard.is_some() {
        if !host.in_fancy_ui() {
            host.clear_ingame_ui_state();
        }
        if host.screen_width() >= 1705 || !host.using_gamepad() {
            result = true;
        }
    }
    if !host.game_menu() {
        host.clear_mouse_text();
        if ui_under_mouse {
            host.set_mouse_interface();
        }
        host.gui_bars_draw(batch)?;
        if keyboard.is_some() {
            host.gui_chat_draw(batch)?;
        }
        if !host.in_fancy_ui() {
            host.clear_ingame_ui_state();
        }
        host.draw_mouse_over(batch)?;
        batch.end()?;
        begin(batch)?;
        host.draw_cursor(batch)?;
    }
    Ok(result)
}

/// `Main.DrawInterface_12_IngameFancyUI`: ends the layer's batch, begins the cursor-sampler batch (`LinearClamp`, the UI
/// matrix), draws the fancy `UserInterface`'s current state (`InGameUI.Draw`: laid out when dirty, then drawn), and, when the
/// fancy UI is open, `IngameFancyUI.Draw`. Returns the layer's result: false stops the layers after it (every open fancy UI
/// that is not a virtual keyboard).
pub fn fancy_ui_layer(
    batch: &mut UiBatch,
    ui: &mut crate::user_interface::UserInterface,
    input: crate::draw::DrawInput,
    host: &mut impl FancyUiHost,
    begin: impl Fn(&mut UiBatch) -> Result<(), UiError>,
) -> Result<bool, UiError> {
    batch.end()?;
    begin(batch)?;
    if let Some(state) = ui.current_state() {
        if ui.is_state_dirty {
            ui.tree.recalculate(state);
            ui.is_state_dirty = false;
        }
        crate::draw::draw_tree(&mut ui.tree, state, input, batch)?;
    }
    if host.in_fancy_ui() {
        let under = ui.is_element_under_mouse();
        if !ingame_fancy_ui_draw(batch, host, under, begin)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_gravity_only_flips_when_reversed() {
        let s = Screen { width: 800, height: 600, position: [0.0, 0.0], mouse: [0, 0], grav_dir: 1.0 };
        assert_eq!(reverse_gravity(&s, [10.0, 20.0], 16.0), [10.0, 20.0]);
        let r = Screen { grav_dir: -1.0, ..s };
        assert_eq!(reverse_gravity(&r, [10.0, 20.0], 16.0), [10.0, 600.0 - 20.0 - 16.0]);
    }

    #[test]
    fn tile_is_a_shift_for_positive_coordinates() {
        assert_eq!(tile_of([6192.0, 4592.0]), [387, 287]);
        assert_eq!(tile_of([15.9, 16.0]), [0, 1]);
    }

    #[test]
    fn interface_logic_clears_the_release_only_for_item_58_in_use() {
        assert!(!interface_logic1(58, true, true));
        assert!(interface_logic1(58, false, true));
        assert!(interface_logic1(3, true, true));
    }

    #[test]
    fn hide_ui_stops_the_layers_and_sets_max_q() {
        let mut max_q = false;
        assert!(hide_ui_toggle(false, &mut max_q));
        assert!(!max_q);
        assert!(!hide_ui_toggle(true, &mut max_q));
        assert!(max_q);
    }
}

/// One NPC slot as layer 1_2 reads it (`npc[i]`): `active`, `position` (top-left, world pixels), `width` and `height`
/// (`Hitbox` is `(int)position`, the size; `Center` is the position plus half the size).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcMark {
    pub active: bool,
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
}

/// `Main.DrawInterface_1_2_DrawEntityMarkersInWorld` (plan 70, 8c1 part 3): one `Extra[199]` marker on each NPC that is on
/// screen and is the local player's `MinionAttackTargetNPC` (`minion_target`, a slot index, -1 for none), when the local player
/// is alive and holds a summon item (`held_summon`, `HeldItem.summon`). The frame is `(int)(GlobalTimeWrappedHourly * 10) % 4`
/// of the 1 x 4 strip, drawn at 0.7 white with the alpha halved. `time_hourly` is `Main.GlobalTimeWrappedHourly`.
pub fn entity_markers(
    batch: &mut UiBatch,
    assets: &Assets,
    s: &Screen,
    p: &PlayerView,
    held_summon: bool,
    npcs: &[NpcMark],
    minion_target: i32,
    time_hourly: f32,
) -> Result<(), UiError> {
    if p.dead || !held_summon {
        return Ok(());
    }
    let tex = assets.get("Images/Extra_199");
    // `new Rectangle((int)screenPosition.X, (int)screenPosition.Y, screenWidth, screenHeight)` and `Rectangle.Intersects`.
    let (vx, vy, vw, vh) = (s.position[0] as i32, s.position[1] as i32, s.width, s.height);
    for (i, n) in npcs.iter().enumerate() {
        if !n.active {
            continue;
        }
        let (hx, hy) = (n.position[0] as i32, n.position[1] as i32);
        if !(hx < vx + vw && hx + n.width > vx && hy < vy + vh && hy + n.height > vy) {
            continue;
        }
        let center = [n.position[0] + n.width as f32 / 2.0, n.position[1] + n.height as f32 / 2.0];
        let mut v = [center[0] - s.position[0], center[1] - s.position[1]];
        if s.grav_dir == -1.0 {
            v[1] = s.height as f32 - v[1];
        }
        if i as i32 == minion_target {
            let frame_y = ((time_hourly * 10.0) as i32) % 4;
            // `Texture2D.Frame(1, 4, 0, frameY, 0, -2)`: the strip's width, a quarter of its height less 2.
            let fw = tex.size[0] as i32;
            let fh = tex.size[1] as i32 / 4;
            let src = [0, frame_y * tex.size[1] as i32 / 4, fw, fh - 2];
            let origin = [src[2] as f32 / 2.0, src[3] as f32 / 2.0];
            let c = color_mul([255, 255, 255, 255], 0.7);
            let c = [c[0], c[1], c[2], c[3] / 2];
            batch.draw(tex.id, tex.size, Some(src), Dst::Pos(v), c, 0.0, origin, [1.0, 1.0], 0, 0.0)?;
        }
    }
    Ok(())
}

/// `SmartCursorHelper.LockedDesiredDirection`'s table: `Main.SmartCursorDirectionLocks` (Main.cs 68212), in vanilla's order.
pub const SMART_CURSOR_DIRECTION_LOCKS: [[i32; 2]; 8] = [[0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1]];

/// The smart cursor's values as layer 2 reads them (plan 70, 8c1 part 3). `showing`, `x`, `y` and `locked` are the v39
/// snapshot's `SmartCursorShowing`, `SmartCursorX`/`Y` and `LockedDesiredDirection`. The lighting colour and the tile at the
/// locked target are client-side reads the port takes as inputs (`Lighting.GetColor` and `PlaceThing_IsReplaceableBlock`,
/// the same gap as layer 14); their values come from the vanilla fixture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmartCursorInput {
    pub showing: bool,
    pub x: i32,
    pub y: i32,
    pub locked: Option<[i32; 2]>,
    /// `Lighting.GetColor(SmartCursorX, SmartCursorY) * 1f`, as RGBA bytes.
    pub lighting: [u8; 4],
    /// `Main.tile[X + dx, Y + dy].active()` for the locked direction.
    pub locked_tile_active: bool,
    /// `LocalPlayer.PlaceThing_IsReplaceableBlock(tile)` for that tile.
    pub locked_tile_replaceable: bool,
}

/// `Main.buffColor(newColor, R, G, B, A)`: each channel is `(byte)((float)(int)channel * factor)`.
fn buff_color(c: [u8; 4], r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    let m = |v: u8, f: f32| (v as f32 * f) as u8;
    [m(c[0], r), m(c[1], g), m(c[2], b), m(c[3], a)]
}

/// `Main.DrawInterface_2_SmartCursorTargets` -> `DrawSmartCursor` (Main.cs 47617, plan 70, 8c1 part 3): the eight 1-pixel
/// squares of the target (8 px each: the dim square, then the bright edges), and the arrow of the locked direction when the
/// target is free (`num2 >= 0 && !active`) or replaceable. Not drawn while the cursor is hidden or the player is dead.
pub fn smart_cursor_targets(batch: &mut UiBatch, assets: &Assets, s: &Screen, p: &PlayerView, sc: &SmartCursorInput, time_hourly: f32) -> Result<(), UiError> {
    if !sc.showing || p.dead {
        return Ok(());
    }
    let mut v = [sc.x as f32 * 16.0 - s.position[0], sc.y as f32 * 16.0 - s.position[1]];
    if s.grav_dir == -1.0 {
        v[1] = s.height as f32 - v[1] - 16.0;
    }
    let mp = assets.get("Images/MagicPixel");
    let src = Some([0, 0, 1, 1]);
    // The four dim squares: r 1, g 0.9, b 0.1, a 1, then the factor 0.6 (num).
    let dim = color_mul(buff_color(sc.lighting, 1.0, 0.9, 0.1, 1.0), 0.6);
    for off in [[0.0, 0.0], [8.0, 0.0], [0.0, 8.0], [8.0, 8.0]] {
        batch.draw(mp.id, mp.size, src, Dst::Pos([v[0] + off[0], v[1] + off[1]]), dim, 0.0, [0.0, 0.0], [8.0, 8.0], 0, 0.0)?;
    }
    // The four bright edges: b 0.3, g 0.95, a 1 and factor 1.
    let bright = buff_color(sc.lighting, 1.0, 0.95, 0.3, 1.0);
    let edges: [([f32; 2], [f32; 2]); 4] = [
        ([-2.0, 0.0], [2.0, 16.0]),
        ([16.0, 0.0], [2.0, 16.0]),
        ([0.0, -2.0], [16.0, 2.0]),
        ([0.0, 16.0], [16.0, 2.0]),
    ];
    for (off, scale) in edges {
        batch.draw(mp.id, mp.size, src, Dst::Pos([v[0] + off[0], v[1] + off[1]]), bright, 0.0, [0.0, 0.0], scale, 0, 0.0)?;
    }
    // The arrow: `SmartCursorArrow` frame num2 of 8, white, where the target is free or replaceable.
    if let Some([dx, dy]) = sc.locked {
        let num2 = SMART_CURSOR_DIRECTION_LOCKS.iter().position(|d| *d == [dx, dy]).map_or(-1, |i| i as i32);
        if (num2 >= 0 && !sc.locked_tile_active) || sc.locked_tile_replaceable {
            let arrow = assets.get("Images/UI/SmartCursorArrow");
            let frame_w = arrow.size[0] as i32 / 8;
            let flag = num2 % 2 == 1;
            // `(float)((double)GlobalTimeWrappedHourly / 0.9 % 1.0)` and `2f - 2f * (float)Math.Sin(num3 * MathF.PI)`.
            let num3 = ((time_hourly as f64 / 0.9) % 1.0) as f32;
            let num4 = 2.0f32 - 2.0f32 * ((num3 * std::f32::consts::PI) as f64).sin() as f32;
            let d = [dx as f32, dy as f32];
            let k = if flag { 16.0 } else { 20.0 };
            let pos = [v[0] + d[0] * k + d[0] * num4, v[1] + d[1] * k + d[1] * num4];
            let src = Some([num2 * frame_w, 0, frame_w, arrow.size[1] as i32]);
            batch.draw(arrow.id, arrow.size, src, Dst::Pos(pos), [255, 255, 255, 255], 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// Layer 14: entity health bars (plan 70, 8c1 part 4). `DrawInterface_14_EntityHealthBars` (Main.cs 46806) with
// `DrawHealthBar` (22134), `NPCAddHeight` (22227), `DrawInterface_Healthbar_Worm` (47135) and the notification icon of
// `Utils.DrawNotificationIcon` (Utils.cs 445). Named hooks, NOT drawn here: the gamepad lock-on plate (step 9), the DD2
// wave countdown of type 548 (the event timer is not in the snapshot) and the player bars (the player's `netOffset` and
// `ghost` are not in the snapshot). Named in plan 70, 8c1 part 4.
// ---------------------------------------------------------------------------------------------------------------------

/// The client-side reads of the health bar layer: `Lighting.Brightness`, `Lighting.GetColor` and `Collision.CanHit`. The
/// client's lighting and collision are not in the UI draw yet (the same gap as layer 2); the fixture passes the values vanilla
/// gives in the probe run.
pub trait HealthBarReads {
    /// `Lighting.Brightness(x, y)`.
    fn brightness(&self, x: i32, y: i32) -> f32;
    /// `Lighting.GetColor(tile)` as RGBA bytes.
    fn lighting(&self, tile: [i32; 2]) -> [u8; 4];
    /// `Collision.CanHit(a, 1, 1, b, 1, 1)`.
    fn can_hit(&self, a: [f32; 2], b: [f32; 2]) -> bool;
}

/// One NPC row as layer 14 reads it: the NPC fields of the v40 snapshot (`ShowLife`, `nameOver`, `netOffset`, `realLife`,
/// `shimmerTransparency`, `homeless`, the indicator) and the fields the snapshot already carries. `position` is the position
/// before the layer's `netOffset` add.
#[derive(Clone, Debug, PartialEq)]
pub struct NpcBar {
    pub active: bool,
    pub type_: i32,
    pub life: i32,
    pub life_max: i32,
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub gfx_off_y: f32,
    pub ai0: f32,
    pub scale: f32,
    pub show_life: bool,
    pub name_over: f32,
    pub net_offset: [f32; 2],
    pub real_life: i32,
    pub shimmer_transparency: f32,
    pub homeless: bool,
    pub show_indicator: bool,
    /// `townNPC`: NOT in the v40 snapshot (a named gap, plan 70 8c1 part 4). `NPCAddHeight` reads it only when `ai0 == 5`.
    pub town_npc: bool,
    /// `NPCID.Sets.IsTownSlime[type]`: the client's type table.
    pub town_slime: bool,
}

/// The world values layer 14 reads besides the NPC rows: `HealthBarDrawSettings` (0 off, 1 above, 2 below), `Main.expertMode`
/// (NOT in the v40 snapshot, a named gap: it only gates type 266) and `Main.GlobalTimeWrappedHourly` (the icon's clock).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarWorld {
    pub settings: i32,
    pub expert_mode: bool,
    pub time_hourly: f32,
}

/// `(int)(v / 16f)`, the tile index of a world coordinate.
fn tile_index(v: f32) -> i32 {
    (v / 16.0f32) as i32
}

/// `Entity.Center` of an NPC row.
fn npc_center(n: &NpcBar) -> [f32; 2] {
    [n.position[0] + n.width as f32 / 2.0, n.position[1] + n.height as f32 / 2.0]
}

/// The tile a bar reads its brightness at: `(int)((X + width / 2) / 16)` and `(int)((Y + height / 2 + gfxOffY) / 16)`.
fn npc_bar_tile(n: &NpcBar, pos: [f32; 2]) -> [i32; 2] {
    [tile_index(pos[0] + (n.width / 2) as f32), tile_index(pos[1] + (n.height / 2) as f32 + n.gfx_off_y)]
}

/// The scale of the bars of 1.5 (the table of `DrawInterface_14_EntityHealthBars`, Main.cs 46830-46920, not the destroyers).
fn bar_scale(t: i32) -> f32 {
    match t {
        4 | 35 | 36 | 50 | 113 | 114 | 125..=131 | 222 | 245..=249 | 262 | 266 | 564 | 565 | 551 | 576 | 577 | 87 | 510 | 454 | 621 | 439 | 370 => 1.5,
        _ => 1.0,
    }
}

/// `Main.NPCAddHeight(theNPC)` (Main.cs 22227): the height of an NPC's bar above its hitbox, times its scale.
pub fn npc_add_height(n: &NpcBar) -> f32 {
    let t = n.type_;
    let mut num: f32 = match t {
        125 => 30.0,
        54 => 2.0,
        205 => 8.0,
        182 => 24.0,
        178 => 2.0,
        126 => 30.0,
        6 | 173 => 26.0,
        94 => 14.0,
        7..=9 => 13.0,
        98..=100 => 13.0,
        95..=97 => 13.0,
        10..=12 => 8.0,
        13..=15 => 26.0,
        175 => 4.0,
        520 => 2.0,
        412..=414 => 18.0,
        48 => 32.0,
        49 | 51 => 4.0,
        60 => 10.0,
        62 | 66 | 156 => 14.0,
        63 | 64 | 103 => 4.0,
        65 => 5.0,
        69 => 4.0,
        70 => -4.0,
        72 => -2.0,
        83 | 84 => 20.0,
        150 | 151 | 158 => 10.0,
        152 => 6.0,
        153 | 154 => 2.0,
        165 | 237 | 238 | 240 | 531 => 10.0,
        39..=41 => 26.0,
        87..=92 => 56.0,
        134..=136 => 30.0,
        169 => 8.0,
        174 => 6.0,
        369 => 2.0,
        376 => 6.0,
        579 => -2.0,
        612 | 613 => 2.0,
        _ => 0.0,
    };
    if matches!(t, 269 | 270 | 271 | 274 | 277) {
        num -= 2.0;
    }
    if n.town_npc && n.ai0 == 5.0 {
        num -= 4.0;
        if t == 124 {
            num -= 2.0;
        }
        if t == 637 || t == 656 || n.town_slime {
            num -= 10.0;
        }
    }
    if (671..=675).contains(&t) {
        num += 10.0;
    }
    num * n.scale
}

/// `Main.DrawHealthBar(X, Y, Health, MaxHealth, alpha, scale, noFlip)` (Main.cs 22134): a 36 px bar from `Hb1` and `Hb2`,
/// filled to `health / max`, coloured from green to red, with the alpha. Nothing is drawn at `health <= 0`.
pub fn draw_health_bar(batch: &mut UiBatch, assets: &Assets, s: &Screen, x: f32, y: f32, health: i32, max: i32, alpha: f32, scale: f32, no_flip: bool) -> Result<(), UiError> {
    if health <= 0 {
        return Ok(());
    }
    let mut num = health as f32 / max as f32;
    if num > 1.0 {
        num = 1.0;
    }
    let mut num2 = (36.0f32 * num) as i32;
    let num3 = x - 18.0 * scale;
    let mut num4 = y;
    if s.grav_dir == -1.0 && !no_flip {
        num4 -= s.position[1];
        num4 = s.position[1] + s.height as f32 - num4;
    }
    let (mut num5, mut num6) = (0.0f32, 0.0f32);
    let mut num8 = 255.0f32;
    num -= 0.1;
    if num > 0.5 {
        num6 = 255.0;
        num5 = 255.0 * (1.0 - num) * 2.0;
    } else {
        num6 = 255.0 * num * 2.0;
        num5 = 255.0;
    }
    let num9 = 0.95f32;
    num5 = num5 * alpha * num9;
    num6 = num6 * alpha * num9;
    num8 = num8 * alpha * num9;
    let c = |v: f32| v.clamp(0.0, 255.0) as u8;
    let color = [c(num5), c(num6), 0u8, c(num8)];
    if num2 < 3 {
        num2 = 3;
    }
    let hb1 = assets.get("Images/HealthBar1");
    let hb2 = assets.get("Images/HealthBar2");
    let (h1, h2) = (hb1.size[1] as i32, hb2.size[1] as i32);
    let (bx, by) = (num3 - s.position[0], num4 - s.position[1]);
    let piece = |batch: &mut UiBatch, tex: Tex, src: [i32; 4], px: f32, py: f32| -> Result<(), UiError> {
        batch.draw(tex.id, tex.size, Some(src), Dst::Pos([px, py]), color, 0.0, [0.0, 0.0], [scale, scale], 0, 0.0)
    };
    if num2 < 34 {
        piece(batch, hb2, [2, 0, 2, h2], bx + num2 as f32 * scale, by)?;
        piece(batch, hb2, [num2 + 2, 0, 36 - num2 - 2, h2], bx + (num2 + 2) as f32 * scale, by)?;
        if num2 > 2 {
            piece(batch, hb1, [0, 0, num2 - 2, h1], bx, by)?;
        }
        piece(batch, hb1, [32, 0, 2, h1], bx + (num2 - 2) as f32 * scale, by)?;
    } else {
        if num2 < 36 {
            piece(batch, hb2, [num2, 0, 36 - num2, h2], bx + num2 as f32 * scale, by)?;
        }
        piece(batch, hb1, [0, 0, num2, h1], bx, by)?;
    }
    Ok(())
}

/// `Utils.DrawNotificationIcon(spriteBatch, position, 1f, worldSpace: true)` (Utils.cs 445): the quick icon over an NPC, its
/// colour the lighting at the tile and its bob and sway from the clock.
fn notification_icon(batch: &mut UiBatch, assets: &Assets, s: &Screen, reads: &dyn HealthBarReads, pos: [f32; 2], time: f32) -> Result<(), UiError> {
    let tex = assets.get("Images/UI/UI_quickicon1");
    let pi2 = std::f32::consts::PI * 2.0;
    let amount = ((pi2 * (time % 1.0 / 1.0)) as f64).sin() as f32 * 0.5 + 0.5;
    // `(float)Math.Sin(t % 2f / 2f * (PI * 2f)) * (PI * 2f) * 0.035f * rotationMultiplier`.
    let mut rot = (((time % 2.0) / 2.0 * pi2) as f64).sin() as f32 * pi2 * 0.035 * 1.0;
    let color = reads.lighting(tile_of(pos));
    let mut p = [pos[0] - s.position[0], pos[1] - s.position[1]];
    if s.grav_dir == -1.0 {
        rot += std::f32::consts::PI;
        p = reverse_gravity(s, p, 0.0);
    }
    let mut value2 = color;
    value2[3] /= 2;
    let color2 = color_lerp(color, value2, amount);
    batch.draw(tex.id, tex.size, None, Dst::Pos(p), color2, rot, [(tex.size[0] / 2) as f32, tex.size[1] as f32 - 4.0], [1.0, 1.0], 0, 0.0)
}

/// `Main.DrawInterface_Healthbar_Worm` (Main.cs 47135): the bar of a worm head, at the middle of the head and its tail.
fn worm_bar(batch: &mut UiBatch, assets: &Assets, s: &Screen, reads: &dyn HealthBarReads, npcs: &[NpcBar], head: usize, tail_id: i32, scale: f32) -> Result<(), UiError> {
    let h = &npcs[head];
    let mut tail = h.position;
    for k in head + 1..npcs.len() {
        if npcs[k].active && npcs[k].type_ == tail_id {
            tail = npcs[k].position;
            break;
        }
    }
    let v = [(h.position[0] + tail[0]) / 2.0, (h.position[1] + tail[1]) / 2.0];
    let b = {
        let t = npc_bar_tile(h, h.position);
        reads.brightness(t[0], t[1])
    };
    draw_health_bar(batch, assets, s, v[0] + (h.width / 2) as f32, v[1] + (h.height / 2) as f32, h.life, h.life_max, b, scale, false)
}

/// `Main.DrawInterface_14_EntityHealthBars` (Main.cs 46806), keyboard path, 1:1 in its order (the NPCs from the last slot to the
/// first; the `netOffset` add and take-back; the Destroyer's segments, once per call, with `destroyerHB` passed in and returned
/// (decision 17)). Returns `destroyerHB`. Named hooks, not drawn: the gamepad lock-on plate, the type 548 countdown and the
/// player bars (see the section comment).
pub fn entity_health_bars(batch: &mut UiBatch, assets: &Assets, s: &Screen, p: &PlayerView, npcs: &mut [NpcBar], reads: &dyn HealthBarReads, world: BarWorld, destroyer_hb: [f32; 2]) -> Result<[f32; 2], UiError> {
    if world.settings == 0 {
        return Ok(destroyer_hb);
    }
    let mut dhb = destroyer_hb;
    let mut flag = false;
    let n = npcs.len();
    for i in (0..n).rev() {
        if !(npcs[i].active && npcs[i].type_ > 0 && npcs[i].shimmer_transparency == 0.0) {
            continue;
        }
        let off = npcs[i].net_offset;
        npcs[i].position = [npcs[i].position[0] + off[0], npcs[i].position[1] + off[1]];
        let t = npcs[i].type_;
        if npcs[i].life != npcs[i].life_max && npcs[i].show_life {
            let mut scale = bar_scale(t);
            let mut num3 = 10.0f32;
            if world.settings == 2 {
                num3 -= 34.0;
            }
            if (!world.expert_mode || t != 266) && t != 690 && ((t != 439 && t != 440) || npcs[i].ai0 != 5.0) {
                if (134..=136).contains(&t) {
                    scale = 1.5;
                    if !flag {
                        flag = true;
                        let pc = p.center();
                        let mut vector = [0.0f32, 0.0];
                        let mut num4 = 999999.0f32;
                        for j in 0..n {
                            if npcs[j].active && (134..=136).contains(&npcs[j].type_) {
                                let cj = npc_center(&npcs[j]);
                                let v2 = [pc[0] - cj[0], pc[1] - cj[1]];
                                let len = (v2[0] * v2[0] + v2[1] * v2[1]).sqrt();
                                if len < num4 && reads.can_hit(pc, cj) {
                                    num4 = len;
                                    vector = npcs[j].position;
                                }
                            }
                        }
                        if num4 < s.width as f32 {
                            if dhb[0] < 100.0 && dhb[1] < 100.0 {
                                dhb = vector;
                            } else {
                                dhb = [(dhb[0] * 49.0 + vector[0]) / 50.0, (dhb[1] * 49.0 + vector[1]) / 50.0];
                            }
                            let v = dhb;
                            let mut num5 = i;
                            if t != 134 && npcs[i].real_life != -1 {
                                num5 = npcs[i].real_life as usize;
                            }
                            let bt = npc_bar_tile(&npcs[i], npcs[i].position);
                            let num6 = (reads.brightness(bt[0], bt[1]) + 1.0) / 2.0;
                            let (life, life_max) = (npcs[num5].life, npcs[num5].life_max);
                            let (w, h) = (npcs[i].width / 2, npcs[i].height / 2);
                            draw_health_bar(batch, assets, s, v[0] + w as f32, v[1] + h as f32, life, life_max, num6, scale, false)?;
                        } else {
                            dhb = [0.0, 0.0];
                        }
                    }
                } else {
                    let worm_tail = match t {
                        7 => Some(9),
                        95 => Some(97),
                        10 => Some(12),
                        87 => Some(92),
                        412 => Some(414),
                        39 => Some(41),
                        98 => Some(100),
                        454 => Some(459),
                        510 => Some(512),
                        621 => Some(623),
                        513 => Some(515),
                        117 => Some(119),
                        _ => None,
                    };
                    if let Some(tail_id) = worm_tail {
                        worm_bar(batch, assets, s, reads, npcs, i, tail_id, scale)?;
                    } else if matches!(t, 118 | 119 | 511 | 512 | 514 | 515 | 622 | 623 | 40 | 41 | 99 | 100 | 413 | 414 | 455..=459 | 8 | 9 | 11 | 12 | 88..=92 | 96 | 97) {
                        // The types vanilla skips (no bar).
                    } else if world.settings == 1 {
                        let ni = npcs[i].clone();
                        num3 += npc_add_height(&ni);
                        let bt = npc_bar_tile(&ni, ni.position);
                        let b = reads.brightness(bt[0], bt[1]);
                        let (x, y) = (ni.position[0] + (ni.width / 2) as f32, ni.position[1] + ni.height as f32 + num3 + ni.gfx_off_y);
                        draw_health_bar(batch, assets, s, x, y, ni.life, ni.life_max, b, scale, false)?;
                    } else if world.settings == 2 {
                        let ni = npcs[i].clone();
                        num3 -= npc_add_height(&ni) / 2.0;
                        let bt = npc_bar_tile(&ni, ni.position);
                        let b = reads.brightness(bt[0], bt[1]);
                        let (x, y) = (ni.position[0] + (ni.width / 2) as f32, ni.position[1] + num3 + ni.gfx_off_y);
                        draw_health_bar(batch, assets, s, x, y, ni.life, ni.life_max, b, scale, false)?;
                    }
                }
            }
        }
        // The notification icon (Main.cs 47085): the NPC's indicator, or the homeless text of `CanShowHomelessText`.
        let mut flag2 = npcs[i].show_indicator;
        let mut flag3 = false;
        let homeless_text = npcs[i].homeless && t != 37 && t != 368 && t != 453;
        if !flag2 && homeless_text {
            flag2 = true;
            flag3 = true;
        }
        let c = npc_center(&npcs[i]);
        let dist = ((p.center()[0] - c[0]).powi(2) + (p.center()[1] - c[1]).powi(2)).sqrt();
        if flag2 && (!flag3 || dist < 105.0) {
            let top = [npcs[i].position[0] + (npcs[i].width / 2) as f32, npcs[i].position[1] + (npcs[i].gfx_off_y - 10.0)];
            notification_icon(batch, assets, s, reads, top, world.time_hourly)?;
        }
        // Type 548 (the DD2 wave countdown) is a named hook: its timer is not in the snapshot.
        npcs[i].position = [npcs[i].position[0] - off[0], npcs[i].position[1] - off[1]];
    }
    // The player bars (Main.cs 47109) are a named hook: the other players' `netOffset` and `ghost` are not in the snapshot.
    Ok(dhb)
}

// ---------------------------------------------------------------------------------------------------------------------
// Layer 20: MP player names (plan 70, 8c1 part 4). `Main.DrawInterface_20_MultiplayerPlayerNames` ->
// `NewMultiplayerClosePlayersOverlay.Draw` (pristine GameContent/UI/NewMultiplayerClosePlayersOverlay.cs). The head of an
// off-screen player (`Main.MapPlayerRenderer.DrawPlayerHead` and the scrying orb, 8g) is a named hook, NOT drawn here.
// The player fields `spectating`, `ghost`, `chatOverhead.timeLeft`, `emoteTime` and `netOffset` are NOT in the v40 snapshot
// (named gaps in plan 70, 8c1 part 4): the port takes them as inputs.
// ---------------------------------------------------------------------------------------------------------------------

/// One player as layer 20 reads it. `name` is `Player.name` in UTF-16 units.
#[derive(Clone, Debug, PartialEq)]
pub struct MpPlayer {
    pub active: bool,
    pub dead: bool,
    /// NOT in the v40 snapshot (named gap).
    pub ghost: bool,
    /// NOT in the v40 snapshot (named gap).
    pub spectating: i32,
    pub team: i32,
    pub name: Vec<u16>,
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub gfx_off_y: f32,
    /// NOT in the v40 snapshot (named gap).
    pub net_offset: [f32; 2],
    /// `chatOverhead.timeLeft` and `emoteTime`: NOT in the v40 snapshot (named gaps).
    pub chat_time_left: i32,
    pub emote_time: i32,
    pub stat_life: i32,
    pub stat_life_max2: i32,
}

/// The values layer 20 reads besides the players: `netMode` (the client's connection state: 0 is single player, and the
/// layer draws nothing then), `Main.teamNamePlateDistance` (a client setting), `Main.mouseTextColor` (the snapshot's
/// `MouseTextColor`), the team colour table (client), `Main.myPlayer`, `Main.UIScale` and `Main.ScreenSize`.
#[derive(Clone, Debug, PartialEq)]
pub struct NamesWorld {
    pub net_mode: i32,
    /// `GameViewMatrix.ZoomMatrix` as a uniform scale.
    pub zoom: f32,
    pub plate_distance: i32,
    pub mouse_text_color: u8,
    pub team_colors: [[u8; 3]; 6],
    pub my: usize,
    pub ui_scale: f32,
    pub screen_size: [f32; 2],
}

/// `NewMultiplayerClosePlayersOverlay.GetDistance` (the plate position, the off-screen flag and the name's measure). `pos`
/// is the plate's position on screen (`Main.GetChatDrawPosition` is the anchor; `ToScreenPosition` subtracts the camera).
fn names_get_distance(fonts: &TextFonts, s: &Screen, w: &NamesWorld, p: &MpPlayer) -> ([f32; 2], bool, [f32; 2]) {
    let measurement = measure(fonts, FontId::MouseText, &p.name);
    // Main.GetChatDrawPosition: (gravDir == 1 ? Top : Bottom) + netOffset + (0, gfxOffY), to screen, plus (0, -2).
    let (hx, hy) = (p.position[0] + (p.width / 2) as f32, p.position[1]);
    let base = if s.grav_dir == 1.0 { [hx, hy] } else { [hx, p.position[1] + p.height as f32] };
    // `ToScreenPosition`: with the zoom, over the UI's scale.
    let z = w.zoom / w.ui_scale;
    let mut pos = [(base[0] + p.net_offset[0] - s.position[0]) * z, (base[1] + p.net_offset[1] + p.gfx_off_y - s.position[1]) * z - 2.0];
    pos[1] -= measurement[1] / 2.0;
    if p.chat_time_left > 0 || p.emote_time > 0 {
        pos[1] -= measurement[1];
    }
    let vector = [w.screen_size[0] / w.ui_scale, w.screen_size[1] / w.ui_scale];
    let vector2 = [vector[0] / 2.0, vector[1] / 2.0];
    let vector3 = [(vector[0] / 2.0 - 80.0).max(100.0), (vector[1] / 2.0 - 50.0).max(100.0)];
    let vector4 = [pos[0] - vector2[0], pos[1] - vector2[1]];
    let num = ((vector4[0] / vector3[0]).powi(2) + (vector4[1] / vector3[1]).powi(2)).sqrt();
    let off = num > 1.0;
    if off {
        pos = [vector2[0] + vector4[0] / num, vector2[1] + vector4[1] / num];
    }
    pos = [pos[0] - measurement[0] / 2.0, pos[1] - measurement[1] / 2.0];
    (pos, off, measurement)
}

/// The text of the plates: four black copies at +-2 px, then the colour (`DrawPlayerName_WhenPlayerIsOnScreen`).
fn names_on_screen(batch: &mut UiBatch, fonts: &TextFonts, name: &[u16], pos: [f32; 2], color: [u8; 4]) -> Result<(), UiError> {
    let black = [0, 0, 0, 255];
    let p = [pos[0].floor(), pos[1].floor()];
    draw_string(batch, fonts, FontId::MouseText, name, [p[0] - 2.0, p[1]], black, [0.0, 0.0], [1.0, 1.0])?;
    draw_string(batch, fonts, FontId::MouseText, name, [p[0] + 2.0, p[1]], black, [0.0, 0.0], [1.0, 1.0])?;
    draw_string(batch, fonts, FontId::MouseText, name, [p[0], p[1] - 2.0], black, [0.0, 0.0], [1.0, 1.0])?;
    draw_string(batch, fonts, FontId::MouseText, name, [p[0], p[1] + 2.0], black, [0.0, 0.0], [1.0, 1.0])?;
    draw_string(batch, fonts, FontId::MouseText, name, p, color, [0.0, 0.0], [1.0, 1.0])
}

/// `DrawPlayerDistance`: the distance text at 0.85, four black copies then the colour.
fn names_distance(batch: &mut UiBatch, fonts: &TextFonts, text: &[u16], pos: [f32; 2], color: [u8; 4]) -> Result<(), UiError> {
    let black = [0, 0, 0, 255];
    let scale = [0.85f32, 0.85];
    draw_string(batch, fonts, FontId::MouseText, text, [pos[0] - 2.0, pos[1]], black, [0.0, 0.0], scale)?;
    draw_string(batch, fonts, FontId::MouseText, text, [pos[0] + 2.0, pos[1]], black, [0.0, 0.0], scale)?;
    draw_string(batch, fonts, FontId::MouseText, text, [pos[0], pos[1] - 2.0], black, [0.0, 0.0], scale)?;
    draw_string(batch, fonts, FontId::MouseText, text, [pos[0], pos[1] + 2.0], black, [0.0, 0.0], scale)?;
    draw_string(batch, fonts, FontId::MouseText, text, pos, color, [0.0, 0.0], scale)
}

/// Where the head of a player out of view goes, and whether they watch this one through a scrying orb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadPlace {
    pub player: usize,
    pub at: [f32; 2],
    pub watches: bool,
}

/// `Main.DrawInterface_20_MultiplayerPlayerNames`: the overlay of the other players of the local player's team, in the batches
/// vanilla opens (the `End` of the caller's batch, then `Deferred` for the names and the distances, `Deferred` again for the
/// life bars, and `Immediate` left open for the heads). `distance_text(n)` is `Language.GetTextValue("GameUI.PlayerDistance", n)`
/// (the client's language). The caller's batch must be open; a missing one is not an error here (the layer test has none).
pub fn mp_player_names(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    input: &TextInput,
    s: &Screen,
    players: &[MpPlayer],
    w: &NamesWorld,
    distance_text: &dyn Fn(i32) -> String,
) -> Result<Vec<HeadPlace>, UiError> {
    if w.plate_distance <= 0 {
        return Ok(vec![]);
    }
    let num = w.plate_distance * 8;
    let me = &players[w.my];
    let me_center = [me.position[0] + (me.width / 2) as f32, me.position[1] + (me.height / 2) as f32];
    let num2 = w.mouse_text_color as f32 / 255.0;
    if w.net_mode == 0 {
        return Ok(vec![]);
    }
    struct OnCache {
        name: Vec<u16>,
        pos: [f32; 2],
        color: [u8; 4],
    }
    struct OffCache {
        name: Vec<u16>,
        pos: [f32; 2],
        color: [u8; 4],
        dist_pos: [f32; 2],
        dist_text: Vec<u16>,
        player: usize,
        watches: bool,
    }
    let mut on: Vec<OnCache> = Vec::new();
    let mut off: Vec<OffCache> = Vec::new();
    for (i, p3) in players.iter().enumerate() {
        if i == w.my {
            continue;
        }
        let flag = p3.spectating == w.my as i32;
        if !p3.active || (p3.dead && !flag && !p3.ghost) || p3.team != me.team {
            continue;
        }
        if p3.team == 0 && !flag {
            return Ok(vec![]);
        }
        let (mut pos, is_off, measurement) = names_get_distance(fonts, s, w, p3);
        let tc = w.team_colors[p3.team as usize];
        let color = [(tc[0] as f32 * num2) as u8, (tc[1] as f32 * num2) as u8, (tc[2] as f32 * num2) as u8, w.mouse_text_color];
        if is_off {
            let c3 = [p3.position[0] + (p3.width / 2) as f32, p3.position[1] + (p3.height / 2) as f32];
            let num3 = ((c3[0] - me_center[0]).powi(2) + (c3[1] - me_center[1]).powi(2)).sqrt();
            if !(num3 > num as f32) {
                pos[1] += 40.0;
                let num4 = 20.0f32;
                let num5 = -27.0 - (measurement[0] - 85.0) / 2.0;
                let text = distance_text((num3 / 16.0 * 2.0) as i32);
                let text16: Vec<u16> = text.encode_utf16().collect();
                let measured = measure(fonts, FontId::MouseText, &text16);
                let dist = [pos[0] - num5, pos[1] + measurement[1] / 2.0 - measured[1] / 2.0 - num4];
                off.push(OffCache {
                    name: p3.name.clone(),
                    pos: [pos[0].floor(), pos[1].floor()],
                    color,
                    dist_pos: [dist[0].floor(), dist[1].floor()],
                    dist_text: text16,
                    player: i,
                    watches: flag,
                });
            }
        } else {
            on.push(OnCache { name: p3.name.clone(), pos, color });
        }
    }
    // spriteBatch.End(): the caller's batch closes; then Begin(Deferred, null, ..., UIScaleMatrix).
    let _ = batch.end();
    let matrix = Some(Affine2::scale(w.ui_scale));
    batch.begin(Blend::Alpha, SpriteSampler::Linear, matrix)?;
    for c in &on {
        names_on_screen(batch, fonts, &c.name, c.pos, c.color)?;
    }
    for c in &off {
        // ChatManager.DrawColorCodedStringWithShadow(font, name, namePlatePos + (0, -40), color, 0, Zero, One): spread 2.
        let pos = [c.pos[0], c.pos[1] - 40.0];
        // The inner Err is a blocked tag: vanilla's DrawColorCodedStringWithShadow then draws nothing, as here.
        let _ = draw_with_shadow(batch, fonts, FontId::MouseText, &c.name, pos, c.color, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, input)?;
    }
    for c in &off {
        names_distance(batch, fonts, &c.dist_text, c.dist_pos, c.color)?;
    }
    batch.end()?;
    // Deferred again: the life bars of the off-screen players (DrawLifeBar).
    batch.begin(Blend::Alpha, SpriteSampler::Linear, matrix)?;
    for c in &off {
        let p3 = &players[c.player];
        let v = [s.position[0] + c.dist_pos[0] + 26.0, s.position[1] + c.dist_pos[1] + 20.0];
        if p3.stat_life != p3.stat_life_max2 {
            draw_health_bar(batch, assets, s, v[0], v[1], p3.stat_life, p3.stat_life_max2, 1.0, 1.25, true)?;
        }
    }
    batch.end()?;
    // Immediate, left open for the heads: `DrawPlayerHead` is the caller's, at these places.
    batch.begin(Blend::Alpha, SpriteSampler::Linear, matrix)?;
    Ok(off
        .iter()
        .map(|c| {
            let wide = measure(fonts, FontId::MouseText, &c.name)[0];
            HeadPlace { player: c.player, at: [(c.pos[0] - 22.0 + 27.0 + (wide - 85.0) / 2.0).floor(), (c.pos[1] - 20.0 + 8.0).floor()], watches: c.watches }
        })
        .collect())
}

// ---------------------------------------------------------------------------------------------------------------------
// The resource bars (plan 70, 8c2a): layer 25 (`GUIBarsDraw`: the set's draw in the layer's batch, then the breath and the
// buffs in a Point-sampled batch), the breath bubbles (`DrawInterface_Resources_Breath`, Main.cs 44320) and the buff row
// (`DrawInterface_Resources_Buffs` 44110, `DrawBuffIcon` 44222, `TryGetBuffTime` 44205, `Lang.LocalizedDuration`). The
// player's values are `BarPlayer` (the v41 snapshot's fields and the rows the snapshot already carries), the client's are
// `BarsUi` (the screen and camera, the UI scale, the mouse, the input state; `cursorScale` and `buffAlpha` are the client's
// own, decision 22 of 2026-12-12), the lang strings are `BarLabels`, and the buff flags and the buff text handlers are
// inputs (`trs_ui` does not depend on the simulation or the lang tables).
//
// Named, not ported here (plan 70, 8c2a part 2): `TryToHover` and the mouse over texts (`CommonResourceBarMethods`,
// `MouseTextHackZoom`, layers 42 and 35: 8e1), the hover text of a buff (`MouseTextHackZoom`, 8e1), the buff removal
// (`TryRemovingBuff`: a request in `BuffsOut::remove_request`), `Main.mouseInterface` (a request
// flag in `BuffsOut::mouse_interface`), `ClearBuffs` (client state `buffString`, `bannerMouseOver`, `recStart`: 8e1), the
// golf draws (`DrawInterface_Resources_GolfPower`, a hook), the set selection and cycling (8c2b, client settings), and the
// buff text handlers (`BuffID.Sets.BuffTextHandlers`: their text is `handler_text`; they read owned projectile counts the
// snapshot does not carry, see plan 70 8c2a part 2).
// ---------------------------------------------------------------------------------------------------------------------

/// The local player's values the resource bars read. The v41 snapshot carries the base life max (`stat_life_max_base`),
/// `ghost`, the buff slots, the breath and lava fields, `lava_wet` and `honey_wet`; `life`, `life_max2`, `mana`, `mana_max2`,
/// `wet` and `dead` are the earlier rows. `top` is `Entity.Top` (x: `position.X + width / 2`, y: `position.Y`), `gfx_off_y` is
/// `gfxOffY` and `height` is the hitbox height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarPlayer {
    pub life: i32,
    /// `statLifeMax`, the base: the heart count and the fruit hearts (`PlayerStatsSnapshot`).
    pub life_max: i32,
    /// `statLifeMax2`.
    pub life_max2: i32,
    pub mana: i32,
    pub mana_max2: i32,
    pub ghost: bool,
    pub dead: bool,
    pub breath: i32,
    pub breath_max: i32,
    pub lava_time: i32,
    pub lava_max: i32,
    pub lava_wet: bool,
    pub honey_wet: bool,
    pub wet: bool,
    pub top: [f32; 2],
    pub gfx_off_y: f32,
    pub height: i32,
    /// `buffType[k]` and `buffTime[k]` for the 44 slots.
    pub buff_type: [i32; 44],
    pub buff_time: [i32; 44],
}

/// The client's values the resource bars read. `mouse` is `Main.mouseX`/`mouseY` after the UI zoom setter, which is also
/// `Main.MouseScreen`. `cursor_scale` is `Main.cursorScale`, which the client computes per frame (`Main.CursorColor`); the
/// pulse `mouse_text_color` is the snapshot's (`WorldSnap::mouse_text_color`). `expert_mode` is the snapshot's event flag and
/// `vampire_seed` is `WorldSnap::vampire_seed`. `zoom` is `GameViewMatrix.ZoomMatrix` as a uniform scale (the fixtures are 1).
/// `buff_flags(type)` gives bit 0 for `vanityPet`, bit 1 for `lightPet` and bit 2 for `buffNoTimeDisplay` of a buff type.
pub struct BarsUi<'a> {
    pub screen_width: i32,
    pub screen_height: i32,
    pub screen_position: [f32; 2],
    pub zoom: f32,
    pub ui_scale: f32,
    pub mouse_text_color: u8,
    pub cursor_scale: f32,
    pub mouse: [i32; 2],
    pub player_inventory: bool,
    pub ingame_options: bool,
    pub in_fancy_ui: bool,
    pub capture_active: bool,
    pub in_game_ui_visible: bool,
    pub using_gamepad: bool,
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub mouse_right: bool,
    pub mouse_right_release: bool,
    pub expert_mode: bool,
    pub vampire_seed: bool,
    pub buff_flags: &'a dyn Fn(i32) -> u8,
}

/// The lang strings the bars draw: `Lang.inter[0]` ("Life:") and `Lang.inter[2]` ("Mana"), and the abbreviated units of
/// `Lang.LocalizedDuration` (`Misc.ShortDays`, `ShortHours`, `ShortMinutes`, `ShortSeconds`).
#[derive(Clone, Copy, Debug)]
pub struct BarLabels<'a> {
    pub life: &'a str,
    pub mana: &'a str,
    pub days: &'a str,
    pub hours: &'a str,
    pub minutes: &'a str,
    pub seconds: &'a str,
}

/// The set the client has active (`PlayerResourceSetsManager`'s `_activeSet`): `Default` is the classic set, `New` and
/// `NewWithText` the fancy classic set, the three `HorizontalBars*` keys the horizontal set with text style 0, 1 or 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceSet {
    Classic,
    FancyClassic { with_text: bool },
    HorizontalBars { text_style: u8 },
}

/// What the set's draw reports back: whether the mouse is over the life or the mana bar (`_hoverLife`, `_hoverMana`, `_hpHovered`,
/// `_mpHovered`). The mouse over texts they call are 8e1's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarHover {
    pub life: bool,
    pub mana: bool,
}

/// `Main.GUIBarsDrawInner`'s condition for the layer's own draw (`DrawInterface_25_ResourceBars`: the local player is not spectating).
pub fn bars_layer_runs(spectating: i32) -> bool {
    spectating < 0
}

/// The condition of `DrawInterface_Resources_Buffs` in `GUIBarsDrawInner`.
pub fn buffs_run(ui: &BarsUi) -> bool {
    !ui.ingame_options && !ui.player_inventory && !ui.in_fancy_ui && !ui.capture_active
}

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `FontAssets.MouseText.Value.MeasureString(text).X`.
fn mouse_width(fonts: &TextFonts, text: &str) -> f32 {
    measure(fonts, FontId::MouseText, &u16s(text))[0]
}

/// `DynamicSpriteFontExtensionMethods.DrawString(spriteBatch, FontAssets.MouseText.Value, text, pos, color, 0, origin, 1, ...)`.
fn mouse_text(batch: &mut UiBatch, fonts: &TextFonts, text: &str, pos: [f32; 2], color: [u8; 4], origin: [f32; 2]) -> Result<(), UiError> {
    draw_string(batch, fonts, FontId::MouseText, &u16s(text), pos, color, origin, [1.0, 1.0])
}

/// `new Color(Main.mouseTextColor, ...)`: the pulse on all four channels.
fn pulse_color(ui: &BarsUi) -> [u8; 4] {
    let m = ui.mouse_text_color;
    [m, m, m, m]
}

/// `Utils.Clamp(v, 0, 10)` as the bars use it (ints).
fn clamp_ten(v: i32) -> i32 {
    v.clamp(0, 10)
}

/// `PlayerStatsSnapshot` (ResourceSets/PlayerStatsSnapshot.cs): the segment sizes and the fruit count from `statLifeMax`
/// (the base) and the current values from `statLife`, `statLifeMax2`, `statMana`, `statManaMax2`.
struct StatsSnap {
    life: i32,
    life_max: i32,
    fruit: i32,
    life_per: f32,
    mana: i32,
    mana_max: i32,
    mana_per: f32,
}

fn stats(p: &BarPlayer) -> StatsSnap {
    let mut num = 20.0f32;
    let mut num2 = p.life_max / 20;
    let mut num3 = (p.life_max - 400) / 5;
    if num3 < 0 {
        num3 = 0;
    }
    if num3 > 0 {
        num2 = p.life_max / (20 + num3 / 4);
        num = p.life_max as f32 / 20.0;
    }
    let num4 = p.life_max2 - p.life_max;
    if num2 > 0 {
        num += (num4 / num2) as f32;
    }
    StatsSnap { life: p.life, life_max: p.life_max2, fruit: num3, life_per: num, mana: p.mana, mana_max: p.mana_max2, mana_per: 20.0 }
}

/// `Lang.LocalizedDuration(new TimeSpan(0, 0, seconds), abbreviated: true, showAllAvailableUnits: false)`: the largest unit
/// only, rounded up when the span is longer than one of that unit (Lang.cs 1191-1270).
pub fn localized_duration(seconds: i32, l: &BarLabels) -> String {
    let days = seconds / 86400;
    let hours = (seconds / 3600) % 24;
    let minutes = (seconds / 60) % 60;
    let secs = seconds % 60;
    if days > 0 {
        let n = if seconds > 86400 { days + 1 } else { days };
        return format!("{} {}", n, l.days);
    }
    if hours > 0 {
        let n = if seconds > 3600 { hours + 1 } else { hours };
        return format!("{} {}", n, l.hours);
    }
    if minutes > 0 {
        let n = if seconds > 60 { minutes + 1 } else { minutes };
        return format!("{} {}", n, l.minutes);
    }
    format!("{} {}", secs, l.seconds)
}

/// One `ResourceDrawSettings` (ResourceDrawSettings.cs): the anchor, the element count and offset, and the offsets per draw
/// (absolute, and as a fraction of the texture's size).
struct Row {
    anchor: [f32; 2],
    count: i32,
    offset: i32,
    per_draw: [f32; 2],
    per_draw_pct: [f32; 2],
    sprite_anchor: [f32; 2],
    sprite_anchor_pct: [f32; 2],
}

/// What a texture getter returns for one element: the texture's asset name, its draw offset, its scale and its source rectangle.
struct Elem {
    tex: &'static str,
    offset: [f32; 2],
    scale: f32,
    src: Option<[i32; 4]>,
}

fn elem(tex: &'static str) -> Elem {
    Elem { tex, offset: [0.0, 0.0], scale: 1.0, src: None }
}

/// `ResourceDrawSettings.Draw`: one `spriteBatch.Draw` per element, the anchor moving by the per-draw offsets, and the hover test
/// against the mouse (the rectangle of the drawn source, at the drawn position, `Rectangle.Contains`).
fn row_draw(batch: &mut UiBatch, assets: &Assets, row: &Row, get: &dyn Fn(i32, i32, i32) -> Elem, mouse: [i32; 2], hovered: &mut bool) -> Result<(), UiError> {
    let mut top_left = row.anchor;
    for i in 0..row.count {
        let e = i + row.offset;
        let el = get(e, row.offset, row.offset + row.count - 1);
        let tex = assets.get(el.tex);
        let rect = el.src.unwrap_or([0, 0, tex.size[0] as i32, tex.size[1] as i32]);
        let pos = [top_left[0] + el.offset[0], top_left[1] + el.offset[1]];
        // origin = OffsetSpriteAnchor + rect.Size() * OffsetSpriteAnchorByTexturePercentile
        let origin = [row.sprite_anchor[0] + rect[2] as f32 * row.sprite_anchor_pct[0], row.sprite_anchor[1] + rect[3] as f32 * row.sprite_anchor_pct[1]];
        let at = [rect[0] + (pos[0] - origin[0]) as i32, rect[1] + (pos[1] - origin[1]) as i32];
        if at[0] <= mouse[0] && mouse[0] < at[0] + rect[2] && at[1] <= mouse[1] && mouse[1] < at[1] + rect[3] {
            *hovered = true;
        }
        batch.draw(tex.id, tex.size, Some(rect), Dst::Pos(pos), [255, 255, 255, 255], 0.0, origin, [el.scale, el.scale], 0, 0.0)?;
        // topLeftAnchor += OffsetPerDraw + rect.Size() * OffsetPerDrawByTexturePercentile
        top_left = [
            top_left[0] + (row.per_draw[0] + rect[2] as f32 * row.per_draw_pct[0]),
            top_left[1] + (row.per_draw[1] + rect[3] as f32 * row.per_draw_pct[1]),
        ];
    }
    Ok(())
}

/// `FillBarByValues` (HorizontalBars): the source rectangle of a bar's element, cut by the fill percentage.
fn fill_by_values(e: i32, frame: [i32; 4], seg: i32, percent: f32) -> Elem {
    let num2 = 1.0f32 / seg as f32;
    let t = 1.0 - percent;
    let lerp = crate::sliders::get_lerp_value(num2 * e as f32, num2 * (e + 1) as f32, t, true);
    let num = 1.0 - lerp;
    let num3 = (frame[2] as f32 * (1.0 - num)) as i32;
    Elem { tex: "", offset: [num3 as f32, 0.0], scale: 1.0, src: Some([frame[0] + num3, frame[1], frame[2] - num3, frame[3]]) }
}

/// The classic set's life text and hearts, the mana stars (`ClassicPlayerResourcesDisplaySet`, Draw, DrawLife, DrawMana).
/// `ClassicPlayerResourcesDisplaySet.TryToHover`.
fn classic_hover(p: &BarPlayer, ui: &BarsUi, heart: i32) -> BarHover {
    let anchor = ui.screen_width - 800;
    let [x, y] = ui.mouse;
    let (w, h) = if p.life_max2 > 200 { (260, 26) } else { (26 * p.life_max2 / 20, 0) };
    let within = |v: i32, from: i32, size: i32| v > from && v < from + size;
    BarHover { life: within(x, 500 + anchor, w) && within(y, 32, heart + h), mana: within(x, 762 + anchor, 24) && within(y, 30, 28 * p.mana_max2 / 20) }
}

fn classic_bars(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, p: &BarPlayer, ui: &BarsUi, l: &BarLabels) -> Result<(), UiError> {
    let anchor = ui.screen_width - 800; // UI_ScreenAnchorX
    let color = pulse_color(ui);
    // DrawLife
    let mut per_heart: f32 = 20.0;
    if p.ghost {
        return Ok(());
    }
    let mut num = p.life_max / 20;
    let mut num2 = (p.life_max - 400) / 5;
    if num2 < 0 {
        num2 = 0;
    }
    if num2 > 0 {
        num = p.life_max / (20 + num2 / 4);
        per_heart = p.life_max as f32 / 20.0;
    }
    let num3 = p.life_max2 - p.life_max;
    per_heart += (num3 / num) as f32;
    let mut num4 = (p.life_max2 as f32 / per_heart) as i32;
    if num4 >= 10 {
        num4 = 10;
    }
    let text = format!("{} {}/{}", l.life, p.life_max2, p.life_max2);
    let vx = mouse_width(fonts, &text);
    let base = (500 + 13 * num4) as f32;
    mouse_text(batch, fonts, l.life, [base - vx * 0.5 + anchor as f32, 6.0], color, [0.0, 0.0])?;
    let cur = format!("{}/{}", p.life, p.life_max2);
    let cw = mouse_width(fonts, &cur);
    mouse_text(batch, fonts, &cur, [base + vx * 0.5 + anchor as f32, 6.0], color, [cw, 0.0])?;
    let heart = assets.get("Images/Heart");
    let (hw, hh) = (heart.size[0] as i32, heart.size[1] as i32);
    let life = p.life as f32;
    let count = (p.life_max2 as f32 / per_heart) as i32;
    for i in 1..count + 1 {
        let mut num5: i32 = 255;
        let mut num6: f32 = 1.0;
        let mut flag = false;
        if life >= i as f32 * per_heart {
            num5 = 255;
            if life == i as f32 * per_heart {
                flag = true;
            }
        } else {
            let num7 = (life - (i - 1) as f32 * per_heart) / per_heart;
            num5 = (30.0 + 225.0 * num7) as i32;
            if num5 < 30 {
                num5 = 30;
            }
            num6 = num7 / 4.0 + 0.75;
            if (num6 as f64) < 0.75 {
                num6 = 0.75;
            }
            if num7 > 0.0 {
                flag = true;
            }
        }
        if flag {
            num6 += ui.cursor_scale - 1.0;
        }
        let mut num8 = 0;
        let mut num9 = 0;
        if i > 10 {
            num8 -= 260;
            num9 += 26;
        }
        let alpha = (num5 as f64 * 0.9) as i32;
        let name = if num2 > 0 {
            num2 -= 1;
            "Images/Heart2"
        } else {
            "Images/Heart"
        };
        let tex = assets.get(name);
        let x = (500 + 26 * (i - 1) + num8 + anchor + hw / 2) as f32;
        let y = 32.0f32 + ((hh as f32) - (hh as f32) * num6) / 2.0 + num9 as f32 + (hh / 2) as f32;
        let c = num5 as u8;
        batch.draw(tex.id, tex.size, Some([0, 0, hw, hh]), Dst::Pos([x, y]), [c, c, c, alpha as u8], 0.0, [(hw / 2) as f32, (hh / 2) as f32], [num6, num6], 0, 0.0)?;
    }
    // DrawMana
    if p.ghost || p.mana_max2 <= 0 {
        return Ok(());
    }
    let mw = mouse_width(fonts, l.mana);
    let mut num10 = 50;
    if mw >= 45.0 {
        num10 = mw as i32 + 5;
    }
    mouse_text(batch, fonts, l.mana, [(800 - num10 + anchor) as f32, 6.0], color, [0.0, 0.0])?;
    let mana = assets.get("Images/Mana");
    let (mw_px, mh) = (mana.size[0] as i32, mana.size[1] as i32);
    for i in 1..(p.mana_max2 / 20 + 1) {
        let mut num2m: i32 = 255;
        let mut flag = false;
        let mut num3m: f32 = 1.0;
        if p.mana >= i * 20 {
            num2m = 255;
            if p.mana == i * 20 {
                flag = true;
            }
        } else {
            let num4m = (p.mana - (i - 1) * 20) as f32 / 20.0;
            num2m = (30.0 + 225.0 * num4m) as i32;
            if num2m < 30 {
                num2m = 30;
            }
            num3m = num4m / 4.0 + 0.75;
            if (num3m as f64) < 0.75 {
                num3m = 0.75;
            }
            if num4m > 0.0 {
                flag = true;
            }
        }
        if flag {
            num3m += ui.cursor_scale - 1.0;
        }
        let alpha = (num2m as f64 * 0.9) as i32;
        let x = (775 + anchor) as f32;
        let y = (30 + mh / 2) as f32 + ((mh as f32) - (mh as f32) * num3m) / 2.0 + (28 * (i - 1)) as f32;
        let c = num2m as u8;
        batch.draw(mana.id, mana.size, Some([0, 0, mw_px, mh]), Dst::Pos([x, y]), [c, c, c, alpha as u8], 0.0, [(mw_px / 2) as f32, (mh / 2) as f32], [num3m, num3m], 0, 0.0)?;
    }
    Ok(())
}

/// `DrawLifeBarText` of the fancy set (dy -24) and of the horizontal bars (dy -20): the life label and "current/max".
fn life_label(batch: &mut UiBatch, fonts: &TextFonts, top_left: [f32; 2], dy: f32, p: &BarPlayer, ui: &BarsUi, l: &BarLabels) -> Result<(), UiError> {
    let v = [top_left[0] + 130.0, top_left[1] + dy];
    let color = pulse_color(ui);
    let text = format!("{} {}/{}", l.life, p.life_max2, p.life_max2);
    let w = mouse_width(fonts, &text);
    mouse_text(batch, fonts, l.life, [v[0] + (0.0 - w) * 0.5, v[1] + 0.0], color, [0.0, 0.0])?;
    let cur = format!("{}/{}", p.life, p.life_max2);
    let cw = mouse_width(fonts, &cur);
    mouse_text(batch, fonts, &cur, [v[0] + w * 0.5, v[1] + 0.0], color, [cw, 0.0])
}

/// `HorizontalBarsPlayerResourcesDisplaySet.DrawManaText`: "Mana: current/max", centred on screen width minus 180.
fn horizontal_mana_text(batch: &mut UiBatch, fonts: &TextFonts, p: &BarPlayer, ui: &BarsUi, l: &BarLabels) -> Result<(), UiError> {
    let color = pulse_color(ui);
    let text = format!("{}:", l.mana);
    let text2 = format!("{}/{}", p.mana, p.mana_max2);
    let v = [(ui.screen_width - 180) as f32, 65.0];
    let text3 = format!("{} {}", text, text2);
    let w = mouse_width(fonts, &text3);
    mouse_text(batch, fonts, &text, [v[0] + (0.0 - w) * 0.5, v[1] + 0.0], color, [0.0, 0.0])?;
    let cw = mouse_width(fonts, &text2);
    mouse_text(batch, fonts, &text2, [v[0] + w * 0.5, v[1] + 0.0], color, [cw, 0.0])
}

fn fancy_heart_panel(e: i32, first: i32, last: i32, last_panel: i32) -> Elem {
    const DIR: &str = "Images/UI/PlayerResourceSets/FancyClassic/";
    let _ = DIR;
    if e == last && e == first {
        Elem { tex: "Images/UI/PlayerResourceSets/FancyClassic/Heart_Single_Fancy", offset: [-4.0, -4.0], scale: 1.0, src: None }
    } else if e == last && last == last_panel {
        Elem { tex: "Images/UI/PlayerResourceSets/FancyClassic/Heart_Right_Fancy", offset: [-8.0, -4.0], scale: 1.0, src: None }
    } else if e == last {
        elem("Images/UI/PlayerResourceSets/FancyClassic/Heart_Right")
    } else if e != first {
        elem("Images/UI/PlayerResourceSets/FancyClassic/Heart_Middle")
    } else {
        elem("Images/UI/PlayerResourceSets/FancyClassic/Heart_Left")
    }
}

/// `FancyClassicPlayerResourcesDisplaySet.HeartFillingDrawer`: the fill's texture (honey or not) and its scale (the lerp of
/// the life over the element's span, plus the cursor pulse on the last filled heart).
fn fancy_heart_fill(e: i32, per_heart: f32, life: f32, last_fill: i32, fruit: i32, cursor_scale: f32) -> Elem {
    let tex = if e < fruit { "Images/UI/PlayerResourceSets/FancyClassic/Heart_Fill_B" } else { "Images/UI/PlayerResourceSets/FancyClassic/Heart_Fill" };
    let mut scale = crate::sliders::get_lerp_value(per_heart * e as f32, per_heart * (e + 1) as f32, life, true);
    if e == last_fill && scale > 0.0 {
        scale += cursor_scale - 1.0;
    }
    Elem { tex, offset: [0.0, 0.0], scale, src: None }
}

fn fancy_star_panel(e: i32, first: i32, last: i32) -> Elem {
    if e == last && e == first {
        elem("Images/UI/PlayerResourceSets/FancyClassic/Star_Single")
    } else if e == last {
        elem("Images/UI/PlayerResourceSets/FancyClassic/Star_C")
    } else if e != first {
        elem("Images/UI/PlayerResourceSets/FancyClassic/Star_B")
    } else {
        elem("Images/UI/PlayerResourceSets/FancyClassic/Star_A")
    }
}

fn fancy_star_fill(e: i32, per_star: f32, mana: f32, last_star: i32, cursor_scale: f32) -> Elem {
    let mut scale = crate::sliders::get_lerp_value(per_star * e as f32, per_star * (e + 1) as f32, mana, true);
    if e == last_star && scale > 0.0 {
        scale += cursor_scale - 1.0;
    }
    Elem { tex: "Images/UI/PlayerResourceSets/FancyClassic/Star_Fill", offset: [0.0, 0.0], scale, src: None }
}

/// `FancyClassicPlayerResourcesDisplaySet.Draw` (PrepareFields, DrawLifeBar, DrawManaBar; the text when `with_text`).
fn fancy_bars(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, with_text: bool, p: &BarPlayer, ui: &BarsUi, l: &BarLabels) -> Result<BarHover, UiError> {
    let s = stats(p);
    let per_heart = s.life_per;
    let life = s.life as f32;
    let row1 = clamp_ten((s.life_max as f32 / per_heart) as i32);
    let row2 = clamp_ten(((s.life_max - 200) as f32 / per_heart) as i32);
    let fruit = s.fruit;
    let last_fill = (life / per_heart) as i32;
    let last_panel = row1 + row2 - 1;
    let stars = (s.mana_max as f32 / s.mana_per) as i32;
    let mana = s.mana as f32;
    let last_star = (mana / s.mana_per) as i32;
    let mouse = ui.mouse;
    let cs = ui.cursor_scale;
    let mut hover = BarHover::default();
    // DrawLifeBar
    let mut v = [(ui.screen_width - 300 + 4) as f32, 15.0];
    if with_text {
        v[1] += 6.0;
        life_label(batch, fonts, [v[0] - 4.0, v[1] + 3.0], -24.0, p, ui, l)?;
    }
    let mut is_hover = false;
    let panel = |e: i32, a: i32, b: i32| fancy_heart_panel(e, a, b, last_panel);
    let fill = |e: i32, _a: i32, _b: i32| fancy_heart_fill(e, per_heart, life, last_fill, fruit, cs);
    let plain = |anchor: [f32; 2], count: i32, offset: i32| Row {
        anchor,
        count,
        offset,
        per_draw: [0.0, 0.0],
        per_draw_pct: [1.0, 0.0],
        sprite_anchor: [0.0, 0.0],
        sprite_anchor_pct: [0.0, 0.0],
    };
    let filling = |anchor: [f32; 2], count: i32, offset: i32| Row {
        anchor,
        count,
        offset,
        per_draw: [2.0, 0.0],
        per_draw_pct: [1.0, 0.0],
        sprite_anchor: [0.0, 0.0],
        sprite_anchor_pct: [0.5, 0.5],
    };
    row_draw(batch, assets, &plain(v, row1, 0), &panel, mouse, &mut is_hover)?;
    row_draw(batch, assets, &plain([v[0], v[1] + 28.0], row2, 10), &panel, mouse, &mut is_hover)?;
    row_draw(batch, assets, &filling([v[0] + 15.0, v[1] + 15.0], row1, 0), &fill, mouse, &mut is_hover)?;
    row_draw(batch, assets, &filling([v[0] + 15.0 + 0.0, v[1] + 15.0 + 28.0], row2, 10), &fill, mouse, &mut is_hover)?;
    hover.life = is_hover;
    // DrawManaBar
    let mv = [(ui.screen_width - 40) as f32, 22.0];
    let mut is_hover = false;
    let star_panel = |e: i32, a: i32, b: i32| fancy_star_panel(e, a, b);
    let star_fill = |e: i32, _a: i32, _b: i32| fancy_star_fill(e, s.mana_per, mana, last_star, cs);
    row_draw(
        batch,
        assets,
        &Row { anchor: mv, count: stars, offset: 0, per_draw: [0.0, 0.0], per_draw_pct: [0.0, 1.0], sprite_anchor: [0.0, 0.0], sprite_anchor_pct: [0.0, 0.0] },
        &star_panel,
        mouse,
        &mut is_hover,
    )?;
    row_draw(
        batch,
        assets,
        &Row { anchor: [mv[0] + 15.0, mv[1] + 16.0], count: stars, offset: 0, per_draw: [0.0, -2.0], per_draw_pct: [0.0, 1.0], sprite_anchor: [0.0, 0.0], sprite_anchor_pct: [0.5, 0.5] },
        &star_fill,
        mouse,
        &mut is_hover,
    )?;
    hover.mana = is_hover;
    Ok(hover)
}

/// `HorizontalBarsPlayerResourcesDisplaySet.Draw` (PrepareFields, the text by style, the two bars with their panels).
fn horizontal_bars(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, text_style: u8, p: &BarPlayer, ui: &BarsUi, l: &BarLabels) -> Result<BarHover, UiError> {
    let s = stats(p);
    let hp_seg = (s.life_max as f32 / s.life_per) as i32;
    let mp_seg = (s.mana_max as f32 / s.mana_per) as i32;
    let max_seg = 20;
    let hp_fruit = s.fruit;
    let hp_pct = s.life as f32 / s.life_max as f32;
    let mp_pct = s.mana as f32 / s.mana_max as f32;
    let mouse = ui.mouse;
    let num = 16;
    let mut num2 = 18;
    let num3 = ui.screen_width - 300 - 22 + num;
    if text_style == 2 {
        num2 += 2;
        life_label(batch, fonts, [num3 as f32, num2 as f32], -20.0, p, ui, l)?;
        horizontal_mana_text(batch, fonts, p, ui, l)?;
    } else if text_style == 1 {
        num2 += 4;
        life_label(batch, fonts, [num3 as f32, num2 as f32], -20.0, p, ui, l)?;
    }
    let hp_panel_mid = assets.get("Images/UI/PlayerResourceSets/HorizontalBars/HP_Panel_Middle").size[0] as i32;
    let mp_panel_mid = assets.get("Images/UI/PlayerResourceSets/HorizontalBars/MP_Panel_Middle").size[0] as i32;
    let hp_fill_w = assets.get("Images/UI/PlayerResourceSets/HorizontalBars/HP_Fill").size[0] as f32;
    let mp_fill_w = assets.get("Images/UI/PlayerResourceSets/HorizontalBars/MP_Fill").size[0] as f32;
    let mut v = [num3 as f32, num2 as f32];
    v[0] += ((max_seg - hp_seg) * hp_panel_mid) as f32;
    let life_panel = |e: i32, first: i32, last: i32| {
        if e == last {
            Elem { tex: "Images/UI/PlayerResourceSets/HorizontalBars/Panel_Left", offset: [0.0, 0.0], scale: 1.0, src: None }
                .with_tex("Images/UI/PlayerResourceSets/HorizontalBars/HP_Panel_Right", [-16.0, -10.0])
        } else if e != first {
            elem("Images/UI/PlayerResourceSets/HorizontalBars/HP_Panel_Middle")
        } else {
            elem("Images/UI/PlayerResourceSets/HorizontalBars/Panel_Left")
        }
    };
    let life_fill = |e: i32, _a: i32, _b: i32| {
        let frame = assets.get("Images/UI/PlayerResourceSets/HorizontalBars/HP_Fill").size;
        let tex = if e >= hp_seg - hp_fruit { "Images/UI/PlayerResourceSets/HorizontalBars/HP_Fill_Honey" } else { "Images/UI/PlayerResourceSets/HorizontalBars/HP_Fill" };
        let mut el = fill_by_values(e, [0, 0, frame[0] as i32, frame[1] as i32], hp_seg, hp_pct);
        el.tex = tex;
        el
    };
    let mut is_hover = false;
    row_draw(batch, assets, &Row { anchor: v, count: hp_seg + 2, offset: 0, per_draw: [0.0, 0.0], per_draw_pct: [1.0, 0.0], sprite_anchor: [0.0, 0.0], sprite_anchor_pct: [0.0, 0.0] }, &life_panel, mouse, &mut is_hover)?;
    row_draw(batch, assets, &Row { anchor: [v[0] + 6.0, v[1] + 6.0], count: hp_seg, offset: 0, per_draw: [hp_fill_w, 0.0], per_draw_pct: [0.0, 0.0], sprite_anchor: [0.0, 0.0], sprite_anchor_pct: [0.0, 0.0] }, &life_fill, mouse, &mut is_hover)?;
    let hp_hover = is_hover;
    let mut is_hover = false;
    let mut v2 = [(num3 - 10) as f32, (num2 + 24) as f32];
    v2[0] += ((max_seg - mp_seg) * mp_panel_mid) as f32;
    let mana_panel = |e: i32, first: i32, last: i32| {
        if e == last {
            elem("Images/UI/PlayerResourceSets/HorizontalBars/Panel_Left").with_tex("Images/UI/PlayerResourceSets/HorizontalBars/MP_Panel_Right", [-16.0, -6.0])
        } else if e != first {
            elem("Images/UI/PlayerResourceSets/HorizontalBars/MP_Panel_Middle")
        } else {
            elem("Images/UI/PlayerResourceSets/HorizontalBars/Panel_Left")
        }
    };
    let mana_fill = |e: i32, _a: i32, _b: i32| {
        let frame = assets.get("Images/UI/PlayerResourceSets/HorizontalBars/MP_Fill").size;
        let mut el = fill_by_values(e, [0, 0, frame[0] as i32, frame[1] as i32], mp_seg, mp_pct);
        el.tex = "Images/UI/PlayerResourceSets/HorizontalBars/MP_Fill";
        el
    };
    row_draw(batch, assets, &Row { anchor: v2, count: mp_seg + 2, offset: 0, per_draw: [0.0, 0.0], per_draw_pct: [1.0, 0.0], sprite_anchor: [0.0, 0.0], sprite_anchor_pct: [0.0, 0.0] }, &mana_panel, mouse, &mut is_hover)?;
    row_draw(batch, assets, &Row { anchor: [v2[0] + 6.0, v2[1] + 6.0], count: mp_seg, offset: 0, per_draw: [mp_fill_w, 0.0], per_draw_pct: [0.0, 0.0], sprite_anchor: [0.0, 0.0], sprite_anchor_pct: [0.0, 0.0] }, &mana_fill, mouse, &mut is_hover)?;
    Ok(BarHover { life: hp_hover, mana: is_hover })
}

impl Elem {
    fn with_tex(self, tex: &'static str, offset: [f32; 2]) -> Elem {
        Elem { tex, offset, scale: self.scale, src: self.src }
    }
}

/// The set's draw (`PlayerResourceSetsManager.Draw` -> the active set's `Draw`): the first part of `GUIBarsDrawInner`, in the
/// layer's batch (sampler as the layer's Begin). Returns the hover flags the set keeps for its `TryToHover`.
pub fn resource_set_draw(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, set: ResourceSet, p: &BarPlayer, ui: &BarsUi, l: &BarLabels) -> Result<BarHover, UiError> {
    match set {
        ResourceSet::Classic => {
            classic_bars(batch, assets, fonts, p, ui, l)?;
            Ok(classic_hover(p, ui, assets.get("Images/Heart").size[1] as i32))
        }
        ResourceSet::FancyClassic { with_text } => fancy_bars(batch, assets, fonts, with_text, p, ui, l),
        ResourceSet::HorizontalBars { text_style } => horizontal_bars(batch, assets, fonts, text_style, p, ui, l),
    }
}

/// `Main.DrawInterface_Resources_Breath` (Main.cs 44320): the air bubbles while the player is under water, or the lava bubbles
/// while lava-wet at full breath. Drawn in the second batch of `GUIBarsDrawInner` (Point-sampled, the UI matrix). The lava
/// bubbles take their source rectangle from the air bubble's size (vanilla's `TextureAssets.Bubble` in that draw).
pub fn breath_bubbles(batch: &mut UiBatch, assets: &Assets, p: &BarPlayer, ui: &BarsUi) -> Result<(), UiError> {
    if p.dead {
        return Ok(());
    }
    let flag = (p.lava_time < p.lava_max && p.lava_wet) || (p.lava_time < p.lava_max && p.breath == p.breath_max);
    let mut v = [p.top[0], p.top[1] + p.gfx_off_y];
    if ui.player_inventory && ui.screen_height < 1000 {
        v[1] += (p.height - 20) as f32;
    }
    // Vector2.Transform(vector - screenPosition, GameViewMatrix.ZoomMatrix), the zoom as a uniform scale
    v = [(v[0] - ui.screen_position[0]) * ui.zoom, (v[1] - ui.screen_position[1]) * ui.zoom];
    if !ui.player_inventory || ui.screen_height >= 1000 {
        v[1] -= 100.0;
    }
    v = [v[0] / ui.ui_scale, v[1] / ui.ui_scale];
    if ui.ingame_options || ui.in_game_ui_visible {
        v = [(ui.screen_width / 2) as f32, (ui.screen_height / 2 + 236) as f32];
        if ui.in_game_ui_visible {
            v[1] = (ui.screen_height - 64) as f32;
        }
    }
    if p.breath < p.breath_max && !p.ghost && !flag {
        let bubble = assets.get("Images/Bubble");
        let (bw, bh) = (bubble.size[0] as i32, bubble.size[1] as i32);
        for i in 1..(p.breath_max / 20 + 1) {
            let mut num2: i32 = 255;
            let mut num3: f32 = 1.0;
            if p.breath >= i * 20 {
                num2 = 255;
            } else {
                let num4 = (p.breath - (i - 1) * 20) as f32 / 20.0;
                num2 = (30.0 + 225.0 * num4) as i32;
                if num2 < 30 {
                    num2 = 30;
                }
                num3 = num4 / 4.0 + 0.75;
                if (num3 as f64) < 0.75 {
                    num3 = 0.75;
                }
            }
            let mut num5 = 0;
            let mut num6 = 0;
            if i > 10 {
                num5 -= 260;
                num6 += 26;
            }
            let pos = [v[0] + ((26 * (i - 1) + num5) as f32 - 125.0), v[1] + (32.0 + ((bh as f32) - (bh as f32) * num3) / 2.0 + num6 as f32)];
            let c = num2 as u8;
            batch.draw(bubble.id, bubble.size, Some([0, 0, bw, bh]), Dst::Pos(pos), [c, c, c, c], 0.0, [0.0, 0.0], [num3, num3], 0, 0.0)?;
        }
    }
    if !((p.lava_time < p.lava_max && !p.ghost) && flag) {
        return Ok(());
    }
    let num7 = p.lava_max / 10;
    let flame = assets.get("Images/Flame");
    let fh = flame.size[1] as i32;
    let bubble = assets.get("Images/Bubble");
    let (bw, bh) = (bubble.size[0] as i32, bubble.size[1] as i32);
    for j in 1..(p.lava_max / num7 + 1) {
        let mut num8: i32 = 255;
        let mut num9: f32 = 1.0;
        if p.lava_time >= j * num7 {
            num8 = 255;
        } else {
            let num10 = (p.lava_time - (j - 1) * num7) as f32 / num7 as f32;
            num8 = (30.0 + 225.0 * num10) as i32;
            if num8 < 30 {
                num8 = 30;
            }
            num9 = num10 / 4.0 + 0.75;
            if (num9 as f64) < 0.75 {
                num9 = 0.75;
            }
        }
        let mut num11 = 0;
        let mut num12 = 0;
        if j > 10 {
            num11 -= 260;
            num12 += 26;
        }
        let pos = [v[0] + ((26 * (j - 1) + num11) as f32 - 125.0), v[1] + (32.0 + ((fh as f32) - (fh as f32) * num9) / 2.0 + num12 as f32)];
        let c = num8 as u8;
        batch.draw(flame.id, flame.size, Some([0, 0, bw, bh]), Dst::Pos(pos), [c, c, c, c], 0.0, [0.0, 0.0], [num9, num9], 0, 0.0)?;
    }
    Ok(())
}

/// The result of the buff row: `hover_slot` is `drawBuffText` (the slot under the mouse, -1 for none, as
/// `DrawInterface_Resources_Buffs` returns it to its hover text, which is 8e1's); `mouse_interface` is the write to
/// `player.mouseInterface`; `remove_request` is the slot whose click vanilla removes (`TryRemovingBuff`; the command
/// `BUFF_REMOVE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuffsOut {
    pub hover_slot: i32,
    pub mouse_interface: bool,
    pub remove_request: Option<usize>,
}

/// `Main.TryGetBuffTime` (Main.cs 44205): the duration shown, or none for a buff that shows no time (the pet and
/// no-time flags, honey and the wet expert check, and the vampire seed's short buffs).
fn try_get_buff_time(p: &BarPlayer, ui: &BarsUi, slot: usize) -> Option<i32> {
    let num = p.buff_type[slot];
    let flags = (ui.buff_flags)(num);
    let vanity = flags & 1 != 0;
    let light = flags & 2 != 0;
    let no_time = flags & 4 != 0;
    if !vanity && !light && !no_time && (!p.honey_wet || num != 48) && (!p.wet || !ui.expert_mode || num != 46) {
        if ui.vampire_seed && p.buff_time[slot] < 10 && (num == 24 || num == 23 || num == 32) {
            return None;
        }
        return Some(p.buff_time[slot]);
    }
    None
}

/// `Main.DrawBuffIcon` (Main.cs 44222): the icon in the buff's alpha, its text (the handler's, else the duration when over 2
/// ticks' seconds), and the hover that raises the alpha, the click request and the alpha's clamp.
pub(crate) fn draw_buff_icon(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    p: &BarPlayer,
    ui: &BarsUi,
    alpha: &mut [f32; 44],
    handler_text: &dyn Fn(i32) -> Option<String>,
    l: &BarLabels,
    draw_buff_text: i32,
    slot: usize,
    x: i32,
    y: i32,
    out: &mut BuffsOut,
) -> Result<i32, UiError> {
    let num = p.buff_type[slot];
    if num == 0 {
        return Ok(draw_buff_text);
    }
    let a = alpha[slot];
    let color = color_f(a, a, a, a);
    let tex = assets.get(&format!("Images/Buff_{num}"));
    let (w, h) = (tex.size[0] as i32, tex.size[1] as i32);
    batch.draw(tex.id, tex.size, Some([0, 0, w, h]), Dst::Pos([x as f32, y as f32]), color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    let mut text = handler_text(num);
    if text.is_none() {
        if let Some(t) = try_get_buff_time(p, ui, slot) {
            if t > 2 {
                text = Some(localized_duration(t / 60, l));
            }
        }
    }
    if let Some(t) = text {
        draw_string(batch, fonts, FontId::ItemStack, &u16s(&t), [x as f32, (y + h) as f32], color, [0.0, 0.0], [0.8, 0.8])?;
    }
    let mut draw_buff_text = draw_buff_text;
    let (mx, my) = (ui.mouse[0], ui.mouse[1]);
    if mx < x + w && my < y + h && mx > x && my > y && !ui.ignore_mouse_interface {
        draw_buff_text = slot as i32;
        alpha[slot] += 0.1;
        let mut flag = ui.mouse_right && ui.mouse_right_release;
        if ui.using_gamepad {
            flag = ui.mouse_left && ui.mouse_left_release && ui.player_inventory;
            if ui.player_inventory {
                out.mouse_interface = true;
            }
        } else {
            out.mouse_interface = true;
        }
        if flag {
            out.remove_request = Some(slot);
        }
    } else {
        alpha[slot] -= 0.05;
    }
    if alpha[slot] > 1.0 {
        alpha[slot] = 1.0;
    } else if (alpha[slot] as f64) < 0.4 {
        alpha[slot] = 0.4;
    }
    if ui.using_gamepad && !ui.player_inventory {
        draw_buff_text = -1;
    }
    Ok(draw_buff_text)
}

/// Where the icon of the `n`th effect that shows lies: rows of 11.
pub fn buff_place(n: i32) -> [i32; 2] {
    [32 + n % 11 * 38, 76 + n / 11 * 50]
}

/// `Main.DrawInterface_Resources_Buffs` (Main.cs 44110): the buff icons in rows of 11 (`x` 32 + 38 per column, `y` 76 and +50 per
/// row), the empty slots' alpha set to 0.4. `alpha` is `Main.buffAlpha` (the client's, kept between frames). `handler_text(type)`
/// is the buff's `BuffTextHandlers` text, None when it has no handler or returns none (an input: see the module note).
pub fn buffs(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, p: &BarPlayer, ui: &BarsUi, alpha: &mut [f32; 44], handler_text: &dyn Fn(i32) -> Option<String>, l: &BarLabels) -> Result<BuffsOut, UiError> {
    let mut out = BuffsOut { hover_slot: -1, mouse_interface: false, remove_request: None };
    let mut num: i32 = -1;
    let num2 = 11;
    let mut num3 = 0;
    for i in 0..44usize {
        if p.buff_type[i] > 0 {
            let mut x = 32 + num3 * 38;
            let mut num4 = 76;
            let mut num5 = num3;
            while num5 >= num2 {
                num5 -= num2;
                x = 32 + num5 * 38;
                num4 += 50;
            }
            num = draw_buff_icon(batch, assets, fonts, p, ui, alpha, handler_text, l, num, i, x, num4, &mut out)?;
            num3 += 1;
        } else {
            alpha[i] = 0.4;
        }
    }
    out.hover_slot = num;
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------------------
// 8c2b part 2 (2026-12-12): the settings button, the control hints, the info accessories and the builder toggles.
//
// Layers (vanilla's own names, `reports/tmp-8/8c1/vanilla-layer-names.txt`): "Info Accessories Bar" (`DrawInterface_28_InfoAccs`),
// "Settings Button" (`DrawInterface_29_SettingsButton`), "Control Hints" (`DrawInterface_29B_ControlHints`), "Builder Accessories
// Bar" (`DrawInterface_31_BuilderAccToggles`). The hotbar and its lock icon are 8d, not here.
//
// Inputs as data: the snapshot's v42 fields (`PlayerSnap`, `WorldSnap`), the client values (decision 24: `mouseExit`, `exitScale`,
// `playerInventory`, `ingameOptionsWindow`; the client settings `PushEquipmentAreaUp` and `ShowGamepadHints`), the language
// strings (`InfoLabels`) and the client layout values another layer computes (`mH`, the housing icon counts, the equipment page).
//
// Hooks (named, not ported; each is a field of the layer's output, or an input): the hover writes (`Main.mouseInterface`,
// `cursorItemIconEnabled`, `mouseText` and `MouseTextNoOverride`, `changeItem`) are 8e1's; `SoundEngine.PlaySound(12)` and
// `DoStatefulTickSound` are 8h's; `UILinkPointNavigator.SetPosition` is the UI navigation's (returned as `link_points`);
// `IngameOptions.Open`/`Close` are 8g's (`SettingsOut::click`); the hide-info and builder toggle clicks are sim commands (the
// player module): `InfoOut::toggle_hide`, `BuilderOut::set_status`; the gamepad glyph of the settings button is not drawn
// (`SettingsOut::gamepad_glyph`).
//
// Not computable from the snapshot (v42 has what the decisions list; nothing else may be added), so they are inputs and the
// part is PARTLY in plan 70 '8c2b part 2': the info lines whose text reads weather and cloud values (`maxRaining`, `numClouds`,
// `windSpeedCurrent`, `Sandstorm.Happening`, `IsItStorming`), the fishing conditions, the ore finder's `BestOreType`, the NPC
// scans of the critter guide and the third eye (and their counter writes), `lastCreatureHit` and the banner kill count, the DPS
// meter, and the stopwatch's speed (`instantMovementAccumulatedThisFrame`, `isPerformingJump_DownDash`, `SlimeDontHyperJump`,
// `merman`, `ignoreWater`, `shimmerWet`, `trident`); and for the builder toggles `InfoAccMechShowWires`, `autoPaint`,
// `autoActuator` and `unlockedBiomeTorches`. These arrive as [`InfoOther`] texts and `BuilderGates` bools.
// ---------------------------------------------------------------------------------------------------------------------------

/// The settings button's inputs (`DrawInterface_29_SettingsButton`, `RefreshSettingsButtonStatus`, `DrawSettingButton`).
#[derive(Clone, Debug)]
pub struct SettingsInput<'a> {
    /// `PlayerInput.UIScreenWidth`, `UIScreenHeight`.
    pub ui_screen_width: i32,
    pub ui_screen_height: i32,
    /// `Main.playerInventory` and `Main.ingameOptionsWindow` (the client's, decision 24), `LocalPlayer.dead`.
    pub player_inventory: bool,
    pub ingame_options_window: bool,
    pub dead: bool,
    /// `PlayerInput.SettingsForUI.PushEquipmentAreaUp` (client setting).
    pub push_equipment_area_up: bool,
    /// `Player.GetAmountOfExtraAccessorySlotsToShow()` (0 to 2): reads `dye[]`, `armor[18..19]` and `IsItemSlotUnlockedAndUsable`,
    /// which the snapshot does not carry (an input: BLOCKED on those names).
    pub extra_accessory_slots: i32,
    /// `Main.mH` (0 or 256: the equipment area rule in the inventory layer, client layout).
    pub mh: i32,
    pub mouse: [i32; 2],
    /// `LocalPlayer.mouseInterface` before this layer, `PlayerInput.IgnoreMouseInterface`, `Main.mouseLeft`, `mouseLeftRelease`.
    pub mouse_interface: bool,
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub using_gamepad: bool,
    /// `Lang.inter[62]` ("Settings") and the size matcher "Settings".
    pub text: &'a str,
    pub size_matcher: &'a str,
}

/// The client-kept values of the settings button (decision 24): `Main.mouseExit` and `Main.exitScale` (0.8 at start, Main.cs 20064).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SettingsState {
    pub mouse_exit: bool,
    pub exit_scale: f32,
}

impl Default for SettingsState {
    fn default() -> Self {
        SettingsState { mouse_exit: false, exit_scale: 0.8 }
    }
}

/// What the settings button writes outside the draw (hooks).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsOut {
    /// `Main._settingsButtonIsPushedToSide`.
    pub pushed_to_side: bool,
    /// The draw ran (vanilla's gate passed) and the button's position (`UILinkPointNavigator.SetPosition(308, ..)`).
    pub drawn: bool,
    pub position: [i32; 2],
    /// `Some(open)`: the click ran `IngameOptions.Open` (true) or `Close` (false) (8g).
    pub click: Option<bool>,
    /// `Main.player[myPlayer].mouseInterface = true` was written (8e1).
    pub mouse_interface: bool,
    /// `SoundEngine.PlaySound(12)` (8h).
    pub sound12: bool,
    /// The gamepad branch ran (`PlayerInput.UsingGamepad`): its glyph (`MapFull`) is not drawn and the click can come from the trigger.
    pub gamepad_glyph: bool,
    /// `DrawSettingButton`'s `UILinkPointNavigator.SetPosition(308, (posX, posY))` (cs 46553), recorded when the button is drawn.
    pub link_point: Option<LinkPointOut>,
}

/// `Main.RefreshSettingsButtonStatus`: the button's position (and whether it is pushed to the side).
pub fn settings_button_position(i: &SettingsInput) -> ([i32; 2], bool) {
    let mut pos_x = i.ui_screen_width - 110;
    let mut pos_y = i.ui_screen_height - 20;
    let extra = i.extra_accessory_slots;
    if i.dead {
        pos_x += 40;
        return ([pos_x, pos_y], false);
    }
    pos_y -= (i.push_equipment_area_up as i32) * 30;
    let mut pushed = false;
    if !i.ingame_options_window {
        let mut num = 174 + i.mh;
        let num2 = 950;
        if i.ui_screen_height < num2 && extra == 2 {
            num -= (47.600002f32 * (extra - 1) as f32) as i32;
        }
        let num3 = num + (47.600002f32 * (8 + extra) as f32) as i32;
        if pos_y - 28 <= num3 {
            pos_x -= 140;
            pos_y = num3;
            pos_y -= 47;
            pos_y += 30;
            pushed = true;
        }
    }
    ([pos_x, pos_y], pushed)
}

/// `Main.DrawInterface_29_SettingsButton` with `DrawSettingButton` (Main.cs 46519, 46563): the "Settings" text in `DeathText`, four
/// black shadow copies at 2 px and the white one, scaled by `(scale - 0.2) * matcher.X / text.X` (MouseText measures), the scale
/// eased 0.02 per frame towards 0.96 (hovered) or 0.8. `state` is the client's `mouseExit`/`exitScale`.
pub fn settings_button(batch: &mut UiBatch, fonts: &TextFonts, i: &SettingsInput, state: &mut SettingsState) -> Result<SettingsOut, UiError> {
    let mut out = SettingsOut::default();
    if !(i.player_inventory || i.ingame_options_window || i.dead) {
        return Ok(out);
    }
    let (pos, pushed) = settings_button_position(i);
    out.pushed_to_side = pushed;
    out.drawn = true;
    out.position = pos;
    out.link_point = Some(LinkPointOut { id: 308, position: [pos[0] as f32, pos[1] as f32] });
    let (pos_x, pos_y) = (pos[0], pos[1]);
    let text = u16s(i.text);
    let matcher = measure(fonts, FontId::MouseText, &u16s(i.size_matcher));
    let size = measure(fonts, FontId::MouseText, &text);
    let death = measure(fonts, FontId::DeathText, &text);
    let num = matcher[0] / size[0];
    if state.mouse_exit {
        if (state.exit_scale as f64) < 0.96 {
            state.exit_scale += 0.02;
        }
    } else if (state.exit_scale as f64) > 0.8 {
        state.exit_scale -= 0.02;
    }
    for k in 0..5 {
        let (mut dx, mut dy) = (0i32, 0i32);
        let mut color = [0u8, 0, 0, 255];
        match k {
            0 => dx = -2,
            1 => dx = 2,
            2 => dy = -2,
            3 => dy = 2,
            _ => color = [255, 255, 255, 255],
        }
        draw_string(batch, fonts, FontId::DeathText, &text, [(pos_x + dx) as f32, (pos_y + dy) as f32], color, [death[0] / 2.0, death[1] / 2.0], [(state.exit_scale - 0.2) * num; 2])?;
    }
    let mut flag = false;
    if i.using_gamepad {
        out.gamepad_glyph = true;
    }
    let (mx, my) = (i.mouse[0] as f32, i.mouse[1] as f32);
    let (px, py) = (pos_x as f32, pos_y as f32);
    if mx > px - death[0] / 2.0 && mx < px + death[0] / 2.0 && my > py - death[1] / 2.0 && my < py + death[1] / 2.0 - 10.0 && !i.mouse_interface {
        if !i.ignore_mouse_interface {
            if !state.mouse_exit {
                out.sound12 = true;
            }
            state.mouse_exit = true;
            out.mouse_interface = true;
            if i.mouse_left_release && i.mouse_left {
                state.mouse_exit = false;
                state.exit_scale = 0.8;
                flag = true;
            }
        }
    } else {
        state.mouse_exit = false;
    }
    if flag {
        out.click = Some(!i.ingame_options_window);
    }
    Ok(out)
}

/// The control hints' inputs (`DrawInterface_29B_ControlHints` -> `DrawSpectatingControlHint`, Main.cs 45945).
#[derive(Clone, Debug)]
pub struct ControlHintInput<'a> {
    pub screen_width: i32,
    pub screen_height: i32,
    /// `LocalPlayer.spectating` and `CanDeathSpectate` (snapshot v42), `AnyoneToSpectate()` (see [`any_to_spectate`]).
    pub spectating: i32,
    pub can_death_spectate: bool,
    pub any_to_spectate: bool,
    /// `Main.drawingPlayerChat` (the chat layer's, 8e) and `PlayerInput.SettingsForUI.ShowGamepadHints` (client setting).
    pub drawing_player_chat: bool,
    pub show_gamepad_hints: bool,
    pub mouse_text_color: u8,
    /// `Language.GetTextValue("Game.SpectateHint")` and `("Game.SpectateHintChangeTarget")`.
    pub hint: &'a str,
    pub hint_change_target: &'a str,
}

/// `Player.AnyoneToSpectate()` for the local player `local` from the snapshot's player rows (`(slot, dead)`): `CanSpectate(i)` is
/// `active && (!dead || (i == spectating && deadTime < SpectatingLingerAfterDeath))`. The linger clause needs `deadTime`; it only
/// matters when `spectating >= 0`, where the hint condition is true anyway (`... || spectating >= 0`), so it is left out.
pub fn any_to_spectate(local: i32, rows: &[(i32, bool)]) -> bool {
    rows.iter().any(|&(slot, dead)| slot != local && !dead)
}

/// `Main.DrawSpectatingControlHint`: the hint text, centred at the bottom of the screen, with the chat manager's shadow.
pub fn control_hints(batch: &mut UiBatch, fonts: &TextFonts, i: &ControlHintInput) -> Result<bool, UiError> {
    if !(((i.can_death_spectate && i.any_to_spectate) || i.spectating >= 0) && !i.drawing_player_chat && !i.show_gamepad_hints) {
        return Ok(false);
    }
    let text = u16s(if i.spectating >= 0 { i.hint_change_target } else { i.hint });
    let w = measure(fonts, FontId::MouseText, &text)[0];
    let m = i.mouse_text_color;
    let input = TextInput { pulse: i.mouse_text_color, ..TextInput::default() };
    let pos = [(i.screen_width / 2) as f32 - w / 2.0, (i.screen_height - 30) as f32];
    let _ = draw_with_shadow(batch, fonts, FontId::MouseText, &text, pos, [m, m, m, m], 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, &input)?;
    Ok(true)
}

/// `Main.OurFavoriteColor`.
pub const OUR_FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];

/// The info accessories' player inputs: the v42 snapshot fields and the position.
#[derive(Clone, Debug, Default)]
pub struct InfoPlayer {
    pub acc_watch: i32,
    pub acc_watch_time: f64,
    pub acc_depth_meter: i32,
    pub acc_compass: i32,
    pub acc_calendar: bool,
    pub acc_weather_radio: bool,
    pub acc_stopwatch: bool,
    pub acc_ore_finder: bool,
    pub acc_fish_finder: bool,
    pub acc_jar_of_souls: bool,
    pub acc_dream_catcher: bool,
    pub acc_critter_guide: bool,
    pub acc_third_eye: bool,
    pub hide_info: [bool; 13],
    pub position: [f32; 2],
    pub width: i32,
    pub height: i32,
    pub chest: i32,
    pub sign: i32,
}

/// The world values of the info accessories (`WorldSnap` and the loaded world's size).
#[derive(Clone, Copy, Debug, Default)]
pub struct InfoWorld {
    pub time: f64,
    pub day_time: bool,
    pub moon_phase: i32,
    pub blood_moon: bool,
    pub eclipse: bool,
    pub world_surface: f64,
    pub rock_layer: f64,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
}

/// The client's values for the info accessories: screen, mouse, layout (decision 24 and the other layers' client layout).
#[derive(Clone, Copy, Debug, Default)]
pub struct InfoUi {
    pub screen_width: i32,
    pub screen_height: i32,
    pub player_inventory: bool,
    /// `Main.npcChatText` is non-empty (the NPC dialog is open): `CanShowInfoAccs` reads it.
    pub npc_chat_open: bool,
    pub mouse_text_color: u8,
    pub map_style: i32,
    pub map_enabled: bool,
    pub mouse: [i32; 2],
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `GameCulture.FromCultureName(Russian).IsActive` (English only for now: false).
    pub russian: bool,
    /// `Main.ShouldDrawInfoIconsHorizontally` (client layout, set by the inventory layer).
    pub horizontal_icons: bool,
    /// `Main.mH`, `Main.EquipPage`, `UILinkPointNavigator.Shortcuts.NPCS_IconsPerColumn` and `NPCS_IconsTotal`.
    pub mh: i32,
    pub equip_page: i32,
    pub npcs_icons_per_column: i32,
    pub npcs_icons_total: i32,
    /// `Main.mouseText` is already set by an earlier layer.
    pub mouse_text_taken: bool,
}

/// One info line whose text the port cannot compute from the snapshot (see the section note): the finished text and its colour
/// flags. `dim`: `infoTextColor = (100, 100, 100, mouseTextColor)` (the "none" texts). `gold`: the critter guide's gold critter
/// (`DrawInfoAccs_AdjustInfoTextColorsForNPC`).
#[derive(Clone, Debug, Default)]
pub struct InfoOther {
    pub text: String,
    pub dim: bool,
    pub gold: bool,
}

/// The language strings of the info accessories (`Language.GetTextValue`; `{0}` is the argument) and the hover labels
/// (`Lang.inter[95..106]`, by line number `num`).
#[derive(Clone, Debug)]
pub struct InfoLabels {
    pub time_am: String,
    pub time_pm: String,
    pub moon_phases: [String; 8],
    pub compass_east: String,
    pub compass_center: String,
    pub compass_west: String,
    pub depth: String,
    pub depth_level: String,
    pub layer_underworld: String,
    pub layer_caverns: String,
    pub layer_underground: String,
    pub layer_space: String,
    pub layer_surface: String,
    /// Indexed by `num` (0 watch, 1 weather, 2 fish finder, 3 compass, 4 depth, 5 third eye, 6 jar of souls, 7 calendar,
    /// 9 stopwatch, 10 ore finder, 11 critter guide, 12 dream catcher); 8 is unused (the calendar's `num` 8 maps to 7 for toggles).
    pub hover: [String; 13],
}

/// What the info accessories write outside the draw (hooks).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InfoOut {
    /// `Main.mouseText`/`MouseTextNoOverride(text)`: the hover label (8e1). `mouse_text_set`: `Main.mouseText = true` was written.
    pub hover_text: Option<String>,
    pub mouse_text_set: bool,
    /// `Main.player[myPlayer].mouseInterface = true` was written (8e1).
    pub mouse_interface: bool,
    /// The clicked toggle's index into `hideInfo` (`num26`): a sim command (the player module). `SoundEngine.PlaySound(12)` goes with it.
    pub toggle_hide: Option<usize>,
    /// `DoStatefulTickSound(ref infoAccMouseOver, state)`: the hovered icon's number (1-based) or -1 (8h).
    pub state: i32,
    /// `UILinkPointNavigator.SetPosition(1558 + n, pos)` per drawn icon, and `Shortcuts.INFOACCCOUNT`.
    pub link_points: Vec<LinkPointOut>,
    pub icon_count: i32,
}

fn fmt1(template: &str, arg: i32) -> String {
    template.replace("{0}", &arg.to_string())
}

/// `Main.GetInfoAccIconPosition`.
fn info_icon_position(ui: &InfoUi, drawn_count: i32, start_x: i32) -> (i32, i32) {
    let (mut x, mut y);
    if !ui.player_inventory {
        x = ui.screen_width - 280;
        y = -32;
        if ui.map_style == 1 && ui.map_enabled {
            y += 261;
        }
    } else if ui.horizontal_icons {
        x = ui.screen_width - 280 + 20 * drawn_count - 10;
        y = 94;
        if ui.map_style == 1 && ui.map_enabled {
            y += 261;
        }
    } else {
        // `inventoryScale` is 0.6 here (`DrawInterface_28_InfoAccs` sets it around the call).
        let num = (52.0f32 * 0.6f32) as i32;
        let num2 = 0.85f32;
        let num3 = (52.0f32 * num2) as i32;
        let per_column = ui.npcs_icons_per_column;
        let total = ui.npcs_icons_total;
        let num4 = ((total as f32) / (per_column as f32)).ceil() as i32;
        let num5 = total - 0.max((num4 - 1) * per_column);
        let num6 = per_column - num5;
        let mut num7 = 0.max(num4 - 4);
        if num4 >= 4 && num6 < 5 {
            num7 += 1;
        }
        let mut num8 = num7 * (num3 + 4);
        if ui.equip_page != 1 {
            num8 = 0;
        }
        x = 697 - num * 4 + ui.screen_width - 800 + 20 * (drawn_count % 2) - num8;
        y = 114 + ui.mh + num * 7 + num / 2 + 20 * (drawn_count / 2) + 8 * (drawn_count / 4) - 20;
        if ui.equip_page == 2 {
            x += num + num / 2;
            y -= num;
        }
    }
    x += start_x;
    (x, y)
}

/// `Main.DrawInfoAccs` (Main.cs 47791-48371) with `DrawInfoAccs_AdjustInfoTextColorsForNPC` (48372): up to 12 lines, each the first
/// eligible accessory not yet shown (watch, weather radio, calendar, fish finder, ore finder, critter guide, third eye, jar of
/// souls, dream catcher, stopwatch, compass, depth meter); the icon (`Images/UI/InfoIcon_<n>`, drawn also in the inventory, dimmed
/// when hidden) and, outside the inventory, the text with four black copies at 2 px and the coloured one. `other(num)` gives the
/// lines the snapshot cannot compute (see the section note); None where vanilla shows no line for that `num`.
pub fn info_accessories(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    p: &InfoPlayer,
    w: &InfoWorld,
    ui: &InfoUi,
    labels: &InfoLabels,
    other: &dyn Fn(usize) -> Option<InfoOther>,
) -> Result<InfoOut, UiError> {
    let mut out = InfoOut { state: -1, ..InfoOut::default() };
    // `CanShowInfoAccs`: `npcChatText` empty (or a chest open) and no sign open.
    let can_show = (!ui.npc_chat_open || p.chest > -1) && p.sign < 0;
    if !can_show {
        return Ok(out);
    }
    let (mut flag, mut flag2, mut flag3, mut flag4, mut flag5, mut flag6) = (false, false, false, false, false, false);
    let (mut flag7, mut flag8, mut flag9, mut flag10, mut flag11, mut flag12) = (false, false, false, false, false, false);
    let mut num: i32 = -1;
    let mut num2: i32 = -10;
    let mut num3: i32 = 0;
    let mut hover = String::new();
    let mut num4 = 215.0f32;
    let mut start_x = 0;
    if !ui.player_inventory && ui.russian {
        start_x = -50;
        num4 += 50.0;
    }
    let mtc = ui.mouse_text_color;
    let color = [100u8, 100, 100, mtc];
    let inv = ui.player_inventory;
    let hid = |k: usize| !p.hide_info[k] || inv;
    for i in 0..12i32 {
        let mut text2 = String::new();
        let mut text3 = String::new();
        let mut info_color = [mtc, mtc, mtc, mtc];
        let mut shadow_color = [0u8, 0, 0, 255];
        if p.acc_watch > 0 && !flag && hid(0) {
            num = 0;
            text3 = labels.hover[0].clone();
            let mut morning = labels.time_am.as_str();
            let mut num5 = w.time;
            if p.acc_watch_time != 0.0 {
                num5 = p.acc_watch_time;
            }
            if !w.day_time {
                num5 += 54000.0;
            }
            num5 = num5 / 86400.0 * 24.0;
            let num6 = 7.5f64;
            num5 = num5 - num6 - 12.0;
            if num5 < 0.0 {
                num5 += 24.0;
            }
            if num5 >= 12.0 {
                morning = labels.time_pm.as_str();
            }
            let mut num7 = num5 as i32;
            let mut num8 = num5 - num7 as f64;
            num8 = ((num8 * 60.0) as i32) as f64;
            let mut text4 = format!("{}", num8 as i32);
            if num8 < 10.0 {
                text4 = format!("0{text4}");
            }
            if num7 > 12 {
                num7 -= 12;
            }
            if num7 == 0 {
                num7 = 12;
            }
            if p.acc_watch == 1 {
                text4 = "00".to_string();
            } else if p.acc_watch == 2 {
                text4 = if num8 < 30.0 { "00".to_string() } else { "30".to_string() };
            }
            text2 = format!("{num7}:{text4} {morning}");
            flag = true;
        } else if p.acc_weather_radio && !flag5 && hid(1) {
            num = 1;
            text3 = labels.hover[1].clone();
            if let Some(o) = other(1) {
                text2 = o.text;
            }
            flag5 = true;
        } else if p.acc_calendar && !flag8 && hid(7) {
            num = if w.blood_moon && !w.day_time {
                8
            } else if !w.eclipse || !w.day_time {
                7
            } else {
                8
            };
            text3 = labels.hover[7].clone();
            if (0..8).contains(&w.moon_phase) {
                text2 = labels.moon_phases[w.moon_phase as usize].clone();
            }
            flag8 = true;
        } else if p.acc_fish_finder && !flag4 && hid(2) {
            num = 2;
            text3 = labels.hover[2].clone();
            if let Some(o) = other(2) {
                text2 = o.text;
            }
            flag4 = true;
        } else if p.acc_ore_finder && !flag10 && hid(10) {
            num = 10;
            text3 = labels.hover[10].clone();
            if let Some(o) = other(10) {
                text2 = o.text;
                if o.dim {
                    info_color = color;
                }
            }
            flag10 = true;
        } else if p.acc_critter_guide && !flag11 && hid(11) {
            flag11 = true;
            num = 11;
            text3 = labels.hover[11].clone();
            if let Some(o) = other(11) {
                text2 = o.text;
                if o.dim {
                    info_color = color;
                }
                if o.gold {
                    // `DrawInfoAccs_AdjustInfoTextColorsForNPC`: gold critters use the favourite colour, its shadow at 0.1.
                    info_color = OUR_FAVORITE_COLOR;
                    let m = |v: u8| ((v as f32) * 0.1f32) as u8;
                    shadow_color = [m(info_color[0]), m(info_color[1]), m(info_color[2]), mtc];
                    info_color[3] = mtc;
                }
            }
        } else if p.acc_third_eye && !flag6 && hid(5) {
            flag6 = true;
            num = 5;
            text3 = labels.hover[5].clone();
            if let Some(o) = other(5) {
                text2 = o.text;
                if o.dim {
                    info_color = color;
                }
            }
        } else if p.acc_jar_of_souls && !flag7 && hid(6) {
            flag7 = true;
            num = 6;
            text3 = labels.hover[6].clone();
            if let Some(o) = other(6) {
                text2 = o.text;
                if o.dim {
                    info_color = color;
                }
            }
        } else if p.acc_dream_catcher && !flag12 && hid(12) {
            num = 12;
            text3 = labels.hover[12].clone();
            flag12 = true;
            if let Some(o) = other(12) {
                text2 = o.text;
                if o.dim {
                    info_color = color;
                }
            }
        } else if p.acc_stopwatch && !flag9 && hid(9) {
            num = 9;
            text3 = labels.hover[9].clone();
            if let Some(o) = other(9) {
                text2 = o.text;
            }
            flag9 = true;
        } else if p.acc_compass > 0 && !flag3 && hid(3) {
            num = 3;
            text3 = labels.hover[3].clone();
            let n = ((p.position[0] + (p.width / 2) as f32) * 2.0 / 16.0 - w.max_tiles_x as f32) as i32;
            text2 = if n > 0 {
                fmt1(&labels.compass_east, n)
            } else if n >= 0 {
                labels.compass_center.clone()
            } else {
                fmt1(&labels.compass_west, -n)
            };
            flag3 = true;
        } else if p.acc_depth_meter > 0 && !flag2 && hid(4) {
            num = 4;
            text3 = labels.hover[4].clone();
            let mut num22 = ((((p.position[1] + p.height as f32) * 2.0 / 16.0) as f64) - w.world_surface * 2.0) as i32;
            let mut num23 = w.max_tiles_x as f32 / 4200.0;
            num23 *= num23;
            let center_y = p.position[1] + (p.height / 2) as f32;
            let num24 = ((center_y / 16.0 - (65.0 + 10.0 * num23)) as f64 / (w.world_surface / 5.0)) as f32;
            let bottom_y = p.position[1] + p.height as f32;
            let layer = if bottom_y > ((w.max_tiles_y - 204) * 16) as f32 {
                &labels.layer_underworld
            } else if (bottom_y as f64) > w.rock_layer * 16.0 {
                &labels.layer_caverns
            } else if num22 > 0 {
                &labels.layer_underground
            } else if !(num24 >= 1.0) {
                &labels.layer_space
            } else {
                &labels.layer_surface
            };
            num22 = num22.abs();
            let depth = if num22 != 0 { fmt1(&labels.depth, num22) } else { labels.depth_level.clone() };
            text2 = format!("{depth} {layer}");
            flag2 = true;
        }
        if text2.is_empty() {
            continue;
        }
        let (mut x, y) = info_icon_position(ui, num3, start_x);
        if num >= 0 {
            num3 += 1;
            let num25 = if ui.screen_height < 650 { 20 } else { 22 };
            let mut vector2 = [x as f32, (y + 74 + num25 * i + 52) as f32];
            let num26 = if num == 8 { 7 } else { num } as usize;
            let icon = assets.get(&format!("Images/UI/InfoIcon_{num}"));
            let (iw, ih) = (icon.size[0] as f32, icon.size[1] as f32);
            let mut color2 = [255u8, 255, 255, 255];
            let mut flag14 = false;
            let (mx, my) = (ui.mouse[0] as f32, ui.mouse[1] as f32);
            if inv {
                vector2 = [x as f32, y as f32];
                if mx >= vector2[0] && my >= vector2[1] && mx <= vector2[0] + iw && my <= vector2[1] + ih {
                    out.state = num3;
                    if !ui.ignore_mouse_interface {
                        flag14 = true;
                        out.mouse_interface = true;
                        if ui.mouse_left && ui.mouse_left_release {
                            out.toggle_hide = Some(num26);
                        }
                        if !ui.mouse_text_taken && !out.mouse_text_set {
                            hover = text3.clone();
                            out.mouse_text_set = true;
                        }
                    }
                }
                if p.hide_info[num26] {
                    color2 = [80, 80, 80, 70];
                }
            } else if mx >= vector2[0] && my >= vector2[1] && mx <= vector2[0] + iw && my <= vector2[1] + ih && !ui.mouse_text_taken && !out.mouse_text_set {
                num2 = i;
                hover = text3.clone();
                out.mouse_text_set = true;
            }
            out.link_points.push(LinkPointOut { id: 1558 + num3 - 1, position: [vector2[0] + iw * 0.75, vector2[1] + ih * 0.75] });
            batch.draw(icon.id, icon.size, Some([0, 0, icon.size[0] as i32, icon.size[1] as i32]), Dst::Pos(vector2), color2, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
            if flag14 {
                let hl = assets.get("Images/UI/InfoIcon_13");
                batch.draw(hl.id, hl.size, None, Dst::Pos([vector2[0] - 2.0, vector2[1] - 2.0]), OUR_FAVORITE_COLOR, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
            }
            x += 20;
        }
        out.icon_count = num3;
        if inv {
            continue;
        }
        let units = u16s(&text2);
        let mut scale = [1.0f32, 1.0];
        let m4 = measure(fonts, FontId::MouseText, &units);
        if m4[0] > num4 {
            scale[0] = num4 / m4[0];
        }
        if scale[0] < 0.58 {
            scale[1] = 1.0 - scale[0] / 3.0;
        }
        for n in 0..5 {
            let (mut dx, mut dy) = (0i32, 0i32);
            let mut c3 = shadow_color;
            match n {
                0 => dx = -2,
                1 => dx = 2,
                2 => dy = -2,
                3 => dy = 2,
                _ => c3 = info_color,
            }
            if i > num2 && i < num2 + 2 {
                c3 = [c3[0] / 3, c3[1] / 3, c3[2] / 3, c3[3] / 3];
            }
            let num29 = if ui.screen_height < 650 { 20 } else { 22 };
            draw_string(batch, fonts, FontId::MouseText, &units, [(x + dx) as f32, (y + 74 + num29 * i + dy + 48) as f32], c3, [0.0, 0.0], scale)?;
        }
    }
    if !hover.is_empty() {
        if inv {
            out.mouse_interface = true;
        }
        out.hover_text = Some(hover);
    }
    Ok(out)
}

/// The builder toggles' gates that the snapshot does not carry (`InfoAccMechShowWires`, `autoPaint`, `autoActuator`,
/// `unlockedBiomeTorches`: BLOCKED on those names; inputs). `rulerLine` and `rulerGrid` are in [`PlayerView`].
#[derive(Clone, Copy, Debug, Default)]
pub struct BuilderGates {
    pub info_acc_mech_show_wires: bool,
    pub auto_paint: bool,
    pub auto_actuator: bool,
    pub unlocked_biome_torches: bool,
}

/// What the builder toggles write outside the draw (hooks).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuilderOut {
    /// The clicked toggle `(index, new builderAccStatus)`: a sim command (the player module); `PlaySound(12)`/`(22)` goes with it.
    pub set_status: Vec<(usize, u8)>,
    /// `Main.player[myPlayer].mouseInterface = true` (8e1) and the hover text (`MouseTextNoOverride`/`MouseText`, 8e1).
    pub mouse_interface: bool,
    pub hover_text: Option<String>,
    /// `DoStatefulTickSound(ref toggleAccMouseOver, state)`: the hovered icon's number or -1 (8h).
    pub state: i32,
    /// `UILinkPointNavigator.SetPosition(6000 + n, pos)` and `Shortcuts.BUILDERACCCOUNT`.
    pub link_points: Vec<LinkPointOut>,
    pub icon_count: i32,
}

/// The builder toggles' hover texts (`Language.GetTextValue`), by `num3`: 0 ruler on/off, 1 mechanical ruler on/off, 2 actuation
/// device on/off, 3 paint sprayer on/off, 8 wire mode forced/normal, the wire names and the four wire states, and the block
/// replacer and torch swapper on/off.
#[derive(Clone, Debug, Default)]
pub struct BuilderLabels {
    pub ruler: [String; 2],
    pub mech_ruler: [String; 2],
    pub actuation: [String; 2],
    pub paint_sprayer: [String; 2],
    pub wire_mode: [String; 2],
    pub wire_names: [String; 5],
    pub wire_states: [String; 4],
    pub block_replacer: [String; 2],
    pub torch_swapper: [String; 2],
}

/// The builder toggles' client inputs.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuilderUi {
    pub player_inventory: bool,
    /// `Main.npcChatText` is non-empty, kept as vanilla's dead `false ||` (the gate is `sign >= 0` only), so unused.
    pub mouse: [i32; 2],
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
}

/// `Main.DrawBuilderAccToggles(start)` (Main.cs 48434-48686; `start` is (10, 77) from `DrawInterface_31_BuilderAccToggles`) with
/// `DrawBlockReplacementIcon` (43420) and `DrawTorchBiomeSwapIcon` (43460): the toggles for the ruler, the grid, the actuation
/// device, the paint sprayer, the wires and the actuators, then the block replacer and (when unlocked) the torch swapper.
#[allow(clippy::too_many_arguments)]
pub fn builder_toggles(
    batch: &mut UiBatch,
    assets: &Assets,
    start: [f32; 2],
    status: &[u8; 12],
    ruler_line: bool,
    ruler_grid: bool,
    gates: &BuilderGates,
    sign: i32,
    ui: &BuilderUi,
    l: &BuilderLabels,
) -> Result<BuilderOut, UiError> {
    let mut out = BuilderOut { state: -1, ..BuilderOut::default() };
    if !ui.player_inventory || sign >= 0 {
        return Ok(out);
    }
    let mut start = start;
    let mut num = 0i32;
    // `GetBuilderAccsCountToShow`
    let block_replace_icons = 1;
    let torch_god_icons = gates.unlocked_biome_torches as i32;
    let total = gates.info_acc_mech_show_wires as i32 * 6 + ruler_line as i32 + ruler_grid as i32 + gates.auto_actuator as i32 + gates.auto_paint as i32 + block_replace_icons + torch_god_icons;
    start[1] += (24 * torch_god_icons) as f32;
    let flag = total >= 10;
    let mut status = *status;
    let value = assets.get("Images/UI/BuilderIcons");
    let hl = assets.get("Images/UI/InfoIcon_13");
    let c127 = [127u8, 127, 127, 255];
    for i in 0..10i32 {
        let mut num3 = i - 2;
        if i == 0 {
            num3 = 8;
        } else if i == 1 {
            num3 = 9;
        }
        let mut rect = [0i32, 16, 14, 14];
        let mut color = [255u8, 255, 255, 255];
        let mut vector = [start[0], start[1] + (num * 24) as f32];
        if flag {
            vector[1] -= 24.0;
        }
        // `Utils.CenteredRectangle(vector, (14, 14)).Contains(MouseScreen.ToPoint())`
        let (cx, cy) = (vector[0] - 7.0, vector[1] - 7.0);
        let (px, py) = (ui.mouse[0] as f32, ui.mouse[1] as f32);
        let flag2 = (px >= cx as f32 && px < cx + 14.0 && py >= cy && py < cy + 14.0) && !ui.ignore_mouse_interface;
        let flag3 = flag2 && ui.mouse_left && ui.mouse_left_release;
        let s = status[num3 as usize];
        match num3 {
            8 | 0 | 1 | 3 | 2 => {
                let (gate, texts): (bool, &[String; 2]) = match num3 {
                    8 => (gates.info_acc_mech_show_wires, &l.wire_mode),
                    0 => (ruler_line, &l.ruler),
                    1 => (ruler_grid, &l.mech_ruler),
                    3 => (gates.auto_paint, &l.paint_sprayer),
                    _ => (gates.auto_actuator, &l.actuation),
                };
                if !gate {
                    continue;
                }
                rect[0] = num3 * 16;
                color = if s == 0 { color } else { c127 };
                if flag2 {
                    out.mouse_interface = true;
                    // wire mode: forced when status 0; the others: "On" when status 0
                    out.hover_text = Some(if s == 0 { texts[0].clone() } else { texts[1].clone() });
                }
                if flag3 {
                    let ns = if s == 0 { 1 } else { 0 };
                    status[num3 as usize] = ns;
                    out.set_status.push((num3 as usize, ns));
                }
            }
            4 | 5 | 6 | 7 | 9 => {
                if !gates.info_acc_mech_show_wires {
                    continue;
                }
                rect[0] = num3 * 16;
                if s != 0 {
                    color = if s == 1 {
                        c127
                    } else if s == 2 {
                        mul2(c127, 0.66)
                    } else {
                        mul2(c127, 0.33)
                    };
                }
                if flag2 {
                    out.mouse_interface = true;
                    let name = match num3 {
                        4 => &l.wire_names[0],
                        5 => &l.wire_names[1],
                        6 => &l.wire_names[2],
                        7 => &l.wire_names[3],
                        _ => &l.wire_names[4],
                    };
                    out.hover_text = Some(format!("{}: {}", name, l.wire_states[(s as usize).min(3)]));
                }
                if flag3 {
                    let mut ns = s + 1;
                    if ns >= 3 {
                        ns = 0;
                    }
                    status[num3 as usize] = ns;
                    out.set_status.push((num3 as usize, ns));
                }
            }
            11 => continue,
            _ => {}
        }
        batch.draw(value.id, value.size, Some(rect), Dst::Pos(vector), color, 0.0, [rect[2] as f32 / 2.0, rect[3] as f32 / 2.0], [1.0, 1.0], 0, 0.0)?;
        if flag2 {
            batch.draw(hl.id, hl.size, None, Dst::Pos(vector), OUR_FAVORITE_COLOR, 0.0, [hl.size[0] as f32 / 2.0, hl.size[1] as f32 / 2.0], [1.0, 1.0], 0, 0.0)?;
        }
        out.link_points.push(LinkPointOut { id: 6000 + num + block_replace_icons + torch_god_icons, position: [vector[0] + rect[2] as f32 * 0.15, vector[1] + rect[3] as f32 * 0.15] });
        if flag2 {
            out.state = num;
        }
        num += 1;
    }
    if side_icon(batch, assets, ui, "Images/UI/BlockReplace_0", 3, 10, 44, 23, flag, 0, status[10], &l.block_replacer, &mut out)? {
        out.state = num;
    }
    num += 1;
    if gates.unlocked_biome_torches {
        if side_icon(batch, assets, ui, "Images/Extra_211", 4, 11, 68, 47, flag, 1, status[11], &l.torch_swapper, &mut out)? {
            out.state = num;
        }
        num += 1;
    }
    out.icon_count = num;
    Ok(out)
}

/// `Color.MultiplyRGBA(Color(f, f, f, f))`: each channel times the float, as XNA's `Color.Multiply` (clamped, truncated).
fn mul2(c: [u8; 4], f: f32) -> [u8; 4] {
    let m = |v: u8| ((v as f32 * f) as i32).clamp(0, 255) as u8;
    [m(c[0]), m(c[1]), m(c[2]), m(c[3])]
}

/// `DrawBlockReplacementIcon` and `DrawTorchBiomeSwapIcon` (pivot (0, 0)): one frame of a `frames`-wide strip, the status on
/// `builderAccStatus[idx]` (0 is on), the highlight frame when hovered. Returns whether it is hovered.
#[allow(clippy::too_many_arguments)]
fn side_icon(
    batch: &mut UiBatch,
    assets: &Assets,
    ui: &BuilderUi,
    tex: &str,
    frames: i32,
    idx: usize,
    y_normal: i32,
    y_pushed: i32,
    push_up: bool,
    gamepad_offset: i32,
    status: u8,
    texts: &[String; 2],
    out: &mut BuilderOut,
) -> Result<bool, UiError> {
    if !ui.player_inventory {
        return Ok(false);
    }
    let _ = gamepad_offset;
    let y = if push_up { y_pushed } else { y_normal };
    let scale = 0.9f32;
    let on = status == 0;
    let value = assets.get(tex);
    let fw = value.size[0] as i32 / frames;
    let fh = value.size[1] as i32;
    // block replacer: frame 0 when on, 1 when off, highlight 2; torch swapper: frame 1 when on, 0 when off, highlight 3 when on, else 2
    let (frame, hl_frame) = if frames == 3 { (if on { 0 } else { 1 }, 2) } else { (if on { 1 } else { 0 }, if on { 3 } else { 2 }) };
    let (mx, my) = (ui.mouse[0], ui.mouse[1]);
    let mut hovered = false;
    if mx > 0 && (mx as f32) < fw as f32 * scale && my > y && (my as f32) < y as f32 + fh as f32 * scale && !ui.ignore_mouse_interface {
        hovered = true;
        out.mouse_interface = true;
        out.hover_text = Some(if on { texts[0].clone() } else { texts[1].clone() });
        if ui.mouse_left && ui.mouse_left_release {
            out.set_status.push((idx, if on { 1 } else { 0 }));
        }
    }
    let pos = [0.0, y as f32];
    batch.draw(value.id, value.size, Some([frame * fw, 0, fw, fh]), Dst::Pos(pos), [255, 255, 255, 255], 0.0, [0.0, 0.0], [scale, scale], 0, 0.0)?;
    if hovered {
        batch.draw(value.id, value.size, Some([hl_frame * fw, 0, fw, fh]), Dst::Pos(pos), OUR_FAVORITE_COLOR, 0.0, [0.0, 0.0], [scale, scale], 0, 0.0)?;
    }
    out.link_points.push(LinkPointOut { id: 6000 + gamepad_offset, position: [pos[0] + fw as f32 * 0.65, pos[1] + fh as f32 * 0.65] });
    Ok(hovered)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// 8d1a2 (plan 70): the hotbar layer, `Main.GUIHotbarDrawInner` (Main.cs 44500-44566; the layer 'Vanilla: Hotbar', table index 31,
// `DrawInterface_30_Hotbar`), and the hotbar lock icon, `Main.DrawHotbarLockIcon` (Main.cs 43381-43412; called from the inventory
// draw at Main.cs 41933, so the inventory driver (8d1b1) calls it too).
//
// Inputs are data for one frame. The client-kept `Main.hotbarScale[10]` is `HotbarState` (decision 24): read and written, as
// vanilla's static. The slot draws are `slot::draw_hotbar_slot` (contexts 13 and 36). Not draws, so they are outputs (hooks):
// `mouseInterface`, `cursorItemIconEnabled` and `hoverItemName`/`rare` (8e1, the tooltip), `changeItem` (the existing
// `selected_item` input: the caller sends it), the lock icon's `mouseText` (8e1) and `PlaySound(22)` (8h). The lock click's
// toggle of `hbLocked` is NOT applied here: it needs a new input bit (plan 70, decision I). `clicked` says it happened.
// ---------------------------------------------------------------------------------------------------------------------------------

/// `Main.hotbarScale[10]` (Main.cs 1758): the selected slot grows to 1, the others start at 0.75. Client-kept (decision 24).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HotbarState {
    pub scale: [f32; 10],
}

impl Default for HotbarState {
    fn default() -> Self {
        HotbarState { scale: [1.0, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0.75] }
    }
}

/// One item the hotbar layer reads: the record and its colour, the host's count text (`num22`; -1 for none), `Animated`, and
/// `AffixName()` (empty when the item has no name: `Item.Name` is empty, as the layer's own test reads it).
#[derive(Clone, Debug, PartialEq)]
pub struct HotbarItem {
    pub item: terraria_rs::item_record::ItemRecord,
    pub color: [u8; 4],
    pub count: i32,
    pub animated: bool,
    pub affix_name: String,
}

/// The hotbar layer's inputs for one frame (the frame's `SlotFrame` is passed beside it).
pub struct HotbarInput<'a> {
    /// `Main.playerInventory` (client-kept, decision 24), `LocalPlayer.ghost`, `LocalPlayer.spectating` (Main.cs 44504).
    pub player_inventory: bool,
    pub ghost: bool,
    pub spectating: i32,
    /// `inventory[0..9]`, the ten hotbar slots.
    pub slots: [HotbarItem; 10],
    /// `inventory[selectedItem]`, the held item (`LocalPlayer.HeldItem`); `None` when the index is outside the inventory.
    pub selected: Option<HotbarItem>,
    /// `Lang.inter[37]`: the name text when the selected item has no name.
    pub fallback_name: &'a str,
    /// `Main.mouseX`, `Main.mouseY` (after the UI zoom setter), `Main.mouseLeft`.
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    /// `player.hbLocked`, `PlayerInput.IgnoreMouseInterface`, `LocalPlayer.controlTorch`, `LocalPlayer.channel`, `Main.blockMouse`.
    pub hb_locked: bool,
    pub ignore_mouse_interface: bool,
    pub control_torch: bool,
    pub channel: bool,
    pub block_mouse: bool,
}

/// What the hotbar layer writes outside its draws (the hooks named above). `drawn` false: the gate returned at the top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HotbarOut {
    pub drawn: bool,
    /// `player.mouseInterface = true` (8e1).
    pub mouse_interface: bool,
    /// `player.cursorItemIconEnabled = false` (8e1).
    pub cursor_item_icon_disabled: bool,
    /// `player.changeItem = i` (a click on slot i while the bar is not locked): the existing `selected_item` input.
    pub change_item: Option<i32>,
    /// `hoverItemName` (AffixName, plus ` (stack)` when the stack is above 1): the tooltip (8e1).
    pub hover_name: Option<String>,
    /// `rare` (-12 for an expert item): the tooltip's colour (8e1).
    pub hover_rare: Option<i32>,
    /// The hovered slot (0-9): `Main.HoverItem` is that slot's item (plan 72 round 4 item 4).
    pub hover_slot: Option<usize>,
}

/// `Main.GUIHotbarDrawInner` (Main.cs 44500-44566), one frame. Order as vanilla: the gate, the selected name (`MouseText`, at
/// (236 - w/2, 0) in the colour `mouseTextColor` x4), the ten slots (each with its scale update, position, hover and draw), then
/// the selected overlay (context 36 at (num, 20), scale 1, light alpha 225) when `HasActiveOverride || selectedItem >= 10`,
/// `selectedItem != 58` and the held item is not air. `state` is the client's `hotbarScale`, updated in place.
pub fn hotbar_layer(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input: &TextInput, frame: &crate::slot::SlotFrame, state: &mut HotbarState, h: &HotbarInput) -> Result<HotbarOut, crate::slot::SlotDrawError> {
    use crate::slot::{draw_hotbar_slot, SlotDraw};
    let mut out = HotbarOut::default();
    if h.player_inventory || h.ghost || h.spectating >= 0 {
        return Ok(out);
    }
    out.drawn = true;

    // 44504-44509: the name text. `Name` non-empty: `AffixName()`; else `Lang.inter[37]`.
    let name: &str = match &h.selected {
        Some(s) if !s.affix_name.is_empty() => &s.affix_name,
        _ => h.fallback_name,
    };
    let units: Vec<u16> = name.encode_utf16().collect();
    let w = measure(fonts, FontId::MouseText, &units)[0];
    let c = frame.mouse_text_colour;
    draw_string(batch, fonts, FontId::MouseText, &units, [236.0 - w / 2.0, 0.0], [c, c, c, c], [0.0, 0.0], [1.0, 1.0])?;

    // 44510-44554: the ten slots. `TextureAssets.InventoryBack` is the slot's background size.
    let back = assets.get("Images/Inventory_Back").size;
    let (bw, bh) = (back[0] as f32, back[1] as f32);
    let mut num: i32 = 20;
    for k in 0..10 {
        // 44511-44526: the scale animation. The selected slot (without an override) grows by 0.05 to 1; the others shrink by 0.05
        // while above 0.75 (the test is a double compare, as vanilla writes it).
        let mut sc = state.scale[k];
        if k as i32 == frame.selected_item && !frame.has_override {
            if sc < 1.0 {
                sc += 0.05;
            }
        } else if (sc as f64) > 0.75 {
            sc -= 0.05;
        }
        state.scale[k] = sc;
        // 44527-44530: the position (y) and the light alpha of this scale.
        let y = (20.0f32 + 22.0f32 * (1.0f32 - sc)) as i32;
        let alpha = (75.0f32 + 150.0f32 * sc) as i32;
        let slot = &h.slots[k];
        // 44531-44545: the hover. The mouse is in the background's rectangle (scaled); it writes the hover outputs and a click.
        let (mx, my) = (h.mouse[0], h.mouse[1]);
        if !h.hb_locked
            && !h.ignore_mouse_interface
            && !h.control_torch
            && mx >= num
            && (mx as f32) <= num as f32 + bw * sc
            && my >= y
            && (my as f32) <= y as f32 + bh * sc
            && !h.channel
        {
            out.mouse_interface = true;
            out.cursor_item_icon_disabled = true;
            if h.mouse_left && !h.hb_locked && !h.block_mouse {
                out.change_item = Some(k as i32);
            }
            let mut text = slot.affix_name.clone();
            let stack = slot.item.stack;
            if stack > 1 {
                text = format!("{text} ({stack})");
            }
            out.hover_name = Some(text);
            out.hover_rare = Some(if slot.item.expert != 0 { -12 } else { slot.item.rare });
            out.hover_slot = Some(k as usize);
        }
        // 44552-44554: `ItemSlot.Draw(..., 13, i, (num, y), light)` with `inventoryScale = hotbarScale[i]`.
        draw_hotbar_slot(
            batch,
            assets,
            fonts,
            frame,
            &SlotDraw {
                link_point_id: -1,
                item: slot.item,
                color: slot.color,
                context: 13,
                slot: k as i32,
                position: [num as f32, y as f32],
                light: [255, 255, 255, alpha as u8],
                scale: sc,
                count: slot.count,
                animated: slot.animated, pulse: 0, glow: Default::default() },
            input,
        )?;
        // 44555: the next slot's x.
        num += (bw * sc) as i32 + 4;
    }

    // 44556-44566: the selected overlay (context 36).
    let shown = (frame.has_override || frame.selected_item >= 10) && frame.selected_item != 58;
    if let Some(sel) = &h.selected {
        let air = sel.item.type_ <= 0 || sel.item.stack <= 0;
        if shown && !air {
            let y = (20.0f32 + 22.0f32 * (1.0f32 - 1.0f32)) as i32;
            let alpha = (75.0f32 + 150.0f32 * 1.0f32) as i32;
            draw_hotbar_slot(
                batch,
                assets,
                fonts,
                frame,
                &SlotDraw {
                    link_point_id: -1,
                    item: sel.item,
                    color: sel.color,
                    context: 36,
                    slot: frame.selected_item,
                    position: [num as f32, y as f32],
                    light: [255, 255, 255, alpha as u8],
                    scale: 1.0,
                    count: sel.count,
                    animated: sel.animated, pulse: 0, glow: Default::default() },
                input,
            )?;
        }
    }
    Ok(out)
}

/// The lock icon's inputs: `Main.DrawHotbarLockIcon(pivotTopLeftX, pivotTopLeftY, pushSideToolsUp)` (Main.cs 43381).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LockIcon {
    pub pivot: [i32; 2],
    pub push_side_tools_up: bool,
    /// `player.hbLocked`: the texture is `Images/Lock_0` when locked and `Images/Lock_1` when not (Main.cs 43390).
    pub hb_locked: bool,
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ignore_mouse_interface: bool,
}

/// The lock icon's writes outside its draw. `clicked` is the hook for the `hbLocked` toggle (decision I, NOT applied).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LockOut {
    /// `player.mouseInterface = true` on hover (8e1).
    pub mouse_interface: bool,
    /// The hover text: `Lang.inter[5]` when unlocked, `Lang.inter[6]` when locked (`MouseText`, drawn by the Mouse Text layer, 8e1),
    /// with `mouseText = true`.
    pub mouse_text: Option<i32>,
    /// A click (`mouseLeft && mouseLeftRelease`): `SoundEngine.PlaySound(22)` (8h) and the `hbLocked` toggle (HOOK, decision I).
    pub clicked: bool,
}

/// `Main.DrawHotbarLockIcon` (Main.cs 43381-43412): the icon at (pivot x, 21 + pivot y), or (pivot x, pivot y) when the side
/// tools are pushed up, at scale 0.9 from the left half of its two-frame texture; on hover, the right frame in `OurFavoriteColor`
/// over it. The click is an output (`LockOut::clicked`).
pub fn draw_hotbar_lock_icon(batch: &mut UiBatch, assets: &Assets, l: &LockIcon) -> Result<LockOut, UiError> {
    let mut out = LockOut::default();
    let num = if l.push_side_tools_up { l.pivot[1] } else { 21 + l.pivot[1] };
    let tex = assets.get(if !l.hb_locked { "Images/Lock_1" } else { "Images/Lock_0" });
    let (w, h) = (tex.size[0] as i32, tex.size[1] as i32);
    // `Texture2D.Frame(2)` is frame 0 (x 0, width Width / 2); `Frame(2, 1, 1)` is frame 1 (x Width / 2).
    let fw = w / 2;
    let rect0 = [0, 0, fw, h];
    let rect1 = [fw, 0, fw, h];
    let s = 0.9f32;
    let (mx, my) = (l.mouse[0], l.mouse[1]);
    let mut flag = false;
    if mx > l.pivot[0] && (mx as f32) < l.pivot[0] as f32 + fw as f32 * s && my > num && (my as f32) < num as f32 + h as f32 * s && !l.ignore_mouse_interface {
        flag = true;
        out.mouse_interface = true;
        out.mouse_text = Some(if !l.hb_locked { 5 } else { 6 });
        if l.mouse_left && l.mouse_left_release {
            out.clicked = true;
        }
    }
    let pos = [l.pivot[0] as f32, num as f32];
    batch.draw(tex.id, tex.size, Some(rect0), Dst::Pos(pos), [255, 255, 255, 255], 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
    if flag {
        batch.draw(tex.id, tex.size, Some(rect1), Dst::Pos(pos), OUR_FAVORITE_COLOR, 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
    }
    Ok(out)
}

// ---- plan 70, 8d1b1: the inventory grid, the ammo row and the trash slot (layer 27, Inventory) ----

/// `DrawInventory`'s grid (Main.cs 41905-41926, `inventoryScale` 0.85): ten columns (i) of five rows (j), slot `i + 10 j`, drawn
/// column by column; the position is `(int)(20 + 56 i * 0.85)` by `(int)(20 + 56 j * 0.85)` (the `num + num2` of `DrawInventory` are 0).
/// `items[k]` is inventory slot k (k < 50); `glow` is the glow state with `invAlpha` (`None` draws no glow). The mouse branches of the vanilla loop are input (8e1 and 8d2), not draws.
pub fn inventory_grid(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input: &TextInput, f: &crate::slot::SlotFrame, items: &[crate::slot::InvItem], coin: &mut crate::coin::CoinSlotState, glow: Option<crate::glow::GlowInput>) -> Result<(), crate::slot::SlotDrawError> {
    assert!(items.len() >= 50, "inventory_grid: 50 slots");
    let scale = 0.85f32;
    for i in 0..10 {
        for j in 0..5 {
            let x = (20.0f32 + (i * 56) as f32 * scale) as i32 as f32;
            let y = (20.0f32 + (j * 56) as f32 * scale) as i32 as f32;
            let slot = i + j * 10;
            let it = items[slot as usize];
            let d = crate::slot::SlotDraw { link_point_id: -1, item: it.item, color: it.color, context: 0, slot, position: [x, y], light: [0, 0, 0, 0], scale, count: -1, animated: it.animated, pulse: 0, glow: glow.map_or(Default::default(), |g| g.slot_glow(slot as usize, false)) };
            let cd = coin.update_draw_state(slot as usize, 0, coin_item(&it));
            crate::slot::draw_inventory_slot(batch, assets, fonts, f, &d, &cd, input)?;
        }
    }
    Ok(())
}

/// The `CoinSlot.UpdateDrawState` input of a slot: its item type and stack (air slots pass their record as it is).
fn coin_item(it: &crate::slot::InvItem) -> crate::coin::CoinItem {
    crate::coin::CoinItem { item_type: it.item.type_, stack: it.item.stack }
}

/// `mouseTextColor` label of `DrawInventory` (Main.cs 42638-42642 "Coins", 42656-42659 "Ammo"): `MouseText` at `(x, 84 + (h - h * ratio) / 2)`,
/// scale `0.75 * ratio`, where `ratio` is the width of the C# literal over the width of the `Lang.inter` text, and `h` the literal's
/// height. The colour is `mouseTextColor` in all three channels and alpha. `literal` is the C# string, `text` the Lang value (English).
fn inventory_label(batch: &mut UiBatch, fonts: &TextFonts, f: &crate::slot::SlotFrame, literal: &str, text: &str, x: f32) -> Result<(), crate::slot::SlotDrawError> {
    let m_lit = measure(fonts, FontId::MouseText, &u16s(literal));
    let m_txt = measure(fonts, FontId::MouseText, &u16s(text));
    let ratio = m_lit[0] / m_txt[0];
    let y = 84.0f32 + (m_lit[1] - m_lit[1] * ratio) / 2.0;
    let c = f.mouse_text_colour;
    draw_string(batch, fonts, FontId::MouseText, &u16s(text), [x, y], [c, c, c, c], [0.0, 0.0], [0.75 * ratio, 0.75 * ratio])?;
    Ok(())
}

/// `Lang.inter[26]` ("Coins" in English) at x 496 (Main.cs 42638-42642).
pub fn inventory_coins_label(batch: &mut UiBatch, fonts: &TextFonts, f: &crate::slot::SlotFrame) -> Result<(), crate::slot::SlotDrawError> {
    inventory_label(batch, fonts, f, "Coins", "Coins", 496.0)
}

/// `Lang.inter[27]` ("Ammo" in English) at x 532 (Main.cs 42656-42659). Drawn before the ammo row, as its own call: the recorded
/// section `DrawInventoryAmmo` starts at the row, so the label is not part of `inventory_ammo`.
pub fn inventory_ammo_label(batch: &mut UiBatch, fonts: &TextFonts, f: &crate::slot::SlotFrame) -> Result<(), crate::slot::SlotDrawError> {
    inventory_label(batch, fonts, f, "Ammo", "Ammo", 532.0)
}

/// `DrawInventory`'s coin row (Main.cs 42638-42655): the "Coins" label, then slots 50-53 in context 1 at x 497 and
/// `y = (int)(85 + n * 56 * 0.6 + 20)`, scale 0.6, each with its `CoinSlot` state (`update_draw_state`, context 1).
/// `items[n]` is slot 50 + n.
pub fn inventory_coin_row(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input: &TextInput, f: &crate::slot::SlotFrame, items: &[crate::slot::InvItem; 4], coin: &mut crate::coin::CoinSlotState) -> Result<(), crate::slot::SlotDrawError> {
    inventory_coins_label(batch, fonts, f)?;
    let scale = 0.6f32;
    for n in 0..4 {
        let y = (85.0f32 + (n * 56) as f32 * scale + 20.0) as i32 as f32;
        let it = items[n as usize];
        let slot = 50 + n;
        let d = crate::slot::SlotDraw { link_point_id: -1, item: it.item, color: it.color, context: 1, slot, position: [497.0, y], light: [0, 0, 0, 0], scale, count: -1, animated: it.animated, pulse: 0, glow: Default::default() };
        let cd = coin.update_draw_state(slot as usize, 1, coin_item(&it));
        crate::slot::draw_inventory_slot(batch, assets, fonts, f, &d, &cd, input)?;
    }
    Ok(())
}

/// `DrawInventory`'s ammo row (Main.cs 42652-42672, `inventoryScale` 0.6): context 2, slots 54-57 at x 534, y `(int)(85 + 56 n * 0.6 + 20)`.
/// `items[n]` is slot 54 + n. The coin row (context 1, slots 50-53) is 8d3.
pub fn inventory_ammo(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input: &TextInput, f: &crate::slot::SlotFrame, items: &[crate::slot::InvItem; 4], coin: &mut crate::coin::CoinSlotState) -> Result<(), crate::slot::SlotDrawError> {
    let scale = 0.6f32;
    for n in 0..4 {
        let y = (85.0f32 + (n * 56) as f32 * scale + 20.0) as i32 as f32;
        let it = items[n as usize];
        let slot = 54 + n;
        let d = crate::slot::SlotDraw { link_point_id: -1, item: it.item, color: it.color, context: 2, slot, position: [534.0, y], light: [0, 0, 0, 0], scale, count: -1, animated: it.animated, pulse: 0, glow: Default::default() };
        let cd = coin.update_draw_state(slot as usize, 2, coin_item(&it));
        crate::slot::draw_inventory_slot(batch, assets, fonts, f, &d, &cd, input)?;
    }
    Ok(())
}

/// `DrawTrashItemSlot(pivotTopLeftX, pivotTopLeftY)` (Main.cs 43251-43268): context 6 at `(448 + px, 258 + py)`, scale 0.85. While
/// `ChestOrShopUIVisible` (a client UI flag, an input) the slot moves to `(453 + px, 426 + py)` with scale 0.755. The pivot is the
/// layout's (the caller passes it; DrawInventory passes (0, 0)).
pub fn inventory_trash(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input: &TextInput, f: &crate::slot::SlotFrame, item: crate::slot::InvItem, pivot: [i32; 2], chest_or_shop_visible: bool, coin: &mut crate::coin::CoinSlotState) -> Result<(), crate::slot::SlotDrawError> {
    let (mut x, mut y, scale) = (448 + pivot[0], 258 + pivot[1], 0.85f32);
    let mut scale = scale;
    if chest_or_shop_visible {
        y += 168;
        scale = 0.755;
        x += 5;
    }
    let d = crate::slot::SlotDraw { link_point_id: -1, item: item.item, color: item.color, context: 6, slot: 0, position: [x as f32, y as f32], light: [0, 0, 0, 0], scale, count: -1, animated: item.animated, pulse: 0, glow: Default::default() };
    // Context 6 has no coin animation (`UpdateDrawState` default branch): the call is made for the same shape as the others.
    let cd = coin.update_draw_state(0, 6, coin_item(&item));
    crate::slot::draw_inventory_slot(batch, assets, fonts, f, &d, &cd, input)
}

// ---- plan 70, 8d4a: the inventory sort button (layer 27, Inventory; Main.cs 42771-42796; decisions 59-60) ----

/// `TextureAssets.InventorySort[0..1]` (`Images/UI/Sort_0`, `Sort_1`; AssetInitializer 574-576), sizes read from the `.xnb`
/// headers (8d4a): both 30 x 30.
pub const INVENTORY_SORT_TEXTURES: [(&str, u32, u32); 2] = [("Images/UI/Sort_0", 30, 30), ("Images/UI/Sort_1", 30, 30)];

/// Adds the two sort-button textures to a UI `Assets` table (the sizes of `INVENTORY_SORT_TEXTURES`).
pub fn add_inventory_sort_textures(assets: &mut Assets) {
    for (name, w, h) in INVENTORY_SORT_TEXTURES {
        assets.add(name, w, h);
    }
}

/// The button's top-left corner (Main.cs 42775-42777: `num86 = 534`, `num87 = 244`) and its size (`num88`, `num89` = 30).
pub const INVENTORY_SORT_POS: [i32; 2] = [534, 244];
pub const INVENTORY_SORT_SIZE: i32 = 30;

/// `inventorySortMouseOver` (decision 59): the client-kept hover flag of the sort button (the flag of `DoStatefulTickSound`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InventorySortState {
    pub mouse_over: bool,
}

/// The inputs of the sort button that are not the client's draw state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventorySortInput {
    /// `Main.mouseX`, `Main.mouseY` (screen pixels).
    pub mouse: [i32; 2],
    /// `Main.mouseLeft` (the button is down this tick).
    pub mouse_left: bool,
    /// `Main.mouseLeftRelease` (the release edge is still unconsumed at this point of the draw).
    pub mouse_left_release: bool,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `LocalPlayerHasPendingInventoryActions()`: the hit test is off while a pending action locks the inventory.
    pub pending_actions: bool,
    /// `mouseText` (a tooltip already set earlier in the layer): the sort tooltip is not shown then.
    pub mouse_text: bool,
    /// `player[myPlayer].chest` (the draw gate needs -1).
    pub chest: i32,
    /// `npcShop` (decision 60: client-kept, passed in by the caller until 8d5 decides the shop state).
    pub npc_shop: i32,
}

/// What the sort button writes outside the draw (the hooks of vanilla's branch).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InventorySortOut {
    /// The button was drawn (the gate passed).
    pub drawn: bool,
    /// `player[myPlayer].mouseInterface = true` while the mouse is on the button.
    pub mouse_interface: bool,
    /// `DoStatefulTickSound` turned the hover flag on: sound 12 is played by the caller.
    pub play_tick_sound: bool,
    /// `MouseTextNoOverride(Language.GetTextValue("GameUI.SortInventory"))`: the English text, when shown.
    pub hover_text: Option<String>,
    /// `UILinkPointNavigator.SetPosition(302, (534 + 30 * 0.75, 244 + 30 * 0.75))` (Main.cs 42770, in the same gate as the draw).
    pub link_point: Option<LinkPointOut>,
    /// The click (`mouseLeft && mouseLeftRelease` on the hovered button, Main.cs 42778): `ItemSorting.SortInventory()` is requested.
    /// The caller runs the sort (the host fallback, kind 9, or the local sort) when it is set.
    pub sort_request: bool,
    /// `mouseLeftRelease = false` at the click (Main.cs 42778): the host clears the release so no other element takes it.
    pub consume_mouse_left_release: bool,
    /// `SoundEngine.PlaySound(12)` at the click (Main.cs 42779), the sort sound. Not the hover tick (`play_tick_sound`).
    pub play_sort_sound: bool,
}

/// `Main.DrawInventory`'s sort button (Main.cs 42771-42796, layer 27): drawn only when `chest == -1 && npcShop == 0`, at (534, 244),
/// 30 x 30, with texture `Sort_1` while the hover flag is on and `Sort_0` otherwise. The hit test is vanilla's inclusive box
/// (534..=564, 244..=274) and needs `!ignore_mouse_interface && !pending_actions`. The hover flag is updated as
/// `DoStatefulTickSound` does it (`state.mouse_over` becomes the hit result). The click (`mouseLeft && mouseLeftRelease` on the
/// hovered button) sets `sort_request`, `consume_mouse_left_release` and `play_sort_sound`; the caller runs the sort (vanilla's
/// `ItemSorting.SortInventory()`, kind 9 on the client side). When the gate fails, nothing is drawn and the flag keeps its value
/// (vanilla does not reach `DoStatefulTickSound`).
pub fn inventory_sort_button(batch: &mut UiBatch, assets: &Assets, state: &mut InventorySortState, input: &InventorySortInput) -> Result<InventorySortOut, UiError> {
    let mut out = InventorySortOut::default();
    if !(input.chest == -1 && input.npc_shop == 0) {
        return Ok(out);
    }
    out.drawn = true;
    let [x, y] = INVENTORY_SORT_POS;
    let s = INVENTORY_SORT_SIZE;
    // Main.cs 42767-42770: num86 = 534, num87 = 244, num88 = num89 = 30; the point is the corner plus 0.75 of the size.
    out.link_point = Some(LinkPointOut { id: 302, position: [x as f32 + s as f32 * 0.75, y as f32 + s as f32 * 0.75] });
    let [mx, my] = input.mouse;
    let hover = mx >= x && mx <= x + s && my >= y && my <= y + s && !input.ignore_mouse_interface && !input.pending_actions;
    if hover {
        out.mouse_interface = true;
        // Main.cs 42776-42780: the click is inside the hover branch, before DoStatefulTickSound and the draw.
        if input.mouse_left && input.mouse_left_release {
            out.consume_mouse_left_release = true;
            out.sort_request = true;
            out.play_sort_sound = true;
        }
        if !input.mouse_text {
            out.hover_text = Some("Sort Inventory".to_string());
        }
    }
    if hover != state.mouse_over {
        state.mouse_over = hover;
        out.play_tick_sound = hover;
    }
    let name = if state.mouse_over { "Images/UI/Sort_1" } else { "Images/UI/Sort_0" };
    draw_at(batch, assets.get(name), None, [x as f32, y as f32], [255, 255, 255, 255], [0.0, 0.0])?;
    Ok(out)
}

#[cfg(test)]
mod inventory_sort_tests {
    use super::*;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, TextureId};

    fn setup() -> (UiBatch, Assets) {
        let mut assets = Assets::new();
        add_inventory_sort_textures(&mut assets);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        (batch, assets)
    }

    fn open(mouse: [i32; 2]) -> InventorySortInput {
        InventorySortInput { mouse, mouse_left: false, mouse_left_release: false, ignore_mouse_interface: false, pending_actions: false, mouse_text: false, chest: -1, npc_shop: 0 }
    }

    /// A click on the button: the button held (`mouseLeft`) with the release edge unconsumed.
    fn click(mouse: [i32; 2]) -> InventorySortInput {
        InventorySortInput { mouse_left: true, mouse_left_release: true, ..open(mouse) }
    }

    /// (texture id, dst, colour, origin, scale) of the texture call `i`.
    fn texture_call(batch: &UiBatch, i: usize) -> (TextureId, Dst, [u8; 4], [f32; 2], [f32; 2]) {
        match &batch.calls()[i] {
            UiCall::Texture { texture, dst, color, origin, scale, .. } => (*texture, *dst, *color, *origin, *scale),
            other => panic!("expected a texture call, got {other:?}"),
        }
    }

    #[test]
    fn position_and_size_are_vanilla() {
        assert_eq!(INVENTORY_SORT_POS, [534, 244]);
        assert_eq!(INVENTORY_SORT_SIZE, 30);
        assert_eq!(INVENTORY_SORT_TEXTURES, [("Images/UI/Sort_0", 30, 30), ("Images/UI/Sort_1", 30, 30)]);
    }

    /// The sort producer at three UI scales (9c4c): the draw does not depend on `UIScale`; the navigator stores
    /// `position * UIScale` (cs 479): 556.5 * 1.0 = 556.5, * 1.5 = 834.75, * 2.0 = 1113.0 (266.5 * the same factors: 266.5, 399.75, 533.0).
    #[test]
    fn sort_producer_stores_the_hand_values_at_three_ui_scales() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &open([0, 0])).unwrap();
        let p = out.link_point.unwrap();
        assert_eq!(p.stored(1.0), [556.5, 266.5]);
        assert_eq!(p.stored(1.5), [834.75, 399.75]);
        assert_eq!(p.stored(2.0), [1113.0, 533.0]);
    }

    #[test]
    fn idle_button_draws_sort_0_at_the_corner_without_hover() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &open([0, 0])).unwrap();
        assert!(out.drawn && !out.mouse_interface && !out.play_tick_sound && out.hover_text.is_none());
        assert!(!st.mouse_over);
        // 9c4c: SetPosition(302, (556.5, 266.5)) (Main.cs 42770: 534 + 30 * 0.75, 244 + 30 * 0.75), recorded in the draw's gate.
        assert_eq!(out.link_point, Some(LinkPointOut { id: 302, position: [556.5, 266.5] }));
        let (tex, dst, color, origin, scale) = texture_call(&batch, 0);
        assert_eq!(tex, assets.get("Images/UI/Sort_0").id);
        assert_eq!(dst, Dst::Pos([534.0, 244.0]));
        assert_eq!((color, origin, scale), ([255, 255, 255, 255], [0.0, 0.0], [1.0, 1.0]));
    }

    #[test]
    fn hover_turns_the_flag_on_draws_sort_1_and_shows_the_tooltip() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &open([540, 250])).unwrap();
        assert!(st.mouse_over && out.mouse_interface && out.play_tick_sound);
        assert_eq!(out.hover_text.as_deref(), Some("Sort Inventory"));
        assert_eq!(texture_call(&batch, 0).0, assets.get("Images/UI/Sort_1").id);
        // Still hovered: no second tick sound.
        let again = inventory_sort_button(&mut batch, &assets, &mut st, &open([540, 250])).unwrap();
        assert!(!again.play_tick_sound && st.mouse_over);
    }

    #[test]
    fn hit_box_is_inclusive_on_both_far_edges() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        assert!(inventory_sort_button(&mut batch, &assets, &mut st, &open([564, 274])).unwrap().mouse_interface);
        let mut st = InventorySortState::default();
        assert!(!inventory_sort_button(&mut batch, &assets, &mut st, &open([565, 274])).unwrap().mouse_interface);
        let mut st = InventorySortState::default();
        assert!(!inventory_sort_button(&mut batch, &assets, &mut st, &open([540, 275])).unwrap().mouse_interface);
        let mut st = InventorySortState::default();
        assert!(!inventory_sort_button(&mut batch, &assets, &mut st, &open([533, 250])).unwrap().mouse_interface);
    }

    #[test]
    fn ignore_mouse_interface_and_pending_actions_block_the_hover() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let ignore = InventorySortInput { ignore_mouse_interface: true, ..open([540, 250]) };
        assert!(!inventory_sort_button(&mut batch, &assets, &mut st, &ignore).unwrap().mouse_interface);
        let pending = InventorySortInput { pending_actions: true, ..open([540, 250]) };
        assert!(!inventory_sort_button(&mut batch, &assets, &mut st, &pending).unwrap().mouse_interface);
        assert!(!st.mouse_over);
    }

    #[test]
    fn an_open_chest_hides_the_button_and_keeps_the_flag() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState { mouse_over: true };
        let chest = InventorySortInput { chest: 3, ..open([540, 250]) };
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &chest).unwrap();
        assert!(!out.drawn && out.hover_text.is_none() && !out.mouse_interface);
        assert!(out.link_point.is_none(), "no SetPosition when the gate fails (9c4c)");
        assert!(st.mouse_over);
        assert!(batch.calls().is_empty());
    }

    #[test]
    fn an_open_shop_hides_the_button() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let shop = InventorySortInput { npc_shop: 17, ..open([540, 250]) };
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &shop).unwrap();
        assert!(!out.drawn && !st.mouse_over);
        assert!(batch.calls().is_empty());
    }

    #[test]
    fn a_click_with_the_release_requests_the_sort_clears_the_release_and_plays_sound_12() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &click([540, 250])).unwrap();
        assert!(out.sort_request && out.consume_mouse_left_release && out.play_sort_sound);
        // The hover tick is still reported in the same tick (vanilla's DoStatefulTickSound after the click).
        assert!(out.play_tick_sound && out.mouse_interface);
        assert_eq!(out.hover_text.as_deref(), Some("Sort Inventory"));
    }

    #[test]
    fn a_click_without_the_release_edge_requests_nothing() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let held = InventorySortInput { mouse_left_release: false, ..click([540, 250]) };
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &held).unwrap();
        assert!(!out.sort_request && !out.consume_mouse_left_release && !out.play_sort_sound);
        assert!(out.mouse_interface, "the hover still holds the mouse");
        let no_button = InventorySortInput { mouse_left: false, ..click([540, 250]) };
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &no_button).unwrap();
        assert!(!out.sort_request && !out.consume_mouse_left_release && !out.play_sort_sound);
    }

    #[test]
    fn a_click_with_pending_actions_or_outside_the_box_requests_nothing() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let pending = InventorySortInput { pending_actions: true, ..click([540, 250]) };
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &pending).unwrap();
        assert!(!out.sort_request && !out.consume_mouse_left_release && !out.play_sort_sound && !out.mouse_interface);
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &click([565, 274])).unwrap();
        assert!(!out.sort_request && !out.consume_mouse_left_release && !out.play_sort_sound);
        let ignore = InventorySortInput { ignore_mouse_interface: true, ..click([540, 250]) };
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &ignore).unwrap();
        assert!(!out.sort_request && !out.consume_mouse_left_release);
    }

    #[test]
    fn hover_only_does_not_clear_the_release() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let hover = InventorySortInput { mouse_left: false, mouse_left_release: true, ..open([540, 250]) };
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &hover).unwrap();
        assert!(out.mouse_interface && out.play_tick_sound);
        assert!(!out.consume_mouse_left_release && !out.sort_request && !out.play_sort_sound);
    }

    #[test]
    fn an_earlier_tooltip_suppresses_the_sort_tooltip_only() {
        let (mut batch, assets) = setup();
        let mut st = InventorySortState::default();
        let busy = InventorySortInput { mouse_text: true, ..open([540, 250]) };
        let out = inventory_sort_button(&mut batch, &assets, &mut st, &busy).unwrap();
        assert!(out.mouse_interface && out.hover_text.is_none() && st.mouse_over);
    }
}

// ---- plan 70, 8d5a: the world chest panel (ChestUI.cs 53-78 UpdateHover, 79-101 Draw, 102-180 DrawName, 182-305 DrawButton(s),
// 324-356 DrawSlots for contexts 3 and 4 with the world chest; decisions 43, 59, 64). ---- plan 70, 8d5b-2: the bank modes (chest < -1:
// piggy, safe, forge, void vault) use the same panel: the name is the bank's, the rename button is hidden, the slots are context 4
// (piggy, safe, forge) or 32 (void vault, with the bag pulse). The savings text (8d5c) is not here. ----

/// `ChestUI.ButtonID` (ChestUI.cs 9-24).
pub mod chest_button {
    pub const LOOT_ALL: usize = 0;
    pub const DEPOSIT_ALL: usize = 1;
    pub const QUICK_STACK: usize = 2;
    pub const RESTOCK: usize = 3;
    pub const SORT: usize = 4;
    pub const RENAME: usize = 5;
    pub const RENAME_CANCEL: usize = 6;
    pub const COUNT: usize = 7;
}

/// `Main.inventoryScale` as `ChestUI.Draw` and `DrawSlots` set it (ChestUI.cs 83, 358).
pub const CHEST_SCALE: f32 = 0.755;
/// The slot grid (`DrawSlots`: 10 columns, 4 rows) and its left edge (73).
pub const CHEST_COLS: i32 = 10;
pub const CHEST_ROWS: i32 = 4;
pub const CHEST_LEFT: i32 = 73;
/// `Chest.maxItems` of a world chest (`Chest.cs`, 40 items).
pub const CHEST_SLOTS: usize = 40;
/// The buttons' column x (`DrawButtons`, 506) and the name's x (`DrawName`, 504). Buttons are 26 apart from `invBottom + 40`.
const CHEST_BUTTON_X: i32 = 506;
const CHEST_NAME_X: f32 = 504.0;
/// `UpdateHover`'s step and limits (ChestUI.cs 53-78).
const CHEST_HOVER_STEP: f32 = 0.05;
const CHEST_SCALE_MIN: f32 = 0.75;
const CHEST_SCALE_MAX: f32 = 1.0;

/// The chest's tile (`Main.tile[player.chestX, player.chestY]`): its type and frame, for the default name (`DrawName`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileRef {
    pub tile_type: i32,
    pub frame_x: i32,
}

/// The English legacy strings the chest panel reads, resolved by the caller from the legacy keys of `trs_lang` (decision 4):
/// `Lang.inter` (the whole array, by vanilla index), `Lang.chestType`, `Lang.chestType2`, `Lang.dresserType`, and the item name
/// of id 3988 (`Lang.GetItemNameValue(3988)`). `bank_name` is `DrawName`'s bank text by bank index (piggy 0, safe 1, forge 2, void
/// vault 3): `Lang.inter[32]`, `Lang.inter[33]`, `Lang.GetItemNameValue(3813)`, `Lang.GetItemNameValue(4076)` (ChestUI.cs 143-155).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChestLang {
    pub inter: Vec<String>,
    pub chest_type: Vec<String>,
    pub chest_type2: Vec<String>,
    pub dresser_type: Vec<String>,
    pub item_3988: String,
    pub bank_name: [String; 4],
}

/// The bank index of a `player.chest` value below -1 (`-2` piggy 0, `-3` safe 1, `-4` defender's forge 2, `-5` void vault 3), or
/// `None` for a world chest (> -1) or closed (-1). The slot context is `container_slot_context`.
pub fn bank_index(chest: i32) -> Option<u8> {
    if (-5..=-2).contains(&chest) {
        Some((-2 - chest) as u8)
    } else {
        None
    }
}

/// The slot context of the open container's grid (`ChestUI.DrawSlots`, 324-356): 3 for a world chest, 4 for the piggy, safe and
/// forge, 32 for the void vault. Closed (-1) has no grid: `None`.
pub fn container_slot_context(chest: i32) -> Option<i32> {
    match chest {
        c if c > -1 => Some(3),
        -4..=-2 => Some(4),
        -5 => Some(32),
        _ => None,
    }
}

/// `DrawName`'s default name of a world chest with an empty name (ChestUI.cs 135-158): tile 21 is `chestType[frameX / 36]`,
/// tile 467 with `frameX / 36 == 4` is item 3988, other 467 is `chestType2[frameX / 36]`, tile 88 is `dresserType[frameX / 54]`.
/// Any other tile gives the empty text. A frame index outside the vanilla array gives the empty text (vanilla would throw).
pub fn default_chest_name(tile: TileRef, lang: &ChestLang) -> String {
    let at = |v: &[String], i: i32| -> String {
        if i < 0 {
            String::new()
        } else {
            v.get(i as usize).cloned().unwrap_or_default()
        }
    };
    match tile.tile_type {
        21 => at(&lang.chest_type, tile.frame_x / 36),
        467 if tile.frame_x / 36 == 4 => lang.item_3988.clone(),
        467 => at(&lang.chest_type2, tile.frame_x / 36),
        88 => at(&lang.dresser_type, tile.frame_x / 54),
        _ => String::new(),
    }
}

/// The rename text field of the chest panel (decision 43: client-kept, not in the snapshot). `active` is `Main.editChest`,
/// `text` is `Main.npcChatText`, and the caret is `Main.instance.textBlinkerCount` and `textBlinkerState` (ChestUI.cs 170-177).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChestRenameField {
    pub active: bool,
    pub text: Vec<u16>,
    pub blinker_count: i32,
    pub blinker_state: u8,
}

impl ChestRenameField {
    /// One caret step, as `DrawName` runs it on each draw while editing: the count goes up, and at 20 the state flips and the
    /// count is reset.
    pub fn step_caret(&mut self) {
        self.blinker_count += 1;
        if self.blinker_count >= 20 {
            self.blinker_state = if self.blinker_state == 0 { 1 } else { 0 };
            self.blinker_count = 0;
        }
    }
}

/// The chest panel's client-kept state (decisions 59 and 64): the button scales and hover flags (`ChestUI.ButtonScale`,
/// `ButtonHovered`, zero scales at start as `new float[]`), the scroll row (`StartingRowForDrawing`, clamped at each draw),
/// the last highest row (`LastHighestChestRow`), and the rename field (decision 43).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChestUiState {
    pub button_scale: [f32; chest_button::COUNT],
    pub button_hovered: [bool; chest_button::COUNT],
    pub starting_row: i32,
    pub last_highest_row: i32,
    pub rename: ChestRenameField,
}

/// The chest panel's inputs that are not the client's draw state. `name` is the open chest's name (the snapshot's name units,
/// `name_len` of them; empty when it has none). `pulse` is the void vault's blocked-slot pulse bytes (`item_inputs::bag_pulse`,
/// 40 entries), read for context 32 only; empty for the other containers.
#[derive(Clone)]
pub struct ChestPanelInput<'a> {
    /// `Main.mouseX`, `Main.mouseY` (screen pixels).
    pub mouse: [i32; 2],
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `Main.mouseLeft`, `Main.mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `player[myPlayer].chest`: -1 when closed; a world chest is > -1; a bank is -2 to -5 (`bank_index`, `container_slot_context`).
    pub chest: i32,
    /// `PipsUseGrid` or `NewCraftingUI.Visible`: vanilla's `Draw` gate also hides the panel (and resets the buttons).
    pub hidden_by_ui: bool,
    /// `Main.instance.invBottom`.
    pub inv_bottom: i32,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: u8,
    /// `Main.OurFavoriteColor` (the colour of a hovered button).
    pub our_favorite_color: [u8; 4],
    /// The open chest's name (UTF-16 units), empty for an unnamed chest (and for a bank: its name is `lang.bank_name`).
    pub name: &'a [u16],
    /// The chest's tile, for the default name.
    pub tile: TileRef,
    /// The English legacy strings.
    pub lang: &'a ChestLang,
    /// The void vault's pulse bytes (see the struct's doc).
    pub pulse: &'a [u8],
    /// The pickup glows of the open container (plan 70, 8d5e glow draw): the chest arrays with `Main.invAlpha`. `None` draws no glow.
    pub glow: Option<crate::glow::GlowInput<'a>>,
}

/// What the chest panel writes outside the draw (the hooks of vanilla's branches).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChestPanelOut {
    /// The panel drew (the gate passed and the chest is a world chest).
    pub drawn: bool,
    /// `player[myPlayer].mouseInterface = true` (the panel, a slot or a button took the mouse).
    pub mouse_interface: bool,
    /// The button whose click vanilla runs (`LootAll` ... `SortChest`, `RenameChest`, `RenameChestCancel`): the caller routes it.
    /// The buttons 0-4 are native commands (8d2e); 5 and 6 are the client's rename.
    pub clicked_button: Option<usize>,
    /// `SoundEngine.PlaySound(12)` from `UpdateHover` when a button was entered: the count of such sounds.
    pub tick_sounds: u32,
    /// The slot index whose box holds the mouse (`ItemSlot.Handle` is the caller's, the clicks are native since 8d2e).
    pub hovered_slot: Option<usize>,
}

/// `Utils.FloatIntersect` (Utils.cs 998-1005) on boxes `(x, y, w, h)`: the edges count as touching.
fn float_intersect(r1: [f32; 4], r2: [f32; 4]) -> bool {
    !(r1[0] > r2[0] + r2[2] || r1[1] > r2[1] + r2[3] || r1[0] + r1[2] < r2[0] || r1[1] + r1[3] < r2[1])
}

/// The mouse as a zero-size box (`Utils.FloatIntersect(Main.mouseX, Main.mouseY, 0f, 0f, ...)`).
fn mouse_box(m: [i32; 2]) -> [f32; 4] {
    [m[0] as f32, m[1] as f32, 0.0, 0.0]
}

/// The top-left corner of slot `(i, j)` of the chest grid (`DrawSlots` 375-376: `73 + i * 56 * s`, `invBottom + j * 56 * s`, truncated).
pub fn chest_slot_origin(i: i32, j: i32, inv_bottom: i32) -> [i32; 2] {
    let x = (CHEST_LEFT as f32 + (i * 56) as f32 * CHEST_SCALE) as i32;
    let y = (inv_bottom as f32 + (j * 56) as f32 * CHEST_SCALE) as i32;
    [x, y]
}

/// `ChestUI.UpdateHover(ID, hovering)` (ChestUI.cs 53-78): the scale grows by 0.05 (to 1) while hovered and shrinks (to 0.75)
/// otherwise; a new hover plays sound 12 (`out.tick_sounds`).
pub fn chest_update_hover(state: &mut ChestUiState, out: &mut ChestPanelOut, id: usize, hovering: bool) {
    if hovering {
        if !state.button_hovered[id] {
            out.tick_sounds += 1;
        }
        state.button_hovered[id] = true;
        state.button_scale[id] += CHEST_HOVER_STEP;
        if state.button_scale[id] > CHEST_SCALE_MAX {
            state.button_scale[id] = CHEST_SCALE_MAX;
        }
    } else {
        state.button_hovered[id] = false;
        state.button_scale[id] -= CHEST_HOVER_STEP;
        if state.button_scale[id] < CHEST_SCALE_MIN {
            state.button_scale[id] = CHEST_SCALE_MIN;
        }
    }
}

/// The English label of a chest button (`DrawButton`, ChestUI.cs 191-213): `Lang.inter` 29, 30, 31, 82, 122; rename is 47 while
/// editing and 61 otherwise; the cancel is 63.
fn chest_button_label(lang: &ChestLang, id: usize, editing: bool) -> String {
    let idx = match id {
        chest_button::LOOT_ALL => 29,
        chest_button::DEPOSIT_ALL => 30,
        chest_button::QUICK_STACK => 31,
        chest_button::RESTOCK => 82,
        chest_button::SORT => 122,
        chest_button::RENAME => {
            if editing {
                47
            } else {
                61
            }
        }
        _ => 63,
    };
    lang.inter.get(idx).cloned().unwrap_or_default()
}

/// How wide a chest button's text is while the pointer is on it.
pub fn chest_button_width(fonts: &TextFonts, lang: &ChestLang, id: usize) -> f32 {
    measure(fonts, FontId::MouseText, &chest_button_label(lang, id, false).encode_utf16().collect::<Vec<_>>())[0]
}

/// The text of the name line (`DrawName` 102-180 for the text): the rename text while editing, else a bank's name, else the chest's
/// name, else the tile's default name.
fn chest_name_text(state: &ChestUiState, input: &ChestPanelInput) -> Vec<u16> {
    if state.rename.active {
        state.rename.text.clone()
    } else if let Some(k) = bank_index(input.chest) {
        input.lang.bank_name[k as usize].encode_utf16().collect()
    } else if !input.name.is_empty() {
        input.name.to_vec()
    } else {
        default_chest_name(input.tile, input.lang).encode_utf16().collect()
    }
}

/// The name line (`DrawName`, ChestUI.cs 102-180): `chest_name_text`. Its colour is `Color.White * (1 - (255 - mouseTextColor) / 255
/// * 0.5)` with alpha 255. While editing, the caret is drawn after the text (the IME composition is a named gap).
fn draw_chest_name(batch: &mut UiBatch, fonts: &TextFonts, input_text: &TextInput, state: &mut ChestUiState, input: &ChestPanelInput) -> Result<(), UiError> {
    let text: Vec<u16> = chest_name_text(state, input);
    let factor = 1.0 - (255.0 - input.mouse_text_color as f32) / 255.0 * 0.5;
    let mut color = color_mul([255, 255, 255, 255], factor);
    color[3] = 255;
    let pos = [CHEST_NAME_X, input.inv_bottom as f32];
    let _ = draw_with_shadow(batch, fonts, FontId::MouseText, &text, pos, color, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 1.5, input_text)?;
    if state.rename.active {
        let w = measure(fonts, FontId::MouseText, &text)[0];
        state.rename.step_caret();
        if state.rename.blinker_state == 1 {
            let caret = [CHEST_NAME_X + w, input.inv_bottom as f32];
            let _ = draw_with_shadow(batch, fonts, FontId::MouseText, &[b'|' as u16], caret, color, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 1.5, input_text)?;
        }
    }
    Ok(())
}

/// One button (`DrawButton`, ChestUI.cs 182-305): drawn at `(506 + half width, invBottom + 40 + 26 * id)`, scaled by its
/// `ButtonScale`, coloured with the favourite colour while hovered. The hit box is the text box (widened by 10 on the left and
/// 16 wide when the button is already hovered). The click (`mouseLeft && mouseLeftRelease`) is reported, not run.
fn draw_chest_button(batch: &mut UiBatch, fonts: &TextFonts, input_text: &TextInput, state: &mut ChestUiState, input: &ChestPanelInput, out: &mut ChestPanelOut, id: usize) -> Result<(), UiError> {
    let editing = state.rename.active;
    // ChestUI.cs 182-185: the rename button (5) is hidden for a bank (`chest < -1`), the cancel (6) unless editing.
    let rename_hidden = id == chest_button::RENAME && bank_index(input.chest).is_some();
    if rename_hidden || (id == chest_button::RENAME_CANCEL && !editing) {
        chest_update_hover(state, out, id, false);
        return Ok(());
    }
    let label: Vec<u16> = chest_button_label(input.lang, id, editing).encode_utf16().collect();
    let y = input.inv_bottom + 40 + (id as i32) * 26;
    let v = measure(fonts, FontId::MouseText, &label);
    let num = state.button_scale[id];
    // `Color.White * 0.97 * factor` with alpha 255 (the first assignment of vanilla's colour is overwritten).
    let factor = 1.0 - (255.0 - input.mouse_text_color as f32) / 255.0 * 0.5;
    let mut base = color_mul(color_mul([255, 255, 255, 255], 0.97), factor);
    base[3] = 255;
    let num2 = (v[0] * num / 2.0) as i32;
    let x = CHEST_BUTTON_X + num2;
    let mut flag = float_intersect(mouse_box(input.mouse), [(x - num2) as f32, (y - 12) as f32, v[0] * num, 24.0]);
    if state.button_hovered[id] {
        flag = float_intersect(mouse_box(input.mouse), [(x - num2 - 10) as f32, (y - 12) as f32, v[0] * num + 16.0, 24.0]);
    }
    let color = if flag { input.our_favorite_color } else { base };
    let _ = draw_with_shadow(batch, fonts, FontId::MouseText, &label, [x as f32, y as f32], color, 0.0, [v[0] / 2.0, v[1] / 2.0], [num, num], -1.0, 1.5, input_text)?;
    if !flag {
        chest_update_hover(state, out, id, false);
        return Ok(());
    }
    chest_update_hover(state, out, id, true);
    if input.ignore_mouse_interface {
        return Ok(());
    }
    out.mouse_interface = true;
    if input.mouse_left && input.mouse_left_release {
        out.clicked_button = Some(id);
    }
    Ok(())
}

/// The slot grid of the open container (`DrawSlots`, ChestUI.cs 324-356: context 3 for a world chest, 4 or 32 for a bank): `items` are
/// the container's 40 rows (the caller builds them from the snapshot's container section, `item_inputs::bank_rows`). The scroll row is clamped as vanilla does (`num3`, always 0 for 40 items), and
/// the slots are drawn through `draw_inventory_slot` with the coin state of contexts 3-4 (`ChestEntries`). Each slot under the
/// mouse (not ignored) is reported as `hovered_slot`. The grid's own box takes the mouse too.
fn draw_chest_slots(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input_text: &TextInput, f: &crate::slot::SlotFrame, state: &mut ChestUiState, input: &ChestPanelInput, items: &[crate::slot::InvItem], coin: &mut crate::coin::CoinSlotState, out: &mut ChestPanelOut) -> Result<(), crate::slot::SlotDrawError> {
    let ctx = container_slot_context(input.chest).unwrap_or(3);
    let max_items = items.len() as i32;
    let num3 = ((max_items as f64 / CHEST_COLS as f64).ceil() - CHEST_ROWS as f64).max(0.0) as i32;
    state.starting_row = state.starting_row.clamp(0, num3);
    state.last_highest_row = num3;
    let s = CHEST_SCALE;
    let grid_w = (CHEST_COLS as f32 * 56.0 * s) as i32;
    let grid_h = (CHEST_ROWS as f32 * 56.0 * s) as i32;
    let [mx, my] = input.mouse;
    if mx >= CHEST_LEFT && mx < CHEST_LEFT + grid_w && my >= input.inv_bottom && my < input.inv_bottom + grid_h && !input.ignore_mouse_interface {
        out.mouse_interface = true;
    }
    let back = assets.get("Images/Inventory_Back");
    let back_box = [back.size[0] as f32 * s, back.size[1] as f32 * s];
    for i in 0..CHEST_COLS {
        for j in 0..CHEST_ROWS {
            let idx = i + j * CHEST_COLS + state.starting_row * CHEST_COLS;
            if idx as usize >= items.len() {
                continue;
            }
            let [x, y] = chest_slot_origin(i, j, input.inv_bottom);
            if float_intersect(mouse_box(input.mouse), [x as f32, y as f32, back_box[0], back_box[1]]) && !input.ignore_mouse_interface {
                out.mouse_interface = true;
                out.hovered_slot = Some(idx as usize);
            }
            let it = &items[idx as usize];
            let cd = coin.update_draw_state(idx as usize, ctx, coin_item(it));
            // The void vault's pulse (context 32 only, ItemSlot.cs 2346-2350).
            let pulse = if ctx == 32 { input.pulse.get(idx as usize).copied().unwrap_or(0) } else { 0 };
            let d = crate::slot::SlotDraw { link_point_id: -1, item: it.item, color: it.color, context: ctx, slot: idx, position: [x as f32, y as f32], light: [0, 0, 0, 0], scale: s, count: -1, animated: it.animated, pulse, glow: input.glow.map_or(Default::default(), |g| g.slot_glow(idx as usize, true)) };
            crate::slot::draw_inventory_slot(batch, assets, fonts, f, &d, &cd, input_text)?;
        }
    }
    Ok(())
}

/// `ChestUI.Draw` (ChestUI.cs 79-101) for a world chest or a bank: the panel's gate is `chest != -1 && !hidden_by_ui`. Open, it takes
/// the mouse on its box (73, invBottom, 560 x 224 at the chest scale), draws the name, the buttons and the 10 x 4 slots. Closed or
/// hidden, the buttons reset to scale 0.75 and not hovered (vanilla's else branch) and nothing is drawn. The shop (`npcShop`, 8d5c) is
/// not a chest: with `chest == -1` the panel is not drawn here.
pub fn chest_panel(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input_text: &TextInput, f: &crate::slot::SlotFrame, state: &mut ChestUiState, input: &ChestPanelInput, items: &[crate::slot::InvItem], coin: &mut crate::coin::CoinSlotState) -> Result<ChestPanelOut, crate::slot::SlotDrawError> {
    let mut out = ChestPanelOut::default();
    if input.chest == -1 || input.hidden_by_ui {
        state.button_scale = [CHEST_SCALE_MIN; chest_button::COUNT];
        state.button_hovered = [false; chest_button::COUNT];
        return Ok(out);
    }
    out.drawn = true;
    if float_intersect(mouse_box(input.mouse), [CHEST_LEFT as f32, input.inv_bottom as f32, 560.0 * CHEST_SCALE, 224.0 * CHEST_SCALE]) {
        out.mouse_interface = true;
    }
    draw_chest_name(batch, fonts, input_text, state, input)?;
    for id in 0..chest_button::COUNT {
        draw_chest_button(batch, fonts, input_text, state, input, &mut out, id)?;
    }
    draw_chest_slots(batch, assets, fonts, input_text, f, state, input, items, coin, &mut out)?;
    Ok(out)
}

// ---- plan 70, 8d5c-1: the NPC shop draw (layer 27; Main.cs 42674-42700, ItemSlot.cs 3677-3765; decisions 65 and 66) ----

/// `Main.inventoryScale` of the shop grid (Main.cs 42683, `0.755f`).
pub const SHOP_SCALE: f32 = 0.755;
/// The grid: 10 columns and 4 rows, slot `i + 10 j` of `shop[npcShop].item` (Main.cs 42692-42699).
pub const SHOP_COLS: i32 = 10;
pub const SHOP_ROWS: i32 = 4;
pub const SHOP_SLOTS: usize = 40;
/// The grid's left edge (Main.cs 42692, `73f`), and the x of the heading and the savings (Main.cs 42676-42681, `504f`).
const SHOP_LEFT: i32 = 73;
pub const SHOP_TEXT_X: i32 = 504;
/// The slot context of the shop grid (`ItemSlot.Draw` and `ItemSlot.Handle`, Main.cs 42697-42699).
pub const SHOP_CONTEXT: i32 = 15;

/// The grid slot's top-left corner (Main.cs 42692-42699): `x = (int)(73 + i * 56 * 0.755)`, `y = (int)(invBottom + j * 56 * 0.755)`.
/// The same values as the chest grid's (`chest_slot_origin`).
pub fn shop_slot_origin(i: i32, j: i32, inv_bottom: i32) -> [i32; 2] {
    [(SHOP_LEFT as f32 + (i * 56) as f32 * SHOP_SCALE) as i32, (inv_bottom as f32 + (j * 56) as f32 * SHOP_SCALE) as i32]
}

/// The shop panel's inputs that are not the client's draw state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopPanelInput {
    /// `Main.mouseX`, `Main.mouseY` (screen pixels).
    pub mouse: [i32; 2],
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `Main.mouseLeft` and `Main.mouseLeftRelease` (the left click `LeftClick` reads), and `Main.mouseRight`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub mouse_right: bool,
    /// `Main.stackSplit`: the buy click runs only at `<= 1` (`HandleShopSlot`). Client-kept since decision 36, not new state.
    pub stack_split: i32,
    /// `player[myPlayer].chest`: the panel needs -1 (the snapshot's shop rows exist only then, decision 65).
    pub chest: i32,
    /// `npcShop` (the snapshot's `npc_shop`, decision 65): the panel needs > 0.
    pub npc_shop: i32,
    /// `PipsUseGrid`: vanilla's gate also hides the shop (Main.cs 42678).
    pub pips_use_grid: bool,
    /// `Main.instance.invBottom`.
    pub inv_bottom: i32,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: u8,
    /// `ItemSlot._customCurrencyForSavings` (-1 for none). Any other value is the custom currency path (8g9b): `CustomCurrency`.
    pub custom_currency: i32,
    /// The owner's coins in the four banks, in copper (`Utils.CoinsCount` of `bank`, `bank2`, `bank3`, `bank4`: piggy, safe,
    /// defender's forge, void vault). A caller value: the snapshot holds a bank's rows only while it is open (8d5b), so the
    /// source of these four totals is a decision (see the 8d5c-1 status). Vanilla's savings ignore the inventory coins.
    pub bank_coins: [i64; 4],
}

/// The buy button of a shop click: `LeftClick` (result 3) or `RightClick` (context 15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopButton {
    Left,
    Right,
}

/// A buy click on a grid slot. Reported only: the buy command (kind 10, decision 66) is 8d5c-2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopClick {
    pub slot: usize,
    pub button: ShopButton,
}

/// What the shop panel writes outside the draw (the hooks of vanilla's branches).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShopPanelOut {
    /// The panel drew (the gate passed).
    pub drawn: bool,
    /// `player[myPlayer].mouseInterface = true` (the grid's box or a slot took the mouse).
    pub mouse_interface: bool,
    /// The slot whose box holds the mouse (`ItemSlot.Handle` context 15 runs on it).
    pub hovered_slot: Option<usize>,
    /// The buy click candidate: a hovered non-air slot with the button pressed and `stack_split <= 1`. The carried item's check
    /// (`HandleShopSlot`: `CanStack` with the mouse item and the full-stack test) is not here; 8d5c-2 applies it.
    pub buy: Option<ShopClick>,
}

/// The `Lang.inter` string at `index` (the English legacy text), or the empty string when the table is short.
fn shop_inter(lang: &ChestLang, index: usize) -> &str {
    lang.inter.get(index).map(String::as_str).unwrap_or("")
}

/// `Utils.CoinsCombineStacks` (Utils.cs 1097-1108): the sum, capped at 9999999999 (`overFlowing` is not kept).
pub fn combine_bank_coins(coins: [i64; 4]) -> i64 {
    let mut n: i64 = 0;
    for c in coins {
        n += c;
        if n >= 9_999_999_999 {
            return 9_999_999_999;
        }
    }
    n
}

/// `Utils.CenteredRectangle` (Utils.cs 961-964): `(int)` of the corner and the size, as vanilla casts them.
fn centered_rect(center: [f32; 2], size: [f32; 2]) -> [i32; 4] {
    [(center[0] - size[0] / 2.0) as i32, (center[1] - size[1] / 2.0) as i32, size[0] as i32, size[1] as i32]
}

/// `ItemSlot.DrawSavings` (ItemSlot.cs 3728-3765) for the bank coins, at `(x, y)` (the shop passes `504, invBottom`).
/// The four bank icons (drawn when the bank holds coins, `Main.GetItemDrawFrame` sizes times 0.65: items 4076, 3813, 346, 87 for
/// the void vault, the forge, the safe and the piggy bank), then `DrawMoney` with `fromSavings` (the label `label` at y + 40, then
/// the four coin denominations). Nothing at all when the total is 0. Coin counts are capped at 999 for the display and the state
/// (`CoinSlot.UpdateSavings`). `horizontal` is the layout of the chest and bank headers (the caller's; the shop uses vertical).
/// The custom-currency branch of `DrawSavings` (8g9b) is not here: the shop panel returns `CustomCurrency` before this.
#[allow(clippy::too_many_arguments)]
pub fn savings_panel(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, label: &str, x: f32, y: f32, bank_coins: [i64; 4], horizontal: bool, mouse_text_colour: u8, g_fade: u8, disco: [i32; 3], coin: &mut crate::coin::CoinSlotState) -> Result<(), crate::slot::SlotDrawError> {
    let total = combine_bank_coins(bank_coins);
    if total <= 0 {
        return Ok(());
    }
    // ItemSlot.cs 3741-3760: the void vault (bank 3, item 4076), the forge (2, 3813), the safe (1, 346), the piggy bank (0, 87).
    for (bank, item, dx, dy) in [(3usize, 4076, 70.0f32, 45.0f32), (2, 3813, 92.0, 45.0), (1, 346, 80.0, 50.0), (0, 87, 70.0, 60.0)] {
        if bank_coins[bank] > 0 {
            let tex = assets.get(&format!("Images/Item_{item}"));
            let size = [tex.size[0] as f32 * 0.65, tex.size[1] as f32 * 0.65];
            let dst = centered_rect([x + dx, y + dy], size);
            batch.draw_rect(tex.id, tex.size, None, dst, [255, 255, 255, 255])?;
        }
    }
    // DrawMoney (ItemSlot.cs 3677-3715) with fromSavings: the label, then the coins.
    let c = mouse_text_colour;
    draw_border_string_four_way(batch, fonts, FontId::MouseText, &u16s(label), x, y + 40.0, [c, c, c, c], [0, 0, 0, 255], [0.0, 0.0], 1.0)?;
    let split = terraria_rs::item_sorting::coins_split(total); // [copper, silver, gold, platinum]
    let ls = fonts.font(FontId::ItemStack).line_spacing as f32;
    let white = [255u8, 255, 255, 255];
    let black = [0u8, 0, 0, 255];
    if horizontal {
        let label_w = measure(fonts, FontId::MouseText, &u16s(label))[0];
        for i in 0..4usize {
            let count = split[3 - i].min(999);
            let st = coin.update_savings(i, count);
            let vx = x + label_w + (24 * i) as f32 + 45.0;
            let vy = y + 50.0;
            draw_item_coin(batch, assets, 74 - i as i32, st.coin_anim_frame, [vx, vy - st.coin_y_offset], 1.0, 1024.0, white, 0, g_fade, disco, 1.0)?;
            draw_border_string_four_way(batch, fonts, FontId::ItemStack, &u16s(&count.to_string()), vx - 11.0, vy + ls * 0.75, white, black, [0.0, ls], 0.75 * st.stack_text_scale)?;
        }
        return Ok(());
    }
    for j in 0..4usize {
        // The platinum count above 99 moves its text 6 left (ItemSlot.cs 3700, on the raw count).
        let shift = if j == 0 && split[3] > 99 { -6.0f32 } else { 0.0 };
        let count = split[3 - j].min(999);
        let st = coin.update_savings(j, count);
        draw_item_coin(batch, assets, 74 - j as i32, st.coin_anim_frame, [x + 11.0 + (24 * j) as f32, y + 75.0 - st.coin_y_offset], 1.0, 1024.0, white, 0, g_fade, disco, 1.0)?;
        draw_border_string_four_way(batch, fonts, FontId::ItemStack, &u16s(&count.to_string()), x + (24 * j) as f32 + shift, y + 75.0 + ls * 0.75, white, black, [0.0, ls], 0.75 * st.stack_text_scale)?;
    }
    Ok(())
}

/// `Player.GetItemExpectedPrice` (Player.cs 35707-35745), the branch with no custom currency: the buying price of a shop item.
/// `store_value` is `item.GetStoreValue()`, `discount` is `discountAvailable`, and `price_adjustment` is
/// `currentShoppingSettings.PriceAdjustment` (1.0 until the happiness text is ported, decision 66). Math.Round is ties-to-even.
pub fn shop_buy_price(store_value: i32, buy_once: bool, discount: bool, price_adjustment: f32) -> i64 {
    // The formula lives in terraria_rs (shared with the sim's buy validation, plan 70 8d5c-2).
    terraria_rs::item::value::shop_buy_price(store_value, buy_once, discount, price_adjustment)
}

/// `ShopItemSlots`'s draw and hit test (Main.cs 42662-42700), layer 27: drawn when `npcShop > 0` and not with `PipsUseGrid`
/// (Main.cs 42674, 42678; no `player.chest` test, as vanilla, plan 70 8d5c-2), and not with
/// `PipsUseGrid` (vanilla's gate, 42678; the chest test is the brief's, see the status). Order as vanilla: the "Shop" heading (`Lang`
/// index 28) at (504, invBottom), the savings (`savings_panel`; the happiness icon and text are deferred, decision 66), the grid
/// box's mouse test (73 < x < 495, invBottom < y < invBottom + 169), then the 40 slots at `SHOP_SCALE` (context 15, background 6)
/// with their hit test and the buy candidate. A custom currency returns `CustomCurrency` before anything is drawn.
pub fn shop_panel(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input_text: &TextInput, f: &crate::slot::SlotFrame, lang: &ChestLang, input: &ShopPanelInput, items: &[crate::slot::InvItem], coin: &mut crate::coin::CoinSlotState) -> Result<ShopPanelOut, crate::slot::SlotDrawError> {
    use crate::slot::{SlotDraw, SlotDrawError};
    let mut out = ShopPanelOut::default();
    if input.npc_shop <= 0 || input.pips_use_grid {
        return Ok(out);
    }
    if input.custom_currency != -1 {
        return Err(SlotDrawError::CustomCurrency);
    }
    out.drawn = true;
    let inv = input.inv_bottom;
    let c = input.mouse_text_color;
    draw_border_string_four_way(batch, fonts, FontId::MouseText, &u16s(shop_inter(lang, 28)), SHOP_TEXT_X as f32, inv as f32, [c, c, c, c], [0, 0, 0, 255], [0.0, 0.0], 1.0)?;
    savings_panel(batch, assets, fonts, shop_inter(lang, 66), SHOP_TEXT_X as f32, inv as f32, input.bank_coins, false, c, f.g_fade, f.disco, coin)?;

    let [mx, my] = input.mouse;
    // Main.cs 42692-42693: the grid's box, `mouseX > 73 && mouseX < (int)(73 + 560 * 0.755)`, and the same for y with 224.
    if mx > SHOP_LEFT && mx < (SHOP_LEFT as f32 + 560.0 * SHOP_SCALE) as i32 && my > inv && my < (inv as f32 + 224.0 * SHOP_SCALE) as i32 && !input.ignore_mouse_interface {
        out.mouse_interface = true;
    }
    let back = assets.get("Images/Inventory_Back");
    let (back_w, back_h) = (back.size[0] as f32 * SHOP_SCALE, back.size[1] as f32 * SHOP_SCALE);
    let air = crate::slot::InvItem { item: terraria_rs::item_record::ItemRecord::default(), color: [0; 4], animated: false };
    for j in 0..SHOP_ROWS {
        for i in 0..SHOP_COLS {
            let slot = (i + j * SHOP_COLS) as usize;
            let [x, y] = shop_slot_origin(i, j, inv);
            let it = items.get(slot).copied().unwrap_or(air);
            let inside = mx >= x && (mx as f32) <= x as f32 + back_w && my >= y && (my as f32) <= y as f32 + back_h && !input.ignore_mouse_interface;
            if inside {
                out.mouse_interface = true;
                out.hovered_slot = Some(slot);
                if out.buy.is_none() && it.item.type_ > 0 && input.stack_split <= 1 {
                    if input.mouse_left {
                        out.buy = Some(ShopClick { slot, button: ShopButton::Left });
                    } else if input.mouse_right {
                        out.buy = Some(ShopClick { slot, button: ShopButton::Right });
                    }
                }
            }
            // The shop has no CoinSlot entry: the default coin state (`update_draw_state`, context 15).
            let cd = coin.update_draw_state(slot, SHOP_CONTEXT, coin_item(&it));
            let d = SlotDraw { link_point_id: -1, item: it.item, color: it.color, context: SHOP_CONTEXT, slot: slot as i32, position: [x as f32, y as f32], light: [0, 0, 0, 0], scale: SHOP_SCALE, count: -1, animated: it.animated, pulse: 0, glow: Default::default() };
            crate::slot::draw_inventory_slot(batch, assets, fonts, f, &d, &cd, input_text)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod shop_panel_tests {
    use super::chest_panel_tests::{batch, empty_fonts, frame, texture_dsts};
    use super::*;
    use crate::slot::InvItem;
    use terraria_rs::item_record::ItemRecord;
    use trs_render::ui::{Dst, UiCall};

    fn shop_assets() -> Assets {
        let mut a = Assets::new();
        a.add("Images/Inventory_Back", 52, 52);
        a.add("Images/Inventory_Back6", 52, 52);
        for item in [87, 346, 3813, 4076] {
            a.add(&format!("Images/Item_{item}"), 32, 32);
        }
        crate::coin::add_coin_textures(&mut a);
        a
    }

    fn lang() -> ChestLang {
        let mut inter = vec![String::new(); 129];
        inter[28] = "Shop".into();
        inter[66] = "Savings".into();
        ChestLang { inter, ..ChestLang::default() }
    }

    fn input(chest: i32, npc_shop: i32) -> ShopPanelInput {
        ShopPanelInput {
            mouse: [0, 0],
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
            mouse_right: false,
            stack_split: 0,
            chest,
            npc_shop,
            pips_use_grid: false,
            inv_bottom: 100,
            mouse_text_color: 255,
            custom_currency: -1,
            bank_coins: [0; 4],
        }
    }

    fn air() -> Vec<InvItem> {
        vec![InvItem { item: ItemRecord::default(), color: [0; 4], animated: false }; SHOP_SLOTS]
    }

    fn coin_stack(t: i32, stack: i32) -> InvItem {
        let mut it = ItemRecord::default();
        it.type_ = t;
        it.stack = stack;
        it.glow_mask = -1; // "no glow mask"
        InvItem { item: it, color: [0; 4], animated: false }
    }

    /// Runs `shop_panel` with a fresh batch and returns the output, the batch and the coin state.
    fn run(inp: &ShopPanelInput, items: &[InvItem], coin: &mut crate::coin::CoinSlotState) -> (Result<ShopPanelOut, crate::slot::SlotDrawError>, UiBatch, Assets) {
        let mut a = shop_assets();
        let fonts = empty_fonts(&mut a);
        let mut b = batch();
        let r = shop_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &lang(), inp, items, coin);
        (r, b, a)
    }

    #[test]
    fn shop_origins_are_the_chest_grid_origins() {
        assert_eq!(shop_slot_origin(0, 0, 100), [73, 100]);
        assert_eq!(shop_slot_origin(9, 3, 100), [453, 226]);
        for j in 0..SHOP_ROWS {
            for i in 0..SHOP_COLS {
                assert_eq!(shop_slot_origin(i, j, 100), chest_slot_origin(i, j, 100), "slot {i},{j}");
            }
        }
        assert_eq!((SHOP_COLS * SHOP_ROWS) as usize, SHOP_SLOTS);
    }

    #[test]
    fn the_gate_is_a_closed_chest_with_a_shop_and_no_grid() {
        let mut coin = crate::coin::CoinSlotState::default();
        let (r, b, _a) = run(&input(-1, 2), &air(), &mut coin);
        assert!(r.unwrap().drawn);
        assert!(b.calls().iter().any(|c| matches!(c, UiCall::Texture { .. })));
        // No shop (npcShop 0) or the grid hidden by PipsUseGrid: nothing is drawn.
        for (chest, npc, pips) in [(-1, 0, false), (-1, 2, true), (3, 0, false), (-2, 2, true)] {
            let mut i = input(chest, npc);
            i.pips_use_grid = pips;
            let (r, b, _a) = run(&i, &air(), &mut coin);
            let out = r.unwrap();
            assert!(!out.drawn, "chest {chest} npc {npc} pips {pips}");
            assert!(b.calls().iter().all(|c| !matches!(c, UiCall::Texture { .. })), "nothing is drawn");
        }
    }

    #[test]
    fn the_shop_gate_ignores_the_open_chest_as_vanilla_does() {
        // Main.cs 42674 and 42678 test `npcShop > 0` and `!PipsUseGrid` only: a world chest or a bank open with a shop still draws it.
        let mut coin = crate::coin::CoinSlotState::default();
        for chest in [3, -2] {
            let (r, _b, _a) = run(&input(chest, 2), &air(), &mut coin);
            assert!(r.unwrap().drawn, "chest {chest} with npcShop 2 draws the shop");
        }
    }

    #[test]
    fn forty_slots_draw_background_six_at_the_vanilla_positions() {
        let mut coin = crate::coin::CoinSlotState::default();
        let (r, b, a) = run(&input(-1, 2), &air(), &mut coin);
        r.unwrap();
        let back6 = a.get("Images/Inventory_Back6").id;
        let dsts = texture_dsts(&b, back6);
        assert_eq!(dsts.len(), SHOP_SLOTS);
        let mut expected = Vec::new();
        for j in 0..SHOP_ROWS {
            for i in 0..SHOP_COLS {
                let [x, y] = shop_slot_origin(i, j, 100);
                expected.push(Dst::Pos([x as f32, y as f32]));
            }
        }
        assert_eq!(dsts, expected);
    }

    #[test]
    fn a_custom_currency_is_a_named_hook_and_draws_nothing() {
        let mut coin = crate::coin::CoinSlotState::default();
        let mut i = input(-1, 2);
        i.custom_currency = 3;
        let (r, b, _a) = run(&i, &air(), &mut coin);
        assert_eq!(r.err(), Some(crate::slot::SlotDrawError::CustomCurrency));
        assert!(b.calls().iter().all(|c| !matches!(c, UiCall::Texture { .. })));
    }

    #[test]
    fn a_coin_in_a_shop_slot_draws_with_the_default_state() {
        let mut coin = crate::coin::CoinSlotState::default();
        let mut items = air();
        items[0] = coin_stack(71, 5);
        let (r, _b, _a) = run(&input(-1, 2), &items, &mut coin);
        assert!(r.is_ok(), "the coin hook is lifted for context 15");
        // The default state leaves the coin tables untouched.
        assert_eq!(coin.inventory[0].stack, 0);
        assert_eq!(coin.chest[0].stack, 0);
    }

    #[test]
    fn a_hovered_slot_reports_the_buy_button_only_with_stack_split_at_most_one() {
        let mut a = shop_assets();
        let fonts = empty_fonts(&mut a);
        let mut items = air();
        items[1] = coin_stack(71, 1);
        // Slot 1 is at (73 + 56 * 0.755, 100) = (115, 100); the pointer is inside it.
        let [x, y] = shop_slot_origin(1, 0, 100);
        let mut coin = crate::coin::CoinSlotState::default();
        let mut i = input(-1, 2);
        i.mouse = [x + 2, y + 2];
        i.mouse_right = true;
        let mut b = batch();
        let out = shop_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &lang(), &i, &items, &mut coin).unwrap();
        assert_eq!(out.hovered_slot, Some(1));
        assert_eq!(out.buy, Some(ShopClick { slot: 1, button: ShopButton::Right }));
        i.mouse_right = false;
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = shop_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &lang(), &i, &items, &mut coin).unwrap();
        assert_eq!(out.buy, Some(ShopClick { slot: 1, button: ShopButton::Left }));
        // The repeat timer (stackSplit) above 1 blocks the click; an air slot never buys.
        i.stack_split = 2;
        let out = shop_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &lang(), &i, &items, &mut coin).unwrap();
        assert_eq!(out.buy, None);
        i.stack_split = 0;
        i.mouse = [73 + 2, 100 + 2];
        let out = shop_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &lang(), &i, &items, &mut coin).unwrap();
        assert_eq!(out.hovered_slot, Some(0));
        assert_eq!(out.buy, None);
    }

    #[test]
    fn savings_are_the_four_bank_totals_and_nothing_at_zero() {
        let mut a = shop_assets();
        let fonts = empty_fonts(&mut a);
        let mut coin = crate::coin::CoinSlotState::default();
        let mut b = batch();
        savings_panel(&mut b, &a, &fonts, "Savings", 504.0, 100.0, [0; 4], false, 255, 255, [0; 3], &mut coin).unwrap();
        assert!(b.calls().iter().all(|c| !matches!(c, UiCall::Texture { .. })));
        assert_eq!(coin.savings[0].stack, 0, "no savings state when nothing is owned");
        assert_eq!(combine_bank_coins([9_000_000_000, 9_000_000_000, 0, 0]), 9_999_999_999);
        assert_eq!(combine_bank_coins([1, 2, 3, 4]), 10);
    }

    #[test]
    fn savings_coins_in_the_vertical_layout_and_the_void_icon() {
        let mut a = shop_assets();
        let fonts = empty_fonts(&mut a);
        let mut coin = crate::coin::CoinSlotState::default();
        let mut b = batch();
        // 150 copper in the void vault: the split is copper 50, silver 1; the platinum and gold rows are drawn too (count 0).
        savings_panel(&mut b, &a, &fonts, "Savings", 504.0, 100.0, [0, 0, 0, 150], false, 255, 255, [0; 3], &mut coin).unwrap();
        // The void vault icon (4076, 32 x 32 at 0.65): centred on (504 + 70, 100 + 45).
        let void = a.get("Images/Item_4076").id;
        let rects: Vec<Dst> = texture_dsts(&b, void);
        assert_eq!(rects, vec![Dst::Rect([563, 134, 20, 20])]);
        // Coin rows: platinum, gold, silver, copper at x 515, 539, 563, 587 and y 175, as DrawMoney (no count check).
        let mut xs = Vec::new();
        for id in ["Images/Coin_3", "Images/Coin_2", "Images/Coin_1", "Images/Coin_0"] {
            let t = a.get(id).id;
            for d in texture_dsts(&b, t) {
                if let Dst::Pos(p) = d {
                    xs.push((id, p));
                }
            }
        }
        assert_eq!(xs.len(), 4);
        assert_eq!(xs[0].1, [515.0, 175.0]); // platinum
        assert_eq!(xs[3].1, [587.0, 175.0]); // copper
        // The state index is the loop index j (ItemSlot.cs 3710), with type 71 + j: copper is j 3 here, silver j 2.
        assert_eq!(coin.savings[3].stack, 50);
        assert_eq!(coin.savings[3].item_type, 74);
        assert_eq!(coin.savings[2].stack, 1);
        assert_eq!(coin.savings[0].stack, 0);
    }

    #[test]
    fn savings_coins_in_the_horizontal_layout_start_at_the_label_width() {
        let mut a = shop_assets();
        let fonts = empty_fonts(&mut a);
        let mut coin = crate::coin::CoinSlotState::default();
        let mut b = batch();
        savings_panel(&mut b, &a, &fonts, "Savings", 504.0, 100.0, [0, 0, 0, 150], true, 255, 255, [0; 3], &mut coin).unwrap();
        let label_w = measure(&fonts, FontId::MouseText, &u16s("Savings"))[0];
        let coin_3 = texture_dsts(&b, a.get("Images/Coin_3").id);
        // Platinum first, then gold, silver and copper, 24 apart from the label's end plus 45.
        assert_eq!(coin_3, vec![Dst::Pos([504.0 + label_w + 45.0, 150.0])]);
        let coin_0 = texture_dsts(&b, a.get("Images/Coin_0").id);
        assert_eq!(coin_0, vec![Dst::Pos([504.0 + label_w + 45.0 + 72.0, 150.0])]);
    }

    #[test]
    fn a_platinum_count_over_99_shifts_its_text_and_counts_cap_at_999() {
        let mut a = shop_assets();
        let fonts = empty_fonts(&mut a);
        let mut coin = crate::coin::CoinSlotState::default();
        let mut b = batch();
        // 1,000,000,000 copper = 1000 platinum: the display count is 999 and the state holds 999.
        savings_panel(&mut b, &a, &fonts, "Savings", 504.0, 100.0, [1_000_000_000, 0, 0, 0], false, 255, 255, [0; 3], &mut coin).unwrap();
        // The platinum row is loop index j 0 (coinsArray[3]), so its state is savings[0], capped at 999.
        assert_eq!(coin.savings[0].stack, 999);
    }

    #[test]
    fn shop_buy_price_follows_get_item_expected_price() {
        // Not buy-once, no discount, adjustment 1: the store value.
        assert_eq!(shop_buy_price(100, false, false, 1.0), 100);
        // Discount applies to a repeat item (`!buyOnce`): 0.8, truncated.
        assert_eq!(shop_buy_price(100, false, true, 1.0), 80);
        // A buy-once item is divided by 5 after the adjustment, and never below 1 for a non-zero store value.
        assert_eq!(shop_buy_price(500, true, true, 1.0), 100);
        assert_eq!(shop_buy_price(2, true, false, 1.0), 1);
        assert_eq!(shop_buy_price(0, true, false, 1.0), 0);
        // The adjustment: 100 * 1.1f = 110.0000024 -> 110 (Math.Round ties-to-even on the float product).
        assert_eq!(shop_buy_price(100, false, false, 1.1), 110);
        assert_eq!(shop_buy_price(5, false, false, 0.5), 2); // 2.5 -> 2 (ties to even)
    }
}

#[cfg(test)]
pub(crate) mod chest_panel_tests {
    use super::*;
    use crate::slot::{InvItem, SlotFrame};
    use std::rc::Rc;
    use terraria_rs::item_record::ItemRecord;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, TextureId};

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add("Images/Inventory_Back", 52, 52);
        a.add("Images/Inventory_Back5", 52, 52);
        a.add("Images/Inventory_Back2", 52, 52);
        a.add("Images/Inventory_Back19", 52, 52);
        a.add("Images/Inventory_Back21", 52, 52);
        a.add("Images/Coin_0", 12, 112);
        a
    }

    /// Five empty fonts (no glyphs, no pages): the paths tested here draw no text (air slots, closed and bank gates).
    pub(crate) fn empty_fonts(a: &mut Assets) -> Rc<TextFonts> {
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        // One zero-size default glyph (' '), so a label measures and draws as an empty string (`glyph` falls back to it).
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = std::collections::HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                crate::textdraw::FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    pub(super) fn batch() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        b
    }

    pub(super) fn frame() -> SlotFrame {
        SlotFrame {
            selected_item: 0,
            hotbar: 0,
            has_override: false,
            inventory_back: [255, 255, 255, 255],
            mouse_text_colour: 255,
            ess_scale: 1.0,
            g_fade: 255,
            disco: [0, 0, 0],
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 0,
            mana_potion_delay: 0,
            item_ticks: 0,
        }
    }

    fn lang() -> ChestLang {
        let mut inter = vec![String::new(); 129];
        inter[29] = "Loot All".into();
        inter[47] = "Confirm".into();
        inter[61] = "Rename".into();
        inter[63] = "Cancel".into();
        ChestLang {
            inter,
            chest_type: vec!["Wooden".into(), "Gold".into()],
            chest_type2: vec!["Locked".into(), "Ice".into()],
            dresser_type: vec!["Dresser A".into(), "Dresser B".into()],
            item_3988: "Ice Chest".into(),
            bank_name: ["Piggy Bank".into(), "Safe".into(), "Defender's Forge".into(), "Void Vault".into()],
        }
    }

    fn input<'a>(lang: &'a ChestLang, chest: i32) -> ChestPanelInput<'a> {
        ChestPanelInput {
            mouse: [0, 0],
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
            chest,
            hidden_by_ui: false,
            inv_bottom: 100,
            mouse_text_color: 255,
            our_favorite_color: [255, 200, 0, 255],
            name: &[],
            tile: TileRef { tile_type: 21, frame_x: 0 },
            lang,
            pulse: &[],
            glow: None,
        }
    }

    fn air_items() -> Vec<InvItem> {
        vec![InvItem { item: ItemRecord::default(), color: [0; 4], animated: false }; CHEST_SLOTS]
    }

    pub(super) fn texture_dsts(b: &UiBatch, id: TextureId) -> Vec<Dst> {
        b.calls()
            .iter()
            .filter_map(|c| match c {
                UiCall::Texture { texture, dst, .. } if *texture == id => Some(*dst),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn grid_is_ten_by_four_at_vanilla_positions() {
        assert_eq!((CHEST_COLS, CHEST_ROWS, CHEST_SLOTS), (10, 4, 40));
        assert_eq!(chest_slot_origin(0, 0, 100), [73, 100]);
        // 9 * 56 * 0.755 = 380.52 -> 453.52 -> 453; 3 * 56 * 0.755 = 126.84 -> 226.84 -> 226.
        assert_eq!(chest_slot_origin(9, 3, 100), [453, 226]);
    }

    #[test]
    fn forty_slots_draw_in_a_ten_by_four_grid_with_the_context_3_background() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let mut b = batch();
        let mut st = ChestUiState::default();
        let lang = lang();
        let inp = input(&lang, 3);
        let mut coin = crate::coin::CoinSlotState::default();
        let mut out = ChestPanelOut::default();
        draw_chest_slots(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &inp, &air_items(), &mut coin, &mut out).unwrap();
        let back5 = a.get("Images/Inventory_Back5").id;
        let dsts = texture_dsts(&b, back5);
        assert_eq!(dsts.len(), 40);
        assert_eq!(dsts[0], Dst::Pos([73.0, 100.0]));
        assert_eq!(dsts[39], Dst::Pos([453.0, 226.0]));
        assert_eq!((st.starting_row, st.last_highest_row), (0, 0));
        assert_eq!(out.hovered_slot, None);
    }

    #[test]
    fn a_coin_in_a_chest_slot_draws_the_coin_and_touches_only_the_chest_entries() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let mut b = batch();
        let mut st = ChestUiState::default();
        let lang = lang();
        let inp = input(&lang, 3);
        let mut coin = crate::coin::CoinSlotState::default();
        let mut items = air_items();
        items[2].item = ItemRecord { type_: 71, stack: 1, glow_mask: -1, ..ItemRecord::default() };
        let mut out = ChestPanelOut::default();
        draw_chest_slots(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &inp, &items, &mut coin, &mut out).unwrap();
        let coin_tex = a.get("Images/Coin_0").id;
        assert!(texture_dsts(&b, coin_tex).len() == 1, "one coin drawn through the context 3 path");
        assert_eq!(coin.inventory, crate::coin::CoinSlotState::default().inventory, "the inventory coin state is untouched");
    }

    #[test]
    fn hover_steps_the_scale_and_plays_one_sound_per_entry() {
        let mut st = ChestUiState { button_scale: [0.75; chest_button::COUNT], ..Default::default() };
        let mut out = ChestPanelOut::default();
        chest_update_hover(&mut st, &mut out, chest_button::SORT, true);
        assert!(st.button_hovered[chest_button::SORT]);
        assert!((st.button_scale[chest_button::SORT] - 0.8).abs() < 1e-6);
        assert_eq!(out.tick_sounds, 1);
        chest_update_hover(&mut st, &mut out, chest_button::SORT, true);
        assert_eq!(out.tick_sounds, 1, "a button still hovered plays no sound");
        // Leaving shrinks by 0.05 and clamps at 0.75.
        chest_update_hover(&mut st, &mut out, chest_button::SORT, false);
        chest_update_hover(&mut st, &mut out, chest_button::SORT, false);
        assert!(!st.button_hovered[chest_button::SORT]);
        assert_eq!(st.button_scale[chest_button::SORT], 0.75);
        // The scale tops out at 1.
        st.button_scale[0] = 0.98;
        chest_update_hover(&mut st, &mut out, 0, true);
        assert_eq!(st.button_scale[0], 1.0);
    }

    #[test]
    fn hit_box_counts_its_edges() {
        let r = [10.0, 10.0, 5.0, 5.0];
        assert!(float_intersect(mouse_box([10, 10]), r));
        assert!(float_intersect(mouse_box([15, 15]), r));
        assert!(!float_intersect(mouse_box([16, 10]), r));
        assert!(!float_intersect(mouse_box([9, 12]), r));
    }

    #[test]
    fn button_labels_are_the_english_legacy_strings() {
        let l = lang();
        assert_eq!(chest_button_label(&l, chest_button::LOOT_ALL, false), "Loot All");
        assert_eq!(chest_button_label(&l, chest_button::RENAME, true), "Confirm");
        assert_eq!(chest_button_label(&l, chest_button::RENAME, false), "Rename");
        assert_eq!(chest_button_label(&l, chest_button::RENAME_CANCEL, true), "Cancel");
    }

    #[test]
    fn default_name_follows_the_tile_type_and_frame() {
        let l = lang();
        let t = |tile_type, frame_x| default_chest_name(TileRef { tile_type, frame_x }, &l);
        assert_eq!(t(21, 36), "Gold");
        assert_eq!(t(21, 36 * 99), "", "a frame past the array gives the empty text");
        assert_eq!(t(467, 36 * 4), "Ice Chest");
        assert_eq!(t(467, 36), "Ice");
        assert_eq!(t(88, 54), "Dresser B");
        assert_eq!(t(1, 0), "");
    }

    #[test]
    fn rename_caret_flips_every_twenty_steps() {
        let mut r = ChestRenameField { active: true, text: vec![b'A' as u16], ..Default::default() };
        for _ in 0..19 {
            r.step_caret();
        }
        assert_eq!((r.blinker_count, r.blinker_state), (19, 0));
        r.step_caret();
        assert_eq!((r.blinker_count, r.blinker_state), (0, 1));
        assert_eq!(r.text, vec![b'A' as u16], "the text is client-kept and unchanged by the caret");
    }

    #[test]
    fn closed_and_hidden_chests_reset_the_buttons_and_draw_nothing() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let lang = lang();
        for (chest, hidden) in [(-1, false), (3, true)] {
            let mut b = batch();
            let mut st = ChestUiState { button_scale: [1.0; chest_button::COUNT], button_hovered: [true; chest_button::COUNT], ..Default::default() };
            let mut coin = crate::coin::CoinSlotState::default();
            let inp = ChestPanelInput { hidden_by_ui: hidden, ..input(&lang, chest) };
            let out = chest_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &inp, &air_items(), &mut coin).unwrap();
            assert!(!out.drawn && b.calls().is_empty());
            assert_eq!(st.button_scale, [0.75; chest_button::COUNT]);
            assert_eq!(st.button_hovered, [false; chest_button::COUNT]);
        }
    }

    fn bank_name_text(lang: &ChestLang, chest: i32) -> String {
        let st = ChestUiState::default();
        let inp = input(lang, chest);
        String::from_utf16(&chest_name_text(&st, &inp)).unwrap()
    }

    #[test]
    fn bank_names_follow_the_bank_index_and_the_world_chest_keeps_its_own() {
        let l = lang();
        assert_eq!(bank_index(-2), Some(0));
        assert_eq!(bank_index(-5), Some(3));
        assert_eq!((bank_index(-1), bank_index(0), bank_index(-6)), (None, None, None));
        assert_eq!(bank_name_text(&l, -2), "Piggy Bank");
        assert_eq!(bank_name_text(&l, -3), "Safe");
        assert_eq!(bank_name_text(&l, -4), "Defender's Forge");
        assert_eq!(bank_name_text(&l, -5), "Void Vault");
        // A world chest with no name shows the tile's default name (tile 21, frame 36: "Gold").
        let mut world = input(&l, 3);
        world.tile = TileRef { tile_type: 21, frame_x: 36 };
        assert_eq!(String::from_utf16(&chest_name_text(&ChestUiState::default(), &world)).unwrap(), "Gold");
    }

    #[test]
    fn bank_slot_contexts_are_4_for_piggy_safe_forge_and_32_for_the_void_vault() {
        assert_eq!(container_slot_context(3), Some(3));
        assert_eq!([-2, -3, -4].map(container_slot_context), [Some(4), Some(4), Some(4)]);
        assert_eq!(container_slot_context(-5), Some(32));
        assert_eq!(container_slot_context(-1), None);
    }

    #[test]
    fn a_bank_draws_its_forty_slots_with_the_context_background() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let lang = lang();
        let mut b = batch();
        let mut st = ChestUiState::default();
        let mut coin = crate::coin::CoinSlotState::default();
        let out = chest_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &input(&lang, -2), &air_items(), &mut coin).unwrap();
        assert!(out.drawn, "a bank panel is drawn (vanilla's Draw gate is chest != -1)");
        let back2 = a.get("Images/Inventory_Back2").id;
        let dsts = texture_dsts(&b, back2);
        assert_eq!(dsts.len(), 40);
        assert_eq!(dsts[0], Dst::Pos([73.0, 100.0]));
        assert_eq!(dsts[39], Dst::Pos([453.0, 226.0]));
    }

    #[test]
    fn a_bank_hides_the_rename_button_and_a_world_chest_shows_it() {
        // The rename button's box is at (506, invBottom + 40 + 26 * 5) = (506, 270); the mouse there clicks it for a world chest.
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let lang = lang();
        let click_rename = |chest: i32| {
            let mut b = batch();
            let mut st = ChestUiState::default();
            let mut coin = crate::coin::CoinSlotState::default();
            let inp = ChestPanelInput { mouse: [506, 270], mouse_left: true, mouse_left_release: true, ..input(&lang, chest) };
            chest_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &inp, &air_items(), &mut coin).unwrap()
        };
        assert_eq!(click_rename(3).clicked_button, Some(chest_button::RENAME));
        let bank = click_rename(-2);
        assert_eq!((bank.clicked_button, bank.mouse_interface), (None, false), "no rename button for a bank");
        // The buttons 0-4 are shown for a bank: Loot All at y = invBottom + 40 = 140.
        let loot = ChestPanelInput { mouse: [506, 140], mouse_left: true, mouse_left_release: true, ..input(&lang, -3) };
        let mut b = batch();
        let mut st = ChestUiState::default();
        let mut coin = crate::coin::CoinSlotState::default();
        let out = chest_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &loot, &air_items(), &mut coin).unwrap();
        assert_eq!(out.clicked_button, Some(chest_button::LOOT_ALL));
    }

    #[test]
    fn a_coin_in_a_bank_slot_uses_the_chest_entries_and_a_void_coin_the_default_state() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let lang = lang();
        let mut items = air_items();
        items[2].item = ItemRecord { type_: 71, stack: 1, glow_mask: -1, ..ItemRecord::default() };
        for chest in [-2, -5] {
            let mut b = batch();
            let mut st = ChestUiState::default();
            let mut coin = crate::coin::CoinSlotState::default();
            let mut out = ChestPanelOut::default();
            let inp = input(&lang, chest);
            draw_chest_slots(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &inp, &items, &mut coin, &mut out).unwrap();
            let coin_tex = a.get("Images/Coin_0").id;
            assert_eq!(texture_dsts(&b, coin_tex).len(), 1, "one coin drawn in a bank slot (chest {chest})");
            assert_eq!(coin.inventory, crate::coin::CoinSlotState::default().inventory, "the inventory entries are untouched");
        }
        // The void vault's coin goes through the default state: vanilla has no CoinSlot entry for context 32.
        let mut coin = crate::coin::CoinSlotState::default();
        let before = coin.chest.clone();
        let mut b = batch();
        let mut st = ChestUiState::default();
        let mut out = ChestPanelOut::default();
        draw_chest_slots(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &input(&lang, -5), &items, &mut coin, &mut out).unwrap();
        assert_eq!(coin.chest, before, "the void vault does not touch the chest entries");
    }

    #[test]
    fn the_void_vault_pulses_its_slots_and_the_piggy_bank_does_not() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let lang = lang();
        let mut pulse = vec![0u8; CHEST_SLOTS];
        pulse[5] = 7;
        let pulse_tex = a.get("Images/Inventory_Back21").id;
        let mut counts = Vec::new();
        for chest in [-5, -2] {
            let mut b = batch();
            let mut st = ChestUiState::default();
            let mut coin = crate::coin::CoinSlotState::default();
            let mut out = ChestPanelOut::default();
            let inp = ChestPanelInput { pulse: &pulse, ..input(&lang, chest) };
            draw_chest_slots(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &inp, &air_items(), &mut coin, &mut out).unwrap();
            counts.push(texture_dsts(&b, pulse_tex).len());
        }
        assert_eq!(counts, vec![1, 0], "one pulse for the void vault, none for the piggy bank");
    }

    #[test]
    fn a_closed_panel_is_not_drawn_and_resets_the_buttons() {
        // The shop (`npcShop`, 8d5c) is not a chest: with `chest == -1` nothing is drawn here.
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let lang = lang();
        let mut b = batch();
        let mut st = ChestUiState { button_scale: [0.9; chest_button::COUNT], ..Default::default() };
        let mut coin = crate::coin::CoinSlotState::default();
        let out = chest_panel(&mut b, &a, &fonts, &TextInput::default(), &frame(), &mut st, &input(&lang, -1), &air_items(), &mut coin).unwrap();
        assert!(!out.drawn && b.calls().is_empty());
        assert_eq!(st.button_scale, [0.75; chest_button::COUNT]);
    }
}
