//! The dresser window, part B (plan 70, 8e3k): the tail of the click rule (the drag ends with the mouse up), the HSL picker
//! (Main.cs 45326-45430, the same rows as `hair_window_picker`), the six cloth cells (45431-45588 as the loop of 45455-45588:
//! the backgrounds, the click, the cloth and the eye back), the preview's copy and its body through a caller callback
//! (45430-45451 with the click of the box), the voice box (45589-45600 area: the click cycles the voice and plays the
//! sample) and the voice pitch bar (45601 area: the 20-step drag and the sample when the value changes).
//!
//! Part A (`dresser_window.rs`) is the gate, the frame, the Change and Cancel. This file reads its `DresserFrame` and writes the
//! same `DresserOut` and `DresserState`. Every player write is an out event (`SetClothesColor`, `SetVoicePitch`,
//! `CycleClothingStyle`, `CycleVoiceStyle`, `PlayVoiceSample`, `SetBlockMouse`); the preview record (`DresserDummy`) is
//! client-kept and is updated here directly.
//!
//! The body of the preview (`PlayerRenderer.DrawPlayer` with `dresserInterfaceDummy.PlayerFrame()` before it) is the caller's
//! callback `body`: the port of the player body draw is `trs_present`, and the animation step is the caller's.
//!
//! Vanilla quirk kept (not fixed): after the voice sample, `dresserInterfaceDummy.voicePitchOffset = voiceVariant2` assigns the
//! old VOICE VARIANT to the preview's PITCH. `voice_sample` does the same (plan 70, 8e3k: decision list).

use trs_present::npc_draw::hsl_to_rgb;
use trs_render::ui::UiBatch;

use crate::picker_state::PickerState;
use crate::chat::{Rgba, WHITE};
use crate::draw::{Assets, Tex};
use crate::dresser_window::{DresserCommit, DresserDummy, DresserEvent, DresserFrame, DresserIn, DresserOut, DresserState, BOX_HOVER, BOX_IDLE, SOUND_SELECT};
use crate::hair_window::{contains, strict_hit, HairError, HairMouse};
use crate::hair_window_grid::{INVENTORY_BACK, INVENTORY_BACK14, INVENTORY_BACK8};
use crate::hair_window_picker::{drag_value, lum_slider_x, slider_x, BAR, BLIP, BLIPS, HIGHLIGHT, HUE, LUM_FLOOR, ROW_STEP, SLIDER};
use crate::item_tooltip::draw_inv_bg;
use crate::npc_chat_portrait::OUR_FAVORITE;
use crate::slot::rgb_to_hsl;
use crate::sliders::get_lerp_value;

/// `TextureAssets.Clothes[m]` (`Images\Clothes_m`).
pub const CLOTH: [&str; 6] = ["Images/Clothes_0", "Images/Clothes_1", "Images/Clothes_2", "Images/Clothes_3", "Images/Clothes_4", "Images/Clothes_5"];
/// `Images/UI/CharCreation/ColorEyeBack`: drawn over the eye cell (m == 4).
pub const EYE_BACK: &str = "Images/UI/CharCreation/ColorEyeBack";
/// `Images/UI/CharCreation/Voice`: the voice icon in the voice box, tinted by `PlayerVoiceID.Sets.Colors[voiceVariant]`.
pub const VOICE_ICON: &str = "Images/UI/CharCreation/Voice";
/// The cell pitch of the six cells (`num23 += 56`).
pub const CELL_STEP: i32 = 56;
/// The voice pitch steps (`Math.Round(z * 20) / 20`).
pub const PITCH_STEPS: f32 = 20.0;
/// The voice bar sits 30 px below the luminosity row: `num26 = num6 + 30` after two row steps.
pub const VOICE_BAR_OFFSET: i32 = 2 * ROW_STEP + 30;
/// The voice box: 4 px below the preview box, 46 px high (`r.Y += r.Height + 4; r.Height = 46`).
pub const VOICE_BOX_GAP: i32 = 4;
pub const VOICE_BOX_H: i32 = 46;

/// `Lerp` of one channel: `(int)(a + (b - a) * t)`, truncated as the FNA colour rule (plan 70, decision 98; to confirm at the
/// live compare).
fn lerp_channel(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t) as u8
}

/// `Color.Lerp(a, b, amount)` with `amount` clamped to [0, 1].
fn lerp_color(a: Rgba, b: Rgba, amount: f32) -> Rgba {
    let t = amount.clamp(0.0, 1.0);
    [lerp_channel(a[0], b[0], t), lerp_channel(a[1], b[1], t), lerp_channel(a[2], b[2], t), lerp_channel(a[3], b[3], t)]
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` (clamped): `MathHelper.Lerp(toMin, toMax, GetLerpValue(...))`.
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    to_min + (to_max - to_min) * get_lerp_value(from_min, from_max, value, true)
}

/// The vanilla hover box of a bar: 4 px outside it on each side, strict.
fn near(m: HairMouse, x: i32, row: i32, bar_w: i32, bar_h: i32) -> bool {
    m.x > x - 4 && m.x < x + bar_w + 4 && m.y > row - 4 && m.y < row + bar_h + 4
}

fn put(batch: &mut UiBatch, t: Tex, x: f32, y: f32, color: Rgba) -> Result<(), HairError> {
    batch.draw_at(t.id, t.size, None, [x, y], color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    Ok(())
}

/// The sample of the preview's hurt sound (the voice box click and the pitch drag): the event, then the preview's record is
/// restored as vanilla does, including the pitch quirk (the old VOICE VARIANT becomes the preview's pitch).
fn voice_sample(state: &mut DresserState, out: &mut DresserOut) {
    let saved_variant = state.dummy.voice_variant;
    out.events.push(DresserEvent::Commit(DresserCommit::Sample));
    out.events.push(DresserEvent::PlayVoiceSample);
    state.dummy.voice_variant = saved_variant;
    state.dummy.voice_pitch = saved_variant as f32;
}

/// The body of part B (Main.cs 45326-45601). `voice_color` is `PlayerVoiceID.Sets.Colors[voiceVariant]` (a caller value: the
/// table is managed). `body` draws the preview player at the anchor (`frame.preview_anchor`) with the record `state.dummy`.
/// Call only when the head returned `Some(frame)`.
pub fn draw_clothes_body(
    batch: &mut UiBatch,
    assets: &Assets,
    state: &mut DresserState,
    picker: &mut PickerState,
    input: &DresserIn,
    frame: &DresserFrame,
    voice_color: Rgba,
    body: &mut dyn FnMut(&mut UiBatch, &Assets, &DresserDummy, [f32; 2]) -> Result<(), HairError>,
    out: &mut DresserOut,
) -> Result<(), HairError> {
    let mut release = input.mouse.left_release;
    let mut block = input.block_mouse;
    // Main.cs 45326 area: `if (!mouseLeft) { grabColorSlider = 0; blockMouse = false; }`.
    if !input.mouse.left {
        picker.grab_color_slider = 0;
        block = false;
        out.events.push(DresserEvent::SetBlockMouse(false));
    }
    let mouse = input.mouse;
    let sel_at_start = state.sel_clothes;

    // The HSL picker (Main.cs 45326-45430): the rows at num7 (`picker[0]`) and num6, 26 px apart.
    let [num7, row0] = frame.layout.picker;
    let hsl = rgb_to_hsl(picker.sel_color);
    if picker.h_bar == -1.0 || picker.s_bar == -1.0 || picker.l_bar == -1.0 {
        picker.h_bar = hsl[0];
        picker.s_bar = hsl[1];
        picker.l_bar = hsl[2];
    }
    let mut hh = picker.h_bar;
    let mut ss = picker.s_bar;
    let ll_now = picker.l_bar;

    let hue = assets.get(HUE);
    let slider = assets.get(SLIDER);
    let bar = assets.get(BAR);
    let blip = assets.get(BLIP);
    let highlight = assets.get(HIGHLIGHT);
    let (hw, hue_h) = (hue.size[0] as i32, hue.size[1] as i32);
    let (sw, sh) = (slider.size[0] as i32, slider.size[1] as i32);
    let slider_y = |row: i32| (row - sh / 2 + hue_h / 2) as f32;

    // Row 0: hue.
    let mut row = row0;
    let hover = near(mouse, num7, row, hw, hue_h);
    put(batch, hue, num7 as f32, row as f32, WHITE)?;
    if hover || picker.grab_color_slider == 1 {
        put(batch, highlight, num7 as f32, row as f32, OUR_FAVORITE)?;
    }
    put(batch, slider, slider_x(num7, hw, picker.h_bar, sw), slider_y(row), WHITE)?;
    if (hover || picker.grab_color_slider == 1) && mouse.left && !block {
        picker.grab_color_slider = 1;
        hh = drag_value(mouse.x, num7, hw);
        picker.h_bar = hh;
    }

    // Row 1: saturation, blips at the hue and the luminosity.
    row += ROW_STEP;
    put(batch, bar, num7 as f32, row as f32, WHITE)?;
    for k in 0..=BLIPS {
        let c = hsl_to_rgb(hh, k as f32 / BLIPS as f32, ll_now);
        put(batch, blip, (num7 + k + 5) as f32, (row + 4) as f32, c)?;
    }
    let hover = near(mouse, num7, row, hw, hue_h);
    if hover || picker.grab_color_slider == 2 {
        put(batch, highlight, num7 as f32, row as f32, OUR_FAVORITE)?;
    }
    put(batch, slider, slider_x(num7, hw, picker.s_bar, sw), slider_y(row), WHITE)?;
    if (hover || picker.grab_color_slider == 2) && mouse.left && !block {
        picker.grab_color_slider = 2;
        ss = drag_value(mouse.x, num7, hw);
        picker.s_bar = ss;
    }

    // Row 2: luminosity, blips at the hue and the saturation (after its drag).
    row += ROW_STEP;
    put(batch, bar, num7 as f32, row as f32, WHITE)?;
    for l in 0..=BLIPS {
        let c = hsl_to_rgb(hh, ss, l as f32 / BLIPS as f32);
        put(batch, blip, (num7 + l + 5) as f32, (row + 4) as f32, c)?;
    }
    let hover = near(mouse, num7, row, hw, hue_h);
    if hover || picker.grab_color_slider == 3 {
        put(batch, highlight, num7 as f32, row as f32, OUR_FAVORITE)?;
    }
    put(batch, slider, lum_slider_x(num7, hw, picker.l_bar, sw), slider_y(row), WHITE)?;
    if (hover || picker.grab_color_slider == 3) && mouse.left && !block {
        picker.grab_color_slider = 3;
        let z = drag_value(mouse.x, num7, hw);
        picker.l_bar = z * (1.0 - LUM_FLOOR) + LUM_FLOOR;
    }

    // selColor = hslToRgb(hBar, sBar, lBar); the selected cloth takes it (the if-chain of 45430-45452).
    let sel = hsl_to_rgb(picker.h_bar, picker.s_bar, picker.l_bar);
    picker.sel_color = sel;
    let mut cols = input.player.colors();
    if (0..6).contains(&sel_at_start) {
        cols[sel_at_start as usize] = sel;
        out.events.push(DresserEvent::SetClothesColor { index: sel_at_start as u8, color: sel });
    }

    // The six cells (45455-45588): the background (the selected one is Inventory_Back14), the click, the cloth, the eye back.
    let back = assets.get(INVENTORY_BACK);
    let back8 = assets.get(INVENTORY_BACK8);
    let back14 = assets.get(INVENTORY_BACK14);
    let (bw, bh) = (back.size[0] as i32, back.size[1] as i32);
    let (mut cx, mut cy) = (frame.layout.swatch[0], frame.layout.swatch[1] - 8);
    for m in 0..6usize {
        let bg = if sel_at_start == m as i32 { back14 } else { back8 };
        batch.draw_at(bg.id, bg.size, Some([0, 0, bw, bh]), [cx as f32, cy as f32], [200, 200, 200, 200], 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
        if strict_hit(mouse, cx, cy, bw, bh) && mouse.left && release {
            release = false;
            out.mouse_left_release_cleared = true;
            state.sel_clothes = m as i32;
            out.events.push(DresserEvent::Sound(SOUND_SELECT));
            picker.h_bar = -1.0;
            picker.l_bar = -1.0;
            picker.s_bar = -1.0;
        }
        let cloth = assets.get(CLOTH[m]);
        let (tw, th) = (cloth.size[0] as i32, cloth.size[1] as i32);
        let (x, y) = (cx + bw / 2 - tw / 2, cy + bh / 2 - th / 2);
        put(batch, cloth, x as f32, y as f32, cols[m])?;
        if m == 4 {
            let eye = assets.get(EYE_BACK);
            put(batch, eye, x as f32, y as f32, WHITE)?;
        }
        cx += CELL_STEP;
        if m == 1 {
            cx -= 2 * CELL_STEP;
            cy += CELL_STEP;
        }
        if m == 3 {
            cy -= CELL_STEP;
        }
        if m == 4 {
            cy += CELL_STEP;
            cx -= CELL_STEP;
        }
    }

    // The preview record copies the player's appearance (after the picker's write and the cells).
    state.dummy.skin_variant = input.player.skin_variant;
    state.dummy.eye_color = cols[4];
    state.dummy.hair_color = input.player.hair_color;
    state.dummy.hair = input.player.hair;
    state.dummy.skin_color = cols[5];
    state.dummy.shirt_color = cols[0];
    state.dummy.under_shirt_color = cols[1];
    state.dummy.shoe_color = cols[3];
    state.dummy.pants_color = cols[2];

    // The preview box (c = box * 0.6, or * 2 * 0.6 when hovered) and the click that cycles the clothing style.
    let rect = frame.preview_rect;
    let mut c = BOX_IDLE;
    if frame.preview_hover {
        c = BOX_HOVER;
        if mouse.left && release {
            release = false;
            out.mouse_left_release_cleared = true;
            out.events.push(DresserEvent::Sound(SOUND_SELECT));
            out.events.push(DresserEvent::CycleClothingStyle);
        }
    }
    draw_inv_bg(batch, assets, rect, c)?;
    body(batch, assets, &state.dummy, frame.preview_anchor)?;

    // The voice box (r = the preview box's x, y + h + 4, w, 46): the click cycles the voice (no sound of its own).
    let r = [rect[0], rect[1] + rect[3] + VOICE_BOX_GAP, rect[2], VOICE_BOX_H];
    let hover_voice = contains([mouse.x, mouse.y], r);
    let c2 = if hover_voice { BOX_HOVER } else { BOX_IDLE };
    if hover_voice && mouse.left && release {
        out.mouse_left_release_cleared = true;
        out.events.push(DresserEvent::CycleVoiceStyle { step: 1 });
        voice_sample(state, out);
    }
    draw_inv_bg(batch, assets, r, c2)?;
    let icon = assets.get(VOICE_ICON);
    let (icx, icy) = ((r[0] + r[2] / 2) as f32, (r[1] + r[3] / 2) as f32);
    let (iw, ih) = (icon.size[0] as f32, icon.size[1] as f32);
    put(batch, icon, icx - iw / 2.0, icy - ih / 2.0, voice_color)?;

    // The voice pitch bar (num25 = num7, num26 = num6 + 30 below the luminosity row).
    let num25 = num7;
    let num26 = row0 + VOICE_BAR_OFFSET;
    put(batch, bar, num25 as f32, num26 as f32, WHITE)?;
    for n in 0..=BLIPS {
        let from_value = ((n as f32 / BLIPS as f32) * 4.0 + 0.5) % 1.0;
        let num27 = remap(from_value, 0.0, 0.5, 0.0, 1.0) * remap(from_value, 0.5, 1.0, 1.0, 0.0);
        let amount = num27 * num27 * num27 * num27 * num27;
        let c = lerp_color([90, 90, 120, 255], WHITE, amount);
        put(batch, blip, (num25 + n + 5) as f32, (num26 + 4) as f32, c)?;
    }
    let hover = near(mouse, num25, num26, hw, hue_h);
    if hover || picker.grab_color_slider == 4 {
        put(batch, highlight, num25 as f32, num26 as f32, OUR_FAVORITE)?;
    }
    let norm = remap(input.player.voice_pitch, -1.0, 1.0, 0.0, 1.0);
    put(batch, slider, slider_x(num25, hw, norm, sw), slider_y(num26), WHITE)?;
    if (hover || picker.grab_color_slider == 4) && mouse.left && !block {
        let prev_grab = picker.grab_color_slider;
        picker.grab_color_slider = 4;
        let z = drag_value(mouse.x, num25, hw);
        let steps = (z * PITCH_STEPS).round_ties_even() / PITCH_STEPS;
        let pitch = remap(steps, 0.0, 1.0, -1.0, 1.0);
        out.events.push(DresserEvent::SetVoicePitch(pitch));
        if pitch != input.player.voice_pitch || prev_grab != 4 {
            voice_sample(state, out);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picker_state::PickerState;
    use crate::dresser_window::{dresser_layout, draw_clothes_head, DresserAppearance, DresserGate, DresserState};
    use crate::mouse_text::test_support::{assets as base_assets, fonts};
    use crate::textdraw::TextFonts;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = base_assets();
        a.add("Images/Inventory_Back13", 52, 52);
        a.add(INVENTORY_BACK, 52, 52);
        a.add(INVENTORY_BACK8, 52, 52);
        a.add(INVENTORY_BACK14, 52, 52);
        for c in CLOTH {
            a.add(c, 40, 40);
        }
        a.add(EYE_BACK, 40, 40);
        a.add(VOICE_ICON, 20, 20);
        a.add(HUE, 178, 16);
        a.add(SLIDER, 11, 25);
        a.add(BAR, 178, 16);
        a.add(BLIP, 2, 8);
        a.add(HIGHLIGHT, 178, 16);
        a
    }

    fn env() -> (Assets, std::rc::Rc<TextFonts>) {
        let mut a = assets();
        let f = fonts(&mut a);
        (a, f)
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn appearance() -> DresserAppearance {
        DresserAppearance {
            shirt: [10, 20, 30, 255],
            under_shirt: [40, 50, 60, 255],
            pants: [70, 80, 90, 255],
            shoe: [100, 110, 120, 255],
            eye: [130, 140, 150, 255],
            skin: [160, 170, 180, 255],
            skin_variant: 2,
            voice_variant: 3,
            voice_pitch: 0.5,
            male: true,
            hair: 4,
            hair_color: [1, 2, 3, 255],
        }
    }

    fn input(mouse: HairMouse, p: DresserAppearance) -> DresserIn<'static> {
        DresserIn {
            mouse,
            gate: DresserGate::default(),
            in_range: true,
            dresser_active: true,
            window_open: true,
            ignore_mouse_interface: false,
            screen_w: 1024,
            screen_h: 768,
            player: p,
            mouse_text_color: 255,
            change: "Change",
            cancel: "Cancel",
            block_mouse: false,
        }
    }

    /// Runs the head of part A for `mouse` and returns the frame and the state (the body's input).
    fn head(mouse: HairMouse, p: DresserAppearance) -> (DresserState, PickerState, DresserFrame) {
        let (a, f) = env();
        let mut pk = PickerState::default();
        let mut st = DresserState::default();
        st.old_clothes_color = appearance().colors();
        let mut out = DresserOut::default();
        let frame = draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &input(mouse, p), &mut out).unwrap().unwrap();
        (st, pk, frame)
    }

    fn body_once(st: &mut DresserState, pk: &mut PickerState, input_: &DresserIn, frame: &DresserFrame, out: &mut DresserOut) -> usize {
        let (a, _f) = env();
        let mut calls = 0usize;
        let mut body = |_b: &mut UiBatch, _a: &Assets, _d: &DresserDummy, anchor: [f32; 2]| -> Result<(), HairError> {
            assert_eq!(anchor, [526.0, 507.0], "the body is drawn at the preview anchor");
            calls += 1;
            Ok(())
        };
        draw_clothes_body(&mut begun(), &a, st, pk, input_, frame, [9, 9, 9, 255], &mut body, out).unwrap();
        calls
    }

    #[test]
    fn the_six_cells_sit_on_the_vanilla_grid() {
        // origin (num8, num9 - 8) = (563, 454) at 1024 x 768; the cell steps follow the loop of Main.cs 45455-45588.
        let (sx, sy) = (563, 454);
        let expect = [(sx, sy), (sx + 56, sy), (sx, sy + 56), (sx + 56, sy + 56), (sx + 112, sy), (sx + 112, sy + 56)];
        let l = dresser_layout(1024, 768);
        assert_eq!((l.swatch[0], l.swatch[1] - 8), (sx, sy));
        // Click each cell's centre in turn: the cell index becomes the selector.
        for (m, (x, y)) in expect.iter().enumerate() {
            let (mut st, mut pk, frame) = head(HairMouse::default(), appearance());
            let m_pos = HairMouse { x: x + 10, y: y + 10, left: true, left_release: true };
            let i = input(m_pos, appearance());
            let mut out = DresserOut::default();
            body_once(&mut st, &mut pk, &i, &frame, &mut out);
            assert_eq!(st.sel_clothes, m as i32, "cell {m} at ({x}, {y})");
            assert!(out.events.contains(&DresserEvent::Sound(SOUND_SELECT)));
            assert!(out.mouse_left_release_cleared);
        }
    }

    #[test]
    fn the_picker_writes_the_selected_cloth_colour() {
        let (mut st, mut pk, frame) = head(HairMouse::default(), appearance());
        st.sel_clothes = 2;
        let i = input(HairMouse::default(), appearance());
        let mut out = DresserOut::default();
        body_once(&mut st, &mut pk, &i, &frame, &mut out);
        let writes: Vec<&DresserEvent> = out.events.iter().filter(|e| matches!(e, DresserEvent::SetClothesColor { .. })).collect();
        assert_eq!(writes.len(), 1, "one write of the selected cloth per frame");
        assert!(matches!(writes[0], DresserEvent::SetClothesColor { index: 2, .. }));
        assert_eq!(pk.sel_color, hsl_to_rgb(pk.h_bar, pk.s_bar, pk.l_bar));
    }

    #[test]
    fn a_press_on_the_mouse_up_frame_ends_the_drag_and_blocks_nothing_else() {
        let (mut st, mut pk, frame) = head(HairMouse::default(), appearance());
        pk.grab_color_slider = 3;
        let i = input(HairMouse::default(), appearance());
        let mut out = DresserOut::default();
        body_once(&mut st, &mut pk, &i, &frame, &mut out);
        assert_eq!(pk.grab_color_slider, 0, "mouse up: the drag ends");
        assert!(out.events.contains(&DresserEvent::SetBlockMouse(false)));
    }

    #[test]
    fn the_preview_record_copies_the_player_and_the_body_is_drawn_once() {
        let (mut st, mut pk, frame) = head(HairMouse::default(), appearance());
        let i = input(HairMouse::default(), appearance());
        let mut out = DresserOut::default();
        let calls = body_once(&mut st, &mut pk, &i, &frame, &mut out);
        assert_eq!(calls, 1);
        assert_eq!(st.dummy.skin_variant, 2);
        assert_eq!(st.dummy.shirt_color, appearance().shirt);
        assert_eq!(st.dummy.hair, 4);
    }

    #[test]
    fn a_click_on_the_preview_cycles_the_clothing_style() {
        let (mut st, mut pk, frame) = head(HairMouse::default(), appearance());
        // The preview rectangle is [501, 454, 50, 58]: a hit at its centre.
        let m = HairMouse { x: 520, y: 480, left: true, left_release: true };
        let mut out = DresserOut::default();
        body_once(&mut st, &mut pk, &input(m, appearance()), &DresserFrame { preview_hover: true, ..frame }, &mut out);
        assert!(out.events.contains(&DresserEvent::CycleClothingStyle));
        assert!(out.events.contains(&DresserEvent::Sound(SOUND_SELECT)));
    }

    #[test]
    fn the_voice_box_cycles_the_voice_and_plays_the_sample_with_the_pitch_quirk() {
        let (mut st, mut pk, frame) = head(HairMouse::default(), appearance());
        // The voice box: x 501, y 454 + 58 + 4 = 516, w 50, h 46 -> centre (526, 539).
        let m = HairMouse { x: 526, y: 539, left: true, left_release: true };
        st.dummy.voice_variant = 7;
        let mut out = DresserOut::default();
        body_once(&mut st, &mut pk, &input(m, appearance()), &frame, &mut out);
        assert!(out.events.contains(&DresserEvent::CycleVoiceStyle { step: 1 }));
        assert!(out.events.contains(&DresserEvent::PlayVoiceSample));
        assert_eq!(st.dummy.voice_variant, 7, "the preview's variant is restored");
        assert_eq!(st.dummy.voice_pitch, 7.0, "vanilla quirk: the old voice variant becomes the preview's pitch");
    }

    #[test]
    fn the_voice_pitch_drag_steps_in_twentieths() {
        // The bar starts at num7 = 303 with width 178 (Hue.Width(), the real size, probe pass E3e); the right end is +1.0.
        let (mut st, mut pk, frame) = head(HairMouse::default(), appearance());
        let row = frame.layout.picker[1] + VOICE_BAR_OFFSET;
        let m = HairMouse { x: 303 + 178, y: row + 6, left: true, left_release: false };
        let mut out = DresserOut::default();
        body_once(&mut st, &mut pk, &input(m, appearance()), &frame, &mut out);
        assert!(out.events.contains(&DresserEvent::SetVoicePitch(1.0)), "right end: +1");
        assert_eq!(pk.grab_color_slider, 4);
        // The left end gives -1 and a sample (the value changed).
        let (mut st2, mut pk, frame2) = head(HairMouse::default(), appearance());
        let m2 = HairMouse { x: 303, y: row + 6, left: true, left_release: false };
        let mut out2 = DresserOut::default();
        body_once(&mut st2, &mut pk, &input(m2, appearance()), &frame2, &mut out2);
        assert!(out2.events.contains(&DresserEvent::SetVoicePitch(-1.0)));
        assert!(out2.events.contains(&DresserEvent::PlayVoiceSample));
        assert!(out2.events.contains(&DresserEvent::Commit(DresserCommit::Sample)), "the pitch drag's sample is a sample commit");
        assert!(!out2.events.iter().any(|e| matches!(e, DresserEvent::Commit(DresserCommit::Save | DresserCommit::Cancel))));
    }
}

// NEEDS MANUAL: pk