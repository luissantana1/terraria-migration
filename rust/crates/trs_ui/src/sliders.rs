//! Sliders of vanilla's `GameContent/UI/Elements` (plan 70, 8b3b slice 2), ported 1:1: `UISliderBase` (its lock state, which is
//! static in vanilla and lives in the tree here, `SliderState`), `UIVerticalSlider`, `UIColoredSlider` and
//! `UIColoredSliderSimple`. The sliders read a value through a getter and write it through a setter: the getter's value is a
//! field the caller keeps current (`value`), and the setter's calls are queued (`SliderState::sets`) for the caller to apply
//! after the frame. The slide and hover sounds are queued in `ElementTree::sounds` (the mixer is 8g). The gamepad action is
//! queued too (`SliderState::gamepad_calls`): there is no gamepad input yet (step 9).

use std::fmt;
use std::rc::Rc;

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{dst_rect, Assets, DrawInput, Tex};
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{new_widget, rect_contains, Widget, SOUND_UI_HOVER};

/// `Main.OurFavoriteColor` (Main.cs 886).
pub const OUR_FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];

/// `UISliderBase`'s statics: the slider locked by a press (`CurrentLockedSlider`) and the one under the mouse
/// (`CurrentAimedSlider`), and this frame's requests: the setter calls (`_slideKeyboardAction`) and the gamepad calls.
#[derive(Clone, Debug, Default)]
pub struct SliderState {
    pub locked: Option<NodeId>,
    pub aimed: Option<NodeId>,
    pub sets: Vec<(NodeId, f32)>,
    pub gamepad_calls: Vec<NodeId>,
}

impl SliderState {
    /// `GetUsageLevel` of `id`: 0 not selected, 1 selected and locked, 2 another slider is locked.
    fn usage_level(&self, id: NodeId) -> i32 {
        if self.locked == Some(id) {
            1
        } else if self.locked.is_some() {
            2
        } else {
            0
        }
    }
}

/// `UISliderBase.EscapeElements()`: clears the locked and the aimed slider.
pub fn escape_elements(tree: &mut ElementTree) {
    tree.sliders.locked = None;
    tree.sliders.aimed = None;
}

/// `Utils.GetLerpValue(from, to, t, clamped)` (Utils.cs 315-342).
pub fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

/// `Utils.CenteredRectangle(Vector2, Vector2)`: the truncated centre minus half the size.
fn centered_rectangle(center: [f32; 2], size: [f32; 2]) -> [i32; 4] {
    [
        (center[0] - size[0] / 2.0) as i32,
        (center[1] - size[1] / 2.0) as i32,
        size[0] as i32,
        size[1] as i32,
    ]
}

/// The colour-bar frame drawn by `Utils.DrawSplicedPanel` with the slider bar's slice depths (5, 4, 4, 4), then the bar's
/// inner rectangle (`rectangle3`): x + 5, y + 4, width - 9, height - 8 (`Rectangle.Left`, `Right`, `Top`, `Bottom` of the
/// slices as vanilla reads them).
fn bar_panel(batch: &mut UiBatch, bar: Tex, rect: [i32; 4]) -> Result<[i32; 4], UiError> {
    let margins = trs_render::ui::Margins { left: 5, right: 4, top: 4, bottom: 4 };
    batch.nine_slice(bar.id, bar.size, rect, margins, [255; 4])?;
    Ok([rect[0] + 5, rect[1] + 4, rect[2] - 9, rect[3] - 8])
}

// ---- UIVerticalSlider (UIVerticalSlider.cs) ----

/// `UIVerticalSlider`: a vertical bar whose fill is the value (0 at the bottom, 1 at the top), set by the mouse while it is
/// pressed over it. The colour bar's frame and the magic pixel are the textures.
#[derive(Clone, Debug)]
pub struct VerticalSlider {
    /// The getter's value (the caller keeps it current, as `_getSliderValue`).
    pub value: f32,
    /// `FillPercent` (set by each draw from `value`).
    pub fill_percent: f32,
    pub filled_color: [u8; 4],
    pub empty_color: [u8; 4],
    pub bar: Tex,
    pub magic: Tex,
    /// `setStatusGamepad != null`: the gamepad action runs while the mouse is over the bar.
    pub has_gamepad_action: bool,
    pub really_mouse_overed: bool,
    pub sounded_usage: bool,
    pub already_hovered: bool,
}

impl VerticalSlider {
    /// `DrawSelf`.
    pub(crate) fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        tree.sliders.aimed = None;
        if !input.left || input.ignore_mouse_interface {
            tree.sliders.locked = None;
        }
        self.fill_percent = self.value;
        let mut set_value = self.fill_percent;
        let flag_bar = self.draw_value_bar_dynamic_width(id, tree, input, batch, &mut set_value)?;
        let flag = flag_bar;
        if tree.sliders.locked == Some(id) || flag {
            tree.sliders.aimed = Some(id);
            if input.trigger_left && !input.using_gamepad && tree.sliders.locked == Some(id) {
                tree.sliders.sets.push((id, set_value));
                if !self.sounded_usage {
                    tree.sounds.push(SOUND_UI_HOVER);
                }
                self.sounded_usage = true;
            } else {
                self.sounded_usage = false;
            }
        }
        if tree.sliders.aimed.is_some() && tree.sliders.locked.is_none() {
            tree.sliders.locked = tree.sliders.aimed;
        }
        if self.really_mouse_overed && self.has_gamepad_action {
            tree.sliders.gamepad_calls.push(id);
        }
        Ok(())
    }

    /// `DrawValueBarDynamicWidth`: the frame and the bar, the fill from the bottom, the handle line, then the hover. The value
    /// the mouse sets is written to `set_value` (0 when the mouse is not over the bar, as vanilla's `out` starts at 0).
    fn draw_value_bar_dynamic_width(&mut self, id: NodeId, tree: &mut ElementTree, input: &DrawInput, batch: &mut UiBatch, set_value: &mut f32) -> Result<bool, UiError> {
        *set_value = 0.0;
        let rect = dst_rect(tree.dimensions(id));
        let r3 = bar_panel(batch, self.bar, rect)?;
        let src = Some([0, 0, 1, 1]);
        batch.draw_rect(self.magic.id, self.magic.size, src, r3, self.empty_color)?;
        let mut dest = r3;
        dest[3] = (dest[3] as f32 * self.fill_percent) as i32;
        dest[1] += r3[3] - dest[3];
        batch.draw_rect(self.magic.id, self.magic.size, src, dest, self.filled_color)?;
        // `new Vector2(destinationRectangle.Center.X + 1, destinationRectangle.Top)`; Center is the integer centre.
        let center = [(dest[0] + dest[2] / 2) as f32 + 1.0, dest[1] as f32];
        let size = [(dest[2] + 16) as f32, 4.0];
        let r4 = centered_rectangle(center, size);
        let d2 = [r4[0] - 2, r4[1] - 2, r4[2] + 4, r4[3] + 4];
        batch.draw_rect(self.magic.id, self.magic.size, src, d2, [0, 0, 0, 255])?;
        batch.draw_rect(self.magic.id, self.magic.size, src, r4, [255; 4])?;
        // `rectangle5.Inflate(4, 0)`, then the mouse test; `_isReallyMouseOvered` takes the test's value.
        let r5 = [r3[0] - 4, r3[1], r3[2] + 8, r3[3]];
        let inside = rect_contains(r5, input.mouse[0] as i32, input.mouse[1] as i32) && !input.ignore_mouse_interface;
        self.really_mouse_overed = inside;
        let mut flag = inside;
        if tree.get(id).ignores_mouse {
            flag = false;
        }
        let usage = tree.sliders.usage_level(id);
        if usage == 2 {
            flag = false;
        }
        if usage == 1 {
            flag = true;
        }
        if flag || usage == 1 {
            if !self.already_hovered {
                tree.sounds.push(SOUND_UI_HOVER);
            }
            self.already_hovered = true;
        } else {
            self.already_hovered = false;
        }
        if flag {
            *set_value = get_lerp_value(r3[1] as f32 + r3[3] as f32, r3[1] as f32, input.mouse[1], true);
            return Ok(true);
        }
        Ok(false)
    }
}

/// `new UIVerticalSlider(getStatus, setStatusKeyboard, setStatusGamepad, color)`. The constructor does not use `color` (vanilla
/// keeps `FilledColor` at `Main.OurFavoriteColor`), so it is not stored.
pub fn new_vertical_slider(tree: &mut ElementTree, assets: &Assets, value: f32, has_gamepad_action: bool) -> NodeId {
    let s = VerticalSlider {
        value,
        fill_percent: 0.0,
        filled_color: OUR_FAVORITE_COLOR,
        empty_color: [0, 0, 0, 255],
        bar: assets.get("Images/ColorBar"),
        magic: assets.get("Images/MagicPixel"),
        has_gamepad_action,
        really_mouse_overed: false,
        sounded_usage: false,
        already_hovered: false,
    };
    new_widget(tree, "UIVerticalSlider", Widget::VerticalSlider(s))
}

// ---- UIColoredSliderSimple (UIColoredSliderSimple.cs) ----

/// `UIColoredSliderSimple`: a horizontal colour bar filled to `FillPercent` (set by the caller). No input.
#[derive(Clone, Debug)]
pub struct ColoredSliderSimple {
    pub fill_percent: f32,
    pub filled_color: [u8; 4],
    pub empty_color: [u8; 4],
    pub bar: Tex,
    pub magic: Tex,
}

impl ColoredSliderSimple {
    /// `DrawSelf`: the frame and the bar, then the fill's width at `FillPercent`.
    pub(crate) fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, batch: &mut UiBatch) -> Result<(), UiError> {
        let rect = dst_rect(tree.dimensions(id));
        let r3 = bar_panel(batch, self.bar, rect)?;
        let src = Some([0, 0, 1, 1]);
        batch.draw_rect(self.magic.id, self.magic.size, src, r3, self.empty_color)?;
        let mut dest = r3;
        dest[2] = (dest[2] as f32 * self.fill_percent) as i32;
        batch.draw_rect(self.magic.id, self.magic.size, src, dest, self.filled_color)
    }
}

/// `new UIColoredSliderSimple()`: the fill and the empty colour from `Main.OurFavoriteColor` and black.
pub fn new_colored_slider_simple(tree: &mut ElementTree, assets: &Assets) -> NodeId {
    let s = ColoredSliderSimple {
        fill_percent: 0.0,
        filled_color: OUR_FAVORITE_COLOR,
        empty_color: [0, 0, 0, 255],
        bar: assets.get("Images/ColorBar"),
        magic: assets.get("Images/MagicPixel"),
    };
    new_widget(tree, "UIColoredSliderSimple", Widget::ColoredSliderSimple(s))
}

// ---- UIColoredSlider (UIColoredSlider.cs) ----

/// `Func<float, Color>`: the colour of each of the 167 blips for its position (the default is black to white).
#[derive(Clone)]
pub struct BlipColor(pub Rc<dyn Fn(f32) -> [u8; 4]>);

impl BlipColor {
    /// `Color.Lerp(Color.Black, Color.White, s)`, the constructor's default when no function is given. XNA's Lerp of black and
    /// white is `(int)(255 * clamp(s))` in each colour channel, alpha 255.
    pub fn black_to_white() -> Self {
        BlipColor(Rc::new(|s: f32| {
            let s = s.clamp(0.0, 1.0);
            let v = (255.0 * s) as i32 as u8;
            [v, v, v, 255]
        }))
    }
}

impl fmt::Debug for BlipColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BlipColor")
    }
}

/// `UIColoredSlider`: a colour bar of 167 blips, a highlight over it while the mouse is in it (or the slider is locked), a
/// slider handle at the value, and a click or drag in the bar that sets the value. `text` is not drawn (`BOTHER_WITH_TEXT`
/// is false in vanilla); the text key is not stored.
#[derive(Clone, Debug)]
pub struct ColoredSlider {
    /// The getter's value (`_getStatusTextAct`, the caller keeps it current).
    pub value: f32,
    pub color: [u8; 4],
    pub blip: BlipColor,
    pub has_gamepad_action: bool,
    pub really_mouse_overed: bool,
    pub already_hovered: bool,
    pub sounded_usage: bool,
    pub bar: Tex,
    pub blip_tex: Tex,
    pub highlight: Tex,
    pub handle: Tex,
}

impl ColoredSlider {
    /// `DrawSelf`.
    pub(crate) fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        tree.sliders.aimed = None;
        if !input.left {
            tree.sliders.locked = None;
        }
        let usage = tree.sliders.usage_level(id);
        // `base.DrawSelf` (nothing), the hover colours and the position lines before the bar (computed by vanilla, not used).
        let dims = tree.dimensions(id);
        let position = [dims.x + dims.width - 10.0, dims.y + 10.0 + 8.0];
        let (obj, was_in_bar) = self.draw_value_bar(id, tree, input, batch, position, usage)?;
        if tree.sliders.locked == Some(id) || was_in_bar {
            tree.sliders.aimed = Some(id);
            if input.trigger_left && !input.using_gamepad && tree.sliders.locked == Some(id) {
                tree.sliders.sets.push((id, obj));
                if !self.sounded_usage {
                    tree.sounds.push(SOUND_UI_HOVER);
                }
                self.sounded_usage = true;
            } else {
                self.sounded_usage = false;
            }
        }
        if tree.sliders.aimed.is_some() && tree.sliders.locked.is_none() {
            tree.sliders.locked = tree.sliders.aimed;
        }
        if self.really_mouse_overed && self.has_gamepad_action {
            tree.sliders.gamepad_calls.push(id);
        }
        Ok(())
    }

    /// `DrawValueBar(sb, drawPosition, 1f, sliderPosition, lockMode, out wasInBar, blipFunc)`. Returns the value the mouse sets
    /// and `wasInBar`.
    fn draw_value_bar(&mut self, id: NodeId, tree: &mut ElementTree, input: &DrawInput, batch: &mut UiBatch, position: [f32; 2], lock_mode: i32) -> Result<(f32, bool), UiError> {
        let scale = 1.0f32;
        let bar_w = self.bar.size[0] as f32;
        let bar_h = self.bar.size[1] as f32;
        // `drawPosition.X -= (int)vector.X`; the rectangle takes the (int) casts, and the Y is minus half the height.
        let x = position[0] - (bar_w * scale) as i32 as f32;
        let rect = [x as i32, position[1] as i32 - (bar_h * scale) as i32 / 2, (bar_w * scale) as i32, (bar_h * scale) as i32];
        let destination = rect;
        batch.draw_rect(self.bar.id, self.bar.size, None, rect, [255; 4])?;
        let num = rect[0] as f32 + 5.0 * scale;
        let num2 = rect[1] as f32 + 4.0 * scale;
        for i in 0..167 {
            let arg = i as f32 / 167.0;
            let color = (self.blip.0)(arg);
            batch.draw_at(self.blip_tex.id, self.blip_tex.size, None, [num + i as f32 * scale, num2], color, 0.0, [0.0; 2], [scale; 2], 0, 0.0)?;
        }
        let r = [num as i32 - 2, num2 as i32, rect[2] - 4, rect[3] - 8];
        let inside = rect_contains(r, input.mouse[0] as i32, input.mouse[1] as i32);
        self.really_mouse_overed = inside;
        let mut flag = inside;
        if tree.get(id).ignores_mouse {
            flag = false;
        }
        if lock_mode == 2 {
            flag = false;
        }
        if flag || lock_mode == 1 {
            batch.draw_rect(self.highlight.id, self.highlight.size, None, destination, OUR_FAVORITE_COLOR)?;
            if !self.already_hovered {
                tree.sounds.push(SOUND_UI_HOVER);
            }
            self.already_hovered = true;
        } else {
            self.already_hovered = false;
        }
        let was_in_bar = false;
        if !tree.get(id).ignores_mouse {
            // The handle, at the slider position, with its origin at the middle of the texture.
            let slider_position = self.value;
            let origin = [0.5 * self.handle.size[0] as f32, 0.5 * self.handle.size[1] as f32];
            batch.draw_at(
                self.handle.id,
                self.handle.size,
                None,
                [num + 167.0 * scale * slider_position, num2 + 4.0 * scale],
                [255; 4],
                0.0,
                origin,
                [scale; 2],
                0,
                0.0,
            )?;
            let mx = input.mouse[0] as i32;
            if mx >= r[0] && mx <= r[0] + r[2] {
                let was = flag;
                let v = (mx - r[0]) as f32 / r[2] as f32;
                return Ok((v, was));
            }
        }
        let v = if r[0] >= input.mouse[0] as i32 { 0.0 } else { 1.0 };
        Ok((v, was_in_bar))
    }
}

/// `new UIColoredSlider(textKey, getStatus, setStatusKeyboard, setStatusGamepad, blipColorFunction, color)`. A `None` blip is the
/// constructor's default (black to white).
pub fn new_colored_slider(tree: &mut ElementTree, assets: &Assets, value: f32, has_gamepad_action: bool, blip: Option<BlipColor>, color: [u8; 4]) -> NodeId {
    let s = ColoredSlider {
        value,
        color,
        blip: blip.unwrap_or_else(BlipColor::black_to_white),
        has_gamepad_action,
        really_mouse_overed: false,
        already_hovered: false,
        sounded_usage: false,
        bar: assets.get("Images/ColorBar"),
        blip_tex: assets.get("Images/ColorBlip"),
        highlight: assets.get("Images/UI/Slider_Highlight"),
        handle: assets.get("Images/ColorSlider"),
    };
    new_widget(tree, "UIColoredSlider", Widget::ColoredSlider(s))
}

/// Applies the setter calls the sliders queued this frame to their getter values (the caller's job, as vanilla's setters write
/// the caller's state). Returns the calls in order.
pub fn take_sets(tree: &mut ElementTree) -> Vec<(NodeId, f32)> {
    let sets = std::mem::take(&mut tree.sliders.sets);
    for &(id, v) in &sets {
        match &mut tree.get_mut(id).widget {
            Widget::VerticalSlider(s) => s.value = v,
            Widget::ColoredSlider(s) => s.value = v,
            _ => {}
        }
    }
    sets
}
