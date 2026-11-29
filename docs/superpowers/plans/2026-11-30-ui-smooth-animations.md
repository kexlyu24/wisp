# Full-App Smooth UI Animations Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Upgrade all remaining snapping Wisp UI surfaces (Pomodoro, Now Playing controls, Calendar month navigation + agenda, To-do, File Shelf, Quick Access, Notification Center, and Settings Popup) with cohesive spring animations, true alpha-blended hover/fade fills, and clipped directional transitions.

**Architecture:** Extend `src/render.rs` with `Renderer::set_clip`/`reset_clip`, `argb_alpha`, `round_alpha`, `ring_alpha`, and `polygon_alpha`; add shared `spring_to` + `pub(crate) struct HoverBox` and clean `WM_MOUSELEAVE` hover clearing in `src/main.rs`; isolate per-page animation state into `PomoAnim`, `MusicAnim`, `CalAnim`, `TodoAnim`, `ShelfAnim`, `QuickAnim`, `NotifAnim` (all advanced in `State::advance` and keeping `PACE_MOTION` via `ui_animating`); and wire group-scoped hover + Blur slider springs into `src/settings_win.rs`.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`src/render.rs`, `src/main.rs`, `src/settings_win.rs`), `cargo test`.

**Spec:** [docs/superpowers/specs/2026-11-30-ui-smooth-animations-design.md](../specs/2026-11-30-ui-smooth-animations-design.md)

## Global Constraints

- **Windows-only build:** Verify `rustfmt --edition 2021 --check src/render.rs src/main.rs src/settings_win.rs` and run pure-Rust unit tests via standalone `rustc --edition 2021 --test` locally; full `cargo test --locked`, `cargo build --release --locked`, and `--smoke-test` run on GitHub Actions Windows CI.
- **Zero per-frame allocations & intact alpha:** All `*_alpha` GDI+ draws reuse `self.brush`/`self.path` and force `0xff` alpha in the touched clipped box (`ensure_opaque_rect`).
- **PR #50 compatibility:** Keep `argb_alpha` and `Renderer::round_alpha` signature/behavior aligned with PR #50.
- **No layout/hit-test regressions:** Keep all hit codes, hit boxes, and smoke-test dimensions unchanged.

## Review Focus

- **`src/render.rs` alpha & clipping correctness:** Confirm `argb_alpha` packs `COLORREF` (`0x00BBGGRR`) + clamped finite alpha cleanly, `GdipSetClipRect` / `GdipResetClip` pairs cleanly with `self.clip` in `ensure_opaque_rect`, and no caller leaves `self.clip` set on early returns.
- **`HoverBox` & `WM_MOUSELEAVE` hygiene:** Confirm fresh entry snaps position/size before fading in, moving glides smoothly, leaving fades cleanly in place (or toward anchor), collapse/page-change resets cleanly, and `WM_MOUSELEAVE` clears hover even while editing/modal/alert without collapsing the notch.
- **Calendar directional month transitions:** Confirm `›` slides left/enters right, `‹` slides right/enters left, `Today` auto-selects direction, both GDI `dc` and GDI+ `Renderer` clip strictly inside the right pane without crossing `x = 222`, and `SelectClipRgn(dc, null_mut())` + `r.reset_clip()` always run before leaving `calendar_page`.
- **To-do / Shelf / Quick / Notif / Pomo / Music / Settings springs:** Confirm `TodoAnim::checks` stays synced on add/delete/clear/toggle without index panic, `ShelfAnim`/`TodoAnim`/`CalAnim` spring scrolls clamp cleanly when items shrink, `reduced_motion` snaps every spring in 1 tick, and `PACE_MOTION` activates while `ui_animating` or `settings_win_moving` is true and settles to `PACE_AMBIENT`/`PACE_IDLE`.

---

### Task 1: Renderer alpha/clip primitives (`src/render.rs`), shared `HoverBox` & `WM_MOUSELEAVE` hygiene (`src/main.rs`)

**Files:**
- Modify: `src/render.rs` (`GdipSetClipRect`, `clip` field, `set_clip`, `reset_clip`, `ensure_opaque_rect`, `argb_alpha`, `round_alpha`, `ring_alpha`, `polygon_alpha`)
- Modify: `src/main.rs` (`spring_to`, `pub(crate) struct HoverBox`, `round_alpha_opt`, `pill_alpha_opt`, `ring_alpha_opt`, `polygon_alpha_opt`, `draw_close_button_opt` true-alpha upgrade, `0x2a3` `WM_MOUSELEAVE` hover clearing)

**Interfaces:**
- Produces: `Renderer::{set_clip, reset_clip, round_alpha, ring_alpha, polygon_alpha}`, `argb_alpha`, `spring_to`, `pub(crate) struct HoverBox`, `*_alpha_opt` helpers.

- [ ] **Step 1: Add clip and alpha-fill methods to `src/render.rs`**
- [ ] **Step 2: Add `spring_to`, `HoverBox`, `*_alpha_opt`, true-alpha `draw_close_button_opt`, and `0x2a3` hover clearing to `src/main.rs`**
- [ ] **Step 3: Check `rustfmt` and commit**

```bash
git add src/render.rs src/main.rs
git commit -m "feat(render): add alpha-blended shape fills, GDI+ rect clipping, and shared HoverBox

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Pomodoro, Now Playing controls, and Calendar animations (`src/main.rs`)

**Files:**
- Modify: `src/main.rs` (`PomoAnim`, `MusicAnim`, `CalAnim`, `cal_month_mix`, `draw_calendar_month_grid`, `State` fields + `advance`, `0x8001` `ui_animating` → `PACE_MOTION`, `transport_opt` scale param, `music_page`, `lyrics_view`, `pomo_page`, `calendar_page`)

**Interfaces:**
- Consumes: `HoverBox`, `spring_to`, `*_alpha_opt`, `Renderer::{set_clip, reset_clip}`.
- Produces: `PomoAnim`, `MusicAnim`, `CalAnim`, `cal_month_mix`.

- [ ] **Step 1: Add `PomoAnim`, `MusicAnim`, `CalAnim`, and `cal_month_mix`, wire into `State`, `State::advance`, and `0x8001`**
- [ ] **Step 2: Update `transport_opt`, `music_page`, `lyrics_view`, `pomo_page`, and `calendar_page` (including `draw_calendar_month_grid` with dual GDI + GDI+ clipping)**
- [ ] **Step 3: Check `rustfmt` and commit**

```bash
git add src/main.rs
git commit -m "feat(ui): animate Pomodoro controls, Now Playing bar, and Calendar month transitions

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 3: To-do, File Shelf, Quick Access, and Notification Center animations (`src/main.rs`)

**Files:**
- Modify: `src/main.rs` (`TodoAnim`, `ShelfAnim`, `QuickAnim`, `NotifAnim`, `State` fields + `advance`, `todo_page`, `shelf_page`, `quick_page`, `draw_notif_card`, `notif_page`)

**Interfaces:**
- Consumes: `HoverBox`, `spring_to`, `*_alpha_opt`, `Renderer::{set_clip, reset_clip}`.
- Produces: `TodoAnim`, `ShelfAnim`, `QuickAnim`, `NotifAnim`.

- [ ] **Step 1: Add `TodoAnim`, `ShelfAnim`, `QuickAnim`, and `NotifAnim`, wire into `State` and `State::advance`**
- [ ] **Step 2: Update `todo_page`, `shelf_page`, `quick_page`, `draw_notif_card`, and `notif_page`**
- [ ] **Step 3: Check `rustfmt` and commit**

```bash
git add src/main.rs
git commit -m "feat(ui): animate To-do, File Shelf, Quick Access, and Notification Center interactions

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 4: Settings Popup hover & Blur slider animations (`src/settings_win.rs`)

**Files:**
- Modify: `src/settings_win.rs` (`nav_hover: HoverBox`, `switch_hover: HoverBox`, scalar hover springs, `blur_th_t`/`blur_th_v`, `SettingsWindow::advance`, `SettingsWindow::paint`, reset on hide)

**Interfaces:**
- Consumes: `crate::HoverBox`, `crate::spring_to`, `Renderer::round_alpha`.

- [ ] **Step 1: Add group-scoped hover and Blur slider spring state to `SettingsWindow` and advance in `SettingsWindow::advance`**
- [ ] **Step 2: Apply smooth hover/blur animations in `SettingsWindow::paint` and reset cleanly on hide**
- [ ] **Step 3: Check `rustfmt` and commit**

```bash
git add src/settings_win.rs
git commit -m "feat(settings): add smooth hover and Blur slider animations to Settings popup

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 5: Unit tests and documentation updates

**Files:**
- Modify: `src/render.rs` (`mod tests` — `argb_alpha`, `round_alpha`, `ring_alpha`, `polygon_alpha`, `set_clip`/`reset_clip`)
- Modify: `src/main.rs` (`mod tests` — `HoverBox`, `PomoAnim`, `MusicAnim`, `CalAnim`/`cal_month_mix`, `TodoAnim`, `ShelfAnim`, `QuickAnim`, `NotifAnim`, `reduced_motion`, `WM_MOUSELEAVE`)
- Modify: `src/settings_win.rs` (`mod tests` — Settings hover & Blur slider springs)
- Modify: `docs/BEHAVIOR.md`, `CLAUDE.md`, `UNRELEASED.md`

- [ ] **Step 1: Add unit tests across `src/render.rs`, `src/main.rs`, and `src/settings_win.rs` and run `rustfmt` + standalone pure-Rust tests**
- [ ] **Step 2: Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `UNRELEASED.md`**
- [ ] **Step 3: Commit**

```bash
git add src/render.rs src/main.rs src/settings_win.rs docs/BEHAVIOR.md CLAUDE.md
git commit -m "test,docs(ui): add full-app UI animation unit tests and update docs

Co-Authored-By: Antigravity <noreply@google.com>"
```
