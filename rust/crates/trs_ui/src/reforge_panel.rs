//! Plan 71, 9e2 (part B): the reforge panel of the inventory (`Main.DrawInventory` 42446-42573, the `InReforgeMenu` block):
//! the price and its savings line, the reforge button (`Images/UI/Reforge_0` and `_1`, 30 by 30), its hover and scale, and the
//! click that asks the sim for kind 12 (`player.BuyItem(price)` and `ReforgeItemInReforgeSlot`, Main.cs 42552-42557).
//!
//! The click is an out event ([`ReforgeOut`]): `click` is set only for a click the managed gate accepts (`mouseLeftRelease && mouseLeft
//! && reforgeCooldown <= 0 && BuyItem(price)`); the caller passes whether the purse covers the price (`buy_affordable`). The
//! sender of kind 12 is `trs_client::senders::reforge_from_out`. The roll of the prefix and the reforge slot are the managed
//! side's (decisions 86-87, 90).
//!
//! Not drawn here (named gaps, plan 71 "9e2 status"): the savings line's coin pictures (`ItemSlot.DrawSavings`) and its
//! colour-coded text (`ChatManager.DrawColorCodedStringWithShadow`, the `[c/hex:n word]` tags), the reforge item slot
//! (`ItemSlot.Handle`/`Draw` of slot 5 at the panel origin), and the hover name text. The panel reports them as data
//! ([`ReforgeOut::savings`], `hover_text`, `hover_sound`) so the caller draws them.
//!
//! Vanilla coordinates are screen pixels (no UI scale): the panel origin is `(50, 270)`, the button centre `(120, 310)`.

use trs_render::ui::{Dst, UiBatch};

use crate::draw::Assets;
use crate::link_points::LinkPointOut;
use crate::slot::SlotDrawError;

/// `num53`, `num54`: the panel origin in screen pixels (Main.cs 42454-42455).
pub const PANEL_X: i32 = 50;
pub const PANEL_Y: i32 = 270;
/// The button centre is `(num53 + 70, num54 + 40)` (Main.cs 42531-42532).
pub const BUTTON_OFFSET: [i32; 2] = [70, 40];
/// The hover box is 15 pixels either side of the centre (Main.cs 42530: strict comparisons).
pub const HOVER_HALF: i32 = 15;
/// `reforgeScale` steps by 0.02 per frame, between 1 and 1 (it grows to 1 while hovered and falls back to 1 otherwise).
pub const SCALE_STEP: f32 = 0.02;
/// `Lang.inter[46]` is the savings label; `Lang.inter[19]` the hover name; `Lang.inter[20]` the text with no item. The caller
/// draws the words; the panel only reports which one applies.
pub const TEXT_NO_ITEM: u8 = 20;

/// The sound of the hover (`SoundEngine.PlaySound(12)`, Main.cs 42545) is the shared shop sound 12.
pub const HOVER_SOUND: i32 = 12;

/// The reforge button's state that lives across frames (`reforgeScale`, `mouseReforge`, `reforgeCooldown`, Main.cs fields).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReforgeState {
    pub scale: f32,
    pub mouse_reforge: bool,
    pub cooldown: i32,
}

impl Default for ReforgeState {
    fn default() -> Self {
        // `Main.reforgeScale` starts at 0.8 (Main.cs 68093).
        Self { scale: 0.8, mouse_reforge: false, cooldown: 0 }
    }
}

impl ReforgeState {
    /// The start of the menu block (Main.cs 42446-42462): hovered last frame grows the scale to 1; otherwise the cooldown is
    /// cleared and the scale falls to 1.
    pub fn step_scale(&mut self) {
        if self.mouse_reforge {
            if self.scale < 1.0 {
                self.scale += SCALE_STEP;
            }
        } else {
            self.cooldown = 0;
            if self.scale > 1.0 {
                self.scale -= SCALE_STEP;
            }
        }
    }
}

/// The price of the reforge (`num55`, Main.cs 42484-42491): `value * stack`, times 0.8 (double) with the discount, times
/// `PriceAdjustment` (float), then `/ 3`. Integer truncation as C#'s `(long)` casts.
pub fn reforge_price(value: i32, stack: i32, discount: bool, price_adjustment: f32) -> i64 {
    let mut n = value as i64 * stack as i64;
    if discount {
        n = (n as f64 * 0.8) as i64;
    }
    n = ((n as f32) * price_adjustment) as i64;
    n / 3
}

/// The savings line's coin counts (Main.cs 42493-42521): the price is shown at least 1 copper, split into platinum, gold,
/// silver and copper. The buy uses the unclamped price ([`reforge_price`]), so a 0 price is free and shows 1 copper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReforgeCoins {
    pub platinum: i64,
    pub gold: i64,
    pub silver: i64,
    pub copper: i64,
}

pub fn reforge_coins(price: i64) -> ReforgeCoins {
    let mut rest = price.max(1);
    let platinum = rest / 1_000_000;
    rest -= platinum * 1_000_000;
    let gold = rest / 10_000;
    rest -= gold * 10_000;
    let silver = rest / 100;
    rest -= silver * 100;
    ReforgeCoins { platinum, gold, silver, copper: rest }
}

/// What the caller gives the panel for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReforgeInput {
    /// `InReforgeMenu`: the block draws only then.
    pub in_menu: bool,
    /// The owner's four bank coin totals (piggy, safe, forge, void vault) for the savings line: the side block's, sent every tick
    /// (plan 72, 10a.6 follow-up item 3; `ItemSlot.DrawSavings` reads the same banks).
    pub savings_bank: [i64; 4],
    /// `chest != -1 || npcShop != 0 || talkNPC == -1 || InGuideCraftMenu`: the menu closes (the panel reports it).
    pub menu_must_close: bool,
    /// `Main.mouseX`, `mouseY` (screen pixels).
    pub mouse: [i32; 2],
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `mouseLeft`, `mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `reforgeItem.type > 0` and its `value` and `stack`.
    pub item_type: i32,
    pub item_value: i32,
    pub item_stack: i32,
    /// `LocalPlayer.discountAvailable` and `currentShoppingSettings.PriceAdjustment`.
    pub discount_available: bool,
    pub price_adjustment: f32,
    /// `LocalPlayer.BuyItem(price)` would succeed (the purse covers the price): a caller fact.
    pub buy_affordable: bool,
}

/// What one frame reports back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReforgeOut {
    /// The menu closes this frame (`InReforgeMenu = false`, `dropItemCheck`).
    pub close_menu: bool,
    /// The reforge item is set: the price and the savings are shown (else the no-item text, [`TEXT_NO_ITEM`]).
    pub has_item: bool,
    /// The price (`num55`, unclamped: the buy amount).
    pub price: i64,
    /// The savings line's coins (the display price, at least 1 copper).
    pub savings: ReforgeCoins,
    /// The mouse is on the button (the hover box, not ignored).
    pub hovered: bool,
    /// `hoverItemName = Lang.inter[19]` (the hover name is the reforge text).
    pub hover_text: bool,
    /// The hover sound plays this frame (the hover began: `!mouseReforge` before).
    pub hover_sound: bool,
    /// The click the managed gate accepts: send kind 12 with this price.
    pub click: bool,
    /// The button picture: 0 idle, 1 hovered (`TextureAssets.Reforge[..]`).
    pub button_frame: u8,
    /// The button's centre in screen pixels.
    pub button_centre: [i32; 2],
    /// `UILinkPointNavigator.SetPosition(304, centre + size / 4)` (Main.cs 42538), the link point of the reforge button
    /// (page 5, 9c5). Set when the button is drawn; the position is the C# argument (before `* Main.UIScale`).
    pub link_point: Option<LinkPointOut>,
}

/// The coin colours (`Colors.CoinPlatinum`, `CoinGold`, `CoinSilver`, `CoinCopper`, ID/Colors.cs 31-37), platinum first.
pub const COIN_COLOURS: [[u8; 3]; 4] = [[220, 220, 198], [224, 201, 92], [181, 192, 193], [246, 138, 96]];

/// `Colors.AlphaDarken(c).Hex3()` (Colors.cs 122-125, Utils.cs 2121-2124): each channel times `mouseTextColor / 255` (truncated to a
/// byte, the XNA `Color * float` conversion), then the lowercase six-digit hex.
pub fn alpha_darken_hex3(c: [u8; 3], mouse_text: u8) -> String {
    let scale = mouse_text as f32 / 255.0;
    let ch = |v: u8| ((v as f32) * scale) as u8;
    format!("{:02x}{:02x}{:02x}", ch(c[0]), ch(c[1]), ch(c[2]))
}

/// The reforge label (Main.cs 42447 and 42560): `Lang.inter[46] + ": "` with an item, `Lang.inter[20]` without one.
pub fn reforge_label(inter: &[String], has_item: bool) -> String {
    if has_item {
        format!("{}: ", inter[46])
    } else {
        inter[20].clone()
    }
}

/// The price's coloured text (Main.cs 42512-42525, `text2`): each nonzero coin as `[c/<hex>:<n> <name>] ` with the coin colour
/// alpha-darkened by `mouseTextColor` (names `Lang.inter[15]` to `[18]`, platinum to copper).
pub fn reforge_savings_text(inter: &[String], coins: ReforgeCoins, mouse_text: u8) -> String {
    let parts = [(coins.platinum, 0usize, 15usize), (coins.gold, 1, 16), (coins.silver, 2, 17), (coins.copper, 3, 18)];
    let mut text = String::new();
    for (n, colour, name) in parts {
        if n > 0 {
            text.push_str(&format!("[c/{}:{} {}] ", alpha_darken_hex3(COIN_COLOURS[colour], mouse_text), n, inter[name]));
        }
    }
    text
}

/// The mouse hover box of the button (`num63`, Main.cs 42529-42530): strict on all sides, 15 pixels from the centre.
fn button_hit(mouse: [i32; 2], centre: [i32; 2], ignore: bool) -> bool {
    !ignore && mouse[0] > centre[0] - HOVER_HALF && mouse[0] < centre[0] + HOVER_HALF && mouse[1] > centre[1] - HOVER_HALF && mouse[1] < centre[1] + HOVER_HALF
}

/// The link point of the reforge button (Main.cs 42537-42538): `SetPosition(304, (num61, num62) + Size / 4)`, the centre
/// of the draw plus a quarter of the texture size (the texture is `Images/UI/Reforge_0`, 30 by 30 in vanilla).
pub fn reforge_button_point(centre: [i32; 2], texture_size: [f32; 2]) -> LinkPointOut {
    LinkPointOut { id: 304, position: [centre[0] as f32 + texture_size[0] / 4.0, centre[1] as f32 + texture_size[1] / 4.0] }
}

/// The reforge panel for one frame: the scale step, the menu gate, the price, the hover and the click, and the button's draw.
/// Draws only the button sprite; see the module doc for the parts reported as data.
pub fn reforge_panel(batch: &mut UiBatch, assets: &Assets, state: &mut ReforgeState, input: &ReforgeInput) -> Result<ReforgeOut, SlotDrawError> {
    let mut out = ReforgeOut::default();
    if !input.in_menu {
        return Ok(out);
    }
    state.step_scale();
    if input.menu_must_close {
        out.close_menu = true;
        return Ok(out);
    }
    let centre = [PANEL_X + BUTTON_OFFSET[0], PANEL_Y + BUTTON_OFFSET[1]];
    out.button_centre = centre;
    if input.item_type > 0 {
        out.has_item = true;
        let price = reforge_price(input.item_value, input.item_stack, input.discount_available, input.price_adjustment);
        out.price = price;
        out.savings = reforge_coins(price);
        let hovered = button_hit(input.mouse, centre, input.ignore_mouse_interface);
        if hovered {
            out.hovered = true;
            out.hover_text = true;
            if !state.mouse_reforge {
                out.hover_sound = true;
            }
            state.mouse_reforge = true;
            // `mouseLeftRelease && mouseLeft && reforgeCooldown <= 0 && BuyItem(num55)`.
            if input.mouse_left_release && input.mouse_left && state.cooldown <= 0 && input.buy_affordable {
                out.click = true;
            }
        } else {
            state.mouse_reforge = false;
        }
    } else {
        // No item: no hammer (Main.cs 42472).
        return Ok(out);
    }
    out.button_frame = out.hovered as u8;
    // The button sprite, drawn at its centre with `reforgeScale` (origin at the middle of the 30 by 30 texture).
    let tex = assets.get(if out.hovered { "Images/UI/Reforge_1" } else { "Images/UI/Reforge_0" });
    let half = [tex.size[0] as f32 / 2.0, tex.size[1] as f32 / 2.0];
    out.link_point = Some(reforge_button_point(centre, [tex.size[0] as f32, tex.size[1] as f32]));
    batch.draw(
        tex.id,
        tex.size,
        None,
        Dst::Pos([centre[0] as f32, centre[1] as f32]),
        [255; 4],
        0.0,
        half,
        [state.scale, state.scale],
        0,
        0.0,
    )?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inter_for_tests() -> Vec<String> {
        let mut v: Vec<String> = (0..60).map(|i| format!("i{i}")).collect();
        v[15] = "Platinum".into();
        v[16] = "Gold".into();
        v[17] = "Silver".into();
        v[18] = "Copper".into();
        v[20] = "Place an item".into();
        v[46] = "Reforge".into();
        v
    }

    #[test]
    fn the_hex_darkens_each_coin_colour_by_the_mouse_text_value() {
        // 255: the colour is unchanged (220 = dc, 198 = c6).
        assert_eq!(alpha_darken_hex3(COIN_COLOURS[0], 255), "dcdcc6");
        // 128: 128 / 255 = 0.50196; 220 -> 110 (6e), 198 -> 99 (63), truncated.
        assert_eq!(alpha_darken_hex3(COIN_COLOURS[0], 128), "6e6e63");
        // 0: black.
        assert_eq!(alpha_darken_hex3(COIN_COLOURS[3], 0), "000000");
    }

    #[test]
    fn the_label_is_the_reforge_text_with_an_item_and_the_hint_without() {
        let inter = inter_for_tests();
        assert_eq!(reforge_label(&inter, true), "Reforge: ");
        assert_eq!(reforge_label(&inter, false), "Place an item");
    }

    #[test]
    fn the_price_text_lists_only_the_nonzero_coins_in_order() {
        let inter = inter_for_tests();
        // Gold 1, silver 2, copper 3 at full brightness: e0c95c (gold), b5c0c1 (silver), f68a60 (copper).
        let coins = ReforgeCoins { platinum: 0, gold: 1, silver: 2, copper: 3 };
        assert_eq!(reforge_savings_text(&inter, coins, 255), "[c/e0c95c:1 Gold] [c/b5c0c1:2 Silver] [c/f68a60:3 Copper] ");
        // Platinum only, at 0 brightness.
        let plat = ReforgeCoins { platinum: 5, gold: 0, silver: 0, copper: 0 };
        assert_eq!(reforge_savings_text(&inter, plat, 0), "[c/000000:5 Platinum] ");
    }

    #[test]
    fn the_button_point_is_the_centre_plus_a_quarter_of_the_texture() {
        // The panel's button centre (120, 310) and the 30 by 30 texture (Main.cs 42531-42538, the hand values).
        let p = reforge_button_point([120, 310], [30.0, 30.0]);
        assert_eq!(p, LinkPointOut { id: 304, position: [127.5, 317.5] });
        // At the UI scales 1.0, 1.5 and 2.0 the navigator stores the position times the scale (link_points.rs).
        assert_eq!(p.stored(1.5), [191.25, 476.25]);
        assert_eq!(p.stored(2.0), [255.0, 635.0]);
    }

    #[test]
    fn an_empty_slot_has_no_hammer_and_a_best_roll_holds_the_click() {
        let mut assets = Assets::new();
        assets.add("Images/UI/Reforge_0", 30, 30);
        assets.add("Images/UI/Reforge_1", 30, 30);
        let mut s = ReforgeState::default();
        let mut run = |s: &mut ReforgeState, item_type: i32| {
            let mut b = UiBatch::new();
            b.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).unwrap();
            let i = ReforgeInput { in_menu: true, mouse: [120, 310], mouse_left: true, mouse_left_release: true, item_type, item_value: 300, item_stack: 1, price_adjustment: 1.0, buy_affordable: true, ..ReforgeInput::default() };
            let out = reforge_panel(&mut b, &assets, s, &i).unwrap();
            (out.click, b.sprites().len())
        };
        assert_eq!(run(&mut s, 0), (false, 0));
        assert_eq!(run(&mut s, 53), (true, 1));
        s.cooldown = 60;
        assert_eq!(run(&mut s, 53), (false, 1));
        s.cooldown = 0;
        assert_eq!(run(&mut s, 53), (true, 1));
    }

    #[test]
    fn the_price_follows_vanilla_steps() {
        // 100 copper value, stack 1, no discount, adjustment 1: 100 / 3 = 33.
        assert_eq!(reforge_price(100, 1, false, 1.0), 33);
        // With the discount: 100 * 0.8 = 80, then 80 / 3 = 26.
        assert_eq!(reforge_price(100, 1, true, 1.0), 26);
        // Stack 5 at value 1000: 5000 * 0.8 = 4000, times 0.75 (float) = 3000, / 3 = 1000.
        assert_eq!(reforge_price(1000, 5, true, 0.75), 1000);
        // A zero value is free: the buy is 0 and the display is 1 copper.
        assert_eq!(reforge_price(0, 1, false, 1.0), 0);
        assert_eq!(reforge_coins(0), ReforgeCoins { platinum: 0, gold: 0, silver: 0, copper: 1 });
    }

    #[test]
    fn the_savings_split_into_coins() {
        // 1 platinum 2 gold 3 silver 4 copper = 1,020,304.
        assert_eq!(reforge_coins(1_020_304), ReforgeCoins { platinum: 1, gold: 2, silver: 3, copper: 4 });
        assert_eq!(reforge_coins(99), ReforgeCoins { platinum: 0, gold: 0, silver: 0, copper: 99 });
    }

    #[test]
    fn the_scale_grows_on_hover_and_resets_the_cooldown_otherwise() {
        let mut s = ReforgeState { scale: 1.0, mouse_reforge: true, cooldown: 30 };
        s.step_scale();
        assert_eq!(s.scale, 1.0, "no growth above 1");
        assert_eq!(s.cooldown, 30);
        s.mouse_reforge = false;
        s.scale = 1.1;
        s.step_scale();
        assert!((s.scale - 1.08).abs() < 1e-6);
        assert_eq!(s.cooldown, 0);
    }

    #[test]
    fn the_hover_box_is_strict_and_the_click_needs_every_gate() {
        let c = [120, 310];
        assert!(button_hit([105 + 1, 310], c, false));
        assert!(!button_hit([105, 310], c, false), "the box is strict");
        assert!(!button_hit([120, 310], c, true), "an ignored mouse does not hover");
    }
}
