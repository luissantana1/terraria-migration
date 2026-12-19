//! The element rows of the bestiary info page (plan 72, 10a.9 round 4 item 3): what `ProvideUIElement` builds for
//! `NamePlateInfoElement`, `NPCStatsReportInfoElement`, `FlavorTextBestiaryInfoElement`, `FilterProviderInfoElement` (the spawn
//! condition panel), `NPCKillCounterInfoElement` and `ItemFromCatchingNPCBestiaryInfoElement` (the last is a plain
//! `UIBestiaryInfoLine` in vanilla, built by the caller as [`crate::bestiary_info::InfoRowIn::Line`]).
//!
//! Whether an element gives a row at all (the null returns of `ProvideUIElement`) is the caller's (`BestiaryTable::info_for`);
//! the texts that depend on the entry's unlock state (`???`) are decided here from `unlock`, as vanilla does inside the element.
//!
//! Gaps: `UnlockProgressDisplayBestiaryInfoElement` is never added to an entry in vanilla (no `new` of it exists), so it is not
//! built; the portrait (`NPCPortraitInfoElement`) stays the caller's spacer; the kill counter's tombstone icon is `UIItemIcon` of
//! item 321 at scale 0.8, drawn here as a 32 by 32 fitted image like the item lines (see `bestiary_info`'s gaps).

use crate::bestiary_grid::UnlockState;
use crate::draw::Assets;
use crate::style::StyleDimension as SD;
use crate::text;
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::widgets::{self, Widget};

/// `new Color(43, 56, 101)`: the stat panels' background.
pub const STAT_PANEL_BG: [u8; 4] = [43, 56, 101, 255];
const STAT_PANEL: &str = "Images/UI/Bestiary/Stat_Panel";
/// The kill counter's item (`item.SetDefaults(321)`, the tombstone) and its texture.
pub const KILL_COUNTER_ITEM: i32 = 321;

/// The hover text of a node (`element.IsMouseHovering` then `Main.instance.MouseText(text, 0, 0)`).
#[derive(Clone, Debug, PartialEq)]
pub struct HoverTip {
    pub node: NodeId,
    pub text: String,
}

/// The values `NPCStatsReportInfoElement` reads: the strings are the caller's resolved language texts.
#[derive(Clone, Debug, PartialEq)]
pub struct StatsRow {
    pub life_max: i32,
    pub damage: i32,
    pub defense: i32,
    /// `BestiaryInfo.KnockbackHigh/Medium/Low/None`, chosen by the caller from `knockBackResist` (the 0.8, 0.4 and 0 cuts).
    pub knockback_word: String,
    /// `(int)MonetaryValue` (copper).
    pub monetary: i32,
    pub hide_stats: bool,
    /// `BestiaryInfo.Life`, `Attack`, `Defense`, `Knockback` (the hover texts).
    pub hover: [String; 4],
}

/// The knockback word's key: `KnockBackResist > 0.8` high, `> 0.4` medium, `> 0` low, else none.
pub fn knockback_key(resist: f32) -> &'static str {
    if resist > 0.8 {
        "BestiaryInfo.KnockbackHigh"
    } else if resist > 0.4 {
        "BestiaryInfo.KnockbackMedium"
    } else if resist > 0.0 {
        "BestiaryInfo.KnockbackLow"
    } else {
        "BestiaryInfo.KnockbackNone"
    }
}

/// The four coin texts of a monetary value, `-` for a missing denomination (platinum, gold, silver, copper).
pub fn coin_texts(value: i32) -> [String; 4] {
    let part = |v: i32, hi: i32| v.clamp(0, hi).to_string();
    let mut t = [part(value / 1_000_000, 999), part(value % 1_000_000 / 10_000, 99), part(value % 10_000 / 100, 99), part(value % 100, 99)];
    if value / 1_000_000 < 1 {
        t[0] = "-".into();
    }
    if value / 10_000 < 1 {
        t[1] = "-".into();
    }
    if value / 100 < 1 {
        t[2] = "-".into();
    }
    if value < 1 {
        t[3] = "-".into();
    }
    t
}

fn plain(tree: &mut ElementTree, name: &str) -> NodeId {
    tree.new_element(name, KIND_ELEMENT)
}

fn place(tree: &mut ElementTree, id: NodeId, left: f32, top: f32) {
    let e = tree.get_mut(id);
    e.left = SD::from_pixels(left);
    e.top = SD::from_pixels(top);
}

/// A `UIText` aligned at the right middle of its parent (`HAlign 1, VAlign 0.5, Left = left`).
fn right_text(tree: &mut ElementTree, assets: &Assets, s: &str, scale: f32, left: f32, ignore_mouse: bool) -> NodeId {
    let t = text::new_ui_text(tree, assets, s, scale, false);
    let e = tree.get_mut(t);
    e.h_align = 1.0;
    e.v_align = 0.5;
    e.left = SD::from_pixels(left);
    e.top = SD::from_pixels(0.0);
    e.ignores_mouse = ignore_mouse;
    t
}

/// The stats element: four 99 pixel columns of icons with their values, and the coin row when the value is above zero.
pub(crate) fn new_stats(tree: &mut ElementTree, assets: &Assets, r: &StatsRow, unlock: UnlockState, tips: &mut Vec<HoverTip>) -> NodeId {
    let root = plain(tree, "UIElement");
    {
        let e = tree.get_mut(root);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::from_pixels(109.0);
    }
    let (col, row, x0, y0) = (99.0f32, 35.0f32, 3.0f32, 0.0f32);
    let img = |tree: &mut ElementTree, name: &str, left: f32, top: f32| {
        let id = widgets::new_image(tree, assets, name);
        place(tree, id, left, top);
        id
    };
    let hp = img(tree, "Images/UI/Bestiary/Stat_HP", x0, y0);
    let attack = img(tree, "Images/UI/Bestiary/Stat_Attack", x0, y0 + row);
    let defense = img(tree, "Images/UI/Bestiary/Stat_Defense", x0 + col, y0 + row);
    let knock = img(tree, "Images/UI/Bestiary/Stat_Knockback", x0 + col, y0);
    for n in [hp, attack, defense, knock] {
        tree.append(root, n);
    }
    let hidden = unlock < UnlockState::CanShowStats || r.hide_stats;
    let q = |s: String| if hidden { "???".to_string() } else { s };
    let (hp_t, atk_t, def_t, kb_t) = (q(r.life_max.to_string()), q(r.damage.to_string()), q(r.defense.to_string()), q(r.knockback_word.clone()));
    for (parent, s) in [(hp, hp_t), (attack, atk_t), (defense, def_t), (knock, kb_t)] {
        let t = right_text(tree, assets, &s, 1.0, -10.0, true);
        tree.append(parent, t);
    }
    for (node, k) in [(hp, 0), (attack, 1), (defense, 2), (knock, 3)] {
        tips.push(HoverTip { node, text: r.hover[k].clone() });
    }
    let mut height = 66.0f32;
    if r.monetary > 0 {
        let sep = widgets::new_horizontal_separator(tree, assets, true);
        {
            let e = tree.get_mut(sep);
            e.width = SD::new(0.0, 1.0);
            e.left = SD::from_pixels(0.0);
            e.top = SD::from_pixels(y0 + row * 2.0);
        }
        if let Widget::HSeparator(s) = &mut tree.get_mut(sep).widget {
            s.color = crate::bestiary_options::scale_color(crate::bestiary_info::INFO_BORDER, 0.9);
        }
        tree.append(root, sep);
        height += 4.0;
        let top = height + 8.0;
        let mut texts = coin_texts(r.monetary);
        if hidden {
            // The `?` of a locked entry replaces every denomination (all four are shown with it).
            texts = [String::from("?"), String::from("?"), String::from("?"), String::from("?")];
        }
        let step = 49.0f32;
        let lefts = [x0, x0 + step, x0 + step * 2.0 + 1.0, x0 + step * 3.0 + 1.0];
        let names = ["Images/UI/Bestiary/Stat_Platinum", "Images/UI/Bestiary/Stat_Gold", "Images/UI/Bestiary/Stat_Silver", "Images/UI/Bestiary/Stat_Copper"];
        for k in 0..4 {
            let coin = img(tree, names[k], lefts[k], top);
            if texts[k] != "-" {
                tree.append(root, coin);
            }
            // The value text is a child of the coin image whether or not the image was appended (vanilla builds both).
            let t = right_text(tree, assets, &texts[k], 0.85, -10.0 + 3.0, false);
            tree.append(coin, t);
        }
        height += 34.0;
    }
    height += 4.0;
    tree.get_mut(root).height = SD::from_pixels(height);
    root
}

/// A `UIPanel(Stat_Panel, null, 12, 7)` with the stat background and a transparent border.
fn stat_panel(tree: &mut ElementTree, assets: &Assets) -> NodeId {
    let p = widgets::new_panel(tree, assets, Some((STAT_PANEL, STAT_PANEL, 12, 7)));
    if let Widget::Panel(w) = &mut tree.get_mut(p).widget {
        w.background_color = STAT_PANEL_BG;
        w.border_color = [0, 0, 0, 0];
    }
    p
}

/// The flavour text: a panel of the stat background with the wrapped text at 0.8, its height the text's minimum height.
pub(crate) fn new_flavor(tree: &mut ElementTree, assets: &Assets, s: &str) -> NodeId {
    let panel = stat_panel(tree, assets);
    {
        let e = tree.get_mut(panel);
        e.width = SD::new(-11.0, 1.0);
        e.height = SD::from_pixels(109.0);
        e.left = SD::from_pixels(3.0);
        e.padding[0] = 4.0;
        e.padding[2] = 4.0;
    }
    let t = text::new_ui_text(tree, assets, s, 0.8, false);
    {
        let e = tree.get_mut(t);
        e.h_align = 0.0;
        e.v_align = 0.0;
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(0.0, 1.0);
    }
    tree.append(panel, t);
    // `ui_text_set_wrapped` runs `InternalSetText` with the panel's inner width, then the container takes the text's min height.
    tree.recalculate(panel);
    text::ui_text_set_wrapped(tree, t, true);
    let h = tree.get(t).min_height.pixels;
    tree.get_mut(panel).height = SD::from_pixels(h);
    panel
}

/// The spawn condition panel: the shadow icon frame at the left and the name text (0.8, scaled down to the width).
pub(crate) fn new_spawn(tree: &mut ElementTree, assets: &Assets, name: &str, frame: [i32; 2], tips: &mut Vec<HoverTip>) -> NodeId {
    let panel = stat_panel(tree, assets);
    {
        let e = tree.get_mut(panel);
        e.width = SD::new(-14.0, 1.0);
        e.height = SD::from_pixels(34.0);
        e.left = SD::from_pixels(5.0);
    }
    tree.set_padding(panel, 0.0);
    tree.get_mut(panel).padding[2] = 5.0;
    let tex = assets.get("Images/UI/Bestiary/Icon_Tags_Shadow");
    let (fw, fh) = ((tex.size[0] / 16) as i32, (tex.size[1] / 5) as i32);
    let icon = widgets::new_image_framed(tree, assets, "Images/UI/Bestiary/Icon_Tags_Shadow", [frame[0] * fw, frame[1] * fh, fw, fh]);
    {
        let e = tree.get_mut(icon);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.left = SD::from_pixels(5.0);
    }
    let t = text::new_ui_text(tree, assets, name, 0.8, false);
    {
        let e = tree.get_mut(t);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.padding[0] = 38.0;
        e.width = SD::from_percent(1.0);
    }
    if let Widget::Text(w) = &mut tree.get_mut(t).widget {
        w.text_origin_x = 0.0;
        w.text_origin_y = 0.0;
        w.dynamically_scale_down_to_width = true;
    }
    tree.append(panel, icon);
    tree.append(panel, t);
    tips.push(HoverTip { node: panel, text: name.to_string() });
    panel
}

/// The name plate: a 24 pixel row with the name centred, 2 pixels down (`???` for an entry that is not known at all).
pub(crate) fn new_name_plate(tree: &mut ElementTree, assets: &Assets, name: &str, unlock: UnlockState) -> NodeId {
    let s = if unlock != UnlockState::NotKnownAtAll { name } else { "???" };
    let t = text::new_ui_text(tree, assets, s, 1.0, false);
    {
        let e = tree.get_mut(t);
        e.h_align = 0.5;
        e.v_align = 0.5;
        e.top = SD::from_pixels(2.0);
        e.ignores_mouse = true;
    }
    let root = plain(tree, "UIElement");
    {
        let e = tree.get_mut(root);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::from_pixels(24.0);
    }
    tree.append(root, t);
    root
}

/// The kill counter: a 30 pixel row with a panel at the right (`-11` wide plus 100 percent), the tombstone icon and the count.
pub(crate) fn new_kill_counter(tree: &mut ElementTree, assets: &Assets, count: i32, hover: &str, tips: &mut Vec<HoverTip>) -> NodeId {
    let root = plain(tree, "UIElement");
    {
        let e = tree.get_mut(root);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::from_pixels(30.0);
    }
    let panel = stat_panel(tree, assets);
    {
        let e = tree.get_mut(panel);
        e.width = SD::new(-11.0, 1.0);
        e.height = SD::from_pixels(30.0);
        e.top = SD::from_pixels(0.0);
        e.left = SD::from_pixels(-8.0);
        e.h_align = 1.0;
    }
    tree.set_padding(panel, 0.0);
    tree.get_mut(panel).padding[2] = 5.0;
    tree.append(root, panel);
    tips.push(HoverTip { node: panel, text: hover.to_string() });
    let t = right_text(tree, assets, &count.to_string(), 0.85, -3.0, false);
    let icon = widgets::new_image(tree, assets, &format!("Images/Item_{KILL_COUNTER_ITEM}"));
    if let Widget::Image(i) = &mut tree.get_mut(icon).widget {
        i.scale_to_fit = true;
    }
    {
        let e = tree.get_mut(icon);
        e.width = SD::from_pixels(32.0);
        e.height = SD::from_pixels(32.0);
        e.h_align = 0.0;
        e.left = SD::from_pixels(-1.0);
        e.ignores_mouse = true;
    }
    tree.append(panel, icon);
    tree.append(panel, t);
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_coin_texts_split_the_value_like_the_stats_element() {
        // 1,234,567 copper: 1 platinum, 23 gold, 45 silver, 67 copper (NPCStatsReportInfoElement, num7 / 1000000 and the remainders).
        assert_eq!(coin_texts(1_234_567), ["1", "23", "45", "67"].map(String::from));
        // 50 copper: only the copper text is a number.
        assert_eq!(coin_texts(50), ["-", "-", "-", "50"].map(String::from));
        // 12,000 copper = 1 gold 20 silver: the silver slot is 20, copper is "0" because 12000 >= 1 (the "-" rule tests `num7 < 1`).
        assert_eq!(coin_texts(12_000), ["-", "1", "20", "0"].map(String::from));
        assert_eq!(coin_texts(0), ["-", "-", "-", "-"].map(String::from));
        // The platinum text clamps at 999.
        assert_eq!(coin_texts(2_000_000_000)[0], "999");
    }

    #[test]
    fn the_knockback_word_follows_the_cuts_of_vanilla() {
        assert_eq!(knockback_key(0.9), "BestiaryInfo.KnockbackHigh");
        assert_eq!(knockback_key(0.8), "BestiaryInfo.KnockbackMedium");
        assert_eq!(knockback_key(0.5), "BestiaryInfo.KnockbackMedium");
        assert_eq!(knockback_key(0.4), "BestiaryInfo.KnockbackLow");
        assert_eq!(knockback_key(0.1), "BestiaryInfo.KnockbackLow");
        assert_eq!(knockback_key(0.0), "BestiaryInfo.KnockbackNone");
    }
}
