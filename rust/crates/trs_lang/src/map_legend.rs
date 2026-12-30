//! Plan 72, 10a.6 follow-up (item 4, user decision 4, 2026-12-18): the map legend names, `Lang.GetMapObjectName(id)` of vanilla,
//! for the station requirement line of a recipe (`Recipe.GetRequiredTileName`, `Main.GetRecipeRequirementsText`, Main.cs 43098) and
//! the ore finder's name (`GameUI.OreDetected`, Main.cs 48030; not ported yet).
//!
//! What vanilla does: `Lang.BuildMapAtlas` (Lang.cs 585-) fills `_mapLegendCache` with one `LocalizedText` per map lookup id, each
//! from a `MapObject.*` key or an item name (`itemNameCache`). The lookup id is `MapHelper.TileToLookup(tile, option)`, so the
//! table here is keyed by (tile, option): the style of [`required_tile_name`] (`Recipe.GetRequiredTileStyle`: 1 for the altar,
//! tile 26, in a crimson world, else 0).
//!
//! The table is NOT in the repository: `tools/gen-map-legend.sh` dumps it from the game's runtime (the lang probe writes
//! `maplegend.tsv`, one line per non-empty name: tile, option, the escaped text; `\\`, `\n`, `\r`, `\t`, `\uXXXX`). `build.rs` copies
//! `src/map_legend.tsv` when it exists. Without it, [`built_in`] is `None`, the station name is [`STATION_PLACEHOLDER`], and the
//! table-dependent tests skip ([`tables_present`] tells which).

use std::collections::HashMap;
use std::sync::OnceLock;

static BLOB: &str = include_str!(concat!(env!("OUT_DIR"), "/map_legend.tsv"));

/// The station name when the table is absent (a clean build): a stated placeholder, not a guessed English name.
pub const STATION_PLACEHOLDER: &str = "(station)";

/// The legend names by (tile, option).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapLegend {
    names: HashMap<(i32, i32), String>,
}

impl MapLegend {
    /// Parses the dump (one line per name: tile, option, escaped text; a blank line is skipped).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut names = HashMap::new();
        for (n, line) in text.lines().enumerate() {
            if line.is_empty() {
                continue;
            }
            let mut fields = line.splitn(3, '\t');
            let tile = fields.next().and_then(|x| x.parse::<i32>().ok()).ok_or_else(|| format!("map legend line {}: no tile", n + 1))?;
            let option = fields.next().and_then(|x| x.parse::<i32>().ok()).ok_or_else(|| format!("map legend line {}: no option", n + 1))?;
            let text = unescape(fields.next().ok_or_else(|| format!("map legend line {}: no text", n + 1))?)
                .map_err(|e| format!("map legend line {}: {e}", n + 1))?;
            names.insert((tile, option), text);
        }
        Ok(Self { names })
    }

    /// The legend name of (tile, option), `Lang.GetMapObjectName(MapHelper.TileToLookup(tile, option))`; `None` when vanilla's is empty.
    pub fn name(&self, tile: i32, option: i32) -> Option<&str> {
        self.names.get(&(tile, option)).map(String::as_str)
    }

    /// The number of names.
    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// The inverse of the probe's `Esc`: `\\`, `\n`, `\r`, `\t` and `\uXXXX`.
fn unescape(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                let v = u32::from_str_radix(&hex, 16).map_err(|_| format!("bad \\u escape {hex:?}"))?;
                out.push(char::from_u32(v).unwrap_or('\u{FFFD}'));
            }
            other => return Err(format!("bad escape {other:?}")),
        }
    }
    Ok(out)
}

static LEGEND: OnceLock<Option<MapLegend>> = OnceLock::new();

/// The built-in table (the generated file), parsed once. `None` when the file was absent at build time (a clean build).
pub fn built_in() -> Option<&'static MapLegend> {
    if !tables_present() {
        return LEGEND.get()?.as_ref();
    }
    LEGEND.get_or_init(|| MapLegend::parse(BLOB).ok()).as_ref()
}

/// Whether the generated table is in this build.
pub fn tables_present() -> bool {
    !BLOB.trim().is_empty()
}

/// What `Lang.BuildMapAtlas` names the crafting stations by: (tile, option) and the item.
const STATIONS: [(i32, i32, i32); 34] = [
    (13, 0, 31), (17, 0, 33), (18, 0, 36), (77, 0, 221), (86, 0, 332), (94, 0, 352), (96, 0, 345), (101, 0, 354), (106, 0, 363), (114, 0, 398), (125, 0, 487), (133, 0, 524),
    (133, 1, 1221), (134, 0, 525), (134, 1, 1220), (215, 0, 966), (217, 0, 995), (218, 0, 996), (220, 0, 998), (228, 0, 1120), (243, 0, 1430), (247, 0, 1551), (283, 0, 2172),
    (300, 0, 2192), (301, 0, 2193), (302, 0, 2194), (303, 0, 2195), (304, 0, 2196), (305, 0, 2197), (306, 0, 2198), (307, 0, 2203), (308, 0, 2204), (412, 0, 3549), (622, 0, 5008),
];
const STATION_KEYS: [(i32, i32, &str); 3] = [(16, 0, "MapObject.Anvil"), (26, 0, "MapObject.DemonAltar"), (26, 1, "MapObject.CrimsonAltar")];

/// A build without the generated table: the stations at least get their names, from the texts. Called once, when those are there.
pub fn name_stations(texts: &crate::manager::LanguageManager, lang: &crate::names::Lang) {
    if tables_present() || LEGEND.get().is_some() {
        return;
    }
    let items = STATIONS.iter().map(|&(tile, option, item)| (tile, option, lang.item_name(texts, item).key().to_string()));
    let names = items.chain(STATION_KEYS.iter().map(|k| (k.0, k.1, k.2.to_string())));
    let names = names.filter_map(|(tile, option, key)| Some(((tile, option), texts.get_text_value(&key).ok().filter(|t| !t.is_empty())?))).collect();
    let _ = LEGEND.set(Some(MapLegend { names }));
}

/// `Recipe.GetRequiredTileName(tile)` (Recipe.cs 16823): the legend name of the station's tile at `GetRequiredTileStyle` (1 for
/// the altar, tile 26, in a crimson world, else 0). `None` when there is no table or the name is empty.
pub fn required_tile_name(legend: Option<&MapLegend>, tile: i32, crimson: bool) -> Option<&str> {
    let option = if tile == 26 && crimson { 1 } else { 0 };
    legend?.name(tile, option)
}

/// The station's name for the requirement line: the legend's, or [`STATION_PLACEHOLDER`] when there is none.
pub fn station_text(legend: Option<&MapLegend>, tile: i32, crimson: bool) -> String {
    required_tile_name(legend, tile, crimson).unwrap_or(STATION_PLACEHOLDER).to_string()
}

/// The placeholder of an ore's name when the table is absent.
pub const ORE_PLACEHOLDER: &str = "(ore)";

/// The ore finder's name (Main.cs 48030: `Lang.GetMapObjectName(MapHelper.TileToLookup(tile, baseOption))` with `baseOption` 0 for an
/// ore: ores have one option, `TileID.Sets` gives no other): the legend's, or [`ORE_PLACEHOLDER`].
pub fn ore_text(legend: Option<&MapLegend>, tile: i32) -> String {
    legend.and_then(|l| l.name(tile, 0)).unwrap_or(ORE_PLACEHOLDER).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "16\t0\tAnvil\n26\t0\tDemon Altar\n26\t1\tCrimson Altar\n4\t0\tTorch\n4\t1\tTorch\n9\t0\tA\\tB\\u0001\\\\\n";

    #[test]
    fn a_fixture_parses_by_tile_and_option_with_the_escapes_undone() {
        let l = MapLegend::parse(FIXTURE).unwrap();
        assert_eq!(l.len(), 6);
        assert_eq!(l.name(16, 0), Some("Anvil"));
        assert_eq!(l.name(4, 1), Some("Torch"));
        assert_eq!(l.name(9, 0), Some("A\tB\u{1}\\"), "\\t, \\u0001 and \\\\ are decoded");
        assert_eq!(l.name(16, 1), None, "no option 1 for the anvil");
        assert_eq!(l.name(17, 0), None, "a tile with no legend name");
    }

    #[test]
    fn a_malformed_dump_is_an_error() {
        assert!(MapLegend::parse("x\t0\tA\n").unwrap_err().contains("no tile"));
        assert!(MapLegend::parse("1\t0\n").unwrap_err().contains("no text"));
        assert!(MapLegend::parse("1\t0\tA\\q\n").unwrap_err().contains("escape"));
        assert!(MapLegend::parse("").unwrap().is_empty());
    }

    #[test]
    fn the_altar_uses_option_one_in_a_crimson_world_and_zero_otherwise() {
        let l = MapLegend::parse(FIXTURE).unwrap();
        assert_eq!(required_tile_name(Some(&l), 26, true), Some("Crimson Altar"));
        assert_eq!(required_tile_name(Some(&l), 26, false), Some("Demon Altar"));
        assert_eq!(required_tile_name(Some(&l), 16, true), Some("Anvil"), "other stations ignore the world");
    }

    #[test]
    fn with_no_table_the_station_is_the_placeholder() {
        assert_eq!(required_tile_name(None, 16, false), None);
        assert_eq!(station_text(None, 16, false), STATION_PLACEHOLDER);
        let l = MapLegend::parse(FIXTURE).unwrap();
        assert_eq!(station_text(Some(&l), 16, false), "Anvil");
        assert_eq!(station_text(Some(&l), 17, false), STATION_PLACEHOLDER, "a tile with no name uses the placeholder");
    }

    #[test]
    fn the_ore_name_is_the_legend_name_at_option_zero_or_the_placeholder() {
        let l = MapLegend::parse("6\t0\tIron\n").unwrap();
        assert_eq!(ore_text(Some(&l), 6), "Iron");
        assert_eq!(ore_text(Some(&l), 7), ORE_PLACEHOLDER);
        assert_eq!(ore_text(None, 6), ORE_PLACEHOLDER);
    }

    #[test]
    fn the_generated_table_when_it_is_in_the_build() {
        if !tables_present() {
            eprintln!("skipped: src/map_legend.tsv is absent (tools/gen-map-legend.sh writes it)");
            return;
        }
        let l = built_in().unwrap();
        assert!(l.len() > 100, "the dump has about 450 names, got {}", l.len());
        assert_eq!(l.name(16, 0), Some("Anvil"));
        assert_eq!(l.name(26, 1), Some("Crimson Altar"));
    }
}
