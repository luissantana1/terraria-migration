//! `LegacySoundPlayer` part A (plan 70, 8h4a; `Audio/LegacySoundPlayer.cs` 1-926): the asset name tables (`LoadAll`),
//! the instance arrays, `CreateAllSoundInstances`, the `PlaySound` prologue (focus, volume, attenuation, ambient
//! scaling) and the case arms 0-20. Part B (`legacy_player_b.rs`) has the arms 21-65 and the helpers.
//!
//! Inputs are a [`SoundRequest`] (exactly the arguments of `Main.PlaySound(type, x, y, Style, volumeScale,
//! pitchOffset)`) and the caller's [`LegacyEnv`] (the statics the prologue and the arms read). Output: calls on the
//! [`AudioBackend`] and one [`DecisionRecord`] per call. Every `Main.rand` draw goes through [`AudioRandom`], in
//! vanilla's order. Nothing here performs audio.
//!
//! The C# body sits in `try { } catch { }`: any exception (index out of range, a null asset) returns null. Here an
//! index or asset that C# would fault on is a [`Skip::Thrown`], at the same point of the arm, so the backend calls
//! made before it are the same.

use crate::backend::{AudioBackend, AudioRandom, InstanceId, InstanceState, LegacySoundSink, SoundHandle, TrackableSounds};
use crate::env::{Listener, Vec2, Volumes, SOUND_ATTENUATION_DISTANCE};
use crate::ids::SoundRegistry;
use crate::styles::LegacyPlayCall;
use crate::{ITEM_SOUND_COUNT, NPC_DEATH_COUNT};

/// The arguments of `Main.PlaySound(int type, int x, int y, int Style, float volumeScale, float pitchOffset)`.
/// `style_id` is vanilla's `type` (the legacy sound id, `SoundID.*`); defaults in C#: x = y = -1, style = 1,
/// volumeScale = 1, pitchOffset = 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundRequest {
    pub style_id: i32,
    pub x: i32,
    pub y: i32,
    /// The variation selector (`Style`): an index into the arm's asset table.
    pub style: i32,
    pub volume_scale: f32,
    pub pitch_offset: f32,
}

impl SoundRequest {
    /// `PlaySound(type)` with C#'s defaults.
    pub fn new(style_id: i32) -> SoundRequest {
        SoundRequest { style_id, x: -1, y: -1, style: 1, volume_scale: 1.0, pitch_offset: 0.0 }
    }
}

impl From<&LegacyPlayCall> for SoundRequest {
    fn from(c: &LegacyPlayCall) -> SoundRequest {
        SoundRequest { style_id: c.sound_id, x: c.x, y: c.y, style: c.style, volume_scale: c.volume_scale, pitch_offset: c.pitch_offset }
    }
}

/// The statics `PlaySound` and its arms read, supplied by the caller each call.
#[derive(Clone, Copy, Debug)]
pub struct LegacyEnv {
    /// `Main.dedServ`.
    pub ded_serv: bool,
    /// `Main.soundVolume`, `Main.ambientVolume` (the music volume is not read here).
    pub volumes: Volumes,
    /// `Main.gameMenu`.
    pub game_menu: bool,
    /// `FocusHelper.QuietAmbientSounds` (window not focused: ambient sounds scale to 0).
    pub quiet_ambient_sounds: bool,
    /// `FocusHelper.AllowInputProcessing` (the menu tick plays only when input is allowed).
    pub allow_input_processing: bool,
    /// `WorldGen.isGeneratingOrLoadingWorld`.
    pub generating_or_loading_world: bool,
    /// `Main.netMode` (2 = server).
    pub net_mode: i32,
    /// `Main.Camera.Center` and `Main.MaxWorldViewSize.X` (the other listener fields are not read here).
    pub listener: Listener,
    /// `Main.shimmerAlpha`, `Main.starGame`, `Main.musicPitch`, `Projectile.kiteSoundPitch`.
    pub shimmer_alpha: f32,
    pub star_game: bool,
    pub music_pitch: f32,
    pub kite_sound_pitch: f32,
    /// `Main.player[Main.myPlayer].position` (sound type 41).
    pub my_player_position: Vec2,
}

impl Default for LegacyEnv {
    fn default() -> LegacyEnv {
        LegacyEnv {
            ded_serv: false,
            volumes: Volumes::default(),
            game_menu: false,
            quiet_ambient_sounds: false,
            allow_input_processing: true,
            generating_or_loading_world: false,
            net_mode: 0,
            listener: Listener { max_world_view_x: 1920, ..Listener::default() },
            shimmer_alpha: 0.0,
            star_game: false,
            music_pitch: 0.0,
            kite_sound_pitch: 0.0,
            my_player_position: Vec2::ZERO,
        }
    }
}

/// Why a call produced no sound (the decision log's reason; C# just returns null).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    /// `Main.dedServ`.
    DedServ,
    /// `soundVolume == 0` for a type outside 30-35.
    SoundVolumeZero,
    /// A positioned sound while a world is generating or loading.
    WorldLoading,
    /// A positioned sound on a server (`netMode == 2`).
    NetServer,
    /// Attenuated to nothing before the volume settings were applied.
    Attenuated,
    /// A positioned sound outside the 2,500 attenuation distance (the final `return null`).
    OutOfRange,
    /// The volume after the setting scale is 0 (types other than 30-35 and 39).
    Silent,
    /// An arm refused: the same sound is still playing (the arm's `return null`).
    Busy,
    /// The arm finished without an instance (`soundEffectInstance` stayed null).
    NoInstance,
    /// C# would have thrown (index out of range, null asset); `catch {}` returns null.
    Thrown,
}

/// What an arm chose.
#[derive(Clone, Copy, Debug)]
pub struct Pending {
    pub id: InstanceId,
    pub handle: SoundHandle,
    /// The instance volume as last set (before `volumeScale`).
    pub volume: f32,
}

/// The decision log's outcome.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Played {
        /// The asset name (`Sounds/...`) of the instance.
        asset: String,
        instance: InstanceId,
        /// Final volume (after `volumeScale`), final pitch (clamped, after `pitchOffset`), pan.
        volume: f32,
        pitch: f32,
        pan: f32,
        /// The resolved asset index (`num` after the arm's rewrites).
        index: i32,
    },
    Skipped(Skip),
}

/// Kinds of sound from here on are the mods' (plan 82, 14c-1). Their handles have this bit; the rest is which one.
pub const FIRST_MOD_SOUND: i32 = 1000;
pub const MOD_SOUND: u32 = 1 << 30;

/// One record per `PlaySound` call, for comparison with the 8a trace.
#[derive(Clone, Debug, PartialEq)]
pub struct DecisionRecord {
    pub request: SoundRequest,
    pub outcome: Outcome,
}

pub(crate) type ArmResult = Result<Option<Pending>, Skip>;

/// The mutable state of one `PlaySound` call: backend, random stream, env, and the C# locals `num`, `num2`, `num3`.
pub(crate) struct PlayCtx<'a> {
    pub be: &'a mut dyn AudioBackend,
    pub rng: &'a mut dyn AudioRandom,
    pub env: &'a LegacyEnv,
    pub ty: i32,
    pub x: i32,
    pub y: i32,
    /// The `Style` argument as passed (never rewritten).
    pub style: i32,
    /// `num`: starts as `Style`, arms rewrite it.
    pub num: i32,
    /// `num2`: the volume.
    pub vol: f32,
    /// `num3`: the pan.
    pub pan: f32,
}

/// C# array bounds: an index outside the array throws.
pub(crate) fn at(len: usize, i: i32) -> Result<usize, Skip> {
    if i >= 0 && (i as usize) < len {
        Ok(i as usize)
    } else {
        Err(Skip::Thrown)
    }
}

impl PlayCtx<'_> {
    /// `asset.Value.CreateInstance()` then `Volume = volume`, `Pan = pan`. A null asset throws.
    pub fn make(&mut self, h: Option<SoundHandle>, volume: f32) -> Result<Pending, Skip> {
        let handle = h.ok_or(Skip::Thrown)?;
        let id = self.be.create(handle).ok_or(Skip::Thrown)?;
        self.be.set_volume(id, volume);
        self.be.set_pan(id, self.pan);
        Ok(Pending { id, handle, volume })
    }

    /// `if (slot != null) slot.Stop(); slot = asset.Value.CreateInstance(); Volume; Pan` (the stop optional).
    pub fn replace(&mut self, slot: &mut Option<InstanceId>, h: Option<SoundHandle>, volume: f32, stop_old: bool) -> Result<Pending, Skip> {
        if stop_old {
            if let Some(old) = *slot {
                self.be.stop(old, true);
            }
        }
        let p = self.make(h, volume)?;
        *slot = Some(p.id);
        Ok(p)
    }

    /// `Pitch = (float)Main.rand.Next(lo, hi) * scale`.
    pub fn pitch_draw(&mut self, p: &Pending, lo: i32, hi: i32, scale: f32) {
        let r = self.rng.next_range(lo, hi);
        self.be.set_pitch(p.id, r as f32 * scale);
    }

    pub fn playing(&self, slot: Option<InstanceId>) -> bool {
        slot.map_or(false, |id| self.be.state(id) == InstanceState::Playing)
    }

    pub fn stopped_or_null(&self, slot: Option<InstanceId>) -> bool {
        slot.map_or(true, |id| self.be.state(id) == InstanceState::Stopped)
    }
}

/// The loaded sound effects, as handles into [`LegacySoundPlayer::asset_names`] (`Asset<SoundEffect>`; `None` is a
/// C# null entry, e.g. `SoundItem[0]`).
#[derive(Default)]
pub struct Assets {
    pub names: Vec<String>,
    pub drip: Vec<Option<SoundHandle>>,
    pub liquid: Vec<Option<SoundHandle>>,
    pub mech: Vec<Option<SoundHandle>>,
    pub dig: Vec<Option<SoundHandle>>,
    pub thunder: Vec<Option<SoundHandle>>,
    pub research: Vec<Option<SoundHandle>>,
    pub tink: Vec<Option<SoundHandle>>,
    pub coin: Vec<Option<SoundHandle>>,
    pub player_hit: Vec<Option<SoundHandle>>,
    pub female_hit: Vec<Option<SoundHandle>>,
    pub player_killed: Option<SoundHandle>,
    pub grass: Option<SoundHandle>,
    pub grab: Option<SoundHandle>,
    pub pixie: Option<SoundHandle>,
    pub item: Vec<Option<SoundHandle>>,
    pub npc_hit: Vec<Option<SoundHandle>>,
    pub npc_killed: Vec<Option<SoundHandle>>,
    pub door_open: Option<SoundHandle>,
    pub door_closed: Option<SoundHandle>,
    pub menu_open: Option<SoundHandle>,
    pub menu_close: Option<SoundHandle>,
    pub menu_tick: Option<SoundHandle>,
    pub shatter: Option<SoundHandle>,
    pub camera: Option<SoundHandle>,
    pub zombie: Vec<Option<SoundHandle>>,
    pub roar: Vec<Option<SoundHandle>>,
    pub splash: Vec<Option<SoundHandle>>,
    pub double_jump: Option<SoundHandle>,
    pub run: Option<SoundHandle>,
    pub coins: Option<SoundHandle>,
    pub unlock: Option<SoundHandle>,
    pub chat: Option<SoundHandle>,
    pub max_mana: Option<SoundHandle>,
    pub drown: Option<SoundHandle>,
    pub trackable: Vec<Option<SoundHandle>>,
}

impl Assets {
    /// `Load(assetName)`: the handle is the index of the name in `names`.
    fn load(&mut self, name: String) -> Option<SoundHandle> {
        self.names.push(name);
        Some(SoundHandle((self.names.len() - 1) as u32))
    }

    /// `LoadAll` (lines 174-262), in C# order.
    fn load_all(reg: &SoundRegistry) -> Assets {
        let mut a = Assets {
            drip: vec![None; 3],
            liquid: vec![None; 2],
            mech: vec![None; 1],
            dig: vec![None; 3],
            thunder: vec![None; 6],
            research: vec![None; 4],
            tink: vec![None; 3],
            coin: vec![None; 5],
            player_hit: vec![None; 3],
            female_hit: vec![None; 3],
            item: vec![None; ITEM_SOUND_COUNT as usize],
            npc_hit: vec![None; 59],
            npc_killed: vec![None; NPC_DEATH_COUNT as usize],
            zombie: vec![None; 131],
            roar: vec![None; 3],
            splash: vec![None; 6],
            ..Assets::default()
        };
        a.mech[0] = a.load("Sounds/Mech_0".into());
        a.grab = a.load("Sounds/Grab".into());
        a.pixie = a.load("Sounds/Pixie".into());
        for i in 0..3 {
            a.dig[i] = a.load(format!("Sounds/Dig_{i}"));
        }
        for i in 0..6 {
            a.thunder[i] = a.load(format!("Sounds/Thunder_{i}"));
        }
        for i in 0..4 {
            a.research[i] = a.load(format!("Sounds/Research_{i}"));
        }
        for i in 0..3 {
            a.tink[i] = a.load(format!("Sounds/Tink_{i}"));
        }
        for i in 0..3 {
            a.player_hit[i] = a.load(format!("Sounds/Player_Hit_{i}"));
        }
        for i in 0..3 {
            a.female_hit[i] = a.load(format!("Sounds/Female_Hit_{i}"));
        }
        a.player_killed = a.load("Sounds/Player_Killed".into());
        a.chat = a.load("Sounds/Chat".into());
        a.grass = a.load("Sounds/Grass".into());
        a.door_open = a.load("Sounds/Door_Opened".into());
        a.door_closed = a.load("Sounds/Door_Closed".into());
        a.menu_tick = a.load("Sounds/Menu_Tick".into());
        a.menu_open = a.load("Sounds/Menu_Open".into());
        a.menu_close = a.load("Sounds/Menu_Close".into());
        a.shatter = a.load("Sounds/Shatter".into());
        a.camera = a.load("Sounds/Camera".into());
        for i in 0..5 {
            a.coin[i] = a.load(format!("Sounds/Coin_{i}"));
        }
        for i in 0..3 {
            a.drip[i] = a.load(format!("Sounds/Drip_{i}"));
        }
        for i in 0..131 {
            a.zombie[i] = a.load(format!("Sounds/Zombie_{i}"));
        }
        for i in 0..2 {
            a.liquid[i] = a.load(format!("Sounds/Liquid_{i}"));
        }
        for i in 0..3 {
            a.roar[i] = a.load(format!("Sounds/Roar_{i}"));
        }
        for i in 0..6 {
            a.splash[i] = a.load(format!("Sounds/Splash_{i}"));
        }
        a.double_jump = a.load("Sounds/Double_Jump".into());
        a.run = a.load("Sounds/Run".into());
        a.coins = a.load("Sounds/Coins".into());
        a.unlock = a.load("Sounds/Unlock".into());
        a.max_mana = a.load("Sounds/MaxMana".into());
        a.drown = a.load("Sounds/Drown".into());
        for i in 1..a.item.len() {
            a.item[i] = a.load(format!("Sounds/Item_{i}"));
        }
        for i in 1..a.npc_hit.len() {
            a.npc_hit[i] = a.load(format!("Sounds/NPC_Hit_{i}"));
        }
        for i in 1..a.npc_killed.len() {
            a.npc_killed[i] = a.load(format!("Sounds/NPC_Killed_{i}"));
        }
        a.trackable = vec![None; reg.trackable_count()];
        for i in 0..reg.trackable_count() {
            // C# joins with Path.DirectorySeparatorChar; asset names use '/'.
            let path = reg.trackable_path(i).unwrap_or("");
            a.trackable[i] = a.load(format!("Sounds/Custom/{path}"));
        }
        a
    }
}

/// The `SoundInstanceEffect` fields (`null` is `None`).
pub struct Instances {
    pub drip: Vec<Option<InstanceId>>,
    pub liquid: Vec<Option<InstanceId>>,
    pub mech: Vec<Option<InstanceId>>,
    pub dig: Vec<Option<InstanceId>>,
    pub thunder: Vec<Option<InstanceId>>,
    pub research: Vec<Option<InstanceId>>,
    pub tink: Vec<Option<InstanceId>>,
    pub coin: Vec<Option<InstanceId>>,
    pub player_hit: Vec<Option<InstanceId>>,
    pub female_hit: Vec<Option<InstanceId>>,
    pub player_killed: Option<InstanceId>,
    pub grass: Option<InstanceId>,
    pub grab: Option<InstanceId>,
    pub pixie: Option<InstanceId>,
    pub item: Vec<Option<InstanceId>>,
    pub npc_hit: Vec<Option<InstanceId>>,
    pub npc_killed: Vec<Option<InstanceId>>,
    pub moonlord_cry: Option<InstanceId>,
    pub door_open: Option<InstanceId>,
    pub door_closed: Option<InstanceId>,
    pub menu_open: Option<InstanceId>,
    pub menu_close: Option<InstanceId>,
    pub menu_tick: Option<InstanceId>,
    pub shatter: Option<InstanceId>,
    pub camera: Option<InstanceId>,
    pub zombie: Vec<Option<InstanceId>>,
    pub roar: Vec<Option<InstanceId>>,
    pub splash: Vec<Option<InstanceId>>,
    pub double_jump: Option<InstanceId>,
    pub run: Option<InstanceId>,
    pub coins: Option<InstanceId>,
    pub unlock: Option<InstanceId>,
    pub chat: Option<InstanceId>,
    pub max_mana: Option<InstanceId>,
    pub drown: Option<InstanceId>,
    pub trackable: Vec<Option<InstanceId>>,
}

impl Instances {
    fn empty(a: &Assets) -> Instances {
        Instances {
            drip: vec![None; a.drip.len()],
            liquid: vec![None; a.liquid.len()],
            mech: vec![None; a.mech.len()],
            dig: vec![None; a.dig.len()],
            thunder: vec![None; a.thunder.len()],
            research: vec![None; a.research.len()],
            tink: vec![None; a.tink.len()],
            coin: vec![None; a.coin.len()],
            player_hit: vec![None; a.player_hit.len()],
            female_hit: vec![None; a.female_hit.len()],
            player_killed: None,
            grass: None,
            grab: None,
            pixie: None,
            item: vec![None; a.item.len()],
            npc_hit: vec![None; a.npc_hit.len()],
            npc_killed: vec![None; a.npc_killed.len()],
            moonlord_cry: None,
            door_open: None,
            door_closed: None,
            menu_open: None,
            menu_close: None,
            menu_tick: None,
            shatter: None,
            camera: None,
            zombie: vec![None; a.zombie.len()],
            roar: vec![None; a.roar.len()],
            splash: vec![None; a.splash.len()],
            double_jump: None,
            run: None,
            coins: None,
            unlock: None,
            chat: None,
            max_mana: None,
            drown: None,
            trackable: vec![None; a.trackable.len()],
        }
    }
}

/// `DoesSoundScaleWithAmbientVolume` is in part B (`legacy_player_b.rs`).
pub struct LegacySoundPlayer {
    pub assets: Assets,
    pub inst: Instances,
    /// `_trackedInstances`: the instances `CreateAllSoundInstances` made (disposed by the next call).
    tracked_instances: Vec<InstanceId>,
    log: Vec<DecisionRecord>,
    logging: bool,
}

impl LegacySoundPlayer {
    /// The constructor: `LoadAll` (names only; the live wiring loads each name through the asset thread and maps
    /// the handle). Instances stay null until [`create_all_sound_instances`](Self::create_all_sound_instances)
    /// (`Reload`).
    pub fn new(reg: &SoundRegistry) -> LegacySoundPlayer {
        let assets = Assets::load_all(reg);
        let inst = Instances::empty(&assets);
        LegacySoundPlayer { assets, inst, tracked_instances: Vec::new(), log: Vec::new(), logging: false }
    }

    /// The asset names in handle order: `SoundHandle(i)` is `asset_names()[i]`.
    pub fn asset_names(&self) -> &[String] {
        &self.assets.names
    }

    pub fn asset_name(&self, h: SoundHandle) -> Option<&str> {
        self.assets.names.get(h.0 as usize).map(|s| s.as_str())
    }

    /// Turn the decision log on or off (off by default: it grows by one record per call).
    pub fn set_logging(&mut self, on: bool) {
        self.logging = on;
    }

    /// Takes the decision log (one [`DecisionRecord`] per `PlaySound` call since the last take).
    pub fn take_log(&mut self) -> Vec<DecisionRecord> {
        std::mem::take(&mut self.log)
    }

    fn ci(&mut self, be: &mut dyn AudioBackend, h: Option<SoundHandle>) -> Option<InstanceId> {
        // `asset.Value.CreateInstance()` on a null asset throws in C#; entries made here always have assets.
        let id = be.create(h?)?;
        self.tracked_instances.push(id);
        Some(id)
    }

    /// `CreateAllSoundInstances` (lines 264-349), same order and same quirks (the pixie instance is made from the
    /// grab sound; splash 0 and the double jump from `Roar_0`; the moon lord cry from `NPC_Killed_10`).
    pub fn create_all_sound_instances(&mut self, be: &mut dyn AudioBackend) {
        for id in std::mem::take(&mut self.tracked_instances) {
            be.dispose(id);
        }
        let a = std::mem::take(&mut self.assets);
        self.inst.mech[0] = self.ci(be, a.mech[0]);
        self.inst.grab = self.ci(be, a.grab);
        self.inst.pixie = self.ci(be, a.grab);
        for i in 0..3 {
            self.inst.dig[i] = self.ci(be, a.dig[i]);
        }
        for i in 0..3 {
            self.inst.tink[i] = self.ci(be, a.tink[i]);
        }
        for i in 0..3 {
            self.inst.player_hit[i] = self.ci(be, a.player_hit[i]);
        }
        for i in 0..3 {
            self.inst.female_hit[i] = self.ci(be, a.female_hit[i]);
        }
        self.inst.player_killed = self.ci(be, a.player_killed);
        self.inst.chat = self.ci(be, a.chat);
        self.inst.grass = self.ci(be, a.grass);
        self.inst.door_open = self.ci(be, a.door_open);
        self.inst.door_closed = self.ci(be, a.door_closed);
        self.inst.menu_tick = self.ci(be, a.menu_tick);
        self.inst.menu_open = self.ci(be, a.menu_open);
        self.inst.menu_close = self.ci(be, a.menu_close);
        self.inst.shatter = self.ci(be, a.shatter);
        self.inst.camera = self.ci(be, a.camera);
        self.inst.splash[0] = self.ci(be, a.roar[0]);
        self.inst.splash[1] = self.ci(be, a.splash[1]);
        self.inst.double_jump = self.ci(be, a.roar[0]);
        self.inst.run = self.ci(be, a.run);
        self.inst.coins = self.ci(be, a.coins);
        self.inst.unlock = self.ci(be, a.unlock);
        self.inst.max_mana = self.ci(be, a.max_mana);
        self.inst.drown = self.ci(be, a.drown);
        self.inst.moonlord_cry = self.ci(be, a.npc_killed[10]);
        for i in 0..a.thunder.len() {
            self.inst.thunder[i] = self.ci(be, a.thunder[i]);
        }
        for i in 0..a.research.len() {
            self.inst.research[i] = self.ci(be, a.research[i]);
        }
        for i in 0..a.coin.len() {
            self.inst.coin[i] = self.ci(be, a.coin[i]);
        }
        for i in 0..a.drip.len() {
            self.inst.drip[i] = self.ci(be, a.drip[i]);
        }
        for i in 0..a.zombie.len() {
            self.inst.zombie[i] = self.ci(be, a.zombie[i]);
        }
        for i in 0..a.liquid.len() {
            self.inst.liquid[i] = self.ci(be, a.liquid[i]);
        }
        for i in 0..a.roar.len() {
            self.inst.roar[i] = self.ci(be, a.roar[i]);
        }
        for i in 1..a.item.len() {
            self.inst.item[i] = self.ci(be, a.item[i]);
        }
        for i in 1..a.npc_hit.len() {
            self.inst.npc_hit[i] = self.ci(be, a.npc_hit[i]);
        }
        for i in 1..a.npc_killed.len() {
            self.inst.npc_killed[i] = self.ci(be, a.npc_killed[i]);
        }
        for i in 0..a.trackable.len() {
            self.inst.trackable[i] = self.ci(be, a.trackable[i]);
        }
        self.assets = a;
    }

    /// The prologue (lines 365-439): returns `(num2, num3)` = (volume, pan) or the reason for `return null`. A
    /// positioned sound beyond the attenuation distance is `OutOfRange` (C# falls to the final `return null`).
    fn prologue(&self, env: &LegacyEnv, r: &SoundRequest) -> Result<(f32, f32), Skip> {
        let ty = r.style_id;
        if env.ded_serv {
            return Err(Skip::DedServ);
        }
        if env.volumes.sound == 0.0 && (ty < 30 || ty > 35) {
            return Err(Skip::SoundVolumeZero);
        }
        let mut flag = false;
        let mut num2 = 1.0f32;
        let mut num3 = 0.0f32;
        if r.x == -1 || r.y == -1 {
            flag = true;
        } else {
            if env.generating_or_loading_world {
                return Err(Skip::WorldLoading);
            }
            if env.net_mode == 2 {
                return Err(Skip::NetServer);
            }
            let dx = r.x as f32 - env.listener.camera_center.x;
            let dy = r.y as f32 - env.listener.camera_center.y;
            // Vector2.Length: (float)Math.Sqrt(X * X + Y * Y), float products.
            let len = ((dx * dx + dy * dy) as f64).sqrt() as f32;
            if len < SOUND_ATTENUATION_DISTANCE {
                flag = true;
                num3 = (dx / (env.listener.max_world_view_x as f32 * 0.5)).clamp(-1.0, 1.0);
                num2 = 1.0 - len / SOUND_ATTENUATION_DISTANCE;
            }
        }
        if num3 < -1.0 {
            num3 = -1.0;
        }
        if num3 > 1.0 {
            num3 = 1.0;
        }
        if num2 > 1.0 {
            num2 = 1.0;
        }
        if num2 <= 0.0 && (ty < 34 || ty > 35 || ty > 39) {
            return Err(Skip::Attenuated);
        }
        if !flag {
            return Err(Skip::OutOfRange);
        }
        if Self::does_sound_scale_with_ambient_volume(ty) {
            num2 *= env.volumes.ambient * (if env.quiet_ambient_sounds { 0 } else { 1 }) as f32;
            if env.game_menu {
                num2 = 0.0;
            }
        } else {
            num2 *= env.volumes.sound;
        }
        if num2 > 1.0 {
            num2 = 1.0;
        }
        if num2 <= 0.0 && (ty < 30 || ty > 35) && ty != 39 {
            return Err(Skip::Silent);
        }
        Ok((num2, num3))
    }

    /// `PlaySound(type, x, y, Style, volumeScale, pitchOffset)`: the instance it started (already `Play`ed) or
    /// `None`. The caller hands the instance to the `SoundInstanceGarbageCollector` (`track`); see
    /// [`play_sound_tracked`](Self::play_sound_tracked).
    pub fn play_sound(&mut self, be: &mut dyn AudioBackend, rng: &mut dyn AudioRandom, env: &LegacyEnv, r: &SoundRequest) -> Option<InstanceId> {
        let res = self.play_inner(be, rng, env, r);
        let (ret, outcome) = match res {
            Ok((p, final_volume, pitch, pan)) => {
                let o = Outcome::Played {
                    asset: self.asset_name(p.handle).unwrap_or("").to_string(),
                    instance: p.id,
                    volume: final_volume,
                    pitch,
                    pan,
                    index: p.index,
                };
                (Some(p.id), o)
            }
            Err(s) => (None, Outcome::Skipped(s)),
        };
        if self.logging {
            self.log.push(DecisionRecord { request: *r, outcome });
        }
        ret
    }

    /// [`play_sound`](Self::play_sound) plus `SoundInstanceGarbageCollector.Track` on the instance.
    pub fn play_sound_tracked(
        &mut self,
        be: &mut dyn AudioBackend,
        rng: &mut dyn AudioRandom,
        env: &LegacyEnv,
        gc: &mut crate::tracked::SoundInstanceGarbageCollector,
        r: &SoundRequest,
    ) -> Option<InstanceId> {
        let id = self.play_sound(be, rng, env, r);
        if let Some(id) = id {
            gc.track(id);
        }
        id
    }

    fn play_inner(
        &mut self,
        be: &mut dyn AudioBackend,
        rng: &mut dyn AudioRandom,
        env: &LegacyEnv,
        r: &SoundRequest,
    ) -> Result<(Played, f32, f32, f32), Skip> {
        let (num2, num3) = self.prologue(env, r)?;
        let mut c = PlayCtx { be, rng, env, ty: r.style_id, x: r.x, y: r.y, style: r.style, num: r.style, vol: num2, pan: num3 };
        let arm = match c.ty {
            0..=20 => self.arm_a(&mut c),
            FIRST_MOD_SOUND.. => {
                let vol = c.vol;
                c.make(Some(SoundHandle((c.ty - FIRST_MOD_SOUND) as u32 | MOD_SOUND)), vol).map(Some)
            }
            _ => self.arm_b(&mut c),
        };
        let Some(p) = arm? else { return Err(Skip::NoInstance) };
        // Lines 1422-1428.
        let pitch = (c.be.pitch(p.id) + r.pitch_offset).clamp(-1.0, 1.0);
        c.be.set_pitch(p.id, pitch);
        let volume = p.volume * r.volume_scale;
        c.be.set_volume(p.id, volume);
        c.be.play(p.id);
        Ok((Played { id: p.id, handle: p.handle, index: c.num }, volume, pitch, num3))
    }

    /// Arms 0-20 (lines 443-926 minus the arms of part B that sit between them in the C# switch).
    pub(crate) fn arm_a(&mut self, c: &mut PlayCtx) -> ArmResult {
        let a = &self.assets;
        let i = &mut self.inst;
        let vol = c.vol;
        match c.ty {
            0 => {
                let n = c.rng.next_int(3);
                let n = at(a.dig.len(), n)?;
                let p = c.replace(&mut i.dig[n], a.dig[n], vol, true)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            1 => {
                let n = c.rng.next_int(3);
                let n = at(a.player_hit.len(), n)?;
                Ok(Some(c.replace(&mut i.player_hit[n], a.player_hit[n], vol, true)?))
            }
            2 => self.arm_item(c),
            3 => {
                let mut vol = vol;
                let num = c.num;
                if (20..=54).contains(&num) {
                    vol *= 0.5;
                }
                if num == 57 && c.playing(i.npc_hit[at(a.npc_hit.len(), num)?]) {
                    return Err(Skip::Busy);
                }
                if num == 57 {
                    vol *= 0.6;
                }
                if num == 55 || num == 56 {
                    vol *= 0.5;
                }
                let n = at(a.npc_hit.len(), num)?;
                let p = c.replace(&mut i.npc_hit[n], a.npc_hit[n], vol, true)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            4 => {
                let mut vol = vol;
                let num = c.num;
                if (23..=57).contains(&num) {
                    vol *= 0.5;
                }
                if num == 61 {
                    vol *= 0.6;
                }
                if num == 62 {
                    vol *= 0.6;
                }
                if num == 10 && c.playing(i.npc_killed[at(a.npc_killed.len(), num)?]) {
                    return Err(Skip::Busy);
                }
                let n = at(a.npc_killed.len(), num)?;
                let p = c.replace(&mut i.npc_killed[n], a.npc_killed[n], vol, false)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            5 => Ok(Some(c.replace(&mut i.player_killed, a.player_killed, vol, true)?)),
            6 => {
                let p = c.replace(&mut i.grass, a.grass, vol, true)?;
                c.pitch_draw(&p, -30, 31, 0.01);
                Ok(Some(p))
            }
            7 => {
                let p = c.replace(&mut i.grab, a.grab, vol, true)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            8 => {
                let p = c.replace(&mut i.door_open, a.door_open, vol, true)?;
                c.pitch_draw(&p, -20, 21, 0.01);
                Ok(Some(p))
            }
            9 => {
                let p = c.replace(&mut i.door_closed, a.door_closed, vol, true)?;
                c.pitch_draw(&p, -20, 21, 0.01);
                Ok(Some(p))
            }
            10 => Ok(Some(c.replace(&mut i.menu_open, a.menu_open, vol, true)?)),
            11 => Ok(Some(c.replace(&mut i.menu_close, a.menu_close, vol, true)?)),
            12 => {
                if c.env.allow_input_processing {
                    Ok(Some(c.replace(&mut i.menu_tick, a.menu_tick, vol, true)?))
                } else {
                    Ok(None)
                }
            }
            13 => Ok(Some(c.replace(&mut i.shatter, a.shatter, vol, true)?)),
            14 => {
                // `switch (Style)`: the argument, not `num`.
                let n = match c.style {
                    542 => 7,
                    489 | 586 => c.rng.next_range(21, 24),
                    _ => c.rng.next_int(3),
                };
                let n = at(a.zombie.len(), n)?;
                Ok(Some(c.replace(&mut i.zombie[n], a.zombie[n], vol * 0.4, false)?))
            }
            15 => {
                let mut num18 = 1.0f32;
                if c.num == 4 {
                    c.num = 1;
                    num18 = 0.25;
                }
                let n = at(a.roar.len(), c.num)?;
                if c.stopped_or_null(i.roar[n]) {
                    Ok(Some(c.replace(&mut i.roar[n], a.roar[n], vol * num18, false)?))
                } else {
                    Ok(None)
                }
            }
            16 => {
                let p = c.replace(&mut i.double_jump, a.double_jump, vol, true)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            17 => {
                let p = c.replace(&mut i.run, a.run, vol, true)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            18 => Ok(Some(c.replace(&mut i.coins, a.coins, vol, false)?)),
            19 => {
                let num = c.num;
                let n = at(a.splash.len(), num)?;
                if !c.stopped_or_null(i.splash[n]) {
                    return Ok(None);
                }
                let h = a.splash[n].ok_or(Skip::Thrown)?;
                let id = c.be.create(h).ok_or(Skip::Thrown)?;
                i.splash[n] = Some(id);
                let mut vol = vol;
                if num == 2 || num == 3 {
                    vol *= 0.75;
                }
                if num == 4 || num == 5 {
                    vol *= 0.75;
                    let r = c.rng.next_range(-20, 1);
                    c.be.set_pitch(id, r as f32 * 0.01);
                } else {
                    let r = c.rng.next_range(-10, 11);
                    c.be.set_pitch(id, r as f32 * 0.01);
                }
                c.be.set_volume(id, vol);
                c.be.set_pan(id, c.pan);
                let p = Pending { id, handle: h, volume: vol };
                let selected = match num {
                    4 => c.stopped_or_null(i.splash[5]),
                    5 => c.stopped_or_null(i.splash[4]),
                    _ => true,
                };
                Ok(selected.then_some(p))
            }
            20 => {
                let n = c.rng.next_int(3);
                let n = at(a.female_hit.len(), n)?;
                Ok(Some(c.replace(&mut i.female_hit[n], a.female_hit[n], vol, true)?))
            }
            _ => Ok(None),
        }
    }

    /// Arm 2, the item sounds (lines 519-648).
    fn arm_item(&mut self, c: &mut PlayCtx) -> ArmResult {
        let a = &self.assets;
        let i = &mut self.inst;
        let mut num = c.num;
        let mut num2 = c.vol;
        if num == 176 {
            num2 *= 0.9;
        }
        if num == 129 {
            num2 *= 0.6;
        }
        if num == 123 {
            num2 *= 0.5;
        }
        if num == 124 || num == 125 {
            num2 *= 0.65;
        }
        if num == 116 {
            num2 *= 0.5;
        }
        match num {
            1 => {
                let r = c.rng.next_int(3);
                if r == 1 {
                    num = 18;
                }
                if r == 2 {
                    num = 19;
                }
            }
            53 | 55 => {
                num2 *= 0.75;
                if num == 55 {
                    num2 *= 0.75;
                }
                if c.playing(i.item[at(a.item.len(), num)?]) {
                    return Err(Skip::Busy);
                }
            }
            37 => num2 *= 0.5,
            52 => num2 *= 0.35,
            157 => num2 *= 0.7,
            158 => num2 *= 0.8,
            210 => num2 *= 0.35,
            _ => {}
        }
        c.num = num;
        match num {
            159 => {
                if c.playing(i.item[at(a.item.len(), num)?]) {
                    return Err(Skip::Busy);
                }
                num2 *= 0.75;
            }
            9 | 10 | 24 | 26 | 34 | 43 | 103 | 156 | 162 | 205 => {}
            _ => {
                if let Some(old) = i.item[at(a.item.len(), num)?] {
                    c.be.stop(old, true);
                }
            }
        }
        let n = at(a.item.len(), num)?;
        let mut p = c.replace(&mut i.item[n], a.item[n], num2, false)?;
        match num {
            53 => c.pitch_draw(&p, -20, -11, 0.02),
            55 => {
                let r = c.rng.next_range(-20, -11);
                c.be.set_pitch(p.id, (-r) as f32 * 0.02);
            }
            132 => c.pitch_draw(&p, -20, 21, 0.001),
            153 => c.pitch_draw(&p, -50, 51, 0.003),
            156 => {
                c.pitch_draw(&p, -50, 51, 0.002);
                p.volume *= 0.6;
                c.be.set_volume(p.id, p.volume);
            }
            192 => c.be.set_pitch(p.id, c.env.kite_sound_pitch),
            _ => c.pitch_draw(&p, -6, 7, 0.01),
        }
        if num == 26 || num == 35 || num == 47 {
            p.volume = num2 * 0.75;
            c.be.set_volume(p.id, p.volume);
            c.be.set_pitch(p.id, c.env.music_pitch);
        }
        if num == 169 {
            let cur = c.be.pitch(p.id);
            c.be.set_pitch(p.id, cur - 0.8);
        }
        Ok(Some(p))
    }

    /// Part B's arms need the same `PlayCtx`; see `legacy_player_b.rs`.
    pub fn sink<'a>(&'a mut self, be: &'a mut dyn AudioBackend, rng: &'a mut dyn AudioRandom, env: &'a LegacyEnv) -> LegacySink<'a> {
        LegacySink { player: self, be, rng, env }
    }
}

/// What `play_inner` hands back (private to the module family).
pub(crate) struct Played {
    pub id: InstanceId,
    pub handle: SoundHandle,
    pub index: i32,
}

/// The [`LegacySoundSink`] the engine forwards to: the player with the backend, the random stream and the env of
/// the moment bound for the length of one call. (The decision log and the instance arrays stay in the player.)
pub struct LegacySink<'a> {
    player: &'a mut LegacySoundPlayer,
    be: &'a mut dyn AudioBackend,
    rng: &'a mut dyn AudioRandom,
    env: &'a LegacyEnv,
}

impl LegacySoundSink for LegacySink<'_> {
    fn play_sound(&mut self, call: &LegacyPlayCall) -> Option<InstanceId> {
        self.player.play_sound(self.be, self.rng, self.env, &SoundRequest::from(call))
    }
    fn stop_ambient_sounds(&mut self) {
        self.player.stop_ambient_sounds(self.be);
    }
    fn reload(&mut self) {
        self.player.create_all_sound_instances(self.be);
    }
}

impl TrackableSounds for LegacySoundPlayer {
    fn trackable_sound(&self, style_id: i32) -> Option<SoundHandle> {
        self.get_trackable_sound_by_style_id(style_id)
    }
}

/// Test support shared by the part A and part B tests.
#[cfg(test)]
pub(crate) mod testkit {
    use super::*;
    use crate::backend::fake::{Call, FakeBackend};
    use std::collections::VecDeque;

    /// One logged draw: `Next(max)` or `Next(min, max)`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Draw {
        Int(i32),
        Range(i32, i32),
    }

    /// A scripted random stream: each draw pops the next value (and must be inside the asked range); an empty queue
    /// panics, so an unexpected extra draw fails the test. Pins the draw count, order and ranges.
    #[derive(Default)]
    pub struct Script {
        pub q: VecDeque<i32>,
        pub draws: Vec<Draw>,
    }

    impl AudioRandom for Script {
        fn next_int(&mut self, max: i32) -> i32 {
            let v = self.q.pop_front().expect("unexpected draw Next(max)");
            assert!(v >= 0 && v < max, "scripted {v} outside Next({max})");
            self.draws.push(Draw::Int(max));
            v
        }
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            let v = self.q.pop_front().expect("unexpected draw Next(min, max)");
            assert!(v >= min && v < max, "scripted {v} outside Next({min}, {max})");
            self.draws.push(Draw::Range(min, max));
            v
        }
        fn next_float(&mut self) -> f32 {
            panic!("the legacy player never draws a float");
        }
    }

    pub struct Rig {
        pub be: FakeBackend,
        pub pl: LegacySoundPlayer,
        pub env: LegacyEnv,
        pub rng: Script,
    }

    impl Rig {
        /// A player over the vanilla registry with `CreateAllSoundInstances` done and the backend log cleared.
        pub fn new() -> Rig {
            let mut be = FakeBackend::default();
            let mut pl = LegacySoundPlayer::new(&SoundRegistry::vanilla());
            pl.create_all_sound_instances(&mut be);
            be.log.clear();
            pl.set_logging(true);
            Rig { be, pl, env: LegacyEnv::default(), rng: Script::default() }
        }

        pub fn draws(&mut self, d: &[i32]) {
            self.rng.q = d.iter().copied().collect();
            self.rng.draws.clear();
        }

        pub fn play(&mut self, r: SoundRequest) -> Option<InstanceId> {
            self.pl.play_sound(&mut self.be, &mut self.rng, &self.env, &r)
        }

        /// The asset name of an instance.
        pub fn asset_of(&self, id: InstanceId) -> String {
            self.pl.asset_name(self.be.get(id).sound).unwrap().to_string()
        }

        pub fn last(&mut self) -> DecisionRecord {
            self.pl.take_log().pop().unwrap()
        }

        pub fn calls(&self) -> &[Call] {
            &self.be.log
        }
    }

    pub fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    pub fn req(ty: i32, style: i32) -> SoundRequest {
        SoundRequest { style, ..SoundRequest::new(ty) }
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::*;
    use super::*;
    use crate::backend::fake::Call;

    /// (type, style, scripted draws, asset, volume, pitch, draw log)
    type Row = (i32, i32, &'static [i32], &'static str, f32, f32, &'static [Draw]);

    use super::testkit::Draw::{Int, Range};

    /// Every arm 0..=20 with a fixed random sequence: the asset chosen, the volume and the pitch, and the draw
    /// order (type, range) the arm makes.
    #[test]
    fn arms_0_to_20_table() {
        let rows: &[Row] = &[
            (0, 1, &[2, 5], "Sounds/Dig_2", 1.0, 0.05, &[Int(3), Range(-10, 11)]),
            (1, 1, &[1], "Sounds/Player_Hit_1", 1.0, 0.0, &[Int(3)]),
            (2, 5, &[3], "Sounds/Item_5", 1.0, 0.03, &[Range(-6, 7)]),
            (2, 1, &[1, 2], "Sounds/Item_18", 1.0, 0.02, &[Int(3), Range(-6, 7)]),
            (2, 1, &[2, -4], "Sounds/Item_19", 1.0, -0.04, &[Int(3), Range(-6, 7)]),
            (2, 1, &[0, 0], "Sounds/Item_1", 1.0, 0.0, &[Int(3), Range(-6, 7)]),
            (2, 176, &[0], "Sounds/Item_176", 0.9, 0.0, &[Range(-6, 7)]),
            (2, 129, &[0], "Sounds/Item_129", 0.6, 0.0, &[Range(-6, 7)]),
            (2, 123, &[0], "Sounds/Item_123", 0.5, 0.0, &[Range(-6, 7)]),
            (2, 124, &[0], "Sounds/Item_124", 0.65, 0.0, &[Range(-6, 7)]),
            (2, 116, &[0], "Sounds/Item_116", 0.5, 0.0, &[Range(-6, 7)]),
            (2, 53, &[-15], "Sounds/Item_53", 0.75, -0.3, &[Range(-20, -11)]),
            (2, 55, &[-15], "Sounds/Item_55", 0.5625, 0.3, &[Range(-20, -11)]),
            (2, 37, &[0], "Sounds/Item_37", 0.5, 0.0, &[Range(-6, 7)]),
            (2, 52, &[0], "Sounds/Item_52", 0.35, 0.0, &[Range(-6, 7)]),
            (2, 157, &[0], "Sounds/Item_157", 0.7, 0.0, &[Range(-6, 7)]),
            (2, 158, &[0], "Sounds/Item_158", 0.8, 0.0, &[Range(-6, 7)]),
            (2, 210, &[0], "Sounds/Item_210", 0.35, 0.0, &[Range(-6, 7)]),
            (2, 132, &[10], "Sounds/Item_132", 1.0, 0.01, &[Range(-20, 21)]),
            (2, 153, &[10], "Sounds/Item_153", 1.0, 0.03, &[Range(-50, 51)]),
            (2, 156, &[10], "Sounds/Item_156", 0.6, 0.02, &[Range(-50, 51)]),
            (2, 159, &[0], "Sounds/Item_159", 0.75, 0.0, &[Range(-6, 7)]),
            (2, 192, &[], "Sounds/Item_192", 1.0, 0.0, &[]),
            (2, 26, &[3], "Sounds/Item_26", 0.75, 0.0, &[Range(-6, 7)]),
            (2, 169, &[0], "Sounds/Item_169", 1.0, -0.8, &[Range(-6, 7)]),
            (3, 1, &[-3], "Sounds/NPC_Hit_1", 1.0, -0.03, &[Range(-10, 11)]),
            (3, 20, &[0], "Sounds/NPC_Hit_20", 0.5, 0.0, &[Range(-10, 11)]),
            (3, 55, &[0], "Sounds/NPC_Hit_55", 0.5, 0.0, &[Range(-10, 11)]),
            (3, 57, &[0], "Sounds/NPC_Hit_57", 0.6, 0.0, &[Range(-10, 11)]),
            (4, 1, &[4], "Sounds/NPC_Killed_1", 1.0, 0.04, &[Range(-10, 11)]),
            (4, 30, &[0], "Sounds/NPC_Killed_30", 0.5, 0.0, &[Range(-10, 11)]),
            (4, 61, &[0], "Sounds/NPC_Killed_61", 0.6, 0.0, &[Range(-10, 11)]),
            (5, 1, &[], "Sounds/Player_Killed", 1.0, 0.0, &[]),
            (6, 1, &[10], "Sounds/Grass", 1.0, 0.1, &[Range(-30, 31)]),
            (7, 1, &[-10], "Sounds/Grab", 1.0, -0.1, &[Range(-10, 11)]),
            (8, 1, &[20], "Sounds/Door_Opened", 1.0, 0.2, &[Range(-20, 21)]),
            (9, 1, &[-20], "Sounds/Door_Closed", 1.0, -0.2, &[Range(-20, 21)]),
            (10, 1, &[], "Sounds/Menu_Open", 1.0, 0.0, &[]),
            (11, 1, &[], "Sounds/Menu_Close", 1.0, 0.0, &[]),
            (12, 1, &[], "Sounds/Menu_Tick", 1.0, 0.0, &[]),
            (13, 1, &[], "Sounds/Shatter", 1.0, 0.0, &[]),
            (14, 1, &[1], "Sounds/Zombie_1", 0.4, 0.0, &[Int(3)]),
            (14, 542, &[], "Sounds/Zombie_7", 0.4, 0.0, &[]),
            (14, 489, &[22], "Sounds/Zombie_22", 0.4, 0.0, &[Range(21, 24)]),
            (14, 586, &[23], "Sounds/Zombie_23", 0.4, 0.0, &[Range(21, 24)]),
            (15, 2, &[], "Sounds/Roar_2", 1.0, 0.0, &[]),
            (15, 4, &[], "Sounds/Roar_1", 0.25, 0.0, &[]),
            (16, 1, &[5], "Sounds/Double_Jump", 1.0, 0.05, &[Range(-10, 11)]),
            (17, 1, &[-5], "Sounds/Run", 1.0, -0.05, &[Range(-10, 11)]),
            (18, 1, &[], "Sounds/Coins", 1.0, 0.0, &[]),
            (19, 0, &[3], "Sounds/Splash_0", 1.0, 0.03, &[Range(-10, 11)]),
            (19, 2, &[3], "Sounds/Splash_2", 0.75, 0.03, &[Range(-10, 11)]),
            (19, 4, &[-10], "Sounds/Splash_4", 0.75, -0.1, &[Range(-20, 1)]),
            (19, 5, &[0], "Sounds/Splash_5", 0.75, 0.0, &[Range(-20, 1)]),
            (20, 1, &[2], "Sounds/Female_Hit_2", 1.0, 0.0, &[Int(3)]),
        ];
        for &(ty, style, draws, asset, vol, pitch, log) in rows {
            let mut r = Rig::new();
            r.draws(draws);
            let id = r.play(req(ty, style)).unwrap_or_else(|| panic!("type {ty} style {style}: no sound"));
            assert_eq!(r.asset_of(id), asset, "type {ty} style {style}");
            let rec = r.last();
            let Outcome::Played { volume: v, pitch: p, pan, .. } = rec.outcome else { panic!("not played") };
            assert!(close(v, vol), "type {ty} style {style}: volume {v} != {vol}");
            assert!(close(p, pitch), "type {ty} style {style}: pitch {p} != {pitch}");
            assert_eq!(pan, 0.0);
            assert_eq!(r.rng.draws, log, "type {ty} style {style}: draw order");
            assert!(r.rng.q.is_empty(), "type {ty} style {style}: unused draws");
            assert_eq!(r.be.get(id).state, InstanceState::Playing);
        }
    }

    #[test]
    fn item_arm_env_values_and_call_order() {
        let mut r = Rig::new();
        r.env.kite_sound_pitch = 0.25;
        r.env.music_pitch = -0.5;
        r.draws(&[]);
        let id = r.play(req(2, 192)).unwrap();
        assert!(close(r.be.get(id).pitch, 0.25));
        // Item 26 (the harp): volume x0.75 and the music pitch, after the drawn pitch; the call order is pinned.
        r.draws(&[3]);
        r.be.log.clear();
        let id = r.play(req(2, 26)).unwrap();
        assert_eq!(
            r.be.log,
            vec![
                Call::Create(r.be.get(id).sound, id),
                Call::Volume(id, 1.0),
                Call::Pan(id, 0.0),
                Call::Pitch(id, 0.03),
                Call::Volume(id, 0.75),
                Call::Pitch(id, -0.5),
                Call::Pitch(id, -0.5),
                Call::Volume(id, 0.75),
                Call::Play(id),
            ]
        );
    }

    #[test]
    fn splash_order_is_pitch_volume_pan() {
        let mut r = Rig::new();
        r.draws(&[4]);
        let id = r.play(req(19, 3)).unwrap();
        let log: Vec<_> = r.be.log.iter().filter(|c| !matches!(c, Call::Play(_))).cloned().collect();
        assert_eq!(log, vec![Call::Create(r.be.get(id).sound, id), Call::Pitch(id, 0.04), Call::Volume(id, 0.75), Call::Pan(id, 0.0), Call::Pitch(id, 0.04), Call::Volume(id, 0.75)]);
    }

    /// The instance caps: arms that refuse while the same sound is still playing.
    #[test]
    fn instance_caps() {
        // (type, style, draws for the first play, draws for the second, second result is None)
        let rows: &[(i32, i32, &[i32], &[i32], bool)] = &[
            (2, 53, &[-15], &[-15], true),
            (2, 55, &[-15], &[-15], true),
            (2, 159, &[0], &[0], true),
            (2, 5, &[0], &[0], false),
            (3, 57, &[0], &[0], true),
            (3, 56, &[0], &[0], false),
            (4, 10, &[0], &[0], true),
            (4, 9, &[0], &[0], false),
            (15, 2, &[], &[], true),
            (19, 2, &[0], &[0], true),
        ];
        for &(ty, style, d1, d2, none) in rows {
            let mut r = Rig::new();
            r.draws(d1);
            assert!(r.play(req(ty, style)).is_some(), "first {ty}/{style}");
            r.draws(d2);
            let second = r.play(req(ty, style));
            assert_eq!(second.is_none(), none, "second {ty}/{style}");
            if none {
                assert!(r.rng.draws.len() <= d2.len());
                assert!(matches!(r.last().outcome, Outcome::Skipped(Skip::Busy | Skip::NoInstance)));
            }
        }
    }

    #[test]
    fn splash_4_and_5_exclude_each_other() {
        let mut r = Rig::new();
        r.draws(&[-5]);
        let a = r.play(req(19, 4)).unwrap();
        r.draws(&[-5]);
        assert!(r.play(req(19, 5)).is_none(), "5 is created and set up but not played while 4 plays");
        assert_eq!(r.be.get(a).state, InstanceState::Playing);
        assert_eq!(r.pl.inst.splash[5].map(|i| r.be.get(i).state), Some(InstanceState::Stopped));
    }

    #[test]
    fn menu_tick_needs_input_focus() {
        let mut r = Rig::new();
        r.env.allow_input_processing = false;
        assert!(r.play(req(12, 1)).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::NoInstance));
        r.env.allow_input_processing = true;
        assert!(r.play(req(12, 1)).is_some());
    }

    #[test]
    fn replacing_stops_the_old_instance() {
        let mut r = Rig::new();
        r.draws(&[0, 0]);
        let a = r.play(req(0, 1)).unwrap();
        r.draws(&[0, 0]);
        let b = r.play(req(0, 1)).unwrap();
        assert_ne!(a, b);
        assert!(r.be.log.contains(&Call::Stop(a, true)));
        assert_eq!(r.be.get(a).state, InstanceState::Stopped);
        // Arm 4 (NPC killed) never stops the old instance.
        r.draws(&[0]);
        let k1 = r.play(req(4, 1)).unwrap();
        r.draws(&[0]);
        let _k2 = r.play(req(4, 1)).unwrap();
        assert_eq!(r.be.get(k1).state, InstanceState::Playing);
    }

    #[test]
    fn faults_are_skips_not_panics() {
        let mut r = Rig::new();
        // Item 0 has no asset, 9999 is out of the array: C# throws and catch returns null.
        for style in [0, 9999, -1] {
            r.draws(&[]);
            assert!(r.play(req(2, style)).is_none());
            assert_eq!(r.last().outcome, Outcome::Skipped(Skip::Thrown), "item {style}");
        }
        r.draws(&[]);
        assert!(r.play(req(3, 0)).is_none());
        assert!(r.be.log.is_empty());
    }

    #[test]
    fn prologue_rules() {
        let mut r = Rig::new();
        // Dedicated server.
        r.env.ded_serv = true;
        assert!(r.play(req(10, 1)).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::DedServ));
        r.env.ded_serv = false;
        // Sound volume 0 silences everything outside 30-35.
        r.env.volumes.sound = 0.0;
        assert!(r.play(req(10, 1)).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::SoundVolumeZero));
        r.env.volumes.sound = 0.5;
        let id = r.play(req(10, 1)).unwrap();
        assert!(close(r.be.get(id).volume, 0.5));
        // volumeScale multiplies after the arm; pitchOffset adds to the arm's pitch and clamps to -1..1.
        r.env.volumes.sound = 1.0;
        r.draws(&[10]);
        let id = r.play(SoundRequest { volume_scale: 0.5, pitch_offset: 2.0, ..req(7, 1) }).unwrap();
        assert!(close(r.be.get(id).volume, 0.5));
        assert!(close(r.be.get(id).pitch, 1.0));
        r.draws(&[10]);
        let id = r.play(SoundRequest { pitch_offset: -0.25, ..req(7, 1) }).unwrap();
        assert!(close(r.be.get(id).pitch, -0.15));
    }

    #[test]
    fn the_sound_of_a_mod_plays_by_its_number() {
        let mut r = Rig::new();
        r.env.listener.camera_center = Vec2::new(1000.0, 500.0);
        let id = r.play(SoundRequest { x: 2250, y: 500, volume_scale: 0.5, pitch_offset: 0.25, ..req(FIRST_MOD_SOUND + 3, 1) }).unwrap();
        assert!(close(r.be.get(id).volume, 0.25) && close(r.be.get(id).pitch, 0.25));
        assert_eq!(r.be.get(id).sound, SoundHandle(MOD_SOUND | 3));
    }

    #[test]
    fn positioned_sounds_attenuate_and_pan() {
        let mut r = Rig::new();
        r.env.listener.camera_center = Vec2::new(1000.0, 500.0);
        // 1250 px right of the camera: volume 1 - 1250/2500 = 0.5, pan 1250/960 clamped to 1.
        let id = r.play(SoundRequest { x: 2250, y: 500, ..req(10, 1) }).unwrap();
        assert!(close(r.be.get(id).volume, 0.5));
        assert!(close(r.be.get(id).pan, 1.0));
        // 480 px left: pan -0.5, volume 1 - 480/2500.
        let id = r.play(SoundRequest { x: 520, y: 500, ..req(10, 1) }).unwrap();
        assert!(close(r.be.get(id).pan, -0.5));
        assert!(close(r.be.get(id).volume, 1.0 - 480.0 / 2500.0));
        // At or beyond 2500 px: nothing.
        assert!(r.play(SoundRequest { x: 3500, y: 500, ..req(10, 1) }).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::OutOfRange));
        // x or y of -1 means a global sound: no attenuation, no pan.
        let id = r.play(SoundRequest { x: -1, y: 500, ..req(10, 1) }).unwrap();
        assert!(close(r.be.get(id).volume, 1.0) && close(r.be.get(id).pan, 0.0));
        // World loading and the server mode only stop positioned sounds.
        r.env.generating_or_loading_world = true;
        assert!(r.play(SoundRequest { x: 1000, y: 500, ..req(10, 1) }).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::WorldLoading));
        assert!(r.play(req(10, 1)).is_some());
        r.env.generating_or_loading_world = false;
        r.env.net_mode = 2;
        assert!(r.play(SoundRequest { x: 1000, y: 500, ..req(10, 1) }).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::NetServer));
    }

    #[test]
    fn asset_tables_and_instances() {
        let reg = SoundRegistry::vanilla();
        let pl = LegacySoundPlayer::new(&reg);
        let names = pl.asset_names();
        assert_eq!(names[0], "Sounds/Mech_0");
        assert!(names.iter().any(|n| n == "Sounds/Item_210"));
        assert!(!names.iter().any(|n| n == "Sounds/Item_0" || n == "Sounds/NPC_Hit_0" || n == "Sounds/NPC_Killed_0"));
        assert!(names.iter().any(|n| n == "Sounds/NPC_Killed_68"));
        assert_eq!(pl.assets.trackable.len(), reg.trackable_count());
        assert_eq!(names.last().unwrap(), &format!("Sounds/Custom/{}", reg.trackable_path(reg.trackable_count() - 1).unwrap()));
        // Names are unique outside the trackable list (vanilla lists `player_hit_balloon` twice there).
        let first_trackable = names.len() - reg.trackable_count();
        let mut sorted = names[..first_trackable].to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), first_trackable);
        // Reload makes the instances (with the pixie, splash 0 and double jump quirks) and the next one disposes them.
        let mut be = crate::backend::fake::FakeBackend::default();
        let mut pl = pl;
        pl.create_all_sound_instances(&mut be);
        let n = be.inst.len();
        assert_eq!(pl.asset_name(be.get(pl.inst.pixie.unwrap()).sound), Some("Sounds/Grab"));
        assert_eq!(pl.asset_name(be.get(pl.inst.splash[0].unwrap()).sound), Some("Sounds/Roar_0"));
        assert_eq!(pl.asset_name(be.get(pl.inst.double_jump.unwrap()).sound), Some("Sounds/Roar_0"));
        assert_eq!(pl.asset_name(be.get(pl.inst.moonlord_cry.unwrap()).sound), Some("Sounds/NPC_Killed_10"));
        assert!(pl.inst.item[0].is_none() && pl.inst.splash[2].is_none());
        pl.create_all_sound_instances(&mut be);
        assert_eq!(be.inst.iter().take(n).filter(|i| i.disposed).count(), n);
    }

    #[test]
    fn sink_forwards_and_log_records() {
        use crate::backend::LegacySoundSink;
        let mut r = Rig::new();
        r.draws(&[1]);
        let call = LegacyPlayCall { sound_id: 1, x: -1, y: -1, style: 1, volume_scale: 1.0, pitch_offset: 0.0 };
        let id = r.pl.sink(&mut r.be, &mut r.rng, &r.env).play_sound(&call).unwrap();
        let rec = r.last();
        assert_eq!(rec.request, SoundRequest::from(&call));
        assert!(matches!(rec.outcome, Outcome::Played { instance, index: 1, .. } if instance == id));
    }
}
