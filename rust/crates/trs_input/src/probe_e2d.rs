//! Plan 71, probe pass E2d (2026-12-17): the Rust dump writer that matches `csharp/spike/headless/ProbeE2d.cs`.
//!
//! The ignored test `write_probe_e2d_dump` writes `e2d.rust.dump` into `$TRS_INPUT_DUMP_DIR`, one line per tick in the same
//! form as the vanilla `tick=` lines (the vanilla run prints them among other lines; compare with `grep '^tick='`).
//!
//! The per-tick order is the vanilla one: the triggers of the script (Current, and JustPressed / JustReleased from the
//! previous tick), the hold time and scroll cooldown counters (`controls::hotbar_counters`, the `CopyInto` lines), the key
//! block (`hotbar_keys_and_radials`, Player.cs 25280-25368), the scroll gate and `HandleHotbarControls`
//! (`hotbar_controls_run`, `handle_hotbar_controls`, Player.cs 25370-25404 and 32072-32102), `selectedItemState.Update()`
//! (`SelState::update`, Player.cs 25411) and the two radial opacity steps (ItemSlot.cs 3830 and 3867).
//!
//! `SelState` is a test-side holder that mirrors `Player.SelectedItemState` (Player.cs 399-552) for the local player with
//! no item in use, no override by the mouse item and no smart select. It is NOT a production port (9a8 gap 1); it exists
//! so the dump can run. Its inventory is the fixture of `ProbeE2d.cs`: slots 0-9 hold items (types 1-10), slot 12 holds
//! an item, every other slot is air.

use crate::controls::{hotbar_counters, ControlsCtx};
use crate::hotbar_controls::{handle_hotbar_controls, hotbar_controls_run, hotbar_keys_and_radials, HotbarEnv, QuickRadialAction, SelectedItemFacts};
use crate::profile::PlayerInputProfile;
use crate::selection_radial::{radial_opacity_step, PlayerRadials, Thumbsticks};
use crate::triggers::TriggersPack;
use std::fmt::Write as _;
use std::path::PathBuf;

/// The per-tick script shared with the vanilla probe.
const SCRIPT: &str = include_str!("../../../../csharp/spike/headless/probe_e2d_script.txt");

/// The trigger names the script can set, in the order of `ProbeE2d.cs` `TriggerNames`.
const TRIGGER_NAMES: [&str; 18] = [
    "Hotbar1", "Hotbar2", "Hotbar3", "Hotbar4", "Hotbar5", "Hotbar6", "Hotbar7", "Hotbar8", "Hotbar9", "Hotbar10", "HotbarPlus",
    "HotbarMinus", "DpadRadial1", "DpadRadial2", "DpadRadial3", "DpadRadial4", "RadialHotbar", "RadialQuickbar",
];

/// One script line (the tokens of `probe_e2d_script.txt`); `req` and `rs` are the values this line sets, if any.
#[derive(Clone, Default)]
struct Tick {
    hot: [bool; 10],
    plus: bool,
    minus: bool,
    dpad: [bool; 4],
    circ: bool,
    quick: bool,
    gamepad: bool,
    inv: bool,
    chat: bool,
    ui: bool,
    wheel: i32,
    stick_right: (f32, f32),
    stick_left: (f32, f32),
    req: Option<i32>,
    rs: Option<bool>,
}

fn parse_vec(value: &str) -> (f32, f32) {
    let mut parts = value.split(',');
    let x: f32 = parts.next().expect("x").parse().expect("x float");
    let y: f32 = parts.next().expect("y").parse().expect("y float");
    (x, y)
}

fn parse_line(line: &str) -> Tick {
    let mut t = Tick::default();
    for token in line.split_whitespace() {
        let (key, value) = token.split_once('=').expect("key=value");
        match key {
            "hot" => {
                for n in value.split(',').filter(|s| !s.is_empty()) {
                    let n: usize = n.parse().expect("hot number");
                    t.hot[n - 1] = true;
                }
            }
            "pm" => {
                t.plus = value.contains('+');
                t.minus = value.contains('-');
            }
            "wh" => t.wheel = value.parse().expect("wh"),
            "dp" => {
                for n in value.split(',').filter(|s| !s.is_empty()) {
                    let d: usize = n.parse().expect("dp number");
                    t.dpad[d - 1] = true;
                }
            }
            "cir" => t.circ = value == "1",
            "qk" => t.quick = value == "1",
            "gp" => t.gamepad = value == "1",
            "sr" => t.stick_right = parse_vec(value),
            "sl" => t.stick_left = parse_vec(value),
            "inv" => t.inv = value == "1",
            "chat" => t.chat = value == "1",
            "ui" => t.ui = value == "1",
            "req" => t.req = Some(value.parse().expect("req")),
            "rs" => t.rs = Some(value == "1"),
            other => panic!("unknown token {other}"),
        }
    }
    t
}

/// The current trigger values of a script line, in `TRIGGER_NAMES` order.
fn current_bits(t: &Tick) -> [bool; 18] {
    let mut v = [false; 18];
    v[..10].copy_from_slice(&t.hot);
    v[10] = t.plus;
    v[11] = t.minus;
    v[12..16].copy_from_slice(&t.dpad);
    v[16] = t.circ;
    v[17] = t.quick;
    v
}

/// `Player.SelectedItemState` for the local player (Player.cs 399-552), test-side (see the module comment).
#[derive(Clone, Copy, Debug)]
struct SelState {
    selected: i32,
    hotbar: i32,
    buffered: i32,
    overridden: i32,
}

impl SelState {
    fn new() -> Self {
        SelState { selected: 0, hotbar: 0, buffered: -1, overridden: -1 }
    }

    /// `inventory[item].IsAir` for the fixture inventory: slots 0-9 and 12 are filled.
    fn is_air(item: i32) -> bool {
        !((0..10).contains(&item) || item == 12)
    }

    /// `Select(item)` (Player.cs 418-445) for the local player. The sound and the AFK counters have no value here.
    fn select(&mut self, item: i32) {
        if item < 10 {
            self.hotbar = item;
        }
        if item >= 10 && Self::is_air(item) {
            return;
        }
        if self.selected != item {
            self.buffered = item;
        } else {
            self.buffered = -1;
            self.overridden = -1;
        }
    }

    /// `Update()` (Player.cs 447-477) with `CanChangeSelectedItemImmediately` true (no item in use) and no
    /// `PickItemSelectionOverride` (the mouse item is air and smart select is off in the fixture).
    fn update(&mut self) {
        if self.buffered >= 0 {
            self.selected = self.buffered;
        } else if self.overridden >= 0 {
            self.selected = self.overridden;
        }
        self.buffered = -1;
        self.overridden = -1;
        if self.selected >= 10 && Self::is_air(self.selected) {
            self.selected = self.hotbar;
        }
    }

    /// The values the hotbar rules read (`LastNonOverridenSelection`, `HasActiveOverride`, ...).
    fn facts(&self) -> SelectedItemFacts {
        let last_non_overridden = if self.buffered >= 0 {
            self.buffered
        } else if self.overridden >= 0 {
            -1
        } else {
            self.selected
        };
        SelectedItemFacts {
            selected_item: self.selected,
            hotbar: self.hotbar,
            has_active_override: self.overridden >= 0,
            last_non_overridden_selection: last_non_overridden,
        }
    }
}

fn dump_dir() -> PathBuf {
    PathBuf::from(std::env::var("TRS_INPUT_DUMP_DIR").expect("set TRS_INPUT_DUMP_DIR to the scratch dump folder"))
}

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

/// Runs the script and returns the dump lines (one `tick=` line per script line).
fn run_script() -> String {
    let mut pack = TriggersPack::new();
    pack.initialize();
    let mut profile = PlayerInputProfile::new("Default");
    let mut radials = PlayerRadials::new();
    // The bindings of the fixture (`ProbeE2d.cs` Run): the dpad slots, the circular and the quicks slots.
    radials.dpad4.bindings = vec![3, -1, 12, -1];
    radials.circular.bindings = (0..10).collect();
    radials.quicks.bindings = vec![-1; 4];
    let mut state = SelState::new();
    let mut radial_should = true;
    let mut circ_opacity: f32 = 0.0;
    let mut quick_opacity: f32 = 0.0;
    let mut req = profile.hotbar_radial_hold_time_required;
    let mut prev = Tick::default();
    let mut out = String::new();
    let mut tick_no = 0;
    for raw in SCRIPT.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let t = parse_line(line);
        if let Some(v) = t.req {
            req = v;
        }
        if let Some(v) = t.rs {
            radial_should = v;
        }
        tick_no += 1;

        // The triggers: Current from the script, JustPressed and JustReleased from the previous tick.
        let cur = current_bits(&t);
        let old = current_bits(&prev);
        for (i, name) in TRIGGER_NAMES.iter().enumerate() {
            pack.current.set_key_bool(name, cur[i]);
            pack.just_pressed.set_key_bool(name, cur[i] && !old[i]);
            pack.just_released.set_key_bool(name, !cur[i] && old[i]);
        }
        profile.hotbar_radial_hold_time_required = req;
        let ctx = ControlsCtx { hotbar_radial_hold_time_required: req, ..Default::default() };
        // CopyInto: the hold time and the scroll cooldown (TriggersSet.cs 886-924).
        hotbar_counters(&mut pack.current, &ctx);

        let env = HotbarEnv {
            in_fancy_ui: t.ui,
            ingame_options_window: false,
            player_inventory: t.inv,
            map_fullscreen: false,
            capture_active: false,
            hair_window_hover: false,
            drawing_player_chat: t.chat,
            edit_sign: false,
            edit_chest: false,
            scroll_wheel_delta: t.wheel,
        };
        let sticks = Thumbsticks { left: t.stick_left, right: t.stick_right };

        // The key block (Player.cs 25280-25368), then the scroll gate (25370-25404).
        let keys = hotbar_keys_and_radials(&pack, &mut radials, &state.facts(), &env, radial_should, sticks);
        if let Some(item) = keys.select {
            state.select(item);
        }
        if hotbar_controls_run(&env) {
            if let Some(item) = handle_hotbar_controls(&mut pack, &profile, &state.facts(), &env, &mut radial_should) {
                state.select(item);
            }
        }
        // selectedItemState.Update() (Player.cs 25411).
        state.update();

        // The radial opacities (ItemSlot.DrawRadialCircular / DrawRadialQuicks: the first statement of each).
        let gamepad = t.gamepad;
        circ_opacity = radial_opacity_step(circ_opacity, gamepad && pack.current.radial_hotbar());
        quick_opacity = radial_opacity_step(quick_opacity, gamepad && pack.current.radial_quickbar());

        let qa = match keys.quick_action {
            None => "-".to_string(),
            Some(QuickRadialAction::Mount) => "0".to_string(),
            Some(QuickRadialAction::Heal) => "1".to_string(),
            Some(QuickRadialAction::Buff) => "2".to_string(),
            Some(QuickRadialAction::Mana) => "3".to_string(),
        };
        let facts = state.facts();
        writeln!(
            out,
            "tick={} sel={} hot={} buf={} ovr={} lnos={} cd={} hold={} rs={} dpad={}/{} circ={}/{} quick={} cop={} qa={} qop={} exc=0",
            tick_no,
            facts.selected_item,
            facts.hotbar,
            (state.buffered >= 0) as i32,
            facts.has_active_override as i32,
            facts.last_non_overridden_selection,
            pack.current.hotbar_scroll_cd,
            pack.current.hotbar_hold_time,
            radial_should as i32,
            radials.dpad4.selected_binding(),
            radials.dpad4.selected_item(),
            radials.circular.selected_binding(),
            radials.circular.selected_item(),
            radials.quicks.selected_binding(),
            bits(circ_opacity),
            qa,
            bits(quick_opacity),
        )
        .unwrap();
        prev = t;
    }
    out
}

#[test]
#[ignore]
fn write_probe_e2d_dump() {
    let dir = dump_dir();
    std::fs::create_dir_all(&dir).expect("create dump dir");
    std::fs::write(dir.join("e2d.rust.dump"), run_script()).expect("write e2d dump");
}
