//! The in-world info accessories, builder toggles and settings button inputs, produced from the v43 snapshot (plan 70, 8c2c part 2,
//! decisions 24 and 26). The layers (`trs_ui::inworld`) take these as data; this module is the producer.
//!
//! What comes from the snapshot: `PlayerSnap` (the accessory flags, hide toggles, chest and sign, the kill count, the fishing
//! conditions, the wire and builder bools, `extraAccessory`, `armor` and `dye`), `WorldSnap` (time, moon, eclipse and blood moon,
//! surface layers, the weather, the ore finder's scan) and the NPC rows (`rarity`, `damage`, `friendly`, `dontCountMe`, `lifeMax`).
//!
//! What the client keeps, as vanilla does (`DrawInfoAccs` writes them on each draw): the critter guide's and the third eye's
//! counters and numbers ([`CritterKept`], [`ThirdEyeKept`]). They are advanced only when their line is the one drawn, as in vanilla.
//!
//! What is NOT produced here (named stops, plan 70 '8c2c'): the stopwatch speed (its movement and water inputs are not in the
//! snapshot) and the DPS meter (the hit damage feed is not in the snapshot). The text of each line is composed by the layer driver
//! (the language strings are not in this module); this module gives the typed line and its numbers.

use terraria_rs::sim::snapshot::{
    EntitySnap, PlayerSnap, WorldSnap, SNAP_EVENT_BLOOD_MOON, SNAP_EVENT_ECLIPSE, SNAP_EVENT_EXPERT, SNAP_EVENT_MASTER_MODE,
    SNAP_NPC, SNAP_NPC_FLAG_DONT_COUNT_ME, SNAP_NPC_FLAG_FRIENDLY, SNAP_PROJECTILE, SNAP_STATUS_PROJ_BOBBER,
};
use trs_ui::inworld::{BuilderGates, InfoPlayer, InfoWorld};

/// vanilla `InitData.MaxNPCs` (InitData.cs 5).
pub const MAX_NPCS: i32 = 200;
/// `DrawInfoAccs`: the critter guide's search radius, px (Main.cs 48058, `num11`).
pub const CRITTER_RADIUS: f32 = 1300.0;
/// `DrawInfoAccs`: the third eye's search radius, px (Main.cs 48151, `num14`).
pub const THIRD_EYE_RADIUS: f32 = 2000.0;
/// `DrawInfoAccs`: the fish finder's warning bait (Main.cs 48001).
pub const FISH_WARNING_BAIT: i32 = 2673;

/// `Player.hideInfo`, `accWatch` and the other accessory flags, the chest and the sign, and the player's box (the snapshot row).
pub fn info_player(p: &PlayerSnap, row: &EntitySnap) -> InfoPlayer {
    let hide = p.hide_info;
    let mut hide_info = [false; 13];
    for (k, h) in hide_info.iter_mut().enumerate() {
        *h = hide[k] != 0;
    }
    InfoPlayer {
        acc_watch: p.acc_watch,
        acc_watch_time: p.acc_watch_time,
        acc_depth_meter: p.acc_depth_meter,
        acc_compass: p.acc_compass,
        acc_calendar: p.acc_calendar != 0,
        acc_weather_radio: p.acc_weather_radio != 0,
        acc_stopwatch: p.acc_stopwatch != 0,
        acc_ore_finder: p.acc_ore_finder != 0,
        acc_fish_finder: p.acc_fish_finder != 0,
        acc_jar_of_souls: p.acc_jar_of_souls != 0,
        acc_dream_catcher: p.acc_dream_catcher != 0,
        acc_critter_guide: p.acc_critter_guide != 0,
        acc_third_eye: p.acc_third_eye != 0,
        hide_info,
        position: [row.x, row.y],
        width: row.width,
        height: row.height,
        chest: p.chest,
        sign: p.sign,
    }
}

/// The world values of the info accessories: `Main.time`, `dayTime`, `moonPhase`, the blood moon and eclipse (event bits), the
/// surface and rock layers. The world's size is the loaded world's (not in the snapshot), given by the caller.
pub fn info_world(w: &WorldSnap, max_tiles_x: i32, max_tiles_y: i32) -> InfoWorld {
    let flags = w.event_flags;
    InfoWorld {
        time: w.time,
        day_time: w.day_time != 0,
        moon_phase: w.moon_phase,
        blood_moon: flags & SNAP_EVENT_BLOOD_MOON != 0,
        eclipse: flags & SNAP_EVENT_ECLIPSE != 0,
        world_surface: w.world_surface,
        rock_layer: w.rock_layer,
        max_tiles_x,
        max_tiles_y,
    }
}

/// The builder toggles' gates (`InfoAccMechShowWires`, `autoPaint`, `autoActuator`, `unlockedBiomeTorches`).
pub fn builder_gates(p: &PlayerSnap) -> BuilderGates {
    BuilderGates {
        info_acc_mech_show_wires: p.info_acc_mech_show_wires != 0,
        auto_paint: p.auto_paint != 0,
        auto_actuator: p.auto_actuator != 0,
        unlocked_biome_torches: p.unlocked_biome_torches != 0,
    }
}

/// `Player.builderAccStatus` (12 entries, each 0 to 3).
pub fn builder_status(p: &PlayerSnap) -> [u8; 12] {
    p.builder_acc_status
}

/// `Player.GetAmountOfExtraAccessorySlotsToShow()` (0 to 2) with the game-menu flag false (in the game). `IsItemSlotUnlockedAndUsable`
/// for slots 8 and 18 is `extraAccessory && expertMode`; for slots 9 and 19 it is `masterMode`. The demon heart slot shows when it is
/// unlocked or has an item in armor 8 or 18 or a dye in dye 8 (`CanDemonHeartAccessoryBeShown`); the master slot the same with 9 and 19.
pub fn extra_accessory_slots(p: &PlayerSnap, expert: bool, master: bool) -> i32 {
    let armor = p.armor;
    let dye = p.dye;
    let unlocked = |slot: usize| match slot {
        8 | 18 => p.extra_accessory != 0 && expert,
        9 | 19 => master,
        _ => true,
    };
    let shows = |slot: usize| {
        if !unlocked(slot) && armor[slot] <= 0 && armor[slot + 10] <= 0 {
            dye[slot] > 0
        } else {
            true
        }
    };
    shows(8) as i32 + shows(9) as i32
}

/// The flags `extra_accessory_slots` needs from the world: `Main.expertMode` and `Main.masterMode` (event bits 0 and 37).
pub fn difficulty_flags(w: &WorldSnap) -> (bool, bool) {
    (w.event_flags & SNAP_EVENT_EXPERT != 0, w.event_flags & SNAP_EVENT_MASTER_MODE != 0)
}

/// The NPC rows and the player's centre, the inputs of the critter guide and third eye scans.
fn center_of(e: &EntitySnap) -> [f32; 2] {
    let (x, y, w, h) = (e.x, e.y, e.width, e.height);
    [x + w as f32 / 2.0, y + h as f32 / 2.0]
}

/// `(npc.Center - player.Center).Length() < radius`, in float like vanilla's `Vector2`.
fn within(npc: &EntitySnap, player: [f32; 2], radius: f32) -> bool {
    let c = center_of(npc);
    let (dx, dy) = (c[0] - player[0], c[1] - player[1]);
    (dx * dx + dy * dy).sqrt() < radius
}

fn npc_rows(rows: &[EntitySnap]) -> impl Iterator<Item = &EntitySnap> {
    rows.iter().filter(|e| e.kind == SNAP_NPC)
}

/// The critter guide's counter and number (`accCritterGuideCounter`, `accCritterGuideNumber`, bytes): the client keeps them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CritterKept {
    pub counter: u8,
    pub number: u8,
}

/// What the critter guide line shows: none ("No rare creatures nearby") or the NPC's slot (its name is the driver's text; the gold
/// colour of `DrawInfoAccs_AdjustInfoTextColorsForNPC` is the driver's too).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CritterLine {
    None,
    Npc(i32),
}

/// `DrawInfoAccs`' critter guide (Main.cs 48056-48090). On a counter of 0 the scan runs: the active NPC with the highest `rarity`
/// (above 0) within 1300 px, the first slot on a tie; the counter is set to 15 and the number to the slot (`(byte)-1` is 255 when none).
/// Otherwise the counter counts down and the kept number is shown.
pub fn critter_guide(kept: &mut CritterKept, rows: &[EntitySnap], player: [f32; 2]) -> CritterLine {
    let num13: i32 = if kept.counter == 0 {
        kept.counter = 15;
        let mut best_rarity = 0;
        let mut pick = -1;
        for npc in npc_rows(rows) {
            let idx = npc.index;
            let rarity = npc.rarity;
            if idx < MAX_NPCS && rarity > best_rarity && within(npc, player, CRITTER_RADIUS) {
                pick = idx;
                best_rarity = rarity;
            }
        }
        kept.number = pick as u8;
        pick
    } else {
        kept.counter -= 1;
        kept.number as i32
    };
    if num13 >= 0 && num13 < MAX_NPCS {
        if let Some(npc) = npc_rows(rows).find(|e| e.index == num13) {
            if npc.rarity > 0 {
                return CritterLine::Npc(num13);
            }
        }
    }
    CritterLine::None
}

/// The third eye's counter and number (`accThirdEyeCounter`, `accThirdEyeNumber`, bytes): the client keeps them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThirdEyeKept {
    pub counter: u8,
    pub number: u8,
}

/// What the third eye line shows: none ("No enemies nearby") or the count of enemies (1 reads "One enemy nearby").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThirdEyeLine {
    None,
    Count(i32),
}

/// `DrawInfoAccs`' third eye (Main.cs 48122-48150). On a counter of 0 the scan counts the active NPCs that are not friendly, have a
/// damage above 0, a lifeMax above 5, are not `dontCountMe` and are within 2000 px; the counter is set to 15. Otherwise the counter counts down.
pub fn third_eye(kept: &mut ThirdEyeKept, rows: &[EntitySnap], player: [f32; 2]) -> ThirdEyeLine {
    if kept.counter == 0 {
        kept.number = 0;
        kept.counter = 15;
        for npc in npc_rows(rows) {
            let flags = npc.npc_flags;
            if flags & SNAP_NPC_FLAG_FRIENDLY == 0
                && npc.npc_damage > 0
                && npc.life_max > 5
                && flags & SNAP_NPC_FLAG_DONT_COUNT_ME == 0
                && within(npc, player, THIRD_EYE_RADIUS)
            {
                kept.number = kept.number.wrapping_add(1);
            }
        }
    } else {
        kept.counter -= 1;
    }
    if kept.number != 0 {
        ThirdEyeLine::Count(kept.number as i32)
    } else {
        ThirdEyeLine::None
    }
}

/// Whether a bobber of the local player is in the world (the fish finder's `projectile[j].owner == myPlayer && bobber`).
pub fn bobber_out(rows: &[EntitySnap], slot: i32) -> bool {
    rows.iter().any(|e| e.kind == SNAP_PROJECTILE && e.owner as i32 == slot && e.status & SNAP_STATUS_PROJ_BOBBER != 0)
}

/// The fish finder's line. With a bobber out the line is the client's kept `displayedFishingInfo` (its text, last set when the bait
/// was not the warning bait). Otherwise the warning when the bait is the warning bait, else the power (`FinalFishingLevel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FishLine {
    Kept,
    Warning,
    Power(i32),
}

pub fn fish_line(p: &PlayerSnap, bobber: bool) -> FishLine {
    if bobber {
        FishLine::Kept
    } else if p.fish_bait_type == FISH_WARNING_BAIT {
        FishLine::Warning
    } else {
        FishLine::Power(p.fish_final_level)
    }
}

/// The ore finder's line: none ("No treasure nearby") or the ore type and its tile (the driver looks up the name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OreLine {
    None,
    Found { ore_type: i32, x: i32, y: i32 },
}

pub fn ore_line(w: &WorldSnap) -> OreLine {
    if w.best_ore_type <= 0 {
        OreLine::None
    } else {
        OreLine::Found { ore_type: w.best_ore_type, x: w.best_ore_x, y: w.best_ore_y }
    }
}

/// The jar of souls' line: none ("Kill count unavailable"; `lastCreatureHit <= 0`) or the banner and its kill count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TallyLine {
    None,
    Kill { banner: i32, count: i32 },
}

pub fn tally_line(p: &PlayerSnap) -> TallyLine {
    if p.last_creature_hit <= 0 {
        TallyLine::None
    } else {
        TallyLine::Kill { banner: p.last_creature_hit, count: p.last_creature_kill_count }
    }
}

/// The weather line's kind, in `DrawInfoAccs`' order (Main.cs 47870-47913).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherKind {
    Storm,
    HeavyRain,
    Rain,
    LightRain,
    Overcast,
    MostlyCloudy,
    Cloudy,
    Clear,
    PartlyCloudy,
}

/// The weather line: its kind, the wind in units (`(int)(windSpeedCurrent * 50)`), and the sandstorm: `happening` adds " +"; the text
/// becomes "Sandstorm" when `GlobalTimeWrappedHourly % 10 >= 5`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherLine {
    pub kind: WeatherKind,
    pub wind: i32,
    pub happening: bool,
    pub sandstorm_text: bool,
}

pub fn weather_line(w: &WorldSnap) -> WeatherLine {
    let rain = w.max_raining as f64;
    let clouds = w.num_clouds;
    let kind = if w.storm != 0 {
        WeatherKind::Storm
    } else if rain > 0.6 {
        WeatherKind::HeavyRain
    } else if rain >= 0.2 {
        WeatherKind::Rain
    } else if w.max_raining > 0.0 {
        WeatherKind::LightRain
    } else if w.cloud_bg_active > 0.0 {
        WeatherKind::Overcast
    } else if clouds > 90 {
        WeatherKind::MostlyCloudy
    } else if clouds > 55 {
        WeatherKind::Cloudy
    } else if clouds <= 15 {
        WeatherKind::Clear
    } else {
        WeatherKind::PartlyCloudy
    };
    let happening = w.sandstorm != 0;
    WeatherLine {
        kind,
        wind: (w.wind_speed * 50.0) as i32,
        happening,
        sandstorm_text: happening && w.global_time_wrapped_hourly % 10.0 >= 5.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::snapshot::{SNAP_PLAYER, SNAP_STATUS_PROJ_BOBBER};

    /// The probe's player box (`info_player` in trs_ui's tests/inworld2.rs): at (6000, 4500), 20 by 42.
    fn player_row() -> EntitySnap {
        EntitySnap { kind: SNAP_PLAYER, index: 0, x: 6000.0, y: 4500.0, width: 20, height: 42, ..EntitySnap::default() }
    }

    fn player_center() -> [f32; 2] {
        center_of(&player_row())
    }

    fn npc(index: i32, x: f32, y: f32, rarity: i32, damage: i32, life_max: i32, flags: u8) -> EntitySnap {
        EntitySnap {
            kind: SNAP_NPC,
            index,
            x,
            y,
            width: 20,
            height: 20,
            rarity,
            npc_damage: damage,
            life_max,
            npc_flags: flags,
            ..EntitySnap::default()
        }
    }

    /// The probe's `info_player` for the info states (trs_ui's tests/inworld2.rs). The snapshot carries the flags as bytes.
    fn info_player_snap(name: &str) -> PlayerSnap {
        let mut p = PlayerSnap { chest: -1, sign: -1, ..PlayerSnap::default() };
        if name.starts_with("info") {
            p.acc_watch = 3;
            p.acc_compass = 1;
            p.acc_depth_meter = 1;
            p.acc_calendar = 1;
            p.acc_stopwatch = 1;
            if name == "infoall" || name == "infohide" {
                p.acc_weather_radio = 1;
                p.acc_fish_finder = 1;
                p.acc_ore_finder = 1;
                p.acc_critter_guide = 1;
                p.acc_third_eye = 1;
                p.acc_jar_of_souls = 1;
                p.acc_dream_catcher = 1;
            }
            if name == "infoinv" || name == "infoinvhover" {
                p.acc_fish_finder = 1;
                p.hide_info[3] = 1;
            }
            if name == "infohide" {
                p.hide_info[0] = 1;
                p.hide_info[3] = 1;
            }
            if name == "infocal" {
                p.acc_stopwatch = 0;
                p.acc_compass = 0;
                p.acc_depth_meter = 0;
            }
        }
        p
    }

    #[test]
    fn info_player_gives_the_probe_states_flags_and_box() {
        // infoall: every line on, no hides.
        let all = info_player(&info_player_snap("infoall"), &player_row());
        assert!(all.acc_weather_radio && all.acc_fish_finder && all.acc_ore_finder && all.acc_critter_guide && all.acc_third_eye);
        assert!(all.acc_jar_of_souls && all.acc_dream_catcher && all.acc_stopwatch && all.acc_calendar);
        assert_eq!((all.acc_watch, all.acc_compass, all.acc_depth_meter), (3, 1, 1));
        assert!(all.hide_info.iter().all(|h| !h));
        assert_eq!((all.position, all.width, all.height, all.chest, all.sign), ([6000.0, 4500.0], 20, 42, -1, -1));
        // infohide: hide 0 and 3; infocal: stopwatch, compass and depth off.
        let hide = info_player(&info_player_snap("infohide"), &player_row());
        assert!(hide.hide_info[0] && hide.hide_info[3] && !hide.hide_info[1]);
        let cal = info_player(&info_player_snap("infocal"), &player_row());
        assert!(!cal.acc_stopwatch && cal.acc_compass == 0 && cal.acc_depth_meter == 0 && cal.acc_calendar);
        // The non-info states carry no accessory (the probe's default).
        let bare = info_player(&info_player_snap("builder"), &player_row());
        assert!(bare.acc_watch == 0 && !bare.acc_calendar && bare.acc_watch_time == 0.0);
    }

    #[test]
    fn info_world_gives_the_probe_clock_moon_and_layers() {
        let mut w = WorldSnap { time: 13500.0, day_time: 1, moon_phase: 3, world_surface: 300.0, rock_layer: 400.0, ..WorldSnap::default() };
        let day = info_world(&w, 8401, 2401);
        assert!(day.day_time && !day.blood_moon && !day.eclipse && day.moon_phase == 3);
        assert_eq!((day.time, day.world_surface, day.rock_layer, day.max_tiles_x, day.max_tiles_y), (13500.0, 300.0, 400.0, 8401, 2401));
        // infocal: night, blood moon, time 6000.
        w.day_time = 0;
        w.time = 6000.0;
        w.event_flags = SNAP_EVENT_BLOOD_MOON;
        let night = info_world(&w, 8401, 2401);
        assert!(!night.day_time && night.blood_moon && !night.eclipse);
    }

    #[test]
    fn builder_gates_and_status_give_the_probe_builder_states() {
        // builder and builderhover: every gate on and the probe's status array; builderfew: gates off.
        let on = PlayerSnap {
            info_acc_mech_show_wires: 1,
            auto_paint: 1,
            auto_actuator: 1,
            unlocked_biome_torches: 1,
            builder_acc_status: [0, 1, 0, 1, 1, 2, 3, 0, 1, 1, 1, 0],
            ..PlayerSnap::default()
        };
        let g = builder_gates(&on);
        assert!(g.info_acc_mech_show_wires && g.auto_paint && g.auto_actuator && g.unlocked_biome_torches);
        assert_eq!(builder_status(&on), [0, 1, 0, 1, 1, 2, 3, 0, 1, 1, 1, 0]);
        let off = builder_gates(&PlayerSnap::default());
        assert!(!off.info_acc_mech_show_wires && !off.auto_paint && !off.auto_actuator && !off.unlocked_biome_torches);
        assert_eq!(builder_status(&PlayerSnap::default()), [0; 12]);
    }

    #[test]
    fn extra_accessory_slots_follow_the_settings_button_rules() {
        // The probe states wear none: no slot to show (the probe passes 0).
        assert_eq!(extra_accessory_slots(&PlayerSnap::default(), false, false), 0);
        // The demon heart slot (8) is unlocked by extraAccessory in expert mode: it shows.
        let demon = PlayerSnap { extra_accessory: 1, ..PlayerSnap::default() };
        assert_eq!(extra_accessory_slots(&demon, true, false), 1);
        // Expert off: the slot is locked and empty, so it hides; a dye in dye 8 keeps it shown.
        assert_eq!(extra_accessory_slots(&demon, false, false), 0);
        let dyed = PlayerSnap { dye: [0, 0, 0, 0, 0, 0, 0, 0, 5, 0], ..PlayerSnap::default() };
        assert_eq!(extra_accessory_slots(&dyed, false, false), 1);
        // Master mode unlocks slot 9 (the master accessory): it shows, and 9 and 8 together give 2.
        assert_eq!(extra_accessory_slots(&demon, true, true), 2);
        assert_eq!(extra_accessory_slots(&PlayerSnap::default(), false, true), 1);
        // An item in armor 18 counts as the slot being used (the vanity slot).
        let worn = PlayerSnap { armor: { let mut a = [0; 20]; a[18] = 4000; a }, ..PlayerSnap::default() };
        assert_eq!(extra_accessory_slots(&worn, false, false), 1);
        let (expert, master) = difficulty_flags(&WorldSnap { event_flags: SNAP_EVENT_EXPERT | SNAP_EVENT_MASTER_MODE, ..WorldSnap::default() });
        assert!(expert && master);
    }

    #[test]
    fn critter_guide_and_third_eye_match_the_probe_none_lines_and_keep_their_counters() {
        // No NPCs: "No rare creatures nearby" (infoall, critter) and "No enemies nearby" (third eye), with the counters set as vanilla.
        let mut critter = CritterKept::default();
        assert_eq!(critter_guide(&mut critter, &[], player_center()), CritterLine::None);
        assert_eq!(critter, CritterKept { counter: 15, number: 255 });
        let mut eye = ThirdEyeKept::default();
        assert_eq!(third_eye(&mut eye, &[], player_center()), ThirdEyeLine::None);
        assert_eq!(eye, ThirdEyeKept { counter: 15, number: 0 });
        // A rare creature (rarity 2) near (slot 3) and a rarer one far away (slot 7, 2000 px off): the near one is picked.
        let rows = [npc(3, 6040.0, 4500.0, 2, 0, 0, 0), npc(7, 8000.0, 4500.0, 5, 0, 0, 0)];
        let mut c2 = CritterKept::default();
        assert_eq!(critter_guide(&mut c2, &rows, player_center()), CritterLine::Npc(3));
        // The counter counts down and the number is kept until the next scan.
        assert_eq!(critter_guide(&mut c2, &rows, player_center()), CritterLine::Npc(3));
        assert_eq!(c2.counter, 14);
        // Third eye: a hostile (damage 9, life 40) counts; a friendly one, one with damage 0, one with life 5 and one not counted do not.
        let mixed = [
            npc(1, 6040.0, 4500.0, 0, 9, 40, 0),
            npc(2, 6040.0, 4500.0, 0, 9, 40, SNAP_NPC_FLAG_FRIENDLY),
            npc(4, 6040.0, 4500.0, 0, 0, 40, 0),
            npc(5, 6040.0, 4500.0, 0, 9, 5, 0),
            npc(6, 6040.0, 4500.0, 0, 9, 40, SNAP_NPC_FLAG_DONT_COUNT_ME),
            npc(8, 9000.0, 4500.0, 0, 9, 40, 0),
        ];
        let mut e2 = ThirdEyeKept::default();
        assert_eq!(third_eye(&mut e2, &mixed, player_center()), ThirdEyeLine::Count(1));
    }

    #[test]
    fn fishing_bobber_ore_tally_and_weather_match_the_probe_lines() {
        // infoall: "0 Fishing Power" with no bait and no bobber; the warning bait (2673) gives the warning.
        let plain = PlayerSnap::default();
        assert_eq!(fish_line(&plain, bobber_out(&[], 0)), FishLine::Power(0));
        let warn = PlayerSnap { fish_bait_type: FISH_WARNING_BAIT, ..PlayerSnap::default() };
        assert_eq!(fish_line(&warn, false), FishLine::Warning);
        // A bobber of the local player (owner 0) keeps the displayed text; another player's bobber does not count.
        let bob = EntitySnap { kind: SNAP_PROJECTILE, index: 4, owner: 0, status: SNAP_STATUS_PROJ_BOBBER, ..EntitySnap::default() };
        assert!(bobber_out(&[bob], 0));
        assert!(!bobber_out(&[bob], 1));
        assert_eq!(fish_line(&plain, true), FishLine::Kept);
        // infoall: "No treasure nearby" (BestOreType reset to -1 or 0); a found ore gives its tile.
        assert_eq!(ore_line(&WorldSnap { best_ore_type: -1, ..WorldSnap::default() }), OreLine::None);
        assert_eq!(ore_line(&WorldSnap::default()), OreLine::None);
        assert_eq!(ore_line(&WorldSnap { best_ore_type: 7, best_ore_x: 10, best_ore_y: 20, ..WorldSnap::default() }), OreLine::Found { ore_type: 7, x: 10, y: 20 });
        // infoall: "Kill count unavailable" (lastCreatureHit -1 by default).
        assert_eq!(tally_line(&PlayerSnap { last_creature_hit: -1, ..PlayerSnap::default() }), TallyLine::None);
        assert_eq!(tally_line(&PlayerSnap { last_creature_hit: 12, last_creature_kill_count: 3, ..PlayerSnap::default() }), TallyLine::Kill { banner: 12, count: 3 });
        // Weather, by vanilla's order: the thresholds on numClouds (the probe's own cloud count is not in its record, so this is the rule, not the probe line).
        let cloudy = WorldSnap { num_clouds: 95, ..WorldSnap::default() };
        assert_eq!(weather_line(&cloudy).kind, WeatherKind::MostlyCloudy);
        assert_eq!(weather_line(&WorldSnap { num_clouds: 60, ..WorldSnap::default() }).kind, WeatherKind::Cloudy);
        assert_eq!(weather_line(&WorldSnap { num_clouds: 10, ..WorldSnap::default() }).kind, WeatherKind::Clear);
        assert_eq!(weather_line(&WorldSnap { max_raining: 0.7, storm: 0, ..WorldSnap::default() }).kind, WeatherKind::HeavyRain);
        assert_eq!(weather_line(&WorldSnap { storm: 1, max_raining: 0.7, ..WorldSnap::default() }).kind, WeatherKind::Storm);
        // The wind is (int)(windSpeedCurrent * 50): 0.36 gives 18, -0.2 gives -10; a sandstorm after the 5-second half adds the text.
        assert_eq!(weather_line(&WorldSnap { wind_speed: 0.36, ..WorldSnap::default() }).wind, 18);
        assert_eq!(weather_line(&WorldSnap { wind_speed: -0.2, ..WorldSnap::default() }).wind, -10);
        let sand = weather_line(&WorldSnap { sandstorm: 1, global_time_wrapped_hourly: 7.0, ..WorldSnap::default() });
        assert!(sand.happening && sand.sandstorm_text);
    }
}
