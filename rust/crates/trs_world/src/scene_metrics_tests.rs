//! Tests of the `SceneMetrics` port (plan 70, 8h6c). Every expected value is traced by hand from
//! `pristine/Terraria/SceneMetrics.cs` (line in the comment), not from the Rust code. Small hand-built worlds:
//! 1000 x 700 tiles, `worldSurface` 150, `rockLayer` 250 (so `UnderworldLayer` is 500), the scan centre at tile (500, 200)
//! unless a test moves it. The scan rectangle is 169 x 124 tiles around the centre (`ZoneScanSize`, 16).

use crate::scene_metrics::*;
use crate::scene_metrics_music::*;
use crate::World;
use trs_audio::backend::AudioRandom;
use trs_audio::decide_music::{decide_new_music, MusicDecideState};
use trs_audio::decide_music_tow::decide_on_tow_music;
use trs_audio::env::Vec2;
use trs_audio::music_scene::MusicScene;
use trs_audio::music_state::MusicState;

const W: usize = 1000;
const H: usize = 700;

fn world() -> World {
    World::new(W, H)
}

fn sw() -> SceneWorld {
    SceneWorld::new(150.0, 250.0)
}

/// The pixel centre of tile (x, y) (`Center` is a position in pixels; `ToTileCoordinates` is `>> 4`).
fn px(x: i32, y: i32) -> Vec2f {
    Vec2f::new(x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 8.0)
}

/// Puts `n` active tiles of `ty` in region `slot` of the scan rectangle around (cx, cy): regions are 80 x 20 tiles, two
/// per row, three rows above the centre row, so they never overlap and never contain the centre tile.
fn put(w: &mut World, cx: i32, cy: i32, slot: i32, ty: u16, n: i32) {
    let (ox, oy) = (cx - 80 + (slot % 2) * 80, cy - 60 + (slot / 2) * 20);
    for k in 0..n {
        let t = w.tile_mut(ox + k % 80, oy + k / 80);
        t.tile_type = ty;
        t.set_active(true);
    }
}

fn settings(c: Vec2f) -> ScanSettings {
    ScanSettings { biome_scan_center_position_in_world: c, scan_npc_positions: true, ..Default::default() }
}

fn scan_at(w: &World, sw: &SceneWorld, c: Vec2f) -> SceneMetrics {
    let mut m = SceneMetrics::new();
    assert!(m.scan(w, sw, &[], &settings(c)));
    m
}

fn scan(w: &World) -> SceneMetrics {
    scan_at(w, &sw(), px(500, 200))
}

type Getter = fn(&SceneMetrics) -> bool;

/// The threshold rows: (zone, tile type, threshold, flag, C# lines). One tile type per row, at count - 1, count, count + 1.
#[test]
fn every_zone_threshold_is_exact() {
    let rows: Vec<(&str, u16, i32, Getter)> = vec![
        // CorruptionTileThreshold 300 (26), EnoughTilesForCorruption (269), ZoneCorrupt (683): EvilTileCount counts type 23.
        ("corrupt", 23, 300, |m| m.zone_corrupt),
        // CrimsonTileThreshold 300 (30), (271), (684): BloodTileCount counts type 199.
        ("crimson", 199, 300, |m| m.zone_crimson),
        // HallowTileThreshold 125 (34), (261), (685): HolyTileCount counts type 109.
        ("hallow", 109, 125, |m| m.zone_hallow),
        // JungleTileThreshold 140 (38), (259), (686): type 60.
        ("jungle", 60, 140, |m| m.zone_jungle),
        // SnowTileNormalThreshold 1500 (42), (263), (687): type 147.
        ("snow", 147, 1500, |m| m.zone_snow),
        // DesertTileNormalThreshold 1500 (48), (267), (688): DesertSandTileCount = SandTileCount - OceanSandTileCount (654+), type 53.
        ("desert", 53, 1500, |m| m.zone_desert),
        // MushroomTileThreshold 100 (52), (265), (689): type 70.
        ("glowshroom", 70, 100, |m| m.zone_glowshroom),
        // MeteorTileThreshold 75 (56), (273), (690): type 37.
        ("meteor", 37, 75, |m| m.zone_meteor),
        // GraveyardTileThreshold 28 (64), (277), (691): type 85, no sunflowers.
        ("graveyard", 85, 28, |m| m.zone_graveyard),
    ];
    for (name, ty, threshold, flag) in rows {
        for (count, expect) in [(threshold - 1, false), (threshold, true), (threshold + 1, true)] {
            let mut w = world();
            put(&mut w, 500, 200, 0, ty, count);
            let m = scan(&w);
            assert_eq!(flag(&m), expect, "{name} with {count} tiles of type {ty}");
        }
    }
}

#[test]
fn dungeon_needs_the_count_the_depth_and_a_dungeon_wall_at_the_centre() {
    // DungeonTileThreshold 250 (58); ZoneDungeon (697): count, `TileCenter.Y > worldSurface` and `Main.wallDungeon[wall]`.
    // Wall 7 (blue dungeon wall) is in `Main.wallDungeon`.
    for (count, wall, cy, expect) in [
        (249, 7, 200, false),
        (250, 7, 200, true),
        (251, 7, 200, true),
        (250, 0, 200, false),  // not a dungeon wall
        (250, 7, 150, false),  // `150 > 150` is false: at the surface line
        (250, 7, 151, true),
    ] {
        let mut w = world();
        put(&mut w, 500, cy, 0, 41, count);
        w.tile_mut(500, cy).wall = wall;
        let m = scan_at(&w, &sw(), px(500, cy));
        assert_eq!(m.zone_dungeon, expect, "count {count} wall {wall} y {cy}");
    }
}

#[test]
fn drunk_world_raises_the_dungeon_depth_line() {
    let mut w = world();
    put(&mut w, 500, 200, 0, 41, 250);
    w.tile_mut(500, 200).wall = 7;
    let mut s = sw();
    s.drunk_world = true;
    s.dungeon_y = 160; // 160 + 40 = 200: `200 > 200` is false
    assert!(!scan_at(&w, &s, px(500, 200)).zone_dungeon);
    s.dungeon_y = 159; // 199: `200 > 199`
    assert!(scan_at(&w, &s, px(500, 200)).zone_dungeon);
    s.drunk_world = false;
    s.is_there_a_world_surface = false;
    s.dungeon_y = 160;
    assert!(!scan_at(&w, &s, px(500, 200)).zone_dungeon);
}

#[test]
fn shimmer_counts_liquid_in_empty_cells_and_needs_depth_and_no_dungeon() {
    // ShimmerTileThreshold 300 (24), EnoughTilesForShimmer (257); ScanTiles counts liquid only in non-active cells (367-372);
    // UndergroundForShimmering (716): `Y > worldSurface + 84` (234) and `Y < maxTilesY - 396` (304).
    for (count, cy, expect) in [(299, 270, false), (300, 270, true), (301, 270, true), (300, 234, false), (300, 235, true), (300, 303, true), (300, 304, false)] {
        let mut w = world();
        for k in 0..count {
            let t = w.tile_mut(500 - 80 + k % 80, cy - 60 + k / 80);
            t.liquid = 255;
            t.set_liquid_type(3);
        }
        let m = scan_at(&w, &sw(), px(500, cy));
        assert_eq!(m.zone_shimmer, expect, "count {count} y {cy}");
    }
    // A liquid cell that holds an active tile is not counted, and water is not shimmer.
    let mut w = world();
    for k in 0..300 {
        let t = w.tile_mut(500 - 80 + k % 80, 270 - 60 + k / 80);
        t.liquid = 255;
        t.set_liquid_type(if k < 150 { 0 } else { 3 });
    }
    assert!(!scan_at(&w, &sw(), px(500, 270)).zone_shimmer);
}

#[test]
fn evil_hallow_and_blood_overlap_rules() {
    // AggregateTileCounts 654-663: holy' = holy - evil - blood; evil' = evil - holy; blood' = blood - holy (each floored at 0).
    // Hallow 500 (109), corruption 400 (23): holy' 100 < 125; evil' = 400 - 500 < 0: no zone at all.
    let mut w = world();
    put(&mut w, 500, 200, 0, 109, 500);
    put(&mut w, 500, 200, 1, 23, 400);
    let m = scan(&w);
    assert_eq!((m.holy_tile_count, m.evil_tile_count, m.blood_tile_count), (100, 0, 0));
    assert!(!m.zone_hallow && !m.zone_corrupt);
    // Hallow 700, corruption 100: holy' 600 -> hallow; evil' 0.
    let mut w = world();
    put(&mut w, 500, 200, 0, 109, 700);
    put(&mut w, 500, 200, 1, 23, 100);
    let m = scan(&w);
    assert_eq!((m.holy_tile_count, m.evil_tile_count), (600, 0));
    assert!(m.zone_hallow && !m.zone_corrupt);
    // Hallow 200, corruption 800, crimson 450: holy' = 200 - 800 - 450 -> 0; evil' 600; blood' 250 (< 300).
    let mut w = world();
    put(&mut w, 500, 200, 0, 109, 200);
    put(&mut w, 500, 200, 1, 23, 800);
    put(&mut w, 500, 200, 2, 199, 450);
    let m = scan(&w);
    assert_eq!((m.holy_tile_count, m.evil_tile_count, m.blood_tile_count), (0, 600, 250));
    assert!(m.zone_corrupt && !m.zone_crimson && !m.zone_hallow);
}

#[test]
fn sunflowers_cancel_evil_and_blood_and_clear_the_graveyard() {
    // `_tileCounts[27] * num` with num = -10 (593): 350 corrupt - 5 sunflowers * 10 = 300 -> corrupt; 6 sunflowers -> 290.
    for (flowers, expect) in [(5, true), (6, false)] {
        let mut w = world();
        put(&mut w, 500, 200, 0, 23, 350);
        put(&mut w, 500, 200, 1, 27, flowers);
        assert_eq!(scan(&w).zone_corrupt, expect, "{flowers} sunflowers");
    }
    // The infected seed triples the penalty (593-596): 5 sunflowers cost 150, 350 - 150 = 200.
    let mut w = world();
    put(&mut w, 500, 200, 0, 23, 350);
    put(&mut w, 500, 200, 1, 27, 5);
    let mut s = sw();
    s.infected_seed = true;
    assert!(!scan_at(&w, &s, px(500, 200)).zone_corrupt);
    // Graveyard: 85-tiles minus half the sunflowers (606-607, integer division): 30 - 3 = 27 < 28; 30 - 2 = 28 -> graveyard.
    for (flowers, expect) in [(6, false), (5, true)] {
        let mut w = world();
        put(&mut w, 500, 200, 0, 85, 30);
        put(&mut w, 500, 200, 1, 27, flowers);
        assert_eq!(scan(&w).zone_graveyard, expect, "{flowers} sunflowers");
    }
    // HasSunflower is cleared when GraveyardTileCount > GraveyardTileMin 16 (611-614).
    let mut w = world();
    put(&mut w, 500, 200, 0, 85, 17);
    put(&mut w, 500, 200, 1, 27, 1);
    assert!(!scan(&w).has_sunflower);
    let mut w = world();
    put(&mut w, 500, 200, 0, 85, 16);
    put(&mut w, 500, 200, 1, 27, 1);
    assert!(scan(&w).has_sunflower);
}

#[test]
fn remix_world_changes_the_jungle_evil_and_blood_sets() {
    // Remix: 226 (lihzahrd brick) is not jungle (597-598 vs 600), 474 counts as evil and 195 as blood.
    let mut w = world();
    put(&mut w, 500, 200, 0, 226, 140);
    assert!(scan(&w).zone_jungle);
    let mut s = sw();
    s.remix_world = true;
    assert!(!scan_at(&w, &s, px(500, 200)).zone_jungle);
    let mut w = world();
    put(&mut w, 500, 200, 0, 474, 300);
    put(&mut w, 500, 200, 1, 195, 300);
    let m = scan(&w);
    assert!(!m.zone_corrupt && !m.zone_crimson);
    let m = scan_at(&w, &s, px(500, 200));
    assert!(m.zone_corrupt && m.zone_crimson);
}

#[test]
fn jungle_is_off_in_the_underworld() {
    // ZoneJungle = EnoughTilesForJungle && !ZoneUnderworldHeight (686); UnderworldLayer = 700 - 200 = 500: `Y > 500`.
    for (cy, expect) in [(500, true), (501, false)] {
        let mut w = world();
        put(&mut w, 500, cy, 0, 60, 140);
        assert_eq!(scan_at(&w, &sw(), px(500, cy)).zone_jungle, expect, "y {cy}");
    }
}

#[test]
fn snow_and_desert_thresholds_drop_in_a_low_tile_skyblock() {
    // SnowTileSkyblockThreshold 300 (44), DesertTileSkyblockThreshold 300 (50), through `WorldGen.Skyblock.lowTiles` (159-180).
    let mut s = sw();
    s.skyblock_low_tiles = true;
    for (n, expect) in [(299, false), (300, true)] {
        let mut w = world();
        put(&mut w, 500, 200, 0, 147, n);
        put(&mut w, 500, 200, 1, 53, n);
        let m = scan_at(&w, &s, px(500, 200));
        assert_eq!((m.zone_snow, m.zone_desert), (expect, expect), "{n}");
    }
}

#[test]
fn beach_and_ocean_sand() {
    // ZoneBeach = oceanDepths(TileCenter) (703): x < 380 or x > maxTilesX - 380 (620), and y <= oceanLevel
    // (150 + 250) / 2 + 40 = 240.
    let w = world();
    for (x, y, expect) in [(379, 200, true), (380, 200, false), (620, 200, false), (621, 200, true), (100, 241, false), (100, 240, true)] {
        assert_eq!(scan_at(&w, &sw(), px(x, y)).zone_beach, expect, "({x}, {y})");
    }
    // Ocean sand (370-372: `isDesertBiomeSand` and oceanDepths) is not desert sand: 1500 sand tiles of 53 all in the ocean
    // band make no desert; the same tiles in the middle do.
    let mut w = world();
    put(&mut w, 300, 200, 0, 53, 1500);
    let m = scan_at(&w, &sw(), px(300, 200));
    assert_eq!((m.sand_tile_count, m.ocean_sand_tile_count, m.desert_sand_tile_count, m.zone_desert), (1500, 1500, 0, false));
    // Half in the ocean (x < 380): the region is x 220..300 and 300..380 around cx 300; slot 0 is 220..300, slot 1 is 300..380:
    // both are < 380. Use cx 400: slot 0 is 320..400 (60 of its 80 columns < 380 -> 3/4 ocean).
    let mut w = world();
    put(&mut w, 400, 200, 0, 53, 1600);
    let m = scan_at(&w, &sw(), px(400, 200));
    assert_eq!(m.sand_tile_count, 1600);
    assert_eq!(m.ocean_sand_tile_count, 1200);
    assert_eq!(m.desert_sand_tile_count, 400);
}

#[test]
fn underground_desert_needs_the_desert_a_sand_wall_and_no_house_wall() {
    // ZoneUndergroundDesert (704): ZoneDesert && BelowSurface && (Sandstone[wall] || HardenedSand[wall] || wall == 223) && !wallHouse[wall].
    let sandstone_wall = 187u16;
    let hardened_wall = 216u16;
    assert!(crate::tables::wall_sets::conversion::SANDSTONE.has(sandstone_wall as u32));
    assert!(crate::tables::wall_sets::conversion::HARDENED_SAND.has(hardened_wall as u32));
    for (wall, cy, expect) in [(sandstone_wall, 200, true), (hardened_wall, 200, true), (223, 200, true), (0, 200, false), (sandstone_wall, 150, false)] {
        let mut w = world();
        put(&mut w, 500, cy, 0, 53, 1500);
        w.tile_mut(500, cy).wall = wall;
        let m = scan_at(&w, &sw(), px(500, cy));
        let house = crate::tables::main::WALL_HOUSE.has(wall as u32);
        assert_eq!(m.zone_underground_desert, expect && !house, "wall {wall} y {cy} (house {house})");
        if !house {
            assert!(m.zone_desert);
        }
    }
}

#[test]
fn rain_and_sandstorm_follow_the_surface_test() {
    // SurfaceAtmospherics (705) = Y <= worldSurface; ZoneRain (710) = raining && it; ZoneSandstorm (711) needs the desert and
    // Sandstorm.Happening and then clears the rain (712-715).
    let mut s = sw();
    s.raining = true;
    let w = world();
    assert!(scan_at(&w, &s, px(500, 150)).zone_rain);
    assert!(!scan_at(&w, &s, px(500, 151)).zone_rain);
    s.raining = false;
    assert!(!scan_at(&w, &s, px(500, 100)).zone_rain);
    // Remix: surface for atmospherics is `Y > rockLayer && Y < maxTilesY - 350` (WorldGen.cs 11017-11023): 250 < Y < 350.
    s.raining = true;
    s.remix_world = true;
    assert!(!scan_at(&w, &s, px(500, 250)).zone_rain);
    assert!(scan_at(&w, &s, px(500, 251)).zone_rain);
    assert!(scan_at(&w, &s, px(500, 349)).zone_rain);
    assert!(!scan_at(&w, &s, px(500, 350)).zone_rain);
    // Sandstorm.
    let mut w = world();
    put(&mut w, 500, 100, 0, 53, 1500);
    let mut s = sw();
    s.raining = true;
    s.sandstorm_happening = true;
    let m = scan_at(&w, &s, px(500, 100));
    assert!(m.zone_desert && m.zone_sandstorm && !m.zone_rain);
    s.sandstorm_happening = false;
    let m = scan_at(&w, &s, px(500, 100));
    assert!(!m.zone_sandstorm && m.zone_rain);
}

#[test]
fn height_bands_and_walls_at_the_centre() {
    // 676-682: ZoneSkyHeight Y <= 150 * 0.35 = 52.5; Overworld 52.5 < Y <= 150; Dirt 150 < Y <= 250; Rock 250 < Y <= 500; Underworld > 500.
    let w = world();
    for (y, sky, over, dirt, rock, under) in [
        (52, true, false, false, false, false),
        (53, false, true, false, false, false),
        (150, false, true, false, false, false),
        (151, false, false, true, false, false),
        (250, false, false, true, false, false),
        (251, false, false, false, true, false),
        (500, false, false, false, true, false),
        (501, false, false, false, false, true),
    ] {
        let m = scan_at(&w, &sw(), px(500, y));
        assert_eq!((m.zone_sky_height, m.zone_overworld_height, m.zone_dirt_layer_height, m.zone_rock_layer_height, m.zone_underworld_height), (sky, over, dirt, rock, under), "y {y}");
    }
    // 698-702: the wall flags of the centre tile.
    let mut w = world();
    for (wall, lihz, granite, marble, hive, gem) in [(87u16, true, false, false, false, false), (184, false, true, false, false, false), (180, false, true, false, false, false), (183, false, false, true, false, false), (178, false, false, true, false, false), (108, false, false, false, true, false), (86, false, false, false, true, false), (48, false, false, false, false, true), (53, false, false, false, false, true), (54, false, false, false, false, false)] {
        w.tile_mut(500, 200).wall = wall;
        let m = scan(&w);
        assert_eq!((m.zone_lihzhard_temple, m.zone_granite, m.zone_marble, m.zone_hive, m.zone_gem_cave), (lihz, granite, marble, hive, gem), "wall {wall}");
        assert_eq!(m.behind_backwall, true);
    }
    w.tile_mut(500, 200).wall = 0;
    assert!(!scan(&w).behind_backwall);
}

#[test]
fn candles_and_held_candles() {
    // 374-385: water candle 49, peace candle 372, shadow candle 646 count only with frameX < 18 (lit); the zone is count > 0 (718-720).
    for (ty, f) in [(49u16, 0), (372, 0), (646, 0)] {
        for (fx, expect) in [(0i16, true), (17, true), (18, false)] {
            let mut w = world();
            let t = w.tile_mut(450, 180);
            t.tile_type = ty;
            t.set_active(true);
            t.frame_x = fx + f;
            let m = scan(&w);
            let got = match ty {
                49 => m.zone_water_candle,
                372 => m.zone_peace_candle,
                _ => m.zone_shadow_candle,
            };
            assert_eq!(got, expect, "type {ty} frameX {fx}");
        }
    }
    // AddPlayerEffects (759-783): the perspective player holding item 148, 3117 or 5322 sets the zone.
    let w = world();
    for (item, which) in [(148, 0), (3117, 1), (5322, 2), (1, 3)] {
        let mut m = SceneMetrics::new();
        let mut st = settings(px(500, 200));
        st.perspective_player = Some(PerspectivePlayer { selected_item_type: item, ..Default::default() });
        m.scan(&w, &sw(), &[], &st);
        assert_eq!((m.zone_water_candle, m.zone_peace_candle, m.zone_shadow_candle), (which == 0, which == 1, which == 2), "item {item}");
    }
}

#[test]
fn music_box_from_tiles_and_the_player() {
    // ScanOnScreenTiles case 139 (476-490): frameX >= 36 means playing; box = frameY / 36; 100 is the silence box.
    let mut w = world();
    let area = Rect::new(480, 190, 40, 20);
    let put_box = |w: &mut World, x: i32, y: i32, fx: i16, fy: i16| {
        let t = w.tile_mut(x, y);
        t.tile_type = 139;
        t.set_active(true);
        t.frame_x = fx;
        t.frame_y = fy;
    };
    put_box(&mut w, 490, 200, 0, 36 * 9); // frameX < 36: not playing
    let run = |w: &World, area: Option<Rect>, p: Option<PerspectivePlayer>| {
        let mut m = SceneMetrics::new();
        m.scan(w, &sw(), &[], &ScanSettings { visual_scan_area: area, biome_scan_center_position_in_world: px(500, 200), scan_npc_positions: false, perspective_player: p });
        m
    };
    assert_eq!(run(&w, Some(area), None).active_music_box, -1);
    put_box(&mut w, 491, 200, 36, 36 * 9);
    assert_eq!(run(&w, Some(area), None).active_music_box, 9);
    // Outside the visual area, or with no visual area: not seen.
    assert_eq!(run(&w, Some(Rect::new(0, 0, 10, 10)), None).active_music_box, -1);
    assert_eq!(run(&w, None, None).active_music_box, -1);
    // Silence (box 100).
    put_box(&mut w, 492, 200, 36, 36 * 100);
    let m = run(&w, Some(area), None);
    assert!(m.music_box_silence);
    assert_eq!(m.active_music_box, 9);
    // The perspective player's box overrides (774-781); -1 does not; silence is OR-ed.
    let p = PerspectivePlayer { music_box: 85, ..Default::default() };
    let m = run(&w, Some(area), Some(p));
    assert_eq!(m.active_music_box, 85);
    assert!(m.can_play_credits_roll, "CanPlayCreditsRoll = ActiveMusicBox == 85 (353)");
    assert_eq!(run(&w, Some(area), Some(PerspectivePlayer::default())).active_music_box, 9);
    let p = PerspectivePlayer { music_box_silence: true, ..Default::default() };
    assert!(run(&w, None, Some(p)).music_box_silence);
    let p = PerspectivePlayer { happy_fun_torch_time: true, ..Default::default() };
    assert!(run(&w, None, Some(p)).in_torch_god_minigame);
    assert!(!run(&w, None, None).in_torch_god_minigame);
}

#[test]
fn on_screen_tiles_fountains_monoliths_and_the_clock() {
    let mut w = world();
    let mut set = |x: i32, ty: u16, fx: i16, fy: i16| {
        let t = w.tile_mut(x, 200);
        t.tile_type = ty;
        t.set_active(true);
        t.frame_x = fx;
        t.frame_y = fy;
    };
    set(480, 104, 0, 0); // clock (462)
    set(481, 207, 36 * 4, 72); // fountain colour index 4 -> 2 (483-)
    set(482, 410, 36 * 3, 56); // monolith type 3
    set(483, 480, 0, 54);
    set(484, 657, 0, 54);
    set(485, 658, 0, 54 * 2);
    set(486, 720, 0, 54);
    set(487, 721, 0, 53); // below the threshold
    set(488, 725, 0, 54);
    set(489, 733, 0, 54);
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[], &ScanSettings { visual_scan_area: Some(Rect::new(470, 190, 40, 20)), biome_scan_center_position_in_world: px(500, 200), ..Default::default() });
    assert!(m.has_clock);
    assert_eq!(m.active_fountain_color, 2);
    assert_eq!(m.active_monolith_type, 3);
    assert!(m.blood_moon_monolith && m.echo_monolith && m.crt_monolith && m.noir_monolith && m.radio_thing_monolith);
    assert!(!m.retro_monolith);
    assert_eq!(m.shimmer_monolith_state, 2);
}

#[test]
fn town_npcs_use_the_centred_3840_by_2400_rectangle() {
    // TownNPCRectSize = (1920, 1200) * 2 = (3840, 2400) (18); ScanNPCPositions (739-757): CenteredRectangle(Center, size)
    // = ((int)(cx - 1920), (int)(cy - 1200), 3840, 2400); Contains is `X <= x < X + W`. Center (8008, 3208): x 6088..9928, y 2008..4408.
    let w = world();
    let c = px(500, 200);
    let town = |cx: f32, cy: f32, active: bool, town_npc: bool| ScanNpc { active, kind: 17, town_npc, x: cx - 10.0, y: cy - 20.0, width: 20, height: 40 };
    let count = |npcs: &[ScanNpc]| {
        let mut m = SceneMetrics::new();
        m.scan(&w, &sw(), npcs, &settings(c));
        m.town_npc_count
    };
    assert_eq!(count(&[town(6088.0, 3208.0, true, true)]), 1, "left edge is inside");
    assert_eq!(count(&[town(6087.5, 3208.0, true, true)]), 0, "(int)6087.5 = 6087 is outside");
    assert_eq!(count(&[town(9927.5, 3208.0, true, true)]), 1, "(int)9927.5 = 9927 is inside");
    assert_eq!(count(&[town(9928.0, 3208.0, true, true)]), 0, "right edge is outside");
    assert_eq!(count(&[town(8008.0, 2008.0, true, true)]), 1);
    assert_eq!(count(&[town(8008.0, 2007.5, true, true)]), 0);
    assert_eq!(count(&[town(8008.0, 4407.0, true, true)]), 1);
    assert_eq!(count(&[town(8008.0, 4408.0, true, true)]), 0);
    assert_eq!(count(&[town(8008.0, 3208.0, false, true), town(8008.0, 3208.0, true, false)]), 0, "inactive or not a town NPC");
    assert_eq!(count(&[town(8008.0, 3208.0, true, true), town(8100.0, 3208.0, true, true), town(8200.0, 3300.0, true, true)]), 3);
    // Without ScanNPCPositions nothing is counted (322-325).
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[town(8008.0, 3208.0, true, true)], &ScanSettings { biome_scan_center_position_in_world: c, ..Default::default() });
    assert_eq!(m.town_npc_count, 0);
}

#[test]
fn closest_npc_positions_and_event_towers() {
    // ClosestNPCPosition keeps the nearest NPC centre per type (744-748); WithinRangeOfNPC is `distSq <= range * range` (917-924).
    let w = world();
    let c = Vec2f::new(8000.0, 3200.0);
    let npc = |kind: i32, x: f32, y: f32| ScanNpc { active: true, kind, town_npc: false, x, y, width: 0, height: 0 };
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[npc(517, 8000.0 + 4001.0, 3200.0), npc(517, 8000.0 + 4000.0, 3200.0), npc(422, 8000.0, 3200.0 - 4000.5), npc(398, 8000.0 + 3000.0, 3200.0)], &settings(c));
    assert_eq!(m.closest_npc_position(517), Vec2f::new(12000.0, 3200.0), "the nearer of the two");
    assert!(m.close_enough_to_solar_tower(), "exactly 4000 away is inside");
    assert!(!m.close_enough_to_vortex_tower(), "4000.5 away is outside");
    assert!(!m.close_enough_to_nebula_tower() && !m.any_npcs(507));
    assert_eq!(m.distance_to_moon_lord(), Some(3000.0));
    assert_eq!(m.moon_lord_sky_intensity(), Some(1.0));
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[npc(398, 8000.0 + 4500.0, 3200.0)], &settings(c));
    assert_eq!(m.moon_lord_sky_intensity(), Some(0.5));
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[npc(398, 8000.0 + 6500.0, 3200.0)], &settings(c));
    assert_eq!(m.moon_lord_sky_intensity(), Some(0.0));
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[], &settings(c));
    assert_eq!(m.moon_lord_sky_intensity(), None);
    // The zone export (Player.UpdateBiomes 16830-16834).
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[npc(517, 8100.0, 3200.0), npc(549, 8100.0, 3200.0)], &settings(c));
    let z = PlayerZones::from_scene(&m);
    assert!(z.zone_tower_solar && z.zone_old_one_army && !z.zone_tower_vortex);
    assert!(z.zone_dirt_layer_height && !z.zone_sky_height);
}

#[test]
fn a_second_scan_in_the_same_tick_at_the_same_centre_is_skipped() {
    // Scan (332-336): `LastScanTime != GameUpdateCount || Center != centre`.
    let w = world();
    let mut s = sw();
    let mut m = SceneMetrics::new();
    assert!(m.scan(&w, &s, &[], &settings(px(500, 200))));
    assert!(!m.scan(&w, &s, &[], &settings(px(500, 200))));
    assert!(m.scan(&w, &s, &[], &settings(px(501, 200))), "another centre scans again");
    s.game_update_count = 1;
    assert!(m.scan(&w, &s, &[], &settings(px(501, 200))), "another tick scans again");
    // Reset puts LastScanTime back to uint.MaxValue (794) and a fresh object holds the Reset values.
    let m = SceneMetrics::new();
    assert_eq!((m.last_scan_time, m.active_music_box, m.active_fountain_color, m.active_monolith_type, m.best_ore_type), (u32::MAX, -1, -1, -1, -1));
    assert!(m.perspective_player.is_none());
    // The scan does not carry a flag over from the previous scan.
    let mut w = world();
    put(&mut w, 500, 200, 0, 37, 75);
    let mut m = SceneMetrics::new();
    assert!(m.scan(&w, &sw(), &[], &settings(px(500, 200))));
    assert!(m.zone_meteor);
    assert!(m.scan(&world(), &sw(), &[], &settings(px(501, 200))));
    assert!(!m.zone_meteor);
}

#[test]
fn the_tile_centre_is_clamped_with_vanillas_maxtilesx_on_both_axes() {
    // `ClampedInWorld` (Utils.cs 1959-1962) clamps Y against `maxTilesX`: in a 1000 x 700 world a centre at y 900 tiles stays 900.
    let w = world();
    let m = scan_at(&w, &sw(), Vec2f::new(500.0 * 16.0, 900.0 * 16.0));
    assert_eq!(m.tile_center, Point { x: 500, y: 900 });
    let m = scan_at(&w, &sw(), Vec2f::new(-50.0, 1200.0 * 16.0));
    assert_eq!(m.tile_center, Point { x: 0, y: 999 });
    // A negative pixel position: `(int)v >> 4` is an arithmetic shift (-17 >> 4 = -2), then clamped to 0.
    let m = scan_at(&w, &sw(), Vec2f::new(5000.0 * 16.0, -17.0));
    assert_eq!(m.tile_center, Point { x: 999, y: 0 });
    // The tile at (500, 900) is outside the 700-tile grid: `GetTileSafely` returns a default tile (no wall).
    let m = scan_at(&w, &sw(), Vec2f::new(500.0 * 16.0, 900.0 * 16.0));
    assert!(!m.behind_backwall);
    // The scan rectangle is clamped to the world (WorldUtils.ClampToWorld): a centre in the corner still scans.
    let mut w = world();
    put_corner(&mut w);
    let m = scan_at(&w, &sw(), px(0, 0));
    assert_eq!(m.tile_count_of(37), 10);
}

fn put_corner(w: &mut World) {
    for k in 0..10 {
        let t = w.tile_mut(k, 0);
        t.tile_type = 37;
        t.set_active(true);
    }
}

#[test]
fn the_scan_rectangle_is_169_by_124_with_integer_halving() {
    // ZoneScanSize = (1920 / 16 + 50 - 1, 1200 / 16 + 50 - 1) = (169, 124) (16); CenteredRectangle(Point) halves with integers:
    // x from 500 - 84 = 416 to 416 + 169 = 585 (exclusive), y from 200 - 62 = 138 to 262 (exclusive).
    assert_eq!(ZONE_SCAN_SIZE, (169, 124));
    let mut w = world();
    for (x, y, inside) in [(416, 138, true), (415, 138, false), (416, 137, false), (584, 261, true), (585, 261, false), (584, 262, false)] {
        let t = w.tile_mut(x, y);
        t.tile_type = 37;
        t.set_active(true);
        let m = scan(&w);
        assert_eq!(m.tile_count_of(37), if inside { 1 } else { 0 }, "({x}, {y})");
        w.tile_mut(x, y).set_active(false);
    }
}

#[test]
fn ore_finder_picks_the_highest_priority_then_the_nearest() {
    // UpdateOreFinder (879-898): priority from `Main.tileOreFinderPriority`, `>=` the best so far, ties by squared distance;
    // IsValidForOreFinder (900-915): 227 needs frameX 272..=374, 129 needs frameX >= 324.
    use crate::tables::main::TILE_ORE_FINDER_PRIORITY as P;
    let (lo, hi) = (7u16, 8u16);
    assert!(P.get(lo as u32) > 0 && P.get(hi as u32) > P.get(lo as u32));
    let mut w = world();
    let mut set = |x: i32, y: i32, ty: u16, fx: i16| {
        let t = w.tile_mut(x, y);
        t.tile_type = ty;
        t.set_active(true);
        t.frame_x = fx;
    };
    set(490, 200, lo, 0);
    set(520, 200, hi, 0); // distance 20: farther
    set(510, 200, hi, 0); // distance 10: nearer, same priority: wins
    let m = scan(&w);
    assert_eq!((m.best_ore_type, m.best_ore_position), (hi as i32, Point { x: 510, y: 200 }));
    // A tie in distance keeps the first found (`num3 < _bestOreDistSq`): the scan runs x then y; (490, 210) vs (510, 190): x 490 first.
    let mut w = world();
    for (x, y) in [(490, 210), (510, 190)] {
        let t = w.tile_mut(x, y);
        t.tile_type = hi;
        t.set_active(true);
    }
    assert_eq!(scan(&w).best_ore_position, Point { x: 490, y: 210 });
    // 227 with frameX 271 is not valid, 272 is.
    for (fx, expect) in [(271, -1), (272, 227), (374, 227), (375, -1)] {
        let mut w = world();
        let t = w.tile_mut(500, 190);
        t.tile_type = 227;
        t.set_active(true);
        t.frame_x = fx;
        let have = P.get(227);
        assert!(have > 0);
        assert_eq!(scan(&w).best_ore_type, expect, "227 frameX {fx}");
    }
}

#[test]
fn banners_and_item_conversion() {
    // The type 91 block (417-456): a banner tile with frameX 396 and frameY 0 is banner index 22 - 21 = 1, BannerToItem(1) = 1615.
    let mut w = world();
    let t = w.tile_mut(500, 190);
    t.tile_type = 91;
    t.set_active(true);
    t.frame_x = 396;
    let m = scan(&w);
    assert!(m.has_banner && m.npc_banner_buff[1]);
    // frameX 0, frameY 0: the "first row, low frameX" case sets the flag and skips (425).
    let mut w = world();
    let t = w.tile_mut(500, 190);
    t.tile_type = 91;
    t.set_active(true);
    assert!(!scan(&w).has_banner);
    // BannerSystem.BannerToItem (341-396).
    for (b, item) in [(1, 1615), (87, 1701), (88, 2897), (185, 2994), (186, 3390), (248, 3452), (249, 3593), (250, 3594), (251, 3780), (252, 3789), (256, 3793), (257, 3837), (266, 3846), (267, 4541), (272, 4546), (273, 4602), (274, 4687), (275, 4688), (276, 4965), (288, 4977), (289, 5352), (290, 5651), (291, 5672), (292, 5673)] {
        assert_eq!(crate::scene_metrics_scan::banner_to_item(b), item, "banner {b}");
    }
}

#[test]
fn campfire_lantern_bottle_and_the_other_flags() {
    let mut w = world();
    let mut set = |x: i32, ty: u16, fx: i16, fy: i16| {
        let t = w.tile_mut(x, 190);
        t.tile_type = ty;
        t.set_active(true);
        t.frame_x = fx;
        t.frame_y = fy;
    };
    set(450, 215, 0, 35); // Campfires set, frameY < 36 (375)
    set(451, 506, 71, 0); // cat bast (385)
    set(452, 42, 0, 324); // heart lantern (387)
    set(453, 42, 0, 252); // star in a bottle (390)
    set(454, 27, 0, 0); // sunflower
    set(455, 567, 0, 0); // garden gnome
    let m = scan(&w);
    assert!(m.has_campfire && m.has_cat_bast && m.has_heart_lantern && m.has_star_in_bottle && m.has_sunflower && m.has_garden_gnome);
    // 405 (campfire-like) with frameX < 54 also sets it; frameY 36 of a type-215 campfire does not.
    let mut w = world();
    let t = w.tile_mut(450, 190);
    t.tile_type = 215;
    t.set_active(true);
    t.frame_y = 36;
    assert!(!scan(&w).has_campfire);
    let t = w.tile_mut(451, 190);
    t.tile_type = 405;
    t.set_active(true);
    t.frame_x = 53;
    assert!(scan(&w).has_campfire);
}

#[test]
fn null_tiles_are_skipped_and_counts_grow_for_modded_types() {
    struct Holey(World);
    impl TileView for Holey {
        fn max_tiles_x(&self) -> i32 {
            self.0.max_tiles_x()
        }
        fn max_tiles_y(&self) -> i32 {
            self.0.max_tiles_y()
        }
        fn tile(&self, x: i32, y: i32) -> Option<&crate::Tile> {
            if x % 2 == 0 {
                None
            } else {
                TileView::tile(&self.0, x, y)
            }
        }
    }
    let mut w = world();
    for x in 440..460 {
        let t = w.tile_mut(x, 190);
        t.tile_type = 37;
        t.set_active(true);
    }
    let mut m = SceneMetrics::new();
    m.scan(&Holey(w), &sw(), &[], &settings(px(500, 200)));
    assert_eq!(m.tile_count_of(37), 10, "only the odd columns exist");
    // A tile type past the vanilla count (a mod's) is counted, not a crash.
    let mut w = world();
    let t = w.tile_mut(450, 190);
    t.tile_type = 900;
    t.set_active(true);
    assert_eq!(scan(&w).tile_count_of(900), 1);
}

#[test]
fn dual_dungeons_seed_reads_the_first_zone_tile_below_the_centre() {
    // CalculateZones 722-737: with `dualDungeonsSeed`, below the surface and above the underworld, scan down to 300 tiles
    // from the centre for the first solid tile that sets a zone (CanScan / ScanZonesFor).
    let mut s = sw();
    s.dual_dungeons_seed = true;
    let mut w = world();
    let t = w.tile_mut(500, 203);
    t.tile_type = 23; // corruption stone: ZoneCorrupt, result true
    t.set_active(true);
    let m = scan_at(&w, &s, px(500, 200));
    assert!(m.zone_corrupt && !m.zone_crimson && !m.zone_snow, "the tile counts alone (1 tile) would not make a zone");
    // A solid tile that gives no zone and no result (dirt, 0) is passed over; a boulder (138) is not scannable at all.
    let mut w = world();
    for y in 201..203 {
        let t = w.tile_mut(500, y);
        t.tile_type = 0;
        t.set_active(true);
    }
    let t = w.tile_mut(500, 203);
    t.tile_type = 163; // purple ice: snow and corruption
    t.set_active(true);
    let m = scan_at(&w, &s, px(500, 200));
    assert!(m.zone_snow && m.zone_corrupt);
    // Not below the surface: the normal path.
    let m = scan_at(&w, &s, px(500, 100));
    assert!(!m.zone_corrupt);
    // Hallow 109 sets ZoneHallow; with no seed the single tile does nothing.
    let mut w = world();
    let t = w.tile_mut(500, 201);
    t.tile_type = 109;
    t.set_active(true);
    assert!(scan_at(&w, &s, px(500, 200)).zone_hallow);
    assert!(!scan(&w).zone_hallow);
    // The seed replaces the flags even when the normal counts made a zone: 1500 snow tiles, but the first scanned tile is corrupt.
    let mut w = world();
    put(&mut w, 500, 200, 0, 147, 1500);
    let t = w.tile_mut(500, 201);
    t.tile_type = 23;
    t.set_active(true);
    let m = scan_at(&w, &s, px(500, 200));
    assert!(!m.zone_snow && m.zone_corrupt);
}

/// `Player.ApplyMusicBox` (Player.cs 16109-16417).
#[test]
fn music_box_item_table() {
    // The two ranges, the 73 single items and the silence item, checked against the C# lines by value.
    assert_eq!(music_box_for_item(561), MusicBoxEffect::None);
    assert_eq!(music_box_for_item(562), MusicBoxEffect::Box(0));
    assert_eq!(music_box_for_item(574), MusicBoxEffect::Box(12));
    assert_eq!(music_box_for_item(575), MusicBoxEffect::None);
    assert_eq!(music_box_for_item(1595), MusicBoxEffect::None);
    assert_eq!(music_box_for_item(1596), MusicBoxEffect::Box(13));
    assert_eq!(music_box_for_item(1609), MusicBoxEffect::Box(26));
    assert_eq!(music_box_for_item(1610), MusicBoxEffect::Box(27));
    assert_eq!(music_box_for_item(1963), MusicBoxEffect::Box(28));
    assert_eq!(music_box_for_item(3237), MusicBoxEffect::Box(35));
    assert_eq!(music_box_for_item(4082), MusicBoxEffect::Box(40));
    assert_eq!(music_box_for_item(4078), MusicBoxEffect::Box(41));
    assert_eq!(music_box_for_item(4077), MusicBoxEffect::Box(43));
    assert_eq!(music_box_for_item(5014), MusicBoxEffect::Box(58));
    assert_eq!(music_box_for_item(5044), MusicBoxEffect::Box(85));
    assert_eq!(music_box_for_item(5538), MusicBoxEffect::Box(89));
    assert_eq!(music_box_for_item(5539), MusicBoxEffect::Box(92));
    assert_eq!(music_box_for_item(5637), MusicBoxEffect::Box(95));
    assert_eq!(music_box_for_item(6144), MusicBoxEffect::Box(98));
    assert_eq!(music_box_for_item(6145), MusicBoxEffect::Box(99));
    assert_eq!(music_box_for_item(6146), MusicBoxEffect::Silence);
    assert_eq!(music_box_for_item(0), MusicBoxEffect::None);
    assert_eq!(music_box_for_item(-1), MusicBoxEffect::None);
    // Every box 0..=99 has exactly one item (the table is a bijection), and no row repeats an item.
    assert_eq!(MUSIC_BOX_ITEMS.len(), 73);
    let mut seen = [0u8; 100];
    for item in (562..=574).chain(1596..=1609).chain(MUSIC_BOX_ITEMS.iter().map(|r| r.0)) {
        match music_box_for_item(item) {
            MusicBoxEffect::Box(b) => seen[b as usize] += 1,
            other => panic!("item {item} gave {other:?}"),
        }
    }
    assert!(seen.iter().all(|&n| n == 1), "{seen:?}");
    // The player's fields: reset is (-1, false); an item sets one of them; a non-box leaves both.
    let mut p = PlayerMusicBox::default();
    assert_eq!((p.music_box, p.music_box_silence), (-1, false));
    p.apply_music_box(1);
    assert_eq!(p, PlayerMusicBox::default());
    p.apply_music_box(5044);
    p.apply_music_box(6146);
    assert_eq!((p.music_box, p.music_box_silence), (85, true));
    // The music box set by the equipment reaches the scan through the perspective player (AddPlayerEffects 774-777).
    let w = world();
    let mut st = settings(px(500, 200));
    st.perspective_player = Some(PerspectivePlayer { music_box: p.music_box, music_box_silence: p.music_box_silence, ..Default::default() });
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[], &st);
    assert_eq!((m.active_music_box, m.music_box_silence), (85, true));
}

#[test]
fn the_main_call_site_picks_the_player_or_the_camera_object() {
    let mut w = world();
    put(&mut w, 500, 200, 0, 37, 75);
    let inp = |tracking: Option<Vec2f>| MainUpdateInputs {
        is_capturing: false,
        object_tracking_camera: tracking,
        local_center: px(500, 200),
        local_player: PerspectivePlayer { music_box: 3, ..Default::default() },
        spectated_player: Some(PerspectivePlayer { music_box: 4, ..Default::default() }),
        area_to_light_inflated: Rect::new(480, 190, 40, 20),
    };
    // No tracked object: the player's object holds the scan, with the local player as the perspective (63895-63915).
    let mut h = SceneMetricsHost::default();
    h.main_update_scene_metrics(&w, &sw(), &[], &inp(None));
    assert!(!h.using_separate_camera);
    assert!(h.current().zone_meteor);
    assert_eq!(h.current().active_music_box, 3);
    assert_eq!(h.camera.last_scan_time, u32::MAX);
    // A tracked object (a spectated player, a drone): the player's object is scanned at the local player with no perspective
    // (Player.UpdateSceneMetrics, 16795), the camera's object at the tracked position with the spectated player's box.
    let mut h = SceneMetricsHost::default();
    h.main_update_scene_metrics(&w, &sw(), &[], &inp(Some(px(700, 300))));
    assert!(h.using_separate_camera);
    assert!(h.player.zone_meteor);
    assert_eq!(h.player.active_music_box, -1);
    assert_eq!(h.camera.tile_center, Point { x: 700, y: 300 });
    assert_eq!(h.camera.active_music_box, 4);
    assert!(!h.current().zone_meteor);
    let mut i = inp(Some(px(700, 300)));
    i.spectated_player = None;
    let mut next_tick = sw();
    next_tick.game_update_count = 1; // the same tick and centre would be skipped (332)
    h.main_update_scene_metrics(&w, &next_tick, &[], &i);
    assert_eq!(h.camera.active_music_box, 3, "no spectated player: the local player stays the perspective");
    // Capturing skips the whole call (63892).
    let mut h = SceneMetricsHost::default();
    let mut i = inp(None);
    i.is_capturing = true;
    h.main_update_scene_metrics(&w, &sw(), &[], &i);
    assert_eq!(h.player.last_scan_time, u32::MAX);
    // The menu's reset (menu.rs 625).
    let mut h = SceneMetricsHost::default();
    h.main_update_scene_metrics(&w, &sw(), &[], &inp(Some(px(700, 300))));
    h.reset_all();
    assert!(!h.using_separate_camera && h.player.last_scan_time == u32::MAX && !h.player.zone_meteor);
}

#[test]
fn area_to_light_and_inflate() {
    // GetAreaToLight (65308-65322): floor(x / 16) - 1 .. floor((x + w) / 16) + 2, then Inflate(28, 28) (63904).
    let mut r = area_to_light(Vec2f::new(1000.0, 500.0), Vec2f::new(1920.0, 1080.0));
    // x: 62 - 1 = 61; (2920 / 16 = 182.5 -> 182) + 2 = 184; y: 31 - 1 = 30; (1580 / 16 = 98.75 -> 98) + 2 = 100.
    assert_eq!(r, Rect::new(61, 30, 123, 70));
    r.inflate(28, 28);
    assert_eq!(r, Rect::new(33, 2, 179, 126));
    // A negative position floors (not truncates): -1 / 16 floors to -1.
    assert_eq!(area_to_light(Vec2f::new(-1.0, -1.0), Vec2f::new(16.0, 16.0)).x, -2);
}

// ---- the music wiring: a scan feeds `trs_audio::MusicScene` and the decisions read it ----

struct NoRandom;
impl AudioRandom for NoRandom {
    fn next_int(&mut self, _max: i32) -> i32 {
        0
    }
    fn next_range(&mut self, min: i32, _max: i32) -> i32 {
        min
    }
    fn next_float(&mut self) -> f32 {
        0.0
    }
}

/// A `MusicScene` for the 1000 x 700 world with the screen centred on tile (500, `cy`), day, clear sky.
fn music_scene_for(cy: i32) -> MusicScene {
    let mut s = MusicScene::default();
    s.screen_width = 1920;
    s.screen_height = 1080;
    s.screen_position = Vec2::new(500.0 * 16.0 + 8.0 - 960.0, cy as f32 * 16.0 + 8.0 - 540.0);
    s.music_volume = 1.0;
    s.max_tiles_x = W as i32;
    s.max_tiles_y = H as i32;
    s.world_surface = 150.0;
    s.rock_layer = 250.0;
    s.day_time = true;
    s.time = 20000.0;
    s.is_async_load_complete = true;
    s
}

fn new_music(s: &MusicScene) -> i32 {
    let mut d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    decide_new_music(s, &mut d, &mut st, &|_| false, &mut NoRandom);
    st.new_music
}

fn tow_music(s: &MusicScene) -> i32 {
    let d = MusicDecideState::default();
    let mut st = MusicState::new(105);
    decide_on_tow_music(s, &d, &mut st);
    st.new_music
}

#[test]
fn scan_output_drives_the_music_decisions() {
    // Surface (tile y 100, above the line 150 * 16 + 540 px): corruption 8, meteor 2, graveyard 53 (decide_tests, rows of
    // `biomes_surface_and_underground`); the tower-of-the-world method: corruption 73, meteor 79.
    let cy = 100;
    let cases: Vec<(&str, u16, i32, i32, i32)> = vec![("corrupt", 23, 300, 8, 73), ("meteor", 37, 75, 2, 79), ("graveyard", 85, 28, 53, 79)];
    for (name, ty, count, expect_new, expect_tow) in cases {
        for (n, zone) in [(count - 1, false), (count, true)] {
            let mut w = world();
            put(&mut w, 500, cy, 0, ty, n);
            let mut m = SceneMetrics::new();
            m.scan(&w, &sw(), &[], &settings(px(500, cy)));
            let mut scene = music_scene_for(cy);
            apply_to_music_scene(&mut scene, &m, &w);
            let (a, b) = (new_music(&scene), tow_music(&scene));
            if zone {
                assert_eq!((a, b), (expect_new, expect_tow), "{name} {n}");
            } else {
                assert_ne!(a, expect_new, "{name} {n}: one tile short is the plain surface music");
            }
        }
    }
    // The centre of the zones is the scan centre (12711: the wall at the centre tile): a Lihzahrd wall gives 26 in the temple.
    let mut w = world();
    put(&mut w, 500, 200, 0, 41, 250);
    w.tile_mut(500, 200).wall = 87;
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[], &settings(px(500, 200)));
    let mut scene = music_scene_for(200);
    apply_to_music_scene(&mut scene, &m, &w);
    assert_eq!(scene.wall_at_center, Some(87));
    assert_eq!(scene.zones.center, Vec2::new(500.0 * 16.0 + 8.0, 200.0 * 16.0 + 8.0));
    // 87 is not a `wallDungeon` wall, so ZoneDungeon is false; the wall-87 branch still gives 26 (decide_tests 'lihzahrd wall').
    assert!(!scene.zones.zone_dungeon);
    assert_eq!(new_music(&scene), 26);
    // A dungeon wall (7) with 250 dungeon bricks: ZoneDungeon, music 23.
    let mut w = world();
    put(&mut w, 500, 200, 0, 41, 250);
    w.tile_mut(500, 200).wall = 7;
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[], &settings(px(500, 200)));
    let mut scene = music_scene_for(200);
    apply_to_music_scene(&mut scene, &m, &w);
    assert!(scene.zones.zone_dungeon);
    assert_eq!(new_music(&scene), 23);
    // Town NPCs and the shadow candle (12367: `townNPCCount >= 3 && !ZoneShadowCandle`) travel in the same struct.
    let npcs: Vec<ScanNpc> = (0..3).map(|i| ScanNpc { active: true, kind: 17 + i, town_npc: true, x: 8000.0, y: 3200.0, width: 20, height: 40 }).collect();
    let w = world();
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &npcs, &settings(px(500, 200)));
    assert_eq!(music_zones(&m).town_npc_count, 3);
    assert!(!music_zones(&m).zone_shadow_candle);
    let mut m = SceneMetrics::new();
    let mut st = settings(px(500, 200));
    st.perspective_player = Some(PerspectivePlayer { selected_item_type: 5322, happy_fun_torch_time: true, ..Default::default() });
    m.scan(&w, &sw(), &npcs, &st);
    let z = music_zones(&m);
    assert!(z.zone_shadow_candle && z.in_torch_god_minigame && z.town_npc_count == 3);
    // The torch god minigame forces track 101 (12717).
    let mut scene = music_scene_for(200);
    apply_to_music_scene(&mut scene, &m, &w);
    assert_eq!(new_music(&scene), 101);
}

#[test]
fn music_box_reaches_the_update_audio_environment() {
    let w = world();
    let mut st = settings(px(500, 200));
    st.perspective_player = Some(PerspectivePlayer { music_box: 27, music_box_silence: true, ..Default::default() });
    let mut m = SceneMetrics::new();
    m.scan(&w, &sw(), &[], &st);
    let mut env = trs_audio::update_audio::MusicEnv::default();
    apply_to_music_env(&mut env, &m);
    assert_eq!((env.active_music_box, env.music_box_silence), (27, true));
    assert_eq!(trs_audio::update_audio::music_box_to_track(env.active_music_box), Some(29));
}

#[test]
fn ocean_depths_agrees_with_the_music_scene_helper() {
    let w = world();
    let mut s = music_scene_for(200);
    s.world_surface = 150.0;
    for (x, y) in [(379, 200), (380, 200), (620, 200), (621, 200), (100, 240), (100, 241)] {
        assert_eq!(scan_at(&w, &sw(), px(x, y)).zone_beach, s.ocean_depths(x, y), "({x}, {y})");
    }
}
