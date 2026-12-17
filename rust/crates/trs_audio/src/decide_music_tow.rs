//! `Main.UpdateAudio_DecideOnTOWMusic` (`Main.cs` 11796-12343; plan 70, 8h6b): the music choice of the drunk world and the
//! "swapped" music (tracks 62-88, the Otherworldly set). Same shape as [`crate::decide_music`]: an NPC scan with its own
//! (smaller) table, then a ladder to `newMusic`. It has no menu branch and no random draw, and no track query.
//! Inputs: the [`MusicScene`], the decide state (only the storm flag) and `MusicState::new_music`.

use crate::decide_music::{scan_npcs, MusicDecideState};
use crate::music_scene::{belongs_to_old_ones_army, MusicScene};
use crate::music_state::MusicState;

/// The scan category of an NPC in the TOW method (11829-12010) and its radius.
pub(crate) fn tow_scan_category(scene: &MusicScene, kind: i32, ai: &[f32; 4], boss: bool) -> (i32, i32) {
    let mut radius = 5000;
    let mut cat = match kind {
        13 | 14 | 15 => 1,
        26 | 27 | 28 | 29 | 111 | 471 | 472 => 11,
        113 | 114 => 3,
        125 | 126 => 2,
        127 | 134 => 2,
        143 | 144 | 145 => 11,
        266 => 1,
        212 | 213 | 214 | 215 | 216 | 252 | 491 | 662 => 8,
        245 => 2,
        222 => 1,
        262 | 263 | 264 => 6,
        381..=392 | 395 | 520 => 9,
        398 => 7,
        422 | 493 | 507 | 517 => 10,
        439 => 2,
        438 => {
            if ai[1] == 1.0 {
                radius = 1600;
                2
            } else {
                0
            }
        }
        379 => {
            if ai[3] >= 0.0 {
                radius = 1600;
                2
            } else {
                0
            }
        }
        657 => 13,
        636 => 14,
        370 => 15,
        668 => 16,
        _ => 0,
    };
    if belongs_to_old_ones_army(kind) {
        cat = 12;
    }
    if scene.remix_world && scene.get_good_world && matches!(kind, 127 | 134 | 125 | 126) {
        cat = 17;
    }
    if cat == 0 && boss {
        cat = 1;
    }
    (cat, radius)
}

/// `Main.UpdateAudio_DecideOnTOWMusic`.
pub fn decide_on_tow_music(scene: &MusicScene, d: &MusicDecideState, state: &mut MusicState) {
    let z = &scene.zones;
    let cat = scan_npcs(scene, false);
    let found = |c: i32| cat == c;
    let flag = found(1);
    let flag3 = found(2);
    let flag4 = found(3);
    let flag5 = found(4);
    let flag6 = found(5);
    let flag7 = found(6);
    let flag8 = found(7);
    let flag9 = found(8);
    let flag10 = found(9);
    let flag11 = found(10);
    let flag12 = found(11);
    let flag13 = found(12);
    let flag14 = found(13);
    let flag15 = found(14);
    let flag16 = found(15);
    let flag2 = found(16);
    let flag17 = found(17);

    if scene.music_volume == 0.0 {
        state.new_music = 0; // 11939-11942
        return;
    }
    let underworld_y = (scene.underworld_layer() * 16) as f32;
    let cy = z.center.y;
    let above_surf = scene.above_surface_line();
    let below_surf = scene.below_surface_line();
    let rock16 = scene.rock_layer * 16.0;
    let half_h = (scene.screen_height / 2) as f64;
    let remix = scene.remix_world;
    let day = scene.day_time;
    let m;

    if scene.credits_event_ongoing {
        m = 89;
    } else if z.in_torch_god_minigame {
        m = 87;
    } else if flag8 {
        m = 84;
    } else if flag17 {
        m = 81;
    } else if flag10 {
        m = 82;
    } else if flag11 {
        m = 83;
    } else if flag7 {
        m = 85;
    } else if flag15 {
        m = 80;
    } else if flag16 {
        m = 80;
    } else if flag3 {
        m = 80;
    } else if flag {
        m = 81;
    } else if flag4 {
        m = 87;
    } else if flag5 {
        m = 81;
    } else if flag6 {
        m = 81;
    } else if flag14 {
        m = 80;
    } else if flag2 {
        m = 80;
    } else if flag9 {
        m = 82;
    } else if flag12 {
        m = 82;
    } else if flag13 {
        m = 82;
    } else if scene.eclipse && above_surf {
        m = 79;
    } else if scene.eclipse && remix {
        m = 79;
    } else if remix && scene.blood_moon && !z.zone_crimson && !z.zone_corrupt && (cy as f64) > rock16 && cy <= underworld_y {
        m = 79;
    } else if remix
        && scene.blood_moon
        && cy > underworld_y
        && ((z.center.x / 16.0) as f64) > scene.max_tiles_x as f64 * 0.37 + 50.0
        && ((z.center.x / 16.0) as f64) < scene.max_tiles_x as f64 * 0.63
    {
        m = 79;
    } else if z.zone_shimmer {
        m = 72;
    } else if z.zone_sandstorm {
        m = 66;
    } else if cy > underworld_y {
        m = 71;
    } else if scene.in_space() {
        m = 70;
    } else if scene.wall_at_center == Some(87) {
        m = 69;
    } else if z.zone_dungeon {
        m = 69;
    } else if (scene.bg_style == 9 && above_surf) || scene.underground_background == 2 {
        m = 68;
    } else if z.zone_corrupt {
        if z.zone_crimson && z.blood_tile_count > z.evil_tile_count {
            m = if below_surf { 76 } else { 75 };
        } else if below_surf {
            m = 74;
        } else {
            m = 73;
        }
    } else if z.zone_crimson {
        m = if below_surf { 76 } else { 75 };
    } else if z.zone_meteor {
        m = 79;
    } else if z.zone_graveyard {
        m = 79;
    } else if z.zone_jungle {
        m = if remix && above_surf { 70 } else { 86 };
    } else if z.zone_snow {
        if remix {
            if (cy as f64) < rock16 + half_h {
                // `Center.Y <= worldSurface * 16 + screenHeight / 2` (not below the line).
                m = if !below_surf { 70 } else { 77 };
            } else {
                m = 72;
            }
        } else if below_surf {
            m = 77;
        } else {
            m = 72;
        }
    } else if !above_surf && !scene.ocean_depths_at_screen_centre() {
        if remix && (cy as f64) >= rock16 + half_h {
            if z.zone_underground_desert {
                m = 66;
            } else if scene.cloud_alpha > 0.0 {
                m = 62;
            } else if z.zone_hallow {
                m = 88;
            } else if z.zone_desert {
                m = 66;
            } else {
                m = 62;
            }
        } else if z.zone_hallow {
            m = 78;
        } else if z.zone_underground_desert {
            m = 66;
        } else {
            m = 65;
        }
    } else if day && z.zone_hallow {
        m = if scene.cloud_alpha > 0.0 && !scene.game_menu { 62 } else { 88 };
    } else if d.windy.should_use_storm_music {
        m = if scene.blood_moon { 79 } else { 62 };
    } else if scene.ocean_depths_at_screen_centre() {
        m = if scene.blood_moon { 79 } else { 67 };
    } else if z.zone_desert {
        m = 66;
    } else if remix {
        m = 70;
    } else if day {
        m = if scene.cloud_alpha > 0.0 && !scene.game_menu { 62 } else { 63 };
    } else if scene.blood_moon {
        m = 79;
    } else {
        // 12293-12300: both the cloudy and the clear branch give 64.
        m = 64;
    }
    state.new_music = m;

    let surface_y = (scene.screen_position.y / 16.0) as f64;
    if (surface_y < scene.world_surface + 10.0 || remix) && scene.pumpkin_moon {
        state.new_music = 82;
    }
    if (surface_y < scene.world_surface + 10.0 || remix) && scene.snow_moon {
        state.new_music = 82;
    }
}
