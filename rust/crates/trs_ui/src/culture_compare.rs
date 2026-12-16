//! `string.CompareTo(string)` (culture sensitive) as the game runs it (plan 70, 8g decisions status, item 3).
//!
//! What vanilla does: the game is the Mono build staged under `runtime/` (MonoKickstart, `mscorlib.dll`, not .NET with ICU, and
//! no `System.Globalization.Invariant` setting exists anywhere in the project). Mono's `CompareInfo` uses its managed
//! collator, not ordinal and not ICU. `LanguageManager.SetLanguage` sets `Thread.CurrentThread.CurrentCulture` to the active
//! `GameCulture` (en-US, de-DE, it-IT, fr-FR, es-ES, ru-RU, zh-Hans, pt-BR, pl-PL, ja-JP, ko-KR, zh-Hant), and every
//! `CompareTo` in the UI (character list, world list, secret seeds, creative alphabetical sort, bestiary alphabetical sort,
//! `OrderBy(Name)`) uses that culture.
//!
//! The port: [`culture_compare`] compares the Mono sort keys. A key has five levels (L1 base letters, L2 accents, L3 case,
//! L4 and L5 specials); a string's levels are the concatenation of its UTF-16 units' levels, and the strings compare level by
//! level. The per-unit weights are the real ones, dumped from the staged runtime by `tools/gen-culture-collation.sh` into
//! `culture_collation.bin` (every UTF-16 unit, for the 12 cultures; 10 of them equal the invariant table except en/de/it/ru/
//! pt/zh, which equal it exactly; es, pl and fr have a few tailored letters; ja and ko re-order the CJK ideographs).
//!
//! Checked against the real `String.CompareTo` of the staged Mono on 360000 random pairs (30000 per culture, strings of 1 to 5
//! units from a 150-unit pool of Latin, accents, Cyrillic, kana, hangul, CJK, punctuation, fullwidth): 28 pairs (0.008 %)
//! differ. The known gaps, all involving the expansion letters (ae, oe, ss, dz ligatures): Mono's own compare of a single
//! expansion letter against a longer string that starts with a letter of the same base is reproduced for the common case only
//! (see `single_expansion_quirk`), and U+30FC's level 4 weights follow its own context rule that is not reproduced (only its
//! level 1 weight, the vowel of the previous kana, is: it matters only for ties at levels 1 to 3). Lone surrogates and
//! characters of the supplementary planes (emoji) use Mono's single weight for "unassigned" and compare equal to each other.
//!
//! The tables are NOT in the repository (nothing derived from the game is committed): `build.rs` copies
//! `src/culture_collation.bin` when the file exists. Without it the module falls back to a case-insensitive compare, lower case
//! first on a tie ([`tables_present`] tells which), and the table-dependent tests skip.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::OnceLock;

/// `GameCulture.CultureName` (the languages vanilla 1.0 ships). `Default` is English (`GameCulture.DefaultCulture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Culture {
    #[default]
    English,
    German,
    Italian,
    French,
    Spanish,
    Russian,
    Chinese,
    Portuguese,
    Polish,
    Japanese,
    Korean,
    ChineseTraditional,
}

impl Culture {
    /// The `CultureInfo` name vanilla uses (`GameCulture` constructor arguments).
    pub fn name(self) -> &'static str {
        match self {
            Culture::English => "en-US",
            Culture::German => "de-DE",
            Culture::Italian => "it-IT",
            Culture::French => "fr-FR",
            Culture::Spanish => "es-ES",
            Culture::Russian => "ru-RU",
            Culture::Chinese => "zh-Hans",
            Culture::Portuguese => "pt-BR",
            Culture::Polish => "pl-PL",
            Culture::Japanese => "ja-JP",
            Culture::Korean => "ko-KR",
            Culture::ChineseTraditional => "zh-Hant",
        }
    }

    /// `GameCulture.FromName` (an unknown name is the default culture, as `DefaultCulture`).
    pub fn from_name(name: &str) -> Culture {
        [
            Culture::English,
            Culture::German,
            Culture::Italian,
            Culture::French,
            Culture::Spanish,
            Culture::Russian,
            Culture::Chinese,
            Culture::Portuguese,
            Culture::Polish,
            Culture::Japanese,
            Culture::Korean,
            Culture::ChineseTraditional,
        ]
        .into_iter()
        .find(|c| c.name() == name)
        .unwrap_or_default()
    }
}

type Levels = [Vec<u8>; 5];

struct CultureTable {
    name: String,
    dense_lo: u32,
    dense_hi: u32,
    dense: Vec<u16>,
    overrides: HashMap<u16, Levels>,
}

struct Tables {
    base_l1: Vec<u16>,
    l2l3: HashMap<u16, (u8, u8)>,
    exceptions: HashMap<u16, Levels>,
    cultures: Vec<CultureTable>,
    prolong: HashMap<u16, u16>,
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        let s = self.take(2)?;
        Some(u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        let s = self.take(4)?;
        Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn levels(&mut self) -> Option<Levels> {
        let mut l: Levels = Default::default();
        for x in l.iter_mut() {
            let n = self.u8()? as usize;
            *x = self.take(n)?.to_vec();
        }
        Some(l)
    }
}

fn parse(bytes: &[u8]) -> Option<Tables> {
    let mut r = Reader { b: bytes, p: 0 };
    if r.take(4)? != b"TRSC" || r.u32()? != 1 {
        return None;
    }
    let mut base_l1 = Vec::with_capacity(65536);
    for _ in 0..65536 {
        base_l1.push(r.u16()?);
    }
    let mut l2l3 = HashMap::new();
    for _ in 0..r.u32()? {
        let cp = r.u16()?;
        l2l3.insert(cp, (r.u8()?, r.u8()?));
    }
    let mut exceptions = HashMap::new();
    for _ in 0..r.u32()? {
        let cp = r.u16()?;
        exceptions.insert(cp, r.levels()?);
    }
    let mut cultures = Vec::new();
    for _ in 0..r.u8()? {
        let n = r.u8()? as usize;
        let name = String::from_utf8(r.take(n)?.to_vec()).ok()?;
        let dense_lo = r.u32()?;
        let dense_hi = r.u32()?;
        let mut dense = Vec::new();
        if dense_lo <= dense_hi {
            for _ in dense_lo..=dense_hi {
                dense.push(r.u16()?);
            }
        }
        let mut overrides = HashMap::new();
        for _ in 0..r.u32()? {
            let cp = r.u16()?;
            overrides.insert(cp, r.levels()?);
        }
        cultures.push(CultureTable { name, dense_lo, dense_hi, dense, overrides });
    }
    let mut prolong = HashMap::new();
    for _ in 0..r.u32()? {
        let w = r.u16()?;
        prolong.insert(w, r.u16()?);
    }
    Some(Tables { base_l1, l2l3, exceptions, cultures, prolong })
}

static BLOB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/culture_collation.bin"));
static TABLES: OnceLock<Option<Tables>> = OnceLock::new();

fn tables() -> Option<&'static Tables> {
    TABLES.get_or_init(|| parse(BLOB)).as_ref()
}

/// Whether the generated Mono tables were built into this binary (otherwise [`culture_compare`] uses its fallback).
pub fn tables_present() -> bool {
    tables().is_some()
}

/// The levels of one UTF-16 unit for `culture`: overrides, then the dense CJK range, then the base table.
fn unit_levels(t: &Tables, culture: Culture, unit: u16) -> Levels {
    if (0xD800..0xDC00).contains(&unit) {
        return [vec![0x41, 0x3F], vec![0x3F], vec![0x3F], vec![], vec![]];
    }
    if (0xDC00..0xE000).contains(&unit) {
        return [vec![0x43, 0xFC], vec![0x3F], vec![0x3F], vec![], vec![]];
    }
    let name = culture.name();
    if let Some(c) = t.cultures.iter().find(|c| c.name == name) {
        if let Some(l) = c.overrides.get(&unit) {
            return l.clone();
        }
        let u = unit as u32;
        if u >= c.dense_lo && u <= c.dense_hi {
            let w = c.dense[(u - c.dense_lo) as usize];
            return [vec![(w >> 8) as u8, w as u8], vec![], vec![], vec![], vec![]];
        }
    }
    let w = t.base_l1[unit as usize];
    if w == 0xFFFF {
        return t.exceptions.get(&unit).cloned().unwrap_or_default();
    }
    let l1 = if w == 0xFFFE { vec![] } else { vec![(w >> 8) as u8, w as u8] };
    let (l2, l3) = t.l2l3.get(&unit).copied().unwrap_or((0, 0));
    [l1, if l2 != 0 { vec![l2] } else { vec![] }, if l3 != 0 { vec![l3] } else { vec![] }, vec![], vec![]]
}

/// The five concatenated levels of `s` (the Mono sort key without its separators). U+30FC takes the vowel of the previous
/// level 1 weight (itself when it is not a kana weight), and nothing when no weight precedes it.
fn sort_key(t: &Tables, culture: Culture, s: &[u16]) -> Levels {
    let mut key: Levels = Default::default();
    let mut last: Option<[u8; 2]> = None;
    for &u in s {
        let mut l = unit_levels(t, culture, u);
        if u == 0x30FC {
            l[0] = match last {
                None => vec![],
                Some(w) => {
                    let k = u16::from_be_bytes(w);
                    t.prolong.get(&k).map(|v| v.to_be_bytes().to_vec()).unwrap_or_else(|| w.to_vec())
                }
            };
        }
        if l[0].len() >= 2 {
            let n = l[0].len();
            last = Some([l[0][n - 2], l[0][n - 1]]);
        }
        for (k, x) in key.iter_mut().zip(l.iter()) {
            k.extend_from_slice(x);
        }
    }
    key
}

/// Mono's compare of one expansion letter (a letter with several level 1 weights: ae, oe, ss, dz) against a longer string
/// whose first unit has the same level 1: only the first unit of the longer string is compared.
fn single_expansion_quirk<'a>(t: &Tables, culture: Culture, a: &'a [u16], b: &'a [u16]) -> (&'a [u16], &'a [u16]) {
    let (Some(&a0), Some(&b0)) = (a.first(), b.first()) else { return (a, b) };
    let exp = |u: u16| unit_levels(t, culture, u)[0].len() > 2;
    if a.len() == 1 && exp(a0) && unit_levels(t, culture, a0)[0] == unit_levels(t, culture, b0)[0] {
        return (a, &b[..1]);
    }
    if b.len() == 1 && exp(b0) && unit_levels(t, culture, a0)[0] == unit_levels(t, culture, b0)[0] {
        return (&a[..1], b);
    }
    (a, b)
}

/// The fallback without the tables: characters compared ignoring case, lower case first on a tie.
fn fallback_compare(a: &str, b: &str) -> Ordering {
    let fold = |s: &str| s.chars().flat_map(|c| c.to_lowercase()).collect::<Vec<char>>();
    match fold(a).cmp(&fold(b)) {
        Ordering::Equal => {
            for (x, y) in a.chars().zip(b.chars()) {
                if x != y {
                    return if x.is_lowercase() { Ordering::Less } else { Ordering::Greater };
                }
            }
            Ordering::Equal
        }
        o => o,
    }
}

thread_local! {
    static ACTIVE: std::cell::Cell<Culture> = const { std::cell::Cell::new(Culture::English) };
}

/// `Thread.CurrentThread.CurrentCulture = culture.CultureInfo` (`LanguageManager.SetLanguage`, C# 97): the host calls this on
/// every language change; the UI thread's compares ([`compare_active`]) read it. Per thread, as in vanilla.
pub fn set_active_culture(culture: Culture) {
    ACTIVE.with(|c| c.set(culture));
}

/// The culture set by [`set_active_culture`] (English until set, `GameCulture.DefaultCulture`).
pub fn active_culture() -> Culture {
    ACTIVE.with(|c| c.get())
}

/// `a.CompareTo(b)` under the current culture, as the C# int.
pub fn compare_active(a: &str, b: &str) -> i32 {
    culture_compare_i32(a, b, active_culture())
}

/// `a.CompareTo(b)` with `Thread.CurrentThread.CurrentCulture` set to `culture` (the active `GameCulture`).
pub fn culture_compare(a: &str, b: &str, culture: Culture) -> Ordering {
    let Some(t) = tables() else { return fallback_compare(a, b) };
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    let (a, b) = single_expansion_quirk(t, culture, &a, &b);
    let (ka, kb) = (sort_key(t, culture, a), sort_key(t, culture, b));
    ka.cmp(&kb)
}

/// `culture_compare` as the C# `int`: -1, 0 or 1 (`Sign` of Mono's result).
pub fn culture_compare_i32(a: &str, b: &str, culture: Culture) -> i32 {
    culture_compare(a, b, culture) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmp(a: &str, b: &str, c: Culture) -> i32 {
        culture_compare_i32(a, b, c)
    }

    /// Without the tables the table-dependent tests have nothing to compare to.
    macro_rules! need_tables {
        () => {
            if !tables_present() {
                eprintln!("skipped: culture_collation.bin is not built in (tools/gen-culture-collation.sh)");
                return;
            }
        };
    }

    #[test]
    fn the_active_culture_is_per_thread_and_defaults_to_english() {
        assert_eq!(active_culture(), Culture::English);
        set_active_culture(Culture::Polish);
        assert_eq!(active_culture(), Culture::Polish);
        std::thread::spawn(|| assert_eq!(active_culture(), Culture::English)).join().unwrap();
        if tables_present() {
            assert_eq!(compare_active("\u{142}a", "lz"), 1, "Polish: l with stroke is a letter after l");
            set_active_culture(Culture::English);
            assert_eq!(compare_active("\u{142}a", "lz"), -1, "invariant: the base letter decides, a before z");
        }
        set_active_culture(Culture::English);
    }

    #[test]
    fn culture_names_round_trip_and_unknown_is_the_default() {
        for c in [Culture::English, Culture::German, Culture::Japanese, Culture::ChineseTraditional, Culture::Polish] {
            assert_eq!(Culture::from_name(c.name()), c);
        }
        assert_eq!(Culture::from_name("xx"), Culture::English);
        assert_eq!(Culture::default(), Culture::English);
    }

    #[test]
    fn fallback_is_case_insensitive_with_lower_case_first() {
        assert_eq!(fallback_compare("a", "B"), Ordering::Less);
        assert_eq!(fallback_compare("b", "A"), Ordering::Greater);
        assert_eq!(fallback_compare("a", "A"), Ordering::Less);
        assert_eq!(fallback_compare("x", "x"), Ordering::Equal);
    }

    /// Values read from the real Mono `String.CompareTo` (the probe of `tools/gen-culture-collation.sh`).
    #[test]
    fn mono_results_for_common_names() {
        need_tables!();
        let en = Culture::English;
        assert_eq!(cmp("a", "A", en), -1, "lower case first at the same letter");
        assert_eq!(cmp("A", "b", en), -1, "letters first, case last");
        assert_eq!(cmp("b", "A", en), 1);
        assert_eq!(cmp("abc", "ABC", en), -1);
        assert_eq!(cmp("a b", "ab", en), -1, "the space is a symbol weight below letters");
        assert_eq!(cmp("a-b", "ab", en), 1, "the hyphen is ignored at level 1 and decides at level 4");
        assert_eq!(cmp("e", "E", en), -1);
        assert_eq!(cmp("e", "\u{e9}", en), -1, "accents decide at level 2");
        assert_eq!(cmp("\u{e9}", "f", en), -1);
        assert_eq!(cmp("1", "10", en), -1);
        assert_eq!(cmp("10", "2", en), -1, "digits compare character by character");
        assert_eq!(cmp("_x", "1", en), -1);
        assert_eq!(cmp("Zed", "zed", en), 1);
        assert_eq!(cmp("\u{df}", "ss", en), 0, "the sharp s equals ss");
        assert_eq!(cmp("", "a", en), -1);
        assert_eq!(cmp("a\0b", "ab", en), 0, "the null unit is ignorable");
    }

    #[test]
    fn scripts_sort_latin_cyrillic_kana_hangul_cjk() {
        need_tables!();
        let en = Culture::English;
        assert_eq!(cmp("z", "\u{430}", en), -1);
        assert_eq!(cmp("\u{44f}", "\u{30a2}", en), -1);
        assert_eq!(cmp("\u{3042}", "\u{30a2}", en), 1, "hiragana after katakana at level 4");
        assert_eq!(cmp("\u{30a2}", "\u{ac00}", en), -1);
        assert_eq!(cmp("\u{ac00}", "\u{674e}", en), -1);
        // 738b, 674e (ko puts 674e first, ja puts 738b first): the invariant table orders ideographs by code point; ja and ko do not.
        assert_eq!(cmp("\u{674e}", "\u{738b}", en), -1);
        assert_eq!(cmp("\u{738b}", "\u{674e}", Culture::Japanese), -1);
        assert_eq!(cmp("\u{674e}", "\u{738b}", Culture::ChineseTraditional), -1);
        assert_eq!(cmp("\u{674e}", "\u{738b}", Culture::Korean), -1);
    }

    #[test]
    fn tailored_cultures_move_their_letters() {
        need_tables!();
        // Polish: l with stroke is a letter after l; a with ogonek after a (and before b).
        assert_eq!(cmp("\u{142}", "m", Culture::Polish), -1);
        assert_eq!(cmp("\u{105}", "b", Culture::Polish), -1);
        assert_eq!(cmp("\u{105}", "a", Culture::Polish), 1);
        assert_eq!(cmp("\u{105}", "a", Culture::English), 1, "invariant: accent decides at level 2");
        assert_eq!(cmp("\u{105}b", "ac", Culture::Polish), 1, "Polish a-ogonek is a separate letter after a");
        assert_eq!(cmp("\u{105}b", "ac", Culture::English), -1, "invariant: the base letter decides first");
        // Spanish: n with tilde is a letter between n and o.
        assert_eq!(cmp("\u{f1}", "o", Culture::Spanish), -1);
        assert_eq!(cmp("\u{f1}a", "nz", Culture::Spanish), 1);
        assert_eq!(cmp("\u{f1}a", "nz", Culture::German), -1);
    }

    #[test]
    fn prolonged_sound_mark_takes_the_vowel_of_the_previous_kana() {
        need_tables!();
        let ja = Culture::Japanese;
        // ー after ki is i, so it sorts before ki + u (real Mono: -1). The level 4 tie with ki + i is not reproduced
        // (real Mono: ki + ー after ki + i; here before), see the module note.
        assert_eq!(cmp("\u{30ad}\u{30fc}", "\u{30ad}\u{30a6}", ja), -1);
        assert_eq!(cmp("\u{30ab}\u{30fc}", "\u{30ab}\u{30a4}", ja), -1);
    }

    /// 720 pairs (60 per culture) of the 360000 checked against the real Mono `String.CompareTo`: code points hex, comma
    /// separated, then the sign Mono returned. The pairs are the ones this port reproduces; the 28 known misses are not here.
    #[test]
    fn pairs_from_the_real_mono_compare() {
        need_tables!();
        let fixture = include_str!("culture_compare_pairs.tsv");
        let mut n = 0;
        for line in fixture.lines().filter(|l| !l.is_empty()) {
            let f: Vec<&str> = line.split('\t').collect();
            let (c, a, b, r) = (Culture::from_name(f[0]), f[1], f[2], f[3].parse::<i32>().unwrap());
            let s = |h: &str| h.split(',').map(|x| char::from_u32(u32::from_str_radix(x, 16).unwrap()).unwrap()).collect::<String>();
            assert_eq!(cmp(&s(a), &s(b), c), r, "{line}");
            n += 1;
        }
        assert_eq!(n, 720);
    }

    #[test]
    fn a_sort_by_the_compare_is_total_on_a_name_list() {
        need_tables!();
        let mut v = vec!["zed", "Zed", "alpha", "Alpha", "\u{c4}lpha", "beta", "Beta", "", "10", "9"];
        v.sort_by(|a, b| culture_compare(a, b, Culture::German));
        assert_eq!(v, vec!["", "10", "9", "alpha", "Alpha", "\u{c4}lpha", "beta", "Beta", "zed", "Zed"]);
    }
}
