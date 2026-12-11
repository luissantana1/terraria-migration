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

/// Requests that vanilla runs as a method call while reading input (`TriggersSet.CopyInto`): `QuickBuff`,
/// `TrySwitchingLoadout(n)`, next / previous loadout.
pub const REQ_QUICK_BUFF: u32 = 1 << 0;
pub const REQ_LOADOUT_1: u32 = 1 << 1;
pub const REQ_LOADOUT_2: u32 = 1 << 2;
pub const REQ_LOADOUT_3: u32 = 1 << 3;
pub const REQ_NEXT_LOADOUT: u32 = 1 << 4;
pub const REQ_PREVIOUS_LOADOUT: u32 = 1 << 5;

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
}

impl PlayerInput {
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
