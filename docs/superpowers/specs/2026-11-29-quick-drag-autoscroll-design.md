# Quick Access Drag-and-Drop Auto-Scroll Design

**Date:** 2026-11-29
**Branch:** `feat/quick-drag-autoscroll` (off `dev`)
**Scope:** Focused UX enhancement in `src/main.rs` (+ unit tests and doc updates in `docs/BEHAVIOR.md`, `CLAUDE.md`, `UNRELEASED.md`).

## Intent & Why

When Quick Access holds more than 6 shortcuts (3 rows), dragging a card toward the bottom or top of the grid cannot reach off-screen rows because `quick_scroll` stays frozen during a drag (and wheel scrolling is blocked while dragging). Auto-scrolling the grid when a dragged card approaches or crosses the bottom/top edges lets users reorder shortcuts seamlessly across the entire list.

## Goals, Non-Goals & Anti-Goals

- **Goals:**
  - Automatically scroll Quick Access **down** when actively dragging a shortcut card near or past the bottom edge (`y >= QUICK_DRAG_SCROLL_BOT_Y = 216.`, faster past `QUICK_H = 250.`), and **up** near or past the top edge (`y <= QUICK_DRAG_SCROLL_TOP_Y = 112.`, faster above `QUICK_Y0 = 86.`), while the pointer stays within horizontal grid tolerance (`-24. ..= QUICK_W + 24.`).
  - Use a brief initial dwell (`QUICK_DRAG_SCROLL_DELAY = 0.18` s) before the first row step so brushing the top/bottom row doesn't jerk the grid, then repeat every `0.28` s (inner zone) or `0.17` s (outer fast zone) into the existing `quick_scroll` row spring (`quick_scroll_pos`, snapped on `reduced_motion`).
  - Keep the dragged card visually glued to the pointer as `quick_scroll_pos` changes by recording `start_scroll_y` in `QuickDrag` and adding `scroll_delta_y = quick_scroll_pos * QUICK_ROW_STEP - start_scroll_y`, clamping the lifted card's screen Y cleanly inside the Quick Access grid viewport (`QUICK_Y0 - 8. ..= QUICK_H - QUICK_CARD_H - 2.`) so it never clips off-screen or covers the search bar.
  - Re-evaluate `quick_drag_hover` immediately whenever `quick_scroll` changes (even if the pointer stays still) and accept drops inside the edge auto-scroll overshoot band (`y` in `40. .. QUICK_H + 80.` when `quick_max_scroll > 0`, matching the visible drop-slot placeholder) so releasing right after auto-scrolling lands the card where previewed.
  - Allow vertical mouse-wheel scrolling (`0x020A`) during an active Quick Access drag to step `quick_scroll` and update `quick_drag_hover` live (without switching tabs).
- **Non-Goals:**
  - Replacing discrete row-snapped `quick_scroll: usize` with continuous fractional pixel scrolling.
  - Dragging Quick Access shortcuts out to external apps or into the Shelf.
- **Anti-Goals:**
  - Letting the lifted card drift upward/downward away from the cursor as rows auto-scroll beneath it.
  - Jumping multiple rows in one frame on a large `dt` spike, or auto-scrolling before the 6 px drag threshold is crossed.
  - Breaking existing `quick_drop_target` outside-bounds cancellation semantics.

## Constraints

- **Visual language & pacing (`AGENTS.md`):** Reuses the existing `quick_scroll_pos` spring, `QuickCardMotion` springs, edge fades, and `PACE_MOTION` (already active during `active_drag`). No new colors or card borders.
- **Testability:** Extract pure helpers (`quick_drag_scroll_zone`, `quick_drag_drop_target`) and test dwell/repeat/fast-zone auto-scroll, cursor-glued card Y during scroll, live hover target update, drop overshoot band, reduced motion, and wheel-during-drag via unit tests in `src/main.rs`.

## Approaches Considered

1. **Stepped row auto-scroll into the existing `quick_scroll` spring + cursor-locked `QuickDrag` — Chosen**
   - Keeps row-snapped 2×3 grid alignment, reuses existing spring physics, scrollbar pill, edge fades, and `reduced_motion` snapping cleanly.
2. **Continuous fractional pixel scroll (`f64` scroll target) — Rejected**
   - Would require rewriting `quick_hit`, `quick_drop_target`, wheel snapping, and row-bound clamping, and risks resting half-scrolled between rows.

## Left to the Builder

- Replace `quick_drag` 4-tuple with a named `QuickDrag { idx, sx, sy, start_scroll_y, active }` struct and add `quick_drag_scroll_dir: i8` and `quick_drag_scroll_t: f64` to `State`.
- Run `advance_quick_drag_scroll(dt)` inside `State::advance(dt)` right before `clamp_quick_scroll` / `quick_scroll_pos` spring so scroll, lifted card, and neighbor preview shift in lockstep on the exact same frame.
- Clear auto-scroll state on drop, capture loss (`WM_CAPTURECHANGED`), Escape, collapse, tab leave, or search entry.
