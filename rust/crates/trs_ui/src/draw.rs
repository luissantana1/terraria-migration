//! Vanilla's `UIElement.Draw` walk and the sprite helpers the widgets use (plan 70, 8b3a). The walk draws an element's own part
//! (`DrawSelf`, the widget's `Widget::draw_self`), then its children in order, as `UIElement.DrawChildren` does. Textures are
//! named assets (`Assets`: the asset path to a `TextureId` and its size), so a widget keeps the texture it was built with.
//! The audio is a hook point: a widget that asks for a sound appends its id to `ElementTree::sounds` (the mixer is 8g).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use trs_render::ui::{UiBatch, UiError};
use trs_render::TextureId;


use crate::list;
use crate::style::CalculatedStyle;
use crate::textdraw::{TextFonts, TextInput};
use crate::tree::{ElementTree, NodeId, KIND_INNER_LIST, KIND_LIST};
use crate::widgets::Widget;

/// A texture of the UI: its id in the sprite layer and its size (`Asset<Texture2D>.Width()` and `.Height()` in vanilla).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tex {
    pub id: TextureId,
    pub size: [u32; 2],
}

/// The id of a texture that is not loaded in a production `Assets` (plan 72, 10a.5). A sprite with this id is dropped by the
/// client, so a draw of a missing texture shows nothing.
pub const MISSING_TEXTURE: TextureId = TextureId(u32::MAX);

/// Marks a texture of the renderer among those of the UI's own set, which has numbers of its own.
const OF_THE_RENDERER: u32 = 1 << 30;

pub fn from_renderer(id: TextureId) -> TextureId {
    TextureId(id.0 | OF_THE_RENDERER)
}

/// The renderer's texture, when `id` is one of those.
pub fn renderer_texture(id: TextureId) -> Option<TextureId> {
    (id != MISSING_TEXTURE && id.0 & OF_THE_RENDERER != 0).then_some(TextureId(id.0 & !OF_THE_RENDERER))
}

/// The UI's textures by asset path (`Images/UI/PanelBorder`). The probe's texture table fills it (`tests/data`).
#[derive(Clone, Debug, Default)]
pub struct Assets {
    names: Vec<String>,
    textures: Vec<Tex>,
    by_name: HashMap<String, usize>,
    /// The fonts and the glyph texture of the text widgets (plan 70, 8b4); set by the caller before a text widget is built.
    fonts: Option<Rc<TextFonts>>,
    /// Production mode (plan 72, 10a.5): a name that was not added gives [`MISSING_TEXTURE`] (size 0) instead of a panic, and
    /// the name is recorded in `missing`.
    soft: bool,
    missing: RefCell<BTreeSet<String>>,
}

impl Assets {
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty set for the client (plan 72, 10a.5): missing names are soft (see [`Assets::missing_names`]).
    pub fn production() -> Self {
        Self { soft: true, ..Self::default() }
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

    /// The name is free again: it can be added with another picture. What has the old texture keeps it.
    pub fn forget(&mut self, name: &str) {
        self.by_name.remove(name);
    }

    /// The number of textures in the set.
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Whether the set has no texture.
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }

    /// The texture of an asset path. Panics when the path was not added (a fixture bug, as vanilla's request would fail);
    /// a production set returns [`MISSING_TEXTURE`] and records the name instead.
    pub fn get(&self, name: &str) -> Tex {
        match self.by_name.get(name) {
            Some(&i) => self.textures[i],
            None if self.soft => {
                self.missing.borrow_mut().insert(name.to_string());
                Tex { id: MISSING_TEXTURE, size: [0, 0] }
            }
            None => panic!("UI texture not loaded: {name}"),
        }
    }

    /// The names a production set was asked for and does not have since the last call, in name order (the call clears them).
    pub fn take_missing(&self) -> Vec<String> {
        std::mem::take(&mut *self.missing.borrow_mut()).into_iter().collect()
    }

    /// The texture of an asset path, `None` when it was not added (vanilla: a texture not loaded is null).
    pub fn find(&self, name: &str) -> Option<Tex> {
        self.by_name.get(name).map(|&i| self.textures[i])
    }

    /// Sets the fonts the text widgets measure and draw with (`FontAssets`).
    pub fn set_fonts(&mut self, fonts: Rc<TextFonts>) {
        self.fonts = Some(fonts);
    }

    /// The fonts. Panics when none were set (a text widget needs the font, as vanilla's `FontAssets` must be loaded).
    pub fn fonts(&self) -> Rc<TextFonts> {
        self.fonts.clone().expect("text widgets need the fonts (Assets::set_fonts)")
    }

    /// The asset path of a texture id.
    pub fn name(&self, id: TextureId) -> &str {
        &self.names[id.0 as usize]
    }

    /// The asset path of a texture id, `None` for an id this set did not make (such as [`MISSING_TEXTURE`]).
    pub fn find_name(&self, id: TextureId) -> Option<&str> {
        self.names.get(id.0 as usize).map(String::as_str)
    }
}

/// The inputs the widgets' draw reads from vanilla's statics, for one frame: the interface's mouse (`UserInterface.MousePosition`),
/// `Main.mouseLeft`, `PlayerInput.Triggers.Current.MouseLeft`, `PlayerInput.IgnoreMouseInterface` and `PlayerInput.UsingGamepad`.
/// The caller sets them (the local player's and the input layer's values are inputs, 8c and step 9).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawInput {
    pub mouse: [f32; 2],
    pub left: bool,
    pub trigger_left: bool,
    pub ignore_mouse_interface: bool,
    pub using_gamepad: bool,
    /// The client values of the text draw: the pulse, the glyph clock and the mouse (`textdraw::TextInput`).
    pub text: TextInput,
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
/// back. A `UIList` lays itself out in `DrawSelf` (`list::draw_self`). `input` carries the frame's mouse and buttons
/// (`UserInterface.MousePosition`, in `input`). `batch` must be open (the caller's `SpriteBatch.Begin`).
pub fn draw_tree(tree: &mut ElementTree, id: NodeId, input: DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
    let mut widget = std::mem::replace(&mut tree.get_mut(id).widget, Widget::Plain);
    let result = widget.draw_self(id, tree, input, batch);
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
        draw_children(tree, id, input, batch)?;
        batch.end()?;
        list::begin_overflow(tree, batch, saved)?;
        Ok(())
    } else {
        draw_children(tree, id, input, batch)
    }
}

/// `DrawChildren`: each child in order. An inner list of a `UIList` draws only the children its parent's rectangle overlaps
/// (`UIList.UIInnerList.DrawChildren`).
fn draw_children(tree: &mut ElementTree, id: NodeId, input: DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
    let children = tree.get(id).children().to_vec();
    if tree.get(id).kind == KIND_INNER_LIST {
        let Some(parent) = tree.get(id).parent else { return Ok(()) };
        let parent_dims = tree.dimensions(parent);
        for child in children {
            if list::inner_list_culls_in(parent_dims, tree.dimensions(child)) {
                draw_tree(tree, child, input, batch)?;
            }
        }
        return Ok(());
    }
    for child in children {
        draw_tree(tree, child, input, batch)?;
    }
    Ok(())
}

/// `CalculatedStyle.ToRectangle()` as the `[x, y, w, h]` of a texture destination (C# casts truncate).
pub fn dst_rect(d: CalculatedStyle) -> [i32; 4] {
    let r = d.to_rectangle();
    [r.x, r.y, r.width, r.height]
}
