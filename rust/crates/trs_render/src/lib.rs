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
pub mod shaders; // plan 69, 7g1 d: the pixel-shader passes and their registry
pub mod target; // plan 72, 10a.9 leftovers round 4: the CPU render target (map heads)
pub mod ui; // plan 70, 8b1: the UI batch, nine-slice and glyph runs on the sprite layer
pub use shaders::{screen_pass_index, ShaderId, ShaderRegistry, SCREEN_PASSES};

/// A texture the renderer holds, returned by [`Renderer::add_texture`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureId(pub u32);

impl TextureId {
    /// A 1×1 opaque white texture every renderer creates first: solid rectangles.
    pub const WHITE: TextureId = TextureId(0);
}

/// One textured quad.
///
/// Drawing follows XNA's `SpriteBatch.Draw(texture, position, source, color, rotation, origin, scale, effects)`: the
/// quad is the source rectangle scaled to `dst`'s size, turned by `rot` (radians, clockwise on screen) about `origin`
/// (in source pixels, from the source rectangle's top left), and `dst`'s x, y is the point the origin lands on. With
/// `origin` at (0, 0) and `rot` at 0, `dst` is the top-left corner, as before these fields existed.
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
    /// Rotation in radians, clockwise on screen, about `origin`.
    pub rot: f32,
    /// The rotation and scaling centre, in source pixels from the source rectangle's top left.
    pub origin: [f32; 2],
    /// XNA's `SpriteEffects`: the texture is mirrored in x or y. The quad's geometry (and its corner tints) stay put.
    pub flip_x: bool,
    pub flip_y: bool,
    /// How the quad is blended onto the target.
    pub blend: Blend,
    /// The pixel-shader pass the quad is drawn with (plan 69, 7g1 d); [`ShaderId::NONE`] is the plain sprite pipeline.
    pub shader: ShaderId,
    /// The pass's parameters, read by the pass only: `HorizonClouds` reads `params[0]`, the alpha that vanilla's second
    /// sampler gives at (0.5, 0.5) (`plan 69, "7g1 c status"`). The TileShader passes 28-39 read `params[0..6]`: the
    /// settings `leafMinHue`, `leafMaxHue`, `leafMinSat`, `leafMaxSat` (0-3), `leafHueTestOffset` (4) and
    /// `invertSpecialGroupResult` (5, 1.0 or 0.0), in that order (plan 69, 7g2 d). Zero for the plain path.
    pub params: [f32; 8],
    /// The constant registers of an armour dye pass (plan 69, 7g3 d): the 16 float4s `c0`-`c15` the pass reads, computed
    /// on the CPU by `trs_present::dye_draw::dye_block`. Required for a dye pass ([`ShaderId::dye`]); `None` otherwise.
    pub dye: Option<DyeBlock>,
    /// The dye's image, bound as the pass's sampler 1 (plan 69, 7g3 e: `ArmorShaderData.Apply` sets `Textures[1]` for the
    /// `UseImage` dyes). `None` binds the 1x1 white stand-in, as every dye pass had before 7g3 e. Only a dye pass reads it.
    pub dye_image: Option<DyeImageId>,
    /// The scissor rectangle in drawable pixels (x, y, w, h), as vanilla's `GraphicsDevice.ScissorRectangle` while a
    /// `SpriteBatch` has scissor testing on (plan 70, 8b1). Outward-rounded to whole pixels and clamped to the target; a
    /// rectangle with no area draws nothing. `None` is the whole target, as every sprite drew before 8b1. The rectangle is
    /// in device pixels: it is not turned by the view flip nor by a UI transform (vanilla's scissor is not transformed).
    pub clip: Option<[f32; 4]>,
    /// The texture sampler the quad reads its texels with (plan 70, 8b1: vanilla's `SamplerState.PointClamp` or
    /// `LinearClamp`). The world draws keep [`SpriteSampler::Point`].
    pub sampler: SpriteSampler,
}

/// A sprite's texture sampler, as vanilla's `SamplerState`s (clamped in both directions). Atlas pages have no mipmaps,
/// so the two differ only in the filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpriteSampler {
    /// `SamplerState.PointClamp`: nearest texel. The default and the world's sampler.
    #[default]
    Point,
    /// `SamplerState.LinearClamp`: bilinear. Vanilla's UI scales its textures with it (the map, the minimap, the UI scale).
    Linear,
    /// `SamplerState.AnisotropicClamp` (plan 70, 8b3a): `UIElement.Draw`'s overflow-hidden `Begin`. Anisotropic filtering with
    /// [`ANISOTROPIC_CLAMP_MAX_ANISOTROPY`]; a device without it filters linearly.
    Anisotropic,
}

/// `MaxAnisotropy` of vanilla's `SamplerState.AnisotropicClamp` (FNA 4: read from the vanilla probe, `[ui-widget] sampler
/// AnisotropicClamp max-anisotropy 4`). The Vulkan sampler asks for it, clamped to the device's limit.
pub const ANISOTROPIC_CLAMP_MAX_ANISOTROPY: f32 = 4.0;

/// What a [`ShaderId::BLOCK`] sprite has in the place of its corner colours: the colours of its nine pieces, row by row, or of four; its place
/// in screen pixels before the zoom; the zoom. A colour is one number, which a float holds exactly.
pub fn block_corners(colors: &[[u8; 3]; 9], four: bool, place: [f32; 2], zoom: f32) -> [[f32; 4]; 4] {
    let c = colors.map(|[r, g, b]| u32::from_le_bytes([r, g, b, 0]) as f32);
    [[c[0], c[1], c[2], c[3]], [c[4], c[5], c[6], c[7]], [c[8], if four { 4.0 } else { 9.0 }, zoom, 0.0], [place[0], place[1], 0.0, 0.0]]
}

/// One dye pass's constant registers: 16 float4s (`c0`-`c15`).
pub type DyeBlock = [[f32; 4]; 16];

/// A dye image the renderer holds (plan 69, 7g3 e), returned by [`Renderer::add_dye_image`]: a standalone texture, not an
/// atlas placement, bound as sampler 1 of the dye passes. Sampled with nearest filtering and repeat addressing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DyeImageId(pub u16);

/// A sprite's blend mode, as vanilla's `BlendState`s. Each mode is one pipeline in the Vulkan backend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Blend {
    /// `BlendState.AlphaBlend`: premultiplied over the target (One, InvSrcAlpha). The default.
    #[default]
    Alpha,
    /// `BlendState.Additive`: added to the target (One, One).
    Additive,
    /// Vanilla's `_multiplyBlendState` (`Main.DrawProj_LightsBane`, Main.cs 27956): `ColorBlendFunction` and
    /// `AlphaBlendFunction` `ReverseSubtract`, source `SourceAlpha`, destination `One`, so the target becomes
    /// `dst - src * src.a` (the target's colour less the source's premultiplied colour). Plan 69, 7d7 Q1 (item 974).
    ReverseSubtract,
}

impl Sprite {
    /// A solid rectangle in a straight (not premultiplied) colour.
    pub fn solid(x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) -> Self {
        Self::plain(TextureId::WHITE, [0.0, 0.0, 1.0, 1.0], [x, y, w, h], premultiply(color))
    }

    /// The whole of a `w` × `h` texture at (x, y), untinted.
    pub fn image(texture: TextureId, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self::plain(texture, [0.0, 0.0, w, h], [x, y, w, h], [1.0; 4])
    }

    /// A quad with no rotation, no flip and alpha blending: the drawing every sprite had before these fields.
    pub fn plain(texture: TextureId, src: [f32; 4], dst: [f32; 4], color: [f32; 4]) -> Self {
        Self {
            texture,
            src,
            dst,
            color,
            corners: None,
            rot: 0.0,
            origin: [0.0, 0.0],
            flip_x: false,
            flip_y: false,
            blend: Blend::Alpha,
            shader: ShaderId::NONE,
            params: [0.0; 8],
            dye: None,
            dye_image: None,
            clip: None,
            sampler: SpriteSampler::Point,
        }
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

/// A standalone image the misc passes sample (plan 69, 7g4 s2), returned by [`Renderer::add_misc_image`]: vanilla's
/// `Images/Extra_N` textures that `MiscShaderData.UseImage0/1/2` bind as samplers 0-2. Not an atlas placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MiscImageId(pub u16);

/// One vertex of a misc draw: XNA's `VertexPositionColorTexture` widened to what both families give the vertex shaders
/// (`VertexStrip.CustomVertexInfo`: Vector2 position, Color, Vector3 texcoord; SpriteBatch: Vector3 position, Color,
/// Vector2 texcoord). 28 bytes: position (3 floats, z = 0 for a strip), colour (R, G, B, A bytes, premultiplied as XNA's
/// `Color`), texcoord (3 floats, z = 0 for a sprite).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MiscVertex {
    pub position: [f32; 3],
    pub color: [u8; 4],
    pub uv: [f32; 3],
}

/// Sampler 0 of a misc draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MiscS0 {
    /// The draw's own texture, from the atlas (a sprite-like draw: `DrawData.texture`). The texcoords of the vertices are
    /// the texture's own (0-1 over the whole texture, as SpriteBatch writes them), the sampler is the atlas one (nearest,
    /// clamped to the texture's own texels).
    Texture(TextureId),
    /// `UseImage0`: a standalone image, sampled with the draw's sampler state.
    Image(MiscImageId),
    /// Nothing bound: the 1x1 white stand-in.
    White,
}

/// The sampler state of the images of a misc draw (`MiscShaderData.UseSamplerState`; the default is `LinearWrap`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MiscSampler {
    #[default]
    LinearWrap,
    LinearClamp,
    /// Nearest filtering (not a vanilla state): the device check's exact mode.
    PointWrap,
    PointClamp,
}

/// Face culling of a misc draw (the rasteriser state of the batch the draw was made in; XNA's default is
/// `CullCounterClockwise`, which makes `VertexStrip`'s back-side indices meaningful).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MiscCull {
    /// Both faces (SpriteBatch quads).
    #[default]
    None,
    /// D3D's `CullCounterClockwise`: triangles wound counter-clockwise on screen are not drawn.
    CounterClockwise,
    /// D3D's `CullClockwise`: the cull of a flipped view (`Main.Rasterizer` while `gravDir` is not 1, Main.cs 63372): the
    /// triangles wound clockwise on screen are not drawn. The renderer uses it for a `CounterClockwise` draw when the view is
    /// flipped (L3 part E).
    Clockwise,
}

/// One `MiscShaderData.Apply` plus one indexed triangle list: the parameter block, the images and the vertices of a draw.
#[derive(Clone, Copy, Debug)]
pub struct MiscDraw<'a> {
    /// A misc pass ([`ShaderId::misc`]).
    pub pass: ShaderId,
    pub vertices: &'a [MiscVertex],
    /// Triangle-list indices (XNA's `short` indices), relative to `vertices`.
    pub indices: &'a [u16],
    /// The pass's constant registers `c0`-`c15`, computed by `trs_present::misc_draw::misc_registers` from the draw's
    /// `MiscShaderData` parameters (the CTAB-named registers are the parameters, the others the preshader's outputs).
    pub registers: [[f32; 4]; 16],
    /// `MatrixTransform` as the vertex stage reads it: `matrix[i]` is the i-th column of XNA's `Matrix` (D3D's `c16 + i`), so
    /// `oPos.x = dot((x, y, z, 1), matrix[0])`. Read by the vertex passes only.
    pub matrix: [[f32; 4]; 4],
    pub s0: MiscS0,
    /// `UseImage1` and `UseImage2` (`None`: the white stand-in).
    pub s1: Option<MiscImageId>,
    pub s2: Option<MiscImageId>,
    pub sampler: MiscSampler,
    pub blend: Blend,
    pub cull: MiscCull,
    /// The draw is made after the first `after_sprites` sprites of the scene (and before the rest).
    pub after_sprites: usize,
}

/// One full-screen filter pass (plan 69, 7g5 s4): vanilla's `ScreenShaderData.Apply` over the captured frame. The frame so far
/// (every sprite and misc draw of the scene) is captured into a sampled image; each screen draw then reads the result of the
/// one before it (the first reads the capture) and the last writes the target. The passes run in the order of the slice.
#[derive(Clone, Copy, Debug)]
pub struct ScreenDraw {
    /// The ScreenShader pass by its vanilla pass index ([`shaders::SCREEN_PASSES`]).
    pub pass: u32,
    /// The pass's constant registers `c0`-`c15`, computed by `trs_present::screen_draw::block` from the named parameters.
    pub block: DyeBlock,
    pub blend: Blend,
    /// The vertex colour of the filter's draw (`v0`; `Main.ColorOfTheSkies` for `FilterManager.EndCapture`): read by the passes that
    /// read `v0` (13, 14, 15, 16, 19, 25). White for a draw with no tint.
    pub tint: [f32; 4],
    /// `UseImage1`-`UseImage3` (sampler 1-3; `None` is the 1x1 white stand-in). The images are `add_misc_image` images.
    pub images: [Option<MiscImageId>; 3],
    /// The sampler state of the captured frame (s0) and of the images (s1-s3).
    pub scene_sampler: MiscSampler,
    pub image_sampler: MiscSampler,
}

/// One frame's content.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub clear_color: [f32; 4],
    pub sprites: &'a [Sprite],
    /// The misc-pass draws (plan 69, 7g4 s2), each placed among the sprites by `after_sprites`. Empty for every scene that
    /// has none (the sprite path is unchanged).
    pub misc: &'a [MiscDraw<'a>],
    /// The screen filters (plan 69, 7g5 s4), run in order over the frame the sprites and misc draws made. Empty for every scene
    /// without filters: such a scene draws straight to the target and creates none of the capture resources.
    pub screen: &'a [ScreenDraw],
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
    /// Sprites that name a pixel-shader pass the backend does not have (plan 69, 7g1 d), not drawn.
    pub sprites_no_pass: u64,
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
    /// Re-uploads an existing texture in place (plan 72, 10a.9a decision 1, 2026-12-19): the same size and padding as placed;
    /// the new pixels reach the atlas in the frames after this call (the upload budget applies). Sprites keep their texture.
    fn update_texture(&mut self, id: TextureId, data: TextureData) -> Result<(), RenderError>;
    /// Plan 72, 10a.11 follow-up 7e: re-uploads a region of an unpadded texture (`data` is the region's pixels, `data.width` by `data.height`,
    /// placed at `(x, y)` of the texture; `data.pad` is 0). Only those rows are staged, so a one-texel change costs one texel. A renderer
    /// that does not do region updates answers an error and the caller sends the whole texture.
    fn update_texture_region(&mut self, _id: TextureId, _x: u32, _y: u32, _data: TextureData) -> Result<(), RenderError> {
        Err(RenderError("update_texture_region: not supported".into()))
    }
    /// Holds an image for the dye passes' sampler 1 (plan 69, 7g3 e). Uploaded at once (the image is not in the atlas).
    fn add_dye_image(&mut self, data: TextureData) -> Result<DyeImageId, RenderError>;
    /// Holds an image for the misc passes' samplers 0-2 (plan 69, 7g4 s2). Uploaded at once, never in the atlas.
    fn add_misc_image(&mut self, data: TextureData) -> Result<MiscImageId, RenderError>;
    /// Takes a fragment stage in SPIR-V as one more misc pass (`behind`) or screen pass (plan 82, 14e); its number among them.
    fn add_shader(&mut self, _behind: bool, _code: &[u8]) -> Result<u16, RenderError> {
        Err(RenderError("no shaders of others".into()))
    }
}
