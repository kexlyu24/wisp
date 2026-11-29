# Scrollable Lyrics & Follow Button Design

**Date:** 2026-11-29
**Branch:** `feat/scrollable-lyrics` (off `dev`)
**Scope:** Small, focused feature change in `src/main.rs` (+ unit tests and doc updates in `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`).

## Intent & Why

Currently, Wisp's expanded lyrics view (`lyrics_view` in `src/main.rs`) is strictly locked to the currently sung line (`lyric_target()`), and scrolling the mouse wheel anywhere on the Now Playing tab switches notch pages. Users cannot scroll ahead or back to read other parts of a song's lyrics without seeking playback. Adding manual scrolling with a **Follow** button lets users browse synced lyrics freely and return to the active sung line with one click (or automatically after a short idle pause).

## Goals, Non-Goals & Anti-Goals

- **Goals:**
  - Allow vertical mouse-wheel scrolling inside the expanded synced lyrics viewport (`y` in `100.0 .. panel_h - 84.0`) when lyrics are open (`lyrics_t == 1.0`).
  - Show a subtle Apple dark-mode **Follow** floating pill at the bottom-right of the lyrics viewport (Option A) whenever the user has manually scrolled away from live following.
  - Return smoothly to live following (and hide **Follow**) when the user:
    1. Clicks the **Follow** button,
    2. Clicks any lyric line to seek,
    3. Switches tracks, closes/collapses the notch, or toggles lyrics off, or
    4. Stops scrolling for **6 seconds** (auto-follow timeout).
  - Keep collapsed-notch live lyrics completely unaffected by manual scrolling in the expanded panel.
- **Non-Goals:**
  - Drag-to-scroll / scrollbar thumb UI.
  - Plain (unsynced) lyrics rendering (remains `"Lyrics for this song aren't time-synced"`).
  - Changing horizontal wheel / header wheel page-switching behavior.
- **Anti-Goals:**
  - Breaking collapsed live lyrics by reusing `lyric_scroll` for manual scroll.
  - Clicking **Follow** accidentally triggering a lyric-line seek underneath it.
  - Violating Wisp's visual language (no card borders, no new accent colors) or frame-pacing / reduced-motion rules.

## Constraints

- **Visual language (`AGENTS.md`):** Apple dark mode (`WHITE` / `SECONDARY` / `TERTIARY`, subtle dark pill fill with hover feedback, no borders, no new accent colors).
- **Drawing (`AGENTS.md`):** All text goes through `cached_text` (via `text_opt`), never raw GDI straight into the frame DIB; shared layout constants live near the top of `src/main.rs`.
- **Frame pacing & motion (`AGENTS.md`):** While the 6-second auto-follow timer is active or the scroll/button springs are moving, keep frame pacing at least `PACE_AMBIENT` (and `PACE_MOTION` during active spring motion). Respect `reduced_motion` by snapping `lyric_view_scroll` and `lyric_follow_t` instead of springing.
- **Storage note:** After building/testing, clean `target/` build cache to conserve disk space.

## Approaches Considered

1. **Separate line-index scroll spring (`lyric_view_scroll` / `lyric_view_vel`) — Chosen**
   - Keeps `lyric_scroll` dedicated to `lyric_target()` for collapsed-notch lyrics and active-line tracking.
   - Adds `lyric_view_scroll`, `lyric_view_vel`, `lyric_manual_until: Option<Instant>`, `lyric_manual_target: f64`, and `lyric_follow_t` / `lyric_follow_tv` to `State`.
   - Fits directly into `lyrics_view()`'s existing line-index interpolation (`tops[i0]`..`tops[i0+1]`), avoids first-frame height-measurement races, and glides smoothly back to `lyric_target()` when returning to Follow.
2. **Pixel-offset manual scroll (`lyric_px_offset: f64`) — Rejected**
   - Offers finer pixel scrolling on multi-line wrapped lyrics, but requires synchronizing pixel offsets with lazily measured `lyric_heights` across DPI/resize changes and converting back to `lyric_target()` on Follow.

## Agreed Behavior & Visual Design

- **Wheel routing (`WM_MOUSEWHEEL` / `0x020A`):**
  - When `s.usable()`, `s.active_tab == TAB_MUSIC`, `s.lyrics_t == 1.0`, `matches!(s.lyrics, lyrics::Status::Synced(ref l) if l.len() > 1)`, and cursor `y` is inside the lyrics viewport (`100.0 .. s.panel_h - 84.0`), vertical wheel scrolls `lyric_manual_target` (clamped to `0.0 ..= (n - 1) as f64`), sets/refreshes `lyric_manual_until = Some(now + 6s)`, and consumes the event (`return 0`).
  - Vertical wheel in the header / outside the viewport and horizontal wheel (`0x020E`) continue switching notch pages as before.
- **Follow button (Option A — bottom-right floating pill inside lyrics viewport):**
  - Positioned at the bottom-right corner of the lyrics area (`MEDIA_R` right-aligned, just above `bottom = panel_h - 84.0`), faded in/out by `lyric_follow_t`.
  - Rendered with a dark translucent pill (`rgb(44, 44, 46)`, brighter on hover) and `WHITE` `"Follow"` label via `text_opt` / `cached_text`.
  - Hit code checked **before** `lyric_hits` (`9000+i`) in `music_hit()` so clicking Follow never seeks a lyric line behind it.
- **Visual readability while browsing:**
  - The currently sung line (`lyric_scroll`) remains highlighted at full brightness; while in manual mode, non-active lines get a slightly higher base opacity (~`0.55` vs `0.30`) so scrolled lines remain comfortable to read.
- **Auto-reset triggers:**
  - Clicking **Follow**, clicking any lyric line (seek), track change (`fetch_lyrics` reset), collapsing the notch (`!self.expanded`), toggling lyrics off (`!self.lyrics_on`), or 6 seconds elapsing past `lyric_manual_until`.

## Left to the Builder

- Exact scroll step per wheel notch (e.g. ~1.0–1.5 lines per 120 wheel delta, supporting smooth touchpad deltas cleanly).
- Exact pill dimensions/padding constants near the top of `src/main.rs` and hit-code number (e.g. `hit = 9`).
- Unit tests covering wheel interception vs header tab-switch, clamping, Follow hit priority over lyric lines, auto-follow expiry, collapsed-lyrics isolation, and `reduced_motion` snapping.
