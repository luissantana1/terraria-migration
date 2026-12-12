//! Vanilla's mouse events on elements (UIElement.cs: `LeftMouseDown` ... `ScrollWheel`, `UIMouseEvent`, `UIScrollWheelEvent`),
//! ported 1:1 (plan 70, 8b2 slice 3). An event runs the element's own handlers, then its parent's with the same event and
//! target (bubbling to the root). A handler is a listener in the registry: the element's `listens` bits say which kinds it has.

use crate::tree::{ElementTree, NodeId};

/// The mouse event kinds of `UIElement` (in vanilla's declaration order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKind {
    LeftDown = 0,
    LeftUp = 1,
    LeftClick = 2,
    LeftDoubleClick = 3,
    RightDown = 4,
    RightUp = 5,
    RightClick = 6,
    RightDoubleClick = 7,
    MouseOver = 8,
    MouseOut = 9,
    ScrollWheel = 10,
}

impl MouseKind {
    /// The bit of this kind in an element's `listens` mask.
    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }

    /// The name the event probe prints (`UiLayoutProbe.cs`, the handler names).
    pub fn name(self) -> &'static str {
        match self {
            MouseKind::LeftDown => "LeftDown",
            MouseKind::LeftUp => "LeftUp",
            MouseKind::LeftClick => "LeftClick",
            MouseKind::LeftDoubleClick => "LeftDoubleClick",
            MouseKind::RightDown => "RightDown",
            MouseKind::RightUp => "RightUp",
            MouseKind::RightClick => "RightClick",
            MouseKind::RightDoubleClick => "RightDoubleClick",
            MouseKind::MouseOver => "MouseOver",
            MouseKind::MouseOut => "MouseOut",
            MouseKind::ScrollWheel => "ScrollWheel",
        }
    }
}

/// One handler call: the listening element (`listeningElement`), the event's target, the mouse position of the event, and the
/// scroll value (`UIScrollWheelEvent` only).
#[derive(Clone, Debug, PartialEq)]
pub struct MouseEvent {
    pub kind: MouseKind,
    pub listening: NodeId,
    pub target: NodeId,
    pub mouse: [f32; 2],
    pub scroll: Option<i32>,
}

/// The event of `node` and its ancestors, in bubbling order. `MouseOver` and `MouseOut` set and clear `IsMouseHovering` on
/// each element they pass, before the handlers run (vanilla's `MouseOver` does `IsMouseHovering = true` first).
pub fn dispatch(
    tree: &mut ElementTree,
    node: NodeId,
    kind: MouseKind,
    target: NodeId,
    mouse: [f32; 2],
    scroll: Option<i32>,
    out: &mut Vec<MouseEvent>,
) {
    // The widget's override runs before the base (`event_pre`), then the base: the hover flag and the event, then the parent
    // (vanilla's `base.X(evt)` bubbles to the parent), then the widget's code after the base (`event_post`).
    crate::widgets::event_pre(tree, node, kind, target, mouse);
    match kind {
        MouseKind::MouseOver => tree.get_mut(node).is_mouse_hovering = true,
        MouseKind::MouseOut => tree.get_mut(node).is_mouse_hovering = false,
        _ => {}
    }
    if tree.get(node).listens & kind.bit() != 0 {
        out.push(MouseEvent { kind, listening: node, target, mouse, scroll });
    }
    if let Some(parent) = tree.get(node).parent {
        dispatch(tree, parent, kind, target, mouse, scroll, out);
    }
    crate::widgets::event_post(tree, node, kind, target, mouse);
    // `UIList.ScrollWheel` applies its own scroll after the base has bubbled to the parent.
    if kind == MouseKind::ScrollWheel {
        crate::list::event_post_scroll(tree, node, scroll.unwrap_or(0));
    }
}

/// `GetElementAt(point)`: the deepest element under the point. Children are tried last to first; the first one that contains
/// the point wins unless it passes the mouse through, in which case a lower child may replace it.
pub fn element_at(tree: &ElementTree, node: NodeId, point: [f32; 2]) -> Option<NodeId> {
    let mut found = None;
    for &child in tree.get(node).children().iter().rev() {
        let e = tree.get(child);
        if !e.ignores_mouse && contains_point(tree, child, point) {
            found = Some(child);
            if !e.passes_through_mouse {
                break;
            }
        }
    }
    if let Some(f) = found {
        return element_at(tree, f, point);
    }
    if tree.get(node).ignores_mouse {
        return None;
    }
    if contains_point(tree, node, point) {
        return Some(node);
    }
    None
}

/// `ContainsPoint`: the element's rectangle (`GetDimensions().ToRectangle()`) contains the point, truncated to whole pixels
/// (`Vector2.ToPoint`, which truncates: the probe's `prim topoint` lines).
pub fn contains_point(tree: &ElementTree, node: NodeId, point: [f32; 2]) -> bool {
    // `UIList.UIInnerList.ContainsPoint` is true for every point.
    if tree.get(node).kind == crate::tree::KIND_INNER_LIST {
        return true;
    }
    // `UIHorizontalSeparator.ContainsPoint` and `UIVerticalSeparator.ContainsPoint` are false.
    if matches!(tree.get(node).widget, crate::widgets::Widget::HSeparator(_) | crate::widgets::Widget::VSeparator(_)) {
        return false;
    }
    let r = tree.dimensions(node).to_rectangle();
    r.contains(point[0] as i32, point[1] as i32)
}
