//! Plan 71, probe pass E2 (2026-12-17): the Rust dump writers that match `csharp/spike/headless/ProbeE2.cs`.
//!
//! The ignored tests write the same line format as the vanilla probe, into `$TRS_INPUT_DUMP_DIR`:
//! - `lockon.rust.dump`: the lock-on steps (`tick=` lines, compared with `tools/input-check.py`).
//! - `normalize_recip.rust.dump` and `normalize_div.rust.dump`: the `Vector2.Normalize` bit dumps with the two candidate
//!   forms (the reciprocal form of `lock_on.rs` `vnorm`, and a plain division by the length); the vanilla `NORM` lines
//!   are compared with each by `diff`, and the one that matches is the form the port uses.
//!
//! The lock-on environment is the same world as the vanilla fixture: 200 NPC rows, the player, the mouse at (600, 300),
//! the view 1920 by 1200, an empty tile world (both collision reads true), a white light and no gravity flip. The world
//! fixtures are written out in `fixture_npcs` and `fixture_player` below and mirror `ProbeE2.cs` one for one.

use crate::enums::InputMode;
use crate::input_state::{InputEnv, InputState};
use crate::lock_on::{LockOn, LockOnEnv, LockOnMode, LockOnNpc, LockOnPlayer};
use crate::triggers::TriggersPack;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Plain `(f32, f32)` vectors, the same shape `lock_on.rs` uses.
type Vec2 = (f32, f32);

const MAX_NPCS: usize = 200;
const LAYOUT_NAMES: [&str; 3] = ["A", "B", "C"];
const MODE_NAMES: [&str; 3] = ["FocusTarget", "TargetClosest", "ThreeDS"];
const PLAYER_CENTRES: [Vec2; 3] = [(400.0, 300.0), (200.0, 500.0), (800.0, 150.0)];

/// The fixture world: `Main.npc` rows for a layout (the same placements as `ProbeE2.cs` `SetupCase`).
fn fixture_npcs(layout: usize) -> Vec<LockOnNpc> {
    let mut npcs = vec![LockOnNpc::default(); MAX_NPCS];
    match layout {
        0 => {
            place(&mut npcs, 0, (500.0, 300.0));
            place(&mut npcs, 1, (720.0, 300.0));
            place(&mut npcs, 2, (900.0, 300.0));
        }
        1 => {
            place(&mut npcs, 0, (560.0, 300.0));
            place(&mut npcs, 1, (600.0, 200.0));
            place(&mut npcs, 2, (300.0, 450.0));
        }
        _ => {
            place(&mut npcs, 0, (600.0, 310.0));
            npcs[0].is_like_a_town_npc = true;
            place(&mut npcs, 1, (650.0, 300.0));
            place(&mut npcs, 2, (100.0, 300.0));
            npcs[2].life = 0;
            place(&mut npcs, 3, (3000.0, 300.0));
            place(&mut npcs, 4, (560.0, 380.0));
        }
    }
    npcs
}

/// One active NPC row (20 by 20, `position = centre - 10`), as `ProbeE2.cs` `FillNpc`.
fn place(npcs: &mut [LockOnNpc], index: usize, centre: Vec2) {
    npcs[index] = LockOnNpc {
        active: true,
        life: 100,
        position: (centre.0 - 10.0, centre.1 - 10.0),
        width: 20,
        height: 20,
        ..Default::default()
    };
}

/// The fixture player at `PLAYER_CENTRES[pos]`: 20 by 42, gravity normal, the first item (type 0).
fn fixture_player(pos: usize) -> LockOnPlayer {
    LockOnPlayer { center: PLAYER_CENTRES[pos], dead: false, grav_dir: 1.0, held_item_type: 0 }
}

/// The world the lock-on reads (the `LockOnEnv` of the fixture).
struct FixtureEnv {
    npcs: Vec<LockOnNpc>,
    player: LockOnPlayer,
}

impl LockOnEnv for FixtureEnv {
    fn npcs(&self) -> &[LockOnNpc] {
        &self.npcs
    }
    fn player(&self) -> LockOnPlayer {
        self.player
    }
    fn mouse_world(&self) -> Vec2 {
        (600.0, 300.0)
    }
    fn max_world_view_size(&self) -> (i32, i32) {
        (1920, 1200)
    }
    fn screen_position(&self) -> Vec2 {
        (0.0, 0.0)
    }
    fn screen_height(&self) -> i32 {
        600
    }
    fn game_menu(&self) -> bool {
        false
    }
    fn in_world(&self, _x: i32, _y: i32, _fluff: i32) -> bool {
        true
    }
    fn solid_tile(&self, _x: i32, _y: i32) -> bool {
        false
    }
    // Empty world: the vanilla collision walks see only air.
    fn can_hit(&self, _a: Vec2, _b: Vec2) -> bool {
        true
    }
    fn can_hit_line(&self, _a: Vec2, _b: Vec2) -> bool {
        true
    }
    fn sub_light(&self, _position: Vec2) -> (f32, f32, f32) {
        (1.0, 1.0, 1.0)
    }
    fn npc_location(&self, _npc: i32) -> Option<(i32, Vec2)> {
        None
    }
    fn lock_on_aim_above(&self, _item_type: i32) -> i32 {
        0
    }
    fn lock_on_aim_compensation(&self, _item_type: i32) -> Option<f32> {
        None
    }
    fn never_locks_on(&self, _item_type: i32) -> bool {
        false
    }
    fn lock_on_ignores_collision(&self, _item_type: i32) -> bool {
        false
    }
    fn our_favorite_color(&self) -> [u8; 4] {
        [255, 231, 69, 255]
    }
    fn global_time_wrapped_hourly(&self) -> f32 {
        0.0
    }
    fn lock_on_cursor_width(&self) -> i32 {
        0
    }
}

fn hex(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

fn dump_dir() -> PathBuf {
    PathBuf::from(std::env::var("TRS_INPUT_DUMP_DIR").expect("set TRS_INPUT_DUMP_DIR"))
}

fn bool_int(value: bool) -> i32 {
    value as i32
}

/// One state line, the same fields as `ProbeE2.cs` `DumpState`.
fn state_line(out: &mut String, tick: i32, label: &str, step: &str, lock: &LockOn, env: &dyn LockOnEnv, state: &InputState) {
    let targets = lock.targets();
    let target_text = if targets.is_empty() {
        "-".to_string()
    } else {
        targets.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(",")
    };
    let aimed = lock.aimed_target().unwrap_or(-1);
    let (lifetime, arrow) = lock.lifetimes();
    let pred = lock.predicted_position(env);
    let _ = writeln!(
        out,
        "tick={tick} case={label} step={step} enabled={} picked={} targets={target_text} aimed={aimed} can={} lifetime={lifetime} arrow={arrow} three={} closest={} pred={},{} mx={} my={} exc=0",
        bool_int(lock.enabled()),
        lock.picked_target(),
        bool_int(lock.can_lock_on()),
        lock.three_ds_target(),
        lock.target_closest_target(),
        hex(pred.0),
        hex(pred.1),
        state.mouse_x,
        state.mouse_y,
    );
}

/// The lock-on dump: 27 cases of 10 steps (the sequence of `ProbeE2.cs` `RunLockOn`).
fn lockon_dump() -> String {
    let mut out = String::new();
    let mut tick = 0;
    for layout in 0..3 {
        for pos in 0..3 {
            for mode in 0..3 {
                let label = format!("{}{}-{}", LAYOUT_NAMES[layout], pos + 1, MODE_NAMES[mode]);
                let env = FixtureEnv { npcs: fixture_npcs(layout), player: fixture_player(pos) };
                let mut lock = LockOn::new(MAX_NPCS);
                lock.use_mode = [LockOnMode::FocusTarget, LockOnMode::TargetClosest, LockOnMode::ThreeDS][mode];
                lock.force_usability = true;
                let mut state = InputState::default();
                state.mouse_x = 600;
                state.mouse_y = 300;
                state.writing_text = false;
                let mut triggers = TriggersPack::new();

                let mut step = |name: &str, lock: &mut LockOn, state: &mut InputState, triggers: &TriggersPack, action: u8, out: &mut String| {
                    tick += 1;
                    match action {
                        0 => lock.update(triggers, state, &env),
                        1 => {
                            lock.set_up(state, &env);
                        }
                        2 => {
                            lock.set_down(state);
                        }
                        3 => lock.toggle(true, &env),
                        _ => lock.toggle(false, &env),
                    }
                    state_line(out, tick, &label, name, lock, &env, state);
                };

                // press: JustPressed and Current both set for the tick, then Update.
                triggers.just_pressed.set_lock_on(true);
                triggers.current.set_lock_on(true);
                step("press", &mut lock, &mut state, &triggers, 0, &mut out);
                triggers.just_pressed.set_lock_on(false);
                triggers.current.set_lock_on(false);
                step("setup", &mut lock, &mut state, &triggers, 1, &mut out);
                step("down", &mut lock, &mut state, &triggers, 2, &mut out);

                // hold (Current only), release.
                triggers.current.set_lock_on(true);
                step("hold", &mut lock, &mut state, &triggers, 0, &mut out);
                triggers.current.set_lock_on(false);
                step("release", &mut lock, &mut state, &triggers, 0, &mut out);

                // second press, SetUP and SetDOWN again.
                triggers.just_pressed.set_lock_on(true);
                triggers.current.set_lock_on(true);
                step("press2", &mut lock, &mut state, &triggers, 0, &mut out);
                triggers.just_pressed.set_lock_on(false);
                triggers.current.set_lock_on(false);
                step("setup2", &mut lock, &mut state, &triggers, 1, &mut out);
                step("down2", &mut lock, &mut state, &triggers, 2, &mut out);

                // Toggle(forceOff: true), then Toggle().
                step("toggle_off", &mut lock, &mut state, &triggers, 3, &mut out);
                step("toggle_on", &mut lock, &mut state, &triggers, 4, &mut out);
            }
        }
    }
    out
}

/// `Vector2.Normalize` with the length taken as a reciprocal and multiplied in (the form `lock_on.rs` `vnorm` uses).
fn normalize_recip(a: Vec2) -> Vec2 {
    let f = (a.0 * a.0 + a.1 * a.1).sqrt();
    let f = 1.0f32 / f;
    (a.0 * f, a.1 * f)
}

/// The candidate form: each component divided by the length.
fn normalize_div(a: Vec2) -> Vec2 {
    let f = (a.0 * a.0 + a.1 * a.1).sqrt();
    (a.0 / f, a.1 / f)
}

/// `Utils.SafeNormalize(v, Vector2.Zero)`: zero (or NaN) gives the default; else the given normalize.
fn safe(a: Vec2, normalize: fn(Vec2) -> Vec2) -> Vec2 {
    if (a.0 == 0.0 && a.1 == 0.0) || a.0.is_nan() || a.1.is_nan() {
        return (0.0, 0.0);
    }
    normalize(a)
}

/// The normalize dump for one form (the sequence of `ProbeE2.cs` `RunNormalize`).
fn normalize_dump(normalize: fn(Vec2) -> Vec2) -> String {
    let mut out = String::new();
    let mut state: u32 = 12345;
    for i in 0..20000 {
        state = state.wrapping_mul(1103515245).wrapping_add(12345);
        let x = ((state >> 8) & 0xFF_FFFF) as f32 / 16777216f32 * 4000f32 - 2000f32;
        state = state.wrapping_mul(1103515245).wrapping_add(12345);
        let y = ((state >> 8) & 0xFF_FFFF) as f32 / 16777216f32 * 4000f32 - 2000f32;
        let n = normalize((x, y));
        let s = safe((x, y), normalize);
        let _ = writeln!(
            out,
            "NORM {i} in={},{} normalize={},{} safe={},{}",
            hex(x),
            hex(y),
            hex(n.0),
            hex(n.1),
            hex(s.0),
            hex(s.1)
        );
    }
    let special: [Vec2; 4] = [(0.0, 0.0), (3.0, 4.0), (0.0, -1.0), (1e-20, 0.0)];
    for (i, v) in special.iter().enumerate() {
        let n = normalize(*v);
        let s = safe(*v, normalize);
        let _ = writeln!(
            out,
            "NORMS {i} in={},{} normalize={},{} safe={},{}",
            hex(v.0),
            hex(v.1),
            hex(n.0),
            hex(n.1),
            hex(s.0),
            hex(s.1)
        );
    }
    out
}

#[test]
#[ignore]
fn write_probe_e2_dumps() {
    let dir = dump_dir();
    std::fs::create_dir_all(&dir).expect("create dump dir");
    std::fs::write(dir.join("lockon.rust.dump"), lockon_dump()).expect("write lockon dump");
    std::fs::write(dir.join("normalize_recip.rust.dump"), normalize_dump(normalize_recip)).expect("write recip dump");
    std::fs::write(dir.join("normalize_div.rust.dump"), normalize_dump(normalize_div)).expect("write div dump");
}

/// The rebinding dump of one stage (the `R` lines of `ProbeE2.cs` `DumpRebind`).
fn rebind_stage(out: &mut Vec<String>, stage: &str, ip: &crate::player_input_profiles::InputProfiles, state: &InputState, env: &InputEnv) {
    let modes = [InputMode::Keyboard, InputMode::KeyboardUI, InputMode::Mouse, InputMode::XBoxGamepad, InputMode::XBoxGamepadUI];
    for (name, p) in ip.profiles.iter() {
        for mode in modes {
            let Some(config) = p.try_mode(mode) else { continue };
            for (trigger, names) in config.key_status.iter() {
                let names = if names.is_empty() { "-".to_string() } else { names.join(",") };
                out.push(format!("R\t{stage}\tBIND\t{name}\t{}\t{trigger}\t{names}", mode as i32));
            }
        }
        out.push(format!(
            "R\t{stage}\tFIELD\t{name}\tTriggersDeadzone\t{}\tLeftThumbstickDeadzoneX\t{}\tHotbarRadialHoldTimeRequired\t{}\tAllowEditing\t{}",
            hex(p.triggers_deadzone),
            hex(p.left_thumbstick_deadzone_x),
            p.hotbar_radial_hold_time_required,
            p.allow_editing as u8,
        ));
    }
    let selected = ip.current_profile().map_or("-", |p| p.name.as_str());
    out.push(format!("R\t{stage}\tSEL\t{selected}"));
    let listening = state.listening_trigger.as_deref().unwrap_or("-");
    out.push(format!("R\t{stage}\tLISTEN\t{listening}\t{}", state.listening_input_mode as i32));
    out.push(format!("R\t{stage}\tLOCK\t{}", state.navigator_rebinding_lock));
    out.push(format!("R\t{stage}\tBLOCKKEY\t{}", env.block_key));
}

/// The scripted rebinding session (9d1), the same steps as `ProbeE2.cs` `RunRebind`: listen, press, conflict, Escape,
/// reset the Keyboard group, a profile switch with a bind, a deadzone pair, two toggles, Save and Load. Writes the `R`
/// lines to `rebind.rust.dump` and the saved file to `rebind.rust.json` in `$TRS_INPUT_DUMP_DIR`.
#[test]
#[ignore]
fn write_probe_e2_rebind() {
    use crate::player_input_profiles::InputProfiles;
    let dir = dump_dir().join("rebind-save");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the save folder");
    let mut ip = InputProfiles::new();
    ip.initialize(&dir);
    let mut state = InputState::default();
    let mut env = InputEnv { block_key: "None".to_string(), ui_link_current_point: 0, ..InputEnv::default() };
    let mut out = Vec::new();
    rebind_stage(&mut out, "init", &ip, &state, &env);

    // listen, press
    state.listen_for(Some("Jump"), InputMode::Keyboard);
    rebind_stage(&mut out, "listen", &ip, &state, &env);
    check_keyboard(&mut ip, &mut state, &mut env, "A");
    rebind_stage(&mut out, "bind-A", &ip, &state, &env);

    // conflict
    state.listen_for(Some("Inventory"), InputMode::Keyboard);
    check_keyboard(&mut ip, &mut state, &mut env, "A");
    rebind_stage(&mut out, "conflict-A", &ip, &state, &env);

    // Escape
    state.listen_for(None, InputMode::Keyboard);
    check_keyboard(&mut ip, &mut state, &mut env, "B");
    rebind_stage(&mut out, "escape-B", &ip, &state, &env);

    // reset the Keyboard group
    let triggers: Vec<String> = ip.current_profile().and_then(|p| p.try_mode(InputMode::Keyboard)).map(|c| c.key_status.keys()).unwrap_or_default();
    for trigger in &triggers {
        let (profile, refs, _, _) = ip.tick_parts();
        crate::rebinding::reset_key_binding(profile, refs, InputMode::Keyboard, trigger);
    }
    rebind_stage(&mut out, "reset-keyboard", &ip, &state, &env);

    // profile switch and a bind in the other profile
    let first = ip.current_profile().expect("current").name.clone();
    let other = ip.profiles.keys().into_iter().find(|k| *k != first).expect("a second profile");
    ip.set_selected_profile(&other);
    rebind_stage(&mut out, "switch", &ip, &state, &env);
    state.listen_for(Some("Jump"), InputMode::Keyboard);
    check_keyboard(&mut ip, &mut state, &mut env, "Q");
    rebind_stage(&mut out, "switch-bind-Q", &ip, &state, &env);
    ip.set_selected_profile(&first);
    rebind_stage(&mut out, "switch-back", &ip, &state, &env);

    // deadzones and toggles on the current profile
    {
        let p = ip.current_profile_mut().expect("current");
        p.left_thumbstick_deadzone_x = 0.33;
        p.triggers_deadzone = 0.5;
    }
    rebind_stage(&mut out, "deadzone", &ip, &state, &env);
    {
        let p = ip.current_profile_mut().expect("current");
        p.hotbar_radial_hold_time_required = -1;
        p.allow_editing = false;
    }
    rebind_stage(&mut out, "toggles", &ip, &state, &env);

    assert!(ip.save(), "save");
    let saved_path = dir.join("input profiles.json");
    std::fs::write(dump_dir().join("rebind.rust.json"), std::fs::read(&saved_path).expect("read the saved file")).expect("copy the saved file");
    ip.load();
    rebind_stage(&mut out, "reload", &ip, &state, &env);
    std::fs::write(dump_dir().join("rebind.rust.dump"), out.join("\n") + "\n").expect("write the rebind dump");
    let _ = std::fs::remove_dir_all(&dir);
}

fn check_keyboard(ip: &mut crate::player_input_profiles::InputProfiles, state: &mut InputState, env: &mut InputEnv, key: &str) {
    let (profile, refs, _, _) = ip.tick_parts();
    state.check_rebinding_process_keyboard(profile, refs, env, key);
}
