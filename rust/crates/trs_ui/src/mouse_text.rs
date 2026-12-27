//! The mouse text (plan 70, 8e1b): vanilla's cache and entry points (`MouseText`, `MouseTextNoOverride`, `MouseTextHackZoom`,
//! Main.cs 20325-20383), the plain text box `MouseTextInner` (20384-20523), layer 33 `DrawInterface_33_MouseText` (46346-46376) with
//! the ruler text, the instrument text `DrawInterface_InstrumentMouseText` (46377-46464) and the deferred pass
//! `DrawPendingMouseText` (45954-45969). Ported 1:1 on `trs_render::ui::UiBatch`, through `textdraw`.
//!
//! Not in this part (each stops the box with `MouseTextError::Blocked`, before anything is drawn):
//! - the item tooltip, when `HoverItem.type > 0` (`MouseText_DrawItemTooltip`, 8e1c);
//! - the buff tooltip, when the entry has a `buffTooltip` (`MouseText_DrawBuffTooltip`, 8e1g).
//! `DrawGamepadInstructions` (layer 35's, 8e1k) is not called by the pending pass. `DisplayAndGetFakeItem` and `ClearHoverItem`
//! write `HoverItem` (an item record, 8e1c): the caller makes those writes; here only the cache and the `mouseText` flag.
//!
//! Client-kept values (UI-only, not in the snapshot; the 2026-12-08 rule): `mouseTextColor` is the caller's pulse, read from
//! `TextInput::pulse` (its copy is `trs_present::npc_draw_boss::MouseTextPulse`); `masterColor` is `MasterColor` here (new in
//! 8e1b, ticked once per tick by `DoUpdate_AnimateCursorColors`, Main.cs 18424); `instrumentMouseFixHack` is
//! `MouseTextState::instrument_fix_hack`; the mouse text cache is `MouseTextState::cache` (`_mouseTextCache`).
//!
//! Inputs (each a caller value, not stored here): `Main.mouseX/Y`, `screenWidth/Height`, `ThickMouse`, the carried item (`mouseItem`),
//! the hover name and rarity (set by the slot hover code), `DiscoR/G/B` (client, 2026-12-11), `mcColor`/`hcColor` (constants), and
//! the player fields of the ruler and the instrument gate (`rulerLine`, `builderAccStatus[0]`, `spectating`, `velocity`,
//! `cursorItemIconID`, `selectedItem`, `mouseInterface`, `musicDist`) and `signHover`.
//!
//! Gaps and decisions are in the 8e1b status (plan 70): the XNA float-to-byte rounding of the constant colours (`RULER_COLOR`,
//! `MC_COLOR`, `HC_COLOR`), and the resolved instrument strings, which the caller gets from `trs_lang` (`resolve`): `trs_ui` does not
//! depend on it.

use trs_render::ui::{UiBatch, UiError};

use crate::chat::Rgba;
use crate::cursor::{self, CursorColor, CursorEnv, CursorOut};
use crate::draw::Assets;
use crate::buff_tooltip::{self, BuffIn};
use crate::item_lines::{get_lines_info, LineEnv, LineText};
use crate::item_tooltip::{draw_item_tooltip, item_name_color, tooltip_rare, ShopIn, ShopText, TooltipDraw, TooltipIn};
use terraria_rs::item_record::ItemRecord;
use crate::textdraw::{self, draw_border_string, draw_with_shadow, FontId, TextFonts, TextInput};

/// `Color(0.24f, 0.8f, 0.9f, 1f)`, the ruler text (Main.cs 46366). The bytes are a truncation of `x * 255`; XNA's rounding for
/// 0.9 (229.5) is to confirm (8e1b decision).
pub const RULER_COLOR: Rgba = [61, 204, 229, 255];
/// `Main.mcColor` = `Color(1f, 0.6f, 0f)` as bytes (the same rounding; exact here: 0.6 * 255 = 153).
pub const MC_COLOR: [u8; 3] = [255, 153, 0];
/// `Main.hcColor` = `Color(1f, 0.15f, 0.1f)` as bytes. 0.1 * 255 = 25.5: truncated to 25 here (to confirm, 8e1b decision).
pub const HC_COLOR: [u8; 3] = [255, 38, 25];

/// `num2` of `MouseTextInner` (Main.cs 20391): the margin the box keeps from the screen edge.
const EDGE_MARGIN: f32 = 40.0;

/// The hack values of `MouseText` (`hackedMouseX`, `hackedMouseY`, `hackedScreenWidth`, `hackedScreenHeight`); -1 is none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hacked {
    pub x: i32,
    pub y: i32,
    pub screen_width: i32,
    pub screen_height: i32,
}

impl Hacked {
    /// All four at -1 (the defaults of `MouseText`).
    pub const NONE: Hacked = Hacked { x: -1, y: -1, screen_width: -1, screen_height: -1 };
}

impl Default for Hacked {
    fn default() -> Self {
        Hacked::NONE
    }
}

/// `_mouseTextCache` (`MouseTextCache`, Main.cs 165). `is_valid` is cleared by `MouseOversClear` (47511), not by the draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseTextCache {
    pub is_valid: bool,
    pub no_override: bool,
    /// `cursorText` (null when `None`: the box draws nothing).
    pub cursor_text: Option<String>,
    /// `buffTooltip` (null or empty when `None`).
    pub buff_tooltip: Option<String>,
    pub rare: i32,
    pub diff: u8,
    pub hacked: Hacked,
}

impl MouseTextCache {
    /// `MouseText(cursorText, buffTooltip, rare, diff, hackedX, hackedY, hackedScreenWidth, hackedScreenHeight, pushWidthX, noOverride)`
    /// (Main.cs 20354-20366): the cache is replaced unless the one held has `noOverride` set. `pushWidthX` is never read by vanilla.
    pub fn set(&mut self, cursor_text: Option<&str>, buff_tooltip: Option<&str>, rare: i32, diff: u8, hacked: Hacked, no_override: bool) {
        if self.no_override {
            return;
        }
        *self = MouseTextCache {
            is_valid: true,
            no_override,
            cursor_text: cursor_text.map(str::to_string),
            buff_tooltip: buff_tooltip.map(str::to_string),
            rare,
            diff,
            hacked,
        };
    }

    /// `MouseText(text, rare, diff)`: the plain overload (hacks at -1, no buff tooltip, no override).
    pub fn text(&mut self, cursor_text: &str, rare: i32, diff: u8) {
        self.set(Some(cursor_text), None, rare, diff, Hacked::NONE, false);
    }

    /// The two flags `MouseOversClear` resets (Main.cs 47511-47512).
    pub fn clear(&mut self) {
        self.is_valid = false;
        self.no_override = false;
    }
}

/// `Main.masterColor` and `masterColorDir`: the Rarity -13 pulse, a client value ticked once per tick. Starts at 1 and +1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasterColor {
    pub value: f32,
    pub dir: i32,
}

impl Default for MasterColor {
    fn default() -> Self {
        MasterColor { value: 1.0, dir: 1 }
    }
}

impl MasterColor {
    /// The `masterColor` part of `DoUpdate_AnimateCursorColors` (Main.cs 18424-18434).
    pub fn update(&mut self) {
        self.value += self.dir as f32 * 0.05f32;
        if self.value > 1.0 {
            self.value = 1.0;
            self.dir = -1;
        }
        if self.value < 0.0 {
            self.value = 0.0;
            self.dir = 1;
        }
    }
}

/// The client state of the mouse text: the cache, the instrument fix counter and the master pulse.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseTextState {
    pub cache: MouseTextCache,
    /// `instrumentMouseFixHack` (Main.cs 46384-46390): frames to wait after the instrument gate closes.
    pub instrument_fix_hack: i32,
    pub master: MasterColor,
}

/// The per-frame inputs of the plain box (`MouseTextInner`, and the colour of `baseColor`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxEnv {
    /// `Main.mouseX`, `Main.mouseY` (the UI scale).
    pub mouse: [i32; 2],
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen: [i32; 2],
    /// `Main.ThickMouse`: the cursor has a border, so the box moves 6 px further.
    pub thick_mouse: bool,
    /// `mouseItem.IsAir`: a carried item moves the box 34 px further.
    pub mouse_item_air: bool,
    /// `Main.mouseNPCType` (-1 for none): an NPC under the mouse hides the text.
    pub mouse_npc_type: i32,
    /// `Main.HoverItem.type`: an item tooltip takes the box (8e1c).
    pub hover_item_type: i32,
    /// `Main.masterColor` (`MasterColor::value`).
    pub master_color: f32,
    /// `Main.DiscoR`, `DiscoG`, `DiscoB` (client values, 2026-12-11).
    pub disco: [i32; 3],
    /// `Main.mcColor` and `Main.hcColor` as bytes (`MC_COLOR`, `HC_COLOR`).
    pub mc_color: [u8; 3],
    pub hc_color: [u8; 3],
}

/// The text box as vanilla draws it: the text, its position (ints, as `new Vector2(X, Y)`), its measured size and its colour.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub text: String,
    pub pos: [i32; 2],
    pub size: [f32; 2],
    pub color: Rgba,
}

/// Why the box did not draw. `Blocked` is a port stop (a later part is missing), not a vanilla outcome.
#[derive(Debug)]
pub enum MouseTextError {
    Blocked(&'static str),
    Draw(UiError),
}

impl From<UiError> for MouseTextError {
    fn from(e: UiError) -> Self {
        MouseTextError::Draw(e)
    }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The colour of the box (`baseColor` in `MouseTextInner`, Main.cs 20437-20507): the rarity's colour scaled by the pulse
/// `n = mouseTextColor / 255`, the alpha is the pulse; then the difficulty colour (`diff` 1 and 2) replaces it.
pub fn rare_color(rare: i32, diff: u8, pulse: u8, env: &BoxEnv) -> Rgba {
    let p = pulse;
    let n = p as f32 / 255f32;
    // `(byte)(v * num3)`: a truncating cast of a value below 256.
    let m = |v: f32| (v * n) as u8;
    let mut c: Rgba = [p, p, p, p];
    c = match rare {
        -13 => [m(255.0), (env.master_color * 200f32 * n) as u8, 0, p],
        -12 => [
            (env.disco[0] as f32 * n) as u8,
            (env.disco[1] as f32 * n) as u8,
            (env.disco[2] as f32 * n) as u8,
            p,
        ],
        -11 => [m(255.0), m(175.0), m(0.0), p],
        -10 => [m(65.0), m(255.0), m(110.0), p],
        -1 => [m(130.0), m(130.0), m(130.0), p],
        1 => [m(150.0), m(150.0), m(255.0), p],
        2 => [m(150.0), m(255.0), m(150.0), p],
        3 => [m(255.0), m(200.0), m(150.0), p],
        4 => [m(255.0), m(150.0), m(150.0), p],
        5 => [m(255.0), m(150.0), m(255.0), p],
        6 => [m(210.0), m(160.0), m(255.0), p],
        7 => [m(150.0), m(255.0), m(10.0), p],
        8 => [m(255.0), m(255.0), m(10.0), p],
        9 => [m(5.0), m(200.0), m(255.0), p],
        10 => [m(255.0), m(40.0), m(100.0), p],
        r if r >= 11 => [m(180.0), m(40.0), m(255.0), p],
        _ => c,
    };
    match diff {
        1 => c = [m(env.mc_color[0] as f32), m(env.mc_color[1] as f32), m(env.mc_color[2] as f32), p],
        2 => c = [m(env.hc_color[0] as f32), m(env.hc_color[1] as f32), m(env.hc_color[2] as f32), p],
        _ => {}
    }
    c
}

/// `MouseTextInner` up to the draw (Main.cs 20384-20523): the early returns, the position (the mouse, the hacks, `ThickMouse`, the
/// carried item), the clamp to the screen (or the hacked screen), and the colour. `Ok(None)` when nothing draws; `Err` when a later
/// part must draw instead (the item tooltip, the buff tooltip).
pub fn box_origin(cache: &MouseTextCache, env: &BoxEnv) -> Option<[i32; 2]> {
    cache.cursor_text.as_ref()?;
    if env.mouse_npc_type > -1 {
        return None;
    }
    let h = cache.hacked;
    let (mut x, mut y) = (env.mouse[0] + 14, env.mouse[1] + 14);
    if h.x != -1 && h.y != -1 {
        x = h.x + 10;
        y = h.y + 10;
    }
    if env.thick_mouse {
        x += 6;
        y += 6;
    }
    if !env.mouse_item_air {
        x += 34;
    }
    Some([x, y])
}

/// The plain box with no tooltip inputs (the item and buff tooltips stop it with `Blocked`; `draw_mouse_text_inner` takes them).
pub fn plain_box(fonts: &TextFonts, cache: &MouseTextCache, env: &BoxEnv, pulse: u8) -> Result<Option<TextBox>, MouseTextError> {
    let Some(origin) = box_origin(cache, env) else {
        return Ok(None);
    };
    if env.hover_item_type > 0 {
        return Err(MouseTextError::Blocked("the item tooltip (MouseText_DrawItemTooltip, 8e1c): no hover inputs given"));
    }
    if cache.buff_tooltip.as_deref().is_some_and(|b| !b.is_empty()) {
        return Err(MouseTextError::Blocked("the buff tooltip (MouseText_DrawBuffTooltip, 8e1g): no buff inputs given"));
    }
    Ok(Some(place_text(fonts, cache, env, pulse, origin)))
}

/// The clamp of the plain box to the screen (or the hacked screen) and its colour, for the text at `origin` (Main.cs 20471-20523).
pub fn place_text(fonts: &TextFonts, cache: &MouseTextCache, env: &BoxEnv, pulse: u8, origin: [i32; 2]) -> TextBox {
    let text = cache.cursor_text.as_deref().unwrap_or("");
    let [mut x, mut y] = origin;
    let h = cache.hacked;
    let size = textdraw::measure(fonts, FontId::MouseText, &units(text));
    // The clamp uses the hacked screen when both hacks are set, else the screen (vanilla's two branches).
    let (limit_w, limit_h) = if h.screen_height != -1 && h.screen_width != -1 {
        (h.screen_width, h.screen_height)
    } else {
        (env.screen[0], env.screen[1])
    };
    if x as f32 + size[0] + EDGE_MARGIN > limit_w as f32 {
        x = (limit_w as f32 - size[0] - EDGE_MARGIN) as i32;
    }
    if y as f32 + size[1] + EDGE_MARGIN > limit_h as f32 {
        y = (limit_h as f32 - size[1] - EDGE_MARGIN) as i32;
    }
    let color = rare_color(cache.rare, cache.diff, pulse, env);
    TextBox { text: text.to_string(), pos: [x, y], size, color }
}

/// The item tooltip's inputs when `HoverItem` is set: the record, the strings, the shop state and the frame's flags. The lines are
/// `get_lines_info` on `line_env` (its `name_color` is replaced by the box's colour, see `draw_mouse_text_inner`).
pub struct HoverItemIn<'a> {
    pub item: &'a ItemRecord,
    pub line_env: &'a LineEnv,
    pub text: &'a dyn LineText,
    pub shop: &'a ShopIn,
    pub shop_text: &'a ShopText,
    /// `SettingsEnabled_OpaqueBoxBehindTooltips`.
    pub opaque_box: bool,
    /// `NewCraftingUI.Visible` (its lines are 8d6: a port stop when set).
    pub crafting_visible: bool,
}

/// The tooltip inputs of `MouseTextInner` that the caller gives (none for the plain box).
#[derive(Default)]
pub struct BoxExtras<'a> {
    pub hover_item: Option<HoverItemIn<'a>>,
    /// The buff tooltip's banner inputs (8e1g), needed when the cache has a buff tooltip.
    pub buff: Option<BuffIn<'a>>,
}

/// What `MouseTextInner` drew: nothing, the plain box, or the item tooltip.
#[derive(Debug, Clone, PartialEq)]
pub enum MouseTextDraw {
    Nothing,
    Text(TextBox),
    Item(TooltipDraw),
}

/// `MouseTextInner` with every tooltip (Main.cs 20384-20523): the item tooltip when `HoverItem` is set (it returns before the plain
/// box), else the plain box. The item's name colour is `item_name_color(tooltip_rare(item.rare, expert), info's diff)`, the
/// shell's rule (Main.cs 20524-20533). Errors are port stops (missing inputs, a crafting tooltip, a custom currency price).
pub fn draw_mouse_text_inner(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    cache: &MouseTextCache,
    env: &BoxEnv,
    input: &TextInput,
    extras: &BoxExtras,
) -> Result<MouseTextDraw, MouseTextError> {
    let Some(origin) = box_origin(cache, env) else {
        return Ok(MouseTextDraw::Nothing);
    };
    if env.hover_item_type > 0 {
        let Some(h) = extras.hover_item.as_ref() else {
            return Err(MouseTextError::Blocked("the item tooltip (MouseText_DrawItemTooltip, 8e1c): no hover inputs given"));
        };
        let mut line_env = h.line_env.clone();
        line_env.name_color = item_name_color(tooltip_rare(h.item.rare, h.item.expert != 0), cache.diff, env);
        let mut lines = get_lines_info(h.item, &line_env, h.text)?;
        let tin = TooltipIn {
            x: origin[0],
            y: origin[1],
            opaque_box: h.opaque_box,
            crafting_visible: h.crafting_visible,
            shop: h.shop,
            shop_text: h.shop_text,
        };
        return Ok(MouseTextDraw::Item(draw_item_tooltip(batch, assets, fonts, &mut lines, env, input, &tin)?));
    }
    // The buff tooltip (8e1g) draws first and moves the origin (its `ref X, ref Y`), then the plain box is clamped and drawn.
    let mut origin = origin;
    if let Some(buff) = cache.buff_tooltip.as_deref().filter(|b| !b.is_empty()) {
        let Some(banners) = extras.buff.as_ref() else {
            return Err(MouseTextError::Blocked("the buff tooltip (MouseText_DrawBuffTooltip, 8e1g): no buff inputs given"));
        };
        let size = textdraw::measure(fonts, FontId::MouseText, &units(cache.cursor_text.as_deref().unwrap_or("")));
        let (mut x, mut y) = (origin[0], origin[1]);
        buff_tooltip::draw_buff_tooltip(batch, fonts, buff, &mut x, &mut y, size, env, input.pulse, banners)?;
        origin = [x, y];
    }
    let b = place_text(fonts, cache, env, input.pulse, origin);
    Ok(MouseTextDraw::Text(draw_text_box(batch, fonts, b, input)?))
}

/// The plain box's draw (`DrawColorCodedStringWithShadow`, spread 2): the text at its position in its colour, with the shadow.
fn draw_text_box(batch: &mut UiBatch, fonts: &TextFonts, b: TextBox, input: &TextInput) -> Result<TextBox, MouseTextError> {
    let text = units(&b.text);
    let pos = [b.pos[0] as f32, b.pos[1] as f32];
    match draw_with_shadow(batch, fonts, FontId::MouseText, &text, pos, b.color, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, input)? {
        Ok(()) => Ok(b),
        Err(_) => Err(MouseTextError::Blocked("a text tag the chat parse cannot draw yet")),
    }
}

/// `MouseTextInner` with its draw: `ChatManager.DrawColorCodedStringWithShadow(font, text, pos, color, 0, Zero, One)` (spread 2).
/// The pulse is `input.pulse` (`mouseTextColor`).
pub fn draw_plain_box(batch: &mut UiBatch, fonts: &TextFonts, cache: &MouseTextCache, env: &BoxEnv, input: &TextInput) -> Result<Option<TextBox>, MouseTextError> {
    let Some(b) = plain_box(fonts, cache, env, input.pulse)? else {
        return Ok(None);
    };
    Ok(Some(draw_text_box(batch, fonts, b, input)?))
}

/// The instrument's language key for the item `type_` at `music_dist` (Main.cs 46377-46464), or `None` for a non-instrument.
/// The guitars (4057, 4372, 4715) split the distance into six bands; the drum kit (4673) into ten. The caller resolves the key with
/// `Language.GetTextValue` (vanilla calls it twice; the second call is the identity on a resolved value).
pub fn instrument_key(type_: i32, music_dist: f32) -> Option<&'static str> {
    match type_ {
        4057 | 4372 | 4715 => {
            let num4 = 1f32 / 6f32;
            Some(if music_dist > num4 * 5f32 {
                "GameUI.GuitarEm"
            } else if music_dist > num4 * 4f32 {
                "GameUI.GuitarD"
            } else if music_dist > num4 * 3f32 {
                "GameUI.GuitarC"
            } else if music_dist > num4 * 2f32 {
                "GameUI.GuitarBm"
            } else if music_dist > num4 * 1f32 {
                "GameUI.GuitarAm"
            } else {
                "GameUI.GuitarG"
            })
        }
        4673 => {
            let num2 = 1f32 / 10f32;
            Some(if music_dist > num2 * 9f32 {
                "GameUI.DrumCymbol"
            } else if music_dist > num2 * 8f32 {
                "GameUI.DrumCymbol1"
            } else if music_dist > num2 * 7f32 {
                "GameUI.DrumHiHat"
            } else if music_dist > num2 * 6f32 {
                "GameUI.DrumClosedHiHat"
            } else if music_dist > num2 * 5f32 {
                "GameUI.DrumFloorTom"
            } else if music_dist > num2 * 4f32 {
                "GameUI.DrumTamaSnare"
            } else if music_dist > num2 * 3f32 {
                "GameUI.DrumTomHigh"
            } else if music_dist > num2 * 2f32 {
                "GameUI.DrumTomMid"
            } else if music_dist > num2 * 1f32 {
                "GameUI.DrumTomLow"
            } else {
                "GameUI.DrumKick"
            })
        }
        _ => None,
    }
}

/// The inputs of the instrument gate (Main.cs 46380-46383) and of the item it names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstrumentIn {
    /// `Main.signHover` (-1 for none).
    pub sign_hover: i32,
    /// `LocalPlayer.cursorItemIconID`.
    pub cursor_item_icon_id: i32,
    /// `LocalPlayer.selectedItem`.
    pub selected_item: i32,
    /// `LocalPlayer.inventory[selectedItem].type`.
    pub selected_item_type: i32,
    /// `LocalPlayer.rulerLine && LocalPlayer.builderAccStatus[0] == 0`.
    pub ruler_builder: bool,
    /// `LocalPlayer.mouseInterface`.
    pub mouse_interface: bool,
    /// `LocalPlayer.musicDist` (the player record's field, not in the snapshot: a gap in 8e1b).
    pub music_dist: f32,
}

/// `DrawInterface_InstrumentMouseText`'s gate and key (Main.cs 46378-46392): `Some(key)` when an instrument names the mouse text.
/// A closed gate sets `instrumentMouseFixHack` to 3; an open gate with the counter above 0 counts it down and draws nothing.
/// `cache_valid` is `_mouseTextCache.isValid` at this point of the frame (the hover text of layer 33 blocks the instrument).
pub fn instrument_text(fix_hack: &mut i32, cache_valid: bool, i: &InstrumentIn) -> Option<&'static str> {
    if cache_valid || i.sign_hover > -1 || i.cursor_item_icon_id > 0 || i.selected_item == 58 || i.ruler_builder || i.mouse_interface {
        *fix_hack = 3;
        return None;
    }
    if *fix_hack > 0 {
        *fix_hack -= 1;
        return None;
    }
    instrument_key(i.selected_item_type, i.music_dist)
}

/// `LocalPlayer.rulerLine`, `builderAccStatus[0]`, `spectating`, `velocity` and `rulerLineDisplayValues` for the ruler text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerIn {
    pub on: bool,
    pub builder_acc0: i32,
    pub spectating: i32,
    pub velocity: [f32; 2],
    /// `Main.rulerLineDisplayValues` (X and Y).
    pub values: [i32; 2],
}

/// The inputs of layer 33 (`DrawInterface_33_MouseText`).
#[derive(Clone, Debug, PartialEq)]
pub struct Layer33In {
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    /// `Main.MouseScreen`.
    pub mouse_screen: [f32; 2],
    /// `mouseItem.stack`: at 0 or below, layer 33 zeroes `mouseItem.type` (the caller applies `zero_mouse_item_type`).
    pub mouse_item_stack: i32,
    /// `MouseDisplayItem.IsAir` (the fake cursor item, else `mouseItem`).
    pub display_item_air: bool,
    /// `hoverItemName` and `rare`.
    pub hover_name: Option<(String, i32)>,
    /// `SettingsEnabled_OpaqueBoxBehindTooltips`: the hover text takes the mouse position +6 as its hack.
    pub opaque_box: bool,
    pub ruler: RulerIn,
    pub instrument: InstrumentIn,
}

/// What layer 33 writes besides the cache and the draws.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Layer33Out {
    /// `mouseItem.type = 0` (the stack is 0 or below).
    pub zero_mouse_item_type: bool,
    /// `mouseText = true` (the hover name branch).
    pub mouse_text: bool,
    /// `LocalPlayer.cursorItemIconEnabled = false` (the hover name branch), `None` when not written.
    pub cursor_item_icon_enabled: Option<bool>,
}

/// `DrawInterface_33_MouseText` (Main.cs 46346-46376). The order is vanilla's: the hover name sets the cache first, then the ruler
/// text is drawn, then the instrument is tried (it is blocked by the cache the hover name just set). `resolve` gives the English
/// text of an instrument key (`trs_lang`, the caller's).
pub fn draw_mouse_text_layer(
    batch: &mut UiBatch,
    fonts: &TextFonts,
    state: &mut MouseTextState,
    i: &Layer33In,
    resolve: &dyn Fn(&str) -> String,
    input: &TextInput,
) -> Result<Layer33Out, UiError> {
    let mut out = Layer33Out { zero_mouse_item_type: i.mouse_item_stack <= 0, ..Layer33Out::default() };
    if let Some((name, rare)) = &i.hover_name {
        if !name.is_empty() && i.display_item_air {
            out.cursor_item_icon_enabled = Some(false);
            let hacked = if i.opaque_box {
                Hacked { x: i.mouse[0] + 6, y: i.mouse[1] + 6, screen_width: -1, screen_height: -1 }
            } else {
                Hacked::NONE
            };
            state.cache.set(Some(name), None, *rare, 0, hacked, false);
            out.mouse_text = true;
        }
    }
    if i.ruler.on && i.ruler.builder_acc0 == 0 && i.ruler.spectating < 0 {
        let v = &i.ruler.velocity;
        if (v[0] * v[0] + v[1] * v[1]).sqrt() <= 6.0 {
            let num = i.ruler.values[0].abs() + 1;
            let num2 = i.ruler.values[1].abs() + 1;
            if num > 1 || num2 > 1 {
                // `Utils.DrawBorderString(sb, num + "x" + num2, MouseScreen + (16, 0), color, 1f, 0f, 0.8f)`: digits only, no tag.
                let pos = [i.mouse_screen[0] + 16.0, i.mouse_screen[1]];
                let _ = draw_border_string(batch, fonts, &format!("{num}x{num2}"), pos, RULER_COLOR, 1.0, 0.0, 0.8, -1, input)?;
            }
        }
    }
    let valid = state.cache.is_valid;
    if let Some(key) = instrument_text(&mut state.instrument_fix_hack, valid, &i.instrument) {
        let text = resolve(key);
        state.cache.set(Some(&text), None, 0, 0, Hacked::NONE, false);
    }
    Ok(out)
}

/// What the pending pass draws besides the box: the cursor (layer 36, drawn again over the text) and its outputs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingOut {
    pub text: Option<TextBox>,
    /// The item tooltip, when a hover item took the box (`text` is then `None`).
    pub item: Option<TooltipDraw>,
    pub cursor: Option<CursorOut>,
}

/// `DrawPendingMouseText` (Main.cs 45954-45969) without `DrawGamepadInstructions` (8e1k). Only when the cache is valid: the box, then
/// the cursor again (unless the map is full screen), then `noOverride` is cleared. The caller begins the batch (Deferred, AlphaBlend,
/// LinearClamp, the UI matrix), as vanilla does.
#[allow(clippy::too_many_arguments)]
pub fn draw_pending_mouse_text(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    state: &mut MouseTextState,
    env: &BoxEnv,
    cursor_env: &CursorEnv,
    cc: &CursorColor,
    map_fullscreen: bool,
    input: &TextInput,
) -> Result<PendingOut, MouseTextError> {
    draw_pending_mouse_text_with(batch, assets, fonts, state, env, cursor_env, cc, map_fullscreen, input, &BoxExtras::default())
}

/// `DrawPendingMouseText` with the tooltip inputs (`extras`): the box is `draw_mouse_text_inner`'s (item, text or nothing).
#[allow(clippy::too_many_arguments)]
pub fn draw_pending_mouse_text_with(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    state: &mut MouseTextState,
    env: &BoxEnv,
    cursor_env: &CursorEnv,
    cc: &CursorColor,
    map_fullscreen: bool,
    input: &TextInput,
    extras: &BoxExtras,
) -> Result<PendingOut, MouseTextError> {
    let mut out = PendingOut::default();
    if !state.cache.is_valid {
        return Ok(out);
    }
    match draw_mouse_text_inner(batch, assets, fonts, &state.cache, env, input, extras)? {
        MouseTextDraw::Text(b) => out.text = Some(b),
        MouseTextDraw::Item(d) => out.item = Some(d),
        MouseTextDraw::Nothing => {}
    }
    if !map_fullscreen {
        out.cursor = Some(cursor::cursor_layer(batch, assets, cursor_env, cc)?);
    }
    state.cache.no_override = false;
    Ok(out)
}

/// `DisplayAndGetFakeItem` and `ClearHoverItem` do not touch the cache: the mouse text part is `MouseText("", 0, 0)` and
/// `mouseText = true`. Returns the `mouseText` flag the caller sets.
pub fn display_fake_item_text(state: &mut MouseTextState) -> bool {
    state.cache.text("", 0, 0);
    true
}

/// Test fixtures shared with `item_tooltip`: a synthetic font set (one glyph per printable ASCII character) and the cursor textures.
#[cfg(test)]
pub(crate) mod test_support {
    use std::rc::Rc;

    use trs_assets::font::{Font, Glyph};

    use crate::draw::Assets;
    use crate::textdraw::{FontEntry, TextFonts};

    /// The content sizes of `Images/UI/Cursor_0` to `Cursor_17` (the cursor tests' table, 8e1a).
const CURSOR_SIZES: [(u32, u32); 18] = [
    (14, 14), (14, 14), (22, 24), (20, 20), (18, 18), (18, 18), (20, 20), (20, 20), (22, 22), (22, 22), (22, 22), (18, 18),
    (18, 18), (46, 22), (46, 22), (22, 22), (22, 22), (22, 22),
];

/// Five fonts with one glyph per printable ASCII character: 6 px advance, no spacing, 16 px lines. The glyph page is a texture
/// of the assets, so the text draws record glyph runs.
pub fn fonts(a: &mut Assets) -> Rc<TextFonts> {
    let page = a.add("Font/Synthetic/0", 64, 64);
    let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
    let entries = (0..5)
        .map(|_| {
            let mut glyphs = std::collections::HashMap::new();
            for c in 0x20u8..=0x7E {
                glyphs.insert(c as char, Glyph { page: 0, src: [0, 0, 6, 8], padding: [0, 0, 0, 8], kerning: [0.0, 6.0, 0.0] });
            }
            FontEntry {
                font: Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 16, default_char: ' ' },
                pages: vec![(page.id, page.size)],
            }
        })
        .collect();
    TextFonts::new(entries, glyph, false)
}

pub fn assets() -> Assets {
    let mut a = Assets::new();
    for (i, (w, h)) in CURSOR_SIZES.iter().enumerate() {
        a.add(&format!("Images/UI/Cursor_{i}"), *w, *h);
    }
    a
}
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::ui::UiCall;
    use trs_render::{Blend, SpriteSampler};

    use crate::cursor::GamepadCursor;
    use super::test_support::{assets, fonts};

    fn env() -> BoxEnv {
        BoxEnv {
            mouse: [300, 200],
            screen: [1280, 720],
            thick_mouse: false,
            mouse_item_air: true,
            mouse_npc_type: -1,
            hover_item_type: 0,
            master_color: 1.0,
            disco: [255, 255, 255],
            mc_color: MC_COLOR,
            hc_color: HC_COLOR,
        }
    }

    fn input(pulse: u8) -> TextInput {
        TextInput { pulse, mouse: [300.0, 200.0], glyph_time: 0.0 }
    }

    fn cache(text: &str) -> MouseTextCache {
        let mut c = MouseTextCache::default();
        c.text(text, 0, 0);
        c
    }

    fn cursor_env() -> CursorEnv {
        CursorEnv {
            mouse: [300, 200],
            cursor_override: -1,
            smart: false,
            housing: None,
            border: [0, 0, 0, 0],
            time_hourly: 0.0,
            rainbow: false,
            game_menu: false,
            grabbing_sun_moon: false,
            camera_tracking: false,
            dead: false,
            ghost: false,
            spectating: -1,
            mouse_interface: false,
            gamepad: GamepadCursor::default(),
        }
    }

    fn width(fonts: &TextFonts, text: &str) -> f32 {
        textdraw::measure(fonts, FontId::MouseText, &units(text))[0]
    }

    // ----- colours -----

    #[test]
    fn rarity_colour_scales_by_the_pulse_and_takes_its_alpha() {
        // Rarity -1 is (130,130,130); at pulse 127 the factor is 127/255 and the alpha is the pulse: 130 * 0.498 = 64.7 -> 64.
        assert_eq!(rare_color(-1, 0, 127, &env()), [64, 64, 64, 127]);
        // Rarity 1 at full pulse is (150,150,255) with alpha 255.
        assert_eq!(rare_color(1, 0, 255, &env()), [150, 150, 255, 255]);
    }

    #[test]
    fn rarity_zero_and_unknown_rarities_draw_the_pulse_grey() {
        assert_eq!(rare_color(0, 0, 255, &env()), [255, 255, 255, 255]);
        assert_eq!(rare_color(-5, 0, 255, &env()), [255, 255, 255, 255]);
    }

    #[test]
    fn master_and_disco_rarities_read_their_client_values() {
        let mut e = env();
        e.master_color = 0.5;
        // -13: (255, 0.5 * 200, 0) at full pulse.
        assert_eq!(rare_color(-13, 0, 255, &e), [255, 100, 0, 255]);
        e.disco = [10, 20, 30];
        assert_eq!(rare_color(-12, 0, 255, &e), [10, 20, 30, 255]);
    }

    #[test]
    fn eleven_and_up_share_the_top_colour() {
        assert_eq!(rare_color(11, 0, 255, &env()), [180, 40, 255, 255]);
        assert_eq!(rare_color(13, 0, 255, &env()), [180, 40, 255, 255]);
    }

    #[test]
    fn difficulty_colours_replace_the_rarity_colour() {
        assert_eq!(rare_color(3, 1, 255, &env()), [255, 153, 0, 255]);
        assert_eq!(rare_color(3, 2, 255, &env()), [255, 38, 25, 255]);
    }

    // ----- cache -----

    #[test]
    fn mouse_text_keeps_the_cache_while_no_override_is_set() {
        let mut c = MouseTextCache::default();
        c.set(Some("A"), None, 0, 0, Hacked::NONE, true);
        c.text("B", 0, 0);
        assert_eq!(c.cursor_text.as_deref(), Some("A"));
        assert!(c.no_override);
        c.clear();
        assert!(!c.is_valid && !c.no_override);
        c.text("B", 0, 0);
        assert_eq!(c.cursor_text.as_deref(), Some("B"));
        assert!(c.is_valid);
    }

    #[test]
    fn master_colour_steps_by_five_hundredths_between_zero_and_one() {
        let mut m = MasterColor::default();
        m.update();
        assert!((m.value - 1.0).abs() < 1e-6, "clamped at the top, turning down");
        assert_eq!(m.dir, -1);
        for _ in 0..20 {
            m.update();
        }
        assert!(m.value.abs() < 1e-6 && m.dir == 1, "bottom at 0, turning up: {m:?}");
    }

    // ----- placement -----

    #[test]
    fn plain_box_sits_14_px_from_the_mouse() {
        let f = fonts(&mut assets());
        let b = plain_box(&f, &cache("abc"), &env(), 255).unwrap().unwrap();
        assert_eq!(b.pos, [314, 214]);
        assert_eq!(b.text, "abc");
    }

    #[test]
    fn thick_cursor_and_carried_item_move_the_box() {
        let f = fonts(&mut assets());
        let mut e = env();
        e.thick_mouse = true;
        e.mouse_item_air = false;
        // 300 + 14 + 6 + 34 and 200 + 14 + 6.
        assert_eq!(plain_box(&f, &cache("abc"), &e, 255).unwrap().unwrap().pos, [354, 220]);
    }

    #[test]
    fn hacked_position_replaces_the_mouse_offset() {
        let f = fonts(&mut assets());
        let mut c = MouseTextCache::default();
        c.set(Some("abc"), None, 0, 0, Hacked { x: 100, y: 50, screen_width: -1, screen_height: -1 }, false);
        // X = hackedX + 10, Y = hackedY + 10 (the mouse is not used).
        assert_eq!(plain_box(&f, &c, &env(), 255).unwrap().unwrap().pos, [110, 60]);
    }

    #[test]
    fn box_is_clamped_to_the_screen_with_the_40_px_margin() {
        let f = fonts(&mut assets());
        let mut e = env();
        e.mouse = [1270, 700];
        let b = plain_box(&f, &cache("abcdef"), &e, 255).unwrap().unwrap();
        let w = width(&f, "abcdef");
        assert_eq!(b.size[0], w);
        // X = 1284 + w + 40 > 1280: X = (1280 - w - 40); Y = 714 + 16 + 40 > 720: Y = 720 - 16 - 40.
        assert_eq!(b.pos[0], (1280.0 - w - 40.0) as i32);
        assert_eq!(b.pos[1], 720 - 16 - 40);
    }

    #[test]
    fn hacked_screen_replaces_the_screen_for_the_clamp() {
        let f = fonts(&mut assets());
        let mut c = MouseTextCache::default();
        c.set(Some("abcdef"), None, 0, 0, Hacked { x: 500, y: 300, screen_width: 600, screen_height: 400 }, false);
        let b = plain_box(&f, &c, &env(), 255).unwrap().unwrap();
        let w = width(&f, "abcdef");
        // 510 + w + 40 > 600 when w > 50 is false; here w = 36: 510 + 36 + 40 = 586 <= 600, no clamp in X.
        assert_eq!(b.pos[0], 510);
        assert_eq!(b.pos[1], 310);
        assert!(510.0 + w + 40.0 <= 600.0);
    }

    #[test]
    fn an_npc_under_the_mouse_or_no_text_draws_nothing() {
        let f = fonts(&mut assets());
        let mut e = env();
        e.mouse_npc_type = 12;
        assert_eq!(plain_box(&f, &cache("abc"), &e, 255).unwrap(), None);
        assert_eq!(plain_box(&f, &MouseTextCache::default(), &env(), 255).unwrap(), None);
    }

    #[test]
    fn item_and_buff_tooltips_are_blocked_for_their_later_parts() {
        let f = fonts(&mut assets());
        let mut e = env();
        e.hover_item_type = 3;
        assert!(matches!(plain_box(&f, &cache("abc"), &e, 255), Err(MouseTextError::Blocked(m)) if m.contains("8e1c")));
        let mut c = cache("abc");
        c.buff_tooltip = Some("Regeneration".into());
        assert!(matches!(plain_box(&f, &c, &env(), 255), Err(MouseTextError::Blocked(m)) if m.contains("8e1g")));
        c.buff_tooltip = Some(String::new());
        assert!(plain_box(&f, &c, &env(), 255).unwrap().is_some(), "an empty buff tooltip is no tooltip");
    }

    /// The inputs of a hover item with an expert flag and a bestiary note, for the item tooltip path (8e1f).
    fn hover_fixture() -> (ItemRecord, LineEnv, ShopIn, ShopText) {
        use crate::item_lines::{Loadout, PlayerLineStats, WorldLineFlags};
        use crate::item_lines_part3::Sacrifice;
        let mut item = ItemRecord::new_item();
        item.type_ = 1;
        item.expert = 1;
        let line_env = LineEnv {
            display_stack: 1,
            name_color: [0, 0, 0, 255],
            loadout: Loadout::Outside,
            chest_blocked: false,
            player: PlayerLineStats { weapon_damage_multiplier: 1.0, ..Default::default() },
            world: WorldLineFlags::default(),
            old_kb: 0.0,
            prefix_base: None,
            show_loadout_share_hint: false,
            armor_set_text: None,
            sacrifice: Sacrifice::NotJourney,
            bestiary_notes: Some("NOTE".to_string()),
        };
        let shop = ShopIn {
            npc_shop: 0,
            value: 0,
            item_type: 1,
            is_shop_item: false,
            buy_once: false,
            buy: false,
            special_currency: -1,
            stack: 1,
            estimate_stack: 1,
            sell_price: 0,
            buy_price: 0,
            sellback_amount: 0,
        };
        let shop_text = ShopText {
            units: ["Platinum".into(), "Gold".into(), "Silver".into(), "Copper".into()],
            tip_sell: "Sell:".into(),
            tip_buy: "Buy:".into(),
            tip_none: "No value".into(),
            medals: "medals".into(),
        };
        (item, line_env, shop, shop_text)
    }

    #[test]
    fn a_hover_item_takes_the_box_through_its_lines_and_draws_the_record() {
        use crate::item_lines::test_text::Keys;
        let (item, line_env, shop, shop_text) = hover_fixture();
        let mut a = assets();
        a.add("Images/Inventory_Back13", 52, 52);
        a.add("Images/OneDropLogo", 20, 20);
        let f = fonts(&mut a);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let extras = BoxExtras {
            hover_item: Some(HoverItemIn {
                item: &item,
                line_env: &line_env,
                text: &Keys,
                shop: &shop,
                shop_text: &shop_text,
                opaque_box: true,
                crafting_visible: false,
            }),
            ..Default::default()
        };
        let cache = MouseTextCache { is_valid: true, cursor_text: Some("unused".into()), ..Default::default() };
        let mut e = env();
        e.hover_item_type = 1;
        e.disco = [255, 255, 255];
        let input = TextInput { pulse: 255, mouse: [300.0, 200.0], glyph_time: 0.0 };
        let MouseTextDraw::Item(d) = draw_mouse_text_inner(&mut batch, &a, &f, &cache, &e, &input, &extras).unwrap() else {
            panic!("a hover item draws the item tooltip");
        };
        // the lines: the name (hover name), the expert line (part 2), the bestiary note (part 3), in vanilla's order
        let texts: Vec<&str> = d.lines.iter().map(|l| l.1.as_str()).collect();
        assert_eq!(texts, vec!["HOVER:1:1", "GameUI.Expert", "NOTE"]);
        // the name's colour: an expert item is rarity -12, the disco colour (255, 255, 255) at the pulse
        assert_eq!(d.lines[0].2, [255, 255, 255, 255]);
        // the box: mouse 300,200 + 14, then the tooltip distance 6 and the opaque offset 8, 2
        assert_eq!(d.pos, [328, 222]);
        assert!(d.background.is_some(), "the opaque box draws its nine-slice background");
        assert!(batch.calls().len() > 9, "the background and the glyph runs are recorded");
    }

    #[test]
    fn a_hover_item_without_its_inputs_or_with_a_crafting_panel_is_still_a_port_stop() {
        let (item, line_env, shop, shop_text) = hover_fixture();
        let mut a = assets();
        a.add("Images/Inventory_Back13", 52, 52);
        a.add("Images/OneDropLogo", 20, 20);
        let f = fonts(&mut a);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let cache = MouseTextCache { is_valid: true, cursor_text: Some("unused".into()), ..Default::default() };
        let mut e = env();
        e.hover_item_type = 1;
        let input = TextInput { pulse: 255, mouse: [300.0, 200.0], glyph_time: 0.0 };
        let none = BoxExtras::default();
        assert!(matches!(draw_mouse_text_inner(&mut batch, &a, &f, &cache, &e, &input, &none), Err(MouseTextError::Blocked(m)) if m.contains("8e1c")));
        let crafting = BoxExtras {
            hover_item: Some(HoverItemIn {
                item: &item,
                line_env: &line_env,
                text: &crate::item_lines::test_text::Keys,
                shop: &shop,
                shop_text: &shop_text,
                opaque_box: true,
                crafting_visible: true,
            }),
            ..Default::default()
        };
        assert!(matches!(draw_mouse_text_inner(&mut batch, &a, &f, &cache, &e, &input, &crafting), Err(MouseTextError::Blocked(m)) if m.contains("8d6")));
    }

    #[test]
    fn a_buff_tooltip_moves_the_box_then_the_plain_text_is_clamped_from_there() {
        use crate::buff_tooltip::BuffIn;
        let mut a = assets();
        a.add("Images/Inventory_Back13", 52, 52);
        a.add("Images/OneDropLogo", 20, 20);
        let f = fonts(&mut a);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        // the cache holds the cursor text "Item" and the buff "Ironskin"; no hover item
        let cache = MouseTextCache { is_valid: true, cursor_text: Some("Item".into()), buff_tooltip: Some("Ironskin".into()), ..Default::default() };
        let e = env();
        let input = TextInput { pulse: 255, mouse: [300.0, 200.0], glyph_time: 0.0 };
        // without the buff's inputs it stops, as before
        assert!(matches!(draw_mouse_text_inner(&mut batch, &a, &f, &cache, &e, &input, &BoxExtras::default()), Err(MouseTextError::Blocked(m)) if m.contains("8e1g")));
        let names: [String; 0] = [];
        let extras = BoxExtras { buff: Some(BuffIn { banner_mouse_over: false, names: &names, ellipsis: "UI.Ellipsis" }), ..Default::default() };
        let MouseTextDraw::Text(b) = draw_mouse_text_inner(&mut batch, &a, &f, &cache, &e, &input, &extras).unwrap() else {
            panic!("the plain box draws after the buff tooltip");
        };
        // the buff draws five passes at the origin (314, 214): the plain box then sits at the same origin
        assert_eq!(b.pos, [314, 214]);
        assert!(batch.calls().len() > 5, "the five buff passes and the plain text are recorded");
    }

    // ----- instruments -----

    #[test]
    fn instrument_keys_follow_the_distance_bands() {
        assert_eq!(instrument_key(4057, 0.0), Some("GameUI.GuitarG"));
        assert_eq!(instrument_key(4057, 0.2), Some("GameUI.GuitarAm"));
        assert_eq!(instrument_key(4372, 0.9), Some("GameUI.GuitarEm"));
        assert_eq!(instrument_key(4715, 0.6), Some("GameUI.GuitarC"));
        assert_eq!(instrument_key(4715, 0.5), Some("GameUI.GuitarBm"), "0.5 is the edge of the band (strict >)");
        assert_eq!(instrument_key(4673, 0.05), Some("GameUI.DrumKick"));
        assert_eq!(instrument_key(4673, 0.15), Some("GameUI.DrumTomLow"));
        assert_eq!(instrument_key(4673, 0.95), Some("GameUI.DrumCymbol"));
        assert_eq!(instrument_key(1, 0.5), None);
    }

    fn open_gate() -> InstrumentIn {
        InstrumentIn {
            sign_hover: -1,
            cursor_item_icon_id: 0,
            selected_item: 0,
            selected_item_type: 4057,
            ruler_builder: false,
            mouse_interface: false,
            music_dist: 0.9,
        }
    }

    #[test]
    fn a_closed_gate_waits_three_frames_after_it_opens() {
        let mut fix = 0;
        // A valid cache closes the gate: the counter is 3, nothing drawn.
        assert_eq!(instrument_text(&mut fix, true, &open_gate()), None);
        assert_eq!(fix, 3);
        // The gate is open now: three frames count down, the fourth names the instrument.
        let got: Vec<_> = (0..4).map(|_| instrument_text(&mut fix, false, &open_gate())).collect();
        assert_eq!(got, vec![None, None, None, Some("GameUI.GuitarEm")]);
    }

    #[test]
    fn sign_hover_selected_slot_58_and_mouse_interface_close_the_gate() {
        for i in [
            InstrumentIn { sign_hover: 4, ..open_gate() },
            InstrumentIn { cursor_item_icon_id: 2, ..open_gate() },
            InstrumentIn { selected_item: 58, ..open_gate() },
            InstrumentIn { ruler_builder: true, ..open_gate() },
            InstrumentIn { mouse_interface: true, ..open_gate() },
        ] {
            let mut fix = 0;
            assert_eq!(instrument_text(&mut fix, false, &i), None);
            assert_eq!(fix, 3);
        }
    }

    // ----- layer 33 and the draws -----

    fn layer(hover: Option<(&str, i32)>, stack: i32) -> Layer33In {
        Layer33In {
            mouse: [300, 200],
            mouse_screen: [300.0, 200.0],
            mouse_item_stack: stack,
            display_item_air: true,
            hover_name: hover.map(|(n, r)| (n.to_string(), r)),
            opaque_box: false,
            ruler: RulerIn { on: false, builder_acc0: 0, spectating: -1, velocity: [0.0, 0.0], values: [0, 0] },
            instrument: InstrumentIn { selected_item_type: 0, ..open_gate() },
        }
    }

    fn resolve(key: &str) -> String {
        match key {
            "GameUI.GuitarEm" => "Guitar: E minor".to_string(),
            other => other.to_string(),
        }
    }

    #[test]
    fn hover_name_sets_the_cache_and_blocks_the_instrument() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut st = MouseTextState::default();
        let mut i = layer(Some(("Iron Broadsword", 1)), 1);
        i.instrument = open_gate();
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let out = draw_mouse_text_layer(&mut batch, &f, &mut st, &i, &resolve, &input(255)).unwrap();
        assert_eq!(out, Layer33Out { zero_mouse_item_type: false, mouse_text: true, cursor_item_icon_enabled: Some(false) });
        assert_eq!(st.cache.cursor_text.as_deref(), Some("Iron Broadsword"));
        assert_eq!(st.cache.rare, 1);
        assert_eq!(st.cache.hacked, Hacked::NONE);
        // The instrument did not run: the cache was valid, so the fix counter is 3 and the text is the hover name.
        assert_eq!(st.instrument_fix_hack, 3);
        assert_eq!(st.cache.cursor_text.as_deref(), Some("Iron Broadsword"));
    }

    #[test]
    fn opaque_box_hacks_the_hover_name_at_mouse_plus_six() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut st = MouseTextState::default();
        let mut i = layer(Some(("Iron Broadsword", 1)), 1);
        i.opaque_box = true;
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        draw_mouse_text_layer(&mut batch, &f, &mut st, &i, &resolve, &input(255)).unwrap();
        assert_eq!(st.cache.hacked, Hacked { x: 306, y: 206, screen_width: -1, screen_height: -1 });
    }

    #[test]
    fn an_instrument_names_the_mouse_text_when_nothing_else_does() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut st = MouseTextState::default();
        let mut i = layer(None, 1);
        i.instrument = open_gate();
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        // Three frames of the fix counter first (set by a closed gate).
        st.instrument_fix_hack = 0;
        let out = draw_mouse_text_layer(&mut batch, &f, &mut st, &i, &resolve, &input(255)).unwrap();
        assert!(!out.mouse_text);
        assert_eq!(st.cache.cursor_text.as_deref(), Some("Guitar: E minor"));
        assert!(st.cache.is_valid, "MouseText builds the cache with isValid = true (Main.cs 20359)");
    }

    #[test]
    fn empty_stack_zeroes_the_mouse_item_type() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut st = MouseTextState::default();
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let out = draw_mouse_text_layer(&mut batch, &f, &mut st, &layer(None, 0), &resolve, &input(255)).unwrap();
        assert!(out.zero_mouse_item_type);
    }

    #[test]
    fn ruler_text_is_drawn_only_for_a_visible_ruler_at_low_speed() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut st = MouseTextState::default();
        let mut i = layer(None, 1);
        i.ruler = RulerIn { on: true, builder_acc0: 0, spectating: -1, velocity: [3.0, 4.0], values: [2, 0] };
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        draw_mouse_text_layer(&mut batch, &f, &mut st, &i, &resolve, &input(255)).unwrap();
        let drawn = batch.calls().len();
        assert!(drawn > 0, "the ruler text is 3x1: glyph runs");
        // Speed 7 (above 6): nothing.
        let mut batch2 = UiBatch::new();
        batch2.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        i.ruler.velocity = [7.0, 0.0];
        draw_mouse_text_layer(&mut batch2, &f, &mut st, &i, &resolve, &input(255)).unwrap();
        assert_eq!(batch2.calls().len(), 0);
    }

    #[test]
    fn pending_pass_draws_the_box_and_the_cursor_only_when_valid() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut st = MouseTextState::default();
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let cc = CursorColor::default();

        // Invalid: nothing at all.
        let out = draw_pending_mouse_text(&mut batch, &a, &f, &mut st, &env(), &cursor_env(), &cc, false, &input(255)).unwrap();
        assert_eq!(out, PendingOut::default());
        assert_eq!(batch.calls().len(), 0);

        // Valid: the box at its position, the cursor drawn again, noOverride cleared.
        st.cache = cache("abc");
        st.cache.no_override = true;
        let out = draw_pending_mouse_text(&mut batch, &a, &f, &mut st, &env(), &cursor_env(), &cc, false, &input(255)).unwrap();
        assert_eq!(out.text.as_ref().map(|t| t.pos), Some([314, 214]));
        assert!(out.cursor.is_some());
        assert!(!st.cache.no_override);
        assert!(batch.calls().len() > 0);
    }

    #[test]
    fn full_screen_map_keeps_the_cursor_out_of_the_pending_pass() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut st = MouseTextState { cache: cache("abc"), ..MouseTextState::default() };
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let out = draw_pending_mouse_text(&mut batch, &a, &f, &mut st, &env(), &cursor_env(), &CursorColor::default(), true, &input(255)).unwrap();
        assert!(out.text.is_some());
        assert!(out.cursor.is_none());
    }

    #[test]
    fn the_box_draw_records_glyph_runs_at_the_box_position() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let b = draw_plain_box(&mut batch, &f, &cache("abc"), &env(), &input(255)).unwrap().unwrap();
        assert_eq!(b.pos, [314, 214]);
        let texts: Vec<([f32; 2], String)> = batch
            .calls()
            .iter()
            .filter_map(|c| match c {
                UiCall::Text { text, pos, .. } => Some((*pos, text.clone())),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|(p, t)| *p == [314.0, 214.0] && t == "abc"), "box text at (314, 214): {texts:?}");
    }

    #[test]
    fn fake_item_text_sets_the_flag_and_an_empty_text() {
        let mut st = MouseTextState::default();
        assert!(display_fake_item_text(&mut st));
        assert_eq!(st.cache.cursor_text.as_deref(), Some(""));
        assert!(st.cache.is_valid);
    }
}
