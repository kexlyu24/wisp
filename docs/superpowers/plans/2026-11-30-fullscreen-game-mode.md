# Fullscreen & Game-Aware Mode Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prevent Wisp from ever stealing focus or alt-tabbing fullscreen games like Valorant by adding permanent `WS_EX_NOACTIVATE` + `WM_MOUSEACTIVATE` + `SWP_NOZORDER` protection and 3-state primary-monitor fullscreen detection (`None` = interactive, `Borderless` = visible passive click-through HUD with no `BitBlt`/hover/auto-expand, `Exclusive` = `SW_HIDE` + `PACE_IDLE`).

**Architecture:** Add `GetForegroundWindow` (`user32`) and `SHQueryUserNotificationState` (`shell32`) FFI, share `DwmGetWindowAttribute` for both `DWMWA_CLOAKED` (14) and `DWMWA_EXTENDED_FRAME_BOUNDS` (9), extract pure `FullscreenMode` / `ForegroundInfo` / `classify_fullscreen_mode`, poll `update_fullscreen` every 250 ms in `0x8001` via `detect_fullscreen_mode` + `apply_fullscreen_mode`, add `WS_EX_NOACTIVATE` to `CreateWindowExW`, return `MA_NOACTIVATE` (`3`) on `0x0021`, add `SWP_NOZORDER` to `State::layout()`, and guard `WM_PAINT`, `update_cover`, `update_notices`, `pomo.tick`, `WM_MOUSEMOVE`, OLE drag, and `pace_target`.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`src/main.rs`), `cargo test`.

**Spec:** [docs/superpowers/specs/2026-11-30-fullscreen-game-mode-design.md](../specs/2026-11-30-fullscreen-game-mode-design.md)

## Global Constraints

- **Windows-only build:** Verify `rustfmt --edition 2021 --check src/main.rs` and run pure-Rust unit tests via standalone `rustc --edition 2021 --test` locally; full `cargo test --locked`, `cargo build --release --locked`, and `--smoke-test` run on GitHub Actions Windows CI.
- **Zero interference in smoke mode:** Skip `update_fullscreen` when `self.smoke` is true.
- **Preserve explicit text-input focus:** Do not remove `SetForegroundWindow`/`SetFocus` on explicit text-field clicks in To-do, Calendar, and Quick Access.

## Review Focus

- **`WS_EX_NOACTIVATE` + `WM_MOUSEACTIVATE` (`0x0021` -> `3`):** Confirm clicks on notch controls never activate Wisp while explicit text-field clicks (`1000`, `5000`, `6000`, `6002`, `6010`, `6011`) still focus cleanly.
- **Exclusive vs Borderless vs Maximized classification (`classify_fullscreen_mode`):** Confirm Valorant Exclusive (16:9 & 4:3 stretched `QUNS_RUNNING_D3D_FULL_SCREEN`), DXGI/FSO borderless topmost (`!WS_CAPTION && WS_EX_TOPMOST`), Valorant Windowed Fullscreen (non-topmost borderless), YouTube F11/fullscreen, normal maximized Chrome/VS Code (with normal or auto-hide taskbar), desktop/shell (`Progman`/`WorkerW`/`Shell_TrayWnd`), own windows (`hwnd` / `settings_win`), and secondary-monitor fullscreen all classify accurately.
- **All 3×3 state transitions (`apply_fullscreen_mode`):** Confirm `WS_EX_TRANSPARENT`, `ShowWindow(SW_HIDE / SW_SHOWNOACTIVATE)`, `layout()`, `covered`, active drags/edits/capture, and notification queue/history transition cleanly in every direction (`None ↔ Borderless ↔ Exclusive`).
- **Zero Z-order / paint / BitBlt noise in `Exclusive`:** Confirm `WM_PAINT` validates via `BeginPaint`/`EndPaint` without calling `UpdateLayeredWindow`, `layout()` returns early in `Exclusive` and uses `SWP_NOACTIVATE | SWP_NOZORDER` otherwise, `update_cover` returns early in `Borderless` and `Exclusive`, and `pace_target` drops to `PACE_IDLE` in `Exclusive` (unless `settings_win` is visible).
- **Modal dialog & tray menu guard:** Confirm `update_fullscreen` skips transitions while `modal_dialog_open` or `menu_active` is true.

---

### Task 1: FFI, `FullscreenMode` classifier, `WS_EX_NOACTIVATE`/`WM_MOUSEACTIVATE`/`SWP_NOZORDER`, and fullscreen lifecycle

**Files:**
- Modify: `src/main.rs:180-186`, `src/main.rs:265-275`, `src/main.rs:10995-11050` (FFI `GetForegroundWindow`, `SHQueryUserNotificationState`, shared `dwm_get_window_attribute` + `visible_window_rect`, `FullscreenMode`, `ForegroundInfo`, `classify_fullscreen_mode`, `detect_fullscreen_mode`, `set_click_through`)
- Modify: `src/main.rs:1010-1035`, `src/main.rs:1320-1375`, `src/main.rs:11850-11905` (`State` fields `fullscreen_mode`, `fullscreen_checked`)
- Modify: `src/main.rs:1580-1615`, `src/main.rs:3275-3335`, `src/main.rs:3825-3840`, `src/main.rs:9220-9500`, `src/main.rs:9630-9645`, `src/main.rs:10615-10705`, `src/main.rs:11300-11316` (apply `WS_EX_NOACTIVATE`, `0x0021`, `SWP_NOZORDER`, `update_fullscreen`, `apply_fullscreen_mode`, `collapse_for_fullscreen`, and guards)

**Interfaces:**
- Produces:
  - `enum FullscreenMode { None, Borderless, Exclusive }`
  - `struct ForegroundInfo { ... }`
  - `fn classify_fullscreen_mode(info: &ForegroundInfo) -> FullscreenMode`
  - `State::apply_fullscreen_mode(&mut self, hwnd: Hwnd, next: FullscreenMode)`
  - `State::update_fullscreen(&mut self, hwnd: Hwnd, now: std::time::Instant)`

- [ ] **Step 1: Add Win32 FFI, `FullscreenMode`, `classify_fullscreen_mode`, `detect_fullscreen_mode`, and `State` lifecycle methods**
- [ ] **Step 2: Wire `WS_EX_NOACTIVATE`, `WM_MOUSEACTIVATE` (`0x0021` -> `3`), `SWP_NOZORDER` in `layout()`, and `0x8001`/`WM_PAINT`/`update_cover`/`update_notices`/`pomo`/`WM_MOUSEMOVE` guards**
- [ ] **Step 3: Commit**

```bash
git add src/main.rs
git commit -m "fix(window): prevent focus theft and add exclusive/borderless fullscreen game mode

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Unit tests and documentation updates

**Files:**
- Modify: `src/main.rs` (`mod tests` — add `fullscreen_mode_classifies_exclusive_borderless_maximized_and_secondary_monitors` and `mouse_activate_never_steals_focus_and_fullscreen_mode_transitions_cleanly`)
- Modify: `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`, `UNRELEASED.md`

**Interfaces:**
- Consumes: `FullscreenMode`, `ForegroundInfo`, `classify_fullscreen_mode`, `State::apply_fullscreen_mode`, `procedure(hwnd, 0x0021, ...)`.
- Produces: Comprehensive unit tests and updated behavior/architecture documentation.

- [ ] **Step 1: Add unit tests for `classify_fullscreen_mode`, `WM_MOUSEACTIVATE` (`0x0021` -> `3`), and `apply_fullscreen_mode` (`None ↔ Borderless ↔ Exclusive`, verifying `WS_EX_TRANSPARENT` toggle, collapse/capture cleanup, and notification history preservation)**
- [ ] **Step 2: Update `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`, and `UNRELEASED.md`**
- [ ] **Step 3: Commit**

```bash
git add src/main.rs docs/BEHAVIOR.md CLAUDE.md README.md
git commit -m "test,docs(window): add fullscreen/no-activate tests and document game-aware mode

Co-Authored-By: Antigravity <noreply@google.com>"
```
