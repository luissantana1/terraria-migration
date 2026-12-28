//! Plan 69, 7g4 s2: the misc passes (`MiscShaderData`: the 16 `PixelShader` passes of the 22 registrations) on the device.
//!
//! A misc draw is one indexed triangle list (`trs_render::MiscDraw`): `MiscVertex` vertices (XNA's `VertexPositionColorTexture`
//! widened to both families: a strip's Vector2 position and Vector3 texcoord, SpriteBatch's Vector3 position and Vector2
//! texcoord), 16-bit indices, one parameter block of 24 float4s (c0-c15, the columns of `MatrixTransform` as c16-c19, the sampler
//! flags and the atlas rectangle of an atlas-sourced sampler 0) and up to three images. The sprite path (instances, dye blocks)
//! is not touched: a scene with no misc draws never creates any of this (the resources are made on the first misc draw or the
//! first misc image).
//!
//! Layout: set 0 the atlas page (only a pass whose sampler 0 is the draw's own texture reads it), set 1 the frame's block buffer,
//! the three images and the four samplers; push constants (vertex and fragment): the drawable size and the block index.
//! The vertex stage is chosen by the pass (`VERTEX_STAGE`): the sprite stage (no vertex shader of the pass), the strip stage
//! (`vs_a`: oPos = position x MatrixTransform, texcoord Vector3) or the sprite-vertex stage with its own matrix (`vs_b`: texcoord
//! Vector2, t1 = the position). Pipelines: pass x blend x cull = 64, made on first use.

use ash::vk;
use gpu_allocator::MemoryLocation;
use trs_render::{Blend, MiscCull, MiscDraw, MiscImageId, MiscS0, MiscSampler, MiscVertex, ShaderId};

use crate::dye::{upload_image, GpuImage};
use crate::misc_stages::VERTEX_STAGE;
use crate::{blend_factors, blend_index, fail, shader_module, Buffer, Context, Result, BLEND_MODES, BLEND_ORDER};

include!(concat!(env!("OUT_DIR"), "/misc_pass_code.rs"));

pub const MAX_MISC_VERTICES: usize = 65536;
pub const MAX_MISC_INDICES: usize = 196608;
pub const MAX_MISC_BLOCKS: usize = 1024;
pub const MAX_MISC_IMAGES: usize = 32;
/// Descriptor sets per frame: one per distinct image triple of the frame's draws.
const MAX_SETS: u32 = 128;
/// float4s of one draw's block (`tools/gen-misc-glsl.py` BLOCK_VEC4).
pub(crate) const BLOCK_VEC4: usize = 24;
const BLOCK_BYTES: usize = BLOCK_VEC4 * 16;
const VERTEX_BYTES: usize = std::mem::size_of::<MiscVertex>();

/// What `record` needs of one prepared draw.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Prepared {
    pub(crate) pass: usize,
    pub(crate) blend: Blend,
    pub(crate) cull: MiscCull,
    /// The atlas page of sampler 0 when it is the draw's own texture (0 otherwise).
    pub(crate) page: u32,
    pub(crate) set: vk::DescriptorSet,
    pub(crate) block: u32,
    pub(crate) first_index: u32,
    pub(crate) index_count: u32,
    pub(crate) vertex_offset: i32,
    /// The scene position: drawn after this many sprites.
    pub(crate) after_sprites: usize,
}

/// Images the client makes anew every frame are `MiscImageId(FIRST_STREAM + k)`; only the screen draws read them.
const FIRST_STREAM: u16 = 0xFF00;

/// Such an image: one copy for each frame in flight, so that none is written while it is read.
struct Stream {
    size: (u32, u32),
    alpha_only: bool,
    data: Vec<u8>,
    /// Counts the contents set; what each copy holds.
    version: u64,
    copies: Vec<(GpuImage, Buffer, u64)>,
}

struct MiscFrame {
    vertices: Buffer,
    indices: Buffer,
    blocks: Buffer,
    pool: vk::DescriptorPool,
}

pub(crate) struct MiscGpu {
    set_layout: vk::DescriptorSetLayout,
    pub(crate) layout: vk::PipelineLayout,
    samplers: [vk::Sampler; 4],
    /// Slot 0 is the 1x1 white stand-in; slot k + 1 is the image `MiscImageId(k)`.
    stand_in: GpuImage,
    images: Vec<GpuImage>,
    /// `[pass][blend][cull]`.
    pipelines: Vec<[[vk::Pipeline; 3]; BLEND_MODES]>,
    frames: Vec<MiscFrame>,
    streams: Vec<Stream>,
    /// The fragment stages of `Renderer::add_shader`, after vanilla's passes.
    own: Vec<Vec<u8>>,
    format: vk::Format,
}

impl Stream {
    /// The device is idle.
    fn destroy(self, ctx: &mut Context) {
        for (mut image, mut staging, _) in self.copies {
            image.destroy(ctx);
            staging.destroy(ctx);
        }
    }
}

/// The cull's index in a pass's pipelines: `None`, `CounterClockwise`, `Clockwise`.
fn cull_index(c: MiscCull) -> usize {
    match c {
        MiscCull::None => 0,
        MiscCull::CounterClockwise => 1,
        MiscCull::Clockwise => 2,
    }
}

fn sampler_index(s: MiscSampler) -> f32 {
    match s {
        MiscSampler::LinearWrap => 0.0,
        MiscSampler::LinearClamp => 1.0,
        MiscSampler::PointWrap => 2.0,
        MiscSampler::PointClamp => 3.0,
    }
}

impl MiscGpu {
    pub(crate) fn new(ctx: &mut Context, format: vk::Format, atlas_layout: vk::DescriptorSetLayout, frames: usize) -> Result<Self> {
        let both = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT;
        let frag = vk::ShaderStageFlags::FRAGMENT;
        let mut bindings = vec![vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(both)];
        for b in 1..=3 {
            bindings.push(vk::DescriptorSetLayoutBinding::default().binding(b).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(frag));
        }
        for b in 4..=7 {
            bindings.push(vk::DescriptorSetLayoutBinding::default().binding(b).descriptor_type(vk::DescriptorType::SAMPLER).descriptor_count(1).stage_flags(frag));
        }
        let set_layout = unsafe { ctx.device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None) }
            .map_err(|e| fail(format!("misc set layout: {e}")))?;
        let push = [vk::PushConstantRange { stage_flags: both, offset: 0, size: 16 }];
        let set_layouts = [atlas_layout, set_layout];
        let layout = match unsafe { ctx.device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts).push_constant_ranges(&push), None) } {
            Ok(l) => l,
            Err(e) => {
                unsafe { ctx.device.destroy_descriptor_set_layout(set_layout, None) };
                return Err(fail(format!("misc pipeline layout: {e}")));
            }
        };
        let mut this = Self {
            set_layout,
            layout,
            samplers: [vk::Sampler::null(); 4],
            stand_in: GpuImage { image: vk::Image::null(), view: vk::ImageView::null(), alloc: None },
            images: Vec::new(),
            pipelines: Vec::new(),
            frames: Vec::new(),
            streams: Vec::new(),
            own: Vec::new(),
            format,
        };
        let made: Result<()> = (|| {
            // LinearWrap, LinearClamp, PointWrap, PointClamp (`sampler_index`).
            for (i, (filter, address)) in [
                (vk::Filter::LINEAR, vk::SamplerAddressMode::REPEAT),
                (vk::Filter::LINEAR, vk::SamplerAddressMode::CLAMP_TO_EDGE),
                (vk::Filter::NEAREST, vk::SamplerAddressMode::REPEAT),
                (vk::Filter::NEAREST, vk::SamplerAddressMode::CLAMP_TO_EDGE),
            ]
            .into_iter()
            .enumerate()
            {
                let mipmap = if filter == vk::Filter::LINEAR { vk::SamplerMipmapMode::LINEAR } else { vk::SamplerMipmapMode::NEAREST };
                this.samplers[i] = unsafe {
                    ctx.device.create_sampler(
                        &vk::SamplerCreateInfo::default()
                            .mag_filter(filter)
                            .min_filter(filter)
                            .mipmap_mode(mipmap)
                            .address_mode_u(address)
                            .address_mode_v(address)
                            .address_mode_w(address),
                        None,
                    )
                }
                .map_err(|e| fail(format!("misc sampler: {e}")))?;
            }
            this.stand_in = upload_image(ctx, 1, 1, &[255, 255, 255, 255])?;
            this.build_pipelines(ctx)?;
            for i in 0..frames {
                let vertices = Buffer::new(ctx, (MAX_MISC_VERTICES * VERTEX_BYTES) as u64, vk::BufferUsageFlags::VERTEX_BUFFER, MemoryLocation::CpuToGpu, &format!("misc vertices {i}"))?;
                this.frames.push(MiscFrame { vertices, indices: Buffer { raw: vk::Buffer::null(), alloc: None }, blocks: Buffer { raw: vk::Buffer::null(), alloc: None }, pool: vk::DescriptorPool::null() });
                let f = this.frames.last_mut().unwrap();
                f.indices = Buffer::new(ctx, (MAX_MISC_INDICES * 2) as u64, vk::BufferUsageFlags::INDEX_BUFFER, MemoryLocation::CpuToGpu, &format!("misc indices {i}"))?;
                f.blocks = Buffer::new(ctx, (MAX_MISC_BLOCKS * BLOCK_BYTES) as u64, vk::BufferUsageFlags::STORAGE_BUFFER, MemoryLocation::CpuToGpu, &format!("misc blocks {i}"))?;
                let sizes = [
                    vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: MAX_SETS },
                    vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: MAX_SETS * 3 },
                    vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: MAX_SETS * 4 },
                ];
                f.pool = unsafe { ctx.device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(MAX_SETS).pool_sizes(&sizes), None) }
                    .map_err(|e| fail(format!("misc pool: {e}")))?;
            }
            Ok(())
        })();
        match made {
            Ok(()) => Ok(this),
            Err(e) => {
                this.destroy(ctx);
                Err(e)
            }
        }
    }

    /// The pipelines of every pass, blend and cull (all or nothing).
    fn build_pipelines(&mut self, ctx: &Context) -> Result<()> {
        let vs = [shader_module(ctx, MISC_VS_SPRITE)?, shader_module(ctx, MISC_VS_A)?, shader_module(ctx, MISC_VS_B)?];
        let mut result = Ok(());
        let mut made: Vec<[[vk::Pipeline; 3]; BLEND_MODES]> = Vec::new();
        'passes: for (pass, code) in MISC_PASS_CODE.iter().copied().chain(self.own.iter().map(|c| &c[..])).enumerate() {
            let frag = match shader_module(ctx, code) {
                Ok(f) => f,
                Err(e) => {
                    result = Err(e);
                    break;
                }
            };
            let vert = vs[VERTEX_STAGE.get(pass).map_or(0, |v| *v as usize)];
            let mut set = [[vk::Pipeline::null(); 3]; BLEND_MODES];
            for (b, blend) in BLEND_ORDER.into_iter().enumerate() {
                for (c, cull) in [MiscCull::None, MiscCull::CounterClockwise, MiscCull::Clockwise].into_iter().enumerate() {
                    match Self::build(ctx, self.layout, vert, frag, self.format, blend, cull) {
                        Ok(p) => set[b][c] = p,
                        Err(e) => {
                            unsafe {
                                for p in set.iter().flatten().filter(|p| **p != vk::Pipeline::null()) {
                                    ctx.device.destroy_pipeline(*p, None);
                                }
                                ctx.device.destroy_shader_module(frag, None);
                            }
                            result = Err(e);
                            break 'passes;
                        }
                    }
                }
            }
            unsafe { ctx.device.destroy_shader_module(frag, None) };
            made.push(set);
        }
        unsafe {
            for m in vs {
                ctx.device.destroy_shader_module(m, None);
            }
        }
        match result {
            Ok(()) => {
                self.pipelines = made;
                Ok(())
            }
            Err(e) => {
                unsafe {
                    for p in made.iter().flatten().flatten() {
                        ctx.device.destroy_pipeline(*p, None);
                    }
                }
                Err(e)
            }
        }
    }

    /// One more pass; the device is idle. A broken one changes nothing.
    pub(crate) fn add_shader(&mut self, ctx: &Context, code: &[u8]) -> Result<u16> {
        self.own.push(code.to_vec());
        let old = std::mem::take(&mut self.pipelines);
        if let Err(e) = self.build_pipelines(ctx) {
            self.own.pop();
            self.pipelines = old;
            return Err(e);
        }
        old.iter().flatten().flatten().for_each(|p| unsafe { ctx.device.destroy_pipeline(*p, None) });
        Ok(self.own.len() as u16 - 1)
    }

    fn build(ctx: &Context, layout: vk::PipelineLayout, vert: vk::ShaderModule, frag: vk::ShaderModule, format: vk::Format, blend: Blend, cull: MiscCull) -> Result<vk::Pipeline> {
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vert).name(c"main"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(frag).name(c"main"),
        ];
        let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: VERTEX_BYTES as u32, input_rate: vk::VertexInputRate::VERTEX }];
        // MiscVertex: position (3 floats), colour (4 unorm bytes), texcoord (3 floats): XNA's Position, Color, TextureCoordinate0.
        let attributes = [
            vk::VertexInputAttributeDescription { location: 0, binding: 0, format: vk::Format::R32G32B32_SFLOAT, offset: 0 },
            vk::VertexInputAttributeDescription { location: 1, binding: 0, format: vk::Format::R8G8B8A8_UNORM, offset: 12 },
            vk::VertexInputAttributeDescription { location: 2, binding: 0, format: vk::Format::R32G32B32_SFLOAT, offset: 16 },
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(&bindings).vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        // D3D's front face is clockwise on screen; Vulkan's `CLOCKWISE` is the same on a y-down framebuffer (the vertex stages put
        // screen y down in the framebuffer), so `CullCounterClockwise` (back faces culled) is `BACK` with `CLOCKWISE` front.
        let (mode, front) = match cull {
            MiscCull::None => (vk::CullModeFlags::NONE, vk::FrontFace::COUNTER_CLOCKWISE),
            MiscCull::CounterClockwise => (vk::CullModeFlags::BACK, vk::FrontFace::CLOCKWISE),
            MiscCull::Clockwise => (vk::CullModeFlags::BACK, vk::FrontFace::COUNTER_CLOCKWISE),
        };
        let raster = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).cull_mode(mode).front_face(front).line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let (src_factor, dst_factor, op) = blend_factors(blend);
        let blend_attachment = [vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(src_factor)
            .dst_color_blend_factor(dst_factor)
            .color_blend_op(op)
            .src_alpha_blend_factor(src_factor)
            .dst_alpha_blend_factor(dst_factor)
            .alpha_blend_op(op)
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend_state = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachment);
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
            .color_blend_state(&blend_state)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);
        let pipelines = unsafe { ctx.device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) }
            .map_err(|(_, e)| fail(format!("misc pipeline: {e}")))?;
        Ok(pipelines[0])
    }

    /// The pipelines again for a new target format (a swapchain rebuilt with another format); the device is idle.
    pub(crate) fn rebuild(&mut self, ctx: &Context, format: vk::Format) -> Result<()> {
        if format == self.format {
            return Ok(());
        }
        let old = std::mem::take(&mut self.pipelines);
        let old_format = self.format;
        self.format = format;
        match self.build_pipelines(ctx) {
            Ok(()) => {
                unsafe {
                    for p in old.iter().flatten().flatten() {
                        ctx.device.destroy_pipeline(*p, None);
                    }
                }
                Ok(())
            }
            Err(e) => {
                self.pipelines = old;
                self.format = old_format;
                Err(e)
            }
        }
    }

    /// Adds an image (plan 69, 7g4 s2) and returns its id.
    pub(crate) fn add_image(&mut self, ctx: &mut Context, w: u32, h: u32, rgba: &[u8]) -> Result<MiscImageId> {
        if self.images.len() >= MAX_MISC_IMAGES {
            return Err(fail(format!("the misc images are full ({MAX_MISC_IMAGES})")));
        }
        if rgba.len() != (w as usize) * (h as usize) * 4 || w == 0 || h == 0 {
            return Err(fail(format!("a misc image of {w}x{h} with {} bytes", rgba.len())));
        }
        let g = upload_image(ctx, w, h, rgba)?;
        self.images.push(g);
        Ok(MiscImageId((self.images.len() - 1) as u16))
    }

    pub(crate) fn has_image(&self, id: MiscImageId) -> bool {
        (id.0 as usize) < self.images.len()
    }

    pub(crate) fn pipeline(&self, p: &Prepared) -> vk::Pipeline {
        self.pipelines[p.pass][blend_index(p.blend)][cull_index(p.cull)]
    }

    /// Sets the contents of stream `k`, of four bytes a pixel or of one (its alpha). A new size makes it anew.
    pub(crate) fn set_stream(&mut self, ctx: &mut Context, k: usize, (w, h): (u32, u32), alpha_only: bool, data: &[u8]) -> Result<MiscImageId> {
        if data.len() != (w * h) as usize * if alpha_only { 1 } else { 4 } || w == 0 || h == 0 || k > self.streams.len() {
            return Err(fail(format!("stream image {k} of {w}x{h} with {} bytes", data.len())));
        }
        if self.streams.get(k).is_some_and(|s| s.size != (w, h) || s.alpha_only != alpha_only) {
            unsafe { ctx.device.device_wait_idle() }.map_err(|e| fail(format!("wait idle: {e}")))?;
            self.streams.drain(k..).for_each(|s| s.destroy(ctx));
        }
        if k == self.streams.len() {
            let mut s = Stream { size: (w, h), alpha_only, data: Vec::new(), version: 0, copies: Vec::new() };
            for _ in 0..self.frames.len() {
                let mut image = crate::dye::make_image(ctx, w, h, alpha_only)?;
                match Buffer::new(ctx, data.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, "stream image staging") {
                    Ok(b) => s.copies.push((image, b, 0)),
                    Err(e) => {
                        image.destroy(ctx);
                        s.destroy(ctx);
                        return Err(e);
                    }
                }
            }
            self.streams.push(s);
        }
        let s = &mut self.streams[k];
        s.data.clear();
        s.data.extend_from_slice(data);
        s.version += 1;
        Ok(MiscImageId(FIRST_STREAM + k as u16))
    }

    /// Copies the streams' new contents into the copies of `frame`, whose earlier use has ended.
    pub(crate) fn record_streams(&mut self, ctx: &Context, cmd: vk::CommandBuffer, frame: usize) {
        for s in &mut self.streams {
            let (image, staging, holds) = &mut s.copies[frame];
            if *holds == s.version {
                continue;
            }
            *holds = s.version;
            staging.mapped()[..s.data.len()].copy_from_slice(&s.data);
            let barrier = |from, to, src, dst| {
                vk::ImageMemoryBarrier::default()
                    .src_access_mask(src)
                    .dst_access_mask(dst)
                    .old_layout(from)
                    .new_layout(to)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image.image)
                    .subresource_range(crate::color_range())
            };
            use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as P};
            let region = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                .image_extent(vk::Extent3D { width: s.size.0, height: s.size.1, depth: 1 });
            unsafe {
                let before = barrier(L::UNDEFINED, L::TRANSFER_DST_OPTIMAL, A::empty(), A::TRANSFER_WRITE);
                ctx.device.cmd_pipeline_barrier(cmd, P::TOP_OF_PIPE, P::TRANSFER, vk::DependencyFlags::empty(), &[], &[], &[before]);
                ctx.device.cmd_copy_buffer_to_image(cmd, staging.raw, image.image, L::TRANSFER_DST_OPTIMAL, &[region]);
                let after = barrier(L::TRANSFER_DST_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL, A::TRANSFER_WRITE, A::SHADER_READ);
                ctx.device.cmd_pipeline_barrier(cmd, P::TRANSFER, P::FRAGMENT_SHADER, vk::DependencyFlags::empty(), &[], &[], &[after]);
            }
        }
    }

    /// The view of a held image (`None` for an unknown id), of a stream the copy of `frame`.
    pub(crate) fn view_of(&self, id: MiscImageId, frame: usize) -> Option<vk::ImageView> {
        if id.0 >= FIRST_STREAM {
            return self.streams.get((id.0 - FIRST_STREAM) as usize).map(|s| s.copies[frame].0.view);
        }
        self.images.get(id.0 as usize).map(|g| g.view)
    }

    fn view(&self, id: Option<MiscImageId>) -> vk::ImageView {
        match id {
            Some(i) => self.images[i.0 as usize].view,
            None => self.stand_in.view,
        }
    }

    /// Fills frame `frame`'s buffers from `draws` and returns the drawable ones. `atlas_of(texture)` is the texture's
    /// (page, x, y, w, h) in the atlas when it is ready. A draw is skipped (counted in the second value) when its pass is not a
    /// misc pass, an image is unknown, its texture is not ready, or a capacity is exceeded.
    pub(crate) fn prepare(
        &mut self,
        ctx: &Context,
        frame: usize,
        draws: &[MiscDraw<'_>],
        page_px: f32,
        atlas_of: &dyn Fn(trs_render::TextureId) -> Option<(u32, u32, u32, u32, u32)>,
        flip: bool,
    ) -> (Vec<Prepared>, u64) {
        let mut out = Vec::new();
        let mut skipped = 0u64;
        let mut nv = 0usize;
        let mut ni = 0usize;
        let mut blocks: Vec<[[f32; 4]; BLOCK_VEC4]> = Vec::new();
        let mut sets: Vec<((Option<MiscImageId>, Option<MiscImageId>, Option<MiscImageId>), vk::DescriptorSet)> = Vec::new();
        unsafe {
            let _ = ctx.device.reset_descriptor_pool(self.frames[frame].pool, vk::DescriptorPoolResetFlags::empty());
        }
        let blocks_raw = self.frames[frame].blocks.raw;
        for d in draws {
            let pass = if d.pass.is_own() { MISC_PASS_CODE.len() + (d.pass.0 - ShaderId::own(0).0) as usize } else { (d.pass.0 as usize).wrapping_sub(ShaderId::misc(0).0 as usize) };
            let ok_images = [d.s1, d.s2].into_iter().flatten().all(|i| self.has_image(i)) && !matches!(d.s0, MiscS0::Image(i) if !self.has_image(i));
            if !(d.pass.is_misc() || d.pass.is_own()) || pass >= self.pipelines.len() || !ok_images || d.indices.is_empty() || d.vertices.is_empty() {
                skipped += 1;
                continue;
            }
            if d.indices.iter().any(|i| *i as usize >= d.vertices.len()) {
                skipped += 1;
                continue;
            }
            if nv + d.vertices.len() > MAX_MISC_VERTICES || ni + d.indices.len() > MAX_MISC_INDICES || blocks.len() >= MAX_MISC_BLOCKS {
                skipped += 1;
                continue;
            }
            let mut block = [[0f32; 4]; BLOCK_VEC4];
            block[..16].copy_from_slice(&d.registers);
            block[16..20].copy_from_slice(&d.matrix);
            block[20][0] = sampler_index(d.sampler);
            let (mut page, mut image0) = (0u32, None);
            match d.s0 {
                MiscS0::Texture(t) => {
                    let Some((pg, x, y, w, h)) = atlas_of(t) else {
                        skipped += 1;
                        continue;
                    };
                    page = pg;
                    block[20][1] = 1.0;
                    // The whole texture: origin and size in page uv, and the first and last texel centres to clamp to (the
                    // sprite path's rule: a coordinate outside the texture reads its edge texel, never a neighbour's).
                    let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
                    block[21] = [x / page_px, y / page_px, w / page_px, h / page_px];
                    block[22] = [(x + 0.5) / page_px, (y + 0.5) / page_px, (x + w - 0.5) / page_px, (y + h - 0.5) / page_px];
                }
                MiscS0::Image(i) => image0 = Some(i),
                MiscS0::White => {}
            }
            let key = (image0, d.s1, d.s2);
            let set = match sets.iter().find(|(k, _)| *k == key) {
                Some((_, s)) => *s,
                None => {
                    if sets.len() as u32 >= MAX_SETS {
                        skipped += 1;
                        continue;
                    }
                    let layouts = [self.set_layout];
                    let Ok(allocated) = (unsafe { ctx.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.frames[frame].pool).set_layouts(&layouts)) }) else {
                        skipped += 1;
                        continue;
                    };
                    let set = allocated[0];
                    let buffer_info = [vk::DescriptorBufferInfo::default().buffer(blocks_raw).offset(0).range(vk::WHOLE_SIZE)];
                    let image_infos: Vec<[vk::DescriptorImageInfo; 1]> = [image0, d.s1, d.s2]
                        .into_iter()
                        .map(|i| [vk::DescriptorImageInfo::default().image_view(self.view(i)).image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)])
                        .collect();
                    let sampler_infos: Vec<[vk::DescriptorImageInfo; 1]> = self.samplers.iter().map(|s| [vk::DescriptorImageInfo::default().sampler(*s)]).collect();
                    let mut writes = vec![vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&buffer_info)];
                    for (k, info) in image_infos.iter().enumerate() {
                        writes.push(vk::WriteDescriptorSet::default().dst_set(set).dst_binding(1 + k as u32).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(info));
                    }
                    for (k, info) in sampler_infos.iter().enumerate() {
                        writes.push(vk::WriteDescriptorSet::default().dst_set(set).dst_binding(4 + k as u32).descriptor_type(vk::DescriptorType::SAMPLER).image_info(info));
                    }
                    unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
                    sets.push((key, set));
                    set
                }
            };
            let f = &mut self.frames[frame];
            let vbytes: &[u8] = unsafe { std::slice::from_raw_parts(d.vertices.as_ptr().cast(), std::mem::size_of_val(d.vertices)) };
            f.vertices.mapped()[nv * VERTEX_BYTES..nv * VERTEX_BYTES + vbytes.len()].copy_from_slice(vbytes);
            let ibytes: &[u8] = unsafe { std::slice::from_raw_parts(d.indices.as_ptr().cast(), std::mem::size_of_val(d.indices)) };
            f.indices.mapped()[ni * 2..ni * 2 + ibytes.len()].copy_from_slice(ibytes);
            out.push(Prepared {
                pass,
                blend: d.blend,
                // The flipped view (L3 part E) culls the other way: Main.Rasterizer is CullClockwise while gravDir is not 1.
                cull: if flip && d.cull == MiscCull::CounterClockwise { MiscCull::Clockwise } else { d.cull },
                page,
                set,
                block: blocks.len() as u32,
                first_index: ni as u32,
                index_count: d.indices.len() as u32,
                vertex_offset: nv as i32,
                after_sprites: d.after_sprites,
            });
            blocks.push(block);
            nv += d.vertices.len();
            ni += d.indices.len();
        }
        if !blocks.is_empty() {
            let bytes: &[u8] = unsafe { std::slice::from_raw_parts(blocks.as_ptr().cast(), std::mem::size_of_val(&blocks[..])) };
            self.frames[frame].blocks.mapped()[..bytes.len()].copy_from_slice(bytes);
        }
        (out, skipped)
    }

    pub(crate) fn vertex_buffer(&self, frame: usize) -> vk::Buffer {
        self.frames[frame].vertices.raw
    }

    pub(crate) fn index_buffer(&self, frame: usize) -> vk::Buffer {
        self.frames[frame].indices.raw
    }

    /// The device is idle.
    pub(crate) fn destroy(&mut self, ctx: &mut Context) {
        for f in &mut self.frames {
            f.vertices.destroy(ctx);
            f.indices.destroy(ctx);
            f.blocks.destroy(ctx);
            unsafe {
                if f.pool != vk::DescriptorPool::null() {
                    ctx.device.destroy_descriptor_pool(f.pool, None);
                }
            }
            f.pool = vk::DescriptorPool::null();
        }
        self.frames.clear();
        unsafe {
            for p in self.pipelines.iter().flatten().flatten() {
                ctx.device.destroy_pipeline(*p, None);
            }
            for s in self.samplers {
                if s != vk::Sampler::null() {
                    ctx.device.destroy_sampler(s, None);
                }
            }
            if self.layout != vk::PipelineLayout::null() {
                ctx.device.destroy_pipeline_layout(self.layout, None);
            }
            if self.set_layout != vk::DescriptorSetLayout::null() {
                ctx.device.destroy_descriptor_set_layout(self.set_layout, None);
            }
        }
        self.pipelines.clear();
        self.samplers = [vk::Sampler::null(); 4];
        self.layout = vk::PipelineLayout::null();
        self.set_layout = vk::DescriptorSetLayout::null();
        self.streams.drain(..).for_each(|s| s.destroy(ctx));
        self.stand_in.destroy(ctx);
        for g in &mut self.images {
            g.destroy(ctx);
        }
        self.images.clear();
    }
}
