//! The hair window (plan 70, 8e3g): `Main.DrawHairWindow` (pristine Main.cs 44582-45062), part A. This file: the open path
//! (`OpenHairWindow`, Main.cs 44567-44580), the cancel (`CancelHairWindow`, 44582-44599), the gate (44625-44630), the layout
//! (44631-44641), the back draw, the scroll wheel and the arrows with the clamp (44642-44702).
//!
//! The price, the buy and cancel buttons and the HSL picker are `hair_window_buy.rs` and `hair_window_picker.rs` (8e3h); the
//! 15-cell style grid is `hair_window_grid.rs` (8e3i). The parts are composed by the layer driver (8e3l), in vanilla's order:
//! gate, unlocks, layout, back and scroll, buy and cancel, picker, grid.
//!
//! Client-kept UI state (`HairState`): `hair_start` (`hairStart`), the picker's `a_bar` (`aBar`), and the values saved when the
//! window opens, `old_hair` and `old_color` (`oldHairStyle`, `oldHairColor`). The bars `hBar`, `sBar`, `lBar`, `selColor`,
//! `grabColorSlider`, `npcChatFocus1` and `npcChatFocus2` are SHARED with the dresser window and live in `PickerState`
//! (`picker_state.rs`, decision 109). None of these is a snapshot field (decision 4, plan 70 "8e3g status").
//!
//! Caller inputs (managed or snapshot values, read per frame): the gate flags (`npcChatText`, `playerInventory`, `chest`,
//! `npcShop`, `talkNPC`, `InGuideCraftMenu`), the tailor check (`talkNPC` is an NPC of type 353), the open flag `hairWindow`,
//! the mouse (`mouseX`, `mouseY`, `mouseLeft`, `mouseLeftRelease`, the screen point of `MouseScreen`), the wheel delta,
//! `blockMouse`, the player's hair and colour at the frame start, and the unlock list `Hairstyles.AvailableHairstyles` (the
//! caller refreshes it with `UpdateUnlocks` before the call, as vanilla does after the gate).
//!
//! Out events: every write (`player.hair`, `player.hairColor`, `hairWindow`, `talkNPC`, the corner item, `playerInventory`,
//! `npcChatText`, `blockMouse`, the sounds, the net message, the item colours), and the flags `mouseInterface`,
//! `releaseUseItem` and `mouseLeftRelease`. Nothing is performed here.

use trs_render::ui::{UiBatch, UiError};

use crate::chat::Rgba;
use crate::link_points::LinkPointOut;
use crate::picker_state::PickerState;
use crate::draw::{Assets, Tex};
use crate::slot::SlotDrawError;

/// `TextureAssets.HairStyleBack` (`Images\HairStyleBack`).
pub const HAIR_BACK: &str = "Images/HairStyleBack";
/// `TextureAssets.CraftUpButton` (`Images\RecUp`): the hit rectangle of both arrows (its size only is used).
pub const ARROW_HIT: &str = "Images/RecUp";
/// `TextureAssets.ScrollLeftButton` (`Images\RecLeft`) and `ScrollRightButton` (`Images\RecRight`).
pub const SCROLL_LEFT: &str = "Images/RecLeft";
pub const SCROLL_RIGHT: &str = "Images/RecRight";
/// The colour of the back and the arrows (`new Color(200, 200, 200, 200)`).
pub const BACK_COLOR: Rgba = [200, 200, 200, 200];
/// The rows of the list shown at once (`hairStart + 15`).
pub const VISIBLE: i32 = 15;
/// The list moves by 5 per wheel notch (`hairStart -= 5` / `+= 5`) and by 15 per arrow click.
pub const WHEEL_STEP: i32 = 5;
pub const PAGE_STEP: i32 = 15;
/// The right arrow sits 296 px right of the left one (`num9 += 296`).
pub const ARROW_RIGHT_OFFSET: i32 = 296;
/// `SoundEngine.PlaySound` numbers of the window: 10 (open), 11 (cancel), 12 (scroll, hover, pick), 18 (buy).
pub const SOUND_OPEN: u16 = 10;
pub const SOUND_CANCEL: u16 = 11;
pub const SOUND_SELECT: u16 = 12;
pub const SOUND_BUY: u16 = 18;

/// A failure of the hair window's draws: a texture or a draw error of the batch, a slot draw error, or an index outside the
/// unlock list (vanilla's `AvailableHairstyles[hairStart + m]` throws; the port returns this instead).
#[derive(Debug, Clone, PartialEq)]
pub enum HairError {
    Ui(UiError),
    Slot(SlotDrawError),
    Index { index: i32, len: usize },
}

impl From<UiError> for HairError {
    fn from(e: UiError) -> Self {
        HairError::Ui(e)
    }
}

impl From<SlotDrawError> for HairError {
    fn from(e: SlotDrawError) -> Self {
        HairError::Slot(e)
    }
}

/// The mouse of the window: `Main.mouseX`, `mouseY` (UI space), `mouseLeft` and `mouseLeftRelease`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct HairMouse {
    pub x: i32,
    pub y: i32,
    pub left: bool,
    pub left_release: bool,
}

/// `Rectangle.Contains(point)`: left and top inclusive, right and bottom exclusive.
pub fn contains(point: [i32; 2], r: [i32; 4]) -> bool {
    point[0] >= r[0] && point[0] < r[0] + r[2] && point[1] >= r[1] && point[1] < r[1] + r[3]
}

/// The strict test of the vanilla `mouseX > x && mouseX < x + w && ...` (the back, the grid cells).
pub fn strict_hit(m: HairMouse, x: i32, y: i32, w: i32, h: i32) -> bool {
    m.x > x && m.x < x + w && m.y > y && m.y < y + h
}

/// The inclusive test of the vanilla `mouseX >= x && mouseX <= x + w && ...` (the arrows).
pub fn closed_hit(m: HairMouse, x: i32, y: i32, w: i32, h: i32) -> bool {
    m.x >= x && m.x <= x + w && m.y >= y && m.y <= y + h
}

/// The client-kept state of the window (see the module comment).
#[derive(Clone, Debug, PartialEq)]
pub struct HairState {
    /// `hairStart`: the index of the first visible style.
    pub hair_start: i32,
    /// `aBar`: the alpha bar of the picker; -1 until the first draw after the open (hair only, not shared).
    pub a_bar: f32,
    /// `oldHairStyle` and `oldHairColor`: the player's hair when the window opened (restored by the cancel).
    pub old_hair: i32,
    pub old_color: Rgba,
}

impl Default for HairState {
    fn default() -> Self {
        HairState {
            hair_start: 0,
            a_bar: -1.0,
            old_hair: 0,
            old_color: [0, 0, 0, 255],
        }
    }
}

/// One event of the window: every write and sound of vanilla's code, in the order vanilla makes them. Nothing is performed here.
#[derive(Clone, Debug, PartialEq)]
pub enum HairEvent {
    /// `SoundEngine.PlaySound(n)`.
    Sound(u16),
    /// `hairWindow = true` (the open).
    OpenWindow,
    /// `hairWindow = false`.
    CloseWindow,
    /// `playerInventory = false` (the open).
    ClosePlayerInventory,
    /// `npcChatText = ""` (the open).
    ClearNpcChatText,
    /// `player.hair = oldHairStyle; player.hairColor = oldHairColor` (the cancel).
    RestoreHair { hair: i32, color: Rgba },
    /// `player.hair = style` (a grid click).
    SetHair(i32),
    /// `player.hairColor = selColor` (the picker, every frame).
    SetHairColor(Rgba),
    /// `player.SetTalkNPC(-1)`.
    TalkNpcReset,
    /// `npcChatCornerItem = 0` (the buy).
    ClearCornerItem,
    /// `BuyItem(price)` returned true: the caller takes the coins and the item of the price.
    Purchase(i32),
    /// `NetMessage.SendData(4, -1, -1, null, myPlayer)` (the buy).
    NetHairSync,
    /// `ContentSamples.FixItemsUsingPlayerColours()`.
    FixItemColours,
    /// `blockMouse = value`.
    SetBlockMouse(bool),
}

/// The out values of one frame.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct HairOut {
    /// The writes and sounds, in order.
    pub events: Vec<HairEvent>,
    /// `LocalPlayer.mouseInterface = true` (the back and the arrows).
    pub mouse_interface: bool,
    /// `LocalPlayer.releaseUseItem = false` (the price and the cancel on hover).
    pub release_use_item_cleared: bool,
    /// `Main.mouseLeftRelease = false` (a grid click consumes the release).
    pub mouse_left_release_cleared: bool,
    /// The `UILinkPointNavigator.SetPosition` calls of the window, in vanilla's order (plan 71, 9c5b): the buy and cancel texts
    /// (2603, 2604), the three bars (2600, 2601, 2602) and the style cells (2605 + m). Positions are unscaled (`* UIScale` is the
    /// navigator's, see `link_points.rs`).
    pub link_points: Vec<LinkPointOut>,
}

/// The gate of `DrawHairWindow` (Main.cs 44625-44630): the window draws only when none of these holds (when one does, vanilla
/// cancels the window). The caller computes each flag from its own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct HairGate {
    /// `npcChatText == ""`.
    pub npc_chat_text_empty: bool,
    /// `playerInventory` (the inventory is open).
    pub player_inventory: bool,
    /// `player.chest != -1`.
    pub chest_open: bool,
    /// `npcShop != 0`.
    pub npc_shop_open: bool,
    /// `player.talkNPC == -1`.
    pub talk_npc_none: bool,
    /// `InGuideCraftMenu`.
    pub in_guide_craft_menu: bool,
}

/// True when the window may draw (vanilla's gate is the negation of the cancel condition).
pub fn gate_open(g: &HairGate) -> bool {
    g.npc_chat_text_empty && !g.player_inventory && !g.chest_open && !g.npc_shop_open && !g.talk_npc_none && !g.in_guide_craft_menu
}

/// The window's close inputs: `hairWindow` (the flag the cancel checks) and whether `talkNPC` is the tailor (an NPC of type
/// 353, the check `talkNPC > -1 && npc[talkNPC].type == 353` made by the caller).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct WindowCloseIn {
    pub hair_window_open: bool,
    pub talk_npc_is_tailor: bool,
}

/// `OpenHairWindow` (Main.cs 44567-44580): the bars are reset to -1, the saved hair is the player's, the inventory and the
/// NPC chat text are cleared, the window opens and sound 10 plays. Returns the events only (the caller's state of the open
/// call is `hair` and `color`).
pub fn open_hair_window(state: &mut HairState, picker: &mut PickerState, hair: i32, color: Rgba, out: &mut HairOut) {
    picker.reset_bars();
    out.events.push(HairEvent::ClosePlayerInventory);
    out.events.push(HairEvent::ClearNpcChatText);
    state.old_hair = hair;
    state.old_color = color;
    out.events.push(HairEvent::OpenWindow);
    out.events.push(HairEvent::Sound(SOUND_OPEN));
}

/// `CancelHairWindow` (Main.cs 44582-44599). Does nothing unless the window is open. Otherwise: the saved hair is restored, the
/// window closes, the tailor's talk ends, sound 11 plays unless `quiet`, and the item colours are refreshed.
pub fn cancel_hair_window(state: &HairState, close: WindowCloseIn, quiet: bool, out: &mut HairOut) {
    if !close.hair_window_open {
        return;
    }
    out.events.push(HairEvent::RestoreHair { hair: state.old_hair, color: state.old_color });
    out.events.push(HairEvent::CloseWindow);
    if close.talk_npc_is_tailor {
        out.events.push(HairEvent::TalkNpcReset);
    }
    if !quiet {
        out.events.push(HairEvent::Sound(SOUND_CANCEL));
    }
    out.events.push(HairEvent::FixItemColours);
}

/// The window's rectangles (vanilla's `num` variables), from the screen size and the back texture's size. `top` is `num`
/// and `left` is `num2`; `picker` is `(num4, num3)`, the first row of the picker before its +26 steps; `grid` is `(num5,
/// num6)`; `arrow_left` is `(num9, num10)`, the left arrow (the right one is `ARROW_RIGHT_OFFSET` further).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HairLayout {
    /// `[num2, num, back_w, back_h]`.
    pub back: [i32; 4],
    /// `[num4, num3]`.
    pub picker: [i32; 2],
    /// `[num5, num6]`: the grid's first cell.
    pub grid: [i32; 2],
    /// `[num9, num10]`.
    pub arrow_left: [i32; 2],
}

/// The layout of `DrawHairWindow` (Main.cs 44631-44641). `back_w` and `back_h` are the size of `HairStyleBack`.
pub fn hair_layout(screen_w: i32, screen_h: i32, back_w: i32, back_h: i32) -> HairLayout {
    let num = screen_h / 2 + 60;
    let num2 = screen_w / 2 - back_w / 2;
    let num3 = num + 42;
    let num4 = num2 + 22;
    let num5 = num2 + 234;
    let num6 = num + 18;
    let num9 = num5 - 18;
    let num10 = num6 + 74;
    HairLayout { back: [num2, num, back_w, back_h], picker: [num4, num3], grid: [num5, num6], arrow_left: [num9, num10] }
}

/// The clamp of the list (Main.cs 44696-44702): at the end `hairStart = count - 15`, then never below 0. With fewer than 15
/// styles the start is 0.
pub fn clamp_hair_start(start: i32, count: i32) -> i32 {
    let mut s = start;
    if s + VISIBLE >= count {
        s = count - VISIBLE;
    }
    if s < 0 {
        s = 0;
    }
    s
}

/// The inputs of the scroll part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollIn {
    pub mouse: HairMouse,
    /// `MouseScreen.ToPoint()`: the wheel counts only over the back.
    pub screen_point: [i32; 2],
    /// `PlayerInput.ScrollWheelDelta` (120 per notch; negative when the wheel is rolled down).
    pub wheel_delta: i32,
    /// `Hairstyles.AvailableHairstyles.Count`.
    pub count: i32,
}

/// The back, the wheel, the arrows and the clamp (Main.cs 44636-44702). Updates `state.hair_start` and the out values.
pub fn draw_scroll(batch: &mut UiBatch, assets: &Assets, layout: &HairLayout, state: &mut HairState, input: &ScrollIn, out: &mut HairOut) -> Result<(), HairError> {
    let back: Tex = assets.get(HAIR_BACK);
    let [x, y, w, h] = layout.back;
    batch.draw_at(back.id, back.size, None, [x as f32, y as f32], BACK_COLOR, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;

    // The wheel: `num7 = -(delta / 120)`, one 5-step per unit of |num7| (the sound per step).
    if contains(input.screen_point, layout.back) {
        let n = -(input.wheel_delta / 120);
        let sign = n.signum();
        for _ in 0..n.abs() {
            state.hair_start += WHEEL_STEP * sign;
            out.events.push(HairEvent::Sound(SOUND_SELECT));
        }
    }
    if strict_hit(input.mouse, x, y, w, h) {
        out.mouse_interface = true;
    }

    let hit: Tex = assets.get(ARROW_HIT);
    let [ax, ay] = layout.arrow_left;
    if state.hair_start >= 1 {
        if closed_hit(input.mouse, ax, ay, hit.size[0] as i32, hit.size[1] as i32) {
            out.mouse_interface = true;
            if input.mouse.left && input.mouse.left_release {
                state.hair_start -= PAGE_STEP;
                out.events.push(HairEvent::Sound(SOUND_SELECT));
            }
        }
        let t: Tex = assets.get(SCROLL_LEFT);
        batch.draw_at(t.id, t.size, None, [ax as f32, ay as f32], BACK_COLOR, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }
    let rx = ax + ARROW_RIGHT_OFFSET;
    if state.hair_start + VISIBLE < input.count {
        if closed_hit(input.mouse, rx, ay, hit.size[0] as i32, hit.size[1] as i32) {
            out.mouse_interface = true;
            if input.mouse.left && input.mouse.left_release {
                state.hair_start += PAGE_STEP;
                out.events.push(HairEvent::Sound(SOUND_SELECT));
            }
        }
        let t: Tex = assets.get(SCROLL_RIGHT);
        batch.draw_at(t.id, t.size, None, [rx as f32, ay as f32], BACK_COLOR, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }
    state.hair_start = clamp_hair_start(state.hair_start, input.count);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_text::test_support::assets as base_assets;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = base_assets();
        a.add(HAIR_BACK, 534, 198);
        a.add(ARROW_HIT, 20, 20);
        a.add(SCROLL_LEFT, 20, 20);
        a.add(SCROLL_RIGHT, 20, 20);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn click(x: i32, y: i32) -> HairMouse {
        HairMouse { x, y, left: true, left_release: true }
    }

    fn sounds(out: &HairOut) -> usize {
        out.events.iter().filter(|e| matches!(e, HairEvent::Sound(_))).count()
    }

    #[test]
    fn gate_table() {
        let open = HairGate { npc_chat_text_empty: true, player_inventory: false, chest_open: false, npc_shop_open: false, talk_npc_none: false, in_guide_craft_menu: false };
        assert!(gate_open(&open));
        assert!(!gate_open(&HairGate { npc_chat_text_empty: false, ..open }));
        assert!(!gate_open(&HairGate { player_inventory: true, ..open }));
        assert!(!gate_open(&HairGate { chest_open: true, ..open }));
        assert!(!gate_open(&HairGate { npc_shop_open: true, ..open }));
        assert!(!gate_open(&HairGate { talk_npc_none: true, ..open }));
        assert!(!gate_open(&HairGate { in_guide_craft_menu: true, ..open }));
    }

    #[test]
    fn cancel_restores_and_closes_only_when_open() {
        let mut st = HairState { old_hair: 7, old_color: [1, 2, 3, 255], ..HairState::default() };
        let mut out = HairOut::default();
        cancel_hair_window(&st, WindowCloseIn { hair_window_open: false, talk_npc_is_tailor: true }, false, &mut out);
        assert!(out.events.is_empty(), "a closed window cancels nothing");
        cancel_hair_window(&st, WindowCloseIn { hair_window_open: true, talk_npc_is_tailor: true }, false, &mut out);
        assert_eq!(
            out.events,
            vec![
                HairEvent::RestoreHair { hair: 7, color: [1, 2, 3, 255] },
                HairEvent::CloseWindow,
                HairEvent::TalkNpcReset,
                HairEvent::Sound(11),
                HairEvent::FixItemColours,
            ]
        );
        st.old_hair = 0;
        let mut quiet = HairOut::default();
        cancel_hair_window(&st, WindowCloseIn { hair_window_open: true, talk_npc_is_tailor: false }, true, &mut quiet);
        assert_eq!(quiet.events, vec![HairEvent::RestoreHair { hair: 0, color: [1, 2, 3, 255] }, HairEvent::CloseWindow, HairEvent::FixItemColours]);
    }

    #[test]
    fn open_resets_bars_and_saves_the_hair() {
        let mut st = HairState::default();
        let mut picker = PickerState { h_bar: 0.3, s_bar: 0.4, l_bar: 0.5, ..PickerState::default() };
        let mut out = HairOut::default();
        open_hair_window(&mut st, &mut picker, 12, [9, 8, 7, 255], &mut out);
        assert_eq!((picker.h_bar, picker.s_bar, picker.l_bar), (-1.0, -1.0, -1.0));
        assert_eq!((st.old_hair, st.old_color), (12, [9, 8, 7, 255]));
        assert_eq!(out.events.last(), Some(&HairEvent::Sound(10)));
        assert_eq!(out.events.len(), 4);
    }

    #[test]
    fn layout_at_1024x768_and_1920x1080_with_a_534x198_back() {
        // The real HairStyleBack size (534x198, probe pass E3e). Main.cs 44632-44637: num2 = screenWidth / 2 - Width / 2.
        // 1024x768: num = 384 + 60 = 444; num2 = 512 - 267 = 245; num4 = 267; num3 = 486; num5 = 479; num6 = 462; num9 = 461; num10 = 536.
        let l = hair_layout(1024, 768, 534, 198);
        assert_eq!(l.back, [245, 444, 534, 198]);
        assert_eq!(l.picker, [267, 486]);
        assert_eq!(l.grid, [479, 462]);
        assert_eq!(l.arrow_left, [461, 536]);
        // 1920x1080: num = 540 + 60 = 600; num2 = 960 - 267 = 693; num4 = 715; num3 = 642; num5 = 927; num6 = 618; num9 = 909; num10 = 692.
        let l = hair_layout(1920, 1080, 534, 198);
        assert_eq!(l.back, [693, 600, 534, 198]);
        assert_eq!(l.picker, [715, 642]);
        assert_eq!(l.grid, [927, 618]);
        assert_eq!(l.arrow_left, [909, 692]);
    }

    #[test]
    fn clamp_at_both_ends_for_twenty_styles() {
        assert_eq!(clamp_hair_start(0, 20), 0);
        assert_eq!(clamp_hair_start(5, 20), 5, "the last page starts at count - 15");
        assert_eq!(clamp_hair_start(15, 20), 5);
        assert_eq!(clamp_hair_start(-10, 20), 0);
        assert_eq!(clamp_hair_start(3, 5), 0, "fewer than 15 styles: the start is 0");
    }

    #[test]
    fn right_arrow_pages_and_clamps_to_the_last_page() {
        let a = assets();
        let layout = hair_layout(1024, 768, 534, 198);
        let mut st = HairState::default();
        let count = 20;
        // The right arrow: its hit box at (rx, ay), 20 x 20. Click it.
        let (rx, ay) = (layout.arrow_left[0] + ARROW_RIGHT_OFFSET, layout.arrow_left[1]);
        let mut out = HairOut::default();
        let input = ScrollIn { mouse: click(rx + 2, ay + 2), screen_point: [0, 0], wheel_delta: 0, count };
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut out).unwrap();
        assert_eq!(st.hair_start, 5, "15 + 15 >= 20 clamps to count - 15");
        assert!(out.mouse_interface);
        assert_eq!(sounds(&out), 1);
        // Now the left arrow is visible (start >= 1): a click moves back by 15, then clamps to 0.
        let (lx, ly) = (layout.arrow_left[0], layout.arrow_left[1]);
        let mut out = HairOut::default();
        let input = ScrollIn { mouse: click(lx + 20, ly + 20), screen_point: [0, 0], wheel_delta: 0, count };
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut out).unwrap();
        assert_eq!(st.hair_start, 0, "5 - 15 is clamped to 0");
        assert_eq!(sounds(&out), 1, "the inclusive edge of the arrow counts");
    }

    #[test]
    fn last_page_of_forty_styles_clamps_on_the_second_click() {
        let a = assets();
        let layout = hair_layout(1024, 768, 534, 198);
        let mut st = HairState::default();
        let (rx, ay) = (layout.arrow_left[0] + ARROW_RIGHT_OFFSET, layout.arrow_left[1]);
        let input = ScrollIn { mouse: click(rx, ay), screen_point: [0, 0], wheel_delta: 0, count: 40 };
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut HairOut::default()).unwrap();
        assert_eq!(st.hair_start, 15);
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut HairOut::default()).unwrap();
        assert_eq!(st.hair_start, 25, "30 + 15 >= 40 clamps to count - 15");
        // The right arrow is hidden now: a click there does nothing.
        let mut out = HairOut::default();
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut out).unwrap();
        assert_eq!(st.hair_start, 25);
        assert_eq!(sounds(&out), 0);
    }

    #[test]
    fn wheel_moves_five_per_notch_over_the_back_only() {
        let a = assets();
        let layout = hair_layout(1024, 768, 534, 198);
        let (bx, by) = (layout.back[0], layout.back[1]);
        let mut st = HairState::default();
        // Wheel down one notch (delta -120) over the back: forward by 5, one sound.
        let mut out = HairOut::default();
        let input = ScrollIn { mouse: HairMouse::default(), screen_point: [bx + 1, by + 1], wheel_delta: -120, count: 40 };
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut out).unwrap();
        assert_eq!(st.hair_start, 5);
        assert_eq!(sounds(&out), 1);
        // Two notches up (delta 240) from 5: back by 10, two sounds.
        let mut out = HairOut::default();
        let input = ScrollIn { screen_point: [bx + 1, by + 1], wheel_delta: 240, ..input };
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut out).unwrap();
        assert_eq!(st.hair_start, 0, "5 - 10 clamps to 0");
        assert_eq!(sounds(&out), 2);
        // The same wheel just outside the back does nothing.
        let mut out = HairOut::default();
        let input = ScrollIn { screen_point: [bx + 600, by + 1], wheel_delta: -120, ..input };
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut out).unwrap();
        assert_eq!(st.hair_start, 0);
        assert_eq!(sounds(&out), 0);
    }

    #[test]
    fn five_styles_have_no_arrows_and_start_at_zero() {
        let a = assets();
        let layout = hair_layout(1024, 768, 534, 198);
        let mut st = HairState { hair_start: 3, ..HairState::default() };
        let (rx, ay) = (layout.arrow_left[0] + ARROW_RIGHT_OFFSET, layout.arrow_left[1]);
        let mut out = HairOut::default();
        let input = ScrollIn { mouse: click(rx, ay), screen_point: [0, 0], wheel_delta: 0, count: 5 };
        draw_scroll(&mut begun(), &a, &layout, &mut st, &input, &mut out).unwrap();
        assert_eq!(st.hair_start, 0);
        // The click lies inside the 534-wide back (the back claims the mouse), so only the no-arrow outcome is checked here:
        // no arrow is drawn, so the click on the arrow spot does not page and plays no sound.
        assert_eq!(sounds(&out), 0);
    }
}
