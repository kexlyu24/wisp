WISP 0.3.1 FOR WINDOWS
======================

Wisp is a Dynamic Island-style notch for Windows 10/11. It sits at the top
center of your main screen.


1. FONT
-------
Wisp is designed for Apple's SF Pro Display. If it's installed on your PC,
Wisp uses it. If not, Wisp uses Inter, which is built into wisp.exe, so it
looks right either way and nothing gets installed.

Want the exact original look? SF Pro is a free download from Apple:
  a. Go to https://developer.apple.com/fonts/ and download "SF Pro".
  b. The download is a .dmg file. Open it with 7-Zip (https://7-zip.org):
     right-click > 7-Zip > Open archive. Inside, open "SF Pro Fonts.pkg",
     then "SFProFonts.pkg" > "Payload~" > "." > "Library" > "Fonts".
  c. Select all the "SF-Pro-Display-..." files, right-click > Install.
  d. Restart Wisp.


2. RUN IT
---------
  - Run the Wisp installer (installs to %LOCALAPPDATA%\Wisp\wisp.exe with
    no admin prompt), or unzip the portable ZIP and double-click wisp.exe.
  - Windows may show "Windows protected your PC" because the app isn't
    signed. Click "More info" > "Run anyway".
  - The notch appears at the top center of your main screen. Opening Wisp
    again while it is already running simply reveals the active notch.


3. TRY THESE
------------
  - Hover the notch to open it. Move away to close it.
  - Scroll or swipe on the open notch to switch pages:
    Now Playing, Calendar, To-do, Pomodoro, Shelf, Quick Access,
    Notifications. Click the gear button at the top right (or "Settings..."
    in the tray menu) to open the standalone Settings popup window.
  - Calendar: pick a date, click "Add an event", type a title, set the
    time with - / + (or choose "All day") and click Add. Click an event
    to change it, or its x to delete it.
  - Pomodoro: between sessions, use the - / + buttons to change the length
    of focus, short and long breaks. Your lengths are saved.
  - Play music in Spotify, Apple Music, Spotifast, Rustify or the SoundCloud app,
    or a video in Chrome or Edge. The notch shows the track, and the lyrics button
    (bottom left) shows synced or plain lyrics (scroll inside lyrics to browse,
    click Follow to jump back).
  - Fullscreen games on the primary display are detected automatically: Wisp
    hides in exclusive fullscreen and becomes a passive click-through HUD in
    borderless/windowed fullscreen without stealing focus.
  - The volume slider changes only the player: Spotifast's own slider
    follows it; for Spotify, Chrome and Edge it sets that app's level in
    the Windows Volume Mixer. Your Windows volume stays as it is.
  - Drop files on the notch to keep them on the shelf. Drag them back out.
    You can also drag an image straight from Chrome or Edge onto the notch.
  - Text fields (To-do, Calendar, Quick Access) support selecting with the
    mouse or Shift+arrows, Home/End and Ctrl+A/C/X/V.
  - Notifications from any app pop up in the notch.
  - Minimal mode & Auto minimal mode: in Settings > Notch you can toggle
    "Auto minimal mode" (automatically shrinks to a thin sliver when
    covering browser tabs or content; an empty title bar doesn't count)
    and manual "Minimal mode" (always-sliver). Press Ctrl+Alt+M from any
    app to toggle manual Minimal mode, or change/clear the shortcut in
    Settings > General > Shortcuts. Move the mouse to the top edge to open
    the notch anytime.
  - If two music apps are open, Wisp follows the one Windows shows in
    its media overlay (the one you used last). To pin one, use
    Settings > Music player.
  - Settings: click the gear at the right end of the notch's header, or click
    the Wisp icon in the system tray (near the clock, maybe behind the ^
    arrow) and choose "Settings...". "Quit Wisp" is in both places.
  - Appearance & shape: switch between Classic Notch and Floating Island
    in Settings > Notch, or try OLED, Frost, Aura, Slate, Liquid Glass
    and custom image themes in Settings > Appearance.
  - Updates: Settings > Updates checks for a new version; click Update now
    to download, verify and restart into it automatically.


4. GOOD TO KNOW
---------------
  - Your to-dos, calendar events, shelf, settings and cached lyrics are
    stored in
    %APPDATA%\Wisp. Delete that folder to reset everything.
  - Internet access: lyrics lookups on lrclib.net (song title, artist,
    album and length) and, if LRCLIB has no synced lyrics, music.163.com
    (NetEase) with the title and artist; update checks and downloads from
    GitHub (turn off automatic checks in Settings > Updates); and images
    you drag in from a browser, fetched from that image's site.
  - Wisp keeps a local troubleshooting log in %APPDATA%\Wisp\wisp.log.
    It never leaves your PC; attach it when you report a problem.
  - Notifications are only read on your PC, never stored or sent.
  - To remove Wisp: if installed via setup, use Windows Settings > Installed
    apps > Wisp > Uninstall (it asks before deleting %APPDATA%\Wisp). For a
    portable copy, quit Wisp from the tray, turn off "Start with Windows"
    first if enabled, and delete wisp.exe and %APPDATA%\Wisp.


5. CREDITS
----------
Inter font: Copyright (c) 2016 The Inter Project Authors, SIL Open Font
License 1.1 (see Inter-LICENSE.txt). https://rsms.me/inter/


6. FEEDBACK
-----------
Please note: your Windows version, screen size and scaling, what you did,
what happened, and a screenshot if you can. Performance notes are welcome
too (Task Manager > Details > wisp.exe).
