# Quick Access "Browse…" Button Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a bottom-left **`Browse…`** button (Option B) to Quick Access's *Add Shortcut* form that opens the Windows file picker (`GetOpenFileNameW` with `OFN_NODEREFERENCELINKS`), supports paths up to 512 chars, auto-fills an empty Name from the file stem, and keeps the notch/form open while the modal dialog is active.

**Architecture:** Raise `input_editors[3]` (Command / Path) from `80` to `QUICK_CMD_LIMIT = 512`, add `open_quick_browse_dialog(hwnd)` using existing `GetOpenFileNameW` FFI with `OFN_NODEREFERENCELINKS`, extract a testable `State::apply_quick_browse_path(&mut self, path: &str)` helper, guard `WM_KILLFOCUS` (`0x0008`) and hover-collapse with `modal_dialog_open`, wire hit code `6014` in `quick_hit`/`quick_click`, and render the bottom-left `Browse…` pill in `quick_page()`.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`src/main.rs`), `cargo test`.

**Spec:** [docs/superpowers/specs/2026-11-29-quick-access-browse-design.md](../specs/2026-11-29-quick-access-browse-design.md)

## Global Constraints

- **Windows-only build:** Verify via Windows/GitHub Actions CI (`cargo test --locked`, `cargo build --release --locked`, `--smoke-test`, `wisp-exe` artifact).
- **Visual language & drawing:** Neutral Apple dark-mode pill (`rgb(36, 36, 40)` / hover `rgb(44, 44, 48)`, text `SECONDARY` / hover `WHITE`, matching `Cancel`), text via `text_opt`/`cached_text`, no borders.
- **No modal dialogs in smoke/unit tests:** `6014` guards on `!self.modal_dialog_open && !self.smoke`.

## Review Focus

- **Existing limit test (`other_input_editors_preserve_limits_and_independent_selections`):** Must be updated to assert `id == 4` caps at `QUICK_CMD_LIMIT` (`512`), while `id == 1` stays `100` and `id == 2..=3` stay `80`.
- **`WM_KILLFOCUS` (`0x0008`) & hover-leave while `GetOpenFileNameW` is open:** Both `0x0008` and the two hover-collapse checks (`0x8001` and `WM_MOUSELEAVE`) must skip closing `quick_add_mode` / collapsing the notch when `s.modal_dialog_open` is true.
- **Preserving `.lnk` shortcuts (`OFN_NODEREFERENCELINKS = 0x00100000`):** Must be set on `OpenFileNameW::flags` so Start Menu/Desktop `.lnk` shortcuts keep their real target arguments and icon instead of dereferencing to `Update.exe`.
- **Auto-fill Name behavior:** Only fills `quick_name_input` from the file stem when `quick_name_input.trim().is_empty()`; preserves any name the user already typed; handles empty/whitespace browse paths as no-ops.
- **Re-entrancy & pointer-safety across modal dialog:** `modal_dialog_open` must be set to `true` before `open_quick_browse_dialog(hwnd)` and cleared back to `false` right after (and re-focused with `SetForegroundWindow`/`SetFocus` if a file was picked or dialog closed cleanly).

---

### Task 1: Command limit 512, `apply_quick_browse_path`, Win32 dialog, and modal focus guards

**Files:**
- Modify: `src/main.rs:860-870` (add `QUICK_CMD_LIMIT: usize = 512`, `QUICK_BROWSE_X`, `QUICK_BROWSE_W`)
- Modify: `src/main.rs:1269`, `src/main.rs:2099-2105`, `src/main.rs:11559` (use `QUICK_CMD_LIMIT` for `input_editors[3]`)
- Modify: `src/main.rs:2099-2185` (add `apply_quick_browse_path`, handle `6014` in `quick_hit`/`quick_click`)
- Modify: `src/main.rs:4030-4052` (add `open_quick_browse_dialog`)
- Modify: `src/main.rs:9120-9127`, `src/main.rs:9720-9729`, `src/main.rs:10506-10530` (`modal_dialog_open` stay-open & `WM_KILLFOCUS` guard)
- Modify: `src/main.rs:11316-11331` + end of `mod tests` (update limit test + add browse unit tests)

**Interfaces:**
- Consumes: `GetOpenFileNameW`, `OpenFileNameW`, `todo_input::Editor::with_limit`, `State::modal_dialog_open`.
- Produces:
  - Constants: `QUICK_CMD_LIMIT: usize = 512`, `QUICK_BROWSE_X: f64 = 36.`, `QUICK_BROWSE_W: f64 = 78.`.
  - `State::apply_quick_browse_path(&mut self, path: &str)` — replaces `quick_cmd_input` via `input_editors[3]` (moving caret to end), and if `quick_name_input.trim().is_empty()`, fills `quick_name_input` from `Path::new(path).file_stem()` via `input_editors[2]` (capped at 80 chars).
  - `unsafe fn open_quick_browse_dialog(hwnd: Hwnd) -> Option<String>` — `GetOpenFileNameW` with `OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NODEREFERENCELINKS` (`0x00181800`) and filter `"Apps & Shortcuts (*.exe;*.lnk;*.bat;*.cmd;*.msc)\0*.exe;*.lnk;*.bat;*.cmd;*.msc\0All Files (*.*)\0*.*\0"`.
  - Hit code `6014` in `quick_hit()` / `quick_click()`.

- [ ] **Step 1: Update `other_input_editors_preserve_limits_and_independent_selections` and add unit tests in `src/main.rs`**

- Update `other_input_editors_preserve_limits_and_independent_selections` to test `"x".repeat(600)` and expect `100` (`id == 1`), `80` (`id == 2..=3`), `QUICK_CMD_LIMIT` (`id == 4`).
- Add `quick_browse_fills_long_path_auto_names_and_preserves_existing_name`:
  - Picking a >100-char `.lnk` path (e.g. `C:\Users\tester\AppData\Local\Discord\...\Discord.lnk`) sets `quick_cmd_input` verbatim without truncating at 80 and sets `quick_name_input == "Discord"`.
  - Picking another `.exe` when `quick_name_input` is already `"My App"` updates `quick_cmd_input` while keeping `quick_name_input == "My App"`.
  - `quick_hit(QUICK_BROWSE_X + 10., 210.) == 6014` when `quick_add_mode == true`.
- Add `modal_dialog_open_preserves_quick_add_mode_on_killfocus`:
  - Using a hidden `STATIC` `hwnd` + `procedure(hwnd, 0x0008, 0, 0)` with `expanded = true`, `quick_add_mode = true`, `modal_dialog_open = true`, assert `quick_add_mode` and `expanded` both remain `true`.

- [ ] **Step 2: Implement `QUICK_CMD_LIMIT`, `apply_quick_browse_path`, `open_quick_browse_dialog`, `6014` handling, and `modal_dialog_open` guards**

- In `quick_click(6014)`:
  - Return early if `self.modal_dialog_open || self.smoke`.
  - Set `self.modal_dialog_open = true; let picked = open_quick_browse_dialog(hwnd); self.modal_dialog_open = false;`.
  - If `Some(path) = picked`, call `self.apply_quick_browse_path(&path)`.
  - Restore focus cleanly (`SetForegroundWindow(hwnd); SetFocus(hwnd);`).
- In `0x0008` (`WM_KILLFOCUS`): if `s.modal_dialog_open { return 0; }` before clearing edit modes or collapsing.
- In `0x8001` auto-collapse and `WM_MOUSELEAVE` auto-collapse: add `&& !s.modal_dialog_open`.

- [ ] **Step 3: Commit**

```bash
git add src/main.rs
git commit -m "feat(quick-access): add Browse dialog, 512-char path limit, and modal focus guard

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Render `Browse…` pill in `quick_page()` + update docs

**Files:**
- Modify: `src/main.rs:7470-7520` (`quick_page()` bottom-left `Browse…` pill inside the composer block)
- Modify: `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`

**Interfaces:**
- Consumes: `QUICK_BROWSE_X`, `QUICK_BROWSE_W`, hit code `6014`, `fo`, `form_dy`.
- Produces: Animated bottom-left `Browse…` pill in `quick_page()` + updated docs.

- [ ] **Step 1: Render the `Browse…` pill in `quick_page()`**

- Inside `if fo > 0.005`, alongside `Cancel` and `Save` at `y = 198. + form_dy`:
  - `let browse_hover = s.hover == 6014;`
  - `pill_opt(s, QUICK_BROWSE_X, 198. + form_dy, QUICK_BROWSE_W, 26., if browse_hover { rgb(44, 44, 48) } else { rgb(36, 36, 40) }, fo, dx);`
  - `text_opt(dc, s, 3, "Browse…", if browse_hover { WHITE } else { SECONDARY }, QUICK_BROWSE_X, 199. + form_dy, QUICK_BROWSE_W, 24., true, fo, dx);`

- [ ] **Step 2: Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `README.md`**

- `docs/BEHAVIOR.md`: note the 512-char limit for the Quick Access command/path field (line 177) and the **Browse…** button in Quick Access (line 189).
- `CLAUDE.md`: document hit code `6014` (`Browse…`, `open_quick_browse_dialog`, `apply_quick_browse_path`, `QUICK_CMD_LIMIT = 512`, `modal_dialog_open` focus guard).
- `README.md`: keep brief (mention browsing apps/files if natural, or leave crisp as-is).

- [ ] **Step 3: Commit**

```bash
git add src/main.rs docs/BEHAVIOR.md CLAUDE.md
git commit -m "feat(quick-access): render Browse button in Add Shortcut composer and update docs

Co-Authored-By: Antigravity <noreply@google.com>"
```
