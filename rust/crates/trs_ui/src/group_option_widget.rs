//! `GroupOptionButton<T>` as an element of the tree (plan 70, 8g3d): the world creation screen's option buttons sit among
//! other elements and draw before their title text, so they are widgets (`group_option.rs` holds the state and the draw record
//! this widget uses; the option type is an integer, the screen's enum value).
//!
//! `DrawSelf` runs [`GroupOptionButton::draw`] and turns the record into batch calls: the three spliced panels (depth 10), the
//! icon at its position with its scale. The hover sound of the first hovered draw and the press sound (`LeftMouseDown`, sound
//! 12, run before the base) go to `ElementTree::sounds`. The hover flag follows `MouseOver` and `MouseOut` (also for events
//! bubbled from the title text, as vanilla's overrides do).

use trs_render::ui::{Margins, UiBatch, UiError};

use crate::draw::{Assets, Tex};
use crate::group_option::{GroupOptionButton, IconSpec, TitleSpec, BASE_PANEL, HOVERED_BORDER, SELECTED_BORDER, SOUND_UI_HOVER};
use crate::style::StyleDimension as SD;
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};

type Rgba = [u8; 4];

/// A group option button element: the state, its textures, and its title text child.
#[derive(Clone, Debug)]
pub struct GroupOptionWidget {
    pub button: GroupOptionButton<i32>,
    pub base: Tex,
    pub selected_border: Tex,
    pub hovered_border: Tex,
    pub icon: Option<Tex>,
    /// The title `UIText` child, if the button has a title.
    pub title: Option<NodeId>,
}

/// `new GroupOptionButton<T>(option, title, description, textColor, iconTexturePath, textSize, titleAlignmentX,
/// titleWidthReduction)`: 44 by 34, the title text (vertically centred, `Width = -reduction + 100%`) in the text colour. The
/// texts are the caller's, resolved by the vanilla key.
#[allow(clippy::too_many_arguments)]
pub fn new_group_option(
    tree: &mut ElementTree,
    assets: &Assets,
    option: i32,
    title: Option<&str>,
    description: Option<&str>,
    text_color: Rgba,
    icon_path: Option<&str>,
    text_size: f32,
    title_alignment_x: f32,
    title_width_reduction: f32,
) -> NodeId {
    let icon = icon_path.map(|p| assets.get(p));
    let title_node = title.map(|t| {
        let n = crate::text::new_ui_text(tree, assets, t, text_size, false);
        {
            let e = tree.get_mut(n);
            e.h_align = title_alignment_x;
            e.v_align = 0.5;
            e.width = SD::new(-title_width_reduction, 1.0);
            e.top = SD::new(0.0, 0.0);
        }
        if let Widget::Text(u) = &mut tree.get_mut(n).widget {
            u.color = text_color;
        }
        n
    });
    let spec = title.map(|t| TitleSpec { text: t.to_string(), text_size, color: text_color, h_align: title_alignment_x, v_align: 0.5, width_reduction: title_width_reduction });
    let icon_spec = icon_path.map(|p| IconSpec { texture: p.to_string(), scale: 1.0, offset: [0.0, 0.0], frame: None, color: [255; 4] });
    let w = GroupOptionWidget {
        button: GroupOptionButton::new(option, spec, description.map(|d| d.to_string()), icon_spec),
        base: assets.get(BASE_PANEL),
        selected_border: assets.get(SELECTED_BORDER),
        hovered_border: assets.get(HOVERED_BORDER),
        icon,
        title: title_node,
    };
    let id = widgets::new_widget(tree, "GroupOptionButton", Widget::GroupOption(w));
    widgets::set_size(tree, id, 44.0, 34.0);
    if let Some(t) = title_node {
        tree.append(id, t);
    }
    id
}

/// The widget of an element, if it is a group option button.
pub fn get(tree: &ElementTree, id: NodeId) -> Option<&GroupOptionWidget> {
    match &tree.get(id).widget {
        Widget::GroupOption(w) => Some(w),
        _ => None,
    }
}

/// `SetCurrentOption(option)`.
pub fn set_current(tree: &mut ElementTree, id: NodeId, option: i32) {
    if let Widget::GroupOption(w) = &mut tree.get_mut(id).widget {
        w.button.set_current(option);
    }
}

/// `ShowHighlightWhenSelected = value`.
pub fn set_show_highlight(tree: &mut ElementTree, id: NodeId, value: bool) {
    if let Widget::GroupOption(w) = &mut tree.get_mut(id).widget {
        w.button.show_highlight_when_selected = value;
    }
}

/// The mouse handlers: `MouseOver` and `MouseOut` set the hover flag (after the base, which bubbles to the parent).
pub(crate) fn event_post(tree: &mut ElementTree, id: NodeId, over: bool) {
    if let Widget::GroupOption(w) = &mut tree.get_mut(id).widget {
        if over {
            w.button.mouse_over();
        } else {
            w.button.mouse_out();
        }
    }
}

impl GroupOptionWidget {
    /// `DrawSelf`.
    pub(crate) fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, batch: &mut UiBatch) -> Result<(), UiError> {
        let d = self.button.draw(tree.dimensions(id));
        if d.hover_sound {
            tree.sounds.push(SOUND_UI_HOVER as i32);
        }
        let m = Margins { left: d.panel.slice, right: d.panel.slice, top: d.panel.slice, bottom: d.panel.slice };
        let r = |s: &crate::group_option::Splice| [s.rect.x, s.rect.y, s.rect.width, s.rect.height];
        batch.nine_slice(self.base.id, self.base.size, r(&d.panel), m, d.panel.color)?;
        if let Some(h) = &d.highlight {
            batch.nine_slice(self.selected_border.id, self.selected_border.size, r(h), m, h.color)?;
        }
        if let Some(b) = &d.hover_border {
            batch.nine_slice(self.hovered_border.id, self.hovered_border.size, r(b), m, b.color)?;
        }
        if let (Some(i), Some(tex)) = (&d.icon, self.icon) {
            let f = i.frame.map(|f| [f.x, f.y, f.width, f.height]);
            batch.draw_at(tex.id, tex.size, f, i.pos, i.color, 0.0, [0.0; 2], [i.scale, i.scale], 0, 0.0)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DrawInput;
    use crate::input::MouseKind;

    fn assets() -> Assets {
        let mut a = crate::creation_buttons::test_support::creation_assets();
        a.add("Images/UI/WorldCreation/IconSizeSmall", 32, 32);
        a
    }

    fn setup() -> (ElementTree, NodeId, NodeId) {
        let a = assets();
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let b = new_group_option(&mut tree, &a, 2, Some("Small"), Some("desc"), [0, 255, 255, 255], Some("Images/UI/WorldCreation/IconSizeSmall"), 1.0, 1.0, 16.0);
        tree.append(root, b);
        tree.recalculate(root);
        (tree, root, b)
    }

    #[test]
    fn the_constructor_lays_out_the_title_as_vanilla() {
        let (tree, _, b) = setup();
        assert_eq!((tree.get(b).width.pixels, tree.get(b).height.pixels), (44.0, 34.0));
        let t = get(&tree, b).unwrap().title.expect("title");
        let e = tree.get(t);
        assert_eq!((e.h_align, e.v_align, e.width.pixels, e.width.percent), (1.0, 0.5, -16.0, 1.0));
        assert!(matches!(&e.widget, Widget::Text(u) if u.color == [0, 255, 255, 255] && u.text == "Small"));
        assert_eq!(get(&tree, b).unwrap().button.description.as_deref(), Some("desc"));
    }

    #[test]
    fn it_draws_the_panel_the_rim_when_selected_and_the_icon_then_the_title() {
        let (mut tree, root, b) = setup();
        let count = |tree: &mut ElementTree| {
            let mut batch = crate::character_list_item::test_support::open_batch();
            crate::draw::draw_tree(tree, root, DrawInput::default(), &mut batch).expect("draw");
            batch.calls().iter().filter(|c| matches!(c, trs_render::ui::UiCall::Texture { .. })).count()
        };
        let selected = count(&mut tree);
        set_current(&mut tree, b, 0);
        let unselected = count(&mut tree);
        // The rim (nine pieces) is the difference.
        assert_eq!(selected - unselected, 9);
        set_show_highlight(&mut tree, b, false);
        set_current(&mut tree, b, 2);
        assert_eq!(count(&mut tree), unselected);
    }

    #[test]
    fn hover_and_press_play_sound_12_and_the_hover_border_follows_bubbled_events() {
        let (mut tree, root, b) = setup();
        let t = get(&tree, b).unwrap().title.unwrap();
        let mut events = Vec::new();
        // The title text is the target; the button's own override runs for the bubbled event.
        crate::input::dispatch(&mut tree, t, MouseKind::MouseOver, t, [0.0, 0.0], None, &mut events);
        assert!(get(&tree, b).unwrap().button.hovered);
        let mut batch = crate::character_list_item::test_support::open_batch();
        crate::draw::draw_tree(&mut tree, root, DrawInput::default(), &mut batch).expect("draw");
        assert_eq!(tree.sounds, vec![12]);
        crate::input::dispatch(&mut tree, t, MouseKind::LeftDown, t, [0.0, 0.0], None, &mut events);
        assert_eq!(tree.sounds, vec![12, 12]);
        crate::input::dispatch(&mut tree, t, MouseKind::MouseOut, t, [0.0, 0.0], None, &mut events);
        assert!(!get(&tree, b).unwrap().button.hovered);
    }
}
