//! The part of .NET's `string.Format` that vanilla's localisation uses, with en-US culture: composite fields
//! `{index[,alignment][:format]}`, the escapes `{{` and `}}`, alignment (padding by UTF-16 units), the `N` format, and
//! custom numeric formats for integers (`{0:+0;-#}`: sections for positive, negative and zero, `0` and `#` digit
//! placeholders, `,` grouping, literal text). Anything else is an error, so an unsupported format is never guessed.
//!
//! A null argument formats as the empty string. A bool formats as `True` or `False`. A string ignores the format string.

/// An argument of a format call: the boxed values vanilla passes (`int`, `string`, `bool`, null). A `NetworkText` argument is
/// resolved to a string before the call (its `ToString`), so it arrives as [`Arg::Str`] (which ignores the format string,
/// as vanilla's NetworkText objects do).
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Null,
    Int(i32),
    Str(String),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormatError(pub String);

fn fe<T>(msg: &str) -> Result<T, FormatError> {
    Err(FormatError(msg.to_string()))
}

/// `string.Format(format, args)`.
pub fn string_format(format: &str, args: &[Arg]) -> Result<String, FormatError> {
    let chars: Vec<char> = format.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if chars.get(i + 1) == Some(&'{') {
                out.push('{');
                i += 2;
                continue;
            }
            i += 1;
            // index
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i == start {
                return fe("index expected");
            }
            let index: usize = chars[start..i].iter().collect::<String>().parse().map_err(|_| FormatError("index".into()))?;
            // alignment
            let mut align: i32 = 0;
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
            if chars.get(i) == Some(&',') {
                i += 1;
                while i < chars.len() && chars[i] == ' ' {
                    i += 1;
                }
                let neg = chars.get(i) == Some(&'-');
                if neg {
                    i += 1;
                }
                let s = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if i == s {
                    return fe("alignment expected");
                }
                let v: i32 = chars[s..i].iter().collect::<String>().parse().map_err(|_| FormatError("alignment".into()))?;
                align = if neg { -v } else { v };
                while i < chars.len() && chars[i] == ' ' {
                    i += 1;
                }
            }
            // format string
            let mut spec: Option<String> = None;
            if chars.get(i) == Some(&':') {
                i += 1;
                let s = i;
                while i < chars.len() && chars[i] != '}' {
                    i += 1;
                }
                spec = Some(chars[s..i].iter().collect());
            }
            if chars.get(i) != Some(&'}') {
                return fe("closing brace expected");
            }
            i += 1;
            let arg = args.get(index).ok_or_else(|| FormatError(format!("index {index} out of range")))?;
            let text = format_arg(arg, spec.as_deref())?;
            out.push_str(&pad(&text, align));
        } else if c == '}' {
            if chars.get(i + 1) == Some(&'}') {
                out.push('}');
                i += 2;
            } else {
                return fe("single '}' in format");
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}

fn pad(text: &str, align: i32) -> String {
    let width = align.unsigned_abs() as usize;
    let len: usize = text.encode_utf16().count();
    if len >= width {
        return text.to_string();
    }
    let fill = " ".repeat(width - len);
    if align > 0 {
        format!("{fill}{text}")
    } else {
        format!("{text}{fill}")
    }
}

/// `arg.ToString(format)` for the argument kinds above.
pub fn format_arg(arg: &Arg, spec: Option<&str>) -> Result<String, FormatError> {
    match arg {
        Arg::Null => Ok(String::new()),
        Arg::Str(s) => Ok(s.clone()),
        Arg::Bool(b) => Ok(if *b { "True".into() } else { "False".into() }),
        Arg::Int(n) => match spec {
            None | Some("") => Ok(n.to_string()),
            Some(sp) => format_int(*n, sp),
        },
    }
}

fn group(digits: &str) -> String {
    let bytes: Vec<char> = digits.chars().collect();
    let mut out = String::new();
    for (k, c) in bytes.iter().enumerate() {
        if k > 0 && (bytes.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(*c);
    }
    out
}

fn format_int(n: i32, spec: &str) -> Result<String, FormatError> {
    // Standard format "N<precision>" (en-US: grouping, '-' sign, precision default 2).
    let mut sp = spec.chars();
    if let Some(first) = sp.next() {
        if first == 'N' || first == 'n' {
            let rest: String = sp.collect();
            let prec: usize = if rest.is_empty() {
                2
            } else {
                rest.parse().map_err(|_| FormatError("N precision".into()))?
            };
            let mut s = group(&n.unsigned_abs().to_string());
            if prec > 0 {
                s.push('.');
                s.push_str(&"0".repeat(prec));
            }
            return Ok(if n < 0 { format!("-{s}") } else { s });
        }
    }
    // Custom numeric format: sections separated by ';'.
    let sections: Vec<&str> = spec.split(';').collect();
    if sections.len() > 3 {
        return fe("custom format sections");
    }
    let (section, mag, negative_sign) = if n > 0 {
        (sections[0], n.unsigned_abs(), false)
    } else if n < 0 {
        if sections.len() >= 2 {
            (sections[1], n.unsigned_abs(), false)
        } else {
            (sections[0], n.unsigned_abs(), true)
        }
    } else if sections.len() >= 3 {
        (sections[2], 0, false)
    } else {
        (sections[0], 0, false)
    };
    let body = format_section(section, mag)?;
    Ok(if negative_sign { format!("-{body}") } else { body })
}

/// One custom section for a non-negative magnitude. Literal characters are copied as they are; the digit run is made of
/// `0` (always written), `#` (written when non-zero), `,` (grouping) and at most one `.`.
fn format_section(section: &str, mag: u32) -> Result<String, FormatError> {
    let chars: Vec<char> = section.chars().collect();
    let is_digit_char = |c: char| matches!(c, '0' | '#' | ',' | '.');
    let start = chars.iter().position(|c| is_digit_char(*c));
    let (prefix, digit_run, suffix): (String, Vec<char>, String) = match start {
        None => (section.to_string(), Vec::new(), String::new()),
        Some(s) => {
            let mut e = s;
            while e < chars.len() && is_digit_char(chars[e]) {
                e += 1;
            }
            (chars[..s].iter().collect(), chars[s..e].to_vec(), chars[e..].iter().collect())
        }
    };
    for c in prefix.chars().chain(suffix.chars()) {
        if matches!(c, '%' | '‰' | 'E' | 'e' | '\\' | '"' | '\'') {
            return fe("unsupported custom format character");
        }
    }
    let dot = digit_run.iter().position(|c| *c == '.');
    let (int_part, frac_part): (Vec<char>, Vec<char>) = match dot {
        Some(d) => (digit_run[..d].to_vec(), digit_run[d + 1..].to_vec()),
        None => (digit_run.clone(), Vec::new()),
    };
    if frac_part.iter().any(|c| *c == '.' || *c == ',') {
        return fe("custom format decimal point");
    }
    let grouping = int_part.contains(&',');
    let min_int = int_part.iter().filter(|c| **c == '0').count();
    let mut int_digits = if mag == 0 && min_int == 0 { String::new() } else { mag.to_string() };
    if int_digits.len() < min_int {
        int_digits = format!("{}{}", "0".repeat(min_int - int_digits.len()), int_digits);
    }
    if grouping && !int_digits.is_empty() {
        int_digits = group(&int_digits);
    }
    let min_frac = frac_part.iter().filter(|c| **c == '0').count();
    let mut out = format!("{prefix}{int_digits}");
    if !frac_part.is_empty() && min_frac > 0 {
        out.push('.');
        out.push_str(&"0".repeat(min_frac));
    }
    out.push_str(&suffix);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composite_basics() {
        assert_eq!(string_format("a{{b}}{0}", &[Arg::Int(3)]).unwrap(), "a{b}3");
        assert_eq!(string_format("{0,5}|{1,-4}|", &[Arg::Int(3), Arg::Str("x".into())]).unwrap(), "    3|x   |");
        assert!(string_format("{2}", &[Arg::Int(3)]).is_err());
        assert!(string_format("{0", &[Arg::Int(3)]).is_err());
        assert!(string_format("}", &[]).is_err());
        assert!(string_format("{}", &[]).is_err());
    }

    #[test]
    fn custom_numeric() {
        assert_eq!(format_int(3, "+0;-#").unwrap(), "+3");
        assert_eq!(format_int(-7, "+0;-#").unwrap(), "-7");
        assert_eq!(format_int(0, "+0;-#").unwrap(), "+0");
        assert_eq!(format_int(1234, "N0").unwrap(), "1,234");
        assert_eq!(format_int(-1234, "N0").unwrap(), "-1,234");
    }
}
