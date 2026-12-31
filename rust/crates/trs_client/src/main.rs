//! The native client (PLATFORM_ARCHITECTURE.md §11 step 3 on; plans/65-window-and-vulkan.md, plans/66-assets.md).
//! A window, the Vulkan renderer, a moving test scene, text in the game's font, and sheets streamed from the user's
//! install into the atlas; no game world yet.
//!
//! Environment (all optional):
//! - `TRS_WINDOW=WxH`            window size in pixels (default 1280x720)
//! - `TRS_WINDOW_MODE=windowed|borderless|fullscreen`
//! - `TRS_VSYNC=0|1`             (default 1)
//! - `TRS_FPS_CAP=n`             frame cap, 0 = none (default 0: vsync paces)
//! - `TRS_SMOOTH=0|1`            smooth motion on displays above 60 Hz (step 11e; default 0, or `SmoothMotion` in the settings file)
//! - `TRS_SLOW_FRAME_MS=n`       test switch: every drawn frame takes n ms longer (`TRS_SLOW_TICK_MS` does it for the sim's ticks)
//! - `TRS_VALIDATION=0|1`        Vulkan validation layer (default 1 in debug builds)
//! - `TRS_EXIT_AFTER_SECS=s`     quit after s seconds
//! - `TRS_TEST_RESIZE=1`         scripted resize, minimize and restore
//! - `TRS_CONTENT=path`          the Terraria install or its `Content` folder (default: the port's own copy made by
//!                               `trs-extract-assets`, then the usual Steam paths). Also: the content loading state runs by
//!                               default (vanilla's LoadContent order, the splash each frame; plan 72, 10a.3); `TRS_CONTENT=0`
//!                               turns it off
//! - `TRS_SPLASH=quick`          vanilla's quick splash timings; `TRS_SPLASH_SET=n` forces the splash set 1-10 (default: random 1-10, as vanilla)
//! - `TRS_LOAD=tiles,walls`      stream these `Images/` sheet groups (or file-name prefixes) and show them
//! - `TRS_EXIT_WHEN_LOADED=s`    quit s seconds after everything requested is loaded
//! - `TRS_WORLD=path.wld`        draw this world (read-only); arrow keys pan, `=` / `-` or the wheel zoom (1-2×)
//! - `TRS_WORLD_AT=x,y`          start at this tile instead
//! - `TRS_WORLD_PAN=px`          pan right by px pixels per frame (timing runs; new sections frame as they appear)
//! - `TRS_WORLD_ZOOM=z`          start at zoom z (1-2)
//! - `TRS_PAINT=1`               painted tiles and walls through their TileShader passes (plan 69, 7g2 e; default off)
//! - `TRS_TIME=hh:mm`            time of day on vanilla's clock (default 12:00)
//! - `TRS_LIGHTING=0`            draw the world fully lit (no lighting engine)
//! - `TRS_LIGHT_GPU=0`           blur the light map on the CPU instead of the GPU
//! - `TRS_ENTITIES=1`            draw the entity stand-ins (coloured boxes from a fixture, plan 69 7a)
//! - `TRS_ENTITY_ALPHA=a`        their interpolation between the previous and the current tick, 0..1 (default 0.5)
//! - `TRS_DUST=1`                dust and gore, ticked at 60 a second over the world (plan 69, 7b part 3)
//! - `TRS_DUST_EMITTER=x,y,type` a test emitter of dust at tile x,y, every 4 ticks (needs `TRS_DUST=1`)
//! - `TRS_GORE_EMITTER=x,y,type` a test emitter of gore at tile x,y, once a second (needs `TRS_DUST=1`)
//! - `TRS_NPCS=1`                NPCs from the `TRS_SNAPSHOT_DUMP` rows: the ported types drawn (plan 69, 7c part 3), the rest as boxes
//! - `TRS_PLAYERS=1`             the player draw layer: the vanilla layer registry, run per tick over the draw sets built from the `TRS_SNAPSHOT_DUMP` player rows (plan 69, 7e1, 7e2; the layers draw nothing until 7e3)
//! - `TRS_PROJ=1`                projectiles from the `TRS_SNAPSHOT_DUMP` rows: the sweep's PASS types drawn (plan 69, 7d1), the rest as boxes
//! - `TRS_BG=1`                 the background state machine ticked per client tick and drawn before the world (plan 69, 7f1c, 7f3); the rain after the projectiles (7f6)
//! - `TRS_ENTITY_LIGHTS=1`      the sim's light list from the `TRS_SNAPSHOT_DUMP` rows added to the light map, kept per update as vanilla does (plan 69, 7g6 s4)
//! - `TRS_INPUT=1`              the input layer on the window: events through the collector and `run_input_tick`, the dump line per frame in the T1 probe's format prints only with `TRS_DEBUG_LOG=1` (plan 71, 9f1); `TRS_INPUT_PROFILES=dir` (a copy of `input profiles.json`), `TRS_INPUT_RECORD=path` (the raw script), `TRS_INPUT_WORDS=1` (the input words)
//! - `TRS_AUDIO=1`              the title screen's audio over the real content and an SDL3 stream (build with `--features audio`; plan 70, 8h9); `TRS_CONFIG=path` reads the three volumes from a `config.json`
//! - `TRS_UI_BRIDGE=1`          the production UI asset bridge (plan 72, 10a.5): the static UI sheets, the fonts and the sprite remap run each frame; nothing is drawn into it yet; the exit line reports what loaded
//! - `TRS_DEBUG_LOG=1`          the per-tick and per-frame console lines (the input dump line, the layer error lines); off by default (10a visual follow-up)
//! - `TRS_NPCS_LOG=1`            with `TRS_NPCS=1`: one line per NPC drawn (slot, type, frame, screen box)
//!
//! Prints a report at exit. Exit status 1 when the validation layer reported anything, no frame was drawn, or a frame
//! while loading took longer than the spike budget (33.3 ms, plans/66-assets.md).
// Windows: no console window beside the game.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use trs_client::online::{JoinEnd, LocalServer, NetOrder, Online};
use std::time::{Duration, Instant};

use trs_platform::{Event, FrameLimiter, Platform, WindowMode};
use trs_render::{FrameStats, FrameStatus, Renderer, Scene, Sprite};
use trs_render_vk::{Options, VulkanRenderer};

use trs_client::content::Content;
use trs_client::effects::Effects;
use trs_client::npcs::{self, Npcs};
use trs_client::background::Background;
use trs_client::players::PlayerLayer;
use trs_client::projectiles::Projs;
use trs_present::entity::Kind;
use trs_present::player_feed::DrawArgs;
use trs_client::world_view::WorldView;
use trs_client::frame::{self, SimLink};
use trs_client::entities::views_of;
use trs_present::entity::EntityView;
use terraria_rs::sim::snapshot::Snapshot;

/// The longest frame allowed while assets load: two frames at 60 Hz (plans/66-assets.md).
const SPIKE_BUDGET: Duration = Duration::from_micros(33_333);

/// Frame intervals while loading: the worst, how many went over budget, how many there were.
#[derive(Default)]
struct LoadFrames {
    worst: Duration,
    over: u32,
    count: u32,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn env_flag(name: &str, default: bool) -> bool {
    env(name).map_or(default, |v| v != "0")
}

/// The live world of a linked host and its view (one priming tick sizes it).
fn open_live_view(s: &mut SimLink<trs_client::host_link::HostLink>, view: Option<(u32, u32)>) -> Result<(WorldView, trs_client::tile_feed::TileFeed), Box<dyn std::error::Error>> {
    let (w, mut feed) = trs_client::tile_feed::open_live_world(s)?;
    eprintln!("[client] live world {}x{} from the host link (tile feed)", w.width, w.height);
    let mut v = WorldView::new(w, 1);
    // The live world is framed chunk by chunk as the feed writes (item 5 of the visual follow-up), from the priming answer on.
    v.frame_regions(&feed.take_frame_regions());
    let spawn = v.world.spawn;
    v.look_at_tile(spawn.0, spawn.1);
    if let Some(t) = env("TRS_TIME").and_then(|t| t.split_once(':').and_then(|(h, m)| Some(h.parse::<f64>().ok()? + m.parse::<f64>().ok()? / 60.0))) {
        v.set_clock(t);
    }
    if !env_flag("TRS_LIGHTING", true) {
        v.lighting = None;
    }
    v.zoom_by(env("TRS_WORLD_ZOOM").and_then(|z| z.parse::<f32>().ok()).unwrap_or(1.0) - 1.0);
    // Plan 72, 10a.11 follow-up 7d: after the priming full request, the view's chunks come as delta requests (the host answers only
    // the chunks that changed since it last sent them). `TRS_TILE_DELTA=0` keeps the full request every frame (the comparison switch).
    s.set_tile_delta(env("TRS_TILE_DELTA").as_deref() != Some("0"));
    let Some(view) = view else { return Ok((v, feed)) };
    // The place where the player stands, so that its sheets can be loaded before it is shown.
    if let Some((p, row)) = s.snapshot().and_then(|snap| trs_client::hud_inputs::local_player(&snap.players, &snap.entities)) {
        v.camera = trs_client::world_view::follow_camera(trs_client::world_view::camera_point(&row, p.gfx_off_y), view, v.zoom, (v.world.width as f32 * 16.0, v.world.height as f32 * 16.0));
    }
    feed.begin_frame();
    let rect = feed.request_rect(v.area(view));
    s.tick_with(Some(rect))?;
    for block in s.events().iter().filter_map(|e| e.tiles.as_ref()) {
        feed.apply(&mut v.world, block)?;
    }
    v.frame_regions(&feed.take_frame_regions());
    if let Some(snap) = s.snapshot() {
        let w = &snap.world;
        v.set_sky_from_snapshot(w.time, w.day_time != 0, w.moon_phase, w.cloud_alpha, false, false);
    }
    Ok((v, feed))
}

/// A world that is open but not shown yet: the menu's page stays until the sheets of its first view are there.
struct Arriving {
    sim: SimLink<trs_client::host_link::HostLink>,
    view: WorldView,
    feed: trs_client::tile_feed::TileFeed,
    bg: Option<Background>,
    npcs: Option<Npcs>,
    path: String,
    who: Option<String>,
    since: Instant,
    /// The frames in a row with every sheet there.
    calm: u32,
}

/// The longest wait for those sheets (a sheet that cannot be read never comes).
const ARRIVING_MOST: Duration = Duration::from_secs(3);

type HostThread = std::thread::JoinHandle<Result<trs_client::host_link::HostLink, String>>;

/// Starts a host with `world` on a thread, after the one that runs (or still starts) has ended and written its files. With `saved` the game of
/// the old one is saved first, and `saved` is set when it is written.
fn open_host(port: u16, world: String, old: Option<SimLink<trs_client::host_link::HostLink>>, starting: Option<HostThread>, online: Option<Arc<Online>>, saved: Option<Arc<AtomicBool>>, modded: bool) -> HostThread {
    std::thread::spawn(move || {
        let mut old = old;
        if let (Some(s), Some(_)) = (&mut old, &saved) {
            save_game(s);
        }
        drop(old);
        if let Some(done) = saved {
            done.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        drop(starting.map(|t| t.join()));
        // The own server after its player: it saves the world, and the menu's host reads the list anew.
        if let Some(o) = online {
            o.close();
        }
        trs_client::host_link::HostLink::spawn_world(port, &world, modded)
    })
}

/// Plan 76, 13-5: starts a host that joins a server, and that server first if it is the own one.
fn open_join(port: u16, order: NetOrder, character: String, modded: bool, old: Option<SimLink<trs_client::host_link::HostLink>>, starting: Option<HostThread>, before: Option<Arc<Online>>, online: Arc<Online>) -> HostThread {
    std::thread::spawn(move || {
        drop(old);
        drop(starting.map(|t| t.join()));
        if let Some(o) = before {
            o.close();
        }
        let (address, password) = match order {
            NetOrder::Join { address, password } => (address, password),
            NetOrder::Host { world, password } => {
                let cmd = env(trs_client::host_link::ENV_HOST_CMD).unwrap_or_default();
                let saves = trs_client::host_link::cmd_value(&cmd, "-savedirectory").unwrap_or(".").to_string();
                let saves = if modded { std::path::Path::new(&saves).join(trs_game::mods::manage::MODDED).to_string_lossy().into_owned() } else { saves };
                let (server, address) = LocalServer::start(trs_client::host_link::cmd_words(&cmd).first().unwrap_or(&""), &world, &password, &saves)?;
                online.host(server);
                (address, password)
            }
            NetOrder::Cancel => return Err("canceled".into()),
        };
        *online.address.lock().unwrap() = address.clone();
        trs_client::host_link::HostLink::spawn_join(port, &address, &password, &character, modded, &online)
    })
}

/// The host writes the character and the world before it ends (it takes the action at its next tick, so two ticks go out).
fn save_game(s: &mut SimLink<trs_client::host_link::HostLink>) {
    // In lock-step again, so that the two ticks are the ones after the request.
    if let Err(e) = s.stop_clock() {
        eprintln!("[client] stopping the tick clock: {e}");
    }
    s.queue_profile(trs_client::profile_actions::ProfileAction::SaveCharacter);
    for _ in 0..2 {
        if s.tick_with(None).is_err() {
            break;
        }
    }
}

fn main() {
    match run() {
        Ok((stats, load)) => {
            let clean = stats.validation_errors == 0 && stats.validation_warnings == 0;
            std::process::exit(if clean && stats.frames > 0 && load.over == 0 { 0 } else { 1 });
        }
        Err(e) => {
            eprintln!("[client] error: {e}");
            std::process::exit(2);
        }
    }
}

/// `Main.ToggleFullScreen` (windowed and full screen; the borderless mode is not used).
fn toggle_fullscreen(platform: &mut Platform) {
    let next = if platform.mode() == trs_platform::WindowMode::Fullscreen { trs_platform::WindowMode::Windowed } else { trs_platform::WindowMode::Fullscreen };
    if let Err(e) = platform.set_mode(next) {
        eprintln!("[client] fullscreen: {e:?}");
    }
}

/// `Main.SetResolution`: in full screen the picture's size, else the window's.
fn set_resolution(platform: &mut Platform, [w, h]: [i32; 2]) {
    let size = (w as u32, h as u32);
    let done = match platform.mode() {
        trs_platform::WindowMode::Fullscreen => platform.set_full_size(Some(size)),
        _ => platform.request_size(size.0, size.1),
    };
    if let Err(e) = done {
        eprintln!("[client] resolution: {e:?}");
    }
}

/// Plan 72, 10a.12 close-out 2e: what a `config.json` save writes of the window now (see `WindowSave`).
fn window_save(platform: &Platform, persist_fullscreen: bool, initial_window: (u32, u32), config_window: Option<trs_client::config_file::WindowFacts>) -> trs_client::config_file::WindowSave {
    let full = platform.mode() == trs_platform::WindowMode::Fullscreen;
    let (ww, wh) = if full { config_window.map_or(initial_window, |c| (c.width, c.height)) } else { platform.drawable_size() };
    trs_client::config_file::WindowSave {
        facts: trs_client::config_file::WindowFacts { width: ww, height: wh, fullscreen: full },
        write_size: !full && (ww, wh) != initial_window,
        write_fullscreen: persist_fullscreen,
        full_size: platform.full_size(),
    }
}

fn run() -> Result<(FrameStats, LoadFrames), Box<dyn std::error::Error>> {
    // Plan 72, 10a.12 (decision 130): `config.json` in vanilla's keys. Its window size is the default when `TRS_WINDOW` is not set; its
    // `Fullscreen` applies only with `TRS_WINDOW_MODE=config` (a user's saved fullscreen is not forced on a preview run).
    let mut settings_file = trs_client::config_file::SettingsFile::from_env();
    let config_window = settings_file.as_ref().and_then(|f| f.window());
    let (w, h) = env("TRS_WINDOW")
        .and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
        .or(config_window.map(|c| (c.width, c.height)))
        .unwrap_or((1280u32, 720u32));
    let mode = match env("TRS_WINDOW_MODE").as_deref() {
        Some("borderless") => WindowMode::Borderless,
        Some("fullscreen") => WindowMode::Fullscreen,
        // Without a saved choice the game starts in full screen (user, 2026-12-26).
        Some("config") if settings_file.as_ref().and_then(|f| f.fullscreen()).unwrap_or(true) => WindowMode::Fullscreen,
        _ => WindowMode::Windowed,
    };
    let mode_from_config = env("TRS_WINDOW_MODE").as_deref() == Some("config");
    let options = Options {
        validation: env_flag("TRS_VALIDATION", cfg!(debug_assertions)),
        vsync: env_flag("TRS_VSYNC", true),
    };
    let exit_after = env("TRS_EXIT_AFTER_SECS").and_then(|s| s.parse::<f64>().ok()).map(Duration::from_secs_f64);
    let mut limiter = FrameLimiter::new(env("TRS_FPS_CAP").and_then(|s| s.parse().ok()).unwrap_or(0));
    let mut orb = trs_client::online::Orb::default();
    let mut smart_cursor = trs_client::hud_inputs::SmartCursor::default();
    let mut script = env_flag("TRS_TEST_RESIZE", false).then(ResizeScript::new);

    // `TRS_GRAB=frame:path,frame:path`: the visual follow-up's frame grabs (plan 72, "10a visual follow-up status"). The client runs
    // its normal loop on an SDL dummy window and an offscreen Vulkan target of the window's size; at each listed frame (the loop's
    // count, loading frames included) the target is read back and written as a PNG, and the client exits after the last one.
    let mut grabs: Vec<(u64, String)> = env("TRS_GRAB")
        .map(|spec| spec.split(',').filter_map(|p| p.split_once(':').and_then(|(f, path)| Some((f.trim().parse().ok()?, path.trim().to_string())))).collect())
        .unwrap_or_default();
    grabs.sort();
    // `TRS_INPUT_SCRIPT`: scripted window events plus named grabs (input_script.rs); it implies the grab mode.
    let mut input_script = trs_client::input_script::InputScript::from_env();
    let mut script_base: Option<u64> = None;
    let mut script_warm: Option<u64> = None;
    let mut script_cam: ([f32; 2], f32) = ([0.0, 0.0], 1.0);
    let mut tick_log = trs_client::tick_log::TickLog::from_env();
    let grab_mode = !grabs.is_empty() || input_script.is_some();
    if grab_mode && std::env::var_os("SDL_VIDEODRIVER").is_none() {
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
    }
    let mut platform = if grab_mode { Platform::new_without_vulkan("Terraria", w, h, mode)? } else { Platform::new("Terraria", w, h, mode)? };
    if let Some(size) = settings_file.as_ref().filter(|_| mode_from_config && mode == WindowMode::Fullscreen).and_then(|f| f.full_size()) {
        if let Err(e) = platform.set_full_size(Some(size)) {
            eprintln!("[client] resolution: {e:?}");
        }
    }
    let mut renderer = if grab_mode {
        let (gw, gh) = (w, h);
        VulkanRenderer::new_headless(gw, gh, options)?
    } else {
        let extensions = platform.vulkan_instance_extensions()?;
        let p = &platform;
        VulkanRenderer::new(
            &extensions,
            &|_, instance| unsafe { p.create_surface(instance.handle()) }.map_err(|e| trs_render::RenderError(e.0)),
            p.drawable_size(),
            options,
        )?
    };
    let mut loop_frame: u64 = 0;
    // `TRS_GRAB_INPUT`: the grabs' scripted input (hotbar, use, movement, pointer); see `grab_script.rs`.
    let mut grab_script = trs_client::grab_script::GrabScript::from_env();
    macro_rules! grab_hook {
        ($label:lifetime, $size:expr, $world:expr) => {
            if grab_mode {
                while grabs.first().is_some_and(|g| g.0 <= loop_frame) {
                    let (_, path) = grabs.remove(0);
                    let (gw, gh) = $size;
                    match renderer.read_pixels() {
                        Ok(Some(px)) => {
                            trs_client::png::write(&path, gw, gh, &px);
                            eprintln!("[client] grab: frame {loop_frame} written to {path} ({gw}x{gh})");
                            if let Some(v) = &$world {
                                eprintln!("[client] grab: sky time {} day {} colour_of_the_skies {:?} (camera {:?}) graveyard {:.2}", v.sky.time, v.sky.day_time, v.sky_color, v.camera, v.sky.info.graveyard_influence);
                            }
                        }
                        other => eprintln!("[client] grab: frame {loop_frame} not written ({:?})", other.map(|o| o.map(|v| v.len()))),
                    }
                }
                if grabs.is_empty() && !(input_script.is_some() && script_base.is_none()) {
                    break $label;
                }
            }
        };
    }
    eprintln!(
        "[client] {} | drawable {:?} | vsync {} | validation {}",
        renderer.device_name(),
        platform.drawable_size(),
        options.vsync,
        if renderer.validation_on() { "on" } else { "off" }
    );

    // Nothing of mods, unless the host starts at once with the saves of games with mods.
    if let Some(saves) = env(trs_client::host_link::ENV_HOST_CMD).as_deref().and_then(|c| trs_client::host_link::cmd_value(c, "-savedirectory")) {
        trs_client::mod_items::replace(saves);
    }
    let mut content = Content::new();
    if let Some(spec) = env("TRS_LOAD") {
        content.request_groups(&spec);
    }
    // Plan 72, 10a.3: the content loading state (on by default; TRS_CONTENT=0 turns it off).
    let mut loader = trs_client::loading::Loader::from_env(&content, settings_file.as_ref().is_some_and(|f| f.skip_splash()));
    // Plan 72, 10a.1: the host link (TRS_HOST_PORT / TRS_HOST_CMD); none when neither is set, and the frame is as before.
    // Plan 72, round 9: with vsync on a real window and no explicit `TRS_LINK_FPS`, the tick rate starts unpaced (vsync paces) and the pace
    // probe (`pace.rs`) turns the 60 Hz software limiter on only for a display faster than 60 Hz.
    // Step 11b: play runs on the sim thread's 60 Hz clock instead (`sim_clock.rs`); this pacing serves the lock-step runs.
    let link_fps_set = std::env::var_os(frame::ENV_LINK_FPS).is_some();
    let tick_clock = frame::clock_from_env(grab_mode);
    let mut pace_probe = (!grab_mode && !tick_clock && !link_fps_set && options.vsync).then(trs_client::pace::PaceProbe::default);
    // Plan 76, 13-5: the stay on a server. Declared before the host's link, so that an own server ends after it.
    let mut online: Option<Arc<Online>> = None;
    let mut sim = frame::host_link_from_env()?.map(|l| SimLink::paced(l, if pace_probe.is_some() { 0 } else { frame::link_fps_from_env() }));
    // Step 11e: smooth motion above 60 Hz, off by default.
    let smooth = trs_client::smooth::from_settings(env(trs_client::smooth::ENV_SMOOTH).as_deref(), settings_file.as_ref().is_some_and(|f| f.smooth_motion()));
    if smooth && tick_clock {
        eprintln!("[client] smooth motion: on (frames between two ticks show positions between them)");
        if let Some(s) = &mut sim {
            s.set_smooth(true);
        }
        // The frames no longer wait for ticks: without vsync something else has to hold them.
        if !options.vsync && env("TRS_FPS_CAP").is_none() {
            limiter.set_fps(240);
        }
    }
    // Plan 72, 10a.4 side block: a linked client defaults the plan 69 layer switches on (switches.rs); the file path keeps them off.
    trs_client::switches::set_linked(sim.is_some());
    // Plan 74, 15-9b: the world the host has open; a Play of another one starts the host again with it.
    let host_cmd = env(trs_client::host_link::ENV_HOST_CMD).filter(|_| sim.is_some()).unwrap_or_default();
    let menu_world = trs_client::host_link::cmd_value(&host_cmd, "-world").unwrap_or_default().to_string();
    let link_port = frame::port_from_env(env(trs_client::host_link::ENV_HOST_PORT).as_deref(), Some(host_cmd.as_str()).filter(|c| !c.is_empty()))?.unwrap_or(frame::DEFAULT_HOST_PORT);
    // The host that starts, with the world a Play asked for (none: the host behind the menu).
    let mut opening: Option<(HostThread, Option<String>)> = None;
    // The mods of the side the menu turns to are read; the host of the other side ends when they are.
    let (mut reading, mut other_side): (Option<std::thread::JoinHandle<()>>, _) = (None, None);
    let mut arriving: Option<Arriving> = None;
    // Save and Quit: set once the game is written.
    let mut saving: Option<Arc<AtomicBool>> = None;
    // A game is being played (not the title menu), and Save and Quit was pressed.
    // `leave_world` because a game with mods ended by itself: there is nothing to save.
    let mut crashed = false;
    let (mut in_world, mut leave_world) = (!env_flag("TRS_MENU", false), false);
    let mut map_save: Option<trs_client::map_save::MapSave> = None;
    let mut world = match env("TRS_WORLD") {
        // Plan 72, 10a.4: with a host link the tiles come from the link (the tile feed below), not from the file.
        Some(path) if sim.is_some() => {
            eprintln!("[client] TRS_WORLD={path} not read: the host link feeds the tiles (plan 72, 10a.4)");
            None
        }
        Some(path) => {
            let t = Instant::now();
            let w = trs_world::wld::load(std::path::Path::new(&path)).map_err(|e| format!("{path}: {e}"))?;
            eprintln!("[client] world {} ({}x{}) read in {:?}", w.name, w.width, w.height, t.elapsed());
            let (sx, sy) = env("TRS_WORLD_AT")
                .and_then(|s| s.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
                .unwrap_or(w.spawn);
            let mut v = WorldView::new(w, 1);
            v.look_at_tile(sx, sy);
            if let Some(t) = env("TRS_TIME").and_then(|t| t.split_once(':').and_then(|(h, m)| Some(h.parse::<f64>().ok()? + m.parse::<f64>().ok()? / 60.0))) {
                v.set_clock(t);
            }
            if !env_flag("TRS_LIGHTING", true) {
                v.lighting = None;
            }
            v.zoom_by(env("TRS_WORLD_ZOOM").and_then(|z| z.parse::<f32>().ok()).unwrap_or(1.0) - 1.0);
            Some(v)
        }
        None => None,
    };
    // Plan 72, 10a.4: the live world, from the host's tiles (one priming tick sizes it), when a link is on and no file is named.
    let mut tile_feed: Option<trs_client::tile_feed::TileFeed> = None;
    let mut reveal_ready_frames: u32 = 0;
    if let (None, Some(s)) = (&world, sim.as_mut()) {
        let (v, feed) = open_live_view(s, None)?;
        world = Some(v);
        tile_feed = Some(feed);
    }
    let mut effects = match &world {
        Some(v) => Effects::from_env().map(|mut fx| {
            fx.load_world(&v.world, tile_feed.as_ref());
            fx
        }),
        None => None,
    };
    let mut scene_last_pos: Option<[f32; 2]> = None;
    // `Main.BlackFadeIn` (Main.cs 558): 255 after `BlackFadeCameraTeleport` (a respawn or a camera jump of `BlackFadeDist`), minus 25 per drawn frame.
    let mut black_fade_in: i32 = 0;
    // The local player's death position while dead (`Player.Spawn` compares it with the spawn point: `SpectatingCameraPosition`).
    let mut dead_at: Option<[f32; 2]> = None;
    let mut fx_last = Instant::now();
    let mut held = [false; 4];
    let mut zoom_keys = [false; 2];
    // Plan 72, 10a.11 follow-up 7c: the CPU blur is bit equal to the GPU one (trs_render_vk tests/light.rs) and the GPU call waits for its result:
    // 190 us against 970 us a frame at 1080p, 480 against 1,680 at 4K (`world_bench`), so the CPU blur is the default; `TRS_LIGHT_GPU=1` keeps the GPU one.
    let light_gpu = env_flag("TRS_LIGHT_GPU", false);
    let auto_pan: f32 = env("TRS_WORLD_PAN").and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let mut world_cpu = Duration::ZERO;
    let mut world_cpu_max = Duration::ZERO;
    let mut world_frames = 0u32;
    let exit_when_loaded = env("TRS_EXIT_WHEN_LOADED").and_then(|s| s.parse::<f64>().ok()).map(Duration::from_secs_f64);
    let mut load = LoadFrames::default();
    let mut last_frame: Option<Instant> = None;

    let start = Instant::now();
    let mut events = Vec::new();
    let mut sprites = Vec::new();
    let mut last_report = Instant::now();
    let mut frames_at_report = 0u64;
    let mut fps = trs_client::fps::Fps::new(Instant::now());
    // The entity stand-ins' source (plan 69 7a): the snapshot dump named by TRS_SNAPSHOT_DUMP, else the fixture.
    let entities = trs_client::entities::source();
    // The NPC layer (TRS_NPCS=1): its rows replace the NPC rows of the entity stand-ins.
    let mut npcs = Npcs::from_env();
    let npc_rows = npcs.as_ref().is_some_and(|n| n.has_rows());
    // The projectile layer (TRS_PROJ=1): its rows replace the projectile rows of the entity stand-ins.
    let mut projs = Projs::from_env();
    // The background layer (TRS_BG=1, plan 69 7f1c, 7f3): its state runs per client tick and its sprites are drawn first.
    let mut bg = Background::from_env();
    // A linked client ticks the background once per drawn frame (item 12 of the visual follow-up: no wall-clock ticks).
    if let Some(b) = bg.as_mut() {
        b.lock_step = sim.is_some();
    }
    // Plan 69, 7g5 s7 (`TRS_FILTERS=1`): the screen filters; `None` runs nothing.
    let mut filters = trs_client::filters::FilterLayer::from_env();
    if let (Some(b), Some(v)) = (bg.as_mut(), world.as_ref()) {
        b.set_world(&v.world);
    }
    // The held snapshot the background reads each tick (plan 69, 7f2): only when a dump is named, as the other layers.
    // The held snapshot of the dump named by TRS_SNAPSHOT_DUMP, read once: the layers' source when no host is linked (10a.1).
    let dump_held: Option<Snapshot> = env("TRS_SNAPSHOT_DUMP").filter(|p| !p.is_empty()).map(|_| trs_client::entities::source_snapshot());
    // The player layer (TRS_PLAYERS=1, plan 69, 7e1-7e2): its draw sets come from the same held snapshot, per client tick.
    let mut players = PlayerLayer::from_env();
    // L3 part E (2026-12-11): the local player's `gravDir` (slot 0, `NativeWorld::my_player`) from the snapshot dump, when there is
    // one; 1 otherwise. Not 1: the world is drawn in the flipped view (vanilla's FlipVertically, Main.cs 63364).
    // Plan 69, 7g6 s4: the sim's light list (snapshot version 36) from the same dump.
    let mut entity_lights = trs_client::lights::EntityLights::from_env();
    let proj_rows = projs.as_ref().is_some_and(|p| p.has_rows());
    let entities: Vec<_> = entities.into_iter().filter(|e| !(npc_rows && e.kind == Kind::Npc) && !(proj_rows && e.kind == Kind::Projectile)).collect();
    let entity_alpha = env("TRS_ENTITY_ALPHA").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.5);
    // Audio (plan 70, 8h9): off unless `TRS_AUDIO=1` (and a build with `--features audio`).
    let mut audio = trs_client::audio::AudioHarness::from_env();
    // Plan 72, 10a.10: the scene metrics and ambience scan state (client-kept).
    let mut tile_anim = trs_client::tile_anim::TileAnim::default();
    let mut chest_lids = trs_client::chest_lids::ChestLids::default();
    let mut gulps: Vec<(i32, i32)> = vec![];
    // Plan 80, V-1 to V-3: the items that lie around, the wall of flesh, the Moon Lord's end, and what stands around the players.
    let mut items = trs_client::items::Items::default();
    let mut furniture = trs_client::furniture::Furniture::default();
    let mut waves = trs_client::water::Waves::new(content.asset_root());
    let mut fall_rand = trs_world::rng::UnifiedRandom::new(922);
    let mut wof = trs_client::wof::Wof::default();
    let mut drama = trs_client::moon_lord::Drama::default();
    let mut ring_rand = trs_world::rng::UnifiedRandom::new(229);
    let mut player_fx = trs_client::player_effects::PlayerEffects::default();
    let mut scene_driver = trs_client::audio_scene::SceneDriver::new();
    // `Main.lightning` and its speed, decay and thunder delay (Main.NewLightning, UpdateWeather); the client's own random.
    let mut lightning_state = trs_client::lightning::Lightning::new();
    // V-10: what moves the camera and darkens the screen, the flare, and how much of the sun is free.
    let mut cam_moves = trs_client::shake::Camera::default();
    let mut flare = trs_client::sun::Flare::default();
    let mut sun_seen = 0f32;
    let mut audio_last = Instant::now();
    // Input layer (plan 71, 9f1): off unless `TRS_INPUT=1`; the keyboard handler below stays the default path.
    let mut input = trs_client::input_harness::InputHarness::from_env();
    if let (Some(h), true) = (input.as_mut(), input_script.is_some()) {
        h.force_focus = true;
    }
    // Plan 72, 10a.2: the layer driver (`DrawInterface`): vanilla's 43 layers each frame; none is wired to a draw yet.
    let mut layers = trs_ui::layer_driver::LayerDriver::vanilla();
    // Plan 72, 10a.9a: the client-kept minimap and full map state (built with the world, on the first frame that has one).
    let mut map_client: Option<trs_client::map_client::MapClient> = None;
    // The map's sound ids of this frame (`PlaySound` of the fullscreen block and the overlay), queued to the audio after the draw.
    let mut map_sounds: Vec<u16> = Vec::new();
    // Plan 72, 10a.9b: the bestiary screen (the inventory button opens it, the Fancy UI layer draws it) and whether its search box
    // holds the OS text input.
    let mut bestiary = trs_client::bestiary_client::BestiaryClient::default();
    let mut bestiary_text_on = false;
    // Plan 72, 10a.9c: the emote menu (the inventory's emote button opens it, the Fancy UI layer draws it, a pick is kind 20).
    let mut emote = trs_client::emote_client::EmoteClient::default();
    // Plan 72, 10a.9e: the creative powers page (`Main.CreativeMenu`). The toggle is the edge of the creative bit the input harness
    // sends (`IN_CREATIVE_MENU`, set by `ToggleCreativeMenu`'s trigger); the edge is taken once per frame, in the frame loop below.
    let mut creative = trs_client::creative_client::CreativeClient::default();
    let mut hover_state = trs_client::hover_facts::HoverState::default();
    let (mut creative_bit_prev, mut creative_toggle_pending) = (false, false);
    // Plan 72, 10a.9 follow-up item 1: the client-kept `Main.playerInventory` (the bestiary button and the inventory gate read it).
    let mut inventory = trs_client::inventory_toggle::InventoryToggle::default();
    let mut keyboard_mode = trs_client::keyboard_mode::KeyboardMode::default();
    // The chest its key opens, and the point aimed at while the key counts.
    let mut chest_use: Option<([f32; 2], std::time::Instant)> = None;
    // The options of who is spoken to, as they were drawn last (kind and place), and the one a key chose.
    let mut talk_options: Vec<(i32, [i32; 4])> = Vec::new();
    let mut talk_pick: Option<i32> = None;
    // The hotbar slot the bag was closed on.
    let mut hotbar_pick: Option<i32> = None;
    // Plan 72, 10a.9 follow-up item 4: the mouse text state (layer 33 and the pending pass) and this frame's hover name
    // (`hoverItemName`, `rare`: set by the hover producers, read by layer 33; reset at the start of each draw).
    let mut mouse_text = trs_client::mouse_text_client::MouseTextClient::default();
    let mut mouse_hover: Option<(String, i32)> = None;
    // Plan 72, 10a.9 round 4 item 4: `Main.HoverItem`, the item record behind the hover name (the producers set both); its type takes the box.
    let mut hover_item: Option<terraria_rs::item_record::ItemRecord> = None;
    // `item.BestiaryNotes` of the hovered record (the bestiary's item lines), one tooltip line each.
    let mut hover_notes: Option<String> = None;
    let mut blocked_named = false;
    let (mut layer_frames, mut layer_visits) = (0u64, 0u64);
    // Plan 72, 10a.9f: the in-game options window and the settings button (`IngameOptions`), the achievements page it opens
    // (`IngameFancyUI.OpenAchievements`), and the fullscreen toggle the window asks for (applied after the layer chain).
    let mut options = trs_client::options_client::OptionsClient::default();
    if let Some(f) = &settings_file {
        let mut s = options.settings().clone();
        f.apply_to(&mut s);
        if !f.has_ui_scale() {
            // `shouldSetDefaultUIScale`: by the height the game is shown at.
            let height = if mode == WindowMode::Windowed { h } else { platform.drawable_size().1.max(h) };
            s.ui_scale_wanted = trs_client::hud_inputs::default_ui_scale(height);
            s.ui_scale = s.ui_scale_wanted;
        }
        options.set_settings(s);
        if let Some(l) = f.language() {
            eprintln!("[client] language in the config: {l} (the client has the English tables only; it is kept and written back as it is)");
        }
        eprintln!("[client] settings: {} ({}, writes {})", f.path().display(), if f.loaded() { "read" } else { "absent: the defaults" }, if std::env::var("TRS_CONFIG_WRITE").is_ok_and(|v| v == "0") { "off" } else { "on" });
    }
    let mut options_save_settings = false;
    let initial_settings = options.settings().clone();
    let initial_window = (w, h);
    let mut achievements = trs_client::achievements_client::AchievementsClient::default();
    // Plan 72, 10a.9 decision 2: the achievement list and completion bits, kept from the progress feed (kind 0x8D).
    let mut ach_feed = trs_client::achievements_client::AchievementFeed::default();
    let mut ach_listed = None;
    let mut options_fullscreen = false;
    let mut resolution: Option<[i32; 2]> = None;
    // `Main.PendingResolutionWidth`, `Height`: the size last asked for, or the window's own once it was resized by hand. A window that may not
    // be as large as asked keeps the asked size here, so the next click goes on from it.
    let mut window_seen = [0i32; 2];
    let mut resolution_asked: Option<Instant> = None;
    let mut window_tell = Some(Instant::now());
    let mut focused = true;
    // What the game was last told of the settings, and whether it stands still.
    let mut told_settings: Option<Vec<u8>> = None;
    let mut map_button_pressed = false;
    // Plan 72, 10a.12 close-out 2e: `Fullscreen` is written only when the config's value was applied (`TRS_WINDOW_MODE=config`) or the player
    // toggled it. A language chosen in the title menu is written with that frame's SaveSettings.
    let mut fullscreen_toggled = false;
    // Plan 72, 10a.9f decision 10: the window's "Save and Quit" (`MenuClient::return_to_title`, after the draw).
    let mut options_save_quit = false;
    // Plan 72, 10a.5 (asset bridge): the production UI assets, fonts and the sprite remap. Off unless `TRS_UI_BRIDGE=1`, which runs
    // the bridge each frame with nothing drawn into it (the report line at exit shows what loaded).
    let ui_bridge_on = env_flag("TRS_UI_BRIDGE", false);
    let mut ui_bridge = trs_client::ui_bridge::UiBridge::new();
    let mut ui_batch = trs_render::ui::UiBatch::new();
    // Plan 72, 10a.8a (TRS_MENU=1): the title menu runs before the world (menu_client.rs). `TRS_MENU_SEED` seeds its stream.
    let menu_on = env_flag("TRS_MENU", false);
    let menu_seed = env("TRS_MENU_SEED").and_then(|v| v.parse().ok()).unwrap_or_else(|| if grab_mode { 1 } else { trs_client::new_world::Moment::now().random });
    let mut menu = trs_client::menu_client::MenuClient::new(menu_seed);
    menu.start_with = env("TRS_PLAY").and_then(|v| v.split_once('|').map(|(who, place)| [who.to_string(), place.to_string()]));
    // What passes by behind it; its pictures are asked for now, so they are there with the menu.
    let mut menu_scene = bg.as_ref().filter(|_| menu_on).map(|b| trs_client::menu_scene::MenuScene::new(b, menu_seed));
    if let Some(s) = &mut menu_scene {
        s.advance(platform.drawable_size(), Default::default(), false, true, true);
        s.draw(&mut content, &renderer, &|id| renderer.texture_size(id), &mut Vec::new());
    }
    menu.set_saves(trs_client::host_link::cmd_value(&host_cmd, "-savedirectory").map(Into::into));
    // The achievements of the save folder, for the page of the title; a running world tells its own.
    let mut stored_achievements = menu.worlds_folder.as_ref().and_then(|w| w.parent()).filter(|_| menu_on).and_then(|d| {
        let folder = d.to_string_lossy().into_owned();
        // The game's start needs more stack than a thread has.
        std::thread::Builder::new().name("achievements".into()).stack_size(1 << 28).spawn(move || trs_game::tell::stored_achievements(&folder)).ok()
    });
    let mut bestiary_pictures = menu.worlds_folder.as_ref().and_then(|w| w.parent()).map(|f| trs_client::bestiary_pictures::BestiaryPictures::new(f.to_path_buf()));
    let mut menu_figures = menu.worlds_folder.as_ref().and_then(|w| w.parent()).filter(|_| menu_on).map(trs_client::menu_figures::Figures::new);
    let mut credits_stage = menu.worlds_folder.as_ref().and_then(|w| w.parent()).filter(|_| menu_on).map(|d| trs_client::credits_stage::Stage::new(d, menu_seed));
    let servers_file = menu.worlds_folder.as_ref().and_then(|w| w.parent()).map(|d| d.join("servers.dat"));
    menu.net.recent = servers_file.as_deref().map(trs_client::online::recent).unwrap_or_default();
    // Plan 72, 10a.12 close-out 2d: the controls profiles come from `input profiles.json` next to the config (TRS_INPUT_PROFILES, else
    // TRS_SAVE_DIR, else the folder of TRS_CONFIG); none of them set: the presets, nothing read or written.
    if let Some(dir) = env("TRS_INPUT_PROFILES").filter(|d| !d.is_empty()).or_else(|| trs_client::input_harness::profiles_dir_from(std::env::var_os("TRS_SAVE_DIR"), std::env::var_os("TRS_CONFIG"))) {
        let read = menu.controls.attach_profile_file(std::path::Path::new(&dir));
        eprintln!("[client] controls profiles: {dir}/input profiles.json ({})", if read { "read" } else { "absent: the presets" });
        // Games with mods have controls of their own, beside their characters and worlds.
        if let Some(saves) = &menu.mods.saves {
            menu.controls.attach_modded(&saves.join(trs_game::mods::manage::MODDED));
        }
    }
    // Plan 72, 10a.10: the menu starts from the harness's volumes (the config's, when TRS_CONFIG is set).
    {
        // Plan 72, 10a.12: the title menu's pages read the options client's settings and the config's volumes.
        let s = options.settings();
        menu.settings = s.clone();
        menu.volumes = options.volumes();
    }
    if let Some(a) = audio.as_ref() {
        menu.volumes = a.volumes();
    }
    let mut menu_facts = trs_client::menu_client::MenuFacts::default();
    let mut menu_report = trs_client::menu_client::MenuDrawReport::default();
    let mut menu_draws_seen = 0u64;
    // Plan 72, 10a.8 follow-up item 3: the OS text input runs while a menu text box is open.
    let mut menu_text_input_on = false;
    // `Main.fadeCounter`: the splash's black lifts from the first page.
    let (mut menu_fade, mut menu_fade_of) = (0, 1);
    // The key of a rebind that was waiting is not a key of the menu.
    let mut key_was_captured = false;
    // The letter of that key, and those it gives while it is held, are no text; until it is let go.
    let mut no_text = false;
    // Plan 72, 10a.7 item 2 (popups): the static PopupText slots, replayed once per host tick and drawn every frame.
    let mut item_popups = trs_ui::item_popup::ItemPopupManager::default();
    // Plan 72, visual follow-up item 13: the combat text slots (`Main.combatText`), and their random stream. The dust and gore of the feed go to the effects' pools.
    let mut combat_texts = trs_client::hit_feed::CombatTextPool::default();
    let mut combat_rng = trs_world::rng::UnifiedRandom::new(0x7E57_C0DE);
    let mut hit_counts = [0u64; 3];
    // Plan 72, 10a.7 follow-up item 1 (decision 1): the achievement complete cards (vanilla's notification tracker).
    let mut achievement_popups = trs_ui::in_game_popups::InGameNotifications::new();
    // Plan 72, 10a.7 follow-up item 3e: the client's own random stream for the fire dust (vanilla's Main.rand on the client).
    let mut flash_rng = terraria_rs::unified_random::UnifiedRandom::new(20261219);
    // Plan 72, 10a.7 item B (hair window): the window's client state and its labels (loaded with the localization).
    let mut hair_client = trs_client::hair_window_layer::HairClient::default();
    let mut hair_labels: Option<trs_client::hair_window_layer::HairLabels> = None;
    // Plan 72, 10a.7 item C (dresser window): the window's client state (its labels are the hair window's).
    let mut dresser_client = trs_client::dresser_window_layer::DresserClient::default();
    // Plan 72, 10a.5 (part 2): the HUD layers. The client-kept values (buff alpha, cursor pulse, button edges), the mouse of the
    // frame (a raw collector over the same events), and the strings (filled once the English tables are loaded).
    let mut hud = trs_client::hud::HudState::new();
    // Plan 72, 10a.6 item 1: the inventory layer's client-kept state (coin slots, sort hover); the open path waits for 10a.11.
    // Why the recipe under the mouse cannot be made (a line of its tooltip).
    let mut recipe_missing: Option<String> = None;
    let mut inv_state = trs_client::inventory_layer::InventoryState::new();
    // Plan 72 10b-11: the item registry's count (the C# bridge sets the host's). Without it every item's defaults are refused here, and the
    // recipe list and the cursor item did not draw. The items of mods count on top of it (`modded`).
    if let Err(e) = terraria_rs::item::registry::set_item_count(terraria_rs::item::defaults_table::VANILLA_ITEM_COUNT) {
        eprintln!("[client] item registry count: {e}");
    }
    // Plan 72, 10a.6 item 4: the recipe book (built once) and the English `Lang.inter` table (loaded with the HUD labels).
    let mut craft_book: Option<terraria_rs::item::recipe::RecipeBook> = terraria_rs::item::recipe::RecipeBook::build().ok();
    let mut craft_inter: Option<Vec<String>> = None;
    let mut mod_names = 0;
    let mut mod_recipes = 0;
    // The live route of the inventory's records (kinds 8-10 and the kind 23 hover); the queue is read by the host from 10a.11 on.
    let mut inv_route = trs_client::route_live::LiveRoute::new();
    // A loadout's button is its key for a tick.
    let mut loadout_pressed: u32 = 0;
    // Plan 72, 10a.6 item 2: `Main.invAlpha` (the client-kept fade, decision 71; stepped by layer 24, `inventoryBack` is its byte).
    let mut inv_alpha = trs_ui::glow::InvAlphaState::new();
    let mut hud_input = trs_platform::RawInputCollector::new();
    let mut hud_labels: Option<trs_client::hud::HudLabels> = None;
    let mut hud_labels_tried = false;
    // Plan 72, 10a.5 pass 4 (layer 2): the info accessories' strings (built with the HUD labels).
    let mut info_texts: Option<trs_client::info_text::InfoTexts> = None;
    // Plan 72, 10a.5 pass 5 (layer 4): the invasion bar's strings.
    let mut invasion_strings: Option<trs_ui::invasion_bar::InvasionStrings> = None;
    // Plan 72, 10a.6 item 2: the chest, bank and shop legacy strings (`container_frame::chest_lang`), loaded with the HUD labels.
    let mut chest_lang: Option<trs_ui::inworld::ChestLang> = None;
    // Plan 72, 10a.6 item 1: the banner window's strings (`GameUI.BannersTitle`, `GameUI.BannersWindow`).
    let mut banner_strings: Option<trs_client::banner_frame::BannerStrings> = None;
    // Plan 72, 10a.7: the chat, NPC and sign dialog and death screen (client-kept values in `chat_frame::ChatFrame`).
    let mut chat = trs_client::chat_frame::ChatFrame::new();
    // Plan 72, 10b-12c and 10b-13: the carried town NPC, the feed's last tick, and the platform's text input for the chat.
    let mut town_client = trs_client::town_client::TownClient::default();
    let mut town_tick = None;
    // The full map's keys (Player.cs 24964-24990, 25157-25179): W, A, S, D held, and the map key (M) held since it closed the map.
    let mut pan_keys = [false; 4];
    let mut map_key_shut = false;
    let mut chat_text_on = false;
    // Plan 82, 14d and 14e: what mods show, and their keys.
    let mut mod_show = trs_client::mod_show::ModShow::default();
    // The sign's text and the chest's name being written, and the info and builder icons under the pointer (`infoAccMouseOver`, `toggleAccMouseOver`).
    let mut game_text = trs_client::game_text::GameText::default();
    let mut icons_over = [-1i32; 2];
    // The client action frames (chat text, clothes window) of this frame, for the next tick request.
    let mut client_actions: Vec<Vec<u8>> = Vec::new();
    layers.mark_wired("Vanilla: Resource Bars");
    layers.mark_wired("Vanilla: Cursor");
    layers.mark_wired("Vanilla: Hotbar");
    layers.mark_wired("Vanilla: Info Accessories Bar");
    layers.mark_wired("Vanilla: Builder Accessories Bar");
    layers.mark_wired("Vanilla: Invasion Progress Bars");
    layers.mark_wired("Vanilla: MP Player Names");
    layers.mark_wired("Vanilla: Entity Health Bars");
    layers.mark_wired("Vanilla: Town NPC House Banners");
    layers.mark_wired("Vanilla: Inventory");
    layers.mark_wired("Vanilla: Mouse Item / NPC Head");
    layers.mark_wired("Vanilla: Interface Logic 2");
    layers.mark_wired("Vanilla: Player Chat");
    layers.mark_wired("Vanilla: NPC / Sign Dialog");
    layers.mark_wired("Vanilla: Death Text");
    layers.mark_wired("Vanilla: Sign Tile Bubble");
    layers.mark_wired("Vanilla: Hair Window");
    layers.mark_wired("Vanilla: Achievement Complete Popups");
    layers.mark_wired("Vanilla: Dresser Window");
    layers.mark_wired("Vanilla: Map / Minimap");
    // Plan 72, 10a.9b: the Fancy UI layer runs the bestiary state only (the bars, mouse over and cursor of `IngameFancyUI.Draw` are owed).
    layers.mark_wired("Vanilla: Fancy UI");
    // Plan 72, 10a.9f: the options window (layer 11, it stops the chain while open) and the settings button (layer 28).
    layers.mark_wired("Vanilla: Ingame Options");
    layers.mark_wired("Vanilla: Settings Button");
    layers.mark_wired("Vanilla: Mouse Text");
    // Plan 72, 10a.9 round 4 item 4: layer 39, the world hovers (dropped items, other players, NPC names).
    layers.mark_wired("Vanilla: Mouse Over");
    // Plan 72, round 9: layer 40, the interact item icon (the host's cursor icon, the held item's cached icon).
    layers.mark_wired("Vanilla: Interact Item Icon");
    trs_client::world_marks::LAYERS.iter().for_each(|l| {
        layers.mark_wired(l);
    });
    let mut marks = trs_client::world_marks::WorldMarks::default();
    // `Main.npcChatRelease`: false after an NPC click until the right button is released.
    let mut npc_chat_release = true;
    // Plan 72, round 9: the interact feed's cursor icon (layer 40), the client-kept icon cache, and `HoveringOverAnNPC` of the frame.
    let mut last_view_logged: (u32, u32) = (0, 0);
    let mut interact_cache = trs_client::interact_feed::IconCache::default();
    let mut hovering_npc = false;
    // Plan 72, 10a.11: the pointer and the layers' mouse-interface flag of the last frame, the held hotbar key and `Main.blockMouse`.
    let mut last_aim = trs_client::host_link::Aim::default();
    let mut frame_mouse_interface = false;
    let mut last_mouse_interface = false;
    let mut prev_hud_left = false;
    // TRS_AUTOSAVE_S: another time than vanilla's ten minutes (for checks).
    let autosave_every = Duration::from_secs(env("TRS_AUTOSAVE_S").and_then(|s| s.parse().ok()).unwrap_or(600));
    let mut autosave_last = Instant::now();
    let mut block_mouse = trs_client::input_send::BlockMouse::default();
    let mut hotbar_prev_key: Option<i32> = None;
    // The slot the pointer was on in the last frame.
    let mut pointed: Option<trs_client::slot_clicks::Slot> = None;
    // Step 11c: the slot sent last and the ticks seen since. Until the snapshot shows it, a wheel step counts from it, not from the old slot.
    let mut hotbar_sent: Option<(i32, usize)> = None;
    // The buff type under the mouse this frame (147 is the banner buff: `Main.bannerMouseOver`), -1 for none.
    let mut buff_hover_type: i32 = -1;
    // Plan 72, round 9 (choppy movement): `TRS_FRAME_CSV=path` writes one row per drawn world frame: frame, ms since start, ms since the
    // last row, ms the host tick request took, host ticks consumed since the last row, the snapshot tick, the camera, the player's
    // position, ms of the render call. `tools/frame-hist.py` turns it into the histograms.
    let mut frame_csv: Option<std::io::BufWriter<std::fs::File>> = env("TRS_FRAME_CSV").and_then(|p| std::fs::File::create(p).ok()).map(|f| {
        use std::io::Write;
        let mut w = std::io::BufWriter::new(f);
        let _ = writeln!(w, "frame,t_ms,dt_ms,tick_wait_ms,ticks,snap_tick,cam_x,cam_y,player_x,player_y,render_ms");
        w
    });
    let mut pace_last: Option<Instant> = None;
    let slow_frame = Duration::from_millis(env("TRS_SLOW_FRAME_MS").and_then(|s| s.trim().parse().ok()).unwrap_or(0));
    let (mut csv_last, mut csv_tick_wait, mut csv_prev_tick): (Option<Instant>, f64, Option<u32>) = (None, 0.0, None);
    let mut stages = trs_client::stages::Stages::from_env();
    let mut frame_began = Instant::now();
    let mut spare = trs_client::spare_memory::Spare::default();
    'main: loop {
        stages.frame();
        if frame_began.elapsed() > Duration::from_millis(30) {
            trs_client::debug_eprintln!("[slow frame] {loop_frame}: {:.0} ms", frame_began.elapsed().as_secs_f64() * 1000.0);
        }
        frame_began = Instant::now();
        loop_frame += 1;
        fps.frame(frame_began);
        events.clear();
        platform.poll_events(&mut events);
        if let Some(sc) = input_script.as_mut() {
            // The script starts after the splash and a warm-up (on-demand textures load in the first frames of the world).
            let splash_over = loader.as_ref().map_or(true, |l| !l.active());
            if splash_over && script_warm.is_none() {
                script_warm = Some(loop_frame);
            }
            let warm = env("TRS_SCRIPT_WARMUP").and_then(|v| v.parse::<u64>().ok()).unwrap_or(150);
            let have = world.is_some() && sim.as_ref().is_some_and(|s| s.snapshot().is_some()) && script_warm.is_some_and(|w| loop_frame >= w + warm);
            if script_base.is_none() && have {
                script_base = Some(loop_frame);
                let dir = env("TRS_GRAB_DIR").unwrap_or_else(|| ".".to_string());
                for (t, name) in &sc.grabs {
                    grabs.push((loop_frame + t, format!("{dir}/{name}.png")));
                }
                grabs.sort();
                if let (Some(t), Some(l)) = (&mut tick_log, Some(loop_frame)) {
                    t.base = l;
                }
            }
            if let Some(b) = script_base {
                let tick = loop_frame - b;
                let centre = sim.as_ref().and_then(|s| s.snapshot()).and_then(|sn| trs_client::hud_inputs::local_player(&sn.players, &sn.entities)).map(|(_, r)| [r.x + 10.0, r.y + 21.0]);
                let (cam, zoom) = script_cam;
                let tl = cam; // the top left of the view (`script_cam` is `hud_screen.camera`)
                let evs = sc.events(tick, &|dx, dy| centre.map(|c| ((c[0] + dx - tl[0]) * zoom, (c[1] + dy - tl[1]) * zoom)));
                events.extend(evs);
                if sc.end.is_some_and(|e| tick >= e) && grabs.first().map_or(true, |g| g.0 > loop_frame) {
                    break 'main;
                }
            }
        }
        for e in &events {
            hud_input.push(e);
        }
        let capturing = menu.controls.listening.is_some();
        no_text &= !events.iter().any(|e| matches!(e, Event::Key { repeat: false, .. }));
        // A box of the game takes the keys (the bestiary's search, a chest's name, a sign).
        let box_writing = bestiary.text_input_wanted() || creative.text_input_wanted() || inv_state.crafting_window.text_input_wanted() || inv_state.chest.rename.active || game_text.on_sign() || in_world && (menu.mods.is_open() || menu.controls.writes() || mod_show.writes());
        // The letters on things in the world (the keyboard alone) take the keys too.
        let other_writing = box_writing || keyboard_mode.picks();
        if let Some(h) = &mut input {
            for e in &events {
                h.event(e);
            }
            if menu.controls.take_edited() {
                h.set_profile(&menu.controls.profile);
            }
            let (bind, mode) = menu.controls.listening.as_ref().map_or((None, trs_ui::controls_screen::InputMode::Keyboard), |(b, m)| (Some(b.as_str()), *m));
            h.listen_for(bind, trs_client::controls_client::in_mode(mode));
            h.set_writing_text(chat.drawing_player_chat || other_writing || map_key_shut || map_client.as_ref().is_some_and(|m| m.view.fullscreen));
            h.keyboard_only = in_world && menu.keyboard_only() && !capturing;
            h.keyboard_places = keyboard_mode.aim.places();
            h.frame(&platform);
            // `PlayerInput.ListenFor`: this tick's key is the bind's, for the game too.
            if capturing {
                if let Some(p) = h.captured().cloned() {
                    menu.controls.take_captured(&p);
                    key_was_captured = true;
                    if let Some(a) = &mut audio {
                        a.queue_fx([trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(12))]);
                    }
                }
            }
            trs_client::wheel::set(h.wheel());
        }
        // The keyboard alone (plan 86): with the bag open the keys of walking move its highlight, and nothing in the world.
        let keyboard_open = in_world && inventory.open() && !options.window_open() && !menu.page_over_world() && !map_client.as_ref().is_some_and(|m| m.view.fullscreen) && menu.keyboard_only();
        if let Some(h) = &mut input {
            // Before the frame, so that the press counts in it.
            for e in &events {
                if let Some((name, pressed, repeat)) = trs_client::controls_client::press_name(e) {
                    let writing = capturing || chat.drawing_player_chat || box_writing;
                    keyboard_mode.key(name, pressed, repeat, writing);
                } else if matches!(e, Event::FocusLost) {
                    keyboard_mode.let_go();
                }
            }
            if keyboard_mode.frame(keyboard_open, h.last_words().0, std::time::Instant::now()).1 {
                map_sounds.push(12);
            }
            for slot in keyboard_mode.moves() {
                inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_BAG_SIDE, reserved: 0, ints: [slot, 0, 0] });
            }
            for [context, slot] in keyboard_mode.marks() {
                // 3: a fresh press of the left button.
                inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_TOGGLE, reserved: 0, ints: [context, slot, 3] });
            }
            for order in keyboard_mode.orders() {
                map_sounds.push(12);
                inv_route.queue.push(match order {
                    trs_client::keyboard_mode::Order::Stack => trs_client::senders::quick_stack_record(),
                    trs_client::keyboard_mode::Order::Sort => trs_client::senders::inv_sort_record(false),
                });
            }
            for [context, slot] in keyboard_mode.trash() {
                inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_SLOT_ALT, reserved: 0, ints: [context, slot, 3] });
            }
            inv_state.ask_crafting |= keyboard_mode.asks_crafting();
            if let Some(next) = keyboard_mode.tab() {
                inv_state.crafting_window.turn(next);
            }
            if let Some(n) = keyboard_mode.category() {
                map_sounds.push(12);
                inv_state.crafting_window.pick(n);
            }
            if let Some(page) = keyboard_mode.page() {
                inv_state.equip_page_selected = page;
            }
            for (slot, out) in keyboard_mode.homes() {
                map_sounds.push(12);
                let stands = sim.as_ref().and_then(|s| s.snapshot()).and_then(|sn| trs_client::hud_inputs::local_player(&sn.players, &sn.entities)).map(|(_, r)| [r.x + r.width as f32 / 2.0, r.y + r.height as f32 / 2.0].map(|v| (v / 16.0) as i32));
                if out {
                    inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_HOUSE_EVICT, reserved: 0, ints: [slot, 0, 0] });
                } else if let Some([x, y]) = stands {
                    inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_HOUSE_ASSIGN, reserved: 0, ints: [x, y, slot] });
                }
            }
            for (n, many) in keyboard_mode.makes() {
                if let Some(recipe) = inv_state.crafting_ui.seen.get(n).filter(|_| inv_state.crafting_visible) {
                    let ints = [*recipe as i32, many, inv_state.toggles.craft_from_chests as i32];
                    inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_MAKE, reserved: 0, ints });
                }
            }
            for [context, slot] in keyboard_mode.uses() {
                inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_USE_SLOT, reserved: 0, ints: [context, slot, 0] });
            }
            for ints in keyboard_mode.deals() {
                inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_DEAL, reserved: 0, ints });
            }
            for ints in keyboard_mode.swaps() {
                inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_EXCHANGE, reserved: 0, ints });
            }
            if keyboard_open {
                h.keep_for_a_window(!keyboard_mode.quiet());
            }
        }
        // The keyboard alone: the letters on what can be used from here, and the one that was chosen.
        let keyboard_world = in_world && !inventory.open() && !options.window_open() && !menu.page_over_world() && !map_client.as_ref().is_some_and(|m| m.view.fullscreen) && !chat.drawing_player_chat && !box_writing;
        if keyboard_mode.turns(keyboard_open || keyboard_world && menu.keyboard_only()) {
            inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_TURN_ROWS, reserved: 0, ints: [0; 3] });
        }
        let mut things = None;
        if let (true, Some(v), Some(sn)) = (keyboard_world && menu.keyboard_only() && keyboard_mode.asks(), world.as_ref(), sim.as_ref().and_then(|s| s.snapshot())) {
            things = trs_client::hud_inputs::local_player(&sn.players, &sn.entities).filter(|(p, _)| p.dead == 0).map(|(p, r)| {
                if keyboard_mode.on_buffs() {
                    let kinds = p.buff_type.0;
                    return trs_client::keyboard_mode::buffs(&kinds.iter().map(|k| *k as i32).collect::<Vec<_>>());
                }
                // Who talks to someone, or reads a sign, chooses among its options only.
                if (sn.ui.talk_npc != -1 || sn.ui.sign_index != -1) && !talk_options.is_empty() {
                    return trs_client::keyboard_mode::talk(&talk_options);
                }
                let mut all = trs_client::keyboard_mode::furniture(&v.world, [r.x, r.y], [r.width as f32, r.height as f32]);
                // As the hover of an NPC: nobody talks to who stinks or has the projectile 651 out.
                if sn.ui.owned_651 == 0 && sn.ui.local_flags & terraria_rs::sim::snapshot::UI_LOCAL_STINKY == 0 {
                    let rows = trs_client::hover_client::npc_rows(sn, &hover_state, &|_| [0, 0]);
                    let region = trs_client::hover_client::world_region([r.x, r.y], [r.width, r.height], trs_client::hover_client::TILE_RANGE);
                    let people = trs_client::keyboard_mode::people(&rows, region, [r.x + r.width as f32 / 2.0, r.y + r.height as f32 / 2.0]);
                    all.extend(people.into_iter().filter(|t| !matches!(t.what, trs_client::keyboard_mode::What::Npc(n, _) if n == sn.ui.talk_npc)));
                }
                all
            });
        }
        keyboard_mode.things(things);
        if let Some(t) = keyboard_mode.picked() {
            match t.what {
                trs_client::keyboard_mode::What::Tile(_) => chest_use = Some((t.at, std::time::Instant::now() + Duration::from_millis(100))),
                // `NPC_TALK`, `ELDER_SLIME_FREE`: the game asks the rest itself.
                trs_client::keyboard_mode::What::Npc(n, slime) => inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: if slime { 15 } else { 14 }, reserved: 0, ints: [n, 0, 0] }),
                trs_client::keyboard_mode::What::Talk(kind) => talk_pick = Some(kind),
                trs_client::keyboard_mode::What::Buff(kind) => inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_BUFF_REMOVE, reserved: 0, ints: [kind, 0, 0] }),
            }
        }
        // The square its keys aim with.
        let stand = sim.as_ref().and_then(|s| s.snapshot()).filter(|_| keyboard_world && menu.keyboard_only()).and_then(|sn| trs_client::hud_inputs::local_player(&sn.players, &sn.entities)).filter(|(p, _)| p.dead == 0);
        let looks = sim.as_ref().and_then(|s| s.looks());
        let (mut reach, pace, shoots) = looks.map_or((trs_client::keyboard_aim::REACH, 0, false), |l| (l.own.reach, l.own.pace, l.own.shoots));
        let mut targets = looks.map_or_else(Vec::new, |l| l.targets.clone());
        if let Some(v) = &world {
            // Not beyond the screen, nor on to an enemy in the dark (`LockOnHelper.RefreshTargets`).
            let (w, h) = view_size(&platform, &renderer);
            let edge = [w, h].map(|p| (p as f32 / (32.0 * v.zoom.max(0.01))) as i32 - 1);
            reach = [0, 1].map(|i| reach[i].min(edge[i]).max(1));
            if let Some(light) = v.lighting.as_ref() {
                for t in &mut targets {
                    let [x, y] = [0, 1].map(|i| ((t.corner[i] + t.size[i] / 2.0) / 16.0) as i32);
                    let c = light.light(x, y);
                    t.lit = (c[0] + c[1] + c[2]) / 3.0 >= 0.03;
                }
            }
        }
        let stand = stand.map(|(p, r)| {
            use terraria_rs::sim::input::{IN_DOWN, IN_LEFT, IN_RIGHT, IN_UP};
            let pressed = input.as_ref().map_or(0, |h| h.last_words().0);
            let keys = pressed | keyboard_mode.aim.held();
            let on = |bit: u32| i32::from(keys & bit != 0);
            let bag = sim.as_ref().and_then(|s| s.snapshot()).and_then(trs_client::inventory_layer::phase_table);
            let size = [r.width as f32, r.height as f32];
            let hand = bag.as_ref().and_then(|t| t.inventory.get(p.selected_item.max(0) as usize).map(|s| s.item)).filter(|i| i.stack > 0);
            let side = keyboard_mode.aim.held_side();
            let walks = if side != 0 { side } else { on(IN_RIGHT) - on(IN_LEFT) };
            let mut stand = trs_client::keyboard_aim::Stand {
                position: [r.x, r.y],
                size,
                right: r.direction >= 0,
                upside_down: p.grav_dir < 0.0,
                reach,
                walk: [on(IN_RIGHT) - on(IN_LEFT), on(IN_DOWN) - on(IN_UP)],
                shoots,
                pace: (pace > 0).then(|| Duration::from_secs_f32(pace as f32 / 60.0)),
                smart: smart_cursor.on,
                keys: pressed,
                life: p.stat_life,
                item: hand.map_or(0, |i| i.type_),
                footing: world.as_ref().is_none_or(|v| trs_client::keyboard_aim::footing(&v.world, [r.x, r.y], size, r.velocity_x, side, p.grav_dir < 0.0)),
                spots: None,
                near: None,
                auto: None,
                torch: None,
                hooked: p.grappling0 >= 0,
            };
            // `Player.TileReplacementEnabled`; blocks need a pickaxe too. Who only keeps his keys held builds a bridge, and changes nothing where it ends.
            let swaps = p.builder_acc_status[10] == 0 && side == 0;
            if let (Some(v), Some(i)) = (world.as_ref(), hand.filter(|i| trs_client::keyboard_aim::builds(i.create_tile))) {
                let digs = bag.as_ref().is_some_and(|t| t.inventory.iter().any(|s| s.item.stack > 0 && s.item.pick > 0));
                let swap = (swaps && digs).then_some(trs_client::keyboard_aim::Swap { kind: i.create_tile as u32, style: i.place_style });
                stand.spots = Some(trs_client::keyboard_aim::spots(&v.world, &stand, walks, swap));
            }
            // The smart cursor finds no wall to change.
            let work = hand.and_then(|i| trs_client::keyboard_aim::work(&i, shoots, swaps)).filter(|w| !stand.smart || matches!(w, trs_client::keyboard_aim::Work::Wall(Some(_))));
            if let (Some(v), Some(work)) = (world.as_ref(), work) {
                stand.near = Some(trs_client::keyboard_aim::nearest(&v.world, &stand, work));
            }
            // While its key is down (Shift) the game picks the tool for the tile that is aimed at: that is the nearest one for any of them (user), with the smart cursor too.
            if let (Some(v), Some(t)) = (world.as_ref().filter(|_| pressed & terraria_rs::sim::input::IN_TORCH != 0), bag.as_ref()) {
                let (work, boost) = trs_client::keyboard_aim::tools(t.inventory.iter().map(|s| &s.item));
                // What is in the hand may reach further than the tool that is to be picked.
                let reach = if hand.is_some_and(|i| i.pick > 0 || i.axe > 0 || i.hammer > 0) { reach } else { [0, 1].map(|i| reach[i].min(trs_client::keyboard_aim::REACH[i] + boost).max(1)) };
                let near = trs_client::keyboard_aim::nearest(&v.world, &trs_client::keyboard_aim::Stand { reach, ..stand }, work);
                (stand.spots, stand.near, stand.auto) = (None, Some(near), Some(trs_client::keyboard_aim::there(&v.world, &near)));
                let torches = |i: &terraria_rs::item_record::ItemRecord| i.stack > 0 && u32::try_from(i.create_tile).is_ok_and(|t| trs_world::tables::tile_sets::TORCHES.has(t));
                stand.torch = t.inventory.iter().take(50).any(|s| torches(&s.item)).then(|| trs_client::keyboard_aim::lights(&v.world, &near));
            }
            stand
        });
        if !in_world {
            keyboard_mode.aim = Default::default();
        } else if !menu.keyboard_only() {
            keyboard_mode.aim.unlock();
        }
        if keyboard_mode.aim.frame(stand, &targets, std::time::Instant::now()) {
            map_sounds.push(12);
        }
        if let Some(on) = keyboard_mode.aim.said() {
            map_sounds.push(if on { 10 } else { 11 });
        }
        if let Some(on) = keyboard_mode.aim.tells() {
            inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_LOCK_ON, reserved: 0, ints: [on as i32, 0, 0] });
        }
        mod_show.frame();
        // A key of a mod is being set, on its own page or on the Controls page.
        if menu.mods.is_listening() || menu.controls.mod_listening.is_some() {
            let pressed = events.iter().filter_map(trs_client::controls_client::press_name).find(|k| k.1 && !k.2 && !matches!(k.0, "Escape" | "Mouse1" | "Mouse2"));
            if let Some((name, ..)) = pressed {
                menu.heard_key(name);
                // The page that reads what is typed must not have it too.
                key_was_captured = true;
            }
        }
        no_text |= key_was_captured;
        if let Some(names) = menu.mods.keys_set.take().filter(|_| in_world) {
            mod_show.set_keys(names);
        }
        if in_world && menu.page_over_world() {
            let (mut typed, mut keys, mut wheel) = (String::new(), vec![], 0.0);
            for e in &events {
                match e {
                    Event::Text { utf8 } if !no_text => typed.push_str(utf8),
                    Event::MouseWheel { dy, .. } => wheel += dy * 120.0,
                    Event::Key { keycode, pressed: true, repeat, .. } if !repeat || *keycode == 8 => keys.push(*keycode),
                    _ => {}
                }
            }
            trs_client::wheel::set_fine(wheel);
            if !std::mem::take(&mut key_was_captured) {
                if menu.mods.is_open() {
                    menu.search_mods(&typed, &keys);
                } else {
                    menu.controls.write(&typed, &keys);
                }
            }
        }
        if in_world {
            let writing = capturing || chat.drawing_player_chat || other_writing || options.window_open() || menu.page_over_world() || keyboard_mode.choosing();
            client_actions.extend(mod_show.keys(&events, writing));
            client_actions.extend(mod_show.typed(&events));
        }
        if let Some(h) = &input {
            let bit = h.last_words().0 & terraria_rs::sim::input::IN_CREATIVE_MENU != 0;
            creative_toggle_pending |= bit && !creative_bit_prev;
            creative_bit_prev = bit;
            if let (Some(m), true) = (map_client.as_mut(), in_world && !chat.drawing_player_chat && !other_writing) {
                m.map_enabled = options.settings().map_enabled;
                m.frame = options.settings().minimap_frame_key.clone();
                for _ in 0..sim.as_ref().map_or(0, |s| s.events().len()) {
                    map_sounds.extend(m.keys(h.last_words().0));
                }
            }
        }
        if let Some(a) = &mut audio {
            let now = Instant::now();
            a.advance(now - audio_last);
            audio_last = now;
        }
        for e in &events {
            // What the key or button does in the client (`CurrentProfile`); the game reads the same binds from the input ticks.
            let press = trs_client::controls_client::press_name(e);
            let (pressed, repeat) = press.map_or((false, false), |(_, p, r)| (p, r));
            let is = |bind: &str| press.is_some_and(|(n, _, _)| menu.controls.bound(bind, n));
            let escape = matches!(*e, Event::Key { scancode: 41, .. });
            let typing = chat.drawing_player_chat || other_writing;
            let title = menu_on && menu.running();
            let inventory_key = if typing { escape } else { is("Inventory") };
            let map_key = is("MapFull");
            let zoom_key = [is("ViewZoomIn"), is("ViewZoomOut")];
            let pan = ["Up", "Down", "Left", "Right"].map(is);
            if press.is_some() && !pressed && (inventory_key || map_key || escape) {
                map_key_shut = false;
            }
            for (held, _) in zoom_keys.iter_mut().zip(zoom_key).filter(|k| k.1) {
                *held = pressed && !typing && !capturing;
            }
            for (held, _) in pan_keys.iter_mut().zip(pan).filter(|k| k.1) {
                *held = pressed;
            }
            match *e {
                Event::Quit => break 'main,
                Event::FocusGained | Event::FocusLost => {
                    focused = matches!(*e, Event::FocusGained) || (grab_mode && env("TRS_TEST_FOCUS").is_none());
                    if let Some(a) = &mut audio {
                        a.set_focus(matches!(*e, Event::FocusGained));
                    }
                }
                // The awaited key of the Controls page does nothing else.
                _ if capturing && press.is_some() => {}
                // `DoUpdate_F10_ToggleFPS`; here it is a setting, so it is kept.
                Event::Key { scancode: 67, pressed: true, repeat: false, .. } if !typing => {
                    let mut s = options.settings().clone();
                    s.show_fps = !s.show_fps;
                    options.set_settings(s);
                    options_save_settings = true;
                    if let Some(a) = &mut audio {
                        a.queue_fx([trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(12))]);
                    }
                }
                // So do the keys on a page of the mods, and the awaited one of a mod.
                _ if in_world && !escape && press.is_some() && menu.page_over_world() => {}
                // Escape ends what is being written (`game_text`), and the game must not take the key still down.
                _ if escape && pressed && (inv_state.chest.rename.active || inv_state.crafting_window.text_input_wanted() || creative.text_input_wanted() || game_text.on_sign() || mod_show.writes()) => map_key_shut = true,
                // The Inventory key (Escape, unless the player set another). Plan 72, 10a.9 decision 4: its press runs
                // `Player.ToggleInv`'s order (`escape_rule`): the map, the options window, then the fancy UI; a press that no
                // client window takes goes to the host (the Inventory bit, which the input layer sends at 10a.11). Not while the
                // title menu runs. The window's close button is `Event::Quit`.
                _ if inventory_key && trs_client::escape_rule::is_press(pressed, repeat) && !title => {
                    let facts = trs_client::escape_rule::EscapeFacts {
                        chat_open: chat.drawing_player_chat,
                        map_fullscreen: map_client.as_ref().is_some_and(|m| m.view.fullscreen),
                        options_open: options.window_open(),
                        fancy_open: bestiary.is_open() || emote.is_open() || achievements.is_open() || menu.page_over_world(),
                    };
                    match trs_client::escape_rule::target(facts) {
                        trs_client::escape_rule::EscapeTarget::Map => {
                            if let Some(m) = map_client.as_mut() {
                                m.view.fullscreen = false;
                            }
                            // The press ends here: the game must not take the key, still down, for one that opens the inventory.
                            map_key_shut = true;
                            // `ToggleInv`: the map closes with sound 11 (Player.cs 4968).
                            if let Some(a) = &mut audio {
                                a.queue_fx([trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(11))]);
                            }
                        }
                        trs_client::escape_rule::EscapeTarget::Options => {
                            let _ = options.toggle_from_key();
                        }
                        trs_client::escape_rule::EscapeTarget::Fancy => {
                            if menu.mods.is_open() {
                                menu.mods_escape();
                                map_key_shut = true;
                            } else if menu.controls.is_open() && (menu.controls.no_mod_key() || menu.controls.no_search()) {
                                map_key_shut = true;
                            } else if menu.controls.is_open() {
                                menu.controls.close();
                                options_save_settings = true;
                                if let Some(a) = &mut audio {
                                    a.queue_fx([trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(11))]);
                                }
                            } else if bestiary.is_open() {
                                bestiary.close();
                                inventory.fancy_closed();
                            } else if emote.is_open() {
                                emote.escape_close();
                            } else {
                                achievements.escape_close();
                                inventory.fancy_closed();
                            }
                        }
                        // Plan 72, 10a.9 item 6: the chat closes with no sound and the press ends there (vanilla reads no Inventory trigger
                        // while `WritingText` is set, PlayerInput.cs 1504, so `ToggleInv` does not run on that press).
                        trs_client::escape_rule::EscapeTarget::Chat => {
                            chat.close_player_chat();
                            map_key_shut = true;
                        }
                        // `ToggleInv`'s last step (the inventory). The host's own NPC talk and NPC chat steps (6-7) are not
                        // in the client: while the host has one open, the press is left as it was (owed to 10a.11).
                        trs_client::escape_rule::EscapeTarget::PassToHost => {
                            // The keyboard alone: the letters of the rows go first, and what is kept held is let go.
                            if keyboard_mode.no_choice() || keyboard_mode.aim.stop() {
                                map_key_shut = true;
                                continue;
                            }
                            // The keyboard alone: what is in the hand goes back first, and the bag stays open.
                            let table = sim.as_ref().and_then(|s| s.snapshot()).and_then(trs_client::inventory_layer::phase_table);
                            if let Some(t) = table.filter(|t| keyboard_open && !t.carried.is_air()) {
                                let bag: Vec<_> = t.inventory.iter().map(|s| s.item).collect();
                                let chest: Vec<_> = sim.as_ref().and_then(|s| s.snapshot()).map_or(vec![], |s| s.container.rows.iter().map(|r| r.rec).collect());
                                match keyboard_mode.put_back(&t.carried.item, &bag, &chest, std::time::Instant::now()) {
                                    Some(slot) => {
                                        let (context, slot) = keyboard_mode.context(slot);
                                        inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: 3, reserved: 0, ints: [context, slot, 3] });
                                    }
                                    None => map_sounds.push(11),
                                }
                                map_key_shut = true;
                                continue;
                            }
                            // The keyboard alone: the crafting window goes before the bag.
                            if keyboard_open && inv_state.crafting_visible {
                                inv_state.close_crafting();
                                map_sounds.push(11);
                                map_key_shut = true;
                                continue;
                            }
                            let host_talk = sim.as_ref().and_then(|s| s.dresser()).is_some_and(|d| d.talk_npc_set || d.npc_chat_text_set);
                            if !host_talk {
                                hotbar_pick = keyboard_mode.hotbar().filter(|_| keyboard_open);
                                // The press goes to the game too, whose `ToggleInv` has the sound.
                                inventory.escape_toggle();
                            }
                        }
                    }
                }
                // Arrow keys (USB HID 79-82: right, left, down, up) pan the world view.
                Event::Key { scancode: sc @ 79..=82, pressed, .. } => held[(sc - 79) as usize] = pressed,
                // The map key closes the full map here (sound 11); its opening press goes to the host, which answers with the town feed's flag.
                _ if map_key && pressed && !repeat && !typing && map_client.as_ref().is_some_and(|m| m.view.fullscreen) => {
                    if let Some(m) = map_client.as_mut() {
                        m.view.fullscreen = false;
                    }
                    map_key_shut = true;
                    if let Some(a) = &mut audio {
                        a.queue_fx([trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(11))]);
                    }
                }
                Event::MouseWheel { dy, .. } if map_client.as_ref().is_some_and(|m| m.view.fullscreen) => {
                    // `mapFullscreenScale *= 1 + notches * 0.3` (Player.cs 25383-25390).
                    if let Some(m) = map_client.as_mut() {
                        m.view.fullscreen_scale *= 1.0 + dy.trunc() * 0.3;
                    }
                }
                Event::MouseWheel { dy, .. } if sim.is_none() => {
                    if let Some(v) = &mut world {
                        v.zoom_by(dy * 0.1);
                    }
                }
                Event::Resized { width, height } => renderer.resize(width, height),
                Event::Minimized => renderer.resize(0, 0),
                Event::Restored => {
                    let (w, h) = platform.drawable_size();
                    renderer.resize(w, h);
                }
                _ => {}
            }
        }
        // Plan 72, round 9 (splash on resize): the swapchain follows the surface (the compositor's size), the window's pixel size can lag it
        // or miss an event (a maximise or fullscreen during the splash). Tell the renderer the window's size every frame, and lay the
        // frame out at the renderer's real extent (`view_size`), so the splash and the world fill the back buffer.
        if !platform.is_minimized() {
            let (pw, ph) = platform.drawable_size();
            if pw > 0 && ph > 0 {
                renderer.resize(pw, ph);
            }
        }
        let t = start.elapsed();
        if exit_after.is_some_and(|d| t >= d) {
            break;
        }
        if let (Some(d), Some(done)) = (exit_when_loaded, content.load_finished) {
            if done.elapsed() >= d {
                break;
            }
        }
        if let Some(s) = &mut script {
            s.step(&mut platform, t);
        }
        // The sim tick request (plan 72, 10a.1): one host tick per frame, before the UI and the world update, as Main.DoUpdate.
        if let Some(s) = &mut sim {
            // Plan 72, 10a.4: the view's tiles ride this tick (the host answers before it); the answer goes into the world.
            let view = view_size(&platform, &renderer);
            let rect = match (&world, tile_feed.as_mut()) {
                (Some(v), Some(f)) => {
                    f.begin_frame();
                    Some(f.request_rect(v.area(view)))
                }
                _ => None,
            };
            // Plan 72, 10a.11 (a): this tick's input (the harness's words under `TRS_INPUT=1`, the queued command records, the hotbar key
            // or wheel step) and the pointer go up with the request; the host applies them to the linked player.
            {
                let mut words = input.as_ref().map(|h| h.last_words()).unwrap_or((0, 0));
                let script_hotbar = grab_script.as_mut().and_then(|g| {
                    let hb = g.step(loop_frame);
                    words.0 |= g.controls;
                    hb
                });
                let hotbar = input.as_ref().and_then(|h| {
                    let facts = s.snapshot().and_then(|sn| trs_client::hud_inputs::local_player(&sn.players, &sn.entities).map(|(p, _)| (p.selected_item, p.hb_locked != 0)));
                    let (selected, hb_locked) = facts.unwrap_or((0, false));
                    let selected = hotbar_sent.filter(|_| s.on_clock()).map_or(selected, |(slot, _)| slot);
                    let f = trs_client::input_send::HotbarFacts { selected, hb_locked, inventory_open: inventory.open(), page_open: mod_show.takes_wheel() || map_client.as_ref().is_some_and(|m| m.view.fullscreen) || options.window_open() || menu.page_over_world() || bestiary.is_open() || emote.is_open() || achievements.is_open() };
                    trs_client::input_send::hotbar_choice(h.hotbar(), f, &mut hotbar_prev_key).filter(|_| !keyboard_mode.takes_numbers())
                });
                let hb_locked = s.snapshot().and_then(|sn| trs_client::hud_inputs::local_player(&sn.players, &sn.entities)).is_some_and(|(p, _)| p.hb_locked != 0);
                let mut hotbar = hotbar.or(script_hotbar);
                // Over an item the key goes with its slot.
                let over = pointed.take().filter(|_| inventory.open());
                if let Some(rec) = over.zip(hotbar).and_then(|(at, key)| trs_client::slot_clicks::hotbar_key(&at, key)) {
                    inv_route.queue.push(rec);
                    hotbar = None;
                }
                hotbar = hotbar.or(hotbar_pick.take());
                if let Some(slot) = hotbar_sent.map(|(slot, _)| slot).or(s.snapshot().and_then(|sn| trs_client::hud_inputs::local_player(&sn.players, &sn.entities)).map(|(p, _)| p.selected_item)).filter(|_| hotbar.is_none()) {
                    keyboard_mode.chosen(slot);
                }
                hotbar_sent = hotbar.map(|slot| (slot, 0)).or(hotbar_sent);
                if let Some(t) = tick_log.as_mut() {
                    t.note_hotbar(hotbar);
                }
                for f in client_actions.drain(..) {
                    s.queue_action(f);
                }
                // The map's button is the map's key for a tick: the game shuts the inventory and opens the map.
                let words = (words.0 | if std::mem::take(&mut map_button_pressed) { terraria_rs::sim::input::IN_MAP_FULL_SCREEN } else { 0 }, words.1 | std::mem::take(&mut loadout_pressed));
                // The keyboard alone: its key for a chest is the right button on that chest, for a moment.
                chest_use = chest_use.filter(|u| std::time::Instant::now() < u.1);
                // Else two keys are the buttons on the tile with its square.
                let [left, right] = keyboard_mode.aim.buttons(std::time::Instant::now());
                let words = (words.0 | keyboard_mode.aim.held() | if left { terraria_rs::sim::input::IN_USE_ITEM } else { 0 } | if right || chest_use.is_some() { terraria_rs::sim::input::IN_USE_TILE } else { 0 }, words.1);
                // The hook; and whether the smart cursor has to wait, and how it is then.
                let hook = if keyboard_mode.aim.hook(std::time::Instant::now()) { terraria_rs::sim::input::IN_HOOK } else { 0 };
                let own = if keyboard_mode.aim.finds() { terraria_rs::sim::input::REQ_OWN_TILE } else { 0 };
                let is_smart = if smart_cursor.on { terraria_rs::sim::input::REQ_SMART_CURSOR_IS_USED } else { 0 };
                let no_jump = if keyboard_mode.aim.lets_jump_go(std::time::Instant::now()) { terraria_rs::sim::input::IN_JUMP } else { 0 };
                let words = ((words.0 | hook) & !no_jump, words.1 & !terraria_rs::sim::input::REQ_SMART_CURSOR_IS_USED | own | is_smart);
                let keys_aim = chest_use.map(|u| u.0).or(keyboard_mode.aim.point());
                if let (Some(at), Some(v)) = (keys_aim, world.as_ref()) {
                    let (tl, zoom) = (v.top_left(view), v.zoom.max(0.01));
                    let upside_down = s.snapshot().and_then(|sn| sn.players.iter().find(|p| p.index == 0)).is_some_and(|p| p.grav_dir < 0.0);
                    let mouse = trs_client::keyboard_aim::mouse_on(at, tl, zoom, view.1, upside_down);
                    last_aim = trs_client::host_link::Aim { mouse, world: [0, 1].map(|i| tl[i] + mouse[i] as f32 / zoom) };
                }
                let mut up = trs_client::input_send::build_input(words, frame_mouse_interface && keys_aim.is_none() || map_client.as_ref().is_some_and(|m| m.view.fullscreen), block_mouse.world_frame(prev_hud_left), hotbar, hb_locked, &mut inv_route);
                // The pointer page's last two rows (`Player.SmartCursorSettings`).
                for (on, bit) in [(options.settings().smart_axe_after_pickaxe, terraria_rs::sim::input::LB_SMART_AXE_AFTER_PICKAXE), (options.settings().smart_blocks_enabled || keyboard_mode.aim.uses(), terraria_rs::sim::input::LB_SMART_BLOCKS)] {
                    up.light_bits |= if on { bit } else { 0 };
                }
                // The scripted pointer: an offset from the local player's centre, as the mouse would be over the world.
                if let (Some(d), Some(g_world), Some(snap)) = (grab_script.as_ref().and_then(|g| g.aim), world.as_ref(), s.snapshot()) {
                    if let Some((_, row)) = trs_client::hud_inputs::local_player(&snap.players, &snap.entities) {
                        let tl = g_world.top_left(view);
                        let wpos = [row.x + 10.0 + d[0], row.y + 21.0 + d[1]];
                        last_aim = trs_client::host_link::Aim { mouse: [((wpos[0] - tl[0]) * g_world.zoom) as i32, ((wpos[1] - tl[1]) * g_world.zoom) as i32], world: wpos };
                    }
                }
                s.set_input(up, last_aim);
            }
            // The clock starts with the first frame, so the loading before it is not caught up.
            if tick_clock && !s.on_clock() {
                s.start_clock()?;
            }
            stages.lap("input");
            let csv_t0 = Instant::now();
            let tick_result = s.tick_with(rect);
            csv_tick_wait = csv_t0.elapsed().as_secs_f64() * 1000.0;
            // The first new tick may have started before the slot was sent.
            hotbar_sent = hotbar_sent.map(|(slot, n)| (slot, n + s.events().len())).filter(|(_, n)| *n < 2);
            match tick_result {
                // A game with others that has ended: to the menu, with the reason. The next frame is the menu's.
                Err(e) if online.is_some() => {
                    if !leave_world {
                        eprintln!("[client] the game with others has ended: {e}");
                        leave_world = true;
                        menu.return_to_title();
                        menu.connection_ended(JoinEnd::Because(e.strip_prefix(trs_client::online::ENDED).unwrap_or("Lost connection").to_string()));
                    }
                }
                // One with mods: to the Mods menu, with the reason.
                Err(e) if menu.mods.modded && menu_on => {
                    (leave_world, crashed) = (true, true);
                    menu.return_to_title();
                    menu.mods_ended("The game with mods has ended by itself. What was played since the last save is lost.", &e);
                }
                Err(e) => return Err(format!("host link: {e}").into()),
                Ok(_) => {
                    if let (Some(v), Some(f)) = (world.as_mut(), tile_feed.as_mut()) {
                        for block in s.events().iter().filter_map(|e| e.tiles.as_ref()) {
                            f.apply(&mut v.world, block)?;
                            let regions = f.take_frame_regions();
                            v.frame_regions(&regions);
                            // What dust and gore fall on, and what hides the sight.
                            trs_client::native_world::update_collision_grid(&v.world, &regions);
                        }
                        // Plan 72, 10a.4 side block: the world header and scene flags of this tick (every tick, as the file's).
                        if let Some(side) = s.side() {
                            trs_client::tile_feed::apply_side(&mut v.world, side);
                        }
                    }
                    // Plan 72, 10a.4: vanilla's `TileDrawing.Update` runs once per tick and advances the tree sway counter by
                    // this tick's `Main.WindForVisuals` (the snapshot's wind).
                    if let (Some(v), Some(snap)) = (world.as_mut(), s.snapshot()) {
                        v.set_wind(snap.world.wind_speed);
                        for _ in s.events() {
                            // `WindGrid.ScanPlayers`.
                            let alive = |i: i32| snap.players.iter().any(|p| p.index == i && p.dead == 0);
                            let walkers = snap.entities.iter().copied().filter(|e| e.kind == terraria_rs::sim::snapshot::SNAP_PLAYER && alive(e.index));
                            v.advance_wind(walkers.map(|e| ([e.x, e.y], [e.width, e.height], [e.velocity_x, e.velocity_y])));
                            tile_anim.tick(snap.world.wind_speed);
                            let open = snap.container.scalars.as_ref().filter(|_| snap.container.kind == terraria_rs::sim::snapshot::CONTAINER_CHEST);
                            gulps.extend(chest_lids.tick(open.map(|s| (s.chest_x, s.chest_y))));
                            waves.tick(snap);
                        }
                        tile_anim.show(&mut v.env);
                        chest_lids.show(&mut v.env.anim.chest_lids);
                    }
                }
            }
        }
        // The held snapshot of this frame: the linked host's latest tick, else the dump named by TRS_SNAPSHOT_DUMP.
        let linked = sim.is_some();
        // Step 11c: the ticks this frame shows for the first time, 0 when it draws the last state again. What vanilla steps in `DoUpdate` steps
        // this many times; what it steps in `DoDraw` steps once. Without a link a frame counts as one tick, as before.
        stages.lap("wait for the tick");
        let ui_ticks = sim.as_ref().map_or(1, |s| s.events().len() as u32);
        trs_client::look_settings::set(options.settings());
        // The sliders of the window in the world write the settings only: the sound and the title menu's page follow them.
        if menu.volumes != options.volumes() {
            menu.volumes = options.volumes();
            if let Some(a) = audio.as_mut() {
                a.set_volumes(menu.volumes);
            }
        }
        // `Main.CanPauseGame`, and a window without the focus. The interface goes on.
        let paused = online.is_none() && in_world && linked && {
            let o = options.settings();
            let page = bestiary.is_open() || emote.is_open();
            let reads_sign = sim.as_ref().and_then(|s| s.snapshot()).is_some_and(|s| s.ui.sign_index >= 0);
            options.window_open() || menu.page_over_world() || achievements.is_open() || (o.auto_pause && (inventory.open() || page || reads_sign)) || !(focused || o.play_when_unfocused)
        };
        let told = trs_client::town_client::settings_action(options.settings(), paused);
        if in_world && told_settings.as_ref() != Some(&told) {
            client_actions.push(told.clone());
            told_settings = Some(told);
        }
        if let Some(a) = &mut audio {
            (a.play_unfocused, a.paused) = (options.settings().play_when_unfocused, paused);
        }
        let frame_ticks = if paused { 0 } else { ui_ticks };
        // Step 11e: with smooth motion on, the snapshot moved to this frame's time.
        if let Some(s) = &mut sim {
            s.smooth_to(Instant::now());
        }
        let snap_now: Option<&Snapshot> = match &sim {
            Some(s) => s.shown(),
            None => dump_held.as_ref(),
        };
        if let (Some(t), Some(sn), Some(_)) = (tick_log.as_mut(), snap_now, script_base) {
            t.row(loop_frame, sn, input.as_ref().map_or(0, |h| h.last_words().0), world.as_ref().map_or([0.0; 2], |v| v.camera));
        }
        // Plan 72, 10a.10: the in-game scene inputs of the audio driver (the metrics scan and the waterfall ambience) while a world
        // is loaded and the host's snapshot is held; the title's defaults otherwise. The centre is the local player's snapshot
        // centre; the held item and flags come from the scene extras (0x8F).
        // The scene metrics scan runs for the visual layers too (visual follow-up, vanilla-capture compare: the background style, the sky's
        // biome and graveyard influence and the filters read the zones and tile counts), with or without the audio driver.
        // The metrics-fed scene of the background, applied after the snapshot's own zone bits (the snapshot carries the host player's
        // zone flags only; the tile counts come from the client's scan).
        stages.lap("snapshot");
        let mut bg_scene: Option<trs_present::bg_state::Scene> = None;
        let scene_out = match (world.as_ref(), snap_now, sim.as_ref().and_then(|s| s.side())) {
            (Some(v), Some(snap), Some(side)) => {
                let sw = side.scene_world(snap.world.world_surface, snap.world.rock_layer, snap.world.raining != 0, snap.world.sandstorm != 0, snap.world.tick);
                let local_center = match trs_client::hud_inputs::local_player(&snap.players, &snap.entities) {
                    Some((p, _)) => p.center,
                    None => v.camera,
                };
                let perspective = trs_client::audio_scene::perspective_from(sim.as_ref().and_then(|s| s.extras()));
                Some(scene_driver.update(&trs_client::audio_scene::SceneFrame {
                    world: &v.world,
                    scene_world: sw,
                    local_center,
                    perspective,
                    camera: v.top_left(view_size(&platform, &renderer)),
                    falls: v.falls.strengths,
                    screen: {
                        let (sw_px, sh_px) = view_size(&platform, &renderer);
                        [sw_px as i32, sh_px as i32]
                    },
                    zoom: v.zoom,
                    snap: snap.world,
                    npcs: {
                        let town = |slot: i32| sim.as_ref().and_then(|s| s.hover()).is_some_and(|h| h.npcs.iter().any(|n| i32::from(n.slot) == slot && n.town_npc));
                        snap.entities.iter().filter(|e| e.kind == terraria_rs::sim::snapshot::SNAP_NPC).map(|e| (*e, town(e.index))).collect()
                    },
                    rainbow_boulder: {
                        let ((w, h), at) = (view_size(&platform, &renderer), v.top_left(view_size(&platform, &renderer)));
                        let inside = |p: f32, k: usize, size: u32| (at[k] - 100.0..at[k] + size as f32 / v.zoom + 100.0).contains(&p);
                        snap.entities.iter().any(|e| e.kind == terraria_rs::sim::snapshot::SNAP_PROJECTILE && e.type_ == 1047 && inside(e.x, 0, w) && inside(e.y, 1, h))
                    },
                    slime_rain: sim.as_ref().and_then(|s| s.looks()).is_some_and(|l| l.slime_rain),
                    wind_speed_target: sim.as_ref().and_then(|s| s.heard()).map_or(snap.world.wind_speed, |h| h.wind_speed_target),
                    moon_lord_countdown: sim.as_ref().and_then(|s| s.heard()).map_or(0, |h| h.moon_lord_countdown),
                    backgrounds: bg.as_ref().map_or([0; 2], |b| [b.state.bg_style, b.state.underground_background]),
                    atmo: v.sky.atmo,
                    shimmer_alpha: filters.as_ref().map_or(0.0, |f| f.shimmer_alpha()),
                }))
            }
            _ => None,
        };
        stages.lap("scene scan");
        if let Some(a) = audio.as_mut() {
            let l = loader.as_ref();
            a.set_title(l.map_or(true, |l| l.loaded()), l.is_some_and(|l| l.active()), menu.state.menu_mode, menu_facts.grabbing_sun_or_moon);
            // The world behind the title menu is not heard.
            match scene_out.as_ref().filter(|_| !(menu_on && menu.running())) {
                Some(out) => {
                    a.set_frame(out.clone());
                    // What the game asked for since the last frame.
                    for ev in sim.as_ref().map_or(&[][..], |s| s.events()) {
                        a.queue_fx(ev.sounds.iter().copied());
                    }
                }
                None => a.clear_frame(),
            }
        }
        // The metrics into the sky's biome and graveyard influences, the background's zones
        // and the filters' facts (`Main.DoDraw` fills `InfoToSetBackColor` from the tile counts over their maxima, Main.cs 63338;
        // `SceneState.UpdateGraveyard` moves `GraveyardVisualIntensity` by 0.02 up and 0.1 down).
        if let (Some(v), Some(_)) = (world.as_mut(), &scene_out) {
            use trs_world::scene_metrics as sm;
            let m = scene_driver.metrics();
            if loop_frame % 60 == 0 {
                trs_client::debug_eprintln!("[client] scene: jungle {} (zone {}) evil {} blood {} snow {} graveyard {}", m.jungle_tile_count, m.zone_jungle, m.evil_tile_count, m.blood_tile_count, m.snow_tile_count, m.graveyard_tile_count);
            }
            v.sky.info.corruption_biome_influence = m.evil_tile_count as f32 / sm::CORRUPTION_TILE_MAX as f32;
            v.sky.info.crimson_biome_influence = m.blood_tile_count as f32 / sm::CRIMSON_TILE_MAX as f32;
            v.sky.info.jungle_biome_influence = m.jungle_tile_count as f32 / sm::JUNGLE_TILE_MAX as f32;
            let target = ((m.graveyard_tile_count - sm::GRAVEYARD_TILE_MIN) as f32 / (sm::GRAVEYARD_TILE_MAX - sm::GRAVEYARD_TILE_MIN) as f32).clamp(0.0, 1.0);
            let cur = v.sky.info.graveyard_influence;
            // `Main.BlackFadeCameraTeleport` (a respawn or a teleport farther than `BlackFadeDist`, half the view diagonal plus 100) sets
            // `SceneState.skipTransitions`: the next `SceneState.Update` snaps every scene value, the graveyard intensity included.
            let here = snap_now.filter(|_| linked).and_then(|s| trs_client::hud_inputs::local_player(&s.players, &s.entities)).map(|(_, r)| [r.x as f32, r.y as f32]);
            let jumped = match (here, scene_last_pos) {
                (Some(a), Some(b)) => ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() >= (((platform.drawable_size().0 as f32).powi(2) + (platform.drawable_size().1 as f32).powi(2)).sqrt() / 2.0 + 100.0),
                _ => false,
            };
            scene_last_pos = here.or(scene_last_pos);
            // `Player.Spawn` (Player.cs 37978-38035): the camera moves from the death position to the spawn point
            // (`Spawn_SetPosition`: the bed's `SpawnX/Y` when set, else the world's spawn tile; x * 16 + 8 - width / 2, y * 16 - height)
            // and fades in from black when that is `BlackFadeDist` or farther. The respawn is seen as the dead status clearing.
            let fade_dist = ((platform.drawable_size().0 as f32).powi(2) + (platform.drawable_size().1 as f32).powi(2)).sqrt() / 2.0 + 100.0;
            let mut respawned = false;
            if let Some(s) = snap_now.filter(|_| linked) {
                if let Some((p, r)) = trs_client::hud_inputs::local_player(&s.players, &s.entities) {
                    let dead = p.dead != 0;
                    if dead != dead_at.is_some() {
                        trs_client::debug_eprintln!("[client] black fade: dead {} at {:?} (pos {} {}, spawn {:?} local {:?})", dead, dead_at, { r.x }, { r.y }, s.ui.map.spawn_tile, s.ui.map.local_spawn);
                    }
                    if dead {
                        dead_at.get_or_insert([r.x as f32, r.y as f32]);
                    } else if let Some(d) = dead_at.take() {
                        let m = &s.ui.map;
                        let tile = if m.local_spawn[0] >= 0 && m.local_spawn[1] >= 0 { m.local_spawn } else { m.spawn_tile };
                        let spawn = [tile[0] as f32 * 16.0 + 8.0 - 10.0, tile[1] as f32 * 16.0 - 42.0];
                        let far = |a: [f32; 2]| ((a[0] - d[0]).powi(2) + (a[1] - d[1]).powi(2)).sqrt() >= fade_dist;
                        respawned = far(spawn) || far([r.x as f32, r.y as f32]);
                    }
                }
            }
            // Vanilla takes 25 off per drawn frame.
            if black_fade_in > 0 {
                black_fade_in -= 25;
            }
            if jumped || respawned {
                black_fade_in = 255;
                trs_client::debug_eprintln!("[client] black fade: start (jumped {jumped}, respawned {respawned})");
            }
            v.sky.info.graveyard_influence = if jumped {
                target
            } else {
                (0..frame_ticks).fold(cur, |cur, _| if cur < target { (cur + 0.02).min(target) } else { (cur - 0.1).max(target) })
            };
            if let (Some(b), true) = (bg.as_ref(), loop_frame % 60 == 0) {
                trs_client::debug_eprintln!("[client] bg: style {} delay {} far {:?} front {:?} speed {}", b.state.bg_style, b.state.bg_delay, b.state.alpha_far_back_layer, b.state.alpha_front_layer, b.state.background_layer_transition_speed);
            }
            // `Main.UpdateWeather`'s lightning (the graveyard's branch: at 0.9 or more, 1 in 120 ticks; the storm's branch needs the rain
            // state the client does not keep yet): the flash brightens the sky colour through `SkyInputs.lightning`.
            {
                if effects.as_ref().is_some_and(|fx| !fx.particles.strikes.is_empty()) {
                    lightning_state.strike();
                }
                let near_surface = (m.tile_center.y as f64) < v.world.rock_layer as f64;
                for _ in 0..frame_ticks {
                    v.sky.lightning = lightning_state.tick(v.sky.info.graveyard_influence, near_surface);
                }
            }
            if let Some(b) = bg.as_mut() {
                b.inputs.graveyard_visual_intensity = v.sky.info.graveyard_influence;
                b.inputs.shimmer_alpha = filters.as_ref().map_or(0.0, |f| f.shimmer_alpha());
                let mut sc = b.inputs.scene;
                let t = &mut sc;
                t.zone_beach = m.zone_beach;
                t.zone_corrupt = m.zone_corrupt;
                t.zone_crimson = m.zone_crimson;
                t.zone_hallow = m.zone_hallow;
                t.zone_jungle = m.zone_jungle;
                t.zone_snow = m.zone_snow;
                t.zone_desert = m.zone_desert;
                t.zone_glowshroom = m.zone_glowshroom;
                t.evil_tile_count = m.evil_tile_count;
                t.blood_tile_count = m.blood_tile_count;
                t.holy_tile_count = m.holy_tile_count;
                t.snow_tile_count = m.snow_tile_count;
                t.jungle_tile_count = m.jungle_tile_count;
                t.honey_block_count = m.honey_block_count;
                bg_scene = Some(sc);
            }
            if let (Some(b), Some(snap), Some(l)) = (bg.as_mut(), sim.as_ref().and_then(|s| s.snapshot()), sim.as_ref().and_then(|s| s.looks())) {
                // `SceneMetrics.ClosestNPCPosition`, from the player's middle.
                let near = |t: i32| {
                    let c = m.center;
                    let at = snap.entities.iter().filter(|e| e.kind == terraria_rs::sim::snapshot::SNAP_NPC && e.type_ == t).map(|e| [e.x + e.width as f32 / 2.0, e.y + e.height as f32 / 2.0]);
                    at.map(|p| (p, (p[0] - c.x).hypot(p[1] - c.y))).min_by(|a, b| a.1.total_cmp(&b.1))
                };
                let count = |t: [usize; 3]| t.iter().map(|t| m.tile_count(*t) as f64).sum();
                b.set_events(trs_client::background::SkyEvents {
                    pillars: [493, 507, 422, 517].map(|t| near(t).filter(|n| n.1 <= 4000.0).map(|n| [n.0[0], n.0[1] - 10.0])),
                    monolith: m.active_monolith_type,
                    carried: l.own.carried,
                    moon_lord: near(398).map(|n| n.1),
                    rain: m.zone_rain,
                    snow: m.zone_snow,
                    party: snap.world.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_PARTY_IS_UP != 0,
                    festive: m.town_npc_count > 0 || m.party_monolith_count > 0,
                    martians: l.invasion_type == 4,
                    slime_rain: l.slime_rain,
                    lanterns: l.lanterns,
                    sandstorm: l.sandstorm,
                    severity: l.severity,
                    sand: m.desert_sand_tile_count,
                    sand_weights: [count([53, 396, 397]), count([112, 400, 398]), count([234, 401, 399]), count([116, 403, 402])],
                });
                v.tile_tint = b.tile_tint();
            }
            if let Some(b) = bg.as_ref() {
                v.water_style = trs_client::water::water_style(m, b.state.bg_style, b.inputs.remix_world, v.sky.blood_moon && !v.sky.day_time, v.world.rock_layer as f64);
            }
            if let Some(fx) = effects.as_mut() {
                fx.drip_zones = [m.zone_corrupt, m.zone_crimson, m.zone_hallow];
            }
            if let Some(f) = filters.as_mut() {
                f.facts = trs_client::filters::SceneFacts {
                    zone_rain: m.zone_rain,
                    zone_snow: m.zone_snow,
                    zone_desert: m.zone_desert,
                    sandstorm_visible: sim.as_ref().and_then(|s| s.looks()).is_some_and(|l| l.sandstorm),
                    sandstorm_severity: sim.as_ref().and_then(|s| s.looks()).map_or(0.0, |l| l.severity),
                    zone_shimmer: (m.zone_shimmer || m.shimmer_monolith_state == 1) && m.shimmer_monolith_state != 2,
                    graveyard_tiles: m.graveyard_tile_count,
                    active_monolith: m.active_monolith_type,
                    monoliths: [m.blood_moon_monolith, m.noir_monolith, m.crt_monolith, m.retro_monolith, m.radio_thing_monolith],
                    carried: sim.as_ref().and_then(|s| s.looks()).map_or(0, |l| l.own.carried),
                    behind_backwall: m.behind_backwall,
                    sun_scorch: sim.as_ref().and_then(|s| s.looks()).map_or(0, |l| l.own.sun_scorch),
                    wind: snap_now.map_or(0.0, |s| s.world.wind_speed),
                    raining: snap_now.map_or(0.0, |s| s.world.max_raining),
                    remix: bg.as_ref().is_some_and(|b| b.inputs.remix_world),
                    deerclops: snap_now.is_some_and(|s| s.entities.iter().any(|e| e.kind == terraria_rs::sim::snapshot::SNAP_NPC && e.type_ == 668)),
                    clock: snap_now.map_or(0.0, |s| s.world.global_time_wrapped_hourly),
                    storm_effects: options.settings().use_storm_effects,
                    heat_distortion: options.settings().use_heat_distortion,
                    wave_quality: options.settings().wave_quality,
                };
            }
        }
        // Plan 72, 10a.9 decision 2: the progress feed of the tick: the achievement list (the page and the title's page take it) and
        // the bestiary rows (kept for the entries, owed). The emote bubbles are read where the emote draws (below).
        // The host's power state and research rows (kind 0x8E) of the tick, also while the page does not draw.
        if ui_bridge.ready() {
            creative.feed(sim.as_ref().and_then(|s| s.creative()), ui_bridge.assets());
        }
        if let Some(p) = sim.as_ref().and_then(|s| s.progress()) {
            ach_feed.update(p);
            // Plan 72, 10a.9 part 3 item 4: the tracker values of the tick (the creative feed, 0x8E) for the page's bars.
            if let Some(c) = sim.as_ref().and_then(|s| s.creative()) {
                ach_feed.update_trackers(&c.trackers);
                achievements.refresh_trackers(&c.trackers);
            }
            if let Some(fx) = effects.as_mut() {
                fx.sync_player_bubbles(&p.bubbles);
            }
            if let Some(rows) = &p.bestiary {
                bestiary.tracker = rows.clone();
            }
            // The world's id from the scene extras (0x8F): the cavern types of the salamander's rule (plan 72, round 3, item 4).
            bestiary.world_id = sim.as_ref().and_then(|s| s.extras()).map(|e| e.world_id);
            // The feed says the same nearly every tick, and the names take a while to find.
            if let Some(loc) = loader.as_ref().and_then(|l| l.localization.as_ref()).filter(|_| ach_listed.as_ref() != Some(&ach_feed)) {
                menu.achievements_list = ach_feed.list(&|k| loc.manager.get_text_value(k).ok().unwrap_or_default());
                ach_listed = Some(ach_feed.clone());
            }
        }
        // Unlinked (the dump): the wind of the held snapshot for the draws; the counter is advanced by ticks only (linked).
        if let (false, Some(v), Some(snap)) = (linked, world.as_mut(), snap_now) {
            v.set_wind(snap.world.wind_speed);
        }
        // The sky's clock follows the snapshot unless TRS_TIME pins an hour (the preview and the grabs' scripted hours).
        if let (Some(v), Some(snap)) = (world.as_mut(), snap_now) {
            if env("TRS_TIME").is_none() {
                let ev = snap.world.event_flags;
                v.set_sky_from_snapshot(
                    snap.world.time,
                    snap.world.day_time != 0,
                    snap.world.moon_phase,
                    snap.world.cloud_alpha,
                    ev & terraria_rs::sim::snapshot::SNAP_EVENT_BLOOD_MOON != 0,
                    ev & terraria_rs::sim::snapshot::SNAP_EVENT_ECLIPSE != 0,
                );
            }
        }
        let local_grav_dir: f32 = snap_now.and_then(|s| s.players.iter().find(|p| p.index == 0)).map(|p| p.grav_dir).unwrap_or(1.0);
        // Linked: the NPC and projectile layers take this tick's rows (their visual clocks restart at the feed).
        if let Some(snap) = snap_now.filter(|_| linked) {
            if let Some(n) = &mut npcs {
                n.feed_snapshot(snap);
            }
            if let Some(p) = &mut projs {
                p.feed_snapshot(snap);
            }
            furniture.feed(sim.as_ref().and_then(|s| s.looks()), &snap.world);
        }

        for key in trs_client::mod_items::changed() {
            content.forget(&key);
            ui_bridge.forget(&key);
        }
        content.pump(&mut renderer);
        {
            let s = renderer.stats();
            spare.frame(s.uploaded_bytes, s.textures == s.textures_ready);
        }
        stages.lap("world inputs");
        let (dw, dh) = view_size(&platform, &renderer);
        if (dw, dh) != last_view_logged {
            last_view_logged = (dw, dh);
            trs_client::debug_eprintln!("[client] view {dw}x{dh} (window {:?})", platform.drawable_size());
        }
        // Plan 72, 10a.3: while the loading state runs, the frame is the splash only (vanilla's DrawSplash, one step per frame).
        if let Some(l) = loader.as_mut().filter(|l| l.active()) {
            let mut splash: Vec<trs_render::Sprite> = Vec::new();
            let ui_ready = ui_bridge.warm(l.shows_splash(), &mut content, &mut renderer);
            l.frame(&mut content, &mut renderer, (dw, dh), ui_ready, &mut splash);
            menu_fade = if l.finished() { l.fade_frames() } else { 0 };
            if let (true, Some(s)) = (l.finished(), sim.as_mut()) {
                s.say_again();
            }
            for line in l.report.lines.drain(..) {
                eprintln!("[client] {line}");
            }
            renderer.render(&trs_render::Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &splash, misc: &[], screen: &[] })?;
            grab_hook!('main, (dw, dh), world);
            last_frame = Some(Instant::now());
            limiter.wait();
            continue;
        }
        sprites.clear();
        // The vertex strips of the projectile layer (plan 69, 7g4 s4; TRS_PROJ=1): none when the layer is off.
        let mut proj_misc: Vec<trs_client::projectiles::MiscOwned> = Vec::new();
        let mut npc_misc: Vec<trs_client::projectiles::MiscOwned> = Vec::new();
        // The background's cloud draws (plan 69, L3 part 5, TRS_BG=1): misc draws of the HorizonClouds pass.
        let mut bg_misc: Vec<trs_client::background::BgMisc> = Vec::new();
        if let Some(v) = &mut world {
            let speed = 16.0;
            // Plan 72, 10a visual follow-up item 7: a linked client follows its player (vanilla's `DoDraw_UpdateCameraPosition`:
            // `screenPosition = PlayerFocusedScreenPosition()` = the player's centre less half the view, truncated, then
            // `ClampScreenPositionToWorld` to the play area, 640 px in from each world edge). The arrow-key pan is for the unlinked view.
            let follow = snap_now.filter(|_| linked).and_then(|s| s.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_PLAYER && e.index == 0));
            let own = sim.as_ref().and_then(|s| s.looks()).map(|l| l.own).unwrap_or_default();
            if let Some(row) = follow {
                let own_gfx = snap_now.and_then(|s| trs_client::hud_inputs::local_player(&s.players, &s.entities)).map_or(0.0, |p| p.0.gfx_off_y);
                let at = trs_client::world_view::camera_point(row, own_gfx);
                if let (Some(snap), 1..) = (snap_now, frame_ticks) {
                    let stool = trs_client::hud_inputs::local_player(&snap.players, &snap.entities).is_some_and(|(p, _)| p.stool_in_use != 0);
                    let strikes = effects.as_mut().map(|fx| std::mem::take(&mut fx.particles.strikes)).unwrap_or_default();
                    cam_moves.tick(snap, &own, at, stool, row.velocity_y != 0.0, strikes, options.settings().use_screen_shake, frame_ticks.min(8));
                    (0..frame_ticks.min(4)).for_each(|_| flare.tick([row.x, row.y]));
                }
                let by = cam_moves.offset(at);
                v.camera = trs_client::world_view::follow_camera([at[0] + by[0], at[1] + by[1]], (dw, dh), v.zoom, (v.world.width as f32 * 16.0, v.world.height as f32 * 16.0));
            } else {
                v.camera[0] += speed * (held[0] as i32 - held[1] as i32) as f32;
                v.camera[1] += speed * (held[2] as i32 - held[3] as i32) as f32;
                v.camera[0] += auto_pan;
            }
            if in_world {
                // `UpdateViewZoomKeys`, and `ForcedMinimumZoom` for a window larger than the world is shown.
                let mut s = options.settings().clone();
                let fancy = bestiary.is_open() || emote.is_open() || achievements.is_open() || menu.page_over_world();
                if !fancy && zoom_keys[0] != zoom_keys[1] {
                    s.game_zoom_target = (s.game_zoom_target + if zoom_keys[0] { 0.02 } else { -0.02 } * ui_ticks as f32).clamp(1.0, 2.0);
                    options.set_settings(s.clone());
                }
                v.zoom = (dw as f32 / 1920.0).max(dh as f32 / 1200.0).max(1.0) * s.game_zoom_target.clamp(1.0, 2.0);
                options.set_view_zoom(v.zoom);
            } else {
                v.zoom_by(0.02 * (zoom_keys[0] as i32 - zoom_keys[1] as i32) as f32);
            }
            v.env.anim.tiles_sway_in_wind = options.settings().tiles_sway_in_wind;
            let elapsed = fx_last.elapsed();
            fx_last = Instant::now();
            // `AmbientWindSystem` (the graveyard's drifting mist): the local player's zone and centre.
            if let Some(fx) = &mut effects {
                let center = snap_now
                    .filter(|_| linked)
                    .and_then(|s| trs_client::hud_inputs::local_player(&s.players, &s.entities))
                    .filter(|_| scene_driver.metrics().graveyard_tile_count >= trs_world::scene_metrics::GRAVEYARD_TILE_THRESHOLD)
                    .map(|(_, r)| [r.x as f32 + r.width as f32 * 0.5, r.y as f32 + r.height as f32 * 0.5]);
                fx.set_graveyard(center);
            }
            // Linked: the effects and the layers' animations run on the sim's ticks (as vanilla's `Main.Update` runs them), not on the wall
            // clock, so a slow frame does not age them faster than the simulation. At most 8 ticks: a long stall is not replayed.
            let elapsed = match (linked, frame_ticks) {
                (true, 0) => Duration::ZERO,
                (true, n) => Duration::from_secs_f64((f64::from(n.min(8)) + 0.0002) / 60.0),
                _ => elapsed,
            };
            stages.lap("camera");
            if let Some(fx) = &mut effects {
                if let Some(snap) = snap_now {
                    let l = sim.as_ref().and_then(|s| s.looks());
                    fx.views = trs_client::native_world::snapshot_views(&snap.entities);
                    fx.particles.set_entities(&snap.entities, &snap.players, l);
                }
                fx.particles.outside = filters.as_ref().map_or(1.0, |f| f.outside());
                fx.particles.add(sim.as_ref().map_or(&[][..], |s| s.events()).iter().flat_map(|e| e.particles.iter().copied()));
                fx.advance(v, (dw, dh), elapsed, &mut content, &renderer, &|id| renderer.texture_size(id));
                for (at, time) in fx.particles.meals() {
                    if at.0 >= 0 && at.1 >= 0 && at.0 < v.world.width as i32 && at.1 < v.world.height as i32 && matches!(v.world.tile(at.0, at.1).tile_type, 21 | 467 | 88) {
                        chest_lids.eat(at, time);
                    }
                }
            }
            if let Some(fx) = &mut effects {
                fx.particles.prepare(&mut content, &renderer, &|id| renderer.texture_size(id));
                fx.particles.prepare_lightning(&mut content, &mut renderer);
                let mut sounds = std::mem::take(&mut fx.particles.sounds);
                sounds.extend(gulps.drain(..).map(|(x, y)| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::world_sound(7, x * 16 + 16, y * 16 + 16, 1))));
                if let Some(a) = &mut audio {
                    a.queue_fx(sounds);
                }
            }
            stages.lap("effects step");
            if let Some(p) = &mut projs {
                p.prepare(&mut content, &renderer, &|id| renderer.texture_size(id));
                p.prepare_misc(&mut content, &mut renderer);
                p.advance(elapsed);
            }
            (0..if linked { frame_ticks.min(8) } else { 1 }).for_each(|_| orb.tick());
            stages.lap("projectiles step");
            if let Some(b) = &mut bg {
                if let Some(snap) = snap_now {
                    b.feed_snapshot(snap, trs_client::hud_inputs::local_player(&snap.players, &snap.entities).map_or(0, |(p, _)| p.index as u8));
                    let dont_starve = sim.as_ref().and_then(|s| s.looks()).is_some_and(|l| l.own.carried & 1 << 11 != 0);
                    b.inputs.dont_starve_world = dont_starve;
                    v.sky.dont_starve_world = dont_starve;
                }
                if online.is_some() {
                    let new = sim.as_ref().map_or(&[][..], |s| s.events()).iter().flat_map(|e| e.sky.iter().copied());
                    b.sky_of_server(new, |who| {
                        let e = snap_now?.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_PLAYER && e.index == who as i32)?;
                        Some([e.x + (e.width / 2) as f32, e.y + (e.height / 2) as f32])
                    });
                } else {
                    b.own_sky();
                }
                if let Some(sc) = bg_scene {
                    b.inputs.scene = sc;
                }
                // Linked it ticks once a call (`lock_step`).
                for _ in 0..if linked { frame_ticks.min(8) } else { 1 } {
                    b.advance(v, (dw, dh), elapsed);
                }
            }
            stages.lap("background step");
            if let (Some(f), Some(n)) = (&mut filters, &npcs) {
                // Plan 69, L4 part 3: the closest NPCs of the towers and the Moon Lord, from the held snapshot's rows.
                let c = n.closest_npc_centres(&[493, 507, 422, 517, 398], v.camera);
                f.set_npc_centres([c[0], c[1], c[2], c[3], c[4]]);
                f.moon_target = n.moon_target();
            }
            if let Some(f) = &mut filters {
                f.advance(v, (dw, dh), elapsed);
            }
            // The player layer (plan 69, 7e2): the draw sets of the held snapshot's players. The draw position and the shadow
            // are the caller's (stand-in: the camera transform is not wired yet); the layers draw nothing until 7e3.
            if let (Some(pl), Some(snap)) = (&mut players, snap_now) {
                pl.tick_snapshot(snap, DrawArgs::default());
            }
            if let Some(n) = &mut npcs {
                n.prepare(&mut content, &renderer, &|id| renderer.texture_size(id));
                n.prepare_misc(&mut content, &mut renderer);
                let mut pending = n.advance(elapsed);
                n.attach_emote_contexts(&mut pending, &v.world);
                match &mut effects {
                    Some(fx) => fx.spawn_npc_effects(v, (dw, dh), &pending),
                    None => n.note_unwired(npcs::unwired_without_effects(&pending)),
                }
                if let (Some(at), Some(fx)) = (n.take_core_opened(), &mut effects) {
                    fx.core_opens(v, (dw, dh), at);
                }
            }
            if let (Some(el), Some(snap), Some(engine)) = (&mut entity_lights, snap_now, v.lighting.as_mut()) {
                for ev in sim.as_ref().map_or(&[][..], |s| s.events()) {
                    el.add(&ev.lights, engine);
                }
                el.advance(snap, engine);
            }
            // The client-kept smoothed mushroom value (plan 69, L3 part 3), from the local player's centre (Player.Center:
            // the position plus half the body, 10 x 21 px), once per drawn frame, before the light and the sky colours read it.
            if let Some(snap) = snap_now {
                if let Some(row) = snap.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_PLAYER && e.index == 0) {
                    v.advance_mushroom([row.x + 10.0, row.y + 21.0]);
                }
            }
            stages.lap("entities step");
            let t0 = Instant::now();
            // The light of this frame: the GPU blur with `TRS_LIGHT_GPU=1`, else the CPU blur (the default since 10a.11). Both go through
            // `update_light`, so the lit view exists before the reveal below (the reveal sat inside the GPU-only branch, so with the
            // default CPU light the discovered map was never fed: item 11 of the visual follow-up, a black minimap).
            if light_gpu {
                let mut gpu = |c: &mut [[f32; 3]], d: &[[f32; 3]], w: usize, h: usize, p: usize| {
                    if let Err(e) = renderer.blur_light(c, d, w, h, p) {
                        trs_client::debug_eprintln!("[client] GPU light blur: {e}");
                    }
                };
                v.update_light((dw, dh), Some(&mut gpu));
            } else {
                v.update_light((dw, dh), None);
            }
            // Plan 72, 10a.9 item 1: the reveal feed. The lit area's light goes to the client's discovered map (vanilla's
            // `Map.Update` by the lighting). The tile centre is the player's `MountedCenter` (SceneMetrics.TileCenter).
            {
                let mc = map_client.get_or_insert_with(|| trs_client::map_client::MapClient::new(v.world.width, v.world.height));
                let centre = snap_now.and_then(|s| s.players.iter().find(|p| p.index == 0)).map_or((0, 0), |p| ((p.mounted_center[0] / 16.0) as i32, (p.mounted_center[1] / 16.0) as i32));
                // Only once the chunks under the revealed area (the view area less the 28 tile scan padding) have arrived.
                let loaded = match (tile_feed.as_ref(), v.env.light.as_ref()) {
                    (Some(f), Some(l)) => {
                        let pad = trs_client::look_settings::now().light.pad();
                        f.covers_tiles(l.area.x + pad, l.area.y + pad, l.area.w - 2 * pad, l.area.h - 2 * pad)
                    }
                    _ => true,
                };
                // ... and the light of the cycle that follows (scan and blur take up to four frames) was computed from them.
                reveal_ready_frames = if loaded { reveal_ready_frames + 1 } else { 0 };
                if reveal_ready_frames > 8 {
                    trs_client::map_client::feed_reveal(mc, v, centre);
                }
            }
            stages.lap("lighting");
            if let Some(fx) = &mut effects {
                fx.behind(v, (dw, dh));
            }
            mod_show.ready(&mut content, &mut renderer, t.as_secs_f32());
            if let Some(b) = &mut bg {
                // The background's sprites come before the world tiles (7f3, `TRS_BG=1`).
                b.draw(v.zoom, &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
                bg_misc = b.take_misc();
                let shown = mod_show.sky(&mut renderer, v, (dw, dh), t.as_secs_f32(), b.sky_end);
                bg_misc.splice(0..0, shown);
                // V-10: the sun behind the leaves, as much as the ground leaves free of it.
                let (sun, view) = b.celestial();
                let tl = v.top_left((dw, dh));
                sun_seen = if options.settings().foreground_sunlight_effects && b.surface_shown() { trs_client::sun::visibility(&v.world, [tl[0] + sun[0], tl[1] + sun[1]], &b.sun_free) } else { 0.0 };
                v.leaves = trs_client::sun::Leaves::new(&v.sky, sun, view, sun_seen);
            }
            cam_moves.draw_back((dw, dh), &mut sprites);
            // Plan 72, round 9: `WiresUI.Settings.DrawWires` and `DrawWires`' inputs from the local player (a mechanical item held, or the wire
            // display accessory on with its toggle). Not read: `Main.noTrapsWorld`.
            v.underground_bg = bg.is_some();
            v.set_wires(snap_now.and_then(|snap| {
                let (p, _) = trs_client::hud_inputs::local_player(&snap.players, &snap.entities)?;
                let t = trs_client::inventory_layer::phase_table(snap)?;
                let held = t.inventory.get(p.selected_item.max(0) as usize).map(|s| s.item)?;
                let held_air = held.type_ == 0 || held.stack == 0;
                let info = p.info_acc_mech_show_wires != 0;
                let st = p.builder_acc_status;
                let draw = if held_air || held.mech == 0 { info && st[8] == 0 } else { true };
                if !draw {
                    return None;
                }
                let status = if info { [st[4] as i32, st[5] as i32, st[6] as i32, st[7] as i32, st[9] as i32] } else { [1; 5] };
                Some(trs_world::draw::WireIn { hide_wires: !held_air && held.type_ == 3620, status, downed_golem: snap.world.event_flags & (1u64 << 20) != 0 })
            }));
            // Plan 72, round 9: the crack entries of the interact feed (hitReplace's first, as `DrawTileCracks` runs them).
            let mut wobbling = Vec::new();
            v.set_cracks(sim.as_ref().and_then(|s| s.interact()).map_or_else(Vec::new, |f| {
                let mut c: Vec<(bool, trs_world::draw::CrackIn)> = f.cracks.iter().map(|k| (k.wall, trs_world::draw::CrackIn { x: k.x, y: k.y, damage: k.damage, crack_style: k.crack_style })).collect();
                wobbling = c.clone();
                c.sort_by_key(|(w, _)| *w);
                c
            }));
            v.wobble.see(&wobbling, frame_ticks);
            stages.lap("background draw");
            stages.drawn("sky and background", sprites.len());
            // What vanilla draws among the walls and tiles (`DoDraw_WallsTilesNPCs`): each part goes to its place in the view's list.
            let looks = sim.as_ref().and_then(|s| s.looks());
            let steps = if linked { frame_ticks.min(8) } else { 1 };
            v.before_walls.clear();
            v.behind_tiles.clear();
            let mut slot_misc: [Vec<trs_client::projectiles::MiscOwned>; 3] = Default::default();
            if let Some(n) = &mut npcs {
                let mut part = Vec::new();
                n.draw(v, (dw, dh), entity_alpha, looks, npcs::Part::BeforeWalls, &mut part);
                slot_misc[0] = n.take_misc();
                v.before_walls = part;
                let mut part = Vec::new();
                if let (Some(snap), Some(l)) = (snap_now, looks) {
                    wof.draw(snap, l, n, v, (dw, dh), entity_alpha, &mut content, &renderer, &|id| renderer.texture_size(id), &mut part);
                }
                part.append(&mut v.behind);
                if let Some(snap) = snap_now {
                    let centre = follow.map_or(v.camera, |r| [r.x + 10.0, r.y + 21.0]);
                    for _ in 0..steps {
                        for ring in drama.tick(snap, v, centre) {
                            if let Some(fx) = &mut effects {
                                fx.spawn_flying(v, (dw, dh), &trs_client::moon_lord::ring_dust(&ring, &mut ring_rand));
                            }
                        }
                    }
                }
                drama.draw(v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), &mut part);
                n.draw(v, (dw, dh), entity_alpha, looks, npcs::Part::BehindSoftTiles, &mut part);
                slot_misc[1] = n.take_misc();
                v.behind = part;
            }
            {
                let mut part = Vec::new();
                if let Some(p) = &mut projs {
                    if let Some(n) = &npcs {
                        p.feed_npcs(n.rows(), entity_alpha);
                    }
                    p.draw(v, (dw, dh), entity_alpha, looks, trs_client::projectiles::Part::BehindTiles, &mut part);
                    slot_misc[2] = p.take_misc();
                }
                if let Some(n) = &mut npcs {
                    n.draw(v, (dw, dh), entity_alpha, looks, npcs::Part::BehindTiles, &mut part);
                    slot_misc[2].extend(n.take_misc());
                }
                v.behind_tiles = part;
            }
            if let Some(snap) = snap_now {
                v.item_look = items.look(snap, sim.as_ref().and_then(|s| s.visual()).unwrap_or(&trs_client::host_link::HostVisual::START), v);
            }
            v.prepare_items(&mut content, &renderer, &|id| renderer.texture_size(id));
            furniture.prepare(&mut content, &mut renderer);
            mod_show.world(terraria_rs::item::modded::place::BEHIND, v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
            v.draw((dw, dh), &mut content, &renderer, &mut sprites);
            // The sky is drawn only where the ground leaves it free. (Turned over, the view's box is another one: only all or nothing then.)
            if let Some(b) = &bg {
                let (which, black) = b.hideable.clone();
                let seen = v.sky_seen((dw, dh), &content, black);
                let none = seen[2] <= 0.0 || seen[3] <= 0.0;
                if none || local_grav_dir == 1.0 {
                    trs_client::sky_box::cut(&mut sprites[which], seen);
                }
                if none {
                    bg_misc.clear();
                }
            }
            for (mut all, at) in slot_misc.into_iter().zip(v.parts_at) {
                all.iter_mut().for_each(|m| m.shift(at));
                npc_misc.append(&mut all);
            }
            if let (Some(pl), Some(snap)) = (&mut players, snap_now) {
                pl.prepare_dyes(&mut content, &mut renderer);
                pl.prepare_body(&mut content, &renderer, &|id| renderer.texture_size(id));
                pl.prepare_misc(&mut content, &mut renderer);
                pl.looks = looks.map(|l| l.players.clone()).unwrap_or_default();
                let (cam, _, _) = Effects::screen(v, (dw, dh));
                let mut sink = effects.as_mut().and_then(|fx| fx.body_dust(v, (dw, dh)));
                let hair = trs_client::players::HairWorld { world_surface: v.world.world_surface, rock_layer: v.world.rock_layer, max_tiles_y: v.world.height as i32, disco: v.env.anim.disco };
                let seated = |i: i32| looks.and_then(|l| l.players.get(&i)).is_some_and(|p| p.locked_to_tile);
                pl.liquid_alpha = v.liquid_alpha();
                furniture.draw_dolls(v, (dw, dh), pl, &hair, &mut sprites, &mut proj_misc);
                pl.draw_body_of(&seated, true, snap, [dw as f32, dh as f32], [cam.x, cam.y], &mut sprites, sink.as_mut().map(|s| s as &mut dyn trs_present::player_shampoo::BodyDust), v.env.light.as_ref(), &hair, v.zoom, &mut |slot, at| projs.as_mut().map_or(Vec::new(), |p| trs_client::furniture::held_by(p, v, (dw, dh), entity_alpha, looks, slot, at, &mut proj_misc)));
                proj_misc.extend(pl.take_misc());
            }
            if let Some(p) = &mut projs {
                p.draw(v, (dw, dh), entity_alpha, looks, trs_client::projectiles::Part::BehindNpcs, &mut sprites);
                proj_misc.extend(p.take_misc());
            }
            stages.lap("tiles draw"); stages.world();
            stages.drawn("walls and tiles", sprites.len());
            furniture.draw_leashed(v, (dw, dh), entity_alpha, &mut sprites);
            if let Some(n) = &mut npcs {
                n.without.clone_from(&mod_show.without[0]);
                mod_show.world(terraria_rs::item::modded::place::UNDER_NPCS, v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
                n.draw(v, (dw, dh), entity_alpha, looks, npcs::Part::Usual, &mut sprites);
                mod_show.world(terraria_rs::item::modded::place::OVER_NPCS, v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
                // Plan 69, L4: the Eternia crystal's win flash and end, into the screen filters (before their draws below).
                let events = n.take_crystal_events();
                // Plan 69, L4 part 4: the pillars' force fields (misc quads) and their filter inputs, in the same draw.
                let pillars = n.take_pillar_events();
                npc_misc.extend(n.take_misc());
                if let Some(f) = &mut filters {
                    f.crystal(&events);
                    f.pillars(&pillars);
                }
            }
            // Plan 72, 10a.9 leftovers round 4, item 2: the map heads' render targets the last map draw asked for (the CPU target
            // path, `trs_render::target`), made before this frame's map draw.
            stages.lap("npcs draw");
            stages.drawn("npcs", sprites.len());
            if let (Some(mc), Some(snap)) = (map_client.as_mut(), snap_now) {
                if !mc.heads_attached {
                    mc.heads.attach(content.asset_root());
                    mc.heads_attached = true;
                }
                let hair = trs_client::players::HairWorld { world_surface: v.world.world_surface, rock_layer: v.world.rock_layer, max_tiles_y: v.world.height as i32, disco: v.env.anim.disco };
                mc.heads.beards = looks.map(|l| l.players.iter().map(|(k, p)| (*k, p.beard)).collect()).unwrap_or_default();
                mc.heads.prepare(&mut renderer, snap, &hair);
                for (name, size, id) in mc.heads.unregistered() {
                    let tex = ui_bridge.register_external(&name, size, id);
                    mc.heads.set_ui_tex(id, tex);
                }
            }
            stages.lap("map heads");
            if let Some(p) = &mut projs {
                p.without.clone_from(&mod_show.without[1]);
                mod_show.world(terraria_rs::item::modded::place::UNDER_PROJECTILES, v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
                for part in [trs_client::projectiles::Part::Behind, trs_client::projectiles::Part::Usual] {
                    p.draw(v, (dw, dh), entity_alpha, looks, part, &mut sprites);
                    proj_misc.extend(p.take_misc());
                }
                mod_show.world(terraria_rs::item::modded::place::OVER_PROJECTILES, v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
                // 7d5a: the draws' `Lighting.AddLight` (332, 488) reach the engine before the next light frame.
                let lights = p.take_lights();
                if let Some(engine) = v.lighting.as_mut() {
                    for (i, j, rgb) in lights {
                        engine.add_light(i, j, rgb);
                    }
                }
            }
            // The player body (plan 69, 7e3 part 3, TRS_PLAYERS=1): the body quads of the held snapshot's players, after the projectiles (Main.DoDraw: DrawNPCs, DrawProjectiles, DrawPlayers_AfterProjectiles; 10a.visual round 2: the players were drawn before the projectiles, so a held shortsword covered the front arm).
            stages.lap("projectiles draw");
            stages.drawn("projectiles", sprites.len());
            if let (Some(snap), Some(l)) = (snap_now, looks) {
                player_fx.prepare(l, &mut content, &renderer, &|id| renderer.texture_size(id));
                let (dust, lights) = player_fx.gates(snap, l, v, (dw, dh), steps, &mut sprites);
                if let Some(fx) = &mut effects {
                    fx.spawn_flying(v, (dw, dh), &dust);
                }
                if let Some(engine) = v.lighting.as_mut() {
                    for at in lights {
                        engine.add_light((at[0] / 16.0) as i32, (at[1] / 16.0) as i32, [0.4, 0.2, 0.9]);
                    }
                }
            }
            let item_look = snap_now.map(|s| items.look(s, sim.as_ref().and_then(|s| s.visual()).unwrap_or(&trs_client::host_link::HostVisual::START), v)).unwrap_or_default();
            if let Some(fx) = &mut effects {
                let dyes = players.as_ref().map(|pl| trs_client::effects::DustDyeCtx { time: item_look.global_time, residue: None, images: pl.dye_state().1 });
                fx.draw_particles(false, v, (dw, dh), item_look, dyes.as_ref(), &|id| renderer.texture_size(id), &mut sprites, &mut proj_misc);
            }
            if let (Some(pl), Some(snap)) = (&mut players, snap_now) {
                let (cam, _, _) = Effects::screen(v, (dw, dh));
                let mut sink = effects.as_mut().and_then(|fx| fx.body_dust(v, (dw, dh)));
                let hair = trs_client::players::HairWorld { world_surface: v.world.world_surface, rock_layer: v.world.rock_layer, max_tiles_y: v.world.height as i32, disco: v.env.anim.disco };
                let seated = |i: i32| looks.and_then(|l| l.players.get(&i)).is_some_and(|p| p.locked_to_tile);
                pl.draw_body_of(&seated, false, snap, [dw as f32, dh as f32], [cam.x, cam.y], &mut sprites, sink.as_mut().map(|s| s as &mut dyn trs_present::player_shampoo::BodyDust), v.env.light.as_ref(), &hair, v.zoom, &mut |slot, at| projs.as_mut().map_or(Vec::new(), |p| trs_client::furniture::held_by(p, v, (dw, dh), entity_alpha, looks, slot, at, &mut proj_misc)));
                proj_misc.extend(pl.take_misc());
            }
            if let Some(p) = &mut projs {
                p.draw(v, (dw, dh), entity_alpha, looks, trs_client::projectiles::Part::OverPlayers, &mut sprites);
                proj_misc.extend(p.take_misc());
            }
            if let Some(fx) = &mut effects {
                let dyes = players.as_ref().map(|pl| trs_client::effects::DustDyeCtx { time: item_look.global_time, residue: None, images: pl.dye_state().1 });
                fx.draw_particles(true, v, (dw, dh), item_look, dyes.as_ref(), &|id| renderer.texture_size(id), &mut sprites, &mut proj_misc);
            }
            // The front liquid (and the wires after it) after the players, NPCs, projectiles, gore and dust: Main.DoDraw draws
            // DrawRain, DrawGore, DrawDust, then DrawWaters (63661-63668), so dust under the surface is covered as in vanilla.
            stages.lap("players draw");
            stages.drawn("players", sprites.len());
            let front_liquid = v.take_front_liquid();
            let mut front_liquid = Some(front_liquid);
            if let Some(n) = &mut npcs {
                n.draw(v, (dw, dh), entity_alpha, looks, npcs::Part::OverPlayers, &mut sprites);
                npc_misc.extend(n.take_misc());
            }
            if let Some(snap) = snap_now {
                items.tick(steps);
                items.prepare(snap, &mut content, &renderer, &|id| renderer.texture_size(id));
                let visual = sim.as_ref().and_then(|s| s.visual()).unwrap_or(&trs_client::host_link::HostVisual::START);
                let mut glints = items.draw(snap, looks, visual, v, (dw, dh), entity_alpha, steps, &mut sprites);
                glints.extend(trs_client::items::fall_sparkles(v, &mut fall_rand));
                if let Some(fx) = &mut effects {
                    fx.spawn_still(v, (dw, dh), &glints);
                }
            }
            // The rain (plan 69, 7f6, TRS_BG=1): vanilla's DrawRain comes after the items and before the gore and dust.
            if let Some(b) = &mut bg {
                b.draw_weather(v.zoom, &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
            }
            if let Some(fx) = &mut effects {
                // Plan 69, 7g3 g item 5 (`TRS_DYES=1`): the dust dyes take the player layer's dye images and its last dyed quad.
                let dust_ctx = players.as_ref().and_then(|pl| {
                    let (on, images) = pl.dye_state();
                    on.then(|| trs_client::effects::DustDyeCtx { time: snap_now.map_or(0.0, |s| s.world.global_time_wrapped_hourly), residue: pl.dye_residue, images })
                });
                fx.front(v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), dust_ctx.as_ref(), &mut sprites);
                sprites.extend(front_liquid.take().unwrap_or_default());
                // Plan 72, 10a.9 decision 2: a player's bubble is anchored at the player's entity row (Entity.Top: x plus half the width).
                let pose = |kind, index| match kind {
                    trs_present::emote::EntityKind::Player => snap_now.and_then(|s| {
                        s.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_PLAYER && e.index == index as i32).map(|e| trs_present::emote::EntityPose {
                            top_x: e.x + e.width as f32 / 2.0,
                            visual_y: e.y,
                            direction: i32::from(e.direction),
                            width: e.width,
                        })
                    }),
                    _ => npcs.as_ref().and_then(|n| n.pose(kind, index, entity_alpha)),
                };
                fx.bubbles(v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), &pose, &mut sprites);
            }
            sprites.extend(front_liquid.take().unwrap_or_default());
            if let Some(p) = &mut projs {
                p.draw(v, (dw, dh), entity_alpha, looks, trs_client::projectiles::Part::OverWires, &mut sprites);
                proj_misc.extend(p.take_misc());
            }
            if let (Some(snap), Some(l)) = (snap_now, looks) {
                player_fx.over(snap, l, v, (dw, dh), entity_alpha, &mut sprites);
            }
            // `Main.DoDraw` 63688-63692: the flare, the boss' darkness, what lies over the player's eyes.
            if let Some(b) = &bg {
                let (sun, view) = b.celestial();
                flare.draw(&v.sky, sun, view, v.top_left((dw, dh))[1], own.sun_scorch, sun_seen, v.zoom, &mut content, &renderer, &mut sprites);
            }
            let hole = content.texture("Images/Extra_49", &renderer).and_then(|id| Some((id, renderer.texture_size(id)?)));
            let eyes = follow.map_or([0.0; 2], |r| {
                let (tl, off) = (v.top_left((dw, dh)), snap_now.and_then(|s| trs_client::hud_inputs::local_player(&s.players, &s.entities)).map_or(0.0, |p| p.0.gfx_off_y));
                [r.x - tl[0], r.y - tl[1] + off]
            });
            cam_moves.draw_front((dw, dh), eyes, v.zoom, hole, &mut sprites);
            bg_misc.append(&mut v.lit);
            drama.draw_white((dw, dh), &mut sprites);
            // `Main.DoDraw` (Main.cs 63787-63799): the black fade over the whole screen after the world (vanilla draws it after the
            // popups and before the interface layers; here it is the last world draw, so the HUD stays on top as in vanilla, while the
            // popups and combat text, drawn later in the UI pass, are not covered). Alpha: the counter clamped to 255; the counter drops
            // by 25 per tick (about 10 ticks from a respawn).
            if black_fade_in > 0 {
                sprites.push(Sprite::solid(0.0, 0.0, dw as f32, dh as f32, [0.0, 0.0, 0.0, black_fade_in.min(255) as f32 / 255.0]));
            }
            stages.lap("front and dust draw");
            stages.drawn("water, rain, dust", sprites.len());
            let dt = t0.elapsed();
            world_cpu += dt;
            world_cpu_max = world_cpu_max.max(dt);
            world_frames += 1;
        } else {
            test_scene(&mut sprites, dw as f32, dh as f32, t.as_secs_f32());
        }
        if env_flag("TRS_ENTITIES", trs_client::switches::linked()) {
            if linked {
                // Linked (10a.1): this tick's rows, filtered as the start-up list is (a layer's rows replace the stand-ins of its kind).
                let npc_now = npcs.as_ref().is_some_and(|n| n.has_rows());
                let proj_now = projs.as_ref().is_some_and(|p| p.has_rows());
                let rows: Vec<EntityView> = snap_now
                    .map(views_of)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|e| e.kind != Kind::Item && !(npc_now && e.kind == Kind::Npc) && !(proj_now && e.kind == Kind::Projectile))
                    .collect();
                trs_client::entities::stand_ins(&rows, entity_alpha, &mut sprites);
            } else {
                trs_client::entities::stand_ins(&entities, entity_alpha, &mut sprites);
            }
        }
        if let Some(n) = &mut npcs {
            let boxes = n.stand_in_views();
            trs_client::entities::stand_ins(&boxes, entity_alpha, &mut sprites);
        }
        if let Some(p) = &mut projs {
            let boxes = p.stand_in_views();
            trs_client::entities::stand_ins(&boxes, entity_alpha, &mut sprites);
        }
        if let Some(v) = world.as_ref() {
            mod_show.world(terraria_rs::item::modded::place::WORLD, v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
        }
        npc_misc.extend(mod_show.take_shields());
        // The HUD follows the world's sprites; the flip covers only the world (vanilla draws its UI without the game view matrix).
        let world_sprites = sprites.len();
        stages.drawn("boxes and mods' own", world_sprites);
        // Plan 72, 10a.11 follow-up 0: the loading contact sheet and its counter are a debug tool (`TRS_DEBUG_SHEETS=1`), not part of the frame.
        if trs_client::switches::debug_sheets_on(env("TRS_DEBUG_SHEETS").as_deref()) {
            content.draw_sheets(&renderer, (dw, dh), 48.0, 48.0, &mut sprites, &|id| renderer.texture_size(id));
            let (ready, total) = content.progress(&renderer);
            let status_line = if total > 0 { format!("Sheets {ready} / {total}") } else { "Terraria".to_string() };
            content.draw_text(&mut renderer, &status_line, 12.0, 8.0, [1.0, 1.0, 1.0, 1.0], &mut sprites);
        }
        // Plan 72, 10a.2: the layer chain of this frame (UI scale 1.0 until the settings are read; the draws are wired at 10a.5-10a.9).
        // The frame's values for the HUD: the mouse and buttons (the release edges), the camera and zoom, the cursor pulse per tick.
        trs_client::mod_items::name(loader.as_mut().and_then(|l| l.localization.as_mut()), &mut mod_names);
        // The keys the texts name, as they are set now (`Lang.InitGlobalSubstitutions`).
        if let Some(loc) = loader.as_mut().and_then(|l| l.localization.as_mut()) {
            trs_lang::map_legend::name_stations(&loc.manager, &loc.lang);
            if loop_frame % 30 == 0 || !loc.manager.globals.contains_key("InputTrigger_Jump") {
                let o = options.settings();
                trs_client::controls_client::name_keys(&menu.controls.profile, &mut loc.manager, [o.disable_quick_trash, o.disable_left_shift_trash_can, o.reversed_up_down_armor_set_bonuses]);
            }
        }
        let mods_now = terraria_rs::item::modded::all().0;
        if mods_now != mod_recipes {
            mod_recipes = mods_now;
            craft_book = terraria_rs::item::recipe::RecipeBook::build().ok();
        }
        if !hud_labels_tried {
            if let Some(loc) = loader.as_ref().and_then(|l| l.localization.as_ref()) {
                hud_labels_tried = true;
                match trs_client::hud::HudLabels::from_manager(&loc.manager) {
                    Ok(l) => hud_labels = Some(l),
                    Err(e) => trs_client::debug_eprintln!("[client] HUD labels: {e}"),
                }
                match trs_client::hud::invasion_strings(loc) {
                    Ok(s) => invasion_strings = Some(s),
                    Err(e) => trs_client::debug_eprintln!("[client] invasion strings: {e}"),
                }
                match trs_client::info_text::InfoTexts::from_localization(loc) {
                    Ok(t) => info_texts = Some(t),
                    Err(e) => trs_client::debug_eprintln!("[client] info texts: {e}"),
                }
                match trs_client::container_frame::chest_lang(loc) {
                    Ok(l) => chest_lang = Some(l),
                    Err(e) => trs_client::debug_eprintln!("[client] chest strings: {e}"),
                }
                craft_inter = loc.legacy_values("inter");
                {
                    // Plan 72, 10a.7 item B: GameUI.Buy/BuyWithValue/Cancel and Lang.inter[15..18] (the coin words).
                    let inter = loc.legacy_values("inter").unwrap_or_default();
                    let w = |i: usize| inter.get(i).cloned().unwrap_or_default();
                    let key = |k: &str| loc.manager.get_text_value(k).unwrap_or_default();
                    hair_labels = Some(trs_client::hair_window_layer::HairLabels { change: key("GameUI.Change"), buy_with_value: key("GameUI.BuyWithValue"), buy: key("GameUI.Buy"), cancel: key("GameUI.Cancel"), inter: [w(15), w(16), w(17), w(18)] });
                }
                match trs_client::banner_frame::banner_strings(loc) {
                    Ok(s) => banner_strings = Some(s),
                    Err(e) => trs_client::debug_eprintln!("[client] banner strings: {e}"),
                }
            }
        }
        stages.lap("boxes");
        let frame_ticks = ui_ticks;
        let hud_pin = hud_input.snapshot();
        let (hud_left, hud_right, hud_left_release, hud_right_release) = {
            // The keyboard alone: two keys are the buttons too.
            let [left, right] = keyboard_mode.buttons();
            hud.buttons(hud_pin.mouse.buttons[0] || left, hud_pin.mouse.buttons[1] || right)
        };
        prev_hud_left = hud_left;
        if let Some(h) = sim.as_ref().and_then(|s| s.hover()) {
            hover_state.apply(h);
        }
        let link_tick = if linked { sim.as_ref().and_then(|s| s.latest_tick()) } else { None };
        if paused {
            // The pointer's colour and the texts pulse on while the world stands still (`DoUpdate_AnimateCursorColors`).
            (0..frame_ticks).for_each(|_| hud.tick(None));
        } else {
            hud.tick(link_tick);
        }
        for _ in 0..frame_ticks {
            mouse_text.tick();
        }
        // `Main.UIScale`, and `UpdateMenuScale` in the title menu (the credits are drawn for the whole window).
        let at_title = menu_on && menu.running();
        let ui_scale = if !at_title {
            trs_client::hud_inputs::ui_scale(options.settings().ui_scale_wanted, (dw, dh))
        } else if menu.credits.is_seen() {
            1.0
        } else {
            (dh as f32 / 900.0).max(1.0)
        };
        // The window system answers some time later.
        if window_tell.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
            window_tell = None;
            eprintln!("[client] window: {}", platform.window_state());
        }
        if window_seen != [dw as i32, dh as i32] {
            window_seen = [dw as i32, dh as i32];
            if !resolution_asked.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
                // On a scaled desktop a size of the list can come out a pixel larger or smaller.
                let listed = platform.display_sizes().into_iter().find(|&(w, h)| w.abs_diff(dw) <= 1 && h.abs_diff(dh) <= 1);
                let (w, h) = listed.unwrap_or((dw, dh));
                (menu.state.pending_display.width, menu.state.pending_display.height) = (w as i32, h as i32);
            }
        }
        // The keyboard alone: while its keys aim in the world the pointer lies there, for the names and marks there too, and has the picture of a controller's cursor.
        let real_mouse = [hud_pin.mouse.x, hud_pin.mouse.y];
        keyboard_mode.aim.mouse(real_mouse, hud_pin.mouse.buttons[0] || hud_pin.mouse.buttons[1]);
        let [aimed, cursor_at] = [keyboard_mode.aim.point(), keyboard_mode.aim.cursor()].map(|at| {
            at.zip(world.as_ref()).map(|(at, v)| {
                let c = Effects::screen(v, (dw, dh)).0;
                trs_client::keyboard_aim::mouse_on(at, [c.x, c.y], v.zoom.max(0.01), dh, local_grav_dir < 0.0)
            })
        });
        // The window's own pixels, for what is drawn with the world's zoom.
        let raw_screen = trs_client::hud_inputs::HudScreen {
            width: dw as i32,
            height: dh as i32,
            camera: match &world {
                Some(v) => {
                    let c = Effects::screen(v, (dw, dh)).0;
                    [c.x, c.y]
                }
                None => [0.0, 0.0],
            },
            zoom: world.as_ref().map(|v| v.zoom).unwrap_or(1.0),
            ui_scale,
            mouse: aimed.unwrap_or(real_mouse),
            mouse_left: hud_left,
            mouse_left_release: hud_left_release,
            mouse_right: hud_right,
            mouse_right_release: hud_right_release,
            cursor_scale: hud.cursor.scale,
        };
        // `PlayerInput.SetZoom_UI`: the interface's own points. The menu's sprites are scaled at the end (`menu_scaled`).
        let mut hud_screen = trs_client::hud_inputs::HudScreen { ui_scale: if at_title { 1.0 } else { ui_scale }, ..raw_screen.in_ui() };
        // The keyboard alone: the pointer of the interface lies on the highlight and is not drawn, and the text about the item stands beside the bag.
        let (mut text_screen, mut pointer_screen) = (hud_screen.clone(), hud_screen.clone());
        if let Some(at) = cursor_at {
            pointer_screen.mouse = at.map(|v| (v as f32 / ui_scale) as i32);
        }
        // `PlayerInput.PostInput`: with the smart cursor it fades while no key gives a direction.
        let fades = if keyboard_mode.aim.rests() { -0.05 } else { 0.05 } * frame_ticks as f32;
        let alpha = (hud.gamepad_cursor.alpha + fades).clamp(0.0, 1.0);
        hud.gamepad_cursor = trs_ui::cursor::GamepadCursor { show: cursor_at.is_some(), alpha, pointer: pointer_screen.mouse.map(|v| v as f32), ..Default::default() };
        if let Some(at) = keyboard_mode.pointer(real_mouse, hud_pin.mouse.buttons[0] || hud_pin.mouse.buttons[1]) {
            hud_screen.mouse = at;
            text_screen.mouse = keyboard_mode.beside(hud_screen.width);
            pointer_screen.mouse = [-1000; 2];
        }
        let (hud_screen, text_screen, pointer_screen) = (hud_screen, text_screen, pointer_screen);
        {
            let zoom = raw_screen.zoom.max(0.01);
            // `camera` is the view's top left (`Effects::screen`, vanilla's `screenPosition`), not its centre.
            let tl = raw_screen.camera;
            script_cam = (raw_screen.camera, raw_screen.zoom);
            last_aim = trs_client::host_link::Aim { mouse: raw_screen.mouse, world: [tl[0] + raw_screen.mouse[0] as f32 / zoom, tl[1] + raw_screen.mouse[1] as f32 / zoom] };
            last_mouse_interface = std::mem::take(&mut frame_mouse_interface);
            hovering_npc = false;
            if let (Some(h), Some(snap), false) = (&input, snap_now, paused) {
                // As the game itself decides it (Player.cs 25055).
                let o = options.settings();
                if trs_client::hud_inputs::local_player(&snap.players, &snap.entities).is_some_and(|(p, _)| p.dead == 0) && (!last_mouse_interface || !o.disable_left_shift_trash_can) {
                    // The keyboard alone: its key uses the item too, and that keeps the smart cursor on.
                    let uses = if keyboard_mode.aim.buttons(Instant::now())[0] { terraria_rs::sim::input::IN_USE_ITEM } else { 0 };
                    smart_cursor.tick(h.last_words().0 | uses, o.smart_cursor_toggle_mode);
                }
            }
            hud.smart_cursor = smart_cursor.on;
            hud.rainbow_cursor = sim.as_ref().and_then(|s| s.looks()).is_some_and(|l| l.own.rainbow_cursor);
            if let Some(h) = &mut input {
                let o = options.settings();
                (h.tool_mode, h.smart_axe, h.smart_blocks) = (marks.wires.tool_mode as i32, o.smart_axe_after_pickaxe, o.smart_blocks_enabled);
            }
        }
        // Plan 72, 10b-13: the chat box (`DoUpdate_HandleChat`, `DoUpdate_Enter_ToggleChat`); the host runs the text (action frame kind 0x93).
        if let (true, Some(fonts)) = (linked && !(menu_on && menu.running()), ui_bridge.fonts()) {
            // `Main.InputTextSign` and `InputTextChest`.
            let (naming, on_sign) = (inv_state.chest.rename.active, game_text.on_sign());
            if naming || on_sign {
                let (sign, saved, chest) = snap_now.map_or((-1, vec![], -1), |s| (s.ui.sign_index, trs_client::chat_frame::npc_chat_u16(&s.ui.sign_text.bytes), s.ui.chest));
                let asked = game_text.frame(&events, sign, &saved, chest, &mut inv_state.chest.rename, &|| platform.clipboard_text());
                client_actions.extend(asked.actions);
                if let Some(a) = audio.as_mut() {
                    a.queue_fx(asked.sounds.into_iter().map(|n| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(n))));
                }
            }
            let gates = trs_ui::chat_input::ChatGates {
                edit_chest: naming,
                edit_sign: on_sign,
                ingame_options_window: options.window_open(),
                in_fancy_ui: bestiary.is_open() || emote.is_open() || achievements.is_open() || menu.page_over_world(),
                ..Default::default()
            };
            let limit = trs_ui::chat_monitor::chat_line_width_limit(hud_screen.width, hud_screen.ui_scale);
            for e in chat.type_frame(ui_ticks, &events, gates, limit, &fonts, &|| platform.clipboard_text()) {
                if let trs_ui::chat_input::ChatInputEvent::SendChat(t) = &e {
                    client_actions.push(trs_client::town_client::chat_action(&String::from_utf16_lossy(t)));
                }
                if let (Some(a), Some(q)) = (audio.as_mut(), trs_client::audio_adapt::chat_input_event(&e)) {
                    a.queue_fx([trs_client::sound_effects::FxSound::Legacy(q)]);
                }
            }
        }
        if (chat.drawing_player_chat || in_world && mod_show.writes()) != chat_text_on {
            chat_text_on = !chat_text_on;
            if chat_text_on {
                platform.start_text_input();
            } else {
                platform.stop_text_input();
            }
        }
        // Plan 72, 10b-12c: the town feed of a new host tick (an accepted assignment drops the carried NPC).
        if let Some(f) = sim.as_ref().and_then(|s| s.town()) {
            if link_tick != town_tick {
                town_tick = link_tick;
                let sounds = town_client.tick(f);
                if let Some(a) = audio.as_mut() {
                    a.queue_fx(sounds.into_iter().map(|n| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(n))));
                }
            }
        }
        // Plan 72, 10a.9 decision 3 (2026-12-19): `Main.playerInventory` is the host's flag from the dresser feed (kind 0x8A, bit 5),
        // not a placeholder. The host sets it on the inventory key, on chest and shop opens, and clears it on close (vanilla).
        // Plan 72, 10a.9 follow-up item 1: the host's flag is copied on its edge; the Escape toggle is the client's (`inventory_toggle`).
        inventory.sync_host(sim.as_ref().and_then(|s| s.dresser()).is_some_and(|d| d.player_inventory));
        let host_inventory_open = inventory.open();
        let main_mh = map_client.as_ref().map_or(0, |m| if !m.view.fullscreen && m.map_style == 1 { trs_ui::minimap::MH_MINIMAP } else { 0 }).min(hud_screen.height - 600);
        let mut inventory_extra_slots = 0;
        // Plan 72, 10a.5 phase 3: the hotbar's frame, owned (the name texts come from the loaded `Localization`). `inventoryBack` is
        // `(byte)invAlpha` from the layer 24 step (plan 72, 10a.6 item 2; it was a 220 stand-in before).
        // Plan 72, 10a.6 item 2: `DrawInterface_24_InterfaceLogic2` (pristine Main.cs 46678-46704) steps `invAlpha` once per interface draw and
        // sets `inventoryBack` to its byte. The hotbar and the inventory read the stepped value, so the step runs before them.
        inv_alpha.update();
        let hotbar_frame = match (snap_now, loader.as_ref().and_then(|l| l.localization.as_ref())) {
            (Some(snap), Some(loc)) => {
                let affix = |r: &terraria_rs::item_record::ItemRecord| loc.lang.affix_name(&loc.manager, r.type_, i32::from(r.prefix), None).unwrap_or_default();
                let fallback = craft_inter.as_ref().and_then(|v| v.get(37).cloned()).unwrap_or_default();
                let facts = trs_client::hud_inputs::HotbarFacts {
                    fallback: &fallback,
                    affix: &affix,
                    mouse_text: hud.mouse_text.color,
                    inventory_back: trs_client::hud_inputs::inventory_back_of(&inv_alpha),
                    player_inventory: host_inventory_open,
                    ignore_mouse_interface: false,
                    block_mouse: false,
                    control_torch: false,
                    glyph_time: snap.world.global_time_wrapped_hourly as f32,
                };
                trs_client::hud_inputs::hotbar_frame(snap, &hud_screen, &facts)
            }
            _ => None,
        };
        // The NPC names of the critter guide (`GivenOrTypeName`, the type name here), from the loaded tables.
        let npc_name_of = |ty: i32| -> String {
            match loader.as_ref().and_then(|l| l.localization.as_ref()) {
                Some(loc) => {
                    let key = loc.lang.npc_name(&loc.manager, ty).key().to_string();
                    let value = loc.manager.get_text_value(&key);
                    value.unwrap_or(key)
                }
                None => String::new(),
            }
        };
        // Plan 72, 10a.7 follow-up item 3f: the host's visual state (kind 0x8B; vanilla's start values before the first one) and the
        // global time (the snapshot's `Main.GlobalTimeWrappedHourly`). The disco and the global time feed the world's draw
        // environment (`env.anim`, read by the tile light and the sky, and the hair body), the popups and the windows.
        let visual_host = sim.as_ref().and_then(|s| s.visual()).copied().unwrap_or(trs_client::host_link::HostVisual::START);
        let global_time = snap_now.map_or(0.0, |s| s.world.global_time_wrapped_hourly);
        if let Some(v) = world.as_mut() {
            v.env.anim.disco = visual_host.disco.map(i32::from);
            v.env.anim.global_time_wrapped_hourly = global_time;
            // The tile glows' pulses, and the clock and hour the tile light reads (the snapshot's).
            v.env.anim.demon_torch = visual_host.demon_torch;
            v.env.anim.martian_light = visual_host.martian_light;
            if let Some(w) = snap_now.map(|s| &s.world) {
                v.env.anim.time_for_visual_effects = w.time_for_visual_effects;
                v.env.anim.day_time = w.day_time != 0;
                v.env.anim.time = w.time;
                v.env.anim.raining = w.raining != 0;
            }
            (v.env.anim.moon_phase, v.env.anim.blood_moon, v.env.anim.cloud_alpha) = (v.sky.moon_phase, v.sky.blood_moon, v.sky.cloud_alpha);
            if let Some(l) = sim.as_ref().and_then(|s| s.looks()) {
                (v.env.anim.sight, v.env.anim.dials_ready) = (l.sight, l.dials_ready);
                v.env.contents.clone_from(&l.furniture.items);
                v.env.lava_opacity = l.lava_opacity;
            }
            // `Main.mouseTextColor` (the client's own pulse, stepped per sim tick by `HudState::tick`).
            v.env.anim.mouse_text_color = hud.mouse_text.color;
        }
        let visual_values = trs_client::item_popup_feed::VisualValues { disco: visual_host.disco, master_color: visual_host.master_color, global_time_hourly: global_time };
        // Plan 72, 10a.7 follow-up item 1: the host's achievement completions (popup records of type 4) join the cards once per host
        // tick, and the cards' time steps on the same tick (vanilla's tracker Update runs once per update).
        for ev in sim.as_ref().map_or(&[][..], |s| s.events()) {
            achievement_popups.update();
            if let Some(feed) = &ev.popups {
                for rec in &feed.records {
                    if let trs_client::host_link::HostPopupRecord::Achievement { name, title, icon_index } = rec {
                        achievement_popups.add_achievement(name, title, *icon_index);
                        // Its sound is among those the game asked for.
                    }
                }
            }
        }
        // Plan 72, 10a.8a (TRS_MENU=1): while the title menu runs, its frame replaces the world frame (vanilla's DrawMenu branch of
        // DoDraw). The menu's draws go through the UI bridge; a Play ends the menu and the world frame runs from the next frame.
        if menu_on && menu.running() {
            let loc = loader.as_ref().and_then(|l| l.localization.as_ref());
            ui_bridge.begin_frame(&mut content, &mut renderer);
            let fonts = ui_bridge.fonts();
            let mouse = trs_ui::menu_tail_a::TailMouse {
                x: hud_screen.mouse[0] as i32,
                y: hud_screen.mouse[1] as i32,
                left: hud_screen.mouse_left,
                left_release: hud_screen.mouse_left_release,
                right: hud_screen.mouse_right,
                right_release: hud_screen.mouse_right_release,
            };
            let lists_now = sim.as_ref().and_then(|s| s.menu_lists());
            // Text boxes (decision 127): this frame's committed text and key presses (edges), read before the tick's outs open one.
            let mut typed = String::new();
            let mut keys: Vec<u32> = Vec::new();
            let mut wheel = 0.0;
            for e in &events {
                match e {
                    Event::Text { utf8 } if !no_text => typed.push_str(utf8),
                    Event::MouseWheel { dy, .. } => wheel += dy * 120.0,
                    Event::Key { keycode, pressed: true, repeat: false, .. } => keys.push(*keycode),
                    // Held, it goes on taking letters away.
                    Event::Key { keycode: 8, pressed: true, .. } if menu.mods.writes() || menu.controls.writes() => keys.push(8),
                    _ => {}
                }
            }
            trs_client::wheel::set_fine(wheel);
            if std::mem::take(&mut key_was_captured) {
                keys.clear();
            }
            if let (true, Some(loc)) = (stored_achievements.as_ref().is_some_and(|t| t.is_finished()), loader.as_ref().and_then(|l| l.localization.as_ref())) {
                match stored_achievements.take().map(|t| t.join()) {
                    Some(Ok(all)) => {
                        trs_client::debug_eprintln!("[menu] {} achievements from the save folder", all.len());
                        ach_feed.take_stored(all);
                        menu.achievements_list = ach_feed.list(&|k| loc.manager.get_text_value(k).ok().unwrap_or_default());
                    }
                    _ => eprintln!("[client] the achievements of the save folder could not be read"),
                }
            }
            menu.feed_text(&typed, &keys);
            if let Some(s) = &mut menu_scene {
                let at = trs_present::bg_sky::MenuMouse { x: mouse.x, y: mouse.y, left: mouse.left };
                s.advance((dw, dh), at, menu.making.is_some(), menu.state.menu_mode == 0, grab_mode);
                s.tell(&mut menu_facts);
            }
            if menu.creation.is_some() || menu.world_creation.is_some() || menu.world_select.is_some() {
                menu.clipboard = platform.clipboard_text();
            }
            if std::mem::take(&mut menu.mods.want_folder) {
                platform.pick_folder();
            }
            if let Some(p) = platform.picked() {
                menu.tmods_from(p);
            }
            let settings_before = options.settings().clone();
            menu.settings = settings_before.clone();
            if menu_facts.display_modes.is_empty() {
                menu_facts.display_modes = platform.display_sizes().iter().map(|&(w, h)| (w as i32, h as i32)).collect();
                options.display_modes = menu_facts.display_modes.iter().map(|&(w, h)| [w, h]).collect();
            }
            menu_facts.window = window_seen;
            menu_facts.full_screen = platform.mode() == trs_platform::WindowMode::Fullscreen;
            let frame = menu.tick_shown(menu_fade > 0, loc, ui_bridge.assets(), fonts.as_deref(), [hud_screen.width, hud_screen.height], &menu_facts, mouse, lists_now);
            if menu.settings != settings_before {
                options.set_settings(menu.settings.clone());
            }
            options_fullscreen |= std::mem::take(&mut menu.fullscreen_requested);
            resolution = menu.resolution_requested.take().or(resolution);
            // Plan 72, 10a.10: the volume settings the menu wrote this frame go to the audio driver.
            if std::mem::take(&mut menu.volumes_changed) {
                let mut s = options.settings().clone();
                (s.sound_volume, s.ambient_volume, s.music_volume) = (menu.volumes.sound, menu.volumes.ambient, menu.volumes.music);
                options.set_settings(s);
                if let Some(a) = audio.as_mut() {
                    a.set_volumes(menu.volumes);
                }
            }
            menu_draws_seen += 1;
            if let Some(a) = &mut audio {
                a.queue_fx(menu.take_fx());
            }
            if let Some(t) = menu.take_clipboard_write() {
                if let Err(e) = platform.set_clipboard_text(&t) {
                    trs_client::debug_eprintln!("[menu] clipboard: {e:?}");
                }
            }
            if menu.text_input_wanted() != menu_text_input_on {
                menu_text_input_on = menu.text_input_wanted();
                if menu_text_input_on {
                    platform.start_text_input();
                } else {
                    platform.stop_text_input();
                }
            }
            block_mouse.menu_frame();
            // The scenes of the credits, and the names behind them.
            let (mut stage, mut stage_passed) = (Vec::new(), Vec::new());
            if let Some(st) = credits_stage.as_mut().filter(|_| menu.credits.is_seen()) {
                let wait = std::env::var_os("TRS_CREDITS_AT").is_some();
                st.prepare(&menu.credits, menu.last_character.as_deref(), wait, &mut content, &mut renderer);
                if let Err(e) = menu.draw_names_behind(&mut ui_batch, fonts.as_deref(), st.names_behind(&menu.credits)) {
                    trs_client::debug_eprintln!("[menu] credits: {e:?}");
                }
                stage = ui_bridge.finish(&mut ui_batch, &mut content, &mut renderer);
                let sky = menu_scene.as_ref().map(|s| s.sky()).unwrap_or_default();
                let view = trs_client::credits_stage::View { size: [dw as f32, dh as f32], day_time: sky.day_time, moon_phase: sky.moon_phase, ticks: menu.frames };
                let name_of = |npc: i32| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|l| l.lang.npc_name(&l.manager, npc).value(&l.manager.globals).ok()).unwrap_or_default();
                stage_passed = st.draw(&menu.credits, &view, &name_of, &mut content, &renderer, &|id| renderer.texture_size(id), &mut stage);
            }
            if let Some(f) = &mut menu_figures {
                f.prepare(&mut content, &mut renderer, VulkanRenderer::texture_size);
                if menu.waits_for_figures() && f.are_there(&menu.lists.players, &content) {
                    menu.figures_are_there();
                }
                menu.show_figures(f);
            }
            if let Err(e) = menu.draw(&mut ui_batch, ui_bridge.assets(), fonts.as_deref(), &frame, &mut menu_report) {
                trs_client::debug_eprintln!("[menu] draw: {e:?}");
            }
            // `DrawMenu`'s last draws: the pointer (not while the sun or the moon is dragged).
            if ui_bridge.ready() {
                if let Err(e) = trs_client::hud::draw_menu_cursor(&hud, &mut ui_batch, ui_bridge.assets(), &hud_screen, menu_facts.grabbing_sun_or_moon) {
                    trs_client::debug_eprintln!("[menu] cursor: {e:?}");
                }
            }
            if menu_fade > 0 {
                menu_fade_of = menu_fade_of.max(menu_fade);
                menu_fade -= 1;
                if let Some(t) = ui_bridge.assets().find("Images/fade-out") {
                    let a = (menu_fade as f32 / menu_fade_of as f32 * 255.0) as u8;
                    let drawn = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None).and_then(|_| {
                        let r = ui_batch.draw_rect(t.id, t.size, None, [-5, -5, dw as i32 + 10, dh as i32 + 10], [a; 4]);
                        ui_batch.end().and(r)
                    });
                    if let Err(e) = drawn {
                        trs_client::debug_eprintln!("[menu] fade: {e:?}");
                    }
                }
            }
            if let (true, Some(fonts)) = (options.settings().show_fps, ui_bridge.fonts()) {
                if let Err(e) = fps.draw(&mut ui_batch, &fonts, &hud_screen, true) {
                    trs_client::debug_eprintln!("[menu] fps: {e:?}");
                }
            }
            let mut clouds = Vec::new();
            sprites.clear();
            if let Some(s) = &mut menu_scene {
                clouds = s.draw(&mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
            }
            stage_passed.iter_mut().for_each(|q| q.shift(sprites.len()));
            sprites.extend(stage);
            sprites.extend(ui_bridge.finish(&mut ui_batch, &mut content, &mut renderer).into_iter().map(|s| trs_client::menu_client::scaled(s, ui_scale)));
            let clouds: Vec<_> = clouds.iter().map(|c| c.draw()).chain(stage_passed.iter().map(|q| q.draw())).collect();
            renderer.set_view_flip(false);
            renderer.render(&trs_render::Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &clouds, screen: &[] })?;
            if let Some(s) = menu_scene.as_ref().filter(|_| grabs.first().is_some_and(|g| g.0 <= loop_frame)) {
                eprintln!("[menu scene] {}", s.report());
            }
            grab_hook!('main, (dw, dh), world);
            if !menu.running() {
                eprintln!("[menu] end: {:?} after {} frames; mode {}", menu.outcome, menu.frames, trs_client::menu_client::mode_label(&menu.state));
            }
            if let Some(size) = resolution.take() {
                (menu.state.pending_display.width, menu.state.pending_display.height) = (size[0], size[1]);
                (resolution_asked, window_tell) = (Some(Instant::now()), Some(Instant::now()));
                fullscreen_toggled |= platform.mode() == trs_platform::WindowMode::Fullscreen;
                set_resolution(&mut platform, size);
            }
            // Here too: the rest of the loop is not reached in the menu.
            if std::mem::take(&mut options_fullscreen) {
                (fullscreen_toggled, window_tell) = (true, Some(Instant::now()));
                toggle_fullscreen(&mut platform);
            }
            if std::mem::take(&mut menu.save_settings_requested) {
                if let Some(f) = &mut settings_file {
                    if let Some(n) = menu.language_requested.take() {
                        f.set_language(trs_lang::culture_from_legacy_id(n));
                    }
                    let window = Some(window_save(&platform, mode_from_config || fullscreen_toggled, initial_window, config_window));
                    let ok = f.save(options.settings(), window);
                    let profiles_ok = menu.controls.save_profile_file(ok);
                    eprintln!("[client] settings saved from the title menu: {ok} (controls profile file: {profiles_ok})");
                }
            }
            // Save and Quit: the map, the character and the world are saved, and the host ends when they are written. A new one stands behind the
            // menu (it has the lists and does the menu's file actions), without the character.
            if std::mem::take(&mut leave_world) {
                in_world = false;
                if let (Some(mc), Some(f)) = (&map_client, &mut map_save) {
                    f.save(&mc.store);
                }
                let old = sim.take().filter(|_| !crashed);
                let done = Arc::new(AtomicBool::new(false));
                saving = Some(done.clone()).filter(|_| !crashed);
                if let (Some(v), Some(b)) = (&world, bg.take()) {
                    menu_scene = Some(trs_client::menu_scene::MenuScene::after_world(v, b, menu_seed));
                }
                (world, tile_feed, effects, map_client) = (None, None, None, None);
                // After a crash the menu turns to the games without mods (below), with a host of its own.
                if !std::mem::take(&mut crashed) {
                    opening = Some((open_host(link_port, menu_world.clone(), old, None, online.take(), Some(done), menu.mods.modded), None));
                }
            }
            if saving.as_ref().is_some_and(|s| s.load(std::sync::atomic::Ordering::SeqCst)) {
                saving = None;
                if menu.opening.is_some() {
                    menu.saved();
                }
            }
            // Plan 72, 10a.12: the menu's file actions go to the host (favourite, rename, delete). The character comes with the world (below).
            menu.host_actions.retain(|a| !matches!(a, trs_client::profile_actions::ProfileAction::SelectCharacter(_)));
            if let Some(s) = &mut sim {
                for a in menu.host_actions.drain(..) {
                    s.queue_profile(a);
                }
            } else if opening.is_none() {
                menu.host_actions.clear();
            }
            // Plan 82, 14e-1: the menu turns to the games with mods, or back: the host behind it is started with their saves, and what the window has of
            // mods is read anew.
            if menu.take_side_changed() {
                let (saves, before) = (menu.saves_now().unwrap_or_default(), reading.take());
                // Its lists are not those of this side.
                other_side = sim.take().or(other_side);
                reading = Some(std::thread::spawn(move || {
                    drop(before.map(|t| t.join()));
                    trs_client::mod_items::replace(&saves.to_string_lossy());
                }));
            }
            if let Some(t) = reading.take_if(|t| t.is_finished()) {
                let _ = t.join();
                menu.mods_are_read();
                let saves = menu.saves_now().unwrap_or_default();
                if let Some(l) = &mut loader {
                    l.read_texts();
                }
                (mod_names, hud_labels_tried) = (0, false);
                bestiary_pictures = Some(trs_client::bestiary_pictures::BestiaryPictures::new(saves.clone()));
                menu_figures = Some(trs_client::menu_figures::Figures::new(&saves));
                (items, furniture, wof, player_fx) = Default::default();
                // One that is starting already is for the other side.
                let (old, before) = (other_side.take(), opening.take().map(|(t, _)| t));
                opening = Some((open_host(link_port, menu_world.clone(), old, before, online.take(), None, menu.mods.modded), None));
            }
            // Plan 76, 13-5: the network pages. Joining runs on a thread like opening a world; giving up ends it (below, with its result).
            match menu.net.order.take() {
                None => {}
                Some(NetOrder::Cancel) => {
                    if let Some(o) = &online {
                        o.canceled.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                }
                Some(order) => {
                    if let Some(o) = &online {
                        o.canceled.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                    let (old, starting, before) = (sim.take(), opening.take().map(|(t, _)| t), online.take());
                    (world, tile_feed, effects) = (None, None, None);
                    eprintln!("[client] the host joins {}", match &order {
                        NetOrder::Join { address, .. } => address.as_str(),
                        _ => "the own server",
                    });
                    let o = Arc::new(Online::default());
                    menu.net.status = Some(menu.state.status_text.clone());
                    opening = Some((open_join(link_port, order, menu.selected_character().unwrap_or_default(), menu.mods.modded, old, starting, before, o.clone()), Some(String::new())));
                    online = Some(o);
                }
            }
            if let Some(t) = online.as_ref().and_then(|o| o.take_status()).filter(|_| menu.net.status.is_some()) {
                menu.net.status = Some(t);
            }
            // Plan 74, 15-9b: Play. The host behind the menu ends and a new one opens the picked world from its file, on a thread while the menu
            // shows the status text; then everything that belongs to a world starts anew.
            if let Some(path) = menu.wait_for_world() {
                let (old, before) = (sim.take(), opening.take().map(|(t, _)| t));
                (world, tile_feed, effects) = (None, None, None);
                eprintln!("[client] the host opens {path}");
                opening = Some((open_host(link_port, path.clone(), old, before, online.take(), None, menu.mods.modded), Some(path)));
            }
            if opening.as_ref().is_some_and(|(t, p)| t.is_finished() && p.is_none()) {
                let (thread, _) = opening.take().expect("just seen");
                match thread.join().unwrap_or_else(|_| Err("the thread ended".into())) {
                    Ok(link) => {
                        let mut s = SimLink::paced(link, if pace_probe.is_some() { 0 } else { frame::link_fps_from_env() });
                        s.set_smooth(smooth && tick_clock);
                        sim = Some(s);
                    }
                    Err(e) if menu.mods.modded => menu.mods_ended("The game with mods did not start.", &e),
                    Err(e) => eprintln!("[client] no host behind the menu: {e}"),
                }
            }
            let mut arrived = None;
            if opening.as_ref().is_some_and(|(t, _)| t.is_finished()) {
                let (thread, path) = opening.take().map(|(t, p)| (t, p.unwrap_or_default())).expect("just seen");
                // Who joins has brought the character along.
                let who = menu.selected_character();
                let character = who.clone().filter(|_| online.is_none());
                let opened = thread.join().unwrap_or_else(|_| Err("the thread ended".into())).and_then(|link| {
                    let mut s = SimLink::paced(link, if pace_probe.is_some() { 0 } else { frame::link_fps_from_env() });
                    s.set_smooth(smooth && tick_clock);
                    if let Some(id) = &character {
                        s.queue_profile(trs_client::profile_actions::ProfileAction::SelectCharacter(id.clone()));
                    }
                    open_live_view(&mut s, Some((dw, dh))).map(|(v, feed)| (s, v, feed)).map_err(|e| e.to_string())
                });
                match opened {
                    Ok((sim, view, feed)) => {
                        let mut bg = Background::from_env();
                        if let Some(b) = bg.as_mut() {
                            b.lock_step = true;
                            b.set_world(&view.world);
                            if let Some(snap) = sim.snapshot() {
                                b.feed_snapshot(snap, 0);
                            }
                        }
                        ui_bridge.assets().get(&trs_ui::minimap_frame::frame_asset("Default"));
                        let mut npcs = Npcs::from_env();
                        if let (Some(n), Some(snap)) = (&mut npcs, sim.snapshot()) {
                            n.feed_snapshot(snap);
                        }
                        arriving = Some(Arriving { sim, view, feed, bg, npcs, path, who, since: Instant::now(), calm: 0 });
                    }
                    Err(e) => arrived = Some((path, who, Err(e))),
                }
            }
            if let Some(a) = &mut arriving {
                let ready = a.view.sheets_ready((dw, dh), &mut content, &renderer, &mut sprites);
                if let Some(b) = &mut a.bg {
                    b.advance(&a.view, (dw, dh), Duration::from_secs_f64(1.0 / 60.0));
                    b.draw(a.view.zoom, &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
                    b.take_misc();
                    sprites.clear();
                }
                if let Some(n) = &mut a.npcs {
                    n.prepare(&mut content, &renderer, &|id| renderer.texture_size(id));
                    n.prepare_misc(&mut content, &mut renderer);
                }
                a.calm = if ready && content.loading_done(&renderer) { a.calm + 1 } else { 0 };
                let canceled = online.as_ref().is_some_and(|o| o.canceled.load(std::sync::atomic::Ordering::SeqCst));
                if canceled || a.calm > 4 || a.since.elapsed() > ARRIVING_MOST {
                    trs_client::debug_eprintln!("[client] the first view was ready after {:?}, {} sheets missing", a.since.elapsed(), a.view.waiting);
                    arrived = arriving.take().map(|a| {
                        (bg, npcs) = (a.bg, a.npcs);
                        (a.path, a.who, Ok((a.sim, a.view, a.feed)))
                    });
                }
            }
            if let Some((path, who, opened)) = arrived {
                let opened: Result<_, String> = match &online {
                    Some(o) if o.canceled.load(std::sync::atomic::Ordering::SeqCst) => opened.and_then(|_| Err("canceled".into())),
                    _ => opened,
                };
                match (&opened, &online) {
                    (Err(e), Some(o)) => {
                        if !o.canceled.load(std::sync::atomic::Ordering::SeqCst) {
                            match o.take_end().unwrap_or(JoinEnd::Because(e.clone())) {
                                // Which mods do not fit is a list.
                                JoinEnd::Because(why) if menu.mods.modded && why.contains('\n') => menu.mods_ended("You cannot join this server.", &why),
                                JoinEnd::Because(why) => menu.connection_ended(JoinEnd::Because(why.replace('\n', "  "))),
                                end => menu.connection_ended(end),
                            }
                        }
                    }
                    (Err(e), None) if menu.mods.modded => menu.mods_ended("The world did not open.", e),
                    _ => {
                        menu.net.status = None;
                        menu.world_opened(opened.is_ok());
                    }
                }
                match opened {
                    Err(e) => {
                        eprintln!("[client] {path} did not open: {e}");
                        opening = Some((open_host(link_port, menu_world.clone(), None, None, online.take(), None, menu.mods.modded), None));
                    }
                    Ok((mut s, v, feed)) => {
                        s.say_again();
                        effects = Effects::from_env().map(|mut fx| {
                            fx.load_world(&v.world, Some(&feed));
                            fx
                        });
                        let mut mc = trs_client::map_client::MapClient::new(v.world.width, v.world.height);
                        if let Some(l) = loader.as_ref().and_then(|l| l.localization.as_ref()) {
                            mc.portal_texts = ["GameUI.PotionOfReturnHomePortal", "GameUI.PotionOfReturnExitPortal"].map(|k| l.manager.get_text_value(k).unwrap_or_default());
                        }
                        mc.death_format = loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|l| l.manager.get_text_value("Game.PlayerDeathTime").ok()).unwrap_or_default();
                        mc.net_mode = online.is_some() as i32;
                        // The world of a server has no file here: what it is called came with the news that the join is done.
                        let info = match &online {
                            Some(o) => o.world.lock().unwrap().take(),
                            None => std::fs::read(&path).ok().and_then(|f| trs_world::wld::read_info(&f).ok()),
                        };
                        if let (Some(o), Some(w), Some(file)) = (&online, &info, &servers_file) {
                            let (ip, port) = trs_client::online::place(&o.address.lock().unwrap());
                            trs_client::online::add_recent(&mut menu.net.recent, trs_ui::menu_modes_h::RecentServer { name: w.name.clone(), ip, port }, file);
                        }
                        map_save = info.zip(who).and_then(|(w, c)| trs_client::map_save::MapSave::new(std::path::Path::new(&c), &w));
                        if let Some(f) = &mut map_save {
                            f.load(&mut mc.store, &v.world);
                        }
                        (map_client, in_world, autosave_last) = (Some(mc), true, Instant::now());
                        (sim, world, tile_feed) = (Some(s), Some(v), Some(feed));
                        (projs, players) = (Projs::from_env(), PlayerLayer::from_env());
                        entity_lights = trs_client::lights::EntityLights::from_env();
                        scene_driver = trs_client::audio_scene::SceneDriver::new();
                        lightning_state = trs_client::lightning::Lightning::new();
                        cam_moves = Default::default();
                        (reveal_ready_frames, scene_last_pos, black_fade_in, dead_at) = (0, None, 0, None);
                        hover_state = Default::default();
                        bestiary = Default::default();
                        creative = Default::default();
                        emote = Default::default();
                        inventory = Default::default();
                        (mouse_hover, hover_item, hover_notes) = (None, None, None);
                        (item_popups, combat_texts) = (Default::default(), Default::default());
                        achievement_popups = trs_ui::in_game_popups::InGameNotifications::new();
                        (hair_client, dresser_client) = (Default::default(), Default::default());
                        hud = trs_client::hud::HudState::new();
                        inv_state = trs_client::inventory_layer::InventoryState::new();
                        inv_route = trs_client::route_live::LiveRoute::new();
                        chat = trs_client::chat_frame::ChatFrame::new();
                        (town_client, town_tick, interact_cache) = (Default::default(), None, Default::default());
                        client_actions.clear();
                        told_settings = None;
                        (hotbar_prev_key, hotbar_sent, last_aim, csv_prev_tick) = (None, None, Default::default(), None);
                        autosave_last = Instant::now();
                    }
                }
            }
            last_frame = Some(Instant::now());
            limiter.wait();
            if menu.outcome == Some(trs_client::menu_client::MenuOutcome::Quit) {
                break 'main;
            }
            continue;
        }
        // Plan 72, 10a.7 item 2 (popups): the host's PopupText.NewText calls of the tick are replayed once per host tick (then
        // UpdateItemText), and DrawItemTextPopups runs every frame. Vanilla calls it in DoDraw (pristine Main.cs 63776), after the
        // world and the combat text and right before `DrawInterface` (63806), where the layers and the cursor are drawn. This is the
        // first item of `ui_batch`, so every interface layer draws after it, as in vanilla. The black fade (BlackFadeIn, 63790)
        // is the last world draw (see there), so unlike vanilla it does not cover the popups.
        stages.lap("ui inputs");
        if let (true, Some(fonts)) = (ui_bridge.ready(), ui_bridge.fonts()) {
            // `Main.screenPosition`: `hud_screen.camera` is already the floored top left of the view (`Effects::screen`); the popups and the
            // combat text subtract it (this line took it for the centre and subtracted half the view again: both drew off the screen).
            let origin = hud_screen.camera;
            let bottom_world = world.as_ref().map(|v| f64::from(v.world.height as i32) * 16.0).unwrap_or(0.0);
            let pf = trs_client::item_popup_feed::frame_values(raw_screen.zoom / raw_screen.ui_scale, bottom_world, origin, raw_screen.height as f32, local_grav_dir == -1.0, hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour), &visual_values);
            // `TextureAssets.Extra[98]`: the glow's texture, its size is the origin and the stretch (plan 72, 10a.7 follow-up item 3e).
            let glow = content.texture("Images/Extra_98", &renderer).and_then(|id| renderer.texture_size(id).map(|s| (id, [s.0, s.1])));
            let pf = trs_ui::item_popup::PopupFrame { glow_size: glow.map_or([1.0, 1.0], |(_, s)| [s[0] as f32, s[1] as f32]), ..pf };
            let measure = |s: &str| trs_ui::popup_text::measure_mouse_text(&fonts, s);
            let tick_events = sim.as_ref().map_or(&[][..], |s| s.events());
            for ev in tick_events {
                if let Some(feed) = &ev.popups {
                    trs_client::item_popup_feed::apply_feed(&mut item_popups, feed, &pf, &measure);
                    // The best modifier: the hammer rests for a second, so that the next click does not lose it (`ReforgeItemInReforgeSlot`).
                    let best = trs_ui::item_popup::Context::ItemReforgeBest as i32;
                    if feed.records.iter().any(|r| matches!(r, trs_client::host_link::HostPopupRecord::Item { context, .. } if *context == best)) {
                        inv_state.reforge.cooldown = 60;
                    }
                }
                item_popups.update_item_text(&pf, &measure);
            // `EmitFancyFlashDust` (the tick's requests): the fire dust on the effects' dust pool, when the view has its light.
            for f in item_popups.take_flash() {
                if let (Some(v), Some(fx)) = (world.as_ref(), effects.as_mut()) {
                    if let Some(mut sink) = fx.body_dust(v, (dw, dh)) {
                        trs_client::popup_flash::emit(&mut sink, &mut flash_rng, &f);
                    }
                }
            }
            }
            // Plan 76, 13-6: what the players say, over their heads (Main.cs 63704), and the pings that have come.
            if let (Some(said), Some(snap)) = (sim.as_ref().and_then(|s| s.others()).map(|o| &o.said).filter(|s| !s.is_empty()), snap_now) {
                let input = trs_ui::textdraw::TextInput { pulse: hotbar_frame.as_ref().map_or(255, |h| h.frame.mouse_text_colour), mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], glyph_time: snap.world.global_time_wrapped_hourly as f32 };
                if let Err(e) = trs_client::online::draw_bubbles(&mut ui_batch, &fonts, &input, snap, said, &raw_screen, local_grav_dir) {
                    trs_client::debug_eprintln!("[client] chat bubbles: {e:?}");
                }
            }
            if let (Some(mc), Some(snap)) = (map_client.as_mut(), snap_now) {
                for at in tick_events.iter().flat_map(|e| &e.pings) {
                    mc.ping.add(*at, snap.world.global_time_wrapped_hourly as f64);
                }
            }
            // Plan 72, visual follow-up item 13: the combat text. The host's `CombatText.NewText` calls of the tick are replayed once per
            // host tick (then `UpdateCombatText`), and the draw loop (Main.cs 63694) runs every frame before the popups.
            let ct_measure = |s: &str, crit: bool| -> [f32; 2] {
                let units: Vec<u16> = s.encode_utf16().collect();
                trs_ui::textdraw::measure(&fonts, if crit { trs_ui::textdraw::FontId::CombatText1 } else { trs_ui::textdraw::FontId::CombatText0 }, &units)
            };
            for ev in tick_events {
                combat_texts.update();
                if let Some(feed) = &ev.hits {
                    for t in &feed.text {
                        combat_texts.new_text(t.rect, t.color, &t.text, t.dramatic, t.dot, &ct_measure, local_grav_dir == -1.0, &mut combat_rng);
                        hit_counts[2] += 1;
                    }
                    if let Some(fx) = effects.as_mut() {
                        let (d, g) = fx.apply_hits(feed);
                        hit_counts[0] += d as u64;
                        hit_counts[1] += g as u64;
                    }
                }
            }
            // The world-space text batch (vanilla: `Begin(... LinearClamp ... GameViewMatrix.ZoomMatrix)`, Main.cs 63696): the positions and
            // scales here are already multiplied by the zoom. (Before this, the popups drew with no batch open and failed with NoBatch.)
            if let Err(e) = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, None) {
                trs_client::debug_eprintln!("[client] text batch: {e:?}");
            }
            for d in combat_texts.draws(origin, raw_screen.height as f32, local_grav_dir == -1.0, &ct_measure) {
                let units: Vec<u16> = d.text.encode_utf16().collect();
                let id = if d.font == 1 { trs_ui::textdraw::FontId::CombatText1 } else { trs_ui::textdraw::FontId::CombatText0 };
                let zoom = hud_screen.zoom;
                if let Err(e) = trs_ui::textdraw::draw_string_rotated(&mut ui_batch, &fonts, id, &units, [d.position[0] * zoom, d.position[1] * zoom], d.color, d.rotation, d.origin, [d.scale * zoom, d.scale * zoom]) {
                    trs_client::debug_eprintln!("[client] combat text: {e:?}");
                }
            }
            let draws = item_popups.draw(&pf, &measure);
            if let Err(e) = trs_client::item_popup_feed::draw_popups(&mut ui_batch, &fonts, &draws, glow) {
                trs_client::debug_eprintln!("[client] popup text: {e:?}");
            }
            if let Err(e) = mod_show.world_texts(&mut ui_batch, &fonts, &raw_screen) {
                trs_client::debug_eprintln!("[client] texts of mods: {e:?}");
            }
            if let Err(e) = ui_batch.end() {
                trs_client::debug_eprintln!("[client] text batch end: {e:?}");
            }
        }
        // Layer draws: a wired layer waits (draws nothing) until the UI bridge is ready; the bridge runs while any layer is wired.
        let bridge_on = ui_bridge_on || layers.wired_count() > 0;
        if bridge_on {
            ui_bridge.begin_frame(&mut content, &mut renderer);
        }
        // Plan 72, 10a.9b: the bestiary's search box takes this frame's committed text and key presses (decision 127).
        if bestiary.is_open() || creative.text_input_wanted() || inv_state.crafting_window.text_input_wanted() {
            let mut b_typed = String::new();
            let mut b_keys: Vec<u32> = Vec::new();
            for e in &events {
                match e {
                    Event::Text { utf8 } => b_typed.push_str(utf8),
                    Event::Key { keycode, pressed: true, repeat: false, .. } => b_keys.push(*keycode),
                    _ => {}
                }
            }
            bestiary.feed_text(&b_typed, &b_keys);
            creative.feed_text(&b_typed, &b_keys);
            inv_state.crafting_window.feed_text(&b_typed, &b_keys);
        }
        // After the text of this frame, for the key itself is no part of what is searched for.
        if keyboard_mode.finds() && inv_state.crafting_visible {
            inv_state.crafting_window.find();
        }
        // Plan 72, 10a.9f: the English `Lang.menu` and `Lang.inter` tables of the options window, read once the loader has them.
        if !options.has_tables() {
            if let Some(loc) = loader.as_ref().and_then(|l| l.localization.as_ref()) {
                options.set_tables(loc.legacy_values("menu").unwrap_or_default(), loc.legacy_values("inter").unwrap_or_default());
            }
        }
        let window_full = platform.mode() == trs_platform::WindowMode::Fullscreen;
        let dead_now = snap_now.and_then(|s| s.players.iter().find(|p| p.index == 0)).map_or(false, |p| p.dead != 0);
        // Plan 72, 10a.9 item 1: the map's pieces go to the renderer (added once, then the dirty ones in place) and register in the UI
        // set, so the minimap's sprites find them (`UiBridge::register_external`).
        if let Some(mc) = map_client.as_mut() {
            match mc.store.upload(&mut renderer) {
                Ok(added) => {
                    for (name, size, id) in added {
                        ui_bridge.register_external(&name, size, id);
                    }
                }
                Err(e) => trs_client::debug_eprintln!("[client] map pieces: {e:?}"),
            }
        }
        // `MouseOversClear` (Main.cs 17223): the mouse text cache and this frame's hover name start empty.
        mouse_text.frame_start();
        mouse_hover = None;
        hover_item = None;
        hover_notes = None;
        recipe_missing = None;
        buff_hover_type = -1;
        if !hud_screen.mouse_right {
            npc_chat_release = true;
        }
        if let Some(s) = snap_now {
            inv_state.follow_chest(s.ui.chest);
            for news in sim.as_ref().map_or(&[][..], |s| s.events()).iter().filter_map(|e| e.station.as_ref()) {
                let sound = match news {
                    trs_client::station::StationNews::OutOfReach => inv_state.leave_station(),
                    trs_client::station::StationNews::Used(at) => {
                        let lang = loader.as_ref().and_then(|l| l.localization.as_ref());
                        let name = trs_client::crafting_frame::station_name(at.tile, at.style);
                        let title = lang.and_then(|l| l.manager.get_text_value_args("CombineFormat.Crafting", &[trs_lang::format::Arg::Str(name)]).ok()).unwrap_or_default();
                        let (sound, shuts) = inv_state.use_station(at.clone(), title, options.settings().classic_crafting_grid);
                        creative.close();
                        if shuts {
                            inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_CRAFTING_WINDOW, reserved: 0, ints: [1, 0, 0] });
                        }
                        sound
                    }
                };
                if let (Some(a), Some(n)) = (audio.as_mut(), sound) {
                    a.queue_fx([trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(n))]);
                }
            }
        }
        // `Main.teamCooldown`.
        // `CoinSlot.UpdateSlotAnims`: vanilla's step a frame, at its 60 frames.
        (0..frame_ticks.min(60)).for_each(|_| {
            inv_state.crafting_glow.update();
            inv_state.coin.update_slot_anims();
        });
        inv_state.pvp.team_cooldown = (inv_state.pvp.team_cooldown - frame_ticks as i32).max(0);
        // `Main.reforgeCooldown`.
        inv_state.reforge.cooldown = (inv_state.reforge.cooldown - frame_ticks as i32).max(0);
        let full_map = map_client.as_ref().is_some_and(|m| m.view.fullscreen);
        // `DrawInterface_12_IngameFancyUI` returns false: with a page open only the bars, the mouse over, its text and the cursor come after it.
        let mut page_covers = false;
        let ui_frame = layers.draw_interface(
            // A layer that failed between its `begin` and `end` leaves the batch open; the next layer starts clean (every later layer
            // used to fail with `AlreadyOpen` after the first such failure).
            &mut |layer: &trs_ui::layers::Layer| match {
                ui_batch.abandon_open();
                // With the full map open vanilla draws the map, the frame counter, the chat, the mouse text and the cursor (Main.cs 63523-63530).
                let kept = matches!(layer.name.as_str(), "Vanilla: Map / Minimap" | "Vanilla: Player Chat" | "Vanilla: Mouse Text" | "Vanilla: Cursor" | "Vanilla: Diagnose Net" | "Vanilla: Diagnose Video");
                let beside_page = matches!(layer.name.as_str(), "Vanilla: Resource Bars" | "Vanilla: Mouse Over" | "Vanilla: Mouse Text" | "Vanilla: Cursor");
                // What the mods draw lies over vanilla's interface and under the texts at the pointer.
                if let (true, false, Some(fonts)) = (layer.name == "Vanilla: Mouse Text" && ui_bridge.ready() && in_world, full_map || page_covers, ui_bridge.fonts()) {
                    client_actions.extend(mod_show.view(&raw_screen, hud_screen.ui_scale, input.as_ref().is_some_and(|h| h.last_words().1 & terraria_rs::sim::input::REQ_SHIFT_HELD != 0), hover_item.as_ref(), Some(&fonts)));
                    let frame = hotbar_frame.as_ref().map_or_else(trs_client::hud::no_slot_frame, |h| h.frame.clone());
                    let input = trs_ui::textdraw::TextInput { pulse: hotbar_frame.as_ref().map_or(255, |h| h.frame.mouse_text_colour), mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], ..Default::default() };
                    let slots = trs_client::mod_show::Slots { frame: &frame, input: &input };
                    if let Some((t, kind, stack)) = mod_show.hint().cloned() {
                        (mouse_hover, hover_item) = (Some((t.clone(), 0)), None);
                        if let (Some(mut rec), Some(loc)) = (trs_client::item_defaults::defaults_for(kind), loader.as_ref().and_then(|l| l.localization.as_ref())) {
                            rec.stack = stack;
                            let base = |ty: i32| loc.lang.item_name(&loc.manager, ty).value(&loc.manager.globals).unwrap_or_default();
                            mouse_hover = trs_client::inventory_layer::item_hover(14, 0, &rec, &base);
                            hover_item = Some(rec);
                            hover_notes = (!t.is_empty()).then_some(t);
                        }
                    }
                    match mod_show.window(&mut ui_batch, ui_bridge.assets(), &fonts, &hud_screen, &slots) {
                        Ok(Some(on)) => {
                            frame_mouse_interface = true;
                            for (down, fresh, right) in [(hud_left, hud_left_release, false), (hud_right, hud_right_release, true)] {
                                if down && fresh && on.1 > 0 {
                                    client_actions.push(trs_client::mod_show::click(on, right));
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(e) => trs_client::debug_eprintln!("[client] what mods show: {e:?}"),
                    }
                    ui_batch.abandon_open();
                }
                if full_map && !kept || page_covers && !beside_page || mod_show.hides(&layer.name) {
                    ""
                } else {
                    layer.name.as_str()
                }
            } {
                "Vanilla: Resource Bars" => {
                    if let (true, Some(l), Some(snap), Some(fonts)) = (ui_bridge.ready(), hud_labels.as_ref(), snap_now, ui_bridge.fonts()) {
                        let bl = l.bar_labels();
                        if let Err(e) = trs_client::hud::draw_resource_bars(trs_client::hud::resource_set_of(&options.settings().resource_set_key), &mut hud, &mut ui_batch, ui_bridge.assets(), &fonts, &bl, snap, &hud_screen) {
                            trs_client::debug_eprintln!("[client] resource bars: {e:?}");
                        }
                        frame_mouse_interface |= std::mem::take(&mut hud.on_buff);
                        if let (Some(slot), Some((p, _))) = (hud.buff_remove.take(), trs_client::hud_inputs::local_player(&snap.players, &snap.entities)) {
                            let kinds = p.buff_type.0;
                            let kind = kinds.get(slot).map_or(0, |k| *k as i32);
                            inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_BUFF_REMOVE, reserved: 0, ints: [kind, 0, 0] });
                        }
                        // The keyboard alone: a letter in the corner of each icon.
                        let letters: Vec<_> = keyboard_mode.hints().iter().filter(|h| matches!(h.1.what, trs_client::keyboard_mode::What::Buff(_))).collect();
                        if !letters.is_empty() && ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                            for (key, thing) in letters {
                                let at = [thing.corner[0] + 26.0, thing.corner[1] + 4.0];
                                if let Err(e) = trs_client::inventory_layer::draw_label(&mut ui_batch, ui_bridge.assets().get("Images/MagicPixel"), &fonts, at, key, [255, 231, 69, 255]) {
                                    trs_client::debug_eprintln!("[client] the letters of the effects: {e:?}");
                                }
                            }
                            let _ = ui_batch.end();
                        }
                        if let Some(numbers) = &hud.bar_text {
                            mouse_text.state.cache.set(Some(numbers), None, 0, 0, trs_ui::mouse_text::Hacked::NONE, true);
                        }
                        // The buff icon under the mouse (`DrawInterface_Resources_Buffs`): `MouseTextHackZoom(name, tooltip, noOverride: true)`.
                        if let (Some(slot), Some((p, _)), Some(loc)) = (hud.buff_hover, trs_client::hud_inputs::local_player(&snap.players, &snap.entities), loader.as_ref().and_then(|l| l.localization.as_ref())) {
                            let bt = p.buff_type.0;
                            let ty = bt.get(slot).copied().unwrap_or(0) as i32;
                            let expert = snap.world.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_EXPERT != 0;
                            if let Some((name, tip, rare)) = trs_client::hud::buff_hover_text(loc, ty, expert, (hover_state.mana_sick_reduction, hover_state.mana_heat.max(0.0))) {
                                mouse_text.state.cache.set(Some(&name), Some(&tip), rare, 0, trs_ui::mouse_text::Hacked::NONE, true);
                                buff_hover_type = ty;
                            }
                        }
                    }
                    true
                }
                "Vanilla: Map / Minimap" => {
                    if let (true, Some(snap), Some(v)) = (ui_bridge.ready(), snap_now, world.as_ref()) {
                        let mc = map_client.get_or_insert_with(|| trs_client::map_client::MapClient::new(v.world.width, v.world.height));
                        // WASD pan the full map, once per host tick.
                        if mc.view.fullscreen && frame_ticks > 0 {
                            let step = 16.0 / mc.view.fullscreen_scale * frame_ticks as f32;
                            for (k, d) in [[0.0, -step], [0.0, step], [-step, 0.0], [step, 0.0]].into_iter().enumerate() {
                                if pan_keys[k] {
                                    mc.view.pan_target = None;
                                    mc.view.fullscreen_pos[0] += d[0];
                                    mc.view.fullscreen_pos[1] += d[1];
                                }
                            }
                        }
                        // Plan 72, 10b-13: the host opened the map (a pylon's right click, the potion): `Player.TryOpeningFullscreenMap`.
                        for f in sim.as_ref().map_or(&[][..], |s| s.events()).iter().filter_map(|e| e.map_open) {
                            mc.view.fullscreen = true;
                            mc.view.pylon_tile = f.pylon_tile;
                            mc.view.pan_target = None;
                            mc.view.reset = f.reset_map;
                            mc.view.fullscreen_scale = f.map_scale;
                            if !f.reset_map {
                                mc.view.fullscreen_pos = f.map_pos;
                            }
                            // `TryOpeningFullscreenMap` has the sound, and the game told it.
                        }
                        let npcs = trs_client::map_client::npc_icons(&snap.ui, &|slot| {
                            let given = sim.as_ref().and_then(|s| s.town()).and_then(|t| t.npcs.iter().find(|n| n.slot == slot)).map(|n| n.name.clone());
                            given.unwrap_or_else(|| snap.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_NPC && e.index == slot as i32).map_or_else(String::new, |e| npc_name_of(terraria_rs::item::modded::npc_of(e))))
                        });
                        let revenge = trs_client::map_client::revenge_icons(&snap.ui);
                        let (home, after_use) = trs_client::map_client::misc_positions(&snap.ui);
                        // Plan 72, 10a.9 leftovers round 4, item 2: the player rows by slot, for the heads.
                        let player_rows = trs_client::map_heads::player_icons(snap);
                        let player_raw_y = trs_client::map_heads::player_raw_y(snap);
                        // Plan 72, 10a.9 item 2: `DrawMap` runs the fullscreen block when the map is open, the style 2 overlay when the
                        // style is 2, else the minimap (Main.cs 56433-57260). The full-map layers take the same inputs as the minimap.
                        if mc.view.fullscreen || mc.map_style == 2 {
                            // The pylon names: `Lang.GetItemNameValue(GetPylonItemTypeFromTileStyle(kind))` (plan 72, 10a.9 item 5).
                            let pylon_names: Vec<String> = match loader.as_ref().and_then(|l| l.localization.as_ref()) {
                                Some(loc) => snap
                                    .ui
                                    .pylons
                                    .iter()
                                    .map(|p| {
                                        let key = loc.lang.item_name(&loc.manager, trs_client::map_client::pylon_item_type(p.kind)).key().to_string();
                                        loc.manager.get_text_value(&key).unwrap_or_default()
                                    })
                                    .collect(),
                                None => Vec::new(),
                            };
                            // Plan 72, 10a.9 follow-up item 5: the background's wall (the player's centre tile) and the chest names of the
                            // map tiles (the default names of the tile: the world tile is read at the hovered cell; custom names are owed).
                            let player_wall = trs_client::hud_inputs::local_player(&snap.players, &snap.entities).and_then(|(p, _)| trs_client::map_client::player_wall(&v.world, &p));
                            let chest_text = |x: i32, y: i32| -> Option<String> {
                                // A named chest (the host's extras, plan 72, 10a.10) whose 2 by 2 cells hold this tile.
                                if let Some(c) = sim.as_ref().and_then(|s| s.extras()).and_then(|e| {
                                    e.chests.iter().find(|c| (0..2).contains(&(x - c.x)) && (0..2).contains(&(y - c.y)))
                                }) {
                                    return Some(c.name.clone());
                                }
                                let lang = chest_lang.as_ref()?;
                                if x < 0 || y < 0 || x as usize >= v.world.width || y as usize >= v.world.height {
                                    return None;
                                }
                                let t = v.world.tile(x, y);
                                v.world.own_at(x, y).and_then(terraria_rs::item::modded::tile).map(|t| t.title).or_else(|| Some(trs_ui::inworld::default_chest_name(trs_ui::inworld::TileRef { tile_type: i32::from(t.tile_type), frame_x: i32::from(t.frame_x) }, lang)))
                            };
                            let full = trs_client::map_client::FullFrameIn {
                                sky_colour: v.sky_color,
                                screen: [raw_screen.width, raw_screen.height],
                                screen_position: raw_screen.camera,
                                mouse: [raw_screen.mouse[0] as f32, raw_screen.mouse[1] as f32],
                                mouse_left: raw_screen.mouse_left,
                                mouse_left_release: raw_screen.mouse_left_release,
                                ui_scale: raw_screen.ui_scale,
                                render_zoom_x: hud_screen.zoom,
                                now: snap.world.global_time_wrapped_hourly as f64,
                                npcs: &npcs,
                                revenge: &revenge,
                                home,
                                after_use,
                                pylons: &snap.ui.pylons,
                                world_surface: snap.world.world_surface,
                                pylon_names: &pylon_names,
                                player_wall,
                                chest_text: &chest_text,
                                players: &player_rows,
                                raw_y: &player_raw_y,
                            };
                            match trs_client::map_client::draw_full_layer(mc, &mut ui_batch, ui_bridge.assets(), &full) {
                                Ok(out) => {
                                    client_actions.extend(out.ping.map(trs_client::online::ping_action));
                                    if let (Some(m), Some(fonts)) = (out.money, ui_bridge.fonts()) {
                                        let matrix = Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale));
                                        if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Point, matrix).is_ok() {
                                            let _ = trs_ui::npc_chat_buttons::draw_money_horizontal(&mut ui_batch, ui_bridge.assets(), &fonts, m.position[0], m.position[1], m.split, visual_host.g_fade, visual_host.disco.map(i32::from));
                                            let _ = ui_batch.end();
                                        }
                                    }
                                    map_sounds.extend(out.sounds.iter().copied());
                                    // Plan 72, 10a.10 (mouse text producer): the full map's tile name is `MouseText(text, 0, 0)` (Main.cs
                                    // 57232-57234), rarity 0, drawn by layer 33 this frame.
                                    if let Some(t) = out.text.clone() {
                                        mouse_hover = Some((t, 0));
                                        hover_item = None;
                                    }
                                    if let Some(rec) = trs_client::senders::pylon_from_out(&out.pylon) {
                                        inv_route.queue.push(rec);
                                    }
                                }
                                Err(e) => trs_client::debug_eprintln!("[client] full map: {e:?}"),
                            }
                            return true;
                        }
                        let frame = trs_client::map_client::MinimapFrameIn {
                            real_screen: [raw_screen.width, raw_screen.height],
                            screen: [hud_screen.width, hud_screen.height],
                            screen_position: hud_screen.camera,
                            mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32],
                            mouse_left: hud_screen.mouse_left,
                            mouse_left_release: hud_screen.mouse_left_release,
                            ticks: ui_ticks,
                            now: snap.world.global_time_wrapped_hourly as f64,
                            ui_scale: hud_screen.ui_scale,
                            max_tiles: [v.world.width as i32, v.world.height as i32],
                            npcs: &npcs,
                            revenge: &revenge,
                            home,
                            after_use,
                            players: &player_rows,
                        };
                        match trs_client::map_client::draw_minimap_layer(mc, &mut ui_batch, ui_bridge.assets(), &frame) {
                            // The pylon click (kind 19) is an out event; the sender queues it like the other map-free outs.
                            Ok(out) => {
                                if let (Some(m), Some(fonts)) = (out.revenge_money, ui_bridge.fonts()) {
                                    let matrix = Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale));
                                    if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Point, matrix).is_ok() {
                                        let _ = trs_ui::npc_chat_buttons::draw_money_horizontal(&mut ui_batch, ui_bridge.assets(), &fonts, m.position[0], m.position[1], m.split, visual_host.g_fade, visual_host.disco.map(i32::from));
                                        let _ = ui_batch.end();
                                    }
                                }
                                if let Some(m) = &out.minimap {
                                    map_sounds.extend(m.sounds.iter().copied());
                                    frame_mouse_interface |= m.mouse_interface;
                                }
                                if let Some(t) = out.text.clone() {
                                    mouse_hover = Some((t, 0));
                                    hover_item = None;
                                }
                                if let Some(rec) = trs_client::senders::pylon_from_out(&out.pylon) {
                                    inv_route.queue.push(rec);
                                }
                            }
                            Err(e) => trs_client::debug_eprintln!("[client] minimap: {e:?}"),
                        }
                    }
                    true
                }
                "Vanilla: Ingame Options" => {
                    // Plan 72, 10a.9f: `DrawInterface_11_IngameOptionsMenu`. While the window is open it draws, and the layer returns
                    // false (the chain stops, as vanilla). Its hooks: the settings button (at the tail of `Draw`), the cursor after the
                    // window (the Cursor layer is later and does not run), the achievements page and the fullscreen toggle (outcomes).
                    let open = options.window_open();
                    options.mods = menu.plays_with_mods();
                    if open {
                        if let (true, Some(fonts)) = (ui_bridge.ready(), ui_bridge.fonts()) {
                            let lookup = |k: &str| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok()).unwrap_or_default();
                            let frame = trs_client::options_client::OptionsFrame {
                                screen: [hud_screen.width, hud_screen.height],
                                mouse: hud_screen.mouse,
                                mouse_left: hud_screen.mouse_left,
                                mouse_left_release: hud_screen.mouse_left_release,
                                dead: dead_now,
                                player_inventory: host_inventory_open,
                                extra_accessory_slots: 0,
                                mh: main_mh,
                                mouse_interface: false,
                                window: [menu.state.pending_display.width, menu.state.pending_display.height],
                                full_screen: window_full,
                                lookup: &lookup,
                                fonts: &fonts,
                                assets: ui_bridge.assets(),
                            };
                            let drawn = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).and_then(|_| {
                                let w = options.draw_window(&mut ui_batch, &frame);
                                ui_batch.end().and(w)
                            });
                            match drawn {
                                Ok(w) => {
                                    if w.cursor {
                                        if let Some(snap) = snap_now {
                                            if let Err(e) = trs_client::hud::draw_cursor_layer(&hud, &mut ui_batch, ui_bridge.assets(), &pointer_screen, snap) {
                                                trs_client::debug_eprintln!("[client] cursor: {e:?}");
                                            }
                                        }
                                    }
                                    if w.outcome.open_keybinds {
                                        let mut t = trs_client::controls_client::texts(&|i| options.menu_text(i), &lookup);
                                        if options.mods {
                                            trs_client::controls_client::name_modded(&mut t);
                                        }
                                        menu.controls.mod_keys = menu.mod_keys(true);
                                        menu.controls.open(ui_bridge.assets(), [raw_screen.width as f32, raw_screen.height as f32], hud_screen.ui_scale, t, false);
                                    }
                                    if w.outcome.open_mod_settings {
                                        menu.open_mod_settings();
                                    }
                                    if w.outcome.open_quality {
                                        menu.open_quality();
                                    }
                                    if w.outcome.open_achievements {
                                        let texts = trs_client::achievements_client::texts(&lookup);
                                        achievements.open_in_game([raw_screen.width, raw_screen.height], hud_screen.ui_scale, ui_bridge.assets(), texts, ach_feed.list(&lookup));
                                        inventory.fancy_opened();
                                    }
                                    if w.outcome.toggle_fullscreen {
                                        options_fullscreen = true;
                                    }
                                    resolution = w.outcome.resolution.or(resolution);
                                    if let Some(t) = w.outcome.mouse_text.clone() {
                                        mouse_hover = Some((t, 0));
                                        hover_item = None;
                                    }
                                    if w.outcome.save_settings {
                                        options_save_settings = true;
                                    }
                                    // Plan 72, 10a.9f decision 10: "Save and Quit" returns to the title menu (applied below, after the draw).
                                    if w.outcome.save_and_quit {
                                        options_save_quit = true;
                                    }
                                }
                                Err(e) => trs_client::debug_eprintln!("[client] ingame options: {e:?}"),
                            }
                        }
                    }
                    // The settings of the mods, as the Controls screen below.
                    if menu.mods.is_open() {
                        frame_mouse_interface = true;
                        let mouse = trs_ui::menu_tail_a::TailMouse {
                            x: hud_screen.mouse[0],
                            y: hud_screen.mouse[1],
                            left: hud_screen.mouse_left,
                            left_release: hud_screen.mouse_left_release,
                            right: hud_screen.mouse_right,
                            right_release: hud_screen.mouse_right_release,
                        };
                        menu.mods_frame(ui_bridge.assets(), [raw_screen.width, raw_screen.height], hud_screen.ui_scale, mouse, ui_ticks as f64 * 1000.0 / 60.0);
                        for [id, enemy] in menu.mods.summoned.drain(..) {
                            inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_SUMMON, reserved: 0, ints: [id, enemy, 0] });
                        }
                        let drawn = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).and_then(|_| {
                            let r = menu.draw_mods(&mut ui_batch);
                            ui_batch.end().and(r)
                        });
                        if let Err(e) = drawn {
                            trs_client::debug_eprintln!("[client] settings of mods: {e:?}");
                        }
                        if let Some(snap) = snap_now {
                            if let Err(e) = trs_client::hud::draw_cursor_layer(&hud, &mut ui_batch, ui_bridge.assets(), &pointer_screen, snap) {
                                trs_client::debug_eprintln!("[client] cursor: {e:?}");
                            }
                        }
                        return false;
                    }
                    // The Controls screen (10a.9 item 4) is drawn after the window and stops the chain like the window does.
                    if menu.controls.is_open() {
                        let mouse = [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32];
                        if menu.controls.update_at(mouse, hud_screen.mouse_left, false) == trs_client::controls_client::ControlsEffect::Closed {
                            options_save_settings = true;
                        }
                        if let Some(p) = menu.controls.screen.as_mut() {
                            map_sounds.append(&mut p.ui.tree.sounds.drain(..).map(|n| n as _).collect());
                        }
                        let drawn = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).and_then(|_| {
                            let r = menu.controls.draw(mouse, hud_screen.mouse_left, &mut ui_batch);
                            ui_batch.end().and(r)
                        });
                        if let Err(e) = drawn {
                            trs_client::debug_eprintln!("[client] controls: {e:?}");
                        }
                        if let Some(snap) = snap_now {
                            if let Err(e) = trs_client::hud::draw_cursor_layer(&hud, &mut ui_batch, ui_bridge.assets(), &pointer_screen, snap) {
                                trs_client::debug_eprintln!("[client] cursor: {e:?}");
                            }
                        }
                        return false;
                    }
                    !open
                }
                "Vanilla: Settings Button" => {
                    // Plan 72, 10a.9f: `DrawInterface_29_SettingsButton` with the window closed (the button shows with the
                    // inventory open or for a dead player). A click opens the window.
                    if let (true, Some(fonts)) = (ui_bridge.ready(), ui_bridge.fonts()) {
                        let lookup = |k: &str| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok()).unwrap_or_default();
                        let frame = trs_client::options_client::OptionsFrame {
                            screen: [hud_screen.width, hud_screen.height],
                            mouse: hud_screen.mouse,
                            mouse_left: hud_screen.mouse_left,
                            mouse_left_release: hud_screen.mouse_left_release,
                            dead: dead_now,
                            player_inventory: host_inventory_open,
                            extra_accessory_slots: inventory_extra_slots,
                            mh: main_mh,
                            mouse_interface: frame_mouse_interface,
                            window: [menu.state.pending_display.width, menu.state.pending_display.height],
                            full_screen: window_full,
                            lookup: &lookup,
                            fonts: &fonts,
                            assets: ui_bridge.assets(),
                        };
                        if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                            if let Err(e) = options.draw_settings_button(&mut ui_batch, &frame) {
                                trs_client::debug_eprintln!("[client] settings button: {e:?}");
                            }
                            let _ = ui_batch.end();
                        }
                    }
                    true
                }
                "Vanilla: Cursor" => {
                    if let (true, Some(snap)) = (ui_bridge.ready(), snap_now) {
                        if let Err(e) = trs_client::hud::draw_cursor_layer(&hud, &mut ui_batch, ui_bridge.assets(), &pointer_screen, snap) {
                            trs_client::debug_eprintln!("[client] cursor: {e:?}");
                        }
                    }
                    true
                }
                "Vanilla: Info Accessories Bar" => {
                    if let (true, Some(t), Some(fonts), Some(snap), Some(v)) = (ui_bridge.ready(), info_texts.as_ref(), ui_bridge.fonts(), snap_now, world.as_ref()) {
                        match trs_client::hud::draw_info_layer(&mut hud, &mut ui_batch, ui_bridge.assets(), &fonts, t, snap, &hud_screen, [v.world.width as i32, v.world.height as i32], &npc_name_of, sim.as_ref().and_then(|s| s.banners()), &trs_client::hud::InfoPlace { inventory: host_inventory_open, map_style: map_client.as_ref().map_or(0, |m| m.map_style), mh: main_mh, equip_page: inv_state.equip_page, extra_slots: inventory_extra_slots }) {
                            Ok(Some(o)) => {
                                frame_mouse_interface |= o.mouse_interface;
                                client_actions.extend(o.toggle_hide.map(trs_client::game_text::info_action));
                                if let Some(a) = audio.as_mut().filter(|_| o.toggle_hide.is_some() || (o.state != icons_over[0] && o.state != -1)) {
                                    a.queue_fx([trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(12))]);
                                }
                                icons_over[0] = o.state;
                                if let Some(text) = o.hover_text {
                                    (mouse_hover, hover_item) = (Some((text, 0)), None);
                                }
                            }
                            Ok(None) => {}
                            Err(e) => trs_client::debug_eprintln!("[client] info accessories: {e:?}"),
                        }
                    }
                    true
                }
                "Vanilla: Builder Accessories Bar" => {
                    if let (true, Some(snap)) = (ui_bridge.ready(), snap_now) {
                        let rulers = sim.as_ref().and_then(|s| s.looks()).map_or([false; 2], |l| [l.own.ruler_line, l.own.ruler_grid]);
                        let labels = info_texts.as_ref().map(|t| t.builder.clone()).unwrap_or_default();
                        match trs_client::hud::draw_builder_layer(&mut ui_batch, ui_bridge.assets(), snap, &hud_screen, inventory.open(), rulers, &labels) {
                            Ok(Some(o)) => {
                                frame_mouse_interface |= o.mouse_interface;
                                client_actions.extend(o.set_status.iter().map(|&(slot, value)| trs_client::game_text::builder_action(slot, value)));
                                if let Some(a) = audio.as_mut() {
                                    let over = (o.state != icons_over[1] && o.state != -1).then_some(12);
                                    // The block replacer and the torch swapper click with sound 22.
                                    let clicks = o.set_status.iter().map(|s| if s.0 >= 10 { 22 } else { 12 });
                                    a.queue_fx(over.into_iter().chain(clicks).map(|n| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(n))));
                                }
                                icons_over[1] = o.state;
                                if let Some(text) = o.hover_text {
                                    (mouse_hover, hover_item) = (Some((text, 0)), None);
                                }
                            }
                            Ok(None) => {}
                            Err(e) => trs_client::debug_eprintln!("[client] builder accessories: {e:?}"),
                        }
                    }
                    true
                }
                "Vanilla: Entity Health Bars" => {
                    if let (true, Some(snap)) = (ui_bridge.ready(), snap_now) {
                        let light = world.as_ref().and_then(|v| v.lighting.as_ref());
                        if let Err(e) = trs_client::hud::draw_health_bars_layer(&mut hud, &mut ui_batch, ui_bridge.assets(), snap, &raw_screen, local_grav_dir, light) {
                            trs_client::debug_eprintln!("[client] entity health bars: {e:?}");
                        }
                    }
                    true
                }
                // Plan 76, 13-6: the names of the own team (`DrawInterface_20_MultiplayerPlayerNames`).
                "Vanilla: MP Player Names" => {
                    if let (true, Some(snap), Some(fonts), true) = (ui_bridge.ready(), snap_now, ui_bridge.fonts(), online.is_some()) {
                        let input = trs_ui::textdraw::TextInput { pulse: hotbar_frame.as_ref().map_or(255, |h| h.frame.mouse_text_colour), mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], glyph_time: snap.world.global_time_wrapped_hourly as f32 };
                        let said = sim.as_ref().and_then(|s| s.others()).map_or(&[][..], |o| &o.said[..]);
                        let emoting: Vec<u8> = sim.as_ref().and_then(|s| s.progress()).map_or(vec![], |p| p.bubbles.iter().map(|b| b.player).collect());
                        let words = loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value("GameUI.PlayerDistance").ok()).unwrap_or_default();
                        let distance = |n: i32| words.replace("{0}", &n.to_string());
                        let plates = options.settings().team_name_plate_distance.unwrap_or(2000);
                        match trs_client::online::draw_names(&mut ui_batch, ui_bridge.assets(), &fonts, &input, snap, said, &emoting, &raw_screen, local_grav_dir, plates, &distance) {
                            Ok(heads) => {
                                if let (Some(mc), false) = (&map_client, heads.is_empty()) {
                                    let icons = trs_client::map_heads::player_icons(snap);
                                    let ctx = trs_ui::map_icons::HeadContext { local: 0, net_mode: 1, team_colors: &trs_client::map_heads::TEAM_COLOURS };
                                    for trs_ui::inworld::HeadPlace { player: who, at, watches } in heads {
                                        let Some(p) = icons.get(who) else { continue };
                                        let border = trs_ui::map_icons::head_borders_colour(&ctx, icons[0].team, p);
                                        if let Some(t) = trs_ui::map_icons::MapHeads::player_head(&mc.heads, who, border) {
                                            let middle = [t.size[0] as f32 / 2.0, t.size[1] as f32 / 2.0];
                                            let _ = ui_batch.draw_at(t.id, t.size, None, at, [255; 4], 0.0, middle, [0.8, 0.8], 0, 0.0);
                                        }
                                        if watches {
                                            let _ = orb.draw(&mut ui_batch, ui_bridge.assets(), at);
                                        }
                                    }
                                }
                                let _ = ui_batch.end();
                            }
                            Err(e) => trs_client::debug_eprintln!("[client] player names: {e:?}"),
                        }
                    }
                    true
                }
                "Vanilla: Invasion Progress Bars" => {
                    if let (true, Some(s), Some(fonts), Some(snap)) = (ui_bridge.ready(), invasion_strings.as_ref(), ui_bridge.fonts(), snap_now) {
                        if let Err(e) = trs_client::hud::draw_invasion_layer(&mut hud, &mut ui_batch, ui_bridge.assets(), &fonts, s, snap, &hud_screen, options.settings().invasion_progress_mode) {
                            trs_client::debug_eprintln!("[client] invasion bar: {e}");
                        }
                        // Plan 72, 10a.7 item 3: `BigBossProgressBar.Draw` after the invasion bar, when `HealthBarDrawSettings != 0`
                        // (the setting is a caller value, 1 until 10a.12 reads the saved one, as layer 14).
                        let boss_feed = sim.as_ref().and_then(|s| s.boss_feed());
                        if let Err(e) = trs_client::hud::draw_boss_bars_layer(&mut hud, &mut ui_batch, ui_bridge.assets(), &fonts, snap, boss_feed, &hud_screen, 1) {
                            trs_client::debug_eprintln!("[client] boss bars: {e}");
                        }
                    }
                    true
                }
                "Vanilla: Town NPC House Banners" => {
                    if let (true, Some(v), Some(f)) = (ui_bridge.ready(), world.as_ref(), sim.as_ref().and_then(|s| s.town())) {
                        let reserved = loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value("Game.ReservedForNPC").ok()).unwrap_or_default();
                        let tile = |x: i32, y: i32| {
                            let inside = x >= 0 && y >= 0 && x < v.world.width as i32 && y < v.world.height as i32;
                            let t = inside.then(|| v.world.tile(x, y));
                            trs_ui::house_banners::TileProbe {
                                exists: inside,
                                solid: t.is_some_and(|t| t.active() && trs_world::tables::main::TILE_SOLID.has(u32::from(t.tile_type))),
                                is_platform: t.is_some_and(|t| t.tile_type == 19),
                            }
                        };
                        let reads = trs_client::hud::ClientBarReads { light: v.lighting.as_ref() };
                        let light = |x: i32, y: i32| trs_ui::inworld::HealthBarReads::lighting(&reads, [x, y]);
                        match trs_client::town_client::draw_banners(&mut ui_batch, ui_bridge.assets(), f, &raw_screen, local_grav_dir, inv_state.equip_page, &reserved, &tile, &light) {
                            Ok(o) => apply_town_out(o, &mut mouse_hover, &mut frame_mouse_interface, &mut audio, &mut inv_route),
                            Err(e) => trs_client::debug_eprintln!("[client] house banners: {e:?}"),
                        }
                    }
                    true
                }
                "Vanilla: Inventory" => {
                    // `CreativeUI.Blocked`: talking to somebody, or a chest is open.
                    let creative_blocked = snap_now.is_some_and(|s| s.ui.talk_npc != -1 || s.ui.chest != -1);
                    let asks = input.as_ref().map_or((0, false), |h| (h.last_words().1, h.favourite_held()));
                    let keys = trs_client::slot_clicks::Keys {
                        shift: asks.0 & terraria_rs::sim::input::REQ_SHIFT_HELD != 0,
                        control: asks.0 & terraria_rs::sim::input::REQ_CONTROL_HELD != 0,
                        favourite: asks.1,
                    };
                    // The keyboard alone: with Shift or Ctrl a click could throw something away. Those come later (plan 86, step 3).
                    let keys = if keyboard_mode.leads() { trs_client::slot_clicks::Keys { shift: keyboard_mode.acts(), ..Default::default() } } else { keys };
                    if let Some(top) = keyboard_mode.top() {
                        inv_state.chest.starting_row = top;
                    }
                    // The recipe under the highlight is the chosen one.
                    if let Some((n, view)) = keyboard_mode.recipe() {
                        inv_state.crafting_ui.view = view;
                        if let Some(r) = inv_state.crafting_ui.seen.get(n).copied() {
                            inv_state.crafting_ui.selected = Some(r);
                        }
                    }
                    // The split clocks of a held button (`DoDraw` 63129, `DoUpdate` 63842).
                    for _ in 0..ui_ticks {
                        inv_route.stack_split.draw_step();
                        inv_route.stack_split.update_step(hud_screen.mouse_left, hud_screen.mouse_right, false);
                    }
                    hud.cursor_override = None;
                    // Layer 27 (`DrawInterface_27_Inventory`): closed (`playerInventory` false, a caller value) it draws nothing.
                    if let (true, Some(h), Some(fonts), Some(snap)) = (ui_bridge.ready(), hotbar_frame.as_ref(), ui_bridge.fonts(), snap_now) {
                        if let (Some(t), Some(pf)) = (trs_client::inventory_layer::phase_table(snap), trs_client::inventory_layer::player_facts(snap)) {
                            let text = trs_ui::textdraw::TextInput { pulse: h.frame.mouse_text_colour, mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], glyph_time: h.glyph_time };
                            // The open container: `player.chest` from the v60 snapshot (-1 closed, 0 to 7999 a world chest, -2 to -5 a
                            // bank; the shop is `npcShop`). The tile of the chest is read from the world.
                            let sec = &snap.container;
                            let chest = trs_client::inventory_layer::open_chest(snap.ui.chest);
                            inv_route.note_windows(chest, sec.npc_shop);
                            let tile = match (world.as_ref(), sec.scalars.as_ref()) {
                                (Some(v), Some(sc)) if sc.chest_x >= 0 && sc.chest_y >= 0 && sc.chest_x < v.world.width as i32 && sc.chest_y < v.world.height as i32 => {
                                    let t = v.world.tile(sc.chest_x, sc.chest_y);
                                    trs_ui::inworld::TileRef { tile_type: i32::from(t.tile_type), frame_x: i32::from(t.frame_x) }
                                }
                                _ => trs_ui::inworld::TileRef { tile_type: 0, frame_x: 0 },
                            };
                            // A mod's chest is called by its own title.
                            let own_title = world.as_ref().zip(sec.scalars.as_ref()).and_then(|(v, sc)| v.world.own_at(sc.chest_x, sc.chest_y)).and_then(terraria_rs::item::modded::tile).map(|t| t.title);
                            let cont = chest_lang.as_ref().map(|lang| trs_client::inventory_layer::ContainerInputs { section: sec, lang, title: own_title.as_deref(), tile, stack_split: inv_route.stack_split.stack_split, mouse_right: hud_screen.mouse_right });
                            // The Guide's crafting slot (the game says it) and the tinkerer's window: `npcChatText` is empty while it is open.
                            let guide_menu = sim.as_ref().and_then(|s| s.dresser()).is_some_and(|d| d.in_guide_craft_menu);
                            let reforge_menu = !guide_menu
                                && sec.npc_shop == 0
                                && snap.ui.npc_chat_text.bytes.is_empty()
                                && matches!(trs_client::chat_frame::talk_npc_type(snap, snap.ui.talk_npc), 107);
                            // The keyboard alone: its key is a click on the button, with the same price and the same questions.
                            let reforge_now = keyboard_mode.reforges() && reforge_menu;
                            let bank_coins = sim.as_ref().and_then(|s| s.side()).map(|x| x.bank_coins).unwrap_or([0; 4]);
                            let purse = trs_client::hair_window_layer::hair_facts(snap, bank_coins, guide_menu).purse;
                            let (price_adjustment, discount_available) = sim.as_ref().and_then(|s| s.hair()).map_or((1.0, false), |h| (h.price_adjust, h.discount_available));
                            let reforge_item = trs_client::reforge_frame::reforge_item(&snap.ui);
                            let price = trs_ui::reforge_panel::reforge_price(reforge_item.value, reforge_item.stack, discount_available, price_adjustment);
                            let own = sim.as_ref().and_then(|s| s.looks()).map(|l| l.own).unwrap_or_default();
                            let (hb_locked, builder_icons) = trs_client::hud_inputs::local_player(&snap.players, &snap.entities).map_or((false, 0), |(p, _)| {
                                let g = trs_client::info_inputs::builder_gates(&p);
                                (p.hb_locked != 0, g.info_acc_mech_show_wires as i32 * 6 + own.ruler_line as i32 + own.ruler_grid as i32 + g.auto_actuator as i32 + g.auto_paint as i32 + 1 + g.unlocked_biome_torches as i32)
                            });
                            let gate = trs_client::inventory_layer::InventoryGate {
                                hb_locked,
                                tools_up: builder_icons >= 10,
                                defense: sim.as_ref().and_then(|s| s.looks()).map_or(0, |l| l.defense),
                                // `Main.Difficulty` as far as the window needs it. The levels above master are not told apart.
                                difficulty: match trs_client::info_inputs::difficulty_flags(&snap.world) {
                                    (_, true) => 3.0,
                                    (true, _) => 2.0,
                                    _ => 1.0,
                                },
                                creative_player: snap.ui.players.get(usize::from(snap.item_owner)).is_some_and(|s| s.difficulty == 3),
                                disco: visual_host.disco,
                                ui_scale: hud_screen.ui_scale,
                                reforge_item: trs_client::reforge_frame::reforge_item(&snap.ui),
                                guide_item: trs_client::reforge_frame::guide_item(&snap.ui),
                                guide_air: true,
                                classic_grid_control: options.settings().classic_crafting_grid,
                                shift_in_use: keys.shift,
                                player_inventory: host_inventory_open,
                                highlight: keyboard_mode.highlight(std::time::Instant::now(), inv_state.chest.rename.active || inv_state.crafting_window.text_input_wanted(), !t.carried.is_air()),
                                screen_width: hud_screen.width,
                                screen_height: hud_screen.height,
                                // `Main.mH`: the minimap pushes the equipment column (and the housing page) down (`DrawInterface_16_MapOrMinimap`).
                                mh: main_mh,
                                mouse: [hud_screen.mouse[0] as i32, hud_screen.mouse[1] as i32],
                                mouse_left: hud_screen.mouse_left,
                                mouse_left_release: hud_screen.mouse_left_release,
                                ignore_mouse_interface: false,
                                using_gamepad: false,
                                pending_actions: false,
                                mouse_text: false,
                                chest,
                                npc_shop: sec.npc_shop,
                                crafting_visible: inv_state.crafting_visible,
                                in_guide_craft_menu: guide_menu,
                                tile_entity_in_use: false,
                                creative_menu_open: creative.is_open() && !creative_blocked,
                                creative_interface: false,
                                mouse_right: hud_screen.mouse_right,
                                mouse_right_release: hud_screen.mouse_right_release,
                                stack_split: inv_route.stack_split.stack_split,
                                super_fast_stack: inv_route.stack_split.super_fast_stack,
                                highlight_for_mouse: false,
                                time_hourly: snap.world.global_time_wrapped_hourly as f32,
                                button_size: [0, 0],
                                edit_chest: false,
                                net_mode: online.is_some() as i32,
                                team_based_spawns_seed: false,
                                mouse_text_colour: h.frame.mouse_text_colour,
                                back_size: [52, 52],
                                mouse_item_equip_page: -1,
                                time_for_visual_effects: 0.0,
                                loadout_change_time: 0.0,
                                flashy: options.settings().flashy_effects_interface,
                                capture_mode_disabled: false,
                                inv_bottom: 258,
                                our_favorite_colour: [255, 231, 69, 255],
                                reforge: trs_client::reforge_frame::reforge_input(
                                    &snap.ui,
                                    &trs_client::reforge_frame::ReforgeFacts {
                                        in_menu: reforge_menu,
                                        in_guide_craft_menu: guide_menu,
                                        discount_available,
                                        price_adjustment,
                                        buy_affordable: purse >= price,
                                        npc_shop: sec.npc_shop,
                                        // The savings line's four bank totals: the side block of the tick (plan 72, 10a.6 item 3).
                                        savings_bank: bank_coins,
                                        mouse: if reforge_now {
                                            use trs_ui::reforge_panel::{BUTTON_OFFSET, PANEL_X, PANEL_Y};
                                            [PANEL_X + BUTTON_OFFSET[0], PANEL_Y + BUTTON_OFFSET[1]]
                                        } else {
                                            [hud_screen.mouse[0] as i32, hud_screen.mouse[1] as i32]
                                        },
                                        mouse_left: hud_screen.mouse_left || reforge_now,
                                        mouse_left_release: hud_screen.mouse_left_release || reforge_now,
                                        ..trs_client::reforge_frame::ReforgeFacts::default()
                                    },
                                ),
                            };
                            // The banner window's block (the last tick's, from the link) and its strings (`banner_strings`, loaded with the HUD labels).
                            let bn = match (banner_strings.as_ref(), sim.as_ref().and_then(|s| s.banners())) {
                                (Some(strings), banners) => Some(trs_client::inventory_layer::BannerInputs { banners, strings }),
                                _ => None,
                            };
                            // The crafting facts (plan 72, 10a.6 item 4): the book, the strings, the nearby block (kept by the link), the stations and the zones.
                            let nearby: &[terraria_rs::sim::nearby::NearbyChest] = sim.as_ref().and_then(|s| s.nearby()).unwrap_or(&[]);
                            let guide = trs_client::reforge_frame::guide_item(&snap.ui);
                            let guide = if trs_client::crafting_frame::is_air(&guide) { 0 } else { guide.type_ };
                            let guide_name = loader.as_ref().and_then(|l| l.localization.as_ref()).filter(|_| guide > 0).map(|loc| loc.lang.item_name(&loc.manager, guide).value(&loc.manager.globals).unwrap_or_default()).unwrap_or_default();
                            let cr = match (craft_book.as_ref(), craft_inter.as_ref()) {
                                (Some(book), Some(inter)) => Some(trs_client::crafting_frame::CraftFacts { book, inter, nearby, stations: &snap.stations, zones: pf.zones, crimson: snap.world.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_CRIMSON != 0, guide: (guide, &guide_name) }),
                                _ => None,
                            };
                            // The settings the inventory's own buttons change.
                            {
                                let s = options.settings();
                                inv_state.toggles.craft_from_chests = s.craft_from_nearby_chests;
                                inv_state.stack_to_chests.mode = if s.smart_stack_to_chests { trs_ui::stack_to_chests::StackMode::SmartStackToNearbyChests } else { trs_ui::stack_to_chests::StackMode::QuickStackToNearbyChests };
                            }
                            if let (true, Some(loc)) = (inv_state.crafting_visible, loader.as_ref().and_then(|l| l.localization.as_ref())) {
                                let w = &mut inv_state.crafting_window;
                                if w.wants_text() {
                                    w.learn(&|k| loc.manager.get_text_value(k).unwrap_or_default());
                                }
                                if let (true, Some(book)) = (w.wants_items(), craft_book.as_ref()) {
                                    use trs_ui::item_lines::LineText;
                                    let text = trs_client::item_tooltip_client::LocText { loc };
                                    let made: std::collections::BTreeSet<i32> = book.entries.iter().map(|e| e.result.0).collect();
                                    w.learn_items(made.into_iter().filter_map(|t| trs_client::creative_client::item_entry(t, &text.item_name(t), &text.item_tooltip(t), book.materials.contains(&t))));
                                }
                            }
                            match trs_client::inventory_layer::draw_layer(&mut inv_state, &mut ui_batch, ui_bridge.assets(), &fonts, &t, &pf, &h.frame, &text, &gate, cont.as_ref(), bn.as_ref(), cr.as_ref(), hud_screen.ui_scale) {
                                Ok(out) => {
                                    frame_mouse_interface |= out.mouse_interface;
                                    inventory_extra_slots = out.extra_slots;
                                    // The four map buttons over the armor (Main.cs 41938-42008).
                                    if let (true, Some(mc)) = (gate.player_inventory, map_client.as_mut()) {
                                        let buttons = trs_ui::map_view::ButtonsIn {
                                            enabled: mc.map_enabled,
                                            screen_width: hud_screen.width,
                                            mouse: hud_screen.mouse,
                                            mouse_left: hud_screen.mouse_left,
                                            mouse_left_release: hud_screen.mouse_left_release,
                                            ignore_mouse_interface: false,
                                            map_style: mc.map_style,
                                        };
                                        let mut done = trs_ui::map_view::MapViewOut::default();
                                        let mut view = mc.view.clone();
                                        if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                                            let _ = trs_ui::map_view::draw_buttons(&mut ui_batch, ui_bridge.assets(), &buttons, &mut view, &mut done);
                                            let _ = ui_batch.end();
                                        }
                                        mc.view.style_mouse_over = view.style_mouse_over;
                                        frame_mouse_interface |= done.mouse_interface;
                                        mc.map_style = done.map_style.unwrap_or(mc.map_style);
                                        if done.opened_fullscreen {
                                            map_button_pressed = true;
                                        } else {
                                            map_sounds.extend(done.sounds);
                                        }
                                    }
                                    if let Some(a) = &mut audio {
                                        a.queue_fx(out.sounds.iter().map(|n| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(*n))));
                                    }
                                    // Plan 76, 13-6: the PvP and team icons.
                                    if let Some(pvp) = &out.pvp {
                                        client_actions.extend(pvp.toggle_hostile.then(trs_client::online::hostile_action));
                                        client_actions.extend(pvp.team_change.map(trs_client::online::team_action));
                                        if let (true, Some(a)) = (pvp.click_sound, &mut audio) {
                                            a.queue_fx([trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(12))]);
                                        }
                                        if let Some(t) = &pvp.hover_text {
                                            mouse_hover = Some((t.text.clone(), 0));
                                            hover_item = None;
                                        }
                                    }
                                    // Plan 72, 10a.9 round 3 item 1: the grid's hover (`ItemSlot.Handle` -> `MouseHover` on the slot under the
                                    // mouse, Main.cs 41918-41932). The hotbar (layer 30, drawn after) replaces it when both are hovered.
                                    if let (true, Some(loc)) = (gate.player_inventory, loader.as_ref().and_then(|l| l.localization.as_ref())) {
                                        let base = |ty: i32| loc.lang.item_name(&loc.manager, ty).value(&loc.manager.globals).unwrap_or_default();
                                        let mouse = [hud_screen.mouse[0] as i32, hud_screen.mouse[1] as i32];
                                        if let Some(hv) = trs_client::inventory_layer::grid_hover(&t.inventory, mouse, gate.ignore_mouse_interface, &base) {
                                            mouse_hover = Some(hv);
                                            hover_item = trs_client::inventory_layer::grid_hover_slot(mouse, gate.ignore_mouse_interface).and_then(|slot| t.inventory.get(slot)).map(|s| s.item);
                                        }
                                        // The equipment page's slots (contexts 8-12, 16-20, 33): the name of the item, or the empty slot's name.
                                        if let (Some((ctx, slot, rec)), Some(inter)) = (out.equip_hover, craft_inter.as_ref()) {
                                            if let Some(hv) = trs_client::inventory_layer::equip_slot_hover(ctx, slot, &rec, &base, inter) {
                                                mouse_hover = Some(hv);
                                                hover_item = (rec.type_ > 0 && rec.stack > 0).then_some(rec);
                                            }
                                        }
                                        // The open chest or bank (contexts 3, 4, 32) and the shop (15): the hovered slot's row (the container section).
                                        let container_slot = out.chest.as_ref().and_then(|c| c.hovered_slot).and_then(|slot| trs_ui::inworld::container_slot_context(gate.chest).map(|ctx| (ctx, slot)));
                                        let shop_slot = out.shop.as_ref().and_then(|s| s.hovered_slot).map(|slot| (15, slot));
                                        if let Some((ctx, slot)) = container_slot.or(shop_slot) {
                                            if let Some(row) = sec.rows.get(slot) {
                                                if let Some(hv) = trs_client::inventory_layer::item_hover(ctx, slot, &row.rec, &base) {
                                                    mouse_hover = Some(hv);
                                                    // `ItemSlot.MouseHover`: what lies in the shop is bought.
                                                    let mut rec = row.rec;
                                                    rec.buy |= (ctx == 15) as u8;
                                                    hover_item = Some(rec);
                                                }
                                            }
                                        }
                                    }
                                    // The slot under the mouse: its name, the pointer the held keys ask for, and the clicks (`ItemSlot.Handle`).
                                    let container_slot = out.chest.as_ref().and_then(|c| c.hovered_slot).and_then(|slot| trs_ui::inworld::container_slot_context(gate.chest).map(|ctx| (ctx, slot)));
                                    let over = container_slot
                                        .or(out.shop.as_ref().and_then(|s| s.hovered_slot).map(|slot| (15, slot)))
                                        .map(|(ctx, slot)| (ctx, slot, sec.rows.get(slot).map_or(Default::default(), |r| r.rec)))
                                        .or(out.equip_hover)
                                        .or(out.slot_hover);
                                    if let Some((context, slot)) = container_slot.or(out.shop.as_ref().and_then(|s| s.hovered_slot).map(|slot| (15, slot))).or(out.slot_hover.or(out.equip_hover).map(|s| (s.0, s.1))) {
                                        keyboard_mode.follow(context, slot);
                                    }
                                    let shop = out.shop.as_ref().filter(|s| s.drawn).map(|_| (trs_client::keyboard_mode::SHOP, sec.rows.len()));
                                    keyboard_mode.window(out.chest.as_ref().filter(|c| c.drawn).map(|_| (gate.chest, sec.rows.len())).or(shop), if shop.is_some() { 0 } else { inv_state.chest.starting_row });
                                    let ui = &inv_state.crafting_ui;
                                    let chosen = ui.selected.and_then(|r| ui.seen.iter().position(|s| *s == r));
                                    keyboard_mode.recipes(out.crafting.as_ref().filter(|c| c.drawn && inv_state.crafting_visible).map(|c| c.grid), chosen);
                                    keyboard_mode.gear(&out.equip_slots, !t.carried.is_air());
                                    keyboard_mode.bag(|slot| t.inventory.get(slot).is_some_and(|s| trs_client::keyboard_mode::wearable(&s.item)));
                                    keyboard_mode.forge(reforge_menu.then_some(reforge_item), std::time::Instant::now());
                                    let heads = out.housing_top.zip(sim.as_ref().and_then(|s| s.town())).map_or(vec![], |(top, f)| trs_client::town_client::housing_icons(&f.npcs, top, [hud_screen.width, hud_screen.height], 0.85));
                                    keyboard_mode.houses(&heads);
                                    if let (true, Some((context, slot, item))) = (gate.player_inventory, over) {
                                        if let (Some((ctx, _, rec)), Some(loc)) = (out.slot_hover.filter(|s| s.0 != 0 && over == Some(*s)), loader.as_ref().and_then(|l| l.localization.as_ref())) {
                                            let base = |ty: i32| loc.lang.item_name(&loc.manager, ty).value(&loc.manager.globals).unwrap_or_default();
                                            mouse_hover = trs_client::inventory_layer::item_hover(ctx, slot, &rec, &base).or(mouse_hover.take());
                                            hover_item = (rec.type_ > 0 && rec.stack > 0).then_some(rec);
                                        }
                                        // `ItemSlot.MouseHover`: worn, its set counts; in a slot for looks it gives nothing.
                                        if let Some(rec) = hover_item.as_mut() {
                                            rec.worn_armor |= (context == 8) as u8;
                                            rec.social |= matches!(context, 9 | 11) as u8;
                                        }
                                        let s = options.settings();
                                        let windows = trs_client::slot_clicks::Windows {
                                            npc_shop: gate.npc_shop,
                                            chest: gate.chest,
                                            research: creative.is_open() && creative.research_page(),
                                            reforge: reforge_menu,
                                            guide: guide_menu,
                                            disable_quick_trash: s.disable_quick_trash,
                                            disable_left_shift_trash: s.disable_left_shift_trash_can,
                                        };
                                        let at = trs_client::slot_clicks::Slot { context, slot: slot as i32, item };
                                        pointed = Some(at);
                                        hud.cursor_override = trs_client::slot_clicks::cursor(&at, keys, &windows, t.inventory.iter().take(50).map(|s| &s.item), sec.rows.iter().map(|r| &r.rec));
                                        let buttons = trs_client::slot_clicks::Buttons {
                                            // The keyboard alone: only from one side to the other, or out of the trash or off the body (7), never into the trash.
                                            left_press: hud_screen.mouse_left && hud_screen.mouse_left_release && (!keyboard_mode.acts() || matches!(hud.cursor_override, Some(8 | 9)) || matches!(context, 5 | 6 | 8..=12 | 16..=20 | 33) && hud.cursor_override == Some(7)),
                                            right: hud_screen.mouse_right,
                                            right_press: hud_screen.mouse_right && hud_screen.mouse_right_release,
                                        };
                                        // The shop's own clicks buy (kind 10); with an item in hand a click there sells it.
                                        let sells = !t.carried.is_air() && t.carried.item.type_ != item.type_;
                                        if context != 15 || sells {
                                            for rec in trs_client::slot_clicks::clicks(&at, keys, &windows, buttons, &mut inv_route.stack_split) {
                                                inv_state.coin.clicked(slot as usize, context);
                                                inv_route.queue.push(rec);
                                                if t.carried.is_air() {
                                                    keyboard_mode.taken_from(context, slot as usize);
                                                }
                                            }
                                        }
                                    }
                                    // The chest's name: the Rename (or Save) and Cancel buttons.
                                    match out.chest.as_ref().and_then(|c| c.clicked_button) {
                                        Some(0) => inv_state.coin.chest_replaced(),
                                        Some(1) => (0..50).for_each(|slot| inv_state.coin.clicked(slot, 0)),
                                        _ => {}
                                    }
                                    let asked = match out.chest.as_ref().and_then(|c| c.clicked_button) {
                                        Some(5) => {
                                            let name = trs_client::container_frame::chest_name(sec.scalars.as_ref());
                                            let default = own_title.clone().unwrap_or_else(|| chest_lang.as_ref().map_or(String::new(), |l| trs_ui::inworld::default_chest_name(tile, l)));
                                            game_text.rename_click(&mut inv_state.chest.rename, snap.ui.chest, &name, &default)
                                        }
                                        Some(6) => trs_client::game_text::GameText::rename_cancel(&mut inv_state.chest.rename),
                                        _ => Default::default(),
                                    };
                                    client_actions.extend(asked.actions);
                                    if let Some(a) = audio.as_mut() {
                                        a.queue_fx(asked.sounds.into_iter().map(|n| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(n))));
                                    }
                                    if let Some([which, slot]) = out.eye {
                                        inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: 7, reserved: 0, ints: [which, slot, 0] });
                                    }
                                    if out.lock_clicked {
                                        inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: 1, reserved: 0, ints: [0; 3] });
                                    }
                                    if let Some(k) = out.loadout {
                                        loadout_pressed |= terraria_rs::sim::input::REQ_LOADOUT_1 << k;
                                    }
                                    // What the buttons changed is kept, as `SaveSettings` does.
                                    {
                                        let mut s = options.settings().clone();
                                        s.craft_from_nearby_chests = inv_state.toggles.craft_from_chests;
                                        s.smart_stack_to_chests = inv_state.stack_to_chests.mode == trs_ui::stack_to_chests::StackMode::SmartStackToNearbyChests;
                                        for ev in &out.pips_events {
                                            if let trs_ui::crafting_pips::PipsEvent::SetGridControlClassic(classic) = ev {
                                                s.classic_crafting_grid = *classic;
                                            }
                                        }
                                        if s != *options.settings() {
                                            options.set_settings(s);
                                            options_save_settings = true;
                                        }
                                    }
                                    // `NewCraftingUI.Open` closes the other windows; the Journey menu lies in the same place.
                                    if inv_state.crafting_visible && !gate.crafting_visible {
                                        creative.close();
                                        inv_route.queue.push(terraria_rs::player::PlayerLocalCommand { kind: terraria_rs::player::PLAYER_LOCAL_CMD_CRAFTING_WINDOW, reserved: 0, ints: [0; 3] });
                                    }
                                    let icon_text = out.icon_text.clone().or_else(|| out.icon_key.and_then(|k| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok())));
                                    if let Some((item, stack)) = out.banner_hover {
                                        if let (Some(mut rec), Some(loc)) = (trs_client::item_defaults::defaults_for(item), loader.as_ref().and_then(|l| l.localization.as_ref())) {
                                            rec.stack = stack;
                                            let name = trs_ui::item_lines::LineText::hover_name(&trs_client::item_tooltip_client::LocText { loc }, &rec, stack);
                                            (mouse_hover, hover_item) = (Some((name, rec.rare)), Some(rec));
                                        }
                                    }
                                    recipe_missing = out.recipe_missing.clone().map(|why| match why.is_empty() {
                                        true => loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value("GameUI.NotEnoughMaterials").ok()).unwrap_or_default(),
                                        false => why,
                                    });
                                    if let Some(text) = &icon_text {
                                        (mouse_hover, hover_item) = (Some((text.clone(), 0)), None);
                                    }
                                    // The crafting surfaces' hover item (`HandleCraftSlot`, `HoverOverCraftingItemButton`, the pips): the recipe's create item.
                                    if let (Some(book), Some(loc)) = (craft_book.as_ref(), loader.as_ref().and_then(|l| l.localization.as_ref())) {
                                        if let Some(rec) = trs_client::item_tooltip_client::recipe_hover_record(book, out.crafting.as_ref(), out.pip_hover) {
                                            let (expert, rare) = (rec.expert, rec.rare);
                                            let stack = rec.stack;
                                            let name = trs_ui::item_lines::LineText::hover_name(&trs_client::item_tooltip_client::LocText { loc }, &rec, stack);
                                            mouse_hover = Some((name, if expert != 0 { -12 } else { rare }));
                                            hover_item = Some(rec);
                                        }
                                    }
                                    trs_client::inventory_layer::route_outputs(&out, &gate, &sec.rows, &mut inv_route, &trs_client::route_live::RouteFrame::default());
                                    // Plan 72, 10b-12c: the housing page (`DrawNPCHousesInUI`), with `Lang.inter[8]` for the query's name.
                                    if let (Some(top), Some(f)) = (out.housing_top, sim.as_ref().and_then(|s| s.town())) {
                                        let query = craft_inter.as_ref().and_then(|i| i.get(8)).map_or("", |s| s.as_str());
                                        if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                                            let air = t.carried.item.type_ == 0 || t.carried.item.stack == 0;
                                            let drawn = town_client.draw_page(&mut ui_batch, ui_bridge.assets(), f, &hud_screen, top, h.frame.inventory_back, query, air, keyboard_mode.house());
                                            if let (Some(row), Some(fonts)) = (keyboard_mode.house_letters(), ui_bridge.fonts()) {
                                                let corners: Vec<[f32; 2]> = heads.iter().map(|h| h.at.map(|v| v as f32)).collect();
                                                let px = ui_bridge.assets().get("Images/MagicPixel");
                                                let _ = trs_client::inventory_layer::draw_places(&mut ui_batch, px, &fonts, &trs_client::keyboard_mode::GEAR_HINTS, &corners, row);
                                            }
                                            let _ = ui_batch.end();
                                            match drawn {
                                                Ok(o) => apply_town_out(o, &mut mouse_hover, &mut frame_mouse_interface, &mut audio, &mut inv_route),
                                                Err(e) => trs_client::debug_eprintln!("[client] housing page: {e:?}"),
                                            }
                                        }
                                    }
                                    // Plan 72, 10a.9b: the bestiary button (`DrawBestiaryIcon`): sound 12, then the open (`bestiary_client`).
                                    if out.open_bestiary && ui_bridge.ready() {
                                        let lookup = |k: &str| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok()).unwrap_or_default();
                                        let texts = trs_client::bestiary_client::texts(&lookup);
                                        let mouse = [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32];
                                        bestiary.open_from_button(mouse, [raw_screen.width as f32, raw_screen.height as f32], hud_screen.ui_scale, ui_bridge.assets(), &texts, &lookup);
                                        inventory.fancy_opened();
                                    }
                                    // Plan 72, 10a.9c: the emote button (`DrawEmoteBubblesButton`): the menu opens with the lists of the snapshot's flags.
                                    // The sheet's size is needed to size the buttons: `Images/Extra_48` is a bridge static (plan 72, 10a.9 decision 7), so the
                                    // menu opens once the bridge has settled it (`sheet.size[0] > 0`).
                                    let sheet = ui_bridge.assets().get(trs_client::emote_client::EMOTE_SHEET);
                                    if out.open_emotes && ui_bridge.ready() && sheet.size[0] > 0 {
                                        let unlocks = snap_now.map_or(trs_ui::emote_menu::EmoteUnlocks::default(), |s| trs_client::emote_client::unlocks_from_flags(s.world.event_flags, &sim.as_ref().and_then(|s| s.looks()).map_or(Default::default(), |l| l.own)));
                                        emote.open_from_button([raw_screen.width as f32, raw_screen.height as f32], hud_screen.ui_scale, ui_bridge.assets(), &unlocks, [sheet.size[0] as i32, sheet.size[1] as i32], &|k| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok()).unwrap_or_default());
                                        inventory.fancy_opened();
                                    }
                                }
                                Err(e) => trs_client::debug_eprintln!("[client] inventory: {e:?}"),
                            }
                        }
                    }
                    // Plan 72, 10a.9e: the Journey menu (`CreativeMenu.Draw`, Main.cs 42594, inside `DrawInventory`; `DrawInterface_27_Inventory` closes it
                    // with the inventory and for a chest): its button below the slots, and the page while it is on.
                    if ui_bridge.ready() {
                        let creative_player = snap_now.and_then(|s| s.ui.players.first()).map_or(false, |p| p.difficulty == 3);
                        let dead = snap_now.and_then(|s| s.players.iter().find(|p| p.index == 0)).map_or(true, |p| p.dead != 0);
                        let mouse = [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32];
                        let mut toggle = std::mem::take(&mut creative_toggle_pending);
                        if toggle && creative_player && !dead && !host_inventory_open {
                            inventory.fancy_closed();
                        }
                        creative.gate(creative_player);
                        if !inventory.open() || snap_now.is_some_and(|s| s.ui.chest != -1) {
                            creative.close();
                        }
                        let matrix = Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale));
                        let shown = inventory.open() && creative_player && !creative_blocked;
                        if shown && ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, matrix).is_ok() {
                            let over = creative.button(&mut ui_batch, ui_bridge.assets(), mouse, hud_screen.height);
                            let _ = ui_batch.end();
                            if let Ok(true) = over {
                                frame_mouse_interface = true;
                                let key = if creative.is_open() { "CreativePowers.PowersMenuOpen" } else { "CreativePowers.PowersMenuClosed" };
                                mouse_hover = loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(key).ok()).map(|t| (t, 0));
                                hover_item = None;
                                toggle |= hud_screen.mouse_left && hud_screen.mouse_left_release;
                            }
                        }
                        if toggle {
                            let screen = [raw_screen.width as f32, raw_screen.height as f32];
                            creative.learn(&|k| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok()).unwrap_or_default());
                            if creative.materials.is_empty() {
                                creative.materials = craft_book.as_ref().map(|b| b.materials.clone()).unwrap_or_default();
                            }
                            // Ours, in one's own world.
                            creative.summon = ["journey_npcs", "journey_enemies"].map(|o| online.is_none() && creative.journey() && menu.quality_on(o));
                            creative.toggle(screen, hud_screen.ui_scale, ui_bridge.assets(), creative_player, dead, creative_blocked);
                            if creative.is_open() {
                                inv_state.close_crafting();
                            }
                        }
                        if shown && creative.is_open() {
                            if let Some(loc) = loader.as_ref().and_then(|l| l.localization.as_ref()) {
                                creative.learn_items(&|t| {
                                    use trs_ui::item_lines::LineText;
                                    let text = trs_client::item_tooltip_client::LocText { loc };
                                    (text.item_name(t), text.item_tooltip(t))
                                });
                            }
                            let journey = creative.journey();
                            creative.weather = snap_now.map_or([0.0; 2], |s| [s.world.wind_speed, s.world.max_raining]);
                            let o = creative.update(mouse, hud_screen.mouse_left, journey);
                            for rec in o.records {
                                inv_route.queue.push(rec);
                            }
                            if let (Some(enemies), Some(loc)) = (o.summon, loader.as_ref().and_then(|l| l.localization.as_ref())) {
                                menu.open_summon(enemies, &|id| loc.lang.npc_name(&loc.manager, id).value(&loc.manager.globals).unwrap_or_default().to_string());
                            }
                            frame_mouse_interface |= o.mouse_interface;
                            if !o.mouse_text.is_empty() {
                                mouse_hover = Some((o.mouse_text.join("\n"), 0));
                                hover_item = None;
                            }
                            let input = trs_ui::draw::DrawInput {
                                mouse,
                                left: hud_screen.mouse_left,
                                trigger_left: hud_screen.mouse_left,
                                ignore_mouse_interface: false,
                                using_gamepad: false,
                                text: trs_ui::textdraw::TextInput { pulse: 255, mouse, glyph_time: 0.0 },
                            };
                            if let Some(fonts) = ui_bridge.fonts() {
                                let drawn = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, matrix).and_then(|_| {
                                    let r = creative.draw(&mut ui_batch, ui_bridge.assets(), &fonts, &hotbar_frame.as_ref().map_or_else(trs_client::hud::no_slot_frame, |h| h.frame.clone()), input, snap_now.map_or(0, |s| s.world.tick));
                                    ui_batch.end().and(r)
                                });
                                if let Err(e) = drawn {
                                    trs_client::debug_eprintln!("[client] creative powers: {e:?}");
                                }
                                if let Some(text) = creative.tab_text.take() {
                                    (mouse_hover, hover_item) = (Some((text, 0)), None);
                                }
                                // The grid's cells (`ItemSlot.Handle`, contexts 29 and 34).
                                let cell = creative.cell().and_then(|(ctx, t)| {
                                    if ctx != trs_client::creative_client::RESEARCH_SLOT {
                                        return Some((ctx, t, trs_client::item_defaults::defaults_for(t)?));
                                    }
                                    let mut item = trs_client::item_defaults::defaults_for(t).unwrap_or_default();
                                    item.stack = creative.slot_stack();
                                    Some((ctx, 0, item))
                                });
                                if let (Some((context, slot, item)), Some(loc)) = (cell, loader.as_ref().and_then(|l| l.localization.as_ref())) {
                                    frame_mouse_interface = true;
                                    let base = |ty: i32| loc.lang.item_name(&loc.manager, ty).value(&loc.manager.globals).unwrap_or_default();
                                    mouse_hover = trs_client::inventory_layer::item_hover(context, slot as usize, &item, &base);
                                    hover_item = (item.type_ > 0 && item.stack > 0).then_some(item);
                                    let at = trs_client::slot_clicks::Slot { context, slot, item };
                                    let windows = trs_client::slot_clicks::Windows { chest: -1, ..Default::default() };
                                    let buttons = trs_client::slot_clicks::Buttons {
                                        left_press: hud_screen.mouse_left && hud_screen.mouse_left_release,
                                        right: hud_screen.mouse_right,
                                        right_press: hud_screen.mouse_right && hud_screen.mouse_right_release,
                                    };
                                    for rec in trs_client::slot_clicks::clicks(&at, keys, &windows, buttons, &mut inv_route.stack_split) {
                                        inv_route.queue.push(rec);
                                    }
                                }
                            }
                        }
                    }
                    true
                }
                "Vanilla: Hair Window" => {
                    // Plan 72, 10a.7 item B: layer 21 from the host's hair feed (kind 0x89), the snapshot's local player, and the
                    // window's events as the hair records (kinds 16 and 17).
                    // The head sheets of skin 0 for the cells' figures (vanilla Main.cs 45046-45050); requested each frame, loaded by the body.
                    let heads: trs_client::hair_window_layer::HeadSheets = match players.as_ref() {
                        Some(pl) => {
                            pl.request_sheets((0..3).filter_map(|k| trs_present::player_body::player_sheet_name(0, k)));
                            [0, 1, 2].map(|k| trs_present::player_body::player_sheet_name(0, k).and_then(|n| pl.sheet(n)))
                        }
                        None => [None, None, None],
                    };
                    if let (true, Some(fonts), Some(snap), Some(labels)) = (ui_bridge.ready(), ui_bridge.fonts(), snap_now, hair_labels.as_ref()) {
                        if let Some(me) = snap.players.iter().find(|p| p.index == 0) {
                            let player = trs_client::hair_window_layer::HairPlayer { hair: me.hair, hair_color: me.hair_color, skin: me.skin_color, eye: me.eye_color };
                            let screen = trs_client::hair_window_layer::HairScreen {
                                width: hud_screen.width,
                                height: hud_screen.height,
                                mouse: hud_screen.mouse,
                                mouse_left: hud_screen.mouse_left,
                                mouse_left_release: hud_screen.mouse_left_release,
                                mouse_text_color: hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour),
                                disco: visual_host.disco.map(i32::from),
                                g_fade: visual_host.g_fade,
                            };
                            // Plan 72, 10a.7 follow-up item 3a/3b: the gate, the tailor check and the purse from the snapshot and the side block.
                            let bank_coins = sim.as_ref().and_then(|s| s.side()).map_or([0i64; 4], |d| d.bank_coins);
                            let guide_craft = sim.as_ref().and_then(|s| s.dresser()).is_some_and(|d| d.in_guide_craft_menu);
                            let facts = trs_client::hair_window_layer::hair_facts(snap, bank_coins, guide_craft);
                            // The layer's own batch (the UI matrix), as the other layers open theirs: without it every draw is refused.
                            let opened = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok();
                            match trs_client::hair_window_layer::draw_frame(&mut ui_batch, ui_bridge.assets(), &fonts, &mut hair_client, sim.as_ref().and_then(|s| s.hair()), player, screen, labels, &facts, &heads) {
                                Ok(recs) => {
                                    for r in recs {
                                        inv_route.queue.push(r);
                                    }
                                }
                                Err(e) => trs_client::debug_eprintln!("[client] hair window: {e:?}"),
                            }
                            if opened {
                                let _ = ui_batch.end();
                            }
                        }
                    }
                    true
                }
                "Vanilla: Dresser Window" => {
                    // Plan 72, 10a.7 item C: layer 22 from the host's dresser feed (kind 0x8A), the snapshot's local player, and the
                    // commit as the dresser record (kind 18).
                    if let (true, Some(fonts), Some(snap), Some(labels)) = (ui_bridge.ready(), ui_bridge.fonts(), snap_now, hair_labels.as_ref()) {
                        if let Some(me) = snap.players.iter().find(|p| p.index == 0) {
                            let player = trs_client::dresser_window_layer::DresserPlayer {
                                shirt: me.shirt_color,
                                under_shirt: me.under_shirt_color,
                                pants: me.pants_color,
                                shoe: me.shoe_color,
                                eye: me.eye_color,
                                skin: me.skin_color,
                                skin_variant: me.skin_variant,
                                hair: me.hair,
                                hair_color: me.hair_color,
                            };
                            let screen = trs_client::hair_window_layer::HairScreen {
                                width: hud_screen.width,
                                height: hud_screen.height,
                                mouse: hud_screen.mouse,
                                mouse_left: hud_screen.mouse_left,
                                mouse_left_release: hud_screen.mouse_left_release,
                                mouse_text_color: hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour),
                                disco: visual_host.disco.map(i32::from),
                                g_fade: visual_host.g_fade,
                            };
                            // The dummy's body quads (plan 72, 10a.7 follow-up item 3c): the local row with the dresser's appearance.
                            let mut dresser_preview = |d: &trs_ui::dresser_window::DresserDummy| -> Vec<trs_client::players::PreviewQuad> {
                                let (Some(pl), Some(v), Some(row)) = (players.as_mut(), world.as_ref(), trs_client::players::local_row(snap)) else {
                                    return Vec::new();
                                };
                                let (e, mut p) = row;
                                p.skin_variant = d.skin_variant;
                                // The body reads `male` from the draw flags; the voice and its pitch are sound only (not drawn).
                                p.draw_flags = (p.draw_flags & !terraria_rs::sim::snapshot::PLAYER_SNAP_DRAW_MALE) | if d.male { terraria_rs::sim::snapshot::PLAYER_SNAP_DRAW_MALE } else { 0 };
                                p.hair = d.hair;
                                p.hair_color = d.hair_color;
                                p.eye_color = d.eye_color;
                                p.skin_color = d.skin_color;
                                p.shirt_color = d.shirt_color;
                                p.under_shirt_color = d.under_shirt_color;
                                p.pants_color = d.pants_color;
                                p.shoe_color = d.shoe_color;
                                let hair = trs_client::players::HairWorld { world_surface: v.world.world_surface, rock_layer: v.world.rock_layer, max_tiles_y: v.world.height as i32, disco: v.env.anim.disco };
                                pl.draw_preview(&snap.world, (e, p), v.env.light.as_ref(), &hair, &|id| renderer.texture_size(id))
                            };
                            // The layer's own batch (the UI matrix), as the other layers open theirs: without it every draw is refused.
                            let opened = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok();
                            match trs_client::dresser_window_layer::draw_frame(&mut ui_batch, ui_bridge.assets(), &fonts, &mut dresser_client, sim.as_ref().and_then(|s| s.dresser()), player, screen, labels, &mut dresser_preview) {
                                Ok(Some(rec)) => inv_route.queue.push(rec),
                                Ok(None) => {}
                                Err(e) => trs_client::debug_eprintln!("[client] dresser window: {e:?}"),
                            }
                            // The window's writes to the player (plan 72, 10b-13), sent before the commit record of the same frame.
                            client_actions.extend(dresser_client.action.take());
                            if opened {
                                let _ = ui_batch.end();
                            }
                        }
                    }
                    true
                }
                "Vanilla: Achievement Complete Popups" => {
                    // Plan 72, 10a.7 follow-up item 1: layer 16 (vanilla `DrawInterface_13_AchievementCompletePopups`). The outs of the
                    // click (the open of the achievements page, the mouse interface and the consumed release) are not applied yet (owed).
                    if let (true, Some(fonts)) = (ui_bridge.ready(), ui_bridge.fonts()) {
                        let input = trs_ui::in_game_popups::PopupIn {
                            mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32],
                            mouse_left: hud_screen.mouse_left,
                            mouse_left_release: hud_screen.mouse_left_release,
                            ignore_mouse_interface: false,
                            game_menu: false,
                            menu_mode_zero: false,
                            pulse: hud.mouse_text.color,
                            glyph_time: global_time,
                            screen: [hud_screen.width, hud_screen.height],
                            using_gamepad: false,
                        };
                        // The layer's own batch (the UI matrix, as the other layers open theirs).
                        if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                            if let Err(e) = achievement_popups.draw_in_game(&mut ui_batch, ui_bridge.assets(), &fonts, &input) {
                                trs_client::debug_eprintln!("[client] achievement popups: {e:?}");
                            }
                            let _ = ui_batch.end();
                        }
                    }
                    true
                }
                "Vanilla: Player Chat" => {
                    if let (true, Some(fonts), Some(snap)) = (ui_bridge.ready(), ui_bridge.fonts(), snap_now) {
                        // Plan 72, 10a.7 item 1 (decision 1): the monitor's lines are the host's, every tick (the UI feed).
                        if let Some(feed) = sim.as_ref().and_then(|s| s.ui_feed()) {
                            // The `[a:NAME]` tags of the host's lines (AchievementTagHandler): their friendly names, `Achievements.<NAME>_Name`.
                            if let Some(loc) = loader.as_ref().and_then(|l| l.localization.as_ref()) {
                                let mut names = Vec::new();
                                for l in &feed.chat {
                                    let text = String::from_utf16_lossy(&l.text);
                                    let mut rest = text.as_str();
                                    while let Some(i) = rest.find("[a:") {
                                        rest = &rest[i + 3..];
                                        let Some(j) = rest.find(']') else { break };
                                        let name = &rest[..j];
                                        if let Ok(f) = loc.manager.get_text_value(&format!("Achievements.{name}_Name")) {
                                            names.push((name.to_string(), f));
                                        }
                                        rest = &rest[j..];
                                    }
                                }
                                if !names.is_empty() {
                                    trs_ui::chat::set_achievement_names(names);
                                }
                            }
                            if let Err(e) = trs_client::chat_frame::sync_chat_monitor(&mut chat.monitor, &fonts, hud_screen.width, hud_screen.ui_scale, feed) {
                                trs_client::debug_eprintln!("[client] chat monitor: {e:?}");
                            }
                        }
                        let text = trs_ui::textdraw::TextInput { pulse: hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour), mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], glyph_time: snap.world.global_time_wrapped_hourly as f32 };
                        // The layer's batch (vanilla's interface batch under the UI matrix; Player Chat has none of its own).
                        if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                            if let Err(e) = trs_client::chat_frame::draw_player_chat(&mut ui_batch, &fonts, ui_bridge.assets(), &mut chat, [hud_screen.width, hud_screen.height], text, hud_screen.mouse_left, hud_screen.mouse_left_release) {
                                trs_client::debug_eprintln!("[client] player chat: {e:?}");
                            }
                            let _ = ui_batch.end();
                        }
                    }
                    true
                }
                name if trs_client::world_marks::LAYERS.contains(&name) => {
                    if ui_bridge.ready() && name == "Vanilla: Entity Markers" {
                        if let (Some(t), Some(snap)) = (keyboard_mode.aim.locked(), snap_now) {
                            let time = snap.world.global_time_wrapped_hourly as f32;
                            if let Err(e) = trs_client::world_marks::draw_lock(&mut ui_batch, ui_bridge.assets(), &raw_screen, local_grav_dir, t.corner, t.size, time) {
                                trs_client::debug_eprintln!("[client] the marks of the locked enemy: {e:?}");
                            }
                        }
                    }
                    if let (true, "Vanilla: Entity Markers", Some(fonts)) = (ui_bridge.ready(), name, ui_bridge.fonts()) {
                        if let Some(line) = keyboard_mode.aim.line() {
                            if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                                let _ = trs_client::inventory_layer::draw_line(&mut ui_batch, ui_bridge.assets().get("Images/MagicPixel"), &fonts, &line, [hud_screen.width, hud_screen.height]);
                                let _ = ui_batch.end();
                            }
                        }
                        for (key, thing) in keyboard_mode.hints().iter().filter(|h| !matches!(h.1.what, trs_client::keyboard_mode::What::Talk(_) | trs_client::keyboard_mode::What::Buff(_))) {
                            if let Err(e) = trs_client::world_marks::draw_key(&mut ui_batch, ui_bridge.assets(), &fonts, &raw_screen, local_grav_dir, thing, key) {
                                trs_client::debug_eprintln!("[client] the letters in the world: {e:?}");
                            }
                        }
                    }
                    if let (true, Some(snap)) = (ui_bridge.ready(), snap_now) {
                        let hand = trs_client::inventory_layer::phase_table(snap).map(|t| {
                            let held = trs_client::hud_inputs::local_player(&snap.players, &snap.entities).and_then(|(p, _)| t.inventory.get(p.selected_item.max(0) as usize).map(|s| s.item.type_));
                            (held.unwrap_or(0), if t.carried.is_air() { 0 } else { t.carried.item.type_ })
                        });
                        let (held_type, mouse_item_type) = hand.unwrap_or((0, 0));
                        let icon = sim.as_ref().and_then(|s| s.interact()).map_or((false, 0), |f| (f.cursor_icon_enabled, f.cursor_icon_id));
                        let now = trs_client::world_marks::Now {
                            snap,
                            screen: &raw_screen,
                            grav_dir: local_grav_dir,
                            own: sim.as_ref().and_then(|s| s.looks()).map_or(Default::default(), |l| l.own),
                            reads: trs_client::hud::ClientBarReads { light: world.as_ref().and_then(|v| v.lighting.as_ref()) },
                            smart_cursor: hud.smart_cursor,
                            grid: options.settings().mouse_show_building_grid,
                            ticked: frame_ticks > 0,
                            ui: trs_ui::inworld::WiresInput {
                                held_type,
                                held_is_air: held_type == 0,
                                drawing_player_chat: chat.drawing_player_chat,
                                mouse_item_type,
                                cursor_item_icon_enabled: icon.0,
                                cursor_item_icon_id: icon.1,
                                mouse_interface: frame_mouse_interface,
                                last_mouse_interface,
                                ingame_options_window: options.window_open(),
                                mouse_right: hud_screen.mouse_right,
                                mouse_right_release: hud_screen.mouse_right_release,
                                hovering_over_npc: hovering_npc,
                                talk_npc: snap.ui.talk_npc,
                                screen: [hud_screen.width, hud_screen.height],
                                mouse_screen: hud_screen.mouse.map(|v| v as f32),
                                mouse_left: hud_screen.mouse_left,
                                mouse_left_release: hud_screen.mouse_left_release,
                                ..Default::default()
                            },
                        };
                        match marks.draw(name, &now, &mut ui_batch, ui_bridge.assets()) {
                            Ok(on_menu) => frame_mouse_interface |= on_menu,
                            Err(e) => trs_client::debug_eprintln!("[client] {name}: {e:?}"),
                        }
                    }
                    true
                }
                "Vanilla: Sign Tile Bubble" => {
                    // Plan 72, 10a.7 item 1 (decision 1): layer 19 at the host's `signX`, `signY` while `signBubble` is set.
                    if let (true, Some(snap), Some(sign)) = (ui_bridge.ready(), snap_now, trs_client::chat_frame::sign_bubble_at(sim.as_ref().and_then(|s| s.ui_feed()))) {
                        if let Some((p, r)) = trs_client::hud_inputs::local_player(&snap.players, &snap.entities) {
                            let (screen, matrix) = trs_client::world_marks::world_screen(&raw_screen, local_grav_dir);
                            // Only the position, width and gravity read the bubble; the other fields are the caller's zero values.
                            let pv = trs_ui::inworld::PlayerView { position: [r.x, r.y], width: r.width, height: r.height, velocity: [r.velocity_x, r.velocity_y], shadow_pos2: [0.0; 2], ruler_line: false, ruler_grid: false, builder_ruler: 0, builder_grid: 0, spectating: -1, dead: p.dead != 0 };
                            let colour = hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour);
                            // The layer's batch (vanilla begins the interface batch with the UI matrix before layer 19).
                            if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(matrix)).is_ok() {
                                if let Err(e) = trs_ui::npc_chat_layers::draw_sign_bubble_layer(&mut ui_batch, ui_bridge.assets(), &screen, &pv, Some(sign), colour) {
                                    trs_client::debug_eprintln!("[client] sign bubble: {e:?}");
                                }
                                let _ = ui_batch.end();
                            }
                        }
                    }
                    true
                }
                "Vanilla: Death Text" => {
                    if let (true, Some(fonts), Some(snap)) = (ui_bridge.ready(), ui_bridge.fonts(), snap_now) {
                        let (p, _) = match trs_client::hud_inputs::local_player(&snap.players, &snap.entities) {
                            Some((p, r)) => (Some(p), Some(r)),
                            None => (None, None),
                        };
                        let dead = p.as_ref().is_some_and(|p| p.dead != 0);
                        let loc = loader.as_ref().and_then(|l| l.localization.as_ref());
                        let inter38 = craft_inter.as_ref().and_then(|v| v.get(38)).cloned().unwrap_or_default();
                        let texts = match (dead, loc) {
                            (true, Some(loc)) => match trs_client::chat_frame::death_texts(loc, &inter38, snap.ui.lost_coins, snap.ui.respawn_timer) {
                                Ok(t) => Some(t),
                                Err(e) => {
                                    trs_client::debug_eprintln!("[client] death texts: {e}");
                                    None
                                }
                            },
                            _ => None,
                        };
                        let text = trs_ui::textdraw::TextInput { pulse: hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour), mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], glyph_time: snap.world.global_time_wrapped_hourly as f32 };
                        let opened = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok();
                        match trs_client::chat_frame::draw_death(&mut ui_batch, &fonts, &mut chat.death, snap, p.as_ref(), texts.as_ref(), [hud_screen.width, hud_screen.height], &text, input.as_ref().is_some_and(|h| h.last_words().0 & terraria_rs::sim::input::IN_JUMP != 0)) {
                            // The respawn skip is an out event (kind 13); the jump edge is the harness's `IN_JUMP` word (10a.11).
                            Ok(out) => {
                                let allowed = snap.ui.local_flags & terraria_rs::sim::snapshot::UI_LOCAL_SKIP_ALLOWED != 0;
                                if let Some(rec) = trs_client::senders::respawn_skip_from_out(&out, allowed) {
                                    inv_route.queue.push(rec);
                                }
                            }
                            Err(e) => trs_client::debug_eprintln!("[client] death text: {e:?}"),
                        }
                        if opened {
                            let _ = ui_batch.end();
                        }
                    }
                    true
                }
                "Vanilla: NPC / Sign Dialog" => {
                    talk_options.clear();
                    let picked = talk_pick.take();
                    if let (true, Some(fonts), Some(snap)) = (ui_bridge.ready(), ui_bridge.fonts(), snap_now) {
                        let talk = snap.ui.talk_npc;
                        let sign = snap.ui.sign_index;
                        // A sign's text is whole in its own field, and one's own while it is being written.
                        let reads = sign != -1 && talk == -1;
                        let said = if reads { &snap.ui.sign_text.bytes } else { &snap.ui.npc_chat_text.bytes };
                        let text_u16 = match game_text.sign_text(sign) {
                            Some(t) if reads => t.to_vec(),
                            _ => trs_client::chat_frame::npc_chat_u16(said),
                        };
                        if trs_client::chat_frame::npc_gate(text_u16.is_empty(), sign != -1) && !inv_state.chest.rename.active {
                            let text = trs_ui::textdraw::TextInput { pulse: hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour), mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], glyph_time: snap.world.global_time_wrapped_hourly as f32 };
                            let choices = match &craft_inter {
                                Some(inter) if reads => game_text.sign_choices(inter),
                                _ => trs_client::chat_frame::choices_from_host(sim.as_ref().and_then(|s| s.npc_choices())),
                            };
                            let of = |o: trs_ui::menu::PortraitPreference| match o {
                                trs_ui::menu::PortraitPreference::Detailed => trs_ui::npc_chat_portrait::PortraitOption::Detailed,
                                trs_ui::menu::PortraitPreference::CloseUp => trs_ui::npc_chat_portrait::PortraitOption::CloseUp,
                                trs_ui::menu::PortraitPreference::FullBodyRetro => trs_ui::npc_chat_portrait::PortraitOption::FullBodyRetro,
                                trs_ui::menu::PortraitPreference::Disabled => trs_ui::npc_chat_portrait::PortraitOption::Disabled,
                            };
                            let talked = snap.entities.iter().find(|e| e.kind == terraria_rs::sim::snapshot::SNAP_NPC && e.index == talk);
                            let given: Vec<u16> = talked.map(|e| { let n = e.given_name; n[..(e.given_name_len as usize).min(n.len())].to_vec() }).unwrap_or_default();
                            let kind = trs_client::chat_frame::talk_npc_own(snap, talk);
                            let name: Vec<u16> = if given.is_empty() {
                                loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.lang.npc_name(&loc.manager, kind).value(&loc.manager.globals).ok()).unwrap_or_default().encode_utf16().collect()
                            } else {
                                given
                            };
                            let mut preference = of(options.settings().portrait_preference);
                            // There is no portrait of a mod's townsperson who has a picture of his own: he is drawn himself.
                            if preference == trs_ui::npc_chat_portrait::PortraitOption::Detailed && terraria_rs::item::modded::npc(kind).is_some_and(|n| !n.image.is_empty()) {
                                preference = trs_ui::npc_chat_portrait::PortraitOption::FullBodyRetro;
                            }
                            // The two older looks draw the townsperson itself, from its picture in the bestiary.
                            let mut figure = Vec::new();
                            if matches!(preference, trs_ui::npc_chat_portrait::PortraitOption::CloseUp | trs_ui::npc_chat_portrait::PortraitOption::FullBodyRetro) && kind > 0 {
                                if let (Some(p), Some(v), Some(node)) = (bestiary_pictures.as_mut(), world.as_ref(), Some(0)) {
                                    let slot = trs_ui::bestiary_screen::PictureSlot { node, npc: kind, size: [96.0, 96.0], portrait: false, hovered: false };
                                    figure = p.draw(&[slot], 0, v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id)).pop().unwrap_or_default();
                                }
                            }
                            let facts = trs_client::chat_frame::NpcChatFacts {
                                portrait: trs_client::chat_frame::PortraitFacts {
                                    preference,
                                    name: &name,
                                    variant: talked.map(|e| e.town_variant),
                                    lycantrope: snap.world.day_time == 0 && (snap.world.event_flags & terraria_rs::sim::snapshot::SNAP_EVENT_BLOOD_MOON != 0 || snap.world.moon_phase == 0),
                                    ui_scale: hud_screen.ui_scale,
                                    figure: &figure,
                                },
                                text: &text_u16,
                                talk_npc: talk,
                                sign_index: sign,
                                npc_type: trs_client::chat_frame::talk_npc_type(snap, talk),
                                screen_width: hud_screen.width,
                                mouse: [hud_screen.mouse[0] as i32, hud_screen.mouse[1] as i32],
                                mouse_text_color: text.pulse,
                                text_input: text.clone(),
                                mouse_left: hud_screen.mouse_left,
                                mouse_left_release: hud_screen.mouse_left_release,
                                time_hourly: snap.world.global_time_wrapped_hourly as f32,
                                g_fade: visual_host.g_fade,
                                disco: visual_host.disco.map(i32::from),
                                choices: &choices,
                            };
                            let opened = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok();
                            match trs_client::chat_frame::draw_npc_chat(&mut ui_batch, ui_bridge.assets(), &fonts, &mut chat.npc, &facts) {
                                // Plan 72 10a.7 item 4: a clicked choice queues kind 27 with its registry index.
                                Ok(out) => {
                                    // The NPC dialog's box takes the mouse (`player.mouseInterface`): the host's use-item gate while it is open.
                                    frame_mouse_interface |= out.mouse_interface;
                                    if let (true, Some(rect)) = (reads && game_text.on_sign(), out.rect) {
                                        let (lines, amount) = trs_ui::npc_chat_panel::wrap_text(&fonts, &text_u16);
                                        let m = ((i32::from(text.pulse) * 2 + 255) / 3) as u8;
                                        let caret = trs_ui::npc_chat_sign::SignCaretIn { edit_sign: true, text_origin: [rect[0] as f32 + 20.0, rect[1] as f32 + 20.0], lines: &lines, amount, composition: None, ime_color: [255; 4], text_color: [m; 4] };
                                        if let Err(e) = trs_ui::npc_chat_sign::draw_sign_caret(&mut ui_batch, &fonts, &mut game_text.caret, &caret) {
                                            trs_client::debug_eprintln!("[client] sign caret: {e:?}");
                                        }
                                    }
                                    if let Some(b) = &out.buttons {
                                        talk_options.extend(choices.iter().zip(&b.rects).map(|(c, r)| (c.kind, *r)));
                                    }
                                    // The keyboard alone: the letter of an option stands before it.
                                    for (key, thing) in keyboard_mode.hints().iter().filter(|h| matches!(h.1.what, trs_client::keyboard_mode::What::Talk(_))) {
                                        let at = [thing.corner[0] - 11.0, thing.at[1]];
                                        if let Err(e) = trs_client::inventory_layer::draw_label(&mut ui_batch, ui_bridge.assets().get("Images/MagicPixel"), &fonts, at, key, [255, 231, 69, 255]) {
                                            trs_client::debug_eprintln!("[client] the letters of the talk: {e:?}");
                                        }
                                    }
                                    let picked = picked.filter(|k| choices.iter().any(|c| c.kind == *k));
                                    if let Some(kind) = out.buttons.as_ref().and_then(|b| b.interact).map(|i| i.1).or(picked) {
                                        if reads {
                                            let asked = game_text.sign_click(kind, sign, &text_u16);
                                            client_actions.extend(asked.actions);
                                            if let Some(a) = audio.as_mut() {
                                                a.queue_fx(asked.sounds.into_iter().map(|n| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(n))));
                                            }
                                        } else {
                                            trs_client::click_router::route_npc_interact(kind, &mut inv_route.queue);
                                        }
                                    }
                                }
                                Err(e) => trs_client::debug_eprintln!("[client] NPC chat: {e:?}"),
                            }
                            if opened {
                                let _ = ui_batch.end();
                            }
                        }
                    }
                    true
                }
                "Vanilla: Fancy UI" => {
                    // Plan 72, 10a.9c: the emote menu state (the same layer): its update (scrollbar, hovers, clicks) and the picks
                    // as kind 20 (`window_open` true: the menu is open when `MakeLocalPlayerEmote` runs).
                    if let (true, true) = (ui_bridge.ready(), emote.is_open()) {
                        let mouse = [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32];
                        let unlocks = snap_now.map_or(trs_ui::emote_menu::EmoteUnlocks::default(), |s| trs_client::emote_client::unlocks_from_flags(s.world.event_flags, &sim.as_ref().and_then(|s| s.looks()).map_or(Default::default(), |l| l.own)));
                        let lookup = |k: &str| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok()).unwrap_or_default();
                        let outs = emote.update(mouse, hud_screen.mouse_left, hud_screen.mouse_left_release, &lookup);
                        for o in &outs {
                            if let Some(rec) = trs_client::senders::emote_pick_from_out(o, true, &unlocks) {
                                inv_route.queue.push(rec);
                            }
                        }
                        let pulse = hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour);
                        let drawn = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).and_then(|_| {
                            let r = emote.draw(mouse, hud_screen.mouse_left, pulse, &mut ui_batch);
                            ui_batch.end().and(r)
                        });
                        if let Err(e) = drawn {
                            trs_client::debug_eprintln!("[client] emote menu: {e:?}");
                        }
                        // Plan 72, 10a.10 (mouse text producer): the hovered emote's text (`EmoteButton`'s hover), rarity 0, for layer 33.
                        if let Some(t) = emote.mouse_text.clone() {
                            mouse_hover = Some((t, 0));
                            hover_item = None;
                        }
                    }
                    // Plan 72, 10a.9b: `DrawInterface_12_IngameFancyUI` for the bestiary state: the screen's update (the mouse, the
                    // clicks, the out events) and then its draw. The bars, the mouse over and the cursor of `IngameFancyUI.Draw` are not run.
                    if let (true, true) = (ui_bridge.ready(), bestiary.is_open()) {
                        let mouse = [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32];
                        let b_lookup = |k: &str| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok()).unwrap_or_default();
                        bestiary.update(mouse, hud_screen.mouse_left, hud_screen.mouse_right, ui_bridge.assets(), &b_lookup);
                        // The bestiary's own Back closes the screen and sets `playerInventory` (`IngameFancyUI.Close`).
                        if bestiary.take_inventory_open() {
                            inventory.fancy_closed();
                        }
                        // Plan 72, 10a.9 round 4 item 4: the bestiary's hovers feed layer 33: the progress and stat texts (`MouseText(text, 0, 0)`)
                        // and an item line's item (`Main.HoverItem`; its name only: the item tooltip needs `Item.SetDefaults`, whose registry
                        // inputs the client does not hold, so the rarity colour and the tooltip lines are owed).
                        if let Some(t) = bestiary.mouse_text.clone() {
                            mouse_hover = Some((t, 0));
                            hover_item = None;
                        } else if let (Some((id, notes)), Some(loc)) = (bestiary.hover_item.clone(), loader.as_ref().and_then(|l| l.localization.as_ref())) {
                            // `Main.HoverItem = _infoDisplayItem.Clone()` (SetDefaults(id)) and `MouseText("", 0, 0)`: the tooltip draws; the text
                            // stays valid for the cache.
                            if let Some(rec) = trs_client::item_defaults::defaults_for(id) {
                                let (expert, rare) = (rec.expert, rec.rare);
                                let name = trs_ui::item_lines::LineText::hover_name(&trs_client::item_tooltip_client::LocText { loc }, &rec, 1);
                                mouse_hover = Some((name, if expert != 0 { -12 } else { rare }));
                                hover_item = Some(rec);
                                hover_notes = (!notes.is_empty()).then_some(notes);
                            }
                        }
                        let pulse = hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour);
                        if let (Some(p), Some(v), Some(s)) = (bestiary_pictures.as_mut(), world.as_ref(), bestiary.screen.as_mut()) {
                            let slots = s.picture_slots();
                            let made = p.draw(&slots, frame_ticks as usize, v, (dw, dh), &mut content, &renderer, &|id| renderer.texture_size(id));
                            slots.iter().zip(made).for_each(|(at, sprites)| s.set_picture(at.node, sprites));
                        }
                        let drawn = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).and_then(|_| {
                            let r = bestiary.draw(mouse, hud_screen.mouse_left, pulse, &mut ui_batch);
                            ui_batch.end().and(r)
                        });
                        if let Err(e) = drawn {
                            trs_client::debug_eprintln!("[client] bestiary: {e:?}");
                        }
                    }
                    // Plan 72, 10a.9f: the achievements page opened from the options window (`IngameFancyUI.OpenAchievements`): its
                    // update (the back button closes it) and its draw. The achievement list is not fed yet (the page is empty).
                    if let (true, true) = (ui_bridge.ready(), achievements.is_open()) {
                        if let Some(fonts) = ui_bridge.fonts() {
                            let mouse = [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32];
                            let _ = achievements.update(mouse, hud_screen.mouse_left);
                            if !achievements.is_open() {
                                inventory.fancy_closed();
                            }
                            let pulse = hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour);
                            let drawn = ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).and_then(|_| {
                                let r = achievements.draw(&mut ui_batch, &fonts, mouse, hud_screen.mouse_left, pulse);
                                ui_batch.end().and(r)
                            });
                            if let Err(e) = drawn {
                                trs_client::debug_eprintln!("[client] achievements: {e:?}");
                            }
                        }
                    }
                    page_covers = emote.is_open() || bestiary.is_open() || achievements.is_open();
                    true
                }
                "Vanilla: Mouse Text" => {
                    // Layer 33 (`DrawInterface_33_MouseText`): the hover name sets the cache, then the ruler and instrument texts.
                    if let (true, Some(fonts), Some(snap)) = (ui_bridge.ready(), ui_bridge.fonts(), snap_now) {
                        let facts = trs_client::mouse_text_client::mouse_text_facts(snap, &text_screen, mouse_hover.clone());
                        let mut layer = mouse_text.layer_in(&facts);
                        layer.opaque_box = options.settings().opaque_box_behind_tooltips;
                        let own = sim.as_ref().and_then(|s| s.looks()).map_or(Default::default(), |l| l.own);
                        if let Some((p, row)) = trs_client::hud_inputs::local_player(&snap.players, &snap.entities) {
                            let acc = p.builder_acc_status[0] as i32;
                            layer.ruler = trs_ui::mouse_text::RulerIn { on: own.ruler_line, builder_acc0: acc, spectating: p.spectating, velocity: [row.velocity_x, row.velocity_y], values: marks.ruler_values };
                            (layer.instrument.ruler_builder, layer.instrument.music_dist) = (own.ruler_line && acc == 0, own.music_dist);
                            layer.instrument.cursor_item_icon_id = sim.as_ref().and_then(|s| s.interact()).map_or(0, |f| f.cursor_icon_id);
                            layer.instrument.selected_item_type = trs_client::inventory_layer::phase_table(snap).and_then(|t| t.inventory.get(p.selected_item.max(0) as usize).map(|s| s.item.type_)).unwrap_or(0);
                        }
                        let pulse = hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour);
                        let input = trs_ui::textdraw::TextInput { pulse, mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], glyph_time: snap.world.global_time_wrapped_hourly as f32 };
                        let resolve = |k: &str| loader.as_ref().and_then(|l| l.localization.as_ref()).and_then(|loc| loc.manager.get_text_value(k).ok()).unwrap_or_default();
                        if let Err(e) = mouse_text.draw_layer(&mut ui_batch, &fonts, &input, &layer, &resolve, hud_screen.ui_scale) {
                            trs_client::debug_eprintln!("[client] mouse text: {e:?}");
                        }
                    }
                    true
                }
                "Vanilla: Mouse Over" => {
                    // `DrawMouseOver` (Main.cs 43773-43892): the dropped item and player hovers and `HoverOverNPCs`, writing the cache.
                    if let (true, Some(fonts), Some(snap)) = (ui_bridge.ready(), ui_bridge.fonts(), snap_now) {
                        if let (Some((p, row)), Some(loc)) = (trs_client::hud_inputs::local_player(&snap.players, &snap.entities), loader.as_ref().and_then(|l| l.localization.as_ref())) {
                            let zoom = hud_screen.zoom.max(0.01);
                            let tl = hud_screen.camera; // the view's top left (`Effects::screen`)
                            let mouse_world = [tl[0] + raw_screen.mouse[0] as f32 / zoom, tl[1] + raw_screen.mouse[1] as f32 / zoom];
                            let assets = ui_bridge.assets();
                            let size_of = |ty: i32| {
                                let t = assets.get(&format!("Images/Item_{ty}"));
                                [t.size[0] as i32, t.size[1] as i32]
                            };
                            let drops = trs_client::hover_client::world_drops(snap, &size_of);
                            let others = trs_client::hover_client::other_players(snap);
                            // The rows carry `netID`; the sheet is the base type's (`NPCID.FromNetId`: -3 is NPC_1). A negative id
                            // asked for `Images/NPC_-3`, which does not exist (10b-0a).
                            let npc_tex_size = |ty: i32| {
                                let ty = trs_client::npcs::type_of_net_id(ty);
                                let t = assets.get(&format!("Images/NPC_{ty}"));
                                [t.size[0] as i32, t.size[1] as i32]
                            };
                            let rows = trs_client::hover_client::npc_rows(snap, &hover_state, &npc_tex_size);
                            let text = trs_client::item_tooltip_client::LocText { loc };
                            let pvp = loc.manager.get_text_value("Game.PvPFlag").unwrap_or_default();
                            let pulse = hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour);
                            let in_ui = trs_client::inventory_layer::grid_box_hit([hud_screen.mouse[0] as i32, hud_screen.mouse[1] as i32], false) && host_inventory_open;
                            let region = trs_client::hover_client::world_region([row.x, row.y], [row.width, row.height], trs_client::hover_client::TILE_RANGE);
                            let type_name = |ty: i32| loc.lang.npc_name(&loc.manager, ty).value(&loc.manager.globals).unwrap_or_default();
                            let mouse_i = [mouse_world[0] as i32, mouse_world[1] as i32];
                            let stage_in = trs_ui::npc_hover::NpcHoverIn {
                                npcs: &rows,
                                mouse: mouse_i,
                                world_region: region,
                                smart_showing_genuine: false,
                                smart_npc: -1,
                                player_dead: p.dead != 0,
                                stinky: snap.ui.local_flags & terraria_rs::sim::snapshot::UI_LOCAL_STINKY != 0,
                                mouse_interface: in_ui,
                                owns_651: snap.ui.owned_651 > 0,
                                detect_creature: snap.ui.local_flags & terraria_rs::sim::snapshot::UI_LOCAL_DETECT_CREATURE != 0,
                                mouse_right: hud_screen.mouse_right,
                                npc_chat_release,
                                using_gamepad: false,
                                talk_npc: snap.ui.talk_npc,
                                tile_interaction_happened: false,
                                type_name: &type_name,
                            };
                            let stage = |mt: bool| trs_ui::npc_hover::hover_over_npcs(&stage_in, mt);
                            let input_in = trs_ui::mouse_over::MouseOverIn {
                                mouse: [hud_screen.mouse[0] as i32, hud_screen.mouse[1] as i32],
                                mouse_world,
                                screen: [hud_screen.width, hud_screen.height],
                                my_index: p.index,
                                mouse_text: mouse_text.state.cache.is_valid,
                                mouse_interface: in_ui,
                                opaque_box: options.settings().opaque_box_behind_tooltips,
                                mouse_text_color: pulse,
                                world_items: &drops,
                                players: &others,
                                sign_hover: snap.ui.chat().hover_sign_index().map_or(-1, |i| i as i32),
                                sign_text: std::str::from_utf8(&snap.ui.chat().hover_sign_text().bytes).ok(),
                                text: &text,
                                pvp_flag: &pvp,
                            };
                            let out = trs_ui::mouse_over::plan_mouse_over(&fonts, &input_in, &stage);
                            if let Some(h) = &out.hover_text {
                                mouse_text.state.cache.set(Some(h.text.as_str()), None, h.rare, h.diff, trs_ui::mouse_text::Hacked::NONE, false);
                            }
                            // The sign tooltip (Main.cs 43843-43890): the opaque box when on, the lines four-way bordered in black.
                            if let Some(sb) = &out.sign {
                                if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                                    if let Some((rect, c)) = sb.bg {
                                        let _ = trs_ui::item_tooltip::draw_inv_bg(&mut ui_batch, assets, rect, c);
                                    }
                                    for (k, line) in sb.lines.iter().enumerate() {
                                        let _ = trs_ui::textdraw::draw_border_string_four_way(&mut ui_batch, &fonts, trs_ui::textdraw::FontId::MouseText, line, sb.origin[0], sb.origin[1] + (k as f32) * 30.0, sb.text_color, [0, 0, 0, 255], [0.0, 0.0], 1.0);
                                    }
                                    let _ = ui_batch.end();
                                }
                            }
                            hovering_npc = out.npc.hovering_over_npc;
                            if out.npc.npc_chat_release_clear {
                                npc_chat_release = false;
                            }
                            if let Some(click) = out.npc.pending_click {
                                // `SetTalkNPC` and the elder slime's free (kinds 14 and 15): the facts words of the click frame.
                                let slot = match click {
                                    trs_ui::mouse_over::NpcClick::Talk(i) | trs_ui::mouse_over::NpcClick::ElderSlimeFree(i) => i,
                                };
                                let r = rows.get(slot.max(0) as usize);
                                let in_reach = r.is_some_and(|r| {
                                    let (w, h) = (r.size[0], r.size[1]);
                                    region[0] < r.position[0] as i32 + w && (r.position[0] as i32) < region[0] + region[2] && region[1] < r.position[1] as i32 + h && (r.position[1] as i32) < region[1] + region[3]
                                });
                                let shimmer = r.is_some_and(|r| r.shimmer_transparency > 0.0);
                                let rec = match click {
                                    trs_ui::mouse_over::NpcClick::Talk(_) => trs_client::senders::npc_talk_from_click(
                                        click,
                                        terraria_rs::player::npc_talk_cmd::TalkWord { hovered: true, click: true, in_reach, smart_this: false, owned_651: snap.ui.owned_651 > 0, talking_this: snap.ui.talk_npc == slot, shimmer_transparent: shimmer },
                                    ),
                                    trs_ui::mouse_over::NpcClick::ElderSlimeFree(_) => trs_client::senders::elder_slime_free_from_click(
                                        click,
                                        terraria_rs::player::elder_slime_free_cmd::FreeWord { hovered: true, click: true, talking_this: snap.ui.talk_npc == slot, has_slime: false, shimmer_transparent: shimmer },
                                    ),
                                };
                                if let Some(rec) = rec {
                                    inv_route.queue.push(rec);
                                }
                            }
                        }
                    }
                    true
                }
                "Vanilla: Mouse Item / NPC Head" => {
                    // Layer 38 (`DrawInterface_38_MouseCarriedObject`): the carried item, else the NPC picked on the housing page.
                    if let (true, Some(h), Some(fonts), Some(t)) = (ui_bridge.ready(), hotbar_frame.as_ref(), ui_bridge.fonts(), snap_now.and_then(trs_client::inventory_layer::phase_table)) {
                        let mouse = [hud_screen.mouse[0] as i32 as f32, hud_screen.mouse[1] as i32 as f32];
                        let text = trs_ui::textdraw::TextInput { pulse: h.frame.mouse_text_colour, mouse, glyph_time: h.glyph_time };
                        let item = trs_ui::slot::InvItem { item: t.carried.item, color: t.carried.color, animated: trs_client::hud_inputs::item_animated(t.carried.item.type_) };
                        if !t.carried.is_air() && ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                            let glow = inv_state.crafting_glow.get_glow(t.carried.item.type_);
                            let drawn = trs_ui::slot::draw_carried_item(&mut ui_batch, ui_bridge.assets(), &fonts, &h.frame, &item, mouse, hud.cursor.scale, glow, options.settings().flashy_effects_interface, &text);
                            let _ = ui_batch.end();
                            if let Err(e) = drawn {
                                trs_client::debug_eprintln!("[client] carried item: {e:?}");
                            }
                        }
                    }
                    if let (true, Some(snap), Some(f)) = (ui_bridge.ready(), snap_now, sim.as_ref().and_then(|s| s.town())) {
                        let air = trs_client::inventory_layer::phase_table(snap).map_or(true, |t| t.carried.item.type_ == 0 || t.carried.item.stack == 0);
                        if !host_inventory_open {
                            inv_state.equip_page = 0;
                        }
                        if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                            let drawn = town_client.draw_carried(&mut ui_batch, ui_bridge.assets(), f, &hud_screen, host_inventory_open, air, last_aim.world);
                            let _ = ui_batch.end();
                            match drawn {
                                Ok(o) => apply_town_out(o, &mut mouse_hover, &mut frame_mouse_interface, &mut audio, &mut inv_route),
                                Err(e) => trs_client::debug_eprintln!("[client] carried NPC: {e:?}"),
                            }
                        }
                    }
                    true
                }
                "Vanilla: Interact Item Icon" => {
                    // Layer 40 (`DrawInterface_40_InteractItemIcon`): the host's cursor icon (interact feed, kind 0x94) or the held item's
                    // cached icon. The cache time steps per drawn frame (`ItemIconCacheVerification`), set per host tick.
                    if let (true, Some(snap)) = (ui_bridge.ready(), snap_now) {
                        let feed = sim.as_ref().and_then(|s| s.interact()).cloned().unwrap_or_default();
                        let mouse_f = [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32];
                        for id in sim.as_ref().map_or(&[][..], |s| s.events()).iter().filter_map(|e| e.icon_cache) {
                            interact_cache.update(id, mouse_f);
                        }
                        if let (Some((p, _)), Some(t)) = (trs_client::hud_inputs::local_player(&snap.players, &snap.entities), trs_client::inventory_layer::phase_table(snap)) {
                            if let Some(sel) = t.inventory.get(p.selected_item.max(0) as usize) {
                                interact_cache.verify(mouse_f, sel.item.type_);
                                let assets = ui_bridge.assets();
                                let size_of = |ty: i32| {
                                    let size = assets.get(&format!("Images/Item_{ty}")).size.map(|v| v as i32);
                                    if trs_client::hud_inputs::item_animated(ty) {
                                        let f = trs_ui::slot::animation_frame(ty, 0, size);
                                        [f[2], f[3]]
                                    } else {
                                        size
                                    }
                                };
                                let env = trs_ui::interact_icon::ItemLightEnv { ess_scale: p.held_ess_scale, g_fade: visual_host.g_fade, disco: visual_host.disco.map(i32::from), item_ticks: snap.world.tick };
                                let inv: Vec<terraria_rs::item_record::ItemRecord> = t.inventory.iter().map(|s| s.item).collect();
                                let carried_air = t.carried.is_air();
                                let own = sim.as_ref().and_then(|s| s.looks()).map_or(Default::default(), |l| l.own);
                                let input = trs_ui::interact_icon::InteractIn {
                                    mouse: [hud_screen.mouse[0] as i32, hud_screen.mouse[1] as i32],
                                    hovering_npc,
                                    mouse_interface: frame_mouse_interface,
                                    inventory: &inv,
                                    selected: p.selected_item.max(0) as usize,
                                    selected_color: sel.color,
                                    held_display: if own.held_shown != 0 { own.held_shown } else { sel.item.type_ },
                                    cursor_item_icon_id: feed.cursor_icon_id,
                                    cursor_item_icon_push: feed.cursor_icon_push,
                                    cursor_item_icon_reversed: feed.cursor_icon_reversed,
                                    cursor_item_icon_enabled: feed.cursor_icon_enabled,
                                    cursor_item_icon_text: &feed.cursor_icon_text,
                                    mouse_item_air: carried_air,
                                    mouse_item_type: if carried_air { 0 } else { t.carried.item.type_ },
                                    cache_time: interact_cache.time,
                                    cache_item_id: interact_cache.item,
                                    cursor_scale: hud.cursor.scale,
                                    wand_ammo: (own.wand_uses != 0).then(|| terraria_rs::item_record::ItemRecord { type_: own.wand_uses, stack: 1, ..Default::default() }),
                                    draw_hitbox: &size_of,
                                };
                                if ui_batch.begin(trs_render::Blend::Alpha, trs_render::SpriteSampler::Linear, Some(trs_ui::layer_driver::ui_matrix(hud_screen.ui_scale))).is_ok() {
                                    match trs_ui::interact_icon::draw_interact_icon(&mut ui_batch, assets, &env, &input) {
                                        Ok(out) => {
                                            if let Some(text) = out.cursor_text {
                                                mouse_text.state.cache.set(Some(text.as_str()), None, 0, 0, trs_ui::mouse_text::Hacked::NONE, false);
                                            }
                                        }
                                        Err(e) => trs_client::debug_eprintln!("[client] interact icon: {e:?}"),
                                    }
                                    let _ = ui_batch.end();
                                }
                            }
                        }
                    }
                    true
                }
                "Vanilla: Hotbar" => {
                    if let (true, Some(f), Some(fonts)) = (ui_bridge.ready(), hotbar_frame.as_ref(), ui_bridge.fonts()) {
                        match trs_client::hud::draw_hotbar_layer(&mut hud, &mut ui_batch, ui_bridge.assets(), &fonts, f, &hud_screen) {
                            // Plan 72, 10a.6 item 2 (kind 24): a hotbar click the layer accepted is queued as `HOTBAR_SELECT`; the host
                            // applies it at 10a.11 (the queue is not read yet, so nothing changes in the running client).
                            Ok(out) => {
                                frame_mouse_interface |= out.mouse_interface;
                                trs_client::click_router::route_hotbar_click(out.change_item, f.hb_locked, &mut inv_route.queue);
                                // The hotbar's hover (`GUIHotbarDrawInner`, Main.cs 44538-44548: `hoverItemName` with the stack, and
                                // `rare`) feeds layer 33. It does not set `HoverItem`, so vanilla shows the name only, never the tooltip
                                // (10b-0a: the port opened the full tooltip here).
                                if let Some(n) = out.hover_name.clone() {
                                    mouse_hover = Some((n, out.hover_rare.unwrap_or(0)));
                                }
                            }
                            Err(e) => trs_client::debug_eprintln!("[client] hotbar: {e:?}"),
                        }
                    }
                    true
                }
                _ => true,
            },
            &mut |_m| {},
            1.0,
        );
        // `DrawPendingMouseText` (Main.cs 45872, after the chain): the box when layer 33 validated the cache, then the cursor again.
        if ui_frame.pending_mouse_text {
            if let (true, Some(fonts), Some(snap)) = (ui_bridge.ready(), ui_bridge.fonts(), snap_now) {
                if let Some((p, _)) = trs_client::hud_inputs::local_player(&snap.players, &snap.entities) {
                    let mut facts = trs_client::mouse_text_client::mouse_text_facts(snap, &text_screen, mouse_hover.clone());
                    facts.map_fullscreen = map_client.as_ref().is_some_and(|m| m.view.fullscreen);
                    let cursor_env = trs_client::hud::cursor_env(&hud, &pointer_screen, Some(&p), snap);
                    let pulse = hotbar_frame.as_ref().map_or(0, |h| h.frame.mouse_text_colour);
                    let input = trs_ui::textdraw::TextInput { pulse, mouse: [hud_screen.mouse[0] as f32, hud_screen.mouse[1] as f32], glyph_time: snap.world.global_time_wrapped_hourly as f32 };
                    // The item tooltip (`Main.HoverItem`, round 4 item 4): the lines' inputs from the snapshot's UI section and the strings.
                    let hover_rec = hover_item.filter(|i| i.type_ > 0 && i.stack > 0);
                    facts.hover_item_type = hover_rec.map_or(0, |i| i.type_);
                    let tip_loc = loader.as_ref().and_then(|l| l.localization.as_ref());
                    let tip_inv = trs_client::inventory_layer::phase_table(snap);
                    let line_text = tip_loc.map(|loc| trs_client::item_tooltip_client::LocText { loc });
                    let tip_parts = match (tip_loc, hover_rec, tip_inv.as_ref()) {
                        (Some(loc), Some(rec), Some(inv)) => {
                            let held = inv.inventory.get(p.selected_item.max(0) as usize).map(|s| s.item);
                            let npc_shop = snap.container.npc_shop;
                            let diff = snap.ui.players.first().map_or(0, |s| s.difficulty);
                            let mut env = trs_client::item_tooltip_client::line_env(snap, &rec, held.map_or(0, |h| h.crit), held.map_or(0, |h| h.type_), p.stealth, npc_shop, trs_ui::item_lines::Loadout::Outside, diff);
                            env.bestiary_notes = hover_notes.clone();
                            // Item 6 (hover facts frame): the armour set text of a set piece, and the Journey sacrifice counts.
                            env.armor_set_text = hover_state.sets.get(&{ rec.type_ }).map(|s| {
                                if { rec.worn_armor } == 0 { trs_ui::item_lines_part3::SetBonusText { text: s.single.clone(), complete: false } } else { trs_ui::item_lines_part3::SetBonusText { text: s.worn.clone(), complete: s.complete } }
                            });
                            if diff == 3 {
                                env.sacrifice = match creative.research().iter().find(|r| r.item as i32 == rec.type_) {
                                    Some(r) => trs_ui::item_lines_part3::Sacrifice::Numbers(trs_ui::item_lines_part3::SacrificeIn { have: r.have, needed_total: r.needed, teammate_unlock: None }),
                                    None => trs_ui::item_lines_part3::Sacrifice::NotASacrifice,
                                };
                            }
                            let (price_adjust, discount) = sim.as_ref().and_then(|s| s.hair()).map_or((1.0, false), |h| (h.price_adjust, h.discount_available));
                            Some((env, trs_client::item_tooltip_client::shop_in_priced(&rec, npc_shop, price_adjust, discount), trs_client::item_tooltip_client::shop_text(loc)))
                        }
                        _ => None,
                    };
                    // The buff tooltip's banner part (`bannerMouseOver` with the 147 banner buff): the banner names are owed (the banner
                    // block's NPC names are not read here), so the list is empty and only the ellipsis is known.
                    let ellipsis = tip_loc.and_then(|loc| loc.manager.get_text_value("UI.Ellipsis").ok()).unwrap_or_default();
                    let no_names: Vec<String> = Vec::new();
                    let buff_in = trs_ui::buff_tooltip::BuffIn { banner_mouse_over: buff_hover_type == 147, names: &no_names, ellipsis: &ellipsis };
                    let extras = match (&tip_parts, &line_text, &hover_rec) {
                        (Some((env, shop, shop_text)), Some(text), Some(rec)) => trs_ui::mouse_text::BoxExtras {
                            hover_item: Some(trs_ui::mouse_text::HoverItemIn { item: rec, line_env: env, text, shop, shop_text, opaque_box: options.settings().opaque_box_behind_tooltips, crafting_line: recipe_missing.as_deref() }),
                            buff: Some(buff_in),
                        },
                        _ => trs_ui::mouse_text::BoxExtras { hover_item: None, buff: Some(buff_in) },
                    };
                    match mouse_text.draw_pending(&mut ui_batch, ui_bridge.assets(), &fonts, &facts, &cursor_env, &hud.cursor, &input, hud_screen.ui_scale, &extras) {
                        Ok(_) => {}
                        Err(trs_ui::mouse_text::MouseTextError::Blocked(what)) => {
                            // The item and buff tooltips are not ported (owed, 8e1c and 8e1g); the box is skipped and named once.
                            if !std::mem::replace(&mut blocked_named, true) {
                                trs_client::debug_eprintln!("[client] mouse text: {what} not ported, the box is skipped");
                            }
                        }
                        Err(e) => trs_client::debug_eprintln!("[client] mouse text: {e:?}"),
                    }
                }
            }
        }
        // `Main.DrawFPS`, over everything.
        if let (true, Some(fonts)) = (options.settings().show_fps, ui_bridge.fonts()) {
            if let Err(e) = fps.draw(&mut ui_batch, &fonts, &hud_screen, false) {
                trs_client::debug_eprintln!("[client] fps: {e:?}");
            }
        }
        // The map's sounds of this frame (`PlaySound` ids of the fullscreen block and the overlay), queued after the draw.
        if let Some(a) = &mut audio {
            if !map_sounds.is_empty() {
                a.queue_fx(map_sounds.drain(..).map(|id| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(id as i32))).collect::<Vec<_>>());
            }
        }
        // Plan 72, 10a.9b: the bestiary's sounds go to the audio driver (taken every frame), and the search box starts or stops
        // the OS text input when it opens or closes (its update can open it during the layer draw).
        let bestiary_fx = bestiary.take_fx();
        if let Some(a) = audio.as_mut() {
            a.queue_fx(bestiary_fx);
        }
        // Plan 72, 10a.9c: the emote menu's sounds (its hovers, the pick and the close).
        let emote_fx = emote.take_fx();
        if let Some(a) = audio.as_mut() {
            a.queue_fx(emote_fx);
        }
        // Plan 72, 10a.9e: the creative page's sounds (the toggle's sound 12 and its hovers).
        let creative_fx = creative.take_fx();
        if let Some(a) = audio.as_mut() {
            a.queue_fx(creative_fx);
        }
        // Plan 72, 10a.9f: the options window's sounds (open 10, close 11, the button's 12) and the achievements page's.
        let options_fx = options.take_fx();
        let mods_fx = if in_world { menu.take_fx() } else { vec![] };
        let achievements_fx = achievements.take_fx();
        if let Some(a) = audio.as_mut() {
            a.queue_fx(options_fx);
            a.queue_fx(mods_fx);
            a.queue_fx(achievements_fx);
        }
        // Plan 72, 10a.9f: `Main.ToggleFullScreen()` from the window (windowed and fullscreen; the borderless mode is not used).
        if std::mem::take(&mut options_save_settings) || options_save_quit {
            if let Some(f) = &mut settings_file {
                let window = Some(window_save(&platform, mode_from_config || fullscreen_toggled, initial_window, config_window));
                let ok = f.save(options.settings(), window);
                let profiles_ok = menu.controls.save_profile_file(ok);
                eprintln!("[client] settings saved: {ok} (controls profile file: {profiles_ok})");
            }
        }
        if std::mem::take(&mut options_save_quit) && menu_on {
            leave_world = true;
            menu.return_to_title();
            // The world of a server is not saved here.
            if online.is_none() {
                menu.saving();
            }
        }
        if let Some(size) = resolution.take() {
            (menu.state.pending_display.width, menu.state.pending_display.height) = (size[0], size[1]);
            (resolution_asked, window_tell) = (Some(Instant::now()), Some(Instant::now()));
            fullscreen_toggled |= platform.mode() == trs_platform::WindowMode::Fullscreen;
                set_resolution(&mut platform, size);
        }
        if std::mem::take(&mut options_fullscreen) {
            (fullscreen_toggled, window_tell) = (true, Some(Instant::now()));
            toggle_fullscreen(&mut platform);
        }
        if (bestiary.text_input_wanted() || creative.text_input_wanted() || inv_state.crafting_window.text_input_wanted() || inv_state.chest.rename.active || game_text.on_sign() || in_world && (menu.mods.writes() || menu.controls.writes())) != bestiary_text_on {
            bestiary_text_on = !bestiary_text_on;
            if bestiary_text_on {
                platform.start_text_input();
            } else {
                platform.stop_text_input();
            }
        }
        // Plan 72, 10a.12: vanilla's autosave (`autoSave`, every 10 minutes): the host writes the character and the world, the client the map.
        // In someone else's world (`netMode` 1) the character is saved every five minutes, whatever the setting says.
        if autosave_last.elapsed() >= if online.is_some() { autosave_every / 2 } else { autosave_every } {
            autosave_last = Instant::now();
            if options.settings().auto_save || online.is_some() {
                if let Some(s) = &mut sim {
                    s.queue_profile(trs_client::profile_actions::ProfileAction::SaveCharacter);
                }
                if let (Some(mc), Some(f)) = (&map_client, &mut map_save) {
                    f.save(&mc.store);
                }
            }
        }
        layer_frames += 1;
        layer_visits += ui_frame.runs.len() as u64;
        if bridge_on {
            sprites.extend(ui_bridge.finish(&mut ui_batch, &mut content, &mut renderer));
        }
        let clear = match &world {
            Some(v) => [v.sky_color[0] as f32 / 255.0, v.sky_color[1] as f32 / 255.0, v.sky_color[2] as f32 / 255.0, 1.0],
            None => [0.10, 0.14, 0.22, 1.0],
        };
        let misc_draws: Vec<trs_render::MiscDraw> = bg_misc.iter().map(|m| m.draw()).chain(npc_misc.iter().map(|m| m.draw())).chain(proj_misc.iter().map(|m| m.draw())).collect();
        let screen_draws: Vec<trs_render::ScreenDraw> = match (&mut filters, &world) {
            (Some(f), Some(v)) => {
                f.prepare(&mut content, &mut renderer);
                if let Some(fx) = effects.as_mut() {
                    fx.ripples.drain(..).for_each(|at| waves.drop_at(at));
                }
                f.water = waves.frame(v, (dw, dh), sim.as_ref().and_then(|s| s.snapshot()), &mut |k, size, bytes, data| {
                    renderer.set_stream_image(k, size, bytes == 1, data).map_err(|e| eprintln!("[client] waves: {e}")).ok()
                });
                let mut all = f.draws(v, (dw, dh), f.facts.clock);
                all.extend(mod_show.screen(&mut renderer, v, (dw, dh), t.as_secs_f32()));
                all
            }
            _ => Vec::new(),
        };
        renderer.set_view_flip(local_grav_dir != 1.0);
        renderer.set_view_flip_upto(world_sprites);
        let csv_r0 = Instant::now();
        stages.lap("ui");
        stages.drawn("interface", sprites.len());
        stages.covers(&sprites, (dw as f32, dh as f32));
        renderer.set_marks(&stages.marks);
        let status = renderer.render(&Scene { clear_color: clear, sprites: &sprites, misc: &misc_draws, screen: &screen_draws })?;
        stages.lap("render");
        if let (Some(probe), Some(link)) = (pace_probe.as_mut(), sim.as_mut()) {
            let nowp = Instant::now();
            if let Some(prev) = pace_last {
                if let Some(decision) = probe.push((nowp - prev).as_secs_f64() * 1000.0) {
                    eprintln!("[client] pace: {decision:?}");
                    if decision == trs_client::pace::Pace::Limiter {
                        link.set_fps(frame::DEFAULT_LINK_FPS);
                    }
                }
            }
            pace_last = Some(nowp);
        }
        if let Some(w) = frame_csv.as_mut() {
            use std::io::Write;
            let nowc = Instant::now();
            let render_ms = csv_r0.elapsed().as_secs_f64() * 1000.0;
            let dt = csv_last.map_or(0.0, |l| (nowc - l).as_secs_f64() * 1000.0);
            csv_last = Some(nowc);
            let (stick, px, py) = match sim.as_ref().and_then(|s| s.snapshot()).and_then(|sn| trs_client::hud_inputs::local_player(&sn.players, &sn.entities).map(|(_, r)| (sn.world.tick, r.x, r.y))) {
                Some(v) => v,
                None => (0, 0.0, 0.0),
            };
            let ticks = csv_prev_tick.map_or(0, |p| stick.wrapping_sub(p));
            csv_prev_tick = Some(stick);
            let cam = world.as_ref().map_or([0.0; 2], |v| v.camera);
            let _ = writeln!(w, "{loop_frame},{:.3},{dt:.3},{csv_tick_wait:.3},{ticks},{stick},{:.2},{:.2},{px:.2},{py:.2},{render_ms:.3}", start.elapsed().as_secs_f64() * 1000.0, cam[0], cam[1]);
        }
        grab_hook!('main, (dw, dh), world);
        let now = Instant::now();
        // Frame intervals while loading, after the first frame (which includes startup).
        if let (Some(prev), Some(_), None) = (last_frame, content.load_started, content.load_finished) {
            if status == FrameStatus::Rendered {
                let dt = now - prev;
                load.worst = load.worst.max(dt);
                load.count += 1;
                if dt > SPIKE_BUDGET {
                    load.over += 1;
                    eprintln!("[client] slow frame while loading: {:.1} ms", dt.as_secs_f64() * 1000.0);
                }
            }
        }
        last_frame = Some(now);
        if status == FrameStatus::Skipped && (platform.is_minimized() || dw == 0 || dh == 0) {
            // Nothing to draw and no vsync to pace the loop: poll events at 100 Hz instead of spinning.
            std::thread::sleep(Duration::from_millis(10));
        }
        if !slow_frame.is_zero() {
            std::thread::sleep(slow_frame);
        }
        limiter.wait();

        if last_report.elapsed() >= Duration::from_secs(1) {
            let s = renderer.stats();
            eprintln!(
                "[client] {} fps | {}x{} | frames {} skipped {} rebuilds {} | textures {}/{} pages {} uploaded {:.0} MB",
                s.frames - frames_at_report,
                s.width,
                s.height,
                s.frames,
                s.skipped,
                s.swapchain_rebuilds,
                s.textures_ready,
                s.textures,
                s.atlas_pages,
                s.uploaded_bytes as f64 / 1e6
            );
            frames_at_report = s.frames;
            last_report = Instant::now();
        }
    }
    // Plan 72, 10a.12: `Main.SaveSettings` at exit when a setting or the window size changed since the start.
    if let Some(f) = &mut settings_file {
        let window = window_save(&platform, mode_from_config || fullscreen_toggled, initial_window, config_window);
        if *options.settings() != initial_settings || window.write_size || fullscreen_toggled {
            let ok = f.save(options.settings(), Some(window));
            let profiles_ok = menu.controls.save_profile_file(ok);
            eprintln!("[client] settings saved at exit: {ok} (controls profile file: {profiles_ok})");
        }
    }
    // Closed while a game is being written: it is written first.
    if let (Some(done), Some((thread, _))) = (&saving, &opening) {
        while !done.load(std::sync::atomic::Ordering::SeqCst) && !thread.is_finished() {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    // Plan 72, 10a.12: the game is saved on exit, not what runs behind the title menu.
    if in_world {
        if let (Some(mc), Some(f)) = (&map_client, &mut map_save) {
            f.save(&mc.store);
        }
        if let Some(s) = &mut sim {
            save_game(s);
        }
    }
    eprintln!("[client] layers: {layer_frames} frames, {layer_visits} layer visits ({} layers, {} wired)", layers.table().layers().len(), layers.wired_count());
    if ui_bridge_on {
        let r = ui_bridge.report();
        eprintln!(
            "[client] UI bridge: static sheets {}/{} ready, {} failed; fonts ready {}; dynamic sheets ready {}, failed {}, pending {}; ready {}",
            r.static_ready, r.static_total, r.static_failed, r.fonts_ready, r.dynamic_ready, r.dynamic_failed, r.dynamic_pending, ui_bridge.ready()
        );
    }
    if menu_on {
        eprintln!(
            "[menu] exit: frames {} draws {} mode {} sounds {:?} unapplied {:?} missing assets {:?} unresolved keys {:?} hooks skipped {:?} previews {} text skipped {}",
            menu.frames, menu_draws_seen, trs_client::menu_client::mode_label(&menu.state), menu.sounds, menu.unapplied, menu_report.missing_assets, menu.unresolved_keys, menu_report.hooks_skipped, menu_report.previews_skipped, menu_report.text_skipped
        );
    }
    let s = renderer.stats();
    eprintln!(
        "[client] exit: frames {} skipped {} swapchain rebuilds {} sprites dropped {} validation errors {} warnings {}{}",
        s.frames,
        s.skipped,
        s.swapchain_rebuilds,
        s.sprites_dropped,
        s.validation_errors,
        s.validation_warnings,
        if renderer.validation_on() { "" } else { " (validation off)" }
    );
    eprintln!(
        "[client] atlas: {} textures, {} pages, {:.0} MB uploaded, at most {:.2} MB in one frame",
        s.textures,
        s.atlas_pages,
        s.uploaded_bytes as f64 / 1e6,
        s.max_frame_upload as f64 / 1e6
    );
    eprintln!("[client] content: {}", content.report());
    if let Some(n) = &npcs {
        eprintln!("[client] {}", n.report());
    }
    if let Some(p) = &projs {
        eprintln!("[client] {}", p.report());
    }
    if let Some(s) = &sim {
        eprintln!("[client] {}", s.report());
    }
    if sim.is_some() {
        eprintln!("[client] hit feed: {} dust placed, {} gore queued, {} combat texts", hit_counts[0], hit_counts[1], hit_counts[2]);
    }
    if let Some(f) = &tile_feed {
        eprintln!("[client] tile feed: {} tiles applied, {} chunks stale (not refreshed for {} frames)", f.tiles_applied, f.stale_chunks(), trs_client::tile_feed::STALE_FRAMES);
    }
    stages.report();
    if let Some(t) = world.as_ref().map(|v| &v.timings).filter(|t| t.frames > 0) {
        println!("[STAGE] tiles draw: lists {:.3} ms, sprites {:.3} ms on average; {} frames unlike a single thread's", t.lists as f64 / t.frames as f64 / 1e3, t.sprites as f64 / t.frames as f64 / 1e3, t.wrong);
    }
    trs_client::stages::line("graphics card", renderer.card_ms());
    for (what, all) in renderer.card_parts() {
        trs_client::stages::line(&format!("  card: {what}"), all);
    }
    if world_frames > 0 {
        eprintln!(
            "[client] world draw (framing + draw selection + sprites, CPU): mean {:.2} ms, worst {:.2} ms over {} frames, {} sprites last frame",
            world_cpu.as_secs_f64() * 1000.0 / world_frames as f64,
            world_cpu_max.as_secs_f64() * 1000.0,
            world_frames,
            sprites.len()
        );
    }
    if content.load_started.is_some() {
        eprintln!(
            "[client] loading frames: {} drawn, worst {:.1} ms, {} over the {:.1} ms budget{}",
            load.count,
            load.worst.as_secs_f64() * 1000.0,
            load.over,
            SPIKE_BUDGET.as_secs_f64() * 1000.0,
            if load.over == 0 { "" } else { " (FAIL)" }
        );
    }
    drop(renderer);
    Ok((s, load))
}

/// The size a frame is laid out at: the renderer's real back buffer (its swapchain extent), else the window's pixel size. The swapchain
/// takes the surface's size, which the window's size can lag (round 9: a splash that kept its old size after a maximise).
fn view_size(platform: &Platform, renderer: &VulkanRenderer) -> (u32, u32) {
    let s = renderer.stats();
    if s.width > 0 && s.height > 0 {
        (s.width, s.height)
    } else {
        platform.drawable_size()
    }
}

/// A grid of tiles and a few moving blocks: enough to see resizes, frame pacing and blending.
fn test_scene(out: &mut Vec<Sprite>, w: f32, h: f32, t: f32) {
    out.clear();
    let tile = 16.0;
    let ground = (h * 0.7 / tile).floor() * tile;
    let mut x = 0.0;
    while x < w {
        let mut y = ground;
        while y < h {
            let shade = if ((x / tile) as i32 + (y / tile) as i32) % 2 == 0 { 0.42 } else { 0.36 };
            out.push(Sprite::solid(x, y, tile - 1.0, tile - 1.0, [shade, shade * 0.75, shade * 0.45, 1.0]));
            y += tile;
        }
        x += tile;
    }
    for i in 0..8 {
        let phase = t * 0.8 + i as f32 * 0.785;
        let bx = w * 0.5 + phase.cos() * w * 0.3 - 12.0;
        let by = ground - 24.0 - phase.sin().abs() * h * 0.3;
        let c = [(i % 3 == 0) as u8 as f32, (i % 3 == 1) as u8 as f32, (i % 3 == 2) as u8 as f32, 0.75];
        out.push(Sprite::solid(bx, by, 24.0, 24.0, c));
    }
}

/// `TRS_TEST_RESIZE=1`: grow, shrink, minimize and restore the window on a timer, so swapchain rebuilds and skipped
/// frames are exercised.
struct ResizeScript {
    next: usize,
}

impl ResizeScript {
    fn new() -> Self {
        Self { next: 0 }
    }

    fn step(&mut self, p: &mut Platform, t: Duration) {
        const STEPS: [(f32, Action); 11] = [
            (1.0, Action::Size(1600, 900)),
            (2.0, Action::Size(640, 360)),
            (3.0, Action::Size(800, 800)),
            (4.0, Action::Size(1920, 1080)),
            (5.0, Action::Mode(WindowMode::Fullscreen)),
            (6.0, Action::Full(1280, 720)),
            (7.0, Action::Full(1920, 1080)),
            (8.0, Action::Mode(WindowMode::Windowed)),
            (9.0, Action::Size(1280, 720)),
            (10.0, Action::Minimize),
            (11.0, Action::Restore),
        ];
        while let Some(&(at, action)) = STEPS.get(self.next) {
            if t.as_secs_f32() < at {
                break;
            }
            self.next += 1;
            eprintln!("[client] test: {action:?}");
            match action {
                Action::Full(w, h) => {
                    if let Err(e) = p.set_full_size(Some((w, h))) {
                        eprintln!("[client] test: {e}");
                    }
                }
                Action::Size(w, h) => {
                    if let Err(e) = p.request_size(w, h) {
                        eprintln!("[client] test: {e}");
                    }
                }
                Action::Mode(m) => {
                    if let Err(e) = p.set_mode(m) {
                        eprintln!("[client] test: {e}");
                    }
                }
                Action::Minimize => p.minimize(),
                Action::Restore => p.restore(),
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Size(u32, u32),
    /// The picture's size in full screen.
    Full(u32, u32),
    Mode(WindowMode),
    Minimize,
    Restore,
}

/// Applies what a town draw asks for: the hover text, the mouse interface flag, the sounds and the command records.
fn apply_town_out(o: trs_client::town_client::TownOut, hover: &mut Option<(String, i32)>, mouse_interface: &mut bool, audio: &mut Option<trs_client::audio::AudioHarness>, route: &mut trs_client::route_live::LiveRoute) {
    if let Some(t) = o.hover {
        *hover = Some((t, 0));
    }
    *mouse_interface |= o.mouse_interface;
    if let Some(a) = audio {
        a.queue_fx(o.sounds.into_iter().map(|n| trs_client::sound_effects::FxSound::Legacy(trs_client::audio_adapt::ui_sound(n))));
    }
    for r in o.records {
        route.queue.push(r);
    }
}
