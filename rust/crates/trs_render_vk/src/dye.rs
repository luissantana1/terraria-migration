//! Plan 69, 7g3 d/e: the resources of the armour dye passes. A dye pass reads its constant registers (`c0`-`c15`) from a
//! per-frame storage buffer of dye blocks (16 vec4 each, `trs_render::DyeBlock`), at the block index that the sprite's
//! instance carries (`page.w`, see `shaders/sprite_dye.vert`). Its sampler 1 (the noise images of the `UseImage` dyes) is
//! set 1, binding 1 and 2 of the dye pipeline layout.
//!
//! Set 1 of a frame: binding 0 the frame's block buffer, binding 1 the sampler-1 image of the run, binding 2 the dye sampler
//! (nearest, repeat). Slot 0 is the 1x1 opaque white stand-in (a dye with no image: as before 7g3 e); slot k+1 is the dye
//! image `DyeImageId(k)`, uploaded once by `add_image`. A frame has one set per slot, made when the slot is added, so a run
//! binds its image with one `cmd_bind_descriptor_sets` of the set of its slot.

use ash::vk;
use gpu_allocator::vulkan::{AllocationCreateDesc, AllocationScheme};
use gpu_allocator::MemoryLocation;
use gpu_allocator::vulkan::Allocation;

use crate::{fail, submit_once, Buffer, Context, Result};

/// The dye blocks a frame can hold (one per dye sprite): 4096 x 256 bytes = 1 MiB per frame in flight.
pub const MAX_DYE_BLOCKS: usize = 4096;
/// Bytes of one block: 16 float4s.
pub const BLOCK_BYTES: usize = 16 * 16;
/// The dye images the renderer holds (plan 69, 7g3 e): the noise and Extra_156 images need two; eight leaves room.
pub const MAX_DYE_IMAGES: usize = 8;

/// One sampled image on the GPU: the image, its view and its memory.
pub(crate) struct GpuImage {
    pub(crate) image: vk::Image,
    pub(crate) view: vk::ImageView,
    pub(crate) alloc: Option<Allocation>,
}

impl GpuImage {
    /// Frees the image, its view and its memory (the device is idle).
    pub(crate) fn destroy(&mut self, ctx: &mut Context) {
        unsafe {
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
        self.view = vk::ImageView::null();
        self.image = vk::Image::null();
    }
}

pub(crate) struct DyeSets {
    /// Set 1 of the dye pipeline layout.
    pub(crate) layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    /// Nearest filter, repeat addressing: vanilla's sampler 1 is a wrapped texture read, and the port samples it nearest.
    sampler: vk::Sampler,
    /// Slot 0: the white stand-in. Slot k+1: `images[k]`.
    stand_in: GpuImage,
    images: Vec<GpuImage>,
}

impl DyeSets {
    /// The layout, a pool for every frame's sets (the stand-in and the room for `MAX_DYE_IMAGES` images), the sampler, and
    /// the stand-in (white, uploaded and waited for).
    pub(crate) fn new(ctx: &mut Context, frames: u32) -> Result<Self> {
        let stages = vk::ShaderStageFlags::FRAGMENT;
        let bindings = [
            vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(stages),
            vk::DescriptorSetLayoutBinding::default().binding(1).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(stages),
            vk::DescriptorSetLayoutBinding::default().binding(2).descriptor_type(vk::DescriptorType::SAMPLER).descriptor_count(1).stage_flags(stages),
        ];
        let layout = unsafe { ctx.device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None) }
            .map_err(|e| fail(format!("dye set layout: {e}")))?;
        let sets = frames * (1 + MAX_DYE_IMAGES as u32);
        let sizes = [
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: sets },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: sets },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: sets },
        ];
        let pool = match unsafe { ctx.device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(sets).pool_sizes(&sizes), None) } {
            Ok(p) => p,
            Err(e) => {
                unsafe { ctx.device.destroy_descriptor_set_layout(layout, None) };
                return Err(fail(format!("dye pool: {e}")));
            }
        };
        let sampler = match unsafe {
            ctx.device.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::NEAREST)
                    .min_filter(vk::Filter::NEAREST)
                    .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                    .address_mode_u(vk::SamplerAddressMode::REPEAT)
                    .address_mode_v(vk::SamplerAddressMode::REPEAT)
                    .address_mode_w(vk::SamplerAddressMode::REPEAT),
                None,
            )
        } {
            Ok(s) => s,
            Err(e) => {
                unsafe {
                    ctx.device.destroy_descriptor_pool(pool, None);
                    ctx.device.destroy_descriptor_set_layout(layout, None);
                }
                return Err(fail(format!("dye sampler: {e}")));
            }
        };
        let mut this = Self { layout, pool, sampler, stand_in: GpuImage { image: vk::Image::null(), view: vk::ImageView::null(), alloc: None }, images: Vec::new() };
        match this.upload(ctx, 1, 1, &[255, 255, 255, 255]) {
            Ok(g) => this.stand_in = g,
            Err(e) => {
                this.destroy(ctx);
                return Err(e);
            }
        }
        Ok(this)
    }

    fn upload(&self, ctx: &mut Context, w: u32, h: u32, rgba: &[u8]) -> Result<GpuImage> {
        upload_image(ctx, w, h, rgba)
    }
}

/// An image without contents, to copy into and sample. `alpha_only`: one byte a pixel, read as its alpha.
pub(crate) fn make_image(ctx: &mut Context, w: u32, h: u32, alpha_only: bool) -> Result<GpuImage> {
    let format = if alpha_only { vk::Format::R8_UNORM } else { vk::Format::R8G8B8A8_UNORM };
    {
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D { width: w, height: h, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = unsafe { ctx.device.create_image(&info, None) }.map_err(|e| fail(format!("dye image: {e}")))?;
        let requirements = unsafe { ctx.device.get_image_memory_requirements(image) };
        let alloc = match ctx.allocator.allocate(&AllocationCreateDesc {
            name: "dye image",
            requirements,
            location: MemoryLocation::GpuOnly,
            linear: false,
            allocation_scheme: AllocationScheme::DedicatedImage(image),
        }) {
            Ok(a) => a,
            Err(e) => {
                unsafe { ctx.device.destroy_image(image, None) };
                return Err(fail(format!("dye image memory: {e}")));
            }
        };
        if let Err(e) = unsafe { ctx.device.bind_image_memory(image, alloc.memory(), alloc.offset()) } {
            unsafe { ctx.device.destroy_image(image, None) };
            let _ = ctx.allocator.free(alloc);
            return Err(fail(format!("dye bind: {e}")));
        }
        let view_info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .components(vk::ComponentMapping { a: if alpha_only { vk::ComponentSwizzle::R } else { vk::ComponentSwizzle::A }, ..Default::default() })
            .subresource_range(crate::color_range());
        let view = match unsafe { ctx.device.create_image_view(&view_info, None) } {
            Ok(v) => v,
            Err(e) => {
                unsafe { ctx.device.destroy_image(image, None) };
                let _ = ctx.allocator.free(alloc);
                return Err(fail(format!("dye view: {e}")));
            }
        };
        Ok(GpuImage { image, view, alloc: Some(alloc) })
    }
}

/// Uploads an RGBA8 image (`w` x `h`, rows from the top, premultiplied as the atlas holds them) in shader-read layout, waiting
/// for the copy (the dye images and the misc images, plan 69, 7g3 e and 7g4 s2).
pub(crate) fn upload_image(ctx: &mut Context, w: u32, h: u32, rgba: &[u8]) -> Result<GpuImage> {
    {
        let GpuImage { image, view, alloc } = make_image(ctx, w, h, false)?;
        let alloc = alloc.expect("a new image has memory");
        let mut staging = Buffer::new(ctx, rgba.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, "dye image staging")?;
        staging.mapped()[..rgba.len()].copy_from_slice(rgba);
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
                .image_extent(vk::Extent3D { width: w, height: h, depth: 1 });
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
        match result {
            Ok(()) => Ok(GpuImage { image, view, alloc: Some(alloc) }),
            Err(e) => {
                unsafe {
                    ctx.device.destroy_image_view(view, None);
                    ctx.device.destroy_image(image, None);
                }
                let _ = ctx.allocator.free(alloc);
                Err(e)
            }
        }
    }
}

impl DyeSets {
    /// Adds a dye image (plan 69, 7g3 e) and returns its index (`DyeImageId`). The caller makes each frame's set for it.
    pub(crate) fn add_image(&mut self, ctx: &mut Context, w: u32, h: u32, rgba: &[u8]) -> Result<usize> {
        if self.images.len() >= MAX_DYE_IMAGES {
            return Err(fail(format!("the dye images are full ({MAX_DYE_IMAGES})")));
        }
        if rgba.len() != (w as usize) * (h as usize) * 4 || w == 0 || h == 0 {
            return Err(fail(format!("a dye image of {w}x{h} with {} bytes", rgba.len())));
        }
        let g = self.upload(ctx, w, h, rgba)?;
        self.images.push(g);
        Ok(self.images.len() - 1)
    }

    /// The number of slots: the stand-in and the dye images.
    pub(crate) fn slots(&self) -> usize {
        1 + self.images.len()
    }

    fn view_of(&self, slot: usize) -> vk::ImageView {
        if slot == 0 {
            self.stand_in.view
        } else {
            self.images[slot - 1].view
        }
    }

    /// One frame's set for `slot`: its block buffer, the slot's image and the dye sampler.
    pub(crate) fn frame_set(&self, ctx: &Context, blocks: vk::Buffer, slot: usize) -> Result<vk::DescriptorSet> {
        let layouts = [self.layout];
        let set = unsafe { ctx.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.pool).set_layouts(&layouts)) }
            .map(|s| s[0])
            .map_err(|e| fail(format!("dye set: {e}")))?;
        let buffer_info = [vk::DescriptorBufferInfo::default().buffer(blocks).offset(0).range(vk::WHOLE_SIZE)];
        let image_info = [vk::DescriptorImageInfo::default().image_view(self.view_of(slot)).image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let sampler_info = [vk::DescriptorImageInfo::default().sampler(self.sampler)];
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
            if self.sampler != vk::Sampler::null() {
                ctx.device.destroy_sampler(self.sampler, None);
            }
            if self.layout != vk::DescriptorSetLayout::null() {
                ctx.device.destroy_descriptor_set_layout(self.layout, None);
            }
        }
        for g in std::iter::once(&mut self.stand_in).chain(self.images.iter_mut()) {
            unsafe {
                if g.view != vk::ImageView::null() {
                    ctx.device.destroy_image_view(g.view, None);
                }
                if g.image != vk::Image::null() {
                    ctx.device.destroy_image(g.image, None);
                }
            }
            if let Some(a) = g.alloc.take() {
                let _ = ctx.allocator.free(a);
            }
        }
        self.images.clear();
        self.pool = vk::DescriptorPool::null();
        self.sampler = vk::Sampler::null();
        self.layout = vk::DescriptorSetLayout::null();
        self.stand_in = GpuImage { image: vk::Image::null(), view: vk::ImageView::null(), alloc: None };
    }
}
