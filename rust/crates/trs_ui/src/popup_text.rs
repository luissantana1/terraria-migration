//! The item popup texts (plan 70, 8g9b): `GameContent/UI/UIPopupText.cs` (135: one popup's fade, position, lifetime and the
//! overlap push) and `GameContent/UI/UIPopupTextManager.cs` (218: the 20 slots, `NewText`, `UpdateItemText`, `ClearAll` and
//! `DrawItemTextPopups`), with the request `UIAdvancedPopupRequest.cs` and the enums `UIPopupTextContext` and
//! `UIPopupTextAlignment`.
//!
//! The state is [`PopupTextManager`] (client-kept, as vanilla keeps the manager on `Main`). It is not in the snapshot and the
//! simulation never reads it. The font measure is a caller input (`MeasureString` of `FontAssets.MouseText`, see
//! [`measure_mouse_text`]); the draw is a list of [`PopupDraw`] records (the `DrawString` calls, in call order), and
//! [`draw_popup_texts`] puts them on the sprite batch.
//!
//! Caller inputs: `Main.showItemText`, the dedicated-server gate (`Main.netMode == 2`), `Main.bottomWorld` (a double),
//! `Main.GlobalTimeWrappedHourly` (the hue of the special seed popup), and the request. Nothing is written to the sim.
//!
//! Vanilla's constructor leaves the 20 slots `null`; `ClearAll` fills them. The port starts with 20 default slots, the state
//! `ClearAll` leaves (no path reads a null slot in vanilla).
//!
//! Not built (named, see the status in plan 70): `UIPopupText.Update` reads `manager.numActive` as it was at the end of the last
//! `UpdateItemText` (vanilla sets it after the loop; the port does the same). The draw's `texture2D` branch is dead code in
//! vanilla (`texture2D` is always `null`), and `Utils.EaseOutCirc` in the draw has no effect (its result is dropped); neither is
//! ported. `UIPopupText.rotation` is always 0 (`ResetText`), so [`draw_popup_texts`] does not take a rotation.

use trs_present::dust::Vec2;
use trs_present::npc_draw::hsl_to_rgb;
use trs_render::ui::{UiBatch, UiError};

use crate::draw::color_mul;
use crate::textdraw::{draw_string, measure, FontId, TextFonts};

/// `UIPopupTextManager.maxItemText`: the number of popup slots.
pub const MAX_ITEM_TEXT: usize = 20;
/// `UIPopupText.activeTime` (a public static that vanilla never assigns, so the default of 60 is the value).
pub const ACTIVE_TIME: i32 = 60;

/// `UIPopupTextContext`. The one value is the special seed popup, which is drawn lit (the hue cycle) and at half scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupTextContext {
    #[default]
    SpecialSeed,
}

/// `UIPopupTextAlignment`, in vanilla's order (the enum's integer value drives the offsets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupTextAlignment {
    TopLeft = 0,
    TopCentre = 1,
    TopRight = 2,
    MidLeft = 3,
    MidCentre = 4,
    MidRight = 5,
    BottomLeft = 6,
    BottomCentre = 7,
    BottomRight = 8,
}

/// `UIAdvancedPopupRequest`: what a caller asks for. `position` is the anchor point before the alignment offsets.
#[derive(Clone, Debug, PartialEq)]
pub struct AdvancedPopupRequest {
    pub context: PopupTextContext,
    pub alignment: PopupTextAlignment,
    pub text: String,
    pub color: [u8; 4],
    pub duration_in_frames: i32,
    pub position: Vec2,
    pub velocity: Vec2,
}

/// `UIPopupText`: one popup slot. `Default` is `new UIPopupText()` (scale 1, `alphaDir` 1, the rest zero or default).
#[derive(Clone, Debug, PartialEq)]
pub struct UiPopupText {
    pub position: Vec2,
    pub velocity: Vec2,
    pub alpha: f32,
    pub alpha_dir: i32,
    pub name: String,
    pub display_text: String,
    pub scale: f32,
    pub rotation: f32,
    pub color: [u8; 4],
    pub active: bool,
    pub life_time: i32,
    pub frames_since_spawn: i32,
    pub context: PopupTextContext,
}

impl Default for UiPopupText {
    fn default() -> Self {
        UiPopupText {
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            alpha: 0.0,
            alpha_dir: 1,
            name: String::new(),
            display_text: String::new(),
            scale: 1.0,
            rotation: 0.0,
            color: [0, 0, 0, 0],
            active: false,
            life_time: 0,
            frames_since_spawn: 0,
            context: PopupTextContext::default(),
        }
    }
}

/// `UIPopupText.TargetScale` (always 1).
pub const TARGET_SCALE: f32 = 1.0;

/// The font measure, `FontAssets.MouseText.Value.MeasureString(text)`: width and height in pixels. A caller input.
pub type Measure<'a> = &'a dyn Fn(&str) -> [f32; 2];

/// `Rectangle` (XNA): `x`, `y`, `width`, `height` in ints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// `Rectangle.Intersects` (XNA): strict on every side, so touching rectangles do not intersect.
pub(crate) fn intersects(a: Rect, b: Rect) -> bool {
    b.x < a.x + a.width && a.x < b.x + b.width && b.y < a.y + a.height && a.y < b.y + b.height
}

/// `new Rectangle((int)(p.X - h.X / 2f), (int)(p.Y - h.Y / 2f), (int)h.X, (int)h.Y)`: the C# float-to-int casts truncate.
pub(crate) fn hit_rect(p: Vec2, h: Vec2) -> Rect {
    Rect { x: (p.x - h.x / 2.0) as i32, y: (p.y - h.y / 2.0) as i32, width: h.x as i32, height: h.y as i32 }
}

impl UiPopupText {
    /// `UIPopupText.GetTextHitbox()`: the measured text times the scale, with the height at 0.8 of it.
    pub fn text_hitbox(&self, measure: Measure) -> Vec2 {
        let m = measure(&self.display_text);
        let mut r = Vec2::new(m[0] * self.scale, m[1] * self.scale);
        r.y *= 0.8;
        r
    }
}

/// `UIPopupTextManager.ResetText`: a fresh fade-in at scale 0.
fn reset_text(text: &mut UiPopupText) {
    text.scale = 0.0;
    text.rotation = 0.0;
    text.alpha = 1.0;
    text.alpha_dir = -1;
    text.frames_since_spawn = 0;
}

/// One `DrawString` call of `DrawItemTextPopups`, in call order.
#[derive(Clone, Debug, PartialEq)]
pub struct PopupDraw {
    pub text: String,
    /// The `DrawString` position (already offset by the origin, as vanilla passes it).
    pub position: [f32; 2],
    pub color: [u8; 4],
    pub rotation: f32,
    pub origin: [f32; 2],
    pub scale: f32,
}

/// `UIPopupTextManager`: the 20 slots and the count of the last `UpdateItemText`.
#[derive(Clone, Debug, PartialEq)]
pub struct PopupTextManager {
    pub popup_text: Vec<UiPopupText>,
    pub num_active: i32,
}

impl Default for PopupTextManager {
    fn default() -> Self {
        let mut m = PopupTextManager { popup_text: Vec::new(), num_active: 0 };
        m.clear_all();
        m
    }
}

impl PopupTextManager {
    /// `ClearAll`: every slot is a fresh popup, and the count is 0.
    pub fn clear_all(&mut self) {
        self.popup_text = (0..MAX_ITEM_TEXT).map(|_| UiPopupText::default()).collect();
        self.num_active = 0;
    }

    /// `FindNextItemTextSlot`: the first inactive slot; when all are active, the slot whose popup is the highest (the
    /// smallest `position.Y`) and above `bottom_world`. `None` when no slot qualifies (vanilla's -1).
    fn find_next_item_text_slot(&self, bottom_world: f64) -> Option<usize> {
        let mut num = None;
        for i in 0..MAX_ITEM_TEXT {
            if !self.popup_text[i].active {
                num = Some(i);
                break;
            }
        }
        if num.is_none() {
            let mut num2 = bottom_world;
            for j in 0..MAX_ITEM_TEXT {
                if num2 > f64::from(self.popup_text[j].position.y) {
                    num = Some(j);
                    num2 = f64::from(self.popup_text[j].position.y);
                }
            }
        }
        num
    }

    /// `NewText(UIAdvancedPopupRequest)`. Returns the slot used, or `None` (vanilla's -1) when the gates close it or no slot
    /// qualifies. `show_item_text` is `Main.showItemText`; `dedicated_server` is `Main.netMode == 2`.
    pub fn new_text(&mut self, request: &AdvancedPopupRequest, show_item_text: bool, dedicated_server: bool, bottom_world: f64, measure: Measure) -> Option<usize> {
        if !show_item_text || dedicated_server {
            return None;
        }
        let num = self.find_next_item_text_slot(bottom_world)?;
        let vector = measure(&request.text);
        let text = &mut self.popup_text[num];
        reset_text(text);
        text.active = true;
        text.position = request.position;
        let a = request.alignment as i32;
        if a >= PopupTextAlignment::BottomLeft as i32 {
            text.position.y -= vector[1];
        } else if a >= PopupTextAlignment::MidLeft as i32 {
            text.position.y -= vector[1] / 2.0;
        }
        match a % 3 {
            1 => text.position.x -= vector[0] / 2.0,
            2 => text.position.x -= vector[0],
            _ => {}
        }
        text.name = request.text.clone();
        text.velocity = request.velocity;
        text.life_time = request.duration_in_frames;
        text.context = request.context;
        text.color = request.color;
        // PrepareDisplayText
        text.display_text = text.name.clone();
        Some(num)
    }

    /// `UIPopupText.Update(whoAmI, manager)` for the slot `who`: the fade (alpha between 0.7 and 1), the overlap push against the
    /// active popups in every slot (the lower popup pushes the higher one and both get a longer life), the gravity and the
    /// drag of the velocity, and the lifetime and scale-out. The count it reads is `num_active` as it was at the end of the last
    /// `update_item_text`.
    fn update_popup(&mut self, who: usize, measure: Measure) {
        if !self.popup_text[who].active {
            return;
        }
        let manager_num_active = self.num_active;
        self.popup_text[who].frames_since_spawn += 1;
        let target = TARGET_SCALE;
        {
            let p = &mut self.popup_text[who];
            p.alpha += p.alpha_dir as f32 * 0.01;
            if f64::from(p.alpha) <= 0.7 {
                p.alpha = 0.7;
                p.alpha_dir = 1;
            }
            if p.alpha >= 1.0 {
                p.alpha = 1.0;
                p.alpha_dir = -1;
            }
        }
        let mut flag = false;
        let hit = self.popup_text[who].text_hitbox(measure);
        let pos = self.popup_text[who].position;
        let rect = hit_rect(pos, hit);
        for i in 0..MAX_ITEM_TEXT {
            if !self.popup_text[i].active || i == who {
                continue;
            }
            let other_pos = self.popup_text[i].position;
            let other_rect = hit_rect(other_pos, self.popup_text[i].text_hitbox(measure));
            if intersects(rect, other_rect) && (pos.y < other_pos.y || (pos.y == other_pos.y && who < i)) {
                flag = true;
                let num = manager_num_active.min(3);
                self.popup_text[i].life_time = ACTIVE_TIME + 15 * num;
                self.popup_text[who].life_time = ACTIVE_TIME + 15 * num;
            }
        }
        let p = &mut self.popup_text[who];
        if !flag {
            // `context != SpecialSeed` is always false with the one context value; kept as vanilla writes it.
            if p.context != PopupTextContext::SpecialSeed || (p.scale != target && p.life_time > 0) {
                p.velocity.y *= 0.86;
                if p.scale == target {
                    p.velocity.y *= 0.4;
                }
            }
        } else if p.velocity.y > -6.0 {
            p.velocity.y -= 0.2;
        } else {
            p.velocity.y *= 0.86;
        }
        p.velocity.x *= 0.93;
        p.position += p.velocity;
        p.life_time -= 1;
        if p.life_time <= 0 {
            p.scale -= 0.03 * target;
            if f64::from(p.scale) < 0.1 * f64::from(target) {
                p.active = false;
            }
            p.life_time = 0;
            return;
        }
        if p.scale < target {
            p.scale += 0.1 * target;
        }
        if p.scale > target {
            p.scale = target;
        }
    }

    /// `UpdateItemText`: every active slot in order, then the count of active slots (set after the loop).
    pub fn update_item_text(&mut self, measure: Measure) {
        let mut num = 0;
        for i in 0..MAX_ITEM_TEXT {
            if self.popup_text[i].active {
                num += 1;
                self.update_popup(i, measure);
            }
        }
        self.num_active = num;
    }

    /// `DrawItemTextPopups(scaleTarget)` as records. For each active popup, in slot order: four dark outline offsets (black
    /// with the popup's alpha, or, for the special seed, a lit outline of two strings each) and then the text in its colour.
    /// `global_time_wrapped_hourly` is `Main.GlobalTimeWrappedHourly`; `scale_target` is the caller's `scaleTarget`.
    pub fn draw_records(&self, scale_target: f32, global_time_wrapped_hourly: f32, measure: Measure) -> Vec<PopupDraw> {
        let mut out = Vec::new();
        for p in &self.popup_text {
            if !p.active {
                continue;
            }
            let vector = measure(&p.display_text);
            let origin = [vector[0] * 0.5, vector[1] * 0.5];
            let mut num = scale_target;
            let num2 = p.scale / num;
            let num3 = (255.0 - 255.0 * num2) as i32;
            let num8 = num3 as f32 / 255.0;
            let is_seed = p.context == PopupTextContext::SpecialSeed;
            let mut color: [u8; 4] = [0, 0, 0, 255];
            let mut num6 = 1.0f32;
            if is_seed {
                let hue = global_time_wrapped_hourly * 0.6 % 1.0;
                color = color_mul(hsl_to_rgb(hue, 1.0, 0.6), 0.6);
                num *= 0.5;
                num6 = 0.8;
            }
            for j in 0..5 {
                let mut color2 = color;
                let mut num9 = 0.0f32;
                let mut num10 = 0.0f32;
                match j {
                    0 => num9 -= num * 2.0,
                    1 => num9 += num * 2.0,
                    2 => num10 -= num * 2.0,
                    3 => num10 += num * 2.0,
                    _ => color2 = color_mul(color_mul(color_mul(p.color, num2), p.alpha), num6),
                }
                let mut num5 = 0.0f32;
                if j < 4 {
                    num5 = f32::from(p.color[3]) * num2 * p.alpha;
                    color2 = [0, 0, 0, (num5 as i32).clamp(0, 255) as u8];
                }
                if is_seed && j < 4 {
                    num9 *= 1.3 + 1.3 * num8;
                    num10 *= 1.3 + 1.3 * num8;
                }
                let base = [p.position.x + num9 + origin[0], p.position.y + num10 + origin[1]];
                if is_seed && j < 4 {
                    let mut color3 = color;
                    let t = (num5 / 255.0).clamp(0.0, 1.0);
                    color3[3] = (60.0 + (127.0 - 60.0) * t) as u8;
                    out.push(PopupDraw { text: p.display_text.clone(), position: base, color: lerp_u8(color2, color3, 0.5), rotation: p.rotation, origin, scale: p.scale });
                    out.push(PopupDraw { text: p.display_text.clone(), position: base, color: color3, rotation: p.rotation, origin, scale: p.scale });
                } else {
                    out.push(PopupDraw { text: p.display_text.clone(), position: base, color: color2, rotation: p.rotation, origin, scale: p.scale });
                }
            }
        }
        out
    }
}

/// `Color.Lerp(a, b, amount)` (XNA): `amount` clamped to 0..1, each channel `(int)(a + (b - a) * amount)`.
pub(crate) fn lerp_u8(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let t = amount.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as i32;
    [ch(a[0], b[0]) as u8, ch(a[1], b[1]) as u8, ch(a[2], b[2]) as u8, ch(a[3], b[3]) as u8]
}

/// The mouse-text measure of the loaded fonts (`FontAssets.MouseText.Value.MeasureString`), for the driver's `Measure` argument.
pub fn measure_mouse_text(fonts: &TextFonts, text: &str) -> [f32; 2] {
    let units: Vec<u16> = text.encode_utf16().collect();
    measure(fonts, FontId::MouseText, &units)
}

/// Puts the draw records on the batch: one `DrawString` of `FontAssets.MouseText` per record, in order. Vanilla's text has no
/// colour tags, so the raw string is drawn (`DrawString`, not the tag parser). The rotation is always 0 in vanilla.
pub fn draw_popup_texts(batch: &mut UiBatch, fonts: &TextFonts, draws: &[PopupDraw]) -> Result<(), UiError> {
    for d in draws {
        let units: Vec<u16> = d.text.encode_utf16().collect();
        draw_string(batch, fonts, FontId::MouseText, &units, d.position, d.color, d.origin, [d.scale, d.scale])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixed font: 6 px a character, 10 px high.
    fn measure_fixed(s: &str) -> [f32; 2] {
        [s.chars().count() as f32 * 6.0, 10.0]
    }

    fn request(text: &str, alignment: PopupTextAlignment, position: Vec2, duration: i32) -> AdvancedPopupRequest {
        AdvancedPopupRequest {
            context: PopupTextContext::default(),
            alignment,
            text: text.to_string(),
            color: [255, 200, 100, 255],
            duration_in_frames: duration,
            position,
            velocity: Vec2::ZERO,
        }
    }

    #[test]
    fn alignment_offsets_follow_the_enum_order() {
        // "Hello" is 30 px wide and 10 px high in the fixed font.
        let at = Vec2::new(100.0, 200.0);
        let mut m = PopupTextManager::default();
        let cases = [
            (PopupTextAlignment::TopLeft, [100.0, 200.0]),
            (PopupTextAlignment::TopCentre, [85.0, 200.0]),
            (PopupTextAlignment::TopRight, [70.0, 200.0]),
            (PopupTextAlignment::MidLeft, [100.0, 195.0]),
            (PopupTextAlignment::MidRight, [70.0, 195.0]),
            (PopupTextAlignment::BottomCentre, [85.0, 190.0]),
            (PopupTextAlignment::BottomRight, [70.0, 190.0]),
        ];
        for (align, want) in cases {
            let mut m2 = PopupTextManager::default();
            let slot = m2.new_text(&request("Hello", align, at, 60), true, false, 10_000.0, &measure_fixed).unwrap();
            assert_eq!(slot, 0);
            assert_eq!([m2.popup_text[0].position.x, m2.popup_text[0].position.y], want, "{align:?}");
            assert_eq!(m2.popup_text[0].display_text, "Hello");
            assert_eq!(m2.popup_text[0].scale, 0.0, "a new popup starts at scale 0");
            assert_eq!(m2.popup_text[0].alpha_dir, -1);
        }
        assert_eq!(m.popup_text.len(), MAX_ITEM_TEXT);
        m.clear_all();
        assert!(m.popup_text.iter().all(|p| !p.active));
    }

    #[test]
    fn the_gates_and_the_full_pool_decide_the_slot() {
        let mut m = PopupTextManager::default();
        let req = request("x", PopupTextAlignment::TopLeft, Vec2::new(10.0, 10.0), 60);
        assert_eq!(m.new_text(&req, false, false, 1e9, &measure_fixed), None, "showItemText off");
        assert_eq!(m.new_text(&req, true, true, 1e9, &measure_fixed), None, "dedicated server");
        // All 20 slots active at y 100, bottom_world 50: no slot is above the bottom, so none is taken.
        for p in m.popup_text.iter_mut() {
            p.active = true;
            p.position = Vec2::new(0.0, 100.0);
        }
        assert_eq!(m.new_text(&req, true, false, 50.0, &measure_fixed), None);
        // bottom_world 150: every slot is above it, and the first slot with the smallest y (all 100) is taken: slot 0.
        assert_eq!(m.new_text(&req, true, false, 150.0, &measure_fixed), Some(0));
    }

    #[test]
    fn a_full_pool_replaces_the_highest_popup_above_the_bottom() {
        let mut m = PopupTextManager::default();
        for (i, p) in m.popup_text.iter_mut().enumerate() {
            p.active = true;
            p.position = Vec2::new(0.0, 300.0 - i as f32 * 10.0); // slot 19 is the smallest y (110)
        }
        let req = request("n", PopupTextAlignment::TopLeft, Vec2::new(500.0, 500.0), 60);
        // bottom 1000: the smallest y is slot 19's 110, and each later one is below it, so 19 is taken.
        assert_eq!(m.new_text(&req, true, false, 1000.0, &measure_fixed), Some(19));
    }

    #[test]
    fn the_fade_pulses_between_0_7_and_1() {
        let mut m = PopupTextManager::default();
        m.new_text(&request("a", PopupTextAlignment::TopLeft, Vec2::new(0.0, 0.0), 1000), true, false, 1e9, &measure_fixed);
        m.popup_text[0].alpha = 1.0;
        m.popup_text[0].alpha_dir = -1;
        for _ in 0..31 {
            m.update_item_text(&measure_fixed);
        }
        let p = &m.popup_text[0];
        assert_eq!(p.alpha_dir, 1, "the fade turns at 0.7");
        assert!((p.alpha - 0.7).abs() < 1e-6 || p.alpha > 0.7, "alpha {} is at or above 0.7", p.alpha);
        for _ in 0..40 {
            m.update_item_text(&measure_fixed);
        }
        assert!(m.popup_text[0].alpha <= 1.0 && m.popup_text[0].alpha >= 0.7 - 1e-6);
    }

    #[test]
    fn scale_grows_to_one_then_the_popup_fades_out_after_its_life() {
        let mut m = PopupTextManager::default();
        m.new_text(&request("a", PopupTextAlignment::TopLeft, Vec2::new(0.0, 0.0), 60), true, false, 1e9, &measure_fixed);
        m.update_item_text(&measure_fixed);
        assert!((m.popup_text[0].scale - 0.1).abs() < 1e-6, "one frame: 0.1, got {}", m.popup_text[0].scale);
        for _ in 0..9 {
            m.update_item_text(&measure_fixed);
        }
        assert_eq!(m.popup_text[0].scale, 1.0, "clamped to the target");
        assert_eq!(m.popup_text[0].life_time, 60 - 10);
        for _ in 0..50 {
            m.update_item_text(&measure_fixed);
        }
        assert_eq!(m.popup_text[0].life_time, 0, "the life ran out");
        assert!(m.popup_text[0].active, "still shown while it scales out");
        for _ in 0..40 {
            m.update_item_text(&measure_fixed);
        }
        assert!(!m.popup_text[0].active, "deactivated below 0.1 of the target");
    }

    #[test]
    fn an_overlapping_popup_above_is_pushed_and_both_lives_grow() {
        let mut m = PopupTextManager::default();
        m.popup_text[0] = UiPopupText { active: true, position: Vec2::new(100.0, 100.0), display_text: "AB".into(), ..Default::default() };
        m.popup_text[1] = UiPopupText { active: true, position: Vec2::new(100.0, 102.0), display_text: "CD".into(), ..Default::default() };
        m.popup_text[0].life_time = 200;
        m.popup_text[1].life_time = 200;
        m.num_active = 2;
        m.update_item_text(&measure_fixed);
        // Popup 0 is above popup 1 (smaller y) and the boxes meet: it gets 60 + 15 * min(2, 3) = 90, then its own frame takes 1.
        assert_eq!(m.popup_text[0].life_time, 89);
        assert_eq!(m.popup_text[1].life_time, 89);
        // The stale count: the push used `num_active` 2, not the 2 just counted (it stays 2 here); with 5 it is capped at 3.
        assert_eq!(m.num_active, 2);
    }

    // The enum has one value (`SpecialSeed`, the C# default 0), and pristine never calls `NewText`, so every popup is drawn with
    // the seed's look. The non-seed branches of the C# draw are unreachable and are not tested.

    #[test]
    fn a_full_scale_seed_popup_is_a_lit_outline_then_the_dimmed_text() {
        let mut m = PopupTextManager::default();
        m.popup_text[0] = UiPopupText { active: true, position: Vec2::new(100.0, 50.0), display_text: "Hi".into(), color: [255, 200, 100, 255], scale: 1.0, alpha: 1.0, ..Default::default() };
        let d = m.draw_records(1.0, 0.0, &measure_fixed);
        assert_eq!(d.len(), 9);
        // origin (6, 5); num is halved to 0.5, so the offsets are 1 * 1.3 = 1.3 (num8 = 0 at full scale).
        assert_eq!(d[0].position, [104.7, 55.0]);
        // Two records per seed side: index 2 is side 1 (x + 1.3), index 4 is side 2 (y - 1.3).
        assert_eq!(d[2].position, [107.3, 55.0]);
        assert_eq!(d[4].position, [106.0, 53.7]);
        // The lit colour at GlobalTimeWrappedHourly 0 is hsl(0, 1, 0.6) = (255, 51, 51), times 0.6 (truncated) = (153, 30, 30).
        // Outline: black at alpha 255, lerped half way to the lit colour at alpha 127: (76, 15, 15, 191); then the lit colour.
        assert_eq!(d[0].color, [76, 15, 15, 191]);
        assert_eq!(d[1].color, [153, 30, 30, 127]);
        // The text: the popup colour times num2 1, alpha 1 and the seed's 0.8: (204, 160, 80, 204).
        assert_eq!(d[8].color, [204, 160, 80, 204]);
        assert_eq!(d[8].position, [106.0, 55.0]);
        assert_eq!(d[8].origin, [6.0, 5.0]);
    }

    #[test]
    fn a_half_scaled_seed_popup_fades_the_outline_by_its_scale() {
        // scale 0.5 against target 1: num2 = 0.5, num3 = (int)(255 - 127.5) = 127, num5 = 255 * 0.5 * 1 = 127.5 (outline alpha 127).
        let mut m = PopupTextManager::default();
        m.popup_text[0] = UiPopupText { active: true, position: Vec2::new(0.0, 0.0), display_text: "Hi".into(), color: [255, 200, 100, 255], scale: 0.5, alpha: 1.0, ..Default::default() };
        let d = m.draw_records(1.0, 0.0, &measure_fixed);
        // lerp((0,0,0,127), (153,30,30,93), 0.5) = (76, 15, 15, 110); the second string has alpha (60 + 67 * 0.5) = 93.
        assert_eq!(d[0].color, [76, 15, 15, 110]);
        assert_eq!(d[1].color, [153, 30, 30, 93]);
        // The text: (255, 200, 100) * 0.5 = (127, 100, 50), alpha 127, then * 1 and * 0.8: (101, 80, 40, 101).
        assert_eq!(d[8].color, [101, 80, 40, 101]);
    }

    #[test]
    fn the_special_seed_draws_two_strings_per_outline_side_and_the_pulse_alpha() {
        let mut m = PopupTextManager::default();
        m.popup_text[0] = UiPopupText {
            active: true,
            position: Vec2::new(100.0, 50.0),
            display_text: "Hi".into(),
            color: [255, 200, 100, 255],
            scale: 1.0,
            alpha: 1.0,
            context: PopupTextContext::SpecialSeed,
            ..Default::default()
        };
        let d = m.draw_records(1.0, 0.0, &measure_fixed);
        // Four outline sides with two strings each, then the text: 9 records.
        assert_eq!(d.len(), 9);
        // The seed halves the target scale for the offsets: num = 0.5, offset 1 times (1.3 + 1.3 * 0) = 1.3.
        assert!((d[0].position[0] - (100.0 - 1.3 + 6.0)).abs() < 1e-4, "got {}", d[0].position[0]);
        // The second string of a side is the lit colour with alpha (byte)(60 + 67 * 255/255) = 127.
        assert_eq!(d[1].color[3], 127);
    }

    #[test]
    fn inactive_slots_draw_nothing_and_two_active_seed_popups_draw_eighteen() {
        let mut m = PopupTextManager::default();
        m.popup_text[3] = UiPopupText { active: true, display_text: "A".into(), position: Vec2::new(0.0, 0.0), scale: 1.0, alpha: 1.0, ..Default::default() };
        m.popup_text[7] = UiPopupText { active: true, display_text: "B".into(), position: Vec2::new(40.0, 0.0), scale: 1.0, alpha: 1.0, ..Default::default() };
        m.popup_text[9] = UiPopupText { active: false, display_text: "C".into(), ..Default::default() };
        let d = m.draw_records(1.0, 0.0, &measure_fixed);
        // Nine strings per seed popup (four sides of two, then the text), in slot order.
        assert_eq!(d.len(), 18);
        assert_eq!(d[0].text, "A");
        assert_eq!(d[9].text, "B");
        assert!(d.iter().all(|r| r.text == "A" || r.text == "B"));
    }

    #[test]
    fn the_hitbox_uses_the_scale_and_0_8_height() {
        let p = UiPopupText { display_text: "Hello".into(), scale: 0.5, ..Default::default() };
        let h = p.text_hitbox(&measure_fixed);
        assert_eq!((h.x, h.y), (15.0, 4.0));
    }
}
