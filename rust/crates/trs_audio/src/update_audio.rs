//! `Main.UpdateAudio` (plan 70, 8h5b; `Main.cs` 11180-11795): the once-per-client-tick music update. The music box to
//! track table, the pause and resume rule, the Moon Lord countdown and music-box silence volume, the per-track volume
//! (62-88 x 0.9, 52 x 1.15), the rain (28) and wind (45) loops, the crossfade through `musicFade`, the error counter,
//! and the 8a trace record.
//!
//! **Order with the decide parts.** Vanilla runs `UpdateAudio_DecideOnNewMusic` or `..._DecideOnTOWMusic` in the middle
//! of this method (they read and write `newMusic`, `musicFade`, `musicNoCrossFade`). [`update_audio`] takes the decide
//! step as a closure, called at the same point with the chosen [`Decider`] and the client-kept [`MusicState`]; 8h6
//! supplies the real closure, tests a stub. The box table then overrides `newMusic` exactly as vanilla does.
//!
//! **Inputs** are [`MusicEnv`] (what `UpdateAudio` reads from `Main`, every field with its C# line); the outputs are
//! calls on the [`IAudioSystem`] (the music backend), the [`UpdateAudioOutput`] (effects the caller performs: the
//! sound engine update, the ambient-sound stop, the chat line, the music-off write) and the per-tick
//! [`MusicTrace`] in the form the 8a `AUDIO_TRACE` records.

use crate::music_cue::{AudioError, AudioResult};
use crate::music_state::MusicState;
use crate::music_system::IAudioSystem;

/// What `UpdateAudio` reads from `Main`, `SceneMetrics`, `NPC`, `FocusHelper` and `SoundEngine`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MusicEnv {
    /// `SoundEngine.IsAudioSupported` (11182).
    pub audio_supported: bool,
    /// `_musicLoaded` (11182; set at 11015 when `LoadMusic_InSteps` is done).
    pub music_loaded: bool,
    /// `dedServ` (11187, 11196).
    pub ded_serv: bool,
    /// `showSplash` (11187).
    pub show_splash: bool,
    /// `musicVolume` (11191, 11646, 11688).
    pub music_volume: f32,
    /// `ambientVolume` (11721, 11725, 11749, 11753).
    pub ambient_volume: f32,
    /// `FocusHelper.AllowMusic` (11200).
    pub allow_music: bool,
    /// `gameMenu` (11214, 11226).
    pub game_menu: bool,
    /// `drunkWorld` (11210, 11216), `remixWorld`, `getGoodWorld` (11216).
    pub drunk_world: bool,
    pub remix_world: bool,
    pub get_good_world: bool,
    /// `SceneMetrics.ActiveMusicBox` (11237...; -1 = none).
    pub active_music_box: i32,
    /// `SceneMetrics.MusicBoxSilence` (11642).
    pub music_box_silence: bool,
    /// `NPC.MoonLordCountdown` (11654) and `NPC.MaxMoonLordCountdown` (11656, default 3600).
    pub moon_lord_countdown: i32,
    pub max_moon_lord_countdown: i32,
    /// `shimmerAlpha` (11695), `cloudAlpha` (11714), `windSpeedCurrent` (11735, 11745), `atmo` (11716, 11744).
    pub shimmer_alpha: f32,
    pub cloud_alpha: f32,
    pub wind_speed_current: f32,
    pub atmo: f32,
    /// `SceneMetrics.ZoneRain`, `.ZoneSnow` (11717), `.SurfaceAtmospherics` (11745).
    pub zone_rain: bool,
    pub zone_snow: bool,
    pub surface_atmospherics: bool,
}

impl Default for MusicEnv {
    /// A playable title-screen-like default (audio on, loaded, client, volumes full, no zones).
    fn default() -> MusicEnv {
        MusicEnv {
            audio_supported: true,
            music_loaded: true,
            ded_serv: false,
            show_splash: false,
            music_volume: 1.0,
            ambient_volume: 1.0,
            allow_music: true,
            game_menu: false,
            drunk_world: false,
            remix_world: false,
            get_good_world: false,
            active_music_box: -1,
            music_box_silence: false,
            moon_lord_countdown: 0,
            max_moon_lord_countdown: 3600,
            shimmer_alpha: 0.0,
            cloud_alpha: 0.0,
            wind_speed_current: 0.0,
            atmo: 1.0,
            zone_rain: false,
            zone_snow: false,
            surface_atmospherics: false,
        }
    }
}

/// Which decide method `UpdateAudio` runs (11214-11232).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decider {
    /// `UpdateAudio_DecideOnNewMusic` (8h6a).
    New,
    /// `UpdateAudio_DecideOnTOWMusic` (8h6b).
    Tow,
}

/// The per-tick decision record: the 8a `AudioRecorder.Music(cur, next, fade, allow)` line, taken at the same point (just
/// before `UpdateAudioEngine`, after the track loop). Field for field the JSON line
/// `{"seq","tick","ev":"music","cur","new","fade_cur","fade_new","allow","ambient_on"}`; `fades` is the whole
/// `musicFade` array after the loop (the recorder reads it too, but logs only the two and the count).
#[derive(Clone, Debug, PartialEq)]
pub struct MusicTrace {
    /// The recorder's tick (1 for the first record).
    pub tick: u64,
    /// `Main.curMusic` (after the countdown and silence overrides).
    pub cur: i32,
    /// `Main.newMusic` (after the music box table and the volume-zero override).
    pub new: i32,
    /// `musicFade[cur]` and `musicFade[new]`; `None` when the index is outside the array (the recorder logs `null`).
    pub fade_cur: Option<f32>,
    pub fade_new: Option<f32>,
    /// `allowMusic`.
    pub allow: bool,
    /// The count of tracks with a fade above 0.
    pub ambient_on: i32,
    pub fades: Vec<f32>,
}

impl MusicTrace {
    /// The recorder's JSON line for this record (`seq` is the recorder's line counter, which also counts sound lines).
    pub fn json_line(&self, seq: u64) -> String {
        let f = |v: Option<f32>| v.map(csharp_r_f32).unwrap_or_else(|| "null".to_string());
        format!(
            "{{\"seq\":{},\"tick\":{},\"ev\":\"music\",\"cur\":{},\"new\":{},\"fade_cur\":{},\"fade_new\":{},\"allow\":{},\"ambient_on\":{}}}",
            seq,
            self.tick,
            self.cur,
            self.new,
            f(self.fade_cur),
            f(self.fade_new),
            if self.allow { "true" } else { "false" },
            self.ambient_on
        )
    }
}

/// `float.ToString("R", InvariantCulture)`: the shortest round-trip digits, in .NET's layout (scientific below 1e-5 and
/// from 1e15, as `1E-05`, `1.5E+15`).
pub fn csharp_r_f32(v: f32) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    let sci = format!("{:e}", v); // shortest digits, "d.ddde-5"
    let (mant, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    if (-4..15).contains(&exp) {
        format!("{}", v)
    } else {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}E{}{:02}", mant, sign, exp.abs())
    }
}

/// A chat line the caller shows (`NewText(text, r, g, b)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    pub text: &'static str,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// What one `UpdateAudio` call asks of the caller, besides the backend calls it made itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpdateAudioOutput {
    /// The early return at 11182 did not apply (audio supported and music loaded).
    pub ran: bool,
    /// `SoundEngine.Update()` (11187), run first.
    pub sound_engine_update: bool,
    /// `SoundEngine.StopAmbientSounds()` (11204: focus lost).
    pub stop_ambient_sounds: bool,
    /// Which decide method was run (None on a dedicated server or an error before it).
    pub decider: Option<Decider>,
    /// The record taken before `UpdateAudioEngine` (None if the tick ended earlier).
    pub trace: Option<MusicTrace>,
    /// The exception text of a caught fault (vanilla appends it to `musicerror.log` on Linux: the caller writes it).
    pub fault: Option<String>,
    /// `NewText("Music Disabled", 255, 0, 0)` after 100 faults.
    pub chat: Option<ChatLine>,
    /// `musicVolume = 0f` after 100 faults: the caller stores it in the settings value it passes as `music_volume`.
    pub music_volume_zeroed: bool,
}

/// The music box to track table (`Main.cs` 11237-11640): `SceneMetrics.ActiveMusicBox` to `newMusic`. `None` for a box
/// outside 0-99 (vanilla leaves `newMusic` alone).
pub fn music_box_to_track(active_music_box: i32) -> Option<i32> {
    usize::try_from(active_music_box).ok().and_then(|i| MUSIC_BOX_TRACKS.get(i)).map(|t| *t as i32)
}

/// Indexed by `ActiveMusicBox`; the value is the music id. Generated from the 100 `if` lines of `UpdateAudio`.
#[rustfmt::skip]
pub const MUSIC_BOX_TRACKS: [u8; 100] = [
    1, 2, 3, 6, 4, 5, 7, 8, 10, 9, 12, 11, 13, 14, 15, 16, 17, 18, 19, 20,
    21, 22, 23, 24, 25, 26, 27, 29, 30, 31, 32, 33, 38, 37, 35, 36, 34, 39, 40, 41,
    44, 48, 42, 43, 46, 47, 49, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83,
    84, 85, 86, 87, 88, 89, 90, 91, 93, 96, 95, 94, 97, 98, 92, 99, 101, 100, 104, 103,
];

/// `Main.UpdateAudio_DecideOnNewMusic`/`TOW` selection (11210-11232) and the `TOWMusicUnlocked` and `swapMusic` side
/// effects on the state.
pub fn choose_decider(env: &MusicEnv, state: &mut MusicState) -> Decider {
    if env.drunk_world {
        state.tow_music_unlocked = true;
    }
    if env.game_menu {
        state.swap_music = false;
    }
    let flag = env.drunk_world && !env.remix_world && !env.get_good_world;
    if state.swap_music {
        if flag {
            Decider::New
        } else {
            Decider::Tow
        }
    } else if !env.game_menu & flag {
        Decider::Tow
    } else {
        Decider::New
    }
}

fn fade_at(fade: &[f32], i: i32) -> AudioResult<f32> {
    if i < 0 {
        return Err(AudioError::index());
    }
    fade.get(i as usize).copied().ok_or_else(AudioError::index)
}

/// `Main.UpdateAudio`. `decide` is the decide step (8h6): it is called once with the chosen [`Decider`], after the pause
/// or resume and before the box table, and sets `state.new_music` (and the fades it touches).
pub fn update_audio<A: IAudioSystem + ?Sized>(
    env: &MusicEnv,
    state: &mut MusicState,
    audio: &mut A,
    decide: &mut dyn FnMut(Decider, &mut MusicState),
) -> UpdateAudioOutput {
    let mut out = UpdateAudioOutput::default();
    if !env.audio_supported || !env.music_loaded {
        return out;
    }
    out.ran = true;
    if !env.ded_serv && !env.show_splash {
        out.sound_engine_update = true;
    }
    if env.music_volume == 0.0 {
        state.cur_music = 0;
    }
    match run_tick(env, state, audio, decide, &mut out) {
        Ok(()) => {}
        Err(e) => {
            // The catch block (11776-11793). The Linux `musicerror.log` write is the caller's.
            out.fault = Some(e.0);
            state.music_error += 1;
            if state.music_error >= 100 {
                out.chat = Some(ChatLine { text: "Music Disabled", r: 255, g: 0, b: 0 });
                state.music_error = 0;
                out.music_volume_zeroed = true;
            }
        }
    }
    out
}

fn run_tick<A: IAudioSystem + ?Sized>(
    env: &MusicEnv,
    state: &mut MusicState,
    audio: &mut A,
    decide: &mut dyn FnMut(Decider, &mut MusicState),
    out: &mut UpdateAudioOutput,
) -> AudioResult {
    if env.ded_serv {
        return Ok(());
    }
    let allow_music = env.allow_music;
    if !allow_music {
        audio.pause_all(&state.music_fade)?;
        out.stop_ambient_sounds = true;
    } else {
        audio.resume_all(&state.music_fade)?;
    }
    let decider = choose_decider(env, state);
    out.decider = Some(decider);
    decide(decider, state);

    if let Some(t) = music_box_to_track(env.active_music_box) {
        state.new_music = t;
    }
    let silence = env.music_box_silence;
    if env.music_volume == 0.0 {
        state.new_music = 0;
    }
    audio.update()?;
    audio.update_misc();
    state.cur_music = state.new_music;

    let max_music = state.max_music() as i32;
    let mut num = 1.0f32;
    if env.moon_lord_countdown > 0 {
        num = env.moon_lord_countdown as f32 / env.max_moon_lord_countdown as f32;
        num *= num;
        if env.moon_lord_countdown as f32 > env.max_moon_lord_countdown as f32 * 0.2f32 {
            // MathHelper.Lerp(0f, 1f, num) = 0 + (1 - 0) * num
            num = 0.0f32 + (1.0f32 - 0.0f32) * num;
        } else {
            num = 0.0;
            state.cur_music = 0;
        }
        if env.moon_lord_countdown == 1 && state.cur_music >= 1 && state.cur_music < max_music {
            state.music_fade[state.cur_music as usize] = 0.0;
        }
    }
    state.music_silencer_counter += if silence { 1 } else { -1 };
    let cap = 240;
    state.music_silencer_counter = state.music_silencer_counter.clamp(0, cap);
    if state.music_silencer_counter > 0 {
        let mut num3 = state.music_silencer_counter as f32 / cap as f32;
        num3 *= num3;
        num *= 1.0 - num3;
        if num3 == 1.0 {
            state.cur_music = 0;
        }
    }
    let is_main_track_audible = fade_at(&state.music_fade, state.cur_music)? > 0.25;

    for i in 1..state.max_music() {
        let mut num4 = state.music_fade[i] * env.music_volume * num;
        if (62..=88).contains(&i) {
            num4 *= 0.9;
        } else if i == 52 {
            num4 *= 1.15;
            if num4 > 1.0 {
                num4 = 1.0;
            }
        }
        let shimmer = env.shimmer_alpha;
        match i {
            28 => {
                let num10 = 0.5f32;
                let mut num11 = env.cloud_alpha / 9.0 * 10.0 * num10 + (1.0 - num10);
                if shimmer > 0.0 {
                    num11 *= 1.0 - shimmer;
                }
                if num11 > 1.0 {
                    num11 = 1.0;
                }
                num11 *= (env.atmo as f64).powf(4.0) as f32;
                let raining = env.zone_rain && !env.zone_snow;
                let mut track_volume = state.music_fade[i];
                if raining {
                    audio.update_ambient_cue_state(i, allow_music, &mut track_volume, env.ambient_volume * num11)?;
                } else {
                    audio.update_ambient_cue_toward_stopping(i, 0.005, &mut track_volume, env.ambient_volume * num11)?;
                }
                state.music_fade[i] = track_volume;
            }
            45 => {
                let num6 = 0.7f32;
                let mut num7 = env.wind_speed_current.abs() * num6 + (1.0 - num6);
                if shimmer > 0.0 {
                    num7 *= 1.0 - shimmer;
                }
                if num7 > 1.0 {
                    num7 = 1.0;
                }
                num7 *= 0.9;
                let num8 = 20.0f32;
                num7 *= (env.atmo as f64).powf(4.0) as f32;
                let windy = env.wind_speed_current.abs() >= num8 / 50.0 && env.surface_atmospherics;
                let mut track_volume = state.music_fade[i];
                if windy {
                    audio.update_ambient_cue_state(i, allow_music, &mut track_volume, env.ambient_volume * num7)?;
                } else {
                    audio.update_ambient_cue_toward_stopping(i, 0.005, &mut track_volume, env.ambient_volume * num7)?;
                }
                state.music_fade[i] = track_volume;
            }
            _ => {
                if i as i32 == state.cur_music {
                    let ev = audio.update_common_track(allow_music, i, num4, &mut state.music_fade[i])?;
                    if let Some(ev) = ev {
                        audio.fire_play_callback(ev, state);
                    }
                } else {
                    audio.update_common_track_toward_stopping(i, num4, &mut state.music_fade[i], is_main_track_audible, state.cur_music)?;
                }
            }
        }
    }

    // The 8a recorder call (`AudioRecorder.Music`), placed before `UpdateAudioEngine` by the rewriter.
    state.trace_tick += 1;
    let ambient_on = state.music_fade.iter().filter(|f| **f > 0.0).count() as i32;
    out.trace = Some(MusicTrace {
        tick: state.trace_tick,
        cur: state.cur_music,
        new: state.new_music,
        fade_cur: fade_at(&state.music_fade, state.cur_music).ok(),
        fade_new: fade_at(&state.music_fade, state.new_music).ok(),
        allow: allow_music,
        ambient_on,
        fades: state.music_fade.clone(),
    });
    audio.update_audio_engine()?;
    if state.music_error > 0 {
        state.music_error -= 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music_cue::fake::*;
    use crate::music_state::{rainbow_boulder_callback, MusicState};
    use crate::music_system::LegacyAudioSystem;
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

    fn tick(env: &MusicEnv, st: &mut MusicState, a: &mut LegacyAudioSystem, new: i32) -> UpdateAudioOutput {
        update_audio(env, st, a, &mut |_, s| s.new_music = new)
    }

    #[test]
    fn box_table_matches_the_pristine_source() {
        // 30 boxes and all 100: the table equals the `if` ladder in Main.cs (skipped when the source is absent).
        assert_eq!(music_box_to_track(0), Some(1));
        assert_eq!(music_box_to_track(3), Some(6));
        assert_eq!(music_box_to_track(27), Some(29));
        assert_eq!(music_box_to_track(99), Some(103));
        assert_eq!(music_box_to_track(-1), None);
        assert_eq!(music_box_to_track(100), None);
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pristine/Terraria/Main.cs");
        let Ok(src) = std::fs::read_to_string(&p) else { return };
        let lines: Vec<&str> = src.lines().skip(11236).take(409).collect();
        let text = lines.join("\n");
        let mut found = 0;
        let mut rest = text.as_str();
        while let Some(i) = rest.find("ActiveMusicBox == ") {
            rest = &rest[i + 18..];
            let box_id: usize = rest[..rest.find(')').unwrap()].parse().unwrap();
            let j = rest.find("newMusic = ").unwrap();
            let t: u8 = rest[j + 11..rest[j..].find(';').unwrap() + j].parse().unwrap();
            assert_eq!(MUSIC_BOX_TRACKS[box_id], t, "box {box_id}");
            found += 1;
        }
        assert_eq!(found, 100);
    }

    #[test]
    fn early_returns() {
        let (f, mut a, mut st) = rig();
        let env = MusicEnv { audio_supported: false, ..Default::default() };
        let o = tick(&env, &mut st, &mut a, 1);
        assert!(!o.ran && o.trace.is_none());
        let env = MusicEnv { music_loaded: false, ..Default::default() };
        assert!(!tick(&env, &mut st, &mut a, 1).ran);
        // Dedicated server: SoundEngine is not updated, the music code returns before the decide.
        let env = MusicEnv { ded_serv: true, ..Default::default() };
        let o = tick(&env, &mut st, &mut a, 1);
        assert!(o.ran && !o.sound_engine_update && o.decider.is_none() && o.trace.is_none());
        // Splash: no engine update either, but the music runs.
        let env = MusicEnv { show_splash: true, ..Default::default() };
        let o = tick(&env, &mut st, &mut a, 1);
        assert!(!o.sound_engine_update && o.trace.is_some());
        assert!(f.lock().unwrap().log.iter().any(|e| matches!(e, Ev::UpdateEngine)));
    }

    #[test]
    fn decider_rules() {
        let mut st = MusicState::new(105);
        let base = MusicEnv::default();
        assert_eq!(choose_decider(&base, &mut st), Decider::New);
        let drunk = MusicEnv { drunk_world: true, ..base };
        assert_eq!(choose_decider(&drunk, &mut st), Decider::Tow);
        assert!(st.tow_music_unlocked);
        let remix = MusicEnv { drunk_world: true, remix_world: true, ..base };
        assert_eq!(choose_decider(&remix, &mut st), Decider::New);
        let menu = MusicEnv { drunk_world: true, game_menu: true, ..base };
        assert_eq!(choose_decider(&menu, &mut st), Decider::New);
        st.swap_music = true;
        assert_eq!(choose_decider(&drunk, &mut st), Decider::New);
        assert_eq!(choose_decider(&base, &mut st), Decider::Tow);
        // The menu clears the swap.
        choose_decider(&menu, &mut st);
        assert!(!st.swap_music);
    }

    #[test]
    fn first_tick_plays_at_volume_zero_and_ramps() {
        let (f, mut a, mut st) = rig();
        let env = MusicEnv::default();
        let o = tick(&env, &mut st, &mut a, 42);
        let t = o.trace.unwrap();
        assert_eq!((t.tick, t.cur, t.new, t.allow), (1, 42, 42, true));
        // Volume is computed from the fade before the increment.
        assert_eq!(f.lock().unwrap().volume_of("Music_42"), Some(0.0));
        assert_eq!(t.fade_cur, Some(0.005));
        assert_eq!(t.ambient_on, 2); // track 50 starts at 1, track 42 at 0.005
        tick(&env, &mut st, &mut a, 42);
        assert_eq!(f.lock().unwrap().volume_of("Music_42"), Some(0.005));
    }

    #[test]
    fn scripted_title_to_game_to_biome_pause_menu() {
        let (f, mut a, mut st) = rig();
        let mut env = MusicEnv { game_menu: true, ..Default::default() };
        let vol = |f: &Arc<Mutex<FakeMusicBackend>>, n: &str| f.lock().unwrap().volume_of(n).unwrap();
        let state = |f: &Arc<Mutex<FakeMusicBackend>>, n: &str| f.lock().unwrap().state_of(n);
        // Title screen: music 6 fades in for 100 ticks.
        for k in 1..=100 {
            let o = tick(&env, &mut st, &mut a, 6);
            let t = o.trace.unwrap();
            assert_eq!(t.cur, 6, "tick {k}");
        }
        assert!((st.music_fade[6] - 0.5).abs() < 1e-4);
        assert_eq!(state(&f, "Music_6"), Some(CueState::Playing));
        // Game start: music 1 (Overworld day) takes over; 6 keeps playing at full fade until 1 is audible (> 0.25).
        env.game_menu = false;
        let six = st.music_fade[6];
        for _ in 0..51 {
            tick(&env, &mut st, &mut a, 1);
            assert_eq!(st.music_fade[6], six, "old track holds while the new one is under 0.25");
        }
        assert!(st.music_fade[1] > 0.25 - 1e-4);
        // Crossfade: from now 6 fades 0.005 a tick, 1 rises 0.005 a tick.
        let mut prev6 = st.music_fade[6];
        let mut prev1 = st.music_fade[1];
        for _ in 0..40 {
            tick(&env, &mut st, &mut a, 1);
            assert!((prev6 - st.music_fade[6] - 0.005).abs() < 1e-6 || st.music_fade[6] == 0.0);
            assert!((st.music_fade[1] - prev1 - 0.005).abs() < 1e-6);
            prev6 = st.music_fade[6];
            prev1 = st.music_fade[1];
        }
        for _ in 0..80 {
            tick(&env, &mut st, &mut a, 1);
        }
        assert_eq!(st.music_fade[6], 0.0);
        assert_eq!(state(&f, "Music_6"), Some(CueState::Stopped));
        // Biome change to 5 (Night? any): 1 holds until 5 is audible, then fades out.
        for _ in 0..60 {
            tick(&env, &mut st, &mut a, 5);
        }
        assert!(st.music_fade[5] > 0.25 && st.music_fade[1] < 1.0);
        for _ in 0..300 {
            tick(&env, &mut st, &mut a, 5);
        }
        assert_eq!(st.music_fade[1], 0.0);
        assert_eq!(state(&f, "Music_1"), Some(CueState::Stopped));
        assert_eq!(st.music_fade[5], 1.0);
        // Pause (focus lost): tracks with a fade pause, ambient sounds stop, the fade still moves.
        env.allow_music = false;
        let o = tick(&env, &mut st, &mut a, 5);
        assert!(o.stop_ambient_sounds && !o.trace.unwrap().allow);
        assert_eq!(state(&f, "Music_5"), Some(CueState::Paused));
        let plays = f.lock().unwrap().count(|e| matches!(e, Ev::Play(_)));
        tick(&env, &mut st, &mut a, 5);
        assert_eq!(f.lock().unwrap().count(|e| matches!(e, Ev::Play(_))), plays, "paused cue is not restarted");
        // Resume.
        env.allow_music = true;
        let o = tick(&env, &mut st, &mut a, 5);
        assert!(!o.stop_ambient_sounds);
        assert_eq!(state(&f, "Music_5"), Some(CueState::Playing));
        // Menu with music volume zero: cur and new are 0 and every track is silenced and stopped.
        env.music_volume = 0.0;
        env.game_menu = true;
        let o = tick(&env, &mut st, &mut a, 6);
        let t = o.trace.unwrap();
        assert_eq!((t.cur, t.new), (0, 0));
        assert_eq!(st.music_fade[5], 0.0);
        assert_eq!(state(&f, "Music_5"), Some(CueState::Stopped));
        assert_eq!(st.music_fade.iter().filter(|x| **x > 0.0).count(), 0);
    }

    #[test]
    fn per_track_volume_factors() {
        let (f, mut a, mut st) = rig();
        let env = MusicEnv { music_volume: 0.5, ..Default::default() };
        st.music_fade[70] = 1.0;
        tick(&env, &mut st, &mut a, 70);
        assert_eq!(f.lock().unwrap().volume_of("Music_70"), Some(1.0f32 * 0.5 * 1.0 * 0.9));
        let (f, mut a, mut st) = rig();
        st.music_fade[52] = 0.9;
        tick(&env, &mut st, &mut a, 52);
        assert_eq!(f.lock().unwrap().volume_of("Music_52"), Some(0.9f32 * 0.5 * 1.0 * 1.15));
        let (f, mut a, mut st) = rig();
        st.music_fade[52] = 1.0;
        let env1 = MusicEnv::default();
        tick(&env1, &mut st, &mut a, 52);
        assert_eq!(f.lock().unwrap().volume_of("Music_52"), Some(1.0), "capped at 1");
    }

    #[test]
    fn music_box_overrides_the_decision_and_silence_fades_out() {
        let (_f, mut a, mut st) = rig();
        let env = MusicEnv { active_music_box: 3, ..Default::default() };
        let o = tick(&env, &mut st, &mut a, 42);
        let t = o.trace.unwrap();
        assert_eq!((t.cur, t.new), (6, 6));
        // Box silence: after 240 ticks the counter is full, cur is 0.
        let env = MusicEnv { music_box_silence: true, ..Default::default() };
        let mut last = None;
        for _ in 0..240 {
            last = tick(&env, &mut st, &mut a, 42).trace;
        }
        assert_eq!(st.music_silencer_counter, 240);
        assert_eq!(last.unwrap().cur, 0);
        let env = MusicEnv::default();
        tick(&env, &mut st, &mut a, 42);
        assert_eq!(st.music_silencer_counter, 239);
    }

    #[test]
    fn moon_lord_countdown_volume_and_cutoff() {
        let (f, mut a, mut st) = rig();
        st.music_fade[42] = 1.0;
        let env = MusicEnv { moon_lord_countdown: 1800, max_moon_lord_countdown: 3600, ..Default::default() };
        tick(&env, &mut st, &mut a, 42);
        let n = 1800.0f32 / 3600.0;
        assert_eq!(f.lock().unwrap().volume_of("Music_42"), Some(1.0f32 * 1.0 * (n * n)));
        // Below 20 percent: music off.
        let env = MusicEnv { moon_lord_countdown: 600, max_moon_lord_countdown: 3600, ..Default::default() };
        let o = tick(&env, &mut st, &mut a, 42);
        assert_eq!(o.trace.unwrap().cur, 0);
        // The last tick resets the current track's fade (curMusic is 0 there, so nothing); with a higher
        // threshold crossing the reset hits the track.
        let env = MusicEnv { moon_lord_countdown: 1, max_moon_lord_countdown: 3600, ..Default::default() };
        st.music_fade[0] = 0.0;
        tick(&env, &mut st, &mut a, 0);
    }

    #[test]
    fn rain_and_wind_ambient_loops() {
        let (f, mut a, mut st) = rig();
        st.music_fade[28] = 0.0;
        let env = MusicEnv { zone_rain: true, cloud_alpha: 0.9, ..Default::default() };
        tick(&env, &mut st, &mut a, 0);
        assert_eq!(f.lock().unwrap().state_of("Music_28"), Some(CueState::Playing));
        for _ in 0..10 {
            tick(&env, &mut st, &mut a, 0);
        }
        assert!((st.music_fade[28] - 0.05).abs() < 1e-5);
        let c = 0.9f32 / 9.0 * 10.0 * 0.5 + (1.0 - 0.5);
        let want = st.music_fade[28] * (1.0f32 * c.min(1.0));
        assert_eq!(f.lock().unwrap().volume_of("Music_28"), Some(want));
        // Snow cancels the rain loop: it fades toward stopping.
        let env2 = MusicEnv { zone_rain: true, zone_snow: true, cloud_alpha: 0.9, ..Default::default() };
        for _ in 0..11 {
            tick(&env2, &mut st, &mut a, 0);
        }
        assert_eq!(st.music_fade[28], 0.0);
        assert_eq!(f.lock().unwrap().state_of("Music_28"), Some(CueState::Stopped));
        // Wind: needs |wind| >= 0.4 and the surface flag.
        let env3 = MusicEnv { wind_speed_current: -0.5, surface_atmospherics: true, ..Default::default() };
        tick(&env3, &mut st, &mut a, 0);
        assert_eq!(f.lock().unwrap().state_of("Music_45"), Some(CueState::Playing));
        let env4 = MusicEnv { wind_speed_current: 0.39, surface_atmospherics: true, ..Default::default() };
        st.music_fade[45] = 0.01;
        tick(&env4, &mut st, &mut a, 0);
        tick(&env4, &mut st, &mut a, 0);
        assert_eq!(f.lock().unwrap().state_of("Music_45"), Some(CueState::Stopped));
        // Shimmer scales the loop down.
        let (f2, mut a2, mut st2) = rig();
        st2.music_fade[28] = 1.0;
        let env5 = MusicEnv { zone_rain: true, cloud_alpha: 0.0, shimmer_alpha: 0.5, ..Default::default() };
        tick(&env5, &mut st2, &mut a2, 0);
        tick(&env5, &mut st2, &mut a2, 0);
        assert_eq!(f2.lock().unwrap().volume_of("Music_28"), Some(1.0f32 * (0.5f32 * 0.5)));
    }

    #[test]
    fn rainbow_boulder_callback_through_the_tick() {
        let (_f, mut a, mut st) = rig();
        let env = MusicEnv::default();
        tick(&env, &mut st, &mut a, 102);
        assert_eq!(st.music_fade[102], 1.0, "callback set the fade right after the first play");
        assert!(!st.finished_rainbow_boulder_start);
    }

    #[test]
    fn fault_counter_reaches_100_and_turns_music_off() {
        let (f, mut a, mut st) = rig();
        let env = MusicEnv::default();
        let mut last = UpdateAudioOutput::default();
        for k in 1..=100 {
            f.lock().unwrap().fail_calls = 1;
            last = tick(&env, &mut st, &mut a, 42);
            assert!(last.fault.is_some());
            if k < 100 {
                assert!(last.chat.is_none());
                assert_eq!(st.music_error, k);
            }
        }
        assert_eq!(last.chat, Some(ChatLine { text: "Music Disabled", r: 255, g: 0, b: 0 }));
        assert!(last.music_volume_zeroed);
        assert_eq!(st.music_error, 0);
        // A clean tick decrements the counter.
        st.music_error = 3;
        f.lock().unwrap().fail_calls = 0;
        tick(&env, &mut st, &mut a, 42);
        assert_eq!(st.music_error, 2);
    }

    #[test]
    fn out_of_range_current_music_is_a_caught_fault() {
        let (_f, mut a, mut st) = rig();
        let o = tick(&MusicEnv::default(), &mut st, &mut a, 500);
        assert!(o.fault.is_some() && o.trace.is_none());
        assert_eq!(st.music_error, 1);
    }

    #[test]
    fn trace_line_format_and_r_floats() {
        let t = MusicTrace { tick: 3, cur: 42, new: 42, fade_cur: Some(0.015), fade_new: None, allow: true, ambient_on: 2, fades: vec![] };
        assert_eq!(
            t.json_line(7),
            "{\"seq\":7,\"tick\":3,\"ev\":\"music\",\"cur\":42,\"new\":42,\"fade_cur\":0.015,\"fade_new\":null,\"allow\":true,\"ambient_on\":2}"
        );
        assert_eq!(csharp_r_f32(1.0), "1");
        assert_eq!(csharp_r_f32(0.0), "0");
        assert_eq!(csharp_r_f32(0.005), "0.005");
        assert_eq!(csharp_r_f32(0.00001), "1E-05");
        assert_eq!(csharp_r_f32(0.0001), "0.0001");
        assert_eq!(csharp_r_f32(1.5e15), "1.5E+15");
        assert_eq!(csharp_r_f32(-0.25), "-0.25");
        assert_eq!(csharp_r_f32(1234567.0), "1234567");
    }
}
