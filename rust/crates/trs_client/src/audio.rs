//! The client audio driver (plan 70, 8h9): the per-tick order of vanilla's audio, the queue of `SoundRequest`s, the
//! sound effect backend over the mixer (assets loaded on first use, decision g5), the music over the streaming engine
//! and the XACT bank, and the volume settings.
//!
//! **Tick order** ([`ClientAudio::tick`], from `Main.DoUpdate`): `FocusHelper` values, then `UpdateAudio` (the
//! `SoundEngine.Update` first, then the music: pause or resume, the decide step, the crossfade, the cue updates), then the
//! requests the rest of the tick queued, then `Main.Ambience` and its requests. The device is never touched here: the
//! sound backend and the music backend are the traits of `trs_audio`, and the live ones only change the mixer and the
//! music table that the audio thread renders from (see [`LiveAudio`]).
//!
//! **Off unless asked.** The stream is opened only by the binary, with the `audio` feature and `TRS_AUDIO=1`. Nothing
//! in this module opens a device, and no test does.
//!
//! **Client-kept structs** (decision g6): [`AudioRng`] (the one seeded stream, decision f), `SoundEngineState`,
//! `LegacySoundPlayer`, `MusicState`, `MusicDecideState`, `AmbienceState`, the music track manager, and the
//! [`ClientAudio`] that owns them. None of them enters the snapshot.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use trs_assets::xact::cue_bank::MusicBank;
use trs_assets::{AssetRoot, Sound};
use trs_audio::ambience::{ambience, AmbienceEnv, AmbienceState};
use trs_audio::backend::{AudioBackend, AudioRandom, InstanceId, InstanceState, SoundHandle};
use trs_audio::decide_music::{decide, MusicDecideState};
use trs_audio::engine::SoundEngineState;
use trs_audio::env::{AudioIo, FrameEnv, TrackerWorld, Volumes};
use trs_audio::focus::{self, FocusEnv};
use trs_audio::ids::SoundRegistry;
use trs_audio::legacy_player::{MOD_SOUND, LegacyEnv, LegacySoundPlayer, SoundRequest};
use trs_audio::mixer::{Mixer, Sample, StartOutcome, VoiceId, VoiceParams};
use trs_audio::music_cue::SharedMusicBackend;
use trs_audio::music_scene::MusicScene;
use trs_audio::music_state::MusicState;
use trs_audio::music_stream::{DecoderThread, MusicStreams, StreamConfig, StreamMusicBackend};
use trs_audio::music_system::{IAudioSystem, LegacyAudioSystem};
use trs_audio::update_audio::{update_audio, MusicEnv, UpdateAudioOutput};
use trs_audio::MusicRegistry;

use crate::sound_effects::FxSound;

// ---------------------------------------------------------------------------------------------------------------
// The random stream (decision f)
// ---------------------------------------------------------------------------------------------------------------

/// The client-owned seeded stream every audio draw uses (decision f: compared as distributions, not draw for draw with
/// vanilla's `Main.rand`). xorshift64*, same shape as the one in the crate's tests.
#[derive(Clone, Debug)]
pub struct AudioRng(u64);

impl AudioRng {
    pub fn new(seed: u64) -> AudioRng {
        AudioRng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    fn step(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

impl AudioRandom for AudioRng {
    fn next_int(&mut self, max: i32) -> i32 {
        if max <= 0 {
            0
        } else {
            ((self.step() >> 33) % max as u64) as i32
        }
    }
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            min
        } else {
            min + self.next_int(max - min)
        }
    }
    fn next_float(&mut self) -> f32 {
        ((self.step() >> 40) as f32) / (1u32 << 24) as f32
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Volume settings
// ---------------------------------------------------------------------------------------------------------------

/// Reads `VolumeSound`, `VolumeAmbient` and `VolumeMusic` from the text of `config.json` (the keys vanilla's
/// `Main.SaveSettings` writes, lines 4210-4212 and 4447-4449, and the settings page of the menu changes). A key that is
/// absent or not a number keeps vanilla's default, 1.0. No JSON crate: the three keys are flat numbers.
pub fn volumes_from_config(text: &str) -> Volumes {
    let get = |key: &str| -> f32 {
        let pat = format!("\"{key}\"");
        text.find(&pat)
            .and_then(|i| {
                let rest = text[i + pat.len()..].trim_start().strip_prefix(':')?.trim_start();
                let end = rest.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))).unwrap_or(rest.len());
                rest[..end].parse::<f32>().ok()
            })
            .unwrap_or(1.0)
    };
    Volumes { sound: get("VolumeSound"), ambient: get("VolumeAmbient"), music: get("VolumeMusic") }
}

/// The three setters of the menu's volume sliders (`MenuEvent::Set*Volume`) applied to the settings value.
pub fn apply_menu_volume(volumes: &mut Volumes, e: &trs_ui::menu::MenuEvent) -> bool {
    use trs_ui::menu::MenuEvent as E;
    match *e {
        E::SetMusicVolume(v) => volumes.music = v,
        E::SetSoundVolume(v) => volumes.sound = v,
        E::SetAmbientVolume(v) => volumes.ambient = v,
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------
// The sound backend
// ---------------------------------------------------------------------------------------------------------------

/// The sound-side backend of the driver: [`AudioBackend`] plus the per-tick hook.
pub trait SoundDevice: AudioBackend {
    /// Called once at the start of every client tick: the tick number, and the point to release finished voices.
    fn begin_tick(&mut self, _tick: u64) {}
    /// The asset names in handle order (`LegacySoundPlayer::asset_names`), given once at construction.
    fn set_asset_names(&mut self, _names: &[String]) {}
}

/// Reads a sound effect by content key (`Sounds/Dig_0`): the live one is XNB through the asset root.
pub type SampleLoader = Box<dyn FnMut(&str) -> Option<Sample> + Send>;

/// The loader over the user's content (decision g5: called on the first play of a sound, not at start).
pub fn xnb_loader(root: Arc<AssetRoot>) -> SampleLoader {
    Box::new(move |key: &str| {
        let bytes = match root.read(key) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("[audio] {key}: {e}");
                return None;
            }
        };
        // A mod's is a wave file.
        match if bytes.starts_with(b"RIFF") { Sound::from_wav(&bytes) } else { Sound::from_xnb(&bytes) } {
            Ok(s) => Some(sample_of(s)),
            Err(e) => {
                eprintln!("[audio] {key}: {e}");
                None
            }
        }
    })
}

fn sample_of(s: Sound) -> Sample {
    Sample {
        data: s.samples.into(),
        channels: s.channels.min(255) as u8,
        sample_rate: s.sample_rate,
        loop_start: s.loop_start.max(0) as u32,
        loop_length: s.loop_length.max(0) as u32,
    }
}

struct Inst {
    handle: SoundHandle,
    params: VoiceParams,
    voice: Option<VoiceId>,
}

/// `SoundEffectInstance` over the mixer. An instance is a record; a voice exists once it plays. The sample is loaded
/// on the first `play` of its sound and kept (an effect's PCM is small).
pub struct MixerBackend {
    mixer: Arc<Mutex<Mixer>>,
    names: Vec<String>,
    loader: SampleLoader,
    cache: HashMap<u32, Option<Sample>>,
    /// `mod_items::times` when these were read.
    read_at: u64,
    inst: HashMap<u32, Inst>,
    next: u32,
    starts: u32,
    /// How many different sounds were loaded (for the report).
    pub loaded: u32,
}

impl MixerBackend {
    pub fn new(mixer: Arc<Mutex<Mixer>>, loader: SampleLoader) -> MixerBackend {
        MixerBackend { mixer, names: Vec::new(), loader, cache: HashMap::new(), read_at: crate::mod_items::times(), inst: HashMap::new(), next: 0, starts: 0, loaded: 0 }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn sample(&mut self, h: SoundHandle) -> Option<Sample> {
        if !self.cache.contains_key(&h.0) {
            let name = if h.0 & MOD_SOUND != 0 { Some(crate::mod_items::sound_key(h.0 & !MOD_SOUND)) } else { self.names.get(h.0 as usize).cloned() };
            let s = name.and_then(|n| (self.loader)(&n));
            if s.is_some() {
                self.loaded += 1;
            }
            self.cache.insert(h.0, s);
        }
        self.cache.get(&h.0).cloned().flatten()
    }

    pub fn instance_count(&self) -> usize {
        self.inst.len()
    }
}

impl SoundDevice for MixerBackend {
    fn begin_tick(&mut self, _tick: u64) {
        // Finished voices release their sample here, outside the render path.
        self.lock().reap();
        let now = crate::mod_items::times();
        if now != self.read_at {
            self.read_at = now;
            self.cache.clear();
        }
    }

    fn set_asset_names(&mut self, names: &[String]) {
        self.names = names.to_vec();
    }
}

impl AudioBackend for MixerBackend {
    fn create(&mut self, sound: SoundHandle) -> Option<InstanceId> {
        let id = self.next;
        self.next = self.next.wrapping_add(1);
        self.inst.insert(id, Inst { handle: sound, params: VoiceParams::default(), voice: None });
        Some(InstanceId(id))
    }

    fn play(&mut self, id: InstanceId) {
        match self.state(id) {
            InstanceState::Playing => return,
            InstanceState::Paused => return self.resume(id),
            InstanceState::Stopped => {}
        }
        let Some(handle) = self.inst.get(&id.0).map(|i| i.handle) else { return };
        let Some(sample) = self.sample(handle) else { return };
        let params = self.inst[&id.0].params;
        // The mixer's `(sound, tick)` dedupe never fires: every start has its own key, because vanilla plays two starts
        // of one sound in a tick and `Play` on a stopped instance again.
        let key = self.starts;
        self.starts = self.starts.wrapping_add(1);
        let out = self.lock().start(key, 0, &sample, params);
        if let Some(i) = self.inst.get_mut(&id.0) {
            i.voice = match out {
                StartOutcome::Started(v) | StartOutcome::Stolen { id: v, .. } => Some(v),
                StartOutcome::Deduped | StartOutcome::Rejected => None,
            };
        }
    }

    fn stop(&mut self, id: InstanceId, immediate: bool) {
        let Some((voice, looped)) = self.inst.get(&id.0).map(|i| (i.voice, i.params.looped)) else { return };
        let Some(v) = voice else { return };
        let mut m = self.lock();
        if immediate {
            m.stop(v);
        } else if looped {
            // FNA: `Stop(false)` is `FAudioSourceVoice_ExitLoop`: the loop ends, the sound plays out.
            m.set_looped(v, false);
        }
    }

    fn pause(&mut self, id: InstanceId) {
        if let Some(v) = self.inst.get(&id.0).and_then(|i| i.voice) {
            self.lock().pause(v);
        }
    }

    fn resume(&mut self, id: InstanceId) {
        if let Some(v) = self.inst.get(&id.0).and_then(|i| i.voice) {
            self.lock().resume(v);
        }
    }

    fn set_volume(&mut self, id: InstanceId, volume: f32) {
        self.set(id, |p| p.volume = volume);
    }

    fn set_pan(&mut self, id: InstanceId, pan: f32) {
        self.set(id, |p| p.pan = pan);
    }

    fn set_pitch(&mut self, id: InstanceId, pitch: f32) {
        self.set(id, |p| p.pitch = pitch);
    }

    fn set_looped(&mut self, id: InstanceId, looped: bool) {
        let voice = self.inst.get_mut(&id.0).map(|i| {
            i.params.looped = looped;
            i.voice
        });
        if let Some(Some(v)) = voice {
            self.lock().set_looped(v, looped);
        }
    }

    fn pitch(&self, id: InstanceId) -> f32 {
        self.inst.get(&id.0).map_or(0.0, |i| i.params.pitch)
    }

    fn state(&self, id: InstanceId) -> InstanceState {
        let Some(v) = self.inst.get(&id.0).and_then(|i| i.voice) else { return InstanceState::Stopped };
        let m = self.lock();
        if m.is_playing(v) {
            InstanceState::Playing
        } else if m.is_paused(v) {
            InstanceState::Paused
        } else {
            InstanceState::Stopped
        }
    }

    fn dispose(&mut self, id: InstanceId) {
        if let Some(i) = self.inst.remove(&id.0) {
            if let Some(v) = i.voice {
                self.lock().stop(v);
            }
        }
    }
}

impl MixerBackend {
    fn set(&mut self, id: InstanceId, f: impl FnOnce(&mut VoiceParams)) {
        let Some(i) = self.inst.get_mut(&id.0) else { return };
        f(&mut i.params);
        let (p, voice) = (i.params, i.voice);
        if let Some(v) = voice {
            self.lock().set_params(v, p.volume, p.pan, p.pitch);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The driver
// ---------------------------------------------------------------------------------------------------------------

/// What a file of a mod is called among the cues.
const OF_MOD: &str = "File: ";

/// The cues of vanilla, and the files of mods, which play from their start again when they end.
fn with_mods(mut vanilla: trs_audio::music_stream::CueSourceFactory) -> trs_audio::music_stream::CueSourceFactory {
    Box::new(move |name| {
        let Some(file) = name.strip_prefix(OF_MOD) else { return vanilla(name) };
        let failed = |e: String| trs_audio::music_cue::AudioError::new(&format!("{file}: {e}"));
        let s = std::fs::read(file).map_err(|e| failed(e.to_string())).and_then(|b: Vec<u8>| trs_assets::sound::Sound::from_wav(&b).map_err(|e| failed(e.to_string())))?;
        let two = if s.channels == 1 { s.samples.iter().flat_map(|v| [*v, *v]).collect() } else { s.samples };
        let frames = (two.len() / 2) as u64;
        Ok(Box::new(trs_audio::music_stream::MemTrackSource::new(s.sample_rate, two, 0, frames)))
    })
}

/// What the caller supplies every tick. The values `ClientAudio` owns (the volume settings, the focus rules) are
/// overwritten from its own state, so a caller cannot disagree with them.
pub struct AudioInputs<'a> {
    /// `FocusHelper`'s inputs (the platform layer's focus events, `Main.gamePaused`, `netMode`, the unfocused setting).
    pub focus: FocusEnv,
    /// What `UpdateAudio` reads. The volumes, `allow_music`, `audio_supported` and `music_loaded` are set by the driver.
    pub music_env: MusicEnv,
    /// What the decide step reads. `zones` and `wall_at_center` come from `trs_world::scene_metrics_music`
    /// ([`apply_scene_metrics`]).
    pub scene: &'a MusicScene,
    /// The statics `Main.Ambience` reads (zeros without a scan: the waterfall and lava ambience is silent).
    pub ambience: AmbienceEnv,
    /// What the sound prologue reads. Volumes and the focus fields are set by the driver.
    pub legacy: LegacyEnv,
    /// The loop conditions' world reads.
    pub tracker: &'a dyn TrackerWorld,
}

/// The world reads of the loop conditions (`VampireSizzleTracker`, `ProjectileAudioTracker`) from plain lists the caller
/// fills from the snapshot each tick.
#[derive(Clone, Debug, Default)]
pub struct TrackerFacts {
    pub game_menu: bool,
    pub vampire_seed: bool,
    /// `Main.player[i].sunScorchCounter`.
    pub sun_scorch: Vec<i32>,
    /// `Main.projectile[i]`.
    pub projectiles: Vec<trs_audio::env::ProjectileView>,
}

impl TrackerWorld for TrackerFacts {
    fn game_menu(&self) -> bool {
        self.game_menu
    }
    fn vampire_seed(&self) -> bool {
        self.vampire_seed
    }
    fn sun_scorch_counter(&self, who: usize) -> i32 {
        self.sun_scorch.get(who).copied().unwrap_or(0)
    }
    fn projectile(&self, index: usize) -> Option<trs_audio::env::ProjectileView> {
        self.projectiles.get(index).copied()
    }
}

/// `SceneMetrics` into the music inputs (`Main.UpdateSceneMetrics`'s result): the zones and the wall at the centre into
/// the scene, the music box fields into the environment.
pub fn apply_scene_metrics(
    scene: &mut MusicScene,
    env: &mut MusicEnv,
    metrics: &trs_world::scene_metrics::SceneMetrics,
    tiles: &dyn trs_world::scene_metrics::TileView,
) {
    trs_world::scene_metrics_music::apply_to_music_scene(scene, metrics, tiles);
    trs_world::scene_metrics_music::apply_to_music_env(env, metrics);
}

/// What one tick did, for the caller's log and the tests.
#[derive(Debug, Default)]
pub struct TickReport {
    pub tick: u64,
    pub update: UpdateAudioOutput,
    /// Requests played from the queue (including the ambience ones), in order.
    pub requests: Vec<SoundRequest>,
    /// The ambience requests among them.
    pub ambience: Vec<SoundRequest>,
    /// How many of the requests produced an instance.
    pub started: usize,
    /// Tracked sounds (`PlayTrackedSound`) asked of the engine this tick.
    pub tracked: usize,
}

/// A tracked sound the game asked for. The game cannot know whether it still plays, so for one that goes on (a fuse, a motor) it asks at
/// every tick: that is one sound, which follows its place and ends when the game stops asking.
struct Kept {
    /// The sound's style, by its number.
    style: i32,
    slot: trs_audio::slots::SlotId,
    at: [f32; 2],
    asked: u32,
    last: u64,
}

impl Kept {
    /// As far as it can go in a tick, in pixels.
    const REACH: f32 = 64.0;
    /// Ticks without being asked for: those of the game come a little apart.
    const SILENCE: u64 = 10;
    /// Asked for this often, it is one that goes on.
    const GOES_ON: u32 = 4;
}

/// The driver. See the module documentation.
pub struct ClientAudio {
    sound: Box<dyn SoundDevice>,
    legacy: LegacySoundPlayer,
    engine: SoundEngineState,
    rng: AudioRng,
    music_system: LegacyAudioSystem,
    music_state: MusicState,
    decide_state: MusicDecideState,
    ambience_state: AmbienceState,
    pending: Vec<FxSound>,
    registry: SoundRegistry,
    styles: std::collections::HashMap<&'static str, Arc<trs_audio::styles::LegacySoundStyle>>,
    kept: Vec<Kept>,
    /// The windows' sounds that the client itself asked for: which, and when last.
    own: std::collections::HashMap<i32, u64>,
    world_styles: std::collections::HashMap<i32, Arc<trs_audio::styles::LegacySoundStyle>>,
    /// The tracks of mods, by file, after vanilla's.
    of_mods: Vec<String>,
    music: Option<SharedMusicBackend>,
    playing: Vec<bool>,
    tick_no: u64,
    music_loaded: bool,
    pub volumes: Volumes,
    /// Cue loads that failed at start (vanilla: an exception there zeroes the music and sound volumes).
    pub music_load_failures: usize,
}

impl ClientAudio {
    /// Ticks from a click to the game's answer.
    const ANSWER: u64 = 8;

    /// `SoundEngine.Initialize` and `LoadMusic_InSteps`: the legacy player's tables and instances, the music cues
    /// `Music_1` to `Music_{max-1}` from `music` (None: no music, `UpdateAudio` returns at its first line).
    pub fn new(mut sound: Box<dyn SoundDevice>, music: Option<SharedMusicBackend>, volumes: Volumes, seed: u64) -> ClientAudio {
        let reg = SoundRegistry::vanilla();
        let mut legacy = LegacySoundPlayer::new(&reg);
        sound.set_asset_names(legacy.asset_names());
        // `SoundEngine.Reload` (from `Initialize`): the instances the legacy player keeps.
        legacy.create_all_sound_instances(&mut *sound);
        let max_music = MusicRegistry::vanilla().count();
        let mut music_system = LegacyAudioSystem::new(music.clone().unwrap_or_else(null_music), max_music);
        let mut volumes = volumes;
        let mut failures = 0;
        let music_loaded = music.is_some();
        if music_loaded {
            for i in 1..max_music {
                if music_system.load_cue(i, &format!("Music_{i}")).is_err() {
                    failures += 1;
                }
            }
            if music_system.load_from_sources_none().is_err() {
                failures += 1;
            }
            if failures > 0 {
                // `catch { musicVolume = 0f; soundVolume = 0f; }` (Main.cs 11007-11011).
                volumes.music = 0.0;
                volumes.sound = 0.0;
            }
        }
        ClientAudio {
            sound,
            legacy,
            engine: SoundEngineState::new(true),
            rng: AudioRng::new(seed),
            music_system,
            music_state: MusicState::new(max_music),
            decide_state: MusicDecideState::default(),
            ambience_state: AmbienceState::default(),
            pending: Vec::new(),
            registry: SoundRegistry::vanilla(),
            styles: std::collections::HashMap::new(),
            kept: Vec::new(),
            own: Default::default(),
            world_styles: Default::default(),
            of_mods: Vec::new(),
            music,
            playing: vec![false; max_music],
            tick_no: 0,
            music_loaded,
            volumes,
            music_load_failures: failures,
        }
    }

    /// The music of the mods that are on now.
    fn mods_music(&mut self) {
        let all = terraria_rs::item::modded::all().1;
        let (Some(music), true) = (&self.music, all.music != self.of_mods) else { return };
        let first = terraria_rs::item::modded::FIRST_MUSIC as usize;
        self.music_system.set_count(first + all.music.len());
        self.music_state.set_count(first + all.music.len());
        self.playing.resize(first + all.music.len(), false);
        for (n, file) in all.music.iter().enumerate() {
            let name = format!("{OF_MOD}{file}");
            let made = trs_audio::music_cue::CueAudioTrack::new(music.clone(), &name).and_then(|t| self.music_system.set_default_track(first + n, &name, Box::new(t)));
            if let Err(e) = made {
                eprintln!("[audio] the music {file} of a mod: {e:?}");
            }
        }
        self.of_mods = all.music.clone();
    }

    /// Queues a sound for the next [`tick`](ClientAudio::tick) (`SoundEngine.PlaySound` from the rest of the tick).
    pub fn queue(&mut self, r: SoundRequest) {
        self.pending.push(FxSound::Legacy(r));
    }

    pub fn queue_all(&mut self, rs: impl IntoIterator<Item = SoundRequest>) {
        self.pending.extend(rs.into_iter().map(FxSound::Legacy));
    }

    /// Queues the sounds of drained effect rows (`sound_effects::effect_sounds`), in order, with the other requests.
    pub fn queue_fx(&mut self, sounds: impl IntoIterator<Item = FxSound>) {
        self.pending.extend(sounds);
    }

    /// The shared style object of a `SoundID` field (vanilla's static readonly: one object per name, so the tracked
    /// player's per-style instance counts see one style).
    fn style_of(&mut self, name: &'static str) -> Option<Arc<trs_audio::styles::LegacySoundStyle>> {
        if let Some(s) = self.styles.get(name) {
            return Some(s.clone());
        }
        let s = Arc::new(trs_audio::styles::LegacySoundStyle::from_entry(self.registry.style_by_name(name)?));
        self.styles.insert(name, s.clone());
        Some(s)
    }

    pub fn music_state(&self) -> &MusicState {
        &self.music_state
    }

    pub fn tick_number(&self) -> u64 {
        self.tick_no
    }

    /// One client tick of audio, in vanilla's order: focus, `UpdateAudio` (engine update, then music), the queued
    /// requests, `Ambience`.
    pub fn tick(&mut self, inp: &AudioInputs<'_>) -> TickReport {
        self.tick_no += 1;
        self.mods_music();
        self.sound.begin_tick(self.tick_no);
        let mut report = TickReport { tick: self.tick_no, ..TickReport::default() };

        // 1. FocusHelper.
        let focus = focus::compute(&inp.focus);
        let mut legacy_env = inp.legacy;
        legacy_env.volumes = self.volumes;
        focus.apply_legacy(&mut legacy_env);
        let mut music_env = inp.music_env;
        music_env.audio_supported = true;
        music_env.music_loaded = self.music_loaded;
        music_env.music_volume = self.volumes.music;
        music_env.ambient_volume = self.volumes.ambient;
        focus.apply_music(&mut music_env);
        let mut frame = FrameEnv {
            listener: legacy_env.listener,
            volumes: self.volumes,
            pause_sounds: false,
            ded_serv: legacy_env.ded_serv,
            world: inp.tracker,
        };
        focus.apply_frame(&mut frame);

        if !inp.scene.game_menu {
            let s = inp.scene;
            let windy = trs_audio::windy_day::WindyInputs { cloud_alpha: s.cloud_alpha, time: s.time, day_time: s.day_time, wind_speed_target: s.wind_speed_target, remix_world: s.remix_world };
            self.decide_state.windy.update(&windy);
        }

        // 2. UpdateAudio: `SoundEngine.Update()` first (11187), then the music.
        if music_env.music_loaded && !music_env.ded_serv && !music_env.show_splash {
            let mut io = AudioIo { backend: &mut *self.sound, rng: &mut self.rng, sounds: &self.legacy, env: &frame };
            self.engine.update(&mut io);
        }
        for (i, p) in self.playing.iter_mut().enumerate() {
            *p = self.music_system.is_track_playing(i);
        }
        let out = {
            let playing = &self.playing;
            let decide_state = &mut self.decide_state;
            let rng = &mut self.rng;
            let scene = inp.scene;
            let query = |i: usize| playing.get(i).copied().unwrap_or(false);
            let mut decider = |which, state: &mut MusicState| {
                let d = decide(which, scene, decide_state, state, &query, rng);
                // A mod's word counts in the world, and only for a track that is there.
                let wants = if scene.game_menu { 0 } else { terraria_rs::item::modded::show().music };
                if (1..state.max_music() as i32).contains(&wants) {
                    state.new_music = wants;
                }
                d
            };
            update_audio(&music_env, &mut self.music_state, &mut self.music_system, &mut decider)
        };
        if out.stop_ambient_sounds && !legacy_env.ded_serv {
            self.legacy.stop_ambient_sounds(&mut *self.sound);
        }
        if out.music_volume_zeroed {
            self.volumes.music = 0.0;
        }
        report.update = out;

        // 3. The requests the rest of the tick queued, then 4. Main.Ambience.
        let mut queued = std::mem::take(&mut self.pending);
        for q in queued.drain(..) {
            match q {
                FxSound::Legacy(r) => {
                    if r.x == -1 && r.y == -1 {
                        self.own.insert(r.style_id, self.tick_no);
                    }
                    self.play(&legacy_env, &r, &mut report);
                }
                // A click on a window is heard at once; the game, which then does what was clicked, asks for the same sound a little later.
                FxSound::World(s) if !s.tracked && s.at == [-1, -1] && self.own.get(&s.id).is_some_and(|t| self.tick_no - t <= Self::ANSWER) => {}
                // `PlaySound(LegacySoundStyle, x, y, pitchOffset, volumeScale)`: the style draws its variation and pitch here.
                FxSound::Style { name, x, y, pitch_offset, volume_scale } => {
                    if let Some(style) = self.style_of(name) {
                        let call = trs_audio::styles::resolve_legacy_call(&style, x, y, pitch_offset, volume_scale, &mut self.rng);
                        self.play(&legacy_env, &SoundRequest::from(&call), &mut report);
                    }
                }
                FxSound::World(s) if s.tracked => {
                    if !legacy_env.ded_serv {
                        self.keep(&s, &frame);
                        report.tracked += 1;
                    }
                }
                FxSound::World(s) => {
                    let mut r = SoundRequest { style_id: s.id, x: s.at[0], y: s.at[1], style: s.style, volume_scale: s.volume, pitch_offset: s.pitch };
                    if s.variations > 1 {
                        r.style = self.rng.next_range(s.style, s.style + s.variations);
                    }
                    if s.pitch_variance != 0.0 {
                        r.pitch_offset += self.rng.next_float() * s.pitch_variance - s.pitch_variance * 0.5;
                    }
                    self.play(&legacy_env, &r, &mut report);
                }
                // `PlayTrackedSound(style, position)` through the sound engine's tracked player.
                FxSound::Tracked { name, pos } => {
                    if let (Some(style), false) = (self.style_of(name), legacy_env.ded_serv) {
                        let style: trs_audio::styles::StyleRef = style;
                        let mut io = AudioIo { backend: &mut *self.sound, rng: &mut self.rng, sounds: &self.legacy, env: &frame };
                        let id = match pos {
                            Some((x, y)) => self.engine.play_tracked_sound(&style, trs_audio::env::Vec2::new(x, y), Default::default(), &mut io),
                            None => self.engine.play_tracked_global(&style, &mut io),
                        };
                        report.tracked += 1;
                        let _ = id;
                    }
                }
            }
        }
        self.pending = queued;
        let (now, engine, device) = (self.tick_no, &mut self.engine, &mut self.sound);
        self.kept.retain(|k| {
            let over = now - k.last > Kept::SILENCE;
            if over && k.asked >= Kept::GOES_ON {
                if let Some(a) = engine.sound_player.get_active_sound_mut(k.slot) {
                    a.stop(&mut **device);
                }
            }
            !over
        });
        let amb = ambience(&mut self.ambience_state, &inp.ambience);
        for r in amb {
            report.ambience.push(r);
            self.play(&legacy_env, &r, &mut report);
        }
        report
    }

    /// `PlayTrackedSound`, or the same sound as at the last tick ([`Kept`]).
    fn keep(&mut self, s: &crate::heard::WorldSound, frame: &FrameEnv<'_>) {
        use trs_audio::env::Vec2;
        let at = s.at.map(|v| v as f32);
        let (now, everywhere) = (self.tick_no, s.at == [-1, -1]);
        let near = |k: &Kept| k.style == s.style && (k.at[0] - at[0]).hypot(k.at[1] - at[1]) <= Kept::REACH;
        // Two of the same tick are two sounds.
        let known = self.kept.iter().position(|k| near(k) && k.last != now);
        if let Some(k) = known {
            let k = &mut self.kept[k];
            (k.at, k.last, k.asked) = (at, now, k.asked + 1);
            if let Some(a) = self.engine.sound_player.get_active_sound_mut(k.slot).filter(|a| a.is_playing(&*self.sound)) {
                a.position = Vec2::new(at[0], at[1]);
                return;
            }
        }
        let registry = &self.registry;
        let style = self.world_styles.entry(s.style).or_insert_with(|| {
            let named = registry.styles().iter().find(|e| (e.sound_id, e.style) == (s.id, s.style));
            Arc::new(named.map_or_else(|| trs_audio::styles::LegacySoundStyle::with_variations(s.id, s.style, s.variations.max(1), trs_audio::ids::SoundType::Sound, 0), trs_audio::styles::LegacySoundStyle::from_entry))
        });
        let style: trs_audio::styles::StyleRef = style.clone();
        let mut io = AudioIo { backend: &mut *self.sound, rng: &mut self.rng, sounds: &self.legacy, env: frame };
        let slot = if everywhere { self.engine.play_tracked_global(&style, &mut io) } else { self.engine.play_tracked_sound(&style, Vec2::new(at[0], at[1]), Default::default(), &mut io) };
        match known {
            Some(k) => self.kept[k].slot = slot,
            None => self.kept.push(Kept { style: s.style, slot, at, asked: 1, last: now }),
        }
    }

    /// `SoundEngine.PlaySound(type, x, y, style, volumeScale, pitchOffset)`: off on a dedicated server, else the legacy
    /// player, and the garbage collector tracks the instance it started.
    fn play(&mut self, env: &LegacyEnv, r: &SoundRequest, report: &mut TickReport) {
        report.requests.push(*r);
        if env.ded_serv {
            return;
        }
        if self.legacy.play_sound_tracked(&mut *self.sound, &mut self.rng, env, &mut self.engine.gc, r).is_some() {
            report.started += 1;
        }
    }
}

/// A music backend that has nothing (used only as the placeholder of a system with no music).
fn null_music() -> SharedMusicBackend {
    struct Null;
    impl trs_audio::music_cue::MusicBackend for Null {
        fn is_prepared(&self) -> bool {
            false
        }
        fn get_cue(&mut self, _: &str) -> trs_audio::music_cue::AudioResult<trs_audio::music_cue::CueHandle> {
            Err(trs_audio::music_cue::AudioError::new("no music"))
        }
        fn release_cue(&mut self, _: trs_audio::music_cue::CueHandle) {}
        fn cue_is_prepared(&self, _: trs_audio::music_cue::CueHandle) -> bool {
            false
        }
        fn is_playing(&self, _: trs_audio::music_cue::CueHandle) -> bool {
            false
        }
        fn is_stopped(&self, _: trs_audio::music_cue::CueHandle) -> bool {
            false
        }
        fn is_paused(&self, _: trs_audio::music_cue::CueHandle) -> bool {
            false
        }
        fn play(&mut self, _: trs_audio::music_cue::CueHandle) -> trs_audio::music_cue::AudioResult {
            Ok(())
        }
        fn stop(&mut self, _: trs_audio::music_cue::CueHandle, _: trs_audio::music_cue::AudioStopOptions) -> trs_audio::music_cue::AudioResult {
            Ok(())
        }
        fn pause(&mut self, _: trs_audio::music_cue::CueHandle) -> trs_audio::music_cue::AudioResult {
            Ok(())
        }
        fn resume(&mut self, _: trs_audio::music_cue::CueHandle) -> trs_audio::music_cue::AudioResult {
            Ok(())
        }
        fn set_variable(&mut self, _: trs_audio::music_cue::CueHandle, _: &str, _: f32) -> trs_audio::music_cue::AudioResult {
            Ok(())
        }
        fn update_engine(&mut self) -> trs_audio::music_cue::AudioResult {
            Ok(())
        }
    }
    Arc::new(Mutex::new(Null))
}

// ---------------------------------------------------------------------------------------------------------------
// The live wiring
// ---------------------------------------------------------------------------------------------------------------

/// The real thing: the mixer and the music table the audio thread renders from, the driver over them, and the
/// decoder thread when asked. No device: the platform's stream (feature `audio`) calls [`LiveAudio::render_source`].
pub struct LiveAudio {
    pub audio: ClientAudio,
    mixer: Arc<Mutex<Mixer>>,
    streams: MusicStreams,
    /// Blocks the audio thread rendered as silence because the control thread held the mixer (see [`render_try`]).
    contended: Arc<std::sync::atomic::AtomicU64>,
    decoder: Option<DecoderThread>,
    /// Why the music is off, when it is (missing files).
    pub music_error: Option<String>,
}

impl LiveAudio {
    /// Builds the driver over `root`'s content. `threaded` starts the decoder thread (only the binary with
    /// `TRS_AUDIO=1` does; without it `update_engine` pumps on the calling thread, which is what the tests use).
    pub fn start(root: Arc<AssetRoot>, volumes: Volumes, seed: u64, threaded: bool) -> LiveAudio {
        let mixer = Arc::new(Mutex::new(Mixer::new()));
        let streams = MusicStreams::new(StreamConfig::default());
        let sound = MixerBackend::new(mixer.clone(), xnb_loader(root.clone()));
        let mut music_error = None;
        let mut decoder = None;
        let music: Option<SharedMusicBackend> = match MusicBank::open(root.content_dir()) {
            Ok(bank) => {
                let bank = Arc::new(bank);
                if !bank.laws_all_equal() {
                    eprintln!("[audio] the cues do not share one volume law; the first cue's law is used");
                }
                let mut be = StreamMusicBackend::new(streams.clone(), with_mods(bank.clone().into_factory()));
                be.set_volume_law(bank.volume_law());
                be.set_prepared(true);
                if threaded {
                    be.set_threaded(true);
                    match DecoderThread::spawn(streams.clone(), std::time::Duration::from_millis(4)) {
                        Ok(t) => decoder = Some(t),
                        Err(e) => {
                            music_error = Some(format!("decoder thread: {e}"));
                            be.set_threaded(false);
                        }
                    }
                }
                let shared: SharedMusicBackend = Arc::new(Mutex::new(be));
                Some(shared)
            }
            Err(e) => {
                music_error = Some(e.to_string());
                None
            }
        };
        let audio = ClientAudio::new(Box::new(sound), music, volumes, seed);
        LiveAudio { audio, mixer, streams, contended: Arc::new(std::sync::atomic::AtomicU64::new(0)), decoder, music_error }
    }

    /// The block source for the platform's stream: the mixer's voices plus the streamed music, then the master volume
    /// and the soft clip. Moves into the audio thread.
    pub fn render_source(&self) -> impl FnMut(&mut [f32; trs_audio::mixer::BLOCK_SAMPLES]) + Send + 'static {
        let mixer = self.mixer.clone();
        let streams = self.streams.clone();
        let contended = self.contended.clone();
        move |out| render_try(&mixer, &streams, &contended, out)
    }

    /// Blocks the audio thread skipped (silence) because the mixer was locked by a control call.
    pub fn contended_blocks(&self) -> u64 {
        self.contended.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn decoder_running(&self) -> bool {
        self.decoder.is_some()
    }
}

/// One audio-thread block. Real-time rule (plan 70, 8h): the callback never blocks. The mixer is taken with `try_lock`;
/// when the control thread holds it (a start, stop or parameter call, a few microseconds) the block is silence and
/// `contended` counts it, as [`MusicStreams::mix_into`] does for its rings. No command is lost: the control thread's
/// calls wait for the lock (they are not on the real-time path) and apply to the next block. A poisoned lock is taken over.
fn render_try(mixer: &Mutex<Mixer>, streams: &MusicStreams, contended: &std::sync::atomic::AtomicU64, out: &mut [f32; trs_audio::mixer::BLOCK_SAMPLES]) {
    use std::sync::TryLockError;
    let mut m = match mixer.try_lock() {
        Ok(g) => g,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => {
            out.fill(0.0);
            contended.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return;
        }
    };
    m.render_block_with(out, |b| streams.mix_into(b));
}

// ---------------------------------------------------------------------------------------------------------------
// The binary's harness (TRS_AUDIO=1)
// ---------------------------------------------------------------------------------------------------------------

/// What `main.rs` runs while the client has no game loop yet: the title screen's audio at 60 ticks a second, over the
/// real content and (with the `audio` feature) a real stream. Created only when `TRS_AUDIO=1`; `None` otherwise, and
/// nothing is opened. Environment: `TRS_AUDIO=1`, `TRS_CONFIG=path` (a `config.json` to read the three volumes from; the
/// real save folder is never read by default), `TRS_AUDIO_SEED=n`.
pub struct AudioHarness {
    live: LiveAudio,
    scene: MusicScene,
    tracker: TrackerFacts,
    /// The in-game inputs of the current frame (plan 72, 10a.10; `set_frame`); `None` on the title screen.
    frame: Option<crate::audio_scene::SceneOut>,
    focused: bool,
    /// `Main.SettingPlayWhenUnfocused` and `Main.gamePaused`.
    pub play_unfocused: bool,
    pub paused: bool,
    acc: f64,
    /// The music written to the log last.
    logged: i32,
    heard: i32,
    stays: u32,
    #[cfg(feature = "audio")]
    _out: Option<trs_platform::audio::AudioOutput>,
}

impl AudioHarness {
    pub fn from_env() -> Option<AudioHarness> {
        if std::env::var("TRS_AUDIO").ok().as_deref() != Some("1") {
            return None;
        }
        #[cfg(not(feature = "audio"))]
        {
            eprintln!("[audio] TRS_AUDIO=1 needs a build with `--features audio`; audio stays off");
            return None;
        }
        #[cfg(feature = "audio")]
        {
            let root = match AssetRoot::find() {
                Ok(r) => Arc::new(r),
                Err(e) => {
                    eprintln!("[audio] {e}; audio stays off");
                    return None;
                }
            };
            let volumes = crate::config_file::config_path()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|t| volumes_from_config(&t))
                .unwrap_or_default();
            let seed = std::env::var("TRS_AUDIO_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x5EED);
            let live = LiveAudio::start(root, volumes, seed, true);
            if let Some(e) = &live.music_error {
                eprintln!("[audio] music is off: {e}");
            }
            let out = match trs_platform::audio::AudioOutput::open(live.render_source()) {
                Ok(o) => {
                    if let Err(e) = o.resume() {
                        eprintln!("[audio] resume: {e}");
                    }
                    eprintln!("[audio] stream open (driver {}), decoder thread {}", o.driver(), live.decoder_running());
                    Some(o)
                }
                Err(e) => {
                    eprintln!("[audio] cannot open the stream: {e}");
                    None
                }
            };
            let scene = MusicScene {
                game_menu: true,
                music_volume: volumes.music,
                is_async_load_complete: false,
                show_splash: true,
                screen_width: 1920,
                screen_height: 1080,
                ..MusicScene::default()
            };
            Some(AudioHarness { live, scene, tracker: TrackerFacts { game_menu: true, ..TrackerFacts::default() }, frame: None, focused: true, play_unfocused: false, paused: false, acc: 0.0, logged: -1, heard: -1, stays: 0, _out: out })
        }
    }

    /// The window's focus events (`FocusHelper.IsSelectedApplication`).
    /// Queues effect sounds for the next audio tick (plan 72, 10a.7 follow-up item 1: the achievement complete sound is
    /// `FxSound::Tracked` of `achievement_complete`, vanilla's `PlayTrackedSound(SoundID.AchievementComplete)`).
    pub fn queue_fx(&mut self, sounds: impl IntoIterator<Item = crate::sound_effects::FxSound>) {
        self.live.audio.queue_fx(sounds);
    }

    pub fn set_focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// The in-game inputs of this frame (the scene metrics and the waterfall ambience, `audio_scene`): the music plays from them
    /// and the game-menu flag is off until `clear_frame`.
    pub fn set_frame(&mut self, out: crate::audio_scene::SceneOut) {
        self.frame = Some(out);
    }

    /// Back to the title screen's inputs (no world loaded).
    pub fn clear_frame(&mut self) {
        self.frame = None;
    }

    /// The title screen's inputs: whether everything is loaded (until then the loading music plays, `_isAsyncLoadComplete`), whether the
    /// splash is still there, the menu's page (3000: the credits), and `alreadyGrabbingSunOrMoon`, after which the old title music plays.
    pub fn set_title(&mut self, loaded: bool, splash: bool, menu_mode: i32, grabbing: bool) {
        let s = &mut self.scene;
        (s.is_async_load_complete, s.show_splash, s.menu_mode) = (loaded, splash, menu_mode);
        s.play_old_tile |= grabbing;
    }

    /// The volume settings the driver uses now (`Main.soundVolume`, `ambientVolume`, `musicVolume`).
    pub fn volumes(&self) -> Volumes {
        self.live.audio.volumes
    }

    /// Copies the menu's settings to the driver (memory only; the config writer is 10a.12).
    pub fn set_volumes(&mut self, v: Volumes) {
        crate::debug_eprintln!("[audio] volumes: music {:.2} sound {:.2} ambient {:.2}", v.music, v.sound, v.ambient);
        self.live.audio.volumes = v;
    }

    /// Runs the ticks that `dt` covers at 60 a second (at most 5 per call, as vanilla's `FrameSkip` catch-up).
    pub fn advance(&mut self, dt: std::time::Duration) {
        self.acc = (self.acc + dt.as_secs_f64()).min(5.0 / 60.0);
        while self.acc >= 1.0 / 60.0 {
            self.acc -= 1.0 / 60.0;
            let volumes = self.live.audio.volumes;
            // In the world the frame's inputs play; on the title screen the game-menu defaults do (as before).
            let (mut scene, music_env, ambience, game_menu) = match &self.frame {
                Some(f) => (f.scene.clone(), f.env, f.ambience, false),
                None => {
                    let mut m = MusicEnv { game_menu: true, ..MusicEnv::default() };
                    m.surface_atmospherics = false;
                    m.show_splash = self.scene.show_splash;
                    (self.scene.clone(), m, AmbienceEnv::default(), true)
                }
            };
            scene.music_volume = volumes.music;
            let tracker = TrackerFacts { game_menu, ..self.tracker.clone() };
            let inp = AudioInputs {
                focus: FocusEnv { is_selected_application: self.focused, setting_play_when_unfocused: self.play_unfocused, game_paused: self.paused, ..FocusEnv::default() },
                music_env,
                scene: &scene,
                ambience,
                legacy: self.frame.as_ref().map_or(LegacyEnv { game_menu, ..LegacyEnv::default() }, |f| f.legacy),
                tracker: &tracker,
            };
            let played = self.live.audio.tick(&inp);
            for r in &played.requests {
                crate::debug_eprintln!("[audio] sound {} {} at {} {} volume {}", r.style_id, r.style, r.x, r.y, r.volume_scale);
            }
            if played.tracked > 0 {
                crate::debug_eprintln!("[audio] {} tracked sounds", played.tracked);
            }
            // In `last-run.log`: which music is on. Vanilla draws the day's track anew each frame until it plays: only one that stays is told.
            let now = self.live.audio.music_state().cur_music;
            self.stays = if now == self.heard { self.stays + 1 } else { 0 };
            self.heard = now;
            if now != self.logged && self.stays == 30 {
                self.logged = now;
                eprintln!("[audio] music {now} ({})", if game_menu { "menu" } else { "world" });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_audio::music_cue::{AudioError, AudioResult, AudioStopOptions, CueHandle, MusicBackend};

    type Log = Arc<Mutex<Vec<String>>>;

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Cs {
        New,
        Playing,
        Paused,
        Stopped,
    }

    /// A recording music backend: cues by name, states as XACT's, every call a line of the shared log.
    struct FakeMusic {
        log: Log,
        cues: Vec<(String, Cs, f32)>,
    }

    impl MusicBackend for FakeMusic {
        fn is_prepared(&self) -> bool {
            true
        }
        fn get_cue(&mut self, name: &str) -> AudioResult<CueHandle> {
            self.cues.push((name.to_string(), Cs::New, 0.0));
            Ok(CueHandle(self.cues.len() as u32 - 1))
        }
        fn release_cue(&mut self, _: CueHandle) {}
        fn cue_is_prepared(&self, _: CueHandle) -> bool {
            true
        }
        fn is_playing(&self, c: CueHandle) -> bool {
            matches!(self.cues[c.0 as usize].1, Cs::Playing | Cs::Paused)
        }
        fn is_stopped(&self, c: CueHandle) -> bool {
            self.cues[c.0 as usize].1 == Cs::Stopped
        }
        fn is_paused(&self, c: CueHandle) -> bool {
            self.cues[c.0 as usize].1 == Cs::Paused
        }
        fn play(&mut self, c: CueHandle) -> AudioResult {
            let cue = &mut self.cues[c.0 as usize];
            if cue.1 == Cs::New {
                cue.1 = Cs::Playing;
                self.log.lock().unwrap().push(format!("music play {}", cue.0));
            }
            Ok(())
        }
        fn stop(&mut self, c: CueHandle, _: AudioStopOptions) -> AudioResult {
            let cue = &mut self.cues[c.0 as usize];
            cue.1 = Cs::Stopped;
            self.log.lock().unwrap().push(format!("music stop {}", cue.0));
            Ok(())
        }
        fn pause(&mut self, c: CueHandle) -> AudioResult {
            self.cues[c.0 as usize].1 = Cs::Paused;
            Ok(())
        }
        fn resume(&mut self, c: CueHandle) -> AudioResult {
            self.cues[c.0 as usize].1 = Cs::Playing;
            Ok(())
        }
        fn set_variable(&mut self, c: CueHandle, name: &str, v: f32) -> AudioResult {
            if name != "Volume" {
                return Err(AudioError::new("unknown variable"));
            }
            self.cues[c.0 as usize].2 = v;
            Ok(())
        }
        fn update_engine(&mut self) -> AudioResult {
            self.log.lock().unwrap().push("music update_engine".into());
            Ok(())
        }
    }

    /// A recording sound backend (no mixer): instances, and the order of calls in the shared log.
    struct FakeSound {
        log: Log,
        names: Vec<String>,
        inst: Vec<(SoundHandle, InstanceState, f32, f32, f32)>,
        tick: u64,
    }

    impl AudioBackend for FakeSound {
        fn create(&mut self, h: SoundHandle) -> Option<InstanceId> {
            self.inst.push((h, InstanceState::Stopped, 1.0, 0.0, 0.0));
            Some(InstanceId(self.inst.len() as u32 - 1))
        }
        fn play(&mut self, id: InstanceId) {
            let i = &mut self.inst[id.0 as usize];
            i.1 = InstanceState::Playing;
            let name = self.names.get(i.0 .0 as usize).cloned().unwrap_or_default();
            self.log.lock().unwrap().push(format!("sound play {name} tick {}", self.tick));
        }
        fn stop(&mut self, id: InstanceId, _: bool) {
            self.inst[id.0 as usize].1 = InstanceState::Stopped;
        }
        fn pause(&mut self, id: InstanceId) {
            self.inst[id.0 as usize].1 = InstanceState::Paused;
        }
        fn resume(&mut self, id: InstanceId) {
            self.inst[id.0 as usize].1 = InstanceState::Playing;
        }
        fn set_volume(&mut self, id: InstanceId, v: f32) {
            self.inst[id.0 as usize].2 = v;
        }
        fn set_pan(&mut self, id: InstanceId, v: f32) {
            self.inst[id.0 as usize].3 = v;
        }
        fn set_pitch(&mut self, id: InstanceId, v: f32) {
            self.inst[id.0 as usize].4 = v;
        }
        fn set_looped(&mut self, _: InstanceId, _: bool) {}
        fn pitch(&self, id: InstanceId) -> f32 {
            self.inst[id.0 as usize].4
        }
        fn state(&self, id: InstanceId) -> InstanceState {
            self.inst[id.0 as usize].1
        }
        fn dispose(&mut self, id: InstanceId) {
            self.inst[id.0 as usize].1 = InstanceState::Stopped;
        }
    }

    impl SoundDevice for FakeSound {
        fn begin_tick(&mut self, tick: u64) {
            self.tick = tick;
            self.log.lock().unwrap().push(format!("tick {tick}"));
        }
        fn set_asset_names(&mut self, names: &[String]) {
            self.names = names.to_vec();
        }
    }

    fn rig() -> (ClientAudio, Log) {
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let sound = FakeSound { log: log.clone(), names: Vec::new(), inst: Vec::new(), tick: 0 };
        let music: SharedMusicBackend = Arc::new(Mutex::new(FakeMusic { log: log.clone(), cues: Vec::new() }));
        (ClientAudio::new(Box::new(sound), Some(music), Volumes::default(), 7), log)
    }

    fn title_scene() -> MusicScene {
        MusicScene {
            game_menu: true,
            music_volume: 1.0,
            is_async_load_complete: true,
            screen_width: 1920,
            screen_height: 1080,
            ..MusicScene::default()
        }
    }

    fn game_scene() -> MusicScene {
        MusicScene {
            game_menu: false,
            music_volume: 1.0,
            screen_width: 1920,
            screen_height: 1080,
            max_tiles_x: 4200,
            max_tiles_y: 1200,
            world_surface: 350.0,
            rock_layer: 480.0,
            day_time: true,
            time: 10_000.0,
            // On the surface, mid-world (not in space, not underground).
            screen_position: trs_audio::env::Vec2::new(33_000.0, 4_900.0),
            zones: trs_audio::music_scene::SceneZones { center: trs_audio::env::Vec2::new(33_960.0, 5_440.0), ..Default::default() },
            ..MusicScene::default()
        }
    }

    fn inputs<'a>(scene: &'a MusicScene, tracker: &'a TrackerFacts, menu: bool) -> AudioInputs<'a> {
        let mut music_env = MusicEnv { game_menu: menu, ..MusicEnv::default() };
        music_env.surface_atmospherics = false;
        let legacy = LegacyEnv { game_menu: menu, ..LegacyEnv::default() };
        AudioInputs { focus: FocusEnv::default(), music_env, scene, ambience: AmbienceEnv::default(), legacy, tracker }
    }

    fn lines(log: &Log) -> Vec<String> {
        log.lock().unwrap().clone()
    }

    fn pos(v: &[String], pat: &str) -> Option<usize> {
        v.iter().position(|l| l.contains(pat))
    }

    #[test]
    fn construction_loads_every_cue_and_the_legacy_instances() {
        let (a, _log) = rig();
        assert_eq!(a.music_load_failures, 0);
        assert_eq!(a.music_system.track_count(), 105);
        assert_eq!(a.music_system.track_name(1), Some("Music_1"));
        assert_eq!(a.music_system.track_name(104), Some("Music_104"));
        assert_eq!(a.music_system.track_name(0), None);
        assert!(a.music_loaded);
    }

    #[test]
    fn the_song_of_the_credits_ends_with_their_page() {
        let (mut a, log) = rig();
        let tracker = TrackerFacts { game_menu: true, ..TrackerFacts::default() };
        let mut scene = title_scene();
        for (mode, song) in [(0, 51), (3000, 89), (0, 51)] {
            scene.menu_mode = mode;
            log.lock().unwrap().clear();
            for _ in 0..400 {
                a.tick(&inputs(&scene, &tracker, true));
            }
            assert_eq!(a.music_state().cur_music, song);
        }
        assert!(pos(&lines(&log), "music stop Music_89").is_some(), "the credits' song is stopped");
    }

    /// The scripted client run: title screen, a sound request, game start, a biome change; per tick the order is
    /// begin tick, engine update, music, then the queued sounds, then the ambience.
    #[test]
    fn scripted_run_title_request_game_start_biome_change() {
        let (mut a, log) = rig();
        let tracker = TrackerFacts { game_menu: true, ..TrackerFacts::default() };
        let title = title_scene();

        // Title screen: a music cue starts, once the music tick has run its fades.
        let mut started: Option<String> = None;
        for _ in 0..30 {
            a.tick(&inputs(&title, &tracker, true));
            if started.is_none() {
                started = lines(&log).iter().find_map(|l| l.strip_prefix("music play ").map(str::to_string));
            }
        }
        let title_cue = started.expect("title music starts");
        assert_eq!(a.music_state().cur_music, 51, "the title track (Current style)");
        assert_eq!(title_cue, "Music_51");
        log.lock().unwrap().clear();

        // A UI sound queued between ticks plays in the next tick, after that tick's music update.
        a.queue(crate::audio_adapt::ui_sound(12));
        let r = a.tick(&inputs(&title, &tracker, true));
        assert_eq!(r.requests.len(), 1);
        assert_eq!(r.started, 1);
        let l = lines(&log);
        let t = pos(&l, "tick ").unwrap();
        let m = pos(&l, "music update_engine").unwrap();
        let s = pos(&l, "sound play Sounds/Menu_Tick").unwrap();
        assert!(t < m && m < s, "{l:?}");
        log.lock().unwrap().clear();

        // Game start: forest by day; the title cue fades out and a new one starts.
        let tracker = TrackerFacts::default();
        let forest = game_scene();
        for _ in 0..300 {
            a.tick(&inputs(&forest, &tracker, false));
        }
        let day = a.music_state().cur_music;
        assert_ne!(day, 51);
        assert!(day > 0, "a day track is chosen: {day}");
        let l = lines(&log);
        assert!(pos(&l, &format!("music play Music_{day}")).is_some(), "{l:?}");
        assert!(pos(&l, "music stop Music_51").is_some(), "the title cue is stopped once faded: {l:?}");
        log.lock().unwrap().clear();

        // A biome change: desert (track 21). The new track is chosen and played; the old one fades out and stops.
        let mut snow = game_scene();
        snow.zones.zone_desert = true;
        for _ in 0..400 {
            a.tick(&inputs(&snow, &tracker, false));
        }
        let snow_track = a.music_state().cur_music;
        assert_eq!(snow_track, 21, "the desert track");
        assert_ne!(snow_track, day);
        let l = lines(&log);
        assert!(pos(&l, &format!("music play Music_{snow_track}")).is_some(), "{l:?}");
        assert!(pos(&l, &format!("music stop Music_{day}")).is_some(), "{l:?}");
    }

    #[test]
    fn engine_update_runs_before_the_music_and_not_on_a_splash() {
        let (mut a, log) = rig();
        let tracker = TrackerFacts::default();
        let scene = title_scene();
        a.tick(&inputs(&scene, &tracker, true));
        let l = lines(&log);
        assert_eq!(l[0], "tick 1");
        // No sound is playing, so the engine update leaves no trace of its own; the music engine update is there.
        assert!(pos(&l, "music update_engine").is_some());
        // A splash skips both the sound engine update and the music (`UpdateAudio` returns early on the decide step).
        let mut inp = inputs(&scene, &tracker, true);
        inp.music_env.show_splash = true;
        let r = a.tick(&inp);
        assert!(!r.update.sound_engine_update);
    }

    /// Effect sounds join the queue in order: a legacy call, a style (resolved with the driver's random stream, here a
    /// style with one variation and no pitch spread) and a tracked sound, then the ambience.
    #[test]
    fn effect_sounds_queue_with_the_requests_in_order() {
        let (mut a, _log) = rig();
        let tracker = TrackerFacts::default();
        let scene = game_scene();
        a.queue_fx([
            FxSound::Legacy(crate::audio_adapt::ui_sound(10)),
            FxSound::Style { name: "Item34", x: 5, y: 6, pitch_offset: 0.0, volume_scale: 1.0 },
            FxSound::Style { name: "NoSuchStyle", x: 0, y: 0, pitch_offset: 0.0, volume_scale: 1.0 },
            FxSound::Tracked { name: "DD2_SkeletonSummoned", pos: Some((10.0, 20.0)) },
            FxSound::Legacy(crate::audio_adapt::ui_sound(11)),
        ]);
        let r = a.tick(&inputs(&scene, &tracker, false));
        let ids: Vec<i32> = r.requests.iter().map(|q| q.style_id).collect();
        assert_eq!(ids, [10, 2, 11], "the unknown style plays nothing; the tracked one is not a legacy request");
        assert_eq!((r.requests[1].x, r.requests[1].y), (5, 6));
        assert_eq!(r.tracked, 1);
    }

    fn world(id: i32, at: [i32; 2], tracked: bool) -> FxSound {
        FxSound::World(crate::heard::WorldSound { tracked, id, style: 1, variations: 1, at, volume: 1.0, pitch: 0.0, pitch_variance: 0.0 })
    }

    #[test]
    fn a_window_sound_the_client_played_is_not_played_again_for_the_game() {
        let (mut a, _log) = rig();
        let (tracker, scene) = (TrackerFacts::default(), game_scene());
        let mut heard = |sounds: Vec<FxSound>| {
            a.queue_fx(sounds);
            a.tick(&inputs(&scene, &tracker, false)).requests.len()
        };
        assert_eq!(heard(vec![FxSound::Legacy(crate::audio_adapt::ui_sound(12))]), 1);
        assert_eq!(heard(vec![world(12, [-1, -1], false), world(11, [-1, -1], false), world(12, [5, 5], false)]), 2);
        (0..ClientAudio::ANSWER).for_each(|_| assert_eq!(heard(vec![]), 0));
        assert_eq!(heard(vec![world(12, [-1, -1], false)]), 1);
    }

    #[test]
    fn a_fuse_asked_for_every_tick_is_one_sound_until_the_asking_stops() {
        let (mut a, _log) = rig();
        let (tracker, scene) = (TrackerFacts::default(), game_scene());
        for x in 0..6 {
            a.queue_fx([world(42, [100 + 10 * x, 100], true)]);
            a.tick(&inputs(&scene, &tracker, false));
        }
        assert_eq!((a.kept.len(), a.kept[0].asked, a.kept[0].at[0]), (1, 6, 150.0));
        // Another one far away, at the same time.
        a.queue_fx([world(42, [160, 100], true), world(42, [900, 100], true)]);
        a.tick(&inputs(&scene, &tracker, false));
        assert_eq!(a.kept.len(), 2);
        (0..=Kept::SILENCE).for_each(|_| {
            a.tick(&inputs(&scene, &tracker, false));
        });
        assert!(a.kept.is_empty());
    }

    #[test]
    fn requests_play_in_queue_order_then_ambience_after_them() {
        let (mut a, log) = rig();
        let tracker = TrackerFacts::default();
        let scene = game_scene();
        let mut amb = AmbienceEnv::default();
        amb.waterfall_strength = 5.0;
        amb.waterfall_x = 100.0;
        amb.waterfall_y = 100.0;
        // The ambience runs on every 15th tick: 14 quiet ticks first.
        for _ in 0..14 {
            a.tick(&inputs(&scene, &tracker, false));
        }
        log.lock().unwrap().clear();
        a.queue_all([crate::audio_adapt::ui_sound(10), crate::audio_adapt::ui_sound(11)]);
        let mut inp = inputs(&scene, &tracker, false);
        inp.ambience = amb;
        inp.legacy.listener.camera_center = trs_audio::env::Vec2::new(100.0, 100.0);
        inp.legacy.listener.max_world_view_x = 1920;
        let r = a.tick(&inp);
        assert_eq!(r.ambience.len(), 1);
        assert_eq!(r.ambience[0].style_id, 34);
        assert_eq!(r.requests.iter().map(|q| q.style_id).collect::<Vec<_>>(), [10, 11, 34]);
        let l = lines(&log);
        let open = pos(&l, "Menu_Open").unwrap();
        let close = pos(&l, "Menu_Close").unwrap();
        assert!(open < close, "{l:?}");
        assert!(pos(&l, "music update_engine").unwrap() < open);
    }

    #[test]
    fn focus_loss_pauses_the_music_and_the_volume_settings_flow_through() {
        let (mut a, _log) = rig();
        let tracker = TrackerFacts::default();
        let scene = title_scene();
        for _ in 0..30 {
            a.tick(&inputs(&scene, &tracker, true));
        }
        let mut inp = inputs(&scene, &tracker, true);
        inp.focus.is_selected_application = false;
        let r = a.tick(&inp);
        // `allow_music` is false when unfocused: `UpdateAudio` pauses the cues and asks to stop the ambient sounds.
        assert!(r.update.stop_ambient_sounds);
        // A volume of 0 for the music keeps new_music at 0 (the decide step's rule).
        a.volumes.music = 0.0;
        let mut quiet = title_scene();
        quiet.music_volume = 0.0;
        a.tick(&inputs(&quiet, &tracker, true));
        assert_eq!(a.music_state().new_music, 0);
    }

    #[test]
    fn dedicated_server_plays_nothing_and_music_off_returns_early() {
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let sound = FakeSound { log: log.clone(), names: Vec::new(), inst: Vec::new(), tick: 0 };
        let mut a = ClientAudio::new(Box::new(sound), None, Volumes::default(), 1);
        let tracker = TrackerFacts::default();
        let scene = title_scene();
        let mut inp = inputs(&scene, &tracker, true);
        a.queue(crate::audio_adapt::ui_sound(12));
        let r = a.tick(&inp);
        assert!(!r.update.ran, "no music: UpdateAudio returns at its first line");
        assert_eq!(r.started, 1, "sounds still play");
        inp.legacy.ded_serv = true;
        a.queue(crate::audio_adapt::ui_sound(12));
        let r = a.tick(&inp);
        assert_eq!(r.started, 0);
    }

    #[test]
    fn config_volumes() {
        let v = volumes_from_config("{\n  \"VolumeSound\": 0.5,\n  \"VolumeAmbient\":0.25,\n  \"VolumeMusic\": 1.0,\n}");
        assert_eq!(v, Volumes { sound: 0.5, ambient: 0.25, music: 1.0 });
        assert_eq!(volumes_from_config("{}"), Volumes { sound: 1.0, ambient: 1.0, music: 1.0 });
        assert_eq!(volumes_from_config("{\"VolumeMusic\": \"x\"}").music, 1.0);
        let mut v = Volumes::default();
        assert!(apply_menu_volume(&mut v, &trs_ui::menu::MenuEvent::SetMusicVolume(0.3)));
        assert!(!apply_menu_volume(&mut v, &trs_ui::menu::MenuEvent::SaveSettings));
        assert_eq!(v.music, 0.3);
    }

    #[test]
    fn rng_draws_stay_in_range() {
        let mut r = AudioRng::new(0);
        for _ in 0..1000 {
            let n = r.next_int(7);
            assert!((0..7).contains(&n));
            let m = r.next_range(-3, 4);
            assert!((-3..4).contains(&m));
            let f = r.next_float();
            assert!((0.0..1.0).contains(&f));
        }
        assert_eq!(r.next_int(0), 0);
    }

    // ---- the mixer backend (no device: the mixer is only a value here) ----

    fn tone(frames: usize) -> Sample {
        Sample { data: vec![8000i16; frames].into(), channels: 1, sample_rate: 48_000, loop_start: 0, loop_length: 0 }
    }

    fn mixer_backend(loads: Arc<Mutex<Vec<String>>>) -> (MixerBackend, Arc<Mutex<Mixer>>) {
        let mixer = Arc::new(Mutex::new(Mixer::new()));
        let loader: SampleLoader = Box::new(move |k: &str| {
            loads.lock().unwrap().push(k.to_string());
            Some(tone(4000))
        });
        let mut b = MixerBackend::new(mixer.clone(), loader);
        b.set_asset_names(&["Sounds/A".to_string(), "Sounds/B".to_string()]);
        (b, mixer)
    }

    fn render(m: &Arc<Mutex<Mixer>>) -> Vec<f32> {
        let mut out = Box::new([0.0f32; trs_audio::mixer::BLOCK_SAMPLES]);
        m.lock().unwrap().render_block(&mut out);
        out.to_vec()
    }

    #[test]
    fn mixer_backend_loads_on_first_play_and_caches() {
        let loads = Arc::new(Mutex::new(Vec::new()));
        let (mut b, mixer) = mixer_backend(loads.clone());
        let a = b.create(SoundHandle(0)).unwrap();
        assert!(loads.lock().unwrap().is_empty(), "create does not load");
        assert_eq!(b.state(a), InstanceState::Stopped);
        b.set_volume(a, 0.5);
        b.play(a);
        assert_eq!(*loads.lock().unwrap(), ["Sounds/A"]);
        assert_eq!(b.state(a), InstanceState::Playing);
        assert!(render(&mixer).iter().any(|x| *x != 0.0));
        let c = b.create(SoundHandle(0)).unwrap();
        b.play(c);
        assert_eq!(loads.lock().unwrap().len(), 1, "cached");
        assert_eq!(b.loaded, 1);
        // Two starts of one sound in one tick both play (no sound-and-tick dedupe).
        assert_eq!(mixer.lock().unwrap().active_voices(), 2);
    }

    #[test]
    fn mixer_backend_state_params_pause_and_stop() {
        let (mut b, mixer) = mixer_backend(Arc::new(Mutex::new(Vec::new())));
        let a = b.create(SoundHandle(1)).unwrap();
        b.set_looped(a, true);
        b.set_pitch(a, 0.25);
        assert_eq!(b.pitch(a), 0.25);
        b.play(a);
        b.pause(a);
        assert_eq!(b.state(a), InstanceState::Paused);
        assert!(render(&mixer).iter().all(|x| *x == 0.0));
        b.resume(a);
        assert_eq!(b.state(a), InstanceState::Playing);
        // Stop(false) on a loop only ends the loop; the sound is still playing until its end.
        b.stop(a, false);
        assert_eq!(b.state(a), InstanceState::Playing);
        for _ in 0..12 {
            render(&mixer);
        }
        assert_eq!(b.state(a), InstanceState::Stopped, "played out after the loop ended");
        let c = b.create(SoundHandle(1)).unwrap();
        b.play(c);
        b.stop(c, true);
        assert_eq!(b.state(c), InstanceState::Stopped);
        b.dispose(c);
        assert_eq!(b.state(c), InstanceState::Stopped);
        assert_eq!(b.instance_count(), 1);
        // Playing a stopped instance again starts a new voice (XNA allows it).
        b.play(a);
        assert_eq!(b.state(a), InstanceState::Playing);
    }

    #[test]
    fn mixer_backend_missing_sample_stays_silent() {
        let mixer = Arc::new(Mutex::new(Mixer::new()));
        let mut b = MixerBackend::new(mixer.clone(), Box::new(|_| None));
        b.set_asset_names(&["Sounds/Gone".to_string()]);
        let a = b.create(SoundHandle(0)).unwrap();
        b.play(a);
        assert_eq!(b.state(a), InstanceState::Stopped);
        assert_eq!(b.loaded, 0);
        assert!(render(&mixer).iter().all(|x| *x == 0.0));
    }

    /// Real content, when present: the live wiring builds, loads the 104 cues through the sound bank, and plays one
    /// request through the real mixer. No device and no decoder thread (`update_engine` pumps here).
    #[test]
    fn live_start_on_the_real_content_when_present() {
        let Ok(root) = AssetRoot::find() else {
            eprintln!("skipped: no Content/");
            return;
        };
        let live = LiveAudio::start(Arc::new(root), Volumes::default(), 3, false);
        if let Some(e) = &live.music_error {
            eprintln!("skipped: {e}");
            return;
        }
        let mut live = live;
        assert_eq!(live.audio.music_load_failures, 0);
        assert!(!live.decoder_running());
        let tracker = TrackerFacts { game_menu: true, ..TrackerFacts::default() };
        let scene = title_scene();
        live.audio.queue(crate::audio_adapt::ui_sound(12));
        let r = live.audio.tick(&inputs(&scene, &tracker, true));
        assert_eq!(r.started, 1);
        let mut src = live.render_source();
        let mut block = Box::new([0.0f32; trs_audio::mixer::BLOCK_SAMPLES]);
        src(&mut block);
        assert!(block.iter().any(|x| *x != 0.0), "the menu tick is in the first block");
        for _ in 0..60 {
            live.audio.tick(&inputs(&scene, &tracker, true));
        }
        assert_eq!(live.audio.music_state().cur_music, 51);
    }

    /// The contended path with no device: while the control side holds the mixer the block is silence and counted,
    /// the voice is not consumed, and the command made before the contention is heard in the next block.
    #[test]
    fn render_never_blocks_on_a_held_mixer() {
        let (mut be, mixer) = mixer_backend(Arc::new(Mutex::new(Vec::new())));
        let a = be.create(SoundHandle(0)).unwrap();
        be.play(a);
        let streams = MusicStreams::new(StreamConfig::default());
        let contended = std::sync::atomic::AtomicU64::new(0);
        let mut out = Box::new([1.0f32; trs_audio::mixer::BLOCK_SAMPLES]);
        {
            let _held = mixer.lock().unwrap();
            render_try(&mixer, &streams, &contended, &mut out);
        }
        assert!(out.iter().all(|x| *x == 0.0));
        assert_eq!(contended.load(std::sync::atomic::Ordering::Relaxed), 1);
        render_try(&mixer, &streams, &contended, &mut out);
        assert_eq!(contended.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert!(out.iter().any(|x| *x != 0.0), "the start made before the contention plays");
    }
}
