//! The bestiary info page (plan 70, 8g6c): `UIBestiaryEntryInfoPage` (`GameContent/UI/Elements/UIBestiaryEntryInfoPage.cs`, 202
//! lines), `UIBestiaryInfoItemLine` (171), `UIBestiaryInfoLine<T>` (100) and `ExtraBestiaryInfoPageInformation` (8). The
//! column is the info panel of `bestiary_screen.rs` (8g6a); its rows are built here.
//!
//! The info elements of an entry (`IBestiaryInfoElement`: the name plate, the portrait, the flavour text, the stats, the kill
//! counter, the item lists) are NOT ported: their `ProvideUIElement` results come from the caller as [`InfoElementIn`] (the
//! host's input, decision 129; the kill counts and the unlock state of the entry are the caller's). This page only groups,
//! orders and lays out the rows the caller gives (the vanilla order of `AddInfoToList`). A row the caller builds itself (the
//! portrait, the flavour text, the stats) is an [`InfoRowIn::Caller`] of a given height: its drawing is the caller's.
//!
//! Gaps: the item icon is the caller's item texture drawn at 32 by 32 (`UIItemIcon` calls `ItemSlot.DrawItemIcon`, whose
//! rules are the slot port's, not used here); the hover of an item line is an out event (`BestiaryOut::HoverItem`), the item
//! tooltip being the host's (`Main.HoverItem`); the gamepad is not ported (decision 127).

use trs_render::ui::{UiBatch, UiError};

use crate::bestiary_grid::UnlockState;
use crate::bestiary_rows::{self as rows, HoverTip, StatsRow};
use crate::bestiary_options::{self as opt, Rgba};
use crate::bestiary_screen::{listen, set_panel_colors, show_search, BestiaryScreen};
use crate::bestiary_screen_flow::BestiaryOut;
use crate::draw::Assets;
use crate::input::MouseKind;
use crate::list;
use crate::style::{CalculatedStyle, StyleDimension as SD};
use crate::text;
use crate::textdraw::{TextFonts, TextInput};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::widgets::{self, Widget};
use std::rc::Rc;

/// `UIBestiaryEntryInfoPage`'s background (`new Color(73, 94, 171)`) and border (`new Color(89, 116, 213, 255)`).
pub const INFO_BG: Rgba = [73, 94, 171, 255];
pub const INFO_BORDER: Rgba = [89, 116, 213, 255];
/// `Colors.FancyUIFatButtonMouseOver` (`= Main.OurFavoriteColor`, `Main.cs` 886).
pub const FANCY_MOUSE_OVER: Rgba = [255, 231, 69, 255];

/// `BestiaryInfoCategory` (the order of the enum: the groups are added in this order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InfoCategory {
    Nameplate,
    Portrait,
    FlavorText,
    Stats,
    ItemsFromCatchingNPC,
    ItemsFromDrops,
    Misc,
}

/// The fields of `BestiaryUnlockProgressReport` that the info page is given (the kill counter and the other element rows read
/// the same report on the caller's side). `CompletionPercent` is `CompletionAmountTotal / EntriesTotal`, or 1 when empty.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProgressReportIn {
    pub entries_total: i32,
    pub completion_amount_total: f32,
}

/// `ExtraBestiaryInfoPageInformation`: the extra input of `FillInfoForEntry` (the progress report of the screen).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExtraBestiaryInfoPageInformation {
    pub progress: ProgressReportIn,
}

/// One row, as the caller's `ProvideUIElement` gives it.
#[derive(Clone, Debug, PartialEq)]
pub enum InfoRowIn {
    /// `UIBestiaryInfoLine<T>`: `text` is the row's `ToString()` (a localized text, resolved by the caller), `text_scale` its
    /// scale (1 by default).
    Line { text: String, text_scale: f32 },
    /// `UIBestiaryInfoItemLine(DropRateInfo, BestiaryUICollectionInfo, textScale)`: the drop's item id and its icon texture
    /// (the caller's), the stack range and the drop rate (`DropRateInfo`), the drop conditions' descriptions (`None` when the
    /// list of conditions is null; a `None` entry is a null condition), and the text scale. The unlock state is the entry's.
    ItemLine {
        item_id: i32,
        item_texture: String,
        stack_min: i32,
        stack_max: i32,
        drop_rate: f32,
        conditions: Option<Vec<Option<String>>>,
        text_scale: f32,
    },
    /// A row the caller builds (the portrait): its height, and the caller draws it.
    Caller { min_height: f32 },
    /// `NamePlateInfoElement`: the entry's name (`???` is decided from the unlock state here).
    NamePlate { name: String },
    /// `NPCStatsReportInfoElement` (round 4).
    Stats(StatsRow),
    /// `FlavorTextBestiaryInfoElement`: the resolved flavour text.
    Flavor { text: String },
    /// `FilterProviderInfoElement`'s panel: the resolved name and the `Icon_Tags_Shadow` frame (x, y).
    Spawn { name: String, frame: [i32; 2] },
    /// `NPCKillCounterInfoElement`: the kill count and the `BestiaryInfo.Slain` hover text.
    KillCounter { count: i32, hover: String },
}

/// One element of an entry's `Info` as the caller gives it: its group, its `IBestiaryPrioritizedElement.OrderPriority` (0 when
/// the element is not prioritized) and its row (`None` when `ProvideUIElement` returns null).
#[derive(Clone, Debug, PartialEq)]
pub struct InfoElementIn {
    pub category: InfoCategory,
    pub priority: f32,
    pub row: Option<InfoRowIn>,
}

/// One step of `AddInfoToList`: a row (by its index in the entry's elements), or a separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Row(usize),
    Separator,
}

/// `AddInfoToList`'s order: the groups by category (a stable sort, as `GroupBy` then `OrderBy` keep the entry's order inside a
/// group), each group's elements by descending priority (`OrderByDescending`, stable), and a separator after each group that
/// added a row. The last separator is removed (`_list.Remove(item)`), so it is not in the result.
pub fn plan(elements: &[InfoElementIn]) -> Vec<Step> {
    let mut order: Vec<usize> = (0..elements.len()).collect();
    order.sort_by_key(|&i| elements[i].category);
    let mut steps = Vec::new();
    let mut start = 0;
    while start < order.len() {
        let category = elements[order[start]].category;
        let end = start + order[start..].iter().take_while(|&&i| elements[i].category == category).count();
        let mut group: Vec<usize> = order[start..end].to_vec();
        group.sort_by(|&a, &b| elements[b].priority.partial_cmp(&elements[a].priority).unwrap_or(std::cmp::Ordering::Equal));
        let mut added = false;
        for i in group {
            if elements[i].row.is_some() {
                steps.push(Step::Row(i));
                added = true;
            }
        }
        if added {
            steps.push(Step::Separator);
        }
        start = end;
    }
    if let Some(p) = steps.iter().rposition(|s| *s == Step::Separator) {
        steps.remove(p);
    }
    steps
}

/// `UIBestiaryInfoItemLine.GetDropInfo`: the stack range text and the drop rate text. The rate is `P` (or `P4` below 0.1 percent),
/// `100%` for a rate of 1; a locked rate (not `CanShowDropsWithDropRates`) reads `???` with no stack range.
pub fn drop_texts(stack_min: i32, stack_max: i32, drop_rate: f32, unlock: UnlockState) -> (String, String) {
    let stack_range = if stack_min != stack_max {
        format!(" ({stack_min}-{stack_max})")
    } else if stack_min == 1 {
        String::new()
    } else {
        format!(" ({stack_min})")
    };
    let digits = if (drop_rate as f64) < 0.001 { 4 } else { 2 };
    let rate = if drop_rate != 1.0 { pretty_percent(drop_rate, digits) } else { "100%".to_string() };
    if unlock != UnlockState::CanShowDropsWithDropRates {
        (String::new(), "???".to_string())
    } else {
        (stack_range, rate)
    }
}

/// `Utils.PrettifyPercentDisplay(percent, "P<digits>")`: the invariant percent text with `digits` decimals, its trailing zeros,
/// the percent sign and the dot removed, then `%` (so a zero percent reads as `%`, as vanilla's result does).
pub fn pretty_percent(percent: f32, digits: usize) -> String {
    let p = format!("{:.*} %", digits, percent as f64 * 100.0);
    let t = p.trim_end_matches(['0', '%', ' ']);
    let t = t.trim_end_matches(['.', ' ']);
    let t = t.trim_start_matches(['0', ' ']);
    format!("{t}%")
}

/// `BestiaryNotes`: the non-blank condition descriptions joined by new lines (`SetBestiaryNotesOnItemCache`); a null list gives "".
pub fn bestiary_notes(conditions: &Option<Vec<Option<String>>>) -> String {
    let Some(list) = conditions else { return String::new() };
    let kept: Vec<&str> = list.iter().filter_map(|c| c.as_deref()).filter(|c| !c.trim().is_empty()).collect();
    kept.join("\n")
}

/// The draw of a `UIBestiaryInfoLine<T>`: the text as `DrawSelf` places it (centred, 2 times the scale up).
#[derive(Clone, Debug)]
pub struct InfoLine {
    pub fonts: Rc<TextFonts>,
    pub text: String,
    pub scale: f32,
    pub text_size: [f32; 2],
    pub color: Rgba,
}

/// `UIBestiaryInfoLine.DrawSelf`: the position is the inner rectangle's, lifted by `2 * scale` and centred by the text width.
pub fn line_text_position(inner: CalculatedStyle, text_size: [f32; 2], scale: f32) -> [f32; 2] {
    let mut pos = [inner.x, inner.y];
    pos[1] -= 2.0 * scale;
    pos[0] += (inner.width - text_size[0]) * 0.5;
    pos
}

/// Draws an info line in its inner rectangle.
pub fn draw_info_line(l: &InfoLine, inner: CalculatedStyle, input: &TextInput, batch: &mut UiBatch) -> Result<(), UiError> {
    let pos = line_text_position(inner, l.text_size, l.scale);
    text::draw_border_small(&l.fonts, &l.text, pos, l.color, l.scale, input, batch)
}

/// The item line's record for the hover (`DrawSelf`'s `Main.HoverItem` and the border, read by the screen).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemLineRec {
    pub node: NodeId,
    pub item_id: i32,
    pub notes: String,
    /// `_hideMouseOver`: the locked item line does not show its item's tooltip.
    pub hide_hover: bool,
}

/// The nodes of the info page's own parts (`_list`, `_scrollbar`, the border over everything).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InfoNodes {
    pub list: NodeId,
    pub scrollbar: NodeId,
    pub overlay: NodeId,
}

/// The client-kept state of the info page (UI only): the shown entry, the report it was filled with, and the item lines.
#[derive(Clone, Debug, Default)]
pub struct BestiaryInfoState {
    pub shown: Option<usize>,
    pub extra: ExtraBestiaryInfoPageInformation,
    pub item_lines: Vec<ItemLineRec>,
    /// The hover texts of the element rows (the stats' icons, the spawn panels, the kill counter).
    pub tips: Vec<HoverTip>,
}

/// The constructor of `UIBestiaryEntryInfoPage` on the info panel: the colours, the padding of 0, the list (its padding, the
/// manual order), the scroll bar (kept attached: `CheckScrollBar` forces `canScroll` to true, so the list is 20 pixels narrower)
/// and the border panel over everything.
pub fn build_info_page(tree: &mut ElementTree, assets: &Assets, panel: NodeId) -> InfoNodes {
    set_panel_colors(tree, panel, INFO_BG, INFO_BORDER);
    tree.set_padding(panel, 0.0);

    let list = list::new_list(tree, "UIList");
    {
        let e = tree.get_mut(list);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(0.0, 1.0);
        e.padding = [2.0, 4.0, 2.0, 4.0];
    }
    list::configure(tree, list, 4.0, true);
    tree.append(panel, list);

    let scrollbar = widgets::new_scrollbar(tree, assets, false);
    {
        let e = tree.get_mut(scrollbar);
        e.height = SD::new(-20.0, 1.0);
        e.h_align = 1.0;
        e.v_align = 0.5;
        e.left = SD::from_pixels(-6.0);
    }
    if let Widget::Scrollbar(s) = &mut tree.get_mut(scrollbar).widget {
        s.set_view(100.0, 1000.0);
    }
    list::set_scrollbar(tree, list, scrollbar);
    tree.append(panel, scrollbar);
    tree.get_mut(list).width = SD::new(-20.0, 1.0);

    // `AppendBorderOverEverything`: a transparent panel with the border, on top of the list and the bar.
    let overlay = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(overlay);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(0.0, 1.0);
        e.ignores_mouse = true;
    }
    set_panel_colors(tree, overlay, [0, 0, 0, 0], INFO_BORDER);
    tree.append(panel, overlay);
    InfoNodes { list, scrollbar, overlay }
}

/// `UIBestiaryInfoLine<T>`: a line with its min size (the text and the padding).
fn new_line(tree: &mut ElementTree, assets: &Assets, text: &str, scale: f32) -> NodeId {
    let fonts = assets.fonts();
    let text_size = text::measure_small(&fonts, text, scale);
    let l = InfoLine { fonts, text: text.to_string(), scale, text_size, color: [255; 4] };
    let id = widgets::new_widget(tree, "UIBestiaryInfoLine`1", Widget::InfoLine(l));
    let p = tree.get(id).padding;
    let e = tree.get_mut(id);
    e.min_width = SD::from_pixels(text_size[0] + p[0] + p[2]);
    e.min_height = SD::from_pixels(text_size[1] + p[1] + p[3]);
    id
}

/// `UIBestiaryInfoItemLine`: the panel with the item icon (or the locked icon) and the drop text, with the mouse over rule.
fn new_item_line(tree: &mut ElementTree, assets: &Assets, row: &InfoRowIn, unlock: UnlockState, items: &mut Vec<ItemLineRec>) -> NodeId {
    let InfoRowIn::ItemLine { item_id, item_texture, stack_min, stack_max, drop_rate, conditions, text_scale } = row else {
        unreachable!("new_item_line is called for item rows")
    };
    let node = widgets::new_panel(tree, assets, None);
    tree.set_padding(node, 0.0);
    {
        let e = tree.get_mut(node);
        e.padding[0] = 10.0;
        e.padding[2] = 10.0;
        e.width = SD::new(-14.0, 1.0);
        e.height = SD::from_pixels(32.0);
        e.left = SD::from_pixels(5.0);
    }
    if let Widget::Panel(p) = &mut tree.get_mut(node).widget {
        p.border_color = INFO_BORDER;
    }
    listen(tree, node, MouseKind::MouseOver);
    listen(tree, node, MouseKind::MouseOut);

    let notes = bestiary_notes(conditions);
    let hide_hover = unlock < UnlockState::CanShowDropsWithoutDropRates;
    if hide_hover {
        // The locked icon, in a 100 percent holder, centred, at 0.55 scale.
        let holder = tree.new_element("UIElement", KIND_ELEMENT);
        {
            let e = tree.get_mut(holder);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(0.0, 1.0);
            e.h_align = 0.5;
            e.v_align = 0.5;
        }
        tree.set_padding(holder, 0.0);
        let icon = widgets::new_image(tree, assets, "Images/UI/Bestiary/Icon_Locked");
        if let Widget::Image(i) = &mut tree.get_mut(icon).widget {
            i.image_scale = 0.55;
        }
        {
            let e = tree.get_mut(icon);
            e.h_align = 0.5;
            e.v_align = 0.5;
        }
        tree.append(holder, icon);
        tree.append(node, holder);
    } else {
        // `UIItemIcon`: 32 by 32, 4 pixels in, the caller's item texture fitted to the box (see the module's gaps).
        let icon = widgets::new_image(tree, assets, item_texture);
        if let Widget::Image(i) = &mut tree.get_mut(icon).widget {
            i.scale_to_fit = true;
        }
        {
            let e = tree.get_mut(icon);
            e.width = SD::from_pixels(32.0);
            e.height = SD::from_pixels(32.0);
            e.h_align = 0.0;
            e.left = SD::from_pixels(4.0);
            e.ignores_mouse = true;
        }
        tree.append(node, icon);
        let (stack, rate) = drop_texts(*stack_min, *stack_max, *drop_rate, unlock);
        let label = if stack.is_empty() { rate } else { format!("{stack} {rate}") };
        // `UITextPanel<string>(droprate, textScale)` with `DrawPanel = false`, right aligned, 4 pixels up.
        let drop = text::new_text_panel(tree, assets, &label, *text_scale, false);
        if let Widget::TextPanel(t) = &mut tree.get_mut(drop).widget {
            t.draw_panel = false;
        }
        {
            let e = tree.get_mut(drop);
            e.ignores_mouse = true;
            e.h_align = 1.0;
            e.top = SD::from_pixels(-4.0);
        }
        tree.append(node, drop);
    }
    items.push(ItemLineRec { node, item_id: *item_id, notes, hide_hover });
    node
}

/// The row of the caller's element: a line, an item line, or the caller's own element of its height.
fn build_row(tree: &mut ElementTree, assets: &Assets, row: &InfoRowIn, unlock: UnlockState, items: &mut Vec<ItemLineRec>, tips: &mut Vec<HoverTip>) -> NodeId {
    match row {
        InfoRowIn::Line { text, text_scale } => new_line(tree, assets, text, *text_scale),
        InfoRowIn::ItemLine { .. } => new_item_line(tree, assets, row, unlock, items),
        InfoRowIn::NamePlate { name } => rows::new_name_plate(tree, assets, name, unlock),
        InfoRowIn::Stats(r) => rows::new_stats(tree, assets, r, unlock, tips),
        InfoRowIn::Flavor { text } => rows::new_flavor(tree, assets, text),
        InfoRowIn::Spawn { name, frame } => rows::new_spawn(tree, assets, name, *frame, tips),
        InfoRowIn::KillCounter { count, hover } => rows::new_kill_counter(tree, assets, *count, hover, tips),
        InfoRowIn::Caller { min_height } => {
            let id = tree.new_element("CallerInfoElement", KIND_ELEMENT);
            let e = tree.get_mut(id);
            e.width = SD::new(0.0, 1.0);
            e.min_height = SD::from_pixels(*min_height);
            id
        }
    }
}

/// `UIHorizontalSeparator { Width 100 percent, Color = new Color(89, 116, 213) * 0.9f }`.
fn new_separator(tree: &mut ElementTree, assets: &Assets) -> NodeId {
    let id = widgets::new_horizontal_separator(tree, assets, true);
    tree.get_mut(id).width = SD::new(0.0, 1.0);
    if let Widget::HSeparator(s) = &mut tree.get_mut(id).widget {
        s.color = opt::scale_color(INFO_BORDER, 0.9);
    }
    id
}

impl BestiaryScreen {
    /// `SetInfoSource`-style input (decision 129): the info elements of each entry, in the entry's `Info` order.
    pub fn set_entry_info(&mut self, info: Vec<Vec<InfoElementIn>>) {
        self.entry_info = info;
    }

    /// `FillInfoForEntry(entry, extra)`: the list is cleared; with an entry, its rows are added in `AddInfoToList`'s order and the
    /// page is recalculated. `None` clears the page (`DeselectEntryButton`).
    pub(crate) fn fill_info(&mut self, entry: Option<usize>) {
        let (total, known) = self.unlock_progress();
        self.info.extra = ExtraBestiaryInfoPageInformation { progress: ProgressReportIn { entries_total: total as i32, completion_amount_total: known } };
        let list = self.info_nodes.list;
        let tree = &mut self.ui.tree;
        list::clear(tree, list);
        self.info.item_lines.clear();
        self.info.tips.clear();
        self.info.shown = entry;
        self.portrait = None;
        if let Some(e) = entry {
            let elements = self.entry_info.get(e).cloned().unwrap_or_default();
            let unlock = self.entries[e].unlock;
            let mut flavor = None;
            for step in plan(&elements) {
                let node = match step {
                    Step::Row(i) => {
                        let row = elements[i].row.as_ref().expect("plan keeps rows only");
                        let node = build_row(tree, &self.assets, row, unlock, &mut self.info.item_lines, &mut self.info.tips);
                        if matches!(row, InfoRowIn::Caller { .. }) {
                            self.portrait = Some(crate::bestiary_grid::portrait(tree, &self.assets, node, self.entries[e].unlocked_icon));
                        }
                        if matches!(row, InfoRowIn::Flavor { .. }) {
                            flavor = Some(node);
                        }
                        node
                    }
                    Step::Separator => new_separator(tree, &self.assets),
                };
                list::add(tree, list, node);
            }
            let info = self.nodes.info;
            tree.recalculate(info);
            // `AddDynamicResize`: the description wraps at the page's width, and its panel takes the text's height.
            if let Some(panel) = flavor {
                let text = tree.get(panel).children()[0];
                tree.get_mut(panel).height = SD::from_pixels(tree.get(text).min_height.pixels);
                tree.recalculate(info);
            }
        }
    }

    /// The texture names the shown entry's rows draw from the dynamic set (the item icons; the kill counter's tombstone), so the
    /// client can request them: the page is built once, so a texture that arrives later needs [`BestiaryScreen::refresh_info_assets`].
    pub fn info_textures(&self) -> Vec<String> {
        let Some(e) = self.info.shown else { return Vec::new() };
        let mut out = Vec::new();
        for el in self.entry_info.get(e).into_iter().flatten() {
            match &el.row {
                Some(InfoRowIn::ItemLine { item_texture, .. }) => out.push(item_texture.clone()),
                Some(InfoRowIn::KillCounter { .. }) => out.push(format!("Images/Item_{}", rows::KILL_COUNTER_ITEM)),
                _ => {}
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Whether the page's own copy of the assets has no loaded texture of this name.
    pub fn assets_lack(&self, name: &str) -> bool {
        self.assets.find(name).is_none_or(|t| t.size[0] == 0)
    }

    /// Replaces the page's assets (the client's set, with the textures that arrived) and builds the shown entry's rows again.
    pub fn refresh_info_assets(&mut self, assets: Assets) {
        self.assets = assets;
        if let Some(e) = self.info.shown {
            self.fill_info(Some(e));
        }
    }

    /// `Click_SelectEntryButton`'s info part: the page shows the entry (the previous one is cleared first).
    pub(crate) fn select_info(&mut self, entry: usize) {
        self.fill_info(None);
        self.fill_info(Some(entry));
    }

    /// The item lines' hover: the tooltip of a hovered item line (`DrawSelf` with `_hideMouseOver` false), as an out event.
    pub(crate) fn hovered_items(&self, out: &mut Vec<BestiaryOut>) {
        for rec in &self.info.item_lines {
            if !rec.hide_hover && self.ui.tree.get(rec.node).is_mouse_hovering {
                out.push(BestiaryOut::HoverItem { item_id: rec.item_id, notes: rec.notes.clone() });
            }
        }
        for tip in &self.info.tips {
            if self.ui.tree.get(tip.node).is_mouse_hovering {
                out.push(BestiaryOut::MouseText(tip.text.clone()));
            }
        }
    }

    /// `UIBestiaryTest.ScrollWheel` on the info page: `_scrollbar.ViewPosition -= wheel` (the list also scrolls its own bar).
    pub(crate) fn scroll_info(&mut self, wheel: i32) {
        let sb = self.info_nodes.scrollbar;
        if let Widget::Scrollbar(s) = &mut self.ui.tree.get_mut(sb).widget {
            let v = s.view_position - wheel as f32;
            s.set_view_position(v);
        }
    }

    /// The search text's display (`show_search`) with the current contents and placeholder.
    pub(crate) fn refresh_search(&mut self) {
        show_search(&mut self.ui.tree, &self.nodes, &self.state.search, &self.texts.search_placeholder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(category: InfoCategory, priority: f32, row: Option<InfoRowIn>) -> InfoElementIn {
        InfoElementIn { category, priority, row }
    }

    fn line(t: &str) -> Option<InfoRowIn> {
        Some(InfoRowIn::Line { text: t.into(), text_scale: 1.0 })
    }

    #[test]
    fn rows_are_grouped_by_category_and_ordered_by_descending_priority() {
        let els = vec![
            el(InfoCategory::Stats, 0.0, line("stats")),
            el(InfoCategory::Nameplate, 0.0, line("name")),
            el(InfoCategory::Misc, 1.0, line("low misc")),
            el(InfoCategory::Misc, 5.0, line("high misc")),
            el(InfoCategory::Misc, 5.0, line("high misc 2")),
        ];
        let steps = plan(&els);
        assert_eq!(
            steps,
            vec![
                Step::Row(1),
                Step::Separator,
                Step::Row(0),
                Step::Separator,
                Step::Row(3),
                Step::Row(4),
                Step::Row(2),
            ]
        );
    }

    #[test]
    fn null_rows_are_skipped_and_a_group_without_rows_has_no_separator() {
        let els = vec![
            el(InfoCategory::Portrait, 0.0, None),
            el(InfoCategory::FlavorText, 0.0, line("flavour")),
            el(InfoCategory::Stats, 0.0, None),
        ];
        // The flavour group's separator is the last one, so it is removed: only the row is left.
        assert_eq!(plan(&els), vec![Step::Row(1)]);
    }

    #[test]
    fn the_last_separator_is_removed_but_the_earlier_ones_stay() {
        let els = vec![el(InfoCategory::Nameplate, 0.0, line("a")), el(InfoCategory::Stats, 0.0, line("b")), el(InfoCategory::Misc, 0.0, line("c"))];
        assert_eq!(plan(&els), vec![Step::Row(0), Step::Separator, Step::Row(1), Step::Separator, Step::Row(2)]);
    }

    #[test]
    fn the_empty_entry_has_no_steps() {
        assert!(plan(&[]).is_empty());
    }

    #[test]
    fn drop_stack_and_rate_text_follow_vanilla() {
        let r = UnlockState::CanShowDropsWithDropRates;
        assert_eq!(drop_texts(1, 1, 0.5, r), (String::new(), "50%".to_string()));
        assert_eq!(drop_texts(3, 3, 1.0, r), (" (3)".to_string(), "100%".to_string()));
        assert_eq!(drop_texts(1, 2, 0.25, r), (" (1-2)".to_string(), "25%".to_string()));
        // Below 0.1 percent the rate uses P4; the trim leaves the dot (`TrimStart('0', ' ')` of "0.05"), as vanilla does.
        assert_eq!(drop_texts(1, 1, 0.0005, r).1, ".05%");
        assert_eq!(drop_texts(1, 1, 0.0001, r).1, ".01%");
    }

    #[test]
    fn a_rate_below_the_drop_rate_unlock_reads_question_marks() {
        let (stack, rate) = drop_texts(2, 4, 0.5, UnlockState::CanShowDropsWithoutDropRates);
        assert_eq!((stack.as_str(), rate.as_str()), ("", "???"));
    }

    #[test]
    fn pretty_percent_trims_like_vanilla() {
        assert_eq!(pretty_percent(0.0, 2), "%");
        assert_eq!(pretty_percent(0.5, 2), "50%");
        assert_eq!(pretty_percent(0.12345, 2), "12.35%");
        assert_eq!(pretty_percent(0.0001, 4), ".01%");
    }

    #[test]
    fn notes_skip_blank_and_null_conditions_and_join_with_new_lines() {
        assert_eq!(bestiary_notes(&None), "");
        let c = Some(vec![Some("At night".to_string()), None, Some("  ".to_string()), Some("In the desert".to_string())]);
        assert_eq!(bestiary_notes(&c), "At night\nIn the desert");
        assert_eq!(bestiary_notes(&Some(Vec::new())), "");
    }

    #[test]
    fn a_line_is_centred_and_lifted_by_twice_its_scale() {
        let inner = CalculatedStyle { x: 10.0, y: 20.0, width: 100.0, height: 16.0 };
        assert_eq!(line_text_position(inner, [40.0, 16.0], 1.0), [40.0, 18.0]);
        assert_eq!(line_text_position(inner, [40.0, 16.0], 0.5), [40.0, 19.0]);
    }
}
