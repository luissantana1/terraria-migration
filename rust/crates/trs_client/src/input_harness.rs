//! The `TRS_INPUT=1` harness (plan 71, 9f1): the input layer on the native window. Each frame the window's events go through
//! `RawInputCollector` (9b1), the collected state is the raw read of the tick (`RawInput`, the keys of the focus rule, the
//! mouse, the first connected pad, 9b3), `InputState::run_input_tick` runs the tick, and `controls_from_triggers` builds the
//! input word (9f1). One dump line per frame goes to stdout in the T1 probe's format (`replay::format_tick` and
//! `format_vanilla_tail`), so `tools/input-check.py` can compare it with the vanilla probe.
//!
//! **Off unless asked.** `TRS_INPUT=1` turns it on. Nothing else changes: the keyboard handler of the binary stays the
//! default path (plan 71, 9f1: "the existing keyboard handler path stays the default until the user's go").
//!
//! Environment:
//! - `TRS_INPUT=1`                  the harness on.
//! - `TRS_INPUT_PROFILES=dir`       a directory holding a COPY of `input profiles.json`, read once (decision D13). Without it
//!   the presets only: no file is read or written.
//! - `TRS_INPUT_RECORD=path`        write the raw script of the run (`input_script.tsv`, the replay's format, `replay.rs`).
//! - `TRS_INPUT_WORDS=1`            append ` controls=0x… requests=0x…` to each dump line (not in the T1 format; the
//!   comparison tool ignores fields the probe does not print).
//!
//! Limits (see plan 71 "9f1 status"): one tick per frame, not per 60 Hz simulation tick; the mouse scale is 1 (vanilla's
//! `RawMouseScale` on a high-DPI window is not measured); the text input goes to 9b2 and is not read here.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use trs_input::controls::{controls_from_triggers, reset_controls, ControlsCtx, PlayerControls};
use trs_input::gamepad::{gamepad_state, stick_and_trigger_bits};
use trs_input::input_state::{InputEnv, InputState, MouseState};
use trs_input::enums::InputMode;
use trs_input::player_input_profiles::InputProfiles;
use trs_input::profile::PlayerInputProfile;
use trs_input::raw_input::{GamepadState, RawInput, PAD_COUNT};
use trs_input::replay::{format_tick, format_vanilla_tail, trigger_bits, RawTick, VanillaTail, SCRIPT_HEADER};
use trs_input::triggers::NavigatorContext;
use trs_input::xna::{button_name, keys_from_sdl_keycode};
use trs_input::xna_gen::Keys;
use trs_platform::input::{PlatformInput, RawInputCollector};
use trs_platform::{Event, Platform, PlatformGamepad};

fn env_flag(name: &str) -> bool {
    std::env::var(name).ok().as_deref() == Some("1")
}

/// The harness's state: the collector, the profiles, the input state, the values of `Main` the rules read, and the Player
/// control fields that `CopyInto` writes (carried from frame to frame, as the Player carries them).
pub struct InputHarness {
    collector: RawInputCollector,
    profiles: InputProfiles,
    state: InputState,
    env: InputEnv,
    player: PlayerControls,
    tick: u32,
    words: bool,
    record: Option<BufWriter<File>>,
    /// The last `controls` and `requests` words (for tests and the record).
    last_words: (u32, u32),
    /// `Main.FavoriteKey` (the left Alt) is held.
    favourite: bool,
    /// `TRS_INPUT_SCRIPT`: the window is taken as focused (a headless grab window never gets input focus).
    pub force_focus: bool,
    /// The wires and the cutter chosen in the wire menu (`WiresUI.Settings.ToolMode`), and the settings `SmartAxeAfterPickaxe` and `SmartBlocksEnabled`.
    pub tool_mode: i32,
    pub smart_axe: bool,
    pub smart_blocks: bool,
    /// The keyboard alone (plan 86): its letters are not for the game (`keyboard_aim::game_key`).
    pub keyboard_only: bool,
    /// One of them places blocks now (`Aim::places`).
    pub keyboard_places: bool,
    /// Plan 72, 10a.11: the hotbar key pressed this tick (`Triggers.Current.Hotbar1..10`, the last one wins: Player.cs 25287-25298) and
    /// the wheel's whole notches (`ScrollWheelDelta / -120`, Player.cs 32094-32097; the caller applies the inventory and menu gates).
    last_hotbar: HotbarInput,
    hotbar_wait: i32,
}

/// The hotbar part of one input tick (see [`InputHarness::hotbar`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HotbarInput {
    pub key: Option<i32>,
    /// The keys of the next (1) and the last (-1) slot.
    pub step: i32,
    pub wheel_steps: i32,
}

/// The folder of `input profiles.json` from `TRS_SAVE_DIR` and `TRS_CONFIG` (see `from_env`).
pub fn profiles_dir_from(save_dir: Option<std::ffi::OsString>, config: Option<std::ffi::OsString>) -> Option<String> {
    if let Some(d) = save_dir.filter(|d| !d.is_empty()) {
        return Some(d.to_string_lossy().into_owned());
    }
    let c = std::path::PathBuf::from(config.filter(|c| !c.is_empty())?);
    Some(c.parent().filter(|p| !p.as_os_str().is_empty()).map_or(".".to_string(), |p| p.to_string_lossy().into_owned()))
}

impl InputHarness {

    /// The harness when `TRS_INPUT=1`, else `None` (nothing is opened or read).
    pub fn from_env() -> Option<InputHarness> {
        if !env_flag("TRS_INPUT") {
            return None;
        }
        let record = std::env::var("TRS_INPUT_RECORD").ok().filter(|p| !p.is_empty()).and_then(|p| {
            let path: PathBuf = p.into();
            match trs_saveguard::create_file(&path) {
                Ok(f) => {
                    let mut w = BufWriter::new(f);
                    let _ = writeln!(w, "{SCRIPT_HEADER}");
                    Some(w)
                }
                Err(e) => {
                    eprintln!("[input] cannot write {}: {e}; no record", path.display());
                    None
                }
            }
        });
        // Plan 72, 10a.12 close-out 2d: the profile file (`input profiles.json`) lives with the config: `TRS_INPUT_PROFILES`, else `TRS_SAVE_DIR`, else
        // the folder of `TRS_CONFIG`. With none of them the profiles are the presets and nothing is read or written.
        let dir = std::env::var("TRS_INPUT_PROFILES").ok().filter(|d| !d.is_empty()).or_else(|| profiles_dir_from(std::env::var_os("TRS_SAVE_DIR"), std::env::var_os("TRS_CONFIG")));
        let mut h = InputHarness::with_profiles_dir(dir.as_deref().map(Path::new));
        h.words = env_flag("TRS_INPUT_WORDS");
        h.record = record;
        Some(h)
    }

    /// A harness with the presets (and the copy of the profile file in `dir`, read once). No file is written.
    pub fn with_profiles_dir(dir: Option<&Path>) -> InputHarness {
        let mut profiles = InputProfiles::new();
        // `initialize` only names the file; it reads nothing. Without a directory the name is relative and never read.
        profiles.initialize(dir.unwrap_or(Path::new("")));
        if dir.is_some() {
            profiles.load();
        }
        InputHarness {
            collector: RawInputCollector::new(),
            profiles,
            state: InputState::new(),
            env: InputEnv::default(),
            player: PlayerControls::default(),
            tick: 0,
            words: false,
            record: None,
            last_words: (0, 0),
            favourite: false,
            force_focus: false,
            tool_mode: 1,
            smart_axe: false,
            smart_blocks: false,
            keyboard_only: false,
            keyboard_places: false,
            last_hotbar: HotbarInput::default(),
            hotbar_wait: 0,
        }
    }

    /// Folds one window event into the collector (the events of the frame, before `frame`).
    /// `PlayerInput.WritingText` for the next tick (an open text box): the keyboard gives no triggers, the mouse does.
    pub fn set_writing_text(&mut self, on: bool) {
        self.state.writing_text = on;
    }

    /// The profile of the Controls page (`PlayerInput.CurrentProfile`) is the one the ticks read.
    pub fn set_profile(&mut self, p: &PlayerInputProfile) {
        self.profiles.profiles.set(&p.name, p.clone());
        self.profiles.set_selected_profile(&p.name);
    }

    /// `PlayerInput.ListenFor` for the bind the page waits for. The next tick with a key, a mouse button or a pad button takes it.
    pub fn listen_for(&mut self, bind: Option<&str>, mode: InputMode) {
        if self.state.listening_trigger.as_deref() != bind {
            self.state.listen_for(bind, mode);
        }
    }

    /// The profile after a tick that took the key of the awaited bind; `None` while it waits still.
    pub fn captured(&self) -> Option<&PlayerInputProfile> {
        self.state.listening_trigger.is_none().then(|| self.profiles.current_profile()).flatten()
    }

    /// `PlayerInput.ScrollWheelDelta` of the last tick.
    pub fn wheel(&self) -> i32 {
        self.state.scroll_wheel_delta
    }

    pub fn event(&mut self, e: &Event) {
        self.collector.push(e);
    }

    /// Runs one tick on the window's state: reads the gamepads and the drawable size from `platform`, then `frame_with`.
    pub fn frame(&mut self, platform: &Platform) -> String {
        let (w, h) = platform.drawable_size();
        self.env.main_screen_width = w as i32;
        self.env.main_screen_height = h as i32;
        let mut snap = self.collector.snapshot();
        // The window's own focus flag decides (plan 72, 10a visual follow-up item 4): the collector's flag follows focus events only,
        // and a window that was given focus without an event reaching it (or a gain missed at start-up) read as unfocused.
        snap.focused = platform.has_input_focus() || self.force_focus;
        self.env.allow_input_processing = snap.focused;
        let pads = platform.gamepads(self.env.block_gamepads_entirely, self.env.allow_input_processing_for_gamepad());
        self.frame_with(snap, pads)
    }

    /// Runs one tick on the given state and returns its dump line (also printed). `pads` are the platform's four slots.
    pub fn frame_with(&mut self, snap: PlatformInput, pads: [PlatformGamepad; PAD_COUNT]) -> String {
        self.env.allow_input_processing = snap.focused;
        let keys: Vec<Keys> = snap.keycodes.iter().map(|&k| keys_from_sdl_keycode(k)).filter(|k| *k != Keys::None).filter_map(|k| crate::keyboard_aim::game_key(k, self.keyboard_only, self.keyboard_places)).collect();
        self.favourite = snap.focused && keys.contains(&Keys::LeftAlt);
        let mouse = MouseState {
            x: snap.mouse.x,
            y: snap.mouse.y,
            scroll_wheel_value: snap.mouse.scroll_wheel_value,
            buttons: snap.mouse.buttons,
        };
        let mut gamepads: [GamepadState; PAD_COUNT] = Default::default();
        let mut pad_names: Vec<String> = Vec::new();
        let mut pad_on = false;
        let mut sticks = [0f32; 4];
        let mut triggers = [0f32; 2];
        for (i, p) in pads.iter().enumerate() {
            let derived = stick_and_trigger_bits(p.left_stick, p.right_stick, p.triggers);
            // The platform's mask carries the stick and trigger bits too; the input layer derives those itself
            // (`gamepad_state`), so only the button bits go in, as the replay's script columns do.
            let buttons = p.buttons_mask & !derived;
            gamepads[i] = gamepad_state(p.connected, buttons, p.left_stick, p.right_stick, p.triggers);
            if i == 0 && p.connected {
                pad_on = true;
                sticks = [p.left_stick.0, p.left_stick.1, p.right_stick.0, p.right_stick.1];
                triggers = [p.triggers.0, p.triggers.1];
                for bit in 0..32 {
                    let v = 1u32 << bit;
                    if buttons & v != 0 {
                        if let Some(name) = button_name(v) {
                            pad_names.push(name.to_string());
                        }
                    }
                }
            }
        }
        let raw = RawInput { keys: keys.clone(), mouse, gamepads };
        let mut key_names: Vec<String> = keys.iter().map(|k| k.name().to_string()).collect();
        key_names.sort();
        key_names.dedup();
        pad_names.sort();
        pad_names.dedup();
        let row = RawTick {
            tick: self.tick,
            focus: snap.focused,
            keys: key_names,
            mouse_x: snap.mouse.x,
            mouse_y: snap.mouse.y,
            wheel: snap.mouse.scroll_wheel_value,
            buttons: snap.mouse.buttons,
            pad: pad_on,
            pad_buttons: pad_names,
            sticks,
            triggers,
        };
        let (hold, dpad) = self
            .profiles
            .current_profile()
            .map(|p| (p.hotbar_radial_hold_time_required, p.using_dpad_movekeys()))
            .unwrap_or((16, false));
        // The navigator context of `TriggersSet.GetNavigatorDirections` from the values this harness has. The chest and
        // sign edit flags are not in `InputEnv` yet (false here; a named gap in the 9f1 status).
        let navigator = NavigatorContext {
            game_menu: self.env.game_menu,
            ingame_options_window: self.env.ingame_options_window,
            edit_chest: false,
            edit_sign: false,
            player_inventory: self.env.player_inventory,
            talking_to_npc: self.env.local_player.talk_npc != -1,
            using_dpad_movekeys: dpad,
        };
        let (profile, rb, pack, locked) = self.profiles.tick_parts();
        self.state.run_input_tick(profile, rb, &mut *pack, locked, &raw, &mut self.env);
        self.env.effects.clear();
        let ctx = ControlsCtx { hotbar_radial_hold_time_required: hold, navigator, tool_mode: self.tool_mode, smart_axe_after_pickaxe: self.smart_axe, smart_blocks_enabled: self.smart_blocks, ..ControlsCtx::default() };
        reset_controls(&mut self.player);
        let w = controls_from_triggers(&mut self.state, &mut self.env, &mut pack.current, &mut self.player, &ctx);
        let (controls, requests) = ({ w.controls }, { w.requests });
        self.last_words = (controls, requests);
        let mut key = None;
        for (i, down) in trs_input::hotbar_controls::hotbar_keys(&pack.current).iter().enumerate() {
            if *down {
                key = Some(i as i32);
            }
        }
        // The keys of the next and the last slot (`HandleHotbarControls`): with the radial's hold time set they act on release, then wait 8 ticks.
        let of = |t: &trs_input::triggers::TriggersSet| i32::from(t.hotbar_plus()) - i32::from(t.hotbar_minus());
        let mut step = of(if hold == -1 { &pack.current } else { &pack.just_released });
        if self.hotbar_wait > 0 {
            self.hotbar_wait -= 1;
            step = 0;
        } else if step != 0 {
            self.hotbar_wait = 8;
        }
        self.last_hotbar = HotbarInput { key, step, wheel_steps: self.state.scroll_wheel_delta / -120 };

        // The dump line: the raw part as the probe prints it (keys only while focused, as the replay does), then the
        // vanilla tail after the tick.
        let mut read = row.clone();
        if !row.focus {
            read.keys.clear();
        }
        let mut line = format_tick(&read);
        line.push_str(&format_vanilla_tail(&VanillaTail {
            mode: self.state.current_input_mode() as i32,
            cursor: self.state.settings.current_cursor_mode as i32,
            writing: self.state.writing_text,
            mouse: (self.state.mouse_x, self.state.mouse_y),
            scroll_delta: self.state.scroll_wheel_delta,
            sticks: [
                self.state.gamepad_thumbstick_left.0,
                self.state.gamepad_thumbstick_left.1,
                self.state.gamepad_thumbstick_right.0,
                self.state.gamepad_thumbstick_right.1,
            ],
            cur: trigger_bits(&pack.current),
            old: trigger_bits(&pack.old),
            just_pressed: trigger_bits(&pack.just_pressed),
            just_released: trigger_bits(&pack.just_released),
        }));
        if self.words {
            line.push_str(&format!(" controls=0x{controls:08x} requests=0x{requests:08x}"));
        }
        if let Some(rec) = self.record.as_mut() {
            let _ = writeln!(rec, "{}", script_row(&row));
            let _ = rec.flush();
        }
        if crate::switches::debug_log() {
            println!("{line}");
        }
        self.tick += 1;
        line
    }

    /// The hotbar key and wheel of the last tick.
    pub fn hotbar(&self) -> HotbarInput {
        self.last_hotbar
    }

    /// The last input word built (controls, requests).
    pub fn favourite_held(&self) -> bool {
        self.favourite
    }

    /// `journey`: the key of the Journey menu still opens it.
    pub fn keep_for_a_window(&mut self, journey: bool) {
        self.last_words = crate::keyboard_mode::for_a_window(self.last_words);
        if !journey {
            self.last_words.0 &= !terraria_rs::sim::input::IN_CREATIVE_MENU;
        }
    }
    pub fn last_words(&self) -> (u32, u32) {
        self.last_words
    }
}

/// One row of `input_script.tsv` for a tick (the columns of `replay::SCRIPT_HEADER`).
pub fn script_row(t: &RawTick) -> String {
    let names = |v: &[String]| if v.is_empty() { "-".to_string() } else { v.join(",") };
    let buttons: String = t.buttons.iter().map(|b| if *b { '1' } else { '0' }).collect();
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        t.tick,
        u8::from(t.focus),
        names(&t.keys),
        t.mouse_x,
        t.mouse_y,
        t.wheel,
        buttons,
        u8::from(t.pad),
        names(&t.pad_buttons),
        t.sticks[0],
        t.sticks[1],
        t.sticks[2],
        t.sticks[3],
        t.triggers[0],
        t.triggers[1],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::input::IN_LEFT;
    use trs_input::replay::parse_script;

    #[test]
    fn the_profiles_folder_follows_the_save_folder_then_the_config() {
        use std::ffi::OsString;
        let o = |s: &str| Some(OsString::from(s));
        assert_eq!(profiles_dir_from(o("/s"), o("/c/config.json")).as_deref(), Some("/s"));
        assert_eq!(profiles_dir_from(None, o("/c/config.json")).as_deref(), Some("/c"));
        assert_eq!(profiles_dir_from(None, o("config.json")).as_deref(), Some("."));
        assert_eq!(profiles_dir_from(None, None), None);
    }


    fn key(sc: u32, kc: u32, pressed: bool) -> Event {
        Event::Key { scancode: sc, keycode: kc, pressed, repeat: false }
    }

    fn snap(h: &mut InputHarness, events: &[Event], focused: bool) -> String {
        let mut c = std::mem::take(&mut h.collector);
        for e in events {
            c.push(e);
        }
        if !focused {
            c.push(&Event::FocusLost);
        }
        let s = c.snapshot();
        h.collector = c;
        h.frame_with(s, [PlatformGamepad::default(); PAD_COUNT])
    }

    /// Script 1 (keyboard, focus loss) through the live path: the lines of ticks 2 and 3 are the replay's expectations
    /// (replay.rs, `script1_keyboard_focus_loss_ticks_2_to_4`), so the collector, the focus rule and the tail agree.
    #[test]
    fn script1_through_the_collector_matches_the_replay_lines() {
        let mut h = InputHarness::with_profiles_dir(None);
        let zero_pad = "pad=0 padbuttons=- sticks=0.000,0.000,0.000,0.000 triggers=0.000,0.000";
        let zero_sticks = "psticks=0.000,0.000,0.000,0.000";
        let bits = |idx: &[usize]| -> String { (0..60).map(|i| if idx.contains(&i) { '1' } else { '0' }).collect() };
        // Tick 0: the mouse moves to 400,300 (the replay's start).
        let mv = Event::MouseMove { x: 400.0, y: 300.0, dx: 0.0, dy: 0.0 };
        let l0 = snap(&mut h, &[mv.clone()], true);
        assert!(l0.starts_with("tick=0 focus=1 keys=- mouse=400,300"), "{l0}");
        // Tick 1: A is pressed (USB HID 4, SDL keycode 'a'); the trigger is processed at tick 2. The mode is not compared: the
        // window's first mouse move (from 0,0) set the mouse mode at tick 0, which the replay (no move) does not do.
        let l1 = snap(&mut h, &[key(4, 97, true)], true);
        assert!(l1.starts_with("tick=1 focus=1 keys=A mouse=400,300 wheel=0 buttons=00000 "), "{l1}");
        assert!(l1.ends_with(&format!("cur={} old={} jp={} jr={}", bits(&[]), bits(&[]), bits(&[]), bits(&[]))), "{l1}");
        // Tick 2: D is pressed too.
        let l2 = snap(&mut h, &[key(7, 100, true)], true);
        let want2 = format!(
            "tick=2 focus=1 keys=A,D mouse=400,300 wheel=0 buttons=00000 {zero_pad} mode=0 cursor=0 writing=0 pmouse=400,300 pscroll=0 {zero_sticks} cur={} old={} jp={} jr={}",
            bits(&[4]), bits(&[]), bits(&[4]), bits(&[])
        );
        assert_eq!(l2, want2);
        // Tick 3: the window loses focus; the keys are not read, the triggers are kept.
        let l3 = snap(&mut h, &[], false);
        let want3 = format!(
            "tick=3 focus=0 keys=- mouse=400,300 wheel=0 buttons=00000 {zero_pad} mode=0 cursor=0 writing=0 pmouse=400,300 pscroll=0 {zero_sticks} cur={} old={} jp={} jr={}",
            bits(&[4, 5]), bits(&[4]), bits(&[5]), bits(&[])
        );
        assert_eq!(l3, want3);
    }

    #[test]
    fn the_words_of_the_live_path_are_the_left_and_right_bits() {
        let mut h = InputHarness::with_profiles_dir(None);
        snap(&mut h, &[Event::MouseMove { x: 400.0, y: 300.0, dx: 0.0, dy: 0.0 }], true);
        snap(&mut h, &[key(4, 97, true)], true);
        // The second word carries the wire tool's choice (red at the start).
        assert_eq!(h.last_words(), (0, 1 << 8), "tick 1: the A press is processed at tick 2");
        snap(&mut h, &[key(7, 100, true)], true);
        assert_eq!(h.last_words(), (IN_LEFT, 1 << 8));
    }

    #[test]
    fn a_script_row_parses_back_as_the_same_tick() {
        let text = "tick\tfocus\tkeys\tmouse_x\tmouse_y\twheel\tbuttons\tpad\tpad_buttons\tlx\tly\trx\try\tlt\trt\n\
                    0\t1\tA,LeftShift\t410\t310\t120\t10100\t1\tA,LeftShoulder\t0.5\t-0.25\t0\t0\t0\t0.5\n";
        let ticks = parse_script(text).unwrap();
        let row = script_row(&ticks[0]);
        assert_eq!(parse_script(&format!("{SCRIPT_HEADER}\n{row}\n")).unwrap(), ticks);
    }
}
