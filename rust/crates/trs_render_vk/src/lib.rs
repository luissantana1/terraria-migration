//! The Vulkan renderer (PLATFORM_ARCHITECTURE.md §6.1; plans/65-window-and-vulkan.md), on `ash` and
//! `gpu-allocator`.
//!
//! - Vulkan 1.1 baseline, dynamic rendering required (core 1.3 or `VK_KHR_dynamic_rendering`), one graphics+present
//!   queue, two frames in flight.
//! - Shaders: GLSL 450 compiled by naga in `build.rs`.
//! - Device-local buffers are filled through a staging buffer; per-frame data lives in host-visible buffers.
//! - Sprites sample the atlas (`atlas.rs`): 4096² pages fed through a 4 MB-per-frame upload budget, drawn in runs
//!   per page.
//! - [`VulkanRenderer::new_headless`] renders to an offscreen image that [`VulkanRenderer::read_pixels`] reads back,
//!   for tests and frame comparisons.
//!
//! Nothing here knows about SDL: the client passes the instance extensions and a function that creates the surface.

use std::ffi::CString;

use ash::vk;
use gpu_allocator::vulkan::{Allocation, AllocationCreateDesc, AllocationScheme};
use gpu_allocator::MemoryLocation;
use trs_render::{Blend, FrameStats, FrameStatus, RenderError, Renderer, Scene, ShaderId, Sprite, TextureData, TextureId};

mod atlas;
mod context;
mod light;
mod swapchain;

use atlas::Atlas;
use context::Context;
use swapchain::Swapchain;

pub type Result<T> = std::result::Result<T, RenderError>;

pub(crate) fn fail(message: impl Into<String>) -> RenderError {
    RenderError(message.into())
}

const FRAMES_IN_FLIGHT: usize = 2;

/// Sprites per frame. 64k × 112 bytes = 7 MiB per frame in flight; more are dropped and counted.
pub const MAX_SPRITES: usize = 65536;

pub use atlas::{MAX_PAGES, PAGE_SIZE, UPLOAD_BUDGET};

/// One sprite as the vertex shader reads it (`shaders/sprite.vert`, binding 1).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Instance {
    dst: [f32; 4],
    /// Source rectangle in atlas pixels.
    src: [f32; 4],
    /// Corner tints: top left, top right, bottom left, bottom right.
    colors: [[f32; 4]; 4],
    /// x = atlas page, read on the CPU to cut draw runs; y and z are the flips (1 when mirrored), read by the GPU.
    page: [f32; 4],
    /// cos and sin of the rotation, then the origin in destination pixels (scaled from the source rectangle). The
    /// vertex shader turns each corner about the origin.
    xform: [f32; 4],
    /// The pixel-shader pass's parameters (plan 69, 7g1 d; `shaders/sprite.vert` location 9).
    params: [f32; 4],
}

/// The offscreen target's format: RGBA bytes in memory order, so `read_pixels` needs no swizzle.
const OFFSCREEN_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

static SPRITE_VERT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sprite.vert.spv"));
static SPRITE_FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sprite.frag.spv"));
/// The built-in pixel-shader passes, in `trs_render::shaders::BUILTIN` order (`ShaderId(i + 1)`).
static HORIZON_CLOUDS_FRAG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/horizon_clouds.frag.spv"));
const PASS_CODE: [(ShaderId, &[u8]); 1] = [(ShaderId::HORIZON_CLOUDS, HORIZON_CLOUDS_FRAG)];

/// The compiled shaders, for the SPIR-V checks in the tests.
pub fn shader_binaries() -> [(&'static str, &'static [u8]); 4] {
    [
        ("sprite.vert", SPRITE_VERT),
        ("sprite.frag", SPRITE_FRAG),
        ("horizon_clouds.frag", HORIZON_CLOUDS_FRAG),
        ("light_blur.comp", include_bytes!(concat!(env!("OUT_DIR"), "/light_blur.comp.spv"))),
    ]
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Turn on `VK_LAYER_KHRONOS_validation` when it is installed; its messages are counted in [`FrameStats`].
    pub validation: bool,
    pub vsync: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { validation: cfg!(debug_assertions), vsync: true }
    }
}

/// The sprites that fit this frame, and how many were dropped.
pub fn clip_sprites(sprites: &[Sprite], capacity: usize) -> (&[Sprite], usize) {
    let n = sprites.len().min(capacity);
    (&sprites[..n], sprites.len() - n)
}

/// A sprite in atlas terms, or `None` while its texture is still uploading (or the id is unknown).
fn to_instance(atlas: &Atlas, s: &Sprite) -> Option<Instance> {
    let e = atlas.entries.get(s.texture.0 as usize).filter(|e| e.ready)?;
    Some(Instance {
        dst: s.dst,
        src: [e.x as f32 + s.src[0], e.y as f32 + s.src[1], s.src[2], s.src[3]],
        colors: s.corners.unwrap_or([s.color; 4]),
        page: [e.page as f32, s.flip_x as u8 as f32, s.flip_y as u8 as f32, 0.0],
        xform: transform(s),
        params: s.params,
    })
}

/// cos and sin of the rotation, and the origin in destination pixels. A sprite with no rotation and no origin gets
/// (1, 0, 0, 0), for which the vertex shader computes the corners exactly as it did before rotation existed.
fn transform(s: &Sprite) -> [f32; 4] {
    let (sin, cos) = if s.rot == 0.0 { (0.0, 1.0) } else { s.rot.sin_cos() };
    // A zero-sized source has no scale to apply, so the origin stays unscaled.
    let scale = |d: f32, src: f32| if src == 0.0 { 1.0 } else { d / src };
    let (sx, sy) = (scale(s.dst[2], s.src[2]), scale(s.dst[3], s.src[3]));
    [cos, sin, s.origin[0] * sx, s.origin[1] * sy]
}

pub(crate) struct Buffer {
    pub(crate) raw: vk::Buffer,
    pub(crate) alloc: Option<Allocation>,
}

impl Buffer {
    pub(crate) fn new(ctx: &mut Context, size: u64, usage: vk::BufferUsageFlags, location: MemoryLocation, name: &str) -> Result<Self> {
        let info = vk::BufferCreateInfo::default().size(size).usage(usage).sharing_mode(vk::SharingMode::EXCLUSIVE);
        let raw = unsafe { ctx.device.create_buffer(&info, None) }.map_err(|e| fail(format!("{name}: {e}")))?;
        let requirements = unsafe { ctx.device.get_buffer_memory_requirements(raw) };
        let alloc = match ctx.allocator.allocate(&AllocationCreateDesc {
            name,
            requirements,
            location,
            linear: true,
            allocation_scheme: AllocationScheme::GpuAllocatorManaged,
        }) {
            Ok(a) => a,
            Err(e) => {
                unsafe { ctx.device.destroy_buffer(raw, None) };
                return Err(fail(format!("{name}: {e}")));
            }
        };
        if let Err(e) = unsafe { ctx.device.bind_buffer_memory(raw, alloc.memory(), alloc.offset()) } {
            let _ = ctx.allocator.free(alloc);
            unsafe { ctx.device.destroy_buffer(raw, None) };
            return Err(fail(format!("{name}: {e}")));
        }
        Ok(Self { raw, alloc: Some(alloc) })
    }

    pub(crate) fn mapped(&mut self) -> &mut [u8] {
        self.alloc.as_mut().and_then(|a| a.mapped_slice_mut()).expect("host-visible buffer")
    }

    pub(crate) fn destroy(&mut self, ctx: &mut Context) {
        if let Some(a) = self.alloc.take() {
            let _ = ctx.allocator.free(a);
        }
        if self.raw != vk::Buffer::null() {
            unsafe { ctx.device.destroy_buffer(self.raw, None) };
            self.raw = vk::Buffer::null();
        }
    }
}

pub(crate) fn color_view(ctx: &Context, image: vk::Image, format: vk::Format) -> Result<vk::ImageView> {
    let info = vk::ImageViewCreateInfo::default()
        .image(image)
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(format)
        .subresource_range(color_range());
    unsafe { ctx.device.create_image_view(&info, None) }.map_err(|e| fail(format!("image view: {e}")))
}

pub(crate) fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    }
}

/// The headless target: one device-local image and a host-visible buffer to read it back.
struct Offscreen {
    image: vk::Image,
    alloc: Option<Allocation>,
    view: vk::ImageView,
    extent: vk::Extent2D,
    readback: Buffer,
}

impl Offscreen {
    fn new(ctx: &mut Context, width: u32, height: u32) -> Result<Self> {
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(OFFSCREEN_FORMAT)
            .extent(vk::Extent3D { width, height, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = unsafe { ctx.device.create_image(&info, None) }.map_err(|e| fail(format!("offscreen image: {e}")))?;
        let requirements = unsafe { ctx.device.get_image_memory_requirements(image) };
        let alloc = ctx
            .allocator
            .allocate(&AllocationCreateDesc {
                name: "offscreen",
                requirements,
                location: MemoryLocation::GpuOnly,
                linear: false,
                allocation_scheme: AllocationScheme::GpuAllocatorManaged,
            })
            .map_err(|e| fail(format!("offscreen memory: {e}")));
        let alloc = match alloc {
            Ok(a) => a,
            Err(e) => {
                unsafe { ctx.device.destroy_image(image, None) };
                return Err(e);
            }
        };
        let mut this = Self {
            image,
            alloc: Some(alloc),
            view: vk::ImageView::null(),
            extent: vk::Extent2D { width, height },
            readback: Buffer { raw: vk::Buffer::null(), alloc: None },
        };
        let a = this.alloc.as_ref().unwrap();
        if let Err(e) = unsafe { ctx.device.bind_image_memory(image, a.memory(), a.offset()) } {
            this.destroy(ctx);
            return Err(fail(format!("offscreen bind: {e}")));
        }
        match color_view(ctx, image, OFFSCREEN_FORMAT) {
            Ok(v) => this.view = v,
            Err(e) => {
                this.destroy(ctx);
                return Err(e);
            }
        }
        let bytes = width as u64 * height as u64 * 4;
        match Buffer::new(ctx, bytes, vk::BufferUsageFlags::TRANSFER_DST, MemoryLocation::GpuToCpu, "readback") {
            Ok(b) => this.readback = b,
            Err(e) => {
                this.destroy(ctx);
                return Err(e);
            }
        }
        Ok(this)
    }

    fn destroy(&mut self, ctx: &mut Context) {
        self.readback.destroy(ctx);
        unsafe {
            if self.view != vk::ImageView::null() {
                ctx.device.destroy_image_view(self.view, None);
                self.view = vk::ImageView::null();
            }
        }
        if let Some(a) = self.alloc.take() {
            let _ = ctx.allocator.free(a);
        }
        if self.image != vk::Image::null() {
            unsafe { ctx.device.destroy_image(self.image, None) };
            self.image = vk::Image::null();
        }
    }
}

enum Target {
    Window { swapchain: Swapchain, rebuild: bool },
    Offscreen(Offscreen),
}

struct Frame {
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    image_available: vk::Semaphore,
    fence: vk::Fence,
    instances: Buffer,
    /// Texture uploads for this frame, up to the budget.
    staging: Buffer,
}

impl Frame {
    fn new(ctx: &mut Context, index: usize) -> Result<Self> {
        let dev = &ctx.device;
        let pool = unsafe {
            dev.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(ctx.queue_family)
                    .flags(vk::CommandPoolCreateFlags::TRANSIENT),
                None,
            )
        }
        .map_err(|e| fail(format!("command pool: {e}")))?;
        let mut this = Self {
            pool,
            cmd: vk::CommandBuffer::null(),
            image_available: vk::Semaphore::null(),
            fence: vk::Fence::null(),
            instances: Buffer { raw: vk::Buffer::null(), alloc: None },
            staging: Buffer { raw: vk::Buffer::null(), alloc: None },
        };
        let made: Result<()> = (|| {
            this.cmd = unsafe {
                dev.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
            }
            .map_err(|e| fail(format!("command buffer: {e}")))?[0];
            this.image_available = unsafe { dev.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }
                .map_err(|e| fail(format!("semaphore: {e}")))?;
            this.fence = unsafe {
                dev.create_fence(&vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED), None)
            }
            .map_err(|e| fail(format!("fence: {e}")))?;
            Ok(())
        })();
        if let Err(e) = made {
            this.destroy(ctx);
            return Err(e);
        }
        let name = format!("sprite instances {index}");
        match Buffer::new(
            ctx,
            (MAX_SPRITES * std::mem::size_of::<Instance>()) as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            MemoryLocation::CpuToGpu,
            &name,
        ) {
            Ok(b) => this.instances = b,
            Err(e) => {
                this.destroy(ctx);
                return Err(e);
            }
        }
        let name = format!("upload staging {index}");
        match Buffer::new(ctx, UPLOAD_BUDGET, vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, &name) {
            Ok(b) => this.staging = b,
            Err(e) => {
                this.destroy(ctx);
                return Err(e);
            }
        }
        Ok(this)
    }

    fn destroy(&mut self, ctx: &mut Context) {
        self.instances.destroy(ctx);
        self.staging.destroy(ctx);
        unsafe {
            if self.fence != vk::Fence::null() {
                ctx.device.destroy_fence(self.fence, None);
            }
            if self.image_available != vk::Semaphore::null() {
                ctx.device.destroy_semaphore(self.image_available, None);
            }
            // Frees the command buffer with it.
            ctx.device.destroy_command_pool(self.pool, None);
        }
        self.fence = vk::Fence::null();
        self.image_available = vk::Semaphore::null();
    }
}

/// One pipeline per blend mode, indexed by [`blend_index`]: the plain sprite pipelines, and one set per built-in pixel-shader
/// pass (`PASS_CODE`, plan 69, 7g1 d).
struct SpritePipeline {
    layout: vk::PipelineLayout,
    pipelines: [vk::Pipeline; 2],
    passes: Vec<(ShaderId, [vk::Pipeline; 2])>,
    format: vk::Format,
}

/// A draw run: consecutive sprites that share an atlas page, a blend and a pixel-shader pass (one bind and one draw).
#[derive(Clone, Copy, Debug)]
struct Run {
    page: u32,
    blend: Blend,
    pass: ShaderId,
    first: u32,
    count: u32,
}

fn blend_index(blend: Blend) -> usize {
    match blend {
        Blend::Alpha => 0,
        Blend::Additive => 1,
    }
}

impl SpritePipeline {
    fn new(ctx: &Context, format: vk::Format, set_layout: vk::DescriptorSetLayout) -> Result<Self> {
        let dev = &ctx.device;
        let push = [vk::PushConstantRange { stage_flags: vk::ShaderStageFlags::VERTEX, offset: 0, size: 16 }];
        let set_layouts = [set_layout];
        let layout = unsafe {
            dev.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts).push_constant_ranges(&push),
                None,
            )
        }
        .map_err(|e| fail(format!("pipeline layout: {e}")))?;
        let vert = shader_module(ctx, SPRITE_VERT);
        let made = match &vert {
            Ok(v) => Self::build_passes(ctx, layout, *v, format),
            Err(e) => Err(fail(e.0.clone())),
        };
        unsafe {
            if let Ok(v) = vert {
                dev.destroy_shader_module(v, None);
            }
        }
        match made {
            Ok((pipelines, passes)) => Ok(Self { layout, pipelines, passes, format }),
            Err(e) => {
                unsafe { dev.destroy_pipeline_layout(layout, None) };
                Err(e)
            }
        }
    }

    /// The plain sprite pipelines (`sprite.frag`) and one set per built-in pass; all or nothing.
    fn build_passes(ctx: &Context, layout: vk::PipelineLayout, vert: vk::ShaderModule, format: vk::Format) -> Result<([vk::Pipeline; 2], Vec<(ShaderId, [vk::Pipeline; 2])>)> {
        let plain = Self::build_with(ctx, layout, vert, SPRITE_FRAG, format)?;
        let mut passes: Vec<(ShaderId, [vk::Pipeline; 2])> = Vec::new();
        for (id, code) in PASS_CODE {
            match Self::build_with(ctx, layout, vert, code, format) {
                Ok(p) => passes.push((id, p)),
                Err(e) => {
                    let all = std::iter::once(plain).chain(passes.iter().map(|(_, p)| *p));
                    unsafe {
                        for pair in all {
                            for p in pair {
                                ctx.device.destroy_pipeline(p, None);
                            }
                        }
                    }
                    return Err(e);
                }
            }
        }
        Ok((plain, passes))
    }

    /// One fragment module's pipelines (both blends), the module destroyed after the pipelines are made.
    fn build_with(ctx: &Context, layout: vk::PipelineLayout, vert: vk::ShaderModule, code: &[u8], format: vk::Format) -> Result<[vk::Pipeline; 2]> {
        let frag = shader_module(ctx, code)?;
        let made = Self::build_all(ctx, layout, vert, frag, format);
        unsafe { ctx.device.destroy_shader_module(frag, None) };
        made
    }

    /// The pipelines of a pass (`ShaderId::NONE`: the plain sprite pipelines), `None` when the backend has no such pass.
    fn pipelines_for(&self, pass: ShaderId) -> Option<[vk::Pipeline; 2]> {
        if pass == ShaderId::NONE {
            return Some(self.pipelines);
        }
        self.passes.iter().find(|(id, _)| *id == pass).map(|(_, p)| *p)
    }

    fn build_all(ctx: &Context, layout: vk::PipelineLayout, vert: vk::ShaderModule, frag: vk::ShaderModule, format: vk::Format) -> Result<[vk::Pipeline; 2]> {
        let alpha = Self::build(ctx, layout, vert, frag, format, Blend::Alpha)?;
        match Self::build(ctx, layout, vert, frag, format, Blend::Additive) {
            Ok(additive) => Ok([alpha, additive]),
            Err(e) => {
                unsafe { ctx.device.destroy_pipeline(alpha, None) };
                Err(e)
            }
        }
    }

    fn build(ctx: &Context, layout: vk::PipelineLayout, vert: vk::ShaderModule, frag: vk::ShaderModule, format: vk::Format, blend: Blend) -> Result<vk::Pipeline> {
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vert).name(c"main"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(frag).name(c"main"),
        ];
        let bindings = [
            vk::VertexInputBindingDescription { binding: 0, stride: 8, input_rate: vk::VertexInputRate::VERTEX },
            vk::VertexInputBindingDescription {
                binding: 1,
                stride: std::mem::size_of::<Instance>() as u32,
                input_rate: vk::VertexInputRate::INSTANCE,
            },
        ];
        let attributes = [
            vk::VertexInputAttributeDescription { location: 0, binding: 0, format: vk::Format::R32G32_SFLOAT, offset: 0 },
            vk::VertexInputAttributeDescription { location: 1, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 0 },
            vk::VertexInputAttributeDescription { location: 2, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 16 },
            vk::VertexInputAttributeDescription { location: 3, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 32 },
            vk::VertexInputAttributeDescription { location: 4, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 48 },
            vk::VertexInputAttributeDescription { location: 5, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 64 },
            vk::VertexInputAttributeDescription { location: 6, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 80 },
            vk::VertexInputAttributeDescription { location: 7, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 96 },
            vk::VertexInputAttributeDescription { location: 8, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 112 },
            vk::VertexInputAttributeDescription { location: 9, binding: 1, format: vk::Format::R32G32B32A32_SFLOAT, offset: 128 },
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        // Premultiplied alpha over the target (vanilla's BlendState.AlphaBlend: One, InvSrcAlpha), or added to it
        // (BlendState.Additive: One, One).
        let dst_factor = match blend {
            Blend::Alpha => vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            Blend::Additive => vk::BlendFactor::ONE,
        };
        let blend_attachment = [vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::ONE)
            .dst_color_blend_factor(dst_factor)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(dst_factor)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachment);
        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
        let formats = [format];
        let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);
        let pipelines = unsafe { ctx.device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) }
            .map_err(|(_, e)| fail(format!("sprite pipeline: {e}")))?;
        Ok(pipelines[0])
    }

    fn destroy(&mut self, ctx: &Context) {
        unsafe {
            for p in self.pipelines.into_iter().chain(self.passes.iter().flat_map(|(_, p)| *p)) {
                ctx.device.destroy_pipeline(p, None);
            }
            ctx.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}

pub(crate) fn shader_module(ctx: &Context, bytes: &[u8]) -> Result<vk::ShaderModule> {
    let words = ash::util::read_spv(&mut std::io::Cursor::new(bytes)).map_err(|e| fail(format!("SPIR-V: {e}")))?;
    unsafe { ctx.device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None) }
        .map_err(|e| fail(format!("shader module: {e}")))
}

/// Records and runs one command buffer, waiting for it: uploads and readbacks outside the frame loop.
pub(crate) fn submit_once(ctx: &Context, record: impl FnOnce(vk::CommandBuffer)) -> Result<()> {
    let dev = &ctx.device;
    let pool = unsafe {
        dev.create_command_pool(
            &vk::CommandPoolCreateInfo::default()
                .queue_family_index(ctx.queue_family)
                .flags(vk::CommandPoolCreateFlags::TRANSIENT),
            None,
        )
    }
    .map_err(|e| fail(format!("command pool: {e}")))?;
    let run = || -> Result<()> {
        let cmd = unsafe {
            dev.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1),
            )
        }
        .map_err(|e| fail(format!("command buffer: {e}")))?[0];
        unsafe {
            dev.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))
                .map_err(|e| fail(format!("begin: {e}")))?;
            record(cmd);
            dev.end_command_buffer(cmd).map_err(|e| fail(format!("end: {e}")))?;
            let fence = dev.create_fence(&vk::FenceCreateInfo::default(), None).map_err(|e| fail(format!("fence: {e}")))?;
            let cmds = [cmd];
            let submitted = dev
                .queue_submit(ctx.queue, &[vk::SubmitInfo::default().command_buffers(&cmds)], fence)
                .and_then(|_| dev.wait_for_fences(&[fence], true, u64::MAX));
            dev.destroy_fence(fence, None);
            submitted.map_err(|e| fail(format!("submit: {e}")))
        }
    };
    let result = run();
    unsafe { dev.destroy_command_pool(pool, None) };
    result
}

/// The unit quad as two triangles, in a device-local buffer filled through a staging buffer.
fn upload_quad(ctx: &mut Context) -> Result<Buffer> {
    const QUAD: [[f32; 2]; 6] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let bytes: &[u8] = unsafe { std::slice::from_raw_parts(QUAD.as_ptr().cast(), std::mem::size_of_val(&QUAD)) };
    let size = bytes.len() as u64;
    let mut staging = Buffer::new(ctx, size, vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, "quad staging")?;
    staging.mapped()[..bytes.len()].copy_from_slice(bytes);
    let mut quad = match Buffer::new(
        ctx,
        size,
        vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::VERTEX_BUFFER,
        MemoryLocation::GpuOnly,
        "unit quad",
    ) {
        Ok(b) => b,
        Err(e) => {
            staging.destroy(ctx);
            return Err(e);
        }
    };
    let copied = submit_once(ctx, |cmd| unsafe {
        ctx.device.cmd_copy_buffer(cmd, staging.raw, quad.raw, &[vk::BufferCopy { src_offset: 0, dst_offset: 0, size }]);
    });
    staging.destroy(ctx);
    if let Err(e) = copied {
        quad.destroy(ctx);
        return Err(e);
    }
    Ok(quad)
}

/// What a render target must provide for one frame.
struct FrameTarget {
    image: vk::Image,
    view: vk::ImageView,
    extent: vk::Extent2D,
    final_layout: vk::ImageLayout,
}

pub struct VulkanRenderer {
    ctx: Context,
    /// The lighting blur's compute pipeline, made on first use.
    light: Option<light::LightBlur>,
    target: Target,
    frames: Vec<Frame>,
    frame: usize,
    pipeline: SpritePipeline,
    atlas: Atlas,
    quad: Buffer,
    /// This frame's sprites in atlas terms, and its draw runs (page, first instance, count); kept to reuse the
    /// allocations.
    instances: Vec<Instance>,
    runs: Vec<Run>,
    size: (u32, u32),
    vsync: bool,
    stats: FrameStats,
}

impl VulkanRenderer {
    /// A renderer for a window. `extensions` are the instance extensions the window system needs and `surface`
    /// creates the window's surface from the instance (both from `trs_platform`). `size` is the drawable size.
    pub fn new(
        extensions: &[CString],
        surface: &dyn Fn(&ash::Entry, &ash::Instance) -> Result<vk::SurfaceKHR>,
        size: (u32, u32),
        options: Options,
    ) -> Result<Self> {
        let mut ctx = Context::new(extensions, Some(surface), options.validation)?;
        let swapchain = Swapchain::new(&ctx, size, options.vsync, None)?;
        let format = swapchain.format;
        let mut target = Target::Window { swapchain, rebuild: false };
        match Self::finish(&mut ctx, format) {
            Ok((frames, pipeline, atlas, quad)) => Ok(Self::assemble(ctx, target, frames, pipeline, atlas, quad, size, options.vsync)),
            Err(e) => {
                if let Target::Window { swapchain, .. } = &mut target {
                    swapchain.destroy(&ctx);
                }
                Err(e)
            }
        }
    }

    /// A renderer with no window, drawing into a `width` × `height` RGBA image.
    pub fn new_headless(width: u32, height: u32, options: Options) -> Result<Self> {
        let mut ctx = Context::new(&[], None, options.validation)?;
        let mut offscreen = Offscreen::new(&mut ctx, width, height)?;
        match Self::finish(&mut ctx, OFFSCREEN_FORMAT) {
            Ok((frames, pipeline, atlas, quad)) => Ok(Self::assemble(
                ctx,
                Target::Offscreen(offscreen),
                frames,
                pipeline,
                atlas,
                quad,
                (width, height),
                options.vsync,
            )),
            Err(e) => {
                offscreen.destroy(&mut ctx);
                Err(e)
            }
        }
    }

    fn finish(ctx: &mut Context, format: vk::Format) -> Result<(Vec<Frame>, SpritePipeline, Atlas, Buffer)> {
        let mut frames = Vec::new();
        for i in 0..FRAMES_IN_FLIGHT {
            match Frame::new(ctx, i) {
                Ok(f) => frames.push(f),
                Err(e) => {
                    for f in &mut frames {
                        f.destroy(ctx);
                    }
                    return Err(e);
                }
            }
        }
        let undo = |ctx: &mut Context, frames: &mut Vec<Frame>| {
            for f in frames.iter_mut() {
                f.destroy(ctx);
            }
        };
        let mut atlas = match Atlas::new(ctx) {
            Ok(a) => a,
            Err(e) => {
                undo(ctx, &mut frames);
                return Err(e);
            }
        };
        let mut pipeline = match SpritePipeline::new(ctx, format, atlas.set_layout) {
            Ok(p) => p,
            Err(e) => {
                atlas.destroy(ctx);
                undo(ctx, &mut frames);
                return Err(e);
            }
        };
        let quad = match upload_quad(ctx) {
            Ok(q) => q,
            Err(e) => {
                pipeline.destroy(ctx);
                atlas.destroy(ctx);
                undo(ctx, &mut frames);
                return Err(e);
            }
        };
        Ok((frames, pipeline, atlas, quad))
    }

    #[allow(clippy::too_many_arguments)]
    fn assemble(
        ctx: Context,
        target: Target,
        frames: Vec<Frame>,
        pipeline: SpritePipeline,
        atlas: Atlas,
        quad: Buffer,
        size: (u32, u32),
        vsync: bool,
    ) -> Self {
        let mut stats = FrameStats::default();
        let extent = match &target {
            Target::Window { swapchain, .. } => swapchain.extent,
            Target::Offscreen(o) => o.extent,
        };
        stats.width = extent.width;
        stats.height = extent.height;
        Self { ctx, light: None, target, frames, frame: 0, pipeline, atlas, quad, instances: Vec::new(), runs: Vec::new(), size, vsync, stats }
    }

    pub fn device_name(&self) -> &str {
        &self.ctx.device_name
    }

    /// Whether the validation layer is on (asked for and installed).
    pub fn validation_on(&self) -> bool {
        self.ctx.validation_on()
    }

    fn rebuild_swapchain(&mut self) -> Result<()> {
        let Target::Window { swapchain, rebuild } = &mut self.target else { return Ok(()) };
        unsafe { self.ctx.device.device_wait_idle() }.map_err(|e| fail(format!("wait idle: {e}")))?;
        let mut fresh = Swapchain::new(&self.ctx, self.size, self.vsync, Some(swapchain))?;
        std::mem::swap(swapchain, &mut fresh);
        fresh.destroy(&self.ctx);
        *rebuild = false;
        self.stats.swapchain_rebuilds += 1;
        self.stats.width = swapchain.extent.width;
        self.stats.height = swapchain.extent.height;
        if swapchain.format != self.pipeline.format {
            let format = swapchain.format;
            let fresh = SpritePipeline::new(&self.ctx, format, self.atlas.set_layout)?;
            self.pipeline.destroy(&self.ctx);
            self.pipeline = fresh;
        }
        Ok(())
    }

    fn record(&mut self, cmd: vk::CommandBuffer, target: &FrameTarget, scene: &Scene<'_>, copies: &[atlas::Copy]) -> Result<()> {
        unsafe {
            self.ctx
                .device
                .begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))
                .map_err(|e| fail(format!("begin frame: {e}")))?;
            let staging = self.frames[self.frame].staging.raw;
            self.atlas.record_uploads(&self.ctx, cmd, staging, copies);
        }
        let dev = &self.ctx.device;
        unsafe {
            // The previous contents are not needed: UNDEFINED discards them. The stage matches the acquire wait.
            let to_draw = vk::ImageMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::empty())
                .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(target.image)
                .subresource_range(color_range());
            dev.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_draw],
            );
            let attachment = [vk::RenderingAttachmentInfo::default()
                .image_view(target.view)
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: scene.clear_color } })];
            let area = vk::Rect2D { offset: vk::Offset2D { x: 0, y: 0 }, extent: target.extent };
            let rendering = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&attachment);
            self.ctx.begin_rendering(cmd, &rendering);
            if !self.runs.is_empty() {
                let viewport = vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: target.extent.width as f32,
                    height: target.extent.height as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                };
                dev.cmd_set_viewport(cmd, 0, &[viewport]);
                dev.cmd_set_scissor(cmd, 0, &[area]);
                let page = PAGE_SIZE as f32;
                let push = [target.extent.width as f32, target.extent.height as f32, page, page];
                let push_bytes: &[u8] = std::slice::from_raw_parts(push.as_ptr().cast(), 16);
                dev.cmd_push_constants(cmd, self.pipeline.layout, vk::ShaderStageFlags::VERTEX, 0, push_bytes);
                dev.cmd_bind_vertex_buffers(cmd, 0, &[self.quad.raw, self.frames[self.frame].instances.raw], &[0, 0]);
                for run in &self.runs {
                    // Runs are only made for passes the backend has (`has_pass` at the sprite loop).
                    let Some(pipelines) = self.pipeline.pipelines_for(run.pass) else { continue };
                    dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipelines[blend_index(run.blend)]);
                    dev.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline.layout, 0, &[self.atlas.set(run.page)], &[]);
                    dev.cmd_draw(cmd, 6, run.count, 0, run.first);
                }
            }
            self.ctx.end_rendering(cmd);
            let (dst_stage, dst_access) = if target.final_layout == vk::ImageLayout::TRANSFER_SRC_OPTIMAL {
                (vk::PipelineStageFlags::TRANSFER, vk::AccessFlags::TRANSFER_READ)
            } else {
                (vk::PipelineStageFlags::BOTTOM_OF_PIPE, vk::AccessFlags::empty())
            };
            let to_final = vk::ImageMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                .dst_access_mask(dst_access)
                .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .new_layout(target.final_layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(target.image)
                .subresource_range(color_range());
            dev.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                dst_stage,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_final],
            );
            dev.end_command_buffer(cmd).map_err(|e| fail(format!("end frame: {e}")))?;
        }
        Ok(())
    }

    fn render_frame(&mut self, scene: &Scene<'_>) -> Result<FrameStatus> {
        if self.size.0 == 0 || self.size.1 == 0 {
            self.stats.skipped += 1;
            return Ok(FrameStatus::Skipped);
        }
        if matches!(self.target, Target::Window { rebuild: true, .. }) {
            self.rebuild_swapchain()?;
        }
        let fi = self.frame;
        let fence = self.frames[fi].fence;
        unsafe { self.ctx.device.wait_for_fences(&[fence], true, u64::MAX) }.map_err(|e| fail(format!("wait frame: {e}")))?;

        let image_available = self.frames[fi].image_available;
        let (image_index, target) = match &mut self.target {
            Target::Window { swapchain, rebuild } => {
                match unsafe { swapchain.loader.acquire_next_image(swapchain.raw, u64::MAX, image_available, vk::Fence::null()) } {
                    Ok((index, suboptimal)) => {
                        if suboptimal {
                            *rebuild = true;
                        }
                        let i = index as usize;
                        let t = FrameTarget {
                            image: swapchain.images[i],
                            view: swapchain.views[i],
                            extent: swapchain.extent,
                            final_layout: vk::ImageLayout::PRESENT_SRC_KHR,
                        };
                        (index, t)
                    }
                    Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                        // The semaphore was not signalled; nothing to undo.
                        *rebuild = true;
                        self.stats.skipped += 1;
                        return Ok(FrameStatus::Skipped);
                    }
                    Err(e) => return Err(fail(format!("acquire: {e}"))),
                }
            }
            Target::Offscreen(o) => (
                0,
                FrameTarget { image: o.image, view: o.view, extent: o.extent, final_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL },
            ),
        };

        // Uploads first: a texture whose last rows go up this frame is drawable this frame.
        let copies = self.atlas.take_uploads(self.frames[fi].staging.mapped());
        let (sprites, dropped) = clip_sprites(scene.sprites, MAX_SPRITES);
        self.stats.sprites_dropped += dropped as u64;
        self.instances.clear();
        self.runs.clear();
        for s in sprites {
            if s.shader != ShaderId::NONE && self.pipeline.pipelines_for(s.shader).is_none() {
                self.stats.sprites_no_pass += 1;
                continue;
            }
            match to_instance(&self.atlas, s) {
                Some(i) => {
                    let page = i.page[0] as u32;
                    let n = self.instances.len() as u32;
                    match self.runs.last_mut() {
                        Some(r) if r.page == page && r.blend == s.blend && r.pass == s.shader => r.count += 1,
                        _ => self.runs.push(Run { page, blend: s.blend, pass: s.shader, first: n, count: 1 }),
                    }
                    self.instances.push(i);
                }
                None => self.stats.sprites_waiting += 1,
            }
        }
        if !self.instances.is_empty() {
            let bytes: &[u8] =
                unsafe { std::slice::from_raw_parts(self.instances.as_ptr().cast(), std::mem::size_of_val(&self.instances[..])) };
            self.frames[fi].instances.mapped()[..bytes.len()].copy_from_slice(bytes);
        }

        let cmd = self.frames[fi].cmd;
        unsafe {
            self.ctx.device.reset_fences(&[fence]).map_err(|e| fail(format!("reset fence: {e}")))?;
            self.ctx
                .device
                .reset_command_pool(self.frames[fi].pool, vk::CommandPoolResetFlags::empty())
                .map_err(|e| fail(format!("reset pool: {e}")))?;
        }
        self.record(cmd, &target, scene, &copies)?;

        let cmds = [cmd];
        let wait = [image_available];
        let wait_stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
        let signal;
        let mut submit = vk::SubmitInfo::default().command_buffers(&cmds);
        if let Target::Window { swapchain, .. } = &self.target {
            signal = [swapchain.render_finished[image_index as usize]];
            submit = submit.wait_semaphores(&wait).wait_dst_stage_mask(&wait_stages).signal_semaphores(&signal);
        }
        unsafe { self.ctx.device.queue_submit(self.ctx.queue, &[submit], fence) }.map_err(|e| fail(format!("submit: {e}")))?;

        if let Target::Window { swapchain, rebuild } = &mut self.target {
            let swapchains = [swapchain.raw];
            let indices = [image_index];
            let wait = [swapchain.render_finished[image_index as usize]];
            let present = vk::PresentInfoKHR::default().wait_semaphores(&wait).swapchains(&swapchains).image_indices(&indices);
            match unsafe { swapchain.loader.queue_present(self.ctx.queue, &present) } {
                Ok(false) => {}
                Ok(true) | Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => *rebuild = true,
                Err(e) => return Err(fail(format!("present: {e}"))),
            }
        }
        self.frame = (self.frame + 1) % FRAMES_IN_FLIGHT;
        self.stats.frames += 1;
        Ok(FrameStatus::Rendered)
    }

    /// The headless target's pixels after the last frame, RGBA, row by row from the top. `None` for a window.
    pub fn read_pixels(&mut self) -> Result<Option<Vec<u8>>> {
        let Target::Offscreen(o) = &mut self.target else { return Ok(None) };
        unsafe { self.ctx.device.device_wait_idle() }.map_err(|e| fail(format!("wait idle: {e}")))?;
        if self.stats.frames == 0 {
            return Err(fail("nothing rendered yet"));
        }
        let (image, buffer, extent) = (o.image, o.readback.raw, o.extent);
        submit_once(&self.ctx, |cmd| unsafe {
            let region = vk::BufferImageCopy {
                buffer_offset: 0,
                buffer_row_length: 0,
                buffer_image_height: 0,
                image_subresource: vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                image_offset: vk::Offset3D { x: 0, y: 0, z: 0 },
                image_extent: vk::Extent3D { width: extent.width, height: extent.height, depth: 1 },
            };
            self.ctx.device.cmd_copy_image_to_buffer(cmd, image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, buffer, &[region]);
            let to_host = vk::BufferMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(buffer)
                .offset(0)
                .size(vk::WHOLE_SIZE);
            self.ctx.device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[],
                &[to_host],
                &[],
            );
        })?;
        let Target::Offscreen(o) = &mut self.target else { unreachable!() };
        let n = extent.width as usize * extent.height as usize * 4;
        Ok(Some(o.readback.mapped()[..n].to_vec()))
    }
}

impl Renderer for VulkanRenderer {
    fn resize(&mut self, width: u32, height: u32) {
        if (width, height) == self.size {
            return;
        }
        self.size = (width, height);
        if let Target::Window { rebuild, .. } = &mut self.target {
            if width > 0 && height > 0 {
                *rebuild = true;
            }
        }
    }

    fn render(&mut self, scene: &Scene<'_>) -> std::result::Result<FrameStatus, RenderError> {
        self.render_frame(scene)
    }

    fn stats(&self) -> FrameStats {
        let mut s = self.stats;
        (s.validation_errors, s.validation_warnings) = self.ctx.validation_counts();
        s.textures = self.atlas.entries.len() as u32;
        s.textures_ready = self.atlas.entries.iter().filter(|e| e.ready).count() as u32;
        s.atlas_pages = self.atlas.page_count();
        s.uploaded_bytes = self.atlas.uploaded_bytes;
        s.max_frame_upload = self.atlas.max_frame_upload;
        s
    }

    fn add_texture(&mut self, data: TextureData) -> std::result::Result<TextureId, RenderError> {
        self.atlas.add(&mut self.ctx, data)
    }

    fn texture_ready(&self, id: TextureId) -> bool {
        self.atlas.entries.get(id.0 as usize).is_some_and(|e| e.ready)
    }
}

impl VulkanRenderer {
    /// Textures still waiting for (part of) their upload.
    pub fn pending_uploads(&self) -> usize {
        self.atlas.pending()
    }

    /// The lighting blur on the GPU (`trs_world::light::LightMap::blur_with`): two passes over `colors` with the
    /// per-cell `decay`, waiting for the result.
    pub fn blur_light(&mut self, colors: &mut [[f32; 3]], decay: &[[f32; 3]], width: usize, height: usize, pad: usize) -> Result<()> {
        if self.light.is_none() {
            self.light = Some(light::LightBlur::new(&self.ctx)?);
        }
        let l = self.light.as_mut().unwrap();
        l.blur(&mut self.ctx, colors, decay, width, height, pad)
    }

    /// A texture's size without padding.
    pub fn texture_size(&self, id: TextureId) -> Option<(u32, u32)> {
        self.atlas.entries.get(id.0 as usize).map(|e| (e.w, e.h))
    }
}

impl Drop for VulkanRenderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.ctx.device.device_wait_idle();
        }
        let ctx = &mut self.ctx;
        for f in &mut self.frames {
            f.destroy(ctx);
        }
        self.pipeline.destroy(ctx);
        if let Some(mut l) = self.light.take() {
            l.destroy(ctx);
        }
        self.atlas.destroy(ctx);
        self.quad.destroy(ctx);
        match &mut self.target {
            Target::Window { swapchain, .. } => swapchain.destroy(ctx),
            Target::Offscreen(o) => o.destroy(ctx),
        }
        // `ctx` drops after this: allocator, device, surface, messenger, instance.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_layout() {
        // The layout the vertex shader reads: dst at 0, src at 16, the four corner colours at 32..96, page at 96,
        // the transform at 112, the pass parameters at 128.
        assert_eq!(std::mem::size_of::<Instance>(), 144);
        let i = Instance {
            dst: [1.0, 2.0, 3.0, 4.0],
            src: [5.0, 6.0, 7.0, 8.0],
            colors: [[9.0; 4], [10.0; 4], [11.0; 4], [12.0; 4]],
            page: [3.0, 0.0, 0.0, 0.0],
            xform: [13.0, 14.0, 15.0, 16.0],
            params: [17.0, 18.0, 19.0, 20.0],
        };
        let floats: [f32; 36] = unsafe { std::mem::transmute(i) };
        assert_eq!(&floats[..8], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        assert_eq!((floats[8], floats[12], floats[16], floats[20], floats[24]), (9.0, 10.0, 11.0, 12.0, 3.0));
        assert_eq!(&floats[28..32], &[13.0, 14.0, 15.0, 16.0]);
        assert_eq!(&floats[32..], &[17.0, 18.0, 19.0, 20.0]);
    }

    #[test]
    fn clip_counts_what_does_not_fit() {
        let sprites = vec![Sprite::solid(0.0, 0.0, 1.0, 1.0, [1.0; 4]); 10];
        let (kept, dropped) = clip_sprites(&sprites, 4);
        assert_eq!((kept.len(), dropped), (4, 6));
        let (kept, dropped) = clip_sprites(&sprites, 64);
        assert_eq!((kept.len(), dropped), (10, 0));
    }
}
