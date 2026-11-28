# Browser Lyrics Allowlist & YouTube Lyrics Support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restrict browser lyrics lookups to an allowlist of YouTube and web music platforms using Win32 window titles (keeping Now Playing visible for all sites) and normalize YouTube track/channel metadata so songs played on YouTube reliably match synced lyrics.

**Architecture:** `src/media.rs` evaluates `Media::lyrics_allowed` on its background polling thread: desktop players are always allowed, while `chrome`/`msedge` sessions inspect top-level browser window titles via existing Win32 APIs and correlate them with the SMTC track title/artist against an allowlist with sticky per-track caching. `src/lyrics.rs` adds `Status::Unsupported` and extends title/artist cleaning plus `"Artist - Title"` splitting for YouTube videos. `src/main.rs` gates `State::fetch_lyrics()` and `lyrics_view()` on `Media::lyrics_allowed` while keeping `State::lyrics_on` intact.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32 + `windows` crate `0.58` (no new dependencies or crate features), `serde_json`.

**Spec:** [docs/superpowers/specs/2026-11-29-browser-lyrics-allowlist-design.md](../specs/2026-11-29-browser-lyrics-allowlist-design.md)

## Global Constraints

- Windows 10/11 only (`stable-x86_64-pc-windows-gnu`); zero new Cargo dependencies and zero new `windows` crate feature flags (`Cargo.toml` stays untouched).
- No browser URL / address-bar scanning and no Windows UI Automation (`Win32_UI_Accessibility`).
- Browser window enumeration runs strictly on `src/media.rs`'s background thread, never on the UI thread.
- Privacy (`AGENTS.md`): never log browser window titles, track titles, or site names to `wisp.log`; never send LRCLIB/NetEase requests for non-allowlisted browser sites.
- Visual language (`AGENTS.md`): Apple dark mode (`WHITE` / `SECONDARY` / `TERTIARY`), no new accent colors, no card borders; text drawn through `cached_text`.
- Branch off `dev` (`feat/browser-lyrics-allowlist`), never commit directly to `dev` or `main`.
- Verification before completion: `cargo test`, `cargo build --release`, and `cargo run --release -- --smoke-test` (`PASS` in `smoke-result.txt`). Normal unit tests must not require a running browser, audio device, or network.

## Review Focus

1. **Multi-window false positive (idle YouTube window + playing Facebook/IG/TikTok window):** When Chrome has one window open on YouTube (idle) and a second window actively playing a Facebook/Instagram/TikTok video whose title appears in SMTC, `browser_lyrics_allowed` must return `false` (tested in Task 1).
2. **Microsoft Edge zero-width space (`\u{200b}`) & profile suffixes in window titles:** Edge formats titles as `"Song - YouTube - Personal - Microsoft\u{200b} Edge"`; suffix stripping must remove `\u{200b}` and profile segments so allowlist and playing-title patterns match reliably on Edge (tested in Task 1).
3. **YouTube title parsing edge cases (tempo tags, non-artist dashes, reupload channels):** `clean_title` must strip `(Official Music Video)`, `[4K]`, `| Lyrics`, etc. while preserving tempo-altering suffixes like `(slowed + reverb)` / `(sped up)`; `split_title_artist` must split `"Coldplay - Yellow (Official Video)"` into `("Coldplay", "Yellow")` without splitting `"Song - Remastered 2011"` or `"Song - Official Audio"` into a fake artist (tested in Task 2).
4. **Sticky allow mid-song + background-tab return (`false -> true`) transition:** Once a browser `(app, title, artist)` is verified as allowed, switching away from the music tab mid-song keeps `lyrics_allowed = true`; conversely, starting a track while hidden (`false`) and later focusing the YouTube tab flips `lyrics_allowed` to `true` and triggers a lookup (tested in Tasks 1 & 3).
5. **`Status::Unsupported` -> Idle transition and `lyrics_on` preservation:** Transitioning from an excluded browser video (`Status::Unsupported`, empty `lyrics_key`) to idle (`IDLE_TITLE`) must reset `lyrics` to `Status::NotFound` (not stay stuck on `Unsupported`), while keeping `lyrics_on` preserved across excluded videos so lyrics resume automatically when switching back to Spotify/YouTube (tested in Task 3).

---

### Task 1: Branch Setup + Browser Lyrics Allowlist & Window Correlation (`src/media.rs`)

**Files:**
- Modify: `src/media.rs:11-355` (add `Media::lyrics_allowed`, pure allowlist + sticky-state helpers, Win32 window-title collector, worker wiring, and unit tests)

**Interfaces:**
- Consumes: `crate::volume::process_name(pid: u32) -> String` (`src/volume.rs:74`)
- Produces:
  - `pub struct Media { ..., pub lyrics_allowed: bool }` (`src/media.rs`)
  - `pub fn strip_browser_suffix(window_title: &str) -> &str`
  - `pub fn browser_lyrics_allowed(title: &str, artist: &str, window_titles: &[String]) -> bool`
  - `pub fn lyrics_allowed_for(app: &str, title: &str, artist: &str, sticky_key: &mut Option<String>, window_titles: impl FnOnce() -> Vec<String>) -> bool`

- [ ] **Step 1: Create feature branch `feat/browser-lyrics-allowlist` off `dev` and commit spec + plan**

```bash
git checkout -b feat/browser-lyrics-allowlist dev
git add docs/superpowers/specs/2026-11-29-browser-lyrics-allowlist-design.md docs/superpowers/plans/2026-11-29-browser-lyrics-allowlist.md
git commit -m "docs: add browser lyrics allowlist design spec and plan"
```

- [ ] **Step 2: Write failing unit tests in `src/media.rs`**

Add tests in `src/media.rs` (`mod tests`) covering:

```rust
#[test]
fn strips_chrome_and_edge_window_suffixes() {
    assert_eq!(
        strip_browser_suffix("Coldplay - Yellow - YouTube - Google Chrome"),
        "Coldplay - Yellow - YouTube"
    );
    assert_eq!(
        strip_browser_suffix("Coldplay - Yellow - YouTube - Personal - Microsoft\u{200b} Edge"),
        "Coldplay - Yellow - YouTube"
    );
    assert_eq!(
        strip_browser_suffix("Yellow • Coldplay - Work - Microsoft Edge"),
        "Yellow • Coldplay"
    );
    assert_eq!(strip_browser_suffix("YouTube Music"), "YouTube Music");
}

#[test]
fn browser_allowlist_accepts_youtube_and_web_music_platforms() {
    let cases = [
        ("Yellow", "Coldplay", "Coldplay - Yellow (Official Video) - YouTube - Google Chrome"),
        ("Yellow", "Coldplay", "Yellow - YouTube Music - Google Chrome"),
        ("Yellow", "Coldplay", "Yellow • Coldplay - Google Chrome"),
        ("Yellow", "Coldplay", "Yellow · Coldplay - Personal - Microsoft\u{200b} Edge"),
        ("Yellow", "Coldplay", "Spotify – Web Player - Google Chrome"),
        ("Yellow", "Coldplay", "▶ Yellow by Coldplay - Google Chrome"),
        ("Yellow", "Coldplay", "Yellow by Coldplay | Listen online for free on SoundCloud - Google Chrome"),
        ("Yellow", "Coldplay", "Yellow - Apple Music - Google Chrome"),
        ("Yellow", "Coldplay", "Yellow - Coldplay - Deezer - Google Chrome"),
        ("Yellow", "Coldplay", "Yellow - TIDAL - Microsoft\u{200b} Edge"),
        ("Yellow", "Coldplay", "Yellow | Coldplay - Bandcamp - Google Chrome"),
        ("Yellow", "Coldplay", "Amazon Music - Google Chrome"),
        ("Yellow", "Coldplay", "Qobuz - Google Chrome"),
        ("Yellow", "Coldplay", "Yellow - Audiomack - Google Chrome"),
        ("Yellow", "Coldplay", "Mixcloud - Google Chrome"),
        ("Yellow", "Coldplay", "Pandora - Google Chrome"),
        ("Yellow", "Coldplay", "JOOX - Google Chrome"),
        ("Yellow", "Coldplay", "网易云音乐 - Google Chrome"),
    ];
    for (title, artist, win) in cases {
        assert!(
            browser_lyrics_allowed(title, artist, &[win.to_string()]),
            "expected allow for window '{win}'"
        );
    }
}

#[test]
fn browser_allowlist_blocks_social_non_music_and_multi_window_mismatch() {
    let blocked = [
        ("Funny Reel", "creator", vec!["(2) Facebook - Google Chrome".into()]),
        ("Dance clip", "@user", vec!["Instagram - Google Chrome".into()]),
        ("Trend audio", "@user", vec!["Trend audio | TikTok - Personal - Microsoft\u{200b} Edge".into()]),
        ("News clip", "Channel", vec!["Breaking News / X - Google Chrome".into()]),
        ("Clip", "Streamer", vec!["Streamer - Twitch - Google Chrome".into()]),
        ("Episode 1", "Netflix", vec!["Netflix - Google Chrome".into()]),
        ("Random video", "Blog", vec!["My Blog Post - Google Chrome".into()]),
        ("Some Song", "Artist", vec![]),
        // Multi-window guard: Window 1 is idle on YouTube, Window 2 explicitly matches the Facebook video.
        (
            "Funny Cat Video",
            "Page",
            vec![
                "Bohemian Rhapsody - YouTube - Google Chrome".into(),
                "Funny Cat Video | Facebook - Google Chrome".into(),
            ],
        ),
        // Multi-window guard: Window 1 is idle YouTube, Window 2 is Instagram with title match.
        (
            "Summer Reel",
            "acct",
            vec![
                "Coldplay - Yellow - YouTube - Google Chrome".into(),
                "Summer Reel • Instagram - Google Chrome".into(),
            ],
        ),
        // Multi-window guard: Window 1 is a song on YouTube, Window 2 is a generic Facebook/IG window (neither title matches SMTC title).
        (
            "Unrelated Reel Caption",
            "creator",
            vec![
                "Coldplay - Yellow - YouTube - Google Chrome".into(),
                "Instagram - Google Chrome".into(),
            ],
        ),
    ];
    for (title, artist, wins) in blocked {
        assert!(
            !browser_lyrics_allowed(title, artist, &wins),
            "expected block for title='{title}' wins={wins:?}"
        );
    }
}

#[test]
fn sticky_allow_preserves_mid_song_and_recovers_on_tab_return() {
    let mut sticky = None;
    // Desktop player is always allowed without consulting browser windows.
    assert!(lyrics_allowed_for("spotify", "Yellow", "Coldplay", &mut sticky, || {
        panic!("desktop player must not scan browser windows")
    }));
    assert!(lyrics_allowed_for("spotifast", "Yellow", "Coldplay", &mut sticky, || vec![]));
    assert!(lyrics_allowed_for("applemusic", "Yellow", "Coldplay", &mut sticky, || vec![]));
    assert!(lyrics_allowed_for("soundcloud", "Yellow", "Coldplay", &mut sticky, || vec![]));

    // Browser song starts in a background tab while Facebook is foreground -> false.
    assert!(!lyrics_allowed_for("chrome", "Yellow", "Coldplay", &mut sticky, || {
        vec!["Facebook - Google Chrome".into()]
    }));
    // User focuses the YouTube tab mid-song -> flips to true and records sticky key.
    assert!(lyrics_allowed_for("chrome", "Yellow", "Coldplay", &mut sticky, || {
        vec!["Coldplay - Yellow - YouTube - Google Chrome".into()]
    }));
    // User switches back to Docs mid-song -> stays true for the same song.
    assert!(lyrics_allowed_for("chrome", "Yellow", "Coldplay", &mut sticky, || {
        vec!["Project Notes - Google Docs - Google Chrome".into()]
    }));
    // Next video is a Facebook Reel (different track) -> sticky resets, returns false.
    assert!(!lyrics_allowed_for("chrome", "Funny Reel", "creator", &mut sticky, || {
        vec!["Funny Reel | Facebook - Google Chrome".into()]
    }));
}
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `cargo test media::tests`
Expected: FAIL to compile (`strip_browser_suffix`, `browser_lyrics_allowed`, `lyrics_allowed_for` not found).

- [ ] **Step 4: Implement `Media::lyrics_allowed`, allowlist matching, and Win32 browser window collection in `src/media.rs`**

1. Add `pub lyrics_allowed: bool` to `Media` (`src/media.rs:12`). `default_media()` leaves it `false`.
2. Implement `pub fn strip_browser_suffix(window_title: &str) -> &str`:
   - Trim trailing whitespace.
   - Strip trailing `" - Google Chrome"` (case-insensitive) or `" - Microsoft\u{200b} Edge"` / `" - Microsoft Edge"` (case-insensitive), plus optional browser profile segment right before `" - Microsoft Edge"` / `" - Google Chrome"`? Wait: handle both `" - Microsoft\u{200b} Edge"` / `" - Microsoft Edge"` and optional `" - <profile>"` when Edge inserts profile name (e.g. find `" - microsoft\u{200b} edge"` or `" - microsoft edge"` at the end, strip it, and if the remaining title ends with `" - personal"` / `" - work"` / `" - profile "` etc. OR check if a known platform suffix sits before the profile segment — specifically, handle Edge's `" - Personal - Microsoft\u{200b} Edge"` / `" - Work - Microsoft\u{200b} Edge"` / `" - Profile N - Microsoft\u{200b} Edge"` and Chrome's `" - Google Chrome"` cleanly).
3. Implement `pub fn browser_lyrics_allowed(title: &str, artist: &str, window_titles: &[String]) -> bool`:
   - Normalize helper: lowercase, collapse whitespace, strip `\u{200b}` / `\u{feff}` zero-width chars.
   - Define `ALLOWED_BRANDS` (matching the spec's 17 platforms: `youtube`, `youtube music`, `spotify`, `soundcloud`, `apple music`, `deezer`, `tidal`, `bandcamp`, `amazon music`, `qobuz`, `audiomack`, `mixcloud`, `pandora`, `joox`, `netease cloud music`, `网易云音乐`, `anghami`, `napster`).
   - Define `is_allowlisted_brand_title(page_title: &str) -> bool`: true when the page title equals a brand, ends with `" - <brand>"`, `" – <brand>"`, `" | <brand>"`, `" · <brand>"`, `" • <brand>"`, `" on <brand>"`, or starts with `"<brand> – "` / `"<brand> - "` (e.g. `"Spotify – Web Player"`).
   - Define `is_standalone_player_title(page_title: &str) -> bool`: true when the normalized page title is a generic player/PWA home title without a specific track name (e.g. `"youtube music"`, `"spotify"`, `"spotify – web player"`, `"spotify - web player"`, `"apple music"`, `"soundcloud"`, `"deezer"`, `"tidal"`, `"amazon music"`, `"qobuz"`, `"pandora"`, `"audiomack"`, `"mixcloud"`, `"joox"`, `"netease cloud music"`, `"网易云音乐"`, `"anghami"`, `"napster"`).
   - Define `matches_playing_pattern(page_title: &str, title: &str, artist: &str) -> bool`: when both `title` and `artist` are non-empty and page title does not end with a known non-music site (`facebook`, `instagram`, `tiktok`, `twitch`, `netflix`, `reddit`, `/ x`, `twitter`), match Spotify Web (`"{title} • {artist}"` or `"{title} · {artist}"`) or SoundCloud (`"▶ {title} by {artist}"`, `"▶ {title}"` containing artist, or `"{title} by {artist}"`).
   - Define `correlates_with_track(page_title: &str, title: &str) -> bool`: normalized `page_title` contains normalized `title` (or when `title.chars().count() >= 18`, contains the first 18 chars of normalized `title` to tolerate browser title truncation).
   - Correlation algorithm:
     - First pass over stripped window titles that satisfy `correlates_with_track(page, title)` OR `matches_playing_pattern(page, title, artist)`:
       - Track `matched_allowed` and `matched_other`.
       - If any correlated window satisfies `is_allowlisted_brand_title(page) || matches_playing_pattern(page, title, artist)` → return `true`.
       - If any correlated window exists and none is allowlisted → return `false`.
     - Second pass (only when NO window title correlated with SMTC `title`):
       - Return `true` only if at least one window has `is_standalone_player_title(page)` AND no window carries a non-music social title (`facebook`, `instagram`, `tiktok`, `twitch`, `netflix`, `reddit`, `/ x`). (Note: an idle YouTube window showing a *different* video like `"Bohemian Rhapsody - YouTube"` is NOT a standalone player title, so it will NOT falsely approve an unrelated Reel!)
4. Implement `pub fn lyrics_allowed_for(app: &str, title: &str, artist: &str, sticky_key: &mut Option<String>, window_titles: impl FnOnce() -> Vec<String>) -> bool`:
   - If `title.is_empty() || title == IDLE_TITLE`: clear `*sticky_key = None`, return `false`.
   - If `matches!(app, "spotify" | "spotifast" | "applemusic" | "soundcloud")`: `*sticky_key = None`, return `true`.
   - If `!matches!(app, "chrome" | "msedge")`: `*sticky_key = None`, return `false`.
   - Build `track_key = format!("{app}\0{title}\0{artist}")`.
   - If `sticky_key.as_deref() == Some(track_key.as_str())`: return `true`.
   - Call `browser_lyrics_allowed(title, artist, &window_titles())`; if `true`, store `*sticky_key = Some(track_key)` and return `true`; otherwise clear `*sticky_key = None` if it was for a different track and return `false`.
5. Implement `fn browser_window_titles(app: &str) -> Vec<String>` (using `windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible}`, `windows::Win32::Foundation::HWND`, and `crate::volume::process_name`):
   - Target `"chrome.exe"` for `"chrome"`, `"msedge.exe"` for `"msedge"`.
   - Walk top-level windows with `FindWindowExW`, filter `IsWindowVisible(curr).as_bool()` and `process_name(pid).eq_ignore_ascii_case(target_exe)`, read title via `GetWindowTextLengthW` + `GetWindowTextW` into a `Vec<u16>` buffer, and collect non-empty strings.
6. Wire `lyrics_allowed_for` into `media::start()` with a local `let mut sticky_lyrics_key: Option<String> = None;`, setting `media.lyrics_allowed` before sending on `tx` (note: do NOT skip `lyrics_allowed` update when `key == last` so a background tab becoming active flips `lyrics_allowed` from `false` to `true`!).

- [ ] **Step 5: Run tests to verify Task 1 passes**

Run: `cargo test media::tests`
Expected: PASS (all new and existing `media` unit tests pass).

- [ ] **Step 6: Commit Task 1**

```bash
git add src/media.rs
git commit -m "feat(media): add Win32 window-title browser allowlist for lyrics"
```

---

### Task 2: YouTube & Web-Music Lyrics Normalization (`src/lyrics.rs`)

**Files:**
- Modify: `src/lyrics.rs:18-376`, `src/lyrics.rs:401-430`, `src/lyrics.rs:601-798`

**Interfaces:**
- Consumes: none beyond existing `src/lyrics.rs`
- Produces:
  - `pub enum Status { ..., Unsupported }`
  - `pub fn clean_title(title: &str) -> String` (extended for YouTube noise tags)
  - `pub fn clean_artist(artist: &str) -> String` (strips ` - Topic`, ` Official`, `VEVO`)
  - `pub fn split_title_artist(title: &str) -> Option<(String, String)>`
  - `fn lrclib_urls(req: &Request) -> Vec<String>` (used by `lrclib()` and unit-tested directly)

- [ ] **Step 1: Write failing unit tests in `src/lyrics.rs`**

Add tests in `src/lyrics.rs` (`mod tests`):

```rust
#[test]
fn cleans_youtube_titles_and_artists_while_preserving_tempo_variants() {
    assert_eq!(
        clean_title("Yellow (Official Music Video)"),
        "Yellow"
    );
    assert_eq!(
        clean_title("Yellow [Official Audio] [4K]"),
        "Yellow"
    );
    assert_eq!(
        clean_title("Yellow | Official Lyric Video"),
        "Yellow"
    );
    assert_eq!(
        clean_title("Yellow - Official Video"),
        "Yellow"
    );
    assert_eq!(
        clean_title("Nightcall (Official MV)"),
        "Nightcall"
    );
    // Tempo-changing variants stay intact so synced timestamps don't drift.
    assert_eq!(
        clean_title("Yellow (slowed + reverb)"),
        "Yellow (slowed + reverb)"
    );
    assert_eq!(
        clean_title("Yellow (Sped Up)"),
        "Yellow (Sped Up)"
    );
    assert_eq!(clean_artist("Coldplay - Topic"), "Coldplay");
    assert_eq!(clean_artist("Coldplay Official"), "Coldplay");
    assert_eq!(clean_artist("Coldplay VEVO"), "Coldplay");
    assert_eq!(clean_artist("TaylorSwiftVEVO"), "TaylorSwift");
    assert_eq!(clean_artist("VEVO"), "VEVO");
}

#[test]
fn splits_youtube_artist_dash_title_without_false_splits() {
    assert_eq!(
        split_title_artist("Coldplay - Yellow (Official Music Video)"),
        Some(("Coldplay".into(), "Yellow".into()))
    );
    assert_eq!(
        split_title_artist("Daft Punk – Instant Crush (Official Audio) [HD]"),
        Some(("Daft Punk".into(), "Instant Crush".into()))
    );
    assert_eq!(
        split_title_artist("Artist — Track Name | Lyrics"),
        Some(("Artist".into(), "Track Name".into()))
    );
    // Edition / video suffixes after " - " are NOT split into fake artists.
    assert_eq!(split_title_artist("Yellow - Remastered 2011"), None);
    assert_eq!(split_title_artist("Yellow - Official Video"), None);
    assert_eq!(split_title_artist("Yellow"), None);
}

#[test]
fn lrclib_urls_include_youtube_split_fallback_queries() {
    let req = request("Coldplay - Yellow (Official Music Video)", "7clouds", 267);
    let urls = lrclib_urls(&req);
    assert!(urls.iter().any(|u| {
        u.contains("track_name=Yellow") && u.contains("artist_name=Coldplay")
    }));
    assert!(urls.iter().any(|u| u.contains("q=Coldplay%20Yellow")));
}

#[test]
fn unsupported_status_is_never_cached() {
    assert!(encode_cache(&Status::Unsupported, 0).is_none());
}

#[test]
fn netease_pick_song_matches_topic_channel_and_split_youtube_title() {
    let json = r#"{"result":{"songs":[
        {"id":4,"name":"Yellow","duration":266773,"artists":[{"name":"Coldplay"}]}]}}"#;
    assert_eq!(
        pick_song(json, &request("Yellow (Official Video)", "Coldplay - Topic", 267)),
        Some(4)
    );
    let yt = request("Coldplay - Yellow (Official Music Video)", "7clouds", 267);
    let (artist, title) = split_title_artist(&yt.title).unwrap();
    assert_eq!(pick_song(json, &request(&title, &artist, yt.duration)), Some(4));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test lyrics::tests`
Expected: FAIL to compile (`clean_artist`, `split_title_artist`, `lrclib_urls`, `Status::Unsupported` not found).

- [ ] **Step 3: Implement YouTube normalization and `Status::Unsupported` in `src/lyrics.rs`**

1. Add `Unsupported` variant to `pub enum Status`, and add `Status::Unsupported` to the `return None` arm in `encode_cache`.
2. Define shared noise keyword helper for YouTube video/audio tags (`official`, `music video`, `lyric video`, `lyrics video`, `lyrics`, `with lyrics`, `visualizer`, `audio`, `mv`, `m/v`, `4k`, `hd`, `hq`, `full song`, `full audio`, `video clip`, `clip officiel`, `topic`) alongside existing edition noise (`remaster`, `live`, `edit`, `version`, `mono`, `stereo`, `mix`, `bonus`, `deluxe`), keeping tempo tags (`slowed`, `sped up`, `nightcore`, `8d`) out of the noise list so they are preserved.
3. Update `pub fn clean_title(title: &str) -> String`:
   - Strip trailing `" | ..."` when the right side contains a noise keyword.
   - Strip trailing `" - ..."` / `" – ..."` / `" — ..."` when the right side contains a noise keyword (after checking bracketed/parenthetical noise too, so `"Yellow (Official Video) - 4K"` cleans cleanly to `"Yellow"`).
   - Strip `(...)` and `[...]` whose inner text starts with `feat`/`ft.`/`with ` or matches any noise keyword (note: for short tokens like `mv`, `hd`, `hq`, `4k`, `audio`, match as standalone word or whole inner string so words like `"Shadow"` or `"Audiophile"` are not falsely stripped!).
   - Keep existing `loosens_titles_and_artists` assertions passing verbatim (`"Love (Is Strange)"`, `"Hey - Jude"`, etc.).
4. Implement `pub fn clean_artist(artist: &str) -> String`:
   - Trim whitespace; strip case-insensitive trailing `" - topic"`, `" - official"`, `" official"`, `" vevo"`, or `"vevo"` only if the remaining trimmed stem is non-empty.
   - Call `clean_artist` inside `primary_artist` before/after splitting multi-artist separators so all callers (`lrclib`, `netease`, `pick_song`) automatically benefit.
5. Implement `pub fn split_title_artist(title: &str) -> Option<(String, String)>`:
   - First check `" - "`, `" – "`, `" — "` separators on the original title.
   - Do NOT split if the raw right-hand side is purely an edition/video noise tail (e.g., `"Remastered 2011"`, `"Official Video"`, `"Official Audio"`).
   - Clean left side with `primary_artist` and right side with `clean_title`; return `Some((left, right))` when both are non-empty.
6. Extract `fn lrclib_urls(req: &Request) -> Vec<String>` from `lrclib()`:
   - Preserve existing URL order (`/get`, raw `/search`, cleaned `/search`, `q=`).
   - When `split_title_artist(&req.title)` yields `(parsed_artist, parsed_title)` distinct from `(artist, title)`, append `/api/search?track_name=<parsed_title>&artist_name=<parsed_artist>` and `/api/search?q=<parsed_artist> <parsed_title>` (deduplicating URLs).
7. Update `netease()` to try a second lookup using `split_title_artist(&req.title)` (constructing a temporary `Request` with `parsed_title`, `parsed_artist`, and the same `req.duration`) only when the primary `netease_search(client, req)` returns `None`. `pick_song` retains its strict title + artist + ±3 s length check.

- [ ] **Step 4: Run tests to verify Task 2 passes**

Run: `cargo test lyrics::tests`
Expected: PASS (all new and existing `lyrics` unit tests pass).

- [ ] **Step 5: Commit Task 2**

```bash
git add src/lyrics.rs
git commit -m "feat(lyrics): normalize YouTube titles/artists and add Unsupported status"
```

---

### Task 3: Gate Lyrics Fetching & UI State in `src/main.rs`

**Files:**
- Modify: `src/main.rs:1568-1610` (`State::fetch_lyrics`), `src/main.rs:5105-5114` (`lyrics_view`), `src/main.rs:11223+` (unit tests)

**Interfaces:**
- Consumes: `media::Media::lyrics_allowed` (Task 1), `lyrics::Status::Unsupported` (Task 2)
- Produces: gated `State::fetch_lyrics()` and `lyrics_view()` UI handling

- [ ] **Step 1: Write failing unit tests in `src/main.rs`**

Add unit tests in `src/main.rs` (`mod tests`, using `create_test_state()`):

```rust
#[test]
fn browser_lyrics_gate_skips_excluded_sites_and_resumes_when_allowed() {
    let mut s = create_test_state();
    let (tx, rx) = std::sync::mpsc::channel();
    s.lyrics_tx = Some(tx);
    s.lyrics_on = true;
    s.settings.collapsed_lyrics = true;

    // 1. Excluded browser video (e.g. Facebook/IG/TikTok): no request sent, Unsupported set, lyrics_on kept.
    s.media = media::Media {
        title: "Funny Reel".into(),
        artist: "@creator".into(),
        app: "chrome".into(),
        playing: true,
        lyrics_allowed: false,
        ..Default::default()
    };
    s.request_lyrics();
    assert!(rx.try_recv().is_err(), "must not send lyrics request for excluded site");
    assert!(matches!(s.lyrics, lyrics::Status::Unsupported));
    assert!(s.lyrics_on, "lyrics_on preference must be preserved");
    assert!(!s.collapsed_lyrics_active());
    assert!(!s.lyrics_retryable());

    // 2. Same browser track becomes allowed (e.g. user returns to YouTube tab) -> immediately fetches.
    s.media.lyrics_allowed = true;
    s.request_lyrics();
    let req = rx.try_recv().expect("expected lyrics request once allowed");
    assert_eq!(req.title, "Funny Reel");
    assert!(matches!(s.lyrics, lyrics::Status::Loading));

    // 3. Switch back to an excluded site, then go idle -> Unsupported resets to NotFound when idle.
    s.media = media::Media {
        title: "Another Reel".into(),
        artist: "@creator".into(),
        app: "msedge".into(),
        playing: true,
        lyrics_allowed: false,
        ..Default::default()
    };
    s.request_lyrics();
    assert!(rx.try_recv().is_err());
    assert!(matches!(s.lyrics, lyrics::Status::Unsupported));

    s.media = media::Media {
        title: media::IDLE_TITLE.into(),
        artist: media::IDLE_ARTIST.into(),
        lyrics_allowed: false,
        ..Default::default()
    };
    s.request_lyrics();
    assert!(rx.try_recv().is_err());
    assert!(matches!(s.lyrics, lyrics::Status::NotFound));
    assert!(s.lyrics_key.is_empty());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test browser_lyrics_gate_skips_excluded_sites_and_resumes_when_allowed`
Expected: FAIL (currently sends a request and sets `Status::Loading` even when `lyrics_allowed == false`).

- [ ] **Step 3: Update `State::fetch_lyrics()` and `lyrics_view()` in `src/main.rs`**

1. In `State::fetch_lyrics(&mut self, fresh: bool)` (`src/main.rs:1568`):
   - Compute `playing_something` as today.
   - If `playing_something && !self.media.lyrics_allowed`:
     - If `!self.lyrics_key.is_empty() || !matches!(self.lyrics, lyrics::Status::Unsupported)`: clear `lyrics_key`, reset `lyric_scroll = -1.`, `lyric_vel = 0.`, clear `lyric_heights` and `lyric_hits`, set `self.lyrics = lyrics::Status::Unsupported`.
     - Return early (never sends to `lyrics_tx`).
   - When `!playing_something`: if `!self.lyrics_key.is_empty() || !matches!(self.lyrics, lyrics::Status::NotFound)`, clear `lyrics_key`, reset scroll/heights/hits, set `self.lyrics = lyrics::Status::NotFound`, and return.
   - Otherwise proceed with existing `key == self.lyrics_key` check and `lyrics_tx.send(request)`.
2. In `lyrics_view()` (`src/main.rs:5105`):
   - Add `lyrics::Status::Unsupported => return message("Lyrics aren't shown for this site"),` as the first arm of `match &s.lyrics` (before `_ if s.lyrics_key.is_empty()`).
3. Verify `State::lyrics_retryable()` and `State::collapsed_lyrics_active()` both evaluate to `false` for `Status::Unsupported` (already true by existing pattern matches).

- [ ] **Step 4: Run test to verify Task 3 passes**

Run: `cargo test browser_lyrics_gate_skips_excluded_sites_and_resumes_when_allowed`
Expected: PASS.

- [ ] **Step 5: Commit Task 3**

```bash
git add src/main.rs
git commit -m "feat(ui): gate lyrics lookup and view on browser allowlist"
```

---

### Task 4: Documentation & Full Verification

**Files:**
- Modify: `docs/BEHAVIOR.md` (Lyrics & Volume section: browser allowlist via Win32 window titles, Now Playing kept for all browser sites, YouTube title/artist cleaning)
- Modify: `CLAUDE.md` (`Lyrics & volume` and `src/media.rs` architecture notes)
- Modify: `README.md` (briefly mention YouTube / web music lyrics & privacy note if helpful, keeping README short)
- Modify: `UNRELEASED.md` (git-ignored Indonesian note of the change, do NOT `git add`)

**Interfaces:**
- Consumes: Tasks 1–3 complete

- [ ] **Step 1: Update `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`, and `UNRELEASED.md`**

- `docs/BEHAVIOR.md`: Document that Now Playing still shows all Chrome/Edge media sessions, while lyrics lookups are allowlisted to desktop players plus YouTube and recognized web music platforms matched via Chrome/Edge Win32 window titles (no URL/address-bar scanning, sticky per track, re-checked when returning to a tab), and document YouTube title/channel cleaning and `"Artist - Title"` splitting in `src/lyrics.rs`.
- `CLAUDE.md`: Add `Media::lyrics_allowed`, `browser_lyrics_allowed`, `Status::Unsupported`, `clean_artist`, and `split_title_artist` notes under `Lyrics & volume` and `src/media.rs`.
- `README.md`: Keep short; note under Synced lyrics that browser lyrics apply to YouTube and web music platforms (skipping social video sites).
- `UNRELEASED.md`: Add an Indonesian bullet under `## Sudah masuk ke dev` or pending-PR section describing the browser lyrics allowlist + YouTube lyrics normalization and its verification status (keep git-ignored).

- [ ] **Step 2: Run formatting check, unit tests, release build, and smoke test**

Run:
```powershell
cargo fmt --check
cargo test
cargo build --release
$p = Start-Process -FilePath .\target\release\wisp.exe -ArgumentList '--smoke-test' -PassThru
$p.WaitForExit()
Get-Content smoke-result.txt
```

Expected:
- `cargo fmt --check` exits 0 (run `cargo fmt` if needed and re-check)
- `cargo test` passes with 0 failures
- `cargo build --release` succeeds with 0 warnings/errors
- `smoke-result.txt` starts with `PASS`

- [ ] **Step 3: Commit documentation updates**

```bash
git add docs/BEHAVIOR.md CLAUDE.md README.md
git commit -m "docs: document browser lyrics allowlist and YouTube lyrics matching"
```
