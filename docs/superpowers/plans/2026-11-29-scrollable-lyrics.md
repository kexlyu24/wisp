# Scrollable Lyrics & Follow Button Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Allow vertical mouse-wheel scrolling inside Wisp's expanded synced lyrics viewport and show a floating Apple dark-mode **Follow** pill at the bottom-right that smoothly returns to the active sung line (alongside automatic return on seek, track change, collapse, toggle-off, or 6 seconds of scroll idle).

**Architecture:** Keep `State::lyric_scroll` strictly tracking `lyric_target()` so collapsed-notch live lyrics and active-line highlighting stay untouched. Add a dedicated viewport scroll spring (`lyric_view_scroll` / `lyric_view_vel`), manual-scroll target & 6-second deadline (`lyric_manual_target`, `lyric_manual_until`), and a button fade spring (`lyric_follow_t` / `lyric_follow_tv`) to `State`, wired into `advance()`, `WM_MOUSEWHEEL`, `music_hit()`, `music_click()`, and `lyrics_view()` in `src/main.rs`.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`src/main.rs`, `src/render.rs`), `cargo test`.

**Spec:** [docs/superpowers/specs/2026-11-29-scrollable-lyrics-design.md](../specs/2026-11-29-scrollable-lyrics-design.md)

## Global Constraints

- **Windows-only build:** Wisp targets `x86_64-pc-windows-gnu` and does not compile on Linux/macOS; run `cargo build --release`, `cargo test`, and `cargo run --release -- --smoke-test` on Windows (or via GitHub Actions CI) before merging.
- **Visual language:** Apple dark mode (`WHITE`, `SECONDARY`, `TERTIARY`, subtle dark pill fill `rgb(44, 44, 46)` with brighter hover, no card borders, no new accent colors).
- **Drawing:** All text goes through `text_opt` / `cached_text`, never raw GDI into the frame DIB; shared layout constants live near the top of `src/main.rs`.
- **Frame pacing & reduced motion:** Keep pace at least `PACE_AMBIENT` while `lyric_manual_until.is_some()` and `PACE_MOTION` while springs move; snap `lyric_view_scroll` and `lyric_follow_t` immediately when `reduced_motion` is true.
- **Storage hygiene:** After local builds/tests, remove the `target/` build cache (`cargo clean` / `rm -rf target`) to conserve disk space.

## Review Focus

- **Single-line or non-synced lyrics (`lines.len() <= 1` or non-`Synced`):** Vertical wheel over the lyrics area must NOT enter manual mode or show Follow; let the wheel fall through to normal tab switching.
- **High-resolution / touchpad wheel deltas (e.g. ±30 or ±40 instead of ±120):** Scrolling must scale proportionally (`-delta / 120.0 * LYRIC_SCROLL_LINES_PER_NOTCH`), clamp to `0.0 ..= (n - 1) as f64`, and never produce NaN or negative targets.
- **Follow button click overlapping a lyric line:** `music_hit()` must test the Follow pill (`hit = 9`) **before** `lyric_hits` (`9000+i`) so clicking Follow returns to live tracking without seeking playback.
- **Auto-follow expiry while playback is paused:** `ambient` in the `0x8001` tick handler must include `s.lyric_manual_until.is_some()` so the 6-second timeout still expires and glides back even when no audio is playing.
- **Collapsed live-lyrics isolation:** Manual scrolling in the expanded panel must never modify `lyric_scroll` (only `lyric_view_scroll`), so collapsed-notch lyrics continue tracking `lyric_target()`.

---

### Task 1: Manual lyrics scroll state, spring dynamics, and auto-follow lifecycle

**Files:**
- Modify: `src/main.rs:789-800` (layout & scroll constants)
- Modify: `src/main.rs:1005-1015` (`State` fields)
- Modify: `src/main.rs:1308-1318` (`State::new` initialization)
- Modify: `src/main.rs:1550-1620` (helper methods + `fetch_lyrics` resets)
- Modify: `src/main.rs:2484-2505`, `src/main.rs:2785-2807` (`State::advance` springs & expiry)
- Modify: `src/main.rs:8935-8947` (`ambient` frame pacing)
- Modify: `src/main.rs:11328-11338` (`create_test_state` initialization)
- Test: `src/main.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `State::lyric_target(&self) -> f64`, `spring(...) -> bool`, `lyrics::Status::Synced`.
- Produces:
  - Constants: `LYRIC_TOP: f64 = 100.`, `LYRIC_BOTTOM_PAD: f64 = 84.`, `LYRIC_FOLLOW_W: f64 = 64.`, `LYRIC_FOLLOW_H: f64 = 24.`, `LYRIC_FOLLOW_PAD: f64 = 8.`, `LYRIC_SCROLL_STEP: f64 = 1.25`, `LYRIC_MANUAL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(6)`.
  - `State` fields: `lyric_view_scroll: f64`, `lyric_view_vel: f64`, `lyric_manual_until: Option<std::time::Instant>`, `lyric_manual_target: f64`, `lyric_follow_t: f64`, `lyric_follow_tv: f64`.
  - Methods on `State`:
    - `fn lyric_follow_rect(&self) -> (f64, f64, f64, f64)` — returns `(x, y, w, h)` for the bottom-right floating pill inside `LYRIC_TOP .. self.panel_h - LYRIC_BOTTOM_PAD`.
    - `fn reset_lyric_manual(&mut self)` — clears `lyric_manual_until` (spring glides `lyric_view_scroll` back to `lyric_target()`).
    - `fn snap_lyric_scroll(&mut self, pos: f64)` — snaps both `lyric_scroll` and `lyric_view_scroll` (with zero velocities) and clears `lyric_manual_until` on track change / clear.
    - `fn scroll_lyrics_by(&mut self, wheel_delta: f64, now: std::time::Instant) -> bool` — returns `true` if synced lyrics with `len() > 1` consumed the wheel delta; updates `lyric_manual_target` clamped to `0.0 ..= (n - 1) as f64` (initializing from `lyric_view_scroll.max(0.)` when entering manual mode) and sets `lyric_manual_until = Some(now + LYRIC_MANUAL_TIMEOUT)`.

- [ ] **Step 1: Write failing unit tests in `src/main.rs` (`mod tests`)**

Add tests pinning state transitions, clamping, expiry, collapsed-lyrics isolation, and `reduced_motion`:
- `lyric_manual_scroll_clamps_supports_touchpad_deltas_and_isolates_collapsed_scroll`:
  - Given 5 synced lines (`time` 0, 5, 10, 15, 20), `play_pos = 5.0` (`lyric_target() == 1.0`), `expanded = true`, `lyrics_on = true`, `lyrics_t = 1.0`:
  - `scroll_lyrics_by(-60.0, now)` returns `true`, sets `lyric_manual_until.is_some()`, moves `lyric_manual_target` forward by `0.625`, clamps at `4.0` on repeated negative deltas and `0.0` on positive deltas.
  - After `advance(0.016)`, `lyric_view_scroll` moves toward `lyric_manual_target` while `lyric_scroll` continues moving toward `lyric_target()` (`1.0`).
- `lyric_manual_scroll_ignores_single_line_and_non_synced`:
  - `scroll_lyrics_by(-120.0, now)` returns `false` and leaves `lyric_manual_until == None` for `Status::Plain`, `Status::NotFound`, and `Status::Synced` with 1 line.
- `lyric_manual_auto_follows_on_timeout_collapse_toggle_and_reduced_motion`:
  - Setting `lyric_manual_until = Some(Instant::now() - Duration::from_millis(1))` and calling `advance(0.016)` clears `lyric_manual_until` and targets `lyric_target()`.
  - Collapsing (`expanded = false`) or toggling lyrics off (`lyrics_on = false`) clears `lyric_manual_until` in `advance()`.
  - With `reduced_motion = true`, `advance()` snaps `lyric_view_scroll` and `lyric_follow_t` immediately (0.0 or 1.0) with zero velocity.

- [ ] **Step 2: Run unit tests to verify they fail**

Run: `cargo test lyric_manual_ -- --test-threads=1`
Expected: FAIL (new fields/methods not defined yet).

- [ ] **Step 3: Implement state fields, constants, helper methods, `advance()`, and `ambient` pacing in `src/main.rs`**

- Add constants near `NP_LYRICS_H` (`src/main.rs:791`): `LYRIC_TOP`, `LYRIC_BOTTOM_PAD`, `LYRIC_FOLLOW_W`, `LYRIC_FOLLOW_H`, `LYRIC_FOLLOW_PAD`, `LYRIC_SCROLL_STEP`, `LYRIC_MANUAL_TIMEOUT`.
- Add the 6 fields to `State`, `State::new`, and `create_test_state` (`lyric_view_scroll: -1.`, `lyric_view_vel: 0.`, `lyric_manual_until: None`, `lyric_manual_target: 0.`, `lyric_follow_t: 0.`, `lyric_follow_tv: 0.`).
- Implement `lyric_follow_rect`, `reset_lyric_manual`, `snap_lyric_scroll`, and `scroll_lyrics_by`. Replace the three `self.lyric_scroll = -1.; self.lyric_vel = 0.;` resets in `fetch_lyrics()` with `self.snap_lyric_scroll(-1.)`.
- In `State::advance(dt)`:
  - Clear `self.lyric_manual_until` if `!self.expanded || !self.lyrics_on || !matches!(self.lyrics, lyrics::Status::Synced(ref l) if l.len() > 1)` or if `until <= Instant::now()`.
  - Keep `self.lyric_scroll` springing toward `line_target` unchanged.
  - Spring `self.lyric_view_scroll` / `self.lyric_view_vel` toward `if self.lyric_manual_until.is_some() { self.lyric_manual_target } else { line_target }` (snap if `reduced_motion`).
  - Spring `self.lyric_follow_t` / `self.lyric_follow_tv` toward `if self.lyric_manual_until.is_some() && self.lyrics_t > 0.5 { 1. } else { 0. }` (stiffness `22.`, damping `0.86`; snap if `reduced_motion`).
  - Include `view_scroll_animating || follow_animating` in `advance()`'s return value.
- In the `0x8001` handler (`src/main.rs:8938`), add `|| s.lyric_manual_until.is_some()` to `ambient`.

- [ ] **Step 4: Run unit tests to verify they pass**

Run: `cargo test lyric_manual_ -- --test-threads=1`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/main.rs
git commit -m "feat(lyrics): add manual scroll spring state and 6s auto-follow lifecycle

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Wheel routing, Follow pill hit-testing, and `lyrics_view` rendering

**Files:**
- Modify: `src/main.rs:1626-1715` (`music_hit` and `music_click`)
- Modify: `src/main.rs:4912-4916` (`music_page` call to `lyrics_view` using `LYRIC_TOP` / `LYRIC_BOTTOM_PAD`)
- Modify: `src/main.rs:5095-5235` (`lyrics_view` scroll position, readability boost, and floating Follow pill)
- Modify: `src/main.rs:9920-9985` (`WM_MOUSEWHEEL` handler in `procedure`)
- Test: `src/main.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `LYRIC_TOP`, `LYRIC_BOTTOM_PAD`, `State::lyric_follow_rect`, `State::reset_lyric_manual`, `State::scroll_lyrics_by`, `State::lyric_view_scroll`, `State::lyric_follow_t`.
- Produces:
  - `music_hit()` hit code `9` for the Follow pill (checked before `9000+i` lyric line hits, active when `self.lyrics_t == 1. && self.lyric_follow_t > 0.2`).
  - `music_click()` handling `hit == 9` (calls `self.reset_lyric_manual()`) and `hit == 5` / `hit == 8` / `9000..=99999` (clears manual mode on lyrics toggle-off, scrubber seek, or lyric-line seek).

- [ ] **Step 1: Write failing unit tests in `src/main.rs` (`mod tests`)**

Add tests pinning hit-test priority, click behavior, and wheel routing:
- `lyric_follow_button_hit_takes_priority_over_lyric_lines_and_resets_manual_mode`:
  - Populate `lyric_hits` with a line rect overlapping `lyric_follow_rect()`, set `lyrics_t = 1.0`, `lyric_follow_t = 1.0`, `lyric_manual_until = Some(...)`.
  - Assert `music_hit(fx + 10., fy + 10.) == 9` (not `9000`).
  - Call `music_click(fx + 10., 9)` and assert `lyric_manual_until.is_none()`.
  - When `lyric_follow_t == 0.0`, assert `music_hit(fx + 10., fy + 10.) == 9000`.
- `lyric_line_click_clears_manual_mode`:
  - With `lyric_manual_until = Some(...)`, calling `music_click(MEDIA_X + 10., 9002)` seeks and clears `lyric_manual_until`.
- `lyric_wheel_scrolls_inside_viewport_and_switches_tab_in_header`:
  - Using `procedure(hwnd, 0x020A, ...)` on `TAB_MUSIC` with `lyrics_t = 1.0` and synced lines:
    - Wheel inside `LYRIC_TOP .. panel_h - LYRIC_BOTTOM_PAD` enters manual mode and keeps `active_tab == TAB_MUSIC`.
    - Wheel in header (`y < HEADER_H`) switches tab as before.

- [ ] **Step 2: Run unit tests to verify they fail**

Run: `cargo test lyric_ -- --test-threads=1`
Expected: FAIL

- [ ] **Step 3: Implement `WM_MOUSEWHEEL` routing, `music_hit` / `music_click`, and `lyrics_view` rendering**

- In `procedure()` (`0x020A` branch, alongside `TAB_TODO` / `TAB_NOTIF` / `TAB_SHELF` / `TAB_QUICK`):
  - When `msg == 0x020a && s.usable() && s.active_tab == TAB_MUSIC && s.lyrics_t == 1. && (LYRIC_TOP..s.panel_h - LYRIC_BOTTOM_PAD).contains(&y)`:
  - If `s.scroll_lyrics_by(delta, std::time::Instant::now())`, call `InvalidateRect(hwnd, std::ptr::null(), 0); return 0;`.
- In `music_hit()`:
  - Before the `lyric_hits` loop, if `self.lyrics_t == 1. && self.lyric_follow_t > 0.2`, check `let (fx, fy, fw, fh) = self.lyric_follow_rect();` and return `9` if `(fx..fx + fw).contains(&x) && (fy..fy + fh).contains(&y)`.
- In `music_click()`:
  - Handle `9 => self.reset_lyric_manual()`.
  - In `5` (toggle lyrics): if `!self.lyrics_on`, call `self.reset_lyric_manual()`.
  - In `8` (scrubber seek) and `9000..=99999` (lyric line seek): call `self.reset_lyric_manual()`.
- In `lyrics_view()`:
  - Drive viewport offset `off` from `let view_sc = s.lyric_view_scroll;` (keeping `let active_sc = s.lyric_scroll;` for `emphasis`).
  - Raise base line opacity smoothly when browsing manually: `let base_alpha = 0.3 + 0.25 * s.lyric_follow_t;` so `lo = o * (base_alpha + (1. - base_alpha) * emphasis) * edge`.
  - After `SelectClipRgn(dc, null_mut());`, if `s.lyric_follow_t > 0.01`:
    - Draw the floating pill at `s.lyric_follow_rect()` using `pill_opt` (`rgb(58, 58, 62)` when `s.hover == 9`, else `rgb(40, 40, 44)`, opacity `o * s.lyric_follow_t * 0.92`) and centered `"Follow"` text via `text_opt` (font `2`, `WHITE`, opacity `o * s.lyric_follow_t`).

- [ ] **Step 4: Run unit tests to verify they pass**

Run: `cargo test lyric_ -- --test-threads=1`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/main.rs
git commit -m "feat(lyrics): add wheel scrolling and floating Follow pill in lyrics view

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 3: Documentation updates, full verification, and build-cache cleanup

**Files:**
- Modify: `docs/BEHAVIOR.md:50-53`
- Modify: `CLAUDE.md:53`
- Modify: `README.md:20-26` (if lyrics feature bullet mentions scrolling)

**Interfaces:**
- Consumes: Final behavior and symbols from Tasks 1–2.
- Produces: Updated user & agent documentation matching the new behavior; verified build, unit tests, smoke test, and cleaned `target/` cache.

- [ ] **Step 1: Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `README.md`**

- `docs/BEHAVIOR.md` (**Showing lyrics**): document vertical mouse-wheel scrolling in the expanded lyrics viewport, the bottom-right **Follow** pill, and auto-follow on Follow click, lyric seek, track change, collapse/toggle-off, or 6 s idle (with collapsed lyrics unaffected).
- `CLAUDE.md` (**Lyrics & volume**): document `lyric_view_scroll`/`lyric_view_vel`, `lyric_manual_until`/`lyric_manual_target`, `lyric_follow_t`/`lyric_follow_tv`, `music_hit` code `9`, and `PACE_AMBIENT` during `lyric_manual_until.is_some()`.
- `README.md`: mention scrollable synced lyrics briefly in the synced lyrics bullet if concise.

- [ ] **Step 2: Commit docs**

```bash
git add docs/BEHAVIOR.md CLAUDE.md README.md
git commit -m "docs: document scrollable lyrics and Follow button behavior

Co-Authored-By: Antigravity <noreply@google.com>"
```

- [ ] **Step 3: Run full Windows verification suite (or CI) and clean build cache**

On Windows (`stable-x86_64-pc-windows-gnu`):
```bash
cargo build --release
cargo test
cargo run --release -- --smoke-test   # verify smoke-result.txt == PASS
cargo clean                           # remove target/ build cache to save storage
```
Expected: All three commands pass, `smoke-result.txt` reports `PASS`, and `target/` is removed afterward.
