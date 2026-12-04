# Liquid Glass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an opt-in Liquid Glass appearance with subtle edge refraction for Wisp's Classic Notch and Floating Island.

**Architecture:** Reuse Wisp's native Win32 backdrop capture and presentation. Apply a CPU edge effect to the background before drawing content, then let the existing silhouette code perform the final alpha clipping.

**Tech Stack:** Rust, Win32, GDI/GDI+, existing Magnification API capture.

**Spec:** [Liquid Glass appearance](../specs/2026-12-05-liquid-glass-design.md).

## Global Constraints

- Keep existing style values and defaults stable; the closed notch remains black.
- Respect the existing opacity and blur controls. Use a readable tinted/solid fallback without refraction when capture is unavailable or opacity is 100%.
- Do not change layout, features, input handling, window geometry, or animation timing; do not add a second capture path, dependency, or per-frame allocation.
- Do not commit or push unless explicitly requested. Record the change and actual test status in `UNRELEASED.md`.

## Review Focus

1. Old settings files and invalid style ids still resolve as before (Task 1 persistence tests).
2. The sixth tile can be clicked and does not overlap adjacent controls (Task 1 selector test).
3. Narrow frames, HiDPI corners, and oversized sample offsets never index outside rows or write padding (Task 2 bounds test).
4. Missing captures and full opacity never request refraction; collapsed mode has zero glass strength (Task 2 policy tests).
5. The center stays unchanged and transparent Island gaps stay click-through; translucent fallback stays premultiplied (Task 2 pixel and silhouette tests).

## File ownership

- `src/settings.rs` and `src/settings_win.rs`: persisted material and Appearance control.
- `src/liquid_glass.rs` (new): Win32-free sampling and highlight math.
- `src/main.rs` and `src/island.rs`: reuse backdrop policy and feed the current shape to the background pass.
- `README.md`, `docs/BEHAVIOR.md`, `UNRELEASED.md`: behavior and verification notes.

### Task 1: Add and persist the sixth theme

**Produces:** `settings::BG_STYLE_LIQUID_GLASS: u32 = 5`, `settings::is_desktop_glass_style(bg_style: u32) -> bool`.

- [x] Add `liquid_glass_style_round_trips_without_renumbering`: assert `Settings::default().bg_style == 3`; assert parsing and serializing ids `0..=5` preserve each id, invalid `6` falls back to `3`, and `effective_bg_blur(5, 0) == 1`. Add `liquid_glass_tile_is_clickable`: assert each style rect center hits `HIT_BG_STYLE_BASE + i`, all six rects are disjoint inside the Appearance content area, and style `5` has a blur row but no framing row.
- [x] Verify RED for the settings tests. On Linux the Windows test executable could not run; the same pure parser and selector tests ran natively and failed on style `5` and hit `5305` before implementation.
- [x] Implement the named settings interfaces. Treat `0..=2` and `5` as desktop glass, accept `5` in the settings parser, and retain default `3`. Append `Liquid Glass` to `BG_STYLE_NAMES`; derive tile widths, hit ranges, preview rendering and `style_index` constraints from the same six-style count. Keep popup dimensions and existing mouse selection and Escape behavior unchanged; Appearance has no keyboard tile navigation.
- [x] Verify GREEN: both parser and selector tests passed natively; Windows test binary cross-built.
- [ ] On Windows verify the label is readable and mouse selection works at 100% and 150% DPI.

### Task 2: Render and verify the material

**Consumes:** `settings::BG_STYLE_LIQUID_GLASS`, `settings::is_desktop_glass_style(u32) -> bool`.

**Produces:** `liquid_glass::edge_pixel(base: u32, sample: Option<u32>, distance_px: f64, scale: f64, reveal: f64) -> u32` and `liquid_glass::sample_pixel(src: &[u32], width: usize, height: usize, x: i32, y: i32) -> Option<u32>`; all pixels are premultiplied BGRA.

- [x] Add `liquid_glass_sampling_clamps` (2×2 known pixels: negative coordinates select the top-left, oversized coordinates select the bottom-right, and zero size or a short buffer returns `None`). Add `liquid_glass_edge_respects_alpha_and_reveal` (zero reveal and interior beyond `6 * scale` return the base verbatim; an in-band opaque sample changes RGB; a transparent base remains transparent and every channel remains `<= alpha` with no sample). Extend `backdrop_capture_policy_and_translucent_pixel_math` to assert style `5` captures below 100% opacity, but not at 100% or in smoke mode. Extend the Island silhouette test with style-pass pixels in a gap; final gap pixel must still be zero.
- [x] Verify RED: `rustc --test` reported the missing pixel and perimeter helpers before implementation.
- [x] Implement both pixel helpers. Within 6 logical px inside the edge, blend toward a bounded inward sample displaced by at most 2 logical px, with displacement and blend decaying to zero at the band's inner edge. Add a neutral highlight that also fades at that edge and scales with expansion; keep output alpha equal to the base alpha and clamp RGB to it. With no capture, skip the displaced sample entirely.
- [x] In `src/main.rs`, route style `5` through `needs_backdrop_capture`, `style_rgb`, and the existing captured-background and translucent fallback branches. Insert the material pass after the background fill/copy and before text/content rendering. Process only perimeter spans; read refracted pixels from the immutable capture, not previously rewritten destination pixels. Reuse the Classic inset formula and Island main-pill geometry/radii for edge distance, and leave silhouette application and interaction code unchanged. Skip the pass at zero expansion. No new captures, buffers, or changes to Frost/Aura/Slate/Image/OLED paths beyond sharing the style predicate.
- [ ] Run `cargo fmt --check` where Cargo is available. Use the existing `.github/workflows/rust.yml` workflow on a PR targeting `dev` as the Windows verification gate: inspect `cargo test --locked`, `cargo build --release --locked`, and the real-window smoke step for `PASS`. Use the `wisp-exe` artifact from that run for manual Windows checks. If the PR has not been opened or CI has not run, report Windows verification as pending, not passing.
- [ ] Separately on Windows, compare Classic and Island against Frost over static and moving backgrounds, including full opacity, expansion/collapse and HiDPI. Compare frame timing at matched opacity/blur/size; do not claim a performance win without measurements. The Actions smoke test does not replace this visual and performance check.
- [x] Document the theme, fallback and unchanged closed behavior in `README.md` and `docs/BEHAVIOR.md`; update `UNRELEASED.md` in Indonesian with actual verification and commit status.
