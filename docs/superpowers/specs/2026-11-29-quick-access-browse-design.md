# Quick Access "Browse…" Button Design

**Date:** 2026-11-29
**Branch:** `feat/quick-access-browse` (off `dev`)
**Scope:** Small, focused feature addition in `src/main.rs` (+ unit tests and doc updates in `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`).

## Intent & Why

Adding a custom shortcut in Quick Access currently requires typing or pasting the command/path manually into the **Command / Path** field (which is also capped at 80 characters, too short for many Windows install paths). Adding a native **Browse…** button lets users pick any app, shortcut, script, or file directly via Windows' file picker and auto-fills the shortcut name when empty.

## Goals, Non-Goals & Anti-Goals

- **Goals:**
  - Place a neutral Apple dark-mode **`Browse…`** pill at the bottom-left of the *Add Shortcut* card (Option B: `x = 36`, aligned with `Cancel` and `Save`, keeping **Name** and **Command / Path** full-width).
  - Open Win32 `GetOpenFileNameW` (`open_quick_browse_dialog`) with filter `"Apps & Shortcuts (*.exe;*.lnk;*.bat;*.cmd;*.msc)"` and `"All Files (*.*)"`, setting `OFN_NODEREFERENCELINKS` (`0x00100000`) so `.lnk` shortcuts keep their full shortcut target/arguments and icon.
  - Raise the **Command / Path** editor limit (`input_editors[3]`) from `80` to **`512`** characters so long Windows paths are never truncated (keep Name and Search at `80`).
  - Auto-fill **Name** from the chosen file's stem (e.g., `Discord.lnk` → `Discord`) when **Name** is currently empty, leaving an already-typed Name untouched.
  - Guard `WM_KILLFOCUS` (`0x0008`) and hover-collapse with `modal_dialog_open` so opening the Windows file picker never closes `quick_add_mode` or collapses the notch, and guard against re-entrant dialog clicks.
  - Animate the **`Browse…`** pill alongside the rest of the *Add Shortcut* card using `fo` and `form_dy`.
- **Non-Goals:**
  - Folder-picker (`IFileOpenDialog` / `SHBrowseForFolder`) UI.
  - Multi-select adding multiple shortcuts at once.
- **Anti-Goals:**
  - Truncating browsed paths at 80 characters.
  - Dereferencing Electron/Start Menu `.lnk` files into bare `Update.exe` paths without arguments.
  - Collapsing the notch or clearing `quick_add_mode` when focus shifts to the OS file dialog.

## Constraints

- **Visual language & drawing (`AGENTS.md`):** Neutral dark pill (`rgb(36, 36, 40)` / hover `rgb(44, 44, 48)`, text `SECONDARY` / hover `WHITE`, matching `Cancel`), text via `text_opt` / `cached_text`, no borders, no new accent colors.
- **Safety & testing (`AGENTS.md`):** Never open a real OS modal dialog in smoke mode (`!self.smoke`); extract pure `apply_quick_browse_path(&mut self, path: &str)` helper so path/name auto-fill, long paths (>80 chars), and `modal_dialog_open` focus protection are unit tested without invoking Win32 dialogs.

## Approaches Considered

1. **Bottom-left `Browse…` pill (Option B) + Win32 `GetOpenFileNameW` with `OFN_NODEREFERENCELINKS` — Chosen**
   - Keeps **Command / Path** full width for reading long paths, reuses Wisp's existing `GetOpenFileNameW` FFI with zero new Win32 bindings, and preserves `.lnk` shortcut semantics.
2. **Inline `Browse` pill right of Command / Path (Option A) — Rejected**
   - Narrows the Command / Path input; user chose Option B.

## Left to the Builder

- Hit code `6014` for `Browse…` in `quick_hit()` / `quick_click()`.
- Helper `apply_quick_browse_path(&mut self, path: &str)` and unit tests covering auto-filling empty Name, preserving existing Name, paths >80 chars up to 512 chars, `quick_hit` returning `6014`, and `WM_KILLFOCUS` preserving `quick_add_mode` + `expanded` while `modal_dialog_open` is true.
