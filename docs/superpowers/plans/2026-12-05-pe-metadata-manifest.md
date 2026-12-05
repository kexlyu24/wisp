# Windows executable metadata and manifest Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show Wisp's identity and Cargo version in Windows Explorer and embed a Windows 10/11 application manifest.

**Architecture:** The existing Cargo build script renders a resource script and manifest in `OUT_DIR`, then links both alongside the existing icon with one `windres` call. Windows CI checks the resulting executable with `FileVersionInfo`.

**Tech Stack:** Rust standard library, MinGW `windres`, GitHub Actions PowerShell.

**Spec:** [Windows executable metadata and manifest](../specs/2026-12-05-pe-metadata-manifest-design.md)

## Global Constraints

- Work on `chore/pe-metadata-manifest` from `dev`. No new dependency or application/runtime code change.
- Keep `SetProcessDPIAware()`, the existing icon, signing, updater verification, and release stripping unchanged. Do not upload to third-party scanners.
- Explorer version strings use Cargo's exact version; numeric versions use `0.2.4.0` for `0.2.4` and `0.2.4.1` for `0.2.4+hf`.

## Review Focus

- Missing resources must fail Windows CI, even when the application would otherwise start.
- A `+hf` build must retain the suffix in the display version and increment only the fourth numeric component.
- The resource compiler must handle build paths containing spaces, and the em dash in the description must survive compilation.
- The manifest must remain `asInvoker` and system-DPI-aware, not per-monitor-aware.
- The icon and manifest must coexist with `VERSIONINFO` in the stripped release PE.

---

### Task 1: Build and check the PE resources

**Files:**
- Modify: `build.rs`, `.github/workflows/rust.yml`, `CONTEXT.md`, `CLAUDE.md`, `README.md` (build prerequisite), and ignored `UNRELEASED.md`.
- Create: `assets/icons/wisp.manifest` (template).
- Remove: `assets/icons/wisp.rc` (replaced by generated RC).

**Interfaces:** `build.rs::main()` consumes Cargo package version vars and emits the existing `cargo:rustc-link-arg-bin=wisp` directive. `target/release/wisp.exe` exposes `ProductName`, `FileVersion`, and numeric version components to PowerShell.

- [ ] Add the CI check after `Build release` and before `Smoke test`. Read the version from `Cargo.toml` as in `release.yml`; assert `FileVersion` and `ProductVersion` equal it, `ProductName` is `Wisp`, and `FileDescription` is `Wisp — Animated Windows desktop notch`. Assert the four fixed file-version components match `X.Y.Z.0` or `X.Y.Z.1` for a hotfix. Map the EXE for resource reads without executing code and assert ID 1 exists for both icon-group (14) and manifest (24) resources.

- [ ] Establish the baseline on Linux: `cargo build --release --locked --target x86_64-pc-windows-gnu`, then `x86_64-w64-mingw32-objdump -x target/x86_64-pc-windows-gnu/release/wisp.exe`. In `.rsrc`, expect the existing icon group (ID 14) but no version resource (ID 16).
- [ ] Add the manifest template: assembly `kexlyu24.Wisp`, `amd64`, `win32`, an explicit numeric version placeholder, description from Cargo's current description, requested execution level `asInvoker`, `uiAccess=false`, compatibility GUID `{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}`, and `dpiAware=true` in the 2005 Windows Settings namespace.
- [ ] Extend `build.rs::main()`: keep the Windows guard and candidate list, and fail the build if no resource compiler succeeds. Parse Cargo's three numeric version components as `u16`, then append `1` for `+hf` or `0` otherwise. Write the manifest and RC in `OUT_DIR`; use absolute, forward-slash-normalized and quoted resource paths. RC entries: ID 1 `ICON`, ID 1 type 24 manifest, ID 1 `VERSIONINFO`. Set `FILEVERSION`/`PRODUCTVERSION`, mask `0x3fL`, OS `0x40004L`, type `0x1L`, string table `040904B0`, translation `0x0409, 1200`. Include company/copyright owner, file description `Wisp — Animated Windows desktop notch`, file/product version, internal name `wisp`, original filename `wisp.exe`, product name `Wisp`. Compile RC as UTF-8 (`--codepage=65001`) to COFF. Watch the manifest template, icon, `Cargo.toml`, and `CARGO_PKG_VERSION`; remove the icon-only RC.
- [ ] Verify `cargo fmt -- --check`, `cargo test --locked --no-run --target x86_64-pc-windows-gnu`, and `cargo build --release --locked --target x86_64-pc-windows-gnu`. In the final PE, assert `objdump -x` shows resource types 14, 16, and 24; read the embedded UTF-16LE description and the XML bytes to assert the exact description, compatibility GUID, `asInvoker`, `uiAccess=false`, and `dpiAware=true`.
- [ ] Run the build script with mock Cargo environment variables (`0.2.4+hf`, matching numeric vars) in a scratch `OUT_DIR` containing spaces. Verify `windres` succeeded, the manifest version is `0.2.4.1`, the RC has `FILEVERSION 0,2,4,1`, and the version strings retain `+hf`.
- [ ] Run the same build-script probe with no resource compiler on `PATH`; expect a nonzero exit and an error naming `windres`.
- [ ] Update the build notes in `CONTEXT.md`, `CLAUDE.md`, and `README.md`, plus verification status in Indonesian in `UNRELEASED.md`. No release workflow change is needed because resource compiler failures stop the build before packaging.
- [ ] Report local verification. Only commit/push/open a PR into `dev` if authorized; then verify the Windows CI metadata check, unit tests, and smoke test there.
