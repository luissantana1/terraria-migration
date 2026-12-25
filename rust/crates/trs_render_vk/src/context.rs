//! Instance, validation messages, device choice, the queue and the memory allocator (PLATFORM_ARCHITECTURE.md §6.1).

use std::ffi::{c_void, CStr, CString};
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicU64, Ordering};

use ash::vk;
use gpu_allocator::vulkan::{Allocator, AllocatorCreateDesc};

use crate::{fail, Result};

const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";

/// Validation-layer messages, counted by the messenger callback.
#[derive(Default)]
pub(crate) struct Counters {
    pub errors: AtomicU64,
    pub warnings: AtomicU64,
}

/// `vkCmdBeginRendering` is core from Vulkan 1.3 and `VK_KHR_dynamic_rendering` on 1.1/1.2. There is no render-pass
/// fallback: a device with neither is rejected.
pub(crate) enum DynamicRendering {
    Core,
    Khr(ash::khr::dynamic_rendering::Device),
}

pub(crate) struct Context {
    pub _entry: ash::Entry,
    pub instance: ash::Instance,
    debug: Option<(ash::ext::debug_utils::Instance, vk::DebugUtilsMessengerEXT)>,
    counters: Box<Counters>,
    pub surface_fn: ash::khr::surface::Instance,
    pub surface: vk::SurfaceKHR,
    pub physical: vk::PhysicalDevice,
    pub device_name: String,
    /// The device's `maxSamplerAnisotropy` when `samplerAnisotropy` is enabled; `None` falls back to linear.
    pub max_anisotropy: Option<f32>,
    /// One step of the queue's clock in ms; 0: it has none.
    pub timestamp_ms: f64,
    pub device: ash::Device,
    pub queue_family: u32,
    pub queue: vk::Queue,
    pub dynamic: DynamicRendering,
    pub allocator: ManuallyDrop<Allocator>,
}

pub(crate) type SurfaceFactory<'a> = &'a dyn Fn(&ash::Entry, &ash::Instance) -> Result<vk::SurfaceKHR>;

impl Context {
    /// `surface`: makes the window's surface once the instance exists; `None` for headless rendering.
    pub fn new(extensions: &[CString], surface: Option<SurfaceFactory<'_>>, validation: bool) -> Result<Self> {
        let entry = unsafe { ash::Entry::load() }.map_err(|e| fail(format!("no Vulkan loader: {e}")))?;
        let loader_version = unsafe { entry.try_enumerate_instance_version() }
            .map_err(|e| fail(format!("instance version: {e}")))?
            .unwrap_or(vk::API_VERSION_1_0);
        if loader_version < vk::API_VERSION_1_1 {
            return Err(fail("Vulkan 1.1 is required; the loader offers 1.0"));
        }
        // The highest version we use; the device may offer less (checked per device).
        let api = loader_version.min(vk::API_VERSION_1_3);

        let available_layers = unsafe { entry.enumerate_instance_layer_properties() }.unwrap_or_default();
        let available_exts = unsafe { entry.enumerate_instance_extension_properties(None) }.unwrap_or_default();
        let has_ext = |name: &CStr| available_exts.iter().any(|e| e.extension_name_as_c_str() == Ok(name));
        let validation = validation
            && available_layers.iter().any(|l| l.layer_name_as_c_str() == Ok(VALIDATION_LAYER))
            && has_ext(ash::ext::debug_utils::NAME);

        let mut ext_ptrs: Vec<*const i8> = extensions.iter().map(|e| e.as_ptr()).collect();
        let mut flags = vk::InstanceCreateFlags::empty();
        if cfg!(target_os = "macos") && has_ext(ash::khr::portability_enumeration::NAME) {
            ext_ptrs.push(ash::khr::portability_enumeration::NAME.as_ptr());
            ext_ptrs.push(ash::khr::get_physical_device_properties2::NAME.as_ptr());
            flags |= vk::InstanceCreateFlags::ENUMERATE_PORTABILITY_KHR;
        }
        let layer_ptrs: Vec<*const i8> = if validation {
            ext_ptrs.push(ash::ext::debug_utils::NAME.as_ptr());
            vec![VALIDATION_LAYER.as_ptr()]
        } else {
            Vec::new()
        };

        let counters = Box::<Counters>::default();
        let mut messenger_info = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::ERROR | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING,
            )
            .message_type(
                vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                    | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                    | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
            )
            .pfn_user_callback(Some(on_message))
            .user_data(&*counters as *const Counters as *mut c_void);

        let app = vk::ApplicationInfo::default()
            .application_name(c"Terraria")
            .engine_name(c"trs")
            .api_version(api);
        let mut info = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_extension_names(&ext_ptrs)
            .enabled_layer_names(&layer_ptrs)
            .flags(flags);
        if validation {
            // Also catches messages from vkCreateInstance / vkDestroyInstance themselves.
            info = info.push_next(&mut messenger_info);
        }
        let instance =
            unsafe { entry.create_instance(&info, None) }.map_err(|e| fail(format!("create instance: {e}")))?;

        let debug = if validation {
            let loader = ash::ext::debug_utils::Instance::new(&entry, &instance);
            match unsafe { loader.create_debug_utils_messenger(&messenger_info, None) } {
                Ok(m) => Some((loader, m)),
                Err(e) => {
                    unsafe { instance.destroy_instance(None) };
                    return Err(fail(format!("debug messenger: {e}")));
                }
            }
        } else {
            None
        };
        let surface_fn = ash::khr::surface::Instance::new(&entry, &instance);
        // From here on a failure must undo what exists; `Partial` does that on drop.
        let mut partial = Partial { instance: &instance, debug: debug.as_ref(), surface_fn: &surface_fn, surface: None };
        let surface_handle = match surface {
            Some(make) => {
                let s = make(&entry, &instance)?;
                partial.surface = Some(s);
                s
            }
            None => vk::SurfaceKHR::null(),
        };

        let choice = pick_device(&instance, &surface_fn, surface_handle, api)?;
        let priorities = [1.0f32];
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(choice.queue_family)
            .queue_priorities(&priorities)];
        let mut dev_exts: Vec<*const i8> = Vec::new();
        if surface_handle != vk::SurfaceKHR::null() {
            dev_exts.push(ash::khr::swapchain::NAME.as_ptr());
        }
        for e in &choice.extra_extensions {
            dev_exts.push(e.as_ptr());
        }
        let mut dynamic_features = vk::PhysicalDeviceDynamicRenderingFeatures::default().dynamic_rendering(true);
        // Anisotropic filtering (plan 70, 8b3a: vanilla's SamplerState.AnisotropicClamp) is enabled when the device has it.
        // Without it the anisotropic sampler falls back to linear (`max_anisotropy` is `None`).
        let supported = unsafe { instance.get_physical_device_features(choice.physical) };
        let limit = unsafe { instance.get_physical_device_properties(choice.physical) }.limits.max_sampler_anisotropy;
        let steps = unsafe { instance.get_physical_device_queue_family_properties(choice.physical) }[choice.queue_family as usize].timestamp_valid_bits;
        let timestamp_ms = if steps == 0 { 0.0 } else { unsafe { instance.get_physical_device_properties(choice.physical) }.limits.timestamp_period as f64 / 1e6 };
        let anisotropy = supported.sampler_anisotropy == vk::TRUE && limit >= 1.0;
        let features = vk::PhysicalDeviceFeatures::default().sampler_anisotropy(anisotropy);
        let device_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&dev_exts)
            .enabled_features(&features)
            .push_next(&mut dynamic_features);
        let device = unsafe { instance.create_device(choice.physical, &device_info, None) }
            .map_err(|e| fail(format!("create device: {e}")))?;
        let queue = unsafe { device.get_device_queue(choice.queue_family, 0) };
        let dynamic = if choice.core_dynamic {
            DynamicRendering::Core
        } else {
            DynamicRendering::Khr(ash::khr::dynamic_rendering::Device::new(&instance, &device))
        };
        let allocator = match Allocator::new(&AllocatorCreateDesc {
            instance: instance.clone(),
            device: device.clone(),
            physical_device: choice.physical,
            debug_settings: Default::default(),
            buffer_device_address: false,
            allocation_sizes: Default::default(),
        }) {
            Ok(a) => a,
            Err(e) => {
                unsafe { device.destroy_device(None) };
                return Err(fail(format!("allocator: {e}")));
            }
        };
        std::mem::forget(partial);
        Ok(Self {
            _entry: entry,
            instance,
            debug,
            counters,
            surface_fn,
            surface: surface_handle,
            physical: choice.physical,
            device_name: choice.name,
            max_anisotropy: anisotropy.then_some(limit),
            timestamp_ms,
            device,
            queue_family: choice.queue_family,
            queue,
            dynamic,
            allocator: ManuallyDrop::new(allocator),
        })
    }

    pub fn validation_counts(&self) -> (u64, u64) {
        (self.counters.errors.load(Ordering::Relaxed), self.counters.warnings.load(Ordering::Relaxed))
    }

    pub fn validation_on(&self) -> bool {
        self.debug.is_some()
    }

    pub unsafe fn begin_rendering(&self, cmd: vk::CommandBuffer, info: &vk::RenderingInfo<'_>) {
        match &self.dynamic {
            DynamicRendering::Core => self.device.cmd_begin_rendering(cmd, info),
            DynamicRendering::Khr(f) => f.cmd_begin_rendering(cmd, info),
        }
    }

    pub unsafe fn end_rendering(&self, cmd: vk::CommandBuffer) {
        match &self.dynamic {
            DynamicRendering::Core => self.device.cmd_end_rendering(cmd),
            DynamicRendering::Khr(f) => f.cmd_end_rendering(cmd),
        }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            ManuallyDrop::drop(&mut self.allocator);
            self.device.destroy_device(None);
            if self.surface != vk::SurfaceKHR::null() {
                self.surface_fn.destroy_surface(self.surface, None);
            }
            if let Some((loader, m)) = self.debug.take() {
                loader.destroy_debug_utils_messenger(m, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

/// Undoes a half-built instance when `Context::new` fails after creating it.
struct Partial<'a> {
    instance: &'a ash::Instance,
    debug: Option<&'a (ash::ext::debug_utils::Instance, vk::DebugUtilsMessengerEXT)>,
    surface_fn: &'a ash::khr::surface::Instance,
    surface: Option<vk::SurfaceKHR>,
}

impl Drop for Partial<'_> {
    fn drop(&mut self) {
        unsafe {
            if let Some(s) = self.surface {
                self.surface_fn.destroy_surface(s, None);
            }
            if let Some((loader, m)) = self.debug {
                loader.destroy_debug_utils_messenger(*m, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

struct DeviceChoice {
    physical: vk::PhysicalDevice,
    name: String,
    queue_family: u32,
    core_dynamic: bool,
    extra_extensions: Vec<&'static CStr>,
}

/// The first usable device by kind: discrete, then integrated, then anything else. Usable means a queue family with
/// graphics (and present, with a surface), the swapchain extension (with a surface) and dynamic rendering.
fn pick_device(
    instance: &ash::Instance,
    surface_fn: &ash::khr::surface::Instance,
    surface: vk::SurfaceKHR,
    instance_api: u32,
) -> Result<DeviceChoice> {
    let devices = unsafe { instance.enumerate_physical_devices() }.map_err(|e| fail(format!("devices: {e}")))?;
    let mut best: Option<(u32, DeviceChoice)> = None;
    let mut rejected = Vec::new();
    for pd in devices {
        let props = unsafe { instance.get_physical_device_properties(pd) };
        let name = props.device_name_as_c_str().map(|c| c.to_string_lossy().into_owned()).unwrap_or_default();
        match check_device(instance, surface_fn, surface, instance_api, pd, &props) {
            Ok((queue_family, core_dynamic, extra_extensions)) => {
                let rank = match props.device_type {
                    vk::PhysicalDeviceType::DISCRETE_GPU => 0,
                    vk::PhysicalDeviceType::INTEGRATED_GPU => 1,
                    vk::PhysicalDeviceType::VIRTUAL_GPU => 2,
                    _ => 3,
                };
                if best.as_ref().is_none_or(|(r, _)| rank < *r) {
                    best = Some((rank, DeviceChoice { physical: pd, name, queue_family, core_dynamic, extra_extensions }));
                }
            }
            Err(why) => rejected.push(format!("{name}: {why}")),
        }
    }
    best.map(|(_, c)| c).ok_or_else(|| {
        fail(format!("no usable Vulkan device ({})", if rejected.is_empty() { "none found".into() } else { rejected.join("; ") }))
    })
}

fn check_device(
    instance: &ash::Instance,
    surface_fn: &ash::khr::surface::Instance,
    surface: vk::SurfaceKHR,
    instance_api: u32,
    pd: vk::PhysicalDevice,
    props: &vk::PhysicalDeviceProperties,
) -> std::result::Result<(u32, bool, Vec<&'static CStr>), String> {
    let api = props.api_version.min(instance_api);
    if api < vk::API_VERSION_1_1 {
        return Err("Vulkan 1.1 required".into());
    }
    let exts = unsafe { instance.enumerate_device_extension_properties(pd) }.map_err(|e| e.to_string())?;
    let has = |n: &CStr| exts.iter().any(|e| e.extension_name_as_c_str() == Ok(n));
    let mut extra = Vec::new();
    if surface != vk::SurfaceKHR::null() && !has(ash::khr::swapchain::NAME) {
        return Err("no swapchain extension".into());
    }
    let core_dynamic = api >= vk::API_VERSION_1_3;
    if !core_dynamic {
        if !has(ash::khr::dynamic_rendering::NAME) {
            return Err("no dynamic rendering (Vulkan 1.3 or VK_KHR_dynamic_rendering)".into());
        }
        extra.push(ash::khr::dynamic_rendering::NAME);
        if api < vk::API_VERSION_1_2 {
            // VK_KHR_dynamic_rendering's own requirements, core from 1.2.
            extra.push(ash::khr::depth_stencil_resolve::NAME);
            extra.push(ash::khr::create_renderpass2::NAME);
        }
    }
    if has(ash::khr::portability_subset::NAME) {
        extra.push(ash::khr::portability_subset::NAME);
    }
    let mut dynamic = vk::PhysicalDeviceDynamicRenderingFeatures::default();
    let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut dynamic);
    unsafe { instance.get_physical_device_features2(pd, &mut features) };
    if dynamic.dynamic_rendering == vk::FALSE {
        return Err("dynamic rendering not supported".into());
    }
    let families = unsafe { instance.get_physical_device_queue_family_properties(pd) };
    for (i, f) in families.iter().enumerate() {
        if !f.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
            continue;
        }
        if surface != vk::SurfaceKHR::null() {
            let present = unsafe { surface_fn.get_physical_device_surface_support(pd, i as u32, surface) }.unwrap_or(false);
            if !present {
                continue;
            }
        }
        return Ok((i as u32, core_dynamic, extra));
    }
    Err("no graphics queue that can present".into())
}

unsafe extern "system" fn on_message(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _types: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    user: *mut c_void,
) -> vk::Bool32 {
    let counters = &*(user as *const Counters);
    let level = if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        counters.errors.fetch_add(1, Ordering::Relaxed);
        "ERROR"
    } else {
        counters.warnings.fetch_add(1, Ordering::Relaxed);
        "WARNING"
    };
    let message = if data.is_null() || (*data).p_message.is_null() {
        "(no message)".into()
    } else {
        CStr::from_ptr((*data).p_message).to_string_lossy()
    };
    eprintln!("[vulkan] {level}: {message}");
    vk::FALSE
}
