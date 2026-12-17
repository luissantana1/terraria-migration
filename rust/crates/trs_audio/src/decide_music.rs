//! `Main.UpdateAudio_DecideOnNewMusic` (`Main.cs` 12344-13166; plan 70, 8h6a): the music choice. It scans the NPCs for the
//! first one that is a boss or event enemy and in range of the screen (a table of 24 categories), then walks the
//! ladder of events, biomes, depths and the time of day to `newMusic`.
//!
//! Called as the decide step of [`crate::update_audio::update_audio`] (see [`decide`]). The client-kept values it reads
//! and writes are [`MusicDecideState`] (the `Main` statics `lastMusicPlayed`, `ugMusic`, `dayMusic` and the windy flags)
//! and the shared [`MusicState`] (`newMusic`, `musicFade`, `musicNoCrossFade`, the title music style). Every other input is
//! the [`MusicScene`]. `audioSystem.IsTrackPlaying` is a caller query ([`TrackPlaying`]): it is read before
//! `UpdateAudio`'s `audioSystem.Update`, and the pause and resume that come first leave `IsPlaying` unchanged (cue state
//! law in `music_cue.rs`), so a snapshot taken before the tick is the value vanilla reads. The two `rand.Next(2)` draws
//! (13019 underground, 13126 day) come from the caller's [`AudioRandom`], in order.
//!
//! C# names `flag`, `flag2` ... are kept in the ladder with the category number of the scan table in the comment.

use crate::backend::AudioRandom;
use crate::decide_music_tow::decide_on_tow_music;
use crate::music_scene::{belongs_to_old_ones_army, npc_intersects_screen, MusicScene};
use crate::music_state::{MusicState, TitleMusicStyle};
use crate::update_audio::Decider;
use crate::windy_day::WindyDayState;

/// `audioSystem.IsTrackPlaying(i)` as the decide code reads it.
pub type TrackPlaying<'a> = &'a dyn Fn(usize) -> bool;

/// The `Main` statics the decide code keeps between ticks (client-kept).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MusicDecideState {
    /// `lastMusicPlayed` (2267; starts -1).
    pub last_music_played: i32,
    /// `ugMusic` (1208), `dayMusic` (1206): 0 until first used.
    pub ug_music: i32,
    pub day_music: i32,
    /// `_shouldUseWindyDayMusic`, `_shouldUseStormMusic` and their thresholds.
    pub windy: WindyDayState,
}

impl Default for MusicDecideState {
    fn default() -> MusicDecideState {
        MusicDecideState { last_music_played: -1, ug_music: 0, day_music: 0, windy: WindyDayState::default() }
    }
}

/// The scan category of an NPC in `UpdateAudio_DecideOnNewMusic` (12394-12535), with its radius (5000, or 1600 for the two
/// cases that set it). 0 = none. `boss` is `npc.boss`.
pub(crate) fn new_scan_category(scene: &MusicScene, kind: i32, ai: &[f32; 4], boss: bool) -> (i32, i32) {
    let mut radius = 5000;
    let mut cat = match kind {
        13 | 14 | 15 => 23,
        35 | 36 => 24,
        26 | 27 | 28 | 29 | 111 | 471 | 472 => 11,
        113 | 114 => 2,
        125 | 126 => 21,
        134 | 135 | 136 => 18,
        127 | 128 | 129 | 130 | 131 => 22,
        143 | 144 | 145 | 266 => 3,
        212 | 213 | 214 | 215 | 216 | 252 | 491 | 662 => 8,
        245 => 4,
        222 => 5,
        262 | 263 | 264 => 6,
        381..=392 | 395 | 520 => 9,
        398 => 7,
        422 | 493 | 507 | 517 => 10,
        438 => {
            if ai[1] == 1.0 {
                radius = 1600;
                20
            } else {
                0
            }
        }
        379 => {
            if ai[3] >= 0.0 {
                radius = 1600;
                20
            } else {
                0
            }
        }
        657 => 13,
        636 => 14,
        370 => 15,
        668 => 16,
        50 => 19,
        439 => 20,
        _ => 0,
    };
    if belongs_to_old_ones_army(kind) {
        cat = 12;
    }
    if cat == 0 && boss {
        cat = 1;
    }
    if scene.remix_world && scene.get_good_world && matches!(kind, 127 | 134 | 125 | 126) {
        cat = 17;
    }
    (cat, radius)
}

/// The scan loop (12392-12559 and 11819-12031): the category of the first active, intersecting NPC (`break` after the first
/// hit), `new_table` selecting this method's table or the TOW one. Returns 0 when none.
pub(crate) fn scan_npcs(scene: &MusicScene, new_table: bool) -> i32 {
    if scene.show_splash {
        return 0;
    }
    for npc in &scene.npcs {
        if !npc.active {
            continue;
        }
        let (cat, radius) = if new_table {
            new_scan_category(scene, npc.kind, &npc.ai, npc.boss)
        } else {
            crate::decide_music_tow::tow_scan_category(scene, npc.kind, &npc.ai, npc.boss)
        };
        if cat == 0 {
            continue;
        }
        if npc_intersects_screen(scene, npc, radius) {
            return cat;
        }
    }
    0
}

/// The decide step as `update_audio` calls it: pick the method by [`Decider`] (the caller's closure body).
pub fn decide(
    which: Decider,
    scene: &MusicScene,
    d: &mut MusicDecideState,
    state: &mut MusicState,
    playing: TrackPlaying,
    rng: &mut dyn AudioRandom,
) {
    match which {
        Decider::New => decide_new_music(scene, d, state, playing, rng),
        Decider::Tow => decide_on_tow_music(scene, d, state),
    }
}

fn set_fade(state: &mut MusicState, i: i32, v: f32) {
    if i >= 0 {
        if let Some(f) = state.music_fade.get_mut(i as usize) {
            *f = v;
        }
    }
}

/// `Main.UpdateAudio_DecideOnNewMusic`.
pub fn decide_new_music(
    scene: &MusicScene,
    d: &mut MusicDecideState,
    state: &mut MusicState,
    playing: TrackPlaying,
    rng: &mut dyn AudioRandom,
) {
    let z = &scene.zones;
    let flag23 = z.town_npc_count >= 3 && !z.zone_shadow_candle; // 12367
    let flag24 = scene.slime_rain; // 12368

    // 12371-12383: lastMusicPlayed = the last track whose fade reached exactly 1 while rising above the running maximum.
    let mut num = 0.0f32;
    for i in 0..state.music_fade.len() {
        if state.music_fade[i] > num {
            num = state.music_fade[i];
            if num == 1.0 {
                d.last_music_played = i as i32;
            }
        }
    }
    if d.last_music_played == 50 {
        if let Some(b) = state.music_no_cross_fade.get_mut(51) {
            *b = true;
        }
    }

    // 12388-12559: the scan; `cat` is the table category, `found(c)` is the C# flag of that category.
    let cat = scan_npcs(scene, true);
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
    let flag18 = found(18);
    let flag19 = found(19);
    let flag20 = found(20);
    let flag21 = found(21);
    let flag22 = found(22);
    let flag25 = found(23);
    let flag26 = found(24);

    if scene.music_volume == 0.0 {
        state.new_music = 0; // 12562-12565
        return;
    }
    if scene.game_menu {
        decide_menu(scene, state, playing);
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
    let windy = d.windy.should_use_windy_day_music;
    let storm = d.windy.should_use_storm_music;

    if scene.credits_event_ongoing {
        state.new_music = 89; // 12713
    } else if z.in_torch_god_minigame {
        state.new_music = 101;
    } else if flag8 {
        state.new_music = 38;
    } else if flag17 {
        state.new_music = 25;
    } else if flag10 {
        state.new_music = 37;
    } else if flag11 {
        state.new_music = 34;
    } else if flag7 {
        state.new_music = 24;
    } else if flag15 {
        state.new_music = 57;
    } else if flag16 {
        state.new_music = 58;
    } else if flag18 {
        state.new_music = 92;
    } else if flag21 {
        state.new_music = 97;
    } else if flag22 {
        state.new_music = 98;
    } else if flag19 {
        state.new_music = 93;
    } else if flag20 {
        state.new_music = 94;
    } else if flag3 {
        state.new_music = 12;
    } else if flag {
        state.new_music = 5;
    } else if flag4 {
        state.new_music = 13;
    } else if flag5 {
        state.new_music = 17;
    } else if flag26 {
        state.new_music = 104;
    } else if flag6 {
        state.new_music = 96;
    } else if flag14 {
        state.new_music = 56;
    } else if flag25 {
        state.new_music = 99;
    } else if flag2 {
        state.new_music = 90;
    } else if scene.should_play_rainbow_boulder_music {
        state.new_music = if state.finished_rainbow_boulder_start { 103 } else { 102 };
    } else if flag9 {
        state.new_music = 35;
    } else if flag12 {
        state.new_music = 39;
    } else if flag13 {
        state.new_music = 41;
    } else if scene.eclipse && !remix && above_surf {
        state.new_music = 27;
    } else if scene.eclipse && remix && (cy as f64) > rock16 {
        state.new_music = 27;
    } else if flag24 && !z.zone_graveyard && (!scene.blood_moon || day) && above_surf {
        state.new_music = 48;
    } else if remix
        && scene.blood_moon
        && !z.zone_crimson
        && !z.zone_corrupt
        && (cy as f64) > rock16
        && cy <= underworld_y
    {
        state.new_music = 2;
    } else if remix
        && scene.blood_moon
        && cy > underworld_y
        && ((z.center.x / 16.0) as f64) > scene.max_tiles_x as f64 * 0.37 + 50.0
        && ((z.center.x / 16.0) as f64) < scene.max_tiles_x as f64 * 0.63
    {
        state.new_music = 2;
    } else if z.zone_shimmer {
        state.new_music = 91;
    } else if flag23
        && day
        && ((scene.cloud_alpha == 0.0 && !windy) || !above_surf)
        && !z.zone_graveyard
    {
        state.new_music = 46;
    } else if flag23 && !day && ((!scene.blood_moon && scene.cloud_alpha == 0.0) || !above_surf) && !z.zone_graveyard {
        state.new_music = 47;
    } else if z.zone_sandstorm {
        state.new_music = 40;
    } else if cy > underworld_y {
        state.new_music = 36;
    } else if scene.in_space() {
        state.new_music = if day { 42 } else { 15 };
    } else if scene.wall_at_center == Some(87) {
        state.new_music = 26;
    } else if z.zone_dungeon {
        state.new_music = 23;
    } else if (scene.bg_style == 9 && above_surf) || scene.underground_background == 2 {
        state.new_music = 29;
    } else if z.zone_corrupt {
        if z.zone_crimson && z.blood_tile_count > z.evil_tile_count {
            state.new_music = if below_surf { 33 } else { 16 };
        } else if below_surf {
            state.new_music = 10;
        } else {
            state.new_music = 8;
        }
    } else if z.zone_crimson {
        state.new_music = if below_surf { 33 } else { 16 };
    } else if z.zone_meteor {
        state.new_music = 2;
    } else if z.zone_graveyard {
        state.new_music = 53;
    } else if z.zone_underground_desert {
        state.new_music = 61;
    } else if z.zone_desert {
        state.new_music = 21;
    } else if z.zone_jungle {
        let rock_line = rock16 + half_h; // rockLayer * 16 + screenHeight / 2
        let rock_minus_50 = (scene.rock_layer - 50.0) * 16.0 + half_h;
        if remix {
            if (cy as f64) > rock_line {
                state.new_music = 7;
            } else if state.new_music == 7 && (cy as f64) > rock_minus_50 {
                state.new_music = 7;
            } else if above_surf {
                state.new_music = if day { 42 } else { 15 };
            } else {
                state.new_music = 54;
            }
        } else if (cy as f64) > rock_line {
            state.new_music = 54;
        } else if state.new_music == 54 && (cy as f64) > rock_minus_50 {
            state.new_music = 54;
        } else if storm && above_surf {
            state.new_music = 52;
        } else if day {
            state.new_music = 7;
        } else {
            state.new_music = 55;
        }
    } else if z.zone_snow {
        if below_surf {
            if remix && (cy as f64) > rock16 + half_h {
                state.new_music = 14;
            } else {
                state.new_music = 20;
            }
        } else if remix {
            state.new_music = if day { 42 } else { 15 };
        } else {
            state.new_music = 14;
        }
    } else if !above_surf && (remix || !scene.ocean_depths_at_screen_centre()) {
        // Underground (12990-13047): `Center.Y >= worldSurface * 16 + screenHeight / 2`.
        if z.zone_hallow {
            if remix && (cy as f64) >= rock16 + half_h {
                state.new_music = 9;
            } else {
                state.new_music = 11;
            }
        } else {
            if d.ug_music == 0 {
                d.ug_music = 4;
            }
            if !playing(4) && !playing(31) {
                if state.music_fade.get(4).copied() == Some(1.0) {
                    set_fade(state, 31, 1.0);
                }
                if state.music_fade.get(31).copied() == Some(1.0) {
                    set_fade(state, 4, 1.0);
                }
                match rng.next_int(2) {
                    0 => {
                        d.ug_music = 4;
                        set_fade(state, 31, 0.0);
                    }
                    1 => {
                        d.ug_music = 31;
                        set_fade(state, 4, 0.0);
                    }
                    _ => {}
                }
            }
            state.new_music = d.ug_music;
            if remix && ((cy / 16.0) as f64) > scene.rock_layer && cy / 16.0 < (scene.max_tiles_y - 350) as f32 {
                if scene.cloud_alpha > 0.0 {
                    state.new_music = 19;
                } else if z.zone_desert {
                    state.new_music = 21;
                } else if windy {
                    state.new_music = 44;
                }
            }
        }
    } else if day && z.zone_hallow {
        if storm {
            state.new_music = 52;
        } else if scene.cloud_alpha > 0.0 && !scene.game_menu {
            state.new_music = 19;
        } else if windy && !remix {
            state.new_music = 44;
        } else {
            state.new_music = 9;
        }
    } else if storm {
        state.new_music = if scene.blood_moon { 2 } else { 52 };
    } else if scene.ocean_depths_at_screen_centre() {
        if scene.blood_moon {
            state.new_music = 2;
        } else if flag23 {
            state.new_music = if day { 46 } else { 47 };
        } else {
            state.new_music = if day { 22 } else { 43 };
        }
    } else if remix {
        state.new_music = if day { 42 } else { 15 };
    } else if day {
        if scene.cloud_alpha > 0.0 && !scene.game_menu {
            state.new_music = if scene.time < 10800.0 { 59 } else { 19 };
        } else {
            if d.day_music == 0 {
                d.day_music = 1;
            }
            if !playing(1) && !playing(18) {
                if rng.next_int(2) == 0 {
                    d.day_music = 1;
                } else {
                    d.day_music = 18;
                }
            }
            state.new_music = d.day_music;
            if windy && !remix {
                state.new_music = 44;
            }
        }
    } else if !day {
        if scene.blood_moon {
            state.new_music = 2;
        } else if scene.cloud_alpha > 0.0 && !scene.game_menu {
            state.new_music = 19;
        } else {
            state.new_music = 3;
        }
    }

    let surface_y = (scene.screen_position.y / 16.0) as f64;
    if (surface_y < scene.world_surface + 10.0 || remix) && scene.pumpkin_moon {
        state.new_music = 30;
    }
    if (surface_y < scene.world_surface + 10.0 || remix) && scene.snow_moon {
        state.new_music = 32;
    }
}

/// The `gameMenu` branch (12566-12705): the title and world-generation screens.
fn decide_menu(scene: &MusicScene, state: &mut MusicState, playing: TrackPlaying) {
    if scene.net_mode != 2 {
        if scene.drunk_world_gen {
            if scene.remix_world_gen {
                state.new_music = 70;
            } else if scene.only_shimmer_ocean_worlds_generation {
                state.new_music = 72;
            } else if scene.vampire_seed {
                state.new_music = 75;
            } else if scene.not_the_bees_world {
                state.new_music = 86;
            } else {
                state.new_music = 60;
            }
        } else if scene.remix_world_gen {
            state.new_music = 8;
        } else if scene.menu_mode == 3000 {
            state.new_music = 89;
        } else if scene.tenth_anniversary_world_gen {
            state.new_music = 11;
        } else if scene.play_old_tile && state.title_music_style == TitleMusicStyle::Current {
            state.new_music = 6;
        } else if !scene.is_async_load_complete
            && (state.title_music_style == TitleMusicStyle::Current
                || (state.title_music_style == TitleMusicStyle::Random
                    && state.title_music_style_random == TitleMusicStyle::Current))
        {
            state.new_music = 50;
        } else if !playing(50) {
            let mut style = state.title_music_style;
            if style == TitleMusicStyle::Random {
                style = state.title_music_style_random;
            }
            state.new_music = match style {
                TitleMusicStyle::Console => 60,
                TitleMusicStyle::Old => 6,
                _ => 51,
            };
            if state.music_no_cross_fade.get(state.new_music as usize).copied() == Some(true) {
                let n = state.new_music;
                set_fade(state, n, 1.0);
            }
        }
    } else {
        state.new_music = 0;
    }
}
