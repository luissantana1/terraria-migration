//! The lighting blur on the GPU (plans/68-lighting.md, 6e): `shaders/light_blur.comp` over storage buffers of the
//! light colours and the per-cell decay factors (`trs_world::light::LightMap::decay_factors`). It must leave the
//! colours exactly as the CPU reference (`LightMap::blur`) does.
//!
//! Synchronous for now: the blur runs once every four frames on about 15,000 cells, and its result feeds the CPU-side
//! draw selection (corner colours, slices), so it is submitted and read back before drawing.

use ash::vk;
use gpu_allocator::MemoryLocation;

use crate::context::Context;
use crate::{fail, shader_module, submit_once, Buffer, Result};

static LIGHT_BLUR: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/light_blur.comp.spv"));

pub(crate) struct LightBlur {
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    colors: Buffer,
    decay: Buffer,
    /// Cells the buffers hold.
    capacity: usize,
}

impl LightBlur {
    pub fn new(ctx: &Context) -> Result<Self> {
        let dev = &ctx.device;
        let bindings = [0, 1].map(|b| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(b)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let set_layout = unsafe { dev.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None) }
            .map_err(|e| fail(format!("light set layout: {e}")))?;
        let push = [vk::PushConstantRange { stage_flags: vk::ShaderStageFlags::COMPUTE, offset: 0, size: 16 }];
        let layouts = [set_layout];
        let layout = unsafe {
            dev.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts).push_constant_ranges(&push), None)
        }
        .map_err(|e| fail(format!("light pipeline layout: {e}")))?;
        let module = shader_module(ctx, LIGHT_BLUR)?;
        let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
        let info = vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout);
        let pipeline = unsafe { dev.create_compute_pipelines(vk::PipelineCache::null(), &[info], None) }
            .map(|p| p[0])
            .map_err(|(_, e)| fail(format!("light pipeline: {e}")));
        unsafe { dev.destroy_shader_module(module, None) };
        let pipeline = pipeline?;
        let sizes = [vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: 2 }];
        let pool = unsafe { dev.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes), None) }
            .map_err(|e| fail(format!("light pool: {e}")))?;
        let set = unsafe { dev.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts)) }
            .map(|s| s[0])
            .map_err(|e| fail(format!("light set: {e}")))?;
        Ok(Self {
            set_layout,
            layout,
            pipeline,
            pool,
            set,
            colors: Buffer { raw: vk::Buffer::null(), alloc: None },
            decay: Buffer { raw: vk::Buffer::null(), alloc: None },
            capacity: 0,
        })
    }

    fn ensure(&mut self, ctx: &mut Context, cells: usize) -> Result<()> {
        if cells <= self.capacity {
            return Ok(());
        }
        unsafe { ctx.device.device_wait_idle() }.map_err(|e| fail(format!("wait idle: {e}")))?;
        self.colors.destroy(ctx);
        self.decay.destroy(ctx);
        let bytes = (cells * 16) as u64;
        self.colors = Buffer::new(ctx, bytes, vk::BufferUsageFlags::STORAGE_BUFFER, MemoryLocation::CpuToGpu, "light colours")?;
        self.decay = Buffer::new(ctx, bytes, vk::BufferUsageFlags::STORAGE_BUFFER, MemoryLocation::CpuToGpu, "light decay")?;
        self.capacity = cells;
        let infos = [self.colors.raw, self.decay.raw].map(|b| [vk::DescriptorBufferInfo { buffer: b, offset: 0, range: vk::WHOLE_SIZE }]);
        let writes = [0usize, 1].map(|i| {
            vk::WriteDescriptorSet::default()
                .dst_set(self.set)
                .dst_binding(i as u32)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(&infos[i])
        });
        unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
        Ok(())
    }

    /// Two blur passes over `colors` (column-major, `width × height`), with `decay` per cell; waits for the result.
    pub fn blur(&mut self, ctx: &mut Context, colors: &mut [[f32; 3]], decay: &[[f32; 3]], width: usize, height: usize, pad: usize) -> Result<()> {
        let n = width * height;
        if colors.len() < n || decay.len() < n || n == 0 {
            return Err(fail("light blur: buffers smaller than the map"));
        }
        self.ensure(ctx, n)?;
        let pack = |dst: &mut [u8], src: &[[f32; 3]]| {
            for (i, c) in src[..n].iter().enumerate() {
                let v = [c[0], c[1], c[2], 0.0f32];
                dst[i * 16..i * 16 + 16].copy_from_slice(unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), 16) });
            }
        };
        pack(self.colors.mapped(), colors);
        pack(self.decay.mapped(), decay);
        let (pipeline, layout, set) = (self.pipeline, self.layout, self.set);
        submit_once(ctx, |cmd| unsafe {
            let dev = &ctx.device;
            dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, pipeline);
            dev.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::COMPUTE, layout, 0, &[set], &[]);
            let barrier = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE);
            for _pass in 0..2 {
                for columns in [1i32, 0] {
                    let push = [width as i32, height as i32, pad as i32, columns];
                    dev.cmd_push_constants(cmd, layout, vk::ShaderStageFlags::COMPUTE, 0, std::slice::from_raw_parts(push.as_ptr().cast(), 16));
                    let lines = if columns == 1 { width } else { height };
                    dev.cmd_dispatch(cmd, lines.div_ceil(64) as u32, 1, 1);
                    dev.cmd_pipeline_barrier(
                        cmd,
                        vk::PipelineStageFlags::COMPUTE_SHADER,
                        vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::HOST,
                        vk::DependencyFlags::empty(),
                        &[barrier.dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::HOST_READ)],
                        &[],
                        &[],
                    );
                }
            }
        })?;
        let mapped = self.colors.mapped();
        for (i, c) in colors[..n].iter_mut().enumerate() {
            let f = |k: usize| f32::from_le_bytes(mapped[i * 16 + k * 4..i * 16 + k * 4 + 4].try_into().unwrap());
            *c = [f(0), f(1), f(2)];
        }
        Ok(())
    }

    /// The caller has waited for the device to be idle.
    pub fn destroy(&mut self, ctx: &mut Context) {
        self.colors.destroy(ctx);
        self.decay.destroy(ctx);
        unsafe {
            ctx.device.destroy_descriptor_pool(self.pool, None);
            ctx.device.destroy_pipeline(self.pipeline, None);
            ctx.device.destroy_pipeline_layout(self.layout, None);
            ctx.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}
