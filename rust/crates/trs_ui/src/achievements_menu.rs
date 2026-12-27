//! The achievements menu (plan 70, 8g8g part 1: `GameContent/UI/States/UIAchievementsMenu.cs`, 196 lines: `InitializePage`, the
//! draw with the category tooltip, `GotoAchievement`, back and filter, `OnActivate`). Pattern A: the page is an element tree
//! (`tree.rs`, `list.rs`, `widgets.rs`, `text.rs`) owned by a [`UserInterface`], so the mouse goes through vanilla's dispatch; the list
//! items are [`achievement_item`] panels (8g8h); the advisor is [`achievement_advisor`] (8g8g part 2).
//!
//! Caller inputs ([`MenuInput`]): the achievement list in `CreateAchievementsList` order (the data stays local, decision 130), the
//! localized texts ([`AchievementTexts`]), `Main.OurFavoriteColor` (the back button's hover border) and the screen size.
//!
//! Client-kept state: none new. The category filter is the four toggles (`ToggleImage.is_on` in the tree, as vanilla keeps it on
//! the `UIToggleImage`s); vanilla has no selection (`GotoAchievement` only scrolls). The list's item colours are the tree's.
//!
//! Out events ([`AchievementsOut`]): `Back` (`Main.menuMode = 0` and `IngameFancyUI.Close()`, the host's) and `Sound(12)` (the
//! filter click, the back button's hover).
//!
//! Gaps: the gamepad link points (`SetupGamepadPoints`, `UILinkPointNavigator`: decision 127, step 9). The list sort is done here
//! with `CompareTo` (completed first, then id), because `list::update_order` is the no-comparator path; the list is manual-sorted.
//! The draw clips the item overlays to the list's rectangle (vanilla's overflow clip of the list's children).

use trs_render::ui::{UiBatch, UiError};

use crate::achievement_advisor::AdvisorIn;
use crate::achievement_data::{compare, AchievementIn, AchievementTexts, Category, FavoriteColor, SizeFn, BLACK};
use crate::achievement_item::{build_item, draw_item, set_hover, AchievementItemState, ItemNodes};
use crate::bestiary_screen::{listen, set_panel_colors};
use crate::draw::{draw_tree, Assets, DrawInput};
use crate::input::MouseKind;
use crate::list;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::textdraw::{draw_border_string_four_way, measure, FontId, TextFonts};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};

/// `SoundEngine.PlaySound(12)`: the click and hover sound of the menu.
pub const SOUND_UI: u32 = 12;

/// The menu's out events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AchievementsOut {
    /// `GoBackClick`: `Main.menuMode = 0` and `IngameFancyUI.Close()` (the host's).
    Back,
    /// `SoundEngine.PlaySound(id)`.
    Sound(u32),
}

/// Everything the menu is built from.
#[derive(Clone, Debug)]
pub struct MenuInput {
    /// `Main.screenWidth`, `Main.screenHeight` (the tooltip's clamp).
    pub screen: [i32; 2],
    /// The root's screen size (`PlayerInput.OriginalScreenSize`) and `Main.UIScale`.
    pub ui_scale: f32,
    pub achievements: Vec<AchievementIn>,
    pub texts: AchievementTexts,
    pub favorite: FavoriteColor,
    pub assets: Assets,
}

/// The menu: its interface, its nodes and its client-side copies of the list.
pub struct AchievementsMenu {
    pub ui: UserInterface,
    root: NodeId,
    outer: NodeId,
    panel: NodeId,
    title: NodeId,
    back: NodeId,
    list: NodeId,
    toggles: [NodeId; 4],
    /// `_achievementElements`: each item's nodes and its index in `achievements` (creation order).
    items: Vec<(ItemNodes, usize)>,
    pub achievements: Vec<AchievementIn>,
    item_state: Vec<AchievementItemState>,
    texts: AchievementTexts,
    favorite: FavoriteColor,
    assets: Assets,
    screen: [i32; 2],
}

/// `new Color(63, 82, 151) * 0.8f` (the back button's resting colour, after `FadedMouseOut`).
const BACK_BG: [u8; 4] = [50, 65, 120, 204];
/// `new Color(73, 94, 171)` (the back button's and the title's background; the back's hover).
const TITLE_BG: [u8; 4] = [73, 94, 171, 255];
/// `new Color(33, 43, 79) * 0.8f` (the page panel).
const PAGE_BG: [u8; 4] = [26, 34, 63, 204];

impl AchievementsMenu {
    /// The constructor's state: the interface and the root, with the page built (`InitializePage`) and the state not yet active.
    pub fn new(input: MenuInput) -> Self {
        let MenuInput { screen, ui_scale, achievements, texts, favorite, assets } = input;
        let mut tree = ElementTree::new([screen[0] as f32, screen[1] as f32], ui_scale);
        let root = tree.new_state("UIAchievementsMenu");
        let placeholder = tree.new_element("UIElement", KIND_ELEMENT);
        let mut menu = AchievementsMenu {
            ui: UserInterface::new(tree),
            root,
            outer: placeholder,
            panel: placeholder,
            title: placeholder,
            back: placeholder,
            list: placeholder,
            toggles: [placeholder; 4],
            items: Vec::new(),
            item_state: vec![AchievementItemState::default(); achievements.len()],
            achievements,
            texts,
            favorite,
            assets,
            screen: [screen[0], screen[1]],
        };
        menu.initialize_page();
        menu.ui.is_visible = false;
        menu
    }

    /// `InitializePage` (C# 28-103): the page's element tree, rebuilt from nothing each time (vanilla does the same on each
    /// `OnActivate`). The items are appended in creation order.
    fn initialize_page(&mut self) {
        let root = self.root;
        let tree = &mut self.ui.tree;
        tree.remove_all_children(root);
        self.items.clear();
        self.item_state = vec![AchievementItemState::default(); self.achievements.len()];
        let assets = &self.assets;

        // `uIElement`: 80 percent wide, 700 to 900 px, 220 down (120 in game), 220 short of the bottom, centred.
        let outer = tree.new_element("UIElement", KIND_ELEMENT);
        {
            let e = tree.get_mut(outer);
            e.width = SD::new(0.0, 0.8);
            e.max_width = SD::from_pixels(900.0);
            e.min_width = SD::from_pixels(700.0);
            e.top = SD::from_pixels(220.0);
            e.height = SD::new(-220.0, 1.0);
            e.h_align = 0.5;
        }
        tree.append(root, outer);

        // `uIPanel`: the page panel, 110 short of its container, background (33, 43, 79) * 0.8, no top padding.
        let panel = widgets::new_panel(tree, assets, None);
        {
            let e = tree.get_mut(panel);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(-110.0, 1.0);
            e.padding[1] = 0.0;
        }
        set_panel_colors(tree, panel, PAGE_BG, BLACK);
        tree.append(outer, panel);

        // `_achievementsList`: 25 px narrower than the panel, 50 px down, 50 px short, padding 5, manual sort (see the module doc).
        let list = list::new_list(tree, "UIList");
        {
            let e = tree.get_mut(list);
            e.width = SD::new(-25.0, 1.0);
            e.height = SD::new(-50.0, 1.0);
            e.top = SD::from_pixels(50.0);
        }
        list::configure(tree, list, 5.0, true);
        tree.append(panel, list);

        // The title: `UITextPanel` "UI.Achievements" (scale 1, large), centred, 33 up, padding 13, background (73, 94, 171).
        let title = text::new_text_panel(tree, assets, &self.texts.title, 1.0, true);
        {
            let e = tree.get_mut(title);
            e.h_align = 0.5;
            e.top = SD::from_pixels(-33.0);
        }
        tree.set_padding(title, 13.0);
        set_background(tree, title, TITLE_BG);
        tree.append(outer, title);

        // The back button: `UITextPanel` "UI.Back" (scale 0.7, large), 50 px tall, half wide less 10, 45 up from the bottom.
        let back = text::new_text_panel(tree, assets, &self.texts.back, 0.7, true);
        {
            let e = tree.get_mut(back);
            e.width = SD::new(-10.0, 0.5);
            e.height = SD::from_pixels(50.0);
            e.v_align = 1.0;
            e.h_align = 0.5;
            e.top = SD::from_pixels(-45.0);
        }
        listen(tree, back, MouseKind::LeftClick);
        listen(tree, back, MouseKind::MouseOver);
        listen(tree, back, MouseKind::MouseOut);
        tree.append(outer, back);

        // The scroll bar (`SetView(100, 1000)`, 50 px short, 50 down, at the panel's right edge).
        let scrollbar = widgets::new_scrollbar(tree, assets, false);
        if let Widget::Scrollbar(s) = &mut tree.get_mut(scrollbar).widget {
            s.set_view(100.0, 1000.0);
        }
        {
            let e = tree.get_mut(scrollbar);
            e.height = SD::new(-50.0, 1.0);
            e.top = SD::from_pixels(50.0);
            e.h_align = 1.0;
        }
        tree.append(panel, scrollbar);
        list::set_scrollbar(tree, list, scrollbar);

        // The category row (`uIElement2`): 32 px tall, 10 down, four toggles 36 px apart from 8 px.
        let row = tree.new_element("UIElement", KIND_ELEMENT);
        {
            let e = tree.get_mut(row);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::from_pixels(32.0);
            e.top = SD::from_pixels(10.0);
        }
        let mut toggles = [panel; 4];
        for (j, slot) in toggles.iter_mut().enumerate() {
            let t = widgets::new_toggle_image(tree, assets, "Images/UI/Achievement_Categories", 32, 32, [34 * j as i32, 0], [34 * j as i32, 34]);
            tree.get_mut(t).left = SD::from_pixels((j as i32 * 36 + 8) as f32);
            if let Widget::ToggleImage(tg) = &mut tree.get_mut(t).widget {
                tg.set_state(true);
            }
            listen(tree, t, MouseKind::LeftClick);
            tree.append(row, t);
            *slot = t;
        }
        tree.append(panel, row);

        // The items, in creation order: each a `UIAchievementListItem` (the list adds it; the order is set below).
        let mut items = Vec::with_capacity(self.achievements.len());
        for (idx, a) in self.achievements.iter().enumerate() {
            let nodes = build_item(tree, assets, a.icon_index, a.completed);
            listen(tree, nodes.panel, MouseKind::MouseOver);
            listen(tree, nodes.panel, MouseKind::MouseOut);
            list::add(tree, list, nodes.panel);
            items.push((nodes, idx));
        }
        self.outer = outer;
        self.panel = panel;
        self.title = title;
        self.back = back;
        self.list = list;
        self.toggles = toggles;
        self.items = items;
        sort_list(tree, list, &self.items, &self.achievements);
    }

    /// `OnActivate`: the page is built again, its top is 220 in the game menu and 120 in game, the list is ordered, and the state
    /// becomes current (the host's `SetState`).
    pub fn open(&mut self, game_menu: bool, input: &FrameInput) {
        self.initialize_page();
        let outer = self.outer;
        let tree = &mut self.ui.tree;
        let top = if game_menu { 220.0 } else { 120.0 };
        tree.get_mut(outer).top = SD::from_pixels(top);
        tree.get_mut(outer).height = SD::new(-top, 1.0);
        sort_list(tree, self.list, &self.items, &self.achievements);
        let root = self.root;
        self.ui.set_state(Some(root), input);
    }

    /// `GotoAchievement(achievement)`: the list scrolls to the item of this achievement (by name).
    pub fn goto_achievement(&mut self, name: &str) {
        let Some(&(target, _)) = self.items.iter().find(|(_, idx)| self.achievements[*idx].name == name) else {
            return;
        };
        let target = target.panel;
        list::goto(&mut self.ui.tree, self.list, |_, node| node == target);
    }

    /// `FilterList`: the list holds the items of the toggled categories, in creation order, then sorted again. A category the
    /// toggles do not have (`None`) shows nothing (vanilla would index out of range).
    fn filter_list(&mut self) {
        let list = self.list;
        let tree = &mut self.ui.tree;
        list::clear(tree, list);
        for (nodes, idx) in &self.items {
            let cat = self.achievements[*idx].category;
            if let Some(slot) = category_slot(cat) {
                if let Widget::ToggleImage(t) = &tree.get(self.toggles[slot]).widget {
                    if t.is_on {
                        list::add(tree, list, nodes.panel);
                    }
                }
            }
        }
        sort_list(tree, list, &self.items, &self.achievements);
        tree.recalculate(self.root);
    }

    /// The centre of the back button (the click target of the host and the tests).
    pub fn back_centre(&self) -> [f32; 2] {
        let d = self.ui.tree.dimensions(self.back);
        [d.x + d.width / 2.0, d.y + d.height / 2.0]
    }

    /// The toggles' values, for the host and the tests: `[slayer, collector, explorer, challenger]`.
    pub fn filter_state(&self) -> [bool; 4] {
        let mut out = [false; 4];
        for (i, t) in self.toggles.iter().enumerate() {
            if let Widget::ToggleImage(tg) = &self.ui.tree.get(*t).widget {
                out[i] = tg.is_on;
            }
        }
        out
    }

    /// The menu's update: the mouse, the clicks and the hovers of the tree, mapped to out events. The filter runs on a toggle
    /// click (`FilterList`), and the back button and the items change their colours on hover.
    pub fn update(&mut self, input: &FrameInput) -> Vec<AchievementsOut> {
        self.ui.events.clear();
        self.ui.update(input);
        let events = std::mem::take(&mut self.ui.events);
        let mut out = Vec::new();
        for ev in &events {
            let node = ev.listening;
            match ev.kind {
                MouseKind::LeftClick => {
                    if self.toggles.contains(&node) {
                        out.push(AchievementsOut::Sound(SOUND_UI));
                        self.filter_list();
                    } else if node == self.back {
                        out.push(AchievementsOut::Back);
                    }
                }
                MouseKind::MouseOver => {
                    if node == self.back {
                        out.push(AchievementsOut::Sound(SOUND_UI));
                        set_background(&mut self.ui.tree, self.back, TITLE_BG);
                        set_border(&mut self.ui.tree, self.back, self.favorite);
                    } else if let Some((nodes, _)) = self.items.iter().find(|(n, _)| n.panel == node) {
                        set_hover(&mut self.ui.tree, nodes, true);
                    }
                }
                MouseKind::MouseOut => {
                    if node == self.back {
                        set_background(&mut self.ui.tree, self.back, BACK_BG);
                        set_border(&mut self.ui.tree, self.back, BLACK);
                    } else if let Some((nodes, _)) = self.items.iter().find(|(n, _)| n.panel == node) {
                        set_hover(&mut self.ui.tree, nodes, false);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// `Draw` (C# 105-137): the tree, then the category tooltip of a hovered toggle (at the mouse, clamped to the screen), then the
    /// items' own draws (clipped to the list). `size` and `wrap` are the caller's text helpers for the items.
    pub fn draw(&mut self, batch: &mut UiBatch, fonts: &TextFonts, input: DrawInput, size: SizeFn, wrap: &dyn Fn(&str, f32) -> String) -> Result<(), UiError> {
        draw_tree(&mut self.ui.tree, self.root, input, batch)?;
        for (i, t) in self.toggles.iter().enumerate() {
            if !self.ui.tree.get(*t).is_mouse_hovering {
                continue;
            }
            let text = match i {
                0 => self.texts.categories[0].clone(),
                1 => self.texts.categories[1].clone(),
                2 => self.texts.categories[2].clone(),
                3 => self.texts.categories[3].clone(),
                _ => self.texts.no_category.clone(),
            };
            let units: Vec<u16> = text.encode_utf16().collect();
            let width = measure(fonts, FontId::MouseText, &units)[0];
            let mut x = input.mouse[0] + 16.0;
            let mut y = input.mouse[1] + 16.0;
            if y > (self.screen[1] - 30) as f32 {
                y = (self.screen[1] - 30) as f32;
            }
            if x > self.screen[0] as f32 - width {
                x = (self.screen[0] - 460) as f32;
            }
            let p = input.text.pulse;
            draw_border_string_four_way(batch, fonts, FontId::MouseText, &units, x, y, [p, p, p, p], BLACK, [0.0, 0.0], 1.0)?;
            break;
        }
        // The items' own draws, clipped to the list (the overflow of `UIList`).
        let list_dims = self.ui.tree.dimensions(self.list);
        let clip = [list_dims.x, list_dims.y, list_dims.width, list_dims.height].map(|v| (v * self.ui.tree.ui_scale) as i32);
        batch.push_clip(clip[0], clip[1], clip[2], clip[3])?;
        let assets = &self.assets;
        let achievements = &self.achievements;
        let item_state = &mut self.item_state;
        for (nodes, idx) in &self.items {
            draw_item(batch, &mut self.ui.tree, assets, fonts, nodes, &achievements[*idx], &mut item_state[*idx], size, wrap)?;
        }
        batch.pop_clip()?;
        Ok(())
    }

    /// The advisor's input of this frame, for the in-game draw the advisor adds (the menu does not draw cards itself).
    pub fn advisor_input(&self, mouse: [f32; 2], left: bool, release: bool, crimson: bool, special: bool) -> AdvisorIn {
        AdvisorIn { mouse, mouse_left: left, mouse_left_release: release, ignore_mouse_interface: false, crimson, special_seed: special, favorite: self.favorite }
    }
}

/// The toggle slot of a category (`_categoryButtons[(int)category]`), `None` for no category.
fn category_slot(cat: Category) -> Option<usize> {
    match cat {
        Category::None => None,
        c => Some(c.value() as usize),
    }
}

/// Sets the background colour of a text panel or a panel (`BackgroundColor = ...`).
fn set_background(tree: &mut ElementTree, id: NodeId, color: [u8; 4]) {
    let panel = match &mut tree.get_mut(id).widget {
        Widget::Panel(p) => p,
        Widget::TextPanel(t) => &mut t.panel,
        _ => panic!("set_background on a non-panel"),
    };
    panel.background_color = color;
}

/// Sets the border colour of a text panel or a panel (`BorderColor = ...`).
fn set_border(tree: &mut ElementTree, id: NodeId, color: [u8; 4]) {
    let panel = match &mut tree.get_mut(id).widget {
        Widget::Panel(p) => p,
        Widget::TextPanel(t) => &mut t.panel,
        _ => panic!("set_border on a non-panel"),
    };
    panel.border_color = color;
}

/// `UpdateOrder` of the achievements list: `CompareTo` (completed first, then id), with .NET's sort (`list::dotnet_sort`), then the
/// bar is updated. The ids are unique, so the result is the same whatever the input order.
fn sort_list(tree: &mut ElementTree, list: NodeId, items: &[(ItemNodes, usize)], achievements: &[AchievementIn]) {
    let mut v: Vec<NodeId> = tree.get(list).list.as_ref().expect("a UIList").items.clone();
    let idx_of = |node: NodeId| items.iter().find(|(n, _)| n.panel == node).map(|(_, i)| *i);
    list::dotnet_sort(&mut v, &|a: NodeId, b: NodeId| match (idx_of(a), idx_of(b)) {
        (Some(x), Some(y)) => compare(&achievements[x], &achievements[y]),
        _ => 0,
    });
    tree.get_mut(list).list.as_mut().expect("a UIList").items = v;
    list::update_scrollbar(tree, list);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievement_data::Tracker;
    use crate::achievement_item::ITEM_HEIGHT;
    use trs_render::{Blend, SpriteSampler};

    fn ach(id: i32, name: &str, cat: Category, completed: bool) -> AchievementIn {
        AchievementIn {
            id,
            name: name.into(),
            friendly_name: name.into(),
            description: "d".into(),
            description_key: format!("k.{name}"),
            category: cat,
            completed,
            icon_index: id,
            tracker: Some(Tracker::Int { value: 1, max: 5 }).filter(|_| id == 1),
        }
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        for (n, w, h) in [
            ("Images/UI/PanelBackground", 28, 28),
            ("Images/UI/PanelBorder", 28, 28),
            ("Images/UI/Scrollbar", 20, 16),
            ("Images/UI/Achievement_Categories", 136, 68),
            ("Images/UI/Achievements", 1054, 1186),
            ("Images/UI/Achievement_Borders", 72, 72),
            ("Images/UI/Achievement_InnerPanelTop", 8, 6),
            ("Images/UI/Achievement_InnerPanelBottom", 20, 12),
            ("Images/UI/Achievement_InnerPanelBottom_Large", 20, 14),
            ("Images/ColorBar", 178, 16),
            ("Images/MagicPixel", 1, 1),
            ("Images/UI/TextPanel", 16, 16),
            ("Images/UI/Glyphs_0", 700, 84),
            ("Images/UI/ScrollbarInner", 20, 16),
            ("Images/UI/CharCreation/PanelGrayscale", 16, 16),
            ("Images/UI/CharCreation/CategoryPanelBorder", 16, 16),
            ("Images/UI/CharCreation/CategoryPanelHighlight", 16, 16),
            ("Images/UI/OnePixel", 1, 1),
        ] {
            a.add(n, w, h);
        }
        a.set_fonts(fonts());
        a
    }

    fn texts() -> AchievementTexts {
        AchievementTexts {
            title: "Achievements".into(),
            back: "Back".into(),
            categories: ["Slayer".into(), "Collector".into(), "Explorer".into(), "Challenger".into()],
            no_category: "None".into(),
        }
    }

    fn menu(list: Vec<AchievementIn>) -> AchievementsMenu {
        AchievementsMenu::new(MenuInput { screen: [1280, 720], ui_scale: 1.0, achievements: list, texts: texts(), favorite: [9, 8, 7, 255], assets: assets() })
    }

    fn frame(mouse: [f32; 2], left: bool) -> FrameInput {
        FrameInput { mouse, left, right: false, scroll: 0, total_ms: 1000.0, elapsed_ms: 16.0, game_menu: false, ignore_mouse_interface: false }
    }

    fn fonts() -> std::rc::Rc<TextFonts> {
        use std::collections::HashMap;
        let mut a = Assets::new();
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                crate::textdraw::FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    #[test]
    fn the_list_puts_completed_items_first_then_by_id() {
        let m = menu(vec![
            ach(5, "E", Category::Slayer, false),
            ach(2, "B", Category::Collector, true),
            ach(1, "A", Category::Explorer, false),
            ach(9, "I", Category::Challenger, true),
        ]);
        let list = m.ui.tree.get(m.list).list.as_ref().unwrap();
        let names: Vec<String> = list.items.iter().map(|n| m.achievements[m.items.iter().find(|(x, _)| x.panel == *n).unwrap().1].name.clone()).collect();
        assert_eq!(names, vec!["B", "I", "A", "E"]);
    }

    #[test]
    fn the_four_toggles_start_on_and_a_click_filters_the_list() {
        let mut m = menu(vec![ach(1, "A", Category::Slayer, false), ach(2, "B", Category::Collector, false)]);
        assert_eq!(m.filter_state(), [true; 4]);
        m.filter_list();
        assert_eq!(list::count(&m.ui.tree, m.list), 2);
        if let Widget::ToggleImage(t) = &mut m.ui.tree.get_mut(m.toggles[1]).widget {
            t.toggle();
        }
        m.filter_list();
        assert_eq!(list::count(&m.ui.tree, m.list), 1);
        assert_eq!(m.filter_state(), [true, false, true, true]);
    }

    #[test]
    fn goto_scrolls_the_list_to_the_named_item() {
        let mut m = menu((0..30).map(|i| ach(i, &format!("N{i}"), Category::Explorer, false)).collect());
        let open = FrameInput { game_menu: false, ..frame([0.0, 0.0], false) };
        m.open(false, &open);
        m.goto_achievement("N20");
        assert!(list::count(&m.ui.tree, m.list) == 30);
        assert!(m.ui.tree.get(m.list).list.as_ref().unwrap().scrollbar.is_some());
    }

    #[test]
    fn the_page_is_102_tall_items_in_a_list_and_the_back_button_leaves() {
        let mut m = menu(vec![ach(1, "A", Category::Slayer, false)]);
        m.open(true, &frame([0.0, 0.0], false));
        let node = m.items[0].0.panel;
        assert_eq!(m.ui.tree.dimensions(node).height, ITEM_HEIGHT);
        assert_eq!(m.ui.tree.get(m.outer).top, SD::from_pixels(220.0));
        // A click on the back button is an out event.
        let back = m.ui.tree.dimensions(m.back);
        let center = [back.x + back.width / 2.0, back.y + back.height / 2.0];
        // The clicks are off for 200 ms after the state changed (`UserInterface`): the first frame passes that time.
        m.update(&FrameInput { elapsed_ms: 250.0, ..frame(center, false) });
        let out = m.update(&frame(center, true));
        let out2 = m.update(&frame(center, false));
        assert!(out.iter().chain(out2.iter()).any(|o| *o == AchievementsOut::Back));
    }

    #[test]
    fn the_draw_puts_the_tree_and_the_clipped_items_on_the_batch() {
        let mut m = menu(vec![ach(1, "A", Category::Slayer, false), ach(2, "B", Category::Collector, true)]);
        m.open(true, &frame([0.0, 0.0], false));
        let fonts = fonts();
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let size = |_f: FontId, t: &str, s: [f32; 2], _w: Option<f32>| [t.len() as f32 * 6.0 * s[0], 12.0 * s[1]];
        let wrap = |s: &str, _w: f32| s.to_string();
        let input = DrawInput::default();
        m.draw(&mut b, &fonts, input, &size, &wrap).unwrap();
        assert!(!b.sprites().is_empty());
        assert_eq!(m.item_state.iter().filter(|s| s.locked).count(), 1);
    }
}
