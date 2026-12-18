//! The achievement advisor (plan 70, 8g8g part 2: `UI/AchievementAdvisor.cs`, 239). It shows the first unfinished cards of a fixed
//! order as small icons: in the options panel (`DrawOptionsPanel`), and as one card (`DrawOneAchievement`) in the in-game
//! panel. A click on a card opens the achievements menu at that achievement (an out event, the host opens the menu).
//!
//! Caller inputs ([`AdvisorIn`] and the achievement list): the mouse and the buttons (`Main.MouseScreen`, `Main.mouseLeft`,
//! `Main.mouseLeftRelease`, `PlayerInput.IgnoreMouseInterface`), `WorldGen.crimson` and `Main.specialSeedWorld` (the world gates),
//! and `Main.OurFavoriteColor` (the hover border). The order of the cards is the vanilla `Initialize` list, below (their `order` is
//! 1, 2, ... in that list; vanilla's `OrderBy` result is discarded, so the list order stays).
//!
//! Client-kept state ([`AchievementAdvisor`]): the hovered card (`_hoveredCard`, cleared by `Update`) and the sound state of the
//! one-card draw (`Main.achievementAdvisorMouseOver`, a tick sound on the change). Out events ([`AdvisorOut`]): the mouse
//! interface, the open-at-achievement click, the options window close (`Main.ingameOptionsWindow = false`), the sound 12, and the
//! hover tooltip (the fake item of `DrawMouseHover`: the friendly name and the description key).
//!
//! Gaps: `Initialize` looks each card up with `Main.Achievements.GetAchievement(name)`; a name missing from the caller's list is
//! skipped (vanilla would throw). `Draw` and `CanDrawAboveCoins`'s gamepad part: the gamepad is step 9.

use trs_render::ui::{UiBatch, UiError};

use crate::achievement_data::{icon_frame, AchievementIn, FavoriteColor, LOCKED_OFFSET, WHITE};
use crate::achievement_item::AdvisorCard;
use crate::draw::Assets;
use crate::bestiary_options::Rgba;
use crate::link_points::LinkPointOut;

/// The inventory caller's values for the advisor's card and its link point (`Main.DrawInventory`, Main.cs 42300-42316). The caller
/// computes them in its slot loop (vanilla's locals), and passes them in: the card position and the link point come from them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdvisorSlotIn {
    /// `num41` = `screenWidth - 64 - 28` (Main.cs 42303).
    pub num41: i32,
    /// `num42` at the card call, after the `num35` add for slots above 2 (Main.cs 42305-42309).
    pub num42: i32,
    /// `inventoryScale` (0.85 as `DrawInventory` sets it, Main.cs 41904).
    pub inventory_scale: f32,
    /// `num39 == num38`: this row is the advisor's row (the caller's slot counter).
    pub is_advisor_row: bool,
    /// `_achievementAdvisor.CanDrawAboveCoins` (see [`can_draw_above_coins`]).
    pub can_draw_above_coins: bool,
}

/// The advisor card's position in the inventory: `(num41 - 10 - 47 - 47 - 14 - 14, num42 + 8)` (Main.cs 42314-42315), the argument
/// of `DrawOneAchievement` (large false) and the base of the link point.
pub fn inventory_card_position(input: &AdvisorSlotIn) -> [f32; 2] {
    [(input.num41 - 10 - 47 - 47 - 14 - 14) as f32, (input.num42 + 8) as f32]
}

/// Whether `DrawInventory` draws the inventory card and records its link point: the advisor's row, and no `CanDrawAboveCoins`
/// (Main.cs 42308).
pub fn draws_inventory_card(input: &AdvisorSlotIn) -> bool {
    input.is_advisor_row && !input.can_draw_above_coins
}

/// `UILinkPointNavigator.SetPosition(1570, card + Vector2(20f) * inventoryScale)` (Main.cs 42316), in the same gate as the card
/// draw. It is recorded whether or not the card has a card to show (`DrawOneAchievement` may draw nothing).
pub fn inventory_link_point(input: &AdvisorSlotIn) -> Option<LinkPointOut> {
    if !draws_inventory_card(input) {
        return None;
    }
    let p = inventory_card_position(input);
    let off = 20.0 * input.inventory_scale;
    Some(LinkPointOut { id: 1570, position: [p[0] + off, p[1] + off] })
}

/// `Initialize`'s card order (AchievementAdvisor.cs 201-236).
pub const ADVISOR_ORDER: [&str; 36] = [
    "TIMBER",
    "BENCHED",
    "OBTAIN_HAMMER",
    "NO_HOBO",
    "YOU_CAN_DO_IT",
    "OOO_SHINY",
    "HEAVY_METAL",
    "MATCHING_ATTIRE",
    "HEART_BREAKER",
    "I_AM_LOOT",
    "HOLD_ON_TIGHT",
    "STAR_POWER",
    "EYE_ON_YOU",
    "SMASHING_POPPET",
    "WHERES_MY_HONEY",
    "STING_OPERATION",
    "BONED",
    "DUNGEON_HEIST",
    "ITS_GETTING_HOT_IN_HERE",
    "MINER_FOR_FIRE",
    "STILL_HUNGRY",
    "ITS_HARD",
    "BEGONE_EVIL",
    "EXTRA_SHINY",
    "HEAD_IN_THE_CLOUDS",
    "BUCKETS_OF_BOLTS",
    "DRAX_ATTAX",
    "PHOTOSYNTHESIS",
    "GET_A_LIFE",
    "THE_GREAT_SOUTHERN_PLANTKILL",
    "TEMPLE_RAIDER",
    "LIHZAHRDIAN_IDOL",
    "ROBBING_THE_GRAVE",
    "OBSESSIVE_DEVOTION",
    "STAR_DESTROYER",
    "CHAMPION_OF_TERRARIA",
];

/// The advisor's per-frame inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdvisorIn {
    pub mouse: [f32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    pub ignore_mouse_interface: bool,
    /// `WorldGen.crimson`, `Main.specialSeedWorld`.
    pub crimson: bool,
    pub special_seed: bool,
    /// `Main.OurFavoriteColor`.
    pub favorite: FavoriteColor,
}

/// The out events of the advisor (the host performs them).
#[derive(Clone, Debug, PartialEq)]
pub enum AdvisorOut {
    /// `Main.LocalPlayer.mouseInterface = true` (a card under the mouse).
    MouseInterface,
    /// `IngameFancyUI.OpenAchievementsAndGoto(achievement)`.
    OpenAchievement { name: String },
    /// `Main.ingameOptionsWindow = false`.
    CloseIngameOptions,
    /// `SoundEngine.PlaySound(12)`.
    Sound(u32),
    /// `DrawMouseHover`: the fake item's name and tooltip key (`ItemTooltip.FromLanguageKey`).
    Tooltip { friendly_name: String, description_key: String },
}

/// The advisor's client-kept state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AchievementAdvisor {
    pub cards: Vec<AdvisorCard>,
    /// `_hoveredCard` (an index into `cards`).
    hovered: Option<usize>,
    /// `Main.achievementAdvisorMouseOver`.
    mouse_over_sound: bool,
}

/// `CanDrawAboveCoins`: a screen at least 1000 wide, no gamepad, and no Steam Deck.
pub fn can_draw_above_coins(screen_width: i32, using_gamepad: bool, steam_deck: bool) -> bool {
    if screen_width >= 1000 && !using_gamepad {
        return !steam_deck;
    }
    false
}

impl AchievementAdvisor {
    /// `Initialize`: the cards of the names the caller has (in the vanilla order), with their icon index.
    pub fn new(achievements: &[AchievementIn]) -> Self {
        let mut cards = Vec::new();
        let mut num = 1.0_f32;
        for name in ADVISOR_ORDER {
            if let Some(a) = achievements.iter().find(|a| a.name == name) {
                cards.push(AdvisorCard::new(name, num, a.icon_index));
            }
            num += 1.0;
        }
        AchievementAdvisor { cards, hovered: None, mouse_over_sound: false }
    }

    /// The hovered card's name, if any (for the host and the tests).
    pub fn hovered_name(&self) -> Option<&str> {
        self.hovered.map(|i| self.cards[i].name.as_str())
    }

    /// `Update()`: the hover is cleared each frame.
    pub fn update(&mut self) {
        self.hovered = None;
    }

    fn find<'a>(achievements: &'a [AchievementIn], name: &str) -> Option<&'a AchievementIn> {
        achievements.iter().find(|a| a.name == name)
    }

    /// `GetBestCards(amount)`: the first cards (in order) that are not completed and are achievable in the world.
    fn best_cards(&self, amount: usize, achievements: &[AchievementIn], input: &AdvisorIn) -> Vec<usize> {
        let mut list = Vec::new();
        for (i, card) in self.cards.iter().enumerate() {
            let completed = Self::find(achievements, &card.name).is_some_and(|a| a.completed);
            if !completed && card.is_achievable_in_world(input.crimson, input.special_seed) {
                list.push(i);
                if list.len() >= amount {
                    break;
                }
            }
        }
        list
    }

    /// `HasAvailableCardToDisplay`.
    pub fn has_available_card(&self, achievements: &[AchievementIn], crimson: bool, special_seed: bool) -> bool {
        self.cards.iter().any(|c| {
            c.is_achievable_in_world(crimson, special_seed) && !Self::find(achievements, &c.name).is_some_and(|a| a.completed)
        })
    }

    /// `DrawCard` (165): the hover test (`Between`, inclusive on both edges, and the mouse interface), the colours, the icon (the
    /// locked copy), the border and, when hovered, the favourite-coloured hover border. Returns whether the card is hovered.
    #[allow(clippy::too_many_arguments)]
    fn draw_card(
        batch: &mut UiBatch,
        assets: &Assets,
        card: &AdvisorCard,
        pos: [f32; 2],
        scale: f32,
        input: &AdvisorIn,
        outs: &mut Vec<AdvisorOut>,
    ) -> Result<bool, UiError> {
        let size = [64.0 * scale, 64.0 * scale];
        let m = input.mouse;
        let hovered = m[0] >= pos[0] && m[0] <= pos[0] + size[0] && m[1] >= pos[1] && m[1] <= pos[1] + size[1] && !input.ignore_mouse_interface;
        if hovered {
            outs.push(AdvisorOut::MouseInterface);
        }
        let color: Rgba = if hovered { WHITE } else { [220, 220, 220, 220] };
        let v = -4.0 * scale;
        let mut v2 = -8.0 * scale;
        let hover_name = if scale > 0.5 {
            v2 = -5.0 * scale;
            "Images/UI/Achievement_Borders_MouseHoverThin"
        } else {
            "Images/UI/Achievement_Borders_MouseHover"
        };
        let mut frame = icon_frame(card.achievement_index);
        frame[0] += LOCKED_OFFSET;
        let icons = assets.get("Images/UI/Achievements");
        batch.draw_at(icons.id, icons.size, Some(frame), pos, color, 0.0, [0.0, 0.0], [scale, scale], 0, 0.0)?;
        let border = assets.get("Images/UI/Achievement_Borders");
        batch.draw_at(border.id, border.size, None, [pos[0] + v, pos[1] + v], color, 0.0, [0.0, 0.0], [scale, scale], 0, 0.0)?;
        if hovered {
            let h = assets.get(hover_name);
            batch.draw_at(h.id, h.size, None, [pos[0] + v2, pos[1] + v2], input.favorite, 0.0, [0.0, 0.0], [scale, scale], 0, 0.0)?;
        }
        Ok(hovered)
    }

    /// `DrawOneAchievement(spriteBatch, position, large)` (AchievementAdvisor.cs 50-76).
    pub fn draw_one(
        &mut self,
        batch: &mut UiBatch,
        assets: &Assets,
        achievements: &[AchievementIn],
        pos: [f32; 2],
        large: bool,
        input: &AdvisorIn,
    ) -> Result<Vec<AdvisorOut>, UiError> {
        let mut outs = Vec::new();
        let best = self.best_cards(1, achievements, input);
        let Some(&first) = best.first() else {
            return Ok(outs);
        };
        let num = if large { 0.75 } else { 0.35 };
        self.hovered = None;
        let card = self.cards[first].clone();
        let hovered = Self::draw_card(batch, assets, &card, [pos[0] + 8.0 * num, pos[1] + 8.0 * num], num, input, &mut outs)?;
        if hovered {
            self.hovered = Some(first);
            if input.mouse_left && input.mouse_left_release {
                outs.push(AdvisorOut::CloseIngameOptions);
                outs.push(AdvisorOut::OpenAchievement { name: card.name.clone() });
                outs.push(AdvisorOut::Sound(12));
            }
        }
        // `Main.DoStatefulTickSound(ref achievementAdvisorMouseOver, hovered)`: a tick sound on the change to hovered.
        if self.mouse_over_sound != hovered {
            self.mouse_over_sound = hovered;
            if hovered {
                outs.push(AdvisorOut::Sound(12));
            }
        }
        Ok(outs)
    }

    /// `DrawOptionsPanel(left, right)` (AchievementAdvisor.cs 83-121): the first five cards at the left, the rest at the right, at
    /// half scale, each 42 px apart. Note vanilla's right offset: it keeps counting from index 5 (`42 * j`).
    pub fn draw_options_panel(
        &mut self,
        batch: &mut UiBatch,
        assets: &Assets,
        achievements: &[AchievementIn],
        left: [f32; 2],
        right: [f32; 2],
        input: &AdvisorIn,
    ) -> Result<Vec<AdvisorOut>, UiError> {
        let mut outs = Vec::new();
        let best = self.best_cards(10, achievements, input);
        self.hovered = None;
        let num = best.len().min(5);
        for (i, &c) in best.iter().enumerate().take(num) {
            let card = self.cards[c].clone();
            if Self::draw_card(batch, assets, &card, [left[0] + 42.0 * i as f32, left[1]], 0.5, input, &mut outs)? {
                self.hovered = Some(c);
            }
        }
        for (j, &c) in best.iter().enumerate().skip(5) {
            let card = self.cards[c].clone();
            if Self::draw_card(batch, assets, &card, [right[0] + 42.0 * j as f32, right[1]], 0.5, input, &mut outs)? {
                self.hovered = Some(c);
            }
        }
        if let Some(h) = self.hovered {
            let name = self.cards[h].name.clone();
            if Self::find(achievements, &name).is_some_and(|a| a.completed) {
                self.hovered = None;
            } else if input.mouse_left && input.mouse_left_release {
                outs.push(AdvisorOut::CloseIngameOptions);
                outs.push(AdvisorOut::OpenAchievement { name });
            }
        }
        Ok(outs)
    }

    /// `DrawMouseHover()`: the tooltip of the hovered card (the fake item's name and description key).
    pub fn draw_mouse_hover(&self, achievements: &[AchievementIn]) -> Vec<AdvisorOut> {
        match self.hovered.and_then(|h| Self::find(achievements, &self.cards[h].name)) {
            Some(a) => vec![AdvisorOut::Tooltip { friendly_name: a.friendly_name.clone(), description_key: a.description_key.clone() }],
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievement_data::Category;
    use trs_render::{Blend, SpriteSampler};

    fn ach(name: &str, id: i32, completed: bool) -> AchievementIn {
        AchievementIn {
            id,
            name: name.into(),
            friendly_name: format!("{name} friendly"),
            description: String::new(),
            description_key: format!("Key.{name}"),
            category: Category::Explorer,
            completed,
            icon_index: 0,
            tracker: None,
        }
    }

    fn all() -> Vec<AchievementIn> {
        ADVISOR_ORDER.iter().enumerate().map(|(i, n)| ach(n, i as i32, false)).collect()
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        for (n, w, h) in [
            ("Images/UI/Achievements", 1054, 1186),
            ("Images/UI/Achievement_Borders", 72, 72),
            ("Images/UI/Achievement_Borders_MouseHover", 44, 44),
            ("Images/UI/Achievement_Borders_MouseHoverThin", 44, 44),
        ] {
            a.add(n, w, h);
        }
        a
    }

    fn input(mouse: [f32; 2]) -> AdvisorIn {
        AdvisorIn { mouse, mouse_left: false, mouse_left_release: false, ignore_mouse_interface: false, crimson: false, special_seed: false, favorite: [1, 2, 3, 255] }
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    #[test]
    fn the_cards_follow_the_vanilla_order_and_skip_missing_names() {
        let mut list = all();
        list.retain(|a| a.name != "TIMBER");
        let adv = AchievementAdvisor::new(&list);
        assert_eq!(adv.cards.len(), 35);
        assert_eq!(adv.cards[0].name, "BENCHED");
        assert_eq!(adv.cards[0].order, 2.0);
    }

    #[test]
    fn the_world_gates_and_completion_pick_the_best_cards() {
        let mut list = all();
        let adv = AchievementAdvisor::new(&list);
        let inp = input([0.0, 0.0]);
        assert_eq!(adv.best_cards(1, &list, &inp).len(), 1);
        list[0].completed = true;
        let best = adv.best_cards(10, &list, &inp);
        assert_eq!(adv.cards[best[0]].name, "BENCHED");
        assert!(adv.has_available_card(&list, false, false));
        for a in list.iter_mut() {
            a.completed = true;
        }
        assert!(!adv.has_available_card(&list, false, false));
    }

    #[test]
    fn a_card_under_the_mouse_is_hovered_and_clicking_it_opens_the_achievement() {
        let list = all();
        let mut adv = AchievementAdvisor::new(&list);
        let mut b = begun();
        let a = assets();
        // Half scale at (100, 100): the card covers 32 px, the mouse at (110, 110) is inside.
        let mut inp = input([110.0, 110.0]);
        inp.mouse_left = true;
        inp.mouse_left_release = true;
        let outs = adv.draw_options_panel(&mut b, &a, &list, [100.0, 100.0], [300.0, 100.0], &inp).unwrap();
        assert!(outs.contains(&AdvisorOut::MouseInterface));
        assert!(outs.contains(&AdvisorOut::OpenAchievement { name: "TIMBER".into() }));
        assert!(outs.contains(&AdvisorOut::CloseIngameOptions));
        assert_eq!(adv.draw_mouse_hover(&list).len(), 1);
    }

    #[test]
    fn the_edge_of_a_card_counts_as_inside_and_the_ignore_flag_turns_hover_off() {
        let list = all();
        let mut adv = AchievementAdvisor::new(&list);
        let mut b = begun();
        let a = assets();
        let outs = adv.draw_options_panel(&mut b, &a, &list, [100.0, 100.0], [300.0, 100.0], &input([132.0, 132.0])).unwrap();
        assert!(outs.contains(&AdvisorOut::MouseInterface));
        let mut ignored = input([110.0, 110.0]);
        ignored.ignore_mouse_interface = true;
        let outs = adv.draw_options_panel(&mut b, &a, &list, [100.0, 100.0], [300.0, 100.0], &ignored).unwrap();
        assert!(!outs.contains(&AdvisorOut::MouseInterface));
    }

    #[test]
    fn the_one_card_plays_the_tick_once_when_the_hover_starts() {
        let list = all();
        let mut adv = AchievementAdvisor::new(&list);
        let mut b = begun();
        let a = assets();
        let inside = input([100.0, 100.0]);
        let first = adv.draw_one(&mut b, &a, &list, [90.0, 90.0], false, &inside).unwrap();
        assert!(first.contains(&AdvisorOut::Sound(12)));
        let again = adv.draw_one(&mut b, &a, &list, [90.0, 90.0], false, &inside).unwrap();
        assert!(!again.contains(&AdvisorOut::Sound(12)));
    }

    #[test]
    fn the_colour_gate_and_the_steam_deck_rule() {
        assert!(can_draw_above_coins(1000, false, false));
        assert!(!can_draw_above_coins(1000, false, true));
        assert!(!can_draw_above_coins(999, false, false));
        assert!(!can_draw_above_coins(1280, true, false));
    }

    /// The inventory row of the advisor at screen 1152 (num41 = 1060), num42 = 108, inventoryScale 0.85.
    fn slot(num41: i32, num42: i32, row: bool, above: bool) -> AdvisorSlotIn {
        AdvisorSlotIn { num41, num42, inventory_scale: 0.85, is_advisor_row: row, can_draw_above_coins: above }
    }

    #[test]
    fn the_card_position_and_the_link_point_are_the_hand_values() {
        // 1060 - 10 - 47 - 47 - 14 - 14 = 928; 108 + 8 = 116; the point adds 20 * 0.85 = 17 on each axis.
        let s = slot(1060, 108, true, false);
        assert_eq!(inventory_card_position(&s), [928.0, 116.0]);
        let p = inventory_link_point(&s).expect("the advisor row records 1570");
        assert_eq!(p.id, 1570);
        assert!((p.position[0] - 945.0).abs() < 1e-3 && (p.position[1] - 133.0).abs() < 1e-3, "{:?}", p.position);
    }

    #[test]
    fn the_link_point_stores_the_hand_values_at_three_ui_scales() {
        let p = inventory_link_point(&slot(1060, 108, true, false)).unwrap();
        for (ui, want) in [(1.0_f32, [945.0, 133.0]), (1.5, [1417.5, 199.5]), (2.0, [1890.0, 266.0])] {
            let got = p.stored(ui);
            assert!((got[0] - want[0]).abs() < 1e-2 && (got[1] - want[1]).abs() < 1e-2, "ui {ui}: {got:?}");
        }
    }

    #[test]
    fn the_position_follows_the_screen_width_not_the_ui_scale() {
        // Screen 1280: num41 = 1188, so x = 1056 and the point x = 1073.
        let p = inventory_link_point(&slot(1188, 108, true, false)).unwrap();
        assert!((p.position[0] - 1073.0).abs() < 1e-3 && (p.position[1] - 133.0).abs() < 1e-3);
    }

    #[test]
    fn other_rows_and_the_above_coins_layout_record_nothing() {
        assert_eq!(inventory_link_point(&slot(1060, 108, false, false)), None);
        assert_eq!(inventory_link_point(&slot(1060, 108, true, true)), None);
        assert!(!draws_inventory_card(&slot(1060, 108, true, true)));
    }

    #[test]
    fn the_record_stays_when_no_card_has_to_be_shown() {
        // `DrawOneAchievement` may draw nothing (every card done), but vanilla still sets the point.
        let list: Vec<AchievementIn> = ADVISOR_ORDER.iter().enumerate().map(|(i, n)| ach(n, i as i32, true)).collect();
        let adv = AchievementAdvisor::new(&list);
        assert!(!adv.has_available_card(&list, false, false));
        assert!(inventory_link_point(&slot(1060, 108, true, false)).is_some());
    }
}
