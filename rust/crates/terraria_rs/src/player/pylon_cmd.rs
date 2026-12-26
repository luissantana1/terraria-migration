//! Plan 70 8f v58 (decision 118): the teleport pylon's click on the full map, local command kind 19
//! (`PLAYER_LOCAL_CMD_PYLON_TELEPORT`), entry 913 (`PLAYER_ENTRY_PYLON_TELEPORT`), unit 57 (after the dresser's entry 912).
//!
//! Pristine facts (`Map/TeleportPylonsMapLayer.cs`, `Draw` 30-111; `GameContent/TeleportPylonsSystem.cs`):
//! * A pylon is drawn and clickable only when `IsRevealed` (113-120): `!Main.teamBasedSpawnsSeed`, else `Main.Map.IsRevealed(x, y)`.
//!   The reveal is the client's discovered copy (decision 117): a sender fact.
//! * A click on a pylon (`mouseLeft && mouseLeftRelease`, 84) sets `cancelWormHole` and reads the pylon's `onScreen` flag from the
//!   draw context (72-79). On screen (96-101): `mouseLeftRelease = false`, `mapFullscreen = false`,
//!   `PlayerInput.LockGamepadButtons("MouseLeft")`, `PylonSystem.RequestTeleportation(info, LocalPlayer)`, `SoundEngine.PlaySound(11)`.
//!   Off screen (102-109) the map pans to the pylon instead: a UI-only change, so this command declines it.
//! * `IsPlayerNearAPylon` (39, 209) only colours the draw. The click does not check it: the server checks the range, the NPCs and
//!   the biome (`TeleportPylonsSystem.HandleTeleportRequest`), so the native side does not check them either.
//!
//! Layout (`ints`): `ints[0]` the index into the v58 pylon list (`UiSection::pylons`, 0 up to [`UI_PYLON_MAX`]); `ints[1]` the facts
//! word ([`PylonWord`]: bit 0 `map_open` (`Main.mapFullscreen`), 1 `revealed`, 2 `on_screen`, 3 `click`, 4 `listed`: the index is in the
//! v58 list, a sender fact because the player module does not carry the UI section; bits 5..=7 reserved); `ints[2]` reserved (0).
//!
//! Output: ONE op, CALL 866 op 19 (`SLOT_FX_PYLON_TELEPORT`): i2 the index, i3 0 (reserved). The C# executor re-checks the index
//! against the managed `Main.PylonSystem.Pylons` and runs the click's effects (`PlayerSlotCalls.cs`). Multiplayer
//! (`Main.netMode != 0`) declines, as the other kinds do (the server path is step 13).

/// The facts bits in use (0..=4).
const PYLON_WORD_BITS: i32 = 0x1F;

/// The facts word (see the module comment for the bits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PylonWord {
    /// `Main.mapFullscreen`.
    pub map_open: bool,
    /// `TeleportPylonsMapLayer.IsRevealed` for this pylon.
    pub revealed: bool,
    /// The pylon's `onScreen` flag from the draw context (the teleport branch; off screen pans instead).
    pub on_screen: bool,
    /// The click: `mouseLeft && mouseLeftRelease` over this pylon.
    pub click: bool,
    /// The index is in the v58 pylon list (the managed side's check).
    pub listed: bool,
}

impl PylonWord {
    /// The word, or `None` for a negative word or a reserved bit.
    pub fn decode(word: i32) -> Option<Self> {
        if !(0..=PYLON_WORD_BITS).contains(&word) {
            return None;
        }
        Some(Self {
            map_open: word & 1 != 0,
            revealed: word & 2 != 0,
            on_screen: word & 4 != 0,
            click: word & 8 != 0,
            listed: word & 16 != 0,
        })
    }

}
