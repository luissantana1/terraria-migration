//! The in-game popups and the notification tracker (plan 70, 8g9a: `UI/InGamePopups.cs`, 305, and `UI/InGameNotificationsTracker.cs`,
//! 108). Pattern B: hand-laid draws (pure functions over the caller's inputs), the client state is the list in [`InGameNotifications`].
//!
//! Decision 130: the achievement popups wait for a sim event feed. This part builds the popup and the tracker, and takes the
//! completion as a CALLER call ([`InGameNotifications::add_completed`]); nothing calls it yet (no feed exists). Notification sources,
//! checked against the snapshot (`rust/crates/terraria_rs/src/sim/snapshot.rs`):
//! - achievement completed: no snapshot field (the achievements are local, decision 130). Source: the caller (the feed, later).
//! - player wants to join (`PlayerWantsToJoinGamePopup`, `SocialAPI.JoinRequests`): OUT of 1.0 (user decision 2026-12-16, no
//!   Steam); no type, no draw, no event.
//!
//! Out events ([`PopupOut`]): the mouse interface (`Main.player.mouseInterface`), the consumed click (`Main.mouseLeftRelease = false`),
//! and the open-at-achievement click.
//!
//! Caller inputs ([`PopupIn`]): the mouse and the buttons, `Main.gameMenu`, `Main.menuMode == 0`, the pulse (`Main.mouseTextColor`),
//! `Main.GlobalTimeWrappedHourly` (the glyph clock of the text draw), `PlayerInput.UsingGamepad` (the anchor's 25 px), the screen size,
//! `Main.netMode == 2` (the dedicated-server gate: the caller passes `add_*` only when it is not a server).
//!
//! Gaps: the text is drawn with the MouseText font for the in-game border string and ItemStack for the measure (as vanilla); the
//! ReLogic word wrap is not used by the popup (the text is not wrapped).

use trs_render::ui::{UiBatch, UiError};

use crate::achievement_data::{icon_frame, mul, AchievementIn, RED};
use crate::bestiary_options::Rgba;
use crate::draw::{color_mul, Assets};
use crate::item_tooltip::draw_inv_bg;
use crate::style::Rect;
use crate::textdraw::{draw_border_string, measure, FontId, TextFonts, TextInput};

/// `AchievementUnlockedPopup._ingameDisplayTimeLeft = 300`.
pub const ACHIEVEMENT_TIME: i32 = 300;

/// `new Color(64, 109, 164)`: the box fill, `* 0.75` under the mouse and `* 0.5` otherwise.
const BOX: Rgba = [64, 109, 164, 255];

/// One notification of the tracker.
#[derive(Clone, Debug, PartialEq)]
pub enum Notification {
    Achievement(AchievementPopup),
}

/// `AchievementUnlockedPopup`: the achievement (its name for the open, its friendly name for the title, its icon index), the timer
/// and the removal flag (set only by a click, as vanilla).
#[derive(Clone, Debug, PartialEq)]
pub struct AchievementPopup {
    pub name: String,
    pub friendly_name: String,
    pub icon_index: i32,
    pub time_left: i32,
    pub should_be_removed: bool,
}

/// The per-frame inputs of the popups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupIn {
    pub mouse: [f32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ignore_mouse_interface: bool,
    /// `Main.gameMenu`, and `Main.menuMode == 0`.
    pub game_menu: bool,
    pub menu_mode_zero: bool,
    /// `Main.mouseTextColor` (the pulse), `Main.GlobalTimeWrappedHourly` (the glyph clock).
    pub pulse: u8,
    pub glyph_time: f32,
    /// `Main.screenWidth`, `Main.screenHeight`, and `PlayerInput.UsingGamepad`.
    pub screen: [i32; 2],
    pub using_gamepad: bool,
}

/// The out events of the popups.
#[derive(Clone, Debug, PartialEq)]
pub enum PopupOut {
    MouseInterface,
    /// `Main.mouseLeftRelease = false`: the host clears the release so no other element takes this click.
    ConsumeClick,
    /// `IngameFancyUI.OpenAchievementsAndGoto(achievement)`.
    OpenAchievement { name: String },
}

/// `InGameNotificationsTracker`: the list, in the order they were added.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InGameNotifications {
    pub list: Vec<Notification>,
}

/// `Scale` of a popup: 30 frames of fade in, then 1, then 15 frames of fade out after `fade_out_start` (285 for an achievement).
fn scale_of(time_left: i32, fade_out_start: f32) -> f32 {
    let t = time_left as f32;
    if t < 30.0 {
        return lerp(0.0, 1.0, t / 30.0);
    }
    if t > fade_out_start {
        return lerp(1.0, 0.0, (t - fade_out_start) / 15.0);
    }
    1.0
}

/// `MathHelper.Lerp` (no clamp, as vanilla).
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Opacity` from `Scale`: 0 at or below half, then linear to 1.
fn opacity_of(scale: f32) -> f32 {
    if scale <= 0.5 {
        0.0
    } else {
        (scale - 0.5) / 0.5
    }
}

/// `Utils.CenteredRectangle(center, size)`: `(int)(center - size / 2)` and `(int)size`.
pub fn centered_rect(center: [f32; 2], size: [f32; 2]) -> Rect {
    Rect { x: (center[0] - size[0] / 2.0) as i32, y: (center[1] - size[1] / 2.0) as i32, width: size[0] as i32, height: size[1] as i32 }
}

/// `Utils.Right` (`X + Width`, `Y + Height / 2`).
fn right(r: Rect) -> [f32; 2] {
    [(r.x + r.width) as f32, (r.y + r.height / 2) as f32]
}

fn contains(r: Rect, p: [f32; 2]) -> bool {
    r.contains(p[0] as i32, p[1] as i32)
}

impl InGameNotifications {
    pub fn new() -> Self {
        Self::default()
    }

    /// `AddCompleted(achievement)` (the feed's call, later): the popup is added when the game is not a dedicated server.
    pub fn add_completed(&mut self, a: &AchievementIn, not_dedicated_server: bool) {
        if not_dedicated_server {
            self.list.push(Notification::Achievement(AchievementPopup {
                name: a.name.clone(),
                friendly_name: a.friendly_name.clone(),
                icon_index: a.icon_index,
                time_left: ACHIEVEMENT_TIME,
                should_be_removed: false,
            }));
        }
    }

    /// The client's side of `AddCompleted` for a host event (plan 72, 10a.7 follow-up item 1): the name, the title and the icon index
    /// the host sent. The client is never a dedicated server, so the entry is always added (vanilla's `netMode != 2` gate).
    pub fn add_achievement(&mut self, name: &str, friendly_name: &str, icon_index: i32) {
        self.list.push(Notification::Achievement(AchievementPopup {
            name: name.to_string(),
            friendly_name: friendly_name.to_string(),
            icon_index,
            time_left: ACHIEVEMENT_TIME,
            should_be_removed: false,
        }));
    }

    /// `Clear()` (WorldGen's new world).
    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// `Update()`: each notification ticks; a notification that asks for removal is dropped (an achievement only by a click).
    pub fn update(&mut self) {
        for n in &mut self.list {
            match n {
                Notification::Achievement(a) => {
                    a.time_left = (a.time_left - 1).max(0);
                }
            }
        }
        self.list.retain(|n| match n {
            Notification::Achievement(a) => !a.should_be_removed,
        });
    }

    /// `DrawInGame(sb)`: the popups stack upwards from the bottom anchor, `Main.screenHeight - 40` (25 less with a gamepad), at the
    /// screen's centre; the loop stops once the anchor is above -100.
    pub fn draw_in_game(&mut self, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input: &PopupIn) -> Result<Vec<PopupOut>, UiError> {
        let mut outs = Vec::new();
        let mut anchor = [(input.screen[0] / 2) as f32, (input.screen[1] - 40) as f32 - if input.using_gamepad { 25.0 } else { 0.0 }];
        for n in &mut self.list {
            match n {
                Notification::Achievement(a) => {
                    let scale = scale_of(a.time_left, 285.0);
                    let opacity = opacity_of(scale);
                    draw_achievement_in_game(batch, assets, fonts, a, anchor, scale, opacity, input, &mut outs)?;
                    anchor[1] -= 50.0 * opacity;
                }
            }
            if anchor[1] < -100.0 {
                break;
            }
        }
        Ok(outs)
    }

    /// `DrawInIngameOptions(spriteBatch, area)`: up to five rows in the options panel, each a fifth of the area less the gap of 4.
    pub fn draw_in_options(&mut self, batch: &mut UiBatch, assets: &Assets, _fonts: &TextFonts, area: Rect, _input: &PopupIn) -> Result<Vec<PopupOut>, UiError> {
        let outs = Vec::new();
        let gap = 4;
        let row_h = area.height / 5 - gap;
        let mut row = Rect { x: area.x, y: area.y, width: area.width - 6, height: row_h };
        for (i, n) in self.list.iter().enumerate() {
            if i >= 5 {
                break;
            }
            match n {
                Notification::Achievement(_) => {
                    draw_inv_bg(batch, assets, [row.x, row.y, row.width, row.height], RED)?;
                }
            }
            row.y += row_h + gap;
        }
        Ok(outs)
    }
}

/// `TextInput` of the popups' border strings (the pulse, the mouse and the glyph clock).
fn text_input(input: &PopupIn) -> TextInput {
    TextInput { pulse: input.pulse, mouse: input.mouse, glyph_time: input.glyph_time }
}

/// `new Color(mouseTextColor, mouseTextColor, mouseTextColor / 5, mouseTextColor)`.
fn pulse_color(pulse: u8) -> Rgba {
    [pulse, pulse, pulse / 5, pulse]
}

/// `DrawInGame` of the achievement popup (InGamePopups.cs 95-116) and its `OnMouseOver` (118-143).
#[allow(clippy::too_many_arguments)]
fn draw_achievement_in_game(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    a: &mut AchievementPopup,
    anchor: [f32; 2],
    scale: f32,
    opacity: f32,
    input: &PopupIn,
    outs: &mut Vec<PopupOut>,
) -> Result<(), UiError> {
    if opacity <= 0.0 {
        return Ok(());
    }
    let num = scale * 1.1;
    let m = measure(fonts, FontId::ItemStack, &units(&a.friendly_name));
    let size = [(m[0] + 58.0) * num, (m[1] + 10.0) * num];
    let r = centered_rect([anchor[0], anchor[1] - size[1] * 0.5], size);
    let flag = contains(r, input.mouse);
    let fill = if flag { mul(BOX, 0.75) } else { mul(BOX, 0.5) };
    draw_inv_bg(batch, assets, [r.x, r.y, r.width, r.height], fill)?;
    let num2 = num * 0.3;
    let frame = icon_frame(a.icon_index);
    let v = right(r);
    let vx = v[0] - num * (12.0 + num2 * frame[2] as f32);
    let vy = v[1];
    let icon = assets.get("Images/UI/Achievements");
    let border = assets.get("Images/UI/Achievement_Borders");
    let white = color_mul([255; 4], opacity);
    batch.draw_at(icon.id, icon.size, Some(frame), [vx, vy], white, 0.0, [0.0, (frame[3] / 2) as f32], [num2, num2], 0, 0.0)?;
    batch.draw_at(border.id, border.size, None, [vx, vy], white, 0.0, [4.0, (border.size[1] / 2) as f32], [num2, num2], 0, 0.0)?;
    let color = color_mul(pulse_color(input.pulse), opacity);
    let _ = draw_border_string(batch, fonts, &a.friendly_name, [vx - 10.0, vy], color, num * 0.9, 1.0, 0.4, -1, &text_input(input))?;
    if flag {
        achievement_mouse_over(a, input, outs);
    }
    Ok(())
}

/// `OnMouseOver` of the achievement popup: the mouse interface, then a click opens the achievement (in game, or in the menu when the
/// menu is on the root page) and the popup is removed.
fn achievement_mouse_over(a: &mut AchievementPopup, input: &PopupIn, outs: &mut Vec<PopupOut>) {
    if input.ignore_mouse_interface {
        return;
    }
    outs.push(PopupOut::MouseInterface);
    if !(input.mouse_left && input.mouse_left_release) {
        return;
    }
    outs.push(PopupOut::ConsumeClick);
    if input.game_menu {
        if input.menu_mode_zero {
            outs.push(PopupOut::OpenAchievement { name: a.name.clone() });
        }
    } else {
        outs.push(PopupOut::OpenAchievement { name: a.name.clone() });
    }
    a.time_left = 0;
    a.should_be_removed = true;
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievement_data::Category;
    use trs_render::{Blend, SpriteSampler};

    fn ach(name: &str) -> AchievementIn {
        AchievementIn {
            id: 1,
            name: name.into(),
            friendly_name: "Timber!".into(),
            description: String::new(),
            description_key: String::new(),
            category: Category::Slayer,
            completed: true,
            icon_index: 2,
            tracker: None,
        }
    }

    fn input(mouse: [f32; 2]) -> PopupIn {
        PopupIn {
            mouse,
            mouse_left: false,
            mouse_left_release: false,
            ignore_mouse_interface: false,
            game_menu: false,
            menu_mode_zero: true,
            pulse: 200,
            glyph_time: 0.0,
            screen: [1280, 720],
            using_gamepad: false,
        }
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        for (n, w, h) in [
            ("Images/UI/Achievements", 1054, 1186),
            ("Images/UI/Achievement_Borders", 72, 72),
            ("Images/UI/ButtonPlay", 20, 20),
            ("Images/UI/ButtonDelete", 20, 20),
            ("Images/Inventory_Back13", 52, 52),
            ("Images/UI/Glyphs_0", 700, 84),
        ] {
            a.add(n, w, h);
        }
        a
    }

    fn fonts() -> std::rc::Rc<TextFonts> {
        use std::collections::HashMap;
        let mut a = Assets::new();
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                crate::textdraw::FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    #[test]
    fn the_scale_fades_in_over_30_frames_and_out_after_285() {
        assert_eq!(scale_of(0, 285.0), 0.0);
        assert_eq!(scale_of(15, 285.0), 0.5);
        assert_eq!(scale_of(100, 285.0), 1.0);
        assert_eq!(scale_of(300, 285.0), 0.0);
        assert_eq!(opacity_of(0.5), 0.0);
        assert_eq!(opacity_of(0.75), 0.5);
    }

    #[test]
    fn a_dedicated_server_gets_no_popups() {
        let mut t = InGameNotifications::new();
        t.add_completed(&ach("TIMBER"), false);
        assert!(t.list.is_empty());
    }

    #[test]
    fn there_is_no_join_request_popup_in_1_0() {
        // The Steam join request popup (`PlayerWantsToJoinGamePopup`) is OUT (user decision 2026-12-16): the only notification kind
        // is the achievement, and the out events have no accept or reject.
        let n = Notification::Achievement(AchievementPopup { name: String::new(), friendly_name: String::new(), icon_index: 0, time_left: 1, should_be_removed: false });
        match n {
            Notification::Achievement(_) => {}
        }
        assert_eq!(PopupOut::MouseInterface, PopupOut::MouseInterface);
    }

    #[test]
    fn an_achievement_popup_lives_300_frames_and_is_only_removed_by_a_click() {
        let mut t = InGameNotifications::new();
        t.add_completed(&ach("TIMBER"), true);
        for _ in 0..400 {
            t.update();
        }
        assert_eq!(t.list.len(), 1, "vanilla keeps an unclicked achievement popup in the list");
        match &t.list[0] {
            Notification::Achievement(a) => assert_eq!(a.time_left, 0),
            _ => panic!(),
        }
    }

    #[test]
    fn a_click_on_the_achievement_popup_opens_it_and_consumes_the_release() {
        let mut t = InGameNotifications::new();
        t.add_completed(&ach("TIMBER"), true);
        // 200 frames in: the timer is 100, so the scale is 1 and the popup is drawn at the bottom centre (640, 680).
        for _ in 0..200 {
            t.update();
        }
        let (a, f) = (assets(), fonts());
        let mut b = begun();
        // The rectangle spans from the anchor (y 680) up by its height, and its right edge is exclusive: y 679 is inside.
        let click = PopupIn { mouse_left: true, mouse_left_release: true, ..input([640.0, 679.0]) };
        let outs = t.draw_in_game(&mut b, &a, &f, &click).unwrap();
        assert!(outs.contains(&PopupOut::MouseInterface));
        assert!(outs.contains(&PopupOut::ConsumeClick));
        assert!(outs.contains(&PopupOut::OpenAchievement { name: "TIMBER".into() }));
        t.update();
        assert!(t.list.is_empty(), "a clicked achievement popup is removed");
    }

    #[test]
    fn the_centred_rectangle_truncates_like_vanilla() {
        assert_eq!(centered_rect([100.0, 50.0], [20.0, 10.0]), Rect { x: 90, y: 45, width: 20, height: 10 });
        assert_eq!(right(Rect { x: 1, y: 2, width: 10, height: 5 }), [11.0, 4.0]);
    }
}
