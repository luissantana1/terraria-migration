//! A small window for the time before the game has any content: filled boxes, SDL's built-in 8x8 letters (ASCII), the system's folder dialog
//! and error box. SDL's own 2D renderer, so it also comes up where Vulkan does not. Used by `trs_setup`.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::{err, translate_input, Event, Result};

/// The side of a letter at scale 1.
pub const LETTER: f32 = 8.0;

/// What the folder dialog gave: a folder, none (closed without choosing), or why it did not open.
pub type Picked = std::result::Result<Option<PathBuf>, String>;

pub struct SimpleWindow {
    canvas: sdl3::render::WindowCanvas,
    events: sdl3::EventPump,
    picked: Answer,
    _sdl: sdl3::Sdl,
}

/// Where the answer of a folder dialog arrives.
pub(crate) type Answer = Arc<Mutex<Option<Picked>>>;

pub(crate) fn folder_dialog(answer: &Answer, window: &sdl3::video::Window) {
    let to = Arc::into_raw(answer.clone()) as *mut c_void;
    // SAFETY: `chosen` takes the `Arc` back; the window lives while events are polled.
    unsafe { sdl3::sys::dialog::SDL_ShowOpenFolderDialog(Some(chosen), to, window.raw(), std::ptr::null(), false) };
}

pub(crate) fn answer(from: &Answer) -> Option<Picked> {
    from.lock().unwrap_or_else(|e| e.into_inner()).take()
}

unsafe extern "C" fn chosen(userdata: *mut c_void, files: *const *const c_char, _filter: c_int) {
    // SAFETY: `pick_folder` made the pointer from an `Arc`, and SDL calls back once.
    let to = unsafe { Arc::from_raw(userdata as *const Mutex<Option<Picked>>) };
    let got = if files.is_null() {
        Err(sdl3::get_error().to_string())
    } else {
        // SAFETY: a list of C strings that ends with a null pointer.
        let first = unsafe { *files };
        Ok((!first.is_null()).then(|| {
            let bytes = unsafe { CStr::from_ptr(first) }.to_bytes();
            #[cfg(unix)]
            let p = PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(bytes));
            #[cfg(not(unix))]
            let p = PathBuf::from(String::from_utf8_lossy(bytes).into_owned());
            p
        }))
    };
    *to.lock().unwrap_or_else(|e| e.into_inner()) = Some(got);
}

impl SimpleWindow {
    pub fn new(title: &str, width: u32, height: u32) -> Result<Self> {
        let sdl = sdl3::init().map_err(err("SDL init"))?;
        let video = sdl.video().map_err(err("SDL video"))?;
        let window = video.window(title, width, height).position_centered().build().map_err(err("SDL window"))?;
        let events = sdl.event_pump().map_err(err("SDL event pump"))?;
        Ok(Self { canvas: window.into_canvas(), events, picked: Default::default(), _sdl: sdl })
    }

    pub fn poll_events(&mut self, out: &mut Vec<Event>) {
        use sdl3::event::{Event as E, WindowEvent as W};
        for e in self.events.poll_iter() {
            match (translate_input(&e), e) {
                (Some(ev), _) => out.push(ev),
                (None, E::Quit { .. } | E::Window { win_event: W::CloseRequested, .. }) => out.push(Event::Quit),
                _ => {}
            }
        }
    }

    /// `[x, y, width, height]`.
    pub fn fill(&mut self, r: [f32; 4], color: [u8; 3]) {
        self.canvas.set_draw_color(sdl3::pixels::Color::RGB(color[0], color[1], color[2]));
        let _ = self.canvas.fill_rect(sdl3::render::FRect::new(r[0], r[1], r[2], r[3]));
    }

    /// Letters outside ASCII show as `?`.
    pub fn text(&mut self, x: f32, y: f32, scale: f32, color: [u8; 3], text: &str) {
        let plain: String = text.chars().map(|c| if (' '..='~').contains(&c) { c } else { '?' }).collect();
        let Ok(c) = CString::new(plain) else { return };
        self.canvas.set_draw_color(sdl3::pixels::Color::RGB(color[0], color[1], color[2]));
        let _ = self.canvas.set_scale(scale, scale);
        // SAFETY: the renderer lives as long as the canvas; the text ends with a zero.
        unsafe { sdl3::sys::render::SDL_RenderDebugText(self.canvas.raw(), x / scale, y / scale, c.as_ptr()) };
        let _ = self.canvas.set_scale(1.0, 1.0);
    }

    pub fn present(&mut self) {
        self.canvas.present();
    }

    /// Writes what is drawn (before [`Self::present`]) as a BMP file.
    pub fn save_picture(&self, path: &std::path::Path) -> Result<()> {
        self.canvas.read_pixels(None).and_then(|s| s.save_bmp(path)).map_err(err("picture"))
    }

    /// Opens the system's folder dialog; the answer comes later, in [`Self::picked`].
    pub fn pick_folder(&mut self) {
        folder_dialog(&self.picked, self.canvas.window());
    }

    pub fn picked(&mut self) -> Option<Picked> {
        answer(&self.picked)
    }
}

/// An error box of the system, without a window of ours. Also on standard error.
pub fn error_box(title: &str, message: &str) {
    eprintln!("{title}: {message}");
    let _ = sdl3::messagebox::show_simple_message_box(sdl3::messagebox::MessageBoxFlag::ERROR, title, message, None);
}
