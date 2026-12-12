//! `NetworkText` (vanilla's `Terraria/Localization/NetworkText.cs`): a text that travels as a key or a format and is resolved
//! where it is shown. The three modes are literal, formattable (`string.Format`) and localisation key (`GetTextValue`).
//!
//! The substitutions are `NetworkText` objects in vanilla, so they are shown by their `ToString` and the format string of
//! an argument is ignored (only the alignment applies). `ToString` that throws turns the text into the empty literal, and
//! returns that empty text (vanilla's `SetToEmptyLiteral` runs before the return).
//!
//! The binary layout is `BinaryWriter`'s: a mode byte, the text as a length-prefixed UTF-8 string (7-bit length), and for the
//! non-literal modes a byte count of substitutions followed by each substitution.

use crate::format::{format_arg, string_format, Arg, FormatError};
use crate::manager::LanguageManager;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Literal = 0,
    Formattable = 1,
    LocalizationKey = 2,
}

/// A substitution given to a constructor: a `NetworkText` (kept as it is), or a plain object (its `ToString` becomes a literal).
#[derive(Debug, Clone, PartialEq)]
pub enum Sub {
    Nt(NetworkText),
    Obj(Arg),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkText {
    mode: Mode,
    text: String,
    subs: Vec<NetworkText>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetError(pub String);

impl From<FormatError> for NetError {
    fn from(e: FormatError) -> NetError {
        NetError(e.0)
    }
}

fn convert(subs: Vec<Sub>) -> Result<Vec<NetworkText>, NetError> {
    subs.into_iter()
        .map(|s| match s {
            Sub::Nt(n) => Ok(n),
            // A null argument's ToString throws in vanilla when the substitutions are converted.
            Sub::Obj(Arg::Null) => Err(NetError("null substitution".into())),
            Sub::Obj(a) => Ok(NetworkText::literal(&format_arg(&a, None)?)),
        })
        .collect()
}

impl NetworkText {
    /// `NetworkText.FromLiteral`.
    pub fn literal(text: &str) -> NetworkText {
        NetworkText { mode: Mode::Literal, text: text.to_string(), subs: Vec::new() }
    }

    /// `NetworkText.FromFormattable(text, substitutions)`.
    pub fn formattable(text: &str, subs: Vec<Sub>) -> Result<NetworkText, NetError> {
        Ok(NetworkText { mode: Mode::Formattable, text: text.to_string(), subs: convert(subs)? })
    }

    /// `NetworkText.FromKey(key, substitutions)`.
    pub fn key(key: &str, subs: Vec<Sub>) -> Result<NetworkText, NetError> {
        Ok(NetworkText { mode: Mode::LocalizationKey, text: key.to_string(), subs: convert(subs)? })
    }

    /// The substitutions (the nested texts, as they are now: a `ToString` may have emptied one).
    pub fn subs(&self) -> &[NetworkText] {
        &self.subs
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    fn set_empty_literal(&mut self) {
        self.mode = Mode::Literal;
        self.text = String::new();
        self.subs.clear();
    }

    /// `ToString()`. Mutates the text to the empty literal when the resolution fails (vanilla's catch block).
    pub fn to_display(&mut self, lang: &LanguageManager) -> String {
        let result = match self.mode {
            Mode::Literal => return self.text.clone(),
            Mode::Formattable | Mode::LocalizationKey => {
                let args: Vec<Arg> = self.subs.iter_mut().map(|s| Arg::Str(s.to_display(lang))).collect();
                if self.mode == Mode::Formattable {
                    string_format(&self.text, &args)
                } else {
                    lang.get_text_value_args(&self.text, &args)
                }
            }
        };
        match result {
            Ok(s) => s,
            Err(_) => {
                self.set_empty_literal();
                self.text.clone()
            }
        }
    }

    /// `Serialize(BinaryWriter)`.
    pub fn serialize(&self, out: &mut Vec<u8>) {
        out.push(self.mode as u8);
        write_string(out, &self.text);
        if self.mode != Mode::Literal {
            out.push(self.subs.len() as u8);
            for s in self.subs.iter().take(self.subs.len() & 0xFF) {
                s.serialize(out);
            }
        }
    }

    /// `Deserialize(BinaryReader)`.
    pub fn deserialize(r: &mut Reader<'_>) -> Result<NetworkText, NetError> {
        let mode = match r.byte()? {
            0 => Mode::Literal,
            1 => Mode::Formattable,
            2 => Mode::LocalizationKey,
            m => return Err(NetError(format!("mode {m}"))),
        };
        let text = r.string()?;
        let mut n = NetworkText { mode, text, subs: Vec::new() };
        if mode != Mode::Literal {
            let count = r.byte()? as usize;
            for _ in 0..count {
                n.subs.push(NetworkText::deserialize(r)?);
            }
        }
        Ok(n)
    }

    /// `DeserializeLiteral`: as `deserialize`, then a non-literal becomes the empty literal.
    pub fn deserialize_literal(r: &mut Reader<'_>) -> Result<NetworkText, NetError> {
        let mut n = NetworkText::deserialize(r)?;
        if n.mode != Mode::Literal {
            n.set_empty_literal();
        }
        Ok(n)
    }
}

fn write_string(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let mut len = bytes.len() as u32;
    loop {
        let mut b = (len & 0x7F) as u8;
        len >>= 7;
        if len != 0 {
            b |= 0x80;
        }
        out.push(b);
        if len == 0 {
            break;
        }
    }
    out.extend_from_slice(bytes);
}

/// A cursor over the bytes of a serialised text.
pub struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Reader<'a> {
        Reader { b, i: 0 }
    }

    fn byte(&mut self) -> Result<u8, NetError> {
        let v = *self.b.get(self.i).ok_or_else(|| NetError("end of data".into()))?;
        self.i += 1;
        Ok(v)
    }

    fn string(&mut self) -> Result<String, NetError> {
        let mut len: usize = 0;
        let mut shift = 0;
        loop {
            let b = self.byte()?;
            len |= ((b & 0x7F) as usize) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                break;
            }
        }
        let end = self.i.checked_add(len).ok_or_else(|| NetError("length".into()))?;
        let s = self.b.get(self.i..end).ok_or_else(|| NetError("end of data".into()))?;
        self.i = end;
        String::from_utf8(s.to_vec()).map_err(|_| NetError("utf-8".into()))
    }
}
