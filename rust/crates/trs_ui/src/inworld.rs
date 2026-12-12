//! The in-world and overlay layers of vanilla's `DrawInterface` (plan 70, 8c1). Each function is one layer's draw, ported 1:1 from
//! pristine `Main.cs` (the method named in its doc line), on `trs_render::ui::UiBatch` (8b1). The layers read vanilla's statics:
//! the values that are not in the snapshot or the client yet are inputs (`Screen`, `PlayerView`, the flags), and each one says
//! where its value comes from in the plan (plan 70, 8c1 status). Nothing here is a new clock or a new local-player value.
//!
//! The mouse is the value the layer sees after `PlayerInput`'s zoom setter (`Main.mouseX`/`mouseY`, the world transform of
//! `SetZoom_World`): the caller passes that value. Textures are named assets (`Assets`), as vanilla's `TextureAssets.Extra[n]`.

use trs_render::ui::{UiBatch, UiError, Dst};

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
