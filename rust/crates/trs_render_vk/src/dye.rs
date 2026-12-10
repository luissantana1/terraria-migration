//! Plan 69, 7g3 d: the resources of the armour dye passes. A dye pass reads its constant registers (`c0`-`c15`) from a
//! per-frame storage buffer of dye blocks (16 vec4 each, `trs_render::DyeBlock`), at the block index that the sprite's
//! instance carries (`page.w`, see `shaders/sprite.vert`). Its sampler 1 (the noise images of the `UseImage` dyes) is
//! set 1, binding 1 and 2 of the dye pipeline layout.
//!
//! Set 1 of a frame: binding 0 the frame's block buffer, binding 1 the sampler-1 image, binding 2 the sampler (the
//! atlas's). Until 7g3 e the sampler-1 image is a 1x1 opaque white texel (a stand-in, not the noise image): a pass that
//! reads it sees white, and no client draw names a dye pass yet (7g3 f).

use ash::vk;
use gpu_allocator::vulkan::{AllocationCreateDesc, AllocationScheme};
use gpu_allocator::MemoryLocation;
use gpu_allocator::vulkan::Allocation;

use crate::{fail, submit_once, Buffer, Context, Result};

/// The dye blocks a frame can hold (one per dye sprite): 4096 x 256 bytes = 1 MiB per frame in flight.
pub const MAX_DYE_BLOCKS: usize = 4096;
/// Bytes of one block: 16 float4s.
pub const BLOCK_BYTES: usize = 16 * 16;

pub(crate) struct DyeSets {
    /// Set 1 of the dye pipeline layout.
    pub(crate) layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    image: vk::Image,
    view: vk::ImageView,
    alloc: Option<Allocation>,
}

impl DyeSets {
    /// The layout, a pool for `frames` sets, and the sampler-1 stand-in (white, uploaded and waited for).
    pub(crate) fn new(ctx: &mut Context, frames: u32) -> Result<Self> {
        let stages = vk::ShaderStageFlags::FRAGMENT;
        let bindings = [
            vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(stages),
            vk::DescriptorSetLayoutBinding::default().binding(1).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(stages),
            vk::DescriptorSetLayoutBinding::default().binding(2).descriptor_type(vk::DescriptorType::SAMPLER).descriptor_count(1).stage_flags(stages),
        ];
        let layout = unsafe { ctx.device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None) }
            .map_err(|e| fail(format!("dye set layout: {e}")))?;
        let sizes = [
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: frames },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: frames },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: frames },
        ];
        let pool = match unsafe { ctx.device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(frames).pool_sizes(&sizes), None) } {
            Ok(p) => p,
            Err(e) => {
                unsafe { ctx.device.destroy_descriptor_set_layout(layout, None) };
                return Err(fail(format!("dye pool: {e}")));
            }
        };
        let mut this = Self { layout, pool, image: vk::Image::null(), view: vk::ImageView::null(), alloc: None };
        if let Err(e) = this.make_stand_in(ctx) {
            this.destroy(ctx);
            return Err(e);
        }
        Ok(this)
    }

    /// A 1x1 opaque white image in shader-read layout.
    fn make_stand_in(&mut self, ctx: &mut Context) -> Result<()> {
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .extent(vk::Extent3D { width: 1, height: 1, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = unsafe { ctx.device.create_image(&info, None) }.map_err(|e| fail(format!("dye image: {e}")))?;
        self.image = image;
        let requirements = unsafe { ctx.device.get_image_memory_requirements(image) };
        let alloc = ctx
            .allocator
            .allocate(&AllocationCreateDesc {
                name: "dye stand-in",
                requirements,
                location: MemoryLocation::GpuOnly,
                linear: false,
                allocation_scheme: AllocationScheme::DedicatedImage(image),
            })
            .map_err(|e| fail(format!("dye image memory: {e}")))?;
        unsafe { ctx.device.bind_image_memory(image, alloc.memory(), alloc.offset()) }.map_err(|e| fail(format!("dye bind: {e}")))?;
        self.alloc = Some(alloc);
        let view_info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .subresource_range(crate::color_range());
        self.view = unsafe { ctx.device.create_image_view(&view_info, None) }.map_err(|e| fail(format!("dye view: {e}")))?;
        let mut staging = Buffer::new(ctx, 4, vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, "dye stand-in staging")?;
        staging.mapped()[..4].copy_from_slice(&[255, 255, 255, 255]);
        let raw = staging.raw;
        let result = submit_once(ctx, |cmd| unsafe {
            let dev = &ctx.device;
            let to_copy = vk::ImageMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::empty())
                .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(crate::color_range());
            dev.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::TRANSFER, vk::DependencyFlags::empty(), &[], &[], &[to_copy]);
            let region = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                .image_extent(vk::Extent3D { width: 1, height: 1, depth: 1 });
            dev.cmd_copy_buffer_to_image(cmd, raw, image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[region]);
            let to_read = vk::ImageMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::SHADER_READ)
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(crate::color_range());
            dev.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER, vk::DependencyFlags::empty(), &[], &[], &[to_read]);
        });
        staging.destroy(ctx);
        result
    }

    /// One frame's set: its block buffer, the stand-in and the atlas's sampler.
    pub(crate) fn frame_set(&self, ctx: &Context, blocks: vk::Buffer, sampler: vk::Sampler) -> Result<vk::DescriptorSet> {
        let layouts = [self.layout];
        let set = unsafe { ctx.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.pool).set_layouts(&layouts)) }
            .map(|s| s[0])
            .map_err(|e| fail(format!("dye set: {e}")))?;
        let buffer_info = [vk::DescriptorBufferInfo::default().buffer(blocks).offset(0).range(vk::WHOLE_SIZE)];
        let image_info = [vk::DescriptorImageInfo::default().image_view(self.view).image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let sampler_info = [vk::DescriptorImageInfo::default().sampler(sampler)];
        let writes = [
            vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&buffer_info),
            vk::WriteDescriptorSet::default().dst_set(set).dst_binding(1).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(&image_info),
            vk::WriteDescriptorSet::default().dst_set(set).dst_binding(2).descriptor_type(vk::DescriptorType::SAMPLER).image_info(&sampler_info),
        ];
        unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
        Ok(set)
    }

    /// The caller has waited for the device to be idle; the frames' sets go with the pool.
    pub(crate) fn destroy(&mut self, ctx: &mut Context) {
        unsafe {
            if self.pool != vk::DescriptorPool::null() {
                ctx.device.destroy_descriptor_pool(self.pool, None);
            }
            if self.layout != vk::DescriptorSetLayout::null() {
                ctx.device.destroy_descriptor_set_layout(self.layout, None);
            }
            if self.view != vk::ImageView::null() {
                ctx.device.destroy_image_view(self.view, None);
            }
            if self.image != vk::Image::null() {
                ctx.device.destroy_image(self.image, None);
            }
        }
        if let Some(a) = self.alloc.take() {
            let _ = ctx.allocator.free(a);
        }
        self.pool = vk::DescriptorPool::null();
        self.layout = vk::DescriptorSetLayout::null();
        self.view = vk::ImageView::null();
        self.image = vk::Image::null();
    }
}
