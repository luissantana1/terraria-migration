//! Plan 72, 10a.1: the frame orchestration of the native client. Per frame (`main.rs`): events, the input tick (the existing
//! harness), the sim tick request over the host link (when one is configured), the UI and world update, draw, present.
//! The order follows vanilla's `Main.DoUpdate` (the sim tick, then the UI) and `Main.DoDraw`.
//!
//! The link is configured by the environment, as before: `TRS_HOST_PORT` (the port) and/or `TRS_HOST_CMD` (the host
//! command on a scratch copy, see [`crate::host_link`]). With neither set there is no link and no tick request: the
//! frame is the same as before 10a.1, and the entity layers read `TRS_SNAPSHOT_DUMP` as they did.
//!
//! Step 11a (plan 73): the link runs on its own thread, the sim thread. A tick request goes to it over a channel; the tick's state
//! comes back through an atomic triple buffer and its one-time data through an ordered queue (`sim_events.rs`). The draw loop
//! still asks for one tick per frame and waits for it: the tick clock is 11b, drawing without the wait is 11c.
//!
//! The up-frame sent each tick is the no-op [`PlayerLocalInput::default`]: the host does not apply the channel yet
//! (10a.11 wires it, with the user's OK on the input bits and command kinds).

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use terraria_rs::player::PlayerLocalInput;
use terraria_rs::sim::snapshot::{Snapshot, TripleBuffer, TripleReader, TripleWriter};

use trs_platform::FrameLimiter;

use crate::host_link::{HostBanners, HostLink, HostSide, HostUiFeed, SnapshotFrame, TileBlock, TileRect, ENV_HOST_CMD, ENV_HOST_PORT};
use crate::sim_events::{Changed, EventReader, TickEvents};

/// The port used when only `TRS_HOST_CMD` is set (the same default as the `host_loop` example).
pub const DEFAULT_HOST_PORT: u16 = 27015;

/// The env var for the linked client's tick rate (plan 72, 10a.1 pacing follow-up; user decision "Client sets 60 Hz").
/// Default 60 (vanilla's rate); 0 means no cap (the host's uncapped throughput, for measurement).
pub const ENV_LINK_FPS: &str = "TRS_LINK_FPS";
pub const DEFAULT_LINK_FPS: u32 = 60;

/// The linked client's tick rate from `TRS_LINK_FPS` (default 60; 0 = uncapped; an unparsable value gives the default).
pub fn link_fps_from_env() -> u32 {
    std::env::var(ENV_LINK_FPS).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(DEFAULT_LINK_FPS)
}

/// What the sim tick request of a frame returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickInfo {
    /// The host's sim tick (the down-frame header).
    pub tick: u64,
    /// Active entity rows in the snapshot.
    pub rows: usize,
}

/// A source of sim ticks: the headless host over the transport ([`HostLink`]), or a fake in the tests.
pub trait TickSource {
    /// One tick: optionally fetches the tiles of `tiles` (10a.4), sends `input` up, and returns the snapshot of the tick that
    /// ended with the tile block.
    fn step(&mut self, input: &PlayerLocalInput, tiles: Option<TileRect>) -> Result<(SnapshotFrame, Option<TileBlock>), String>;
    /// Plan 72, 10a.11: the pointer sent with the following ticks (the aim frame). A source with no pointer ignores it.
    fn set_aim(&mut self, _aim: crate::host_link::Aim) {}
    /// Plan 72, 10a.11 follow-up 7d: chunk-aligned tile requests become delta requests. A source with no host ignores it.
    fn set_tile_delta(&mut self, _on: bool) {}
    /// Plan 72, 10a.12: a profile action for the host (character select, favourite, rename, delete, save). A source with no host ignores it.
    fn queue_profile(&mut self, _a: crate::profile_actions::ProfileAction) {}
    /// Plan 72, 10b-13: a client action frame for the host (chat text, clothes window). A source with no host ignores it.
    fn queue_action(&mut self, _f: Vec<u8>) {}
}

impl TickSource for HostLink {
    fn step(&mut self, input: &PlayerLocalInput, tiles: Option<TileRect>) -> Result<(SnapshotFrame, Option<TileBlock>), String> {
        HostLink::step_with(self, input, tiles)
    }

    fn set_aim(&mut self, aim: crate::host_link::Aim) {
        HostLink::set_aim(self, aim)
    }

    fn set_tile_delta(&mut self, on: bool) {
        HostLink::set_tile_delta(self, on)
    }

    fn queue_profile(&mut self, a: crate::profile_actions::ProfileAction) {
        HostLink::queue_profile(self, a)
    }

    fn queue_action(&mut self, f: Vec<u8>) {
        HostLink::queue_action(self, f)
    }
}

/// What goes to the sim thread for one tick.
#[derive(Default)]
struct TickRequest {
    input: PlayerLocalInput,
    /// The pointer, when it was set since the last request.
    aim: Option<crate::host_link::Aim>,
    tiles: Option<TileRect>,
    tile_delta: Option<bool>,
    profile: Vec<crate::profile_actions::ProfileAction>,
    actions: Vec<Vec<u8>>,
}

/// The state of a published tick, with the sim thread's tick count.
struct Published {
    seq: u64,
    frame: SnapshotFrame,
}

/// The sim thread: runs one tick per request until the client hangs up, then gives the source back.
/// The events go out before the snapshot, and both before the answer.
fn sim_thread<S: TickSource>(mut source: S, requests: Receiver<TickRequest>, answers: Sender<Result<TickInfo, String>>, events: Sender<TickEvents>, mut states: TripleWriter<Option<Published>>) -> S {
    let mut seq = 0;
    while let Ok(r) = requests.recv() {
        if let Some(on) = r.tile_delta {
            source.set_tile_delta(on);
        }
        if let Some(aim) = r.aim {
            source.set_aim(aim);
        }
        for a in r.profile {
            source.queue_profile(a);
        }
        for f in r.actions {
            source.queue_action(f);
        }
        let answer = source.step(&r.input, r.tiles).map(|(mut frame, block)| {
            seq += 1;
            let info = TickInfo { tick: frame.tick, rows: frame.rows };
            // A closed channel means the client is going away: the next `recv` ends the loop.
            let _ = events.send(TickEvents::take_from(seq, &mut frame, block));
            *states.back_mut() = Some(Published { seq, frame });
            states.publish();
            info
        });
        if answers.send(answer).is_err() {
            break;
        }
    }
    source
}

/// The draw loop's side of the linked sim: one tick request per frame, the latest state for the entity layers and the events of
/// the ticks since the last frame. The tick source lives on the sim thread.
pub struct SimLink<S: TickSource + Send + 'static> {
    /// `None` once the link is closing: the sim thread ends when it is dropped.
    requests_tx: Option<Sender<TickRequest>>,
    answers: Receiver<Result<TickInfo, String>>,
    thread: Option<JoinHandle<S>>,
    states: TripleReader<Option<Published>>,
    event_queue: EventReader,
    /// The events taken with the latest tick request, oldest tick first.
    events: Vec<TickEvents>,
    /// The request being put together for the next tick.
    next: TickRequest,
    /// The client's pace: one tick request per period (the host does not sleep for its own pacing when linked).
    limiter: FrameLimiter,
    /// Plan 72, 10a.6 item 4: the last nearby chests block the host sent (kept until the next one: the host sends only changes).
    nearby: Option<Vec<terraria_rs::sim::nearby::NearbyChest>>,
    /// Tick requests made so far.
    pub requests: u64,
    step_sum: Duration,
    step_max: Duration,
}

impl<S: TickSource + Send + 'static> SimLink<S> {
    /// An unpaced link: each tick request goes out as soon as the previous one returned.
    pub fn new(source: S) -> Self {
        Self::paced(source, 0)
    }

    /// A link paced at `fps` tick requests per second (0 = no cap). Vanilla's rate is 60. Starts the sim thread.
    pub fn paced(source: S, fps: u32) -> Self {
        let (requests_tx, requests_rx) = channel();
        let (answers_tx, answers) = channel();
        let (events_tx, events_rx) = channel();
        let (writer, states) = TripleBuffer::new().split();
        let thread = std::thread::Builder::new()
            .name("sim".into())
            .spawn(move || sim_thread(source, requests_rx, answers_tx, events_tx, writer))
            .expect("starting the sim thread");
        Self {
            requests_tx: Some(requests_tx),
            answers,
            thread: Some(thread),
            states,
            event_queue: EventReader::new(events_rx),
            events: Vec::new(),
            next: TickRequest::default(),
            limiter: FrameLimiter::new(fps),
            nearby: None,
            requests: 0,
            step_sum: Duration::ZERO,
            step_max: Duration::ZERO,
        }
    }

    fn latest(&self) -> Option<&SnapshotFrame> {
        self.states.get().as_ref().map(|p| &p.frame)
    }

    /// The one-time data of the ticks since the last frame, oldest first (`sim_events.rs`). Valid until the next request.
    pub fn events(&self) -> &[TickEvents] {
        &self.events
    }

    /// Plan 72, 10a.11: the input of the next tick request (controls, requests, light bits and the command records) and its pointer.
    /// The records of `input` are sent once: [`SimLink::tick_with`] clears them after the request.
    pub fn set_input(&mut self, input: PlayerLocalInput, aim: crate::host_link::Aim) {
        self.next.input = input;
        self.next.aim = Some(aim);
    }

    /// Plan 72, 10a.12: see [`TickSource::queue_profile`].
    pub fn queue_profile(&mut self, a: crate::profile_actions::ProfileAction) {
        self.next.profile.push(a);
    }

    /// Plan 72, 10b-13: see [`TickSource::queue_action`].
    pub fn queue_action(&mut self, f: Vec<u8>) {
        self.next.actions.push(f);
    }

    /// Plan 72, 10b-12c: the town feed (kind 0x95) of the latest tick.
    pub fn town(&self) -> Option<&crate::town_client::HostTownFeed> {
        self.latest().and_then(|f| f.town.as_ref())
    }

    /// Plan 72, 10a.11 follow-up 7d: see [`TickSource::set_tile_delta`].
    pub fn set_tile_delta(&mut self, on: bool) {
        self.next.tile_delta = Some(on);
    }

    /// The sim tick request of one frame. On success the new snapshot replaces the latest one; on error the latest one
    /// is kept and the error is returned (the caller ends the client: the host has exited or the link is broken).
    pub fn tick(&mut self) -> Result<TickInfo, String> {
        self.tick_with(None)
    }

    /// The tick request with an optional tile request (10a.4): the host answers `tiles` before its tick, and the block comes
    /// with the tick's events ([`TickEvents::tiles`]).
    pub fn tick_with(&mut self, tiles: Option<TileRect>) -> Result<TickInfo, String> {
        self.limiter.wait();
        let t = Instant::now();
        // The command records and the queued actions are one-shot (vanilla's click happens once): the next request starts empty.
        let request = TickRequest { tiles, ..std::mem::take(&mut self.next) };
        const GONE: &str = "the sim thread has stopped";
        self.requests_tx.as_ref().ok_or(GONE)?.send(request).map_err(|_| GONE)?;
        let info = self.answers.recv().map_err(|_| GONE)??;
        self.take_published();
        let dt = t.elapsed();
        self.step_sum += dt;
        self.step_max = self.step_max.max(dt);
        self.requests += 1;
        Ok(info)
    }

    /// Takes the newest published state, and the events of every tick up to it.
    fn take_published(&mut self) {
        self.states.update();
        let Some(p) = self.states.get_mut() else { return };
        self.event_queue.take_until(p.seq, &mut self.events);
        let mut changed = Changed::default();
        for e in &mut self.events {
            changed.merge(std::mem::take(&mut e.changed));
        }
        changed.put_into(&mut p.frame);
        if let Some(c) = p.frame.nearby.take() {
            self.nearby = Some(c);
        }
    }

    /// Changes the tick request rate (0 = unpaced): the vsync probe's decision (`pace.rs`).
    pub fn set_fps(&mut self, fps: u32) {
        self.limiter.set_fps(fps);
    }

    /// The snapshot of the latest tick, `None` before the first one.
    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.latest().map(|f| &f.snapshot)
    }

    /// Plan 72, 10a.4: the side block (world header and scene flags) of the latest tick, `None` when the host sent none.
    pub fn side(&self) -> Option<&HostSide> {
        self.latest().and_then(|f| f.side.as_ref())
    }

    /// Plan 72, 10a.6 item 1: the banner block (claimable counts, new bits, kill counts) of the latest tick, `None` when the host sent none.
    pub fn banners(&self) -> Option<&HostBanners> {
        self.latest().and_then(|f| f.banners.as_ref())
    }

    /// Plan 72, 10a.6 item 4: the nearby chests the host last sent (`None` until the first block).
    pub fn nearby(&self) -> Option<&[terraria_rs::sim::nearby::NearbyChest]> {
        self.nearby.as_deref()
    }

    /// Plan 72, 10a.7 item 1: the UI feed (sign bubble and chat lines) of the latest tick, `None` when the host sent none.
    pub fn ui_feed(&self) -> Option<&HostUiFeed> {
        self.latest().and_then(|f| f.ui_feed.as_ref())
    }

    /// Plan 72, 10a.7 item 3: the boss feed (spawn keys and reference maxima) of the latest tick, `None` when the host sent none.
    pub fn boss_feed(&self) -> Option<&crate::host_link::HostBossFeed> {
        self.latest().and_then(|f| f.boss.as_ref())
    }

    /// Plan 72, 10a.7 item 4: the NPC chat choices the host sent with the latest snapshot (`None` when none came).
    pub fn npc_choices(&self) -> Option<&[crate::host_link::HostNpcChoice]> {
        self.latest().and_then(|f| f.npc_choices.as_deref())
    }

    /// Plan 72, 10a.7 item B: the hair feed (kind 0x89) of the latest tick, if the host sent one.
    pub fn hair(&self) -> Option<&crate::host_link::HostHairFeed> {
        self.latest().and_then(|f| f.hair.as_ref())
    }

    /// Plan 72, 10a.7 item C: the dresser feed (kind 0x8A) of the latest tick, if the host sent one.
    pub fn dresser(&self) -> Option<&crate::host_link::HostDresserFeed> {
        self.latest().and_then(|f| f.dresser.as_ref())
    }

    /// Plan 72, 10a.9 decision 2: the progress feed (kind 0x8D) of the latest tick, `None` when none came.
    pub fn progress(&self) -> Option<&crate::progress_feed::HostProgressFeed> {
        self.latest().and_then(|f| f.progress.as_ref())
    }

    /// Plan 72, 10a.11 follow-up items 5 and 6: the hover facts (kind 0x92) of the latest tick.
    pub fn hover(&self) -> Option<&crate::hover_facts::HostHoverFacts> {
        self.latest().and_then(|f| f.hover.as_ref())
    }

    /// Plan 72, round 9: the interact feed (kind 0x94) of the latest tick.
    pub fn interact(&self) -> Option<&crate::interact_feed::HostInteractFeed> {
        self.latest().and_then(|f| f.interact.as_ref())
    }

    /// Plan 72, 10a.10: the scene extras (kind 0x8F) of the latest tick.
    pub fn extras(&self) -> Option<&crate::scene_extras::HostExtras> {
        self.latest().and_then(|f| f.extras.as_ref())
    }

    /// Plan 72, 10a.9 part 3 items 1-2: the creative feed (kind 0x8E, the Journey powers and the research rows) of the latest tick.
    pub fn creative(&self) -> Option<&crate::creative_feed::HostCreativeFeed> {
        self.latest().and_then(|f| f.creative.as_ref())
    }

    /// Plan 72, 10a.7 follow-up item 3f: the visual state (kind 0x8B) of the latest tick, if the host sent one.
    pub fn visual(&self) -> Option<&crate::host_link::HostVisual> {
        self.latest().and_then(|f| f.visual.as_ref())
    }

    /// Plan 72, 10a.8b/c: the saved characters and worlds (kind 0x8C) of the latest tick, if the host sent them.
    pub fn menu_lists(&self) -> Option<&crate::menu_lists::HostMenuLists> {
        self.latest().and_then(|f| f.menu_lists.as_ref())
    }

    /// The host's tick of the latest snapshot.
    pub fn latest_tick(&self) -> Option<u64> {
        self.latest().map(|f| f.tick)
    }

    /// The end-of-run line: the request count and the client's wait per request (mean and worst).
    pub fn report(&self) -> String {
        let n = self.requests.max(1) as f64;
        format!(
            "host link: {} ticks requested, the request (send, wait for the host's tick, read) mean {:.2} ms, worst {:.2} ms",
            self.requests,
            self.step_sum.as_secs_f64() * 1000.0 / n,
            self.step_max.as_secs_f64() * 1000.0
        )
    }

    /// The source, for the caller that owns the host (its process is stopped by the link's drop). Ends the sim thread.
    pub fn into_source(mut self) -> S {
        self.requests_tx = None;
        self.thread.take().expect("only a drop takes the thread").join().unwrap_or_else(|p| std::panic::resume_unwind(p))
    }
}

impl<S: TickSource + Send + 'static> Drop for SimLink<S> {
    /// Ends the sim thread and waits for it, so the source (and the host process it owns) is dropped before the client goes on.
    fn drop(&mut self) {
        self.requests_tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The port the environment asks for: `None` when neither `TRS_HOST_PORT` nor `TRS_HOST_CMD` is set, else the port
/// (`TRS_HOST_PORT`, or the default when only the command is given). A `TRS_HOST_PORT` that is not a port is an error.
pub fn port_from_env(port: Option<&str>, cmd: Option<&str>) -> Result<Option<u16>, String> {
    match (port.filter(|s| !s.is_empty()), cmd.filter(|s| !s.is_empty())) {
        (None, None) => Ok(None),
        (Some(p), _) => p.parse::<u16>().map(Some).map_err(|_| format!("{ENV_HOST_PORT} is not a port: {p}")),
        (None, Some(_)) => Ok(Some(DEFAULT_HOST_PORT)),
    }
}

/// The host link the environment configures: starts the host (`TRS_HOST_CMD`) on the port and connects. `Ok(None)` when no
/// link is configured. A configured link that fails to start is an error (the run was asked to be linked).
pub fn host_link_from_env() -> Result<Option<HostLink>, String> {
    let port = std::env::var(ENV_HOST_PORT).ok();
    let cmd = std::env::var(ENV_HOST_CMD).ok();
    match port_from_env(port.as_deref(), cmd.as_deref())? {
        None => Ok(None),
        Some(p) => HostLink::spawn(p).map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::snapshot::SNAP_VERSION;

    /// A fake host: counts its own ticks from 1, records every input it was sent, and fails on request.
    #[derive(Default)]
    struct FakeHost {
        tick: u64,
        inputs: Vec<PlayerLocalInput>,
        rects: Vec<TileRect>,
        fail_at: Option<u64>,
    }

    impl TickSource for FakeHost {
        fn step(&mut self, input: &PlayerLocalInput, tiles: Option<TileRect>) -> Result<(SnapshotFrame, Option<TileBlock>), String> {
            self.inputs.push(*input);
            if self.fail_at == Some(self.inputs.len() as u64) {
                return Err("host exited (code 3) after 1 snapshots".into());
            }
            self.tick += 1;
            let block = tiles.map(|rect| {
                self.rects.push(rect);
                TileBlock { rect, world_w: 100, world_h: 50, records: vec![Default::default(); rect.tiles()], delta: None }
            });
            Ok((SnapshotFrame { tick: self.tick, version: SNAP_VERSION, rows: 2, snapshot: Snapshot::default(), side: None, banners: None, nearby: None, ui_feed: None, boss: None, npc_choices: None, popups: None, hair: None, dresser: None, visual: None, progress: None, menu_lists: None, creative: None, extras: None, hover: None, hits: None, interact: None, town: None }, block))
        }
    }

    /// Plan 72, 10a.11: the input set for a tick goes up with that request only (the command records are one-shot).
    #[test]
    fn the_set_input_is_sent_once() {
        let mut link = SimLink::new(FakeHost::default());
        let mut up = PlayerLocalInput::default();
        up.controls = 0x14;
        up.command_count = 1;
        link.set_input(up, crate::host_link::Aim::default());
        link.tick().unwrap();
        link.tick().unwrap();
        let host = link.into_source();
        let (a, b) = (host.inputs[0], host.inputs[1]);
        let (c0, n0, c1, n1) = (a.controls, a.command_count, b.controls, b.command_count);
        assert_eq!((c0, n0), (0x14, 1));
        assert_eq!((c1, n1), (0, 0));
    }

    #[test]
    fn one_tick_per_frame_and_the_latest_snapshot_is_kept() {
        let mut link = SimLink::new(FakeHost::default());
        assert!(link.snapshot().is_none());
        for k in 1..=5u64 {
            let info = link.tick().unwrap();
            assert_eq!(info.tick, k);
            assert_eq!(info.rows, 2);
            assert_eq!(link.latest_tick(), Some(k));
            assert!(link.snapshot().is_some());
        }
        assert_eq!(link.requests, 5);
    }

    #[test]
    fn a_paced_link_holds_its_tick_rate() {
        // Plan 72, 10a.1 pacing follow-up: 24 requests at 240 per second take about 100 ms (the first request is free).
        let mut link = SimLink::paced(FakeHost::default(), 240);
        link.tick().unwrap();
        let t = Instant::now();
        for _ in 0..24 {
            link.tick().unwrap();
        }
        let e = t.elapsed();
        assert!(e >= Duration::from_millis(95), "{e:?}");
        assert!(e < Duration::from_millis(200), "{e:?}");
    }

    #[test]
    fn every_request_sends_the_no_op_input() {
        let mut link = SimLink::new(FakeHost::default());
        for _ in 0..3 {
            link.tick().unwrap();
        }
        let host = link.into_source();
        assert_eq!(host.inputs.len(), 3);
        assert!(host.inputs.iter().all(|i| *i == PlayerLocalInput::default()));
    }

    #[test]
    fn a_failed_tick_keeps_the_last_snapshot_and_returns_the_error() {
        let mut link = SimLink::new(FakeHost { fail_at: Some(3), ..FakeHost::default() });
        link.tick().unwrap();
        link.tick().unwrap();
        let err = link.tick().unwrap_err();
        assert!(err.contains("host exited"));
        assert_eq!(link.latest_tick(), Some(2));
        assert_eq!(link.requests, 2);
    }

    /// A host whose tick panics: the client gets an error, not a hang, and can still be dropped.
    struct Broken;
    impl TickSource for Broken {
        fn step(&mut self, _: &PlayerLocalInput, _: Option<TileRect>) -> Result<(SnapshotFrame, Option<TileBlock>), String> {
            panic!("a broken source (expected in this test)");
        }
    }

    #[test]
    fn a_dead_sim_thread_is_an_error() {
        let mut link = SimLink::new(Broken);
        assert!(link.tick().unwrap_err().contains("sim thread"));
        assert!(link.tick().unwrap_err().contains("sim thread"));
    }

    /// Step 11a: ticks the draw loop did not look at still hand over all their events, in order, and the newest state.
    #[test]
    fn skipped_ticks_keep_their_events() {
        let mut link = SimLink::new(FakeHost::default());
        for _ in 0..3 {
            link.requests_tx.as_ref().unwrap().send(TickRequest { tiles: Some(TileRect { x: 0, y: 0, w: 1, h: 1 }), ..Default::default() }).unwrap();
        }
        for _ in 0..3 {
            link.answers.recv().unwrap().unwrap();
        }
        link.take_published();
        assert_eq!(link.latest_tick(), Some(3));
        assert_eq!(link.events().iter().map(|e| (e.tick, e.tiles.is_some())).collect::<Vec<_>>(), [(1, true), (2, true), (3, true)]);
    }

    #[test]
    fn dropping_the_link_drops_the_source() {
        struct Flag(std::sync::Arc<std::sync::atomic::AtomicBool>);
        impl Drop for Flag {
            fn drop(&mut self) {
                self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        impl TickSource for Flag {
            fn step(&mut self, _: &PlayerLocalInput, _: Option<TileRect>) -> Result<(SnapshotFrame, Option<TileBlock>), String> {
                Err("not used".into())
            }
        }
        let gone = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        drop(SimLink::new(Flag(gone.clone())));
        assert!(gone.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn report_names_the_request_count() {
        let mut link = SimLink::new(FakeHost::default());
        link.tick().unwrap();
        assert!(link.report().starts_with("host link: 1 ticks requested"));
    }

    #[test]
    fn a_tile_request_rides_the_tick_and_returns_its_block() {
        let mut link = SimLink::new(FakeHost::default());
        let rect = TileRect { x: 4, y: 8, w: 3, h: 2 };
        let info = link.tick_with(Some(rect)).unwrap();
        assert_eq!(info.tick, 1);
        let block = link.events()[0].tiles.as_ref().expect("block");
        assert_eq!(block.rect, rect);
        assert_eq!(block.records.len(), 6);
        link.tick_with(None).unwrap();
        assert_eq!(link.events().len(), 1);
        assert!(link.events()[0].tiles.is_none());
        let host = link.into_source();
        assert_eq!(host.rects, vec![rect]);
    }

    #[test]
    fn port_selection_follows_the_environment() {
        assert_eq!(port_from_env(None, None), Ok(None));
        assert_eq!(port_from_env(Some(""), Some("")), Ok(None));
        assert_eq!(port_from_env(None, Some("/x/TerrariaServer.bin")), Ok(Some(DEFAULT_HOST_PORT)));
        assert_eq!(port_from_env(Some("27101"), None), Ok(Some(27101)));
        assert_eq!(port_from_env(Some("27101"), Some("/x")), Ok(Some(27101)));
        assert!(port_from_env(Some("not-a-port"), None).is_err());
        assert!(port_from_env(Some("70000"), None).is_err());
    }
}
