# Quick Access "+ Add" Composer Animation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Animate entering and exiting Quick Access's *Add Shortcut* composer (`quick_add_mode`) with a spring-driven non-overlapping fade + subtle vertical slide and smooth `+ Add` ↔ `Cancel` button color/label transition.

**Architecture:** Add `quick_add_t: f64` and `quick_add_tv: f64` to `State`, driven in `State::advance()` with the same spring parameters as Calendar's `compose_t` (`22.`, `0.86`) and snapped on `reduced_motion` or tab-leave/collapse. Add a pure helper `quick_add_mix(t: f64) -> (f64, f64, f64, f64)` returning `(grid_o, grid_dy, form_o, form_dy)` so `quick_page()` renders the outgoing and incoming layers cleanly within the safe content band (`y = 86..236`, never overlapping the search bar at `y = 44..74`) without double-exposure.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`src/main.rs`), `cargo test`.

**Spec:** [docs/superpowers/specs/2026-11-29-quick-add-animation-design.md](../specs/2026-11-29-quick-add-animation-design.md)

## Global Constraints

- **Windows-only build:** Verify via Windows/GitHub Actions CI (`cargo test --locked`, `cargo build --release --locked`, `--smoke-test`, `wisp-exe` artifact).
- **Visual language & drawing:** Use existing Apple dark-mode colors (`BLUE`, `WHITE`, `SECONDARY`, `TERTIARY`, `rgb(28..58)` neutrals), `blend_color`, `round_opt`, `pill_opt`, `text_opt`, and `input_text`.
- **Frame pacing & reduced motion:** Include `quick_add_animating` in `State::advance()` return value; snap immediately when `reduced_motion` is true.

## Review Focus

- **No double-exposure:** `quick_add_mix(t)` must fade the grid out (`0.0..0.38`) and fade the composer in (`0.32..1.0`) so both layers are never simultaneously prominent (at `t = 0.35`, both opacities stay low).
- **Safe vertical bounds without GDI+ clipping bleed:** Grid drifts down by `<= 10.0 * t` (at max visible `t = 0.38`, `<= 3.8 px`, staying inside `QUICK_H = 252`), and the composer slides upward from `+12.0 * (1.0 - t)` down to `0.0` (starting at `y >= 94`, always clear of the search bar ending at `y = 74`).
- **Scrollbar & empty-state fade with grid:** Both the `"No matching app found"` empty state and the right-edge scrollbar pill must use `grid_o` and `grid_dy` so nothing lingers during the transition.
- **Tab switch / notch collapse cleanup:** When `!self.expanded || self.active_tab != TAB_QUICK`, `quick_add_mode` becomes `false` AND `quick_add_t` / `quick_add_tv` snap to `0.0` so reopening Quick Access never replays a stale close transition.
- **Mid-transition button label & input responsiveness:** `+ Add` ↔ `Cancel` pill background blends smoothly via `blend_color`, label fades cleanly around `t = 0.5` without overlapping text, and `quick_hit()` remains driven immediately by `quick_add_mode`.

---

### Task 1: Spring state, mix helper, and `State::advance()` lifecycle

**Files:**
- Modify: `src/main.rs:980-990` (`State` fields `quick_add_t`, `quick_add_tv`)
- Modify: `src/main.rs:1285-1295` (`State::new` initialization)
- Modify: `src/main.rs:2659-2666`, `src/main.rs:2885-2935` (`State::advance` reset, spring, and return value)
- Modify: `src/main.rs:11488-11498` (`create_test_state` initialization)
- Test: `src/main.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `spring(...) -> bool`, `State::quick_add_mode`, `State::reduced_motion`.
- Produces:
  - `fn quick_add_mix(t: f64) -> (f64, f64, f64, f64)` — returns `(grid_opacity, grid_dy, form_opacity, form_dy)` for `t` clamped to `0.0..=1.0`.
  - `State` fields: `quick_add_t: f64`, `quick_add_tv: f64`.

- [ ] **Step 1: Add unit tests in `src/main.rs` (`mod tests`)**

Add `quick_add_spring_animates_snaps_on_reduced_motion_and_resets_on_leave`:
- Verify `quick_add_mix(0.0) == (1.0, 0.0, 0.0, 12.0)` and `quick_add_mix(1.0) == (0.0, 10.0, 1.0, 0.0)`.
- Verify at `t = 0.35`, both `grid_o < 0.2` and `form_o < 0.1` (no double-exposure).
- With `expanded = true`, `active_tab = TAB_QUICK`, `quick_add_mode = true`, `advance(0.016)` returns `true` and moves `quick_add_t` into `(0.0, 1.0)`.
- With `reduced_motion = true`, `advance(0.016)` snaps `quick_add_t == 1.0`, `quick_add_tv == 0.0`.
- Switching away (`active_tab = TAB_MUSIC`) or collapsing (`expanded = false`) clears `quick_add_mode` and snaps `quick_add_t == 0.0`, `quick_add_tv == 0.0`.

- [ ] **Step 2: Implement `quick_add_mix`, `State` fields, and `State::advance()` updates**

- Add `quick_add_t: 0.` and `quick_add_tv: 0.` to `State`, `State::new`, and `create_test_state`.
- In `State::advance()`:
  - Inside `if self.active_tab != TAB_QUICK || !self.expanded`, snap `self.quick_add_t = 0.; self.quick_add_tv = 0.;` right alongside `self.quick_add_mode = false;`.
  - Spring `self.quick_add_t` / `self.quick_add_tv` toward `if self.quick_add_mode { 1. } else { 0. }` (`22.`, `0.86`; snap if `self.reduced_motion`), and OR `quick_add_animating` into `advance()`'s return value.

- [ ] **Step 3: Commit**

```bash
git add src/main.rs
git commit -m "feat(quick-access): add quick_add_t spring and transition mix helper

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Animate `quick_page()` button, composer card, and grid + update docs

**Files:**
- Modify: `src/main.rs:7030-7447` (`quick_page` button color/label fade, animated composer card, animated grid & scrollbar)
- Modify: `docs/BEHAVIOR.md`, `CLAUDE.md`

**Interfaces:**
- Consumes: `State::quick_add_t`, `quick_add_mix(t)`, `blend_color(...)`.
- Produces: Spring-animated Quick Access `+ Add` ↔ `Cancel` pill and grid ↔ *Add Shortcut* card transition in `quick_page()`.

- [ ] **Step 1: Update `quick_page()` in `src/main.rs`**

- Compute `let add_t = s.quick_add_t.clamp(0., 1.);` and `let (grid_o, grid_dy, form_o, form_dy) = quick_add_mix(add_t);`.
- **Button (`+ Add` / `Cancel`):**
  - Blend `add_bg = blend_color(blue_color, grey_color, add_t)` where `blue_color` respects `add_hover` (`rgb(20, 100, 220)` vs `rgb(10, 132, 255)`) and `grey_color` respects `add_hover` (`rgb(54, 54, 58)` vs `rgb(40, 40, 43)`).
  - Swap label cleanly at midpoint `add_t >= 0.5` with opacity `o * ((add_t - 0.5).abs() * 2.).clamp(0., 1.)`.
- **Grid layer (`if grid_o > 0.005`):**
  - Draw empty-state card OR app grid cards + drop placeholder + scrollbar pill using `let go = o * grid_o;` and vertical offset `+ grid_dy` on all `y` positions. (Do NOT `return` early so both branches stay cleanly separated when `form_o > 0.005`.)
- **Composer layer (`if form_o > 0.005`):**
  - Draw the *Add Shortcut* rounded card, title, Name field, Command field, Cancel button, and Save button using `let fo = o * form_o;` and vertical offset `+ form_dy` on all `y` positions.

- [ ] **Step 2: Update `CLAUDE.md` and `docs/BEHAVIOR.md`**

- `CLAUDE.md` (**Quick Access**): mention `quick_add_t`/`quick_add_tv` (spring-animated `+ Add` composer fade + vertical slide, snapped on `reduced_motion` or leaving Quick Access).
- `docs/BEHAVIOR.md` (**Quick Access** section, if present): mention smooth animation when opening/closing the `+ Add` shortcut form.

- [ ] **Step 3: Commit**

```bash
git add src/main.rs docs/BEHAVIOR.md CLAUDE.md
git commit -m "feat(quick-access): animate Add Shortcut composer transition and button

Co-Authored-By: Antigravity <noreply@google.com>"
```
