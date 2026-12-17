//! The scripted raw-input replay (plan 71, T1; sub-step 9a0a).
//!
//! The same script drives two programs: the vanilla headless probe (`csharp/spike/headless/InputProbe.cs`, built by
//! `tools/build-input-probe.sh`), which routes vanilla's XNA reads to it through the rewriter mode `input-raw`, and this
//! harness. `tools/input-check.py` compares their dumps and reports the first difference.
//!
//! ## Script: `input_script.tsv`
//!
//! One header line, then one row per tick. Columns are separated by tabs. Blank lines and lines starting with `#` are
//! skipped. Tick numbers run 0, 1, 2 ... without gaps.
//!
//! | # | column | meaning |
//! |---|---|---|
//! | 1 | `tick` | the tick index |
//! | 2 | `focus` | `1` when the window has focus (`FocusHelper.IsSelectedApplication`), else `0` |
//! | 3 | `keys` | comma-separated XNA `Keys` names held this tick, or `-` for none |
//! | 4 | `mouse_x` | the cursor x (integer, as `MouseState.X`) |
//! | 5 | `mouse_y` | the cursor y |
//! | 6 | `wheel` | the cumulative scroll wheel value (`MouseState.ScrollWheelValue`, absolute as XNA reports it) |
//! | 7 | `buttons` | five characters `0`/`1`: Left, Right, Middle, XButton1, XButton2 |
//! | 8 | `pad` | `1` when the first gamepad is connected, else `0` |
//! | 9 | `pad_buttons` | comma-separated XNA `Buttons` names held, or `-` |
//! | 10-13 | `lx`, `ly`, `rx`, `ry` | thumbsticks, -1 to 1 (left x, left y, right x, right y) |
//! | 14-15 | `lt`, `rt` | triggers, 0 to 1 |
//!
//! When `pad` is `0`, the pad columns must be `-` and zero (the probe returns a default, disconnected state).
//!
//! ## Dump: one line per tick, key=value tokens in this order
//!
//! ```text
//! tick=<n> focus=<0|1> keys=<names|-> mouse=<x>,<y> wheel=<n> buttons=<5 chars> pad=<0|1> padbuttons=<names|-> sticks=<lx>,<ly>,<rx>,<ry> triggers=<lt>,<rt>
//! ```
//!
//! Names inside `keys` and `padbuttons` are sorted by byte order and de-duplicated on both sides (the probe sorts its
//! own list before printing). Sticks and triggers print with three decimals (`F3` in C#, `{:.3}` here). The raw part is
//! what the probe records from what `PlayerInput` received from the routed XNA reads, not from the script, so a
//! mismatch shows a routing or ordering fault. The probe appends trigger and mode fields in later sub-steps (9a4 on);
//! `tools/input-check.py` compares only the fields the other side also prints.

use std::fmt::Write as _;

/// The header line every script must start with (after comments and blank lines).
pub const SCRIPT_HEADER: &str = "tick\tfocus\tkeys\tmouse_x\tmouse_y\twheel\tbuttons\tpad\tpad_buttons\tlx\tly\trx\try\tlt\trt";

/// The five mouse button columns, in script order.
pub const MOUSE_BUTTON_NAMES: [&str; 5] = ["Left", "Right", "Middle", "XButton1", "XButton2"];

/// One tick of raw input, as the script states it. `keys` and `pad_buttons` are sorted and de-duplicated by `parse_script`.
#[derive(Clone, Debug, PartialEq)]
pub struct RawTick {
    pub tick: u32,
    pub focus: bool,
    pub keys: Vec<String>,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub wheel: i32,
    pub buttons: [bool; 5],
    pub pad: bool,
    pub pad_buttons: Vec<String>,
    /// lx, ly, rx, ry.
    pub sticks: [f32; 4],
    /// lt, rt.
    pub triggers: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScriptError {
    /// The first content line is not `SCRIPT_HEADER`.
    Header(String),
    /// A row at `line` (1-based, in the file) is wrong: `message` says how.
    Row { line: usize, message: String },
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScriptError::Header(h) => write!(f, "bad header: {h:?}"),
            ScriptError::Row { line, message } => write!(f, "line {line}: {message}"),
        }
    }
}

impl std::error::Error for ScriptError {}

/// Parses a script (the whole file text). Returns one `RawTick` per row, in order.
pub fn parse_script(text: &str) -> Result<Vec<RawTick>, ScriptError> {
    let mut ticks: Vec<RawTick> = Vec::new();
    let mut header_seen = false;
    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1;
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if !header_seen {
            if line != SCRIPT_HEADER {
                return Err(ScriptError::Header(line.to_string()));
            }
            header_seen = true;
            continue;
        }
        let row_err = |message: String| ScriptError::Row { line: line_no, message };
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() != 15 {
            return Err(row_err(format!("expected 15 tab-separated columns, found {}", cols.len())));
        }
        let expected_tick = ticks.len() as u32;
        let tick: u32 = cols[0].parse().map_err(|_| row_err(format!("bad tick {:?}", cols[0])))?;
        if tick != expected_tick {
            return Err(row_err(format!("tick {tick} where {expected_tick} was expected")));
        }
        let focus = parse_flag(cols[1]).map_err(&row_err)?;
        let keys = parse_names(cols[2]).map_err(&row_err)?;
        let mouse_x: i32 = cols[3].parse().map_err(|_| row_err(format!("bad mouse_x {:?}", cols[3])))?;
        let mouse_y: i32 = cols[4].parse().map_err(|_| row_err(format!("bad mouse_y {:?}", cols[4])))?;
        let wheel: i32 = cols[5].parse().map_err(|_| row_err(format!("bad wheel {:?}", cols[5])))?;
        let buttons = parse_buttons(cols[6]).map_err(&row_err)?;
        let pad = parse_flag(cols[7]).map_err(&row_err)?;
        let pad_buttons = parse_names(cols[8]).map_err(&row_err)?;
        let mut sticks = [0f32; 4];
        for (i, slot) in sticks.iter_mut().enumerate() {
            *slot = parse_float(cols[9 + i], -1.0, 1.0).map_err(&row_err)?;
        }
        let mut triggers = [0f32; 2];
        for (i, slot) in triggers.iter_mut().enumerate() {
            *slot = parse_float(cols[13 + i], 0.0, 1.0).map_err(&row_err)?;
        }
        if !pad {
            let pad_values_set = !pad_buttons.is_empty() || sticks.iter().any(|v| *v != 0.0) || triggers.iter().any(|v| *v != 0.0);
            if pad_values_set {
                return Err(row_err("pad is 0 but the pad columns are not empty and zero".to_string()));
            }
        }
        ticks.push(RawTick { tick, focus, keys, mouse_x, mouse_y, wheel, buttons, pad, pad_buttons, sticks, triggers });
    }
    if !header_seen {
        return Err(ScriptError::Header(String::new()));
    }
    Ok(ticks)
}

fn parse_flag(s: &str) -> Result<bool, String> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        other => Err(format!("expected 0 or 1, found {other:?}")),
    }
}

fn parse_buttons(s: &str) -> Result<[bool; 5], String> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() != 5 {
        return Err(format!("buttons must be 5 characters, found {s:?}"));
    }
    let mut out = [false; 5];
    for (i, c) in chars.iter().enumerate() {
        out[i] = match c {
            '0' => false,
            '1' => true,
            _ => return Err(format!("buttons must be 0 or 1 per character, found {s:?}")),
        };
    }
    Ok(out)
}

fn parse_float(s: &str, lo: f32, hi: f32) -> Result<f32, String> {
    let v: f32 = s.parse().map_err(|_| format!("bad number {s:?}"))?;
    if !v.is_finite() || v < lo || v > hi {
        return Err(format!("{s:?} is outside {lo}..{hi}"));
    }
    Ok(v)
}

/// `-` is the empty list. Names are sorted and de-duplicated; each must be a plain identifier (letters and digits).
fn parse_names(s: &str) -> Result<Vec<String>, String> {
    if s == "-" {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for part in s.split(',') {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(format!("bad button or key name {part:?}"));
        }
        names.push(part.to_string());
    }
    names.sort();
    names.dedup();
    Ok(names)
}

/// The dump line for one tick (no trailing newline). The probe prints the same tokens in the same order.
pub fn format_tick(t: &RawTick) -> String {
    let mut out = String::new();
    let (sticks, triggers) = if t.pad { (t.sticks, t.triggers) } else { ([0f32; 4], [0f32; 2]) };
    let mut keys = t.keys.clone();
    keys.sort();
    keys.dedup();
    // The probe reads `GamePadState.IsButtonDown`, which sees the bits the state's constructor derives from the device
    // values (FNA GamePadState.cs: triggers above `GamePad.TriggerThreshold`, sticks above their dead zone per direction).
    // The probe's values are the raw script values, so the same rule runs on them (`stick_and_trigger_bits`).
    let mut pad_buttons = t.pad_buttons.clone();
    if t.pad {
        let derived = stick_and_trigger_bits((sticks[0], sticks[1]), (sticks[2], sticks[3]), (triggers[0], triggers[1]));
        for bit in 0..32 {
            if derived & (1u32 << bit) != 0 {
                if let Some(name) = button_name(1u32 << bit) {
                    pad_buttons.push(name.to_string());
                }
            }
        }
    }
    pad_buttons.sort();
    pad_buttons.dedup();
    let buttons: String = t.buttons.iter().map(|b| if *b { '1' } else { '0' }).collect();
    let _ = write!(
        out,
        "tick={} focus={} keys={} mouse={},{} wheel={} buttons={} pad={} padbuttons={} sticks={} triggers={}",
        t.tick,
        u8::from(t.focus),
        names_field(&keys),
        t.mouse_x,
        t.mouse_y,
        t.wheel,
        buttons,
        u8::from(t.pad),
        names_field(&pad_buttons),
        floats_field(&sticks),
        floats_field(&triggers),
    );
    out
}

/// The mode tail of a dump line, as the probe appends it (`InputProbe.cs` 160-162): ` mode=<n> cursor=<n> writing=<0|1>`.
/// The values come from `PlayerInput` after `UpdateInput` (plan 71, 9a4b); this sub-step only fixes the spelling.
pub fn format_mode_fields(mode: i32, cursor: i32, writing: bool) -> String {
    format!(" mode={} cursor={} writing={}", mode, cursor, u8::from(writing))
}

/// The dump for a whole script: one line per tick, each ending in a newline.
pub fn format_dump(ticks: &[RawTick]) -> String {
    let mut out = String::new();
    for t in ticks {
        out.push_str(&format_tick(t));
        out.push('\n');
    }
    out
}

fn names_field(names: &[String]) -> String {
    if names.is_empty() { "-".to_string() } else { names.join(",") }
}

/// `F3` as the vanilla runtime (Mono) prints it: negative zero prints as `0.000` (the game's `0 * -1` values, PlayerInput.cs
/// 1054-1055, are -0 in IEEE and print without the sign there).
fn floats_field(values: &[f32]) -> String {
    values.iter().map(|v| format!("{:.3}", if *v == 0.0 { 0.0f32 } else { *v })).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = SCRIPT_HEADER;

    fn script(rows: &[&str]) -> String {
        let mut s = String::from("# test script\n");
        s.push_str(HEAD);
        s.push('\n');
        for r in rows {
            s.push_str(r);
            s.push('\n');
        }
        s
    }

    #[test]
    fn header_is_fifteen_columns() {
        assert_eq!(SCRIPT_HEADER.split('\t').count(), 15);
    }

    #[test]
    fn parses_a_keyboard_row_and_sorts_names() {
        let text = script(&["0\t1\tW,A,A\t400\t300\t0\t00000\t0\t-\t0\t0\t0\t0\t0\t0"]);
        let ticks = parse_script(&text).unwrap();
        assert_eq!(ticks.len(), 1);
        assert_eq!(ticks[0].keys, vec!["A".to_string(), "W".to_string()]);
        assert!(ticks[0].focus);
        assert!(!ticks[0].pad);
    }

    #[test]
    fn parses_mouse_buttons_in_script_order() {
        let text = script(&["0\t1\t-\t10\t20\t120\t01010\t0\t-\t0\t0\t0\t0\t0\t0"]);
        let t = &parse_script(&text).unwrap()[0];
        assert_eq!(t.buttons, [false, true, false, true, false]);
        assert_eq!((t.mouse_x, t.mouse_y, t.wheel), (10, 20, 120));
    }

    #[test]
    fn parses_a_gamepad_row() {
        let text = script(&["0\t1\t-\t0\t0\t0\t00000\t1\tLeftShoulder,A\t0.5\t0\t0\t-0.25\t0\t0.5"]);
        let t = &parse_script(&text).unwrap()[0];
        assert!(t.pad);
        assert_eq!(t.pad_buttons, vec!["A".to_string(), "LeftShoulder".to_string()]);
        assert_eq!(t.sticks, [0.5, 0.0, 0.0, -0.25]);
        assert_eq!(t.triggers, [0.0, 0.5]);
    }

    #[test]
    fn rejects_a_gap_in_ticks() {
        let text = script(&["0\t1\t-\t0\t0\t0\t00000\t0\t-\t0\t0\t0\t0\t0\t0", "2\t1\t-\t0\t0\t0\t00000\t0\t-\t0\t0\t0\t0\t0\t0"]);
        match parse_script(&text) {
            Err(ScriptError::Row { line, message }) => {
                assert_eq!(line, 4);
                assert!(message.contains("where 1 was expected"), "{message}");
            }
            other => panic!("expected a row error, got {other:?}"),
        }
    }

    #[test]
    fn rejects_a_bad_header() {
        assert!(matches!(parse_script("tick\tfocus\n0\t1\n"), Err(ScriptError::Header(_))));
        assert!(matches!(parse_script(""), Err(ScriptError::Header(_))));
    }

    #[test]
    fn rejects_bad_buttons_flags_and_ranges() {
        for bad in [
            "0\t1\t-\t0\t0\t0\t0000\t0\t-\t0\t0\t0\t0\t0\t0",     // 4 button characters
            "0\t1\t-\t0\t0\t0\t0x000\t0\t-\t0\t0\t0\t0\t0\t0",    // not 0/1
            "0\t2\t-\t0\t0\t0\t00000\t0\t-\t0\t0\t0\t0\t0\t0",    // focus not a flag
            "0\t1\tA B\t0\t0\t0\t00000\t0\t-\t0\t0\t0\t0\t0\t0",  // space inside a name
            "0\t1\t-\t0\t0\t0\t00000\t0\t-\t1.5\t0\t0\t0\t0\t0",  // stick out of range
            "0\t1\t-\t0\t0\t0\t00000\t0\t-\t0\t0\t0\t0\t1.5\t0",  // trigger out of range
            "0\t1\t-\t0\t0\t0\t00000\t0\t-\t0\t0\t0\t0\t0",       // 14 columns
            "0\t1\t-\t0\t0\t0\t00000\t0\tA\t0\t0\t0\t0\t0\t0",    // pad 0 with pad buttons
        ] {
            let text = script(&[bad]);
            assert!(matches!(parse_script(&text), Err(ScriptError::Row { .. })), "accepted: {bad:?}");
        }
    }

    #[test]
    fn format_sorts_and_prints_fixed_tokens() {
        let text = script(&[
            "0\t1\tW,A\t400\t300\t0\t10000\t0\t-\t0\t0\t0\t0\t0\t0",
            "1\t0\t-\t401\t300\t-120\t00000\t1\tY,A\t0.5\t-0.25\t0\t1\t0.5\t0",
        ]);
        let ticks = parse_script(&text).unwrap();
        let dump = format_dump(&ticks);
        let lines: Vec<&str> = dump.lines().collect();
        assert_eq!(
            lines[0],
            "tick=0 focus=1 keys=A,W mouse=400,300 wheel=0 buttons=10000 pad=0 padbuttons=- sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000"
        );
        assert_eq!(
            lines[1],
            "tick=1 focus=0 keys=- mouse=401,300 wheel=-120 buttons=00000 pad=1 padbuttons=A,LeftThumbstickDown,LeftThumbstickRight,LeftTrigger,RightThumbstickUp,Y sticks=0.500,-0.250,0.000,1.000 triggers=0.500,0.000"
        );
    }

    #[test]
    fn a_disconnected_pad_prints_zeros() {
        let text = script(&["0\t1\t-\t0\t0\t0\t00000\t0\t-\t0\t0\t0\t0\t0\t0"]);
        let ticks = parse_script(&text).unwrap();
        assert!(format_tick(&ticks[0]).ends_with("pad=0 padbuttons=- sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000"));
    }

    #[test]
    fn the_checked_in_scripts_parse() {
        for text in [
            include_str!("../../../../tools/input-check/script1_keyboard.tsv"),
            include_str!("../../../../tools/input-check/script2_mouse.tsv"),
            include_str!("../../../../tools/input-check/script3_mixed.tsv"),
        ] {
            let ticks = parse_script(text).unwrap();
            assert_eq!(ticks.len(), 10, "each example script is 10 ticks");
        }
    }
}

#[cfg(test)]
mod mode_field_tests {
    use super::format_mode_fields;

    #[test]
    fn mode_tail_has_the_probe_spelling() {
        assert_eq!(format_mode_fields(4, 1, true), " mode=4 cursor=1 writing=1");
        assert_eq!(format_mode_fields(0, 0, false), " mode=0 cursor=0 writing=0");
    }
}

// ---- 9a4b: the replay runner (the same input path as the game, `InputState::run_input_tick`) ----

use std::path::Path;

use crate::input_state::{InputEnv, InputState, MouseState};
use crate::player_input_profiles::InputProfiles;
use crate::gamepad::{gamepad_state, stick_and_trigger_bits};
use crate::raw_input::{GamepadState, RawInput, PAD_COUNT};
use crate::triggers::TriggersSet;
use crate::triggers_gen::KNOWN_TRIGGERS;
use crate::xna::{button_from_name, button_name};
use crate::xna_gen::Keys;

/// The vanilla tail of a dump line (`InputProbe.cs` 160-168): mode, cursor, writing, the processed mouse, the wheel delta,
/// the thumbsticks and the four trigger sets.
#[derive(Clone, Debug, PartialEq)]
pub struct VanillaTail {
    pub mode: i32,
    pub cursor: i32,
    pub writing: bool,
    pub mouse: (i32, i32),
    pub scroll_delta: i32,
    /// lx, ly, rx, ry (the processed thumbsticks).
    pub sticks: [f32; 4],
    pub cur: String,
    pub old: String,
    pub just_pressed: String,
    pub just_released: String,
}

/// One character per `KNOWN_TRIGGERS` name, in that order: `1` when the trigger is set on `set`.
pub fn trigger_bits(set: &TriggersSet) -> String {
    KNOWN_TRIGGERS.iter().map(|name| if set.key_bool(name) { '1' } else { '0' }).collect()
}

/// The vanilla tail as the probe prints it: ` mode=<n> cursor=<n> writing=<0|1> pmouse=<x>,<y> pscroll=<n> psticks=<4>
/// cur=<bits> old=<bits> jp=<bits> jr=<bits>`.
pub fn format_vanilla_tail(t: &VanillaTail) -> String {
    format!(
        "{} pmouse={},{} pscroll={} psticks={} cur={} old={} jp={} jr={}",
        format_mode_fields(t.mode, t.cursor, t.writing),
        t.mouse.0,
        t.mouse.1,
        t.scroll_delta,
        floats_field(&t.sticks),
        t.cur,
        t.old,
        t.just_pressed,
        t.just_released
    )
}

/// The raw device state of one script row (the three XNA reads), as `RawInput`. Key and button names are resolved here;
/// an unknown name is an error. The focus rule is not applied here (see `InputState::run_input_tick`).
pub fn raw_input_for_tick(t: &RawTick) -> Result<RawInput, String> {
    let mut keys = Vec::with_capacity(t.keys.len());
    for name in &t.keys {
        keys.push(Keys::from_name(name).ok_or_else(|| format!("tick {}: unknown key {name:?}", t.tick))?);
    }
    let mut buttons = 0u32;
    for name in &t.pad_buttons {
        buttons |= button_from_name(name).ok_or_else(|| format!("tick {}: unknown button {name:?}", t.tick))?;
    }
    // The pad columns are the processed XNA values (what GamePadState carries after FNA's dead zones); the stick and
    // trigger bits are derived as GamePadState's constructor does (gamepad.rs).
    let pad = gamepad_state(
        t.pad,
        buttons,
        (t.sticks[0], t.sticks[1]),
        (t.sticks[2], t.sticks[3]),
        (t.triggers[0], t.triggers[1]),
    );
    // Player one is the script's pad; pads two to four are not connected (the first-connected rule still applies).
    let mut gamepads: [GamepadState; PAD_COUNT] = Default::default();
    gamepads[0] = pad;
    Ok(RawInput {
        keys,
        mouse: MouseState { x: t.mouse_x, y: t.mouse_y, scroll_wheel_value: t.wheel, buttons: t.buttons },
        gamepads,
    })
}

/// The game state the replay runs with (the same values the probe must set in vanilla, plan 71 9a5): a 800 x 600 screen at
/// position (0, 0), the local player standing at (400, 300) with an air item selected (`Item()` defaults), the gameplay
/// mode (no menu, no navigator, no talk, no sign), the profile's dead zones, and the map closed.
pub fn replay_env() -> InputEnv {
    let mut env = InputEnv { main_screen_width: 800, main_screen_height: 600, ..InputEnv::default() };
    env.local_player.center = (400.0, 300.0);
    env
}

/// Runs a script through the input path the game uses and returns one dump line per tick (no trailing newline). The
/// raw part is what the caller read this tick (keys only while focused, as vanilla reads them); the tail is the vanilla
/// state after the tick. Side effects (sound, item and navigator calls) are not applied: a replay has no game objects.
///
/// The profile is vanilla's `PlayerInput.Initialize` state: the selected profile is `Custom` (the Redigit preset). The
/// profile file is not read.
pub fn run_script(ticks: &[RawTick]) -> Result<Vec<String>, String> {
    run_script_with(ticks, &[], |_| {})
}

/// The control words of each tick (plan 71, 9f1: the words-equal-`SimInput.Capture` check). The same replay as
/// `run_script_with`, then `controls_from_triggers` (TriggersSet.CopyInto) per tick. One line per tick:
/// `tick=<n> words=0x<controls>,0x<requests>` (eight hex digits each). The replay has no Player, so the `ControlsCtx` is the
/// default with the profile's hotbar hold time and the start-up tool mode (`WiresUI.Settings.ToolMode` is `Red`, WiresUI.cs 23);
/// the probe's `SimInput.Capture` reads the same value from the game.
/// `WiresUI.Settings.ToolMode` at start-up: `MultiToolMode.Red` (WiresUI.cs 15 and 23).
pub const WIRES_TOOL_MODE_RED: i32 = 1;

/// `player_inventory` is `Main.playerInventory` of the run (the UI run opens the inventory, which is what makes
/// `UILinkPointNavigator.Available` true in the probe); it feeds the navigator context of `GetNavigatorDirections`.
pub fn run_words_with(
    ticks: &[RawTick],
    locks: &[&str],
    player_inventory: bool,
    configure: impl FnOnce(&mut InputEnv),
) -> Result<Vec<String>, String> {
    use crate::controls::{controls_from_triggers, reset_controls, ControlsCtx, PlayerControls};
    use crate::triggers::NavigatorContext;
    let mut profiles = InputProfiles::new();
    profiles.initialize(Path::new("."));
    if profiles.current_profile().is_none() {
        return Err("no current profile".to_string());
    }
    profiles.set_buttons_locked(locks.iter().map(|l| l.to_string()).collect());
    let mut state = InputState::new();
    let mut env = replay_env();
    configure(&mut env);
    let mut pc = PlayerControls::default();
    let mut lines = Vec::with_capacity(ticks.len());
    for t in ticks {
        let raw = raw_input_for_tick(t)?;
        env.allow_input_processing = t.focus;
        let hold = profiles.current_profile().unwrap().hotbar_radial_hold_time_required;
        let dpad_movekeys = profiles.current_profile().unwrap().using_dpad_movekeys();
        let (profile, rb, pack, locked) = profiles.tick_parts();
        state.run_input_tick(profile, rb, &mut *pack, locked, &raw, &mut env);
        env.effects.clear();
        let navigator = NavigatorContext {
            player_inventory,
            using_dpad_movekeys: dpad_movekeys,
            ..NavigatorContext::default()
        };
        let ctx = ControlsCtx { hotbar_radial_hold_time_required: hold, tool_mode: WIRES_TOOL_MODE_RED, navigator, ..ControlsCtx::default() };
        reset_controls(&mut pc);
        let w = controls_from_triggers(&mut state, &mut env, &mut pack.current, &mut pc, &ctx);
        // The words are a packed struct: copy the fields before formatting.
        let (controls, requests) = ({ w.controls }, { w.requests });
        lines.push(format!("tick={} words=0x{:08x},0x{:08x}", t.tick, controls, requests));
    }
    Ok(lines)
}

/// `run_script` with the initial `_buttonsLocked` list `locks` and the game state changed by `configure` before the first
/// tick (the UI-mode run of script 5 sets `ui_link_available`). The default state is `replay_env()`.
pub fn run_script_with(
    ticks: &[RawTick],
    locks: &[&str],
    configure: impl FnOnce(&mut InputEnv),
) -> Result<Vec<String>, String> {
    let mut profiles = InputProfiles::new();
    profiles.initialize(Path::new("."));
    if profiles.current_profile().is_none() {
        return Err("no current profile".to_string());
    }
    profiles.set_buttons_locked(locks.iter().map(|l| l.to_string()).collect());
    let mut state = InputState::new();
    let mut env = replay_env();
    configure(&mut env);
    let mut lines = Vec::with_capacity(ticks.len());
    for t in ticks {
        let raw = raw_input_for_tick(t)?;
        env.allow_input_processing = t.focus;
        let (profile, rb, triggers, buttons_locked) = profiles.tick_parts();
        state.run_input_tick(profile, rb, triggers, buttons_locked, &raw, &mut env);
        env.effects.clear();
        let mut read = t.clone();
        if !t.focus {
            read.keys.clear();
        }
        let mut line = format_tick(&read);
        line.push_str(&format_vanilla_tail(&VanillaTail {
            mode: state.current_input_mode() as i32,
            cursor: state.settings.current_cursor_mode as i32,
            writing: state.writing_text,
            mouse: (state.mouse_x, state.mouse_y),
            scroll_delta: state.scroll_wheel_delta,
            sticks: [
                state.gamepad_thumbstick_left.0,
                state.gamepad_thumbstick_left.1,
                state.gamepad_thumbstick_right.0,
                state.gamepad_thumbstick_right.1,
            ],
            cur: trigger_bits(&triggers.current),
            old: trigger_bits(&triggers.old),
            just_pressed: trigger_bits(&triggers.just_pressed),
            just_released: trigger_bits(&triggers.just_released),
        }));
        lines.push(line);
    }
    Ok(lines)
}

#[cfg(test)]
mod run_tests {
    use super::*;

    const SCRIPT1: &str = include_str!("../../../../tools/input-check/script1_keyboard.tsv");
    const SCRIPT2: &str = include_str!("../../../../tools/input-check/script2_mouse.tsv");
    const SCRIPT3: &str = include_str!("../../../../tools/input-check/script3_mixed.tsv");

    /// A 60-character trigger string with `1` at the given `KnownTriggers` indices (the C# list, PlayerInput.cs 206-212).
    fn bits(indices: &[usize]) -> String {
        (0..60).map(|i| if indices.contains(&i) { '1' } else { '0' }).collect()
    }

    const NONE: &[usize] = &[];
    const ZERO_STICKS: &str = "psticks=0.000,0.000,0.000,0.000";
    const ZERO_RAW_PAD: &str = "pad=0 padbuttons=- sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000";

    fn lines(script: &str) -> Vec<String> {
        run_script(&parse_script(script).unwrap()).unwrap()
    }

    fn lines_locked(script: &str, locks: &[&str], configure: impl FnOnce(&mut InputEnv)) -> Vec<String> {
        run_script_with(&parse_script(script).unwrap(), locks, configure).unwrap()
    }

    #[test]
    fn known_triggers_order_matches_the_csharp_list() {
        // PlayerInput.cs 206-212 (`KnownTriggers`), the indices the replay expectations use.
        let csharp = [
            "MouseLeft", "MouseRight", "Up", "Down", "Left", "Right", "Jump", "Throw", "Inventory", "Grapple",
            "SmartSelect", "SmartCursor", "QuickMount", "QuickHeal", "QuickMana", "QuickBuff", "MapZoomIn", "MapZoomOut",
            "MapAlphaUp", "MapAlphaDown", "MapFull", "MapStyle", "Hotbar1", "Hotbar2", "Hotbar3", "Hotbar4", "Hotbar5",
            "Hotbar6", "Hotbar7", "Hotbar8", "Hotbar9", "Hotbar10", "HotbarMinus", "HotbarPlus", "DpadRadial1",
            "DpadRadial2", "DpadRadial3", "DpadRadial4", "RadialHotbar", "RadialQuickbar", "DpadSnap1", "DpadSnap2",
            "DpadSnap3", "DpadSnap4", "MenuUp", "MenuDown", "MenuLeft", "MenuRight", "LockOn", "ViewZoomIn",
            "ViewZoomOut", "Loadout1", "Loadout2", "Loadout3", "PreviousLoadout", "NextLoadout", "ToggleCameraMode",
            "ToggleCreativeMenu", "ArmorSetAbility", "Dash",
        ];
        assert_eq!(KNOWN_TRIGGERS.len(), 60);
        assert_eq!(KNOWN_TRIGGERS.to_vec(), csharp.to_vec());
        assert_eq!(KNOWN_TRIGGERS[0], "MouseLeft");
        assert_eq!(KNOWN_TRIGGERS[4], "Left");
        assert_eq!(KNOWN_TRIGGERS[10], "SmartSelect");
    }

    // Script 1 (keyboard, focus loss). The keys row of tick N is read at tick N and processed at tick N+1 (Main.cs
    // 18572-18584). Redigit preset, Keyboard mode: A = Left (4), D = Right (5), Space = Jump (6), D1 = Hotbar1 (22).
    // Tick 2: UpdateInput processes A (read at tick 1), A is new, so Processkey sets Left; flag4 sets Keyboard (mode 0).
    // Tick 3: focus lost; the read of tick 2 (A,D) is processed. A was held (old), so CopyKeyState keeps Left; D is new,
    //         so Right is set. The raw keys are not read (focus 0), so the raw part shows keys=-.
    // Tick 4: focus lost; nothing is processed (the read of tick 3 is empty), so Left and Right are released (JustReleased).
    #[test]
    fn script1_keyboard_focus_loss_ticks_2_to_4() {
        let got = lines(SCRIPT1);
        assert_eq!(
            got[2],
            format!(
                "tick=2 focus=1 keys=A,D mouse=400,300 wheel=0 buttons=00000 {ZERO_RAW_PAD} mode=0 cursor=0 writing=0 pmouse=400,300 pscroll=0 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(&[4]), bits(NONE), bits(&[4]), bits(NONE)
            )
        );
        assert_eq!(
            got[3],
            format!(
                "tick=3 focus=0 keys=- mouse=400,300 wheel=0 buttons=00000 {ZERO_RAW_PAD} mode=0 cursor=0 writing=0 pmouse=400,300 pscroll=0 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(&[4, 5]), bits(&[4]), bits(&[5]), bits(NONE)
            )
        );
        assert_eq!(
            got[4],
            format!(
                "tick=4 focus=0 keys=- mouse=400,300 wheel=0 buttons=00000 {ZERO_RAW_PAD} mode=0 cursor=0 writing=0 pmouse=400,300 pscroll=0 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(NONE), bits(&[4, 5]), bits(NONE), bits(&[4, 5])
            )
        );
    }

    // Script 2 (mouse, focus always 1). Mouse buttons are processed on the tick they are read (MouseInput and
    // KeyboardInput run in UpdateInput). Redigit: Mouse1 = MouseLeft (0), Mouse2 = MouseRight (1); Mouse3 is unbound.
    // Tick 3: wheel 0 -> 120 (absolute), so pscroll = 120 and the cursor moves to the mouse mode (2); JustReleased is
    //         MouseLeft from tick 2 (released now).
    // Tick 4: Right button down (Mouse2, MouseRight); the wheel is unchanged, so pscroll = 0; flag4 sets Keyboard (0).
    // Tick 5: Middle button (Mouse3, unbound: no trigger), the wheel drops to 0, so pscroll = -120; MouseRight is released.
    #[test]
    fn script2_mouse_wheel_and_buttons_ticks_3_to_5() {
        let got = lines(SCRIPT2);
        assert_eq!(
            got[3],
            format!(
                "tick=3 focus=1 keys=- mouse=120,100 wheel=120 buttons=00000 {ZERO_RAW_PAD} mode=2 cursor=0 writing=0 pmouse=120,100 pscroll=120 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(NONE), bits(&[0]), bits(NONE), bits(&[0])
            )
        );
        assert_eq!(
            got[4],
            format!(
                "tick=4 focus=1 keys=- mouse=120,100 wheel=120 buttons=01000 {ZERO_RAW_PAD} mode=0 cursor=0 writing=0 pmouse=120,100 pscroll=0 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(&[1]), bits(NONE), bits(&[1]), bits(NONE)
            )
        );
        assert_eq!(
            got[5],
            format!(
                "tick=5 focus=1 keys=- mouse=120,100 wheel=0 buttons=00100 {ZERO_RAW_PAD} mode=0 cursor=0 writing=0 pmouse=120,100 pscroll=-120 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(NONE), bits(&[1]), bits(NONE), bits(&[1])
            )
        );
    }

    // Script 3 (mixed keyboard and mouse, pad rows are after tick 4 and not asserted here). Keys read at tick N are
    // processed at tick N+1. Redigit: LeftShift = SmartSelect (10), A = Left (4), Mouse1 = MouseLeft (0).
    // Tick 1: LeftShift is read; nothing is processed yet (mode stays 2, the mouse mode from tick 0).
    // Tick 2: LeftShift is processed (new), so SmartSelect is set; the mouse moved, the mode is set back to 0 by flag4.
    // Tick 3: the read of tick 2 (A, LeftShift) is processed: LeftShift is held (old) so SmartSelect is copied; A is new
    //         (Left); the left button is Mouse1 (MouseLeft). Tick 3's own row has no keys, so the raw part shows keys=-.
    #[test]
    fn script3_mixed_ticks_1_to_3() {
        let got = lines(SCRIPT3);
        assert_eq!(
            got[1],
            format!(
                "tick=1 focus=1 keys=LeftShift mouse=400,300 wheel=0 buttons=00000 {ZERO_RAW_PAD} mode=2 cursor=0 writing=0 pmouse=400,300 pscroll=0 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(NONE), bits(NONE), bits(NONE), bits(NONE)
            )
        );
        assert_eq!(
            got[2],
            format!(
                "tick=2 focus=1 keys=A,LeftShift mouse=402,300 wheel=0 buttons=00000 {ZERO_RAW_PAD} mode=0 cursor=0 writing=0 pmouse=402,300 pscroll=0 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(&[10]), bits(NONE), bits(&[10]), bits(NONE)
            )
        );
        assert_eq!(
            got[3],
            format!(
                "tick=3 focus=1 keys=- mouse=410,310 wheel=0 buttons=10000 {ZERO_RAW_PAD} mode=0 cursor=0 writing=0 pmouse=410,310 pscroll=0 {ZERO_STICKS} cur={} old={} jp={} jr={}",
                bits(&[0, 4, 10]), bits(&[10]), bits(&[0, 4]), bits(NONE)
            )
        );
    }

    const SCRIPT4: &str = include_str!("../../../../tools/input-check/script4_sticks.tsv");
    const SCRIPT5: &str = include_str!("../../../../tools/input-check/script5_pad.tsv");

    /// Processed sticks with the pad connected and every stick at zero: the Y components are `0 * -1 = -0` (PlayerInput.cs
    /// 1054-1055 multiplies the Y axis by (1, -1) and the invert factor), and .NET and Rust both print the sign.
    const PAD_PSTICKS_ZERO: &str = "psticks=0.000,0.000,0.000,0.000";

    // Script 4 (stick sweep, focus 1, mouse 400,300 every tick). Redigit XBoxGamepad: Left = LeftThumbstickLeft (4),
    // Up = LeftThumbstickUp (2). Profile: left dead zones X 0.25 and Y 0.4 (`PlayerInputProfile` defaults), right 0 and 0,
    // trigger dead zone 0.3. Mouse at tick 0 sets mode 2 (MouseInput, 1401-1436); tick 0 has no pad input.
    // Tick 1: left (0.25, -0): the X edge is not `> 0.25`, so no direction; a non-zero left stick still sets flag, so the
    //         mode becomes XBoxGamepad (3) (PlayerInput.cs 1085 `flag = true` for a non-zero left stick). Y is -0.
    // Tick 2: left (-0.5, -0.5) after the Y flip (1054). The normalised vector is (-0.707, -0.707): Dot(-UnitX) = 0.707 >= 0.6
    //         and -0.5 < -0.25 gives Left; Dot(-UnitY) = 0.707 >= 0.6 and -0.5 < -0.4 gives Up. cur = Left, Up (2, 4).
    // Tick 3: right (0.5, -0). Left is zero, so Left and Up are released (jr = 2, 4). The right stick moves the cursor: the
    //         vector is (0.5, -0) * 8 * zoom 1 = (4, -0), so MouseX 400 -> 404 (PlayerInput.cs 1190-1205, the `(int)` of 4.0
    //         and of -0.0 is 0); the clamp of 1333-1341 keeps 404 (|404 - 400| <= 80). The cursor mode becomes Gamepad (1).
    #[test]
    fn script4_sticks_ticks_1_to_3() {
        let got = lines(SCRIPT4);
        assert_eq!(
            got[1],
            format!(
                "tick=1 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=LeftThumbstickRight sticks=0.250,0.000,0.000,0.000 triggers=0.000,0.000 mode=3 cursor=0 writing=0 pmouse=400,300 pscroll=0 psticks=0.250,0.000,0.000,0.000 cur={} old={} jp={} jr={}",
                bits(NONE), bits(NONE), bits(NONE), bits(NONE)
            )
        );
        assert_eq!(
            got[2],
            format!(
                "tick=2 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=LeftThumbstickLeft,LeftThumbstickUp sticks=-0.500,0.500,0.000,0.000 triggers=0.000,0.000 mode=3 cursor=0 writing=0 pmouse=400,300 pscroll=0 psticks=-0.500,-0.500,0.000,0.000 cur={} old={} jp={} jr={}",
                bits(&[2, 4]), bits(NONE), bits(&[2, 4]), bits(NONE)
            )
        );
        assert_eq!(
            got[3],
            format!(
                "tick=3 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=RightThumbstickRight sticks=0.000,0.000,0.500,0.000 triggers=0.000,0.000 mode=3 cursor=1 writing=0 pmouse=404,300 pscroll=0 psticks=0.000,0.000,0.500,0.000 cur={} old={} jp={} jr={}",
                bits(NONE), bits(&[2, 4]), bits(NONE), bits(&[2, 4])
            )
        );
    }

    // Script 5, gameplay run (no UI state). Locks: `A` is locked at the start (`_buttonsLocked`, PlayerInput.cs 1035-1051).
    // Tick 1: A is down but locked, so nothing is processed; the mode stays Mouse (2).
    // Tick 2: A is up, so it is unlocked (List.Remove, 1047-1049) and nothing is processed.
    // Tick 3: B is processed: Redigit B = MouseRight (1) and Grapple (9).
    //         flag sets the mode to XBoxGamepad (3) at 1171-1172.
    // Tick 4: B and X: X = LockOn (48) (Redigit). The clamp of 1333-1341 leaves the mouse at 400,300.
    // Tick 6: DPadUp = DpadSnap1 (40): HandleDpadSnap (1718-1784) moves the cursor one tile up from (400,300): the tile is
    //         (400 >> 4, 284 >> 4) = (25, 17), the world point (408, 280); the cursor mode becomes Gamepad (1).
    #[test]
    fn script5_pad_gameplay_ticks_1_3_4_6() {
        let got = lines_locked(SCRIPT5, &["A"], |_| {});
        assert_eq!(
            got[1],
            format!(
                "tick=1 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=A sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000 mode=2 cursor=0 writing=0 pmouse=400,300 pscroll=0 {PAD_PSTICKS_ZERO} cur={} old={} jp={} jr={}",
                bits(NONE), bits(NONE), bits(NONE), bits(NONE)
            )
        );
        assert_eq!(
            got[3],
            format!(
                "tick=3 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=B sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000 mode=3 cursor=0 writing=0 pmouse=400,300 pscroll=0 {PAD_PSTICKS_ZERO} cur={} old={} jp={} jr={}",
                bits(&[1, 9]), bits(NONE), bits(&[1, 9]), bits(NONE)
            )
        );
        assert_eq!(
            got[4],
            format!(
                "tick=4 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=B,X sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000 mode=3 cursor=0 writing=0 pmouse=400,300 pscroll=0 {PAD_PSTICKS_ZERO} cur={} old={} jp={} jr={}",
                bits(&[1, 9, 48]), bits(&[1, 9]), bits(&[48]), bits(NONE)
            )
        );
        assert_eq!(
            got[6],
            format!(
                "tick=6 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=DPadUp sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000 mode=3 cursor=1 writing=0 pmouse=408,280 pscroll=0 {PAD_PSTICKS_ZERO} cur={} old={} jp={} jr={}",
                bits(&[40]), bits(NONE), bits(&[40]), bits(NONE)
            )
        );
    }

    // Script 5, UI run (`ui_link_available` set: UILinkPointNavigator.Available, so the mode is XBoxGamepadUI (4)).
    // Redigit UI: B = Inventory (8), X = Grapple (9). Tick 3: B switches to UI (flag, 1171-1177); the cursor mode becomes
    // Gamepad (1) because prevent is false. HandleDpadSnap returns at once in the UI (1721-1722), no cursor move.
    #[test]
    fn script5_pad_ui_ticks_3_to_5() {
        let got = lines_locked(SCRIPT5, &["A"], |env| env.ui_link_available = true);
        assert_eq!(
            got[3],
            format!(
                "tick=3 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=B sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000 mode=4 cursor=1 writing=0 pmouse=400,300 pscroll=0 {PAD_PSTICKS_ZERO} cur={} old={} jp={} jr={}",
                bits(&[8]), bits(NONE), bits(&[8]), bits(NONE)
            )
        );
        assert_eq!(
            got[4],
            format!(
                "tick=4 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=B,X sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000 mode=4 cursor=1 writing=0 pmouse=400,300 pscroll=0 {PAD_PSTICKS_ZERO} cur={} old={} jp={} jr={}",
                bits(&[8, 9]), bits(&[8]), bits(&[9]), bits(NONE)
            )
        );
        assert_eq!(
            got[5],
            format!(
                "tick=5 focus=1 keys=- mouse=400,300 wheel=0 buttons=00000 pad=1 padbuttons=- sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000 mode=4 cursor=1 writing=0 pmouse=400,300 pscroll=0 {PAD_PSTICKS_ZERO} cur={} old={} jp={} jr={}",
                bits(NONE), bits(&[8, 9]), bits(NONE), bits(&[8, 9])
            )
        );
    }

    #[test]
    fn all_scripts_run_every_tick() {
        for script in [SCRIPT1, SCRIPT2, SCRIPT3] {
            let got = lines(script);
            assert_eq!(got.len(), 10);
            assert!(got.iter().all(|l| l.starts_with("tick=")));
        }
        assert_eq!(lines(SCRIPT4).len(), 12);
        assert_eq!(lines_locked(SCRIPT5, &["A"], |_| {}).len(), 8);
    }

    #[test]
    fn trigger_bits_is_sixty_characters_in_known_order() {
        let mut pack = crate::triggers::TriggersPack::new();
        pack.initialize();
        pack.current.set_key_bool("Hotbar10", true);
        let b = trigger_bits(&pack.current);
        assert_eq!(b.len(), 60);
        assert_eq!(b, bits(&[31]));
    }

    /// Writes the Rust dump of the three example scripts to `$TRS_INPUT_DUMP_DIR` (ignored by default; run with
    /// `-- --ignored write_rust_dumps`). The files feed `tools/input-check.py` with the vanilla probe's dump later.
    #[test]
    #[ignore]
    fn write_rust_dumps() {
        let dir = std::env::var("TRS_INPUT_DUMP_DIR").expect("set TRS_INPUT_DUMP_DIR");
        for (name, script) in [("script1", SCRIPT1), ("script2", SCRIPT2), ("script3", SCRIPT3), ("script4", SCRIPT4)] {
            let text = lines(script).join("\n") + "\n";
            std::fs::write(format!("{dir}/{name}.rust.dump"), text).unwrap();
        }
        // Script 5 twice (plan 71, 9a5, T1): the gameplay run and the UI run (UILinkPointNavigator.Available), both with A locked.
        let gameplay = lines_locked(SCRIPT5, &["A"], |_| {}).join("\n") + "\n";
        std::fs::write(format!("{dir}/script5_gameplay.rust.dump"), gameplay).unwrap();
        let ui = lines_locked(SCRIPT5, &["A"], |env| env.ui_link_available = true).join("\n") + "\n";
        std::fs::write(format!("{dir}/script5_ui.rust.dump"), ui).unwrap();
        // The control words of the same runs (plan 71, 9f1): one file per run, `tick=<n> words=0x<controls>,0x<requests>`.
        for (name, script) in [("script1", SCRIPT1), ("script2", SCRIPT2), ("script3", SCRIPT3), ("script4", SCRIPT4)] {
            let text = run_words_with(&parse_script(script).unwrap(), &[], false, |_| {}).unwrap().join("\n") + "\n";
            std::fs::write(format!("{dir}/{name}.words.rust.dump"), text).unwrap();
        }
        let g = run_words_with(&parse_script(SCRIPT5).unwrap(), &["A"], false, |_| {}).unwrap().join("\n") + "\n";
        std::fs::write(format!("{dir}/script5_gameplay.words.rust.dump"), g).unwrap();
        let u = run_words_with(&parse_script(SCRIPT5).unwrap(), &["A"], true, |env| env.ui_link_available = true).unwrap().join("\n") + "\n";
        std::fs::write(format!("{dir}/script5_ui.words.rust.dump"), u).unwrap();
    }

    #[test]
    fn unknown_key_name_is_an_error() {
        let t = parse_script(&format!("{SCRIPT_HEADER}\n0\t1\tNotAKey\t0\t0\t0\t00000\t0\t-\t0\t0\t0\t0\t0\t0\n")).unwrap();
        assert!(run_script(&t).is_err());
    }
}
