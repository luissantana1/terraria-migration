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
use crate::textdraw::{draw_string, draw_with_shadow, measure, FontId, TextFonts, TextInput};

use crate::draw::{color_mul, Assets, Tex};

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
    let mut pos = [base[0] + p.net_offset[0] - s.position[0], base[1] + p.net_offset[1] + p.gfx_off_y - s.position[1] - 2.0];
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
) -> Result<(), UiError> {
    if w.plate_distance <= 0 {
        return Ok(());
    }
    let num = w.plate_distance * 8;
    let me = &players[w.my];
    let me_center = [me.position[0] + (me.width / 2) as f32, me.position[1] + (me.height / 2) as f32];
    let num2 = w.mouse_text_color as f32 / 255.0;
    if w.net_mode == 0 {
        return Ok(());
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
            return Ok(());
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
    // Immediate, left open (vanilla opens it for the heads: DrawPlayerHead is a named hook, not drawn here).
    batch.begin(Blend::Alpha, SpriteSampler::Linear, matrix)?;
    Ok(())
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
// (`TryRemovingBuff`: a request in `BuffsOut::remove_request`, the sim command is missing), `Main.mouseInterface` (a request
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
            Ok(BarHover::default())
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
/// `player.mouseInterface`; `remove_request` is the slot whose click vanilla would remove (`TryRemovingBuff`), which the sim
/// does not take yet (no command in the player module).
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
fn draw_buff_icon(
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
