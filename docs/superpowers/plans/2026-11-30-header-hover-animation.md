# Smooth Header Hover Animation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a spring-driven gliding translucent hover pill (`x`, `w`, `alpha`) and per-item hover reactions (smooth brightening + subtle `~1.5 pt` vertical micro-lift) across all expanded notch header controls (7 tabs, `Clear`/`Clear Done`, and `Gear`), composited cleanly over every background theme (OLED, Frost, Aura, Slate, Custom Image).

**Architecture:** Add `argb_alpha` + `Renderer::round_alpha` in `src/render.rs` (GDI+ SourceOver fill with destination alpha forced opaque `0xff` inside the touched bounding box), add `pill_alpha_opt`, `header_hover_slot`, `State::header_target_rect`, and `State::advance_header_hover` in `src/main.rs`, drive hover motion via `State::advance` and `PACE_MOTION`, update header rendering in `paint`, and add unit tests + docs.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`src/render.rs`, `src/main.rs`), `cargo test`.

**Spec:** [docs/superpowers/specs/2026-11-30-header-hover-animation-design.md](../specs/2026-11-30-header-hover-animation-design.md)

## Global Constraints

- **Windows-only build:** Verify `rustfmt --edition 2021 --check src/render.rs src/main.rs` and run pure-Rust unit tests via standalone `rustc --edition 2021 --test` locally; full `cargo test --locked`, `cargo build --release --locked`, and `--smoke-test` run on GitHub Actions Windows CI.
- **Zero per-frame allocations & intact alpha:** `Renderer::round_alpha` reuses `self.brush`/`self.path` and guarantees `0xff` top byte in the touched box so `UpdateLayeredWindow` never sees alpha holes.
- **Apple dark-mode visual language (`AGENTS.md`):** Use neutral translucent `WHITE` (`0.12` max alpha) for the hover pill and `SECONDARY` ↔ `WHITE` blends for icons/labels; no new accent colors or borders.

## Review Focus

- **True alpha compositing (`Renderer::round_alpha`):** Confirm `argb_alpha` packs `COLORREF` (`0x00BBGGRR`) + clamped alpha into GDI+ `ARGB` (`0xAARRGGBB`) properly, clamps the bounding box safely inside `(0..self.target_w, 0..self.target_h)` without underflow/overflow on negative or out-of-bounds coordinates, and keeps `px >> 24 == 0xff`.
- **Gliding pill lifecycle (`advance_header_hover`):** Confirm fresh entry (`header_hover_a < 0.02`) snaps `(x, w)` with zero velocity before fading in, moving between any pair of header targets (including variable-width `TAB_SHELF`, conditional `Clear`, and right-aligned `TAB_NOTIF`/`HEADER_SETTINGS`) springs smoothly, leaving fades `alpha` in place while still anchoring to `header_hover_last` if valid, and full collapse (`!expanded && progress < 0.01`) resets hover state cleanly.
- **Drawing order & icon reactions (`paint`):** Confirm the gliding hover pill draws BEFORE the active tab capsule and Gear's open-state capsule, hovered icons lift smoothly with attached indicators (Pomodoro dot, Shelf count badge, Notification bell hop + unread dot), `Clear` text brightens smoothly without jitter, and `reduced_motion` snaps immediately.
- **Frame pacing (`0x8001`):** Confirm `s.header_hover_moving` keeps `pace_target = PACE_MOTION` while hover springs move and settles back to `PACE_AMBIENT`/`PACE_IDLE` once complete.

---

### Task 1: Add `Renderer::round_alpha`, header hover springs, and animated header rendering

**Files:**
- Modify: `src/render.rs` (add `argb_alpha` and `Renderer::round_alpha`)
- Modify: `src/main.rs` (`State` fields, `State::new`, `create_test_state`, `header_hover_slot`, `State::header_target_rect`, `State::advance_header_hover`, `State::advance`, `pill_alpha_opt`, `paint` header section, `0x8001` `motion` flag)

**Interfaces:**
- Produces:
  - `fn argb_alpha(color: u32, alpha: f64) -> u32` (`src/render.rs`)
  - `Renderer::round_alpha(&self, x: f64, y: f64, w: f64, h: f64, r: f64, color: u32, alpha: f64)` (`src/render.rs`)
  - `fn header_hover_slot(hit: i32) -> Option<usize>` (`src/main.rs`)
  - `State::header_target_rect(&self, hit: i32) -> Option<(f64, f64)>` (`src/main.rs`)
  - `State::advance_header_hover(&mut self, dt: f64) -> bool` (`src/main.rs`)

- [ ] **Step 1: Add `argb_alpha` and `Renderer::round_alpha` in `src/render.rs`**
- [ ] **Step 2: Add header hover state, `header_hover_slot`, `header_target_rect`, `advance_header_hover`, `pill_alpha_opt`, `paint` rendering, and `PACE_MOTION` wiring in `src/main.rs`**
- [ ] **Step 3: Check `rustfmt` and commit**

```bash
git add src/render.rs src/main.rs
git commit -m "feat(header): add gliding alpha hover pill and spring icon reactions

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Unit tests and documentation updates

**Files:**
- Modify: `src/render.rs` (`mod tests` — test `argb_alpha` and `Renderer::round_alpha` alpha-blending + opaque destination alpha)
- Modify: `src/main.rs` (`mod tests` — test `header_hover_slot`, fresh entry snap, cross-button glide & width morph, fade-out anchoring, collapse reset, `Clear` disappearance, and `reduced_motion` snap)
- Modify: `docs/BEHAVIOR.md`, `CLAUDE.md`, `UNRELEASED.md`

**Interfaces:**
- Consumes: `argb_alpha`, `Renderer::round_alpha`, `header_hover_slot`, `State::header_target_rect`, `State::advance_header_hover`.
- Produces: Unit tests and updated behavior/architecture documentation.

- [ ] **Step 1: Add unit tests in `src/render.rs` and `src/main.rs` and verify pure-Rust tests + `rustfmt`**
- [ ] **Step 2: Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `UNRELEASED.md`**
- [ ] **Step 3: Commit**

```bash
git add src/render.rs src/main.rs docs/BEHAVIOR.md CLAUDE.md
git commit -m "test,docs(header): add header hover animation tests and update docs

Co-Authored-By: Antigravity <noreply@google.com>"
```
