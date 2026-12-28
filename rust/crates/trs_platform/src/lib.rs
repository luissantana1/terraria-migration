//! The platform layer (PLATFORM_ARCHITECTURE.md §5; plans/65-window-and-vulkan.md): the window, events, the frame
//! limiter and the Vulkan surface, on SDL3.
//!
//! No SDL type leaves this crate, so a fallback (sdl2, winit) replaces this crate and nothing else. SDL video and
//! event calls must stay on the main thread: [`Platform`] is neither `Send` nor `Sync`.
//!
//! Key events carry the SDL scancode value (the USB HID usage) as a plain number. Step 9 ports vanilla's input layer
//! (`Terraria/GameInput`: bindings, triggers, smart cursor) on top of these raw events as the action layer.

use std::ffi::CString;

use ash::vk;
use ash::vk::Handle;

#[cfg(feature = "audio")]
pub mod audio;
pub mod limiter;
pub mod simple;

pub use limiter::FrameLimiter;

#[derive(Debug)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn err<E: std::fmt::Display>(what: &str) -> impl FnOnce(E) -> Error + '_ {
    move |e| Error(format!("{what}: {e}"))
}

/// The size of a screen mode in pixels.
fn pixels(m: &sdl3::video::DisplayMode) -> (u32, u32) {
    let to = |v: i32| (v as f32 * m.pixel_density.max(1.0)).round() as u32;
    (to(m.w), to(m.h))
}

/// The same size, but for the rounding of a scaled desktop.
fn near(a: (u32, u32), b: (u32, u32)) -> bool {
    a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1
}

/// `size` made no larger than `room` less the window's `frame`.
fn fit(size: (u32, u32), room: (u32, u32), frame: (u32, u32)) -> (u32, u32) {
    let one = |v: u32, room: u32, frame: u32| if room > frame { v.min(room - frame) } else { v };
    (one(size.0, room.0, frame.0), one(size.1, room.1, frame.1))
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    Windowed,
    Borderless,
    Fullscreen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    X1,
    X2,
}

/// What the window reports, in our own terms. Sizes are drawable pixels (HiDPI), not points.
///
/// Mouse positions and wheel deltas are as SDL reports them: positions in window points (the coordinates XNA's
/// `Mouse.GetState` uses), wheel `dy` in notches (1.0 per notch, fractions on smooth wheels).
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Quit,
    Resized { width: u32, height: u32 },
    Minimized,
    Restored,
    FocusGained,
    FocusLost,
    /// A key press or release. `scancode` is the SDL scancode value and `keycode` the SDL keycode value (`SDLK_*`);
    /// either is 0 when SDL reports no value for the key. The map from keycode to `Keys` lives in `trs_input`
    /// (`xna::keys_from_sdl_keycode`), so this crate only passes the number on.
    Key { scancode: u32, keycode: u32, pressed: bool, repeat: bool },
    /// Committed text (UTF-8), as `SDL_EVENT_TEXT_INPUT` reports it. Sent only while text input is started.
    Text { utf8: String },
    MouseMove { x: f32, y: f32, dx: f32, dy: f32 },
    MouseButton { button: MouseButton, pressed: bool, x: f32, y: f32 },
    MouseWheel { dx: f32, dy: f32 },
}

pub mod gamepad;
pub mod input;
pub use gamepad::PlatformGamepad;
pub use input::{PlatformInput, PlatformMouse, RawInputCollector};

/// The window and its event pump. Main thread only.
pub struct Platform {
    _sdl: sdl3::Sdl,
    video: sdl3::VideoSubsystem,
    window: sdl3::video::Window,
    events: sdl3::EventPump,
    mode: WindowMode,
    // A pixel-size event can arrive without a resize event (a DPI change) and the other way round; report each size
    // once.
    last_size: (u32, u32),
    minimized: bool,
    // The size in pixels last asked for and when: the screen's scale can become known only after the window is there.
    asked: Option<((u32, u32), std::time::Instant)>,
    density: f32,
    // The size picked for the full screen; None is the screen's own.
    full_size: Option<(u32, u32)>,
    // The gamepad slots (9b3); None when the SDL gamepad subsystem cannot start (the caller then reads no pads).
    pads: Option<gamepad::GamepadSlots>,
    picked: simple::Answer,
}

impl Platform {
    pub fn new(title: &str, width: u32, height: u32, mode: WindowMode) -> Result<Self> {
        Self::create(title, width, height, mode, true)
    }

    /// A window with no Vulkan surface, for the client's frame-grab mode (`TRS_GRAB`, rendering to an offscreen target): meant for
    /// `SDL_VIDEODRIVER=dummy`, where it opens no real window.
    pub fn new_without_vulkan(title: &str, width: u32, height: u32, mode: WindowMode) -> Result<Self> {
        Self::create(title, width, height, mode, false)
    }

    /// `vulkan` false makes a window without the Vulkan flag: the SDL dummy driver (tests) has no Vulkan.
    fn create(title: &str, width: u32, height: u32, mode: WindowMode, vulkan: bool) -> Result<Self> {
        let sdl = sdl3::init().map_err(err("SDL init"))?;
        // FNA's ProgramInit: pads keep reporting while the window is in the background (unless the user set it).
        if sdl3::hint::get("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS").is_none() {
            sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        }
        let video = sdl.video().map_err(err("SDL video"))?;
        let mut builder = video.window(title, width, height);
        if vulkan {
            builder.vulkan();
        }
        builder.resizable().high_pixel_density().position_centered();
        match mode {
            WindowMode::Windowed => {}
            WindowMode::Borderless => {
                builder.borderless();
            }
            WindowMode::Fullscreen => {
                builder.fullscreen();
            }
        }
        let window = builder.build().map_err(err("SDL window"))?;
        let events = sdl.event_pump().map_err(err("SDL event pump"))?;
        // Vanilla draws its own cursor (the game's cursor textures), so the OS pointer is hidden.
        sdl.mouse().show_cursor(false);
        let last_size = window.size_in_pixels();
        let pads = sdl.gamepad().ok().map(gamepad::GamepadSlots::new);
        let mut p = Self { _sdl: sdl, video, window, events, mode, last_size, minimized: false, asked: None, density: 1.0, full_size: None, pads, picked: Default::default() };
        p.asked = Some(((width, height), std::time::Instant::now()));
        p.follow_density();
        if mode == WindowMode::Windowed && p.fitting((width, height)) != p.window.size() {
            p.set_size_in_pixels((width, height))?;
        }
        Ok(p)
    }

    /// The four gamepad slots now (9b3). `block_entirely` is `Main.SettingBlockGamepadsEntirely`; `pads_usable` is
    /// `FocusHelper.AllowInputProcessingForGamepad`. See [`gamepad::GamepadSlots::snapshot`].
    pub fn gamepads(&self, block_entirely: bool, pads_usable: bool) -> [PlatformGamepad; gamepad::PAD_COUNT] {
        match &self.pads {
            Some(p) => p.snapshot(block_entirely, pads_usable),
            None => [PlatformGamepad::default(); gamepad::PAD_COUNT],
        }
    }

    /// Whether the window has input focus now (`SDL_WINDOW_INPUT_FOCUS`): the state itself, not the events that report changes of it.
    pub fn has_input_focus(&self) -> bool {
        self.window.has_input_focus()
    }

    /// Shows an empty picture without a renderer (`examples/window_sizes.rs`).
    pub fn paint_plain(&self) {
        if let Ok(s) = self.window.surface(&self.events) {
            let _ = s.update_window();
        }
    }

    /// SDL counts a window in the desktop's units, the game in pixels: on a desktop scaled by 110 % a size of 1920 by 1080 is 1745 by 982.
    fn follow_density(&mut self) {
        // SDL divides the window's two sizes, which are whole numbers; the desktop's own scale is a multiple of 1/120.
        let now = (self.window.pixel_density() * 120.0).round() / 120.0;
        if now <= 0.0 || now == self.density {
            return;
        }
        self.density = now;
        // Another scale later on (another screen) leaves the size to the desktop.
        if let Some((size, _)) = self.asked.filter(|a| self.mode != WindowMode::Fullscreen && a.1.elapsed().as_secs() < 3) {
            if let Err(e) = self.set_size_in_pixels(size) {
                eprintln!("[platform] window size: {e:?}");
            }
        }
    }

    fn set_size_in_pixels(&mut self, (w, h): (u32, u32)) -> Result<()> {
        let (w, h) = self.fitting((w, h));
        self.window.set_size(w, h).map_err(err("set window size"))?;
        // A window grows from its top left corner, so its other end could leave the screen (Wayland places windows itself).
        let middle = sdl3::video::WindowPos::Centered;
        self.window.set_position(middle, middle);
        Ok(())
    }

    /// A size in pixels in the desktop's units, no larger than the screen has room for with the window's frame and the desktop's bars.
    fn fitting(&self, (w, h): (u32, u32)) -> (u32, u32) {
        let to = |v: u32| (v as f32 / self.density).round() as u32;
        let Ok(room) = self.window.get_display().and_then(|d| d.get_usable_bounds()) else { return (to(w), to(h)) };
        // Wayland does not say how thick the frame is.
        let (top, left, bottom, right) = self.window.border_size().ok().filter(|b| b.0 > 0).unwrap_or((40, 0, 0, 0));
        fit((to(w), to(h)), (room.width(), room.height()), (u32::from(left + right), u32::from(top + bottom)))
    }

    /// The size of the picture in full screen: one of [`Self::display_sizes`], stretched over the screen, or the screen's own.
    pub fn set_full_size(&mut self, size: Option<(u32, u32)>) -> Result<()> {
        let mode = match (size, self.window.get_display()) {
            (Some(size), Ok(d)) if d.get_mode().map_or(true, |m| !near(pixels(&m), size)) => {
                d.get_fullscreen_modes().map_err(err("full screen sizes"))?.into_iter().find(|m| near(pixels(m), size))
            }
            _ => None,
        };
        self.full_size = size.filter(|_| mode.is_some());
        self.window.set_display_mode(mode).map_err(err("full screen size"))
    }

    /// What was picked for the full screen; None is the screen's own size.
    pub fn full_size(&self) -> Option<(u32, u32)> {
        self.full_size
    }

    /// The drawable size in pixels (HiDPI), which is what the swapchain needs.
    pub fn drawable_size(&self) -> (u32, u32) {
        self.window.size_in_pixels()
    }

    /// Opens the system's folder dialog; the answer comes later, in [`Self::picked`].
    pub fn pick_folder(&mut self) {
        simple::folder_dialog(&self.picked, &self.window);
    }

    pub fn picked(&mut self) -> Option<simple::Picked> {
        simple::answer(&self.picked)
    }

    /// What the window system made of the last wishes, for the log.
    pub fn window_state(&self) -> String {
        let (s, px) = (self.window.size(), self.window.size_in_pixels());
        format!("{:?}; the desktop says {:?}, {} x {} ({} x {} pixels)", self.mode, self.window.fullscreen_state(), s.0, s.1, px.0, px.1)
    }

    pub fn mode(&self) -> WindowMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: WindowMode) -> Result<()> {
        match mode {
            WindowMode::Windowed => {
                self.window.set_fullscreen(false).map_err(err("leave fullscreen"))?;
                self.window.set_bordered(true);
            }
            WindowMode::Borderless => {
                self.window.set_fullscreen(false).map_err(err("leave fullscreen"))?;
                self.window.set_bordered(false);
            }
            WindowMode::Fullscreen => self.window.set_fullscreen(true).map_err(err("enter fullscreen"))?,
        }
        self.mode = mode;
        Ok(())
    }

    /// The sizes the window's screen can have, each once, from small to large; 800 by 600 at least, as the original lists them.
    pub fn display_sizes(&self) -> Vec<(u32, u32)> {
        let modes = self.window.get_display().and_then(|d| Ok((d.get_fullscreen_modes()?, d.get_mode()?)));
        let Ok((modes, now)) = modes else { return Vec::new() };
        let mut all: Vec<_> = modes.iter().chain([&now]).map(pixels).filter(|&(w, h)| w >= 800 && h >= 600).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Asks the window system for a new size in pixels. The result arrives later as [`Event::Resized`].
    pub fn request_size(&mut self, width: u32, height: u32) -> Result<()> {
        self.asked = Some(((width, height), std::time::Instant::now()));
        self.follow_density();
        self.set_size_in_pixels((width, height))
    }

    pub fn minimize(&mut self) {
        self.window.minimize();
    }

    /// Wayland has no request to un-minimize a window; there the restore takes effect when the compositor says so.
    pub fn restore(&mut self) {
        self.window.restore();
    }

    pub fn is_minimized(&self) -> bool {
        self.minimized
    }

    /// Starts SDL text input for this window: `Event::Text` arrives only while it runs. Called when a text box gets
    /// focus (vanilla's `WritingText`), and stopped again when it loses it.
    pub fn start_text_input(&self) {
        self.video.text_input().start(&self.window);
    }

    pub fn stop_text_input(&self) {
        self.video.text_input().stop(&self.window);
    }

    pub fn text_input_active(&self) -> bool {
        self.video.text_input().is_active(&self.window)
    }

    /// The clipboard text, or the empty string when there is none or SDL cannot read it (XNA's `GetText` gives "" too).
    pub fn clipboard_text(&self) -> String {
        self.video.clipboard().clipboard_text().unwrap_or_default()
    }

    pub fn set_clipboard_text(&self, text: &str) -> Result<()> {
        self.video.clipboard().set_clipboard_text(text).map_err(err("SDL clipboard"))
    }

    /// Appends every pending event to `out`, translated. Returns at once when there is none.
    pub fn poll_events(&mut self, out: &mut Vec<Event>) {
        use sdl3::event::{Event as E, WindowEvent as W};
        let mut size_changed = false;
        self.follow_density();
        // SDL reports the mouse in the window's units; the picture and everything in it are in pixels (a screen scale of 125 %).
        let ((pw, ph), (uw, uh)) = (self.window.size_in_pixels(), self.window.size());
        let scale = (pw as f32 / uw.max(1) as f32, ph as f32 / uh.max(1) as f32);
        for e in self.events.poll_iter() {
            if let Some(p) = self.pads.as_mut() {
                p.on_event(&e);
            }
            if let Some(ev) = translate_input(&e) {
                out.push(in_pixels(ev, scale));
                continue;
            }
            match e {
                E::Quit { .. } => out.push(Event::Quit),
                E::Window { win_event, .. } => match win_event {
                    W::CloseRequested => out.push(Event::Quit),
                    W::Resized(..) | W::PixelSizeChanged(..) => size_changed = true,
                    W::Minimized => {
                        self.minimized = true;
                        out.push(Event::Minimized);
                    }
                    W::Restored | W::Maximized => {
                        if self.minimized {
                            self.minimized = false;
                            out.push(Event::Restored);
                        }
                        size_changed = true;
                    }
                    W::FocusGained => out.push(Event::FocusGained),
                    W::FocusLost => out.push(Event::FocusLost),
                    _ => {}
                },
                _ => {}
            }
        }
        if size_changed {
            let size = self.window.size_in_pixels();
            if size != self.last_size {
                self.last_size = size;
                out.push(Event::Resized { width: size.0, height: size.1 });
            }
        }
    }

    /// The instance extensions SDL needs to create a surface for this window.
    pub fn vulkan_instance_extensions(&self) -> Result<Vec<CString>> {
        let names = self.window.vulkan_instance_extensions().map_err(err("SDL Vulkan extensions"))?;
        names.into_iter().map(|n| CString::new(n).map_err(err("extension name"))).collect()
    }

    /// Creates the window's Vulkan surface. The caller owns it and destroys it before the instance.
    ///
    /// # Safety
    /// `instance` must be a live instance created with [`Self::vulkan_instance_extensions`] enabled.
    pub unsafe fn create_surface(&self, instance: vk::Instance) -> Result<vk::SurfaceKHR> {
        let surface = self.window.vulkan_create_surface(instance).map_err(err("SDL Vulkan surface"))?;
        Ok(vk::SurfaceKHR::from_raw(surface.as_raw()))
    }
}

fn in_pixels(e: Event, (sx, sy): (f32, f32)) -> Event {
    match e {
        Event::MouseMove { x, y, dx, dy } => Event::MouseMove { x: x * sx, y: y * sy, dx: dx * sx, dy: dy * sy },
        Event::MouseButton { button, pressed, x, y } => Event::MouseButton { button, pressed, x: x * sx, y: y * sy },
        e => e,
    }
}

/// Translates the input events (keys, text, mouse buttons, motion, wheel). `None` for every other event.
///
/// Key values pass through unmapped: SDL's keycode and scancode numbers (0 when SDL has none). The `Keys` mapping is
/// the caller's (`trs_input`), so no SDL type and no table is needed here.
fn translate_input(e: &sdl3::event::Event) -> Option<Event> {
    use sdl3::event::Event as E;
    Some(match e {
        E::KeyDown { keycode, scancode, repeat, .. } => {
            Event::Key { scancode: scancode_value(*scancode), keycode: keycode_value(*keycode), pressed: true, repeat: *repeat }
        }
        E::KeyUp { keycode, scancode, repeat, .. } => {
            Event::Key { scancode: scancode_value(*scancode), keycode: keycode_value(*keycode), pressed: false, repeat: *repeat }
        }
        E::TextInput { text, .. } => Event::Text { utf8: text.clone() },
        E::MouseMotion { x, y, xrel, yrel, .. } => Event::MouseMove { x: *x, y: *y, dx: *xrel, dy: *yrel },
        E::MouseButtonDown { mouse_btn, x, y, .. } => {
            Event::MouseButton { button: button(*mouse_btn)?, pressed: true, x: *x, y: *y }
        }
        E::MouseButtonUp { mouse_btn, x, y, .. } => {
            Event::MouseButton { button: button(*mouse_btn)?, pressed: false, x: *x, y: *y }
        }
        E::MouseWheel { x, y, .. } => Event::MouseWheel { dx: *x, dy: *y },
        _ => return None,
    })
}

/// The SDL keycode value (`SDLK_*`), 0 when the keycode is not one the `sdl3` crate knows.
fn keycode_value(k: Option<sdl3::keyboard::Keycode>) -> u32 {
    k.map_or(0, |k| sdl3::sys::keycode::SDL_Keycode::from(k).0)
}

/// The SDL scancode value (the USB HID usage), 0 when SDL reports none.
fn scancode_value(s: Option<sdl3::keyboard::Scancode>) -> u32 {
    s.map_or(0, |s| s as i32 as u32)
}

fn button(b: sdl3::mouse::MouseButton) -> Option<MouseButton> {
    use sdl3::mouse::MouseButton as B;
    Some(match b {
        B::Left => MouseButton::Left,
        B::Middle => MouseButton::Middle,
        B::Right => MouseButton::Right,
        B::X1 => MouseButton::X1,
        B::X2 => MouseButton::X2,
        B::Unknown => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_is_told_in_pixels() {
        let e = in_pixels(Event::MouseMove { x: 100.0, y: 40.0, dx: 2.0, dy: 4.0 }, (1.25, 1.5));
        assert_eq!(e, Event::MouseMove { x: 125.0, y: 60.0, dx: 2.5, dy: 6.0 });
        assert_eq!(in_pixels(Event::FocusLost, (2.0, 2.0)), Event::FocusLost);
    }
    use sdl3::event::Event as E;
    use sdl3::keyboard::{Keycode, Mod, Scancode};

    fn key_down(keycode: Keycode, scancode: Scancode, repeat: bool) -> E {
        E::KeyDown { timestamp: 0, window_id: 0, keycode: Some(keycode), scancode: Some(scancode), keymod: Mod::NOMOD, repeat, which: 0, raw: 0 }
    }

    fn key_up(keycode: Keycode, scancode: Scancode) -> E {
        E::KeyUp { timestamp: 0, window_id: 0, keycode: Some(keycode), scancode: Some(scancode), keymod: Mod::NOMOD, repeat: false, which: 0, raw: 0 }
    }

    fn key_fields(e: &E) -> (u32, u32, bool) {
        match translate_input(e) {
            Some(Event::Key { scancode, keycode, pressed, .. }) => (scancode, keycode, pressed),
            other => panic!("not a key event: {other:?}"),
        }
    }

    /// Every key class, with the SDL3 header values (`SDL_keycode.h`, `SDL_scancode.h`).
    #[test]
    fn key_classes_pass_the_sdl_keycode_and_scancode_values() {
        let cases = [
            (Keycode::A, Scancode::A, 0x61, 4),              // letters
            (Keycode::_1, Scancode::_1, 0x31, 30),       // digits
            (Keycode::Left, Scancode::Left, 0x4000_0050, 80), // arrows
            (Keycode::LShift, Scancode::LShift, 0x4000_00E1, 225), // modifiers
            (Keycode::F1, Scancode::F1, 0x4000_003A, 58),    // function keys
            (Keycode::Kp1, Scancode::Kp1, 0x4000_0059, 89),  // keypad
            (Keycode::Return, Scancode::Return, 0x0D, 40),   // Enter
        ];
        for (kc, sc, want_kc, want_sc) in cases {
            assert_eq!(key_fields(&key_down(kc, sc, false)), (want_sc, want_kc, true), "down {kc:?}");
            assert_eq!(key_fields(&key_up(kc, sc)), (want_sc, want_kc, false), "up {kc:?}");
        }
    }

    #[test]
    fn key_repeat_flag_is_kept() {
        match translate_input(&key_down(Keycode::A, Scancode::A, true)) {
            Some(Event::Key { repeat, .. }) => assert!(repeat),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn unknown_keycode_is_zero_and_scancode_is_kept() {
        let e = E::KeyDown { timestamp: 0, window_id: 0, keycode: None, scancode: Some(Scancode::A), keymod: Mod::NOMOD, repeat: false, which: 0, raw: 0 };
        assert_eq!(key_fields(&e), (4, 0, true));
    }

    #[test]
    fn text_and_wheel_and_mouse_translate() {
        let t = E::TextInput { timestamp: 0, window_id: 0, text: "é中".into() };
        assert_eq!(translate_input(&t), Some(Event::Text { utf8: "é中".into() }));
        let w = E::MouseWheel { timestamp: 0, window_id: 0, which: 0, x: 0.0, y: -0.5, direction: sdl3::mouse::MouseWheelDirection::Normal, mouse_x: 0.0, mouse_y: 0.0, integer_x: 0, integer_y: 0 };
        assert_eq!(translate_input(&w), Some(Event::MouseWheel { dx: 0.0, dy: -0.5 }));
        let b = E::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: sdl3::mouse::MouseButton::X1, clicks: 1, x: 3.0, y: 4.0 };
        assert_eq!(translate_input(&b), Some(Event::MouseButton { button: MouseButton::X1, pressed: true, x: 3.0, y: 4.0 }));
        assert_eq!(translate_input(&E::Quit { timestamp: 0 }), None);
    }

    /// SDL on its dummy video driver (no window, no device): events pushed through SDL come back through the pump
    /// and translate. Then, if the dummy driver can make a window, the `Platform` itself: text input, clipboard, and
    /// its poll. Serial in one test: SDL's video state is process-wide. Skips with a message when SDL cannot start.
    #[test]
    fn events_round_trip_through_sdl_on_the_dummy_driver() {
        // Set before SDL initialises video in this process; no other test in this crate touches SDL.
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        let sdl = match sdl3::init() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("skipped: SDL3 init failed: {e}");
                return;
            }
        };
        if let Err(e) = sdl.video() {
            eprintln!("skipped: SDL3 video on the dummy driver failed: {e}");
            return;
        }
        let sender = sdl.event().expect("event subsystem");
        let mut pump = sdl.event_pump().expect("event pump");
        sender.push_event(key_down(Keycode::Left, Scancode::Left, false)).expect("push");
        // SDL refuses to queue `TextInput` through `push_event` ("unsupported event type"), so text is tested by
        // `text_and_wheel_and_mouse_translate` only; the key path goes through SDL here.
        let mut got = Vec::new();
        for e in pump.poll_iter() {
            if let Some(ev) = translate_input(&e) {
                got.push(ev);
            }
        }
        assert!(got.contains(&Event::Key { scancode: 80, keycode: 0x4000_0050, pressed: true, repeat: false }), "{got:?}");
        drop(pump);

        // The window part: skipped (with a message) if the dummy driver cannot create a Vulkan window.
        let mut p = match Platform::create("trs_platform test", 64, 64, WindowMode::Windowed, false) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("skipped: window part on the dummy driver: {e}");
                return;
            }
        };
        p.set_clipboard_text("héllo 中").expect("clipboard set");
        assert_eq!(p.clipboard_text(), "héllo 中");
        p.start_text_input();
        assert!(p.text_input_active(), "text input did not start");
        p.stop_text_input();
        assert!(!p.text_input_active(), "text input did not stop");
        p._sdl.event().expect("event subsystem").push_event(key_down(Keycode::F1, Scancode::F1, false)).expect("push F1");
        let mut out = Vec::new();
        p.poll_events(&mut out);
        assert!(out.contains(&Event::Key { scancode: 58, keycode: 0x4000_003A, pressed: true, repeat: false }), "{out:?}");
    }

    #[test]
    fn a_window_fits_on_the_screen() {
        assert_eq!(fit((1280, 720), (1920, 1040), (0, 36)), (1280, 720));
        assert_eq!(fit((1920, 1080), (1920, 1040), (2, 36)), (1918, 1004));
        assert!(near((1919, 1080), (1920, 1080)) && !near((1918, 1080), (1920, 1080)));
    }
}
