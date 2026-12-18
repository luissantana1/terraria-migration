//! Plan 72, 10a.5 pass 4 (layer 2): the text of the info accessories (`DrawInfoAccs`, Main.cs 47791-48372). The layer
//! (`trs_ui::inworld::info_accessories`) takes the labels ([`InfoLabels`]) and one `other(num)` text per line; this module builds
//! both from `trs_lang` (the `GameUI.*` keys) and `Lang.inter[95..106]` (the hover labels), and composes the line texts from the
//! producers of [`crate::info_inputs`].
//!
//! Lines NOT composed here (they return `None`, so the layer draws the icon and no text): the fish finder while a bobber is out
//! (vanilla keeps `displayedFishingInfo`, a client value not in the snapshot), the stopwatch (its speed comes from the player's
//! movement history, not in the snapshot), the DPS meter (the hit damage feed is not in the snapshot), the ore finder's name
//! (`Lang.GetMapObjectName` of the tile's lookup, not ported) and the jar of souls' kill line (`BannerSystem.BannerToNPC` and
//! `GetKillCount`, not ported). These are the named gaps of the layer's status in plan 72.

use std::collections::BTreeMap;

use terraria_rs::content_sets::npc::IS_GOLD_CRITTER;
use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, Snapshot};
use trs_lang::data::Localization;
use trs_ui::inworld::{InfoLabels, InfoOther};

use crate::info_inputs::{
    bobber_out, critter_guide, fish_line, ore_line, tally_line, third_eye, weather_line, CritterKept, CritterLine, FishLine,
    OreLine, ThirdEyeKept, ThirdEyeLine, WeatherKind, WeatherLine,
};

/// The `GameUI` keys of the info accessories (`Language.GetTextValue`). A `{0}` in a template is the argument.
pub const KEYS: [&str; 39] = [
    "GameUI.TimeAtMorning",
    "GameUI.TimePastMorning",
    "GameUI.FullMoon",
    "GameUI.WaningGibbous",
    "GameUI.ThirdQuarter",
    "GameUI.WaningCrescent",
    "GameUI.NewMoon",
    "GameUI.WaxingCrescent",
    "GameUI.FirstQuarter",
    "GameUI.WaxingGibbous",
    "GameUI.CompassEast",
    "GameUI.CompassCenter",
    "GameUI.CompassWest",
    "GameUI.Depth",
    "GameUI.DepthLevel",
    "GameUI.LayerUnderworld",
    "GameUI.LayerCaverns",
    "GameUI.LayerUnderground",
    "GameUI.LayerSpace",
    "GameUI.LayerSurface",
    "GameUI.Storm",
    "GameUI.HeavyRain",
    "GameUI.Rain",
    "GameUI.LightRain",
    "GameUI.Overcast",
    "GameUI.MostlyCloudy",
    "GameUI.Cloudy",
    "GameUI.Clear",
    "GameUI.PartlyCloudy",
    "GameUI.EastWind",
    "GameUI.WestWind",
    "GameUI.Sandstorm",
    "GameUI.FishingPower",
    "GameUI.FishingWarning",
    "GameUI.NoTreasureNearby",
    "GameUI.NoRareCreatures",
    "GameUI.EnemiesNearby",
    "GameUI.OneEnemyNearby",
    "GameUI.NoEnemiesNearby",
];

/// `GameUI.NoKillCount` is the jar line's "none" text; the list above keeps the others in one table.
pub const NO_KILL_COUNT: &str = "GameUI.NoKillCount";
/// `GameUI.NoEnemiesNearby` etc. are read from the table; the entries count is checked by the test.
const EXTRA_KEYS: [&str; 1] = [NO_KILL_COUNT];

/// `Lang.inter[95..106]` (the hover labels) by line number: `hover[num]`. Index 8 is unused by the layer.
const HOVER_INTER: [usize; 13] = [95, 96, 97, 98, 99, 100, 101, 102, usize::MAX, 103, 104, 105, 106];

/// The info accessories' strings, read once from the loaded English tables.
#[derive(Clone, Debug)]
pub struct InfoTexts {
    pub labels: InfoLabels,
    text: BTreeMap<&'static str, String>,
}

impl InfoTexts {
    /// Reads every key (a missing key is an error: vanilla has them all) and the hover labels from `Lang.inter`.
    pub fn from_localization(loc: &Localization) -> Result<Self, String> {
        let mut text = BTreeMap::new();
        for k in KEYS.iter().chain(EXTRA_KEYS.iter()).copied() {
            let v = loc.manager.get_text_value(k).map_err(|e| format!("{k}: {e:?}"))?;
            text.insert(k, v);
        }
        let inter = loc.lang.legacy.get("inter").ok_or("no legacy interface table")?;
        let get_inter = |i: usize| inter.get(i).cloned().ok_or_else(|| format!("LegacyInterface.{i} missing"));
        let hover: [String; 13] = std::array::from_fn(|n| {
            if HOVER_INTER[n] == usize::MAX {
                String::new()
            } else {
                get_inter(HOVER_INTER[n]).unwrap_or_default()
            }
        });
        let t = |k: &str| text.get(k).cloned().unwrap_or_default();
        let labels = InfoLabels {
            time_am: t("GameUI.TimeAtMorning"),
            time_pm: t("GameUI.TimePastMorning"),
            moon_phases: [
                t("GameUI.FullMoon"),
                t("GameUI.WaningGibbous"),
                t("GameUI.ThirdQuarter"),
                t("GameUI.WaningCrescent"),
                t("GameUI.NewMoon"),
                t("GameUI.WaxingCrescent"),
                t("GameUI.FirstQuarter"),
                t("GameUI.WaxingGibbous"),
            ],
            compass_east: t("GameUI.CompassEast"),
            compass_center: t("GameUI.CompassCenter"),
            compass_west: t("GameUI.CompassWest"),
            depth: t("GameUI.Depth"),
            depth_level: t("GameUI.DepthLevel"),
            layer_underworld: t("GameUI.LayerUnderworld"),
            layer_caverns: t("GameUI.LayerCaverns"),
            layer_underground: t("GameUI.LayerUnderground"),
            layer_space: t("GameUI.LayerSpace"),
            layer_surface: t("GameUI.LayerSurface"),
            hover,
        };
        Ok(InfoTexts { labels, text })
    }

    fn get(&self, k: &str) -> String {
        self.text.get(k).cloned().unwrap_or_default()
    }
}

/// `{0}` replaced by the argument (the layer's `fmt1`; vanilla formats `Language.GetTextValue(key, arg)` the same way for ints).
fn fmt1(template: &str, arg: impl std::fmt::Display) -> String {
    template.replace("{0}", &arg.to_string())
}

/// The weather line's text (Main.cs 47883-47935): the kind, then the wind (east for a negative wind, west for a positive one), and
/// the sandstorm (its text replaces the line when `GlobalTimeWrappedHourly % 10 >= 5`) with " +" while it happens.
pub fn weather_text(t: &InfoTexts, line: WeatherLine) -> String {
    let kind = match line.kind {
        WeatherKind::Storm => "GameUI.Storm",
        WeatherKind::HeavyRain => "GameUI.HeavyRain",
        WeatherKind::Rain => "GameUI.Rain",
        WeatherKind::LightRain => "GameUI.LightRain",
        WeatherKind::Overcast => "GameUI.Overcast",
        WeatherKind::MostlyCloudy => "GameUI.MostlyCloudy",
        WeatherKind::Cloudy => "GameUI.Cloudy",
        WeatherKind::Clear => "GameUI.Clear",
        WeatherKind::PartlyCloudy => "GameUI.PartlyCloudy",
    };
    let mut text = t.get(kind);
    if line.wind < 0 {
        text += &fmt1(&t.get("GameUI.EastWind"), line.wind.abs());
    } else if line.wind > 0 {
        text += &fmt1(&t.get("GameUI.WestWind"), line.wind);
    }
    if line.happening {
        if line.sandstorm_text {
            text = t.get("GameUI.Sandstorm");
        }
        text += " +";
    }
    text
}

/// The composed text of the line `num` (the layer's `other(num)`), or `None` where the port cannot compose it (see the module
/// note) or vanilla shows no text. `kept` is the critter guide's and the third eye's client counters (advanced only when their line
/// is drawn, as vanilla). `npc_name` gives the name of an NPC type (`NPC.GivenOrTypeName`, the type name for a critter).
pub fn info_other(
    t: &InfoTexts,
    snap: &Snapshot,
    p: &PlayerSnap,
    row: &EntitySnap,
    kept: &mut (CritterKept, ThirdEyeKept),
    num: usize,
    npc_name: &dyn Fn(i32) -> String,
) -> Option<InfoOther> {
    let center = [row.x + row.width as f32 / 2.0, row.y + row.height as f32 / 2.0];
    let text = |s: String, dim: bool, gold: bool| Some(InfoOther { text: s, dim, gold });
    match num {
        // Weather radio (Main.cs 47883).
        1 => text(weather_text(t, weather_line(&snap.world)), false, false),
        // Fish finder (Main.cs 47996-48004): the power, or the warning bait. The kept text while a bobber is out is not composed.
        2 => {
            let bobber = bobber_out(&snap.entities, 0);
            match fish_line(p, bobber) {
                FishLine::Kept => None,
                FishLine::Warning => text(t.get("GameUI.FishingWarning"), false, false),
                FishLine::Power(level) => text(fmt1(&t.get("GameUI.FishingPower"), level), false, false),
            }
        }
        // Third eye (Main.cs 48095-48099).
        5 => match third_eye(&mut kept.1, &snap.entities, center) {
            ThirdEyeLine::None => text(t.get("GameUI.NoEnemiesNearby"), true, false),
            ThirdEyeLine::Count(1) => text(t.get("GameUI.OneEnemyNearby"), false, false),
            ThirdEyeLine::Count(n) => text(fmt1(&t.get("GameUI.EnemiesNearby"), n), false, false),
        },
        // Jar of souls (Main.cs 48111): the "none" text; the kill line needs the banner table (not composed).
        6 => match tally_line(p) {
            crate::info_inputs::TallyLine::None => text(t.get(NO_KILL_COUNT), true, false),
            crate::info_inputs::TallyLine::Kill { .. } => None,
        },
        // Stopwatch (Main.cs 48197): the speed is not in the snapshot.
        9 => None,
        // Ore finder (Main.cs 48012 and 48030): none, or the ore's name (not composed).
        10 => match ore_line(&snap.world) {
            OreLine::None => text(t.get("GameUI.NoTreasureNearby"), true, false),
            OreLine::Found { .. } => None,
        },
        // Critter guide (Main.cs 48067 and 48076-48080): none, or the NPC's name (gold for the gold critters).
        11 => match critter_guide(&mut kept.0, &snap.entities, center) {
            CritterLine::None => text(t.get("GameUI.NoRareCreatures"), true, false),
            CritterLine::Npc(slot) => {
                let ty = snap.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_NPC && e.index == slot).map(|e| e.type_)?;
                let gold = IS_GOLD_CRITTER.get(ty) != 0;
                text(npc_name(ty), false, gold)
            }
        },
        // DPS meter (Main.cs 48128-48133): the damage feed is not in the snapshot.
        12 => None,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_distinct_and_counted() {
        let set: std::collections::BTreeSet<&str> = KEYS.iter().copied().collect();
        assert_eq!(set.len(), KEYS.len());
        assert!(KEYS.len() + EXTRA_KEYS.len() == 40);
    }

    #[test]
    fn fmt1_replaces_the_argument() {
        assert_eq!(fmt1("{0}' East", 12), "12' East");
        assert_eq!(fmt1("Fishing Power {0}", -3), "Fishing Power -3");
    }

    #[test]
    fn hover_map_skips_index_eight() {
        assert_eq!(HOVER_INTER[8], usize::MAX);
        assert_eq!(HOVER_INTER[9], 103);
        assert_eq!(HOVER_INTER[12], 106);
    }

    /// The English strings the layer's compare fixture shows (`inworld2_infoall_*`: "No enemies nearby", "Kill count unavailable",
    /// "No treasure nearby", "No rare creatures nearby", "Mostly Cloudy") equal the loaded tables. Skipped without the install.
    #[test]
    fn real_english_strings_match_the_fixture_texts() {
        let Some(dir) = trs_assets::root::data_dir().map(|d| d.join("lang").join("en-US")) else { return };
        let Ok(loc) = trs_lang::data::load_english(&dir) else { return };
        let t = InfoTexts::from_localization(&loc).expect("every info key");
        assert_eq!(t.get("GameUI.NoEnemiesNearby"), "No enemies nearby");
        assert_eq!(t.get(NO_KILL_COUNT), "Kill count unavailable");
        assert_eq!(t.get("GameUI.NoTreasureNearby"), "No treasure nearby");
        assert_eq!(t.get("GameUI.NoRareCreatures"), "No rare creatures nearby");
        let mostly = WeatherLine { kind: WeatherKind::MostlyCloudy, wind: 0, happening: false, sandstorm_text: false };
        assert_eq!(weather_text(&t, mostly), "Mostly Cloudy");
        assert_eq!(t.labels.time_am, t.get("GameUI.TimeAtMorning"));
        assert!(!t.labels.hover[1].is_empty() && t.labels.hover[8].is_empty());
    }
}
