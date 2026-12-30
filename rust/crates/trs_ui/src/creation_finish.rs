//! The character creation screen's randomize, naming and create (plan 70, 8g2h: `UICharacterCreation.cs` 1546-1798:
//! `Click_RandomizePlayer`, `Click_Naming`, `Click_NamingAndCreating`, `OnFinishedNaming`, `OnCanceledNaming`,
//! `OnFinishedNamingAndCreating`, `FinishCreatingCharacter`, `SetupPlayerStatsAndInventoryBasedOnDifficulty`,
//! `Click_RandomizeSingleColor`, `GetRandomColorVector`; `GetHexColor` is in `creation_actions.rs`, where the pastes use it).
//!
//! The name: vanilla opens `UIVirtualKeyboard` (dropped, decision 127). Here the press emits [`CreationOut::EditName`] and the
//! caller's text box answers with [`CharCreationScreen::finish_naming`] or [`CharCreationScreen::cancel_naming`]. The keyboard's
//! limit (`maxLength` 20, `MAX_NAME_LENGTH`) is applied to the caller's text before the trim.
//!
//! The create: vanilla's `PlayerFileData.CreateAndSave`, `Main.LoadPlayers()` and `menuMode = 1` are the host's (decision 128):
//! one [`CreationOut::Create`] with the player and its [`StartingKit`] (the item defaults and prefix rolls, the creative power
//! reset and `savedPerPlayerFieldsThatArentInThePlayerClass` are the host's when it builds the `Player`).
//!
//! The random draws are the caller's presentation stream ([`CreationRandom`], the 2026-12-09 rule), in vanilla's order. Vanilla's
//! character creation has no random name (the random name button is the world creation's, 8g3).

use crate::character_creation::{ArmorAssignments, CharCreationScreen, CreationOut, CreationRandom, KitItem, StartingKit, WriteCause};
use crate::creation_cloth::VALID_CLOTH_STYLES;
use crate::creation_info::scaled_hsl_to_rgb;
use crate::input::{MouseEvent, MouseKind};
use crate::widgets;

/// `MAX_NAME_LENGTH` (C# 142; the keyboard's default `maxLength`).
pub const MAX_NAME_LENGTH: usize = 20;

/// The hair styles `Click_RandomizePlayer` makes female (`switch (player.hair + 1)`, C# 1595-1663).
pub const FEMALE_HAIR_PLUS_ONE: [i32; 68] = [
    5, 6, 7, 10, 12, 19, 22, 23, 26, 27, 30, 33, 34, 35, 37, 38, 39, 40, 41, 44, 45, 46, 47, 48, 49, 51, 56, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 79,
    80, 81, 82, 84, 85, 86, 87, 88, 90, 91, 92, 93, 95, 96, 98, 100, 102, 104, 107, 108, 113, 124, 126, 133, 134, 135, 144, 146, 147, 163,
];

/// `GetRandomColorVector` (C# 1795-1798): three `NextFloat`s.
pub fn random_color_vector(rng: &mut dyn CreationRandom) -> [f32; 3] {
    let x = rng.next_float();
    let y = rng.next_float();
    let z = rng.next_float();
    [x, y, z]
}

/// `SetupPlayerStatsAndInventoryBasedOnDifficulty`'s items and stats (C# 1714-1765).
pub fn starting_kit(difficulty: u8, name: &str, collectors_edition: bool) -> StartingKit {
    let mut inv = Vec::new();
    let mut num = 0usize;
    let mut push = |item: i32, random_prefix: bool, stack: Option<i32>, inv: &mut Vec<KitItem>| {
        inv.push(KitItem { slot: num, item, random_prefix, stack });
        num += 1;
    };
    let mut kit = StartingKit { life_and_mana: None, inventory: Vec::new(), armor3: None, misc3: None, buff: None };
    if difficulty == 3 {
        kit.life_and_mana = Some((100, 20));
        for item in [6, 1, 10, 7, 4281] {
            push(item, true, None, &mut inv);
        }
        push(8, false, Some(100), &mut inv);
        push(965, false, Some(100), &mut inv);
        push(50, false, None, &mut inv);
        push(84, false, None, &mut inv);
        kit.armor3 = Some(4978);
        let text = name.to_lowercase();
        if text == "wolf pet" || text == "wolfpet" {
            kit.misc3 = Some(5130);
        }
        kit.buff = Some((216, 3600));
    } else {
        for item in [3507, 3509, 3506] {
            push(item, true, None, &mut inv);
        }
    }
    if collectors_edition {
        push(603, false, None, &mut inv);
    }
    kit.inventory = inv;
    kit
}

impl CharCreationScreen {
    /// `Click_RandomizePlayer` (C# 1546-1666).
    pub(crate) fn click_randomize_player(&mut self, rng: &mut dyn CreationRandom) {
        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
        if !self.hairstyles.is_empty() {
            let index = rng.next_max(self.hairstyles.len() as i32);
            self.player.hair = self.hairstyles[index as usize];
        }
        self.state.last_selected_hairstyle = Some(self.player.hair);
        let p = &mut self.player;
        let rgb = |v: [f32; 3]| scaled_hsl_to_rgb(v[0], v[1], v[2]);
        p.eye_color = rgb(random_color_vector(rng));
        while p.eye_color[0] as i32 + p.eye_color[1] as i32 + p.eye_color[2] as i32 > 300 {
            p.eye_color = rgb(random_color_vector(rng));
        }
        let mut num = rng.next_range(60, 120) as f32 * 0.01;
        if num > 1.0 {
            num = 1.0;
        }
        p.skin_color[0] = (rng.next_range(240, 255) as f32 * num) as u8;
        p.skin_color[1] = (rng.next_range(110, 140) as f32 * num) as u8;
        p.skin_color[2] = (rng.next_range(75, 110) as f32 * num) as u8;
        p.hair_color = rgb(random_color_vector(rng));
        p.shirt_color = rgb(random_color_vector(rng));
        p.under_shirt_color = rgb(random_color_vector(rng));
        p.pants_color = rgb(random_color_vector(rng));
        p.shoe_color = rgb(random_color_vector(rng));
        p.skin_variant = VALID_CLOTH_STYLES[rng.next_max(VALID_CLOTH_STYLES.len() as i32) as usize];
        p.voice_variant = if p.male() { 1 } else { 2 };
        if rng.next_max(2) == 0 {
            p.voice_variant = 3;
        }
        let female = FEMALE_HAIR_PLUS_ONE.contains(&(p.hair + 1));
        p.set_male(!female);
        self.state.male_armor = ArmorAssignments::default();
        self.state.female_armor = ArmorAssignments::default();
        self.click_char_cloth_style(None);
        self.update_selected_gender();
        self.update_color_pickers();
        self.out.push(CreationOut::Appearance { cause: WriteCause::Randomized, player: self.player.clone() });
    }

    /// `Click_RandomizeSingleColor` (C# 1785-1793).
    pub(crate) fn click_randomize_single_color(&mut self, rng: &mut dyn CreationRandom) {
        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
        let v = random_color_vector(rng);
        let c = scaled_hsl_to_rgb(v[0], v[1], v[2]);
        self.apply_pending_color(c);
        self.state.current_hsl = v;
        self.update_hex_text(c);
        self.update_color_pickers();
        self.out.push(CreationOut::Appearance { cause: WriteCause::ColorRandomized, player: self.player.clone() });
    }

    /// `Click_Naming` (C# 1668-1675): the sound, the name cleared, the text box asked for.
    pub(crate) fn click_naming(&mut self) {
        self.ui.tree.sounds.push(10);
        self.player.name.clear();
        self.state.naming_and_create = Some(false);
        self.out.push(CreationOut::EditName { and_create: false });
    }

    /// `Click_NamingAndCreating` (C# 1677-1691): without a name, the text box first; otherwise the create.
    pub(crate) fn click_naming_and_creating(&mut self) {
        self.ui.tree.sounds.push(10);
        if self.player.name.is_empty() {
            self.player.name.clear();
            self.state.naming_and_create = Some(true);
            self.out.push(CreationOut::EditName { and_create: true });
        } else {
            self.finish_creating_character();
        }
    }

    /// The caller's text box submitted (`OnFinishedNaming`, `OnFinishedNamingAndCreating`, C# 1693-1710): the name (the first
    /// 20 UTF-16 units, trimmed), the name row, the write; the create follows when the create button asked. Nothing when no
    /// naming is open.
    pub fn finish_naming(&mut self, text: &str) -> Vec<CreationOut> {
        let Some(and_create) = self.state.naming_and_create.take() else { return Vec::new() };
        let limited = crate::text::trim_user_string(text, MAX_NAME_LENGTH);
        self.player.name = limited.trim().to_string();
        let id = self.info.name;
        let name = self.player.name.clone();
        crate::creation_buttons::name_button_set_contents(&mut self.ui.tree, id, Some(&name));
        // `SetState` came before it (`_isStateDirty`): the page is laid out again at the next draw, and the name stands beside its title.
        self.ui.tree.recalculate(id);
        self.out.push(CreationOut::Appearance { cause: WriteCause::NameSet, player: self.player.clone() });
        if and_create {
            self.finish_creating_character();
        }
        std::mem::take(&mut self.out)
    }

    /// `OnCanceledNaming` (C# 1700-1703): the screen comes back; the cleared name stays cleared.
    pub fn cancel_naming(&mut self) {
        self.state.naming_and_create = None;
    }

    /// `FinishCreatingCharacter` (C# 1712-1719): the hair auto-assigned, the preview armour cleared, the create with the kit.
    pub(crate) fn finish_creating_character(&mut self) {
        self.try_auto_assigning_hair();
        self.state.male_armor = ArmorAssignments::default();
        self.state.female_armor = ArmorAssignments::default();
        let kit = starting_kit(self.player.difficulty, &self.player.name, self.collectors_edition);
        self.out.push(CreationOut::Create { player: self.player.clone(), kit });
    }

    /// The handlers of 8g2h: the name row, the create button (via `handle_actions`), the two randomize buttons.
    pub(crate) fn handle_finish(&mut self, ev: &MouseEvent, rng: &mut dyn CreationRandom) -> bool {
        if ev.kind != MouseKind::LeftDown {
            return false;
        }
        let l = ev.listening;
        if l == self.info.name {
            self.click_naming();
        } else if l == self.cloth.randomize_player {
            self.click_randomize_player(rng);
        } else if l == self.hsl.random_color {
            self.click_randomize_single_color(rng);
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::character_creation::test_support::*;
    use crate::character_creation::*;
    use crate::creation_finish::*;
    use crate::input::MouseKind::*;

    #[test]
    fn the_kit_per_difficulty() {
        let ids = |k: &StartingKit| k.inventory.iter().map(|i| i.item).collect::<Vec<_>>();
        for d in 0..3u8 {
            let k = starting_kit(d, "Ann", false);
            assert_eq!(ids(&k), vec![3507, 3509, 3506]);
            assert!(k.inventory.iter().all(|i| i.random_prefix));
            assert_eq!((k.life_and_mana, k.armor3, k.buff), (None, None, None));
        }
        let c = starting_kit(3, "Wolf Pet", true);
        assert_eq!(ids(&c), vec![6, 1, 10, 7, 4281, 8, 965, 50, 84, 603]);
        assert_eq!(c.inventory[5].stack, Some(100));
        assert_eq!(c.inventory[9].slot, 9);
        assert_eq!((c.life_and_mana, c.armor3, c.misc3, c.buff), (Some((100, 20)), Some(4978), Some(5130), Some((216, 3600))));
        assert_eq!(starting_kit(3, "wolf", false).misc3, None);
        assert_eq!(starting_kit(1, "x", true).inventory[3], KitItem { slot: 3, item: 603, random_prefix: false, stack: None });
    }

    #[test]
    fn create_without_a_name_asks_for_it_then_creates() {
        let mut s = screen();
        let create = s.back_create.create;
        assert_eq!(fire(&mut s, ev(LeftDown, create, create), "", &mut rng()), vec![CreationOut::EditName { and_create: true }]);
        // The 20-unit limit counts the leading spaces (the keyboard took them), then the trim.
        let out = s.finish_naming("  A very long name that is cut  ");
        assert_eq!(s.player.name, "A very long name t");
        assert!(matches!(&out[0], CreationOut::Appearance { cause: WriteCause::NameSet, .. }));
        match &out[1] {
            CreationOut::Create { player, kit } => {
                assert_eq!(player.name, "A very long name t");
                assert_eq!(player.hair, 0, "the cloth style's default hair");
                assert_eq!(kit.inventory.len(), 3);
            }
            o => panic!("{o:?}"),
        }
        // A second answer without an open naming does nothing.
        assert!(s.finish_naming("x").is_empty());
    }

    #[test]
    fn the_name_row_names_without_creating_and_cancel_keeps_it_cleared() {
        let mut s = screen();
        s.player.name = "Old".into();
        let name = s.info.name;
        assert_eq!(fire(&mut s, ev(LeftDown, name, name), "", &mut rng()), vec![CreationOut::EditName { and_create: false }]);
        assert_eq!(s.player.name, "");
        s.cancel_naming();
        assert!(s.finish_naming("Bob").is_empty());
        fire(&mut s, ev(LeftDown, name, name), "", &mut rng());
        let out = s.finish_naming("Bob");
        assert_eq!(out.len(), 1);
        assert_eq!(s.player.name, "Bob");
        // With a name the create button creates at once.
        let create = s.back_create.create;
        let out = fire(&mut s, ev(LeftDown, create, create), "", &mut rng());
        assert!(matches!(&out[0], CreationOut::Create { .. }));
    }

    #[test]
    fn randomize_draws_in_vanilla_order() {
        let mut s = screen();
        // ints: the hair index 7 (style 7, hair + 1 = 8: male), skin 60 + 40 = 100 (num 1.0), 240 + 5, 110 + 20, 75 + 10, the
        // cloth index 4 (style 8), the voice roll 1 (no 3).
        let mut r = SeqRandom::new(vec![7, 40, 5, 20, 10, 4, 1], vec![0.0, 0.0, 0.0]);
        let b = s.cloth.randomize_player;
        let out = fire(&mut s, ev(LeftDown, b, b), "", &mut r);
        assert_eq!(s.player.hair, 7);
        assert_eq!(s.state.last_selected_hairstyle, Some(7));
        assert_eq!(&s.player.skin_color[0..3], &[245, 130, 85]);
        assert_eq!(s.player.skin_variant, 8);
        assert_eq!(s.player.voice_variant, 1);
        assert_eq!(s.player.eye_color, crate::creation_info::scaled_hsl_to_rgb(0.0, 0.0, 0.0));
        assert_eq!(r.f, 18, "six colours of three floats");
        assert!(out.iter().any(|o| matches!(o, CreationOut::Appearance { cause: WriteCause::Randomized, .. })));
        // A female hair moves the cloth style to the female one.
        let mut r = SeqRandom::new(vec![4, 40, 5, 20, 10, 0, 0], vec![0.0]);
        fire(&mut s, ev(LeftDown, b, b), "", &mut r);
        assert_eq!((s.player.hair, s.player.skin_variant, s.player.voice_variant), (4, 4, 3));
    }

    #[test]
    fn a_random_single_colour_sets_the_picked_colour() {
        let mut s = screen();
        s.select_color_picker(category::PANTS);
        let b = s.hsl.random_color;
        let mut r = SeqRandom::new(vec![0], vec![0.25, 0.5, 0.75]);
        fire(&mut s, ev(LeftDown, b, b), "", &mut r);
        assert_eq!(s.player.pants_color, crate::creation_info::scaled_hsl_to_rgb(0.25, 0.5, 0.75));
        assert_eq!(s.state.current_hsl, [0.25, 0.5, 0.75]);
    }
}
