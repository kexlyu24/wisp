//! GPU Dual Kawase backdrop blur + tint pipeline (`backdrop_blur.wgsl`).
//! Sub-millisecond Dual Kawase GPU blur with zero per-frame texture allocations.
#![allow(dead_code)]

use crate::gpu::GpuContext;

const BLUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
const MAX_PASSES: usize = 6;

#[repr(C)]
#[derive(Clone, Copy)]
struct BlurUniforms {
    texel_size: [f32; 2],
    offset: f32,
    opacity: f32,
    tint_rgb: [f32; 3],
    pass_mode: u32,
}

impl BlurUniforms {
    fn as_bytes(&self) -> &[u8] {
        unsafe {
            std::slice::from_raw_parts(
                (self as *const Self).cast::<u8>(),
                std::mem::size_of::<Self>(),
            )
        }
    }
}

struct MipLevel {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
}

impl MipLevel {
    fn new(device: &wgpu::Device, label: &str, width: u32, height: u32, copy_src: bool) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        let mut usage = wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_DST;
        if copy_src {
            usage |= wgpu::TextureUsages::COPY_SRC;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: BLUR_FORMAT,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            texture,
            view,
            width: w,
            height: h,
        }
    }
}

/// Manages the raw backdrop upload texture, Dual Kawase mip chain, and final tinted output texture.
pub(crate) struct BackdropGpu {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pass_uniforms: [wgpu::Buffer; MAX_PASSES],
    raw: MipLevel,
    mip1: MipLevel,
    mip2: MipLevel,
    mip3: MipLevel,
    up2: MipLevel,
    up1: MipLevel,
    output: MipLevel,
    has_raw: bool,
}

impl BackdropGpu {
    pub fn new(gpu: &GpuContext, width: u32, height: u32) -> Self {
        let shader = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("backdrop_blur_wgsl"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/backdrop_blur.wgsl").into()),
            });

        let bgl = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("backdrop_blur_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("backdrop_blur_layout"),
                bind_group_layouts: &[Some(&bgl)],
                immediate_size: 0,
            });

        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("backdrop_blur_pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: BLUR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("backdrop_linear_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let pass_uniforms = std::array::from_fn(|i| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(if i == 0 {
                    "backdrop_u0"
                } else {
                    "backdrop_u_pass"
                }),
                size: std::mem::size_of::<BlurUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });

        let (raw, mip1, mip2, mip3, up2, up1, output) = create_chain(&gpu.device, width, height);

        Self {
            pipeline,
            bgl,
            sampler,
            pass_uniforms,
            raw,
            mip1,
            mip2,
            mip3,
            up2,
            up1,
            output,
            has_raw: false,
        }
    }

    pub fn resize(&mut self, gpu: &GpuContext, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.output.width == w && self.output.height == h {
            return;
        }
        let (raw, mip1, mip2, mip3, up2, up1, output) = create_chain(&gpu.device, w, h);
        self.raw = raw;
        self.mip1 = mip1;
        self.mip2 = mip2;
        self.mip3 = mip3;
        self.up2 = up2;
        self.up1 = up1;
        self.output = output;
        self.has_raw = false;
    }

    pub fn has_frame(&self) -> bool {
        self.has_raw
    }

    pub fn clear_frame(&mut self) {
        self.has_raw = false;
    }

    /// Uploads tightly-packed BGRA8 pixels (`w * h * 4` bytes) into `raw`.
    pub fn upload_raw_bgra(&mut self, gpu: &GpuContext, bgra: &[u8], w: u32, h: u32) {
        if w == 0 || h == 0 || bgra.len() < (w as usize * h as usize * 4) {
            return;
        }
        if self.raw.width != w || self.raw.height != h {
            self.resize(gpu, w, h);
        }
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.raw.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &bgra[..w as usize * h as usize * 4],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.has_raw = true;
    }

    /// Runs the Dual Kawase blur chain + style tint/opacity into `self.output`.
    /// `tint_srgb` holds `[r, g, b]` in `0.0..=1.0` sRGB; converted to linear for `Bgra8UnormSrgb`.
    /// When `is_image` is true (`bg_style == 4`), `opacity` acts as a brightness multiplier (`0.7..=1.0`)
    /// rather than blending toward `tint_rgb`, and blur is preserved even at `opacity == 1.0`.
    pub fn render_blur(
        &self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        blur_px: u32,
        tint_srgb: [f32; 3],
        opacity: f32,
        is_image: bool,
    ) {
        let tint_lin = [
            srgb_to_linear(tint_srgb[0]),
            srgb_to_linear(tint_srgb[1]),
            srgb_to_linear(tint_srgb[2]),
        ];
        let op = opacity.clamp(0.0, 1.0);

        if blur_px == 0 || (!is_image && op >= 0.999) {
            self.run_pass(
                gpu,
                enc,
                0,
                &self.raw,
                &self.output,
                BlurUniforms {
                    texel_size: [1.0 / self.raw.width as f32, 1.0 / self.raw.height as f32],
                    offset: 1.0,
                    opacity: op,
                    tint_rgb: tint_lin,
                    pass_mode: if is_image { 5 } else { 3 },
                },
            );
            return;
        }

        // Map 1..=30 px cleanly across 1..=3 Dual Kawase pyramid levels with smooth offset scaling.
        let levels = if blur_px <= 4 {
            1
        } else if blur_px <= 12 {
            2
        } else {
            3
        };
        let offset = match levels {
            1 => 0.5 + (blur_px as f32) * 0.45,
            2 => 0.75 + ((blur_px - 4) as f32) * 0.28,
            _ => 1.0 + ((blur_px - 12) as f32) * 0.16,
        };

        let mut u_idx = 0usize;
        // Downsample passes
        self.run_pass(
            gpu,
            enc,
            u_idx,
            &self.raw,
            &self.mip1,
            BlurUniforms {
                texel_size: [1.0 / self.raw.width as f32, 1.0 / self.raw.height as f32],
                offset,
                opacity: 0.0,
                tint_rgb: tint_lin,
                pass_mode: 0,
            },
        );
        u_idx += 1;

        if levels >= 2 {
            self.run_pass(
                gpu,
                enc,
                u_idx,
                &self.mip1,
                &self.mip2,
                BlurUniforms {
                    texel_size: [1.0 / self.mip1.width as f32, 1.0 / self.mip1.height as f32],
                    offset,
                    opacity: 0.0,
                    tint_rgb: tint_lin,
                    pass_mode: 0,
                },
            );
            u_idx += 1;
        }

        if levels >= 3 {
            self.run_pass(
                gpu,
                enc,
                u_idx,
                &self.mip2,
                &self.mip3,
                BlurUniforms {
                    texel_size: [1.0 / self.mip2.width as f32, 1.0 / self.mip2.height as f32],
                    offset,
                    opacity: 0.0,
                    tint_rgb: tint_lin,
                    pass_mode: 0,
                },
            );
            u_idx += 1;
        }

        // Upsample passes (final upsample writes `self.output` with tint & opacity)
        let final_mode = if is_image { 4 } else { 2 };
        if levels == 3 {
            self.run_pass(
                gpu,
                enc,
                u_idx,
                &self.mip3,
                &self.up2,
                BlurUniforms {
                    texel_size: [1.0 / self.mip3.width as f32, 1.0 / self.mip3.height as f32],
                    offset,
                    opacity: 0.0,
                    tint_rgb: tint_lin,
                    pass_mode: 1,
                },
            );
            u_idx += 1;
            self.run_pass(
                gpu,
                enc,
                u_idx,
                &self.up2,
                &self.up1,
                BlurUniforms {
                    texel_size: [1.0 / self.up2.width as f32, 1.0 / self.up2.height as f32],
                    offset,
                    opacity: 0.0,
                    tint_rgb: tint_lin,
                    pass_mode: 1,
                },
            );
            u_idx += 1;
            self.run_pass(
                gpu,
                enc,
                u_idx,
                &self.up1,
                &self.output,
                BlurUniforms {
                    texel_size: [1.0 / self.up1.width as f32, 1.0 / self.up1.height as f32],
                    offset,
                    opacity: op,
                    tint_rgb: tint_lin,
                    pass_mode: final_mode,
                },
            );
        } else if levels == 2 {
            self.run_pass(
                gpu,
                enc,
                u_idx,
                &self.mip2,
                &self.up1,
                BlurUniforms {
                    texel_size: [1.0 / self.mip2.width as f32, 1.0 / self.mip2.height as f32],
                    offset,
                    opacity: 0.0,
                    tint_rgb: tint_lin,
                    pass_mode: 1,
                },
            );
            u_idx += 1;
            self.run_pass(
                gpu,
                enc,
                u_idx,
                &self.up1,
                &self.output,
                BlurUniforms {
                    texel_size: [1.0 / self.up1.width as f32, 1.0 / self.up1.height as f32],
                    offset,
                    opacity: op,
                    tint_rgb: tint_lin,
                    pass_mode: final_mode,
                },
            );
        } else {
            self.run_pass(
                gpu,
                enc,
                u_idx,
                &self.mip1,
                &self.output,
                BlurUniforms {
                    texel_size: [1.0 / self.mip1.width as f32, 1.0 / self.mip1.height as f32],
                    offset,
                    opacity: op,
                    tint_rgb: tint_lin,
                    pass_mode: final_mode,
                },
            );
        }
    }

    fn run_pass(
        &self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        uniform_idx: usize,
        src: &MipLevel,
        dst: &MipLevel,
        uniforms: BlurUniforms,
    ) {
        let ubuf = &self.pass_uniforms[uniform_idx];
        gpu.queue.write_buffer(ubuf, 0, uniforms.as_bytes());
        let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("backdrop_blur_bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&src.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: ubuf.as_entire_binding(),
                },
            ],
        });
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("backdrop_blur_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &dst.view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        });
        rp.set_pipeline(&self.pipeline);
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..3, 0..1);
    }

    pub fn output_view(&self) -> &wgpu::TextureView {
        &self.output.view
    }

    pub fn output_texture(&self) -> &wgpu::Texture {
        &self.output.texture
    }
}

fn create_chain(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (
    MipLevel,
    MipLevel,
    MipLevel,
    MipLevel,
    MipLevel,
    MipLevel,
    MipLevel,
) {
    let w = width.max(1);
    let h = height.max(1);
    let w2 = (w / 2).max(1);
    let h2 = (h / 2).max(1);
    let w4 = (w / 4).max(1);
    let h4 = (h / 4).max(1);
    let w8 = (w / 8).max(1);
    let h8 = (h / 8).max(1);
    (
        MipLevel::new(device, "backdrop_raw", w, h, false),
        MipLevel::new(device, "backdrop_mip1", w2, h2, false),
        MipLevel::new(device, "backdrop_mip2", w4, h4, false),
        MipLevel::new(device, "backdrop_mip3", w8, h8, false),
        MipLevel::new(device, "backdrop_up2", w4, h4, false),
        MipLevel::new(device, "backdrop_up1", w2, h2, false),
        MipLevel::new(device, "backdrop_out", w, h, true),
    )
}

pub(crate) fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::surface::readback_texture_bgra;

    fn local_contrast(bgra: &[u8], w: usize, h: usize) -> f64 {
        let mut sum = 0.0;
        let mut count = 0usize;
        for y in 4..h - 4 {
            for x in 4..w - 5 {
                let a = bgra[(y * w + x) * 4] as f64;
                let b = bgra[(y * w + x + 1) * 4] as f64;
                sum += (a - b).abs();
                count += 1;
            }
        }
        sum / count.max(1) as f64
    }

    #[test]
    fn backdrop_kawase_blur_softens_checkerboard_and_respects_100_percent_opacity() {
        let gpu = GpuContext::new().expect("wgpu device");
        let (w, h) = (64u32, 64u32);
        let mut bg = BackdropGpu::new(&gpu, w, h);

        // 4x4 high-contrast black/white checkerboard in BGRA.
        let mut raw = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let v = if ((x / 4) + (y / 4)) % 2 == 0 { 255 } else { 0 };
                let i = (y * w as usize + x) * 4;
                raw[i] = v;
                raw[i + 1] = v;
                raw[i + 2] = v;
                raw[i + 3] = 255;
            }
        }
        let src_contrast = local_contrast(&raw, w as usize, h as usize);
        bg.upload_raw_bgra(&gpu, &raw, w, h);

        // blur = 1 px softens edges compared to sharp checkerboard.
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        bg.render_blur(&gpu, &mut enc, 1, [0.0, 0.0, 0.0], 0.0, false);
        gpu.queue.submit(Some(enc.finish()));
        let blur1 = readback_texture_bgra(&gpu, bg.output_texture(), w, h);
        let c1 = local_contrast(&blur1, w as usize, h as usize);
        assert!(
            c1 < src_contrast * 0.85,
            "blur=1 must soften checkerboard (src={src_contrast:.2}, blur1={c1:.2})"
        );

        // blur = 16 px softens significantly further.
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        bg.render_blur(&gpu, &mut enc, 16, [0.0, 0.0, 0.0], 0.0, false);
        gpu.queue.submit(Some(enc.finish()));
        let blur16 = readback_texture_bgra(&gpu, bg.output_texture(), w, h);
        let c16 = local_contrast(&blur16, w as usize, h as usize);
        assert!(
            c16 < c1 * 0.5,
            "blur=16 must soften more than blur=1 (blur1={c1:.2}, blur16={c16:.2})"
        );

        // Glass opacity = 1.0 fills solid tint_rgb.
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        bg.render_blur(&gpu, &mut enc, 16, [0.2, 0.4, 0.8], 1.0, false);
        gpu.queue.submit(Some(enc.finish()));
        let solid = readback_texture_bgra(&gpu, bg.output_texture(), w, h);
        let mid = (32 * 64 + 32) * 4;
        assert!((solid[mid] as i32 - 204).abs() <= 2); // B ~ 0.8
        assert!((solid[mid + 1] as i32 - 102).abs() <= 2); // G ~ 0.4
        assert!((solid[mid + 2] as i32 - 51).abs() <= 2); // R ~ 0.2
        assert_eq!(solid[mid + 3], 255);

        // Image mode at 100% opacity keeps wallpaper bright (not solid black!) and still blurs when blur > 0.
        let white_img = vec![255u8; (w * h * 4) as usize];
        bg.upload_raw_bgra(&gpu, &white_img, w, h);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        bg.render_blur(&gpu, &mut enc, 8, [0.0, 0.0, 0.0], 1.0, true);
        gpu.queue.submit(Some(enc.finish()));
        let img100 = readback_texture_bgra(&gpu, bg.output_texture(), w, h);
        assert!(img100[mid] >= 250 && img100[mid + 1] >= 250 && img100[mid + 2] >= 250);

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        bg.render_blur(&gpu, &mut enc, 0, [0.0, 0.0, 0.0], 0.7, true);
        gpu.queue.submit(Some(enc.finish()));
        let img70 = readback_texture_bgra(&gpu, bg.output_texture(), w, h);
        assert!(img70[mid] < img100[mid] && img70[mid] > 180);
    }
}
