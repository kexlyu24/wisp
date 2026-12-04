# Wisp `egui + wgpu` Full GPU UI Migration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Migrate 100% of Wisp's UI and rendering (notch, Floating Island + side bubbles, all 7 expanded tabs, standalone Settings popup, and frosted glass backdrop) onto `egui` + `wgpu` (DX12 + DirectComposition) with zero GDI/GDI+ UI code remaining.

**Architecture:** Native Win32 HWNDs (`WS_EX_NOREDIRECTIONBITMAP`) host a shared `wgpu` DX12 device bound to DirectComposition (`SurfaceTargetUnsafe::CompositionVisual`, `CompositeAlphaMode::PreMultiplied`) on fixed logical canvases (`736×380 pt` notch, `620×420 pt` lazy Settings), using `SetWindowRgn` (+2 px AA pad, empty `0×0` in fullscreen) for cross-process click-/drag-through with zero per-frame `SetWindowPos` or swapchain resize. Each frame runs up to 3 GPU passes: Dual Kawase backdrop blur (`backdrop_blur.wgsl` from `Magnification.dll` raw BGRA), `egui-wgpu` UI tessellation into `scene_tex`, and analytical SDF silhouette compositing (`silhouette.wgsl`), with automatic offscreen `wgpu::Texture` fallback on headless Windows CI WARP adapters.

**Tech Stack:** Rust (edition 2021, `stable-x86_64-pc-windows-gnu`), `egui 0.38`, `egui-wgpu 0.38`, `wgpu 30.0`, `raw-window-handle 0.6`, `windows 0.58` (Win32/WinRT/Core Audio/DirectComposition/DXGI/Registry), `image 0.25`, `serde_json 1`, `sha2 0.10`.

**Spec:** `docs/superpowers/specs/2026-12-04-egui-wgpu-ui-design.md`

## Global Constraints

- **Windows-only toolchain:** must build and pass `cargo test --locked`, `cargo build --release --locked`, and `wisp.exe --smoke-test` on `windows-latest` (`stable-x86_64-pc-windows-gnu`) with 0 warnings.
- **Zero GDI/GDI+ UI remaining:** delete `src/render.rs`, `src/settings_win.rs`, and `src/todo_input.rs`; remove `gdiplus.dll` FFI, `CreateDIBSection`, `BitBlt`, `UpdateLayeredWindow`, `cached_text`, and CPU `frost_into`. (Only `HICON` creation inside `src/tray.rs` for `Shell_NotifyIconW` remains.)
- **Apple dark-mode visual language:** `WHITE` (`rgb(245,245,247)`), `SECONDARY`, `TERTIARY`, `RED` calendar accent, `BLUE` drop/focus accent; no card borders, no new accent colors; exact `dev` layout constants (`CLOCK_W = 140`, `COL_W = 232`, `ISLAND_POMO_W = 204`, `COL_H = 36`, `BUBBLE_SIZE = 36`, `BUBBLE_GAP = 8`, `ISLAND_TOP_GAP = 10`, `EXP_W = 640`, `NP_W = 460`, `EXP_H = 196`, `NP_LYRICS_H = 300`, `CAL_W = 440`, `CAL_H = 260`, `QUICK_W = 440`, `QUICK_H = 250`, `NOTIF_W = 440`, `NOTIF_H = 246`, Settings `620×420`).
- **Fonts & licensing:** Regular (400) + Medium (500) two-weight scale only; load locally installed `SF Pro Display` from Windows Fonts registry when present (never bundled), falling back to existing `assets/fonts/Inter-Regular.ttf` and `assets/fonts/Inter-Medium.ttf` (`Inter-LICENSE.txt` preserved).
- **11 backend modules untouched in behavior:** `diagnostics.rs`, `island.rs`, `lyrics.rs`, `media.rs`, `notify.rs`, `settings.rs`, `tasks.rs`, `tray.rs`, `updater.rs`, `volume.rs`, `web_drop.rs` (zero weakening of `updater.rs` HTTPS/SHA-256/PE checks, privacy, or volume rules).
- **No `WDA_EXCLUDEFROMCAPTURE`:** both `BackdropWorker` and `CoverWorker` use `Magnification.dll` (`MagSetWindowFilterList(MW_FILTERMODE_EXCLUDE, &notch_hwnd)`), degrading to premultiplied DComp translucency if unavailable.
- **Zero idle GPU rendering:** `PACE_IDLE` renders 0 GPU frames until woken by input, media, notification, timer tick, or settings change.
- **Git hygiene:** work on `feat/egui-wgpu-ui` (branched off `dev`), never stage `graphify-out/`, update `UNRELEASED.md` (git-ignored) + `CLAUDE.md` + `docs/BEHAVIOR.md` + `README.md`.

## Review Focus

1. **Cross-process OLE drop or click in empty canvas below collapsed `140×36` pill or inside `8 pt` Island bubble gap** → must pass through to underlying windows without firing `DragEnter` or hovering Wisp. *(Pinned in Task 4: `active_region_excludes_empty_canvas_and_island_gap`.)*
2. **`FullscreenMode::Borderless` and `FullscreenMode::Exclusive` click-through** → must produce empty `0×0` hit region so fullscreen games never lose clicks. *(Pinned in Task 4: `active_region_is_empty_in_fullscreen_modes`.)*
3. **Headless CI software WARP adapter rejecting `CompositionVisual`** → must fall back cleanly to offscreen `wgpu::Texture` without panicking and still render valid premultiplied pixels. *(Pinned in Task 1: `gpu_context_and_offscreen_fallback_render_on_warp` & Task 9: `--smoke-test`.)*
4. **Fractional HiDPI (`125%`, `150%`, `200%`) alignment between `egui`, `SetWindowRgn`, and `silhouette.wgsl`** → physical pixel bounds must match across all three with zero clipped text or offset clicks. *(Pinned in Task 2: `silhouette_sdf_matches_physical_bounds_at_fractional_dpi` & Task 4: `region_shapes_scale_consistently_at_150_percent_dpi`.)*
5. **Focus & IME lifecycle on `egui::TextEdit`** → notch must stay `WS_EX_NOACTIVATE` outside text editing, commit/cancel IME cleanly, and yield focus on blur or collapse. *(Pinned in Task 4: `input_bridge_handles_ime_commit_and_cancel` & Task 7: `text_edit_activation_resets_on_collapse_or_blur`.)*

---

## File Map

| File | Responsibility |
|---|---|
| `Cargo.toml` | Add `egui 0.38`, `egui-wgpu 0.38`, `wgpu 30.0`, `raw-window-handle 0.6`, and `windows` DComp/DXGI/Registry features |
| `src/gpu/mod.rs` | Shared `GpuContext` (`wgpu::Instance`, `Adapter`, `Device`, `Queue`, `is_warp`) |
| `src/gpu/surface.rs` | `SurfaceHost` (DirectComposition `IDCompositionDevice`/`Target`/`Visual` + `CompositionVisual` swapchain, plus offscreen `wgpu::Texture` WARP fallback & readback) |
| `src/gpu/backdrop.rs` + `src/gpu/shaders/backdrop_blur.wgsl` | `BackdropGpu`: raw BGRA/Image upload + Dual Kawase GPU blur + style tint/dim |
| `src/gpu/silhouette.rs` + `src/gpu/shaders/silhouette.wgsl` | `SilhouettePass`: analytical SDF for Classic Notch (`6 pt` concave shoulders), Floating Island + asymmetric morph + bubbles, Settings card, premultiplied `SrcOver` composite |
| `src/gpu/egui_pass.rs` | `EguiPass`: `egui::Context`, `egui_wgpu::Renderer`, offscreen `scene_tex`, font loader (`SF Pro Display` local / bundled `Inter`), `TextureRegistry` |
| `src/host/region.rs` | Pure `ActiveRegionShapes` geometry + `apply_window_region` (`SetWindowRgn` with +2 px AA pad) |
| `src/host/input.rs` | `Win32InputBridge`: Win32 pointer/wheel/key/char/IME → `egui::RawInput`, `PlatformOutput` cursor/clipboard/IME |
| `src/host/ole_drop.rs` | COM `IDropTarget` + `DoDragDrop` extracted from `src/main.rs` |
| `src/host/mod.rs` | Fixed-canvas Notch HWND (`736×380 pt`), lazy Settings HWND (`620×420 pt`), monitor/DPI/topmost/fullscreen |
| `src/state.rs` | Pure `State`, layout constants, springs, `BackdropWorker` (raw BGRA), `CustomBgWorker` (raw RGBA), `CoverWorker` (`Magnification.dll`), `QuickIconCache` (raw RGBA) |
| `src/ui/mod.rs` | Apple dark-mode `egui` palette/theme tokens, shared widgets (pills, iOS switches, sliders, rings, waveforms, scroll fades) |
| `src/ui/notch.rs` | Collapsed Classic Notch, Floating Island, side bubbles, toast notice, Minimal sliver |
| `src/ui/header.rs` | Expanded header with gliding active/hover capsule, micro-lift icons, Clear, Gear, breadcrumb |
| `src/ui/music.rs` | Music / Now Playing + synced/plain lyrics + Follow pill + scrubber + volume slider |
| `src/ui/pomo.rs` | Pomodoro ring, phase selector, Start/Reset, duration stepper |
| `src/ui/notif.rs` | Notification center cards, scroll, dismiss cascade, Clear All |
| `src/ui/calendar.rs` | Month grid with directional transitions, agenda list, `egui::TextEdit` composer |
| `src/ui/todo.rs` | To-do rows with spring checkboxes, delete, `egui::TextEdit` composer |
| `src/ui/quick.rs` | Quick Access search + `+ Add` `egui::TextEdit`s + Browse, drag-reorder cards, app icon textures |
| `src/ui/shelf.rs` | File shelf cards, folder drill-in, OLE drag-in highlight, drag-out trigger |
| `src/ui/settings.rs` | Standalone `620×420` Settings popup (`Notch`, `General`, `Appearance`, `Updates`) |
| `src/main.rs` | Slim entry point, CLI flags (`--smoke-test`), frame loop (`PACE_MOTION`/`AMBIENT`/`IDLE`), Win32 `WndProc` wiring |
| *(Delete)* `src/render.rs`, `src/settings_win.rs`, `src/todo_input.rs` | Removed in Task 9 once 100% of UI runs on `egui + wgpu` |

---

### Task 1: Cargo Dependencies, Shared `GpuContext`, and DirectComposition `SurfaceHost` + WARP Offscreen Fallback

**Files:**
- Modify: `Cargo.toml`
- Create: `src/gpu/mod.rs`
- Create: `src/gpu/surface.rs`
- Modify: `src/main.rs` (declare `mod gpu;` only; legacy code untouched so crate compiles throughout)

**Interfaces:**
- Consumes: `windows` (`Win32_Graphics_DirectComposition`, `Win32_Graphics_Dxgi`, `Win32_System_Registry`), `wgpu 30.0`
- Produces:
  - `gpu::GpuContext { instance: wgpu::Instance, adapter: wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue, is_warp: bool }`
  - `GpuContext::new() -> Result<Self, String>`
  - `gpu::surface::SurfaceHost` enum (`DirectComposition { ... }` | `Offscreen { texture: wgpu::Texture, view: wgpu::TextureView, width: u32, height: u32, format: wgpu::TextureFormat }`)
  - `SurfaceHost::new_for_hwnd(gpu: &GpuContext, hwnd: *mut c_void, width: u32, height: u32, prefer_offscreen: bool) -> Result<Self, String>`
  - `SurfaceHost::new_offscreen(gpu: &GpuContext, width: u32, height: u32) -> Self`
  - `SurfaceHost::resize(&mut self, gpu: &GpuContext, width: u32, height: u32)`
  - `SurfaceHost::format(&self) -> wgpu::TextureFormat`
  - `SurfaceHost::begin_frame(&mut self, gpu: &GpuContext) -> Result<FrameTarget, wgpu::SurfaceError>`
  - `SurfaceHost::present(&self, frame: FrameTarget)` (calls `surface_texture.present()` + `dcomp_device.Commit()` for DComp, no-op for Offscreen)
  - `SurfaceHost::readback_bgra(&self, gpu: &GpuContext) -> Option<Vec<u8>>` (for offscreen WARP smoke/unit verification)

- [ ] **Step 1: Add `egui`, `egui-wgpu`, `wgpu`, `raw-window-handle`, and `windows` DComp/DXGI/Registry features to `Cargo.toml`**

Add `egui = "0.38"`, `egui-wgpu = "0.38"`, `wgpu = { version = "30.0", default-features = false, features = ["dx12", "wgsl"] }`, `raw-window-handle = "0.6"`, and extend `windows` features with `"Win32_Graphics_DirectComposition"`, `"Win32_Graphics_Dxgi"`, `"Win32_Graphics_Dxgi_Common"`, `"Win32_System_Registry"`.

- [ ] **Step 2: Write the failing unit test `gpu_context_and_offscreen_fallback_render_on_warp` in `src/gpu/surface.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::GpuContext;

    #[test]
    fn gpu_context_and_offscreen_fallback_render_on_warp() {
        let gpu = GpuContext::new().expect("wgpu device (DX12 or WARP) must initialize");
        let mut host = SurfaceHost::new_offscreen(&gpu, 64, 32);
        let frame = host.begin_frame(&gpu).expect("begin_frame");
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
        host.present(frame);
        let bytes = host.readback_bgra(&gpu).expect("offscreen readback");
        assert_eq!(bytes.len(), 64 * 32 * 4);
        assert_eq!(bytes[3], 255); // opaque alpha
        assert!(bytes[0] > 200);   // high blue channel in BGRA
    }
}
```

- [ ] **Step 3: Implement `GpuContext` in `src/gpu/mod.rs` and `SurfaceHost` in `src/gpu/surface.rs`**

- `GpuContext::new()` tries `Backends::DX12` hardware adapter (`HighPerformance` / `LowPower`), then retries with `force_fallback_adapter: true` (Microsoft WARP), polling synchronously via a minimal single-threaded `pollster`-free `RawWaker` `block_on` helper (zero extra async crate).
- `SurfaceHost::new_for_hwnd(...)` creates `IDCompositionDevice` (`DCompositionCreateDevice(None)`), `CreateTargetForHwnd(hwnd, true)`, `CreateVisual()`, `target.SetRoot(&visual)`, `instance.create_surface_unsafe(SurfaceTargetUnsafe::CompositionVisual(visual_ptr))`, configures `Bgra8UnormSrgb` with `CompositeAlphaMode::PreMultiplied` and `PresentMode::AutoVsync`, and calls `dcomp_device.Commit()`. If `prefer_offscreen || gpu.is_warp` or if DComp/surface creation returns `Err`, it cleanly constructs `SurfaceHost::Offscreen`.
- `readback_bgra` aligns `bytes_per_row` to `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT` (256), copies `COPY_SRC` texture to staging buffer, maps synchronously with `device.poll(PollType::wait())`, and strips row padding.
- Declare `mod gpu;` in `src/main.rs`.

- [ ] **Step 4: Verify formatting and Windows CI test pass**

Run: `rustfmt --edition 2021 --check src/gpu/mod.rs src/gpu/surface.rs` locally, then on Windows CI: `cargo test gpu_context_and_offscreen_fallback_render_on_warp -- --nocapture`.  
Expected: PASS on `windows-latest` WARP adapter, 0 compiler warnings.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock src/gpu/mod.rs src/gpu/surface.rs src/main.rs
git commit -m "feat(gpu): add wgpu DX12/WARP context and DirectComposition SurfaceHost"
```

---

### Task 2: GPU WGSL Shaders — Dual Kawase Backdrop Blur & Analytical SDF Silhouette Composite

**Files:**
- Create: `src/gpu/shaders/backdrop_blur.wgsl`
- Create: `src/gpu/backdrop.rs`
- Create: `src/gpu/shaders/silhouette.wgsl`
- Create: `src/gpu/silhouette.rs`
- Modify: `src/gpu/mod.rs` (export `pub mod backdrop; pub mod silhouette;`)

**Interfaces:**
- Consumes: `GpuContext`, `island::IslandGeometry`, `settings::effective_bg_blur`
- Produces:
  - `gpu::backdrop::BackdropGpu::new(gpu: &GpuContext, width: u32, height: u32) -> Self`
  - `BackdropGpu::resize(&mut self, gpu: &GpuContext, width: u32, height: u32)`
  - `BackdropGpu::upload_raw_bgra(&mut self, gpu: &GpuContext, bgra: &[u8], w: u32, h: u32)`
  - `BackdropGpu::render_blur(&self, gpu: &GpuContext, enc: &mut wgpu::CommandEncoder, blur_px: u32, tint_rgb: [f32; 3], opacity: f32)`
  - `BackdropGpu::output_view(&self) -> &wgpu::TextureView`
  - `gpu::silhouette::SilhouetteUniforms` (`#[repr(C)]`, 16-byte aligned, `bytemuck`-free raw slice helper): canvas size, scale, `use_island: u32`, main pill `(x, y, w, h)`, radii `(top_r, bot_r, shoulder_r, pad)`, left bubble `(cx, cy, r, alpha)`, right bubble `(cx, cy, r, alpha)`, bubble hover lifts `(l_hover, r_hover)`, bg mode (`0 = solid`, `1 = backdrop_tex`, `2 = translucent_fallback`), `bg_color_premul: [f32; 4]`, `progress: f32`
  - `gpu::silhouette::SilhouettePass::new(gpu: &GpuContext, target_format: wgpu::TextureFormat) -> Self`
  - `SilhouettePass::render(&self, gpu: &GpuContext, enc: &mut wgpu::CommandEncoder, target_view: &wgpu::TextureView, scene_view: &wgpu::TextureView, backdrop_view: &wgpu::TextureView, uniforms: &SilhouetteUniforms)`

- [ ] **Step 1: Write failing WARP pixel-verification tests in `src/gpu/backdrop.rs` and `src/gpu/silhouette.rs`**

Tests to write:
1. `backdrop_kawase_blur_softens_checkerboard_and_respects_100_percent_opacity`: uploads a high-contrast 64×64 checkerboard, runs `render_blur(..., blur_px = 1, ...)` and `blur_px = 16` into `BackdropGpu`, copies output to readback buffer, asserts `blur = 1` reduces local contrast vs source, `blur = 16` reduces contrast further, and `opacity = 1.0` fills exact `tint_rgb`.
2. `silhouette_sdf_matches_physical_bounds_at_fractional_dpi`: renders `SilhouettePass` at `scale = 1.5` (`150%` DPI) with an Island pill + right bubble + `8 pt` gap (`12 px` physical) and opaque `scene_tex`, reads back pixels, asserts:
   - pill center pixel has `alpha == 255`,
   - right bubble center pixel has `alpha == 255`,
   - pixel at midpoint of the `8 pt` (`12 px`) gap has `alpha == 0` and `rgb == (0, 0, 0)` (premultiplied invariant `r,g,b <= a`),
   - outer canvas corner `(0, 0)` has `alpha == 0`,
   - Classic Notch (`use_island = 0`) top corner `(pill_x + 1, 0)` has `alpha == 255` (flat top attached to screen edge) and outer shoulder pixel `(pill_x - 1, 1)` is anti-aliased concave curve.

- [ ] **Step 2: Implement `backdrop_blur.wgsl` + `src/gpu/backdrop.rs`**

- Fullscreen-triangle Dual Kawase downsample (half/quarter/eighth ping-pong textures allocated once on `new`/`resize`, zero per-frame allocations) + upsample pass applying `tint_rgb` and `opacity` on final pass.
- `blur_px` (`1..=30` for Frost/Aura/Slate, `0..=30` for Image) maps smoothly to pass count (1..=3 levels) + sample offset radius; `blur_px == 0` (Image only) copies with dim/opacity in 1 pass.

- [ ] **Step 3: Implement `silhouette.wgsl` + `src/gpu/silhouette.rs`**

- Fragment shader evaluates analytical signed distance in physical pixels:
  - Classic Notch: top-flush rect with `shoulder_r` (`6.0 * scale`) concave outer fillets at `y = 0..shoulder_r` and `bot_r` rounded bottom corners.
  - Floating Island: rounded rect with independent `(top_r, bot_r)` (`island::island_corner_radii` math) unioned with active circular side bubbles `(cx, cy, r)`.
- Computes `coverage = clamp(0.5 - sdf, 0.0, 1.0)`, samples background (`bg_mode == 1` samples `backdrop_view`, `0/2` uses `bg_color_premul`), blends `scene_view` over background via Porter-Duff premultiplied `SrcOver` (`out = scene + bg * (1.0 - scene.a)`), and multiplies final RGBA by `coverage`.

- [ ] **Step 4: Run tests on Windows CI (WARP) & verify 0 warnings**

Run: `cargo test gpu:: -- --nocapture`.  
Expected: both shader pixel-readback tests PASS on WARP with exact premultiplied alpha invariants.

- [ ] **Step 5: Commit**

```bash
git add src/gpu/
git commit -m "feat(gpu): add Dual Kawase backdrop blur and analytical Notch/Island SDF shaders"
```

---

### Task 3: `egui-wgpu` Renderer, Font Loader (`SF Pro Display` Local / Bundled `Inter`), & Apple Dark Theme Helpers

**Files:**
- Create: `src/gpu/egui_pass.rs`
- Create: `src/ui/mod.rs`
- Modify: `src/gpu/mod.rs` (export `pub mod egui_pass;`)
- Modify: `src/main.rs` (declare `mod ui;` only)

**Interfaces:**
- Consumes: `GpuContext`, `SilhouettePass`, `egui 0.38`, `egui-wgpu 0.38`, `assets/fonts/Inter-Regular.ttf`, `assets/fonts/Inter-Medium.ttf`
- Produces:
  - `gpu::egui_pass::EguiPass::new(gpu: &GpuContext, width: u32, height: u32) -> Self`
  - `EguiPass::ctx(&self) -> &egui::Context`
  - `EguiPass::resize(&mut self, gpu: &GpuContext, width: u32, height: u32)`
  - `EguiPass::render(&mut self, gpu: &GpuContext, enc: &mut wgpu::CommandEncoder, raw_input: egui::RawInput, scale: f32, ui_fn: impl FnMut(&egui::Context)) -> egui::PlatformOutput`
  - `EguiPass::scene_view(&self) -> &wgpu::TextureView`
  - `gpu::egui_pass::TextureRegistry` (`set_artwork`, `set_notice_icon`, `set_quick_icon`, `set_shelf_thumb`, `get(...) -> Option<egui::TextureId>`, backed by `egui::TextureHandle`s updated only on image change)
  - `gpu::egui_pass::load_wisp_fonts() -> egui::FontDefinitions` (discovers local `SF Pro Display` Regular/Medium via Windows Fonts registry, falls back to embedded `Inter-Regular.ttf` / `Inter-Medium.ttf`; registers `FontFamily::Proportional` and `FontFamily::Name("medium".into())`)
  - `ui::theme`: `WHITE`, `SECONDARY`, `TERTIARY`, `RED`, `BLUE`, `GREEN`, `CARD_BG`, `PILL_BG`, `font_regular(size)`, `font_medium(size)`, `apply_apple_dark_style(ctx)`
  - `ui::widgets`: `ios_switch(painter, rect, t, hover_t)`, `apple_slider(painter, rect, frac, hover_t)`, `progress_ring(painter, center, radius, thickness, frac, color, alpha)`, `waveform_bars(painter, origin, height, color, alpha, scale_t, phase_s)`, `bell_icon`, `gear_icon`, `tab_icon(painter, tab_idx, center, color, alpha)`

- [ ] **Step 1: Write failing tests in `src/gpu/egui_pass.rs` and `src/ui/mod.rs`**

Tests to write:
1. `load_wisp_fonts_registers_regular_and_medium_families`: asserts `load_wisp_fonts()` populates both `FontFamily::Proportional` and `FontFamily::Name("medium".into())` with non-empty font data.
2. `egui_pass_renders_text_and_composites_through_silhouette`: runs `EguiPass::render` drawing a white label centered in a `140×36` pill, composites with `SilhouettePass` onto an offscreen `SurfaceHost`, reads back pixels, asserts non-zero bright white pixels exist inside the pill and `(0, 0, 0, 0)` outside.

- [ ] **Step 2: Implement `src/gpu/egui_pass.rs`**

- Wraps `egui::Context`, `egui_wgpu::Renderer::new(&gpu.device, wgpu::TextureFormat::Bgra8UnormSrgb, RendererOptions::default())`, and an offscreen `scene_tex` (`RENDER_ATTACHMENT | TEXTURE_BINDING`).
- Applies `textures_delta.set` / `update_buffers` / `render` / `textures_delta.free` per frame with `LoadOp::Clear(wgpu::Color::TRANSPARENT)`.
- Registry lookup for `SF Pro Display` reads `HKCU` then `HKLM` `SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts` for entries matching `"SF Pro Display"` Regular/Medium, resolving relative filenames against `%WINDIR%\Fonts` and validating non-empty `.ttf`/`.otf` bytes before replacing bundled Inter.

- [ ] **Step 3: Implement `src/ui/mod.rs`**

- Defines Apple dark-mode colors, font helpers, and clean vector `egui::Painter` widgets matching Wisp's visual language (no default `egui` window frames or borders).

- [ ] **Step 4: Run tests on Windows CI & verify 0 warnings**

Run: `cargo test egui_pass -- --nocapture`.  
Expected: PASS on WARP with 0 warnings.

- [ ] **Step 5: Commit**

```bash
git add src/gpu/egui_pass.rs src/gpu/mod.rs src/ui/mod.rs src/main.rs
git commit -m "feat(ui): add egui-wgpu render pass, SF Pro/Inter font loader, and Apple dark theme"
```

---

### Task 4: Win32 Fixed-Canvas Host, `SetWindowRgn` Cross-Process Click-/Drag-Through, Input/IME Bridge, & OLE Drop Extraction

**Files:**
- Create: `src/host/region.rs`
- Create: `src/host/input.rs`
- Create: `src/host/ole_drop.rs`
- Create: `src/host/mod.rs`
- Modify: `src/main.rs` (declare `mod host;`)

**Interfaces:**
- Consumes: `island::{IslandGeometry, BubbleCircle, ISLAND_TOP_GAP}`, `egui::RawInput`, `egui::Event`, `egui::PlatformOutput`
- Produces:
  - `host::region::ActiveRegionShapes { rects: Vec<[i32; 4]>, round_rects: Vec<([i32; 4], i32)>, circles: Vec<[i32; 4]> }`
  - `host::region::compute_active_region_shapes(input: &RegionInput) -> ActiveRegionShapes`
  - `host::region::apply_window_region(hwnd: Hwnd, shapes: &ActiveRegionShapes, prev: &mut Option<ActiveRegionShapes>)` (calls `SetWindowRgn(hwnd, hrgn, 0)` only when quantized physical shapes change; creates `CreateRectRgn(0,0,0,0)` when empty)
  - `host::input::Win32InputBridge` with `push_mouse_move`, `push_mouse_button`, `push_mouse_leave`, `push_wheel`, `push_key`, `push_char`, `push_ime_start`, `push_ime_preedit`, `push_ime_commit`, `push_ime_end`, `take_raw_input(canvas_w, canvas_h, scale, time_s) -> egui::RawInput`, `apply_platform_output(hwnd, &PlatformOutput)` (Win32 cursor + clipboard)
  - `host::ole_drop::{register_drop_target, revoke_drop_target, start_file_drag_out, WM_OLE_DRAG_ENTER, WM_OLE_DRAG_LEAVE, WM_OLE_DRAG_DROP, WM_OLE_DRAG_OVER}`
  - `host::create_notch_window(...)`, `host::create_settings_window(...)`, `host::position_notch_canvas(hwnd, screen_w, canvas_w_px, canvas_h_px)`

- [ ] **Step 1: Write failing unit tests in `src/host/region.rs` and `src/host/input.rs`**

Tests to write (directly pinning Review Focus items #1, #2, #4, #5):
1. `active_region_excludes_empty_canvas_and_island_gap`: builds `ActiveRegionShapes` for collapsed `140×36` Classic Notch and for collapsed Floating Island (`204×36` pill + right `36×36` bubble with `8 pt` gap) inside `736×380` canvas; asserts `shapes.contains(pill_center)`, `shapes.contains(right_bubble_center)`, `!shapes.contains(gap_midpoint)`, and `!shapes.contains(canvas_center_y_120)` (below collapsed pill).
2. `active_region_is_empty_in_fullscreen_modes`: asserts `compute_active_region_shapes` returns empty shapes (`!contains` anywhere) for both `FullscreenMode::Borderless` and `FullscreenMode::Exclusive`, and includes the top-edge bridge strip `(panel_x..panel_x+panel_w, 0..top_y+4)` when `island_top_bridge_hold == true`.
3. `region_shapes_scale_consistently_at_150_percent_dpi`: verifies physical bounds at `scale = 1.5` include the `+2 px` AA pad around pill & bubble while still keeping the `12 px` (`8 pt * 1.5`) bubble gap excluded.
4. `input_bridge_handles_ime_commit_and_cancel`: pushes `WM_IME_STARTCOMPOSITION`, preedit string, commit string, and `WM_IME_ENDCOMPOSITION`, asserting `take_raw_input` emits `Ime::Enabled`, `Ime::Preedit`, `Ime::Commit`, `Ime::Disabled` in exact order, plus `PointerButton` / `MouseWheel` / `Key::Enter` / `Key::Escape` / `Key::Backspace` / `Ctrl+C`/`Ctrl+V` modifier mapping.

- [ ] **Step 2: Implement `src/host/region.rs`, `src/host/input.rs`, `src/host/ole_drop.rs`, and `src/host/mod.rs`**

- `region.rs`: pads each active shape by `+2 px` (clamped inside canvas), except the gap-facing edge between main pill and side bubbles which pads by `+1 px` so the `8 pt` gap stays cleanly open even at 100% DPI.
- `input.rs`: maps Win32 virtual keys (`VK_BACK`, `VK_RETURN`, `VK_ESCAPE`, `VK_TAB`, arrows, Home/End, Delete, `A..Z`, `0..9`), modifiers via `GetKeyState`, clipboard copy/paste via Win32 `OpenClipboard`/`CF_UNICODETEXT`, and `SetCursor` for `CursorIcon::{Default, PointingHand, Text, Grab, Grabbing}`.
- `ole_drop.rs`: moves the existing proven COM `IDropTarget` + `IDataObject` + `DoDragDrop` implementation out of `src/main.rs` cleanly without changing any drag format parsing (`web_drop.rs`).

- [ ] **Step 3: Run tests on Windows CI & verify 0 warnings**

Run: `cargo test host:: -- --nocapture`.  
Expected: all region and input/IME tests PASS with 0 warnings.

- [ ] **Step 4: Commit**

```bash
git add src/host/ src/main.rs
git commit -m "feat(host): add fixed-canvas Win32 host, SetWindowRgn click-through, egui input/IME bridge, and OLE drop module"
```

---

### Task 5: Extract Pure `State` and Migrate Workers (`CoverWorker` → `Magnification.dll`, Raw GPU Buffers)

**Files:**
- Create: `src/state.rs`
- Modify: `src/main.rs` (re-export / wire `mod state;`)

**Interfaces:**
- Consumes: `island`, `lyrics`, `media`, `notify`, `settings`, `tasks`, `updater`, `volume`, `web_drop`
- Produces:
  - `state::State` containing all app state, springs, layout constants (`CANVAS_W = 736.0`, `CANVAS_H = 380.0`, `CLOCK_W = 140.0`, `COL_W = 232.0`, `ISLAND_POMO_W = 204.0`, etc.), `advance(dt)`, `col_base_w()`, `panel_w_now()`, `panel_h_now()`, `top_y_now()`, `island_slots()`, `island_geometry()`, `collapsed_lyrics_active()`, `center_timer_t()`, `pace()`, `wake_motion()`
  - `state::BackdropFrame { w: u32, h: u32, bgra: Vec<u8>, changed: bool }` emitted by `BackdropWorker` (raw `Magnification.dll` capture only — NO CPU `frost_into`!)
  - `state::CoverWorker`: migrated off `BitBlt` + `CreateDIBSection` to `MagnifierGrabber` (`MagSetWindowFilterList(MW_FILTERMODE_EXCLUDE, &notch_hwnd)`), sampling the top strip behind the notch so Minimal mode never self-captures our DirectComposition window
  - `state::CustomBgFrame { w: u32, h: u32, bgra: Vec<u8> }` emitted by `CustomBgWorker` (cropped only — GPU blurs & dims it!)
  - `state::QuickIconRgba { w: u32, h: u32, rgba: Vec<u8> }` emitted by `QuickIconCache` (raw RGBA bytes for `egui::ColorImage::from_rgba_unmultiplied`, zero GDI `HBITMAP` cached!)
  - `state::TextFocusTarget` enum (`None | Todo | CalTitle | QuickSearch | QuickName | QuickCmd`) for clean `egui::TextEdit` ↔ `WS_EX_NOACTIVATE` coordination

- [ ] **Step 1: Write failing unit tests in `src/state.rs`**

Tests to write:
1. `cover_worker_pixel_variance_detects_covered_strip_without_gdi`: tests pure coverage heuristic on raw BGRA frames returned by `MagnifierGrabber` (uniform dark/light strip vs window content variance).
2. `backdrop_worker_skips_unchanged_raw_frames_and_adapts_cadence`: verifies `backdrop_capture_action` adaptive timing (`28 ms` active / `66 ms` motion / `250 ms` idle, paused during resize).
3. `island_priority_swap_and_bouncy_spring_preserved`: verifies Lyrics > Pomodoro > Music > Clock priority, `IslandCenterOverride::{Auto, PreferMusic, PreferPomo}`, and bouncy `island_t` (`ω = 16, ζ = 0.68`, overshoot `> 1.02`, snaps on `reduced_motion`).

- [ ] **Step 2: Implement `src/state.rs`**

- Move `State`, springs, `MagnifierGrabber`, `BackdropWorker` (raw BGRA output), `CoverWorker` (`MagnifierGrabber`-based), `CustomBgWorker` (raw cropped BGRA output), `QuickIconCache` (raw RGBA output), and `WakeEvent` into `src/state.rs`.
- Replace `input_editors: [todo_input::Editor; 5]` with plain `String` buffers (`todo_input`, `cal_input`, `quick_search`, `quick_name_input`, `quick_cmd_input`) + `text_focus: TextFocusTarget` + `request_text_focus: Option<TextFocusTarget>`.

- [ ] **Step 3: Run tests on Windows CI & verify 0 warnings**

Run: `cargo test state:: -- --nocapture`.  
Expected: PASS with 0 warnings.

- [ ] **Step 4: Commit**

```bash
git add src/state.rs src/main.rs
git commit -m "refactor(state): extract pure State and migrate Cover/Backdrop/CustomBg/QuickIcon workers to GPU-ready raw buffers"
```

---

### Task 6: Core `egui` UI — Collapsed Notch/Island/Bubbles/Toast, Expanded Header, Music/Lyrics, Pomodoro, & Notifications

**Files:**
- Create: `src/ui/notch.rs`
- Create: `src/ui/header.rs`
- Create: `src/ui/music.rs`
- Create: `src/ui/pomo.rs`
- Create: `src/ui/notif.rs`
- Modify: `src/ui/mod.rs` (export submodules + `draw_notch_ui(ctx, state, textures) -> UiActions`)

**Interfaces:**
- Consumes: `state::State`, `island::{IslandGeometry, IslandSlots, BubbleKind, IslandCenterOverride}`, `ui::theme`, `ui::widgets`, `gpu::egui_pass::TextureRegistry`
- Produces:
  - `ui::UiActions` struct (side-effect intents returned to Win32 host rather than calling Win32 inside `egui` closures: `open_settings: bool`, `start_shelf_drag: Option<Vec<String>>`, `open_quick_browse: bool`, `open_notice_app: bool`, `request_focus_hwnd: Option<bool>`, `request_layout_region: bool`, `settings_changed: bool`)
  - `ui::notch::draw_collapsed(ctx, state, textures, &mut actions)` (Classic Notch clock/art/waveform/lyrics/timer, Floating Island pill + `BubbleKind::{Music, Pomo, Notif}` click-only bubbles with in-place swap & 450 ms hover suppress, notification toast pill, Minimal sliver)
  - `ui::header::draw_header(ctx, state, panel_rect, reveal, &mut actions)` (7 icon tabs, gliding active capsule + translucent hover pill + `1.5 pt` micro-lift, Clear, Gear, Shelf breadcrumb)
  - `ui::music::draw_music_tab(...)`, `ui::pomo::draw_pomo_tab(...)`, `ui::notif::draw_notif_tab(...)`

- [ ] **Step 1: Write failing headless `egui` rendering/interaction tests in `src/ui/notch.rs` and `src/ui/music.rs`**

Tests to write:
1. `collapsed_island_bubble_click_swaps_lyrics_and_pomo_in_place`: feeds a pointer click at the right `BubbleKind::Pomo` center into `egui::Context::run` calling `draw_collapsed`, asserts `state.island_center_override == IslandCenterOverride::PreferPomo`, `!state.expanded`, and `state.island_hover_suppress_until.is_some()`.
2. `music_pomo_notif_tabs_render_cleanly_across_all_states`: drives `egui::Context::run` for `TAB_MUSIC` (idle, playing, synced lyrics + manual scroll Follow pill, plain lyrics, failed retry), `TAB_POMO` (idle + running + stepper), and `TAB_NOTIF` (empty + 5 notices + dismiss) without panicking and verifies click targets mutate `State` accurately.

- [ ] **Step 2: Implement `src/ui/notch.rs`, `src/ui/header.rs`, `src/ui/music.rs`, `src/ui/pomo.rs`, and `src/ui/notif.rs`**

- All coordinates live inside the fixed `CANVAS_W × CANVAS_H` `egui::CentralPanel` (transparent fill, zero margin/frame), offset by `(origin_x, top_y_now())` matching `SilhouetteUniforms` pixel-for-pixel.
- Music tab preserves exact `NP_W = 460`, `EXP_H = 196` / `NP_LYRICS_H = 300`, artwork glide from collapsed `22×22` to expanded `72×72` / `44×44` lyrics thumbnail, click-to-seek lyric lines, vertical wheel manual scroll + 6 s timeout + floating `Follow` pill, scrubber drag, and per-app volume slider (`volume::VolumeSession`, never system volume).

- [ ] **Step 3: Run tests on Windows CI & verify 0 warnings**

Run: `cargo test ui:: -- --nocapture`.  
Expected: PASS with 0 warnings.

- [ ] **Step 4: Commit**

```bash
git add src/ui/
git commit -m "feat(ui): implement egui collapsed Notch/Island, header, Music/Lyrics, Pomodoro, and Notifications"
```

---

### Task 7: Productivity & Drag-Drop `egui` Tabs — Calendar, To-do, Quick Access, & Shelf (`egui::TextEdit` + Focus Policy)

**Files:**
- Create: `src/ui/calendar.rs`
- Create: `src/ui/todo.rs`
- Create: `src/ui/quick.rs`
- Create: `src/ui/shelf.rs`
- Modify: `src/ui/mod.rs` (wire all 7 tabs in `draw_notch_ui`)

**Interfaces:**
- Consumes: `state::State`, `tasks::{CalendarState, TodoItem, QuickItem}`, `ui::UiActions`, `host::ole_drop`
- Produces:
  - `ui::calendar::draw_calendar_tab(...)`
  - `ui::todo::draw_todo_tab(...)`
  - `ui::quick::draw_quick_tab(...)`
  - `ui::shelf::draw_shelf_tab(...)`
  - `ui::sync_text_edit_activation(state: &mut State, any_text_focused: bool, actions: &mut UiActions)` (sets `actions.request_focus_hwnd = Some(true)` when a text input gains focus and `Some(false)` / resets `state.text_focus = TextFocusTarget::None` on collapse or blur)

- [ ] **Step 1: Write failing tests in `src/ui/todo.rs`, `src/ui/calendar.rs`, `src/ui/quick.rs`, and `src/ui/shelf.rs`**

Tests to write (including Review Focus #5):
1. `text_edit_activation_resets_on_collapse_or_blur`: focuses To-do `egui::TextEdit` via click, asserts `actions.request_focus_hwnd == Some(true)` and `state.text_focus == TextFocusTarget::Todo`; then collapses notch (`state.expanded = false`) and runs one frame, asserting `state.text_focus == TextFocusTarget::None` and `actions.request_focus_hwnd == Some(false)`.
2. `quick_browse_writes_path_into_cmd_buffer_and_fills_empty_name`: calls `apply_quick_browse_path(&mut state, r"C:\Tools\MyApp.exe")`, verifies `state.quick_cmd_input` and auto-filled `state.quick_name_input == "MyApp"`, and verifies `draw_quick_tab` renders it cleanly.
3. `calendar_todo_shelf_tabs_render_and_mutate_state`: drives Calendar composer (title + 15-min stepper + All-day + Save), To-do add/toggle/delete, and Shelf folder drill-in / drag-out trigger (`actions.start_shelf_drag`) via `egui::Context::run`.

- [ ] **Step 2: Implement `src/ui/calendar.rs`, `src/ui/todo.rs`, `src/ui/quick.rs`, and `src/ui/shelf.rs`**

- All 5 text fields use custom-styled borderless dark `egui::TextEdit::singleline` (matching Wisp's `#262629` input pills with `BLUE` focus ring, zero default `egui` chrome).
- Calendar preserves exact `CAL_W = 440, CAL_H = 260`, directional `cal_month_mix` transitions, `RED` today/selected accent, and strictly user-typed events only.
- Quick Access preserves `QUICK_W = 440, QUICK_H = 250`, `+ Add` / `Browse` (`actions.open_quick_browse = true`), async `TextureHandle` app icons, and smooth drag-to-reorder with top/bottom edge auto-scroll.
- Shelf preserves `EXP_W = 640`, `BLUE` drag-over drop highlight, folder grouping/ungrouping, breadcrumb navigation, and drag-out threshold (`>= 6 pt`) returning `actions.start_shelf_drag = Some(paths)`.

- [ ] **Step 3: Run tests on Windows CI & verify 0 warnings**

Run: `cargo test ui:: -- --nocapture`.  
Expected: PASS with 0 warnings.

- [ ] **Step 4: Commit**

```bash
git add src/ui/
git commit -m "feat(ui): implement egui Calendar, To-do, Quick Access, and Shelf tabs with native TextEdit"
```

---

### Task 8: Standalone `egui + wgpu` Settings Window (`620×420`)

**Files:**
- Create: `src/ui/settings.rs`
- Modify: `src/ui/mod.rs` (export `pub mod settings;`)

**Interfaces:**
- Consumes: `state::State`, `settings::{Settings, min_blur_for_style, effective_bg_blur}`, `updater::Updater`, `gpu::{GpuContext, SurfaceHost, EguiPass, SilhouettePass}`
- Produces:
  - `ui::settings::SettingsSection` (`Notch`, `General`, `Appearance`, `Updates`)
  - `ui::settings::SettingsWindowGpu` (lazy `hwnd`, `SurfaceHost`, `EguiPass`, `Win32InputBridge`, springs `nav_y`, `notch_style_t`, `style_t`, `opacity_t`, `framing_t`, `auto_switch_t`, `blur_th_t`)
  - `SettingsWindowGpu::open(&mut self, gpu: &GpuContext, state: &mut State)` / `hide(&mut self)` (drops `SurfaceHost` swapchain on hide to free VRAM)
  - `SettingsWindowGpu::render_frame(&mut self, gpu: &GpuContext, silhouette: &SilhouettePass, state: &mut State) -> SettingsActions`
  - `ui::settings::blur_slider_value(frac: f32, bg_style: u32) -> u32` (enforces `1..=30` for Frost/Aura/Slate, `0..=30` for Image)

- [ ] **Step 1: Write failing tests in `src/ui/settings.rs`**

Tests to write:
1. `settings_blur_slider_enforces_min_1px_for_glass_and_0px_for_image`: asserts `blur_slider_value(0.0, 0|1|2) == 1`, `blur_slider_value(1.0, 0|1|2) == 30`, `blur_slider_value(0.0, 4) == 0`, and clicking a glass style tile when `bg_blur == 0` bumps `state.settings.bg_blur` to `1`.
2. `settings_all_four_sections_render_and_respect_modal_guard`: renders `Notch`, `General`, `Appearance`, and `Updates` via `egui::Context::run`, verifies Notch|Island switch triggers `wake_motion()`, Opacity pills update `70/80/90/100`, and `modal_dialog_open == true` blocks close/quit actions.

- [ ] **Step 2: Implement `src/ui/settings.rs`**

- Reproduces the exact `620×420` Apple dark-mode Settings popup: `168 pt` sidebar with gliding blue active capsule + version footer (`Wisp X.Y.Z` + neutral `Quit Wisp`), titlebar drag region (`WM_NCHITTEST -> HTCAPTION` outside close button), `Notch` (Notch|Island segmented control + 4 switch rows), `General` (3 switch rows), `Appearance` (5 style cards, conditional Image Choose/Reset + Framing, Blur radius slider `1–30 px` on glass / `0–30 px` on Image, Opacity `70/80/90/100`), and `Updates` (auto-check switch, status, progress bar, release notes, action/Cancel, local log card).

- [ ] **Step 3: Run tests on Windows CI & verify 0 warnings**

Run: `cargo test ui::settings -- --nocapture`.  
Expected: PASS with 0 warnings.

- [ ] **Step 4: Commit**

```bash
git add src/ui/settings.rs src/ui/mod.rs
git commit -m "feat(settings): implement standalone egui + wgpu Settings window"
```

---

### Task 9: Full Cutover in `src/main.rs`, Delete All Legacy GDI/GDI+ Code, Update `--smoke-test` & Docs, Verify Green Windows CI

**Files:**
- Modify: `src/main.rs` (cut over completely to `gpu::*`, `host::*`, `state::*`, `ui::*`; remove all legacy GDI/GDI+ drawing, `UpdateLayeredWindow`, `CreateDIBSection`, `BitBlt`, `cached_text`, `frost_into`, and old monolith UI code)
- Delete: `src/render.rs`
- Delete: `src/settings_win.rs`
- Delete: `src/todo_input.rs`
- Modify: `CLAUDE.md`, `docs/BEHAVIOR.md`, `README.md`, `UNRELEASED.md` (git-ignored)

**Interfaces:**
- Consumes: all modules from Tasks 1–8 (`gpu`, `host`, `state`, `ui`) and all 11 preserved backend modules
- Produces: final `wisp.exe` with 100% `egui + wgpu` rendering, 0% GDI/GDI+ UI code, updated `--smoke-test` writing `PASS: gpu egui+wgpu rendering; ...` to `smoke-result.txt`

- [ ] **Step 1: Wire the complete `egui + wgpu` frame loop and Win32 `WndProc` in `src/main.rs`**

- Frame loop (`0x8001` tick):
  1. Advances `State::advance(dt)` and polls media, lyrics, notifications, updater, backdrop, cover, custom bg, and quick icons.
  2. Updates `SetWindowRgn` via `host::region::apply_window_region` only when quantized active shapes change.
  3. On `PACE_IDLE` with no dirty flag: skips GPU submission completely (0 idle GPU frames).
  4. When dirty or animating (`PACE_MOTION` / `PACE_AMBIENT`): runs Pass 1 (`BackdropGpu` if expanded glass/image), Pass 2 (`EguiPass::render` with `ui::draw_notch_ui`), Pass 3 (`SilhouettePass::render` → `SurfaceHost::present` + `dcomp.Commit()`), and renders `SettingsWindowGpu` if open & dirty.
- Update `--smoke-test` sequence:
  1. Exercises collapsed → playing → expanded (`NP_W × EXP_H`) → OLE shelf drag enter/leave/drop (`0x8004`–`0x8006`) → folder group/ungroup → collapse (`CLOCK_W × COL_H`).
  2. Verifies `ActiveRegionShapes` contains pill center and excludes transparent canvas margin & Island `8 pt` gap.
  3. On offscreen WARP target, reads back the final rendered GPU frame and verifies non-zero opaque alpha inside pill + exact `0` alpha in transparent margin.
  4. Writes `PASS: gpu egui+wgpu rendering; expanded 460x196, collapsed 140x36; shelf integration & folder grouping verified; mode transition verified; ...` to `smoke-result.txt`.

- [ ] **Step 2: Delete `src/render.rs`, `src/settings_win.rs`, and `src/todo_input.rs`, and verify zero leftover GDI/GDI+ UI symbols**

Run:
```bash
git rm src/render.rs src/settings_win.rs src/todo_input.rs
grep -rn "gdiplus\|UpdateLayeredWindow\|CreateDIBSection\|BitBlt\|cached_text\|frost_into" src/ || echo "CLEAN: zero legacy GDI/GDI+ UI symbols"
```
Expected: `CLEAN: zero legacy GDI/GDI+ UI symbols` (zero matches across `src/`).

- [ ] **Step 3: Update documentation (`CLAUDE.md`, `docs/BEHAVIOR.md`, `README.md`, and git-ignored `UNRELEASED.md`)**

Document the `egui + wgpu` (DX12 + DirectComposition) GPU architecture, fixed-canvas `SetWindowRgn`, WGSL Dual Kawase blur & SDF silhouette shaders, native `egui::TextEdit` IME support, and updated module map.

- [ ] **Step 4: Run formatting check, commit, push PR into `dev`, and verify full Windows CI**

Run locally:
```bash
rustfmt --edition 2021 --check src/main.rs src/state.rs src/gpu/*.rs src/host/*.rs src/ui/*.rs
```
Push `feat/egui-wgpu-ui` and open a draft/ready PR into `dev` (`--base dev`), then inspect full Windows CI logs (`cargo test --locked`, `cargo build --release --locked`, `--smoke-test`) and fetch the `wisp-exe` artifact URL.  
Expected: all unit tests pass, 0 compiler warnings, `smoke-result.txt` starts with `PASS`, `wisp-exe` artifact uploaded.
