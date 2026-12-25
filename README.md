<div align="center">

<img src="assets/icons/wisp-logo.png" alt="Wisp" width="180">

**A Dynamic Island-style notch for Windows.**

Now Playing, synced lyrics, notifications, calendar, to-dos, Pomodoro, Quick Access, and a file shelf at the top of your screen.

![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-000000?logo=rust)
![License: MIT](https://img.shields.io/badge/license-MIT-blue)

<img src="assets/previews/now-playing.gif" alt="The notch turns from a clock into Now Playing, then opens on hover" width="640">

**[Download the latest release](https://github.com/kexlyu24/wisp/releases/latest)**

</div>

## Features

- **Notch & Floating Island:** stays flush to the top edge or floats as a pill with circular side bubbles for active tasks and unread notifications.
- **Now Playing:** works with Spotify, Apple Music, Spotifast, Rustify, SoundCloud, Chrome, and Edge, with artwork, seeking, playback controls, and per-app volume.
- **Synced & plain lyrics:** scrollable lyrics in the panel and live lines in the closed notch via LRCLIB (with NetEase as fallback), cached locally for offline playback.
- **Notifications:** live toast popups from any Windows app plus a Notification Center tab for recent history.
- **Calendar, to-dos & Pomodoro:** local schedule, quick checklist, and a configurable focus timer.
- **File shelf:** drop local files or browser images onto the notch, group them into folders, and drag them back out into any app.
- **Quick Access:** search and launch apps or custom shortcuts with drag-to-reorder.
- **Appearance & Liquid Glass:** Frost, Aura, Slate, OLED, custom image, or optical Liquid Glass with live desktop refraction.
- **Minimal & game-aware fullscreen:** supports manual Minimal mode (toggleable anytime via a customizable global hotkey, default `Ctrl+Alt+M`) and Auto minimal mode over browser tabs, hides during exclusive fullscreen games, and turns click-through in borderless fullscreen without stealing focus.
- **Any monitor:** choose which connected display shows the notch.
- **Standalone Settings & updates:** dark-mode Settings popup window and in-app updates from official GitHub Releases.

<table>
  <tr>
    <td><img src="assets/previews/lyrics.gif" alt="Synced lyrics" width="100%"></td>
    <td><img src="assets/previews/notifications.gif" alt="Notifications" width="100%"></td>
  </tr>
  <tr>
    <td><img src="assets/previews/pages.gif" alt="Calendar, to-do, Pomodoro, shelf and settings pages" width="100%"></td>
    <td><img src="assets/previews/shelf.gif" alt="File shelf" width="100%"></td>
  </tr>
</table>

## Install

1. Download **`Wisp-…-windows-x64-setup.exe`** from [Releases](https://github.com/kexlyu24/wisp/releases/latest) and run it (lightweight per-user installer to `%LOCALAPPDATA%\Wisp\wisp.exe`, no admin prompt). Or download **`Wisp-…-windows-x64.zip`** if you prefer a portable folder.
2. Because builds are currently unsigned, click **More info → Run anyway** if SmartScreen prompts.
3. Hover the notch at the top of your screen. Settings and Quit live under the gear button and the system tray icon, and future updates run in-app with one click from **Settings → Updates** (no need to re-run the installer).

Wisp uses **SF Pro Display** if you have [installed it](https://developer.apple.com/fonts/), and falls back to the bundled Inter font otherwise.

**Privacy:** settings, schedules, shelf items, and local logs stay in `%APPDATA%\Wisp`. Network requests are limited to lyrics lookups (track title and artist), optional GitHub Release checks and downloads, and browser images dropped onto the shelf (fetched without cookies). Automatic update checks can be disabled in Settings → Updates. Notifications are read locally and never stored or sent.

## Build

Requires [Rust](https://rustup.rs) with the `stable-x86_64-pc-windows-gnu` toolchain and MinGW-w64 `windres` (from binutils) on `PATH`.

```bash
cargo build --release
cargo test
```

Behavior, layout dimensions, and timings are documented in [docs/BEHAVIOR.md](docs/BEHAVIOR.md), and update packaging in [docs/UPDATES.md](docs/UPDATES.md). Pull requests target `dev`.

## Contributors

<table>
  <tr>
    <td align="center" width="230">
      <a href="https://github.com/kexlyu24"><img src="https://avatars.githubusercontent.com/u/201588681?v=4&s=200" width="88" height="88" alt="kexlyu24"></a><br>
      <a href="https://github.com/kexlyu24"><b>kexlyu24</b></a><br>
      <sub>Creator &amp; maintainer</sub>
    </td>
    <td align="center" width="230">
      <a href="https://github.com/overhaulpxl"><img src="https://avatars.githubusercontent.com/u/179252797?v=4&s=200" width="88" height="88" alt="overhaulpxl"></a><br>
      <a href="https://github.com/overhaulpxl"><b>overhaulpxl</b></a><br>
      <sub>Volume · Calendar · Performance</sub>
    </td>
    <td align="center" width="230">
      <a href="https://github.com/aoisaki01"><img src="https://avatars.githubusercontent.com/u/198209758?v=4&s=200" width="88" height="88" alt="aoisaki01"></a><br>
      <a href="https://github.com/aoisaki01"><b>aoisaki01</b></a><br>
      <sub>Quick Access · Background themes</sub>
    </td>
    <td align="center" width="230">
      <a href="https://github.com/levialavender"><img src="https://avatars.githubusercontent.com/u/124757715?v=4&s=200" width="88" height="88" alt="levialavender"></a><br>
      <a href="https://github.com/levialavender"><b>levialavender</b></a><br>
      <sub>Text editing · Updater · Image drops</sub>
    </td>
  </tr>
</table>

Contributions are welcome. Open an issue or send a pull request to `dev`.

## Credits

Lyrics from [LRCLIB](https://lrclib.net) and NetEase Cloud Music. [Inter](https://rsms.me/inter/) font under SIL Open Font License 1.1. Inspired by Apple's Dynamic Island; not affiliated with Apple.

## License

[MIT](LICENSE)
