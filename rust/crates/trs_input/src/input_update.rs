//! The per-tick input update of `PlayerInput` (plan 71, 9a4b): `UpdateInput`, `UpdateMainMouse`, `MouseInput`,
//! `KeyboardInput` (with `blockKey` and the Alt+Tab rule), `PostInput`, the screen and navigator caches, the zoom
//! functions (`SetZoom_*`) and `UpdateHousingCursor`.
//!
//! The C# line numbers are `pristine/Terraria/GameInput/PlayerInput.cs` unless noted. The caller's values (`Main`,
//! `FocusHelper`, `DebugOptions`, `UILinkPointNavigator`, the view matrices) come in through `InputEnv` and the
//! side effects go out through `InputEnv::effects`, as in `input_state`.
//!
//! The gamepad part (`GamePadInput` 976-1394, `HandleDpadSnap` 1718-1784) is plan 71, 9a5; the dead zones and the stick
//! bits are in `gamepad.rs`.
//!
//! Per tick (vanilla, Main.cs 18572-18584): `UpdateInput` runs first and reads the keyboard state of the previous
//! tick; then `oldKeyState = keyState` and `keyState = Keyboard.GetState()` (only while the window has focus). So the
//! keys read at tick N are processed at tick N+1. `run_input_tick` does both halves in that order.

use crate::enums::{CursorMode, InputMode};
use crate::input_state::{get_pressed_keys, InputEffect, InputEnv, InputState, ItemFacts, Mat4, MouseState};
use crate::key_config::KeyConfiguration;
use crate::profile::{ButtonControlMode, PlayerInputProfile};
use crate::raw_input::{first_connected, RawInput};
use crate::triggers::TriggersPack;
use crate::xna::GAMEPAD_LOOP_SKIP_MASK;
use crate::xna_gen::{Keys, BUTTON_NAMES};

/// The mouse button names `MouseInput` adds to `MouseKeys`, in the order of `MouseInfo`'s buttons (Left, Right, Middle,
/// XButton1, XButton2), PlayerInput.cs 1423-1446.
pub const MOUSE_KEY_NAMES: [&str; 5] = ["Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5"];

/// `MathHelper.Clamp(value, min, max)` for floats: `value < min ? min : value`, then `value > max ? max : value`.
fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    let v = if value < min { min } else { value };
    if v > max {
        max
    } else {
        v
    }
}

/// `Utils.Clamp(int, int, int)`: `value < min ? min : value > max ? max : value`.
fn clamp_int(value: i32, min: i32, max: i32) -> i32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// `Vector2.Normalize` (XNA): zero stays zero; otherwise each component times `1 / sqrt(x*x + y*y)`.
fn normalize(v: (f32, f32)) -> (f32, f32) {
    if v == (0.0, 0.0) {
        return v;
    }
    let squared = v.0 * v.0 + v.1 * v.1;
    let factor = 1.0f32 / ((squared as f64).sqrt() as f32);
    (v.0 * factor, v.1 * factor)
}

/// The `Buttons` the loop reads, in ascending value order (the order of `Enum.GetValues(typeof(Buttons))`).
fn gamepad_loop_buttons() -> Vec<(&'static str, u32)> {
    let mut list: Vec<(&'static str, u32)> = BUTTON_NAMES.to_vec();
    list.sort_by_key(|&(_, bit)| bit);
    list
}

/// `ItemSlot.IsABuildingItem` (ItemSlot.cs 4648-4655).
fn is_a_building_item(item: &ItemFacts) -> bool {
    if item.item_type > 0 && item.stack > 0 && item.use_style != 0 {
        return item.use_time > 0;
    }
    false
}

/// `Vector2.Transform(position, matrix)` (XNA): `x = X*M11 + Y*M21 + M41`, `y = X*M12 + Y*M22 + M42`. No divide by w.
pub fn transform_point2(p: (f32, f32), m: &Mat4) -> (f32, f32) {
    let x = p.0 * m[0][0] + p.1 * m[1][0] + m[3][0];
    let y = p.0 * m[0][1] + p.1 * m[1][1] + m[3][1];
    (x, y)
}

impl InputState {
    /// The whole per-tick input path, in the order vanilla runs it: `UpdateInput` (uses the keyboard state read on the
    /// previous tick), then the keyboard read of this tick (`oldKeyState = keyState; keyState = ...`, Main.cs 18583-18584).
    /// The focus rule of that read is here: the keys are kept only while `env.allow_input_processing` is set.
    /// `buttons_locked` is `PlayerInput._buttonsLocked` (owned by `InputProfiles`, 9a3b).
    pub fn run_input_tick(
        &mut self,
        profile: &PlayerInputProfile,
        triggers: &mut TriggersPack,
        buttons_locked: &mut Vec<String>,
        raw: &RawInput,
        env: &mut InputEnv,
    ) {
        self.update_input(profile, triggers, buttons_locked, raw, env);
        let read = if env.allow_input_processing { raw.keys.clone() } else { Vec::new() };
        env.old_key_state = std::mem::replace(&mut env.key_state, read);
    }

    /// `UpdateInput` (PlayerInput.cs 872-911). Does not read the keyboard: `env.key_state` is the state read before this
    /// tick (see `run_input_tick`). `raw.mouse` is the mouse read of this tick; the pads are read by `GamePadInput`.
    pub fn update_input(
        &mut self,
        profile: &PlayerInputProfile,
        triggers: &mut TriggersPack,
        buttons_locked: &mut Vec<String>,
        raw: &RawInput,
        env: &mut InputEnv,
    ) {
        self.settings.update_counters();
        triggers.reset();
        self.scroll_wheel_value_old = self.scroll_wheel_value;
        self.scroll_wheel_value = 0;
        self.gamepad_thumbstick_left = (0.0, 0.0);
        self.gamepad_thumbstick_right = (0.0, 0.0);
        // SteamDeckIsUsed is false (plan 71, decision D3), so only UsingGamepad is tested.
        self.grapple_and_interact_are_shared = self.using_gamepad()
            && profile.mode(InputMode::XBoxGamepad).do_grapple_and_interact_share_the_same_key();
        if self.in_building_mode && !self.using_gamepad() {
            self.exit_building_mode(false, env);
        }
        if self.can_release_rebinding_lock && self.navigator_rebinding_lock > 0 {
            self.navigator_rebinding_lock -= 1;
            triggers.current.used_movement_key = false;
            if self.navigator_rebinding_lock == 0 && self.memo_of_last_point != -1 {
                env.effects.push(InputEffect::ForceMoveTo(self.memo_of_last_point));
                self.memo_of_last_point = -1;
            }
        }
        self.can_release_rebinding_lock = true;
        self.verify_building_mode(env);
        self.mouse_input(raw, triggers, env);
        let keyboard = self.keyboard_input(profile, triggers, env);
        let gamepad = self.game_pad_input(profile, triggers, buttons_locked, raw, env);
        let num = u32::from(keyboard) | u32::from(gamepad);
        triggers.update();
        self.post_input(profile, triggers, env);
        self.scroll_wheel_delta = self.scroll_wheel_value - self.scroll_wheel_value_old;
        self.scroll_wheel_delta_for_ui = self.scroll_wheel_delta;
        self.writing_text = false;
        self.update_main_mouse(env);
        env.main_mouse_left = triggers.current.mouse_left();
        env.main_mouse_right = triggers.current.mouse_right();
        self.cache_zoomable_values(env);
        if num != 0 {
            env.effects.push(InputEffect::ActionableInput);
        }
    }

    /// `GamePadInput` (PlayerInput.cs 976-1394, plan 71, 9a5). Returns whether a gamepad input was processed (`flag`).
    /// `buttons_locked` is `_buttonsLocked`; `raw.gamepads` gives the four pads and the first connected one is read.
    fn game_pad_input(
        &mut self,
        profile: &PlayerInputProfile,
        triggers: &mut TriggersPack,
        buttons_locked: &mut Vec<String>,
        raw: &RawInput,
        env: &mut InputEnv,
    ) -> bool {
        // 979: the wheel gets the gamepad scroll before anything else.
        self.scroll_wheel_value += self.gamepad_scroll_value;
        // 981-991: the first connected pad of four (`GamePad.GetState(i)` for i in 0..4).
        let pad = match first_connected(&raw.gamepads) {
            Some(pad) => pad.clone(),
            None => return false,
        };
        if env.block_gamepads_entirely {
            return false;
        }
        if !env.allow_input_processing_for_gamepad() {
            return false;
        }
        let lp = env.local_player.clone();
        let item: ItemFacts = lp.inventory.get(lp.selected_item).copied().unwrap_or_default();
        let flag3 = env.ui_link_available && !self.in_building_mode();
        // 1002-1011: the input mode. The fancy UI check is last and only evaluated when the rest is false.
        let mut input_mode = InputMode::XBoxGamepad;
        if env.game_menu || flag3 || lp.talk_npc != -1 || lp.sign != -1 || env.ingame_fancy_ui_can_cover {
            input_mode = InputMode::XBoxGamepadUI;
        }
        if !env.game_menu && self.in_building_mode() {
            input_mode = InputMode::XBoxGamepad;
        }
        let mut flag = false;
        if self.current_input_mode() == InputMode::XBoxGamepad && input_mode == InputMode::XBoxGamepadUI {
            flag = true;
        }
        if self.current_input_mode() == InputMode::XBoxGamepadUI && input_mode == InputMode::XBoxGamepad {
            flag = true;
        }
        if flag {
            self.set_current_input_mode(input_mode, env);
        }
        let key_config: &KeyConfiguration = profile.mode(input_mode);
        let menu_or_options = env.game_menu || env.ingame_options_window;

        // 1028-1053: the button loop. Bits in GAMEPAD_LOOP_SKIP_MASK are skipped (sticks and triggers); a held button
        // that is not locked is processed; a released one unlocks (List.Remove drops the first occurrence).
        for &(name, bit) in gamepad_loop_buttons().iter() {
            if GAMEPAD_LOOP_SKIP_MASK & bit != 0 {
                continue;
            }
            let locked = buttons_locked.iter().any(|n| n == name);
            if pad.buttons & bit != 0 {
                if !locked {
                    if self.check_rebinding_process_gamepad() {
                        return false;
                    }
                    key_config.process_key(&mut triggers.current, name, input_mode, menu_or_options);
                    flag = true;
                }
            } else if let Some(position) = buttons_locked.iter().position(|n| n == name) {
                buttons_locked.remove(position);
            }
        }

        // 1055-1058: the stick values, with the profile's inversion (ToDirectionInt(false) is -1, so an inverted axis
        // is multiplied by -1 and a normal one by 1; the Y axis is flipped once more by the (1, -1) factor).
        let invert = |inverted: bool| if inverted { -1.0f32 } else { 1.0f32 };
        let left = (
            pad.left_stick.0 * 1.0f32 * invert(profile.left_thumbstick_invert_x),
            pad.left_stick.1 * -1.0f32 * invert(profile.left_thumbstick_invert_y),
        );
        let right = (
            pad.right_stick.0 * 1.0f32 * invert(profile.right_thumbstick_invert_x),
            pad.right_stick.1 * -1.0f32 * invert(profile.right_thumbstick_invert_y),
        );
        self.gamepad_thumbstick_left = left;
        self.gamepad_thumbstick_right = right;
        let vector_right = normalize(right);
        let vector_left = normalize(left);

        let mut num2 = 0.6f32;
        let triggers_deadzone = profile.triggers_deadzone;
        if input_mode == InputMode::XBoxGamepadUI {
            num2 = 0.4;
            if self.gamepad_allow_scrolling {
                self.gamepad_scroll_value -= (right.1 * 16.0) as i32;
            }
            self.gamepad_allow_scrolling = false;
        }

        // 1072-1100: the stick directions. The direction test is the dot product of the normalised vector with the axis
        // (`Vector2.Dot(-UnitX, v)` is `-v.x`), and the dead zone test is on the processed value (the double dead zone
        // as vanilla: the processed value against the profile's dead zone).
        let (ldz_x, ldz_y) = (profile.left_thumbstick_deadzone_x, profile.left_thumbstick_deadzone_y);
        let (rdz_x, rdz_y) = (profile.right_thumbstick_deadzone_x, profile.right_thumbstick_deadzone_y);
        let directions = [
            (-vector_left.0 >= num2 && left.0 < 0.0 - ldz_x, "LeftThumbstickLeft"),
            (vector_left.0 >= num2 && left.0 > ldz_x, "LeftThumbstickRight"),
            (-vector_left.1 >= num2 && left.1 < 0.0 - ldz_y, "LeftThumbstickUp"),
            (vector_left.1 >= num2 && left.1 > ldz_y, "LeftThumbstickDown"),
            (-vector_right.0 >= num2 && right.0 < 0.0 - rdz_x, "RightThumbstickLeft"),
            (vector_right.0 >= num2 && right.0 > rdz_x, "RightThumbstickRight"),
            (-vector_right.1 >= num2 && right.1 < 0.0 - rdz_y, "RightThumbstickUp"),
            (vector_right.1 >= num2 && right.1 > rdz_y, "RightThumbstickDown"),
        ];
        for (active, name) in directions {
            if active {
                if self.check_rebinding_process_gamepad() {
                    return false;
                }
                key_config.process_key(&mut triggers.current, name, input_mode, menu_or_options);
                flag = true;
            }
        }

        // 1102-1126: the triggers, against the profile's trigger dead zone (the Steam Deck branch is out, D3).
        if pad.triggers.0 > triggers_deadzone {
            if self.check_rebinding_process_gamepad() {
                return false;
            }
            key_config.process_key(&mut triggers.current, "LeftTrigger", input_mode, menu_or_options);
            flag = true;
        }
        if pad.triggers.1 > triggers_deadzone {
            if self.check_rebinding_process_gamepad() {
                return false;
            }
            key_config.process_key(&mut triggers.current, "RightTrigger", input_mode, menu_or_options);
            flag = true;
        }

        // 1128-1136: the pan control for the scope.
        let mut flag5 = lp.scope;
        let pan = profile.pan_control_gamepad;
        if pan == ButtonControlMode::OFF_ALWAYS {
            flag5 = false;
        }
        if pan == ButtonControlMode::CLICK {
            flag5 &= lp.has_click_pan_on;
        }
        if pan == ButtonControlMode::HOLD {
            flag5 &= triggers.current.mouse_right();
        }

        // 1137-1162: the reach of the cursor (flag6 is the whole-screen range).
        let mut flag6 = item.gamepad_whole_screen_use_range || flag5;
        let mut flag7 = false;
        let flag8 = !env.game_menu && !flag3 && env.smart_cursor_wanted_gamepad;
        let num3 = lp.ruler_grid && lp.builder_acc_status[1] == 0;
        let flag9 = lp.ruler_line && lp.builder_acc_status[0] == 0;
        let flag10 = num3 || flag9;
        if !flag8 && flag10 {
            flag6 = true;
        }
        let mut num4 = item.tile_boost + item.gamepad_extra_range;
        if lp.yoyo_string && item.yoyo_set {
            num4 += 5;
        } else if item.create_tile < 0 && item.create_wall <= 0 && item.shoot > 0 {
            num4 += 10;
        } else if lp.control_torch {
            num4 += 1;
        }
        if item.create_wall > 0 || item.create_tile > 0 || item.tile_wand > 0 {
            num4 += lp.block_range;
        }
        if flag6 {
            num4 += 30;
        }
        if lp.mount_active && lp.mount_type == 8 {
            num4 = 10;
        }

        let mut flag12 = false;
        if !InputState::cursor_is_busy(env) {
            let flag11 = env.map_fullscreen || (!env.game_menu && !flag3);
            let mut num5 = env.main_screen_width / 2;
            let mut num6 = env.main_screen_height / 2;
            if !env.map_fullscreen && flag11 && !flag6 {
                // Main.ReverseGravitySupport(player.Center - screenPosition).ToPoint(): (int) of each component.
                let sp = env.view.screen_position;
                let mut p = (lp.center.0 - sp.0, lp.center.1 - sp.1);
                if lp.grav_dir == -1.0 {
                    p.1 = env.main_screen_height as f32 - p.1 - 0.0;
                }
                num5 = p.0 as i32;
                num6 = p.1 as i32;
            }
            if lp.velocity == (0.0, 0.0) && left == (0.0, 0.0) && right == (0.0, 0.0) && flag8 {
                num5 += lp.direction * 10;
            }
            let m = env.view.game_view_zoom_m11;
            self.smart_select_size = (
                ((lp.tile_range_x * 16 + num4 * 16) as f32) * m,
                ((lp.tile_range_y * 16 + num4 * 16) as f32) * m,
            );
            if flag6 {
                let v = (env.main_screen_width.max(env.main_screen_height) / 2) as f32;
                self.smart_select_size = (v, v);
            }
            self.smart_select_center = (num5 as f32, num6 as f32);

            if right != (0.0, 0.0) && flag11 {
                let mut vector3 = (8.0f32, 8.0f32);
                if !env.game_menu && env.map_fullscreen {
                    vector3 = (16.0, 16.0);
                }
                if flag8 {
                    vector3 = (((lp.tile_range_x + num4) * 16) as f32, ((lp.tile_range_y + num4) * 16) as f32);
                    if flag6 {
                        let v = (env.main_screen_width.max(env.main_screen_height) / 2) as f32;
                        vector3 = (v, v);
                    }
                } else if !env.map_fullscreen && !item.mech {
                    let extra = num4 as f32 / 4.0;
                    vector3 = (vector3.0 + extra, vector3.1 + extra);
                }
                let m2 = env.view.game_view_zoom_m11;
                let vector4 = ((right.0 * vector3.0) * m2, (right.1 * vector3.1) * m2);
                let mut num7 = self.mouse_x - num5;
                let mut num8 = self.mouse_y - num6;
                if flag8 {
                    num7 = 0;
                    num8 = 0;
                }
                num7 += vector4.0 as i32;
                num8 += vector4.1 as i32;
                self.mouse_x = num7 + num5;
                self.mouse_y = num8 + num6;
                flag = true;
                flag7 = true;
                self.settings.set_cursor_mode(CursorMode::Gamepad, env.force_gamepad);
                flag12 = true;
            }

            let allow_secondary = self.settings.allow_secondary_gamepad_aim();
            if left != (0.0, 0.0) && flag11 {
                let mut num9 = 8.0f32;
                if !env.game_menu && env.map_fullscreen {
                    num9 = 3.0;
                }
                if env.map_fullscreen {
                    let vector5 = (left.0 * num9, left.1 * num9);
                    let k = 1.0f32 / env.map_fullscreen_scale;
                    env.map_fullscreen_pos.0 += (vector5.0 * num9) * k;
                    env.map_fullscreen_pos.1 += (vector5.1 * num9) * k;
                } else if !flag7 && env.smart_cursor_wanted_gamepad && allow_secondary {
                    let m3 = env.view.game_view_zoom_m11;
                    let mut vector6 = (
                        (left.0 * ((lp.tile_range_x + num4) * 16) as f32) * m3,
                        (left.1 * ((lp.tile_range_y + num4) * 16) as f32) * m3,
                    );
                    if flag6 {
                        let v = (env.main_screen_width.max(env.main_screen_height) / 2) as f32;
                        vector6 = (v * left.0, v * left.1);
                    }
                    let num10 = vector6.0 as i32;
                    let num11 = vector6.1 as i32;
                    self.mouse_x = num10 + num5;
                    self.mouse_y = num11 + num6;
                }
                flag = true;
            }

            if self.current_input_mode() == InputMode::XBoxGamepad || flag12 {
                self.handle_dpad_snap(triggers, env);
                if allow_secondary {
                    let mut num12 = self.mouse_x - num5;
                    let mut num13 = self.mouse_y - num6;
                    if !env.game_menu && !flag3 {
                        if flag6 && !env.map_fullscreen {
                            let num14 = 1.0f32;
                            let num15 = env.main_screen_width / 2;
                            let num16 = env.main_screen_height / 2;
                            num12 = clamp_f32(num12 as f32, (-num15) as f32 * num14, num15 as f32 * num14) as i32;
                            num13 = clamp_f32(num13 as f32, (-num16) as f32 * num14, num16 as f32 * num14) as i32;
                        } else {
                            let mut num17 = 0.0f32;
                            if item.create_tile >= 0 || item.create_wall > 0 || item.tile_wand >= 0 {
                                num17 = 0.5;
                            }
                            let m4 = env.view.game_view_zoom_m11;
                            let mut num18 = (0.0f32 - ((lp.tile_range_y + num4) as f32 - num17)) * 16.0 * m4;
                            let max = ((lp.tile_range_y + num4) as f32 - num17) * 16.0 * m4;
                            num18 -= (lp.height / 16 / 2 * 16) as f32;
                            num12 = clamp_f32(
                                num12 as f32,
                                (0.0f32 - ((lp.tile_range_x + num4) as f32 - num17)) * 16.0 * m4,
                                ((lp.tile_range_x + num4) as f32 - num17) * 16.0 * m4,
                            ) as i32;
                            num13 = clamp_f32(num13 as f32, num18, max) as i32;
                        }
                        if flag8 && (!flag || flag6) {
                            let num19 = if flag6 { 0.95f32 } else { 0.81f32 };
                            num12 = ((num12 as f32) * num19) as i32;
                            num13 = ((num13 as f32) * num19) as i32;
                        }
                    } else {
                        num12 = clamp_int(num12, -num5 + 10, num5 - 10);
                        num13 = clamp_int(num13, -num6 + 10, num6 - 10);
                    }
                    self.mouse_x = num12 + num5;
                    self.mouse_y = num13 + num6;
                }
            }
        }

        // 1164-1177: the mode and the cursor mode after the pad input.
        if flag {
            self.set_current_input_mode(input_mode, env);
        }
        if self.current_input_mode() != InputMode::XBoxGamepadUI && flag {
            self.prevent_cursor_mode_swapping_to_gamepad = true;
        }
        if !flag {
            self.prevent_cursor_mode_swapping_to_gamepad = false;
        }
        if self.current_input_mode() == InputMode::XBoxGamepadUI && flag && !self.prevent_cursor_mode_swapping_to_gamepad {
            self.settings.set_cursor_mode(CursorMode::Gamepad, env.force_gamepad);
        }
        flag
    }

    /// `HandleDpadSnap` (PlayerInput.cs 1718-1784, plan 71, 9a5): the four d-pad snap triggers move the cursor one reach
    /// step (per cooldown) from the current cursor position, through the caller's zoom and effect matrices.
    fn handle_dpad_snap(&mut self, triggers: &TriggersPack, env: &mut InputEnv) {
        let mut zero = (0.0f32, 0.0f32);
        let item = env.local_player.inventory.get(env.local_player.selected_item).copied().unwrap_or_default();
        for i in 0..4 {
            if env.game_menu || (env.ui_link_available && !self.in_building_mode()) {
                return;
            }
            let (flag, vector) = match i {
                0 => (triggers.current.dpad_mouse_snap1(), (0.0f32, -1.0f32)),
                1 => (triggers.current.dpad_mouse_snap2(), (1.0, 0.0)),
                2 => (triggers.current.dpad_mouse_snap3(), (0.0, 1.0)),
                _ => (triggers.current.dpad_mouse_snap4(), (-1.0, 0.0)),
            };
            if self.dpad_snap_cooldown[i] > 0 {
                self.dpad_snap_cooldown[i] -= 1;
            }
            if flag {
                if self.dpad_snap_cooldown[i] == 0 {
                    let mut num = 6;
                    if is_a_building_item(&item) {
                        num = item.use_time;
                    }
                    self.dpad_snap_cooldown[i] = num;
                    zero = (zero.0 + vector.0, zero.1 + vector.1);
                }
            } else {
                self.dpad_snap_cooldown[i] = 0;
            }
        }
        if zero != (0.0, 0.0) {
            env.smart_cursor_wanted_gamepad = false;
            let inverse = env.view.dpad_snap_matrix_inverse;
            let matrix = env.view.dpad_snap_matrix;
            let mouse_screen = (env.main_mouse_x as f32, env.main_mouse_y as f32);
            let v2 = transform_point2(mouse_screen, &inverse);
            zero.1 *= env.local_player.grav_dir;
            let sp = env.view.screen_position;
            let p = (v2.0 + zero.0 * 16.0 + sp.0, v2.1 + zero.1 * 16.0 + sp.1);
            // ToTileCoordinates (int >> 4), ToWorldCoordinates (x * 16 + 8), then minus screenPosition.
            let tile = ((p.0 as i32) >> 4, (p.1 as i32) >> 4);
            let world = (tile.0 as f32 * 16.0 + 8.0 - sp.0, tile.1 as f32 * 16.0 + 8.0 - sp.1);
            let v3 = transform_point2(world, &matrix);
            self.mouse_x = v3.0 as i32;
            self.mouse_y = v3.1 as i32;
            self.settings.set_cursor_mode(CursorMode::Gamepad, env.force_gamepad);
        }
    }

    /// `CheckRebindingProcessGamepad` (PlayerInput.cs 1598-1641), the part that runs without a rebinding in progress.
    /// The capture branch is the controls screen's, plan 71 step 9d1, and is not ported yet.
    fn check_rebinding_process_gamepad(&mut self) -> bool {
        self.can_release_rebinding_lock = false;
        if !self.currently_rebinding() {
            return self.navigator_rebinding_lock > 0;
        }
        unimplemented!("CheckRebindingProcessGamepad's capture branch (PlayerInput.cs 1605-1641) is plan 71, step 9d1");
    }

    /// `UpdateMainMouse` (PlayerInput.cs 914-920): the previous Main mouse is kept, the new one is `MouseX/Y`.
    pub fn update_main_mouse(&mut self, env: &mut InputEnv) {
        env.main_last_mouse_x = env.main_mouse_x;
        env.main_last_mouse_y = env.main_mouse_y;
        env.main_mouse_x = self.mouse_x;
        env.main_mouse_y = self.mouse_y;
    }

    /// `MouseInput` (PlayerInput.cs 1395-1436).
    fn mouse_input(&mut self, raw: &RawInput, triggers: &mut TriggersPack, env: &mut InputEnv) {
        let mut flag = false;
        self.mouse_info_old = self.mouse_info;
        self.mouse_keys.clear();
        if !env.allow_input_processing {
            // 1401-1405: buttons released, and the wheel is the raw value (both the current and the old one).
            self.mouse_info = MouseState {
                x: self.mouse_info.x,
                y: self.mouse_info.y,
                scroll_wheel_value: 0,
                buttons: [false; 5],
            };
            self.scroll_wheel_value = raw.mouse.scroll_wheel_value;
            self.scroll_wheel_value_old = raw.mouse.scroll_wheel_value;
            return;
        }
        self.mouse_info = raw.mouse;
        self.scroll_wheel_value += self.mouse_info.scroll_wheel_value;
        if env.force_gamepad {
            return;
        }
        if self.mouse_info.x != self.mouse_info_old.x
            || self.mouse_info.y != self.mouse_info_old.y
            || self.mouse_info.scroll_wheel_value != self.mouse_info_old.scroll_wheel_value
        {
            self.mouse_x = (self.mouse_info.x as f32 * self.raw_mouse_scale.0) as i32;
            self.mouse_y = (self.mouse_info.y as f32 * self.raw_mouse_scale.1) as i32;
            if !self.prevent_first_mouse_position_grab {
                flag = true;
                self.settings.set_cursor_mode(CursorMode::Mouse, env.force_gamepad);
            }
            self.prevent_first_mouse_position_grab = false;
        }
        for (i, name) in MOUSE_KEY_NAMES.iter().enumerate() {
            if self.mouse_info.buttons[i] {
                self.mouse_keys.push((*name).to_string());
                flag = true;
            }
        }
        if flag {
            self.set_current_input_mode(InputMode::Mouse, env);
            triggers.current.used_movement_key = false;
        }
    }

    /// `KeyboardInput` (PlayerInput.cs 1456-1543, the body of the Alt+Tab and blockKey rules included). Returns true when
    /// a keyboard or mouse-button key was processed. `Main.oldKeyState` is `env.old_key_state`.
    fn keyboard_input(&mut self, profile: &PlayerInputProfile, triggers: &mut TriggersPack, env: &mut InputEnv) -> bool {
        let mut flag = false; // a shift key is down
        let mut flag2 = false; // an alt key is down
        let mut pressed = get_pressed_keys(&env.key_state);
        // DebugKeys (1546) is empty.
        if pressed.is_empty() && self.mouse_keys.is_empty() {
            env.block_key = Keys::None.name().to_string();
            return false;
        }
        for k in &pressed {
            if *k == Keys::LeftShift || *k == Keys::RightShift {
                flag = true;
            } else if *k == Keys::LeftAlt || *k == Keys::RightAlt {
                flag2 = true;
            }
            // Main.ChromaPainter.PressKey: chroma is not ported.
        }
        if env.block_key != Keys::None.name() {
            let mut flag3 = false;
            for key in pressed.iter_mut() {
                if key.name() == env.block_key {
                    *key = Keys::None;
                    flag3 = true;
                }
            }
            if !flag3 {
                env.block_key = Keys::None.name().to_string();
            }
        }
        let mode = if env.game_menu && !self.writing_text { InputMode::KeyboardUI } else { InputMode::Keyboard };
        let key_config: &KeyConfiguration = profile.mode(mode);
        let mut list: Vec<String> = pressed.iter().map(|k| k.name().to_string()).collect();
        if self.writing_text {
            list.clear();
        }
        let count = list.len();
        list.extend(self.mouse_keys.iter().cloned());
        let mut flag4 = false;
        for l in 0..list.len() {
            if l < count && pressed[l] == Keys::None {
                continue;
            }
            let new_key = list[l].clone();
            // The Tab rule: `(flag && SocialAPI.Mode == SocialMode.Steam) | flag2`. Steam is not used (plan 71, no Steam),
            // so the Steam term is false and Tab is skipped while Alt is down.
            let skip_tab = list[l] == Keys::Tab.name() && flag2;
            if !skip_tab {
                if self.check_rebinding_process_keyboard() {
                    return false;
                }
                let old_down = l < count && env.old_key_state.contains(&pressed[l]);
                if l >= count || !old_down {
                    let menu_or_options = env.game_menu || env.ingame_options_window;
                    key_config.process_key(&mut triggers.current, &new_key, InputMode::Keyboard, menu_or_options);
                } else {
                    key_config.copy_key_state(&triggers.old, &mut triggers.current, &new_key);
                }
                if l >= count || pressed[l] != Keys::None {
                    flag4 = true;
                }
            }
        }
        let _ = flag; // only the Steam Tab term read the shift flag; it is false here.
        if flag4 {
            self.set_current_input_mode(InputMode::Keyboard, env);
        }
        flag4
    }

    /// `CheckRebindingProcessKeyboard` (PlayerInput.cs 1643-1691), the part that runs without a rebinding in progress: it
    /// clears `_canReleaseRebindingLock` and returns whether the navigator lock is still on. The capture branch (a
    /// rebinding in progress) is the controls screen's, plan 71 step 9d1, and is not ported yet.
    fn check_rebinding_process_keyboard(&mut self) -> bool {
        self.can_release_rebinding_lock = false;
        if !self.currently_rebinding() {
            return self.navigator_rebinding_lock > 0;
        }
        unimplemented!("CheckRebindingProcessKeyboard's capture branch (PlayerInput.cs 1652-1691) is plan 71, step 9d1");
    }

    /// `PostInput` (PlayerInput.cs 1694-1717).
    fn post_input(&mut self, profile: &PlayerInputProfile, triggers: &mut TriggersPack, env: &mut InputEnv) {
        let thumbs_zero = self.gamepad_thumbstick_left == (0.0, 0.0) && self.gamepad_thumbstick_right == (0.0, 0.0);
        let step = if env.smart_cursor_is_used && !env.ui_link_available && thumbs_zero { -0.05f32 } else { 0.05f32 };
        env.gamepad_cursor_alpha = clamp_f32(env.gamepad_cursor_alpha + step, 0.0, 1.0);
        if profile.hotbar_allows_radial() {
            let num = i32::from(triggers.current.hotbar_plus()) - i32::from(triggers.current.hotbar_minus());
            if self.hotbar_radial_should_be_used {
                match num {
                    1 => {
                        triggers.current.set_radial_hotbar(true);
                        triggers.just_released.set_radial_hotbar(false);
                    }
                    -1 => {
                        triggers.current.set_radial_quickbar(true);
                        triggers.just_released.set_radial_quickbar(false);
                    }
                    _ => {}
                }
            }
        }
        self.hotbar_radial_should_be_used = false;
    }

    /// `CacheZoomableValues` (PlayerInput.cs 930-934): the mouse and the screen size of this tick.
    pub fn cache_zoomable_values(&mut self, env: &InputEnv) {
        self.cache_original_input(env);
        self.cache_original_screen_dimensions(env);
    }

    /// `CacheMousePositionForZoom` (PlayerInput.cs 937-... : `(int)((float)Main.mouseX * 1f)`).
    pub fn cache_mouse_position_for_zoom(&mut self, env: &InputEnv) {
        let scale = 1.0f32;
        self.original_mouse_x = (env.main_mouse_x as f32 * scale) as i32;
        self.original_mouse_y = (env.main_mouse_y as f32 * scale) as i32;
    }

    /// `CacheOriginalInput` (PlayerInput.cs 2030-... region, private): the Main mouse and last mouse.
    fn cache_original_input(&mut self, env: &InputEnv) {
        self.original_mouse_x = env.main_mouse_x;
        self.original_mouse_y = env.main_mouse_y;
        self.original_last_mouse_x = env.main_last_mouse_x;
        self.original_last_mouse_y = env.main_last_mouse_y;
    }

    /// `CacheOriginalScreenDimensions` (PlayerInput.cs 941-946).
    pub fn cache_original_screen_dimensions(&mut self, env: &InputEnv) {
        self.original_screen_width = env.main_screen_width;
        self.original_screen_height = env.main_screen_height;
    }

    /// `NavigatorCachePosition` (PlayerInput.cs 2015-2019).
    pub fn navigator_cache_position(&mut self) {
        self.pre_ui_x = self.mouse_x;
        self.pre_ui_y = self.mouse_y;
    }

    /// `NavigatorUnCachePosition` (PlayerInput.cs 2021-2025).
    pub fn navigator_uncache_position(&mut self) {
        self.mouse_x = self.pre_ui_x;
        self.mouse_y = self.pre_ui_y;
    }

    /// `LockOnCachePosition` (PlayerInput.cs 2027-2031).
    pub fn lock_on_cache_position(&mut self) {
        self.pre_lock_on_x = self.mouse_x;
        self.pre_lock_on_y = self.mouse_y;
    }

    /// `LockOnUnCachePosition` (PlayerInput.cs 2033-2037).
    pub fn lock_on_uncache_position(&mut self) {
        self.mouse_x = self.pre_lock_on_x;
        self.mouse_y = self.pre_lock_on_y;
    }

    /// `SetZoom_UI` (PlayerInput.cs 2525-2528): the cache scaled by `1 / Main.UIScale`.
    pub fn set_zoom_ui(&self, env: &mut InputEnv) {
        self.set_zoom_scaled(1.0f32 / env.ui_scale, env);
    }

    /// `SetZoom_Background` (PlayerInput.cs 2530-2533): the cache scaled by `1 / BackgroundViewMatrix.RenderZoom.X`.
    pub fn set_zoom_background(&self, env: &mut InputEnv) {
        self.set_zoom_scaled(1.0f32 / env.view.background_render_zoom_x, env);
    }

    /// `SetZoom_World` (PlayerInput.cs 2535-2539).
    pub fn set_zoom_world(&self, env: &mut InputEnv) {
        self.set_zoom_unscaled(env);
        self.set_zoom_mouse_in_world(env);
    }

    /// `SetZoom_Unscaled` (PlayerInput.cs 2541-2550).
    pub fn set_zoom_unscaled(&self, env: &mut InputEnv) {
        env.main_last_mouse_x = self.original_last_mouse_x;
        env.main_last_mouse_y = self.original_last_mouse_y;
        env.main_mouse_x = self.original_mouse_x;
        env.main_mouse_y = self.original_mouse_y;
        env.main_screen_width = self.original_screen_width;
        env.main_screen_height = self.original_screen_height;
    }

    /// `SetZoom_MouseInWorld` (PlayerInput.cs 2552-2566): the cached mouse, relative to the screen centre, scaled by the
    /// game view's render zoom. The float operations keep the C# order.
    pub fn set_zoom_mouse_in_world(&self, env: &mut InputEnv) {
        let sp = env.view.screen_position;
        let center = (sp.0 + env.main_screen_width as f32 / 2.0, sp.1 + env.main_screen_height as f32 / 2.0);
        let mouse = (sp.0 + self.original_mouse_x as f32, sp.1 + self.original_mouse_y as f32);
        let last = (sp.0 + self.original_last_mouse_x as f32, sp.1 + self.original_last_mouse_y as f32);
        let v4 = (mouse.0 - center.0, mouse.1 - center.1);
        let v5 = (last.0 - center.0, last.1 - center.1);
        let num = 1.0f32 / env.view.game_view_render_zoom_x;
        // vector - Main.screenPosition + vector4 * num
        let v6 = ((center.0 - sp.0) + v4.0 * num, (center.1 - sp.1) + v4.1 * num);
        env.main_mouse_x = v6.0 as i32;
        env.main_mouse_y = v6.1 as i32;
        let v7 = ((center.0 - sp.0) + v5.0 * num, (center.1 - sp.1) + v5.1 * num);
        env.main_last_mouse_x = v7.0 as i32;
        env.main_last_mouse_y = v7.1 as i32;
    }

    /// `SetZoom_Scaled` (PlayerInput.cs 2568-2576, private).
    fn set_zoom_scaled(&self, scale: f32, env: &mut InputEnv) {
        env.main_last_mouse_x = (self.original_last_mouse_x as f32 * scale) as i32;
        env.main_last_mouse_y = (self.original_last_mouse_y as f32 * scale) as i32;
        env.main_mouse_x = (self.original_mouse_x as f32 * scale) as i32;
        env.main_mouse_y = (self.original_mouse_y as f32 * scale) as i32;
        env.main_screen_width = (self.original_screen_width as f32 * scale) as i32;
        env.main_screen_height = (self.original_screen_height as f32 * scale) as i32;
    }

    /// `Utils.ScreenToWorldPosition` (Utils.cs 1135): `Vector2.Transform(screen * UIScale, Invert(view)) + screenPosition`.
    pub fn screen_to_world_position(&self, screen: (f32, f32), env: &InputEnv) -> (f32, f32) {
        let scaled = (screen.0 * env.ui_scale, screen.1 * env.ui_scale);
        let t = transform_point2(scaled, &env.view.game_view_transform_inverse);
        (t.0 + env.view.screen_position.0, t.1 + env.view.screen_position.1)
    }

    /// `UpdateHousingCursor` (PlayerInput.cs 955-975). The normalised right stick (`vector`) is computed by vanilla and not
    /// used afterwards, so it is not computed here.
    pub fn update_housing_cursor(&mut self, env: &InputEnv) {
        if self.controller_housing_cursor_active(env) {
            let right = self.gamepad_thumbstick_right;
            let m = env.view.game_view_zoom_m11;
            if right != (0.0, 0.0) {
                // gamepadThumbstickRight * new Vector2(10f) * m
                let v3 = ((right.0 * 10.0) * m, (right.1 * 10.0) * m);
                self.housing_mouse_offset = (self.housing_mouse_offset.0 + v3.0, self.housing_mouse_offset.1 + v3.1);
            }
            let margin = 20.0f32;
            let max_screen = (env.main_screen_width as f32 - margin, env.main_screen_height as f32 - margin);
            let max = self.screen_to_world_position(max_screen, env);
            let min = self.screen_to_world_position((margin, margin), env);
            let value = self.housing_world_position(env);
            // Vector2.Clamp(value1: value, min, max): component-wise.
            let clamped = (clamp_f32(value.0, min.0, max.0), clamp_f32(value.1, min.1, max.1));
            self.set_housing_world_position(clamped, env);
        } else {
            self.housing_mouse_offset = (0.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::InputMode;
    use crate::input_state::{InputEffect, InputEnv, InputState, MouseState, ViewValues};
    use crate::player_input_profiles::InputProfiles;
    use crate::raw_input::RawInput;
    use crate::triggers::TriggersPack;
    use crate::xna_gen::Keys;

    /// The Custom profile (the Redigit preset) and an initialised triggers pack, as `PlayerInput.Initialize` leaves them.
    fn setup() -> (PlayerInputProfile, TriggersPack, InputState, InputEnv) {
        let mut profiles = InputProfiles::new();
        profiles.initialize(std::path::Path::new("."));
        let profile = profiles.current_profile().unwrap().clone();
        (profile, std::mem::take(&mut profiles.triggers), InputState::new(), InputEnv::default())
    }

    fn raw(mouse: MouseState) -> RawInput {
        RawInput { keys: Vec::new(), mouse, gamepads: Default::default() }
    }

    fn mouse(x: i32, y: i32, wheel: i32, buttons: [bool; 5]) -> MouseState {
        MouseState { x, y, scroll_wheel_value: wheel, buttons }
    }

    #[test]
    fn mouse_input_without_focus_releases_buttons_and_keeps_the_raw_wheel() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.allow_input_processing = true;
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw(mouse(10, 20, 0, [true, false, false, false, false])), &mut env);
        assert_eq!(s.mouse_keys, vec!["Mouse1".to_string()]);
        env.allow_input_processing = false;
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw(mouse(10, 20, 240, [true, false, false, false, false])), &mut env);
        assert!(s.mouse_keys.is_empty(), "MouseKeys cleared");
        assert_eq!(s.mouse_info.buttons, [false; 5]);
        assert_eq!(s.scroll_wheel_value, 240);
        assert_eq!(s.scroll_wheel_value_old, 240);
        assert_eq!(s.scroll_wheel_delta, 0);
    }

    #[test]
    fn mouse_buttons_map_to_mouse1_to_mouse5_in_order() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.allow_input_processing = true;
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw(mouse(0, 0, 0, [false; 5])), &mut env);
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw(mouse(0, 0, 0, [true, true, true, true, true])), &mut env);
        assert_eq!(s.mouse_keys, ["Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5"].map(String::from).to_vec());
    }

    #[test]
    fn raw_mouse_scale_truncates_the_scaled_position() {
        let (profile, mut triggers, mut s, mut env) = setup();
        s.raw_mouse_scale = (2.0, 0.5);
        env.allow_input_processing = true;
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw(mouse(7, 9, 0, [false; 5])), &mut env);
        assert_eq!((s.mouse_x, s.mouse_y), (14, 4), "(int)(9 * 0.5) truncates to 4");
    }

    #[test]
    fn first_mouse_position_grab_can_be_prevented() {
        let (profile, mut triggers, mut s, mut env) = setup();
        s.prevent_first_mouse_position_grab = true;
        env.allow_input_processing = true;
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw(mouse(50, 50, 0, [false; 5])), &mut env);
        assert_eq!((s.mouse_x, s.mouse_y), (50, 50), "MouseX is set before the grab check (PlayerInput.cs 1412-1422)");
        assert!(!s.prevent_first_mouse_position_grab, "the flag clears after one change");
        assert_eq!(s.current_input_mode(), InputMode::Keyboard);
    }

    #[test]
    fn force_gamepad_returns_before_the_mouse_position() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.force_gamepad = true;
        env.allow_input_processing = true;
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw(mouse(50, 50, 0, [true, false, false, false, false])), &mut env);
        assert_eq!((s.mouse_x, s.mouse_y), (0, 0));
        assert!(s.mouse_keys.is_empty(), "the button is not read under ForceGamepad");
    }

    #[test]
    fn block_key_removes_the_matching_key_and_clears_when_unmatched() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.allow_input_processing = true;
        env.block_key = "A".to_string();
        env.key_state = vec![Keys::A];
        assert!(s.keyboard_input(&profile, &mut triggers, &mut env) == false, "A is blocked: nothing processed");
        assert_eq!(env.block_key, "A", "the block stays while the key is still held");
        env.key_state = vec![Keys::D];
        s.keyboard_input(&profile, &mut triggers, &mut env);
        assert_eq!(env.block_key, "None", "an unmatched block is cleared");
    }

    #[test]
    fn alt_tab_skips_the_tab_key_only_while_alt_is_down() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.key_state = vec![Keys::Tab, Keys::LeftAlt];
        let processed = s.keyboard_input(&profile, &mut triggers, &mut env);
        assert!(processed, "Alt is processed");
        assert!(!triggers.current.map_style(), "Tab (MapStyle) is skipped with Alt down");
        let (profile2, mut triggers2, mut s2, mut env2) = setup();
        env2.key_state = vec![Keys::Tab];
        s2.keyboard_input(&profile2, &mut triggers2, &mut env2);
        assert!(triggers2.current.map_style(), "Tab alone is processed");
    }

    #[test]
    fn writing_text_ignores_the_keyboard_but_not_the_mouse_buttons() {
        let (profile, mut triggers, mut s, mut env) = setup();
        s.writing_text = true;
        env.key_state = vec![Keys::A];
        s.mouse_keys = vec!["Mouse1".to_string()];
        s.keyboard_input(&profile, &mut triggers, &mut env);
        assert!(!triggers.current.left(), "keys are cleared while writing");
        assert!(triggers.current.mouse_left(), "the mouse button still processes");
    }

    #[test]
    fn grapple_and_interact_share_flag_and_the_rebinding_lock_effect() {
        let (profile, mut triggers, mut s, mut env) = setup();
        s.navigator_rebinding_lock = 1;
        s.memo_of_last_point = 42;
        s.set_current_input_mode(InputMode::XBoxGamepad, &mut env);
        env.effects.clear();
        s.update_input(&profile, &mut triggers, &mut Vec::new(), &raw(MouseState::default()), &mut env);
        assert_eq!(s.navigator_rebinding_lock, 0);
        assert!(env.effects.contains(&InputEffect::ForceMoveTo(42)));
        assert_eq!(s.memo_of_last_point, -1);
        assert_eq!(s.grapple_and_interact_are_shared, profile.mode(InputMode::XBoxGamepad).do_grapple_and_interact_share_the_same_key());
    }

    #[test]
    fn actionable_input_is_queued_when_a_key_is_processed() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.allow_input_processing = true;
        // env.key_state is the read of the previous tick, so it is processed by this tick's UpdateInput.
        env.key_state = vec![Keys::A];
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw(MouseState::default()), &mut env);
        assert!(env.effects.contains(&InputEffect::ActionableInput));
        // This tick's keyboard read (empty here) is what the next tick processes.
        assert!(env.key_state.is_empty());
        assert_eq!(env.old_key_state, vec![Keys::A]);
    }

    #[test]
    fn post_input_gamepad_cursor_alpha_steps_and_clamps() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.smart_cursor_is_used = true;
        env.gamepad_cursor_alpha = 0.02;
        s.post_input(&profile, &mut triggers, &mut env);
        assert!((env.gamepad_cursor_alpha - 0.0).abs() < 1e-6 || env.gamepad_cursor_alpha == 0.0, "0.02 - 0.05 clamps to 0");
        env.smart_cursor_is_used = false;
        env.gamepad_cursor_alpha = 0.98;
        s.post_input(&profile, &mut triggers, &mut env);
        assert_eq!(env.gamepad_cursor_alpha, 1.0, "0.98 + 0.05 clamps to 1");
    }

    #[test]
    fn caches_and_zoom_functions_follow_the_csharp_formulas() {
        let (_profile, _triggers, mut s, mut env) = setup();
        env.main_mouse_x = 100;
        env.main_mouse_y = 50;
        env.main_last_mouse_x = 90;
        env.main_last_mouse_y = 40;
        env.main_screen_width = 800;
        env.main_screen_height = 600;
        s.cache_zoomable_values(&env);
        assert_eq!((s.original_mouse_x, s.original_last_mouse_y, s.original_screen_width), (100, 40, 800));
        env.ui_scale = 2.0;
        s.set_zoom_ui(&mut env);
        assert_eq!((env.main_mouse_x, env.main_mouse_y, env.main_screen_width, env.main_screen_height), (50, 25, 400, 300));
        assert_eq!((env.main_last_mouse_x, env.main_last_mouse_y), (45, 20));
        s.set_zoom_unscaled(&mut env);
        assert_eq!((env.main_mouse_x, env.main_screen_width), (100, 800));
    }

    #[test]
    fn set_zoom_mouse_in_world_with_zoom_two_and_no_screen_offset() {
        let (_profile, _triggers, mut s, mut env) = setup();
        env.main_screen_width = 800;
        env.main_screen_height = 600;
        env.view = ViewValues { game_view_render_zoom_x: 2.0, ..ViewValues::default() };
        s.original_mouse_x = 500; // 100 px right of centre (400)
        s.original_mouse_y = 400; // 100 px below centre (300)
        s.original_last_mouse_x = 400;
        s.original_last_mouse_y = 300;
        s.set_zoom_mouse_in_world(&mut env);
        // centre + (100 px) * (1 / zoom 2) = (400 + 50, 300 + 50) for the mouse; the last mouse is the centre.
        assert_eq!((env.main_mouse_x, env.main_mouse_y), (450, 350));
        assert_eq!((env.main_last_mouse_x, env.main_last_mouse_y), (400, 300));
    }

    #[test]
    fn navigator_and_lock_on_caches_round_trip() {
        let mut s = InputState::new();
        s.mouse_x = 33;
        s.mouse_y = 44;
        s.navigator_cache_position();
        s.mouse_x = 1;
        s.navigator_uncache_position();
        assert_eq!((s.mouse_x, s.mouse_y), (33, 44));
        s.lock_on_cache_position();
        s.mouse_x = 7;
        s.lock_on_uncache_position();
        assert_eq!(s.mouse_x, 33);
    }

    #[test]
    fn housing_cursor_is_zero_when_inactive_and_clamped_when_active() {
        let mut s = InputState::new();
        let mut env = InputEnv::default();
        s.housing_mouse_offset = (5.0, 5.0);
        s.update_housing_cursor(&env);
        assert_eq!(s.housing_mouse_offset, (0.0, 0.0), "not on a housing point: the offset resets");
        env.ui_link_current_point = 600;
        s.set_current_input_mode(InputMode::XBoxGamepadUI, &mut env);
        env.main_screen_width = 800;
        env.main_screen_height = 600;
        env.local_player.center = (1000.0, 1000.0);
        s.gamepad_thumbstick_right = (1.0, 0.0);
        s.update_housing_cursor(&env);
        // The offset moves by (10, 0) (right stick 1, zoom 1): the world position is (1010, 1000). It is clamped to the
        // screen (identity view, screen position 0): min (20, 20), max (780, 580). The offset becomes clamped - centre.
        assert_eq!(s.housing_mouse_offset, (780.0 - 1000.0, 580.0 - 1000.0));
    }

    #[test]
    fn transform_point2_uses_the_row_vector_convention() {
        let m: Mat4 = [[2.0, 0.0, 0.0, 0.0], [0.0, 3.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [5.0, 7.0, 0.0, 1.0]];
        assert_eq!(transform_point2((1.0, 1.0), &m), (2.0 + 5.0, 3.0 + 7.0));
        let _ = ViewValues::default();
        let _ = MouseState::default();
    }
}

#[cfg(test)]
mod gamepad_tests {
    use super::*;
    use crate::enums::InputMode;
    use crate::gamepad::gamepad_state;
    use crate::input_state::{InputEnv, InputState, MouseState};
    use crate::player_input_profiles::InputProfiles;
    use crate::raw_input::{GamepadState, PAD_COUNT};
    use crate::triggers::TriggersPack;

    fn setup() -> (PlayerInputProfile, TriggersPack, InputState, InputEnv) {
        let mut profiles = InputProfiles::new();
        profiles.initialize(std::path::Path::new("."));
        let profile = profiles.current_profile().unwrap().clone();
        (profile, std::mem::take(&mut profiles.triggers), InputState::new(), InputEnv::default())
    }

    fn pad(buttons: u32, left: (f32, f32), right: (f32, f32), triggers: (f32, f32)) -> GamepadState {
        gamepad_state(true, buttons, left, right, triggers)
    }

    /// A raw state with `pad` as pad `index` (the other three disconnected).
    fn raw_with(index: usize, pad: GamepadState) -> RawInput {
        let mut gamepads: [GamepadState; PAD_COUNT] = Default::default();
        gamepads[index] = pad;
        RawInput { keys: Vec::new(), mouse: MouseState::default(), gamepads }
    }

    const A: u32 = 0x1000;
    const B: u32 = 0x2000;
    const DPAD_UP: u32 = 0x0001;
    const NO_STICK: (f32, f32) = (0.0, 0.0);
    const NO_TRIGGER: (f32, f32) = (0.0, 0.0);

    fn tick(s: &mut InputState, profile: &PlayerInputProfile, triggers: &mut TriggersPack, locks: &mut Vec<String>, raw: &RawInput, env: &mut InputEnv) {
        env.allow_input_processing = true;
        s.run_input_tick(profile, triggers, locks, raw, env);
    }

    #[test]
    fn first_connected_pad_of_four_is_the_one_read() {
        let (profile, mut triggers, mut s, mut env) = setup();
        let mut raw = raw_with(0, pad(A, NO_STICK, NO_STICK, NO_TRIGGER));
        raw.gamepads[1] = pad(B, NO_STICK, NO_STICK, NO_TRIGGER);
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        assert!(triggers.current.key_bool("QuickMount"), "pad 0 (A) is read");
        assert!(!triggers.current.key_bool("MouseRight"), "pad 1 (B) is not read while pad 0 is connected");
    }

    #[test]
    fn a_disconnected_first_slot_is_skipped_for_the_next_connected_pad() {
        let (profile, mut triggers, mut s, mut env) = setup();
        let mut raw = RawInput { keys: Vec::new(), mouse: MouseState::default(), gamepads: Default::default() };
        // Slot 0 holds A but is disconnected; slot 2 is connected with B.
        raw.gamepads[0] = GamepadState { connected: false, buttons: A, ..GamepadState::default() };
        raw.gamepads[2] = pad(B, NO_STICK, NO_STICK, NO_TRIGGER);
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        assert!(!triggers.current.key_bool("QuickMount"));
        assert!(triggers.current.key_bool("MouseRight"), "the first connected pad (slot 2) is read");
    }

    #[test]
    fn block_gamepads_entirely_reads_nothing() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.block_gamepads_entirely = true;
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw_with(0, pad(A, (0.9, 0.0), NO_STICK, NO_TRIGGER)), &mut env);
        assert!(!triggers.current.key_bool("QuickMount"));
        assert_eq!(s.gamepad_thumbstick_left, (0.0, 0.0));
    }

    #[test]
    fn unfocused_pads_are_read_only_when_the_setting_allows_it() {
        let (profile, mut triggers, mut s, mut env) = setup();
        let raw = raw_with(0, pad(A, NO_STICK, NO_STICK, NO_TRIGGER));
        env.allow_input_processing = false;
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        assert!(!triggers.current.key_bool("QuickMount"), "unfocused and not allowed: nothing");
        env.allow_unfocused_input_on_gamepad = true;
        s.run_input_tick(&profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        assert!(triggers.current.key_bool("QuickMount"), "AllowUnfocusedInputOnGamepad lets it through");
    }

    #[test]
    fn the_button_loop_skips_the_stick_and_trigger_bits() {
        let (profile, mut triggers, mut s, mut env) = setup();
        // LeftThumbstickLeft (0x00200000) is in the skip mask: holding it as a button does not press Left.
        let raw = raw_with(0, pad(0x0020_0000, NO_STICK, NO_STICK, NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        assert!(!triggers.current.key_bool("Left"));
        assert!(!triggers.current.key_bool("Jump"));
    }

    #[test]
    fn a_held_locked_button_is_not_processed_and_a_release_drops_one_lock() {
        let (profile, mut triggers, mut s, mut env) = setup();
        let mut locks = vec!["A".to_string(), "A".to_string()];
        let held = raw_with(0, pad(A, NO_STICK, NO_STICK, NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut locks, &held, &mut env);
        assert!(!triggers.current.key_bool("QuickMount"), "locked: not processed");
        assert_eq!(locks.len(), 2, "held: the lock stays");
        let released = raw_with(0, pad(0, NO_STICK, NO_STICK, NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut locks, &released, &mut env);
        assert_eq!(locks, vec!["A".to_string()], "released: List.Remove drops the first occurrence only");
        tick(&mut s, &profile, &mut triggers, &mut locks, &released, &mut env);
        assert!(locks.is_empty());
        tick(&mut s, &profile, &mut triggers, &mut locks, &held, &mut env);
        assert!(triggers.current.key_bool("QuickMount"), "unlocked: the next press is processed");
    }

    #[test]
    fn profile_inversion_flips_the_processed_stick_and_the_direction() {
        let (mut profile, mut triggers, mut s, mut env) = setup();
        profile.left_thumbstick_invert_x = true;
        let raw = raw_with(0, pad(0, (0.5, 0.0), NO_STICK, NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        assert_eq!(s.gamepad_thumbstick_left.0, -0.5, "X is multiplied by -1 when inverted");
        assert!(triggers.current.key_bool("Left"), "the inverted stick reads as Left");
        assert!(!triggers.current.key_bool("Right"));
    }

    #[test]
    fn right_stick_scrolls_the_ui_once_per_allowance() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.ui_link_available = true;
        s.gamepad_allow_scrolling = true;
        // Raw stick up (+0.5) is processed to -0.5 (the Y flip, PlayerInput.cs 1055), so GamepadScrollValue -= (int)(-0.5 * 16)
        // gives +8 (PlayerInput.cs 1063-1070).
        let raw = raw_with(0, pad(0, NO_STICK, (0.0, 0.5), NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        assert_eq!(s.gamepad_scroll_value, 8);
        assert!(!s.gamepad_allow_scrolling, "the allowance is consumed");
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        assert_eq!(s.gamepad_scroll_value, 8, "no second scroll without the allowance");
    }

    #[test]
    fn the_cursor_moves_by_the_right_stick_and_is_clamped_to_the_reach_box() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.main_screen_width = 800;
        env.main_screen_height = 600;
        env.local_player.center = (400.0, 300.0);
        s.mouse_x = 478;
        s.mouse_y = 300;
        let raw = raw_with(0, pad(0, NO_STICK, (1.0, 0.0), NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        // 8 pixels per tick at full stick (vector3 = 8 with no item range), then clamped to 400 + 5 * 16 = 480.
        assert_eq!((s.mouse_x, s.mouse_y), (480, 300));
        assert_eq!(s.settings.current_cursor_mode, CursorMode::Gamepad);
    }

    #[test]
    fn the_smart_cursor_reach_moves_the_cursor_by_the_whole_reach_per_tick() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.main_screen_width = 800;
        env.main_screen_height = 600;
        env.local_player.center = (400.0, 300.0);
        env.smart_cursor_wanted_gamepad = true;
        s.mouse_x = 400;
        s.mouse_y = 300;
        let raw = raw_with(0, pad(0, NO_STICK, (1.0, 0.0), NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &raw, &mut env);
        // vector3 = ((tileRangeX + 0) * 16, (tileRangeY + 0) * 16) = (80, 48) (PlayerInput.cs 1296-1302), no clamp past 80.
        assert_eq!((s.mouse_x, s.mouse_y), (480, 300));
        assert_eq!(s.smart_select_size, (80.0, 48.0));
        assert_eq!(s.smart_select_center, (400.0, 300.0));
    }

    #[test]
    fn the_d_pad_snap_moves_one_tile_up_in_gamepad_mode_and_waits_out_its_cooldown() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.main_screen_width = 800;
        env.main_screen_height = 600;
        env.local_player.center = (400.0, 300.0);
        s.mouse_x = 400;
        s.mouse_y = 300;
        // Main.MouseScreen is the Main mouse (`env.main_mouse_*`), which the previous tick's UpdateMainMouse set to MouseX.
        env.main_mouse_x = 400;
        env.main_mouse_y = 300;
        s.set_current_input_mode(InputMode::XBoxGamepad, &mut env);
        let press = raw_with(0, pad(DPAD_UP, NO_STICK, NO_STICK, NO_TRIGGER));
        let none = raw_with(0, pad(0, NO_STICK, NO_STICK, NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &press, &mut env);
        assert_eq!((s.mouse_x, s.mouse_y), (408, 280), "tile (25, 17) centre (408, 280)");
        assert_eq!(s.dpad_snap_cooldown[0], 6);
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &press, &mut env);
        assert_eq!((s.mouse_x, s.mouse_y), (408, 280), "held: the cooldown (5) blocks the step");
        assert_eq!(s.dpad_snap_cooldown[0], 5);
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &none, &mut env);
        assert_eq!(s.dpad_snap_cooldown[0], 0, "a release clears the cooldown");
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &press, &mut env);
        assert_eq!((s.mouse_x, s.mouse_y), (408, 264), "the next press steps again from (408, 280)");
    }

    #[test]
    fn the_d_pad_snap_does_nothing_with_the_navigator_or_outside_gamepad_mode() {
        let (profile, mut triggers, mut s, mut env) = setup();
        env.main_screen_width = 800;
        env.main_screen_height = 600;
        env.local_player.center = (400.0, 300.0);
        s.mouse_x = 400;
        s.mouse_y = 300;
        // Keyboard mode: the snap is not reached (HandleDpadSnap runs only in XBoxGamepad or with a right-stick move).
        let press = raw_with(0, pad(DPAD_UP, NO_STICK, NO_STICK, NO_TRIGGER));
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &press, &mut env);
        assert_eq!((s.mouse_x, s.mouse_y), (400, 300));
        // The UI (navigator available): HandleDpadSnap returns at once; the d-pad is MenuUp there.
        let (profile, mut triggers, mut s, mut env) = setup();
        env.ui_link_available = true;
        s.mouse_x = 400;
        s.mouse_y = 300;
        s.set_current_input_mode(InputMode::XBoxGamepadUI, &mut env);
        tick(&mut s, &profile, &mut triggers, &mut Vec::new(), &press, &mut env);
        assert_eq!((s.mouse_x, s.mouse_y), (400, 300));
        assert!(triggers.current.key_bool("MenuUp"));
    }
}
