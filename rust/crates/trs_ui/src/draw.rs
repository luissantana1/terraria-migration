//! Vanilla's `UIElement.Draw` walk and the sprite helpers the widgets use (plan 70, 8b3a). The walk draws an element's own part
//! (`DrawSelf`, the widget's `Widget::draw_self`), then its children in order, as `UIElement.DrawChildren` does. Textures are
//! named assets (`Assets`: the asset path to a `TextureId` and its size), so a widget keeps the texture it was built with.
//! The audio is a hook point: a widget that asks for a sound appends its id to `ElementTree::sounds` (the mixer is 8g).

use std::collections::HashMap;

use trs_render::ui::{UiBatch, UiError};
use trs_render::TextureId;


use crate::list;
use crate::style::CalculatedStyle;
use crate::tree::{ElementTree, NodeId, KIND_INNER_LIST, KIND_LIST};
use crate::widgets::Widget;

/// A texture of the UI: its id in the sprite layer and its size (`Asset<Texture2D>.Width()` and `.Height()` in vanilla).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tex {
    pub id: TextureId,
    pub size: [u32; 2],
}

/// The UI's textures by asset path (`Images/UI/PanelBorder`). The probe's texture table fills it (`tests/data`).
#[derive(Clone, Debug, Default)]
pub struct Assets {
    names: Vec<String>,
    textures: Vec<Tex>,
    by_name: HashMap<String, usize>,
}

impl Assets {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a texture by its asset path. A name already added keeps its texture.
    pub fn add(&mut self, name: &str, width: u32, height: u32) -> Tex {
        if let Some(&i) = self.by_name.get(name) {
            return self.textures[i];
        }
        let tex = Tex { id: TextureId(self.textures.len() as u32), size: [width, height] };
        self.names.push(name.to_string());
        self.textures.push(tex);
        self.by_name.insert(name.to_string(), self.textures.len() - 1);
        tex
    }

    /// The texture of an asset path. Panics when the path was not added (a fixture bug, as vanilla's request would fail).
    pub fn get(&self, name: &str) -> Tex {
        match self.by_name.get(name) {
            Some(&i) => self.textures[i],
            None => panic!("UI texture not loaded: {name}"),
        }
    }

    /// The asset path of a texture id.
    pub fn name(&self, id: TextureId) -> &str {
        &self.names[id.0 as usize]
    }
}

/// XNA's `Color * float`: each channel is its value times the factor, truncated and clamped to a byte. Vanilla's
/// `Color.White * 0.4f` and `new Color(63, 82, 151) * 0.7f` (`UIPanel.BackgroundColor`) are of this kind.
pub fn color_mul(c: [u8; 4], f: f32) -> [u8; 4] {
    let m = |v: u8| ((v as f32 * f) as i32).clamp(0, 255) as u8;
    [m(c[0]), m(c[1]), m(c[2]), m(c[3])]
}

/// Draws the element `id` and its descendants, as `UIElement.Draw`: the element's own part (`DrawSelf`), then, for an
/// overflow-hidden element, the overflow walk (the children are drawn through a scissor of the inner rectangle), then its
/// children in order. The element's widget is taken out of the tree while it draws (it may lay out its children), then put
/// back. A `UIList` lays itself out in `DrawSelf` (`list::draw_self`). `mouse` is the interface's mouse position
/// (`UserInterface.MousePosition`). `batch` must be open (the caller's `SpriteBatch.Begin`).
pub fn draw_tree(tree: &mut ElementTree, id: NodeId, mouse: [f32; 2], batch: &mut UiBatch) -> Result<(), UiError> {
    let mut widget = std::mem::replace(&mut tree.get_mut(id).widget, Widget::Plain);
    let result = widget.draw_self(id, tree, mouse, batch);
    tree.get_mut(id).widget = widget;
    result?;
    if tree.get(id).kind == KIND_LIST {
        list::draw_self(tree, id);
    }
    if tree.get(id).overflow_hidden {
        // `UIElement.Draw`: End, the clipping rectangle as the scissor, Begin with AnisotropicClamp; after the children, End,
        // the saved scissor back, and Begin again with AnisotropicClamp.
        let saved = batch.device_scissor();
        batch.end()?;
        let clip = list::clipping_rectangle(tree, id, saved);
        list::begin_overflow(tree, batch, Some(clip))?;
        draw_children(tree, id, mouse, batch)?;
        batch.end()?;
        list::begin_overflow(tree, batch, saved)?;
        Ok(())
    } else {
        draw_children(tree, id, mouse, batch)
    }
}

/// `DrawChildren`: each child in order. An inner list of a `UIList` draws only the children its parent's rectangle overlaps
/// (`UIList.UIInnerList.DrawChildren`).
fn draw_children(tree: &mut ElementTree, id: NodeId, mouse: [f32; 2], batch: &mut UiBatch) -> Result<(), UiError> {
    let children = tree.get(id).children().to_vec();
    if tree.get(id).kind == KIND_INNER_LIST {
        let Some(parent) = tree.get(id).parent else { return Ok(()) };
        let parent_dims = tree.dimensions(parent);
        for child in children {
            if list::inner_list_culls_in(parent_dims, tree.dimensions(child)) {
                draw_tree(tree, child, mouse, batch)?;
            }
        }
        return Ok(());
    }
    for child in children {
        draw_tree(tree, child, mouse, batch)?;
    }
    Ok(())
}

/// `CalculatedStyle.ToRectangle()` as the `[x, y, w, h]` of a texture destination (C# casts truncate).
pub fn dst_rect(d: CalculatedStyle) -> [i32; 4] {
    let r = d.to_rectangle();
    [r.x, r.y, r.width, r.height]
}
