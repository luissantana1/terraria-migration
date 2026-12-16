//! The character creation screen's info menu and HSL menu (plan 70, 8g2f: `UICharacterCreation.cs` 848-1180: `MakeInfoMenu`,
//! `UpdateDifficultyDescription`, `MakeHSLMenu`, `CreateHSLSlider`, `GetHSLSliderPosition`, `UpdateHSLValue`,
//! `GetHSLSliderColorAt`, `ApplyPendingColor`, `UpdateHexText`, `GetHexText`), with `ScaledHslToRgb` and `RgbToScaledHsl`
//! (2354-2369).
//!
//! The difficulty buttons (`difficulty_button.rs`) do not write the player: the screen sets `difficulty` from the press and
//! sets each button's selection before the draw.
//!
//! Gaps: the HSL sliders' gamepad setters (`UpdateHSL_H`, `_S`, `_L`) are not ported (decision 127: step 9).

use std::rc::Rc;

use crate::character_creation::{category, element, listen, CharCreationScreen, PendingCharacter, Rgba};
use crate::difficulty_button;
use crate::draw::{color_mul, Assets};
use crate::input::{MouseEvent, MouseKind};
use crate::sliders::{self, BlipColor};
use crate::style::StyleDimension as SD;
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};

/// `ScaledHslToRgb(h, s, l)`: `Main.hslToRgb(h, s, l * 0.85 + 0.15)`.
pub fn scaled_hsl_to_rgb(h: f32, s: f32, l: f32) -> Rgba {
    trs_present::npc_draw::hsl_to_rgb(h, s, l * 0.85 + 0.15)
}

/// `RgbToScaledHsl(color)`: `Main.rgbToHsl`, the luminance unscaled (`(z - 0.15) / 0.85`), clamped to 0..1.
pub fn rgb_to_scaled_hsl(c: Rgba) -> [f32; 3] {
    let mut v = crate::slot::rgb_to_hsl(c);
    v[2] = (v[2] - 0.15) / 0.85;
    [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), v[2].clamp(0.0, 1.0)]
}

/// `GetHexText(color)`: `"#" + color.Hex3().ToUpper()`.
pub fn hex_text(c: Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// The colour field of a picker category (`ApplyPendingColor`'s switch), `None` for the other categories.
pub fn picker_color_mut(p: &mut PendingCharacter, picker: usize) -> Option<&mut Rgba> {
    match picker {
        category::HAIR_COLOR => Some(&mut p.hair_color),
        category::EYE => Some(&mut p.eye_color),
        category::SKIN => Some(&mut p.skin_color),
        category::SHIRT => Some(&mut p.shirt_color),
        category::UNDERSHIRT => Some(&mut p.under_shirt_color),
        category::PANTS => Some(&mut p.pants_color),
        category::SHOES => Some(&mut p.shoe_color),
        _ => None,
    }
}

/// The info menu (`MakeInfoMenu`).
#[derive(Clone, Debug)]
pub struct InfoNodes {
    pub container: NodeId,
    /// `_charName`.
    pub name: NodeId,
    /// The difficulty buttons by difficulty (0 classic, 1 mediumcore, 2 hardcore, 3 creative).
    pub difficulty: [NodeId; 4],
    /// `_difficultyDescriptionText`.
    pub description: NodeId,
}

/// The HSL menu (`MakeHSLMenu`).
#[derive(Clone, Debug)]
pub struct HslNodes {
    pub container: NodeId,
    /// The hue, saturation and luminance sliders.
    pub sliders: [NodeId; 3],
    /// `_hslHexText`.
    pub hex_text: NodeId,
    pub copy_hex: NodeId,
    pub paste_hex: NodeId,
    pub random_color: NodeId,
}

/// `UpdateDifficultyDescription`'s key: `LegacyMenu.31` (classic, and any other value), `.30`, `.29`, `UI.CreativeDescriptionPlayer`.
pub fn difficulty_description_key(difficulty: u8) -> &'static str {
    match difficulty {
        1 => "LegacyMenu.30",
        2 => "LegacyMenu.29",
        3 => "UI.CreativeDescriptionPlayer",
        _ => "LegacyMenu.31",
    }
}

/// `MakeInfoMenu` (C# 848-946). The container is attached (the first `Click_CharInfo` keeps it).
pub(crate) fn make_info_menu(
    tree: &mut ElementTree,
    assets: &Assets,
    texts: &crate::character_creation::CreationTexts,
    colors: &crate::character_list_item::DifficultyColors,
    parent: NodeId,
) -> InfoNodes {
    let container = element(tree, SD::new(0.0, 1.0), SD::new(0.0, 1.0));
    tree.get_mut(container).h_align = 0.5;
    tree.get_mut(container).v_align = 0.0;
    tree.set_padding(container, 10.0);
    tree.get_mut(container).padding[3] = 0.0;
    tree.get_mut(container).padding[1] = 0.0;
    tree.append(parent, container);
    let name = crate::creation_buttons::new_name_button(tree, assets, &texts.get("UI.WorldCreationName"), &texts.get("UI.PlayerEmptyName"), &texts.get("UI.PlayerNameSlot"));
    tree.get_mut(name).width = SD::new(0.0, 1.0);
    tree.get_mut(name).h_align = 0.5;
    tree.append(container, name);
    listen(tree, name, MouseKind::LeftDown);
    let (num, num2, num3) = (4.0f32, 0.0f32, 0.4f32);
    let column = element(tree, SD::new(-num, num3), SD::new(-50.0, 1.0));
    tree.get_mut(column).h_align = 0.0;
    tree.get_mut(column).v_align = 1.0;
    tree.set_padding(column, 0.0);
    tree.append(container, column);
    let sliced = widgets::new_sliced_image(tree, assets, "Images/UI/CharCreation/CategoryPanelHighlight");
    {
        let e = tree.get_mut(sliced);
        e.h_align = 1.0;
        e.v_align = 1.0;
        e.width = SD::new(-num * 2.0, 1.0 - num3);
        e.left = SD::new(-num, 0.0);
        e.height = SD::new(-50.0, 1.0);
    }
    if let Widget::Sliced(s) = &mut tree.get_mut(sliced).widget {
        s.set_slice_depths(10, 10, 10, 10);
        s.color = color_mul([211, 211, 211, 255], 0.7);
    }
    tree.append(container, sliced);
    let num4 = 4.0f32;
    let mk = |tree: &mut ElementTree, title: &str, d: u8, color: Rgba, v_align: f32| {
        let b = difficulty_button::new_difficulty_button(tree, assets, title, d, color);
        let e = tree.get_mut(b);
        e.h_align = 0.0;
        e.v_align = v_align;
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(-num2, 1.0 / num4);
        listen(tree, b, MouseKind::LeftDown);
        b
    };
    let classic = mk(tree, &texts.get("LegacyMenu.26"), 0, [0, 255, 255, 255], 1.0 / (num4 - 1.0));
    let medium = mk(tree, &texts.get("LegacyMenu.25"), 1, colors.medium, 2.0 / (num4 - 1.0));
    let hard = mk(tree, &texts.get("LegacyMenu.24"), 2, colors.hard, 1.0);
    let creative = mk(tree, &texts.get("UI.Creative"), 3, colors.creative, 0.0);
    let description = crate::text::new_ui_text(tree, assets, &texts.get("LegacyMenu.26"), 1.0, false);
    {
        let e = tree.get_mut(description);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(0.0, 1.0);
        e.top = SD::new(15.0, 0.0);
    }
    crate::text::ui_text_set_wrapped(tree, description, true);
    tree.get_mut(description).padding[0] = 20.0;
    tree.get_mut(description).padding[2] = 20.0;
    tree.append(sliced, description);
    tree.append(column, creative);
    tree.append(column, classic);
    tree.append(column, medium);
    tree.append(column, hard);
    InfoNodes { container, name, difficulty: [classic, medium, hard, creative], description }
}

fn small_bottom_button(tree: &mut ElementTree, assets: &Assets, texture: &str, left: f32, parent: NodeId) -> NodeId {
    let b = widgets::new_colored_image_button(tree, assets, texture, true);
    {
        let e = tree.get_mut(b);
        e.v_align = 1.0;
        e.h_align = 0.0;
        e.left = SD::new(left, 0.0);
    }
    listen(tree, b, MouseKind::LeftDown);
    tree.append(parent, b);
    b
}

/// `MakeHSLMenu` (C# 970-1013). The container is not attached (a colour category attaches it).
pub(crate) fn make_hsl_menu(tree: &mut ElementTree, assets: &Assets, parent: NodeId) -> HslNodes {
    let container = element(tree, SD::new(220.0, 0.0), SD::new(158.0, 0.0));
    tree.get_mut(container).h_align = 0.5;
    tree.get_mut(container).v_align = 0.0;
    tree.set_padding(container, 0.0);
    tree.append(parent, container);
    let panel = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(panel);
        e.width = SD::new(220.0, 0.0);
        e.height = SD::new(104.0, 0.0);
        e.h_align = 0.5;
        e.v_align = 0.0;
        e.top = SD::new(10.0, 0.0);
    }
    tree.set_padding(panel, 0.0);
    tree.get_mut(panel).padding[1] = 3.0;
    tree.append(container, panel);
    let mut sl = [0; 3];
    for (id, s) in sl.iter_mut().enumerate() {
        // `CreateHSLSlider` (C# 1020-1030).
        let n = sliders::new_colored_slider(tree, assets, 0.0, true, None, [0, 0, 0, 0]);
        {
            let e = tree.get_mut(n);
            e.v_align = 0.0;
            e.h_align = 0.0;
            e.width = SD::new(-10.0, 1.0);
            e.top = SD::new((30 * id as i32) as f32, 0.0);
        }
        listen(tree, n, MouseKind::LeftDown);
        tree.append(panel, n);
        *s = n;
    }
    let hex_panel = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(hex_panel);
        e.v_align = 1.0;
        e.h_align = 1.0;
        e.width = SD::new(100.0, 0.0);
        e.height = SD::new(32.0, 0.0);
    }
    let hex = crate::text::new_ui_text(tree, assets, "FFFFFF", 1.0, false);
    tree.get_mut(hex).v_align = 0.5;
    tree.get_mut(hex).h_align = 0.5;
    tree.append(hex_panel, hex);
    tree.append(container, hex_panel);
    let copy_hex = small_bottom_button(tree, assets, "Images/UI/CharCreation/Copy", 0.0, container);
    let paste_hex = small_bottom_button(tree, assets, "Images/UI/CharCreation/Paste", 40.0, container);
    let random_color = small_bottom_button(tree, assets, "Images/UI/CharCreation/Randomize", 80.0, container);
    tree.remove(container);
    HslNodes { container, sliders: sl, hex_text: hex, copy_hex, paste_hex, random_color }
}

impl CharCreationScreen {
    /// `UpdateDifficultyDescription` (C# 948-968).
    pub(crate) fn update_difficulty_description(&mut self) {
        let text = self.texts.get(difficulty_description_key(self.player.difficulty));
        let id = self.info.description;
        crate::text::ui_text_set_text(&mut self.ui.tree, id, &text);
    }

    /// The difficulty buttons' presses (`UIDifficultyButton.LeftMouseDown`: the tick and `_player.difficulty`, then the base:
    /// `UpdateDifficultyDescription`).
    pub(crate) fn handle_difficulty(&mut self, ev: &MouseEvent) -> bool {
        if ev.kind != MouseKind::LeftDown || !self.info.difficulty.contains(&ev.listening) {
            return false;
        }
        if let Some(d) = difficulty_button::left_down(&mut self.ui.tree, ev.listening) {
            self.player.difficulty = d;
        }
        self.update_difficulty_description();
        true
    }

    /// The difficulty buttons' selection before the draw (`_player.difficulty == _difficulty`).
    pub(crate) fn prepare_difficulty_buttons(&mut self) {
        for (d, &b) in self.info.difficulty.iter().enumerate() {
            difficulty_button::set_selected(&mut self.ui.tree, b, self.player.difficulty as usize == d);
        }
    }

    /// `GetHSLSliderPosition` (C# 1054-1063).
    pub(crate) fn hsl_slider_position(&self, id: usize) -> f32 {
        self.state.current_hsl.get(id).copied().unwrap_or(1.0)
    }

    /// The HSL sliders' getter values and colour bars before the draw (`GetHSLSliderPosition`, `GetHSLSliderColorAt`, C#
    /// 1130-1139: the hue bar at full saturation and half luminance, the other two at the current values).
    pub(crate) fn prepare_hsl_sliders(&mut self) {
        let [h, s, l] = self.state.current_hsl;
        let blips: [BlipColor; 3] = [
            BlipColor(Rc::new(|x: f32| scaled_hsl_to_rgb(x, 1.0, 0.5))),
            BlipColor(Rc::new(move |x: f32| scaled_hsl_to_rgb(h, x, l))),
            BlipColor(Rc::new(move |x: f32| scaled_hsl_to_rgb(h, s, x))),
        ];
        for (i, b) in blips.into_iter().enumerate() {
            let v = self.hsl_slider_position(i);
            if let Widget::ColoredSlider(sl) = &mut self.ui.tree.get_mut(self.hsl.sliders[i]).widget {
                sl.value = v;
                sl.blip = b;
            }
        }
    }

    /// `ApplyPendingColor` (C# 1141-1167).
    pub(crate) fn apply_pending_color(&mut self, c: Rgba) {
        if let Some(f) = picker_color_mut(&mut self.player, self.state.selected_picker) {
            *f = c;
        }
    }

    /// `UpdateHexText` (C# 1169-1172).
    pub(crate) fn update_hex_text(&mut self, c: Rgba) {
        let id = self.hsl.hex_text;
        crate::text::ui_text_set_text(&mut self.ui.tree, id, &hex_text(c));
    }

    /// `UpdateHSLValue(id, value)` (C# 1065-1088): the component set, the colour applied to the player and the selected picker
    /// (and the hair style button for the hair colour), the hex text.
    pub(crate) fn update_hsl_value(&mut self, id: usize, value: f32) {
        self.state.current_hsl[id] = value;
        let [h, s, l] = self.state.current_hsl;
        let color = scaled_hsl_to_rgb(h, s, l);
        self.apply_pending_color(color);
        if let Some(p) = self.categories.pickers.get(self.state.selected_picker).copied().flatten() {
            if let Widget::ColoredImageButton(c) = &mut self.ui.tree.get_mut(p).widget {
                c.color = color;
            }
        }
        if self.state.selected_picker == category::HAIR_COLOR {
            if let Widget::ColoredImageButton(c) = &mut self.ui.tree.get_mut(self.categories.hair_style).widget {
                c.color = color;
            }
        }
        self.update_hex_text(color);
    }

    /// The HSL sliders' presses: `Click_ColorPicker` (the tick; the target is never a picker, so no selection).
    pub(crate) fn handle_hsl_slider_press(&mut self, ev: &MouseEvent) -> bool {
        if ev.kind == MouseKind::LeftDown && self.hsl.sliders.contains(&ev.listening) {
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
    use crate::creation_info::*;

    #[test]
    fn the_info_menu_layout_follows_make_info_menu() {
        let s = screen();
        let t = s.tree();
        let c = t.inner_dimensions(s.info.container);
        assert_eq!(c.width, 480.0, "500 less 10 on each side");
        let n = t.dimensions(s.info.name);
        assert_eq!((n.width, n.height, n.y), (480.0, 40.0, c.y));
        // The difficulty column: 40 percent less 4 wide, 50 shorter; the buttons a quarter of it each, creative at the top.
        let col = t.dimensions(t.get(s.info.difficulty[0]).parent.unwrap());
        assert_eq!((col.width, col.height), (480.0 * 0.4 - 4.0, c.height - 50.0));
        let ys: Vec<f32> = [3usize, 0, 1, 2].iter().map(|&d| t.dimensions(s.info.difficulty[d]).y - col.y).collect();
        let q = col.height / 4.0;
        assert_eq!(ys, vec![0.0, (col.height - q) / 3.0, (col.height - q) * 2.0 / 3.0, col.height - q]);
        let sl = t.dimensions(t.get(s.info.description).parent.unwrap());
        assert_eq!((sl.x + sl.width, sl.width), (c.x + c.width - 4.0, 480.0 * 0.6 - 8.0));
    }

    #[test]
    fn a_difficulty_press_sets_the_difficulty_and_the_description() {
        let mut s = screen();
        let hard = s.info.difficulty[2];
        fire(&mut s, ev(crate::input::MouseKind::LeftDown, hard, hard), "", &mut rng());
        assert_eq!(s.player.difficulty, 2);
        match &s.tree().get(s.info.description).widget {
            crate::widgets::Widget::Text(t) => assert_eq!(t.text, "LegacyMenu.29"),
            _ => panic!(),
        }
        assert_eq!(s.ui.tree.sounds, vec![12, 12], "the build's Click_CharInfo tick, then the press");
        s.prepare_difficulty_buttons();
        match &s.tree().get(hard).widget {
            crate::widgets::Widget::DifficultyButton(b) => assert!(b.selected),
            _ => panic!(),
        }
    }

    #[test]
    fn the_hsl_round_trip_and_the_hex_text() {
        for c in [[215u8, 90, 55, 255], [255, 125, 90, 255], [105, 90, 75, 255], [175, 165, 140, 255], [160, 180, 215, 255], [255, 230, 175, 255], [160, 105, 60, 255], [0, 0, 0, 255], [255, 255, 255, 255], [12, 200, 99, 255]] {
            let hsl = rgb_to_scaled_hsl(c);
            assert!(hsl.iter().all(|v| (0.0..=1.0).contains(v)));
            let back = scaled_hsl_to_rgb(hsl[0], hsl[1], hsl[2]);
            // Black's luminance is below the scale's 0.15 floor: it comes back as the darkest grey of the scale.
            if c == [0, 0, 0, 255] {
                assert_eq!(back, [38, 38, 38, 255]);
            } else {
                for i in 0..3 {
                    assert!((back[i] as i32 - c[i] as i32).abs() <= 1, "{c:?} -> {back:?}");
                }
            }
        }
        assert_eq!(hex_text([215, 90, 5, 255]), "#D75A05");
    }

    #[test]
    fn an_hsl_set_colours_the_player_the_picker_and_the_hair_button() {
        let mut s = screen();
        s.state.selected_picker = category::HAIR_COLOR;
        s.state.current_hsl = [0.0, 1.0, 0.5];
        s.update_hsl_value(0, 0.5);
        let c = scaled_hsl_to_rgb(0.5, 1.0, 0.5);
        assert_eq!(s.player.hair_color, c);
        for id in [s.categories.pickers[category::HAIR_COLOR].unwrap(), s.categories.hair_style] {
            match &s.tree().get(id).widget {
                crate::widgets::Widget::ColoredImageButton(b) => assert_eq!(b.color, c),
                _ => panic!(),
            }
        }
        match &s.tree().get(s.hsl.hex_text).widget {
            crate::widgets::Widget::Text(t) => assert_eq!(t.text, hex_text(c)),
            _ => panic!(),
        }
    }
}
