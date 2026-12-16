//! `UIDifficultyButton` (GameContent/UI/Elements/UIDifficultyButton.cs, plan 70, 8g2b): one difficulty choice of the creation
//! screen's difficulty row: a 44 by 110 spliced panel with its title (`UIText`, scale 0.9, at the top), a selected inner panel
//! and a hover border.
//!
//! The vanilla button writes `_player.difficulty` on a left press. The port keeps the player out of the widget: the press
//! returns the difficulty ([`left_down`]), and the owner (the creation screen, 8g2c-8g2h) sends it as an out event and sets
//! the selection back with [`set_selected`] (the owner's `_player.difficulty == _difficulty` read, as a flag).
//!
//! Gaps: `Color.Lerp` is taken as a per-channel truncation (not verified against XNA's rounding); the `Gamepad` link is not
//! ported (decision 127).

use trs_render::ui::{Margins, UiError};

use crate::draw::{color_mul, Assets, Tex};
use crate::text;
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};

/// The sound of the press (`SoundEngine.PlaySound(12)`) and of the first hovered frame.
const SOUND_HOVER: i32 = 12;

/// `UIDifficultyButton`'s widget data.
#[derive(Clone, Debug)]
pub struct DifficultyButton {
    /// `_difficulty`: 0 softcore, 1 mediumcore, 2 hardcore, 3 creative.
    pub difficulty: u8,
    /// `_color`.
    pub color: [u8; 4],
    /// `_player.difficulty == _difficulty`, set by the owner (see the module note).
    pub selected: bool,
    /// `_soundedHover`.
    pub sounded_hover: bool,
    /// `_BasePanelTexture` (`Images/UI/CharCreation/PanelGrayscale`).
    pub base: Tex,
    /// `_hoveredBorderTexture` (`Images/UI/CharCreation/CategoryPanelBorder`).
    pub hovered_border: Tex,
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// `Color.Lerp(a, b, amount)` per channel, truncated (see the module note).
fn lerp(a: [u8; 4], b: [u8; 4], amount: f32) -> [u8; 4] {
    let mut out = [0u8; 4];
    for i in 0..4 {
        let v = a[i] as f32 + (b[i] as f32 - a[i] as f32) * amount;
        out[i] = v.clamp(0.0, 255.0) as u8;
    }
    out
}

/// `new UIDifficultyButton(player, title, description, difficulty, color)`: the element with its title. The description is not
/// drawn by the button (vanilla keeps it for the tooltip, not built here); `_selectedBorderTexture` is never drawn by vanilla
/// and is not loaded.
pub fn new_difficulty_button(tree: &mut ElementTree, assets: &Assets, title: &str, difficulty: u8, color: [u8; 4]) -> NodeId {
    let b = DifficultyButton {
        difficulty,
        color,
        selected: false,
        sounded_hover: false,
        base: assets.get("Images/UI/CharCreation/PanelGrayscale"),
        hovered_border: assets.get("Images/UI/CharCreation/CategoryPanelBorder"),
    };
    let id = widgets::new_widget(tree, "UIDifficultyButton", Widget::DifficultyButton(b));
    widgets::set_size(tree, id, 44.0, 110.0);
    let t = text::new_ui_text(tree, assets, title, 0.9, false);
    {
        let e = tree.get_mut(t);
        e.h_align = 0.5;
        e.v_align = 0.0;
        e.width = crate::style::StyleDimension::new(-10.0, 1.0);
        e.top = crate::style::StyleDimension::new(5.0, 0.0);
    }
    tree.append(id, t);
    id
}

/// Sets the owner's selection flag (`_player.difficulty == _difficulty`).
pub fn set_selected(tree: &mut ElementTree, id: NodeId, selected: bool) {
    if let Widget::DifficultyButton(b) = &mut tree.get_mut(id).widget {
        b.selected = selected;
    }
}

/// `LeftMouseDown`: the press sound, and the difficulty the owner sets on its player (returned, not written here).
pub fn left_down(tree: &mut ElementTree, id: NodeId) -> Option<u8> {
    let d = match &tree.get(id).widget {
        Widget::DifficultyButton(b) => b.difficulty,
        _ => return None,
    };
    tree.sounds.push(SOUND_HOVER);
    Some(d)
}

impl DifficultyButton {
    /// `DrawSelf`: the hover sound on the first hovered frame, the base panel (the colour `Lerp(Black, _color, 0.8) * 0.5`), the
    /// inner panel of the selected difficulty (`Lerp(_color, White, 0.7) * 0.5`, inset 7, or 5 when the button is under 30 high)
    /// and the hover border.
    pub fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, batch: &mut trs_render::ui::UiBatch) -> Result<(), UiError> {
        let hovered = tree.get(id).is_mouse_hovering;
        if hovered {
            if !self.sounded_hover {
                tree.sounds.push(SOUND_HOVER);
            }
            self.sounded_hover = true;
        } else {
            self.sounded_hover = false;
        }
        let dims = tree.dimensions(id);
        let num = if dims.height < 30.0 { 5 } else { 7 };
        let (x, y, w, h) = (dims.x as i32, dims.y as i32, dims.width as i32, dims.height as i32);
        let m = Margins { left: 10, right: 10, top: 10, bottom: 10 };
        let base_color = color_mul(lerp(BLACK, self.color, 0.8), 0.5);
        batch.nine_slice(self.base.id, self.base.size, [x, y, w, h], m, base_color)?;
        if self.selected {
            let inner = color_mul(lerp(self.color, WHITE, 0.7), 0.5);
            batch.nine_slice(self.base.id, self.base.size, [x + num, y + num - 2, w - num * 2, h - num * 2], m, inner)?;
        }
        if hovered {
            batch.nine_slice(self.hovered_border.id, self.hovered_border.size, [x, y, w, h], m, WHITE)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_list_item::test_support::test_assets;
    use crate::draw::DrawInput;

    fn button(selected: bool) -> (ElementTree, NodeId, NodeId) {
        let assets = test_assets();
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let id = new_difficulty_button(&mut tree, &assets, "Hardcore", 2, [255, 38, 25, 255]);
        set_selected(&mut tree, id, selected);
        tree.append(root, id);
        tree.recalculate(root);
        (tree, root, id)
    }

    #[test]
    fn the_button_is_44_by_110_with_its_title_at_the_top() {
        let (tree, _, id) = button(false);
        let d = tree.dimensions(id);
        assert_eq!((d.width, d.height), (44.0, 110.0));
        let t = tree.get(id).children()[0];
        assert_eq!(tree.get(t).h_align, 0.5);
        assert_eq!(tree.get(t).top.pixels, 5.0);
    }

    #[test]
    fn a_press_returns_the_difficulty_and_plays_the_sound() {
        let (mut tree, _, id) = button(false);
        assert_eq!(left_down(&mut tree, id), Some(2));
        assert_eq!(tree.sounds, vec![12]);
    }

    #[test]
    fn the_selected_panel_adds_one_inner_panel_and_the_hover_sound_plays_once() {
        let assets = test_assets();
        let base = assets.get("Images/UI/CharCreation/PanelGrayscale").id;
        let count = |tree: &mut ElementTree, root: NodeId| {
            let mut batch = crate::character_list_item::test_support::open_batch();
            crate::draw::draw_tree(tree, root, DrawInput::default(), &mut batch).expect("draw");
            batch.sprites().iter().filter(|s| s.texture == base).count()
        };
        let (mut tree, root, id) = button(false);
        let plain = count(&mut tree, root);
        let (mut tree, root, _) = button(true);
        let selected = count(&mut tree, root);
        assert!(plain > 0);
        assert_eq!(selected, plain * 2, "the selected inner panel is one more nine-slice");
        // Hovered: the sound once on the first frame, then none while the mouse stays on it.
        let (mut tree, root, id) = button(false);
        tree.get_mut(id).is_mouse_hovering = true;
        count(&mut tree, root);
        count(&mut tree, root);
        assert_eq!(tree.sounds, vec![12]);
    }
}
