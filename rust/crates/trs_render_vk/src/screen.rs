//! Plan 69, 7g5 s4: the screen filters (vanilla's `ScreenShaderData` passes over the captured frame) on the device.
//!
//! The frame path. A scene with no screen draws is recorded as before, in one dynamic-rendering pass straight into the target,
//! and none of this exists (the resources are made on the first screen draw). A scene with screen draws is recorded in two parts:
//! the sprites and misc draws go into a capture image (`images[0]`, sampled afterwards), the pass ends, and then each screen draw
//! is one full-screen triangle pass that samples the image the pass before it wrote (`images[k % 2]`: the capture for the first)
//! and writes the other one, the last writing the real target. The capture images have the target's format and size.
//!
//! The destination of each full-screen pass is cleared to the scene's clear colour before the draw and the draw is blended onto it
//! with the draw's blend state (the pipelines are pass x blend, made on the first screen draw). The pass reads the captured frame
//! as sampler 0 (`scene`), `UseImage1`-`UseImage3` as samplers 1-3 (the misc images; the 1x1 white stand-in for `None`) and its
//! constant registers `c0`-`c15` from a per-frame uniform block (256 bytes per draw, dynamic offset). The vertex stage is the
//! full-screen triangle (`shaders/screen/fullscreen.vert`); texcoord t0 is 0..1 over the target, top left origin.

use ash::vk;
use gpu_allocator::vulkan::{AllocationCreateDesc, AllocationScheme};
use gpu_allocator::MemoryLocation;
use trs_render::{Blend, MiscImageId, MiscSampler, ScreenDraw};

use crate::dye::{upload_image, GpuImage};
use crate::{blend_factors, blend_index, color_view, fail, shader_module, Buffer, Context, Result, BLEND_MODES, BLEND_ORDER};

include!(concat!(env!("OUT_DIR"), "/screen_pass_code.rs"));

/// Screen draws per frame (the filter limit of vanilla's `FilterManager` is 16).
pub const MAX_SCREEN_DRAWS: usize = 32;
/// One draw's uniform block: c0-c15 (256 bytes) and the tint (the sprite colour v0: 16 bytes), padded to the offset alignment every device allows.
const BLOCK_BYTES: usize = 512;
const BLOCK_USED: usize = 272;

/// One validated screen draw, ready to record.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PreparedScreen {
    pub(crate) slot: usize,
    pub(crate) blend: Blend,
    pub(crate) set: vk::DescriptorSet,
    pub(crate) offset: u32,
}

struct ScreenFrame {
    blocks: Buffer,
    pool: vk::DescriptorPool,
}

pub(crate) struct ScreenGpu {
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    /// LinearWrap, LinearClamp, PointWrap, PointClamp (`sampler_index`).
    samplers: [vk::Sampler; 4],
    stand_in: GpuImage,
    /// `[slot][blend]`, slot = the index in `SCREEN_PASS_CODE`.
    pipelines: Vec<[vk::Pipeline; BLEND_MODES]>,
    frames: Vec<ScreenFrame>,
    /// The fragment stages of `Renderer::add_shader`, after vanilla's passes.
    own: Vec<Vec<u8>>,
    format: vk::Format,
    /// The two capture images and their size, made for the target's size on demand.
    capture: Option<([GpuImage; 2], vk::Extent2D)>,
}

fn sampler_slot(s: MiscSampler) -> usize {
    match s {
        MiscSampler::LinearWrap => 0,
        MiscSampler::LinearClamp => 1,
        MiscSampler::PointWrap => 2,
        MiscSampler::PointClamp => 3,
    }
}

/// The slot of a vanilla pass index in `SCREEN_PASS_CODE`.
pub(crate) fn slot_of(pass: u32) -> Option<usize> {
    SCREEN_PASS_CODE.iter().position(|(i, _)| *i == pass)
}

impl ScreenGpu {
    pub(crate) fn new(ctx: &mut Context, format: vk::Format, frames: usize) -> Result<Self> {
        let frag = vk::ShaderStageFlags::FRAGMENT;
        let mut bindings = Vec::new();
        for b in 0..4 {
            bindings.push(vk::DescriptorSetLayoutBinding::default().binding(b).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(frag));
        }
        for b in 4..6 {
            bindings.push(vk::DescriptorSetLayoutBinding::default().binding(b).descriptor_type(vk::DescriptorType::SAMPLER).descriptor_count(1).stage_flags(frag));
        }
        bindings.push(vk::DescriptorSetLayoutBinding::default().binding(6).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC).descriptor_count(1).stage_flags(frag));
        let set_layout = unsafe { ctx.device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None) }
            .map_err(|e| fail(format!("screen set layout: {e}")))?;
        let set_layouts = [set_layout];
        let layout = match unsafe { ctx.device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts), None) } {
            Ok(l) => l,
            Err(e) => {
                unsafe { ctx.device.destroy_descriptor_set_layout(set_layout, None) };
                return Err(fail(format!("screen pipeline layout: {e}")));
            }
        };
        let mut this = Self {
            set_layout,
            layout,
            samplers: [vk::Sampler::null(); 4],
            stand_in: GpuImage { image: vk::Image::null(), view: vk::ImageView::null(), alloc: None },
            pipelines: Vec::new(),
            frames: Vec::new(),
            own: Vec::new(),
            format,
            capture: None,
        };
        let made: Result<()> = (|| {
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
                        &vk::SamplerCreateInfo::default().mag_filter(filter).min_filter(filter).mipmap_mode(mipmap).address_mode_u(address).address_mode_v(address).address_mode_w(address),
                        None,
                    )
                }
                .map_err(|e| fail(format!("screen sampler: {e}")))?;
            }
            this.stand_in = upload_image(ctx, 1, 1, &[255, 255, 255, 255])?;
            this.build_pipelines(ctx)?;
            for i in 0..frames {
                let blocks = Buffer::new(ctx, (MAX_SCREEN_DRAWS * BLOCK_BYTES) as u64, vk::BufferUsageFlags::UNIFORM_BUFFER, MemoryLocation::CpuToGpu, &format!("screen blocks {i}"))?;
                let sets = MAX_SCREEN_DRAWS as u32;
                let sizes = [
                    vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: sets * 4 },
                    vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: sets * 2 },
                    vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC, descriptor_count: sets },
                ];
                let pool = unsafe { ctx.device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(sets).pool_sizes(&sizes), None) }
                    .map_err(|e| fail(format!("screen pool: {e}")));
                this.frames.push(ScreenFrame { blocks, pool: pool.as_ref().map_or(vk::DescriptorPool::null(), |p| *p) });
                pool?;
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

    fn build_pipelines(&mut self, ctx: &Context) -> Result<()> {
        let vert = shader_module(ctx, SCREEN_VS_FULLSCREEN)?;
        let mut made: Vec<[vk::Pipeline; BLEND_MODES]> = Vec::new();
        let mut result = Ok(());
        'passes: for code in SCREEN_PASS_CODE.iter().map(|c| c.1).chain(self.own.iter().map(|c| &c[..])) {
            let frag = match shader_module(ctx, code) {
                Ok(f) => f,
                Err(e) => {
                    result = Err(e);
                    break;
                }
            };
            let mut set = [vk::Pipeline::null(); BLEND_MODES];
            for (b, blend) in BLEND_ORDER.into_iter().enumerate() {
                match Self::build(ctx, self.layout, vert, frag, self.format, blend) {
                    Ok(p) => set[b] = p,
                    Err(e) => {
                        unsafe {
                            for p in set.iter().filter(|p| **p != vk::Pipeline::null()) {
                                ctx.device.destroy_pipeline(*p, None);
                            }
                            ctx.device.destroy_shader_module(frag, None);
                        }
                        result = Err(e);
                        break 'passes;
                    }
                }
            }
            unsafe { ctx.device.destroy_shader_module(frag, None) };
            made.push(set);
        }
        unsafe { ctx.device.destroy_shader_module(vert, None) };
        match result {
            Ok(()) => {
                self.pipelines = made;
                Ok(())
            }
            Err(e) => {
                unsafe {
                    for p in made.iter().flatten() {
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
        old.iter().flatten().for_each(|p| unsafe { ctx.device.destroy_pipeline(*p, None) });
        Ok(self.own.len() as u16 - 1)
    }

    fn build(ctx: &Context, layout: vk::PipelineLayout, vert: vk::ShaderModule, frag: vk::ShaderModule, format: vk::Format, blend: Blend) -> Result<vk::Pipeline> {
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vert).name(c"main"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(frag).name(c"main"),
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).cull_mode(vk::CullModeFlags::NONE).front_face(vk::FrontFace::COUNTER_CLOCKWISE).line_width(1.0);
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
            .map_err(|(_, e)| fail(format!("screen pipeline: {e}")))?;
        Ok(pipelines[0])
    }

    /// The pipelines and the capture images again for a new target format; the device is idle.
    pub(crate) fn rebuild(&mut self, ctx: &mut Context, format: vk::Format) -> Result<()> {
        if format == self.format {
            return Ok(());
        }
        if let Some((mut images, _)) = self.capture.take() {
            for g in &mut images {
                g.destroy(ctx);
            }
        }
        let old = std::mem::take(&mut self.pipelines);
        let old_format = self.format;
        self.format = format;
        match self.build_pipelines(ctx) {
            Ok(()) => {
                unsafe {
                    for p in old.iter().flatten() {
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

    /// The capture images for a target of this size (made, or remade after a resize; the device is idle then).
    pub(crate) fn ensure_capture(&mut self, ctx: &mut Context, extent: vk::Extent2D) -> Result<()> {
        if matches!(&self.capture, Some((_, e)) if *e == extent) {
            return Ok(());
        }
        if let Some((mut images, _)) = self.capture.take() {
            unsafe { ctx.device.device_wait_idle() }.map_err(|e| fail(format!("wait idle: {e}")))?;
            for g in &mut images {
                g.destroy(ctx);
            }
        }
        let mut a = make_capture_image(ctx, extent, self.format)?;
        let b = match make_capture_image(ctx, extent, self.format) {
            Ok(b) => b,
            Err(e) => {
                a.destroy(ctx);
                return Err(e);
            }
        };
        self.capture = Some(([a, b], extent));
        Ok(())
    }

    /// Capture image `i` (after `ensure_capture`).
    pub(crate) fn capture_image(&self, i: usize) -> (vk::Image, vk::ImageView) {
        let g = &self.capture.as_ref().expect("capture images exist").0[i];
        (g.image, g.view)
    }

    /// Validates the draws and writes their blocks and descriptor sets for frame `frame`. A draw is skipped (counted in the
    /// second value) when its pass is not bound, an image is unknown, or a capacity is exceeded. `view_of` gives a misc image's view.
    pub(crate) fn prepare(&mut self, ctx: &Context, frame: usize, draws: &[ScreenDraw], view_of: &dyn Fn(MiscImageId) -> Option<vk::ImageView>) -> (Vec<PreparedScreen>, u64) {
        let mut valid: Vec<(usize, &ScreenDraw)> = Vec::new();
        let mut skipped = 0u64;
        for d in draws {
            let slot = match d.pass.checked_sub(trs_render::shaders::OWN_SCREEN) {
                Some(n) => Some(SCREEN_PASS_CODE.len() + n as usize).filter(|s| *s < self.pipelines.len()),
                None => slot_of(d.pass),
            };
            let images_ok = d.images.iter().flatten().all(|i| view_of(*i).is_some());
            match slot {
                Some(s) if images_ok && valid.len() < MAX_SCREEN_DRAWS => valid.push((s, d)),
                _ => skipped += 1,
            }
        }
        unsafe {
            let _ = ctx.device.reset_descriptor_pool(self.frames[frame].pool, vk::DescriptorPoolResetFlags::empty());
        }
        let mut out = Vec::new();
        let (blocks_raw, pool) = (self.frames[frame].blocks.raw, self.frames[frame].pool);
        for (k, (slot, d)) in valid.iter().enumerate() {
            let layouts = [self.set_layout];
            let Ok(allocated) = (unsafe { ctx.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts)) }) else {
                skipped += 1;
                continue;
            };
            let set = allocated[0];
            let scene_view = self.capture.as_ref().expect("capture images exist").0[k % 2].view;
            let views = [
                scene_view,
                d.images[0].and_then(view_of).unwrap_or(self.stand_in.view),
                d.images[1].and_then(view_of).unwrap_or(self.stand_in.view),
                d.images[2].and_then(view_of).unwrap_or(self.stand_in.view),
            ];
            let image_infos: Vec<[vk::DescriptorImageInfo; 1]> = views.iter().map(|v| [vk::DescriptorImageInfo::default().image_view(*v).image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)]).collect();
            let sampler_infos = [
                [vk::DescriptorImageInfo::default().sampler(self.samplers[sampler_slot(d.scene_sampler)])],
                [vk::DescriptorImageInfo::default().sampler(self.samplers[sampler_slot(d.image_sampler)])],
            ];
            let buffer_info = [vk::DescriptorBufferInfo::default().buffer(blocks_raw).offset(0).range(BLOCK_USED as u64)];
            let mut writes = Vec::new();
            for (b, info) in image_infos.iter().enumerate() {
                writes.push(vk::WriteDescriptorSet::default().dst_set(set).dst_binding(b as u32).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(info));
            }
            for (b, info) in sampler_infos.iter().enumerate() {
                writes.push(vk::WriteDescriptorSet::default().dst_set(set).dst_binding(4 + b as u32).descriptor_type(vk::DescriptorType::SAMPLER).image_info(info));
            }
            writes.push(vk::WriteDescriptorSet::default().dst_set(set).dst_binding(6).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC).buffer_info(&buffer_info));
            unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
            let bytes: &[u8] = unsafe { std::slice::from_raw_parts(d.block.as_ptr().cast(), 256) };
            let tint: &[u8] = unsafe { std::slice::from_raw_parts(d.tint.as_ptr().cast(), 16) };
            let dst = &mut self.frames[frame].blocks.mapped()[k * BLOCK_BYTES..(k + 1) * BLOCK_BYTES];
            dst[..256].copy_from_slice(bytes);
            dst[256..272].copy_from_slice(tint);
            out.push(PreparedScreen { slot: *slot, blend: d.blend, set, offset: (k * BLOCK_BYTES) as u32 });
        }
        (out, skipped)
    }

    /// Records the full-screen passes (the capture is complete and in SHADER_READ_ONLY_OPTIMAL). Pass k reads `images[k % 2]`
    /// and writes `images[(k + 1) % 2]`, the last writing `real` (left in COLOR_ATTACHMENT_OPTIMAL for the caller's final barrier).
    pub(crate) fn record(&self, ctx: &Context, cmd: vk::CommandBuffer, prepared: &[PreparedScreen], real: (vk::Image, vk::ImageView), extent: vk::Extent2D, clear: [f32; 4], clock: &dyn Fn(&'static str)) {
        let dev = &ctx.device;
        let area = vk::Rect2D { offset: vk::Offset2D { x: 0, y: 0 }, extent };
        let viewport = vk::Viewport { x: 0.0, y: 0.0, width: extent.width as f32, height: extent.height as f32, min_depth: 0.0, max_depth: 1.0 };
        for (k, p) in prepared.iter().enumerate() {
            let last = k + 1 == prepared.len();
            let (write_image, write_view) = if last { real } else { self.capture_image((k + 1) % 2) };
            unsafe {
                // The write target: its old contents (the frame two passes ago, or the target's) are not needed. The previous reader
                // of this image (pass k - 1) must be done first; for the real target the stage is the acquire wait's.
                let to_draw = vk::ImageMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::empty())
                    .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(write_image)
                    .subresource_range(crate::color_range());
                dev.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT | vk::PipelineStageFlags::FRAGMENT_SHADER,
                    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[to_draw],
                );
                let attachment = [vk::RenderingAttachmentInfo::default()
                    .image_view(write_view)
                    .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: clear } })];
                let rendering = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&attachment);
                ctx.begin_rendering(cmd, &rendering);
                dev.cmd_set_viewport(cmd, 0, &[viewport]);
                dev.cmd_set_scissor(cmd, 0, &[area]);
                dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipelines[p.slot][blend_index(p.blend)]);
                dev.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::GRAPHICS, self.layout, 0, &[p.set], &[p.offset]);
                dev.cmd_draw(cmd, 3, 1, 0, 0);
                ctx.end_rendering(cmd);
                clock(trs_render::shaders::SCREEN_PASSES.get(p.slot).map_or("a mod's own filter", |n| n.0));
                if !last {
                    let to_read = vk::ImageMemoryBarrier::default()
                        .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                        .dst_access_mask(vk::AccessFlags::SHADER_READ)
                        .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .image(write_image)
                        .subresource_range(crate::color_range());
                    dev.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::FRAGMENT_SHADER, vk::DependencyFlags::empty(), &[], &[], &[to_read]);
                }
            }
        }
    }

    /// The device is idle.
    pub(crate) fn destroy(&mut self, ctx: &mut Context) {
        for f in &mut self.frames {
            f.blocks.destroy(ctx);
            unsafe {
                if f.pool != vk::DescriptorPool::null() {
                    ctx.device.destroy_descriptor_pool(f.pool, None);
                }
            }
            f.pool = vk::DescriptorPool::null();
        }
        self.frames.clear();
        if let Some((mut images, _)) = self.capture.take() {
            for g in &mut images {
                g.destroy(ctx);
            }
        }
        unsafe {
            for p in self.pipelines.iter().flatten() {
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
        self.stand_in.destroy(ctx);
    }
}

/// A colour attachment that a later pass samples (the target's format, the target's size).
fn make_capture_image(ctx: &mut Context, extent: vk::Extent2D, format: vk::Format) -> Result<GpuImage> {
    let info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(format)
        .extent(vk::Extent3D { width: extent.width, height: extent.height, depth: 1 })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED)
        .sharing_mode(vk::SharingMode::EXCLUSIVE)
        .initial_layout(vk::ImageLayout::UNDEFINED);
    let image = unsafe { ctx.device.create_image(&info, None) }.map_err(|e| fail(format!("capture image: {e}")))?;
    let requirements = unsafe { ctx.device.get_image_memory_requirements(image) };
    let alloc = match ctx.allocator.allocate(&AllocationCreateDesc { name: "screen capture", requirements, location: MemoryLocation::GpuOnly, linear: false, allocation_scheme: AllocationScheme::DedicatedImage(image) }) {
        Ok(a) => a,
        Err(e) => {
            unsafe { ctx.device.destroy_image(image, None) };
            return Err(fail(format!("capture memory: {e}")));
        }
    };
    if let Err(e) = unsafe { ctx.device.bind_image_memory(image, alloc.memory(), alloc.offset()) } {
        unsafe { ctx.device.destroy_image(image, None) };
        let _ = ctx.allocator.free(alloc);
        return Err(fail(format!("capture bind: {e}")));
    }
    let view = match color_view(ctx, image, format) {
        Ok(v) => v,
        Err(e) => {
            unsafe { ctx.device.destroy_image(image, None) };
            let _ = ctx.allocator.free(alloc);
            return Err(e);
        }
    };
    Ok(GpuImage { image, view, alloc: Some(alloc) })
}
