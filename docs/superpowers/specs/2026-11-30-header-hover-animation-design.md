# Smooth Header Hover Animation — Design Spec

**Branch:** `feat/header-hover-animation` (off `dev`)  
**Date:** 2026-11-30  
**Scope:** Small UI polish change (`src/render.rs`, `src/main.rs`, tests, docs)

## Intent & Why

Currently, hovering header controls in the expanded notch (the 7 tab icons, `Clear`/`Clear Done`, and the Settings gear button) snaps a flat highlight pill and icon/text color on and off instantaneously, while the active tab capsule already glides smoothly on a spring (`tab_t`). Adding a spring-driven gliding hover pill and responsive icon micro-motion makes pointer interaction across the header bar feel cohesive with Wisp's Apple Dynamic Island motion language.

## Goals, Non-Goals, and Anti-Goals

- **Goals:**
  - Smoothly glide a single translucent hover pill (`x`, `w`, `alpha`) across all header controls (7 tabs, `Clear`/`Clear Done`, and `Gear`) using springs.
  - Smoothly react each hovered header item with its own spring (`0..1`): brighten icon/label color (`SECONDARY` → `WHITE`) and gently lift hovered header icons (`~1.5 pt` vertical micro-lift, along with attached indicators like the Pomodoro running dot, Shelf count badge, and Notification unread dot).
  - Render the hover pill with true alpha blending (`Renderer::round_alpha`) so fade-in/out composites cleanly over every background theme (OLED black, Frost, Aura, Slate, and Custom Image) without darkening toward solid black.
  - Respect `reduced_motion` (instant snap) and keep frame pacing at `PACE_MOTION` only while hover springs are moving.
- **Non-Goals:**
  - Not changing the Shelf folder breadcrumb (`breadcrumb_hover`) inside `shelf_page`, page-body button hovers, or the standalone `SettingsWindow` sidebar.
  - Not adding any new Settings toggle or accent color.
- **Anti-Goals:**
  - No shooting/jumping pill from `(0, 0)` or a stale previous button when entering the header from outside (`alpha < 0.02` snaps `x`/`w` before fading in).
  - No solid-black flash when fading over Frost/Aura/Slate/Custom Image backgrounds.
  - No per-frame GDI+ surface allocation or icon-cache thrashing (reuse `cached_icon` quarter-pixel masks).

## Constraints

- **Apple dark-mode palette (`AGENTS.md`):** Use neutral translucent `WHITE` (`~12%` peak alpha) for the hover pill—which renders as `~rgb(31, 31, 31)` on OLED black and soft vibrancy tint over Frost/Image backgrounds—and `SECONDARY`/`WHITE` blends for icons and labels.
- **Rendering & performance:** Add `Renderer::round_alpha` in `src/render.rs` using the existing reused `self.brush` / `self.path` (zero allocations). Vertical icon lift uses `cached_icon`'s existing quarter-pixel `(qx, qy)` mask cache.
- **Frame pacing:** Expose `header_hover_moving` in `0x8001`'s `motion` check so hover animations stay vsync-locked (`PACE_MOTION`) while active and return to ambient/idle once settled.
- **Smoke test safety:** No geometry, hit-test, or tab-layout changes; `--smoke-test` behavior remains unchanged.

## Approaches Considered

1. **Approach A — Single Continuous Gliding Hover Pill + Per-Icon Micro-Lift & Brighten *(Selected)***
   - One translucent hover pill glides continuously across all header targets (`Music`…`Quick`, `Clear`, `Bell`, `Gear`), fading in from the target position on entry and fading out in place on exit. Each header item drives its own spring for color brightening and subtle `~1.5 pt` icon lift.
   - *Tradeoff:* Jumping quickly from left tabs to right controls glides across the center gap; feels fluid and cohesive across the entire header bar.
2. **Approach B — Cluster-Aware Glide (Left vs Right Split)**
   - Glides within left (`Music`…`Quick`) and right (`Clear`–`Bell`–`Gear`) groups separately, snapping/crossfading when crossing the middle gap.
   - *Tradeoff:* Calmer on wide tabs (`Shelf`), but interrupts continuous sweep across the bar.
3. **Approach C — Gliding Pill + Continuous Icon Micro-Scale (`~1.08×`)**
   - Scales 18 pt header icons on hover instead of lifting them.
   - *Tradeoff:* Cannot reuse `cached_icon` directly; continuous GDI+ re-stroking costs more CPU and causes uneven stroke thickness at 100–125% DPI.

User selected **Approach A**.

## Detailed Design

### 1. True Alpha Rounded Fill (`src/render.rs`)
- Add `argb_alpha(color: u32, alpha: f64) -> u32` and `Renderer::round_alpha(&self, x, y, w, h, r, color, alpha)`:
  - Skips draw if `w <= 0. || h <= 0. || alpha <= 0.001`.
  - Reuses `self.rounded(...)`, sets `GdipSetSolidFillColor(self.brush, argb_alpha(color, alpha))`, calls `GdipFillPath` + `GdipFlush`.
  - Add `pill_alpha_opt(s, x, y, w, h, color, opacity, extra_dx)` in `src/main.rs` matching `pill_opt`'s offset and radius math.

### 2. Header Hover State & Physics (`src/main.rs`)
- Map the 9 header targets via helper `header_hover_slot(hit: i32) -> Option<usize>`:
  - `0..TAB_COUNT` (0..7) → `Some(hit as usize)`
  - `10` (`Clear`/`Clear Done`) → `Some(7)`
  - `HEADER_SETTINGS` (`11`) → `Some(8)`
- Helper `State::header_target_rect(&self, hit: i32) -> Option<(f64, f64)>`:
  - `0..TAB_COUNT` → `Some(self.tab_x(hit as usize))`
  - `10` → if `self.has_clear(self.active_tab)` then `Some(clear_rect(self.panel_w_now(), self.active_tab))` else `None`
  - `HEADER_SETTINGS` → `Some(gear_rect(self.panel_w_now()))`
- New fields on `State`:
  - `header_hover_last: i32` (`-1` initially; remembers last valid hovered target while fading out)
  - `header_hover_x: f64`, `header_hover_vx: f64`
  - `header_hover_w: f64`, `header_hover_vw: f64`
  - `header_hover_a: f64`, `header_hover_va: f64` (pill opacity `0..1`)
  - `header_item_t: [f64; 9]`, `header_item_v: [f64; 9]` (per-item hover `0..1`)
  - `header_hover_moving: bool` (updated each `advance(dt)` for `PACE_MOTION`)
- Spring update in `State::advance(dt)` (helper `advance_header_hover(dt) -> bool`):
  - When the notch is fully collapsed (`!self.expanded && self.progress < 0.01`): reset `header_hover_last = -1`, zero `header_hover_a/va` and `header_item_t/v`, return `false`.
  - Resolve current hovered target `active_hit`: `self.tab_hover` if `header_target_rect(self.tab_hover).is_some()`, else `-1`.
  - If `active_hit >= 0`:
    - Look up `(tx, tw)` from `header_target_rect(active_hit)`.
    - If `self.header_hover_a < 0.02` (fresh entry from outside, or `self.reduced_motion`): snap `x = tx, vx = 0., w = tw, vw = 0.` so the pill fades in directly under the cursor without sliding from a stale spot.
    - Else: spring `x → tx` and `w → tw` (`ω = 28., ζ = 0.86`).
    - Record `self.header_hover_last = active_hit`.
    - Target `alpha = 1.0`.
  - If `active_hit < 0`:
    - Target `alpha = 0.0`.
    - If `self.header_hover_a > 0.001`, keep anchoring `(tx, tw)` to `header_target_rect(self.header_hover_last)` if still valid (springing `x`/`w` so a fading pill follows panel width changes cleanly).
    - Once `self.header_hover_a <= 0.001` and `self.header_hover_va == 0.`, clear `self.header_hover_last = -1`.
  - Spring `header_hover_a → alpha_target` (`ω = 24., ζ = 1.0`, critically damped; instant snap on `reduced_motion`).
  - For each slot `k` in `0..9`: target `1.0` if `header_hover_slot(active_hit) == Some(k)` else `0.0`; spring `header_item_t[k]` (`ω = 26., ζ = 0.82`; instant snap on `reduced_motion`).

### 3. Drawing Order & Visuals (`paint` in `src/main.rs`)
1. **Gliding hover pill (drawn BEFORE the active tab capsule & Gear active capsule):**
   - When `s.header_hover_a > 0.001 && s.header_hover_w > 0.`: draw `pill_alpha_opt(s, s.header_hover_x, 10., s.header_hover_w, 24., WHITE, 0.12 * s.header_hover_a.clamp(0., 1.) * rv, 0.)`.
   - Because it sits behind the active tab capsule (`rgb(40, 40, 43)`) and behind Gear's open-state capsule (`rgb(40, 40, 43)`), sweeping across an active tab or open Gear glides seamlessly into and out of the active capsule with zero flicker or double-bright artifact.
2. **Active tab capsule (`rgb(40, 40, 43)` / pressed `rgb(54, 54, 58)`):** unchanged, drawn right on top of the hover track.
3. **Tab icons (`0..TAB_COUNT`):**
   - `h = s.header_item_t[i].clamp(0., 1.)`
   - Lift: `lift = h * 1.5` (applied to icon `y`, plus Pomodoro running dot `25. - lift`, Shelf badge pill & text `y - lift`, and Notification bell `13. - bell_hop - lift` + unread dot `12. + bpos - lift`).
   - Color: `blend_color(SECONDARY, WHITE, mix[i].0.max(h * 0.85))`.
4. **Gear button (`slot 8`):**
   - Draw solid active capsule `rgb(40, 40, 43)` only when `gear_open` (hover pill is already provided smoothly by the gliding track!).
   - Lift: `lift = s.header_item_t[8].clamp(0., 1.) * 1.5` → icon at `y = 13. - lift`.
   - Color: `blend_color(SECONDARY, WHITE, if gear_open { 1. } else { s.header_item_t[8].clamp(0., 1.) })`.
5. **`Clear` / `Clear Done` (`slot 7`):**
   - Hover pill is provided smoothly by the gliding track (remove the instant `if hover { pill_opt(...) }` block).
   - Text color: `blend_color(SECONDARY, WHITE, if s.active_tab == tab { s.header_item_t[7].clamp(0., 1.) } else { 0. })` (text stays vertically steady at `y = 12.` for crisp legibility).

## Verification & Docs

- Unit tests in `src/main.rs` verifying:
  - Fresh header hover snaps `(x, w)` directly to the target and springs `alpha` & per-item hover `0 → 1`.
  - Moving between tabs glides `(x, w)` smoothly across different widths (e.g. `TAB_POMO` → `TAB_SHELF` with items → `HEADER_SETTINGS`), decays previous item spring toward `0` while raising the new item toward `1`.
  - Leaving header fades `alpha` to `0` while keeping pill anchored, and collapsing notch resets hover state cleanly.
  - `reduced_motion = true` snaps all hover springs in one tick.
- Unit test for `argb_alpha` in `src/render.rs` (pure Rust, verified locally + CI).
- Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `UNRELEASED.md`.
- Full Windows `cargo test --locked`, `cargo build --release --locked`, and `--smoke-test` verified on GitHub Actions Windows CI.
