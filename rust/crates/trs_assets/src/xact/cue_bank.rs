//! The game's music as cues (plan 70, 8h9): `Wave Bank.xwb` + `Sound Bank.xsb` + `TerrariaMusic.xgs` opened together,
//! the cue name looked up in the sound bank and that cue's wave index used to make the streaming source.
//!
//! **The name is not the wave.** The sound bank stores its cues in hash order, so `Music_N` is wave N-1 only for most
//! of them (`Music_1` plays wave 2, `Music_3` wave 0, `Music_4` wave 11, `Music_5` to `Music_12` wave N-2; plan 70,
//! "8h1b-g2 status", finding 1). [`MusicBank::source_for_cue`] therefore never parses the number: it asks the bank.

use std::path::Path;
use std::sync::Arc;

use trs_audio::music_cue::{AudioError, AudioResult};
use trs_audio::music_stream::{CueSourceFactory, TrackSource};
use trs_audio::xact_math::CueVolumeLaw;

use super::music_source::XwbAdpcmSource;
use super::xgs::AudioEngineSettings;
use super::xsb::SoundBank;
use super::xwb::WaveBank;
use super::{FileReadAt, ReadAt};
use crate::AssetError;

pub struct MusicBank {
    pub sound_bank: SoundBank,
    pub settings: AudioEngineSettings,
    waves: Arc<WaveBank>,
    src: Arc<dyn ReadAt>,
}

impl MusicBank {
    /// Opens the three files in `content` (the install's or the port's own `Content/` folder). The wave bank is only
    /// opened (three small reads), never read whole.
    pub fn open(content: &Path) -> Result<MusicBank, AssetError> {
        let read = |name: &str| std::fs::read(content.join(name)).map_err(|e| AssetError::Io(format!("{name}: {e}")));
        let sound_bank = SoundBank::parse(&read("Sound Bank.xsb")?)?;
        let settings = AudioEngineSettings::parse(&read("TerrariaMusic.xgs")?)?;
        let src: Arc<dyn ReadAt> = Arc::new(FileReadAt::open(&content.join("Wave Bank.xwb"))?);
        let waves = Arc::new(WaveBank::open(&*src)?);
        Ok(MusicBank { sound_bank, settings, waves, src })
    }

    /// Parts already in hand (tests).
    pub fn from_parts(sound_bank: SoundBank, settings: AudioEngineSettings, waves: Arc<WaveBank>, src: Arc<dyn ReadAt>) -> MusicBank {
        MusicBank { sound_bank, settings, waves, src }
    }

    /// The wave bank entry a cue plays (`FACTSoundBank_GetCueIndex`, then the cue's sound's wave).
    pub fn wave_index(&self, cue_name: &str) -> Option<usize> {
        let cue = self.sound_bank.cue_index(cue_name)?;
        let sound = self.sound_bank.cues[cue].sound;
        Some(self.sound_bank.sounds.get(sound)?.wave_index as usize)
    }

    /// The bank's sounds are simple ones, which have no loop count: a cue plays its wave once, whatever loop region the wave has, and the game
    /// starts it again (`UpdateCommonTrack`, which counts the times). The loading music (50) and the rainbow boulder's start (102) rely on it.
    /// `SoundBank.GetCue(name)`'s source: an unknown name is an error (XNA throws `InvalidOperationException`).
    pub fn source_for_cue(&self, cue_name: &str) -> AudioResult<Box<dyn TrackSource>> {
        let wave = self.wave_index(cue_name).ok_or_else(|| AudioError::new(&format!("System.InvalidOperationException: unknown cue {cue_name}")))?;
        let src = XwbAdpcmSource::new(self.src.clone(), self.waves.clone(), wave).map_err(|e| AudioError::new(&e.to_string()))?;
        Ok(Box::new(src.once()))
    }

    /// The volume law of the first cue. `StreamMusicBackend` holds one law for every cue, which is right for this game's
    /// bank (see [`laws_all_equal`](MusicBank::laws_all_equal)).
    pub fn volume_law(&self) -> Option<CueVolumeLaw> {
        self.sound_bank.cue_volume_law(&self.settings, 0)
    }

    /// True when every cue has the same volume law as the first (the game's 104 cues do).
    pub fn laws_all_equal(&self) -> bool {
        let Some(first) = self.volume_law() else { return false };
        (1..self.sound_bank.cues.len()).all(|i| self.sound_bank.cue_volume_law(&self.settings, i).as_ref() == Some(&first))
    }

    /// The factory `StreamMusicBackend::new` takes.
    pub fn into_factory(self: Arc<Self>) -> CueSourceFactory {
        Box::new(move |name: &str| self.source_for_cue(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> Option<MusicBank> {
        let root = crate::AssetRoot::find().ok()?;
        match MusicBank::open(root.content_dir()) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("skipped: {e}");
                None
            }
        }
    }

    /// The cue to wave map of the real bank: the first twelve are not N-1, all 104 are distinct, the law is shared.
    #[test]
    fn real_cue_names_map_through_the_bank() {
        let Some(b) = real() else { return };
        assert_eq!(b.sound_bank.cues.len(), 104);
        assert_eq!(b.wave_index("Music_1"), Some(2));
        assert_eq!(b.wave_index("Music_3"), Some(0));
        assert_eq!(b.wave_index("Music_4"), Some(11));
        assert_eq!(b.wave_index("Music_5"), Some(3));
        assert_eq!(b.wave_index("Music_12"), Some(10));
        assert_eq!(b.wave_index("Music_13"), Some(12));
        assert_eq!(b.wave_index("Music_104"), Some(103));
        assert_eq!(b.wave_index("Music_0"), None);
        let mut seen: Vec<usize> = (1..=104).map(|n| b.wave_index(&format!("Music_{n}")).unwrap()).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..104).collect::<Vec<_>>());
        assert!(b.laws_all_equal());
        assert_eq!(b.source_for_cue("Music_50").unwrap().info().loop_length, 0);
        assert!(b.source_for_cue("Music_0").is_err());
    }
}
