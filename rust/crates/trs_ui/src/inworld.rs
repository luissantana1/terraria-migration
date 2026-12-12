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
