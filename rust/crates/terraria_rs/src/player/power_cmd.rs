//! Plan 70 8g (decision 129): a Journey power's set, local command kind 21 (`PLAYER_LOCAL_CMD_SET_POWER`), entry 915
//! (`PLAYER_ENTRY_SET_POWER`), unit 57 (after the emote's 914; inside the unit's 16 slots, so `PLAYER_ENTRY_SLOTS` stays 928).
//!
//! Pristine facts (`GameContent/Creative/CreativePowers.cs`, `CreativePowerManager.cs`, `CreativePowersHelper.cs`):
//! * The ids are the registration order of `CreativePowerManager.Initialize` (15 powers, see [`POWER_COUNT`] and the `POWER_*` table).
//! * Every UI action sends a packet with `SendToServerOrLoopback`; in `netMode == 0` the loopback runs the power's
//!   `DeserializeNetMessage` at once. Toggle: the TARGET state (`!Enabled`, the caller computes it). Shared toggle: `SetPowerInfo(bool)`.
//!   Per-player toggle: `SetEnabledState(myPlayer, bool)`. Shared button: `UsePower()`. Shared slider: the cache is set and
//!   `UpdateInfoFromSliderValueCache()` runs. Per-player slider: `PushChangeAndSetSlider(value)` (clamps to 0..1).
//! * Every click is gated by `CreativePowersHelper.IsAvailableForPlayer(power, myPlayer)` (the permission level; in `netMode == 0`
//!   only `LockedForEveryone` fails). `GetIsUnlocked()` is `true` for all 15 powers, so there is no unlock bit.
//!
//! Layout (`ints`): `ints[0]` the power id (0..[`POWER_COUNT`]); `ints[1]` the value (encoding below); `ints[2]` the facts word
//! ([`PowerWord`]: bit 0 `window_open` (`Main.CreativeMenu.Enabled`, not blocked), bit 1 `click` (the button click, or the slider
//! commit), bit 2 `permitted` (`IsAvailableForPlayer`), bit 3 `journey` (`Main.IsJourneyMode`); bits 4..=30 reserved, a negative word
//! is malformed).
//!
//! Value encoding by [`PowerKind`]: `Toggle` 0 or 1 (the target state); `Button` exactly 1 ("use"); `Slider` the `f32` bits of the
//! slider fraction, which must be in `0.0..=1.0` (so `0..=0x3F80_0000`; NaN, infinity, negatives and -0.0 are malformed). There is no
//! sub-option power: the menu's option buttons are tree state, not powers, so `PowerValue::Int` has no producer and is malformed
//! for every id.
//!
//! Output: ONE op, CALL 866 op 21 (`SLOT_FX_SET_POWER`): i2 the power id, i3 the value. The C# executor looks the power up in
//! `CreativePowerManager.Instance` and calls the setter of its kind (`PlayerSlotCalls.cs`). Multiplayer (`netMode != 0`) declines, as
//! the other kinds do (decision 113): the powers' own network sync stays managed.

use super::*;

/// The entry is wired (unit 57 admits entry 915).
pub const ADMITTED: bool = true;

/// The phase after the op 21 yield: DONE.
pub const P_POWER_AFTER: u16 = 1;

/// The number of powers (`CreativePowerManager.Initialize` registers ids 0..=14).
pub const POWER_COUNT: i32 = 15;
/// `FreezeTime` (shared toggle, `time_setfrozen`).
pub const POWER_FREEZE_TIME: i32 = 0;
/// `StartDayImmediately` (shared button, `time_setdawn`).
pub const POWER_START_DAY: i32 = 1;
/// `StartNoonImmediately` (shared button, `time_setnoon`).
pub const POWER_START_NOON: i32 = 2;
/// `StartNightImmediately` (shared button, `time_setdusk`).
pub const POWER_START_NIGHT: i32 = 3;
/// `StartMidnightImmediately` (shared button, `time_setmidnight`).
pub const POWER_START_MIDNIGHT: i32 = 4;
/// `GodmodePower` (per-player toggle, `godmode`).
pub const POWER_GODMODE: i32 = 5;
/// `ModifyWindDirectionAndStrength` (shared slider, `wind_setstrength`).
pub const POWER_WIND_STRENGTH: i32 = 6;
/// `ModifyRainPower` (shared slider, `rain_setstrength`).
pub const POWER_RAIN_STRENGTH: i32 = 7;
/// `ModifyTimeRate` (shared slider, `time_setspeed`).
pub const POWER_TIME_RATE: i32 = 8;
/// `FreezeRainPower` (shared toggle, `rain_setfrozen`).
pub const POWER_FREEZE_RAIN: i32 = 9;
/// `FreezeWindDirectionAndStrength` (shared toggle, `wind_setfrozen`).
pub const POWER_FREEZE_WIND: i32 = 10;
/// `FarPlacementRangePower` (per-player toggle, `increaseplacementrange`).
pub const POWER_FAR_PLACEMENT: i32 = 11;
/// `DifficultySliderPower` (shared slider, `setdifficulty`).
pub const POWER_DIFFICULTY: i32 = 12;
/// `StopBiomeSpreadPower` (shared toggle, `biomespread_setfrozen`).
pub const POWER_STOP_BIOME_SPREAD: i32 = 13;
/// `SpawnRateSliderPerPlayerPower` (per-player slider, `setspawnrate`).
pub const POWER_SPAWN_RATE: i32 = 14;

/// The value shape of a power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerKind {
    /// 0 or 1: the target state (shared and per-player toggles).
    Toggle,
    /// 1: use (`ASharedButtonPower`).
    Button,
    /// The `f32` bits of 0.0..=1.0 (shared and per-player sliders).
    Slider,
}

/// The kind of a power id, `None` outside 0..[`POWER_COUNT`].
pub fn power_kind(id: i32) -> Option<PowerKind> {
    match id {
        POWER_FREEZE_TIME | POWER_GODMODE | POWER_FREEZE_RAIN | POWER_FREEZE_WIND | POWER_FAR_PLACEMENT | POWER_STOP_BIOME_SPREAD => Some(PowerKind::Toggle),
        POWER_START_DAY | POWER_START_NOON | POWER_START_NIGHT | POWER_START_MIDNIGHT => Some(PowerKind::Button),
        POWER_WIND_STRENGTH | POWER_RAIN_STRENGTH | POWER_TIME_RATE | POWER_DIFFICULTY | POWER_SPAWN_RATE => Some(PowerKind::Slider),
        _ => None,
    }
}

/// The largest slider value: the bits of 1.0f32.
pub const SLIDER_ONE_BITS: i32 = 0x3F80_0000;
const POWER_WORD_BITS: i32 = 0xF;

/// Whether `value` is valid for `kind` (see the module comment).
pub fn value_ok(kind: PowerKind, value: i32) -> bool {
    match kind {
        PowerKind::Toggle => value == 0 || value == 1,
        PowerKind::Button => value == 1,
        PowerKind::Slider => (0..=SLIDER_ONE_BITS).contains(&value),
    }
}

/// The facts word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerWord {
    /// The powers menu is open.
    pub window_open: bool,
    /// The button click or the slider commit.
    pub click: bool,
    /// `CreativePowersHelper.IsAvailableForPlayer(power, myPlayer)`.
    pub permitted: bool,
    /// `Main.IsJourneyMode`.
    pub journey: bool,
}

impl PowerWord {
    /// The word, or `None` for a negative word or a reserved bit.
    pub fn decode(word: i32) -> Option<Self> {
        if !(0..=POWER_WORD_BITS).contains(&word) {
            return None;
        }
        Some(Self { window_open: word & 1 != 0, click: word & 2 != 0, permitted: word & 4 != 0, journey: word & 8 != 0 })
    }

    /// The word's bits.
    pub fn encode(self) -> i32 {
        (self.window_open as i32) | ((self.click as i32) << 1) | ((self.permitted as i32) << 2) | ((self.journey as i32) << 3)
    }
}

/// The facts of one set-power record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerFacts {
    /// `ints[0]`.
    pub id: i32,
    /// `ints[1]`.
    pub value: i32,
    /// `ints[2]` decoded.
    pub word: Option<PowerWord>,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// This entry's player is the local player.
    pub local: bool,
    /// The linked host's local scope (`PLAYER_WORLD_LINKED_LOCAL`, plan 72 10b): the netMode 2 host acts as the local player.
    pub linked_local: bool,
}

/// The verdict, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerVerdict {
    /// An id outside 0..15, a value invalid for the kind, or a missing or reserved-bit word.
    Malformed,
    /// `Main.netMode != 0`.
    Multiplayer,
    /// The entry's player is not the local player.
    NotLocal,
    /// No click.
    NoClick,
    /// The powers menu is not open.
    MenuClosed,
    /// Not Journey mode.
    NotJourney,
    /// `IsAvailableForPlayer` is false.
    NoPermission,
    /// Yields op 21.
    Set,
}

/// The set-power verdict (see the enum for the order).
pub fn power_verdict(f: &PowerFacts) -> PowerVerdict {
    let (Some(word), Some(kind)) = (f.word, power_kind(f.id)) else {
        return PowerVerdict::Malformed;
    };
    if !value_ok(kind, f.value) {
        return PowerVerdict::Malformed;
    }
    if f.net_mode != 0 && !f.linked_local {
        return PowerVerdict::Multiplayer;
    }
    if !f.local {
        return PowerVerdict::NotLocal;
    }
    if !word.click {
        return PowerVerdict::NoClick;
    }
    if !word.window_open {
        return PowerVerdict::MenuClosed;
    }
    if !word.journey {
        return PowerVerdict::NotJourney;
    }
    if !word.permitted {
        return PowerVerdict::NoPermission;
    }
    PowerVerdict::Set
}

/// CALL 866 op 21 (`SLOT_FX_SET_POWER`): i2 the power id, i3 the value.
pub fn power_call(id: i32, value: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SLOT_FX).int(SLOT_FX_SET_POWER).int(id).int(value).build()
}

/// The entry (`PLAYER_ENTRY_SET_POWER`). Only `Set` yields (op 21); every other verdict declines.
pub fn start(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let id = a.int()?;
    let value = a.int()?;
    let word_raw = a.int()?;
    let facts = PowerFacts { id, value, word: PowerWord::decode(word_raw), net_mode: state.input.net_mode, local: state.record.who_am_i == state.input.my_player, linked_local: state.input.has(PLAYER_WORLD_LINKED_LOCAL) };
    match power_verdict(&facts) {
        PowerVerdict::Set => {
            let c = power_call(id, value)?;
            yield_at(state, P_POWER_AFTER, c)
        }
        _ => Err(PLAYER_ERR_DECLINED),
    }
}

/// The resume after op 21: DONE.
pub fn drive(state: &mut PlayerState, _ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    finish(state, done())
}

/// The unit 57 dispatch for entry 915.
pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => start(state, ctx),
        (p, _) if p == P_POWER_AFTER => drive(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Whether the entry is wired.
pub fn admits(entry: i32) -> bool {
    ADMITTED && entry == PLAYER_ENTRY_SET_POWER
}

#[cfg(test)]
mod power_tests {
    use super::*;

    fn ok() -> PowerFacts {
        PowerFacts { id: POWER_GODMODE, value: 1, word: Some(PowerWord { window_open: true, click: true, permitted: true, journey: true }), net_mode: 0, local: true, linked_local: false }
    }

    #[test]
    fn the_linked_local_scope_admits_netmode_2_and_real_multiplayer_still_declines() {
        // Plan 72 10b: the linked host (netMode 2 with the local scope bit) sets powers as the local player.
        assert_eq!(power_verdict(&PowerFacts { net_mode: 2, linked_local: true, ..ok() }), PowerVerdict::Set);
        assert_eq!(power_verdict(&PowerFacts { net_mode: 2, linked_local: true, local: false, ..ok() }), PowerVerdict::NotLocal);
        assert_eq!(power_verdict(&PowerFacts { id: 99, net_mode: 2, linked_local: true, ..ok() }), PowerVerdict::Malformed, "malformed still first");
        // Real multiplayer (no scope bit) still declines.
        assert_eq!(power_verdict(&PowerFacts { net_mode: 2, ..ok() }), PowerVerdict::Multiplayer);
        assert_eq!(power_verdict(&PowerFacts { net_mode: 1, ..ok() }), PowerVerdict::Multiplayer);
    }

    fn with(f: PowerFacts, change: impl Fn(&mut PowerWord)) -> PowerFacts {
        let mut w = f.word.unwrap();
        change(&mut w);
        PowerFacts { word: Some(w), ..f }
    }

    #[test]
    fn kind_21_is_entry_915_and_op_21() {
        assert_eq!(PLAYER_LOCAL_CMD_SET_POWER, 21);
        assert_eq!(PLAYER_ENTRY_SET_POWER, 915);
        assert_eq!(SLOT_FX_SET_POWER, 21);
        assert!(admits(PLAYER_ENTRY_SET_POWER));
        assert!(player_admitted(PLAYER_ENTRY_SET_POWER), "915 is wired (kind 21, unit 57)");
        assert!(player_admitted(PLAYER_ENTRY_EMOTE_PICK), "914 stays the emote");
        assert!(player_admitted(PLAYER_ENTRY_SET_POWER + 1) && !player_admitted(PLAYER_ENTRY_CLAIM_BANNER + 1), "916 is the sacrifice (kind 22), 917 the clear (kind 23), 918 the hotbar (kind 24), 919 the claim (kind 25), 920 is not wired");
        assert_eq!(PLAYER_ENTRY_SET_POWER >> 4, PLAYER_UNIT_DRESSER, "915 is inside unit 57");
        assert_eq!(player_item_rows(PLAYER_ENTRY_SET_POWER), 0);
        assert_eq!(PLAYER_ENTRY_SLOTS, 928, "not raised");
        let cmd = PlayerLocalCommand { kind: PLAYER_LOCAL_CMD_SET_POWER, reserved: 0, ints: [5, 1, 15] };
        let input = PlayerLocalInput { command_count: 1, commands: [cmd, Default::default(), Default::default(), Default::default()], ..Default::default() };
        assert!(input.has_command(PLAYER_LOCAL_CMD_SET_POWER));
    }

    #[test]
    fn the_power_ids_are_the_registration_order() {
        let ids = [
            POWER_FREEZE_TIME, POWER_START_DAY, POWER_START_NOON, POWER_START_NIGHT, POWER_START_MIDNIGHT, POWER_GODMODE, POWER_WIND_STRENGTH,
            POWER_RAIN_STRENGTH, POWER_TIME_RATE, POWER_FREEZE_RAIN, POWER_FREEZE_WIND, POWER_FAR_PLACEMENT, POWER_DIFFICULTY,
            POWER_STOP_BIOME_SPREAD, POWER_SPAWN_RATE,
        ];
        assert_eq!(ids, core::array::from_fn::<i32, 15, _>(|i| i as i32));
        assert_eq!(POWER_COUNT, 15);
        let toggles = (0..POWER_COUNT).filter(|&i| power_kind(i) == Some(PowerKind::Toggle)).collect::<Vec<_>>();
        let buttons = (0..POWER_COUNT).filter(|&i| power_kind(i) == Some(PowerKind::Button)).collect::<Vec<_>>();
        let sliders = (0..POWER_COUNT).filter(|&i| power_kind(i) == Some(PowerKind::Slider)).collect::<Vec<_>>();
        assert_eq!(toggles, vec![0, 5, 9, 10, 11, 13]);
        assert_eq!(buttons, vec![1, 2, 3, 4]);
        assert_eq!(sliders, vec![6, 7, 8, 12, 14]);
        assert_eq!(power_kind(-1), None);
        assert_eq!(power_kind(POWER_COUNT), None);
    }

    #[test]
    fn the_word_round_trips_and_reserved_bits_decline() {
        for bits in 0..16 {
            assert_eq!(PowerWord::decode(bits).map(|w| w.encode()), Some(bits));
        }
        assert_eq!(PowerWord::decode(16), None, "bit 4 is reserved");
        assert_eq!(PowerWord::decode(-1), None);
    }

    #[test]
    fn the_value_encoding_per_kind() {
        assert!(value_ok(PowerKind::Toggle, 0) && value_ok(PowerKind::Toggle, 1));
        assert!(!value_ok(PowerKind::Toggle, 2) && !value_ok(PowerKind::Toggle, -1));
        assert!(value_ok(PowerKind::Button, 1) && !value_ok(PowerKind::Button, 0) && !value_ok(PowerKind::Button, 2));
        for f in [0.0f32, 0.25, 0.33, 0.5, 1.0] {
            assert!(value_ok(PowerKind::Slider, f.to_bits() as i32), "{f}");
        }
        assert!(!value_ok(PowerKind::Slider, 1.0001f32.to_bits() as i32), "above 1");
        assert!(!value_ok(PowerKind::Slider, (-0.0f32).to_bits() as i32), "-0.0 is not canonical");
        assert!(!value_ok(PowerKind::Slider, (-0.5f32).to_bits() as i32), "negative");
        assert!(!value_ok(PowerKind::Slider, f32::NAN.to_bits() as i32), "NaN");
        assert!(!value_ok(PowerKind::Slider, f32::INFINITY.to_bits() as i32), "infinity");
        assert_eq!(SLIDER_ONE_BITS, 1.0f32.to_bits() as i32);
    }

    #[test]
    fn each_kind_accepts_its_encoding() {
        assert_eq!(power_verdict(&ok()), PowerVerdict::Set);
        assert_eq!(power_verdict(&PowerFacts { id: POWER_FREEZE_TIME, value: 0, ..ok() }), PowerVerdict::Set, "a shared toggle off");
        assert_eq!(power_verdict(&PowerFacts { id: POWER_START_NOON, value: 1, ..ok() }), PowerVerdict::Set, "a button");
        assert_eq!(power_verdict(&PowerFacts { id: POWER_TIME_RATE, value: 0.5f32.to_bits() as i32, ..ok() }), PowerVerdict::Set, "a shared slider");
        assert_eq!(power_verdict(&PowerFacts { id: POWER_SPAWN_RATE, value: 1.0f32.to_bits() as i32, ..ok() }), PowerVerdict::Set, "a per-player slider");
    }

    #[test]
    fn malformed_ids_values_and_words() {
        assert_eq!(power_verdict(&PowerFacts { word: None, ..ok() }), PowerVerdict::Malformed);
        assert_eq!(power_verdict(&PowerFacts { id: -1, ..ok() }), PowerVerdict::Malformed);
        assert_eq!(power_verdict(&PowerFacts { id: POWER_COUNT, ..ok() }), PowerVerdict::Malformed);
        assert_eq!(power_verdict(&PowerFacts { value: 2, ..ok() }), PowerVerdict::Malformed, "a toggle with 2");
        assert_eq!(power_verdict(&PowerFacts { id: POWER_START_DAY, value: 0, ..ok() }), PowerVerdict::Malformed, "a button with 0");
        assert_eq!(power_verdict(&PowerFacts { id: POWER_RAIN_STRENGTH, value: 2.0f32.to_bits() as i32, ..ok() }), PowerVerdict::Malformed, "a slider above 1");
        assert_eq!(power_verdict(&PowerFacts { id: POWER_RAIN_STRENGTH, value: f32::NAN.to_bits() as i32, ..ok() }), PowerVerdict::Malformed, "a NaN slider");
    }

    #[test]
    fn each_gate_declines_in_order() {
        assert_eq!(power_verdict(&PowerFacts { net_mode: 1, ..ok() }), PowerVerdict::Multiplayer);
        assert_eq!(power_verdict(&PowerFacts { net_mode: 2, ..ok() }), PowerVerdict::Multiplayer);
        assert_eq!(power_verdict(&PowerFacts { local: false, ..ok() }), PowerVerdict::NotLocal);
        assert_eq!(power_verdict(&with(ok(), |w| w.click = false)), PowerVerdict::NoClick);
        assert_eq!(power_verdict(&with(ok(), |w| w.window_open = false)), PowerVerdict::MenuClosed);
        assert_eq!(power_verdict(&with(ok(), |w| w.journey = false)), PowerVerdict::NotJourney);
        assert_eq!(power_verdict(&with(ok(), |w| w.permitted = false)), PowerVerdict::NoPermission);
        assert_eq!(power_verdict(&PowerFacts { id: 99, net_mode: 1, ..ok() }), PowerVerdict::Malformed, "malformed wins over multiplayer");
        assert_eq!(power_verdict(&PowerFacts { net_mode: 1, ..with(ok(), |w| w.click = false) }), PowerVerdict::Multiplayer);
    }

    #[test]
    fn op_21_has_the_layout_of_the_proposal() {
        let c = power_call(POWER_TIME_RATE, 0.5f32.to_bits() as i32).expect("the call builds");
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_SET_POWER, 8, 0x3F00_0000]);
    }

    fn record(id: i32, value: i32, word: i32) -> PlayerCommand {
        OutWriter::done().int(id).int(value).int(word).build().unwrap()
    }

    fn run(id: i32, value: i32, word: i32, rec: PlayerRecord, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        let mut items = crate::player::tests::item_table();
        crate::player::tests::run_item_entry(PLAYER_ENTRY_SET_POWER, record(id, value, word), rec, PlayerFacts::default(), input, &mut items)
    }

    #[test]
    fn a_set_through_the_entry_yields_op_21_and_waits_for_its_resume() {
        let word = ok().word.unwrap().encode();
        let (_, state, c) = run(POWER_GODMODE, 1, word, PlayerRecord::default(), PlayerWorldInput::default());
        assert_eq!({ c.ints }[..4], [PLAYER_CALL_SLOT_FX, SLOT_FX_SET_POWER, 5, 1]);
        assert_eq!({ state.phase }, P_POWER_AFTER);
    }

    #[test]
    fn declines_through_the_entry_yield_nothing() {
        let word = ok().word.unwrap().encode();
        let (st, state, _) = run(POWER_GODMODE, 1, word, PlayerRecord::default(), PlayerWorldInput { net_mode: 1, ..Default::default() });
        assert_ne!(st, 0, "multiplayer declines");
        assert_ne!({ state.phase }, P_POWER_AFTER);
        let other = PlayerRecord { who_am_i: 3, ..PlayerRecord::default() };
        let (st, state, _) = run(POWER_GODMODE, 1, word, other, PlayerWorldInput { my_player: 0, ..Default::default() });
        assert_ne!(st, 0, "another player's record declines");
        assert_ne!({ state.phase }, P_POWER_AFTER);
        let (st, _, _) = run(POWER_COUNT, 1, word, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "an unknown power declines");
        let no_perm = PowerWord { permitted: false, ..ok().word.unwrap() }.encode();
        let (st, _, _) = run(POWER_GODMODE, 1, no_perm, PlayerRecord::default(), PlayerWorldInput::default());
        assert_ne!(st, 0, "no permission declines");
    }
}
