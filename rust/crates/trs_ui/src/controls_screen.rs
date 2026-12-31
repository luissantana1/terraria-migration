//! The controls screen `UIManageControls` (GameContent/UI/States/UIManageControls.cs, plan 70, 8g4c: lines 1-440, the setup
//! `OnInitialize`, `AssembleBindPanels`, `CreateBindingGroup` and `CreateElementGroup`). The rest of the class is
//! [`crate::controls_screen_b`] (8g4d: `CreatePanel`, `OnActivate`, the profile name, `FillList`) and
//! [`crate::controls_screen_c`] (8g4e: the clicks, the borders, the glyph style, the profile, the back button, `Draw`).
//!
//! Layout and state only (decision 130: rebinding is step 9). Pattern A: an element tree owned by its [`UserInterface`].
//! Nothing here reads or writes `PlayerInput.CurrentProfile`: the screen takes the current bindings and values as a caller
//! input ([`ControlsValues`], with [`ControlsBindings`] the per key-bind name list of keys of each input mode) and every click
//! is an out event ([`crate::controls_screen_c::ControlsOut`]).
//!
//! HOOK FOR 8g4g (the keybinding items): the items of the lists (`UIKeybindingListItem`, `UIKeybindingToggleListItem`,
//! `UIKeybindingSliderItem`, `UIKeybindingCycleListItem`, `UIKeybindingSimpleListItem`) are made by the caller's
//! [`ControlItemFactory`]. The screen describes each item with an [`ItemSpec`] (class, bind name, input mode, colour) and sets
//! its size and alignment; the factory builds the element and, each frame before the draw, `refresh`es it from the values.
//! [`PlaceholderItems`] is the default (a plain element that draws nothing), so the screen's layout and events work and are
//! tested without the items.
//!
//! Gaps: the gamepad (`SetupGamepadPoints` 961-1098, `UILinkPointNavigator` in `OnActivate`) is NOT ported (decision 127:
//! step 9). `SetSnapPoint` is kept as data on the elements (the "Wide" and "Thin" points and their running index, vanilla's
//! `static SnapPointIndex`, here per screen) so step 9 can read them; nothing reads them now.

use std::collections::HashMap;

use trs_render::ui::{UiBatch, UiError};

use crate::bestiary_options::Rgba;
use crate::bestiary_screen::{listen, set_panel_colors};
use crate::chat::{color_lerp, multiply_rgba};
use crate::draw::{color_mul, Assets, DrawInput, Tex};
use crate::input::MouseKind;
use crate::list;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::user_interface::UserInterface;
use crate::widgets::{self, Widget};

pub use crate::controls_screen_c::ControlsOut;

/// `InputMode` (GameInput/InputMode.cs), in vanilla's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputMode {
    Keyboard,
    KeyboardUI,
    Mouse,
    XBoxGamepad,
    XBoxGamepadUI,
}

impl InputMode {
    pub fn index(self) -> usize {
        self as usize
    }
}

/// `ButtonControlMode` (ButtonControlMode.cs), in vanilla's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonControlMode {
    Hold,
    Click,
    OnAlways,
    OffAlways,
}

/// `Player.Settings.DashPreference`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DashPreference {
    AllowDoubleTap,
    OnlyThroughHotkeys,
}

/// The class of an item (the five `UIKeybinding*ListItem` classes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemClass {
    Keybinding,
    Toggle,
    Slider,
    Simple,
    Cycle,
}

impl ItemClass {
    /// The vanilla class name (the placeholder's element name).
    pub fn class_name(self) -> &'static str {
        match self {
            ItemClass::Keybinding => "UIKeybindingListItem",
            ItemClass::Toggle => "UIKeybindingToggleListItem",
            ItemClass::Slider => "UIKeybindingSliderItem",
            ItemClass::Simple => "UIKeybindingSimpleListItem",
            ItemClass::Cycle => "UIKeybindingCycleListItem",
        }
    }
}

/// Which part of the screen an item is: a list item (`Binding`) or one of the two header buttons (`_buttonProfile` shows the
/// profile's `ShowName`, `_buttonStyle` the controller glyph style).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemSlot {
    Binding,
    HeaderProfile,
    HeaderGlyphStyle,
}

/// What the screen asks the factory to build (the constructor arguments of the vanilla item, less the getter delegates, which
/// the factory resolves from the bind name and [`ControlsValues`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemSpec {
    pub class: ItemClass,
    /// The bind name (`"Throw"`) or the special control id (`"sp1"` to `"sp22"`, `SpecialControls`); empty for a header.
    pub bind: String,
    pub input_mode: InputMode,
    /// The colour the item is built with (the group's panel colour; `new Color(73, 94, 171, 255) * 0.9f` for a header).
    pub color: Rgba,
    pub slot: ItemSlot,
}

/// 8g4g plugs in here: builds the item element of a spec and refreshes its dynamic values each frame.
pub trait ControlItemFactory {
    /// Builds the item (its draw and its constructor's own layout); the screen then sets its size, alignment and handlers.
    fn create(&mut self, tree: &mut ElementTree, spec: &ItemSpec) -> NodeId;
    /// Called once per live item before the screen's draw (vanilla's `Func<>` getters run in `DrawSelf`): the label, the value,
    /// the key list. The default does nothing.
    fn refresh(&mut self, _tree: &mut ElementTree, _node: NodeId, _spec: &ItemSpec, _values: &ControlsValues, _texts: &ControlsTexts) {}
    /// Out events the items produced while they drew (the slider writes); taken by [`ControlsScreen::take_draw_events`].
    fn take_events(&mut self) -> Vec<ControlsOut> {
        Vec::new()
    }
}

/// The default factory: a plain element named after the vanilla class (draws nothing).
#[derive(Clone, Copy, Debug, Default)]
pub struct PlaceholderItems;

impl ControlItemFactory for PlaceholderItems {
    fn create(&mut self, tree: &mut ElementTree, spec: &ItemSpec) -> NodeId {
        let kind = tree.kinds.register(spec.class.class_name());
        tree.new_element(spec.class.class_name(), kind)
    }
}

/// The localized strings of the screen (caller input, keyed by the vanilla language key).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlsTexts {
    /// `UI.Keybindings` and `UI.Back`.
    pub keybindings: String,
    pub back: String,
    /// `Lang.menu[164]` (the gameplay group of the keyboard and gamepad) and `Lang.menu[243]` (the UI group of the other two),
    /// `Lang.menu[165]`, `[166]`, `[167]`, `[198]`.
    pub menu_164: String,
    pub menu_243: String,
    pub menu_165: String,
    pub menu_166: String,
    pub menu_167: String,
    pub menu_198: String,
    /// `UI.ControllerGlyphAuto`, `UI.ControllerGlyphPlayStation`, `UI.ControllerGlyphSwitch`, `UI.ControllerGlyphXbox`.
    pub glyph_auto: String,
    pub glyph_playstation: String,
    pub glyph_switch: String,
    pub glyph_xbox: String,
    /// 8g4g: `Lang.menu[n]` texts the items show (148-163, 168-196, 205-208, 227, 228, 231, 244, 252, 86, 195, 197, 199-204).
    pub lang_menu: HashMap<i32, String>,
    /// 8g4g: `Language.GetTextValue(key)` texts of the items (`UI.ZoomIn`, `UI.Dash`, `UI.DoubleTapDash`, `UI.PanControlMode*`...).
    pub lang_ui: HashMap<String, String>,
}

impl ControlsTexts {
    /// `Lang.menu[n].Value` (empty when the caller did not give it).
    pub fn menu(&self, n: i32) -> String {
        self.lang_menu.get(&n).cloned().unwrap_or_default()
    }

    /// `Language.GetTextValue(key)`: the key itself when missing, as the language module does.
    pub fn ui(&self, key: &str) -> String {
        self.lang_ui.get(key).cloned().unwrap_or_else(|| key.to_string())
    }
}

/// The current key list of each bind name, per input mode (`PlayerInput.CurrentProfile.InputModes[mode].KeyStatus`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlsBindings {
    pub by_mode: [HashMap<String, Vec<String>>; 5],
}

impl ControlsBindings {
    /// `KeyStatus[bind]` of a mode (empty when the profile has no such bind).
    pub fn keys(&self, mode: InputMode, bind: &str) -> &[String] {
        self.by_mode[mode.index()].get(bind).map(|v| v.as_slice()).unwrap_or(&[])
    }

    pub fn set(&mut self, mode: InputMode, bind: &str, keys: &[&str]) {
        self.by_mode[mode.index()].insert(bind.to_string(), keys.iter().map(|s| s.to_string()).collect());
    }

    fn has(&self, mode: InputMode, bind: &str, key: &str) -> bool {
        self.keys(mode, bind).iter().any(|k| k == key)
    }

    /// The `sp1` toggle's value: `DpadSnap1` to `DpadSnap4` hold DPadUp, DPadRight, DPadDown, DPadLeft in both gamepad modes.
    pub fn dpad_snap_on(&self) -> bool {
        self.dpad_on("DpadSnap")
    }

    /// The `sp2` toggle's value: the same for `DpadRadial1` to `DpadRadial4`.
    pub fn dpad_radial_on(&self) -> bool {
        self.dpad_on("DpadRadial")
    }

    fn dpad_on(&self, prefix: &str) -> bool {
        const KEYS: [&str; 4] = ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"];
        [InputMode::XBoxGamepad, InputMode::XBoxGamepadUI].iter().all(|&m| KEYS.iter().enumerate().all(|(i, k)| self.has(m, &format!("{prefix}{}", i + 1), k)))
    }
}

/// The profile and settings values the screen reads (caller input from the input profile, step 9 owns it; refreshed by
/// [`ControlsScreen::set_values`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ControlsValues {
    /// `PlayerInput.CurrentProfile.AllowEditing`.
    pub allow_editing: bool,
    /// `CurrentProfile.Name` and `ShowName`.
    pub profile_name: String,
    pub profile_show_name: String,
    /// `PlayerInput.Profiles.Keys`, in order, and `PlayerInput.OriginalProfiles.Keys`.
    pub profile_names: Vec<String>,
    pub original_profile_names: Vec<String>,
    /// `GlyphTagHandler.GlyphStyle` (-1 auto, 0 Xbox, 1 PlayStation, 2 Switch).
    pub glyph_style: i32,
    /// `Player.Settings.DashControl`.
    pub dash_control: DashPreference,
    /// `CurrentProfile.PanControl_Keyboard` and `PanControl_Gamepad`.
    pub pan_keyboard: ButtonControlMode,
    pub pan_gamepad: ButtonControlMode,
    /// `LeftThumbstickInvertX`, `LeftThumbstickInvertY`, `RightThumbstickInvertX`, `RightThumbstickInvertY`.
    pub thumbstick_invert: [bool; 4],
    /// `PlayerInput.ListeningTrigger`.
    pub listening_trigger: Option<String>,
    pub bindings: ControlsBindings,
    /// 8g4g: the slider values of the profile (`sp3`-`sp8`, `sp18`, `sp19`).
    pub sliders: crate::controls_items::SliderValues,
    /// The keys of mods: `mod:key`, what is read there, the key, and the mod's title. Each mod has a group of its own under vanilla's.
    pub mods: Vec<[String; 4]>,
}

impl Default for ControlsValues {
    fn default() -> Self {
        ControlsValues {
            allow_editing: true,
            profile_name: "Redigit's Pick".into(),
            profile_show_name: "Redigit's Pick".into(),
            profile_names: vec!["Redigit's Pick".into()],
            original_profile_names: vec!["Redigit's Pick".into()],
            glyph_style: -1,
            dash_control: DashPreference::AllowDoubleTap,
            pan_keyboard: ButtonControlMode::Hold,
            pan_gamepad: ButtonControlMode::Hold,
            thumbstick_invert: [false; 4],
            listening_trigger: None,
            bindings: ControlsBindings::default(),
            sliders: Default::default(),
            mods: vec![],
        }
    }
}

/// Everything the screen is built from.
pub struct ControlsInput {
    /// `PlayerInput.OriginalScreenSize` and `Main.UIScale`.
    pub screen: [f32; 2],
    pub ui_scale: f32,
    pub texts: ControlsTexts,
    /// `Main.OurFavoriteColor` (the hover border of the four toggle buttons).
    pub our_favorite: Rgba,
    pub values: ControlsValues,
    pub assets: Assets,
    /// `None`: the real items ([`crate::controls_items::RealItems`]); tests pass [`PlaceholderItems`].
    pub factory: Option<Box<dyn ControlItemFactory>>,
}

/// The client-kept state of the screen: `OnKeyboard` and `OnGameplay` (both true when the screen is built).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsState {
    pub on_keyboard: bool,
    pub on_gameplay: bool,
}

/// `_BindingsFullLine`.
pub const BINDINGS_FULL_LINE: [&str; 26] = [
    "Throw", "Inventory", "RadialHotbar", "RadialQuickbar", "LockOn", "ToggleCreativeMenu", "Loadout1", "Loadout2", "Loadout3", "ToggleCameraMode", "sp3", "sp4", "sp5",
    "sp6", "sp7", "sp8", "sp18", "sp19", "sp9", "sp10", "sp11", "sp12", "sp13", "ArmorSetAbility", "sp22", "sp21",
];

/// `_BindingsHalfSingleLine`.
pub const BINDINGS_HALF_SINGLE_LINE: [&str; 6] = ["sp9", "sp10", "sp11", "sp12", "sp13", "sp20"];

/// The binding lists of `AssembleBindPanels` (`bindings` to `bindings6`).
pub const BINDINGS_KEYBOARD: [&str; 30] = [
    "MouseLeft", "MouseRight", "Up", "Down", "Left", "Right", "Jump", "Grapple", "SmartSelect", "SmartCursor", "QuickMount", "QuickHeal", "QuickMana", "QuickBuff", "Throw",
    "Inventory", "ToggleCreativeMenu", "ViewZoomIn", "ViewZoomOut", "Loadout1", "Loadout2", "Loadout3", "NextLoadout", "PreviousLoadout", "ToggleCameraMode", "ArmorSetAbility",
    "Dash", "sp20", "sp21", "sp9",
];
pub const BINDINGS_GAMEPAD: [&str; 28] = [
    "MouseLeft", "MouseRight", "Up", "Down", "Left", "Right", "Jump", "Grapple", "SmartSelect", "SmartCursor", "QuickMount", "QuickHeal", "QuickMana", "QuickBuff", "LockOn",
    "Throw", "Inventory", "Loadout1", "Loadout2", "Loadout3", "NextLoadout", "PreviousLoadout", "ToggleCameraMode", "ArmorSetAbility", "Dash", "sp20", "sp22", "sp9",
];
pub const BINDINGS_HOTBAR: [&str; 13] = ["HotbarMinus", "HotbarPlus", "Hotbar1", "Hotbar2", "Hotbar3", "Hotbar4", "Hotbar5", "Hotbar6", "Hotbar7", "Hotbar8", "Hotbar9", "Hotbar10", "sp10"];
pub const BINDINGS_MAP: [&str; 7] = ["MapZoomIn", "MapZoomOut", "MapAlphaUp", "MapAlphaDown", "MapFull", "MapStyle", "sp11"];
pub const BINDINGS_RADIAL: [&str; 5] = ["sp1", "sp2", "RadialHotbar", "RadialQuickbar", "sp12"];
pub const BINDINGS_GAMEPAD_ADVANCED: [&str; 13] = ["sp3", "sp4", "sp5", "sp6", "sp7", "sp8", "sp14", "sp15", "sp16", "sp17", "sp18", "sp19", "sp13"];

/// Not vanilla's: this key of Quality of Life stands under the quick actions of the keyboard (user), not in the group of its own.
pub const QUICK_RECALL: &str = "quality_of_life:quick_recall";

/// Colours used by the screen.
pub(crate) const BLACK: Rgba = [0, 0, 0, 255];
pub(crate) const SILVER: Rgba = [192, 192, 192, 255];
pub(crate) const TRANSPARENT: Rgba = [0, 0, 0, 0];
/// `new Color(73, 94, 171, 255)`.
pub(crate) const HEADER_BLUE: Rgba = [73, 94, 171, 255];

/// `UIManageControls`: the screen, its interface and its client state.
pub struct ControlsScreen {
    pub ui: UserInterface,
    pub(crate) root: NodeId,
    /// `_outerContainer`.
    pub(crate) outer: NodeId,
    /// `_uilist`.
    pub(crate) uilist: NodeId,
    pub(crate) button_keyboard: NodeId,
    pub(crate) button_gamepad: NodeId,
    pub(crate) button_border1: NodeId,
    pub(crate) button_border2: NodeId,
    pub(crate) button_vs1: NodeId,
    pub(crate) button_vs2: NodeId,
    pub(crate) button_border_vs1: NodeId,
    pub(crate) button_border_vs2: NodeId,
    pub(crate) button_style: NodeId,
    pub(crate) button_profile: NodeId,
    pub(crate) button_back: NodeId,
    /// `_bindsKeyboard`, `_bindsGamepad`, `_bindsKeyboardUI`, `_bindsGamepadUI`: the group elements of each list.
    pub binds_keyboard: Vec<NodeId>,
    pub binds_gamepad: Vec<NodeId>,
    pub binds_keyboard_ui: Vec<NodeId>,
    pub binds_gamepad_ui: Vec<NodeId>,
    pub state: ControlsState,
    pub(crate) values: ControlsValues,
    pub(crate) texts: ControlsTexts,
    pub(crate) our_favorite: Rgba,
    pub(crate) assets: Assets,
    pub(crate) factory: Box<dyn ControlItemFactory>,
    /// The spec of each item element (the list items and the two header buttons).
    pub(crate) specs: HashMap<NodeId, ItemSpec>,
    /// `UISortableElement.OrderIndex` of each sortable element.
    pub(crate) order: HashMap<NodeId, i32>,
    /// Not vanilla's: the search field ([`crate::cards::search_field`]), its line, what is in it, and what is shown when nothing has it.
    pub(crate) field: [NodeId; 3],
    pub(crate) caret: crate::cards::Caret,
    pub(crate) search: String,
    pub(crate) nothing: NodeId,
    pub(crate) scrollbar: NodeId,
    /// What each group was built of.
    pub(crate) parts: HashMap<NodeId, GroupParts>,
    /// `SnapPointIndex` (vanilla's static).
    pub(crate) snap_point_index: i32,
}

/// The items of a group in vanilla's order, and the rows they are laid in, so that the search can lay out some of them.
pub(crate) struct GroupParts {
    pub(crate) title: String,
    pub(crate) list: NodeId,
    pub(crate) rows: Vec<NodeId>,
    /// The item, and whether two of them share a row.
    pub(crate) items: Vec<(NodeId, bool)>,
}

/// `Texture2D.Frame(horizontalFrames, verticalFrames, frameX, frameY)`: integer cell size, no size offset.
pub(crate) fn frame_of(tex: Tex, h_frames: i32, v_frames: i32, x: i32, y: i32) -> [i32; 4] {
    let w = tex.size[0] as i32 / h_frames;
    let h = tex.size[1] as i32 / v_frames;
    [w * x, h * y, w, h]
}

/// `UISortableElement.CompareTo` over the screen's order map (elements without an index compare equal).
pub(crate) fn order_cmp(order: &HashMap<NodeId, i32>) -> impl Fn(NodeId, NodeId) -> i32 + '_ {
    move |a: NodeId, b: NodeId| match (order.get(&a), order.get(&b)) {
        (Some(x), Some(y)) => x.cmp(y) as i32,
        _ => 0,
    }
}

/// `UIList.Add(item)` with the items' `CompareTo` (the sortable elements sort by their index): the item is appended to the
/// inner list, the list is sorted and its inner list is recalculated.
pub(crate) fn add_sorted(tree: &mut ElementTree, list_node: NodeId, item: NodeId, order: &HashMap<NodeId, i32>) {
    let inner = {
        let l = tree.get_mut(list_node).list.as_mut().expect("a UIList element");
        l.items.push(item);
        l.inner
    };
    tree.append(inner, item);
    list::update_order_with(tree, list_node, &order_cmp(order));
    tree.recalculate(inner);
}

impl ControlsScreen {
    /// The constructor: `OnInitialize` (C# 130-272) with `AssembleBindPanels` and the first `FillList`.
    pub fn new(input: ControlsInput) -> Self {
        let ControlsInput { screen, ui_scale, texts, our_favorite, values, assets, factory } = input;
        let factory: Box<dyn ControlItemFactory> = match factory {
            Some(f) => f,
            None => Box::new(crate::controls_items::RealItems::new(&assets, our_favorite)),
        };
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIManageControls");
        let kb_tex = assets.get("Images/UI/Settings_Inputs");
        let kb_border_tex = assets.get("Images/UI/Settings_Inputs_Border");
        let vs_tex = assets.get("Images/UI/Settings_Inputs_2");
        let vs_border_tex = assets.get("Images/UI/Settings_Inputs_2_Border");
        let outer = tree.new_element("UIElement", KIND_ELEMENT);
        {
            let e = tree.get_mut(outer);
            e.width = SD::new(0.0, 0.8);
            e.max_width = SD::new(600.0, 0.0);
            e.top = SD::new(220.0, 0.0);
            e.height = SD::new(-200.0, 1.0);
            e.h_align = 0.5;
        }
        let panel = widgets::new_panel(&mut tree, &assets, None);
        {
            let e = tree.get_mut(panel);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(-110.0, 1.0);
        }
        set_panel_colors(&mut tree, panel, color_mul([33, 43, 79, 255], 0.8), BLACK);
        tree.append(outer, panel);
        // The four picture buttons: (texture, frame, left, border colour).
        let picture = |tree: &mut ElementTree, tex: &str, frame: [i32; 4], left: f32, color: Option<Rgba>, ignore: bool| {
            let id = widgets::new_image_framed(tree, &assets, tex, frame);
            {
                let e = tree.get_mut(id);
                e.v_align = 0.0;
                e.h_align = 0.0;
                e.left = SD::new(left, 0.0);
                e.top = SD::new(8.0, 0.0);
                e.ignores_mouse = ignore;
            }
            if let (Some(c), Widget::ImageFramed(f)) = (color, &mut tree.get_mut(id).widget) {
                f.color = c;
            }
            tree.append(panel, id);
            id
        };
        let button_keyboard = picture(&mut tree, "Images/UI/Settings_Inputs", frame_of(kb_tex, 2, 2, 0, 0), 0.0, None, false);
        let button_gamepad = picture(&mut tree, "Images/UI/Settings_Inputs", frame_of(kb_tex, 2, 2, 1, 1), 76.0, None, false);
        let button_border1 = picture(&mut tree, "Images/UI/Settings_Inputs_Border", [0, 0, kb_border_tex.size[0] as i32, kb_border_tex.size[1] as i32], 0.0, Some(SILVER), true);
        let button_border2 = picture(&mut tree, "Images/UI/Settings_Inputs_Border", [0, 0, kb_border_tex.size[0] as i32, kb_border_tex.size[1] as i32], 76.0, Some(TRANSPARENT), true);
        let button_vs1 = picture(&mut tree, "Images/UI/Settings_Inputs_2", frame_of(vs_tex, 2, 2, 0, 0), 172.0, None, false);
        let button_vs2 = picture(&mut tree, "Images/UI/Settings_Inputs_2", frame_of(vs_tex, 2, 2, 1, 1), 212.0, None, false);
        let button_border_vs1 = picture(&mut tree, "Images/UI/Settings_Inputs_2_Border", [0, 0, vs_border_tex.size[0] as i32, vs_border_tex.size[1] as i32], 172.0, Some(SILVER), true);
        let button_border_vs2 = picture(&mut tree, "Images/UI/Settings_Inputs_2_Border", [0, 0, vs_border_tex.size[0] as i32, vs_border_tex.size[1] as i32], 212.0, Some(TRANSPARENT), true);
        for b in [button_keyboard, button_gamepad, button_vs1, button_vs2] {
            listen(&mut tree, b, MouseKind::LeftClick);
            listen(&mut tree, b, MouseKind::MouseOver);
            listen(&mut tree, b, MouseKind::MouseOut);
        }
        // Under the buttons.
        let field = crate::cards::search_field(&mut tree, &assets, "");
        tree.get_mut(field[0]).top = SD::new(46.0, 0.0);
        tree.append(panel, field[0]);
        let nothing = crate::cards::words(&mut tree, &assets, "Nothing has this in its name or its key. Escape empties the search.", 0.9, [255; 4]);
        let mut s = ControlsScreen {
            field,
            caret: crate::cards::Caret { field: field[0], line: field[2], ms: 0.0 },
            search: String::new(),
            nothing,
            scrollbar: 0,
            parts: HashMap::new(),
            ui: UserInterface::new(tree),
            root,
            outer,
            uilist: 0,
            button_keyboard,
            button_gamepad,
            button_border1,
            button_border2,
            button_vs1,
            button_vs2,
            button_border_vs1,
            button_border_vs2,
            button_style: 0,
            button_profile: 0,
            button_back: 0,
            binds_keyboard: Vec::new(),
            binds_gamepad: Vec::new(),
            binds_keyboard_ui: Vec::new(),
            binds_gamepad_ui: Vec::new(),
            state: ControlsState { on_keyboard: true, on_gameplay: true },
            values,
            texts,
            our_favorite,
            assets,
            factory,
            specs: HashMap::new(),
            order: HashMap::new(),
            snap_point_index: 0,
        };
        // `_buttonStyle` (100 wide, right margin 220) and `_buttonProfile` (180 wide, right margin 30): simple list items.
        s.button_style = s.header_button(ItemSlot::HeaderGlyphStyle, 100.0, 220.0, panel);
        s.button_profile = s.header_button(ItemSlot::HeaderProfile, 180.0, 30.0, panel);
        // `_uilist`: 25 narrower than the panel, 50 shorter (and the search field), at the bottom; the groups are 20 apart.
        let uilist = list::new_list(&mut s.ui.tree, "UIList");
        {
            let e = s.ui.tree.get_mut(uilist);
            e.width = SD::new(-25.0, 1.0);
            e.height = SD::new(-50.0 - crate::cards::SEARCH, 1.0);
            e.v_align = 1.0;
            e.padding[3] = 5.0;
        }
        list::configure(&mut s.ui.tree, uilist, 20.0, false);
        s.ui.tree.append(panel, uilist);
        s.uilist = uilist;
        s.assemble_bind_panels();
        s.fill_list();
        let scrollbar = widgets::new_scrollbar(&mut s.ui.tree, &s.assets, false);
        if let Widget::Scrollbar(sb) = &mut s.ui.tree.get_mut(scrollbar).widget {
            sb.set_view(100.0, 1000.0);
        }
        {
            let e = s.ui.tree.get_mut(scrollbar);
            e.height = SD::new(-67.0 - crate::cards::SEARCH, 1.0);
            e.h_align = 1.0;
            e.v_align = 1.0;
            e.margin[3] = 11.0;
        }
        s.ui.tree.append(panel, scrollbar);
        list::set_scrollbar(&mut s.ui.tree, uilist, scrollbar);
        s.scrollbar = scrollbar;
        // The title ("UI.Keybindings", large 0.7, 45 above the top, 10 left, padding 15) and the back button.
        let title = text::new_text_panel(&mut s.ui.tree, &s.assets, &s.texts.keybindings, 0.7, true);
        {
            let e = s.ui.tree.get_mut(title);
            e.h_align = 0.5;
            e.top = SD::new(-45.0, 0.0);
            e.left = SD::new(-10.0, 0.0);
        }
        s.ui.tree.set_padding(title, 15.0);
        set_panel_colors(&mut s.ui.tree, title, HEADER_BLUE, BLACK);
        s.ui.tree.append(outer, title);
        let back = text::new_text_panel(&mut s.ui.tree, &s.assets, &s.texts.back, 0.7, true);
        {
            let e = s.ui.tree.get_mut(back);
            e.width = SD::new(-10.0, 0.5);
            e.height = SD::new(50.0, 0.0);
            e.v_align = 1.0;
            e.h_align = 0.5;
            e.top = SD::new(-45.0, 0.0);
        }
        listen(&mut s.ui.tree, back, MouseKind::MouseOver);
        listen(&mut s.ui.tree, back, MouseKind::MouseOut);
        listen(&mut s.ui.tree, back, MouseKind::LeftClick);
        s.ui.tree.append(outer, back);
        s.button_back = back;
        s.ui.tree.append(root, outer);
        s.ui.tree.recalculate(root);
        s.ui.is_visible = false;
        s
    }

    /// A header button: `new UIKeybindingSimpleListItem(getter, new Color(73, 94, 171, 255) * 0.9f)` at the top right of the
    /// panel, 30 high, 8 down.
    fn header_button(&mut self, slot: ItemSlot, width: f32, margin_right: f32, panel: NodeId) -> NodeId {
        let spec = ItemSpec { class: ItemClass::Simple, bind: String::new(), input_mode: InputMode::Keyboard, color: color_mul(HEADER_BLUE, 0.9), slot };
        let id = self.factory.create(&mut self.ui.tree, &spec);
        {
            let e = self.ui.tree.get_mut(id);
            e.v_align = 0.0;
            e.h_align = 1.0;
            e.width = SD::new(width, 0.0);
            e.height = SD::new(30.0, 0.0);
            e.margin[2] = margin_right;
            e.left = SD::new(0.0, 0.0);
            e.top = SD::new(8.0, 0.0);
        }
        listen(&mut self.ui.tree, id, MouseKind::LeftClick);
        self.specs.insert(id, spec);
        self.ui.tree.append(panel, id);
        id
    }

    /// `AssembleBindPanels` (C# 274-320): the groups of each of the four lists.
    fn assemble_bind_panels(&mut self) {
        let keyboard: Vec<&str> = BINDINGS_KEYBOARD.to_vec();
        let gamepad: Vec<&str> = BINDINGS_GAMEPAD.to_vec();
        let hotbar: Vec<&str> = BINDINGS_HOTBAR.to_vec();
        let map: Vec<&str> = BINDINGS_MAP.to_vec();
        let radial: Vec<&str> = BINDINGS_RADIAL.to_vec();
        let advanced: Vec<&str> = BINDINGS_GAMEPAD_ADVANCED.to_vec();
        let g = |s: &mut Self, i: i32, b: &[&str], m: InputMode| s.create_binding_group(i, b, m);
        let m = InputMode::Keyboard;
        let (quick, mods): (Vec<_>, Vec<_>) = self.values.mods.iter().cloned().partition(|k| k[0] == QUICK_RECALL);
        let mut own = keyboard.clone();
        if let Some(n) = own.iter().position(|b| *b == "QuickBuff").filter(|_| !quick.is_empty()) {
            own.insert(n + 1, QUICK_RECALL);
        }
        self.binds_keyboard = vec![g(self, 0, &own, m), g(self, 1, &map, m), g(self, 2, &hotbar, m)];
        let of = |k: &[String; 4]| k[0].split(':').next().map(String::from);
        for (n, keys) in mods.chunk_by(|a, b| of(a) == of(b)).enumerate() {
            let group = g(self, 5 + n as i32, &keys.iter().map(|k| k[0].as_str()).collect::<Vec<_>>(), m);
            self.binds_keyboard.push(group);
        }
        let m = InputMode::XBoxGamepad;
        self.binds_gamepad = vec![g(self, 0, &gamepad, m), g(self, 1, &map, m), g(self, 2, &hotbar, m), g(self, 3, &radial, m), g(self, 4, &advanced, m)];
        let m = InputMode::KeyboardUI;
        self.binds_keyboard_ui = vec![g(self, 0, &keyboard, m), g(self, 1, &map, m), g(self, 2, &hotbar, m)];
        let m = InputMode::XBoxGamepadUI;
        self.binds_gamepad_ui = vec![g(self, 0, &gamepad, m), g(self, 1, &map, m), g(self, 2, &hotbar, m), g(self, 3, &radial, m), g(self, 4, &advanced, m)];
    }

    /// `CreateBindingGroup` (C# 322-392): a sortable element (width 100 percent, height 2000 until measured) with a tinted panel
    /// at the bottom (16 shorter), the list of the group's items in it, and the group's title panel at the top. The height is
    /// then the list's total height plus 30 and 16.
    fn create_binding_group(&mut self, element_index: i32, bindings: &[&str], mode: InputMode) -> NodeId {
        let tree = &mut self.ui.tree;
        let kind = tree_kind(tree, "UISortableElement");
        let sortable = tree.new_element("UISortableElement", kind);
        self.order.insert(sortable, element_index);
        {
            let e = tree.get_mut(sortable);
            e.h_align = 0.5;
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(2000.0, 0.0);
        }
        let panel = widgets::new_panel(tree, &self.assets, None);
        {
            let e = tree.get_mut(panel);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(-16.0, 1.0);
            e.v_align = 1.0;
        }
        let base = color_mul([33, 43, 79, 255], 0.8);
        set_panel_colors(tree, panel, base, BLACK);
        tree.append(sortable, panel);
        let group_list = list::new_list(tree, "UIList");
        {
            let e = tree.get_mut(group_list);
            e.overflow_hidden = false;
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(-8.0, 1.0);
            e.v_align = 1.0;
        }
        list::configure(tree, group_list, 5.0, false);
        tree.append(panel, group_list);
        // The tint of the group (`Color.Lerp(background, tint, 0.18f)`): green, goldenrod, hot pink, indigo, turquoise.
        let tint = match element_index {
            0 => Some([0, 128, 0, 255]),
            1 => Some([218, 165, 32, 255]),
            2 => Some([255, 105, 180, 255]),
            3 => Some([75, 0, 130, 255]),
            4 => Some([64, 224, 208, 255]),
            // Not vanilla's: the keys of mods.
            5.. => Some([255, 140, 0, 255]),
            _ => None,
        };
        let color = tint.map(|t| color_lerp(base, t, 0.18)).unwrap_or(base);
        set_panel_colors(tree, panel, color, BLACK);
        self.create_element_group(group_list, bindings, mode, color);
        set_panel_colors(&mut self.ui.tree, panel, multiply_rgba(color, [111, 111, 111, 255]), BLACK);
        let title = match element_index {
            0 if matches!(mode, InputMode::Keyboard | InputMode::XBoxGamepad) => self.texts.menu_164.clone(),
            0 => self.texts.menu_243.clone(),
            1 => self.texts.menu_165.clone(),
            2 => self.texts.menu_166.clone(),
            3 => self.texts.menu_167.clone(),
            4 => self.texts.menu_198.clone(),
            5.. => self.values.mods.iter().find(|k| bindings.first() == Some(&k[0].as_str())).map(|k| k[3].clone()).unwrap_or_default(),
            _ => String::new(),
        };
        let tree = &mut self.ui.tree;
        let heading = text::new_text_panel(tree, &self.assets, &title, 0.7, false);
        {
            let e = tree.get_mut(heading);
            e.v_align = 0.0;
            e.h_align = 0.5;
        }
        tree.append(sortable, heading);
        tree.recalculate(sortable);
        let total = list::total_height(tree, group_list);
        let e = tree.get_mut(sortable);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(total + 30.0 + 16.0, 0.0);
        let rows = tree.get(group_list).list.as_ref().map(|l| l.items.clone()).unwrap_or_default();
        let items = rows.iter().flat_map(|&r| tree.get(r).children().to_vec()).map(|i| (i, tree.get(i).width.pixels != 0.0)).collect();
        self.parts.insert(sortable, GroupParts { title, list: group_list, rows, items });
        sortable
    }

    /// `CreateElementGroup` (C# 394-439): one 30 high sortable row per half-line item, per full-line item, or per pair of the
    /// others (the second of a pair is right aligned; a pair takes the next bind whatever it is).
    fn create_element_group(&mut self, parent: NodeId, bindings: &[&str], mode: InputMode, color: Rgba) {
        let mut i = 0usize;
        while i < bindings.len() {
            let row = self.new_row(i as i32);
            self.add_to_list(parent, row);
            let bind = bindings[i];
            if BINDINGS_HALF_SINGLE_LINE.contains(&bind) {
                let item = self.create_panel(bind, mode, color);
                self.place(item, 0.0, 0.5, 0.5, "Wide");
                self.ui.tree.append(row, item);
                i += 1;
                continue;
            }
            if BINDINGS_FULL_LINE.contains(&bind) || bind.contains(':') {
                let item = self.create_panel(bind, mode, color);
                self.place(item, 0.0, 1.0, 0.0, "Wide");
                self.ui.tree.append(row, item);
                i += 1;
                continue;
            }
            let item = self.create_panel(bind, mode, color);
            self.place(item, -5.0, 0.5, 0.0, "Thin");
            self.ui.tree.append(row, item);
            i += 1;
            if i < bindings.len() {
                let item = self.create_panel(bindings[i], mode, color);
                self.place(item, -5.0, 0.5, 1.0, "Thin");
                self.ui.tree.append(row, item);
                i += 1;
            }
        }
    }

    /// `new UISortableElement(index)`: width 100 percent, height 30, centred.
    fn new_row(&mut self, index: i32) -> NodeId {
        let tree = &mut self.ui.tree;
        let kind = tree_kind(tree, "UISortableElement");
        let row = tree.new_element("UISortableElement", kind);
        self.order.insert(row, index);
        let e = tree.get_mut(row);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(30.0, 0.0);
        e.h_align = 0.5;
        row
    }

    fn add_to_list(&mut self, list_node: NodeId, item: NodeId) {
        add_sorted(&mut self.ui.tree, list_node, item, &self.order);
    }

    /// The item's width (`Width.Set(pixels, percent)`), full height, alignment and `SetSnapPoint(name, SnapPointIndex++)`.
    fn place(&mut self, item: NodeId, width_pixels: f32, width_percent: f32, h_align: f32, snap: &str) {
        let tree = &mut self.ui.tree;
        let e = tree.get_mut(item);
        e.width = SD::new(width_pixels, width_percent);
        e.height = SD::new(0.0, 1.0);
        if h_align != 0.0 {
            e.h_align = h_align;
        }
        tree.set_snap_point(item, snap, self.snap_point_index, None, None);
        self.snap_point_index += 1;
    }

    /// The group elements of the list the current state shows (`FillList`'s choice).
    pub fn current_groups(&self) -> &[NodeId] {
        let mut groups = if self.state.on_keyboard { &self.binds_keyboard } else { &self.binds_gamepad };
        if !self.state.on_gameplay {
            groups = if self.state.on_keyboard { &self.binds_keyboard_ui } else { &self.binds_gamepad_ui };
        }
        groups
    }

    /// The item elements and their specs (the list items and the two header buttons).
    pub fn items(&self) -> impl Iterator<Item = (NodeId, &ItemSpec)> {
        self.specs.iter().map(|(&n, s)| (n, s))
    }

    /// The caller's profile and settings values (refreshed each frame).
    pub fn set_values(&mut self, values: ControlsValues) {
        self.values = values;
    }

    /// The out events the items wrote while they drew (the slider drags, `ControlsOut::Slider`).
    pub fn take_draw_events(&mut self) -> Vec<ControlsOut> {
        self.factory.take_events()
    }

    pub fn tree(&self) -> &ElementTree {
        &self.ui.tree
    }

    pub(crate) fn refresh_items(&mut self) {
        for (&n, spec) in &self.specs {
            self.factory.refresh(&mut self.ui.tree, n, spec, &self.values, &self.texts);
        }
    }

    /// `Draw` (C# 955-960): the items refresh from the values, then the tree draws. The gamepad points are not set up.
    pub fn draw(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        self.refresh_items();
        crate::draw::draw_tree(&mut self.ui.tree, self.root, *input, batch)
    }
}

/// The element kind of a class name.
fn tree_kind(tree: &mut ElementTree, name: &str) -> u16 {
    tree.kinds.register(name)
}
