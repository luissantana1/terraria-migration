//! Plan 72, 10a.9 item 2 (bestiary entries from vanilla, option a): the bestiary database as the server dumps it at runtime
//! (`csharp/common/PortDiag/BestiaryDump.cs`, `BESTIARY_DUMP`; `tools/gen-bestiary-entries.sh` writes the table through
//! `tools/gen-bestiary-entries.py`). Vanilla builds the entries at runtime (`BestiaryDatabaseNPCsPopulator`, sorted by the
//! `ContentSamples` ordering, the filters and the sort steps of `GameContent/Bestiary/`), so the client reads the result, not
//! a guess.
//!
//! The table is NOT in the repository: `build.rs` copies `src/bestiary_entries.tsv` into `OUT_DIR` when it exists, or writes an
//! empty file. Without it [`built_in`] is `None` and the screen has no entries (the clean-build state, stated in the plan).
//!
//! What the table holds, and what the client does with it:
//! - entries in the database's order (`_originalEntriesList`), each with its NPC net ids, display index, background flag, the
//!   name (`NamePlateInfoElement`'s text), the provider type and its rule inputs, and the info elements (type, vanilla category,
//!   priority; the rows themselves are UI trees and are not dumped);
//! - the icon's unlock flag and hover text for each unlock state 0 to 4, and the search strings of each state (`BySearch`);
//! - the filters (name, forced display, the fit of each entry; the image is not dumped) and the sort steps (name, hidden, and a
//!   dense rank per entry: a step's `Compare` is `rank[x] - rank[y]`).
//! The unlock state comes from the tracker rows of the 0x8D progress feed for the common enemy provider (vanilla's
//! `CommonEnemyUICollectionInfoProvider.GetUnlockStateByKillCount`, the kill count of the NPC type); the other providers keep the
//! dumped state at a fresh tracker (owed: their rules read the sighting and chat flags too).

use std::sync::OnceLock;

use crate::bestiary_grid::{EntryIn, UnlockState};
use crate::bestiary_options::FilterIn;
use crate::bestiary_screen::SortStepIn;

static BLOB: &str = include_str!(concat!(env!("OUT_DIR"), "/bestiary_entries.tsv"));

/// The provider type whose unlock rule the client ports (`CommonEnemyUICollectionInfoProvider`).
pub const COMMON_ENEMY: &str = "CommonEnemyUICollectionInfoProvider";

/// One unlock state's answers of the icon: its unlock flag and its hover text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IconAnswer {
    pub unlocked: bool,
    pub hover: String,
}

/// One element of an entry's info (`BestiaryInfoCategory` is `category`: 0 name plate, 1 portrait, 2 flavour text, 3 stats,
/// 4 items from catching, 5 item drops, 6 misc).
#[derive(Clone, Debug, PartialEq)]
pub struct TableInfo {
    pub type_name: String,
    pub category: u8,
    pub priority: f32,
}

/// One entry of the database.
#[derive(Clone, Debug, PartialEq)]
pub struct TableEntry {
    /// The NPC net ids of its `NPCNetIdBestiaryInfoElement`s (empty for a non-NPC entry).
    pub net_ids: Vec<i32>,
    pub display_index: Option<i32>,
    pub has_background: bool,
    /// The provider's type name (`-` in the dump: none).
    pub provider: String,
    /// The common enemy provider's inputs (`quickUnlock`, `killCountNeededToFullyUnlock`); `None` for other providers.
    pub quick_unlock: Option<bool>,
    pub kills_needed: Option<i32>,
    /// The NPC name (`Lang.GetNPCName`), `-` in the dump when the entry has no net id.
    pub name: String,
    /// The unlock state at a fresh tracker (the dump's value).
    pub unlock_static: UnlockState,
    /// The icon's answers, for unlock states 0 to 4.
    pub icons: [IconAnswer; 5],
    /// The search strings of each unlock state, lower-cased (`IProvideSearchFilterString` answers that are not null).
    pub search: [Vec<String>; 5],
    pub info: Vec<TableInfo>,
}

/// One filter: its forced display, its name and the fit of each entry in the entry order.
#[derive(Clone, Debug, PartialEq)]
pub struct TableFilter {
    pub name: String,
    pub forced: Option<bool>,
    pub fits: Vec<bool>,
}

/// One sort step: its name, hidden flag and a dense rank of each entry (equal ranks: `Compare` 0).
#[derive(Clone, Debug, PartialEq)]
pub struct TableStep {
    pub name: String,
    pub hidden: bool,
    pub ranks: Vec<i32>,
}

/// The whole table.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct BestiaryTable {
    pub entries: Vec<TableEntry>,
    pub filters: Vec<TableFilter>,
    pub steps: Vec<TableStep>,
}

/// `\\`, `\t`, `\n`, `\r` (the dump's escapes).
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn field<'a>(f: &[&'a str], i: usize, line: usize) -> Result<&'a str, String> {
    f.get(i).copied().ok_or_else(|| format!("bestiary table line {line}: field {i} missing"))
}

fn int(f: &[&str], i: usize, line: usize) -> Result<i32, String> {
    field(f, i, line)?.parse::<i32>().map_err(|_| format!("bestiary table line {line}: field {i} is not an integer"))
}

fn state(v: i32, line: usize) -> Result<usize, String> {
    if (0..=4).contains(&v) {
        Ok(v as usize)
    } else {
        Err(format!("bestiary table line {line}: unlock state {v} is out of range"))
    }
}

/// The unlock state of a dumped number (`BestiaryEntryUnlockState`).
pub fn unlock_from(v: i32) -> UnlockState {
    match v {
        1 => UnlockState::CanShowPortraitOnly,
        2 => UnlockState::CanShowStats,
        3 => UnlockState::CanShowDropsWithoutDropRates,
        4 => UnlockState::CanShowDropsWithDropRates,
        _ => UnlockState::NotKnownAtAll,
    }
}

/// `CommonEnemyUICollectionInfoProvider.GetUnlockStateByKillCount(killCount, quickUnlock, fullKillCountNeeded)`, as written.
pub fn common_enemy_unlock(kills: i32, quick: bool, needed: i32) -> UnlockState {
    let half = needed / 2;
    let fifth = needed / 5;
    if quick && kills > 0 {
        return UnlockState::CanShowDropsWithDropRates;
    }
    if kills >= needed {
        return UnlockState::CanShowDropsWithDropRates;
    }
    if kills >= half {
        return UnlockState::CanShowDropsWithoutDropRates;
    }
    if kills >= fifth {
        return UnlockState::CanShowStats;
    }
    if kills >= 1 {
        return UnlockState::CanShowPortraitOnly;
    }
    UnlockState::NotKnownAtAll
}

/// Parses the dump (see `csharp/common/PortDiag/BestiaryDump.cs` for the layout). The counts of the header are checked.
pub fn parse(text: &str) -> Result<BestiaryTable, String> {
    let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l));
    let (_, header) = lines.next().ok_or("bestiary table is empty")?;
    let h: Vec<&str> = header.split('\t').collect();
    if h.len() != 5 || h[0] != "H" || h[1] != "bestiary-dump v1" {
        return Err("bestiary table: no bestiary-dump v1 header".into());
    }
    let n: usize = h[2].parse().map_err(|_| "bestiary table: bad entry count")?;
    let nf: usize = h[3].parse().map_err(|_| "bestiary table: bad filter count")?;
    let ns: usize = h[4].parse().map_err(|_| "bestiary table: bad sort step count")?;
    let mut table = BestiaryTable::default();
    for _ in 0..n {
        table.entries.push(TableEntry {
            net_ids: Vec::new(),
            display_index: None,
            has_background: false,
            provider: String::new(),
            quick_unlock: None,
            kills_needed: None,
            name: String::new(),
            unlock_static: UnlockState::NotKnownAtAll,
            icons: Default::default(),
            search: Default::default(),
            info: Vec::new(),
        });
    }
    let mut seen_e = 0usize;
    for (no, line) in lines {
        if line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "E" => {
                let i = int(&f, 1, no)? as usize;
                if i != seen_e || i >= n {
                    return Err(format!("bestiary table line {no}: entry {i} out of order"));
                }
                seen_e += 1;
                let e = &mut table.entries[i];
                let ids = field(&f, 2, no)?;
                if ids != "-" {
                    e.net_ids = ids.split(',').map(|x| x.parse::<i32>().map_err(|_| format!("bestiary table line {no}: bad net id"))).collect::<Result<Vec<i32>, String>>()?;
                }
                let display = field(&f, 3, no)?;
                e.display_index = if display == "-" { None } else { Some(display.parse().map_err(|_| format!("bestiary table line {no}: bad display index"))?) };
                e.has_background = int(&f, 4, no)? != 0;
                let provider = unescape(field(&f, 5, no)?);
                e.quick_unlock = match field(&f, 6, no)? {
                    "-" => None,
                    v => Some(v.parse::<i32>().map_err(|_| "bestiary table: bad quick unlock")? != 0),
                };
                e.kills_needed = match field(&f, 7, no)? {
                    "-" => None,
                    v => Some(v.parse::<i32>().map_err(|_| "bestiary table: bad kills needed")?),
                };
                e.provider = provider;
                e.name = unescape(field(&f, 8, no)?);
                e.unlock_static = unlock_from(int(&f, 9, no)?);
            }
            "V" => {
                let i = int(&f, 1, no)? as usize;
                let st = state(int(&f, 2, no)?, no)?;
                if i >= n {
                    return Err(format!("bestiary table line {no}: entry out of range"));
                }
                table.entries[i].icons[st] = IconAnswer { unlocked: int(&f, 3, no)? != 0, hover: unescape(field(&f, 4, no)?) };
            }
            "I" => {
                let i = int(&f, 1, no)? as usize;
                if i >= n {
                    return Err(format!("bestiary table line {no}: entry out of range"));
                }
                let category = int(&f, 4, no)?;
                let priority: f32 = field(&f, 5, no)?.parse().map_err(|_| format!("bestiary table line {no}: bad priority"))?;
                table.entries[i].info.push(TableInfo { type_name: field(&f, 3, no)?.to_string(), category: category as u8, priority });
            }
            "Q" => {
                let i = int(&f, 1, no)? as usize;
                let st = state(int(&f, 2, no)?, no)?;
                if i >= n {
                    return Err(format!("bestiary table line {no}: entry out of range"));
                }
                let text = unescape(field(&f, 3, no)?);
                table.entries[i].search[st].push(text);
            }
            "F" => {
                let forced = match field(&f, 2, no)? {
                    "-" => None,
                    "0" => Some(false),
                    "1" => Some(true),
                    _ => return Err(format!("bestiary table line {no}: bad forced display")),
                };
                let fits = field(&f, 4, no)?.chars().map(|c| match c {
                    '1' => Ok(true),
                    '0' => Ok(false),
                    _ => Err(format!("bestiary table line {no}: bad fit bit")),
                }).collect::<Result<Vec<bool>, String>>()?;
                if fits.len() != n {
                    return Err(format!("bestiary table line {no}: {} fits for {n} entries", fits.len()));
                }
                table.filters.push(TableFilter { name: unescape(field(&f, 3, no)?), forced, fits });
            }
            "S" => {
                let raw = field(&f, 4, no)?;
                let ranks = if raw.is_empty() { Vec::new() } else { raw.split(',').map(|x| x.parse::<i32>().map_err(|_| format!("bestiary table line {no}: bad rank"))).collect::<Result<Vec<i32>, String>>()? };
                if ranks.len() != n {
                    return Err(format!("bestiary table line {no}: {} ranks for {n} entries", ranks.len()));
                }
                table.steps.push(TableStep { name: unescape(field(&f, 3, no)?), hidden: int(&f, 2, no)? != 0, ranks });
            }
            other => return Err(format!("bestiary table line {no}: unknown record {other:?}")),
        }
    }
    if seen_e != n || table.filters.len() != nf || table.steps.len() != ns {
        return Err("bestiary table: counts differ from the header".into());
    }
    Ok(table)
}

/// The table built into this binary, or `None` when the file was absent at build time (a clean build) or does not parse.
pub fn built_in() -> Option<&'static BestiaryTable> {
    static TABLE: OnceLock<Option<BestiaryTable>> = OnceLock::new();
    TABLE.get_or_init(|| if BLOB.is_empty() { None } else { parse(BLOB).ok() }).as_ref()
}

impl BestiaryTable {
    /// The client's entries for one tracker state. `kills` is the tracker's kill count of an NPC type (`tracker[net id]`),
    /// zero when the row is missing.
    pub fn entries_in(&self, kills: &dyn Fn(i32) -> i32) -> Vec<EntryIn> {
        self.entries
            .iter()
            .map(|e| {
                let unlock = match (e.provider.as_str(), e.quick_unlock, e.kills_needed, e.net_ids.first()) {
                    (COMMON_ENEMY, Some(quick), Some(needed), Some(&id)) => common_enemy_unlock(kills(id), quick, needed),
                    _ => e.unlock_static,
                };
                let icon = &e.icons[unlock as usize];
                EntryIn {
                    unlock,
                    unlocked_icon: icon.unlocked,
                    display_index: e.display_index,
                    hover_text: icon.hover.clone(),
                    has_background: e.has_background,
                }
            })
            .collect()
    }

    /// The filters as the screen takes them (no image: the dump does not carry the filter images).
    pub fn filter_inputs(&self) -> Vec<FilterIn> {
        self.filters.iter().map(|f| FilterIn { name: f.name.clone(), forced_display: f.forced, has_image: false }).collect()
    }

    /// `fits[filter][entry]`.
    pub fn fits(&self) -> Vec<Vec<bool>> {
        self.filters.iter().map(|f| f.fits.clone()).collect()
    }

    /// The sort steps as the screen takes them.
    pub fn sort_inputs(&self) -> Vec<SortStepIn> {
        self.steps.iter().map(|s| SortStepIn { name: s.name.clone(), hidden: s.hidden }).collect()
    }

    /// `Steps[step].Compare(x, y)` over original indexes: the sign of the rank difference.
    pub fn compare(&self, step: usize, x: usize, y: usize) -> i32 {
        let ranks = &self.steps[step].ranks;
        (ranks[x] - ranks[y]).signum()
    }

    /// `BySearch` for a lower-cased query, against the strings of each entry's unlock state (`states[i]`).
    pub fn search_mask(&self, query: &str, states: &[UnlockState]) -> Vec<bool> {
        self.entries
            .iter()
            .enumerate()
            .map(|(i, e)| e.search[states[i] as usize].iter().any(|s| s.contains(query)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two entries (a common enemy with net id 7 and a critter with no net id), one filter, one sort step.
    fn fixture() -> String {
        let mut s = String::new();
        s.push_str("H\tbestiary-dump v1\t2\t1\t1\n");
        s.push_str("E\t0\t7\t-\t1\tCommonEnemyUICollectionInfoProvider\t0\t10\tSlime\\tBlue\t0\n");
        s.push_str("E\t1\t-\t3\t0\tCritterUICollectionInfoProvider\t-\t-\tBunny\t1\n");
        for st in 0..5 {
            s.push_str(&format!("V\t0\t{st}\t{}\tHover {st}\n", if st > 0 { 1 } else { 0 }));
            s.push_str(&format!("V\t1\t{st}\t1\tBunny {st}\n"));
        }
        s.push_str("I\t0\t0\tNPCNetIdBestiaryInfoElement\t6\t0\n");
        s.push_str("I\t0\t1\tNamePlateInfoElement\t0\t0\n");
        s.push_str("Q\t0\t1\tslime\n");
        s.push_str("Q\t1\t0\tbunny\n");
        s.push_str("F\t0\t-\tRare\t10\n");
        s.push_str("S\t0\t0\tName\t1,0\n");
        s
    }

    #[test]
    fn the_fixture_parses_into_the_entries_the_screen_reads() {
        let t = parse(&fixture()).expect("fixture parses");
        assert_eq!(t.entries.len(), 2);
        assert_eq!(t.entries[0].net_ids, vec![7]);
        assert_eq!(t.entries[0].name, "Slime\tBlue");
        assert_eq!(t.entries[1].display_index, Some(3));
        assert_eq!(t.entries[0].info[1].category, 0);
        assert_eq!(t.filters[0].fits, vec![true, false]);
        assert_eq!(t.steps[0].ranks, vec![1, 0]);
        assert!(t.entries[1].net_ids.is_empty());
    }

    #[test]
    fn the_common_enemy_rule_is_vanilla_s_kill_thresholds() {
        // needed 10: half 5, a fifth 2.
        assert_eq!(common_enemy_unlock(0, false, 10), UnlockState::NotKnownAtAll);
        assert_eq!(common_enemy_unlock(1, false, 10), UnlockState::CanShowPortraitOnly);
        assert_eq!(common_enemy_unlock(2, false, 10), UnlockState::CanShowStats);
        assert_eq!(common_enemy_unlock(5, false, 10), UnlockState::CanShowDropsWithoutDropRates);
        assert_eq!(common_enemy_unlock(10, false, 10), UnlockState::CanShowDropsWithDropRates);
        assert_eq!(common_enemy_unlock(1, true, 10), UnlockState::CanShowDropsWithDropRates);
        assert_eq!(common_enemy_unlock(0, true, 10), UnlockState::NotKnownAtAll);
    }

    #[test]
    fn the_client_entries_follow_the_tracker_for_the_enemy_and_keep_the_others() {
        let t = parse(&fixture()).unwrap();
        // The tracker has 5 kills of net id 7 (the enemy: stats at 2 of 10 needed, drops without rates at 5).
        let kills = |id: i32| if id == 7 { 5 } else { 0 };
        let e = t.entries_in(&kills);
        assert_eq!(e[0].unlock, UnlockState::CanShowDropsWithoutDropRates);
        assert_eq!(e[0].hover_text, "Hover 3");
        assert!(e[0].unlocked_icon);
        // The critter keeps the dumped state (the fixture's static state 1) and its icon answers for that state.
        assert_eq!(e[1].unlock, UnlockState::CanShowPortraitOnly);
        assert_eq!(e[1].hover_text, "Bunny 1");
    }

    #[test]
    fn the_search_reads_the_strings_of_each_entry_s_state() {
        let t = parse(&fixture()).unwrap();
        // Entry 0 has a string only at state 1 (not known at all has none).
        let at_known = [UnlockState::CanShowPortraitOnly, UnlockState::NotKnownAtAll];
        assert_eq!(t.search_mask("slime", &at_known), vec![true, false]);
        let at_unknown = [UnlockState::NotKnownAtAll, UnlockState::NotKnownAtAll];
        assert_eq!(t.search_mask("slime", &at_unknown), vec![false, false]);
        assert_eq!(t.search_mask("bunny", &at_unknown), vec![false, true]);
    }

    #[test]
    fn compare_is_the_sign_of_the_rank_difference() {
        let t = parse(&fixture()).unwrap();
        assert_eq!(t.compare(0, 0, 1), 1);
        assert_eq!(t.compare(0, 1, 0), -1);
        assert_eq!(t.compare(0, 0, 0), 0);
    }

    #[test]
    fn a_malformed_or_mismatched_table_is_an_error() {
        assert!(parse("").is_err());
        assert!(parse("H\tnot the dump\t0\t0\t0\n").is_err());
        // The filter's fit string must have one bit per entry.
        let bad = fixture().replace("F\t0\t-\tRare\t10", "F\t0\t-\tRare\t1");
        assert!(parse(&bad).is_err());
        // A missing entry line is a count mismatch.
        let short = fixture().replace("H\tbestiary-dump v1\t2\t1\t1", "H\tbestiary-dump v1\t3\t1\t1");
        assert!(parse(&short).is_err());
    }
}
