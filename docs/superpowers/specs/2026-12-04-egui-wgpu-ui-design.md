# Wisp `egui + wgpu` Full GPU UI Migration Design

**Date:** 2026-12-04  
**Base branch:** `dev` (`f0dacae`, including Floating Island + side bubbles, Lyrics priority, bouncy Notch↔Island morph, Magnification backdrop blur, compact collapsed widths)  
**Target branch:** `feat/egui-wgpu-ui` → PR into `dev`  
**Status:** Approved (ready for implementation plan)

---

## 1. Intent and Why

Wisp currently renders its entire UI on the CPU with GDI+ (`src/render.rs`) and GDI (`cached_text`) into a 32-bit DIB, then uploads the bitmap to DWM every frame via `UpdateLayeredWindow` and resizes the OS window on every animation frame with `SetWindowPos`. Even with tuned springs and adaptive backdrop capture, CPU rasterization + per-frame `SetWindowPos` + `UpdateLayeredWindow` limits smoothness and causes frame-time jitter on high-refresh displays.

The goal of this project is to migrate **100% of Wisp's UI and rendering** onto **`egui` + `wgpu`** with real GPU hardware acceleration (DX12 + DirectComposition), eliminating all GDI/GDI+ UI rendering and per-frame OS window resizes so animations run smoothly at native display refresh rates (60–240 Hz) with zero GDI/GDI+ code left behind.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **100% `egui + wgpu` UI with zero GDI/GDI+ UI rendering left:** delete `src/render.rs`, `src/settings_win.rs`, and `src/todo_input.rs`; remove `gdiplus.dll` FFI, `CreateDIBSection` (including in `CoverWorker`), `BitBlt`, `UpdateLayeredWindow`, `cached_text`, and CPU `frost_into`.
- **True GPU hardware acceleration & silky animations:** fixed-canvas transparent Win32 windows backed by `wgpu` (DX12) + DirectComposition premultiplied-alpha flip-model swapchains — zero `SetWindowPos` / zero swapchain `ResizeBuffers` during animations.
- **Full feature parity with `dev` (`f0dacae`):**
  - Collapsed Classic Notch (concave top shoulders) and Floating Island pill (`top_y = 10 pt`, bouncy Notch↔Island morph, adaptive right-first circular side bubbles with cross-process click-through `8 pt` gaps, Lyrics > Pomodoro > Music > Clock priority, in-place bubble swap, top-edge Minimal sliver with no hover-bounce, collapsed notification toast pill).
  - All 7 expanded tabs: Music / Synced & Plain Lyrics, Calendar (month grid + agenda + composer), To-do, Pomodoro, Shelf (real OLE file & browser drag-in, folder grouping, drag-out), Quick Access (search, +Add, Browse, drag-reorder, async app icons), and Notifications.
  - Native `egui::TextEdit` for all 5 text inputs (To-do, Calendar title, Quick Access search, Quick Access `+ Add` Name/Command), giving full Windows IME composition, Ctrl+Arrow word navigation, selection, clipboard, and undo/redo while retiring manual `src/todo_input.rs`.
  - Standalone Settings popup (`Notch`, `General`, `Appearance`, `Updates`) rendered on `egui + wgpu` sharing the same `wgpu::Device`.
  - GPU-accelerated frosted glass backdrop (`Frost`, `Aura`, `Slate`, minimum `1 px` blur, `Magnification.dll` capture excluding Wisp's own HWND) + `OLED` + `Image` (custom wallpaper with GPU blur & framing).
- **Preserve Apple dark-mode visual language:** exact `WHITE` / `SECONDARY` / `TERTIARY` hierarchy, `RED` calendar accent, `BLUE` drop/focus accent, two-weight Regular (400) + Medium (500) typography using locally installed `SF Pro Display` when present and falling back to bundled **Inter** (`assets/fonts/Inter-Regular.ttf`, `Inter-Medium.ttf`, keeping `Inter-LICENSE.txt`), no card borders, no new accent colors.
- **Preserve all 11 non-UI backend modules intact:** `media.rs`, `lyrics.rs`, `volume.rs`, `tasks.rs`, `notify.rs`, `updater.rs`, `settings.rs`, `tray.rs`, `diagnostics.rs`, `web_drop.rs`, `island.rs` (pure math/state).
- **0% idle GPU usage:** render on demand only when animating, hovering/interacting, or receiving ambient/backdrop/clock updates.
- **Full CI verifiability on `windows-latest` (`stable-x86_64-pc-windows-gnu`):** `cargo test --locked`, `cargo build --release --locked`, and `wisp.exe --smoke-test` all pass cleanly on headless Windows runners (WARP software adapter).

### Non-Goals
- Cross-platform Linux/macOS support (Wisp remains Windows 10/11 only).
- Redesigning UX flows, color palettes, or adding new user-facing features beyond `dev` parity.
- Rewriting non-UI Windows subsystems (SMTC media, LRCLIB/NetEase lyrics, Core Audio volume, toast listener, updater, tray icon `HICON` required by `Shell_NotifyIconW`).

### Anti-Goals (Failure Conditions)
- **No leftover GDI/GDI+ UI rendering** anywhere in the notch or Settings window.
- **No focus stealing** when hovering or clicking the notch during normal use (fullscreen/borderless games or active apps keep focus except when explicitly editing a text field).
- **No opaque bounding box blocking clicks** in the transparent margin around the notch/island or inside the `8 pt` gap between the Island pill and side bubbles.
- **No broken OLE drag-and-drop** (both Explorer file drops, browser image/URL drops, and dragging files *out* of Shelf must continue working).
- **No broken screenshots / self-capture ghosting** on `Frost`/`Aura`/`Slate` (`Magnification.dll` exclusion must continue excluding Wisp's notch HWND without using `WDA_EXCLUDEFROMCAPTURE`).
- **No weakening of `src/updater.rs` security checks** or privacy guarantees (no new network calls, no sensitive logging).
- **No CI crash on WARP:** `CreateSwapChainForComposition` failing on headless software WARP must never panic `--smoke-test` or desktop fallback.

---

## 3. Constraints

- **Toolchain:** `stable-x86_64-pc-windows-gnu` on Windows 10/11 (same as `.github/workflows/rust.yml` and `release.yml`). Proven compatible in `spike/egui-notch` with `egui 0.38`, `egui-wgpu 0.38`, `wgpu 30.0`, `raw-window-handle 0.6`.
- **Fonts & Licensing:** Keep Wisp's existing two-weight Regular (400) + Medium (500) typography: load locally installed `SF Pro Display` Regular/Medium font files from Windows Fonts registry (`HKLM`/`HKCU\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts`) when present (never bundling SF Pro), falling back to the existing bundled `assets/fonts/Inter-Regular.ttf` and `assets/fonts/Inter-Medium.ttf` (`Inter-LICENSE.txt` still ships with every build). No new font files are added to `assets/fonts/`.
- **Tray Icon Exception:** Windows `Shell_NotifyIconW` (`src/tray.rs`) requires a Win32 `HICON`; keeping `HICON` creation strictly inside `src/tray.rs` is an OS API requirement, not UI rendering.
- **No slow work on UI thread:** Disk I/O, network, screen capture (`BackdropWorker`), image decoding (`CustomBgWorker`), and app icon extraction (`QuickIconCache`) stay on worker threads and pass decoded RGBA/BGRA buffers over channels to upload to `wgpu::Texture` / `egui::TextureHandle`.
- **Binary size trade-off (accepted):** Adopting `egui + egui-wgpu + wgpu` increases the release binary from ~1.8 MB to ~9–12 MB and adds the `wgpu`/`egui` dependency graph; release profile keeps `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.

---

## 4. Approaches Considered

### Approach 1 — Custom Win32 + DirectComposition (`WS_EX_NOREDIRECTIONBITMAP`) + `egui` + `egui-wgpu` *(Chosen)*
- **How it works:** Keep Wisp's native Win32 HWNDs (notch + lazy Settings popup) with `WS_EX_NOREDIRECTIONBITMAP` and bind `wgpu` directly to `IDCompositionVisual` via `wgpu::SurfaceTargetUnsafe::CompositionVisual` (`CompositeAlphaMode::PreMultiplied`). Use `SetWindowRgn` synced to the active pill/bubbles/panel union (with zero `SetWindowPos` and zero swapchain resize) so both cross-process mouse input and cross-process OLE `DoDragDrop` pass cleanly through transparent margins, `8 pt` Island bubble gaps, and fullscreen `Borderless`/`Exclusive` modes. `egui` + `egui-wgpu` draws 100% of the UI (including native `egui::TextEdit` for all text inputs), paired with two small WGSL shaders (Dual Kawase GPU backdrop blur + analytical Notch/Island SDF silhouette mask). A small Win32 → `egui::RawInput` bridge (~250 lines) feeds pointer, wheel, keyboard/IME, DPI, cursor, and clipboard events into `egui::Context`.
- **Trade-offs:** Requires maintaining the ~400-line Win32/DComp + `RawInput` host layer, in exchange for complete, unconflicted control over `WS_EX_NOACTIVATE`, kernel-level cross-process click-through & OLE drag-through (`SetWindowRgn`), OLE `IDropTarget` + `DoDragDrop`, `Shell_NotifyIconW`, zero-fringe premultiplied DComp alpha, and clean headless WARP offscreen fallback for `--smoke-test`.

### Approach 2 — `eframe` (`winit` + `egui` + `wgpu`) + Win32 HWND Subclassing *(Rejected)*
- **How it works:** Let `eframe`/`winit` own the event loop, `wgpu` surfaces, and multi-viewport Settings window, then subclass the HWND (`SetWindowSubclass`) to inject `WS_EX_NOACTIVATE`, `WM_NCHITTEST`, OLE `IDropTarget`, and tray callbacks.
- **Why rejected:** `winit` owns `RegisterDragDrop` (conflicting with Wisp's OLE `IDropTarget` for browser image/URL drops and Shelf drag-out), lacks native `WS_EX_NOACTIVATE` and per-region `HTTRANSPARENT` support, uses redirected transparency rather than clean DirectComposition flip-model premultiplied alpha on Windows, and makes deterministic `--smoke-test` control brittle across `winit` updates.

### Approach 3 — Direct2D + DirectWrite + DirectComposition *(Rejected)*
- **How it works:** Keep custom immediate-mode UI and swap `src/render.rs` to D2D1/DirectWrite via `windows`.
- **Why rejected:** Owner explicitly chose **`egui + wgpu`** for GPU rendering plus a real UI toolkit across all screens.

---

## 5. System Architecture

### 5.1 Module Structure

Decompose the current ~19.8k-line `src/main.rs` monolith into clean, testable layers while preserving all 12 existing backend modules:

```
src/
  main.rs                 # Entry point, CLI flags (--smoke-test), Win32 message loop & wiring
  state.rs                # App State, spring integrators, page/animation state machines (pure Rust)
  island.rs               # (Existing, kept) Island slot priority, geometry, hit math, SDF constants
  gpu/
    mod.rs                # Shared wgpu Instance/Adapter/Device/Queue, DX12 + WARP detection
    surface.rs            # DirectComposition host (IDCompositionDevice/Target/Visual + wgpu Surface)
                          # + offscreen wgpu::Texture fallback for headless/WARP smoke tests
    backdrop.rs           # GPU Dual Kawase blur + tint pipeline (backdrop_blur.wgsl) & texture uploads
    silhouette.rs         # Analytical Notch/Island/Settings SDF composite pass (silhouette.wgsl)
    egui_pass.rs          # egui_wgpu::Renderer wrapper, Inter font loader, texture manager
    shaders/
      backdrop_blur.wgsl  # Downsample/upsample Dual Kawase blur + style tint/dim
      silhouette.wgsl     # Premultiplied-alpha SDF mask for Classic Notch, Floating Island, Bubbles, Settings
  host/
    mod.rs                # Fixed-canvas notch HWND, lazy Settings HWND, monitor/DPI/fullscreen/topmost
    input.rs              # Win32 -> egui::RawInput bridge (mouse, wheel, keyboard, IME, clipboard, cursor)
    region.rs             # Pure active-shape HRGN builder (SetWindowRgn) + hit-test geometry helpers
    ole_drop.rs           # Existing COM IDropTarget + DoDragDrop extracted cleanly from main.rs
  ui/
    mod.rs                # Apple dark-mode egui Style/palette tokens, shared custom widgets (pill, switch, slider, scroll)
    notch.rs              # Collapsed Classic Notch, Floating Island, side bubbles, toast notice, Minimal sliver
    header.rs             # Expanded tab header with gliding active/hover capsule, Clear, Gear, breadcrumb
    music.rs              # Now Playing + synced/plain lyrics + scrubber + volume slider
    calendar.rs           # Month grid (directional transition) + agenda + event composer (egui::TextEdit)
    todo.rs               # To-do list + inline composer (egui::TextEdit) + spring checkboxes
    pomo.rs               # Pomodoro ring, controls, duration stepper
    shelf.rs              # File shelf, folder drill-in, drag-in drop zone, drag-out trigger
    quick.rs              # Quick Access search + +Add/Browse form (egui::TextEdit), drag-reorder cards, app icons
    notif.rs              # Notification center cards, scroll, dismiss cascade, Clear All
    settings.rs           # Standalone Settings window UI (Notch, General, Appearance, Updates)
  # Existing non-UI backend modules kept intact:
  diagnostics.rs, lyrics.rs, media.rs, notify.rs, settings.rs,
  tasks.rs, tray.rs, updater.rs, volume.rs, web_drop.rs
```

`src/render.rs`, `src/settings_win.rs`, and `src/todo_input.rs` are completely replaced and deleted once migration completes.

### 5.2 Fixed-Canvas Zero-Resize Windowing & Cross-Process Click-/Drag-Through (`SetWindowRgn`)

- **Notch HWND:**
  - Styles: `WS_POPUP | WS_VISIBLE`, ExStyles: `WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`.
  - Fixed logical canvas size: **`CANVAS_W = 736.0 pt`**, **`CANVAS_H = 380.0 pt`** (covers max expanded width `EXP_W = 640 pt` + side margins, max collapsed lyrics `MAX_LYRIC_W = 620 pt`, max height `ISLAND_TOP_GAP (10) + NP_LYRICS_H (300) + bottom shadow/overshoot padding`).
  - Anchored horizontally centered at `y = 0` on the primary monitor (`x = (screen_w - canvas_w_px) / 2, y = 0`).
  - **Zero `SetWindowPos` and zero swapchain resize during any animation** (expand, collapse, tab switch, lyrics expand, bubble pop, toast, Minimal sliver, Notch↔Island bounce). Swapchain only reconfigures on `WM_DPICHANGED`, `WM_DISPLAYCHANGE`, or `SurfaceError::Lost/Outdated`.
  - **Coordinate convention:** All logical UI drawing is centered horizontally inside `CANVAS_W` (`origin_x = (CANVAS_W - geom.total_w) * 0.5`, `origin_y = top_y_now()`). Every layout constant (`CLOCK_W = 140`, `COL_W = 232`, `ISLAND_POMO_W = 204`, `COL_H = 36`, `BUBBLE_SIZE = 36`, `BUBBLE_GAP = 8`, `EXP_W = 640`, `NP_W = 460`, etc.) carries over from `dev` unchanged.
- **Cross-Process Click-Through & OLE Drag-Through (`src/host/region.rs`):**
  - On Windows, `WM_NCHITTEST -> HTTRANSPARENT` only forwards within the same thread and is ignored by cross-process `WindowFromPoint` (including Explorer/Chrome OLE `DoDragDrop`), which would let a fixed `736 × 380` HWND intercept drags over empty space below a collapsed `140 × 36` pill.
  - Instead, `src/host/region.rs` updates the HWND's kernel window region via **`SetWindowRgn(hwnd, hrgn, 0)`** (`bRedraw = FALSE`) whenever the quantized active footprint changes (still **zero `SetWindowPos`** and **zero DXGI swapchain `ResizeBuffers`**!).
  - Pure function `compute_active_region_shapes(&State) -> ActiveRegionShapes` computes the exact physical-pixel region union (`CombineRgn(RGN_OR)`), padded by `+2 px` outside the SDF boundary so analytical anti-aliased edges are never clipped while transparent margins and the `8 pt` Island bubble gaps remain 100% excluded:
    - **`FullscreenMode::Exclusive` or `FullscreenMode::Borderless`:** empty `0 × 0` region (`CreateRectRgn(0, 0, 0, 0)`) — guarantees instant cross-process click-through and OLE drag-through in both fullscreen modes without needing `WS_EX_LAYERED | WS_EX_TRANSPARENT`. (In `Exclusive`, rendering is also skipped; in `Borderless`, the notch remains visible yet untouchable/click-through, matching `dev`!)
    - **Expanded (`expanded` or `progress > 0.01`):** rounded rect covering `(panel_x..panel_x + panel_w, top_y..top_y + panel_h)` — plus the top bridge strip `(panel_x..panel_x + panel_w, 0..top_y + 4)` while `island_top_bridge_hold` is active (preserving the Minimal-sliver expand fix from `dev`).
    - **Toast (`notice_shown()`):** rounded rect covering the notification toast pill.
    - **Collapsed Classic Notch:** rect covering `(pill_x..pill_x + pill_w, 0..col_h)`.
    - **Collapsed Floating Island:** union of `MainPill` rounded rect + `CreateEllipticRgn` for active `LeftBubble` (`bubble_l_t > 0.05`) + `CreateEllipticRgn` for active `RightBubble` (`bubble_r_t > 0.05`). The `8 pt` gaps and all empty canvas space lie outside the region so mouse clicks, hovers, and cross-process OLE drags pass straight through to windows underneath.
  - `WM_MOUSEMOVE` / `WM_MOUSELEAVE` naturally fire only when entering/leaving the active `HRGN`, and `IDropTarget::DragEnter` only fires when dragging directly onto the active pill/panel!
  - *(Phase 1 early desktop verification note: verify on real Windows 10/11 that `SetWindowRgn` on `WS_EX_NOREDIRECTIONBITMAP` does not visually clip the DirectComposition surface beyond the +2 px AA pad and preserves `Borderless` visibility; if `SetWindowRgn` hides visuals in `Borderless`, `Borderless` uses `WS_EX_TRANSPARENT` + `WM_NCHITTEST` or skips visual clipping while keeping active-region `SetWindowRgn` in normal mode.)*
- **Settings HWND:**
  - Fixed logical size `620 × 420 pt`, `WS_POPUP | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP`, non-topmost, draggable via titlebar (`WM_NCHITTEST` returns `HTCAPTION` in the titlebar outside the close button), lazily creates its `IDCompositionTarget` + `wgpu::Surface` on open and releases the swapchain on hide so VRAM returns to ~0 when closed.

### 5.3 GPU Rendering Pipeline (3 Passes per Frame)

All rendering shares one `wgpu::Instance` (`Backends::DX12`, with fallback to `Backends::PRIMARY`) and one `wgpu::Device` + `wgpu::Queue`.

1. **Pass 1 — GPU Backdrop Blur & Self-Excluding Minimal-Mode Capture (`src/gpu/backdrop.rs`, `backdrop_blur.wgsl`)**:
   - **Self-excluding capture (`Magnification.dll`):**
     - Both `BackdropWorker` (when expanded on `Frost`/`Aura`/`Slate`) and `CoverWorker` (Minimal mode coverage detection when collapsed) use `MagnifierGrabber` (`MagSetWindowFilterList(MW_FILTERMODE_EXCLUDE, &notch_hwnd)`). Migrating `CoverWorker` off `BitBlt` + `CreateDIBSection` simultaneously eliminates the last `CreateDIBSection` call AND prevents Minimal mode from self-capturing our non-layered `WS_EX_NOREDIRECTIONBITMAP` DirectComposition visual (since `BitBlt` without `CAPTUREBLT` only skipped `WS_EX_LAYERED` windows).
     - **Degradation policy (decision):** Never use `WDA_EXCLUDEFROMCAPTURE` (preserving screenshots of Wisp). If on any Windows setup `MagnifierGrabber` is unavailable or fails to exclude the DComp visual, `Frost`/`Aura`/`Slate` gracefully degrade to clean premultiplied DirectComposition translucency (`translucent_bg_color`) rather than self-capturing or falling back to GDI. *(Phase 1 explicitly tests `MagSetWindowFilterList` exclusion against a `WS_EX_NOREDIRECTIONBITMAP` DComp visual on Windows 10/11.)*
   - **Frost / Aura / Slate (`bg_style <= 2`, `bg_opacity < 100`, `bg_blur >= 1` enforced by `settings::effective_bg_blur`, skipped when `progress <= 0.001`):**
     - `BackdropWorker` captures raw desktop BGRA pixels at the fixed canvas footprint `(x0, y0 = 0, canvas_w_px, canvas_h_px)`. Because the canvas stays fixed at `y0 = 0`, `BackdropWorker` no longer needs origin invalidation on Notch↔Island `top_y` shifts.
     - Adaptive capture cadence from `dev` stays intact (`~30 FPS` active / `~15 FPS` motion / `4 Hz` static with unchanged-pixel skip; paused during expand/collapse resize springs).
     - Raw BGRA uploads to a reusable `wgpu::Texture` (`queue.write_texture`) only when a new frame arrives; **Dual Kawase blur** (1–4 downsample + upsample ping-pong passes scaled by `effective_bg_blur`) + style tint/opacity runs on the GPU (<0.2 ms) into `backdrop_blurred_tex`. Changing Blur/Opacity/Style/Aura tint re-runs the GPU blur shader immediately on the cached raw texture with zero screen capture.
   - **Image (`bg_style == 4`):**
     - `CustomBgWorker` decodes and crops `background.png` off the UI thread, uploads once to `custom_bg_raw_tex`, and runs the same GPU Dual Kawase blur + dim pass whenever blur/opacity/framing changes.

2. **Pass 2 — `egui` UI Render (`src/gpu/egui_pass.rs`)**:
   - Drives `egui::Context::run(raw_input, |ctx| ...)` to produce `FullOutput` (meshes, texture deltas, cursor icon, clipboard/IME output).
   - `egui_wgpu::Renderer` renders the `egui` primitives with `LoadOp::Clear(TRANSPARENT)` into an offscreen premultiplied-alpha `scene_tex` (`Bgra8UnormSrgb`, sized to physical canvas pixels).
   - **Fonts:** Two-weight Regular (400) + Medium (500) typography registered in `egui::FontDefinitions` (`FontFamily::Proportional` for Regular, `FontFamily::Name("medium")` for Medium): checks Windows Fonts registry for locally installed `SF Pro Display` Regular/Medium `.otf`/`.ttf` first, falling back to embedded `assets/fonts/Inter-Regular.ttf` and `assets/fonts/Inter-Medium.ttf` (zero GDI font handles, zero new bundled font assets).
   - **Text Inputs & IME:** All 5 text fields (To-do, Calendar title, Quick Access search, Quick Access `+ Add` Name/Command) use styled `egui::TextEdit` widgets driven by `WM_CHAR` / `WM_KEYDOWN` / `WM_IME_COMPOSITION` → `egui::Event::{Text, Key, Ime}` and `FullOutput.platform_output.commands` (clipboard copy/cut), retiring `src/todo_input.rs`. Quick Browse (`WM_QUICK_BROWSE`) writes the chosen path directly into `State`'s bound `String` buffer.
   - **Textures:** Album artwork, notification icons, quick-access app icons, and shelf thumbnails decoded on worker threads and updated via `egui::Context::load_texture` / `TextureHandle::set` (never per-frame allocations).
   - **Visual fidelity:** `egui` renders all text, buttons, switches, sliders, scrollbars, hover capsules, waveform bars, progress rings, calendar grid, cards, and modals using Wisp's exact Apple dark-mode color palette and spring-driven coordinates (no default `egui` grey borders or window frames).

3. **Pass 3 — Analytical SDF Silhouette Composite (`src/gpu/silhouette.wgsl`)**:
   - Single fullscreen-triangle pass outputting premultiplied `Bgra8UnormSrgb` to the DirectComposition swapchain (or offscreen readback texture in headless WARP smoke mode).
   - Uniform buffer (`SilhouetteUniforms`) supplies:
     - `canvas_size`, `scale`, `progress`, `island_t`, `notice_t`, `mini_t`
     - Main pill rect `(main_x, top_y, main_w, cur_h)` + independent `(top_r, bot_r)` + classic shoulder radius (`6 pt * scale` when `!use_island_silhouette`)
     - Left & right bubble circles `(cx, cy, r, active_alpha)` + hover lift tint
     - Background style parameters (solid tint vs `backdrop_blurred_tex` vs `custom_bg_tex`, closed-to-open fade `progress`)
   - Fragment shader computes exact analytical signed distance (`sdf_notch` with concave outer shoulders vs `sdf_island_and_bubbles` with asymmetric top/bottom radii and circular bubbles), applies 1-pixel smoothstep anti-aliasing (`fwidth` / `0.5 px`), composites `(backdrop_or_tint OVER nothing)` then `(egui scene OVER background)` with exact Porter-Duff premultiplied `SrcOver`, and multiplies by `silhouette_alpha` so everything outside the active shape has exact `(0, 0, 0, 0)` premultiplied alpha.
   - Calls `surface_texture.present()` followed by `dcomp_device.Commit()`.

### 5.4 Frame Pacing & Power Efficiency

- **Pacing states (`State::pace`):**
  - `PACE_MOTION`: while any spring is moving, user is dragging, or hover animation is active — presents continuously at display vsync (`PresentMode::AutoVsync`, 60/120/144/240 Hz).
  - `PACE_AMBIENT`: ~30 Hz (`33 ms` wait) only while an ambient visual is visible (playing music waveform/scrubber, active download progress bar, active backdrop within 600 ms motion hold).
  - `PACE_IDLE`: **0 GPU frames rendered!** Frame thread blocks on `WakeEvent` with a timeout aligned to the next clock minute or Pomodoro second tick (and wakes in <1 ms on any Win32 input, media update, notification, backdrop frame, or settings change).
- **Focus & IME:**
  - Notch HWND stays `WS_EX_NOACTIVATE` by default (`WM_MOUSEACTIVATE` returns `MA_NOACTIVATE`).
  - Clicking an editable text field (To-do input, Calendar title, Quick Access search/+Add) explicitly grants Win32 focus (`SetForegroundWindow` / `SetFocus`) so keyboard input and Windows IME (`WM_CHAR`, `WM_IME_COMPOSITION`, `WM_KEYDOWN`) flow into `egui::RawInput::events`; leaving the editor or collapsing the notch returns to non-activating mode.

### 5.5 Headless / WARP CI & `--smoke-test` Compatibility

- At GPU initialization (`src/gpu/mod.rs`), Wisp requests a DX12 hardware adapter first; if none exists (e.g. GitHub Actions `windows-latest`), it falls back to `force_fallback_adapter: true` (Microsoft WARP).
- When `adapter.get_info().device_type == DeviceType::Cpu` (WARP) or if `SurfaceTargetUnsafe::CompositionVisual` fails with an error, `SurfaceHost` transparently selects an **offscreen `wgpu::Texture` render target** (`Bgra8UnormSrgb`, `RENDER_ATTACHMENT | COPY_SRC`) in `--smoke-test` (or standard HWND swapchain on desktop fallback if DComp fails on an unusual GPU driver), guaranteeing zero panics on CI runners.
- `--smoke-test` drives the real Win32 window + `egui` + `wgpu` pipeline:
  1. Verifies GPU frame rendering via texture readback: opaque non-zero alpha inside the collapsed pill, exact `alpha == 0` in the transparent canvas margin and Island bubble gap.
  2. Verifies expanded logical bounds (`NP_W × EXP_H`), collapsed logical bounds (`CLOCK_W × COL_H`), and `compute_active_region_shapes` (`HRGN` contains pill center and excludes transparent margin / `8 pt` Island bubble gap).
  3. Verifies shelf drag-enter/leave/drop (`0x8004`–`0x8006`), folder grouping, and ungrouping.
  4. Writes `PASS: gpu egui+wgpu rendering; ...` to `smoke-result.txt` so `.github/workflows/rust.yml` passes unchanged.

---

## 6. Phased Implementation Roadmap (High-Level)

1. **Phase 1 — GPU & Win32 Host Foundation:** Add `egui`, `egui-wgpu`, `wgpu`, `raw-window-handle`, and `Win32_Graphics_DirectComposition`/`Dxgi` features; build `src/gpu/` (`Device`, DirectComposition `SurfaceHost` + WARP offscreen fallback, `silhouette.wgsl`, `backdrop_blur.wgsl`, `egui_pass.rs`) and `src/host/` (fixed-canvas HWND, `SetWindowRgn` active region sync, Win32→`egui::RawInput` bridge, `ole_drop.rs`); extract pure `State` into `src/state.rs`; validate `SetWindowRgn` + `MagSetWindowFilterList` exclusion on real `WS_EX_NOREDIRECTIONBITMAP` DComp visual.
2. **Phase 2 — Core Notch/Island + Primary Tabs:** Render collapsed Classic Notch, Floating Island + side bubbles, notification toast pill, Minimal sliver (with `Magnification.dll`-based `CoverWorker`), expanded header, **Music / Lyrics**, **Pomodoro**, and **Notifications** on `egui + wgpu`.
3. **Phase 3 — Productivity & Drag-Drop Tabs:** Port **Calendar**, **To-do**, **Quick Access** (all using styled `egui::TextEdit`, plus drag-reorder & async app icons), and **Shelf** (OLE file/browser drag-in, folder drill-in, drag-out) onto `egui + wgpu`.
4. **Phase 4 — Settings Window & GPU Backdrop:** Port standalone **SettingsWindow** (`Notch`, `General`, `Appearance`, `Updates`) to a lazy second DirectComposition `egui + wgpu` HWND, wire `BackdropWorker` + `CustomBgWorker` into GPU Dual Kawase blur (`backdrop_blur.wgsl`).
5. **Phase 5 — Full Cleanup & Verification:** Delete `src/render.rs`, `src/settings_win.rs`, `src/todo_input.rs`, and all remaining GDI/GDI+ UI code (`gdiplus`, `UpdateLayeredWindow`, `CreateDIBSection`, `BitBlt`, `cached_text`, `frost_into`); update unit tests, GPU shader tests, `--smoke-test`, and docs (`CLAUDE.md`, `docs/BEHAVIOR.md`, `README.md`, `UNRELEASED.md`); verify green Windows CI (`cargo test --locked`, `cargo build --release --locked`, `--smoke-test`).

---

## 7. Left to the Builder

- Exact crate minor versions (starting from the proven `egui 0.38`, `egui-wgpu 0.38`, `wgpu 30.0` from `spike/egui-notch`, pinned in `Cargo.lock`).
- Exact WGSL uniform struct alignment/padding and Kawase downsample tap offsets tuned visually to match Wisp's 1–30 px blur scale.
- Internal helper APIs inside `src/ui/` (custom `egui` switch/slider/pill/icon painting helpers, SVG/vector path icons vs baked alpha textures).
- Exact unit test organization across `src/state.rs`, `src/host/region.rs`, `src/gpu/`, and `src/ui/`.
