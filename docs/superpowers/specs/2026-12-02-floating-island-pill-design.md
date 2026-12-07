# Floating Island Pill & Adaptive Split Side Bubbles — Design Spec

**Date:** 2026-12-02
**Status:** Ready for owner approval (builder check completed)
**Target branch (on implementation):** `feat/floating-island-pill` branched off `dev` (PR into `dev`)

---

## 1. Intent & Why

Wisp currently renders solely as a MacBook-style hardware notch anchored flush to the top edge of the primary monitor (`y = 0`) with concave top shoulders. The owner wants an optional **iPhone Dynamic Island–style floating pill** mode ("Island"): a capsule detached slightly from the top screen edge with all four corners smoothly rounded in both collapsed and expanded states, plus **adaptive split circular side bubbles** when multiple live activities are active at once (Pomodoro, Music, unread Notifications).

Classic **Notch** remains the default and must keep identical geometry, behavior, and smoke-test contracts.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
1. **Selectable shape (`Notch` vs `Island`)** in **Settings → Notch**, persisted in `%APPDATA%\Wisp\settings.txt` (`notch_style=0|1`, default `0` = Notch).
2. **Floating Pill geometry** in `Island` mode:
   - Detached below the top screen edge by a clean gap (`ISLAND_TOP_GAP = 10.0 pt`, shrinking smoothly to `ISLAND_MINI_TOP_GAP = 4.0 pt` in Minimal mode).
   - Fully rounded capsule when collapsed (`r = height / 2`), morphing smoothly into a 4-corner rounded floating card when expanded or showing a notification toast (`r = 18..26 pt`), with zero concave top shoulders.
3. **Adaptive right-first split side bubbles** (in `Island` mode when collapsed & not expanded/notice/minimal):
   - Center pill displays the highest-priority primary activity:
     1. **Pomodoro** (when `pomo.active()`, i.e. running or paused mid-session — matching Classic Notch's `timer_t` behavior): progress ring + phase label (`Focus` / `Break` / `Long Break`) + countdown `MM:SS` in existing `phase_color(phase)`.
     2. **Music** (when `media.playing` and Pomodoro is not active): album artwork + clock or collapsed lyrics + live waveform (same as today, inset cleanly inside the pill).
     3. **Clock** (when idle): centered clock in a compact pill.
   - Secondary activities overflow into detached circular bubbles (`36 × 36 pt`, `8 pt` horizontal gap from the main pill):
     - Secondary candidates in priority order: **Music** (only when Pomodoro occupies the center pill) and **Unread Notifications** (`notif_unread && !notif_history.is_empty()`, cleared only when the user opens `TAB_NOTIF` in the expanded panel).
     - **Right-first adaptive placement:** the **right** bubble is always populated first whenever there is at least one secondary activity. Only when the right bubble is already occupied (i.e. both Music and Unread Notifications are secondary while Pomodoro is in the center pill) does the second item spill to the **left** bubble:
       - Idle + Unread Notif → `[ Clock ]  ( 🔔• )`
       - Music + Unread Notif → `[ Art  Clock/Lyrics  |||| ]  ( 🔔• )`
       - Pomodoro + Unread Notif → `[ ◯ Focus  06:10 ]  ( 🔔• )`
       - Pomodoro + Music → `[ ◯ Focus  06:10 ]  ( |||| )`
       - Pomodoro + Music + Unread Notif → `( 🔔• )  [ ◯ Focus  06:23 ]  ( |||| )`
   - **Bubble interaction:** Side bubbles are **click-only** — hovering a side bubble shows a subtle hover highlight without triggering `open_on_hover`, and clicking it opens the expanded panel directly to that bubble's tab (**Notifications** for the notification bubble, **Music** for the music bubble). Hovering the **main pill** still triggers instant `open_on_hover` as usual; clicking the main pill opens the tab for the active primary activity (Pomodoro when timer is shown, Music when music is shown, otherwise the last active tab).
   - Smooth spring pop-out and merge-in animations (`bubble_r_t`, `bubble_l_t` in `0.0..=1.0`); bubbles retract smoothly into the main pill when expanding, showing a notification toast, or entering Minimal mode.
4. **Native-feeling desktop integration in `Island` mode:**
   - **Open on hover:** triggers only when hovering the **main pill** itself (side bubbles are click-only, and the `10 pt` gap above the pill stays completely click-through so top-edge browser tabs are never hijacked).
   - **Minimal mode (`minimal_when_covering`):** shrinks to a thin floating capsule (`MINI_H = 6.0 pt` tall) floating at `ISLAND_MINI_TOP_GAP = 4.0 pt`, temporarily tucking side bubbles away until uncovered or hovered.
   - **Frosted glass & background styles:** `Frost`, `Aura`, `Slate`, `OLED`, and `Image` all align pixel-for-pixel with the floating `top_y` offset (both `BackdropWorker` screen capture and `update_cover` minimal-mode pixel sampling).

### Non-Goals
- Inline notification reply/action buttons (e.g. "Balas" / "Tandai dibaca" shown in the visual reference): Windows `UserNotificationListener` does not support sending inline replies to third-party apps; notification toasts keep Wisp's existing behavior (click to focus app / open Notifications tab) rendered inside the floating 4-corner rounded card.
- Split side bubbles in Classic `Notch` mode (Classic Notch stays attached to the top edge with its existing single-pill layout).
- User-configurable top gap slider or bubble-ordering customization in v1.
- Moving the notch off the top center (bottom dock / corner placement).

### Anti-Goals (Failure Conditions)
- Any 1-frame tearing or desync between the main pill and side bubbles during pop-out, merge, or expand springs.
- Frosted backdrop blur (`Frost`/`Aura`/`Slate`) shifted vertically by `10 pt` relative to the desktop behind the floating pill.
- Accidental clicks swallowed by transparent gaps (above the pill or between the pill and side bubbles).
- Breaking Classic `Notch` geometry, hit-testing, or the `--smoke-test` assertions (`expanded 460x196, collapsed 200x36`).
- Introducing new accent colours, card borders, or GDI-direct text draws (must adhere strictly to `AGENTS.md` Apple dark mode visual language and `cached_text`).

---

## 3. Constraints

- **Platform & Stack:** Windows-only Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`PixelFormat32bppPARGB` + `UpdateLayeredWindow` with `ULW_ALPHA`).
- **Frame Pacing (`AGENTS.md`):** Any active bubble spring or horizontal re-centering spring must keep `pace_target = PACE_MOTION`; steady music waveform inside a right bubble must keep `pace_target >= PACE_AMBIENT` (updating `ambient_visual_active` so a collapsed waveform in a right bubble still animates at ~30 Hz even while Pomodoro is in the center pill!).
- **No per-frame surface allocations:** All rendering uses the existing persistent DIB (`DIB_W × DIB_H`) and `Renderer`.
- **No regressions to `MagnifierGrabber`:** `BackdropWorker` excludes Wisp's single `hwnd` via `MagSetWindowFilterList(MW_FILTERMODE_EXCLUDE, 1, &notch_hwnd)`.
- **Settings popup size:** `SettingsWindow` is fixed at `620 × 420 pt` (`SET_WIN_W × SET_WIN_H`); the new shape selector in **Settings → Notch** must fit cleanly without overflowing `420 pt`.

---

## 4. Architectural Approaches Considered

### Approach 1 — Single Layered HWND + Multi-Shape Silhouette Mask *(Chosen)*
Keep Wisp's single `WS_EX_LAYERED` window, DIB, `Renderer`, `BackdropWorker`, and `MagnifierGrabber`.
- Generalize vertical placement (`top_y` = `0` in Notch, `ISLAND_TOP_GAP` in Island, `ISLAND_MINI_TOP_GAP` in Minimal Island) across `layout()`, `paint()` (`UpdateLayeredWindow`), `update_backdrop()` (`BackdropJob.y0`), and `update_cover()`.
- Represent the collapsed Island layout as a pure geometry struct (`IslandLayout`) computing the combined window width, the main pill's horizontal offset `main_x` & width `main_w`, and the animated `(cx, cy, r)` of the left and right circular bubbles.
- Center the combined group `[Left Bubble] [Main Pill] [Right Bubble]` horizontally on the primary monitor (matching iPhone Dynamic Island and preserving centered `ox = (bw - width) / 2` math for backdrop and custom background blits).
- Apply a unified analytical anti-aliased silhouette coverage pass at the end of `paint()`:
  - `Notch`: existing concave top shoulders + rounded bottom corners.
  - `Island`: union of the rounded-rect main pill (all 4 corners rounded) and the circular left/right bubbles. Transparent pixels between the pill and bubbles have `alpha = 0`, which Win32 `UpdateLayeredWindow` makes natively transparent **and** click-through.
- **Trade-offs:**
  - **Pros:** 100% tear-free single-vsync animation; zero changes to `MagnifierGrabber` exclusion, fullscreen mode, topmost self-healing, or OLE drag-and-drop; all layout, silhouette, and hit-test logic is pure and unit-testable without an HWND.
  - **Cons:** Collapsed content draws inside the main pill must offset horizontally by `main_x`; need a small hover-grace / gap tolerance so moving the pointer across the `8 pt` transparent gap between a bubble and the main pill does not flicker hover state.

### Approach 2 — Multi-HWND (1 Main Window + 2 Detached Bubble Windows) *(Rejected)*
Keep the main pill as one HWND and spawn two separate `36 × 36` layered HWNDs for left/right bubbles.
- **Pros:** Main pill keeps local `0..cur_w` coordinates untouched.
- **Cons:** Win32 cannot atomically commit `UpdateLayeredWindow` across 3 HWNDs on the same DWM composition frame, causing 1-frame lag/tearing during pop-out and expand springs; requires multi-HWND exclusion in `MagnifierGrabber`, multi-HWND topmost self-healing, multi-HWND fullscreen hide/click-through, and cross-window hover/mouse-leave coordination.

**Decision:** Approach 1 was selected by the owner.

---

## 5. Detailed Design

### 5.1 Settings & Persistence (`src/settings.rs`, `src/settings_win.rs`)
- Add `pub notch_style: u32` to `Settings` (`0 = Notch` [default], `1 = Island`), serialized as `notch_style=0|1` in `settings.txt` (unknown/out-of-range values fall back safely to `0`).
- **Settings → Notch** layout (fits comfortably inside `SET_WIN_H = 420 pt`):
  - Keep title (`y = 56`) and subtitle (`y = 79`).
  - Add a `STYLE` section header (`y = 98`) and single-row card (`y = 114`, height `OPT_ROW_H = 44 pt`) with label `"Notch shape"` on the left and a 2-option segmented pill (**`Notch`** | **`Island`**) on the right with sliding spring indicator (`notch_style_t` / `notch_style_v` in `SettingsWindow`, matching `framing_t` / `opacity_t`).
  - Place `BEHAVIOR` header at `y = 166` and the 4-row switch card at `y = 182` with row height `50 pt` (`4 × 50 = 200 pt`, ending at `y = 382`), followed by `"Changes save automatically."` at `y = 392` (12 pt bottom margin inside `420 pt`).
  - Switching between `Notch` and `Island` immediately updates `layout(hwnd)`, marks `backdrop_params_dirty = true` (and forces a fresh capture since `top_y` changed), snaps/animates springs, and invalidates the notch window.
  - Also expose a `NotchStyle` change check in `SettingsWindow` hit-testing (`HIT_NOTCH_STYLE_BASE` + `0..=1`) and unit tests.

### 5.2 Geometry, Coordinates & `top_y` (`src/main.rs`)
Define pure constants near the top of `src/main.rs`:
- `ISLAND_TOP_GAP: f64 = 10.0` (standard floating offset below top edge)
- `ISLAND_MINI_TOP_GAP: f64 = 4.0` (Minimal mode floating offset)
- `BUBBLE_GAP: f64 = 8.0` (horizontal transparent gap between main pill and each bubble)
- `BUBBLE_SIZE: f64 = COL_H` (`36.0 pt` circle diameter)
- `ISLAND_POMO_W: f64 = 228.0` (compact pill width when Pomodoro shows ring + phase name + countdown; widens only if needed for `Long Break`)
- `DIB_W`: ensure `DIB_W >= MAX_LYRIC_W + 2.0 * (BUBBLE_SIZE + BUBBLE_GAP)` (e.g. `EXP_W + 96.0 = 736.0`) so collapsed lyrics + a side bubble never clip against the DIB stride.

**Vertical offset (`top_y_now(&self) -> f64`):**
- In `Notch` mode (`notch_style == 0`): always `0.0`.
- In `Island` mode (`notch_style == 1`):
  - Interpolate smoothly with `mini_t` when collapsed:
    `let col_y = ISLAND_TOP_GAP + (ISLAND_MINI_TOP_GAP - ISLAND_TOP_GAP) * self.mini_t;`
  - While expanding (`progress > 0`) or showing a notification (`notice_t > 0`), stay at `ISLAND_TOP_GAP`:
    `let open_factor = self.progress.max(self.notice_t).clamp(0., 1.);`
    `col_y + (ISLAND_TOP_GAP - col_y) * open_factor`
- Used consistently in:
  1. `State::layout(hwnd)` → `SetWindowPos(..., x, self.px(self.top_y_now()), w, h, flags)`
  2. `paint(hwnd, s)` → `UpdateLayeredWindow(..., &Point { x, y: s.px(s.top_y_now()) }, ...)`
  3. `State::update_backdrop(...)` → pass `y0: self.px(self.top_y_now())` in `BackdropJob` so `MagnifierGrabber::grab` captures `Rect { left: x0, top: y0, right: x0 + w, bottom: y0 + h }`, and trigger a fresh capture if `y0` changed since `last_y0`!
  4. `State::update_cover(...)` → shift the cover-detection capture `Rect` vertically by `self.px(ISLAND_TOP_GAP)` (using `ISLAND_TOP_GAP` as the unshrunk reference band so Minimal mode tests the region the full floating pill would occupy, preventing oscillation when `top_y` moves from `10` to `4`!).
  5. `CreateWindowExW` initial `y` matches `top_y_now()`.

### 5.3 Adaptive Right-First Split Bubble State Machine
Pure data types & resolver (unit-tested):
```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BubbleKind {
    None,
    Music,
    Notif,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct IslandSlots {
    /// Center pill primary mode: Pomodoro > Music > Clock
    center_pomo: bool,
    center_music: bool,
    /// Right bubble is always filled first; Left bubble only when 2 secondary items exist.
    right: BubbleKind,
    left: BubbleKind,
}
```
Pure function `resolve_island_slots(is_island: bool, collapsed_clean: bool, pomo_active: bool, media_playing: bool, notif_unread: bool) -> IslandSlots`:
- `collapsed_clean` is true when `!expanded && !notice_shown && !covered && progress < 0.05`.
- `pomo_active` uses `self.pomo.active()` (running or paused mid-session — consistent with Classic Notch's `timer_t`, so briefly pausing a Focus timer never shuffles the bubbles around). *(Builder-check call)*
- When `!is_island`: `right = None`, `left = None` (classic Notch behavior unchanged).
- When `is_island`:
  - `center_pomo = pomo_active`
  - `center_music = !pomo_active && media_playing`
  - Build secondary list (only when `collapsed_clean`):
    - If `pomo_active && media_playing` → push `BubbleKind::Music`
    - If `notif_unread` → push `BubbleKind::Notif`
  - Assign right-first:
    - `right = secondary.get(0)` (default `None`)
    - `left = secondary.get(1)` (default `None`)
  - Notice that when Music stops while Pomodoro + Unread Notif are active, `Notif` cleanly promotes from `left` to `right`!

**Unread notification persistence & bugfix (`update_notices`):**
- Clicking a notification toast (`open_notice`) or right-clicking to dismiss it does **not** clear `notif_unread`; the `( 🔔• )` bubble remains visible until the user opens `TAB_NOTIF` in the expanded panel.
- Fix the existing check in `State::update_notices` (`src/main.rs`) from `if self.active_tab != TAB_NOTIF` to `if !self.expanded || self.active_tab != TAB_NOTIF` so notifications arriving while collapsed after a previous `TAB_NOTIF` visit reliably set `notif_unread = true` again.

**Bubble springs in `State`:**
- `bubble_r_t: f64`, `bubble_r_v: f64`, `bubble_r_kind: BubbleKind` (retains last non-`None` kind while fading/retracting down to `0.001` so the icon doesn't abruptly vanish before the circle finishes shrinking back into the pill!)
- `bubble_l_t: f64`, `bubble_l_v: f64`, `bubble_l_kind: BubbleKind` (same)
- Critically damped spring (`omega ≈ 18.0, zeta ≈ 0.85`, snapped cleanly when `reduced_motion` is true) driven inside `State::advance(dt)`.
- Changing `bubble_r_t` or `bubble_l_t` counts as `resized` in `0x8001`, keeping `pace_target = PACE_MOTION` and updating `layout(hwnd)` smoothly every vsync.

### 5.4 Combined Layout & Horizontal Centering (`IslandGeometry`)
Pure function computing pixel/logical geometry from `(is_island, main_w, cur_h, bubble_l_t, bubble_r_t, progress)`:
- **Collapsed lyric width cap when a side bubble is present *(Builder-check call)*:** When `is_island` is true and a right or left bubble is active alongside collapsed synced lyrics, cap the main pill's collapsed lyric width to `ISLAND_BUBBLE_MAX_LYRIC_W = 350.0 pt` (so total group width `350 + 44 = 394 pt <= NOTIF_W = 440 pt`, keeping the right bubble inside `±197 pt` of screen center — strictly inside `NOTIF_W`'s `±220 pt` footprint). That guarantees clicking `( 🔔• )` to open `TAB_NOTIF` never shrinks the window out from under the stationary cursor and slams the panel shut on `WM_MOUSELEAVE`!
- Effective side extensions fade out smoothly with `(1.0 - progress).clamp(0., 1.)` as the panel expands:
  - `ext_l = (BUBBLE_GAP + BUBBLE_SIZE) * bubble_l_t * (1.0 - progress)`
  - `ext_r = (BUBBLE_GAP + BUBBLE_SIZE) * bubble_r_t * (1.0 - progress)`
- Total window width: `total_w = (ext_l + main_w + ext_r).min(DIB_W)`
- Main pill horizontal bounds inside window: `[main_x, main_x + main_w]` where `main_x = ext_l`.
- Left bubble center (when `bubble_l_t > 0.01`):
  - Slides out from inside the main pill's left edge (`main_x + BUBBLE_SIZE / 2.0`) to its resting center (`BUBBLE_SIZE / 2.0`), with radius `r = (BUBBLE_SIZE / 2.0) * (0.65 + 0.35 * bubble_l_t)`.
- Right bubble center (when `bubble_r_t > 0.01`):
  - Slides out from inside the main pill's right edge (`main_x + main_w - BUBBLE_SIZE / 2.0`) to its resting center (`main_x + main_w + BUBBLE_GAP + BUBBLE_SIZE / 2.0`), with radius `r = (BUBBLE_SIZE / 2.0) * (0.65 + 0.35 * bubble_r_t)`.
- Window X on screen remains `(GetSystemMetrics(0) - total_w_px) / 2`, so the whole group stays naturally centered on the monitor AND `paint()`'s centered `ox = (bw - width) / 2` backdrop/custom-bg slice works unchanged!

### 5.5 Silhouette Mask & Visual Rendering (`paint()`)
- **Notch mode (`notch_style == 0`):** exact existing concave-shoulder + bottom-corner coverage loop (zero visual change).
- **Island mode (`notch_style == 1`):**
  - Corner radius of main pill:
    - Collapsed (`p = 0`): full semicircle capsule `r = (height / 2.0)` (so `36 pt` tall → `18 pt` radius; `6 pt` minimal → `3 pt` radius).
    - Expanded (`p = 1`): smooth 4-corner rounded card `r = (26.0 * scale).min(height / 2.0)` (matching existing bottom corner radius `10 + 16 = 26 pt`, applied symmetrically to all 4 corners).
    - Notification toast (`notice_t > 0`, `p = 0`): smooth 4-corner rounded card `r = (22.0 * scale).min(height / 2.0)`.
    - Interpolated smoothly across `p` and `notice_t`.
  - **Analytical SDF / supersampled coverage for Island:**
    - Main pill is an axis-aligned rounded rectangle `[main_x, 0, main_x + main_w, height]` with corner radius `r_main`.
    - Left/right bubbles (when active) are circles `(cx, cy = height / 2.0, r_bubble)`.
    - Only pixels outside the safe opaque interior of the main pill (and around the bubble bands `[0..main_x + r_main]` and `[main_x + main_w - r_main..width]`, plus top/bottom `r_main` bands) need coverage evaluation; interior pixels keep their full alpha untouched.
    - Coverage = `max(rounded_rect_cov, left_circle_cov, right_circle_cov)` using smooth 1-pixel SDF anti-aliasing (or 4×4 / analytical edge ramp) so circles and rounded corners are razor-sharp at every DPI (100%–200%), and the transparent gaps between pill and bubbles have exact `alpha = 0` (`pixel = 0x0000_0000`).
    - When `alpha` is scaled by `coverage`, all 4 premultiplied channels `(A, R, G, B)` are multiplied by `coverage`, preserving native translucent `Frost`/`Aura`/`Slate` alpha just as today.
  - **Bubble visuals (drawn before the silhouette mask, centered on each bubble's `(cx, cy)`):**
    - Closed bubbles always use solid black (`0xff00_0000`) matching the closed pill.
    - `BubbleKind::Notif`: Wisp's existing notification bell icon (white/accented per existing header bell, centered in the 36 pt circle) + system `RED` unread badge dot (`4.5 pt` diameter at top-right of the bell), fading smoothly by `bubble_t * collapsed_fade`.
    - `BubbleKind::Music`: Wisp's existing live tinted `waveform(...)` centered inside the 36 pt circle (matching Reference Image #1), fading smoothly by `bubble_t * collapsed_fade`.
  - **Center pill visuals in Island mode:**
    - All collapsed content coordinates offset horizontally by `main_x` (with `main_w` instead of `cur_w` for right-aligned elements like waveform/countdown and centered clock/lyrics).
    - When `center_pomo` is true in Island mode: left side draws the Pomodoro progress ring + phase label (`Focus` / `Break` / `Long Break` in `WHITE`, clean 1-line truncated if needed), right side draws `MM:SS` in `phase_color(phase)` — matching Reference Images #1 and #3!
    - When `center_music` is true: identical to today (album artwork on left, clock or synced lyrics centered, waveform on right), all shifted by `main_x`.
    - When idle: centered clock, shifted by `main_x`.
    - Expanded pages & notification toast: when `p > 0` or `notice_t > 0`, `ext_l` / `ext_r` fade to `0`, and `page_left` / `notice_view` center cleanly within the 4-corner rounded floating card.

### 5.6 Hit-Testing, Click Routing & Hover Behavior
- Pure hit helper `island_collapsed_hit(x, geom, left_kind, right_kind) -> IslandHit`:
  - `IslandHit::LeftBubble(kind)` if `x` is within the left bubble circle (`bubble_l_t > 0.2`).
  - `IslandHit::RightBubble(kind)` if `x` is within the right bubble circle (`bubble_r_t > 0.2`).
  - `IslandHit::MainPill` if `x` is within `[main_x, main_x + main_w]`.
  - `IslandHit::Gap` otherwise (transparent gap — Win32 already passes clicks through, and mouse-move ignores it).
- **Hover behavior (`open_on_hover`):**
  - **Main pill:** hovering `IslandHit::MainPill` triggers instant (`0 ms`) `open_on_hover` exactly like Classic Notch today (no dwell delay added).
  - **Side bubbles (click-only):** hovering `IslandHit::LeftBubble` or `IslandHit::RightBubble` does **not** trigger `open_on_hover`; instead it sets a subtle bubble hover highlight (e.g. slight circular tint lift via `WHITE` at ~8–10% alpha, matching Wisp's header hover style) and sets the hand cursor, ensuring the user's click always lands cleanly on the bubble.
  - Leaving a bubble (`WM_MOUSELEAVE`) simply clears the bubble hover highlight without affecting an unexpanded pill.
- **Click behavior when collapsed in Island mode:**
  - `LeftBubble(Notif)` / `RightBubble(Notif)` → expand and switch immediately to `TAB_NOTIF` (clearing `notif_unread`).
  - `LeftBubble(Music)` / `RightBubble(Music)` → expand and switch immediately to `TAB_MUSIC`.
  - `MainPill` → expand and switch to `TAB_POMO` if `center_pomo`, `TAB_MUSIC` if `center_music`, otherwise keep `active_tab`.

### 5.7 Ambient Frame Pacing Update
- Update `ambient_visual_active(...)` to also return `true` when collapsed in `Island` mode with `BubbleKind::Music` visible (`bubble_r_t > 0.05 || bubble_l_t > 0.05`) and `media_playing && !reduced_motion && collapsed_fade > 0`, so the animated waveform inside the right Music bubble runs smoothly at ~30 Hz (`PACE_AMBIENT`) even while Pomodoro occupies the center pill.

---

## 6. Left to the Builder

- Exact SDF vs supersampled inner-loop optimization in `paint()` for the Island silhouette mask (as long as corners/circles are cleanly anti-aliased, `alpha = 0` in gaps, premultiplied alpha is preserved for translucent styles, and no per-frame heap allocation occurs).
- Exact Pomodoro phase label padding/font index (`font 0` or `font 1` bold 13 pt) and exact `ISLAND_POMO_W` tuning so `Long Break` + `25:00` never collides with the ring or countdown.
- Exact `SettingsWindow` hover-pill bounds and switch-row spacing adjustment in `SettingsSection::Notch` so all existing Settings layout unit tests remain green and new tests cover the `Notch | Island` segmented pill.
- Updating `CLAUDE.md`, `docs/BEHAVIOR.md`, `README.md` (if needed), and git-ignored `UNRELEASED.md` in the same PR.

---

## 7. Verification & Test Plan

Unit tests (pure, headless, CI-safe on `windows-latest`):
1. `Settings::parse` / `Settings::format` round-trip for `notch_style=0|1` and invalid-value fallback to `0`.
2. `resolve_island_slots` covering all 5 adaptive combinations + Classic Notch (never spawns bubbles) + paused Pomodoro (`pomo.active()`) + expanded/notice/minimal suppression + Music-stopping promotion (`Notif` moves from left to right).
3. `island_geometry` & `island_collapsed_hit` covering 0, 1 (right), and 2 (left + right) bubbles, `main_x` offset, click-only bubble gating (`open_on_hover` ignores bubbles/gap, triggers on `MainPill`), click routing (`Notif` → `TAB_NOTIF`, `Music` → `TAB_MUSIC`, `MainPill`), `ISLAND_BUBBLE_MAX_LYRIC_W` cap when a bubble is present, and `DIB_W` bounds clamping.
4. `update_notices` unread behavior: verifying notifications arriving while collapsed (even if `active_tab == TAB_NOTIF` from an earlier visit) set `notif_unread = true`, and toast click/dismiss preserves `notif_unread` until `TAB_NOTIF` is opened.
5. Island silhouette alpha mask test verifying:
   - 4 corners of the pill have smooth anti-aliased alpha transitions (no concave shoulders),
   - pixels in the `8 pt` gap between main pill and side bubble have exact `0x0000_0000` (`alpha == 0`),
   - pixels inside the bubbles are opaque black (`0xff00_0000`),
   - translucent `Frost`/`Aura`/`Slate` interior pixels retain their premultiplied alpha.
6. `top_y_now` tests across `Notch` (`0`), `Island` (`10`), `Island` + Minimal (`4`), and `Island` + Minimal expanding (`4 -> 10`).
7. `ambient_visual_active` test verifying `PACE_AMBIENT` stays active when Music waveform is in a right bubble alongside Pomodoro.
8. `settings_win::hit_test` tests for the new `Notch | Island` selector and adjusted 4 behavior switches in `SettingsSection::Notch`.
9. Full Windows CI suite: `cargo build --release` (0 warnings), `cargo test` (all passing), and `cargo run --release -- --smoke-test` (`PASS`).
