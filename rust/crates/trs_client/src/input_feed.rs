//! The input layer's values for the UI draws (plan 71, 9f1): the caller structs of `trs_ui` that vanilla fills from
//! `PlayerInput`, `Main` and `UserInterface`, built from the input state of the tick.
//!
//! Each function takes the input layer's state (`InputState`, `InputEnv`, the trigger set) and returns the struct the
//! widget reads. A value the client does not own yet (the player's inventory, the radial bindings, the NPC rows, the
//! banner's tile probes, the `Main` statics that no input code writes) is a parameter: the caller passes it, with the
//! default named in the status. Nothing here draws or writes game state.
//!
//! Plan 71 wiring notes covered here: the `DrawInput` of `draw_tree` (`trs_ui::draw`), the `RadialInput` of the radial
//! hotbars (`trs_ui::radial_hotbars`, `RadialHotbars` at 9a8), the `BannerInput` of the house banners (9c1b, 8i),
//! the text draw's client values (`trs_ui::textdraw::TextInput`) and the cursor's mouse, smart and housing values.
//! The gamepad link points (`SetPosition` producers) are in `senders`/`links` and are not filled here.

use trs_input::input_state::{InputEnv, InputState};
use trs_input::input_update::transform_point2;
use trs_input::triggers::TriggersSet;
use trs_ui::draw::DrawInput;
use trs_ui::house_banners::{BannerInput, BannerNpc, TileProbe};
use trs_ui::radial_hotbars::{RadialInput, RadialItem, SelectionRadial};
use trs_ui::textdraw::TextInput;

/// `UserInterface.GetMousePosition` (UserInterface.cs 181-188): `Main.MouseScreen` (`mouseX`, `mouseY`), or the navigator's
/// point position while `PlayerInput.UsingGamepad`. `navigator_point` is `UILinkPointNavigator.GetPosition(CurrentPoint)`,
/// which the caller computes with the navigator's `GetPosition` (`trs_input::link_navigator`, 9c1b).
pub fn ui_mouse_position(state: &InputState, env: &InputEnv, navigator_point: (f32, f32)) -> [f32; 2] {
    if state.using_gamepad() {
        [navigator_point.0, navigator_point.1]
    } else {
        [env.main_mouse_x as f32, env.main_mouse_y as f32]
    }
}

/// `Utils.ToScreenPosition` (Utils.cs 1130-1133): `Vector2.Transform(world - Main.screenPosition, GameViewMatrix) / UIScale`.
pub fn to_screen_position(world: (f32, f32), env: &InputEnv) -> (f32, f32) {
    let sp = env.view.screen_position;
    let t = transform_point2((world.0 - sp.0, world.1 - sp.1), &env.view.game_view_transform);
    (t.0 / env.ui_scale, t.1 / env.ui_scale)
}

/// The `DrawInput` of `trs_ui::draw` (its doc in draw.rs): the interface's mouse, `Main.mouseLeft`,
/// `PlayerInput.Triggers.Current.MouseLeft`, `PlayerInput.IgnoreMouseInterface`, `PlayerInput.UsingGamepad`, and the text
/// draw's client values (`Main.mouseTextColor`, `Main.mouseX` and `mouseY`, `Main.GlobalTimeWrappedHourly`).
/// `mouse_text_color` and `glyph_time` are the client's (not input values): the caller passes them.
pub fn draw_input(
    state: &InputState,
    env: &InputEnv,
    triggers: &TriggersSet,
    navigator_point: (f32, f32),
    mouse_text_color: u8,
    glyph_time: f32,
) -> DrawInput {
    DrawInput {
        mouse: ui_mouse_position(state, env, navigator_point),
        left: env.main_mouse_left,
        trigger_left: triggers.mouse_left(),
        ignore_mouse_interface: state.ignore_mouse_interface(env),
        using_gamepad: state.using_gamepad(),
        text: TextInput {
            pulse: mouse_text_color,
            mouse: [env.main_mouse_x as f32, env.main_mouse_y as f32],
            glyph_time,
        },
    }
}

/// The values of `RadialInput` that come from the player and the client, besides the input layer's own.
pub struct RadialFacts<'a> {
    /// `LocalPlayer.CircularRadial` and `LocalPlayer.inventory` (indexed by binding), `player.QuicksRadial`.
    pub circular: &'a SelectionRadial,
    pub inventory: &'a [RadialItem],
    pub quicks: &'a SelectionRadial,
    /// `QuickHeal_GetItemToUse()` and `QuickMana_GetItemToUse()`; `None` is vanilla's null.
    pub quick_heal: Option<RadialItem>,
    pub quick_mana: Option<RadialItem>,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: u8,
}

/// The `RadialInput` of `trs_ui::radial_hotbars`: `Main.screenWidth` and `screenHeight`, `PlayerInput.UsingGamepad`, the
/// `RadialHotbar` and `RadialQuickbar` triggers of `Triggers.Current`, and the player's radial facts.
pub fn radial_input<'a>(state: &InputState, env: &InputEnv, triggers: &TriggersSet, facts: RadialFacts<'a>) -> RadialInput<'a> {
    RadialInput {
        screen: [env.main_screen_width, env.main_screen_height],
        using_gamepad: state.using_gamepad(),
        radial_hotbar_trigger: triggers.radial_hotbar(),
        radial_quickbar_trigger: triggers.radial_quickbar(),
        mouse_text_color: facts.mouse_text_color,
        circular: facts.circular,
        inventory: facts.inventory,
        quicks: facts.quicks,
        quick_heal: facts.quick_heal,
        quick_mana: facts.quick_mana,
    }
}

/// The values of `BannerInput` that come from the player, the UI and the world (not the input layer).
pub struct BannerFacts<'a> {
    /// `Main.EquipPage`.
    pub equip_page: i32,
    /// `UILinkPointNavigator.Shortcuts.NPCS_IconsDisplay`.
    pub npcs_icons_display: bool,
    /// `Main.mouseRightRelease` (the input layer writes `Main.mouseRight`; the release flag is a `Main` clock of the UI).
    pub mouse_right_release: bool,
    /// The size of `TextureAssets.HouseBanner`.
    pub banner_size: [i32; 2],
    pub npcs: &'a [BannerNpc],
    /// `WorldGen.TownManager.AddOccupantsToList`, the tile probe and `Lighting.GetColor`.
    pub occupants: &'a dyn Fn(i32, i32) -> Vec<i32>,
    pub tile: &'a dyn Fn(i32, i32) -> TileProbe,
    pub light: &'a dyn Fn(i32, i32) -> [u8; 4],
}

/// The `BannerInput` of `trs_ui::house_banners`. The housing cursor (`ControllerHousingCursorActive` with
/// `HousingWorldPosition`) is `Some` only while the controller's housing cursor is active.
pub fn banner_input<'a>(state: &InputState, env: &InputEnv, facts: BannerFacts<'a>) -> BannerInput<'a> {
    BannerInput {
        equip_page: facts.equip_page,
        npcs_icons_display: facts.npcs_icons_display,
        using_gamepad: state.using_gamepad(),
        screen_position: [env.view.screen_position.0, env.view.screen_position.1],
        screen_height: env.main_screen_height,
        grav_dir: env.local_player.grav_dir,
        mouse: [env.main_mouse_x, env.main_mouse_y],
        mouse_right: env.main_mouse_right,
        mouse_right_release: facts.mouse_right_release,
        housing_cursor: state.controller_housing_cursor_active(env).then(|| {
            let w = state.housing_world_position(env);
            [w.0, w.1]
        }),
        banner_size: facts.banner_size,
        npcs: facts.npcs,
        occupants: facts.occupants,
        tile: facts.tile,
        light: facts.light,
    }
}

/// The three values the cursor draw reads from the input layer (`CursorEnv` in `trs_ui::cursor`): the mouse
/// (`Main.mouseX`, `mouseY`), `PlayerInput.SmartCursorIsUsed`, and the housing cursor's screen position
/// (`HousingScreenPosition`, `Utils.ToScreenPosition` of the world position, Utils.cs 1130).
pub fn cursor_inputs(state: &InputState, env: &InputEnv) -> ([i32; 2], bool, Option<[f32; 2]>) {
    let housing = state.controller_housing_cursor_active(env).then(|| {
        let s = to_screen_position(state.housing_world_position(env), env);
        [s.0, s.1]
    });
    ([env.main_mouse_x, env.main_mouse_y], env.smart_cursor_is_used, housing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_input::enums::InputMode;

    fn env_with_mouse(x: i32, y: i32) -> InputEnv {
        InputEnv { main_mouse_x: x, main_mouse_y: y, main_screen_width: 800, main_screen_height: 600, ..InputEnv::default() }
    }

    #[test]
    fn the_ui_mouse_is_main_mouse_or_the_navigator_point_with_a_gamepad() {
        let mut state = InputState::new();
        let env = env_with_mouse(120, 80);
        assert_eq!(ui_mouse_position(&state, &env, (5.0, 6.0)), [120.0, 80.0]);
        state.set_current_input_mode(InputMode::XBoxGamepad, &mut InputEnv::default());
        assert_eq!(ui_mouse_position(&state, &env, (5.0, 6.0)), [5.0, 6.0]);
    }

    #[test]
    fn the_draw_input_takes_the_mouse_buttons_and_the_text_values() {
        let state = InputState::new();
        let mut env = env_with_mouse(120, 80);
        env.main_mouse_left = true;
        let mut t = TriggersSet::default();
        t.setup_keys();
        t.key_status.set("MouseLeft", false);
        let d = draw_input(&state, &env, &t, (0.0, 0.0), 200, 0.25);
        assert_eq!(d.mouse, [120.0, 80.0]);
        assert!(d.left && !d.trigger_left);
        assert!(!d.using_gamepad);
        assert_eq!((d.text.pulse, d.text.mouse, d.text.glyph_time), (200, [120.0, 80.0], 0.25));
        t.key_status.set("MouseLeft", true);
        assert!(draw_input(&state, &env, &t, (0.0, 0.0), 0, 0.0).trigger_left);
    }

    #[test]
    fn the_screen_position_is_the_view_transform_of_the_world_point_over_the_ui_scale() {
        // The identity view and UIScale 2: the screen position is (world - screenPosition) / 2.
        let mut env = InputEnv { ui_scale: 2.0, ..InputEnv::default() };
        env.view.screen_position = (100.0, 50.0);
        env.view.game_view_transform = trs_input::input_state::MAT4_IDENTITY;
        assert_eq!(to_screen_position((140.0, 70.0), &env), (20.0, 10.0));
    }

    #[test]
    fn the_radial_input_takes_the_screen_and_the_two_triggers() {
        let state = InputState::new();
        let env = env_with_mouse(0, 0);
        let mut t = TriggersSet::default();
        t.setup_keys();
        t.key_status.set("RadialHotbar", true);
        let empty = SelectionRadial { radial_count: 0, bindings: Vec::new(), selected_binding: 0 };
        let (circular, quicks) = (&empty, &empty);
        let r = radial_input(
            &state,
            &env,
            &t,
            RadialFacts { circular, inventory: &[], quicks, quick_heal: None, quick_mana: None, mouse_text_color: 7 },
        );
        assert_eq!(r.screen, [800, 600]);
        assert!(r.radial_hotbar_trigger && !r.radial_quickbar_trigger);
        assert_eq!(r.mouse_text_color, 7);
    }

    #[test]
    fn the_housing_cursor_is_present_only_on_the_gamepad_ui_housing_points() {
        let mut state = InputState::new();
        let env = env_with_mouse(0, 0);
        let (_, _, housing) = cursor_inputs(&state, &env);
        assert_eq!(housing, None);
        state.set_current_input_mode(InputMode::XBoxGamepadUI, &mut InputEnv::default());
        let env = InputEnv { ui_link_current_point: 620, ..env_with_mouse(0, 0) };
        let (mouse, smart, housing) = cursor_inputs(&state, &env);
        assert_eq!(mouse, [0, 0]);
        assert!(!smart);
        assert!(housing.is_some(), "point 620 is in the housing range 600-649");
    }
}
