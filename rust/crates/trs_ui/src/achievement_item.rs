//! The achievement list item (plan 70, 8g8h: `GameContent/UI/Elements/UIAchievementListItem.cs`, 279) and the advisor card
//! (`UI/AchievementAdvisorCard.cs`, 40). Pattern A for the item's frame: the item is a `UIPanel` element of the tree (`tree.rs`,
//! `widgets.rs`), with its icon (`UIImageFramed`) and its border (`UIImage`) as children; the item's own part of `DrawSelf` (the
//! inner panel strips, the category icon, the two strings and the progress bar) is [`draw_item`], run by the screen after the tree
//! draw. The gamepad block is not ported (decision 127: step 9); the item has no link point.
//!
//! The item's client-kept state is [`AchievementItemState`]: `_locked`, the value the last `DrawSelf` read (vanilla keeps it on the
//! item; the draw sets it each frame). The hover colours of the panel are the tree's (`MouseOver`/`MouseOut` set them, as vanilla).
//!
//! Caller inputs: the achievement ([`AchievementIn`]), the text measure and the wrap of `ChatManager.GetStringSize` and
//! `FontAssets.ItemStack.CreateWrappedText` (the ReLogic word wrap has no Rust port yet: a caller closure, as in 8g9b and 8g9c).
//!
//! Gaps: `ChatManager` tags in the strings are drawn as plain text (no colour tags; the achievement texts have none in vanilla's
//! English strings); the blip colour uses the alpha of `MultiplyRGBA` as 0.5 times the alpha, truncated (checked by a fixture, not
//! against XNA's code path).

use trs_render::ui::{UiBatch, UiError};

use crate::achievement_data::{
    category_frame, icon_frame_for, lerp_color, AchievementIn, SizeFn, BLACK, DARK_GRAY, GOLD, GRAY, SILVER, WHITE,
};
use crate::bestiary_options::Rgba;
use crate::draw::Assets;
use crate::style::StyleDimension as SD;
use crate::textdraw::{draw_with_shadow, FontId, TextFonts, TextInput};
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};

/// `UIAchievementListItem.Height.Set(66 + num, 0)` with `num = 16 + 20` (the large item, `_large` is always true in vanilla's
/// `InitializePage`): 102 pixels.
pub const ITEM_HEIGHT: f32 = 102.0;
/// `num` of the large item: the padding of the icon and the strip (6), the text's left (12 is `num3`).
const NUM: f32 = 6.0;
const NUM2: f32 = 6.0;
const NUM3: f32 = 12.0;
/// The item's colours: `new Color(26, 40, 89) * 0.8f` and `new Color(13, 20, 44) * 0.8f` (the panel), `new Color(46, 60, 119)` and
/// `new Color(20, 30, 56)` on hover.
pub const ITEM_BG: Rgba = [20, 32, 71, 204];
pub const ITEM_BORDER: Rgba = [10, 16, 35, 204];
pub const ITEM_BG_HOVER: Rgba = [46, 60, 119, 255];
pub const ITEM_BORDER_HOVER: Rgba = [20, 30, 56, 255];

/// The item's nodes: the panel and its two children (`_achievementIcon`, `_achievementIconBorders`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemNodes {
    pub panel: NodeId,
    pub icon: NodeId,
    pub borders: NodeId,
}

/// The item's client-kept state (`_locked`, set on each draw).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AchievementItemState {
    pub locked: bool,
}

/// `new UIAchievementListItem(achievement, largeForOtherLanguages: true)`: the panel (the sizes, the padding and the colours), the
/// icon at (6, 12) and the border at (-4 + 6, -4 + 12). The icon's frame is set on each draw (the locked copy when not completed).
pub fn build_item(tree: &mut ElementTree, assets: &Assets, index: i32, completed: bool) -> ItemNodes {
    let panel = widgets::new_panel(tree, assets, None);
    {
        let e = tree.get_mut(panel);
        e.width = SD::new(0.0, 1.0);
        e.height = SD::from_pixels(ITEM_HEIGHT);
        e.padding[0] = 9.0;
        e.padding[1] = 8.0;
    }
    crate::bestiary_screen::set_panel_colors(tree, panel, ITEM_BG, ITEM_BORDER);
    let icon = widgets::new_image_framed(tree, assets, "Images/UI/Achievements", icon_frame_for(index, !completed));
    {
        let e = tree.get_mut(icon);
        e.left = SD::from_pixels(NUM2);
        e.top = SD::from_pixels(NUM3);
    }
    let borders = widgets::new_image(tree, assets, "Images/UI/Achievement_Borders");
    {
        let e = tree.get_mut(borders);
        e.left = SD::from_pixels(-4.0 + NUM2);
        e.top = SD::from_pixels(-4.0 + NUM3);
    }
    tree.append(panel, icon);
    tree.append(panel, borders);
    ItemNodes { panel, icon, borders }
}

/// The item's `MouseOver` and `MouseOut` overrides: the hover colours of the panel (`base` runs first, then the colours).
pub fn set_hover(tree: &mut ElementTree, nodes: &ItemNodes, hovered: bool) {
    if hovered {
        crate::bestiary_screen::set_panel_colors(tree, nodes.panel, ITEM_BG_HOVER, ITEM_BORDER_HOVER);
    } else {
        crate::bestiary_screen::set_panel_colors(tree, nodes.panel, ITEM_BG, ITEM_BORDER);
    }
}

/// `DrawProgressBar(progress, spot, Width, BackColor, FillingColor, BlipColor)` (UIAchievementListItem.cs 227-260): the colour bar in
/// three pieces (the body stretched to `width`, the two caps), the filled part, the blip, and the black rest.
#[allow(clippy::too_many_arguments)]
pub fn draw_progress_bar(batch: &mut UiBatch, assets: &Assets, progress: f32, spot: [f32; 2], width: f32, back: Rgba, filling: Rgba, blip: Rgba) -> Result<(), UiError> {
    let bar = assets.get("Images/ColorBar");
    let px = assets.get("Images/MagicPixel");
    let (vw, vh) = (bar.size[0] as i32, bar.size[1] as i32);
    let num = progress.clamp(0.0, 1.0);
    let num2 = width;
    let num3 = 8.0_f32;
    let num4 = num2 / 169.0;
    let mut position = [spot[0] + 1.0, spot[1] + num3];
    batch.draw_at(bar.id, bar.size, Some([5, 0, vw - 9, vh]), spot, back, 0.0, [84.5, 0.0], [num4, 1.0], 0, 0.0)?;
    batch.draw_at(bar.id, bar.size, Some([0, 0, 5, vh]), [spot[0] + (-num4) * 84.5 - 5.0, spot[1]], back, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    batch.draw_at(bar.id, bar.size, Some([vw - 4, 0, 4, vh]), [spot[0] + num4 * 84.5, spot[1]], back, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    position[0] += (num - 0.5) * num2;
    position[0] -= 1.0;
    batch.draw_at(px.id, px.size, Some([0, 0, 1, 1]), position, filling, 0.0, [1.0, 0.5], [num2 * num, num3], 0, 0.0)?;
    if progress != 0.0 {
        batch.draw_at(px.id, px.size, Some([0, 0, 1, 1]), position, blip, 0.0, [1.0, 0.5], [2.0, num3], 0, 0.0)?;
    }
    batch.draw_at(px.id, px.size, Some([0, 0, 1, 1]), position, BLACK, 0.0, [0.0, 0.5], [num2 * (1.0 - num), num3], 0, 0.0)?;
    Ok(())
}

/// `DrawPanelTop` (the inner panel's top strip, three pieces) and `DrawPanelBottom` (the bottom strip, three pieces with the 6, 7, 6
/// source widths). `width` is the strip's width in pixels.
fn draw_panel_top(batch: &mut UiBatch, assets: &Assets, pos: [f32; 2], width: f32, color: Rgba) -> Result<(), UiError> {
    let t = assets.get("Images/UI/Achievement_InnerPanelTop");
    let h = t.size[1] as i32;
    batch.draw_at(t.id, t.size, Some([0, 0, 2, h]), pos, color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    batch.draw_at(t.id, t.size, Some([2, 0, 2, h]), [pos[0] + 2.0, pos[1]], color, 0.0, [0.0, 0.0], [(width - 4.0) / 2.0, 1.0], 0, 0.0)?;
    batch.draw_at(t.id, t.size, Some([4, 0, 2, h]), [pos[0] + width - 2.0, pos[1]], color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)
}

fn draw_panel_bottom(batch: &mut UiBatch, assets: &Assets, large: bool, pos: [f32; 2], width: f32, color: Rgba) -> Result<(), UiError> {
    let name = if large { "Images/UI/Achievement_InnerPanelBottom_Large" } else { "Images/UI/Achievement_InnerPanelBottom" };
    let t = assets.get(name);
    let h = t.size[1] as i32;
    batch.draw_at(t.id, t.size, Some([0, 0, 6, h]), pos, color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    batch.draw_at(t.id, t.size, Some([6, 0, 7, h]), [pos[0] + 6.0, pos[1]], color, 0.0, [0.0, 0.0], [(width - 12.0) / 7.0, 1.0], 0, 0.0)?;
    batch.draw_at(t.id, t.size, Some([13, 0, 6, h]), [pos[0] + width - 6.0, pos[1]], color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)
}

/// `DrawSelf` (UIAchievementListItem.cs 83-156): the item's own draw, after the tree has laid it out. Sets the icon's frame and
/// `state.locked`. `size` measures the text (`ChatManager.GetStringSize`) and `wrap` is `CreateWrappedText` (its width is the
/// description width, as vanilla computes it).
pub fn draw_item(
    batch: &mut UiBatch,
    tree: &mut ElementTree,
    assets: &Assets,
    fonts: &TextFonts,
    nodes: &ItemNodes,
    ach: &AchievementIn,
    state: &mut AchievementItemState,
    size: SizeFn,
    wrap: &dyn Fn(&str, f32) -> String,
) -> Result<(), UiError> {
    let large = true;
    state.locked = !ach.completed;
    if let Widget::ImageFramed(f) = &mut tree.get_mut(nodes.icon).widget {
        f.frame = icon_frame_for(ach.icon_index, state.locked);
    }
    let hover = tree.get(nodes.panel).is_mouse_hovering;
    let inner = tree.inner_dimensions(nodes.panel);
    let border = tree.dimensions(nodes.borders);
    let border_right = border.x + border.width;
    let v2 = [border_right + 7.0, inner.y];
    let tracker = ach.tracker.map(|t| t.values());
    let flag = matches!(tracker, Some((a, b)) if !(a == 0.0 && b == 0.0)) && state.locked;
    let num3 = inner.width - border.width + 1.0 - NUM * 2.0;
    let mut vec3 = [0.92_f32, 0.92];
    let text = wrap(&ach.description, (num3 - 20.0) * (1.0 / vec3[0]));
    let string_size = size(FontId::ItemStack, &text, vec3, Some(num3));
    let num4 = 38.0 + if large { 20.0 } else { 0.0 };
    if string_size[1] > num4 {
        vec3[1] *= num4 / string_size[1];
    }
    let value = lerp_color(if state.locked { SILVER } else { GOLD }, WHITE, if hover { 0.5 } else { 0.0 });
    let value2 = lerp_color(if state.locked { DARK_GRAY } else { SILVER }, WHITE, if hover { 1.0 } else { 0.0 });
    let color = if hover { WHITE } else { GRAY };
    // vector4 = vector2 - UnitY * 2 + vector (6, 0).
    let mut v4 = [v2[0] + NUM, v2[1] - 2.0];
    draw_panel_top(batch, assets, v4, num3, color)?;
    // vector4.Y += 2, then the category icon at vector4 (X + 4).
    v4[1] += 2.0;
    v4[0] += 4.0;
    let cat = assets.get("Images/UI/Achievement_Categories");
    let cat_src = category_frame(cat.size, ach.category);
    let cat_color = if hover { WHITE } else { SILVER };
    batch.draw_at(cat.id, cat.size, Some(cat_src), v4, cat_color, 0.0, [0.0, 0.0], [0.5, 0.5], 0, 0.0)?;
    v4[0] += 4.0;
    v4[0] += 17.0;
    let _ = draw_with_shadow(batch, fonts, FontId::ItemStack, &units(&ach.friendly_name), v4, value, 0.0, [0.0, 0.0], [0.85, 0.85], num3, 2.0, &TextInput::default())?;
    v4[0] -= 17.0;
    let mut position = [v2[0] + NUM, v2[1] + 27.0];
    draw_panel_bottom(batch, assets, large, position, num3, color)?;
    position[0] += 8.0;
    position[1] += 4.0;
    let _ = draw_with_shadow(batch, fonts, FontId::ItemStack, &units(&text), position, value2, 0.0, [0.0, 0.0], vec3, -1.0, 2.0, &TextInput::default())?;
    if flag {
        let (have, max) = tracker.unwrap_or((0.0, 0.0));
        let mut v5 = [v4[0] + num3, v4[1] + 1.0];
        let text2 = format!("{}/{}", have as i64, max as i64);
        let v6 = [0.75_f32, 0.75];
        let size2 = size(FontId::ItemStack, &text2, v6, None);
        let progress = (have / max) as f32;
        let num5 = 80.0_f32;
        let mut color2: Rgba = [100, 255, 100, 255];
        if !hover {
            color2 = lerp_color(color2, BLACK, 0.25);
        }
        let mut color3: Rgba = WHITE;
        if !hover {
            color3 = lerp_color(color3, BLACK, 0.25);
        }
        let blip: Rgba = [color2[0], color2[1], color2[2], (color2[3] as f32 * 0.5) as u8];
        draw_progress_bar(batch, assets, progress, [v5[0] - num5 * 0.7, v5[1]], num5, color3, color2, blip)?;
        v5[0] -= num5 * 1.4 + size2[0];
        let _ = draw_with_shadow(batch, fonts, FontId::ItemStack, &units(&text2), v5, value, 0.0, [0.0, 0.0], v6, 90.0, 2.0, &TextInput::default())?;
    }
    Ok(())
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// One advisor card (`AchievementAdvisorCard`): the achievement's name, its order, its icon frame and its icon index.
#[derive(Clone, Debug, PartialEq)]
pub struct AdvisorCard {
    pub name: String,
    pub order: f32,
    /// `frame` (the unlocked icon cell; the advisor draws its locked copy, `frame.X += 528`).
    pub frame: [i32; 4],
    pub achievement_index: i32,
}

impl AdvisorCard {
    /// `new AchievementAdvisorCard(achievement, order)`: the icon index and the cell.
    pub fn new(name: &str, order: f32, icon_index: i32) -> Self {
        AdvisorCard { name: name.to_string(), order, frame: crate::achievement_data::icon_frame(icon_index), achievement_index: icon_index }
    }

    /// `IsAchievableInWorld`: `MASTERMIND` needs crimson, `WORM_FODDER` needs no crimson, `PLAY_ON_A_SPECIAL_SEED` needs the special
    /// seed; every other achievement is achievable. `crimson` is `WorldGen.crimson`, `special_seed` is `Main.specialSeedWorld`.
    pub fn is_achievable_in_world(&self, crimson: bool, special_seed: bool) -> bool {
        match self.name.as_str() {
            "MASTERMIND" => crimson,
            "WORM_FODDER" => !crimson,
            "PLAY_ON_A_SPECIAL_SEED" => special_seed,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievement_data::{Category, Tracker};
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add("Images/UI/Achievements", 1054, 1186);
        a.add("Images/UI/Achievement_Borders", 72, 72);
        a.add("Images/UI/Achievement_InnerPanelTop", 8, 6);
        a.add("Images/UI/Achievement_InnerPanelBottom", 20, 12);
        a.add("Images/UI/Achievement_InnerPanelBottom_Large", 20, 14);
        a.add("Images/UI/Achievement_Categories", 136, 68);
        a.add("Images/ColorBar", 178, 16);
        a.add("Images/MagicPixel", 1, 1);
        a.add("Images/UI/PanelBackground", 28, 28);
        a.add("Images/UI/PanelBorder", 28, 28);
        a
    }

    fn ach(completed: bool, tracker: Option<Tracker>) -> AchievementIn {
        AchievementIn {
            id: 1,
            name: "TIMBER".into(),
            friendly_name: "Timber!".into(),
            description: "Chop a tree".into(),
            description_key: "Achievements.TIMBER_Description".into(),
            category: Category::Collector,
            completed,
            icon_index: 3,
            tracker,
        }
    }

    fn measure(_f: FontId, t: &str, s: [f32; 2], _w: Option<f32>) -> [f32; 2] {
        [t.len() as f32 * 6.0 * s[0], 12.0 * s[1]]
    }

    fn fonts() -> std::rc::Rc<TextFonts> {
        use std::collections::HashMap;
        let mut a = Assets::new();
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                crate::textdraw::FontEntry {
                    font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                    pages: Vec::new(),
                }
            })
            .collect();
        TextFonts::new(entries, glyph, false)
    }

    /// A tree with one item laid out at the top left of a 800 x 600 screen.
    fn laid_out(a: &Assets, completed: bool) -> (ElementTree, ItemNodes) {
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let nodes = build_item(&mut tree, a, 3, completed);
        tree.get_mut(nodes.panel).top = SD::from_pixels(0.0);
        tree.get_mut(nodes.panel).width = SD::from_pixels(400.0);
        tree.append(root, nodes.panel);
        tree.recalculate(root);
        (tree, nodes)
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    #[test]
    fn the_item_is_102_tall_with_the_icon_and_border_children() {
        let a = assets();
        let (tree, nodes) = laid_out(&a, true);
        assert_eq!(tree.dimensions(nodes.panel).height, 102.0);
        // The panel's constructor sets all four paddings to 12 (`SetPadding`); the item then sets the left and the top.
        assert_eq!(tree.get(nodes.panel).padding, [9.0, 8.0, 12.0, 12.0]);
        assert_eq!(tree.get(nodes.panel).children().len(), 2);
    }

    #[test]
    fn a_locked_item_uses_the_locked_icon_and_the_dark_text() {
        let a = assets();
        let (mut tree, nodes) = laid_out(&a, false);
        let mut state = AchievementItemState::default();
        let f = fonts();
        let mut b = begun();
        let wrap = |s: &str, _w: f32| s.to_string();
        draw_item(&mut b, &mut tree, &a, &f, &nodes, &ach(false, None), &mut state, &measure, &wrap).unwrap();
        assert!(state.locked);
        match &tree.get(nodes.icon).widget {
            // Icon index 3 is the cell [198, 0]; the locked copy is 528 to the right.
            Widget::ImageFramed(i) => assert_eq!(i.frame, [198 + 528, 0, 64, 64]),
            _ => panic!("the icon is an ImageFramed"),
        }
    }

    #[test]
    fn a_completed_item_draws_the_panel_strips_the_category_and_both_strings() {
        let a = assets();
        let (mut tree, nodes) = laid_out(&a, true);
        let mut state = AchievementItemState::default();
        let f = fonts();
        let mut b = begun();
        let wrap = |s: &str, _w: f32| s.to_string();
        draw_item(&mut b, &mut tree, &a, &f, &nodes, &ach(true, None), &mut state, &measure, &wrap).unwrap();
        assert!(!state.locked);
        // No progress bar without a tracker: no sprite of the colour bar.
        let bar = a.get("Images/ColorBar").id;
        assert_eq!(b.sprites().iter().filter(|s| s.texture == bar).count(), 0);
        // Three top strips, one category icon and three bottom strips are drawn before the strings.
        assert!(b.sprites().len() >= 7);
    }

    #[test]
    fn a_tracked_locked_item_adds_the_progress_bar_and_its_count() {
        let a = assets();
        let (mut tree, nodes) = laid_out(&a, false);
        let mut state = AchievementItemState::default();
        let f = fonts();
        let mut b = begun();
        let wrap = |s: &str, _w: f32| s.to_string();
        let t = Some(Tracker::Int { value: 3, max: 10 });
        draw_item(&mut b, &mut tree, &a, &f, &nodes, &ach(false, t), &mut state, &measure, &wrap).unwrap();
        // The bar: the body and its two caps, then the filled part, the blip (progress above 0) and the black rest.
        let bar = a.get("Images/ColorBar").id;
        let pixel = a.get("Images/MagicPixel").id;
        assert_eq!(b.sprites().iter().filter(|s| s.texture == bar).count(), 3);
        assert_eq!(b.sprites().iter().filter(|s| s.texture == pixel).count(), 3);
    }

    #[test]
    fn hover_colours_swap_on_the_panel() {
        let a = assets();
        let (mut tree, nodes) = laid_out(&a, true);
        set_hover(&mut tree, &nodes, true);
        match &tree.get(nodes.panel).widget {
            Widget::Panel(p) => assert_eq!((p.background_color, p.border_color), (ITEM_BG_HOVER, ITEM_BORDER_HOVER)),
            _ => panic!(),
        }
        set_hover(&mut tree, &nodes, false);
        match &tree.get(nodes.panel).widget {
            Widget::Panel(p) => assert_eq!((p.background_color, p.border_color), (ITEM_BG, ITEM_BORDER)),
            _ => panic!(),
        }
    }

    #[test]
    fn the_advisor_cards_skip_the_world_gated_achievements() {
        let m = AdvisorCard::new("MASTERMIND", 1.0, 0);
        let w = AdvisorCard::new("WORM_FODDER", 2.0, 0);
        let s = AdvisorCard::new("PLAY_ON_A_SPECIAL_SEED", 3.0, 0);
        assert!(m.is_achievable_in_world(true, false) && !m.is_achievable_in_world(false, false));
        assert!(w.is_achievable_in_world(false, false) && !w.is_achievable_in_world(true, false));
        assert!(s.is_achievable_in_world(false, true) && !s.is_achievable_in_world(false, false));
        assert_eq!(AdvisorCard::new("TIMBER", 1.0, 9).frame, [66, 66, 64, 64]);
    }
}
