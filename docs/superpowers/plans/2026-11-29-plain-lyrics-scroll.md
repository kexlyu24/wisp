# Plain Lyrics Display & Estimated Auto-Scroll Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Display LRCLIB's `plainLyrics` in the expanded lyrics panel with even-spaced auto-scroll estimated from `play_pos / duration`, reusing manual wheel scrolling and the centered **Follow** pill.

**Architecture:** Upgrade `lyrics::Status::Plain` to `Status::Plain(Vec<String>)` with a clean `parse_plain()` helper and `#plain\n<lines>` disk cache format (treating legacy empty `#plain\n` files as a cache miss so they re-fetch once). In `src/main.rs`, extend `lyric_target()`, `scroll_lyrics_by()`, `advance()`, and `lyrics_view()` to support `Status::Plain(lines)` without click-to-seek and without showing estimated lines in the collapsed notch.

**Tech Stack:** Rust (`stable-x86_64-pc-windows-gnu`), raw Win32/GDI/GDI+ (`src/lyrics.rs`, `src/main.rs`), `cargo test`.

**Spec:** [docs/superpowers/specs/2026-11-29-plain-lyrics-scroll-design.md](../specs/2026-11-29-plain-lyrics-scroll-design.md)

## Global Constraints

- **Windows-only build:** Wisp targets `x86_64-pc-windows-gnu`; verify via Windows/GitHub Actions CI (`cargo build --release`, `cargo test`, `cargo run --release -- --smoke-test`).
- **Privacy:** Zero new network calls or endpoints; uses LRCLIB's existing `plainLyrics` field.
- **Visual language & drawing:** Same Apple dark-mode typography, `cached_text` rendering, and centered **Follow** pill as synced lyrics.
- **Storage hygiene:** Remove `target/` cache if any local build is run.

## Review Focus

- **Legacy `#plain\n` disk cache files:** `decode_cache("#plain\n", now)` must return `None` (cache miss) so previously cached unsynced tracks automatically re-fetch `plainLyrics` once.
- **Zero or negative track duration (`duration <= 0`):** `lyric_target()` must return `0.0` (never `NaN` or `inf` from division by zero) and still allow manual wheel scrolling.
- **Single-line plain lyrics (`lines.len() == 1`):** `lyric_target()` returns `0.0` and `scroll_lyrics_by()` returns `false` (no manual scroll or Follow pill).
- **No click-to-seek on plain lyrics:** `lyrics_view()` must clear `lyric_hits` and NOT push line hit rects for `Status::Plain(_)`, so clicking a plain lyric line never seeks playback.
- **Collapsed-notch isolation:** `collapsed_lyrics_active()` must remain `false` for `Status::Plain(_)`, and `lrclib()` must keep preferring `Status::Synced` / `Status::Instrumental` over `Status::Plain`.

---

### Task 1: Store & cache `plainLyrics` in `src/lyrics.rs`

**Files:**
- Modify: `src/lyrics.rs:22-26` (`Status::Plain(Vec<String>)`)
- Modify: `src/lyrics.rs:141`, `src/lyrics.rs:218-236` (`fetch` / `lrclib` preserving first `Plain(lines)`)
- Modify: `src/lyrics.rs:878-907` (`encode_cache`, `decode_cache`)
- Modify: `src/lyrics.rs:970-985` (`parse_record`, `parse_plain`)
- Test: `src/lyrics.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `json_strings(json, "plainLyrics")`.
- Produces:
  - `pub enum Status { ..., Plain(Vec<String>), ... }`
  - `pub fn parse_plain(src: &str) -> Vec<String>` — trims each line, strips leading/trailing blank lines, collapses consecutive blank lines, skips blank-only input.

- [ ] **Step 1: Write/update failing unit tests in `src/lyrics.rs`**

- Update existing `Status::Plain` assertions (`parse_record` and `cache_round_trip_and_expiry`) to match `Status::Plain(Vec<String>)`.
- Add `parse_plain_trims_and_preserves_lines` and `decode_cache_treats_legacy_empty_plain_as_miss`:
  - `parse_plain("  Line 1 \r\n\n\nLine 2  \n")` -> `vec!["Line 1", "Line 2"]` (or non-empty trimmed lines).
  - `decode_cache("#plain\n", 1000)` -> `None`.
  - `encode_cache(&Status::Plain(vec!["A".into(), "B".into()]), 1000)` round-trips via `decode_cache` to `Some(Status::Plain(vec!["A".into(), "B".into()]))`.

- [ ] **Step 2: Implement `Status::Plain(Vec<String>)`, `parse_plain`, `lrclib`, `encode_cache`, `decode_cache`**

- In `lrclib()`, change `plain: bool` to `plain: Option<Vec<String>>`; keep the first non-empty `Status::Plain(lines)` seen while continuing to search for `Synced` / `Instrumental`, returning `Status::Plain(lines)` if no synced result is found.
- In `parse_record()`, extract `plainLyrics` via `parse_plain(&text)` and return `Status::Plain(lines)` when `!lines.is_empty()`.
- In `encode_cache()`, write `"#plain\n"` followed by each line + `'\n'`.
- In `decode_cache()`, for `"#plain"` parse `body` with `parse_plain(body)` and return `Some(Status::Plain(lines))` only if `!lines.is_empty()`, else `None`.

- [ ] **Step 3: Commit**

```bash
git add src/lyrics.rs
git commit -m "feat(lyrics): preserve and cache plainLyrics lines in Status::Plain

Co-Authored-By: Antigravity <noreply@google.com>"
```

---

### Task 2: Render & auto-scroll `Status::Plain` in `src/main.rs` + update docs

**Files:**
- Modify: `src/main.rs:1568-1620` (`lyric_target`, `scroll_lyrics_by`)
- Modify: `src/main.rs:2540-2560` (`advance` scrollable check)
- Modify: `src/main.rs:5250-5365` (`lyrics_view` rendering for both `Synced` and `Plain`, no `lyric_hits` for `Plain`)
- Modify: `src/main.rs:12115-12130` (update existing test + add plain lyrics unit tests)
- Modify: `docs/BEHAVIOR.md:51`, `CLAUDE.md:53`, `README.md:22`

**Interfaces:**
- Consumes: `lyrics::Status::Plain(Vec<String>)` from Task 1.
- Produces:
  - `State::lyric_target(&self) -> f64` supporting `Status::Plain(lines)`: returns `0.` if `lines.len() <= 1 || self.media.duration <= 0`, else `(self.play_pos / self.media.duration as f64).clamp(0., 1.) * (lines.len() - 1) as f64`.
  - `State::scroll_lyrics_by()` and `State::advance()` supporting both `Status::Synced(l)` and `Status::Plain(l)` when `l.len() > 1`.
  - `lyrics_view()` rendering `Status::Plain(lines)` without pushing to `lyric_hits`.

- [ ] **Step 1: Add unit tests in `src/main.rs` (`mod tests`)**

- Update `lyric_manual_scroll_ignores_single_line_and_non_synced` to test `Status::Plain(vec![])` and `Status::Plain(vec!["Only one".into()])` (ignored), while `Status::Plain` with 5 lines is scrollable.
- Add `plain_lyrics_target_estimates_evenly_handles_zero_duration_and_stays_out_of_collapsed`:
  - 5 plain lines, `duration = 200`, `play_pos = 100.0` → `lyric_target() == 2.0`; `play_pos = 0.0` → `0.0`; `play_pos = 250.0` → `4.0`.
  - `duration = 0` → `lyric_target() == 0.0` (not NaN).
  - `collapsed_lyrics_active()` is `false` even when `lyrics_on = true` and `settings.collapsed_lyrics = true`.
  - `scroll_lyrics_by(-120.0, now)` returns `true` and arms `lyric_manual_until`.

- [ ] **Step 2: Implement `lyric_target`, `scroll_lyrics_by`, `advance`, and `lyrics_view` in `src/main.rs`**

- In `lyrics_view()`, extract `(lines_text, is_synced)` or render both `Status::Synced(lines)` and `Status::Plain(lines)` through the shared layout/clip/fade/Follow-pill path, only pushing to `lyric_hits` when `is_synced` is `true` (and always clearing `lyric_hits` first).
- Update `docs/BEHAVIOR.md`, `CLAUDE.md`, and `README.md` to document plain lyrics display with duration-estimated auto-scroll.

- [ ] **Step 3: Commit**

```bash
git add src/main.rs docs/BEHAVIOR.md CLAUDE.md README.md
git commit -m "feat(lyrics): display plain lyrics with duration-estimated auto-scroll

Co-Authored-By: Antigravity <noreply@google.com>"
```
