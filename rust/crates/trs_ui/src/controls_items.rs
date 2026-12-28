//! The keybinding list items of the controls screen (plan 70, 8g4g): `UIKeybindingListItem`, `UIKeybindingSimpleListItem`,
//! `UIKeybindingToggleListItem`, `UIKeybindingSliderItem` and `UIKeybindingCycleListItem`
//! (GameContent/UI/Elements/UIKeybinding*.cs, 445 C# lines), as one widget ([`ControlItem`]) with one draw per class, and the
//! factory [`RealItems`] that the controls screen uses by default ([`crate::controls_screen::PlaceholderItems`] stays for tests).
//!
//! The vanilla items hold `Func<>` getters over `PlayerInput.CurrentProfile`; here the factory's `refresh` (run each frame before
//! the draw, as the getters run in `DrawSelf`) resolves the label, the value and the key list from the caller's
//! [`ControlsValues`] and [`ControlsTexts`] and stores them in the widget. Nothing reads or writes the profile.
//!
//! The clicks stay in the screen (`controls_screen_c::item_click`, mapped from the spec): `UIKeybindingListItem.OnClickMethod`
//! is NOT moved into the item (its behaviour is identical there, and the toggle, cycle and simple items need the same mapping).
//!
//! The slider writes are out events collected during the draw ([`ControlItemFactory::take_events`], then
//! [`crate::controls_screen::ControlsScreen::take_draw_events`]): `ControlsOut::Slider`. The slider's shared state is vanilla's
//! `IngameOptions.rightHover`, `rightLock`, `inBar` statics ([`SliderState`], UI-only, owned by the factory). The gamepad stick
//! `Func` of the slider (`HandleSliderHorizontalInput`, ids 1000-1008) is not ported (decision 127).
//!
//! Gaps: `GlyphTagHandler.GlyphStyle` (the glyph row of the controller glyphs) is the port's constant (-1, automatic), as in the
//! rest of the text draw (`chat_glyph::GLYPH_STYLE`), so the glyph style button does not change the glyph row yet. The `P1`
//! and `F2` number formats are Rust's `{:.1}%` and `{:.2}` (invariant culture; the last digit of a tie may differ from .NET).

use std::cell::RefCell;
use std::rc::Rc;

use trs_render::ui::{UiBatch, UiError};

use crate::bestiary_options::Rgba;
use crate::chat::{self, color_lerp, multiply_rgba};
use crate::controls_screen::{ControlItemFactory, ControlsTexts, ControlsValues, InputMode, ItemClass, ItemSlot, ItemSpec};
use crate::controls_screen_b::class_of;
use crate::controls_screen_c::{glyph_style_text, ControlsOut};
use crate::draw::{Assets, DrawInput, Tex};
use crate::textdraw::{self, FontId, GlyphParams, TextFonts, TextInput};
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};
use crate::chat_glyph;

pub const WHITE: Rgba = [255, 255, 255, 255];
pub const SILVER: Rgba = [192, 192, 192, 255];
pub const GOLD: Rgba = [255, 215, 0, 255];
const GRAY80: Rgba = [80, 80, 80, 255];

/// `TextureAssets.SettingsPanel` (both `DrawSettingsPanel` and `DrawSettings2Panel` use it), `Settings_Toggle`, `ColorBar`,
/// `ColorBlip`, `ColorSlider` and `ColorHighlight`.
pub const PANEL: &str = "Images/UI/Settings_Panel";
pub const TOGGLE: &str = "Images/UI/Settings_Toggle";
pub const BAR: &str = "Images/ColorBar";
pub const BLIP: &str = "Images/ColorBlip";
pub const SLIDER: &str = "Images/ColorSlider";
pub const HIGHLIGHT: &str = "Images/UI/Slider_Highlight";

/// `Main.OurFavoriteColor` is the screen's input; the factory keeps it for the slider's highlight (set by [`RealItems::new`]).
const TEXT_SCALE: f32 = 0.8;

/// `IngameOptions.rightHover`, `rightLock`, `inBar` and the events the sliders wrote this draw.
#[derive(Debug)]
pub struct SliderState {
    pub right_hover: i32,
    pub right_lock: i32,
    pub in_bar: bool,
    pub events: Vec<ControlsOut>,
}

impl Default for SliderState {
    fn default() -> Self {
        SliderState { right_hover: -1, right_lock: -1, in_bar: false, events: Vec::new() }
    }
}

/// What a slider writes (the setter delegates of `CreatePanel`).
#[derive(Clone, Debug, PartialEq)]
pub enum SliderSetting {
    /// `sp3` to `sp8`: `TriggersDeadzone`, `InterfaceDeadzoneX`, the four thumbstick deadzones, set to the bar value.
    Deadzone(f32),
    /// `sp18`: `HotbarRadialHoldTimeRequired = (int)(f * 301)`, and -1 when that is 301.
    HotbarRadialHoldTime(i32),
    /// `sp19`: `InventoryMoveCD = (int)Math.Round(Lerp(4, 12, f))`.
    InventoryMoveCd(i32),
}

/// The slider write as an out event: the bind (`sp3`..), the bar fraction the mouse gave and the setting it works out to.
#[derive(Clone, Debug, PartialEq)]
pub struct SliderChange {
    pub bind: String,
    pub fraction: f32,
    pub setting: SliderSetting,
}

/// `Lang`-keyed slider values of the profile (`PlayerInput.CurrentProfile`): the caller input of the slider items.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderValues {
    pub triggers_deadzone: f32,
    pub interface_deadzone_x: f32,
    pub left_thumbstick_deadzone_x: f32,
    pub left_thumbstick_deadzone_y: f32,
    pub right_thumbstick_deadzone_x: f32,
    pub right_thumbstick_deadzone_y: f32,
    /// `HotbarRadialHoldTimeRequired` (-1: never).
    pub hotbar_radial_hold_time: i32,
    pub inventory_move_cd: i32,
}

impl Default for SliderValues {
    /// The `PlayerInputProfile` field defaults.
    fn default() -> Self {
        SliderValues {
            triggers_deadzone: 0.3,
            interface_deadzone_x: 0.2,
            left_thumbstick_deadzone_x: 0.25,
            left_thumbstick_deadzone_y: 0.4,
            right_thumbstick_deadzone_x: 0.0,
            right_thumbstick_deadzone_y: 0.0,
            hotbar_radial_hold_time: 16,
            inventory_move_cd: 6,
        }
    }
}

/// The class-specific data of an item.
#[derive(Clone, Debug)]
pub enum ItemKind {
    Keybinding,
    Simple,
    Toggle,
    Slider,
    Cycle,
}

/// One keybinding list item (any of the five classes).
#[derive(Clone, Debug)]
pub struct ControlItem {
    pub kind: ItemKind,
    pub color: Rgba,
    pub input_mode: InputMode,
    pub bind: String,
    /// The label (the friendly name, the title, the button text) and the value text (the keys, the cycle value).
    pub label: String,
    pub value_text: String,
    /// `_keybind == ListeningTrigger`.
    pub listening: bool,
    /// The toggle's value.
    pub on: bool,
    /// The slider's bar position.
    pub slider_value: f32,
    pub allow_editing: bool,
    /// `Lang.menu[195]`, shown for an empty key list.
    pub none_text: String,
    fonts: Rc<TextFonts>,
    panel: Tex,
    toggle: Option<Tex>,
    bar: Option<[Tex; 4]>,
    our_favorite: Rgba,
    shared: Rc<RefCell<SliderState>>,
}

/// `Utils.DrawPanel(texture, 2, 0, ...)`: the left edge, the stretched middle and the right edge.
fn draw_panel(batch: &mut UiBatch, tex: Tex, pos: [f32; 2], width: f32, color: Rgba) -> Result<(), UiError> {
    let (w, h) = (tex.size[0] as i32, tex.size[1] as i32);
    let edge = 2;
    batch.draw_at(tex.id, tex.size, Some([0, 0, edge, h]), pos, color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
    batch.draw_at(
        tex.id,
        tex.size,
        Some([edge, 0, w - edge * 2, h]),
        [pos[0] + edge as f32, pos[1]],
        color,
        0.0,
        [0.0; 2],
        [(width - (edge * 2) as f32) / (w - edge * 2) as f32, 1.0],
        0,
        0.0,
    )?;
    batch.draw_at(tex.id, tex.size, Some([w - edge, 0, edge, h]), [pos[0] + width - edge as f32, pos[1]], color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `ChatManager.GetStringSize(font, text, scale)` (a blocked tag measures as nothing).
fn string_size(fonts: &TextFonts, text: &str, scale: f32) -> [f32; 2] {
    chat::string_size_of_text(fonts.font(FontId::ItemStack), &units(text), [scale, scale], -1.0, fonts.break_most).unwrap_or([0.0, 0.0])
}

/// `ChatManager.DrawColorCodedStringWithShadow(sb, ItemStack, text, position, color, 0, zero, scale, maxWidth)` with
/// `GlyphTagHandler.GlyphsScale` = `glyph_scale` around the call.
#[allow(clippy::too_many_arguments)]
fn draw_text(batch: &mut UiBatch, fonts: &TextFonts, text: &str, pos: [f32; 2], color: Rgba, scale: f32, max_width: f32, glyph_scale: f32, input: &TextInput) -> Result<(), UiError> {
    let u = units(text);
    let sc = [scale, scale];
    if max_width < 0.0 && !textdraw::may_need_parsing(&u) {
        return textdraw::draw_with_shadow(batch, fonts, FontId::ItemStack, &u, pos, color, 0.0, [0.0; 2], sc, max_width, 2.0, input).map(|_| ());
    }
    let mut snippets = match chat::parse_message(&u, color) {
        Ok(s) => s,
        Err(_) => return Ok(()),
    };
    chat::convert_normal_snippets(&mut snippets);
    let glyph = GlyphParams { scale: glyph_scale, offset: [0.0, 0.0] };
    let laid = textdraw::layout_glyphs(fonts, FontId::ItemStack, &snippets, sc, max_width, glyph);
    let shadow = multiply_rgba(color, [0, 0, 0, 255]);
    for d in textdraw::SHADOW_DIRECTIONS {
        let p = [pos[0] + d[0] * 2.0, pos[1] + d[1] * 2.0];
        textdraw::draw_snippets_glyphs(batch, fonts, FontId::ItemStack, &laid, p, 0.0, [0.0; 2], sc, Some(shadow), input, glyph)?;
    }
    textdraw::draw_snippets_glyphs(batch, fonts, FontId::ItemStack, &laid, pos, 0.0, [0.0; 2], sc, None, input, glyph)?;
    Ok(())
}

/// The text colour of a hovered or idle item: `Lerp(hovered ? White : Silver, White, hovered ? 0.5 : 0)`.
fn text_color(hovered: bool) -> Rgba {
    color_lerp(if hovered { WHITE } else { SILVER }, WHITE, if hovered { 0.5 } else { 0.0 })
}

/// The panel colour: the item's colour when hovered, else `color.MultiplyRGBA(new Color(180, 180, 180))`.
fn panel_color(color: Rgba, hovered: bool) -> Rgba {
    if hovered {
        color
    } else {
        multiply_rgba(color, [180, 180, 180, 255])
    }
}

impl ControlItem {
    /// `DrawSelf` of the item's class.
    pub fn draw_self(&mut self, id: NodeId, tree: &ElementTree, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let dims = tree.dimensions(id);
        let hovered = tree.get(id).is_mouse_hovering;
        let num = 6.0f32;
        let width = dims.width + 1.0;
        let origin = [dims.x, dims.y];
        let fonts = self.fonts.clone();
        match self.kind {
            ItemKind::Keybinding => {
                let flag = self.listening;
                let mut value = if flag { GOLD } else { text_color_base(hovered) };
                value = color_lerp(value, WHITE, if hovered { 0.5 } else { 0.0 });
                draw_panel(batch, self.panel, origin, width, panel_color(self.color, hovered))?;
                draw_text(batch, &fonts, &self.label, [origin[0] + 8.0, origin[1] + 2.0 + num], value, TEXT_SCALE, width, 1.0, &input.text)?;
                let mut text = self.value_text.clone();
                if text.is_empty() {
                    text = self.none_text.clone();
                    if !flag {
                        value = GRAY80;
                    }
                }
                let size = string_size(&fonts, &text, TEXT_SCALE);
                let mut pos = [dims.x + dims.width - size[0] - 10.0, dims.y + 2.0 + num];
                if matches!(self.input_mode, InputMode::XBoxGamepad | InputMode::XBoxGamepadUI) {
                    pos[1] += -3.0;
                }
                draw_text(batch, &fonts, &text, pos, value, TEXT_SCALE, width, 0.85, &input.text)
            }
            ItemKind::Simple => {
                let value = text_color(hovered);
                draw_panel(batch, self.panel, origin, width, panel_color(self.color, hovered))?;
                let size = string_size(&fonts, &self.label, TEXT_SCALE);
                let pos = [dims.x + dims.width / 2.0 - size[0] / 2.0, origin[1] + 2.0 + num];
                draw_text(batch, &fonts, &self.label, pos, value, TEXT_SCALE, width, 1.0, &input.text)
            }
            ItemKind::Toggle => {
                let value = text_color(hovered);
                draw_panel(batch, self.panel, origin, width, panel_color(self.color, hovered))?;
                draw_text(batch, &fonts, &self.label, [origin[0] + 8.0, origin[1] + 2.0 + num], value, TEXT_SCALE, width, 1.0, &input.text)?;
                let tex = self.toggle.expect("the toggle texture");
                let half = (tex.size[0] as i32 - 2) / 2;
                let src = [if self.on { half + 2 } else { 0 }, 0, half, tex.size[1] as i32];
                let pos = [dims.x + dims.width - half as f32 - 10.0, dims.y + 2.0 + num];
                batch.draw_at(tex.id, tex.size, Some(src), pos, WHITE, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)
            }
            ItemKind::Cycle => {
                let value = text_color(hovered);
                draw_panel(batch, self.panel, origin, width, panel_color(self.color, hovered))?;
                draw_text(batch, &fonts, &self.label, [origin[0] + 8.0, origin[1] + 2.0 + num], value, TEXT_SCALE, width, 1.0, &input.text)?;
                let size = string_size(&fonts, &self.value_text, TEXT_SCALE);
                let pos = [dims.x + dims.width - size[0] - 10.0, dims.y + 2.0 + num];
                draw_text(batch, &fonts, &self.value_text, pos, value, TEXT_SCALE, width, 0.85, &input.text)
            }
            ItemKind::Slider => self.draw_slider(dims, hovered, input, batch),
        }
    }

    fn draw_slider(&mut self, dims: crate::style::CalculatedStyle, hovered: bool, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let num = 6.0f32;
        let id_in_page = slider_id(&self.bind);
        let shared = self.shared.clone();
        let mut st = shared.borrow_mut();
        st.right_hover = -1;
        if !input.left {
            st.right_lock = -1;
        }
        let lock_state = if st.right_lock == id_in_page {
            1
        } else if st.right_lock != -1 {
            2
        } else {
            0
        };
        let width = dims.width + 1.0;
        let origin = [dims.x, dims.y];
        let mut flag = hovered;
        if lock_state == 1 {
            flag = true;
        }
        if lock_state == 2 {
            flag = false;
        }
        let value = color_lerp(if flag { WHITE } else { SILVER }, WHITE, if flag { 0.5 } else { 0.0 });
        draw_panel(batch, self.panel, origin, width, panel_color(self.color, flag))?;
        let fonts = self.fonts.clone();
        draw_text(batch, &fonts, &self.label, [origin[0] + 8.0, origin[1] + 2.0 + num], value, TEXT_SCALE, width, 1.0, &input.text)?;
        let value_position = [dims.x + dims.width - 10.0, dims.y + 10.0 + num];
        let [bar, blip, slider, highlight] = self.bar.expect("the bar textures");
        let (obj, in_bar) = draw_value_bar(batch, [bar, blip, slider, highlight], self.our_favorite, value_position, self.slider_value, lock_state, input.mouse)?;
        st.in_bar = in_bar;
        if st.in_bar || st.right_lock == id_in_page {
            st.right_hover = id_in_page;
            if input.trigger_left && self.allow_editing && !input.using_gamepad && st.right_lock == id_in_page {
                let change = slide(&self.bind, obj);
                st.events.push(ControlsOut::Slider(change));
            }
        }
        if st.right_hover != -1 && st.right_lock == -1 {
            st.right_lock = st.right_hover;
        }
        // `IsMouseHovering && AllowEditing` runs the gamepad action (`HandleSliderHorizontalInput`): not ported (decision 127).
        Ok(())
    }
}

fn text_color_base(hovered: bool) -> Rgba {
    if hovered {
        WHITE
    } else {
        SILVER
    }
}

/// The `sliderIDInPage` of a slider bind (1000 + the vanilla order; the ids only tell the sliders apart).
pub fn slider_id(bind: &str) -> i32 {
    match bind {
        "sp3" => 1000,
        "sp4" => 1001,
        "sp5" => 1002,
        "sp6" => 1003,
        "sp7" => 1004,
        "sp8" => 1005,
        "sp18" => 1007,
        "sp19" => 1008,
        _ => 1006,
    }
}

/// The setter delegate of a slider (`CreatePanel`): the bar fraction becomes the setting.
pub fn slide(bind: &str, fraction: f32) -> SliderChange {
    let setting = match bind {
        "sp18" => {
            let mut t = (fraction * 301.0) as i32;
            if t as f32 == 301.0 {
                t = -1;
            }
            SliderSetting::HotbarRadialHoldTime(t)
        }
        // `(int)Math.Round(MathHelper.Lerp(4f, 12f, f))`: `Math.Round` of a double rounds half to even.
        "sp19" => SliderSetting::InventoryMoveCd(((4.0f32 + (12.0 - 4.0) * fraction) as f64).round_ties_even() as i32),
        _ => SliderSetting::Deadzone(fraction),
    };
    SliderChange { bind: bind.to_string(), fraction, setting }
}

/// `IngameOptions.DrawValueBar(sb, 1, perc, lockState)` with `Utils.ColorLerp_BlackToWhite`: returns the bar fraction under the
/// mouse and `inBar`.
#[allow(clippy::too_many_arguments)]
fn draw_value_bar(batch: &mut UiBatch, texs: [Tex; 4], favorite: Rgba, value_position: [f32; 2], perc: f32, lock_state: i32, mouse: [f32; 2]) -> Result<(f32, bool), UiError> {
    let [bar, blip, slider, highlight] = texs;
    let scale = 1.0f32;
    let v = [bar.size[0] as f32 * scale, bar.size[1] as f32 * scale];
    let vp_x = value_position[0] - (v[0] as i32) as f32;
    let mut rect = [vp_x as i32, value_position[1] as i32 - (v[1] as i32) / 2, v[0] as i32, v[1] as i32];
    let dest = rect;
    batch.draw_rect(bar.id, bar.size, None, rect, WHITE)?;
    let num = 167;
    let num2 = rect[0] as f32 + 5.0 * scale;
    let num3 = rect[1] as f32 + 4.0 * scale;
    for k in 0..num {
        let k = k as f32;
        let color = color_lerp([0, 0, 0, 255], WHITE, k / num as f32);
        batch.draw_at(blip.id, blip.size, None, [num2 + k * scale, num3], color, 0.0, [0.0; 2], [scale, scale], 0, 0.0)?;
    }
    let h = (-5.0 * scale) as i32;
    rect[0] -= h;
    rect[2] += 2 * h;
    let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
    let mut flag = mx >= rect[0] && mx < rect[0] + rect[2] && my >= rect[1] && my < rect[1] + rect[3];
    if lock_state == 2 {
        flag = false;
    }
    if flag || lock_state == 1 {
        batch.draw_rect(highlight.id, highlight.size, None, dest, favorite)?;
    }
    batch.draw_at(
        slider.id,
        slider.size,
        None,
        [num2 + 167.0 * scale * perc, num3 + 4.0 * scale],
        WHITE,
        0.0,
        [0.5 * slider.size[0] as f32, 0.5 * slider.size[1] as f32],
        [scale, scale],
        0,
        0.0,
    )?;
    if mx >= rect[0] && mx <= rect[0] + rect[2] {
        return Ok(((mx - rect[0]) as f32 / rect[2] as f32, flag));
    }
    Ok((if rect[0] >= mx { 0.0 } else { 1.0 }, false))
}

/// `GetFriendlyName()`: the language key of a bind id (`Lang.menu[n]` or a `UI.` key); unknown binds show their own name.
fn friendly_name(bind: &str, texts: &ControlsTexts) -> String {
    let menu = |n: i32| texts.menu(n);
    match bind {
        "MouseLeft" => menu(162),
        "MouseRight" => menu(163),
        "Up" => menu(148),
        "Down" => menu(149),
        "Left" => menu(150),
        "Right" => menu(151),
        "Jump" => menu(152),
        "Throw" => menu(153),
        "Inventory" => menu(154),
        "Grapple" => menu(155),
        "SmartSelect" => menu(160),
        "SmartCursor" => menu(161),
        "QuickMount" => menu(158),
        "QuickHeal" => menu(159),
        "QuickMana" => menu(156),
        "QuickBuff" => menu(157),
        "MapZoomIn" => menu(168),
        "MapZoomOut" => menu(169),
        "MapAlphaUp" => menu(171),
        "MapAlphaDown" => menu(170),
        "MapFull" => menu(173),
        "MapStyle" => menu(172),
        "Hotbar1" => menu(176),
        "Hotbar2" => menu(177),
        "Hotbar3" => menu(178),
        "Hotbar4" => menu(179),
        "Hotbar5" => menu(180),
        "Hotbar6" => menu(181),
        "Hotbar7" => menu(182),
        "Hotbar8" => menu(183),
        "Hotbar9" => menu(184),
        "Hotbar10" => menu(185),
        "HotbarMinus" => menu(174),
        "HotbarPlus" => menu(175),
        "DpadRadial1" => menu(186),
        "DpadRadial2" => menu(187),
        "DpadRadial3" => menu(188),
        "DpadRadial4" => menu(189),
        "RadialHotbar" => menu(190),
        "RadialQuickbar" => menu(244),
        "DpadSnap1" => menu(191),
        "DpadSnap2" => menu(192),
        "DpadSnap3" => menu(193),
        "DpadSnap4" => menu(194),
        "LockOn" => menu(231),
        "ViewZoomIn" => texts.ui("UI.ZoomIn"),
        "ViewZoomOut" => texts.ui("UI.ZoomOut"),
        "ToggleCreativeMenu" => texts.ui("UI.ToggleCreativeMenu"),
        "Loadout1" => texts.ui("UI.Loadout1"),
        "Loadout2" => texts.ui("UI.Loadout2"),
        "Loadout3" => texts.ui("UI.Loadout3"),
        "Dash" => texts.ui("UI.Dash"),
        "NextLoadout" => texts.ui("UI.NextLoadout"),
        "PreviousLoadout" => texts.ui("UI.PreviousLoadout"),
        "ArmorSetAbility" => texts.ui("UI.ArmorSetAbility"),
        "ToggleCameraMode" => texts.ui("UI.ToggleCameraMode"),
        _ => bind.to_string(),
    }
}

/// `GenInput(list)`: the keys joined by "/", as glyph tags for the gamepad modes. An unknown mode gives nothing (the C# switch).
fn gen_input(keys: &[String], mode: InputMode) -> String {
    if keys.is_empty() {
        return String::new();
    }
    match mode {
        InputMode::XBoxGamepad | InputMode::XBoxGamepadUI => keys.iter().map(|k| chat_glyph::glyph_tag_for_key(k)).collect::<Vec<_>>().join("/"),
        InputMode::Keyboard | InputMode::KeyboardUI | InputMode::Mouse => keys.join("/"),
    }
}

fn pan_text(mode: crate::controls_screen::ButtonControlMode, texts: &ControlsTexts) -> String {
    use crate::controls_screen::ButtonControlMode as M;
    match mode {
        M::OnAlways => texts.ui("UI.PanControlMode_OnAlways"),
        M::OffAlways => texts.ui("UI.PanControlMode_OffAlways"),
        M::Hold => texts.ui("UI.PanControlMode_Hold"),
        M::Click => texts.ui("UI.PanControlMode_Click"),
    }
}

/// `ToString("P1")` of a fraction (invariant culture): 0.3 gives "30.0%".
fn percent1(v: f32) -> String {
    format!("{:.1}%", v as f64 * 100.0)
}

/// `GetLerpValue(4, 12, v, clamped: true)`.
fn lerp_value_4_12(v: i32) -> f32 {
    ((v as f32 - 4.0) / (12.0 - 4.0)).clamp(0.0, 1.0)
}

/// The label, the value and the flags of an item, resolved as the `Func<>` getters of `CreatePanel` do.
fn resolve(spec: &ItemSpec, v: &ControlsValues, texts: &ControlsTexts, it: &mut ControlItem) {
    it.allow_editing = v.allow_editing;
    it.listening = v.listening_trigger.as_deref() == Some(spec.bind.as_str()) && spec.slot == ItemSlot::Binding;
    it.none_text = texts.menu(195);
    match spec.slot {
        ItemSlot::HeaderProfile => {
            it.label = v.profile_show_name.clone();
            return;
        }
        ItemSlot::HeaderGlyphStyle => {
            it.label = glyph_style_text(texts, v.glyph_style);
            return;
        }
        ItemSlot::Binding => {}
    }
    let s = &v.sliders;
    let bind = spec.bind.as_str();
    if let Some([_, title, key, _]) = v.mods.iter().find(|k| k[0] == bind) {
        (it.label, it.value_text) = (title.clone(), key.clone());
        return;
    }
    match bind {
        "sp1" => {
            it.label = texts.menu(196);
            it.on = v.bindings.dpad_snap_on();
        }
        "sp2" => {
            it.label = texts.menu(197);
            it.on = v.bindings.dpad_radial_on();
        }
        "sp3" | "sp4" | "sp5" | "sp6" | "sp7" | "sp8" => {
            let (n, val) = match bind {
                "sp3" => (199, s.triggers_deadzone),
                "sp4" => (200, s.interface_deadzone_x),
                "sp5" => (201, s.left_thumbstick_deadzone_x),
                "sp6" => (202, s.left_thumbstick_deadzone_y),
                "sp7" => (203, s.right_thumbstick_deadzone_x),
                _ => (204, s.right_thumbstick_deadzone_y),
            };
            it.label = format!("{} ({})", texts.menu(n), percent1(val));
            it.slider_value = val;
        }
        "sp9" | "sp10" | "sp11" | "sp12" | "sp13" => it.label = texts.menu(86),
        "sp14" | "sp15" | "sp16" | "sp17" => {
            let i = (bind[2..].parse::<usize>().unwrap_or(14)) - 14;
            it.label = texts.menu(205 + i as i32);
            it.on = v.thumbstick_invert[i];
        }
        "sp18" => {
            let h = s.hotbar_radial_hold_time;
            it.label = if h == -1 { texts.menu(228) } else { format!("{} ({:.2}s)", texts.menu(227), h as f32 / 60.0) };
            it.slider_value = if h == -1 { 1.0 } else { h as f32 / 301.0 };
        }
        "sp19" => {
            it.label = format!("{} ({:.2}s)", texts.menu(252), s.inventory_move_cd as f32 / 60.0);
            it.slider_value = lerp_value_4_12(s.inventory_move_cd);
        }
        "sp20" => {
            it.label = texts.ui("UI.DoubleTapDash");
            it.on = v.dash_control == crate::controls_screen::DashPreference::AllowDoubleTap;
        }
        "sp21" | "sp22" => {
            it.label = texts.ui("UI.PanControlMode");
            it.value_text = pan_text(if bind == "sp21" { v.pan_keyboard } else { v.pan_gamepad }, texts);
        }
        _ => {
            it.label = friendly_name(bind, texts);
            it.value_text = gen_input(v.bindings.keys(spec.input_mode, bind), spec.input_mode);
        }
    }
}

/// The real item factory: builds the five item classes and resolves their values each frame.
pub struct RealItems {
    fonts: Rc<TextFonts>,
    panel: Tex,
    toggle: Option<Tex>,
    bar: Option<[Tex; 4]>,
    our_favorite: Rgba,
    shared: Rc<RefCell<SliderState>>,
}

impl RealItems {
    /// The textures are looked up when the item is made: a screen with no toggle or slider item does not need them, but a missing
    /// texture panics (as vanilla's request would fail), so the assets must hold all six.
    pub fn new(assets: &Assets, our_favorite: Rgba) -> Self {
        let find = |n: &str| assets.find(n);
        let bar = match (find(BAR), find(BLIP), find(SLIDER), find(HIGHLIGHT)) {
            (Some(a), Some(b), Some(c), Some(d)) => Some([a, b, c, d]),
            _ => None,
        };
        RealItems { fonts: assets.fonts(), panel: assets.get(PANEL), toggle: find(TOGGLE), bar, our_favorite, shared: Rc::new(RefCell::new(SliderState::default())) }
    }

    /// The slider's shared state (`IngameOptions.rightLock` and the others).
    pub fn slider_state(&self) -> Rc<RefCell<SliderState>> {
        self.shared.clone()
    }
}

impl ControlItemFactory for RealItems {
    fn create(&mut self, tree: &mut ElementTree, spec: &ItemSpec) -> NodeId {
        let kind = match spec.class {
            ItemClass::Keybinding => ItemKind::Keybinding,
            ItemClass::Toggle => ItemKind::Toggle,
            ItemClass::Slider => ItemKind::Slider,
            ItemClass::Simple => ItemKind::Simple,
            ItemClass::Cycle => ItemKind::Cycle,
        };
        if matches!(kind, ItemKind::Toggle) {
            assert!(self.toggle.is_some(), "UI texture not loaded: {TOGGLE}");
        }
        if matches!(kind, ItemKind::Slider) {
            assert!(self.bar.is_some(), "UI texture not loaded: the slider bar textures");
        }
        let item = ControlItem {
            kind,
            color: spec.color,
            input_mode: spec.input_mode,
            bind: spec.bind.clone(),
            label: if spec.class == ItemClass::Keybinding { spec.bind.clone() } else { "???".to_string() },
            value_text: String::new(),
            listening: false,
            on: false,
            slider_value: 0.0,
            allow_editing: true,
            none_text: String::new(),
            fonts: self.fonts.clone(),
            panel: self.panel,
            toggle: self.toggle,
            bar: self.bar,
            our_favorite: self.our_favorite,
            shared: self.shared.clone(),
        };
        debug_assert!(class_of(&spec.bind) == spec.class || spec.slot != ItemSlot::Binding);
        widgets::new_widget(tree, spec.class.class_name(), Widget::ControlItem(Box::new(item)))
    }

    fn refresh(&mut self, tree: &mut ElementTree, node: NodeId, spec: &ItemSpec, values: &ControlsValues, texts: &ControlsTexts) {
        if let Widget::ControlItem(it) = &mut tree.get_mut(node).widget {
            resolve(spec, values, texts, it);
        }
    }

    fn take_events(&mut self) -> Vec<ControlsOut> {
        std::mem::take(&mut self.shared.borrow_mut().events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_list_item::test_support::{open_batch, test_assets};
    use crate::controls_screen::{ButtonControlMode, ControlsInput, ControlsScreen, ControlsTexts};
    use crate::input::{MouseEvent, MouseKind};
    use crate::user_interface::FrameInput;

    fn assets() -> Assets {
        let mut a = test_assets();
        for (n, w, h) in [
            ("Images/UI/Settings_Inputs", 150, 80),
            ("Images/UI/Settings_Inputs_Border", 74, 40),
            ("Images/UI/Settings_Inputs_2", 80, 80),
            ("Images/UI/Settings_Inputs_2_Border", 38, 40),
            (PANEL, 12, 30),
            (TOGGLE, 34, 14),
            (BAR, 178, 16),
            (BLIP, 2, 8),
            (SLIDER, 11, 25),
            (HIGHLIGHT, 178, 16),
        ] {
            a.add(n, w, h);
        }
        a
    }

    fn texts() -> ControlsTexts {
        let mut t = ControlsTexts { keybindings: "Keybindings".into(), back: "Back".into(), glyph_auto: "Auto".into(), ..Default::default() };
        t.lang_menu.insert(195, "Unbound".into());
        t.lang_menu.insert(152, "Jump".into());
        t.lang_menu.insert(196, "Snap".into());
        t.lang_menu.insert(86, "Reset".into());
        t.lang_menu.insert(199, "Triggers".into());
        t
    }

    fn screen(values: ControlsValues) -> ControlsScreen {
        let a = assets();
        ControlsScreen::new(ControlsInput { screen: [1920.0, 1080.0], ui_scale: 1.0, texts: texts(), our_favorite: [255, 231, 69, 255], values, assets: a, factory: None })
    }

    fn frame(mouse: [f32; 2], left: bool) -> FrameInput {
        FrameInput { mouse, left, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false }
    }

    fn find(s: &ControlsScreen, bind: &str, mode: InputMode) -> NodeId {
        s.items().find(|(_, sp)| sp.bind == bind && sp.input_mode == mode).map(|(n, _)| n).expect("item")
    }

    fn item<'a>(s: &'a ControlsScreen, n: NodeId) -> &'a ControlItem {
        match &s.tree().get(n).widget {
            Widget::ControlItem(i) => i,
            _ => panic!("not a control item"),
        }
    }

    fn draw_one(s: &mut ControlsScreen, n: NodeId, input: &DrawInput) -> usize {
        let spec = s.items().find(|(m, _)| *m == n).unwrap().1.clone();
        let vals = s.values.clone();
        let tx = s.texts.clone();
        s.factory.refresh(&mut s.ui.tree, n, &spec, &vals, &tx);
        let mut batch = open_batch();
        let mut w = std::mem::replace(&mut s.ui.tree.get_mut(n).widget, Widget::Plain);
        if let Widget::ControlItem(it) = &mut w {
            it.draw_self(n, &s.ui.tree, input, &mut batch).expect("draw");
        }
        s.ui.tree.get_mut(n).widget = w;
        batch.sprites().len()
    }

    #[test]
    fn the_default_factory_is_the_real_one_and_the_screen_draws_items() {
        let mut s = screen(ControlsValues::default());
        s.open(&frame([0.0, 0.0], false), true);
        let jump = find(&s, "Jump", InputMode::Keyboard);
        assert!(matches!(s.tree().get(jump).widget, Widget::ControlItem(_)));
        let mut batch = open_batch();
        s.draw(&DrawInput::default(), &mut batch).expect("draw");
        // Items sit outside the clipped list area only when hidden; the screen at least draws panels for the items.
        assert!(!batch.sprites().is_empty());
        assert_eq!(item(&s, jump).label, "Jump");
    }

    #[test]
    fn each_class_draws_its_panel_and_parts() {
        let mut s = screen(ControlsValues::default());
        s.open(&frame([0.0, 0.0], false), true);
        let input = DrawInput::default();
        // The fixture fonts have no glyphs, so the text draws nothing: the panel is 3 sprites.
        let key = find(&s, "Jump", InputMode::Keyboard);
        assert_eq!(draw_one(&mut s, key, &input), 3);
        let simple = find(&s, "sp9", InputMode::Keyboard);
        assert_eq!(draw_one(&mut s, simple, &input), 3);
        let cycle = find(&s, "sp21", InputMode::Keyboard);
        assert_eq!(draw_one(&mut s, cycle, &input), 3);
        // The toggle adds its switch picture; the slider adds the bar, 167 blips, the thumb (no highlight when idle).
        let toggle = find(&s, "sp1", InputMode::XBoxGamepad);
        assert_eq!(draw_one(&mut s, toggle, &input), 4);
        let slider = find(&s, "sp3", InputMode::XBoxGamepad);
        assert_eq!(draw_one(&mut s, slider, &input), 3 + 1 + 167 + 1);
    }

    #[test]
    fn the_hover_colour_is_the_item_colour_and_idle_is_multiplied() {
        let c = [73, 94, 171, 230];
        assert_eq!(panel_color(c, true), c);
        assert_eq!(panel_color(c, false), multiply_rgba(c, [180, 180, 180, 255]));
        assert_eq!(text_color(false), SILVER);
        assert_eq!(text_color(true), color_lerp(WHITE, WHITE, 0.5));
        // In a draw: the first sprite's colour follows the hover flag of the element.
        let mut s = screen(ControlsValues::default());
        s.open(&frame([0.0, 0.0], false), true);
        let key = find(&s, "Jump", InputMode::Keyboard);
        let sprite_color = |s: &mut ControlsScreen| {
            let mut batch = open_batch();
            let mut w = std::mem::replace(&mut s.ui.tree.get_mut(key).widget, Widget::Plain);
            if let Widget::ControlItem(it) = &mut w {
                it.draw_self(key, &s.ui.tree, &DrawInput::default(), &mut batch).unwrap();
            }
            s.ui.tree.get_mut(key).widget = w;
            batch.sprites()[0].color
        };
        let idle = sprite_color(&mut s);
        s.ui.tree.get_mut(key).is_mouse_hovering = true;
        let hot = sprite_color(&mut s);
        assert_ne!(hot, idle, "the hovered panel is drawn in the full colour");
        assert!(hot[0] > idle[0] || hot[2] > idle[2]);
    }

    #[test]
    fn labels_values_and_keys_come_from_the_caller_values() {
        let mut v = ControlsValues::default();
        v.bindings.set(InputMode::Keyboard, "Jump", &["Space", "W"]);
        v.bindings.set(InputMode::XBoxGamepad, "Jump", &["A", "B"]);
        v.listening_trigger = Some("Jump".into());
        v.pan_keyboard = ButtonControlMode::Click;
        let mut s = screen(v);
        let mut t = texts();
        t.lang_ui.insert("UI.PanControlMode_Click".into(), "Click".into());
        t.lang_ui.insert("UI.PanControlMode".into(), "Pan".into());
        s.texts = t;
        s.open(&frame([0.0, 0.0], false), true);
        let input = DrawInput::default();
        let kb = find(&s, "Jump", InputMode::Keyboard);
        draw_one(&mut s, kb, &input);
        assert_eq!((item(&s, kb).value_text.as_str(), item(&s, kb).listening), ("Space/W", true));
        let gp = find(&s, "Jump", InputMode::XBoxGamepad);
        draw_one(&mut s, gp, &input);
        // The gamepad keys are glyph tags (A and B are `GlyphIndexes` keys).
        assert!(item(&s, gp).value_text.starts_with("[g:") && item(&s, gp).value_text.contains("/[g:"));
        let none = find(&s, "Up", InputMode::Keyboard);
        draw_one(&mut s, none, &input);
        assert_eq!(item(&s, none).value_text, "");
        assert_eq!(item(&s, none).none_text, "Unbound");
        let cyc = find(&s, "sp21", InputMode::Keyboard);
        draw_one(&mut s, cyc, &input);
        assert_eq!((item(&s, cyc).label.as_str(), item(&s, cyc).value_text.as_str()), ("Pan", "Click"));
        let sl = find(&s, "sp3", InputMode::XBoxGamepad);
        draw_one(&mut s, sl, &input);
        assert_eq!(item(&s, sl).label, "Triggers (30.0%)");
        assert_eq!(item(&s, sl).slider_value, 0.3);
        let sp18 = find(&s, "sp18", InputMode::XBoxGamepad);
        draw_one(&mut s, sp18, &input);
        assert_eq!(item(&s, sp18).slider_value, 16.0 / 301.0);
        let sp19 = find(&s, "sp19", InputMode::XBoxGamepad);
        draw_one(&mut s, sp19, &input);
        assert_eq!(item(&s, sp19).slider_value, 0.25);
        assert_eq!(item(&s, sp19).label, " (0.10s)");
    }

    #[test]
    fn a_click_emits_begin_rebind_and_the_toggle_emits_toggle_option() {
        use crate::controls_screen_c::{ControlsOption, DpadKind};
        let mut s = screen(ControlsValues::default());
        s.open(&frame([0.0, 0.0], false), true);
        let jump = find(&s, "Jump", InputMode::Keyboard);
        let mut out = Vec::new();
        s.handle(&MouseEvent { kind: MouseKind::LeftClick, listening: jump, target: jump, mouse: [0.0; 2], scroll: None }, &mut out);
        assert_eq!(out, vec![ControlsOut::BeginRebind { bind_name: Some("Jump".into()), input_mode: InputMode::Keyboard }]);
        let snap = find(&s, "sp1", InputMode::XBoxGamepad);
        out.clear();
        s.handle(&MouseEvent { kind: MouseKind::LeftClick, listening: snap, target: snap, mouse: [0.0; 2], scroll: None }, &mut out);
        assert_eq!(out, vec![ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Snap, enable: true })]);
        // The toggle's picture follows the caller's value: the "on" frame starts at (34 - 2) / 2 + 2.
        let mut v = s.values.clone();
        for m in [InputMode::XBoxGamepad, InputMode::XBoxGamepadUI] {
            for (i, k) in ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"].iter().enumerate() {
                v.bindings.set(m, &format!("DpadSnap{}", i + 1), &[k]);
            }
        }
        s.set_values(v);
        draw_one(&mut s, snap, &DrawInput::default());
        assert!(item(&s, snap).on);
    }

    #[test]
    fn the_slider_locks_drags_and_emits_slider_events() {
        let mut s = screen(ControlsValues::default());
        s.open(&frame([0.0, 0.0], false), true);
        let gp = s.button_gamepad;
        let mut none = Vec::new();
        s.handle(&MouseEvent { kind: MouseKind::LeftClick, listening: gp, target: gp, mouse: [0.0; 2], scroll: None }, &mut none);
        let sl = find(&s, "sp3", InputMode::XBoxGamepad);
        let d = s.tree().dimensions(sl);
        // The bar ends 10 from the right edge and is 178 wide; its inner part starts 5 in.
        let bar_x = d.x + d.width - 10.0 - 178.0;
        let mouse = [bar_x + 5.0 + 89.0, d.y + 16.0];
        let mut input = DrawInput { mouse, left: true, trigger_left: true, ..Default::default() };
        input.text.mouse = mouse;
        // First frame: the mouse is in the bar, so the lock is taken; the drag writes from the next frame (lock == id).
        draw_one(&mut s, sl, &input);
        assert!(s.take_draw_events().is_empty());
        draw_one(&mut s, sl, &input);
        let ev = s.take_draw_events();
        assert_eq!(ev.len(), 1);
        match &ev[0] {
            ControlsOut::Slider(c) => {
                assert_eq!(c.bind, "sp3");
                assert!((c.fraction - 0.5).abs() < 0.05, "{}", c.fraction);
                assert_eq!(c.setting, SliderSetting::Deadzone(c.fraction));
            }
            e => panic!("{e:?}"),
        }
        // The held slider draws the highlight (bar, 167 blips, highlight, thumb, panel 3).
        assert_eq!(draw_one(&mut s, sl, &input), 3 + 1 + 167 + 1 + 1);
        assert_eq!(s.take_draw_events().len(), 1, "a held drag keeps writing each frame");
        // Mouse released: the lock is cleared and nothing is written.
        input.left = false;
        input.trigger_left = false;
        draw_one(&mut s, sl, &input);
        assert!(s.take_draw_events().is_empty());
        // Not editable: nothing is written while held.
        let mut v = s.values.clone();
        v.allow_editing = false;
        s.set_values(v);
        input.left = true;
        input.trigger_left = true;
        for _ in 0..3 {
            draw_one(&mut s, sl, &input);
        }
        assert!(s.take_draw_events().is_empty());
    }

    #[test]
    fn the_slider_settings_follow_the_setters() {
        assert_eq!(slide("sp18", 1.0).setting, SliderSetting::HotbarRadialHoldTime(-1));
        assert_eq!(slide("sp18", 0.5).setting, SliderSetting::HotbarRadialHoldTime(150));
        assert_eq!(slide("sp19", 0.0).setting, SliderSetting::InventoryMoveCd(4));
        assert_eq!(slide("sp19", 0.5).setting, SliderSetting::InventoryMoveCd(8));
        assert_eq!(slide("sp19", 0.0625).setting, SliderSetting::InventoryMoveCd(4)); // 4.5 rounds half to even
        assert_eq!(slide("sp5", 0.25).setting, SliderSetting::Deadzone(0.25));
    }

    #[test]
    fn the_header_buttons_show_the_profile_and_the_glyph_style() {
        let mut v = ControlsValues::default();
        v.profile_show_name = "Redigit".into();
        let mut s = screen(v);
        s.open(&frame([0.0, 0.0], false), true);
        let input = DrawInput::default();
        let (p, g) = (s.button_profile, s.button_style);
        assert_eq!(draw_one(&mut s, p, &input), 3);
        assert_eq!(item(&s, p).label, "Redigit");
        draw_one(&mut s, g, &input);
        assert_eq!(item(&s, g).label, "Auto");
        // Simple items are centred: the text is placed from the middle of the item.
        let _ = TextInput::default();
    }
}
