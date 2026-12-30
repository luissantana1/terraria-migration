//! Plan 72, 10a.1: the frame orchestration of the native client. Per frame (`main.rs`): events, the input tick (the existing
//! harness), the sim tick request over the host link (when one is configured), the UI and world update, draw, present.
//! The order follows vanilla's `Main.DoUpdate` (the sim tick, then the UI) and `Main.DoDraw`.
//!
//! The link is configured by the environment, as before: `TRS_HOST_PORT` (the port) and/or `TRS_HOST_CMD` (the host
//! command on a scratch copy, see [`crate::host_link`]). With neither set there is no link and no tick request: the
//! frame is the same as before 10a.1, and the entity layers read `TRS_SNAPSHOT_DUMP` as they did.
//!
//! Step 11a (plan 73): the link runs on its own thread, the sim thread. A tick request goes to it over a channel; the tick's state
//! comes back through an atomic triple buffer and its one-time data through an ordered queue (`sim_events.rs`). Step 11c: a
//! frame waits for a new tick only while the ticks come in time; when one is late the frame draws the newest state again.
//!
//! Step 11b: the sim thread has two modes. In lock-step (captures, `TRS_LINK_FPS`, the start and the exit) each request is one tick, so a
//! script gives the same run every time. On the clock (play) ticks run 60 times a second whatever the frame rate, and a frame
//! gets every tick since the last one (`sim_clock.rs`). `TRS_TICK_CLOCK=1` or `0` forces a mode.
//!
//! The up-frame sent each tick is the no-op [`PlayerLocalInput::default`]: the host does not apply the channel yet
//! (10a.11 wires it, with the user's OK on the input bits and command kinds).

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use terraria_rs::player::PlayerLocalInput;
use terraria_rs::sim::snapshot::{Snapshot, TripleBuffer, TripleReader, TripleWriter};

use trs_platform::FrameLimiter;

use crate::host_link::{HostBanners, HostLink, HostSide, HostUiFeed, SnapshotFrame, TileBlock, TileRect, ENV_HOST_CMD, ENV_HOST_PORT};
use crate::sim_clock::{InputLatch, TickClock, PERIOD};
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

/// Forces the tick clock on (`1`) or off (`0`).
pub const ENV_TICK_CLOCK: &str = "TRS_TICK_CLOCK";

/// Test switch: every tick takes at least this many milliseconds longer (a slow machine or a loaded world).
pub const ENV_SLOW_TICK: &str = "TRS_SLOW_TICK_MS";

/// On the clock, how long a frame waits for a tick that should be there: a tick in time ends well inside it, and what is left of
/// a 60 Hz frame is enough to draw.
const LATE: Duration = Duration::from_millis(6);

/// Whether play runs on the tick clock: [`ENV_TICK_CLOCK`] when set, else unless the run is scripted or has its own rate.
pub fn clock_from_env(scripted: bool) -> bool {
    match std::env::var(ENV_TICK_CLOCK).ok().as_deref().map(str::trim) {
        Some("1") => true,
        Some("0") => false,
        _ => !scripted && std::env::var_os(ENV_LINK_FPS).is_none(),
    }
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

/// What a frame sends to the sim thread.
#[derive(Default)]
struct FrameRequest {
    /// The input and its pointer, when they were set since the last request.
    input: Option<(PlayerLocalInput, crate::host_link::Aim)>,
    tiles: Option<TileRect>,
    tile_delta: Option<bool>,
    profile: Vec<crate::profile_actions::ProfileAction>,
    actions: Vec<Vec<u8>>,
}

enum ToSim {
    /// `seen`: the newest tick the frame has; `at`: when it came; `free`: the frame does not wait for a tick (step 11e).
    Frame { request: FrameRequest, seen: u64, at: Instant, free: bool },
    /// Ticks run on the clock from now on.
    StartClock,
    /// Back to lock-step; answered once no more ticks run on their own.
    StopClock(Sender<()>),
}

const GONE: &str = "the sim thread has stopped";

/// The state of a published tick, with the sim thread's tick count and the ticks its clock dropped so far.
struct Published {
    seq: u64,
    dropped: u64,
    /// When the tick was done.
    at: Instant,
    frame: SnapshotFrame,
}

/// The sim thread: owns the tick source, and gives it back when the client hangs up.
struct SimThread<S> {
    source: S,
    answers: Sender<Result<TickInfo, String>>,
    events: Sender<TickEvents>,
    states: TripleWriter<Option<Published>>,
    seq: u64,
    dropped: u64,
    input: InputLatch,
    tiles: Option<TileRect>,
    /// See [`ENV_SLOW_TICK`].
    slow: Duration,
}

impl<S: TickSource> SimThread<S> {
    fn run(mut self, requests: Receiver<ToSim>) -> S {
        let mut clock: Option<TickClock> = None;
        // On the clock: a frame has seen every tick and waits for the next.
        let mut waiting = false;
        loop {
            let now = Instant::now();
            let message = match &clock {
                None => requests.recv().map_err(|_| RecvTimeoutError::Disconnected),
                // An overdue tick still reads the messages that are there first (a zero timeout), so it runs with the newest input.
                Some(c) => requests.recv_timeout(c.next(waiting).saturating_duration_since(now)),
            };
            match message {
                Ok(ToSim::Frame { request, seen, at, free }) => {
                    self.accept(request);
                    match &mut clock {
                        // Nothing waits: the ticks keep their own even time.
                        Some(_) if free => waiting = false,
                        Some(c) => {
                            waiting = seen == self.seq;
                            c.frame(at, self.seq - seen);
                        }
                        None => {
                            self.tick();
                            // Nothing is held in lock-step: every tick has its own request.
                            self.input = InputLatch::default();
                            self.tiles = None;
                        }
                    }
                }
                Ok(ToSim::StartClock) => {
                    clock = Some(TickClock::new(Instant::now()));
                    waiting = false;
                }
                Ok(ToSim::StopClock(done)) => {
                    clock = None;
                    self.input = InputLatch::default();
                    self.tiles = None;
                    let _ = done.send(());
                }
                Err(RecvTimeoutError::Timeout) => {
                    let Some(c) = &mut clock else { continue };
                    c.begin(Instant::now());
                    self.dropped = c.dropped;
                    waiting = false;
                    if !self.tick() {
                        // The source failed: the client has the error, no more ticks on their own.
                        clock = None;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return self.source,
            }
        }
    }

    fn accept(&mut self, r: FrameRequest) {
        if let Some(on) = r.tile_delta {
            self.source.set_tile_delta(on);
        }
        if let Some((input, aim)) = r.input {
            self.input.push(input, Some(aim));
        }
        self.tiles = r.tiles;
        for a in r.profile {
            self.source.queue_profile(a);
        }
        for f in r.actions {
            self.source.queue_action(f);
        }
    }

    /// One tick. The events go out before the snapshot, and both before the answer. Returns whether the source worked.
    fn tick(&mut self) -> bool {
        let (input, aim) = self.input.take();
        if let Some(aim) = aim {
            self.source.set_aim(aim);
        }
        if !self.slow.is_zero() {
            std::thread::sleep(self.slow);
        }
        let answer = self.source.step(&input, self.tiles).map(|(mut frame, block)| {
            self.seq += 1;
            let info = TickInfo { tick: frame.tick, rows: frame.rows };
            // A closed channel means the client is going away: the next receive ends the loop.
            let _ = self.events.send(TickEvents::take_from(self.seq, &mut frame, block));
            *self.states.back_mut() = Some(Published { seq: self.seq, dropped: self.dropped, at: Instant::now(), frame });
            self.states.publish();
            info
        });
        let ok = answer.is_ok();
        let _ = self.answers.send(answer);
        ok
    }
}

/// The draw loop's side of the linked sim: one request per frame, the latest state for the entity layers and the events of
/// the ticks since the last frame. The tick source lives on the sim thread.
pub struct SimLink<S: TickSource + Send + 'static> {
    /// `None` once the link is closing: the sim thread ends when it is dropped.
    requests_tx: Option<Sender<ToSim>>,
    answers: Receiver<Result<TickInfo, String>>,
    thread: Option<JoinHandle<S>>,
    states: TripleReader<Option<Published>>,
    event_queue: EventReader,
    /// The events taken with the latest request, oldest tick first.
    events: Vec<TickEvents>,
    /// The request being put together for the next frame.
    next: FrameRequest,
    /// The newest tick taken (the sim thread's count).
    seen: u64,
    /// When it was taken.
    seen_at: Instant,
    /// The ticks come slower than they should: a frame does not count on the next one.
    late: bool,
    /// Frames drawn without a new tick.
    pub repeats: u64,
    on_clock: bool,
    /// Step 11e: smooth motion, `None` when it is off.
    smooth: Option<crate::smooth::Smoother>,
    /// The client's pace: one tick request per period (the host does not sleep for its own pacing when linked).
    limiter: FrameLimiter,
    /// Plan 72, 10a.6 item 4: the last nearby chests block the host sent (kept until the next one: the host sends only changes).
    nearby: Option<Vec<terraria_rs::sim::nearby::NearbyChest>>,
    /// The newest of each part that is sent only when it changed, and whether the next tick shows them all.
    kept: Changed,
    again: bool,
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
        let slow = std::env::var(ENV_SLOW_TICK).ok().and_then(|s| s.trim().parse().ok()).map_or(Duration::ZERO, Duration::from_millis);
        Self::with_slow_ticks(source, fps, slow)
    }

    fn with_slow_ticks(source: S, fps: u32, slow: Duration) -> Self {
        let (requests_tx, requests_rx) = channel();
        let (answers_tx, answers) = channel();
        let (events_tx, events_rx) = channel();
        let (writer, states) = TripleBuffer::new().split();
        let thread = std::thread::Builder::new()
            .name("sim".into())
            .spawn(move || {
                SimThread { source, answers: answers_tx, events: events_tx, states: writer, seq: 0, dropped: 0, input: InputLatch::default(), tiles: None, slow }.run(requests_rx)
            })
            .expect("starting the sim thread");
        Self {
            requests_tx: Some(requests_tx),
            answers,
            thread: Some(thread),
            states,
            event_queue: EventReader::new(events_rx),
            events: Vec::new(),
            next: FrameRequest::default(),
            seen: 0,
            seen_at: Instant::now(),
            late: false,
            repeats: 0,
            on_clock: false,
            smooth: None,
            limiter: FrameLimiter::new(fps),
            nearby: None,
            kept: Changed::default(),
            again: false,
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
        self.next.input = Some((input, aim));
    }

    /// Plan 72, 10a.12: see [`TickSource::queue_profile`].
    pub fn queue_profile(&mut self, a: crate::profile_actions::ProfileAction) {
        self.next.profile.push(a);
    }

    /// Plan 72, 10b-13: see [`TickSource::queue_action`].
    pub fn queue_action(&mut self, f: Vec<u8>) {
        self.next.actions.push(f);
    }

    /// Plan 80: what only the drawing needs, of the latest tick.
    pub fn heard(&self) -> Option<&crate::heard::Heard> {
        self.latest().and_then(|f| f.heard.as_ref())
    }

    pub fn looks(&self) -> Option<&crate::looks::Looks> {
        self.latest().and_then(|f| f.looks.as_ref())
    }

    /// Plan 76, 13-6: what the players say over their heads in the latest tick.
    pub fn others(&self) -> Option<&crate::online::Others> {
        self.latest().and_then(|f| f.others.as_ref())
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
    ///
    /// On the clock ([`SimLink::start_clock`]) [`SimLink::events`] can hold several ticks, or none: a frame that already has
    /// the newest tick waits for the next one while it can still come in time ([`LATE`]), then goes on with the state it has.
    pub fn tick_with(&mut self, tiles: Option<TileRect>) -> Result<TickInfo, String> {
        if !self.on_clock {
            self.limiter.wait();
        }
        let t = Instant::now();
        // The command records and the queued actions are one-shot (vanilla's click happens once): the next request starts empty.
        let request = FrameRequest { tiles, ..std::mem::take(&mut self.next) };
        let free = self.on_clock && self.smooth.is_some();
        self.send(ToSim::Frame { request, seen: self.seen, at: t, free })?;
        // Older answers first: an error in them ends the client even when a newer tick is there.
        while let Ok(answer) = self.answers.try_recv() {
            answer?;
        }
        // On a display above 60 Hz the frame comes before the next tick is due: it waits for it, as vanilla draws once per update.
        // While the ticks are known to be slow it does not wait at all: the time belongs to the drawing.
        let late = if self.late { t } else { t.max(self.seen_at + PERIOD) + LATE };
        while !self.take_published() {
            if free && self.seen > 0 {
                self.repeat_frame();
                break;
            } else if self.on_clock && self.seen > 0 {
                match self.answers.recv_timeout(late.saturating_duration_since(Instant::now())) {
                    Ok(answer) => {
                        answer?;
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        self.repeat_frame();
                        break;
                    }
                    Err(RecvTimeoutError::Disconnected) => return Err(GONE.into()),
                }
            } else {
                self.answers.recv().map_err(|_| GONE)??;
            }
        }
        let dt = t.elapsed();
        self.step_sum += dt;
        self.step_max = self.step_max.max(dt);
        self.requests += 1;
        self.latest().map(|f| TickInfo { tick: f.tick, rows: f.rows }).ok_or_else(|| GONE.into())
    }

    /// The next tick shows again all that is sent only when it changed: for who starts to read now (a world whose first ticks ran behind
    /// the loading page).
    pub fn say_again(&mut self) {
        self.again = true;
    }

    /// A frame without a new tick: nothing happened since the last one, so its events and changed parts must not be seen again.
    fn repeat_frame(&mut self) {
        self.repeats += 1;
        self.late = true;
        self.events.clear();
        if let Some(p) = self.states.get_mut() {
            Changed::default().put_into(&mut p.frame);
        }
    }

    fn send(&self, m: ToSim) -> Result<(), String> {
        self.requests_tx.as_ref().ok_or(GONE)?.send(m).map_err(|_| GONE.into())
    }

    /// Step 11e: smooth motion (`smooth.rs`) on or off. It works on the clock only: in lock-step every frame has its own tick.
    pub fn set_smooth(&mut self, on: bool) {
        self.smooth = on.then(Default::default);
    }

    /// Prepares [`SimLink::shown`] for a frame drawn at `now`.
    pub fn smooth_to(&mut self, now: Instant) {
        if let (true, Some(s), Some(p)) = (self.on_clock, &mut self.smooth, self.states.get()) {
            s.show(&p.frame.snapshot, p.seq, p.at, now);
        }
    }

    /// The snapshot to draw: with smooth motion the one [`SimLink::smooth_to`] moved, else the latest tick's.
    pub fn shown(&self) -> Option<&Snapshot> {
        match &self.smooth {
            Some(s) if self.on_clock => s.shown().or_else(|| self.snapshot()),
            _ => self.snapshot(),
        }
    }

    /// From now on ticks run 60 times a second on the sim thread's clock.
    pub fn start_clock(&mut self) -> Result<(), String> {
        self.on_clock = true;
        self.send(ToSim::StartClock)
    }

    /// Back to one tick per request; no tick runs on its own once this returns. An error of a tick that ran meanwhile is returned.
    pub fn stop_clock(&mut self) -> Result<(), String> {
        if !std::mem::replace(&mut self.on_clock, false) {
            return Ok(());
        }
        let (tx, rx) = channel();
        self.send(ToSim::StopClock(tx))?;
        rx.recv().map_err(|_| GONE)?;
        self.take_published();
        self.answers.try_iter().try_for_each(|a| a.map(|_| ()))
    }

    pub fn on_clock(&self) -> bool {
        self.on_clock
    }

    /// Takes the newest published state, and the events of every tick up to it. False when there is no new tick.
    fn take_published(&mut self) -> bool {
        if !self.states.update() {
            return false;
        }
        let Some(p) = self.states.get_mut() else { return false };
        let now = Instant::now();
        self.late = (now - self.seen_at) / ((p.seq - self.seen) as u32).max(1) > PERIOD * 6 / 5;
        self.seen = p.seq;
        self.seen_at = now;
        self.event_queue.take_until(p.seq, &mut self.events);
        let mut changed = Changed::default();
        for e in &mut self.events {
            changed.merge(std::mem::take(&mut e.changed));
        }
        self.kept.merge(changed.clone());
        if std::mem::take(&mut self.again) {
            changed = self.kept.clone();
        }
        changed.put_into(&mut p.frame);
        if let Some(c) = p.frame.nearby.take() {
            self.nearby = Some(c);
        }
        true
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
        let mut line = format!(
            "host link: {} ticks requested, the request (send, wait for the host's tick, read) mean {:.2} ms, worst {:.2} ms",
            self.requests,
            self.step_sum.as_secs_f64() * 1000.0 / n,
            self.step_max.as_secs_f64() * 1000.0
        );
        if let Some(p) = self.states.get() {
            if p.seq != self.requests {
                line.push_str(&format!("; {} ticks run, {} dropped by the clock, {} frames without a new tick", p.seq, p.dropped, self.repeats));
            }
        }
        line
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
            Ok((SnapshotFrame { tick: self.tick, version: SNAP_VERSION, rows: 2, snapshot: Snapshot::default(), side: None, banners: None, nearby: None, ui_feed: None, boss: None, npc_choices: None, popups: None, hair: None, dresser: None, visual: None, progress: None, menu_lists: None, creative: None, extras: None, hover: None, hits: None, interact: None, town: None, others: None, looks: None, heard: None, station: None }, block))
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
            let request = FrameRequest { tiles: Some(TileRect { x: 0, y: 0, w: 1, h: 1 }), ..Default::default() };
            link.send(ToSim::Frame { request, seen: 0, at: Instant::now(), free: false }).unwrap();
        }
        for _ in 0..3 {
            link.answers.recv().unwrap().unwrap();
        }
        assert!(link.take_published());
        assert_eq!(link.latest_tick(), Some(3));
        assert_eq!(link.events().iter().map(|e| (e.tick, e.tiles.is_some())).collect::<Vec<_>>(), [(1, true), (2, true), (3, true)]);
    }

    /// Step 11b: 100 ms frames on the clock: about 6 ticks each, all their events handed over once, held keys repeated, a command sent once.
    #[test]
    fn slow_frames_on_the_clock_get_every_tick() {
        let mut link = SimLink::new(FakeHost::default());
        link.tick().unwrap();
        link.start_clock().unwrap();
        let t = Instant::now();
        let mut ticks = Vec::new();
        for f in 0..5 {
            let up = PlayerLocalInput { controls: 4, command_count: u8::from(f == 1), ..Default::default() };
            link.set_input(up, crate::host_link::Aim::default());
            link.tick_with(None).unwrap();
            ticks.extend(link.events().iter().map(|e| e.tick));
            std::thread::sleep(Duration::from_millis(100));
        }
        link.stop_clock().unwrap();
        let due = t.elapsed().as_secs_f64() * 60.0;
        ticks.extend(link.events().iter().map(|e| e.tick));
        // Every tick once and in order, except that the last batch is seen twice when no tick came before the stop.
        ticks.dedup();
        let last = link.latest_tick().unwrap();
        assert_eq!(ticks, (2..=last).collect::<Vec<_>>());
        assert!((last as f64 - 1.0 - due).abs() < 4.0, "{last} ticks, {due} due");
        // Lock-step again: one request, one tick, and nothing held.
        assert_eq!(link.tick().unwrap().tick, last + 1);
        let host = link.into_source();
        assert_eq!(host.inputs.len() as u64, last + 1);
        assert_eq!(host.inputs.iter().filter(|i| i.command_count == 1).count(), 1);
        assert!(host.inputs[2..last as usize].iter().all(|i| { i.controls } == 4));
        assert_eq!({ host.inputs[last as usize].controls }, 0);
    }

    #[test]
    fn fast_frames_on_the_clock_wait_for_a_tick() {
        let mut link = SimLink::new(FakeHost::default());
        link.start_clock().unwrap();
        let t = Instant::now();
        for _ in 0..30 {
            link.tick().unwrap();
            assert!(!link.events().is_empty());
        }
        let e = t.elapsed().as_secs_f64();
        assert!((0.4..0.65).contains(&e), "30 ticks in {e} s");
    }

    /// Step 11c: ticks of 41 ms do not hold the frames, and no event is seen twice.
    #[test]
    fn late_ticks_do_not_hold_the_frames() {
        let mut link = SimLink::with_slow_ticks(FakeHost::default(), 0, Duration::from_millis(41));
        link.tick().unwrap();
        link.start_clock().unwrap();
        let mut ticks = Vec::new();
        let mut waits = Vec::new();
        for _ in 0..40 {
            let t = Instant::now();
            link.tick_with(None).unwrap();
            waits.push(t.elapsed());
            ticks.extend(link.events().iter().map(|e| e.tick));
            // The rest of a 60 Hz frame.
            std::thread::sleep(PERIOD.saturating_sub(t.elapsed()));
        }
        // The first frame may wait a period more: no tick can be late before it is due.
        waits.sort();
        assert!(waits[35] < Duration::from_millis(9), "{waits:?}");
        assert!(link.repeats > 15, "{}", link.repeats);
        // Most frames come while the ticks are known to be slow: those do not wait (step 11d).
        assert!(waits[20] < Duration::from_millis(3), "{waits:?}");
        assert_eq!(ticks, (2..2 + ticks.len() as u64).collect::<Vec<_>>());
        assert!((12..=18).contains(&ticks.len()), "{} ticks", ticks.len());
    }

    /// Step 11e: with smooth motion no frame waits for a tick, the ticks keep their rate, and none is missed or seen twice.
    #[test]
    fn frames_with_smooth_motion_do_not_wait() {
        let mut link = SimLink::new(FakeHost::default());
        link.set_smooth(true);
        link.tick().unwrap();
        assert_eq!(link.shown(), link.snapshot(), "lock-step: the tick as it is");
        link.start_clock().unwrap();
        let start = Instant::now();
        let (mut ticks, mut waits) = (Vec::new(), Vec::new());
        for _ in 0..100 {
            let t = Instant::now();
            link.tick_with(None).unwrap();
            link.smooth_to(Instant::now());
            waits.push(t.elapsed());
            assert!(link.shown().is_some());
            ticks.extend(link.events().iter().map(|e| e.tick));
            std::thread::sleep(Duration::from_millis(5));
        }
        let due = start.elapsed().as_secs_f64() * 60.0;
        waits.sort();
        assert!(waits[90] < Duration::from_millis(3), "{waits:?}");
        assert!((ticks.len() as f64 - due).abs() < 4.0, "{} ticks, {due} due", ticks.len());
        assert_eq!(ticks, (2..2 + ticks.len() as u64).collect::<Vec<_>>());
    }

    #[test]
    fn a_failure_on_the_clock_reaches_the_client() {
        let mut link = SimLink::new(FakeHost { fail_at: Some(3), ..FakeHost::default() });
        link.start_clock().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(link.tick().unwrap_err().contains("host exited"));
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
