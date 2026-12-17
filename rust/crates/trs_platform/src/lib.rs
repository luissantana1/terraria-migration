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
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Quit,
    Resized { width: u32, height: u32 },
    Minimized,
    Restored,
    FocusGained,
    FocusLost,
    Key { scancode: u32, pressed: bool, repeat: bool },
    MouseMove { x: f32, y: f32, dx: f32, dy: f32 },
    MouseButton { button: MouseButton, pressed: bool, x: f32, y: f32 },
    MouseWheel { dx: f32, dy: f32 },
}

/// The window and its event pump. Main thread only.
pub struct Platform {
    _sdl: sdl3::Sdl,
    _video: sdl3::VideoSubsystem,
    window: sdl3::video::Window,
    events: sdl3::EventPump,
    mode: WindowMode,
    // A pixel-size event can arrive without a resize event (a DPI change) and the other way round; report each size
    // once.
    last_size: (u32, u32),
    minimized: bool,
}

impl Platform {
    pub fn new(title: &str, width: u32, height: u32, mode: WindowMode) -> Result<Self> {
        let sdl = sdl3::init().map_err(err("SDL init"))?;
        let video = sdl.video().map_err(err("SDL video"))?;
        let mut builder = video.window(title, width, height);
        builder.vulkan().resizable().high_pixel_density().position_centered();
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
        let last_size = window.size_in_pixels();
        Ok(Self { _sdl: sdl, _video: video, window, events, mode, last_size, minimized: false })
    }

    /// The drawable size in pixels (HiDPI), which is what the swapchain needs.
    pub fn drawable_size(&self) -> (u32, u32) {
        self.window.size_in_pixels()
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

    /// Asks the window system for a new size in points. The result arrives later as [`Event::Resized`].
    pub fn request_size(&mut self, width: u32, height: u32) -> Result<()> {
        self.window.set_size(width, height).map_err(err("set window size"))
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

    /// Appends every pending event to `out`, translated. Returns at once when there is none.
    pub fn poll_events(&mut self, out: &mut Vec<Event>) {
        use sdl3::event::{Event as E, WindowEvent as W};
        let mut size_changed = false;
        for e in self.events.poll_iter() {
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
                E::KeyDown { scancode: Some(sc), repeat, .. } => {
                    out.push(Event::Key { scancode: sc as i32 as u32, pressed: true, repeat })
                }
                E::KeyUp { scancode: Some(sc), repeat, .. } => {
                    out.push(Event::Key { scancode: sc as i32 as u32, pressed: false, repeat })
                }
                E::MouseMotion { x, y, xrel, yrel, .. } => out.push(Event::MouseMove { x, y, dx: xrel, dy: yrel }),
                E::MouseButtonDown { mouse_btn, x, y, .. } => {
                    if let Some(button) = button(mouse_btn) {
                        out.push(Event::MouseButton { button, pressed: true, x, y });
                    }
                }
                E::MouseButtonUp { mouse_btn, x, y, .. } => {
                    if let Some(button) = button(mouse_btn) {
                        out.push(Event::MouseButton { button, pressed: false, x, y });
                    }
                }
                E::MouseWheel { x, y, .. } => out.push(Event::MouseWheel { dx: x, dy: y }),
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
