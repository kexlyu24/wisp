//! DirectComposition premultiplied-alpha swapchain host (`WS_EX_NOREDIRECTIONBITMAP`) with
//! transparent offscreen `wgpu::Texture` fallback for headless Windows CI (WARP) and `--smoke-test`.
#![allow(dead_code)]

use std::ffi::c_void;
use std::sync::mpsc;

use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};

use crate::gpu::GpuContext;

pub(crate) const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;

/// Active presentation target for one Win32 window.
pub(crate) enum SurfaceHost {
    DirectComposition {
        dcomp_device: IDCompositionDevice,
        _dcomp_target: IDCompositionTarget,
        _dcomp_visual: IDCompositionVisual,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
    },
    Offscreen {
        texture: wgpu::Texture,
        view: wgpu::TextureView,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    },
}

/// Acquired frame handle for a single render pass.
pub(crate) enum FrameTarget {
    Surface {
        texture: wgpu::SurfaceTexture,
        view: wgpu::TextureView,
    },
    Offscreen {
        view: wgpu::TextureView,
    },
}

impl FrameTarget {
    pub fn view(&self) -> &wgpu::TextureView {
        match self {
            FrameTarget::Surface { view, .. } | FrameTarget::Offscreen { view } => view,
        }
    }
}

impl SurfaceHost {
    /// Creates a DirectComposition premultiplied-alpha swapchain bound to `hwnd`, automatically
    /// falling back to `SurfaceHost::Offscreen` when `prefer_offscreen`, on WARP software adapters,
    /// or if DirectComposition initialization fails.
    pub fn new_for_hwnd(
        gpu: &GpuContext,
        hwnd: *mut c_void,
        width: u32,
        height: u32,
        prefer_offscreen: bool,
    ) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);
        if prefer_offscreen || gpu.is_warp || hwnd.is_null() {
            return Ok(Self::new_offscreen(gpu, w, h));
        }

        match Self::try_direct_composition(gpu, hwnd, w, h) {
            Ok(host) => Ok(host),
            Err(_) => Ok(Self::new_offscreen(gpu, w, h)),
        }
    }

    fn try_direct_composition(
        gpu: &GpuContext,
        hwnd: *mut c_void,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        unsafe {
            let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(None)
                .map_err(|e| format!("DCompositionCreateDevice failed: {e}"))?;
            let dcomp_target = dcomp_device
                .CreateTargetForHwnd(HWND(hwnd), true)
                .map_err(|e| format!("CreateTargetForHwnd failed: {e}"))?;
            let dcomp_visual = dcomp_device
                .CreateVisual()
                .map_err(|e| format!("CreateVisual failed: {e}"))?;
            dcomp_target
                .SetRoot(&dcomp_visual)
                .map_err(|e| format!("SetRoot failed: {e}"))?;

            let target = wgpu::SurfaceTargetUnsafe::CompositionVisual(dcomp_visual.as_raw());
            let surface = gpu
                .instance
                .create_surface_unsafe(target)
                .map_err(|e| format!("create_surface_unsafe failed: {e}"))?;

            let caps = surface.get_capabilities(&gpu.adapter);
            let format = if caps.formats.contains(&TARGET_FORMAT) {
                TARGET_FORMAT
            } else {
                caps.formats
                    .first()
                    .copied()
                    .ok_or_else(|| "surface has no supported formats".to_string())?
            };
            let alpha_mode = if caps
                .alpha_modes
                .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
            {
                wgpu::CompositeAlphaMode::PreMultiplied
            } else {
                caps.alpha_modes
                    .first()
                    .copied()
                    .unwrap_or(wgpu::CompositeAlphaMode::Auto)
            };

            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width,
                height,
                present_mode: wgpu::PresentMode::AutoVsync,
                desired_maximum_frame_latency: 2,
                alpha_mode,
                view_formats: vec![],
                color_space: Default::default(),
            };
            surface.configure(&gpu.device, &config);
            dcomp_device
                .Commit()
                .map_err(|e| format!("DComposition Commit failed: {e}"))?;

            Ok(Self::DirectComposition {
                dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                surface,
                config,
            })
        }
    }

    /// Creates an offscreen premultiplied-alpha render target with `COPY_SRC` for headless WARP
    /// rendering and pixel readback verification.
    pub fn new_offscreen(gpu: &GpuContext, width: u32, height: u32) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        let (texture, view) = create_offscreen_texture(&gpu.device, w, h, TARGET_FORMAT);
        Self::Offscreen {
            texture,
            view,
            width: w,
            height: h,
            format: TARGET_FORMAT,
        }
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        match self {
            Self::DirectComposition { config, .. } => config.format,
            Self::Offscreen { format, .. } => *format,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        match self {
            Self::DirectComposition { config, .. } => (config.width, config.height),
            Self::Offscreen { width, height, .. } => (*width, *height),
        }
    }

    pub fn is_offscreen(&self) -> bool {
        matches!(self, Self::Offscreen { .. })
    }

    pub fn resize(&mut self, gpu: &GpuContext, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        match self {
            Self::DirectComposition {
                dcomp_device,
                surface,
                config,
                ..
            } => {
                if config.width == w && config.height == h {
                    return;
                }
                config.width = w;
                config.height = h;
                surface.configure(&gpu.device, config);
                unsafe {
                    let _ = dcomp_device.Commit();
                }
            }
            Self::Offscreen {
                texture,
                view,
                width: cur_w,
                height: cur_h,
                format,
            } => {
                if *cur_w == w && *cur_h == h {
                    return;
                }
                let (next_tex, next_view) = create_offscreen_texture(&gpu.device, w, h, *format);
                *texture = next_tex;
                *view = next_view;
                *cur_w = w;
                *cur_h = h;
            }
        }
    }

    /// Acquires the next frame target. Returns `Ok(None)` when the surface is transiently occluded
    /// or timed out (caller skips this frame cleanly).
    pub fn begin_frame(&mut self, gpu: &GpuContext) -> Result<Option<FrameTarget>, String> {
        match self {
            Self::DirectComposition {
                surface, config, ..
            } => match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(texture) => {
                    let view = texture
                        .texture
                        .create_view(&wgpu::TextureViewDescriptor::default());
                    Ok(Some(FrameTarget::Surface { texture, view }))
                }
                wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                    surface.configure(&gpu.device, config);
                    let view = texture
                        .texture
                        .create_view(&wgpu::TextureViewDescriptor::default());
                    Ok(Some(FrameTarget::Surface { texture, view }))
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    Ok(None)
                }
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    surface.configure(&gpu.device, config);
                    Ok(None)
                }
                wgpu::CurrentSurfaceTexture::Validation => {
                    Err("wgpu surface validation error".to_string())
                }
            },
            Self::Offscreen { view, .. } => Ok(Some(FrameTarget::Offscreen { view: view.clone() })),
        }
    }

    /// Presents the frame and commits the DirectComposition visual tree.
    pub fn present(&self, gpu: &GpuContext, frame: FrameTarget) {
        if let FrameTarget::Surface { texture, .. } = frame {
            gpu.queue.present(texture);
            if let Self::DirectComposition { dcomp_device, .. } = self {
                unsafe {
                    let _ = dcomp_device.Commit();
                }
            }
        }
    }

    /// Reads back BGRA pixel bytes from an `Offscreen` target (used by headless WARP tests and
    /// `--smoke-test` frame verification).
    pub fn readback_bgra(&self, gpu: &GpuContext) -> Option<Vec<u8>> {
        let Self::Offscreen {
            texture,
            width,
            height,
            ..
        } = self
        else {
            return None;
        };
        Some(readback_texture_bgra(gpu, texture, *width, *height))
    }
}

fn create_offscreen_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("wisp_offscreen_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Copies a 2D `COPY_SRC` 4-bpp texture synchronously into a tightly-packed `w * h * 4` byte Vec.
pub(crate) fn readback_texture_bgra(
    gpu: &GpuContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded_bpr = width * 4;
    let padded_bpr = unpadded_bpr.div_ceil(align) * align;
    let buf_size = (padded_bpr * height) as u64;

    let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("wisp_readback_staging"),
        size: buf_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut enc = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("wisp_readback_encoder"),
        });
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bpr),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit(Some(enc.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    rx.recv()
        .expect("map_async callback dropped")
        .expect("staging buffer map_async failed");

    let mapped = slice.get_mapped_range().expect("get_mapped_range failed");
    let mut out = Vec::with_capacity((unpadded_bpr * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_bpr as usize;
        out.extend_from_slice(&mapped[start..start + unpadded_bpr as usize]);
    }
    drop(mapped);
    staging.unmap();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::GpuContext;

    #[test]
    fn gpu_context_and_offscreen_fallback_render_on_warp() {
        let gpu = GpuContext::new().expect("wgpu device (DX12 or WARP) must initialize");
        let mut host = SurfaceHost::new_offscreen(&gpu, 64, 32);
        let frame = host
            .begin_frame(&gpu)
            .expect("begin_frame")
            .expect("offscreen frame");
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let _rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear_test"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.view(),
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.0,
                            g: 0.5,
                            b: 1.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            });
        }
        gpu.queue.submit(Some(enc.finish()));
        host.present(&gpu, frame);
        let bytes = host.readback_bgra(&gpu).expect("offscreen readback");
        assert_eq!(bytes.len(), 64 * 32 * 4);
        assert_eq!(bytes[3], 255); // opaque alpha
        assert!(bytes[0] > 200); // high blue channel in BGRA
    }
}
