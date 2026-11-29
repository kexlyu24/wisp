# Wisp — Behavior Reference

Detailed behavior and implementation notes. For an overview, see the [README](../README.md).

Original Rust Windows notch using Win32/GDI+, Windows media-session APIs, and the image crate. No forked application code.

## Run

`cargo build --release`, then open `target/release/wisp.exe`.

## Interface

Starts collapsed at 200×36 logical pixels showing only the clock; when playback starts (or a Pomodoro timer is active) the notch widens to 320×36 on the same spring that brings in the artwork and waveform, and narrows back when it stops. When music is playing, the collapsed view keeps the clock centered and adds the album artwork on the left and a compact playback activity indicator on the right; with lyrics on, the sung line takes the clock's place. When Spotify is paused or no music is playing, the collapsed view displays a sleek Apple-style clock (e.g. `14:32` in SF Pro Display Medium, centered horizontally and vertically in the notch) which updates live. Mode switching between Time Mode and Playing Mode in the collapsed state is governed by a dedicated critically damped spring (`play_progress`): when playback starts, the clock stays centered while the notch widens, the album artwork smoothly scales up and fades in, and the waveform indicator emerges; when playback pauses or stops, the artwork and waveform smoothly fade away and the notch narrows around the clock without visual pops. Moving the cursor over the notch automatically expands it into the 196-pt-tall panel (460 wide on Now Playing, 440 on Calendar, 640 on Shelf) without requiring a click; moving the cursor off the notch collapses it back. During expansion, the clock smoothly fades out as the expanded panel fades in; on collapse, the clock smoothly fades back in. Manual controls remain fully active: clicking controls (previous, play/pause, next) and timeline seek operate while expanded, clicking empty space on the top strip of a collapsed notch opens it (it never closes an expanded one, which would immediately reopen under the cursor), the scroll wheel or a horizontal touchpad swipe moves between pages, the notch has no right-click menu (right-clicking a shelf card reveals it in Explorer), and Escape collapses the panel.

Expansion and collapse share one critically damped spring (elapsed-time integration, approximately 0.55 seconds to settle). Cursor entry (WM_MOUSEMOVE with TrackMouseEvent) initiates automatic expansion, while cursor leave (WM_MOUSELEAVE) automatically collapses the panel; moving away or back mid-transition reverses the target without resetting position or velocity. The same artwork moves and scales between both layouts (22 px with 6 px corners collapsed, 72 px with 14 px corners expanded); expanded details fade and slide into place while the compact playback indicator fades along the moving right edge. Transport and timeline interactions are enabled only after expansion settles; refined translucent circular hover highlights appear on transport buttons with mathematically co-axial icon centering and active press feedback, and are cleared during transitions and on pointer exit. Wisp animates even when Windows “Animation effects” is off (many PCs turn it off for speed). With the tray option “Follow Windows animation setting” on, that setting is honored at startup and when it changes: with animations disabled the notch goes directly to its destination and the playback indicator remains still.

Expanded layout follows Apple's Now Playing: album artwork, title / artist / album, a thin white scrubber with elapsed and remaining time, and SF-Symbols-style backward / play-pause / forward glyphs. A small activity waveform tinted from the artwork's dominant color sits beside the title (and on the right of the collapsed notch). Spotify's thumbnail pads the cover with its logo underneath; only the cover block is kept. AC and battery information are removed. Media detection targets Spotify, Apple Music, Spotifast, the SoundCloud desktop app, and Chrome or Edge: Windows `GlobalSystemMediaTransportControlsSessionManager` sessions are filtered by `SourceAppUserModelId` containing "spotify", "applemusic", "spotifast", "soundcloud", "chrome" or "msedge" (when several supported players are open: Windows' current media session while it plays, then the session already shown, then any playing desktop player, then any playing browser, then paused fallbacks; the tray's “Music player” submenu can limit it to one app, and the transport buttons and scrubber always act on the session shown), ignoring other applications. If none exists, the idle state displays "Not playing" and "Play music on Spotify, Apple Music or Spotifast". Clicking the scrubber (it thickens on hover) requests a seek directly from the active session; transport buttons directly issue skip previous, toggle play/pause, and skip next to that player via Windows Media Control APIs.

The Calendar page follows Apple's Calendar widget: red weekday label, a large date, month and year, and a Monday-first month grid with weekends dimmed and today in a red circle. Calendar dates are local system dates. The left half is the agenda of the selected date, headed by its weekday ("Today" for today) and date. Click **Add an event** to open the composer: type a title, set the time with − / + (15-minute steps; new events start at the next full hour today, 09:00 on other days) or choose **All day**, then press **Add** or Enter. **Cancel** or Esc closes it. A time typed before the title (`9:30 Standup`, `9:30-10:00 Standup`) is used instead of the picker. Events are listed by time, all-day ones first; click one to edit it in the same composer (the button reads **Save**), or its × to delete it. Picking another date while composing moves the event to that date. The composer unfolds from under the field (its focus ring fading in) while the list slides down to make room, and folds back the same way; after you pick another date, its title and events fade in one after another. With "Match Windows motion" on and Windows animations off, these snap. The right half is the month grid with previous/next arrows and a Today button; dates with events get a dot. Events are only what you typed: Wisp never imports or invents any. They are saved to `%APPDATA%\Wisp\calendar.txt`.

## To-do

The To-do page (checklist icon) is laid out like Apple Reminders. Click the "Add a task" field and type; Enter adds the task and keeps the field open for the next one, and Escape stops typing. While you type, the panel stays open even if the cursor leaves it; switching to another app or page ends typing. Each row has a circular checkbox: click a row to tick it (blue check, dimmed text) or click it again to untick. Hovering a row shows a delete button. "Clear Done" in the header removes ticked tasks. Four rows are visible; the wheel over the list scrolls longer lists. Tasks are saved to `%APPDATA%\Wisp\todos.txt` (one `0|1<TAB>text` line per task) after every change and loaded at startup.

### Task field editing

- Click to place the caret; drag in either direction to select, including outside the field while captured. Shift-click extends the selection. Moving the pointer beyond the field scrolls toward the moving selection endpoint.
- Left/Right move one Unicode scalar; Home/End go to the start/end. Hold Shift to extend selection. Without Shift, Left/Right collapse an existing selection to its corresponding edge.
- Ctrl+A selects the draft, Ctrl+C copies selection, Ctrl+X copies then removes it only if copying succeeds, and Ctrl+V replaces selection with Unicode clipboard text. Empty selections do not change the clipboard. A busy/unavailable clipboard leaves the draft unchanged.
- Typing, paste, Backspace and Delete replace/remove selection. Without selection, Backspace removes the preceding scalar and Delete the following scalar. The existing 120-scalar limit applies after replacement. Pasted control characters (including line breaks, tabs and NUL) and Unicode line/paragraph separators are removed, not submitted as tasks; an empty/fully filtered paste leaves selection intact.
- The field clips long drafts and scrolls horizontally to keep the caret visible. Enter adds a trimmed nonempty task and resets the caret, selection and scroll while keeping editing active. Escape, focus loss and changing pages stop editing without discarding the draft; pointer capture is canceled on focus/capture loss or page exit.
- Scope is To-do only. This remains a custom field on the layered drawing surface, not a child EDIT control. Positions never split UTF-8 or UTF-16 surrogate pairs, but combining sequences/emoji clusters can be split into individual scalars; bidirectional visual navigation, IME composition UI, undo/redo and word navigation are not implemented.

### Manual regression checklist (user-run)

1. Open To-do, type `alpha beta`, click between the words, type `X`: insertion must occur there, not at the tail. Click each end and use Home/End and Left/Right.
2. Drag left-to-right and right-to-left; check the blue selection. Hold Shift with Left/Right/Home/End and Shift-click. Type a replacement, then repeat using Backspace and Delete. Without selection, each deletes only the adjacent character.
3. Copy disposable Unicode text `a😀é中z` from another app. Ctrl+A then Ctrl+V in To-do; select part, Ctrl+C and paste into the other app. Ctrl+X must remove exactly the selected text; paste it back. Copy/cut with no selection must preserve the clipboard.
4. Paste a draft longer than the field (up to 120 characters). Use Home/End, arrows and Shift selection; confirm caret and selected endpoint remain visible and nothing overlaps the plus icon or border. Drag beyond each edge to extend selection; release outside, return, and confirm selection is no longer dragging.
5. Paste more than 120 characters, then replace a selected portion: the result must remain capped at 120 scalars without corrupting Unicode. Paste multiline/tabbed text: it becomes one draft, never multiple submitted tasks. Empty paste must not delete selection.
6. Enter adds exactly one nonempty trimmed task and keeps typing active with an empty field. Blank Enter adds nothing. Escape preserves the draft and ends typing. Click the field again, switch apps, switch tabs and return: draft survives and editing resumes only after clicking the field. Cancel a drag by changing focus; no stuck selection/capture.
7. Tick/untick/delete tasks and Clear Done; confirm saved tasks survive restarting. Confirm Calendar and Quick Access retain their existing input behavior.

Automated editor and hidden-window regression tests are included but have not been executed for this change at the user's request. To run only these tests (no live media tests): `cargo test --locked todo_ -- --test-threads=1`.

## Lyrics & Volume

Now Playing's bottom row holds a lyrics button on the left (quote bubble), previous / play-pause / next in the middle, and the system volume on the right (speaker icon plus slider).

- **Lyrics** come from [LRCLIB](https://lrclib.net). Now Playing stays active for all supported apps (including Chrome/Edge playback on social sites such as Facebook, Instagram and TikTok), while lyrics lookups are allowlisted: desktop players (`spotify`, `spotifast`, `applemusic`, `soundcloud`) always look up lyrics, whereas Chrome and Edge sessions only look up lyrics when visible top-level Win32 browser window titles (`GetWindowTextW` on `src/media.rs`'s background thread — never URL/address-bar scanning or UI Automation) match YouTube or an allowlisted web music platform (`YouTube`, `YouTube Music`, `Spotify`, `SoundCloud`, `Apple Music`, `Deezer`, `TIDAL`, `Bandcamp`, `Amazon Music`, `Qobuz`, `Audiomack`, `Mixcloud`, `Pandora`, `JOOX`, `NetEase Cloud Music`, `网易云音乐`, `Anghami`, `Napster`) and correlate with the active track (with a multi-window guard so an idle YouTube window never approves an excluded video). Once a browser track is verified as allowed it stays allowed for the rest of that track even if you switch tabs, and continues across automatic track changes on neutral non-social tabs (while resetting and blocking immediately if a social/non-music site or correlating non-music page is shown); dedicated web music platform hub/profile/playlist pages (such as `Home on SoundCloud` or artist pages on SoundCloud/Spotify/YouTube Music) also allow persistent-player playback when no social/non-music window is open, and disallowed tracks are re-checked on poll ticks so focusing the YouTube or music tab starts the lookup right away. Excluded browser sites send zero network requests, are never cached (`Status::Unsupported`), display `"Lyrics aren't shown for this site"` in `TERTIARY`, and leave the lyrics toggle (`lyrics_on`) intact so lyrics resume on the next allowed track. When a track is allowed and changes, a worker thread (`src/lyrics.rs`) requests `/api/get` with artist, title, album and duration through the Windows `HttpClient`. If there is no exact match it moves on to looser searches: `/api/search` by title and artist, then the same with `(feat. …)`, `(Prod. …)`, `- Remastered`, and YouTube video/audio tags (`Official Video`, `Video Musik Resmi`, `Video Lirik`, `Video Oficial`, `[4K]`, `| Lyrics`, etc. — preserving tempo-changing variants like `slowed`, `sped up`, `nightcore`, `8d`) removed and channel suffixes (`- Topic`, `Official`, `VEVO`) and trailing handle tags (`(@handle)`) stripped from the first credited artist, then a free-text `q=` search, plus `"Artist - Title"` (and three-segment `"Artist - Title - Extra"`) split fallback queries for YouTube uploads. Search results are validated against the requested title and artist (choosing the closest matching duration instead of blindly taking the first result, so sequels like `"Pt. 3"` are never substituted), with a strict title + ±3 s duration fallback when an artist rebranded (such as `Jace!` ↔ `iayze`). It stops at the first synced (or instrumental) result. If LRCLIB has no synced lyrics (or cannot be reached), Wisp falls back to NetEase Cloud Music's public web API: it searches for "artist title" (and the split `"Artist - Title"` form if needed) and only accepts a result whose title (exactly, or without suffixes), artist and length (within 3 s) all match, then reads that song's LRC, dropping the credit lines at the top. Its pure-music flag counts as instrumental. NetEase errors and misses just keep LRCLIB's answer. Requests go out without cookies, because NetEase's search returns unrelated songs once its cookie is sent back. LRCLIB often answers 503 "server is busy"; that counts as a failed attempt, never as "no lyrics", and is retried with growing gaps (2, 5, 12, 25, 45 s, then every minute for about ten minutes). After the first busy answer the lyrics column says "LRCLIB is busy · Retrying…", and the lyrics appear on their own once LRCLIB answers. Results are cached in `%APPDATA%\Wisp\lyrics\` (one `.lrc` file per raw title and artist), so a song is only fetched once, even across restarts. "Not found" is cached for a day and failures are not cached. When the lyrics column says "No lyrics found" or "Couldn't reach LRCLIB", clicking the message asks LRCLIB again and skips the cache. Browser window titles stay strictly in memory for the boolean allowlist check and are never logged or sent; what is sent is only the allowed track's title, artist, album and duration to LRCLIB, and the title and artist to NetEase only when LRCLIB has no synced lyrics.
- **Showing lyrics**: the button turns into a white disc; the panel springs taller (196 → 300), the artwork shrinks to a 44 pt thumbnail beside the title, and the lyrics column fades in. The sung line is bright and the others dim; as the song moves on, the column glides to the next line on a soft spring. Lines fade out at the top and bottom edges, instrumental gaps show three breathing dots, and clicking a line seeks to it. Scrolling the mouse wheel vertically inside the lyrics area lets you browse synced or plain (unsynced) lyrics manually (while keeping wheel-based page switching in the header and leaving collapsed-notch lyrics synced to playback); when a track only has plain lyrics on LRCLIB (and no synced lyrics on NetEase), Wisp displays them in the panel and evenly estimates scroll position from `play_pos / duration` (without click-to-seek or collapsed-notch lyrics). While browsing manually, non-active lines brighten slightly for readability and a floating **Follow** pill fades in at the bottom-center of the lyrics area. Clicking **Follow**, clicking any lyric line to seek, seeking on the scrubber, changing tracks, closing the notch, turning lyrics off, or leaving the lyrics un-scrolled for 6 seconds smoothly returns the column to following the active sung line. Messages cover loading, no match, unsynced-only, instrumental and network errors.
- **Collapsed lyrics**: while the lyrics button is on and a synced line is playing, the collapsed notch shows the sung line centered between the artwork and the waveform (13 pt Medium, with equal margins on both sides). When a line changes, the old one rises and fades as the next rises in, on the same spring as the expanded lyrics. The notch springs wider to fit long lines (up to 620 pt; longer lines end in "…") and narrows again for short ones. It switches back to the plain playing view during the intro, when paused, or when lyrics are off.
- **Timing**: players update the Windows timeline only now and then (Spotifast, for example, repeats the same position for long stretches), so the reported position is advanced by the time since its `LastUpdatedTime`. The UI runs its own clock, eases toward each sample that actually changed, and ignores repeated stale ones. It snaps on track changes, pauses and seeks, which also keeps the scrubber smooth. If a player only reports occasionally, lyrics can be off right after the notch starts until the next report arrives.
- **Volume** is the player's own volume, never the system level (`src/volume.rs`).
  - **Spotify**: Wisp sets Spotify's own level in the Windows Volume Mixer (its audio session, on whichever output device it plays to), which works at once, while minimized, and without bringing Spotify forward. Spotify's in-app slider can't be driven from outside: through UI Automation it takes the focus, moves in 10% key steps after about 2 s, and ignores changes while minimized. So the in-app slider doesn't follow the notch.
  - **Apple Music**: detected, but its volume control isn't implemented yet.
  - **SoundCloud**: the desktop app counts as a desktop player, and its volume uses the Volume Mixer session of `soundcloud.exe`. SoundCloud in Chrome or Edge stays a browser session.
  - **Spotifast**: Wisp runs Spotifast's own `spotifast volume <percent>` and `spotifast mute` commands one at a time (only the newest level of a drag is sent) and reads the level back from `spotifast now-playing --raw` about once a second, never within 1.5 s of a change. These keep working while Spotifast is minimized, and Spotifast's own slider follows.
  - **Chrome** and **Edge**: likewise the browser's session in the Volume Mixer. It applies to every tab of that browser.
  - Drag the slider, use the wheel over it, or click the speaker to mute. Dragging or scrolling the slider above zero automatically unmutes the player's audio session. The speaker shows one to three waves by level and an × when muted.

## Pomodoro

The Pomodoro page (timer icon) is laid out like the Apple Clock timer: a progress ring with the countdown and phase label, a Focus / Short / Long picker, session dots, an "Ends at" time, and Reset / Start-Pause-Resume pills (green to start, orange to pause). Focus runs 25 minutes, short breaks 5, and every fourth completed focus is followed by a 15-minute long break; these are defaults. Between sessions (not running and not paused part-way), an iOS-style − / + stepper right of the status line changes the selected phase's length: focus 5–90 minutes and long breaks 5–60 minutes in 5-minute steps, short breaks 1–30 minutes in 1-minute steps. A button greys out at the end of its range. The status line and the ring update at once, and the lengths are saved to `settings.txt` (`focus_minutes`, `short_minutes`, `long_minutes`) and restored at start-up. While a session runs or is paused, the stepper is hidden. While a timer is running or paused, the collapsed notch widens and shows a live countdown on the right (orange for focus, green for breaks), plus a small progress ring on the left when no music is playing. The timer tab also shows a small dot while it runs. When a phase ends, the notch chimes, opens on the Pomodoro page, and closes again after five seconds unless the cursor is over it. The timer is kept in memory and is not restored after a restart.

## File Shelf & Navigation

A native file holding shelf inspired by Apple Dynamic Island and macOS notch shelves:

- **Kept across restarts**: the shelf (files and folder groups, in order) is saved to `%APPDATA%\Wisp\shelf.txt` within about half a second of any change, and restored at startup. The shelf stores references to the files, not copies; files that no longer exist are dropped when it loads, and a group left with one file becomes a plain card.
- **Drag out to other apps**: drag a card out of the notch and drop it into Explorer, a browser, chat apps, editors and so on. Inside the notch a drag still merges cards into folders; once the cursor leaves the notch it becomes a standard Windows file drag (the same one Explorer uses), and the notch closes. Dragging a folder group carries all of its files, and inside a folder view a child starts the file drag right away. The drag offers copy and link only, so a drop into Explorer copies the file and the shelf keeps pointing at the original.

- **Native Drag & Drop & Drag-to-Expand**: Dragging files over the notch (even while collapsed) automatically expands the notch and activates the File Shelf via Windows OLE `IDropTarget` (`RegisterDragDrop`), previewing the expanded shelf drop zone before releasing. If the drag leaves the notch without dropping, the panel collapses back to the collapsed state smoothly; releasing mouse button adds the dropped files to the shelf and keeps the notch expanded on the shelf tab. Legacy Win32 `WM_DROPFILES` (`DragAcceptFiles` and `DragQueryFileW`) is also retained as fallback.
- **Header Navigation & Tabs**:
  - **Now Playing** (music note), **Calendar** (calendar icon), and **Shelf** (tray icon, with an item-count badge) are separate pages.
  - **No menus on the notch**: everything is reached from the header tabs, the drop zone (click to add files) and the header Clear button.
  - **Tray icon**: Wisp sits in the notification area with its Wisp brand icon (notch+W icon on a light taskbar, vibrant purple W mark on a dark taskbar; it follows theme changes). Click or right-click it for its menu: **Settings…**, which opens and focuses the standalone Settings popup window without opening or holding the notch, and **Quit Wisp**. On Windows 10 new tray icons start in the hidden overflow (the ^ arrow); drag the icon onto the taskbar to keep it visible. The icon is added back if Explorer restarts.
  - **Clear**: Header action button to quickly clear all stored items from the shelf.
- **Empty Drop Zone**: a quiet rounded drop zone with a tray icon, "Drop files here" and "or click to choose files"; clicking anywhere in it opens the native Windows file dialog (`GetOpenFileNameW`).
- **Interactive File Cards**:
  - Finder-style 120×118 tiles: no resting background, a subtle `#1E1E20` rounded highlight on hover.
  - macOS-like icons: a blue two-tone folder (groups show their item count), or a folded white page carrying a category glyph and the uppercase extension in the category color (Image, Audio, Code, Archive, Document, Generic).
  - Smart filename truncation preserving base name and file extension.
  - Formatted file size or "Folder" indicator.
  - Top-left gray circular close button ("✕"), macOS style, appearing on hover to remove individual items.
  - **Left Click**: Opens the file using native `ShellExecuteW`.
  - **Right Click**: Reveals the containing folder with the file selected in Windows File Explorer (`explorer.exe /select,path`).
  - **Horizontal Scroll**: When more than 4 items are stored, mouse wheel scrolling (`WM_MOUSEWHEEL`) smoothly navigates through cards.
- **Drag File into File & Folder Grouping**:
  - **Internal Drag-to-Merge**: On the Shelf view, users can drag any existing file card and drop it onto another file card to immediately merge them into a Folder.
  - **External Drop-to-Merge**: Dropping files directly onto an existing card (via native Windows OLE `IDropTarget` or `WM_DROPFILES`) automatically merges them with that card into a folder.
  - **Folder Card Presentation**: Displayed with a distinctive Folder badge icon, "Folder" title, and dynamic item count subtitle (`"2 items"`, `"3 items"`, etc.).
  - **Apple-Style Glowing Drag Feedback**: While dragging Card A over Card B (or hovering external files over a card), Card B displays a 2 px system-blue (`#0A84FF`) ring with a blue-tinted interior to indicate drop-to-merge, accompanied by an elevated floating card preview under the cursor.
  - **Folder View Navigation**: Clicking a Folder card opens the folder view inside the shelf. A top breadcrumb (`"‹  Shelf  /  Folder"`) allows returning to the top-level shelf by clicking or pressing `Escape`.
  - **Folder Child Interactions**: Inside the folder view, child cards retain individual category icons, file names, sizes, "✕" removal, left-click opening, and right-click reveal in Windows Explorer.
  - **Automatic Ungrouping**: If files in a folder are removed until only 1 remains, the folder automatically ungroups cleanly back into a standalone card on the shelf. If all files are removed, the folder is cleared.
- **Page Transitions**:
  - **Spring-driven hand-off**: a page switch runs one damped spring (`tab_t`, ω = 19, ζ = 0.86) from the old page to the new one. Pages slide 28 pt in the direction of travel; the outgoing page fades out over the first 35% while the incoming page fades in from 30%, so the two never overlap as a double exposure. Choosing a page mid-switch carries the motion over; going back reverses it with its momentum.
  - **Panel morph**: the panel width springs to each page's width (`panel_w`, ζ = 0.78 for a slight Dynamic Island-style settle). Pages are centered in the panel, so their content stays put on screen while the edges move.
  - **Header capsule & hover animation**: the selected-tab capsule glides between tabs on the same spring, and the tab icons brighten with their page's opacity. Moving the cursor across header controls (all 7 tabs, `Clear`/`Clear Done`, and the Settings gear) glides a translucent hover pill (`Renderer::round_alpha`, fading cleanly over OLED, Frost, Aura, Slate, and Custom Image backgrounds) on a damped spring (`ω = 28, ζ = 0.86`) that morphs width for variable-width controls and fades in/out smoothly on entry and exit; each hovered icon also brightens smoothly and rises by ~1.5 pt with its badge/indicator on an individual spring (snapping immediately when reduced motion is enabled).
  - **Scroll wheel**: wheel down (or swipe right) moves to the next page, wheel up to the previous one, stopping at the ends. Each gesture moves one page; touchpad deltas accumulate to one notch and input during a switch is ignored. On a shelf with more than four items, the wheel over the cards scrolls them instead.
  - Interactions are enabled once the page and width springs settle; with Windows animations disabled, switches are instant.
  - **Item Badge**: a neutral gray count pill next to the shelf tab icon.
Appearance: pure black with Apple dark-mode label colors — `#F5F5F7` primary, `#98989E` secondary, `#636368` tertiary — a white scrubber on a `#343437` track, system red `#FF453A` for the calendar and system blue `#0A84FF` for drop targets. Uses installed SF Pro Display: 15px Medium / 14px Regular / 12px Regular / 11px Medium / 40px Regular (calendar date). The installed Semibold face is italic, so Medium is intentionally selected for upright headings. Font files are not redistributed. Install SF Pro Display separately before using this build on another machine. If it is missing, Wisp detects the substitution at startup and uses Inter instead: Regular and Medium are embedded in wisp.exe (SIL Open Font License) and loaded privately for the process, so nothing is installed. Segoe UI is used only if that fails.

Header and drop-zone icons are SF Symbols-style line glyphs (music.note, calendar, list.bullet, stopwatch, tray.and.arrow.down) drawn as antialiased 1.6 pt GDI+ strokes with round caps and joins; the renderer requests 8×8 antialiasing and falls back to the standard mode. All interior shapes use native GDI+ antialiased paths: progress track/fill, calendar selection, transport controls, activity bars, and header/calendar/music icons. Capsules use half their smaller dimension as the radius; the 24px selected date is a true circle. Artwork uses a cached image texture painted through the antialiased rounded path, with high-quality resampling rather than a hard GDI clipping region. SF Pro Display text retains grayscale font antialiasing (not colored subpixel fringes). The silhouette keeps 6px concave top shoulders, and its lower radii open from 10px collapsed to 26px expanded as the panel grows, with fractional coverage integrated vertically along the edge before premultiplied-alpha presentation through UpdateLayeredWindow.

Rendering reuses the full-size BGRA DIB, GDI+ graphics context, path, solid brush, artwork texture, and UTF-16 conversion buffer. Artwork resources change only when the media artwork changes; no blanket high-resolution supersampling buffer is used. GDI+ is loaded from the Windows system DLL through cached exports, so the GNU Rust build does not require a separate GDI+ import library. Text and native drawing are synchronized before the layered-window pixels are presented.

Frames are driven by DwmFlush on a worker, with one synchronous UI message per compositor cycle (no queued backlog or fixed 16ms timer). Only motion of the notch itself (opening, closing, resizing, page switches) is locked to DwmFlush. If DwmFlush stops pacing (it can return immediately while the display is off or the session is locked), the worker falls back to a timer, so the UI thread is never flooded and repaints are never starved. While only the waveform or a lyric line moves, or the panel sits open, frames come from a high-resolution timer at the display refresh rate instead, since DwmFlush costs noticeable CPU on some drivers. While nothing moves (collapsed, no music playing, no notification or drag), it slows to about 10 ticks a second, enough for the clock, notifications and media updates; any mouse or keyboard input brings it back to full rate within 10 ms. Each frame only does coverage math on the silhouette band. Text, icons and the artwork are cached once rendered: text as grayscale masks per string, font and box, icons per glyph and quarter-pixel position, and the rounded artwork at its current size. A frame of the open Now Playing panel with lyrics takes about 0.65 ms instead of about 2.9 ms; GDI text with SF Pro alone cost ~100 µs a string. The media worker keeps one Windows media-session manager for its lifetime; requesting a new one every second leaked a little memory each time. This follows Windows compositor cadence, which may differ from physical refresh on mixed-refresh displays or remote sessions. The spring uses an exact elapsed-time update rather than fixed frame steps, with a small position/velocity settling threshold. Content fading is composited against the black interior, reusing the existing drawing resources without additional surfaces.

## Diagnostic logging

English-only application records append to `%APPDATA%\Wisp\wisp.log`, with local
wall-clock timestamps, level, component and PID. Rotation retains wisp.log.1..3
at a 2 MiB threshold. Lines are bounded and control characters are removed.
Selected media/lyrics/notification retry errors log at most once per minute.
No user drafts, notifications, clipboard contents, full URLs or panic payloads
are recorded. Normal I/O errors record their kind and OS error code, not paths
or localized OS prose. Missing optional data files are normal first-run state.
Logging never propagates I/O errors and concurrent records may be skipped to
avoid deadlock. Native exception recording bypasses the regular logger lock;
it remains best-effort, not a crash dump. Running multiple instances may cause
rotation contention. Runtime and rotation tests remain user-run.

## Browser image drops

OLE drops first preserve the existing local-file path. Otherwise Wisp reads the
browser HTML image src, then Unicode/ANSI URL formats. A single background worker
fetches a direct HTTPS image without browser cookies; the shelf reports download,
success or failure. Failures and unsupported drops show a modal in-app alert
with a Yes button (Enter/Space also dismiss). Persistent bottom-left status text
is removed. The alert blocks underlying mouse/keyboard actions until dismissed.
Drop diagnostics query availability of CF_BITMAP, CF_DIB, CF_DIBV5, PNG,
image/png, FileGroupDescriptorW/ANSI and FileContents via QueryGetData, including
HGLOBAL/IStream/GDI media and virtual-file index 0. These probes log HRESULTs
without fetching payloads; positive availability is not proof extraction works.
Drop diagnostics also record HTML/URL format availability and blob/data markers,
never the source URL or chat contents. Unsupported drops are logged before any
network worker starts. The source is bounded to 20 MiB, decoded with allocation and
8192-pixel dimension limits, then re-encoded as PNG under web-images in APPDATA.
A successful result is inserted in the shelf root and supports existing open and
drag-out actions. Clear/remove do not delete cached files. Login-required images,
blob/data URLs, SVG/GIF and generic webpage links are outside this first scope.

Known limitation / handoff: user-tested WhatsApp Web image drops reference blob
URLs. QueryGetData reports FileGroupDescriptorW and FileContents available,
including item index 0, but no payload extraction has been implemented or verified.
The current HTTPS-only path therefore rejects these drops. Future work should
read and validate virtual-file data with bounded sizes and correct COM lifetime
handling; availability alone does not guarantee GetData will succeed.

User-run checks: drag public PNG/JPEG/WebP images from Chrome and Edge, wait for
completion, open and drag the cached item to Explorer; retry the same image,
check offline/non-image URL failures, and confirm local-file drops still work.
The `web_drop` unit tests pass; real browser drops are user-run.

## In-app updates

Settings → Updates is a dedicated sidebar category in the standalone Settings popup window.
It shows the installed version, daily-at-startup automatic-check toggle, current
status, a four-line release-note preview, download progress/cancellation and
an explicit Restart & update action. Network work stays off the UI thread.
Checks never install anything. Malformed/mismatched packages are rejected.
Only wisp.exe is replaced; user data stays intact. Startup failure triggers an
attempt to restore the retained executable backup. See [UPDATES.md](UPDATES.md)
for the release asset contract, signing, limits and user-run verification.

## Shared text-field editing

Calendar event titles, Quick Access search and shortcut name/command fields use
independent instances of the same editor as To-do: click caret placement, mouse
selection, Shift-click/Left/Right/Home/End, Ctrl+A/C/X/V, selection replacement,
Backspace/Delete and horizontally clipped scrolling. Clipboard pastes never
submit or launch anything; Enter retains the existing field-specific action.
Tab still switches shortcut fields. Limits remain 100 Unicode scalars for the
calendar, 80 for Quick Access search and shortcut name, 512 for the Quick Access
command/path field (for long Windows paths), and 120 for To-do. Control characters and
line separators are filtered from pasted input. Clearing a field resets its
selection and scroll; changing pages/focus ends dragging and surrogate input.

Manual verification (user-run): repeat the To-do selection/clipboard checks in
each field, edit an existing calendar event, clear search using its x button,
switch shortcut fields with Tab/Enter, cancel/reopen forms and paste long text.
Confirm that only Enter or an explicit launch/save action executes a command.
The `todo_input` unit tests pass; runtime and UI testing is user-run.

## Quick Access

The page after the shelf (grid icon) is a launcher. Type in **Search or run…** to filter the shortcuts, and press Enter to launch the first match or, when nothing matches, run what you typed (a program, path, URL or `ms-settings:` link). Shortcuts are two-column cards with a letter tile; click one to launch it, drag one to reorder (dragging near or past the top/bottom edges—or rolling the scroll wheel while dragging—auto-scrolls the list so you can drop onto off-screen rows while keeping the lifted card under the cursor), or click its × to remove it. **+ Add** smoothly transitions into a small form with a name and a command (fading and sliding between the shortcut grid and the form, or snapping when reduced motion is enabled). **Browse…** at the bottom-left of the form opens the native Windows file picker (`Apps & Shortcuts` and `All Files`, keeping `.lnk` shortcut files intact rather than dereferencing them) while keeping the notch and form open; picking a file fills **Command / Path** (up to 512 characters) and auto-fills **Name** from the file stem when **Name** is empty. It starts with Notepad, Calculator, Terminal, Explorer, Task Manager, Settings and Snipping Tool, and your list is saved to `%APPDATA%\Wisp\quick_access.txt`. Commands are started with the shell, and only ever ones you typed or chose.

## Settings popup

Clicking the gear action button at the right end of the notch header (or choosing **Settings…** in the tray menu) opens a standalone 620×420 Apple dark-mode floating popup window (`WS_POPUP | WS_EX_LAYERED | WS_EX_TOOLWINDOW`, no taskbar button, non-topmost). Settings is no longer a notch tab: scrolling the notch cycles through the 7 notch pages (Now Playing, Calendar, To-do, Pomodoro, Shelf, Quick Access, Notifications). Clicking the gear button while the popup is open toggles it closed, and the gear shows an active highlight while the popup is open.

- **Window behavior:** centered on the primary monitor's work area on first open, smoothly fading and gliding in/out on a spring (snaps when reduced motion is active), draggable by the titlebar, with its last position remembered for the session and clamped to the monitor work area on reopen. It stays open when you click outside so you can interact with the notch or other apps; press `Esc`, click `✕`, press `Alt+F4`, or click the notch gear button again to hide it.
- **Sidebar (168 pt):** four categories — **Notch**, **General**, **Appearance**, and **Updates** — with a gliding blue active capsule, directional content crossfade/slide transitions, and a footer showing the installed version (`Wisp X.Y.Z`) and a neutral **Quit Wisp** pill.
- **Notch & General:** grouped cards (`#1C1C1E`, 12 pt corners) with 54 pt rows (title + subtitle) separated by hairlines and 36×20 iOS-style green switches whose knobs glide on a spring (ω 24, ζ 0.82). **Notch** holds Open on hover, Minimal mode, Lyrics when closed, and Notification popups; **General** holds 24-hour clock, Match Windows motion, and Start with Windows.
- **Appearance:** completely decoupled from notch expansion (opening Appearance does not auto-expand or pin the notch). Controls **Style** (**Frost**, **Aura**, **Slate**, **OLED** [default pure black], **Image**), **Custom image** choose/change/reset and **Framing** (Top, Center, Bottom; shown when **Image** style is selected), **Blur** slider (0–30 px; applies to custom images on slider release), and **Opacity** (70–100%, default 100%). The closed notch always stays black, and the theme fades in as the panel opens. Frost/Aura/Slate re-capture the screen behind the notch about 4 times a second on a background thread without capturing Wisp itself; custom images copy to `%APPDATA%\Wisp\background.png`.
- **Updates:** installed version readout, **Check automatically** daily-at-startup switch (spring-animated), live status and download progress bar, up to four lines of release notes, primary action (**Check for updates** / **Download update** / **Restart & update** / **Retry download**) plus **Cancel** while downloading, and a local troubleshooting log info card.

Everything is saved to `%APPDATA%\Wisp\settings.txt` (`key=0|1`, background and Pomodoro values) as soon as it changes. Start with Windows writes or removes a `Wisp` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and its switch reflects that value. With reduced motion enabled, switches snap immediately instead of sliding.

## Minimal mode

When the closed notch would hide something, it shrinks to a 120×6 sliver at the top edge, so things like browser tabs that reach it stay visible and clickable. An empty title bar or tab strip behind the notch doesn't count. Four times a second, `update_cover` walks the window z-order from the top. It skips Wisp itself, hidden, minimized and DWM-cloaked windows, and click-through overlays (`WS_EX_TRANSPARENT`, such as the NVIDIA overlay). It then checks the first window that overlaps the notch's normal closed footprint (its full width × 36 pt, never the sliver, so the check can't flip itself back and forth). If that window is the desktop (`Progman`/`WorkerW`), the notch isn't covered. If it is an app window, Wisp then looks at the screen pixels: two 14 pt strips just left and right of the notch while it is normal, plus the area around and under the sliver once it has shrunk. Each area is judged on its own, and it counts as empty if at least 97% of its pixels are within a small distance of its most common color (`is_flat`, unit tested). Judging them separately matters: pooled, a few letters in a strip would vanish into the large area under the sliver, and the notch would keep shrinking and growing back. Text, icons, tab edges, or two differently colored sides count as content. So the notch shrinks when tabs reach its edges, and grows back only when the whole area it would cover is clear again. Shrinking needs content seen twice in a row (about half a second). Growing back needs a clear area eight checks in a row (about two seconds). After any switch, the opposite one waits at least three seconds. While shrunk, the checked width is the widest the notch has been since it shrank, so a shorter lyric line can't make it pop back out.

`mini_t` springs the collapsed size to `MINI_W`×`MINI_H` (ω 19, ζ 0.86) while the clock, artwork, waveform, lyric line and timer fade out. Hovering or clicking the sliver opens the full panel as usual, and notifications still spring open from it. The bottom corner radius is limited to half the window height so the sliver keeps the notch's shape. "Shrink when covering a window" in the tray turns it off.

## Fullscreen & Game-Aware Mode

Wisp is designed never to steal focus from or alt-tab games and fullscreen apps:

- **Permanent focus protection:** the notch window is created with `WS_EX_NOACTIVATE`, returns `MA_NOACTIVATE` on `WM_MOUSEACTIVATE`, and resizes with `SWP_NOACTIVATE | SWP_NOZORDER` so animations never poke the desktop Z-order above a game. Explicit clicks inside text fields (To-do, Calendar, Quick Access) still request focus when you type.
- **Primary-monitor fullscreen detection:** every 250 ms (and immediately at startup or on `WM_DISPLAYCHANGE` / `WM_DPICHANGED`, paused while a modal dialog or tray menu is open), Wisp inspects `SHQueryUserNotificationState` and the foreground window's visible DWM bounds (`DWMWA_EXTENDED_FRAME_BOUNDS`) and styles on the primary display:
  - **Exclusive fullscreen** (`QUNS_RUNNING_D3D_FULL_SCREEN` on the primary monitor—including 4:3 stretched resolutions—or a borderless topmost fullscreen window `!WS_CAPTION && WS_EX_TOPMOST` under DXGI/Fullscreen Optimizations): Wisp hides completely (`SW_HIDE`), skips painting, layout, screen-capture (`BitBlt`), toast popups, and Pomodoro auto-expand, and drops its frame loop to `PACE_IDLE` (unless Settings is animating or downloading). Incoming notifications are still recorded in Notification Center history. Exiting or Alt+Tabbing restores the notch without activating it (`SW_SHOWNOACTIVATE`) within 250 ms (immediately on `WM_DISPLAYCHANGE`).
  - **Windowed / Borderless fullscreen** (non-topmost borderless window covering the primary monitor, or presentation/busy fullscreen video): Wisp stays visible as a collapsed passive HUD, sets `WS_EX_TRANSPARENT` so all mouse clicks and movement pass straight through to the game, pauses minimal-mode `BitBlt` checks and frosted-glass backdrop capture, and suppresses hover-expand and Pomodoro auto-expand. Switching away (`Alt+Tab` or `Win`) removes `WS_EX_TRANSPARENT` within 250 ms so normal interaction resumes.
  - **Normal desktop & secondary monitors:** normal maximized windows (even with an auto-hide taskbar, because they keep `WS_CAPTION`), desktop/shell windows, Wisp's own windows, and fullscreen games running on a secondary monitor keep Wisp fully interactive.

## Notifications

`src/notify.rs` reads new toasts from the Action Center's database, `%LOCALAPPDATA%\Microsoft\Windows\Notifications\wpndatabase.db`. It opens the file read-only through the system's `winsqlite3.dll`, which is loaded at runtime, so nothing extra is linked or installed. A worker thread polls every 0.7 s for rows in `Notification` with `Type = 'toast'` and a higher `[Order]` than the last one seen. Toasts that were already there at start-up, or that arrived more than 30 s before they were seen, are skipped.

From the toast XML, the first `<text>` becomes the title and the rest the body; attribution text is dropped. An `appLogoOverride` image is used when it is a local file (Discord sends the sender's avatar this way), drawn as a circle when the toast asks for `hint-crop="circle"` and as a rounded square otherwise. Otherwise the app's name and icon come from the shell's Apps folder (`shell:AppsFolder\<AUMID>`), the same ones Start shows. They are cached per app.

When a notification arrives and the notch is collapsed, `notice_t` springs the collapsed notch from its strip to a 380×68 pill with a slight Dynamic Island overshoot (ω 17, ζ 0.72), while the clock, artwork, waveform, lyrics and timer fade out. The pill shows a 38 pt icon, the title (15 pt Medium), one line of the message (14 pt, secondary) and the app's name (11 pt Medium, tertiary). Long text ends in "…".

It stays for 5 s, or 3 s when more are waiting; at most four are kept in the queue. Hovering holds it, and leaving gives it another 1.2 s. Clicking opens the app through `shell:AppsFolder` and dismisses the pill. While a notification shows, hovering does not expand the panel; notifications that arrive while the panel is open wait until it closes.

The **Notification Center** tab (bell, left of the gear) lists recent notifications as cards, newest first: up to 30 from the Action Center when Wisp starts, then every new one, keeping the last 50. Three cards fit; scroll for more (the list glides on a spring). Click a card to open its app, its × to dismiss it (it slides away), or **Clear** to empty the list. A dot on the tab marks unread ones until you open it. Turning **Notifications** off in Settings empties it. The history lives only in memory. The reader checks the database whenever Windows changes it, and at least every 0.5 s.

The database is undocumented, so every step fails quietly: if it is missing or its layout changes, the notch simply shows no notifications. Windows keeps showing its own banners; turning those off in Settings leaves notifications in the Action Center, where Wisp still reads them. Nothing is stored or sent anywhere.

## Verification

`cargo run --release -- --smoke-test` checks native expansion/collapse dimensions (460×196 Now Playing / 200×36 clock-only), top-edge placement, shelf integration (adding, switching tabs, clearing), and collapsed mode transition (clock <-> playing modes) after the springs settle, then exits and writes `smoke-result.txt`; a four-second timeout reports failure instead of hanging.



Windows 10/11, primary display only. No forked app source; Wisp only starts with Windows if "Start with Windows" is turned on in Settings.

## Quick Access and manual update checks

Quick Access cards display a cached Windows Shell icon and app name only; the
launch command remains stored but is not displayed. Commands without a resolved
icon use the generic executable icon. Scrolling through more than 6 shortcuts
animates smoothly on a spring (`reduced_motion` snaps immediately) with top and
bottom edge fades and a continuous scrollbar pill on the right edge. Drag a card
onto another to move it in the saved order (search must be empty). Movement of 6
logical pixels starts a drag; a short click still launches. Dropping outside
cards cancels reordering.
Manual update checks have no one-minute cooldown; concurrent requests remain
blocked while checking or downloading. Daily automatic checks are unchanged.
