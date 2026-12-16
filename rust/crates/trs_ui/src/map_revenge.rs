//! The NPC revenge markers on the map (plan 70, part c of 8f2b/8f2f; decisions 6 and 118): `NPC.RevengeManager.DrawMapIcons`
//! (`GameContent/CoinLossRevengeSystem.cs` 506-520), `RevengeMarker.DrawMapIcon` (265-290) and `RevengeMarker.UseMouseOver`
//! (292-297), called from the three map passes (Main.cs 56798 and 56879 and 57106, and the hovers 56806, 56955 and 57178).
//!
//! The data is the v58 revenge list (`NPC.RevengeManager`'s markers in list order: `_location` and `_coinsValue`); the caller
//! gives it as [`RevengeIcon`]. Each marker is drawn as the coin of its value (`Coin[0..3]`, the frame 1 by 8 cell 0; origin at
//! its centre; the draw scale), NOT floored (vanilla does not floor a revenge marker, unlike the misc icons), and only when it is
//! inside the clip. A hover (the mouse inside the marker's box) keeps the last marker: the caller's hover index.
//!
//! The hover (`UseMouseOver`) clears the hover text (`""`, an out value: `None`) and draws the coins row at
//! `MouseScreen / drawScale + (-28, -28) + (4, 0)`. That row is `ItemSlot.DrawMoney(..., horizontal: true)`, which needs the fonts,
//! so it is an OUT value here ([`MoneyHover`]): the caller draws it with `npc_chat_buttons::draw_money_horizontal` (the
//! label is empty, so the row is the four coins with their counts). A named gap until the caller does.
//!
//! No write, no event: the markers are a view of the snapshot's list. No snapshot bump, input bit, CALL op or command kind.

use trs_render::ui::{UiBatch, UiError};

use crate::coin::COIN_TEXTURES;
use crate::draw::Assets;
use crate::map_icons::{centred_hit, IconPlace};
use crate::map_overlay::{frame_rect, WHITE};

/// One revenge marker of the v58 list: `_location` (world pixels) and `_coinsValue` (copper).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevengeIcon {
    pub location: [f32; 2],
    pub coins: i32,
}

/// The coin texture of a marker (`DrawMapIcon`): under 100 copper `Coin[0]`, under 10000 `Coin[1]`, at or above 1000000 `Coin[3]`,
/// else `Coin[2]`.
pub fn coin_texture(coins: i32) -> &'static str {
    let index = if coins < 100 {
        0
    } else if coins < 10000 {
        1
    } else if coins >= 1000000 {
        3
    } else {
        2
    };
    COIN_TEXTURES[index].0
}

/// `Utils.CoinsSplit` (Utils.cs 1083-1095): `[copper, silver, gold, platinum]`, each of the value's count in its unit (100 coppers
/// to a silver, 100 silver to a gold, 100 gold to a platinum). The shop's coin row reads the platinum first (`split[3]`).
pub fn coins_split(count: i64) -> [i32; 4] {
    let mut out = [0i32; 4];
    let mut num = 0i64;
    let mut num2 = 1_000_000i64;
    for i in (0..4).rev() {
        out[i] = ((count - num) / num2) as i32;
        num += out[i] as i64 * num2;
        num2 /= 100;
    }
    out
}

/// The hover's coins row: where the row is drawn (the top left of the first coin, as `DrawMoney` reads it) and its split.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoneyHover {
    pub position: [f32; 2],
    pub split: [i32; 4],
}

/// `RevengeMarker.UseMouseOver` (292-297): the coins row at `MouseScreen / drawScale + (-28, -28) + (4, 0)` (the adds in vanilla's
/// order), for the hovered marker. The hover text is cleared by the caller (`None`).
pub fn revenge_mouse_over(icon: &RevengeIcon, mouse: [f32; 2], draw_scale: f32) -> MoneyHover {
    let x = (mouse[0] / draw_scale + -28.0) + 4.0;
    let y = mouse[1] / draw_scale + -28.0;
    MoneyHover { position: [x, y], split: coins_split(icon.coins as i64) }
}

/// `NPC.RevengeManager.DrawMapIcons` (506-520): every marker of the list, in order, drawn at its map position (not floored) with
/// the coin of its value, at the draw scale and the frame's centre. Returns the index of the last marker under the mouse (vanilla
/// keeps the last hit). A marker outside the clip is not drawn and not hovered.
pub fn draw_revenge_markers(batch: &mut UiBatch, assets: &Assets, icons: &[RevengeIcon], place: &IconPlace) -> Result<Option<usize>, UiError> {
    let mut hovered = None;
    for (j, m) in icons.iter().enumerate() {
        let vec = place.map_point(m.location);
        if !place.inside(vec) {
            continue;
        }
        let tex = assets.get(coin_texture(m.coins));
        let src = frame_rect(tex.size, 1, 8, 0, 0);
        let (w, h) = (src[2] as f32, src[3] as f32);
        batch.draw_at(tex.id, tex.size, Some(src), vec, WHITE, 0.0, [w / 2.0, h / 2.0], [place.draw_scale, place.draw_scale], 0, 0.0)?;
        if centred_hit(vec, [w * place.draw_scale, h * place.draw_scale], place.mouse) {
            hovered = Some(j);
        }
    }
    Ok(hovered)
}

/// The hover's out values for the caller: `Some(MoneyHover)` for the hovered marker (the caller also clears the hover text), `None`
/// when no marker is hovered. `draw_scale` is the pass's (`num79`, `num39`, or 1 on the minimap, vanilla's default).
pub fn revenge_hover_out(icons: &[RevengeIcon], hovered: Option<usize>, mouse: [f32; 2], draw_scale: f32) -> Option<MoneyHover> {
    hovered.and_then(|j| icons.get(j)).map(|m| revenge_mouse_over(m, mouse, draw_scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coin::add_coin_textures;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = Assets::new();
        add_coin_textures(&mut a);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn place(rect: Option<[i32; 4]>, mouse: [f32; 2]) -> IconPlace {
        IconPlace { top_left: [0.0, 0.0], offset: [0.0, 0.0], map_scale: 1.0, draw_scale: 1.0, rect, mouse }
    }

    #[test]
    fn coin_texture_follows_the_value_thresholds() {
        assert_eq!(coin_texture(99), "Images/Coin_0");
        assert_eq!(coin_texture(100), "Images/Coin_1");
        assert_eq!(coin_texture(9999), "Images/Coin_1");
        assert_eq!(coin_texture(10000), "Images/Coin_2");
        assert_eq!(coin_texture(999_999), "Images/Coin_2");
        assert_eq!(coin_texture(1_000_000), "Images/Coin_3");
    }

    #[test]
    fn coins_split_gives_copper_first() {
        // 1,234,567 copper: 1 platinum, 23 gold, 45 silver, 67 copper.
        assert_eq!(coins_split(1_234_567), [67, 45, 23, 1]);
        assert_eq!(coins_split(0), [0, 0, 0, 0]);
    }

    #[test]
    fn a_marker_is_drawn_at_its_position_as_its_coin_frame_and_not_floored() {
        // (160, 160) is (10, 10); Coin_0 is 12 by 112, its frame 12 by 14 (origin 6, 7).
        let a = assets();
        let icons = [RevengeIcon { location: [160.0, 168.0], coins: 50 }];
        let mut b = begun();
        let hit = draw_revenge_markers(&mut b, &a, &icons, &place(None, [-500.0, -500.0])).unwrap();
        assert_eq!(hit, None);
        assert_eq!(b.sprites().len(), 1);
        assert_eq!(b.sprites()[0].dst, [10.0, 10.5, 12.0, 14.0], "y 168 / 16 = 10.5 is not floored");
        assert_eq!(b.sprites()[0].origin, [6.0, 7.0]);
    }

    #[test]
    fn the_clip_culls_and_the_hover_box_is_half_open() {
        let a = assets();
        let icons = [RevengeIcon { location: [160.0, 160.0], coins: 50 }];
        // The box at (10, 10) is 4 to 15 by 3 to 16 (Rectangle.Contains, the frame 12 by 14 from the centre).
        let mut b = begun();
        let hit = draw_revenge_markers(&mut b, &a, &icons, &place(None, [10.0, 10.0])).unwrap();
        assert_eq!(hit, Some(0));
        let mut b2 = begun();
        let miss = draw_revenge_markers(&mut b2, &a, &icons, &place(None, [16.5, 10.0])).unwrap();
        assert_eq!(miss, None, "x 16 is past the box");
        let mut b3 = begun();
        let culled = draw_revenge_markers(&mut b3, &a, &icons, &place(Some([0, 0, 5, 5]), [10.0, 10.0])).unwrap();
        assert_eq!(culled, None);
        assert_eq!(b3.sprites().len(), 0, "outside the clip: not drawn");
    }

    #[test]
    fn the_last_marker_under_the_mouse_wins() {
        let a = assets();
        let icons = [RevengeIcon { location: [160.0, 160.0], coins: 50 }, RevengeIcon { location: [160.0, 160.0], coins: 500 }];
        let mut b = begun();
        let hit = draw_revenge_markers(&mut b, &a, &icons, &place(None, [10.0, 10.0])).unwrap();
        assert_eq!(hit, Some(1));
        assert_eq!(b.sprites().len(), 2, "both are drawn");
    }

    #[test]
    fn the_hover_gives_the_coins_row_at_the_mouse_offset_by_the_vanilla_adds() {
        let icon = RevengeIcon { location: [0.0, 0.0], coins: 1_234_567 };
        let h = revenge_mouse_over(&icon, [100.0, 100.0], 1.0);
        assert_eq!(h.position, [76.0, 72.0], "100 - 28 + 4 and 100 - 28");
        assert_eq!(h.split, [67, 45, 23, 1]);
        let h2 = revenge_mouse_over(&icon, [100.0, 100.0], 2.0);
        assert_eq!(h2.position, [26.0, 22.0], "the mouse is divided by the draw scale first");
        assert_eq!(revenge_hover_out(&[icon], None, [0.0, 0.0], 1.0), None);
        assert_eq!(revenge_hover_out(&[icon], Some(0), [100.0, 100.0], 1.0), Some(h));
    }
}
