//! The dresser window (plan 70, 8e3j part A): `Main.DrawClothesWindow` (pristine Main.cs 45126-45327: the gate and the range,
//! the frame and the mouse interface, the preview rectangle, the selector's colour, the Change and Cancel buttons and the click
//! rule), `OpenClothesWindow` (45064-45092), `CancelClothesWindow` (45093-45117) and `SaveClothesWindow` (45118-45124).
//!
//! Part B (the swatches, the HSL picker, the six cells, the preview body and the voice bar) is `dresser_window_b.rs` (8e3k).
//! The layer driver (8e3l) composes both: the gate and the head first, then the body; a `None` from the head stops the frame.
//!
//! Client-kept UI state (`DresserState`): `sel_clothes` (`selClothes`), `old_clothes_color` (`oldClothesColor`), the saved
//! `old_clothes_style`, `old_voice_style`, `old_voice_pitch`, `sel_color` (`selColor`), the picker bars `h_bar`, `s_bar`,
//! `l_bar` (`hBar`, `sBar`, `lBar`), `grab_color_slider`, the hover-sound flags `npc_chat_focus1` and `npc_chat_focus2`, and the
//! preview record `dummy` (`dresserInterfaceDummy`, see `DresserDummy`). None is a snapshot field (decision 8, decision 10).
//!
//! Caller inputs (read per frame): the gate flags (`DresserGate`; vanilla cancels when `talkNPC != -1`, the opposite of the
//! hair window's `talkNPC == -1`), `in_range`
//! (`LocalPlayer.IsInInteractionRangeToMultiTileHitbox` of the dresser's top-left), `dresser_active` (`tile[x, y].active()`),
//! `window_open` (`clothesWindow`), the mouse, `ignore_mouse_interface` (`PlayerInput.IgnoreMouseInterface`), the screen size,
//! the player's appearance (`DresserAppearance`), `mouseTextColor`, the labels `GameUI.Change` and `GameUI.Cancel`, and
//! `blockMouse`.
//!
//! Out events: every write of the window (the player's colours and variants, `clothesWindow`, the sounds, the item colour
//! refresh, the net message 4, the other windows' quiet close), and the flags `mouseInterface` and `releaseUseItem`, and
//! `mouseLeftRelease`. Nothing is performed here.

use trs_render::ui::UiError;
use trs_render::ui::UiBatch;

use crate::picker_state::PickerState;
use crate::chat::{Rgba, BLACK};
use crate::draw::Assets;
use crate::hair_window::{contains, strict_hit, HairError, HairMouse};
use crate::hair_window_buy::{price_color, OUTLINE, SCALE_HOVER, SCALE_IDLE};
use crate::item_tooltip::draw_inv_bg;
use crate::npc_chat_buttons::BROWN;
use crate::textdraw::{draw_string, measure, FontId, TextFonts};

/// `Utils.DrawInvBG` with the default colour: `new Color(63, 65, 151, 255) * 0.785f` (Utils.cs 2720-2723). The multiply
/// truncates each channel (the same rule as the FNA finding of plan 70, decision 98): 49, 51, 118, 200.
pub const INV_BG_DEFAULT: Rgba = [49, 51, 118, 200];
/// The preview and voice boxes: `new Color(46, 106, 98) * 0.6f`, and `* 2f * 0.6f` when hovered (truncated, see above).
pub const BOX_IDLE: Rgba = [27, 63, 58, 153];
pub const BOX_HOVER: Rgba = [55, 127, 117, 153];
/// The frame of the window: `num` (the width) and `num2` (the height) after the `num3` steps of Main.cs 45138-45143.
pub const WINDOW_W: i32 = 462;
pub const WINDOW_H: i32 = 163;
/// `GameUI.Change` and `GameUI.Cancel`: the Cancel sits 130 px right of the Change (`num13 += 130`).
pub const CANCEL_OFFSET: i32 = 130;
/// The Change button's row: `num14 = num4 + 94 + 30`.
pub const BUTTON_Y_OFFSET: i32 = 124;
/// `SoundEngine.PlaySound` numbers of the window: 10 (open), 11 (cancel), 12 (hover, pick, cycle), 7 (save).
pub const SOUND_OPEN: u16 = 10;
pub const SOUND_CANCEL: u16 = 11;
pub const SOUND_SELECT: u16 = 12;
pub const SOUND_SAVE: u16 = 7;

/// The six colours the window edits, in `oldClothesColor`'s order: shirt, under shirt, pants, shoe, eye, skin.
pub type ClothesColors = [Rgba; 6];

/// The player's appearance (read per frame from the snapshot and the player record). Every field is a caller input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DresserAppearance {
    pub shirt: Rgba,
    pub under_shirt: Rgba,
    pub pants: Rgba,
    pub shoe: Rgba,
    pub eye: Rgba,
    pub skin: Rgba,
    /// `skinVariant`, `voiceVariant`, `voicePitchOffset`.
    pub skin_variant: i32,
    pub voice_variant: i32,
    pub voice_pitch: f32,
    /// `Male` (the preview's body follows it).
    pub male: bool,
    /// `hair` and `hairColor` (the preview's hair).
    pub hair: i32,
    pub hair_color: Rgba,
}

impl DresserAppearance {
    /// `oldClothesColor`'s six values, in order.
    pub fn colors(&self) -> ClothesColors {
        [self.shirt, self.under_shirt, self.pants, self.shoe, self.eye, self.skin]
    }
}

/// `dresserInterfaceDummy`: the preview player of the window. CLIENT-KEPT UI record (not a snapshot field, not a sim
/// object): a copy of the local appearance with the window's edits, drawn through the player body draw by part B. Its
/// `width` and `height` are the player hitbox (20 x 42, the `Player` default).
#[derive(Clone, Debug, PartialEq)]
pub struct DresserDummy {
    pub width: i32,
    pub height: i32,
    pub skin_variant: i32,
    pub voice_variant: i32,
    pub voice_pitch: f32,
    pub male: bool,
    pub hair: i32,
    pub hair_color: Rgba,
    pub eye_color: Rgba,
    pub skin_color: Rgba,
    pub shirt_color: Rgba,
    pub under_shirt_color: Rgba,
    pub shoe_color: Rgba,
    pub pants_color: Rgba,
}

impl Default for DresserDummy {
    fn default() -> Self {
        DresserDummy {
            width: 20,
            height: 42,
            skin_variant: 0,
            voice_variant: 0,
            voice_pitch: 0.0,
            male: true,
            hair: 0,
            hair_color: BLACK,
            eye_color: BLACK,
            skin_color: BLACK,
            shirt_color: BLACK,
            under_shirt_color: BLACK,
            shoe_color: BLACK,
            pants_color: BLACK,
        }
    }
}

/// The client-kept state of the window (see the module comment). The picker bars and `grab_color_slider` are the same
/// globals as the hair window's (`hBar`, `sBar`, `lBar`, `grabColorSlider`): vanilla shares them; the port keeps a separate
/// copy here (plan 70, 8e3j decision list).
#[derive(Clone, Debug, PartialEq)]
pub struct DresserState {
    /// `selClothes`: 0 shirt, 1 under shirt, 2 pants, 3 shoe, 4 eye, 5 skin.
    pub sel_clothes: i32,
    /// `oldClothesColor`, `oldClothesStyle` (skin variant), `oldVoiceStyle`, `oldVoicePitch`: saved when the window opens.
    pub old_clothes_color: ClothesColors,
    pub old_clothes_style: i32,
    pub old_voice_style: i32,
    pub old_voice_pitch: f32,
    /// `selColor`: the colour the picker edits (the selected cloth's colour).
    pub sel_color: Rgba,
    /// `hBar`, `sBar`, `lBar`: -1 until the first draw after the open.
    pub h_bar: f32,
    pub s_bar: f32,
    pub l_bar: f32,
    /// `grabColorSlider`: 0 none, 1 hue, 2 saturation, 3 luminosity, 4 voice pitch.
    pub grab_color_slider: i32,
    /// `npcChatFocus1` (the Change button) and `npcChatFocus2` (the Cancel button): the hover state of the last frame.
    pub npc_chat_focus1: bool,
    pub npc_chat_focus2: bool,
    /// The preview record (`dresserInterfaceDummy`).
    pub dummy: DresserDummy,
}

impl Default for DresserState {
    fn default() -> Self {
        DresserState {
            sel_clothes: 0,
            old_clothes_color: [BLACK; 6],
            old_clothes_style: 0,
            old_voice_style: 0,
            old_voice_pitch: 0.0,
            sel_color: BLACK,
            h_bar: -1.0,
            s_bar: -1.0,
            l_bar: -1.0,
            grab_color_slider: 0,
            npc_chat_focus1: false,
            npc_chat_focus2: false,
            dummy: DresserDummy::default(),
        }
    }
}

/// The explicit commit of a frame (the selector of kind 18 `DRESSER_APPEARANCE`): `Save` is `SaveClothesWindow` (Main.cs 45118),
/// `Cancel` is `CancelClothesWindow` on an open window (Main.cs 45093), `Sample` is the preview's hurt sound of the voice box
/// click and the pitch drag (the sound itself is [`DresserEvent::PlayVoiceSample`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DresserCommit {
    Save,
    Cancel,
    Sample,
}

/// One event of the window: every write and sound, in vanilla's order. Nothing is performed here.
#[derive(Clone, Debug, PartialEq)]
pub enum DresserEvent {
    /// The explicit commit of this frame (the first one gives the kind 18 selector). Pushed by the save, the cancel and the
    /// voice sample; the markers (`NetAppearanceSync`, `CloseWindow`, `SetColors`) are not read as a commit any more.
    Commit(DresserCommit),
    /// `SoundEngine.PlaySound(n)`.
    Sound(u16),
    /// `clothesWindow = true` / `false`.
    OpenWindow,
    CloseWindow,
    /// `IngameUIWindows.CloseAll(quiet: true)` at the open.
    CloseOtherWindowsQuiet,
    /// The player's six colours, in `ClothesColors` order (shirt, under shirt, pants, shoe, eye, skin).
    SetColors(ClothesColors),
    /// One colour of the player (part B's picker and swatches): the index is `selClothes`'s order.
    SetClothesColor { index: u8, color: Rgba },
    /// `player.skinVariant` and `player.voiceVariant`.
    SetSkinVariant(i32),
    SetVoiceVariant(i32),
    /// `ContentSamples.FixItemsUsingPlayerColours()`.
    FixItemColours,
    /// `NetMessage.SendData(4, -1, -1, null, myPlayer)`: the appearance sync (managed net, not ported).
    NetAppearanceSync,
    /// `blockMouse = value` (part B: the drag ends with the mouse up).
    SetBlockMouse(bool),
    /// `CycleClothingStyle(player)`: the managed skin variant cycle of the preview click (the caller does the cycle).
    CycleClothingStyle,
    /// `CycleVoiceStyle(player, step)`: the managed voice variant cycle of the voice box click.
    CycleVoiceStyle { step: i32 },
    /// `LocalPlayer.voicePitchOffset = value` (the voice pitch bar's drag).
    SetVoicePitch(f32),
    /// The preview's hurt sound with the PLAYER's voice variant and pitch as they are when this event applies (after the
    /// earlier events of the frame). The preview record is restored by the port (client-kept).
    PlayVoiceSample,
}

/// The out of one part: the events, and the flags vanilla writes to the player and the mouse.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DresserOut {
    pub events: Vec<DresserEvent>,
    /// `player.mouseInterface = true`.
    pub mouse_interface: bool,
    /// `player.releaseUseItem = false` (a hover of the buttons).
    pub release_use_item_cleared: bool,
    /// `mouseLeftRelease = false` (a click of the swatches, the cells, the voice box).
    pub mouse_left_release_cleared: bool,
}

/// The gate of `DrawClothesWindow` (Main.cs 45128): the window draws only when none of these holds. Each field is the
/// vanilla condition as it reads (`talk_npc_set` is `talkNPC != -1`, so a talk cancels the dresser window).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct DresserGate {
    /// `npcChatText != ""`.
    pub npc_chat_text_set: bool,
    /// `playerInventory`.
    pub player_inventory: bool,
    /// `player.chest != -1`.
    pub chest_open: bool,
    /// `npcShop != 0`.
    pub npc_shop_open: bool,
    /// `player.talkNPC != -1`.
    pub talk_npc_set: bool,
    /// `InGuideCraftMenu`.
    pub in_guide_craft_menu: bool,
}

/// True when the dresser window may draw: the negation of vanilla's cancel condition (Main.cs 45128).
pub fn dresser_gate_open(g: &DresserGate) -> bool {
    !g.npc_chat_text_set && !g.player_inventory && !g.chest_open && !g.npc_shop_open && !g.talk_npc_set && !g.in_guide_craft_menu
}

/// The inputs of the head (part A) and the body (part B).
#[derive(Clone, Copy, Debug)]
pub struct DresserIn<'a> {
    pub mouse: HairMouse,
    /// The gate's flags (Main.cs 45128).
    pub gate: DresserGate,
    /// `LocalPlayer.IsInInteractionRangeToMultiTileHitbox(interactedDresserTopLeftX, interactedDresserTopLeftY)`.
    pub in_range: bool,
    /// `tile[interactedDresserTopLeftX, interactedDresserTopLeftY].active()`.
    pub dresser_active: bool,
    /// `clothesWindow` (the window is open at the frame start).
    pub window_open: bool,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    pub screen_w: i32,
    pub screen_h: i32,
    pub player: DresserAppearance,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: u8,
    /// `GameUI.Change` and `GameUI.Cancel`.
    pub change: &'a str,
    pub cancel: &'a str,
    /// `blockMouse` (the picker and the swatches ignore the press while it is set).
    pub block_mouse: bool,
}

/// The window's frame: the positions part A computes, read by part B. `picker` is `(num7, num6)`, `swatch` is `(num8, num9)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DresserLayout {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub picker: [i32; 2],
    pub swatch: [i32; 2],
}

/// `num5 = screenWidth / 2 - 231`, `num4 = screenHeight / 2 + 60`, `num7 = num5 + 22`, `num6 = num4 + 16`, `num8 = num5 + 282`,
/// `num9 = num4 + 18` (Main.cs 45138-45175).
pub fn dresser_layout(screen_w: i32, screen_h: i32) -> DresserLayout {
    let x = screen_w / 2 - WINDOW_W / 2;
    let y = screen_h / 2 + 60;
    DresserLayout { x, y, w: WINDOW_W, h: WINDOW_H, picker: [x + 22, y + 16], swatch: [x + WINDOW_W - 180, y + 18] }
}

/// What part A computes for part B (`null` from the head means the window closed this frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DresserFrame {
    pub layout: DresserLayout,
    /// The preview rectangle (`rectangle`, after the `Height -= 50`), `[x, y, w, h]`.
    pub preview_rect: [i32; 4],
    /// The preview's anchor (`vector` after `Y -= 22`): the body's `Bottom` is `screenPosition + anchor`.
    pub preview_anchor: [f32; 2],
    /// `flag`: the mouse is over the preview.
    pub preview_hover: bool,
}

/// The selected cloth's colour (Main.cs 45151-45175). `None` for an index outside 0..5: vanilla keeps `selColor` then.
pub fn selected_color(p: &DresserAppearance, sel: i32) -> Option<Rgba> {
    match sel {
        0 => Some(p.shirt),
        1 => Some(p.under_shirt),
        2 => Some(p.pants),
        3 => Some(p.shoe),
        4 => Some(p.eye),
        5 => Some(p.skin),
        _ => None,
    }
}

/// `oldClothesColor` differs from the player, or a variant or the pitch differs (Main.cs 45234-45238 area: `flag2`).
pub fn clothes_changed(state: &DresserState, p: &DresserAppearance) -> bool {
    state.old_clothes_color != p.colors()
        || state.old_voice_style != p.voice_variant
        || state.old_clothes_style != p.skin_variant
        || state.old_voice_pitch != p.voice_pitch
}

/// `OpenClothesWindow` (Main.cs 45064-45092): when the window is open it cancels (non-quiet). Otherwise: the bars reset,
/// the other windows close quietly, the window opens with sound 10, the selector is the shirt, and the old values are saved.
pub fn open_clothes_window(
    state: &mut DresserState,
    picker: &mut PickerState,
    window_open: bool,
    p: &DresserAppearance,
    out: &mut DresserOut,
) {
    if window_open {
        cancel_clothes_window(state, true, p.male, false, out);
        return;
    }
    picker.reset_bars();
    out.events.push(DresserEvent::CloseOtherWindowsQuiet);
    out.events.push(DresserEvent::OpenWindow);
    out.events.push(DresserEvent::Sound(SOUND_OPEN));
    state.sel_clothes = 0;
    state.old_clothes_color = p.colors();
    state.old_clothes_style = p.skin_variant;
    state.old_voice_style = p.voice_variant;
    state.old_voice_pitch = p.voice_pitch;
}

/// `CancelClothesWindow(quiet)` (Main.cs 45093-45117). Does nothing when the window is closed. Otherwise: the window closes,
/// the sound 11 unless `quiet`, the player's six colours are restored, the preview's skin and voice variant, its male flag and
/// its pitch are restored, the player's skin and voice variants take the preview's, and the item colours refresh.
pub fn cancel_clothes_window(state: &mut DresserState, window_open: bool, male: bool, quiet: bool, out: &mut DresserOut) {
    if !window_open {
        return;
    }
    out.events.push(DresserEvent::Commit(DresserCommit::Cancel));
    out.events.push(DresserEvent::CloseWindow);
    if !quiet {
        out.events.push(DresserEvent::Sound(SOUND_CANCEL));
    }
    out.events.push(DresserEvent::SetColors(state.old_clothes_color));
    state.dummy.skin_variant = state.old_clothes_style;
    state.dummy.voice_variant = state.old_voice_style;
    state.dummy.male = male;
    state.dummy.voice_pitch = state.old_voice_pitch;
    out.events.push(DresserEvent::SetSkinVariant(state.dummy.skin_variant));
    out.events.push(DresserEvent::SetVoiceVariant(state.dummy.voice_variant));
    out.events.push(DresserEvent::FixItemColours);
}

/// `SaveClothesWindow` (Main.cs 45118-45124): the item colours refresh, sound 7, the window closes, the net message 4.
pub fn save_clothes_window(out: &mut DresserOut) {
    out.events.push(DresserEvent::FixItemColours);
    out.events.push(DresserEvent::Sound(SOUND_SAVE));
    out.events.push(DresserEvent::Commit(DresserCommit::Save));
    out.events.push(DresserEvent::CloseWindow);
    out.events.push(DresserEvent::NetAppearanceSync);
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `(float)mouseX < x + w` style hit of a text (the Change and Cancel tests of Main.cs 45226-45228 and 45275-45277).
fn text_hit(m: HairMouse, x: i32, y: i32, w: f32, h: f32) -> bool {
    m.x > x && (m.x as f32) < x as f32 + w && m.y > y && (m.y as f32) < y as f32 + h
}

/// One button label: five draws, the four outline shadows then the text, each at its own offset (`OUTLINE`), with the
/// half-measure origin of vanilla.
fn draw_label(
    batch: &mut UiBatch,
    fonts: &TextFonts,
    text: &[u16],
    x: i32,
    y: i32,
    scale: f32,
    color_of: &dyn Fn(usize) -> Rgba,
) -> Result<(), UiError> {
    let [mx, my] = measure(fonts, FontId::MouseText, text);
    let origin = [mx * 0.5, my * 0.5];
    for (i, (dx, dy)) in OUTLINE.iter().enumerate() {
        draw_string(batch, fonts, FontId::MouseText, text, [(x + dx) as f32 + origin[0], (y + dy) as f32 + origin[1]], color_of(i), origin, [scale, scale])?;
    }
    Ok(())
}

/// The head of `DrawClothesWindow` (Main.cs 45128-45327): the gate and the range (a cancel and `None`), `selColor` from the
/// selector, the frame, the mouse interface, the preview rectangle and its hover, the Change button (hover, sound, draw,
/// `releaseUseItem`), the Cancel button, and the click rule (Save or Cancel, then `None`). `Some(frame)` when the window is
/// still open after this part; part B then draws the body.
pub fn draw_clothes_head(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    state: &mut DresserState,
    picker: &mut PickerState,
    input: &DresserIn,
    out: &mut DresserOut,
) -> Result<Option<DresserFrame>, HairError> {
    if !dresser_gate_open(&input.gate) || !input.in_range || !input.dresser_active {
        cancel_clothes_window(state, input.window_open, input.player.male, false, out);
        return Ok(None);
    }
    let layout = dresser_layout(input.screen_w, input.screen_h);
    if let Some(c) = selected_color(&input.player, state.sel_clothes) {
        picker.sel_color = c;
    }
    draw_inv_bg(batch, assets, [layout.x, layout.y, layout.w, layout.h], INV_BG_DEFAULT)?;
    if !input.ignore_mouse_interface && strict_hit(input.mouse, layout.x, layout.y, layout.w, layout.h) {
        out.mouse_interface = true;
    }

    // The preview rectangle: vector = (num5 + num / 2 - 44 + 58, num4 + 66 + h / 2 - 20 + 18); rectangle x - w/2 - 15, y - h - 33,
    // w + 30, h + 66 - 50; then vector.Y -= 22 (the body's anchor).
    let (dw, dh) = (state.dummy.width, state.dummy.height);
    let vx = layout.x + layout.w / 2 - 16 - 28 + 58;
    let vy = layout.y + 66 + dh / 2 - 20 + 18;
    let preview_rect = [vx - dw / 2 - 15, vy - dh - 33, dw + 30, dh + 66 - 50];
    let preview_hover = contains([input.mouse.x, input.mouse.y], preview_rect);
    let preview_anchor = [vx as f32, (vy - 22) as f32];

    // The Change button: num13 = num5 + 22, num14 = num4 + 124.
    let num13 = layout.x + 22;
    let num14 = layout.y + BUTTON_Y_OFFSET;
    let changed = clothes_changed(state, &input.player);
    let color = price_color(input.mouse_text_color);
    let change_text = utf16(input.change);
    let [cw, ch] = measure(fonts, FontId::MouseText, &change_text);
    let hover1 = changed && text_hit(input.mouse, num13, num14, cw, ch);
    let mut scale = SCALE_IDLE;
    if hover1 {
        scale = SCALE_HOVER;
        if !picker.npc_chat_focus1 {
            out.events.push(DresserEvent::Sound(SOUND_SELECT));
        }
        picker.npc_chat_focus1 = true;
        out.release_use_item_cleared = true;
    } else {
        if picker.npc_chat_focus1 {
            out.events.push(DresserEvent::Sound(SOUND_SELECT));
        }
        picker.npc_chat_focus1 = false;
    }
    draw_label(batch, fonts, &change_text, num13, num14, scale, &|i| {
        if i == 4 {
            if changed {
                color
            } else {
                [100, 100, 100, 255]
            }
        } else if hover1 {
            BROWN
        } else {
            BLACK
        }
    })?;

    // The Cancel button: num13 += 130, no change condition on the hover.
    let cx = num13 + CANCEL_OFFSET;
    let cancel_text = utf16(input.cancel);
    let [xw, xh] = measure(fonts, FontId::MouseText, &cancel_text);
    let hover2 = text_hit(input.mouse, cx, num14, xw, xh);
    scale = SCALE_IDLE;
    if hover2 {
        scale = SCALE_HOVER;
        if !picker.npc_chat_focus2 {
            out.events.push(DresserEvent::Sound(SOUND_SELECT));
        }
        picker.npc_chat_focus2 = true;
        out.release_use_item_cleared = true;
    } else {
        if picker.npc_chat_focus2 {
            out.events.push(DresserEvent::Sound(SOUND_SELECT));
        }
        picker.npc_chat_focus2 = false;
    }
    draw_label(batch, fonts, &cancel_text, cx, num14, scale, &|i| {
        if i == 4 {
            color
        } else if hover2 {
            BROWN
        } else {
            BLACK
        }
    })?;

    // The click rule (`mouseLeft && mouseLeftRelease`): Save when the Change is focused, else Cancel when the Cancel is.
    if input.mouse.left && input.mouse.left_release {
        if picker.npc_chat_focus1 {
            save_clothes_window(out);
            return Ok(None);
        }
        if picker.npc_chat_focus2 {
            cancel_clothes_window(state, input.window_open, input.player.male, false, out);
            return Ok(None);
        }
    }
    Ok(Some(DresserFrame { layout, preview_rect, preview_anchor, preview_hover }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picker_state::PickerState;
    use crate::mouse_text::test_support::{assets as base_assets, fonts};
    use crate::textdraw::TextFonts;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = base_assets();
        a.add("Images/Inventory_Back13", 40, 40);
        a
    }

    fn env() -> (Assets, std::rc::Rc<TextFonts>) {
        let mut a = assets();
        let f = fonts(&mut a);
        (a, f)
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn appearance() -> DresserAppearance {
        DresserAppearance {
            shirt: [10, 20, 30, 255],
            under_shirt: [40, 50, 60, 255],
            pants: [70, 80, 90, 255],
            shoe: [100, 110, 120, 255],
            eye: [130, 140, 150, 255],
            skin: [160, 170, 180, 255],
            skin_variant: 2,
            voice_variant: 3,
            voice_pitch: 0.5,
            male: true,
            hair: 4,
            hair_color: [1, 2, 3, 255],
        }
    }

    fn input(mouse: HairMouse, p: DresserAppearance) -> DresserIn<'static> {
        DresserIn {
            mouse,
            gate: DresserGate::default(),
            in_range: true,
            dresser_active: true,
            window_open: true,
            ignore_mouse_interface: false,
            screen_w: 1024,
            screen_h: 768,
            player: p,
            mouse_text_color: 255,
            change: "Change",
            cancel: "Cancel",
            block_mouse: false,
        }
    }

    /// The Change button's rectangle at 1024 x 768: num13 = 303, num14 = 568 (the layout test below).
    const CHANGE: [i32; 2] = [303, 568];
    const CANCEL: [i32; 2] = [433, 568];

    #[test]
    fn layout_at_1024x768() {
        let (a, f) = env();
        let l = dresser_layout(1024, 768);
        assert_eq!((l.x, l.y, l.w, l.h), (281, 444, 462, 163));
        assert_eq!(l.picker, [303, 460], "num7 = 303, num6 = 460");
        assert_eq!(l.swatch, [563, 462], "num8 = 563, num9 = 462");
    }

    #[test]
    fn preview_rectangle_for_a_20_by_42_body() {
        let (a, f) = env();
        let mut pk = PickerState::default();
        let mut st = DresserState::default();
        st.old_clothes_color = appearance().colors();
        let mut out = DresserOut::default();
        let frame = draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &input(HairMouse::default(), appearance()), &mut out)
            .unwrap()
            .unwrap();
        assert_eq!(frame.preview_rect, [501, 454, 50, 58]);
        assert_eq!(frame.preview_anchor, [526.0, 507.0]);
        assert!(!frame.preview_hover);
    }

    #[test]
    fn gate_or_range_cancels_an_open_window() {
        let (a, f) = env();
        let mut pk = PickerState::default();
        let mut st = DresserState::default();
        st.old_clothes_color = appearance().colors();
        let mut i = input(HairMouse::default(), appearance());
        i.in_range = false;
        let mut out = DresserOut::default();
        assert!(draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &i, &mut out).unwrap().is_none());
        assert!(out.events.contains(&DresserEvent::CloseWindow), "out of range cancels");
        assert!(out.events.contains(&DresserEvent::Commit(DresserCommit::Cancel)), "out of range is a cancel commit");
        assert!(out.events.contains(&DresserEvent::Sound(SOUND_CANCEL)));
        assert!(out.events.contains(&DresserEvent::SetColors(appearance().colors())));

        let mut i2 = input(HairMouse::default(), appearance());
        i2.gate.chest_open = true;
        let mut out2 = DresserOut::default();
        assert!(draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &i2, &mut out2).unwrap().is_none());
        assert!(out2.events.contains(&DresserEvent::CloseWindow), "an open chest cancels");
    }

    #[test]
    fn a_closed_window_with_the_gate_failing_writes_nothing() {
        let (a, f) = env();
        let mut pk = PickerState::default();
        let mut st = DresserState::default();
        let mut i = input(HairMouse::default(), appearance());
        i.window_open = false;
        i.dresser_active = false;
        let mut out = DresserOut::default();
        assert!(draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &i, &mut out).unwrap().is_none());
        assert!(out.events.is_empty());
    }

    #[test]
    fn the_selector_takes_the_cloth_colour() {
        let (a, f) = env();
        let p = appearance();
        assert_eq!(selected_color(&p, 0), Some(p.shirt));
        assert_eq!(selected_color(&p, 4), Some(p.eye));
        assert_eq!(selected_color(&p, 5), Some(p.skin));
        assert_eq!(selected_color(&p, 6), None);
    }

    #[test]
    fn change_is_only_focusable_when_something_changed() {
        let (a, f) = env();
        let mut pk = PickerState::default();
        let mut st = DresserState::default();
        st.old_clothes_color = appearance().colors();
        st.old_clothes_style = 2;
        st.old_voice_style = 3;
        st.old_voice_pitch = 0.5;
        let hover = HairMouse { x: CHANGE[0] + 1, y: CHANGE[1] + 1, left: false, left_release: false };
        let mut out = DresserOut::default();
        draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &input(hover, appearance()), &mut out).unwrap();
        assert!(!pk.npc_chat_focus1, "nothing changed: no hover on the Change");
        let mut p = appearance();
        p.shirt = [1, 1, 1, 255];
        let mut out2 = DresserOut::default();
        draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &input(hover, p), &mut out2).unwrap();
        assert!(pk.npc_chat_focus1, "a changed shirt: the Change is focused");
        assert!(out2.release_use_item_cleared);
        assert!(out2.events.contains(&DresserEvent::Sound(SOUND_SELECT)));
    }

    #[test]
    fn clicking_change_saves_and_clicking_cancel_restores() {
        let (a, f) = env();
        let mut p = appearance();
        p.shirt = [1, 1, 1, 255];
        let mut pk = PickerState::default();
        let mut st = DresserState::default();
        st.old_clothes_color = appearance().colors();
        st.old_clothes_style = 2;
        st.old_voice_style = 3;
        st.old_voice_pitch = 0.5;
        let hover = HairMouse { x: CHANGE[0] + 1, y: CHANGE[1] + 1, left: false, left_release: false };
        draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &input(hover, p), &mut DresserOut::default()).unwrap();
        let click = HairMouse { left: true, left_release: true, ..hover };
        let mut out = DresserOut::default();
        assert!(draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &input(click, p), &mut out).unwrap().is_none());
        assert_eq!(
            out.events,
            vec![
                DresserEvent::FixItemColours,
                DresserEvent::Sound(SOUND_SAVE),
                DresserEvent::Commit(DresserCommit::Save),
                DresserEvent::CloseWindow,
                DresserEvent::NetAppearanceSync
            ]
        );

        // Cancel: the focus2 is set by a hover on the Cancel, then the click.
        let mut st2 = st.clone();
        let hover2 = HairMouse { x: CANCEL[0] + 1, y: CANCEL[1] + 1, left: false, left_release: false };
        draw_clothes_head(&mut begun(), &a, &f, &mut st2, &mut pk, &input(hover2, p), &mut DresserOut::default()).unwrap();
        assert!(pk.npc_chat_focus2);
        let click2 = HairMouse { left: true, left_release: true, ..hover2 };
        let mut out2 = DresserOut::default();
        assert!(draw_clothes_head(&mut begun(), &a, &f, &mut st2, &mut pk, &input(click2, p), &mut out2).unwrap().is_none());
        assert!(out2.events.contains(&DresserEvent::SetColors(appearance().colors())));
        assert!(out2.events.contains(&DresserEvent::SetSkinVariant(2)));
        assert!(out2.events.contains(&DresserEvent::SetVoiceVariant(3)));
        assert!(out2.events.contains(&DresserEvent::Sound(SOUND_CANCEL)));
        assert!(out2.events.contains(&DresserEvent::Commit(DresserCommit::Cancel)), "the cancel is the explicit commit");
        assert!(!out2.events.iter().any(|e| matches!(e, DresserEvent::Commit(DresserCommit::Save))));
        assert_eq!(st2.dummy.voice_pitch, 0.5, "the preview's pitch comes back");
    }

    #[test]
    fn open_saves_the_old_values_and_quiet_cancel_has_no_sound() {
        let (a, f) = env();
        let p = appearance();
        let mut pk = PickerState::default();
        let mut st = DresserState::default();
        let mut out = DresserOut::default();
        open_clothes_window(&mut st, &mut pk, false, &p, &mut out);
        assert_eq!(out.events, vec![DresserEvent::CloseOtherWindowsQuiet, DresserEvent::OpenWindow, DresserEvent::Sound(SOUND_OPEN)]);
        assert_eq!(st.old_clothes_color, p.colors());
        assert_eq!((pk.h_bar, pk.s_bar, pk.l_bar), (-1.0, -1.0, -1.0));
        assert_eq!((st.old_clothes_style, st.old_voice_style), (2, 3));

        let mut out2 = DresserOut::default();
        cancel_clothes_window(&mut st, true, true, true, &mut out2);
        assert!(!out2.events.contains(&DresserEvent::Sound(SOUND_CANCEL)), "quiet: no sound");
        assert!(out2.events.contains(&DresserEvent::CloseWindow));
        let mut out3 = DresserOut::default();
        cancel_clothes_window(&mut st, false, true, false, &mut out3);
        assert!(out3.events.is_empty(), "a closed window: no-op");
    }

    #[test]
    fn the_gate_table_follows_vanilla() {
        let open = DresserGate::default();
        assert!(dresser_gate_open(&open), "no talk, no chest: the window draws");
        assert!(!dresser_gate_open(&DresserGate { talk_npc_set: true, ..open }), "a talk cancels (talkNPC != -1)");
        assert!(!dresser_gate_open(&DresserGate { npc_chat_text_set: true, ..open }));
        assert!(!dresser_gate_open(&DresserGate { player_inventory: true, ..open }));
        assert!(!dresser_gate_open(&DresserGate { chest_open: true, ..open }));
        assert!(!dresser_gate_open(&DresserGate { npc_shop_open: true, ..open }));
        assert!(!dresser_gate_open(&DresserGate { in_guide_craft_menu: true, ..open }));
    }

    #[test]
    fn mouse_over_the_frame_sets_the_mouse_interface_flag() {
        let (a, f) = env();
        let mut pk = PickerState::default();
        let mut st = DresserState::default();
        let mut out = DresserOut::default();
        let m = HairMouse { x: 300, y: 500, left: false, left_release: false };
        draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &input(m, appearance()), &mut out).unwrap();
        assert!(out.mouse_interface);
        let mut i = input(m, appearance());
        i.ignore_mouse_interface = true;
        let mut out2 = DresserOut::default();
        draw_clothes_head(&mut begun(), &a, &f, &mut st, &mut pk, &i, &mut out2).unwrap();
        assert!(!out2.mouse_interface);
    }
}
