# Fullscreen & Game-Aware Mode Design (Prevent Game Alt-Tab)

**Date:** 2026-11-30
**Branch:** `fix/fullscreen-game-mode` (off `dev`)
**Scope:** Focused Win32 window-activation & fullscreen-awareness fix in `src/main.rs` (+ unit tests and doc updates in `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`, `UNRELEASED.md`).

## Intent & Why

Users playing fullscreen games like Valorant report Wisp occasionally alt-tabbing / kicking the game out of focus, forcing them to close and reopen Wisp. Three root causes combine in `src/main.rs`:
1. The notch window is created without `WS_EX_NOACTIVATE` and does not handle `WM_MOUSEACTIVATE` (`0x0021`), so any click reaching Wisp activates Wisp and steals focus from the foreground app/game.
2. `State::layout()` calls `SetWindowPos(hwnd, HWND_TOPMOST, ..., SWP_NOACTIVATE)` without `SWP_NOZORDER` on every animated resize (lyrics width, notifications, minimal mode), repeatedly re-asserting topmost Z-order over DirectX fullscreen swapchains.
3. Wisp has no fullscreen/game awareness: it stays visible and interactive during exclusive fullscreen games, and `update_cover()` runs screen `BitBlt` captures 4×/sec against the game surface.

## Goals, Non-Goals & Anti-Goals

- **Goals:**
  - **Permanent focus protection (all modes):** Create the notch window with `WS_EX_NOACTIVATE` (`0x0800_0000`), return `MA_NOACTIVATE` (`3`) for `WM_MOUSEACTIVATE` (`0x0021`), and add `SWP_NOZORDER` (`0x0004`) to `State::layout()`. Explicit `SetForegroundWindow`/`SetFocus` on text-input clicks (To-do, Calendar, Quick Access) remains intact.
  - **Three-state primary-monitor fullscreen detection (`FullscreenMode`):** Polled every ~250 ms using `SHQueryUserNotificationState` (`shell32.dll`), `GetForegroundWindow`, `DWMWA_EXTENDED_FRAME_BOUNDS` (falling back to `GetWindowRect`), and window styles (`WS_CAPTION`, `WS_EX_TOPMOST`), ignoring desktop/shell windows (`Progman`, `WorkerW`, `Shell_TrayWnd`, `Shell_SecondaryTrayWnd`), minimized/hidden/cloaked windows, Wisp's own windows, normal maximized windows (including with auto-hide taskbar), and fullscreen apps on secondary monitors:
    - **`FullscreenMode::Exclusive`** (`QUNS_RUNNING_D3D_FULL_SCREEN == 3` with foreground center on primary monitor—including 4:3 stretched resolutions—or borderless `!WS_CAPTION && WS_EX_TOPMOST` covering primary monitor for DXGI/FSO fullscreen): hide Wisp completely (`ShowWindow(SW_HIDE)`), suppress `paint`/`layout`/`update_cover`/`update_backdrop`/notification popups/Pomodoro auto-expand (still logging notifications to Notification Center history), and drop to `PACE_IDLE`. Restore cleanly with `layout` + `ShowWindow(SW_SHOWNOACTIVATE)` on exit/Alt+Tab.
    - **`FullscreenMode::Borderless`** (windowed/borderless fullscreen covering primary monitor with `!WS_CAPTION` or `QUNS_BUSY`/`QUNS_PRESENTATION_MODE`, non-topmost—e.g., Valorant *Windowed Fullscreen* or fullscreen browser video): **Mode 1** — keep Wisp visible as a passive collapsed HUD (clock, Now Playing, lyrics, toast pills), collapse if expanded, set `WS_EX_TRANSPARENT` (`0x20`) click-through so mouse flicks/clicks pass straight to the game, pause `update_cover` (`BitBlt`) and clear `covered` (so minimal-mode sliver doesn't hide the HUD), and block hover/Pomodoro auto-expand. Remove `WS_EX_TRANSPARENT` immediately when returning to `None` (Alt+Tab / Win key).
    - **`FullscreenMode::None`** (normal desktop & maximized windows): normal interactive notch (still protected by `WS_EX_NOACTIVATE` + `MA_NOACTIVATE` + `SWP_NOZORDER`).
- **Non-Goals:**
  - Adding a new Settings UI toggle (behavior is automatic and always-on).
  - Process-name blocklists or anti-cheat-invasive DXGI hooks.
- **Anti-Goals:**
  - Falsely hiding or making Wisp click-through for normal maximized desktop apps (Chrome, VS Code, Discord, Explorer).
  - Hiding Wisp on Monitor 1 when a fullscreen game runs on Monitor 2.
  - Breaking typing focus when explicitly clicking To-do, Calendar, or Quick Access text inputs in `FullscreenMode::None`.

## Constraints

- **Windows-only Win32 FFI (`AGENTS.md`):** Use only documented Win32 APIs (`SHQueryUserNotificationState` from already-linked `shell32`, `GetForegroundWindow` from `user32`, `DwmGetWindowAttribute` already dynamically loaded from `dwmapi.dll`). Zero new crates.
- **Testability:** Extract pure `classify_fullscreen_mode(&ForegroundInfo) -> FullscreenMode` and unit-test every case (normal window, maximized window, auto-hide-taskbar maximized window, Valorant exclusive 16:9 & 4:3 stretched, DXGI FSO topmost fullscreen, Valorant windowed fullscreen, secondary-monitor fullscreen, desktop/shell/own windows) plus `WM_MOUSEACTIVATE` returning `3` (`MA_NOACTIVATE`) via `procedure(hwnd, 0x0021, ...)`.
- **Smoke test safety:** Skip fullscreen polling while `self.smoke` is true so headless CI runners never hide the smoke-test window.

## Approaches Considered

1. **Mode 1 — Exclusive Fullscreen Auto-Hide + Borderless Click-Through HUD + Permanent `WS_EX_NOACTIVATE`/`SWP_NOZORDER` — Chosen**
   - Matches user intent: Valorant *Fullscreen* hides Wisp completely; Valorant *Windowed Fullscreen* keeps Wisp visible as a zero-interference click-through HUD; Alt+Tab restores full interactivity instantly; zero `BitBlt` or Z-order pokes during gameplay.
2. **Mode 2 — Borderless Clickable (Hover-Disabled, Non-Transparent) — Rejected**
   - Still intercepts accidental clicks near top-center during buy menu / gameplay; user chose Mode 1.
3. **Hide in All Fullscreen Modes (including Borderless) — Rejected**
   - User explicitly wants Wisp visible during Windowed Fullscreen.

## Left to the Builder

- Pure `FullscreenMode` enum, `ForegroundInfo` struct, `classify_fullscreen_mode`, Win32 `detect_fullscreen_mode` + `apply_fullscreen_mode` + `update_fullscreen` (polled every 250 ms in `0x8001`), `WS_EX_NOACTIVATE` + `WM_MOUSEACTIVATE` (`0x0021` -> `3`), `SWP_NOZORDER` in `layout()`, and unit tests.
