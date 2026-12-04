//! Analytical SDF silhouette composite pass (`silhouette.wgsl`) for Classic Notch,
//! Floating Island + detached circular side bubbles, and the standalone Settings popup.
#![allow(dead_code)]

use crate::gpu::backdrop::srgb_to_linear;
use crate::gpu::GpuContext;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct SilhouetteUniforms {
    /// `[canvas_w_px, canvas_h_px, scale, use_island (0.0 | 1.0)]`
    pub canvas_scale_mode: [f32; 4],
    /// `[pill_x_px, pill_y_px, pill_w_px, pill_h_px]`
    pub pill_rect: [f32; 4],
    /// `[top_r_px, bot_r_px, shoulder_r_px, progress]`
    pub pill_radii: [f32; 4],
    /// `[cx_px, cy_px, r_px, alpha]`
    pub bubble_l: [f32; 4],
    /// `[cx_px, cy_px, r_px, alpha]`
    pub bubble_r: [f32; 4],
    /// `[bg_mode (0=solid, 1=backdrop_tex, 2=translucent), l_hover, r_hover, 0.0]`
    pub bg_params: [f32; 4],
    /// Linear premultiplied solid/fallback background RGBA.
    pub bg_color_premul: [f32; 4],
}

impl SilhouetteUniforms {
    /// Helper to construct linear premultiplied RGBA from straight sRGB `0..=255` and alpha `0..=1`.
    pub fn premul_from_srgb(r: u32, g: u32, b: u32, alpha: f32) -> [f32; 4] {
        let a = alpha.clamp(0.0, 1.0);
        [
            srgb_to_linear(r as f32 / 255.0) * a,
            srgb_to_linear(g as f32 / 255.0) * a,
            srgb_to_linear(b as f32 / 255.0) * a,
            a,
        ]
    }

    fn as_bytes(&self) -> &[u8] {
        unsafe {
            std::slice::from_raw_parts(
                (self as *const Self).cast::<u8>(),
                std::mem::size_of::<Self>(),
            )
        }
    }
}

pub(crate) struct SilhouettePass {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buf: wgpu::Buffer,
    dummy_tex_view: wgpu::TextureView,
}

impl SilhouettePass {
    pub fn new(gpu: &GpuContext, target_format: wgpu::TextureFormat) -> Self {
        let shader = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("silhouette_wgsl"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/silhouette.wgsl").into()),
            });

        let bgl = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("silhouette_bgl"),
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
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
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
                label: Some("silhouette_layout"),
                bind_group_layouts: &[Some(&bgl)],
                immediate_size: 0,
            });

        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("silhouette_pipeline"),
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
                        format: target_format,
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
            label: Some("silhouette_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("silhouette_uniforms"),
            size: std::mem::size_of::<SilhouetteUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 1x1 transparent black fallback texture when backdrop is inactive.
        let dummy = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("silhouette_dummy_1x1"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &dummy,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0, 0, 0, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let dummy_tex_view = dummy.create_view(&wgpu::TextureViewDescriptor::default());

        Self {
            pipeline,
            bgl,
            sampler,
            uniform_buf,
            dummy_tex_view,
        }
    }

    pub fn dummy_view(&self) -> &wgpu::TextureView {
        &self.dummy_tex_view
    }

    pub fn render(
        &self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        scene_view: &wgpu::TextureView,
        backdrop_view: &wgpu::TextureView,
        uniforms: &SilhouetteUniforms,
    ) {
        gpu.queue
            .write_buffer(&self.uniform_buf, 0, uniforms.as_bytes());
        let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("silhouette_bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(scene_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(backdrop_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.uniform_buf.as_entire_binding(),
                },
            ],
        });

        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("silhouette_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::surface::SurfaceHost;

    fn solid_scene_view(gpu: &GpuContext, w: u32, h: u32, bgra: [u8; 4]) -> wgpu::TextureView {
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test_scene"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let data = bgra.repeat((w * h) as usize);
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data,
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
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    }

    #[test]
    fn silhouette_sdf_matches_physical_bounds_at_fractional_dpi() {
        let gpu = GpuContext::new().expect("wgpu device");
        // 150% DPI: logical 320x80 -> physical 480x120
        let scale = 1.5f32;
        let (w, h) = (480u32, 120u32);
        let mut host = SurfaceHost::new_offscreen(&gpu, w, h);
        let pass = SilhouettePass::new(&gpu, host.format());
        let scene_view = solid_scene_view(&gpu, w, h, [0, 0, 0, 0]);

        // Floating Island: pill 204x36 pt at x=40 pt, y=10 pt; 8 pt gap; right bubble 36x36 pt.
        let pill_x = 40.0 * scale;
        let pill_y = 10.0 * scale;
        let pill_w = 204.0 * scale;
        let pill_h = 36.0 * scale;
        let gap_px = 8.0 * scale;
        let bub_r = 18.0 * scale;
        let bub_cx = pill_x + pill_w + gap_px + bub_r;
        let bub_cy = pill_y + bub_r;

        let u_island = SilhouetteUniforms {
            canvas_scale_mode: [w as f32, h as f32, scale, 1.0],
            pill_rect: [pill_x, pill_y, pill_w, pill_h],
            pill_radii: [bub_r, bub_r, 0.0, 0.0],
            bubble_l: [0.0; 4],
            bubble_r: [bub_cx, bub_cy, bub_r, 1.0],
            bg_params: [0.0, 0.0, 0.0, 0.0],
            bg_color_premul: [0.0, 0.0, 0.0, 1.0],
        };

        let frame = host.begin_frame(&gpu).unwrap().unwrap();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        pass.render(
            &gpu,
            &mut enc,
            frame.view(),
            &scene_view,
            pass.dummy_view(),
            &u_island,
        );
        gpu.queue.submit(Some(enc.finish()));
        host.present(&gpu, frame);
        let px = host.readback_bgra(&gpu).unwrap();

        let at = |x: u32, y: u32| -> [u8; 4] {
            let i = ((y * w + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2], px[i + 3]]
        };
        // Pill center opaque
        assert_eq!(at((pill_x + pill_w * 0.5) as u32, bub_cy as u32)[3], 255);
        // Right bubble center opaque
        assert_eq!(at(bub_cx as u32, bub_cy as u32)[3], 255);
        // Midpoint of 8 pt (12 px) gap is strictly transparent premultiplied zero
        let gap_mid_x = (pill_x + pill_w + gap_px * 0.5) as u32;
        assert_eq!(at(gap_mid_x, bub_cy as u32), [0, 0, 0, 0]);
        // Outer canvas corner is transparent
        assert_eq!(at(0, 0), [0, 0, 0, 0]);

        // Classic Notch: flat top at y=0 with 6 pt (9 px) concave outer shoulder.
        let u_notch = SilhouetteUniforms {
            canvas_scale_mode: [w as f32, h as f32, scale, 0.0],
            pill_rect: [pill_x, 0.0, pill_w, pill_h],
            pill_radii: [0.0, 10.0 * scale, 6.0 * scale, 0.0],
            bubble_l: [0.0; 4],
            bubble_r: [0.0; 4],
            bg_params: [0.0, 0.0, 0.0, 0.0],
            bg_color_premul: [0.0, 0.0, 0.0, 1.0],
        };
        let frame = host.begin_frame(&gpu).unwrap().unwrap();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        pass.render(
            &gpu,
            &mut enc,
            frame.view(),
            &scene_view,
            pass.dummy_view(),
            &u_notch,
        );
        gpu.queue.submit(Some(enc.finish()));
        host.present(&gpu, frame);
        let npx = host.readback_bgra(&gpu).unwrap();
        let nat = |x: u32, y: u32| -> u8 { npx[((y * w + x) * 4 + 3) as usize] };
        assert_eq!(nat((pill_x + 2.0) as u32, 0), 255);
        // Outer concave shoulder pixel right at top edge (x = pill_x - 1, y = 1) is solid/AA inside fillet
        assert!(nat((pill_x - 1.0) as u32, 1) > 128);
        // Outside the shoulder curve is transparent
        assert_eq!(nat((pill_x - 6.0 * scale) as u32, (6.0 * scale) as u32), 0);
    }
}
