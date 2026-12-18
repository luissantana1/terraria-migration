//! Custom currencies, the DISPLAY part (plan 70, 8g10c): the price line and the savings draw of pristine
//! `GameContent/UI/CustomCurrencySystem.cs`, `CustomCurrencyManager.cs` and `CustomCurrencySingleCoin.cs`.
//!
//! The RULES (the registry, counting, `CanAfford`, `TryPurchasing`, `BuyItem`) moved to `terraria_rs::player::custom_currency` on the
//! user's decision of 2026-12-16, so the sim owns the purchase; they are re-exported here under their old names. What stays here: the
//! single coin's draw defaults (`CurrencyDrawScale`, `CurrencyTextKey`, `CurrencyTextColor`; the base currency has no display),
//! [`price_text`] and [`draw_savings`]. The savings draw reads the bank counts from the caller and keeps the coin animation in
//! `CoinSlotState::custom` (vanilla `CoinSlot.Custom`). Localized strings come as caller values (`Lang.tip[50]`,
//! `Currency.DefenderMedals_PriceText`).

use trs_render::ui::{Dst, UiBatch, UiError};

pub use terraria_rs::player::custom_currency::{
    buy_item, can_afford, can_afford_id, CurrencyItem, CurrencyKind, CustomCurrency, CustomCurrencyRegistry, Point, BUY_IGNORE_INVENTORY, DEFAULT_CURRENCY_CAP,
    DEFENDER_MEDALS_ID, DEFENDER_MEDAL_CAP, DEFENDER_MEDAL_ITEM,
};

use crate::coin::CoinSlotState;
use crate::draw::{color_mul, Assets};
use crate::in_game_popups::centered_rect;
use crate::popup_text::measure_mouse_text;
use crate::textdraw::{draw_border_string_four_way, FontId, TextFonts};

/// `CustomCurrencySingleCoin` defaults: `CurrencyDrawScale`, `CurrencyTextKey`, `CurrencyTextColor` (240, 100, 120).
pub const DEFENDER_MEDAL_DRAW_SCALE: f32 = 0.8;
pub const DEFENDER_MEDAL_TEXT_KEY: &str = "Currency.DefenderMedals_PriceText";
pub const DEFENDER_MEDAL_TEXT_COLOUR: [u8; 4] = [240, 100, 120, 255];

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// `GetPriceText(lines, ref currentLine, price)`: the price line of the single coin currency, `[c/RRGGBB:...]` with the
/// colour `CurrencyTextColor * (mouseTextColor / 255f)` (truncated, decision 98). `tip50` is `Lang.tip[50]`, `currency_text`
/// the localized `CurrencyTextKey`. The base currency adds no line.
pub fn price_text(currency: &CustomCurrency, mouse_text_colour: u8, tip50: &str, currency_text: &str, price: i64) -> Option<String> {
    match currency.kind {
        CurrencyKind::Base => None,
        CurrencyKind::SingleCoin => {
            let c = color_mul(DEFENDER_MEDAL_TEXT_COLOUR, mouse_text_colour as f32 / 255.0);
            Some(format!("[c/{:02X}{:02X}{:02X}:{} {} {}]", c[0], c[1], c[2], tip50, price, currency_text))
        }
    }
}

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn half_origin(size: [u32; 2]) -> [f32; 2] {
    [size[0] as f32 / 2.0, size[1] as f32 / 2.0]
}

/// `CustomCurrencyManager.DrawSavings(sb, currencyIndex, shopx, shopy, horizontal)`. `counts` are the bank counts
/// `[bank, bank2, bank3, bank4]` (`CountCurrency` of each, the caller's); nothing is drawn when their combined total is 0.
/// `label` is `Lang.inter[66]` ("Savings"). The coin animation is `coins.custom` (the single coin's `DrawSavingsMoney`).
#[allow(clippy::too_many_arguments)]
pub fn draw_savings(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    currency: &CustomCurrency,
    counts: [i64; 4],
    label: &str,
    shopx: f32,
    shopy: f32,
    horizontal: bool,
    mouse_text_colour: u8,
    coins: &mut CoinSlotState,
) -> Result<(), UiError> {
    let (total, _) = currency.combine_stacks(&counts);
    if total <= 0 {
        return Ok(());
    }
    let [num, num2, num3, num4] = counts;
    // The four bank icons: bank4 (4076) at (96, 50), bank3 (3813) and bank2 (346) at (80, 50), bank (87) at (70, 60); each
    // drawn at 0.65 of its size, centred (`Utils.CenteredRectangle`).
    for (item, shown, dx, dy) in [(4076, num4 > 0, 96.0f32, 50.0f32), (3813, num3 > 0, 80.0, 50.0), (346, num2 > 0, 80.0, 50.0), (87, num > 0, 70.0, 60.0)] {
        if shown {
            let tex = assets.get(&format!("Images/Item_{item}"));
            let size = [tex.size[0] as f32 * 0.65, tex.size[1] as f32 * 0.65];
            let r = centered_rect([shopx + dx, shopy + dy], size);
            batch.draw_rect(tex.id, tex.size, None, [r.x, r.y, r.width, r.height], WHITE)?;
        }
    }
    let white_mouse = color_mul(WHITE, mouse_text_colour as f32 / 255.0);
    draw_border_string_four_way(batch, fonts, FontId::MouseText, &u16s(label), shopx, shopy + 40.0, white_mouse, BLACK, [0.0, 0.0], 1.0)?;
    draw_savings_money(batch, assets, fonts, currency, label, shopx, shopy, total, horizontal, coins)
}

/// `CustomCurrencySingleCoin.DrawSavingsMoney` (the base currency draws nothing here): the coin at the savings place and its
/// count. Horizontal: after the label; vertical: under the icons, the count moves 6 left above 99.
#[allow(clippy::too_many_arguments)]
fn draw_savings_money(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, currency: &CustomCurrency, label: &str, shopx: f32, shopy: f32, total: i64, horizontal: bool, coins: &mut CoinSlotState) -> Result<(), UiError> {
    if currency.kind != CurrencyKind::SingleCoin {
        return Ok(());
    }
    let draw_scale = DEFENDER_MEDAL_DRAW_SCALE;
    let Some(&(coin, _)) = currency.value_per_unit.first() else {
        return Ok(());
    };
    // `CoinSlot.UpdateCustom(num, (int)totalCoins, out drawState)`.
    let st = coins.update_custom(coin, total as i32);
    let tex = assets.get(&format!("Images/Item_{coin}"));
    let origin = half_origin(tex.size);
    let total_text = total.to_string();
    let (white, black) = (WHITE, BLACK);
    if horizontal {
        let label_w = measure_mouse_text(fonts, label)[0];
        let pos = [shopx + label_w + 45.0, shopy + 50.0 - st.coin_y_offset];
        batch.draw(tex.id, tex.size, None, Dst::Pos(pos), white, 0.0, origin, [draw_scale; 2], 0, 0.0)?;
        draw_border_string_four_way(batch, fonts, FontId::ItemStack, &u16s(&total_text), pos[0] - 11.0, pos[1], white, black, [0.3, 0.3], 0.75 * st.stack_text_scale)?;
    } else {
        let shift = if total > 99 { -6.0f32 } else { 0.0 };
        let pos = [shopx + 11.0, shopy + 75.0 - st.coin_y_offset];
        batch.draw(tex.id, tex.size, None, Dst::Pos(pos), white, 0.0, origin, [draw_scale; 2], 0, 0.0)?;
        draw_border_string_four_way(batch, fonts, FontId::ItemStack, &u16s(&total_text), shopx + shift, shopy + 75.0, white, black, [0.3, 0.3], 0.75 * st.stack_text_scale)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_coins() -> CustomCurrency {
        let mut c = CustomCurrency::base(DEFAULT_CURRENCY_CAP);
        c.include(71, 1);
        c.include(72, 100);
        c.include(73, 10_000);
        c.include(74, 1_000_000);
        c
    }

    #[test]
    fn the_price_line_uses_the_truncated_colour() {
        let medal = CustomCurrency::single_coin(3817, 999);
        // 128 / 255: 240 -> 120 (0x78), 100 -> 50 (0x32), 120 -> 60 (0x3C).
        assert_eq!(price_text(&medal, 128, "Price:", "Defender Medals", 5).unwrap(), "[c/78323C:Price: 5 Defender Medals]");
        assert_eq!(price_text(&medal, 255, "Price:", "Defender Medals", 5).unwrap(), "[c/F06478:Price: 5 Defender Medals]");
        assert_eq!(price_text(&base_coins(), 255, "Price:", "x", 5), None);
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        for name in ["Images/Item_4076", "Images/Item_3813", "Images/Item_346", "Images/Item_87", "Images/Item_3817"] {
            a.add(name, 20, 20);
        }
        a
    }

    fn empty_fonts(a: &mut Assets) -> std::rc::Rc<TextFonts> {
        use std::collections::HashMap;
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

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).unwrap();
        b
    }

    fn textures(b: &UiBatch) -> Vec<Dst> {
        b.calls()
            .iter()
            .filter_map(|c| match c {
                trs_render::ui::UiCall::Texture { dst, .. } => Some(*dst),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_vertical_savings_draw_has_the_bank_icons_then_the_medal() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut coins = CoinSlotState::default();
        let mut b = begun();
        draw_savings(&mut b, &a, &fonts, &medal, [2, 0, 0, 1], "Savings", 100.0, 200.0, false, 255, &mut coins).unwrap();
        let dsts = textures(&b);
        // The void vault icon (bank4) and the piggy icon (bank), then the medal at (shopx + 11, shopy + 75 - offset).
        assert_eq!(dsts.len(), 3);
        let mut expect = coins.clone();
        let st = expect.update_custom(3817, 3);
        assert_eq!(dsts[2], Dst::Pos([111.0, 275.0 - st.coin_y_offset]));
        assert!(coins.custom.contains_key(&3817));
    }

    #[test]
    fn nothing_is_drawn_for_an_empty_savings() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let medal = CustomCurrency::single_coin(3817, 999);
        let mut coins = CoinSlotState::default();
        let mut b = begun();
        draw_savings(&mut b, &a, &fonts, &medal, [0, 0, 0, 0], "Savings", 0.0, 0.0, true, 255, &mut coins).unwrap();
        assert!(textures(&b).is_empty());
        assert!(coins.custom.is_empty());
    }

    #[test]
    fn the_base_savings_draw_has_no_coin() {
        let mut a = assets();
        let fonts = empty_fonts(&mut a);
        let mut coins = CoinSlotState::default();
        let mut b = begun();
        draw_savings(&mut b, &a, &fonts, &base_coins(), [1, 0, 0, 0], "Savings", 0.0, 0.0, true, 255, &mut coins).unwrap();
        assert_eq!(textures(&b).len(), 1);
        assert!(coins.custom.is_empty());
    }
}
