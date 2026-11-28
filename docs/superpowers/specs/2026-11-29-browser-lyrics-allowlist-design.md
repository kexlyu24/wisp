# Browser Lyrics Allowlist & YouTube Lyrics Support — Design Spec

**Date:** 2026-11-29  
**Target branch:** `feat/browser-lyrics-allowlist` off `dev` → PR into `dev`  
**Status:** Draft — pending owner approval

---

## 1. Intent & Why

Today, Wisp's Windows SMTC polling (`src/media.rs`) follows supported desktop players (`spotify`, `spotifast`, `applemusic`, `soundcloud`) as well as browser sessions (`chrome`, `msedge`), and `State::fetch_lyrics()` (`src/main.rs`) triggers an LRCLIB / NetEase lookup for every non-idle media session regardless of which website is playing.

As a result:
1. Watching videos or Reels on **Facebook, Instagram, or TikTok** in Chrome/Edge triggers unwanted lyrics lookups and lyrics UI noise.
2. Listening to songs on **YouTube** (and other web music platforms) in Chrome/Edge often fails to match synced lyrics because YouTube titles carry noise suffixes (`(Official Music Video)`, `[4K]`, `| Lyrics`), channel suffixes (` - Topic`, `VEVO`), or combined `"Artist - Title"` strings in SMTC `Title`.

The owner wants Now Playing to keep showing browser playback as usual (artwork, title, transport controls), while **gating lyrics via an allowlist** so social/non-music sites never look up lyrics and YouTube + web music platforms match lyrics reliably—without scanning browser URLs or adding UI Automation.

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
- Keep Now Playing active for all currently supported sessions (`spotify`, `spotifast`, `applemusic`, `soundcloud`, `chrome`, `msedge`), including Facebook, Instagram, and TikTok videos.
- Add an **allowlist gate** (`Media::lyrics_allowed: bool`) for lyrics:
  - Always `true` for desktop players (`spotify`, `spotifast`, `applemusic`, `soundcloud`).
  - For browser sessions (`chrome`, `msedge`), `true` only when Chrome/Edge top-level window titles match an allowlisted web music platform or YouTube; `false` for everything else (Facebook, Instagram, TikTok, X/Twitter, Reddit, Netflix, Twitch, unknown sites).
- Improve `src/lyrics.rs` query normalization for YouTube and web-music metadata so songs played on YouTube reliably match synced lyrics on LRCLIB and NetEase.
- Preserve `State::lyrics_on` when an excluded browser site plays so lyrics automatically resume when switching back to Spotify, YouTube, or another allowlisted player.

### Non-Goals
- Scanning browser address bars or URLs (explicitly rejected by owner).
- Using Windows UI Automation (`Win32_UI_Accessibility`) or a companion browser extension.
- Filtering Facebook/Instagram/TikTok out of Now Playing or disabling their playback controls.
- Adding support for browsers beyond Wisp's existing `chrome` and `msedge`, or adding new UI toggles in Settings.

### Anti-Goals (what would make this a failure)
- Sending any LRCLIB or NetEase HTTP request for Facebook, Instagram, TikTok, or other non-allowlisted browser sites.
- Logging browser window titles, track titles, or site names to `wisp.log` (must strictly honor `AGENTS.md` privacy rules).
- Enumerating windows on the UI thread or introducing frame drops.
- Breaking existing desktop player lyrics matching or relaxing NetEase's strict title + artist + ±3 s match (which guards against false positives on non-music YouTube videos).
- Adding new Cargo dependencies or new `windows` crate feature flags.

---

## 3. Constraints

- **Toolchain & platform:** Windows 10/11 only, `stable-x86_64-pc-windows-gnu`, zero new Cargo dependencies or `windows` features (`Win32_UI_WindowsAndMessaging` and `Win32_System_Threading` are already enabled in `Cargo.toml`).
- **Visual language (`AGENTS.md`):** Apple dark mode (`WHITE` / `SECONDARY` / `TERTIARY`), no new accent colors, no borders, text via `cached_text`.
- **Worker-thread discipline (`AGENTS.md`):** Browser window-title inspection runs strictly inside `src/media.rs`'s background polling thread, never on the UI thread.
- **Privacy (`AGENTS.md`):** Window titles stay strictly in memory for the boolean allowlist check; nothing is logged or sent over the network.
- **Testing & CI:** Must pass `cargo test`, `cargo build --release`, and `cargo run --release -- --smoke-test` (`PASS` in `smoke-result.txt`). Normal unit tests must not depend on a running browser, audio device, or network.

---

## 4. Approaches Considered

| Approach | Summary | Trade-offs | Decision |
|---|---|---|---|
| **1. Hybrid Win32 Window Title + UI Automation (Tab Strip & Address Bar)** | Win32 fast path plus UIA fallback for active URL and background `TabItem` titles. | Works for background tabs and brandless titles, but adds `Win32_UI_Accessibility` COM complexity and owner explicitly rejected URL scanning and UIA. | Rejected |
| **2. Pure Win32 Window Title + Allowlist (`GetWindowTextW`)** | Inspect Chrome/Edge top-level window titles on `media.rs` worker thread using existing Win32 APIs, correlate with SMTC `(title, artist)`, plus YouTube metadata normalization in `lyrics.rs`. | Zero new dependencies, zero URL scanning, <1 ms, simple and robust. Known trade-off: if a hidden background tab in the same browser window advances to a new song while another tab is foreground, lyrics wait until that tab becomes active (separate windows and PWAs work continuously). | **Selected** |
| **3. Companion Browser Extension + Local IPC** | Chrome/Edge extension reports exact playing tab URL over native messaging/pipe. | Exact domain detection everywhere, but requires installing an external extension and breaks Wisp's single-`wisp.exe` model. | Rejected |

---

## 5. Design Details

### 5.1 Owner Decisions vs Builder/Architect Calls

**Decided by owner:**
- Keep Now Playing active for Facebook/IG/TikTok; filter **lyrics only**.
- Use an **allowlist** covering YouTube + all web music platforms (rather than a social-media blocklist).
- No URL / address-bar scanning and no UI Automation — use **plain Win32 window titles only**.
- Develop on a new feature branch off `dev`.

**Architect calls (reviewable below):**

#### A. Browser Source Allowlist & Window Correlation (`src/media.rs`)
- Add `pub lyrics_allowed: bool` to `Media` (default `false` when idle, `true` for desktop players `"spotify"`, `"spotifast"`, `"applemusic"`, `"soundcloud"`).
- For `"chrome"` and `"msedge"`, enumerate top-level windows belonging to `"chrome.exe"` / `"msedge.exe"` (via `FindWindowExW` + `GetWindowThreadProcessId` + `QueryFullProcessImageNameW` + `GetWindowTextW`, reading non-empty window titles on the background worker thread).
- Pure decision function `browser_lyrics_allowed(title: &str, artist: &str, window_titles: &[String]) -> bool` (unit-tested without Win32):
  1. Strip browser suffixes (` - Google Chrome`, ` - Microsoft​ Edge`, profile variants such as ` - Personal - Microsoft​ Edge`, plus Unicode zero-width spaces Edge inserts).
  2. **Allowlisted platforms (case-insensitive):**
     - `YouTube`, `YouTube Music`
     - `Spotify`, `Spotify – Web Player`, `Spotify - Web Player`
     - `SoundCloud`
     - `Apple Music`
     - `Deezer`
     - `TIDAL`
     - `Bandcamp`
     - `Amazon Music`
     - `Qobuz`
     - `Audiomack`
     - `Mixcloud`
     - `Pandora`
     - `JOOX`
     - `NetEase Cloud Music`, `网易云音乐`
     - `Anghami`, `Napster`
  3. **Known web-player playing-title formats (for tabs that omit the brand name while playing):**
     - Spotify Web format: window title contains `"{title} • {artist}"` or `"{title} · {artist}"` (with non-empty SMTC `title` and `artist`), provided the window title does not end with a known non-music site suffix.
     - SoundCloud playing format: window title contains `"▶ {title}"` or `"{title} by {artist}"` (matching non-empty SMTC `title` and `artist`).
  4. **Multi-window correlation guard (prevents an idle YouTube window from approving a Facebook Reel in another window):**
     - First check if any window title matches the SMTC `title` (normalized substring or leading prefix match for truncated titles):
       - If a matching window title satisfies the allowlist (or playing-title format), return `true`.
       - If a matching window title exists and is **not** allowlisted (e.g. a Facebook/Instagram/TikTok window showing that caption), return `false` immediately.
     - Only if *no* window title contains the SMTC `title`, allow a standalone music-PWA/player window title (e.g. exact `"YouTube Music"`, `"Spotify"`, `"Spotify – Web Player"`, `"Apple Music"`, `"SoundCloud"`, `"Deezer"`, `"TIDAL"`, `"Amazon Music"`, `"Qobuz"`, `"Pandora"`) when no window explicitly matches a non-allowlisted site for the current track.
- **Sticky per-track allowance & automatic re-check:**
  - In `media::start()`, cache `allowed_key: Option<String>` (`app\0title\0artist`) once evaluated as `true`, so switching to another tab mid-song keeps `lyrics_allowed = true` for that track instead of dropping lyrics.
  - When a browser track currently evaluates to `false`, keep re-checking window titles on poll ticks so returning to the YouTube/music tab immediately flips `lyrics_allowed` to `true`.

#### B. YouTube & Web-Music Lyrics Normalization (`src/lyrics.rs`)
- Expand `clean_title(title: &str) -> String`:
  - Strip parenthetical/bracketed YouTube video noise (case-insensitive): `official video`, `official music video`, `official audio`, `official lyric video`, `official lyrics`, `official mv`, `official m/v`, `official visualizer`, `lyric video`, `lyrics video`, `lyrics`, `with lyrics`, `music video`, `visualizer`, `audio`, `mv`, `m/v`, `4k`, `hd`, `hq`, `full song`, `full audio`, `video clip`, `clip officiel`.
  - Strip trailing pipe segments (` | ...`) or dash segments (` - ...`) whose right-hand side contains one of those noise keywords.
  - Deliberately preserve tempo-changing variants (`slowed`, `sped up`, `nightcore`, `8d`) so synced timestamps are never misaligned against normal-speed LRC files.
- Add `clean_artist(artist: &str) -> String` (applied inside `primary_artist` / lookup):
  - Strip trailing `" - Topic"` (YouTube auto-generated artist channels).
  - Strip trailing `" Official"` / `" - Official"` / `" VEVO"` / `"VEVO"` (when a non-empty artist stem remains).
- Add `split_title_artist(title: &str) -> Option<(String, String)>`:
  - When `title` has a separator (`" - "`, `" – "`, `" — "`) and the right side is not purely an edition/video noise tag, return `(cleaned_left_artist, cleaned_right_title)`.
  - In `lrclib()` and `netease()`: try the original `(title, artist)` queries first; if `split_title_artist(&req.title)` yields a distinct `(parsed_artist, parsed_title)`, also try `(parsed_title, parsed_artist)` before giving up (still preserving NetEase's strict exact/cleaned title + artist + ±3 s duration check).
  - Keep disk cache path keyed by raw `(req.title, req.artist)` for full backward compatibility.

#### C. UI & State Integration (`src/main.rs`)
- Add `lyrics::Status::Unsupported`.
- In `State::fetch_lyrics()`:
  - When `!self.media.lyrics_allowed` (for a non-idle track), set `self.lyrics_key.clear()`, set `self.lyrics = lyrics::Status::Unsupported`, reset scroll/height caches, and return without sending any `lyrics::Request`.
- In the `0x8001` media handler:
  - Calling `s.request_lyrics()` on incoming `Media` snapshots naturally triggers a lookup as soon as `media.lyrics_allowed` flips from `false` → `true` (because `self.lyrics_key` was empty while `Unsupported`).
- Existing `collapsed_lyrics_active()` and `lyrics_retryable()` automatically return `false` for `Status::Unsupported`.
- In `lyrics_view()`:
  - Handle `Status::Unsupported` **before** the `s.lyrics_key.is_empty()` idle check, displaying `"Lyrics aren't shown for this site"` in `TERTIARY`.
- `State::lyrics_on` is never toggled off automatically, so lyrics resume immediately when returning to Spotify, YouTube, or any allowlisted web music platform.

---

## 6. Left to the Builder / Implementation Plan

- Exact helper factoring and Win32 window-enumeration implementation in `src/media.rs` (sharing or mirroring process-name lookup style from `src/volume.rs`).
- Comprehensive unit tests in `src/media.rs`, `src/lyrics.rs`, and `src/main.rs`.
- Updating `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md` (if needed), and `UNRELEASED.md` in the same PR.
- Creating branch `feat/browser-lyrics-allowlist` off `dev`, verifying `cargo test`, `cargo build --release`, and `cargo run --release -- --smoke-test`.
