//! The UI core of the port (plan 70, step 8b2): the element tree and its layout (`tree`), the styles, alignment and snap
//! points (`style`). The sprite layer that draws it is `trs_render::ui`. Events and the layer list follow in 8b2 slice 3.

pub mod style;
pub mod tree;

pub use style::{clamp, Alignment, CalculatedStyle, Rect, SnapPoint, StyleDimension};
pub use tree::{ElementTree, Element, KindId, KindRegistry, NodeId, KIND_ELEMENT, KIND_LIST, KIND_STATE};
