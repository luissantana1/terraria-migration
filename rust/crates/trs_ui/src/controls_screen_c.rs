//! `UIManageControls` 751-960 (plan 70, 8g4e): the snap and radial clicks, the keyboard and gamepad buttons, the gameplay and UI
//! buttons, the four border managers, the glyph style, the profile button, the faded back button, the back click and `Draw`
//! (the draw is in [`crate::controls_screen`]).
//!
//! Every write to the profile is an out event ([`ControlsOut`]); the screen's own state (`OnKeyboard`, `OnGameplay`, the button
//! frames and the border colours) changes here. Sounds go to `ElementTree::sounds`.

use crate::bestiary_info::FANCY_MOUSE_OVER;
use crate::bestiary_screen::set_panel_colors;
use crate::controls_screen::{
    frame_of, ButtonControlMode, ControlsScreen, DashPreference, InputMode, ItemSlot, ItemSpec, BLACK, SILVER,
};
use crate::draw::color_mul;
use crate::input::{MouseEvent, MouseKind};
use crate::tree::NodeId;
use crate::user_interface::FrameInput;
use crate::widgets::{self, Widget};

/// Which group a reset button restores (`sp9` to `sp13`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetGroup {
    Gameplay,
    Hotbar,
    Map,
    Gamepad,
    GamepadAdvanced,
}

/// The D-pad layouts of the `sp1` and `sp2` toggles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DpadKind {
    Snap,
    Radial,
}

/// The thumbstick invert toggles `sp14` to `sp17`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stick {
    LeftX,
    LeftY,
    RightX,
    RightY,
}

/// A profile option the screen toggles (the new value is worked out here from the caller's values).
#[derive(Clone, Debug, PartialEq)]
pub enum ControlsOption {
    /// `sp1` and `sp2`: with `enable` the four D-pad binds of that layout are set to Up, Right, Down, Left in both gamepad modes
    /// and the other layout's four are cleared; without it the layout's four are cleared.
    DpadLayout { which: DpadKind, enable: bool },
    /// `sp14` to `sp17`: the invert flag becomes `value`.
    ThumbstickInvert { stick: Stick, value: bool },
    /// `sp20`: `Player.Settings.DashControl` becomes `value`.
    DashControl { value: DashPreference },
    /// `sp21` (keyboard) and `sp22` (gamepad): `Utils.CycleControlControl_OffOnClickHold`.
    PanControl { gamepad: bool, value: ButtonControlMode },
    /// The glyph style button: `GlyphTagHandler.GlyphStyle` (-1 to 2, wrapping from 2 to -1).
    GlyphStyle { value: i32 },
}

/// The out events of the screen (the host and step 9 perform them).
#[derive(Clone, Debug, PartialEq)]
pub enum ControlsOut {
    /// `Main.menuMode = 1127` and `IngameFancyUI.Close()`.
    Back { menu_mode: i32 },
    /// `PlayerInput.SetSelectedProfile(name)`: the next profile of `Profiles.Keys` after the current one (wrapping).
    SwitchProfile { name: String },
    /// A bind item was clicked: `PlayerInput.ListenFor(bind, mode)`; `bind_name` is `None` when the profile cannot be edited
    /// (vanilla calls `ListenFor(null, mode)`), and nothing is emitted when the bind is already being listened for. Vanilla has no
    /// per-slot choice: the key list of the bind is one item.
    BeginRebind { bind_name: Option<String>, input_mode: InputMode },
    /// `sp9` to `sp13`: `CurrentProfile.Copy*SettingsFrom(OriginalProfiles[source_profile], input_mode)`.
    ResetToDefaults { group: ResetGroup, source_profile: String, input_mode: InputMode },
    ToggleOption(ControlsOption),
    /// 8g4g: a slider item was dragged (`UIKeybindingSliderItem`'s `_SlideKeyboardAction`): the setting with its new value.
    Slider(crate::controls_items::SliderChange),
}

/// `ButtonControlMode` after `CycleControlControl_OffOnClickHold`: Hold, Click, OnAlways, OffAlways, then Hold again (the default
/// branch, which `OffAlways` reaches, goes to Hold).
pub fn cycle_pan(mode: ButtonControlMode) -> ButtonControlMode {
    match mode {
        ButtonControlMode::Hold => ButtonControlMode::Click,
        ButtonControlMode::Click => ButtonControlMode::OnAlways,
        ButtonControlMode::OnAlways => ButtonControlMode::OffAlways,
        ButtonControlMode::OffAlways => ButtonControlMode::Hold,
    }
}

/// `controllerGlyphStyle()`'s label (C# 903-912): -1 auto, 1 PlayStation, 2 Switch, else Xbox.
pub fn glyph_style_text(texts: &crate::controls_screen::ControlsTexts, style: i32) -> String {
    match style {
        -1 => texts.glyph_auto.clone(),
        1 => texts.glyph_playstation.clone(),
        2 => texts.glyph_switch.clone(),
        _ => texts.glyph_xbox.clone(),
    }
}

impl ControlsScreen {
    /// `Update`: the interface's mouse, then the screen's mapping of the events.
    pub fn update(&mut self, input: &FrameInput) -> Vec<ControlsOut> {
        self.ui.events.clear();
        self.ui.update(input);
        self.caret.tick(&mut self.ui.tree, input, self.values.listening_trigger.is_none());
        let events = std::mem::take(&mut self.ui.events);
        let mut out = Vec::new();
        for ev in &events {
            self.handle(ev, &mut out);
        }
        out
    }

    pub(crate) fn handle(&mut self, ev: &MouseEvent, out: &mut Vec<ControlsOut>) {
        let (k, l, t) = (ev.kind, ev.listening, ev.target);
        if l == self.button_keyboard || l == self.button_gamepad {
            self.device_event(k, l == self.button_keyboard);
        } else if l == self.button_vs1 || l == self.button_vs2 {
            self.mode_event(k, l == self.button_vs1);
        } else if l == self.button_back {
            match k {
                MouseKind::MouseOver => {
                    self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
                    self.set_target_panel(t, [73, 94, 171, 255], FANCY_MOUSE_OVER);
                }
                MouseKind::MouseOut => self.set_target_panel(t, color_mul([63, 82, 151, 255], 0.7), BLACK),
                MouseKind::LeftClick => out.push(ControlsOut::Back { menu_mode: 1127 }),
                _ => {}
            }
        } else if k == MouseKind::LeftClick {
            if let Some(spec) = self.specs.get(&l).cloned() {
                self.item_click(&spec, out);
            }
        }
    }

    /// `FadedMouseOver` and `FadedMouseOut` colour the event's target, cast to a panel.
    fn set_target_panel(&mut self, target: NodeId, background: [u8; 4], border: [u8; 4]) {
        if matches!(self.ui.tree.get(target).widget, Widget::Panel(_) | Widget::TextPanel(_)) {
            set_panel_colors(&mut self.ui.tree, target, background, border);
        }
    }

    fn set_image_color(&mut self, id: NodeId, color: [u8; 4]) {
        if let Widget::ImageFramed(f) = &mut self.ui.tree.get_mut(id).widget {
            f.color = color;
        }
    }

    /// `SetFrame(rect)`: the frame, and the size of the frame.
    fn set_frame(&mut self, id: NodeId, frame: [i32; 4]) {
        if let Widget::ImageFramed(f) = &mut self.ui.tree.get_mut(id).widget {
            f.frame = frame;
        }
        widgets::set_size(&mut self.ui.tree, id, frame[2] as f32, frame[3] as f32);
    }

    fn selected_color(selected: bool) -> [u8; 4] {
        if selected {
            SILVER
        } else {
            BLACK
        }
    }

    /// The keyboard and gamepad buttons (C# 823-861): the click swaps the frames and the device, then refills the list; the
    /// border handlers keep the selected device's border silver, the other black, and the hovered one in `OurFavoriteColor`.
    fn device_event(&mut self, kind: MouseKind, keyboard: bool) {
        let tex = self.assets.get("Images/UI/Settings_Inputs");
        match kind {
            MouseKind::LeftClick => {
                let (kb, gp) = if keyboard { (frame_of(tex, 2, 2, 0, 0), frame_of(tex, 2, 2, 1, 1)) } else { (frame_of(tex, 2, 2, 0, 1), frame_of(tex, 2, 2, 1, 0)) };
                self.set_frame(self.button_keyboard, kb);
                self.set_frame(self.button_gamepad, gp);
                self.state.on_keyboard = keyboard;
                self.fill_list();
            }
            MouseKind::MouseOver | MouseKind::MouseOut => {
                let over = kind == MouseKind::MouseOver;
                let on_kb = self.state.on_keyboard;
                let (hot, other, hot_selected, other_selected) = if keyboard { (self.button_border1, self.button_border2, on_kb, !on_kb) } else { (self.button_border2, self.button_border1, !on_kb, on_kb) };
                // Over: the other border by its selection (silver or black), this one in `OurFavoriteColor`. Out: both by
                // their selection.
                self.set_image_color(other, Self::selected_color(other_selected));
                let c = if over { self.our_favorite } else { Self::selected_color(hot_selected) };
                self.set_image_color(hot, c);
            }
            _ => {}
        }
    }

    /// The gameplay and UI buttons (C# 863-901), the same as [`Self::device_event`] for `OnGameplay`.
    fn mode_event(&mut self, kind: MouseKind, gameplay: bool) {
        let tex = self.assets.get("Images/UI/Settings_Inputs_2");
        match kind {
            MouseKind::LeftClick => {
                let (a, b) = if gameplay { (frame_of(tex, 2, 2, 0, 0), frame_of(tex, 2, 2, 1, 1)) } else { (frame_of(tex, 2, 2, 0, 1), frame_of(tex, 2, 2, 1, 0)) };
                self.set_frame(self.button_vs1, a);
                self.set_frame(self.button_vs2, b);
                self.state.on_gameplay = gameplay;
                self.fill_list();
            }
            MouseKind::MouseOver | MouseKind::MouseOut => {
                let over = kind == MouseKind::MouseOver;
                let on_gp = self.state.on_gameplay;
                let (hot, other, hot_selected, other_selected) =
                    if gameplay { (self.button_border_vs1, self.button_border_vs2, on_gp, !on_gp) } else { (self.button_border_vs2, self.button_border_vs1, !on_gp, on_gp) };
                self.set_image_color(other, Self::selected_color(other_selected));
                let c = if over { self.our_favorite } else { Self::selected_color(hot_selected) };
                self.set_image_color(hot, c);
            }
            _ => {}
        }
    }

    /// The left click of an item or a header button.
    fn item_click(&mut self, spec: &ItemSpec, out: &mut Vec<ControlsOut>) {
        let allow = self.values.allow_editing;
        match spec.slot {
            ItemSlot::HeaderGlyphStyle => {
                // `GlyphStyle++`, then above 2 back to -1.
                let mut v = self.values.glyph_style + 1;
                if v > 2 {
                    v = -1;
                }
                out.push(ControlsOut::ToggleOption(ControlsOption::GlyphStyle { value: v }));
                return;
            }
            ItemSlot::HeaderProfile => {
                // `Profiles.Keys.IndexOf(name) + 1`, wrapping; a name that is not found gives index 0.
                let names = &self.values.profile_names;
                if names.is_empty() {
                    return;
                }
                let mut n = names.iter().position(|x| *x == self.values.profile_name).map(|i| i as i32).unwrap_or(-1) + 1;
                if n >= names.len() as i32 {
                    n -= names.len() as i32;
                }
                out.push(ControlsOut::SwitchProfile { name: names[n as usize].clone() });
                return;
            }
            ItemSlot::Binding => {}
        }
        let toggle = |o: ControlsOption| ControlsOut::ToggleOption(o);
        match spec.bind.as_str() {
            "sp1" | "sp2" if allow => {
                let kind = if spec.bind == "sp1" { DpadKind::Snap } else { DpadKind::Radial };
                self.ui.tree.sounds.push(12);
                let on = if kind == DpadKind::Snap { self.values.bindings.dpad_snap_on() } else { self.values.bindings.dpad_radial_on() };
                out.push(toggle(ControlsOption::DpadLayout { which: kind, enable: !on }));
            }
            "sp1" | "sp2" => {}
            "sp9" | "sp10" | "sp11" | "sp12" | "sp13" => {
                let group = match spec.bind.as_str() {
                    "sp9" => ResetGroup::Gameplay,
                    "sp10" => ResetGroup::Hotbar,
                    "sp11" => ResetGroup::Map,
                    "sp12" => ResetGroup::Gamepad,
                    _ => ResetGroup::GamepadAdvanced,
                };
                out.push(ControlsOut::ResetToDefaults { group, source_profile: self.copyable_profile_name(), input_mode: spec.input_mode });
            }
            "sp14" | "sp15" | "sp16" | "sp17" if allow => {
                let (stick, i) = match spec.bind.as_str() {
                    "sp14" => (Stick::LeftX, 0),
                    "sp15" => (Stick::LeftY, 1),
                    "sp16" => (Stick::RightX, 2),
                    _ => (Stick::RightY, 3),
                };
                out.push(toggle(ControlsOption::ThumbstickInvert { stick, value: !self.values.thumbstick_invert[i] }));
            }
            "sp14" | "sp15" | "sp16" | "sp17" => {}
            "sp20" => {
                let value = match self.values.dash_control {
                    DashPreference::AllowDoubleTap => DashPreference::OnlyThroughHotkeys,
                    DashPreference::OnlyThroughHotkeys => DashPreference::AllowDoubleTap,
                };
                out.push(toggle(ControlsOption::DashControl { value }));
            }
            "sp21" => out.push(toggle(ControlsOption::PanControl { gamepad: false, value: cycle_pan(self.values.pan_keyboard) })),
            "sp22" => out.push(toggle(ControlsOption::PanControl { gamepad: true, value: cycle_pan(self.values.pan_gamepad) })),
            bind if spec.class == crate::controls_screen::ItemClass::Keybinding => {
                if self.values.listening_trigger.as_deref() != Some(bind) {
                    out.push(ControlsOut::BeginRebind { bind_name: if allow || bind.contains(':') { Some(bind.to_string()) } else { None }, input_mode: spec.input_mode });
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_list_item::test_support::test_assets;
    use crate::controls_screen::{ControlsInput, ControlsTexts, ControlsValues, ItemClass, PlaceholderItems, QUICK_RECALL};
    use crate::draw::Assets;
    use crate::list;

    fn assets() -> Assets {
        let mut a = test_assets();
        for (n, w, h) in [
            ("Images/UI/Settings_Inputs", 150, 80),
            ("Images/UI/Settings_Inputs_Border", 74, 40),
            ("Images/UI/Settings_Inputs_2", 80, 80),
            ("Images/UI/Settings_Inputs_2_Border", 38, 40),
        ] {
            a.add(n, w, h);
        }
        a
    }

    fn texts() -> ControlsTexts {
        ControlsTexts { keybindings: "Keybindings".into(), back: "Back".into(), glyph_auto: "Auto".into(), glyph_playstation: "PS".into(), glyph_switch: "Switch".into(), glyph_xbox: "Xbox".into(), ..Default::default() }
    }

    fn screen_with(values: ControlsValues) -> ControlsScreen {
        ControlsScreen::new(ControlsInput {
            screen: [1920.0, 1080.0],
            ui_scale: 1.0,
            texts: texts(),
            our_favorite: [255, 231, 69, 255],
            values,
            assets: assets(),
            factory: Some(Box::new(PlaceholderItems)),
        })
    }

    fn screen() -> ControlsScreen {
        screen_with(ControlsValues::default())
    }

    fn frame() -> FrameInput {
        FrameInput { mouse: [0.0, 0.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false }
    }

    fn click(s: &mut ControlsScreen, n: NodeId) -> Vec<ControlsOut> {
        let mut out = Vec::new();
        s.handle(&MouseEvent { kind: MouseKind::LeftClick, listening: n, target: n, mouse: [0.0; 2], scroll: None }, &mut out);
        out
    }

    fn ev(s: &mut ControlsScreen, kind: MouseKind, n: NodeId) {
        let mut out = Vec::new();
        s.handle(&MouseEvent { kind, listening: n, target: n, mouse: [0.0; 2], scroll: None }, &mut out);
    }

    fn find(s: &ControlsScreen, bind: &str, mode: InputMode) -> NodeId {
        s.items().find(|(_, sp)| sp.bind == bind && sp.input_mode == mode).map(|(n, _)| n).expect("item")
    }

    fn rows(s: &ControlsScreen, group: NodeId) -> Vec<NodeId> {
        // sortable -> [panel, heading]; panel -> [list]
        let panel = s.tree().get(group).children()[0];
        let l = s.tree().get(panel).children()[0];
        s.tree().get(l).list.as_ref().unwrap().items.clone()
    }

    fn binds_of_row(s: &ControlsScreen, row: NodeId) -> Vec<String> {
        s.tree().get(row).children().iter().map(|c| s.items().find(|(n, _)| n == c).unwrap().1.bind.clone()).collect()
    }

    #[test]
    fn the_four_lists_have_the_vanilla_group_counts_and_order() {
        let s = screen();
        assert_eq!((s.binds_keyboard.len(), s.binds_gamepad.len(), s.binds_keyboard_ui.len(), s.binds_gamepad_ui.len()), (3, 5, 3, 5));
        // FillList on a fresh screen: the keyboard gameplay list, groups in index order.
        let items = s.tree().get(s.uilist).list.as_ref().unwrap().items.clone();
        assert_eq!(items, s.binds_keyboard);
        assert_eq!(s.order[&items[0]], 0);
        assert_eq!(s.order[&items[2]], 2);
    }

    #[test]
    fn the_keyboard_group_has_the_vanilla_rows_and_height() {
        let s = screen();
        let r = rows(&s, s.binds_keyboard[0]);
        assert_eq!(r.len(), 20);
        let b = |i: usize| binds_of_row(&s, r[i]);
        assert_eq!(b(0), vec!["MouseLeft", "MouseRight"]);
        assert_eq!(b(7), vec!["Throw"]);
        // "Dash" takes the next bind as its pair even though sp20 is a half line item.
        assert_eq!(b(17), vec!["Dash", "sp20"]);
        assert_eq!(b(18), vec!["sp21"]);
        assert_eq!(b(19), vec!["sp9"]);
        // 20 rows of 30 with 5 between (the list adds the padding after each row) plus 30 and 16.
        let g = s.binds_keyboard[0];
        assert_eq!(s.tree().get(g).height.pixels, 20.0 * 35.0 + 46.0);
        // The half line item is half wide and centred; a pair is -5 wide with the second at the right.
        let sp9 = find(&s, "sp9", InputMode::Keyboard);
        assert_eq!((s.tree().get(sp9).width.percent, s.tree().get(sp9).h_align), (0.5, 0.5));
        let pair = s.tree().get(r[0]).children().to_vec();
        assert_eq!((s.tree().get(pair[0]).width.pixels, s.tree().get(pair[1]).h_align), (-5.0, 1.0));
    }

    #[test]
    fn the_search_finds_by_name_key_and_mod_and_gives_back_the_whole_list() {
        let mods = [["vm:mine", "Vein Mine", "OemTilde", "Vein Miner"], ["vm:list", "Whitelist Mode", "L", "Vein Miner"], ["x:go", "Go", "G", "Other"], [QUICK_RECALL, "Quick Recall", "V", "Quality of Life"]];
        let mut v = ControlsValues { mods: mods.iter().map(|m| m.map(String::from)).collect(), ..ControlsValues::default() };
        v.bindings.set(InputMode::Keyboard, "Jump", &["Space"]);
        let mut assets = assets();
        for (n, w, h) in [("Settings_Panel", 32, 32), ("Settings_Toggle", 30, 14)] {
            assets.add(&format!("Images/UI/{n}"), w, h);
        }
        for n in ["ColorBar", "ColorBlip", "ColorSlider", "UI/Slider_Highlight"] {
            assets.add(&format!("Images/{n}"), 178, 16);
        }
        let mut s = ControlsScreen::new(ControlsInput { screen: [1920.0, 1080.0], ui_scale: 1.0, texts: texts(), our_favorite: [0; 4], values: v, assets, factory: None });
        let look = |s: &ControlsScreen| -> Vec<(NodeId, Vec<Vec<String>>, f32)> {
            let items = s.tree().get(s.uilist).list.as_ref().unwrap().items.clone();
            items.iter().filter(|i| **i != s.nothing).map(|&g| (g, rows(s, g).iter().map(|&r| binds_of_row(s, r)).collect(), s.tree().get(g).height.pixels)).collect()
        };
        let whole = look(&s);
        assert_eq!(whole.len(), 5);
        // The key of the way home stands under the quick actions.
        let quick = whole[0].1.iter().position(|r| r.contains(&"QuickBuff".to_string())).unwrap();
        assert_eq!(whole[0].1[quick + 1], vec![QUICK_RECALL.to_string()]);
        s.search_for("vein miner");
        let l = look(&s);
        assert_eq!((l.len(), &l[0].1), (1, &vec![vec!["vm:mine".to_string()], vec!["vm:list".to_string()]]));
        s.search_for("WHITE vein");
        assert_eq!(look(&s)[0].1, vec![vec!["vm:list".to_string()]]);
        // One row alone has no space after it.
        assert_eq!(look(&s)[0].2, 30.0 + 46.0);
        s.search_for("space");
        assert_eq!(look(&s)[0].1, vec![vec!["Jump".to_string()]]);
        s.search_for("nothing of this");
        assert!(look(&s).is_empty());
        s.search_for("");
        assert_eq!(look(&s), whole);
    }

    #[test]
    fn the_gamepad_group_rows_and_the_snap_point_names() {
        let s = screen();
        let radial = rows(&s, s.binds_gamepad[3]);
        // sp1 and sp2 are thin and pair; RadialHotbar and RadialQuickbar are full lines; sp12 is half.
        assert_eq!(radial.len(), 4);
        assert_eq!(binds_of_row(&s, radial[0]), vec!["sp1", "sp2"]);
        assert_eq!(binds_of_row(&s, radial[3]), vec!["sp12"]);
        let mut tree = s.ui.tree.clone();
        let sp12 = find(&s, "sp12", InputMode::XBoxGamepad);
        assert_eq!(tree.get_snap_point(sp12).unwrap().name, "Wide");
        let sp1 = find(&s, "sp1", InputMode::XBoxGamepad);
        assert_eq!(tree.get_snap_point(sp1).unwrap().name, "Thin");
    }

    #[test]
    fn the_group_colours_are_the_lerp_then_the_multiply() {
        let s = screen();
        let panel = s.tree().get(s.binds_keyboard[0]).children()[0];
        match &s.tree().get(panel).widget {
            Widget::Panel(p) => assert_eq!(p.background_color, [9, 21, 22, 213]),
            _ => panic!(),
        }
        // The items are built with the lerped colour (before the multiply).
        let item = find(&s, "Up", InputMode::Keyboard);
        assert_eq!(s.specs[&item].color, [21, 50, 51, 213]);
        assert_eq!(s.specs[&item].class, ItemClass::Keybinding);
    }

    #[test]
    fn item_classes_follow_create_panel() {
        let s = screen();
        let class = |b: &str, m| s.specs[&find(&s, b, m)].class;
        assert_eq!(class("sp1", InputMode::XBoxGamepad), ItemClass::Toggle);
        assert_eq!(class("sp3", InputMode::XBoxGamepad), ItemClass::Slider);
        assert_eq!(class("sp9", InputMode::Keyboard), ItemClass::Simple);
        assert_eq!(class("sp21", InputMode::Keyboard), ItemClass::Cycle);
        assert_eq!(class("sp22", InputMode::XBoxGamepad), ItemClass::Cycle);
        assert_eq!(class("Jump", InputMode::Keyboard), ItemClass::Keybinding);
        // Group titles: the gameplay title for Keyboard, the UI title for KeyboardUI (a `Lang.menu` text each).
        assert_eq!(s.items().filter(|(_, sp)| sp.slot != ItemSlot::Binding).count(), 2);
    }

    #[test]
    fn the_device_and_mode_buttons_swap_frames_lists_and_borders() {
        let mut s = screen();
        s.open(&frame(), true);
        let gp = s.button_gamepad;
        click(&mut s, gp);
        assert!(!s.state.on_keyboard);
        let items = s.tree().get(s.uilist).list.as_ref().unwrap().items.clone();
        assert_eq!(items, s.binds_gamepad);
        match &s.tree().get(s.button_keyboard).widget {
            Widget::ImageFramed(f) => assert_eq!(f.frame, [0, 40, 75, 40]),
            _ => panic!(),
        }
        // Hovering the keyboard button: its border in OurFavoriteColor, the gamepad border silver (selected).
        let kb = s.button_keyboard;
        ev(&mut s, MouseKind::MouseOver, kb);
        let col = |s: &ControlsScreen, n| match &s.tree().get(n).widget {
            Widget::ImageFramed(f) => f.color,
            _ => panic!(),
        };
        assert_eq!(col(&s, s.button_border1), [255, 231, 69, 255]);
        assert_eq!(col(&s, s.button_border2), SILVER);
        ev(&mut s, MouseKind::MouseOut, kb);
        assert_eq!(col(&s, s.button_border1), BLACK);
        // The UI button.
        let vs2 = s.button_vs2;
        click(&mut s, vs2);
        assert!(!s.state.on_gameplay);
        let items = s.tree().get(s.uilist).list.as_ref().unwrap().items.clone();
        assert_eq!(items, s.binds_gamepad_ui);
        assert_eq!(list::count(s.tree(), s.uilist), 5);
        let vs1 = s.button_vs1;
        click(&mut s, vs1);
        click(&mut s, kb);
        assert_eq!(s.tree().get(s.uilist).list.as_ref().unwrap().items, s.binds_keyboard);
    }

    #[test]
    fn on_activate_sets_the_container_by_the_menu_flag() {
        let mut s = screen();
        s.open(&frame(), true);
        assert_eq!((s.tree().get(s.outer).top.pixels, s.tree().get(s.outer).height.pixels), (220.0, -220.0));
        s.on_activate(false);
        assert_eq!((s.tree().get(s.outer).top.pixels, s.tree().get(s.outer).height.pixels), (120.0, -120.0));
    }

    #[test]
    fn clicks_become_out_events() {
        let mut v = ControlsValues::default();
        v.profile_names = vec!["A".into(), "B".into(), "C".into()];
        v.profile_name = "C".into();
        v.original_profile_names = vec!["A".into()];
        v.glyph_style = 2;
        let mut s = screen_with(v);
        // Back.
        let back = s.button_back;
        assert_eq!(click(&mut s, back), vec![ControlsOut::Back { menu_mode: 1127 }]);
        // Profile: C wraps to A; glyph 2 wraps to -1.
        let p = s.button_profile;
        assert_eq!(click(&mut s, p), vec![ControlsOut::SwitchProfile { name: "A".into() }]);
        let g = s.button_style;
        assert_eq!(click(&mut s, g), vec![ControlsOut::ToggleOption(ControlsOption::GlyphStyle { value: -1 })]);
        // Reset: the current profile "C" is not an original profile, so the source is Redigit's Pick.
        let sp9 = find(&s, "sp9", InputMode::Keyboard);
        assert_eq!(click(&mut s, sp9), vec![ControlsOut::ResetToDefaults { group: ResetGroup::Gameplay, source_profile: "Redigit's Pick".into(), input_mode: InputMode::Keyboard }]);
        // A bind: a rebind request; none when it is already being listened for.
        let jump = find(&s, "Jump", InputMode::KeyboardUI);
        assert_eq!(click(&mut s, jump), vec![ControlsOut::BeginRebind { bind_name: Some("Jump".into()), input_mode: InputMode::KeyboardUI }]);
        let mut v = s.values.clone();
        v.listening_trigger = Some("Jump".into());
        s.set_values(v.clone());
        assert!(click(&mut s, jump).is_empty());
        v.listening_trigger = None;
        v.allow_editing = false;
        s.set_values(v);
        assert_eq!(click(&mut s, jump), vec![ControlsOut::BeginRebind { bind_name: None, input_mode: InputMode::KeyboardUI }]);
        // Not editable: the invert and the D-pad toggles do nothing; the dash and the pan cycle still work.
        let inv = find(&s, "sp14", InputMode::XBoxGamepad);
        assert!(click(&mut s, inv).is_empty());
        let snap = find(&s, "sp1", InputMode::XBoxGamepad);
        assert!(click(&mut s, snap).is_empty());
        let dash = find(&s, "sp20", InputMode::Keyboard);
        assert_eq!(click(&mut s, dash), vec![ControlsOut::ToggleOption(ControlsOption::DashControl { value: DashPreference::OnlyThroughHotkeys })]);
        let pan = find(&s, "sp22", InputMode::XBoxGamepad);
        assert_eq!(click(&mut s, pan), vec![ControlsOut::ToggleOption(ControlsOption::PanControl { gamepad: true, value: ButtonControlMode::Click })]);
        // Sliders have no screen click.
        let slider = find(&s, "sp3", InputMode::XBoxGamepad);
        assert_eq!(s.tree().get(slider).listens & MouseKind::LeftClick.bit(), 0);
    }

    #[test]
    fn the_dpad_toggles_read_the_bindings() {
        let mut v = ControlsValues::default();
        let mut s = screen_with(v.clone());
        let snap = find(&s, "sp1", InputMode::XBoxGamepad);
        assert_eq!(click(&mut s, snap), vec![ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Snap, enable: true })]);
        assert_eq!(s.ui.tree.sounds, vec![12]);
        for m in [InputMode::XBoxGamepad, InputMode::XBoxGamepadUI] {
            for (i, k) in ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"].iter().enumerate() {
                v.bindings.set(m, &format!("DpadSnap{}", i + 1), &[k]);
            }
        }
        s.set_values(v.clone());
        assert!(v.bindings.dpad_snap_on() && !v.bindings.dpad_radial_on());
        assert_eq!(click(&mut s, snap), vec![ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Snap, enable: false })]);
        let rad = find(&s, "sp2", InputMode::XBoxGamepad);
        assert_eq!(click(&mut s, rad), vec![ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Radial, enable: true })]);
    }

    #[test]
    fn the_pan_cycle_and_glyph_text_follow_vanilla() {
        assert_eq!(cycle_pan(ButtonControlMode::Hold), ButtonControlMode::Click);
        assert_eq!(cycle_pan(ButtonControlMode::OffAlways), ButtonControlMode::Hold);
        let t = texts();
        assert_eq!([glyph_style_text(&t, -1), glyph_style_text(&t, 0), glyph_style_text(&t, 1), glyph_style_text(&t, 2)], ["Auto", "Xbox", "PS", "Switch"]);
    }

    #[test]
    fn the_back_button_fades_and_the_screen_draws() {
        let mut s = screen();
        s.open(&frame(), true);
        let back = s.button_back;
        ev(&mut s, MouseKind::MouseOver, back);
        match &s.tree().get(back).widget {
            Widget::TextPanel(t) => assert_eq!(t.panel.border_color, FANCY_MOUSE_OVER),
            _ => panic!(),
        }
        assert_eq!(s.ui.tree.sounds, vec![12]);
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&crate::draw::DrawInput::default(), &mut batch).expect("draw");
        assert!(!batch.sprites().is_empty());
        let _ = s.update(&frame());
    }
}
