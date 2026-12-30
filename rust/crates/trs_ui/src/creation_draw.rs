//! The character creation screen's `Draw` (plan 70, 8g2i: `UICharacterCreation.cs` 1881-2028: the tree, the hover text of the
//! buttons, the tips, the `dirty` check) and `HandleBackButtonUsage` (2372-2385). The colour picker selection and
//! `UpdateColorPickers` of the 8g2i range are in `creation_actions.rs` and `creation_voice.rs` (the earlier parts call them).
//!
//! The hover text is drawn with `Utils.DrawBorderStringFourWay` in the MouseText font at the mouse plus 16 (kept 30 above the
//! bottom; past the right edge it moves to `screenWidth - 460`, as vanilla). The screen size is the tree's (`Main.screenWidth`
//! and `screenHeight` at UI scale 1) and the mouse is the draw's (`Main.mouseX`, `mouseY`); `Main.mouseTextColor` is the draw's
//! text pulse. The tips (`_tips.Update()`, `_tips.Draw()`) are the caller's `GameTipsDisplay` with the character creation tips:
//! the draw returns the offset when vanilla draws them ([`CreationDrawOut::tips_offset_y`]).
//!
//! Gaps: `SetupGamepadPoints` (decision 127: step 9).

use trs_render::ui::{UiBatch, UiError};

use crate::character_creation::{category, CharCreationScreen, CreationDrawOut, CreationOut};
use crate::draw::DrawInput;
use crate::textdraw::{self, FontId};

/// The tips' offset of `Draw` (C# 1998-2012): the space below 560 pixels, its half (at most 150) above the bottom, drawn only
/// when the space is above 30.
pub fn tips_offset(screen_height: i32) -> Option<f32> {
    let num = (screen_height - 560).max(0);
    let num2 = if num < 300 { num / 2 } else { 150 };
    if num > 30 {
        Some(-num2 as f32)
    } else {
        None
    }
}

impl CharCreationScreen {
    /// The hover text's key of `Draw` (C# 1884-1979): the last hovered element in vanilla's order wins.
    pub fn hover_text_key(&self) -> Option<&'static str> {
        let t = &self.ui.tree;
        let h = |id| t.get(id).is_mouse_hovering;
        let c = &self.cloth;
        let p = &self.categories.pickers;
        let checks: [(bool, &'static str); 23] = [
            (h(self.hsl.copy_hex), "UI.CopyColorToClipboard"),
            (h(self.hsl.paste_hex), "UI.PasteColorFromClipboard"),
            (h(self.hsl.random_color), "UI.RandomizeColor"),
            (h(c.copy_template), "UI.CopyPlayerToClipboard"),
            (h(c.paste_template), "UI.PastePlayerFromClipboard"),
            (h(c.randomize_player), "UI.RandomizePlayer"),
            (h(c.armor_buttons[0]), "UI.PreviewArmorNone"),
            (h(c.armor_buttons[1]), "UI.PreviewArmorHallowed"),
            (h(c.armor_buttons[2]), "UI.PreviewArmorSilver"),
            (h(c.armor_buttons[3]), "UI.PreviewArmorFormal"),
            (h(c.armor_buttons[4]), "UI.PreviewArmorSwimming"),
            (t.sliders.aimed == Some(c.pitch_slider), "UI.PlayerCreateVoicePitch"),
            (h(c.voice_previous), "UI.PlayerCreateVoicePrev"),
            (h(c.voice_next), "UI.PlayerCreateVoiceNext"),
            (h(c.voice_play), "UI.PlayerCreateVoicePlay"),
            (h(self.categories.char_info), "UI.PlayerCreateCategoryInfo"),
            (h(self.categories.clothing), "UI.PlayerCreateCategoryBodyStyle"),
            (h(self.categories.hair_style), "UI.PlayerCreateCategoryHairStyle"),
            (h(p[category::HAIR_COLOR].unwrap()), "UI.PlayerCreateCategoryHairColor"),
            (h(p[category::EYE].unwrap()), "UI.PlayerCreateCategoryEyeColor"),
            (h(p[category::SKIN].unwrap()), "UI.PlayerCreateCategorySkinColor"),
            (h(p[category::SHIRT].unwrap()), "UI.PlayerCreateCategoryShirtColor"),
            (h(p[category::UNDERSHIRT].unwrap()), "UI.PlayerCreateCategoryUndershirtColor"),
        ];
        let mut key = None;
        for (on, k) in checks {
            if on {
                key = Some(k);
            }
        }
        if h(p[category::PANTS].unwrap()) {
            key = Some("UI.PlayerCreateCategoryPantsColor");
        }
        if h(p[category::SHOES].unwrap()) {
            key = Some("UI.PlayerCreateCategoryShoesColor");
        }
        key
    }

    /// `Draw` (C# 1881-2028): the tree (`base.Draw`), the hover text, the tips' offset, and the `dirty` check (a name, or a
    /// template text other than the first one).
    pub fn draw(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<CreationDrawOut, UiError> {
        let mut out = self.draw_tree_and_records(input, batch)?;
        if let Some(key) = self.hover_text_key() {
            let text = self.texts.get(key);
            let fonts = self.assets.fonts();
            let units: Vec<u16> = text.encode_utf16().collect();
            let x = textdraw::measure(&fonts, FontId::MouseText, &units)[0];
            let (sw, sh) = (self.ui.tree.screen[0], self.ui.tree.screen[1]);
            let mut v = [input.mouse[0] + 16.0, input.mouse[1] + 16.0];
            if v[1] > sh - 30.0 {
                v[1] = sh - 30.0;
            }
            if v[0] > sw - x {
                v[0] = sw - 460.0;
            }
            let c = input.text.pulse;
            textdraw::draw_border_string_four_way(batch, &fonts, FontId::MouseText, &units, v[0], v[1], [c, c, c, c], [0, 0, 0, 255], [0.0, 0.0], 1.0)?;
        }
        out.tips_offset_y = tips_offset(self.ui.tree.screen[1] as i32);
        if !self.state.dirty {
            if !self.player.name.is_empty() {
                self.state.dirty = true;
            }
            if self.player_template_values() != self.state.initial_state {
                self.state.dirty = true;
            }
        }
        Ok(out)
    }

    /// `HandleBackButtonUsage` (C# 2372-2385, `IHaveBackButtonCommand`): back to the info category, or back out of the screen.
    pub fn handle_back_button_usage(&mut self) -> Vec<CreationOut> {
        if self.state.selected_picker != category::CHAR_INFO {
            self.click_category(category::CHAR_INFO);
        } else {
            self.go_back();
        }
        std::mem::take(&mut self.out)
    }
}

#[cfg(test)]
mod tests {
    use crate::character_creation::test_support::*;
    use crate::character_creation::*;
    use crate::creation_draw::*;
    use crate::tree::NodeId;
    use crate::user_interface::FrameInput;

    fn draw(s: &mut CharCreationScreen, input: &DrawInput) -> CreationDrawOut {
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(input, &mut batch).expect("draw")
    }

    /// The middle's attached menus.
    fn menus(s: &CharCreationScreen) -> Vec<&'static str> {
        let mut v = Vec::new();
        for (id, n) in [(s.info.container, "info"), (s.hsl.container, "hsl"), (s.hair.container, "hair"), (s.cloth.container, "cloth")] {
            if s.is_attached(id) {
                v.push(n);
            }
        }
        v
    }

    #[test]
    fn each_tab_attaches_one_menu_and_lays_it_out_in_the_middle() {
        let mut s = screen();
        s.open(&frame());
        let middle = s.tree().inner_dimensions(s.middle);
        assert_eq!((middle.x, middle.y, middle.width, middle.height), (390.0, 329.0, 500.0, 157.0));
        assert_eq!(menus(&s), vec!["info"]);
        for (cat, menu) in [(category::CLOTHING, "cloth"), (category::HAIR_STYLE, "hair"), (category::HAIR_COLOR, "hsl"), (category::SHOES, "hsl"), (category::CHAR_INFO, "info")] {
            s.select_color_picker(cat);
            assert_eq!(menus(&s), vec![menu], "category {cat}");
            assert_eq!(s.state.selected_picker, cat);
            let draws = draw(&mut s, &DrawInput::default());
            assert_eq!(draws.bodies.len(), if menu == "cloth" { 11 } else { 1 });
        }
        // The HSL menu: 220 wide, centred, its panel 10 down, the sliders 30 apart, the hex panel at the bottom right.
        s.select_color_picker(category::EYE);
        let t = s.tree();
        let h = t.dimensions(s.hsl.container);
        // 158 high is clamped to the middle's 157 (`MaxHeight` is `Fill`, as vanilla).
        assert_eq!((h.x, h.y, h.width, h.height), (390.0 + 140.0, 329.0, 220.0, 157.0));
        let ys: Vec<f32> = s.hsl.sliders.iter().map(|&id| t.dimensions(id).y - h.y).collect();
        assert_eq!(ys, vec![13.0, 43.0, 73.0]);
        let hex = t.dimensions(t.get(s.hsl.hex_text).parent.unwrap());
        assert_eq!((hex.x, hex.y, hex.width, hex.height), (h.x + 120.0, h.y + 125.0, 100.0, 32.0));
        let paste = t.dimensions(s.hsl.paste_hex);
        assert_eq!((paste.x, paste.y + paste.height), (h.x + 40.0, h.y + 157.0));
        // The back and create buttons: half the width less 10, 45 above the bottom of the 384.
        let b = t.dimensions(s.back_create.back);
        let c = t.dimensions(s.back_create.create);
        assert_eq!((b.x, b.y, b.width, b.height), (390.0, 220.0 + 384.0 - 50.0 - 45.0, 240.0, 50.0));
        assert_eq!(c.x, 390.0 + 260.0);
    }

    /// The user's choice: the small ones as the hair styles, the large one as vanilla's.
    #[test]
    fn the_cloth_styles_are_smooth_and_the_large_figure_is_not() {
        use trs_render::SpriteSampler::{Linear, Point};
        let mut s = screen();
        s.select_color_picker(category::CLOTHING);
        for b in s.bodies() {
            s.set_figure(&b.id, &[trs_render::Sprite::solid(0.0, 0.0, 7.0, 9.0, [1.0; 4])]);
        }
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&DrawInput::default(), &mut batch).unwrap();
        let of = |k| batch.sprites().iter().filter(|q| q.dst[2..] == [7.0, 9.0] && q.sampler == k).count();
        assert_eq!((of(Point), of(Linear)), (1, 10));
    }

    #[test]
    fn the_hover_text_last_match_wins_and_the_tips_follow_the_height() {
        let mut s = screen();
        s.ui.tree.get_mut(s.categories.char_info).is_mouse_hovering = true;
        assert_eq!(s.hover_text_key(), Some("UI.PlayerCreateCategoryInfo"));
        let shoes = s.categories.pickers[category::SHOES].unwrap();
        s.ui.tree.get_mut(shoes).is_mouse_hovering = true;
        assert_eq!(s.hover_text_key(), Some("UI.PlayerCreateCategoryShoesColor"));
        let plain = {
            let mut t = screen();
            let mut batch = crate::character_list_item::test_support::open_batch();
            t.draw(&DrawInput::default(), &mut batch).unwrap();
            batch.sprites().len()
        };
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&DrawInput::default(), &mut batch).unwrap();
        assert!(batch.sprites().len() >= plain, "the hover text adds its glyph draws (none with the test fonts)");
        assert_eq!(tips_offset(800), Some(-120.0));
        assert_eq!(tips_offset(1080), Some(-150.0));
        assert_eq!(tips_offset(590), None);
        assert_eq!(tips_offset(592), Some(-16.0));
    }

    #[test]
    fn dirty_follows_the_template_and_the_back_button_usage() {
        let mut s = screen();
        draw(&mut s, &DrawInput::default());
        assert!(!s.state.dirty);
        assert_eq!(s.handle_back_button_usage(), vec![CreationOut::Back]);
        s.select_color_picker(category::CLOTHING);
        assert_eq!(s.handle_back_button_usage(), vec![]);
        assert_eq!(s.state.selected_picker, category::CHAR_INFO);
        s.player.shoe_color = [1, 2, 3, 255];
        draw(&mut s, &DrawInput::default());
        assert!(s.state.dirty);
        assert_eq!(s.handle_back_button_usage(), vec![CreationOut::BackConfirm]);
    }

    /// The centre of an element (the mouse target of the scripted clicks).
    fn centre(s: &CharCreationScreen, id: NodeId) -> [f32; 2] {
        let d = s.tree().dimensions(id);
        [d.x + d.width / 2.0, d.y + d.height / 2.0]
    }

    struct Driver {
        t: f64,
        rng: SeqRandom,
    }

    impl Driver {
        fn frame(&mut self, mouse: [f32; 2], left: bool) -> FrameInput {
            self.t += 1000.0;
            FrameInput { mouse, left, right: false, scroll: 0, total_ms: self.t, elapsed_ms: 1000.0, game_menu: true, ignore_mouse_interface: false }
        }
        /// A hover, a press and a release on the element; the out events of the three updates.
        fn click(&mut self, s: &mut CharCreationScreen, id: NodeId) -> Vec<CreationOut> {
            let m = centre(s, id);
            let mut out = Vec::new();
            for left in [false, true, false] {
                let f = self.frame(m, left);
                let mut caller = CreationCaller { clipboard: "", rng: &mut self.rng };
                out.extend(s.update(&f, &mut caller));
            }
            out
        }
    }

    #[test]
    fn a_scripted_creation_picks_difficulty_hair_colour_name_and_creates() {
        let mut s = screen();
        let mut d = Driver { t: 0.0, rng: rng() };
        let f = d.frame([0.0, 0.0], false);
        s.open(&f);
        // Hardcore.
        let hard = s.info.difficulty[2];
        assert!(d.click(&mut s, hard).is_empty());
        assert_eq!(s.player.difficulty, 2);
        // The hair styles tab, then the style in row 2, column 4 (style 23).
        let tab = s.categories.hair_style;
        d.click(&mut s, tab);
        assert_eq!(s.state.selected_picker, category::HAIR_STYLE);
        draw(&mut s, &DrawInput::default());
        let b = s.hair.buttons[23];
        d.click(&mut s, b);
        assert_eq!((s.player.hair, s.state.last_selected_hairstyle), (23, Some(23)));
        // The hair colour tab, then the hue bar's middle (two draws: the press locks the slider, the next frame sets it).
        let picker = s.categories.pickers[category::HAIR_COLOR].unwrap();
        d.click(&mut s, picker);
        assert_eq!(s.state.selected_picker, category::HAIR_COLOR);
        let before = s.state.current_hsl;
        let hue = s.tree().dimensions(s.hsl.sliders[0]);
        let bar_x = hue.x + hue.width - 10.0 - 178.0;
        let mouse = [bar_x as i32 as f32 + 90.0, hue.y + 18.0];
        for _ in 0..2 {
            draw(&mut s, &DrawInput { mouse, left: true, trigger_left: true, ..DrawInput::default() });
        }
        assert_eq!(s.state.current_hsl, [0.5, before[1], before[2]]);
        let hair_color = crate::creation_info::scaled_hsl_to_rgb(0.5, before[1], before[2]);
        assert_eq!(s.player.hair_color, hair_color);
        // The info tab, the name row, the caller's text box, then the create.
        let info = s.categories.char_info;
        d.click(&mut s, info);
        let name = s.info.name;
        assert_eq!(d.click(&mut s, name), vec![CreationOut::EditName { and_create: false }]);
        let out = s.finish_naming("Hero");
        assert!(matches!(&out[0], CreationOut::Appearance { cause: WriteCause::NameSet, player } if player.name == "Hero"));
        let laid = |s: &CharCreationScreen| s.tree().get(name).children().iter().map(|&c| s.tree().dimensions(c)).map(|d| (d.x, d.width)).collect::<Vec<_>>();
        let at = laid(&s);
        s.ui.tree.recalculate(name);
        assert_eq!(at, laid(&s), "the name row is laid out for the new name");
        draw(&mut s, &DrawInput::default());
        assert!(s.state.dirty);
        let create = s.back_create.create;
        let out = d.click(&mut s, create);
        match out.as_slice() {
            [CreationOut::Create { player, kit }] => {
                assert_eq!((player.name.as_str(), player.difficulty, player.hair, player.hair_color), ("Hero", 2, 23, hair_color));
                assert_eq!(kit.inventory.iter().map(|i| i.item).collect::<Vec<_>>(), vec![3507, 3509, 3506]);
            }
            o => panic!("{o:?}"),
        }
        // The sounds the host plays: the build tick, the presses and the hovers (10 for the name and the create).
        assert!(s.ui.tree.sounds.contains(&10));
    }
}
