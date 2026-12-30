//! The character select screen `UICharacterSelect` (GameContent/UI/States/UICharacterSelect.cs, plan 70, 8g2a: lines 35-218,
//! the setup, the recalculate with the scroll bar attach, the clicks, the list update, the draw and the favourites cache).
//!
//! Pattern A: the screen is an element tree (`tree.rs`), owned by its [`UserInterface`], so the mouse goes through vanilla's
//! dispatch. The list items are [`crate::character_list_item`] (8g2b).
//!
//! Caller inputs (decision 128: the host reads the `.plr` files and sends the list; none is read from the game):
//! [`PlayerIn`] per saved file, the texts ([`CharSelectTexts`] and [`ItemTexts`]), the difficulty colours, and the Russian flag
//! (the difficulty panel's width). The host answers [`CharSelectOut::LoadPlayers`] with [`CharSelectScreen::set_players`].
//!
//! Out events ([`CharSelectOut`]; never performed here): `LoadPlayers` (vanilla's `Main.LoadPlayers()` on open), `Back`
//! (`Main.menuMode = 0`), `NewCharacter` (vanilla opens the creation screen 8g2c with a new player: menu mode 888), `Play`
//! (`Main.SelectPlayer`), `ToggleFavorite` (`PlayerFileData.ToggleFavorite`, the host writes the file), `Rename` (the text box is
//! the OS keyboard, decision 127; the host writes the new name), `Delete` (vanilla sets `selectedPlayer` and `menuMode = 5`).
//! Sounds are pushed to `ElementTree::sounds` (the host plays them).
//!
//! Client-kept UI state: [`CharSelectState`] (the favourites cache, vanilla's `favoritesCache`), and the per-item flags in
//! [`crate::character_list_item::CharListItem`] (the favourite shown, the hover labels are UIText).
//!
//! Gaps: the gamepad (`SetupGamepadPoints`, `UILinkPointNavigator`, the snap points) is NOT ported (decision 127: step 9);
//! the Steam cloud button is not built (see `character_list_item`); the names and file names sort with
//! `culture_compare.rs` (vanilla's culture-sensitive `string.CompareTo`); `UICharacterSelect.Draw`'s nested `MenuUI.Draw`
//! (a second draw of the same frame when the cache changes) is not repeated; the preview's animation frame and its
//! `PrepareAction` are the caller's. Not built: the search, and no sort other than vanilla's (`orderby`) exists in this screen.

use trs_render::ui::{UiBatch, UiError};

use crate::bestiary_screen::{listen, set_panel_colors};
use crate::character_list_item::{self as item, build_item, CharListItem, DifficultyColors, ItemTexts, PlayerIn};
use crate::character_preview::BodyDraw;
use crate::draw::{self, color_mul, Assets, DrawInput};
use crate::input::{MouseEvent, MouseKind};
use crate::list;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};
use crate::bestiary_info::FANCY_MOUSE_OVER;

/// `UI.SelectPlayer`, `UI.Back`, `UI.New` (the caller's localized values).
#[derive(Clone, Debug, PartialEq)]
pub struct CharSelectTexts {
    pub select_player: String,
    pub back: String,
    pub new: String,
}

/// Everything the screen is built from.
pub struct CharSelectInput {
    /// `PlayerInput.OriginalScreenSize` and `Main.UIScale`.
    pub screen: [f32; 2],
    pub ui_scale: f32,
    pub texts: CharSelectTexts,
    pub item_texts: ItemTexts,
    pub colors: DifficultyColors,
    /// The Russian culture is active (the difficulty panel is 180 wide).
    pub wide_difficulty: bool,
    /// The saved files, as the host last read them (`Main.PlayerList`).
    pub players: Vec<PlayerIn>,
    /// The texture table of the screen (the panels, the buttons, the preview back and the stat icons).
    pub assets: Assets,
}

/// The out events of the screen (the host performs them).
#[derive(Clone, Debug, PartialEq)]
pub enum CharSelectOut {
    /// The button of `add_button` (the port's own).
    Extra,
    LoadPlayers,
    Back,
    NewCharacter,
    Play { id: String },
    ToggleFavorite { id: String, favorite: bool },
    Rename { id: String },
    Delete { id: String },
}

/// The client-kept state of the screen: vanilla's `favoritesCache` (the name and the favourite flag of each file, in the
/// cache's sort order). A change of it rebuilds the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharSelectState {
    pub favorites_cache: Vec<(String, bool)>,
}

/// `UICharacterSelect`: the screen, its interface and its client state.
pub struct CharSelectScreen {
    pub ui: UserInterface,
    root: NodeId,
    container: NodeId,
    list: NodeId,
    scrollbar: NodeId,
    back: NodeId,
    new: NodeId,
    extra: Option<NodeId>,
    /// `_isScrollbarAttached`.
    scroll_attached: bool,
    /// The saved files (the host's list, with the favourite toggles the screen applied since).
    pub players: Vec<PlayerIn>,
    pub state: CharSelectState,
    item_texts: ItemTexts,
    colors: DifficultyColors,
    wide_difficulty: bool,
    assets: Assets,
}

/// `string.CompareTo` under the active culture (`culture_compare.rs`): -1, 0 or 1.
fn ordinal(a: &str, b: &str) -> i32 {
    crate::culture_compare::compare_active(a, b)
}

/// `UpdateFavoritesCache`'s sort (`List.Sort`): favourites first, then the name, then the file name. Returns the indexes of
/// `players` in that order (vanilla's `.NET` introsort, see `list::dotnet_sort`).
pub fn cache_order(players: &[PlayerIn]) -> Vec<usize> {
    let mut keys: Vec<usize> = (0..players.len()).collect();
    list::dotnet_sort(&mut keys, &|x: usize, y: usize| {
        let (a, b) = (&players[x], &players[y]);
        if a.is_favorite && !b.is_favorite {
            -1
        } else if !a.is_favorite && b.is_favorite {
            1
        } else {
            let c = ordinal(&a.name, &b.name);
            if c != 0 {
                c
            } else {
                ordinal(&a.file_name, &b.file_name)
            }
        }
    });
    keys
}

/// `UpdatePlayersList`'s `orderby`: favourites first, then the most recent played first, then the name and the file name.
/// `OrderBy` is stable, so the sort is a stable sort on the same keys. Returns the indexes of `players` in the list order.
pub fn list_order(players: &[PlayerIn]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..players.len()).collect();
    idx.sort_by(|&x, &y| {
        let (a, b) = (&players[x], &players[y]);
        b.is_favorite
            .cmp(&a.is_favorite)
            .then(b.last_played.cmp(&a.last_played))
            .then(ordinal(&a.name, &b.name).cmp(&0))
            .then(ordinal(&a.file_name, &b.file_name).cmp(&0))
    });
    idx
}

fn set_background(tree: &mut ElementTree, id: NodeId, background: [u8; 4]) {
    match &mut tree.get_mut(id).widget {
        Widget::Panel(p) => p.background_color = background,
        Widget::TextPanel(t) => t.panel.background_color = background,
        _ => panic!("set_background on a non-panel"),
    }
}

/// The colour of a faded button (`FadedMouseOut`): `new Color(63, 82, 151) * 0.7f`, the border black.
fn faded_out_background() -> [u8; 4] {
    color_mul([63, 82, 151, 255], 0.7)
}

fn item_data(tree: &ElementTree, id: NodeId) -> Option<&CharListItem> {
    match &tree.get(id).widget {
        Widget::CharListItem(i) => Some(i),
        _ => None,
    }
}

fn item_data_mut(tree: &mut ElementTree, id: NodeId) -> &mut CharListItem {
    match &mut tree.get_mut(id).widget {
        Widget::CharListItem(i) => i,
        _ => panic!("not a character list item"),
    }
}

impl CharSelectScreen {
    /// The constructor (`OnInitialize`, C# 35-86): the container, the list with its scroll bar (detached until the list can
    /// scroll), the title, the back and the new buttons. The list is empty until [`CharSelectScreen::open`].
    pub fn new(input: CharSelectInput) -> Self {
        let CharSelectInput { screen, ui_scale, texts, item_texts, colors, wide_difficulty, players, assets } = input;
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UICharacterSelect");
        // `uIElement`: 80 percent wide (at most 650), 220 from the top, 220 short, centred.
        let outer = tree.new_element("UIElement", KIND_ELEMENT);
        {
            let e = tree.get_mut(outer);
            e.width = SD::new(0.0, 0.8);
            e.max_width = SD::new(650.0, 0.0);
            e.top = SD::new(220.0, 0.0);
            e.height = SD::new(-220.0, 1.0);
            e.h_align = 0.5;
        }
        tree.append(root, outer);
        // The container: full width, 110 short, the page colour `new Color(33, 43, 79) * 0.8f`.
        let container = widgets::new_panel(&mut tree, &assets, None);
        {
            let e = tree.get_mut(container);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(-110.0, 1.0);
        }
        set_panel_colors(&mut tree, container, color_mul([33, 43, 79, 255], 0.8), [0, 0, 0, 255]);
        tree.append(outer, container);
        // `_playerList`: full size, `ListPadding` 5.
        let list = list::new_list(&mut tree, "UIList");
        {
            let e = tree.get_mut(list);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(0.0, 1.0);
        }
        list::configure(&mut tree, list, 5.0, false);
        tree.append(container, list);
        // `_scrollbar`: `SetView(100, 1000)`, full height, at the right; not attached until it can scroll (Recalculate).
        let scrollbar = widgets::new_scrollbar(&mut tree, &assets, false);
        {
            let e = tree.get_mut(scrollbar);
            e.height = SD::new(0.0, 1.0);
            e.h_align = 1.0;
        }
        if let Widget::Scrollbar(s) = &mut tree.get_mut(scrollbar).widget {
            s.set_view(100.0, 1000.0);
        }
        list::set_scrollbar(&mut tree, list, scrollbar);
        tree.remove(scrollbar);
        // The title: "UI.SelectPlayer", large, 0.8, 40 above the bottom edge of the top, padding 15.
        let title = text::new_text_panel(&mut tree, &assets, &texts.select_player, 0.8, true);
        {
            let e = tree.get_mut(title);
            e.h_align = 0.5;
            e.top = SD::new(-40.0, 0.0);
        }
        tree.set_padding(title, 15.0);
        set_background(&mut tree, title, [73, 94, 171, 255]);
        tree.append(outer, title);
        // The back button: half wide less 10, 50 high, at the bottom (-45).
        let back = text::new_text_panel(&mut tree, &assets, &texts.back, 0.7, true);
        {
            let e = tree.get_mut(back);
            e.width = SD::new(-10.0, 0.5);
            e.height = SD::new(50.0, 0.0);
            e.v_align = 1.0;
            e.top = SD::new(-45.0, 0.0);
        }
        listen(&mut tree, back, MouseKind::MouseOver);
        listen(&mut tree, back, MouseKind::MouseOut);
        listen(&mut tree, back, MouseKind::LeftClick);
        tree.append(outer, back);
        // The new button: the back button's style, at the right.
        let new = text::new_text_panel(&mut tree, &assets, &texts.new, 0.7, true);
        tree.copy_style(new, back);
        tree.get_mut(new).h_align = 1.0;
        listen(&mut tree, new, MouseKind::MouseOver);
        listen(&mut tree, new, MouseKind::MouseOut);
        listen(&mut tree, new, MouseKind::LeftClick);
        tree.append(outer, new);
        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = false;
        CharSelectScreen {
            ui,
            root,
            container,
            list,
            scrollbar,
            back,
            new,
            extra: None,
            scroll_attached: false,
            players,
            state: CharSelectState::default(),
            item_texts,
            colors,
            wide_difficulty,
            assets,
        }
    }

    /// The screen's tree (the layout and the draws read it).
    pub fn tree(&self) -> &ElementTree {
        &self.ui.tree
    }

    /// The port's own button, under Back and New (plan 82, 14e-1).
    pub fn add_button(&mut self, label: &str) {
        let tree = &mut self.ui.tree;
        let outer = tree.get(self.container).parent.expect("the page holds the list");
        self.extra = Some(crate::cards::button_below(tree, &self.assets, outer, label));
        tree.recalculate(self.root);
    }

    /// The number of list items.
    pub fn item_count(&self) -> usize {
        list::count(&self.ui.tree, self.list)
    }

    /// `OnActivate` (C# 135-144): the state is set, the host is asked to load the files (`LoadPlayers`), and the list is built
    /// from the players the screen has now (the host answers with [`CharSelectScreen::set_players`]).
    pub fn open(&mut self, input: &FrameInput) -> Vec<CharSelectOut> {
        self.ui.set_state(Some(self.root), input);
        self.update_players_list();
        vec![CharSelectOut::LoadPlayers]
    }

    /// The host's list (`Main.PlayerList`). The list is rebuilt on the next draw when the favourites cache changes (vanilla's
    /// `Draw` check).
    pub fn set_players(&mut self, players: Vec<PlayerIn>) {
        self.players = players;
    }

    /// `Recalculate` (C# 88-106): the scroll bar is attached when the list can scroll (the list is then 25 narrower), and the
    /// layout runs.
    pub fn recalculate(&mut self) {
        self.attach_scrollbar();
        self.ui.tree.recalculate(self.root);
    }

    fn attach_scrollbar(&mut self) {
        let can_scroll = matches!(&self.ui.tree.get(self.scrollbar).widget, Widget::Scrollbar(s) if s.can_scroll());
        if self.scroll_attached && !can_scroll {
            self.ui.tree.remove_child(self.container, self.scrollbar);
            self.scroll_attached = false;
            self.ui.tree.get_mut(self.list).width = SD::new(0.0, 1.0);
        } else if !self.scroll_attached && can_scroll {
            self.ui.tree.append(self.container, self.scrollbar);
            self.scroll_attached = true;
            self.ui.tree.get_mut(self.list).width = SD::new(-25.0, 1.0);
        }
    }

    /// `UpdatePlayersList` (C# 146-157): the list is cleared and one item per file is added in the `orderby` order, each with
    /// its order key (the items' `CompareTo`), then the order is applied.
    fn update_players_list(&mut self) {
        let order = list_order(&self.players);
        let tree = &mut self.ui.tree;
        list::clear(tree, self.list);
        let mut keys: Vec<(NodeId, i32)> = Vec::new();
        for (num, &i) in order.iter().enumerate() {
            let node = build_item(tree, &self.assets, &self.players[i], num as i32, &self.item_texts, &self.colors, self.wide_difficulty);
            list::add(tree, self.list, node);
            keys.push((node, num as i32));
        }
        let cmp = |a: NodeId, b: NodeId| {
            let ka = keys.iter().find(|k| k.0 == a).map(|k| k.1).unwrap_or(0);
            let kb = keys.iter().find(|k| k.0 == b).map(|k| k.1).unwrap_or(0);
            ka.cmp(&kb) as i32
        };
        list::update_order_with(tree, self.list, &cmp);
        tree.recalculate(self.list);
        self.attach_scrollbar();
    }

    /// `UpdateFavoritesCache` (C# 175-217): the cache is the favourites-first order of the name and the favourite flag; when it
    /// differs from the last one, the cache is replaced and the list is rebuilt. Returns whether it changed.
    fn refresh_favorites(&mut self) -> bool {
        let seq: Vec<(String, bool)> = cache_order(&self.players).iter().map(|&i| (self.players[i].name.clone(), self.players[i].is_favorite)).collect();
        let changed = seq != self.state.favorites_cache;
        if changed {
            self.state.favorites_cache = seq;
            self.update_players_list();
        }
        changed
    }

    /// `Draw` (C# 159-173): the favourites check, then the tree's draw. Returns the body draws the caller makes for the previews
    /// (one per list item and the creation preview, in the tree's order).
    pub fn draw(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<Vec<BodyDraw>, UiError> {
        self.refresh_favorites();
        draw::draw_tree(&mut self.ui.tree, self.root, *input, batch)?;
        Ok(self.body_draws())
    }

    /// Hands every character's box its body: `figure_of` gives the quads and whether he has a pet.
    pub fn set_figures(&mut self, figure_of: &mut dyn FnMut(&BodyDraw) -> Option<(Vec<trs_render::Sprite>, bool)>) {
        // The draw would build the list anew, without them.
        self.refresh_favorites();
        let mut nodes = Vec::new();
        self.ui.tree.walk(self.root, &mut nodes);
        for id in nodes {
            if let Widget::CharacterPreview(p) = &mut self.ui.tree.get_mut(id).widget {
                let ask = BodyDraw { id: p.id.clone(), position: [0.0; 2], scale: p.character_scale, animated: p.animated };
                if let Some((figure, has_pet)) = figure_of(&ask) {
                    (p.figure, p.body.has_pet) = (figure, has_pet);
                    // The user's choice (2026-12-30), as for the styles of the creation: smooth, where `UICharacter` has hard pixels.
                    p.figure.iter_mut().for_each(|s| s.sampler = trs_render::SpriteSampler::Linear);
                }
            }
        }
    }

    /// The body draws of the previews in the tree (`UICharacter.DrawSelf`'s player draw, as a request).
    pub fn body_draws(&self) -> Vec<BodyDraw> {
        let mut nodes = Vec::new();
        self.ui.tree.walk(self.root, &mut nodes);
        let mut out = Vec::new();
        for id in nodes {
            if let Widget::CharacterPreview(p) = &self.ui.tree.get(id).widget {
                let dims = self.ui.tree.dimensions(id);
                out.push(BodyDraw { id: p.id.clone(), position: p.body_position(dims), scale: p.character_scale, animated: p.animated });
            }
        }
        out
    }

    /// `Update`: the interface's mouse (the hover, the clicks, the list's wheel), then the screen's mapping of the events.
    pub fn update(&mut self, input: &FrameInput) -> Vec<CharSelectOut> {
        self.ui.events.clear();
        self.ui.update(input);
        let events = std::mem::take(&mut self.ui.events);
        let mut out = Vec::new();
        for ev in &events {
            self.handle(ev, &mut out);
        }
        out
    }

    /// The item an element belongs to: the element itself, or its parent when the element is one of the item's buttons.
    fn item_of(&self, id: NodeId) -> Option<NodeId> {
        if item_data(&self.ui.tree, id).is_some() {
            return Some(id);
        }
        let parent = self.ui.tree.get(id).parent?;
        item_data(&self.ui.tree, parent).map(|_| parent)
    }

    fn handle(&mut self, ev: &MouseEvent, out: &mut Vec<CharSelectOut>) {
        let (k, l, t) = (ev.kind, ev.listening, ev.target);
        if Some(l) == self.extra {
            crate::cards::hover(&mut self.ui.tree, l, k);
            if k == MouseKind::LeftClick {
                self.ui.tree.sounds.push(10);
                out.push(CharSelectOut::Extra);
            }
            return;
        }
        // `Click_GoBack` and `NewCharacterClick`, and the faded hover of the two text buttons (`FadedMouseOver` and `Out`).
        if l == self.back || l == self.new {
            match k {
                MouseKind::LeftClick if l == self.back => {
                    self.ui.tree.sounds.push(11);
                    out.push(CharSelectOut::Back);
                }
                MouseKind::LeftClick => {
                    self.ui.tree.sounds.push(10);
                    out.push(CharSelectOut::NewCharacter);
                }
                MouseKind::MouseOver => {
                    self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
                    set_panel_colors(&mut self.ui.tree, l, [73, 94, 171, 255], FANCY_MOUSE_OVER);
                }
                MouseKind::MouseOut => set_panel_colors(&mut self.ui.tree, l, faded_out_background(), [0, 0, 0, 255]),
                _ => {}
            }
            return;
        }
        let Some(item) = self.item_of(l) else { return };
        self.handle_item(item, l, t, k, out);
    }

    /// The item's handlers: the double click (`PlayGame`), the hover colours (`MouseOver` and `MouseOut`, also for events bubbled from a child), and
    /// the buttons (play, favourite, rename, delete) with their labels.
    fn handle_item(&mut self, item: NodeId, l: NodeId, t: NodeId, k: MouseKind, out: &mut Vec<CharSelectOut>) {
        let data = item_data(&self.ui.tree, item).expect("an item").clone();
        let preview = data.preview;
        let play_ok = data.load_ok;
        match k {
            // `PlayGame` (C# 256-262): the double click on the item or on its preview, and the play button's click, play when the
            // file loaded (`listeningElement == evt.Target`).
            MouseKind::LeftDoubleClick if l == t && (l == item || l == preview) => {
                if play_ok {
                    out.push(CharSelectOut::Play { id: data.id.clone() });
                }
            }
            MouseKind::LeftClick if l == data.play && t == data.play => {
                if play_ok {
                    out.push(CharSelectOut::Play { id: data.id.clone() });
                }
            }
            // `UICharacterListItem.MouseOver` and `MouseOut` (C# 294-308): the hover colours and the preview's animation. The overrides run for every event that
            // bubbles through the item (`base.MouseOver` bubbles to the parent), a child button under the mouse included.
            MouseKind::MouseOver if l == item => {
                let tree = &mut self.ui.tree;
                item_data_mut(tree, item).panel.background_color = item::ITEM_HOVER;
                item_data_mut(tree, item).panel.border_color = item::ITEM_BORDER;
                set_preview_animated(tree, preview, true);
            }
            MouseKind::MouseOut if l == item => {
                let tree = &mut self.ui.tree;
                item_data_mut(tree, item).panel.background_color = color_mul(item::ITEM_BASE, 0.7);
                item_data_mut(tree, item).panel.border_color = color_mul(item::ITEM_BORDER, 0.7);
                set_preview_animated(tree, preview, false);
            }
            // `FavoriteButtonClick` (C# 264-283): the flag flips, the button's look and the delete listener follow, the write is the
            // host's. The screen applies the flip to its own list so the next draw re-sorts as vanilla's does.
            MouseKind::LeftClick if l == data.favorite => {
                let now = !data.is_favorite;
                let tree = &mut self.ui.tree;
                item_data_mut(tree, item).is_favorite = now;
                item::set_favorite_look(tree, &self.assets, data.favorite, now);
                let label = data.label;
                let texts = if now { self.item_texts.unfavorite.clone() } else { self.item_texts.favorite.clone() };
                text::ui_text_set_text(tree, label, &texts);
                if now {
                    tree.get_mut(data.delete).listens &= !MouseKind::LeftClick.bit();
                } else {
                    tree.get_mut(data.delete).listens |= MouseKind::LeftClick.bit();
                }
                if let Some(p) = self.players.iter_mut().find(|p| p.id == data.id) {
                    p.is_favorite = now;
                }
                out.push(CharSelectOut::ToggleFavorite { id: data.id.clone(), favorite: now });
            }
            // `RenameButtonClick` (C# 196-206): the sound, then the rename (the text box is the host's, decision 127).
            MouseKind::LeftClick if l == data.rename => {
                self.ui.tree.sounds.push(10);
                out.push(CharSelectOut::Rename { id: data.id.clone() });
            }
            // `DeleteButtonClick` (C# 242-254): the sound, then the delete (the listener is absent on a favourite).
            MouseKind::LeftClick if l == data.delete => {
                self.ui.tree.sounds.push(10);
                out.push(CharSelectOut::Delete { id: data.id.clone() });
            }
            // The hover labels (`PlayMouseOver`, `FavoriteMouseOver`, `RenameMouseOver`, `DeleteMouseOver`) and their outs.
            MouseKind::MouseOver if l == data.play => self.set_label(data.label, self.item_texts.play.clone()),
            MouseKind::MouseOver if l == data.favorite => {
                let text = if data.is_favorite { self.item_texts.unfavorite.clone() } else { self.item_texts.favorite.clone() };
                self.set_label(data.label, text);
            }
            MouseKind::MouseOver if l == data.rename => self.set_label(data.label, self.item_texts.rename.clone()),
            MouseKind::MouseOver if l == data.delete => {
                let text = if data.is_favorite { self.item_texts.cannot_delete_favorited.clone() } else { self.item_texts.delete.clone() };
                self.set_label(data.delete_label, text);
            }
            MouseKind::MouseOut if l == data.play || l == data.favorite || l == data.rename => self.set_label(data.label, String::new()),
            MouseKind::MouseOut if l == data.delete => self.set_label(data.delete_label, String::new()),
            _ => {}
        }
    }

    fn set_label(&mut self, node: NodeId, text: String) {
        text::ui_text_set_text(&mut self.ui.tree, node, &text);
    }
}

fn set_preview_animated(tree: &mut ElementTree, id: NodeId, animated: bool) {
    if let Widget::CharacterPreview(p) = &mut tree.get_mut(id).widget {
        p.animated = animated;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_list_item::test_support::{colors, item_texts, player, test_assets};
    use crate::character_preview::BodyIn;
    use crate::character_list_item::LoadStatus;
    use crate::draw::DrawInput;

    fn screen(players: Vec<PlayerIn>) -> CharSelectScreen {
        CharSelectScreen::new(CharSelectInput {
            screen: [800.0, 600.0],
            ui_scale: 1.0,
            texts: CharSelectTexts { select_player: "Select Player".into(), back: "Back".into(), new: "New".into() },
            item_texts: item_texts(),
            colors: colors(),
            wide_difficulty: false,
            players,
            assets: test_assets(),
        })
    }

    fn frame() -> FrameInput {
        FrameInput { mouse: [0.0, 0.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false }
    }

    fn ev(kind: MouseKind, listening: NodeId, target: NodeId) -> MouseEvent {
        MouseEvent { kind, listening, target, mouse: [0.0, 0.0], scroll: None }
    }

    /// The ids of the list items in `_items` order.
    fn listed(s: &CharSelectScreen) -> Vec<String> {
        let items = s.ui.tree.get(s.list).list.as_ref().expect("the list").items.clone();
        items.iter().map(|&n| item_data(&s.ui.tree, n).expect("item").id.clone()).collect()
    }

    fn node_of(s: &CharSelectScreen, id: &str) -> NodeId {
        let items = s.ui.tree.get(s.list).list.as_ref().expect("the list").items.clone();
        *items.iter().find(|&&n| item_data(&s.ui.tree, n).expect("item").id == id).expect("an item with this id")
    }

    fn handle(s: &mut CharSelectScreen, e: MouseEvent) -> Vec<CharSelectOut> {
        let mut out = Vec::new();
        s.handle(&e, &mut out);
        out
    }

    fn fixture() -> Vec<PlayerIn> {
        let mut a = player("a", "Amy");
        a.last_played = 100;
        let mut z = player("z", "Zed");
        z.last_played = 100;
        let mut b = player("b", "Bob");
        b.last_played = 300;
        let mut c = player("c", "Cat");
        c.last_played = 300;
        let mut e = player("e", "Aaron");
        e.last_played = 10;
        let mut f = player("f", "Fay");
        f.is_favorite = true;
        f.last_played = 1;
        vec![a, z, b, c, e, f]
    }

    #[test]
    fn the_list_and_the_cache_follow_the_vanilla_sorts() {
        let p = fixture();
        // The list: favourites first, then the most recent, then the name: Fay (favourite), Bob and Cat (300), Amy and Zed (100),
        // Aaron (10).
        let order: Vec<&str> = list_order(&p).iter().map(|&i| p[i].id.as_str()).collect();
        assert_eq!(order, vec!["f", "b", "c", "a", "z", "e"]);
        // The cache: favourites first, then the name only (Aaron before Bob, not by the last played).
        let cache: Vec<&str> = cache_order(&p).iter().map(|&i| p[i].id.as_str()).collect();
        assert_eq!(cache, vec!["f", "e", "a", "b", "c", "z"]);
    }

    /// The names sort by `string.CompareTo` of the active culture: "zed" before "Zoe" (byte order puts "Zoe" first), "a" before
    /// "A"; and the file name decides a tie.
    #[test]
    fn names_sort_by_the_culture_compare_not_by_bytes() {
        let mut p = vec![player("1", "Zoe"), player("2", "zed"), player("3", "Amy"), player("4", "amy")];
        p[3].file_name = "b.plr".into();
        p[2].file_name = "c.plr".into();
        let order: Vec<&str> = cache_order(&p).iter().map(|&i| p[i].id.as_str()).collect();
        let order2: Vec<&str> = list_order(&p).iter().map(|&i| p[i].id.as_str()).collect();
        if crate::culture_compare::tables_present() {
            assert_eq!(order, vec!["4", "3", "2", "1"]);
            assert_eq!(order2, vec!["4", "3", "2", "1"]);
        } else {
            assert_eq!(order[2..], ["2", "1"]);
        }
    }

    #[test]
    fn open_asks_the_host_for_the_files_and_builds_the_list() {
        let mut s = screen(fixture());
        let out = s.open(&frame());
        assert_eq!(out, vec![CharSelectOut::LoadPlayers]);
        assert_eq!(s.item_count(), 6);
        assert_eq!(listed(&s), vec!["f", "b", "c", "a", "z", "e"]);
        // The items' order keys are the list order.
        let keys: Vec<i32> = (0..6).map(|i| item_data(&s.ui.tree, node_of(&s, listed(&s)[i].as_str())).unwrap().order).collect();
        assert_eq!(keys, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn the_favourites_cache_rebuilds_the_list_only_when_a_name_or_flag_changes() {
        let mut s = screen(fixture());
        s.open(&frame());
        // The first draw after the open sees an empty cache (vanilla's check), so it rebuilds once.
        assert!(s.refresh_favorites());
        assert!(!s.refresh_favorites());
        let mut p = fixture();
        p[1].is_favorite = true; // Zed becomes a favourite
        s.set_players(p);
        assert!(s.refresh_favorites());
        assert_eq!(listed(&s)[0..2], ["z".to_string(), "f".to_string()]);
    }

    #[test]
    fn the_scroll_bar_is_attached_only_when_the_list_can_scroll() {
        let mut few = screen(vec![player("a", "Amy")]);
        few.open(&frame());
        assert!(!few.scroll_attached);
        assert_eq!(few.ui.tree.get(few.list).width.pixels, 0.0);
        let many: Vec<PlayerIn> = (0..30).map(|i| player(&format!("p{i}"), &format!("P{i:02}"))).collect();
        let mut s = screen(many);
        s.open(&frame());
        assert!(s.scroll_attached);
        assert_eq!(s.ui.tree.get(s.list).width.pixels, -25.0);
        assert_eq!(s.ui.tree.get(s.container).children().len(), 2, "the bar is a child of the container");
    }

    #[test]
    fn back_and_new_emit_their_events_with_their_sounds() {
        let mut s = screen(fixture());
        s.open(&frame());
        assert_eq!({ let b = s.back; handle(&mut s, ev(MouseKind::LeftClick, b, b)) }, vec![CharSelectOut::Back]);
        assert_eq!({ let n = s.new; handle(&mut s, ev(MouseKind::LeftClick, n, n)) }, vec![CharSelectOut::NewCharacter]);
        assert_eq!(s.ui.tree.sounds, vec![11, 10]);
        // The hover of the text button: sound 12 and the bright border.
        { let b = s.back; handle(&mut s, ev(MouseKind::MouseOver, b, b)); }
        match &s.ui.tree.get(s.back).widget {
            Widget::TextPanel(t) => assert_eq!(t.panel.border_color, FANCY_MOUSE_OVER),
            _ => panic!(),
        }
    }

    #[test]
    fn a_double_click_plays_only_a_file_that_loaded() {
        let mut bad = player("bad", "Lost");
        bad.load_status = LoadStatus::Failed("Corrupted".into());
        let mut s = screen(vec![player("ok", "Amy"), bad]);
        s.open(&frame());
        let ok = node_of(&s, "ok");
        assert_eq!(handle(&mut s, ev(MouseKind::LeftDoubleClick, ok, ok)), vec![CharSelectOut::Play { id: "ok".into() }]);
        let lost = node_of(&s, "bad");
        assert_eq!(handle(&mut s, ev(MouseKind::LeftDoubleClick, lost, lost)), vec![]);
        // A double click that lands on a child (the target is not the listener) does not play.
        let play = item_data(&s.ui.tree, ok).unwrap().play;
        assert_eq!(handle(&mut s, ev(MouseKind::LeftDoubleClick, ok, play)), vec![]);
        // The play button plays the loaded file.
        assert_eq!(handle(&mut s, ev(MouseKind::LeftClick, play, play)), vec![CharSelectOut::Play { id: "ok".into() }]);
    }

    #[test]
    fn the_favourite_button_flips_the_flag_and_the_list_follows_on_the_next_draw() {
        let mut s = screen(fixture());
        s.open(&frame());
        s.refresh_favorites();
        let z = node_of(&s, "z");
        let fav = item_data(&s.ui.tree, z).unwrap().favorite;
        let del = item_data(&s.ui.tree, z).unwrap().delete;
        let out = handle(&mut s, ev(MouseKind::LeftClick, fav, fav));
        assert_eq!(out, vec![CharSelectOut::ToggleFavorite { id: "z".into(), favorite: true }]);
        assert_eq!(s.ui.tree.get(del).listens & MouseKind::LeftClick.bit(), 0, "a favourite cannot be deleted");
        match &s.ui.tree.get(fav).widget {
            Widget::ImageButton(b) => assert_eq!(b.visibility_inactive, 0.8),
            _ => panic!(),
        }
        assert!(s.refresh_favorites());
        assert_eq!(listed(&s)[0..2], ["z".to_string(), "f".to_string()]);
        // Toggled back: the delete button listens again.
        let fav = item_data(&s.ui.tree, node_of(&s, "z")).unwrap().favorite;
        let out = handle(&mut s, ev(MouseKind::LeftClick, fav, fav));
        assert_eq!(out, vec![CharSelectOut::ToggleFavorite { id: "z".into(), favorite: false }]);
        // The list was rebuilt by the refresh: the delete button is the new item's.
        let del = item_data(&s.ui.tree, node_of(&s, "z")).unwrap().delete;
        assert_ne!(s.ui.tree.get(del).listens & MouseKind::LeftClick.bit(), 0);
    }

    #[test]
    fn delete_and_rename_emit_their_events() {
        let mut s = screen(fixture());
        s.open(&frame());
        let a = node_of(&s, "a");
        let d = item_data(&s.ui.tree, a).unwrap().delete;
        let r = item_data(&s.ui.tree, a).unwrap().rename;
        assert_eq!(handle(&mut s, ev(MouseKind::LeftClick, d, d)), vec![CharSelectOut::Delete { id: "a".into() }]);
        assert_eq!(handle(&mut s, ev(MouseKind::LeftClick, r, r)), vec![CharSelectOut::Rename { id: "a".into() }]);
    }

    #[test]
    fn hovering_an_item_colours_it_and_the_buttons_set_the_labels() {
        let mut s = screen(fixture());
        s.open(&frame());
        let a = node_of(&s, "a");
        let (play, label, preview) = {
            let d = item_data(&s.ui.tree, a).unwrap();
            (d.play, d.label, d.preview)
        };
        handle(&mut s, ev(MouseKind::MouseOver, a, a));
        assert_eq!(item_data(&s.ui.tree, a).unwrap().panel.background_color, item::ITEM_HOVER);
        assert!(matches!(&s.ui.tree.get(preview).widget, Widget::CharacterPreview(p) if p.animated));
        handle(&mut s, ev(MouseKind::MouseOver, play, play));
        assert!(matches!(&s.ui.tree.get(label).widget, Widget::Text(t) if t.text == "Play"));
        handle(&mut s, ev(MouseKind::MouseOut, play, play));
        assert!(matches!(&s.ui.tree.get(label).widget, Widget::Text(t) if t.text.is_empty()));
        handle(&mut s, ev(MouseKind::MouseOut, a, a));
        assert_eq!(item_data(&s.ui.tree, a).unwrap().panel.background_color, color_mul(item::ITEM_BASE, 0.7));
        assert!(matches!(&s.ui.tree.get(preview).widget, Widget::CharacterPreview(p) if !p.animated));
    }

    #[test]
    fn the_item_hover_colours_also_follow_events_bubbled_from_a_child() {
        let mut s = screen(fixture());
        s.open(&frame());
        let a = node_of(&s, "a");
        let (play, preview) = {
            let d = item_data(&s.ui.tree, a).unwrap();
            (d.play, d.preview)
        };
        // The mouse is over the play button: the event reaches the item with the button as target.
        handle(&mut s, ev(MouseKind::MouseOver, a, play));
        assert_eq!(item_data(&s.ui.tree, a).unwrap().panel.background_color, item::ITEM_HOVER);
        assert!(matches!(&s.ui.tree.get(preview).widget, Widget::CharacterPreview(p) if p.animated));
        handle(&mut s, ev(MouseKind::MouseOut, a, play));
        assert_eq!(item_data(&s.ui.tree, a).unwrap().panel.background_color, color_mul(item::ITEM_BASE, 0.7));
        assert!(matches!(&s.ui.tree.get(preview).widget, Widget::CharacterPreview(p) if !p.animated));
    }

    /// The first draw after the opening must not build the list anew: the boxes would be empty for a frame.
    #[test]
    fn the_first_draw_keeps_the_figures() {
        let mut s = screen(fixture());
        s.open(&frame());
        s.set_figures(&mut |_| Some((vec![trs_render::Sprite::solid(0.0, 0.0, 1.0, 1.0, [1.0; 4])], false)));
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&DrawInput::default(), &mut batch).expect("draw");
        let mut nodes = Vec::new();
        s.ui.tree.walk(s.root, &mut nodes);
        let figures: Vec<usize> = nodes.iter().filter_map(|&n| if let Widget::CharacterPreview(p) = &s.ui.tree.get(n).widget { Some(p.figure.len()) } else { None }).collect();
        assert!(!figures.is_empty() && figures.iter().all(|&n| n == 1), "{figures:?}");
    }

    #[test]
    fn the_body_draws_go_to_the_caller_at_the_preview_position() {
        let mut p = fixture();
        p[0].body = BodyIn { width: 20, height: 42, has_pet: true };
        let mut s = screen(p);
        s.open(&frame());
        let mut batch = crate::character_list_item::test_support::open_batch();
        let draws = s.draw(&DrawInput::default(), &mut batch).expect("draw");
        assert_eq!(draws.len(), 6);
        let a = draws.iter().find(|d| d.id == "a").expect("the preview of a");
        let pd = s.ui.tree.dimensions(item_data(&s.ui.tree, node_of(&s, "a")).unwrap().preview);
        // The centre of the 59 by 58 box, less half the body, and 10 left for the pet.
        assert_eq!(a.position, [pd.x + 29.5 - 10.0 - 10.0, pd.y + 29.0 - 21.0]);
        assert!(!a.animated);
    }
}
