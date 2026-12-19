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

/// One tracker row of an NPC type (the progress feed's bestiary row): the kill count and the nearby and chat flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackerRow {
    pub kills: i32,
    pub nearby: bool,
    pub chat: bool,
}

/// A provider's unlock rule as the dump writes it (the `P` records; `csharp/common/PortDiag/BestiaryDump.cs` `Rule`). Net ids are
/// the NPC types the tracker rows index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    /// `CommonEnemyUICollectionInfoProvider`: the kill thresholds of the entry's net id.
    Common { quick: bool, needed: i32 },
    /// `CritterUICollectionInfoProvider`: the nearby flag (state 4), else 0.
    Critter,
    /// `TownNPCUICollectionInfoProvider`: the chat flag (state 4), else 0.
    Town,
    /// `GoldCritterUICollectionInfoProvider`: the best of the gold and the normal critters' nearby flags, and 0 unless one of the
    /// gold collection is nearby (`TryFindingOneGoldCritterThatIsAlreadyUnlocked`).
    Gold { gold: i32, normal: Vec<i32>, set: Vec<i32> },
    /// `SalamanderShellyDadUICollectionInfoProvider`: the kill rule. Its in-world check (the random cavern types of the world) is
    /// not in the table: the kill rule alone stands (owed, plan 72 10a.9 follow-up item 6).
    Salamander { needed: i32 },
    /// `HighestOfMultipleUICollectionInfoProvider`: the highest state of its providers.
    Highest(Vec<Rule>),
    /// No rule in the dump: the entry keeps its state at a fresh tracker.
    Static,
}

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
    /// The data the info rows read (plan 72, 10a.9 round 3 item 3): `(info element index, payload)`, one per element that has one.
    pub payloads: Vec<(usize, InfoPayload)>,
    /// The provider's unlock rule (`P` records; [`Rule::Static`] when the record is absent).
    pub rule: Rule,
}

/// The data of one info element that its row draws (vanilla's `ProvideUIElement` inputs), from the dump's `R` records.
#[derive(Clone, Debug, PartialEq)]
pub enum InfoPayload {
    /// `NPCStatsReportInfoElement`: the NPC id, life max, defense, damage, knockback resist, monetary value and the hidden flag.
    Stats { npc_id: i32, life_max: i32, defense: i32, damage: i32, knockback: f32, monetary: f32, hide: bool },
    /// `FlavorTextBestiaryInfoElement`: the language key of the flavour text.
    Flavor(String),
    /// `ItemDropBestiaryInfoElement`: the item, its stack range, the drop rate and the number of its conditions.
    Drop { item: i32, stack_min: i32, stack_max: i32, rate: f32, conditions: i32 },
    /// `FilterProviderInfoElement` (the spawn conditions): the name key and the filter icon frame.
    Spawn { key: String, frame: [i32; 2] },
    /// `RareSpawnBestiaryInfoElement`: the rarity level.
    Rare(i32),
}

/// One filter: its forced display, its name and the fit of each entry in the entry order.
#[derive(Clone, Debug, PartialEq)]
pub struct TableFilter {
    pub name: String,
    pub forced: Option<bool>,
    pub fits: Vec<bool>,
    /// The filter's image (`GetImage()`): the asset name and the source rectangle `[x, y, w, h]`; `None` for no image.
    pub image: Option<(String, [i32; 4])>,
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

/// `NPC.SetWorldSpecificMonstersByWorldID` (NPC.cs 18134-18170): the world's six cavern monster types, `cavernMonsterType[i, j]`
/// flattened row-major (`[0..3]` for i = 0, `[3..6]` for i = 1). The draws come from `UnifiedRandom(Main.worldID)`, so the
/// client derives them from the world id the extras frame carries (plan 72, 10a.9 follow-up round 3, item 4).
pub fn cavern_monster_types(world_id: i32) -> [i32; 6] {
    let mut r = terraria_rs::unified_random::UnifiedRandom::new(world_id);
    let mut num = r.next_max(3).unwrap_or(0);
    let num2 = r.next_max(3).unwrap_or(0);
    while num == num2 {
        num = r.next_max(3).unwrap_or(0);
    }
    let mut out = [0i32; 6];
    for i in 0..2usize {
        let kind = if i == 0 { num } else { num2 };
        for j in 0..3usize {
            out[i * 3 + j] = match kind {
                0 => r.next_range(494, 496).unwrap_or(494),
                1 => r.next_range(496, 498).unwrap_or(496),
                _ => r.next_range(498, 507).unwrap_or(498),
            };
        }
    }
    out
}

/// One leaf rule's state for the entry with net id `id` (`None` when the rule needs an id the entry lacks, or it is static).
/// `cavern` is the world's cavern monster types (`None` when the world is not known: the salamander keeps its kill rule).
fn leaf_unlock(rule: &Rule, id: Option<i32>, row: &dyn Fn(i32) -> TrackerRow, cavern: Option<&[i32]>) -> Option<UnlockState> {
    let nearby = |n: i32| row(n).nearby;
    let four = |b: bool| if b { UnlockState::CanShowDropsWithDropRates } else { UnlockState::NotKnownAtAll };
    match rule {
        Rule::Common { quick, needed } => id.map(|id| common_enemy_unlock(row(id).kills, *quick, *needed)),
        Rule::Salamander { needed } => id.map(|id| match cavern {
            // `IsIncludedInCurrentWorld` false (SalamanderShellyDad, 30-44, 52-66): the lowest state of the world's cavern types.
            Some(c) if !c.contains(&id) => {
                let mut low = UnlockState::CanShowDropsWithDropRates;
                for &n in c {
                    let u = common_enemy_unlock(row(n).kills, false, *needed);
                    if u < low {
                        low = u;
                    }
                }
                low
            }
            _ => common_enemy_unlock(row(id).kills, false, *needed),
        }),
        Rule::Critter => id.map(|id| four(nearby(id))),
        Rule::Town => id.map(|id| four(row(id).chat)),
        Rule::Gold { gold, normal, set } => {
            // `GetEntryUICollectionInfo`: the best of the gold and the normal critters; 0 stays 0; a gold collection with none
            // nearby gives 0 (the entry's state is not the gold critter's when none of the collection was seen).
            let mut best = four(nearby(*gold));
            for &n in normal {
                if four(nearby(n)) > best {
                    best = four(nearby(n));
                }
            }
            if best == UnlockState::NotKnownAtAll || !set.iter().any(|&n| nearby(n)) {
                return Some(UnlockState::NotKnownAtAll);
            }
            Some(best)
        }
        Rule::Highest(subs) => {
            let mut best = UnlockState::NotKnownAtAll;
            for sub in subs {
                if let Some(u) = leaf_unlock(sub, id, row, cavern) {
                    if u > best {
                        best = u;
                    }
                }
            }
            Some(best)
        }
        Rule::Static => None,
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

/// One leaf of a rule text (`common:<quick>:<needed>`, `critter`, `town`, `gold:<gold>:<normal csv>:<set csv>`, `salamander:<needed>`,
/// `static`).
fn parse_leaf(s: &str, no: usize) -> Result<Rule, String> {
    let f: Vec<&str> = s.split(':').collect();
    let num = |i: usize| -> Result<i32, String> { f.get(i).ok_or(format!("bestiary table line {no}: rule {s:?} is short"))?.parse::<i32>().map_err(|_| format!("bestiary table line {no}: bad number in rule {s:?}")) };
    let list = |i: usize| -> Result<Vec<i32>, String> {
        let raw = f.get(i).copied().unwrap_or("");
        if raw.is_empty() {
            return Ok(Vec::new());
        }
        raw.split(',').map(|x| x.parse::<i32>().map_err(|_| format!("bestiary table line {no}: bad id in rule {s:?}"))).collect()
    };
    Ok(match f[0] {
        "common" => Rule::Common { quick: num(1)? != 0, needed: num(2)? },
        "critter" => Rule::Critter,
        "town" => Rule::Town,
        "gold" => Rule::Gold { gold: num(1)?, normal: list(2)?, set: list(3)? },
        "salamander" => Rule::Salamander { needed: num(1)? },
        "static" => Rule::Static,
        _ => return Err(format!("bestiary table line {no}: unknown rule {s:?}")),
    })
}

/// A rule text: a leaf, or `highest:` and its leaves joined by '|'.
fn parse_rule(s: &str, no: usize) -> Result<Rule, String> {
    match s.strip_prefix("highest:") {
        Some(rest) => Ok(Rule::Highest(rest.split('|').map(|leaf| parse_leaf(leaf, no)).collect::<Result<Vec<Rule>, String>>()?)),
        None => parse_leaf(s, no),
    }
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
            payloads: Vec::new(),
            rule: Rule::Static,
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
                // The common enemy's rule is its E columns; a `P` record (below) replaces it when the dump wrote one.
                if provider == COMMON_ENEMY {
                    e.rule = Rule::Common { quick: e.quick_unlock.unwrap_or(false), needed: e.kills_needed.unwrap_or(0) };
                }
                e.provider = provider;
                e.name = unescape(field(&f, 8, no)?);
                e.unlock_static = unlock_from(int(&f, 9, no)?);
            }
            "P" => {
                let i = int(&f, 1, no)? as usize;
                if i >= n {
                    return Err(format!("bestiary table line {no}: entry out of range"));
                }
                table.entries[i].rule = parse_rule(field(&f, 2, no)?, no)?;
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
            "R" => {
                let i = int(&f, 1, no)? as usize;
                if i >= n {
                    return Err(format!("bestiary table line {no}: entry out of range"));
                }
                let k = int(&f, 2, no)? as usize;
                let num = |j: usize| -> Result<f32, String> { field(&f, j, no)?.parse::<f32>().map_err(|_| format!("bestiary table line {no}: field {j} is not a number")) };
                let p = match field(&f, 3, no)? {
                    "S" => InfoPayload::Stats {
                        npc_id: int(&f, 4, no)?,
                        life_max: int(&f, 5, no)?,
                        defense: int(&f, 6, no)?,
                        damage: int(&f, 7, no)?,
                        knockback: num(8)?,
                        monetary: num(9)?,
                        hide: int(&f, 10, no)? != 0,
                    },
                    "T" => InfoPayload::Flavor(unescape(field(&f, 4, no)?)),
                    "D" => InfoPayload::Drop { item: int(&f, 4, no)?, stack_min: int(&f, 5, no)?, stack_max: int(&f, 6, no)?, rate: num(7)?, conditions: int(&f, 8, no)? },
                    "N" => InfoPayload::Spawn { key: unescape(field(&f, 4, no)?), frame: [int(&f, 5, no)?, int(&f, 6, no)?] },
                    "A" => InfoPayload::Rare(int(&f, 4, no)?),
                    other => return Err(format!("bestiary table line {no}: unknown info payload {other:?}")),
                };
                table.entries[i].payloads.push((k, p));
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
                let image = match f.get(5).copied().unwrap_or("-") {
                    "-" => None,
                    raw => {
                        let (name, rect) = raw.split_once('|').ok_or(format!("bestiary table line {no}: bad filter image"))?;
                        let r: Vec<i32> = rect.split(',').map(|x| x.parse::<i32>().map_err(|_| format!("bestiary table line {no}: bad image rectangle"))).collect::<Result<Vec<i32>, String>>()?;
                        if r.len() != 4 {
                            return Err(format!("bestiary table line {no}: image rectangle has {} numbers", r.len()));
                        }
                        Some((unescape(name), [r[0], r[1], r[2], r[3]]))
                    }
                };
                table.filters.push(TableFilter { name: unescape(field(&f, 3, no)?), forced, fits, image });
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
    /// The client's entries for one tracker state. `row` is the tracker row of an NPC type (`tracker[net id]`), the default when the
    /// row is missing.
    pub fn entries_in(&self, row: &dyn Fn(i32) -> TrackerRow) -> Vec<EntryIn> {
        self.entries_in_world(row, None)
    }

    /// [`entries_in`](Self::entries_in) for a world with known cavern types (`cavern`, see [`cavern_monster_types`]).
    pub fn entries_in_world(&self, row: &dyn Fn(i32) -> TrackerRow, cavern: Option<&[i32]>) -> Vec<EntryIn> {
        self.entries
            .iter()
            .map(|e| {
                let unlock = leaf_unlock(&e.rule, e.net_ids.first().copied(), row, cavern).unwrap_or(e.unlock_static);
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

    /// The filters as the screen takes them (with the dump's image, when it gave one).
    pub fn filter_inputs(&self) -> Vec<FilterIn> {
        self.filters.iter().map(|f| FilterIn { name: f.name.clone(), forced_display: f.forced, image: f.image.clone() }).collect()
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
        let row = |id: i32| TrackerRow { kills: if id == 7 { 5 } else { 0 }, ..Default::default() };
        let e = t.entries_in(&row);
        assert_eq!(e[0].unlock, UnlockState::CanShowDropsWithoutDropRates);
        assert_eq!(e[0].hover_text, "Hover 3");
        assert!(e[0].unlocked_icon);
        // The critter keeps the dumped state (the fixture's static state 1) and its icon answers for that state.
        assert_eq!(e[1].unlock, UnlockState::CanShowPortraitOnly);
        assert_eq!(e[1].hover_text, "Bunny 1");
    }

    /// The tracker of the non-enemy rules: nearby for 5, 6 and 7 (a critter), chat with 9, kills 3 for 9 (the town NPC's row).
    fn rows(id: i32) -> TrackerRow {
        match id {
            5 | 6 | 7 => TrackerRow { kills: 0, nearby: true, chat: false },
            9 => TrackerRow { kills: 3, nearby: false, chat: true },
            _ => TrackerRow::default(),
        }
    }

    #[test]
    fn the_critter_and_the_town_rules_read_the_nearby_and_chat_flags() {
        // CritterUICollectionInfoProvider: 4 when the sample was nearby before, else 0 (Critter provider, Main.BestiaryTracker.Sights).
        assert_eq!(leaf_unlock(&Rule::Critter, Some(5), &rows, None), Some(UnlockState::CanShowDropsWithDropRates));
        assert_eq!(leaf_unlock(&Rule::Critter, Some(8), &rows, None), Some(UnlockState::NotKnownAtAll));
        // TownNPCUICollectionInfoProvider: 4 when the NPC was chatted with (Chats), not by its sighting.
        assert_eq!(leaf_unlock(&Rule::Town, Some(9), &rows, None), Some(UnlockState::CanShowDropsWithDropRates));
        assert_eq!(leaf_unlock(&Rule::Town, Some(5), &rows, None), Some(UnlockState::NotKnownAtAll));
        assert_eq!(leaf_unlock(&Rule::Town, None, &rows, None), None, "no net id: the entry keeps its static state");
    }

    #[test]
    fn the_gold_critter_is_the_best_of_its_critters_and_needs_one_of_the_gold_set() {
        // Gold 6 with normal 5 nearby: the best is 4, and the gold set {7} is nearby too.
        let gold = Rule::Gold { gold: 6, normal: vec![5], set: vec![7] };
        assert_eq!(leaf_unlock(&gold, Some(6), &rows, None), Some(UnlockState::CanShowDropsWithDropRates));
        // The set {8} is not nearby: GoldCritterUICollectionInfoProvider gives 0 (TryFindingOneGoldCritterThatIsAlreadyUnlocked).
        let no_set = Rule::Gold { gold: 6, normal: vec![5], set: vec![8] };
        assert_eq!(leaf_unlock(&no_set, Some(6), &rows, None), Some(UnlockState::NotKnownAtAll));
        // No critter nearby at all: 0.
        let none = Rule::Gold { gold: 1, normal: vec![2], set: vec![7] };
        assert_eq!(leaf_unlock(&none, Some(1), &rows, None), Some(UnlockState::NotKnownAtAll));
    }

    #[test]
    fn the_highest_of_multiple_is_the_best_sub_provider_and_the_salamander_is_the_kill_rule() {
        // HighestOfMultipleUICollectionInfoProvider: the max of the providers (a town NPC with chat beats a critter's 0).
        let high = Rule::Highest(vec![Rule::Critter, Rule::Town]);
        assert_eq!(leaf_unlock(&high, Some(9), &rows, None), Some(UnlockState::CanShowDropsWithDropRates));
        // Salamander: the kill thresholds of its own kill count (3 kills of 10 needed).
        assert_eq!(leaf_unlock(&Rule::Salamander { needed: 10 }, Some(9), &rows, None), Some(UnlockState::CanShowStats), "3 kills of 10: fifth is 2, so stats (Main.cs common thresholds)");
    }

    /// Plan 72, 10a.9 follow-up round 3, item 4: vanilla's `SalamanderShellyDadUICollectionInfoProvider` (cited on the enum). In the
    /// world (the entry's net id is one of the world's cavern types) the entry keeps its own kill rule; out of the world the state is
    /// the lowest of the cavern types' kill states (`NPC.cavernMonsterType`, drawn from the world id).
    #[test]
    fn the_salamander_follows_the_world_s_cavern_types() {
        let rows = |id: i32| TrackerRow { kills: if id == 495 { 10 } else { 0 }, nearby: false, chat: false };
        let rule = Rule::Salamander { needed: 10 };
        let world = [494, 495, 496, 497, 498, 499];
        assert_eq!(leaf_unlock(&rule, Some(495), &rows, Some(&world)), Some(UnlockState::CanShowDropsWithDropRates), "in the world: its own kills");
        assert_eq!(leaf_unlock(&rule, Some(300), &rows, Some(&world)), Some(UnlockState::NotKnownAtAll), "out of the world: the lowest cavern state (494 has no kills)");
        let all_seen = [495, 495, 495, 495, 495, 495];
        assert_eq!(leaf_unlock(&rule, Some(300), &rows, Some(&all_seen)), Some(UnlockState::CanShowDropsWithDropRates), "every cavern type killed: the lowest is full");
        assert_eq!(leaf_unlock(&rule, Some(300), &rows, None), Some(UnlockState::NotKnownAtAll), "no world: the kill rule alone");
    }

    #[test]
    fn the_cavern_types_are_the_vanilla_ranges_and_repeat_for_one_world() {
        let a = cavern_monster_types(123_456);
        assert_eq!(a, cavern_monster_types(123_456), "a function of the world id only");
        for (k, &v) in a.iter().enumerate() {
            assert!((494..507).contains(&v), "cavern type {v} at {k} outside 494..507");
        }
        // Each of the two rows draws from one of the three ranges: row 0 and row 1 never take the same range (num != num2).
        let range = |v: i32| if v < 496 { 0 } else if v < 498 { 1 } else { 2 };
        assert_ne!(range(a[0]), range(a[3]), "the two rows use different ranges (vanilla while num == num2)");
    }

    /// Plan 72, 10a.9 round 3 item 3: the `R` records (the info payloads) parse into their entries, one value per kind.
    #[test]
    fn the_info_payloads_parse_into_their_entries() {
        let text = format!(
            "{}\nR\t0\t0\tS\t5\t18\t0\t6\t0.25\t0.5\t1\nR\t0\t1\tT\tBestiary.Flavor\nR\t0\t2\tD\t74\t1\t2\t0.5\t0\nR\t0\t3\tN\tSpawn.Key\t3\t4\nR\t0\t4\tA\t2\n",
            fixture()
        );
        let t = parse(&text).unwrap();
        let p = &t.entries[0].payloads;
        assert_eq!(p.len(), 5);
        assert_eq!(p[0], (0, InfoPayload::Stats { npc_id: 5, life_max: 18, defense: 0, damage: 6, knockback: 0.25, monetary: 0.5, hide: true }));
        assert_eq!(p[1], (1, InfoPayload::Flavor("Bestiary.Flavor".into())));
        assert_eq!(p[2], (2, InfoPayload::Drop { item: 74, stack_min: 1, stack_max: 2, rate: 0.5, conditions: 0 }));
        assert_eq!(p[3], (3, InfoPayload::Spawn { key: "Spawn.Key".into(), frame: [3, 4] }));
        assert_eq!(p[4], (4, InfoPayload::Rare(2)));
        assert!(parse(&format!("{}\nR\t0\t0\tZ\t1\n", fixture())).is_err(), "an unknown payload letter is an error");
    }

    #[test]
    fn the_rule_text_parses_into_the_provider_rules() {
        assert_eq!(parse_rule("critter", 1), Ok(Rule::Critter));
        assert_eq!(parse_rule("town", 1), Ok(Rule::Town));
        assert_eq!(parse_rule("common:1:50", 1), Ok(Rule::Common { quick: true, needed: 50 }));
        assert_eq!(parse_rule("gold:6:5,4:7,8", 1), Ok(Rule::Gold { gold: 6, normal: vec![5, 4], set: vec![7, 8] }));
        assert_eq!(parse_rule("gold:6::", 1), Ok(Rule::Gold { gold: 6, normal: vec![], set: vec![] }));
        assert_eq!(parse_rule("highest:common:0:10|critter", 1), Ok(Rule::Highest(vec![Rule::Common { quick: false, needed: 10 }, Rule::Critter])));
        assert_eq!(parse_rule("static", 1), Ok(Rule::Static));
        assert!(parse_rule("mystery", 1).is_err());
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
