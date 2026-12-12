//! Vanilla's `UIElement` tree and layout (Terraria/UI/UIElement.cs), ported 1:1 (plan 70, 8b2 slice 2): `Append`, `Remove`,
//! `Recalculate` (the parent's inner rectangle, the margin, the padding), `GetDimensions`, the snap points, and the `UIState`
//! root. An element is an index into the arena (`NodeId`); its class is a `KindId` from the registry, so a mod adds kinds by
//! name (plan 70, §10 rule 4: element kinds are data).

use crate::style::{clamp, CalculatedStyle, SnapPoint, StyleDimension};

pub type NodeId = usize;
pub type KindId = u16;

/// The built-in kinds, in the registry's order. `LIST` is vanilla's `UIList`: its children are laid out with an unbounded
/// height (`UIElement.Recalculate`); the list's own methods are ported with the widgets (8b3a).
pub const KIND_ELEMENT: KindId = 0;
pub const KIND_STATE: KindId = 1;
pub const KIND_LIST: KindId = 2;
/// The inner list of a `UIList` (`UIList.UIInnerList`): it holds the items and culls them when drawn.
pub const KIND_INNER_LIST: KindId = 3;

/// The element kinds by name. Built-ins are registered first; a mod's kind gets the next id.
#[derive(Clone, Debug)]
pub struct KindRegistry {
    names: Vec<String>,
}

impl Default for KindRegistry {
    fn default() -> Self {
        KindRegistry { names: vec!["UIElement".into(), "UIState".into(), "UIList".into(), "UIInnerList".into()] }
    }
}

impl KindRegistry {
    pub fn name(&self, kind: KindId) -> Option<&str> {
        self.names.get(kind as usize).map(|s| s.as_str())
    }

    /// The id of a kind by name, registering it when it is new.
    pub fn register(&mut self, name: &str) -> KindId {
        if let Some(i) = self.names.iter().position(|n| n == name) {
            return i as KindId;
        }
        self.names.push(name.to_string());
        (self.names.len() - 1) as KindId
    }
}

/// One element: vanilla's fields that the layout reads, and the rectangles `Recalculate` leaves.
#[derive(Clone, Debug)]
pub struct Element {
    pub name: String,
    pub kind: KindId,
    pub parent: Option<NodeId>,
    children: Vec<NodeId>,
    pub top: StyleDimension,
    pub left: StyleDimension,
    pub width: StyleDimension,
    pub height: StyleDimension,
    pub max_width: StyleDimension,
    pub max_height: StyleDimension,
    pub min_width: StyleDimension,
    pub min_height: StyleDimension,
    /// `PaddingLeft`, `PaddingTop`, `PaddingRight`, `PaddingBottom`.
    pub padding: [f32; 4],
    /// `MarginLeft`, `MarginTop`, `MarginRight`, `MarginBottom`.
    pub margin: [f32; 4],
    pub h_align: f32,
    pub v_align: f32,
    /// Vanilla's `IgnoresMouseInteraction` and `PassThroughMouseInteraction`: hit testing skips or passes through the element.
    pub ignores_mouse: bool,
    pub passes_through_mouse: bool,
    /// The mouse events this element has handlers for (a bit per `MouseKind`): vanilla's `event != null` checks.
    pub listens: u16,
    /// `IsMouseHovering`, set by `MouseOver` and cleared by `MouseOut`.
    pub is_mouse_hovering: bool,
    /// The widget's data (plan 70, 8b3a): `Plain` for `UIElement` and `UIState`.
    pub widget: crate::widgets::Widget,
    /// `OverflowHidden`: the children are drawn through a scissor of the inner rectangle (plan 70, 8b3a).
    pub overflow_hidden: bool,
    /// The data of a `UIList` (plan 70, 8b3a); `None` for other elements.
    pub list: Option<crate::list::List>,
    inner: CalculatedStyle,
    dims: CalculatedStyle,
    outer: CalculatedStyle,
    snap_point: Option<SnapPoint>,
}

impl Element {
    fn new(name: &str, kind: KindId) -> Self {
        Element {
            name: name.to_string(),
            kind,
            parent: None,
            children: Vec::new(),
            top: StyleDimension::default(),
            left: StyleDimension::default(),
            width: StyleDimension::default(),
            height: StyleDimension::default(),
            max_width: StyleDimension::FILL,
            max_height: StyleDimension::FILL,
            min_width: StyleDimension::EMPTY,
            min_height: StyleDimension::EMPTY,
            padding: [0.0; 4],
            margin: [0.0; 4],
            h_align: 0.0,
            v_align: 0.0,
            ignores_mouse: false,
            passes_through_mouse: false,
            listens: 0,
            is_mouse_hovering: false,
            widget: crate::widgets::Widget::Plain,
            overflow_hidden: false,
            list: None,
            inner: CalculatedStyle::default(),
            dims: CalculatedStyle::default(),
            outer: CalculatedStyle::default(),
            snap_point: None,
        }
    }

    pub fn children(&self) -> &[NodeId] {
        &self.children
    }
}

/// The element arena and the screen it is laid out in. `screen` is `PlayerInput.OriginalScreenSize` and `ui_scale` is
/// `Main.UIScale` (the root's container is `UserInterface.GetDimensions`: the screen divided by the UI scale).
#[derive(Clone, Debug)]
pub struct ElementTree {
    nodes: Vec<Element>,
    pub kinds: KindRegistry,
    pub screen: [f32; 2],
    pub ui_scale: f32,
    /// The sounds the widgets asked for, in order (vanilla's `SoundEngine.PlaySound` by id; the mixer is 8g). Drained by the host.
    pub sounds: Vec<i32>,
    /// `UISliderBase`'s statics (the locked and aimed sliders, the set requests of the frame; sliders.rs).
    pub sliders: crate::sliders::SliderState,
}

impl ElementTree {
    pub fn new(screen: [f32; 2], ui_scale: f32) -> Self {
        ElementTree { nodes: Vec::new(), kinds: KindRegistry::default(), screen, ui_scale, sounds: Vec::new(), sliders: Default::default() }
    }

    pub fn get(&self, id: NodeId) -> &Element {
        &self.nodes[id]
    }

    pub fn get_mut(&mut self, id: NodeId) -> &mut Element {
        &mut self.nodes[id]
    }

    /// `new UIElement()`: detached, with vanilla's defaults.
    pub fn new_element(&mut self, name: &str, kind: KindId) -> NodeId {
        self.nodes.push(Element::new(name, kind));
        self.nodes.len() - 1
    }

    /// `new UIState()`: Width and Height at 100 percent, then `Recalculate` (vanilla's constructor).
    pub fn new_state(&mut self, name: &str) -> NodeId {
        let id = self.new_element(name, KIND_STATE);
        let e = &mut self.nodes[id];
        e.width.percent = 1.0;
        e.height.percent = 1.0;
        self.recalculate(id);
        id
    }

    /// `GetDimensions` of `UserInterface` (the container of a root element).
    pub fn active_dimensions(&self) -> CalculatedStyle {
        CalculatedStyle::new(0.0, 0.0, self.screen[0] / self.ui_scale, self.screen[1] / self.ui_scale)
    }

    /// `Append`: detaches the element from its old parent, attaches it, and recalculates it.
    pub fn append(&mut self, parent: NodeId, child: NodeId) {
        self.remove(child);
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.push(child);
        self.recalculate(child);
    }

    /// `Remove`: detaches the element from its parent, if it has one.
    pub fn remove(&mut self, id: NodeId) {
        if let Some(p) = self.nodes[id].parent {
            self.remove_child(p, id);
        }
    }

    /// `RemoveChild`.
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) {
        self.nodes[parent].children.retain(|&c| c != child);
        self.nodes[child].parent = None;
    }

    /// `RemoveAllChildren`.
    pub fn remove_all_children(&mut self, parent: NodeId) {
        let children = std::mem::take(&mut self.nodes[parent].children);
        for c in children {
            self.nodes[c].parent = None;
        }
    }

    /// `SetPadding(pixels)`.
    pub fn set_padding(&mut self, id: NodeId, pixels: f32) {
        self.nodes[id].padding = [pixels; 4];
    }

    /// `CopyStyle`: the layout fields of `from`, then `Recalculate`.
    pub fn copy_style(&mut self, id: NodeId, from: NodeId) {
        let src = self.nodes[from].clone();
        let e = &mut self.nodes[id];
        e.top = src.top;
        e.left = src.left;
        e.width = src.width;
        e.height = src.height;
        e.padding = src.padding;
        e.h_align = src.h_align;
        e.v_align = src.v_align;
        e.min_width = src.min_width;
        e.max_width = src.max_width;
        e.min_height = src.min_height;
        e.max_height = src.max_height;
        self.recalculate(id);
    }

    /// `Recalculate`: the parent's inner rectangle is the container (the screen for a root). A child of a list gets an
    /// unbounded height. Then the outer rectangle, the margin, the padding, and the children.
    pub fn recalculate(&mut self, id: NodeId) {
        // `UITextPanel.Recalculate` and `UITextBox`'s: SetText (the min sizes) before the base layout (text.rs).
        crate::text::before_recalculate(self, id);
        let mut parent_dims = match self.nodes[id].parent {
            None => self.active_dimensions(),
            Some(p) => self.nodes[p].inner,
        };
        if let Some(p) = self.nodes[id].parent {
            if self.nodes[p].kind == KIND_LIST {
                parent_dims.height = f32::MAX;
            }
        }
        let outer = self.dimensions_based_on_parent(id, parent_dims);
        self.nodes[id].outer = outer;
        let m = self.nodes[id].margin;
        let mut c = outer;
        c.x += m[0];
        c.y += m[1];
        c.width -= m[0] + m[2];
        c.height -= m[1] + m[3];
        self.nodes[id].dims = c;
        let p = self.nodes[id].padding;
        c.x += p[0];
        c.y += p[1];
        c.width -= p[0] + p[2];
        c.height -= p[1] + p[3];
        self.nodes[id].inner = c;
        self.recalculate_children(id);
        // `UIList.Recalculate`: after the base, the scroll bar is sized to the list.
        if self.nodes[id].kind == KIND_LIST && self.nodes[id].list.is_some() {
            crate::list::update_scrollbar(self, id);
        }
        // `UIParticleLayer.Recalculate`: after the base, the particles' anchor follows the element (misc.rs).
        crate::misc::after_recalculate(self, id);
    }

    /// `RecalculateChildren`: each child, in order. A `UIList` then lays out its items (`UIList.RecalculateChildren`).
    pub fn recalculate_children(&mut self, id: NodeId) {
        let children = self.nodes[id].children.clone();
        for c in children {
            self.recalculate(c);
        }
        if self.nodes[id].kind == KIND_LIST && self.nodes[id].list.is_some() {
            crate::list::recalculate_items(self, id);
        }
    }

    /// `GetDimensionsBasedOnParentDimensions`.
    fn dimensions_based_on_parent(&self, id: NodeId, parent: CalculatedStyle) -> CalculatedStyle {
        let e = &self.nodes[id];
        let mut result = CalculatedStyle::default();
        result.x = e.left.get_value(parent.width) + parent.x;
        result.y = e.top.get_value(parent.height) + parent.y;
        let min_w = e.min_width.get_value(parent.width);
        let max_w = e.max_width.get_value(parent.width);
        let min_h = e.min_height.get_value(parent.height);
        let max_h = e.max_height.get_value(parent.height);
        result.width = clamp(e.width.get_value(parent.width), min_w, max_w);
        result.height = clamp(e.height.get_value(parent.height), min_h, max_h);
        result.width += e.margin[0] + e.margin[2];
        result.height += e.margin[1] + e.margin[3];
        result.x += parent.width * e.h_align - result.width * e.h_align;
        result.y += parent.height * e.v_align - result.height * e.v_align;
        result
    }

    /// `GetDimensions`: the rectangle inside the margin (the element's box).
    pub fn dimensions(&self, id: NodeId) -> CalculatedStyle {
        self.nodes[id].dims
    }

    /// `GetInnerDimensions`: the rectangle inside the padding (where the children go).
    pub fn inner_dimensions(&self, id: NodeId) -> CalculatedStyle {
        self.nodes[id].inner
    }

    /// `GetOuterDimensions`: the rectangle including the margin.
    pub fn outer_dimensions(&self, id: NodeId) -> CalculatedStyle {
        self.nodes[id].outer
    }

    /// `SetSnapPoint(name, id, anchor, offset)`: anchor defaults to (0.5, 0.5), offset to (0, 0).
    pub fn set_snap_point(&mut self, id: NodeId, name: &str, snap_id: i32, anchor: Option<[f32; 2]>, offset: Option<[f32; 2]>) {
        let anchor = anchor.unwrap_or([0.5, 0.5]);
        let offset = offset.unwrap_or([0.0, 0.0]);
        self.nodes[id].snap_point = Some(SnapPoint::new(name, snap_id, anchor, offset));
    }

    /// `GetSnapPoint`: this element's point, calculated at its current rectangle.
    pub fn get_snap_point(&mut self, id: NodeId) -> Option<SnapPoint> {
        let dims = self.nodes[id].dims;
        let sp = self.nodes[id].snap_point.as_mut()?;
        sp.calculate(dims);
        Some(sp.clone())
    }

    /// `GetSnapPoints`: this element's point (if any), then its children's, depth first in child order.
    pub fn get_snap_points(&mut self, id: NodeId) -> Vec<SnapPoint> {
        let mut list = Vec::new();
        if let Some(p) = self.get_snap_point(id) {
            list.push(p);
        }
        let children = self.nodes[id].children.clone();
        for c in children {
            list.extend(self.get_snap_points(c));
        }
        list
    }

    /// `ExecuteRecursively`'s order: the element, then its children.
    pub fn walk(&self, id: NodeId, out: &mut Vec<NodeId>) {
        out.push(id);
        for &c in &self.nodes[id].children {
            self.walk(c, out);
        }
    }
}
