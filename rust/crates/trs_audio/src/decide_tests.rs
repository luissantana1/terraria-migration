//! Scene tests for 8h6a-b: each expected music id is traced by hand from `pristine/Terraria/Main.cs` (line in the comment),
//! not from the Rust ladder. Geometry of the base scene: a small world (4200 x 1200 tiles, `worldSurface` 350,
//! `rockLayer` 480, so the surface line is `Center.Y < 350 * 16 + 540 = 6140`, the rock line `480 * 16 + 540 = 8220`,
//! `UnderworldLayer * 16 = 16000`), a 1920 x 1080 screen with the scan centre in its middle, in the open middle of the map
//! (`oceanDepths` false), no zone, clear sky, day.

use crate::backend::fake::SeededRandom;
use crate::backend::AudioRandom;
use crate::decide_music::{decide, decide_new_music, MusicDecideState};
use crate::decide_music_tow::decide_on_tow_music;
use crate::env::Vec2;
use crate::music_scene::{MusicScene, SceneNpc};
use crate::music_state::{MusicState, TitleMusicStyle};
use crate::update_audio::Decider;

/// A random stream that replays a script and counts the calls.
struct Script {
    values: Vec<i32>,
    maxes: Vec<i32>,
}

impl Script {
    fn new(values: &[i32]) -> Script {
        Script { values: values.to_vec(), maxes: Vec::new() }
    }
}

impl AudioRandom for Script {
    fn next_int(&mut self, max: i32) -> i32 {
        self.maxes.push(max);
        if self.values.is_empty() {
            panic!("unexpected draw");
        }
        self.values.remove(0)
    }
    fn next_range(&mut self, _min: i32, _max: i32) -> i32 {
        panic!("next_range is not used by the decide code")
    }
    fn next_float(&mut self) -> f32 {
        panic!("next_float is not used by the decide code")
    }
}

fn base() -> MusicScene {
    let mut s = MusicScene::default();
    s.screen_position = Vec2::new(32640.0, 4800.0);
    s.screen_width = 1920;
    s.screen_height = 1080;
    s.music_volume = 1.0;
    s.max_tiles_x = 4200;
    s.max_tiles_y = 1200;
    s.world_surface = 350.0;
    s.rock_layer = 480.0;
    s.day_time = true;
    s.time = 20000.0;
    s.is_async_load_complete = true;
    s.zones.center = Vec2::new(33600.0, 5340.0);
    s
}

/// Move the screen so the scan centre is at `cy` (the centre is the screen middle, 540 below the top) and at tile x.
fn at_y(s: &mut MusicScene, cy: f32) {
    s.screen_position.y = cy - 540.0;
    s.zones.center.y = cy;
}

fn ocean(s: &mut MusicScene) {
    // oceanDepths: x = (int)(2040 + 960) / 16 = 187 < 380 (WorldGen.cs 11008); y = 333 <= oceanLevel 455.
    s.screen_position.x = 2040.0;
    s.zones.center.x = 3000.0;
}

fn npc(kind: i32, x: f32, y: f32) -> SceneNpc {
    SceneNpc { active: true, kind, x, y, width: 20, height: 40, ..Default::default() }
}

fn run_new(s: &MusicScene, rng_values: &[i32]) -> i32 {
    let mut d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    run_new_with(s, &mut d, &mut st, rng_values, &|_| false)
}

fn run_new_with(s: &MusicScene, d: &mut MusicDecideState, st: &mut MusicState, rng: &[i32], playing: &dyn Fn(usize) -> bool) -> i32 {
    let mut r = Script::new(rng);
    decide_new_music(s, d, st, playing, &mut r);
    st.new_music
}

fn run_tow(s: &MusicScene) -> i32 {
    let d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    decide_on_tow_music(s, &d, &mut st);
    st.new_music
}

fn run_tow_storm(s: &MusicScene, storm: bool) -> i32 {
    let mut d = MusicDecideState::default();
    d.windy.should_use_storm_music = storm;
    let mut st = MusicState::new(105);
    decide_on_tow_music(s, &d, &mut st);
    st.new_music
}

#[test]
fn surface_day_and_night() {
    let mut s = base();
    // 13119-13135: day, clear: dayMusic 0 -> 1, neither 1 nor 18 playing (13124), rand.Next(2) == 0 (13126) -> 1.
    assert_eq!(run_new(&s, &[0]), 1);
    // rand.Next(2) == 1 -> 18 (13126-13131).
    assert_eq!(run_new(&s, &[1]), 18);
    // 13142-13155: night, not blood moon, no clouds -> 3 (13154).
    s.day_time = false;
    assert_eq!(run_new(&s, &[]), 3);
    // Blood moon night -> 2 (13146).
    s.blood_moon = true;
    assert_eq!(run_new(&s, &[]), 2);
}

#[test]
fn clouds_and_wind() {
    let mut s = base();
    // 13107-13116: day, cloudAlpha > 0, time < 10800 -> 59 (13111); later -> 19 (13115).
    s.cloud_alpha = 0.2;
    s.time = 5000.0;
    assert_eq!(run_new(&s, &[]), 59);
    s.time = 20000.0;
    assert_eq!(run_new(&s, &[]), 19);
    // Night with clouds -> 19 (13150).
    s.day_time = false;
    assert_eq!(run_new(&s, &[]), 19);
    // Windy day: the day pick still draws (13126), then 44 (13136-13138).
    let mut s = base();
    let mut d = MusicDecideState::default();
    d.windy.should_use_windy_day_music = true;
    let mut st = MusicState::new(105);
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[0], &|_| false), 44);
    assert_eq!(d.day_music, 1);
    // Storm on the surface (13067-13077): 52 (13076), with a blood moon 2 (13072).
    let mut d = MusicDecideState::default();
    d.windy.should_use_storm_music = true;
    let mut st = MusicState::new(105);
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[], &|_| false), 52);
    s.blood_moon = true;
    s.day_time = false;
    let mut st = MusicState::new(105);
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[], &|_| false), 2);
}

#[test]
fn space_underworld_ocean_depths() {
    let mut s = base();
    // 12861-12863: num5 < 1 -> day 42, night 15. At Center.Y 1000: (460 + 540) / 16 - 75 = -12.5, over 70 < 1.
    at_y(&mut s, 1000.0);
    assert_eq!(run_new(&s, &[]), 42);
    s.day_time = false;
    assert_eq!(run_new(&s, &[]), 15);
    // 12857-12859: Center.Y > 16000 -> 36 (before the space test).
    let mut s = base();
    at_y(&mut s, 16500.0);
    assert_eq!(run_new(&s, &[]), 36);
    // 13079-13098: ocean day 22, night 43 (13098), blood moon 2 (13083).
    let mut s = base();
    ocean(&mut s);
    assert_eq!(run_new(&s, &[]), 22);
    s.day_time = false;
    assert_eq!(run_new(&s, &[]), 43);
    s.blood_moon = true;
    assert_eq!(run_new(&s, &[]), 2);
}

#[test]
fn town_music() {
    let mut s = base();
    s.zones.town_npc_count = 3;
    // 12845-12847: flag23 and day, clear sky, not windy -> 46. Night -> 47 (12849-12851).
    assert_eq!(run_new(&s, &[]), 46);
    s.day_time = false;
    assert_eq!(run_new(&s, &[]), 47);
    // The shadow candle turns the town music off (12367): the plain night music plays.
    s.zones.zone_shadow_candle = true;
    assert_eq!(run_new(&s, &[]), 3);
    // Two town NPCs are not enough.
    let mut s = base();
    s.zones.town_npc_count = 2;
    assert_eq!(run_new(&s, &[0]), 1);
    // A graveyard removes it (12845 `!ZoneGraveyard`) -> graveyard 53 (12916).
    let mut s = base();
    s.zones.town_npc_count = 3;
    s.zones.zone_graveyard = true;
    assert_eq!(run_new(&s, &[]), 53);
    // Rain clouds on the surface (cloudAlpha != 0) turn the day town music off: day-with-clouds 19 (13115).
    let mut s = base();
    s.zones.town_npc_count = 3;
    s.cloud_alpha = 0.3;
    assert_eq!(run_new(&s, &[]), 19);
}

#[test]
fn biomes_surface_and_underground() {
    type Set = fn(&mut MusicScene);
    // (name, change, surface day, surface night, underground (Center.Y 6540) day, expected line)
    let rows: Vec<(&str, Set, i32, i32, i32)> = vec![
        // `ZoneCorrupt` (12877-12896): below the surface line 10 (12892), above it 8 (12896).
        ("corrupt", |s| s.zones.zone_corrupt = true, 8, 8, 10),
        // `ZoneCrimson` (12898-12907): 33 below (12903), 16 above (12907).
        ("crimson", |s| s.zones.zone_crimson = true, 16, 16, 33),
        // corruption and crimson with BloodTileCount > EvilTileCount: 33 / 16 (12883, 12887).
        ("both blood", |s| { s.zones.zone_corrupt = true; s.zones.zone_crimson = true; s.zones.blood_tile_count = 9; s.zones.evil_tile_count = 3 }, 16, 16, 33),
        // Equal counts are not greater: the corruption pair 8 / 10.
        ("both equal", |s| { s.zones.zone_corrupt = true; s.zones.zone_crimson = true; s.zones.blood_tile_count = 3; s.zones.evil_tile_count = 3 }, 8, 8, 10),
        // 12912 meteor 2.
        ("meteor", |s| s.zones.zone_meteor = true, 2, 2, 2),
        // 12916 graveyard 53.
        ("graveyard", |s| s.zones.zone_graveyard = true, 53, 53, 53),
        // 12920 underground desert 61 (before desert).
        ("ug desert", |s| { s.zones.zone_underground_desert = true; s.zones.zone_desert = true }, 61, 61, 61),
        // 12924 desert 21.
        ("desert", |s| s.zones.zone_desert = true, 21, 21, 21),
        // 12926-12965 jungle (not remix): day 7 (12961), night 55 (12965); Center.Y 6540 is above the rock line 8220.
        ("jungle", |s| s.zones.zone_jungle = true, 7, 55, 7),
        // 12967-12987 snow: below the surface line 20 (12978), else 14 (12987).
        ("snow", |s| s.zones.zone_snow = true, 14, 14, 20),
        // 12855 sandstorm 40.
        ("sandstorm", |s| s.zones.zone_sandstorm = true, 40, 40, 40),
        // 12843 shimmer 91.
        ("shimmer", |s| s.zones.zone_shimmer = true, 91, 91, 91),
        // 12871 dungeon 23.
        ("dungeon", |s| s.zones.zone_dungeon = true, 23, 23, 23),
        // 12867 wall 87 at the centre tile 26 (before the dungeon).
        ("lihzahrd wall", |s| { s.wall_at_center = Some(87); s.zones.zone_dungeon = true }, 26, 26, 26),
        // 12875 `bgStyle == 9` above the surface line, or `undergroundBackground == 2`: 29.
        ("glowing mushroom bg", |s| s.bg_style = 9, 29, 29, 0),
        ("ug bg 2", |s| s.underground_background = 2, 29, 29, 29),
    ];
    for (name, set, day_surface, night_surface, day_ug) in rows {
        let mut s = base();
        set(&mut s);
        // Underground rows that fall through to the generic cave pick need rand.Next(2) == 0 -> ugMusic 4 (13019-13023).
        assert_eq!(run_new(&s, &[]), day_surface, "{name} surface day");
        s.day_time = false;
        assert_eq!(run_new(&s, &[]), night_surface, "{name} surface night");
        s.day_time = true;
        at_y(&mut s, 6540.0);
        if name == "glowing mushroom bg" {
            // bgStyle 9 only counts above the surface line; underground it is the generic cave (4, draw 0).
            assert_eq!(run_new(&s, &[0]), 4, "{name} underground");
        } else {
            assert_eq!(run_new(&s, &[]), day_ug, "{name} underground");
        }
    }
}

#[test]
fn hallow_and_generic_underground() {
    // 13049-13065: day Hallow on the surface -> 9 (13065); night falls to the night ladder -> 3.
    let mut s = base();
    s.zones.zone_hallow = true;
    assert_eq!(run_new(&s, &[]), 9);
    s.day_time = false;
    assert_eq!(run_new(&s, &[]), 3);
    // Clouds on a Hallow day -> 19 (13057); storm -> 52 (13053).
    s.day_time = true;
    s.cloud_alpha = 0.2;
    assert_eq!(run_new(&s, &[]), 19);
    let mut d = MusicDecideState::default();
    d.windy.should_use_storm_music = true;
    let mut st = MusicState::new(105);
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[], &|_| false), 52);
    // Windy Hallow day -> 44 (13061).
    let mut s = base();
    s.zones.zone_hallow = true;
    let mut d = MusicDecideState::default();
    d.windy.should_use_windy_day_music = true;
    let mut st = MusicState::new(105);
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[], &|_| false), 44);
    // Underground Hallow -> 11 (13000).
    let mut s = base();
    s.zones.zone_hallow = true;
    at_y(&mut s, 6540.0);
    assert_eq!(run_new(&s, &[]), 11);
    // Generic cave: Center.Y 6540 >= 6140, not ocean; rand.Next(2) at 13019 picks 4 or 31.
    let mut s = base();
    at_y(&mut s, 6540.0);
    assert_eq!(run_new(&s, &[0]), 4);
    assert_eq!(run_new(&s, &[1]), 31);
    // An underground in the ocean (oceanDepths true) is the ocean music, not the cave (12990 `!oceanDepths` in the underground test, then 13098): 22.
    ocean(&mut s);
    assert_eq!(run_new(&s, &[]), 22);
}

#[test]
fn jungle_depths_and_hysteresis() {
    let mut s = base();
    s.zones.zone_jungle = true;
    // 12945-12949 (not remix): below rockLayer * 16 + 540 = 8220: 54 (12949; Center.Y 8240).
    at_y(&mut s, 8240.0);
    assert_eq!(run_new(&s, &[]), 54);
    // 12951-12953: between (480 - 50) * 16 + 540 = 7420 and 8220 the track 54 holds if it already plays.
    at_y(&mut s, 7500.0);
    let mut d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    st.new_music = 54;
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[], &|_| false), 54);
    assert_eq!(run_new(&s, &[]), 7);
    // 12957: storm above the surface line -> 52.
    let mut s = base();
    s.zones.zone_jungle = true;
    let mut d = MusicDecideState::default();
    d.windy.should_use_storm_music = true;
    let mut st = MusicState::new(105);
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[], &|_| false), 52);
}

#[test]
fn remix_world_rows() {
    let mut s = base();
    s.remix_world = true;
    // 13101-13103: remix surface -> day 42 / night 15.
    assert_eq!(run_new(&s, &[]), 42);
    s.day_time = false;
    assert_eq!(run_new(&s, &[]), 15);
    // remix jungle (12928-12944): above the surface line day 42 / night 15 (12940); below the rock line 7 (12932).
    let mut j = base();
    j.remix_world = true;
    j.zones.zone_jungle = true;
    assert_eq!(run_new(&j, &[]), 42);
    at_y(&mut j, 8240.0);
    assert_eq!(run_new(&j, &[]), 7);
    // Remix eclipse underground of the rock line -> 27 (12827); above the rock line the `!remixWorld` rule (12823) does not apply, so the remix day 42 (13103).
    let mut e = base();
    e.remix_world = true;
    e.eclipse = true;
    at_y(&mut e, 8240.0);
    assert_eq!(run_new(&e, &[]), 27);
    let mut e = base();
    e.remix_world = true;
    e.eclipse = true;
    assert_eq!(run_new(&e, &[]), 42);
    // Remix blood moon between the rock line and the underworld, no evil -> 2 (12835).
    let mut b = base();
    b.remix_world = true;
    b.blood_moon = true;
    b.day_time = false;
    at_y(&mut b, 8240.0);
    assert_eq!(run_new(&b, &[]), 2);
    // Remix snow underground below the rock line -> 14 (12974); between surface and rock -> 20 (12978).
    let mut n = base();
    n.remix_world = true;
    n.zones.zone_snow = true;
    at_y(&mut n, 8240.0);
    assert_eq!(run_new(&n, &[]), 14);
    at_y(&mut n, 6540.0);
    assert_eq!(run_new(&n, &[]), 20);
    // Remix pumpkin moon applies underground too (13158 `|| remixWorld`, 13159) -> 30.
    let mut p = base();
    p.remix_world = true;
    p.pumpkin_moon = true;
    at_y(&mut p, 8240.0);
    assert_eq!(run_new(&p, &[0]), 30);
}

#[test]
fn moons_eclipse_slime_rain_and_specials() {
    // 13158-13163: pumpkin moon 30 (13159) and snow moon 32 when screenPosition.Y / 16 (300) < worldSurface + 10 (360).
    let mut s = base();
    s.day_time = false;
    s.pumpkin_moon = true;
    assert_eq!(run_new(&s, &[]), 30);
    s.pumpkin_moon = false;
    s.snow_moon = true;
    assert_eq!(run_new(&s, &[]), 32);
    // Underground (screenPosition.Y / 16 = 375 >= 360) they do not apply: the cave pick stays.
    at_y(&mut s, 6540.0);
    assert_eq!(run_new(&s, &[0]), 4);
    // 12821-12823: eclipse above the surface line -> 27.
    let mut e = base();
    e.eclipse = true;
    assert_eq!(run_new(&e, &[]), 27);
    // 12829-12831: slime rain (48), not graveyard, not (blood moon at night), above the line -> 48.
    let mut r = base();
    r.slime_rain = true;
    assert_eq!(run_new(&r, &[]), 48);
    r.day_time = false;
    r.blood_moon = true;
    assert_eq!(run_new(&r, &[]), 2);
    r.zones.zone_graveyard = true;
    r.blood_moon = false;
    assert_eq!(run_new(&r, &[]), 53);
    // 12715 credits 89, 12719 torch god 101, 12807 rainbow boulder 102 / 103.
    let mut c = base();
    c.credits_event_ongoing = true;
    c.zones.in_torch_god_minigame = true;
    assert_eq!(run_new(&c, &[]), 89);
    c.credits_event_ongoing = false;
    assert_eq!(run_new(&c, &[]), 101);
    let mut b = base();
    b.should_play_rainbow_boulder_music = true;
    let mut d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    assert_eq!(run_new_with(&b, &mut d, &mut st, &[], &|_| false), 102);
    st.finished_rainbow_boulder_start = true;
    assert_eq!(run_new_with(&b, &mut d, &mut st, &[], &|_| false), 103);
    // A zero music volume gives newMusic 0 whatever the scene (12624-12626).
    let mut z = base();
    z.music_volume = 0.0;
    z.credits_event_ongoing = true;
    assert_eq!(run_new(&z, &[]), 0);
}

#[test]
fn npc_scan_table_each_type() {
    // (type, ai1, ai3, boss, expected). Surface forest day, the NPC at a distance in range of the 5000 radius.
    // Expected = the ladder line of the flag for the category (12394-12535 then 12715-12831).
    let rows: Vec<(i32, f32, f32, bool, i32)> = vec![
        (13, 0.0, 0.0, false, 99),  // cat 23 -> flag25 -> 12799 (99)
        (14, 0.0, 0.0, false, 99),
        (15, 0.0, 0.0, false, 99),
        (35, 0.0, 0.0, false, 104), // cat 24 -> flag26 (104)
        (36, 0.0, 0.0, false, 104),
        (26, 0.0, 0.0, false, 39),  // cat 11 -> flag12 -> 39
        (111, 0.0, 0.0, false, 39),
        (472, 0.0, 0.0, false, 39),
        (113, 0.0, 0.0, false, 12), // cat 2 -> flag3 -> 12
        (114, 0.0, 0.0, false, 12),
        (125, 0.0, 0.0, false, 97), // cat 21 -> flag21 -> 97
        (126, 0.0, 0.0, false, 97),
        (134, 0.0, 0.0, false, 92), // cat 18 -> flag18 -> 92
        (135, 0.0, 0.0, false, 92),
        (136, 0.0, 0.0, false, 92),
        (127, 0.0, 0.0, false, 98), // cat 22 -> flag22 -> 98
        (131, 0.0, 0.0, false, 98),
        (143, 0.0, 0.0, false, 13), // cat 3 -> flag4 -> 13
        (266, 0.0, 0.0, false, 13),
        (212, 0.0, 0.0, false, 35), // cat 8 -> flag9 -> 35
        (662, 0.0, 0.0, false, 35),
        (245, 0.0, 0.0, false, 17), // cat 4 -> flag5 -> 17
        (222, 0.0, 0.0, false, 96), // cat 5 -> flag6 -> 96
        (262, 0.0, 0.0, false, 24), // cat 6 -> flag7 -> 24
        (264, 0.0, 0.0, false, 24),
        (381, 0.0, 0.0, false, 37), // cat 9 -> flag10 -> 37
        (392, 0.0, 0.0, false, 37),
        (395, 0.0, 0.0, false, 37),
        (520, 0.0, 0.0, false, 37),
        (398, 0.0, 0.0, false, 38), // cat 7 -> flag8 -> 38
        (422, 0.0, 0.0, false, 34), // cat 10 -> flag11 -> 34
        (517, 0.0, 0.0, false, 34),
        (438, 1.0, 0.0, false, 94), // cat 20 when ai[1] == 1 (radius 1600) -> flag20 -> 94
        (379, 0.0, 0.0, false, 94), // ai[3] >= 0 (radius 1600)
        (439, 0.0, 0.0, false, 94), // cat 20, radius 5000
        (657, 0.0, 0.0, false, 56), // cat 13 -> flag14 -> 56
        (636, 0.0, 0.0, false, 57), // cat 14 -> flag15 -> 57
        (370, 0.0, 0.0, false, 58), // cat 15 -> flag16 -> 58
        (668, 0.0, 0.0, false, 90), // cat 16 -> flag2 -> 90
        (50, 0.0, 0.0, false, 93),  // cat 19 -> flag19 -> 93
        (552, 0.0, 0.0, false, 41), // old ones army -> cat 12 -> flag13 -> 41
        (578, 0.0, 0.0, false, 41),
        (548, 0.0, 0.0, false, 41),
        (4, 0.0, 0.0, true, 5),     // a boss with no table entry -> cat 1 -> flag -> 5
        (113, 0.0, 0.0, true, 12),  // a table entry wins over `boss`
    ];
    for (kind, ai1, ai3, boss, want) in rows {
        let mut s = base();
        // Centre at x 39000: 4000 px right of the screen's right edge (34560 - ... in range of 5000, not of 1600 for kinds
        // that use 1600: handled by placing those two cases nearer below).
        let near = kind == 438 || kind == 379;
        let x = if near { 35500.0 } else { 38990.0 };
        let mut n = npc(kind, x, 5000.0);
        n.ai = [0.0, ai1, 0.0, ai3];
        n.boss = boss;
        s.npcs.push(n);
        assert_eq!(run_new(&s, &[]), want, "type {kind}");
    }
    // Not in the table and not a boss: no effect -> surface day 1 (13126).
    let mut s = base();
    s.npcs.push(npc(1, 38990.0, 5000.0));
    assert_eq!(run_new(&s, &[0]), 1);
}

#[test]
fn npc_scan_range_and_first_hit() {
    // 12540-12542 (`Rectangle` and `Intersects`): the 5000 box around the NPC centre against the screen rectangle (32640..34560 x 4800..5880).
    // A 1600 box (438 with ai[1] == 1, 379 with ai[3] >= 0) at centre x 39000 has left edge 37400 >= 34560: out.
    let mut s = base();
    let mut n = npc(438, 38990.0, 5000.0);
    n.ai[1] = 1.0;
    s.npcs.push(n);
    assert_eq!(run_new(&s, &[0]), 1);
    // The same NPC with ai[1] != 1 is not in the table at all.
    let mut s = base();
    let mut n = npc(438, 35500.0, 5000.0);
    n.ai[1] = 0.0;
    s.npcs.push(n);
    assert_eq!(run_new(&s, &[0]), 1);
    // A moon lord 5000 + 1 px away on the right (box edge 34561 >= 34560) is out; 1 px nearer is in (Intersects is strict).
    let mut s = base();
    s.npcs.push(SceneNpc { active: true, kind: 398, x: 39560.0 - 10.0 + 0.0, y: 5000.0, width: 20, height: 40, ..Default::default() });
    // centre x = 39560, left = 34560: not < 34560.
    assert_eq!(run_new(&s, &[0]), 1);
    s.npcs[0].x = 39559.0 - 10.0;
    assert_eq!(run_new(&s, &[]), 38);
    // the `break` after the switch inside 12542's `if` ends the scan at the first intersecting NPC: [far moon lord, plantera in range, moon lord in range] -> plantera
    // (cat 6, 24), though the moon lord ranks higher in the ladder; only the first hit counts.
    let mut s = base();
    s.npcs.push(npc(398, 90000.0, 5000.0));
    s.npcs.push(npc(262, 38990.0, 5000.0));
    s.npcs.push(npc(398, 38990.0, 5000.0));
    assert_eq!(run_new(&s, &[]), 24);
    // An inactive NPC is skipped (the `continue` of `!npc[j].active`, 12392).
    let mut s = base();
    let mut dead = npc(398, 38990.0, 5000.0);
    dead.active = false;
    s.npcs.push(dead);
    assert_eq!(run_new(&s, &[0]), 1);
    // `showSplash` skips the whole scan (12388 `if (!showSplash)`).
    let mut s = base();
    s.show_splash = true;
    s.npcs.push(npc(398, 38990.0, 5000.0));
    assert_eq!(run_new(&s, &[0]), 1);
    // The remix + good-for-the-worthy world turns the twins, the destroyer and prime into cat 17 (12537): flag17 -> 25.
    let mut s = base();
    s.remix_world = true;
    s.get_good_world = true;
    s.npcs.push(npc(134, 38990.0, 5000.0));
    assert_eq!(run_new(&s, &[]), 25);
    s.get_good_world = false;
    assert_eq!(run_new(&s, &[]), 92);
}

#[test]
fn menu_music() {
    let mut s = base();
    s.game_menu = true;
    let mk = || MusicState::new(105);
    let go = |s: &MusicScene, st: &mut MusicState, p: &dyn Fn(usize) -> bool| {
        let mut d = MusicDecideState::default();
        let mut r = Script::new(&[]);
        decide_new_music(s, &mut d, st, p, &mut r);
        st.new_music
    };
    // 12633-12653 drunk world gen: remix 70 (12637), remix 70, shimmer ocean 72, vampire 75, not-the-bees 86, else 60.
    let mut d = s.clone();
    d.drunk_world_gen = true;
    assert_eq!(go(&d, &mut mk(), &|_| false), 60);
    d.not_the_bees_world = true;
    assert_eq!(go(&d, &mut mk(), &|_| false), 86);
    d.vampire_seed = true;
    assert_eq!(go(&d, &mut mk(), &|_| false), 75);
    d.only_shimmer_ocean_worlds_generation = true;
    assert_eq!(go(&d, &mut mk(), &|_| false), 72);
    d.remix_world_gen = true;
    assert_eq!(go(&d, &mut mk(), &|_| false), 70);
    // 12658 remix gen 8, 12662 menuMode 3000 -> 89, 12666 tenth anniversary 11.
    let mut r = s.clone();
    r.remix_world_gen = true;
    assert_eq!(go(&r, &mut mk(), &|_| false), 8);
    let mut m = s.clone();
    m.menu_mode = 3000;
    assert_eq!(go(&m, &mut mk(), &|_| false), 89);
    let mut t = s.clone();
    t.tenth_anniversary_world_gen = true;
    assert_eq!(go(&t, &mut mk(), &|_| false), 11);
    // 12670 playOldTile with style Current -> 6; with style Old it does not apply.
    let mut o = s.clone();
    o.play_old_tile = true;
    assert_eq!(go(&o, &mut mk(), &|_| false), 6);
    // 12672-12674 loading not finished and style Current -> 50 (the first title music).
    let mut l = s.clone();
    l.is_async_load_complete = false;
    assert_eq!(go(&l, &mut mk(), &|_| false), 50);
    // Random with the random style Current counts as Current; Random resolving to Old does not.
    let mut st = mk();
    st.title_music_style = TitleMusicStyle::Random;
    st.title_music_style_random = TitleMusicStyle::Current;
    assert_eq!(go(&l, &mut st, &|_| false), 50);
    st.title_music_style_random = TitleMusicStyle::Old;
    assert_eq!(go(&l, &mut st, &|_| false), 6);
    // Loaded, track 50 not playing: Current 51, Old 6, Console 60, random resolved (12676-12692).
    for (style, want) in [(TitleMusicStyle::Current, 51), (TitleMusicStyle::Old, 6), (TitleMusicStyle::Console, 60)] {
        let mut st = mk();
        st.title_music_style = style;
        assert_eq!(go(&s, &mut st, &|_| false), want);
    }
    let mut st = mk();
    st.title_music_style = TitleMusicStyle::Random;
    st.title_music_style_random = TitleMusicStyle::Console;
    assert_eq!(go(&s, &mut st, &|_| false), 60);
    // Track 50 still playing: newMusic is left alone (12676 `!IsTrackPlaying(50)`).
    let mut st = mk();
    st.new_music = 50;
    assert_eq!(go(&s, &mut st, &|i| i == 50), 50);
    // The no-cross-fade track starts at full fade (12695-12697): lastMusicPlayed 50 (fade[50] == 1) sets
    // musicNoCrossFade[51] (12384), so choosing 51 sets musicFade[51] = 1.
    let mut st = mk();
    assert_eq!(go(&s, &mut st, &|_| false), 51);
    assert!(st.music_no_cross_fade[51]);
    assert_eq!(st.music_fade[51], 1.0);
    // Dedicated server (netMode 2): 0 (12703).
    let mut n = s.clone();
    n.net_mode = 2;
    assert_eq!(go(&n, &mut mk(), &|_| false), 0);
    // Volume zero beats the menu (12624-12626, before 12629).
    let mut z = s.clone();
    z.music_volume = 0.0;
    assert_eq!(go(&z, &mut mk(), &|_| false), 0);
}

#[test]
fn last_music_played_scan() {
    // 12371-12386: only a fade of exactly 1 above the running maximum sets lastMusicPlayed.
    let s = base();
    let mut d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    st.music_fade[50] = 0.5;
    run_new_with(&s, &mut d, &mut st, &[0], &|_| false);
    assert_eq!(d.last_music_played, -1);
    assert!(!st.music_no_cross_fade[51]);
    st.music_fade[50] = 1.0;
    st.music_fade[7] = 0.9;
    run_new_with(&s, &mut d, &mut st, &[0], &|_| false);
    assert_eq!(d.last_music_played, 50);
    assert!(st.music_no_cross_fade[51]);
    // A later track at 1 wins (the loop keeps going while the fade is above the maximum so far: 1 is not above 1).
    st.music_fade[60] = 1.0;
    run_new_with(&s, &mut d, &mut st, &[0], &|_| false);
    assert_eq!(d.last_music_played, 50);
}

#[test]
fn underground_pick_touches_the_fades() {
    // 13005-13031: neither 4 nor 31 playing; fade[4] == 1 copies to fade[31], then fade[31] == 1 copies back; the draw
    // 0 keeps 4 and clears fade[31]; 1 picks 31 and clears fade[4].
    let mut s = base();
    at_y(&mut s, 6540.0);
    let mut d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    st.music_fade[4] = 1.0;
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[1], &|_| false), 31);
    assert_eq!((st.music_fade[4], st.music_fade[31]), (0.0, 1.0));
    assert_eq!(d.ug_music, 31);
    // With 4 or 31 already playing no draw happens and ugMusic holds.
    let mut r = Script::new(&[]);
    decide_new_music(&s, &mut d, &mut st, &|i| i == 31, &mut r);
    assert!(r.maxes.is_empty());
    assert_eq!(st.new_music, 31);
    // Remix cave (13032-13046): 19 (13036), 19 with clouds, 21 in the desert, 44 when windy.
    let mut s = base();
    s.remix_world = true;
    at_y(&mut s, 8240.0);
    s.cloud_alpha = 0.3;
    // remix underground (Center.Y 8240 > rock line): the zone Hallow check is off, so the cave pick with its draw.
    assert_eq!(run_new(&s, &[0]), 19);
    s.cloud_alpha = 0.0;
    s.zones.zone_desert = true;
    // Desert in the remix world is 21 earlier on the ladder (12924), the same result.
    assert_eq!(run_new(&s, &[]), 21);
    s.zones.zone_desert = false;
    let mut d = MusicDecideState::default();
    d.windy.should_use_windy_day_music = true;
    let mut st = MusicState::new(105);
    assert_eq!(run_new_with(&s, &mut d, &mut st, &[0], &|_| false), 44);
}

#[test]
fn random_draws_are_in_order_and_counted() {
    // Surface day: exactly one draw, Next(2) (13126); none when 1 or 18 is playing (13124).
    let s = base();
    let mut d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    let mut r = Script::new(&[1]);
    decide_new_music(&s, &mut d, &mut st, &|_| false, &mut r);
    assert_eq!(r.maxes, vec![2]);
    assert_eq!(st.new_music, 18);
    let mut r = Script::new(&[]);
    decide_new_music(&s, &mut d, &mut st, &|i| i == 18, &mut r);
    assert!(r.maxes.is_empty());
    assert_eq!(st.new_music, 18);
    // Night: no draw. Underground: one draw.
    let mut n = base();
    n.day_time = false;
    let mut r = Script::new(&[]);
    decide_new_music(&n, &mut d, &mut st, &|_| false, &mut r);
    assert!(r.maxes.is_empty());
}

#[test]
fn random_pick_spread_over_1000_draws() {
    let mut rng = SeededRandom(12345);
    let mut counts = [0u32; 2];
    let s = base();
    for _ in 0..1000 {
        let mut d = MusicDecideState::default();
        let mut st = MusicState::new(105);
        decide_new_music(&s, &mut d, &mut st, &|_| false, &mut rng);
        match st.new_music {
            1 => counts[0] += 1,
            18 => counts[1] += 1,
            m => panic!("day music {m}"),
        }
    }
    assert!(counts[0] > 400 && counts[1] > 400, "{counts:?}");
    let mut u = base();
    at_y(&mut u, 6540.0);
    let mut counts = [0u32; 2];
    for _ in 0..1000 {
        let mut d = MusicDecideState::default();
        let mut st = MusicState::new(105);
        decide_new_music(&u, &mut d, &mut st, &|_| false, &mut rng);
        match st.new_music {
            4 => counts[0] += 1,
            31 => counts[1] += 1,
            m => panic!("cave music {m}"),
        }
    }
    assert!(counts[0] > 400 && counts[1] > 400, "{counts:?}");
}

// ---------------------------------------------------------------------------------------------------------------------
// TOW (Main.cs 11796-12343)

#[test]
fn tow_surface_biomes() {
    let mut s = base();
    // 12316 day, clear -> 63; 12327 / 12331 night -> 64; night blood moon -> 79 (12323).
    assert_eq!(run_tow(&s), 63);
    s.cloud_alpha = 0.2;
    assert_eq!(run_tow(&s), 62); // 12312 day clouds -> 62
    s.day_time = false;
    assert_eq!(run_tow(&s), 64); // cloudy night is 64 too (12327-12331)
    s.cloud_alpha = 0.0;
    assert_eq!(run_tow(&s), 64);
    s.blood_moon = true;
    assert_eq!(run_tow(&s), 79);
    // Ocean 67 (12297), blood moon 79 (12293).
    let mut o = base();
    ocean(&mut o);
    assert_eq!(run_tow(&o), 67);
    o.blood_moon = true;
    assert_eq!(run_tow(&o), 79);
    // Desert on the surface 66 (12302), after the ocean test.
    let mut d = base();
    d.zones.zone_desert = true;
    assert_eq!(run_tow(&d), 66);
    // Storm 62 (12286) / blood 79 (12282).
    assert_eq!(run_tow_storm(&base(), true), 62);
    let mut b = base();
    b.blood_moon = true;
    b.day_time = false;
    assert_eq!(run_tow_storm(&b, true), 79);
    // Hallow day 88 (12275), with clouds 62 (12271).
    let mut h = base();
    h.zones.zone_hallow = true;
    assert_eq!(run_tow(&h), 88);
    h.cloud_alpha = 0.3;
    assert_eq!(run_tow(&h), 62);
    // Remix surface 70 (12306).
    let mut r = base();
    r.remix_world = true;
    assert_eq!(run_tow(&r), 70);
}

#[test]
fn tow_zones_and_depths() {
    type Set = fn(&mut MusicScene);
    // (name, change, surface, underground at Center.Y 6540)
    let rows: Vec<(&str, Set, i32, i32)> = vec![
        ("shimmer", |s| s.zones.zone_shimmer = true, 72, 72),          // 12122
        ("sandstorm", |s| s.zones.zone_sandstorm = true, 66, 66),      // 12126
        ("dungeon", |s| s.zones.zone_dungeon = true, 69, 69),          // 12142
        ("wall 87", |s| s.wall_at_center = Some(87), 69, 69),          // 12138
        ("corrupt", |s| s.zones.zone_corrupt = true, 73, 74),          // 12146-12167
        ("crimson", |s| s.zones.zone_crimson = true, 75, 76),          // 12170-12178
        ("both blood", |s| { s.zones.zone_corrupt = true; s.zones.zone_crimson = true; s.zones.blood_tile_count = 5 }, 75, 76),
        ("meteor", |s| s.zones.zone_meteor = true, 79, 79),            // 12183
        ("graveyard", |s| s.zones.zone_graveyard = true, 79, 79),      // 12187
        ("jungle", |s| s.zones.zone_jungle = true, 86, 86),            // 12189-12197
        ("snow", |s| s.zones.zone_snow = true, 72, 77),                // 12222-12226 non-remix
        ("bg 9", |s| s.bg_style = 9, 68, 65),                          // 12146
        ("ug bg 2", |s| s.underground_background = 2, 68, 68),
        ("ug desert", |s| s.zones.zone_underground_desert = true, 63, 66),
        ("hallow", |s| s.zones.zone_hallow = true, 88, 78),            // 12256 and 12275
    ];
    for (name, set, surface, ug) in rows {
        let mut s = base();
        set(&mut s);
        assert_eq!(run_tow(&s), surface, "{name} surface");
        at_y(&mut s, 6540.0);
        assert_eq!(run_tow(&s), ug, "{name} underground");
    }
    // 12130 underworld 71, 12134 space 70, 12264 plain cave 65.
    let mut s = base();
    at_y(&mut s, 16500.0);
    assert_eq!(run_tow(&s), 71);
    let mut s = base();
    at_y(&mut s, 1000.0);
    assert_eq!(run_tow(&s), 70);
    let mut s = base();
    at_y(&mut s, 6540.0);
    assert_eq!(run_tow(&s), 65);
    // Underground in the ocean is not a cave (12230 `!oceanDepths` in the underground test, then 12297): 67.
    ocean(&mut s);
    assert_eq!(run_tow(&s), 67);
}

#[test]
fn tow_remix_and_events() {
    // Remix cave below the rock line (12233-12251): desert underground 66, clouds 62, Hallow 88, desert 66, else 62.
    let mut s = base();
    s.remix_world = true;
    at_y(&mut s, 8240.0);
    assert_eq!(run_tow(&s), 62);
    s.zones.zone_hallow = true;
    assert_eq!(run_tow(&s), 88);
    s.zones.zone_underground_desert = true;
    assert_eq!(run_tow(&s), 66);
    s.zones.zone_underground_desert = false;
    s.zones.zone_hallow = false;
    s.cloud_alpha = 0.3;
    assert_eq!(run_tow(&s), 62);
    // Remix snow: surface 70, between the surface and rock line 77, below the rock line 72 (12208-12226).
    let mut n = base();
    n.remix_world = true;
    n.zones.zone_snow = true;
    assert_eq!(run_tow(&n), 70);
    at_y(&mut n, 6540.0);
    assert_eq!(run_tow(&n), 77);
    at_y(&mut n, 8240.0);
    assert_eq!(run_tow(&n), 72);
    // Remix jungle: surface 70 (12193), deeper 86 (12197).
    let mut j = base();
    j.remix_world = true;
    j.zones.zone_jungle = true;
    assert_eq!(run_tow(&j), 70);
    at_y(&mut j, 6540.0);
    assert_eq!(run_tow(&j), 86);
    // Eclipse above the surface line 79; remix eclipse anywhere 79 (12106, 12110).
    let mut e = base();
    e.eclipse = true;
    assert_eq!(run_tow(&e), 79);
    at_y(&mut e, 6540.0);
    assert_eq!(run_tow(&e), 65);
    e.remix_world = true;
    assert_eq!(run_tow(&e), 79);
    // Pumpkin and snow moon -> 82 (12336, 12340).
    let mut p = base();
    p.pumpkin_moon = true;
    assert_eq!(run_tow(&p), 82);
    let mut m = base();
    m.snow_moon = true;
    m.day_time = false;
    assert_eq!(run_tow(&m), 82);
    // Credits 89 (12030), torch god 87 (12034).
    let mut c = base();
    c.credits_event_ongoing = true;
    assert_eq!(run_tow(&c), 89);
    let mut t = base();
    t.zones.in_torch_god_minigame = true;
    assert_eq!(run_tow(&t), 87);
    // Volume zero -> 0 (12017-12019).
    let mut z = base();
    z.music_volume = 0.0;
    assert_eq!(run_tow(&z), 0);
}

#[test]
fn tow_npc_table() {
    // (type, ai1, ai3, boss, expected): the TOW table (11829-11950) and ladder (12030-12102).
    let rows: Vec<(i32, f32, f32, bool, i32)> = vec![
        (13, 0.0, 0.0, false, 81),  // cat 1 -> flag -> 81
        (266, 0.0, 0.0, false, 81),
        (222, 0.0, 0.0, false, 81),
        (35, 0.0, 0.0, true, 81),   // not in the TOW table, boss -> 1 -> 81
        (4, 0.0, 0.0, true, 81),
        (125, 0.0, 0.0, false, 80), // cat 2 -> flag3 -> 80
        (127, 0.0, 0.0, false, 80),
        (134, 0.0, 0.0, false, 80),
        (245, 0.0, 0.0, false, 80),
        (439, 0.0, 0.0, false, 80),
        (438, 1.0, 0.0, false, 80),
        (379, 0.0, 0.0, false, 80),
        (113, 0.0, 0.0, false, 87), // cat 3 -> flag4 -> 87
        (262, 0.0, 0.0, false, 85), // cat 6 -> flag7 -> 85
        (398, 0.0, 0.0, false, 84), // cat 7 -> flag8 -> 84
        (212, 0.0, 0.0, false, 82), // cat 8 -> flag9 -> 82
        (381, 0.0, 0.0, false, 82), // cat 9 -> flag10 -> 82
        (422, 0.0, 0.0, false, 83), // cat 10 -> flag11 -> 83
        (26, 0.0, 0.0, false, 82),  // cat 11 -> flag12 -> 82
        (143, 0.0, 0.0, false, 82), // 143-145 are cat 11 in TOW (not 3)
        (552, 0.0, 0.0, false, 82), // old ones army cat 12 -> flag13 -> 82
        (657, 0.0, 0.0, false, 80), // cat 13 -> flag14 -> 80
        (636, 0.0, 0.0, false, 80), // cat 14 -> flag15 -> 80
        (370, 0.0, 0.0, false, 80), // cat 15 -> flag16 -> 80
        (668, 0.0, 0.0, false, 80), // cat 16 -> flag2 -> 80
        (50, 0.0, 0.0, false, 63),  // King Slime is not in the TOW table and not a boss: plain day
    ];
    for (kind, ai1, ai3, boss, want) in rows {
        let mut s = base();
        let near = kind == 438 || kind == 379;
        let x = if near { 35500.0 } else { 38990.0 };
        let mut n = npc(kind, x, 5000.0);
        n.ai = [0.0, ai1, 0.0, if kind == 379 { 0.0 } else { ai3 }];
        n.boss = boss;
        s.npcs.push(n);
        assert_eq!(run_tow(&s), want, "type {kind}");
    }
    // Remix + good world: 125 becomes cat 17 -> flag17 -> 81 (12042).
    let mut s = base();
    s.remix_world = true;
    s.get_good_world = true;
    s.npcs.push(npc(125, 38990.0, 5000.0));
    assert_eq!(run_tow(&s), 81);
    // First hit only, as in the other table: a Plantera (85) before a moon lord (84) wins.
    let mut s = base();
    s.npcs.push(npc(262, 38990.0, 5000.0));
    s.npcs.push(npc(398, 38990.0, 5000.0));
    assert_eq!(run_tow(&s), 85);
}

// ---------------------------------------------------------------------------------------------------------------------
// The decide step wired through update_audio (8h5b).

mod wired {
    use super::*;
    use crate::music_cue::fake::*;
    use crate::music_state::rainbow_boulder_callback;
    use crate::music_system::{IAudioSystem, LegacyAudioSystem};
    use crate::update_audio::{update_audio, MusicEnv};
    use std::sync::{Arc, Mutex};

    fn rig() -> (Arc<Mutex<FakeMusicBackend>>, LegacyAudioSystem, MusicState) {
        let (f, s) = shared();
        let mut a = LegacyAudioSystem::new(s, 105);
        for i in 1..105 {
            a.load_cue(i, &format!("Music_{i}")).unwrap();
        }
        a.load_from_sources_none().unwrap();
        a.set_play_callback(102, Some(rainbow_boulder_callback())).unwrap();
        (f, a, MusicState::new(105))
    }

    /// One client tick: take the track-playing snapshot, run `update_audio` with the real decide step.
    fn tick(
        env: &MusicEnv,
        scene: &MusicScene,
        d: &mut MusicDecideState,
        st: &mut MusicState,
        a: &mut LegacyAudioSystem,
        rng: &mut dyn AudioRandom,
    ) -> crate::update_audio::UpdateAudioOutput {
        let playing: Vec<bool> = (0..105).map(|i| a.is_track_playing(i)).collect();
        let query = |i: usize| playing.get(i).copied().unwrap_or(false);
        update_audio(env, st, a, &mut |which, state| decide(which, scene, d, state, &query, rng))
    }

    #[test]
    fn forest_day_then_night_crossfades() {
        let (_f, mut a, mut st) = rig();
        let mut d = MusicDecideState::default();
        let env = MusicEnv::default();
        let mut s = base();
        let mut rng = Script::new(&[0, 0, 0, 0, 0, 0, 0, 0]);
        let o = tick(&env, &s, &mut d, &mut st, &mut a, &mut rng);
        assert_eq!(o.decider, Some(Decider::New));
        assert_eq!(o.trace.unwrap().new, 1);
        // Track 1 now plays; the next day tick draws nothing (13124) and keeps 1.
        let before = rng.maxes.len();
        let t = tick(&env, &s, &mut d, &mut st, &mut a, &mut rng).trace.unwrap();
        assert_eq!((t.cur, t.new), (1, 1));
        assert_eq!(rng.maxes.len(), before);
        s.day_time = false;
        let t = tick(&env, &s, &mut d, &mut st, &mut a, &mut rng).trace.unwrap();
        assert_eq!(t.new, 3);
    }

    #[test]
    fn drunk_world_uses_the_tow_decider() {
        let (_f, mut a, mut st) = rig();
        let mut d = MusicDecideState::default();
        let env = MusicEnv { drunk_world: true, ..Default::default() };
        let s = base();
        let mut rng = Script::new(&[]);
        let o = tick(&env, &s, &mut d, &mut st, &mut a, &mut rng);
        assert_eq!(o.decider, Some(Decider::Tow));
        assert_eq!(o.trace.unwrap().new, 63);
        // The swap button flips it back to the new music.
        st.swap_music = true;
        let mut rng = Script::new(&[0]);
        let o = tick(&env, &s, &mut d, &mut st, &mut a, &mut rng);
        assert_eq!(o.decider, Some(Decider::New));
        assert_eq!(o.trace.unwrap().new, 1);
    }

    #[test]
    fn music_box_overrides_and_silence_mutes() {
        let (_f, mut a, mut st) = rig();
        let mut d = MusicDecideState::default();
        let mut s = base();
        s.day_time = false;
        // Box 3 plays track 6 (UpdateAudio 11237 table) over the scene's night music 3.
        let env = MusicEnv { active_music_box: 3, ..Default::default() };
        let mut rng = Script::new(&[]);
        let t = tick(&env, &s, &mut d, &mut st, &mut a, &mut rng).trace.unwrap();
        assert_eq!(t.new, 6);
        // Silence for 240 ticks: curMusic is forced to 0 once the counter reaches the cap (UpdateAudio 11660-11670).
        let env = MusicEnv { music_box_silence: true, ..Default::default() };
        let mut last = None;
        for _ in 0..240 {
            last = tick(&env, &s, &mut d, &mut st, &mut a, &mut rng).trace;
        }
        let t = last.unwrap();
        assert_eq!((t.new, t.cur), (3, 0));
    }

    #[test]
    fn boss_in_range_and_menu_through_the_pipeline() {
        let (_f, mut a, mut st) = rig();
        let mut d = MusicDecideState::default();
        let env = MusicEnv::default();
        let mut s = base();
        s.npcs.push(npc(398, 38990.0, 5000.0));
        let mut rng = Script::new(&[]);
        assert_eq!(tick(&env, &s, &mut d, &mut st, &mut a, &mut rng).trace.unwrap().new, 38);
        // The title screen: loaded, 50 not playing -> 51 (12607-12632); decide sees the pre-tick query.
        let env = MusicEnv { game_menu: true, ..Default::default() };
        let mut m = base();
        m.game_menu = true;
        assert_eq!(tick(&env, &m, &mut d, &mut st, &mut a, &mut rng).trace.unwrap().new, 51);
        // `decide` dispatches the TOW method for the TOW decider and the new method otherwise.
        let mut st2 = MusicState::new(105);
        let mut d2 = MusicDecideState::default();
        let mut r = Script::new(&[0]);
        decide(Decider::New, &base(), &mut d2, &mut st2, &|_| false, &mut r);
        assert_eq!(st2.new_music, 1);
        decide(Decider::Tow, &base(), &mut d2, &mut st2, &|_| false, &mut r);
        assert_eq!(st2.new_music, 63);
    }
}
