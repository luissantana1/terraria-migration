//! The NPC chat portrait, the corner item and the nurse's price text (plan 70, 8e3d): `Main.DrawNPCPortrait` (Main.cs 41190-41328),
//! `Main.DrawNPCChatBottomRightItem` (40658-40721), and `Main.GetCoinValueText_Nurse` (40723-40793).
//!
//! The portrait's texture comes from the table in `npc_chat_portrait_table.rs` (decision 107, item 3): the caller gives the NPC
//! type and the condition values (`PortraitCtx`, managed); `NPCPortraits.TryGetValue` and the selector run here, and the frame
//! is the whole texture (`BasicNPCPortrait`). A type with no entry, or a texture not loaded, draws nothing.
//! Caller inputs: the NPC's name and its dummy sizes and close-up offsets (`SetDefaults` on the NPC type, managed), the corner item's
//! frame, alpha, tint and name (`SetDefaults` and `GetItemDrawFrame`, managed), the chat colour and the `Lang.inter` words of the
//! nurse text, and the client setting `DialoguePortraitPreference`. The NPC body draw of the two dummy modes (CloseUp and
//! FullBodyRetro) is a caller callback, drawn at its place in the order (between the background and the name).
//!
//! Client-kept UI state (not in the snapshot): `npcChatPortraitFrameCounter` (`PortraitState::frame_counter`, reset to 0 when the
//! NPC chat opens, Main.cs 41558), which advances only for an eligible draw (vanilla order: the provider and texture checks come
//! before the increment).
//!
//! Out events (never performed here): the corner item's `cursorOverride = 2`, `OpenPlayerChat`, `AddChatText` with the item tag
//! (its sound 12 follows only when it returns true: the caller's), the item's `MouseText`, and the equip-page button's
//! `CloseNPCChatOrSign(quiet)`, `Player.OpenInventory()` and `EquipPageSelected = 1`.

use trs_render::ui::UiBatch;

use crate::chat::{Rgba, WHITE};
use crate::npc_chat_portrait_table::{portrait_texture, PortraitCtx};
use crate::draw::Assets;
use crate::slot::SlotDrawError;
use crate::textdraw::{draw_with_shadow, measure, FontId, TextFonts, TextInput};

/// `TextureAssets.NpcPortraitBackground` (`Images\TownNPCs\Portraits\Portrait_Window`, AssetInitializer.cs 949).
pub const PORTRAIT_WINDOW: &str = "Images/TownNPCs/Portraits/Portrait_Window";
/// `TextureAssets.EquipPage[5]` and `[7]` (`Images\UI\DisplaySlots_N`, AssetInitializer.cs 562).
pub const EQUIP_PAGE_ICON: &str = "Images/UI/DisplaySlots_5";
pub const EQUIP_PAGE_HOVER: &str = "Images/UI/DisplaySlots_7";
/// `Main.OurFavoriteColor` (255, 231, 69).
pub const OUR_FAVORITE: Rgba = [255, 231, 69, 255];
/// The portrait's offset from the chat box's top left (`num2` = 56, and `+ 6` on each axis).
pub const PORTRAIT_SIZE: f32 = 56.0;
/// The name's offset below the portrait's origin (`num2 + 1`).
pub const NAME_OFFSET: f32 = 57.0;
/// The bounce runs for the first 120 frames: 80 frames of the ease (`num8`), then the portrait rests.
pub const BOUNCE_FRAMES: i32 = 80;
pub const CYCLE_FRAMES: i32 = 120;

/// `DialoguePortraitDrawOption` (Utils.cs 184): the client setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortraitOption {
    Detailed,
    CloseUp,
    FullBodyRetro,
    Disabled,
}

/// `npcChatPortrait.GetDrawData(out texture, out drawFrame)`: the texture's asset name and the frame. `None` (the provider or the
/// texture is null) draws nothing and does not advance the counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortraitSource<'a> {
    pub texture: &'a str,
    pub frame: [i32; 4],
}

/// The NPC's values for the portrait (managed, read by the caller).
#[derive(Clone, Debug, PartialEq)]
pub struct PortraitNpc<'a> {
    /// `GivenOrTypeName` (the name under the portrait).
    pub name: &'a [u16],
    /// `nPC.frame.Width` (the town pet's close-up offset).
    pub frame_width: i32,
    /// The dummy's `width` and `height` after `SetDefaults` and `FindFrame` (the close-up and full-body placement).
    pub dummy_width: i32,
    pub dummy_height: i32,
    /// `NPCID.Sets.IsTownPet`.
    pub is_town_pet: bool,
    /// `NPCID.Sets.NPCPortraitsCloseUpOffsets[type]` (zero when absent) and `...FullBodyRetroOffsets[type]`.
    pub close_up_offset: [f32; 2],
    pub full_body_offset: [f32; 2],
}

/// The inputs of one portrait draw.
pub struct PortraitIn<'a> {
    /// `DialoguePortraitPreference` (client setting).
    pub preference: PortraitOption,
    /// `Player.talkNPC`'s type (`nPC.type` of `npcChatPortrait`'s key; `Main.npcChatPortrait` is null when it has no entry).
    pub npc_type: i32,
    /// The table's condition values (shimmer, variant, lycantrope), read by the caller.
    pub portrait_ctx: PortraitCtx,
    pub npc: PortraitNpc<'a>,
    /// `rectangle.TopLeft()` of the chat panel.
    pub top_left: [f32; 2],
    /// The `chatBack` colour of `Draw` (200, 200, 200, 200) for the background.
    pub chat_back: Rgba,
    /// `UIScaleMatrix.M11`: the scale of the close-up scissor.
    pub ui_scale: f32,
}

/// A dummy NPC draw that the caller makes (`DrawNPCDirect` of `portraitDummy`), in the vanilla order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DummyDraw {
    pub preference: PortraitOption,
    /// `portraitDummy.position` (before the caller's own offsets).
    pub position: [f32; 2],
    /// `portraitDummy.scale`: 3 for close-up, 2 for full body.
    pub scale: f32,
    /// The close-up scissor `[x, y, w, h]` (`Utils.CenteredRectangle` of 96 px at the portrait, grown by 50 at the top). `None`
    /// for the full body (no scissor is set there).
    pub scissor: Option<[i32; 4]>,
}

/// The client-kept counter (`npcChatPortraitFrameCounter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PortraitState {
    pub frame_counter: i32,
}

/// The out values of one portrait draw.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PortraitOut {
    /// The background and the name were drawn (false for disabled, no provider, or no texture).
    pub drawn: bool,
    /// The dummy the caller drew (CloseUp or FullBodyRetro), if any.
    pub dummy: Option<DummyDraw>,
}

/// `EaseOutBounce(x)` = `BounceEaseOut(x, 4, 2.0)` (Utils.cs 355-366): `1 - (1 - t)^2 * |sin(t * 4 pi)|`.
pub fn ease_out_bounce(t: f64) -> f64 {
    let bounces = 4.0 * std::f64::consts::PI;
    let num2 = (1.0 - t).powf(2.0);
    let num3 = (t * bounces).sin().abs();
    1.0 - num2 * num3
}

/// `Utils.CenteredRectangle(Vector2, Vector2)`: the `(int)` casts of the float centre minus half the size.
fn centered_rectangle(center: [f32; 2], size: [f32; 2]) -> [i32; 4] {
    [(center[0] - size[0] / 2.0) as i32, (center[1] - size[1] / 2.0) as i32, size[0] as i32, size[1] as i32]
}

/// `npcChatPortrait.GetDrawData` for the NPC type: the table's texture (`portrait_texture`), its whole frame, and `None` when the
/// type has no portrait or the texture is not loaded.
pub fn resolve_portrait<'a>(assets: &Assets, npc_type: i32, ctx: &PortraitCtx) -> Option<PortraitSource<'a>> {
    let name = portrait_texture(npc_type, ctx)?;
    let tex = assets.find(name)?;
    Some(PortraitSource { texture: name, frame: [0, 0, tex.size[0] as i32, tex.size[1] as i32] })
}

/// `Main.DrawNPCPortrait` (Main.cs 41190-41328). The NPC body of the two dummy modes goes through `body` (the caller's NPC draw).
pub fn draw_npc_portrait(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    state: &mut PortraitState,
    input: &PortraitIn,
    body: &mut dyn FnMut(&mut UiBatch, &DummyDraw) -> Result<(), SlotDrawError>,
) -> Result<PortraitOut, SlotDrawError> {
    if input.preference == PortraitOption::Disabled {
        return Ok(PortraitOut::default());
    }
    // `npcChatPortrait` (the table) and its `GetDrawData` texture (null when not loaded: nothing, no counter step).
    let Some(src) = resolve_portrait(assets, input.npc_type, &input.portrait_ctx) else {
        return Ok(PortraitOut::default());
    };
    let num = state.frame_counter;
    state.frame_counter += 1;
    // vector = topLeft + (-56 - 6, 56 + 6).
    let mut v = [input.top_left[0] - PORTRAIT_SIZE - 6.0, input.top_left[1] + PORTRAIT_SIZE + 6.0];
    let bg = assets.get(PORTRAIT_WINDOW);
    let (bw, bh) = (bg.size[0] as f32, bg.size[1] as f32);
    // The bounce (flag: the first cycle only): vector.Y += -56 * 0.25 * (1 - EaseOutBounce(clamp(num3, 0, 80) / 80)).
    let num3 = num % CYCLE_FRAMES;
    let num4 = num / CYCLE_FRAMES;
    if num4 == 0 {
        let t = (num3.clamp(0, BOUNCE_FRAMES) as f64) / BOUNCE_FRAMES as f64;
        let num10 = ease_out_bounce(t) as f32;
        v[1] += (-PORTRAIT_SIZE) * 0.25 * (1.0 - num10);
    }
    batch.draw_at(bg.id, bg.size, None, v, input.chat_back, 0.0, [bw / 2.0, bh / 2.0], [1.0, 1.0], 0, 0.0)?;
    let mut out = PortraitOut { drawn: true, dummy: None };
    match input.preference {
        PortraitOption::Detailed => {
            let tex = assets.get(src.texture);
            let [_, _, fw, fh] = src.frame;
            batch.draw_at(tex.id, tex.size, Some(src.frame), v, WHITE, 0.0, [fw as f32 / 2.0, fh as f32 / 2.0], [1.0, 1.0], 0, 0.0)?;
        }
        PortraitOption::CloseUp => {
            // portraitDummy: scale 3; x = -width / 2, y = 48 + 16; a town pet is at y 48 - 20 and x -36 + (96 - frame.Width) / 2 / 6 * 6.
            let n = &input.npc;
            let mut num13 = 16;
            let mut num14 = (-n.dummy_width) / 2;
            if n.is_town_pet {
                num13 = -20;
                let mut num15 = 96 - n.frame_width;
                num15 /= 2;
                num15 /= 6;
                num15 *= 6;
                num14 = -36 + num15;
            }
            let position = [v[0] + num14 as f32 + n.close_up_offset[0], v[1] + (48 + num13) as f32 + n.close_up_offset[1]];
            let size = 96.0 * input.ui_scale;
            let [x, y, w, h] = centered_rectangle([v[0] * input.ui_scale, v[1] * input.ui_scale], [size, size]);
            let dummy = DummyDraw { preference: PortraitOption::CloseUp, position, scale: 3.0, scissor: Some([x, y - 50, w, h + 50]) };
            body(batch, &dummy)?;
            out.dummy = Some(dummy);
        }
        PortraitOption::FullBodyRetro => {
            // portraitDummy: scale 2; x = -width / 2, y = 48 - height.
            let n = &input.npc;
            let num16 = -n.dummy_height;
            let num17 = (-n.dummy_width) / 2;
            let position = [v[0] + num17 as f32 + n.full_body_offset[0], v[1] + (48 + num16) as f32 + n.full_body_offset[1]];
            let dummy = DummyDraw { preference: PortraitOption::FullBodyRetro, position, scale: 2.0, scissor: None };
            body(batch, &dummy)?;
            out.dummy = Some(dummy);
        }
        PortraitOption::Disabled => {}
    }
    // The name: DrawColorCodedStringWithShadow at vector + (0, 57), origin = measure / 2, scale 1.
    let name_size = measure(fonts, FontId::ItemStack, input.npc.name);
    let origin = [name_size[0] / 2.0, name_size[1] / 2.0];
    match draw_with_shadow(batch, fonts, FontId::ItemStack, input.npc.name, [v[0], v[1] + NAME_OFFSET], WHITE, 0.0, origin, [1.0, 1.0], -1.0, 2.0, &TextInput::default())? {
        Ok(()) => {}
        Err(e) => return Err(SlotDrawError::Chat(format!("{e:?}"))),
    }
    Ok(out)
}

/// The corner item's frame: the caller's `GetItemDrawFrame` (the texture name and the source rectangle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemFrame<'a> {
    pub texture: &'a str,
    pub src: [i32; 4],
}

/// `npcChatCornerItem > 0`: the item, with its `SetDefaults` values read by the caller.
#[derive(Clone, Debug, PartialEq)]
pub struct CornerItem<'a> {
    /// The item type (the `ItemTagHandler.GenerateTag` out event).
    pub item_type: i32,
    pub frame: ItemFrame<'a>,
    /// `item.GetAlpha(Color.White)`.
    pub alpha: Rgba,
    /// `item.GetColor(item.color)` when `item.color` is not the default (the second draw).
    pub tint: Option<Rgba>,
    /// `item.Name` (the mouse text on hover).
    pub name: &'a [u16],
}

/// The inputs of the corner draw.
pub struct CornerIn<'a> {
    /// `npcChatCornerItem`: `> 0` the item, `-1` the equip-page button, anything else nothing.
    pub corner_item: i32,
    /// The item, when `corner_item > 0`.
    pub item: Option<CornerItem<'a>>,
    /// `rectangle.BottomRight()` of the chat panel.
    pub bottom_right: [i32; 2],
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `drawingPlayerChat` (the item click opens the player chat only when it is off).
    pub drawing_player_chat: bool,
}

/// The equip-page button's out events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EquipOut {
    /// `CloseNPCChatOrSign(quiet: true)`.
    pub close_quiet: bool,
    /// `Player.OpenInventory()`.
    pub open_inventory: bool,
    /// `EquipPageSelected = 1`.
    pub equip_page_selected: Option<i32>,
}

/// The out values of the corner draw.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CornerOut {
    /// `cursorOverride = 2` on a hover of the item.
    pub cursor_override: Option<i32>,
    /// `OpenPlayerChat()` on the item click (when the player chat is not open).
    pub open_player_chat: bool,
    /// `AddChatText(ItemTagHandler.GenerateTag(item))`: the item type. The sound 12 follows only when the caller's add returns true.
    pub add_chat_item: Option<i32>,
    /// `instance.MouseText(item.Name, -11, 0)` on a hover: the caller draws the name.
    pub mouse_text: Option<Vec<u16>>,
    pub equip: EquipOut,
}

/// The scale of a corner icon: 32 px at most (`32 / height` or `32 / width` of the larger side).
fn fit_32(w: i32, h: i32) -> f32 {
    if w > 32 || h > 32 {
        if w <= h {
            32.0 / h as f32
        } else {
            32.0 / w as f32
        }
    } else {
        1.0
    }
}

/// `(int)bottomRight.X - (int)(w * num)` style hit rectangle: `[x - (int)(w * s), y - (int)(h * s), (int)(w * s), (int)(h * s)]`.
fn corner_hit(bottom_right: [i32; 2], w: i32, h: i32, s: f32) -> [i32; 4] {
    let (dw, dh) = ((w as f32 * s) as i32, (h as f32 * s) as i32);
    [bottom_right[0] - dw, bottom_right[1] - dh, dw, dh]
}

fn inside(r: [i32; 4], p: [i32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

/// `Main.DrawNPCChatBottomRightItem` (Main.cs 40658-40721).
pub fn draw_corner(batch: &mut UiBatch, assets: &Assets, input: &CornerIn) -> Result<CornerOut, SlotDrawError> {
    let mut out = CornerOut::default();
    if input.corner_item > 0 {
        let Some(item) = &input.item else {
            return Ok(out);
        };
        // bottomRight -= 8.
        let br = [input.bottom_right[0] - 8, input.bottom_right[1] - 8];
        let [_, _, w, h] = [0, 0, item.frame.src[2], item.frame.src[3]];
        let num = fit_32(w, h);
        let tex = assets.get(item.frame.texture);
        batch.draw_at(tex.id, tex.size, Some(item.frame.src), [br[0] as f32, br[1] as f32], item.alpha, 0.0, [w as f32, h as f32], [num, num], 0, 0.0)?;
        if let Some(tint) = item.tint {
            batch.draw_at(tex.id, tex.size, Some(item.frame.src), [br[0] as f32, br[1] as f32], tint, 0.0, [w as f32, h as f32], [num, num], 0, 0.0)?;
        }
        let hit = corner_hit(br, w, h, num);
        if !inside(hit, input.mouse) {
            return Ok(out);
        }
        out.cursor_override = Some(2);
        if input.mouse_left_release && input.mouse_left {
            if !input.drawing_player_chat {
                out.open_player_chat = true;
            }
            out.add_chat_item = Some(item.item_type);
        }
        out.mouse_text = Some(item.name.to_vec());
    } else if input.corner_item == -1 {
        // bottomRight -= 12; EquipPage[5] at the corner, EquipPage[7] (OurFavoriteColor) behind it on a hover.
        let br = [input.bottom_right[0] - 12, input.bottom_right[1] - 12];
        let icon = assets.get(EQUIP_PAGE_ICON);
        let (w, h) = (icon.size[0] as i32, icon.size[1] as i32);
        let num2 = fit_32(w, h);
        let hit = corner_hit(br, w, h, num2);
        let pos = [br[0] as f32, br[1] as f32];
        if inside(hit, input.mouse) {
            let hover = assets.get(EQUIP_PAGE_HOVER);
            // The origin is the icon's own frame size + 2 (vanilla uses rectangle2, the EquipPage[5] frame).
            batch.draw_at(hover.id, hover.size, None, pos, OUR_FAVORITE, 0.0, [w as f32 + 2.0, h as f32 + 2.0], [num2, num2], 0, 0.0)?;
            if input.mouse_left_release && input.mouse_left {
                out.equip = EquipOut { close_quiet: true, open_inventory: true, equip_page_selected: Some(1) };
            }
        }
        batch.draw_at(icon.id, icon.size, None, pos, WHITE, 0.0, [w as f32, h as f32], [num2, num2], 0, 0.0)?;
    }
    Ok(out)
}

/// The `Lang.inter[15]` to `[18]` words of the nurse text (platinum, gold, silver, copper, in the English file), read by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NurseWords<'a> {
    pub inter15: &'a str,
    pub inter16: &'a str,
    pub inter17: &'a str,
    pub inter18: &'a str,
}

/// `GetCoinValueText_Nurse` (Main.cs 40723-40793): the price text, the clamped heal cost, and the colour (by the largest coin).
#[derive(Clone, Debug, PartialEq)]
pub struct NurseText {
    pub text: String,
    /// The heal cost after the clamp to `>= 0` (vanilla writes it back to `healCost`).
    pub heal_cost: i32,
    /// The chat colour, when the price has a coin (the default colour is kept otherwise).
    pub chat_color: Option<Rgba>,
}

/// `GetCoinValueText_Nurse(ref chatColor, ref healCost)`: the split into millions, ten-thousands, hundreds and copper, with the
/// coin words and the colour by the largest coin (`mouseTextColor / 255` scaled).
pub fn nurse_coin_text(heal_cost: i32, words: &NurseWords, mouse_text_color: u8) -> NurseText {
    let mut num5 = heal_cost.max(0);
    let (mut num, mut num2, mut num3, mut num4) = (0, 0, 0, 0);
    if num5 >= 1_000_000 {
        num = num5 / 1_000_000;
        num5 -= num * 1_000_000;
    }
    if num5 >= 10_000 {
        num2 = num5 / 10_000;
        num5 -= num2 * 10_000;
    }
    if num5 >= 100 {
        num3 = num5 / 100;
        num5 -= num3 * 100;
    }
    if num5 >= 1 {
        num4 = num5;
    }
    let mut text = String::new();
    for (count, word) in [(num, words.inter15), (num2, words.inter16), (num3, words.inter17), (num4, words.inter18)] {
        if count > 0 {
            text.push_str(&format!("{count} {word} "));
        }
    }
    let n6 = mouse_text_color as f32 / 255.0;
    let c = |r: f32, g: f32, b: f32| -> Rgba { [(r * n6) as u8, (g * n6) as u8, (b * n6) as u8, mouse_text_color] };
    let chat_color = if num > 0 {
        Some(c(220.0, 220.0, 198.0))
    } else if num2 > 0 {
        Some(c(224.0, 201.0, 92.0))
    } else if num3 > 0 {
        Some(c(181.0, 192.0, 193.0))
    } else if num4 > 0 {
        Some(c(246.0, 138.0, 96.0))
    } else {
        None
    };
    NurseText { text, heal_cost: heal_cost.max(0), chat_color }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_text::test_support::{assets as base_assets, fonts};
    use trs_render::{Blend, SpriteSampler};

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn assets() -> Assets {
        let mut a = base_assets();
        a.add(PORTRAIT_WINDOW, 200, 120);
        a.add("Images/TownNPCs/Portraits/Portrait_Guide", 40, 40);
        a.add("Images/Item_Test", 40, 40);
        a.add(EQUIP_PAGE_ICON, 30, 30);
        a.add(EQUIP_PAGE_HOVER, 32, 32);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn npc<'a>(name: &'a [u16]) -> PortraitNpc<'a> {
        PortraitNpc { name, frame_width: 96, dummy_width: 20, dummy_height: 40, is_town_pet: false, close_up_offset: [0.0, 0.0], full_body_offset: [0.0, 0.0] }
    }

    fn pin<'a>(name: &'a [u16], pref: PortraitOption) -> PortraitIn<'a> {
        PortraitIn {
            preference: pref,
            npc_type: 22,
            portrait_ctx: PortraitCtx::default(),
            npc: npc(name),
            top_left: [262.0, 100.0],
            chat_back: [200, 200, 200, 200],
            ui_scale: 1.0,
        }
    }

    fn no_body(_: &mut UiBatch, _: &DummyDraw) -> Result<(), SlotDrawError> {
        Ok(())
    }

    #[test]
    fn disabled_or_no_portrait_draws_nothing_and_keeps_the_counter() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let name = u("Guide");
        let mut st = PortraitState { frame_counter: 5 };
        let mut b = begun();
        let off = draw_npc_portrait(&mut b, &a, &f, &mut st, &pin(&name, PortraitOption::Disabled), &mut no_body).unwrap();
        assert!(!off.drawn);
        // A blue slime (type 1) has no table entry: no provider, nothing drawn.
        let mut none = pin(&name, PortraitOption::Detailed);
        none.npc_type = 1;
        let out = draw_npc_portrait(&mut b, &a, &f, &mut st, &none, &mut no_body).unwrap();
        assert!(!out.drawn);
        // A table entry whose texture is not loaded is null in vanilla: nothing drawn either.
        let mut unloaded = pin(&name, PortraitOption::Detailed);
        unloaded.npc_type = 638;
        unloaded.portrait_ctx.variant = Some(2);
        let mut bare = base_assets();
        bare.add(PORTRAIT_WINDOW, 200, 120);
        let out2 = draw_npc_portrait(&mut b, &bare, &f, &mut st, &unloaded, &mut no_body).unwrap();
        assert!(!out2.drawn);
        assert_eq!(st.frame_counter, 5, "no draw advances the counter");
        assert!(b.sprites().is_empty() && b.calls().is_empty());
    }

    #[test]
    fn the_portrait_texture_comes_from_the_table_and_is_the_whole_image() {
        let a = assets();
        let mut a2 = a.clone();
        a2.add("Images/TownNPCs/Portraits/Portrait_Dog_Beagle", 32, 48);
        let src = resolve_portrait(&a2, 638, &PortraitCtx { shimmer: false, variant: Some(2), lycantrope: false }).unwrap();
        assert_eq!(src, PortraitSource { texture: "Images/TownNPCs/Portraits/Portrait_Dog_Beagle", frame: [0, 0, 32, 48] });
        assert!(resolve_portrait(&a2, 1, &PortraitCtx::default()).is_none(), "no entry");
    }

    #[test]
    fn the_detailed_portrait_draws_the_background_the_face_and_the_name() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let name = u("Guide");
        let mut st = PortraitState::default();
        let mut b = begun();
        let out = draw_npc_portrait(&mut b, &a, &f, &mut st, &pin(&name, PortraitOption::Detailed), &mut no_body).unwrap();
        assert!(out.drawn && out.dummy.is_none());
        assert_eq!(st.frame_counter, 1);
        // The background at topLeft + (-62, 62) at frame 0 (the bounce is at rest): (200, 162).
        let s = b.sprites();
        assert_eq!([s[0].dst[0], s[0].dst[1]], [200.0, 162.0]);
        // The face draws at the same place.
        assert_eq!([s[1].dst[0], s[1].dst[1]], [200.0, 162.0]);
    }

    #[test]
    fn the_bounce_lifts_the_portrait_in_the_first_cycle_only() {
        // At frame 0 and 80 the ease is 1 (rest); at frame 10 (t = 0.125) it is 1 - 0.765625 * 1, so the lift is 56 * 0.25 * 0.765625.
        assert!((ease_out_bounce(0.0) - 1.0).abs() < 1e-12);
        assert!((ease_out_bounce(1.0) - 1.0).abs() < 1e-12);
        assert!((ease_out_bounce(0.125) - 0.234375).abs() < 1e-9);
        let a = assets();
        let f = fonts(&mut a.clone());
        let name = u("Guide");
        let y_at = |frame: i32| {
            let mut st = PortraitState { frame_counter: frame };
            let mut b = begun();
            draw_npc_portrait(&mut b, &a, &f, &mut st, &pin(&name, PortraitOption::Detailed), &mut no_body).unwrap();
            b.sprites()[0].dst[1]
        };
        let rest = y_at(0);
        let lifted = y_at(10);
        assert!((rest - lifted - 56.0 * 0.25 * 0.765625).abs() < 1e-3, "lift {} -> {}", rest, lifted);
        assert_eq!(y_at(80), rest, "the portrait rests after the ease");
        assert_eq!(y_at(120), rest, "the next cycle starts at rest with no bounce");
    }

    #[test]
    fn the_close_up_and_full_body_place_the_dummy_and_call_the_body_once() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let name = u("Guide");
        let mut calls = Vec::new();
        let mut body = |_: &mut UiBatch, d: &DummyDraw| -> Result<(), SlotDrawError> {
            calls.push(*d);
            Ok(())
        };
        let mut st = PortraitState { frame_counter: 0 };
        let mut b = begun();
        // Close-up: scale 3; x = 262 - 62 + (-20 / 2 = -10), y = 162 + 48 + 16 (frame 0 at rest).
        let out = draw_npc_portrait(&mut b, &a, &f, &mut st, &pin(&name, PortraitOption::CloseUp), &mut body).unwrap();
        let d = out.dummy.unwrap();
        assert_eq!(d.scale, 3.0);
        assert_eq!(d.position, [200.0 - 10.0, 162.0 + 64.0]);
        // The scissor: centred 96 px on the portrait's (scaled) top left, grown 50 px at the top.
        assert_eq!(d.scissor, Some([(200.0 - 48.0) as i32, (162.0 - 48.0) as i32 - 50, 96, 96 + 50]));
        // Full body: scale 2; y = 162 + 48 - 40 (height), x = 200 - 10.
        let mut st2 = PortraitState::default();
        let full = draw_npc_portrait(&mut b, &a, &f, &mut st2, &pin(&name, PortraitOption::FullBodyRetro), &mut body).unwrap();
        let fd = full.dummy.unwrap();
        assert_eq!(fd.scale, 2.0);
        assert_eq!(fd.position, [190.0, 162.0 + 48.0 - 40.0]);
        assert_eq!(fd.scissor, None);
        assert_eq!(calls.len(), 2, "the body is drawn once per dummy mode");
    }

    #[test]
    fn a_town_pet_close_up_uses_its_own_offsets() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let name = u("Pet");
        let mut p = pin(&name, PortraitOption::CloseUp);
        p.npc.is_town_pet = true;
        p.npc.frame_width = 40;
        let mut st = PortraitState::default();
        let out = draw_npc_portrait(&mut begun(), &a, &f, &mut st, &p, &mut no_body).unwrap();
        let d = out.dummy.unwrap();
        // num15 = (96 - 40) / 2 / 6 * 6 = 24; num14 = -36 + 24 = -12; num13 = -20.
        assert_eq!(d.position, [200.0 - 12.0, 162.0 + 28.0]);
    }

    #[test]
    fn the_corner_item_draws_and_its_hover_and_click_are_out_events() {
        let a = assets();
        let name = u("Sword");
        let item = CornerItem { item_type: 4, frame: ItemFrame { texture: "Images/Item_Test", src: [0, 0, 40, 40] }, alpha: WHITE, tint: None, name: &name };
        // The bottom-right is (400, 300); minus 8 it is (392, 292). A 40 px item is scaled to 32 px (0.8), so its hit box is [360, 260, 32, 32].
        let mut input = CornerIn { corner_item: 4, item: Some(item.clone()), bottom_right: [400, 300], mouse: [0, 0], mouse_left: false, mouse_left_release: false, drawing_player_chat: false };
        let mut b = begun();
        let out = draw_corner(&mut b, &a, &input).unwrap();
        assert_eq!(b.sprites().len(), 1, "the item alone (no tint)");
        assert_eq!(out, CornerOut::default(), "no hover, no out event");
        // A hover on the item: cursor 2 and the mouse text, and a click adds the item tag and opens the player chat.
        input.mouse = [370, 270];
        let out = draw_corner(&mut begun(), &a, &input).unwrap();
        assert_eq!(out.cursor_override, Some(2));
        assert_eq!(out.mouse_text, Some(name.clone()));
        input.mouse_left = true;
        input.mouse_left_release = true;
        let out = draw_corner(&mut begun(), &a, &input).unwrap();
        assert!(out.open_player_chat);
        assert_eq!(out.add_chat_item, Some(4));
        // With the player chat already open, only the tag is added.
        input.drawing_player_chat = true;
        let out = draw_corner(&mut begun(), &a, &input).unwrap();
        assert!(!out.open_player_chat && out.add_chat_item == Some(4));
    }

    #[test]
    fn the_tint_is_a_second_draw_and_nothing_is_drawn_for_zero_or_other_values() {
        let a = assets();
        let name = u("Sword");
        let item = CornerItem { item_type: 4, frame: ItemFrame { texture: "Images/Item_Test", src: [0, 0, 40, 40] }, alpha: WHITE, tint: Some([255, 0, 0, 255]), name: &name };
        let input = CornerIn { corner_item: 4, item: Some(item), bottom_right: [400, 300], mouse: [0, 0], mouse_left: false, mouse_left_release: false, drawing_player_chat: false };
        let mut b = begun();
        draw_corner(&mut b, &a, &input).unwrap();
        assert_eq!(b.sprites().len(), 2);
        let zero = CornerIn { corner_item: 0, item: None, ..input };
        let mut b2 = begun();
        assert_eq!(draw_corner(&mut b2, &a, &zero).unwrap(), CornerOut::default());
        assert!(b2.sprites().is_empty());
    }

    #[test]
    fn the_equip_page_button_draws_its_icon_and_on_click_opens_the_inventory() {
        let a = assets();
        // The bottom-right (400, 300) minus 12 is (388, 288); the 30 px icon at scale 1 spans [358, 388) x [258, 288).
        let mut input = CornerIn { corner_item: -1, item: None, bottom_right: [400, 300], mouse: [0, 0], mouse_left: false, mouse_left_release: false, drawing_player_chat: false };
        let mut b = begun();
        let off = draw_corner(&mut b, &a, &input).unwrap();
        assert_eq!(b.sprites().len(), 1, "the icon alone off a hover");
        assert_eq!(off, CornerOut::default());
        input.mouse = [360, 260];
        let mut b = begun();
        let hover = draw_corner(&mut b, &a, &input).unwrap();
        assert_eq!(b.sprites().len(), 2, "the hover glow, then the icon");
        assert_eq!(hover.equip, EquipOut::default());
        input.mouse_left = true;
        input.mouse_left_release = true;
        let click = draw_corner(&mut begun(), &a, &input).unwrap();
        assert_eq!(click.equip, EquipOut { close_quiet: true, open_inventory: true, equip_page_selected: Some(1) });
        // corner_item below -1 or 0 does nothing (the else branch returns).
        let other = CornerIn { corner_item: 0, ..input };
        let mut b = begun();
        draw_corner(&mut b, &a, &other).unwrap();
        assert!(b.sprites().is_empty());
    }

    #[test]
    fn the_nurse_text_splits_the_price_and_takes_the_colour_of_the_largest_coin() {
        let w = NurseWords { inter15: "Platinum", inter16: "Gold", inter17: "Silver", inter18: "Copper" };
        let big = nurse_coin_text(1_234_567, &w, 255);
        assert_eq!(big.text, "1 Platinum 23 Gold 45 Silver 67 Copper ");
        assert_eq!(big.heal_cost, 1_234_567);
        assert_eq!(big.chat_color, Some([220, 220, 198, 255]));
        let silver = nurse_coin_text(500, &w, 255);
        assert_eq!(silver.text, "5 Silver ");
        assert_eq!(silver.chat_color, Some([181, 192, 193, 255]));
        let copper = nurse_coin_text(7, &w, 255);
        assert_eq!(copper.text, "7 Copper ");
        assert_eq!(copper.chat_color, Some([246, 138, 96, 255]));
        // A value below 1 is clamped to 0: no text and no colour change.
        let none = nurse_coin_text(-5, &w, 255);
        assert_eq!((none.text.as_str(), none.heal_cost, none.chat_color), ("", 0, None));
        // The colour scales with mouseTextColor / 255.
        let dim = nurse_coin_text(10_000, &w, 128);
        assert_eq!(dim.chat_color, Some([(224.0 * 128.0 / 255.0) as u8, (201.0 * 128.0 / 255.0) as u8, (92.0 * 128.0 / 255.0) as u8, 128]));
    }

    #[test]
    fn the_nurse_cost_feeds_the_choice_as_its_coin_value_and_colour() {
        let w = NurseWords { inter15: "P", inter16: "G", inter17: "S", inter18: "C" };
        let n = nurse_coin_text(250, &w, 255);
        let choice = crate::npc_chat_buttons::Choice {
            kind: 2,
            label: u("Heal"),
            show_exclamation: false,
            coin_value: n.heal_cost as i64,
            chat_color: n.chat_color,
        };
        assert_eq!(choice.coin_value, 250);
        assert_eq!(choice.chat_color, Some([181, 192, 193, 255]));
    }
}
