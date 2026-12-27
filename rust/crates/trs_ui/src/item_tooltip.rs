//! The item tooltip shell (plan 70, 8e1c): vanilla's `MouseText_DrawItemTooltip` (Main.cs 20524-20650), `MouseText_DrawItemTooltip_AddShopLines`
//! (20651-20760) and `MouseText_DrawItemTooltip_GetItemNameColor` (20761-20834). Ported 1:1 on `trs_render::ui::UiBatch`, through `textdraw`.
//!
//! The lines are NOT built here: `GetLinesInfo` (20835-21568, 8e1d-f) fills a `TooltipLines` (line 0 is the item name; its colour comes
//! from `name_line`). This module adds the shop lines (`add_shop_lines`), measures the lines, places the box at the mouse position
//! (`TooltipIn::x`, `y`, the `X`/`Y` that `MouseTextInner` passes in), clamps it to the screen, draws the opaque background
//! (`Utils.DrawInvBG`, `draw_inv_bg`) and draws each line with the pulse (`mouseTextColor`) applied to its colour.
//!
//! Inputs: the shop price (`LocalPlayer.GetItemExpectedPrice`, the two prices, from the caller), the shop state (`npcShop`), the
//! sell-back amount (`shopSellbackHelper.GetAmount`), the item's stack and bulk estimate (`ItemSlot.EstimateDisplayStack`), the
//! language strings (`Lang.inter[15..18]`, `Lang.tip[49..51]`, resolved by the caller), the crafting flag (`NewCraftingUI.Visible`),
//! and the screen and colour values of `BoxEnv` and `TextInput` (`mouseTextColor`).
//!
//! Blocked (a port stop, before anything draws): the crafting tooltip
//! lines (`NewCraftingUI.AddTooltipLines`, 8d6), more than 30 lines (vanilla's buffer), and a text tag the chat parse cannot draw.
//! Not in this part: the knockback change of the hover item (the `kbGlove`, `kbBuff` and stealth scaling, Main.cs 20537-20553): the
//! caller gives the knockback that `GetLinesInfo` reads (8e1d). The item tooltip is reached from `MouseTextInner` only once 8e1d
//! fills the lines; until then `plain_box` still stops with `Blocked` for a hover item.

use trs_render::ui::{Dst, UiBatch, UiError};

use crate::chat::{self, Rgba};
use crate::draw::{color_mul, Assets};
use crate::mouse_text::{BoxEnv, MouseTextError};
use crate::textdraw::{self, draw_with_shadow, FontId, TextFonts, TextInput};

/// `toolTipDistance` (Main.cs 411): the box starts this far from the mouse position.
pub const TOOLTIP_DISTANCE: i32 = 6;
/// `_mouseTextTooltipLine_Text = new string[30]` (Main.cs 68186): the most lines a tooltip holds.
pub const LINE_CAP: usize = 30;

/// What a line is. `YoyoLogo` lines draw the One Drop logo (`TextureAssets.OneDropLogo`) with its outline in place of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Plain,
    Name,
    Shop,
    YoyoLogo,
}

/// One tooltip line, as `GetLinesInfo` and the shop lines leave it: its text, its colour before the pulse, and its kind.
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipLine {
    pub text: String,
    pub color: Rgba,
    pub kind: LineKind,
}

impl TooltipLine {
    /// A line in vanilla's default colour (`new Color(255, 255, 255)`, set for every line before `GetLinesInfo`).
    pub fn white(text: &str, kind: LineKind) -> Self {
        TooltipLine { text: text.to_string(), color: [255, 255, 255, 255], kind }
    }
}

/// The lines of one tooltip, in order (`mouseTextTooltipLine_Text` and `_Color` up to `numLines`). `GetLinesInfo` (8e1d-f) fills it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TooltipLines {
    pub lines: Vec<TooltipLine>,
}

/// `rare = hoverItem.rare; if (hoverItem.expert) rare = -12;` (Main.cs 20529-20532).
pub fn tooltip_rare(rare: i32, expert: bool) -> i32 {
    if expert {
        -12
    } else {
        rare
    }
}

/// `MouseText_DrawItemTooltip_GetItemNameColor` (Main.cs 20761-20834): the name's colour by rarity, then by difficulty (1 and 2
/// replace it). The alpha is 255. The rarity values are vanilla's; `-13` and `-12` read the client's pulse and disco values.
pub fn item_name_color(rare: i32, diff: u8, env: &BoxEnv) -> Rgba {
    let mut c: [u8; 3] = [255, 255, 255];
    match rare {
        -13 => c = [255, (env.master_color * 200f32) as u8, 0],
        -12 => c = [env.disco[0] as u8, env.disco[1] as u8, env.disco[2] as u8],
        -11 => c = [255, 175, 0],
        -1 => c = [130, 130, 130],
        1 => c = [150, 150, 255],
        2 => c = [150, 255, 150],
        3 => c = [255, 200, 150],
        4 => c = [255, 150, 150],
        5 => c = [255, 150, 255],
        6 => c = [210, 160, 255],
        7 => c = [150, 255, 10],
        8 => c = [255, 255, 10],
        9 => c = [5, 200, 255],
        10 => c = [255, 40, 100],
        r if r >= 11 => c = [180, 40, 255],
        _ => {}
    }
    match diff {
        1 => c = env.mc_color,
        2 => c = env.hc_color,
        _ => {}
    }
    [c[0], c[1], c[2], 255]
}

/// The name line of `GetLinesInfo`'s line 0: its text, and the colour the shell gives it (`item_name_color` of `tooltip_rare`).
pub fn name_line(text: &str, rare: i32, expert: bool, diff: u8, env: &BoxEnv) -> TooltipLine {
    TooltipLine { text: text.to_string(), color: item_name_color(tooltip_rare(rare, expert), diff, env), kind: LineKind::Name }
}

/// The shop inputs of `AddShopLines` (Main.cs 20651-20760): the shop state, the item, its expected prices (`GetItemExpectedPrice`),
/// the bulk estimate and the sell-back amount.
#[derive(Clone, Debug, PartialEq)]
pub struct ShopIn {
    /// `Main.npcShop` (0 for no shop).
    pub npc_shop: i32,
    /// `hoverItem.value` (a negative value is no price).
    pub value: i32,
    /// `hoverItem.type`.
    pub item_type: i32,
    /// `hoverItem.isAShopItem`.
    pub is_shop_item: bool,
    /// `hoverItem.buyOnce`.
    pub buy_once: bool,
    /// `hoverItem.buy` (the price is what the shop charges, not what it pays).
    pub buy: bool,
    /// `hoverItem.shopSpecialCurrency` (-1 for the coins).
    pub special_currency: i32,
    /// `hoverItem.stack`.
    pub stack: i32,
    /// `ItemSlot.EstimateDisplayStack(hoverItem)`.
    pub estimate_stack: i64,
    /// `calcForSelling` of `LocalPlayer.GetItemExpectedPrice`.
    pub sell_price: i64,
    /// `calcForBuying` of `LocalPlayer.GetItemExpectedPrice`.
    pub buy_price: i64,
    /// `shopSellbackHelper.GetAmount(hoverItem)`.
    pub sellback_amount: i32,
}

/// The shop's strings: `Lang.inter[15..18]` (platinum, gold, silver, copper) and `Lang.tip[49]`, `[50]`, `[51]`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShopText {
    pub units: [String; 4],
    /// `Lang.tip[49]`: the sell line's head.
    pub tip_sell: String,
    /// `Lang.tip[50]`: the buy line's head.
    pub tip_buy: String,
    /// `Lang.tip[51]`: the line for an item with no price (not the coin 3817).
    pub tip_none: String,
    /// `Currency.DefenderMedals_PriceText`: the only other currency's name.
    pub medals: String,
}

/// `MouseText_DrawItemTooltip_AddShopLines` (Main.cs 20651-20760): appends the price line (or the no-price line). The price
/// is split into platinum, gold, silver and copper; the colour is that of the largest coin shown.
pub fn add_shop_lines(lines: &mut TooltipLines, s: &ShopIn, t: &ShopText) -> Result<(), MouseTextError> {
    if s.npc_shop <= 0 || s.value < 0 || (71..=74).contains(&s.item_type) {
        return Ok(());
    }
    let num = if s.is_shop_item || s.buy_once { s.buy_price } else { s.sell_price };
    if s.special_currency != -1 {
        // `CustomCurrencySingleCoin.GetPriceText`, in the medals' colour (the pulse of the text is the draw's).
        let text = format!("{} {} {}", t.tip_buy, num * s.estimate_stack, t.medals);
        lines.lines.push(TooltipLine { text, color: [240, 100, 120, 255], kind: LineKind::Shop });
        return Ok(());
    }
    if num > 0 {
        let mut num6 = num * s.estimate_stack;
        if !s.buy {
            num6 = num / 5;
            if num6 < 1 {
                num6 = 1;
            }
            let num7 = num6;
            num6 *= s.stack as i64;
            if s.sellback_amount > 0 {
                num6 += (-num7 + s.buy_price) * (s.sellback_amount.min(s.stack) as i64);
            }
        }
        if num6 < 1 {
            num6 = 1;
        }
        let mut num2 = 0i64;
        let mut num3 = 0i64;
        let mut num4 = 0i64;
        let mut num5 = 0i64;
        if num6 >= 1_000_000 {
            num2 = num6 / 1_000_000;
            num6 -= num2 * 1_000_000;
        }
        if num6 >= 10_000 {
            num3 = num6 / 10_000;
            num6 -= num3 * 10_000;
        }
        if num6 >= 100 {
            num4 = num6 / 100;
            num6 -= num4 * 100;
        }
        if num6 >= 1 {
            num5 = num6;
        }
        let mut text = String::new();
        if num2 > 0 {
            text.push_str(&format!("{} {} ", num2, t.units[0]));
        }
        if num3 > 0 {
            text.push_str(&format!("{} {} ", num3, t.units[1]));
        }
        if num4 > 0 {
            text.push_str(&format!("{} {} ", num4, t.units[2]));
        }
        if num5 > 0 {
            text.push_str(&format!("{} {} ", num5, t.units[3]));
        }
        let head = if !s.buy { &t.tip_sell } else { &t.tip_buy };
        let color = if num2 > 0 {
            [220, 220, 198, 255]
        } else if num3 > 0 {
            [224, 201, 92, 255]
        } else if num4 > 0 {
            [181, 192, 193, 255]
        } else if num5 > 0 {
            [246, 138, 96, 255]
        } else {
            [255, 255, 255, 255]
        };
        lines.lines.push(TooltipLine { text: format!("{} {}", head, text), color, kind: LineKind::Shop });
    } else if s.item_type != 3817 {
        lines.lines.push(TooltipLine { text: t.tip_none.clone(), color: [120, 120, 120, 255], kind: LineKind::Shop });
    }
    Ok(())
}

/// The inputs of `MouseText_DrawItemTooltip` that come from the mouse and the state of the frame.
pub struct TooltipIn<'a> {
    /// `X` and `Y` as `MouseTextInner` passes them (the mouse position with its offsets), before `toolTipDistance`.
    pub x: i32,
    pub y: i32,
    /// `SettingsEnabled_OpaqueBoxBehindTooltips` (on by default, Main.cs 270).
    pub opaque_box: bool,
    /// `NewCraftingUI.Visible`: its lines are 8d6 (blocked when set).
    pub crafting_visible: bool,
    pub shop: &'a ShopIn,
    pub shop_text: &'a ShopText,
}

/// What the shell drew: the box position (after the clamp), the measured size (the widest line, the sum of the heights), the
/// background rectangle when the box is opaque, and each line's position, text and colour after the pulse.
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipDraw {
    pub pos: [i32; 2],
    pub size: [f32; 2],
    pub background: Option<[i32; 4]>,
    pub lines: Vec<([i32; 2], String, Rgba)>,
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `Utils.DrawInvBG(sb, rect, c)` (Utils.cs 2718-2741): a nine-slice of `Images/Inventory_Back13` at 10 px corners, the minimum size
/// 20 x 20.
pub fn draw_inv_bg(batch: &mut UiBatch, assets: &Assets, rect: [i32; 4], c: Rgba) -> Result<(), UiError> {
    let [x, y, mut w, mut h] = rect;
    if w < 20 {
        w = 20;
    }
    if h < 20 {
        h = 20;
    }
    let t = assets.get("Images/Inventory_Back13");
    let (tw, th) = (t.size[0] as i32, t.size[1] as i32);
    let draws: [([i32; 4], [i32; 4]); 9] = [
        ([x, y, 10, 10], [0, 0, 10, 10]),
        ([x + 10, y, w - 20, 10], [10, 0, 10, 10]),
        ([x + w - 10, y, 10, 10], [tw - 10, 0, 10, 10]),
        ([x, y + 10, 10, h - 20], [0, 10, 10, 10]),
        ([x + 10, y + 10, w - 20, h - 20], [10, 10, 10, 10]),
        ([x + w - 10, y + 10, 10, h - 20], [tw - 10, 10, 10, 10]),
        ([x, y + h - 10, 10, 10], [0, th - 10, 10, 10]),
        ([x + 10, y + h - 10, w - 20, 10], [10, th - 10, 10, 10]),
        ([x + w - 10, y + h - 10, 10, 10], [tw - 10, th - 10, 10, 10]),
    ];
    for (dst, src) in draws {
        batch.draw(t.id, t.size, Some(src), Dst::Rect(dst), c, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }
    Ok(())
}

/// `MouseText_DrawItemTooltip(info, rare, diff, X, Y)` after its `GetLinesInfo` (Main.cs 20524-20650): the shop lines, the
/// measure, the placement and clamp, the opaque background, then the lines with the pulse. `lines` is the output of `GetLinesInfo`
/// (line 0 the name, see `name_line`); the shop lines are appended to it, as vanilla does with `numLines`.
#[allow(clippy::too_many_arguments)]
pub fn draw_item_tooltip(
    batch: &mut UiBatch,
    assets: &Assets,
    fonts: &TextFonts,
    lines: &mut TooltipLines,
    env: &BoxEnv,
    input: &TextInput,
    t: &TooltipIn,
) -> Result<TooltipDraw, MouseTextError> {
    add_shop_lines(lines, t.shop, t.shop_text)?;
    if t.crafting_visible {
        return Err(MouseTextError::Blocked("the crafting tooltip lines (NewCraftingUI.AddTooltipLines, 8d6)"));
    }
    if lines.lines.len() > LINE_CAP {
        return Err(MouseTextError::Blocked("more than 30 tooltip lines (the vanilla buffer)"));
    }
    let font = fonts.font(FontId::MouseText);
    // `ChatManager.GetStringSize(font, line, One)` per line: the widest line and the sum of the heights (num3 is 0).
    let mut size = [0.0f32; 2];
    for l in &lines.lines {
        let s = chat::string_size_of_text(font, &units(&l.text), [1.0, 1.0], -1.0, fonts.break_most)
            .map_err(|_| MouseTextError::Blocked("a text tag the chat parse cannot draw yet"))?;
        if s[0] > size[0] {
            size[0] = s[0];
        }
        size[1] += s[1];
    }
    let mut x = t.x + TOOLTIP_DISTANCE;
    let mut y = t.y + TOOLTIP_DISTANCE;
    let mut num4 = 4i32;
    if t.opaque_box {
        x += 8;
        y += 2;
        num4 = 18;
    }
    // The clamp to the screen (`screenWidth`, `screenHeight`), with the margin num4.
    if x as f32 + size[0] + num4 as f32 > env.screen[0] as f32 {
        x = (env.screen[0] as f32 - size[0] - num4 as f32) as i32;
    }
    if y as f32 + size[1] + num4 as f32 > env.screen[1] as f32 {
        y = (env.screen[1] as f32 - size[1] - num4 as f32) as i32;
    }
    let background = if t.opaque_box {
        // Rectangle(X - 14, Y - 9, (int)zero.X + 28, (int)zero.Y + 9 + 4), Color(23, 25, 81, 255) * 0.925.
        let rect = [x - 14, y - 9, size[0] as i32 + 28, size[1] as i32 + 9 + 4];
        draw_inv_bg(batch, assets, rect, color_mul([23, 25, 81, 255], 0.925))?;
        Some(rect)
    } else {
        None
    };
    // Each colour times the pulse (`mouseTextColor / 255`), the alpha is the pulse.
    let p = input.pulse;
    let num2 = p as f32 / 255f32;
    let mut num7 = 0i32;
    let mut drawn = Vec::with_capacity(lines.lines.len());
    for line in &lines.lines {
        let c = line.color;
        let col: Rgba = [(c[0] as f32 * num2) as u8, (c[1] as f32 * num2) as u8, (c[2] as f32 * num2) as u8, p];
        let pos = [x, y + num7];
        if line.kind == LineKind::YoyoLogo {
            // The logo's outline: four black copies at -1 and +1 in x and y, then the logo in the pulse grey (Main.cs 20628-20641).
            let logo = assets.get("Images/OneDropLogo");
            let grey = [p, p, p, p];
            for m in 0..5 {
                let (dx, dy) = match m {
                    0 => (-1, 0),
                    1 => (1, 0),
                    2 => (0, -1),
                    3 => (0, 1),
                    _ => (0, 0),
                };
                let color = if m == 4 { grey } else { [0, 0, 0, 255] };
                batch.draw_at(logo.id, logo.size, None, [(x + dx) as f32, (y + num7 + dy) as f32], color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
            }
        } else {
            let text = units(&line.text);
            let inner = draw_with_shadow(batch, fonts, FontId::MouseText, &text, [pos[0] as f32, pos[1] as f32], col, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, input)?;
            if inner.is_err() {
                return Err(MouseTextError::Blocked("a text tag the chat parse cannot draw yet"));
            }
        }
        // `num7 += (int)(MeasureString(line).Y + num3)`: the plain measure, truncated per line.
        num7 += textdraw::measure(fonts, FontId::MouseText, &units(&line.text))[1] as i32;
        drawn.push((pos, line.text.clone(), col));
    }
    Ok(TooltipDraw { pos: [x, y], size, background, lines: drawn })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_text::{HC_COLOR, MC_COLOR};
    use crate::mouse_text::test_support::{assets, fonts};
    use trs_render::ui::UiCall;
    use trs_render::{Blend, SpriteSampler};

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

    fn text() -> ShopText {
        ShopText {
            units: ["Platinum".into(), "Gold".into(), "Silver".into(), "Copper".into()],
            tip_sell: "Sell:".into(),
            tip_buy: "Buy:".into(),
            tip_none: "No value".into(),
            medals: "medals".into(),
        }
    }

    /// A shop open (`npcShop` 2), an item worth `sell`/`buy` with stack 1 and no sell-back.
    fn shop(sell: i64, buy: i64) -> ShopIn {
        ShopIn {
            npc_shop: 2,
            value: 100,
            item_type: 1,
            is_shop_item: false,
            buy_once: false,
            buy: false,
            special_currency: -1,
            stack: 1,
            estimate_stack: 1,
            sell_price: sell,
            buy_price: buy,
            sellback_amount: 0,
        }
    }

    /// No shop open: the box tests need only their own lines.
    fn no_shop() -> ShopIn {
        let mut s = shop(0, 0);
        s.npc_shop = 0;
        s
    }

    fn shop_lines(s: &ShopIn) -> Vec<TooltipLine> {
        let mut l = TooltipLines::default();
        add_shop_lines(&mut l, s, &text()).unwrap();
        l.lines
    }

    // ----- name colour -----

    #[test]
    fn name_colour_follows_the_rarity_table() {
        assert_eq!(item_name_color(1, 0, &env()), [150, 150, 255, 255]);
        assert_eq!(item_name_color(0, 0, &env()), [255, 255, 255, 255]);
        assert_eq!(item_name_color(11, 0, &env()), [180, 40, 255, 255]);
        let mut e = env();
        e.master_color = 0.5;
        assert_eq!(item_name_color(-13, 0, &e), [255, 100, 0, 255]);
    }

    #[test]
    fn expert_items_take_the_disco_colour_and_difficulty_replaces_it() {
        assert_eq!(tooltip_rare(3, true), -12);
        assert_eq!(tooltip_rare(3, false), 3);
        let mut e = env();
        e.disco = [10, 20, 30];
        assert_eq!(item_name_color(tooltip_rare(3, true), 0, &e), [10, 20, 30, 255]);
        assert_eq!(item_name_color(3, 1, &env()), [255, 153, 0, 255]);
        assert_eq!(item_name_color(3, 2, &env()), [255, 38, 25, 255]);
    }

    // ----- shop lines -----

    #[test]
    fn no_shop_or_no_price_adds_nothing() {
        let mut s = shop(100, 100);
        s.npc_shop = 0;
        assert!(shop_lines(&s).is_empty());
        let mut s = shop(100, 100);
        s.value = -1;
        assert!(shop_lines(&s).is_empty());
        let mut s = shop(100, 100);
        s.item_type = 73;
        assert!(shop_lines(&s).is_empty(), "the coins (71 to 74) have no price line");
    }

    #[test]
    fn a_sell_price_is_split_into_coins_and_shows_the_largest_coin_colour() {
        // sell 100, stack 2: num6 = 100 / 5 = 20, then * 2 = 40 copper; the largest coin is copper: (246, 138, 96).
        let mut s = shop(100, 0);
        s.stack = 2;
        let l = shop_lines(&s);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].text, "Sell: 40 Copper ");
        assert_eq!(l[0].color, [246, 138, 96, 255]);
        assert_eq!(l[0].kind, LineKind::Shop);
    }

    #[test]
    fn a_buy_price_splits_into_silver_and_copper() {
        // is_shop_item: the buy price 150 copper = 1 silver and 50 copper, silver colour (181, 192, 193).
        let mut s = shop(0, 150);
        s.is_shop_item = true;
        s.buy = true;
        let l = shop_lines(&s);
        assert_eq!(l[0].text, "Buy: 1 Silver 50 Copper ");
        assert_eq!(l[0].color, [181, 192, 193, 255]);
    }

    #[test]
    fn sell_back_adds_the_buy_difference_up_to_the_stack() {
        // sell 100 stack 2: 20 * 2 = 40; sell-back 1 of the buy 200: (-20 + 200) * min(1, 2) = 180, total 220 = 2 silver 20 copper.
        let mut s = shop(100, 200);
        s.stack = 2;
        s.sellback_amount = 1;
        assert_eq!(shop_lines(&s)[0].text, "Sell: 2 Silver 20 Copper ");
    }

    #[test]
    fn an_item_with_no_price_gets_the_grey_line_except_the_coin_3817() {
        let s = shop(0, 0);
        let l = shop_lines(&s);
        assert_eq!(l, vec![TooltipLine { text: "No value".into(), color: [120, 120, 120, 255], kind: LineKind::Shop }]);
        let mut s3817 = shop(0, 0);
        s3817.item_type = 3817;
        assert!(shop_lines(&s3817).is_empty());
    }

    #[test]
    fn a_price_in_medals_names_them() {
        let mut s = shop(100, 100);
        s.special_currency = 4;
        let mut l = TooltipLines::default();
        add_shop_lines(&mut l, &s, &text()).unwrap();
        assert!(l.lines[0].text.ends_with("100 medals"), "{}", l.lines[0].text);
    }

    // ----- the box -----

    fn lines_of(v: &[(&str, LineKind)]) -> TooltipLines {
        TooltipLines { lines: v.iter().map(|(t, k)| TooltipLine::white(t, *k)).collect() }
    }

    fn draw(
        lines: &mut TooltipLines,
        x: i32,
        y: i32,
        opaque: bool,
        s: &ShopIn,
        pulse: u8,
    ) -> Result<(TooltipDraw, UiBatch), MouseTextError> {
        let a = {
            let mut a = assets();
            a.add("Images/Inventory_Back13", 52, 52);
            a.add("Images/OneDropLogo", 20, 20);
            a
        };
        let f = fonts(&mut { let mut b = assets(); b.add("Images/Inventory_Back13", 52, 52); b.add("Images/OneDropLogo", 20, 20); b });
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let t = text();
        let tin = TooltipIn { x, y, opaque_box: opaque, crafting_visible: false, shop: s, shop_text: &t };
        let d = draw_item_tooltip(&mut batch, &a, &f, lines, &env(), &input(pulse), &tin)?;
        Ok((d, batch))
    }

    fn width(text: &str) -> f32 {
        let a = assets();
        let f = fonts(&mut { a });
        textdraw::measure(&f, FontId::MouseText, &units(text))[0]
    }

    #[test]
    fn the_first_line_sits_six_pixels_from_the_box_position() {
        let mut l = lines_of(&[("Iron Broadsword", LineKind::Name)]);
        let (d, _) = draw(&mut l, 314, 214, false, &no_shop(), 255).unwrap();
        assert_eq!(d.pos, [320, 220]);
        assert_eq!(d.background, None);
        assert_eq!(d.lines[0].0, [320, 220]);
    }

    #[test]
    fn lines_step_down_by_the_plain_measure_height_truncated() {
        let mut l = lines_of(&[("abc", LineKind::Plain), ("de", LineKind::Plain)]);
        let (d, _) = draw(&mut l, 314, 214, false, &no_shop(), 255).unwrap();
        // The synthetic font's line height is 16: the second line is 16 px lower.
        assert_eq!(d.lines[1].0, [320, 236]);
    }

    #[test]
    fn the_opaque_box_moves_the_text_and_draws_its_background() {
        let mut l = lines_of(&[("abc", LineKind::Plain)]);
        let w = width("abc");
        let (d, _) = draw(&mut l, 314, 214, true, &no_shop(), 255).unwrap();
        // X + 6 + 8 and Y + 6 + 2; background at X - 14, Y - 9 with width zero.X + 28 and height zero.Y + 13.
        assert_eq!(d.pos, [328, 222]);
        assert_eq!(d.background, Some([314, 213, w as i32 + 28, 16 + 13]));
    }

    #[test]
    fn the_box_is_clamped_to_the_screen_with_its_margin() {
        let mut l = lines_of(&[("abcdef", LineKind::Plain)]);
        let w = width("abcdef");
        let (d, _) = draw(&mut l, 1270, 700, false, &no_shop(), 255).unwrap();
        // X = 1276 + w + 4 > 1280 and Y = 706 + 16 + 4 > 720: clamped to (1280 - w - 4) and (720 - 16 - 4).
        assert_eq!(d.pos, [(1280.0 - w - 4.0) as i32, 720 - 16 - 4]);
    }

    #[test]
    fn the_pulse_scales_the_line_colour_and_is_its_alpha() {
        let mut l = lines_of(&[("abc", LineKind::Plain)]);
        l.lines[0].color = [255, 153, 0, 255];
        // pulse 127: 255 * (127/255) = 127, 153 * 0.498 = 76.2 -> 76, 0; the alpha is the pulse.
        let (d, _) = draw(&mut l, 314, 214, false, &no_shop(), 127).unwrap();
        assert_eq!(d.lines[0].2, [127, 76, 0, 127]);
    }

    #[test]
    fn the_shop_line_is_appended_after_the_item_lines() {
        let mut l = lines_of(&[("Iron Broadsword", LineKind::Name)]);
        let mut s = shop(100, 0);
        s.stack = 2;
        let (d, _) = draw(&mut l, 314, 214, false, &s, 255).unwrap();
        assert_eq!(d.lines.len(), 2);
        assert_eq!(d.lines[1].1, "Sell: 40 Copper ");
        assert_eq!(d.lines[1].2, [246, 138, 96, 255]);
    }

    #[test]
    fn a_yoyo_logo_draws_its_outline_and_the_line_takes_its_place() {
        let mut l = lines_of(&[("Yoyo", LineKind::YoyoLogo)]);
        let (d, batch) = draw(&mut l, 314, 214, false, &no_shop(), 255).unwrap();
        assert_eq!(d.lines.len(), 1);
        // Five draws of the logo (the four outline copies and the logo), in order, at (320, 220) with the offsets.
        let pos: Vec<[f32; 2]> = batch
            .calls()
            .iter()
            .filter_map(|c| match c {
                UiCall::Texture { dst: Dst::Pos(p), .. } => Some(*p),
                _ => None,
            })
            .collect();
        assert_eq!(pos, vec![[319.0, 220.0], [321.0, 220.0], [320.0, 219.0], [320.0, 221.0], [320.0, 220.0]]);
    }

    #[test]
    fn crafting_lines_and_too_many_lines_are_blocked() {
        let mut l = lines_of(&[("abc", LineKind::Plain)]);
        let s = shop(0, 0);
        let t = text();
        let a = assets();
        let f = fonts(&mut { assets() });
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let tin = TooltipIn { x: 0, y: 0, opaque_box: false, crafting_visible: true, shop: &s, shop_text: &t };
        assert!(matches!(draw_item_tooltip(&mut batch, &a, &f, &mut l, &env(), &input(255), &tin), Err(MouseTextError::Blocked(m)) if m.contains("8d6")));
        let mut many = TooltipLines { lines: (0..31).map(|_| TooltipLine::white("x", LineKind::Plain)).collect() };
        let tin = TooltipIn { crafting_visible: false, ..tin };
        assert!(matches!(draw_item_tooltip(&mut batch, &a, &f, &mut many, &env(), &input(255), &tin), Err(MouseTextError::Blocked(m)) if m.contains("30")));
    }
}
