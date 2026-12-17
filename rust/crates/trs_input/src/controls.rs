//! `TriggersSet.CopyInto` and `TriggersSet.CopyIntoDuringChat` (TriggersSet.cs 782-927) as the words the sim takes for the
//! local player (plan 71, 9f1). `ShouldLockTileUsage` is `InputState::should_lock_tile_usage` (9a4a, TriggersSet.cs 928).
//!
//! The C# writes the player's fields directly. Here the fields that `CopyInto` writes are a [`PlayerControls`] value that
//! the caller carries from tick to tick. Before `CopyInto` the local player's update runs `ResetControls` (Player.cs 24959,
//! 29306): the caller calls [`reset_controls`] first, so `controlUseItem` and `controlUseTile` (which `CopyInto` only sets
//! to true) start the tick false. The delay, the release flags and the other Player fields are carried.
//!
//! The C# calls on the player become request bits: `QuickBuff()` is `REQ_QUICK_BUFF` (a level: it runs while held), and the
//! loadout edges are `REQ_LOADOUT_1..3`, `REQ_NEXT_LOADOUT` and `REQ_PREVIOUS_LOADOUT` (one bit each: if two edges fire in the
//! same tick the sim gets both and must run them in the order 1, 2, 3, next, previous, as `CopyInto` does). `releaseDash |=
//! !controlDash` is written to [`PlayerControls::release_dash`]: the sim applies it to a player from any input source
//! (MessageBuffer.cs 968 does so for a remote player). The readings that `SimInput.Capture` adds after `CopyInto`
//! (`UsingGamepad`, `SmartCursorIsUsed`, the shift and control keys, the tool mode, `IN_GAMEPAD_IDLE`, `mouseInterface` and
//! `blockMouse`, the mouse world) are read here as Capture reads them, for the local player.
//!
//! Not here: `Player.CanUseStressBall()` (a player method: the caller passes its value), the sim's own writes to
//! `delayUseItem` outside `CopyInto`, the sim side of the calls, and the light readings (`DarkKnown`, the cube and wing
//! readings), which Capture takes from the client's light.

use terraria_rs::sim::input::{
    PlayerInput, IN_ARMOR_SET_ABILITY, IN_CREATIVE_MENU, IN_DASH, IN_DOWN, IN_GAMEPAD_IDLE, IN_HOOK, IN_INV, IN_JUMP, IN_LEFT,
    IN_MAP_ALPHA_DOWN, IN_MAP_ALPHA_UP, IN_MAP_FULL_SCREEN, IN_MAP_STYLE, IN_MAP_ZOOM_IN, IN_MAP_ZOOM_OUT, IN_MOUNT, IN_QUICK_HEAL,
    IN_QUICK_MANA, IN_RIGHT, IN_SMART, IN_THROW, IN_TORCH, IN_UP, IN_USE_ITEM, IN_USE_TILE, LB_CAMERA_TRACKING_OBJECT,
    LB_SMART_AXE_AFTER_PICKAXE, LB_SMART_BLOCKS, REQ_BLOCK_MOUSE, REQ_CONTROL_HELD, REQ_LOADOUT_1, REQ_LOADOUT_2, REQ_LOADOUT_3,
    REQ_MOUSE_INTERFACE, REQ_NEXT_LOADOUT, REQ_PREVIOUS_LOADOUT, REQ_QUICK_BUFF, REQ_SHIFT_HELD, REQ_SMART_CURSOR_IS_USED,
    REQ_TOOL_MODE_MASK, REQ_TOOL_MODE_SHIFT, REQ_USING_GAMEPAD,
};

use crate::enums::{CursorMode, InputMode};
use crate::input_state::{is_input_from_gamepad, InputEnv, InputState};
use crate::triggers::{NavigatorContext, TriggersSet};
use crate::xna_gen::Keys;

/// `Player.ResetControls()` (Player.cs 29306-29339): the control flags the local player's update clears right before
/// `CopyInto` (Player.cs 24959). The caller runs it before [`controls_from_triggers`], as that site does; the delay and the
/// release flags are not reset here.
pub fn reset_controls(p: &mut PlayerControls) {
    p.control_up = false;
    p.control_left = false;
    p.control_down = false;
    p.control_right = false;
    p.control_jump = false;
    p.control_use_item = false;
    p.control_use_tile = false;
    p.control_throw = false;
    p.control_inv = false;
    p.control_hook = false;
    p.control_torch = false;
    p.control_smart = false;
    p.control_mount = false;
    p.control_quick_heal = false;
    p.control_quick_mana = false;
    p.control_creative_menu = false;
    p.control_dash = false;
    p.control_armor_set_ability = false;
    p.map_style = false;
    p.map_alpha_down = false;
    p.map_alpha_up = false;
    p.map_full_screen = false;
    p.map_zoom_in = false;
    p.map_zoom_out = false;
}

/// `Utils.JustBecameTrue(state, ref releasedStateHolder)` (Utils.cs 1253-1268): true on the press edge, and the holder
/// records the release.
pub fn just_became_true(state: bool, holder: &mut bool) -> bool {
    let mut result = false;
    if state {
        if *holder {
            result = true;
        }
        *holder = false;
    } else {
        *holder = true;
    }
    result
}

/// The Player's control fields that `CopyInto` and `CopyIntoDuringChat` write, and the release holders of the local player
/// that only `CopyInto` reads. The default is the Player's default (every flag false). The caller keeps one value per local
/// player and passes it to every tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerControls {
    pub control_up: bool,
    pub control_down: bool,
    pub control_left: bool,
    pub control_right: bool,
    pub control_jump: bool,
    pub control_hook: bool,
    pub control_torch: bool,
    pub control_smart: bool,
    pub control_mount: bool,
    pub control_quick_heal: bool,
    pub control_quick_mana: bool,
    pub control_creative_menu: bool,
    pub control_dash: bool,
    pub control_armor_set_ability: bool,
    pub control_inv: bool,
    pub control_throw: bool,
    pub control_use_item: bool,
    pub control_use_tile: bool,
    pub map_zoom_in: bool,
    pub map_zoom_out: bool,
    pub map_alpha_up: bool,
    pub map_alpha_down: bool,
    pub map_full_screen: bool,
    pub map_style: bool,
    /// `delayUseItem`.
    pub delay_use_item: bool,
    /// `releaseDash`.
    pub release_dash: bool,
    /// `releaseLoadout1`, `releaseLoadout2`, `releaseLoadout3`.
    pub release_loadout: [bool; 3],
    /// `releaseNextLoadout` and `releasePreviousLoadout`.
    pub release_next_loadout: bool,
    pub release_previous_loadout: bool,
}

/// The values the `CopyInto` rules read that are not in [`InputState`] or [`InputEnv`]: Player and client values, read by the
/// caller on the tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlsCtx {
    /// `Player.mouseInterface` (the UI says the mouse is over an interface; decision D10, bit 17).
    pub mouse_interface: bool,
    /// `Player.stressBall`.
    pub stress_ball: bool,
    /// `Player.CanUseStressBall()`, evaluated by the caller (a pure read of the player; C# evaluates it only when the
    /// earlier terms are true, which changes nothing).
    pub can_use_stress_ball: bool,
    /// The navigator context of `TriggersSet.GetNavigatorDirections` (Capture's gamepad idle reading uses it).
    pub navigator: NavigatorContext,
    /// `PlayerInput.CurrentProfile.HotbarRadialHoldTimeRequired`.
    pub hotbar_radial_hold_time_required: i32,
    /// `WiresUI.Settings.ToolMode` (`MultiToolMode`, 6 bits; a reading of the owning client).
    pub tool_mode: i32,
    /// `SmartCursorSettings.SmartAxeAfterPickaxe`, `Main.IsCameraTrackingObject`, `SmartCursorSettings.SmartBlocksEnabled`:
    /// the client's options, read by Capture for the local player.
    pub smart_axe_after_pickaxe: bool,
    pub camera_tracking_object: bool,
    pub smart_blocks_enabled: bool,
}

/// The `CopyInto` lines 812-818 and 823-830: the request bits of the tick (`REQ_QUICK_BUFF` and the loadout edges).
fn edge_requests(t: &TriggersSet, p: &mut PlayerControls) -> u32 {
    let mut r = 0;
    if t.quick_buff() {
        r |= REQ_QUICK_BUFF;
    }
    if just_became_true(t.loadout1(), &mut p.release_loadout[0]) {
        r |= REQ_LOADOUT_1;
    }
    if just_became_true(t.loadout2(), &mut p.release_loadout[1]) {
        r |= REQ_LOADOUT_2;
    }
    if just_became_true(t.loadout3(), &mut p.release_loadout[2]) {
        r |= REQ_LOADOUT_3;
    }
    if just_became_true(t.next_loadout(), &mut p.release_next_loadout) {
        r |= REQ_NEXT_LOADOUT;
    }
    if just_became_true(t.previous_loadout(), &mut p.release_previous_loadout) {
        r |= REQ_PREVIOUS_LOADOUT;
    }
    r
}

/// The hotbar counters at the end of both `CopyInto` variants (TriggersSet.cs 934-944 and 920-926).
pub(crate) fn hotbar_counters(t: &mut TriggersSet, ctx: &ControlsCtx) {
    let flag = t.hotbar_plus() || t.hotbar_minus();
    if flag {
        t.hotbar_hold_time += 1;
    } else {
        t.hotbar_hold_time = 0;
    }
    if t.hotbar_scroll_cd > 0 && (!((t.hotbar_scroll_cd == 1) & flag) || ctx.hotbar_radial_hold_time_required <= 0) {
        t.hotbar_scroll_cd -= 1;
    }
}

/// `TriggersSet.CopyInto(Player p)` (TriggersSet.cs 782-909 with the hotbar counters). `t` is `PlayerInput.Triggers.Current`
/// (the C# `this`), `env` holds `Main.blockMouse` (written here), `Main.playerInventory` and the Player values of `env.local_player`,
/// `state` holds `LockGamepadTileUseButton` (written here) and the cursor settings (written by the gamepad switch). The
/// returned word has `controls`, `requests`, `direction`, `grav_dir`, `selected_item`, the mouse world and `light_bits`
/// (`tick`, `player` and `source` are the caller's).
pub fn controls_from_triggers(
    state: &mut InputState,
    env: &mut InputEnv,
    t: &mut TriggersSet,
    p: &mut PlayerControls,
    ctx: &ControlsCtx,
) -> PlayerInput {
    let mut requests = 0u32;
    // TriggersSet.cs 784-829: the gated block (not the XBox UI mode, and the cursor is not busy).
    if state.current_input_mode() != InputMode::XBoxGamepadUI && !InputState::cursor_is_busy(env) {
        p.control_up = t.up();
        p.control_down = t.down();
        p.control_left = t.left();
        p.control_right = t.right();
        p.control_jump = t.jump();
        p.control_hook = t.grapple();
        if !ctx.mouse_interface {
            p.control_torch = t.smart_select();
        }
        p.control_smart = t.smart_cursor();
        p.control_mount = t.quick_mount();
        p.control_quick_heal = t.quick_heal();
        p.control_quick_mana = t.quick_mana();
        p.control_creative_menu = t.open_creative_powers_menu();
        requests |= edge_requests(t, p);
        p.control_dash = t.dash();
        p.release_dash |= !p.control_dash;
        p.control_armor_set_ability = t.armor_set_ability();
    }
    // TriggersSet.cs 830-837.
    p.control_inv = t.inventory();
    p.control_throw = t.throw();
    p.map_zoom_in = t.map_zoom_in();
    p.map_zoom_out = t.map_zoom_out();
    p.map_alpha_up = t.map_alpha_up();
    p.map_alpha_down = t.map_alpha_down();
    p.map_full_screen = t.map_full();
    p.map_style = t.map_style();
    // TriggersSet.cs 838-846: the use-item gate and Main.blockMouse.
    if t.mouse_left() {
        if !env.block_mouse && !ctx.mouse_interface {
            p.control_use_item = true;
        }
    } else {
        env.block_mouse = false;
    }
    // TriggersSet.cs 848-852: the stress ball, read against the blockMouse the line above left.
    if !env.player_inventory && ctx.stress_ball && ctx.can_use_stress_ball && !t.mouse_left() && !env.block_mouse && !ctx.mouse_interface {
        p.control_use_item = true;
        p.delay_use_item = false;
    }
    // TriggersSet.cs 853-859: the delayUseItem gate.
    if p.delay_use_item {
        if !p.control_use_item {
            p.delay_use_item = false;
        }
        p.control_use_item = false;
    }
    // TriggersSet.cs 860-863.
    if !t.mouse_right() && !env.player_inventory {
        state.lock_gamepad_tile_use_button = false;
    }
    // TriggersSet.cs 865-868: the use-tile gate (ShouldLockTileUsage and the building mode).
    if t.mouse_right() && !ctx.mouse_interface && !env.block_mouse && !state.should_lock_tile_usage() && !state.in_building_mode() {
        p.control_use_tile = true;
    }
    // TriggersSet.cs 869-872: the building mode with the right button sets controlInv.
    if state.in_building_mode() && t.mouse_right() {
        p.control_inv = true;
    }
    // TriggersSet.cs 873-877: the smart select key with a gamepad latest mode switches the cursor to the gamepad.
    if t.smart_select() {
        if let Some(mode) = t.latest_input_mode.get("SmartSelect").copied() {
            if is_input_from_gamepad(mode) {
                state.settings.set_cursor_mode(CursorMode::Gamepad, false);
            }
        }
    }
    // TriggersSet.cs 878-889 (the hotbar counters).
    hotbar_counters(t, ctx);
    words(state, env, t, p, ctx, requests)
}

/// `TriggersSet.CopyIntoDuringChat(Player p)` (TriggersSet.cs 892-927): the chat variant. It takes the use-item and use-tile
/// gates and the hotbar counters only; no `CopyInto` assignments, no requests (the loadouts and the quick buff are not read
/// during chat), and no cursor switch.
pub fn controls_from_triggers_during_chat(
    state: &mut InputState,
    env: &mut InputEnv,
    t: &mut TriggersSet,
    p: &mut PlayerControls,
    ctx: &ControlsCtx,
) -> PlayerInput {
    if t.mouse_left() {
        if !env.block_mouse && !ctx.mouse_interface {
            p.control_use_item = true;
        }
    } else {
        env.block_mouse = false;
    }
    if !t.mouse_right() && !env.player_inventory {
        state.lock_gamepad_tile_use_button = false;
    }
    if t.mouse_right() && !ctx.mouse_interface && !env.block_mouse && !state.should_lock_tile_usage() && !state.in_building_mode() {
        p.control_use_tile = true;
    }
    hotbar_counters(t, ctx);
    words(state, env, t, p, ctx, 0)
}

/// The word of the tick: the controls and requests from the Player fields, the readings `SimInput.Capture` adds for the local
/// player, and the mouse world (`Main.MouseWorld`, Main.cs 2832-2843).
fn words(state: &InputState, env: &InputEnv, t: &TriggersSet, p: &PlayerControls, ctx: &ControlsCtx, edges: u32) -> PlayerInput {
    let bit = |on: bool, b: u32| if on { b } else { 0 };
    let mut c: u32 = 0;
    c |= bit(p.control_up, IN_UP) | bit(p.control_down, IN_DOWN) | bit(p.control_left, IN_LEFT) | bit(p.control_right, IN_RIGHT);
    c |= bit(p.control_jump, IN_JUMP) | bit(p.control_use_item, IN_USE_ITEM) | bit(p.control_use_tile, IN_USE_TILE);
    c |= bit(p.control_throw, IN_THROW) | bit(p.control_hook, IN_HOOK) | bit(p.control_torch, IN_TORCH);
    c |= bit(p.control_smart, IN_SMART) | bit(p.control_mount, IN_MOUNT) | bit(p.control_quick_heal, IN_QUICK_HEAL);
    c |= bit(p.control_quick_mana, IN_QUICK_MANA) | bit(p.control_dash, IN_DASH);
    c |= bit(p.control_armor_set_ability, IN_ARMOR_SET_ABILITY) | bit(p.control_inv, IN_INV);
    c |= bit(p.control_creative_menu, IN_CREATIVE_MENU);
    c |= bit(p.map_zoom_in, IN_MAP_ZOOM_IN) | bit(p.map_zoom_out, IN_MAP_ZOOM_OUT);
    c |= bit(p.map_alpha_up, IN_MAP_ALPHA_UP) | bit(p.map_alpha_down, IN_MAP_ALPHA_DOWN);
    c |= bit(p.map_full_screen, IN_MAP_FULL_SCREEN) | bit(p.map_style, IN_MAP_STYLE);

    // SimInput.Capture: IN_GAMEPAD_IDLE (Step_Pickaxe_MineSolids' gamepad test, SmartCursorHelper.cs 2369-2374).
    let using_gamepad = state.using_gamepad();
    if using_gamepad {
        let nav = t.navigator_directions(&ctx.navigator);
        let (lx, ly) = state.gamepad_thumbstick_left;
        let (rx, ry) = state.gamepad_thumbstick_right;
        if nav == (0.0, 0.0) && (lx * lx + ly * ly).sqrt() < 0.05 && (rx * rx + ry * ry).sqrt() < 0.05 {
            c |= IN_GAMEPAD_IDLE;
        }
    }

    // SimInput.Capture: the readings and the request bits of the tick.
    let shift = env.key_state.contains(&Keys::LeftShift) || env.key_state.contains(&Keys::RightShift);
    let control = env.key_state.contains(&Keys::LeftControl) || env.key_state.contains(&Keys::RightControl);
    let mut r: u32 = ((ctx.tool_mode as u32) << REQ_TOOL_MODE_SHIFT) & REQ_TOOL_MODE_MASK;
    r |= bit(using_gamepad, REQ_USING_GAMEPAD);
    r |= bit(env.smart_cursor_is_used, REQ_SMART_CURSOR_IS_USED);
    r |= bit(shift, REQ_SHIFT_HELD) | bit(control, REQ_CONTROL_HELD);
    r |= bit(ctx.mouse_interface, REQ_MOUSE_INTERFACE) | bit(env.block_mouse, REQ_BLOCK_MOUSE);
    r |= edges;

    // SimInput.Capture: the local player's mouse world (Main.MouseWorld: MouseScreen + screenPosition, with the Y flip under
    // reversed gravity).
    let sp = env.view.screen_position;
    let mut world = (env.main_mouse_x as f32 + sp.0, env.main_mouse_y as f32 + sp.1);
    if env.local_player.grav_dir == -1.0 {
        world.1 = sp.1 + env.main_screen_height as f32 - env.main_mouse_y as f32;
    }

    let mut light_bits = 0u8;
    if ctx.smart_axe_after_pickaxe {
        light_bits |= LB_SMART_AXE_AFTER_PICKAXE;
    }
    if ctx.camera_tracking_object {
        light_bits |= LB_CAMERA_TRACKING_OBJECT;
    }
    if ctx.smart_blocks_enabled {
        light_bits |= LB_SMART_BLOCKS;
    }

    PlayerInput {
        controls: c,
        requests: r,
        direction: env.local_player.direction as i8,
        grav_dir: env.local_player.grav_dir,
        selected_item: env.local_player.selected_item as i32,
        mouse_world_x: world.0,
        mouse_world_y: world.1,
        light_bits,
        cube_proj: -1,
        ..PlayerInput::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The tests build the trigger sets by hand (the key names are the TriggerNames of vanilla). `set` writes one trigger.
    fn set(t: &mut TriggersSet, name: &str, on: bool) {
        t.key_status.set(name, on);
    }

    fn triggers() -> TriggersSet {
        let mut t = TriggersSet::default();
        t.setup_keys();
        t
    }

    fn mouse_left_only() -> TriggersSet {
        let mut t = triggers();
        set(&mut t, "MouseLeft", true);
        t
    }

    fn ready_state() -> (InputState, InputEnv) {
        let state = InputState::new();
        let env = InputEnv { main_screen_width: 800, main_screen_height: 600, ..InputEnv::default() };
        (state, env)
    }

    #[test]
    fn just_became_true_is_the_press_edge_after_a_release() {
        let mut holder = false;
        assert!(!just_became_true(true, &mut holder), "a press with no release before it is no edge");
        assert!(!holder);
        assert!(!just_became_true(false, &mut holder));
        assert!(holder);
        assert!(just_became_true(true, &mut holder), "a press after a release is an edge");
        assert!(!holder);
        assert!(!just_became_true(true, &mut holder), "a held press is not an edge again");
    }

    #[test]
    fn the_two_new_bits_are_set_from_the_caller_values_only() {
        let (mut state, mut env) = ready_state();
        // mouseInterface with a held MouseLeft: bit 17 is set, the use-item gate is closed (TriggersSet.cs 838-840), and
        // blockMouse (bit 18) stays as it was because the button is held (the else branch of 845 runs only without it).
        let mut t = mouse_left_only();
        let mut p = PlayerControls::default();
        let ctx = ControlsCtx { mouse_interface: true, ..ControlsCtx::default() };
        env.block_mouse = true;
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert!(w.mouse_interface() && w.block_mouse());
        assert_eq!(w.controls & IN_USE_ITEM, 0);
        assert_eq!(w.requests & (REQ_LOADOUT_1 | REQ_QUICK_BUFF), 0);
        // Without the button, blockMouse is cleared by CopyInto, so bit 18 is clear while bit 17 still follows mouseInterface.
        let mut t = triggers();
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert!(w.mouse_interface() && !w.block_mouse());
    }

    #[test]
    fn mouse_left_sets_use_item_only_without_block_or_interface() {
        let (mut state, mut env) = ready_state();
        // Plain press: IN_USE_ITEM.
        let mut t = mouse_left_only();
        let mut p = PlayerControls::default();
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_USE_ITEM, IN_USE_ITEM);
        // blockMouse set: no use item, and the press does not clear blockMouse (the else branch runs only without MouseLeft).
        let (mut state, mut env) = ready_state();
        env.block_mouse = true;
        let mut t = mouse_left_only();
        let mut p = PlayerControls::default();
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_USE_ITEM, 0);
        assert!(env.block_mouse, "MouseLeft keeps blockMouse as it is");
        // Released: blockMouse is cleared (TriggersSet.cs 845-846).
        let mut t = triggers();
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert!(!env.block_mouse && !w.block_mouse());
    }

    #[test]
    fn stress_ball_and_delay_use_item_follow_the_c_order() {
        let (mut state, mut env) = ready_state();
        // A stress ball with no mouse: the use item is forced on and the delay is cleared (TriggersSet.cs 848-852).
        let mut t = triggers();
        let mut p = PlayerControls { delay_use_item: true, ..PlayerControls::default() };
        let ctx = ControlsCtx { stress_ball: true, can_use_stress_ball: true, ..ControlsCtx::default() };
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert_eq!(w.controls & IN_USE_ITEM, IN_USE_ITEM);
        assert!(!p.delay_use_item, "the stress ball branch clears delayUseItem");
        // The delay gate then runs with controlUseItem true and the delay clear: nothing to clear, the item stays.
        // A delay set without any use item: the delay clears and the item stays off (TriggersSet.cs 853-858).
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        let mut p = PlayerControls { delay_use_item: true, ..PlayerControls::default() };
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_USE_ITEM, 0);
        assert!(!p.delay_use_item);
        // A delay with the button still held: the item is held off for the tick and the delay stays set.
        let (mut state, mut env) = ready_state();
        let mut t = mouse_left_only();
        let mut p = PlayerControls { delay_use_item: true, ..PlayerControls::default() };
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_USE_ITEM, 0, "controlUseItem is forced off while delayed");
        assert!(p.delay_use_item, "the delay stays while the button is held");
    }

    #[test]
    fn use_tile_needs_no_interface_no_block_no_lock_and_no_building() {
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        set(&mut t, "MouseRight", true);
        let mut p = PlayerControls::default();
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_USE_TILE, IN_USE_TILE);
        // In building mode the right button sets controlInv instead of the tile use (TriggersSet.cs 869-872).
        let (mut state, mut env) = ready_state();
        state.in_building_mode = true;
        let mut p = PlayerControls::default();
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_USE_TILE, 0);
        assert_eq!(w.controls & IN_INV, IN_INV);
        // With the lock held and a gamepad in use, no tile use (ShouldLockTileUsage, TriggersSet.cs 928-934).
        let (mut state, mut env) = ready_state();
        state.lock_gamepad_tile_use_button = true;
        state.input_mode = InputMode::XBoxGamepad;
        let mut p = PlayerControls::default();
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_USE_TILE, 0);
    }

    #[test]
    fn requests_for_quick_buff_and_loadout_edges() {
        let (mut state, mut env) = ready_state();
        let mut p = PlayerControls::default();
        // Quick buff is a level; loadout 1 is an edge (a release first, then the press).
        let mut t = triggers();
        set(&mut t, "QuickBuff", true);
        set(&mut t, "Loadout1", true);
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.requests & REQ_QUICK_BUFF, REQ_QUICK_BUFF);
        assert_eq!(w.requests & REQ_LOADOUT_1, 0, "no release before the first press");
        let mut t = triggers();
        controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        let mut t = triggers();
        set(&mut t, "Loadout1", true);
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.requests & REQ_LOADOUT_1, REQ_LOADOUT_1);
        let mut t = triggers();
        set(&mut t, "Loadout1", true);
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.requests & REQ_LOADOUT_1, 0, "a held loadout key is not an edge again");
        // Next and previous loadouts use their own holders.
        let mut t = triggers();
        set(&mut t, "NextLoadout", true);
        set(&mut t, "PreviousLoadout", true);
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        // The earlier ticks without the keys set both holders (JustBecameTrue's release), so the press is an edge for both.
        assert_eq!(w.requests & (REQ_NEXT_LOADOUT | REQ_PREVIOUS_LOADOUT), REQ_NEXT_LOADOUT | REQ_PREVIOUS_LOADOUT);
        let mut t = triggers();
        set(&mut t, "NextLoadout", true);
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.requests & REQ_NEXT_LOADOUT, 0, "a held key is not an edge again");
        assert_eq!(w.requests & REQ_PREVIOUS_LOADOUT, 0, "the previous holder was released in the same tick");
    }

    #[test]
    fn the_dash_release_is_set_when_dash_is_up() {
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        let mut p = PlayerControls::default();
        controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert!(p.release_dash, "releaseDash |= !controlDash (TriggersSet.cs 826)");
        let mut t = triggers();
        set(&mut t, "Dash", true);
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_DASH, IN_DASH);
        assert!(p.release_dash, "a held dash keeps the release flag it has");
    }

    #[test]
    fn the_chat_variant_skips_the_gated_block_and_the_requests() {
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        set(&mut t, "Jump", true);
        set(&mut t, "QuickBuff", true);
        let mut p = PlayerControls::default();
        let w = controls_from_triggers_during_chat(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_JUMP, 0, "the chat variant does not assign controlJump");
        assert_eq!(w.requests & REQ_QUICK_BUFF, 0);
        assert!(!p.release_dash, "no releaseDash in the chat variant");
        // Mouse use still works in chat.
        let mut t = mouse_left_only();
        let w = controls_from_triggers_during_chat(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(w.controls & IN_USE_ITEM, IN_USE_ITEM);
    }

    #[test]
    fn the_smart_select_key_moves_the_cursor_to_gamepad_only_for_a_gamepad_mode() {
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        set(&mut t, "SmartSelect", true);
        t.latest_input_mode.set("SmartSelect", InputMode::XBoxGamepad);
        let mut p = PlayerControls::default();
        controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(state.settings.current_cursor_mode, CursorMode::Gamepad);
        // Keyboard mode (0) is not a gamepad input.
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        set(&mut t, "SmartSelect", true);
        t.latest_input_mode.set("SmartSelect", InputMode::Keyboard);
        controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!(state.settings.current_cursor_mode, CursorMode::Mouse);
    }

    #[test]
    fn torch_is_kept_while_the_mouse_is_over_an_interface() {
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        set(&mut t, "SmartSelect", true);
        let mut p = PlayerControls { control_torch: true, ..PlayerControls::default() };
        let ctx = ControlsCtx { mouse_interface: true, ..ControlsCtx::default() };
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert_eq!(w.controls & IN_TORCH, IN_TORCH, "the Player's controlTorch is not touched with mouseInterface");
        let mut p2 = PlayerControls { control_torch: true, ..PlayerControls::default() };
        let w2 = controls_from_triggers(&mut state, &mut env, &mut triggers(), &mut p2, &ControlsCtx::default());
        assert_eq!(w2.controls & IN_TORCH, 0, "without it, controlTorch = SmartSelect (false)");
    }

    #[test]
    fn the_hotbar_counters_follow_the_hold_time_and_the_scroll_cooldown() {
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        set(&mut t, "HotbarPlus", true);
        t.hotbar_scroll_cd = 1;
        let ctx = ControlsCtx { hotbar_radial_hold_time_required: 16, ..ControlsCtx::default() };
        let mut p = PlayerControls::default();
        controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert_eq!(t.hotbar_hold_time, 1);
        assert_eq!(t.hotbar_scroll_cd, 1, "a held plus with the hold time required keeps the cooldown at 1");
        let mut t = triggers();
        t.hotbar_scroll_cd = 1;
        controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert_eq!(t.hotbar_hold_time, 0);
        assert_eq!(t.hotbar_scroll_cd, 0, "released: the cooldown counts down");
    }

    #[test]
    fn mouse_world_is_mouse_plus_screen_position_with_the_gravity_flip() {
        let (mut state, mut env) = ready_state();
        env.main_mouse_x = 120;
        env.main_mouse_y = 80;
        env.view.screen_position = (1000.0, 2000.0);
        let mut t = triggers();
        let mut p = PlayerControls::default();
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!((w.mouse_world_x, w.mouse_world_y), (1120.0, 2080.0));
        env.local_player.grav_dir = -1.0;
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ControlsCtx::default());
        assert_eq!((w.mouse_world_x, w.mouse_world_y), (1120.0, 2000.0 + 600.0 - 80.0));
    }

    #[test]
    fn the_light_options_and_the_tool_mode_are_packed_where_capture_puts_them() {
        let (mut state, mut env) = ready_state();
        let mut t = triggers();
        let mut p = PlayerControls::default();
        let ctx = ControlsCtx {
            tool_mode: 0b10_0001,
            smart_axe_after_pickaxe: true,
            smart_blocks_enabled: true,
            ..ControlsCtx::default()
        };
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert_eq!(w.tool_mode(), 0b10_0001);
        assert_eq!(w.light_bits, LB_SMART_AXE_AFTER_PICKAXE | LB_SMART_BLOCKS);
        assert_eq!({ w.cube_proj }, -1);
    }

    #[test]
    fn the_readings_follow_the_caller_values() {
        let (mut state, mut env) = ready_state();
        state.input_mode = InputMode::XBoxGamepad;
        env.smart_cursor_is_used = true;
        env.key_state = vec![Keys::RightControl];
        let mut t = triggers();
        let mut p = PlayerControls::default();
        let ctx = ControlsCtx { tool_mode: 5, ..ControlsCtx::default() };
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert!(w.using_gamepad() && w.smart_cursor_is_used() && w.control_held() && !w.shift_held());
        assert_eq!(w.tool_mode(), 5);
        // The gamepad idle reading: the navigator directions are zero and both sticks are under 0.05.
        assert_eq!(w.controls & IN_GAMEPAD_IDLE, IN_GAMEPAD_IDLE);
        state.gamepad_thumbstick_left = (0.2, 0.0);
        let w = controls_from_triggers(&mut state, &mut env, &mut t, &mut p, &ctx);
        assert_eq!(w.controls & IN_GAMEPAD_IDLE, 0);
    }

    // ---- The T1 scripts through the whole input path (plan 71, 9f1). ----
    //
    // The runner is `replay::run_script_with` with the words added: each tick the raw state is read, `run_input_tick` runs,
    // then `controls_from_triggers` builds the word. The triggers are processed with the lag the replay comments name (keys
    // read at tick N are processed at tick N+1); the mouse buttons and the pad are processed on their own tick. The expected
    // values are derived per tick from the trigger bits the replay expectations give (the `cur` string, replay.rs run tests),
    // the Redigit bindings (presets_gen.rs), and the CopyInto lines. Each tick: (controls, requests).
    fn words_of(script: &str, locks: &[&str]) -> Vec<(u32, u32)> {
        use crate::player_input_profiles::InputProfiles;
        use crate::replay::{parse_script, raw_input_for_tick, replay_env};
        use std::path::Path;
        let ticks = parse_script(script).unwrap();
        let mut profiles = InputProfiles::new();
        profiles.initialize(Path::new("."));
        profiles.set_buttons_locked(locks.iter().map(|l| l.to_string()).collect());
        let mut state = InputState::new();
        let mut env = replay_env();
        let mut pc = PlayerControls::default();
        let mut out = Vec::new();
        for t in &ticks {
            let raw = raw_input_for_tick(t).unwrap();
            env.allow_input_processing = t.focus;
            let hold = profiles.current_profile().unwrap().hotbar_radial_hold_time_required;
            let (profile, rb, pack, locked) = profiles.tick_parts();
            state.run_input_tick(profile, rb, &mut *pack, locked, &raw, &mut env);
            env.effects.clear();
            let ctx = ControlsCtx { hotbar_radial_hold_time_required: hold, ..ControlsCtx::default() };
            reset_controls(&mut pc);
            let w = controls_from_triggers(&mut state, &mut env, &mut pack.current, &mut pc, &ctx);
            out.push(({ w.controls }, { w.requests }));
        }
        out
    }

    const IN_IDLE: u32 = IN_GAMEPAD_IDLE;

    #[test]
    fn script1_keyboard_words_ticks_1_to_3() {
        // Left is read at tick 1 and processed at 2 (cur [4], IN_LEFT = 4); at tick 3 Left and Right are held (IN_RIGHT = 8).
        // The focus loss at tick 3 keeps the triggers (vanilla does not release keys on focus loss), so tick 3 is 12.
        let got = words_of(include_str!("../../../../tools/input-check/script1_keyboard.tsv"), &[]);
        assert_eq!(&got[1..4], &[(0, 0), (IN_LEFT, 0), (IN_LEFT | IN_RIGHT, 0)]);
    }

    #[test]
    fn script2_mouse_words_ticks_1_to_3() {
        // Mouse1 (MouseLeft) is down at tick 1 and 2: IN_USE_ITEM (32) with blockMouse false and no interface. Released at 3.
        let got = words_of(include_str!("../../../../tools/input-check/script2_mouse.tsv"), &[]);
        assert_eq!(&got[1..4], &[(IN_USE_ITEM, 0), (IN_USE_ITEM, 0), (0, 0)]);
    }

    #[test]
    fn script3_mixed_words_ticks_1_to_3() {
        // Tick 1: LeftShift is read; the shift reading is set (requests bit 15) and no trigger is processed yet.
        // Tick 2: SmartSelect (LeftShift) is processed: IN_TORCH (512), mouseInterface false. The shift is still held.
        // Tick 3: A (Left, 4) from tick 2 and MouseLeft (IN_USE_ITEM, 32) at tick 3; no key is held, so no shift reading.
        let got = words_of(include_str!("../../../../tools/input-check/script3_mixed.tsv"), &[]);
        assert_eq!(&got[1..4], &[(0, REQ_SHIFT_HELD), (IN_TORCH, REQ_SHIFT_HELD), (IN_LEFT | IN_TORCH | IN_USE_ITEM, 0)]);
    }

    #[test]
    fn script4_sticks_words_ticks_1_to_3() {
        // The pad is the gamepad: from tick 1 the mode is XBoxGamepad, so REQ_USING_GAMEPAD (64) is set. Tick 2: left stick
        // (-0.5, 0.5) gives Left (4) and Up (1); tick 3: released (the right stick does not move the character). The stick
        // readings are not gamepad idle (the sticks are not under 0.05) at ticks 1 and 2 and the right stick at tick 3.
        let got = words_of(include_str!("../../../../tools/input-check/script4_sticks.tsv"), &[]);
        assert_eq!(&got[1..4], &[(0, REQ_USING_GAMEPAD), (IN_UP | IN_LEFT, REQ_USING_GAMEPAD), (0, REQ_USING_GAMEPAD)]);
    }

    #[test]
    fn script5_pad_gameplay_words_ticks_1_to_3() {
        // A is locked at the start (QuickMount, not set while locked) and the mode is Mouse at ticks 1 and 2 (no words).
        // Tick 3: B is MouseRight (IN_USE_TILE, 64) and Grapple (IN_HOOK, 256); the mode is gamepad and the sticks are zero,
        // so IN_GAMEPAD_IDLE is set. The requests carry REQ_USING_GAMEPAD.
        let got = words_of(include_str!("../../../../tools/input-check/script5_pad.tsv"), &["A"]);
        assert_eq!(&got[1..4], &[(0, 0), (0, 0), (IN_USE_TILE | IN_HOOK | IN_IDLE, REQ_USING_GAMEPAD)]);
    }
}
