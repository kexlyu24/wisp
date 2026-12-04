# Floating Island Pill & Adaptive Split Side Bubbles Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an optional Floating Island ("Island") shape mode alongside Wisp's Classic Notch, featuring a detached 4-corner rounded pill, adaptive right-first split circular side bubbles (Music & Unread Notifications), click-only bubble routing, and pixel-aligned frosted blur and Minimal mode.

**Architecture:** Keep Wisp's single `WS_EX_LAYERED` window, DIB, `Renderer`, `BackdropWorker`, and `MagnifierGrabber`. Extract pure Island state resolution, combined-group geometry, hit-testing, and anti-aliased multi-shape silhouette masking into a dedicated `src/island.rs` module, then wire `top_y`, springs, `BackdropJob.y0`, `update_cover`, rendering, and click-only bubble interaction through `src/settings.rs`, `src/settings_win.rs`, and `src/main.rs`.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`PixelFormat32bppPARGB`, `UpdateLayeredWindow` `ULW_ALPHA`), GitHub Actions `windows-latest` CI.

**Spec:** `docs/superpowers/specs/2026-12-02-floating-island-pill-design.md`

## Global Constraints

- **Windows-only toolchain:** Builds and tests run on Windows (`stable-x86_64-pc-windows-gnu`); from this Linux workspace, format-check locally with `rustfmt --edition 2021 --check` and verify compile, `cargo test`, and `--smoke-test` on Windows CI (0 compiler warnings required).
- **Git branch contract (`AGENTS.md`):** Implement on a new branch `feat/floating-island-pill` branched off `dev` (or after PR #58 lands on `dev`, per owner timing); open PR `--base dev`. Never commit `graphify-out/`.
- **Visual language (`AGENTS.md`):** Apple dark mode only (`WHITE`/`SECONDARY`/`TERTIARY`, system `RED` unread badge dot, existing `phase_color` for Pomodoro, existing album tint for waveform). No new accent colours, no card borders, no GDI-direct text draws (text always via `cached_text`), no per-frame surface allocations.
- **Classic Notch invariance:** `notch_style = 0` (`Notch`) remains the default with identical silhouette, `top_y = 0`, zero side bubbles, and intact `--smoke-test` assertions (`expanded 460x196, collapsed 200x36`).
- **Frame pacing (`AGENTS.md`):** Bubble pop-out/retract springs run at `PACE_MOTION`; animated Music waveform inside a side bubble keeps `pace_target >= PACE_AMBIENT`.
- **Settings window size:** `SET_WIN_W = 620.0`, `SET_WIN_H = 420.0` (unchanged); `Settings → Notch` must fit inside `420.0 pt` cleanly.
- **Exact spec values:** `ISLAND_TOP_GAP = 10.0`, `ISLAND_MINI_TOP_GAP = 4.0`, `BUBBLE_GAP = 8.0`, `BUBBLE_SIZE = COL_H` (`36.0`), `ISLAND_POMO_W = 228.0`, `ISLAND_BUBBLE_MAX_LYRIC_W = 350.0`, `DIB_W = EXP_W + 96.0` (`736.0`).

## Review Focus

1. **Switching `notch_style` while a frosted translucent panel is open or collapsed:** If the user toggles `Notch ↔ Island` in Settings while `Frost`/`Aura`/`Slate` (`blur > 0`) is active, `BackdropWorker` must re-capture at the new `y0` immediately (not reuse a stale `top = 0` or `top = 10` shot that looks vertically shifted by 10 pt) — pinned by Task 3's `BackdropWorker` `y0`-change test.
2. **Music stops while Pomodoro + Unread Notif are both active (left-to-right bubble promotion):** When `( 🔔• ) [ ◯ Focus ] ( |||| )` loses Music, `Notif` moves from `left` to `right`; `bubble_r_kind` must update smoothly to `Notif` while `bubble_l_t` retracts to `0` (never leaving two duplicate `Notif` bubbles or dropping `Notif` during transition) — pinned by Task 2 & Task 4's promotion tests.
3. **Rapid pointer transition from side bubble → 8 pt transparent gap → main pill (or off-window):** Hovering a bubble must never open the panel, hovering the gap must do nothing, leaving a bubble clears only the bubble hover highlight without collapsing an unexpanded state, and clicking `( 🔔• )` beside synced lyrics must land inside `NOTIF_W` (`±220 pt`) so `WM_MOUSELEAVE` does not immediately slam the panel shut — pinned by Task 2 & Task 5's hit/hover tests.
4. **Notification arriving while collapsed after a previous `TAB_NOTIF` visit:** Today `update_notices` checks `if self.active_tab != TAB_NOTIF` without `!self.expanded`, which silently suppresses `notif_unread` on subsequent notifications; clicking or right-click-dismissing a toast must also preserve `notif_unread` until `TAB_NOTIF` is opened — pinned by Task 4's `update_notices` unread test.
5. **Translucent `Frost`/`Aura`/`Slate` interior pixels vs opaque closed bubbles in `apply_island_silhouette`:** Multiplying premultiplied pixels by analytical coverage must preserve translucent `alpha < 255` inside the expanded card, leave `0x0000_0000` in every gap pixel, keep `alpha == 255` inside closed black bubbles, and never produce channel > alpha premultiplied corruption — pinned by Task 2's silhouette premultiplied-alpha test.

---

## File Structure

- **Modify `src/settings.rs`:** Add `pub notch_style: u32` (`0 = Notch`, `1 = Island`), `parse()`/`format()` support for `notch_style=0|1`, and unit tests.
- **Modify `src/settings_win.rs`:** Add `HIT_NOTCH_STYLE_BASE`, `notch_style_pill_rect()`, `notch_style_t`/`notch_style_v` sliding pill spring, `STYLE` card (`Notch | Island`) in `SettingsSection::Notch` above the 4 `BEHAVIOR` switches (adjusted to `NOTCH_SWITCH_ROW_H = 50.0`), click/hover handling that updates `layout` + backdrop dirty flag, and unit tests.
- **Create `src/island.rs`:** Pure, headless Island geometry, adaptive right-first slot resolver, click/hover hit-testing, `top_y_now`, and analytical anti-aliased multi-shape silhouette coverage mask with comprehensive unit tests.
- **Modify `src/main.rs`:** Declare `mod island;`, bump `DIB_W = EXP_W + 96.0`, add Island bubble springs & hover state to `State`, wire `top_y_now` across `CreateWindowExW`/`layout`/`paint`/`BackdropJob.y0`/`update_cover`, fix `update_notices` unread flag while collapsed, update `ambient_visual_active`, render Island center pill + side bubbles + `apply_island_silhouette`, wire click-only bubble hover/click/cursor handling, and add integration tests.
- **Modify `CLAUDE.md`, `docs/BEHAVIOR.md`, `README.md`, `UNRELEASED.md` (git-ignored):** Document Floating Island mode and adaptive split side bubbles.

---

### Task 1: Settings Persistence & `Settings → Notch` Shape Selector

**Files:**
- Modify: `src/settings.rs:9-152`, `src/settings.rs:230-305`
- Modify: `src/settings_win.rs:105-196`, `src/settings_win.rs:245-395`, `src/settings_win.rs:880-945`, `src/settings_win.rs:1165-1260`, `src/settings_win.rs:2335-2545`, `src/settings_win.rs:2650-3179`

**Interfaces:**
- Consumes: existing `Settings`, `SettingsWindow`, `spring_to`, `OPT_ROW_H`, `HIT_SWITCH_BASE`.
- Produces:
  - `Settings::notch_style: u32` (`0 = Notch` default, `1 = Island`), serialized as `notch_style=0|1` in `settings.txt`.
  - `settings_win::HIT_NOTCH_STYLE_BASE: i32 = 5050` (`+ 0` = Notch, `+ 1` = Island).
  - `settings_win::NOTCH_STYLE_CARD_Y: f64 = 114.0`, `settings_win::NOTCH_SWITCH_CARD_Y: f64 = 182.0`, `settings_win::NOTCH_SWITCH_ROW_H: f64 = 50.0`.
  - `settings_win::notch_style_pill_rect(i: usize) -> (f64, f64, f64, f64)` for `i in 0..2`.
  - `SettingsWindow::advance(...)` updated to also advance `notch_style_t` (`0.0` or `1.0`) and `notch_style_hover: [f64; 2]`.

- [ ] **Step 1: Write failing unit tests in `src/settings.rs` and `src/settings_win.rs`**

In `src/settings.rs` tests, add `notch_style_roundtrip_and_invalid_fallback`:
```rust
#[test]
fn notch_style_roundtrip_and_invalid_fallback() {
    assert_eq!(Settings::default().notch_style, 0);
    let mut s = Settings::default();
    s.notch_style = 1;
    let formatted = s.format();
    assert!(formatted.contains("notch_style=1\n"));
    assert_eq!(Settings::parse(&formatted).notch_style, 1);
    assert_eq!(Settings::parse("notch_style=99\n").notch_style, 0);
    assert_eq!(Settings::parse("notch_style=abc\n").notch_style, 0);
}
```
In `src/settings_win.rs` tests, add `notch_section_shape_pills_and_switches_fit_within_window`:
```rust
#[test]
fn notch_section_shape_pills_and_switches_fit_within_window() {
    let ctx = HitContext {
        section: SettingsSection::Notch,
        has_custom_image: false,
        bg_style: 3,
        update_action_enabled: true,
        update_downloading: false,
    };
    for i in 0..2 {
        let r = notch_style_pill_rect(i);
        assert_eq!(hit_test(ctx, r.0 + r.2 * 0.5, r.1 + r.3 * 0.5), HIT_NOTCH_STYLE_BASE + i as i32);
    }
    for k in 0..4 {
        let ry = NOTCH_SWITCH_CARD_Y + k as f64 * NOTCH_SWITCH_ROW_H;
        assert_eq!(hit_test(ctx, CONTENT_X + 20., ry + 20.), HIT_SWITCH_BASE + k as i32);
    }
    assert!(NOTCH_SWITCH_CARD_Y + 4. * NOTCH_SWITCH_ROW_H + 26. <= SET_WIN_H);
}
```
Update any existing `settings_win.rs` test that hit-tests `SettingsSection::Notch` switch rows using `SWITCH_CARD_Y` / `SWITCH_ROW_H` to use `NOTCH_SWITCH_CARD_Y` / `NOTCH_SWITCH_ROW_H` (keeping `SWITCH_CARD_Y` / `SWITCH_ROW_H` for `SettingsSection::General`).

- [ ] **Step 2: Implement `Settings::notch_style` in `src/settings.rs`**

Add `pub notch_style: u32` (default `0`) to `Settings`, parse `notch_style` accepting `0..=1`, and emit `notch_style={}\n` in `Settings::format`.

- [ ] **Step 3: Implement `Notch | Island` selector in `src/settings_win.rs`**

- Add `notch_style_t: f64`, `notch_style_v: f64`, `notch_style_hover: [f64; 2]`, `notch_style_hover_v: [f64; 2]` to `SettingsWindow` (reset in `reset_hover_springs`, snapped in `snap_visuals`, sprung in `advance`).
- Define `HIT_NOTCH_STYLE_BASE = 5050`, `NOTCH_STYLE_CARD_Y = 114.0`, `NOTCH_SWITCH_CARD_Y = 182.0`, `NOTCH_SWITCH_ROW_H = 50.0`, and `notch_style_pill_rect(i: usize)` (two `66 × 24 pt` pills right-aligned inside the `OPT_ROW_H = 44 pt` card with `4 pt` gap).
- Render in `SettingsSection::Notch`:
  - `STYLE` section label at `y = 98.0`, card at `NOTCH_STYLE_CARD_Y` (`44 pt`), label `"Notch shape"`, and segmented `Notch` | `Island` pills with sliding active pill (`notch_style_t`) matching Framing/Opacity styling.
  - `BEHAVIOR` label at `y = 166.0`, 4-row switch card at `NOTCH_SWITCH_CARD_Y` with `NOTCH_SWITCH_ROW_H = 50.0`, footer `"Changes save automatically."` at `NOTCH_SWITCH_CARD_Y + 4. * NOTCH_SWITCH_ROW_H + 10.`.
- In `SettingsSection::Notch` hit-test & hover-box logic, hit-test `notch_style_pill_rect(0..2)` and the 4 rows at `NOTCH_SWITCH_CARD_Y + k * NOTCH_SWITCH_ROW_H`.
- On click of `HIT_NOTCH_STYLE_BASE..HIT_NOTCH_STYLE_BASE + 2`: set `state.settings.notch_style = (h - HIT_NOTCH_STYLE_BASE) as u32`, save settings, set `state.backdrop_params_dirty = true`, call `state.layout(main_hwnd)`, and `InvalidateRect(main_hwnd, null(), 0)`.

- [ ] **Step 4: Format check & commit**

Run: `rustfmt --edition 2021 --check src/settings.rs src/settings_win.rs`
Expected: exit 0 (no diff).
Commit: `feat(settings): add Notch/Island shape selector and persistence`

---

### Task 2: Pure Island Module (`src/island.rs`)

**Files:**
- Create: `src/island.rs`
- Modify: `src/main.rs:1-40` (declare `mod island;`)

**Interfaces:**
- Consumes: nothing from `main.rs` (accepts primitive dimensions/parameters so `src/island.rs` stays completely self-contained and headless-testable).
- Produces (all `pub(crate)` in `src/island.rs`):
  - Constants:
    - `ISLAND_TOP_GAP: f64 = 10.0`
    - `ISLAND_MINI_TOP_GAP: f64 = 4.0`
    - `BUBBLE_GAP: f64 = 8.0`
    - `BUBBLE_SIZE: f64 = 36.0`
    - `ISLAND_POMO_W: f64 = 228.0`
    - `ISLAND_BUBBLE_MAX_LYRIC_W: f64 = 350.0`
  - Types:
    - `BubbleKind { None, Music, Notif }` (`Clone, Copy, PartialEq, Eq, Debug`)
    - `IslandSlots { pub center_pomo: bool, pub center_music: bool, pub right: BubbleKind, pub left: BubbleKind }`
    - `BubbleCircle { pub cx: f64, pub cy: f64, pub r: f64 }`
    - `IslandGeometry { pub total_w: f64, pub main_x: f64, pub main_w: f64, pub left: Option<BubbleCircle>, pub right: Option<BubbleCircle> }`
    - `IslandHit { MainPill, LeftBubble(BubbleKind), RightBubble(BubbleKind), Gap }`
  - Functions:
    - `pub(crate) fn top_y(is_island: bool, mini_t: f64, progress: f64, notice_t: f64) -> f64`
    - `pub(crate) fn resolve_island_slots(is_island: bool, collapsed_clean: bool, pomo_active: bool, media_playing: bool, notif_unread: bool) -> IslandSlots`
    - `pub(crate) fn effective_lyric_cap(is_island: bool, has_bubble: bool, max_lyric_w: f64) -> f64`
    - `pub(crate) fn compute_island_geometry(is_island: bool, main_w: f64, cur_h: f64, bubble_l_t: f64, bubble_r_t: f64, progress: f64, max_w: f64) -> IslandGeometry`
    - `pub(crate) fn island_collapsed_hit(x: f64, y: f64, geom: IslandGeometry, bubble_l_t: f64, bubble_r_t: f64, left_kind: BubbleKind, right_kind: BubbleKind) -> IslandHit`
    - `pub(crate) fn island_corner_radius(cur_h: f64, progress: f64, notice_t: f64, scale: f64) -> f64`
    - `pub(crate) fn apply_island_silhouette(pixels: &mut [u32], stride: usize, width: usize, height: usize, scale: f64, geom: IslandGeometry, main_radius_px: f64)`

- [ ] **Step 1: Write `src/island.rs` tests first (in `#[cfg(test)] mod tests`)**

Include tests pinning every spec requirement and Review Focus items #2, #3, #5:
- `top_y_interpolates_notch_island_and_minimal_states`:
  - Notch (`is_island = false`): returns `0.0` for any `(mini_t, progress, notice_t)`.
  - Island standard (`0., 0., 0.`): `10.0`; Island minimal (`1., 0., 0.`): `4.0`; Island minimal expanding (`1., 1., 0.`): `10.0`; Island minimal notice (`1., 0., 1.`): `10.0`.
- `resolve_island_slots_right_first_and_promotion`:
  - Classic Notch: `right == None`, `left == None`.
  - Idle + Notif: `center_pomo == false`, `center_music == false`, `right == Notif`, `left == None`.
  - Music + Notif: `center_music == true`, `right == Notif`, `left == None`.
  - Paused/running Pomodoro + Notif: `center_pomo == true`, `right == Notif`, `left == None`.
  - Pomodoro + Music: `center_pomo == true`, `right == Music`, `left == None`.
  - Pomodoro + Music + Notif: `center_pomo == true`, `right == Music`, `left == Notif`.
  - Music stops while Pomodoro + Notif active: `right == Notif`, `left == None` (promotion verified).
  - `!collapsed_clean` (expanded / notice / minimal): `right == None`, `left == None`.
- `geometry_hit_testing_and_lyric_cap`:
  - 0 bubbles: `main_x == 0.`, `total_w == main_w`, `left.is_none()`, `right.is_none()`.
  - 1 bubble (right): `main_x == 0.`, `total_w == main_w + BUBBLE_GAP + BUBBLE_SIZE`, hit inside main pill → `MainPill`, hit in 8 pt gap → `Gap`, hit inside right circle → `RightBubble(Notif)`.
  - 2 bubbles: `main_x == BUBBLE_GAP + BUBBLE_SIZE`, `total_w == main_w + 2. * (BUBBLE_GAP + BUBBLE_SIZE)`, hits distinguish `LeftBubble`, `Gap`, `MainPill`, `Gap`, `RightBubble`.
  - `effective_lyric_cap(true, true, 620.) == ISLAND_BUBBLE_MAX_LYRIC_W` (`350.0`), and `350.0 + 44.0 <= 440.0` (`NOTIF_W`).
  - `effective_lyric_cap(true, false, 620.) == 620.0` and `effective_lyric_cap(false, false, 620.) == 620.0`.
  - Expanding (`progress = 1.0`) collapses `ext_l`/`ext_r` to `0.0`.
- `silhouette_preserves_premultiplied_alpha_clears_gaps_and_rounds_four_corners`:
  - Fill a `160 × 36` test buffer with opaque black (`0xff00_0000`) and run `apply_island_silhouette` with 1 right bubble (`main_w = 100`, `bubble_r_t = 1.0`, `scale = 1.0`):
    - Top-left corner `(0, 0)` and top-right of main pill `(99, 0)` have `alpha == 0` (no concave shoulders).
    - Center of main pill `(50, 18)` has `0xff00_0000`.
    - Gap pixel `(104, 18)` has exact `0x0000_0000`.
    - Right bubble center `(126, 18)` has `0xff00_0000`; bubble corner `(108, 0)` has `alpha == 0`.
  - Fill a `120 × 80` expanded translucent test buffer with premultiplied 80% Frost (`0xcc0b_0c0e`, `main_radius_px = 26.0`, no bubbles):
    - Interior pixel `(60, 40)` stays exact `0xcc0b_0c0e`.
    - All 4 outer corners `(0, 0)`, `(119, 0)`, `(0, 79)`, `(119, 79)` have `0x0000_0000`.
    - Every pixel satisfies `R <= A && G <= A && B <= A` (valid premultiplied PARGB).

- [ ] **Step 2: Implement `src/island.rs` and declare `mod island;` in `src/main.rs`**

Implementation notes for `apply_island_silhouette`:
- Compute signed distance `sdf_rounded_rect(px, py, x0, y0, x1, y1, r)` for the main pill and `sdf_circle(px, py, cx, cy, r)` for active bubbles (`d = min(d_main, d_left, d_right)`).
- Convert signed distance to smooth analytical coverage `cov = (0.5 - d).clamp(0.0, 1.0)`.
- Fast-path skip rows/columns strictly inside the main pill interior (`x` in `[main_x + r + 1 .. main_x + main_w - r - 1]` and `y` in `[r + 1 .. height - r - 1]`) so the interior touches zero pixels per frame.
- For pixels with `cov <= 0.0`, write `0`; for `0.0 < cov < 1.0`, scale all 4 premultiplied channels `(A, R, G, B)` by `cov`.

- [ ] **Step 3: Format check & commit**

Run: `rustfmt --edition 2021 --check src/island.rs`
Expected: exit 0.
Commit: `feat(island): add pure Island layout, slot resolver, hit-test, and silhouette module`

---

### Task 3: Vertical `top_y` Positioning, Backdrop Alignment & Minimal-Mode Cover Alignment

**Files:**
- Modify: `src/main.rs:1901-2025` (`update_cover`), `src/main.rs:4977-5075` (`update_backdrop`), `src/main.rs:5391-5405` (`layout`), `src/main.rs:6770-6845` (`BackdropJob` / `BackdropWorker`), `src/main.rs:12388-12412` (`UpdateLayeredWindow`), `src/main.rs:15475-15515` (`CreateWindowExW`)

**Interfaces:**
- Consumes: `island::top_y`, `island::ISLAND_TOP_GAP`, `Settings::notch_style`.
- Produces:
  - `State::is_island(&self) -> bool` (`self.settings.notch_style == 1`).
  - `State::top_y_now(&self) -> f64`.
  - `BackdropJob.y0: i32` and `BackdropWorker` tracking `last_y0: i32` so any change in `y0` forces a fresh `MagnifierGrabber::grab` at `Rect { left: x0, top: y0, right: x0 + w, bottom: y0 + h }`.
  - `backdrop_capture_origin_changed(last_y0: i32, y0: i32) -> bool` (pure helper).

- [ ] **Step 1: Add unit test in `src/main.rs` pinning Review Focus #1**

Add `island_top_y_and_backdrop_origin_invalidation`:
```rust
#[test]
fn island_top_y_and_backdrop_origin_invalidation() {
    let mut s = create_test_state();
    s.settings.notch_style = 0;
    assert_eq!(s.top_y_now(), 0.0);
    s.settings.notch_style = 1;
    assert_eq!(s.top_y_now(), island::ISLAND_TOP_GAP);
    s.mini_t = 1.0;
    assert_eq!(s.top_y_now(), island::ISLAND_MINI_TOP_GAP);
    s.progress = 1.0;
    assert_eq!(s.top_y_now(), island::ISLAND_TOP_GAP);
    assert!(backdrop_capture_origin_changed(0, 10));
    assert!(!backdrop_capture_origin_changed(10, 10));
}
```

- [ ] **Step 2: Wire `top_y_now` into window placement, `BackdropWorker`, and `update_cover`**

- Add `State::is_island(&self) -> bool` and `State::top_y_now(&self) -> f64` delegating to `island::top_y(self.is_island(), self.mini_t, self.progress, self.notice_t)`.
- `State::layout(hwnd)`: pass `self.px(self.top_y_now())` as `y` to `SetWindowPos`.
- `paint(hwnd, s)`: pass `y: s.px(s.top_y_now())` in `position = Point { x, y }` for `UpdateLayeredWindow`.
- `CreateWindowExW`: use `state.px(state.top_y_now())` for initial `y`.
- `BackdropJob`: add `y0: i32`, populated with `self.px(self.top_y_now())` in `update_backdrop`.
- `BackdropWorker::start`: track `last_y0: i32 = i32::MIN`; if `need_capture || last_y0 != job.y0 || last_dims != dims || last_shot.len() != job.w * job.h`, capture `Rect { left: job.x0, top: job.y0, right: job.x0 + job.w as i32, bottom: job.y0 + job.h as i32 }` and update `last_y0 = job.y0` (marking `shot_changed = true` when `y0` changed).
- `State::update_cover`: offset cover-sampling `Rect` top & bottom by `let top_off = if self.is_island() { self.px(island::ISLAND_TOP_GAP) } else { 0 };` (using fixed `ISLAND_TOP_GAP` as the reference region so Minimal mode does not oscillate when `mini_t` moves `top_y` between `10` and `4`).

- [ ] **Step 3: Format check & commit**

Run: `rustfmt --edition 2021 --check src/main.rs` (verify zero diff on touched lines).
Commit: `feat(island): wire top_y across window layout, frosted backdrop capture, and minimal cover check`

---

### Task 4: Bubble Springs, `DIB_W`, `update_notices` Fix & Ambient Frame Pacing

**Files:**
- Modify: `src/main.rs:760-766` (`DIB_W`), `src/main.rs:1240-1280` (`State`), `src/main.rs:1670-1705` (`State::new`), `src/main.rs:2250-2270` (`col_base_w` / `panel_w_now`), `src/main.rs:3330-3410` (`State::advance`), `src/main.rs:4670-4700` (`update_notices`), `src/main.rs:13070-13265` (`0x8001` pacing & `resized`), `src/main.rs:14805-14825` (`ambient_visual_active`), `src/main.rs:16240-16270` (`create_test_state`), `src/main.rs:18260-18285` (ambient tests)

**Interfaces:**
- Consumes: `island::BubbleKind`, `island::IslandSlots`, `island::IslandGeometry`, `island::resolve_island_slots`, `island::compute_island_geometry`, `island::effective_lyric_cap`, `island::ISLAND_POMO_W`.
- Produces:
  - `State` fields: `bubble_r_t: f64`, `bubble_r_v: f64`, `bubble_r_kind: island::BubbleKind`, `bubble_r_hover: f64`, `bubble_r_hover_v: f64`, `bubble_l_t: f64`, `bubble_l_v: f64`, `bubble_l_kind: island::BubbleKind`, `bubble_l_hover: f64`, `bubble_l_hover_v: f64`, `bubble_hovered: i8` (`0` = none, `-1` = left, `1` = right).
  - `State::island_slots(&self) -> island::IslandSlots`.
  - `State::island_geometry(&self) -> island::IslandGeometry`.
  - `State::main_pill_w_now(&self) -> f64` (returns the center pill width without side bubbles; `panel_w_now()` returns `self.island_geometry().total_w` when `is_island()`, unchanged when Notch).
  - Updated `ambient_visual_active(expanded, active_tab, media_playing, reduced_motion, collapsed_fade, timer_t, music_bubble_visible: bool) -> bool`.
  - Pure helper `should_mark_notif_unread(expanded: bool, active_tab: usize) -> bool`.

- [ ] **Step 1: Add failing unit tests in `src/main.rs` pinning Review Focus #2 & #4**

Add:
- `notif_unread_marks_when_collapsed_even_if_last_tab_was_notif`:
  - `assert!(should_mark_notif_unread(false, TAB_NOTIF));`
  - `assert!(should_mark_notif_unread(true, TAB_MUSIC));`
  - `assert!(!should_mark_notif_unread(true, TAB_NOTIF));`
- `island_bubble_springs_promote_notif_from_left_to_right_without_duplicates`:
  - Create test state with `notch_style = 1`, `pomo` active, `media.playing = true`, `notif_unread = true`, `notif_history` non-empty; advance springs to settle → assert `bubble_r_kind == Music`, `bubble_l_kind == Notif`, both `> 0.99`.
  - Set `media.playing = false` and advance springs to settle → assert `bubble_r_kind == Notif`, `bubble_r_t > 0.99`, `bubble_l_t < 0.01`, `bubble_l_kind == None`.
- Update `ambient_visual_active_gates_paused_hidden_and_inactive_tabs` to pass `music_bubble_visible` and assert `ambient_visual_active(false, TAB_POMO, true, false, 1., 1., true) == true` (right-bubble Music waveform stays at `PACE_AMBIENT` while Pomodoro is in center pill!).

- [ ] **Step 2: Implement `DIB_W`, bubble springs, `update_notices` fix, and ambient pacing**

- Update `DIB_W = EXP_W + 96.0` (`736.0`).
- Add bubble fields to `State`, `State::new`, and `create_test_state`.
- Implement `State::island_slots(&self)` calling `island::resolve_island_slots(self.is_island(), !self.expanded && !self.notice_shown() && !self.covered && self.progress < 0.05, self.pomo.active(), self.media.playing, self.notif_unread && !self.notif_history.is_empty())`.
- Update `col_base_w(&self)`:
  - In `Island` mode when `self.pomo.active()` (with `timer_t > 0.0`): interpolate main pill width toward `ISLAND_POMO_W` (`228.0`) instead of `COL_W` (`320.0`) so Pomodoro + phase label + countdown stays compact like Reference Images #1 & #3.
  - When collapsed lyrics are active in `Island` mode, clamp `self.lyric_w` with `island::effective_lyric_cap(true, slots.right != BubbleKind::None || slots.left != BubbleKind::None, MAX_LYRIC_W)`.
- Implement `State::main_pill_w_now(&self)` (current `panel_w_now` logic) and update `State::panel_w_now(&self)` to return `self.island_geometry().total_w`.
- In `State::advance(dt)`:
  - Advance `bubble_r_t` / `bubble_l_t` toward `1.0` when `slots.right != None` / `slots.left != None`, else `0.0` (spring `omega = 18.0, zeta = 0.85`, snapped when `reduced_motion`).
  - Update `bubble_r_kind` immediately whenever `slots.right != None`, and clear to `BubbleKind::None` once `bubble_r_t < 0.005` (same for `bubble_l_kind`).
  - Advance `bubble_r_hover` / `bubble_l_hover` smoothly (`omega = 24.0, zeta = 0.9`).
  - Include bubble spring motion in `advance`'s return value and in `0x8001`'s `resized` check (`prev_br != s.bubble_r_t || prev_bl != s.bubble_l_t`) + bubble hover motion in `s.ui_animating`!
- In `State::update_notices`: replace `if self.active_tab != TAB_NOTIF` with `if should_mark_notif_unread(self.expanded, self.active_tab)`. Keep `open_notice` and right-click toast dismiss NOT clearing `notif_unread` (per owner decision `2. B`).
- Update `ambient_visual_active` to accept `music_bubble_visible: bool` and return `true` when `!expanded && collapsed_fade > 0.001 && (timer_t < 0.999 || music_bubble_visible)`.

- [ ] **Step 3: Format check & commit**

Run: `rustfmt --edition 2021 --check src/main.rs`
Commit: `feat(island): add adaptive bubble springs, unread notification fix, and ambient pacing`

---

### Task 5: Island Rendering & Click-Only Bubble Interaction

**Files:**
- Modify: `src/main.rs:11967-12415` (`paint()`), `src/main.rs:13375-13445` (`WM_MOUSEMOVE`), `src/main.rs:13770-13830` (`WM_MOUSELEAVE`), `src/main.rs:14020-14035` (`WM_LBUTTONUP` collapsed click), `src/main.rs:14450-14520` (`WM_SETCURSOR` if present)

**Interfaces:**
- Consumes: `island::apply_island_silhouette`, `island::island_corner_radius`, `island::island_collapsed_hit`, `island::IslandHit`, `island::BubbleKind`, `State::island_geometry`, `State::island_slots`, `State::main_pill_w_now`.
- Produces:
  - Pure helper `island_click_target_tab(hit: island::IslandHit, slots: island::IslandSlots, current_tab: usize) -> Option<usize>` (returns `Some(TAB_NOTIF)` for `Notif` bubble, `Some(TAB_MUSIC)` for `Music` bubble, `Some(TAB_POMO)`/`Some(TAB_MUSIC)`/`Some(current_tab)` for `MainPill`, `None` for `Gap`).
  - Pure helper `island_hover_should_expand(is_island: bool, hit: island::IslandHit) -> bool` (returns `true` for Notch or `MainPill`, `false` for `LeftBubble`/`RightBubble`/`Gap`).

- [ ] **Step 1: Add unit tests in `src/main.rs` pinning Review Focus #3**

Add `island_click_routing_and_click_only_bubble_hover`:
```rust
#[test]
fn island_click_routing_and_click_only_bubble_hover() {
    let slots = island::resolve_island_slots(true, true, true, true, true);
    assert!(island_hover_should_expand(false, island::IslandHit::Gap));
    assert!(island_hover_should_expand(true, island::IslandHit::MainPill));
    assert!(!island_hover_should_expand(true, island::IslandHit::RightBubble(island::BubbleKind::Music)));
    assert!(!island_hover_should_expand(true, island::IslandHit::LeftBubble(island::BubbleKind::Notif)));
    assert!(!island_hover_should_expand(true, island::IslandHit::Gap));

    assert_eq!(island_click_target_tab(island::IslandHit::LeftBubble(island::BubbleKind::Notif), slots, TAB_CAL), Some(TAB_NOTIF));
    assert_eq!(island_click_target_tab(island::IslandHit::RightBubble(island::BubbleKind::Music), slots, TAB_CAL), Some(TAB_MUSIC));
    assert_eq!(island_click_target_tab(island::IslandHit::MainPill, slots, TAB_CAL), Some(TAB_POMO));
    assert_eq!(island_click_target_tab(island::IslandHit::Gap, slots, TAB_CAL), None);
}
```

- [ ] **Step 2: Render Island center pill, side bubbles, and silhouette mask in `paint()`**

- In `paint(hwnd, s)`:
  - Compute `let geom = s.island_geometry();` and `let main_x = geom.main_x; let main_w = geom.main_w;`.
  - Offset collapsed artwork (`base_x` when `p < 1`), collapsed waveform (`main_x + main_w - 30.`), collapsed lyrics (`main_x + side`, width `main_w - 2. * side`), collapsed clock (centered on `main_x + main_w / 2.`), and collapsed Pomodoro timer by `main_x` / `main_w`.
  - When `s.is_island() && s.pomo.active()` (collapsed Pomodoro in Island mode):
    - Suppress center album artwork (`art_opacity *= 1. - s.timer_t`) and center waveform (already gated by `1. - s.timer_t`).
    - Draw Pomodoro progress ring on the left (`main_x + 22.`), phase label (`"Focus"` / `"Break"` / `"Long Break"`, `WHITE`, via `collapsed_text`) next to the ring (`main_x + 38.`), and countdown `MM:SS` in `phase_color(phase)` on the right (`main_x + main_w - 86.`), all faded by `timer_o`.
  - Draw detached left/right bubbles (when `s.is_island()` and `geom.left` / `geom.right` is `Some(circle)`):
    - Subtle hover highlight ring/fill (`r.round_alpha` circular fill `WHITE` at `0.10 * hover_t` inside the bubble).
    - `BubbleKind::Notif`: draw Wisp's existing bell icon (`icon_opt(s, 13, cx - 9., cy - 9., WHITE, bubble_t * collapsed_fade, 0.)`) + system `RED` unread badge dot (`pill_opt` `5 × 5 pt` circle at `(cx + 4., cy - 9.)`), matching the expanded header bell.
    - `BubbleKind::Music`: draw `waveform(s, cx, cy, 12., tint, bubble_t * collapsed_fade, 1.0)`.
  - At the end of `paint()` (after `ren.flush()`):
    - If `s.is_island()`: call `island::apply_island_silhouette(pixels_slice, s.stride, width, height, s.scale, geom, island::island_corner_radius(s.panel_h_now(), p, s.notice_t, s.scale))`.
    - Else: run the existing Classic Notch concave-shoulder + bottom-corner loop unchanged.

- [ ] **Step 3: Wire click-only bubble hover, click routing, and `WM_MOUSELEAVE` in `procedure()`**

- In `0x200` (`WM_MOUSEMOVE`):
  - Compute `x = (l as i16) as f64 / s.scale`, `y = ((l >> 16) as i16) as f64 / s.scale` BEFORE the `open_on_hover` check.
  - When `!s.expanded`:
    - Evaluate `let hit = if s.is_island() { island::island_collapsed_hit(x, y, s.island_geometry(), s.bubble_l_t, s.bubble_r_t, s.bubble_l_kind, s.bubble_r_kind) } else { island::IslandHit::MainPill };`
    - Update `s.bubble_hovered` (`-1` for `LeftBubble`, `1` for `RightBubble`, `0` otherwise); invalidate if changed.
    - Gate `open_on_hover` on `island_hover_should_expand(s.is_island(), hit)`.
- In `0x2a3` (`WM_MOUSELEAVE`):
  - Always clear `s.bubble_hovered = 0` (invalidating if it was non-zero). When `!s.expanded`, do not disturb layout.
- In `0x202` (`WM_LBUTTONUP`) when `!s.expanded && s.fullscreen_mode == FullscreenMode::None`:
  - If `s.is_island()`: compute `hit = island::island_collapsed_hit(...)`. If `let Some(target_tab) = island_click_target_tab(hit, s.island_slots(), s.active_tab)`: set `s.active_tab = target_tab`, snap `s.tab_from = target_tab; s.tab_to = target_tab; s.tab_t = 1.;` (so it opens directly onto the chosen tab), clear `s.notif_unread = false` when `target_tab == TAB_NOTIF`, set `s.expanded = true`, `s.bubble_hovered = 0`, `s.layout(hwnd)`, and `InvalidateRect`. If `None` (`Gap`), ignore.
- In `WM_SETCURSOR` (if cursor switching exists): show hand cursor when `!s.expanded && s.bubble_hovered != 0`.

- [ ] **Step 4: Format check & commit**

Run: `rustfmt --edition 2021 --check src/main.rs`
Commit: `feat(island): render floating pill, split side bubbles, and click-only routing`

---

### Task 6: Documentation Updates & Full Windows CI Verification

**Files:**
- Modify: `CLAUDE.md`
- Modify: `docs/BEHAVIOR.md`
- Modify: `README.md` (short mention only if appropriate, keeping README short per `AGENTS.md`)
- Modify: `UNRELEASED.md` (git-ignored Indonesian changelog)

**Interfaces:**
- Consumes: all completed Island symbols & behaviors from Tasks 1–5.
- Produces: updated docs + green Windows CI run on PR into `dev`.

- [ ] **Step 1: Update `CLAUDE.md`, `docs/BEHAVIOR.md`, and `UNRELEASED.md`**

- Document `Settings::notch_style` (`0 = Notch`, `1 = Island`), `src/island.rs`, floating `top_y` alignment (window, `BackdropWorker`, `update_cover`), adaptive right-first split bubbles, click-only bubble interaction, `ISLAND_BUBBLE_MAX_LYRIC_W`, and `update_notices` unread fix.

- [ ] **Step 2: Commit docs, push branch `feat/floating-island-pill`, open PR `--base dev`, and watch Windows CI**

Run:
```bash
git push -u origin feat/floating-island-pill
gh pr create --base dev --title "feat(island): Floating Island pill mode with adaptive split side bubbles" --body "..."
gh pr checks --watch --interval 10
```
Expected Windows CI output (inspect full logs via `gh run view <RUN_ID> --log`):
- `cargo build --release --locked`: **0 warnings**
- `cargo test --locked`: **0 failed** (all new `island`, `settings`, `settings_win`, and `main` tests passing)
- `cargo run --release -- --smoke-test`: **PASS**
