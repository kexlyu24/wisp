# Lightweight Windows Installer & Single-Instance Protection

## Intent and Why

Wisp is currently distributed as a portable ZIP (`Wisp-<version>-windows-x64.zip`) and a bare updater binary (`wisp-windows-x64.exe`). That creates three friction points for everyday Windows users:

1. **Broken auto-start & failed updates from Downloads:** Users who launch `wisp-windows-x64.exe` directly or unzip into `Downloads` hit update failures (`src/updater.rs` requires the executable to be named `wisp.exe` in a writable folder) and broken **Start with Windows** entries if they later move or clean up `Downloads`.
2. **No standard install/uninstall path:** Users expect a quick setup wizard with Start Menu integration and a clean entry in Windows **Settings → Installed apps**, while power users still want the portable ZIP option.
3. **Duplicate instances:** Launching `wisp.exe` (or a Start Menu/Desktop shortcut) while Wisp is already running opens a second overlapping notch and duplicate tray icon.

The goal is a lightweight per-user Windows installer (`Wisp-<version>-windows-x64-setup.exe`) that places Wisp cleanly in `%LOCALAPPDATA%\Wisp\wisp.exe`, keeps **all future updates 100% in-app** (one-click HTTPS + SHA-256 without ever needing the installer again), and prevents duplicate instances on any launch.

## Goals, Non-Goals, and Anti-Goals

### Goals
- Provide a lightweight (~2 MB), zero-UAC per-user Windows x64 installer (`installer/wisp.iss`, built with Inno Setup 6) published alongside the portable ZIP in GitHub Releases.
- Install to `%LOCALAPPDATA%\Wisp\wisp.exe` (always user-writable, always named `wisp.exe`), preserving 100% compatibility with Wisp's existing one-click in-app updater without weakening any check in `src/updater.rs`.
- Keep Windows **Installed apps** `DisplayVersion` accurate after subsequent in-app updates (without re-running the installer).
- Prevent duplicate running Wisp instances via a per-session named Win32 mutex; a second launch politely reveals the existing notch and exits immediately.
- Gracefully close any running Wisp instance during reinstall/upgrade or uninstall, and cleanly remove updater artifacts, shortcuts, and stale startup entries on uninstall (optionally asking before deleting `%APPDATA%\Wisp`).
- Verify installer compilation, silent install, registry registration, and silent uninstall automatically in Windows CI (`.github/workflows/rust.yml`).

### Non-Goals
- Authenticode code signing (separate future milestone; installer does not alter signing or claim to eliminate SmartScreen).
- Auto-relocating or self-moving portable copies of `wisp.exe` at runtime.
- Changing Wisp's in-app updater trust model, manifest schema, or asset names (`wisp-windows-x64.exe`, `wisp-update.json`).
- Supporting 32-bit Windows or per-machine (`Program Files`) elevated installs.

### Anti-Goals
- Requiring admin elevation (UAC) during install, uninstall, or in-app updates (would break non-elevated self-update).
- Requiring the user to download or run the installer again for future updates.
- Breaking `--smoke-test` or `--apply-update` when another Wisp instance is running or during update restarts.
- Deleting user data (`%APPDATA%\Wisp`) silently on uninstall.

## Constraints

- **Windows-only Rust Win32 app** (`stable-x86_64-pc-windows-gnu`), zero new Rust crate dependencies required.
- **Installer toolchain:** Inno Setup 6.7.4 (`iscc.exe`, requires ≥ 6.3 for `x64compatible`). Because GitHub's `windows-latest` (`windows-2025`) no longer preinstalls Inno Setup, CI and release workflows download the pinned official JRSoftware release (`innosetup-6.7.4.exe`) from `jrsoftware/issrc`, verify its SHA-256, and install it silently into a temporary runner directory *(builder/design call — keeps `windows-latest` and matches Wisp's HTTPS + SHA-256 supply-chain posture)*.
- **Single source of truth for version:** `Cargo.toml` version drives both `build.rs` PE resources and `iscc.exe` preprocessor defines (`/DAppVersion`, `/DOutputVersion`, `/DAppNumericVersion`); no hardcoded version in `installer/wisp.iss`.
- **Hotfix compatibility:** Must work for both stable versions (`0.3.1` -> `AppVersion=0.3.1`, `OutputVersion=0.3.1`, `AppNumericVersion=0.3.1.0`) and hotfix versions (`0.3.1+hf` / tag `v0.3.1hf` -> `AppVersion=0.3.1+hf`, `OutputVersion=0.3.1hf`, `AppNumericVersion=0.3.1.1`) so `DisplayVersion` matches `Cargo.toml`/PE metadata/`sync_installed_version()` without flapping while the installer filename avoids `+` (matching `Wisp-0.3.1hf-windows-x64.zip`). *(Design call.)*
- **Updater security invariant:** `src/updater.rs` URL pinning, SHA-256, x64 PE validation, and `wisp.exe` destination verification remain untouched.
- **Privacy & clean uninstall:** User data remains in `%APPDATA%\Wisp`; uninstall preserves it unless the user explicitly answers Yes to an interactive confirmation prompt (never deleted in silent mode).

## Approaches

### Installer Approaches Considered
1. **Inno Setup 6 (`installer/wisp.iss`) — Selected:** Produces a ~2 MB LZMA2 per-user setup EXE (`PrivilegesRequired=lowest`) with modern wizard UI, Start Menu/Desktop/Start-with-Windows tasks, clean `Installed apps` registration, and Pascal Script hooks to close running `WispNotch` windows and clean up updater leftovers. Works cleanly with in-app EXE replacement, and the pinned official `innosetup-6.7.4.exe` installs in a few seconds on `windows-latest` with SHA-256 verification.
2. **NSIS:** Similar ~2 MB size, but more error-prone scripting for uninstall edge cases and historically noisier with antivirus heuristics than Inno Setup 6.
3. **WiX / MSI:** Poor fit for in-app self-updates because Windows Installer tracks file hashes and its self-repair feature can conflict after `src/updater.rs` replaces `wisp.exe` in place; heavier CI setup for a single-EXE user app.

### Self-Relocation Approaches Rejected Earlier
- **Copy to `%LOCALAPPDATA%` on "Start with Windows":** Leaves users who run `wisp-windows-x64.exe` without autostart unable to update.
- **Auto-copy & relaunch on every launch:** High antivirus/Windows Defender false-positive risk for an unsigned executable (matches dropper heuristics) and breaks true portable usage.

## Design

### 1. Single-Instance Guard & Second-Launch Reveal (Rust)

- **Mutex name:** `Local\WispNotchSingleInstance` (per-user logon session, so fast user switching / RDP sessions don't block each other).
- **When acquired:** In `src/main.rs` right after `updater::helper_mode()` returns `false`, **skipped** when `--smoke-test` is in `std::env::args()` so CI and local smoke tests never collide with a live Wisp session.
- **How acquired:** Direct Win32 FFI (`CreateMutexW`, `GetLastError`, `CloseHandle`, `FindWindowW` in `src/win32.rs`) wrapped in a small RAII guard struct (`SingleInstanceGuard`) held for the lifetime of `main()` and dropped on normal exit.
  - Note on `--apply-update` restart: `updater::helper_mode()` runs before the guard and spawns the new `wisp.exe --update-health ...` only after `WaitForSingleObject` confirms the old process has exited (Windows releases kernel mutex handles synchronously upon process termination).
  - If `CreateMutexW` returns a non-null handle and `GetLastError() == 183` (`ERROR_ALREADY_EXISTS`):
    1. Close the returned handle immediately.
    2. Look up the existing notch window via `FindWindowW(wide("WispNotch").as_ptr(), null())`.
    3. If found, send `PostMessageW(existing, WM_WISP_ACTIVATE, 0, 0)` where `WM_WISP_ACTIVATE = 0x800B` (next slot after `WM_QUICK_BROWSE = 0x800A` in `src/wndproc.rs`).
    4. Log a brief diagnostic info line and return cleanly from `main()`.
  - If `CreateMutexW` fails (null handle): log a warning and continue starting (fail-open so a broken OS handle never locks the user out).
- **Existing instance reaction (`WM_WISP_ACTIVATE` in `src/wndproc.rs`):**
  - Ignored while `s.fullscreen_mode != FullscreenMode::None` (never disturbs fullscreen games).
  - On normal desktop (`FullscreenMode::None`): calls `restore_topmost(hwnd, s.settings_win.hwnd())`, sets `s.expanded = true` if not already expanded (laying out the window and setting `s.alert_until = Some(now + Duration::from_secs(3))` so it auto-closes smoothly if the user doesn't hover/interact, matching the existing Pomodoro alert pattern), calls `s.wake_motion()`, and invalidates the window. If already expanded, keeps it open without shortening any existing interaction.
- **Pure logic extraction & unit tests:** Extract pure helpers for `should_enforce_single_instance(args)` and `should_update_installed_display_version(install_location, exe_path, current_display_version, target_version)` (below) so both are unit-tested on CI without mutating real Windows state.

### 2. Installed Version Sync for In-App Updates (Rust)

- **Problem:** Once installed via Inno Setup, future updates happen purely through `src/updater.rs` (replacing `wisp.exe` in place). Without syncing, Windows **Settings → Installed apps** would keep displaying the originally installed version forever.
- **Solution (`src/settings.rs`):**
  - Constant `UNINSTALL_SUBKEY = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\kexlyu24.Wisp_is1"`.
  - Add `pub fn sync_installed_version()` called once during startup in `src/main.rs` (skipped in `--smoke-test` mode):
    1. Read `InstallLocation` (`REG_SZ`) from `HKCU\{UNINSTALL_SUBKEY}`. If missing or unreadable, return silently (portable install or dev build — zero registry writes).
    2. Compare normalized `InstallLocation` (trimmed of trailing `\` and `/`, case-insensitive) against `std::env::current_exe()?.parent()`. If they do not match, return silently.
    3. Read `DisplayVersion` (`REG_SZ`). If it already equals `env!("CARGO_PKG_VERSION")`, return silently.
    4. Otherwise write `DisplayVersion = env!("CARGO_PKG_VERSION")` (`REG_SZ`) to `HKCU\{UNINSTALL_SUBKEY}` (best-effort; ignore errors).
  - Pure comparison logic (`install_location_matches_exe(install_loc: &str, exe_path: &Path) -> bool`) unit-tested with trailing slashes, mixed case, and non-matching portable paths.

### 3. Lightweight Per-User Inno Setup 6 Installer (`installer/wisp.iss`)

- **Metadata & identity:**
  - `AppId=kexlyu24.Wisp` (matches `assets/icons/wisp.manifest`, producing `HKCU\...\Uninstall\kexlyu24.Wisp_is1`).
  - `AppName=Wisp`, `AppPublisher=kexlyu24`, `AppPublisherURL` / `AppSupportURL` / `AppUpdatesURL` pointing to `https://github.com/kexlyu24/wisp`.
  - `AppVersion={#AppVersion}` (exact Cargo version, e.g. `0.3.1` or `0.3.1+hf`), `VersionInfoVersion={#AppNumericVersion}` (`0.3.1.0` or `0.3.1.1`), and `OutputBaseFilename=Wisp-{#OutputVersion}-windows-x64-setup` (`0.3.1` or `0.3.1hf`) passed via `iscc` `/D` flags (with safe defaults if run standalone).
  - `SetupIconFile=..\assets\icons\wisp.ico`, `UninstallDisplayIcon={app}\wisp.exe`, `UninstallDisplayName=Wisp`.
- **Architecture & privileges:**
  - `ArchitecturesAllowed=x64compatible`
  - `ArchitecturesInstallIn64BitMode=x64compatible`
  - `PrivilegesRequired=lowest` (no UAC prompt; user-writable install folder).
  - `DefaultDirName={localappdata}\Wisp`
  - `DisableDirPage=yes` *(design call: keeps the interactive wizard to 2 clicks and prevents picking non-writable folders like `C:\Program Files` that would break non-elevated in-app updates, while `/DIR=...` CLI override still works for CI and power users)*.
  - `DefaultGroupName=Wisp`
  - `DisableProgramGroupPage=yes` (keeps the wizard minimal and fast).
  - `CloseApplications=no` (explicit graceful close handled in `[Code]` without redundant Restart Manager dialogs).
  - `WizardStyle=modern`, `Compression=lzma2/ultra64`, `SolidCompression=yes`.
  - Omit `LicenseFile` click-through page to keep install fast, while installing `LICENSE.txt` and `Inter-LICENSE.txt` into `{app}`.
- **Installed files (`{app}` = `%LOCALAPPDATA%\Wisp`):**
  - `wisp.exe` (source passed via `/DExePath=...`, default `..\target\release\wisp.exe`)
  - `README.txt` (from `..\dist\README-TESTER.txt`)
  - `LICENSE.txt` (from `..\LICENSE`)
  - `Inter-LICENSE.txt` (from `..\assets\fonts\Inter-LICENSE.txt`)
- **Tasks & shortcuts:**
  - Start Menu shortcut `{userprograms}\Wisp\Wisp.lnk` (always installed, pointing to `{app}\wisp.exe`).
  - Task `autostart`: `"Start Wisp when Windows starts"` — **checked by default**. Writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Wisp` = `"""{app}\wisp.exe"""` (exact format expected by `src/settings.rs::starts_with_windows()`, so Settings → General immediately reflects it as ON).
  - Task `desktopicon`: `"Create a desktop shortcut"` — **unchecked by default**. Writes `{userdesktop}\Wisp.lnk`.
  - `[Run]` entry: `Filename: "{app}\wisp.exe"; Description: "Launch Wisp"; Flags: nowait postinstall skipifsilent` (checked by default on finish page; skipped automatically during `/VERYSILENT` CI checks).
- **Graceful closing of running Wisp (`[Code]`):**
  - Helper `CloseRunningWisp(): Boolean`: loops up to 30 iterations (3 seconds total), calling `FindWindowByClassName('WispNotch')` and posting `WM_CLOSE` (`$0010`) to every found window, waiting `100 ms` per tick until no `WispNotch` window remains and `not CheckForMutexes('Local\WispNotchSingleInstance')`. Returns `True` when Wisp has exited cleanly, `False` on timeout.
  - **Timeout behavior *(design call)*:** never force-terminate (`TerminateProcess` / `taskkill /F`) — avoids losing pending `tasks::flush_data_writes()` data and avoids AV heuristics on an unsigned installer, while keeping `src/wndproc.rs`'s `modal_dialog_open` guard intact.
    - In `PrepareToInstall` (runs only after the user confirms installation): if `not CloseRunningWisp()`, return a non-empty error string (`'Wisp is still running. Close any open Wisp dialog or quit Wisp from the tray, then run setup again.'`) to abort cleanly.
    - In `CurUninstallStepChanged(usUninstall)` (runs only after the user confirms uninstall): if `not CloseRunningWisp()`, show a clear error `MsgBox` when `not UninstallSilent` and call `Abort`.
- **Clean uninstall:**
  - `[UninstallDelete]` removes in-app updater artifacts inside `{app}`: `.wisp-updater-*.exe`, `.wisp-new-*.exe`, `wisp-backup-*.exe`.
  - `[Code]` `CurUninstallStepChanged(usPostUninstall)`:
    1. Reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Wisp` and deletes that value **only if** its normalized path matches `"{app}\wisp.exe"` (handles both installer-enabled and later Settings-enabled autostart without touching an unrelated portable copy).
    2. If **not** `UninstallSilent` and `DirExists(ExpandConstant('{userappdata}\Wisp'))`: shows one `MsgBox` (`MB_YESNO or MB_DEFBUTTON2`) asking *"Also remove your saved Wisp settings, to-dos, calendar events, shortcuts, and file shelf?"* — deletes `{userappdata}\Wisp` only if the user explicitly clicks **Yes** (default **No** preserves data; silent uninstall always preserves data).

### 4. CI, Packaging, and Release Workflow

- **Shared Inno Setup bootstrap (`scripts/install-inno.ps1`):**
  - Downloads official `https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe` into `$env:RUNNER_TEMP`, verifies SHA-256 equals `a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c`, installs silently (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /DIR="$env:RUNNER_TEMP\inno"`), and prints the resolved `ISCC.exe` path (reusing existing `ISCC.exe` if already present).
- **`.github/workflows/rust.yml`:**
  - After `Smoke test`, add `Build and verify installer`:
    1. Derive `$cargo` (`Cargo.toml` version, e.g. `0.3.1` or `0.3.1+hf`), `$outVer` (`$cargo -replace '\+hf$', 'hf'`), and `$numeric` (`X.Y.Z.0` or `X.Y.Z.1` for `+hf`).
    2. Run `scripts/install-inno.ps1` to obtain `ISCC.exe`.
    3. Compile `installer/wisp.iss` with `/DAppVersion=$cargo`, `/DOutputVersion=$outVer`, `/DAppNumericVersion=$numeric`, `/DExePath=...` into `out/Wisp-$outVer-windows-x64-setup.exe`.
    4. Run an end-to-end silent install test into `$env:RUNNER_TEMP\wisp-install-test` (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=... /TASKS=""`): verify `wisp.exe`, `LICENSE.txt`, `Inter-LICENSE.txt`, `README.txt`, `unins000.exe`, and `HKCU\...\Uninstall\kexlyu24.Wisp_is1` (`DisplayVersion == $cargo`, `InstallLocation`).
    5. Run `unins000.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`: verify install directory and uninstall registry key are removed cleanly.
  - Upload `out/Wisp-$outVer-windows-x64-setup.exe` in a `wisp-installer` workflow artifact (7-day retention) alongside existing `wisp-exe`.
- **`.github/workflows/release.yml`:**
  - In `Package`, run `scripts/install-inno.ps1` and compile `installer/wisp.iss` with `/DAppVersion=$cargo`, `/DOutputVersion=$env:VERSION`, `/DAppNumericVersion=$numeric` into `out/Wisp-$env:VERSION-windows-x64-setup.exe`, include it in `Get-FileHash` SHA-256 output, and attach it to the draft GitHub Release alongside:
    - `Wisp-<version>-windows-x64-setup.exe` (new lightweight installer)
    - `Wisp-<version>-windows-x64.zip` (portable ZIP, unchanged)
    - `wisp-windows-x64.exe` (in-app updater binary, unchanged)
    - `wisp-update.json` (in-app updater manifest, unchanged)

### 5. Documentation Updates

- `README.md`: list the installer (`Wisp-…-windows-x64-setup.exe`) as the recommended download and the portable ZIP as the portable option, noting that future updates happen in-app with one click.
- `docs/BEHAVIOR.md`: document single-instance launch behavior (second launch reveals existing notch instead of duplicating) and installer installation/uninstall + `DisplayVersion` sync.
- `docs/UPDATES.md`: note that installer-installed copies in `%LOCALAPPDATA%\Wisp\wisp.exe` self-update identically to portable copies and keep Windows Installed apps `DisplayVersion` synced.
- `CLAUDE.md`, `CONTEXT.md`, `dist/README-TESTER.txt`, and `UNRELEASED.md`: document `installer/wisp.iss`, single-instance mutex `Local\WispNotchSingleInstance`, and CI installer verification.

## What's Left to the Builder

- Exact Pascal Script formatting/helper structure in `installer/wisp.iss` and PowerShell helper formatting in `.github/workflows/{rust,release}.yml`.
- Choice of `src/main.rs` vs a small helper in `src/win32.rs` for `SingleInstanceGuard` and FFI declarations.
- Exact test cases for `should_enforce_single_instance`, `install_location_matches_exe`, and `WM_WISP_ACTIVATE` handling.
- Updating `README.md` wording to remain concise and emoji-free.
