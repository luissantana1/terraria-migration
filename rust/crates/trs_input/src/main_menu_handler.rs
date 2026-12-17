//! `GamepadMainMenuHandler` (pristine/Terraria/UI/Gamepad/GamepadMainMenuHandler.cs 1-107): puts the link points of the
//! main menu page (1000) on the menu's item positions, and the page's default point on a moving point while the menu
//! is not ready (plan 71, step 9, sub-step 9c1b). The menu's drawing code (ported with 8g) fills `menu_item_positions`
//! and sets `last_drew` and `can_run` (C# statics written by the drawing code, here public fields).
//!
//! Writes that are not made here go to the `NavCx` out values: `Main.mouseX/Y` and `PlayerInput.MouseX/Y` (the
//! first item, when the gamepad is in use and the cursor is invisible) and `Main.menuFocus = -1` (`menu_focus`).

use crate::gamepad_ids_gen::{page, point};
use crate::link_navigator::{NavCx, UiLinkNavigator};

/// `GamepadMainMenuHandler`: its statics as fields.
#[derive(Clone, Debug, PartialEq)]
pub struct GamepadMainMenuHandler {
    /// `LastMainMenu` (-1 at start).
    pub last_main_menu: i32,
    /// `MenuItemPositions` (a list of at most the drawn items; capacity 20 in C#).
    pub menu_item_positions: Vec<(f32, f32)>,
    /// `LastDrew` (-1 at start): the menu mode the drawing code last drew.
    pub last_drew: i32,
    /// `CanRun` (false at start).
    pub can_run: bool,
    /// `MoveCursorOnNextRun` (false at start).
    pub move_cursor_on_next_run: bool,
}

impl Default for GamepadMainMenuHandler {
    fn default() -> Self {
        GamepadMainMenuHandler {
            last_main_menu: -1,
            menu_item_positions: Vec::with_capacity(20),
            last_drew: -1,
            can_run: false,
            move_cursor_on_next_run: false,
        }
    }
}

impl GamepadMainMenuHandler {
    /// `Update()`. Panics like the C# when page 1000 or one of its points 2000+i is missing.
    pub fn update(&mut self, nav: &mut UiLinkNavigator, cx: &mut NavCx) {
        let env = cx.env;
        if !self.can_run {
            let page = nav
                .page_mut(page::MAIN_MENU)
                .expect("KeyNotFoundException: UILinkPointNavigator.Pages[1000]");
            page.current_point = page.default_point;
            // `Math.Cos(t * (MathF.PI * 2f))` and `Math.Sin(t * (MathF.PI * 2f) * 2f)`, the products in single precision.
            let a = env.global_time_wrapped_hourly * (std::f32::consts::PI * 2.0);
            let cos_v = (a as f64).cos() as f32;
            let b = a * 2.0;
            let sin_v = (b as f64).sin() as f32;
            // `new Vector2(cos, sin) * new Vector2(30f, 15f) + Vector2.UnitY * 20f`
            let vx = cos_v * 30.0 + 0.0;
            let vy = sin_v * 15.0 + 20.0;
            // `new Vector2(Main.screenWidth, Main.screenHeight) / 2f + vector`
            let pos = (env.screen_width as f32 / 2.0 + vx, env.screen_height as f32 / 2.0 + vy);
            nav.set_position(cx.out, point::MAIN_MENU, pos, env.ui_scale);
            return;
        }
        if !env.game_menu || env.menu_ui_visible || self.last_drew != env.menu_mode {
            return;
        }
        let last_main_menu = self.last_main_menu;
        self.last_main_menu = env.menu_mode;
        match env.menu_mode {
            17 | 18 | 19 | 21 | 22 | 23 | 24 | 26 => {
                if self.menu_item_positions.len() >= 4 {
                    let item = self.menu_item_positions.remove(3);
                    if env.menu_mode == 17 {
                        self.menu_item_positions.insert(0, item);
                    }
                }
            }
            28 => {
                if self.menu_item_positions.len() >= 3 {
                    self.menu_item_positions.remove(1);
                }
            }
            _ => {}
        }
        if last_main_menu != env.menu_mode {
            let page = nav
                .page_mut(page::MAIN_MENU)
                .expect("KeyNotFoundException: UILinkPointNavigator.Pages[1000]");
            page.current_point = page.default_point;
        }
        let count = self.menu_item_positions.len();
        for i in 0..count {
            let item = self.menu_item_positions[i];
            let position = (item.0 * env.ui_scale, item.1 * env.ui_scale);
            let i = i as i32;
            if i == 0 && last_main_menu != self.last_main_menu && env.using_gamepad && env.invisible_cursor_for_gamepad {
                cx.out.mouse = Some((position.0 as i32, position.1 as i32));
                cx.out.menu_focus = Some(-1);
            }
            let page = nav
                .page_mut(page::MAIN_MENU)
                .expect("KeyNotFoundException: UILinkPointNavigator.Pages[1000]");
            let link = page
                .link_map
                .get_mut(point::MAIN_MENU + i)
                .unwrap_or_else(|| panic!("KeyNotFoundException: LinkMap[{}]", point::MAIN_MENU + i));
            link.position = position;
            link.up = if i == 0 { -1 } else { point::MAIN_MENU + i - 1 };
            link.left = point::END_LEFT;
            link.right = point::END_RIGHT;
            link.down = if i == count as i32 - 1 { point::END_DOWN } else { point::MAIN_MENU + i + 1 };
            let id = link.id;
            if self.move_cursor_on_next_run {
                self.move_cursor_on_next_run = false;
                nav.change_point(cx, id);
            }
        }
        self.menu_item_positions.clear();
    }
}
