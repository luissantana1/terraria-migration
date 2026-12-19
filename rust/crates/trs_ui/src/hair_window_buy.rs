//! The hair window's price, buy and cancel (plan 70, 8e3h part 1): `Main.DrawHairWindow` 44703-44912 (the price and its
//! coin split, the savings draw, the hover of the price and of the cancel, the five-pass outline, the click rule).
//!
//! The price is computed from the hair and colour changes, the discount and the price adjustment (`LocalPlayer`
//! values, caller inputs). `BuyItem(price)`'s coin check is `purse >= price` (`Player.BuyItem`: `CoinsCombineStacks(...) < price`
//! returns false), with the purse a caller input (the inventory's coins and the four banks'). A successful buy is the
//! `Purchase(price)` event, and the caller takes the coins. `CancelHairWindow` is `hair_window::cancel_hair_window`.
//! The labels (`GameUI.BuyWithValue`, `GameUI.Buy`, `GameUI.Cancel`) and the coin words (`Lang.inter[15..18]`) are caller inputs.
//!
//! Client-kept state: `npc_chat_focus1` and `npc_chat_focus2` (`HairState`). Out values: the sounds 12 on a hover change,
//! `releaseUseItem = false` on a hover, and the buy or cancel events. A buy or a cancel returns `true`: the rest of the window
//! (the picker and the grid) does not run in that frame (vanilla's `return`).

use trs_render::ui::UiBatch;

use crate::picker_state::PickerState;
use crate::chat::{Rgba, BLACK};
use crate::draw::Assets;
use crate::hair_window::{
    cancel_hair_window, HairError, HairEvent, HairLayout, HairMouse, HairOut, HairState, WindowCloseIn, SOUND_BUY, SOUND_SELECT,
};
use crate::link_points::LinkPointOut;
use crate::npc_chat_buttons::{draw_money_horizontal, BROWN};
use crate::npc_chat_portrait::NurseWords;
use crate::textdraw::{draw_string, measure, FontId, TextFonts};

/// The label scales: 0.9 idle, 1.1 hovered (`num18`).
pub const SCALE_IDLE: f32 = 0.9;
pub const SCALE_HOVER: f32 = 1.1;
/// The x offset of the cancel after the buy (`num19 += 130`).
pub const CANCEL_OFFSET: i32 = 130;
/// The outline offsets of the five draws (the four shadows, then the text): `(-2, 0)`, `(2, 0)`, `(0, -2)`, `(0, 2)`, `(0, 0)`.
pub const OUTLINE: [(i32, i32); 5] = [(-2, 0), (2, 0), (0, -2), (0, 2), (0, 0)];

/// The price of the change (`DrawHairWindow` 44703-44728): 100000 for a new style, 20000 for a new colour, both added; the
/// discount multiplies by 0.8 (`float`), the price adjustment by its float value (both truncated), then the price rounds to
/// whole gold (`Math.Round(float / 10000)`, ties to even) times 10000. Clamped at 0 (vanilla clamps before the split).
pub fn hair_price(hair_changed: bool, color_changed: bool, discount_available: bool, price_adjust: f32) -> i32 {
    let mut n: i32 = 0;
    if hair_changed {
        n += 100_000;
    }
    if color_changed {
        n += 20_000;
    }
    if discount_available {
        n = (n as f32 * 0.8f32) as i32;
    }
    n = (n as f32 * price_adjust) as i32;
    n = ((n as f32 / 10_000.0f32).round_ties_even() as i32) * 10_000;
    n.max(0)
}

/// The coins of a price (`num12`..`num15`): platinum (10^6), gold (10^4), silver (10^2) and copper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceCoins {
    pub plat: i32,
    pub gold: i32,
    pub silver: i32,
    pub copper: i32,
}

/// The split of a price into the four coins (vanilla's conditional divisions, the same as the integer divisions for a value
/// of 0 or more).
pub fn price_coins(price: i32) -> PriceCoins {
    let mut rest = price.max(0);
    let plat = rest / 1_000_000;
    rest -= plat * 1_000_000;
    let gold = rest / 10_000;
    rest -= gold * 10_000;
    let silver = rest / 100;
    rest -= silver * 100;
    PriceCoins { plat, gold, silver, copper: rest }
}

/// The price's text (`num11 == 0`: `buy`; else `buy_with_value` with `{0}` replaced by the coin words, each as `"<n> <word> "`
/// in the order platinum, gold, silver, copper, as vanilla's `text2`).
pub fn price_text(c: &PriceCoins, buy_with_value: &str, buy: &str, words: &NurseWords) -> String {
    if c.plat + c.gold + c.silver + c.copper == 0 {
        return buy.to_string();
    }
    let mut inner = String::new();
    for (n, word) in [(c.plat, words.inter15), (c.gold, words.inter16), (c.silver, words.inter17), (c.copper, words.inter18)] {
        if n > 0 {
            inner.push_str(&format!("{n} {word} "));
        }
    }
    buy_with_value.replacen("{0}", &inner, 1)
}

/// The price's colour (`num17`): `(n, (int)(n / 1.1), n / 2, n)` with `n = (mouseTextColor * 2 + 255) / 3`.
pub fn price_color(mouse_text_color: u8) -> Rgba {
    let n = (mouse_text_color as i32 * 2 + 255) / 3;
    [n as u8, ((n as f64) / 1.1) as u8, (n / 2) as u8, n as u8]
}

/// `Rectangle` hit of a text (`mouseX > x && (float)mouseX < x + w && mouseY > y && (float)mouseY < y + h`, the vanilla
/// text-hit tests of the price and the cancel).
fn text_hit(m: HairMouse, x: i32, y: i32, w: f32, h: f32) -> bool {
    m.x > x && (m.x as f32) < x as f32 + w && m.y > y && (m.y as f32) < y as f32 + h
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The inputs of the price, buy and cancel part.
#[derive(Clone, Copy)]
pub struct BuyIn<'a> {
    pub mouse: HairMouse,
    /// The close inputs of the cancel (`hairWindow`, the tailor check).
    pub close: WindowCloseIn,
    /// `player.hair` and `player.hairColor` at the frame start (before this frame's picker write).
    pub hair: i32,
    pub hair_color: Rgba,
    /// `LocalPlayer.discountAvailable`.
    pub discount_available: bool,
    /// `LocalPlayer.currentShoppingSettings.PriceAdjustment`.
    pub price_adjust: f32,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: u8,
    /// `GameUI.BuyWithValue` (with `{0}`), `GameUI.Buy`, `GameUI.Cancel`.
    pub buy_with_value: &'a str,
    pub buy: &'a str,
    pub cancel: &'a str,
    /// `Lang.inter[15..18]`: the coin words.
    pub words: NurseWords<'a>,
    /// The purse: `Player.BuyItem`'s `CoinsCombineStacks` of the inventory's coins (slots 0..=53) and the four banks, capped at
    /// 9999999999. The buy is affordable when the purse is at least the price.
    pub purse: i64,
    /// The coin glow of the savings draw (`DrawSavings`): the fade and the disco colour, as in the choice buttons.
    pub g_fade: u8,
    pub disco: [i32; 3],
}

/// `BuyHairWindow` (Main.cs 44601-44612): the sound 18, the window closes, the talk ends,
/// the corner item clears, the net message 4, and the item colours refresh.
fn buy_hair_window(out: &mut HairOut) {
    out.events.push(HairEvent::Sound(SOUND_BUY));
    out.events.push(HairEvent::CloseWindow);
    out.events.push(HairEvent::TalkNpcReset);
    out.events.push(HairEvent::ClearCornerItem);
    out.events.push(HairEvent::NetHairSync);
    out.events.push(HairEvent::FixItemColours);
}

/// The price line, its savings draw, the hover and sounds of the price and of the cancel, and the click rule (Main.cs
/// 44703-44912). Returns `true` when the window was bought or cancelled in this frame (the rest of the window is skipped).
pub fn draw_buy_and_cancel(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    layout: &HairLayout,
    state: &mut HairState,
    picker: &mut PickerState,
    input: &BuyIn,
    out: &mut HairOut,
) -> Result<bool, HairError> {
    let price = hair_price(input.hair != state.old_hair, input.hair_color != state.old_color, input.discount_available, input.price_adjust);
    let coins = price_coins(price);
    let buy_text = utf16(&price_text(&coins, input.buy_with_value, input.buy, &input.words));
    let [num2, num, _, _] = layout.back;
    let num19 = num2 + 18;
    let num20 = num + 156;
    let color = price_color(input.mouse_text_color);

    // The price (num18 = 0.9 unless hovered).
    let mut scale = SCALE_IDLE;
    if price > 0 {
        draw_money_horizontal(
            batch,
            assets,
            fonts,
            num19 as f32,
            (num20 - 70) as f32,
            [coins.copper, coins.silver, coins.gold, coins.plat],
            input.g_fade,
            input.disco,
        )?;
    }
    let [mx, my] = measure(fonts, FontId::MouseText, &buy_text);
    let hover1 = price > 0 && text_hit(input.mouse, num19, num20, mx, my);
    if hover1 {
        scale = SCALE_HOVER;
        if !picker.npc_chat_focus1 {
            out.events.push(HairEvent::Sound(SOUND_SELECT));
        }
        picker.npc_chat_focus1 = true;
        out.release_use_item_cleared = true;
    } else {
        if picker.npc_chat_focus1 {
            out.events.push(HairEvent::Sound(SOUND_SELECT));
        }
        picker.npc_chat_focus1 = false;
    }
    let origin1 = [mx * 0.5, my * 0.5];
    // `SetPosition(2603, new Vector2(num19, num20) + vector)` with `vector = MeasureString(text3) * 0.5` (Main.cs 44801-44803).
    out.link_points.push(LinkPointOut { id: 2603, position: [num19 as f32 + origin1[0], num20 as f32 + origin1[1]] });
    for (i, (dx, dy)) in OUTLINE.iter().enumerate() {
        let c = if i == 4 {
            if price != 0 {
                color
            } else {
                [100, 100, 100, 255]
            }
        } else if hover1 {
            BROWN
        } else {
            BLACK
        };
        draw_string(batch, fonts, FontId::MouseText, &buy_text, [(num19 + dx) as f32 + origin1[0], (num20 + dy) as f32 + origin1[1]], c, origin1, [scale, scale])?;
    }

    // The cancel (num19 += 130; num18 = 0.9 unless hovered).
    let num19c = num19 + CANCEL_OFFSET;
    scale = SCALE_IDLE;
    let cancel_text = utf16(input.cancel);
    let [cx, cy] = measure(fonts, FontId::MouseText, &cancel_text);
    let hover2 = text_hit(input.mouse, num19c, num20, cx, cy);
    if hover2 {
        scale = SCALE_HOVER;
        if !picker.npc_chat_focus2 {
            out.events.push(HairEvent::Sound(SOUND_SELECT));
        }
        picker.npc_chat_focus2 = true;
        out.release_use_item_cleared = true;
    } else {
        if picker.npc_chat_focus2 {
            out.events.push(HairEvent::Sound(SOUND_SELECT));
        }
        picker.npc_chat_focus2 = false;
    }
    let origin2 = [cx * 0.5, cy * 0.5];
    // `SetPosition(2604, new Vector2(num19, num20) + vector)` after `num19 += 130`, `vector = MeasureString(textValue) * 0.5` (Main.cs 44858-44860).
    out.link_points.push(LinkPointOut { id: 2604, position: [num19c as f32 + origin2[0], num20 as f32 + origin2[1]] });
    for (j, (dx, dy)) in OUTLINE.iter().enumerate() {
        let c = if j == 4 {
            color
        } else if hover2 {
            BROWN
        } else {
            BLACK
        };
        draw_string(batch, fonts, FontId::MouseText, &cancel_text, [(num19c + dx) as f32 + origin2[0], (num20 + dy) as f32 + origin2[1]], c, origin2, [scale, scale])?;
    }

    // The click rule (`mouseLeft && mouseLeftRelease`): the buy when focused and affordable, else the cancel when focused.
    if input.mouse.left && input.mouse.left_release {
        if picker.npc_chat_focus1 {
            if input.purse >= i64::from(price) {
                out.events.push(HairEvent::Purchase(price));
                buy_hair_window(out);
                return Ok(true);
            }
        } else if picker.npc_chat_focus2 {
            cancel_hair_window(state, input.close, false, out);
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picker_state::PickerState;
    use crate::coin::add_coin_textures;
    use crate::hair_window::{hair_layout, HAIR_BACK};
    use crate::mouse_text::test_support::{assets as base_assets, fonts};
    use trs_render::{Blend, SpriteSampler};

    const WORDS: NurseWords<'static> = NurseWords { inter15: "Platinum", inter16: "Gold", inter17: "Silver", inter18: "Copper" };

    fn assets() -> Assets {
        let mut a = base_assets();
        a.add(HAIR_BACK, 534, 198);
        add_coin_textures(&mut a);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn input(mouse: HairMouse, hair: i32, color: Rgba, affordable: bool) -> BuyIn<'static> {
        BuyIn {
            mouse,
            close: WindowCloseIn { hair_window_open: true, talk_npc_is_tailor: false },
            hair,
            hair_color: color,
            discount_available: false,
            price_adjust: 1.0,
            mouse_text_color: 255,
            buy_with_value: "Buy ({0})",
            buy: "Buy",
            cancel: "Cancel",
            words: WORDS,
            purse: if affordable { 1_000_000_000 } else { 0 },
            g_fade: 255,
            disco: [0, 0, 0],
        }
    }

    #[test]
    fn price_table() {
        assert_eq!(hair_price(false, false, false, 1.0), 0);
        assert_eq!(hair_price(true, false, false, 1.0), 100_000, "a new style costs 10 gold");
        assert_eq!(hair_price(false, true, false, 1.0), 20_000, "a new colour costs 2 gold");
        assert_eq!(hair_price(true, true, false, 1.0), 120_000);
        assert_eq!(hair_price(true, true, true, 1.0), 100_000, "96000 rounds to 10 gold (9.6 to 10)");
        assert_eq!(hair_price(true, false, false, 0.5), 50_000);
        assert_eq!(hair_price(true, false, false, -1.0), 0, "a negative price clamps to 0");
    }

    #[test]
    fn coin_split_and_text_for_the_fixture_values() {
        for (price, text) in [
            (0, "Buy"),
            (1, "Buy (1 Copper )"),
            (100, "Buy (1 Silver )"),
            (10_000, "Buy (1 Gold )"),
            (1_000_000, "Buy (1 Platinum )"),
            (1_120_000, "Buy (1 Platinum 12 Gold )"),
        ] {
            let c = price_coins(price);
            assert_eq!(price_text(&c, "Buy ({0})", "Buy", &WORDS), text, "price {price}");
        }
        assert_eq!(price_coins(1_120_000), PriceCoins { plat: 1, gold: 12, silver: 0, copper: 0 });
    }

    #[test]
    fn price_colour_at_full_brightness() {
        assert_eq!(price_color(255), [255, 231, 127, 255]);
        assert_eq!(price_color(0), [85, 77, 42, 85]);
    }

    #[test]
    fn hover_on_the_price_plays_once_and_clears_release_use_item() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let layout = hair_layout(1024, 768, 534, 198);
        let mut pk = PickerState::default();
        let mut st = HairState { old_hair: 5, ..HairState::default() };
        let (num19, num20) = (layout.back[0] + 18, layout.back[1] + 156);
        let mouse = HairMouse { x: num19 + 1, y: num20 + 1, left: false, left_release: false };
        let mut out = HairOut::default();
        let closed = draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(mouse, 6, [0, 0, 0, 255], true), &mut out).unwrap();
        assert!(!closed);
        assert!(pk.npc_chat_focus1);
        assert!(out.release_use_item_cleared);
        assert_eq!(out.events.iter().filter(|e| **e == HairEvent::Sound(12)).count(), 1);
        // The second frame on the same hover: no second sound.
        let mut out2 = HairOut::default();
        draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(mouse, 6, [0, 0, 0, 255], true), &mut out2).unwrap();
        assert!(out2.events.is_empty());
    }

    #[test]
    fn clicking_the_price_buys_when_affordable_and_closes() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let layout = hair_layout(1024, 768, 534, 198);
        let mut pk = PickerState::default();
        let mut st = HairState { old_hair: 5, ..HairState::default() };
        let (num19, num20) = (layout.back[0] + 18, layout.back[1] + 156);
        let hover = HairMouse { x: num19 + 1, y: num20 + 1, left: false, left_release: false };
        draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(hover, 6, [0, 0, 0, 255], true), &mut HairOut::default()).unwrap();
        let click = HairMouse { left: true, left_release: true, ..hover };
        let mut out = HairOut::default();
        let closed = draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(click, 6, [0, 0, 0, 255], true), &mut out).unwrap();
        assert!(closed);
        assert_eq!(
            out.events,
            vec![
                HairEvent::Purchase(100_000),
                HairEvent::Sound(18),
                HairEvent::CloseWindow,
                HairEvent::TalkNpcReset,
                HairEvent::ClearCornerItem,
                HairEvent::NetHairSync,
                HairEvent::FixItemColours,
            ]
        );
    }

    /// `BuyItem`'s coin check is `CoinsCombineStacks(...) < price` (false): a purse equal to the price buys, one below it does not.
    #[test]
    fn the_purse_must_cover_the_price_exactly() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let layout = hair_layout(1024, 768, 534, 198);
        let (num19, num20) = (layout.back[0] + 18, layout.back[1] + 156);
        let hover = HairMouse { x: num19 + 1, y: num20 + 1, left: false, left_release: false };
        let click = HairMouse { left: true, left_release: true, ..hover };
        for (purse, bought) in [(99_999i64, false), (100_000, true)] {
            let mut pk = PickerState::default();
            let mut st = HairState { old_hair: 5, ..HairState::default() };
            draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(hover, 6, [0, 0, 0, 255], true), &mut HairOut::default()).unwrap();
            let mut bi = input(click, 6, [0, 0, 0, 255], true);
            bi.purse = purse;
            let mut out = HairOut::default();
            draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &bi, &mut out).unwrap();
            assert_eq!(out.events.iter().any(|e| matches!(e, HairEvent::Purchase(100_000))), bought, "purse {purse}");
        }
    }

    #[test]
    fn an_unaffordable_buy_does_nothing_and_the_window_stays() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let layout = hair_layout(1024, 768, 534, 198);
        let mut pk = PickerState::default();
        let mut st = HairState { old_hair: 5, ..HairState::default() };
        let (num19, num20) = (layout.back[0] + 18, layout.back[1] + 156);
        let hover = HairMouse { x: num19 + 1, y: num20 + 1, left: false, left_release: false };
        draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(hover, 6, [0, 0, 0, 255], false), &mut HairOut::default()).unwrap();
        let click = HairMouse { left: true, left_release: true, ..hover };
        let mut out = HairOut::default();
        let closed = draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(click, 6, [0, 0, 0, 255], false), &mut out).unwrap();
        assert!(!closed);
        assert!(!out.events.iter().any(|e| matches!(e, HairEvent::Purchase(_) | HairEvent::CloseWindow)));
    }

    #[test]
    fn clicking_the_cancel_restores_the_saved_hair() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let layout = hair_layout(1024, 768, 534, 198);
        let mut pk = PickerState::default();
        let mut st = HairState { old_hair: 0, old_color: [7, 7, 7, 255], ..HairState::default() };
        let (num19, num20) = (layout.back[0] + 18 + CANCEL_OFFSET, layout.back[1] + 156);
        let hover = HairMouse { x: num19 + 1, y: num20 + 1, left: false, left_release: false };
        // The price is 0 here (the hair and colour are the saved ones), so only the cancel can hover.
        draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(hover, 0, [7, 7, 7, 255], true), &mut HairOut::default()).unwrap();
        assert!(pk.npc_chat_focus2);
        let click = HairMouse { left: true, left_release: true, ..hover };
        let mut out = HairOut::default();
        let closed = draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(click, 0, [7, 7, 7, 255], true), &mut out).unwrap();
        assert!(closed);
        assert_eq!(
            out.events,
            vec![
                HairEvent::RestoreHair { hair: 0, color: [7, 7, 7, 255] },
                HairEvent::CloseWindow,
                HairEvent::Sound(11),
                HairEvent::FixItemColours,
            ]
        );
    }

    /// `SetPosition(2603, (num19, num20) + MeasureString(text) * 0.5)` and `SetPosition(2604, (num19 + 130, num20) + ...)` (Main.cs
    /// 44803 and 44860; `num19 = num2 + 18`, `num20 = num + 156`, the layout 1024 x 768 with the 300 x 100 back). The text widths are
    /// the font's `MeasureString` (the same measure the draw uses), so the test reads them from the fixture font.
    #[test]
    fn the_price_and_the_cancel_record_their_text_centres_at_three_ui_scales() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let layout = hair_layout(1024, 768, 534, 198);
        let mut pk = PickerState::default();
        let mut st = HairState { old_hair: 5, ..HairState::default() };
        let mut out = HairOut::default();
        let closed = draw_buy_and_cancel(&mut begun(), &a, &f, &layout, &mut st, &mut pk, &input(HairMouse::default(), 6, [0, 0, 0, 255], true), &mut out).unwrap();
        assert!(!closed);
        let (num19, num20) = (layout.back[0] + 18, layout.back[1] + 156);
        let price = hair_price(true, false, false, 1.0);
        let buy_text = utf16(&price_text(&price_coins(price), "Buy ({0})", "Buy", &WORDS));
        let [mx, my] = measure(&f, FontId::MouseText, &buy_text);
        let cancel_text: Vec<u16> = "Cancel".encode_utf16().collect();
        let [cx, cy] = measure(&f, FontId::MouseText, &cancel_text);
        assert_eq!(out.link_points.len(), 2);
        assert_eq!(out.link_points[0].id, 2603);
        assert_eq!(out.link_points[0].position, [num19 as f32 + mx * 0.5, num20 as f32 + my * 0.5]);
        assert_eq!(out.link_points[1].id, 2604);
        assert_eq!(out.link_points[1].position, [(num19 + 130) as f32 + cx * 0.5, num20 as f32 + cy * 0.5]);
        for scale in [1.0f32, 1.5, 2.0] {
            let s = out.link_points[1].stored(scale);
            assert!((s[0] - ((num19 + 130) as f32 + cx * 0.5) * scale).abs() < 1e-3, "scale {scale}");
        }
    }
}
