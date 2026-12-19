//! The texture atlas on the GPU (PLATFORM_ARCHITECTURE.md §6.4; plans/66-assets.md): one 4096² image per packer page,
//! each with its own descriptor set, the shared sampler, and the upload queue.
//!
//! Pages are separate images, not layers of one array image: growing an array means recreating it and copying every
//! old layer, which cost 40-175 ms frames while the tile and wall sheets streamed (8 growths up to 9 layers). A new
//! page here is one allocation; its clear is recorded into the next frame with the uploads, and nothing is copied.
//! Sprites are drawn in runs per page, as vanilla's SpriteBatch starts a new batch at each texture change.
//!
//! Uploads go through the frame's staging buffer, **at most [`UPLOAD_BUDGET`] bytes per frame**, split by rows so a
//! large sheet spreads over several frames instead of stalling one (the donor's 40-70 ms first-second spikes came
//! from unbudgeted uploads). Between frames every initialised page is in `SHADER_READ_ONLY_OPTIMAL`.

use std::collections::VecDeque;

use ash::vk;
use gpu_allocator::vulkan::{Allocation, AllocationCreateDesc, AllocationScheme};
use gpu_allocator::MemoryLocation;
use trs_render::atlas::Packer;
use trs_render::{TextureData, TextureId};

use crate::context::Context;
use crate::{color_range, fail, Result};

pub const PAGE_SIZE: u32 = 4096;
pub const UPLOAD_BUDGET: u64 = 4 << 20;
/// Descriptor sets the pool holds: 64 pages are 4 GB of RGBA8, far beyond any world's sheets (plans/66-assets.md).
pub const MAX_PAGES: u32 = 64;
const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

/// Where a texture lives: its page, the unpadded image's corner and size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry {
    pub page: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub ready: bool,
    /// The padding of the placed image (the unpadded corner is `x`, `y`; the placed corner is `x - pad`, `y - pad`).
    pub pad: u32,
}

struct Upload {
    id: u32,
    data: TextureData,
    page: u32,
    x: u32,
    y: u32,
    next_row: u32,
    /// An in-place update of a placed texture (`update`): counted in `in_place` until its last row is copied.
    in_place: bool,
}

/// One copy recorded into a frame: rows of a texture from the staging buffer.
pub(crate) struct Copy {
    pub offset: u64,
    pub page: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

struct Page {
    image: vk::Image,
    alloc: Option<Allocation>,
    view: vk::ImageView,
    set: vk::DescriptorSet,
    /// Still `UNDEFINED`: the next frame with uploads clears it first.
    fresh: bool,
}

/// The checks of an in-place update (pure: the same padding and size as the placed image, and the byte count).
pub(crate) fn check_update(e: &Entry, data: &TextureData) -> Result<()> {
    if data.pad != e.pad || data.width != e.w + 2 * e.pad || data.height != e.h + 2 * e.pad {
        return Err(fail(format!("update: {}x{} pad {} does not match the placed {}x{} pad {}", data.width, data.height, data.pad, e.w, e.h, e.pad)));
    }
    if data.rgba.len() != data.width as usize * data.height as usize * 4 {
        return Err(fail(format!("update: {} bytes for {}x{}", data.rgba.len(), data.width, data.height)));
    }
    Ok(())
}

#[cfg(test)]
mod update_tests {
    use super::*;

    fn placed(w: u32, h: u32, pad: u32) -> Entry {
        Entry { page: 0, x: 4 + pad, y: 4 + pad, w, h, ready: true, pad }
    }

    fn image(w: u32, h: u32, pad: u32) -> TextureData {
        TextureData { width: w, height: h, pad, rgba: vec![0; (w * h * 4) as usize] }
    }

    #[test]
    fn an_update_needs_the_placed_size_and_padding() {
        let e = placed(8, 6, 1);
        assert!(check_update(&e, &image(10, 8, 1)).is_ok());
        assert!(check_update(&e, &image(8, 6, 0)).is_err(), "the padding must match");
        assert!(check_update(&e, &image(9, 8, 1)).is_err(), "the width must match");
        let mut bad = image(10, 8, 1);
        bad.rgba.pop();
        assert!(check_update(&e, &bad).is_err(), "the byte count must match");
    }
}

pub(crate) struct Atlas {
    pages: Vec<Page>,
    pub sampler: vk::Sampler,
    /// LinearClamp (plan 70, 8b1): the second sampler of every page set, binding 2.
    pub linear_sampler: vk::Sampler,
    /// AnisotropicClamp (plan 70, 8b3a): vanilla's `SamplerState.AnisotropicClamp`, binding 3. Linear when the device has no anisotropy.
    pub aniso_sampler: vk::Sampler,
    pub set_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    packer: Packer,
    pub entries: Vec<Entry>,
    queue: VecDeque<Upload>,
    pub uploaded_bytes: u64,
    pub max_frame_upload: u64,
    /// Queued in-place updates (`update`). While any is queued the frame waits for every frame in flight before its copies, so
    /// a copy never writes a region an earlier frame may still sample.
    in_place: u32,
}

impl Atlas {
    pub fn new(ctx: &mut Context) -> Result<Self> {
        let dev = &ctx.device;
        // Nearest sampling: Terraria is pixel art drawn at integer scales; vanilla's world draws use PointClamp.
        // Linear sampling for the UI scale comes with step 8 as a second sampler.
        let sampler = unsafe {
            dev.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::NEAREST)
                    .min_filter(vk::Filter::NEAREST)
                    .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .max_lod(0.0),
                None,
            )
        }
        .map_err(|e| fail(format!("sampler: {e}")))?;
        // LinearClamp (plan 70, 8b1): vanilla's SamplerState.LinearClamp for the UI's scaled textures. Same clamping, no mips.
        let linear_sampler = unsafe {
            dev.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .max_lod(0.0),
                None,
            )
        }
        .map_err(|e| {
            unsafe { dev.destroy_sampler(sampler, None) };
            fail(format!("linear sampler: {e}"))
        })?;
        let anisotropy = ctx.max_anisotropy;
        let aniso_sampler = unsafe {
            dev.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .anisotropy_enable(anisotropy.is_some())
                    .max_anisotropy(anisotropy.map_or(1.0, |m| m.min(trs_render::ANISOTROPIC_CLAMP_MAX_ANISOTROPY)))
                    .max_lod(0.0),
                None,
            )
        }
        .map_err(|e| {
            unsafe {
                dev.destroy_sampler(linear_sampler, None);
                dev.destroy_sampler(sampler, None);
            }
            fail(format!("anisotropic sampler: {e}"))
        })?;
        let bindings = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(1)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(2)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(3)
                .descriptor_type(vk::DescriptorType::SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        ];
        let set_layout = unsafe { dev.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None) }
            .map_err(|e| fail(format!("descriptor set layout: {e}")));
        let set_layout = match set_layout {
            Ok(l) => l,
            Err(e) => {
                unsafe {
                    dev.destroy_sampler(aniso_sampler, None);
                    dev.destroy_sampler(linear_sampler, None);
                    dev.destroy_sampler(sampler, None);
                }
                return Err(e);
            }
        };
        let sizes = [
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: MAX_PAGES },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: 3 * MAX_PAGES },
        ];
        let pool = unsafe { dev.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(MAX_PAGES).pool_sizes(&sizes), None) }
            .map_err(|e| fail(format!("descriptor pool: {e}")));
        let pool = match pool {
            Ok(p) => p,
            Err(e) => {
                unsafe {
                    dev.destroy_descriptor_set_layout(set_layout, None);
                    dev.destroy_sampler(aniso_sampler, None);
                    dev.destroy_sampler(linear_sampler, None);
                    dev.destroy_sampler(sampler, None);
                }
                return Err(e);
            }
        };
        let mut this = Self {
            pages: Vec::new(),
            sampler,
            linear_sampler,
            aniso_sampler,
            set_layout,
            pool,
            packer: Packer::new(PAGE_SIZE),
            entries: Vec::new(),
            queue: VecDeque::new(),
            uploaded_bytes: 0,
            max_frame_upload: 0,
            in_place: 0,
        };
        // Texture 0: the white texel for solid rectangles.
        let white = TextureData { width: 1 + 2 * 2, height: 1 + 2 * 2, pad: 2, rgba: vec![255; 5 * 5 * 4] };
        if let Err(e) = this.add(ctx, white) {
            this.destroy(ctx);
            return Err(e);
        }
        Ok(this)
    }

    pub fn page_count(&self) -> u32 {
        self.pages.len() as u32
    }

    pub fn set(&self, page: u32) -> vk::DescriptorSet {
        self.pages[page as usize].set
    }

    pub fn add(&mut self, ctx: &mut Context, data: TextureData) -> Result<TextureId> {
        let expected = data.width as usize * data.height as usize * 4;
        if data.rgba.len() != expected || data.width <= 2 * data.pad || data.height <= 2 * data.pad {
            return Err(fail(format!("texture data: {}x{} pad {} with {} bytes", data.width, data.height, data.pad, data.rgba.len())));
        }
        if data.width > PAGE_SIZE || data.height > PAGE_SIZE {
            return Err(fail(format!("a {}x{} texture does not fit a {PAGE_SIZE}² atlas page", data.width, data.height)));
        }
        // Make sure a new page can be created before the packer commits to it.
        let mut probe = self.packer.clone();
        let place = probe.place(data.width, data.height).expect("size checked");
        while place.page >= self.pages.len() as u32 {
            self.new_page(ctx)?;
        }
        self.packer = probe;
        let id = self.entries.len() as u32;
        self.entries.push(Entry {
            page: place.page,
            x: place.x + data.pad,
            y: place.y + data.pad,
            w: data.width - 2 * data.pad,
            h: data.height - 2 * data.pad,
            ready: false,
            pad: data.pad,
        });
        self.queue.push_back(Upload { id, data, page: place.page, x: place.x, y: place.y, next_row: 0, in_place: false });
        Ok(TextureId(id))
    }

    /// Plan 72, 10a.9a decision 1 (2026-12-19): re-uploads the pixels of a placed texture in place. The new image has the same
    /// size and padding as the placed one; its rows are copied through the normal upload queue (FIFO with the other uploads).
    pub fn update(&mut self, id: TextureId, data: TextureData) -> Result<()> {
        let e = *self.entries.get(id.0 as usize).ok_or_else(|| fail(format!("no texture {}", id.0)))?;
        check_update(&e, &data)?;
        self.queue.push_back(Upload { id: id.0, data, page: e.page, x: e.x - e.pad, y: e.y - e.pad, next_row: 0, in_place: true });
        self.in_place += 1;
        Ok(())
    }

    /// Plan 72, 10a.11 follow-up 7e: re-uploads a region of a placed texture with no padding (the rows of `data` only, through the same queue).
    pub fn update_region(&mut self, id: TextureId, x: u32, y: u32, data: TextureData) -> Result<()> {
        let e = *self.entries.get(id.0 as usize).ok_or_else(|| fail(format!("no texture {}", id.0)))?;
        if e.pad != 0 || data.pad != 0 {
            return Err(fail("a region update needs an unpadded texture".to_string()));
        }
        if data.width == 0 || data.height == 0 || x as u64 + data.width as u64 > e.w as u64 || y as u64 + data.height as u64 > e.h as u64 {
            return Err(fail(format!("region {x},{y} {}x{} is outside texture {} ({}x{})", data.width, data.height, id.0, e.w, e.h)));
        }
        if data.rgba.len() != data.width as usize * data.height as usize * 4 {
            return Err(fail("region pixel count does not match its size".to_string()));
        }
        self.queue.push_back(Upload { id: id.0, data, page: e.page, x: e.x + x, y: e.y + y, next_row: 0, in_place: true });
        self.in_place += 1;
        Ok(())
    }

    /// Whether an in-place update is queued (the frame then waits for every frame in flight before its copies).
    pub fn has_in_place(&self) -> bool {
        self.in_place > 0
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Copies queued rows into `staging` up to the budget and returns the copies to record. Textures whose last
    /// row is included are marked ready: their copy is recorded before this frame's draws.
    pub fn take_uploads(&mut self, staging: &mut [u8]) -> Vec<Copy> {
        let budget = (staging.len() as u64).min(UPLOAD_BUDGET) as usize;
        let mut used = 0usize;
        let mut copies = Vec::new();
        while let Some(u) = self.queue.front_mut() {
            let row = u.data.width as usize * 4;
            let rows_left = (u.data.height - u.next_row) as usize;
            let rows = rows_left.min((budget - used) / row);
            if rows == 0 {
                break;
            }
            let start = u.next_row as usize * row;
            staging[used..used + rows * row].copy_from_slice(&u.data.rgba[start..start + rows * row]);
            copies.push(Copy { offset: used as u64, page: u.page, x: u.x, y: u.y + u.next_row, w: u.data.width, h: rows as u32 });
            used += rows * row;
            u.next_row += rows as u32;
            if u.next_row == u.data.height {
                let id = u.id;
                if u.in_place {
                    self.in_place -= 1;
                }
                self.queue.pop_front();
                self.entries[id as usize].ready = true;
            }
        }
        self.uploaded_bytes += used as u64;
        self.max_frame_upload = self.max_frame_upload.max(used as u64);
        copies
    }

    /// Records the copies with the layout transitions around them. Fresh pages are cleared to transparent black
    /// first, so nothing undefined is ever sampled.
    pub unsafe fn record_uploads(&mut self, ctx: &Context, cmd: vk::CommandBuffer, staging: vk::Buffer, copies: &[Copy]) {
        if copies.is_empty() {
            return;
        }
        let dev = &ctx.device;
        let mut touched: Vec<u32> = copies.iter().map(|c| c.page).collect();
        touched.sort_unstable();
        touched.dedup();
        let barrier = |image, old, new, src, dst| {
            vk::ImageMemoryBarrier::default()
                .src_access_mask(src)
                .dst_access_mask(dst)
                .old_layout(old)
                .new_layout(new)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(color_range())
        };
        let to_dst: Vec<_> = touched
            .iter()
            .map(|&p| {
                let page = &self.pages[p as usize];
                if page.fresh {
                    barrier(page.image, vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::TRANSFER_WRITE)
                } else {
                    barrier(
                        page.image,
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        vk::AccessFlags::SHADER_READ,
                        vk::AccessFlags::TRANSFER_WRITE,
                    )
                }
            })
            .collect();
        dev.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::FRAGMENT_SHADER, vk::PipelineStageFlags::TRANSFER, vk::DependencyFlags::empty(), &[], &[], &to_dst);
        let mut cleared = false;
        for &p in &touched {
            let page = &mut self.pages[p as usize];
            if page.fresh {
                dev.cmd_clear_color_image(cmd, page.image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &vk::ClearColorValue { float32: [0.0; 4] }, &[color_range()]);
                page.fresh = false;
                cleared = true;
            }
        }
        if cleared {
            let after_clear = vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
            dev.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::TRANSFER, vk::DependencyFlags::empty(), &[after_clear], &[], &[]);
        }
        for &p in &touched {
            let regions: Vec<vk::BufferImageCopy> = copies
                .iter()
                .filter(|c| c.page == p)
                .map(|c| vk::BufferImageCopy {
                    buffer_offset: c.offset,
                    buffer_row_length: 0,
                    buffer_image_height: 0,
                    image_subresource: vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 },
                    image_offset: vk::Offset3D { x: c.x as i32, y: c.y as i32, z: 0 },
                    image_extent: vk::Extent3D { width: c.w, height: c.h, depth: 1 },
                })
                .collect();
            dev.cmd_copy_buffer_to_image(cmd, staging, self.pages[p as usize].image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &regions);
        }
        let to_read: Vec<_> = touched
            .iter()
            .map(|&p| {
                barrier(
                    self.pages[p as usize].image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    vk::AccessFlags::TRANSFER_WRITE,
                    vk::AccessFlags::SHADER_READ,
                )
            })
            .collect();
        dev.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER, vk::DependencyFlags::empty(), &[], &[], &to_read);
    }

    /// One more page: an image, its view and its descriptor set. No GPU work and no wait: the clear goes into the
    /// next frame that uploads to it.
    fn new_page(&mut self, ctx: &mut Context) -> Result<()> {
        if self.pages.len() as u32 >= MAX_PAGES {
            return Err(fail(format!("the atlas is full ({MAX_PAGES} pages)")));
        }
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(FORMAT)
            .extent(vk::Extent3D { width: PAGE_SIZE, height: PAGE_SIZE, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = unsafe { ctx.device.create_image(&info, None) }.map_err(|e| fail(format!("atlas page: {e}")))?;
        let requirements = unsafe { ctx.device.get_image_memory_requirements(image) };
        let alloc = match ctx.allocator.allocate(&AllocationCreateDesc {
            name: "atlas page",
            requirements,
            location: MemoryLocation::GpuOnly,
            linear: false,
            allocation_scheme: AllocationScheme::DedicatedImage(image),
        }) {
            Ok(a) => a,
            Err(e) => {
                unsafe { ctx.device.destroy_image(image, None) };
                return Err(fail(format!("atlas page memory: {e}")));
            }
        };
        let mut page = Page { image, alloc: Some(alloc), view: vk::ImageView::null(), set: vk::DescriptorSet::null(), fresh: true };
        let a = page.alloc.as_ref().unwrap();
        let made: Result<()> = (|| {
            unsafe { ctx.device.bind_image_memory(image, a.memory(), a.offset()) }.map_err(|e| fail(format!("atlas bind: {e}")))?;
            let view_info = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(FORMAT)
                .subresource_range(color_range());
            page.view = unsafe { ctx.device.create_image_view(&view_info, None) }.map_err(|e| fail(format!("atlas view: {e}")))?;
            let layouts = [self.set_layout];
            page.set = unsafe { ctx.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.pool).set_layouts(&layouts)) }
                .map(|s| s[0])
                .map_err(|e| fail(format!("descriptor set: {e}")))?;
            Ok(())
        })();
        if let Err(e) = made {
            release(ctx, &mut page);
            return Err(e);
        }
        let image_info = [vk::DescriptorImageInfo::default().image_view(page.view).image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let sampler_info = [vk::DescriptorImageInfo::default().sampler(self.sampler)];
        let linear_info = [vk::DescriptorImageInfo::default().sampler(self.linear_sampler)];
        let aniso_info = [vk::DescriptorImageInfo::default().sampler(self.aniso_sampler)];
        let writes = [
            vk::WriteDescriptorSet::default().dst_set(page.set).dst_binding(0).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(&image_info),
            vk::WriteDescriptorSet::default().dst_set(page.set).dst_binding(1).descriptor_type(vk::DescriptorType::SAMPLER).image_info(&sampler_info),
            vk::WriteDescriptorSet::default().dst_set(page.set).dst_binding(2).descriptor_type(vk::DescriptorType::SAMPLER).image_info(&linear_info),
            vk::WriteDescriptorSet::default().dst_set(page.set).dst_binding(3).descriptor_type(vk::DescriptorType::SAMPLER).image_info(&aniso_info),
        ];
        unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
        self.pages.push(page);
        Ok(())
    }

    /// The caller has waited for the device to be idle.
    pub fn destroy(&mut self, ctx: &mut Context) {
        for mut p in self.pages.drain(..) {
            release(ctx, &mut p);
        }
        unsafe {
            // Frees the descriptor sets with it.
            ctx.device.destroy_descriptor_pool(self.pool, None);
            ctx.device.destroy_descriptor_set_layout(self.set_layout, None);
            ctx.device.destroy_sampler(self.sampler, None);
            ctx.device.destroy_sampler(self.linear_sampler, None);
            ctx.device.destroy_sampler(self.aniso_sampler, None);
        }
    }
}

fn release(ctx: &mut Context, page: &mut Page) {
    unsafe {
        if page.view != vk::ImageView::null() {
            ctx.device.destroy_image_view(page.view, None);
        }
    }
    if let Some(a) = page.alloc.take() {
        let _ = ctx.allocator.free(a);
    }
    unsafe { ctx.device.destroy_image(page.image, None) };
}
