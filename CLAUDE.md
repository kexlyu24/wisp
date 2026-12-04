# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

Wisp: an original animated "dynamic notch" for Windows 10/11 (primary display only), written in Rust with **100% GPU-accelerated `egui` + `wgpu` (DX12 + DirectComposition)** rendering, custom Win32/OLE hosting, and the `windows` crate for media-session & compositor APIs. Zero GDI/GDI+ UI code remains. `.agents/skills/` holds local design-related agent skills (not app code, git-ignored). `CHANGELOG.md` records development checkpoints, and `docs/WISP-PRD.md` (identical to `Wisp-Product-PRD-EN.md`) is the product requirements document. `.gitignore` also keeps `target/`, tester builds in `dist/` (only `dist/README-TESTER.txt` is tracked) out of the repo.

## Commands

Toolchain is `stable-x86_64-pc-windows-gnu`. If `cargo` is not on PATH, use `%USERPROFILE%\.cargo\bin\cargo.exe`.

```bash
cargo build --release                  # -> target/release/wisp.exe
cargo run --release -- --smoke-test    # headless-ish end-to-end check, writes smoke-result.txt, exits
cargo test                             # unit tests (COM layouts, drop target, tasks.rs, lyrics.rs parsing)
cargo test test_drop_target_ref_counting   # single test
cargo fmt                              # the code is rustfmt-formatted
```

The smoke test drives the real window: expand/collapse geometry (Now Playing `NP_W`×`EXP_H` = 460×196 / `CLOCK_W`×`COL_H` = 140×36 logical; the collapsed width grows to `COL_W` with `play_progress`), top-edge placement, shelf add/tab switch/clear, folder grouping, and clock↔playing mode transition. It writes `PASS`/`FAIL` to `smoke-result.txt` and has a 4-second timeout. Run it after behavioral changes; the result line format is also quoted in docs/BEHAVIOR.md.

CI: `.github/workflows/rust.yml` runs on `windows-latest` with the GNU toolchain for pushes and PRs to `main` and `dev`: `cargo test --locked`, `cargo build --release --locked`, then the smoke test (waited on, since `wisp.exe` is GUI-subsystem, and judged by `smoke-result.txt`). The runner has no audio device or players, and its TEMP is an 8.3 short path, so tests must not depend on either.

Releases: `.github/workflows/release.yml` runs on a pushed `v*` tag (hotfix `vX.Y.Zhf` matches Cargo `X.Y.Z+hf`). It checks the tag against `Cargo.toml`, runs the tests, the release build and the smoke test, packages `wisp-update.json` via `scripts/package-update.py` for non-hotfix stable tags, and attaches `Wisp-<version>-windows-x64.zip`, `wisp-windows-x64.exe`, and `wisp-update.json` to a **draft** Release; re-running only refreshes a draft and refuses a published release. The owner reviews the draft, adds the notes, and publishes (`scripts/sign-release.py` remains as a manual fallback to re-generate and upload `wisp-update.json`). `package-update.py` accepts only plain `X.Y.Z`, so hotfix tags get no updater manifest.

Release build: `dist/Wisp-<version>-windows-x64.zip` (current: 0.2.4, tagged `v0.2.4`; a hotfix uses `+hf` in Cargo and `hf` in the tag, as in `0.1.8+hf` and `v0.1.8hf`, since `0.1.8hf` is not valid semver) holds `wisp.exe` (self-contained; it imports only Windows system DLLs, and Inter is embedded), `dist/README-TESTER.txt` and `assets/fonts/Inter-LICENSE.txt` (font install steps, SmartScreen, where data lives). Rebuild it by copying a fresh `target/release/wisp.exe`, the readme, `LICENSE` and `Inter-LICENSE.txt` into `dist/Wisp-<version>-windows-x64/` and zipping that folder; it is uploaded to a GitHub Release, never committed. Each stable Release also carries the two HTTPS + SHA-256 in-app updater assets (`wisp-windows-x64.exe`, `wisp-update.json`) made by `scripts/package-update.py`; see docs/UPDATES.md.

Branches (several developers):
- `main` only ever holds released versions. It stays the GitHub default branch. It is protected and needs a PR with one approval.
- `dev` is where unreleased features are integrated. It is protected and needs a PR, but no approval.
- Each feature or fix gets its own branch off `dev` (`feat/…`, `fix/…`) and a PR into `dev`. Because `main` is the default, pass `--base dev` explicitly (or pick `dev` as the base on GitHub).
- To release, open a PR from `dev` into `main`, then bump the version, tag `v0.1.x` on `main` and create the GitHub Release.
- Never push straight to `main` or `dev`, even though the owner's admin rights would allow it.

`UNRELEASED.md` (git-ignored, written in Indonesian for the owner) lists every change since the last release, with its test status and whether it is committed. Add each new change there as you make it. At release time, build the release notes from it (and `CHANGELOG.md`), then reset it.


## Architecture

Wisp runs a **100% GPU-accelerated `egui 0.38` + `wgpu 30.0` (DX12 + DirectComposition)** UI architecture split cleanly into four layers (zero GDI/GDI+ UI code, zero `UpdateLayeredWindow`, zero `CreateDIBSection`/`BitBlt`):

- **`src/gpu/`** — GPU rendering pipeline:
  - `mod.rs` (`GpuContext`): shared DX12 hardware adapter with WARP software fallback for headless Windows CI.
  - `surface.rs` (`SurfaceHost`): DirectComposition (`IDCompositionDevice`/`Target`/`Visual`, `SurfaceTargetUnsafe::CompositionVisual`, `CompositeAlphaMode::PreMultiplied`) for flicker-free per-pixel alpha, plus an offscreen `wgpu::Texture` fallback (`readback_bgra`) for `--smoke-test` and headless tests.
  - `backdrop.rs` + `shaders/backdrop_blur.wgsl` (`BackdropGpu`): 3-level Dual Kawase blur pyramid with 6 pre-allocated per-pass uniform buffers (zero per-frame allocations) + linear-space sRGB tint & opacity.
  - `egui_pass.rs` (`EguiPass`, `TextureRegistry`): `egui-wgpu` offscreen `Bgra8UnormSrgb` scene pass, Windows Fonts registry lookup for local `SF Pro Display` Regular/Medium with embedded `Inter-Regular.ttf`/`Inter-Medium.ttf` fallback, and cached GPU textures for artwork, notification icons, quick-access app icons, and shelf thumbnails.
  - `silhouette.rs` + `shaders/silhouette.wgsl` (`SilhouettePass`, `SilhouetteUniforms`): analytical SDF composite pass for Classic Notch (with `6 pt` concave shoulders), Floating Island (independent top/bottom radii + circular side bubbles), and the standalone rounded Settings popup, with premultiplied Porter-Duff `SrcOver`.
- **`src/host/`** — Win32 fixed-canvas windowing & native OS integration:
  - `mod.rs`: creates the fixed-canvas `736×380 pt` notch HWND (`WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`) and lazy `620×420 pt` Settings HWND (repositioned only on startup / `WM_DPICHANGED` / `WM_DISPLAYCHANGE`, never resized during animations).
  - `region.rs` (`ActiveRegionShapes`, `compute_active_region_shapes`, `apply_window_region`): updates `SetWindowRgn` only when quantized shapes change (+2 px outer AA pad, +1 px gap-facing pad keeping the 8 pt Island gap click-/drag-through, empty `0×0` region in fullscreen).
  - `input.rs` (`Win32InputBridge`): translates Win32 mouse/wheel/key/char/IME (`WM_IME_STARTCOMPOSITION`, `WM_IME_COMPOSITION`, `WM_IME_ENDCOMPOSITION`) events into `egui::RawInput` and applies `PlatformOutput` (clipboard & cursor icon).
  - `ole_drop.rs`: COM `IDropTarget` (drag-in files & browser images) and `SHDoDragDrop` (drag-out from Shelf).
- **`src/state.rs`** — Pure `AppState`, layout constants (`CANVAS_W = 736`, `CANVAS_H = 380`, `CLOCK_W = 140`, `COL_W = 232`, `NP_W = 460`, etc.), critically/underdamped spring integrators, `WakeEvent`, and raw-BGRA worker threads (`BackdropWorker`, `CoverWorker` via `Magnification.dll` self-excluding `MagnifierGrabber`, and `CustomBgWorker`).
- **`src/ui/`** — 100% `egui` Apple dark-mode views returning pure `UiActions` / `SettingsActions` intents (never calling Win32 inside UI closures):
  - `mod.rs` (`theme`, `widgets`, `styled_text_input`, `sync_text_edit_activation`, `draw_notch_ui`): Apple dark-mode palette, vector icons/switches/sliders/rings/waveforms, borderless dark `egui::TextEdit` pills with `WS_EX_NOACTIVATE` focus toggling.
  - `notch.rs` (collapsed Classic Notch / Floating Island / click-only side bubbles / toast / Minimal sliver), `header.rs` (7 icon tabs + gliding capsule + Clear + Gear + Shelf breadcrumb), `music.rs`, `pomo.rs`, `notif.rs`, `calendar.rs`, `todo.rs`, `quick.rs`, `shelf.rs`.
  - `settings.rs` (`SettingsWindowGpu`): standalone lazy `620×420` DirectComposition `egui + wgpu` Settings popup (drops swapchain on hide to free VRAM), enforcing `1..=30 px` blur on Frost/Aura/Slate and `0..=30 px` on Image.
- **`src/main.rs`** (~980 lines): thin Win32 `WndProc` + event-driven frame pacer (`PACE_MOTION` / `PACE_AMBIENT` / `PACE_IDLE` with 0 idle GPU frames when settled) + full `--smoke-test` with real WARP GPU pixel readback.
- **Preserved backend modules**: `src/island.rs`, `src/media.rs`, `src/lyrics.rs`, `src/notify.rs`, `src/volume.rs`, `src/tasks.rs`, `src/settings.rs`, `src/updater.rs`, `src/web_drop.rs`, `src/tray.rs` (PNG `HICON` via `CreateIconFromResourceEx`), and `src/diagnostics.rs`.

## Constraints from the docs

- Keep it original: no forked app code. The calendar shows only schedules the user typed in; never fabricate, sample or import events.
- Fonts: SF Pro Display must be installed separately and is never bundled or redistributed (Apple license), including in tester builds. At startup `font_faces` uses SF Pro Display if `font_installed` finds it (GDI's `GetTextFaceW` reveals substitution); otherwise it loads the bundled Inter (`assets/fonts/Inter-Regular.ttf` and `Inter-Medium.ttf`, embedded with `include_bytes!`, SIL OFL, license in `assets/fonts/Inter-LICENSE.txt`) privately via `AddFontMemResourceEx`. Inter's Medium is its own GDI family, "Inter Medium", so the face is chosen per weight. Segoe UI is the last resort. Ship `Inter-LICENSE.txt` with any build. Medium is used for headings on purpose because the installed Semibold face is italic.
- Visual language is Apple macOS/iOS dark mode: label colors `WHITE`/`SECONDARY`/`TERTIARY`, system `RED` (calendar) and `BLUE` (drop targets), album-tinted waveform (`Renderer::tint`). No colored-tinted text, borders on cards, or bespoke accent colors.
- docs/BEHAVIOR.md documents behavior in detail; README.md is the GitHub overview. Update both when behavior changes.

## README previews

`assets/previews/*.gif` are the README's feature clips. They are rendered by `demo-video/`, a Remotion (React/TS) project that is kept locally but git-ignored (not published): `cd demo-video`, `npm i`, then `npm run render:previews` writes the GIFs into `assets/previews/`. `src/full/FullNotch.tsx` draws the current notch (all six pages, the gear tab at the right, lyrics, notifications via `noticeT`, minimal mode via `miniT`) and `src/AppIcons.tsx` holds SVG ports of `icon_at`/`transport_opt`; keep both in sync with the app and re-render after visible changes. Any song shown in them must be public domain (they use "Amazing Grace") or an original placeholder: never copyrighted songs, lyrics, album art or Spotify branding.
