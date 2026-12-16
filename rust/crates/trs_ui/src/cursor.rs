//! The cursor (plan 70, 8e1a): vanilla's layer 36 `DrawInterface_36_Cursor` (pristine Main.cs 46189), `DrawCursor` (49089),
//! `DrawThickCursor` (49171) and the pulse `CursorColor` (53581). Ported 1:1 on `trs_render::ui::UiBatch`; the caller begins the
//! batch (vanilla's layer does `End` and then `Begin` with LinearClamp, `SamplerStateForCursor`, Main.cs 966, and the UI matrix).
//!
//! The functions draw into the open batch and return what vanilla writes besides the draw (`CursorOut`). The cursor's
//! textures are `Images/UI/Cursor_0` to `Cursor_17` (vanilla's `TextureAssets.Cursors`, AssetInitializer.cs 799). Their sizes
//! come from the content: 0 and 1 are 14x14 (1 is the smart variant), 2 is 22x24, 3 and 6 to 10 vary (see the table in the
//! 8e1a status), 11 and 12 are 18x18, 13 and 14 are 46x22 (two frames), 15 to 17 are 22x22.
//!
//! Inputs (each a caller value, not stored here): the mouse (`Main.mouseX`/`mouseY` in the UI scale), `cursorOverride` (set by
//! the hover code of the same frame, reset after the group), the smart bit (`SmartCursorIsUsed`), the housing cursor, the border
//! colour (`MouseBorderColor`), the clock (`GlobalTimeWrappedHourly`), the rainbow flag (`hasRainbowCursor`, not in the snapshot:
//! a gap), the game menu and camera flags, the player flags (`dead`, `ghost`, `spectating`, `mouseInterface`) and the gamepad
//! values (`GamepadCursor`). The client-kept pulse is `CursorColor` (decision 22's rule: UI-only, computed once per tick).

use trs_present::npc_draw::hsl_to_rgb;
use trs_render::ui::{Dst, UiBatch, UiError};

use crate::draw::{color_mul, Assets, Tex};

const WHITE: [u8; 4] = [255, 255, 255, 255];

/// The client-kept cursor pulse (`Main.cursorAlpha`, `cursorColorDirection`, `cursorColor`, `cursorScale`). Vanilla's statics
/// start at zero: alpha 0, direction 0, colour black transparent, scale 0. `update` is `Main.CursorColor()`, called once per
/// tick by `DoUpdate_AnimateCursorColors` (Main.cs 18414), the same tick function as the mouse-text pulse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorColor {
    pub alpha: f32,
    pub direction: i32,
    pub color: [u8; 4],
    pub scale: f32,
}

impl Default for CursorColor {
    fn default() -> Self {
        CursorColor { alpha: 0.0, direction: 0, color: [0, 0, 0, 0], scale: 0.0 }
    }
}

impl CursorColor {
    /// `Main.CursorColor()` (Main.cs 53581-53602). `mouse_color` is `Main.mouseColor` (its RGB; its alpha is not read).
    pub fn update(&mut self, mouse_color: [u8; 4]) {
        // `cursorAlpha += (float)cursorColorDirection * 0.015f;`
        self.alpha += self.direction as f32 * 0.015f32;
        if self.alpha >= 1.0 {
            self.alpha = 1.0;
            self.direction = -1;
        }
        // `if ((double)cursorAlpha <= 0.6)`: the comparison is in double precision, as vanilla writes it.
        if (self.alpha as f64) <= 0.6f64 {
            self.alpha = 0.6f32;
            self.direction = 1;
        }
        let num = self.alpha * 0.3f32 + 0.7f32;
        // `(byte)((float)(int)mouseColor.R * cursorAlpha)`: a truncating cast of a value below 256.
        let r = (mouse_color[0] as f32 * self.alpha) as u8;
        let g = (mouse_color[1] as f32 * self.alpha) as u8;
        let b = (mouse_color[2] as f32 * self.alpha) as u8;
        let a = (255f32 * num) as u8;
        self.color = [r, g, b, a];
        // `cursorScale = cursorAlpha * 0.3f + 0.7f + 0.1f;`
        self.scale = self.alpha * 0.3f32 + 0.7f32 + 0.1f32;
    }
}

/// The gamepad values of the cursor (client input, step 9 for the gamepad itself).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamepadCursor {
    /// `PlayerInput.SettingsForUI.ShowGamepadCursor`.
    pub show: bool,
    /// `PlayerInput.InvisibleGamepadInMenus`.
    pub invisible_in_menus: bool,
    /// `Main.GamepadCursorAlpha`.
    pub alpha: f32,
    /// `UILinkPointNavigator.Available && !PlayerInput.InBuildingMode`.
    pub link_points: bool,
    /// `PlayerInput.smartSelectPointer.GetPointerPosition()` after `UpdateCenter(ScreenSize / 2)` (the caller calls UpdateCenter).
    pub pointer: [f32; 2],
}

/// The per-frame inputs of the cursor (vanilla's statics and the local player's fields, as the layer sees them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorEnv {
    /// `Main.mouseX`, `Main.mouseY` (the UI scale).
    pub mouse: [i32; 2],
    /// `Main.cursorOverride` (-1 for none). Written by the hover code of this frame, reset to -1 after the group (Main.cs 45874).
    pub cursor_override: i32,
    /// `PlayerInput.SmartCursorIsUsed` (the sim's smart bit, `PlayerInput::smart_cursor_is_used`).
    pub smart: bool,
    /// `PlayerInput.ControllerHousingCursorActive` with `HousingScreenPosition`: the housing cursor's position.
    pub housing: Option<[f32; 2]>,
    /// `Main.MouseBorderColor`. `ThickMouse` is "not transparent": `[0, 0, 0, 0]` draws no border.
    pub border: [u8; 4],
    /// `Main.GlobalTimeWrappedHourly` (the shared client timer).
    pub time_hourly: f32,
    /// `LocalPlayer.hasRainbowCursor`. Not in the snapshot yet (a gap, the 8e1a status).
    pub rainbow: bool,
    /// `Main.gameMenu`.
    pub game_menu: bool,
    /// `Main.alreadyGrabbingSunOrMoon`.
    pub grabbing_sun_moon: bool,
    /// `Main.IsCameraTrackingObject`.
    pub camera_tracking: bool,
    /// `LocalPlayer.dead`, `ghost`, `spectating` (-1 when not spectating) and `mouseInterface`.
    pub dead: bool,
    pub ghost: bool,
    pub spectating: i32,
    pub mouse_interface: bool,
    pub gamepad: GamepadCursor,
}

/// What vanilla writes besides the draws (the outputs of `DrawCursor`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CursorOut {
    /// `ClearSmartInteract()` and the `TileInteraction*` bounds reset ran (`DrawCursor` 49096-49100: dead, mouse interface or the
    /// camera tracking an object). The owner of those values is not decided (plan 70, 8e1a decisions).
    pub clear_smart_interact: bool,
    /// The cursor sprite was drawn (false for the early returns).
    pub drawn: bool,
}

/// `TextureAssets.Cursors[i]` by its asset path.
fn cursor_tex(assets: &Assets, i: i32) -> Tex {
    assert!((0..18).contains(&i), "cursor index {i} outside TextureAssets.Cursors (18 entries)");
    assets.get(&format!("Images/UI/Cursor_{i}"))
}

/// `Texture2D.Frame(horizontalFrames, verticalFrames, frameX, 0)`: the source rectangle and the frame's size.
fn frame(tex: Tex, hframes: i32, vframes: i32, frame_x: i32) -> ([i32; 4], [f32; 2]) {
    let w = tex.size[0] as i32 / hframes;
    let h = tex.size[1] as i32 / vframes;
    ([frame_x * w, 0, w, h], [w as f32, h as f32])
}

/// `new Color((int)((float)(int)c.R * rgb), ..., (int)((float)(int)c.A * a))`: the dark copy of the cursor colour (layer 36's
/// override shadow, `DrawCursor`'s shadow). Truncating, with the alpha factor 0.5 and the RGB factor 0.2 in vanilla.
fn dark(c: [u8; 4]) -> [u8; 4] {
    [
        (c[0] as i32 as f32 * 0.2f32) as i32 as u8,
        (c[1] as i32 as f32 * 0.2f32) as i32 as u8,
        (c[2] as i32 as f32 * 0.2f32) as i32 as u8,
        (c[3] as i32 as f32 * 0.5f32) as i32 as u8,
    ]
}

/// `Main.DrawThickCursor(smart)` (Main.cs 49171-49243): the 1-pixel border around the cursor, four draws, and the offset the
/// cursor is drawn with (`(2, 2)`), or zero when no border is drawn (`ThickMouse` off or an early return).
pub fn draw_thick_cursor(batch: &mut UiBatch, assets: &Assets, env: &CursorEnv, cc: &CursorColor, smart: bool) -> Result<[f32; 2], UiError> {
    if env.border == [0, 0, 0, 0] {
        return Ok([0.0, 0.0]);
    }
    let gp = env.gamepad;
    // The early returns, in vanilla's order: the sun or moon grab, then the gamepad cases.
    if env.game_menu && env.grabbing_sun_moon {
        return Ok([0.0, 0.0]);
    }
    if gp.show && gp.invisible_in_menus {
        return Ok([0.0, 0.0]);
    }
    if gp.show && env.dead && !env.ghost && !env.game_menu {
        return Ok([0.0, 0.0]);
    }
    if gp.show && env.spectating >= 0 {
        return Ok([0.0, 0.0]);
    }
    let mouse = [env.mouse[0] as f32, env.mouse[1] as f32];
    let mut num = 11 + smart as i32;
    let mut border = env.border;
    for i in 0..4 {
        // `vector` and `origin` are declared inside the loop; the direction is (0,1), (1,0), (0,-1), (-1,0), then `+ (2,2)`.
        let dir = match i {
            0 => [0.0f32, 1.0],
            1 => [1.0, 0.0],
            2 => [0.0, -1.0],
            _ => [-1.0, 0.0],
        };
        let mut vector = [dir[0] + 2.0, dir[1] + 2.0];
        let mut origin = [2.0f32, 2.0];
        let mut src: Option<[i32; 4]> = None;
        let scale = cc.scale * 1.1f32;
        if gp.show {
            if smart && !gp.link_points {
                num = 13;
                vector = [1.0, 1.0];
                let (s, size) = frame(cursor_tex(assets, 13), 2, 1, 0);
                src = Some(s);
                origin = [size[0] / 2.0, size[1] / 2.0];
                // `mouseBorderColor *= GamepadCursorAlpha;` runs in every iteration of the loop, so it compounds four times.
                border = color_mul(border, gp.alpha);
            } else {
                num = 15;
                vector = [1.0, 1.0];
                let t = cursor_tex(assets, 15);
                origin = [t.size[0] as f32 / 2.0, t.size[1] as f32 / 2.0];
            }
        }
        let t = cursor_tex(assets, num);
        batch.draw(t.id, t.size, src, Dst::Pos([mouse[0] + vector[0], mouse[1] + vector[1]]), border, 0.0, origin, [scale, scale], 0, 0.0)?;
    }
    Ok([2.0, 2.0])
}

/// `Main.DrawCursor(bonus, smart)` (Main.cs 49089-49160): the cursor sprite, with the shadow (the normal cursor) or the gamepad
/// branch. `bonus` is the offset `draw_thick_cursor` returned. The particle system over the cursor draws nothing (no particle is
/// ever added in the pristine sources), so it is not drawn here.
pub fn draw_cursor(batch: &mut UiBatch, assets: &Assets, env: &CursorEnv, cc: &CursorColor, bonus: [f32; 2], smart: bool) -> Result<CursorOut, UiError> {
    let mut out = CursorOut::default();
    if env.game_menu && env.grabbing_sun_moon {
        return Ok(out);
    }
    if env.dead || env.mouse_interface || env.camera_tracking {
        out.clear_smart_interact = true;
    }
    let mut color = cc.color;
    if !env.game_menu && env.rainbow {
        // `hslToRgb(GlobalTimeWrappedHourly * 0.25f % 1f, 1f, 0.5f)`.
        let hue = env.time_hourly * 0.25f32 % 1.0f32;
        color = hsl_to_rgb(hue, 1.0, 0.5);
    }
    let gp = env.gamepad;
    let mouse = [env.mouse[0] as f32, env.mouse[1] as f32];
    let scale = cc.scale;
    if gp.show {
        if (env.dead && !env.ghost && !env.game_menu) || env.spectating >= 0 || gp.invisible_in_menus {
            return Ok(out);
        }
        // `t` is the drawn pointer, `t2` the mouse after the swap (a far pointer swaps the two).
        let mut t = mouse;
        let mut t2 = [0.0f32, 0.0];
        let mut flag2 = smart;
        if flag2 {
            t2 = gp.pointer;
            let dx = t2[0] - t[0];
            let dy = t2[1] - t[1];
            if (dx * dx + dy * dy).sqrt() < 1.0 {
                flag2 = false;
            } else {
                std::mem::swap(&mut t, &mut t2);
            }
        }
        let mut num = 1.0f32;
        if flag2 {
            num = 0.3;
            let c = color_mul(WHITE, gp.alpha);
            let tex = cursor_tex(assets, 17);
            let (src, size) = frame(tex, 1, 1, 0);
            let origin = [size[0] / 2.0, size[1] / 2.0];
            let rot = std::f32::consts::PI / 2.0 * env.time_hourly;
            batch.draw(tex.id, tex.size, Some(src), Dst::Pos([t2[0] + bonus[0], t2[1] + bonus[1]]), c, rot, origin, [scale, scale], 0, 0.0)?;
        }
        if smart && !gp.link_points {
            let c = color_mul(color_mul(WHITE, gp.alpha), num);
            let tex = cursor_tex(assets, 13);
            let (src, size) = frame(tex, 2, 1, 0);
            let origin = [size[0] / 2.0, size[1] / 2.0];
            batch.draw(tex.id, tex.size, Some(src), Dst::Pos([t[0] + bonus[0], t[1] + bonus[1]]), c, 0.0, origin, [scale, scale], 0, 0.0)?;
        } else {
            let tex = cursor_tex(assets, 15);
            let origin = [tex.size[0] as f32 / 2.0, tex.size[1] as f32 / 2.0];
            batch.draw(tex.id, tex.size, None, Dst::Pos([mouse[0] + bonus[0], mouse[1] + bonus[1]]), WHITE, 0.0, origin, [scale, scale], 0, 0.0)?;
        }
        out.drawn = true;
        return Ok(out);
    }
    // The normal cursor: the dark shadow at (1, 1) with scale `* 1.1`, then the cursor in the pulse colour.
    let index = smart as i32;
    let tex = cursor_tex(assets, index);
    let shadow = dark(color);
    batch.draw(
        tex.id,
        tex.size,
        None,
        Dst::Pos([mouse[0] + bonus[0] + 1.0, mouse[1] + bonus[1] + 1.0]),
        shadow,
        0.0,
        [0.0, 0.0],
        [scale * 1.1f32, scale * 1.1f32],
        0,
        0.0,
    )?;
    batch.draw(tex.id, tex.size, None, Dst::Pos([mouse[0] + bonus[0], mouse[1] + bonus[1]]), color, 0.0, [0.0, 0.0], [scale, scale], 0, 0.0)?;
    out.drawn = true;
    Ok(out)
}

/// Layer 36, `DrawInterface_36_Cursor` (Main.cs 46189-46255): the housing cursor, the override cursor, the smart cursor or the
/// normal cursor. The batch must be open with LinearClamp and the UI matrix (the caller's begin, as vanilla's layer does).
pub fn cursor_layer(batch: &mut UiBatch, assets: &Assets, env: &CursorEnv, cc: &CursorColor) -> Result<CursorOut, UiError> {
    if let Some(h) = env.housing {
        // The housing cursor: `mouseX`/`mouseY` are the housing position while `DrawCursor` runs (truncated, as `(int)`).
        let mut e2 = *env;
        e2.mouse = [h[0] as i32, h[1] as i32];
        let bonus = draw_thick_cursor(batch, assets, &e2, cc, false)?;
        return draw_cursor(batch, assets, &e2, cc, bonus, false);
    }
    if env.cursor_override != -1 {
        let k = env.cursor_override;
        assert!((0..18).contains(&k), "cursorOverride {k} outside TextureAssets.Cursors (18 entries)");
        let tex = cursor_tex(assets, k);
        let scale = cc.scale;
        let color = dark(cc.color);
        let mut white = cc.color;
        let mut flag = true;
        let flag2 = true;
        let mut num3 = 1.0f32;
        let mut vector = [0.0f32, 0.0];
        if k == 2 {
            flag = false;
            white = WHITE;
            num3 = 0.7;
            vector = [0.1, 0.1];
        }
        if matches!(k, 3 | 6 | 7 | 8 | 9 | 10) {
            flag = false;
            white = WHITE;
        }
        let origin = [vector[0] * tex.size[0] as f32, vector[1] * tex.size[1] as f32];
        let mouse = [env.mouse[0] as f32, env.mouse[1] as f32];
        if flag {
            batch.draw(tex.id, tex.size, None, Dst::Pos([mouse[0] + 1.0, mouse[1] + 1.0]), color, 0.0, origin, [scale * 1.1 * num3, scale * 1.1 * num3], 0, 0.0)?;
        }
        if flag2 {
            batch.draw(tex.id, tex.size, None, Dst::Pos(mouse), white, 0.0, origin, [scale * num3, scale * num3], 0, 0.0)?;
        }
        return Ok(CursorOut { clear_smart_interact: false, drawn: true });
    }
    if env.smart {
        let bonus = draw_thick_cursor(batch, assets, env, cc, true)?;
        return draw_cursor(batch, assets, env, cc, bonus, true);
    }
    let bonus = draw_thick_cursor(batch, assets, env, cc, false)?;
    draw_cursor(batch, assets, env, cc, bonus, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, SpriteSampler};

    /// The content sizes of `Images/UI/Cursor_0` to `Cursor_17` (read from `Content/Images/UI/Cursor_N.xnb`, 8e1a).
    const SIZES: [(u32, u32); 18] = [
        (14, 14), (14, 14), (22, 24), (20, 20), (18, 18), (18, 18), (20, 20), (20, 20), (22, 22), (22, 22), (22, 22), (18, 18),
        (18, 18), (46, 22), (46, 22), (22, 22), (22, 22), (22, 22),
    ];

    fn assets() -> Assets {
        let mut a = Assets::new();
        for (i, (w, h)) in SIZES.iter().enumerate() {
            a.add(&format!("Images/UI/Cursor_{i}"), *w, *h);
        }
        a
    }

    fn env() -> CursorEnv {
        CursorEnv {
            mouse: [300, 200],
            cursor_override: -1,
            smart: false,
            housing: None,
            border: [64, 64, 64, 64],
            time_hourly: 0.0,
            rainbow: false,
            game_menu: false,
            grabbing_sun_moon: false,
            camera_tracking: false,
            dead: false,
            ghost: false,
            spectating: -1,
            mouse_interface: false,
            gamepad: GamepadCursor::default(),
        }
    }

    /// The pulse after one `update` with vanilla's `mouseColor` default (255, 50, 95).
    fn pulse() -> CursorColor {
        let mut cc = CursorColor::default();
        cc.update([255, 50, 95, 255]);
        cc
    }

    /// One draw of the batch: the texture's asset name, the destination position, the colour, the source, the origin and the scale.
    #[derive(Debug, Clone, PartialEq)]
    struct Draw {
        name: String,
        pos: [f32; 2],
        color: [u8; 4],
        src: Option<[i32; 4]>,
        origin: [f32; 2],
        scale: [f32; 2],
        rot: f32,
    }

    fn draws(batch: &UiBatch, assets: &Assets) -> Vec<Draw> {
        batch
            .calls()
            .iter()
            .filter_map(|c| match c {
                UiCall::Texture { texture, src, dst, color, rot, origin, scale, .. } => {
                    let pos = match dst {
                        Dst::Pos(p) => *p,
                        Dst::Rect(r) => [r[0] as f32, r[1] as f32],
                    };
                    Some(Draw { name: assets.name(*texture).to_string(), pos, color: *color, src: *src, origin: *origin, scale: *scale, rot: *rot })
                }
                _ => None,
            })
            .collect()
    }

    fn run(f: impl FnOnce(&mut UiBatch) -> Result<CursorOut, UiError>) -> (Vec<Draw>, CursorOut, Assets) {
        let a = assets();
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let out = f(&mut batch).unwrap();
        batch.end().unwrap();
        let d = draws(&batch, &a);
        (d, out, a)
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn pulse_first_update_is_the_low_end() {
        // alpha 0 -> 0.6 (the clamp, direction 1); num = 0.88; colour (255,50,95) * 0.6 truncated, alpha 255 * 0.88; scale 0.98.
        let cc = pulse();
        assert_eq!(cc.direction, 1);
        assert!(near(cc.alpha, 0.6));
        assert_eq!(cc.color, [153, 30, 57, 224]);
        assert!(near(cc.scale, 0.98));
    }

    #[test]
    fn pulse_climbs_to_one_and_falls_back() {
        // 0.6 + 27 * 0.015 >= 1: the 27th step reaches the top and turns the direction. From 1, 27 steps reach <= 0.6.
        let mut cc = pulse();
        for _ in 0..25 {
            cc.update([255, 50, 95, 255]);
        }
        assert_eq!(cc.direction, 1, "still climbing before the top");
        cc.update([255, 50, 95, 255]);
        cc.update([255, 50, 95, 255]);
        assert_eq!((cc.alpha, cc.direction), (1.0, -1));
        for _ in 0..27 {
            cc.update([255, 50, 95, 255]);
        }
        assert_eq!((cc.alpha, cc.direction), (0.6, 1));
    }

    #[test]
    fn border_is_four_draws_at_the_offsets_of_the_cursor() {
        let cc = pulse();
        let (d, _, _) = run(|b| {
            let mut out = CursorOut::default();
            let bonus = draw_thick_cursor(b, &assets(), &env(), &cc, false)?;
            assert_eq!(bonus, [2.0, 2.0]);
            out.drawn = true;
            Ok(out)
        });
        let pos: Vec<[f32; 2]> = d.iter().map(|x| x.pos).collect();
        assert_eq!(pos, vec![[302.0, 203.0], [303.0, 202.0], [302.0, 201.0], [301.0, 202.0]]);
        for x in &d {
            assert_eq!(x.name, "Images/UI/Cursor_11");
            assert_eq!(x.color, [64, 64, 64, 64]);
            assert_eq!(x.origin, [2.0, 2.0]);
            assert!(near(x.scale[0], 0.98 * 1.1));
        }
    }

    #[test]
    fn normal_cursor_is_a_shadow_then_the_pulse_colour() {
        let cc = pulse();
        let (d, out, _) = run(|b| {
            let a = assets();
            let bonus = draw_thick_cursor(b, &a, &env(), &cc, false)?;
            draw_cursor(b, &a, &env(), &cc, bonus, false)
        });
        assert!(out.drawn && !out.clear_smart_interact);
        // Four border draws, then the shadow at (303, 203) with the dark colour and scale * 1.1, then the cursor at (302, 202).
        let shadow = &d[4];
        assert_eq!(shadow.name, "Images/UI/Cursor_0");
        assert_eq!(shadow.pos, [303.0, 203.0]);
        assert_eq!(shadow.color, [30, 6, 11, 112]);
        assert!(near(shadow.scale[0], 0.98 * 1.1));
        let main = &d[5];
        assert_eq!(main.name, "Images/UI/Cursor_0");
        assert_eq!(main.pos, [302.0, 202.0]);
        assert_eq!(main.color, [153, 30, 57, 224]);
        assert!(near(main.scale[0], 0.98));
        assert_eq!(main.origin, [0.0, 0.0]);
    }

    #[test]
    fn smart_cursor_uses_the_second_texture() {
        let cc = pulse();
        let mut e = env();
        e.smart = true;
        let (d, _, _) = run(|b| cursor_layer(b, &assets(), &e, &cc));
        assert_eq!(d.last().unwrap().name, "Images/UI/Cursor_1");
        assert_eq!(d[d.len() - 2].name, "Images/UI/Cursor_1");
        // The border uses 12 (the smart border, `num = 11 + 1`).
        assert_eq!(d[0].name, "Images/UI/Cursor_12");
    }

    #[test]
    fn override_two_is_one_white_draw_at_0_7_with_the_0_1_origin() {
        let cc = pulse();
        let mut e = env();
        e.cursor_override = 2;
        let (d, out, _) = run(|b| cursor_layer(b, &assets(), &e, &cc));
        assert!(out.drawn);
        assert_eq!(d.len(), 1, "no shadow and no border for override 2");
        let x = &d[0];
        assert_eq!(x.name, "Images/UI/Cursor_2");
        assert_eq!(x.pos, [300.0, 200.0]);
        assert_eq!(x.color, [255, 255, 255, 255]);
        assert_eq!(x.origin, [0.1 * 22.0, 0.1 * 24.0]);
        assert!(near(x.scale[0], 0.98 * 0.7));
    }

    #[test]
    fn override_zero_has_the_shadow_and_the_pulse_colour() {
        let cc = pulse();
        let mut e = env();
        e.cursor_override = 0;
        let (d, _, _) = run(|b| cursor_layer(b, &assets(), &e, &cc));
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].pos, [301.0, 201.0]);
        assert_eq!(d[0].color, [30, 6, 11, 112]);
        assert!(near(d[0].scale[0], 0.98 * 1.1));
        assert_eq!(d[1].pos, [300.0, 200.0]);
        assert_eq!(d[1].color, [153, 30, 57, 224]);
        assert!(near(d[1].scale[0], 0.98));
    }

    #[test]
    fn override_three_is_white_without_shadow() {
        let cc = pulse();
        let mut e = env();
        e.cursor_override = 3;
        let (d, _, _) = run(|b| cursor_layer(b, &assets(), &e, &cc));
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].color, [255, 255, 255, 255]);
        assert!(near(d[0].scale[0], 0.98));
    }

    #[test]
    fn housing_cursor_is_drawn_at_the_truncated_housing_position() {
        let cc = pulse();
        let mut e = env();
        e.housing = Some([10.7, 20.2]);
        let (d, _, _) = run(|b| cursor_layer(b, &assets(), &e, &cc));
        // The border around (10, 20) plus the offset (2, 2): the main cursor is at (12, 22).
        assert_eq!(d[d.len() - 1].pos, [12.0, 22.0]);
        assert_eq!(d[d.len() - 2].pos, [13.0, 23.0]);
    }

    #[test]
    fn dead_player_clears_the_smart_interact_values() {
        let cc = pulse();
        let mut e = env();
        e.dead = true;
        let (_, out, _) = run(|b| cursor_layer(b, &assets(), &e, &cc));
        assert!(out.clear_smart_interact && out.drawn);
    }

    #[test]
    fn rainbow_cursor_takes_the_hue_at_time_zero() {
        // hslToRgb(0, 1, 0.5) = (255, 0, 0); its dark copy (51, 0, 0, 127).
        let cc = pulse();
        let mut e = env();
        e.rainbow = true;
        let (d, _, _) = run(|b| cursor_layer(b, &assets(), &e, &cc));
        assert_eq!(d[d.len() - 1].color, [255, 0, 0, 255]);
        assert_eq!(d[d.len() - 2].color, [51, 0, 0, 127]);
    }

    #[test]
    fn gamepad_border_multiplies_by_the_alpha_on_every_iteration() {
        // The smart gamepad border compounds `*= GamepadCursorAlpha` four times (vanilla's loop): 64, 32, 16, 8, 4 at alpha 0.5.
        let cc = pulse();
        let mut e = env();
        e.smart = true;
        e.gamepad = GamepadCursor { show: true, alpha: 0.5, link_points: false, ..GamepadCursor::default() };
        let (d, _, _) = run(|b| {
            let bonus = draw_thick_cursor(b, &assets(), &e, &cc, true)?;
            assert_eq!(bonus, [2.0, 2.0]);
            Ok(CursorOut::default())
        });
        let colors: Vec<[u8; 4]> = d.iter().map(|x| x.color).collect();
        assert_eq!(colors, vec![[32; 4], [16; 4], [8; 4], [4; 4]]);
        assert!(d.iter().all(|x| x.name == "Images/UI/Cursor_13" && x.src == Some([0, 0, 23, 22]) && x.pos == [301.0, 201.0]));
    }

    #[test]
    fn gamepad_far_pointer_draws_the_pointer_and_the_mouse_cursor() {
        let cc = pulse();
        let mut e = env();
        e.smart = true;
        e.gamepad = GamepadCursor { show: true, alpha: 0.5, link_points: false, pointer: [500.0, 300.0], ..GamepadCursor::default() };
        let (d, out, _) = run(|b| {
            let a = assets();
            let bonus = draw_thick_cursor(b, &a, &e, &cc, true)?;
            draw_cursor(b, &a, &e, &cc, bonus, true)
        });
        assert!(out.drawn);
        // The border draws (4), then: the big spin at the mouse (`t2`, after the swap) with White * alpha, then the arrow at the pointer
        // with White * alpha * 0.3 (38) and the frame of 13.
        let spin = &d[4];
        assert_eq!(spin.name, "Images/UI/Cursor_17");
        assert_eq!(spin.pos, [302.0, 202.0]);
        assert_eq!(spin.color, [127, 127, 127, 127]);
        assert!(near(spin.rot, std::f32::consts::PI / 2.0 * 0.0));
        let arrow = &d[5];
        assert_eq!(arrow.name, "Images/UI/Cursor_13");
        assert_eq!(arrow.pos, [502.0, 302.0]);
        assert_eq!(arrow.color, [38, 38, 38, 38]);
        assert_eq!(arrow.src, Some([0, 0, 23, 22]));
    }

    #[test]
    fn gamepad_pointer_on_the_mouse_draws_only_the_arrow() {
        let cc = pulse();
        let mut e = env();
        e.smart = true;
        e.gamepad = GamepadCursor { show: true, alpha: 0.5, link_points: false, pointer: [300.5, 200.5], ..GamepadCursor::default() };
        let (d, _, _) = run(|b| {
            let a = assets();
            let bonus = draw_thick_cursor(b, &a, &e, &cc, true)?;
            draw_cursor(b, &a, &e, &cc, bonus, true)
        });
        let last = d.last().unwrap();
        assert_eq!(last.name, "Images/UI/Cursor_13");
        assert_eq!(last.pos, [302.0, 202.0]);
        assert_eq!(last.color, [127, 127, 127, 127]);
        assert!(!d.iter().any(|x| x.name == "Images/UI/Cursor_17"));
    }

    #[test]
    fn gamepad_plain_cursor_is_white_without_shadow() {
        let cc = pulse();
        let mut e = env();
        e.gamepad = GamepadCursor { show: true, alpha: 0.5, ..GamepadCursor::default() };
        let (d, out, _) = run(|b| {
            let a = assets();
            let bonus = draw_thick_cursor(b, &a, &e, &cc, false)?;
            draw_cursor(b, &a, &e, &cc, bonus, false)
        });
        assert!(out.drawn);
        let last = d.last().unwrap();
        assert_eq!(last.name, "Images/UI/Cursor_15");
        assert_eq!(last.pos, [302.0, 202.0]);
        assert_eq!(last.color, [255, 255, 255, 255]);
        assert_eq!(last.origin, [11.0, 11.0]);
    }

    #[test]
    fn gamepad_dead_player_draws_nothing() {
        let cc = pulse();
        let mut e = env();
        e.dead = true;
        e.gamepad = GamepadCursor { show: true, ..GamepadCursor::default() };
        let (d, out, _) = run(|b| draw_cursor(b, &assets(), &e, &cc, [2.0, 2.0], false));
        assert!(d.is_empty() && !out.drawn);
    }

    #[test]
    fn no_border_when_the_border_colour_is_transparent() {
        let cc = pulse();
        let mut e = env();
        e.border = [0, 0, 0, 0];
        let (d, _, _) = run(|b| cursor_layer(b, &assets(), &e, &cc));
        assert_eq!(d.len(), 2, "only the shadow and the cursor");
    }
}
