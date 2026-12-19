//! `Terraria.IO.Preferences` (plan 71, 9a3a; `pristine/Terraria/IO/Preferences.cs` 1-235): the JSON file store that
//! holds `config.json` and `input profiles.json`, with a hand-written reader and writer (decision D12: no dependency).
//!
//! The writer reproduces what `JsonConvert.SerializeObject(data, Formatting.Indented)` (Newtonsoft.Json, default
//! settings) writes on Linux, so that a file written by vanilla is read and written back byte for byte:
//! - two spaces per level, `": "` after a key, `,` and LF line ends (`Environment.NewLine` is `\n` on Linux), no
//!   trailing newline, `{}` and `[]` for empty containers;
//! - strings escape only `"`, `\`, and control characters (`\n` `\r` `\t` `\b` `\f` short forms, other `\u00xx` in
//!   lower case); everything else (`'`, `<`, non-ASCII) is written as is (Newtonsoft's default escape handling);
//! - an integer is written as an integer; a `float` (C# `Single`) and a `double` use the "R" format (shortest round
//!   trip, `E` notation below 1E-5 and from 1E+15), and a value with no `.` or `E` gets `.0` appended.
//!
//! The reader keeps two number kinds, as Newtonsoft does: a literal with no fraction or exponent is an `Int` (C# `long`),
//! any other number is a `Float` (C# `double`). `PlayerInputProfile.Load` relies on that (`(int)(long)` and
//! `(float)(double)` casts).
//!
//! Not ported: the `OnLoad`, `OnSave` and `OnProcessText` events (no caller in the input layer uses them), the BSON
//! path (`useBson`; the input profile file is JSON), and `parseAllTypes` (`TypeNameHandling`). Locks are not needed:
//! the store is owned by one thread.

use crate::triggers::OrderedMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// One JSON value, as `Dictionary<string, object>` holds it in C#.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// A JSON integer literal (C# `long`).
    Int(i64),
    /// A JSON number with a fraction or an exponent (C# `double`).
    Float(f64),
    /// A C# `float`: written with the single-precision "R" format. Produced by the writers of the settings; the reader
    /// never produces it.
    Single(f32),
    Str(String),
    Array(Vec<Value>),
    Object(OrderedMap<Value>),
}

/// A JSON text that is not valid for the reader (Newtonsoft throws `JsonReaderException`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonError {
    /// The byte offset in the text.
    pub pos: usize,
    pub message: &'static str,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JSON error at byte {}: {}", self.pos, self.message)
    }
}

/// Nesting limit of the reader (a guard against stack overflow; vanilla files are three levels deep).
const MAX_DEPTH: usize = 128;

/// Parses one JSON text (a strict subset of what Newtonsoft accepts: no comments, no trailing commas).
pub fn read_json(text: &str) -> Result<Value, JsonError> {
    let mut p = Parser { src: text, pos: 0 };
    p.skip_ws();
    let v = p.value(0)?;
    p.skip_ws();
    if p.pos != p.src.len() {
        return Err(p.err("trailing text after the value"));
    }
    Ok(v)
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn err(&self, message: &'static str) -> JsonError {
        JsonError { pos: self.pos, message }
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.pos += 1;
        }
    }

    fn expect(&mut self, b: u8, message: &'static str) -> Result<(), JsonError> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(message))
        }
    }

    fn literal(&mut self, word: &str, v: Value) -> Result<Value, JsonError> {
        if self.src[self.pos..].starts_with(word) {
            self.pos += word.len();
            Ok(v)
        } else {
            Err(self.err("invalid literal"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, JsonError> {
        if depth > MAX_DEPTH {
            return Err(self.err("nesting too deep"));
        }
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => Ok(Value::Str(self.string()?)),
            Some(b't') => self.literal("true", Value::Bool(true)),
            Some(b'f') => self.literal("false", Value::Bool(false)),
            Some(b'n') => self.literal("null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(self.err("unexpected character")),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.expect(b'{', "expected '{'")?;
        let mut map: OrderedMap<Value> = OrderedMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("expected a property name"));
            }
            let key = self.string()?;
            self.skip_ws();
            self.expect(b':', "expected ':'")?;
            self.skip_ws();
            let v = self.value(depth + 1)?;
            // A repeated name keeps its first position and takes the last value.
            map.set(&key, v);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Object(map));
                }
                _ => return Err(self.err("expected ',' or '}'")),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.expect(b'[', "expected '['")?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            self.skip_ws();
            items.push(self.value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.err("expected ',' or ']'")),
            }
        }
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.expect(b'"', "expected '\"'")?;
        let mut out = String::new();
        loop {
            let c = match self.src[self.pos..].chars().next() {
                Some(c) => c,
                None => return Err(self.err("unterminated string")),
            };
            self.pos += c.len_utf8();
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let e = match self.src[self.pos..].chars().next() {
                        Some(e) => e,
                        None => return Err(self.err("unterminated escape")),
                    };
                    self.pos += e.len_utf8();
                    match e {
                        '"' | '\\' | '/' => out.push(e),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let hi = self.hex4()?;
                            let ch = if (0xD800..0xDC00).contains(&hi) && self.src[self.pos..].starts_with("\\u") {
                                self.pos += 2;
                                let lo = self.hex4()?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    char::from_u32(0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00))
                                } else {
                                    None
                                }
                            } else {
                                char::from_u32(hi)
                            };
                            // A lone surrogate is not a char: the reader keeps U+FFFD (the file text is UTF-8).
                            out.push(ch.unwrap_or('\u{FFFD}'));
                        }
                        _ => return Err(self.err("invalid escape")),
                    }
                }
                c if (c as u32) < 0x20 => return Err(self.err("control character in string")),
                c => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let digits = self.src.get(self.pos..self.pos + 4).ok_or_else(|| self.err("short \\u escape"))?;
        let v = u32::from_str_radix(digits, 16).map_err(|_| self.err("invalid \\u escape"))?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(self.err("invalid \\u escape"));
        }
        self.pos += 4;
        Ok(v)
    }

    fn number(&mut self) -> Result<Value, JsonError> {
        let start = self.pos;
        let b = self.src.as_bytes();
        let mut i = self.pos;
        if b.get(i) == Some(&b'-') {
            i += 1;
        }
        match b.get(i) {
            Some(b'0') => i += 1,
            Some(b'1'..=b'9') => {
                while matches!(b.get(i), Some(b'0'..=b'9')) {
                    i += 1;
                }
            }
            _ => return Err(self.err("invalid number")),
        }
        let mut is_float = false;
        if b.get(i) == Some(&b'.') {
            i += 1;
            if !matches!(b.get(i), Some(b'0'..=b'9')) {
                return Err(self.err("invalid number"));
            }
            while matches!(b.get(i), Some(b'0'..=b'9')) {
                i += 1;
            }
            is_float = true;
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            i += 1;
            if matches!(b.get(i), Some(b'+' | b'-')) {
                i += 1;
            }
            if !matches!(b.get(i), Some(b'0'..=b'9')) {
                return Err(self.err("invalid number"));
            }
            while matches!(b.get(i), Some(b'0'..=b'9')) {
                i += 1;
            }
            is_float = true;
        }
        self.pos = i;
        let text = &self.src[start..i];
        if !is_float {
            if let Ok(n) = text.parse::<i64>() {
                return Ok(Value::Int(n));
            }
        }
        text.parse::<f64>().map(Value::Float).map_err(|_| self.err("invalid number"))
    }
}

/// Writes one JSON value in vanilla's Newtonsoft layout (see the module comment).
pub fn write_json(v: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, v, 0);
    out
}

/// Writes a top-level object (the `Dictionary` that `Preferences` saves).
pub fn write_object(map: &OrderedMap<Value>) -> String {
    let mut out = String::new();
    write_map(&mut out, map, 0);
    out
}

fn push_indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_value(out: &mut String, v: &Value, depth: usize) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Float(f) => out.push_str(&format_double(*f)),
        Value::Single(f) => out.push_str(&format_single(*f)),
        Value::Str(s) => write_string(out, s),
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                push_indent(out, depth + 1);
                write_value(out, item, depth + 1);
            }
            out.push('\n');
            push_indent(out, depth);
            out.push(']');
        }
        Value::Object(map) => write_map(out, map, depth),
    }
}

fn write_map(out: &mut String, map: &OrderedMap<Value>, depth: usize) {
    if map.is_empty() {
        out.push_str("{}");
        return;
    }
    out.push_str("{\n");
    for (i, (key, value)) in map.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        push_indent(out, depth + 1);
        write_string(out, key);
        out.push_str(": ");
        write_value(out, value, depth + 1);
    }
    out.push('\n');
    push_indent(out, depth);
    out.push('}');
}

/// Newtonsoft's default string escaping: `"`, `\` and the control characters.
fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A C# `double` written by Newtonsoft: "R" format, then `.0` when there is no `.` or `E`.
pub fn format_double(v: f64) -> String {
    if !v.is_finite() {
        return non_finite(v);
    }
    net_r(&format!("{v:e}"))
}

/// A C# `float` written by Newtonsoft: "R" format of the single value, then `.0` when needed.
pub fn format_single(v: f32) -> String {
    if !v.is_finite() {
        return non_finite(v as f64);
    }
    net_r(&format!("{v:e}"))
}

fn non_finite(v: f64) -> String {
    // Newtonsoft writes these as bare tokens; they are not valid JSON and no vanilla value produces them.
    if v.is_nan() {
        "NaN".to_string()
    } else if v > 0.0 {
        "Infinity".to_string()
    } else {
        "-Infinity".to_string()
    }
}

/// Turns Rust's shortest scientific text (`-1.25e-5`) into .NET's "R" text: plain digits when the exponent is in
/// -4..=14, else `d.dddE+XX` with at least two exponent digits. Appends `.0` when the text has no `.` and no `E`.
fn net_r(sci: &str) -> String {
    let (neg, rest) = match sci.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, sci),
    };
    let (mantissa, exp_text) = rest.split_once('e').expect("Rust {:e} output has an exponent");
    let exp: i32 = exp_text.parse().expect("exponent is an integer");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let n = digits.len() as i32;
    let body = if !(-4..15).contains(&exp) {
        let mut s = digits[..1].to_string();
        if n > 1 {
            s.push('.');
            s.push_str(&digits[1..]);
        }
        let sign = if exp < 0 { '-' } else { '+' };
        s.push_str(&format!("E{sign}{:02}", exp.abs()));
        s
    } else if exp >= 0 {
        let int_len = exp + 1;
        let mut s = String::new();
        if n <= int_len {
            s.push_str(&digits);
            for _ in 0..(int_len - n) {
                s.push('0');
            }
        } else {
            s.push_str(&digits[..int_len as usize]);
            s.push('.');
            s.push_str(&digits[int_len as usize..]);
        }
        s
    } else {
        let mut s = String::from("0.");
        for _ in 0..(-exp - 1) {
            s.push('0');
        }
        s.push_str(&digits);
        s
    };
    let mut out = if neg { format!("-{body}") } else { body };
    if !out.contains('.') && !out.contains('E') {
        out.push_str(".0");
    }
    out
}

/// `Preferences`: a JSON object in a file, with the typed `Get` and the `Put`, `Save` and `Load` of vanilla.
#[derive(Debug)]
pub struct Preferences {
    path: PathBuf,
    data: OrderedMap<Value>,
    /// `AutoSave`: `put` saves the file after every change.
    pub auto_save: bool,
    /// `OnProcessText`: applied to the text before it is written (vanilla's `PrettyPrintProfiles` on the profile file).
    /// An error stops the save and `save` returns false, as the C# `catch` does.
    pub on_process_text: Option<fn(&mut String) -> Result<(), String>>,
}

impl Preferences {
    /// `new Preferences(path)`: an empty store; `load` reads the file.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Preferences { path: path.into(), data: OrderedMap::new(), auto_save: false, on_process_text: None }
    }

    /// The file this store reads and writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The whole object (for callers that copy it, such as the profile tests).
    pub fn data(&self) -> &OrderedMap<Value> {
        &self.data
    }

    /// `Load`: false when the file is missing, unreadable, or not a JSON object (the data is then unchanged). A JSON
    /// `null` is an empty object.
    pub fn load(&mut self) -> bool {
        if !self.path.exists() {
            return false;
        }
        let bytes = match fs::read(&self.path) {
            Ok(b) => b,
            Err(_) => return false,
        };
        // File.ReadAllText drops a UTF-8 byte order mark and replaces invalid bytes.
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        match read_json(text) {
            Ok(Value::Object(map)) => {
                self.data = map;
                true
            }
            Ok(Value::Null) => {
                self.data = OrderedMap::new();
                true
            }
            _ => false,
        }
    }

    /// `Save(canCreateFile)`: writes the object (creating the folder); false when the file is missing and may not be
    /// created, or when the write fails (vanilla prints the error; so does this, on stderr).
    pub fn save(&mut self, can_create_file: bool) -> bool {
        if !can_create_file && !self.path.exists() {
            return false;
        }
        if let Some(parent) = self.path.parent() {
            if let Err(e) = trs_saveguard::create_dir_all(parent) {
                eprintln!("Unable to write preferences to {}: {e}", self.path.display());
                return false;
            }
        }
        let mut text = write_object(&self.data);
        if let Some(process) = self.on_process_text {
            if let Err(e) = process(&mut text) {
                eprintln!("Unable to write preferences to {}: {e}", self.path.display());
                return false;
            }
        }
        if let Err(e) = trs_saveguard::write(&self.path, text) {
            eprintln!("Unable to write preferences to {}: {e}", self.path.display());
            return false;
        }
        true
    }

    /// `Clear`.
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// `Put`: sets the value; saves when `auto_save` is on.
    pub fn put(&mut self, name: &str, value: Value) {
        self.data.set(name, value);
        if self.auto_save {
            self.save(true);
        }
    }

    /// `Contains`.
    pub fn contains(&self, name: &str) -> bool {
        self.data.contains_key(name)
    }

    /// The stored value, if any (the non-generic part of `Get<T>`).
    pub fn value(&self, name: &str) -> Option<&Value> {
        self.data.get(name)
    }

    /// `Get<int>(name, default)`: a stored value converted as `Convert.ChangeType` does; the default when missing,
    /// not convertible, or out of range.
    pub fn get_i32(&self, name: &str, default: i32) -> i32 {
        match self.value(name) {
            Some(Value::Int(i)) => i32::try_from(*i).unwrap_or(default),
            // Convert.ToInt32(double): round half to even; out of range is an OverflowException, so the default.
            Some(Value::Float(f)) => to_i32_round_even(*f as f64).unwrap_or(default),
            Some(Value::Single(f)) => to_i32_round_even(*f as f64).unwrap_or(default),
            Some(Value::Bool(b)) => *b as i32,
            _ => default,
        }
    }

    /// `Get<float>(name, default)`.
    pub fn get_f32(&self, name: &str, default: f32) -> f32 {
        match self.value(name) {
            Some(Value::Single(f)) => *f,
            Some(Value::Float(f)) => *f as f32,
            Some(Value::Int(i)) => *i as f32,
            Some(Value::Bool(b)) => *b as u8 as f32,
            _ => default,
        }
    }

    /// `Get<bool>(name, default)`.
    pub fn get_bool(&self, name: &str, default: bool) -> bool {
        match self.value(name) {
            Some(Value::Bool(b)) => *b,
            Some(Value::Int(i)) => *i != 0,
            _ => default,
        }
    }

    /// `Get<string>(name, default)`: only a string value (other kinds give the default; vanilla would print
    /// the number or `True`/`False`, and no vanilla caller reads those).
    pub fn get_string(&self, name: &str, default: &str) -> String {
        match self.value(name) {
            Some(Value::Str(s)) => s.clone(),
            _ => default.to_string(),
        }
    }

    /// `GetAllKeys`: the names in order.
    pub fn get_all_keys(&self) -> Vec<String> {
        self.data.keys()
    }
}

/// `Convert.ToInt32(double)`: rounds half to even, and `None` when the value is NaN or out of the `int` range.
fn to_i32_round_even(f: f64) -> Option<i32> {
    if !f.is_finite() {
        return None;
    }
    let r = f.round_ties_even();
    if r >= -2147483648.0 && r <= 2147483647.0 {
        Some(r as i32)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of the same shape as vanilla's `input profiles.json` (five profiles keyed by made-up names, bindings only),
    /// written in vanilla's layout. Built by `tools/` from the real file's shape with synthetic key names.
    const FIXTURE: &str = include_str!("../fixtures/input_profiles_synthetic.json");

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("trs_input_prefs_{}_{}", std::process::id(), tag));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn fixture_round_trips_byte_for_byte() {
        let v = read_json(FIXTURE).expect("fixture parses");
        assert_eq!(write_json(&v), FIXTURE);
    }

    #[test]
    fn fixture_keeps_every_key_and_the_order() {
        let Value::Object(top) = read_json(FIXTURE).unwrap() else { panic!("top level is an object") };
        assert_eq!(
            top.keys(),
            vec!["Selected Profile", "Preset Alpha", "Preset Bravo", "Preset Charlie", "Preset Delta", "Preset Echo"]
        );
        for (name, profile) in top.iter().filter(|(k, _)| k.starts_with("Preset")) {
            let Value::Object(p) = profile else { panic!("{name} is an object") };
            assert_eq!(
                p.keys(),
                vec![
                    "Last Launched Version",
                    "Settings",
                    "Mouse And Keyboard",
                    "Gamepad",
                    "Mouse And Keyboard UI",
                    "Gamepad UI"
                ],
                "{name}"
            );
            let Value::Object(mk) = &p["Mouse And Keyboard"] else { panic!() };
            assert_eq!(mk.keys()[..3], ["MouseLeft", "MouseRight", "Up"], "{name}");
        }
    }

    #[test]
    fn number_kinds_and_their_text() {
        assert_eq!(read_json("0.0").unwrap(), Value::Float(0.0));
        assert_eq!(read_json("16").unwrap(), Value::Int(16));
        assert_eq!(read_json("-3").unwrap(), Value::Int(-3));
        assert_eq!(read_json("1E2").unwrap(), Value::Float(100.0));
        assert_eq!(write_json(&Value::Float(0.0)), "0.0");
        assert_eq!(write_json(&Value::Float(123.0)), "123.0");
        assert_eq!(write_json(&Value::Float(-0.0)), "-0.0");
        assert_eq!(write_json(&Value::Single(0.3)), "0.3");
        assert_eq!(write_json(&Value::Single(0.25)), "0.25");
        assert_eq!(write_json(&Value::Single(0.0)), "0.0");
        assert_eq!(write_json(&Value::Float(0.0001)), "0.0001");
        assert_eq!(write_json(&Value::Float(0.00001)), "1E-05");
        assert_eq!(write_json(&Value::Float(1.5e-7)), "1.5E-07");
        assert_eq!(write_json(&Value::Float(1e15)), "1E+15");
        assert_eq!(write_json(&Value::Float(123456789012345.0)), "123456789012345.0");
        assert_eq!(write_json(&Value::Float(1.25e20)), "1.25E+20");
        assert_eq!(write_json(&Value::Float(12.5)), "12.5");
        assert_eq!(write_json(&Value::Single(1e-5)), "1E-05");
    }

    #[test]
    fn strings_escape_like_newtonsoft() {
        let v = Value::Str("a\"b\\c\n\t\u{1}\u{8}\u{c}\r'<>&é".to_string());
        assert_eq!(write_json(&v), "\"a\\\"b\\\\c\\n\\t\\u0001\\b\\f\\r'<>&é\"");
        assert_eq!(read_json(&write_json(&v)).unwrap(), v);
        assert_eq!(read_json("\"\\u00e9\\ud83d\\ude00\\/\"").unwrap(), Value::Str("é😀/".to_string()));
        assert_eq!(write_json(&Value::Str("Redigit's Pick".into())), "\"Redigit's Pick\"");
    }

    #[test]
    fn empty_containers_and_nesting_layout() {
        assert_eq!(write_json(&Value::Array(vec![])), "[]");
        assert_eq!(write_json(&Value::Object(OrderedMap::new())), "{}");
        let v = read_json("{\"a\":[\"x\",\"y\"],\"b\":{}}").unwrap();
        assert_eq!(write_json(&v), "{\n  \"a\": [\n    \"x\",\n    \"y\"\n  ],\n  \"b\": {}\n}");
    }

    #[test]
    fn reader_rejects_malformed_text() {
        for bad in ["", "{", "{\"a\" 1}", "[1,]", "{\"a\":1,}", "01", "1.", "\"abc", "{} x", "nul", "\"\u{1}\""] {
            assert!(read_json(bad).is_err(), "{bad:?} must not parse");
        }
    }

    #[test]
    fn repeated_name_keeps_first_position_and_last_value() {
        let v = read_json("{\"a\":1,\"b\":2,\"a\":3}").unwrap();
        assert_eq!(write_json(&v), "{\n  \"a\": 3,\n  \"b\": 2\n}");
    }

    #[test]
    fn preferences_load_save_round_trip_of_the_fixture() {
        let dir = temp_dir("fixture");
        let src = dir.join("input profiles.json");
        fs::write(&src, FIXTURE).unwrap();
        let mut p = Preferences::new(&src);
        assert!(p.load());
        assert_eq!(p.get_all_keys()[0], "Selected Profile");
        assert_eq!(p.get_string("Selected Profile", ""), "Preset Charlie");
        let out = dir.join("copy").join("out.json");
        let mut q = Preferences::new(&out);
        q.data = p.data().clone();
        assert!(q.save(true));
        assert_eq!(fs::read_to_string(&out).unwrap(), FIXTURE);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_failures_return_false_and_keep_the_data() {
        let dir = temp_dir("failures");
        let mut p = Preferences::new(dir.join("missing.json"));
        assert!(!p.load());
        assert!(!p.save(false));
        fs::write(dir.join("bad.json"), "{\"a\":").unwrap();
        let mut q = Preferences::new(dir.join("bad.json"));
        q.put("keep", Value::Int(1));
        assert!(!q.load());
        assert!(q.contains("keep"));
        fs::write(dir.join("list.json"), "[1]").unwrap();
        let mut r = Preferences::new(dir.join("list.json"));
        assert!(!r.load(), "a top-level array is not a settings object");
        fs::write(dir.join("null.json"), "null").unwrap();
        let mut s = Preferences::new(dir.join("null.json"));
        s.put("x", Value::Int(1));
        assert!(s.load());
        assert!(!s.contains("x"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn put_with_auto_save_writes_the_file_and_typed_get_converts() {
        let dir = temp_dir("autosave");
        let path = dir.join("config.json");
        let mut p = Preferences::new(&path);
        p.auto_save = true;
        p.put("Width", Value::Int(1280));
        p.put("Scale", Value::Float(1.5));
        p.put("Name", Value::Str("x".into()));
        p.put("Flag", Value::Bool(true));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\n  \"Width\": 1280,\n  \"Scale\": 1.5,\n  \"Name\": \"x\",\n  \"Flag\": true\n}");
        let mut q = Preferences::new(&path);
        assert!(q.load());
        assert_eq!(q.get_i32("Width", 0), 1280);
        assert_eq!(q.get_i32("Scale", 0), 2, "1.5 rounds half to even to 2");
        assert_eq!(q.get_i32("Name", 7), 7);
        assert_eq!(q.get_i32("Missing", 9), 9);
        assert_eq!(q.get_f32("Width", 0.0), 1280.0);
        assert!(q.get_bool("Flag", false));
        assert_eq!(q.get_string("Name", ""), "x");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn to_i32_round_even_checks_range() {
        assert_eq!(to_i32_round_even(2.5), Some(2));
        assert_eq!(to_i32_round_even(3.5), Some(4));
        assert_eq!(to_i32_round_even(-0.4), Some(0));
        assert_eq!(to_i32_round_even(2147483648.0), None);
        assert_eq!(to_i32_round_even(f64::NAN), None);
    }

    /// Round trip of a COPY of the user's real `input profiles.json`. Skipped when the file is absent. The original is
    /// only read; the copy lives in a temporary folder that is removed.
    #[test]
    fn copy_of_the_real_input_profiles_round_trips() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let real = PathBuf::from(home).join(".local/share/Terraria/input profiles.json");
        if !real.is_file() {
            eprintln!("skipped: no input profiles.json at {}", real.display());
            return;
        }
        let dir = temp_dir("real");
        let copy = dir.join("input profiles.json");
        fs::copy(&real, &copy).unwrap();
        let original = fs::read_to_string(&copy).unwrap();
        let mut p = Preferences::new(&copy);
        assert!(p.load(), "the copy loads");
        assert!(p.save(true), "the copy saves");
        let written = fs::read_to_string(&copy).unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(written, original, "a vanilla-written file is written back byte for byte");
    }
}
