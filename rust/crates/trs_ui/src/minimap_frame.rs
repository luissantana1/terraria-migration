//! The minimap frame (plan 70, 8f1c): `GameContent/UI/Minimap/MinimapFrame.cs` (1-218), `MinimapFrameManager.cs` (1-281, the nine
//! frames and the `DrawTo` and `DrawForeground` of the active one) and `MinimapFrameTemplate.cs` (1-329, the template and the asset
//! names). The frame is the border of the minimap: a background behind the minimap (a black box at `position - 6`), the frame
//! texture at `position + frameOffset`, and three buttons (zoom in, zoom out, reset) that write the minimap's scale.
//!
//! Client-kept UI state (not in the snapshot): `MinimapButtonState`, the three `IsHighlighted` flags of the buttons (set by
//! `update` for the button under the mouse, read by the next frame's update for the sound rule, and drawn by `draw_foreground`).
//! The frame's `MinimapPosition` is set by the caller every draw (`DrawTo`), so it is an input, not kept.
//!
//! Caller inputs: the active frame's name (the client setting `MinimapFrame`, `SelectionHolder` fallback to the first frame,
//! "Default", for an unknown name), the position, the mouse (`Main.mouseX`, `Main.mouseY`), the mouse buttons, `IgnoreMouseInterface`,
//! `controlTorch`, `Main.mapMinimapScale` (the zoom value, a client setting) and `Main.mapMinimapAlpha` (the background alpha).
//!
//! Out events (never performed here): the clicks write `Main.mapMinimapScale` (`MinimapOut::map_minimap_scale`, the new value,
//! which the caller stores), `Main.instance.MouseTextNoOverride("", 0, 0)` (`mouse_text_cleared`), `LocalPlayer.mouseInterface =
//! true` (`mouse_interface`), and the sound 12 (`sounds`, on a change of the highlighted button and on a click release).
//!
//! The saved frame choice (`Main.Configuration` key `MinimapFrame`) is the caller's (the preferences, a client setting).

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{color_mul, Assets};
use crate::map_overlay::{cs_int, WHITE};

/// `MinimapFrame.DEFAULT_ZOOM` (1.05), `ZOOM_OUT_MULTIPLIER` (0.975), `ZOOM_IN_MULTIPLIER` (1.025).
pub const DEFAULT_ZOOM: f32 = 1.05;
pub const ZOOM_OUT_MULTIPLIER: f32 = 0.975;
pub const ZOOM_IN_MULTIPLIER: f32 = 1.025;
/// `SoundEngine.PlaySound(12)`: the button hover change and the click release.
pub const SOUND_BUTTON: u16 = 12;
/// The background box: `new Rectangle(x - 6, y - 6, 244, 244)`.
pub const BACKGROUND_OFFSET: i32 = 6;
pub const BACKGROUND_SIZE: i32 = 244;
/// The minimum hit box of a button (`Vector2.Max(Size, (22, 22))`).
pub const MIN_BUTTON_HIT: f32 = 22.0;

/// One frame's template (`MinimapFrameTemplate`): the name, the frame offset, and the reset, zoom in and zoom out positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameTemplate {
    pub name: &'static str,
    pub frame_offset: [f32; 2],
    pub reset: [f32; 2],
    pub zoom_in: [f32; 2],
    pub zoom_out: [f32; 2],
}

/// `MinimapFrameManager.PopulateOptionsAndLoadContent` (lines 250-260): the nine frames, in the order they are added (the first is
/// the fallback). The Default values are `(148 + 2, 234 + 6)` and so on (the `num` and `num2` offsets of the source).
pub const TEMPLATES: [FrameTemplate; 9] = [
    FrameTemplate { name: "Default", frame_offset: [-8.0, -15.0], reset: [150.0, 240.0], zoom_in: [202.0, 240.0], zoom_out: [176.0, 240.0] },
    FrameTemplate { name: "Golden", frame_offset: [-10.0, -10.0], reset: [136.0, 248.0], zoom_in: [96.0, 248.0], zoom_out: [116.0, 248.0] },
    FrameTemplate { name: "Remix", frame_offset: [-10.0, -10.0], reset: [200.0, 234.0], zoom_in: [148.0, 234.0], zoom_out: [174.0, 234.0] },
    FrameTemplate { name: "Sticks", frame_offset: [-10.0, -10.0], reset: [148.0, 234.0], zoom_in: [200.0, 234.0], zoom_out: [174.0, 234.0] },
    FrameTemplate { name: "StoneGold", frame_offset: [-15.0, -15.0], reset: [220.0, 244.0], zoom_in: [244.0, 188.0], zoom_out: [244.0, 216.0] },
    FrameTemplate { name: "TwigLeaf", frame_offset: [-20.0, -20.0], reset: [206.0, 242.0], zoom_in: [162.0, 242.0], zoom_out: [184.0, 242.0] },
    FrameTemplate { name: "Leaf", frame_offset: [-20.0, -20.0], reset: [212.0, 244.0], zoom_in: [168.0, 246.0], zoom_out: [190.0, 246.0] },
    FrameTemplate { name: "Retro", frame_offset: [-10.0, -10.0], reset: [150.0, 236.0], zoom_in: [202.0, 236.0], zoom_out: [176.0, 236.0] },
    FrameTemplate { name: "Valkyrie", frame_offset: [-10.0, -10.0], reset: [154.0, 242.0], zoom_in: [206.0, 240.0], zoom_out: [180.0, 244.0] },
];

/// `SelectionHolder.SetActiveFrame(name)`: the frame of that name, or the first one when there is none (`Options.Values.First()`).
pub fn select_template(name: &str) -> &'static FrameTemplate {
    TEMPLATES.iter().find(|t| t.name == name).unwrap_or(&TEMPLATES[0])
}

/// The three buttons, in the vanilla order of `GetButtonUnderMouse` (zoom in, zoom out, reset).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonId {
    ZoomIn,
    ZoomOut,
    Reset,
}

const BUTTONS: [ButtonId; 3] = [ButtonId::ZoomIn, ButtonId::ZoomOut, ButtonId::Reset];

/// The client-kept highlight flags (`Button.IsHighlighted` of the three buttons).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MinimapButtonState {
    pub zoom_in: bool,
    pub zoom_out: bool,
    pub reset: bool,
}

impl MinimapButtonState {
    fn is_highlighted(&self, b: ButtonId) -> bool {
        match b {
            ButtonId::ZoomIn => self.zoom_in,
            ButtonId::ZoomOut => self.zoom_out,
            ButtonId::Reset => self.reset,
        }
    }

    fn set(&mut self, b: ButtonId, v: bool) {
        match b {
            ButtonId::ZoomIn => self.zoom_in = v,
            ButtonId::ZoomOut => self.zoom_out = v,
            ButtonId::Reset => self.reset = v,
        }
    }

    /// The highlighted button as `Update` reads it: the last of zoom in, zoom out, reset that is set (later assignments win).
    fn highlighted(&self) -> Option<ButtonId> {
        let mut button = None;
        if self.zoom_in {
            button = Some(ButtonId::ZoomIn);
        }
        if self.zoom_out {
            button = Some(ButtonId::ZoomOut);
        }
        if self.reset {
            button = Some(ButtonId::Reset);
        }
        button
    }
}

/// The caller's inputs of one update and draw (`DrawTo`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapIn<'a> {
    /// The active frame's name (the client setting).
    pub active_frame: &'a str,
    /// `MinimapPosition` (the `DrawTo` position).
    pub position: [f32; 2],
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    /// `Main.mouseLeft` and `Main.mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `Main.LocalPlayer.controlTorch`.
    pub control_torch: bool,
    /// `Main.mapMinimapScale` (the zoom the buttons change).
    pub map_minimap_scale: f32,
    /// `Main.mapMinimapAlpha` (the background's alpha).
    pub map_minimap_alpha: f32,
}

/// The out values of one update.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct MinimapOut {
    /// `MouseTextNoOverride("", 0, 0)`: the hover text is cleared.
    pub mouse_text_cleared: bool,
    /// `LocalPlayer.mouseInterface = true`.
    pub mouse_interface: bool,
    /// The new `Main.mapMinimapScale` after a click (the caller stores it).
    pub map_minimap_scale: Option<f32>,
    /// The sounds to play (`SOUND_BUTTON`), in order.
    pub sounds: Vec<u16>,
}

/// The asset names of a frame (`MinimapFrameTemplate.CreateInstance`, lines 315-320).
pub fn frame_asset(name: &str) -> String {
    format!("Images/UI/Minimap/{name}/MinimapFrame")
}

/// The hover texture of a button of a frame: `MinimapButton_Reset`, `_ZoomOut` or `_ZoomIn`.
pub fn button_asset(name: &str, b: ButtonId) -> String {
    let suffix = match b {
        ButtonId::ZoomIn => "ZoomIn",
        ButtonId::ZoomOut => "ZoomOut",
        ButtonId::Reset => "Reset",
    };
    format!("Images/UI/Minimap/{name}/MinimapButton_{suffix}")
}

fn button_pos(t: &FrameTemplate, b: ButtonId) -> [f32; 2] {
    match b {
        ButtonId::ZoomIn => t.zoom_in,
        ButtonId::ZoomOut => t.zoom_out,
        ButtonId::Reset => t.reset,
    }
}

/// `Button.IsTouchingPoint(testPoint, parentPosition)` (MinimapFrame.cs 46-56): the hit box is the hover texture's size, at
/// least 22 by 22, centred on the button.
fn touching(size: [f32; 2], pos: [f32; 2], parent: [f32; 2], test: [f32; 2]) -> bool {
    let centre = [pos[0] + parent[0] + size[0] * 0.5, pos[1] + parent[1] + size[1] * 0.5];
    let half = [size[0].max(MIN_BUTTON_HIT) * 0.5, size[1].max(MIN_BUTTON_HIT) * 0.5];
    let d = [test[0] - centre[0], test[1] - centre[1]];
    if d[0].abs() < half[0] {
        d[1].abs() < half[1]
    } else {
        false
    }
}

/// `GetButtonUnderMouse` (MinimapFrame.cs 194-210): the first button (zoom in, zoom out, reset) the mouse touches.
fn button_under_mouse(assets: &Assets, name: &str, t: &FrameTemplate, frame_pos: [f32; 2], mouse: [i32; 2]) -> Option<ButtonId> {
    let test = [mouse[0] as f32, mouse[1] as f32];
    BUTTONS.into_iter().find(|&b| {
        let tex = assets.get(&button_asset(name, b));
        touching([tex.size[0] as f32, tex.size[1] as f32], button_pos(t, b), frame_pos, test)
    })
}

/// `MinimapFrame.Update` (MinimapFrame.cs 138-177): the highlights are read and cleared, the button under the mouse is highlighted
/// and clicked (its click changes the scale). Returns the out events; `state` is the client-kept highlight flags.
pub fn update(assets: &Assets, input: &MinimapIn, state: &mut MinimapButtonState) -> MinimapOut {
    let t = select_template(input.active_frame);
    let name = t.name;
    let frame_pos = [input.position[0] + t.frame_offset[0], input.position[1] + t.frame_offset[1]];
    let button = state.highlighted();
    *state = MinimapButtonState::default();
    let mut out = MinimapOut::default();
    let Some(under) = button_under_mouse(assets, name, t, frame_pos, input.mouse) else {
        return out;
    };
    if input.ignore_mouse_interface || input.control_torch {
        return out;
    }
    out.mouse_text_cleared = true;
    state.set(under, true);
    out.mouse_interface = true;
    if button != Some(under) {
        out.sounds.push(SOUND_BUTTON);
    }
    if input.mouse_left {
        // Click(): zoom in and zoom out multiply the scale, reset sets the default.
        let scale = match under {
            ButtonId::ZoomIn => input.map_minimap_scale * ZOOM_IN_MULTIPLIER,
            ButtonId::ZoomOut => input.map_minimap_scale * ZOOM_OUT_MULTIPLIER,
            ButtonId::Reset => DEFAULT_ZOOM,
        };
        out.map_minimap_scale = Some(scale);
        if input.mouse_left_release {
            out.sounds.push(SOUND_BUTTON);
        }
    }
    out
}

/// `MinimapFrameManager.DrawTo` (lines 270-275): the position is set, the frame updated, and the background drawn. Returns the
/// update's out events.
pub fn draw_to(batch: &mut UiBatch, assets: &Assets, input: &MinimapIn, state: &mut MinimapButtonState) -> Result<MinimapOut, UiError> {
    let out = update(assets, input, state);
    draw_background(batch, assets, input.position, input.map_minimap_alpha)?;
    Ok(out)
}

/// `MinimapFrame.DrawBackground` (lines 179-183): the black box at `(x - 6, y - 6)`, 244 by 244, at `Color.Black * alpha`.
pub fn draw_background(batch: &mut UiBatch, assets: &Assets, position: [f32; 2], alpha: f32) -> Result<(), UiError> {
    let magic = assets.get("Images/MagicPixel");
    let rect = [cs_int(position[0]) - BACKGROUND_OFFSET, cs_int(position[1]) - BACKGROUND_OFFSET, BACKGROUND_SIZE, BACKGROUND_SIZE];
    batch.draw_rect(magic.id, magic.size, None, rect, color_mul([0, 0, 0, 255], alpha))
}

/// `MinimapFrameManager.DrawForeground` and `MinimapFrame.DrawForeground` (lines 185-192): the frame texture at
/// `position + frameOffset`, then each highlighted button's hover texture at its position (the order zoom in, zoom out, reset).
pub fn draw_foreground(batch: &mut UiBatch, assets: &Assets, active_frame: &str, position: [f32; 2], state: &MinimapButtonState) -> Result<(), UiError> {
    let t = select_template(active_frame);
    let name = t.name;
    let frame_pos = [position[0] + t.frame_offset[0], position[1] + t.frame_offset[1]];
    let frame = assets.get(&frame_asset(name));
    batch.draw_at(frame.id, frame.size, None, frame_pos, WHITE, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    for b in BUTTONS {
        if state.is_highlighted(b) {
            let tex = assets.get(&button_asset(name, b));
            let p = [button_pos(t, b)[0] + frame_pos[0], button_pos(t, b)[1] + frame_pos[1]];
            batch.draw_at(tex.id, tex.size, None, p, WHITE, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::{Blend, SpriteSampler};

    fn assets(name: &str) -> Assets {
        let mut a = Assets::new();
        a.add("Images/MagicPixel", 1, 1);
        a.add(&frame_asset(name), 200, 250);
        a.add(&button_asset(name, ButtonId::ZoomIn), 20, 20);
        a.add(&button_asset(name, ButtonId::ZoomOut), 20, 20);
        a.add(&button_asset(name, ButtonId::Reset), 20, 20);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn input(mouse: [i32; 2], scale: f32) -> MinimapIn<'static> {
        MinimapIn {
            active_frame: "Default",
            position: [100.0, 50.0],
            mouse,
            mouse_left: false,
            mouse_left_release: false,
            ignore_mouse_interface: false,
            control_torch: false,
            map_minimap_scale: scale,
            map_minimap_alpha: 1.0,
        }
    }

    /// The centre of a Default button: the frame at `(100 - 8, 50 - 15)` plus the button position plus 10 (a 20 px texture).
    fn centre(pos: [f32; 2]) -> [i32; 2] {
        let fp = [100.0 - 8.0, 50.0 - 15.0];
        [(fp[0] + pos[0] + 10.0) as i32, (fp[1] + pos[1] + 10.0) as i32]
    }

    #[test]
    fn templates_are_the_nine_frames_and_the_fallback_is_default() {
        assert_eq!(TEMPLATES.len(), 9);
        assert_eq!(select_template("Golden").frame_offset, [-10.0, -10.0]);
        assert_eq!(select_template("Golden").zoom_in, [96.0, 248.0]);
        assert_eq!(select_template("Nope").name, "Default", "an unknown name is the first frame");
        assert_eq!(select_template("Default").reset, [150.0, 240.0]);
    }

    #[test]
    fn background_is_the_black_box_at_minus_six_with_the_alpha() {
        let a = assets("Default");
        let mut b = begun();
        draw_background(&mut b, &a, [100.4, 50.9], 1.0).unwrap();
        let s = &b.sprites()[0];
        assert_eq!(s.dst, [94.0, 44.0, 244.0, 244.0]);
        assert_eq!(s.color, [0.0, 0.0, 0.0, 1.0], "black at alpha 1.0");
        let mut half = begun();
        draw_background(&mut half, &a, [100.0, 50.0], 0.5).unwrap();
        // 255 * 0.5 truncates to 127 (the FNA rule of decision 98): 127 / 255.
        assert!((half.sprites()[0].color[3] - 127.0 / 255.0).abs() < 1e-6);
    }

    #[test]
    fn the_frame_is_drawn_at_its_offset_and_buttons_only_when_highlighted() {
        let a = assets("Default");
        let mut b = begun();
        draw_foreground(&mut b, &a, "Default", [100.0, 50.0], &MinimapButtonState::default()).unwrap();
        assert_eq!(b.sprites().len(), 1, "the frame only");
        assert_eq!(b.sprites()[0].dst[0], 92.0);
        assert_eq!(b.sprites()[0].dst[1], 35.0);
        let mut hl = begun();
        let st = MinimapButtonState { zoom_in: true, zoom_out: false, reset: true };
        draw_foreground(&mut hl, &a, "Default", [100.0, 50.0], &st).unwrap();
        // The frame, then zoom in at (202 + 92, 240 + 35) and reset at (150 + 92, 240 + 35).
        assert_eq!(hl.sprites().len(), 3);
        assert_eq!([hl.sprites()[1].dst[0], hl.sprites()[1].dst[1]], [294.0, 275.0]);
        assert_eq!([hl.sprites()[2].dst[0], hl.sprites()[2].dst[1]], [242.0, 275.0]);
    }

    #[test]
    fn hovering_zoom_in_highlights_and_plays_the_sound_once_then_clicks_multiply() {
        let a = assets("Default");
        let mut st = MinimapButtonState::default();
        let zi = centre(TEMPLATES[0].zoom_in);
        // Hover without a click: highlighted, the text cleared, the mouse interface taken, the sound once.
        let out = update(&a, &input(zi, 1.05), &mut st);
        assert!(st.zoom_in && !st.zoom_out && !st.reset);
        assert!(out.mouse_text_cleared && out.mouse_interface);
        assert_eq!(out.sounds, vec![SOUND_BUTTON]);
        assert_eq!(out.map_minimap_scale, None);
        // A held click next frame: the same button (no sound on the change), the zoom in multiplies the scale.
        let mut held = input(zi, 1.05);
        held.mouse_left = true;
        let out2 = update(&a, &held, &mut st);
        assert_eq!(out2.sounds, Vec::<u16>::new());
        assert_eq!(out2.map_minimap_scale, Some(1.05 * ZOOM_IN_MULTIPLIER));
        // The release adds the sound.
        held.mouse_left_release = true;
        let out3 = update(&a, &held, &mut st);
        assert_eq!(out3.sounds, vec![SOUND_BUTTON]);
    }

    #[test]
    fn zoom_steps_at_three_scales_and_reset_sets_the_default() {
        let a = assets("Default");
        for start in [1.05_f32, 0.5, 2.0] {
            let mut st = MinimapButtonState::default();
            let mut click = input(centre(TEMPLATES[0].zoom_out), start);
            click.mouse_left = true;
            let out = update(&a, &click, &mut st);
            assert_eq!(out.map_minimap_scale, Some(start * ZOOM_OUT_MULTIPLIER));
            let mut reset = input(centre(TEMPLATES[0].reset), start);
            reset.mouse_left = true;
            let out_r = update(&a, &reset, &mut st);
            assert_eq!(out_r.map_minimap_scale, Some(DEFAULT_ZOOM));
        }
    }

    #[test]
    fn ignored_mouse_or_a_torch_clears_the_highlights_and_draws_no_click() {
        let a = assets("Default");
        let mut st = MinimapButtonState { zoom_in: true, zoom_out: false, reset: false };
        let mut ig = input(centre(TEMPLATES[0].zoom_in), 1.0);
        ig.mouse_left = true;
        ig.ignore_mouse_interface = true;
        let out = update(&a, &ig, &mut st);
        assert_eq!(st, MinimapButtonState::default(), "the highlights were read and cleared");
        assert!(!out.mouse_interface && out.map_minimap_scale.is_none() && out.sounds.is_empty());
        let mut torch = input(centre(TEMPLATES[0].zoom_in), 1.0);
        torch.control_torch = true;
        let out_t = update(&a, &torch, &mut st);
        assert!(!out_t.mouse_interface && st == MinimapButtonState::default());
    }

    #[test]
    fn the_hit_box_is_at_least_22_pixels_and_centred() {
        // A 10 by 10 hover texture: the box is 22 by 22 around the centre, so 10 px right of the centre is in, 11 px is out.
        let mut a = Assets::new();
        for b in BUTTONS {
            a.add(&button_asset("Default", b), 10, 10);
        }
        let t = select_template("Default");
        let fp = [92.0, 35.0];
        let c = [(fp[0] + t.zoom_in[0] + 5.0) as i32, (fp[1] + t.zoom_in[1] + 5.0) as i32];
        assert_eq!(button_under_mouse(&a, "Default", t, fp, [c[0] + 10, c[1]]), Some(ButtonId::ZoomIn));
        assert_eq!(button_under_mouse(&a, "Default", t, fp, [c[0] + 11, c[1]]), None);
    }

    #[test]
    fn draw_to_updates_then_draws_the_background() {
        let a = assets("Default");
        let mut st = MinimapButtonState::default();
        let mut b = begun();
        let out = draw_to(&mut b, &a, &input([0, 0], 1.0), &mut st).unwrap();
        assert!(out.sounds.is_empty());
        assert_eq!(b.sprites().len(), 1, "the background only");
        assert_eq!(b.sprites()[0].dst, [94.0, 44.0, 244.0, 244.0]);
    }
}
