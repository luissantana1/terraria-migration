//! The character creation screen's gamepad points (`UICharacterCreation.cs` 2029-2370, plan 71, sub-step 9c7a): the
//! `SetupGamepadPoints` link layout per category tab, the closest-point move, `TryMovingCategory`, the pitch slider's gamepad
//! value (`SetPitchSlider_GamePad`), the HSL sliders' gamepad values (`UpdateHSL_H/S/L`) and the HSL colour helpers
//! (`ScaledHslToRgb`, `RgbToScaledHsl`). The 1000-1008 slider `Func`s of `UILinksInitializer.Load` are not here (9c8a).
//!
//! The points 3000-3079 belong to page 1004 (the fancy UI page, `UILinksInitializer.cs` 1903-1906, 3000-4999), which the
//! navigator already holds, so [`setup_gamepad_points`] only links them and writes their positions. The screen's own state
//! (`_selectedPicker`, `_pitchAmount`, `_player.voicePitchOffset`, `_currentColorHSL`) is the caller's: the functions take it
//! and return the new values, and the caller writes them back and calls the screen's colour update.
//!
//! Vanilla quirks kept (they are the C# as written): the preview point 0 of the clothing tab points its `Down` at itself
//! (`num5 + (Clamp(0, 1, 4) - 1) + 3` is its own ID); `Sort` is by `Id` (equal IDs: the C# `Sort` is not stable, the port's is:
//! the snap points of this screen have distinct IDs within a name); the hair culling then `list2[list2.Count - 1]` throws in
//! C# when no hair button is left in view, and panics here.
//!
//! Vanilla differences: none intended.

use crate::gamepad_helper::{closest_point_of_ids, cull_points_out_of_element_area, pt, pt_mut, set_position, ClipRect, ElementPoint, PointCtx, PointStore};
use crate::links_initializer::{hsl_to_rgb, slider_horizontal};

/// `CategoryId` (UICharacterCreation.cs 25-38). `Count` is 10.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryId {
    CharInfo = 0,
    Clothing = 1,
    HairStyle = 2,
    HairColor = 3,
    Eye = 4,
    Skin = 5,
    Shirt = 6,
    Undershirt = 7,
    Pants = 8,
    Shoes = 9,
}

impl CategoryId {
    pub const COUNT: i32 = 10;

    /// `(CategoryId)n` for `0 <= n < 10`.
    pub fn from_index(n: i32) -> CategoryId {
        match n {
            0 => CategoryId::CharInfo,
            1 => CategoryId::Clothing,
            2 => CategoryId::HairStyle,
            3 => CategoryId::HairColor,
            4 => CategoryId::Eye,
            5 => CategoryId::Skin,
            6 => CategoryId::Shirt,
            7 => CategoryId::Undershirt,
            8 => CategoryId::Pants,
            9 => CategoryId::Shoes,
            _ => panic!("CategoryId {n} out of range"),
        }
    }
}

/// `UILinkPointNavigator.Shortcuts.BackButtonCommand = 7` (`SetupGamepadPoints`, cs 2031).
pub const BACK_BUTTON_COMMAND: i32 = 7;

/// The screen's inputs for one `SetupGamepadPoints` call.
pub struct CharCreateInput<'a> {
    /// `GetSnapPoints()` of the screen, in the tree's order (the caller maps `trs_ui`'s `SnapPoint`s one to one).
    pub snap_points: &'a [ElementPoint],
    /// `_pitchSlider.GetSnapPoint(out point)`: `None` when the slider has no snap point.
    pub pitch_slider: Option<ElementPoint>,
    /// `_hairstylesContainer.GetClippingRectangle(spriteBatch)`, device pixels.
    pub hairstyles_clip: ClipRect,
    /// `Main.Hairstyles.AvailableHairstyles.Count`.
    pub hair_count: i32,
    /// `_selectedPicker`.
    pub picker: CategoryId,
}

/// What `SetupGamepadPoints` changes outside the points: the shortcut, the point IDs it found (`_foundPoints`), and the
/// `ChangePoint` target of its last step (`None` when no change).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharCreateOut {
    pub back_button_command: i32,
    pub found: Vec<i32>,
    pub change_point: Option<i32>,
}

/// `GetAndSet(ptid, snap)` (cs 2336-2342): unlinks the point and sets its position from the snap point.
pub fn get_and_set(store: &mut dyn PointStore, ctx: &PointCtx, ptid: i32, snap: &ElementPoint) -> i32 {
    let id = pt(store, ptid).id;
    pt_mut(store, id).unlink();
    set_position(store, ctx, id, snap.position);
    id
}

fn named(snaps: &[ElementPoint], name: &str) -> Vec<ElementPoint> {
    let mut list: Vec<ElementPoint> = snaps.iter().filter(|p| p.name == name).cloned().collect();
    // `SortPoints`: `a.Id.CompareTo(b.Id)`.
    list.sort_by_key(|p| p.id);
    list
}

/// `SetupGamepadPoints(spriteBatch)` (cs 2029-2302): the layout of one frame, for the picker in `input.picker`.
pub fn setup_gamepad_points(store: &mut dyn PointStore, ctx: &PointCtx, input: &CharCreateInput) -> CharCreateOut {
    let num = 3000;
    let num2 = num + 20;
    let mut num3 = num;
    let snaps = input.snap_points;
    let back = snaps.iter().find(|p| p.name == "Back").expect("InvalidOperationException: no Back snap point");
    let create = snaps.iter().find(|p| p.name == "Create").expect("InvalidOperationException: no Create snap point");

    let u1 = get_and_set(store, ctx, num3, back);
    num3 += 1;
    let u2 = get_and_set(store, ctx, num3, create);
    num3 += 1;
    pt_mut(store, u1).right = u2;
    pt_mut(store, u2).left = u1;
    let mut found = vec![u1, u2];

    let top = named(snaps, "Top");
    for (num4, s) in top.iter().enumerate() {
        let id = get_and_set(store, ctx, num3, s);
        let p = pt_mut(store, id);
        p.left = id - 1;
        p.right = id + 1;
        p.down = num2;
        if num4 == 0 {
            p.left = -3;
        }
        if num4 == top.len() - 1 {
            p.right = -4;
        }
        if input.picker == CategoryId::HairStyle || input.picker == CategoryId::Clothing {
            p.down = num2 + num4 as i32;
        }
        found.push(id);
        num3 += 1;
    }

    let middle = named(snaps, "Middle");
    num3 = num2;
    let mut change_point = None;
    match input.picker {
        CategoryId::CharInfo => {
            for (num13, s) in middle.iter().enumerate() {
                let a = get_and_set(store, ctx, num3, s);
                let p = pt_mut(store, a);
                p.up = a - 1;
                p.down = a + 1;
                if num13 == 0 {
                    p.up = num + 2;
                }
                if num13 == middle.len() - 1 {
                    p.down = u1;
                    pt_mut(store, u1).up = a;
                    pt_mut(store, u2).up = a;
                }
                found.push(num3);
                num3 += 1;
            }
        }
        CategoryId::HairStyle => {
            if !middle.is_empty() {
                let mut list2 = middle.clone();
                cull_points_out_of_element_area(&mut list2, input.hairstyles_clip, ctx.ui_scale);
                let snap3 = list2.last().expect("ArgumentOutOfRangeException: list2[list2.Count - 1]").clone();
                let count = input.hair_count;
                for (num12, s4) in list2.iter().enumerate() {
                    let a = get_and_set(store, ctx, num3, s4);
                    let p = pt_mut(store, a);
                    p.left = a - 1;
                    if s4.id == 0 {
                        p.left = -3;
                    }
                    p.right = a + 1;
                    if s4.id == count - 1 {
                        p.right = -4;
                    }
                    p.up = a - 10;
                    if num12 < 10 {
                        p.up = num + 2 + num12 as i32;
                    }
                    p.down = a + 10;
                    if s4.id + 10 > snap3.id {
                        p.down = if s4.id % 10 < 5 { u1 } else { u2 };
                    }
                    if num12 == list2.len() - 1 {
                        pt_mut(store, u1).up = a;
                        pt_mut(store, u2).up = a;
                    }
                    found.push(num3);
                    num3 += 1;
                }
            }
        }
        CategoryId::Clothing => {
            let preview = named(snaps, "Preview");
            let low = named(snaps, "Low");
            // `_pitchSlider.GetSnapPoint(out point)` then `GetAndSet(3060, point)` (cs 2208-2211).
            let pitch = match &input.pitch_slider {
                Some(p) => Some(get_and_set(store, ctx, num2 + 40, p)),
                None => None,
            };
            if let Some(id) = pitch {
                found.push(id);
            }
            // `uILinkPoint4.Down = uILinkPoint.ID` (cs 2213): a null pitch point throws in C#.
            let p4 = pitch.expect("NullReferenceException: _pitchSlider has no snap point");
            pt_mut(store, p4).down = u1;
            let num5 = num2 + 20;
            num3 = num2 + 20;
            let num6 = num3 + low.len() as i32;
            let mut down_local = -2;
            let mut u5: Option<i32> = None;
            for (num7, s) in low.iter().enumerate() {
                let num7 = num7 as i32;
                let a = get_and_set(store, ctx, num3, s);
                let last = num7 == low.len() as i32 - 1;
                let mut up = num2 + num7 + 2;
                let mut down = p4;
                if num7 >= 3 {
                    up = num6 + (num7 - 3) + 1;
                    down = u2;
                }
                let mut left = a - 1;
                let mut right = a + 1;
                if num7 == 0 {
                    down_local = a;
                    left = a + 5;
                }
                if last {
                    right = a - 5;
                }
                {
                    let p = pt_mut(store, a);
                    p.up = up;
                    p.down = down;
                    p.left = left;
                    p.right = right;
                }
                if num7 == 0 {
                    pt_mut(store, u1).up = a;
                }
                if last {
                    pt_mut(store, u2).up = a;
                }
                if num7 == 1 {
                    u5 = Some(a);
                }
                found.push(num3);
                num3 += 1;
            }
            for (num8, s) in preview.iter().enumerate() {
                let num8 = num8 as i32;
                let a = get_and_set(store, ctx, num3, s);
                let p = pt_mut(store, a);
                p.up = num2 + num8 + 5;
                p.down = num5 + ((num8 as f32).clamp(1.0, 4.0) as i32 - 1) + 3;
                p.left = a - 1;
                p.right = a + 1;
                if num8 == 0 {
                    p.left = num5 + 2;
                }
                if num8 == preview.len() as i32 - 1 {
                    p.right = num5;
                }
                found.push(num3);
                num3 += 1;
            }
            if low.len() > 1 {
                pt_mut(store, p4).up = u5.expect("NullReferenceException: second low point");
            }
            pt_mut(store, u1).up = p4;
            num3 = num2;
            for (num9, s) in middle.iter().enumerate() {
                let num9 = num9 as i32;
                let a = get_and_set(store, ctx, num3, s);
                let p = pt_mut(store, a);
                p.up = num + 2 + num9;
                p.left = a - 1;
                p.right = a + 1;
                if num9 == 0 {
                    p.left = a + 9;
                }
                if num9 == middle.len() as i32 - 1 {
                    p.right = a - 9;
                }
                p.down = down_local;
                if num9 >= 5 {
                    p.down = num6 + num9 - 5;
                }
                found.push(num3);
                num3 += 1;
            }
        }
        _ => {
            let low = named(snaps, "Low");
            num3 = num2 + 20;
            for (num10, s) in low.iter().enumerate() {
                let num10 = num10 as i32;
                let a = get_and_set(store, ctx, num3, s);
                let first = num10 == 0;
                let last = num10 == low.len() as i32 - 1;
                {
                    let p = pt_mut(store, a);
                    p.up = num2 + 2;
                    p.down = u1;
                    p.left = if first { a + 2 } else { a - 1 };
                    p.right = if last { a - 2 } else { a + 1 };
                }
                if first {
                    pt_mut(store, u1).up = a;
                }
                if last {
                    pt_mut(store, u2).up = a;
                }
                found.push(num3);
                num3 += 1;
            }
            num3 = num2;
            for (num11, s) in middle.iter().enumerate() {
                let num11 = num11 as i32;
                let a = get_and_set(store, ctx, num3, s);
                let p = pt_mut(store, a);
                p.up = a - 1;
                p.down = a + 1;
                if num11 == 0 {
                    p.up = num + 2 + 5;
                }
                if num11 == middle.len() as i32 - 1 {
                    p.down = num2 + 20 + 2;
                }
                found.push(num3);
                num3 += 1;
            }
        }
    }

    if ctx.using_gamepad_ui && !found.contains(&ctx.current_point) {
        change_point = closest_point_of_ids(store, ctx, &found);
    }
    CharCreateOut { back_button_command: BACK_BUTTON_COMMAND, found, change_point }
}

/// `TryMovingCategory(direction)` (cs 2326-2334): the new picker (the caller calls `SelectColorPicker` with it).
pub fn try_moving_category(current: CategoryId, direction: i32) -> CategoryId {
    // C#: `(int)(_selectedPicker + direction) % 10`, then `+ 10` when negative (the remainder keeps the dividend's sign).
    let mut num = (current as i32 + direction) % 10;
    if num < 0 {
        num += 10;
    }
    CategoryId::from_index(num)
}

// ---------------------------------------------------------------------------------------------------------------------
// Utils.Remap (clamped) and the pitch slider.

/// `Utils.GetLerpValue(from, to, t, clamped: true)` for `from < to` (Utils.cs 315-329; the calls here are all of that kind).
fn lerp_value(from: f32, to: f32, t: f32) -> f32 {
    assert!(from < to, "lerp_value: only from < to is used by the character creation");
    if t < from {
        0.0
    } else if t > to {
        1.0
    } else {
        (t - from) / (to - from)
    }
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` (Utils.cs 345-348), clamped.
pub fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let amount = lerp_value(from_min, from_max, value);
    to_min + (to_max - to_min) * amount
}

/// `RemapPitchSliderKnob` (cs 672-676): rounds to 1/20 steps, ties to even (`Math.Round` on a double).
pub fn remap_pitch_slider_knob(pitch_slider_value: f32) -> f32 {
    let num = 20;
    let scaled = pitch_slider_value * num as f32;
    ((scaled as f64).round_ties_even() as f32) / (num as f32)
}

/// The client-kept fields of the pitch slider (`_pitchAmount`, `_pitchChanged`, `_pitchChangedCooldown`, and the player's
/// `voicePitchOffset`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchSliderState {
    pub pitch_amount: f32,
    pub voice_pitch_offset: f32,
    pub pitch_changed: bool,
    pub pitch_changed_cooldown: i32,
}

/// `PitchChanged()` (cs 659-663).
fn pitch_changed(state: &mut PitchSliderState) {
    state.pitch_changed = true;
    state.pitch_changed_cooldown = 3;
}

/// `SetPitchSlider_GamePad()` (cs 665-683). `stick_x` is `PlayerInput.GamepadThumbstickLeft.X`, `dead_zone_x` is
/// `PlayerInput.CurrentProfile.InterfaceDeadzoneX`.
pub fn set_pitch_slider_gamepad(state: &mut PitchSliderState, using_gamepad: bool, dead_zone_x: f32, stick_x: f32) {
    if !using_gamepad {
        return;
    }
    let before = state.pitch_amount;
    let num = slider_horizontal(remap(before, -1.0, 1.0, 0.0, 1.0), 0.0, 1.0, stick_x, dead_zone_x, 0.35);
    state.pitch_amount = remap(num, 0.0, 1.0, -1.0, 1.0);
    let num = remap_pitch_slider_knob(num);
    state.voice_pitch_offset = remap(num, 0.0, 1.0, -1.0, 1.0);
    if before != state.pitch_amount {
        pitch_changed(state);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The HSL sliders and colour helpers.

/// `HSLSliderId` (cs 40-45).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HslSliderId {
    Hue,
    Saturation,
    Luminance,
}

/// `UpdateHSL_H/_S/_L` (cs 1079-1095): the slider's value from the stick, written into `hsl` (the screen's
/// `_currentColorHSL`). The caller then applies the colour (`UpdateHSLValue`'s rest: the picker, the hex text).
pub fn update_hsl_slider(id: HslSliderId, hsl: [f32; 3], dead_zone_x: f32, stick_x: f32) -> [f32; 3] {
    let idx = match id {
        HslSliderId::Hue => 0,
        HslSliderId::Saturation => 1,
        HslSliderId::Luminance => 2,
    };
    let value = slider_horizontal(hsl[idx], 0.0, 1.0, stick_x, dead_zone_x, 0.35);
    let mut out = hsl;
    out[idx] = value;
    out
}

/// `ScaledHslToRgb(h, s, l)` (cs 2359-2362): `Main.hslToRgb(h, s, l * 0.85 + 0.15)`, opaque.
pub fn scaled_hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32) -> [u8; 4] {
    hsl_to_rgb(hue, saturation, luminosity * 0.85 + 0.15, 255)
}

/// `Main.rgbToHsl` (Main.cs 49049-49086), the float path: returns (hue in 0..1, saturation, luminosity).
pub fn rgb_to_hsl(c: [u8; 4]) -> [f32; 3] {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    let val = r.max(g).max(b);
    let val2 = r.min(g).min(b);
    let num5 = (val + val2) / 2.0;
    if val == val2 {
        return [0.0, 0.0, num5];
    }
    let num6 = val - val2;
    let y = if (num5 as f64) > 0.5 { num6 / (2.0 - val - val2) } else { num6 / (val + val2) };
    let mut num4 = 0.0f32;
    if val == r {
        num4 = (g - b) / num6 + if g < b { 6.0 } else { 0.0 };
    }
    if val == g {
        num4 = (b - r) / num6 + 2.0;
    }
    if val == b {
        num4 = (r - g) / num6 + 4.0;
    }
    num4 /= 6.0;
    [num4, y, num5]
}

/// `RgbToScaledHsl(color)` (cs 2364-2369): `Main.rgbToHsl`, the luminosity un-scaled `(l - 0.15) / 0.85`, every component
/// clamped to 0..1 (`Vector3.Clamp`).
pub fn rgb_to_scaled_hsl(c: [u8; 4]) -> [f32; 3] {
    let v = rgb_to_hsl(c);
    let z = (v[2] - 0.15) / 0.85;
    [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), z.clamp(0.0, 1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad_helper::fixture::{snap, MapStore};
    use crate::gamepad_helper::END_RIGHT;

    /// The fixture of the screen (hand-derived from the C# branches; see the test bodies).
    /// Back 3000's snap at (100, 900), Create at (300, 900); Top 0,1,2 at x 10, 20, 30 (y 50); Middle 0,1,2 at (500, 100/130/160);
    /// Low 0,1,2 at (200 + 40 i, 600); Preview 0..4 at (700 + 20 i, 600); pitch slider at (500, 500).
    fn screen_snaps(middle: usize, low: usize) -> Vec<ElementPoint> {
        let mut v = vec![snap("Back", 0, 100.0, 900.0), snap("Create", 0, 300.0, 900.0)];
        for i in 0..3 {
            v.push(snap("Top", i, 10.0 + 10.0 * i as f32, 50.0));
        }
        for i in 0..middle {
            v.push(snap("Middle", i as i32, 500.0, 100.0 + 30.0 * i as f32));
        }
        for i in 0..low {
            v.push(snap("Low", i as i32, 200.0 + 40.0 * i as f32, 600.0));
        }
        for i in 0..5 {
            v.push(snap("Preview", i, 700.0 + 20.0 * i as f32, 600.0));
        }
        v
    }

    fn input(snaps: &[ElementPoint], picker: CategoryId, hair_count: i32) -> CharCreateInput<'_> {
        CharCreateInput {
            snap_points: snaps,
            pitch_slider: Some(snap("pitch", 0, 500.0, 500.0)),
            hairstyles_clip: ClipRect { x: 0, y: 0, width: 4000, height: 4000 },
            hair_count,
            picker,
        }
    }

    /// The store holds the navigator's points 3000..3100 (page 1004).
    fn store() -> MapStore {
        MapStore::with_points(3000, 100, 1004)
    }

    fn links(s: &MapStore, id: i32) -> (i32, i32, i32, i32) {
        let p = &s.0[&id];
        (p.left, p.right, p.up, p.down)
    }

    #[test]
    fn char_info_tab_links_hand_derived() {
        // Middle 3 (3020..3022). Top 3 (3002..3004), down = 3020 (cs 2060). Back 3000, Create 3001 (cs 2040-2050).
        let snaps = screen_snaps(3, 3);
        let mut s = store();
        let out = setup_gamepad_points(&mut s, &ctx_at(3000), &input(&snaps, CategoryId::CharInfo, 0));
        assert_eq!(out.back_button_command, 7);
        assert_eq!(out.found, vec![3000, 3001, 3002, 3003, 3004, 3020, 3021, 3022]);
        // 3000: Right 3001 (cs 2046); Up 3022 (cs 2094 via the last middle point); Down stays -2 (Unlink).
        assert_eq!(links(&s, 3000), (-3, 3001, 3022, -2));
        assert_eq!(links(&s, 3001), (3000, END_RIGHT, 3022, -2));
        assert_eq!(links(&s, 3002), (-3, 3003, -1, 3020));
        assert_eq!(links(&s, 3003), (3002, 3004, -1, 3020));
        assert_eq!(links(&s, 3004), (3003, END_RIGHT, -1, 3020));
        // Middle: Up of the first is num + 2 = 3002 (cs 2090); the last one's Down is 3000 (cs 2094).
        assert_eq!(links(&s, 3020), (-3, END_RIGHT, 3002, 3021));
        assert_eq!(links(&s, 3021), (-3, END_RIGHT, 3020, 3022));
        assert_eq!(links(&s, 3022), (-3, END_RIGHT, 3021, 3000));
        // The current point (default -3 of the store is not in found) is not at the start, so the closest one moves.
        // The current point 3000 is in found, so no move.
        assert_eq!(out.change_point, None);
    }

    #[test]
    fn default_tab_shoes_links_hand_derived() {
        // Low 3 (3040..3042), Middle 3 (3020..3022); the default branch (cs 2155-2198).
        let snaps = screen_snaps(3, 3);
        let mut s = store();
        let out = setup_gamepad_points(&mut s, &ctx_at(3000), &input(&snaps, CategoryId::Shoes, 0));
        assert_eq!(out.found, vec![3000, 3001, 3002, 3003, 3004, 3040, 3041, 3042, 3020, 3021, 3022]);
        assert_eq!(links(&s, 3000), (-3, 3001, 3040, -2)); // Up = first Low (cs 2170)
        assert_eq!(links(&s, 3001), (3000, END_RIGHT, 3042, -2)); // Up = last Low (cs 2175)
        assert_eq!(links(&s, 3040), (3042, 3041, 3022, 3000)); // Left = id + 2 (cs 2169)
        assert_eq!(links(&s, 3041), (3040, 3042, 3022, 3000));
        assert_eq!(links(&s, 3042), (3041, 3040, 3022, 3000)); // Right = id - 2 (cs 2174)
        assert_eq!(links(&s, 3020), (-3, END_RIGHT, 3007, 3021)); // Up = num + 2 + 5 (cs 2188)
        assert_eq!(links(&s, 3022), (-3, END_RIGHT, 3021, 3042)); // Down = num2 + 20 + 2 (cs 2192)
    }

    #[test]
    fn clothing_tab_links_hand_derived() {
        // Pitch 3060 (cs 2210), Low 3040..3042, Preview 3043..3047 (5), Middle 3020..3022.
        let snaps = screen_snaps(3, 3);
        let mut s = store();
        let out = setup_gamepad_points(&mut s, &ctx_at(3000), &input(&snaps, CategoryId::Clothing, 0));
        assert_eq!(
            out.found,
            vec![3000, 3001, 3002, 3003, 3004, 3060, 3040, 3041, 3042, 3043, 3044, 3045, 3046, 3047, 3020, 3021, 3022]
        );
        assert_eq!(links(&s, 3000), (-3, 3001, 3060, -2)); // Up = pitch (cs 2271)
        assert_eq!(links(&s, 3001), (3000, END_RIGHT, 3042, -2));
        assert_eq!(links(&s, 3002), (-3, 3003, -1, 3020)); // Down = num2 + num4 (cs 2071)
        assert_eq!(links(&s, 3003), (3002, 3004, -1, 3021));
        assert_eq!(links(&s, 3060), (-3, END_RIGHT, 3041, 3000)); // Up = second Low (cs 2269)
        assert_eq!(links(&s, 3040), (3045, 3041, 3022, 3060)); // Left = id + 5 (cs 2233)
        assert_eq!(links(&s, 3042), (3041, 3037, 3024, 3060)); // Right = id - 5 (cs 2239)
        assert_eq!(links(&s, 3043), (3042, 3044, 3025, 3043)); // preview 0: Down is its own ID (quirk)
        assert_eq!(links(&s, 3044), (3043, 3045, 3026, 3043));
        assert_eq!(links(&s, 3045), (3044, 3046, 3027, 3044));
        assert_eq!(links(&s, 3046), (3045, 3047, 3028, 3045));
        assert_eq!(links(&s, 3047), (3046, 3040, 3029, 3046)); // Right = num5 (cs 2262)
        assert_eq!(links(&s, 3020), (3029, 3021, 3002, 3040)); // Left = id + 9 (cs 2281)
        assert_eq!(links(&s, 3022), (3021, 3013, 3004, 3040)); // Right = id - 9 (cs 2285)
        assert_eq!(out.change_point, None);
    }

    #[test]
    fn hair_style_tab_links_hand_derived() {
        // Three hair buttons 3020..3022 (ids 0, 1, 2; count 3), all in view (cs 2103-2152).
        let snaps = screen_snaps(3, 0);
        let mut s = store();
        let out = setup_gamepad_points(&mut s, &ctx_at(3000), &input(&snaps, CategoryId::HairStyle, 3));
        assert_eq!(out.found, vec![3000, 3001, 3002, 3003, 3004, 3020, 3021, 3022]);
        assert_eq!(links(&s, 3002), (-3, 3003, -1, 3020)); // Down = num2 + num4 (cs 2071)
        assert_eq!(links(&s, 3020), (-3, 3021, 3002, 3000)); // id 0: Left -3, Up = num + 2, Down = 3000 (id % 10 < 5)
        assert_eq!(links(&s, 3021), (3020, 3022, 3003, 3000));
        assert_eq!(links(&s, 3022), (3021, END_RIGHT, 3004, 3000));
        assert_eq!(links(&s, 3000).2, 3022); // Up of the grid's last point (cs 2147)
    }

    #[test]
    fn hair_culling_drops_points_outside_the_clip() {
        // Middle points 0 and 2 are inside the clip, 1 is outside; so the grid has two buttons (ids 0 and 2).
        let mut snaps = screen_snaps(0, 0);
        snaps.push(snap("Middle", 0, 500.0, 100.0));
        snaps.push(snap("Middle", 1, 500.0, 900.0));
        snaps.push(snap("Middle", 2, 500.0, 130.0));
        let mut s = store();
        let mut inp = input(&snaps, CategoryId::HairStyle, 3);
        inp.hairstyles_clip = ClipRect { x: 0, y: 0, width: 4000, height: 500 };
        let out = setup_gamepad_points(&mut s, &ctx_at(3000), &inp);
        assert_eq!(&out.found[5..], &[3020, 3021]);
    }

    #[test]
    fn every_tab_gives_a_sequence_and_the_closest_point_when_the_current_one_is_missing() {
        let snaps = screen_snaps(3, 3);
        for picker in [
            CategoryId::CharInfo,
            CategoryId::Clothing,
            CategoryId::HairStyle,
            CategoryId::HairColor,
            CategoryId::Eye,
            CategoryId::Shoes,
        ] {
            let mut s = store();
            let mut c = ctx_at(9999);
            c.mouse = (500.0, 150.0);
            let inp = input(&snaps, picker, 3);
            let out = setup_gamepad_points(&mut s, &c, &inp);
            assert_eq!(out.found[0..2], [3000, 3001], "{picker:?}");
            // CharInfo and HairStyle have only the three middle points in found (8 with the tops and the two ends);
            // the others add the low points, and Clothing the pitch point and the five previews.
            match picker {
                CategoryId::CharInfo | CategoryId::HairStyle => assert_eq!(out.found.len(), 8, "{picker:?}"),
                CategoryId::Clothing => assert_eq!(out.found.len(), 17, "{picker:?}"),
                _ => assert_eq!(out.found.len(), 11, "{picker:?}"),
            }
            // The current point (9999) is not in found: the closest to the mouse (500, 150) is the middle button at
            // y 160, which is 3022 (distance 10; 3021 at y 130 is 20 away).
            assert_eq!(out.change_point, Some(3022), "{picker:?}");
        }
    }

    #[test]
    fn no_change_without_the_gamepad_ui() {
        let snaps = screen_snaps(3, 3);
        let mut c = ctx_at(9999);
        c.using_gamepad_ui = false;
        let out = setup_gamepad_points(&mut store(), &c, &input(&snaps, CategoryId::CharInfo, 0));
        assert_eq!(out.change_point, None);
    }

    #[test]
    fn try_moving_category_wraps_both_ways() {
        assert_eq!(try_moving_category(CategoryId::CharInfo, 1), CategoryId::Clothing);
        assert_eq!(try_moving_category(CategoryId::Shoes, 1), CategoryId::CharInfo);
        assert_eq!(try_moving_category(CategoryId::CharInfo, -1), CategoryId::Shoes);
        // (2 - 11) % 10 = -9, then + 10 = 1.
    assert_eq!(try_moving_category(CategoryId::HairStyle, -11), CategoryId::Clothing);
        assert_eq!(try_moving_category(CategoryId::Eye, 10), CategoryId::Eye);
    }

    #[test]
    fn pitch_knob_rounds_to_twentieths_ties_to_even() {
        assert_eq!(remap_pitch_slider_knob(0.5), 0.5);
        // 0.525 * 20 = 10.5 is a tie: ties to even gives 10 (0.5), not 11.
        assert_eq!(remap_pitch_slider_knob(0.525), 0.5);
        // 0.53 * 20 = 10.6 rounds to 11 -> 0.55.
        assert_eq!(remap_pitch_slider_knob(0.53), 0.55);
    }

    #[test]
    fn pitch_slider_gamepad_over_twenty_stick_values() {
        // Start at the centre (pitch 0): one step moves _pitchAmount by 2 * (0.35 / 60) * t * sign(x), where t is the
        // dead-zone-scaled stick (dead zone 0.25). The knob stays at 0.5 (10 / 20), so the voice offset stays 0.
        let dz = 0.25f32;
        for i in 0..20 {
            // -0.95 .. 0.95 in steps of 0.1, exact in f32 (the dead-zone edge 0.25 is hit exactly, at i = 12).
            let x = (i as f32 - 9.5) / 10.0;
            let mut st = PitchSliderState { pitch_amount: 0.0, voice_pitch_offset: 0.0, pitch_changed: false, pitch_changed_cooldown: 0 };
            set_pitch_slider_gamepad(&mut st, true, dz, x);
            if x.abs() <= dz {
                assert_eq!(st.pitch_amount, 0.0, "x = {x}");
                assert!(!st.pitch_changed, "x = {x}");
            } else {
                let t = (x.abs() - dz) / (1.0 - dz);
                let expected = 2.0 * (0.35 / 60.0) * t * x.signum();
                assert!((st.pitch_amount - expected).abs() < 1e-5, "x = {x}: {} vs {expected}", st.pitch_amount);
                assert!(st.pitch_changed && st.pitch_changed_cooldown == 3, "x = {x}");
            }
            assert_eq!(st.voice_pitch_offset, 0.0, "x = {x}");
        }
        // Hand value: x = 0.95 gives t = 0.7 / 0.75 = 0.93333; pitch = 2 * 0.0058333 * 0.93333 = 0.0108889.
        let mut st = PitchSliderState { pitch_amount: 0.0, voice_pitch_offset: 0.0, pitch_changed: false, pitch_changed_cooldown: 0 };
        set_pitch_slider_gamepad(&mut st, true, dz, 0.95);
        assert!((st.pitch_amount - 0.0108889).abs() < 1e-6);
        // Not using the gamepad: nothing moves.
        let mut off = PitchSliderState { pitch_amount: 0.3, voice_pitch_offset: 0.2, pitch_changed: false, pitch_changed_cooldown: 0 };
        set_pitch_slider_gamepad(&mut off, false, dz, 1.0);
        assert_eq!(off.pitch_amount, 0.3);
        assert_eq!(off.voice_pitch_offset, 0.2);
    }

    #[test]
    fn hsl_scaled_colours_hand_values() {
        // Black: l' = 0.15, saturation 0: 0.15 * 255 = 38.25 -> 38.
        assert_eq!(scaled_hsl_to_rgb(0.0, 0.0, 0.0), [38, 38, 38, 255]);
        // Red at l = 0.5: l' = 0.575; q = 1, p = 0.15; r = q, g = b = p.
        assert_eq!(scaled_hsl_to_rgb(0.0, 1.0, 0.5), [255, 38, 38, 255]);
        // Green hue 1/3.
        assert_eq!(scaled_hsl_to_rgb(1.0 / 3.0, 1.0, 0.5), [38, 255, 38, 255]);
    }

    #[test]
    fn hsl_from_rgb_hand_values_and_round_trip() {
        let red = rgb_to_scaled_hsl([255, 0, 0, 255]);
        assert_eq!(red[0], 0.0);
        assert_eq!(red[1], 1.0);
        assert!((red[2] - 0.35 / 0.85).abs() < 1e-6); // (0.5 - 0.15) / 0.85
        assert_eq!(rgb_to_scaled_hsl([0, 0, 0, 255]), [0.0, 0.0, 0.0]); // clamped
        assert_eq!(rgb_to_scaled_hsl([255, 255, 255, 255]), [0.0, 0.0, 1.0]);
        // Round trip of the red through the scaled helpers.
        assert_eq!(scaled_hsl_to_rgb(red[0], red[1], red[2]), [255, 0, 0, 255]);
    }

    #[test]
    fn hsl_slider_stick_moves_the_right_component_and_clamps() {
        let hsl = [0.5, 0.5, 0.5];
        // Inside the dead zone: unchanged.
        assert_eq!(update_hsl_slider(HslSliderId::Hue, hsl, 0.25, 0.0), hsl);
        // Full stick: + (0.35 / 60) * 1 = 0.0058333 on the chosen component only.
        let up = update_hsl_slider(HslSliderId::Saturation, hsl, 0.25, 1.0);
        assert!((up[1] - 0.5058333).abs() < 1e-6);
        assert_eq!((up[0], up[2]), (0.5, 0.5));
        // Clamped to 1.
        let top = update_hsl_slider(HslSliderId::Luminance, [0.0, 0.0, 0.999], 0.25, 1.0);
        assert_eq!(top[2], 1.0);
    }
}

#[cfg(test)]
fn ctx_at(current: i32) -> PointCtx {
    PointCtx { current_point: current, ..crate::gamepad_helper::fixture::ctx() }
}
