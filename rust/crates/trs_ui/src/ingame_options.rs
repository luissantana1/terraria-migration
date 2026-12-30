//! The in-game options panel (plan 70, 8g4a): `IngameOptions.cs` (a static class that draws by hand, design Pattern B).
//! This module holds the shared part of the cuts: the client-kept UI state ([`IngameOptionsState`], the statics of 1-65), `Open`
//! and `Close` (66-112), the caller inputs, the draw records and out events, and the helpers `DrawLeftSide`, `DrawRightSide` and
//! `DrawValueBar` (1484-1606) that cuts 1 and 2 call. `ingame_options_a.rs` is cut 1 (`Draw` 113-482: frame, tabs, the audio
//! sliders), `ingame_options_b.rs` is cut 2 (483-837: the rest of category 0 and the first rows of category 1).
//!
//! The draw is a list of [`OptionsDraw`] records in call order; the settings values are caller inputs
//! ([`IngameOptionsInput`], with `MenuSettings` of the main menu); every change is an out event ([`IngameOptionsEvent`], the
//! settings writes are `SetOption(MenuOption)`, persistence to `config.json` is the host's, decision 130). The font measures and
//! localized strings are caller inputs ([`OptionsEnv`], keyed by the vanilla language key). Gamepad link-point lines
//! (`UILinkPointNavigator.Shortcuts`) are not ported (decision 127).

use crate::chat::color_lerp;
use crate::draw::color_mul;
use crate::map_overlay::cs_int;
use crate::menu::{MenuOption, MenuSettings, Rgba, SpritePut};
use crate::menu_modes_g::SmartCursorInput;
use crate::link_points::{LinkPointOut, ShortcutsOut};

pub const WIDTH: i32 = 670;
pub const HEIGHT: i32 = 480;
pub const GRAY: Rgba = [128, 128, 128, 255];
pub const WHITE: Rgba = [255, 255, 255, 255];
pub const BLACK: Rgba = [0, 0, 0, 255];
pub const GOLD: Rgba = [255, 215, 0, 255];
/// `Main.OurFavoriteColor` default (the value bar's highlight), a caller input in [`IngameOptionsInput`].
pub const BAR: &str = "Images/ColorBar";
pub const BLIP: &str = "Images/ColorBlip";
pub const SLIDER: &str = "Images/ColorSlider";
pub const HIGHLIGHT: &str = "Images/UI/Slider_Highlight";

/// The active culture, as far as `Draw` branches on it (`GameCulture.FromCultureName(..).IsActive`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Culture {
    #[default]
    English,
    German,
    Italian,
    French,
    Spanish,
    Russian,
    Chinese,
    Portuguese,
    Polish,
}

impl Culture {
    /// `flag`: Russian, Portuguese, Polish or French (the narrow panels with wrapped text).
    pub fn wide_text(self) -> bool {
        matches!(self, Culture::Russian | Culture::Portuguese | Culture::Polish | Culture::French)
    }
    pub fn is_polish(self) -> bool {
        self == Culture::Polish
    }
    pub fn is_german(self) -> bool {
        self == Culture::German
    }
    /// `flag2`: Italian or Spanish.
    pub fn italian_or_spanish(self) -> bool {
        matches!(self, Culture::Italian | Culture::Spanish)
    }
}

/// The caller inputs of the panel's frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IngameOptionsInput {
    /// `Main.mouseX`, `Main.mouseY`, `Main.mouseLeft`, `Main.mouseLeftRelease`.
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen: [i32; 2],
    pub culture: Culture,
    /// `SocialAPI.Network != null && CanInvite()` (false in 1.0, decision 130).
    pub can_invite_social: bool,
    /// Not vanilla's: the game has mods, and a row for their settings.
    pub mods: bool,
    /// `Main.setKey` (a key rebind is waiting: `Close` does nothing).
    pub set_key: i32,
    /// The settings values (shared with the main menu's settings pages).
    pub settings: MenuSettings,
    /// `TextureAssets.ColorBar` and `ColorSlider` sizes (`Width()`, `Height()`); 178 x 16 and 11 x 25 in the recordings.
    pub color_bar_size: [i32; 2],
    pub color_slider_size: [i32; 2],
    /// `Main.OurFavoriteColor`.
    pub our_favorite: Rgba,
    /// The video page (category 2): `graphics.IsFullScreen`, `PendingResolutionWidth` and `PendingResolutionHeight`, the host's
    /// display modes (`displayWidth[m]`, `displayHeight[m]` for `m < numDisplayModes`), `Main.bgScroll`.
    pub is_full_screen: bool,
    pub pending_resolution: [i32; 2],
    pub display_modes: Vec<[i32; 2]>,
    pub bg_scroll: i32,
    /// The cursor page (category 3): `Main.mouseColorSlider`, `Main.mouseBorderColorSlider` and the smart cursor values.
    pub mouse_color_slider: ColorSliders,
    pub mouse_border_color_slider: ColorSliders,
    pub smart_cursor: SmartCursorInput,
}

/// `ColorSlidersSet` (the hue, saturation, luminance and alpha of a cursor colour option).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorSliders {
    pub hue: f32,
    pub saturation: f32,
    pub luminance: f32,
    pub alpha: f32,
}

impl Default for ColorSliders {
    /// Vanilla's `new ColorSlidersSet()`: the HSL is 0 and `Alpha = 1f`.
    fn default() -> Self {
        ColorSliders { hue: 0.0, saturation: 0.0, luminance: 0.0, alpha: 1.0 }
    }
}

impl ColorSliders {
    /// `GetHSLVector`.
    pub fn hsl(&self) -> [f32; 3] {
        [self.hue, self.saturation, self.luminance]
    }
    /// `GetColor`: `Main.hslToRgb(h, s, l)` with `A = (byte)(Alpha * 255f)`.
    pub fn color(hsl: [f32; 3], alpha: f32) -> Rgba {
        let mut c = trs_present::npc_draw::hsl_to_rgb(hsl[0], hsl[1], hsl[2]);
        c[3] = (alpha * 255.0) as u8;
        c
    }
}

/// Localized text and font measures (caller input, keyed by the vanilla language key).
pub trait OptionsEnv {
    /// `Lang.menu[i].Value`.
    fn menu(&self, i: usize) -> String;
    /// `Lang.inter[i].Value`.
    fn inter(&self, i: usize) -> String;
    /// `Language.GetTextValue(key)`.
    fn text(&self, key: &str) -> String;
    /// `Language.GetTextValue(key, args)`.
    fn format(&self, key: &str, args: &[String]) -> String;
    /// `FontAssets.MouseText.Value.MeasureString`.
    fn measure_mouse_text(&self, text: &str) -> [f32; 2];
    /// `FontAssets.DeathText.Value.MeasureString`.
    fn measure_death_text(&self, text: &str) -> [f32; 2];
    /// `FontAssets.ItemStack.Value.CreateWrappedText(text, width, culture)`.
    fn wrap_item_stack(&self, text: &str, width: f32) -> String;
}

/// One draw of the frame, in call order.
#[derive(Clone, Debug, PartialEq)]
pub enum OptionsDraw {
    /// `Utils.DrawInvBG(sb, x, y, w, h, color)` after the int casts (the colour is already the default when vanilla passed none).
    InvBg { rect: [i32; 4], color: Rgba },
    /// `Utils.DrawBorderString` and `DrawBorderStringMeasured` (MouseText; the origin is `anchor * MeasureString`).
    BorderString { text: String, pos: [f32; 2], color: Rgba, scale: f32, anchor: [f32; 2] },
    /// `Utils.DrawBorderStringBig` (DeathText).
    BorderStringBig { text: String, pos: [f32; 2], color: Rgba, scale: f32, anchor: [f32; 2] },
    Sprite(SpritePut),
    /// A call the panel makes into another part of the frame, in call order (the host runs it).
    Hook(OptionsHook),
}

/// The calls `DrawInterface_11_IngameOptionsMenu` and the tail of `Draw` make into the rest of the interface (their own parts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsHook {
    /// `DrawInterface_16_MapOrMinimap()` (the layer, before the panel), `PlayerInput.SetZoom_UI()` and the batch restart under
    /// `UIScaleMatrix` (`Begin(Deferred, null, null, null, null, null, UIScaleMatrix)`).
    MapOrMinimap,
    SetZoomUi,
    RestartBatchUiMatrix,
    /// `DrawInterface_40_InteractItemIcon()` (the layer, after the panel).
    InteractItemIcon,
    /// `Main.DrawInterface_29_SettingsButton()` (the tail of `Draw`).
    SettingsButton,
    /// `Main.mouseText = false`.
    ClearMouseText,
    /// `Main.instance.GUIBarsDraw()`, `Main.instance.DrawMouseOver()`.
    GuiBarsDraw,
    DrawMouseOver,
    /// `spriteBatch.End(); Begin(Deferred, AlphaBlend, SamplerStateForCursor, None, CullCounterClockwise, null, UIScaleMatrix)`.
    RestartBatchForCursor,
    /// `Main.DrawCursor(Main.DrawThickCursor())` (the host evaluates `DrawThickCursor()`).
    DrawCursor,
}

/// An out event (never performed here).
#[derive(Clone, Debug, PartialEq)]
pub enum IngameOptionsEvent {
    /// `SoundEngine.PlaySound(id)`.
    PlaySound(u16),
    /// A settings write: the new value.
    SetOption(MenuOption),
    /// `Main.ingameOptionsWindow = v`.
    SetWindowOpen(bool),
    /// `Main.playerInventory = v`.
    SetPlayerInventory(bool),
    /// `Main.SaveSettings()`.
    SaveSettings,
    /// `Main.ClosePlayerChat(); Main.chatText = ""`.
    ClosePlayerChat,
    /// `Main.editChest = false`, `Main.npcChatText = ""`.
    ClearEditChest,
    ClearNpcChatText,
    /// `IngameFancyUI.OpenKeybinds()`, `OpenAchievements()`, `SocialAPI.Network.OpenInviteInterface()`.
    OpenKeybinds,
    OpenAchievements,
    /// The settings of the mods.
    OpenModSettings,
    /// The quality of life page (ours).
    OpenQuality,
    OpenInviteInterface,
    /// `Main.menuMode = 10; Main.gameMenu = true; WorldGen.SaveAndQuit()`.
    SaveAndQuit,
    /// `MinimapFrameManagerInstance.CycleSelection()`, `ResourceSetsManager.CycleResourceSet()`, `CycleNPCPortraitMode()`,
    /// `DoorOpeningHelper.CyclePreferences()`, `Player.Settings.CycleHoverControl()`.
    CycleMinimapFrame,
    CycleResourceSet,
    CycleNpcPortraitMode,
    CycleDoorOpening,
    CycleHoverControl,
    /// `Main.menuMode = v` (the cursor page's colour bars write 25 and 252 while hovered).
    SetMenuMode(i32),
    /// `Main.ToggleFullScreen()`; `Main.CycleFrameSkipMode()`; `Lighting.NextLightMode()`; `LockOnHelper.CycleUseModes()`.
    ToggleFullScreen,
    CycleFrameSkipMode,
    NextLightMode,
    CycleLockOnMode,
    /// `Main.PendingResolutionWidth = w; Main.PendingResolutionHeight = h; Main.SetResolution(w, h)`.
    SetResolution { width: i32, height: i32 },
    /// `Main.mouseColorSlider` (`border` false) or `Main.mouseBorderColorSlider` (true): `SetHSL(hsl)`, and `Alpha = a` when given.
    SetColorSlider { border: bool, hsl: [f32; 3], alpha: Option<f32> },
    /// `ColorSlidersSet.ApplyToMainLegacyBars()`: `Main.hBar`, `sBar`, `lBar`, `aBar`.
    SetLegacyBars { h: f32, s: f32, l: f32, a: f32 },
    /// `Main.mouseText = true` and `Main.instance.MouseText(text, 0, 0)` (`IngameOptions.MouseOver`).
    SetMouseTextFlag(bool),
    MouseText(String),
}

/// What a cut writes: the draws, the events and `Main.player[Main.myPlayer].mouseInterface`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IngameOptionsOut {
    pub draws: Vec<OptionsDraw>,
    pub events: Vec<IngameOptionsEvent>,
    pub mouse_interface: bool,
    /// `UILinkPointNavigator.SetPosition` calls of the draw, in vanilla's order of the link points (plan 71, 9c6b): the tabs
    /// 2900 + n (IngameOptions.cs 1437-1443) and the rows 2930 + n (1446-1456).
    pub link_points: Vec<LinkPointOut>,
    /// `UILinkPointNavigator.Shortcuts` writes of the draw (plan 71, 9c6b).
    pub shortcuts: Vec<ShortcutsOut>,
}

/// The client-kept UI-only state: the statics of `IngameOptions` and `Main.temporaryGUIScaleSlider` with its update flag.
#[derive(Clone, Debug, PartialEq)]
pub struct IngameOptionsState {
    pub left_scale: [f32; 11],
    pub right_scale: [f32; 20],
    pub skip_right_slot: [bool; 20],
    pub left_hover: i32,
    pub right_hover: i32,
    pub old_left_hover: i32,
    pub old_right_hover: i32,
    pub right_lock: i32,
    pub in_bar: bool,
    pub not_bar: bool,
    pub no_sound: bool,
    /// `_GUIHover` (x, y, w, h).
    pub gui_hover: [i32; 4],
    pub category: i32,
    pub value_position: [f32; 2],
    pub mouse_over_text: Option<String>,
    pub can_consume_hover: bool,
    /// `Main.temporaryGUIScaleSlider` (-1 when unset) and `Main.temporaryGUIScaleSliderUpdate`.
    pub temporary_gui_scale_slider: f32,
    pub temporary_gui_scale_slider_update: bool,
}

impl Default for IngameOptionsState {
    fn default() -> Self {
        Self {
            left_scale: [0.7; 11],
            right_scale: [0.7; 20],
            skip_right_slot: [false; 20],
            left_hover: -1,
            right_hover: -1,
            old_left_hover: -1,
            old_right_hover: -1,
            right_lock: -1,
            in_bar: false,
            not_bar: false,
            no_sound: false,
            gui_hover: [0; 4],
            category: 0,
            value_position: [0.0; 2],
            mouse_over_text: None,
            can_consume_hover: false,
            temporary_gui_scale_slider: -1.0,
            temporary_gui_scale_slider_update: false,
        }
    }
}

impl IngameOptionsState {
    /// `IngameOptions.Open()` (66-92): the writes to `Main` are events; the statics are reset.
    pub fn open(&mut self, out: &mut IngameOptionsOut) {
        use IngameOptionsEvent as E;
        out.events.extend([E::ClosePlayerChat, E::SetPlayerInventory(false), E::ClearEditChest, E::ClearNpcChatText, E::PlaySound(10), E::SetWindowOpen(true)]);
        self.category = 0;
        self.left_scale = [0.0; 11];
        self.right_scale = [0.0; 20];
        self.left_hover = -1;
        self.right_hover = -1;
        self.old_left_hover = -1;
        self.old_right_hover = -1;
        self.right_lock = -1;
        self.in_bar = false;
        self.not_bar = false;
        self.no_sound = false;
    }

    /// `IngameOptions.Close(quiet)` (99-111): nothing happens while a key rebind waits (`Main.setKey != -1`).
    pub fn close(&self, inp: &IngameOptionsInput, quiet: bool, out: &mut IngameOptionsOut) {
        use IngameOptionsEvent as E;
        if inp.set_key == -1 {
            out.events.push(E::SetWindowOpen(false));
            if !quiet {
                out.events.push(E::PlaySound(11));
            }
            out.events.push(E::SetPlayerInventory(true));
            out.events.push(E::SaveSettings);
        }
    }
}

/// `_leftSideCategoryMapping`: tab `i` selects category `i` for 0 to 3.
fn left_category(i: i32) -> Option<i32> {
    if (0..=3).contains(&i) {
        Some(i)
    } else {
        None
    }
}

/// `if (rightHover == num14) Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE = value` (IngameOptions.cs 446-448 and the 13 other
/// sites): the write follows the row's own hover block and happens only when that row is the hovered one.
pub fn special_feature(c: &mut Ctx, row: i32, value: i32) {
    if c.st.right_hover == row {
        c.out.shortcuts.push(ShortcutsOut::OptionsButtonSpecialFeature(value));
    }
}

/// The call context of a cut.
pub struct Ctx<'a> {
    pub st: &'a mut IngameOptionsState,
    pub inp: &'a IngameOptionsInput,
    pub env: &'a dyn OptionsEnv,
    pub out: &'a mut IngameOptionsOut,
}

/// The locals of `Draw` that the cuts share (named as vanilla's locals in the comments).
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// `flag`, `isActive2`, `flag2`, `flag3` (and `isActive`).
    pub wide: bool,
    pub german: bool,
    pub it_es: bool,
    pub wrap: bool,
    /// `flag4`: `mouseLeft && mouseLeftRelease`.
    pub click: bool,
    /// `num` (70), `scale` (0.75), `num3` (the wrap width), `num4` (20).
    pub num: i32,
    pub scale: f32,
    pub num3: f32,
    pub num4: i32,
    /// `num5`, `num6`, `num7`: the right side's scale range and step.
    pub num5: f32,
    pub num6: f32,
    pub num7: f32,
    /// `vector3` (the panel's top left), `vector2` (its size).
    pub origin: [f32; 2],
    pub size: [f32; 2],
    /// `vector6`, `vector7`: the right column's anchor and row offset.
    pub anchor_r: [f32; 2],
    pub off_r: [f32; 2],
}

/// A pass: the frame locals and the row counter (`num14`, `num17`, ...) the cuts hand on.
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    pub f: Frame,
    pub row: i32,
    /// `num13`: the number of right-side rows of the category (17, 14 or 15; 0 for other categories), set by cut 1 (the
    /// 2930 link points run over it, cut 5).
    pub right_count: i32,
}

/// `Rectangle.Contains(Point)`.
pub fn rect_contains(r: [i32; 4], p: [i32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

/// `Math.Round(v * 100f)` as the text of the double (banker's rounding, no decimals).
pub fn round_pct(v: f32) -> String {
    let r = ((v * 100.0) as f64).round_ties_even();
    format!("{}", r as i64)
}

/// `Color.Lerp(Color.Gray, Color.White, t)`.
fn gray_white(t: f32) -> Rgba {
    color_lerp(GRAY, WHITE, t)
}

/// `Utils.DrawInvBG(sb, float x, y, w, h, c)`: the int casts; a default colour is `(63, 65, 151, 255) * 0.785f`.
pub fn push_inv_bg(c: &mut Ctx, x: f32, y: f32, w: f32, h: f32, color: Option<Rgba>) {
    let color = color.unwrap_or_else(|| color_mul([63, 65, 151, 255], 0.785));
    c.out.draws.push(OptionsDraw::InvBg { rect: [cs_int(x), cs_int(y), cs_int(w), cs_int(h)], color });
}

/// `DrawLeftSide` (1484-1508) with the default `minscale` 0.7, `maxscale` 0.8.
pub fn draw_left_side(c: &mut Ctx, txt: &str, i: i32, anchor: [f32; 2], offset: [f32; 2]) -> bool {
    let (minscale, maxscale) = (0.7f32, 0.8f32);
    let flag = left_category(i).map_or(false, |v| c.st.category == v);
    let scale = c.st.left_scale[i as usize];
    let mut color = color_lerp(GRAY, WHITE, (scale - minscale) / (maxscale - minscale));
    if flag {
        color = GOLD;
    }
    let k = (1 + i) as f32;
    let pos = [anchor[0] + offset[0] * k, anchor[1] + offset[1] * k];
    c.out.draws.push(OptionsDraw::BorderStringBig { text: txt.to_string(), pos, color, scale, anchor: [0.5, 0.5] });
    let m = c.env.measure_death_text(txt);
    let v = [m[0] * scale, m[1] * scale];
    let rect = [cs_int(anchor[0]) - cs_int(v[0]) / 2, cs_int(anchor[1]) + cs_int(offset[1] * k) - cs_int(v[1]) / 2, cs_int(v[0]), cs_int(v[1])];
    let hit = rect_contains(rect, c.inp.mouse);
    consume_hover(c, hit)
}

/// The shared tail of the three `Draw*` helpers: one hover consumer per frame (`_canConsumeHover`).
fn consume_hover(c: &mut Ctx, hit: bool) -> bool {
    if !c.st.can_consume_hover {
        return false;
    }
    if hit {
        c.st.can_consume_hover = false;
        return true;
    }
    false
}

/// `DrawRightSide` (1510-1530). `over` is vanilla's `Color over` when it is not `default(Color)`.
#[allow(clippy::too_many_arguments)]
pub fn draw_right_side(c: &mut Ctx, txt: &str, i: i32, anchor: [f32; 2], offset: [f32; 2], scale: f32, color_scale: f32, over: Option<Rgba>) -> bool {
    let color = over.unwrap_or_else(|| gray_white(color_scale));
    let k = (1 + i) as f32;
    let pos = [anchor[0] + offset[0] * k, anchor[1] + offset[1] * k];
    c.out.draws.push(OptionsDraw::BorderString { text: txt.to_string(), pos, color, scale, anchor: [0.5, 0.5] });
    let m = c.env.measure_mouse_text(txt);
    let v = [m[0] * scale, m[1] * scale];
    c.st.value_position = [pos[0] + v[0] * 0.5, pos[1] + v[1] * 0.0];
    let rect = [cs_int(anchor[0]) - cs_int(v[0]) / 2, cs_int(anchor[1]) + cs_int(offset[1] * k) - cs_int(v[1]) / 2, cs_int(v[0]), cs_int(v[1])];
    let hit = rect_contains(rect, c.inp.mouse);
    consume_hover(c, hit)
}

/// `DrawValueBar` (1564-1606) with the default `Utils.ColorLerp_BlackToWhite`.
pub fn draw_value_bar(c: &mut Ctx, scale: f32, perc: f32, lock_state: i32) -> f32 {
    draw_value_bar_with(c, scale, perc, lock_state, &|p| color_lerp(BLACK, WHITE, p))
}

/// `DrawValueBar` with a `colorMethod` (the cursor page's `DelegateMethods.ColorLerp_HSL_*`).
pub fn draw_value_bar_with(c: &mut Ctx, scale: f32, perc: f32, lock_state: i32, lerp: &dyn Fn(f32) -> Rgba) -> f32 {
    let bar = c.inp.color_bar_size;
    let v = [bar[0] as f32 * scale, bar[1] as f32 * scale];
    c.st.value_position[0] -= cs_int(v[0]) as f32;
    let vp = c.st.value_position;
    let mut rect = [cs_int(vp[0]), cs_int(vp[1]) - cs_int(v[1]) / 2, cs_int(v[0]), cs_int(v[1])];
    let dest = rect;
    c.out.draws.push(OptionsDraw::Sprite(SpritePut { asset: BAR, pos: [rect[0] as f32, rect[1] as f32], dest_size: Some([rect[2], rect[3]]), source: None, color: WHITE, rotation: 0.0, origin: [0.0; 2], scale: 1.0 }));
    let num = 167;
    let num2 = rect[0] as f32 + 5.0 * scale;
    let num3 = rect[1] as f32 + 4.0 * scale;
    for k in 0..num {
        let k = k as f32;
        let percent = k / num as f32;
        let color = lerp(percent);
        c.out.draws.push(OptionsDraw::Sprite(SpritePut { asset: BLIP, pos: [num2 + k * scale, num3], dest_size: None, source: None, color, rotation: 0.0, origin: [0.0; 2], scale }));
    }
    // `rectangle.Inflate((int)(-5f * scale), 0)`
    let h = cs_int(-5.0 * scale);
    rect[0] -= h;
    rect[2] += 2 * h;
    let mut flag = rect_contains(rect, c.inp.mouse);
    if lock_state == 2 {
        flag = false;
    }
    if flag || lock_state == 1 {
        c.out.draws.push(OptionsDraw::Sprite(SpritePut {
            asset: HIGHLIGHT,
            pos: [dest[0] as f32, dest[1] as f32],
            dest_size: Some([dest[2], dest[3]]),
            source: None,
            color: c.inp.our_favorite,
            rotation: 0.0,
            origin: [0.0; 2],
            scale: 1.0,
        }));
    }
    let sl = c.inp.color_slider_size;
    c.out.draws.push(OptionsDraw::Sprite(SpritePut {
        asset: SLIDER,
        pos: [num2 + 167.0 * scale * perc, num3 + 4.0 * scale],
        dest_size: None,
        source: None,
        color: WHITE,
        rotation: 0.0,
        origin: [0.5 * sl[0] as f32, 0.5 * sl[1] as f32],
        scale,
    }));
    let mx = c.inp.mouse[0];
    if mx >= rect[0] && mx <= rect[0] + rect[2] {
        c.st.in_bar = flag;
        return (mx - rect[0]) as f32 / rect[2] as f32;
    }
    c.st.in_bar = false;
    if rect[0] >= mx {
        0.0
    } else {
        1.0
    }
}

impl Frame {
    /// `(rightScale[row] - num5) / (num6 - num5)`: the colour amount of a right-side row.
    pub fn color_amount(&self, st: &IngameOptionsState, row: i32) -> f32 {
        (st.right_scale[row as usize] - self.num5) / (self.num6 - self.num5)
    }

    /// One text row of the right column: `DrawRightSide(txt, row, vector6, vector7, rightScale[row] * scale_mul, amount)`. True when
    /// the mouse hovers it and this row consumed the hover.
    pub fn text_row(&self, c: &mut Ctx, txt: &str, row: i32, scale_mul: Option<f32>) -> bool {
        let s = c.st.right_scale[row as usize];
        let scale = match scale_mul {
            Some(m) => s * m,
            None => s,
        };
        let amount = self.color_amount(c.st, row);
        draw_right_side(c, txt, row, self.anchor_r, self.off_r, scale, amount, None)
    }

    /// A label row that is not a control (`DrawRightSide(txt, row, .., rightScale[row], 1f)`, then `skipRightSlot[row] = true`).
    pub fn label_row(&self, c: &mut Ctx, txt: &str, row: i32) {
        let s = c.st.right_scale[row as usize];
        draw_right_side(c, txt, row, self.anchor_r, self.off_r, s, 1.0, None);
        c.st.skip_right_slot[row as usize] = true;
    }

    /// A button row: `if (DrawRightSide(..)) { rightHover = row; if (flag4) ... }`. Returns the click.
    pub fn button_row(&self, c: &mut Ctx, txt: &str, row: i32) -> bool {
        if self.text_row(c, txt, row, None) {
            c.st.right_hover = row;
            return self.click;
        }
        false
    }

    /// A slider row (the text, then the bar, then the mouse box): returns the bar's value and whether it is being dragged
    /// (`Main.mouseLeft && rightLock == row` inside the bar's branch). `no_sound_on_text` is the music row's `noSound = true`.
    pub fn slider_row(&self, c: &mut Ctx, txt: &str, row: i32, scale_mul: Option<f32>, perc: f32, no_sound_on_text: bool) -> (f32, bool) {
        if self.text_row(c, txt, row, scale_mul) {
            if c.st.right_lock == -1 {
                c.st.not_bar = true;
            }
            if no_sound_on_text {
                c.st.no_sound = true;
            }
            c.st.right_hover = row;
        }
        c.st.value_position[0] = self.origin[0] + self.size[0] - (self.num4 / 2) as f32 - 20.0;
        c.st.value_position[1] -= 3.0;
        let v = draw_value_bar(c, self.scale, perc, 0);
        let mut dragging = false;
        if (c.st.in_bar || c.st.right_lock == row) && !c.st.not_bar {
            c.st.right_hover = row;
            dragging = c.inp.mouse_left && c.st.right_lock == row;
        }
        (v, dragging)
    }

    /// A colour bar row of the cursor page (3): an empty text row, then the bar drawn `num2` further left with `lerp`
    /// (`valuePosition.X -= num2`). Returns the bar's value and whether it is being dragged. No sound flag on the text hover.
    pub fn bar_row(&self, c: &mut Ctx, row: i32, num2: f32, perc: f32, lerp: &dyn Fn(f32) -> Rgba) -> (f32, bool) {
        if self.text_row(c, "", row, None) {
            if c.st.right_lock == -1 {
                c.st.not_bar = true;
            }
            c.st.right_hover = row;
        }
        c.st.value_position[0] = self.origin[0] + self.size[0] - (self.num4 / 2) as f32 - 20.0;
        c.st.value_position[1] -= 3.0;
        c.st.value_position[0] -= num2;
        let v = draw_value_bar_with(c, self.scale, perc, 0, lerp);
        let mut dragging = false;
        if (c.st.in_bar || c.st.right_lock == row) && !c.st.not_bar {
            c.st.right_hover = row;
            dragging = c.inp.mouse_left && c.st.right_lock == row;
        }
        (v, dragging)
    }

    /// The mouse box after a slider (`mouseX > vector3.X + vector2.X * 2f / 3f + num4 && ...`).
    pub fn slider_mouse_box(&self, c: &mut Ctx, row: i32) {
        let mx = c.inp.mouse[0] as f32;
        let my = c.inp.mouse[1] as f32;
        let vp = c.st.value_position;
        if mx > self.origin[0] + self.size[0] * 2.0 / 3.0 + self.num4 as f32 && mx < vp[0] + 3.75 && my > vp[1] - 10.0 && my <= vp[1] + 10.0 {
            if c.st.right_lock == -1 {
                c.st.not_bar = true;
            }
            c.st.right_hover = row;
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A fixture environment: menu and inter texts are `menu[i]` and `inter[i]`, keys echo, a mouse-text char is 8 x 20.
    pub struct TestEnv;
    impl OptionsEnv for TestEnv {
        fn menu(&self, i: usize) -> String {
            format!("menu{i}")
        }
        fn inter(&self, i: usize) -> String {
            format!("inter{i}")
        }
        fn text(&self, key: &str) -> String {
            key.to_string()
        }
        fn format(&self, key: &str, args: &[String]) -> String {
            format!("{key}({})", args.join(","))
        }
        fn measure_mouse_text(&self, t: &str) -> [f32; 2] {
            [t.chars().count() as f32 * 8.0, 20.0]
        }
        fn measure_death_text(&self, t: &str) -> [f32; 2] {
            [t.chars().count() as f32 * 20.0, 40.0]
        }
        fn wrap_item_stack(&self, t: &str, w: f32) -> String {
            format!("wrap{w}:{t}")
        }
    }

    pub fn input() -> IngameOptionsInput {
        IngameOptionsInput {
            mouse: [0, 0],
            screen: [1920, 1080],
            set_key: -1,
            color_bar_size: [178, 16],
            color_slider_size: [11, 25],
            our_favorite: [255, 231, 69, 255],
            settings: MenuSettings { music_volume: 0.5, sound_volume: 1.0, ambient_volume: 0.25, game_zoom_target: 1.0, game_view_zoom: 1.0, ui_scale_wanted: 1.0, ui_scale: 1.0, map_scale: 1.0, ..MenuSettings::default() },
            ..IngameOptionsInput::default()
        }
    }

    #[test]
    fn open_resets_and_close_respects_set_key() {
        let mut st = IngameOptionsState { category: 2, left_hover: 3, ..Default::default() };
        let mut out = IngameOptionsOut::default();
        st.open(&mut out);
        assert_eq!(st.category, 0);
        assert_eq!(st.left_scale, [0.0; 11]);
        assert!(out.events.contains(&IngameOptionsEvent::SetWindowOpen(true)));
        let mut out = IngameOptionsOut::default();
        let mut i = input();
        i.set_key = 5;
        st.close(&i, false, &mut out);
        assert!(out.events.is_empty());
        i.set_key = -1;
        st.close(&i, true, &mut out);
        assert_eq!(out.events, vec![IngameOptionsEvent::SetWindowOpen(false), IngameOptionsEvent::SetPlayerInventory(true), IngameOptionsEvent::SaveSettings]);
    }

    #[test]
    fn rounding_is_bankers() {
        assert_eq!(round_pct(0.5), "50");
        assert_eq!(round_pct(0.125), "12");
        assert_eq!(round_pct(0.135), "14");
    }

    #[test]
    fn value_bar_draw_count_and_return() {
        let mut st = IngameOptionsState::default();
        let mut out = IngameOptionsOut::default();
        let mut i = input();
        i.mouse = [100, 100];
        st.value_position = [300.0, 100.0];
        let env = TestEnv;
        let mut c = Ctx { st: &mut st, inp: &i, env: &env, out: &mut out };
        let v = draw_value_bar(&mut c, 0.75, 0.5, 0);
        // bar + 167 blips + slider (no highlight: the mouse is left of the bar)
        assert_eq!(out.draws.len(), 1 + 167 + 1);
        assert_eq!(v, 0.0);
        assert!(!st.in_bar);
    }
}
