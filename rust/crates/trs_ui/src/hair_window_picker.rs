//! The hair window's HSL picker (plan 70, 8e3h part 2): `Main.DrawHairWindow` 44913-45015 (the hue, saturation and luminosity
//! bars, their drags, and `selColor`), with the `blockMouse` reset of 44903-44909 that runs before it (`!mouseLeft`).
//!
//! The picker's three bars (`hBar`, `sBar`, `lBar`) are client-kept (`HairState`, -1 until the open or the first draw); `aBar`
//! is kept too but is only assigned, as in vanilla. The colour is `Main.hslToRgb(hBar, sBar, lBar)` (alpha 255: the
//! three-argument overload; the alpha bar never reaches `selColor`), and it is written to the player every frame as the
//! `SetHairColor` out event. `selColor` (`HairState::sel_color`) is the colour the grid draws the hair with.
//!
//! Round trip: `rgbToHsl(selColor)` gives the bars the first time (the bars are -1 after the open), and the bars give back the
//! colour by `hslToRgb`. The existing helpers are the vanilla ports: `slot::rgb_to_hsl` (float path, the same as `Main.rgbToHsl`)
//! and `trs_present::npc_draw::hsl_to_rgb` (`Math.Round` to the byte, ties to even, the same as the pristine `hslToRgb`).

use trs_present::npc_draw::hsl_to_rgb;
use trs_render::ui::UiBatch;

use crate::picker_state::PickerState;
use crate::chat::Rgba;
use crate::draw::{Assets, Tex};
use crate::hair_window::{HairError, HairEvent, HairLayout, HairMouse, HairOut, HairState};
use crate::link_points::LinkPointOut;
use crate::npc_chat_portrait::OUR_FAVORITE;
use crate::slot::rgb_to_hsl;

/// `TextureAssets.Hue` (`Images\Hue`), `ColorSlider`, `ColorBar`, `ColorBlip` and `ColorHighlight` (`Images\UI\Slider_Highlight`).
pub const HUE: &str = "Images/Hue";
pub const SLIDER: &str = "Images/ColorSlider";
pub const BAR: &str = "Images/ColorBar";
pub const BLIP: &str = "Images/ColorBlip";
pub const HIGHLIGHT: &str = "Images/UI/Slider_Highlight";
/// The blips per bar (`num25`): `0..=167` (168 blips).
pub const BLIPS: i32 = 167;
/// The vertical step of the bars (`num3 += 26`).
pub const ROW_STEP: i32 = 26;
/// The luminosity bar starts at 0.15 (`num29`): its range is `[0.15, 1]`.
pub const LUM_FLOOR: f32 = 0.15;
const WHITE: Rgba = [255, 255, 255, 255];

/// The picker's inputs: the mouse, the player's colour at the frame start (`selColor` is set from it), and `blockMouse`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickerIn {
    pub mouse: HairMouse,
    pub hair_color: Rgba,
    pub block_mouse: bool,
}

/// The x of a slider on a bar of width `bar_w` for a value in `[0, 1]` (`num4 + (w - 2) * value - slider_w / 2`).
pub fn slider_x(num4: i32, bar_w: i32, value: f32, slider_w: i32) -> f32 {
    num4 as f32 + (bar_w - 2) as f32 * value - (slider_w / 2) as f32
}

/// The x of the luminosity slider: its value is remapped from `[0.15, 1]` to `[0, 1]` first.
pub fn lum_slider_x(num4: i32, bar_w: i32, l: f32, slider_w: i32) -> f32 {
    num4 as f32 + (bar_w - 2) as f32 * ((l - LUM_FLOOR) / (1.0 - LUM_FLOOR)) - (slider_w / 2) as f32
}

/// The value of a drag at `mouse_x` on a bar starting at `num4` (`(mouseX - num4) / width`, clamped to `[0, 1]`).
pub fn drag_value(mouse_x: i32, num4: i32, bar_w: i32) -> f32 {
    ((mouse_x - num4) as f32 / bar_w as f32).clamp(0.0, 1.0)
}

/// The vanilla hover box of a bar: 4 px outside it on each side, strict (`mouseX > num4 - 4 && mouseX < num4 + w + 4 && ...`).
fn near(m: HairMouse, num4: i32, row: i32, bar_w: i32, bar_h: i32) -> bool {
    m.x > num4 - 4 && m.x < num4 + bar_w + 4 && m.y > row - 4 && m.y < row + bar_h + 4
}

fn put(batch: &mut UiBatch, t: Tex, x: f32, y: f32, color: Rgba) -> Result<(), HairError> {
    batch.draw_at(t.id, t.size, None, [x, y], color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    Ok(())
}

/// `Main.DrawHairWindow` 44913-45015: the picker. Updates the bars, `selColor` and the out values (`SetHairColor` every frame,
/// `SetBlockMouse(false)` when the mouse is up).
pub fn draw_picker(
    batch: &mut UiBatch,
    assets: &Assets,
    layout: &HairLayout,
    state: &mut HairState,
    picker: &mut PickerState,
    input: &PickerIn,
    out: &mut HairOut,
) -> Result<(), HairError> {
    // Main.cs 44903-44909: with the mouse up, the drag ends and blockMouse clears (before the picker in vanilla).
    let mut block = input.block_mouse;
    if !input.mouse.left {
        picker.grab_color_slider = 0;
        block = false;
        out.events.push(HairEvent::SetBlockMouse(false));
    }

    let [num4, mut row] = layout.picker;
    picker.sel_color = input.hair_color;
    let hsl = rgb_to_hsl(picker.sel_color);
    let a_now = picker.sel_color[3] as f32 / 255.0;
    if picker.h_bar == -1.0 || picker.s_bar == -1.0 || picker.l_bar == -1.0 || state.a_bar == -1.0 {
        picker.h_bar = hsl[0];
        picker.s_bar = hsl[1];
        picker.l_bar = hsl[2];
    }
    state.a_bar = a_now;
    let mut hh = picker.h_bar;
    let mut ss = picker.s_bar;
    let ll = picker.l_bar;

    let hue = assets.get(HUE);
    let slider = assets.get(SLIDER);
    let bar = assets.get(BAR);
    let blip = assets.get(BLIP);
    let highlight = assets.get(HIGHLIGHT);
    // `SetPosition(2600, new Vector2(num4, num3) + Hue.Size() / 2f)` (Main.cs 44933), before the hue is drawn.
    out.link_points.push(LinkPointOut { id: 2600, position: [num4 as f32 + hue.size[0] as f32 / 2.0, row as f32 + hue.size[1] as f32 / 2.0] });
    let (hw, hue_h) = (hue.size[0] as i32, hue.size[1] as i32);
    let (sw, sh) = (slider.size[0] as i32, slider.size[1] as i32);
    let slider_y = |row: i32| (row - sh / 2 + hue_h / 2) as f32;

    // Row 0: the hue on the hue texture.
    let hover = near(input.mouse, num4, row, hw, hue_h);
    put(batch, hue, num4 as f32, row as f32, WHITE)?;
    if hover || picker.grab_color_slider == 1 {
        put(batch, highlight, num4 as f32, row as f32, OUR_FAVORITE)?;
    }
    put(batch, slider, slider_x(num4, hw, picker.h_bar, sw), slider_y(row), WHITE)?;
    if (hover || picker.grab_color_slider == 1) && input.mouse.left && !block {
        picker.grab_color_slider = 1;
        hh = drag_value(input.mouse.x, num4, hw);
        picker.h_bar = hh;
    }

    // Row 1: the saturation bar, blips at the hue and the luminosity.
    row += ROW_STEP;
    // `SetPosition(2601, new Vector2(num4, num3) + ColorBar.Size() / 2f)` after `num3 += 26` (Main.cs 44955-44956).
    out.link_points.push(LinkPointOut { id: 2601, position: [num4 as f32 + bar.size[0] as f32 / 2.0, row as f32 + bar.size[1] as f32 / 2.0] });
    put(batch, bar, num4 as f32, row as f32, WHITE)?;
    for k in 0..=BLIPS {
        let saturation = k as f32 / BLIPS as f32;
        let c = hsl_to_rgb(hh, saturation, ll);
        put(batch, blip, (num4 + k + 5) as f32, (row + 4) as f32, c)?;
    }
    let hover = near(input.mouse, num4, row, hw, hue_h);
    if hover || picker.grab_color_slider == 2 {
        put(batch, highlight, num4 as f32, row as f32, OUR_FAVORITE)?;
    }
    put(batch, slider, slider_x(num4, hw, picker.s_bar, sw), slider_y(row), WHITE)?;
    if (hover || picker.grab_color_slider == 2) && input.mouse.left && !block {
        picker.grab_color_slider = 2;
        ss = drag_value(input.mouse.x, num4, hw);
        picker.s_bar = ss;
    }

    // Row 2: the luminosity bar, blips at the hue and the saturation (after its drag).
    row += ROW_STEP;
    // `SetPosition(2602, ...)` after the second `num3 += 26` (Main.cs 44984-44985).
    out.link_points.push(LinkPointOut { id: 2602, position: [num4 as f32 + bar.size[0] as f32 / 2.0, row as f32 + bar.size[1] as f32 / 2.0] });
    put(batch, bar, num4 as f32, row as f32, WHITE)?;
    for l in 0..=BLIPS {
        let luminosity = l as f32 / BLIPS as f32;
        let c = hsl_to_rgb(hh, ss, luminosity);
        put(batch, blip, (num4 + l + 5) as f32, (row + 4) as f32, c)?;
    }
    let hover = near(input.mouse, num4, row, hw, hue_h);
    if hover || picker.grab_color_slider == 3 {
        put(batch, highlight, num4 as f32, row as f32, OUR_FAVORITE)?;
    }
    put(batch, slider, lum_slider_x(num4, hw, picker.l_bar, sw), slider_y(row), WHITE)?;
    if (hover || picker.grab_color_slider == 3) && input.mouse.left && !block {
        picker.grab_color_slider = 3;
        let z = drag_value(input.mouse.x, num4, hw);
        picker.l_bar = z * (1.0 - LUM_FLOOR) + LUM_FLOOR;
    }

    // selColor = hslToRgb(hBar, sBar, lBar); player.hairColor = selColor.
    let sel = hsl_to_rgb(picker.h_bar, picker.s_bar, picker.l_bar);
    picker.sel_color = sel;
    out.events.push(HairEvent::SetHairColor(sel));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picker_state::PickerState;
    use crate::hair_window::{hair_layout, HAIR_BACK};
    use crate::mouse_text::test_support::assets as base_assets;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = base_assets();
        a.add(HAIR_BACK, 534, 198);
        a.add(HUE, 178, 16);
        a.add(SLIDER, 11, 25);
        a.add(BAR, 178, 16);
        a.add(BLIP, 2, 8);
        a.add(HIGHLIGHT, 178, 16);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    /// The picker's rows at 1024x768: `picker` = (384, 486); the rows are 486, 512 and 538.
    fn layout() -> HairLayout {
        hair_layout(1024, 768, 534, 198)
    }

    fn input(mouse: HairMouse, color: Rgba) -> PickerIn {
        PickerIn { mouse, hair_color: color, block_mouse: false }
    }

    #[test]
    fn hsl_round_trip_of_the_bars_is_exact_for_these_colours() {
        for c in [[255, 0, 0, 255], [200, 100, 50, 255], [10, 200, 90, 255], [128, 128, 128, 255], [0, 0, 0, 255], [255, 255, 255, 255]] {
            let hsl = rgb_to_hsl(c);
            let back = hsl_to_rgb(hsl[0], hsl[1], hsl[2]);
            assert_eq!(back, c, "round trip of {c:?}");
        }
    }

    #[test]
    fn slider_positions_at_the_ends() {
        // A 166 px bar and an 8 px slider at num4 = 384: value 0 starts 4 px left; value 1 ends 4 px left of the bar's end.
        assert_eq!(slider_x(384, 166, 0.0, 8), 380.0);
        assert_eq!(slider_x(384, 166, 1.0, 8), 384.0 + 164.0 - 4.0);
        assert_eq!(lum_slider_x(384, 166, 0.15, 8), 380.0, "the luminosity floor is the bar's start");
        assert_eq!(lum_slider_x(384, 166, 1.0, 8), 384.0 + 164.0 - 4.0);
    }

    #[test]
    fn a_hue_click_sets_the_hue_bar_and_writes_the_colour() {
        let a = assets();
        let l = layout();
        let mut pk = PickerState::default();
        let mut st = HairState::default();
        let [num4, row0] = l.picker;
        // The first draw after the open: the bars are -1, so they come from the colour.
        let mut out = HairOut::default();
        draw_picker(&mut begun(), &a, &l, &mut st, &mut pk, &input(HairMouse::default(), [200, 100, 50, 255]), &mut out).unwrap();
        assert_eq!(out.events, vec![HairEvent::SetBlockMouse(false), HairEvent::SetHairColor([200, 100, 50, 255])]);
        assert_eq!(pk.h_bar, rgb_to_hsl([200, 100, 50, 255])[0]);
        // A click at the middle of the hue bar (x = num4 + 89, the row's hover box): hBar = 89 / 178 = 0.5, the colour follows.
        let click = HairMouse { x: num4 + 89, y: row0 + 3, left: true, left_release: false };
        let mut out = HairOut::default();
        draw_picker(&mut begun(), &a, &l, &mut st, &mut pk, &input(click, [200, 100, 50, 255]), &mut out).unwrap();
        assert_eq!(pk.grab_color_slider, 1);
        assert_eq!(pk.h_bar, 0.5);
        let expected = hsl_to_rgb(0.5, pk.s_bar, pk.l_bar);
        assert_eq!(out.events, vec![HairEvent::SetHairColor(expected)]);
        assert_eq!(pk.sel_color, expected);
    }

    #[test]
    fn a_click_at_the_luminosity_bar_ends_maps_to_the_floor_and_the_top() {
        let a = assets();
        let l = layout();
        let [num4, row0] = l.picker;
        let row2 = row0 + 2 * ROW_STEP;
        let mut pk = PickerState::default();
        let mut st = HairState::default();
        // The left end of the luminosity bar: lBar = 0.15 (the floor).
        let left = HairMouse { x: num4, y: row2 + 3, left: true, left_release: false };
        draw_picker(&mut begun(), &a, &l, &mut st, &mut pk, &input(left, [200, 100, 50, 255]), &mut HairOut::default()).unwrap();
        assert_eq!(pk.grab_color_slider, 3);
        assert!((pk.l_bar - LUM_FLOOR).abs() < 1e-6, "lBar {}", pk.l_bar);
        // The right end: lBar = 1.
        let right = HairMouse { x: num4 + 178, ..left };
        draw_picker(&mut begun(), &a, &l, &mut st, &mut pk, &input(right, [200, 100, 50, 255]), &mut HairOut::default()).unwrap();
        assert!((pk.l_bar - 1.0).abs() < 1e-6, "lBar {}", pk.l_bar);
    }

    #[test]
    fn a_blocked_mouse_or_a_released_mouse_does_not_drag() {
        let a = assets();
        let l = layout();
        let [num4, row0] = l.picker;
        let mut pk = PickerState { h_bar: 0.2, s_bar: 0.3, l_bar: 0.4, ..PickerState::default() };
        let mut st = HairState { a_bar: 1.0, ..HairState::default() };
        // A pressed mouse over the hue with blockMouse set: no drag.
        let blocked = PickerIn { mouse: HairMouse { x: num4 + 100, y: row0 + 3, left: true, left_release: false }, hair_color: [1, 2, 3, 255], block_mouse: true };
        let mut out = HairOut::default();
        draw_picker(&mut begun(), &a, &l, &mut st, &mut pk, &blocked, &mut out).unwrap();
        assert_eq!(pk.h_bar, 0.2);
        assert_eq!(pk.grab_color_slider, 0);
        // A released mouse: the grab ends, blockMouse clears, and the event says so.
        let up = PickerIn { mouse: HairMouse { x: num4 + 100, y: row0 + 3, left: false, left_release: false }, hair_color: [1, 2, 3, 255], block_mouse: true };
        pk.grab_color_slider = 1;
        let mut out = HairOut::default();
        draw_picker(&mut begun(), &a, &l, &mut st, &mut pk, &up, &mut out).unwrap();
        assert_eq!(pk.grab_color_slider, 0);
        assert_eq!(out.events[0], HairEvent::SetBlockMouse(false));
        assert_eq!(pk.h_bar, 0.2);
    }

    #[test]
    fn the_bars_keep_their_values_between_frames() {
        let a = assets();
        let l = layout();
        let mut pk = PickerState { h_bar: 0.25, s_bar: 0.5, l_bar: 0.6, ..PickerState::default() };
        let mut st = HairState { a_bar: 1.0, ..HairState::default() };
        draw_picker(&mut begun(), &a, &l, &mut st, &mut pk, &input(HairMouse::default(), [9, 9, 9, 255]), &mut HairOut::default()).unwrap();
        assert_eq!((pk.h_bar, pk.s_bar, pk.l_bar), (0.25, 0.5, 0.6), "no -1 in the bars: the colour does not reset them");
        assert_eq!(st.a_bar, 1.0);
    }

    /// `SetPosition(2600, 2601, 2602)` (Main.cs 44933, 44956, 44985) at the picker's `num4` 267 and rows 486, 512, 538 (the
    /// layout test above). Hue is 178 x 16 (real size, probe pass E3e), so its half is (89, 8) (Main.cs 44935: `Hue.Value.Size() / 2`):
    /// 2600 (267 + 89, 486 + 8) = (356, 494), 2601 (356, 520), 2602 (356, 546). The stored value is the position times the UI scale (cs 479).
    #[test]
    fn the_bars_record_their_centres_at_three_ui_scales() {
        let a = assets();
        let l = layout();
        let mut st = HairState::default();
        let mut pk = PickerState::default();
        let mut out = HairOut::default();
        draw_picker(&mut begun(), &a, &l, &mut st, &mut pk, &input(HairMouse::default(), [200, 100, 50, 255]), &mut out).unwrap();
        let want = [(2600, [356.0f32, 494.0]), (2601, [356.0, 520.0]), (2602, [356.0, 546.0])];
        assert_eq!(out.link_points.len(), 3);
        for (got, (id, p)) in out.link_points.iter().zip(want) {
            assert_eq!(got.id, id);
            assert_eq!(got.position, p);
            for scale in [1.0f32, 1.5, 2.0] {
                assert_eq!(got.stored(scale), [p[0] * scale, p[1] * scale], "id {id} at scale {scale}");
            }
        }
    }
}
