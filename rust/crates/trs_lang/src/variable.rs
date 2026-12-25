//! `VariableText`: vanilla's named placeholders and conditions (`Terraria/Localization/VariableText.cs`).
//!
//! The pattern is `{name}`, `{?name}`, `{?!name}` where `name` starts with a letter and continues with word characters or
//! dots (vanilla's regex `\{(\?!?)?([a-zA-Z][\w\.]*)\}`). A condition is removed from the text and must hold (`?`: the
//! lookup is `true`; `?!`: it is `false`). A variable is replaced by a positional index in the order of first appearance,
//! and formatted by the .NET format of the text that remains. Any other brace is left for `string.Format`.

use crate::format::{string_format, Arg, FormatError};

#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    pub required: bool,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariableText {
    original: String,
    format: String,
    conditions: Vec<Condition>,
    variables: Vec<String>,
}

/// The lookup vanilla gives a `VariableText`: a property of the object, or a global substitution. `None` is a missing name.
pub trait Lookup {
    fn lookup(&self, name: &str) -> Option<Arg>;
}

impl<F: Fn(&str) -> Option<Arg>> Lookup for F {
    fn lookup(&self, name: &str) -> Option<Arg> {
        self(name)
    }
}

/// A match of the pattern: the condition marker (`""`, `"?"` or `"?!"`), the name, and the byte range of the whole match.
struct Hit {
    marker: String,
    name: String,
    start: usize,
    end: usize,
}

fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// All matches of `\{(\?!?)?([a-zA-Z][\w\.]*)\}` from left to right, as the .NET regex scan reports them.
fn scan(s: &str) -> Vec<Hit> {
    let b: Vec<(usize, char)> = s.char_indices().collect();
    let mut hits = Vec::new();
    let mut k = 0;
    while k < b.len() {
        if b[k].1 != '{' {
            k += 1;
            continue;
        }
        let mut j = k + 1;
        let mut marker = String::new();
        if j < b.len() && b[j].1 == '?' {
            marker.push('?');
            j += 1;
            if j < b.len() && b[j].1 == '!' {
                marker.push('!');
                j += 1;
            }
        }
        // The optional group is greedy but backtracks: "{?!x}" with "?!" failing would try "?" and then "!" (not a letter).
        let name_start = j;
        if j < b.len() && b[j].1.is_ascii_alphabetic() {
            j += 1;
            while j < b.len() && (is_word(b[j].1) || b[j].1 == '.') {
                j += 1;
            }
            if j < b.len() && b[j].1 == '}' {
                let start = b[k].0;
                let end = if j + 1 < b.len() { b[j + 1].0 } else { s.len() };
                let name: String = b[name_start..j].iter().map(|(_, c)| *c).collect();
                hits.push(Hit { marker, name, start, end });
                k = j + 1;
                continue;
            }
        }
        k += 1;
    }
    hits
}

impl VariableText {
    /// `VariableText.TryCreate`: `None` when the text has no pattern (it is then a plain value).
    pub fn try_create(s: &str) -> Option<VariableText> {
        let hits = scan(s);
        if hits.is_empty() {
            return None;
        }
        let mut variables: Vec<String> = Vec::new();
        let mut conditions: Vec<Condition> = Vec::new();
        let mut format = String::new();
        let mut last = 0;
        for h in &hits {
            format.push_str(&s[last..h.start]);
            last = h.end;
            if !h.marker.is_empty() {
                conditions.push(Condition { required: h.marker == "?", name: h.name.clone() });
            } else {
                let idx = match variables.iter().position(|v| *v == h.name) {
                    Some(p) => p,
                    None => {
                        variables.push(h.name.clone());
                        variables.len() - 1
                    }
                };
                format.push_str(&format!("{{{idx}}}"));
            }
        }
        format.push_str(&s[last..]);
        Some(VariableText { original: s.to_string(), format, conditions, variables })
    }

    /// The text as it was given (vanilla's `ToString`).
    pub fn original(&self) -> &str {
        &self.original
    }

    fn check(&self, lookup: &dyn Lookup) -> Option<Vec<Arg>> {
        for c in &self.conditions {
            let v = match lookup.lookup(&c.name) {
                Some(Arg::Bool(b)) => b,
                _ => false,
            };
            if v != c.required {
                return None;
            }
        }
        let mut args = Vec::with_capacity(self.variables.len());
        for name in &self.variables {
            args.push(lookup.lookup(name).filter(|a| !matches!(a, Arg::Null))?);
        }
        Some(args)
    }

    /// `ConditionsMet`: the conditions hold and every variable is found.
    pub fn conditions_met(&self, lookup: &dyn Lookup) -> bool {
        self.check(lookup).is_some()
    }

    /// `TryFormat`: `Ok(None)` when a condition or a variable is missing, `Ok(Some(text))` when formatted, `Err` when the
    /// remaining format is invalid (vanilla throws there).
    pub fn try_format(&self, lookup: &dyn Lookup) -> Result<Option<String>, FormatError> {
        match self.check(lookup) {
            None => Ok(None),
            Some(args) => string_format(&self.format, &args).map(Some),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_patterns() {
        let v = VariableText::try_create("{?Day}Hi {Name}, {0} {?!Night}x {a.b}").unwrap();
        assert_eq!(v.format, "Hi {0}, {0} x {1}");
        assert_eq!(v.conditions, vec![Condition { required: true, name: "Day".into() }, Condition { required: false, name: "Night".into() }]);
        assert_eq!(v.variables, vec!["Name".to_string(), "a.b".to_string()]);
    }

    #[test]
    fn plain_is_none() {
        assert!(VariableText::try_create("{0} only positional").is_none());
        assert!(VariableText::try_create("no braces").is_none());
    }
}
