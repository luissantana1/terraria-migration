//! Input commands (step 1b): what a player asks the simulation for in one tick.
//!
//! The fields are what vanilla writes into `Player` from its three input sources: `TriggersSet.CopyInto` (the local
//! player, through `Player.Update_ReadInput`), `MessageBuffer` case 13 (a remote player's controls) and the oracle's
//! synthetic player. Case 13 also carries position, velocity and the mount; those are state sync, not input, and come
//! as [`PlayerSync`].

/// `controlUp`.
pub const IN_UP: u32 = 1 << 0;
pub const IN_DOWN: u32 = 1 << 1;
pub const IN_LEFT: u32 = 1 << 2;
pub const IN_RIGHT: u32 = 1 << 3;
pub const IN_JUMP: u32 = 1 << 4;
pub const IN_USE_ITEM: u32 = 1 << 5;
pub const IN_USE_TILE: u32 = 1 << 6;
pub const IN_THROW: u32 = 1 << 7;
pub const IN_HOOK: u32 = 1 << 8;
pub const IN_TORCH: u32 = 1 << 9;
pub const IN_SMART: u32 = 1 << 10;
pub const IN_MOUNT: u32 = 1 << 11;
pub const IN_QUICK_HEAL: u32 = 1 << 12;
pub const IN_QUICK_MANA: u32 = 1 << 13;
pub const IN_DASH: u32 = 1 << 14;
pub const IN_ARMOR_SET_ABILITY: u32 = 1 << 15;
pub const IN_INV: u32 = 1 << 16;
pub const IN_CREATIVE_MENU: u32 = 1 << 17;
pub const IN_MAP_ZOOM_IN: u32 = 1 << 18;
pub const IN_MAP_ZOOM_OUT: u32 = 1 << 19;
pub const IN_MAP_ALPHA_UP: u32 = 1 << 20;
pub const IN_MAP_ALPHA_DOWN: u32 = 1 << 21;
pub const IN_MAP_FULL_SCREEN: u32 = 1 << 22;
pub const IN_MAP_STYLE: u32 = 1 << 23;
/// `pulley` (case 13 bit 0 of the second byte); the direction is [`PlayerInput::pulley_dir`].
pub const IN_PULLEY: u32 = 1 << 24;
/// `TryTogglingShield(true)` (case 13).
pub const IN_SHIELD: u32 = 1 << 25;
/// `controlDownHold` (case 13).
pub const IN_DOWN_HOLD: u32 = 1 << 26;
/// `tryKeepingHoveringUp` / `tryKeepingHoveringDown` (case 13).
pub const IN_HOVER_UP: u32 = 1 << 27;
pub const IN_HOVER_DOWN: u32 = 1 << 28;
/// The client's reading of `DontStarveDarknessDamageDealer.IsPlayerSafe` is present (plan 69, 7g6 s6; user decision
/// 2026-12-11: the darkness is read on the client, as vanilla's multiplayer does, and reaches the sim as input).
pub const IN_DARK_KNOWN: u32 = 1 << 29;
/// With [`IN_DARK_KNOWN`]: the light at the player's centre is at least 0.1 (the player is safe from the darkness).
pub const IN_DARK_SAFE: u32 = 1 << 30;
/// The client's gamepad idle reading for the smart cursor (plan 70, 8c1 part 9, decision 2026-12-12): `Main.UsingGamepad`,
/// `navigatorDirections` zero and both thumbsticks under 0.05 (`Step_Pickaxe_MineSolids`). The local player only.
pub const IN_GAMEPAD_IDLE: u32 = 1 << 31;

/// Requests that vanilla runs as a method call while reading input (`TriggersSet.CopyInto`): `QuickBuff`,
/// `TrySwitchingLoadout(n)`, next / previous loadout.
pub const REQ_QUICK_BUFF: u32 = 1 << 0;
pub const REQ_LOADOUT_1: u32 = 1 << 1;
pub const REQ_LOADOUT_2: u32 = 1 << 2;
pub const REQ_LOADOUT_3: u32 = 1 << 3;
pub const REQ_NEXT_LOADOUT: u32 = 1 << 4;
pub const REQ_PREVIOUS_LOADOUT: u32 = 1 << 5;
/// `PlayerInput.UsingGamepad` of the owning client (plan 70, 8c1 part 10, decision 2026-12-12). A reading, not a request:
/// read with [`PlayerInput::using_gamepad`]. Bit 6 was free (bits 0-5 are the requests above, 8-12 the tool mode).
pub const REQ_USING_GAMEPAD: u32 = 1 << 6;
/// `Main.SmartCursorIsUsed` of the owning client (plan 70, 8c1 part 11, decision A 2026-12-12): the persistent smart cursor
/// toggle, per tick. A reading, not a request: read with [`PlayerInput::smart_cursor_is_used`]. Bit 7 was free.
pub const REQ_SMART_CURSOR_IS_USED: u32 = 1 << 7;
/// `WiresUI.Settings.ToolMode` (`MultiToolMode` flags: Red 1, Green 2, Blue 4, Yellow 8, Actuator 16, Cutter 32; 6 bits) as a
/// value in `requests` bits 8 to 13 (plan 70, 8c1 part 9, decision 2026-12-12; widened to 6 bits in 8c1 part 12, because
/// Cutter = 32 does not fit the 5 bits of part 9). Not a request: the bits are a value field, read with [`PlayerInput::tool_mode`].
pub const REQ_TOOL_MODE_SHIFT: u32 = 8;
pub const REQ_TOOL_MODE_MASK: u32 = 0b11_1111 << REQ_TOOL_MODE_SHIFT;
/// The hotbar lock click (plan 70, 8d1a3, decision 29): the native client sets it for the tick of a click on the lock icon
/// (`DrawHotbarLockIcon`, Main.cs 43408-43409); the player module flips `hbLocked` once and plays sound 22. Bit 14 was free.
pub const REQ_HOTBAR_LOCK_TOGGLE: u32 = 1 << 14;
/// The shift key held by the owning client (plan 70, 8d2a, decision 36): `Main.keyState.PressingShift()`, per tick, local
/// player only. A reading, not a request: read with [`PlayerInput::shift_held`]. Bit 15 was free. It is the key state only;
/// vanilla's `ItemSlot.ShiftInUse` also reads `ItemSlot.ShiftForcedOn` (a client static, named gap of 8d2a).
pub const REQ_SHIFT_HELD: u32 = 1 << 15;
/// The control key held by the owning client (plan 70, 8d2a, decision 36): `Main.keyState.PressingControl()`, per tick, local
/// player only (vanilla's `ItemSlot.ControlInUse`). A reading, not a request: read with [`PlayerInput::control_held`]. Bit 16.
pub const REQ_CONTROL_HELD: u32 = 1 << 16;
/// `PlayerInput`'s `mouseInterface` of the owning client's player (plan 71, 9f1, decision D10 approved 2026-12-17): the UI says
/// the mouse is over an interface. The sim's three `mouse_interface` gates read it (`Player.cs`: the use-item and use-tile
/// gates of `TriggersSet.CopyInto`, and the delay of `delayUseItem`). A reading: read with [`PlayerInput::mouse_interface`].
/// Bit 17 was free.
pub const REQ_MOUSE_INTERFACE: u32 = 1 << 17;
/// `Main.blockMouse` of the owning client, after `TriggersSet.CopyInto` (plan 71, 9f1, decision D10 approved 2026-12-17). The
/// stress ball's use-item branch reads it (`TriggersSet.cs` 848-852). A reading: read with [`PlayerInput::block_mouse`]. Bit 18
/// was free.
pub const REQ_BLOCK_MOUSE: u32 = 1 << 18;

/// Where the input came from (the host's three sources).
pub const SOURCE_LOCAL: u8 = 0;
pub const SOURCE_NETWORK: u8 = 1;
pub const SOURCE_SCRIPT: u8 = 2;

/// One player's input for one tick.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerInput {
    pub tick: u32,
    pub player: i32,
    /// `SOURCE_*`.
    pub source: u8,
    /// `IN_*` bits.
    pub controls: u32,
    /// `REQ_*` bits.
    pub requests: u32,
    /// 1 or -1.
    pub direction: i8,
    /// `pulleyDir` (1 or 2) when [`IN_PULLEY`].
    pub pulley_dir: u8,
    /// 1.0 or -1.0.
    pub grav_dir: f32,
    /// `selectedItem`.
    pub selected_item: i32,
    /// The mouse in world coordinates (`Main.MouseWorld`), the local player only.
    pub mouse_world_x: f32,
    pub mouse_world_y: f32,
    /// `LB_*` bits: the owning client's other light readings (plan 69, 7g6, user decision 2026-12-11).
    pub light_bits: u8,
    /// With [`LB_CUBE_KNOWN`]: `whoAmI` of the Companion Cube (type 653) whose light was read, else -1.
    pub cube_proj: i16,
    /// With [`LB_WING_KNOWN`]: `Utils.Remap(lightness, 0.2, 0.4, 0, 1)` of the light at the mounted centre.
    pub wing_light: f32,
}

/// The light at the player's centre is under 0.15 (a reading is present): `AI_067` Companion Cube, the owner's side.
pub const LB_PLAYER_KNOWN: u8 = 1 << 0;
pub const LB_PLAYER_DARK: u8 = 1 << 1;
/// The light at the cube `cube_proj` is under 0.15 (a reading is present).
pub const LB_CUBE_KNOWN: u8 = 1 << 2;
pub const LB_CUBE_DARK: u8 = 1 << 3;
/// `wing_light` is present (`Player.HeroicisWingDust`).
pub const LB_WING_KNOWN: u8 = 1 << 4;
/// `Player.SmartCursorSettings.SmartAxeAfterPickaxe` (the client's option; plan 70, 8c1 part 6, decision 2026-12-12).
pub const LB_SMART_AXE_AFTER_PICKAXE: u8 = 1 << 5;
/// `Main.IsCameraTrackingObject` (the client's camera; plan 70, 8c1 part 6, decision 2026-12-12).
pub const LB_CAMERA_TRACKING_OBJECT: u8 = 1 << 6;
/// `SmartCursorSettings.SmartBlocksEnabled` (the client's option; plan 70, 8c1 part 9, decision 2026-12-12).
pub const LB_SMART_BLOCKS: u8 = 1 << 7;

impl PlayerInput {
    /// The Companion Cube's darkness reading: `Some((cube_dark, player_dark))` for the cube `proj` when the input carries one.
    pub fn cube_dark(&self, proj: i32) -> Option<(bool, bool)> {
        let (b, c) = (self.light_bits, self.cube_proj);
        let ok = b & (LB_PLAYER_KNOWN | LB_CUBE_KNOWN) == (LB_PLAYER_KNOWN | LB_CUBE_KNOWN) && i32::from(c) == proj;
        ok.then(|| (b & LB_CUBE_DARK != 0, b & LB_PLAYER_DARK != 0))
    }

    /// The wing dust's remapped lightness when the input carries one.
    pub fn wing_light(&self) -> Option<f32> {
        let (b, w) = (self.light_bits, self.wing_light);
        (b & LB_WING_KNOWN != 0).then_some(w)
    }

    /// `SmartCursorSettings.SmartAxeAfterPickaxe` of the owning client (the smart cursor lookup's order of the axe step).
    pub fn smart_axe_after_pickaxe(&self) -> bool {
        self.light_bits & LB_SMART_AXE_AFTER_PICKAXE != 0
    }

    /// `Main.IsCameraTrackingObject` of the owning client (the smart cursor lookup does not run while the camera follows an object).
    pub fn camera_tracking_object(&self) -> bool {
        self.light_bits & LB_CAMERA_TRACKING_OBJECT != 0
    }

    /// `SmartCursorSettings.SmartBlocksEnabled` of the owning client (`Step_BlocksLines`).
    pub fn smart_blocks_enabled(&self) -> bool {
        self.light_bits & LB_SMART_BLOCKS != 0
    }

    /// The gamepad idle reading (with `Main.UsingGamepad`): `Step_Pickaxe_MineSolids`'s mouse override.
    pub fn gamepad_idle(&self) -> bool {
        self.has(IN_GAMEPAD_IDLE)
    }

    /// `PlayerInput.UsingGamepad` of the owning client (the smart cursor's gamepad branches, `Step_Pickaxe_MineSolids`).
    pub fn using_gamepad(&self) -> bool {
        self.requests & REQ_USING_GAMEPAD != 0
    }

    /// `Main.SmartCursorIsUsed` of the owning client (the smart cursor toggle), from [`REQ_SMART_CURSOR_IS_USED`].
    pub fn smart_cursor_is_used(&self) -> bool {
        self.requests & REQ_SMART_CURSOR_IS_USED != 0
    }

    /// The shift key held by the owning client, from [`REQ_SHIFT_HELD`] (decision 36).
    pub fn shift_held(&self) -> bool {
        self.requests & REQ_SHIFT_HELD != 0
    }

    /// The control key held by the owning client, from [`REQ_CONTROL_HELD`] (decision 36).
    pub fn control_held(&self) -> bool {
        self.requests & REQ_CONTROL_HELD != 0
    }

    /// `Player.mouseInterface` of the owning client, from [`REQ_MOUSE_INTERFACE`] (decision D10).
    pub fn mouse_interface(&self) -> bool {
        self.requests & REQ_MOUSE_INTERFACE != 0
    }

    /// `Main.blockMouse` of the owning client after `CopyInto`, from [`REQ_BLOCK_MOUSE`] (decision D10).
    pub fn block_mouse(&self) -> bool {
        self.requests & REQ_BLOCK_MOUSE != 0
    }

    /// `WiresUI.Settings.ToolMode` (the `MultiToolMode` flags) of the owning client, from [`REQ_TOOL_MODE_MASK`].
    pub fn tool_mode(&self) -> i32 {
        ((self.requests & REQ_TOOL_MODE_MASK) >> REQ_TOOL_MODE_SHIFT) as i32
    }

    pub fn has(&self, bit: u32) -> bool {
        let c = self.controls;
        c & bit != 0
    }

    /// The client's darkness reading: `Some(safe)` when the input carries one.
    pub fn dark_safe(&self) -> Option<bool> {
        self.has(IN_DARK_KNOWN).then(|| self.has(IN_DARK_SAFE))
    }
}

/// The state-sync part of `MessageBuffer` case 13 (a remote player's authoritative state, not input). The netcode
/// rewrite (step 13) replaces it.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerSync {
    pub tick: u32,
    pub player: i32,
    pub position_x: f32,
    pub position_y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    /// The mount type, -1 for none.
    pub mount: i32,
    pub ghost: u8,
    pub vortex_stealth_active: u8,
}

/// The inputs of one tick, in the order the host applied them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickInput {
    pub tick: u32,
    pub players: Vec<PlayerInput>,
    pub syncs: Vec<PlayerSync>,
}

impl TickInput {
    /// The last input of `player` this tick, if any.
    pub fn of(&self, player: i32) -> Option<&PlayerInput> {
        self.players.iter().rev().find(|i| { i.player } == player)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_darkness_reading_is_carried_in_two_control_bits() {
        let none = PlayerInput { controls: IN_LEFT, ..PlayerInput::default() };
        assert_eq!(none.dark_safe(), None);
        assert_eq!(PlayerInput { controls: IN_DARK_KNOWN, ..PlayerInput::default() }.dark_safe(), Some(false));
        assert_eq!(PlayerInput { controls: IN_DARK_KNOWN | IN_DARK_SAFE | IN_UP, ..PlayerInput::default() }.dark_safe(), Some(true));
        // A safe bit without the known bit is not a reading.
        assert_eq!(PlayerInput { controls: IN_DARK_SAFE, ..PlayerInput::default() }.dark_safe(), None);
    }

    #[test]
    fn the_cube_and_wing_readings_are_carried_in_the_light_fields() {
        let i = PlayerInput { light_bits: LB_PLAYER_KNOWN | LB_CUBE_KNOWN | LB_CUBE_DARK, cube_proj: 7, ..PlayerInput::default() };
        assert_eq!(i.cube_dark(7), Some((true, false)));
        assert_eq!(i.cube_dark(8), None);
        assert_eq!(PlayerInput { light_bits: LB_CUBE_KNOWN, cube_proj: 7, ..PlayerInput::default() }.cube_dark(7), None);
        assert_eq!(PlayerInput::default().wing_light(), None);
        assert_eq!(PlayerInput { light_bits: LB_WING_KNOWN, wing_light: 0.25, ..PlayerInput::default() }.wing_light(), Some(0.25));
        assert_eq!(std::mem::size_of::<PlayerInput>(), 42);
    }

    #[test]
    fn the_smart_cursor_booleans_are_two_free_light_bits() {
        let none = PlayerInput::default();
        assert!(!none.smart_axe_after_pickaxe());
        assert!(!none.camera_tracking_object());
        let axe = PlayerInput { light_bits: LB_SMART_AXE_AFTER_PICKAXE, ..PlayerInput::default() };
        assert!(axe.smart_axe_after_pickaxe());
        assert!(!axe.camera_tracking_object());
        let cam = PlayerInput { light_bits: LB_CAMERA_TRACKING_OBJECT, ..PlayerInput::default() };
        assert!(!cam.smart_axe_after_pickaxe());
        assert!(cam.camera_tracking_object());
        // The two bits do not read as darkness or cube or wing readings.
        assert_eq!(axe.dark_safe(), None);
        assert_eq!(cam.cube_dark(0), None);
        assert_eq!(cam.wing_light(), None);
        // The bits are distinct from the five reading bits (0-4).
        assert_eq!(LB_SMART_AXE_AFTER_PICKAXE & 0b1_1111, 0);
        assert_eq!(LB_CAMERA_TRACKING_OBJECT & 0b1_1111, 0);
        assert_ne!(LB_SMART_AXE_AFTER_PICKAXE, LB_CAMERA_TRACKING_OBJECT);
    }

    #[test]
    fn the_smart_blocks_gamepad_and_tool_mode_values_fit_the_input_without_growing_it() {
        assert!(!PlayerInput::default().smart_blocks_enabled());
        assert!(PlayerInput { light_bits: LB_SMART_BLOCKS, ..PlayerInput::default() }.smart_blocks_enabled());
        // The smart blocks bit is free of the five reading bits and the two booleans.
        assert_eq!(LB_SMART_BLOCKS & 0b111_1111, 0);
        assert!(!PlayerInput { light_bits: LB_SMART_BLOCKS, ..PlayerInput::default() }.camera_tracking_object());
        // Gamepad idle is controls bit 31; it does not read as any other flag.
        assert!(!PlayerInput { controls: IN_DARK_SAFE, ..PlayerInput::default() }.gamepad_idle());
        assert!(PlayerInput { controls: IN_GAMEPAD_IDLE, ..PlayerInput::default() }.gamepad_idle());
        assert_eq!(PlayerInput { controls: IN_GAMEPAD_IDLE, ..PlayerInput::default() }.dark_safe(), None);
        // ToolMode: every MultiToolMode value (0..=63, Cutter = 32 included) round-trips and the REQ bits stay separate.
        for mode in 0..64u32 {
            let i = PlayerInput { requests: mode << REQ_TOOL_MODE_SHIFT | REQ_LOADOUT_2, ..PlayerInput::default() };
            assert_eq!(i.tool_mode(), mode as i32);
        }
        assert_eq!(PlayerInput::default().tool_mode(), 0);
        assert_eq!(REQ_TOOL_MODE_MASK & (REQ_QUICK_BUFF | REQ_PREVIOUS_LOADOUT | REQ_LOADOUT_2), 0);
        // UsingGamepad: requests bit 6, free of the loadout and quick-buff requests and of the tool mode field.
        assert!(!PlayerInput::default().using_gamepad());
        assert!(PlayerInput { requests: REQ_USING_GAMEPAD, ..PlayerInput::default() }.using_gamepad());
        assert_eq!(REQ_USING_GAMEPAD & (REQ_TOOL_MODE_MASK | REQ_QUICK_BUFF | REQ_PREVIOUS_LOADOUT | REQ_LOADOUT_1 | REQ_LOADOUT_2 | REQ_LOADOUT_3 | REQ_NEXT_LOADOUT), 0);
        for mode in 0..32u32 {
            let i = PlayerInput { requests: mode << REQ_TOOL_MODE_SHIFT | REQ_USING_GAMEPAD, ..PlayerInput::default() };
            assert!(i.using_gamepad());
            assert_eq!(i.tool_mode(), mode as i32, "the gamepad bit does not disturb the tool mode");
        }
        // SmartCursorIsUsed: requests bit 7, free of everything above (decision A, 2026-12-12).
        assert!(!PlayerInput::default().smart_cursor_is_used());
        assert!(PlayerInput { requests: REQ_SMART_CURSOR_IS_USED, ..PlayerInput::default() }.smart_cursor_is_used());
        assert_eq!(REQ_SMART_CURSOR_IS_USED & (REQ_USING_GAMEPAD | REQ_TOOL_MODE_MASK | REQ_QUICK_BUFF | REQ_LOADOUT_1 | REQ_LOADOUT_2 | REQ_LOADOUT_3 | REQ_NEXT_LOADOUT | REQ_PREVIOUS_LOADOUT), 0);
        for mode in 0..32u32 {
            let i = PlayerInput { requests: mode << REQ_TOOL_MODE_SHIFT | REQ_SMART_CURSOR_IS_USED | REQ_USING_GAMEPAD, ..PlayerInput::default() };
            assert!(i.smart_cursor_is_used() && i.using_gamepad());
            assert_eq!(i.tool_mode(), mode as i32, "the smart cursor bit does not disturb the tool mode");
        }
        // Shift and control held (plan 70, 8d2a, decision 36): requests bits 15 and 16, free of everything above.
        assert_eq!((REQ_SHIFT_HELD, REQ_CONTROL_HELD), (1 << 15, 1 << 16));
        assert_eq!((REQ_SHIFT_HELD | REQ_CONTROL_HELD) & (REQ_HOTBAR_LOCK_TOGGLE | REQ_SMART_CURSOR_IS_USED | REQ_USING_GAMEPAD | REQ_TOOL_MODE_MASK | REQ_QUICK_BUFF | REQ_LOADOUT_1 | REQ_LOADOUT_2 | REQ_LOADOUT_3 | REQ_NEXT_LOADOUT | REQ_PREVIOUS_LOADOUT), 0);
        assert!(!PlayerInput::default().shift_held() && !PlayerInput::default().control_held());
        let both = PlayerInput { requests: REQ_SHIFT_HELD | REQ_CONTROL_HELD | REQ_HOTBAR_LOCK_TOGGLE | (31 << REQ_TOOL_MODE_SHIFT), ..PlayerInput::default() };
        assert!(both.shift_held() && both.control_held() && both.requests & REQ_HOTBAR_LOCK_TOGGLE != 0);
        assert_eq!(both.tool_mode(), 31, "the modifier bits do not disturb the tool mode");
        assert!(PlayerInput { requests: REQ_SHIFT_HELD, ..PlayerInput::default() }.shift_held() && !PlayerInput { requests: REQ_SHIFT_HELD, ..PlayerInput::default() }.control_held());
    }

    #[test]
    fn the_two_mouse_bits_are_17_and_18_and_free_of_everything_else() {
        assert_eq!((REQ_MOUSE_INTERFACE, REQ_BLOCK_MOUSE), (1 << 17, 1 << 18));
        let others = REQ_QUICK_BUFF | REQ_LOADOUT_1 | REQ_LOADOUT_2 | REQ_LOADOUT_3 | REQ_NEXT_LOADOUT | REQ_PREVIOUS_LOADOUT
            | REQ_USING_GAMEPAD | REQ_SMART_CURSOR_IS_USED | REQ_TOOL_MODE_MASK | REQ_HOTBAR_LOCK_TOGGLE | REQ_SHIFT_HELD
            | REQ_CONTROL_HELD;
        assert_eq!((REQ_MOUSE_INTERFACE | REQ_BLOCK_MOUSE) & others, 0);
        assert!(!PlayerInput::default().mouse_interface() && !PlayerInput::default().block_mouse());
        assert!(PlayerInput { requests: REQ_MOUSE_INTERFACE, ..PlayerInput::default() }.mouse_interface());
        assert!(!PlayerInput { requests: REQ_MOUSE_INTERFACE, ..PlayerInput::default() }.block_mouse());
        assert!(PlayerInput { requests: REQ_BLOCK_MOUSE, ..PlayerInput::default() }.block_mouse());
        // The tool mode field (bits 8 to 13) is not disturbed by either bit.
        let i = PlayerInput { requests: (63 << REQ_TOOL_MODE_SHIFT) | REQ_MOUSE_INTERFACE | REQ_BLOCK_MOUSE, ..PlayerInput::default() };
        assert_eq!(i.tool_mode(), 63);
    }

    #[test]
    fn last_input_of_a_player_wins() {
        let mut t = TickInput::default();
        t.players.push(PlayerInput { player: 1, controls: IN_LEFT, ..PlayerInput::default() });
        t.players.push(PlayerInput { player: 2, controls: IN_JUMP, ..PlayerInput::default() });
        t.players.push(PlayerInput { player: 1, controls: IN_RIGHT, ..PlayerInput::default() });
        assert!(t.of(1).unwrap().has(IN_RIGHT));
        assert!(!t.of(1).unwrap().has(IN_LEFT));
        assert!(t.of(3).is_none());
    }
}
