# Full-App Smooth UI Animations — Design Spec

**Branch:** `feat/ui-smooth-animations` (off `dev`)  
**Date:** 2026-11-30  
**Scope:** Project-sized UI motion upgrade across all remaining Wisp surfaces (`src/render.rs`, `src/main.rs`, `src/settings_win.rs`, tests, docs)

## Intent & Why

Wisp's notch open/close, tab switching, Quick Access drag/scroll, Notification Center list, Settings popup open/section switches, and Header hover (PR #50) already animate smoothly on springs, leaving the rest of the interactive UI snapping instantaneously—most noticeably Pomodoro controls, the Now Playing bottom control bar, Calendar month navigation, To-do list/checkboxes, File Shelf horizontal scroll/folders, Quick Access hover/focus, Notification Center hover, and Settings popup hovers/Blur slider.

Upgrading all remaining interactive controls with consistent spring physics, a shared `HoverBox` gliding highlight helper, true alpha-blended pills (`Renderer::round_alpha`), and dual GDI/GDI+ pane clipping (`Renderer::set_clip`) gives the entire app a unified, silky Apple dark-mode feel over OLED black, Frost, Aura, Slate, and Custom Image backgrounds.

## Goals, Non-Goals, and Anti-Goals

- **Goals:**
  1. **Renderer foundation (`src/render.rs`):** True alpha rounded fill (`argb_alpha` + `Renderer::round_alpha`, keeping destination alpha `0xff` for `UpdateLayeredWindow`) and GDI+ rect clipping (`Renderer::set_clip` / `Renderer::reset_clip`).
  2. **Shared `HoverBox` primitive (`src/main.rs`, `pub(crate)`):** Reusable gliding translucent hover pill (`x, y, w, h, a`) that snaps position on fresh entry (`a < 0.02`), glides smoothly between adjacent items (`ω = 28, ζ = 0.86`), anchors during fade-out, and snaps immediately under `reduced_motion`.
  3. **Pomodoro (`PomoAnim`):** Gliding `Focus | Short | Long` pill + hover, smooth phase color (`ORANGE ↔ GREEN`), smooth `− | +` stepper fade/slide + hover/press, smooth `Reset` and `Start ↔ Pause` hover & color morph.
  4. **Now Playing bottom bar (`MusicAnim`):** Smooth translucent circular hover/press + tactile icon scale on `⏮ ▶ ⏭`, smooth Lyrics disc morph + hover/lift, smooth speaker Mute hover/lift, spring thickness expansion (`4 → 6 pt`) on volume slider & scrubber.
  5. **Calendar (`CalAnim`):** Directional next/prev/`Today` month slide + non-overlapping crossfade (`cal_month_mix`), clipped inside the right pane (`GdipSetClipRect` + `IntersectClipRect`) with alpha-blended pills; smooth hover + directional arrow nudge on `‹`/`›`, smooth `Today` hover, gliding circular day-cell hover (`HoverBox`), and spring scroll on the left agenda list.
  6. **To-do (`TodoAnim`):** Spring vertical scroll (`scroll_pos` → `todo_scroll`, clipped with edge fade and continuous scrollbar), smooth `"Add a task"` blue focus ring + hover, gliding row hover (`HoverBox`) + close `×` fade, and smooth checkbox check/uncheck transition + text color blend.
  7. **File Shelf (`ShelfAnim`):** Spring horizontal scroll (`scroll_pos` → `shelf_scroll`, clipped with subtle left/right edge fade), smooth folder open/close transition + breadcrumb fade/slide/hover, gliding card hover (`HoverBox`) + close `×` fade, and smooth drop-zone hover border/fill/icon lift.
  8. **Quick Access (`QuickAnim`):** Smooth blue search-bar focus ring + hover, smooth `+ Add / Cancel` and form button (`Browse…`, `Cancel`, `Save`) hover, smooth form field focus-ring transition (`Name ↔ Command`), and smooth card hover (`HoverBox`) + close `×` fade (disabled during drag-reorder).
  9. **Notification Center (`NotifAnim`):** Smooth card hover/press highlight (`HoverBox`) + smooth close `×` hover tint.
  10. **Settings Popup (`src/settings_win.rs`):** Gliding translucent sidebar hover (`HoverBox`) behind `nav_y`, smooth hover on `✕`, `Quit Wisp`, switch rows, and right-pane buttons (`HoverBox`), plus spring-animated Blur slider track (`4 → 6 pt`) and knob (`14 → 16 pt`).
  11. **Clean `WM_MOUSELEAVE` hover clearing:** Clear notch page hover even while editing or during modals/alerts (when not dragging) so hover pills never stick.
  12. **Frame pacing & accessibility:** Keep `PACE_MOTION` while any notch UI spring moves (`ui_animating` / `settings_win_moving`), settle cleanly back to `PACE_AMBIENT`/`PACE_IDLE`, and snap immediately under `reduced_motion`.
- **Non-Goals:**
  - Not altering header tab hover (already handled in PR #50).
  - Not changing any hit-test regions, layout dimensions, data persistence formats, or Settings options, and not introducing any new accent colors.
- **Anti-Goals:**
  - No solid-black fade artifacts when fading hover/month pills over Frost/Aura/Slate/Custom Image themes.
  - No Calendar month slide or To-do/Shelf scrolled cards bleeding outside their pane boundaries.
  - No per-frame GDI+ surface allocations or `cached_icon` thrashing.

## Constraints

- **Visual language (`AGENTS.md`):** Translucent neutral `WHITE` (`0.08–0.14` alpha via `round_alpha`) for hover overlays and blends between existing colors (`WHITE`, `SECONDARY`, `TERTIARY`, `BLUE`, `RED`, `ORANGE`, `GREEN`).
- **PR #50 merge compatibility:** `argb_alpha` and `Renderer::round_alpha` in `src/render.rs` follow the exact same signature and placement as PR #50 so both PRs merge cleanly into `dev`.
- **Smoke test safety:** No geometry or message-contract changes; `--smoke-test` stays deterministic.
- **Windows-only toolchain:** Verify `rustfmt` and pure-Rust tests locally on Linux; full Windows `cargo test --locked`, `cargo build --release --locked`, and `--smoke-test` run on GitHub Actions Windows CI.

## Approaches Considered

1. **Approach 1 — Full Cohesive Motion Across All Remaining Surfaces *(Selected)***
   - Shared `HoverBox` + compact page-scoped animation structs (`PomoAnim`, `MusicAnim`, `CalAnim`, `TodoAnim`, `ShelfAnim`, `QuickAnim`, `NotifAnim`) + `SettingsWindow` hover/slider springs, backed by `Renderer::round_alpha` and `Renderer::set_clip`.
   - *Tradeoff:* Moderate surface area across 3 source files, mitigated by isolating every page's animation state in its own small struct and sharing `HoverBox` + `spring()` so there is minimal boilerplate and clean unit tests per subsystem.
2. **Approach 2 — Scoped Batch (Pomodoro + Now Playing + Calendar Only)**
   - Leaves To-do, File Shelf, Quick Access, Notification Center, and Settings hovers snapping until a follow-up PR.
   - User explicitly chose to include all remaining surfaces together (**"tambahkan semuanya biar sekalian jalan"**).

## Detailed Design

### 1. Renderer Primitives (`src/render.rs`)
- Add `clip: Option<(usize, usize, usize, usize)>` to `Renderer` (default `None`).
- Declare `GdipSetClipRect(graphics: Handle, x: f32, y: f32, w: f32, h: f32, combineMode: i32) -> i32` in `gdiplus!`.
- `Renderer::set_clip(&mut self, x: f64, y: f64, w: f64, h: f64)`: calls `GdipSetClipRect(self.graphics, x*sc, y*sc, w*sc, h*sc, 0)` and stores clamped pixel bounds `(x0, y0, x1, y1)` in `self.clip`.
- `Renderer::reset_clip(&mut self)`: calls `GdipResetClip(self.graphics)` and clears `self.clip = None`.
  - Note: internal `icon()` / `draw_icon_slice()` / `artwork()` already reset clip after drawing; callers never nest `set_clip` across those calls without re-clipping (Calendar only draws pills/text inside its clipped block).
- Shared helper `Renderer::ensure_opaque_rect(&self, x, y, w, h)` sets `|= 0xff00_0000` over the touched pixel box intersected with `self.clip` and `(0..target_w, 0..target_h)` (using saturating index math).
- `argb_alpha(color: u32, alpha: f64) -> u32` + three lightweight alpha-fill methods reusing `self.brush`/`self.path` and `ensure_opaque_rect`:
  - `Renderer::round_alpha(&self, x, y, w, h, r, color, alpha)` (signature and placement identical to PR #50 for conflict-free merge).
  - `Renderer::ring_alpha(&self, cx, cy, r, w, start, sweep, color, alpha)` (builder call: prevents black ring artifacts when To-do checkboxes fade over Frost/Image themes).
  - `Renderer::polygon_alpha<const N: usize>(&self, points, color, alpha)` (builder call: prevents black fade artifacts on To-do checkmarks and fading `draw_close_button_opt` `×` glyphs over Frost/Image themes).
- Text (`cached_text_into`) and `shelf_tile` stay on Wisp's existing `fade()` path, matching `quick_page`, `notif_page`, and Calendar `agenda_t` fades without altering the shared text/icon rasterizers.
- In `src/main.rs`, add `round_alpha_opt`, `pill_alpha_opt`, `ring_alpha_opt`, and `polygon_alpha_opt`, and update `draw_close_button_opt` to use `pill_alpha_opt` + `polygon_alpha_opt` so fading close buttons stay crisp over all background themes.

### 2. Shared `HoverBox` (`src/main.rs`, `pub(crate)`)
- Fields: `last: i32`, `x, vx, y, vy, w, vw, h, vh, a, va: f64`.
- `advance(&mut self, target: Option<(i32, f64, f64, f64, f64)>, anchor: Option<(f64, f64, f64, f64)>, reduced_motion: bool, dt: f64) -> bool`:
  - On `Some((id, tx, ty, tw, th))`: if `reduced_motion || a < 0.02 || w <= 0. || h <= 0.`, snaps `(x, y, w, h)` with zero velocity; else springs each toward target (`ω = 28, ζ = 0.86`). Sets `last = id` and springs `a → 1.0` (`ω = 24, ζ = 1.0`).
  - On `None`: springs `a → 0.0` (`ω = 24, ζ = 1.0`); if `a > 0.001` and `anchor` is `Some((ax, ay, aw, ah))`, springs `(x, y, w, h)` toward `anchor` so scrolling/resizing never detaches a fading highlight; clears `last = -1` once `a <= 0.001 && va == 0.`.
  - `reset(&mut self) -> bool`: zeroes state when notch collapses or leaves the page.
- Small helper `spring_to(pos: &mut f64, vel: &mut f64, target: f64, omega: f64, zeta: f64, reduced_motion: bool, dt: f64) -> bool` eliminates repeated `if reduced_motion { ... } else { spring(...) }` blocks across all `Anim` structs.

### 3. Page Animation Structs (`src/main.rs`)

#### `PomoAnim`
- `seg_pos, seg_vel` (`0.0..=2.0`, `ω=26, ζ=0.82`): active pill position across `Focus | Short | Long`.
- `seg_hover: [f64; 3]`, `seg_hover_v: [f64; 3]` (`ω=26, ζ=0.86`): translucent hover overlay + smooth label brighten.
- `color_t, color_v` (`0.0` Focus orange ↔ `1.0` Short/Long green, `ω=18, ζ=0.90`): blends ring arc, endcaps, and phase label color.
- `step_t, step_v` (`1.0` when `!p.active()` else `0.0`, `ω=22, ζ=0.86`): fades and shifts (`+6 pt`) `− | +` stepper cleanly on Start/Reset; `step_hover: [f64; 2]`, `step_press: [f64; 2]` animate each half via `round_alpha_opt`.
- `reset_hover, reset_hover_v`, `start_hover, start_hover_v`, `run_t, run_v` (`ω=22, ζ=0.86`): smooth hover brightening + smooth `GREEN ↔ ORANGE` `Start ↔ Pause` pill and label color morph.

#### `MusicAnim`
- `btn_hover: [f64; 5]`, `btn_hover_v: [f64; 5]` & `btn_press: [f64; 5]`, `btn_press_v: [f64; 5]` (`ω=28, ζ=0.82`) for slots `0..=2` (`⏮`, `▶/⏸`, `⏭`), `3` (Lyrics hit `5`), `4` (Speaker hit `6`):
  - Transport `0..=2`: `pill_alpha_opt(WHITE, (0.12 * h + 0.10 * p) * o)` + `transport_opt(..., scale)` with `scale = 1.0 + 0.06 * h - 0.12 * p`.
  - Lyrics (`slot 3`) + `lyrics_btn_t, lyrics_btn_v` (`ω=24, ζ=0.84`): white disc scales `24. + 6. * t` (`pill_alpha_opt`), off-state translucent hover circle, glyph blends `off_base → WHITE → BLACK`, micro-lift `-1.0 * h * (1. - t)`.
  - Speaker (`slot 4`): `28×28` translucent hover circle, `SECONDARY → WHITE` brighten, micro-lift `-1.0 * h`.
- `vol_th_t, vol_th_v` & `seek_th_t, seek_th_v` (`ω=26, ζ=0.84`): thickness `4.0 + 2.0 * t`, fill color `rgb(230,230,234) → WHITE` (volume) / `WHITE` (scrubber).
- `follow_hover, follow_hover_v` (`ω=26, ζ=0.86`): smooth hover blend on the floating Lyrics `"Follow"` pill (`hit 9`).

#### `CalAnim`
- `view_key: (i32, u32)`, `from_month: (i32, u32)`, `month_t, month_v` (`ω=20, ζ=0.86`, starts `1.0`), `month_dir: f64` (`+1.0` next, `-1.0` prev).
  - Pure helper `cal_month_mix(t: f64, dir: f64) -> (f64, f64, f64, f64)` returns `(out_o, out_dx, in_o, in_dx)`: outgoing fades over `t ∈ [0, 0.42]` sliding `-dir * 22. * t`; incoming fades over `t ∈ [0.24, 1.0]` sliding `dir * 22. * (1. - t)`.
  - Automatically triggers whenever `(calendar.view_year, calendar.view_month) != view_key`, computing `month_dir` from `year * 12 + month` comparison (covers `‹`, `›`, and `Today` forward/backward jumps).
  - Clipped via BOTH `IntersectClipRect(dc, ...)` and `s.renderer.set_clip(...)` to title box (`256..392`, `38..64`) and day grid box (`226..CAL_W - 14`, `80..222`).
  - Extracted helper `draw_calendar_month_grid(...)` draws days `1..=days`, using `pill_alpha_opt` when `month_o < 0.999` so fading pills never darken over custom backgrounds.
- `nav_hover: [f64; 3]` (`‹`, `›`, `Today`): translucent hover fill, text brighten, `±1.0 pt` horizontal nudge on `‹`/`›`.
- `day_hover: HoverBox`: gliding `20×20` translucent circle across day cells `5101..=5131` (cleared on month switch so it never slides to a different month's cell).
- **Left-pane agenda controls (builder call for full consistency):**
  - `scroll_pos, scroll_vel` (`ω=22, ζ=0.86`): spring-animated vertical scroll for left agenda list (`cal_scroll`), clipped cleanly inside the agenda list area.
  - `row_hover: HoverBox` + `del_hover_t`: gliding translucent hover row (`5200+i`) and smooth delete `×` fade (`5300+i`).
  - `input_hover` (`5000` `"Add an event"`) and `btn_hover: [f64; 5]` (`5004` `−`, `5005` `+`, `5006` `All day`, `5007` `Cancel`, `5008` `Add`/`Save`): smooth hover color blends.

#### `TodoAnim`
- `scroll_pos, scroll_vel` (`ω=22, ζ=0.86`): spring-animated vertical scroll (`todo_scroll`), rendering visible range `(floor - 1..=ceil + TODO_ROWS)` clipped to `ROW_Y0..TODO_H` with top/bottom edge fade and continuous scrollbar thumb.
- `focus_t, focus_v` (`ω=22, ζ=0.86`) & `input_hover, input_hover_v`: smooth blue focus ring + `+` icon `TERTIARY → BLUE` blend + idle hover tint.
- `row_hover: HoverBox` + `del_hover_t, del_hover_v`: gliding translucent row highlight (`18., y, TODO_W - 36., ROW_H`, radius `8`) + close `×` fade-in/out synced with hovered row (drawn with opacity `row_o * hover_a`).
- `checks: Vec<(f64, f64)>`: per-todo `(t, v)` spring (`0.0` unchecked ↔ `1.0` checked, `ω=24, ζ=0.82`), synced to `todos.len()` (snapped on initial load/delete/clear, animated on toggle!): blue disc scales `12. + 6. * t` with `pill_alpha_opt`, checkmark fades in over `t ∈ [0.35, 1.0]`, ring fades out, text blends `WHITE → TERTIARY`.

#### `ShelfAnim`
- `scroll_pos, scroll_vel` (`ω=22, ζ=0.86`): spring-animated horizontal scroll toward `self.shelf_scroll` (clamped when items change), clipped to `16..EXP_W - 16` with smooth horizontal edge fade on cards scrolling off-screen.
- `folder_key: Option<usize>`, `folder_t, folder_v` (`ω=22, ζ=0.86`): restarts at `0.0` when `active_folder` changes, smoothly fading cards in (`0.35 + 0.65 * t`) with gentle `+8 pt` drift; breadcrumb `‹ Shelf / Folder` slides/fades in on `folder_t` with `breadcrumb_hover_t` translucent pill + text brighten.
- `card_hover: HoverBox` + `rem_hover_t` + `drop_hover_t`: gliding translucent hover background behind hovered file card (disabled while dragging), smooth `×` fade, and smooth drop-zone border/fill/icon `-1.5 pt` lift.

#### `QuickAnim`
- `focus_t, focus_v` + `search_hover` + `clr_hover` + `run_hover` (`6099` run-command pill): smooth blue focus ring & search icon color blend on `"Search or run..."`, smooth clear `x` hover, and smooth run-hint pill hover.
- `add_hover_t` + `form_btn_hover: [f64; 3]` (`Browse`, `Cancel`, `Save`) + `form_field_hover: [f64; 2]` (`6010`/`6011`) + `form_field_t` (`0.0` Name ↔ `1.0` Command, `ω=24, ζ=0.84`): smooth blue focus ring transition between Name and Command inputs!
- `card_hover: HoverBox` + `del_hover_t`: translucent hover brighten over hovered Quick Access card (disabled while dragging/settling) + smooth `×` badge fade/red hover blend.

#### `NotifAnim`
- `card_hover: HoverBox` + `del_hover_t`: smooth translucent hover/press tint on Notification Center cards + smooth `×` hover brighten.

### 4. Settings Popup Animations (`src/settings_win.rs`)
- Reuse `crate::HoverBox` + `crate::spring` with **group-scoped hovers (builder call: avoids pills flying across separate cards, mismatched corner radii, or washing out solid-blue buttons, and keeps `SettingsWindow::paint()` clean single-pass)**:
  - `nav_hover: HoverBox`: gliding translucent sidebar hover (`r = 8`) behind the gliding blue `nav_y` active pill.
  - `switch_hover: HoverBox`: gliding translucent hover across homogeneous switch rows inside `Notch` / `General` / `Updates` (`r = 8`).
  - Scalar hover springs (`ω = 26, ζ = 0.86`) for standalone buttons and segmented groups: `close_hover_t`, `quit_hover_t`, `style_hover: [f64; 5]`, `framing_hover: [f64; 3]`, `opacity_hover: [f64; 4]`, `btn_hover: [f64; 4]` (`Choose`, `Reset`, `Updates primary action` [enabled-only blue brighten], `Updates Cancel`).
  - `blur_th_t, blur_th_v` (`ω=26, ζ=0.84`): smooth Blur slider track (`4 → 6 pt`) and knob (`14 → 16 pt`) expansion on hover/drag.
- All advance inside `SettingsWindow::advance(...)`, keeping `settings_win_moving = true` until settled and snapping immediately on `reduced_motion`.

### 5. `WM_MOUSELEAVE` Hover Hygiene & Frame Pacing (`src/main.rs`)
- In `0x2a3` (`WM_MOUSELEAVE`), clear hover fields (`hover`, `shelf_hover`, `shelf_remove_hover`, `tab_hover`, `add_button_hover`, `breadcrumb_hover`) whenever not actively dragging (`!vol_drag && !is_dragging && drag_source.is_none() && quick_drag.is_none() && dragging_input().is_none()`), keeping collapse (`expanded = false`) gated on editing/modal/smoke checks.
- Store `ui_animating: bool` from `State::advance(dt)` and include `|| s.ui_animating` in `motion` (`PACE_MOTION`) inside `0x8001`.

## Verification & Docs

- **Unit tests (`src/render.rs`):** `argb_alpha_packs_colorref_and_clamps_alpha`, `round_alpha_and_clip_preserve_opaque_alpha_and_respect_bounds`.
- **Unit tests (`src/main.rs`):** `hover_box_snaps_on_fresh_entry_glides_and_fades_cleanly`, `pomo_music_and_calendar_month_animations_transition_cleanly`, `todo_shelf_quick_and_notif_animations_transition_cleanly` (including `cal_month_mix` symmetry, `Today` jump direction, `reduced_motion` instant snap, and `WM_MOUSELEAVE` while editing).
- **Unit tests (`src/settings_win.rs`):** `settings_hover_and_blur_slider_springs_advance_and_snap`.
- **Docs:** Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `UNRELEASED.md`.
- **CI:** Full Windows `cargo test --locked`, `cargo build --release --locked`, and `--smoke-test` via GitHub Actions.
