//! The renderer interface (PLATFORM_ARCHITECTURE.md §6.1; plans/65-window-and-vulkan.md, plans/66-assets.md). The
//! client draws only through [`Renderer`], so the Vulkan backend (`trs_render_vk`) can be swapped for a `wgpu` one
//! without touching it.
//!
//! A scene is a clear colour and an ordered list of [`Sprite`]s: textured quads from the atlas, later ones on top. This
//! is the 2D sprite layer vanilla's UI and entities are drawn on (§9). A solid rectangle is a sprite of the white
//! texel ([`TextureId::WHITE`]). World layers come with step 5.
//!
//! Colours are **premultiplied** (vanilla's `BlendState.AlphaBlend`: `One, InvSrcAlpha`), and textures are the
//! premultiplied RGBA8 that XNB files hold.

pub mod atlas;

/// A texture the renderer holds, returned by [`Renderer::add_texture`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureId(pub u32);

impl TextureId {
    /// A 1×1 opaque white texture every renderer creates first: solid rectangles.
    pub const WHITE: TextureId = TextureId(0);
}

/// One textured quad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub texture: TextureId,
    /// Source rectangle in the texture's own pixels (x, y, w, h), padding excluded.
    pub src: [f32; 4],
    /// Destination rectangle in drawable pixels (x, y, w, h), origin top left.
    pub dst: [f32; 4],
    /// Premultiplied RGBA tint, 0..1; the texel is multiplied by it.
    pub color: [f32; 4],
    /// Per-corner tints instead of `color` (top left, top right, bottom left, bottom right), interpolated across the
    /// quad: XNA's `VertexColors` (vanilla's lit walls and slices).
    pub corners: Option<[[f32; 4]; 4]>,
}

impl Sprite {
    /// A solid rectangle in a straight (not premultiplied) colour.
    pub fn solid(x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) -> Self {
        Self { texture: TextureId::WHITE, src: [0.0, 0.0, 1.0, 1.0], dst: [x, y, w, h], color: premultiply(color), corners: None }
    }

    /// The whole of a `w` × `h` texture at (x, y), untinted.
    pub fn image(texture: TextureId, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { texture, src: [0.0, 0.0, w, h], dst: [x, y, w, h], color: [1.0; 4], corners: None }
    }
}

pub fn premultiply(c: [f32; 4]) -> [f32; 4] {
    [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]]
}

/// Pixels for [`Renderer::add_texture`]: premultiplied RGBA8 rows from the top, `width` × `height` including `pad`
/// pixels of extruded border on every side.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureData {
    pub width: u32,
    pub height: u32,
    pub pad: u32,
    pub rgba: Vec<u8>,
}

/// One frame's content.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub clear_color: [f32; 4],
    pub sprites: &'a [Sprite],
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
    /// Sprites beyond the backend's per-frame capacity, dropped.
    pub sprites_dropped: u64,
    /// Sprites whose texture was still uploading, not drawn.
    pub sprites_waiting: u64,
    pub width: u32,
    pub height: u32,
    pub textures: u32,
    pub textures_ready: u32,
    pub atlas_pages: u32,
    pub uploaded_bytes: u64,
    /// The most bytes uploaded in one frame (the budget caps it).
    pub max_frame_upload: u64,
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
    /// Draws one frame. Swapchain rebuilds and pending texture uploads (within the per-frame budget) happen inside.
    fn render(&mut self, scene: &Scene<'_>) -> Result<FrameStatus, RenderError>;
    fn stats(&self) -> FrameStats;
    /// Places a texture in the atlas and queues its upload. Sprites using it are skipped until it is ready.
    fn add_texture(&mut self, data: TextureData) -> Result<TextureId, RenderError>;
    fn texture_ready(&self, id: TextureId) -> bool;
}
