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
use crate::tree::NodeId;
use crate::user_interface::FrameInput;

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
        for g in groups {
            add_sorted(&mut self.ui.tree, self.uilist, g, &self.order);
        }
    }
}
