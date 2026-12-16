//! The advanced world options screen `UIWorldCreationAdvanced` (GameContent/UI/States/UIWorldCreationAdvanced.cs, plan 70, 8g3g:
//! lines 1-506: the constructor 54-62, `Prepare`, `UpdateContents`, `BuildPage` 78-117, the info menu and list area 118-164, the
//! secret seed button 166-205, the seed buttons 214-293, the icons 295-325, the description panel 327-396, the random and seed
//! buttons 402-455, the apply button and `GoBack` 456-496, `Draw` 497-506).
//!
//! Pattern A: an element tree owned by its [`UserInterface`], modelled on `world_creation.rs`. The page is a 500 wide panel with
//! the random seed button and the seed text row on top, a [`crate::list`] of the special seed option buttons (60 by 60, six
//! per row, the secret seed button after the last one when there is something to show), the description panel and the Apply
//! button.
//!
//! Caller inputs (decision 128, no C# side):
//! - [`AdvancedInput`]: the screen size and scale, the texts by vanilla key ([`CreationTexts`]: `UI.Apply`,
//!   `UI.WorldCreationRandomizeSeedDescription`, `UI.WorldCreationSeed`, `UI.WorldCreationSeedEmpty`, `UI.WorldDescriptionSeed`,
//!   `UI.PlayerNameSlot`, `UI.WorldDescriptionDefault` and `_Title`, `UI.WorldDescriptionSecretSeeds_Title`; a key that exists
//!   with the suffix `_Title` is read as `Language.Exists`), `allow_scrolling`, the texture table and the option list
//!   (`WorldGenerationOptions.Options`: [`SeedOptionIn`] with the caller's id, the resolved title and description and the
//!   [`SeedIcon`] `ProvideUIElement` gives).
//! - [`AdvancedSeedHost`]: the two reads of the world generation state: `option.Enabled` and
//!   `SecretSeedsTracker.SeedsForInterface.Count`.
//! - [`AdvancedCaller`]: the creation screen (vanilla's `_creationState`, whose seed helpers the clicks call), the presentation
//!   random stream, and the MouseText font metrics `GetJoinedSecretSeedString` needs.
//!
//! Out events ([`AdvancedOut`], never performed): the creation screen's own events (`ToggleSeedOption`, `OpenSeedInput`),
//! `OpenSecretSeedsList` (the host builds [`crate::secret_seeds_list::SecretSeedsListScreen`] and makes it the menu state) and
//! `GoBack` (`Main.MenuUI.SetState(_creationState)`). `ToggleSeedOption` is performed by the host, which then calls
//! [`AdvancedScreen::update_contents`] (vanilla reads `Enabled` right after the write); the screen also runs it at the start of
//! its next [`AdvancedScreen::update`] when the host has not.
//!
//! Client-kept (UI only, [`AdvancedSeedState`]): the zenith icon's glitch counters and the pending `UpdateContents` flag.
//!
//! Not ported: `SetupGamepadPoints` and the `SetSnapPoint` calls (decision 127: step 9); `DrawSeedSystems` (the host's effect,
//! see [`crate::world_creation::WorldCreationOut::SecretSeedUnlockedEffect`]); the dead `if (false)` completion icon of
//! `CreateButton`.

use trs_render::ui::{UiBatch, UiError};

use crate::bestiary_screen::{listen, set_panel_colors};
use crate::character_creation::{element, CreationRandom, CreationTexts};
use crate::creation_buttons;
use crate::draw::{self, color_mul, Assets, DrawInput};
use crate::group_option_widget::{self, new_group_option};
use crate::input::{MouseEvent, MouseKind};
use crate::list;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::tree::{ElementTree, NodeId};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};
use crate::world_creation::{GoBackTarget, WorldCreationOut, WorldCreationScreen, MAX_USER_SEED_TEXT_LENGTH};
use crate::world_list_item::Glitch;

type Rgba = [u8; 4];

const WHITE: Rgba = [255, 255, 255, 255];
const LIGHT_GRAY: Rgba = [211, 211, 211, 255];
/// The option value of a button that is "null" (`SetCurrentOption(null)`): no button has this option.
pub(crate) const NO_OPTION: i32 = -1;
/// The key of the random seed button's description and of the seed row's.
const RANDOM_SEED_KEY: &str = "UI.WorldCreationRandomizeSeedDescription";
const SEED_KEY: &str = "UI.WorldDescriptionSeed";

/// What `ProvideUIElement` makes of an option: the base `UIImage` of the option's texture, or the zenith option's
/// `UIImageFramed` (the texture cut in 7 by 16 frames, animated by the glitch counter).
#[derive(Clone, Debug, PartialEq)]
pub enum SeedIcon {
    Image(String),
    Everything(String),
}

/// One `AWorldGenerationOption` of `WorldGenerationOptions.Options`.
#[derive(Clone, Debug, PartialEq)]
pub struct SeedOptionIn {
    /// The caller's key of the option (the `ToggleSeedOption` out event names it).
    pub id: String,
    /// `option.Title` and `option.Description` (resolved by the caller).
    pub title: String,
    pub description: String,
    pub icon: SeedIcon,
}

/// Everything the screen is built from.
pub struct AdvancedInput {
    /// `PlayerInput.OriginalScreenSize` and `Main.UIScale`.
    pub screen: [f32; 2],
    pub ui_scale: f32,
    pub texts: CreationTexts,
    /// `WorldGenerationOptions.Options`, in order.
    pub options: Vec<SeedOptionIn>,
    /// The constructor's `allowScrolling` (false by default: the container is at most 400 high and has no scroll bar).
    pub allow_scrolling: bool,
    pub assets: Assets,
}

/// The two reads of the world generation state.
pub trait AdvancedSeedHost {
    /// `option.Enabled`.
    fn option_enabled(&mut self, id: &str) -> bool;
    /// `SecretSeedsTracker.SeedsForInterface.Count`.
    fn secret_seed_interface_count(&mut self) -> usize;
}

/// The caller's values of one call.
pub struct AdvancedCaller<'a> {
    /// `_creationState`.
    pub creation: &'a mut WorldCreationScreen,
    /// `Main.rand`.
    pub rng: &'a mut dyn CreationRandom,
    pub host: &'a mut dyn AdvancedSeedHost,
    /// `FontAssets.MouseText.Value.MeasureString(text).X` and `.LineSpacing` (for `GetJoinedSecretSeedString`).
    pub measure: &'a dyn Fn(&str) -> f32,
    pub line_spacing: f32,
}

/// The out events of the screen (the host performs them).
#[derive(Clone, Debug, PartialEq)]
pub enum AdvancedOut {
    /// An event of the creation screen's helpers the clicks call.
    Creation(WorldCreationOut),
    /// `SecretSeedButton_OnLeftClick`: `Main.MenuUI.SetState(new UIWorldCreationAdvancedSecretSeedsList(this, _creationState))`
    /// (sound 12 is in the tree's sounds).
    OpenSecretSeedsList,
    /// `GoBack`: the ring was reset and the go-back target set; `Main.MenuUI.SetState(_creationState)` (sound 11 is in the
    /// tree's sounds).
    GoBack,
}

/// The client-kept state of the screen (UI only; none enters the snapshot).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AdvancedSeedState {
    /// `UpdateContents` is due (a seed option was toggled; the host has not called [`AdvancedScreen::update_contents`] yet).
    pub pending_update_contents: bool,
    /// The glitch counters of the zenith option's icon, per option (unused for the other options).
    pub glitches: Vec<Glitch>,
}

/// The elements of the screen.
#[derive(Clone, Debug)]
pub struct AdvancedNodes {
    pub outer: NodeId,
    pub panel: NodeId,
    pub content: NodeId,
    pub info: NodeId,
    /// `_randomButton` and `_seedPlate`.
    pub random_button: NodeId,
    pub seed_plate: NodeId,
    /// `_optionList` and its scroll bar (attached to the info container only when scrolling is allowed).
    pub list: NodeId,
    pub scrollbar: NodeId,
    /// `_seedButtonRegion`.
    pub region: NodeId,
    /// `_seedButtons`, in `WorldGenerationOptions.Options` order, and the icon element of each.
    pub seed_buttons: Vec<NodeId>,
    pub icons: Vec<NodeId>,
    /// `_secretSeedButton`, if shown.
    pub secret_button: Option<NodeId>,
    pub description_panel: NodeId,
    /// `_titleText` and `_descriptionText`.
    pub title_text: NodeId,
    pub description_text: NodeId,
    /// `_backButton` (the Apply button).
    pub back: NodeId,
}

/// `UIWorldCreationAdvanced`: the screen, its interface and its client state.
pub struct AdvancedScreen {
    pub ui: UserInterface,
    root: NodeId,
    pub nodes: AdvancedNodes,
    pub state: AdvancedSeedState,
    options: Vec<SeedOptionIn>,
    texts: CreationTexts,
    assets: Assets,
}

/// `Color.White * 0.5f` (the idle icon colour of `UpdateIconOpacity`).
fn idle_icon() -> Rgba {
    color_mul(WHITE, 0.5)
}

impl AdvancedScreen {
    /// The constructor (C# 54-62): the page is built (`BuildPage`) and `Prepare` runs `UpdateContents`.
    pub fn new(input: AdvancedInput, creation: &mut WorldCreationScreen, host: &mut dyn AdvancedSeedHost) -> Self {
        let AdvancedInput { screen, ui_scale, texts, options, allow_scrolling, assets } = input;
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIWorldCreationAdvanced");
        let outer = element(&mut tree, SD::new(500.0, 0.0), SD::new(-200.0, 1.0));
        {
            let e = tree.get_mut(outer);
            e.top = SD::new(202.0, 0.0);
            e.h_align = 0.5;
            e.v_align = 0.0;
            if !allow_scrolling {
                e.max_height = SD::new(400.0, 0.0);
            }
        }
        tree.set_padding(outer, 0.0);
        tree.append(root, outer);
        let panel = widgets::new_panel(&mut tree, &assets, None);
        {
            let e = tree.get_mut(panel);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(-102.0, 1.0);
        }
        if let Widget::Panel(p) = &mut tree.get_mut(panel).widget {
            p.background_color = color_mul([33, 43, 79, 255], 0.8);
        }
        tree.set_padding(panel, 0.0);
        tree.append(outer, panel);
        let back = make_apply_button(&mut tree, &assets, &texts.get("UI.Apply"), outer);
        let content = element(&mut tree, SD::new(0.0, 1.0), SD::new(0.0, 1.0));
        {
            let e = tree.get_mut(content);
            e.top = SD::new(0.0, 0.0);
            e.h_align = 1.0;
        }
        tree.set_padding(content, 0.0);
        tree.get_mut(content).padding[1] = 8.0;
        tree.get_mut(content).padding[3] = 12.0;
        tree.append(panel, content);
        // `MakeInfoMenu`.
        let info = element(&mut tree, SD::new(0.0, 1.0), SD::new(0.0, 1.0));
        {
            let e = tree.get_mut(info);
            e.h_align = 0.5;
            e.v_align = 0.0;
        }
        tree.set_padding(info, 10.0);
        tree.get_mut(info).padding[3] = 0.0;
        tree.get_mut(info).padding[1] = 0.0;
        tree.append(content, info);
        let (random_button, seed_plate) = add_seed_buttons(&mut tree, &assets, &texts, info);
        let (list_node, scrollbar) = add_list_area(&mut tree, &assets, info, allow_scrolling);
        let (region, seed_buttons, icons) = add_special_seed_options(&mut tree, &assets, list_node, &options);
        let (description_panel, title_text, description_text) = add_description_panel(&mut tree, &assets, &texts, info);
        let nodes = AdvancedNodes {
            outer,
            panel,
            content,
            info,
            random_button,
            seed_plate,
            list: list_node,
            scrollbar,
            region,
            seed_buttons,
            icons,
            secret_button: None,
            description_panel,
            title_text,
            description_text,
            back,
        };
        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = false;
        let state = AdvancedSeedState { pending_update_contents: false, glitches: vec![Glitch::default(); options.len()] };
        let mut s = AdvancedScreen { ui, root, nodes, state, options, texts, assets };
        // `RefreshSecretSeedButton` ends `AddSpecialSeedOptions`; `Prepare` is `UpdateContents`.
        s.refresh_secret_seed_button(creation, host);
        s.update_contents(creation, host);
        s
    }

    pub fn tree(&self) -> &ElementTree {
        &self.ui.tree
    }

    /// The state becomes the menu's current state (`Main.MenuUI.SetState`).
    pub fn open(&mut self, input: &FrameInput) {
        self.ui.set_state(Some(self.root), input);
    }

    /// `UpdateContents` (C# 64-76): the seed row shows the creation screen's seed (`FillSeedContent`: contents, layout, trim to
    /// 40, layout), and every option button is the current one when its option is enabled.
    pub fn update_contents(&mut self, creation: &WorldCreationScreen, host: &mut dyn AdvancedSeedHost) {
        self.state.pending_update_contents = false;
        let tree = &mut self.ui.tree;
        let plate = self.nodes.seed_plate;
        creation_buttons::name_button_set_contents(tree, plate, Some(&creation.state.seed));
        tree.recalculate(plate);
        creation_buttons::name_button_trim(tree, plate, MAX_USER_SEED_TEXT_LENGTH);
        tree.recalculate(plate);
        for (i, &b) in self.nodes.seed_buttons.iter().enumerate() {
            let enabled = host.option_enabled(&self.options[i].id);
            group_option_widget::set_current(tree, b, if enabled { i as i32 } else { NO_OPTION });
        }
    }

    /// `SubmitSeed` (the creation screen's `SubmitSeedEvent`, set to `UpdateContents` by the constructor): the host calls this
    /// when the creation screen reports [`WorldCreationOut::SeedSubmitted`].
    pub fn on_seed_submitted(&mut self, creation: &WorldCreationScreen, host: &mut dyn AdvancedSeedHost) {
        self.update_contents(creation, host);
    }

    /// `RefreshSecretSeedButton` (C# 166-205): the button is made when there is a seed to show or an entered or disabled
    /// secret seed, removed when there is none, else it shows whether a special seed is entered. The creation screen keeps the
    /// button's rectangle for its ring.
    pub fn refresh_secret_seed_button(&mut self, creation: &mut WorldCreationScreen, host: &mut dyn AdvancedSeedHost) {
        let flag = host.secret_seed_interface_count() > 0 || creation.has_entered_special_seed() || creation.has_disabled_secret_seed();
        let tree = &mut self.ui.tree;
        match (self.nodes.secret_button, flag) {
            (None, true) => {
                let num = self.nodes.seed_buttons.len();
                let (num2, num3) = ((num % 6) as f32, (num / 6) as f32);
                let b = new_group_option(tree, &self.assets, 1, None, None, WHITE, None, 1.0, 0.5, 10.0);
                {
                    let e = tree.get_mut(b);
                    e.width = SD::new(60.0, 0.0);
                    e.height = SD::new(60.0, 0.0);
                    e.h_align = num2 / 5.0;
                    e.top = SD::new(num3 * 67.0 + 3.0, 0.0);
                }
                set_rim(tree, b, 4);
                group_option_widget::set_show_highlight(tree, b, true);
                group_option_widget::set_current(tree, b, creation.has_entered_special_seed() as i32);
                let icon = widgets::new_image(tree, &self.assets, "Images/UI/WorldCreation/Seed_Secret");
                tree.get_mut(icon).left = SD::new(-1.0, 0.0);
                tree.append(b, icon);
                listen(tree, b, MouseKind::MouseOver);
                listen(tree, b, MouseKind::MouseOut);
                listen(tree, b, MouseKind::LeftClick);
                tree.append(self.nodes.region, b);
                self.nodes.secret_button = Some(b);
            }
            (Some(b), false) => {
                tree.remove_child(self.nodes.region, b);
                self.nodes.secret_button = None;
            }
            (Some(b), true) => group_option_widget::set_current(tree, b, creation.has_entered_special_seed() as i32),
            (None, false) => {}
        }
        creation.advanced_secret_seed_rect = self.nodes.secret_button.map(|b| {
            let d = self.ui.tree.dimensions(b);
            [d.x, d.y, d.width, d.height]
        });
    }

    /// `GetSecretSeedButton()`.
    pub fn secret_seed_button(&self) -> Option<NodeId> {
        self.nodes.secret_button
    }

    /// `HandleBackButtonUsage` (the back button command): `GoBack`.
    pub fn handle_back_button(&mut self, creation: &mut WorldCreationScreen) -> Vec<AdvancedOut> {
        let mut out = Vec::new();
        self.go_back(creation, &mut out);
        out
    }

    /// `Update`: a pending `UpdateContents`, the interface's mouse, the screen's mapping of the events, then the icons'
    /// `OnUpdate` (the zenith glitch, `UpdateIconOpacity`) in the tree's order.
    pub fn update(&mut self, input: &FrameInput, caller: &mut AdvancedCaller) -> Vec<AdvancedOut> {
        if self.state.pending_update_contents {
            self.update_contents(caller.creation, caller.host);
        }
        self.ui.events.clear();
        self.ui.update(input);
        let events = std::mem::take(&mut self.ui.events);
        let mut out = Vec::new();
        for ev in &events {
            self.handle(ev, caller, &mut out);
        }
        self.update_icons(caller.rng);
        out
    }

    /// The icon elements' `OnUpdate`: the zenith option's glitch step, then `UpdateIconOpacity` for each option icon.
    fn update_icons(&mut self, rng: &mut dyn CreationRandom) {
        let tree = &mut self.ui.tree;
        for i in 0..self.nodes.seed_buttons.len() {
            let (button, icon) = (self.nodes.seed_buttons[i], self.nodes.icons[i]);
            if matches!(self.options[i].icon, SeedIcon::Everything(_)) {
                step_glitch(&mut self.state.glitches[i], rng);
                let g = self.state.glitches[i];
                if let Widget::ImageFramed(f) = &mut tree.get_mut(icon).widget {
                    let (w, h) = (f.texture.size[0] as i32 / 7, f.texture.size[1] as i32 / 16);
                    f.frame = [w * g.variation, h * g.frame, w, h];
                }
            }
            let selected = group_option_widget::get(tree, button).map(|w| w.button.is_selected()).unwrap_or(false);
            let flag = selected || tree.get(button).is_mouse_hovering;
            let color = if flag { WHITE } else { idle_icon() };
            match &mut tree.get_mut(icon).widget {
                Widget::Image(img) => img.color = color,
                Widget::ImageFramed(f) => f.color = color,
                _ => {}
            }
        }
    }

    fn handle(&mut self, ev: &MouseEvent, caller: &mut AdvancedCaller, out: &mut Vec<AdvancedOut>) {
        let (k, l) = (ev.kind, ev.listening);
        let n = self.nodes.clone();
        if l == n.back {
            match k {
                MouseKind::MouseOver => {
                    self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
                    set_panel_colors(&mut self.ui.tree, ev.target, [73, 94, 171, 255], crate::bestiary_info::FANCY_MOUSE_OVER);
                }
                MouseKind::MouseOut => set_panel_colors(&mut self.ui.tree, ev.target, color_mul([63, 82, 151, 255], 0.8), [0, 0, 0, 255]),
                MouseKind::LeftDown => self.go_back(caller.creation, out),
                _ => {}
            }
        } else if l == n.random_button {
            match k {
                MouseKind::LeftDown => {
                    // `ClickRandomizeSeed`: `RandomizeSeed()` then `UpdateContents()`.
                    caller.creation.randomize_seed(caller.rng);
                    self.update_contents(caller.creation, caller.host);
                }
                MouseKind::MouseOver => self.show_key_description(RANDOM_SEED_KEY),
                MouseKind::MouseOut => self.clear_option_description(),
                _ => {}
            }
        } else if l == n.seed_plate {
            match k {
                MouseKind::LeftDown => {
                    // `Click_SetSeed`: `OpenSeedInputMenu()`.
                    let mut creation_out = Vec::new();
                    caller.creation.open_seed_input_menu(&mut creation_out);
                    out.extend(creation_out.into_iter().map(AdvancedOut::Creation));
                }
                MouseKind::MouseOver => self.show_key_description(SEED_KEY),
                MouseKind::MouseOut => self.clear_option_description(),
                _ => {}
            }
        } else if let Some(i) = n.seed_buttons.iter().position(|&b| b == l) {
            match k {
                MouseKind::LeftDown => {
                    // `ClickSeedOption`: `ToggleSeedOption(option)` then `UpdateContents()` (after the host's write).
                    let mut creation_out = Vec::new();
                    caller.creation.toggle_seed_option(&self.options[i].id, &mut creation_out);
                    out.extend(creation_out.into_iter().map(AdvancedOut::Creation));
                    self.state.pending_update_contents = true;
                }
                MouseKind::MouseOver => {
                    let (d, t) = (self.options[i].description.clone(), self.options[i].title.clone());
                    self.show_option_description(&d, Some(&t));
                }
                MouseKind::MouseOut => self.clear_option_description(),
                _ => {}
            }
        } else if Some(l) == n.secret_button {
            match k {
                MouseKind::LeftClick => {
                    self.ui.tree.sounds.push(12);
                    out.push(AdvancedOut::OpenSecretSeedsList);
                }
                MouseKind::MouseOver => self.show_secret_seed_description(caller),
                MouseKind::MouseOut => self.clear_option_description(),
                _ => {}
            }
        }
    }

    /// `ShowOptionDescription(evt, listeningElement)` (C# 336-348) for a button with a description key: the text, and the title
    /// when `<key>_Title` exists.
    fn show_key_description(&mut self, key: &str) {
        let desc = self.texts.get(key);
        let title_key = format!("{key}_Title");
        let title = self.texts.0.contains_key(&title_key).then(|| self.texts.get(&title_key));
        self.show_option_description(&desc, title.as_deref());
    }

    /// `ShowSecretSeedDescription` (C# 350-357): the joined secret seed texts wrapped to the description's inner size at scale 0.7.
    fn show_secret_seed_description(&mut self, caller: &mut AdvancedCaller) {
        let inner = self.ui.tree.inner_dimensions(self.nodes.description_text);
        let s = caller.creation.joined_secret_seed_string(caller.measure, caller.line_spacing, inner.width / 0.7, inner.height / 0.7);
        text::ui_text_set_text(&mut self.ui.tree, self.nodes.description_text, &s);
        let t = self.texts.get("UI.WorldDescriptionSecretSeeds_Title");
        text::ui_text_set_text(&mut self.ui.tree, self.nodes.title_text, &t);
    }

    /// `ShowOptionDescription(description, title)` (C# 359-366).
    fn show_option_description(&mut self, description: &str, title: Option<&str>) {
        text::ui_text_set_text(&mut self.ui.tree, self.nodes.description_text, description);
        if let Some(t) = title {
            text::ui_text_set_text(&mut self.ui.tree, self.nodes.title_text, t);
        }
    }

    /// `ClearOptionDescription` (C# 368-371).
    fn clear_option_description(&mut self) {
        let (d, t) = (self.texts.get("UI.WorldDescriptionDefault"), self.texts.get("UI.WorldDescriptionDefault_Title"));
        self.show_option_description(&d, Some(&t));
    }

    /// `GoBack` (C# 476-482): the ring is reset, the creation screen is the go-back target, sound 11, then the creation screen
    /// becomes the menu state (out event).
    fn go_back(&mut self, creation: &mut WorldCreationScreen, out: &mut Vec<AdvancedOut>) {
        creation.reset_special_seed_ring();
        creation.go_back_target = GoBackTarget::This;
        self.ui.tree.sounds.push(11);
        out.push(AdvancedOut::GoBack);
    }

    /// `Draw` (C# 497-502): the secret seed button's `OnDraw` is the creation screen's ring callback (run before the button; its
    /// result is [`WorldCreationScreen::ring_draw`]), then the tree. `DrawSeedSystems` is the host's.
    pub fn draw(&mut self, creation: &mut WorldCreationScreen, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        creation.ring_draw = None;
        if let Some(b) = self.nodes.secret_button {
            let d = self.ui.tree.dimensions(b);
            creation.advanced_secret_seed_rect = Some([d.x, d.y, d.width, d.height]);
            let a = creation.ui.tree.dimensions(creation.nodes.advanced_seed);
            creation.draw_special_seed_ring_callback([a.x, a.y, a.width, a.height], None, input.text.glyph_time);
        }
        draw::draw_tree(&mut self.ui.tree, self.root, *input, batch)
    }
}

/// `InnerHighlightRim = rim`.
fn set_rim(tree: &mut ElementTree, id: NodeId, rim: i32) {
    if let Widget::GroupOption(w) = &mut tree.get_mut(id).widget {
        w.button.inner_highlight_rim = rim;
    }
}

/// The zenith icon's `OnUpdate`: the counter, the frame, the variation (the same draws as `AWorldListItem`'s).
fn step_glitch(g: &mut Glitch, rng: &mut dyn CreationRandom) {
    let (mut min, mut num) = (3, 3);
    if g.frame == 0 {
        min = 15;
        num = 120;
    }
    g.counter += 1;
    if g.counter >= rng.next_range(min, num + 1) {
        g.counter = 0;
        g.frame = (g.frame + 1) % 16;
        if (g.frame == 4 || g.frame == 8 || g.frame == 12) && rng.next_max(3) == 0 {
            g.variation = rng.next_max(7);
        }
    }
}

/// `MakeBackAndCreatebuttons` (C# 456-474): the Apply button, scale 0.65, large, half the width less 10, 50 high, 43 above the
/// bottom, centred, with the faded hover and the press.
fn make_apply_button(tree: &mut ElementTree, assets: &Assets, label: &str, outer: NodeId) -> NodeId {
    let b = text::new_text_panel(tree, assets, label, 0.65, true);
    {
        let e = tree.get_mut(b);
        e.width = SD::new(-10.0, 0.5);
        e.height = SD::new(50.0, 0.0);
        e.v_align = 1.0;
        e.h_align = 0.5;
        e.top = SD::new(-43.0, 0.0);
    }
    listen(tree, b, MouseKind::MouseOver);
    listen(tree, b, MouseKind::MouseOut);
    listen(tree, b, MouseKind::LeftDown);
    tree.append(outer, b);
    b
}

/// `AddSeedButtons` (C# 402-455): the random seed button (40 by 40, no highlight, the random icon) and the seed row (title
/// distance 29), 44 from the left.
fn add_seed_buttons(tree: &mut ElementTree, assets: &Assets, texts: &CreationTexts, info: NodeId) -> (NodeId, NodeId) {
    let num = 44.0f32;
    let random = new_group_option(tree, assets, 1, None, Some(&texts.get(RANDOM_SEED_KEY)), WHITE, None, 1.0, 0.5, 10.0);
    {
        let e = tree.get_mut(random);
        e.width = SD::new(40.0, 0.0);
        e.height = SD::new(40.0, 0.0);
        e.h_align = 0.0;
        e.top = SD::new(0.0, 0.0);
    }
    group_option_widget::set_show_highlight(tree, random, false);
    let icon = widgets::new_image(tree, assets, "Images/UI/WorldCreation/IconEvilRandom");
    {
        let e = tree.get_mut(icon);
        e.ignores_mouse = true;
        e.h_align = 0.5;
        e.v_align = 0.5;
    }
    tree.append(random, icon);
    listen(tree, random, MouseKind::LeftDown);
    listen(tree, random, MouseKind::MouseOver);
    listen(tree, random, MouseKind::MouseOut);
    tree.append(info, random);
    let plate = creation_buttons::new_name_button(tree, assets, &texts.get("UI.WorldCreationSeed"), &texts.get("UI.WorldCreationSeedEmpty"), &texts.get("UI.PlayerNameSlot"));
    creation_buttons::name_button_set_description(tree, plate, Some(&texts.get(SEED_KEY)));
    {
        let e = tree.get_mut(plate);
        e.width = SD::new(-num, 1.0);
        e.h_align = 0.0;
        e.left = SD::new(num, 0.0);
        e.top = SD::new(0.0, 0.0);
    }
    creation_buttons::name_button_set_distance(tree, plate, 29.0);
    listen(tree, plate, MouseKind::LeftDown);
    listen(tree, plate, MouseKind::MouseOver);
    listen(tree, plate, MouseKind::MouseOut);
    tree.append(info, plate);
    (random, plate)
}

/// `AddListArea` (C# 118-164): the list (48 narrower than the container, 138 shorter, 44 down, 24 in) and its scroll bar (4
/// lower, 8 shorter), appended only when scrolling is allowed.
fn add_list_area(tree: &mut ElementTree, assets: &Assets, info: NodeId, allow_scrolling: bool) -> (NodeId, NodeId) {
    let mut num = 0i32;
    let l = list::new_list(tree, "UIList");
    {
        let e = tree.get_mut(l);
        e.width = SD::new(-48.0, 1.0);
        e.height = SD::new((-138 - num * 2) as f32, 1.0);
        e.h_align = 0.0;
        e.v_align = 0.0;
        e.top = SD::new((44 + num) as f32, 0.0);
        e.left = SD::new(24.0, 0.0);
    }
    num = 4;
    let sb = widgets::new_scrollbar(tree, assets, false);
    {
        let e = tree.get_mut(sb);
        e.height = SD::new((-138 - num * 2) as f32, 1.0);
        e.top = SD::new((44 + num) as f32, 0.0);
        e.h_align = 1.0;
    }
    list::set_scrollbar(tree, l, sb);
    tree.append(info, l);
    if allow_scrolling {
        tree.append(info, sb);
    }
    (l, sb)
}

/// `AddSpecialSeedOptions` and `PrepareSeedButtons`, `CreateButton` (C# 214-293): the region (rows of six, 70 each less 10) with
/// one 60 by 60 button per option, at `HAlign = i % 6 / 5` and `Top = i / 6 * 67 + 3`, each holding its icon element.
fn add_special_seed_options(tree: &mut ElementTree, assets: &Assets, list_area: NodeId, options: &[SeedOptionIn]) -> (NodeId, Vec<NodeId>, Vec<NodeId>) {
    let mut buttons = Vec::new();
    let mut icons = Vec::new();
    for (i, o) in options.iter().enumerate() {
        let b = new_group_option(tree, assets, i as i32, None, Some(&o.description), WHITE, None, 1.0, 1.0, 16.0);
        {
            let e = tree.get_mut(b);
            e.width = SD::new(60.0, 0.0);
            e.height = SD::new(60.0, 0.0);
        }
        set_rim(tree, b, 4);
        let icon = match &o.icon {
            SeedIcon::Image(p) => widgets::new_image(tree, assets, p),
            SeedIcon::Everything(p) => {
                let t = assets.get(p);
                widgets::new_image_framed(tree, assets, p, [0, 0, t.size[0] as i32 / 7, t.size[1] as i32 / 16])
            }
        };
        tree.get_mut(icon).left = SD::new(-1.0, 0.0);
        tree.append(b, icon);
        listen(tree, b, MouseKind::MouseOver);
        listen(tree, b, MouseKind::MouseOut);
        buttons.push(b);
        icons.push(icon);
    }
    let region = element(tree, SD::new(0.0, 1.0), SD::new((options.len() as f32 / 6.0).ceil() * 70.0 - 10.0, 0.0));
    list::add(tree, list_area, region);
    for (i, &b) in buttons.iter().enumerate() {
        let e = tree.get_mut(b);
        e.h_align = (i % 6) as f32 / 5.0;
        e.top = SD::new(((i / 6) * 67 + 3) as f32, 0.0);
        listen(tree, b, MouseKind::LeftDown);
        tree.append(region, b);
    }
    (region, buttons, icons)
}

/// `AddDescriptionPanel` (C# 327-396): the sliced panel (88 high, 2 down, at the bottom), the title (scale 0.82), a separator at
/// 22 and the wrapped description (scale 0.7).
fn add_description_panel(tree: &mut ElementTree, assets: &Assets, texts: &CreationTexts, container: NodeId) -> (NodeId, NodeId, NodeId) {
    let num = 0.0f32;
    let sliced = widgets::new_sliced_image(tree, assets, "Images/UI/CharCreation/CategoryPanelHighlight");
    {
        let e = tree.get_mut(sliced);
        e.h_align = 0.5;
        e.v_align = 1.0;
        e.width = SD::new((0.0 - num) * 2.0, 1.0);
        e.left = SD::new(0.0 - num, 0.0);
        e.height = SD::new(88.0, 0.0);
        e.top = SD::new(2.0, 0.0);
    }
    if let Widget::Sliced(s) = &mut tree.get_mut(sliced).widget {
        s.set_slice_depths(10, 10, 10, 10);
        s.color = color_mul(LIGHT_GRAY, 0.7);
    }
    tree.append(container, sliced);
    let title = text::new_ui_text(tree, assets, &texts.get("UI.WorldDescriptionDefault"), 0.82, false);
    {
        let e = tree.get_mut(title);
        e.h_align = 0.0;
        e.v_align = 0.0;
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(24.0, 0.0);
        e.top = SD::new(0.0, 0.0);
        e.padding[0] = 20.0;
        e.padding[2] = 20.0;
        e.padding[1] = 6.0;
    }
    tree.append(sliced, title);
    let sep = widgets::new_horizontal_separator(tree, assets, true);
    {
        let e = tree.get_mut(sep);
        e.width = SD::new(0.0, 1.0);
        e.top = SD::new(22.0, 0.0);
        e.v_align = 0.0;
    }
    if let Widget::HSeparator(s) = &mut tree.get_mut(sep).widget {
        s.color = [131, 135, 183, 255];
    }
    tree.append(sliced, sep);
    let desc = text::new_ui_text(tree, assets, &texts.get("UI.WorldDescriptionDefault"), 0.7, false);
    {
        let e = tree.get_mut(desc);
        e.h_align = 0.0;
        e.v_align = 0.0;
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(-30.0, 1.0);
        e.top = SD::new(25.0, 0.0);
        e.padding[0] = 20.0;
        e.padding[2] = 20.0;
        e.padding[1] = 6.0;
    }
    text::ui_text_set_wrapped(tree, desc, true);
    tree.append(sliced, desc);
    (sliced, title, desc)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::world_creation::tests::{assets as creation_assets, frame, input as creation_input, Seq};
    use std::collections::HashMap;

    #[derive(Default)]
    pub(crate) struct FakeHost {
        pub enabled: HashMap<String, bool>,
        pub secret_count: usize,
    }
    impl AdvancedSeedHost for FakeHost {
        fn option_enabled(&mut self, id: &str) -> bool {
            self.enabled.get(id).copied().unwrap_or(false)
        }
        fn secret_seed_interface_count(&mut self) -> usize {
            self.secret_count
        }
    }

    pub(crate) fn advanced_assets() -> Assets {
        let mut a = creation_assets();
        for n in ["Seed_Secret", "Seed_A", "Seed_B", "Seed_C", "Seed_D", "Seed_E", "Seed_F", "Seed_G"] {
            a.add(&format!("Images/UI/WorldCreation/{n}"), 56, 56);
        }
        a.add("Images/UI/WorldCreation/Everything", 70, 160);
        a
    }

    pub(crate) fn options(n: usize) -> Vec<SeedOptionIn> {
        (0..n)
            .map(|i| SeedOptionIn {
                id: format!("opt{i}"),
                title: format!("Title {i}"),
                description: format!("Desc {i}"),
                icon: if i == 7 { SeedIcon::Everything("Images/UI/WorldCreation/Everything".into()) } else { SeedIcon::Image(format!("Images/UI/WorldCreation/Seed_{}", (b'A' + i as u8) as char)) },
            })
            .collect()
    }

    pub(crate) fn advanced_input(n: usize, scrolling: bool) -> AdvancedInput {
        AdvancedInput { screen: [800.0, 600.0], ui_scale: 1.0, texts: CreationTexts::default(), options: options(n), allow_scrolling: scrolling, assets: advanced_assets() }
    }

    pub(crate) fn creation() -> WorldCreationScreen {
        let mut c = WorldCreationScreen::new(creation_input(false, 0));
        c.open(&frame());
        c
    }

    fn rect(s: &AdvancedScreen, n: NodeId) -> [f32; 4] {
        let d = s.ui.tree.dimensions(n);
        [d.x, d.y, d.width, d.height]
    }

    fn close(a: [f32; 4], b: [f32; 4]) {
        for i in 0..4 {
            assert!((a[i] - b[i]).abs() < 0.01, "{a:?} vs {b:?}");
        }
    }

    fn caller<'a>(c: &'a mut WorldCreationScreen, rng: &'a mut Seq, host: &'a mut FakeHost, measure: &'a dyn Fn(&str) -> f32) -> AdvancedCaller<'a> {
        AdvancedCaller { creation: c, rng, host, measure, line_spacing: 20.0 }
    }

    fn ev(kind: MouseKind, l: NodeId) -> MouseEvent {
        MouseEvent { kind, listening: l, target: l, mouse: [0.0, 0.0], scroll: None }
    }

    fn fire(s: &mut AdvancedScreen, c: &mut WorldCreationScreen, host: &mut FakeHost, e: MouseEvent) -> Vec<AdvancedOut> {
        let mut rng = Seq(vec![]);
        let m = |t: &str| t.len() as f32 * 10.0;
        let mut out = Vec::new();
        s.handle(&e, &mut caller(c, &mut rng, host, &m), &mut out);
        out
    }

    fn desc_of(s: &AdvancedScreen, n: NodeId) -> String {
        match &s.ui.tree.get(n).widget {
            Widget::Text(t) => t.text.clone(),
            _ => panic!(),
        }
    }

    #[test]
    fn the_page_is_laid_out_as_vanilla_builds_it() {
        let mut c = creation();
        let mut h = FakeHost::default();
        let s = AdvancedScreen::new(advanced_input(8, false), &mut c, &mut h);
        let n = &s.nodes;
        // 500 wide, 400 high (600 - 200, the max), 202 down; the panel 298 high (400 - 102).
        close(rect(&s, n.outer), [150.0, 202.0, 500.0, 400.0]);
        close(rect(&s, n.panel), [150.0, 202.0, 500.0, 298.0]);
        // The info container: padding 10, the content padded 8 above and 12 below.
        close(rect(&s, n.info), [150.0, 210.0, 500.0, 278.0]);
        close(rect(&s, n.random_button), [160.0, 210.0, 40.0, 40.0]);
        close(rect(&s, n.seed_plate), [204.0, 210.0, 436.0, 40.0]);
        // The list: 48 narrower, 138 shorter, 44 down, 24 in.
        close(rect(&s, n.list), [184.0, 254.0, 432.0, 140.0]);
        close(rect(&s, n.description_panel), [160.0, 402.0, 480.0, 88.0]);
        // The apply button: half the width less 10, 43 above the bottom.
        close(rect(&s, n.back), [280.0, 202.0 + 400.0 - 43.0 - 50.0, 240.0, 50.0]);
        // The region holds two rows (8 options): 2 * 70 - 10.
        close(rect(&s, n.region), [184.0, 254.0, 432.0, 130.0]);
        // The scroll bar is not attached without scrolling.
        assert!(s.ui.tree.get(n.scrollbar).parent.is_none());
        assert_eq!(s.ui.tree.get(n.outer).max_height.pixels, 400.0);
    }

    #[test]
    fn scrolling_attaches_the_scroll_bar_and_lifts_the_height_cap() {
        let mut c = creation();
        let mut h = FakeHost::default();
        let s = AdvancedScreen::new(advanced_input(3, true), &mut c, &mut h);
        assert_eq!(s.ui.tree.get(s.nodes.scrollbar).parent, Some(s.nodes.info));
        assert_eq!(s.ui.tree.get(s.nodes.info).children().to_vec()[..4], [s.nodes.random_button, s.nodes.seed_plate, s.nodes.list, s.nodes.scrollbar]);
        assert!(s.ui.tree.get(s.nodes.outer).max_height.percent >= 1.0 || s.ui.tree.get(s.nodes.outer).max_height.pixels != 400.0);
        let sb = rect(&s, s.nodes.scrollbar);
        // 4 lower than the list, 8 shorter, at the right edge of the info container's inner width.
        assert_eq!((sb[1], sb[3]), (258.0, 132.0));
    }

    #[test]
    fn the_children_are_appended_in_vanilla_order_and_the_option_buttons_are_placed() {
        let mut c = creation();
        let mut h = FakeHost::default();
        let s = AdvancedScreen::new(advanced_input(8, false), &mut c, &mut h);
        let n = &s.nodes;
        assert_eq!(s.ui.tree.get(n.info).children().to_vec(), vec![n.random_button, n.seed_plate, n.list, n.description_panel]);
        assert_eq!(s.ui.tree.get(n.outer).children().to_vec(), vec![n.panel, n.back]);
        // The button list order equals the option order; six per row.
        assert_eq!(s.ui.tree.get(n.region).children().to_vec(), n.seed_buttons);
        for (i, &b) in n.seed_buttons.iter().enumerate() {
            let w = group_option_widget::get(&s.ui.tree, b).unwrap();
            assert_eq!(w.button.option, i as i32);
            assert_eq!(w.button.description.as_deref(), Some(format!("Desc {i}").as_str()));
            assert_eq!(w.button.inner_highlight_rim, 4);
            let want_x = 184.0 + (432.0 - 60.0) * ((i % 6) as f32 / 5.0);
            close(rect(&s, b), [want_x, 254.0 + ((i / 6) * 67 + 3) as f32, 60.0, 60.0]);
            // The icon element is the only child, one pixel to the left.
            assert_eq!(s.ui.tree.get(b).children().to_vec(), vec![n.icons[i]]);
            assert_eq!(s.ui.tree.get(n.icons[i]).left.pixels, -1.0);
        }
        // The zenith option's icon is the first 10 by 10 frame of its 7 by 16 sheet.
        assert!(matches!(&s.ui.tree.get(n.icons[7]).widget, Widget::ImageFramed(f) if f.frame == [0, 0, 10, 10]));
        // The description panel: title, separator, the wrapped description.
        let kids = s.ui.tree.get(n.description_panel).children().to_vec();
        assert_eq!(kids[0], n.title_text);
        assert_eq!(kids[2], n.description_text);
        assert!(matches!(&s.ui.tree.get(kids[1]).widget, Widget::HSeparator(x) if x.color == [131, 135, 183, 255]));
        assert!(matches!(&s.ui.tree.get(n.description_text).widget, Widget::Text(t) if t.is_wrapped && t.text_scale == 0.7));
        assert!(matches!(&s.ui.tree.get(n.title_text).widget, Widget::Text(t) if t.text_scale == 0.82));
        assert!(matches!(&s.ui.tree.get(n.description_panel).widget, Widget::Sliced(x) if x.color == [147, 147, 147, 178]));
    }

    #[test]
    fn the_buttons_follow_the_enabled_options_and_the_seed_row_shows_the_seed() {
        let mut c = creation();
        c.set_seed_text("1234");
        let mut h = FakeHost::default();
        h.enabled.insert("opt2".into(), true);
        let mut s = AdvancedScreen::new(advanced_input(4, false), &mut c, &mut h);
        let cur = |s: &AdvancedScreen| s.nodes.seed_buttons.iter().map(|&b| group_option_widget::get(&s.ui.tree, b).unwrap().button.is_selected()).collect::<Vec<_>>();
        assert_eq!(cur(&s), vec![false, false, true, false]);
        assert_eq!(crate::world_creation::tests::contents(&c, c.nodes.seed_plate).0, "1234");
        let plate = match &s.ui.tree.get(s.nodes.seed_plate).widget {
            Widget::NameButton(b) => b.contents.clone(),
            _ => panic!(),
        };
        assert_eq!(plate.as_deref(), Some("1234"));
        h.enabled.insert("opt0".into(), true);
        h.enabled.insert("opt2".into(), false);
        c.set_seed_text("");
        s.on_seed_submitted(&c, &mut h);
        assert_eq!(cur(&s), vec![true, false, false, false]);
    }

    #[test]
    fn the_secret_seed_button_follows_what_there_is_to_show() {
        let mut c = creation();
        let mut h = FakeHost::default();
        let mut s = AdvancedScreen::new(advanced_input(8, false), &mut c, &mut h);
        assert!(s.secret_seed_button().is_none() && c.advanced_secret_seed_rect.is_none());
        // A tracked secret seed makes the button, after the eighth option: column 2 of row 1.
        h.secret_count = 2;
        s.refresh_secret_seed_button(&mut c, &mut h);
        let b = s.secret_seed_button().expect("button");
        close(rect(&s, b), [184.0 + 372.0 * (2.0 / 5.0), 254.0 + 70.0, 60.0, 60.0]);
        assert_eq!(c.advanced_secret_seed_rect, Some(rect(&s, b)));
        let w = group_option_widget::get(&s.ui.tree, b).unwrap();
        assert!(!w.button.is_selected() && w.button.description.is_none() && w.button.inner_highlight_rim == 4);
        assert_eq!(s.ui.tree.get(s.nodes.region).children().last(), Some(&b));
        // An entered secret seed selects it; no seeds and none entered removes it.
        c.state.secret_seed_texts_entered.push("x".into());
        s.refresh_secret_seed_button(&mut c, &mut h);
        assert!(group_option_widget::get(&s.ui.tree, b).unwrap().button.is_selected());
        h.secret_count = 0;
        c.state.secret_seed_texts_entered.clear();
        s.refresh_secret_seed_button(&mut c, &mut h);
        assert!(s.secret_seed_button().is_none() && c.advanced_secret_seed_rect.is_none());
        // A disabled seed keeps it too.
        c.state.disabled_secret_seed_texts_entered.push("y".into());
        s.refresh_secret_seed_button(&mut c, &mut h);
        assert!(s.secret_seed_button().is_some());
    }

    #[test]
    fn an_option_click_toggles_through_the_creation_screen_and_updates_after_the_host() {
        let mut c = creation();
        let mut h = FakeHost::default();
        let mut s = AdvancedScreen::new(advanced_input(4, false), &mut c, &mut h);
        c.state.seed = "drunk world".into();
        c.state.is_special_seed_text = true;
        let b = s.nodes.seed_buttons[1];
        let out = fire(&mut s, &mut c, &mut h, ev(MouseKind::LeftDown, b));
        assert_eq!(out, vec![AdvancedOut::Creation(WorldCreationOut::ToggleSeedOption("opt1".into()))]);
        // A special seed text is cleared by the toggle.
        assert_eq!((c.state.seed.as_str(), c.state.is_special_seed_text), ("", false));
        assert!(s.state.pending_update_contents);
        // The host performs the write; the next update reads it.
        h.enabled.insert("opt1".into(), true);
        let mut rng = Seq(vec![]);
        let m = |t: &str| t.len() as f32 * 10.0;
        s.update(&frame(), &mut caller(&mut c, &mut rng, &mut h, &m));
        assert!(!s.state.pending_update_contents);
        assert!(group_option_widget::get(&s.ui.tree, b).unwrap().button.is_selected());
    }

    #[test]
    fn the_random_and_seed_buttons_act_through_the_creation_screen() {
        let mut c = creation();
        let mut h = FakeHost::default();
        let mut s = AdvancedScreen::new(advanced_input(2, false), &mut c, &mut h);
        let r = s.nodes.random_button;
        let mut rng = Seq(vec![98765]);
        let m = |t: &str| t.len() as f32 * 10.0;
        let mut out = Vec::new();
        s.handle(&ev(MouseKind::LeftDown, r), &mut caller(&mut c, &mut rng, &mut h, &m), &mut out);
        assert!(out.is_empty());
        assert_eq!(c.state.seed, "98765");
        let shown = match &s.ui.tree.get(s.nodes.seed_plate).widget {
            Widget::NameButton(b) => b.contents.clone(),
            _ => panic!(),
        };
        assert_eq!(shown.as_deref(), Some("98765"));
        let p = s.nodes.seed_plate;
        let out = fire(&mut s, &mut c, &mut h, ev(MouseKind::LeftDown, p));
        assert_eq!(out, vec![AdvancedOut::Creation(WorldCreationOut::OpenSeedInput)]);
        assert!(c.ui.tree.sounds.contains(&10));
    }

    #[test]
    fn hover_shows_the_description_and_title_and_leaving_restores_the_default() {
        let mut c = creation();
        let mut h = FakeHost::default();
        let mut s = AdvancedScreen::new(advanced_input(4, false), &mut c, &mut h);
        let b = s.nodes.seed_buttons[3];
        fire(&mut s, &mut c, &mut h, ev(MouseKind::MouseOver, b));
        assert_eq!((desc_of(&s, s.nodes.description_text), desc_of(&s, s.nodes.title_text)), ("Desc 3".into(), "Title 3".into()));
        fire(&mut s, &mut c, &mut h, ev(MouseKind::MouseOut, b));
        assert_eq!((desc_of(&s, s.nodes.description_text), desc_of(&s, s.nodes.title_text)), ("UI.WorldDescriptionDefault".into(), "UI.WorldDescriptionDefault_Title".into()));
        // The random button has no `_Title` text (the title stays), the seed row's key has one in the caller's table.
        let r = s.nodes.random_button;
        fire(&mut s, &mut c, &mut h, ev(MouseKind::MouseOver, r));
        assert_eq!((desc_of(&s, s.nodes.description_text), desc_of(&s, s.nodes.title_text)), ("UI.WorldCreationRandomizeSeedDescription".into(), "UI.WorldDescriptionDefault_Title".into()));
        s.texts.0.insert("UI.WorldDescriptionSeed_Title".into(), "Seed".into());
        let p = s.nodes.seed_plate;
        fire(&mut s, &mut c, &mut h, ev(MouseKind::MouseOver, p));
        assert_eq!((desc_of(&s, s.nodes.description_text), desc_of(&s, s.nodes.title_text)), ("UI.WorldDescriptionSeed".into(), "Seed".into()));
    }

    #[test]
    fn the_secret_seed_button_shows_the_joined_texts_and_opens_the_list() {
        let mut c = creation();
        c.state.secret_seed_texts_entered = vec!["aaaa".into(), "bbbb".into(), "cc".into()];
        let mut h = FakeHost { secret_count: 1, ..Default::default() };
        let mut s = AdvancedScreen::new(advanced_input(4, false), &mut c, &mut h);
        let b = s.secret_seed_button().unwrap();
        fire(&mut s, &mut c, &mut h, ev(MouseKind::MouseOver, b));
        assert_eq!(desc_of(&s, s.nodes.title_text), "UI.WorldDescriptionSecretSeeds_Title");
        // Wrapped at the description's inner width over 0.7 (10 pixels per character): the entries are joined with `|`.
        let text = desc_of(&s, s.nodes.description_text);
        assert!(text.replace('\n', "|").starts_with("aaaa|bbbb"), "{text}");
        let out = fire(&mut s, &mut c, &mut h, ev(MouseKind::LeftClick, b));
        assert_eq!(out, vec![AdvancedOut::OpenSecretSeedsList]);
        assert!(s.ui.tree.sounds.contains(&12));
    }

    #[test]
    fn apply_goes_back_resetting_the_ring_and_has_the_faded_hover() {
        let mut c = creation();
        let mut h = FakeHost::default();
        let mut s = AdvancedScreen::new(advanced_input(2, false), &mut c, &mut h);
        c.go_back_target = GoBackTarget::Advanced;
        c.ring.ring_point = 5.0;
        let b = s.nodes.back;
        fire(&mut s, &mut c, &mut h, ev(MouseKind::MouseOver, b));
        assert_eq!(s.ui.tree.sounds, vec![12]);
        assert!(matches!(&s.ui.tree.get(b).widget, Widget::TextPanel(t) if t.panel.background_color == [73, 94, 171, 255]));
        fire(&mut s, &mut c, &mut h, ev(MouseKind::MouseOut, b));
        assert!(matches!(&s.ui.tree.get(b).widget, Widget::TextPanel(t) if t.panel.background_color == [50, 65, 120, 204] && t.panel.border_color == [0, 0, 0, 255]));
        let out = fire(&mut s, &mut c, &mut h, ev(MouseKind::LeftDown, b));
        assert_eq!(out, vec![AdvancedOut::GoBack]);
        assert_eq!((c.go_back_target, c.ring.ring_point), (GoBackTarget::This, 0.0));
        assert!(s.ui.tree.sounds.contains(&11));
        // The back button command does the same.
        c.go_back_target = GoBackTarget::Advanced;
        assert_eq!(s.handle_back_button(&mut c), vec![AdvancedOut::GoBack]);
        assert_eq!(c.go_back_target, GoBackTarget::This);
    }

    #[test]
    fn the_icons_dim_until_selected_or_hovered_and_the_zenith_icon_glitches() {
        let mut c = creation();
        let mut h = FakeHost::default();
        h.enabled.insert("opt1".into(), true);
        let mut s = AdvancedScreen::new(advanced_input(8, false), &mut c, &mut h);
        let mut rng = Seq(vec![]);
        s.update_icons(&mut rng);
        let color = |s: &AdvancedScreen, i: usize| match &s.ui.tree.get(s.nodes.icons[i]).widget {
            Widget::Image(x) => x.color,
            Widget::ImageFramed(x) => x.color,
            _ => panic!(),
        };
        // White times 0.5 truncates to 127; the enabled option and a hovered one are white.
        assert_eq!((color(&s, 0), color(&s, 1)), ([127, 127, 127, 127], WHITE));
        let b = s.nodes.seed_buttons[0];
        s.ui.tree.get_mut(b).is_mouse_hovering = true;
        s.update_icons(&mut rng);
        assert_eq!(color(&s, 0), WHITE);
        // The zenith icon (index 7): the counter counts up to the random limit (`Next(15, 121)` is the minimum, 15, in the
        // fixture stream), then the frame moves on.
        assert_eq!(color(&s, 7), [127, 127, 127, 127]);
        for _ in 0..14 {  // 16 steps in all: the 15th wraps the counter, the 16th counts again

            s.update_icons(&mut rng);
        }
        assert_eq!(s.state.glitches[7], Glitch { counter: 1, frame: 1, variation: 0 });
        assert!(matches!(&s.ui.tree.get(s.nodes.icons[7]).widget, Widget::ImageFramed(f) if f.frame == [0, 10, 10, 10]));
        // A non-zenith option never steps.
        assert_eq!(s.state.glitches[0], Glitch::default());
    }

    #[test]
    fn the_screen_draws_and_the_ring_follows_the_secret_seed_button() {
        let mut c = creation();
        c.state.secret_seed_texts_entered.push("x".into());
        let mut h = FakeHost { secret_count: 1, ..Default::default() };
        let mut s = AdvancedScreen::new(advanced_input(8, false), &mut c, &mut h);
        s.open(&frame());
        c.go_back_target = GoBackTarget::Advanced;
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&mut c, &DrawInput::default(), &mut batch).expect("draw");
        let textures = batch.calls().iter().filter(|x| matches!(x, trs_render::ui::UiCall::Texture { .. })).count();
        // Panels, the nine-slices of 9 buttons (plus rims), the icons, the name button, the description panel: well over 60 calls.
        assert!(textures > 60, "{textures}");
        let ring = c.ring_draw.as_ref().expect("the ring record");
        // The ring is made around the secret seed button: opacity 0.5 (the advanced screen is the go-back target).
        assert_eq!(ring.opacity, 0.5);
        assert!(!ring.pairs.is_empty());
        let b = s.secret_seed_button().unwrap();
        assert_eq!(c.advanced_secret_seed_rect, Some(rect(&s, b)));
        // Without an entered secret seed there is no ring.
        c.state.secret_seed_texts_entered.clear();
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&mut c, &DrawInput::default(), &mut batch).expect("draw");
        assert!(c.ring_draw.is_none());
    }
}
