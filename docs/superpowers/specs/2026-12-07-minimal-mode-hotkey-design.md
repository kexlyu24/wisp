# Dual Minimal Mode, Auto-Minimal Fixes & Global Keybind

## Intent and Why

Previously Wisp had a single `"Minimal mode"` switch (`settings.minimal_when_covering`) that only shrunk automatically when content reached behind the notch. Users want two distinct, predictable toggles in **Settings → Notch**:

1. **Minimal mode** (`settings.minimal_mode`, default `false`, saved as `minimal_mode=0|1`): manual always-sliver mode that immediately shrinks the closed notch to `120×6` everywhere (even over an empty desktop) while still opening on hover/click and popping notifications. Toggled globally via the customizable hotkey (default **`Ctrl+Alt+M`**) without disturbing Auto minimal mode.
2. **Auto minimal mode** (`settings.minimal_when_covering`, default `true`, saved as `minimal_when_covering=0|1`): automatically shrinks the closed notch only when another window's content reaches behind it — with three concrete cover-detection bugs fixed (Island side-bubble `BitBlt` self-capture, sticky `cover_w` lyric width after playback stops, and `covers_window` DWM shadow / Settings window / shell host filtering).

*(An Open Notch global keybind remains intentionally deferred for a later request.)*

## Goals, Non-Goals, and Anti-Goals

### Goals
- Register a global Windows hotkey via Win32 `RegisterHotKey` (`WM_HOTKEY`, with `MOD_NOREPEAT`) that toggles `settings.minimal_when_covering` cleanly through `State::change_setting(hwnd, tray::item::MINIMAL)`.
- Default to **`Ctrl+Alt+M`** out of the box, with full persistence in `%APPDATA%\Wisp\settings.txt` (`minimal_hotkey=ctrl+alt+m`, or `minimal_hotkey=none` when explicitly cleared so clearing persists across restarts).
- Add a clean **SHORTCUTS** card in the open space at the bottom of **Settings → General** with a clickable keybind recorder pill (`Ctrl+Alt+M` / `Not set` / blue-focused `Press shortcut…`) and a `×` clear button, matching Apple dark mode (`WHITE`/`SECONDARY`/`TERTIARY`/`BLUE` only; no new accent colors or borders).
- Sync Settings UI smoothly when the hotkey toggles Minimal mode while Settings is open, and react immediately on the notch (waking motion and re-evaluating cover state).
- Handle hotkey registration conflicts gracefully without modal error popups at startup or losing the user's previous working shortcut when recording a conflicting chord.

### Non-Goals
- Global keybind for opening/closing the notch (explicitly deferred).
- Additional shortcuts (media controls, tab switching, Pomodoro).
- Low-level keyboard hooks (`SetWindowsHookEx(WH_KEYBOARD_LL)`), bare unmodified keys, or `Win`-key chords.

### Anti-Goals
- Stealing window focus or disturbing Exclusive/Borderless fullscreen games when the hotkey fires.
- Triggering antivirus/anti-cheat keylogger heuristics (`WH_KEYBOARD_LL` is strictly avoided).
- Registering global OS hotkeys during `--smoke-test` or unit tests.
- Silently reverting an explicitly cleared shortcut (`minimal_hotkey=none`) back to `Ctrl+Alt+M` on restart.

## Constraints

- **Windows-only Rust Win32 app** (`stable-x86_64-pc-windows-gnu`), zero new crate dependencies.
- **Visual language (`AGENTS.md`):** Apple dark mode (`WHITE`, `SECONDARY`, `TERTIARY`, `BLUE` for focus/recording state); no card borders, no new accent colors; text rendered via `cached_text_into`.
- **Settings popup size unchanged:** fits cleanly inside existing `SET_WIN_W × SET_WIN_H` (`620×420`), keeping all existing layout boundary assertions green.
- **Win32 `RegisterHotKey` safety:** always include `MOD_NOREPEAT` (`0x4000`) so holding the shortcut does not chatter on/off; require `Ctrl` or `Alt` (optionally combined with `Shift`) plus an allowed non-modifier key (`A–Z`, `0–9`, `F1–F12`, `Space`, OEM punctuation `- = [ ] \ ; ' , . / \``), rejecting bare `Alt+F4` and `Ctrl+Alt+Delete`.

## Approaches

### Global Hotkey Mechanism
1. **Win32 `RegisterHotKey` + `WM_HOTKEY` (`0x0312`) — Selected:** Official, zero-hook Win32 API on the main notch `hwnd`. Never observes normal typing, zero keylogger/anti-cheat flags, built-in `MOD_NOREPEAT`, and clean error return when another app owns a chord.
2. **`SetWindowsHookEx(WH_KEYBOARD_LL)` — Rejected:** High AV/VirusTotal false-positive risk for an unsigned executable and conflicts with game anti-cheat.

### Settings UI Placement
1. **`SHORTCUTS` card in `Settings → General` — Selected:** Uses the `138 pt` of open vertical space below `SYSTEM & DISPLAY` (`y = 282..420`) with room for long labels, a `×` clear button, inline conflict text, and future shortcuts (like Open notch) in the same card.
2. **Inline pill on the `Minimal mode` row in `Settings → Notch` — Rejected:** Crowds the `Minimal mode` subtitle and leaves little room for a `×` button, conflict message, or future non-toggle shortcuts.

## Design

### 1. Hotkey Model & Persistence (`src/settings.rs`)
- Add `#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Hotkey { pub mods: u32, pub vk: u32 }` (where `mods` stores Win32 modifier bits `MOD_ALT = 0x1`, `MOD_CONTROL = 0x2`, `MOD_SHIFT = 0x4`; `MOD_NOREPEAT = 0x4000` is added at `RegisterHotKey` call time).
- Constant `DEFAULT_MINIMAL_HOTKEY = Hotkey { mods: MOD_CONTROL | MOD_ALT, vk: b'M' as u32 }`.
- `Settings` gains `pub minimal_hotkey: Option<Hotkey>`, defaulting to `Some(DEFAULT_MINIMAL_HOTKEY)`.
- Serialization in `settings.txt`:
  - `minimal_hotkey=ctrl+alt+m` when `Some(...)`, `minimal_hotkey=none` when `None`.
  - Missing key in existing `settings.txt` keeps default `Some(DEFAULT_MINIMAL_HOTKEY)`.
  - Invalid/corrupt value falls back to default (never crashes).
- Pure helpers (unit-tested):
  - `Hotkey::validate(mods: u32, vk: u32) -> Option<Self>`: requires `(mods & (MOD_CONTROL | MOD_ALT)) != 0`, strips unsupported bits (only `CTRL|ALT|SHIFT`), validates `vk` against the allowlist (`A–Z`, `0–9`, `F1–F12`, `Space`, standard OEM punctuation), and rejects `Alt+F4` (`mods == MOD_ALT && vk == 0x73`).
  - `Hotkey::parse(&str) -> Option<Option<Self>>` (`"none"` -> `Some(None)`, valid chord -> `Some(Some(hk))`, invalid -> `None`).
  - `Hotkey::format_config(self) -> String` (lowercase canonical e.g. `"ctrl+alt+m"`, order `ctrl+alt+shift+<key>`).
  - `Hotkey::display_label(self) -> String` (Apple/Windows readable e.g. `"Ctrl+Alt+M"`).
  - `key_from_recording(mods: u32, vk: u32) -> RecordKeyResult` (`Cancel`, `Clear`, `IgnoreModifierOnly`, `Invalid`, `Accept(Hotkey)`).

### 2. Win32 Registration & Runtime Dispatch (`src/win32.rs`, `src/state/`, `src/wndproc.rs`, `src/main.rs`)
- Add `RegisterHotKey(hwnd: Hwnd, id: i32, modifiers: u32, vk: u32) -> i32` and `UnregisterHotKey(hwnd: Hwnd, id: i32) -> i32` to `user32` in `src/win32.rs`.
- Constant `HOTKEY_ID_MINIMAL: i32 = 1`, `MOD_NOREPEAT: u32 = 0x4000`, `WM_HOTKEY: u32 = 0x0312`.
- `State` tracks:
  - `minimal_hotkey_registered: Option<Hotkey>` (the chord currently registered with Windows),
  - `minimal_hotkey_conflict: bool` (true if registering the saved/startup chord failed because another app owns it),
  - `cover_immediate: bool` *(design call: set when the user explicitly toggles Minimal mode ON via hotkey or Settings switch so the next `CoverWorker` result applies immediately without waiting out `cover_step`'s 3 s cooldown / 2-sample debounce; cleared once applied or when Minimal mode is turned OFF alongside `cover_pending = false`, `cover_count = 0`)*.
- `State::sync_minimal_hotkey(&mut self, hwnd: Hwnd) -> bool`:
  - No-op returning `true` when `self.smoke || hwnd.is_null()`.
  - Unregisters `HOTKEY_ID_MINIMAL` if previously registered.
  - If `self.settings.minimal_hotkey` is `Some(hk)`, calls `RegisterHotKey(hwnd, HOTKEY_ID_MINIMAL, hk.mods | MOD_NOREPEAT, hk.vk)`. Updates `minimal_hotkey_registered` and `minimal_hotkey_conflict` accordingly.
- `State::suspend_minimal_hotkey(&mut self, hwnd: Hwnd)` called when entering recorder mode so pressing the current chord records cleanly instead of firing `WM_HOTKEY`.
- On startup (`src/main.rs`, right after `state.apply_settings()`): call `state.sync_minimal_hotkey(hwnd)`.
- On `WM_DESTROY` (`2` in `src/wndproc.rs`): call `s.suspend_minimal_hotkey(hwnd)` to cleanly unregister.
- **Auto minimal mode bug fixes (`src/cover.rs`, `src/state/layout.rs`):**
  - Offset left/right `14 pt` cover sample strips outside visible Island side bubbles (+ `4 pt` margin) via `cover_strip_bounds` so Windows 10/11 DWM `BitBlt` never self-captures Wisp's own side bubbles.
  - Reset `cover_w` to `col_base_w()` when collapsed lyrics are not active (`effective_cover_width`) so a past long lyric line cannot trap the notch in Minimal mode after music stops/pauses.
  - Skip Wisp's own `SettingsWindow`, skip `is_topmost_ignored_class` shell windows (continuing Z-order walk behind them), and use `visible_window_rect` (DWM extended frame bounds) in `covers_window`.
- **Settings → Notch 5-row `BEHAVIOR` card (`src/settings_win.rs`):** splits the card into 5 rows (`NOTCH_SWITCH_CARD_Y = 180.`, `NOTCH_SWITCH_ROW_H = 42.`, `SETTING_ROWS` length 8): `Open on hover`, `Minimal mode`, `Auto minimal mode`, `Lyrics when closed`, `Notification popups` — fitting inside `SET_WIN_H = 420.` with footer at `y = 398.`.
- **Hotkey target:** `WM_HOTKEY` (`HOTKEY_ID_MINIMAL`) toggles `tray::item::MINIMAL_MANUAL` (`settings.minimal_mode`), instantly shrinking/restoring the notch without altering `settings.minimal_when_covering`; turning manual `Minimal mode` OFF when `Auto minimal mode` is ON arms one-shot `cover_immediate` so Auto minimal takes over smoothly if content is behind the notch.
- On `WM_HOTKEY` (`0x0312` in `src/wndproc.rs`, when `w as i32 == HOTKEY_ID_MINIMAL`):
  - Ignore if `s.smoke || s.settings_win.is_recording_hotkey()`.
  - Call `s.change_setting(hwnd, tray::item::MINIMAL)` and, if `s.settings_win.is_open()`, call `s.settings_win.request_paint()`.

### 3. Settings → General `SHORTCUTS` Card & Recorder (`src/settings_win.rs`)
- Geometry inside `SettingsSection::General` (`SET_WIN_H = 420.`, `CONTENT_W = 412.`):
  - Existing `SYSTEM & DISPLAY` card ends at `SWITCH_CARD_Y + 3 * SWITCH_ROW_H = 282.`.
  - `"SHORTCUTS"` label at `y = 298.` (height `14.`).
  - Shortcuts card at `SHORTCUT_CARD_Y = 316.`, height `SHORTCUT_ROW_H = 54.` (ends at `370.`).
  - Row content *(design call: fixed `134 pt` pill + concise left subtitle + full-width footer status line so nothing clips even for `"Ctrl+Alt+Shift+Space"`)*:
    - Left (`CONTENT_X + 14.`, width `208 pt`): title `"Toggle Minimal mode"` + subtitle `"Global on/off shortcut"`.
    - Right: fixed clickable shortcut pill (`HIT_HOTKEY_MINIMAL`, `134×28 pt`) showing `"Ctrl+Alt+M"`, `"Not set"` (in `TERTIARY`), or `"Press keys…"` (with `BLUE` focus background while recording), plus a compact `24×24 pt` `×` clear button (`HIT_HOTKEY_CLEAR`, `6 pt` gap) to its right when `minimal_hotkey.is_some()` and not recording.
  - Full-width (`CONTENT_W = 412 pt`) footer status line below the card at `y = SHORTCUT_CARD_Y + SHORTCUT_ROW_H + 10.` (`380.`, matching Settings → Notch's footer idiom):
    - Normal: `"Changes save automatically."` (`TERTIARY`)
    - Recording: `"Press Ctrl or Alt + a key · Esc to cancel · Backspace to clear"` (`SECONDARY`)
    - Invalid chord while recording: `"Use Ctrl or Alt with a letter, number, or F-key."` (`WHITE`)
    - OS registration conflict: `"Shortcut is already in use by another app."` (`WHITE`)
- Recording lifecycle in `SettingsWindow`:
  - `recording_hotkey: bool`, `hotkey_error: Option<&'static str>`, plus smooth hover springs (`hotkey_hover`, `hotkey_clear_hover`).
  - Clicking `HIT_HOTKEY_MINIMAL`: toggles recording on -> calls `state.suspend_minimal_hotkey(state.main_hwnd)`, clears `hotkey_error`, repaints. Clicking it again cancels recording and restores registration.
  - Clicking `HIT_HOTKEY_CLEAR`: sets `state.settings.minimal_hotkey = None`, calls `state.sync_minimal_hotkey(state.main_hwnd)`, saves `settings.txt`, clears `hotkey_error`, repaints.
  - In `settings_proc`:
    - `0x0100 | 0x0104` (`WM_KEYDOWN` / `WM_SYSKEYDOWN`) while `recording_hotkey`:
      - Read live modifier state via `GetKeyState(0x11) < 0` (`Ctrl`), `GetKeyState(0x12) < 0` (`Alt`), `GetKeyState(0x10) < 0` (`Shift`).
      - Pass `(mods, w as u32)` to `key_from_recording`:
        - `IgnoreModifierOnly`: return `0` (suppresses Alt beep, keeps waiting).
        - `Cancel` (`Esc` without Ctrl/Alt): stop recording, re-register previous hotkey via `sync_minimal_hotkey`, return `0` (does NOT close Settings!).
        - `Clear` (`Backspace`/`Delete` without Ctrl/Alt): clear `minimal_hotkey = None`, sync & save, stop recording, return `0`.
        - `Invalid` (unmodified key, Shift-only key, unsupported key, or `Alt+F4`): show `"Use Ctrl or Alt with a letter, number, or F-key"` (keeping recording active so user can press a valid chord right away — except `Alt+F4` cancels cleanly), return `0`.
        - `Accept(hk)`: attempt registering `hk` on `state.main_hwnd`; on success save `state.settings.minimal_hotkey = Some(hk)` + `save()`, clear error, stop recording; on OS conflict (`RegisterHotKey == 0`) keep previous `state.settings.minimal_hotkey`, re-register it via `sync_minimal_hotkey`, set `hotkey_error = Some("Shortcut is already in use by another app")`, stop recording. Return `0`.
    - Switching sidebar section, clicking outside the pill, hiding Settings, or `WM_ACTIVATE` (`0x0006`, `w & 0xffff == 0`, window loses focus): cancel recording and call `state.sync_minimal_hotkey(state.main_hwnd)` so the user is never left with an unregistered hotkey.
- Update `General` subtitle copy to `"Clock format, motion preference, startup, and shortcuts."`.

## What's Left to the Builder

- Exact hit-code numeric values (`HIT_HOTKEY_MINIMAL`, `HIT_HOTKEY_CLEAR`) and exact pill width/padding constants inside `src/settings_win.rs` (must stay cleanly inside `CONTENT_X..CONTENT_X+CONTENT_W` and `SHORTCUT_CARD_Y..SET_WIN_H - 12.`).
- Exact unit test helper structure in `src/settings.rs`, `src/settings_win.rs`, and `src/tests.rs`.
- Docs updates (`docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md` if appropriate, `UNRELEASED.md`).
