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
//! Named hooks: each is a `SlotDrawError` returned BEFORE anything is drawn, so a slot is either drawn in full or not at all:
//! - `Coin`: `item.IsACoin` (types 71-74), the coin path (`CoinSlot.DrawItemCoin`, 8d3).
//! - `Animated`: `Main.itemAnimations[type]` is set (a `DrawAnimation` frame; the caller says so in `SlotDraw::animated`).
//! - `GlowMask`: `item.glowMask != -1` (not 3779, 46, 5462): the glow layer with its phase, disco, 5669, 3858 and trusty colours
//!   (DrawItemIcon 2898-2952), and `GetPhaseColor` (Item.cs 49063) and `GetTrustyPalGlowColor` (2999-3006) are not ported.
//! - `Overlay`: the special overlays of 2530-2600 (types 5324, 5329, 5330, 6168, 6169, 6193, 6194) and `ItemID.Sets.TrapSigned` and
//!   `ItemID.Sets.DrawUnsafeIndicator` (the wire and the unsafe textures, DrawItemIcon 2919-2935 and 2955-2962 in the source's order).
//! - `Notification`: the 5667 and 6174 notification icon when `ownedProjectileCounts[1098]` or `[1123]` is positive (2955).
//! - `MouseGlow`: `Main.DoGlowingMouseItemDraw` (the carried item's glow, 8e1; the flag is a client value).
//! Not in the frame at all: `_nextTickDrawAvailable` (set by sort and chest open, 8d4 and 8d5; empty here), the gamepad path
//! (`UILinkPointNavigator` and the radial draw mode: `PlayerInput.UsingGamepadUI` is false in the hotbar), `GetDimSlotForMouseItem`
//! and `ShouldHighlightSlotForMouseItem` (ItemSlot.cs 1274-1398: no case for context 13, so the fade is 1 and no highlight; the
//! carried item of 8d1c adds nothing here), and the coin draw state (`CoinSlot.UpdateDrawState` for context 13 is the default state).
//! `Options.HighlightNewItems` is not read: `hideNewAndShinyHighlightAt[13]` is true (ItemSlot.cs 417), so only the override
//! (`DrawNewAndShinyHighlightOverride`, a client static) can pick the new-item background, and it is an input.

use terraria_rs::item::id_sets::{DRAW_UNSAFE_INDICATOR, TRAP_SIGNED};
use terraria_rs::item_record::ItemRecord;
use trs_present::player_colour::Rgba;
use trs_present::player_held::{item_get_alpha, item_get_color, item_get_light};
use trs_render::ui::{Dst, UiBatch, UiError};

use crate::chat::{multiply_rgba, ChatError};
use crate::draw::{color_mul, Assets};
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
    /// `Main.DoGlowingMouseItemDraw` (the carried item's glow: a hook, 8e1).
    pub do_glowing_mouse_item_draw: bool,
    /// `ownedProjectileCounts[1098] > 0 || ownedProjectileCounts[1123] > 0` (the notification icon of 5667 and 6174).
    pub owned_notification_projectiles: bool,
    /// `player.potionDelay` and `potionDelayTime` (the potion overlay's fraction, 2713), and `manaPotionDelay` (2719).
    pub potion_delay: i32,
    pub potion_delay_time: i32,
    pub mana_potion_delay: i32,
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
    /// `Main.itemAnimations[type] != null` (a hook; false for the non-animated items).
    pub animated: bool,
    /// The blocked-slot pulse of this slot (version 50, plan 70 8d2f, decision 52): 0 for no pulse, else the vanilla entry's
    /// `time + 1` (`playerSlotPulseEffects[slot]`, read from the snapshot). Drawn in contexts 0 and 2 (ItemSlot.cs 2340-2349).
    pub pulse: u8,
}

/// Why a slot is not drawn: a named hook (nothing was drawn) or a text or UI error from the batch.
#[derive(Debug, Clone, PartialEq)]
pub enum SlotDrawError {
    Ui(UiError),
    Chat(String),
    Coin,
    Animated,
    GlowMask,
    Overlay,
    Notification,
    MouseGlow,
    /// A new-and-shiny item outside the override: `Options.HighlightNewItems` (a client option) decides the background, and the
    /// frame does not carry it (8d1b1 named gap).
    NewAndShiny,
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

/// The checks of every hook for a slot that would be drawn (`flag4`: a non-air item). Runs before any draw.
pub(crate) fn check_hooks(f: &SlotFrame, d: &SlotDraw) -> Result<(), SlotDrawError> {
    let it = &d.item;
    let air = it.type_ <= 0 || it.stack <= 0;
    if air {
        return Ok(());
    }
    if is_a_coin(it.type_) {
        return Err(SlotDrawError::Coin);
    }
    if d.animated {
        return Err(SlotDrawError::Animated);
    }
    if it.glow_mask != -1 && it.type_ != 3779 && it.type_ != 46 && it.type_ != 5462 {
        return Err(SlotDrawError::GlowMask);
    }
    let special = matches!(it.type_, 5324 | 5329 | 5330 | 6168 | 6169 | 6193 | 6194);
    if special || TRAP_SIGNED.get(it.type_) != 0 || DRAW_UNSAFE_INDICATOR.get(it.type_) != 0 {
        return Err(SlotDrawError::Overlay);
    }
    if (it.type_ == 5667 || it.type_ == 6174) && f.owned_notification_projectiles {
        return Err(SlotDrawError::Notification);
    }
    if f.do_glowing_mouse_item_draw {
        return Err(SlotDrawError::MouseGlow);
    }
    Ok(())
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

/// `ItemSlot.DrawItemIcon(item, context 13, sb, center, scale, 32, environment, itemFade 1)` for a non-animated item with no glow
/// mask (the hooks are checked first). Returns the final draw scale (`finalDrawScale`).
/// `fade` is `itemFade` (1 for the hotbar and the inventory; the equipment pages take 0.6 for a shared loadout item, plan 70 8d1b2).
pub(crate) fn draw_item_icon(batch: &mut UiBatch, assets: &Assets, f: &SlotFrame, d: &SlotDraw, center: [f32; 2], scale: f32, environment: [u8; 4], fade: f32) -> Result<f32, SlotDrawError> {
    let it = &d.item;
    let t = it.type_;
    let tex = assets.get(&format!("Images/Item_{t}"));
    let frame = [0, 0, tex.size[0] as i32, tex.size[1] as i32];
    // DrawItem_GetColorAndScale (2972-2988): the light, then the fit to sizeLimit 32.
    let mut scale2: f32 = 1.0;
    let item_light = arr(item_get_light(rgba(environment), &mut scale2, t, 1.0, f.ess_scale, f.disco));
    let mut num: f32 = 1.0;
    let (fw, fh) = (frame[2] as f32, frame[3] as f32);
    if fw > 32.0 || fh > 32.0 {
        num = if (frame[2]) <= (frame[3]) { 32.0 / fh } else { 32.0 / fw };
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
    check_hooks(f, d)?;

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
        scale_out = draw_item_icon(batch, assets, f, d, center, s, color, 1.0)?;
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
/// row, 42652-42672) and 6 (the trash slot, `DrawTrashItemSlot` 43251-43268).
///
/// Ported from `ItemSlot.Draw` (ItemSlot.cs 2083-2783) for these contexts, with the same draw order: the background (2127-2226,
/// the favourite background 10 for contexts 0 and 2, background 9 for slot < 10 of context 0, background 7 for context 6, the
/// default background otherwise), the icon `DrawItemIcon` (2506, the same as the hotbar), the stack text (2689-2704, `num22` is -1
/// here: the hotbar count is context 13 only), the trash icon of an empty context 6 slot (2753-2757), and the hotkey digit of context
/// 0 slots 0-9 (2759-2776, drawn last, at `(6, 4 + num30) * inventoryScale`, with `num30` -2 for the selected slot; the scale is
/// `inventoryScale`, as the call passes it, not the `num29` that the selected slot multiplies).
///
/// Named gaps (each a named hook or input; the probe fixtures are checked for them, see `tests/inventory_layer.rs`):
/// - `Main.inventoryGlowTime` / `inventoryGlowHue` (contexts 0 and 2, 2287-2296: the pickup glow, a client animation with `Main.invAlpha`):
///   not in the frame; the draw takes them as zero (the fixture prints `glowTimeSet=0`).
/// - `playerSlotPulseEffects[slot]` (contexts 0 and 2, 2340-2352: `IndicateBlockedSlot`, decision 52): the `SlotDraw::pulse` input
///   (from the snapshot's pulse section, `item_inputs::inventory_pulse`); a draw with no pulse passes 0 (`pulseActive=0`).
/// - `Options.HighlightNewItems` (context 0 reads it, 2138): a new-and-shiny item outside the override is `SlotDrawError::NewAndShiny`.
/// - the carried item `Main.mouseItem` (`ShouldHighlightSlotForMouseItem` 2360, `GetDimSlotForMouseItem` 2335, decision F, 8d1c): taken
///   as air (the fixture prints `mouseItemAir=1`), so no highlight and no fade.
/// - `Main.DoGlowingMouseItemDraw` (2508) and the coin path (`IsACoin`, 2500): the same named hooks as the hotbar (`check_hooks`).
/// - the loadout shares (`canLoadoutShareAt`) are false for contexts 0, 2 and 6 (ItemSlot.cs 367-371): no loadout icon here.
pub fn draw_inventory_slot(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, d: &SlotDraw, input: &TextInput) -> Result<(), SlotDrawError> {
    assert!(matches!(d.context, 0 | 2 | 6), "slot draw: context {} is not an inventory context (0, 2 or 6)", d.context);
    let color = if d.light == TRANSPARENT { WHITE } else { d.light };
    let it = &d.item;
    let air = it.type_ <= 0 || it.stack <= 0;
    check_hooks(f, d)?;
    let (value_name, color2) = inventory_background(f, d)?;
    let value = assets.get(value_name);
    let s = d.scale;
    batch.draw(value.id, value.size, None, Dst::Pos(d.position), mul(color2, 1.0), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
    // 2343-2350: the blocked-slot pulse, drawn over the background for contexts 0 and 2 (`IndicateBlockedSlot`, decision 52).
    if d.pulse > 0 && (d.context == 0 || d.context == 2) {
        let pulse = assets.get("Images/Inventory_Back21");
        batch.draw(pulse.id, pulse.size, None, Dst::Pos(d.position), pulse_color(d.pulse), 0.0, [0.0, 0.0], [s, s], 0, 0.0)?;
    }

    let vector = [value.size[0] as f32 * s, value.size[1] as f32 * s];
    if !air {
        let center = [d.position[0] + vector[0] / 2.0, d.position[1] + vector[1] / 2.0];
        draw_item_icon(batch, assets, f, d, center, s, WHITE, 1.0)?;
        // 2689-2704: the stack text (num22 is -1 in these contexts).
        if it.stack > 1 {
            let ls = fonts.font(FontId::ItemStack).line_spacing as f32;
            let v4 = [10.0f32, 26.0 + ls];
            let pos = [d.position[0] + v4[0] * s, d.position[1] + v4[1] * s];
            let stack = { it.stack };
            stack_text(batch, fonts, &stack.to_string(), pos, color, [0.0, ls], [s, s], s, input)?;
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
    Ok(())
}

/// The background of an inventory slot (ItemSlot.cs 2127-2226 for contexts 0, 2 and 6; see `draw_inventory_slot`).
fn inventory_background(f: &SlotFrame, d: &SlotDraw) -> Result<(&'static str, [u8; 4]), SlotDrawError> {
    let it = &d.item;
    let air = it.type_ <= 0 || it.stack <= 0;
    let back = f.inventory_back;
    // 2096: favorited with retainFavoriteOnMoveAt (contexts 0, 1, 2, 5, 32): 0 and 2 draw background 10 (no colour change).
    if !air && it.favorited != 0 && (d.context == 0 || d.context == 2) {
        return Ok(("Images/Inventory_Back10", back));
    }
    // 2100: the new-and-shiny highlight: the override picks it; otherwise the client option decides, which is a named gap.
    if !air && it.new_and_shiny != 0 {
        if !f.new_and_shiny_override {
            return Err(SlotDrawError::NewAndShiny);
        }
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
    Ok(("Images/Inventory_Back", back))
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
/// icon, no coin path unless the item is a coin (`check_hooks`), the icon (`DrawItemIcon`, `itemFade` 1, the environment colour White), and
/// the stack text (2689-2704, the same as the inventory contexts). The potion and mana overlays are for context 13 and 34 only.
///
/// Inputs (each a caller value, not stored by the client): `cursor` (`mouseX`, `mouseY`, the cursor position in the UI scale: a live
/// driver input, as `mH` in 8d1b2), `cursor_scale` (`Main.cursorScale`, the client's own value, decision 22), `glow` (the value of
/// `CraftingEffects.GetGlow(item)`) and `flashy` (`Main.FlashyEffectsInterface`). A glow above zero with the flashy effects on draws a
/// second, shader-tinted icon (ItemSlot.cs 2508-2530): not ported, so it is `SlotDrawError::MouseGlow` and nothing is drawn.
/// Returns `Ok(false)` when the carried item is air (vanilla's `else` branch of layer 38 is not in this function).
#[allow(clippy::too_many_arguments)]
pub fn draw_carried_item(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, f: &SlotFrame, item: &InvItem, cursor: [f32; 2], cursor_scale: f32, glow: f32, flashy: bool, input: &TextInput) -> Result<bool, SlotDrawError> {
    let it = &item.item;
    if it.type_ <= 0 || it.stack <= 0 {
        return Ok(false);
    }
    let d = SlotDraw { item: *it, color: item.color, context: 21, slot: 0, position: cursor, light: [0, 0, 0, 0], scale: cursor_scale, count: -1, animated: item.animated, pulse: 0, };
    // The layer sets DoGlowingMouseItemDraw itself; its glow is the separate check below, so the frame's flag is off here.
    let mut f2 = *f;
    f2.do_glowing_mouse_item_draw = false;
    check_hooks(&f2, &d)?;
    if glow > 0.0 && flashy {
        return Err(SlotDrawError::MouseGlow);
    }
    let s = cursor_scale;
    let value = assets.get("Images/Inventory_Back");
    // `vector = value.Size() * inventoryScale` (the icon centre); no background is drawn for context 21.
    let vector = [value.size[0] as f32 * s, value.size[1] as f32 * s];
    let center = [cursor[0] + vector[0] / 2.0, cursor[1] + vector[1] / 2.0];
    draw_item_icon(batch, assets, &f2, &d, center, s, WHITE, 1.0)?;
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
