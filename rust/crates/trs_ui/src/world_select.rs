//! The world select screen `UIWorldSelect` (GameContent/UI/States/UIWorldSelect.cs, plan 70, 8g3a: lines 38-253, the setup, the
//! recalculate with the scroll bar attach, the new and back clicks, activate and deactivate, the list update with its sort,
//! the "newly generated", "joinable" and "played" rules, the draw and the favourites cache). The items are
//! [`crate::world_list_item`] (8g3b); the progress screen is [`crate::world_load`] (`UIWorldLoad`, also 8g3a).
//!
//! Pattern A: an element tree owned by its [`UserInterface`]. Modelled on `character_select.rs`.
//!
//! Caller inputs (decision 128: the host reads the `.wld` files and sends the list): [`WorldIn`] per file, the texts
//! ([`WorldSelectTexts`] and the item's [`crate::world_list_item::WorldItemContext`], which also carries `menuMultiplayer` and
//! the active player's mode), and the id of the newly generated world (`UIWorldSelect.NewlyGeneratedWorld`, set by world
//! creation through [`WorldSelectScreen::set_newly_generated`]). The host answers [`WorldSelectOut::LoadWorlds`] with
//! [`WorldSelectScreen::set_worlds`].
//!
//! Out events ([`WorldSelectOut`]; never performed here): `LoadWorlds` (`Main.LoadWorlds()` on open), `Back`
//! (`Main.menuMode = menuMultiplayer ? 12 : 1`), `NewWorld` (`Main.newWorldName`, `Main.menuMode = 888` and the creation
//! screen), and `Item(WorldItemOut)` for each item action (play, reject, favourite, rename, copy seed, delete).
//!
//! Client-kept UI state: [`WorldSelectState`] (vanilla's `favoritesCache`, `NewlyGeneratedWorld`; `skipDraw` is not needed, see
//! the gaps) and the per-item state in `WorldListItem` (the favourite shown, the glitch counters).
//!
//! Gaps: the gamepad (`SetupGamepadPoints` 254-349, `UILinkPointNavigator` in `OnActivate`) is NOT ported (decision 127); the
//! Steam cloud buttons are not built (decision 15b); the nested `Main.MenuUI.Draw` in `Draw` (a second, empty draw of the same
//! frame when the cache changes, which only clears `skipDraw`) is not repeated; the names and file names sort with
//! `culture_compare.rs` (vanilla's culture-sensitive `string.CompareTo`; `OrderBy(Name)` uses the same comparer by default).

use trs_render::ui::{UiBatch, UiError};

use crate::bestiary_info::FANCY_MOUSE_OVER;
use crate::bestiary_screen::{listen, set_panel_colors};
use crate::draw::{self, color_mul, Assets, DrawInput};
use crate::input::{MouseEvent, MouseKind};
use crate::list;
use crate::menu::MenuRandom;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};
use crate::world_list_item::{self as item, WorldIn, WorldItemContext, WorldItemOut};

/// `UI.SelectWorld`, `UI.Back`, `UI.New`, and `Lang.gen[57]` (the new world's default name prefix).
#[derive(Clone, Debug, PartialEq)]
pub struct WorldSelectTexts {
    pub select_world: String,
    pub back: String,
    pub new: String,
    pub new_world_name: String,
}

/// Everything the screen is built from.
pub struct WorldSelectInput {
    /// `PlayerInput.OriginalScreenSize` and `Main.UIScale`.
    pub screen: [f32; 2],
    pub ui_scale: f32,
    pub texts: WorldSelectTexts,
    pub item_ctx: WorldItemContext,
    /// The saved worlds, as the host last read them (`Main.WorldList`).
    pub worlds: Vec<WorldIn>,
    /// `UIWorldSelect.NewlyGeneratedWorld`: the id of the world just generated.
    pub newly_generated: Option<String>,
    /// The texture table of the screen.
    pub assets: Assets,
}

/// The out events of the screen (the host performs them).
#[derive(Clone, Debug, PartialEq)]
pub enum WorldSelectOut {
    /// The button of `add_button` (the port's own).
    Extra,
    LoadWorlds,
    /// `Main.menuMode = menu_mode` (12 for multiplayer, else 1).
    Back { menu_mode: i32 },
    /// `Main.newWorldName = name`, `Main.menuMode = 888`, `Main.MenuUI.SetState(new UIWorldCreation())`.
    NewWorld { name: String },
    Item(WorldItemOut),
}

/// The client-kept state of the screen: `favoritesCache` (the name and the favourite flag of each file, in the cache's sort
/// order; a change rebuilds the list) and `NewlyGeneratedWorld`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldSelectState {
    pub favorites_cache: Vec<(String, bool)>,
    pub newly_generated: Option<String>,
}

/// `UIWorldSelect`: the screen, its interface and its client state.
pub struct WorldSelectScreen {
    pub ui: UserInterface,
    root: NodeId,
    container: NodeId,
    list: NodeId,
    scrollbar: NodeId,
    back: NodeId,
    new: NodeId,
    extra: Option<NodeId>,
    scroll_attached: bool,
    /// The saved worlds (the host's list, with the favourite toggles the screen applied since).
    pub worlds: Vec<WorldIn>,
    pub state: WorldSelectState,
    ctx: WorldItemContext,
    texts: WorldSelectTexts,
    assets: Assets,
}

/// `string.CompareTo` under the active culture (`culture_compare.rs`): -1, 0 or 1.
fn ordinal(a: &str, b: &str) -> i32 {
    crate::culture_compare::compare_active(a, b)
}

/// `UpdateFavoritesCache`'s sort (`List.Sort`): favourites first, then the name, then the file name (indexes of `worlds`).
pub fn cache_order(worlds: &[WorldIn]) -> Vec<usize> {
    let mut keys: Vec<usize> = (0..worlds.len()).collect();
    list::dotnet_sort(&mut keys, &|x: usize, y: usize| {
        let (a, b) = (&worlds[x], &worlds[y]);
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

/// `CanWorldBeJoinedByActivePlayer`: a creative player joins creative worlds only, and the others never do.
pub fn can_be_joined(w: &WorldIn, active_player_creative: bool) -> bool {
    active_player_creative == (w.game_mode == 3)
}

/// `UpdateWorldsList`'s `OrderByDescending(can join) ThenByDescending(newly generated) ThenByDescending(favourite)
/// ThenByDescending(played) ThenByDescending(last played) ThenBy(name) ThenBy(file name)`. `OrderBy` is stable. Returns the
/// indexes of `worlds` in the list order.
pub fn list_order(worlds: &[WorldIn], active_player_creative: bool, newly_generated: Option<&str>) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..worlds.len()).collect();
    let newly = |w: &WorldIn| newly_generated == Some(w.id.as_str());
    idx.sort_by(|&x, &y| {
        let (a, b) = (&worlds[x], &worlds[y]);
        can_be_joined(b, active_player_creative)
            .cmp(&can_be_joined(a, active_player_creative))
            .then(newly(b).cmp(&newly(a)))
            .then(b.is_favorite.cmp(&a.is_favorite))
            .then(b.played_by_active_player.cmp(&a.played_by_active_player))
            .then(b.last_played.cmp(&a.last_played))
            .then(ordinal(&a.name, &b.name).cmp(&0))
            .then(ordinal(&a.file_name, &b.file_name).cmp(&0))
    });
    idx
}

impl WorldSelectScreen {
    /// The constructor (`OnInitialize`, C# 38-84): the container, the list with its scroll bar (detached until the list can
    /// scroll), the title, the back and the new buttons. The list is empty until [`WorldSelectScreen::open`].
    pub fn new(input: WorldSelectInput) -> Self {
        let WorldSelectInput { screen, ui_scale, texts, item_ctx, worlds, newly_generated, assets } = input;
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIWorldSelect");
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
        let container = widgets::new_panel(&mut tree, &assets, None);
        {
            let e = tree.get_mut(container);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(-110.0, 1.0);
        }
        set_panel_colors(&mut tree, container, color_mul([33, 43, 79, 255], 0.8), [0, 0, 0, 255]);
        tree.append(outer, container);
        let list = list::new_list(&mut tree, "UIList");
        {
            let e = tree.get_mut(list);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(0.0, 1.0);
        }
        list::configure(&mut tree, list, 5.0, false);
        tree.append(container, list);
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
        // The title: "UI.SelectWorld", large, 0.8, 40 above the top, padding 15.
        let title = text::new_text_panel(&mut tree, &assets, &texts.select_world, 0.8, true);
        {
            let e = tree.get_mut(title);
            e.h_align = 0.5;
            e.top = SD::new(-40.0, 0.0);
        }
        tree.set_padding(title, 15.0);
        set_panel_colors(&mut tree, title, [73, 94, 171, 255], [0, 0, 0, 255]);
        tree.append(outer, title);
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
        WorldSelectScreen {
            ui,
            root,
            container,
            list,
            scrollbar,
            back,
            new,
            extra: None,
            scroll_attached: false,
            worlds,
            state: WorldSelectState { favorites_cache: Vec::new(), newly_generated },
            ctx: item_ctx,
            texts,
            assets,
        }
    }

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

    pub fn item_count(&self) -> usize {
        list::count(&self.ui.tree, self.list)
    }

    /// `OnActivate` (C# 133-141): the host is asked to load the files (`LoadWorlds`), and the list is built from the worlds the
    /// screen has now (the host answers with [`WorldSelectScreen::set_worlds`]).
    pub fn open(&mut self, input: &FrameInput) -> Vec<WorldSelectOut> {
        self.ui.set_state(Some(self.root), input);
        self.update_worlds_list();
        vec![WorldSelectOut::LoadWorlds]
    }

    /// `OnDeactivate` (C# 143-147): `NewlyGeneratedWorld = null`.
    pub fn on_deactivate(&mut self) {
        self.state.newly_generated = None;
    }

    /// The host's list (`Main.WorldList`). The list is rebuilt on the next draw when the favourites cache changes.
    pub fn set_worlds(&mut self, worlds: Vec<WorldIn>) {
        self.worlds = worlds;
    }

    /// `UIWorldSelect.NewlyGeneratedWorld = file`.
    pub fn set_newly_generated(&mut self, id: Option<String>) {
        self.state.newly_generated = id;
    }

    /// The screen's context (the active player's mode and `menuMultiplayer` change between visits).
    pub fn set_context(&mut self, ctx: WorldItemContext) {
        self.ctx = ctx;
    }

    /// `Recalculate` (C# 86-105): the scroll bar is attached when the list can scroll (the list is then 25 narrower).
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

    /// `UpdateWorldsList` (C# 149-163): the list is cleared and one item per file is added in the sort order, each with its
    /// order key (`CompareTo`).
    fn update_worlds_list(&mut self) {
        let creative = self.ctx.active_player_creative;
        let newly = self.state.newly_generated.clone();
        let order = list_order(&self.worlds, creative, newly.as_deref());
        let tree = &mut self.ui.tree;
        list::clear(tree, self.list);
        let mut keys: Vec<(NodeId, i32)> = Vec::new();
        for (num, &i) in order.iter().enumerate() {
            let w = &self.worlds[i];
            let is_new = newly.as_deref() == Some(w.id.as_str());
            let node = item::build_item(tree, &self.assets, w, num as i32, can_be_joined(w, creative), w.played_by_active_player, is_new, &self.ctx);
            list::add(tree, self.list, node);
            keys.push((node, num as i32));
        }
        Self::sort_by_keys(tree, self.list, &keys);
        tree.recalculate(self.list);
        self.attach_scrollbar();
    }

    fn sort_by_keys(tree: &mut ElementTree, list_node: NodeId, keys: &[(NodeId, i32)]) {
        let cmp = |a: NodeId, b: NodeId| {
            let ka = keys.iter().find(|k| k.0 == a).map(|k| k.1).unwrap_or(0);
            let kb = keys.iter().find(|k| k.0 == b).map(|k| k.1).unwrap_or(0);
            ka.cmp(&kb) as i32
        };
        list::update_order_with(tree, list_node, &cmp);
    }

    /// `uList.UpdateOrder()` after a favourite toggle or a rename click: the items keep their `_orderInList` order.
    fn reorder(&mut self) {
        let items = self.ui.tree.get(self.list).list.as_ref().map(|l| l.items.clone()).unwrap_or_default();
        let keys: Vec<(NodeId, i32)> = items.iter().filter_map(|&n| item::data(&self.ui.tree, n).map(|d| (n, d.order))).collect();
        Self::sort_by_keys(&mut self.ui.tree, self.list, &keys);
    }

    /// `UpdateFavoritesCache` (C# 175-217): the cache is the favourites-first order of the name and the favourite flag; when it
    /// differs from the last one, the cache is replaced and the list is rebuilt. Returns whether it changed.
    fn refresh_favorites(&mut self) -> bool {
        let seq: Vec<(String, bool)> = cache_order(&self.worlds).iter().map(|&i| (self.worlds[i].name.clone(), self.worlds[i].is_favorite)).collect();
        let changed = seq != self.state.favorites_cache;
        if changed {
            self.state.favorites_cache = seq;
            self.update_worlds_list();
        }
        changed
    }

    /// `Draw` (C# 165-180): the favourites check, then the tree's draw.
    pub fn draw(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        self.refresh_favorites();
        draw::draw_tree(&mut self.ui.tree, self.root, *input, batch)
    }

    /// `Update`: the interface's mouse (the hover, the clicks, the list's wheel), the zenith icons' `OnUpdate` (the glitch
    /// animation, one random stream in the tree's order), then the screen's mapping of the events.
    pub fn update(&mut self, input: &FrameInput, rng: &mut dyn MenuRandom) -> Vec<WorldSelectOut> {
        self.ui.events.clear();
        self.ui.update(input);
        let events = std::mem::take(&mut self.ui.events);
        let mut out = Vec::new();
        for ev in &events {
            self.handle(ev, &mut out);
        }
        let items = self.ui.tree.get(self.list).list.as_ref().map(|l| l.items.clone()).unwrap_or_default();
        for n in items {
            item::update_glitch(&mut self.ui.tree, n, rng);
        }
        out
    }

    fn handle(&mut self, ev: &MouseEvent, out: &mut Vec<WorldSelectOut>) {
        let (k, l, t) = (ev.kind, ev.listening, ev.target);
        if Some(l) == self.extra {
            crate::cards::hover(&mut self.ui.tree, l, k);
            if k == MouseKind::LeftClick {
                self.ui.tree.sounds.push(10);
                out.push(WorldSelectOut::Extra);
            }
            return;
        }
        if l == self.back || l == self.new {
            match k {
                MouseKind::LeftClick if l == self.back => {
                    self.ui.tree.sounds.push(11);
                    out.push(WorldSelectOut::Back { menu_mode: if self.ctx.menu_multiplayer { 12 } else { 1 } });
                }
                MouseKind::LeftClick => {
                    self.ui.tree.sounds.push(10);
                    let name = format!("{} {}", self.texts.new_world_name, self.worlds.len() + 1);
                    out.push(WorldSelectOut::NewWorld { name });
                }
                MouseKind::MouseOver => {
                    self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
                    set_panel_colors(&mut self.ui.tree, l, [73, 94, 171, 255], FANCY_MOUSE_OVER);
                }
                MouseKind::MouseOut => set_panel_colors(&mut self.ui.tree, l, color_mul([63, 82, 151, 255], 0.7), [0, 0, 0, 255]),
                _ => {}
            }
            return;
        }
        let Some(node) = item::item_of(&self.ui.tree, l) else { return };
        let mut item_out = Vec::new();
        let reorder = item::handle_item(&mut self.ui.tree, &self.assets, node, l, t, k, &self.ctx, &mut item_out);
        if let Some(d) = item::data(&self.ui.tree, node) {
            // The screen's own list holds the favourite flag the item flipped, so the next draw re-sorts as vanilla does.
            let (id, fav) = (d.id.clone(), d.is_favorite);
            if let Some(w) = self.worlds.iter_mut().find(|w| w.id == id) {
                w.is_favorite = fav;
            }
        }
        out.extend(item_out.into_iter().map(WorldSelectOut::Item));
        if reorder {
            self.reorder();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_list_item::test_support::{ctx, world, world_assets};

    struct Zero;
    impl MenuRandom for Zero {
        fn next_max(&mut self, _max: i32) -> i32 {
            0
        }
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
    }

    fn screen(worlds: Vec<WorldIn>) -> WorldSelectScreen {
        screen_with(worlds, ctx(), None)
    }

    fn screen_with(worlds: Vec<WorldIn>, c: WorldItemContext, newly: Option<String>) -> WorldSelectScreen {
        WorldSelectScreen::new(WorldSelectInput {
            screen: [800.0, 600.0],
            ui_scale: 1.0,
            texts: WorldSelectTexts { select_world: "Select World".into(), back: "Back".into(), new: "New".into(), new_world_name: "World".into() },
            item_ctx: c,
            worlds,
            newly_generated: newly,
            assets: world_assets(),
        })
    }

    fn frame() -> FrameInput {
        FrameInput { mouse: [0.0, 0.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false }
    }

    fn ev(kind: MouseKind, listening: NodeId, target: NodeId) -> MouseEvent {
        MouseEvent { kind, listening, target, mouse: [0.0, 0.0], scroll: None }
    }

    fn handle(s: &mut WorldSelectScreen, e: MouseEvent) -> Vec<WorldSelectOut> {
        let mut out = Vec::new();
        s.handle(&e, &mut out);
        out
    }

    fn listed(s: &WorldSelectScreen) -> Vec<String> {
        let items = s.ui.tree.get(s.list).list.as_ref().expect("the list").items.clone();
        items.iter().map(|&n| item::data(&s.ui.tree, n).expect("item").id.clone()).collect()
    }

    fn node_of(s: &WorldSelectScreen, id: &str) -> NodeId {
        let items = s.ui.tree.get(s.list).list.as_ref().expect("the list").items.clone();
        *items.iter().find(|&&n| item::data(&s.ui.tree, n).expect("item").id == id).expect("an item")
    }

    /// Ten fixture worlds exercising every key of the sort.
    fn fixture() -> Vec<WorldIn> {
        let mk = |id: &str, name: &str, last: i64, f: fn(&mut WorldIn)| {
            let mut w = world(id, name);
            w.last_played = last;
            f(&mut w);
            w
        };
        vec![
            mk("a", "Amy", 100, |_| {}),
            mk("b", "Bob", 300, |_| {}),
            mk("c", "Cat", 300, |_| {}),
            mk("d", "Dan", 50, |w| w.is_favorite = true),
            mk("e", "Eve", 10, |w| w.played_by_active_player = true),
            mk("f", "Fay", 400, |w| w.game_mode = 3),
            mk("g", "Gil", 20, |_| {}),
            mk("h", "Aaron", 20, |_| {}),
            mk("i", "Ivy", 1, |w| w.is_favorite = true),
            mk("j", "Jon", 5, |w| w.played_by_active_player = true),
        ]
    }

    /// The names sort by `string.CompareTo` of the active culture (lower case first, "zed" before "Zoe").
    #[test]
    fn world_names_sort_by_the_culture_compare_not_by_bytes() {
        let w = vec![world("1", "Zoe"), world("2", "zed"), world("3", "Amy"), world("4", "amy")];
        let order: Vec<&str> = cache_order(&w).iter().map(|&i| w[i].id.as_str()).collect();
        if crate::culture_compare::tables_present() {
            assert_eq!(order, vec!["4", "3", "2", "1"]);
        } else {
            assert_eq!(order[2..], ["2", "1"]);
        }
    }

    #[test]
    fn the_list_order_follows_the_vanilla_keys() {
        let w = fixture();
        // A normal player: the creative world last. Then newly generated (none), favourites (Dan 50, Ivy 1), the played ones
        // (Eve 10, Jon 5), then the most recent: Bob and Cat (300), Amy (100), Aaron and Gil (20, by name), Fay (creative) last.
        let order: Vec<&str> = list_order(&w, false, None).iter().map(|&i| w[i].id.as_str()).collect();
        assert_eq!(order, vec!["d", "i", "e", "j", "b", "c", "a", "h", "g", "f"]);
        // A creative player: only the creative world is joinable, so it leads.
        let order: Vec<&str> = list_order(&w, true, None).iter().map(|&i| w[i].id.as_str()).collect();
        assert_eq!(order[0], "f");
        assert_eq!(&order[1..3], &["d", "i"]);
        // A newly generated world goes first among the joinable ones, before the favourites.
        let order: Vec<&str> = list_order(&w, false, Some("g")).iter().map(|&i| w[i].id.as_str()).collect();
        assert_eq!(&order[0..3], &["g", "d", "i"]);
        // The favourites cache order: favourites first, then the name only.
        let cache: Vec<&str> = cache_order(&w).iter().map(|&i| w[i].id.as_str()).collect();
        assert_eq!(cache, vec!["d", "i", "h", "a", "b", "c", "e", "f", "g", "j"]);
    }

    #[test]
    fn open_asks_the_host_for_the_files_and_builds_the_list() {
        let mut s = screen(fixture());
        assert_eq!(s.open(&frame()), vec![WorldSelectOut::LoadWorlds]);
        assert_eq!(s.item_count(), 10);
        assert_eq!(listed(&s), vec!["d", "i", "e", "j", "b", "c", "a", "h", "g", "f"]);
        // The unplayable creative world is greyed; the played ones carry the played icon.
        let f = item::data(&s.ui.tree, node_of(&s, "f")).unwrap();
        assert!(!f.can_be_played);
        let e = item::data(&s.ui.tree, node_of(&s, "e")).unwrap();
        assert!(e.played_icon.is_some() && e.new_icon.is_none());
        let keys: Vec<i32> = listed(&s).iter().map(|id| item::data(&s.ui.tree, node_of(&s, id)).unwrap().order).collect();
        assert_eq!(keys, (0..10).collect::<Vec<i32>>());
    }

    #[test]
    fn the_newly_generated_world_is_marked_and_cleared_on_deactivate() {
        let mut s = screen_with(fixture(), ctx(), Some("g".into()));
        s.open(&frame());
        assert_eq!(listed(&s)[0], "g");
        assert!(item::data(&s.ui.tree, node_of(&s, "g")).unwrap().new_icon.is_some());
        s.on_deactivate();
        assert_eq!(s.state.newly_generated, None);
    }

    #[test]
    fn the_favourites_cache_rebuilds_the_list_only_when_a_name_or_flag_changes() {
        let mut s = screen(fixture());
        s.open(&frame());
        assert!(s.refresh_favorites());
        assert!(!s.refresh_favorites());
        let mut w = fixture();
        w[0].is_favorite = true; // Amy
        s.set_worlds(w);
        assert!(s.refresh_favorites());
        assert_eq!(listed(&s)[0..3], ["a".to_string(), "d".to_string(), "i".to_string()]);
    }

    #[test]
    fn the_scroll_bar_is_attached_only_when_the_list_can_scroll() {
        let mut few = screen(vec![world("a", "Amy")]);
        few.open(&frame());
        assert!(!few.scroll_attached);
        let many: Vec<WorldIn> = (0..30).map(|i| world(&format!("w{i}"), &format!("W{i:02}"))).collect();
        let mut s = screen(many);
        s.open(&frame());
        assert!(s.scroll_attached);
        assert_eq!(s.ui.tree.get(s.list).width.pixels, -25.0);
        assert_eq!(s.ui.tree.get(s.container).children().len(), 2);
    }

    #[test]
    fn back_and_new_emit_their_events_with_their_sounds() {
        let mut s = screen(fixture());
        s.open(&frame());
        let b = s.back;
        assert_eq!(handle(&mut s, ev(MouseKind::LeftClick, b, b)), vec![WorldSelectOut::Back { menu_mode: 1 }]);
        let n = s.new;
        // `Lang.gen[57] + " " + (WorldList.Count + 1)`.
        assert_eq!(handle(&mut s, ev(MouseKind::LeftClick, n, n)), vec![WorldSelectOut::NewWorld { name: "World 11".into() }]);
        assert_eq!(s.ui.tree.sounds, vec![11, 10]);
        let mut c = ctx();
        c.menu_multiplayer = true;
        let mut m = screen_with(fixture(), c, None);
        let b = m.back;
        assert_eq!(handle(&mut m, ev(MouseKind::LeftClick, b, b)), vec![WorldSelectOut::Back { menu_mode: 12 }]);
        handle(&mut s, ev(MouseKind::MouseOver, b, b));
        match &s.ui.tree.get(s.back).widget {
            Widget::TextPanel(t) => assert_eq!(t.panel.border_color, FANCY_MOUSE_OVER),
            _ => panic!(),
        }
    }

    #[test]
    fn item_actions_become_item_events_and_the_favourite_flows_back_to_the_list() {
        let mut s = screen(fixture());
        s.open(&frame());
        s.refresh_favorites();
        let g = node_of(&s, "g");
        let d = item::data(&s.ui.tree, g).unwrap().clone();
        assert_eq!(handle(&mut s, ev(MouseKind::LeftDoubleClick, g, g)), vec![WorldSelectOut::Item(WorldItemOut::Play { id: "g".into(), menu_mode: 10, play_world: true })]);
        let out = handle(&mut s, ev(MouseKind::LeftClick, d.favorite, d.favorite));
        assert_eq!(out, vec![WorldSelectOut::Item(WorldItemOut::ToggleFavorite { id: "g".into(), favorite: true })]);
        assert!(s.refresh_favorites());
        assert_eq!(listed(&s)[0..3], ["d".to_string(), "g".to_string(), "i".to_string()]);
        let g = node_of(&s, "g");
        let d = item::data(&s.ui.tree, g).unwrap().clone();
        assert!(d.is_favorite);
        let out = handle(&mut s, ev(MouseKind::LeftClick, d.rename, d.rename));
        assert_eq!(out, vec![WorldSelectOut::Item(WorldItemOut::Rename { id: "g".into(), current_name: "Gil".into() })]);
        // The rename keeps the list order (the items' keys).
        assert_eq!(listed(&s)[0..3], ["d".to_string(), "g".to_string(), "i".to_string()]);
        // A rejected world: a creative world for a normal player.
        let f = node_of(&s, "f");
        let play = item::data(&s.ui.tree, f).unwrap().play;
        let out = handle(&mut s, ev(MouseKind::LeftClick, play, play));
        assert_eq!(out, vec![WorldSelectOut::Item(WorldItemOut::Reject { status_text: "Normal player, creative world".into() })]);
    }

    #[test]
    fn the_screen_draws_its_items_and_update_runs_the_glitch() {
        let mut z = world("z", "Zen");
        z.seeds.zenith = true;
        let mut s = screen(vec![z, world("a", "Amy")]);
        s.open(&frame());
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&DrawInput::default(), &mut batch).expect("draw");
        assert!(!batch.sprites().is_empty());
        let zn = node_of(&s, "z");
        assert!(item::data(&s.ui.tree, zn).unwrap().zenith);
        s.update(&frame(), &mut Zero);
        assert_eq!(item::data(&s.ui.tree, zn).unwrap().glitch.counter, 1);
        let an = node_of(&s, "a");
        assert_eq!(item::data(&s.ui.tree, an).unwrap().glitch.counter, 0);
    }
}
