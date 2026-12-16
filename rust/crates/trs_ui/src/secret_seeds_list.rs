//! The secret seeds list `UIWorldCreationAdvancedSecretSeedsList` (GameContent/UI/States/UIWorldCreationAdvancedSecretSeedsList.cs,
//! plan 70, 8g3h: lines 1-448: the constructor 41-47, `BuildPage` 48-132, the description panel 133-163, `MouseOverSeed` and
//! the glow ring 164-206, `CustomSort` 207-220, `ClickSecretSeed` and the particles 221-345, `Recalculate` 346-365, the Apply
//! button and `GoBack` 366-411, the descriptions 416-433, `Draw` 434-448).
//!
//! Pattern A: an element tree owned by its [`UserInterface`]. One full-width 40 high [`crate::group_option_widget`] button per
//! unlocked secret seed (its text is the text the player typed to unlock it), in a [`crate::list`] with a custom sort and a scroll
//! bar that attaches when the list can scroll, and the Apply button and the description panel below.
//!
//! Caller inputs (decision 128, no C# side): [`SecretSeedsInput`]: the screen size and scale, the texts by vanilla key
//! (`UI.Apply`, `UI.WorldDescriptionDefault`), the texture table, and `SecretSeedsTracker.SeedsForInterface` as
//! [`SecretSeedIn`] (the caller's id, `TextThatWasUsedToUnlock`, the resolved `Localization` text, `Enabled`).
//!
//! Out events ([`SecretSeedsOut`], never performed): `EnableSecretSeed` and `DisableSecretSeed` (`WorldGen.SecretSeed.Enable`
//! and `Disable`), `SecretSeedParticles` (the geometry of `SpawnParticles`; the dust and particle systems and their `Main.rand`
//! draws are the host's, as for the creation screen's unlock effect), `ClearSeedEffects` (`SeedDust.Clear()` and
//! `SeedParticleSystem.Clear()` of `BuildPage`, handed out by [`SecretSeedsListScreen::open`]) and `GoBack`
//! (`Main.MenuUI.SetState(_creationState)`; the host then calls
//! [`crate::world_creation_advanced::AdvancedScreen::refresh_secret_seed_button`]). `AddSeedFromSeedmenu` and
//! `RemoveSeedFromSeedMenu` are writes of the creation screen's own client state and are applied through the `creation`
//! argument ([`WorldCreationScreen::add_seed_from_seed_menu`]).
//!
//! Client-kept (UI only): the enabled flag of each seed (it mirrors `SecretSeed.Enabled`, which only this screen's click
//! changes), and whether the scroll bar is attached.
//!
//! Not ported: `SetupGamepadPoints` (decision 127), `DrawSeedSystems` (the host's), the particle spawn code.
//! Difference: `CustomSort` compares the unlock texts with `string.CompareTo` (culture sensitive); here a case-insensitive
//! character compare with lower case first on a tie (see the status).

use trs_render::ui::{UiBatch, UiError};

use crate::bestiary_screen::{listen, set_panel_colors};
use crate::character_creation::{element, CreationTexts};
use crate::draw::{self, color_mul, Assets, DrawInput, Tex};
use crate::group_option_widget::{self, new_group_option};
use crate::input::{self, MouseEvent, MouseKind};
use crate::list;
use crate::style::{CalculatedStyle, StyleDimension as SD};
use crate::text;
use crate::tree::{ElementTree, NodeId};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};
use crate::world_creation::WorldCreationScreen;
use crate::world_creation_advanced::NO_OPTION;

type Rgba = [u8; 4];

const WHITE: Rgba = [255, 255, 255, 255];
const LIGHT_GRAY: Rgba = [211, 211, 211, 255];

/// One `WorldGen.SecretSeed` of `SecretSeedsTracker.SeedsForInterface`.
#[derive(Clone, Debug, PartialEq)]
pub struct SecretSeedIn {
    /// The caller's key of the seed.
    pub id: i32,
    /// `TextThatWasUsedToUnlock`.
    pub text_used_to_unlock: String,
    /// `Language.GetText(item.Localization)`, resolved.
    pub description: String,
    /// `item.Enabled`.
    pub enabled: bool,
}

/// Everything the screen is built from.
pub struct SecretSeedsInput {
    pub screen: [f32; 2],
    pub ui_scale: f32,
    pub texts: CreationTexts,
    pub seeds: Vec<SecretSeedIn>,
    pub assets: Assets,
}

/// The out events of the screen (the host performs them).
#[derive(Clone, Debug, PartialEq)]
pub enum SecretSeedsOut {
    /// `WorldGen.SecretSeed.Enable(seed)` (with its sound).
    EnableSecretSeed { id: i32, text: String },
    /// `WorldGen.SecretSeed.Disable(seed)`.
    DisableSecretSeed { id: i32, text: String },
    /// `SpawnParticles`: `Spawn_RainbowRodHit` at `rainbow_position` (movement `(0, 16)` plus a random circle of (10, 2)) and
    /// `Spawn_BestReforge` at each of `reforge_positions` (nine points along the button's middle line).
    SecretSeedParticles { rainbow_position: [f32; 2], reforge_positions: Vec<[f32; 2]> },
    /// `SeedDust.Clear()` and `SeedParticleSystem.Clear()`.
    ClearSeedEffects,
    /// `GoBack`: sound 11 is in the tree's sounds.
    GoBack,
}

/// `DrawGlowRing`: the `OnDraw` of the empty element inside each button; it draws the random seed icon at the button's top right
/// while the seed is enabled. The element has no size; the button is its parent.
#[derive(Clone, Debug)]
pub struct GlowRing {
    pub texture: Tex,
}

impl GlowRing {
    pub(crate) fn draw_self(&self, id: NodeId, tree: &ElementTree, batch: &mut UiBatch) -> Result<(), UiError> {
        let Some(parent) = tree.get(id).parent else { return Ok(()) };
        // `groupOptionButton.OptionValue.Enabled`: a seed's button is the current option exactly while it is enabled.
        if !group_option_widget::get(tree, parent).map(|w| w.button.is_selected()).unwrap_or(false) {
            return Ok(());
        }
        let r = tree.dimensions(parent).to_rectangle();
        // `ToRectangle().TopRight() + (-22, 22)`; the frame is the whole texture, the origin its centre, scale 1, no rotation.
        let pos = [(r.x + r.width) as f32 - 22.0, r.y as f32 + 22.0];
        let (w, h) = (self.texture.size[0] as i32, self.texture.size[1] as i32);
        batch.draw_at(self.texture.id, self.texture.size, Some([0, 0, w, h]), pos, WHITE, 0.0, [w as f32 / 2.0, h as f32 / 2.0], [1.0, 1.0], 0, 0.0)
    }
}

/// The elements of the screen.
#[derive(Clone, Debug)]
pub struct SecretSeedsNodes {
    pub outer: NodeId,
    pub panel: NodeId,
    /// `_containerPanel`, `_worldList` and `_scrollbar`.
    pub container: NodeId,
    pub list: NodeId,
    pub scrollbar: NodeId,
    /// One button per seed, in `SeedsForInterface` order (the list holds them sorted).
    pub buttons: Vec<NodeId>,
    pub description_panel: NodeId,
    /// `_descriptionText`.
    pub description_text: NodeId,
    /// `_backButton`.
    pub back: NodeId,
}

/// `UIWorldCreationAdvancedSecretSeedsList`: the screen, its interface and its client state.
pub struct SecretSeedsListScreen {
    pub ui: UserInterface,
    root: NodeId,
    pub nodes: SecretSeedsNodes,
    /// The seeds, in input order (the button of index `i` is `nodes.buttons[i]`); `enabled` mirrors the seed's state.
    pub seeds: Vec<SecretSeedIn>,
    /// `_isScrollbarAttached`.
    pub scrollbar_attached: bool,
    texts: CreationTexts,
    /// `Main.mouseLeft` of the last update (read by `MouseOverSeed`).
    mouse_left: bool,
}

/// `string.CompareTo` of the unlock texts: the characters compared ignoring case, lower case first on a tie.
pub fn culture_compare(a: &str, b: &str) -> i32 {
    let fold = |s: &str| s.chars().flat_map(|c| c.to_lowercase()).collect::<Vec<char>>();
    match fold(a).cmp(&fold(b)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Equal => {
            // Lower case sorts before upper case in the culture compare.
            for (x, y) in a.chars().zip(b.chars()) {
                if x != y {
                    return if x.is_lowercase() { -1 } else { 1 };
                }
            }
            0
        }
    }
}

impl WorldCreationScreen {
    /// `AddSeedFromSeedmenu` (C# 1369-1372).
    pub fn add_seed_from_seed_menu(&mut self, seed: &str) {
        self.state.secret_seed_texts_entered.push(seed.to_string());
    }

    /// `RemoveSeedFromSeedMenu` (1374-1377): `List.Remove` drops the first equal entry.
    pub fn remove_seed_from_seed_menu(&mut self, seed: &str) {
        if let Some(i) = self.state.secret_seed_texts_entered.iter().position(|s| s == seed) {
            self.state.secret_seed_texts_entered.remove(i);
        }
    }
}

impl SecretSeedsListScreen {
    /// The constructor and `BuildPage` (C# 41-132).
    pub fn new(input: SecretSeedsInput) -> Self {
        let SecretSeedsInput { screen, ui_scale, texts, seeds, assets } = input;
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIWorldCreationAdvancedSecretSeedsList");
        let outer = element(&mut tree, SD::new(500.0, 0.0), SD::new(-200.0, 1.0));
        {
            let e = tree.get_mut(outer);
            e.top = SD::new(202.0, 0.0);
            e.h_align = 0.5;
            e.v_align = 0.0;
            e.max_height = SD::new(400.0, 0.0);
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
        let (num, num2) = (56.0f32, 4.0f32);
        let container = element(&mut tree, SD::new(-20.0, 1.0), SD::new(-num2 - num, 1.0));
        {
            let e = tree.get_mut(container);
            e.top = SD::new(num2, 0.0);
            e.left = SD::new(2.0, 0.0);
            e.h_align = 0.5;
        }
        tree.set_padding(container, 0.0);
        tree.get_mut(container).padding[1] = 8.0;
        tree.get_mut(container).padding[3] = 12.0;
        tree.append(panel, container);
        let l = list::new_list(&mut tree, "UIList");
        {
            let e = tree.get_mut(l);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(0.0, 1.0);
        }
        // `ListPadding = 5f` and the `ManualSortMethod`.
        list::configure(&mut tree, l, 5.0, true);
        tree.append(container, l);
        let scrollbar = widgets::new_scrollbar(&mut tree, &assets, false);
        if let Widget::Scrollbar(s) = &mut tree.get_mut(scrollbar).widget {
            s.set_view(100.0, 1000.0);
        }
        {
            let e = tree.get_mut(scrollbar);
            e.height = SD::new(0.0, 1.0);
            e.h_align = 1.0;
        }
        list::set_scrollbar(&mut tree, l, scrollbar);
        let glow_tex = assets.get("Images/UI/WorldCreation/IconRandomSeed");
        let mut buttons = Vec::new();
        for (i, seed) in seeds.iter().enumerate() {
            let b = new_group_option(&mut tree, &assets, i as i32, None, Some(&seed.description), WHITE, None, 1.0, 0.5, 10.0);
            {
                let e = tree.get_mut(b);
                e.width = SD::new(0.0, 1.0);
                e.height = SD::new(40.0, 0.0);
                e.h_align = 0.0;
            }
            // The empty element whose `OnDraw` is the glow ring, then `SetTextWithoutLocalization(text, 1, White, 0, 10)`.
            let glow = widgets::new_widget(&mut tree, "UIElement", Widget::SecretSeedGlow(GlowRing { texture: glow_tex }));
            tree.append(b, glow);
            let t = text::new_ui_text(&mut tree, &assets, &seed.text_used_to_unlock, 1.0, false);
            {
                let e = tree.get_mut(t);
                e.h_align = 0.5;
                e.v_align = 0.5;
                e.width = SD::new(-10.0, 1.0);
                e.top = SD::new(0.0, 0.0);
                e.ignores_mouse = true;
                e.left.pixels = 10.0;
            }
            if let Widget::Text(u) = &mut tree.get_mut(t).widget {
                u.text_origin_x = 0.0;
                u.color = WHITE;
            }
            tree.append(b, t);
            listen(&mut tree, b, MouseKind::LeftDown);
            listen(&mut tree, b, MouseKind::MouseOver);
            listen(&mut tree, b, MouseKind::MouseOut);
            group_option_widget::set_current(&mut tree, b, if seed.enabled { i as i32 } else { NO_OPTION });
            add_sorted(&mut tree, l, b, &seeds, &buttons);
            buttons.push(b);
        }
        let bottom = element(&mut tree, SD::new(-20.0, 1.0), SD::new(num + num2, 0.0));
        {
            let e = tree.get_mut(bottom);
            e.h_align = 0.5;
            e.v_align = 1.0;
        }
        tree.set_padding(bottom, 0.0);
        tree.get_mut(bottom).padding[3] = 12.0;
        tree.append(panel, bottom);
        let (description_panel, description_text) = add_description_panel(&mut tree, &assets, &texts, bottom, num);
        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = false;
        let nodes = SecretSeedsNodes { outer, panel, container, list: l, scrollbar, buttons, description_panel, description_text, back };
        SecretSeedsListScreen { ui, root, nodes, seeds, scrollbar_attached: false, texts, mouse_left: false }
    }

    pub fn tree(&self) -> &ElementTree {
        &self.ui.tree
    }

    /// The items in the list's (sorted) order, as indexes of [`SecretSeedsListScreen::seeds`].
    pub fn list_order(&self) -> Vec<usize> {
        let items = self.ui.tree.get(self.nodes.list).list.as_ref().map(|l| l.items.clone()).unwrap_or_default();
        items.iter().filter_map(|n| self.nodes.buttons.iter().position(|b| b == n)).collect()
    }

    /// The state becomes the menu's current state: `BuildPage` cleared the effect systems; `SetState` recalculates.
    pub fn open(&mut self, input: &FrameInput) -> Vec<SecretSeedsOut> {
        self.ui.set_state(Some(self.root), input);
        self.recalculate();
        vec![SecretSeedsOut::ClearSeedEffects]
    }

    /// `Recalculate` (C# 346-365): the scroll bar is attached to the container when the list can scroll (the list is then 25
    /// narrower) and removed when it cannot.
    pub fn recalculate(&mut self) {
        let can_scroll = matches!(&self.ui.tree.get(self.nodes.scrollbar).widget, Widget::Scrollbar(s) if s.can_scroll());
        let n = self.nodes.clone();
        if self.scrollbar_attached && !can_scroll {
            self.ui.tree.remove_child(n.container, n.scrollbar);
            self.scrollbar_attached = false;
            self.ui.tree.get_mut(n.list).width = SD::new(0.0, 1.0);
        } else if !self.scrollbar_attached && can_scroll {
            self.ui.tree.append(n.container, n.scrollbar);
            self.scrollbar_attached = true;
            self.ui.tree.get_mut(n.list).width = SD::new(-25.0, 1.0);
        }
        self.ui.tree.recalculate(self.root);
    }

    /// `HandleBackButtonUsage`: `GoBack`.
    pub fn handle_back_button(&mut self) -> Vec<SecretSeedsOut> {
        let mut out = Vec::new();
        self.go_back(&mut out);
        out
    }

    /// `Update`: the interface's mouse, then the screen's mapping of the events. `creation` is `_creationState2`.
    pub fn update(&mut self, input: &FrameInput, creation: &mut WorldCreationScreen) -> Vec<SecretSeedsOut> {
        self.mouse_left = input.left;
        self.ui.events.clear();
        self.ui.update(input);
        let events = std::mem::take(&mut self.ui.events);
        let mut out = Vec::new();
        for ev in &events {
            self.handle(ev, creation, &mut out);
        }
        out
    }

    fn handle(&mut self, ev: &MouseEvent, creation: &mut WorldCreationScreen, out: &mut Vec<SecretSeedsOut>) {
        let (k, l) = (ev.kind, ev.listening);
        if l == self.nodes.back {
            match k {
                MouseKind::MouseOver => {
                    self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
                    set_panel_colors(&mut self.ui.tree, ev.target, [73, 94, 171, 255], crate::bestiary_info::FANCY_MOUSE_OVER);
                    self.show_option_description(l);
                }
                MouseKind::MouseOut => {
                    set_panel_colors(&mut self.ui.tree, ev.target, color_mul([63, 82, 151, 255], 0.8), [0, 0, 0, 255]);
                    self.clear_option_description();
                }
                MouseKind::LeftDown => self.go_back(out),
                _ => {}
            }
            return;
        }
        let Some(i) = self.nodes.buttons.iter().position(|&b| b == l) else { return };
        match k {
            MouseKind::LeftDown => self.click_secret_seed(i, creation, out),
            MouseKind::MouseOver => {
                // `MouseOverSeed`: only when the target is the button itself; a held left button presses it.
                if ev.target == l {
                    if self.mouse_left {
                        let mut events = Vec::new();
                        input::dispatch(&mut self.ui.tree, l, MouseKind::LeftDown, ev.target, ev.mouse, None, &mut events);
                        for e in &events {
                            self.handle(e, creation, out);
                        }
                    }
                    self.show_option_description(l);
                }
            }
            MouseKind::MouseOut => self.clear_option_description(),
            _ => {}
        }
    }

    /// `ClickSecretSeed` (C# 221-239).
    fn click_secret_seed(&mut self, i: usize, creation: &mut WorldCreationScreen, out: &mut Vec<SecretSeedsOut>) {
        let b = self.nodes.buttons[i];
        let (id, text) = (self.seeds[i].id, self.seeds[i].text_used_to_unlock.clone());
        if self.seeds[i].enabled {
            group_option_widget::set_current(&mut self.ui.tree, b, NO_OPTION);
            self.seeds[i].enabled = false;
            out.push(SecretSeedsOut::DisableSecretSeed { id, text: text.clone() });
            creation.remove_seed_from_seed_menu(&text);
        } else {
            group_option_widget::set_current(&mut self.ui.tree, b, i as i32);
            self.seeds[i].enabled = true;
            out.push(SecretSeedsOut::EnableSecretSeed { id, text: text.clone() });
            creation.add_seed_from_seed_menu(&text);
            let d = self.ui.tree.dimensions(b);
            let pos = [d.x, d.y];
            let n = 8.0f32;
            out.push(SecretSeedsOut::SecretSeedParticles {
                rainbow_position: [pos[0] + d.width - 20.0, pos[1] + d.height / 2.0],
                reforge_positions: (0..=8).map(|j| [pos[0] + d.width * (1.0 / n) * j as f32, pos[1] + d.height / 2.0]).collect(),
            });
        }
    }

    /// `ShowOptionDescription` (C# 416-427): the description of a seed button, if the element is one.
    fn show_option_description(&mut self, listening: NodeId) {
        if let Some(d) = group_option_widget::get(&self.ui.tree, listening).and_then(|w| w.button.description.clone()) {
            text::ui_text_set_text(&mut self.ui.tree, self.nodes.description_text, &d);
        }
    }

    /// `ClearOptionDescription` (C# 411-414).
    fn clear_option_description(&mut self) {
        let t = self.texts.get("UI.WorldDescriptionDefault");
        text::ui_text_set_text(&mut self.ui.tree, self.nodes.description_text, &t);
    }

    /// `GoBack` (C# 391-395).
    fn go_back(&mut self, out: &mut Vec<SecretSeedsOut>) {
        self.ui.tree.sounds.push(11);
        out.push(SecretSeedsOut::GoBack);
    }

    /// `Draw` (C# 434-439): the tree (the glow rings are the buttons' children); `DrawSeedSystems` is the host's.
    pub fn draw(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        draw::draw_tree(&mut self.ui.tree, self.root, *input, batch)
    }
}

/// `UIList.Add` with the screen's `ManualSortMethod` (`CustomSort`): the item is added, the items are sorted by the unlock text,
/// the bar is updated and the inner list is laid out again.
fn add_sorted(tree: &mut ElementTree, l: NodeId, item: NodeId, seeds: &[SecretSeedIn], buttons: &[NodeId]) {
    let inner = tree.get(l).list.as_ref().expect("a list").inner;
    tree.get_mut(l).list.as_mut().expect("a list").items.push(item);
    tree.append(inner, item);
    let all: Vec<NodeId> = buttons.iter().copied().chain(std::iter::once(item)).collect();
    let key = |n: NodeId| all.iter().position(|&b| b == n).map(|i| seeds[i].text_used_to_unlock.as_str()).unwrap_or("");
    let mut items = tree.get(l).list.as_ref().expect("a list").items.clone();
    list::dotnet_sort(&mut items, &|a: NodeId, b: NodeId| culture_compare(key(a), key(b)));
    tree.get_mut(l).list.as_mut().expect("a list").items = items;
    list::update_scrollbar(tree, l);
    tree.recalculate(inner);
}

/// The Apply button (C# 366-387), as the advanced screen's.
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

/// `AddDescriptionPanel(container, accumulatedHeight, "desc")` (C# 133-163): the sliced panel at the bottom, `height` high, and
/// the wrapped text (scale 0.7, padding 20, 20, 4, 2 down).
fn add_description_panel(tree: &mut ElementTree, assets: &Assets, texts: &CreationTexts, container: NodeId, height: f32) -> (NodeId, NodeId) {
    let num = 0.0f32;
    let sliced = widgets::new_sliced_image(tree, assets, "Images/UI/CharCreation/CategoryPanelHighlight");
    {
        let e = tree.get_mut(sliced);
        e.h_align = 0.5;
        e.v_align = 1.0;
        e.width = SD::new((0.0 - num) * 2.0, 1.0);
        e.left = SD::new(0.0 - num, 0.0);
        e.height = SD::new(height, 0.0);
        e.top = SD::new(2.0, 0.0);
    }
    if let Widget::Sliced(s) = &mut tree.get_mut(sliced).widget {
        s.set_slice_depths(10, 10, 10, 10);
        s.color = color_mul(LIGHT_GRAY, 0.7);
    }
    tree.append(container, sliced);
    let t = text::new_ui_text(tree, assets, &texts.get("UI.WorldDescriptionDefault"), 0.7, false);
    {
        let e = tree.get_mut(t);
        e.h_align = 0.0;
        e.v_align = 0.0;
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(0.0, 1.0);
        e.top = SD::new(2.0, 0.0);
    }
    text::ui_text_set_wrapped(tree, t, true);
    {
        let e = tree.get_mut(t);
        e.padding[0] = 20.0;
        e.padding[2] = 20.0;
        e.padding[1] = 4.0;
    }
    tree.append(sliced, t);
    (sliced, t)
}

#[allow(dead_code)]
fn _rect(d: CalculatedStyle) -> [f32; 4] {
    [d.x, d.y, d.width, d.height]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_creation::tests::frame;
    use crate::world_creation_advanced::tests::{advanced_assets, creation};

    fn assets() -> Assets {
        advanced_assets()
    }

    fn seeds(texts: &[&str]) -> Vec<SecretSeedIn> {
        texts.iter().enumerate().map(|(i, t)| SecretSeedIn { id: 100 + i as i32, text_used_to_unlock: t.to_string(), description: format!("About {t}"), enabled: i % 2 == 1 }).collect()
    }

    fn screen(texts: &[&str]) -> SecretSeedsListScreen {
        SecretSeedsListScreen::new(SecretSeedsInput { screen: [800.0, 600.0], ui_scale: 1.0, texts: CreationTexts::default(), seeds: seeds(texts), assets: assets() })
    }

    fn rect(s: &SecretSeedsListScreen, n: NodeId) -> [f32; 4] {
        let d = s.ui.tree.dimensions(n);
        [d.x, d.y, d.width, d.height]
    }

    fn close(a: [f32; 4], b: [f32; 4]) {
        for i in 0..4 {
            assert!((a[i] - b[i]).abs() < 0.01, "{a:?} vs {b:?}");
        }
    }

    fn ev(kind: MouseKind, l: NodeId) -> MouseEvent {
        MouseEvent { kind, listening: l, target: l, mouse: [0.0, 0.0], scroll: None }
    }

    fn fire(s: &mut SecretSeedsListScreen, c: &mut WorldCreationScreen, e: MouseEvent) -> Vec<SecretSeedsOut> {
        let mut out = Vec::new();
        s.handle(&e, c, &mut out);
        out
    }

    fn desc(s: &SecretSeedsListScreen) -> String {
        match &s.ui.tree.get(s.nodes.description_text).widget {
            Widget::Text(t) => t.text.clone(),
            _ => panic!(),
        }
    }

    #[test]
    fn the_page_is_laid_out_as_vanilla_builds_it() {
        let s = screen(&["b", "a"]);
        let n = &s.nodes;
        close(rect(&s, n.outer), [150.0, 202.0, 500.0, 400.0]);
        close(rect(&s, n.panel), [150.0, 202.0, 500.0, 298.0]);
        // 20 narrower, 2 in, 4 down, 60 shorter; padded 8 above and 12 below.
        close(rect(&s, n.container), [162.0, 206.0, 480.0, 238.0]);
        close(rect(&s, n.list), [162.0, 214.0, 480.0, 218.0]);
        close(rect(&s, n.back), [280.0, 202.0 + 400.0 - 43.0 - 50.0, 240.0, 50.0]);
        // The first button spans the list and is 40 high; the next is 5 (the list padding) below.
        let order = s.list_order();
        close(rect(&s, n.buttons[order[0]]), [162.0, 214.0, 480.0, 40.0]);
        close(rect(&s, n.buttons[order[1]]), [162.0, 259.0, 480.0, 40.0]);
        assert_eq!(s.ui.tree.get(n.outer).children().to_vec(), vec![n.panel, n.back]);
        assert_eq!(s.ui.tree.get(n.panel).children().len(), 2);
    }

    #[test]
    fn the_custom_sort_orders_by_the_unlock_text() {
        let s = screen(&["pear", "Apple", "apple", "fig", "Banana"]);
        let texts: Vec<&str> = s.list_order().iter().map(|&i| s.seeds[i].text_used_to_unlock.as_str()).collect();
        assert_eq!(texts, vec!["apple", "Apple", "Banana", "fig", "pear"]);
        assert_eq!(culture_compare("a", "B"), -1);
        assert_eq!(culture_compare("x", "x"), 0);
    }

    #[test]
    fn each_button_carries_the_text_the_state_and_the_glow() {
        let s = screen(&["a", "b"]);
        for (i, &b) in s.nodes.buttons.iter().enumerate() {
            let w = group_option_widget::get(&s.ui.tree, b).unwrap();
            assert_eq!(w.button.is_selected(), s.seeds[i].enabled);
            assert_eq!(w.button.description.as_deref(), Some(format!("About {}", s.seeds[i].text_used_to_unlock).as_str()));
            let kids = s.ui.tree.get(b).children().to_vec();
            assert!(matches!(&s.ui.tree.get(kids[0]).widget, Widget::SecretSeedGlow(_)));
            let t = s.ui.tree.get(kids[1]);
            assert!(t.ignores_mouse && t.left.pixels == 10.0 && t.width.pixels == -10.0);
            assert!(matches!(&t.widget, Widget::Text(u) if u.text == s.seeds[i].text_used_to_unlock && u.text_origin_x == 0.0 && u.color == WHITE));
        }
    }

    #[test]
    fn clicking_enables_and_disables_through_out_events_and_the_creation_lists() {
        let mut s = screen(&["a", "b"]);
        let mut c = creation();
        c.state.secret_seed_texts_entered.push("b".into());
        let (a, b) = (s.nodes.buttons[0], s.nodes.buttons[1]);
        // "a" is disabled: enable it (the button is selected, the creation list gains it, particles are asked for).
        let out = fire(&mut s, &mut c, ev(MouseKind::LeftDown, a));
        assert_eq!(out[0], SecretSeedsOut::EnableSecretSeed { id: 100, text: "a".into() });
        let d = s.ui.tree.dimensions(a);
        match &out[1] {
            SecretSeedsOut::SecretSeedParticles { rainbow_position, reforge_positions } => {
                assert_eq!(*rainbow_position, [d.x + d.width - 20.0, d.y + 20.0]);
                assert_eq!(reforge_positions.len(), 9);
                assert_eq!(reforge_positions[8], [d.x + d.width, d.y + 20.0]);
                assert_eq!(reforge_positions[4], [d.x + d.width / 2.0, d.y + 20.0]);
            }
            o => panic!("{o:?}"),
        }
        assert!(group_option_widget::get(&s.ui.tree, a).unwrap().button.is_selected());
        assert_eq!(c.state.secret_seed_texts_entered, vec!["b".to_string(), "a".to_string()]);
        // "b" is enabled: disable it.
        let out = fire(&mut s, &mut c, ev(MouseKind::LeftDown, b));
        assert_eq!(out, vec![SecretSeedsOut::DisableSecretSeed { id: 101, text: "b".into() }]);
        assert!(!group_option_widget::get(&s.ui.tree, b).unwrap().button.is_selected());
        assert_eq!(c.state.secret_seed_texts_entered, vec!["a".to_string()]);
    }

    #[test]
    fn hover_shows_the_description_and_a_held_button_presses_the_seed() {
        let mut s = screen(&["a", "b"]);
        let mut c = creation();
        let a = s.nodes.buttons[0];
        s.mouse_left = false;
        assert!(fire(&mut s, &mut c, ev(MouseKind::MouseOver, a)).is_empty());
        assert_eq!(desc(&s), "About a");
        fire(&mut s, &mut c, ev(MouseKind::MouseOut, a));
        assert_eq!(desc(&s), "UI.WorldDescriptionDefault");
        // With the left button held, moving over a button presses it (`LeftMouseDown`: sound 12, then the click).
        s.mouse_left = true;
        let out = fire(&mut s, &mut c, ev(MouseKind::MouseOver, a));
        assert!(matches!(out[0], SecretSeedsOut::EnableSecretSeed { id: 100, .. }));
        assert_eq!(s.ui.tree.sounds, vec![12]);
        assert_eq!(desc(&s), "About a");
        // An event whose target is a child (not the button) does nothing.
        let other = s.nodes.buttons[1];
        let child = s.ui.tree.get(other).children()[0];
        let e = MouseEvent { kind: MouseKind::MouseOver, listening: other, target: child, mouse: [0.0; 2], scroll: None };
        assert!(fire(&mut s, &mut c, e).is_empty());
        assert_eq!(desc(&s), "About a");
    }

    #[test]
    fn apply_goes_back_with_the_faded_hover_and_the_default_description() {
        let mut s = screen(&["a"]);
        let mut c = creation();
        let b = s.nodes.back;
        fire(&mut s, &mut c, ev(MouseKind::MouseOver, b));
        assert!(s.ui.tree.sounds.contains(&12));
        assert!(matches!(&s.ui.tree.get(b).widget, Widget::TextPanel(t) if t.panel.background_color == [73, 94, 171, 255]));
        fire(&mut s, &mut c, ev(MouseKind::MouseOut, b));
        assert!(matches!(&s.ui.tree.get(b).widget, Widget::TextPanel(t) if t.panel.background_color == [50, 65, 120, 204]));
        assert_eq!(desc(&s), "UI.WorldDescriptionDefault");
        assert_eq!(fire(&mut s, &mut c, ev(MouseKind::LeftDown, b)), vec![SecretSeedsOut::GoBack]);
        assert!(s.ui.tree.sounds.contains(&11));
        assert_eq!(s.handle_back_button(), vec![SecretSeedsOut::GoBack]);
    }

    #[test]
    fn open_clears_the_effects_and_the_scroll_bar_attaches_when_the_list_scrolls() {
        let names: Vec<String> = (0..12).map(|i| format!("seed{i:02}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let mut s = screen(&refs);
        assert_eq!(s.open(&frame()), vec![SecretSeedsOut::ClearSeedEffects]);
        // 12 buttons of 40 with 5 between do not fit in 218: the bar is attached and the list is 25 narrower.
        assert!(s.scrollbar_attached);
        assert_eq!(s.ui.tree.get(s.nodes.scrollbar).parent, Some(s.nodes.container));
        assert_eq!(s.ui.tree.get(s.nodes.list).width.pixels, -25.0);
        let mut few = screen(&["a", "b"]);
        few.open(&frame());
        assert!(!few.scrollbar_attached);
    }

    #[test]
    fn the_glow_ring_draws_at_the_top_right_only_while_enabled() {
        let mut s = screen(&["a", "b"]);
        s.open(&frame());
        let count = |s: &mut SecretSeedsListScreen| {
            let mut batch = crate::character_list_item::test_support::open_batch();
            s.draw(&DrawInput::default(), &mut batch).expect("draw");
            let tex = assets().get("Images/UI/WorldCreation/IconRandomSeed");
            let enabled_b = s.nodes.buttons.iter().copied().filter(|&b| group_option_widget::get(&s.ui.tree, b).unwrap().button.is_selected()).collect::<Vec<_>>();
            let glows = batch
                .calls()
                .iter()
                .filter(|c| matches!(c, trs_render::ui::UiCall::Texture { texture, .. } if *texture == tex.id))
                .count();
            (glows, enabled_b)
        };
        let (glows, enabled) = count(&mut s);
        assert_eq!(glows, enabled.len());
        assert_eq!(glows, 1);
        let mut c = creation();
        let b = s.nodes.buttons[1];
        fire(&mut s, &mut c, ev(MouseKind::LeftDown, b));
        assert_eq!(count(&mut s).0, 0);
    }
}
