# Plain (Unsynced) Lyrics Display & Estimated Auto-Scroll Design

**Date:** 2026-11-29
**Branch:** `feat/plain-lyrics-scroll` (off `dev`)
**Scope:** Small, focused feature change in `src/lyrics.rs` and `src/main.rs` (+ unit tests and doc updates in `docs/BEHAVIOR.md`, `CLAUDE.md`, `README.md`).

## Intent & Why

When LRCLIB only has `plainLyrics` (no LRC timestamps) for a song, Wisp currently discards the text and displays `"Lyrics for this song aren't time-synced"`. Users want to see the actual lyrics and have them gently auto-scroll with playback progress (`play_pos / duration`), while reusing the existing manual scroll + centered **Follow** pill.

## Goals, Non-Goals & Anti-Goals

- **Goals:**
  - Preserve `plainLyrics` lines in `lyrics::Status::Plain(Vec<String>)` when LRCLIB returns unsynced lyrics (and NetEase has no synced lyrics).
  - Persist plain lyrics lines in the `%APPDATA%\Wisp\lyrics\` disk cache (`#plain\n<lines>`), and treat legacy empty `#plain\n` cache files as a cache miss so they re-fetch once.
  - Render `Status::Plain(lines)` in `lyrics_view()` with even-spaced auto-scroll estimated from `play_pos / duration` (`(play_pos / duration).clamp(0.0, 1.0) * (n - 1) as f64`, or `0.0` when `duration <= 0`).
  - Reuse manual wheel scrolling + centered **Follow** pill + 6-second auto-follow timeout for `Status::Plain(lines)` when `lines.len() > 1`.
- **Non-Goals:**
  - BPM detection or external BPM APIs (violates privacy rules / unnecessary complexity).
  - Click-to-seek on plain lyrics lines (no real timestamps exist).
  - Showing estimated plain lyrics in the collapsed-notch live lyrics pill.
- **Anti-Goals:**
  - Breaking synced lyrics priority (LRCLIB synced and NetEase synced must still win over `plainLyrics`).
  - Showing blank/empty lines as broken layouts or crashing on 0-duration tracks.

## Constraints

- **Privacy (`AGENTS.md`):** Zero new network endpoints; uses the `plainLyrics` field already returned by LRCLIB.
- **Visual language & drawing (`AGENTS.md`):** Same Apple dark-mode typography and `cached_text` rendering as synced lyrics.
- **Storage hygiene:** Clean `target/` build cache after local builds/tests if created.

## Approaches Considered

1. **Even-spaced proportional estimation (`play_pos / duration * (n - 1)`) — Chosen**
   - Simple, predictable, and directly maps playback progress across all lines.
2. **Character-length weighted estimation — Rejected**
   - Adds weighting complexity; user preferred the simpler even-spaced mapping.

## Agreed Behavior

- **Parsing & caching (`src/lyrics.rs`):**
  - `Status::Plain(Vec<String>)` stores trimmed non-empty lines (or preserves stanza spacing cleanly without leading/trailing blanks) from `plainLyrics`.
  - `encode_cache` writes `#plain\n` followed by lines joined with `\n`.
  - `decode_cache` returns `None` (cache miss) for legacy `#plain\n` files with no lines, and `Some(Status::Plain(lines))` when lines are present.
  - LRCLIB/NetEase fallback keeps `Status::Plain(lines)` if NetEase has no synced lyrics.
- **UI & scrolling (`src/main.rs`):**
  - `lyric_target()` returns `(self.play_pos / self.media.duration as f64).clamp(0., 1.) * (lines.len().saturating_sub(1) as f64)` for `Status::Plain(lines)` (or `0.` if `duration <= 0` or `lines.len() <= 1`).
  - `lyrics_view()` renders `Status::Plain(lines)` with the same spring-driven `lyric_view_scroll`, edge fades, and floating centered **Follow** pill, but does **not** push entries to `lyric_hits` (so clicking a line does not seek).
  - `collapsed_lyrics_active()` stays `false` for `Status::Plain(_)`.
  - `scroll_lyrics_by()` and `advance()` allow manual scrolling + 6 s auto-follow for both `Status::Synced(l)` and `Status::Plain(l)` when `l.len() > 1`.

## Left to the Builder

- Exact line-cleaning helper for `plainLyrics` (handling `\r\n`, trimming whitespace, collapsing excessive blank lines).
- Unit tests in `src/lyrics.rs` (parsing, cache round-trip, legacy `#plain` miss) and `src/main.rs` (`lyric_target` proportional math, zero-duration handling, manual scroll + Follow on `Plain`, no click-to-seek, collapsed-lyrics isolation).
