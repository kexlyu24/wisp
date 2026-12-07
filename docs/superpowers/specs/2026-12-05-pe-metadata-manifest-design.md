# Windows executable metadata and manifest

Give `wisp.exe` a product name, description, and version in Explorer. Keep the existing icon, normal-user launch, and system DPI awareness. This does not sign the executable or promise any change in antivirus verdicts.

## Approach

Reuse the existing MinGW `windres` build step. Generate the version resource and substitute the version into a checked-in manifest template in `OUT_DIR`, so there is no second release version to maintain. A static version resource would drift at release time; a new resource crate would duplicate tooling we already use.

Use the Cargo version verbatim for the Explorer strings and four numeric Windows components (`0.2.4.0` for `0.2.4`, `0.2.4.1` for `0.2.4+hf`). Embed the manifest as resource type 24, ID 1: `amd64`, `asInvoker`, `uiAccess=false`, the Windows 10/11 compatibility GUID, and system DPI awareness (`dpiAware=true`). Leave `SetProcessDPIAware()`, signing, updater verification, and release stripping unchanged.

Verify Explorer metadata on Windows CI, keep the existing Windows test/build/smoke checks, and inspect the actual PE resources in the Linux cross-build. Do not upload artifacts to third-party scanners.
