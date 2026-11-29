# Quick Access "+ Add" Composer Animation Design

**Date:** 2026-11-29
**Branch:** `feat/quick-add-animation` (off `dev`)
**Scope:** Small, focused UI motion enhancement in `src/main.rs` (+ unit tests and doc updates in `docs/BEHAVIOR.md`, `CLAUDE.md`).

## Intent & Why

Clicking **`+ Add`** (or **Cancel** / **Save**) on the Quick Access tab (`TAB_QUICK`) currently hard-cuts between the shortcut grid and the *Add Shortcut* composer card, and snaps the `+ Add` / `Cancel` pill color instantaneously. Every other view transition in Wisp (Calendar composer `compose_t`, tab transitions `page_mix`, lyrics panel, settings switches) uses spring-driven motion. Adding a smooth fade + subtle vertical slide transition makes Quick Access consistent with the rest of the app.

## Goals, Non-Goals & Anti-Goals

- **Goals:**
  - Animate entering and leaving `quick_add_mode` using a spring (`quick_add_t` / `quick_add_tv`) in `State::advance()`.
  - Use a non-overlapping fade + subtle vertical slide (Option 1):
    - Outgoing grid fades out quickly (`0.0 .. 0.38`) while drifting slightly downward (`+10 px`).
    - Incoming *Add Shortcut* card fades in cleanly (`0.32 .. 1.0`) while gliding gently upward (`+12 px → 0`).
    - Both render clipped below the search bar (`y >= 82.0`) so sliding elements never bleed over the search bar or header.
  - Smoothly blend the `+ Add` ↔ `Cancel` pill background color (`BLUE` ↔ neutral grey via `blend_color`) and fade-swap its label cleanly around the midpoint without overlapping text.
  - Respect `reduced_motion` (snap immediately to `0.0` or `1.0` with zero velocity) and report `quick_add_animating` in `State::advance()` so frame pacing elevates to `PACE_MOTION` during the transition.
  - Snap `quick_add_t = 0.0` when Quick Access is closed via notch collapse or tab switch (`!expanded || active_tab != TAB_QUICK`) so reopening Quick Access never plays a stale exit transition.
- **Non-Goals:**
  - Changing the layout, fields, hit codes, or height (`QUICK_H`) of Quick Access or its *Add Shortcut* form.
  - Animating search-result filtering or changing existing `quick_motion` drag-reorder springs.
- **Anti-Goals:**
  - Double-exposure ghosting where the grid and composer card overlap at high opacity.
  - Leaving hit-testing stale during transitions (`quick_hit()` stays driven immediately by `quick_add_mode` so clicks feel responsive right away).
  - Adding new colors or card borders outside Wisp's Apple dark-mode palette.

## Constraints

- **Drawing (`AGENTS.md`):** Text stays on `text_opt` / `cached_text`, shapes via `round_opt` / `pill_opt`, clip cleanly restored with `SelectClipRgn(dc, null_mut())`.
- **Frame pacing & reduced motion (`AGENTS.md`):** Include `quick_add_animating` in `State::advance()` return value; snap when `reduced_motion` is true.
- **Windows-only build:** Verified via Windows/GitHub Actions CI (`cargo test --locked`, `cargo build --release --locked`, `--smoke-test`, `wisp-exe` artifact).

## Approaches Considered

1. **Spring-driven `quick_add_t` / `quick_add_tv` with non-overlapping vertical slide + crossfade — Chosen**
   - Matches Calendar's `compose_t` (`stiffness = 22.`, `damping = 0.86`) and `page_mix()`'s early-out / late-in opacity curve. Zero allocations, single clip region, clean `reduced_motion` snapping.
2. **Horizontal slide or downward unfold — Rejected**
   - User preferred the subtle vertical fade + slide for consistency with Calendar and Settings transitions.

## Left to the Builder

- Exact smoothstep windows (`0.0..0.38` for grid fade-out, `0.32..1.0` for composer fade-in) and slide distances (`~10–12 px`).
- Helper function for computing `(grid_opacity, grid_dy, form_opacity, form_dy)` so the curve is directly unit-testable alongside `State::advance()` spring/reduced-motion/reset tests.
