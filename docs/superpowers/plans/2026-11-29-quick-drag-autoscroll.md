# Quick Access Drag-and-Drop Auto-Scroll Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Automatically scroll Quick Access up/down while dragging a shortcut card near or past the top/bottom grid edges, keeping the dragged card glued to the cursor, updating the drop preview live, and allowing mouse-wheel scrolling during a drag.

**Architecture:** Replace the `quick_drag` tuple with `QuickDrag { idx, sx, sy, start_scroll_y, active }`, add pure helpers `quick_drag_scroll_zone(x, y)` and `quick_drag_drop_target(x, y, start_idx, count)`, run `State::advance_quick_drag_scroll(dt)` inside `State::advance(dt)` immediately before `clamp_quick_scroll` and the `quick_scroll_pos` spring, compensate `scroll_delta_y` (with viewport screen-Y clamping) in `advance_quick_motion`, and allow vertical wheel steps on `TAB_QUICK` during a drag without switching tabs.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`src/main.rs`), `cargo test`.

**Spec:** [docs/superpowers/specs/2026-11-29-quick-drag-autoscroll-design.md](../specs/2026-11-29-quick-drag-autoscroll-design.md)

## Global Constraints

- **Windows-only build:** Verify formatting locally (`rustfmt --edition 2021 --check`) and pure-Rust helper logic via standalone `rustc --edition 2021 --test`; full `cargo test --locked`, `cargo build --release --locked`, and `--smoke-test` run on GitHub Actions Windows CI.
- **Existing tests stay green:** Preserve `quick_drop_target`'s exact bounds contract for `quick_drop_target_picks_nearest_slot_inside_grid_and_none_outside`; update `quick_drag_spring_animates_and_respects_reduced_motion` for the `QuickDrag` struct.
- **No multi-row jump per tick:** One `advance_quick_drag_scroll(dt)` call steps at most 1 row so a frame hitch never skips across multiple rows.

## Review Focus

- **Dragged card screen-Y tracking during scroll (`advance_quick_motion`):** Verify `cy = gy - quick_scroll_pos * QUICK_ROW_STEP` stays pinned to the cursor (clamped inside `QUICK_Y0 - 8. ..= QUICK_H - QUICK_CARD_H - 2.`) when `quick_scroll` changes by +1/+2/-1 rows, both animated and with `reduced_motion = true`.
- **Drop-preview consistency at edge overshoot (`quick_drag_drop_target`):** Verify `WM_MOUSEMOVE`, `advance_quick_drag_scroll`, wheel-during-drag, and `WM_LBUTTONUP` ALL use `quick_drag_drop_target` so the card ALWAYS lands in the exact slot whose placeholder was drawn (and returns `None` when dragged far horizontally or past overshoot margin, cancelling the drop).
- **Pre-threshold & non-scrollable safety:** Verify `active == false` (< 6 px press), filtered lists (`!quick_input.trim().is_empty()`), `quick_add_mode`, and lists with `<= 6` items (`max_scroll == 0`) NEVER auto-scroll or mutate `quick_scroll`.
- **Timer reset on neutral zone, boundary, cancel, or drop:** Verify `quick_drag_scroll_dir` and `quick_drag_scroll_t` reset cleanly when leaving edge zones, hitting `0` or `max_scroll`, releasing mouse, `WM_CAPTURECHANGED`, `Esc`, tab change, or collapse.
- **Wheel during drag (`0x020A`):** Verify vertical wheel scrolls `quick_scroll` and updates `quick_drag_hover` during a Quick Access drag while horizontal wheel or non-scrollable grids still consume the wheel event without switching notch tabs.

---

### Task 1: `QuickDrag` struct, edge auto-scroll & drop-target helpers, cursor-locked motion, and `advance` integration

**Files:**
- Modify: `src/main.rs:864-925` (add `QuickDrag`, auto-scroll constants, `quick_drag_scroll_zone`, `quick_drag_drop_target`)
- Modify: `src/main.rs:975-990`, `src/main.rs:1280-1295`, `src/main.rs:11700-11720` (`State` fields `quick_drag: Option<QuickDrag>`, `quick_drag_scroll_dir: i8`, `quick_drag_scroll_t: f64`)
- Modify: `src/main.rs:2938-3115` (`advance_quick_drag_scroll` before `clamp_quick_scroll`/`quick_scroll_pos`, cursor-locked `advance_quick_motion`)
- Modify: `src/main.rs:7250-7265`, `src/main.rs:9315-9330`, `src/main.rs:9455-9472`, `src/main.rs:9704-9720`, `src/main.rs:9882-9920`, `src/main.rs:10514-10525`, `src/main.rs:10670-10684` (update `QuickDrag` pattern matches, use `quick_drag_drop_target`, clear auto-scroll state on drop/cancel/Esc)

**Interfaces:**
- Produces:
  - `struct QuickDrag { idx: usize, sx: f64, sy: f64, start_scroll_y: f64, active: bool }`
  - Constants: `QUICK_DRAG_SCROLL_TOP_Y: f64 = 112.`, `QUICK_DRAG_SCROLL_BOT_Y: f64 = 216.`, `QUICK_DRAG_SCROLL_DELAY: f64 = 0.18`, `QUICK_DRAG_SCROLL_SLOW: f64 = 0.28`, `QUICK_DRAG_SCROLL_FAST: f64 = 0.17`.
  - `fn quick_drag_scroll_zone(x: f64, y: f64) -> Option<(i8, f64)>` — returns `Some((-1, interval))` for top zone, `Some((1, interval))` for bottom zone, `None` in middle or outside horizontal tolerance `(-24. ..= QUICK_W + 24.)`.
  - `fn quick_drag_drop_target(x: f64, y: f64, start_idx: usize, count: usize) -> Option<usize>` — delegates to `quick_drop_target` inside the grid, and when `quick_max_scroll(count) > 0` and `(16. ..QUICK_W - 16.).contains(&x)`, clamps `y` inside the top (`40. ..QUICK_Y0`) and bottom (`234. ..QUICK_H + 80.`) overshoot bands to `[QUICK_Y0, QUICK_H - 1.]` (bounded by the visible rows' `max_y`).
  - `State::advance_quick_drag_scroll(&mut self, dt: f64) -> bool`.

- [ ] **Step 1: Implement `QuickDrag`, constants, `quick_drag_scroll_zone`, `quick_drag_drop_target`, `advance_quick_drag_scroll`, and cursor-locked `advance_quick_motion` in `src/main.rs`**
- [ ] **Step 2: Update all `quick_drag` call sites (`quick_page`, `0x8001`, `0x200`, `0x201`, `0x202`, `0x215`, `Esc`) and `create_test_state` / `quick_drag_spring_animates_and_respects_reduced_motion`**
- [ ] **Step 3: Commit**

```bash
git add src/main.rs
git commit -m "feat(quick-access): auto-scroll grid on edge drag and keep lifted card glued to cursor

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Wheel-during-drag, unit tests, and documentation updates

**Files:**
- Modify: `src/main.rs:10360-10390` (allow vertical `0x020A` wheel scroll during Quick Access drag + recompute `quick_drag_hover` while still blocking tab switch)
- Modify: `src/main.rs` (`mod tests` — add `quick_drag_autoscroll_steps_glues_card_and_updates_hover` and `quick_drag_drop_target_clamps_edge_overshoot_for_scrollable_grid`)
- Modify: `docs/BEHAVIOR.md`, `CLAUDE.md`, `UNRELEASED.md`

**Interfaces:**
- Consumes: `QuickDrag`, `quick_drag_scroll_zone`, `quick_drag_drop_target`, `State::advance_quick_drag_scroll`.
- Produces: Wheel-during-drag handling, comprehensive unit tests, and up-to-date docs.

- [ ] **Step 1: Enable vertical mouse-wheel scrolling during Quick Access drag (`src/main.rs:10363-10384`)**
- [ ] **Step 2: Add unit tests in `src/main.rs` covering:**
  - `quick_drag_scroll_zone` (top fast/slow, neutral middle, bottom slow/fast, far-left/far-right horizontal cancel -> `None`).
  - `quick_drag_drop_target` (clamping in bottom/top edge overshoot bands when `max_scroll > 0`, returning `None` outside horizontal bounds or past overshoot limit, and preserving `None` for non-scrollable grids).
  - `advance(dt)` auto-scrolling down after dwell (`0.18` s) and repeating (`0.28` s / `0.17` s), clamping at `max_scroll`, scrolling back up near top edge, resetting on neutral zone, keeping dragged card's screen Y (`quick_motion[from].y - quick_scroll_pos * QUICK_ROW_STEP`) locked to cursor & clamped inside viewport, updating `quick_drag_hover` live without mouse movement, and never auto-scrolling when `active == false`.
- [ ] **Step 3: Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `UNRELEASED.md`**
- [ ] **Step 4: Commit**

```bash
git add src/main.rs docs/BEHAVIOR.md CLAUDE.md
git commit -m "feat(quick-access): support wheel during drag, add auto-scroll tests, and update docs

Co-Authored-By: Antigravity <noreply@google.com>"
```
