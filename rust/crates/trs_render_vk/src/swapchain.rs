//! The swapchain: created for the drawable size, rebuilt on out-of-date, suboptimal and resize.

use ash::vk;

use crate::context::Context;
use crate::{fail, Result};

pub(crate) struct Swapchain {
    pub loader: ash::khr::swapchain::Device,
    pub raw: vk::SwapchainKHR,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub images: Vec<vk::Image>,
    pub views: Vec<vk::ImageView>,
    /// One per image: an image's semaphore is only reused once that image comes back from the presentation engine.
    pub render_finished: Vec<vk::Semaphore>,
}

impl Swapchain {
    pub fn new(ctx: &Context, size: (u32, u32), vsync: bool, old: Option<&Swapchain>) -> Result<Self> {
        let loader = match old {
            Some(o) => o.loader.clone(),
            None => ash::khr::swapchain::Device::new(&ctx.instance, &ctx.device),
        };
        let caps = unsafe { ctx.surface_fn.get_physical_device_surface_capabilities(ctx.physical, ctx.surface) }
            .map_err(|e| fail(format!("surface capabilities: {e}")))?;
        let formats = unsafe { ctx.surface_fn.get_physical_device_surface_formats(ctx.physical, ctx.surface) }
            .map_err(|e| fail(format!("surface formats: {e}")))?;
        let modes = unsafe { ctx.surface_fn.get_physical_device_surface_present_modes(ctx.physical, ctx.surface) }
            .map_err(|e| fail(format!("present modes: {e}")))?;
        let format = choose_format(&formats).ok_or_else(|| fail("the surface offers no formats"))?;
        let present_mode = choose_present_mode(&modes, vsync);
        let extent = choose_extent(&caps, size);
        let mut count = caps.min_image_count + 1;
        if caps.max_image_count > 0 {
            count = count.min(caps.max_image_count);
        }
        let alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::INHERIT,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
        ]
        .into_iter()
        .find(|a| caps.supported_composite_alpha.contains(*a))
        .unwrap_or(vk::CompositeAlphaFlagsKHR::OPAQUE);
        let mut usage = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        // Screenshots and frame comparisons (steps 5-7) copy from the swapchain image when the surface allows it.
        if caps.supported_usage_flags.contains(vk::ImageUsageFlags::TRANSFER_SRC) {
            usage |= vk::ImageUsageFlags::TRANSFER_SRC;
        }
        let transform = if caps.supported_transforms.contains(vk::SurfaceTransformFlagsKHR::IDENTITY) {
            vk::SurfaceTransformFlagsKHR::IDENTITY
        } else {
            caps.current_transform
        };
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(ctx.surface)
            .min_image_count(count)
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(usage)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(transform)
            .composite_alpha(alpha)
            .present_mode(present_mode)
            .clipped(true)
            .old_swapchain(old.map_or(vk::SwapchainKHR::null(), |o| o.raw));
        let raw = unsafe { loader.create_swapchain(&info, None) }.map_err(|e| fail(format!("create swapchain: {e}")))?;
        let images = unsafe { loader.get_swapchain_images(raw) }.map_err(|e| fail(format!("swapchain images: {e}")))?;
        let mut this = Self {
            loader,
            raw,
            format: format.format,
            extent,
            images: Vec::new(),
            views: Vec::new(),
            render_finished: Vec::new(),
        };
        for &image in &images {
            let view = match crate::color_view(ctx, image, format.format) {
                Ok(v) => v,
                Err(e) => {
                    this.destroy(ctx);
                    return Err(e);
                }
            };
            this.views.push(view);
            let sem = unsafe { ctx.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }
                .map_err(|e| fail(format!("semaphore: {e}")));
            match sem {
                Ok(s) => this.render_finished.push(s),
                Err(e) => {
                    this.destroy(ctx);
                    return Err(e);
                }
            }
        }
        this.images = images;
        Ok(this)
    }

    /// The caller has waited for the device to be idle.
    pub fn destroy(&mut self, ctx: &Context) {
        unsafe {
            for s in self.render_finished.drain(..) {
                ctx.device.destroy_semaphore(s, None);
            }
            for v in self.views.drain(..) {
                ctx.device.destroy_image_view(v, None);
            }
            if self.raw != vk::SwapchainKHR::null() {
                self.loader.destroy_swapchain(self.raw, None);
                self.raw = vk::SwapchainKHR::null();
            }
        }
        self.images.clear();
    }
}

/// UNORM before SRGB: vanilla (XNA) writes its colours to the back buffer as they are, with no linear-to-sRGB
/// conversion, so an SRGB target would brighten every colour (PLATFORM_ARCHITECTURE.md §6: keep vanilla's look).
pub(crate) fn choose_format(formats: &[vk::SurfaceFormatKHR]) -> Option<vk::SurfaceFormatKHR> {
    const PREFERRED: [vk::Format; 4] =
        [vk::Format::B8G8R8A8_UNORM, vk::Format::R8G8B8A8_UNORM, vk::Format::B8G8R8A8_SRGB, vk::Format::R8G8B8A8_SRGB];
    for want in PREFERRED {
        if let Some(f) =
            formats.iter().find(|f| f.format == want && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR)
        {
            return Some(*f);
        }
    }
    // A surface that reports UNDEFINED lets us pick.
    if formats.len() == 1 && formats[0].format == vk::Format::UNDEFINED {
        return Some(vk::SurfaceFormatKHR {
            format: vk::Format::B8G8R8A8_UNORM,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
        });
    }
    formats.first().copied()
}

/// FIFO (always available) with vsync; without it MAILBOX, then IMMEDIATE, then FIFO.
pub(crate) fn choose_present_mode(modes: &[vk::PresentModeKHR], vsync: bool) -> vk::PresentModeKHR {
    if !vsync {
        for want in [vk::PresentModeKHR::MAILBOX, vk::PresentModeKHR::IMMEDIATE] {
            if modes.contains(&want) {
                return want;
            }
        }
    }
    vk::PresentModeKHR::FIFO
}

/// The surface's own extent when it has one; otherwise the drawable size, clamped to what the surface allows.
pub(crate) fn choose_extent(caps: &vk::SurfaceCapabilitiesKHR, size: (u32, u32)) -> vk::Extent2D {
    if caps.current_extent.width != u32::MAX {
        return caps.current_extent;
    }
    vk::Extent2D {
        width: size.0.clamp(caps.min_image_extent.width, caps.max_image_extent.width),
        height: size.1.clamp(caps.min_image_extent.height, caps.max_image_extent.height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(format: vk::Format) -> vk::SurfaceFormatKHR {
        vk::SurfaceFormatKHR { format, color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR }
    }

    #[test]
    fn unorm_is_preferred_over_srgb() {
        let got = choose_format(&[f(vk::Format::B8G8R8A8_SRGB), f(vk::Format::B8G8R8A8_UNORM)]).unwrap();
        assert_eq!(got.format, vk::Format::B8G8R8A8_UNORM);
        let got = choose_format(&[f(vk::Format::R8G8B8A8_SRGB), f(vk::Format::R8G8B8A8_UNORM)]).unwrap();
        assert_eq!(got.format, vk::Format::R8G8B8A8_UNORM);
        let got = choose_format(&[f(vk::Format::UNDEFINED)]).unwrap();
        assert_eq!(got.format, vk::Format::B8G8R8A8_UNORM);
        let got = choose_format(&[f(vk::Format::A2B10G10R10_UNORM_PACK32)]).unwrap();
        assert_eq!(got.format, vk::Format::A2B10G10R10_UNORM_PACK32);
        assert!(choose_format(&[]).is_none());
    }

    #[test]
    fn present_mode_follows_vsync() {
        let all = [vk::PresentModeKHR::FIFO, vk::PresentModeKHR::IMMEDIATE, vk::PresentModeKHR::MAILBOX];
        assert_eq!(choose_present_mode(&all, true), vk::PresentModeKHR::FIFO);
        assert_eq!(choose_present_mode(&all, false), vk::PresentModeKHR::MAILBOX);
        assert_eq!(choose_present_mode(&all[..2], false), vk::PresentModeKHR::IMMEDIATE);
        assert_eq!(choose_present_mode(&all[..1], false), vk::PresentModeKHR::FIFO);
    }

    #[test]
    fn extent_uses_the_surface_or_clamps() {
        let mut caps = vk::SurfaceCapabilitiesKHR {
            current_extent: vk::Extent2D { width: 800, height: 600 },
            min_image_extent: vk::Extent2D { width: 1, height: 1 },
            max_image_extent: vk::Extent2D { width: 4096, height: 4096 },
            ..Default::default()
        };
        assert_eq!(choose_extent(&caps, (1920, 1080)), vk::Extent2D { width: 800, height: 600 });
        caps.current_extent = vk::Extent2D { width: u32::MAX, height: u32::MAX };
        assert_eq!(choose_extent(&caps, (1920, 1080)), vk::Extent2D { width: 1920, height: 1080 });
        assert_eq!(choose_extent(&caps, (9000, 0)), vk::Extent2D { width: 4096, height: 1 });
    }
}
