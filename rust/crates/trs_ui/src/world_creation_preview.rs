//! `UIWorldCreationPreview` (GameContent/UI/Elements/UIWorldCreationPreview.cs, 133 lines; plan 70, 8g3c): the preview of the
//! world creation screen. A widget of the element tree: the difficulty's background, the size's picture, the evil's picture,
//! the bunny of the difficulty, then the border, all from the three option bytes the screen gives it (`UpdateOption`).
//!
//! The textures are looked up by their asset path in the screen's [`Assets`] (the texture port's names, as in vanilla's
//! constructor). The size is the expert background's: the screen overrides it (84 by 84).
//!
//! Client-kept state (UI only): the three option bytes.

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{color_mul, Assets, Tex};
use crate::style::CalculatedStyle;
use crate::tree::{ElementTree, NodeId};
use crate::widgets::{self, Widget};

const WHITE: [u8; 4] = [255, 255, 255, 255];
/// `Color.DarkGray`.
const DARK_GRAY: [u8; 4] = [169, 169, 169, 255];

/// The textures of the constructor, by their vanilla field.
#[derive(Clone, Debug)]
pub struct PreviewTextures {
    pub border: Tex,
    pub background_normal: Tex,
    pub background_expert: Tex,
    pub background_master: Tex,
    pub bunny_normal: Tex,
    pub bunny_expert: Tex,
    pub bunny_creative: Tex,
    pub bunny_master: Tex,
    pub evil_random: Tex,
    pub evil_corruption: Tex,
    pub evil_crimson: Tex,
    pub size_small: Tex,
    pub size_medium: Tex,
    pub size_large: Tex,
}

/// `UIWorldCreationPreview`.
#[derive(Clone, Debug)]
pub struct WorldCreationPreview {
    pub textures: PreviewTextures,
    /// `_difficulty` (0 normal, 1 expert, 2 master, 3 creative), `_evil` (0 random, 1 corruption, 2 crimson), `_size` (0 small,
    /// 1 medium, 2 large).
    pub difficulty: u8,
    pub evil: u8,
    pub size: u8,
}

/// `new UIWorldCreationPreview()`: the textures, and the size of the expert background.
pub fn new_world_creation_preview(tree: &mut ElementTree, assets: &Assets) -> NodeId {
    let p = "Images/UI/WorldCreation/";
    let t = |n: &str| assets.get(&format!("{p}{n}"));
    let textures = PreviewTextures {
        border: t("PreviewBorder"),
        background_normal: t("PreviewDifficultyNormal1"),
        background_expert: t("PreviewDifficultyExpert1"),
        background_master: t("PreviewDifficultyMaster1"),
        bunny_normal: t("PreviewDifficultyNormal2"),
        bunny_expert: t("PreviewDifficultyExpert2"),
        bunny_creative: t("PreviewDifficultyCreative2"),
        bunny_master: t("PreviewDifficultyMaster2"),
        evil_random: t("PreviewEvilRandom"),
        evil_corruption: t("PreviewEvilCorruption"),
        evil_crimson: t("PreviewEvilCrimson"),
        size_small: t("PreviewSizeSmall"),
        size_medium: t("PreviewSizeMedium"),
        size_large: t("PreviewSizeLarge"),
    };
    let size = textures.background_expert.size;
    let id = widgets::new_widget(tree, "UIWorldCreationPreview", Widget::WorldCreationPreview(WorldCreationPreview { textures, difficulty: 0, evil: 0, size: 0 }));
    widgets::set_size(tree, id, size[0] as f32, size[1] as f32);
    id
}

/// `UpdateOption(difficulty, evil, size)`.
pub fn update_option(tree: &mut ElementTree, id: NodeId, difficulty: u8, evil: u8, size: u8) {
    if let Widget::WorldCreationPreview(p) = &mut tree.get_mut(id).widget {
        p.difficulty = difficulty;
        p.evil = evil;
        p.size = size;
    }
}

impl WorldCreationPreview {
    /// `DrawSelf`: every layer at the position (4, 4) inside the element, tinted by the difficulty, and the border at the corner.
    pub(crate) fn draw_self(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        let t = &self.textures;
        let pos = [dims.x + 4.0, dims.y + 4.0];
        let draw = |batch: &mut UiBatch, tex: Tex, pos: [f32; 2], color: [u8; 4]| batch.draw_at(tex.id, tex.size, None, pos, color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0);
        let mut color = WHITE;
        match self.difficulty {
            0 | 3 => {
                draw(batch, t.background_normal, pos, WHITE)?;
                color = WHITE;
            }
            1 => {
                draw(batch, t.background_expert, pos, WHITE)?;
                color = DARK_GRAY;
            }
            2 => {
                draw(batch, t.background_master, pos, WHITE)?;
                color = DARK_GRAY;
            }
            _ => {}
        }
        match self.size {
            0 => draw(batch, t.size_small, pos, color)?,
            1 => draw(batch, t.size_medium, pos, color)?,
            2 => draw(batch, t.size_large, pos, color)?,
            _ => {}
        }
        match self.evil {
            0 => draw(batch, t.evil_random, pos, color)?,
            1 => draw(batch, t.evil_corruption, pos, color)?,
            2 => draw(batch, t.evil_crimson, pos, color)?,
            _ => {}
        }
        match self.difficulty {
            0 => draw(batch, t.bunny_normal, pos, color)?,
            1 => draw(batch, t.bunny_expert, pos, color)?,
            2 => draw(batch, t.bunny_master, pos, color_mul(color, 1.2))?,
            3 => draw(batch, t.bunny_creative, pos, color)?,
            _ => {}
        }
        draw(batch, t.border, [dims.x, dims.y], WHITE)
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use crate::draw::Assets;

    /// The fourteen preview textures (fixture sizes: the expert background 76 by 76 as the 84 box less its 4-pixel frame).
    pub(crate) fn preview_assets(mut a: Assets) -> Assets {
        for (n, w, h) in [
            ("PreviewBorder", 84, 84),
            ("PreviewDifficultyNormal1", 76, 76),
            ("PreviewDifficultyExpert1", 76, 76),
            ("PreviewDifficultyMaster1", 76, 76),
            ("PreviewDifficultyNormal2", 76, 76),
            ("PreviewDifficultyExpert2", 76, 76),
            ("PreviewDifficultyCreative2", 76, 76),
            ("PreviewDifficultyMaster2", 76, 76),
            ("PreviewEvilRandom", 76, 76),
            ("PreviewEvilCorruption", 76, 76),
            ("PreviewEvilCrimson", 76, 76),
            ("PreviewSizeSmall", 76, 76),
            ("PreviewSizeMedium", 76, 76),
            ("PreviewSizeLarge", 76, 76),
        ] {
            a.add(&format!("Images/UI/WorldCreation/{n}"), w, h);
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::preview_assets;
    use super::*;
    use crate::draw::DrawInput;

    /// The draw of the preview at the given options: the texture ids drawn in order, with their colours and positions.
    fn drawn(difficulty: u8, evil: u8, size: u8) -> (Vec<(u32, [f32; 2], [u8; 4])>, Assets) {
        let assets = preview_assets(Assets::new());
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let root = tree.new_state("root");
        let id = new_world_creation_preview(&mut tree, &assets);
        {
            let e = tree.get_mut(id);
            e.left = crate::style::StyleDimension::new(100.0, 0.0);
            e.top = crate::style::StyleDimension::new(50.0, 0.0);
        }
        tree.append(root, id);
        update_option(&mut tree, id, difficulty, evil, size);
        tree.recalculate(root);
        let mut batch = crate::character_list_item::test_support::open_batch();
        crate::draw::draw_tree(&mut tree, root, DrawInput::default(), &mut batch).expect("draw");
        let list = batch
            .calls()
            .iter()
            .filter_map(|c| match c {
                trs_render::ui::UiCall::Texture { texture, dst: trs_render::ui::Dst::Pos(p), color, .. } => Some((texture.0, *p, *color)),
                _ => None,
            })
            .collect();
        (list, assets)
    }

    fn id(a: &Assets, n: &str) -> u32 {
        a.get(&format!("Images/UI/WorldCreation/{n}")).id.0
    }

    #[test]
    fn the_layers_draw_in_vanilla_order_at_four_pixels_in() {
        let (d, a) = drawn(1, 2, 0);
        assert_eq!(d.len(), 5);
        let gray = [169, 169, 169, 255];
        assert_eq!(d[0], (id(&a, "PreviewDifficultyExpert1"), [104.0, 54.0], WHITE));
        assert_eq!(d[1], (id(&a, "PreviewSizeSmall"), [104.0, 54.0], gray));
        assert_eq!(d[2], (id(&a, "PreviewEvilCrimson"), [104.0, 54.0], gray));
        assert_eq!(d[3], (id(&a, "PreviewDifficultyExpert2"), [104.0, 54.0], gray));
        assert_eq!(d[4], (id(&a, "PreviewBorder"), [100.0, 50.0], WHITE));
    }

    #[test]
    fn three_sizes_and_the_four_difficulties_pick_their_textures() {
        for (size, name) in [(0u8, "PreviewSizeSmall"), (1, "PreviewSizeMedium"), (2, "PreviewSizeLarge")] {
            let (d, a) = drawn(0, 0, size);
            assert_eq!(d[1].0, id(&a, name), "size {size}");
            assert_eq!(d[2].0, id(&a, "PreviewEvilRandom"));
        }
        // Normal and creative share the normal background; the bunny differs.
        let (n, a) = drawn(0, 1, 1);
        let (c, _) = drawn(3, 1, 1);
        assert_eq!(n[0].0, id(&a, "PreviewDifficultyNormal1"));
        assert_eq!(c[0].0, id(&a, "PreviewDifficultyNormal1"));
        assert_eq!(n[2].0, id(&a, "PreviewEvilCorruption"));
        assert_eq!(n[3].0, id(&a, "PreviewDifficultyNormal2"));
        assert_eq!(c[3].0, id(&a, "PreviewDifficultyCreative2"));
        assert_eq!(c[1].2, WHITE);
        // Master: the dark grey tint, and the bunny at 1.2 times it (169 * 1.2 truncated).
        let (m, a) = drawn(2, 2, 2);
        assert_eq!(m[0].0, id(&a, "PreviewDifficultyMaster1"));
        assert_eq!(m[3], (id(&a, "PreviewDifficultyMaster2"), [104.0, 54.0], [202, 202, 202, 255]));
        assert_eq!(m[1].2, [169, 169, 169, 255]);
    }

    #[test]
    fn an_unknown_option_draws_nothing_for_its_layer() {
        let (d, _) = drawn(9, 9, 9);
        // Only the border: vanilla's switches have no default.
        assert_eq!(d.len(), 1);
    }

    #[test]
    fn the_size_is_the_expert_backgrounds() {
        let assets = preview_assets(Assets::new());
        let mut tree = ElementTree::new([800.0, 600.0], 1.0);
        let id = new_world_creation_preview(&mut tree, &assets);
        assert_eq!((tree.get(id).width.pixels, tree.get(id).height.pixels), (76.0, 76.0));
    }
}
