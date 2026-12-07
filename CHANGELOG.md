# Changelog

All notable changes to Wisp in this development checkpoint are documented in this file.

## [0.3.1] - 2026-12-07

### Added
- **Lightweight Windows per-user installer & single-instance protection** (by `@kexlyu24`, #73): adds an Inno Setup 6.7.4 per-user setup executable (`Wisp-<version>-windows-x64-setup.exe`, ~2.8 MB, no UAC prompt) installing `wisp.exe` to `%LOCALAPPDATA%\Wisp\wisp.exe` with Start Menu shortcut, opt-in Desktop shortcut, default-on *Start with Windows*, and a clean Windows **Settings → Installed apps** uninstaller (asking before removing `%APPDATA%\Wisp`). Future updates stay 100% handled by the in-app one-click updater, which automatically syncs `DisplayVersion` in Installed apps (`settings::sync_installed_version`). Also adds a single-instance mutex (`Local\WispNotchSingleInstance`) + `WM_WISP_ACTIVATE` handoff so launching Wisp while already running reveals the active notch (~3 s on normal desktop, ignored during fullscreen games) instead of spawning duplicate instances.
- **Separate manual Minimal mode, Auto minimal mode & global hotkey** (by `@kexlyu24`, #74): splits Minimal mode in **Settings → Notch** into two independent switches—**Minimal mode** (`minimal_mode=0|1`, manual always-sliver, default off) and **Auto minimal mode** (`minimal_when_covering=0|1`, automatic shrink over browser tabs/content, default on)—and adds a zero-hook Win32 `RegisterHotKey` (`MOD_NOREPEAT`) global shortcut (default **`Ctrl+Alt+M`**) to toggle manual Minimal mode from any app without altering Auto minimal mode. Configurable or clearable to `Not set` (`minimal_hotkey=none`) in **Settings → General → SHORTCUTS**.

### Fixed
- **Auto minimal mode cover-detection bugs** (by `@kexlyu24`, #74): centers the collapsed Island cover footprint via `island::compute_island_geometry` (including asymmetric 1-bubble centering and mirroring unshrunk bubble slots while shrunk) with outer sample strips clear of Wisp's shifted pill and circular side bubbles; guards `update_cover` while an expanded panel is closing (`progress > 0.005`) or a toast is active so DWM `BitBlt` never self-captures Wisp's own UI; releases sticky `cover_w` back to `col_base_w()` when collapsed lyrics are inactive; seamlessly hands off manual Minimal OFF → Auto minimal ON without a bounce-open flash; and updates `covers_window` to use `visible_window_rect` while skipping Wisp's Settings popup and transient shell overlay classes.

### Known limitations
- Clients running `0.2.2` through `0.3.0` can auto-update directly to `0.3.1` via Settings → Updates (HTTPS + SHA-256). Clients on `0.2.1` or older still need to download the installer or ZIP once to switch to the HTTPS + SHA-256 updater.
- WhatsApp Web image drops are not supported (blob URLs / virtual-file data).
- Apple Music's volume adapter only detects the app; it does not change the volume yet.

## [0.3.0] - 2026-12-07

### Added
- **Floating Island pill mode & adaptive split side bubbles** (by `@kexlyu24`, #59): adds a **Notch shape** (**Notch** | **Island**) selector in Settings → Notch (`notch_style=0|1`) with a smooth spring transition (`island_t`), rendering a floating 4-corner pill (`10 pt` below the top edge, tucking flush to `y = 0` in Minimal mode) inside one click-through layered window (`src/island.rs`). Active secondary items split into circular `36×36` click-only side bubbles (right bubble for Music/Pomodoro, left bubble for unread Notifications): synced lyrics take priority over Pomodoro in the center pill, clicking the Music or Pomodoro bubble swaps the collapsed pill in place without opening the panel, and clicking the Notification bubble jumps straight to Notification Center.
- **Opt-in Liquid Glass theme** (by `@kexlyu24`, #63, #65, #66): adds **Liquid Glass** to Settings → Appearance (3×2 grid) for both Classic Notch and Floating Island (`src/liquid_glass.rs`), with luminance-adaptive crystal clarity, desktop backdrop refraction and subtle RGB chromatic dispersion, directional specular rim highlights (with analytical SDF geometry keeping Classic Notch's top bezel edge unlit), and translucent glass controls. Covers the expanded panel, collapsed Notch and Floating Island, circular side bubbles (fading smoothly when tucked to the Minimal sliver), notification toasts, and iOS 26–style rounded-pill Notification Center cards (`18 pt` radius) with per-card refraction and hover-revealed frosted `×` close buttons. OLED remains the default.
- **Windows executable metadata & application manifest** (by `@kexlyu24`, #67): embeds `VS_VERSION_INFO` (product name, description, and Cargo version) and `assets/icons/wisp.manifest` (`amd64`, `asInvoker`, Windows 10/11 compatibility, system DPI awareness) into `wisp.exe` via `build.rs`, failing the build if `windres` is unavailable, and verifies executable resources in Windows CI.

### Changed
- **One-click in-app updater** (by `@kexlyu24`, #69): replaces the two-click download-then-restart flow in Settings → Updates with a single-click **Update now** (or **Retry update**) action that downloads, verifies HTTPS + SHA-256 + x64 PE integrity, and automatically installs and restarts Wisp when ready. **Cancel** disarms auto-install safely, and **Restart & update** stays available as a fallback if installation fails.
- **Compact collapsed pill widths & minimum glass blur** (by `@kexlyu24`, #59, #61): trims collapsed Notch and Island pill widths (`140×36 pt` idle clock, `232×36 pt` playing) while keeping the `36 pt` height and internal layout clear; enforces a minimum `1 px` blur radius (`1..=30 px`) for **Frost**, **Aura**, and **Slate** glass styles (**Image** keeps `0..=30 px`).

### Improved
- **Modular codebase refactor & README cleanup** (by `@kexlyu24`, #64, #68): splits monolithic `src/main.rs` (20,346 → 416 lines) into focused modules (`src/win32.rs`, `src/state/*`, `src/pages/*`, `src/anim.rs`, `src/backdrop.rs`, `src/pacing.rs`, `src/cover.rs`, `src/shelf_io.rs`, `src/text_cache.rs`, `src/draw.rs`, `src/paint.rs`, `src/wndproc.rs`, `src/tests.rs`) with no behavior change, and tightens `README.md` copy without emojis.

### Fixed
- **Frosted glass ghosting, blur stutter, and high-refresh animation jitter** (by `@kexlyu24`, #58, #66): migrates the GDI+ renderer to premultiplied `PixelFormat32bppPARGB` and `SrcOver` alpha compositing; captures behind-notch blur via the Windows Magnification API (`Magnification.dll` excluding Wisp's HWND) with adaptive ~30 FPS zero-alloc double buffering; holds `BackdropWorker`'s capture at full `DIB_H` with transient miss tolerance to stop expand-frame pop-in; commits window position, symmetric width, screen-locked page origin (`screen_locked_page_left`), and pixels atomically in `UpdateLayeredWindow` without per-frame `SetWindowPos` jitter; clamps wake-from-idle animation delta (`clamp_frame_dt` without slowing playback progress `play_pos`), skips fullscreen/z-order polling during active springs, and lowers the `DwmFlush` fallback threshold to `< 1 ms` for 165–240 Hz monitors.
- **Collapsed lyrics clipping beside Island side bubbles** (by `@kexlyu24`, #60): limits the collapsed lyric width cap to when an unread Notification bubble is visible (`effective_lyric_cap`), allowing full lyric width (`620 pt`) beside Music/Pomodoro bubbles, and tightens collapsed lyric side margins (`50 → 44 pt`).
- **Volume slider pop-in delay & abrupt hide on expand/collapse** (by `@kexlyu24`, #70): retains the last known volume/mute state across `AudioSessionVolumeAdapter` disconnects (Spotify, Chrome, Edge, SoundCloud) so reopening Now Playing shows the slider on frame 1 while refreshing off-thread; defers disconnect until collapse or tab-switch transitions settle; bypasses the 350 ms throttle during cold starts; and smoothly fades the slider in/out (`MusicAnim::vol_vis_t`) when volume attaches while the panel is already open.

### Known limitations
- Clients running `0.2.2`, `0.2.3`, or `0.2.4` can auto-update directly to `0.3.0` via Settings → Updates (HTTPS + SHA-256). Clients on `0.2.1` or older still need to download the ZIP once to switch to the HTTPS + SHA-256 updater.
- WhatsApp Web image drops are not supported (blob URLs / virtual-file data).
- Apple Music's volume adapter only detects the app; it does not change the volume yet.

## [0.2.4] - 2026-12-02

### Fixed
- **Notch topmost Z-order on normal desktop** (by `@kexlyu24`, #54): restores explicit `HWND_TOPMOST` with `SWP_NOACTIVATE` during layout on normal desktop (`FullscreenMode::None` without an active modal dialog or tray menu), after startup `ShowWindow`, after returning from Exclusive/Borderless fullscreen or modal dialogs, and after Explorer restarts (`TaskbarCreated`), plus a lightweight 250 ms self-healing watchdog (`State::maintain_topmost`) if Windows strips `WS_EX_TOPMOST` or stacks a normal window over the notch. Borderless fullscreen games and Wisp's own file picker / tray menus continue to use `SWP_NOZORDER` so animations never poke game swapchains or jump over Wisp's dialogs.

### Improved
- **4-wave performance maintenance — idle pacing, background workers, rendering/HiDPI caches, and I/O** (by `@kexlyu24`, #55):
  - **Frame pacing & background workers**: drops settled expanded panels, paused music (even with lyrics open), and hidden waveforms to `PACE_IDLE` (10 Hz); caps `PACE_AMBIENT` to ~30 Hz with a `WakeEvent` (<1 ms wake on user input); removes the 3-second working-set purge; deduplicates SMTC snapshots and routes transport commands through `media.rs`'s single worker; fixes Action Center notification waiting (`WaitForMultipleObjects` + 15 s fallback + prepared SQLite `Stmt` + shared `Arc<[u32]>` icons); throttles updater progress events.
  - **UI-thread responsiveness & startup**: moves minimal-mode `BitBlt` checks (`CoverWorker` + reused `ScreenGrabber` + zero-alloc stack histogram), Windows Volume Mixer COM sessions (`AudioSessionVolumeAdapter` MTA worker + `Spotifast` 1.5–5 s backoff + `AppleMusic` 5 s cooldown), Quick Access icon extraction (`QuickIconCache` STA worker), custom background decode/blur/copy (`CustomBgWorker` + in-RAM opacity re-dimming + cache unloading), initial 30-item notification history loading, and `shelf.txt` loading off the UI thread.
  - **Rendering pipeline & HiDPI memory**: adds borrowed zero-alloc `TextCache` lookups, persistent `TextScratch` DIB, tight `crop_ink_box` cropping with 4 MB / 512-entry LRU eviction, and stable animation box sizing; removes redundant per-frame `GdiFlush()` and per-primitive `GdipFlush()` calls in favor of a single `Renderer::flush()` per frame; moves frosted-glass capture to a persistent `BackdropWorker` with faster monomorphized blur and pre-upsample tinting; adds 4-slot `ArtCache`, 32-slot ABA-safe `NotifIconCache`, and coalesced `SettingsWindow` repaints.
  - **I/O, lyrics HTTP & housekeeping**: keeps a persistent `wisp.log` handle with tracked byte count and 1-line browser-drop summaries; bounds WinRT lyrics requests to 8 s with instant `Cancel()` preemption on track changes and pre-LRC candidate filtering; caches tray icon `(light, size)` theme state and decoded PNGs; persists settings/tasks/calendar/quick-access/shelf asynchronously via a coalescing writer (`shelf_dirty` flag, flushed on exit); cleans up stale `updates/` (>24 h), orphaned `web-images/` (>24 h), and expired `#notfound` lyrics off-thread on startup.

### Known limitations
- Clients running `0.2.2` or `0.2.3` can auto-update directly to `0.2.4` via Settings → Updates (HTTPS + SHA-256). Clients on `0.2.1` or older still need to download the ZIP once to switch to the HTTPS + SHA-256 updater.
- WhatsApp Web image drops are not supported (blob URLs / virtual-file data).
- Apple Music's volume adapter only detects the app; it does not change the volume yet.

## [0.2.3] - 2026-11-30

### Added
- **Fullscreen game-aware mode & anti-focus-theft protection** (by `@kexlyu24`, #49): adds permanent `WS_EX_NOACTIVATE` / `WM_MOUSEACTIVATE -> MA_NOACTIVATE` / `SWP_NOZORDER` guards so the notch never steals focus or alt-tabs games, plus automatic 3-state primary-monitor fullscreen detection (`None`, `Borderless`, `Exclusive`): exclusive fullscreen (including 4:3 stretched and DXGI/FSO topmost) completely hides Wisp (`SW_HIDE`) and drops to `PACE_IDLE` while still logging notifications in Notification Center, whereas windowed/borderless fullscreen turns the closed notch into a passive click-through HUD (`WS_EX_TRANSPARENT`) that restores automatically when returning to the desktop.
- **Browser lyrics allowlist & YouTube/SoundCloud matching** (by `@kexlyu24`, #40, #44): checks visible Chrome/Edge top-level window titles locally in memory so lyrics lookups run only for desktop players, YouTube/YouTube Music, and allowlisted web music platforms (skipping social video sites like TikTok, Instagram, Facebook, and X with zero network calls or cache entries), keeps sticky allowance across neutral background-tab track changes and dedicated web music platform pages, and normalizes YouTube/producer/channel tags while preserving tempo variants (`slowed`, `sped up`, `nightcore`, `8d`).
- **Scrollable synced lyrics with Follow pill & plain lyrics auto-scroll** (by `@kexlyu24`, #41, #42): scroll the mouse wheel inside the expanded lyrics panel to browse lyrics manually (with a floating **Follow** pill and 6-second auto-follow timeout), and display unsynced `plainLyrics` from LRCLIB with duration-estimated auto-scroll and disk caching (`#plain`).
- **Quick Access native `Browse…` file picker & drag-to-reorder auto-scroll** (by `@kexlyu24`, #43, #46, #47): adds a native `GetOpenFileNameW` **`Browse…`** button to the animated `+ Add` Shortcut composer (extending the Command/Path limit to 512 chars with HiDPI `Editor::visible_range` rendering and auto-filling empty names from the file stem) and automatic smooth edge auto-scrolling + wheel scrolling while dragging shortcuts across hidden rows.
- **Cohesive smooth UI animations & true alpha-blended rendering** (by `@kexlyu24`, #50, #51): adds a gliding translucent header hover pill with per-icon micro-lift & brighten, directional dual-clipped Calendar month transitions (`‹`/`›`/`Today`) and smooth agenda scroll/fold, gliding Pomodoro picker/phase-color/stepper animations, Now Playing transport/lyrics/speaker hover & press feedback with expanding scrubber/volume tracks, gliding hover highlights and spring scrolls across To-do, File Shelf, Quick Access, Notification Center, and the Settings popup (including Blur slider track/knob growth), and replaces legacy black-multiplying `fade()` with true alpha coverage blending (`blend_mask_alpha_into`, `round_alpha`, `ring_alpha`, `polygon_alpha`, `stroke_round_alpha`) so all fade-in/out animations stay ghost-free over OLED, Frost, Aura, Slate, and Custom Image themes.

### Fixed
- **Automatic unmute when adjusting player volume above zero** (by `@kexlyu24`, #48): dragging or scrolling the volume slider above `0` now calls `ISimpleAudioVolume::SetMute(false)` on Windows Volume Mixer sessions (Spotify, Chrome, Edge, SoundCloud) so sessions unmute immediately without bouncing back on poll.
- **LRCLIB `/api/search` candidate validation & artist-rebrand fallback** (by `@kexlyu24`, #45): validates `/api/search` candidates by title, artist, and closest duration so sequel/unrelated tracks are never substituted, with a strict exact-title + ±3 s duration fallback for rebranded artists.
- **CI `wisp-exe` artifact uploads** (by `@kexlyu24`, #41): `.github/workflows/rust.yml` uploads the release `wisp.exe` artifact on PR/push runs for easier Windows testing.

### Known limitations
- Clients running `0.2.2` can auto-update directly to `0.2.3` via Settings → Updates (HTTPS + SHA-256). Clients on `0.2.1` or older still need to download the ZIP once to switch to the HTTPS + SHA-256 updater.
- WhatsApp Web image drops are not supported (blob URLs / virtual-file data).
- Apple Music's volume adapter only detects the app; it does not change the volume yet.

## [0.2.2] - 2026-11-26

### Added
- **Standalone Settings popup window** (by `@kexlyu24`, #38): moved Settings out of the notch (`TAB_SETTINGS` removed; notch now cycles 7 pages) into a standalone `620×420` Apple dark-mode floating popup (`src/settings_win.rs`) with a 4-category sidebar (**Notch**, **General**, **Appearance**, **Updates**), version + neutral **Quit Wisp** footer, draggable titlebar with center-anchored multi-monitor clamping, smooth spring animations (open/close fade + glide, gliding sidebar capsule, directional section transitions, and gliding Appearance segmented controls), right-aligned compact Updates action button, and full decoupling from notch expand/collapse.
- **Official Wisp brand icons** (by `@kexlyu24`, #38): added official logo and icon assets under `assets/icons/`, updated `README.md` with the Wisp logo, embedded multi-resolution `wisp.ico` into `wisp.exe` via `build.rs`, updated the system tray icon with theme-aware embedded Wisp marks (purple W on dark taskbars, notch+W on light taskbars), set window class icons, and added the Wisp mark to the Settings popup titlebar.
- **High-resolution Quick Access icons** (by `@levialavender`, #34): resolves shortcuts via direct path, `SearchPathW`, App Paths registry (`HKCU`/`HKLM`), and `FOLDERID_AppsFolder` (`ms-settings:*`), extracts 96–256 px icons via `IShellItemImageFactory::GetImage` with `SHDefExtractIconW`/`SHGetFileInfoW` fallbacks (including 1-bit mask alpha recovery for legacy icons), and downscales in premultiplied RGBA with Catmull-Rom filtering.
- **Windows CI & automated draft Releases** (by `@kexlyu24`, #31, #35): `.github/workflows/rust.yml` runs unit tests, release builds, and the smoke test on `windows-latest`; `.github/workflows/release.yml` builds tagged releases and drafts a GitHub Release with the portable ZIP, `wisp-windows-x64.exe`, and (for stable tags) `wisp-update.json`.

### Improved
- **Quick Access smooth spring scrolling** (by `@kexlyu24`, #37): scrolling through more than 6 shortcuts now glides continuously on a spring (`reduced_motion` snaps immediately) with smoothstep top/bottom edge fades, a continuous right-edge scrollbar pill, and proper row-bound clamping.
- **Quick Access drag-and-reorder** (by `@levialavender`, #34): replaced thread-local motion with per-card springs (`QuickCardMotion`) integrated into `State::advance` with `reduced_motion` support and `PACE_MOTION` frame pacing, adding live neighbor slot-shift preview, a drop-slot placeholder, subtle lift elevation, and smooth post-drop/cancel settle.

### Changed
- **In-app updater (HTTPS + SHA-256)** (by `@levialavender`, #34; release workflow by `@kexlyu24`, #35): migrated from Ed25519 signature verification (`update-public-key.hex` and `wisp-update.json.sig`) to HTTPS + SHA-256 verification (`wisp-windows-x64.exe` and `wisp-update.json`) with official GitHub release URL pinning, manifest version/size/SHA-256 checks, and x64 PE validation. Manual checks no longer have a cooldown and are disabled only while a check or download is running.

### Fixed
- **Quick Access edge cases** (by `@levialavender`, #34): fixed the `< 6` items draw loop bug, pointer capture release on drag cancel (Escape, tab switch, search, collapse, `WM_MOUSELEAVE`), mouse-wheel guarding during drag, and scroll clamping after deleting items.
- **8.3 short `%TEMP%` test compatibility** (by `@kexlyu24`, #31): fixed `test_file_data_object_carries_paths` so it passes on environments whose `%TEMP%` uses Windows 8.3 short paths.

### Known limitations
- Clients running `0.2.1` (which require Ed25519 `.sig` assets) or `0.2.0` and older cannot auto-update to `0.2.2`; download the `0.2.2` ZIP once to switch to the HTTPS + SHA-256 updater.
- WhatsApp Web image drops are not supported (blob URLs / virtual-file data).
- The updater's replace and rollback paths should be exercised end to end on Windows before relying on them in production.
- Apple Music's volume adapter only detects the app; it does not change the volume yet.

## [0.2.1] - 2026-11-23

### Added
- **Text editing** in the To-do, Calendar event title and Quick Access search, name and command fields: click to place the caret, drag or Shift-click to select, Left/Right/Home/End (Shift extends), Ctrl+A/C/X/V, Backspace/Delete, and horizontal scrolling for long text. Pasted line breaks and control characters are removed, and the character limits stay the same (To-do 120, Calendar 100, Quick Access 80) (#22).
- **In-app updater** (Settings > Updates): checks the latest stable GitHub Release, shows its notes, downloads in the background with progress and cancel, and verifies an Ed25519-signed manifest, size, SHA-256 and the x64 executable before Restart & update replaces `wisp.exe`. If the new version fails to start within 15 seconds, the helper tries to restore the previous executable. Automatic checks run at most once a day at startup and can be turned off; manual checks have a 60-second cooldown (#22).
- **Browser image drops**: drag a direct HTTPS PNG, JPEG, WebP or BMP image from Chrome or Edge onto the notch and it is downloaded (no browser cookies, up to 20 MiB and 8192 px), saved as a PNG in `%APPDATA%\Wisp\web-images` and added to the shelf. Failures show an in-app alert (#22).
- **Local diagnostics**: `%APPDATA%\Wisp\wisp.log` records startup, updates, image drops and data-file errors, rotating at 2 MiB with three archives. User text, clipboard contents, full URLs and credentials are never logged, and nothing is sent anywhere (#22).

### Changed
- The README's privacy note lists update checks and update downloads as network requests.

### Known limitations
- WhatsApp Web image drops are not supported: they use blob URLs, and reading the virtual-file data they offer is not implemented.
- 0.2.0 and older have no updater, so updating to 0.2.1 means downloading the zip once.
- The updater's replace and roll-back paths have not yet been exercised end to end on Windows.
- Apple Music's volume adapter only detects the app; it does not change the volume yet.

## [0.1.9] - 2026-11-04

### Added
- **SoundCloud desktop app**: sessions whose app id contains "soundcloud" count as a desktop player, with Now Playing, transport controls and a volume slider that sets the `soundcloud.exe` level in the Windows Volume Mixer.

### Known limitations
- Apple Music's volume adapter only detects the app; it does not change the volume yet.
- SoundCloud in Chrome or Edge stays a browser session.

## [0.1.8hf] - 2026-11-02

Hotfix for 0.1.8.

### Fixed
- **Spotify volume** did almost nothing and made the notch slider flicker: driving Spotify's in-app slider through UI Automation blocks ~2 s, steals the focus, moves in 10% key steps and is ignored while minimized. Spotify now uses its own Windows audio session (Volume Mixer), which is instant and works minimized; `SpotifyVolumeAdapter`, its worker and `SpotifyFocusGuard` are removed.
- **Spotify became "always on top"** after a volume change: the focus guard re-stacked it behind the topmost notch.
- **Spotifast volume jumped up and down**: `spotifast volume` processes overtook each other during a drag, and its internal volume file was read and written. Commands now run in order (newest drag level only), the level comes from `spotifast now-playing --raw`, its files are left alone, unmute restores the previous level, and mute works.
- Audio sessions are found on every active output device, not only the default one.

### Improved
- **Calendar agenda**: an "Add an event" composer with a title, a time picker (− / + in 15-minute steps) or All day, and Cancel / Add buttons; click an event to edit it. Typed times (`9:30 Standup`) still work, an empty time is all day, and the composer and the day's events animate.

### Known limitations
- Apple Music's volume adapter only detects the app; it does not change the volume yet.

## [0.1.8] - 2026-11-02

### Added
- **Spotify Desktop Native Volume Adapter (`SpotifyVolumeAdapter`)**: Direct player volume and mute/unmute control via Windows UI Automation (`IUIAutomationRangeValuePattern`, `IUIAutomationInvokePattern`) targeting Spotify's internal volume slider.
- **Asynchronous Bounded Volume Verification**: Introduced `VolumeUpdateStatus` (`Idle`, `Pending`, `Confirmed`, `Failed`) tracking with a bounded 1500 ms stabilization window; immediate UI slider updates without waiting or bouncing back to stale readbacks.
- **Smart Focus Preservation (`SpotifyFocusGuard`)**: Integrated Win32 `GetLastInputInfo` and `GetTickCount` to distinguish UIA-induced focus events from concurrent user interactions. Implemented `find_intentional_target` using `WindowFromPoint` (mouse clicks) and `GW_HWNDNEXT` (keyboard/Alt+Tab) to respect user window switching and keep Spotify in the background.
- **Spotifast CLI IPC Volume Adapter (`SpotifastVolumeAdapter`)**: Native CLI volume control [0.0, 100.0] and mute toggling without touching Windows master volume.
- **Apple Music for Windows UIA Volume Adapter (`AppleMusicVolumeAdapter`)**: Windows UI Automation RangeValue adapter structure for Apple Music Desktop.
- **Browser Per-Application Audio Session Adapters**: Dedicated per-process Core Audio session volume control for Google Chrome (`ChromeYouTubeVolumeAdapter`) and Microsoft Edge (`EdgeYouTubeVolumeAdapter`) using Windows `ISimpleAudioVolume`.
- **Interactive Calendar & Event Scheduling**: Month-view calendar with weekday headers, date selection, month/year boundary navigation, leap year handling, and local persistence (`%APPDATA%\Wisp\calendar.txt`) with schedule creation, editing, deletion, and date indicators.
- **Standardized Volume Readback & Focus Race Test Suites**: Unit and integration test suites covering player volume normalization, range mapping, concurrent player switching, UIA live verification, and mock audio session isolation.
- **Formal PRD Documentation**: Complete Product Requirements Documents in `docs/WISP-PRD.md` and `Wisp-Product-PRD-EN.md` with verified SHA-256 byte parity.

### Improved
- **Volume Slider Responsiveness**: Decoupled optimistic UI updates from background UIA verification. Discards stale UI Automation readbacks during the 1500 ms stabilization period.
- **Focus Guard Resiliency**: Eliminated focus hijacking where Spotify or its renderer window (`Chrome_RenderWidgetHostHWND`) rises in Z-order or steals focus when setting volume. Minimized Spotify window (`IsIconic`) state remains invariant.
- **Idle Resource Consumption**: Lazy initialization of HTTP clients, reduced idle timer wakeups, and event-driven notification polling, reducing deep idle footprint to 3.64 MB Working Set / 4.23 MB Private Bytes.
- **Player Switching and Session Isolation**: Media session detection accurately maps active sessions among Spotify, Spotifast, Apple Music, and browser playback without interfering with Windows endpoint volume.

### Fixed
- **Spotify Focus Hijacking on Volume Adjustment**: Fixed Chromium UIA accessibility implementation stealing foreground focus when `RangeValuePattern::SetValue` is invoked.
- **Volume Slider Bounce-Back**: Fixed stale UIA readback overwriting requested slider values before Chromium finished applying the change.
- **Interfering with Intentional Window Switches**: Fixed focus guard incorrectly restoring previous foreground window when user clicked another window or Alt+Tabbed during an active volume operation.
- **Premature Network Worker Activation**: Prevented HTTP client and notification poller from allocating resources during application idle.

### Removed / Replaced
- **Browser Extension & Native Messaging**: Removed custom browser extension, Manifest V3 content scripts, Native Messaging host registry keys, and browser Named Pipe IPC bridge.
- **Replaced with Core Audio Session Volume**: Replaced browser IPC infrastructure with Windows Core Audio `ISimpleAudioVolume` per-application session control.

### Deferred / Known Limitations
- **Apple Music Live Verification**: `AppleMusicVolumeAdapter` is implemented and unit-tested via mock interfaces, but live verification is deferred because Apple Music for Windows is not installed in the test environment.
- **Microsoft Edge Live Playback Verification**: `EdgeYouTubeVolumeAdapter` is implemented and unit-tested for session isolation; live playback testing remains pending installation of Edge Desktop.
- **Process-Scoped Browser Volume**: Windows Core Audio `ISimpleAudioVolume` controls volume at the browser process level; individual YouTube tabs sharing an audio process are not isolated from each other.
- **Transient Foreground Transition**: Chromium's accessibility implementation can still exhibit a brief transient OS-level foreground transition during UIA calls before `SpotifyFocusGuard` restores the intentional target window.
- **Future Roadmap Features (Not in This Checkpoint)**: Notch-native Settings panel, Notification Center history, Live Activities, Quick Capture notes, Multi-Timer, Water Reminder, System HUD, Device Awareness, and Smart Automation.

### Performance
- **Deep Idle Baseline (No Active Media Playback)**:
  - Working Set: 3.64 MB average (min: 3.11 MB, max: 4.18 MB)
  - Private Bytes: 4.23 MB average (min: 4.20 MB, max: 4.25 MB)
  - Thread Count: 12.5 threads average
  - CPU Utilization: 0.028% (over 45.61 s sampling duration)
- **Active Playback Mode (Spotify Playing with Live Album Artwork & Lyrics)**:
  - Working Set: ~28.96 MB (due to GDI+ album art textures, DirectWrite layouts, and LRCLIB caching)
  - Private Bytes: 7.45 MB
  - Thread Count: 20 threads
  - CPU Utilization: 0.598% (over 30.54 s sampling duration)

### Verification
- `cargo fmt --check`: Passed with clean formatting.
- `cargo test`: 59 passed, 0 failed, 5 ignored (live network/audio tests ignored by default).
- `cargo check --release`: Passed with zero warnings.
- `cargo build --release`: Built optimized release binary `target/release/wisp.exe`.
- `cargo run --release -- --smoke-test`: Passed (exit code 0; verified layered alpha rendering, dynamic notch sizing 200x36 collapsed / 460x196 expanded, and shelf folder grouping).
- PRD Parity: `docs/WISP-PRD.md` and `Wisp-Product-PRD-EN.md` verified byte-for-byte identical (SHA-256: `EEA20A12992F0B3E16D590D4DC7097A199B4D8FF4D8F0483E9BE59CD26D9444E`).
