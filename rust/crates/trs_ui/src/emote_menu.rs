//! The emote menu (plan 70, 8g7d): `GameContent/UI/States/UIEmotesMenu.cs` lines 1-329 (`OnActivate`, `InitializePage`, the group
//! lists, `Recalculate` with its scrollbar rule, the back button's hover and click, and the draw). The menu's gamepad block
//! (`SetupGamepadPoints2`, 330-658) is not here (decision 127: step 9). The group items and the emote buttons are in
//! `EmotesGroupListItem` (98) and `EmoteButton` (97), built here as well (8g7e).
//!
//! Pattern A for the layout: the outer container, the panel, the list with its items, the scrollbar and the back button are
//! elements of the port's tree (`tree.rs`, `list.rs`); the rectangles are the tree's `Recalculate`. The draws are records
//! ([`EmoteMenuDraw`]). Vanilla's `Recalculate` override (the scrollbar rule) is [`sync_scrollbar`], run by the host after the
//! tree's recalculate (the port has no override hook).
//!
//! Caller inputs (none is read from the game):
//! - [`EmoteUnlocks`]: the world flags the group lists read (`NPC.downed*`, `Main.hardMode`, `DD2Event.DownedInvasionAnyDifficulty`).
//!   The host fills them; their source in the snapshot is open (see the status).
//! - the localized texts: the group titles and the back text are keys (`UI.EmoteCategoryGeneral`, ...); the hover text is
//!   `"/" + Language.GetTextValue("EmojiName." + name)`. The caller resolves keys with [`hover_text`] or its own lookup.
//! - `game_menu` (`Main.gameMenu`): the menu's top offset (220) or the in-game one (120).
//! - the emote sheet's size (`Images/Extra_48`), so the button frames are sized as vanilla's `Texture2D.Frame` does.
//!
//! Out events (never performed here, [`EmoteMenuOut`]): the emote pick (`EmoteButton.LeftClick` calls
//! `EmoteBubble.MakeLocalPlayerEmote` and `IngameFancyUI.Close`); the pick is the `PickEmote { id }` event, the input of the
//! emote-pick command kind (decision 129, built in a later part). The back click (`Main.menuMode = 0` and `IngameFancyUI.Close`);
//! the sounds 12 on the hovers and on the back button.
//!
//! Client-kept state (UI only, see the status): [`EmoteMenuState`] (the back button's colours and hover, each emote button's
//! frame counter and hover) and the scrollbar's attached flag in [`EmoteMenuNodes`].
//!
//! Vanilla differences and quirks kept on purpose:
//! - `EmotesGroupListItem`'s constructor overwrites its `maxEmotesPerRow` parameter with 14, so every group has 14 per row
//!   whatever the list passes (10, 11, 8, 9, 7 in `InitializePage`).
//! - The group index counts only the groups that were added (`TryAddingList` skips the empty ones).
//!
//! Gaps: the snap points (`SetSnapPoint`, the gamepad link points) are not set (step 9). The title text and the hover text are
//! recorded as keys and positions; their layout is the text port's.

use crate::bestiary_options::{lerp_color, scale_color, Rgba};
use crate::draw::Assets;
use crate::emote_id;
use crate::list;
use crate::style::{Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::widgets::{self, Widget};

/// `Main.OurFavoriteColor` (`new Color(255, 231, 69)`): the hover border of an emote button and of the back button.
pub const OUR_FAVORITE: Rgba = [255, 231, 69, 255];
/// `UIEmotesMenu` panel: `new Color(33, 43, 79) * 0.8f` (the outer panel's background).
pub const PANEL_BG: Rgba = [33, 43, 79, 255];
/// The emote menu's group list items per row (the constructor's override, see the module doc).
pub const PER_ROW: i32 = 14;
/// `Height.Set(30 + 36 * num)`: the title height and the row height.
pub const TITLE_HEIGHT: f32 = 30.0;
pub const ROW_HEIGHT: f32 = 36.0;
/// The button's top offset inside its row (`(30 + num3 * 36) + num2`, `num2 = 6`) and its left offset (`36 * col + 16`).
pub const ROW_TOP_PAD: f32 = 6.0;
pub const COL_LEFT_PAD: f32 = 16.0;
/// `EmoteButton.Update`: the frame counter goes to 0 at 20; the second frame of the pair shows from 10.
pub const FRAME_CYCLE: i32 = 20;
pub const FRAME_SWAP: i32 = 10;
/// `EmoteBubble.EMOTE_SHEET_HORIZONTAL_FRAMES`: the sheet has 8 columns.
pub const SHEET_COLUMNS: i32 = 8;
/// `SoundEngine.PlaySound(12)`.
pub const SOUND_UI_HOVER: u32 = 12;
/// `UITextPanel` back button text scale (`0.7f`, large).
pub const BACK_TEXT_SCALE: f32 = 0.7;

/// The world flags the group lists read. All false is a new world with no bosses or events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmoteUnlocks {
    pub downed_goblins: bool,
    pub downed_frost: bool,
    pub downed_pirates: bool,
    pub downed_martians: bool,
    pub downed_boss1: bool,
    pub downed_boss2: bool,
    pub downed_slime_king: bool,
    pub downed_deerclops: bool,
    pub downed_queen_bee: bool,
    pub downed_boss3: bool,
    pub hard_mode: bool,
    pub downed_queen_slime: bool,
    pub downed_mech1: bool,
    pub downed_mech3: bool,
    pub downed_mech2: bool,
    pub downed_plant: bool,
    pub downed_golem: bool,
    pub downed_fishron: bool,
    pub downed_empress: bool,
    pub downed_ancient_cultist: bool,
    pub downed_moonlord: bool,
    pub downed_halloween_tree: bool,
    pub downed_halloween_king: bool,
    pub downed_christmas_tree: bool,
    pub downed_christmas_ice_queen: bool,
    pub downed_christmas_santank: bool,
    pub dd2_invasion_any_difficulty: bool,
}

/// One group of the menu: its title key and its emote ids in vanilla's order.
#[derive(Clone, Debug, PartialEq)]
pub struct EmoteGroup {
    pub title_key: &'static str,
    pub ids: Vec<i32>,
}

/// The group lists of `InitializePage` (`TryAddingList`), in vanilla's order. Empty groups are not added, and the group index
/// counts only the added ones.
pub fn emote_groups(u: &EmoteUnlocks) -> Vec<EmoteGroup> {
    let all: Vec<(&'static str, Vec<i32>)> = vec![
        ("UI.EmoteCategoryGeneral", general()),
        ("UI.EmoteCategoryRPS", vec![36, 37, 38, 33, 34, 35]),
        ("UI.EmoteCategoryItems", items()),
        ("UI.EmoteCategoryBiomesAndEvents", biomes_and_events()),
        ("UI.EmoteCategoryTownNPCs", town_npcs()),
        ("UI.EmoteCategoryCritters", critters(u)),
        ("UI.EmoteCategoryBosses", bosses(u)),
    ];
    all.into_iter().filter(|(_, ids)| !ids.is_empty()).map(|(title_key, ids)| EmoteGroup { title_key, ids }).collect()
}

fn general() -> Vec<i32> {
    vec![
        0, 1, 2, 3, 15, 136, 94, 16, 135, 134, 137, 138, 139, 17, 87, 88, 89, 91, 92, 93, 8, 9, 10, 11, 14, 100, 146, 147, 148,
    ]
}

fn items() -> Vec<i32> {
    vec![7, 73, 74, 75, 76, 131, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 90, 132, 126, 127, 128, 129, 149]
}

fn biomes_and_events() -> Vec<i32> {
    vec![22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 18, 19, 20, 21, 99, 4, 5, 6, 95, 96, 97, 98]
}

fn town_npcs() -> Vec<i32> {
    vec![
        101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124,
        125, 130, 140, 141, 142, 145,
    ]
}

fn critters(u: &EmoteUnlocks) -> Vec<i32> {
    let mut list = vec![12, 13, 61, 62, 63, 67, 68, 69, 70, 72];
    if u.downed_goblins {
        list.push(64);
    }
    if u.downed_frost {
        list.push(66);
    }
    if u.downed_pirates {
        list.push(65);
    }
    if u.downed_martians {
        list.push(71);
    }
    list
}

fn bosses(u: &EmoteUnlocks) -> Vec<i32> {
    let mut list = Vec::new();
    if u.downed_boss1 {
        list.push(39);
    }
    if u.downed_boss2 {
        list.push(40);
        list.push(41);
    }
    if u.downed_slime_king {
        list.push(51);
    }
    if u.downed_deerclops {
        list.push(150);
    }
    if u.downed_queen_bee {
        list.push(42);
    }
    if u.downed_boss3 {
        list.push(43);
    }
    if u.hard_mode {
        list.push(44);
    }
    if u.downed_queen_slime {
        list.push(144);
    }
    if u.downed_mech1 {
        list.push(45);
    }
    if u.downed_mech3 {
        list.push(46);
    }
    if u.downed_mech2 {
        list.push(47);
    }
    if u.downed_plant {
        list.push(48);
    }
    if u.downed_golem {
        list.push(49);
    }
    if u.downed_fishron {
        list.push(50);
    }
    if u.downed_empress {
        list.push(143);
    }
    if u.downed_ancient_cultist {
        list.push(52);
    }
    if u.downed_moonlord {
        list.push(53);
    }
    if u.downed_halloween_tree {
        list.push(54);
    }
    if u.downed_halloween_king {
        list.push(55);
    }
    if u.downed_christmas_tree {
        list.push(56);
    }
    if u.downed_christmas_ice_queen {
        list.push(57);
    }
    if u.downed_christmas_santank {
        list.push(58);
    }
    if u.downed_pirates {
        list.push(59);
    }
    if u.downed_martians {
        list.push(60);
    }
    if u.dd2_invasion_any_difficulty {
        list.push(133);
    }
    list
}

/// `EmoteBubble.EMOTE_SHEET_VERTICAL_FRAMES = 2 + (EmoteID.Count - 1) / 4`.
pub fn sheet_vertical_frames() -> i32 {
    2 + (emote_id::COUNT - 1) / 4
}

/// `Texture2D.Frame(8, vFrames, x, y)` on a sheet of the given size: integer division of the size, then the cell.
pub fn sheet_frame(sheet: [i32; 2], x: i32, y: i32) -> Rect {
    let w = sheet[0] / SHEET_COLUMNS;
    let h = sheet[1] / sheet_vertical_frames();
    Rect { x: w * x, y: h * y, width: w, height: h }
}

/// The source cell of an emote button: the background (`value`, the second column) and the frame of the two-frame cycle.
/// `EmoteButton.GetFrame`: x = `(id % 4) * 2 + (counter >= 10)`, y = `id / 4 + 1`.
pub fn emote_frame(sheet: [i32; 2], emote: i32, frame_counter: i32) -> Rect {
    let x = (emote % 4) * 2 + if frame_counter >= FRAME_SWAP { 1 } else { 0 };
    sheet_frame(sheet, x, emote / 4 + 1)
}

/// The background cell (`value`): the same row, column 1 (`X = Width / 8`, `Y = 0`).
pub fn emote_background(sheet: [i32; 2], emote: i32, frame_counter: i32) -> Rect {
    let f = emote_frame(sheet, emote, frame_counter);
    Rect { x: sheet[0] / SHEET_COLUMNS, y: 0, width: f.width, height: f.height }
}

/// The hover text: `"/" + Language.GetTextValue("EmojiName." + name)`. The caller's lookup gives the localized value of a key.
/// An unknown id has no name, so the key is `EmojiName.` (vanilla's `GetName` returns null, which concatenates as empty).
pub fn hover_key(emote: i32) -> String {
    format!("EmojiName.{}", emote_id::name_of(emote).unwrap_or(""))
}

/// The hover text for an emote with the caller's lookup.
pub fn hover_text(emote: i32, lookup: &dyn Fn(&str) -> String) -> String {
    format!("/{}", lookup(&hover_key(emote)))
}

/// The element ids of the menu, built once by [`build`].
#[derive(Clone, Debug, PartialEq)]
pub struct EmoteMenuNodes {
    pub outer: NodeId,
    pub panel: NodeId,
    pub list: NodeId,
    pub scrollbar: NodeId,
    pub back: NodeId,
    /// One item per group, in order, with its title key.
    pub groups: Vec<NodeId>,
    pub group_keys: Vec<&'static str>,
    /// One element per emote, in group order: its node, its id, and the group it is in.
    pub emotes: Vec<(NodeId, i32, usize)>,
    /// Vanilla's `_isScrollbarAttached`.
    pub scrollbar_attached: bool,
}

/// Client-kept UI state: the back button's colours (its `UITextPanel` background and border, as the hover sets them), its
/// hover, and each emote button's frame counter and hover. One entry per [`EmoteMenuNodes::emotes`] item.
#[derive(Clone, Debug, PartialEq)]
pub struct EmoteMenuState {
    pub back_bg: Rgba,
    pub back_border: Rgba,
    pub back_hovered: bool,
    pub buttons: Vec<EmoteButtonState>,
}

/// `EmoteButton`'s state: the frame counter (the two-frame cycle) and the hover.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmoteButtonState {
    pub frame_counter: i32,
    pub hovered: bool,
}

/// The out events of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmoteMenuOut {
    /// The emote pick: the input of the emote-pick command kind (decision 129). Not performed here.
    PickEmote { id: i32 },
    /// `IngameFancyUI.Close()`.
    CloseFancyUi,
    /// `Main.menuMode = value` (the back button sets 0).
    SetMenuMode(i32),
    /// `SoundEngine.PlaySound(id)`.
    Sound(u32),
}

/// The draw record of one group: its title key, its rectangle and the separator colour.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupDraw {
    pub title_key: &'static str,
    pub rect: Rect,
    /// The title's container rectangle (the title text is laid out inside it, `VAlign` 1).
    pub container: Rect,
    /// `Color.Lerp(White, new Color(63, 65, 151, 255), 0.85f) * 0.9f`.
    pub separator: Rgba,
}

/// The draw record of one emote button (`EmoteButton.DrawSelf`).
#[derive(Clone, Debug, PartialEq)]
pub struct EmoteButtonDraw {
    pub emote: i32,
    /// The draw position (the centre of the element) and the origin (half the frame size).
    pub pos: [f32; 2],
    pub origin: [f32; 2],
    /// The background cell and the frame cell (both drawn at `pos`).
    pub background: Rect,
    pub frame: Rect,
    /// The border at `pos - (2, 2)`: black, or [`OUR_FAVORITE`] while hovered.
    pub border_color: Rgba,
    pub border_pos: [f32; 2],
    /// The hover text key (the caller localizes it with [`hover_text`]), while hovered.
    pub hover_key: Option<String>,
}

/// The draw record of the back button (`UITextPanel`).
#[derive(Clone, Debug, PartialEq)]
pub struct BackDraw {
    pub rect: Rect,
    pub bg: Rgba,
    pub border: Rgba,
    pub text_key: &'static str,
    pub text_scale: f32,
}

/// The draw record of the whole menu.
#[derive(Clone, Debug, PartialEq)]
pub struct EmoteMenuDraw {
    pub panel: Rect,
    pub panel_bg: Rgba,
    pub panel_border: Rgba,
    pub groups: Vec<GroupDraw>,
    pub emotes: Vec<EmoteButtonDraw>,
    pub back: BackDraw,
    pub scrollbar_attached: bool,
}

/// `InitializePage` and `OnActivate`: builds the menu under `parent`, then sets the top offset for `game_menu`. The scrollbar
/// is not attached yet (vanilla appends it in `Recalculate` when it can scroll); the host runs [`sync_scrollbar`] and
/// `tree.recalculate` after this.
pub fn build(tree: &mut ElementTree, assets: &Assets, parent: NodeId, groups: &[EmoteGroup], sheet: [i32; 2], game_menu: bool) -> (EmoteMenuNodes, EmoteMenuState) {
    let outer = tree.new_element("EmotesOuter", KIND_ELEMENT);
    {
        let e = tree.get_mut(outer);
        e.width = SD::from_pixels(590.0);
        e.top = SD::from_pixels(220.0);
        e.height = SD::new(-220.0, 1.0);
        e.h_align = 0.5;
    }
    tree.append(parent, outer);

    let panel = tree.new_element("EmotesPanel", KIND_ELEMENT);
    {
        let e = tree.get_mut(panel);
        e.width = SD::from_percent(1.0);
        e.height = SD::new(-110.0, 1.0);
    }
    tree.set_padding(panel, 0.0);
    tree.append(outer, panel);

    let list_node = list::new_list(tree, "EmotesList");
    {
        let e = tree.get_mut(list_node);
        e.width = SD::new(-25.0, 1.0);
        e.height = SD::new(-50.0, 1.0);
        e.top = SD::from_pixels(50.0);
        e.h_align = 0.5;
    }
    list::configure(tree, list_node, 14.0, false);
    tree.append(panel, list_node);

    let scrollbar = widgets::new_scrollbar(tree, assets, false);
    if let Widget::Scrollbar(s) = &mut tree.get_mut(scrollbar).widget {
        s.set_view(100.0, 1000.0);
    }
    {
        let e = tree.get_mut(scrollbar);
        e.height = SD::new(-20.0, 1.0);
        e.h_align = 1.0;
        e.v_align = 1.0;
        e.top = SD::from_pixels(-5.0);
    }
    list::set_scrollbar(tree, list_node, scrollbar);

    let back = tree.new_element("EmotesBack", KIND_ELEMENT);
    {
        let e = tree.get_mut(back);
        e.width = SD::new(-10.0, 0.5);
        e.height = SD::from_pixels(50.0);
        e.v_align = 1.0;
        e.h_align = 0.5;
        e.top = SD::from_pixels(-45.0);
    }
    tree.append(outer, back);

    let mut group_nodes = Vec::new();
    let mut group_keys = Vec::new();
    let mut emotes = Vec::new();
    for (g, group) in groups.iter().enumerate() {
        let rows = (group.ids.len() as i32 + PER_ROW - 1) / PER_ROW;
        let item = tree.new_element("EmotesGroupListItem", KIND_ELEMENT);
        {
            let e = tree.get_mut(item);
            e.height = SD::from_pixels(TITLE_HEIGHT + ROW_HEIGHT * rows as f32);
            e.width = SD::from_percent(1.0);
        }
        tree.set_padding(item, 0.0);
        let container = tree.new_element("EmotesGroupTitle", KIND_ELEMENT);
        {
            let e = tree.get_mut(container);
            e.height = SD::from_pixels(TITLE_HEIGHT);
            e.width = SD::new(-20.0, 1.0);
            e.h_align = 0.5;
        }
        tree.set_padding(container, 0.0);
        tree.append(item, container);
        for (i, &id) in group.ids.iter().enumerate() {
            let i = i as i32;
            let row = i / PER_ROW;
            let col = i % PER_ROW;
            let b = tree.new_element("EmoteButton", KIND_ELEMENT);
            let f = emote_frame(sheet, id, 0);
            {
                let e = tree.get_mut(b);
                e.width = SD::from_pixels(f.width as f32);
                e.height = SD::from_pixels(f.height as f32);
                e.h_align = 0.0;
                e.v_align = 0.0;
                e.top = SD::from_pixels(TITLE_HEIGHT + row as f32 * ROW_HEIGHT + ROW_TOP_PAD);
                e.left = SD::from_pixels(col as f32 * ROW_HEIGHT + COL_LEFT_PAD);
            }
            tree.append(item, b);
            emotes.push((b, id, g));
        }
        list::add(tree, list_node, item);
        group_nodes.push(item);
        group_keys.push(group.title_key);
    }

    let nodes = EmoteMenuNodes { outer, panel, list: list_node, scrollbar, back, groups: group_nodes, group_keys, emotes, scrollbar_attached: false };
    on_activate(tree, &nodes, game_menu);
    let state = fresh_state(&nodes);
    (nodes, state)
}

/// `UIUserInterface` back button background before any hover: `UITextPanel` is a `UIPanel` with `new Color(63, 82, 151) * 0.7f`.
const INVENTORY_DEFAULT_BACK: Rgba = [63, 82, 151, 255];

/// `OnActivate`: the outer top and height depend on `Main.gameMenu` (220 in the menu, 120 in game).
pub fn on_activate(tree: &mut ElementTree, nodes: &EmoteMenuNodes, game_menu: bool) {
    let offset = if game_menu { 220.0 } else { 120.0 };
    let e = tree.get_mut(nodes.outer);
    e.top = SD::from_pixels(offset);
    e.height = SD::new(-offset, 1.0);
}

/// `Recalculate`'s scrollbar rule: when the bar can scroll and is not attached, it is appended to the panel and the list is
/// 25 percent narrower; when it is attached and cannot scroll, it is removed and the list takes the full width.
pub fn sync_scrollbar(tree: &mut ElementTree, nodes: &mut EmoteMenuNodes) {
    let can = match &tree.get(nodes.scrollbar).widget {
        Widget::Scrollbar(s) => s.can_scroll(),
        _ => false,
    };
    if nodes.scrollbar_attached && !can {
        tree.remove_child(nodes.panel, nodes.scrollbar);
        nodes.scrollbar_attached = false;
        tree.get_mut(nodes.list).width = SD::new(0.0, 1.0);
    } else if !nodes.scrollbar_attached && can {
        tree.append(nodes.panel, nodes.scrollbar);
        nodes.scrollbar_attached = true;
        tree.get_mut(nodes.list).width = SD::new(-25.0, 1.0);
    }
}

/// `EmoteButton.Update`: the frame counter goes up and wraps at 20.
pub fn update_button(b: &mut EmoteButtonState) {
    b.frame_counter += 1;
    if b.frame_counter >= FRAME_CYCLE {
        b.frame_counter = 0;
    }
}

/// `EmoteButton.MouseOver`: the hover on, and the sound 12.
pub fn button_mouse_over(b: &mut EmoteButtonState) -> Vec<EmoteMenuOut> {
    b.hovered = true;
    vec![EmoteMenuOut::Sound(SOUND_UI_HOVER)]
}

/// `EmoteButton.MouseOut`.
pub fn button_mouse_out(b: &mut EmoteButtonState) {
    b.hovered = false;
}

/// `EmoteButton.LeftClick`: the pick, then the close.
pub fn button_left_click(emote: i32) -> Vec<EmoteMenuOut> {
    vec![EmoteMenuOut::PickEmote { id: emote }, EmoteMenuOut::CloseFancyUi]
}

/// `FadedMouseOver` of the back button: the sound 12, the background `new Color(73, 94, 171)` and the favourite border.
pub fn back_mouse_over(state: &mut EmoteMenuState) -> Vec<EmoteMenuOut> {
    state.back_hovered = true;
    state.back_bg = [73, 94, 171, 255];
    state.back_border = OUR_FAVORITE;
    vec![EmoteMenuOut::Sound(SOUND_UI_HOVER)]
}

/// `FadedMouseOut` of the back button: `new Color(63, 82, 151) * 0.8f` and the black border.
pub fn back_mouse_out(state: &mut EmoteMenuState) {
    state.back_hovered = false;
    state.back_bg = scale_color(INVENTORY_DEFAULT_BACK, 0.8);
    state.back_border = [0, 0, 0, 255];
}

/// `GoBackClick`: `Main.menuMode = 0` and `IngameFancyUI.Close()`.
pub fn back_left_click() -> Vec<EmoteMenuOut> {
    vec![EmoteMenuOut::SetMenuMode(0), EmoteMenuOut::CloseFancyUi]
}

/// The draw of the whole menu (`base.Draw`): the panel, the groups in order with their emote buttons, and the back button.
/// The element rectangles are the tree's (the caller has run `recalculate`). Hover sounds are out events of the mouse
/// handlers, not of the draw.
pub fn draw(tree: &ElementTree, nodes: &EmoteMenuNodes, state: &EmoteMenuState, sheet: [i32; 2]) -> EmoteMenuDraw {
    let panel = tree.dimensions(nodes.panel).to_rectangle();
    let groups = nodes
        .groups
        .iter()
        .enumerate()
        .map(|(g, &item)| {
            let title_key = nodes.group_keys[g];
            let container = tree.dimensions(tree.get(item).children()[0]).to_rectangle();
            GroupDraw {
                title_key,
                rect: tree.dimensions(item).to_rectangle(),
                container,
                separator: scale_color(lerp_color([255, 255, 255, 255], [63, 65, 151, 255], 0.85), 0.9),
            }
        })
        .collect();
    let emotes = nodes
        .emotes
        .iter()
        .zip(state.buttons.iter())
        .map(|(&(node, id, _), b)| {
            let d = tree.dimensions(node);
            let pos = [d.x + d.width / 2.0, d.y + d.height / 2.0];
            let frame = emote_frame(sheet, id, b.frame_counter);
            let origin = [frame.width as f32 / 2.0, frame.height as f32 / 2.0];
            EmoteButtonDraw {
                emote: id,
                pos,
                origin,
                background: emote_background(sheet, id, b.frame_counter),
                frame,
                border_color: if b.hovered { OUR_FAVORITE } else { [0, 0, 0, 255] },
                border_pos: [pos[0] - 2.0, pos[1] - 2.0],
                hover_key: if b.hovered { Some(hover_key(id)) } else { None },
            }
        })
        .collect();
    EmoteMenuDraw {
        panel,
        panel_bg: scale_color(PANEL_BG, 0.8),
        panel_border: [0, 0, 0, 255],
        groups,
        emotes,
        back: BackDraw {
            rect: tree.dimensions(nodes.back).to_rectangle(),
            bg: state.back_bg,
            border: state.back_border,
            text_key: "UI.Back",
            text_scale: BACK_TEXT_SCALE,
        },
        scrollbar_attached: nodes.scrollbar_attached,
    }
}

/// The state a fresh menu starts with (no hovers, counters at 0), sized for `nodes`.
pub fn fresh_state(nodes: &EmoteMenuNodes) -> EmoteMenuState {
    EmoteMenuState {
        back_bg: scale_color(INVENTORY_DEFAULT_BACK, 0.7),
        back_border: [0, 0, 0, 255],
        back_hovered: false,
        buttons: vec![EmoteButtonState::default(); nodes.emotes.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add("Images/UI/Scrollbar", 20, 100);
        a.add("Images/UI/ScrollbarInner", 20, 20);
        a
    }

    const SHEET: [i32; 2] = [800, 1950];

    fn lookup(key: &str) -> String {
        format!("<{key}>")
    }

    fn screen(game_menu: bool, groups: &[EmoteGroup]) -> (ElementTree, EmoteMenuNodes, EmoteMenuState) {
        let mut tree = ElementTree::new([1280.0, 720.0], 1.0);
        let root = tree.new_state("EmotesRoot");
        let (nodes, state) = build(&mut tree, &assets(), root, groups, SHEET, game_menu);
        tree.recalculate(root);
        (tree, nodes, state)
    }

    #[test]
    fn the_group_lists_are_vanilla_in_order_and_empty_groups_are_skipped() {
        let none = emote_groups(&EmoteUnlocks::default());
        let titles: Vec<&str> = none.iter().map(|g| g.title_key).collect();
        assert_eq!(
            titles,
            vec![
                "UI.EmoteCategoryGeneral",
                "UI.EmoteCategoryRPS",
                "UI.EmoteCategoryItems",
                "UI.EmoteCategoryBiomesAndEvents",
                "UI.EmoteCategoryTownNPCs",
                "UI.EmoteCategoryCritters",
            ]
        );
        assert_eq!(none[0].ids.len(), 29);
        assert_eq!(none[1].ids, vec![36, 37, 38, 33, 34, 35]);
        assert_eq!(none[5].ids.len(), 10);
        let all = emote_groups(&EmoteUnlocks { downed_boss1: true, downed_martians: true, hard_mode: true, ..Default::default() });
        assert_eq!(all.last().unwrap().title_key, "UI.EmoteCategoryBosses");
        assert_eq!(all.last().unwrap().ids, vec![39, 44, 60]);
        assert_eq!(all[5].ids.len(), 11);
    }

    #[test]
    fn the_critter_and_boss_lists_follow_the_world_flags() {
        let u = EmoteUnlocks { downed_goblins: true, downed_frost: true, downed_pirates: true, downed_martians: true, ..Default::default() };
        let critters = &emote_groups(&u)[5].ids;
        assert_eq!(&critters[10..], &[64, 66, 65, 71]);
        let bosses = emote_groups(&EmoteUnlocks { downed_pirates: true, downed_martians: true, dd2_invasion_any_difficulty: true, ..Default::default() });
        assert_eq!(bosses.last().unwrap().ids, vec![59, 60, 133]);
    }

    #[test]
    fn the_sheet_frames_and_the_two_frame_cycle_match_vanilla() {
        assert_eq!(sheet_vertical_frames(), 39);
        assert_eq!(sheet_frame(SHEET, 0, 1), Rect { x: 0, y: 50, width: 100, height: 50 });
        // Emote 9: x = (9 % 4) * 2 = 2, y = 9 / 4 + 1 = 3; the second frame adds one column from counter 10.
        assert_eq!(emote_frame(SHEET, 9, 0), Rect { x: 200, y: 150, width: 100, height: 50 });
        assert_eq!(emote_frame(SHEET, 9, 10), Rect { x: 300, y: 150, width: 100, height: 50 });
        assert_eq!(emote_background(SHEET, 9, 0), Rect { x: 100, y: 0, width: 100, height: 50 });
        let mut b = EmoteButtonState { frame_counter: 19, hovered: false };
        update_button(&mut b);
        assert_eq!(b.frame_counter, 0);
    }

    #[test]
    fn a_group_has_fourteen_per_row_and_the_title_height_plus_rows() {
        let groups = emote_groups(&EmoteUnlocks::default());
        let (tree, nodes, _) = screen(false, &groups);
        // General: 29 emotes make 3 rows at 14 per row: 30 + 36 * 3.
        assert_eq!(tree.dimensions(nodes.groups[0]).height, 138.0);
        // RPS: 6 emotes make 1 row.
        assert_eq!(tree.dimensions(nodes.groups[1]).height, 66.0);
        // The 15th emote of General starts the second row at x = 0 + 16, y = 30 + 36 + 6.
        let (node, id, g) = nodes.emotes[14];
        assert_eq!((id, g), (nodes.emotes[14].1, 0));
        let d = tree.dimensions(node);
        let item = tree.dimensions(nodes.groups[0]);
        assert_eq!(d.x - item.x, 16.0);
        assert_eq!(d.y - item.y, 30.0 + 36.0 + 6.0);
    }

    #[test]
    fn the_outer_offset_follows_game_menu() {
        let groups = emote_groups(&EmoteUnlocks::default());
        let (tree, nodes, _) = screen(true, &groups);
        assert_eq!(tree.dimensions(nodes.outer).y, 220.0);
        let (tree2, nodes2, _) = screen(false, &groups);
        assert_eq!(tree2.dimensions(nodes2.outer).y, 120.0);
        assert_eq!(tree2.dimensions(nodes2.outer).width, 590.0);
    }

    #[test]
    fn the_scrollbar_attaches_when_the_list_overflows_and_stays_off_when_it_fits() {
        let groups = emote_groups(&EmoteUnlocks { downed_boss1: true, hard_mode: true, downed_moonlord: true, ..Default::default() });
        let (mut tree, mut nodes, _) = screen(false, &groups);
        assert!(!nodes.scrollbar_attached);
        sync_scrollbar(&mut tree, &mut nodes);
        assert!(nodes.scrollbar_attached, "the seven groups overflow the list");
        assert_eq!(tree.get(nodes.panel).children().last(), Some(&nodes.scrollbar));
        assert_eq!(tree.get(nodes.list).width, SD::new(-25.0, 1.0));
        // A list of one short group does not scroll: the bar stays off and the list keeps its constructor width.
        let short = vec![EmoteGroup { title_key: "UI.EmoteCategoryRPS", ids: vec![36] }];
        let (mut tree2, mut nodes2, _) = screen(false, &short);
        sync_scrollbar(&mut tree2, &mut nodes2);
        assert!(!nodes2.scrollbar_attached);
        assert_eq!(tree2.get(nodes2.list).width, SD::new(-25.0, 1.0));
    }

    #[test]
    fn the_pick_and_the_back_click_are_out_events_and_the_hovers_play_the_sound() {
        assert_eq!(button_left_click(9), vec![EmoteMenuOut::PickEmote { id: 9 }, EmoteMenuOut::CloseFancyUi]);
        assert_eq!(back_left_click(), vec![EmoteMenuOut::SetMenuMode(0), EmoteMenuOut::CloseFancyUi]);
        let mut b = EmoteButtonState::default();
        assert_eq!(button_mouse_over(&mut b), vec![EmoteMenuOut::Sound(12)]);
        assert!(b.hovered);
        button_mouse_out(&mut b);
        assert!(!b.hovered);
    }

    #[test]
    fn the_back_button_colours_follow_the_hover() {
        let groups = emote_groups(&EmoteUnlocks::default());
        let (tree, nodes, mut state) = screen(false, &groups);
        assert_eq!(state.back_bg, [44, 57, 105, 178]);
        assert_eq!(back_mouse_over(&mut state), vec![EmoteMenuOut::Sound(12)]);
        assert_eq!((state.back_bg, state.back_border), ([73, 94, 171, 255], OUR_FAVORITE));
        back_mouse_out(&mut state);
        assert_eq!((state.back_bg, state.back_border), ([50, 65, 120, 204], [0, 0, 0, 255]));
        let d = draw(&tree, &nodes, &state, SHEET);
        assert_eq!(d.back.text_key, "UI.Back");
        assert_eq!(d.back.text_scale, 0.7);
        assert_eq!(d.panel_bg, [26, 34, 63, 204]);
    }

    #[test]
    fn the_draw_records_the_hovered_emote_with_its_hover_key_and_the_separator() {
        let groups = emote_groups(&EmoteUnlocks::default());
        let (tree, nodes, mut state) = screen(false, &groups);
        button_mouse_over(&mut state.buttons[3]);
        let d = draw(&tree, &nodes, &state, SHEET);
        assert_eq!(d.groups.len(), 6);
        assert_eq!(d.groups[0].separator, [81, 83, 149, 229]);
        assert_eq!(d.emotes.len(), groups.iter().map(|g| g.ids.len()).sum::<usize>());
        let hovered = &d.emotes[3];
        assert_eq!(hovered.border_color, OUR_FAVORITE);
        assert_eq!(hovered.hover_key.as_deref(), Some(format!("EmojiName.{}", emote_id::name_of(3).unwrap()).as_str()));
        assert_eq!(hover_text(3, &lookup), format!("/<EmojiName.{}>", emote_id::name_of(3).unwrap()));
        assert!(d.emotes[0].hover_key.is_none());
        assert_eq!(d.emotes[0].border_color, [0, 0, 0, 255]);
        assert_eq!(d.emotes[0].border_pos, [d.emotes[0].pos[0] - 2.0, d.emotes[0].pos[1] - 2.0]);
    }
}
