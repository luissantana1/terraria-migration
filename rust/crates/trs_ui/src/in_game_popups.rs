//! The in-game popups and the notification tracker (plan 70, 8g9a: `UI/InGamePopups.cs`, 305, and `UI/InGameNotificationsTracker.cs`,
//! 108). Pattern B: hand-laid draws (pure functions over the caller's inputs), the client state is the list in [`InGameNotifications`].
//!
//! Decision 130: the achievement popups wait for a sim event feed. This part builds the popup and the tracker, and takes the
//! completion as a CALLER call ([`InGameNotifications::add_completed`]); nothing calls it yet (no feed exists). Notification sources,
//! checked against the snapshot (`rust/crates/terraria_rs/src/sim/snapshot.rs`):
//! - achievement completed: no snapshot field (the achievements are local, decision 130). Source: the caller (the feed, later).
//! - player wants to join (`UserJoinToServerRequest` from `SocialAPI.JoinRequests`): no snapshot field, and the source is the Steam
//!   social layer, which is not ported (memory: no Steam, social not ported). Source: the caller. OPEN: keep or drop (below).
//!
//! Out events ([`PopupOut`]): the mouse interface (`Main.player.mouseInterface`), the consumed click (`Main.mouseLeftRelease = false`),
//! the open-at-achievement click, and the join request's accept and reject (`Accept()` and `Reject()` of the request).
//!
//! Caller inputs ([`PopupIn`]): the mouse and the buttons, `Main.gameMenu`, `Main.menuMode == 0`, the pulse (`Main.mouseTextColor`),
//! `Main.GlobalTimeWrappedHourly` (the glyph clock of the text draw), `PlayerInput.UsingGamepad` (the anchor's 25 px), the screen size,
//! `Main.netMode == 2` (the dedicated-server gate: the caller passes `add_*` only when it is not a server), and the join request's
//! wrapper text (`GetUserWrapperText`, a localized string with `{DisplayName}` and `{FullId}`).
//!
//! Gaps: the text is drawn with the MouseText font for the in-game border string and ItemStack for the measure (as vanilla); the
//! ReLogic word wrap is not used by the popup (the text is not wrapped). The join request's `TrimTextIfNeeded` is ported with the
//! MouseText measure; its `…` is U+2026 as vanilla's.

use trs_render::ui::{UiBatch, UiError};

use crate::achievement_data::{format_with, icon_frame, mul, AchievementIn, RED};
use crate::bestiary_options::Rgba;
use crate::draw::{color_mul, Assets};
use crate::item_tooltip::draw_inv_bg;
use crate::style::Rect;
use crate::text::trim_user_string;
use crate::textdraw::{draw_border_string, measure, FontId, TextFonts, TextInput};

/// `AchievementUnlockedPopup._ingameDisplayTimeLeft = 300`.
pub const ACHIEVEMENT_TIME: i32 = 300;
/// `PlayerWantsToJoinGamePopup._timeLeftMax = 1800`.
pub const JOIN_TIME: i32 = 1800;

/// `new Color(64, 109, 164)`: the box fill, `* 0.75` under the mouse and `* 0.5` otherwise.
const BOX: Rgba = [64, 109, 164, 255];

/// The join request as the caller gives it (`UserJoinToServerRequest`).
#[derive(Clone, Debug, PartialEq)]
pub struct JoinRequest {
    /// Identifies the request (the removal and the accept or reject events name it).
    pub id: u64,
    /// `GetUserWrapperText()`: a localized text with `{DisplayName}` and `{FullId}`.
    pub wrapper_text: String,
    pub display_name: String,
    pub full_id: String,
}

/// One notification of the tracker.
#[derive(Clone, Debug, PartialEq)]
pub enum Notification {
    Achievement(AchievementPopup),
    Join(JoinPopup),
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

/// `PlayerWantsToJoinGamePopup`: the request and its timer (removed when it runs out).
#[derive(Clone, Debug, PartialEq)]
pub struct JoinPopup {
    pub request: JoinRequest,
    pub time_left: i32,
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
    Accept { id: u64 },
    Reject { id: u64 },
}

/// `InGameNotificationsTracker`: the list, in the order they were added.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InGameNotifications {
    pub list: Vec<Notification>,
}

/// `Scale` of a popup: 30 frames of fade in, then 1, then 15 frames of fade out after `fade_out_start` (285 for an achievement,
/// 1785 for a join request).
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

/// `Rectangle.Center` (integers), and `Utils.Right` (`X + Width`, `Y + Height / 2`).
fn center(r: Rect) -> [f32; 2] {
    [(r.x + r.width / 2) as f32, (r.y + r.height / 2) as f32]
}

fn right(r: Rect) -> [f32; 2] {
    [(r.x + r.width) as f32, (r.y + r.height / 2) as f32]
}

fn contains(r: Rect, p: [f32; 2]) -> bool {
    r.contains(p[0] as i32, p[1] as i32)
}

/// `TrimTextIfNeeded(ref text, font, scale, maxWidth)` (Utils.cs 1146): trims the last character while the text is too wide,
/// then trims one more and adds the ellipsis once.
pub fn trim_text_if_needed(text: &str, fonts: &TextFonts, scale: f32, max_width: f32) -> String {
    let width = |t: &str| {
        let units: Vec<u16> = t.encode_utf16().collect();
        measure(fonts, FontId::MouseText, &units)[0] * scale
    };
    let mut t = text.to_string();
    let mut flagged = false;
    while width(&t) > max_width {
        t = trim_last(&t);
        flagged = true;
    }
    if flagged {
        t = format!("{}\u{2026}", trim_last(&t));
    }
    t
}

/// `TrimLastCharacter(s) = TrimUserString(s, s.Length - 1)`.
fn trim_last(s: &str) -> String {
    let n = s.encode_utf16().count();
    trim_user_string(s, n.saturating_sub(1))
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

    /// `AddJoinRequest(request)` (`JoinRequests.OnRequestAdded`).
    pub fn add_join_request(&mut self, request: JoinRequest, not_dedicated_server: bool) {
        if not_dedicated_server {
            self.list.push(Notification::Join(JoinPopup { request, time_left: JOIN_TIME }));
        }
    }

    /// `JoinRequests_OnRequestRemoved`: every join popup of this request is dropped.
    pub fn remove_join_request(&mut self, id: u64) {
        self.list.retain(|n| !matches!(n, Notification::Join(j) if j.request.id == id));
    }

    /// `Clear()` (WorldGen's new world).
    pub fn clear(&mut self) {
        self.list.clear();
    }

    /// `Update()`: each notification ticks; a notification that asks for removal is dropped (an achievement only by a click, a join
    /// request when its timer runs out, as the popups' `ShouldBeRemoved`).
    pub fn update(&mut self) {
        for n in &mut self.list {
            match n {
                Notification::Achievement(a) => {
                    a.time_left = (a.time_left - 1).max(0);
                }
                Notification::Join(j) => {
                    j.time_left -= 1;
                }
            }
        }
        self.list.retain(|n| match n {
            Notification::Achievement(a) => !a.should_be_removed,
            Notification::Join(j) => j.time_left > 0,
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
                Notification::Join(j) => {
                    let scale = scale_of(j.time_left, 1785.0);
                    let opacity = opacity_of(scale);
                    draw_join_in_game(batch, assets, fonts, j, anchor, scale, opacity, input, &mut outs)?;
                    anchor[1] -= 70.0 * opacity;
                }
            }
            if anchor[1] < -100.0 {
                break;
            }
        }
        Ok(outs)
    }

    /// `DrawInIngameOptions(spriteBatch, area)`: up to five rows in the options panel, each a fifth of the area less the gap of 4.
    pub fn draw_in_options(&mut self, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, area: Rect, input: &PopupIn) -> Result<Vec<PopupOut>, UiError> {
        let mut outs = Vec::new();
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
                Notification::Join(j) => {
                    draw_join_in_area(batch, assets, fonts, j, row, input, &mut outs)?;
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

/// The two buttons of the join popup: the play (accept) and the delete (reject) icons, at the left edge of the row, with their hover
/// tests (a hovered button is drawn at full alpha, otherwise half).
fn join_buttons(
    batch: &mut UiBatch,
    assets: &Assets,
    row: Rect,
    input: &PopupIn,
    outs: &mut Vec<PopupOut>,
    request: &JoinRequest,
) -> Result<(), UiError> {
    let play = assets.get("Images/UI/ButtonPlay");
    let (pw, ph) = (play.size[0] as f32, play.size[1] as f32);
    let mid = lerp(row.y as f32, (row.y + row.height) as f32, 0.5);
    let v2 = [(row.x + 7) as f32, mid - (ph / 2.0).floor() - 1.0];
    let flag = contains(centered_rect([v2[0] + (pw / 2.0).floor(), v2[1]], [pw, ph]), input.mouse);
    let alpha = if flag { 1.0 } else { 0.5 };
    batch.draw_at(play.id, play.size, None, v2, color_mul([255; 4], alpha), 0.0, [0.0, 0.5 * ph], [1.0, 1.0], 0, 0.0)?;
    if flag {
        join_mouse_over(request, input, false, outs);
    }
    let delete = assets.get("Images/UI/ButtonDelete");
    let (dw, dh) = (delete.size[0] as f32, delete.size[1] as f32);
    let v2 = [(row.x + 7) as f32, mid + (dh / 2.0).floor() + 1.0];
    let flag = contains(centered_rect([v2[0] + (dw / 2.0).floor(), v2[1]], [dw, dh]), input.mouse);
    let alpha = if flag { 1.0 } else { 0.5 };
    batch.draw_at(delete.id, delete.size, None, v2, color_mul([255; 4], alpha), 0.0, [0.0, 0.5 * dh], [1.0, 1.0], 0, 0.0)?;
    if flag {
        join_mouse_over(request, input, true, outs);
    }
    Ok(())
}

/// `OnMouseOver(reject)` of the join popup: the mouse interface, then a click accepts or rejects the request and ends its timer.
fn join_mouse_over(request: &JoinRequest, input: &PopupIn, reject: bool, outs: &mut Vec<PopupOut>) {
    if input.ignore_mouse_interface {
        return;
    }
    outs.push(PopupOut::MouseInterface);
    if input.mouse_left && input.mouse_left_release {
        outs.push(PopupOut::ConsumeClick);
        if reject {
            outs.push(PopupOut::Reject { id: request.id });
        } else {
            outs.push(PopupOut::Accept { id: request.id });
        }
    }
}

/// `DrawInGame` of the join popup (InGamePopups.cs 204-240).
#[allow(clippy::too_many_arguments)]
fn draw_join_in_game(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    j: &JoinPopup,
    anchor: [f32; 2],
    scale: f32,
    opacity: f32,
    input: &PopupIn,
    outs: &mut Vec<PopupOut>,
) -> Result<(), UiError> {
    if opacity <= 0.0 {
        return Ok(());
    }
    let text = format_with(&j.request.wrapper_text, &[("DisplayName", &j.request.display_name), ("FullId", &j.request.full_id)]);
    let num = scale * 1.1;
    let m = measure(fonts, FontId::ItemStack, &units(&text));
    let size = [(m[0] + 58.0) * num, (m[1] + 10.0) * num];
    let r = centered_rect([anchor[0], anchor[1] - size[1] * 0.5], size);
    let fill = if contains(r, input.mouse) { mul(BOX, 0.75) } else { mul(BOX, 0.5) };
    draw_inv_bg(batch, assets, [r.x, r.y, r.width, r.height], fill)?;
    // The buttons take no popup opacity (vanilla draws them with `Color.White * (flag ? 1 : 0.5)`).
    join_buttons(batch, assets, r, input, outs, &j.request)?;
    let color = color_mul(pulse_color(input.pulse), opacity);
    let _ = draw_border_string(batch, fonts, &text, [center(r)[0] + 10.0, center(r)[1]], color, num * 0.9, 0.5, 0.4, -1, &text_input(input))?;
    Ok(())
}

/// `DrawInNotificationsArea` of the join popup (InGamePopups.cs 270-303): the name is trimmed to a quarter of the row, the buttons at
/// the row's left, and the text from 38 px in.
fn draw_join_in_area(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    j: &JoinPopup,
    area: Rect,
    input: &PopupIn,
    outs: &mut Vec<PopupOut>,
) -> Result<(), UiError> {
    let name = trim_text_if_needed(&j.request.display_name, fonts, 0.9, (area.width / 4) as f32);
    let text = format_with(&j.request.wrapper_text, &[("DisplayName", &name), ("FullId", &j.request.full_id)]);
    let fill = if contains(area, input.mouse) { mul(BOX, 0.75) } else { mul(BOX, 0.5) };
    draw_inv_bg(batch, assets, [area.x, area.y, area.width, area.height], fill)?;
    let mut pos = [(area.x) as f32 + 32.0, center(area)[1]];
    join_buttons(batch, assets, area, input, outs, &j.request)?;
    pos[0] += 6.0;
    let color = pulse_color(input.pulse);
    let _ = draw_border_string(batch, fonts, &text, pos, color, 0.9, 0.0, 0.4, -1, &text_input(input))?;
    Ok(())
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

    fn request(id: u64) -> JoinRequest {
        JoinRequest { id, wrapper_text: "{DisplayName} ({FullId}) wants to join".into(), display_name: "Ann".into(), full_id: "x1".into() }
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
            ("Images/UI/Achievements", 528, 528),
            ("Images/UI/Achievement_Borders", 40, 40),
            ("Images/UI/ButtonPlay", 20, 20),
            ("Images/UI/ButtonDelete", 20, 20),
            ("Images/Inventory_Back13", 30, 30),
            ("Images/UI/Glyphs_0", 1, 1),
        ] {
            a.add(n, w, h);
        }
        a
    }

    fn fonts() -> std::rc::Rc<TextFonts> {
        use std::collections::HashMap;
        let mut a = Assets::new();
        let glyph = a.add("Images/UI/Glyphs_0", 1, 1);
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
    fn a_dedicated_server_gets_no_popups_and_a_join_request_expires_after_1800_frames() {
        let mut t = InGameNotifications::new();
        t.add_completed(&ach("TIMBER"), false);
        t.add_join_request(request(7), true);
        assert_eq!(t.list.len(), 1);
        for _ in 0..1799 {
            t.update();
        }
        assert_eq!(t.list.len(), 1);
        t.update();
        assert!(t.list.is_empty());
    }

    #[test]
    fn a_request_removed_by_the_social_layer_leaves_the_list() {
        let mut t = InGameNotifications::new();
        t.add_join_request(request(7), true);
        t.add_join_request(request(8), true);
        t.remove_join_request(7);
        assert_eq!(t.list.len(), 1);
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
    fn the_join_buttons_accept_and_reject_on_a_click() {
        let a = assets();
        let row = Rect { x: 0, y: 0, width: 300, height: 60 };
        let mut outs = Vec::new();
        let r = request(9);
        // The play icon centre: x = 7 + 10, y = centre minus 10 minus 1.
        // The play icon is centred on (7 + 10, 19): its rectangle is 20 px square around that point.
        let play_centre = [17.0, 19.0];
        let press = PopupIn { mouse_left: true, mouse_left_release: true, ..input(play_centre) };
        let mut b = begun();
        join_buttons(&mut b, &a, row, &press, &mut outs, &r).unwrap();
        assert!(outs.contains(&PopupOut::Accept { id: 9 }));
        // The delete icon is centred on (17, 30 + 10 + 1).
        let del_centre = [17.0, 41.0];
        let mut outs2 = Vec::new();
        let press2 = PopupIn { mouse_left: true, mouse_left_release: true, ..input(del_centre) };
        join_buttons(&mut b, &a, row, &press2, &mut outs2, &r).unwrap();
        assert!(outs2.contains(&PopupOut::Reject { id: 9 }));
    }

    #[test]
    fn trimming_adds_one_ellipsis_only_when_the_text_was_too_wide() {
        let f = fonts();
        // With the empty fixture font every glyph is zero wide, so nothing is trimmed.
        assert_eq!(trim_text_if_needed("Ann", &f, 0.9, 10.0), "Ann");
        assert_eq!(trim_last("Ann"), "An");
    }

    #[test]
    fn the_centred_rectangle_truncates_like_vanilla() {
        assert_eq!(centered_rect([100.0, 50.0], [20.0, 10.0]), Rect { x: 90, y: 45, width: 20, height: 10 });
        assert_eq!(right(Rect { x: 1, y: 2, width: 10, height: 5 }), [11.0, 4.0]);
    }
}
