//! `egui-wgpu` offscreen scene pass, local `SF Pro Display` / bundled `Inter` font loader,
//! and cached `TextureRegistry` for artwork, notification icons, quick-access app icons, and shelf thumbnails.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use egui::{
    ColorImage, Context, FontData, FontDefinitions, FontFamily, TextureHandle, TextureId,
    TextureOptions,
};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    KEY_READ, REG_SZ,
};

use crate::gpu::GpuContext;

const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
const INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/Inter-Medium.ttf");

/// Manages `egui::TextureHandle`s for dynamic bitmaps (updated only when source pixels change).
#[derive(Default)]
pub(crate) struct TextureRegistry {
    artwork: Option<TextureHandle>,
    artwork_key: u64,
    notice_icons: HashMap<String, TextureHandle>,
    quick_icons: HashMap<String, TextureHandle>,
    shelf_thumbs: HashMap<String, TextureHandle>,
}

impl TextureRegistry {
    pub fn set_artwork(&mut self, ctx: &Context, key: u64, w: usize, h: usize, rgba: &[u8]) {
        if self.artwork_key == key && self.artwork.is_some() {
            return;
        }
        if w == 0 || h == 0 || rgba.len() < w * h * 4 {
            return;
        }
        let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba[..w * h * 4]);
        match &mut self.artwork {
            Some(handle) => handle.set(img, TextureOptions::LINEAR),
            None => {
                self.artwork = Some(ctx.load_texture("wisp_artwork", img, TextureOptions::LINEAR));
            }
        }
        self.artwork_key = key;
    }

    pub fn clear_artwork(&mut self) {
        self.artwork = None;
        self.artwork_key = 0;
    }

    pub fn artwork_id(&self) -> Option<TextureId> {
        self.artwork.as_ref().map(|h| h.id())
    }

    pub fn set_notice_icon(&mut self, ctx: &Context, key: &str, w: usize, h: usize, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() < w * h * 4 {
            return;
        }
        let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba[..w * h * 4]);
        if let Some(handle) = self.notice_icons.get_mut(key) {
            handle.set(img, TextureOptions::LINEAR);
        } else {
            let h = ctx.load_texture(format!("notif_{key}"), img, TextureOptions::LINEAR);
            self.notice_icons.insert(key.to_string(), h);
        }
    }

    pub fn notice_icon_id(&self, key: &str) -> Option<TextureId> {
        self.notice_icons.get(key).map(|h| h.id())
    }

    pub fn set_quick_icon(&mut self, ctx: &Context, key: &str, w: usize, h: usize, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() < w * h * 4 {
            return;
        }
        let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba[..w * h * 4]);
        if let Some(handle) = self.quick_icons.get_mut(key) {
            handle.set(img, TextureOptions::LINEAR);
        } else {
            let h = ctx.load_texture(format!("quick_{key}"), img, TextureOptions::LINEAR);
            self.quick_icons.insert(key.to_string(), h);
        }
    }

    pub fn quick_icon_id(&self, key: &str) -> Option<TextureId> {
        self.quick_icons.get(key).map(|h| h.id())
    }

    pub fn set_shelf_thumb(&mut self, ctx: &Context, key: &str, w: usize, h: usize, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() < w * h * 4 {
            return;
        }
        let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba[..w * h * 4]);
        if let Some(handle) = self.shelf_thumbs.get_mut(key) {
            handle.set(img, TextureOptions::LINEAR);
        } else {
            let h = ctx.load_texture(format!("shelf_{key}"), img, TextureOptions::LINEAR);
            self.shelf_thumbs.insert(key.to_string(), h);
        }
    }

    pub fn shelf_thumb_id(&self, key: &str) -> Option<TextureId> {
        self.shelf_thumbs.get(key).map(|h| h.id())
    }
}

/// Loads Wisp's two-weight typography (`Regular` 400 + `Medium` 500): prefers locally installed
/// `SF Pro Display` from the Windows Fonts registry when present (never bundled), falling back
/// to the embedded `Inter-Regular.ttf` and `Inter-Medium.ttf`.
pub(crate) fn load_wisp_fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();

    let (regular_data, medium_data) = match find_local_sf_pro() {
        Some((reg, med)) => (
            Arc::new(FontData::from_owned(reg)),
            Arc::new(FontData::from_owned(med)),
        ),
        None => (
            Arc::new(FontData::from_static(INTER_REGULAR)),
            Arc::new(FontData::from_static(INTER_MEDIUM)),
        ),
    };

    fonts.font_data.insert("wisp_regular".into(), regular_data);
    fonts.font_data.insert("wisp_medium".into(), medium_data);

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .push("wisp_regular".into());
    fonts
        .families
        .entry(FontFamily::Name("medium".into()))
        .or_default()
        .push("wisp_medium".into());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .push("wisp_regular".into());

    // Append Windows system fallback fonts for symbols, Emoji, and CJK titles/lyrics.
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let sys_fonts = windir.join("Fonts");
    for (key, file) in [
        ("sys_segoe", "segoeui.ttf"),
        ("sys_emoji", "seguiemj.ttf"),
        ("sys_sym", "seguisym.ttf"),
        ("sys_cjk_sc", "msyh.ttc"),
        ("sys_cjk_jp", "YuGothR.ttc"),
        ("sys_cjk_kr", "malgun.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(sys_fonts.join(file)) {
            if bytes.len() >= 1024 {
                fonts
                    .font_data
                    .insert(key.into(), Arc::new(FontData::from_owned(bytes)));
                fonts
                    .families
                    .entry(FontFamily::Proportional)
                    .or_default()
                    .push(key.into());
                fonts
                    .families
                    .entry(FontFamily::Name("medium".into()))
                    .or_default()
                    .push(key.into());
            }
        }
    }

    fonts
}

fn find_local_sf_pro() -> Option<(Vec<u8>, Vec<u8>)> {
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let sys_fonts = windir.join("Fonts");

    let mut reg_path: Option<PathBuf> = None;
    let mut med_path: Option<PathBuf> = None;

    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        enumerate_fonts_registry(root, &sys_fonts, &mut reg_path, &mut med_path);
        if reg_path.is_some() && med_path.is_some() {
            break;
        }
    }

    let reg_bytes = std::fs::read(reg_path?).ok()?;
    let med_bytes = match med_path {
        Some(p) => std::fs::read(p).ok().unwrap_or_else(|| reg_bytes.clone()),
        None => reg_bytes.clone(),
    };
    if reg_bytes.len() < 1024 || med_bytes.len() < 1024 {
        return None;
    }
    Some((reg_bytes, med_bytes))
}

fn enumerate_fonts_registry(
    root: HKEY,
    sys_fonts: &std::path::Path,
    reg_path: &mut Option<PathBuf>,
    med_path: &mut Option<PathBuf>,
) {
    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts\0"
        .encode_utf16()
        .collect();
    let mut hkey = HKEY::default();
    let open_ok = unsafe {
        RegOpenKeyExW(
            root,
            PCWSTR::from_raw(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_ok()
    };
    if !open_ok {
        return;
    }

    let mut index = 0u32;
    let mut name_buf = [0u16; 256];
    let mut data_buf = [0u8; 520];
    loop {
        let mut name_len = name_buf.len() as u32;
        let mut data_len = data_buf.len() as u32;
        let mut ty = 0u32;
        let res = unsafe {
            RegEnumValueW(
                hkey,
                index,
                windows::core::PWSTR::from_raw(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                Some(&mut ty),
                Some(data_buf.as_mut_ptr()),
                Some(&mut data_len),
            )
        };
        if res.is_err() {
            // ERROR_MORE_DATA (234): skip oversized unrelated registry value instead of aborting scan.
            if res.0 == 234 {
                index += 1;
                continue;
            }
            break;
        }
        index += 1;
        if ty != REG_SZ.0 || data_len < 2 {
            continue;
        }
        let name = String::from_utf16_lossy(&name_buf[..name_len as usize]).to_ascii_lowercase();
        if !name.contains("sf pro display") || name.contains("italic") {
            continue;
        }
        let words: Vec<u16> = data_buf[..(data_len as usize & !1)]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&w| w != 0)
            .collect();
        let file = String::from_utf16_lossy(&words);
        let path = PathBuf::from(&file);
        let full = if path.is_absolute() {
            path
        } else {
            sys_fonts.join(path)
        };
        if name.contains("medium") {
            if med_path.is_none() {
                *med_path = Some(full);
            }
        } else if name.contains("regular")
            || (!name.contains("bold")
                && !name.contains("light")
                && !name.contains("thin")
                && !name.contains("heavy")
                && !name.contains("black")
                && !name.contains("ultralight"))
        {
            if reg_path.is_none() {
                *reg_path = Some(full);
            }
        }
    }

    unsafe {
        let _ = RegCloseKey(hkey);
    }
}

/// Offscreen `egui-wgpu` renderer targeting a transparent premultiplied `scene_tex`.
pub(crate) struct EguiPass {
    ctx: Context,
    renderer: Renderer,
    scene_tex: wgpu::Texture,
    scene_view: wgpu::TextureView,
    width: u32,
    height: u32,
    pub textures: TextureRegistry,
}

impl EguiPass {
    pub fn new(gpu: &GpuContext, width: u32, height: u32) -> Self {
        let ctx = Context::default();
        ctx.set_fonts(load_wisp_fonts());
        crate::ui::theme::apply_apple_dark_style(&ctx);

        let renderer = Renderer::new(&gpu.device, SCENE_FORMAT, RendererOptions::default());
        let w = width.max(1);
        let h = height.max(1);
        let (scene_tex, scene_view) = create_scene_texture(&gpu.device, w, h);

        Self {
            ctx,
            renderer,
            scene_tex,
            scene_view,
            width: w,
            height: h,
            textures: TextureRegistry::default(),
        }
    }

    pub fn ctx(&self) -> &Context {
        &self.ctx
    }

    pub fn scene_view(&self) -> &wgpu::TextureView {
        &self.scene_view
    }

    pub fn resize(&mut self, gpu: &GpuContext, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h {
            return;
        }
        let (tex, view) = create_scene_texture(&gpu.device, w, h);
        self.scene_tex = tex;
        self.scene_view = view;
        self.width = w;
        self.height = h;
    }

    /// Runs `egui` for one frame and renders all tessellated primitives into `self.scene_tex`.
    pub fn render(
        &mut self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        raw_input: egui::RawInput,
        scale: f32,
        mut ui_fn: impl FnMut(&mut egui::Ui, &mut TextureRegistry),
    ) -> egui::PlatformOutput {
        let textures = &mut self.textures;
        let mut full_output = self.ctx.run_ui(raw_input, |ui| {
            ui_fn(ui, textures);
        });

        for (id, deltas) in &full_output.textures_delta.set {
            for delta in deltas {
                self.renderer
                    .update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
        }

        let screen = ScreenDescriptor {
            size_in_pixels: [self.width, self.height],
            pixels_per_point: scale.max(0.5),
        };
        let paint_jobs = self
            .ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        let extra_cmds =
            self.renderer
                .update_buffers(&gpu.device, &gpu.queue, enc, &paint_jobs, &screen);
        if !extra_cmds.is_empty() {
            gpu.queue.submit(extra_cmds);
        }

        {
            let rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui_scene_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scene_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            });
            self.renderer
                .render(&mut rp.forget_lifetime(), &paint_jobs, &screen);
        }

        for id in &full_output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        full_output.textures_delta.clear();

        full_output.platform_output
    }
}

fn create_scene_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("egui_scene_tex"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SCENE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::silhouette::{SilhouettePass, SilhouetteUniforms};
    use crate::gpu::surface::SurfaceHost;

    #[test]
    fn load_wisp_fonts_registers_regular_and_medium_families() {
        let fonts = load_wisp_fonts();
        assert!(fonts.font_data.contains_key("wisp_regular"));
        assert!(fonts.font_data.contains_key("wisp_medium"));
        assert!(!(*fonts.font_data["wisp_regular"].font).as_ref().is_empty());
        assert!(!(*fonts.font_data["wisp_medium"].font).as_ref().is_empty());
        assert_eq!(
            fonts
                .families
                .get(&FontFamily::Proportional)
                .and_then(|v| v.first())
                .map(String::as_str),
            Some("wisp_regular")
        );
        assert_eq!(
            fonts
                .families
                .get(&FontFamily::Name("medium".into()))
                .and_then(|v| v.first())
                .map(String::as_str),
            Some("wisp_medium")
        );
    }

    #[test]
    fn egui_pass_renders_text_and_composites_through_silhouette() {
        let gpu = GpuContext::new().expect("wgpu device");
        let (w, h) = (240u32, 64u32);
        let mut host = SurfaceHost::new_offscreen(&gpu, w, h);
        let mut egui_pass = EguiPass::new(&gpu, w, h);
        let silhouette = SilhouettePass::new(&gpu, host.format());

        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w as f32, h as f32),
            )),
            ..Default::default()
        };

        let frame = host.begin_frame(&gpu).unwrap().unwrap();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        egui_pass.render(&gpu, &mut enc, raw, 1.0, |ui, _| {
            ui.painter().text(
                egui::pos2(120.0, 18.0),
                egui::Align2::CENTER_CENTER,
                "12:34",
                crate::ui::theme::font_medium(15.0),
                crate::ui::theme::WHITE,
            );
        });
        let uniforms = SilhouetteUniforms {
            canvas_scale_mode: [w as f32, h as f32, 1.0, 0.0],
            pill_rect: [50.0, 0.0, 140.0, 36.0],
            pill_radii: [0.0, 10.0, 6.0, 0.0],
            bubble_l: [0.0; 4],
            bubble_r: [0.0; 4],
            bg_params: [0.0; 4],
            bg_color_premul: [0.0, 0.0, 0.0, 1.0],
        };
        silhouette.render(
            &gpu,
            &mut enc,
            frame.view(),
            egui_pass.scene_view(),
            silhouette.dummy_view(),
            &uniforms,
        );
        gpu.queue.submit(Some(enc.finish()));
        host.present(&gpu, frame);

        let px = host.readback_bgra(&gpu).unwrap();
        // Bright white text pixels must appear inside the 140x36 pill (x=50..190, y=0..36)
        let mut bright = 0usize;
        for y in 4..32usize {
            for x in 60..180usize {
                let i = (y * w as usize + x) * 4;
                if px[i] > 150 && px[i + 1] > 150 && px[i + 2] > 150 && px[i + 3] == 255 {
                    bright += 1;
                }
            }
        }
        assert!(
            bright > 20,
            "expected bright egui text pixels inside pill, got {bright}"
        );
        // Outside pill is strictly transparent premultiplied zero
        assert_eq!(&px[0..4], &[0, 0, 0, 0]);
        let bot = (60 * w as usize + 120) * 4;
        assert_eq!(&px[bot..bot + 4], &[0, 0, 0, 0]);
    }
}
