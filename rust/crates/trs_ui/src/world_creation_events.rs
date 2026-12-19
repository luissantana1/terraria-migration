//! `UIWorldCreation` 498-1026 (plan 70, 8g3e): the clicks and hovers of the page, `ShowOptionDescription` and
//! `ClearOptionDescription`, the naming, the seed handling, `FinishCreatingWorld` and `AssignRandomWorldName`.
//!
//! Every write is an out event ([`WorldCreationOut`]); the create is [`WorldCreationOut::CreateWorld`] (the host runs
//! `WorldGen.CreateNewWorld`, decision 128). The name and the seed come back from the caller's text boxes (decision 127: no
//! on-screen keyboard): [`WorldCreationScreen::finish_setting_name`], [`WorldCreationScreen::finish_naming_and_creating`] and
//! [`WorldCreationScreen::finish_setting_seed`] are `OnFinishedSettingName`, `OnFinishedNamingAndCreating` and
//! `OnFinishedSettingSeed`. The reads of the world generation state go through [`WorldSeedHost`]. The particles and dust of the
//! new secret seed effect (`Spawn_RainbowRodHit`, `Spawn_BestReforge`) are the host's: [`WorldCreationOut::SecretSeedUnlockedEffect`].

use crate::bestiary_screen::set_panel_colors;
use crate::character_creation::CreationRandom;
use crate::draw::color_mul;
use crate::group_option_widget;
use crate::input::{MouseEvent, MouseKind};
use crate::tree::NodeId;
use crate::widgets::{self, Widget};
use crate::world_creation::*;

/// UTF-16 length (`string.Length`).
fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `string.Trim()` (Unicode white space).
fn trim(s: &str) -> String {
    s.trim().to_string()
}

impl WorldCreationScreen {
    /// The handlers of one event (C# 498-677 and the ones the buttons bind in `MakeInfoMenu` and the option groups).
    pub(crate) fn handle(&mut self, ev: &MouseEvent, caller: &mut WorldCreationCaller, out: &mut Vec<WorldCreationOut>) {
        let (k, l) = (ev.kind, ev.listening);
        let n = self.nodes.clone();
        if l == n.back || l == n.create {
            match k {
                MouseKind::MouseOver => {
                    self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
                    set_panel_colors(&mut self.ui.tree, ev.target, [73, 94, 171, 255], crate::bestiary_info::FANCY_MOUSE_OVER);
                }
                MouseKind::MouseOut => set_panel_colors(&mut self.ui.tree, ev.target, color_mul([63, 82, 151, 255], 0.8), [0, 0, 0, 255]),
                MouseKind::LeftDown if l == n.back => self.click_go_back(out),
                MouseKind::LeftDown => self.click_naming_and_creating(out),
                _ => {}
            }
            return;
        }
        match k {
            MouseKind::MouseOver => self.show_option_description(l),
            MouseKind::MouseOut => self.clear_option_description(),
            MouseKind::LeftDown => {
                if l == n.random_name {
                    self.click_randomize_name(caller.rng, caller.names);
                } else if l == n.advanced_seed {
                    self.click_advanced_seed_menu(out);
                } else if l == n.name_plate {
                    self.ui.tree.sounds.push(10);
                    out.push(WorldCreationOut::OpenNameInput { creating: false });
                } else if l == n.seed_plate {
                    self.open_seed_input_menu(out);
                } else if n.size_buttons.contains(&l) {
                    self.click_option(l, 0, out);
                } else if n.difficulty_buttons.contains(&l) {
                    self.click_option(l, 1, out);
                } else if n.evil_buttons.contains(&l) {
                    self.click_option(l, 2, out);
                }
            }
            _ => {}
        }
    }

    /// `ClickRandomizeName` (498-504).
    fn click_randomize_name(&mut self, rng: &mut dyn CreationRandom, names: &RandomWorldNames) {
        self.assign_random_world_name(rng, names);
        self.update_input_fields();
        self.update_sliders();
        self.update_preview_plate();
    }

    /// `ClickAdvancedSeedMenu` (506-512): the ring is reset, the advanced screen becomes the go-back target.
    fn click_advanced_seed_menu(&mut self, out: &mut Vec<WorldCreationOut>) {
        self.reset_special_seed_ring();
        self.go_back_target = GoBackTarget::Advanced;
        out.push(WorldCreationOut::OpenAdvancedSeedMenu);
    }

    /// `ClickSizeOption`, `ClickDifficultyOption` and `ClickEvilOption` (542-577): the option property write (an out event),
    /// every button of the group follows, the preview updates. `group` is 0 size, 1 difficulty, 2 evil.
    fn click_option(&mut self, button: NodeId, group: u8, out: &mut Vec<WorldCreationOut>) {
        let Some(w) = group_option_widget::get(&self.ui.tree, button) else { return };
        let value = w.button.option;
        let buttons: Vec<NodeId> = match group {
            0 => {
                self.state.size = value;
                out.push(WorldCreationOut::SetWorldSize(value));
                self.nodes.size_buttons.to_vec()
            }
            1 => {
                self.state.difficulty = value;
                out.push(WorldCreationOut::SetGameMode(value));
                self.nodes.difficulty_buttons.to_vec()
            }
            _ => {
                self.state.evil = value;
                out.push(WorldCreationOut::SetEvil(value - 1));
                self.nodes.evil_buttons.to_vec()
            }
        };
        for b in buttons {
            group_option_widget::set_current(&mut self.ui.tree, b, value);
        }
        self.update_preview_plate();
    }

    /// `ShowOptionDescription` (602-628): the description of a group option button or a name button, if it has one.
    pub(crate) fn show_option_description(&mut self, listening: NodeId) {
        let text = match &self.ui.tree.get(listening).widget {
            Widget::GroupOption(_) => group_option_widget::get(&self.ui.tree, listening).and_then(|w| w.button.description.clone()),
            Widget::NameButton(b) => b.description.clone(),
            _ => None,
        };
        if let Some(t) = text {
            crate::text::ui_text_set_text(&mut self.ui.tree, self.nodes.description_text, &t);
        }
    }

    /// `ClearOptionDescription` (630-635).
    pub(crate) fn clear_option_description(&mut self) {
        let t = self.texts.get("UI.WorldDescriptionDefault");
        crate::text::ui_text_set_text(&mut self.ui.tree, self.nodes.description_text, &t);
    }

    /// `Click_GoBack` and `GoBack` (642-650): sound 11, then the world select screen.
    fn click_go_back(&mut self, out: &mut Vec<WorldCreationOut>) {
        self.ui.tree.sounds.push(11);
        out.push(WorldCreationOut::OpenWorldSelect);
    }

    /// `OpenSeedInputMenu` (the text box is the caller's).
    pub fn open_seed_input_menu(&mut self, out: &mut Vec<WorldCreationOut>) {
        self.ui.tree.sounds.push(10);
        out.push(WorldCreationOut::OpenSeedInput);
    }

    /// `Click_NamingAndCreating` (698-711): an empty name asks for one (the box does not allow empty), else the world is created.
    fn click_naming_and_creating(&mut self, out: &mut Vec<WorldCreationOut>) {
        self.ui.tree.sounds.push(10);
        if self.state.name.is_empty() {
            self.state.name = String::new();
            out.push(WorldCreationOut::OpenNameInput { creating: true });
        } else {
            self.finish_creating_world(out);
        }
    }

    fn finish_setting_name_into(&mut self, name: &str, out: &mut Vec<WorldCreationOut>) {
        self.state.name = trim(name);
        self.update_input_fields();
        out.push(WorldCreationOut::GoBackHere { advanced: self.go_back_target == GoBackTarget::Advanced });
    }

    /// `OnFinishedSettingName(name)` (727-732): the caller's text, trimmed; the fields; back to the page.
    pub fn finish_setting_name(&mut self, name: &str) -> Vec<WorldCreationOut> {
        let mut out = Vec::new();
        self.finish_setting_name_into(name, &mut out);
        out
    }

    /// `OnFinishedNamingAndCreating(name)` (972-977).
    pub fn finish_naming_and_creating(&mut self, name: &str) -> Vec<WorldCreationOut> {
        let mut out = Vec::new();
        self.finish_setting_name_into(name, &mut out);
        self.finish_creating_world(&mut out);
        out
    }

    /// `FinishCreatingWorld` (978-1003). Not ported: `Paused` of the controller (a debug key, `enableDebugCommands`), the cloud flag
    /// (`SocialAPI`, not in 1.0).
    fn finish_creating_world(&mut self, out: &mut Vec<WorldCreationOut>) {
        let name = trim(&self.state.name);
        let seed_random = self.state.seed.is_empty() || self.state.is_special_seed_text;
        out.push(WorldCreationOut::CreateWorld(CreateWorldRecord {
            name,
            seed_text: self.state.seed.clone(),
            seed_random,
            is_special_seed_text: self.state.is_special_seed_text,
            secret_seed_texts: self.state.secret_seed_texts_entered.clone(),
            size: self.state.size,
            difficulty: self.state.difficulty,
            evil: self.state.evil,
        }));
    }

    /// `AssignRandomWorldName` (1004-1026): a composition filled with an adjective, a location and a noun (each
    /// `Language.SelectRandom`: `Next(count)`), a 1 in 10000 chance of the constant, again while longer than 27. An empty list
    /// leaves the name as it is (vanilla would fault). The loop stops after 10000 tries (vanilla would not).
    pub(crate) fn assign_random_world_name(&mut self, rng: &mut dyn CreationRandom, names: &RandomWorldNames) {
        if names.compositions.is_empty() || names.adjectives.is_empty() || names.locations.is_empty() || names.nouns.is_empty() {
            return;
        }
        for _ in 0..10000 {
            let c = &names.compositions[rng.next_max(names.compositions.len() as i32) as usize];
            let a = &names.adjectives[rng.next_max(names.adjectives.len() as i32) as usize];
            let lo = &names.locations[rng.next_max(names.locations.len() as i32) as usize];
            let no = &names.nouns[rng.next_max(names.nouns.len() as i32) as usize];
            self.state.name = c.replace("{Adjective}", a).replace("{Location}", lo).replace("{Noun}", no);
            if rng.next_max(10000) == 0 {
                self.state.name = names.the_constant.clone();
            }
            if units(&self.state.name) <= MAX_NAME_LENGTH as usize {
                break;
            }
        }
    }

    /// `ClearSeedText` (514-519).
    pub fn clear_seed_text(&mut self) {
        self.state.seed.clear();
        self.state.is_special_seed_text = false;
        self.update_input_fields();
    }

    /// `RandomizeSeed` (535-541): `Main.rand.Next().ToString()`.
    pub fn randomize_seed(&mut self, rng: &mut dyn CreationRandom) {
        self.state.seed = rng.next_max(i32::MAX).to_string();
        self.state.is_special_seed_text = false;
        self.update_input_fields();
        self.update_sliders();
        self.update_preview_plate();
    }

    /// `HasEnteredSpecialSeed`.
    pub fn has_entered_special_seed(&self) -> bool {
        !self.state.secret_seed_texts_entered.is_empty()
    }

    /// `HasDisabledSecretSeed`.
    pub fn has_disabled_secret_seed(&self) -> bool {
        !self.state.disabled_secret_seed_texts_entered.is_empty()
    }

    /// `ToggleSeedOption` (747-757): a special seed text is cleared first, then the option flips (the host's).
    pub fn toggle_seed_option(&mut self, option_id: &str, out: &mut Vec<WorldCreationOut>) {
        if self.state.is_special_seed_text {
            self.state.seed.clear();
            self.state.is_special_seed_text = false;
            self.update_input_fields();
            self.update_sliders();
            self.update_preview_plate();
        }
        out.push(WorldCreationOut::ToggleSeedOption(option_id.to_string()));
    }

    /// `EnableSecretSeedOptions` (759-781).
    pub fn enable_secret_seed_options(&mut self, enabled: bool, host: &mut dyn WorldSeedHost, out: &mut Vec<WorldCreationOut>) {
        self.enable_secret_seed_options_with(enabled, host, &[], out);
    }

    fn enable_secret_seed_options_with(&mut self, enabled: bool, host: &mut dyn WorldSeedHost, enabled_now: &[i32], out: &mut Vec<WorldCreationOut>) {
        if enabled {
            let disabled = self.state.disabled_secret_seed_texts_entered.clone();
            for t in disabled {
                if let Some(info) = host.check_secret_seed(&t) {
                    if !info.enabled && !enabled_now.contains(&info.id) {
                        self.state.secret_seed_texts_entered.push(t.clone());
                        out.push(WorldCreationOut::EnableSecretSeed { text: t, play_sound: false });
                    }
                }
            }
            self.state.disabled_secret_seed_texts_entered.clear();
        } else {
            self.state.disabled_secret_seed_texts_entered = self.state.secret_seed_texts_entered.clone();
            out.push(WorldCreationOut::ClearAllSecretSeeds);
            self.state.secret_seed_texts_entered.clear();
        }
    }

    /// `GetJoinedSecretSeedString` (783-815): the entered texts joined with `|`, a line break where the next join would reach
    /// `max_width` (as long as the height used stays within `max_height`). `measure` is `font.MeasureString(text).X`.
    pub fn joined_secret_seed_string(&self, measure: &dyn Fn(&str) -> f32, line_spacing: f32, max_width: f32, max_height: f32) -> String {
        let mut num = 0f32;
        let mut text = String::new();
        let list = if self.has_entered_special_seed() { &self.state.secret_seed_texts_entered } else { &self.state.disabled_secret_seed_texts_entered };
        if list.is_empty() {
            return "-".to_string();
        }
        let mut text2 = list[0].clone();
        for item in list.iter().skip(1) {
            let mut text3 = format!("{text2}|{item}");
            if measure(&text3) >= max_width {
                if num <= max_height {
                    text = format!("{text}{text2}\n");
                }
                num += line_spacing;
                text3 = item.clone();
            }
            text2 = text3;
        }
        if num <= max_height {
            text.push_str(&text2);
        }
        text
    }

    /// `OnFinishedSettingSeed` (817-900 and 1005-ish): the caller's seed text. Returns the out events in vanilla's order.
    pub fn finish_setting_seed(&mut self, seed: &str, host: &mut dyn WorldSeedHost) -> Vec<WorldCreationOut> {
        let mut out = Vec::new();
        self.state.seed = trim(seed);
        if let Some(c) = host.try_apply_copied_seed(&self.state.seed.clone()) {
            // `TryApplyingCopiedSeed` (WorldFileData.cs 232-287): the size, mode and evil, the option flags, then the secret seeds
            // (`ClearAllSeeds`, then `Enable` for each with the sound on the first only).
            self.state.seed = c.processed_seed;
            self.state.size = c.size_id;
            out.push(WorldCreationOut::SetWorldSize(c.size_id));
            self.state.difficulty = c.difficulty_id;
            out.push(WorldCreationOut::SetGameMode(c.difficulty_id));
            self.state.evil = c.evil_id;
            out.push(WorldCreationOut::SetEvil(c.evil_id - 1));
            out.push(WorldCreationOut::CopySeedOptions(c.option_mask));
            out.push(WorldCreationOut::ClearAllSecretSeeds);
            for (i, t) in c.secret_seed_texts.iter().enumerate() {
                out.push(WorldCreationOut::EnableSecretSeed { text: t.clone(), play_sound: i == 0 });
            }
            self.state.secret_seed_texts_entered = c.secret_seed_texts;
            self.state.disabled_secret_seed_texts_entered.clear();
        } else {
            self.state.seed = crate::text::trim_user_string(&self.state.seed, MAX_USER_SEED_TEXT_LENGTH as usize);
            let seed_text = self.state.seed.clone();
            self.state.is_special_seed_text = host.has_option_for_seed_text(&seed_text);
            if self.state.is_special_seed_text {
                out.push(WorldCreationOut::SelectSeedOption(seed_text.clone()));
                self.ui.tree.sounds.push(24);
            }
            if let Some(info) = host.check_secret_seed(&seed_text) {
                if !info.enabled {
                    self.state.secret_seed_texts_entered.push(seed_text.clone());
                    out.push(WorldCreationOut::EnableSecretSeed { text: seed_text.clone(), play_sound: true });
                    self.enable_secret_seed_options_with(true, host, &[info.id], &mut out);
                    let mirrored = self.go_back_target != GoBackTarget::This;
                    let d = self.ui.tree.dimensions(self.nodes.advanced_seed);
                    let mut rect = [d.x, d.y, d.width, d.height];
                    if mirrored {
                        out.push(WorldCreationOut::RefreshAdvancedSecretSeedButton { current: self.has_entered_special_seed() });
                        if let Some(r) = self.advanced_secret_seed_rect {
                            rect = r;
                        }
                    }
                    let center = [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5];
                    out.push(WorldCreationOut::SecretSeedUnlockedEffect { center, button_width: rect[2], mirrored });
                }
                self.clear_seed_text();
            }
        }
        self.update_input_fields();
        self.update_sliders();
        self.update_preview_plate();
        out.push(WorldCreationOut::SeedSubmitted);
        out.push(WorldCreationOut::GoBackHere { advanced: self.go_back_target == GoBackTarget::Advanced });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::MouseEvent;
    use crate::world_creation::tests::{caller_of, contents, frame, input, Host, Seq};
    use crate::world_creation::tests as t;

    fn click(s: &mut WorldCreationScreen, node: NodeId, kind: MouseKind, names: &RandomWorldNames, rng: &mut Seq, host: &mut Host) -> Vec<WorldCreationOut> {
        let ev = MouseEvent { kind, listening: node, target: node, mouse: [0.0, 0.0], scroll: None };
        let mut out = Vec::new();
        s.handle(&ev, &mut caller_of(rng, names, host), &mut out);
        out
    }

    fn fixture() -> (WorldCreationScreen, RandomWorldNames, Seq, Host) {
        let mut s = WorldCreationScreen::new(input(false, 0));
        s.open(&frame());
        (s, RandomWorldNames::default(), Seq(vec![]), Host::default())
    }

    #[test]
    fn the_option_clicks_write_the_option_and_move_the_group() {
        let (mut s, n, mut r, mut h) = fixture();
        let b = s.nodes.size_buttons[2];
        assert_eq!(click(&mut s, b, MouseKind::LeftDown, &n, &mut r, &mut h), vec![WorldCreationOut::SetWorldSize(2)]);
        assert_eq!(s.state.size, 2);
        assert!(s.nodes.size_buttons.iter().all(|b| group_option_widget::get(&s.ui.tree, *b).unwrap().button.current == 2));
        let b = s.nodes.difficulty_buttons[0];
        assert_eq!(click(&mut s, b, MouseKind::LeftDown, &n, &mut r, &mut h), vec![WorldCreationOut::SetGameMode(3)]);
        let b = s.nodes.evil_buttons[2];
        assert_eq!(click(&mut s, b, MouseKind::LeftDown, &n, &mut r, &mut h), vec![WorldCreationOut::SetEvil(1)]);
        assert!(matches!(&s.ui.tree.get(s.nodes.preview).widget, Widget::WorldCreationPreview(p) if (p.difficulty, p.evil, p.size) == (3, 2, 2)));
    }

    #[test]
    fn hover_shows_and_clears_the_description() {
        let (mut s, n, mut r, mut h) = fixture();
        let desc = |s: &WorldCreationScreen| match &s.ui.tree.get(s.nodes.description_text).widget {
            Widget::Text(u) => u.text.clone(),
            _ => panic!(),
        };
        let b = s.nodes.evil_buttons[1];
        click(&mut s, b, MouseKind::MouseOver, &n, &mut r, &mut h);
        assert_eq!(desc(&s), "UI.WorldDescriptionEvilCorrupt");
        let p = s.nodes.seed_plate;
        click(&mut s, p, MouseKind::MouseOver, &n, &mut r, &mut h);
        assert_eq!(desc(&s), "UI.WorldDescriptionSeed");
        let a = s.nodes.advanced_seed;
        click(&mut s, a, MouseKind::MouseOver, &n, &mut r, &mut h);
        assert_eq!(desc(&s), "UI.WorldCreationSeedMenuDescription");
        click(&mut s, a, MouseKind::MouseOut, &n, &mut r, &mut h);
        assert_eq!(desc(&s), "UI.WorldDescriptionDefault");
    }

    #[test]
    fn back_name_seed_and_advanced_buttons_emit_their_events() {
        let (mut s, n, mut r, mut h) = fixture();
        let b = s.nodes.back;
        assert_eq!(click(&mut s, b, MouseKind::LeftDown, &n, &mut r, &mut h), vec![WorldCreationOut::OpenWorldSelect]);
        assert!(s.ui.tree.sounds.contains(&11));
        let p = s.nodes.name_plate;
        assert_eq!(click(&mut s, p, MouseKind::LeftDown, &n, &mut r, &mut h), vec![WorldCreationOut::OpenNameInput { creating: false }]);
        let p = s.nodes.seed_plate;
        assert_eq!(click(&mut s, p, MouseKind::LeftDown, &n, &mut r, &mut h), vec![WorldCreationOut::OpenSeedInput]);
        let a = s.nodes.advanced_seed;
        assert_eq!(click(&mut s, a, MouseKind::LeftDown, &n, &mut r, &mut h), vec![WorldCreationOut::OpenAdvancedSeedMenu]);
        assert_eq!(s.go_back_target, GoBackTarget::Advanced);
    }

    #[test]
    fn create_with_a_name_emits_the_option_record_and_an_empty_name_asks_first() {
        let (mut s, n, mut r, mut h) = fixture();
        let c = s.nodes.create;
        let out = click(&mut s, c, MouseKind::LeftDown, &n, &mut r, &mut h);
        assert_eq!(
            out,
            vec![WorldCreationOut::CreateWorld(CreateWorldRecord {
                name: "Terra".into(),
                seed_text: String::new(),
                seed_random: true,
                is_special_seed_text: false,
                secret_seed_texts: vec![],
                size: 1,
                difficulty: 0,
                evil: 0,
            })]
        );
        s.set_name_text("");
        assert_eq!(click(&mut s, c, MouseKind::LeftDown, &n, &mut r, &mut h), vec![WorldCreationOut::OpenNameInput { creating: true }]);
        let out = s.finish_naming_and_creating("  Mars ");
        assert_eq!(out[0], WorldCreationOut::GoBackHere { advanced: false });
        assert!(matches!(&out[1], WorldCreationOut::CreateWorld(c) if c.name == "Mars"));
        // A typed seed is used as it is; a secret seed list is passed on.
        s.set_seed_text("abc");
        s.state.secret_seed_texts_entered.push("x".into());
        let out = s.finish_naming_and_creating("Mars");
        assert!(matches!(&out[1], WorldCreationOut::CreateWorld(c) if !c.seed_random && c.seed_text == "abc" && c.secret_seed_texts == vec!["x".to_string()]));
    }

    #[test]
    fn six_option_choices_reach_the_create_record() {
        let (mut s, n, mut r, mut h) = fixture();
        for (size, diff, evil) in [(0, 3, 1), (2, 1, 2), (1, 2, 0), (0, 0, 2), (2, 3, 1), (1, 1, 0)] {
            let (sb, db, eb) = (s.nodes.size_buttons[size as usize], s.nodes.difficulty_buttons[[1, 2, 3, 0][diff as usize]], s.nodes.evil_buttons[evil as usize]);
            for b in [sb, db, eb] {
                click(&mut s, b, MouseKind::LeftDown, &n, &mut r, &mut h);
            }
            let c = s.nodes.create;
            let out = click(&mut s, c, MouseKind::LeftDown, &n, &mut r, &mut h);
            assert!(matches!(&out[0], WorldCreationOut::CreateWorld(c) if (c.size, c.difficulty, c.evil) == (size, diff, evil)));
        }
    }

    #[test]
    fn the_random_name_draws_from_the_lists_and_retries_a_long_one() {
        let (mut s, _, _, _) = fixture();
        let names = RandomWorldNames {
            compositions: vec!["{Adjective} {Noun} of {Location}".into()],
            adjectives: vec!["Great".into(), "Terribly Magnificent".into()],
            locations: vec!["Hope".into()],
            nouns: vec!["Land".into()],
            the_constant: "The Constant".into(),
        };
        // First try: adjective 1 (too long: 36 characters), the constant roll misses; second: adjective 0.
        let mut r = Seq(vec![0, 1, 0, 0, 5, 0, 0, 0, 0, 5]);
        let rn = s.nodes.random_name;
        click(&mut s, rn, MouseKind::LeftDown, &names, &mut r, &mut Host::default());
        assert_eq!(s.state.name, "Great Land of Hope");
        assert_eq!(contents(&s, s.nodes.name_plate).0, "Great Land of Hope");
        // The 1 in 10000 roll gives the constant.
        let mut r = Seq(vec![0, 0, 0, 0, 0]);
        s.assign_random_world_name(&mut r, &names);
        assert_eq!(s.state.name, "The Constant");
    }

    #[test]
    fn a_typed_seed_selects_a_special_option_and_a_secret_seed_unlocks() {
        let (mut s, _, _, mut h) = fixture();
        h.option_texts.push("drunk world".into());
        let out = s.finish_setting_seed(" drunk world ", &mut h);
        assert_eq!(out, vec![WorldCreationOut::SelectSeedOption("drunk world".into()), WorldCreationOut::SeedSubmitted, WorldCreationOut::GoBackHere { advanced: false }]);
        assert!(s.state.is_special_seed_text && s.ui.tree.sounds.contains(&24));
        // Toggling an option while the seed is a special text clears the text first.
        let mut o = Vec::new();
        s.toggle_seed_option("celebration", &mut o);
        assert_eq!((s.state.seed.as_str(), s.state.is_special_seed_text), ("", false));
        assert_eq!(o, vec![WorldCreationOut::ToggleSeedOption("celebration".into())]);
        // A secret seed text: entered, enabled, effect at the advanced seed button's centre, then the text is cleared.
        h.secrets.push(("secret".into(), SecretSeedInfo { id: 4, enabled: false }));
        h.option_texts.clear();
        let out = s.finish_setting_seed("secret", &mut h);
        let d = s.ui.tree.dimensions(s.nodes.advanced_seed);
        assert_eq!(out[0], WorldCreationOut::EnableSecretSeed { text: "secret".into(), play_sound: true });
        assert_eq!(out[1], WorldCreationOut::SecretSeedUnlockedEffect { center: [d.x + 20.0, d.y + 20.0], button_width: 40.0, mirrored: false });
        assert_eq!(s.state.secret_seed_texts_entered, vec!["secret".to_string()]);
        assert_eq!(s.state.seed, "");
        assert!(s.has_entered_special_seed());
        // From the advanced screen the effect is mirrored and the button refreshes.
        s.go_back_target = GoBackTarget::Advanced;
        s.advanced_secret_seed_rect = Some([10.0, 20.0, 30.0, 40.0]);
        h.secrets[0].1.enabled = false;
        let out = s.finish_setting_seed("secret", &mut h);
        assert_eq!(out[1], WorldCreationOut::RefreshAdvancedSecretSeedButton { current: true });
        assert_eq!(out[2], WorldCreationOut::SecretSeedUnlockedEffect { center: [25.0, 40.0], button_width: 30.0, mirrored: true });
        assert_eq!(out[out.len() - 1], WorldCreationOut::GoBackHere { advanced: true });
    }

    #[test]
    fn a_copied_seed_replaces_the_secret_seed_list() {
        let (mut s, _, _, mut h) = fixture();
        s.state.disabled_secret_seed_texts_entered.push("old".into());
        h.copied = Some(CopiedSeed { processed_seed: "777".into(), secret_seed_texts: vec!["a".into(), "b".into()], size_id: 1, difficulty_id: 2, evil_id: 2, option_mask: 0 });
        s.finish_setting_seed("copied text", &mut h);
        assert_eq!(s.state.seed, "777");
        assert_eq!(s.state.secret_seed_texts_entered, vec!["a".to_string(), "b".to_string()]);
        assert!(s.state.disabled_secret_seed_texts_entered.is_empty());
        assert!(!s.state.is_special_seed_text);
    }

    #[test]
    fn secret_seed_options_can_be_disabled_and_restored() {
        let (mut s, _, _, mut h) = fixture();
        s.state.secret_seed_texts_entered = vec!["a".into(), "b".into()];
        let mut o = Vec::new();
        s.enable_secret_seed_options(false, &mut h, &mut o);
        assert_eq!(o, vec![WorldCreationOut::ClearAllSecretSeeds]);
        assert!(s.has_disabled_secret_seed() && !s.has_entered_special_seed());
        h.secrets.push(("a".into(), SecretSeedInfo { id: 1, enabled: false }));
        h.secrets.push(("b".into(), SecretSeedInfo { id: 2, enabled: true }));
        let mut o = Vec::new();
        s.enable_secret_seed_options(true, &mut h, &mut o);
        assert_eq!(o, vec![WorldCreationOut::EnableSecretSeed { text: "a".into(), play_sound: false }]);
        assert_eq!(s.state.secret_seed_texts_entered, vec!["a".to_string()]);
        assert!(!s.has_disabled_secret_seed());
    }

    #[test]
    fn the_joined_secret_seed_string_wraps_at_the_width() {
        let (mut s, _, _, _) = fixture();
        let m = |t: &str| t.len() as f32 * 10.0;
        assert_eq!(s.joined_secret_seed_string(&m, 20.0, 100.0, 100.0), "-");
        s.state.secret_seed_texts_entered = vec!["aaaa".into(), "bbbb".into(), "cc".into()];
        // "aaaa|bbbb" is 90 wide; adding "|cc" would be 120 >= 100: the line breaks before "cc".
        assert_eq!(s.joined_secret_seed_string(&m, 20.0, 100.0, 100.0), "aaaa|bbbb\ncc");
        // The first break fits (num 0 <= 0) but the second line may not be added once num passes the height.
        assert_eq!(s.joined_secret_seed_string(&m, 20.0, 100.0, -1.0), "");
    }

    #[test]
    fn randomize_seed_and_clear_seed_text() {
        let (mut s, _, _, _) = fixture();
        s.randomize_seed(&mut Seq(vec![12345]));
        assert_eq!(s.state.seed, "12345");
        assert_eq!(contents(&s, s.nodes.seed_plate).0, "12345");
        s.clear_seed_text();
        assert_eq!(contents(&s, s.nodes.seed_plate).0, "UI.WorldCreationSeedEmpty");
        let _ = t::rect;
    }
}
