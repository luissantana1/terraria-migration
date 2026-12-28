//! The client-kept music state (plan 70, 8h5; decision g6 `MusicState`): the `Main` statics the music code reads and
//! writes, as one struct. Nothing here enters the snapshot.
//!
//! | field | C# | line |
//! |---|---|---|
//! | `cur_music`, `new_music` | `Main.curMusic`, `Main.newMusic` | 1204, 1210 |
//! | `music_fade` | `Main.musicFade` (`musicFade[50] = 1f` in `Initialize`, 6593) | 1430 |
//! | `music_no_cross_fade` | `Main.musicNoCrossFade` (set by the decide code, 12386) | 1428 |
//! | `music_error` | `Main.musicError` | 451 |
//! | `swap_music`, `tow_music_unlocked` | `swapMusic` (toggled by the menu button, 40920), `TOWMusicUnlocked` (saved as `UnlockMusicSwap`) | 1188, 1186 |
//! | `music_silencer_counter` | `_musicSilencerCounter` | 2261 |
//! | `finished_rainbow_boulder_start` | `_finishedRainbowBoulderStart` | 2603 |
//! | `title_music_style`, `title_music_style_random` | `titleMusicStyle`, `titleMusicStyleRandom` (config key `TitleMusic`) | 2273-2275, 4600-4608 |
//! | `trace_tick` | the 8a recorder's `_tick` | AudioRecorder.cs |
//!
//! Loop counts and the cue state live in `LegacyAudioSystem`; the wind and storm flags of decision g6 belong to the
//! decide parts (8h6) and are added there.

use crate::backend::AudioRandom;
use crate::music_cue::AudioTrackPlayCallback;

/// `Main.maxMusic` (`MusicID.Count`).
pub const VANILLA_MAX_MUSIC: usize = 105;

/// `Main.TitleMusicStyle` (a private enum in `Main.cs`, 153-159).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleMusicStyle {
    Current,
    Old,
    Console,
    Random,
    /// `Enum.TryParse` accepts any integer; a value outside 0-3 matches no style.
    Other(i32),
}

impl TitleMusicStyle {
    pub fn from_value(v: i32) -> TitleMusicStyle {
        match v {
            0 => TitleMusicStyle::Current,
            1 => TitleMusicStyle::Old,
            2 => TitleMusicStyle::Console,
            3 => TitleMusicStyle::Random,
            n => TitleMusicStyle::Other(n),
        }
    }

    pub fn value(self) -> i32 {
        match self {
            TitleMusicStyle::Current => 0,
            TitleMusicStyle::Old => 1,
            TitleMusicStyle::Console => 2,
            TitleMusicStyle::Random => 3,
            TitleMusicStyle::Other(n) => n,
        }
    }

    /// `Enum.TryParse<TitleMusicStyle>(text, out r)` for a plain name (case-sensitive) or a decimal integer, after
    /// trimming. Gap: the comma-separated form (`"Old, Console"` ORs the values in .NET) is not supported (`None`).
    pub fn try_parse(text: &str) -> Option<TitleMusicStyle> {
        let t = text.trim();
        match t {
            "Current" => return Some(TitleMusicStyle::Current),
            "Old" => return Some(TitleMusicStyle::Old),
            "Console" => return Some(TitleMusicStyle::Console),
            "Random" => return Some(TitleMusicStyle::Random),
            _ => {}
        }
        t.parse::<i32>().ok().map(TitleMusicStyle::from_value)
    }
}

/// The client-kept music state.
pub struct MusicState {
    pub cur_music: i32,
    pub new_music: i32,
    pub music_fade: Vec<f32>,
    pub music_no_cross_fade: Vec<bool>,
    pub music_error: i32,
    pub swap_music: bool,
    pub tow_music_unlocked: bool,
    pub music_silencer_counter: i32,
    pub finished_rainbow_boulder_start: bool,
    pub title_music_style: TitleMusicStyle,
    pub title_music_style_random: TitleMusicStyle,
    /// The 8a recorder's tick: counts the trace points reached (one per `UpdateAudio` that got to the engine update).
    pub trace_tick: u64,
}

impl MusicState {
    /// Sized by the music count (mod-ready: no compile-time count). `musicFade[50] = 1f` as `Main.Initialize` does
    /// (only if the registry has a track 50).
    pub fn new(max_music: usize) -> MusicState {
        let mut music_fade = vec![0.0f32; max_music];
        if max_music > 50 {
            music_fade[50] = 1.0;
        }
        MusicState {
            cur_music: 0,
            new_music: 0,
            music_fade,
            music_no_cross_fade: vec![false; max_music],
            music_error: 0,
            swap_music: false,
            tow_music_unlocked: false,
            music_silencer_counter: 0,
            finished_rainbow_boulder_start: false,
            title_music_style: TitleMusicStyle::Current,
            title_music_style_random: TitleMusicStyle::Current,
            trace_tick: 0,
        }
    }

    pub fn set_count(&mut self, n: usize) {
        self.music_fade.resize(n, 0.0);
        self.music_no_cross_fade.resize(n, false);
        if self.cur_music >= n as i32 || self.new_music >= n as i32 {
            (self.cur_music, self.new_music) = (0, 0);
        }
    }
    pub fn max_music(&self) -> usize {
        self.music_fade.len()
    }

    /// The menu button (`Main.cs` 40920): `swapMusic = !swapMusic`.
    pub fn toggle_swap_music(&mut self) {
        self.swap_music = !self.swap_music;
    }

    /// The config load (`Main.cs` 4600-4608): a parsed `TitleMusic` value sets `titleMusicStyle`; `Random` draws
    /// `titleMusicStyleRandom = (TitleMusicStyle)new UnifiedRandom(time).Next(3)`. Vanilla seeds that stream by time; the
    /// draw comes from the client's audio stream (decision f), one `Next(3)`. An unparsable value changes nothing.
    pub fn load_title_music_style(&mut self, config_text: &str, rng: &mut dyn AudioRandom) {
        if let Some(style) = TitleMusicStyle::try_parse(config_text) {
            self.title_music_style = style;
            if style == TitleMusicStyle::Random {
                self.title_music_style_random = TitleMusicStyle::from_value(rng.next_int(3));
            }
        }
    }

    /// `Main.RainbowBoulderMusicPlayCallback` (62976-62986).
    pub fn rainbow_boulder_music_play_callback(&mut self, track_index: usize, sequential_times_played: i32) {
        if let Some(f) = self.music_fade.get_mut(track_index) {
            *f = 1.0;
        }
        self.finished_rainbow_boulder_start = sequential_times_played >= 1;
        if self.finished_rainbow_boulder_start {
            if let Some(f) = self.music_fade.get_mut(track_index) {
                *f = 0.0;
            }
            self.cur_music = 103;
            if let Some(f) = self.music_fade.get_mut(103) {
                *f = 1.0;
            }
        }
    }
}

/// The callback to register for track 102 (`Main.cs` 10947: `SetPlayCallback(102, RainbowBoulderMusicPlayCallback)`).
pub const RAINBOW_BOULDER_TRACK: usize = 102;

/// `RainbowBoulderMusicPlayCallback` as a registrable callback.
pub fn rainbow_boulder_callback() -> AudioTrackPlayCallback {
    Box::new(|track, times, state: &mut MusicState| state.rainbow_boulder_music_play_callback(track, times))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::fake::SeededRandom;

    #[test]
    fn initial_fade_and_sizes() {
        let s = MusicState::new(VANILLA_MAX_MUSIC);
        assert_eq!(s.music_fade.len(), 105);
        assert_eq!(s.music_fade[50], 1.0);
        assert_eq!(s.music_fade.iter().filter(|f| **f != 0.0).count(), 1);
        assert_eq!(MusicState::new(10).music_fade.len(), 10);
    }

    #[test]
    fn rainbow_callback_first_and_second_play() {
        let mut s = MusicState::new(105);
        s.rainbow_boulder_music_play_callback(102, 0);
        assert_eq!(s.music_fade[102], 1.0);
        assert!(!s.finished_rainbow_boulder_start);
        assert_eq!(s.cur_music, 0);
        s.rainbow_boulder_music_play_callback(102, 1);
        assert!(s.finished_rainbow_boulder_start);
        assert_eq!(s.music_fade[102], 0.0);
        assert_eq!(s.cur_music, 103);
        assert_eq!(s.music_fade[103], 1.0);
    }

    #[test]
    fn title_style_parse_and_random() {
        assert_eq!(TitleMusicStyle::try_parse("Old"), Some(TitleMusicStyle::Old));
        assert_eq!(TitleMusicStyle::try_parse(" 2 "), Some(TitleMusicStyle::Console));
        assert_eq!(TitleMusicStyle::try_parse("9"), Some(TitleMusicStyle::Other(9)));
        assert_eq!(TitleMusicStyle::try_parse("old"), None);
        let mut s = MusicState::new(105);
        let mut r = SeededRandom(7);
        s.load_title_music_style("bogus", &mut r);
        assert_eq!(s.title_music_style, TitleMusicStyle::Current);
        s.load_title_music_style("Random", &mut r);
        assert_eq!(s.title_music_style, TitleMusicStyle::Random);
        assert!(s.title_music_style_random.value() < 3);
        // Spread over many draws covers all three styles.
        let mut seen = [false; 3];
        for _ in 0..200 {
            s.load_title_music_style("Random", &mut r);
            seen[s.title_music_style_random.value() as usize] = true;
        }
        assert!(seen.iter().all(|x| *x));
    }
}
