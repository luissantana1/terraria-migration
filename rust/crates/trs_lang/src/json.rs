//! A tolerant JSON reader for vanilla's localisation files. Vanilla reads them with Newtonsoft.Json, which accepts comments,
//! trailing commas and duplicate property names (the last value wins; the first position is kept, as `Dictionary` does).
//! Strict JSON parsers reject the shipped files (they have trailing commas), so this is the reader the tables use.

/// A parsed JSON value. Only what the tables use: strings, objects and "anything else" (numbers, booleans, null, arrays),
/// which the table loader rejects as vanilla's `Dictionary<string, string>` deserialisation does.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Str(String),
    /// Object members in document order, duplicates folded in place (the last value wins).
    Obj(Vec<(String, Json)>),
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JsonError(pub String);

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn err<T>(&self, what: &str) -> Result<T, JsonError> {
        Err(JsonError(format!("{what} at byte {}", self.i)))
    }

    /// Skips white space and comments (`//` to the end of the line, `/* */`).
    fn skip_ws(&mut self) -> Result<(), JsonError> {
        loop {
            while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
                self.i += 1;
            }
            if self.b[self.i..].starts_with(b"//") {
                while self.i < self.b.len() && self.b[self.i] != b'\n' {
                    self.i += 1;
                }
            } else if self.b[self.i..].starts_with(b"/*") {
                match find(&self.b[self.i + 2..], b"*/") {
                    Some(p) => self.i += 2 + p + 2,
                    None => return self.err("unterminated comment"),
                }
            } else {
                return Ok(());
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn value(&mut self) -> Result<Json, JsonError> {
        self.skip_ws()?;
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b'[') => self.skip_array(),
            Some(b't') | Some(b'f') | Some(b'n') | Some(b'-') | Some(b'0'..=b'9') => {
                // A scalar other than a string: consume its token (the loader rejects it).
                while self.i < self.b.len() && !matches!(self.b[self.i], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                    self.i += 1;
                }
                Ok(Json::Other)
            }
            _ => self.err("value expected"),
        }
    }

    fn skip_array(&mut self) -> Result<Json, JsonError> {
        self.i += 1;
        let mut depth = 1;
        while depth > 0 {
            match self.peek() {
                None => return self.err("unterminated array"),
                Some(b'"') => {
                    self.string()?;
                }
                Some(b'[') => {
                    depth += 1;
                    self.i += 1;
                }
                Some(b']') => {
                    depth -= 1;
                    self.i += 1;
                }
                _ => self.i += 1,
            }
        }
        Ok(Json::Other)
    }

    fn object(&mut self) -> Result<Json, JsonError> {
        self.i += 1; // {
        let mut members: Vec<(String, Json)> = Vec::new();
        loop {
            self.skip_ws()?;
            match self.peek() {
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Json::Obj(members));
                }
                Some(b'"') => {}
                _ => return self.err("property name expected"),
            }
            let name = self.string()?;
            self.skip_ws()?;
            if self.peek() != Some(b':') {
                return self.err("':' expected");
            }
            self.i += 1;
            let v = self.value()?;
            match members.iter().position(|(k, _)| *k == name) {
                Some(p) => members[p].1 = v,
                None => members.push((name, v)),
            }
            self.skip_ws()?;
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                }
                Some(b'}') => {}
                _ => return self.err("',' or '}' expected"),
            }
        }
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.i += 1; // opening quote
        let mut out: Vec<u16> = Vec::new();
        loop {
            let c = match self.peek() {
                None => return self.err("unterminated string"),
                Some(c) => c,
            };
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = match self.peek() {
                        None => return self.err("unterminated escape"),
                        Some(e) => e,
                    };
                    self.i += 1;
                    match e {
                        b'"' => out.push(b'"' as u16),
                        b'\\' => out.push(b'\\' as u16),
                        b'/' => out.push(b'/' as u16),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(10),
                        b'r' => out.push(13),
                        b't' => out.push(9),
                        b'u' => {
                            let hex = self.b.get(self.i..self.i + 4).ok_or_else(|| JsonError("short \\u escape".into()))?;
                            let s = std::str::from_utf8(hex).map_err(|_| JsonError("bad \\u escape".into()))?;
                            let v = u16::from_str_radix(s, 16).map_err(|_| JsonError("bad \\u escape".into()))?;
                            out.push(v);
                            self.i += 4;
                        }
                        _ => return self.err("unknown escape"),
                    }
                }
                _ => {
                    // Raw UTF-8 bytes: copy the whole sequence as UTF-16 units.
                    let start = self.i - 1;
                    let len = utf8_len(c);
                    let end = (start + len).min(self.b.len());
                    let s = std::str::from_utf8(&self.b[start..end]).map_err(|_| JsonError("invalid UTF-8".into()))?;
                    out.extend(s.encode_utf16());
                    self.i = end;
                }
            }
        }
        String::from_utf16(&out).map_err(|_| JsonError("lone surrogate".into()))
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Parses a whole document. A UTF-8 byte order mark is skipped (the loader reads the text as a stream does).
pub fn parse(text: &str) -> Result<Json, JsonError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut r = Reader { b: text.as_bytes(), i: 0 };
    let v = r.value()?;
    r.skip_ws()?;
    if r.i != r.b.len() {
        return r.err("trailing text");
    }
    Ok(v)
}
