//! The explicit state of `PlayerInput`'s statics that sub-step 9a4a ports (plan 71, 9a4a): the input mode and its setter,
//! the rebinding capture (`ListenFor`), the keyboard-swap check and the reset on an activity change, the fast-use memory
//! (`FastUseItemMemory`), the building mode, and the cursor and gamepad rules that read them. Also
//! `TriggersSet.ShouldLockTileUsage` and `IsInputFromGamepad` (TriggersSet.cs 927-945).
//!
//! No globals. `InputState` holds the statics; the `Main`, `Player`, `ItemSlot`, `FocusHelper`, `DebugOptions` and
//! `UILinkPointNavigator` values they read come in as an `InputEnv` (read at call time), and the side effects they
//! cause come out as `InputEffect`s in `InputEnv::effects`, in order. The caller drains the effects after each call and
//! applies them to its real objects (sound, item swaps, the navigator, the binding event). The caller also refreshes the
//! `InputEnv` item facts after applying the effects, so a later call in the same tick reads the new items.
//!
//! Field and method order follow the C# (PlayerInput.cs and TriggersSet.cs). The `TriggersPack` is not owned here: it is
//! `InputProfiles::triggers` (9a3b), and the methods that touch it take it as an argument.
//!
//! The per-tick update (`UpdateInput`, the mouse and keyboard reads, `PostInput`, the screen and navigator caches, the
//! zoom and the housing cursor) is in `input_update` (plan 71, 9a4b); the gamepad part is 9a5. The rebinding capture is in
//! `rebinding` and the controls screen's writes in `controls_glue` (9d1). Not ported yet: the `StateSnapshot` registrations (not ported here), and
//! `HousingScreenPosition` (a later stop).

use crate::enums::InputMode;
use crate::settings_for_ui::SettingsForUI;
use crate::triggers::TriggersPack;
use crate::xna_gen::Keys;

/// `FastUseItemMemory.TryStartForItemSlot`: a slot at or above this is rejected (`itemSlot >= 50`).
pub const FAST_USE_SLOT_LIMIT: i32 = 50;

/// The number of entries of `Player.inventory` (`new Item[59]`, Player.cs 1559).
pub const INVENTORY_LENGTH: usize = 59;

/// The facts the input layer reads from one `Item`: its type, its stack and the fields the gamepad rules read. The
/// default is vanilla's air item (`Item()`: `createTile`, `createWall` and `tileWand` are -1 by their initialisers).
/// The two `Sets` values are `ItemID.Sets` entries the caller looks up (`GamepadExtraRange`, `GamepadWholeScreenUseRange`)
/// and `yoyo_set` is `ItemID.Sets.Yoyo[type]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemFacts {
    pub item_type: i32,
    pub stack: i32,
    pub tile_boost: i32,
    pub create_tile: i32,
    pub create_wall: i32,
    pub tile_wand: i32,
    pub shoot: i32,
    pub use_style: i32,
    pub use_time: i32,
    pub mech: bool,
    pub gamepad_extra_range: i32,
    pub gamepad_whole_screen_use_range: bool,
    pub yoyo_set: bool,
}

impl Default for ItemFacts {
    fn default() -> Self {
        ItemFacts {
            item_type: 0,
            stack: 0,
            tile_boost: 0,
            create_tile: -1,
            create_wall: -1,
            tile_wand: -1,
            shoot: 0,
            use_style: 0,
            use_time: 0,
            mech: false,
            gamepad_extra_range: 0,
            gamepad_whole_screen_use_range: false,
            yoyo_set: false,
        }
    }
}

impl ItemFacts {
    /// `Item.IsAir` (Item.cs 386): `if (type > 0) return stack <= 0; return true;`
    pub fn is_air(&self) -> bool {
        if self.item_type > 0 {
            self.stack <= 0
        } else {
            true
        }
    }
}

/// The local player's facts that the input rules read (`Main.player[Main.myPlayer]` and `Main.LocalPlayer`).
#[derive(Clone, Debug, PartialEq)]
pub struct LocalPlayerFacts {
    /// `Player.UsingOrReusingItem` (Player.cs 4052).
    pub using_or_reusing_item: bool,
    /// `Player.itemAnimation`.
    pub item_animation: i32,
    /// `Player.dead`.
    pub dead: bool,
    /// `Player.talkNPC` (-1 when not talking).
    pub talk_npc: i32,
    /// `Player.sign` (-1 when no sign is open).
    pub sign: i32,
    /// `Player.Center` (world pixels).
    pub center: (f32, f32),
    /// `Player.inventory`, one entry per slot (`INVENTORY_LENGTH` long).
    pub inventory: Vec<ItemFacts>,
    /// `Player.selectedItem` (the index into `inventory`; `HeldItem` is that entry).
    pub selected_item: usize,
    /// `Player.velocity` (world pixels per tick).
    pub velocity: (f32, f32),
    /// `Player.direction` (-1 or 1).
    pub direction: i32,
    /// `Player.height` (42 for a standing player).
    pub height: i32,
    /// `Player.gravDir` (1 or -1).
    pub grav_dir: f32,
    /// `Player.scope`.
    pub scope: bool,
    /// `Player.hasClickPanOn`.
    pub has_click_pan_on: bool,
    /// `Player.yoyoString`.
    pub yoyo_string: bool,
    /// `Player.controlTorch`.
    pub control_torch: bool,
    /// `Player.blockRange`.
    pub block_range: i32,
    /// `Player.rulerGrid` and `Player.rulerLine`.
    pub ruler_grid: bool,
    pub ruler_line: bool,
    /// `Player.builderAccStatus` (two entries: the grid and the line).
    pub builder_acc_status: [i32; 2],
    /// `Player.mount.Active` and `Player.mount.Type`.
    pub mount_active: bool,
    pub mount_type: i32,
    /// `Player.tileRangeX` and `Player.tileRangeY` (static in C#; the caller passes the current values, 5 and 3).
    pub tile_range_x: i32,
    pub tile_range_y: i32,
}

impl Default for LocalPlayerFacts {
    fn default() -> Self {
        LocalPlayerFacts {
            using_or_reusing_item: false,
            item_animation: 0,
            dead: false,
            talk_npc: -1,
            sign: -1,
            center: (0.0, 0.0),
            inventory: vec![ItemFacts::default(); INVENTORY_LENGTH],
            selected_item: 0,
            velocity: (0.0, 0.0),
            direction: 1,
            height: 42,
            grav_dir: 1.0,
            scope: false,
            has_click_pan_on: false,
            yoyo_string: false,
            control_torch: false,
            block_range: 0,
            ruler_grid: false,
            ruler_line: false,
            builder_acc_status: [0, 0],
            mount_active: false,
            mount_type: 0,
            tile_range_x: 5,
            tile_range_y: 3,
        }
    }
}

/// `MouseState` as far as the input layer uses it (the default is XNA's: position 0,0, every button released).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub scroll_wheel_value: i32,
    /// Left, Right, Middle, XButton1, XButton2.
    pub buttons: [bool; 5],
}

/// A side effect of a call, in the order the C# performs it. The caller applies it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputEffect {
    /// `OnBindingChange()` (raised when `UsingGamepad` changes in the mode setter). A caller with no subscriber ignores it,
    /// as the C# `!= null` check does.
    BindingChange,
    /// `SoundEngine.PlaySound(id)`.
    PlaySound(i32),
    /// `ItemSlot.PickupItemIntoMouse(player.inventory, 0, slot, player)`: the caller runs vanilla's function.
    PickupItemIntoMouse { slot: usize },
    /// `Utils.Swap(ref Main.mouseItem, ref inventory[slot])` on the real items.
    SwapMouseItemWithSlot { slot: usize },
    /// `Main.LocalPlayer.mouseInterface = value`.
    SetLocalMouseInterface(bool),
    /// `UILinkPointNavigator.ChangePoint(point)` (the navigator is a later stop).
    NavigatorChangePoint(i32),
    /// `UIManageControls.ForceMoveTo = point` (UIManageControls is a later stop; 9a4b, PlayerInput.cs 889-892).
    ForceMoveTo(i32),
    /// `OnActionableInput()` (PlayerInput.cs 908-910). The caller ignores it when no subscriber is set, as `!= null` does.
    ActionableInput,
}

/// The view values the zoom and housing code reads (`Main.screenPosition`, `Main.GameViewMatrix`, `Main.BackgroundViewMatrix`).
/// The caller computes them from its render state; the inverse is `Matrix.Invert` of the transformation (XNA's inverse,
/// computed by the caller, as the matrices are not ported here).
#[derive(Clone, Debug, PartialEq)]
pub struct ViewValues {
    /// `Main.screenPosition` (world pixels, top-left of the screen).
    pub screen_position: (f32, f32),
    /// `Main.GameViewMatrix.TransformationMatrix` (XNA row-vector convention: `M11` is `[0][0]`).
    pub game_view_transform: Mat4,
    /// `Matrix.Invert(Main.GameViewMatrix.TransformationMatrix)`, computed by the caller.
    pub game_view_transform_inverse: Mat4,
    /// `Main.GameViewMatrix.ZoomMatrix * Main.GameViewMatrix.EffectMatrix` (HandleDpadSnap, PlayerInput.cs 1749) and its
    /// inverse (`Matrix.Invert`), both computed by the caller.
    pub dpad_snap_matrix: Mat4,
    pub dpad_snap_matrix_inverse: Mat4,
    /// `Main.GameViewMatrix.ZoomMatrix.M11`.
    pub game_view_zoom_m11: f32,
    /// `Main.GameViewMatrix.RenderZoom.X`.
    pub game_view_render_zoom_x: f32,
    /// `Main.BackgroundViewMatrix.RenderZoom.X`.
    pub background_render_zoom_x: f32,
}

/// A 4x4 matrix in XNA's layout: `m[row][col]`, so XNA's `M11` is `m[0][0]` and `M41` is `m[3][0]`.
pub type Mat4 = [[f32; 4]; 4];

/// The identity matrix.
pub const MAT4_IDENTITY: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

impl Default for ViewValues {
    fn default() -> Self {
        ViewValues {
            screen_position: (0.0, 0.0),
            game_view_transform: MAT4_IDENTITY,
            game_view_transform_inverse: MAT4_IDENTITY,
            dpad_snap_matrix: MAT4_IDENTITY,
            dpad_snap_matrix_inverse: MAT4_IDENTITY,
            game_view_zoom_m11: 1.0,
            game_view_render_zoom_x: 1.0,
            background_render_zoom_x: 1.0,
        }
    }
}

/// The caller's values that the input rules read, and the out-queue of effects.
///
/// Values come from `Main`, `Main.player[Main.myPlayer]`, `ItemSlot`, `FocusHelper`, `DebugOptions` and the navigator, read
/// at call time. The four `input_text`, `old_input_text`, `key_state` and `key_count` fields are `Main` values that
/// `ResetInputsOnActiveStateChange` writes (`Main.keyState`, `Main.inputText`, `Main.oldInputText`, `Main.keyCount`);
/// the caller copies them back to `Main`.
#[derive(Clone, Debug, PartialEq)]
pub struct InputEnv {
    /// `DebugOptions.ForceGamepad` (Testing/DebugOptions.cs 42).
    pub force_gamepad: bool,
    /// `Main.gameMenu`.
    pub game_menu: bool,
    /// `Main.ingameOptionsWindow` (Main.cs 706).
    pub ingame_options_window: bool,
    /// `Main.playerInventory` (Main.cs 1768).
    pub player_inventory: bool,
    /// `Main.InGameUI.CurrentState != null` (the UI state object is not ported; the caller says whether it is set).
    pub in_game_ui_has_state: bool,
    /// `Main.InvisibleCursorForGamepad` (Main.cs 282).
    pub invisible_cursor_for_gamepad: bool,
    /// `Main.gamePaused` (Main.cs 1046).
    pub game_paused: bool,
    /// `Main.showFrameRate` (Main.cs 1068).
    pub show_frame_rate: bool,
    /// `Main.GamepadDisableInstructionsDisplay` (Main.cs 286).
    pub gamepad_disable_instructions_display: bool,
    /// `Main.UIScale`.
    pub ui_scale: f32,
    /// `UILinkPointNavigator.Available` (UILinkPointNavigator.cs 115).
    pub ui_link_available: bool,
    /// `UILinkPointNavigator.CurrentPoint` (UILinkPointNavigator.cs 113).
    pub ui_link_current_point: i32,
    /// `ItemSlot.CircularRadialOpacity` (ItemSlot.cs 296).
    pub circular_radial_opacity: f32,
    /// `ItemSlot.QuicksRadialOpacity` (ItemSlot.cs 298).
    pub quicks_radial_opacity: f32,
    /// `FocusHelper.AllowInputProcessing` (FocusHelper.cs 111: `IsSelectedApplication`).
    pub allow_input_processing: bool,
    /// `Main.LocalPlayer` and `Main.player[Main.myPlayer]`.
    pub local_player: LocalPlayerFacts,
    /// `Main.mouseItem` (facts only; the swaps are effects).
    pub mouse_item: ItemFacts,
    /// `Keyboard.GetState().GetPressedKeys()` now, in the device's order. `ResetInputsOnActiveStateChange` reads it.
    pub keyboard_device: Vec<Keys>,
    /// `Main.keyState.GetPressedKeys()` (the caller's current `Main.keyState`, in order).
    pub key_state: Vec<Keys>,
    /// `Main.oldKeyState` (the keyboard read before `key_state`; see `read_keyboard_after_update`).
    pub old_key_state: Vec<Keys>,
    /// `Main.inputText` (written by the reset).
    pub input_text: Vec<Keys>,
    /// `Main.oldInputText` (written by the reset).
    pub old_input_text: Vec<Keys>,
    /// `Main.keyCount` (written by the reset).
    pub key_count: i32,
    /// `Main.blockKey` (a key name; `"None"` when nothing is blocked).
    pub block_key: String,
    /// `Main.mouseX`, `Main.mouseY`, `Main.lastMouseX`, `Main.lastMouseY` (written by `UpdateMainMouse` and the zoom).
    pub main_mouse_x: i32,
    pub main_mouse_y: i32,
    pub main_last_mouse_x: i32,
    pub main_last_mouse_y: i32,
    /// `Main.mouseLeft` and `Main.mouseRight` (written by `UpdateInput`).
    pub main_mouse_left: bool,
    pub main_mouse_right: bool,
    /// `Main.blockMouse` (Main.cs; `TriggersSet.CopyInto` writes it). Read and written by the trigger words (plan 71, 9f1).
    pub block_mouse: bool,
    /// `Main.screenWidth` and `Main.screenHeight` (written by the zoom).
    pub main_screen_width: i32,
    pub main_screen_height: i32,
    /// `Main.GamepadCursorAlpha` (written by `PostInput`).
    pub gamepad_cursor_alpha: f32,
    /// `Main.SmartCursorIsUsed` (read by `PostInput`).
    pub smart_cursor_is_used: bool,
    /// The view values (`ViewValues`).
    pub view: ViewValues,
    /// `Main.SettingBlockGamepadsEntirely` (Main.cs 264).
    pub block_gamepads_entirely: bool,
    /// `Main.AllowUnfocusedInputOnGamepad` (Main.cs 280). `FocusHelper.AllowInputProcessingForGamepad` is
    /// `allow_input_processing || allow_unfocused_input_on_gamepad` (`FocusHelper.cs` 113-124).
    pub allow_unfocused_input_on_gamepad: bool,
    /// `IngameFancyUI.CanCover()`, evaluated by the caller only when vanilla evaluates it (the `||` chain of 976-990, once
    /// per tick when the earlier terms are false). Its one-frame flag clear is the caller's.
    pub ingame_fancy_ui_can_cover: bool,
    /// `Main.SmartCursorWanted_GamePad` (Main.cs 2097). Written by `HandleDpadSnap`; the caller copies it back.
    pub smart_cursor_wanted_gamepad: bool,
    /// `Main.mapFullscreen`, `Main.mapFullscreenPos` and `Main.mapFullscreenScale` (the left stick pans the full map).
    /// `map_fullscreen_pos` is written by `GamePadInput`; the caller copies it back.
    pub map_fullscreen: bool,
    pub map_fullscreen_pos: (f32, f32),
    pub map_fullscreen_scale: f32,
    /// The effects of the calls made with this env, in order. The caller drains it.
    pub effects: Vec<InputEffect>,
}

impl Default for InputEnv {
    fn default() -> Self {
        InputEnv {
            force_gamepad: false,
            game_menu: false,
            ingame_options_window: false,
            player_inventory: false,
            in_game_ui_has_state: false,
            invisible_cursor_for_gamepad: true,
            game_paused: false,
            show_frame_rate: false,
            gamepad_disable_instructions_display: false,
            ui_scale: 1.0,
            ui_link_available: false,
            ui_link_current_point: 0,
            circular_radial_opacity: 0.0,
            quicks_radial_opacity: 0.0,
            allow_input_processing: false,
            local_player: LocalPlayerFacts::default(),
            mouse_item: ItemFacts::default(),
            keyboard_device: Vec::new(),
            key_state: Vec::new(),
            input_text: Vec::new(),
            old_input_text: Vec::new(),
            key_count: 0,
            effects: Vec::new(),
            old_key_state: Vec::new(),
            block_key: "None".to_string(),
            main_mouse_x: 0,
            main_mouse_y: 0,
            main_last_mouse_x: 0,
            main_last_mouse_y: 0,
            main_mouse_left: false,
            main_mouse_right: false,
            block_mouse: false,
            main_screen_width: 0,
            main_screen_height: 0,
            gamepad_cursor_alpha: 0.0,
            smart_cursor_is_used: false,
            view: ViewValues::default(),
            block_gamepads_entirely: false,
            allow_unfocused_input_on_gamepad: false,
            ingame_fancy_ui_can_cover: false,
            smart_cursor_wanted_gamepad: false,
            map_fullscreen: false,
            map_fullscreen_pos: (0.0, 0.0),
            map_fullscreen_scale: 1.0,
        }
    }
}

impl InputEnv {
    /// `FocusHelper.AllowInputProcessingForGamepad` (FocusHelper.cs 113-124).
    pub fn allow_input_processing_for_gamepad(&self) -> bool {
        self.allow_input_processing || self.allow_unfocused_input_on_gamepad
    }
}

/// `PlayerInput.FastUseItemMemory` (PlayerInput.cs 147-214). The C# keeps a `Player` reference; the only caller passes
/// `Main.LocalPlayer`, so the port reads the local player from the env at call time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FastUseItemMemory {
    slot: i32,
    item_type: i32,
    should_fast_use: bool,
    is_mouse_item: bool,
}

impl FastUseItemMemory {
    /// `TryStartForItemSlot`. Returns false (and clears) when the player is using an item or the slot is out of range.
    /// Otherwise records the slot and type, and queues `PickupItemIntoMouse`.
    pub fn try_start_for_item_slot(&mut self, item_slot: i32, env: &mut InputEnv) -> bool {
        if env.local_player.using_or_reusing_item {
            return false;
        }
        if item_slot < 0 || item_slot >= FAST_USE_SLOT_LIMIT {
            self.clear();
            return false;
        }
        self.slot = item_slot;
        self.item_type = env.local_player.inventory[item_slot as usize].item_type;
        self.should_fast_use = true;
        self.is_mouse_item = false;
        env.effects.push(InputEffect::PickupItemIntoMouse { slot: item_slot as usize });
        true
    }

    /// `TryStartForMouse`: records the mouse item's type. Returns false when the player is using an item.
    pub fn try_start_for_mouse(&mut self, env: &InputEnv) -> bool {
        if env.local_player.using_or_reusing_item {
            return false;
        }
        self.slot = -1;
        self.item_type = env.mouse_item.item_type;
        self.should_fast_use = true;
        self.is_mouse_item = true;
        true
    }

    /// `Clear`.
    pub fn clear(&mut self) {
        self.should_fast_use = false;
    }

    /// `CanFastUse`: the memory is armed and the remembered item is still in the same place with the same type.
    pub fn can_fast_use(&self, env: &InputEnv) -> bool {
        if !self.should_fast_use {
            return false;
        }
        if self.is_mouse_item {
            return env.mouse_item.item_type == self.item_type;
        }
        env.local_player.inventory[self.slot as usize].item_type == self.item_type
    }

    /// `EndFastUse`: when armed, swaps the mouse item into an empty slot (inventory path only), then clears.
    pub fn end_fast_use(&mut self, env: &mut InputEnv) {
        if self.should_fast_use {
            if !self.is_mouse_item && env.local_player.inventory[self.slot as usize].is_air() {
                env.effects.push(InputEffect::SwapMouseItemWithSlot { slot: self.slot as usize });
            }
            self.clear();
        }
    }
}

/// The statics of `PlayerInput` that sub-step 9a4a ports, in the C# declaration order.
#[derive(Clone, Debug, PartialEq)]
pub struct InputState {
    /// `SettingsForUI` (the cursor mode and its counter).
    pub settings: SettingsForUI,
    /// `MiscSettingsTEMP.HotbarRadialShouldBeUsed` (default true).
    pub hotbar_radial_should_be_used: bool,
    /// `LockGamepadTileUseButton`.
    pub lock_gamepad_tile_use_button: bool,
    /// `_listeningTrigger` (None is C# null: no rebinding in progress).
    pub listening_trigger: Option<String>,
    /// `_listeningInputMode`.
    pub listening_input_mode: InputMode,
    /// `_inputMode` (default `Keyboard`).
    pub input_mode: InputMode,
    /// `_invalidatorCheck`: the pressed keys (`"A, Space, "`) at the last activity change.
    pub invalidator_check: String,
    /// `_lastActivityState`.
    pub last_activity_state: bool,
    /// `_fastUseMemory`.
    pub fast_use_memory: FastUseItemMemory,
    /// `_InBuildingMode`.
    pub in_building_mode: bool,
    /// `_UIPointForBuildingMode` (default -1).
    pub ui_point_for_building_mode: i32,
    /// `WritingText` (set by the text input code; read by the dump).
    pub writing_text: bool,
    /// `MouseInfo` (the current mouse state the input layer keeps; reset on an activity change).
    pub mouse_info: MouseState,
    /// `MouseInfoOld`.
    pub mouse_info_old: MouseState,
    /// `HousingMouseOffset` (world pixels from the local player's centre).
    pub housing_mouse_offset: (f32, f32),
    /// `_originalScreenWidth` (written by the screen cache of 9a4b).
    pub original_screen_width: i32,
    /// `_originalScreenHeight`.
    pub original_screen_height: i32,
    /// `MouseX` and `MouseY` (the processed mouse position, in UI pixels; read by the cursor and the navigator).
    pub mouse_x: i32,
    pub mouse_y: i32,
    /// `PreUIX`, `PreUIY` (the position cached before the UI zoom; `NavigatorCachePosition`).
    pub pre_ui_x: i32,
    pub pre_ui_y: i32,
    /// `PreLockOnX`, `PreLockOnY` (`LockOnCachePosition`).
    pub pre_lock_on_x: i32,
    pub pre_lock_on_y: i32,
    /// `_originalMouseX`, `_originalMouseY`, `_originalLastMouseX`, `_originalLastMouseY` (the zoom caches).
    pub original_mouse_x: i32,
    pub original_mouse_y: i32,
    pub original_last_mouse_x: i32,
    pub original_last_mouse_y: i32,
    /// `ScrollWheelValue`, `ScrollWheelValueOld`, `ScrollWheelDelta`, `ScrollWheelDeltaForUI`.
    pub scroll_wheel_value: i32,
    pub scroll_wheel_value_old: i32,
    pub scroll_wheel_delta: i32,
    pub scroll_wheel_delta_for_ui: i32,
    /// `GamepadScrollValue` (added to the wheel in `GamePadInput`, which is 9a5).
    pub gamepad_scroll_value: i32,
    /// `GamepadThumbstickLeft` and `GamepadThumbstickRight` (zeroed by `UpdateInput`; set by the gamepad part, 9a5).
    pub gamepad_thumbstick_left: (f32, f32),
    pub gamepad_thumbstick_right: (f32, f32),
    /// `MouseKeys`: the mouse button names pressed this tick (`Mouse1`..`Mouse5`).
    pub mouse_keys: Vec<String>,
    /// `RawMouseScale` (default one).
    pub raw_mouse_scale: (f32, f32),
    /// `PreventFirstMousePositionGrab`.
    pub prevent_first_mouse_position_grab: bool,
    /// `GrappleAndInteractAreShared` (set by `UpdateInput`).
    pub grapple_and_interact_are_shared: bool,
    /// `GamepadAllowScrolling` (PlayerInput.cs 301; default false).
    pub gamepad_allow_scrolling: bool,
    /// `DpadSnapCooldown` (PlayerInput.cs 337; four counters).
    pub dpad_snap_cooldown: [i32; 4],
    /// `PreventCursorModeSwappingToGamepad` (PlayerInput.cs 333).
    pub prevent_cursor_mode_swapping_to_gamepad: bool,
    /// The last `smartSelectPointer.UpdateSize` and `UpdateCenter` values (`SmartSelectGamepadPointer` is a later stop,
    /// 9a7; these are the values `GamePadInput` hands it, 1200-1220).
    pub smart_select_size: (f32, f32),
    pub smart_select_center: (f32, f32),
    /// `NavigatorRebindingLock`.
    pub navigator_rebinding_lock: i32,
    /// `_canReleaseRebindingLock` (default true).
    pub can_release_rebinding_lock: bool,
    /// `_memoOfLastPoint` (default -1).
    pub memo_of_last_point: i32,
    /// `PlayerInput.BlockedKey` (PlayerInput.cs 245): a public static that vanilla declares as "" and never assigns or reads.
    /// Kept as a field so the port has the same value; nothing in the input path uses it.
    pub blocked_key: String,
    /// Set when a profile write happened (a rebinding capture, a controls screen change) and not yet saved to
    /// `input profiles.json`. `controls_glue::save_settings` writes the file on every settings save and clears this.
    pub profile_changed: bool,
}

impl Default for InputState {
    fn default() -> Self {
        InputState {
            settings: SettingsForUI::default(),
            hotbar_radial_should_be_used: true,
            lock_gamepad_tile_use_button: false,
            listening_trigger: None,
            listening_input_mode: InputMode::Keyboard,
            input_mode: InputMode::Keyboard,
            invalidator_check: String::new(),
            last_activity_state: false,
            fast_use_memory: FastUseItemMemory::default(),
            in_building_mode: false,
            ui_point_for_building_mode: -1,
            writing_text: false,
            mouse_info: MouseState::default(),
            mouse_info_old: MouseState::default(),
            housing_mouse_offset: (0.0, 0.0),
            original_screen_width: 0,
            original_screen_height: 0,
            mouse_x: 0,
            mouse_y: 0,
            pre_ui_x: 0,
            pre_ui_y: 0,
            pre_lock_on_x: 0,
            pre_lock_on_y: 0,
            original_mouse_x: 0,
            original_mouse_y: 0,
            original_last_mouse_x: 0,
            original_last_mouse_y: 0,
            scroll_wheel_value: 0,
            scroll_wheel_value_old: 0,
            scroll_wheel_delta: 0,
            scroll_wheel_delta_for_ui: 0,
            gamepad_scroll_value: 0,
            gamepad_thumbstick_left: (0.0, 0.0),
            gamepad_thumbstick_right: (0.0, 0.0),
            mouse_keys: Vec::new(),
            raw_mouse_scale: (1.0, 1.0),
            prevent_first_mouse_position_grab: false,
            grapple_and_interact_are_shared: false,
            gamepad_allow_scrolling: false,
            dpad_snap_cooldown: [0; 4],
            prevent_cursor_mode_swapping_to_gamepad: false,
            smart_select_size: (0.0, 0.0),
            smart_select_center: (0.0, 0.0),
            navigator_rebinding_lock: 0,
            can_release_rebinding_lock: true,
            memo_of_last_point: -1,
            blocked_key: String::new(),
            profile_changed: false,
        }
    }
}

/// `PlayerInput.IsImeStateKeycode`: the keys 240 to `Pa1` (253) are IME state codes.
fn is_ime_state_keycode(k: Keys) -> bool {
    let v = k.value();
    v >= 240 && v <= Keys::Pa1.value()
}

/// `PlayerInput.GetPressedKeys`: the pressed keys in order, without `None`, `Kanji` and the IME state codes.
pub fn get_pressed_keys(key_state: &[Keys]) -> Vec<Keys> {
    key_state
        .iter()
        .copied()
        .filter(|k| !(*k == Keys::None || *k == Keys::Kanji || is_ime_state_keycode(*k)))
        .collect()
}

/// The concatenation `string.Concat(text, pressedKeys[i], ", ")` the C# builds: each name followed by `, `.
pub fn concat_pressed_keys(keys: &[Keys]) -> String {
    let mut text = String::new();
    for k in keys {
        text.push_str(k.name());
        text.push_str(", ");
    }
    text
}

/// `TriggersSet.IsInputFromGamepad` (TriggersSet.cs 937): the keyboard, keyboard UI and mouse modes are not gamepad input.
pub fn is_input_from_gamepad(mode: InputMode) -> bool {
    (mode as i32 as u32) > 2
}

impl InputState {
    /// A fresh state (the statics at their C# initial values).
    pub fn new() -> Self {
        Self::default()
    }

    /// `CurrentInputMode` (get).
    pub fn current_input_mode(&self) -> InputMode {
        self.input_mode
    }

    /// `CurrentInputMode` (set). The value is ignored when `ForceGamepad` is on and the current mode is a gamepad mode,
    /// unless the new mode is a gamepad mode. `InputEffect::BindingChange` is queued when `UsingGamepad` changes.
    pub fn set_current_input_mode(&mut self, value: InputMode, env: &mut InputEnv) {
        let using_gamepad = self.using_gamepad();
        if !(env.force_gamepad & using_gamepad) || value == InputMode::XBoxGamepad || value == InputMode::XBoxGamepadUI {
            self.input_mode = value;
            if self.using_gamepad() != using_gamepad {
                env.effects.push(InputEffect::BindingChange);
            }
        }
    }

    /// `UsingGamepad`: `XBoxGamepad`, or `XBoxGamepadUI`.
    pub fn using_gamepad(&self) -> bool {
        match self.input_mode {
            InputMode::XBoxGamepad => true,
            InputMode::XBoxGamepadUI => true,
            _ => false,
        }
    }

    /// `UsingGamepadUI`: `CurrentInputMode == XBoxGamepadUI`.
    pub fn using_gamepad_ui(&self) -> bool {
        self.input_mode == InputMode::XBoxGamepadUI
    }

    /// `IgnoreMouseInterface`: true while the local player uses an item (outside the game pause and the gamepad), or
    /// when the gamepad is in use and the UI link navigator is not available. The Steam Deck branch is folded (D3).
    pub fn ignore_mouse_interface(&self, env: &InputEnv) -> bool {
        if env.local_player.using_or_reusing_item && !self.using_gamepad() && !env.game_paused {
            return true;
        }
        self.using_gamepad() && !env.ui_link_available
    }

    /// `CursorIsBusy`: `if (!(CircularRadialOpacity > 0f)) return QuicksRadialOpacity > 0f; return true;`
    pub fn cursor_is_busy(env: &InputEnv) -> bool {
        if !(env.circular_radial_opacity > 0.0) {
            return env.quicks_radial_opacity > 0.0;
        }
        true
    }

    /// `ControllerHousingCursorActive`: the UI gamepad is on a housing point (600 to 649).
    pub fn controller_housing_cursor_active(&self, env: &InputEnv) -> bool {
        if self.input_mode == InputMode::XBoxGamepadUI && env.ui_link_current_point >= 600 {
            return env.ui_link_current_point < 650;
        }
        false
    }

    /// `InvisibleGamepadInMenus`.
    pub fn invisible_gamepad_in_menus(&self, env: &InputEnv) -> bool {
        if self.controller_housing_cursor_active(env) {
            return false;
        }
        let no_menu = !env.game_menu
            && !env.ingame_options_window
            && !env.player_inventory
            && env.local_player.talk_npc == -1
            && env.local_player.sign == -1
            && !env.in_game_ui_has_state;
        if no_menu || self.in_building_mode || !env.invisible_cursor_for_gamepad {
            if Self::cursor_is_busy(env) {
                return !self.in_building_mode;
            }
            return false;
        }
        true
    }

    /// `ShouldFastUseItem`.
    pub fn should_fast_use_item(&self, env: &InputEnv) -> bool {
        self.fast_use_memory.can_fast_use(env)
    }

    /// `InBuildingMode`.
    pub fn in_building_mode(&self) -> bool {
        self.in_building_mode
    }

    /// `RealScreenWidth`.
    pub fn real_screen_width(&self) -> i32 {
        self.original_screen_width
    }

    /// `RealScreenHeight`.
    pub fn real_screen_height(&self) -> i32 {
        self.original_screen_height
    }

    /// `UIScreenWidth`: `(int)((float)_originalScreenWidth / Main.UIScale)`.
    pub fn ui_screen_width(&self, env: &InputEnv) -> i32 {
        (self.original_screen_width as f32 / env.ui_scale) as i32
    }

    /// `UIScreenHeight`.
    pub fn ui_screen_height(&self, env: &InputEnv) -> i32 {
        (self.original_screen_height as f32 / env.ui_scale) as i32
    }

    /// `OriginalScreenSize`.
    pub fn original_screen_size(&self) -> (f32, f32) {
        (self.original_screen_width as f32, self.original_screen_height as f32)
    }

    /// `HousingWorldPosition` (get): `Main.LocalPlayer.Center + HousingMouseOffset`.
    pub fn housing_world_position(&self, env: &InputEnv) -> (f32, f32) {
        let c = env.local_player.center;
        (c.0 + self.housing_mouse_offset.0, c.1 + self.housing_mouse_offset.1)
    }

    /// `HousingWorldPosition` (set): `HousingMouseOffset = value - Main.LocalPlayer.Center`.
    pub fn set_housing_world_position(&mut self, value: (f32, f32), env: &InputEnv) {
        let c = env.local_player.center;
        self.housing_mouse_offset = (value.0 - c.0, value.1 - c.1);
    }

    /// `ListenFor`: the rebinding capture. `None` ends the capture (the C# passes null).
    pub fn listen_for(&mut self, trigger_name: Option<&str>, input_mode: InputMode) {
        self.listening_trigger = trigger_name.map(str::to_owned);
        self.listening_input_mode = input_mode;
    }

    /// `ListeningTrigger`.
    pub fn listening_trigger(&self) -> Option<&str> {
        self.listening_trigger.as_deref()
    }

    /// `CurrentlyRebinding`: `_listeningTrigger != null`.
    pub fn currently_rebinding(&self) -> bool {
        self.listening_trigger.is_some()
    }

    /// `InvalidateKeyboardSwap`: true while the pressed keys still equal the ones recorded at the last activity change.
    /// Otherwise the record is cleared and false is returned.
    pub fn invalidate_keyboard_swap(&mut self, env: &InputEnv) -> bool {
        if self.invalidator_check.is_empty() {
            return false;
        }
        let text = concat_pressed_keys(&get_pressed_keys(&env.key_state));
        if text == self.invalidator_check {
            return true;
        }
        self.invalidator_check.clear();
        false
    }

    /// `ResetInputsOnActiveStateChange`. On a change of `FocusHelper.AllowInputProcessing`: clears the mouse infos, sets
    /// `Main.keyState`, `inputText` and `oldInputText` to the device's keys, sets `keyCount` to 0, resets the triggers
    /// twice (vanilla calls `Triggers.Reset()` twice; the second call is kept), and records the pressed keys of the new
    /// `keyState` in `invalidator_check`. The last state is always stored.
    pub fn reset_inputs_on_active_state_change(&mut self, triggers: &mut TriggersPack, env: &mut InputEnv) {
        let allow_input_processing = env.allow_input_processing;
        if self.last_activity_state != allow_input_processing {
            self.mouse_info = MouseState::default();
            self.mouse_info_old = MouseState::default();
            env.key_state = env.keyboard_device.clone();
            env.input_text = env.keyboard_device.clone();
            env.old_input_text = env.keyboard_device.clone();
            env.key_count = 0;
            triggers.reset();
            triggers.reset();
            self.invalidator_check = concat_pressed_keys(&get_pressed_keys(&env.key_state));
        }
        self.last_activity_state = allow_input_processing;
    }

    /// `EnterBuildingMode`: does nothing while the local player uses an item. Otherwise plays sound 10, enters the mode,
    /// remembers the UI point, and takes the item at that point into an empty mouse hand.
    pub fn enter_building_mode(&mut self, env: &mut InputEnv) {
        if env.local_player.using_or_reusing_item {
            return;
        }
        env.effects.push(InputEffect::PlaySound(10));
        self.in_building_mode = true;
        self.ui_point_for_building_mode = env.ui_link_current_point;
        if env.mouse_item.is_air() {
            let point = self.ui_point_for_building_mode;
            if point < 50 && point >= 0 && env.local_player.inventory[point as usize].stack > 0 {
                env.effects.push(InputEffect::SwapMouseItemWithSlot { slot: point as usize });
            }
        }
    }

    /// `ExitBuildingMode(quiet)`: plays sound 11 unless quiet, leaves the mode, gives the mouse interface to the local
    /// player on a gamepad, moves the navigator back to the remembered point, and puts a stack back in the slot when the
    /// slot is empty and the item animation has ended. Then forgets the point.
    pub fn exit_building_mode(&mut self, quiet: bool, env: &mut InputEnv) {
        if !quiet {
            env.effects.push(InputEffect::PlaySound(11));
        }
        self.in_building_mode = false;
        if self.using_gamepad() {
            env.effects.push(InputEffect::SetLocalMouseInterface(true));
        }
        env.effects.push(InputEffect::NavigatorChangePoint(self.ui_point_for_building_mode));
        if env.mouse_item.stack > 0 && env.local_player.item_animation == 0 {
            let point = self.ui_point_for_building_mode;
            if point < 50 && point >= 0 && env.local_player.inventory[point as usize].stack <= 0 {
                env.effects.push(InputEffect::SwapMouseItemWithSlot { slot: point as usize });
            }
        }
        self.ui_point_for_building_mode = -1;
    }

    /// `VerifyBuildingMode`: leaves the building mode (not quiet) when the mouse item is gone or the player is dead.
    pub fn verify_building_mode(&mut self, env: &mut InputEnv) {
        if self.in_building_mode {
            let mut leave = false;
            if env.mouse_item.stack <= 0 {
                leave = true;
            }
            if env.local_player.dead {
                leave = true;
            }
            if leave {
                self.exit_building_mode(false, env);
            }
        }
    }

    /// `SettingsForUI.TryRevertingToMouseMode` (the C# nested class, PlayerInput.cs 96-103): when the counter is 0 or
    /// less, switches to the mouse cursor and the mouse input mode, clears the used movement key, and queues the
    /// navigator uncache.
    pub fn try_reverting_to_mouse_mode(&mut self, triggers: &mut TriggersPack, env: &mut InputEnv) {
        if self.settings.frames_since_last_time_in_mouse_mode <= 0 {
            self.settings.set_cursor_mode(crate::enums::CursorMode::Mouse, env.force_gamepad);
            self.set_current_input_mode(InputMode::Mouse, env);
            triggers.current.used_movement_key = false;
            self.navigator_uncache_position();
        }
    }

    /// `TriggersSet.ShouldLockTileUsage` (TriggersSet.cs 928): with the lock on, the gamepad blocks tile use.
    pub fn should_lock_tile_usage(&self) -> bool {
        if self.lock_gamepad_tile_use_button {
            return self.using_gamepad();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::CursorMode;

    const ALL_MODES: [InputMode; 5] = InputMode::ALL;

    fn item(t: i32, stack: i32) -> ItemFacts {
        ItemFacts { item_type: t, stack, ..ItemFacts::default() }
    }

    fn with_mode(mode: InputMode) -> InputState {
        let mut s = InputState::new();
        s.input_mode = mode;
        s
    }

    /// Independent statement of the mode table (not the code under test): a gamepad mode is on in the XBox modes.
    fn expected_gamepad(mode: InputMode) -> bool {
        matches!(mode, InputMode::XBoxGamepad | InputMode::XBoxGamepadUI)
    }

    #[test]
    fn using_gamepad_and_ui_truth_table() {
        for mode in ALL_MODES {
            let s = with_mode(mode);
            assert_eq!(s.using_gamepad(), expected_gamepad(mode), "{mode:?}");
            assert_eq!(s.using_gamepad_ui(), mode == InputMode::XBoxGamepadUI, "{mode:?}");
        }
    }

    #[test]
    fn mode_setter_every_transition_without_force() {
        for from in ALL_MODES {
            for to in ALL_MODES {
                let mut s = with_mode(from);
                let mut env = InputEnv::default();
                s.set_current_input_mode(to, &mut env);
                assert_eq!(s.current_input_mode(), to, "{from:?} -> {to:?}");
                let changed = expected_gamepad(from) != expected_gamepad(to);
                assert_eq!(env.effects.contains(&InputEffect::BindingChange), changed, "event {from:?} -> {to:?}");
                assert!(env.effects.len() <= 1);
            }
        }
    }

    #[test]
    fn mode_setter_with_force_gamepad_table() {
        // With ForceGamepad: a gamepad mode cannot be left for a keyboard or mouse mode; a gamepad target always sticks.
        for from in ALL_MODES {
            for to in ALL_MODES {
                let mut s = with_mode(from);
                let mut env = InputEnv { force_gamepad: true, ..InputEnv::default() };
                s.set_current_input_mode(to, &mut env);
                let blocked = expected_gamepad(from) && !expected_gamepad(to);
                let expected = if blocked { from } else { to };
                assert_eq!(s.current_input_mode(), expected, "forced {from:?} -> {to:?}");
                let changed = s.using_gamepad() != expected_gamepad(from);
                assert_eq!(env.effects.contains(&InputEffect::BindingChange), changed, "forced event {from:?} -> {to:?}");
            }
        }
    }

    #[test]
    fn keyboard_to_xbox_then_back_queues_two_binding_changes() {
        let mut s = InputState::new();
        let mut env = InputEnv::default();
        s.set_current_input_mode(InputMode::XBoxGamepad, &mut env);
        s.set_current_input_mode(InputMode::XBoxGamepadUI, &mut env);
        s.set_current_input_mode(InputMode::Mouse, &mut env);
        assert_eq!(env.effects, vec![InputEffect::BindingChange, InputEffect::BindingChange]);
    }

    #[test]
    fn ignore_mouse_interface_rules() {
        let mut env = InputEnv::default();
        env.local_player.using_or_reusing_item = true;
        let keyboard = with_mode(InputMode::Keyboard);
        assert!(keyboard.ignore_mouse_interface(&env), "using an item, keyboard, not paused");
        env.game_paused = true;
        assert!(!keyboard.ignore_mouse_interface(&env), "paused: the item rule does not apply");
        env.game_paused = false;
        let pad = with_mode(InputMode::XBoxGamepad);
        // The item rule needs the keyboard or mouse: on the gamepad only the navigator availability counts.
        env.ui_link_available = false;
        assert!(pad.ignore_mouse_interface(&env), "gamepad, navigator not available");
        env.ui_link_available = true;
        assert!(!pad.ignore_mouse_interface(&env), "gamepad, navigator available");
    }

    #[test]
    fn cursor_is_busy_rule() {
        let mut env = InputEnv::default();
        assert!(!InputState::cursor_is_busy(&env));
        env.quicks_radial_opacity = 0.1;
        assert!(InputState::cursor_is_busy(&env));
        env.quicks_radial_opacity = 0.0;
        env.circular_radial_opacity = 0.5;
        assert!(InputState::cursor_is_busy(&env));
    }

    #[test]
    fn controller_housing_range() {
        let mut env = InputEnv::default();
        let ui = with_mode(InputMode::XBoxGamepadUI);
        for (point, expected) in [(599, false), (600, true), (649, true), (650, false)] {
            env.ui_link_current_point = point;
            assert_eq!(ui.controller_housing_cursor_active(&env), expected, "point {point}");
            assert!(!with_mode(InputMode::XBoxGamepad).controller_housing_cursor_active(&env), "only in the UI mode");
        }
    }

    #[test]
    fn invisible_gamepad_in_menus_rules() {
        let pad = with_mode(InputMode::XBoxGamepad);
        let mut env = InputEnv::default();
        // Nothing open, nothing busy: the cursor is shown (false).
        assert!(!pad.invisible_gamepad_in_menus(&env));
        // Nothing open but a radial is busy: invisible (returns !InBuildingMode).
        env.quicks_radial_opacity = 0.2;
        assert!(pad.invisible_gamepad_in_menus(&env));
        env.quicks_radial_opacity = 0.0;
        // A menu is open: the rule's first condition fails, so invisible (true).
        env.game_menu = true;
        assert!(pad.invisible_gamepad_in_menus(&env));
        env.game_menu = false;
        // Building mode: the first branch is taken; not busy gives false, busy gives !building = false.
        let mut building = with_mode(InputMode::XBoxGamepad);
        building.in_building_mode = true;
        assert!(!building.invisible_gamepad_in_menus(&env));
        env.quicks_radial_opacity = 0.2;
        assert!(!building.invisible_gamepad_in_menus(&env));
        env.quicks_radial_opacity = 0.0;
        // The option switched off: the first branch is taken, so with nothing busy the cursor is shown.
        let env2 = InputEnv { invisible_cursor_for_gamepad: false, ..InputEnv::default() };
        assert!(!pad.invisible_gamepad_in_menus(&env2));
        // Housing point: never invisible.
        let ui = with_mode(InputMode::XBoxGamepadUI);
        let mut env3 = InputEnv { ui_link_current_point: 620, ..InputEnv::default() };
        assert!(!ui.invisible_gamepad_in_menus(&env3));
        env3.ui_link_current_point = 0;
        assert!(!ui.invisible_gamepad_in_menus(&env3));
    }

    #[test]
    fn listen_for_and_capture_flags() {
        let mut s = InputState::new();
        assert!(!s.currently_rebinding());
        assert_eq!(s.listening_trigger(), None);
        s.listen_for(Some("Jump"), InputMode::XBoxGamepad);
        assert!(s.currently_rebinding());
        assert_eq!(s.listening_trigger(), Some("Jump"));
        assert_eq!(s.listening_input_mode, InputMode::XBoxGamepad);
        s.listen_for(None, InputMode::Keyboard);
        assert!(!s.currently_rebinding());
        assert_eq!(s.listening_input_mode, InputMode::Keyboard, "the mode is stored even with no trigger");
    }

    #[test]
    fn get_pressed_keys_drops_none_kanji_and_ime_codes() {
        let keys = [Keys::A, Keys::None, Keys::Kanji, Keys::Space];
        assert_eq!(get_pressed_keys(&keys), vec![Keys::A, Keys::Space]);
        for k in Keys::ALL {
            let v = k.value();
            let dropped = *k == Keys::None || *k == Keys::Kanji || (240..=253).contains(&v);
            assert_eq!(get_pressed_keys(&[*k]).is_empty(), dropped, "{k:?} = {v}");
        }
    }

    #[test]
    fn concat_pressed_keys_format() {
        assert_eq!(concat_pressed_keys(&[Keys::A, Keys::Space]), "A, Space, ");
        assert_eq!(concat_pressed_keys(&[]), "");
    }

    #[test]
    fn reset_on_activity_change_resets_triggers_twice_and_copies_keys() {
        let mut s = InputState::new();
        let mut triggers = TriggersPack::new();
        triggers.initialize();
        triggers.current.set_key_bool("MouseLeft", true);
        let mut env = InputEnv {
            allow_input_processing: true,
            keyboard_device: vec![Keys::A, Keys::Space],
            key_count: 7,
            ..InputEnv::default()
        };
        s.mouse_info = MouseState { x: 3, y: 4, scroll_wheel_value: 5, buttons: [true; 5] };
        s.reset_inputs_on_active_state_change(&mut triggers, &mut env);
        assert_eq!(env.key_state, vec![Keys::A, Keys::Space]);
        assert_eq!(env.input_text, env.key_state);
        assert_eq!(env.old_input_text, env.key_state);
        assert_eq!(env.key_count, 0);
        assert_eq!(s.mouse_info, MouseState::default());
        assert!(!triggers.old.key_bool("MouseLeft"), "the second Reset clears Old (kept vanilla call)");
        assert!(!triggers.current.key_bool("MouseLeft"));
        assert_eq!(s.invalidator_check, "A, Space, ");
        assert!(s.last_activity_state);
    }

    #[test]
    fn a_single_reset_would_leave_old_set_so_the_double_call_matters() {
        let mut triggers = TriggersPack::new();
        triggers.initialize();
        triggers.current.set_key_bool("MouseLeft", true);
        triggers.reset();
        assert!(triggers.old.key_bool("MouseLeft"));
    }

    #[test]
    fn reset_does_nothing_when_the_activity_state_is_unchanged() {
        let mut s = InputState::new();
        let mut triggers = TriggersPack::new();
        triggers.initialize();
        triggers.current.set_key_bool("MouseLeft", true);
        let mut env = InputEnv { allow_input_processing: false, keyboard_device: vec![Keys::A], ..InputEnv::default() };
        s.reset_inputs_on_active_state_change(&mut triggers, &mut env);
        assert!(triggers.current.key_bool("MouseLeft"), "false to false: no change");
        assert!(env.key_state.is_empty());
        assert_eq!(s.invalidator_check, "");
    }

    #[test]
    fn invalidate_keyboard_swap_matches_then_clears() {
        let mut s = InputState::new();
        let mut env = InputEnv { key_state: vec![Keys::A], ..InputEnv::default() };
        assert!(!s.invalidate_keyboard_swap(&env), "empty record: false");
        s.invalidator_check = "A, ".to_owned();
        assert!(s.invalidate_keyboard_swap(&env), "same keys: true, record kept");
        assert_eq!(s.invalidator_check, "A, ");
        env.key_state = vec![Keys::B];
        assert!(!s.invalidate_keyboard_swap(&env), "different keys: false");
        assert_eq!(s.invalidator_check, "", "and the record is cleared");
    }

    #[test]
    fn fast_use_from_an_inventory_slot() {
        let mut s = InputState::new();
        let mut env = InputEnv::default();
        env.local_player.inventory[3] = item(5, 1);
        assert!(s.fast_use_memory.try_start_for_item_slot(3, &mut env));
        assert_eq!(env.effects, vec![InputEffect::PickupItemIntoMouse { slot: 3 }]);
        assert!(s.should_fast_use_item(&env));
        env.local_player.inventory[3] = item(9, 1);
        assert!(!s.should_fast_use_item(&env), "the slot changed type");
    }

    #[test]
    fn fast_use_rejects_out_of_range_and_busy_player() {
        let mut m = FastUseItemMemory::default();
        let mut env = InputEnv::default();
        assert!(m.try_start_for_item_slot(0, &mut env));
        assert!(!m.try_start_for_item_slot(50, &mut env), "50 is out of range");
        assert!(!m.can_fast_use(&env), "out of range clears the memory");
        assert!(!m.try_start_for_item_slot(-1, &mut env));
        env.local_player.using_or_reusing_item = true;
        assert!(!m.try_start_for_item_slot(0, &mut env));
        assert!(!m.try_start_for_mouse(&env));
        assert_eq!(env.effects.len(), 1, "only the first pickup was queued");
    }

    #[test]
    fn fast_use_from_the_mouse_item() {
        let mut m = FastUseItemMemory::default();
        let mut env = InputEnv { mouse_item: item(7, 2), ..InputEnv::default() };
        assert!(m.try_start_for_mouse(&env));
        assert!(m.can_fast_use(&env));
        env.mouse_item = item(8, 2);
        assert!(!m.can_fast_use(&env));
        env.mouse_item = item(7, 2);
        assert!(m.can_fast_use(&env));
        assert!(env.effects.is_empty(), "the mouse path queues no pickup");
    }

    #[test]
    fn end_fast_use_swaps_only_into_an_empty_inventory_slot() {
        // Inventory path, slot empty: swap queued.
        let mut m = FastUseItemMemory::default();
        let mut env = InputEnv::default();
        m.try_start_for_item_slot(2, &mut env);
        env.effects.clear();
        env.local_player.inventory[2] = ItemFacts::default();
        m.end_fast_use(&mut env);
        assert_eq!(env.effects, vec![InputEffect::SwapMouseItemWithSlot { slot: 2 }]);
        assert!(!m.can_fast_use(&env), "cleared");
        // Slot not empty: no swap.
        let mut env = InputEnv::default();
        env.local_player.inventory[2] = item(4, 3);
        m.try_start_for_item_slot(2, &mut env);
        env.effects.clear();
        m.end_fast_use(&mut env);
        assert!(env.effects.is_empty());
        // Mouse path: never a swap; not armed: nothing.
        let mut env = InputEnv { mouse_item: item(4, 1), ..InputEnv::default() };
        m.try_start_for_mouse(&env);
        m.end_fast_use(&mut env);
        assert!(env.effects.is_empty());
        m.end_fast_use(&mut env);
        assert!(env.effects.is_empty());
    }

    #[test]
    fn item_is_air_rule() {
        assert!(item(0, 5).is_air(), "type 0 is air whatever the stack");
        assert!(item(3, 0).is_air());
        assert!(!item(3, 1).is_air());
        assert!(item(-1, 9).is_air(), "a negative type is air");
    }

    #[test]
    fn enter_building_mode_takes_the_point_item_when_the_mouse_is_empty() {
        let mut s = InputState::new();
        let mut env = InputEnv { ui_link_current_point: 12, ..InputEnv::default() };
        env.local_player.inventory[12] = item(5, 2);
        s.enter_building_mode(&mut env);
        assert_eq!(env.effects, vec![InputEffect::PlaySound(10), InputEffect::SwapMouseItemWithSlot { slot: 12 }]);
        assert!(s.in_building_mode());
        assert_eq!(s.ui_point_for_building_mode, 12);
    }

    #[test]
    fn enter_building_mode_keeps_a_held_mouse_item_and_ignores_a_busy_player() {
        let mut s = InputState::new();
        let mut env = InputEnv { ui_link_current_point: 12, mouse_item: item(4, 1), ..InputEnv::default() };
        env.local_player.inventory[12] = item(5, 2);
        s.enter_building_mode(&mut env);
        assert_eq!(env.effects, vec![InputEffect::PlaySound(10)], "a held mouse item is not swapped");
        let mut s = InputState::new();
        let mut env = InputEnv::default();
        env.local_player.using_or_reusing_item = true;
        s.enter_building_mode(&mut env);
        assert!(!s.in_building_mode());
        assert!(env.effects.is_empty());
    }

    #[test]
    fn exit_building_mode_effects_in_order() {
        let mut s = with_mode(InputMode::XBoxGamepad);
        s.in_building_mode = true;
        s.ui_point_for_building_mode = 20;
        let mut env = InputEnv { mouse_item: item(4, 1), ..InputEnv::default() };
        env.local_player.inventory[20] = ItemFacts::default();
        s.exit_building_mode(false, &mut env);
        assert_eq!(
            env.effects,
            vec![
                InputEffect::PlaySound(11),
                InputEffect::SetLocalMouseInterface(true),
                InputEffect::NavigatorChangePoint(20),
                InputEffect::SwapMouseItemWithSlot { slot: 20 },
            ]
        );
        assert!(!s.in_building_mode());
        assert_eq!(s.ui_point_for_building_mode, -1);
    }

    #[test]
    fn exit_building_mode_quiet_on_keyboard_has_no_sound_and_no_mouse_interface() {
        let mut s = with_mode(InputMode::Keyboard);
        s.in_building_mode = true;
        s.ui_point_for_building_mode = 3;
        let mut env = InputEnv::default();
        s.exit_building_mode(true, &mut env);
        assert_eq!(env.effects, vec![InputEffect::NavigatorChangePoint(3)]);
    }

    #[test]
    fn exit_building_mode_no_swap_when_animating_or_slot_full() {
        let mut s = InputState::new();
        s.in_building_mode = true;
        s.ui_point_for_building_mode = 1;
        let mut env = InputEnv { mouse_item: item(4, 1), ..InputEnv::default() };
        env.local_player.item_animation = 3;
        env.local_player.inventory[1] = ItemFacts::default();
        s.exit_building_mode(true, &mut env);
        assert!(!env.effects.iter().any(|e| matches!(e, InputEffect::SwapMouseItemWithSlot { .. })));
    }

    #[test]
    fn verify_building_mode_leaves_when_mouse_empty_or_dead() {
        for (mouse_stack, dead, leaves) in [(1, false, false), (0, false, true), (1, true, true), (0, true, true)] {
            let mut s = InputState::new();
            s.in_building_mode = true;
            s.ui_point_for_building_mode = 0;
            let mut env = InputEnv { mouse_item: item(4, mouse_stack), ..InputEnv::default() };
            env.local_player.dead = dead;
            s.verify_building_mode(&mut env);
            assert_eq!(s.in_building_mode(), !leaves, "mouse {mouse_stack} dead {dead}");
            if leaves {
                assert!(env.effects.contains(&InputEffect::PlaySound(11)), "leaving is not quiet");
            }
        }
        let mut s = InputState::new();
        let mut env = InputEnv::default();
        s.verify_building_mode(&mut env);
        assert!(env.effects.is_empty(), "not in the mode: nothing");
    }

    #[test]
    fn revert_to_mouse_mode_only_when_the_counter_is_not_positive() {
        let mut s = with_mode(InputMode::XBoxGamepad);
        s.settings.set_cursor_mode(CursorMode::Gamepad, false);
        s.settings.frames_since_last_time_in_mouse_mode = 4;
        let mut triggers = TriggersPack::new();
        triggers.initialize();
        triggers.current.used_movement_key = true;
        let mut env = InputEnv::default();
        s.try_reverting_to_mouse_mode(&mut triggers, &mut env);
        assert!(env.effects.is_empty(), "counter 4: no revert");
        assert!(triggers.current.used_movement_key);
        s.settings.frames_since_last_time_in_mouse_mode = 0;
        s.try_reverting_to_mouse_mode(&mut triggers, &mut env);
        assert_eq!(s.settings.current_cursor_mode, CursorMode::Mouse);
        assert_eq!(s.current_input_mode(), InputMode::Mouse);
        assert!(!triggers.current.used_movement_key);
        assert_eq!(env.effects, vec![InputEffect::BindingChange]);
        assert_eq!((s.mouse_x, s.mouse_y), (0, 0), "NavigatorUnCachePosition copies PreUIX/PreUIY (0 by default)");
    }

    #[test]
    fn revert_to_mouse_mode_with_force_gamepad_keeps_the_gamepad_mode() {
        let mut s = with_mode(InputMode::XBoxGamepad);
        let mut triggers = TriggersPack::new();
        triggers.initialize();
        let mut env = InputEnv { force_gamepad: true, ..InputEnv::default() };
        s.try_reverting_to_mouse_mode(&mut triggers, &mut env);
        assert_eq!(s.current_input_mode(), InputMode::XBoxGamepad, "forced: the mode and cursor stay");
        assert_eq!(s.settings.current_cursor_mode, CursorMode::Mouse, "counter 0: the cursor set is ignored too");
        assert!(!env.effects.contains(&InputEffect::BindingChange));
    }

    #[test]
    fn tile_lock_and_gamepad_input_rules() {
        let mut s = InputState::new();
        assert!(!s.should_lock_tile_usage());
        s.lock_gamepad_tile_use_button = true;
        assert!(!s.should_lock_tile_usage(), "keyboard: not locked");
        s.input_mode = InputMode::XBoxGamepad;
        assert!(s.should_lock_tile_usage());
        s.lock_gamepad_tile_use_button = false;
        assert!(!s.should_lock_tile_usage());
        for mode in ALL_MODES {
            assert_eq!(is_input_from_gamepad(mode), expected_gamepad(mode), "{mode:?}");
        }
    }

    #[test]
    fn housing_position_round_trip_and_screen_sizes() {
        let mut s = InputState::new();
        let mut env = InputEnv::default();
        env.local_player.center = (100.0, 50.0);
        s.set_housing_world_position((130.0, 40.0), &env);
        assert_eq!(s.housing_mouse_offset, (30.0, -10.0));
        assert_eq!(s.housing_world_position(&env), (130.0, 40.0));
        s.original_screen_width = 1920;
        s.original_screen_height = 1080;
        env.ui_scale = 1.5;
        assert_eq!(s.ui_screen_width(&env), 1280);
        assert_eq!(s.ui_screen_height(&env), 720);
        assert_eq!(s.original_screen_size(), (1920.0, 1080.0));
        assert_eq!(s.real_screen_width(), 1920);
        assert_eq!(s.real_screen_height(), 1080);
    }

    #[test]
    fn local_player_defaults_match_the_c_defaults_for_talk_and_sign() {
        let p = LocalPlayerFacts::default();
        assert_eq!((p.talk_npc, p.sign), (-1, -1));
        assert_eq!(p.inventory.len(), INVENTORY_LENGTH);
    }
}
