//! Plan 72, 10a.9 item 4 (2026-12-19 batch): the ingame options' Controls screen on the native client (`UIManageControls` in
//! `trs_ui::controls_screen`) over a `PlayerInputProfile` (`trs_input`) that the client holds; the input
//! ticks read a copy of it (`take_edited`), and it is saved in vanilla's profile file.
//!
//! What the screen's outs do here: `Back` closes the screen (vanilla `Main.menuMode = 1127` and `IngameFancyUI.Close`);
//! `BeginRebind` starts a capture (`PlayerInput.ListenFor`): the input tick takes the next
//! key or button, whatever it is (`take_captured`); `ResetToDefaults` copies one
//! settings group from the original (the named source preset). The profile switch (`SetSelectedProfile`, the five profiles of
//! vanilla's `Profiles` in order, Custom selected), the toggles (D-pad layouts, thumbstick inversion, dash control, pan modes,
//! glyph style) and the sliders (deadzones, hotbar radial hold time, inventory move cooldown) are performed here. Glyph style and
//! dash control are client-kept (memory only, like the profile).

use std::collections::HashMap;

use trs_input::xna::keys_from_sdl_keycode;
use trs_input::xna_gen::Keys;
use trs_platform::{Event, MouseButton};
use trs_input::enums::{InputMode as InInputMode, PresetProfiles};
use trs_input::profile::{ButtonControlMode as InButtonMode, PlayerInputProfile};
use trs_render::ui::{UiBatch, UiError};
use trs_ui::controls_screen::{ButtonControlMode, ControlsBindings, ControlsInput, ControlsScreen, ControlsTexts, ControlsValues, DashPreference, InputMode};
use trs_ui::controls_screen_c::{ControlsOption, ControlsOut, DpadKind, ResetGroup, Stick};
use trs_ui::draw::{Assets, DrawInput};
use trs_ui::textdraw::TextInput;
use trs_ui::user_interface::FrameInput;

/// The name a key or a mouse button has in the binds, whether it went down, and whether that is a repeat.
pub fn press_name(e: &Event) -> Option<(&'static str, bool, bool)> {
    match *e {
        Event::Key { keycode, pressed, repeat, .. } => Some((keys_from_sdl_keycode(keycode), pressed, repeat)).filter(|k| k.0 != Keys::None).map(|(k, p, r)| (k.name(), p, r)),
        Event::MouseButton { button, pressed, .. } => Some((
            match button {
                MouseButton::Left => "Mouse1",
                MouseButton::Right => "Mouse2",
                MouseButton::Middle => "Mouse3",
                MouseButton::X1 => "Mouse4",
                MouseButton::X2 => "Mouse5",
            },
            pressed,
            false,
        )),
        _ => None,
    }
}

/// A profile at vanilla's default preset for every mode (`PlayerInputProfile.Initialize`, the generated reset table).
pub fn default_profile(name: &str) -> PlayerInputProfile {
    let mut p = PlayerInputProfile::new(name);
    p.initialize(PresetProfiles::Redigit, &mut |c, style, mode| trs_input::presets_gen::reset(c, style, mode));
    p
}

/// A profile at a named preset (`new PlayerInputProfile(name)` then `Initialize(preset)`).
pub fn preset_profile(name: &str, preset: PresetProfiles) -> PlayerInputProfile {
    let mut p = PlayerInputProfile::new(name);
    p.initialize(preset, &mut |c, style, mode| trs_input::presets_gen::reset(c, style, mode));
    p
}

/// `PlayerInput.Initialize`'s `Profiles` in insertion order, and the selected one (`SetSelectedProfile("Custom")`).
pub const SELECTED_PROFILE_NAME: &str = "Custom";
/// `PlayerInput.OriginalProfiles`: the four presets the reset groups copy from (no Custom).
const ORIGINAL_PRESETS: [(&str, PresetProfiles); 4] = [
    ("Redigit's Pick", PresetProfiles::Redigit),
    ("Yoraiz0r's Pick", PresetProfiles::Yoraiz0r),
    ("Console (Playstation)", PresetProfiles::ConsolePS),
    ("Console (Xbox)", PresetProfiles::ConsoleXBox),
];

/// The D-pad binds of the snap and radial layouts, in `DPadUp`, `DPadRight`, `DPadDown`, `DPadLeft` order.
const DPAD_KEYS: [&str; 4] = ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"];

/// The text keys of the page and of its rows (`UIManageControls`, `UIKeybindingListItem.GetFriendlyName`).
pub const TEXT_KEYS: [&str; 23] = [
    "UI.Keybindings",
    "UI.Back",
    "UI.ControllerGlyphAuto",
    "UI.ControllerGlyphPlayStation",
    "UI.ControllerGlyphSwitch",
    "UI.ControllerGlyphXbox",
    "UI.ArmorSetAbility",
    "UI.Dash",
    "UI.DoubleTapDash",
    "UI.Loadout1",
    "UI.Loadout2",
    "UI.Loadout3",
    "UI.NextLoadout",
    "UI.PreviousLoadout",
    "UI.PanControlMode",
    "UI.PanControlMode_Click",
    "UI.PanControlMode_Hold",
    "UI.PanControlMode_OffAlways",
    "UI.PanControlMode_OnAlways",
    "UI.ToggleCameraMode",
    "UI.ToggleCreativeMenu",
    "UI.ZoomIn",
    "UI.ZoomOut",
];

/// The screen's texts from the caller's lookups: `Lang.menu` by its vanilla index and the text keys (`UI.Keybindings`, `UI.Back`).
pub fn texts(menu: &dyn Fn(usize) -> String, lookup: &dyn Fn(&str) -> String) -> ControlsTexts {
    ControlsTexts {
        keybindings: lookup("UI.Keybindings"),
        back: lookup("UI.Back"),
        menu_164: menu(164),
        menu_243: menu(243),
        menu_165: menu(165),
        menu_166: menu(166),
        menu_167: menu(167),
        menu_198: menu(198),
        glyph_auto: lookup("UI.ControllerGlyphAuto"),
        glyph_playstation: lookup("UI.ControllerGlyphPlayStation"),
        glyph_switch: lookup("UI.ControllerGlyphSwitch"),
        glyph_xbox: lookup("UI.ControllerGlyphXbox"),
        // `Lang.menu` rows of the binds, the switches and the sliders.
        lang_menu: std::iter::once(86).chain(148..=252).map(|n| (n as i32, menu(n))).collect(),
        lang_ui: TEXT_KEYS.iter().map(|k| (k.to_string(), lookup(k))).collect(),
    }
}

/// What the caller does after one out: the screen closed, or nothing that the caller must perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsEffect {
    None,
    /// The screen closed (`Back`); the caller sets the menu mode or the fancy UI state.
    Closed,
}

/// The page says that it is the one of games with mods.
pub fn name_modded(t: &mut ControlsTexts) {
    t.keybindings += " (Modded)";
}

/// The profiles that are not in use: those of games with mods, or without.
struct Side {
    profile: PlayerInputProfile,
    profiles: Vec<PlayerInputProfile>,
    selected: usize,
    file: Option<trs_input::player_input_profiles::InputProfiles>,
}

/// The client's Controls screen and the profile it edits (client-kept, memory only).
pub struct ControlsClient {
    /// `PlayerInput.CurrentProfile` (the selected entry of `profiles`).
    pub profile: PlayerInputProfile,
    /// `PlayerInput.Profiles`: the five profiles in vanilla's order; the entry at `selected` is stale while `profile` is loaded.
    profiles: Vec<PlayerInputProfile>,
    /// The index of the selected profile in `profiles`.
    selected: usize,
    /// `PlayerInput.OriginalProfiles`: the presets the reset groups copy from, by name.
    originals: Vec<PlayerInputProfile>,
    /// `GlyphTagHandler.GlyphStyle` (-1 auto, 1 PlayStation, 2 Switch, else Xbox): client-kept, memory only.
    glyph_style: i32,
    /// `Player.Settings.DashControl`: client-kept, memory only.
    dash_control: DashPreference,
    /// The open screen (`IngameFancyUI.OpenKeybinds`); `None` when closed.
    pub screen: Option<ControlsScreen>,
    /// `PlayerInput.ListeningTrigger`: the bind the next key sets, and the mode it is set in.
    pub listening: Option<(String, InputMode)>,
    /// The keys of mods and of Quality of Life (`MenuClient::mod_keys`), and the one that waits for a key. They are saved with the settings of the mods, not in the profile.
    pub mod_keys: Vec<[String; 4]>,
    pub mod_listening: Option<String>,
    /// The mode for the keyboard alone (`keyboard_mode`): a row of its own on the page, kept as the keys of mods are. The second: it was changed there and is not saved yet.
    pub keyboard_only: bool,
    pub keyboard_only_changed: bool,
    /// The screen's clock: one vanilla tick (1000/60 ms) per update (the real frame clock is owed).
    clock_ms: f64,
    /// Plan 72, 10a.12 close-out 2d: vanilla's profile file (`Main.InputProfiles`), when a profiles folder was attached.
    file: Option<trs_input::player_input_profiles::InputProfiles>,
    /// The profile is not yet the input ticks'.
    edited: bool,
    /// The profiles in use are those of games with mods.
    modded: bool,
    other: Option<Side>,
    /// Where the profiles of games with mods lie. They begin as a copy of the others, when they are first used.
    modded_folder: Option<std::path::PathBuf>,
}

impl Default for ControlsClient {
    fn default() -> Self {
        Self::new()
    }
}

/// `Lang.InitGlobalSubstitutions`, for what the texts say of the keys (`GenerateRawInputList`: the names with `/` between them, the
/// mouse's two buttons in words). `[no quick trash, no left shift trash, up and down reversed]` are the settings some of them follow.
pub fn name_keys(profile: &PlayerInputProfile, texts: &mut trs_lang::LanguageManager, [no_trash, no_shift, reversed]: [bool; 3]) {
    use trs_lang::Arg;
    const BINDS: [(&str, &str); 16] = [
        ("InputTriggerUI_BuildFromInventory", "QuickMount"),
        ("InputTrigger_QuickEquip", "Grapple"),
        ("InputTrigger_Grapple", "Grapple"),
        ("InputTrigger_LockOn", "LockOn"),
        ("InputTrigger_RadialQuickbar", "HotbarMinus"),
        ("InputTrigger_RadialHotbar", "HotbarPlus"),
        ("InputTrigger_SmartCursor", "SmartCursor"),
        ("InputTrigger_UseOrAttack", "MouseLeft"),
        ("InputTrigger_Jump", "Jump"),
        ("InputTrigger_InteractWithTile", "MouseRight"),
        ("InputTrigger_InteractWithTileUI", "MouseRight"),
        ("InputTrigger_ToggleOrOpen", "MouseRight"),
        ("InputTrigger_SmartSelect", "SmartSelect"),
        ("InputTrigger_Mount", "QuickMount"),
        ("InputTrigger_Healing", "QuickHeal"),
        ("InputTrigger_ManaHealing", "QuickMana"),
    ];
    let keys = &profile.mode(InInputMode::Keyboard).key_status;
    let said = |k: &str| texts.get_text_value(k).unwrap_or_default();
    let list = |bind: &str| {
        let names = keys.get(bind).map_or(&[][..], |l| &l[..]).iter().map(|k| match k.as_str() {
            "Mouse1" => said("Controls.LeftClick"),
            "Mouse2" => said("Controls.RightClick"),
            k => k.to_string(),
        });
        names.collect::<Vec<_>>().join("/")
    };
    let mut all: Vec<(&str, Arg)> = BINDS.iter().map(|(n, b)| (*n, Arg::Str(list(b)))).collect();
    all.push(("InputTrigger_QuickBuff", Arg::Str(list("QuickBuff"))));
    all.push(("InputTriggerUI_FavoriteItem", Arg::Str("LeftAlt".into())));
    all.push(("InputTriggerUI_TrashEnabled", Arg::Bool(!no_trash)));
    all.push(("InputTriggerUI_Trash", Arg::Str(said(if no_shift { "Controls.Control" } else { "Controls.Shift" }))));
    all.push(("ToggleArmorSetBonusKey", Arg::Str(said(if reversed { "Key.UP" } else { "Key.DOWN" }))));
    texts.globals.extend(all.into_iter().map(|(n, v)| (n.to_string(), v)));
}

/// The trs_ui mode as the profile's mode (the same five, in vanilla's order).
pub fn in_mode(m: InputMode) -> InInputMode {
    match m {
        InputMode::Keyboard => InInputMode::Keyboard,
        InputMode::KeyboardUI => InInputMode::KeyboardUI,
        InputMode::Mouse => InInputMode::Mouse,
        InputMode::XBoxGamepad => InInputMode::XBoxGamepad,
        InputMode::XBoxGamepadUI => InInputMode::XBoxGamepadUI,
    }
}

fn ui_pan(m: InButtonMode) -> ButtonControlMode {
    match m.0 {
        1 => ButtonControlMode::Click,
        2 => ButtonControlMode::OnAlways,
        3 => ButtonControlMode::OffAlways,
        _ => ButtonControlMode::Hold,
    }
}

impl ControlsClient {
    /// The default profile: vanilla's default preset for every mode (`PlayerInputProfile.Initialize`), and the original is the same.
    pub fn new() -> Self {
        let profiles = vec![
            preset_profile("Redigit's Pick", PresetProfiles::Redigit),
            preset_profile("Yoraiz0r's Pick", PresetProfiles::Yoraiz0r),
            preset_profile("Console (Playstation)", PresetProfiles::ConsolePS),
            preset_profile("Console (Xbox)", PresetProfiles::ConsoleXBox),
            preset_profile(SELECTED_PROFILE_NAME, PresetProfiles::Redigit),
        ];
        let selected = profiles.iter().position(|p| p.name == SELECTED_PROFILE_NAME).unwrap_or(0);
        let profile = profiles[selected].clone();
        let originals = ORIGINAL_PRESETS.iter().map(|(n, preset)| preset_profile(n, *preset)).collect();
        ControlsClient {
            profile,
            profiles,
            selected,
            originals,
            glyph_style: -1,
            dash_control: DashPreference::AllowDoubleTap,
            screen: None,
            listening: None,
            mod_keys: vec![],
            mod_listening: None,
            keyboard_only: false,
            keyboard_only_changed: false,
            clock_ms: 0.0,
            file: None,
            edited: true,
            modded: false,
            other: None,
            modded_folder: None,
        }
    }

    /// The folder of the saves with mods: their controls are read, if there are some.
    pub fn attach_modded(&mut self, dir: &std::path::Path) {
        let mut c = ControlsClient::new();
        if c.attach_profile_file(dir) {
            self.other = Some(Side { profile: c.profile, profiles: c.profiles, selected: c.selected, file: c.file });
        }
        self.modded_folder = Some(dir.to_path_buf());
    }

    /// The controls of games with mods, or without. Nothing changes where there is no folder for the first.
    pub fn use_side(&mut self, modded: bool) {
        let Some(dir) = self.modded_folder.as_ref().filter(|_| self.modded != modded) else { return };
        let mut o = self.other.take().unwrap_or_else(|| {
            let mut file = trs_input::player_input_profiles::InputProfiles::new();
            file.initialize(dir);
            Side { profile: self.profile.clone(), profiles: self.profiles.clone(), selected: self.selected, file: Some(file) }
        });
        std::mem::swap(&mut self.profile, &mut o.profile);
        std::mem::swap(&mut self.profiles, &mut o.profiles);
        std::mem::swap(&mut self.selected, &mut o.selected);
        std::mem::swap(&mut self.file, &mut o.file);
        (self.other, self.modded, self.edited) = (Some(o), modded, true);
    }

    /// Plan 72, 10a.12 close-out 2d: names `dir/input profiles.json` as the profile file and reads it (`InputProfiles::initialize` then
    /// `load`): every profile the file holds replaces the one of the same name here, and the saved selection is selected. A missing or
    /// unreadable file leaves the presets. Returns true when the file was read.
    pub fn attach_profile_file(&mut self, dir: &std::path::Path) -> bool {
        let mut ip = trs_input::player_input_profiles::InputProfiles::new();
        ip.initialize(dir);
        ip.load();
        let mut read = false;
        // `load` leaves the presets in place when the file holds no profile; only a name the file has replaces ours.
        if ip.file.data().keys().iter().any(|k| self.profiles.iter().any(|q| q.name == *k)) {
            for (name, loaded) in ip.profiles.iter() {
                if !ip.file.data().contains_key(name) {
                    continue;
                }
                if let Some(slot) = self.profiles.iter_mut().find(|q| q.name == name) {
                    *slot = loaded.clone();
                    read = true;
                }
            }
            if let Some(i) = ip.selected_profile().and_then(|n| self.profiles.iter().position(|q| q.name == n)) {
                self.selected = i;
            }
            self.profile = self.profiles[self.selected].clone();
        }
        self.file = Some(ip);
        read
    }

    /// `PlayerInput.Save()` at vanilla's save point (`controls_glue::save_settings`): written only when `config_saved` (the `config.json` write
    /// succeeded) and a folder is attached. The current profile goes back into the list first. False when nothing was written.
    pub fn save_profile_file(&mut self, config_saved: bool) -> bool {
        if !config_saved {
            return false;
        }
        self.profiles[self.selected] = self.profile.clone();
        // Those of games with mods are written once there is a folder for them.
        if self.modded {
            if let Err(e) = self.modded_folder.as_ref().map_or(Ok(()), |d| trs_saveguard::create_dir_all(d)) {
                eprintln!("[client] the controls of games with mods cannot be written: {e}");
            }
        }
        let Some(ip) = self.file.as_mut() else { return false };
        for p in &self.profiles {
            ip.profiles.set(&p.name, p.clone());
        }
        ip.set_selected_profile(&self.profile.name);
        ip.save()
    }

    pub fn is_open(&self) -> bool {
        self.screen.is_some()
    }

    /// The screen's values from the profile: the bindings of every mode (the key lists), the names, the pan modes and the
    /// thumbstick inversions (`CurrentProfile.KeyStatus` and the rest, Main.cs names).
    pub fn values(&self) -> ControlsValues {
        let mut by_mode: [HashMap<String, Vec<String>>; 5] = Default::default();
        for (idx, mode) in [InputMode::Keyboard, InputMode::KeyboardUI, InputMode::Mouse, InputMode::XBoxGamepad, InputMode::XBoxGamepadUI].into_iter().enumerate() {
            // The profile has no Mouse mode (`PlayerInputProfile.mode` panics on it): the screen's Mouse list stays empty.
            if mode == InputMode::Mouse {
                continue;
            }
            for (bind, keys) in self.profile.mode(in_mode(mode)).key_status.iter() {
                by_mode[idx].insert(bind.to_string(), keys.clone());
            }
        }
        let p = &self.profile;
        ControlsValues {
            allow_editing: p.allow_editing,
            profile_name: p.name.clone(),
            profile_show_name: p.show_name().to_string(),
            profile_names: self.profiles.iter().map(|q| q.name.clone()).collect(),
            original_profile_names: self.originals.iter().map(|q| q.name.clone()).collect(),
            glyph_style: self.glyph_style,
            dash_control: self.dash_control,
            pan_keyboard: ui_pan(p.pan_control_keyboard),
            pan_gamepad: ui_pan(p.pan_control_gamepad),
            thumbstick_invert: [p.left_thumbstick_invert_x, p.left_thumbstick_invert_y, p.right_thumbstick_invert_x, p.right_thumbstick_invert_y],
            listening_trigger: self.listening.as_ref().map(|(b, _)| b.clone()).or_else(|| self.mod_listening.clone()),
            bindings: ControlsBindings { by_mode },
            mods: {
                use crate::keyboard_mode::{OPTION, TITLE};
                std::iter::once([OPTION, TITLE, if self.keyboard_only { "On" } else { "Off" }, TITLE].map(String::from)).chain(self.mod_keys.iter().cloned()).collect()
            },
            sliders: trs_ui::controls_items::SliderValues {
                triggers_deadzone: p.triggers_deadzone,
                interface_deadzone_x: p.interface_deadzone_x,
                left_thumbstick_deadzone_x: p.left_thumbstick_deadzone_x,
                left_thumbstick_deadzone_y: p.left_thumbstick_deadzone_y,
                right_thumbstick_deadzone_x: p.right_thumbstick_deadzone_x,
                right_thumbstick_deadzone_y: p.right_thumbstick_deadzone_y,
                hotbar_radial_hold_time: p.hotbar_radial_hold_time_required,
                inventory_move_cd: p.inventory_move_cd,
            },
        }
    }

    /// `UIManageControls` is opened (`IngameFancyUI.OpenKeybinds`). The texts are the caller's localisation.
    pub fn open(&mut self, assets: &Assets, screen: [f32; 2], ui_scale: f32, texts: ControlsTexts, game_menu: bool) {
        let input = ControlsInput {
            screen,
            ui_scale,
            texts,
            our_favorite: [255, 231, 69, 255],
            values: self.values(),
            assets: assets.clone(),
            factory: None,
        };
        let mut page = ControlsScreen::new(input);
        // Without this the page has no state and gets no hover, wheel or click. The button that opened it counts as still down.
        let at = FrameInput { mouse: [-1.0; 2], left: true, right: false, scroll: 0, total_ms: self.clock_ms, elapsed_ms: 0.0, game_menu, ignore_mouse_interface: false };
        page.open(&at, game_menu);
        self.screen = Some(page);
        self.listening = None;
        self.mod_listening = None;
    }

    /// Closes the screen and ends any capture (`IngameFancyUI.Close` for the controls, Escape's fancy branch).
    pub fn close(&mut self) {
        self.screen = None;
        self.listening = None;
        self.mod_listening = None;
    }
    /// What is typed goes to the search of the page: it is open, and no key is waited for.
    pub fn writes(&self) -> bool {
        self.is_open() && self.listening.is_none() && self.mod_listening.is_none()
    }
    /// The text and the keys of this frame.
    pub fn write(&mut self, typed: &str, keys: &[u32]) {
        let true = self.writes() else { return };
        let Some(s) = &mut self.screen else { return };
        let mut t = s.search().to_string();
        t.extend(typed.chars().filter(|c| !c.is_control()));
        keys.iter().filter(|k| **k == 8).for_each(|_| drop(t.pop()));
        s.search_for(&t.chars().take(40).collect::<String>());
    }
    /// Escape empties the search first. False when it was empty.
    pub fn no_search(&mut self) -> bool {
        let there = self.screen.as_mut().filter(|s| !s.search().is_empty());
        there.map(|s| s.search_for("")).is_some()
    }
    /// The keys of the mods as they are set now.
    pub fn set_mod_keys(&mut self, all: Vec<[String; 4]>) {
        self.mod_keys = all;
        self.refresh_values();
    }
    /// Escape while a mod's key is waited for: it stays what it was.
    pub fn no_mod_key(&mut self) -> bool {
        let waited = self.mod_listening.take().is_some();
        self.refresh_values();
        waited
    }

    /// One frame of the screen: its update (the clicks), the outs of the update and of the draw, applied in order. Returns the
    /// effect of the outs (the screen closed or not). Nothing happens while closed.
    pub fn update(&mut self, input: &FrameInput) -> ControlsEffect {
        let Some(screen) = self.screen.as_mut() else { return ControlsEffect::None };
        let mut outs = screen.update(input);
        outs.extend(screen.take_draw_events());
        self.apply_outs(outs)
    }

    /// One frame's update from the raw mouse and clock (`FrameInput` has no default, so the caller's values are passed here).
    pub fn update_at(&mut self, mouse: [f32; 2], left: bool, right: bool) -> ControlsEffect {
        let elapsed_ms = 1000.0 / 60.0;
        self.clock_ms += elapsed_ms;
        let input = FrameInput { mouse, left, right, scroll: crate::wheel::for_pages(), total_ms: self.clock_ms, elapsed_ms, game_menu: false, ignore_mouse_interface: false };
        self.update(&input)
    }

    /// The screen's draw (after `update` this frame). The outs of the draw are applied by the next `update`.
    pub fn draw(&mut self, mouse: [f32; 2], left: bool, batch: &mut UiBatch) -> Result<(), UiError> {
        let Some(screen) = self.screen.as_mut() else { return Ok(()) };
        let din = DrawInput { mouse, left, trigger_left: false, ignore_mouse_interface: false, using_gamepad: false, text: TextInput { pulse: 0, mouse, glyph_time: 0.0 } };
        screen.draw(&din, batch)
    }

    /// The key was taken (`InputHarness::captured`): the profile has it, and the page shows it.
    pub fn take_captured(&mut self, profile: &PlayerInputProfile) {
        self.profile = profile.clone();
        self.listening = None;
        self.edited = true;
        self.refresh_values();
    }

    /// Whether the profile changed since the last call: the input ticks then get it.
    pub fn take_edited(&mut self) -> bool {
        std::mem::take(&mut self.edited)
    }

    /// Whether a key or a mouse button (its name, [`press_name`]) is one of the bind's in the game.
    pub fn bound(&self, bind: &str, name: &str) -> bool {
        self.profile.mode(InInputMode::Keyboard).key_status.get(bind).is_some_and(|l| l.iter().any(|k| k == name))
    }

    /// Stores the loaded profile back into `profiles` and loads the entry at `index` (`SetSelectedProfile`).
    fn select(&mut self, index: usize) {
        self.profiles[self.selected] = self.profile.clone();
        self.selected = index;
        self.profile = self.profiles[index].clone();
    }

    /// The source preset of a reset (`OriginalProfiles[name]`); the first preset when the name has none.
    fn original_named(&self, name: &str) -> PlayerInputProfile {
        self.originals.iter().find(|q| q.name == name).unwrap_or(&self.originals[0]).clone()
    }

    fn refresh_values(&mut self) {
        let values = self.values();
        if let Some(screen) = self.screen.as_mut() {
            screen.set_values(values);
        }
    }

    fn apply_outs(&mut self, outs: Vec<ControlsOut>) -> ControlsEffect {
        let mut effect = ControlsEffect::None;
        for o in outs {
            match o {
                ControlsOut::Back { .. } => {
                    self.close();
                    effect = ControlsEffect::Closed;
                }
                ControlsOut::BeginRebind { bind_name, input_mode } => {
                    if bind_name.as_deref() == Some(crate::keyboard_mode::OPTION) {
                        (self.keyboard_only, self.keyboard_only_changed) = (!self.keyboard_only, true);
                        self.refresh_values();
                    } else if let Some(b) = bind_name {
                        // `mod:key`: no bind of the game is called so.
                        (self.listening, self.mod_listening) = if b.contains(':') { (None, Some(b)) } else { (Some((b, input_mode)), None) };
                        self.refresh_values();
                    }
                }
                ControlsOut::SwitchProfile { name } => {
                    // The next profile of the keys after the current one, wrapping (the screen names the next one).
                    if let Some(i) = self.profiles.iter().position(|q| q.name == name) {
                        self.select(i);
                        self.edited = true;
                        self.listening = None;
                    }
                    self.refresh_values();
                }
                ControlsOut::ResetToDefaults { group, source_profile, input_mode } => {
                    let m = in_mode(input_mode);
                    let original = self.original_named(&source_profile);
                    self.edited = true;
                    match group {
                        ResetGroup::Gameplay => self.profile.copy_gameplay_settings_from(&original, m),
                        ResetGroup::Hotbar => self.profile.copy_hotbar_settings_from(&original, m),
                        ResetGroup::Map => self.profile.copy_map_settings_from(&original, m),
                        ResetGroup::Gamepad => self.profile.copy_gamepad_settings_from(&original, m),
                        ResetGroup::GamepadAdvanced => self.profile.copy_gamepad_advanced_settings_from(&original, m),
                    }
                    self.refresh_values();
                }
                ControlsOut::ToggleOption(option) => {
                    self.toggle(option);
                    self.edited = true;
                    self.refresh_values();
                }
                ControlsOut::Slider(change) => {
                    self.slide(change);
                    self.edited = true;
                    self.refresh_values();
                }
            }
        }
        effect
    }
}

impl ControlsClient {
    /// `ControlsOption`s: the D-pad layouts (`sp1`, `sp2`), the thumbstick inversion (`sp14`..`sp17`), dash control (`sp20`), the
    /// pan modes (`sp21`, `sp22`) and the glyph style (client-kept).
    fn toggle(&mut self, option: ControlsOption) {
        match option {
            ControlsOption::DpadLayout { which, enable } => {
                let prefix = match which {
                    DpadKind::Snap => "DpadSnap",
                    DpadKind::Radial => "DpadRadial",
                };
                let other = match which {
                    DpadKind::Snap => "DpadRadial",
                    DpadKind::Radial => "DpadSnap",
                };
                // Vanilla sets the four binds of the chosen layout in both gamepad modes; the other layout's binds are cleared.
                for mode in [InInputMode::XBoxGamepad, InInputMode::XBoxGamepadUI] {
                    let kc = self.profile.mode_mut(mode);
                    for (i, key) in DPAD_KEYS.iter().enumerate() {
                        let on = if enable { vec![key.to_string()] } else { Vec::new() };
                        kc.key_status.set(&format!("{prefix}{}", i + 1), on);
                        kc.key_status.set(&format!("{other}{}", i + 1), Vec::new());
                    }
                }
            }
            ControlsOption::ThumbstickInvert { stick, value } => match stick {
                Stick::LeftX => self.profile.left_thumbstick_invert_x = value,
                Stick::LeftY => self.profile.left_thumbstick_invert_y = value,
                Stick::RightX => self.profile.right_thumbstick_invert_x = value,
                Stick::RightY => self.profile.right_thumbstick_invert_y = value,
            },
            ControlsOption::DashControl { value } => self.dash_control = value,
            ControlsOption::PanControl { gamepad, value } => {
                if gamepad {
                    self.profile.pan_control_gamepad = in_pan(value);
                } else {
                    self.profile.pan_control_keyboard = in_pan(value);
                }
            }
            ControlsOption::GlyphStyle { value } => self.glyph_style = value,
        }
    }

    /// A slider's write: the bind names the deadzone (`sp3` to `sp8`); the other two settings are their own fields.
    fn slide(&mut self, change: trs_ui::controls_items::SliderChange) {
        use trs_ui::controls_items::SliderSetting;
        let p = &mut self.profile;
        match change.setting {
            SliderSetting::Deadzone(v) => match change.bind.as_str() {
                "sp3" => p.triggers_deadzone = v,
                "sp4" => p.interface_deadzone_x = v,
                "sp5" => p.left_thumbstick_deadzone_x = v,
                "sp6" => p.left_thumbstick_deadzone_y = v,
                "sp7" => p.right_thumbstick_deadzone_x = v,
                _ => p.right_thumbstick_deadzone_y = v,
            },
            SliderSetting::HotbarRadialHoldTime(v) => p.hotbar_radial_hold_time_required = v,
            SliderSetting::InventoryMoveCd(v) => p.inventory_move_cd = v,
        }
    }
}

/// The screen's pan mode as the profile's (the same four).
fn in_pan(m: ButtonControlMode) -> InButtonMode {
    match m {
        ButtonControlMode::Hold => InButtonMode::HOLD,
        ButtonControlMode::Click => InButtonMode::CLICK,
        ButtonControlMode::OnAlways => InButtonMode::ON_ALWAYS,
        ButtonControlMode::OffAlways => InButtonMode::OFF_ALWAYS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(c: &ControlsClient, mode: InputMode, bind: &str) -> Vec<String> {
        c.values().bindings.keys(mode, bind).to_vec()
    }

    /// Plan 72, 10a.9 follow-up item 2: vanilla has one `Main.ManageControlsMenu` object for the title and the in-game options,
    /// so a bind set on one opening is the profile of the next, whichever screen opens it. The client keeps one instance
    /// (`MenuClient::controls`), and this test pins the state that is kept across close and reopen.
    #[test]
    fn the_profile_file_round_trips_through_the_controls_client_and_keeps_foreign_keys() {
        let dir = std::env::temp_dir().join(format!("trs-controls-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("input profiles.json"), "{\n  \"Foreign Tool\": 7\n}").unwrap();
        let mut c = ControlsClient::new();
        assert!(!c.attach_profile_file(&dir), "a file without a profile of ours reads nothing");
        c.profile.left_thumbstick_deadzone_x = 0.6;
        assert!(!c.save_profile_file(false), "no write when config.json failed");
        assert!(c.save_profile_file(true));
        let text = std::fs::read_to_string(dir.join("input profiles.json")).unwrap();
        assert!(text.contains("\"Foreign Tool\": 7"), "{text}");
        let mut d = ControlsClient::new();
        assert!(d.attach_profile_file(&dir));
        assert_eq!(d.profile.left_thumbstick_deadzone_x, 0.6);
        assert_eq!(d.profile.name, SELECTED_PROFILE_NAME);
        // Without a folder nothing is written.
        assert!(!ControlsClient::new().save_profile_file(true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn games_with_mods_have_controls_of_their_own() {
        let dir = std::env::temp_dir().join(format!("trs-controls-sides-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let modded = dir.join("Modded");
        let mut c = ControlsClient::new();
        c.attach_profile_file(&dir);
        c.attach_modded(&modded);
        c.profile.left_thumbstick_deadzone_x = 0.6;
        assert!(c.save_profile_file(true) && !modded.exists());
        // They begin as the others are.
        c.take_edited();
        c.use_side(true);
        assert!(c.take_edited() && c.profile.left_thumbstick_deadzone_x == 0.6);
        c.profile.left_thumbstick_deadzone_x = 0.3;
        assert!(c.save_profile_file(true));
        c.use_side(false);
        assert_eq!(c.profile.left_thumbstick_deadzone_x, 0.6);
        assert!(c.save_profile_file(true));
        // And are read again.
        let mut d = ControlsClient::new();
        d.attach_profile_file(&dir);
        d.attach_modded(&modded);
        let one = d.profile.left_thumbstick_deadzone_x;
        d.use_side(true);
        assert_eq!((one, d.profile.left_thumbstick_deadzone_x), (0.6, 0.3));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A vanilla-written `input profiles.json` (a scratch copy of the sandbox's, `scratch-repro/profiles-test/`, when present): read and
    /// saved without a change, the file is byte-equal.
    #[test]
    fn a_vanilla_profile_file_is_saved_back_byte_equal() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../scratch-repro/profiles-test/input profiles.json");
        let Ok(original) = std::fs::read(&src) else { return };
        let dir = std::env::temp_dir().join(format!("trs-controls-vanilla-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("input profiles.json"), &original).unwrap();
        let mut c = ControlsClient::new();
        assert!(c.attach_profile_file(&dir));
        assert!(c.save_profile_file(true));
        let saved = std::fs::read(dir.join("input profiles.json")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(saved == original, "saved {} bytes, original {}", saved.len(), original.len());
    }

    #[test]
    fn the_profile_file_of_the_real_save_folder_is_refused() {
        let home = std::env::temp_dir().join(format!("trs-controls-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let real = home.join(".local/share/Terraria");
        let mut c = ControlsClient::new();
        c.attach_profile_file(&real);
        assert!(!c.save_profile_file(true));
        assert!(!home.exists(), "nothing is created");
    }

    #[test]
    fn one_instance_keeps_the_profile_and_the_capture_across_openings() {
        // The screen itself needs the UI textures (`open` builds it); the profile is what carries between openings, so the
        // test reads it through `values()` after a close, the way the next opening builds its screen.
        let mut c = ControlsClient::new();
        c.listening = Some(("Jump".to_string(), InputMode::Keyboard));
        capture(&mut c, "Q");
        assert!(c.listening.is_none(), "the capture ends with the key");
        c.close();
        assert_eq!(keys(&c, InputMode::Keyboard, "Jump"), vec!["Q".to_string()], "the next opening shows the kept bind");
    }

    /// The default profile is vanilla's default preset: the hotbar's first slot is the `1` key on the keyboard.
    #[test]
    fn the_default_profile_is_the_vanilla_preset() {
        let c = ControlsClient::new();
        assert_eq!(keys(&c, InputMode::Keyboard, "Hotbar1"), vec!["D1".to_string()]);
        assert!(c.listening.is_none() && !c.is_open());
    }

    /// The input tick wrote `key` to the awaited bind.
    fn capture(c: &mut ControlsClient, key: &str) {
        let (bind, mode) = c.listening.clone().unwrap();
        let mut p = c.profile.clone();
        p.mode_mut(in_mode(mode)).key_status.set(&bind, vec![key.to_string()]);
        c.take_captured(&p);
    }

    /// The taken key is the bind's, the capture ends, and the client asks the new profile what a key does.
    #[test]
    fn a_taken_key_ends_the_capture_and_is_the_binds() {
        let mut c = ControlsClient::new();
        assert!(c.take_edited() && !c.take_edited(), "the first profile goes to the input ticks once");
        c.listening = Some(("Inventory".into(), InputMode::Keyboard));
        assert_eq!(c.values().listening_trigger.as_deref(), Some("Inventory"));
        assert!(c.bound("Inventory", "Escape"));
        capture(&mut c, "I");
        assert!(c.listening.is_none() && c.take_edited());
        assert!(c.bound("Inventory", "I") && !c.bound("Inventory", "Escape"));
    }

    #[test]
    fn the_profile_switch_keeps_the_five_profiles_and_the_edits_of_each() {
        let mut c = ControlsClient::new();
        let v = c.values();
        assert_eq!(c.profile.name, SELECTED_PROFILE_NAME, "Custom is the selected profile at start");
        assert_eq!(v.profile_names, vec!["Redigit's Pick", "Yoraiz0r's Pick", "Console (Playstation)", "Console (Xbox)", "Custom"]);
        assert_eq!(v.original_profile_names.len(), 4, "the originals have no Custom");
        // An edit on Custom survives a switch away and back.
        c.apply_outs(vec![ControlsOut::ToggleOption(ControlsOption::ThumbstickInvert { stick: Stick::LeftY, value: true })]);
        c.apply_outs(vec![ControlsOut::SwitchProfile { name: "Console (Xbox)".into() }]);
        assert_eq!(c.profile.name, "Console (Xbox)");
        assert!(!c.profile.left_thumbstick_invert_y, "the Xbox console profile was not edited");
        c.apply_outs(vec![ControlsOut::SwitchProfile { name: SELECTED_PROFILE_NAME.into() }]);
        assert_eq!(c.profile.name, SELECTED_PROFILE_NAME);
        assert!(c.profile.left_thumbstick_invert_y, "the Custom edit is kept");
    }

    #[test]
    fn the_dpad_layout_sets_four_binds_in_both_gamepad_modes_and_clears_the_other() {
        let mut c = ControlsClient::new();
        c.apply_outs(vec![ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Snap, enable: true })]);
        for mode in [InInputMode::XBoxGamepad, InInputMode::XBoxGamepadUI] {
            let kc = c.profile.mode(mode);
            assert_eq!(kc.key_status.get("DpadSnap1").unwrap(), &vec!["DPadUp".to_string()]);
            assert_eq!(kc.key_status.get("DpadSnap4").unwrap(), &vec!["DPadLeft".to_string()]);
            assert!(kc.key_status.get("DpadRadial1").unwrap().is_empty());
        }
        c.apply_outs(vec![ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Snap, enable: false })]);
        assert!(c.profile.mode(InInputMode::XBoxGamepad).key_status.get("DpadSnap2").unwrap().is_empty());
    }

    #[test]
    fn the_sliders_write_their_field_and_the_values_show_it() {
        use trs_ui::controls_items::{SliderChange, SliderSetting};
        let mut c = ControlsClient::new();
        c.apply_outs(vec![
            ControlsOut::Slider(SliderChange { bind: "sp5".into(), fraction: 0.25, setting: SliderSetting::Deadzone(0.25) }),
            ControlsOut::Slider(SliderChange { bind: "sp19".into(), fraction: 0.5, setting: SliderSetting::InventoryMoveCd(8) }),
            ControlsOut::Slider(SliderChange { bind: "sp18".into(), fraction: 0.5, setting: SliderSetting::HotbarRadialHoldTime(150) }),
        ]);
        let v = c.values();
        assert_eq!(c.profile.left_thumbstick_deadzone_x, 0.25);
        assert_eq!(v.sliders.left_thumbstick_deadzone_x, 0.25);
        assert_eq!(v.sliders.inventory_move_cd, 8);
        assert_eq!(v.sliders.hotbar_radial_hold_time, 150);
        // Memory only: the other deadzones keep the preset's value.
        assert_eq!(v.sliders.triggers_deadzone, c.profile.triggers_deadzone);
    }

    #[test]
    fn dash_control_glyph_style_and_the_pan_modes_are_kept_on_the_client() {
        let mut c = ControlsClient::new();
        c.apply_outs(vec![
            ControlsOut::ToggleOption(ControlsOption::DashControl { value: DashPreference::OnlyThroughHotkeys }),
            ControlsOut::ToggleOption(ControlsOption::GlyphStyle { value: 2 }),
            ControlsOut::ToggleOption(ControlsOption::PanControl { gamepad: true, value: ButtonControlMode::OffAlways }),
        ]);
        let v = c.values();
        assert_eq!(v.dash_control, DashPreference::OnlyThroughHotkeys);
        assert_eq!(v.glyph_style, 2);
        assert_eq!(v.pan_gamepad, ButtonControlMode::OffAlways);
        assert_eq!(c.profile.pan_control_gamepad, InButtonMode::OFF_ALWAYS);
    }

    #[test]
    fn a_reset_copies_from_the_named_original() {
        let c = ControlsClient::new();
        assert_eq!(c.original_named("Console (Xbox)").name, "Console (Xbox)");
        assert_eq!(c.original_named("Custom").name, "Redigit's Pick", "Custom has no original: the first preset");
    }
}

