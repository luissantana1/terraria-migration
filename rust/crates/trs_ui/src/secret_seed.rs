//! The secret seeds and the world seed options (`WorldGen.SecretSeed`, `WorldGenerationOptions`, `WorldFileData.TranslateSeed`,
//! `WorldFileData.TryApplyingCopiedSeed`), the client's side of decision 2 (plan 72, 10a.8 follow-up).
//!
//! The tables are generated (`secret_seed_tables.rs`, `tools/gen-secret-seeds.py --check`). `Secrets.ToSecret` is the
//! BCrypt-based hash of `Utilities/Secrets.cs`, with `BCrypt.Net.BCrypt.CryptRaw` (`pristine/BCrypt/Net/BCrypt.cs`, MIT) ported
//! here: the cost is 4 and the salt is fixed. A typed seed is unlocked when `ToSecret(normalised)` equals a table code, so the
//! check is stateless (vanilla's `_plaintext` cache returns the same answer, because a cached plain text hashes to its code).
//!
//! `TranslateSeed` of a non-number is `Crc32.Calculate(text)` (ReLogic, not in the pristine tree): the client uses the standard
//! CRC-32 of the UTF-8 bytes, checked against the vanilla value in the tests (`scratch-repro/secret-probe`, the C# oracle).
//!
//! Nothing here writes: the host's world settings and the option flags come back as values ([`CopiedSeedParse`]) and the
//! creation screen queues its out events.

use crate::secret_seed_tables::{BF_CIPHERTEXT, BF_P_ORIG, BF_S_ORIG, SECRET_SEEDS, WORLD_SEED_OPTIONS};

/// `Secrets._salt`: `Convert.FromBase64String("fT2JQQzNMJl2NRoMbo9RjA==")`.
const SALT: [u8; 16] = [0x7d, 0x3d, 0x89, 0x41, 0x0c, 0xcd, 0x30, 0x99, 0x76, 0x35, 0x1a, 0x0c, 0x6e, 0x8f, 0x51, 0x8c];
/// `MAX_USER_SEED_TEXT_LENGTH` (`WorldFileData.cs` 19).
pub const MAX_USER_SEED_TEXT_LENGTH: usize = 40;

/// The Blowfish state of one `CryptRaw` call.
struct Blowfish {
    p: [u32; 18],
    s: [u32; 1024],
}

impl Blowfish {
    fn new() -> Self {
        Blowfish { p: BF_P_ORIG, s: BF_S_ORIG }
    }

    /// `Encipher(blockArray, offset)`: one 64-bit block, in place.
    fn encipher(&self, block: &mut [u32; 2]) {
        let s = &self.s;
        let p = &self.p;
        let mut l = block[0];
        let mut r = block[1];
        l ^= p[0];
        let f = |x: u32| -> u32 {
            let mut t = s[(x >> 24) as usize & 0xff];
            t = t.wrapping_add(s[0x100 | ((x >> 16) as usize & 0xff)]);
            t ^= s[0x200 | ((x >> 8) as usize & 0xff)];
            t.wrapping_add(s[0x300 | (x as usize & 0xff)])
        };
        let mut n = 0usize;
        while n <= 14 {
            n += 1;
            r ^= f(l) ^ p[n];
            n += 1;
            l ^= f(r) ^ p[n];
        }
        block[0] = r ^ p[17];
        block[1] = l;
    }

    /// `StreamToWord`: four bytes, big endian, the data read cyclically.
    fn stream_to_word(data: &[u8], offset: &mut usize) -> u32 {
        let mut w = 0u32;
        for _ in 0..4 {
            w = (w << 8) | u32::from(data[*offset]);
            *offset = (*offset + 1) % data.len();
        }
        w
    }

    /// `Key(keyBytes)`.
    fn key(&mut self, key: &[u8]) {
        let mut offset = 0usize;
        let mut block = [0u32; 2];
        for i in 0..18 {
            self.p[i] ^= Self::stream_to_word(key, &mut offset);
        }
        for i in (0..18).step_by(2) {
            self.encipher(&mut block);
            self.p[i] = block[0];
            self.p[i + 1] = block[1];
        }
        for i in (0..1024).step_by(2) {
            self.encipher(&mut block);
            self.s[i] = block[0];
            self.s[i + 1] = block[1];
        }
    }

    /// `EKSKey(saltBytes, inputBytes)`.
    fn eks_key(&mut self, salt: &[u8], input: &[u8]) {
        let mut offset = 0usize;
        let mut offset2 = 0usize;
        let mut block = [0u32; 2];
        for i in 0..18 {
            self.p[i] ^= Self::stream_to_word(input, &mut offset);
        }
        for i in (0..18).step_by(2) {
            block[0] ^= Self::stream_to_word(salt, &mut offset2);
            block[1] ^= Self::stream_to_word(salt, &mut offset2);
            self.encipher(&mut block);
            self.p[i] = block[0];
            self.p[i + 1] = block[1];
        }
        for i in (0..1024).step_by(2) {
            block[0] ^= Self::stream_to_word(salt, &mut offset2);
            block[1] ^= Self::stream_to_word(salt, &mut offset2);
            self.encipher(&mut block);
            self.s[i] = block[0];
            self.s[i + 1] = block[1];
        }
    }
}

/// `BCrypt.Net.BCrypt.CryptRaw(inputBytes, saltBytes, workFactor)`: 24 bytes out.
pub fn crypt_raw(input: &[u8], salt: &[u8; 16], work_factor: u32) -> [u8; 24] {
    let mut state = Blowfish::new();
    let mut words = BF_CIPHERTEXT;
    state.eks_key(salt, input);
    for _ in 0..(1u32 << work_factor) {
        state.key(input);
        state.key(salt);
    }
    for _ in 0..64 {
        for j in 0..3 {
            let mut block = [words[j * 2], words[j * 2 + 1]];
            state.encipher(&mut block);
            words[j * 2] = block[0];
            words[j * 2 + 1] = block[1];
        }
    }
    let mut out = [0u8; 24];
    for (i, w) in words.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `Convert.ToBase64String` (with the `=` padding).
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

/// `Secrets.ToSecret(plainInput)` (`Utilities/Secrets.cs`): the hash of a normalised seed text.
pub fn to_secret(plain: &str) -> String {
    let mut bytes = crypt_raw(plain.as_bytes(), &SALT, 4).to_vec();
    for i in 0..1000 {
        let n = i % bytes.len();
        let m = bytes[n] as usize % bytes.len();
        bytes.swap(n, m);
    }
    let bytes = crypt_raw(&bytes, &SALT, 4);
    base64(&bytes)
}

/// `Regex.Replace(text.ToLower(), "[^a-z0-9]+", "")`.
pub fn normalise(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// `Regex.Replace(input, "[^a-zA-Z0-9 ]+", "")`: the text the player typed, as it is shown.
pub fn text_that_was_used_to_unlock(input: &str) -> String {
    input.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').collect()
}

/// `WorldGen.SecretSeed.CheckInputForSecretSeed(worldSeed, out seed)`: the index of the seed in `SECRET_SEEDS` (the order of
/// `AllSecretSeeds`) and the unlock text, or `None`.
pub fn check_input_for_secret_seed(input: &str) -> Option<(usize, String)> {
    if input.trim().is_empty() {
        return None;
    }
    let normal = normalise(input);
    if normal.is_empty() {
        return None;
    }
    let code = to_secret(&normal);
    let index = SECRET_SEEDS.iter().position(|s| s.code == code)?;
    Some((index, text_that_was_used_to_unlock(input)))
}

/// `WorldFileData.TranslateSeed(seedText)`: the number, `|int.MinValue|` capped at `int.MaxValue`, or the CRC-32 of the text.
pub fn translate_seed(text: &str) -> i32 {
    match text.trim().parse::<i32>() {
        Ok(v) if v == i32::MIN => i32::MAX,
        Ok(v) => v.abs(),
        Err(_) => crc32(text.as_bytes()) as i32,
    }
}

/// The standard CRC-32 (IEEE, reflected, as ReLogic's `Crc32`).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// `WorldGenerationOptions.GetOptionFromSeedText(processedSeed)`: the index in `WORLD_SEED_OPTIONS`, or `None`. The option
/// list is walked in order; within an option the values come before the names.
pub fn option_from_seed_text(processed: &str) -> Option<usize> {
    let num = translate_seed(processed);
    let text = normalise(processed);
    for (i, opt) in WORLD_SEED_OPTIONS.iter().enumerate() {
        if opt.special_values.contains(&num) || opt.special_names.iter().any(|n| *n == text) {
            return Some(i);
        }
    }
    None
}

/// The result of `WorldFileData.TryApplyingCopiedSeed` that the creation screen needs: the caller's values (the ids the
/// screen keeps: size `value-1`, difficulty `value2-1`, evil `value3`), the option mask (`EnableSeedOptions`) and the secret
/// seeds the copied text unlocks, in the order typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopiedSeedParse {
    pub size_id: i32,
    pub difficulty_id: i32,
    pub evil_id: i32,
    pub option_mask: i32,
    /// `processedSeed` after the secret seeds were taken off the front.
    pub processed_seed: String,
    /// The typed texts of the secret seeds (`secretSeedTexts`).
    pub secret_seed_texts: Vec<String>,
    /// `SECRET_SEEDS` indices of those seeds.
    pub secret_seed_indices: Vec<usize>,
}

/// Takes `N.` off the front of the text: the number before the first `.`, when it parses (`TryParseSeedOptionValue`).
fn take_option_value(text: &mut String) -> Option<i32> {
    let dot = text.find('.')?;
    let value = text[..dot].parse::<i32>().ok()?;
    *text = text[dot + 1..].to_string();
    Some(value)
}

/// `WorldFileData.TryApplyingCopiedSeed(input)` (the parse only; the caller applies the values).
pub fn try_parse_copied_seed(input: &str) -> Option<CopiedSeedParse> {
    if input.trim().is_empty() {
        return None;
    }
    let mut processed = input.to_string();
    let v1 = take_option_value(&mut processed)?;
    let v2 = take_option_value(&mut processed)?;
    let v3 = take_option_value(&mut processed)?;
    if !(1..=3).contains(&v1) || !(1..=4).contains(&v2) || !(1..=2).contains(&v3) {
        return None;
    }
    let v4 = take_option_value(&mut processed).unwrap_or(0);
    let mut secret_seed_texts = Vec::new();
    let mut secret_seed_indices = Vec::new();
    while let Some(bar) = processed.find('|') {
        let text = processed[..bar].to_string();
        let Some((index, _)) = check_input_for_secret_seed(&text) else { break };
        secret_seed_texts.push(text);
        secret_seed_indices.push(index);
        processed = processed[bar + 1..].to_string();
    }
    if processed.chars().count() > MAX_USER_SEED_TEXT_LENGTH {
        return None;
    }
    Some(CopiedSeedParse {
        size_id: v1 - 1,
        difficulty_id: v2 - 1,
        evil_id: v3,
        option_mask: v4,
        processed_seed: processed,
        secret_seed_texts,
        secret_seed_indices,
    })
}

/// The [`WorldSeedHost`] of the client: the tables above, with the enabled secret seeds (`WorldGen.SecretSeed.Enabled`) as the
/// client keeps them (`enabled` holds `SECRET_SEEDS` indices; the creation screen's out events change it).
pub struct TableSeedHost<'a> {
    pub enabled: &'a [usize],
}

impl crate::world_creation::WorldSeedHost for TableSeedHost<'_> {
    fn try_apply_copied_seed(&mut self, text: &str) -> Option<crate::world_creation::CopiedSeed> {
        let p = try_parse_copied_seed(text)?;
        Some(crate::world_creation::CopiedSeed {
            processed_seed: p.processed_seed,
            secret_seed_texts: p.secret_seed_texts,
            size_id: p.size_id,
            difficulty_id: p.difficulty_id,
            evil_id: p.evil_id,
            option_mask: p.option_mask,
        })
    }

    fn has_option_for_seed_text(&mut self, text: &str) -> bool {
        option_from_seed_text(text).is_some()
    }

    fn check_secret_seed(&mut self, text: &str) -> Option<crate::world_creation::SecretSeedInfo> {
        let (index, _) = check_input_for_secret_seed(text)?;
        Some(crate::world_creation::SecretSeedInfo { id: index as i32, enabled: self.enabled.contains(&index) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The C# oracle (`scratch-repro/secret-probe`, `Secrets.ToSecret` from `pristine/Terraria/Utilities/Secrets.cs` on the
    /// vendored BCrypt): `ToSecret("theconstant")` and the other plain texts were printed by that probe.
    #[test]
    fn to_secret_matches_the_csharp_oracle() {
        assert_eq!(to_secret("theconstant"), "t17rWUyJI0HfDkGzXl9gQoYg2DCkH1Sw");
        assert_eq!(to_secret("hello"), "LkJEEvS0aHVR5VSQbxNe1EGTvQ0LLigR");
        assert_eq!(to_secret("dontdigup"), "/Ko0mrvO3qAfSwFXCeqHjBALKsuHpeBg");
    }

    /// `Crc32.Calculate` values from the same oracle (signed, as the C# int): "Hello" is the standard CRC-32 0xF7D18982.
    #[test]
    fn crc_matches_the_oracle_and_the_standard() {
        assert_eq!(crc32(b"Hello") as i32, -137262718);
        assert_eq!(translate_seed("Hello"), -137262718);
        assert_eq!(crc32(b"the constant") as i32, -1376170817);
        assert_eq!(crc32(b"theconstant") as i32, 1609570883);
        assert_eq!(crc32(b"dontdigup") as i32, -1069660592);
    }

    #[test]
    fn translate_seed_of_numbers_is_the_absolute_value_and_min_is_capped() {
        assert_eq!(translate_seed("5162020"), 5162020);
        assert_eq!(translate_seed("-5162020"), 5162020);
        assert_eq!(translate_seed("-2147483648"), i32::MAX);
    }

    #[test]
    fn plain_option_names_and_values_select_the_option() {
        // `WorldSeedOption_DontStarve` is `constant` / `theconstant`; `Drunk` is the value 5162020.
        let dont_starve = WORLD_SEED_OPTIONS.iter().position(|o| o.class == "WorldSeedOption_DontStarve").unwrap();
        let drunk = WORLD_SEED_OPTIONS.iter().position(|o| o.class == "WorldSeedOption_Drunk").unwrap();
        assert_eq!(option_from_seed_text("The-Constant"), Some(dont_starve));
        assert_eq!(option_from_seed_text("5162020"), Some(drunk));
        assert_eq!(option_from_seed_text("hello"), None);
    }

    #[test]
    fn a_plain_text_is_not_a_secret_seed() {
        assert!(check_input_for_secret_seed("theconstant").is_none());
        assert!(check_input_for_secret_seed("   ").is_none());
        assert!(check_input_for_secret_seed("!!!").is_none());
    }

    #[test]
    fn copied_seed_needs_three_values_in_range() {
        assert!(try_parse_copied_seed("").is_none());
        assert!(try_parse_copied_seed("4.1.1.0.abc").is_none());
        let p = try_parse_copied_seed("2.3.2.5.hello").unwrap();
        assert_eq!((p.size_id, p.difficulty_id, p.evil_id, p.option_mask), (1, 2, 2, 5));
        assert_eq!(p.processed_seed, "hello");
        assert!(p.secret_seed_texts.is_empty());
    }

    #[test]
    fn base64_is_the_standard_encoding() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(&SALT), "fT2JQQzNMJl2NRoMbo9RjA==");
    }
}
