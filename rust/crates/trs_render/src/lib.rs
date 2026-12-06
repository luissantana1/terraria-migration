//! The renderer interface (PLATFORM_ARCHITECTURE.md §6.1; plans/65-window-and-vulkan.md). The client draws only
//! through [`Renderer`], so the Vulkan backend (`trs_render_vk`) can be swapped for a `wgpu` one without touching it.
//!
//! Step 3's scene is a clear colour and solid rectangles: the first piece of the 2D sprite layer that vanilla's UI
//! and entities are drawn on (§9). Textured sprites come with the assets (step 4), world layers with step 5.

/// A solid rectangle in drawable pixels, origin top left. Drawn in slice order, later ones on top.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Straight (not premultiplied) RGBA, 0..1.
    pub color: [f32; 4],
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) -> Self {
        Self { x, y, w, h, color }
    }
}

/// One frame's content.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub clear_color: [f32; 4],
    pub rects: &'a [Rect],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameStatus {
    Rendered,
    /// Nothing drawn: the window is minimized (size 0) or the swapchain was rebuilt mid-frame.
    Skipped,
}

/// Counters for the client's report and the tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub frames: u64,
    pub skipped: u64,
    pub swapchain_rebuilds: u64,
    /// Rectangles beyond the backend's per-frame capacity, dropped.
    pub rects_dropped: u64,
    pub width: u32,
    pub height: u32,
    /// Messages from the validation layer, when it is on. A clean frame has none.
    pub validation_errors: u64,
    pub validation_warnings: u64,
}

#[derive(Debug)]
pub struct RenderError(pub String);

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RenderError {}

pub trait Renderer {
    /// The new drawable size in pixels; (0, 0) means minimized and frames are skipped until a real size arrives.
    fn resize(&mut self, width: u32, height: u32);
    /// Draws one frame. Swapchain rebuilds happen inside.
    fn render(&mut self, scene: &Scene<'_>) -> Result<FrameStatus, RenderError>;
    fn stats(&self) -> FrameStats;
}
