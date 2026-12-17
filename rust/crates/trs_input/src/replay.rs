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
    let mut pad_buttons = t.pad_buttons.clone();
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

fn floats_field(values: &[f32]) -> String {
    values.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(",")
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
            "tick=1 focus=0 keys=- mouse=401,300 wheel=-120 buttons=00000 pad=1 padbuttons=A,Y sticks=0.500,-0.250,0.000,1.000 triggers=0.500,0.000"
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
