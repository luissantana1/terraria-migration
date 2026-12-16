//! The UI core of the port (plan 70, step 8b2): the element tree and its layout (`tree`, `style`), the mouse events and the
//! interface's state (`input`, `user_interface`), the layer list (`layers`) and the ingame window switching (`ingame`). The
//! sprite layer that draws it is `trs_render::ui`.

pub mod buff_tooltip;
pub mod chat;
pub mod chat_glyph;
pub mod chat_helper;
pub mod chat_input;
pub mod chat_item;
pub mod chat_layer;
pub mod chat_box;
pub mod chat_command;
pub mod chat_message;
pub mod chat_monitor;
pub mod chat_tags;
pub mod crafting;
pub mod crafting_glow;
pub mod crafting_layout;
pub mod crafting_pips;
pub mod coin;
pub mod cursor;
pub mod draw;
pub mod equip;
pub mod fonts;
pub mod glow;
pub mod ingame;
pub mod inworld;
pub mod input;
pub mod interact_icon;
pub mod item_lines;
pub mod item_lines_part2;
pub mod item_lines_part3;
pub mod item_tooltip;
pub mod layers;
pub mod list;
pub mod misc;
pub mod mouse_over;
pub mod npc_chat;
pub mod npc_chat_buttons;
pub mod npc_chat_portrait;
pub mod npc_chat_panel;
pub mod npc_hover;
pub mod mouse_text;
pub mod slot;
pub mod sliders;
pub mod text;
pub mod textdraw;
pub mod style;
pub mod tree;
pub mod user_interface;
pub mod widgets;
pub mod you_died;

pub use input::{MouseEvent, MouseKind};
pub use layers::{Layer, LayerTable, ScaleType};
pub use style::{clamp, Alignment, CalculatedStyle, Rect, SnapPoint, StyleDimension};
pub use tree::{Element, ElementTree, KindId, KindRegistry, NodeId, KIND_ELEMENT, KIND_LIST, KIND_STATE};
pub use user_interface::{FrameInput, UserInterface};
