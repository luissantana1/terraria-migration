//! The character creation screen's pitch slider, voice hooks and categories bar (plan 70, 8g2e: `UICharacterCreation.cs`
//! 650-847: `PitchSliderUpdate`, `PitchChanged`, `RemapPitchSliderKnob`, `SetPitchSlider_Keyboard`, `GetPitchSlider`,
//! `voiceNumber_OnUpdate`, `voiceIcon_OnUpdate`, `MakeCategoriesBar`, `_clothingStylesCategoryButton_OnUpdate`,
//! `UpdateHelpGlyphs`, `CreateColorPicker`, `CreatePickerWithoutClick`), with `PlayVoicePreview` (1518-1528), `Click_VoicePitch`
//! (1015-1018) and `UpdateColorPickers` (1866-1877), which these call.
//!
//! The voice preview (`_player.PlayHurtSound()`) is the out event [`CreationOut::VoicePreview`], once per frame.
//!
//! Gaps: `SetPitchSlider_GamePad` and the HSL sliders' gamepad setters are not ported (decision 127: step 9); the help glyphs
//! are gamepad-only (`UpdateHelpGlyphs` sets them empty on the keyboard), so they are built empty (vanilla builds them with the
//! `HotbarMinus` tag and clears them on the first update).

use crate::character_creation::{category, listen, CharCreationScreen, CreationOut, Rgba};
use crate::creation_cloth::{remap, separator_color, tex_frame};
use crate::draw::Assets;
use crate::input::{MouseEvent, MouseKind};
use crate::style::StyleDimension as SD;
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};

/// `PlayerVoiceID.VariantOrder`.
pub const VOICE_VARIANT_ORDER: [i32; 3] = [1, 2, 3];

/// `PlayerVoiceID.Sets.Colors`: white, then `CornflowerBlue`, `HotPink`, `LimeGreen` for the voices 1-3.
pub fn voice_color(variant: i32) -> Rgba {
    match variant {
        1 => [100, 149, 237, 255],
        2 => [255, 105, 180, 255],
        3 => [50, 205, 50, 255],
        _ => [255; 4],
    }
}

/// `RemapPitchSliderKnob` (C# 680-684): 20 steps, `Math.Round` (ties to even) of the double.
pub fn remap_pitch_slider_knob(v: f32) -> f32 {
    ((v * 20.0) as f64).round_ties_even() as f32 / 20.0
}

/// The categories bar (`MakeCategoriesBar`).
#[derive(Clone, Debug)]
pub struct CategoryNodes {
    /// `_colorPickers` (the slots 3-9 are set).
    pub pickers: [Option<NodeId>; category::COUNT],
    pub clothing: NodeId,
    pub hair_style: NodeId,
    pub char_info: NodeId,
    /// `_characterPreviewLayers` (the seven colour layers of the clothing button).
    pub layers: [NodeId; 7],
    pub help_left: NodeId,
    pub help_right: NodeId,
}

const X_START: f32 = -240.0;
const X_PER_ID: f32 = 48.0;

/// `CreatePickerWithoutClick` (C# 838-845): a large coloured image button at `-240 + id * 48` from the middle.
fn picker_without_click(tree: &mut ElementTree, assets: &Assets, id: usize, texture: &str) -> NodeId {
    let b = widgets::new_colored_image_button(tree, assets, texture, false);
    let e = tree.get_mut(b);
    e.v_align = 0.0;
    e.h_align = 0.0;
    e.left = SD::new(X_START + id as f32 * X_PER_ID, 0.5);
    listen(tree, b, MouseKind::LeftDown);
    b
}

/// `MakeCategoriesBar` (C# 732-804); `UpdateColorPickers` is run by the caller after (the player's colours).
pub(crate) fn make_categories_bar(tree: &mut ElementTree, assets: &Assets, bar: NodeId) -> CategoryNodes {
    let mut pickers = [None; category::COUNT];
    for (id, tex) in [
        (category::HAIR_COLOR, "Images/UI/CharCreation/ColorHair"),
        (category::EYE, "Images/UI/CharCreation/ColorEye"),
        (category::SKIN, "Images/UI/CharCreation/ColorSkin"),
        (category::SHIRT, "Images/UI/CharCreation/ColorShirt"),
        (category::UNDERSHIRT, "Images/UI/CharCreation/ColorUndershirt"),
        (category::PANTS, "Images/UI/CharCreation/ColorPants"),
        (category::SHOES, "Images/UI/CharCreation/ColorShoes"),
    ] {
        let b = picker_without_click(tree, assets, id, tex);
        pickers[id] = Some(b);
        tree.append(bar, b);
    }
    let eye_back = assets.get("Images/UI/CharCreation/ColorEyeBack");
    if let Widget::ColoredImageButton(c) = &mut tree.get_mut(pickers[category::EYE].unwrap()).widget {
        c.middle = Some(eye_back);
    }
    let clothing = picker_without_click(tree, assets, category::CLOTHING, "Images/UI/CharCreation/ClothStyleMale");
    tree.append(bar, clothing);
    if let Widget::ColoredImageButton(c) = &mut tree.get_mut(clothing).widget {
        c.color = [0, 0, 0, 0];
    }
    let tex = assets.get("Images/UI/CharCreation/ColorCharacter");
    let mut layers = [0; 7];
    for (i, l) in layers.iter_mut().enumerate() {
        let f = widgets::new_image_framed(tree, assets, "Images/UI/CharCreation/ColorCharacter", tex_frame(tex.size, 1, 7, 0, i as i32));
        tree.get_mut(f).h_align = 0.5;
        tree.get_mut(f).v_align = 0.5;
        tree.append(clothing, f);
        *l = f;
    }
    let hair_style = picker_without_click(tree, assets, category::HAIR_STYLE, "Images/UI/CharCreation/HairStyle_Hair");
    let arrow = assets.get("Images/UI/CharCreation/HairStyle_Arrow");
    if let Widget::ColoredImageButton(c) = &mut tree.get_mut(hair_style).widget {
        c.middle = Some(arrow);
    }
    tree.append(bar, hair_style);
    let char_info = picker_without_click(tree, assets, category::CHAR_INFO, "Images/UI/CharCreation/CharInfo");
    tree.append(bar, char_info);
    let sep = widgets::new_horizontal_separator(tree, assets, true);
    {
        let e = tree.get_mut(sep);
        e.width = SD::new(-25.0, 1.0);
        e.top = SD::new(6.0, 0.0);
        e.left = SD::new(-2.5, 0.0);
        e.v_align = 1.0;
        e.h_align = 0.5;
    }
    if let Widget::HSeparator(s) = &mut tree.get_mut(sep).widget {
        s.color = separator_color();
    }
    tree.append(bar, sep);
    let num = 21.0f32;
    let help_left = crate::text::new_ui_text(tree, assets, "", 1.0, false);
    {
        let e = tree.get_mut(help_left);
        e.left = SD::new(-num, 0.0);
        e.v_align = 0.5;
        e.top = SD::new(-4.0, 0.0);
    }
    tree.append(bar, help_left);
    let help_right = crate::text::new_ui_text(tree, assets, "", 1.0, false);
    {
        let e = tree.get_mut(help_right);
        e.h_align = 1.0;
        e.left = SD::new(12.0 + num, 0.0);
        e.v_align = 0.5;
        e.top = SD::new(-4.0, 0.0);
    }
    tree.append(bar, help_right);
    CategoryNodes { pickers, clothing, hair_style, char_info, layers, help_left, help_right }
}

fn set_button_color(tree: &mut ElementTree, id: NodeId, color: Rgba) {
    if let Widget::ColoredImageButton(c) = &mut tree.get_mut(id).widget {
        c.color = color;
    }
}

impl CharCreationScreen {
    /// Whether the element is in the screen's live tree (vanilla's `Update` reaches only attached elements).
    pub(crate) fn is_attached(&self, mut id: NodeId) -> bool {
        loop {
            if id == self.root {
                return true;
            }
            match self.ui.tree.get(id).parent {
                Some(p) => id = p,
                None => return false,
            }
        }
    }

    /// `UpdateColorPickers` (C# 1866-1877): the seven pickers and the hair style button in the player's colours.
    pub(crate) fn update_color_pickers(&mut self) {
        let p = self.player.clone();
        let c = self.categories.pickers;
        let tree = &mut self.ui.tree;
        set_button_color(tree, c[category::HAIR_COLOR].unwrap(), p.hair_color);
        set_button_color(tree, self.categories.hair_style, p.hair_color);
        set_button_color(tree, c[category::EYE].unwrap(), p.eye_color);
        set_button_color(tree, c[category::SKIN].unwrap(), p.skin_color);
        set_button_color(tree, c[category::SHIRT].unwrap(), p.shirt_color);
        set_button_color(tree, c[category::UNDERSHIRT].unwrap(), p.under_shirt_color);
        set_button_color(tree, c[category::PANTS].unwrap(), p.pants_color);
        set_button_color(tree, c[category::SHOES].unwrap(), p.shoe_color);
    }

    /// `PlayVoicePreview` (C# 1518-1528): once per frame, the hurt sound of the voice.
    pub(crate) fn play_voice_preview(&mut self) {
        if !self.state.played_voice_this_frame {
            self.state.played_voice_this_frame = true;
            self.out.push(CreationOut::VoicePreview {
                voice_variant: self.player.voice_variant,
                voice_pitch_offset: self.player.voice_pitch_offset,
                male: self.player.male(),
            });
        }
    }

    /// `PitchChanged` (C# 659-663).
    fn pitch_changed(&mut self) {
        self.state.pitch_changed = true;
        self.state.pitch_changed_cooldown = 3;
    }

    /// `SetPitchSlider_Keyboard(amount)` (C# 686-697): the knob step, the pitch set, the cooldown reset, and a change starts the
    /// preview countdown.
    pub(crate) fn set_pitch_slider_keyboard(&mut self, amount: f32) {
        let amount = remap_pitch_slider_knob(amount);
        let old = self.player.voice_pitch_offset;
        let v = remap(amount, 0.0, 1.0, -1.0, 1.0);
        self.player.voice_pitch_offset = v;
        self.state.pitch_amount = v;
        self.state.pitch_changed_cooldown = 3;
        if old != self.player.voice_pitch_offset {
            self.pitch_changed();
        }
    }

    /// `GetPitchSlider` (C# 699-702).
    pub(crate) fn get_pitch_slider(&self) -> f32 {
        remap(remap_pitch_slider_knob(self.state.pitch_amount), -1.0, 1.0, 0.0, 1.0)
    }

    /// The categories bar's and the voice elements' `OnUpdate` hooks (C# 650-657, 716-731, 806-829), each only while attached.
    pub(crate) fn on_update_voice_and_categories(&mut self) {
        // `UpdateHelpGlyphs` (the keyboard: both empty).
        if self.is_attached(self.top) {
            let (l, r) = (self.categories.help_left, self.categories.help_right);
            crate::text::ui_text_set_text(&mut self.ui.tree, l, "");
            crate::text::ui_text_set_text(&mut self.ui.tree, r, "");
            // `_clothingStylesCategoryButton_OnUpdate`: the seven layers in the player's colours.
            let p = &self.player;
            let colors = [p.hair_color, p.eye_color, p.skin_color, p.shirt_color, p.under_shirt_color, p.pants_color, p.shoe_color];
            for (i, &l) in self.categories.layers.iter().enumerate() {
                if let Widget::ImageFramed(f) = &mut self.ui.tree.get_mut(l).widget {
                    f.color = colors[i];
                }
            }
        }
        if self.is_attached(self.cloth.voice_play) {
            // `voiceIcon_OnUpdate` and `voiceNumber_OnUpdate`.
            let c = voice_color(self.player.voice_variant);
            if let Widget::Image(img) = &mut self.ui.tree.get_mut(self.cloth.voice_icon).widget {
                img.color = c;
            }
            let num = VOICE_VARIANT_ORDER.iter().position(|&v| v == self.player.voice_variant).unwrap_or(0);
            let n = self.cloth.voice_number;
            crate::text::ui_text_set_text(&mut self.ui.tree, n, &(num + 1).to_string());
        }
        // `PitchSliderUpdate` (C# 650-657): the countdown decrements only while a change is pending.
        if self.is_attached(self.cloth.pitch_slider) && self.state.pitch_changed {
            self.state.pitch_changed_cooldown -= 1;
            if self.state.pitch_changed_cooldown <= 0 {
                self.state.pitch_changed = false;
                self.play_voice_preview();
            }
        }
    }

    /// The pitch slider's getter value before the draw (`_getStatusTextAct`).
    pub(crate) fn prepare_pitch_slider(&mut self) {
        let v = self.get_pitch_slider();
        if let Widget::ColoredSlider(s) = &mut self.ui.tree.get_mut(self.cloth.pitch_slider).widget {
            s.value = v;
        }
    }

    /// `Click_VoicePitch` (C# 1015-1018): the tick on a press of the pitch slider.
    pub(crate) fn handle_pitch_press(&mut self, ev: &MouseEvent) -> bool {
        if ev.kind == MouseKind::LeftDown && ev.listening == self.cloth.pitch_slider {
            self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use crate::character_creation::test_support::*;
    use crate::character_creation::*;
    use crate::creation_voice::*;

    #[test]
    fn the_categories_bar_puts_each_button_48_apart_from_the_middle() {
        let s = screen();
        let t = s.tree();
        let bar = t.inner_dimensions(s.top);
        let x = |id: NodeId| t.dimensions(id).x - bar.x;
        assert_eq!(x(s.categories.char_info), 10.0, "250 - 240");
        assert_eq!(x(s.categories.clothing), 58.0);
        assert_eq!(x(s.categories.hair_style), 106.0);
        assert_eq!(x(s.categories.pickers[category::SHOES].unwrap()), 10.0 + 9.0 * 48.0);
        assert!(s.categories.pickers[0..3].iter().all(|p| p.is_none()));
        // The pickers show the player's colours.
        match &t.get(s.categories.pickers[category::SKIN].unwrap()).widget {
            crate::widgets::Widget::ColoredImageButton(c) => assert_eq!(c.color, s.player.skin_color),
            _ => panic!(),
        }
    }

    #[test]
    fn the_pitch_slider_steps_by_a_tenth_and_previews_after_three_updates() {
        let mut s = screen();
        s.ui.tree.append(s.middle, s.cloth.container);
        s.set_pitch_slider_keyboard(0.76);
        assert_eq!(s.player.voice_pitch_offset, remap(0.75, 0.0, 1.0, -1.0, 1.0));
        assert_eq!(s.state.pitch_amount, 0.5);
        assert!(s.state.pitch_changed);
        assert_eq!(s.get_pitch_slider(), 0.75);
        let mut outs = Vec::new();
        for _ in 0..3 {
            s.state.played_voice_this_frame = false;
            s.on_update_voice_and_categories();
            outs.push(std::mem::take(&mut s.out).len());
        }
        assert_eq!(outs, vec![0, 0, 1]);
        // The same value again: no change, no countdown.
        s.set_pitch_slider_keyboard(0.75);
        assert!(!s.state.pitch_changed);
        assert_eq!(remap_pitch_slider_knob(0.025), 0.0, "0.5 rounds to even");
    }

    #[test]
    fn the_voice_hooks_show_the_voice_number_and_colour() {
        let mut s = screen();
        s.ui.tree.append(s.middle, s.cloth.container);
        s.player.voice_variant = 3;
        s.on_update_voice_and_categories();
        match &s.tree().get(s.cloth.voice_number).widget {
            crate::widgets::Widget::Text(t) => assert_eq!(t.text, "3"),
            _ => panic!(),
        }
        match &s.tree().get(s.cloth.voice_icon).widget {
            crate::widgets::Widget::Image(i) => assert_eq!(i.color, [50, 205, 50, 255]),
            _ => panic!(),
        }
        s.play_voice_preview();
        s.play_voice_preview();
        assert_eq!(s.out, vec![CreationOut::VoicePreview { voice_variant: 3, voice_pitch_offset: 0.0, male: true }]);
    }
}
