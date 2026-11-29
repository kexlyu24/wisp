# Smooth Animations for Pomodoro, Now Playing Controls & Calendar Month Navigation — Design Spec

**Branch:** `feat/ui-smooth-animations` (off `dev`)  
**Date:** 2026-11-30  
**Scope:** Focused UI motion upgrade (`src/render.rs`, `src/main.rs`, tests, docs)

## Intent & Why

While Wisp's notch open/close, tab switching, and Quick Access transitions are spring-animated, three prominent interactive surfaces still snap instantaneously:
1. **Pomodoro** (`Focus | Short | Long` segmented picker, phase colors, `− | +` duration stepper, `Reset` / `Start-Pause-Resume` pills).
2. **Now Playing bottom control bar** (Lyrics toggle, `⏮ ▶ ⏭` transport buttons, speaker Mute button, volume slider & scrubber thickness).
3. **Calendar month navigation** (`‹` previous month, `›` next month, and `Today` month jumps hard-swap the month label and date grid without directional motion; arrow/day/`Today` hovers snap).

Adding spring-driven animations and true alpha-composited hover fills brings all three pages in line with Wisp's Apple dark-mode motion language across both OLED black and Frost/Aura/Slate/Custom Image backgrounds.

## Goals, Non-Goals, and Anti-Goals

- **Goals:**
  - **Pomodoro:** Glide the `Focus | Short | Long` selection pill via spring, crossfade phase accent color (`ORANGE ↔ GREEN`) on the ring and label, fade/slide the `− | +` stepper cleanly on Start/Reset, and smoothly animate hover/press and `Start ↔ Pause` color transitions on all Pomodoro controls.
  - **Now Playing controls:** Animate translucent circular hover/press fills + tactile icon scale on `⏮ ▶ ⏭`, smooth toggle disc + glyph transition on the Lyrics button, smooth hover + micro-lift on the speaker Mute button, and spring-animated thickness expansion (`4 → 6 pt`) on the volume slider and scrubber.
  - **Calendar month transitions & hover:** Directional slide + crossfade (`›` next slides left / enters from right; `‹` prev slides right / enters from left; `Today` automatically picks direction) for the month title and day grid, strictly clipped inside the right pane (`GdipSetClipRect` + `IntersectClipRect`) so nothing bleeds across the agenda divider; plus smooth hover animations for `‹`/`›` (with subtle directional nudge), `Today`, and a gliding circular day-cell hover pill.
  - Maintain `PACE_MOTION` while any of these springs move, snap cleanly under `reduced_motion`, and reset cleanly when the notch collapses or switches pages.
- **Non-Goals:**
  - Not modifying the Calendar left-pane agenda composer/list animations (`compose_t` / `agenda_t` already animate).
  - Not modifying header tab hover (covered separately in PR #50) or adding any Settings toggles or new accent colors.
- **Anti-Goals:**
  - No solid-black fade flashes when alpha-fading pills over Frost/Aura/Slate/Custom Image backgrounds (`Renderer::round_alpha` composites over any background while keeping destination alpha `0xff`).
  - No calendar month slide leaking across the `x = 222` vertical separator.
  - No stuck hover states on `WM_MOUSELEAVE` while editing or during modals/alerts.

## Constraints

- **Apple dark-mode palette (`AGENTS.md`):** Use neutral translucent `WHITE` alpha pills (`Renderer::round_alpha`) and blends between existing palette colors (`WHITE`, `SECONDARY`, `TERTIARY`, `ORANGE`, `GREEN`, `RED`). No borders or new accent colors.
- **Rendering & performance:** Reuse existing GDI+ `brush`/`path`/`graphics` with zero per-frame surface allocations. Add `Renderer::round_alpha` (identical contract to PR #50 for clean merges) and `Renderer::set_clip` / `Renderer::reset_clip` (`GdipSetClipRect` / `GdipResetClip`).
- **Frame pacing:** Include `ui_motion_active` in `0x8001`'s `motion` flag (`PACE_MOTION`) while springs move, settling cleanly back to `PACE_AMBIENT`/`PACE_IDLE`.
- **Smoke test safety:** Zero layout, hit-code, or geometry changes; `--smoke-test` stays deterministic.

## Approaches Considered

1. **Approach 1 — Full Cohesive Motion Across All 3 Surfaces *(Selected)***
   - Gliding/morphing controls + smooth hover/press + directional clipped calendar month transitions with true alpha blending over all background themes.
   - *Tradeoff:* Adds a compact set of page-scoped spring fields (`PomoAnim`, `MusicAnim`, `CalAnim`) updated in `State::advance`; keeps code cleanly modularized with dedicated helpers.
2. **Approach 2 — Lightweight Hover Fade + Calendar Slide Only**
   - Only fades hover backgrounds and slides calendar months, leaving `Focus|Short|Long`, `Start/Pause`, stepper visibility, and Lyrics disc instant.
   - *Tradeoff:* Smaller diff, but Pomodoro and Now Playing still feel visibly abrupt when clicked.

User selected **Approach 1**.

## Detailed Design

### 1. Renderer Primitives (`src/render.rs`)
- **`argb_alpha(color, alpha)` + `Renderer::round_alpha(x, y, w, h, r, color, alpha)`:** True SourceOver GDI+ rounded fill with finite-value guards and bounding-box `|= 0xff00_0000` (clamped to any active clip rect + target bounds) so destination alpha stays opaque `0xff` for `UpdateLayeredWindow`.
- **`GdipSetClipRect` + `Renderer::set_clip(x, y, w, h)` / `Renderer::reset_clip()`:** Clips GDI+ fills cleanly to logical-pixel rectangles (used alongside `IntersectClipRect(dc, ...)` / `SelectClipRgn(dc, null_mut())` for the Calendar month title and day grid).
- Add `round_alpha_opt` and `pill_alpha_opt` helpers in `src/main.rs`.

### 2. Pomodoro Animations (`PomoAnim` in `src/main.rs`)
- `seg_pos` / `seg_vel` (`ω = 26, ζ = 0.82`): glides selected capsule across `0.0` (Focus), `1.0` (Short), `2.0` (Long).
- `seg_hover[3]` (`ω = 26, ζ = 0.86`): translucent `WHITE` (`0.09` max alpha) hover pill + smooth label brighten (`SECONDARY → WHITE`).
- `color_t` (`ω = 18, ζ = 0.90`): blends `ORANGE` (Focus) ↔ `GREEN` (Short/Long) for the ring arc, endcaps, and phase label.
- `step_t` (`ω = 22, ζ = 0.86`): fades and gently slides (`+6 pt`) the `− | +` stepper out when starting and back in on reset; `step_hover[2]` + press states animate each stepper half via `round_alpha_opt`.
- `reset_hover`, `start_hover`, `run_t` (`ω = 22, ζ = 0.86`): smoothly animate hover brightening on `Reset` and `Start`/`Pause`/`Resume`, plus smooth green ↔ orange pill/label color transition when starting/pausing.

### 3. Now Playing Control Bar Animations (`MusicAnim` in `src/main.rs`)
- `btn_hover[5]` / `btn_press[5]` (`ω = 28, ζ = 0.82`) for slots `0..=2` (`⏮`, `▶/⏸`, `⏭`), `3` (Lyrics `hit 5`), `4` (Speaker `hit 6`):
  - **Transport `0..=2`:** `40×40` circular `pill_alpha_opt(WHITE, (0.12 * h + 0.10 * p) * o)` backdrop + tactile icon scale in `transport_opt(..., scale)` (`1.0 + 0.06 * h - 0.12 * p`).
  - **Lyrics toggle (`slot 3`):** `lyrics_btn_t` (`ω = 24, ζ = 0.84`) morphs the white disc (`24 + 6 * t` diameter, `pill_alpha_opt(WHITE, t * o)` dimming slightly on hover/press) while off-state uses translucent `WHITE` hover disc; glyph smoothly blends `base_off → WHITE → BLACK` with subtle `-1.0 * h` lift when off.
  - **Speaker mute (`slot 4`):** `28×28` translucent `WHITE` circle + smooth `SECONDARY → WHITE` brighten and `-1.0 * h` micro-lift.
- `vol_th_t` & `seek_th_t` (`ω = 26, ζ = 0.84`): smoothly expand volume slider and scrubber thickness `4.0 → 6.0 pt` and brighten the fill on hover/drag.

### 4. Calendar Month Transitions & Hover (`CalAnim` in `src/main.rs`)
- **Directional month slide + crossfade:**
  - `view_key: (i32, u32)`, `from_month: (i32, u32)`, `month_t` / `month_v` (`ω = 20, ζ = 0.86`, starts `1.0`), `month_dir: f64` (`+1.0` next, `-1.0` prev).
  - Automatically detects `(calendar.view_year, calendar.view_month) != view_key` in `advance`: sets `month_dir = +1.0` if moving forward (including `Today` forward jump) or `-1.0` if moving backward, captures `from_month = view_key`, and resets `month_t = 0.0` (snaps `1.0` under `reduced_motion`).
  - Non-overlapping crossfade (`cal_month_mix(t, dir)`): outgoing fades out over `t ∈ [0, 0.42]` while sliding `-dir * 22 pt`; incoming fades in over `t ∈ [0.24, 1.0]` while sliding from `+dir * 22 pt` to `0`.
  - Clipped via BOTH `IntersectClipRect(dc, ...)` and `Renderer::set_clip(...)` to the title box (`256..392`) and day grid box (`226..CAL_W - 14`) so slides never cross the `x = 222` divider.
  - Extracted helper `draw_calendar_month_grid(...)` renders both outgoing and incoming months cleanly, using `pill_alpha_opt` for fading today/selected/dot pills so they never flash black on custom backgrounds.
- **Right-pane hover animations:**
  - `nav_hover[3]` (`‹` `5001`, `›` `5002`, `Today` `5003`): translucent hover fill, smooth text brightening, and subtle `±1.0 pt` horizontal arrow nudge on `‹`/`›`.
  - `day_x`, `day_vx`, `day_y`, `day_vy`, `day_a`, `day_va`: gliding `20×20` translucent circular hover pill across day cells `5101..=5131` (snaps on fresh entry `day_a < 0.02`, glides `ω = 28, ζ = 0.86`, fades out cleanly on leave or month change).
- **Clean hover clearing on `WM_MOUSELEAVE`:** Clear page hover even when notch stays open during editing/modal/alert (when not dragging).

## Verification & Docs

- Unit tests in `src/render.rs` (`argb_alpha`, `round_alpha` blending + opaque alpha + `set_clip`/`reset_clip`).
- Unit tests in `src/main.rs` covering `PomoAnim` (segment glide, phase color blend, stepper fade on Start/Reset, Start↔Pause color), `MusicAnim` (transport hover/press, lyrics disc toggle, volume/scrubber thickness), `CalAnim` (next/prev/`Today` month direction + `cal_month_mix` symmetry + gliding day hover + `reduced_motion` snap).
- Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `UNRELEASED.md`.
- Full Windows `cargo test --locked`, `cargo build --release --locked`, and `--smoke-test` on GitHub Actions Windows CI.
