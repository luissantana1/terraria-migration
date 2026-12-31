//! vanilla `ItemSlot.Draw` for the hotbar contexts 13 and 36 (plan 70, 8d1a1): `UI/ItemSlot.cs` 2083-2783 as the draw reaches it for
//! these contexts. Ported: the background choice (2091-2226, the context 13 branch), the icon `DrawItemIcon` (2854-2963) with
//! `DrawItem_GetColorAndScale` (2972-2988) for an item that is not animated and has no glow mask, the dye tint's second draw, the
//! hotbar count text (the host's rule, `num22`), the stack text (2689-2704), the hotkey digit (2844-2858 in the source's order: after
//! the stack text), and the potion and mana cooldown overlays (2710-2732). Context 36 is context 13 with the selected flag (`flag`
//! is set for 36 at 2083-2091), as vanilla's `case 36`.
//!
//! Inputs (data, one set per call): the item record and its colour (`SlotDraw`), the draw scale (vanilla's `inventoryScale`, which the
//! hotbar layer sets to its `hotbarScale[i]` before each call, Main.cs 44552-44566), the light colour (the layer's
//! `lightColor = (255, 255, 255, 75 + 150 * scale)`), the host's hotbar count (`num22`, -1 for none: `trs_client::item_inputs`), and
//! the player and client values the draw reads (`SlotFrame`).
//!
//! Drawn without its extra layer (visual parity, step 11 of the plan; a refused item would take the whole window with it):
//! - `item.glowMask != -1` (not 3779, 46, 5462): the glow layer with its phase, disco, 5669, 3858 and trusty colours (DrawItemIcon 2898-2952).
//! - The special overlays of 2530-2600 (types 5324, 5329, 5330, 6168, 6169, 6193, 6194), `ItemID.Sets.TrapSigned` and
//!   `ItemID.Sets.DrawUnsafeIndicator` (the wire and the unsafe textures, DrawItemIcon 2919-2935 and 2955-2962).
//! - The 5667 and 6174 notification icon when `ownedProjectileCounts[1098]` or `[1123]` is positive (2955).
//! - `Main.DoGlowingMouseItemDraw`: the carried item's second, shader-tinted icon (2508-2530).
//! Not in the frame at all: `_nextTickDrawAvailable` (set by sort and chest open, 8d4 and 8d5; empty here), the gamepad path
//! (`UILinkPointNavigator` and the radial draw mode: `PlayerInput.UsingGamepadUI` is false in the hotbar), `GetDimSlotForMouseItem`
//! and `ShouldHighlightSlotForMouseItem` (ItemSlot.cs 1274-1398: no case for context 13, so the fade is 1 and no highlight; the
//! carried item of 8d1c adds nothing here), and the coin draw state (`CoinSlot.UpdateDrawState` for context 13 is the default state).
//! `Options.HighlightNewItems` is not read: `hideNewAndShinyHighlightAt[13]` is true (ItemSlot.cs 417), so only the override
//! (`DrawNewAndShinyHighlightOverride`, a client static) can pick the new-item background, and it is an input.

use terraria_rs::item::id_sets::{DRAW_UNSAFE_INDICATOR, IS_FOOD, TRAP_SIGNED};
use terraria_rs::item_record::ItemRecord;
use trs_present::player_colour::Rgba;
use trs_present::player_held::{item_get_alpha, item_get_color, item_get_light};
use trs_render::ui::{Dst, UiBatch, UiError};

use crate::chat::{multiply_rgba, ChatError};
use crate::coin::CoinDrawState;
use crate::draw::{color_mul, Assets};
use crate::glow::SlotGlow;
use crate::link_points::{slot_link_point, LinkPointOut};
use crate::sliders::get_lerp_value;
use crate::textdraw::{draw_with_shadow, FontId, TextFonts, TextInput};

/// `Color.White`.
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// `Color.Transparent`.
const TRANSPARENT: [u8; 4] = [0, 0, 0, 0];
/// `ItemSlot.hideNewAndShinyHighlightAt[13]` (ItemSlot.cs 417).
const HIDE_NEW_AND_SHINY_AT_13: bool = true;

/// The client and player values of one frame that the slot draw reads (the same for every slot of the frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotFrame {
    /// `player.selectedItem` (`selectedItemState.Selected`), for the selected flag (2101).
    pub selected_item: i32,
    /// `selectedItemState.Hotbar`: the background 20 is drawn on this slot (2213).
    pub hotbar: i32,
    /// `selectedItemState.HasActiveOverride`: with an override the selected flag is off (2101).
    pub has_override: bool,
    /// `Main.inventoryBack` (the default background colour, `color2`, 2127).
    pub inventory_back: [u8; 4],
    /// `Main.mouseTextColor` (the new-item tint, 2141 and 2289).
    pub mouse_text_colour: u8,
    /// `Main.essScale` (the icon pulse of `GetItemLight`, Main.cs 63638).
    pub ess_scale: f32,
    /// `Main.gFade` (`Item.GetAlpha`).
    pub g_fade: u8,
    /// `Main.DiscoR`, `DiscoG`, `DiscoB` (`GetItemLight` and `GetAlpha`).
    pub disco: [i32; 3],
    /// `ItemSlot.DrawNewAndShinyHighlightOverride` (a client static, false by default).
    pub new_and_shiny_override: bool,
    /// The mode for the keyboard alone (plan 86): the context and number of the slot that is filled yellow, as the chosen one of the hotbar.
    pub lit: Option<(i32, i32)>,
    /// `Main.DoGlowingMouseItemDraw` (the carried item's glow: a hook, 8e1).
    pub do_glowing_mouse_item_draw: bool,
    /// `ownedProjectileCounts[1098] > 0 || ownedProjectileCounts[1123] > 0` (the notification icon of 5667 and 6174).
    pub owned_notification_projectiles: bool,
    /// `player.potionDelay` and `potionDelayTime` (the potion overlay's fraction, 2713), and `manaPotionDelay` (2719).
    pub potion_delay: i32,
    pub potion_delay_time: i32,
    pub mana_potion_delay: i32,
    /// The game ticks so far (`Main.DoUpdate_AnimateItemIcons` steps every item animation once a tick).
    pub item_ticks: u32,
}

/// One slot's draw input: the item, the call's position, light, scale and host count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotDraw {
    /// The item record (the fields the draw reads: `type`, `stack`, `favorited`, `potion`, `healMana`, `alpha`, `glowMask`, `shoot`).
    pub item: ItemRecord,
    /// `Item.color` (RGBA, the dye tint of `Item.GetColor`).
    pub color: [u8; 4],
    /// The ItemSlot context: 13 (the hotbar slot) or 36 (the selected item overlay, drawn as 13 with the selected flag).
    pub context: i32,
    /// The slot index (`slot`): 0-9 for context 13; the selected item index for context 36.
    pub slot: i32,
    /// `position` (the call's top left corner).
    pub position: [f32; 2],
    /// `lightColor` (the colour argument of `ItemSlot.Draw`; a transparent colour means white).
    pub light: [u8; 4],
    /// `Main.inventoryScale` as the call sees it (the layer's `hotbarScale[i]`).
    pub scale: f32,
    /// The hotbar count (`num22`, the host's rule; -1 for none).
    pub count: i32,
    /// `Main.itemAnimations[type] != null` (the icon is one frame of the sheet, `animation_frame`).
    pub animated: bool,
    /// The blocked-slot pulse of this slot (version 50, plan 70 8d2f, decision 52): 0 for no pulse, else the vanilla entry's
    /// `time + 1` (`playerSlotPulseEffects[slot]`, read from the snapshot). Drawn in contexts 0 and 2 (ItemSlot.cs 2340-2349).
    pub pulse: u8,
    /// The pickup glow of this slot (plan 70, 8d5e glow draw): the default (time 0) draws no glow. Contexts 0 and 2 read the
    /// inventory arrays, 3, 4 and 32 the chest arrays (`glow_for`); the caller takes them from the glow state.
    pub glow: SlotGlow,
    /// The gamepad link point of this slot (plan 71, 9c4c2): `ItemSlot.GetGamepadPointForSlot(inv, context, slot)`, computed by the caller
    /// (trs_input `item_slot_gamepad`; trs_ui does not depend on trs_input). -1 for none: then the draw records no point (cs 2778).
    pub link_point_id: i32,
}

/// Why a slot is not drawn: a named hook (nothing was drawn) or a text or UI error from the batch.
#[derive(Debug, Clone, PartialEq)]
pub enum SlotDrawError {
    Ui(UiError),
    Chat(String),
    /// `item::defaults` refused the record of a crafting item (plan 70, 8d6a2): the Debug text of the error.
    Defaults(String),
    /// A new-and-shiny item outside the override: `Options.HighlightNewItems` (a client option) decides the background, and the
    /// frame does not carry it (8d1b1 named gap).
    NewAndShiny,
    /// The shop's custom currency (`_customCurrencyForSavings` != -1, `CustomCurrencyManager.DrawSavings`, and its prices): 8g9b,
    /// not ported. The shop panel returns it before anything is drawn (8d5c-1).
    CustomCurrency,
}

impl From<UiError> for SlotDrawError {
    fn from(e: UiError) -> Self {
        SlotDrawError::Ui(e)
    }
}

fn rgba(c: [u8; 4]) -> Rgba {
    Rgba { r: c[0], g: c[1], b: c[2], a: c[3] }
}

fn arr(c: Rgba) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

/// `new Color(float r, float g, float b, float a)`: each channel is the value times 255, truncated (as `inworld.rs` `color_f`).
fn color_f(r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    let m = |v: f32| ((v * 255.0) as i32).clamp(0, 255) as u8;
    [m(r), m(g), m(b), m(a)]
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` (clamped): `MathHelper.Lerp(toMin, toMax, GetLerpValue(...))`.
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = get_lerp_value(from_min, from_max, value, true);
    to_min + (to_max - to_min) * t
}

/// `Color * float` (the XNA multiply, as the batch's colours: `color_mul`).
fn mul(c: [u8; 4], f: f32) -> [u8; 4] {
    color_mul(c, f)
}

/// The colour of the blocked-slot pulse for a `SlotDraw::pulse` byte `pulse` (1 to 40, that is `time + 1`): vanilla's
/// `ItemSlot.Draw` (ItemSlot.cs 2343-2350) with `PulseEffect` (225-240: `EffectDuration` 40, `NumPulses` 2, colour (250, 40, 40, 255)).
/// `t = time / 40`; the colour is `color * (0.5 + 0.2 * (0 - cos(t * pi * 2 * 0.5 + pi)))`, then `* (1 - t^4)`, both as `Color * float`.
pub fn pulse_color(pulse: u8) -> [u8; 4] {
    let time = pulse.max(1) as i32 - 1;
    let t = time as f32 / 40.0;
    let factor = 0.5 + 0.2 * (0.0 - (t as f64 * std::f64::consts::PI * 2.0 * 0.5 + std::f64::consts::PI).cos());
    let c = color_mul([250, 40, 40, 255], factor as f32);
    color_mul(c, 1.0 - t * t * t * t)
}

/// `Item.IsACoin`: `type` in 71-74 (Item.cs 373-382).
fn is_a_coin(t: i32) -> bool {
    (71..=74).contains(&t)
}

/// The background texture and colour (ItemSlot.cs 2091-2226 for context 13). Returns the asset name and `color2`.
fn background(f: &SlotFrame, d: &SlotDraw, flag: bool) -> (&'static str, [u8; 4]) {
    let it = &d.item;
    let air = it.type_ <= 0 || it.stack <= 0;
    let mut value = "Images/Inventory_Back";
    let mut color2 = f.inventory_back;
    // 2096: favorited with retainFavoriteOnMoveAt[13] (false): no branch.
    // 2100: newAndShiny highlight. `hideNewAndShinyHighlightAt[13]` is true, so only the override can pick it.
    let new_and_shiny = !air && (f.new_and_shiny_override || (!HIDE_NEW_AND_SHINY_AT_13 && it.new_and_shiny != 0));
    if new_and_shiny {
        value = "Images/Inventory_Back15";
        let n = (f.mouse_text_colour as f32 / 255.0) * 0.2 + 0.8;
        color2 = multiply_rgba(color2, color_f(n, n, n, 1.0));
        return (value, color2);
    }
    // 2109: the mouse-highlight branch excludes context 13.
    // 2184-2226: `case 13`.
    let mut b: u8 = 200;
    if d.slot == f.hotbar {
        value = "Images/Inventory_Back20";
        b = 255;
    }
    if flag {
        value = "Images/Inventory_Back14";
        b = 255;
    }
    color2 = [b, b, b, b];
    (value, color2)
}

/// The item ids that `Main.InitializeItemAnimations` registers by literal `RegisterItemAnimation` calls (Main.cs 3738-3772; the
/// loop over `ItemID.Sets.IsFood` is the other source, see [`item_animated`]).
pub const ITEM_ANIMATION_IDS: [i32; 16] = [3581, 3580, 75, 575, 547, 520, 548, 521, 549, 3453, 3454, 3455, 4068, 4069, 4070, 5644];

/// `Main.itemAnimations[t] != null`, the hotbar's `Animated` (ItemSlot.cs `DrawItem`): the literal registrations and the food loop.
pub fn item_animated(t: i32) -> bool {
    if terraria_rs::item::modded::item_frames(t).is_some() {
        return true;
    }
    let t = terraria_rs::item::modded::look(t);
    ITEM_ANIMATION_IDS.contains(&t) || IS_FOOD.get(t) != 0
}

/// `Main.itemAnimations[type].GetFrame(texture)` (`InitializeItemAnimations`, Main.cs 3738-3778): the sheet's frame at `ticks`, two pixels
/// short. Food and 4068-4070 stay on the first frame, and so does the scrying orb (5644) in a slot (`frameCounterOverride` 0).
pub fn animation_frame(item: i32, ticks: u32, size: [i32; 2]) -> [i32; 4] {
    let own = terraria_rs::item::modded::item_frames(item).map(|(time, many, back)| (time as u32, many, back));
    let (step, count, ping_pong) = match item {
        _ if own.is_some() => own.unwrap_or_default(),
        3581 => (4, 4, false),
        75 => (5, 8, true),
        3580 | 575 | 547 | 520 | 548 | 521 | 549 | 3453..=3455 => (6, 4, false),
        4068..=4070 => (u32::MAX, 4, false),
        5644 => (u32::MAX, 9, false),
        _ => (u32::MAX, 3, false),
    };
    let mut row = (ticks / step) as i32 % if ping_pong { count * 2 - 2 } else { count };
    if row >= count {
        row = count * 2 - 2 - row;
    }
    let h = size[1] / count;
    [0, h * row, size[0], h - 2]
}

/// `ItemSlot.DrawItemIcon(item, context 13, sb, center, scale, 32, environment, itemFade 1)` for an item with no glow
/// mask (the hooks are checked first). Returns the final draw scale (`finalDrawScale`).
/// `fade` is `itemFade` (1 for the hotbar and the inventory; the equipment pages take 0.6 for a shared loadout item, plan 70 8d1b2).
pub(crate) fn draw_item_icon(batch: &mut UiBatch, assets: &Assets, f: &SlotFrame, d: &SlotDraw, center: [f32; 2], scale: f32, environment: [u8; 4], fade: f32) -> Result<f32, SlotDrawError> {
    draw_item_icon_in(batch, assets, f, d, center, scale, 32.0, environment, fade)
}
#[allow(clippy::too_many_arguments)]
fn draw_item_icon_in(batch: &mut UiBatch, assets: &Assets, f: &SlotFrame, d: &SlotDraw, center: [f32; 2], scale: f32, limit: f32, environment: [u8; 4], fade: f32) -> Result<f32, SlotDrawError> {
    let it = &d.item;
    let t = it.type_;
    let tex = assets.get(&format!("Images/Item_{t}"));
    let size = [tex.size[0] as i32, tex.size[1] as i32];
    let frame = if d.animated { animation_frame(t, f.item_ticks, size) } else { [0, 0, size[0], size[1]] };
    // DrawItem_GetColorAndScale (2972-2988): the light, then the fit to sizeLimit 32.
    let mut scale2: f32 = 1.0;
    let item_light = arr(item_get_light(rgba(environment), &mut scale2, t, 1.0, f.ess_scale, f.disco));
    let mut num: f32 = 1.0;
    let (fw, fh) = (frame[2] as f32, frame[3] as f32);
    if fw > limit || fh > limit {
        num = if (frame[2]) <= (frame[3]) { limit / fh } else { limit / fw };
    }
    let final_scale = scale * num * scale2;
    let origin = [fw / 2.0, fh / 2.0];
    let color = mul(multiply_rgba(arr(item_get_alpha(t, rgba(item_light), it.alpha, f.g_fade, f.disco)), WHITE), fade);
    batch.draw(tex.id, tex.size, Some(frame), Dst::Pos(center), color, 0.0, origin, [final_scale, final_scale], 0, 0.0)?;
    if d.color != TRANSPARENT {
        // 2877-2890: the dye tint, with the alpha of the environment colour forced to 255 for context 13.
        let mut new_color = environment;
        new_color[3] = 255;
        let dyed = mul(multiply_rgba(arr(item_get_color(rgba(d.color), rgba(new_color))), WHITE), fade);
        batch.draw(tex.id, tex.size, Some(frame), Dst::Pos(center), dyed, 0.0, origin, [final_scale, final_scale], 0, 0.0)?;
    }
    Ok(final_scale)
}

/// An item alone, no larger than `limit`, in the light `d.light`; coins too. `d.scale` is its scale.
#[allow(clippy::too_many_arguments)]
pub fn draw_icon(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, center: [f32; 2], limit: f32, input: &TextInput) -> Result<(), SlotDrawError> {
    if is_a_coin(d.item.type_) {
        draw_item_coin(batch, assets, d.item.type_, 0, center, d.scale, limit, d.light, 0, f.g_fade, f.disco, 1.0)?;
    } else {
        draw_item_icon_in(batch, assets, f, d, center, d.scale, limit, d.light, 1.0)?;
    }
    if d.item.stack > 1 {
        let (ls, stack) = (fonts.font(FontId::ItemStack).line_spacing as f32, { d.item.stack });
        // As in a slot of 52 points, whose middle is `center`.
        let pos = [center[0] - 16.0 * d.scale, center[1] + ls * d.scale];
        stack_text_faded(batch, fonts, &stack.to_string(), pos, d.light, [0.0, ls], [d.scale; 2], d.scale, 1.0, input)?;
    }
    Ok(())
}

/// `CoinSlot.DrawItemCoin` (CoinSlot.cs 254-272): the coin `coin_type` (71-74) as frame `coin_frame` of the texture
/// `Images/Coin_{coin_type - 71}`, which is a 1 x 8 sheet of frames. `center` is the screen position of the frame's centre
/// (`ItemSlot.Draw` passes the slot centre minus `coinYOffset * inventoryScale`). The scale is `scale * fit`, where the fit
/// shrinks a frame larger than `size_limit` (32 in the slots). The colour is `GetAlpha(itemColor)` times White, times
/// `item_fade` (`itemFade * fadeScale`). `item_alpha` is the alpha of the coin's `ContentSamples` item (the caller passes 0:
/// the coin items have no alpha). Returns the draw scale (vanilla's `num3`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_item_coin(batch: &mut UiBatch, assets: &Assets, coin_type: i32, coin_frame: i32, center: [f32; 2], scale: f32, size_limit: f32, item_color: [u8; 4], item_alpha: i32, g_fade: u8, disco: [i32; 3], item_fade: f32) -> Result<f32, SlotDrawError> {
    let tex = assets.get(&format!("Images/Coin_{}", coin_type - 71));
    let (sheet_w, sheet_h) = (tex.size[0] as i32, tex.size[1] as i32);
    // `Texture.Frame(1, 8, 0, coinFrame)`: one column, eight rows.
    let frame = [0, sheet_h * coin_frame / 8, sheet_w, sheet_h / 8];
    let (fw, fh) = (frame[2] as f32, frame[3] as f32);
    let mut num2: f32 = 1.0;
    if fw > size_limit || fh > size_limit {
        num2 = if frame[2] <= frame[3] { size_limit / fh } else { size_limit / fw };
    }
    let num3 = scale * num2;
    let origin = [fw / 2.0, fh / 2.0];
    let color = mul(multiply_rgba(arr(item_get_alpha(coin_type, rgba(item_color), item_alpha, g_fade, disco)), WHITE), item_fade);
    batch.draw(tex.id, tex.size, Some(frame), Dst::Pos(center), color, 0.0, origin, [num3, num3], 0, 0.0)?;
    Ok(num3)
}

/// The coin stack text's scale and alpha (ItemSlot.cs 2693-2703): `num23 = inventoryScale * stackTextScale`, and the alpha
/// `num24` is `stackTextDrawFadeOverload` when it is above 0, else 1. A non-coin slot (`CoinDrawState::default()`) gives
/// `(scale, 1)`, the same as before the coin path.
pub(crate) fn coin_stack_text_scale_alpha(scale: f32, coin: &CoinDrawState) -> (f32, f32) {
    let num23 = scale * coin.stack_text_scale;
    let num24 = if coin.stack_text_draw_fade_overload > 0.0 { coin.stack_text_draw_fade_overload } else { 1.0 };
    (num23, num24)
}

/// `stack_text` with an alpha: the colour is `color * alpha` (vanilla's `color * num24`). An alpha of 1 is the colour as it is.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stack_text_faded(batch: &mut UiBatch, fonts: &TextFonts, text: &str, position: [f32; 2], color: [u8; 4], origin: [f32; 2], scale: [f32; 2], spread: f32, alpha: f32, input: &TextInput) -> Result<(), SlotDrawError> {
    let color = if alpha == 1.0 { color } else { mul(color, alpha) };
    stack_text(batch, fonts, text, position, color, origin, scale, spread, input)
}

/// The text draw of `ChatManager.DrawColorCodedStringWithShadow` in `FontAssets.ItemStack` (plain digits: no tags).
#[allow(clippy::too_many_arguments)]
pub(crate) fn stack_text(batch: &mut UiBatch, fonts: &TextFonts, text: &str, position: [f32; 2], color: [u8; 4], origin: [f32; 2], scale: [f32; 2], spread: f32, input: &TextInput) -> Result<(), SlotDrawError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    match draw_with_shadow(batch, fonts, FontId::ItemStack, &units, position, color, 0.0, origin, scale, -1.0, spread, input)? {
        Ok(()) => Ok(()),
        Err(ChatError::Blocked(what)) => Err(SlotDrawError::Chat(what.to_string())),
        Err(e) => Err(SlotDrawError::Chat(format!("{e:?}"))),
    }
}

/// `ItemSlot.Draw(spriteBatch, inv, context, slot, position, lightColor)` for the hotbar contexts (13, and 36 as 13 with the
/// selected flag). Errors name a hook (nothing drawn) or a batch error. `fonts` are the ItemStack font's (`FontAssets.ItemStack`).
pub fn draw_hotbar_slot(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, input: &TextInput) -> Result<(), SlotDrawError> {
    assert!(d.context == 13 || d.context == 36, "slot draw: context {} is not a hotbar context (13 or 36)", d.context);
    // 2083-2091: the light colour, and the selected flag (`case 36` sets it; `case 13` sets it for the selected slot without an override).
    let color = if d.light == TRANSPARENT { WHITE } else { d.light };
    let flag = d.context == 36 || (d.slot == f.selected_item && !f.has_override);
    let it = &d.item;
    let air = it.type_ <= 0 || it.stack <= 0;

    let (value_name, color2) = background(f, d, flag);
    // CoinSlot.UpdateDrawState for context 13 (CoinSlot.cs 324-329): fadeItem 0, fadeScale 1, coinYOffset 0, stackTextScale 1,
    // stackTextDrawFadeOverload -1. GetDimSlotForMouseItem for context 13: no case, so itemFade 1 (ItemSlot.cs 1336-1398).
    let item_fade: f32 = 1.0;
    let value = assets.get(value_name);
    let s = d.scale;
    batch.draw(value.id, value.size, None, Dst::Pos(d.position), mul(color2, item_fade), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;

    // 2145-2163 and the vector of 2180: the icon centre and the background's size times the scale.
    let vector = [value.size[0] as f32 * s, value.size[1] as f32 * s];
    let mut scale_out = 0.0f32;
    let flag4 = !air;
    if flag4 {
        let center = [d.position[0] + vector[0] / 2.0, d.position[1] + vector[1] / 2.0];
        // 2500-2503: a coin is drawn by `CoinSlot.DrawItemCoin` (the default coin state: frame 0, no offset, fade 1).
        scale_out = if is_a_coin(it.type_) {
            draw_item_coin(batch, assets, it.type_, 0, center, s, 32.0, color, 0, f.g_fade, f.disco, 1.0)?
        } else {
            draw_item_icon(batch, assets, f, d, center, s, color, 1.0)?
        };
        // 2684-2687: the count (`num22`) replaces the stack text; the hotbar count comes from the host.
        let num22 = d.count;
        if num22 != -1 {
            let text = num22.to_string();
            stack_text(batch, fonts, &text, [d.position[0] + 8.0 * s, d.position[1] + 30.0 * s], color, [0.0, 0.0], [s * 0.8, s * 0.8], s, input)?;
        }
        if it.stack > 1 && num22 == -1 {
            // 2689-2704: the stack text at (10, 26 + LineSpacing) times the scale, origin (0, LineSpacing).
            let ls = fonts.font(FontId::ItemStack).line_spacing as f32;
            let v4 = [10.0f32, 26.0 + ls];
            let num23 = s * 1.0;
            let pos = [d.position[0] + v4[0] * s, d.position[1] + v4[1] * s];
            let stack = { it.stack };
            stack_text(batch, fonts, &stack.to_string(), pos, color, [0.0, ls], [num23, num23], num23, input)?;
        }
        // 2705-2709: the hotkey digit (slot + 1, with 10 written as 0), at (8, 4) times the scale.
        let mut text = (d.slot + 1).to_string();
        if text == "10" {
            text = "0".to_string();
        }
        stack_text(batch, fonts, &text, [d.position[0] + 8.0 * s, d.position[1] + 4.0 * s], color, [0.0, 0.0], [s, s], s, input)?;
        // 2710-2722: the potion cooldown overlay, the colour scaled by potionDelay / potionDelayTime.
        let cd = assets.get("Images/CoolDown");
        let cd_size = [cd.size[0] as f32, cd.size[1] as f32];
        let cd_pos = |p: [f32; 2]| -> [f32; 2] {
            [p[0] + (value.size[0] as f32 * s) / 2.0 - (cd_size[0] * s) / 2.0, p[1] + (value.size[1] as f32 * s) / 2.0 - (cd_size[1] * s) / 2.0]
        };
        if it.potion != 0 {
            // (float)player.potionDelay / (float)player.potionDelayTime (2713)
            let fraction = f.potion_delay as f32 / f.potion_delay_time as f32;
            let c5 = mul(arr(item_get_alpha(it.type_, rgba(color), it.alpha, f.g_fade, f.disco)), fraction);
            batch.draw(cd.id, cd.size, None, Dst::Pos(cd_pos(d.position)), c5, 0.0, [0.0, 0.0], [scale_out, scale_out], 0, 0.0)?;
        }
        // 2716-2722: the mana potion cooldown overlay, Remap(manaPotionDelay, 300, 0, 1, 0).
        if it.heal_mana > 0 {
            let fraction = remap(f.mana_potion_delay as f32, 300.0, 0.0, 1.0, 0.0);
            let c6 = mul(arr(item_get_alpha(it.type_, rgba(color), it.alpha, f.g_fade, f.disco)), fraction);
            batch.draw(cd.id, cd.size, None, Dst::Pos(cd_pos(d.position)), c6, 0.0, [0.0, 0.0], [scale_out, scale_out], 0, 0.0)?;
        }
    }
    Ok(())
}

/// The inventory contexts of `draw_inventory_slot` (plan 70, 8d1b1): 0 (the grid, `DrawInventory` Main.cs 41905-41926), 2 (the ammo
/// row, 42652-42672) and 6 (the trash slot, `DrawTrashItemSlot` 43251-43268). Plus the chest contexts 3 and 4 (plan 70, 8d5a:
/// `ChestUI.DrawSlots` for the world chest, backgrounds 5 and 2; the coin path uses `ChestEntries`, the glow of contexts 3-4 is
/// a named gap as the contexts 0 and 2 glow is).
///
/// Ported from `ItemSlot.Draw` (ItemSlot.cs 2083-2783) for these contexts, with the same draw order: the background (2127-2226,
/// the favourite background 10 for contexts 0 and 2, background 9 for slot < 10 of context 0, background 7 for context 6, the
/// default background otherwise), the icon `DrawItemIcon` (2506, the same as the hotbar), the stack text (2689-2704, `num22` is -1
/// here: the hotbar count is context 13 only), the trash icon of an empty context 6 slot (2753-2757), and the hotkey digit of context
/// 0 slots 0-9 (2759-2776, drawn last, at `(6, 4 + num30) * inventoryScale`, with `num30` -2 for the selected slot; the scale is
/// `inventoryScale`, as the call passes it, not the `num29` that the selected slot multiplies).
///
/// Named gaps (each a named hook or input; the probe fixtures are checked for them, see `tests/inventory_layer.rs`):
/// - the pickup glow (contexts 0, 2, 3, 4 and 32, 2287-2310): `SlotDraw::glow` (the caller's `glow_for` and `invAlpha`, plan 70 8d5e
///   glow draw); a default glow (time 0) draws as before, and the inventory fixture prints `glowTimeSet=0`.
/// - `playerSlotPulseEffects[slot]` (contexts 0 and 2, 2340-2352: `IndicateBlockedSlot`, decision 52): the `SlotDraw::pulse` input
///   (from the snapshot's pulse section, `item_inputs::inventory_pulse`); a draw with no pulse passes 0 (`pulseActive=0`).
/// - `Options.HighlightNewItems` (context 0 reads it, 2138): a new-and-shiny item outside the override is `SlotDrawError::NewAndShiny`.
/// - the carried item `Main.mouseItem` (`ShouldHighlightSlotForMouseItem` 2360, `GetDimSlotForMouseItem` 2335, decision F, 8d1c): taken
///   as air (the fixture prints `mouseItemAir=1`), so no highlight and no fade.
/// - `Main.DoGlowingMouseItemDraw` (2508) and the coin path (`IsACoin`, 2500):.
/// - the loadout shares (`canLoadoutShareAt`) are false for contexts 0, 2 and 6 (ItemSlot.cs 367-371): no loadout icon here.
///
/// `coin` is the slot's `CoinSlot.UpdateDrawState` result (8d3a, `coin.rs`), taken from the caller: `CoinDrawState::default()` for
/// a slot with no coin animation. A coin (`IsACoin`, types 71-74) and an air slot still fading (`fade_item > 0`) are drawn by the
/// coin path (`CoinSlot.DrawItemCoin`, ItemSlot.cs 2500-2506); the coin stack text uses `stackTextScale` and the overload alpha.
pub fn draw_inventory_slot(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, coin: &CoinDrawState, input: &TextInput) -> Result<(), SlotDrawError> {
    draw_inventory_slot_highlighted(batch, assets, fonts, f, d, coin, input, None)
}

/// `ItemSlot.Draw` with the selection highlight of the crafting grid (ItemSlot.cs 2355-2357): when `highlight` is `Some(colour)`
/// (context 41 and `DrawSelectionHighlightForGridSlot`), `Images/Inventory_Back24` is drawn at the slot over the background, in
/// `Main.inventoryBack` (the caller's colour), before the icon. `None` is `draw_inventory_slot`.
#[allow(clippy::too_many_arguments)]
/// `ItemSlot.Draw` as `draw_inventory_slot_highlighted`, returning the gamepad point it records (ItemSlot.cs 2778-2781): `Some` when
/// `d.link_point_id != -1`, else `None`. The drawn output is the same; the caller (trs_client) converts the record with
/// `UiLinkNavigator::set_position`. Only the inventory path (draw_slot_inner) has the producer; the hotbar draw has none yet (9c4c2 gap).
#[allow(clippy::too_many_arguments)]
pub fn draw_inventory_slot_linked(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, coin: &CoinDrawState, input: &TextInput, highlight: Option<[u8; 4]>) -> Result<Option<LinkPointOut>, SlotDrawError> {
    draw_slot_inner(batch, assets, fonts, f, d, coin, input, highlight, false)
}

pub fn draw_inventory_slot_highlighted(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, coin: &CoinDrawState, input: &TextInput, highlight: Option<[u8; 4]>) -> Result<(), SlotDrawError> {
    draw_slot_inner(batch, assets, fonts, f, d, coin, input, highlight, false).map(|_| ())
}

/// `ItemSlot.Draw` for a banner claim row or grid cell (context 35, `BannerClaimingUI.DrawBannersList` 127-170 and `DrawBannersGrid`):
/// the background is `Images/Inventory_Back2` in `Main.inventoryBack` (the caller's colour; ItemSlot.cs 2268-2274), with `gold`
/// (`DrawGoldBGForCraftingMaterial`, the focused row) the gold background 14 in White times the alpha lerp, as context 22.
#[allow(clippy::too_many_arguments)]
pub fn draw_banner_slot(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, coin: &CoinDrawState, input: &TextInput, gold: bool) -> Result<(), SlotDrawError> {
    assert!(d.context == 35, "slot draw: context {} is not the banner window's (35)", d.context);
    draw_slot_inner(batch, assets, fonts, f, d, coin, input, None, gold).map(|_| ())
}

/// `ItemSlot.Draw` for the reforge slot (context 5) and the guide slot (context 7), `Main.cs` 42564 and 42583: background 4 in
/// `Main.inventoryBack`. The coin path keeps its named hook for them (a coin cannot sit in either slot: the placement rule refuses it).
#[allow(clippy::too_many_arguments)]
pub fn draw_reforge_slot(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, coin: &CoinDrawState, input: &TextInput) -> Result<(), SlotDrawError> {
    assert!(matches!(d.context, 5 | 7), "slot draw: context {} is not the reforge (5) or guide (7) slot", d.context);
    draw_slot_inner(batch, assets, fonts, f, d, coin, input, None, false).map(|_| ())
}

/// `ItemSlot.Draw` for a slot of the pip list (context 22: the recipe icons and their ingredients, `CraftingUI.DrawRecipesList`
/// 161-266). The background is `Images/Inventory_Back4` in `Main.inventoryBack` (the caller's colour; ItemSlot.cs 2244-2248). With
/// `gold` (`DrawGoldBGForCraftingMaterial`, set for the focused recipe by the pip list, CraftingUI.cs 211) it is background 14 in
/// White times the alpha lerp (2259-2264). The light colour is the icon's only (it is not multiplied into context 22's background).
#[allow(clippy::too_many_arguments)]
pub fn draw_pip_slot(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, coin: &CoinDrawState, input: &TextInput, gold: bool) -> Result<(), SlotDrawError> {
    assert!(d.context == 22, "slot draw: context {} is not the pip list's (22)", d.context);
    draw_slot_inner(batch, assets, fonts, f, d, coin, input, None, gold).map(|_| ())
}

/// The body of `draw_inventory_slot_highlighted` and `draw_pip_slot` (`gold` only reaches context 22's background).
#[allow(clippy::too_many_arguments)]
fn draw_slot_inner(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, coin: &CoinDrawState, input: &TextInput, highlight: Option<[u8; 4]>, gold: bool) -> Result<Option<LinkPointOut>, SlotDrawError> {
    assert!(matches!(d.context, 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 14 | 15 | 22 | 29 | 32 | 34 | 35 | 41 | 42 | 43), "slot draw: context {} is not an inventory context (0-7, 14, 15, 22, 29, 32, 34, 35, 41, 42 or 43)", d.context);
    let color = if d.light == TRANSPARENT { WHITE } else { d.light };
    let it = &d.item;
    let air = it.type_ <= 0 || it.stack <= 0;
    // 2287-2310: a glow replaces the background and its colour (it runs after the switch, so it also wins over the new-and-shiny
    // highlight of 2100, which is why the glow comes first here).
    let s = d.scale;
    // `value` is the background texture (2128 default `TextureAssets.InventoryBack`); its size centres the icon below. 2337
    // (`if (!flag3)`): context 14 (the chat item snippet, ItemTagHandler) keeps the default for its size only and draws no
    // background, no pulse and no grid highlight.
    let (value_name, color2) = if d.context == 14 {
        ("Images/Inventory_Back", f.inventory_back)
    } else {
        match glow_background(d) {
            _ if f.lit == Some((d.context, d.slot)) => ("Images/Inventory_Back14", [255; 4]),
            Some(g) => g,
            None => inventory_background(f, d, gold)?,
        }
    };
    let value = assets.get(value_name);
    if d.context != 14 {
        batch.draw(value.id, value.size, None, Dst::Pos(d.position), mul(color2, 1.0), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
        // 2343-2350: the blocked-slot pulse, drawn over the background for contexts 0, 1, 2 and 32 (`IndicateBlockedSlot`, decision 52;
        // context 32 reads the void-bag pulse bytes, `item_inputs::bag_pulse`, 8d5b-2).
        if d.pulse > 0 && (d.context == 0 || d.context == 1 || d.context == 2 || d.context == 32) {
            let pulse = assets.get("Images/Inventory_Back21");
            batch.draw(pulse.id, pulse.size, None, Dst::Pos(d.position), pulse_color(d.pulse), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
        }
        // 2355-2357: the grid's selection highlight (context 41 only; the caller passes `Some` for the selected cell).
        if let (Some(back), 41) = (highlight, d.context) {
            let hl = assets.get("Images/Inventory_Back24");
            batch.draw(hl.id, hl.size, None, Dst::Pos(d.position), back, 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
        }
    }

    let vector = [value.size[0] as f32 * s, value.size[1] as f32 * s];
    // 2484: flag4 is a non-air item or a fading coin (`drawState.fadeItem > 0`).
    let fading = coin.fade_item > 0;
    if !air || fading {
        let center = [d.position[0] + vector[0] / 2.0, d.position[1] + vector[1] / 2.0];
        if is_a_coin(it.type_) || fading {
            // 2500-2503: the coin (the fading coin's type when fadeItem > 0), raised by coinYOffset * inventoryScale, in the
            // light colour, with itemFade * fadeScale (itemFade is 1: the carried item is air, see the named gaps).
            let coin_type = if fading { coin.fade_item } else { it.type_ };
            let at = [center[0], center[1] - coin.coin_y_offset * s];
            draw_item_coin(batch, assets, coin_type, coin.coin_anim_frame, at, s, 32.0, color, 0, f.g_fade, f.disco, coin.fade_scale)?;
        } else {
            // 2506: the environment colour is the light colour (`color`); White for every existing caller (no light given).
            draw_item_icon(batch, assets, f, d, center, s, color, 1.0)?;
        }
        // 2689-2704: the stack text (num22 is -1 in these contexts). A coin also shows it while its overload is above 0.
        if it.stack > 1 || coin.stack_text_draw_fade_overload > 0.0 {
            let ls = fonts.font(FontId::ItemStack).line_spacing as f32;
            let mut v4 = [10.0f32, 26.0 + ls];
            let (mut num23, alpha) = coin_stack_text_scale_alpha(s, coin);
            // 2694-2698: the material slot (43) moves the text by (-5, 7) and scales it by 1.2.
            if d.context == 43 {
                v4 = [v4[0] - 5.0, v4[1] + 7.0];
                num23 *= 1.2;
            }
            let pos = [d.position[0] + v4[0] * s, d.position[1] + v4[1] * s];
            let stack = { it.stack };
            stack_text_faded(batch, fonts, &stack.to_string(), pos, color, [0.0, ls], [num23, num23], num23, alpha, input)?;
        }
        // 2722-2727: the cross over an item still being researched.
        if d.context == 34 {
            let cd = assets.get("Images/CoolDown");
            let at = [center[0] - cd.size[0] as f32 * s / 2.0, center[1] - cd.size[1] as f32 * s / 2.0];
            batch.draw(cd.id, cd.size, None, Dst::Pos(at), mul(color, 0.5), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
        }
    } else if d.context == 6 {
        // 2753-2757: the trash icon of an empty slot, centred, colour (100, 100, 100, 100).
        let trash = assets.get("Images/Trash");
        let p6 = [
            d.position[0] + vector[0] / 2.0 - (trash.size[0] as f32 * s) / 2.0,
            d.position[1] + vector[1] / 2.0 - (trash.size[1] as f32 * s) / 2.0,
        ];
        batch.draw(trash.id, trash.size, None, Dst::Pos(p6), [100, 100, 100, 100], 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
    }
    // 2759-2776: the hotkey digit of context 0 slots 0-9 (10 is written 0), with the selected slot's colour and offset.
    if d.context == 0 && d.slot < 10 {
        let mut text = (d.slot + 1).to_string();
        if text == "10" {
            text = "0".to_string();
        }
        let selected = d.slot == f.selected_item;
        let (base, num30) = if selected { ([255, 255, 255, 200], -2.0f32) } else { (f.inventory_back, 0.0f32) };
        let pos = [d.position[0] + 6.0 * s, d.position[1] + (4.0 + num30) * s];
        stack_text(batch, fonts, &text, pos, base, [0.0, 0.0], [s, s], s, input)?;
    }
    // 2778-2781: the gamepad point at the slot (`position + vector * 0.75`, `vector` = the background size times the scale).
    Ok(slot_link_point(d.link_point_id, d.position, [value.size[0] as f32, value.size[1] as f32], s))
}

/// The pickup glow's background (ItemSlot.cs 2287-2296 for contexts 0 and 2, 2297-2310 for contexts 3, 4 and 32): background 13 with
/// `Color.Lerp(base, hue, (time / 300)^2 / 2)`, where `base` is (63, 65, 151) (inventory) or (104, 52, 52) for context 3 and
/// (130, 62, 102) for contexts 4 and 32 (each times `invAlpha / 255`), and `hue` is `Main.hslToRgb(hue, 1, 0.5)` times the same.
/// The glow needs a non-zero time, a non-air item that is not favourited, and a context with a glow array. No extra draw call: the
/// glow is the background itself. `None` when there is no glow, and the switch of `inventory_background` draws.
fn glow_background(d: &SlotDraw) -> Option<(&'static str, [u8; 4])> {
    let it = &d.item;
    let air = it.type_ <= 0 || it.stack <= 0;
    let g = d.glow;
    if g.time <= 0 || air || it.favorited != 0 {
        return None;
    }
    let base: [u8; 4] = match d.context {
        0 | 2 => [63, 65, 151, 255],
        3 => [104, 52, 52, 255],
        4 | 32 => [130, 62, 102, 255],
        _ => return None,
    };
    let a = g.inv_alpha / 255.0;
    let value_base = mul(base, a);
    let value_hue = mul(trs_present::npc_draw::hsl_to_rgb(g.hue, 1.0, 0.5), a);
    // 2290-2294: `num7 = time / 300`, squared, then Lerp by `num7 / 2`.
    let num = g.time as f32 / 300.0;
    let num = num * num;
    Some(("Images/Inventory_Back13", crate::chat::color_lerp(value_base, value_hue, num / 2.0)))
}

/// The client option `ItemSlot.Options.HighlightNewItems`.
static HIGHLIGHT_NEW_ITEMS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn highlight_new_items(on: bool) {
    HIGHLIGHT_NEW_ITEMS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The condition of ItemSlot.cs 2138 without the override: `Options.HighlightNewItems && newAndShiny && !hideNewAndShinyHighlightAt[context]
/// && !ItemID.Sets.NeverAppearsAsNewInInventory[type]` (hidden at contexts 13, 21, 37, 14, 22, 35, ItemSlot.cs 417-422; the set is
/// 71-74, the coins, ItemID.cs 1102). The caller has checked the item is new and shiny.
pub fn new_and_shiny_highlight(context: i32, item_type: i32) -> bool {
    HIGHLIGHT_NEW_ITEMS.load(std::sync::atomic::Ordering::Relaxed) && !matches!(context, 13 | 21 | 37 | 14 | 22 | 35) && !(71..=74).contains(&item_type)
}

/// The background of an inventory slot (ItemSlot.cs 2127-2226 for contexts 0, 2 and 6; see `draw_inventory_slot`).
fn inventory_background(f: &SlotFrame, d: &SlotDraw, gold: bool) -> Result<(&'static str, [u8; 4]), SlotDrawError> {
    let it = &d.item;
    let air = it.type_ <= 0 || it.stack <= 0;
    let back = f.inventory_back;
    // 2096: favorited with retainFavoriteOnMoveAt (contexts 0, 1, 2, 5, 32): 0, 1 and 2 draw background 10 (no colour change),
    // the void bag (32) draws background 19 (ItemSlot.cs 2139-2141).
    if !air && it.favorited != 0 && (d.context == 0 || d.context == 1 || d.context == 2 || d.context == 32) {
        let name = if d.context == 32 { "Images/Inventory_Back19" } else { "Images/Inventory_Back10" };
        return Ok((name, back));
    }
    // 2100: the new-and-shiny highlight: the override picks it; otherwise the client option decides, which is a named gap.
    if !air && it.new_and_shiny != 0 && (f.new_and_shiny_override || new_and_shiny_highlight(d.context, it.type_)) {
        let n = (f.mouse_text_colour as f32 / 255.0) * 0.2 + 0.8;
        return Ok(("Images/Inventory_Back15", multiply_rgba(back, color_f(n, n, n, 1.0))));
    }
    // 2184-2226 (the switch): context 0 slot < 10 is background 9 (2172-2175, before the switch), context 6 is background 7.
    if d.context == 0 && d.slot < 10 {
        return Ok(("Images/Inventory_Back9", back));
    }
    if d.context == 6 {
        return Ok(("Images/Inventory_Back7", back));
    }
    // 3 (the world chest, ChestUI.DrawSlots) is background 5, 4 and 32 (the bank and the void bag) are background 2 (ItemSlot.cs
    // 2195-2199, 8d5a; 8d5b-2).
    if d.context == 3 {
        return Ok(("Images/Inventory_Back5", back));
    }
    if d.context == 4 || d.context == 32 {
        return Ok(("Images/Inventory_Back2", back));
    }
    // 2244-2264 (the switch): the pip list's slots (22) are background 4 in the caller's colour; the focused recipe's gold background is
    // background 14 in White times `num5` (A / 255, lerped from 0 to 0.7 below 0.7, else 1), `DrawGoldBGForCraftingMaterial` (8d6b-2).
    if d.context == 22 || d.context == 35 {
        if gold {
            let a = back[3] as f32 / 255.0;
            let num5 = if a < 0.7 { get_lerp_value(0.0, 0.7, a, true) } else { 1.0 };
            return Ok(("Images/Inventory_Back14", mul([255, 255, 255, 255], num5)));
        }
        return Ok(if d.context == 35 { ("Images/Inventory_Back2", back) } else { ("Images/Inventory_Back4", back) });
    }
    // 2202-2203 (the switch): the reforge slot (5) and the guide slot (7) are background 4 in the inventory colour.
    if matches!(d.context, 5 | 7) {
        return Ok(("Images/Inventory_Back4", back));
    }
    // 2230 (the switch): the shop grid (15) is background 6 (8d5c-1). Its size is taken as 52 x 52 (the other backgrounds'), not checked.
    if d.context == 15 {
        return Ok(("Images/Inventory_Back6", back));
    }
    // 2245-2255 and 2279-2284 (the switch): the recipe slots 41 (the grid), 42 (the result) and 43 (the materials) are background 18
    // with the cyan theme of `Color(16, 36, 56, 180) * 0.9`; the light colour multiplies it (2324-2326, plan 70, 8d6a).
    // 2233-2240: the Journey grid, researched (29) and not yet (34).
    if d.context == 29 {
        return Ok(("Images/Inventory_Back18", [53, 69, 127, 255]));
    }
    if d.context == 34 {
        return Ok(("Images/Inventory_Back18", mul([25, 44, 65, 180], 0.9)));
    }
    if matches!(d.context, 41 | 42 | 43) {
        let c = shift_blue_to_cyan(mul([16, 36, 56, 180], 0.9));
        return Ok(("Images/Inventory_Back18", multiply_rgba(c, d.light)));
    }
    Ok(("Images/Inventory_Back", back))
}

/// `Main.rgbToHsl` (Main.cs 49049-49086), in the float path vanilla uses.
pub fn rgb_to_hsl(c: [u8; 4]) -> [f32; 3] {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) / 2.0;
    if mx == mn {
        return [0.0, 0.0, l];
    }
    let d = mx - mn;
    let s = if (l as f64) > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let mut h = 0.0f32;
    if mx == r {
        h = (g - b) / d + if g < b { 6.0 } else { 0.0 };
    }
    if mx == g {
        h = (b - r) / d + 2.0;
    }
    if mx == b {
        h = (r - g) / d + 4.0;
    }
    [h / 6.0, s, l]
}

/// `Utils.ShiftHue(color, hueShift, luminanceShift, saturationBoost)` (Utils.cs 415-424), with `Main.hslToRgb` for the result
/// (its alpha is the colour's alpha).
fn shift_hue(c: [u8; 4], hue_shift: f32, lum_shift: f32, sat_boost: f32) -> [u8; 4] {
    let v = rgb_to_hsl(c);
    let mut num = (v[0] + hue_shift) % 1.0;
    if num < 0.0 {
        num += 1.0;
    }
    let lum = (v[2] + lum_shift).clamp(0.0, 1.0);
    let rgb = trs_present::npc_draw::hsl_to_rgb(num, v[1] + sat_boost, lum);
    [rgb[0], rgb[1], rgb[2], c[3]]
}

/// `Utils.ShiftBlueToCyanTheme` (Utils.cs 426-429): `ShiftHue(color, -0.04, 0.04, 0.2)`.
pub fn shift_blue_to_cyan(c: [u8; 4]) -> [u8; 4] {
    shift_hue(c, -0.04, 0.04, 0.2)
}

/// One inventory slot's input for the layer drivers below: the item record, its dye colour and the non-animated flag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InvItem {
    pub item: ItemRecord,
    pub color: [u8; 4],
    pub animated: bool,
}

/// `DrawInterface_38_MouseCarriedObject` (Main.cs 46114-46131): the carried item drawn at the cursor, as `ItemSlot.Draw(spriteBatch,
/// ref inv, 21, new Vector2(mouseX, mouseY))` with `Main.inventoryScale = cursorScale`. Context 21 has no background (`flag3`, ItemSlot.cs
/// 2226-2228), no fade and no highlight (`GetDimSlotForMouseItem` and `ShouldHighlightSlotForMouseItem` have no case for 21), no empty
/// icon, the coin path when the item is a coin, the icon (`DrawItemIcon`, `itemFade` 1, the environment colour White), and
/// the stack text (2689-2704, the same as the inventory contexts). The potion and mana overlays are for context 13 and 34 only.
///
/// Inputs (each a caller value, not stored by the client): `cursor` (`mouseX`, `mouseY`, the cursor position in the UI scale: a live
/// driver input, as `mH` in 8d1b2), `cursor_scale` (`Main.cursorScale`, the client's own value, decision 22), `glow` (the value of
/// `CraftingEffects.GetGlow(item)`) and `flashy` (`Main.FlashyEffectsInterface`). A glow above zero with the flashy effects on draws a
/// second icon over the first in one colour, larger as the glow fades (ItemSlot.cs 2508-2530, the `MouseItem` pass).
/// Returns `Ok(false)` when the carried item is air (vanilla's `else` branch of layer 38 is not in this function).
#[allow(clippy::too_many_arguments)]
pub fn draw_carried_item(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, item: &InvItem, cursor: [f32; 2], cursor_scale: f32, glow: f32, flashy: bool, input: &TextInput) -> Result<bool, SlotDrawError> {
    let it = &item.item;
    if it.type_ <= 0 || it.stack <= 0 {
        return Ok(false);
    }
    let d = SlotDraw { link_point_id: -1, item: *it, color: item.color, context: 21, slot: 0, position: cursor, light: [0, 0, 0, 0], scale: cursor_scale, count: -1, animated: item.animated, pulse: 0, glow: Default::default() };
    // The layer sets DoGlowingMouseItemDraw itself; its glow is the separate check below, so the frame's flag is off here.
    let mut f2 = *f;
    f2.do_glowing_mouse_item_draw = false;
    let s = cursor_scale;
    let value = assets.get("Images/Inventory_Back");
    // `vector = value.Size() * inventoryScale` (the icon centre); no background is drawn for context 21.
    let vector = [value.size[0] as f32 * s, value.size[1] as f32 * s];
    let center = [cursor[0] + vector[0] / 2.0, cursor[1] + vector[1] / 2.0];
    if is_a_coin(it.type_) {
        draw_item_coin(batch, assets, it.type_, 0, center, s, 32.0, WHITE, 0, f.g_fade, f.disco, 1.0)?;
    } else {
        draw_item_icon(batch, assets, &f2, &d, center, s, WHITE, 1.0)?;
    }
    if glow > 0.0 && flashy {
        let g2 = glow * glow;
        let (big, from) = (s * remap(g2, 1.0, 0.0, 1.0, 2.0), batch.sprites().len());
        if is_a_coin(it.type_) {
            draw_item_coin(batch, assets, it.type_, 0, center, big, 32.0, WHITE, 0, f.g_fade, f.disco, 1.0)?;
        } else {
            draw_item_icon(batch, assets, &f2, &d, center, big, WHITE, 1.0)?;
        }
        // `Main.OurFavoriteColor`, and the saturation.
        let saturation = g2 * remap(glow, 1.0, 0.95, 0.5, 1.0);
        batch.shade_from(from, trs_render::ShaderId::ITEM_GLOW, [1.0, 231.0 / 255.0, 69.0 / 255.0, saturation, 0.0, 0.0, 0.0, 0.0]);
    }
    if it.stack > 1 {
        let ls = fonts.font(FontId::ItemStack).line_spacing as f32;
        let v4 = [10.0f32, 26.0 + ls];
        let pos = [cursor[0] + v4[0] * s, cursor[1] + v4[1] * s];
        let stack = { it.stack };
        stack_text(batch, fonts, &stack.to_string(), pos, WHITE, [0.0, ls], [s, s], s, input)?;
    }
    Ok(true)
}

/// A slot's hover name (`Main.hoverItemName`, written by `ItemSlot.MouseHover` 3176-3268), as a key the caller resolves to text.
#[derive(Clone, Debug, PartialEq)]
pub enum SlotHoverName {
    /// `Lang.inter[i]`.
    Inter(usize),
    /// `Language.GetTextValue(key)` (context 38: `UI.DisplayDollWeapon`).
    GameUi(&'static str),
    /// The item's `Item.Name`, then `" (stack)"` when the stack is above 1 (the caller formats both: `item_type`, `stack`).
    Item { item_type: i32, stack: i32 },
    /// `Lang.inter[first] + " " + rest` (contexts 11 and 8/9/23/26 with a slot of 10 or more). A null `rest` is an empty suffix
    /// (C# string concatenation with null), so `None` gives `Lang.inter[first] + " "`.
    Joined(usize, Option<Box<SlotHoverName>>),
}

/// `ItemSlot.MouseHover(inv, context, slot)` (ItemSlot.cs 3176-3268): the hover name of one slot, for the item in it.
///
/// Inputs: `context` and `slot`; `item_type` and `stack` of the item the caller resolved (for a loadout context with an empty
/// slot, `canLoadoutShareAt` and `GetSharedLoadoutItem` are the caller's: pass the shared item, or air); and `prior`, the value of
/// `Main.hoverItemName` before this call (a client global, the caller's per-frame value: the contexts 6, 8/9/23/26 and 11 read it).
/// Returns the new `Main.hoverItemName` (`None` for a null name).
///
/// Not written here: `Main.HoverItem` (the clone with `tooltipContext`, `tooltipSlot`, `wornArmor`, `social` and `buy`: the tooltip
/// item is 8e1), and `_customCurrencyForSavings` (a shop state, 8d5). Vanilla's `MouseHover` does not write `player.mouseInterface`
/// (the only write in ItemSlot.cs is the read in the context 28 branch of `Draw`), so a slot hover sets no mouse interface.
pub fn slot_hover_name(context: i32, slot: i32, item_type: i32, stack: i32, prior: Option<SlotHoverName>) -> Option<SlotHoverName> {
    // 3178: the trash slot's default name, before the item branch (which overwrites it for a non-air item).
    let mut name = if context == 6 && prior.is_none() { Some(SlotHoverName::Inter(3)) } else { prior.clone() };
    if item_type > 0 && stack > 0 {
        return Some(SlotHoverName::Item { item_type, stack });
    }
    if matches!(context, 10 | 11 | 24) {
        name = Some(SlotHoverName::Inter(9));
    }
    if context == 11 {
        // 3218: Lang.inter[11] + " " + the name just set above.
        name = Some(SlotHoverName::Joined(11, name.clone().map(Box::new)));
    }
    if matches!(context, 8 | 9 | 23 | 26) {
        if slot == 0 || slot == 10 || context == 26 {
            name = Some(SlotHoverName::Inter(12));
        } else if slot == 1 || slot == 11 {
            name = Some(SlotHoverName::Inter(13));
        } else if slot == 2 || slot == 12 {
            name = Some(SlotHoverName::Inter(14));
        } else if slot >= 10 {
            // 3237: Lang.inter[11] + " " + the name before this branch (the caller's prior value).
            name = Some(SlotHoverName::Joined(11, prior.clone().map(Box::new)));
        }
    }
    match context {
        12 | 25 | 27 | 33 => name = Some(SlotHoverName::Inter(57)),
        16 => name = Some(SlotHoverName::Inter(90)),
        17 | 39 => name = Some(SlotHoverName::Inter(91)),
        19 => name = Some(SlotHoverName::Inter(92)),
        18 => name = Some(SlotHoverName::Inter(93)),
        20 => name = Some(SlotHoverName::Inter(94)),
        38 => name = Some(SlotHoverName::GameUi("UI.DisplayDollWeapon")),
        _ => {}
    }
    name
}

#[cfg(test)]
mod hover_tests {
    use super::*;

    fn inter(i: usize) -> Option<SlotHoverName> {
        Some(SlotHoverName::Inter(i))
    }

    #[test]
    fn item_name_is_the_item_and_stack_for_any_context() {
        let n = slot_hover_name(0, 3, 75, 5, inter(9));
        assert_eq!(n, Some(SlotHoverName::Item { item_type: 75, stack: 5 }));
        // A non-air item overwrites the trash default and the prior name (the early return of 3207-3209).
        assert_eq!(slot_hover_name(6, 0, 75, 1, None), Some(SlotHoverName::Item { item_type: 75, stack: 1 }));
    }

    #[test]
    fn air_trash_slot_defaults_to_inter_3_only_when_null() {
        assert_eq!(slot_hover_name(6, 0, 0, 0, None), inter(3));
        assert_eq!(slot_hover_name(6, 0, 0, 0, Some(SlotHoverName::GameUi("x"))), Some(SlotHoverName::GameUi("x")));
    }

    #[test]
    fn air_contexts_with_fixed_names() {
        assert_eq!(slot_hover_name(10, 0, 0, 0, None), inter(9));
        assert_eq!(slot_hover_name(24, 0, 0, 0, None), inter(9));
        assert_eq!(slot_hover_name(12, 4, 0, 0, None), inter(57));
        assert_eq!(slot_hover_name(33, 4, 0, 0, None), inter(57));
        assert_eq!(slot_hover_name(16, 0, 0, 0, None), inter(90));
        assert_eq!(slot_hover_name(17, 0, 0, 0, None), inter(91));
        assert_eq!(slot_hover_name(39, 0, 0, 0, None), inter(91));
        assert_eq!(slot_hover_name(19, 0, 0, 0, None), inter(92));
        assert_eq!(slot_hover_name(18, 0, 0, 0, None), inter(93));
        assert_eq!(slot_hover_name(20, 0, 0, 0, None), inter(94));
        assert_eq!(slot_hover_name(38, 0, 0, 0, None), Some(SlotHoverName::GameUi("UI.DisplayDollWeapon")));
    }

    #[test]
    fn context_11_joins_its_prefix_to_the_name_just_set() {
        assert_eq!(slot_hover_name(11, 0, 0, 0, None), Some(SlotHoverName::Joined(11, Some(Box::new(SlotHoverName::Inter(9))))));
    }

    #[test]
    fn equipment_slot_names_by_slot_index() {
        assert_eq!(slot_hover_name(8, 0, 0, 0, None), inter(12));
        assert_eq!(slot_hover_name(9, 10, 0, 0, None), inter(12));
        assert_eq!(slot_hover_name(23, 1, 0, 0, None), inter(13));
        assert_eq!(slot_hover_name(8, 11, 0, 0, None), inter(13));
        assert_eq!(slot_hover_name(9, 2, 0, 0, None), inter(14));
        assert_eq!(slot_hover_name(26, 7, 0, 0, None), inter(12));
    }

    #[test]
    fn equipment_slot_of_10_or_more_joins_the_prior_name() {
        let n = slot_hover_name(8, 13, 0, 0, Some(SlotHoverName::Inter(57)));
        assert_eq!(n, Some(SlotHoverName::Joined(11, Some(Box::new(SlotHoverName::Inter(57))))));
        // A null prior name is an empty suffix (C# concatenation with null).
        assert_eq!(slot_hover_name(8, 13, 0, 0, None), Some(SlotHoverName::Joined(11, None)));
    }

    #[test]
    fn other_contexts_keep_the_prior_name() {
        assert_eq!(slot_hover_name(0, 0, 0, 0, inter(9)), inter(9));
        assert_eq!(slot_hover_name(2, 0, 0, 0, None), None);
    }
}

#[cfg(test)]
mod coin_draw_tests {
    use super::*;
    use trs_render::{Blend, SpriteSampler};

    fn frame_of(t: i32, stack: i32, context: i32) -> SlotDraw {
        // glowMask -1 is "no glow mask"; the record default is 0.
        let item = ItemRecord { type_: t, stack, glow_mask: -1, ..ItemRecord::default() };
        SlotDraw { link_point_id: -1, item, color: [0, 0, 0, 0], context, slot: 3, position: [10.0, 20.0], light: [0, 0, 0, 0], scale: 1.0, count: -1, animated: false, pulse: 0, glow: Default::default() }
    }

    #[test]
    fn the_animated_items_step_their_sheet() {
        // The fallen star: eight frames of 24, five ticks each, forth and back.
        let row = |ticks| animation_frame(75, ticks, [22, 192])[1] / 24;
        assert_eq!([0, 4, 5, 35, 40, 65, 70].map(row), [0, 0, 1, 7, 6, 1, 0]);
        assert_eq!(animation_frame(520, 6 * 5, [20, 88]), [0, 22, 20, 20]);
        assert_eq!(animation_frame(357, 1_000_000, [30, 90]), [0, 0, 30, 28], "food keeps its first frame");
    }

    fn slot_frame() -> SlotFrame {
        SlotFrame {
            selected_item: 0,
            hotbar: 0,
            has_override: false,
            inventory_back: [200, 200, 200, 200],
            mouse_text_colour: 255,
            ess_scale: 1.0,
            g_fade: 255,
            disco: [0, 0, 0],
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 1,
            mana_potion_delay: 0,
            item_ticks: 0,
        }
    }

    /// A batch with one open begin and one texture of the given size. The coin tests pass the extracted sizes (`coin::COIN_TEXTURES`);
    /// the size-limit test passes a synthetic sheet, since it tests the rule and not a real texture.
    fn setup(name: &str, w: u32, h: u32) -> (UiBatch, Assets) {
        let mut assets = Assets::new();
        assets.add(name, w, h);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        (batch, assets)
    }

    /// (src, dst, colour, origin, scale) of the texture call `i`.
    fn texture_call(batch: &UiBatch, i: usize) -> (Option<[i32; 4]>, Dst, [u8; 4], [f32; 2], [f32; 2], f32) {
        match &batch.calls()[i] {
            trs_render::ui::UiCall::Texture { src, dst, color, origin, scale, .. } => (*src, *dst, *color, *origin, *scale, 0.0),
            other => panic!("expected a texture call, got {other:?}"),
        }
    }

    #[test]
    fn coin_draw_takes_frame_from_the_sheet_and_centres_the_origin() {
        // Coin 72 (Coin_1, 12 x 128), frame 3: the frame is 12 x 16 at y 48 (one column, eight rows). It fits the limit: the fit is 1.
        let (mut batch, assets) = setup("Images/Coin_1", 12, 128);
        let s = draw_item_coin(&mut batch, &assets, 72, 3, [50.0, 60.0], 0.75, 32.0, [255, 255, 255, 255], 0, 255, [0, 0, 0], 1.0).unwrap();
        assert_eq!(s, 0.75);
        let (src, dst, color, origin, scale, _) = texture_call(&batch, 0);
        assert_eq!(src, Some([0, 48, 12, 16]));
        assert_eq!(dst, Dst::Pos([50.0, 60.0]));
        assert_eq!(origin, [6.0, 8.0]); // the frame's centre
        assert_eq!(scale, [0.75, 0.75]);
        assert_eq!(color, mul(multiply_rgba(arr(item_get_alpha(72, rgba([255, 255, 255, 255]), 0, 255, [0, 0, 0])), WHITE), 1.0));
    }

    #[test]
    fn coin_draw_fits_a_large_frame_to_the_size_limit() {
        // The real Coin_0 (12 x 112, read through trs_assets; the old 64 x 512 fixture was not a real size): an 8-frame
        // column, so the frame is 12 x 14 and fits the limit at scale 1.0.
        let (mut batch, assets) = setup("Images/Coin_0", 12, 112);
        let s = draw_item_coin(&mut batch, &assets, 71, 0, [0.0, 0.0], 1.0, 32.0, [255, 255, 255, 255], 0, 255, [0, 0, 0], 1.0).unwrap();
        assert_eq!(s, 1.0);
        let (src, _, _, origin, scale, _) = texture_call(&batch, 0);
        assert_eq!(src, Some([0, 0, 12, 14]));
        assert_eq!(origin, [6.0, 7.0]);
        assert_eq!(scale, [1.0, 1.0]);
    }

    #[test]
    fn fade_out_draws_the_fading_coin_type_with_its_fade_scale() {
        // An emptied slot: the coin type 73 keeps drawing (Coin_2, 12 x 144: frame 1 is 12 x 18 at y 18), with itemFade * fadeScale = 0.6.
        let (mut batch, assets) = setup("Images/Coin_2", 12, 144);
        draw_item_coin(&mut batch, &assets, 73, 1, [5.0, 5.0], 1.0, 32.0, [255, 255, 255, 255], 0, 255, [0, 0, 0], 0.6).unwrap();
        let (src, _, color, _, _, _) = texture_call(&batch, 0);
        assert_eq!(src, Some([0, 18, 12, 18]));
        let full = mul(multiply_rgba(arr(item_get_alpha(73, rgba([255, 255, 255, 255]), 0, 255, [0, 0, 0])), WHITE), 1.0);
        assert_eq!(color, mul(full, 0.6));
    }

    #[test]
    fn a_coin_draws_as_a_coin_in_the_crafting_list_and_on_the_cursor() {
        for ctx in [15, 21, 22] {
            let (mut batch, mut assets) = setup("Images/Coin_0", 12, 112);
            for back in ["", "4", "6"] {
                assets.add(&format!("Images/Inventory_Back{back}"), 52, 52);
            }
            let fonts = crate::inworld::chest_panel_tests::empty_fonts(&mut assets);
            if ctx == 21 {
                let coin = InvItem { item: frame_of(71, 1, ctx).item, color: TRANSPARENT, animated: false };
                draw_carried_item(&mut batch, &assets, &fonts, &slot_frame(), &coin, [5.0, 5.0], 1.0, 0.0, false, &TextInput::default()).unwrap();
            } else {
                draw_inventory_slot(&mut batch, &assets, &fonts, &slot_frame(), &frame_of(71, 1, ctx), &CoinDrawState::default(), &TextInput::default()).unwrap();
            }
        }
    }

    #[test]
    fn stack_text_scale_and_alpha_follow_the_coin_state() {
        // num23 = inventoryScale * stackTextScale; num24 = the overload when above 0, else 1.
        let c = CoinDrawState { stack_text_scale: 1.25, stack_text_draw_fade_overload: 0.7, ..CoinDrawState::default() };
        assert_eq!(coin_stack_text_scale_alpha(0.5, &c), (0.625, 0.7));
        // A coin at rest: overload -1 gives alpha 1; the scale is the inventory scale.
        assert_eq!(coin_stack_text_scale_alpha(0.5, &CoinDrawState::default()), (0.5, 1.0));
    }

    #[test]
    fn non_coin_slot_keeps_the_scale_and_alpha_it_had() {
        // The default draw state leaves the stack text as it was for every scale (exact f32 products).
        for s in [0.6f32, 0.75, 1.0, 1.3] {
            assert_eq!(coin_stack_text_scale_alpha(s, &CoinDrawState::default()), (s, 1.0));
        }
    }
}

/// The pickup glow's background (plan 70, 8d5e glow draw): vanilla's colours by hand, for `Main.invAlpha` 255 (so the alpha factor is 1).
#[cfg(test)]
mod glow_draw_tests {
    use super::*;

    const RED_HUE: f32 = 0.0;

    fn slot_of(context: i32, stack: i32, favorited: u8, glow: SlotGlow) -> SlotDraw {
        let item = ItemRecord { type_: 1, stack, favorited, ..ItemRecord::default() };
        SlotDraw { link_point_id: -1, item, color: [0; 4], context, slot: 0, position: [0.0, 0.0], light: [0, 0, 0, 0], scale: 1.0, count: -1, animated: false, pulse: 0, glow }
    }

    fn glow(time: i32, hue: f32) -> SlotGlow {
        SlotGlow { time, hue, inv_alpha: 255.0 }
    }

    #[test]
    fn inventory_glow_at_full_time_is_lerped_to_the_hue() {
        // base (63, 65, 151) and hue red (255, 0, 0): Lerp by (300/300)^2 / 2 = 0.5.
        let got = glow_background(&slot_of(0, 1, 0, glow(300, RED_HUE)));
        assert_eq!(got, Some(("Images/Inventory_Back13", [159, 32, 75, 255])));
        // Context 2 (the ammo row) reads the same inventory arrays and colours.
        assert_eq!(glow_background(&slot_of(2, 1, 0, glow(300, RED_HUE))), got);
    }

    #[test]
    fn inventory_glow_fades_with_the_squared_time() {
        // time 150: (150/300)^2 = 0.25, Lerp by 0.125.
        let got = glow_background(&slot_of(0, 1, 0, glow(150, RED_HUE)));
        assert_eq!(got, Some(("Images/Inventory_Back13", [87, 56, 132, 255])));
    }

    #[test]
    fn chest_glow_uses_the_context_base_colour() {
        // context 3 base (104, 52, 52); context 4 and 32 base (130, 62, 102); both lerp to red at 0.5.
        assert_eq!(glow_background(&slot_of(3, 1, 0, glow(300, RED_HUE))), Some(("Images/Inventory_Back13", [179, 26, 26, 255])));
        assert_eq!(glow_background(&slot_of(4, 1, 0, glow(300, RED_HUE))), Some(("Images/Inventory_Back13", [192, 31, 51, 255])));
        assert_eq!(glow_background(&slot_of(32, 1, 0, glow(300, RED_HUE))), Some(("Images/Inventory_Back13", [192, 31, 51, 255])));
    }

    #[test]
    fn no_glow_when_the_time_is_zero_or_the_slot_is_excluded() {
        assert_eq!(glow_background(&slot_of(0, 1, 0, glow(0, RED_HUE))), None, "time 0 draws as before");
        assert_eq!(glow_background(&slot_of(0, 1, 0, SlotGlow::default())), None, "the default glow draws nothing");
        assert_eq!(glow_background(&slot_of(0, 1, 1, glow(300, RED_HUE))), None, "a favourited item keeps its background");
        assert_eq!(glow_background(&slot_of(0, 0, 0, glow(300, RED_HUE))), None, "an air slot keeps its background");
        assert_eq!(glow_background(&slot_of(6, 1, 0, glow(300, RED_HUE))), None, "the trash slot has no glow in vanilla");
        assert_eq!(glow_background(&slot_of(1, 1, 0, glow(300, RED_HUE))), None, "the hotbar has no glow in vanilla");
    }

    #[test]
    fn a_glow_replaces_the_inventory_background_and_keeps_the_others() {
        // With no glow the switch draws; the default glow is not drawn as a glow, so an ordinary slot keeps background 9 (slot < 10).
        let plain = slot_of(0, 1, 0, SlotGlow::default());
        assert!(glow_background(&plain).is_none());
        let (name, _) = inventory_background(&slot_frame_for_glow(), &plain, false).unwrap();
        assert_eq!(name, "Images/Inventory_Back9");
    }

    /// A frame with the fields the background reads (only `inventory_back`).
    fn slot_frame_for_glow() -> SlotFrame {
        SlotFrame {
            selected_item: 0,
            hotbar: 0,
            has_override: false,
            inventory_back: [255, 255, 255, 255],
            mouse_text_colour: 255,
            ess_scale: 1.0,
            g_fade: 255,
            disco: [0; 3],
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 0,
            mana_potion_delay: 0,
            item_ticks: 0,
        }
    }
}

/// Plan 71, 9c4c2: the `ItemSlot.Draw` gamepad producer (ItemSlot.cs 2778-2781) is wired into the inventory slot draw.
#[cfg(test)]
mod link_point_draw_tests {
    use super::*;
    use std::collections::HashMap;
    use trs_render::{Blend, SpriteSampler};

    /// An empty slot (air, no stack) of context 2 at (20, 20), scale 0.85: no icon, no text, so the fonts are never read.
    fn air_slot(link_point_id: i32) -> SlotDraw {
        let item = ItemRecord { type_: 0, stack: 0, glow_mask: -1, ..ItemRecord::default() };
        SlotDraw { link_point_id, item, color: [0; 4], context: 2, slot: 3, position: [20.0, 20.0], light: [0; 4], scale: 0.85, count: -1, animated: false, pulse: 0, glow: Default::default() }
    }

    fn frame() -> SlotFrame {
        SlotFrame {
            selected_item: 0,
            hotbar: 0,
            has_override: false,
            inventory_back: [200, 200, 200, 200],
            mouse_text_colour: 255,
            ess_scale: 1.0,
            g_fade: 255,
            disco: [0; 3],
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 1,
            mana_potion_delay: 0,
            item_ticks: 0,
        }
    }

    fn fonts() -> std::rc::Rc<TextFonts> {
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

    /// Runs the draw on a fresh batch whose background is 56 x 56 (the size of vanilla's `InventoryBack` textures), and returns
    /// the returned point and the batch's calls as text.
    fn run(d: &SlotDraw) -> (Option<LinkPointOut>, String) {
        let f = frame();
        let (name, _) = inventory_background(&f, d, false).unwrap();
        let mut assets = Assets::new();
        assets.add(name, 56, 56);
        let fonts = fonts();
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let out = draw_inventory_slot_linked(&mut batch, &assets, &fonts, &f, d, &CoinDrawState::default(), &TextInput::default(), None).unwrap();
        batch.end().unwrap();
        (out, format!("{:?}", batch.calls()))
    }

    /// `if (gamepadPointForSlot != -1)` (cs 2778): a slot with point 100 records `position + vector * 0.75` (cs 2483, 2780) with
    /// vector = 56 * 0.85 = 47.6, so (20 + 35.7) = 55.7 at UI scale 1.0, stored as 83.55 at 1.5 and 111.4 at 2.0 (`stored`, cs 479).
    #[test]
    fn slot_with_a_point_records_the_hand_value() {
        let (out, _) = run(&air_slot(100));
        let out = out.expect("a point is recorded");
        assert_eq!(out.id, 100);
        assert!((out.position[0] - 55.7).abs() < 1e-3 && (out.position[1] - 55.7).abs() < 1e-3, "{:?}", out.position);
        for (scale, want) in [(1.0f32, 55.7f32), (1.5, 83.55), (2.0, 111.4)] {
            let s = out.stored(scale);
            assert!((s[0] - want).abs() < 1e-2 && (s[1] - want).abs() < 1e-2, "scale {scale}: {s:?}");
        }
    }

    /// Point -1 (no gamepad point for the slot) records nothing, and the drawn calls are the same as with a point.
    #[test]
    fn the_point_changes_no_drawn_output() {
        let (none, calls_none) = run(&air_slot(-1));
        let (some, calls_some) = run(&air_slot(100));
        assert_eq!(none, None);
        assert!(some.is_some());
        assert_eq!(calls_none, calls_some);
    }
}
