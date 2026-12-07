# Lightweight Windows Installer & Single-Instance Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship a lightweight per-user Inno Setup 6 Windows x64 installer (`Wisp-<version>-windows-x64-setup.exe`) that installs into `%LOCALAPPDATA%\Wisp\wisp.exe` while keeping future updates 100% in-app (with synced Windows `DisplayVersion`), and add single-instance protection so duplicate launches reveal the running notch instead of spawning a second instance.

**Architecture:** Rust handles runtime single-instance enforcement (`Local\WispNotchSingleInstance` mutex + `WM_WISP_ACTIVATE` window ping) and best-effort `DisplayVersion` registry synchronization when running from an Inno-installed location. Inno Setup 6.7.4 (`installer/wisp.iss`, bootstrapped via SHA-256-verified `scripts/install-inno.ps1`) packages the non-elevated per-user installer and cleans up updater/autostart artifacts on uninstall, verified end-to-end on `windows-latest` in `.github/workflows/rust.yml` and published alongside the portable ZIP in `.github/workflows/release.yml`.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`, raw Win32 FFI, zero new crates), Inno Setup 6.7.4 (`iscc.exe`, Pascal Script `[Code]`), PowerShell (`windows-latest` GitHub Actions).

**Spec:** `docs/superpowers/specs/2026-12-07-installer-and-single-instance-design.md`

## Global Constraints

- Windows-only Rust Win32 app (`stable-x86_64-pc-windows-gnu`); zero new Rust crate dependencies.
- Never weaken `src/updater.rs` checks (HTTPS + official URL pinning, manifest version/size/SHA-256, x64 PE validation, `wisp.exe` destination verification).
- Single version source of truth: `Cargo.toml` drives `build.rs` and `iscc.exe` defines (`/DAppVersion`, `/DOutputVersion`, `/DAppNumericVersion`); no hardcoded version in `installer/wisp.iss`.
- Hotfix mapping: Cargo `X.Y.Z+hf` -> `AppVersion=X.Y.Z+hf`, `OutputVersion=X.Y.Zhf`, `AppNumericVersion=X.Y.Z.1`; stable `X.Y.Z` -> `AppVersion=X.Y.Z`, `OutputVersion=X.Y.Z`, `AppNumericVersion=X.Y.Z.0`.
- Per-user install only (`PrivilegesRequired=lowest`, `DefaultDirName={localappdata}\Wisp`, `DisableDirPage=yes`, `DisableProgramGroupPage=yes`, `CloseApplications=no`).
- Pinned Inno Setup 6.7.4 installer URL `https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe` verified against SHA-256 `a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c`.
- Never force-kill `wisp.exe` (`TerminateProcess` / `taskkill /F`) in installer or uninstaller; abort cleanly after 3 s graceful `WM_CLOSE` wait.
- Never silently delete `%APPDATA%\Wisp`; ask interactively with default **No**, and always preserve in silent mode.
- Branch off `dev` (`feat/installer-and-single-instance`), PR into `dev`, end commit messages with `Co-Authored-By: Antigravity <noreply@google.com>`.

## Review Focus

- Second launch while Wisp is hidden/click-through in `FullscreenMode::Borderless` or `FullscreenMode::Exclusive` must NOT expand or steal topmost over the game -> tested in Task 1 (`second_instance_activate_respects_fullscreen_and_existing_expansion`).
- Second launch while the notch is already manually expanded must NOT arm a 3-second `alert_until` auto-collapse timer -> tested in Task 1 (`second_instance_activate_respects_fullscreen_and_existing_expansion`).
- `InstallLocation` comparison with trailing slashes (`...\Wisp\`), mixed drive/path case (`c:\...`), extended `\\?\` prefix, or sibling prefix directory (`...\Wisp-portable\wisp.exe`) must match exact directory only -> tested in Task 2 (`install_location_matching_handles_slashes_case_prefix_and_siblings`).
- Uninstaller autostart cleanup must remove `HKCU\...\Run\Wisp` whether enabled by the installer or later via Wisp Settings (quoted or unquoted), while leaving a `Run\Wisp` entry pointing to a different portable folder intact -> tested in Task 4 CI verification.
- Hotfix version strings (`0.3.1+hf` vs `0.3.1hf` vs `0.3.1.1`) must stay consistent between `DisplayVersion` (`0.3.1+hf`), `sync_installed_version()`, and setup filename (`Wisp-0.3.1hf-windows-x64-setup.exe`) -> tested in Task 2 (`sync_display_version_predicate_handles_hotfix_and_noop`) and verified in Task 4.

---

### Task 1: Single-Instance Guard & Second-Launch Reveal

**Files:**
- Modify: `src/win32.rs:185-195,253-270` (add Win32 FFI + `SINGLE_INSTANCE_MUTEX` + `SingleInstanceGuard` + `should_enforce_single_instance`)
- Modify: `src/wndproc.rs:1-60` (add `WM_WISP_ACTIVATE`, handle message in `procedure`)
- Modify: `src/state/settings_shelf.rs` (or `src/state/layout.rs`) (add `State::handle_second_instance_activate(&mut self, hwnd: Hwnd, now: Instant) -> bool`)
- Modify: `src/main.rs:260-360` (acquire `SingleInstanceGuard` after `updater::helper_mode()` when `should_enforce_single_instance` is true; keep guard alive for `main()`)
- Test: `src/tests.rs`

**Interfaces:**
- Consumes: `crate::wide`, `crate::win32::{CloseHandle, PostMessageW, InvalidateRect}`, `crate::cover::{FullscreenMode, restore_topmost}`
- Produces:
  - `pub(crate) const SINGLE_INSTANCE_MUTEX: &str = "Local\\WispNotchSingleInstance";` (`src/win32.rs`)
  - `pub(crate) const WM_WISP_ACTIVATE: u32 = 0x800B;` (`src/wndproc.rs`)
  - `pub(crate) fn should_enforce_single_instance<I, S>(args: I) -> bool where I: IntoIterator<Item = S>, S: AsRef<str>` (`src/win32.rs`)
  - `pub(crate) struct SingleInstanceGuard(Handle);` with `pub(crate) fn acquire_single_instance() -> Option<SingleInstanceGuard>` (`src/win32.rs` — returns `None` only when `ERROR_ALREADY_EXISTS`, after pinging existing `WispNotch` window with `WM_WISP_ACTIVATE`; fail-open `Some(SingleInstanceGuard(null_mut()))` if `CreateMutexW` returns null)
  - `pub(crate) unsafe fn handle_second_instance_activate(&mut self, hwnd: Hwnd, now: std::time::Instant) -> bool` on `State` (`src/state/layout.rs`)

- [ ] **Step 1: Write the failing unit tests in `src/tests.rs`**

Add two tests to `src/tests.rs`:
1. `single_instance_policy_skips_smoke_and_helper_modes`:
   - `assert!(should_enforce_single_instance(["wisp.exe"]))`
   - `assert!(should_enforce_single_instance(["wisp.exe", "--update-health", "C:\\tmp\\started.ok"]))`
   - `assert!(!should_enforce_single_instance(["wisp.exe", "--smoke-test"]))`
   - `assert!(!should_enforce_single_instance(["wisp.exe", "--apply-update", "a", "b", "1"]))`
2. `second_instance_activate_respects_fullscreen_and_existing_expansion`:
   - Build a test `State` (`State::new(null_mut(), true, null_mut())`, `now = Instant::now()`).
   - When `fullscreen_mode = FullscreenMode::Exclusive` or `FullscreenMode::Borderless`: `handle_second_instance_activate(null_mut(), now)` returns `false`, `expanded` stays `false`, `alert_until` stays `None`.
   - When `fullscreen_mode = FullscreenMode::None`, `expanded = false`, `minimal = true`: returns `true`, sets `expanded = true`, clears `minimal = false`, sets `alert_until = Some(now + Duration::from_secs(3))`, sets `pace == PACE_MOTION`.
   - When `fullscreen_mode = FullscreenMode::None`, `expanded = true`, `alert_until = None` (user already has notch open): returns `true`, keeps `expanded = true`, and keeps `alert_until == None` (does not auto-collapse a manually opened notch).
   - When `fullscreen_mode = FullscreenMode::None`, `expanded = true`, `alert_until = Some(now + Duration::from_secs(5))` (e.g., Pomodoro alert): returns `true` and preserves the longer `alert_until` (`>= now + Duration::from_secs(5)`).

- [ ] **Step 2: Run cross-compile test check to confirm it fails before implementation**

Run: `cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: FAIL with unresolved symbols `should_enforce_single_instance` and `handle_second_instance_activate`.

- [ ] **Step 3: Implement Win32 FFI & `SingleInstanceGuard` in `src/win32.rs`**

- Add `pub(crate) fn FindWindowW(class: *const u16, title: *const u16) -> Hwnd;` to the `user32` extern block.
- Add `pub(crate) fn CreateMutexW(security: *mut c_void, initial_owner: i32, name: *const u16) -> Handle;` and `pub(crate) fn GetLastError() -> u32;` to the `kernel32` extern block.
- Add `SINGLE_INSTANCE_MUTEX`, `should_enforce_single_instance`, `SingleInstanceGuard` (closing non-null handle in `Drop`), and `acquire_single_instance()`:
  - Calls `CreateMutexW(null_mut(), 0, wide(SINGLE_INSTANCE_MUTEX).as_ptr())`.
  - If handle is null: logs warning via `diagnostics::error("app", ...)` and returns `Some(SingleInstanceGuard(null_mut()))` (fail-open).
  - If `GetLastError() == 183` (`ERROR_ALREADY_EXISTS`): closes handle, looks up `FindWindowW(wide("WispNotch").as_ptr(), std::ptr::null())`, posts `PostMessageW(existing, WM_WISP_ACTIVATE, 0, 0)` when non-null, logs `diagnostics::info("app", "Another Wisp instance is already running; activated existing window")`, and returns `None`.
  - Otherwise returns `Some(SingleInstanceGuard(handle))`.

- [ ] **Step 4: Implement `WM_WISP_ACTIVATE` and `State::handle_second_instance_activate`**

- In `src/state/layout.rs`, implement `State::handle_second_instance_activate(&mut self, hwnd: Hwnd, now: std::time::Instant) -> bool`:
  - Returns `false` if `self.fullscreen_mode != FullscreenMode::None`.
  - If `!hwnd.is_null()`, calls `restore_topmost(hwnd, self.settings_win.hwnd())`.
  - If `!self.expanded`: sets `self.minimal = false`, `self.expanded = true`, sets `self.alert_until = Some(now + std::time::Duration::from_secs(3))`, and calls `self.layout(hwnd)` when `!hwnd.is_null()`.
  - Calls `self.wake_motion()`, and if `!hwnd.is_null()`, calls `InvalidateRect(hwnd, std::ptr::null(), 0)`.
  - Returns `true`.
- In `src/wndproc.rs`:
  - Define `pub(crate) const WM_WISP_ACTIVATE: u32 = 0x800B;`.
  - Handle `WM_WISP_ACTIVATE` in `procedure` (right beside `WM_SETTINGS_IMPORT_BG` / `WM_QUICK_BROWSE` or in the main `match msg` block) by calling `s.handle_second_instance_activate(hwnd, std::time::Instant::now())` and returning `0`.
- In `src/main.rs`:
  - Right after `if updater::helper_mode() { return; }`, compute `let smoke = std::env::args().any(|a| a == "--smoke-test");` and `let _single_instance = if should_enforce_single_instance(std::env::args()) { match acquire_single_instance() { Some(g) => Some(g), None => return } } else { None };` so the guard stays alive until `main()` returns after `tasks::flush_data_writes()`. Pass `smoke` into `State::new(hwnd, smoke, drop_target)`.

- [ ] **Step 5: Verify compilation and formatting**

Run: `cargo fmt --check && cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: PASS with zero errors (no new warnings).

- [ ] **Step 6: Commit Task 1**

```bash
git add src/win32.rs src/state/layout.rs src/wndproc.rs src/main.rs src/tests.rs
git commit -m "feat(app): enforce single instance and reveal running notch on relaunch

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Installed Version Sync (`DisplayVersion`) in `src/settings.rs`

**Files:**
- Modify: `src/settings.rs:213-265` and `#[cfg(test)] mod tests`
- Modify: `src/main.rs:345-356` (call `settings::sync_installed_version()` once on startup when `!smoke`)

**Interfaces:**
- Consumes: `src/settings.rs` Win32 registry FFI (`RegGetValueW`, `RegSetKeyValueW`, `current_user`), `crate::wide`, `env!("CARGO_PKG_VERSION")`
- Produces:
  - `pub(crate) const UNINSTALL_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\kexlyu24.Wisp_is1";` (`src/settings.rs`)
  - `pub(crate) fn install_location_matches_exe(install_loc: &str, exe_path: &std::path::Path) -> bool` (`src/settings.rs`)
  - `pub(crate) fn should_sync_display_version(install_loc: &str, exe_path: &std::path::Path, current_display: Option<&str>, target_version: &str) -> bool` (`src/settings.rs`)
  - `pub fn sync_installed_version()` (`src/settings.rs`)

- [ ] **Step 1: Write the failing unit tests in `src/settings.rs`**

Add two tests to `src/settings.rs`:
1. `install_location_matching_handles_slashes_case_prefix_and_siblings`:
   - Matches trailing backslash and case differences: `install_location_matches_exe(r"C:\Users\Alex\AppData\Local\Wisp\", Path::new(r"c:\users\alex\appdata\local\wisp\wisp.exe")) == true`
   - Matches extended-length prefix on exe path: `install_location_matches_exe(r"C:\Users\Alex\AppData\Local\Wisp\", Path::new(r"\\?\C:\Users\Alex\AppData\Local\Wisp\wisp.exe")) == true`
   - Matches without trailing slash: `install_location_matches_exe(r"C:\Users\Alex\AppData\Local\Wisp", Path::new(r"C:\Users\Alex\AppData\Local\Wisp\wisp.exe")) == true`
   - Rejects sibling prefix directory: `install_location_matches_exe(r"C:\Users\Alex\AppData\Local\Wisp\", Path::new(r"C:\Users\Alex\AppData\Local\Wisp-portable\wisp.exe")) == false`
   - Rejects nested subdirectory: `install_location_matches_exe(r"C:\Users\Alex\AppData\Local\Wisp\", Path::new(r"C:\Users\Alex\AppData\Local\Wisp\sub\wisp.exe")) == false`
   - Rejects empty install location: `install_location_matches_exe("", Path::new(r"C:\Users\Alex\AppData\Local\Wisp\wisp.exe")) == false`
2. `sync_display_version_predicate_handles_hotfix_and_noop`:
   - Matching path + outdated version (`Some("0.3.0")` -> `"0.3.1"`): returns `true`.
   - Matching path + missing `DisplayVersion` (`None` -> `"0.3.1"`): returns `true`.
   - Matching path + already matching version (`Some("0.3.1")` -> `"0.3.1"`, and hotfix `Some("0.3.1+hf")` -> `"0.3.1+hf"`): returns `false`.
   - Matching path + hotfix upgrade (`Some("0.3.1")` -> `"0.3.1+hf"`): returns `true`.
   - Non-matching portable path (`r"D:\Portable\Wisp\wisp.exe"`): returns `false` even when version differs.

- [ ] **Step 2: Run cross-compile test check to confirm it fails**

Run: `cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: FAIL with unresolved `install_location_matches_exe` and `should_sync_display_version`.

- [ ] **Step 3: Implement `sync_installed_version()` and pure helpers in `src/settings.rs`, and wire in `src/main.rs`**

- Add `UNINSTALL_SUBKEY`, `normalize_dir_key` (strips leading `\\?\`, converts `/` to `\`, trims trailing `\`, ASCII-lowercases), `install_location_matches_exe`, `should_sync_display_version`, a small `read_hkcu_string(subkey: &str, value_name: &str) -> Option<String>` helper using `RegGetValueW(..., 0x2, ...)`, and `pub fn sync_installed_version()` (reads `InstallLocation`, reads `DisplayVersion`, writes `DisplayVersion = env!("CARGO_PKG_VERSION")` via `RegSetKeyValueW` only when `should_sync_display_version(...)` is true).
- Note on Linux host vs Windows `Path::parent()`: `install_location_matches_exe` should split the parent directory cleanly on both `\` and `/` so unit tests work consistently even if ever evaluated cross-platform, while `sync_installed_version` uses `std::env::current_exe()`.
- In `src/main.rs`, right after `updater::health_ready();`, call `if !smoke { settings::sync_installed_version(); }`.

- [ ] **Step 4: Verify compilation and formatting**

Run: `cargo fmt --check && cargo test --no-run --target x86_64-pc-windows-gnu`
Expected: PASS with zero errors.

- [ ] **Step 5: Commit Task 2**

```bash
git add src/settings.rs src/main.rs
git commit -m "feat(settings): sync Installed Apps DisplayVersion after in-app updates

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 3: Inno Setup 6 Installer (`installer/wisp.iss`) & Bootstrap (`scripts/install-inno.ps1`)

**Files:**
- Create: `installer/wisp.iss`
- Create: `scripts/install-inno.ps1`

**Interfaces:**
- Consumes:
  - `SINGLE_INSTANCE_MUTEX` (`Local\WispNotchSingleInstance`) from Task 1
  - `UNINSTALL_SUBKEY` (`kexlyu24.Wisp_is1` derived from `AppId=kexlyu24.Wisp`) from Task 2
  - `src/settings.rs` startup registry value (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Wisp` = `"""{app}\wisp.exe"""`)
  - Window class name `"WispNotch"` (`src/main.rs:282`) and `WM_CLOSE` (`$0010`)
  - Assets: `assets/icons/wisp.ico`, `dist/README-TESTER.txt`, `LICENSE`, `assets/fonts/Inter-LICENSE.txt`
- Produces:
  - `installer/wisp.iss` accepting `/DAppVersion`, `/DOutputVersion`, `/DAppNumericVersion`, `/DExePath`, `/DOutDir`
  - `scripts/install-inno.ps1` returning the path to `ISCC.exe` after downloading/verifying pinned `innosetup-6.7.4.exe`

- [ ] **Step 1: Create `scripts/install-inno.ps1`**

Implement a concise PowerShell script that:
1. Checks if `ISCC.exe` already exists in `$env:RUNNER_TEMP\inno\ISCC.exe` (or `Get-Command iscc` if version >= 6.3, or simply always pins `$env:RUNNER_TEMP\inno\ISCC.exe` for reproducible builds).
2. Downloads `https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe` to `$env:RUNNER_TEMP\innosetup-6.7.4.exe`.
3. Verifies `(Get-FileHash ... -Algorithm SHA256).Hash` equals `A549929319F9120716677C685535CA4671E4B937B5FDC87E2585F32D8EB30E8C` (throws and deletes file on mismatch).
4. Runs `Start-Process` with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /DIR="$env:RUNNER_TEMP\inno"` and waits for exit code `0`.
5. Verifies `$env:RUNNER_TEMP\inno\ISCC.exe` exists and outputs its path on stdout (logging messages via `Write-Host` so callers capture cleanly via `$(pwsh -File scripts/install-inno.ps1)`).

- [ ] **Step 2: Create `installer/wisp.iss`**

Implement Inno Setup 6 script with:
- Preprocessor defaults (`#ifndef AppVersion`, `#ifndef OutputVersion`, `#ifndef AppNumericVersion`, `#ifndef ExePath`, `#ifndef OutDir`) so local runs work seamlessly while CI passes exact Cargo-derived values.
- `[Setup]`:
  - `AppId=kexlyu24.Wisp`
  - `AppName=Wisp`, `AppVersion={#AppVersion}`, `AppVerName=Wisp {#AppVersion}`, `VersionInfoVersion={#AppNumericVersion}`
  - `AppPublisher=kexlyu24`, `AppPublisherURL=https://github.com/kexlyu24/wisp`, `AppSupportURL=https://github.com/kexlyu24/wisp/issues`, `AppUpdatesURL=https://github.com/kexlyu24/wisp/releases`
  - `ArchitecturesAllowed=x64compatible`, `ArchitecturesInstallIn64BitMode=x64compatible`
  - `PrivilegesRequired=lowest`
  - `DefaultDirName={localappdata}\Wisp`
  - `DisableDirPage=yes`, `DefaultGroupName=Wisp`, `DisableProgramGroupPage=yes`
  - `CloseApplications=no`
  - `WizardStyle=modern`, `Compression=lzma2/ultra64`, `SolidCompression=yes`
  - `OutputDir={#OutDir}`, `OutputBaseFilename=Wisp-{#OutputVersion}-windows-x64-setup`
  - `SetupIconFile=..\assets\icons\wisp.ico`, `UninstallDisplayIcon={app}\wisp.exe`, `UninstallDisplayName=Wisp`
- `[Tasks]`:
  - `Name: "autostart"; Description: "Start Wisp when Windows starts"; GroupDescription: "Startup:"` (checked by default)
  - `Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked`
- `[Files]`:
  - `Source: "{#ExePath}"; DestDir: "{app}"; DestName: "wisp.exe"; Flags: ignoreversion`
  - `Source: "..\dist\README-TESTER.txt"; DestDir: "{app}"; DestName: "README.txt"; Flags: ignoreversion`
  - `Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion`
  - `Source: "..\assets\fonts\Inter-LICENSE.txt"; DestDir: "{app}"; DestName: "Inter-LICENSE.txt"; Flags: ignoreversion`
- `[Icons]`:
  - `Name: "{userprograms}\Wisp\Wisp"; Filename: "{app}\wisp.exe"`
  - `Name: "{userdesktop}\Wisp"; Filename: "{app}\wisp.exe"; Tasks: desktopicon`
- `[Registry]`:
  - `Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Wisp"; ValueData: """{app}\wisp.exe"""; Tasks: autostart` (uninstall deletion handled smartly in `[Code]` so both installer-enabled and Settings-enabled autostart get cleaned without touching unrelated portable installs)
- `[Run]`:
  - `Filename: "{app}\wisp.exe"; Description: "Launch Wisp"; Flags: nowait postinstall skipifsilent`
- `[UninstallDelete]`:
  - `Type: files; Name: "{app}\.wisp-updater-*.exe"`
  - `Type: files; Name: "{app}\.wisp-new-*.exe"`
  - `Type: files; Name: "{app}\wisp-backup-*.exe"`
  - `Type: dirifempty; Name: "{app}"`
- `[Code]`:
  - `CloseRunningWisp(): Boolean`: polls up to 30 × 100 ms posting `WM_CLOSE` (`$0010`) to `FindWindowByClassName('WispNotch')` until `Wnd = 0` and `not CheckForMutexes('Local\WispNotchSingleInstance')`.
  - `PrepareToInstall(var NeedsRestart: Boolean): String`: calls `CloseRunningWisp()`; if `False`, returns `'Wisp is still running. Close any open Wisp dialog or quit Wisp from the tray, then run setup again.'`.
  - `CleanupAutostartIfOwned()`: reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Wisp`, trims surrounding `"` and whitespace, compares case-insensitively to `ExpandConstant('{app}\wisp.exe')`, and deletes the value only if equal.
  - `CurUninstallStepChanged(CurUninstallStep: TUninstallStep)`:
    - On `usUninstall`: if `not CloseRunningWisp()`, shows `MsgBox` when `not UninstallSilent` and calls `Abort`.
    - On `usPostUninstall`: calls `CleanupAutostartIfOwned()`; then if `not UninstallSilent` and `DirExists(ExpandConstant('{userappdata}\Wisp'))`, prompts `MsgBox('Also remove your saved Wisp settings, to-dos, calendar events, shortcuts, and file shelf?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES` -> `DelTree(..., True, True, True)`.

- [ ] **Step 3: Run static consistency checks locally**

Run a shell verification checking:
- Every relative source file referenced in `installer/wisp.iss` (`assets/icons/wisp.ico`, `dist/README-TESTER.txt`, `LICENSE`, `assets/fonts/Inter-LICENSE.txt`) exists in repo.
- `AppId=kexlyu24.Wisp` matches `UNINSTALL_SUBKEY` in `src/settings.rs` (`kexlyu24.Wisp_is1`).
- `Local\WispNotchSingleInstance` matches `SINGLE_INSTANCE_MUTEX` in `src/win32.rs`.
- `WispNotch` matches `src/main.rs`.
Expected: All assertions pass.

- [ ] **Step 4: Commit Task 3**

```bash
git add installer/wisp.iss scripts/install-inno.ps1
git commit -m "feat(installer): add Inno Setup 6 per-user installer and CI bootstrap

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 4: Wire Installer Build & End-to-End Verification into CI and Release Workflows

**Files:**
- Modify: `.github/workflows/rust.yml:80-97`
- Modify: `.github/workflows/release.yml:55-89`

**Interfaces:**
- Consumes: `scripts/install-inno.ps1`, `installer/wisp.iss`, `target/release/wisp.exe`, `Cargo.toml` version
- Produces:
  - CI verification of installer compilation, silent install, file + registry checks, owned vs unrelated `Run\Wisp` uninstall cleanup, and silent uninstall removal in `.github/workflows/rust.yml` + `wisp-installer` artifact
  - Release asset `Wisp-<version>-windows-x64-setup.exe` in `.github/workflows/release.yml`

- [ ] **Step 1: Update `.github/workflows/rust.yml`**

Add after `Smoke test`:
1. `Build and verify installer` step (PowerShell):
   - Reads `$cargo` from `Cargo.toml`, computes `$outVer = $cargo -replace '\+hf$', 'hf'`, computes `$revision` (`1` if `+hf`, else `0`) and `$numeric = "$(($cargo -split '\+')[0]).$revision"`.
   - Runs `$iscc = (& pwsh -NoProfile -File scripts/install-inno.ps1 | Select-Object -Last 1).Trim()`.
   - Compiles `installer/wisp.iss` with `/Q`, `/DAppVersion=$cargo`, `/DOutputVersion=$outVer`, `/DAppNumericVersion=$numeric`, `/DExePath="$PWD\target\release\wisp.exe"`, `/DOutDir="$PWD\out"`.
   - Verifies `out/Wisp-$outVer-windows-x64-setup.exe` exists and is non-empty.
   - Runs end-to-end silent install into `$testDir = Join-Path $env:RUNNER_TEMP 'wisp-install-test'` (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="$testDir" /TASKS=""`).
   - Asserts `wisp.exe`, `README.txt`, `LICENSE.txt`, `Inter-LICENSE.txt`, and `unins000.exe` exist in `$testDir`.
   - Asserts `HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\kexlyu24.Wisp_is1` has `DisplayVersion -ceq $cargo` and normalized `InstallLocation` matches `$testDir`.
   - Simulates a Settings-enabled autostart entry (`HKCU:\Software\Microsoft\Windows\CurrentVersion\Run\Wisp = "`"$testDir\wisp.exe`""`) and a leftover updater backup file (`wisp-backup-1234.exe`) inside `$testDir`.
   - Runs `"$testDir\unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART` (waiting for completion) and asserts:
     - `$testDir` no longer exists (including `wisp-backup-1234.exe` cleaned),
     - `HKCU:\...\Uninstall\kexlyu24.Wisp_is1` no longer exists,
     - `HKCU:\...\Run\Wisp` was cleanly removed.
   - Runs a second quick silent install + uninstall pass with `HKCU:\...\Run\Wisp` pointing to an unrelated portable path (`'"C:\Portable\Wisp\wisp.exe"'`) and asserts `Run\Wisp` is preserved intact after uninstall (then removes the synthetic test value).
2. Add `Upload installer artifact` step (`actions/upload-artifact@v4`, `name: wisp-installer`, path `out/Wisp-*-windows-x64-setup.exe`, `retention-days: 7`).

- [ ] **Step 2: Update `.github/workflows/release.yml`**

In `Package`:
- Read `$cargo` from `Cargo.toml`, compute `$numeric` (`X.Y.Z.0` / `X.Y.Z.1`).
- Run `scripts/install-inno.ps1` and compile `installer/wisp.iss` with `/DAppVersion=$cargo`, `/DOutputVersion=$env:VERSION`, `/DAppNumericVersion=$numeric`, `/DExePath="$PWD\target\release\wisp.exe"`, `/DOutDir="$PWD\out"` producing `out/Wisp-$env:VERSION-windows-x64-setup.exe`.
- Add `out/Wisp-$env:VERSION-windows-x64-setup.exe` to `Get-FileHash` output.
In `Draft the GitHub Release`:
- Add `"out/Wisp-$env:VERSION-windows-x64-setup.exe"` to `$assets` alongside the ZIP, bare exe, and (for stable tags) `wisp-update.json`.

- [ ] **Step 3: Validate YAML syntax locally**

Run: `python3 -c "import yaml; [yaml.safe_load(open(p)) for p in ['.github/workflows/rust.yml', '.github/workflows/release.yml']]; print('YAML OK')"`
Expected: `YAML OK`.

- [ ] **Step 4: Commit Task 4**

```bash
git add .github/workflows/rust.yml .github/workflows/release.yml
git commit -m "ci(installer): build, verify, and publish Inno Setup installer in workflows

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 5: Documentation Updates & Full Verification

**Files:**
- Modify: `README.md` (update `## Install` with Setup installer as primary option + portable ZIP option, emoji-free)
- Modify: `docs/BEHAVIOR.md` (document single-instance launch behavior and installer/uninstaller + `DisplayVersion` sync)
- Modify: `docs/UPDATES.md` (note installer copies self-update in-app and keep `DisplayVersion` synced)
- Modify: `CLAUDE.md` (note `installer/wisp.iss`, `scripts/install-inno.ps1`, single-instance mutex, CI installer verification)
- Modify: `CONTEXT.md` (note installer + single-instance in build/release table)
- Modify: `dist/README-TESTER.txt` (mention installer vs portable & single-instance briefly)
- Modify: `UNRELEASED.md` (git-ignored; add Indonesian entry for this feature)

**Interfaces:**
- Consumes: Final behavior and paths from Tasks 1–4.

- [ ] **Step 1: Update documentation files**

Apply concise, accurate updates to `README.md`, `docs/BEHAVIOR.md`, `docs/UPDATES.md`, `CLAUDE.md`, `CONTEXT.md`, `dist/README-TESTER.txt`, and git-ignored `UNRELEASED.md`.

- [ ] **Step 2: Run full local verification suite**

Run:
```bash
cargo fmt --check
cargo test --locked --no-run --target x86_64-pc-windows-gnu
cargo build --release --locked --target x86_64-pc-windows-gnu
```
Expected: All three commands pass with exit code 0 and zero new compiler warnings.

- [ ] **Step 3: Commit docs**

```bash
git add README.md docs/BEHAVIOR.md docs/UPDATES.md CLAUDE.md CONTEXT.md dist/README-TESTER.txt
git commit -m "docs: document Windows installer and single-instance behavior

Co-Authored-By: Antigravity <noreply@google.com>"
```

- [ ] **Step 4: Push branch, open PR into `dev`, and verify Windows CI green**

Push `feat/installer-and-single-instance`, open PR targeting `dev`, and watch `.github/workflows/rust.yml` on `windows-latest` until all steps pass (`Run tests`, `Build release`, `Verify executable resources`, `Smoke test`, `Build and verify installer`, `Upload wisp.exe artifact`, `Upload installer artifact`).
