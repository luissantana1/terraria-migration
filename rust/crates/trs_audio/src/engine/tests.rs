use std::sync::Arc;

use super::*;
use crate::backend::AudioBackend;
use crate::backend::fake::{Call, FakeBackend, FakeTable, SeededRandom};
use crate::backend::{AudioRandom, InstanceState, SoundHandle};
use crate::env::{FrameEnv, Listener, ProjectileView, TrackerWorld, Volumes};
use crate::ids::SoundType;
use crate::styles::{CustomSoundStyle, LegacyPlayCall, SoundStyle};
use crate::tracked::{ProjectileAudioTracker, VampireSizzleTracker};
use std::cell::Cell;

struct World {
    menu: Cell<bool>,
    vampire: Cell<bool>,
    scorch: Cell<i32>,
    proj: Cell<Option<ProjectileView>>,
}

impl World {
    fn new() -> World {
        World { menu: Cell::new(false), vampire: Cell::new(true), scorch: Cell::new(5), proj: Cell::new(None) }
    }
}

impl TrackerWorld for World {
    fn game_menu(&self) -> bool {
        self.menu.get()
    }
    fn vampire_seed(&self) -> bool {
        self.vampire.get()
    }
    fn sun_scorch_counter(&self, _: usize) -> i32 {
        self.scorch.get()
    }
    fn projectile(&self, _: usize) -> Option<ProjectileView> {
        self.proj.get()
    }
}

fn listener() -> Listener {
    Listener {
        camera_center: Vec2::new(1000.0, 1000.0),
        max_world_view_x: 1920,
        screen_position: Vec2::new(0.0, 0.0),
        screen_width: 2000,
        screen_height: 2000,
    }
}

fn env(world: &World) -> FrameEnv<'_> {
    FrameEnv { listener: listener(), volumes: Volumes::default(), pause_sounds: false, ded_serv: false, world }
}

struct Rig {
    be: FakeBackend,
    rng: SeededRandom,
    table: FakeTable,
}

impl Rig {
    fn new() -> Rig {
        Rig { be: FakeBackend::default(), rng: SeededRandom(0x1234_5678_9abc_def1), table: FakeTable { limit: 400 } }
    }
    fn io<'a>(&'a mut self, env: &'a FrameEnv<'a>) -> AudioIo<'a> {
        AudioIo { backend: &mut self.be, rng: &mut self.rng, sounds: &self.table, env }
    }
}

fn style(vol: f32, var: f32, max: i32, ty: SoundType) -> StyleRef {
    Arc::new(LegacySoundStyle::new(42, 7, ty, max).with_volume(vol).with_pitch_variance(var))
}

#[test]
fn volume_pan_rule_and_call_order() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(0.8, 0.0, 0, SoundType::Sound);
    // 1250 px to the right of the camera and 0 above: 1 - 1250/2500 = 0.5.
    let id = eng.play_tracked_sound(&st, Vec2::new(2250.0, 1000.0), SoundPlayOverrides::default(), &mut r.io(&e));
    assert!(id.is_valid());
    let inst = eng.sound_player.get_active_sound(id).unwrap().instance().unwrap();
    let i = r.be.get(inst);
    assert!((i.volume - 0.4).abs() < 1e-6, "{}", i.volume);
    assert_eq!(i.pan, 1.0, "1250/960 clamps to 1");
    assert_eq!(i.state, InstanceState::Playing);
    // The first calls follow the C# order: create, pitch, (pan, volume), play, then Update (pan, volume, pitch).
    assert!(matches!(r.be.log[0], Call::Create(SoundHandle(1007), _)));
    assert!(matches!(r.be.log[1], Call::Pitch(..)));
    assert!(matches!(r.be.log[2], Call::Pan(..)));
    assert!(matches!(r.be.log[3], Call::Volume(..)));
    assert!(matches!(r.be.log[4], Call::Play(..)));
    assert!(matches!(r.be.log[5], Call::Pan(..)));
    assert!(matches!(r.be.log[6], Call::Volume(..)));
    assert!(matches!(r.be.log[7], Call::Pitch(..)));
    assert_eq!(r.be.log.len(), 8);
    assert_eq!(eng.gc.len(), 1);
}

#[test]
fn pan_scales_with_dx_and_distance_uses_both_axes() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(1.0, 0.0, 0, SoundType::Sound);
    // dx = -480 gives pan -0.5; dy = 640 gives length 800: 1 - 800/2500 = 0.68.
    let id = eng.play_tracked_sound(&st, Vec2::new(520.0, 1640.0), SoundPlayOverrides::default(), &mut r.io(&e));
    let inst = eng.sound_player.get_active_sound(id).unwrap().instance().unwrap();
    assert!((r.be.get(inst).pan + 0.5).abs() < 1e-6);
    assert!((r.be.get(inst).volume - 0.68).abs() < 1e-5);
    // Beyond the attenuation distance: silent but still tracked and playing.
    let id2 = eng.play_tracked_sound(&st, Vec2::new(4000.0, 1000.0), SoundPlayOverrides::default(), &mut r.io(&e));
    let inst2 = eng.sound_player.get_active_sound(id2).unwrap().instance().unwrap();
    assert_eq!(r.be.get(inst2).volume, 0.0);
}

#[test]
fn type_settings_and_overrides() {
    let w = World::new();
    let mut e = env(&w);
    e.volumes = Volumes { sound: 0.5, ambient: 0.25, music: 0.1 };
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let at = Vec2::new(1000.0, 1000.0);
    let cases = [(SoundType::Sound, 0.5), (SoundType::Ambient, 0.25), (SoundType::Music, 0.1)];
    for (ty, want) in cases {
        let st = style(1.0, 0.0, 0, ty);
        let id = eng.play_tracked_sound(&st, at, SoundPlayOverrides::default(), &mut r.io(&e));
        let inst = eng.sound_player.get_active_sound(id).unwrap().instance().unwrap();
        assert!((r.be.get(inst).volume - want).abs() < 1e-6);
    }
    let st = style(1.0, 0.0, 0, SoundType::Sound);
    let id = eng.play_tracked_sound(&st, at, SoundPlayOverrides { volume: Some(0.5) }, &mut r.io(&e));
    let inst = eng.sound_player.get_active_sound(id).unwrap().instance().unwrap();
    assert!((r.be.get(inst).volume - 0.25).abs() < 1e-6);
}

#[test]
fn global_sound_has_no_pan_or_distance() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(0.6, 0.0, 0, SoundType::Sound);
    let id = eng.play_tracked_global(&st, &mut r.io(&e));
    let a = eng.sound_player.get_active_sound(id).unwrap();
    assert!(a.is_global);
    let inst = a.instance().unwrap();
    assert!((r.be.get(inst).volume - 0.6).abs() < 1e-6);
    assert!(!r.be.log.iter().any(|c| matches!(c, Call::Pan(..))));
}

#[test]
fn instance_cap_and_range_and_untrackable() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(1.0, 0.0, 2, SoundType::Sound);
    let at = Vec2::new(1000.0, 1000.0);
    let a = eng.play_tracked_sound(&st, at, SoundPlayOverrides::default(), &mut r.io(&e));
    let b = eng.play_tracked_sound(&st, at, SoundPlayOverrides::default(), &mut r.io(&e));
    assert!(a.is_valid() && b.is_valid());
    assert!(!eng.play_tracked_sound(&st, at, SoundPlayOverrides::default(), &mut r.io(&e)).is_valid(), "cap 2");
    // A finished one frees a place on the next count.
    let ia = eng.sound_player.get_active_sound(a).unwrap().instance().unwrap();
    r.be.finish(ia);
    assert!(eng.play_tracked_sound(&st, at, SoundPlayOverrides::default(), &mut r.io(&e)).is_valid());
    // Out of range: screen centre (1000,1000), more than 10000 px away.
    let far = eng.play_tracked_sound(&style(1.0, 0.0, 0, SoundType::Sound), Vec2::new(11001.0, 1000.0), SoundPlayOverrides::default(), &mut r.io(&e));
    assert!(!far.is_valid());
    // Not trackable (sound id 5): nothing.
    let plain: StyleRef = Arc::new(LegacySoundStyle::new(5, 0, SoundType::Sound, 0));
    assert!(!eng.play_tracked_sound(&plain, at, SoundPlayOverrides::default(), &mut r.io(&e)).is_valid());
    // Dedicated server and unsupported audio.
    let mut e2 = env(&w);
    e2.ded_serv = true;
    assert!(!eng.play_tracked_sound(&st, at, SoundPlayOverrides::default(), &mut r.io(&e2)).is_valid());
    let mut off = SoundEngine::new(false);
    assert!(!off.play_tracked_global(&st, &mut r.io(&e)).is_valid());
}

#[test]
fn position_updates_reach_the_instance_on_update() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(1.0, 0.0, 0, SoundType::Sound);
    let id = eng.play_tracked_sound(&st, Vec2::new(1000.0, 1000.0), SoundPlayOverrides::default(), &mut r.io(&e));
    let inst = eng.sound_player.get_active_sound(id).unwrap().instance().unwrap();
    assert_eq!(r.be.get(inst).volume, 1.0);
    {
        let a = eng.sound_player.get_active_sound_mut(id).unwrap();
        a.position = Vec2::new(1000.0 + 960.0, 1000.0);
        a.pitch = 0.25;
        a.ext = 3;
    }
    eng.update(&mut r.io(&e));
    assert!((r.be.get(inst).pan - 1.0).abs() < 1e-6);
    assert!((r.be.get(inst).volume - (1.0 - 960.0 / 2500.0)).abs() < 1e-6);
    assert_eq!(r.be.get(inst).pitch, 0.25);
    assert_eq!(eng.sound_player.get_active_sound(id).unwrap().ext, 3);
}

#[test]
fn looped_sound_with_trackers() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(1.0, 0.0, 0, SoundType::Sound);
    let at = Vec2::new(1000.0, 1000.0);
    let id = eng.play_tracked_looped_sound(&st, at, Some(Box::new(VampireSizzleTracker::new(0))), SoundPlayOverrides::default(), &mut r.io(&e));
    let inst = eng.sound_player.get_active_sound(id).unwrap().instance().unwrap();
    assert!(r.be.get(inst).looped);
    // Looped play does not set the volume before Play (only the Update after it does).
    let first_vol = r.be.log.iter().position(|c| matches!(c, Call::Volume(..))).unwrap();
    let play = r.be.log.iter().position(|c| matches!(c, Call::Play(..))).unwrap();
    assert!(first_vol > play);
    eng.update(&mut r.io(&e));
    assert_eq!(eng.sound_player.tracked_count(), 1);
    // The player no longer scorches: the condition fails, stop(immediate) and removal.
    w.scorch.set(0);
    eng.update(&mut r.io(&e));
    assert!(r.be.log.contains(&Call::Stop(inst, true)));
    assert_eq!(eng.sound_player.tracked_count(), 0);
    assert!(!eng.sound_player.get_active_sound(id).is_some());
    eng.update(&mut r.io(&e));
    assert!(r.be.log.contains(&Call::Dispose(inst)), "collector disposes the stopped instance");

    // Projectile tracker: slot must be active with the same type.
    w.proj.set(Some(ProjectileView { active: true, kind: 99 }));
    let id = eng.play_tracked_looped_sound(&st, at, Some(Box::new(ProjectileAudioTracker::new(4, 99))), SoundPlayOverrides::default(), &mut r.io(&e));
    eng.update(&mut r.io(&e));
    assert!(eng.sound_player.get_active_sound(id).is_some());
    w.proj.set(Some(ProjectileView { active: true, kind: 100 }));
    eng.update(&mut r.io(&e));
    assert!(eng.sound_player.get_active_sound(id).is_none());
    // Menu kills the vampire tracker too.
    let id = eng.play_tracked_looped_sound(&st, at, Some(Box::new(VampireSizzleTracker::new(0))), SoundPlayOverrides::default(), &mut r.io(&e));
    w.scorch.set(3);
    w.menu.set(true);
    eng.update(&mut r.io(&e));
    assert!(eng.sound_player.get_active_sound(id).is_none());
}

#[test]
fn closure_condition_and_no_condition_loops_on() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(1.0, 0.0, 0, SoundType::Sound);
    let id = eng.play_tracked_looped_sound(&st, Vec2::new(1000.0, 1000.0), None, SoundPlayOverrides::default(), &mut r.io(&e));
    for _ in 0..5 {
        eng.update(&mut r.io(&e));
    }
    assert!(eng.sound_player.get_active_sound(id).is_some());
    let mut n = 0;
    let id = eng.play_tracked_looped_sound(
        &st,
        Vec2::new(1000.0, 1000.0),
        Some(Box::new(move |_: &dyn TrackerWorld| {
            n += 1;
            n < 3
        })),
        SoundPlayOverrides::default(),
        &mut r.io(&e),
    );
    // Called once in the constructor's Update, then once per tick.
    eng.update(&mut r.io(&e));
    assert!(eng.sound_player.get_active_sound(id).is_some());
    eng.update(&mut r.io(&e));
    assert!(eng.sound_player.get_active_sound(id).is_none());
}

#[test]
fn focus_loss_pauses_and_vanilla_quirk_drops_them() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(1.0, 0.0, 0, SoundType::Sound);
    let id = eng.play_tracked_global(&st, &mut r.io(&e));
    let inst = eng.sound_player.get_active_sound(id).unwrap().instance().unwrap();
    let mut paused = env(&w);
    paused.pause_sounds = true;
    eng.update(&mut r.io(&paused));
    assert!(eng.are_sounds_paused);
    assert_eq!(r.be.get(inst).state, InstanceState::Paused);
    assert_eq!(eng.sound_player.tracked_count(), 0, "paused sounds are not Playing, Update drops them (vanilla)");
    eng.update(&mut r.io(&e));
    assert!(!eng.are_sounds_paused);
    assert_eq!(r.be.get(inst).state, InstanceState::Paused, "nothing left to resume");
}

#[test]
fn stop_all_and_reload() {
    struct Sink {
        reloaded: u32,
        calls: Vec<LegacyPlayCall>,
        ambient: u32,
    }
    impl LegacySoundSink for Sink {
        fn play_sound(&mut self, c: &LegacyPlayCall) -> Option<InstanceId> {
            self.calls.push(*c);
            None
        }
        fn stop_ambient_sounds(&mut self) {
            self.ambient += 1;
        }
        fn reload(&mut self) {
            self.reloaded += 1;
        }
    }
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(1.0, 0.0, 0, SoundType::Sound);
    let id = eng.play_tracked_global(&st, &mut r.io(&e));
    let inst = eng.sound_player.get_active_sound(id).unwrap().instance().unwrap();
    let mut sink = Sink { reloaded: 0, calls: vec![], ambient: 0 };
    eng.reload(&mut r.io(&e), &mut sink);
    assert_eq!(sink.reloaded, 1);
    assert_eq!(r.be.get(inst).state, InstanceState::Stopped);
    assert_eq!(eng.sound_player.tracked_count(), 0);
    eng.stop_ambient_sounds(&r.io(&e), &mut sink);
    assert_eq!(sink.ambient, 1);
}

#[test]
fn legacy_style_call_draw_order_and_values() {
    // style with 4 variations and pitch variance 0.2: one Next(range), one NextFloat, in that order.
    let ls = LegacySoundStyle::with_variations(2, 10, 4, SoundType::Sound, 0).with_volume(0.5).with_pitch_variance(0.2);
    let mut a = SeededRandom(99);
    let mut b = SeededRandom(99);
    let call = resolve_legacy_call(&ls, 100, 200, 0.1, 0.5, &mut a);
    let want_style = b.next_range(10, 14);
    let want_pitch = 0.1 + (b.next_float() * 0.2 - 0.2 * 0.5);
    assert_eq!(call.style, want_style);
    assert_eq!(call.pitch_offset, want_pitch);
    assert_eq!(call.volume_scale, 0.25);
    assert_eq!((call.sound_id, call.x, call.y), (2, 100, 200));
    // No variation and no variance: no draws at all.
    let plain = LegacySoundStyle::new(2, 10, SoundType::Sound, 0);
    let mut c = SeededRandom(5);
    let call = resolve_legacy_call(&plain, 0, 0, 0.0, 1.0, &mut c);
    assert_eq!(call.style, 10);
    let mut d = SeededRandom(5);
    // pitch draw still happens (NextFloat is always drawn); the next value differs from a fresh stream's first.
    d.next_float();
    assert_eq!(c.next_int(1000), d.next_int(1000));
    // The pitch jitter is within +-variance/2 and the variation within range over many draws.
    let mut rng = SeededRandom(7);
    for _ in 0..1000 {
        let c = resolve_legacy_call(&ls, 0, 0, 0.0, 1.0, &mut rng);
        assert!((10..14).contains(&c.style));
        assert!(c.pitch_offset >= -0.1 && c.pitch_offset < 0.1);
    }
}

#[test]
fn style_builders_and_registry_rows() {
    let reg = crate::ids::SoundRegistry::vanilla();
    let e = reg.style_by_name("Item113_Quiet").unwrap();
    let s = LegacySoundStyle::from_entry(e);
    assert_eq!(s.sound_id, e.sound_id);
    assert_eq!(SoundStyle::volume(&s), e.volume);
    let p = LegacySoundStyle::new(1, 0, SoundType::Sound, 0).with_volume_perceived(0.5);
    assert_eq!(SoundStyle::volume(&p), (0.5f64.powf(1.6609f32 as f64)) as f32);
    assert_eq!(p.as_music().sound_type(), SoundType::Music);
    assert_eq!(p.as_ambient().as_sound().sound_type(), SoundType::Sound);
    let v = LegacySoundStyle::with_variations(3, 5, 3, SoundType::Sound, 0);
    assert!(v.includes(3, 5) && v.includes(3, 7) && !v.includes(3, 8) && !v.includes(4, 5));
    assert!(LegacySoundStyle::new(42, 0, SoundType::Sound, 0).is_trackable());
    assert!(!v.is_trackable());
}

#[test]
fn custom_style_picks_one_of_its_effects() {
    let t = FakeTable { limit: 0 };
    let cs = CustomSoundStyle::from_effects(vec![SoundHandle(1), SoundHandle(2), SoundHandle(3)], SoundType::Sound, 1.0, 0.0).unwrap();
    assert!(CustomSoundStyle::from_effects(vec![], SoundType::Sound, 1.0, 0.0).is_none());
    let mut rng = SeededRandom(3);
    let mut seen = [0; 4];
    for _ in 0..300 {
        let h = cs.random_sound(&mut rng, &t).unwrap();
        seen[h.0 as usize] += 1;
    }
    assert!(seen[1] > 50 && seen[2] > 50 && seen[3] > 50);
    assert!(cs.is_trackable());
    assert_eq!(cs.max_tracked_instances(), 0);
}

#[test]
fn variations_spread_over_trackable_table() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st: StyleRef = Arc::new(LegacySoundStyle::with_variations(42, 20, 5, SoundType::Sound, 0));
    let mut hits = [0; 5];
    for _ in 0..500 {
        let id = eng.play_tracked_global(&st, &mut r.io(&e));
        let h = r.be.get(eng.sound_player.get_active_sound(id).unwrap().instance().unwrap()).sound;
        hits[(h.0 - 1020) as usize] += 1;
    }
    assert!(hits.iter().all(|&n| n > 60), "{hits:?}");
}

#[test]
fn scripted_decision_log() {
    // A scripted list of requests; the log of (volume, pan) per request is the decision record.
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut eng = SoundEngine::new(true);
    let st = style(1.0, 0.0, 0, SoundType::Sound);
    let script = [(1000.0, 1000.0), (1480.0, 1000.0), (1000.0, 2250.0), (-1500.0, 1000.0)];
    let mut got = Vec::new();
    for (x, y) in script {
        let id = eng.play_tracked_sound(&st, Vec2::new(x, y), SoundPlayOverrides::default(), &mut r.io(&e));
        let i = r.be.get(eng.sound_player.get_active_sound(id).unwrap().instance().unwrap());
        got.push(((i.volume * 1000.0).round() as i32, (i.pan * 1000.0).round() as i32));
    }
    assert_eq!(got, vec![(1000, 0), (808, 500), (500, 0), (0, -1000)]);
}

#[test]
fn gc_disposes_stopped_only_and_keeps_order() {
    let w = World::new();
    let e = env(&w);
    let mut r = Rig::new();
    let mut gc = SoundInstanceGarbageCollector::new();
    let ids: Vec<_> = (0..4).map(|i| r.be.create(SoundHandle(i)).unwrap()).collect();
    for &i in &ids {
        gc.track(i);
    }
    r.be.play(ids[0]);
    r.be.play(ids[2]);
    let _ = &e;
    gc.update(&mut r.be);
    assert_eq!(gc.len(), 2, "playing ones stay, the never-played (stopped) ones go");
    assert!(r.be.get(ids[1]).disposed && r.be.get(ids[3]).disposed);
    r.be.finish(ids[0]);
    gc.update(&mut r.be);
    assert_eq!(gc.len(), 1);
}
