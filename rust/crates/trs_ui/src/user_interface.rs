//! Vanilla's `UserInterface` (Terraria/UI/UserInterface.cs): the current state, its history, the hover, the mouse clicks and
//! double clicks, the scroll wheel, and the 200 ms click disable after a state change (plan 70, 8b2 slice 3).
//! The mouse, the buttons, the scroll and the clock come in as a `FrameInput` (vanilla reads Main.mouseX, Main.mouseLeft,
//! PlayerInput.ScrollWheelDeltaForUI and the GameTime); the gamepad path (UILinkPointNavigator) is not ported yet (8g4).

use crate::input::{contains_point, dispatch, element_at, MouseEvent, MouseKind};
use crate::tree::{ElementTree, NodeId, KIND_STATE};

/// What vanilla reads at one `Update` or `SetState`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameInput {
    /// `Main.MouseScreen`.
    pub mouse: [f32; 2],
    pub left: bool,
    pub right: bool,
    /// `PlayerInput.ScrollWheelDeltaForUI` for this frame.
    pub scroll: i32,
    /// `GameTime.TotalGameTime` and `ElapsedGameTime`, in milliseconds.
    pub total_ms: f64,
    pub elapsed_ms: f64,
    /// `Main.gameMenu`, and `PlayerInput.IgnoreMouseInterface` (read only when not in the game menu).
    pub game_menu: bool,
    pub ignore_mouse_interface: bool,
}

const DOUBLE_CLICK_TIME: f64 = 500.0;
const STATE_CHANGE_CLICK_DISABLE_TIME: f64 = 200.0;
const MAX_HISTORY_SIZE: usize = 32;
const HISTORY_PRUNE_SIZE: usize = 4;

/// `InputPointerCache`: one per mouse button.
#[derive(Clone, Copy, Debug, Default)]
struct PointerCache {
    last_time_down: f64,
    was_down: bool,
    last_down: Option<NodeId>,
    last_clicked: Option<NodeId>,
}

impl PointerCache {
    /// `Clear()`: the clicks and the time, not `was_down`.
    fn clear(&mut self) {
        self.last_clicked = None;
        self.last_down = None;
        self.last_time_down = 0.0;
    }
}

#[derive(Clone, Copy)]
enum Button {
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub struct UserInterface {
    pub tree: ElementTree,
    current: Option<NodeId>,
    history: Vec<NodeId>,
    left: PointerCache,
    right: PointerCache,
    last_hover: Option<NodeId>,
    click_disabled_ms: f64,
    /// `_isStateDirty`: the state is laid out again before its next draw (the draw side reads it).
    pub is_state_dirty: bool,
    pub is_visible: bool,
    mouse_position: [f32; 2],
    /// The events of this interface, in the order the handlers ran. Cleared by the caller.
    pub events: Vec<MouseEvent>,
}

impl UserInterface {
    pub fn new(tree: ElementTree) -> Self {
        UserInterface {
            tree,
            current: None,
            history: Vec::new(),
            left: PointerCache::default(),
            right: PointerCache::default(),
            last_hover: None,
            click_disabled_ms: 0.0,
            is_state_dirty: false,
            is_visible: false,
            mouse_position: [0.0, 0.0],
            events: Vec::new(),
        }
    }

    pub fn current_state(&self) -> Option<NodeId> {
        self.current
    }

    pub fn history(&self) -> &[NodeId] {
        &self.history
    }

    /// `IsElementUnderMouse`: a visible interface whose hovered element is not a state.
    pub fn is_element_under_mouse(&self) -> bool {
        match self.last_hover {
            Some(h) if self.is_visible => self.tree.get(h).kind != KIND_STATE,
            _ => false,
        }
    }

    /// Whether the clicks are off now (the 200 ms guard after a state change, counted down by `elapsed_ms` in [`update`](Self::update)).
    pub fn clicks_disabled(&self) -> bool {
        self.click_disabled_ms > 0.0
    }

    /// `GetMousePosition` (the mouse part; the gamepad part is not ported).
    fn get_mouse_position(&mut self, input: &FrameInput) {
        self.mouse_position = input.mouse;
    }

    /// `ResetState`: the mouse is read, the buttons are taken as down or up, the hover is cleared (a `MouseOut` if there
    /// was one), the pointers are cleared, and the clicks stay disabled for 200 ms.
    fn reset_state(&mut self, input: &FrameInput) {
        self.get_mouse_position(input);
        self.left.was_down = input.left;
        self.right.was_down = input.right;
        if let Some(h) = self.last_hover {
            self.mouse_out(h);
        }
        self.left.clear();
        self.right.clear();
        self.last_hover = None;
        self.click_disabled_ms = self.click_disabled_ms.max(STATE_CHANGE_CLICK_DISABLE_TIME);
    }

    fn mouse_out(&mut self, node: NodeId) {
        let pos = self.mouse_position;
        dispatch(&mut self.tree, node, MouseKind::MouseOut, node, pos, None, &mut self.events);
    }

    /// `SetState`: nothing when the state is already current. Otherwise the history gets the state, the hover is cleared
    /// (a `MouseOut` with the previous mouse position), the state is switched, `ResetState` runs, and the new state is
    /// laid out.
    pub fn set_state(&mut self, state: Option<NodeId>, input: &FrameInput) {
        if state == self.current {
            return;
        }
        if let Some(s) = state {
            self.add_to_history(s);
        }
        if self.current.is_some() {
            if let Some(h) = self.last_hover {
                self.mouse_out(h);
            }
        }
        self.current = state;
        self.reset_state(input);
        if let Some(s) = state {
            self.is_state_dirty = true;
            self.tree.recalculate(s);
        }
        self.is_visible = self.current.is_some();
    }

    /// `GoBack`: the state before the current one becomes current, and the two history entries are removed (`SetState` adds
    /// it again).
    pub fn go_back(&mut self, input: &FrameInput) {
        if self.history.len() >= 2 {
            let state = self.history[self.history.len() - 2];
            let len = self.history.len();
            self.history.truncate(len - 2);
            self.set_state(Some(state), input);
        }
    }

    /// `AddToHistory`: at 32 entries the oldest 4 are dropped.
    fn add_to_history(&mut self, state: NodeId) {
        self.history.push(state);
        if self.history.len() > MAX_HISTORY_SIZE {
            self.history.drain(0..HISTORY_PRUNE_SIZE);
        }
    }

    /// `Update(gameTime)`, the mouse part: the element under the mouse (none while the interface ignores the mouse), the hover
    /// change, the clicks (none while disabled), the scroll wheel. The state's own `Update` (the `OnUpdate` events) is not run.
    pub fn update(&mut self, input: &FrameInput) {
        let Some(current) = self.current else {
            return;
        };
        let flag = !(!input.game_menu && input.ignore_mouse_interface);
        self.get_mouse_position(input);
        let under = if flag { element_at(&self.tree, current, self.mouse_position) } else { None };
        self.click_disabled_ms = (self.click_disabled_ms - input.elapsed_ms).max(0.0);
        let disabled = self.click_disabled_ms > 0.0;
        if under != self.last_hover {
            if let Some(h) = self.last_hover {
                self.mouse_out(h);
            }
            if let Some(u) = under {
                let pos = self.mouse_position;
                dispatch(&mut self.tree, u, MouseKind::MouseOver, u, pos, None, &mut self.events);
            }
            self.last_hover = under;
        }
        if !disabled {
            self.handle_click(Button::Left, input.total_ms, input.left && flag, under);
            self.handle_click(Button::Right, input.total_ms, input.right && flag, under);
        }
        if input.scroll != 0 {
            if let Some(u) = under {
                let pos = self.mouse_position;
                dispatch(&mut self.tree, u, MouseKind::ScrollWheel, u, pos, Some(input.scroll), &mut self.events);
            }
        }
        // `_currentState.Update(time)`: the element updates of the state (OnUpdate and the widgets' Update overrides).
        crate::widgets::update_tree(&mut self.tree, current, input);
    }

    fn cache_mut(&mut self, button: Button) -> &mut PointerCache {
        match button {
            Button::Left => &mut self.left,
            Button::Right => &mut self.right,
        }
    }

    /// `HandleClick`: a press on an element (a double click when it was the last click within 500 ms), and a release: a click
    /// when the release is on the element that was pressed, then the release event.
    fn handle_click(&mut self, button: Button, total_ms: f64, is_down: bool, mouse_element: Option<NodeId>) {
        let (down, up, click, double) = match button {
            Button::Left => (MouseKind::LeftDown, MouseKind::LeftUp, MouseKind::LeftClick, MouseKind::LeftDoubleClick),
            Button::Right => (MouseKind::RightDown, MouseKind::RightUp, MouseKind::RightClick, MouseKind::RightDoubleClick),
        };
        let pos = self.mouse_position;
        let was_down = self.cache_mut(button).was_down;
        let mut events = std::mem::take(&mut self.events);
        if is_down && !was_down && mouse_element.is_some() {
            let me = mouse_element.unwrap();
            self.cache_mut(button).last_down = Some(me);
            dispatch(&mut self.tree, me, down, me, pos, None, &mut events);
            let c = *self.cache_mut(button);
            if c.last_clicked == Some(me) && total_ms - c.last_time_down < DOUBLE_CLICK_TIME {
                dispatch(&mut self.tree, me, double, me, pos, None, &mut events);
                self.cache_mut(button).last_clicked = None;
            }
            self.cache_mut(button).last_time_down = total_ms;
        } else if !is_down && was_down && self.cache_mut(button).last_down.is_some() {
            let last_down = self.cache_mut(button).last_down.unwrap();
            let rect_hit = contains_point(&self.tree, last_down, pos);
            if rect_hit {
                dispatch(&mut self.tree, last_down, click, last_down, pos, None, &mut events);
                self.cache_mut(button).last_clicked = Some(last_down);
            }
            dispatch(&mut self.tree, last_down, up, last_down, pos, None, &mut events);
            self.cache_mut(button).last_down = None;
        }
        self.cache_mut(button).was_down = is_down;
        self.events = events;
    }
}
