//! The base widgets of vanilla's `GameContent/UI/Elements` (plan 70, 8b3a), ported 1:1: the element's own draw (`DrawSelf`), its
//! constructor's layout (the sizes and the padding the constructor sets), its mouse handlers (the overrides that run before or
//! after `base.X(evt)`, as vanilla orders them), and the fields a caller sets. A widget is data on its element (`Widget`); the
//! element kind is registered by the class name (`KindRegistry`), so a mod adds a class the same way (plan 70, §10 rule 4).
//! A sound request is data (`ElementTree::sounds`, the audio hook point of 8g).
//!
//! Done in 8b3a so far: slice 1 `UIPanel`, `UIImage`, `UIImageFramed`, `UIImageWithBorder`, `UISlicedImage`; slice 2
//! `UIImageButton`, `UIColoredImageButton`, `UIToggleImage`, `UIProgressBar` (with its inner bar).

use trs_render::ui::{Margins, UiBatch, UiError};

use crate::draw::{color_mul, dst_rect, Assets, DrawInput, Tex};
use crate::input::MouseKind;
use crate::misc::{self, CyclingImage, ParticleLayer, Separator};
use crate::sliders::{ColoredSlider, ColoredSliderSimple, VerticalSlider};
use crate::user_interface::FrameInput;
use crate::style::{clamp, CalculatedStyle, StyleDimension};
use crate::tree::{ElementTree, NodeId};

/// The sound of a hovered button (vanilla's `SoundEngine.PlaySound(12)`: `SoundID` 12 is the UI tick; plan 70, 8g).
pub const SOUND_UI_HOVER: i32 = 12;

/// The widget data of an element. `Plain` is `UIElement` and `UIState` (their own draw is nothing).
#[derive(Clone, Debug)]
pub enum Widget {
    Plain,
    /// Sprites made elsewhere, from the element's top left.
    Pictures(Vec<trs_render::Sprite>),
    Panel(Panel),
    Image(Image),
    ImageFramed(ImageFramed),
    Sliced(Sliced),
    ImageButton(ImageButton),
    ColoredImageButton(ColoredImageButton),
    ToggleImage(ToggleImage),
    ProgressBar(ProgressBar),
    ProgressInner(ProgressInner),
    Scrollbar(Scrollbar),
    HSeparator(Separator),
    VerticalSlider(VerticalSlider),
    ColoredSlider(ColoredSlider),
    ColoredSliderSimple(ColoredSliderSimple),
    VSeparator(Separator),
    CyclingImage(CyclingImage),
    ParticleLayer(ParticleLayer),
    TextPanel(crate::text::TextPanel),
    TextBox(crate::text::TextBox),
    SelectablePanel(crate::text::SelectablePanel),
    Text(crate::text::UiText),
    Header(crate::text::Header),
    IconButton(crate::text::IconTextButton),
    /// `UIBestiaryInfoLine<T>` (8g6c): a centred MouseText line.
    InfoLine(crate::bestiary_info::InfoLine),
    /// `UICharacter` (8g2a): the preview box; its body is drawn by the caller (`character_preview.rs`).
    CharacterPreview(crate::character_preview::CharacterPreview),
    /// `UICharacterListItem` (8g2b): one saved character (`character_list_item.rs`).
    CharListItem(crate::character_list_item::CharListItem),
    /// `UIWorldListItem` (8g3b): one saved world (`world_list_item.rs`).
    WorldListItem(crate::world_list_item::WorldListItem),
    /// `UIGenProgressBar` (8g3a, `world_load.rs`).
    GenProgressBar(crate::world_load::GenProgressBar),
    /// `UIDifficultyButton` (8g2b, `difficulty_button.rs`).
    DifficultyButton(crate::difficulty_button::DifficultyButton),
    /// `UIHairStyleButton` (8g2c, `creation_buttons.rs`).
    HairStyleButton(crate::creation_buttons::HairStyleButton),
    /// `UIClothStyleButton` (8g2c, `creation_buttons.rs`).
    ClothStyleButton(crate::creation_buttons::ClothStyleButton),
    /// `UICharacterNameButton` (8g2e, `creation_buttons.rs`).
    NameButton(crate::creation_buttons::NameButton),
    /// `GroupOptionButton<T>` (8g3d, `group_option_widget.rs`).
    GroupOption(crate::group_option_widget::GroupOptionWidget),
    /// `UIWorldCreationPreview` (8g3c, `world_creation_preview.rs`).
    WorldCreationPreview(crate::world_creation_preview::WorldCreationPreview),
    /// The glow ring element of the secret seeds list (8g3h, `secret_seeds_list.rs`).
    SecretSeedGlow(crate::secret_seeds_list::GlowRing),
    /// The five `UIKeybinding*ListItem` classes (8g4g, `controls_items.rs`).
    ControlItem(Box<crate::controls_items::ControlItem>),
}

impl Widget {
    /// The element's own part of `Draw` (vanilla's `DrawSelf`). `id` is the element; its dimensions and hover state are read
    /// from `tree`. Some widgets change the tree while they draw (their children's layout), as vanilla does.
    pub fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, input: DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let dims = tree.dimensions(id);
        match self {
            Widget::Plain => Ok(()),
            Widget::Panel(p) => p.draw_self(dims, batch),
            Widget::TextPanel(t) => crate::text::draw_text_panel(t, dims, tree.inner_dimensions(id), &input.text, batch),
            Widget::TextBox(b) => crate::text::draw_text_box(b, dims, tree.inner_dimensions(id), &input.text, batch),
            Widget::SelectablePanel(p) => crate::text::draw_selectable(p, dims, tree.inner_dimensions(id), tree.get(id).is_mouse_hovering, &input.text, batch),
            Widget::Text(t) => crate::text::draw_ui_text(t, tree.inner_dimensions(id), &input.text, batch),
            Widget::Header(h) => crate::text::draw_header(h, dims, batch),
            Widget::InfoLine(l) => crate::bestiary_info::draw_info_line(l, tree.inner_dimensions(id), &input.text, batch),
            Widget::IconButton(b) => b.draw_self(dims, &mut tree.sounds, batch),
            Widget::Image(i) => i.draw_self(dims, batch),
            Widget::ImageFramed(i) => i.draw_self(dims, batch),
            Widget::Pictures(p) => crate::character_preview::draw_figure(p, [dims.x, dims.y], batch),
            Widget::Sliced(s) => s.draw_self(dims, batch),
            Widget::ImageButton(b) => b.draw_self(dims, tree.get(id).is_mouse_hovering, batch),
            Widget::ColoredImageButton(b) => b.draw_self(dims, tree.get(id).is_mouse_hovering, batch),
            Widget::ToggleImage(t) => t.draw_self(dims, tree.get(id).is_mouse_hovering, batch),
            Widget::ProgressBar(p) => {
                // UIProgressBar.DrawSelf: the visual progress eases to the target, and the inner bar is laid out at it.
                p.visual = p.visual * 0.95 + 0.05 * p.target;
                let inner = tree.get(id).children()[0];
                tree.get_mut(inner).width.percent = p.visual;
                tree.recalculate(inner);
                Ok(())
            }
            Widget::ProgressInner(i) => i.draw_self(dims, batch),
            Widget::Scrollbar(s) => s.draw_self(id, tree, input, batch),
            Widget::VerticalSlider(s) => s.draw_self(id, tree, &input, batch),
            Widget::ColoredSlider(s) => s.draw_self(id, tree, &input, batch),
            Widget::ColoredSliderSimple(s) => s.draw_self(id, tree, batch),
            Widget::HSeparator(s) => s.draw_horizontal(dims, batch),
            Widget::VSeparator(s) => s.draw_vertical(dims, batch),
            Widget::CyclingImage(c) => c.image.draw_self(dims, batch),
            Widget::ParticleLayer(p) => misc::particle_draw(p, batch),
            Widget::CharacterPreview(c) => c.draw_self(dims, batch),
            Widget::CharListItem(i) => i.draw_self(id, tree, &input.text, batch),
            Widget::WorldListItem(i) => i.draw_self(id, tree, &input.text, batch),
            Widget::GenProgressBar(b) => b.draw_self(dims, batch),
            Widget::DifficultyButton(b) => b.draw_self(id, tree, batch),
            Widget::HairStyleButton(b) => b.draw_self(id, tree, batch),
            Widget::ClothStyleButton(b) => b.draw_self(id, tree, batch),
            Widget::NameButton(b) => b.draw_self(id, tree, batch),
            Widget::GroupOption(b) => b.draw_self(id, tree, batch),
            Widget::WorldCreationPreview(p) => p.draw_self(dims, batch),
            Widget::SecretSeedGlow(g) => g.draw_self(id, tree, batch),
            Widget::ControlItem(i) => i.draw_self(id, tree, &input, batch),
        }
    }
}

/// The mouse handlers that run before the element's base handler (`base.X(evt)` after the widget's own code in vanilla's
/// overrides, e.g. `UIToggleImage.LeftClick`: `Toggle()` then `base.LeftClick`). Called by `dispatch` for each element on the
/// bubbling path, before the base.
pub fn event_pre(tree: &mut ElementTree, id: NodeId, kind: MouseKind, _target: NodeId, _mouse: [f32; 2]) {
    if let Widget::ToggleImage(t) = &mut tree.get_mut(id).widget {
        if kind == MouseKind::LeftClick {
            t.toggle();
        }
    }
    // `UIIconTextButton.LeftMouseDown` and `GroupOptionButton.LeftMouseDown`: the click sound, then the base.
    if matches!(tree.get(id).widget, Widget::IconButton(_) | Widget::GroupOption(_)) && kind == MouseKind::LeftDown {
        tree.sounds.push(SOUND_UI_HOVER);
    }
}

/// The mouse handlers that run after the base handler (`base.X(evt)` first, then the widget's own code, as vanilla's
/// `UIImageButton.MouseOver` does: the base bubbles to the parent, then the sound plays). Called by `dispatch` after the parent.
pub fn event_post(tree: &mut ElementTree, id: NodeId, kind: MouseKind, target: NodeId, mouse: [f32; 2]) {
    let is_target = target == id;
    if let Widget::Scrollbar(_) = tree.get(id).widget {
        scrollbar_post(tree, id, kind, is_target, mouse);
        return;
    }
    if matches!(tree.get(id).widget, Widget::GroupOption(_)) {
        if matches!(kind, MouseKind::MouseOver | MouseKind::MouseOut) {
            crate::group_option_widget::event_post(tree, id, kind == MouseKind::MouseOver);
        }
        return;
    }
    if matches!(tree.get(id).widget, Widget::HairStyleButton(_) | Widget::ClothStyleButton(_) | Widget::NameButton(_)) {
        if matches!(kind, MouseKind::MouseOver | MouseKind::MouseOut) {
            crate::creation_buttons::event_post(tree, id, kind == MouseKind::MouseOver);
        }
        return;
    }
    match &mut tree.get_mut(id).widget {
        Widget::ImageButton(_) if kind == MouseKind::MouseOver => tree.sounds.push(SOUND_UI_HOVER),
        Widget::IconButton(b) => match kind {
            MouseKind::MouseOver => crate::text::icon_button_hover(b, true),
            MouseKind::MouseOut => crate::text::icon_button_hover(b, false),
            _ => {}
        },
        Widget::ColoredImageButton(b) => match kind {
            MouseKind::MouseOver => {
                b.hovered = true;
                tree.sounds.push(SOUND_UI_HOVER);
            }
            MouseKind::MouseOut => b.hovered = false,
            _ => {}
        },
        _ => {}
    }
}

// ---- UIScrollbar (UIScrollbar.cs) ----

/// `UIScrollbar`: a bar with a handle that shows the view position within the view size. The handle follows the mouse while
/// dragged, and a click on the bar outside the handle jumps to it. `Images/UI/Scrollbar` (or `Scrollbar2`) is the bar and
/// `Images/UI/ScrollbarInner` the handle.
#[derive(Clone, Debug, PartialEq)]
pub struct Scrollbar {
    pub texture: Tex,
    pub inner: Tex,
    pub view_position: f32,
    pub view_size: f32,
    pub max_view_size: f32,
    pub is_dragging: bool,
    pub hovering_handle: bool,
    pub drag_y_offset: f32,
    pub auto_hide: bool,
}

impl Scrollbar {
    /// `CanScroll`: the view is smaller than the whole.
    pub fn can_scroll(&self) -> bool {
        self.max_view_size != self.view_size
    }

    /// `ViewPosition` setter: clamped to 0..(max - view).
    pub fn set_view_position(&mut self, value: f32) {
        self.view_position = clamp(value, 0.0, self.max_view_size - self.view_size);
    }

    /// `SetView(viewSize, maxViewSize)`.
    pub fn set_view(&mut self, view_size: f32, max_view_size: f32) {
        let view_size = clamp(view_size, 0.0, max_view_size);
        self.view_position = clamp(self.view_position, 0.0, max_view_size - view_size);
        self.view_size = view_size;
        self.max_view_size = max_view_size;
    }

    /// `GetHandleRectangle`: the handle, 20 wide, from the inner rectangle; both view sizes 0 are set to 1 first (as vanilla).
    fn handle(&mut self, inner: CalculatedStyle) -> [i32; 4] {
        if self.max_view_size == 0.0 && self.view_size == 0.0 {
            self.view_size = 1.0;
            self.max_view_size = 1.0;
        }
        [
            inner.x as i32,
            (inner.y + inner.height * (self.view_position / self.max_view_size)) as i32 - 3,
            20,
            (inner.height * (self.view_size / self.max_view_size)) as i32 + 7,
        ]
    }

    /// `DrawBar`: the top cap, the middle and the bottom cap, as three draws of the texture's slices.
    fn draw_bar(batch: &mut UiBatch, tex: Tex, d: [i32; 4], color: [u8; 4]) -> Result<(), UiError> {
        let (x, y, w, h) = (d[0], d[1], d[2], d[3]);
        let (tw, th) = (tex.size[0] as i32, tex.size[1] as i32);
        batch.draw_rect(tex.id, tex.size, Some([0, 0, tw, 6]), [x, y - 6, w, 6], color)?;
        batch.draw_rect(tex.id, tex.size, Some([0, 6, tw, 4]), [x, y, w, h], color)?;
        batch.draw_rect(tex.id, tex.size, Some([0, th - 6, tw, 6]), [x, y + h, w, 6], color)
    }

    /// `DrawSelf`: a drag moves the view to the mouse, the handle's hover sound plays on entering it, then the bar and the handle
    /// (the handle at full colour while dragged or hovered, 85 percent otherwise).
    fn draw_self(&mut self, id: NodeId, tree: &mut ElementTree, input: DrawInput, batch: &mut UiBatch) -> Result<(), UiError> {
        let mouse = input.mouse;
        if self.auto_hide && !self.can_scroll() {
            return Ok(());
        }
        let dims = tree.dimensions(id);
        let inner = tree.inner_dimensions(id);
        if self.is_dragging {
            let num = mouse[1] - inner.y - self.drag_y_offset;
            self.view_position = clamp(num / inner.height * self.max_view_size, 0.0, self.max_view_size - self.view_size);
        }
        let handle = self.handle(inner);
        let was = self.hovering_handle;
        self.hovering_handle = rect_contains(handle, mouse[0] as i32, mouse[1] as i32);
        if !was && self.hovering_handle {
            tree.sounds.push(SOUND_UI_HOVER);
        }
        Self::draw_bar(batch, self.texture, dst_rect(dims), [255; 4])?;
        let alpha = if self.is_dragging || self.hovering_handle { 1.0 } else { 0.85 };
        Self::draw_bar(batch, self.inner, handle, color_mul([255; 4], alpha))
    }
}

/// `Rectangle.Contains(x, y)`: the left and top edges included, the right and bottom excluded.
pub(crate) fn rect_contains(r: [i32; 4], x: i32, y: i32) -> bool {
    x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
}

/// `new UIScrollbar(theme)`: width 20, top and bottom padding 5; the texture is the theme's.
pub fn new_scrollbar(tree: &mut ElementTree, assets: &Assets, cyan: bool) -> NodeId {
    let texture = if cyan { "Images/UI/Scrollbar2" } else { "Images/UI/Scrollbar" };
    let s = Scrollbar {
        texture: assets.get(texture),
        inner: assets.get("Images/UI/ScrollbarInner"),
        view_position: 0.0,
        view_size: 1.0,
        max_view_size: 20.0,
        is_dragging: false,
        hovering_handle: false,
        drag_y_offset: 0.0,
        auto_hide: false,
    };
    let id = new_widget(tree, "UIScrollbar", Widget::Scrollbar(s));
    let e = tree.get_mut(id);
    e.width = StyleDimension::new(20.0, 0.0);
    e.max_width = StyleDimension::new(20.0, 0.0);
    e.padding[1] = 5.0;
    e.padding[3] = 5.0;
    id
}

/// The scrollbar's mouse handlers after the base (`base.LeftMouseDown` first, bubbling to the parent). A press on the handle
/// starts a drag; a press elsewhere on the bar jumps the view (with the handle centred). A release stops the drag.
fn scrollbar_post(tree: &mut ElementTree, id: NodeId, kind: MouseKind, is_target: bool, mouse: [f32; 2]) {
    let inner = tree.inner_dimensions(id);
    let Widget::Scrollbar(s) = &mut tree.get_mut(id).widget else { return };
    match kind {
        MouseKind::LeftDown if is_target => {
            let handle = s.handle(inner);
            if rect_contains(handle, mouse[0] as i32, mouse[1] as i32) {
                s.is_dragging = true;
                s.drag_y_offset = mouse[1] - handle[1] as f32;
            } else {
                let num = mouse[1] - inner.y - (handle[3] >> 1) as f32;
                s.view_position = clamp(num / inner.height * s.max_view_size, 0.0, s.max_view_size - s.view_size);
            }
        }
        MouseKind::LeftUp => s.is_dragging = false,
        _ => {}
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
    pub(crate) fn draw_self(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        self.draw_panel(self.background, self.background_color, dims, batch)?;
        self.draw_panel(self.border, self.border_color, dims, batch)
    }
}

/// `new UIPanel()` (the default textures and sizes) or `new UIPanel(background, border, corner, bar)`.
pub fn new_panel(tree: &mut ElementTree, assets: &Assets, custom: Option<(&str, &str, i32, i32)>) -> NodeId {
    let panel = make_panel(assets, custom);
    let corner = panel.corner;
    let id = new_widget(tree, "UIPanel", Widget::Panel(panel));
    // SetPadding(_cornerSize): all four sides (UIElement.cs 370-376).
    tree.set_padding(id, corner as f32);
    id
}

/// The `UIPanel` constructor's fields (textures, colours, corner and bar sizes), without an element.
pub(crate) fn make_panel(assets: &Assets, custom: Option<(&str, &str, i32, i32)>) -> Panel {
    let (background, border, corner, bar) = match custom {
        None => ("Images/UI/PanelBackground", "Images/UI/PanelBorder", 12, 4),
        Some((bg, border, corner, bar)) => (bg, border, corner, bar),
    };
    Panel {
        background: assets.get(background),
        border: assets.get(border),
        border_color: [0, 0, 0, 255],
        background_color: color_mul([63, 82, 151, 255], 0.7),
        corner,
        bar,
    }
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
    pub(crate) fn draw_self(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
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
    fn draw_self(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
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
    fn draw_self(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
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

// ---- UIImageButton (UIImageButton.cs) ----

/// `UIImageButton`: a texture that is faded when the mouse is off it, with a hover border texture drawn on top.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageButton {
    pub texture: Tex,
    pub frame: Option<[i32; 4]>,
    pub border: Option<Tex>,
    pub border_frame: Option<[i32; 4]>,
    pub color: [u8; 4],
    pub border_color: [u8; 4],
    pub visibility_active: f32,
    pub visibility_inactive: f32,
}

impl ImageButton {
    /// `DrawSelf` (UIImageButton.cs 428-436): the texture at the position with `Color` times the visibility, then the hover border.
    pub(crate) fn draw_self(&self, dims: CalculatedStyle, hovering: bool, batch: &mut UiBatch) -> Result<(), UiError> {
        let alpha = if hovering { self.visibility_active } else { self.visibility_inactive };
        let pos = dims.position();
        batch.draw_at(self.texture.id, self.texture.size, self.frame, pos, color_mul(self.color, alpha), 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
        if let Some(b) = self.border {
            if hovering {
                batch.draw_at(b.id, b.size, self.border_frame, pos, self.border_color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
            }
        }
        Ok(())
    }

    /// `SetVisibility(whenActive, whenInactive)`: each clamped to 0..1.
    pub fn set_visibility(&mut self, when_active: f32, when_inactive: f32) {
        self.visibility_active = clamp(when_active, 0.0, 1.0);
        self.visibility_inactive = clamp(when_inactive, 0.0, 1.0);
    }
}

/// `new UIImageButton(texture, frame)`: the size is the frame's, or the texture's when there is no frame.
pub fn new_image_button(tree: &mut ElementTree, assets: &Assets, texture: &str, frame: Option<[i32; 4]>) -> NodeId {
    let tex = assets.get(texture);
    let b = ImageButton {
        texture: tex,
        frame,
        border: None,
        border_frame: None,
        color: [255; 4],
        border_color: [255; 4],
        visibility_active: 1.0,
        visibility_inactive: 0.4,
    };
    let id = new_widget(tree, "UIImageButton", Widget::ImageButton(b));
    let (w, h) = match frame {
        Some(f) => (f[2] as f32, f[3] as f32),
        None => (tex.size[0] as f32, tex.size[1] as f32),
    };
    set_size(tree, id, w, h);
    id
}

/// `SetHoverImage(texture, frame)`: the border drawn while hovered.
pub fn image_button_set_hover_image(tree: &mut ElementTree, assets: &Assets, id: NodeId, texture: &str, frame: Option<[i32; 4]>) {
    let tex = assets.get(texture);
    if let Widget::ImageButton(b) = &mut tree.get_mut(id).widget {
        b.border = Some(tex);
        b.border_frame = frame;
    }
}

// ---- UIColoredImageButton (UIColoredImageButton.cs) ----

/// `UIColoredImageButton`: a category panel (small or large) with a texture on it, a hover border, a selection highlight and
/// an optional middle texture.
#[derive(Clone, Debug, PartialEq)]
pub struct ColoredImageButton {
    pub back_panel: Tex,
    pub texture: Option<Tex>,
    pub middle: Option<Tex>,
    pub highlight: Tex,
    pub back_border: Tex,
    pub color: [u8; 4],
    pub visibility_active: f32,
    pub visibility_inactive: f32,
    pub selected: bool,
    pub hovered: bool,
}

impl ColoredImageButton {
    /// `DrawSelf` (UIColoredImageButton.cs 500-522): the panel at the centre (faded off the mouse), the border when hovered,
    /// the highlight when selected, the middle, then the texture in `_color`. Each is drawn at its own size's half as origin.
    fn draw_self(&self, dims: CalculatedStyle, hovering: bool, batch: &mut UiBatch) -> Result<(), UiError> {
        let position = [dims.x + dims.width / 2.0, dims.y + dims.height / 2.0];
        let half = |t: Tex| [t.size[0] as f32 / 2.0, t.size[1] as f32 / 2.0];
        let alpha = if hovering { self.visibility_active } else { self.visibility_inactive };
        batch.draw_at(self.back_panel.id, self.back_panel.size, None, position, color_mul([255; 4], alpha), 0.0, half(self.back_panel), [1.0; 2], 0, 0.0)?;
        if self.hovered {
            batch.draw_at(self.back_border.id, self.back_border.size, None, position, [255; 4], 0.0, half(self.back_border), [1.0; 2], 0, 0.0)?;
        }
        if self.selected {
            batch.draw_at(self.highlight.id, self.highlight.size, None, position, [255; 4], 0.0, half(self.highlight), [1.0; 2], 0, 0.0)?;
        }
        if let Some(m) = self.middle {
            batch.draw_at(m.id, m.size, None, position, [255; 4], 0.0, half(m), [1.0; 2], 0, 0.0)?;
        }
        if let Some(t) = self.texture {
            batch.draw_at(t.id, t.size, None, position, self.color, 0.0, half(t), [1.0; 2], 0, 0.0)?;
        }
        Ok(())
    }
}

/// `new UIColoredImageButton(texture, isSmall)`: the panel (small or category) gives the size.
pub fn new_colored_image_button(tree: &mut ElementTree, assets: &Assets, texture: &str, is_small: bool) -> NodeId {
    let (panel, border) = if is_small {
        ("Images/UI/CharCreation/SmallPanel", "Images/UI/CharCreation/SmallPanelBorder")
    } else {
        ("Images/UI/CharCreation/CategoryPanel", "Images/UI/CharCreation/CategoryPanelBorder")
    };
    let back = assets.get(panel);
    let b = ColoredImageButton {
        back_panel: back,
        texture: Some(assets.get(texture)),
        middle: None,
        highlight: assets.get("Images/UI/CharCreation/CategoryPanelHighlight"),
        back_border: assets.get(border),
        color: [255; 4],
        visibility_active: 1.0,
        visibility_inactive: 0.4,
        selected: false,
        hovered: false,
    };
    let id = new_widget(tree, "UIColoredImageButton", Widget::ColoredImageButton(b));
    set_size(tree, id, back.size[0] as f32, back.size[1] as f32);
    id
}

// ---- UIToggleImage (UIToggleImage.cs) ----

/// `UIToggleImage`: two frames of one texture (on and off), a click toggles it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToggleImage {
    pub texture: Tex,
    pub draw_width: i32,
    pub draw_height: i32,
    pub on_offset: [i32; 2],
    pub off_offset: [i32; 2],
    pub is_on: bool,
}

impl ToggleImage {
    /// `DrawSelf` (UIToggleImage.cs 1298-1315): the frame of the state at the element, white when hovered and silver otherwise.
    fn draw_self(&self, dims: CalculatedStyle, hovering: bool, batch: &mut UiBatch) -> Result<(), UiError> {
        let p = if self.is_on { self.on_offset } else { self.off_offset };
        let color = if hovering { [255, 255, 255, 255] } else { [192, 192, 192, 255] };
        let dst = [dims.x as i32, dims.y as i32, self.draw_width, self.draw_height];
        batch.draw_rect(self.texture.id, self.texture.size, Some([p[0], p[1], self.draw_width, self.draw_height]), dst, color)
    }

    /// `Toggle()`.
    pub fn toggle(&mut self) {
        self.is_on = !self.is_on;
    }

    /// `SetState(value)`.
    pub fn set_state(&mut self, value: bool) {
        self.is_on = value;
    }
}

/// `new UIToggleImage(texture, width, height, onTextureOffset, offTextureOffset)`.
pub fn new_toggle_image(tree: &mut ElementTree, assets: &Assets, texture: &str, width: i32, height: i32, on: [i32; 2], off: [i32; 2]) -> NodeId {
    let t = ToggleImage { texture: assets.get(texture), draw_width: width, draw_height: height, on_offset: on, off_offset: off, is_on: false };
    let id = new_widget(tree, "UIToggleImage", Widget::ToggleImage(t));
    set_size(tree, id, width as f32, height as f32);
    id
}

// ---- UIProgressBar (UIProgressBar.cs) ----

/// `UIProgressBar`: a bar whose inner child (a `UIInnerProgressBar`) is laid out at the visual progress each frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressBar {
    pub visual: f32,
    pub target: f32,
}

/// `UIInnerProgressBar`: the blue fill, a magic pixel stretched to the element (width by width, height / 1000).
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressInner {
    pub magic: Tex,
}

impl ProgressInner {
    fn draw_self(&self, dims: CalculatedStyle, batch: &mut UiBatch) -> Result<(), UiError> {
        batch.draw_at(self.magic.id, self.magic.size, None, dims.position(), [0, 0, 255, 255], 0.0, [0.0; 2], [dims.width, dims.height / 1000.0], 0, 0.0)
    }
}

/// `new UIProgressBar()`: the inner bar, height 100 percent, appended.
pub fn new_progress_bar(tree: &mut ElementTree, assets: &Assets) -> NodeId {
    let id = new_widget(tree, "UIProgressBar", Widget::ProgressBar(ProgressBar { visual: 0.0, target: 0.0 }));
    let inner = new_widget(tree, "UIInnerProgressBar", Widget::ProgressInner(ProgressInner { magic: assets.get("Images/MagicPixel") }));
    tree.get_mut(inner).height.percent = 1.0;
    tree.recalculate(inner);
    tree.append(id, inner);
    id
}

/// `SetProgress(value)`: the target; the visual progress falls at once when the target is lower.
pub fn progress_bar_set_progress(tree: &mut ElementTree, id: NodeId, value: f32) {
    if let Widget::ProgressBar(p) = &mut tree.get_mut(id).widget {
        p.target = value;
        if value < p.visual {
            p.visual = value;
        }
    }
}

// ---- shared ----

/// Registers the class by name and makes its element with the widget data (no layout yet).
pub(crate) fn new_widget(tree: &mut ElementTree, class: &str, widget: Widget) -> NodeId {
    let kind = tree.kinds.register(class);
    let id = tree.new_element(class, kind);
    tree.get_mut(id).widget = widget;
    id
}

/// `Width.Set(pixels, 0)` and `Height.Set(pixels, 0)`.
pub(crate) fn set_size(tree: &mut ElementTree, id: NodeId, width: f32, height: f32) {
    let e = tree.get_mut(id);
    e.width = StyleDimension::new(width, 0.0);
    e.height = StyleDimension::new(height, 0.0);
}

// ---- UIHorizontalSeparator, UIVerticalSeparator, UICyclingImage, UIParticleLayer (misc.rs, 8b3b slice 1) ----

/// `new UIHorizontalSeparator(EdgeWidth, highlightSideUp)`: white, the texture of the side (`Separator1` or `Separator2`), and
/// the size of the texture. The constructor's `EdgeWidth` parameter does not reach the field (vanilla), so it stays 0.
pub fn new_horizontal_separator(tree: &mut ElementTree, assets: &Assets, highlight_side_up: bool) -> NodeId {
    let path = if highlight_side_up { "Images/UI/CharCreation/Separator1" } else { "Images/UI/CharCreation/Separator2" };
    let tex = assets.get(path);
    let s = Separator { texture: tex, color: [255; 4], edge_width: 0 };
    let id = new_widget(tree, "UIHorizontalSeparator", Widget::HSeparator(s));
    set_size(tree, id, tex.size[0] as f32, tex.size[1] as f32);
    id
}

/// `new UIVerticalSeparator()`: white, the one-pixel texture stretched by the layout.
pub fn new_vertical_separator(tree: &mut ElementTree, assets: &Assets) -> NodeId {
    let tex = assets.get("Images/UI/OnePixel");
    let s = Separator { texture: tex, color: [255; 4], edge_width: 0 };
    let id = new_widget(tree, "UIVerticalSeparator", Widget::VSeparator(s));
    set_size(tree, id, tex.size[0] as f32, tex.size[1] as f32);
    id
}

/// `new UICyclingImage(textures)`: `FramesPerCycle` 45, the first texture (the element takes its size).
pub fn new_cycling_image(tree: &mut ElementTree, assets: &Assets, frames: &[&str]) -> NodeId {
    let tex: Vec<Tex> = frames.iter().map(|f| assets.get(f)).collect();
    let first = tex[0];
    let image = Image {
        texture: first,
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
    let c = CyclingImage { image, frames: tex, frames_per_cycle: 45, current: 0, counted: 0 };
    let id = new_widget(tree, "UICyclingImage", Widget::CyclingImage(c));
    set_size(tree, id, first.size[0] as f32, first.size[1] as f32);
    id
}

/// `new UIParticleLayer()`: no mouse interaction (the constructor sets `IgnoresMouseInteraction`), no particles.
pub fn new_particle_layer(tree: &mut ElementTree) -> NodeId {
    let layer = ParticleLayer {
        settings: misc::ParticleSettings::default(),
        anchor_percents: [0.0; 2],
        anchor_pixels: [0.0; 2],
        particles: Vec::new(),
    };
    let id = new_widget(tree, "UIParticleLayer", Widget::ParticleLayer(layer));
    tree.get_mut(id).ignores_mouse = true;
    id
}

/// The element's `OnUpdate` and its widget's update before the children: vanilla's `UIElement.Update` runs `OnUpdate` first.
fn update_before_children(tree: &mut ElementTree, id: NodeId) {
    if matches!(tree.get(id).widget, Widget::ParticleLayer(_)) {
        misc::particle_update(tree, id);
    }
}

/// The widget's update after the children (`UICyclingImage.Update` counts after `base.Update`).
fn update_after_children(tree: &mut ElementTree, id: NodeId) {
    if matches!(tree.get(id).widget, Widget::CyclingImage(_)) {
        misc::cycling_update(tree, id);
    }
}

/// `UIElement.Update` over the tree (the state's update, the last step of `UserInterface.Update`): each element's update
/// before its children, the children in order, then its update after them.
pub fn update_tree(tree: &mut ElementTree, id: NodeId, _input: &FrameInput) {
    update_before_children(tree, id);
    let children = tree.get(id).children().to_vec();
    for c in children {
        update_tree(tree, c, _input);
    }
    update_after_children(tree, id);
}
