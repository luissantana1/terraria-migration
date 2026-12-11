//! The base widgets of vanilla's `GameContent/UI/Elements` (plan 70, 8b3a), ported 1:1: the element's own draw (`DrawSelf`), its
//! constructor's layout (the sizes and the padding the constructor sets), and the fields a fixture or a caller sets. A widget is
//! data on its element (`Widget`); the element kind is registered by the class name (`KindRegistry`), so a mod adds a class
//! the same way (plan 70, §10 rule 4). Slice 1 (this file): `UIPanel`, `UIImage`, `UIImageFramed`, `UIImageWithBorder`,
//! `UISlicedImage`. The other widgets follow in later slices of 8b3a.

use trs_render::ui::{Margins, UiBatch, UiError};

use crate::draw::{color_mul, dst_rect, Assets, Host, Tex};
use crate::style::{CalculatedStyle, StyleDimension};
use crate::tree::{ElementTree, NodeId};

/// The widget data of an element. `Plain` is `UIElement` and `UIState` (their own draw is nothing).
#[derive(Clone, Debug, PartialEq)]
pub enum Widget {
    Plain,
    Panel(Panel),
    Image(Image),
    ImageFramed(ImageFramed),
    Sliced(Sliced),
}

impl Widget {
    /// The element's own part of `Draw` (vanilla's `DrawSelf`). `dims` is `GetDimensions()`.
    pub fn draw_self(&self, dims: CalculatedStyle, host: &mut dyn Host, batch: &mut UiBatch) -> Result<(), UiError> {
        match self {
            Widget::Plain => Ok(()),
            Widget::Panel(p) => p.draw_self(dims, host, batch),
            Widget::Image(i) => i.draw_self(dims, host, batch),
            Widget::ImageFramed(i) => i.draw_self(dims, host, batch),
            Widget::Sliced(s) => s.draw_self(dims, host, batch),
        }
    }
}

// ---- UIPanel (UIPanel.cs) ----

/// `UIPanel`: a nine-piece panel drawn from a background and a border texture, with a corner size and a bar size.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub background: Tex,
    pub border: Tex,
    pub border_color: [u8; 4],
    pub background_color: [u8; 4],
    pub corner: i32,
    pub bar: i32,
}

impl Panel {
    /// `DrawPanel` (UIPanel.cs 37-53): nine `Draw`s of the texture, in vanilla's order, with the corner, the bar and the
    /// inner rectangle from the element's dimensions (the `(int)` casts truncate).
    fn draw_panel(&self, tex: Tex, color: [u8; 4], dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        let (c, b) = (self.corner, self.bar);
        let px = dims.x as i32;
        let py = dims.y as i32;
        let p2x = px + dims.width as i32 - c;
        let p2y = py + dims.height as i32 - c;
        let width = p2x - px - c;
        let height = p2y - py - c;
        let t = tex.id;
        let s = tex.size;
        batch.draw_rect(t, s, Some([0, 0, c, c]), [px, py, c, c], color)?;
        batch.draw_rect(t, s, Some([c + b, 0, c, c]), [p2x, py, c, c], color)?;
        batch.draw_rect(t, s, Some([0, c + b, c, c]), [px, p2y, c, c], color)?;
        batch.draw_rect(t, s, Some([c + b, c + b, c, c]), [p2x, p2y, c, c], color)?;
        batch.draw_rect(t, s, Some([c, 0, b, c]), [px + c, py, width, c], color)?;
        batch.draw_rect(t, s, Some([c, c + b, b, c]), [px + c, p2y, width, c], color)?;
        batch.draw_rect(t, s, Some([0, c, c, b]), [px, py + c, c, height], color)?;
        batch.draw_rect(t, s, Some([c + b, c, c, b]), [p2x, py + c, c, height], color)?;
        batch.draw_rect(t, s, Some([c, c, b, b]), [px + c, py + c, width, height], color)?;
        Ok(())
    }

    /// `UIPanel.DrawSelf`: the background (with `BackgroundColor`), then the border (with `BorderColor`).
    fn draw_self(&self, dims: CalculatedStyle, _host: &mut dyn Host, batch: &mut UiBatch) -> Result<(), UiError> {
        self.draw_panel(self.background, self.background_color, dims, batch)?;
        self.draw_panel(self.border, self.border_color, dims, batch)
    }
}

/// `new UIPanel()` (the default textures and sizes) or `new UIPanel(background, border, corner, bar)`.
pub fn new_panel(tree: &mut ElementTree, assets: &Assets, custom: Option<(&str, &str, i32, i32)>) -> NodeId {
    let (background, border, corner, bar) = match custom {
        None => ("Images/UI/PanelBackground", "Images/UI/PanelBorder", 12, 4),
        Some((bg, border, corner, bar)) => (bg, border, corner, bar),
    };
    let panel = Panel {
        background: assets.get(background),
        border: assets.get(border),
        border_color: [0, 0, 0, 255],
        background_color: color_mul([63, 82, 151, 255], 0.7),
        corner,
        bar,
    };
    let id = new_widget(tree, "UIPanel", Widget::Panel(panel));
    // SetPadding(_cornerSize): all four sides (UIElement.cs 370-376).
    tree.set_padding(id, corner as f32);
    id
}

// ---- UIImage, UIImageWithBorder (UIImage.cs, UIImageWithBorder.cs) ----

/// `UIImage`: a texture drawn at the element's position, or stretched to it (`ScaleToFit`). `border` is the extra texture of
/// `UIImageWithBorder`, drawn over the image with the same colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub texture: Tex,
    pub border: Option<Tex>,
    pub image_scale: f32,
    pub rotation: f32,
    pub scale_to_fit: bool,
    pub color: [u8; 4],
    pub normalized_origin: [f32; 2],
    pub frame: Option<[i32; 4]>,
    pub remove_floating_points: bool,
    pub use_texture_size_for_origin: bool,
}

impl Image {
    /// `UIImage.DrawSelf` (UIImage.cs 272-301), then `UIImageWithBorder.DrawSelf`'s border part (the same position rule).
    fn draw_self(&self, dims: CalculatedStyle, _host: &mut dyn Host, batch: &mut UiBatch) -> Result<(), UiError> {
        let tex = self.texture;
        if self.scale_to_fit {
            batch.draw_rect(tex.id, tex.size, self.frame, dst_rect(dims), self.color)?;
        } else {
            let (pos, origin) = self.placed(tex, dims, self.use_texture_size_for_origin);
            batch.draw_at(tex.id, tex.size, self.frame, pos, self.color, self.rotation, origin, [self.image_scale; 2], 0, 0.0)?;
        }
        if let Some(border) = self.border {
            if self.scale_to_fit {
                batch.draw_rect(border.id, border.size, None, dst_rect(dims), self.color)?;
            } else {
                // UIImageWithBorder: the border's own size, and the origin is always the texture size (no UseTextureSizeForOrigin).
                let (pos, origin) = self.placed(border, dims, true);
                batch.draw_at(border.id, border.size, None, pos, self.color, self.rotation, origin, [self.image_scale; 2], 0, 0.0)?;
            }
        }
        Ok(())
    }

    /// The position and the origin of a texture in the element: `Position + size * (1 - scale) / 2 + size * NormalizedOrigin`,
    /// in vanilla's order, floored when `RemoveFloatingPointsFromDrawPosition`. The origin is `texture size * NormalizedOrigin`.
    fn placed(&self, tex: Tex, dims: CalculatedStyle, texture_size: bool) -> ([f32; 2], [f32; 2]) {
        let v = [tex.size[0] as f32, tex.size[1] as f32];
        let v2 = if texture_size { v } else { [dims.width, dims.height] };
        let s = self.image_scale;
        let n = self.normalized_origin;
        let mut p = [
            dims.x + v2[0] * (1.0 - s) / 2.0 + v2[0] * n[0],
            dims.y + v2[1] * (1.0 - s) / 2.0 + v2[1] * n[1],
        ];
        if self.remove_floating_points {
            p = [p[0].floor(), p[1].floor()];
        }
        (p, [v[0] * n[0], v[1] * n[1]])
    }
}

/// `new UIImage(texture)`: the size is the texture's (`AllowResizingDimensions`).
pub fn new_image(tree: &mut ElementTree, assets: &Assets, texture: &str) -> NodeId {
    let tex = assets.get(texture);
    let image = Image {
        texture: tex,
        border: None,
        image_scale: 1.0,
        rotation: 0.0,
        scale_to_fit: false,
        color: [255; 4],
        normalized_origin: [0.0, 0.0],
        frame: None,
        remove_floating_points: false,
        use_texture_size_for_origin: true,
    };
    let id = new_widget(tree, "UIImage", Widget::Image(image));
    set_size(tree, id, tex.size[0] as f32, tex.size[1] as f32);
    id
}

/// `new UIImageWithBorder(texture, border)`: the constructor sizes the element from the texture, then `SetBorder` sizes it from
/// the border (the last `Width.Set` wins, as vanilla's order).
pub fn new_image_with_border(tree: &mut ElementTree, assets: &Assets, texture: &str, border: &str) -> NodeId {
    let id = new_image(tree, assets, texture);
    let b = assets.get(border);
    if let Widget::Image(img) = &mut tree.get_mut(id).widget {
        img.border = Some(b);
    }
    set_size(tree, id, b.size[0] as f32, b.size[1] as f32);
    let kind = tree.kinds.register("UIImageWithBorder");
    let e = tree.get_mut(id);
    e.name = "UIImageWithBorder".to_string();
    e.kind = kind;
    id
}

// ---- UIImageFramed (UIImageFramed.cs) ----

/// `UIImageFramed`: one frame of a texture, drawn at the element's position.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageFramed {
    pub texture: Tex,
    pub frame: [i32; 4],
    pub color: [u8; 4],
}

impl ImageFramed {
    /// `DrawSelf` (UIImageFramed.cs 335): `Draw(texture, Position, frame, Color)`.
    fn draw_self(&self, dims: CalculatedStyle, _host: &mut dyn Host, batch: &mut UiBatch) -> Result<(), UiError> {
        batch.draw_at(self.texture.id, self.texture.size, Some(self.frame), dims.position(), self.color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)
    }
}

/// `new UIImageFramed(texture, frame)`: the size is the frame's.
pub fn new_image_framed(tree: &mut ElementTree, assets: &Assets, texture: &str, frame: [i32; 4]) -> NodeId {
    let w = ImageFramed { texture: assets.get(texture), frame, color: [255; 4] };
    let id = new_widget(tree, "UIImageFramed", Widget::ImageFramed(w));
    set_size(tree, id, frame[2] as f32, frame[3] as f32);
    id
}

// ---- UISlicedImage (UISlicedImage.cs) ----

/// `UISlicedImage`: a nine-slice of the texture with its slice depths (`Utils.DrawSplicedPanel`).
#[derive(Clone, Debug, PartialEq)]
pub struct Sliced {
    pub texture: Tex,
    pub color: [u8; 4],
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

impl Sliced {
    /// `DrawSelf` (UISlicedImage.cs 1255): `Utils.DrawSplicedPanel` with the element's rectangle (the `(int)` casts truncate).
    fn draw_self(&self, dims: CalculatedStyle, _host: &mut dyn Host, batch: &mut UiBatch) -> Result<(), UiError> {
        let panel = [dims.x as i32, dims.y as i32, dims.width as i32, dims.height as i32];
        let margins = Margins { left: self.left, right: self.right, top: self.top, bottom: self.bottom };
        batch.nine_slice(self.texture.id, self.texture.size, panel, margins, self.color)
    }

    /// `SetSliceDepths(top, bottom, left, right)`.
    pub fn set_slice_depths(&mut self, top: i32, bottom: i32, left: i32, right: i32) {
        self.left = left;
        self.right = right;
        self.top = top;
        self.bottom = bottom;
    }
}

/// `new UISlicedImage(texture)`: the size is the texture's, the slice depths are 0 and the colour is vanilla's default
/// (`default(Color)`, all zero).
pub fn new_sliced_image(tree: &mut ElementTree, assets: &Assets, texture: &str) -> NodeId {
    let tex = assets.get(texture);
    let w = Sliced { texture: tex, color: [0; 4], left: 0, right: 0, top: 0, bottom: 0 };
    let id = new_widget(tree, "UISlicedImage", Widget::Sliced(w));
    set_size(tree, id, tex.size[0] as f32, tex.size[1] as f32);
    id
}

// ---- shared ----

/// Registers the class by name and makes its element with the widget data (no layout yet).
fn new_widget(tree: &mut ElementTree, class: &str, widget: Widget) -> NodeId {
    let kind = tree.kinds.register(class);
    let id = tree.new_element(class, kind);
    tree.get_mut(id).widget = widget;
    id
}

/// `Width.Set(pixels, 0)` and `Height.Set(pixels, 0)`.
fn set_size(tree: &mut ElementTree, id: NodeId, width: f32, height: f32) {
    let e = tree.get_mut(id);
    e.width = StyleDimension::new(width, 0.0);
    e.height = StyleDimension::new(height, 0.0);
}
