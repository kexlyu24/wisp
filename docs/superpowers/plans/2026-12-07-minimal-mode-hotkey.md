# Global Keybind for Minimal Mode Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a customizable global Windows hotkey (default `Ctrl+Alt+M`) via Win32 `RegisterHotKey` to toggle Wisp's **Minimal mode** setting (`settings.minimal_when_covering`), configurable and clearable from a new **SHORTCUTS** card in **Settings → General**.

**Architecture:** `src/settings.rs` owns the Win32-free `Hotkey` model, allowlist validation, recorder key classification, and `settings.txt` persistence (`minimal_hotkey=ctrl+alt+m` / `none`). `src/win32.rs`, `src/state/`, `src/wndproc.rs`, and `src/main.rs` manage `RegisterHotKey`/`UnregisterHotKey` (`MOD_NOREPEAT`), `WM_HOTKEY` (`0x0312`) toggling via `State::change_setting(hwnd, tray::item::MINIMAL)`, and one-shot immediate cover re-evaluation on explicit ON toggles. `src/settings_win.rs` renders the `SHORTCUTS` card below `SYSTEM & DISPLAY` in **General** and drives keyboard capture over `WM_KEYDOWN`/`WM_SYSKEYDOWN` with automatic hotkey suspension and restoration.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`, raw Win32 FFI `RegisterHotKey`/`UnregisterHotKey`, zero new crates).

**Spec:** `docs/superpowers/specs/2026-12-07-minimal-mode-hotkey-design.md`

## Global Constraints

- Windows-only Rust Win32 app (`stable-x86_64-pc-windows-gnu`); zero new crate dependencies.
- Use Win32 `RegisterHotKey` + `MOD_NOREPEAT` (`0x4000`) + `WM_HOTKEY` (`0x0312`) only; never install `WH_KEYBOARD_LL` keyboard hooks.
- Apple dark mode palette only (`WHITE`, `SECONDARY`, `TERTIARY`, `BLUE` for recording focus); no card borders, no new accent colors; all text drawn via `cached_text_into`.
- Keep `SettingsWindow` dimensions unchanged (`SET_WIN_W = 620.`, `SET_WIN_H = 420.`).
- Default shortcut is `Ctrl+Alt+M` when key is absent in `settings.txt`; explicitly cleared state persists as `minimal_hotkey=none` and never reverts to default on restart.
- Require `Ctrl` or `Alt` (optionally with `Shift`) + an allowlisted key (`A–Z`, `0–9`, `F1–F12`, `Space`, OEM punctuation `- = [ ] \ ; ' , . / \``); reject bare `Alt+F4` and `Ctrl+Alt+Delete`.
- Never register global OS hotkeys in `--smoke-test` mode or unit tests.
- Branch off `dev` (`feat/minimal-mode-hotkey`), PR into `dev`, end commits with `Co-Authored-By: Antigravity <noreply@google.com>`.

## Review Focus

- Missing `minimal_hotkey` in `settings.txt` defaults to `Some(Ctrl+Alt+M)`, while `minimal_hotkey=none` stays `None` across restarts -> tested in Task 1 (`settings_minimal_hotkey_round_trip_none_and_default`).
- Recording `Alt`-based chords (`WM_SYSKEYDOWN = 0x0104`), ignoring modifier-only presses, rejecting `Alt+F4` / unmodified / Shift-only keys, `Esc` cancelling without closing Settings, and `Backspace`/`Delete` clearing -> tested in Task 1 (`hotkey_recording_accepts_valid_and_rejects_unsafe_chords`) and Task 3 (`settings_proc_recording_handles_syskeydown_esc_and_deactivate`).
- Registering a conflicting chord during recording must preserve the previous working hotkey and restore its registration -> tested in Task 2 (`minimal_hotkey_conflict_preserves_previous_registration_state`) and Task 3.
- Rapidly toggling Minimal mode OFF→ON via hotkey or Settings switch must bypass `cover_step`'s 3 s cooldown & 2-sample debounce for that single explicit toggle while preserving hysteresis during normal background polling -> tested in Task 2 (`minimal_toggle_immediate_cover_bypasses_cooldown_once`).
- Switching Settings section, clicking outside the shortcut pill, hiding Settings, or losing window focus (`WM_ACTIVATE` `WA_INACTIVE`) while recording must cancel recording and re-register the suspended hotkey -> tested in Task 3 (`settings_proc_recording_handles_syskeydown_esc_and_deactivate`).

---

### Task 1: Hotkey Model, Validation, Recording Classifier & Persistence (`src/settings.rs`)

**Files:**
- Modify: `src/settings.rs` (`Settings`, `parse`, `format`, new `Hotkey` + `RecordKeyResult` + tests)

**Interfaces:**
- Consumes: none (pure Rust)
- Produces:
  - `pub const MOD_ALT: u32 = 0x0001;`
  - `pub const MOD_CONTROL: u32 = 0x0002;`
  - `pub const MOD_SHIFT: u32 = 0x0004;`
  - `pub const MOD_NOREPEAT: u32 = 0x4000;`
  - `#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Hotkey { pub mods: u32, pub vk: u32 }`
  - `pub const DEFAULT_MINIMAL_HOTKEY: Hotkey = Hotkey { mods: MOD_CONTROL | MOD_ALT, vk: b'M' as u32 };`
  - `#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum RecordKeyResult { IgnoreModifierOnly, Cancel, Clear, Invalid, Accept(Hotkey) }`
  - `Hotkey::validate(mods: u32, vk: u32) -> Option<Self>`
  - `Hotkey::parse(src: &str) -> Option<Option<Self>>` (`"none"` -> `Some(None)`, valid chord -> `Some(Some(hk))`, malformed/disallowed -> `None`)
  - `Hotkey::format_config(self) -> String` (e.g. `"ctrl+alt+m"`, `"ctrl+alt+shift+space"`)
  - `Hotkey::display_label(self) -> String` (e.g. `"Ctrl+Alt+M"`, `"Ctrl+Alt+Shift+Space"`)
  - `pub fn classify_record_key(mods: u32, vk: u32) -> RecordKeyResult`
  - `Settings::minimal_hotkey: Option<Hotkey>` (default `Some(DEFAULT_MINIMAL_HOTKEY)`)

- [ ] **Step 1: Write the failing unit tests in `src/settings.rs`**

Add two tests to `src/settings.rs`:
1. `settings_minimal_hotkey_round_trip_none_and_default`:
   - `Settings::default().minimal_hotkey == Some(DEFAULT_MINIMAL_HOTKEY)`
   - `Settings::parse("").minimal_hotkey == Some(DEFAULT_MINIMAL_HOTKEY)`
   - `Settings::parse("minimal_hotkey=none\n").minimal_hotkey == None`
   - Round-tripping `minimal_hotkey: None` writes `minimal_hotkey=none\n` and parses back as `None`.
   - Round-tripping `Hotkey { mods: MOD_CONTROL | MOD_ALT | MOD_SHIFT, vk: 0x20 }` formats config `"ctrl+alt+shift+space"`, display `"Ctrl+Alt+Shift+Space"`, and parses case-insensitively (`"ALT+CTRL+M"` -> `DEFAULT_MINIMAL_HOTKEY`).
   - Invalid/disallowed values (`"minimal_hotkey=m"`, `"minimal_hotkey=shift+m"`, `"minimal_hotkey=alt+f4"`, `"minimal_hotkey=ctrl+alt+bogus"`) keep `Some(DEFAULT_MINIMAL_HOTKEY)`.
2. `hotkey_recording_accepts_valid_and_rejects_unsafe_chords`:
   - Modifier-only keys (`0x10`, `0x11`, `0x12`, `0x5B`, `0x5C`, `0xA0..=0xA5`) -> `RecordKeyResult::IgnoreModifierOnly`.
   - `Esc` (`0x1B`) with `mods = 0` or `MOD_SHIFT` -> `RecordKeyResult::Cancel`.
   - `Backspace` (`0x08`) or `Delete` (`0x2E`) with `mods = 0` -> `RecordKeyResult::Clear`.
   - `Ctrl+Alt+Delete` (`MOD_CONTROL | MOD_ALT`, `0x2E`) -> `RecordKeyResult::Invalid` (never clears or accepts).
   - `Alt+F4` (`MOD_ALT`, `0x73`) -> `RecordKeyResult::Invalid`.
   - `Ctrl+Alt+F4` (`MOD_CONTROL | MOD_ALT`, `0x73`) -> `RecordKeyResult::Accept(...)`.
   - Unmodified `'M'` (`0`, `b'M'`) and Shift-only `'M'` (`MOD_SHIFT`, `b'M'`) -> `RecordKeyResult::Invalid`.
   - Valid `Ctrl+Alt+M`, `Alt+Space`, `Ctrl+1`, `Ctrl+Shift+F9`, OEM keys (`0xBD` `-`, `0xBB` `=`, `0xDB` `[`, `0xDD` `]`, `0xDC` `\`, `0xBA` `;`, `0xDE` `'`, `0xBC` `,`, `0xBE` `.`, `0xBF` `/`, `0xC0` `` ` ``) -> `RecordKeyResult::Accept(...)` with clean `format_config` / `display_label` round-trip.

- [ ] **Step 2: Run cross-compile test check to confirm RED**

Run: `cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: FAIL with unresolved `Hotkey`, `DEFAULT_MINIMAL_HOTKEY`, `classify_record_key`, `minimal_hotkey`.

- [ ] **Step 3: Implement `Hotkey`, `classify_record_key`, and `Settings::minimal_hotkey` in `src/settings.rs`**

Implement cleanly using a single static OEM/named-key table shared by `validate`, `parse`, `format_config`, and `display_label` so no key can drift between parsing and formatting. Update existing `settings_round_trip_and_defaults` struct literal in `src/settings.rs` to include `minimal_hotkey`.

- [ ] **Step 4: Verify formatting and compilation (GREEN)**

Run: `cargo fmt --check && cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: PASS with zero new warnings.

- [ ] **Step 5: Commit Task 1**

```bash
git add src/settings.rs
git commit -m "feat(settings): add Minimal mode Hotkey model, validation, and persistence

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Win32 `RegisterHotKey` Lifecycle, `WM_HOTKEY` Dispatch & Immediate Cover Re-eval

**Files:**
- Modify: `src/win32.rs:185-195` (add `RegisterHotKey`, `UnregisterHotKey`)
- Modify: `src/state/mod.rs` (add `minimal_hotkey_registered`, `minimal_hotkey_conflict`, `cover_immediate`; change `cover_checked: Option<std::time::Instant>`)
- Modify: `src/state/layout.rs` (add immediate cover application in `update_cover` + pure helper `apply_cover_observation`)
- Modify: `src/state/settings_shelf.rs` (add `sync_minimal_hotkey`, `suspend_minimal_hotkey`, `try_set_minimal_hotkey`, update `change_setting` for `MINIMAL` immediate cover re-eval)
- Modify: `src/wndproc.rs` (handle `WM_HOTKEY = 0x0312`, unregister on `WM_DESTROY = 2`)
- Modify: `src/main.rs` (call `state.sync_minimal_hotkey(hwnd)` at startup)
- Test: `src/tests.rs` (update `create_test_state()` + add unit tests)

**Interfaces:**
- Consumes: `settings::{Hotkey, MOD_NOREPEAT}` from Task 1, `SettingsWindow::is_recording_hotkey()` (or `recording_hotkey: bool` getter added cleanly on `SettingsWindow`)
- Produces:
  - `pub(crate) const HOTKEY_ID_MINIMAL: i32 = 1;` (`src/wndproc.rs` or `src/state/settings_shelf.rs`)
  - `pub(crate) const WM_HOTKEY: u32 = 0x0312;` (`src/wndproc.rs`)
  - `State::sync_minimal_hotkey(&mut self, hwnd: Hwnd) -> bool` (`src/state/settings_shelf.rs`)
  - `State::suspend_minimal_hotkey(&mut self, hwnd: Hwnd)` (`src/state/settings_shelf.rs`)
  - `State::try_set_minimal_hotkey(&mut self, hwnd: Hwnd, next: Option<settings::Hotkey>) -> bool` (`src/state/settings_shelf.rs` — tries registering `next` on `hwnd`; on success updates `settings.minimal_hotkey`, clears `minimal_hotkey_conflict`, saves `settings.txt`, returns `true`; on OS conflict restores previous `settings.minimal_hotkey` registration, returns `false`)
  - `State::handle_minimal_hotkey(&mut self, hwnd: Hwnd) -> bool` (`src/state/settings_shelf.rs` — ignores `smoke` or active hotkey recording; toggles `MINIMAL` via `change_setting` and requests Settings repaint if open)
  - `pub(crate) fn apply_cover_observation(covered: bool, pending: &mut bool, count: &mut u8, immediate: &mut bool, since: f64, covers: bool) -> bool` (`src/state/layout.rs`)

- [ ] **Step 1: Write the failing unit tests in `src/tests.rs`**

Add two tests to `src/tests.rs`:
1. `minimal_toggle_immediate_cover_bypasses_cooldown_once`:
   - Calls `apply_cover_observation` with `covered = false`, `since = 0.05` (< 3.0 s cooldown), `immediate = true`, `covers = true` -> immediately returns `true`, clears `immediate = false`, resets `count = 0`, sets `pending = true`.
   - Subsequent normal call with `covered = true`, `since = 0.05`, `immediate = false`, `covers = false` -> obeys `cover_step` hysteresis and stays `true`.
   - Toggling `State::change_setting(null_mut(), tray::item::MINIMAL)` OFF clears `covered`, `cover_pending`, `cover_count`, `cover_immediate`; toggling ON sets `cover_immediate = true`, `cover_checked = None`, and `pace == PACE_MOTION`.
2. `minimal_hotkey_conflict_preserves_previous_registration_state`:
   - Using a pure helper `apply_hotkey_update_result(prev: Option<Hotkey>, next: Option<Hotkey>, register_ok: bool) -> (Option<Hotkey>, bool)` (called by `try_set_minimal_hotkey`):
     - `register_ok == true` with `Some(new_hk)` -> `(Some(new_hk), true)`.
     - `register_ok == false` with `Some(new_hk)` and `prev == Some(DEFAULT_MINIMAL_HOTKEY)` -> preserves `(Some(DEFAULT_MINIMAL_HOTKEY), false)`.
     - `next == None` -> clears to `(None, true)`.
   - Verifies `State::handle_minimal_hotkey(null_mut())` flips `settings.minimal_when_covering` and requests Settings repaint when open, and is a no-op when `smoke == true`.

- [ ] **Step 2: Run cross-compile test check to confirm RED**

Run: `cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: FAIL with unresolved `apply_cover_observation`, `apply_hotkey_update_result`, `handle_minimal_hotkey`.

- [ ] **Step 3: Implement Win32 FFI, cover immediate re-eval, hotkey sync/suspend/set, and `WM_HOTKEY` dispatch**

- In `src/win32.rs` (`user32` block): add `RegisterHotKey` and `UnregisterHotKey`.
- In `src/state/mod.rs` and `src/tests.rs` (`create_test_state`): add `minimal_hotkey_registered: Option<settings::Hotkey>`, `minimal_hotkey_conflict: bool`, `cover_immediate: bool`, and change `cover_checked` to `Option<std::time::Instant>` (default `None`).
- In `src/state/layout.rs`: implement `apply_cover_observation` and use it in `update_cover`; clear `cover_pending`, `cover_count`, `cover_immediate` whenever `!self.settings.minimal_when_covering`.
- In `src/state/settings_shelf.rs`: implement `apply_hotkey_update_result`, `sync_minimal_hotkey`, `suspend_minimal_hotkey`, `try_set_minimal_hotkey`, `handle_minimal_hotkey`, and update `change_setting` for `MINIMAL` (OFF clears cover state + `wake_motion()`; ON sets `cover_checked = None`, clears `cover_pending`/`cover_count`, sets `cover_immediate = true`, `wake_motion()`).
- In `src/settings_win.rs`: add `pub fn is_recording_hotkey(&self) -> bool` stub (returning `self.recording_hotkey`, wired fully in Task 3).
- In `src/wndproc.rs`: define `WM_HOTKEY = 0x0312` and handle `WM_HOTKEY if w as i32 == HOTKEY_ID_MINIMAL => { s.handle_minimal_hotkey(hwnd); return 0; }`; call `s.suspend_minimal_hotkey(hwnd)` inside `WM_DESTROY` (`2`).
- In `src/main.rs`: call `state.sync_minimal_hotkey(hwnd)` right after `state.apply_settings()`.

- [ ] **Step 4: Verify formatting and compilation (GREEN)**

Run: `cargo fmt --check && cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: PASS with zero new warnings.

- [ ] **Step 5: Commit Task 2**

```bash
git add src/win32.rs src/state/mod.rs src/state/layout.rs src/state/settings_shelf.rs src/settings_win.rs src/wndproc.rs src/main.rs src/tests.rs
git commit -m "feat(hotkey): wire Win32 RegisterHotKey and instant Minimal mode toggle

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 3: Settings → General `SHORTCUTS` Card & Interactive Keybind Recorder (`src/settings_win.rs`)

**Files:**
- Modify: `src/settings_win.rs` (geometry constants, `minimal_hotkey_rects`, `HitContext`, `hit_test`, `paint`, `advance`, `handle_click`, `settings_proc` for `0x0100 | 0x0104` + `0x0006` + cancel-on-click-outside/hide/tab-switch, unit tests)

**Interfaces:**
- Consumes: `settings::{Hotkey, RecordKeyResult, classify_record_key, MOD_ALT, MOD_CONTROL, MOD_SHIFT}`, `State::{suspend_minimal_hotkey, sync_minimal_hotkey, try_set_minimal_hotkey}` from Tasks 1–2
- Produces:
  - `pub const SHORTCUT_LABEL_Y: f64 = 298.;`
  - `pub const SHORTCUT_CARD_Y: f64 = 316.;`
  - `pub const SHORTCUT_ROW_H: f64 = 54.;`
  - `pub const HIT_HOTKEY_MINIMAL: i32 = 5500;`
  - `pub const HIT_HOTKEY_CLEAR: i32 = 5501;`
  - `pub fn minimal_hotkey_rects(has_hotkey: bool, recording: bool) -> ((f64, f64, f64, f64), Option<(f64, f64, f64, f64)>)`
  - `SettingsWindow::is_recording_hotkey(&self) -> bool`
  - `SettingsWindow::cancel_hotkey_recording(state: &mut State)`

- [ ] **Step 1: Write the failing unit tests in `src/settings_win.rs`**

Add two tests to `src/settings_win.rs`:
1. `general_shortcuts_card_layout_and_hit_testing`:
   - `SHORTCUT_CARD_Y + SHORTCUT_ROW_H + 26. <= SET_WIN_H` (footer fits cleanly inside `420 pt`).
   - `minimal_hotkey_rects(true, false)` returns pill width `134.` + `Some(clear)` `24×24`, with left column gap >= `200 pt`, no overlap (`pill.0 + pill.2 < clear.0`), and `clear.0 + clear.2 <= CONTENT_X + CONTENT_W - 14.`.
   - `minimal_hotkey_rects(false, false)` and `minimal_hotkey_rects(true, true)` return `clear == None` and pill right edge aligned to `CONTENT_X + CONTENT_W - 14.`.
   - `hit_test` in `SettingsSection::General` hits `HIT_HOTKEY_MINIMAL` inside pill, `HIT_HOTKEY_CLEAR` inside `×` when `has_minimal_hotkey && !recording_hotkey`, `HIT_NONE` over `×` area when `!has_minimal_hotkey`, and preserves existing `HIT_NONE` at `y = SWITCH_CARD_Y + 3. * SWITCH_ROW_H + 20.`.
2. `settings_proc_recording_handles_syskeydown_esc_and_deactivate`:
   - Drives real `settings_proc` with a test `State` (using `create_test_state()` + `smoke = true` so no real OS hotkey is registered):
   - Entering recording (`recording_hotkey = true`):
     - `WM_KEYDOWN` `0x1B` (`Esc`) cancels recording (`recording_hotkey == false`) WITHOUT closing Settings (`s.settings_win.is_open() == true`).
     - Re-entering recording + `WM_KEYDOWN` `0x08` (`Backspace`) clears `s.settings.minimal_hotkey == None` and stops recording.
     - Re-entering recording + `WM_ACTIVATE` (`0x0006`, `w = 0` `WA_INACTIVE`) cancels recording cleanly.
     - Re-entering recording + switching tab via `set_section(SettingsSection::Notch)` cancels recording cleanly.

- [ ] **Step 2: Run cross-compile test check to confirm RED**

Run: `cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: FAIL with unresolved `SHORTCUT_CARD_Y`, `HIT_HOTKEY_MINIMAL`, `minimal_hotkey_rects`, etc.

- [ ] **Step 3: Implement `SHORTCUTS` card layout, rendering, hover springs, and recorder in `src/settings_win.rs`**

- Add `SHORTCUT_LABEL_Y`, `SHORTCUT_CARD_Y`, `SHORTCUT_ROW_H`, `HIT_HOTKEY_MINIMAL`, `HIT_HOTKEY_CLEAR`, `minimal_hotkey_rects`, and add `has_minimal_hotkey: bool, recording_hotkey: bool` to `HitContext` (updating all `HitContext` call sites/tests in `src/settings_win.rs`).
- Add `recording_hotkey: bool`, `hotkey_error: Option<&'static str>`, and hover springs (`hotkey_hover`, `hotkey_clear_hover`) to `SettingsWindow`, advancing them in `advance()` so `PACE_MOTION` runs smoothly while hovering.
- Paint in `SettingsSection::General`:
  - Update subtitle to `"Clock format, motion preference, startup, and shortcuts."`.
  - Render `"SHORTCUTS"` header at `SHORTCUT_LABEL_Y`, rounded `CARD_BG` card at `SHORTCUT_CARD_Y` (`SHORTCUT_ROW_H`), `"Toggle Minimal mode"` + `"Global on/off shortcut"` on the left, fixed `134×28` pill (blue `BLUE` fill + `"Press keys..."` when recording; dark elevated pill with `"Ctrl+Alt+M"` in `WHITE` or `"Not set"` in `TERTIARY` when idle), optional `24×24` `×` clear button when `minimal_hotkey.is_some() && !recording_hotkey`, and full-width footer status line at `SHORTCUT_CARD_Y + SHORTCUT_ROW_H + 10.` showing `"Changes save automatically."` / recording hint / invalid hint / conflict message (`state.minimal_hotkey_conflict` or `hotkey_error`).
- Wire `handle_click` and `settings_proc`:
  - Clicking `HIT_HOTKEY_MINIMAL`: toggles recording (`suspend_minimal_hotkey` when starting; `sync_minimal_hotkey` when stopping).
  - Clicking `HIT_HOTKEY_CLEAR`: clears via `try_set_minimal_hotkey(main_hwnd, None)`, clears `hotkey_error`, repaints.
  - Clicking anywhere else while `recording_hotkey`, calling `set_section`, calling `hide_with_motion`, or receiving `WM_ACTIVATE` (`0x0006` with `w & 0xffff == 0`): cancels recording and calls `sync_minimal_hotkey`.
  - `0x0100 | 0x0104` (`WM_KEYDOWN` / `WM_SYSKEYDOWN`) while `recording_hotkey`: reads `GetKeyState` modifiers (`0x11` Ctrl, `0x12` Alt, `0x10` Shift), classifies via `classify_record_key`, handles `IgnoreModifierOnly`, `Cancel`, `Clear`, `Invalid` (cancels if `Alt+F4`, otherwise shows hint and stays recording), and `Accept(hk)` (calls `try_set_minimal_hotkey`; sets `hotkey_error` if conflict).

- [ ] **Step 4: Verify formatting and compilation (GREEN)**

Run: `cargo fmt --check && cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: PASS with zero new warnings.

- [ ] **Step 5: Commit Task 3**

```bash
git add src/settings_win.rs
git commit -m "feat(settings): add Shortcuts card and Minimal mode hotkey recorder in General tab

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 4: Documentation, Full Local Build & Windows CI Verification

**Files:**
- Modify: `docs/BEHAVIOR.md` (document Minimal mode global hotkey, default `Ctrl+Alt+M`, recorder behavior, and immediate cover re-eval)
- Modify: `CLAUDE.md` (mention `WM_HOTKEY` / `minimal_hotkey` in Settings & wndproc notes)
- Modify: `README.md` (briefly mention customizable Minimal mode hotkey if natural; keep emoji-free & short)
- Modify: `UNRELEASED.md` (git-ignored; add Indonesian bullet for Minimal mode keybind)

**Interfaces:**
- Consumes: Final behavior from Tasks 1–3.

- [ ] **Step 1: Update docs (`docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`, `UNRELEASED.md`)**

Keep edits concise and accurate to the implemented behavior.

- [ ] **Step 2: Run full local verification**

Run:
```bash
cargo fmt --check
cargo test --locked --no-run --target x86_64-pc-windows-gnu
cargo build --release --locked --target x86_64-pc-windows-gnu
```
Expected: Exit code 0, zero new compiler warnings.

- [ ] **Step 3: Commit docs**

```bash
git add docs/BEHAVIOR.md CLAUDE.md README.md
git commit -m "docs: document Minimal mode global hotkey

Co-Authored-By: Antigravity <noreply@google.com>"
```

- [ ] **Step 4: Push branch, open PR into `dev`, and verify Windows CI green**

Push `feat/minimal-mode-hotkey`, open PR targeting `--base dev`, and watch `.github/workflows/rust.yml` on `windows-latest` until all unit tests, release build, executable resource check, and `--smoke-test` pass.
