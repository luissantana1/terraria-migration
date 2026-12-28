//! `UIManageControls` 441-750 (plan 70, 8g4d): `CreatePanel` (which item each bind id becomes), `OnActivate`, the copyable
//! profile name and `FillList`. The items themselves are the caller's [`crate::controls_screen::ControlItemFactory`] (8g4g);
//! the click each class gets is mapped in [`crate::controls_screen_c`].
//!
//! The getter and setter delegates of the vanilla items (`PlayerInput.CurrentProfile.*`) are not built: the factory resolves
//! each item's label and value from its [`ItemSpec`] and [`crate::controls_screen::ControlsValues`], and a write is an out
//! event of the screen. The slider ids (1000-1008) and the slider `Func` that reads the gamepad stick
//! (`UILinksInitializer.HandleSliderHorizontalInput`) are gamepad link code (decision 127) and are not ported.

use crate::bestiary_options::Rgba;
use crate::bestiary_screen::listen;
use crate::controls_screen::{add_sorted, ControlsScreen, InputMode, ItemClass, ItemSlot, ItemSpec};
use crate::input::MouseKind;
use crate::list;
use crate::style::StyleDimension as SD;
use crate::tree::{ElementTree, NodeId};
use crate::user_interface::FrameInput;
use crate::widgets::Widget;

/// The class an item bind id is built as (`CreatePanel`'s switch).
pub fn class_of(bind: &str) -> ItemClass {
    match bind {
        "sp1" | "sp2" | "sp14" | "sp15" | "sp16" | "sp17" | "sp20" => ItemClass::Toggle,
        "sp3" | "sp4" | "sp5" | "sp6" | "sp7" | "sp8" | "sp18" | "sp19" => ItemClass::Slider,
        "sp9" | "sp10" | "sp11" | "sp12" | "sp13" => ItemClass::Simple,
        "sp21" | "sp22" => ItemClass::Cycle,
        _ => ItemClass::Keybinding,
    }
}

impl ControlsScreen {
    /// `CreatePanel(bind, currentInputMode, color)` (C# 441-703): the factory builds the item of the bind's class; the items that
    /// have a click handler in vanilla (everything but the sliders) listen for the left click.
    pub fn create_panel(&mut self, bind: &str, mode: InputMode, color: Rgba) -> NodeId {
        let spec = ItemSpec { class: class_of(bind), bind: bind.to_string(), input_mode: mode, color, slot: ItemSlot::Binding };
        let id = self.factory.create(&mut self.ui.tree, &spec);
        if spec.class != ItemClass::Slider {
            listen(&mut self.ui.tree, id, MouseKind::LeftClick);
        }
        self.specs.insert(id, spec);
        id
    }

    /// `OnActivate` (C# 705-721) with the state set: in the menu the container starts 220 down, in game 120 (its height is the
    /// remainder). The gamepad's `ChangePoint(3002)` is not ported.
    pub fn open(&mut self, input: &FrameInput, game_menu: bool) {
        self.ui.set_state(Some(self.root), input);
        self.on_activate(game_menu);
    }

    pub fn on_activate(&mut self, game_menu: bool) {
        let top = if game_menu { 220.0 } else { 120.0 };
        let e = self.ui.tree.get_mut(self.outer);
        e.top = SD::new(top, 0.0);
        e.height = SD::new(-top, 1.0);
        self.ui.tree.recalculate(self.outer);
    }

    /// `GetCopyableProfileName` (C# 723-731): the current profile when it is one of the original profiles, else "Redigit's Pick".
    pub fn copyable_profile_name(&self) -> String {
        if self.values.original_profile_names.iter().any(|n| *n == self.values.profile_name) {
            self.values.profile_name.clone()
        } else {
            "Redigit's Pick".to_string()
        }
    }

    /// `FillList` (C# 733-749): the keyboard list, or the gamepad list when not on the keyboard, and the UI variant of the
    /// chosen device when not on gameplay; the list is cleared and the groups are added again in the order of their index.
    pub fn fill_list(&mut self) {
        let groups: Vec<NodeId> = self.current_groups().to_vec();
        list::clear(&mut self.ui.tree, self.uilist);
        self.refresh_items();
        for &g in &groups {
            if self.lay_out(g) {
                add_sorted(&mut self.ui.tree, self.uilist, g, &self.order);
            }
        }
        if self.ui.tree.get(self.uilist).list.as_ref().is_some_and(|l| l.items.is_empty()) {
            add_sorted(&mut self.ui.tree, self.uilist, self.nothing, &self.order);
        }
    }

    // ---- The search. Not vanilla's

    /// The rows of a group with the items that have all words of the search in the group's title, their name or their keys. With an
    /// empty search that is what vanilla shows. False when there is none.
    fn lay_out(&mut self, group: NodeId) -> bool {
        let words: Vec<String> = self.search.split_whitespace().map(str::to_lowercase).collect();
        let tree = &mut self.ui.tree;
        let p = &self.parts[&group];
        let shown = |tree: &ElementTree, id: NodeId| {
            let own = match &tree.get(id).widget {
                Widget::ControlItem(it) => format!("{} {} {}", p.title, it.label, it.value_text),
                _ => p.title.clone(),
            };
            let own = own.to_lowercase();
            words.iter().all(|w| own.contains(w))
        };
        let items: Vec<_> = p.items.iter().filter(|i| shown(tree, i.0)).copied().collect();
        list::clear(tree, p.list);
        for &r in &p.rows {
            tree.remove_all_children(r);
        }
        let mut rows = p.rows.iter();
        let mut left = items.iter().peekable();
        while let (Some(&(item, half)), Some(&row)) = (left.next(), rows.next()) {
            tree.append(row, item);
            if half {
                tree.get_mut(item).h_align = 0.0;
                if let Some(&(second, _)) = left.next_if(|i| i.1) {
                    tree.get_mut(second).h_align = 1.0;
                    tree.append(row, second);
                }
            }
            add_sorted(tree, p.list, row, &self.order);
        }
        tree.recalculate(group);
        let total = list::total_height(tree, p.list);
        tree.get_mut(group).height = SD::new(total + 30.0 + 16.0, 0.0);
        !items.is_empty()
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    /// Shows what has the words, from the top on.
    pub fn search_for(&mut self, search: &str) {
        if self.search == search {
            return;
        }
        self.search = search.into();
        self.caret.ms = 0.0;
        crate::cards::say_search(&mut self.ui.tree, &self.assets, self.field, search);
        self.ui.tree.recalculate(self.field[0]);
        self.fill_list();
        list::update_scrollbar(&mut self.ui.tree, self.uilist);
        if let Widget::Scrollbar(s) = &mut self.ui.tree.get_mut(self.scrollbar).widget {
            s.set_view_position(0.0);
        }
        self.ui.tree.recalculate(self.uilist);
    }
}
