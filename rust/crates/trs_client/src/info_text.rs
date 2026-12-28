//! Plan 72, 10a.5 pass 4 (layer 2): the text of the info accessories (`DrawInfoAccs`, Main.cs 47791-48372). The layer
//! (`trs_ui::inworld::info_accessories`) takes the labels ([`InfoLabels`]) and one `other(num)` text per line; this module builds
//! both from `trs_lang` (the `GameUI.*` keys) and `Lang.inter[95..106]` (the hover labels), and composes the line texts from the
//! producers of [`crate::info_inputs`].
//!
//! Lines NOT composed here (they return `None`, so the layer draws the icon and no text): the fish finder while a bobber is out
//! (vanilla keeps `displayedFishingInfo`, a client value not in the snapshot), the stopwatch (its speed comes from the player's
//! movement history, not in the snapshot), the DPS meter (the hit damage feed is not in the snapshot) and the jar of souls' kill
//! line (`BannerSystem.BannerToNPC` and `GetKillCount`, not ported). These are the named gaps of the layer's status in plan 72.
//! The ore finder's name is the map legend's (`trs_lang::map_legend`, plan 72 10a.6 follow-up item 4).

use std::collections::BTreeMap;

use terraria_rs::content_sets::npc::IS_GOLD_CRITTER;
use terraria_rs::sim::snapshot::{EntitySnap, PlayerSnap, Snapshot};
use trs_lang::data::Localization;
use trs_ui::inworld::{InfoLabels, InfoOther};

use crate::host_link::HostBanners;

use crate::info_inputs::{
    bobber_out, critter_guide, fish_line, ore_line, tally_line, third_eye, weather_line, CritterKept, CritterLine, FishLine,
    OreLine, ThirdEyeKept, ThirdEyeLine, WeatherKind, WeatherLine,
};

/// The info accessories' client-kept values (vanilla's `Main` and `Player` fields the draw writes; see plan 72 pass 6 for the list).
#[derive(Clone, Debug)]
pub struct InfoKept {
    /// `accCritterGuideCounter`/`Number` (`Player`), advanced when the critter line is drawn.
    pub critter: CritterKept,
    /// `accThirdEyeCounter`/`Number` (`Player`), advanced when the third eye line is drawn.
    pub third_eye: ThirdEyeKept,
    /// `displayedFishingInfo` (`Player`, Main.cs 48002): the fishing power text, kept for the draws with a bobber out.
    pub displayed_fishing_info: String,
    /// `speedSlice[60]` (`Player`, Player.cs 1393): the stopwatch's speed history, advanced when the stopwatch line is drawn.
    pub speed_slice: [f32; 60],
}

impl Default for InfoKept {
    fn default() -> Self {
        InfoKept { critter: CritterKept::default(), third_eye: ThirdEyeKept::default(), displayed_fishing_info: String::new(), speed_slice: [0.0; 60] }
    }
}

/// `Math.Round(double)` (to even at a half): the stopwatch's shown speed.
fn round_half_even(x: f64) -> f64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 {
        2.0 * (x / 2.0).round()
    } else {
        r
    }
}

/// The stopwatch's speed (`DrawInfoAccs`, Main.cs 48140-48197): the velocity's length over the last `1 + 6 |v|` ticks (the slice
/// is shifted and the rest of it takes the average), scaled to mph, and divided by 4 in honey and by 2 when wet. The terms the
/// snapshot does not carry are treated as absent (named gaps in plan 72 pass 6): the instant movement of the frame, the down dash,
/// the slime mount's extra Y term, merman, trident, shimmer and ignore water. `mount_43` is `mount.Type == 43` with the mount on.
pub fn stopwatch_speed(slice: &mut [f32; 60], velocity: [f32; 2], mount_43: bool, wet: bool, honey_wet: bool) -> f64 {
    let mut v = velocity;
    if mount_43 && velocity[1] != 0.0 {
        v[1] += velocity[1];
    }
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    let n = ((1.0 + len * 6.0) as i32).clamp(1, 60) as usize;
    for i in (1..n).rev() {
        slice[i] = slice[i - 1];
    }
    slice[0] = len;
    let mut sum = 0.0f32;
    for (m, s) in slice.iter_mut().enumerate() {
        if m < n {
            sum += *s;
        } else {
            *s = sum / n as f32;
        }
    }
    let mut speed = sum / n as f32 * 216000.0f32 / 42240.0f32;
    if honey_wet {
        speed /= 4.0;
    } else if wet {
        speed /= 2.0;
    }
    f64::from(speed)
}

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
    /// The builder toggles' texts (Main.cs 48429-48680).
    pub builder: trs_ui::inworld::BuilderLabels,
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
        let inter = &loc.legacy_values("inter").ok_or("no legacy interface table")?;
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
        let g = |k: &str| loc.manager.get_text_value(k).unwrap_or_default();
        let on_off = |k: &str| ["On", "Off"].map(|e| g(&format!("GameUI.{k}{e}")));
        let builder = trs_ui::inworld::BuilderLabels {
            ruler: on_off("Ruler"),
            mech_ruler: on_off("MechanicalRuler"),
            actuation: on_off("ActuationDevice"),
            paint_sprayer: on_off("PaintSprayer"),
            wire_mode: [g("GameUI.WireModeForced"), g("GameUI.WireModeNormal")],
            wire_names: ["RedWires", "BlueWires", "GreenWires", "YellowWires", "Actuators"].map(|k| g(&format!("Game.{k}"))),
            wire_states: ["Bright", "Normal", "Faded", "Hidden"].map(|k| g(&format!("GameUI.{k}"))),
            block_replacer: on_off("BlockReplacer"),
            torch_swapper: on_off("TorchSwapper"),
        };
        Ok(InfoTexts { labels, builder, text })
    }

    fn get(&self, k: &str) -> String {
        self.text.get(k).cloned().unwrap_or_default()
    }
}

/// `{0}` replaced by the argument (the layer's `fmt1`; vanilla formats `Language.GetTextValue(key, arg)` the same way for ints).
fn fmt1(template: &str, arg: impl std::fmt::Display) -> String {
    template.replace("{0}", &arg.to_string())
}

/// `Language.GetTextValue("GameUI.OreDetected", Lang.GetMapObjectName(...))` (Main.cs 48030): the template with the ore's legend name
/// (the placeholder when the generated table is absent).
pub fn ore_detected_text(template: &str, legend: Option<&trs_lang::map_legend::MapLegend>, tile: i32) -> String {
    fmt1(template, trs_lang::map_legend::ore_text(legend, tile))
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

/// The jar of souls' kill line (Main.cs 48111-48119): `Lang.GetNPCNameValue(BannerToNPC(lastCreatureHit)) + ": " +
/// BannerSystem.GetKillCount(lastCreatureHit)`. The kill count is the banner block's (`HostBanners::kill_count`, zero with no block).
pub fn kill_line(banner: i32, banners: Option<&HostBanners>, npc_name: &dyn Fn(i32) -> String) -> String {
    use terraria_rs::item::modded::{VANILLA_BANNERS, VANILLA_NPCS};
    // The banners of mods' NPCs are named; how many of them fell only the game knows.
    if banner >= VANILLA_BANNERS {
        return npc_name(banner - VANILLA_BANNERS + VANILLA_NPCS);
    }
    let npc = trs_ui::banner_tables::banner_to_npc(banner);
    let kills = banners.and_then(|b| b.kill_count.get(banner as usize).copied()).unwrap_or(0);
    format!("{}: {}", npc_name(npc), kills)
}

/// The composed text of the line `num` (the layer's `other(num)`), or `None` where the port cannot compose it (see the module
/// note) or vanilla shows no text. `kept` is the critter guide's and the third eye's client counters (advanced only when their line
/// is drawn, as vanilla). `npc_name` gives the name of an NPC type (`NPC.GivenOrTypeName`, the type name for a critter). `banners` is
/// the banner block (the jar of souls' kill counts).
#[allow(clippy::too_many_arguments)]
pub fn info_other(
    t: &InfoTexts,
    snap: &Snapshot,
    p: &PlayerSnap,
    row: &EntitySnap,
    kept: &mut InfoKept,
    num: usize,
    npc_name: &dyn Fn(i32) -> String,
    banners: Option<&HostBanners>,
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
                FishLine::Kept => text(kept.displayed_fishing_info.clone(), false, false),
                FishLine::Warning => text(t.get("GameUI.FishingWarning"), false, false),
                FishLine::Power(level) => {
                    let s = fmt1(&t.get("GameUI.FishingPower"), level);
                    kept.displayed_fishing_info = s.clone();
                    text(s, false, false)
                }
            }
        }
        // Third eye (Main.cs 48095-48099).
        5 => match third_eye(&mut kept.third_eye, &snap.entities, center) {
            ThirdEyeLine::None => text(t.get("GameUI.NoEnemiesNearby"), true, false),
            ThirdEyeLine::Count(1) => text(t.get("GameUI.OneEnemyNearby"), false, false),
            ThirdEyeLine::Count(n) => text(fmt1(&t.get("GameUI.EnemiesNearby"), n), false, false),
        },
        // Jar of souls (Main.cs 48111-48119): the "none" text, or the banner's NPC and its kill count.
        6 => match tally_line(p) {
            crate::info_inputs::TallyLine::None => text(t.get(NO_KILL_COUNT), true, false),
            crate::info_inputs::TallyLine::Kill { banner, .. } => text(kill_line(banner, banners, npc_name), false, false),
        },
        // Stopwatch (Main.cs 48140-48197): the speed history is kept here; see `stopwatch_speed` for the terms not carried.
        9 => {
            let mount_43 = p.mount_active != 0 && p.mount_type == 43;
            let speed = stopwatch_speed(&mut kept.speed_slice, [row.velocity_x, row.velocity_y], mount_43, p.wet != 0, p.honey_wet != 0);
            text(fmt1(&t.get("GameUI.Speed"), round_half_even(speed) as i64), false, false)
        }
        // Ore finder (Main.cs 48012 and 48030): none, or `GameUI.OreDetected` with the ore's legend name (item 4 of plan 72's follow-up).
        10 => match ore_line(&snap.world) {
            OreLine::None => text(t.get("GameUI.NoTreasureNearby"), true, false),
            OreLine::Found { ore_type, .. } => text(ore_detected_text(&t.get("GameUI.OreDetected"), trs_lang::map_legend::built_in(), ore_type), false, false),
        },
        // Critter guide (Main.cs 48067 and 48076-48080): none, or the NPC's name (gold for the gold critters).
        11 => match critter_guide(&mut kept.critter, &snap.entities, center) {
            CritterLine::None => text(t.get("GameUI.NoRareCreatures"), true, false),
            CritterLine::Npc(slot) => {
                let ty = snap.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_NPC && e.index == slot).map(terraria_rs::item::modded::npc_of)?;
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

    /// The jar of souls' kill line (Main.cs 48111-48119): `BannerToNPC(1)` is 102 (`banner_tables`), so banner 1's line names NPC 102 and
    /// shows the block's kill count for banner 1; with no block the count is 0.
    #[test]
    fn the_jar_line_names_the_banners_npc_and_its_kill_count() {
        let mut kills = vec![0i32; 293];
        kills[1] = 7;
        let b = HostBanners { claimable: vec![0; 293], new_banner: vec![false; 293], kill_count: kills };
        let name = |n: i32| format!("npc{n}");
        assert_eq!(kill_line(1, Some(&b), &name), "npc102: 7");
        assert_eq!(kill_line(1, None, &name), "npc102: 0");
        // Banner 2 is NPC 250 (its kill count is 0 here).
        assert_eq!(kill_line(2, Some(&b), &name), "npc250: 0");
    }

    #[test]
    fn fmt1_replaces_the_argument() {
        assert_eq!(fmt1("{0}' East", 12), "12' East");
        assert_eq!(fmt1("Fishing Power {0}", -3), "Fishing Power -3");
    }

    #[test]
    fn the_ore_line_names_the_ore_from_the_legend() {
        let l = trs_lang::map_legend::MapLegend::parse("6\t0\tIron\n").unwrap();
        assert_eq!(ore_detected_text("{0} detected", Some(&l), 6), "Iron detected");
        assert_eq!(ore_detected_text("{0} detected", None, 6), format!("{} detected", trs_lang::map_legend::ORE_PLACEHOLDER));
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

    /// Hand-built cases of the stopwatch: at rest the speed is 0; at a steady 2 px a tick the slice fills with it and the speed is
    /// `2 * 216000 / 42240` = 10.2 (shown 10); the wet divisor halves it.
    #[test]
    fn stopwatch_speed_hand_cases() {
        let mut slice = [0.0f32; 60];
        assert_eq!(stopwatch_speed(&mut slice, [0.0, 0.0], false, false, false), 0.0);
        let mut slice = [0.0f32; 60];
        let mut last = 0.0;
        for _ in 0..60 {
            last = stopwatch_speed(&mut slice, [2.0, 0.0], false, false, false);
        }
        assert_eq!(round_half_even(last), 10.0);
        let mut wet = [0.0f32; 60];
        let mut w = 0.0;
        for _ in 0..60 {
            w = stopwatch_speed(&mut wet, [2.0, 0.0], false, true, false);
        }
        assert!((w - last / 2.0).abs() < 1e-3, "wet halves the speed");
    }

    #[test]
    fn round_is_to_even_at_a_half() {
        assert_eq!(round_half_even(2.5), 2.0);
        assert_eq!(round_half_even(3.5), 4.0);
        assert_eq!(round_half_even(2.4), 2.0);
        assert_eq!(round_half_even(2.6), 3.0);
    }
}
