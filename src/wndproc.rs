//! Main Win32 window procedure (`procedure`) and custom message IDs.

use crate::*;

pub(crate) const WM_SETTINGS_IMPORT_BG: u32 = 0x8009;
pub(crate) const WM_QUICK_BROWSE: u32 = 0x800A;
pub(crate) const WM_HOTKEY: u32 = 0x0312;
pub(crate) const WM_WISP_ACTIVATE: u32 = 0x800B;

pub(crate) unsafe extern "system" fn procedure(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize {
    let ptr = GetWindowLongPtrW(hwnd, -21) as *mut State;
    if msg == WM_HOTKEY && !ptr.is_null() {
        // Avoid aliasing `&mut State` while `TrackPopupMenu` or a modal dialog holds the UI loop.
        if w as i32 == HOTKEY_ID_MINIMAL && !(*ptr).menu_active && !(*ptr).modal_dialog_open {
            let s = &mut *ptr;
            s.handle_minimal_hotkey(hwnd);
        }
        return 0;
    }
    if msg == WM_WISP_ACTIVATE && !ptr.is_null() {
        if !(*ptr).menu_active && !(*ptr).modal_dialog_open {
            let s = &mut *ptr;
            s.handle_second_instance_activate(hwnd, std::time::Instant::now());
        }
        return 0;
    }
    if msg == WM_SETTINGS_IMPORT_BG && !ptr.is_null() {
        let owner = {
            let s = &mut *ptr;
            if s.modal_dialog_open || s.smoke {
                return 0;
            }
            s.modal_dialog_open = true;
            let sw_hwnd = s.settings_win.hwnd();
            if !sw_hwnd.is_null() {
                sw_hwnd
            } else {
                hwnd
            }
        };
        let picked = open_image_dialog(owner);
        {
            let s = &mut *ptr;
            s.modal_dialog_open = false;
            if let Some(path) = picked {
                s.apply_imported_custom_bg(&path, hwnd);
            }
            if s.fullscreen_mode == FullscreenMode::None {
                ensure_topmost(hwnd);
            }
            if s.settings_win.is_open() {
                settings_win::SettingsWindow::paint(s);
            }
        }
        return 0;
    }
    if msg == WM_QUICK_BROWSE && !ptr.is_null() {
        {
            let s = &mut *ptr;
            if s.modal_dialog_open || s.smoke || !s.quick_add_mode {
                return 0;
            }
            s.modal_dialog_open = true;
        }
        let picked = open_quick_browse_dialog(hwnd);
        {
            let s = &mut *ptr;
            s.modal_dialog_open = false;
            if s.quick_add_mode {
                if let Some(path) = picked {
                    s.apply_quick_browse_path(&path);
                }
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            if s.fullscreen_mode == FullscreenMode::None {
                ensure_topmost(hwnd);
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        return 0;
    }
    if !ptr.is_null() {
        let s = &mut *ptr;
        if s.shelf_alert.is_some() {
            if msg == 0x202 {
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                let (bx, by, bw, bh) = shelf_alert_button(s);
                if (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y) {
                    s.shelf_alert = None;
                    diagnostics::info("shelf", "Image drop alert dismissed");
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            if msg == 0x100 && (w == 13 || w == 32) {
                s.shelf_alert = None;
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            if (0x100..=0x109).contains(&msg) || (0x201..=0x20e).contains(&msg) {
                return 0;
            }
        }
        // Input (keyboard, mouse, mouse leave, OLE drag) wakes the frame thread from its idle pace at once.
        if (0x100..=0x20e).contains(&msg) || msg == 0x2a3 || (0x8004..=0x8007).contains(&msg) {
            s.wake_motion();
        }
        match msg {
            0x0021 => return 3,
            0x14 => return 1,
            0x0f => {
                if s.fullscreen_mode == FullscreenMode::Exclusive {
                    let mut ps: Paint = std::mem::zeroed();
                    BeginPaint(hwnd, &mut ps);
                    EndPaint(hwnd, &ps);
                    return 0;
                }
                paint(hwnd, s);
                return 0;
            }
            0x8001 => {
                let now = std::time::Instant::now();
                let raw_dt = now.duration_since(s.last_frame).as_secs_f64();
                let dt = clamp_frame_dt(raw_dt, s.was_motion);
                s.last_frame = now;
                if !s.was_motion || s.fullscreen_mode != FullscreenMode::None {
                    s.update_fullscreen(hwnd, now);
                }
                if s.island_top_bridge_hold {
                    if !s.expanded || !s.is_island() || s.fullscreen_mode != FullscreenMode::None {
                        s.island_top_bridge_hold = false;
                    } else {
                        let mut pt = Point::default();
                        let in_bridge =
                            GetCursorPos(&mut pt) != 0 && s.cursor_in_island_top_bridge(pt);
                        if !in_bridge {
                            s.island_top_bridge_hold = false;
                            let dragging = s.vol_drag
                                || s.is_dragging
                                || s.drag_source.is_some()
                                || s.quick_drag.is_some()
                                || s.dragging_input().is_some();
                            if !s.smoke
                                && !s.menu_active
                                && !s.modal_dialog_open
                                && s.shelf_alert.is_none()
                                && !s.todo_editing
                                && !s.cal_editing
                                && !s.quick_editing
                                && !s.quick_add_mode
                                && !dragging
                            {
                                s.expanded = false;
                                s.pressed = -1;
                                s.drag_source = None;
                                s.drag_target = None;
                                s.is_dragging = false;
                                s.ole_drag_target = None;
                                s.layout(hwnd);
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            }
                        }
                    }
                }
                let web_result = s.web_drop_rx.as_ref().and_then(|rx| match rx.try_recv() {
                    Ok(result) => Some(result),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        Some(Err("Image download worker stopped.".into()))
                    }
                    Err(_) => None,
                });
                if let Some(result) = web_result {
                    s.web_drop_rx = None;
                    match result {
                        Ok(path) => {
                            // Complete in the shelf root, never a folder selected after dropping.
                            let folder = s.active_folder.take();
                            s.add_shelf_items(&[path], hwnd);
                            s.active_folder = folder.filter(|i| *i < s.shelf_items.len());
                            diagnostics::info("shelf", "Browser image added to shelf");
                            s.web_drop_status.clear();
                        }
                        Err(e) => {
                            diagnostics::error("shelf", "Browser image download or validation failed; see network and image records");
                            s.shelf_alert = Some(format!("Image download failed: {e}"));
                        }
                    }
                    if s.fullscreen_mode != FullscreenMode::Exclusive {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                if s.shelf_alert.is_some()
                    && !s.expanded
                    && s.fullscreen_mode == FullscreenMode::None
                {
                    s.expanded = true;
                    s.layout(hwnd);
                }
                let custom_bg_changed = s.poll_custom_bg(hwnd);
                if s.quick_icons.poll_ready()
                    && s.fullscreen_mode != FullscreenMode::Exclusive
                    && s.expanded
                    && s.active_tab == TAB_QUICK
                {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                let shelf_event = s.shelf_load_rx.as_ref().map(|rx| rx.try_recv());
                match shelf_event {
                    Some(Ok((loaded, saved))) => {
                        s.shelf_load_rx = None;
                        if s.shelf_items.is_empty() {
                            s.shelf_items = loaded;
                            s.shelf_saved = saved;
                        } else {
                            // User dropped items before startup load completed: keep both and
                            // leave `shelf_saved` at disk state so auto-save persists the merge.
                            s.shelf_saved = saved;
                            s.shelf_dirty = true;
                            let mut existing_paths = std::collections::HashSet::new();
                            for item in &s.shelf_items {
                                if item.is_group() {
                                    for c in &item.children {
                                        existing_paths.insert(c.path.clone());
                                    }
                                } else {
                                    existing_paths.insert(item.path.clone());
                                }
                            }
                            for item in loaded {
                                let dup = if item.is_group() {
                                    item.children
                                        .iter()
                                        .all(|c| existing_paths.contains(&c.path))
                                } else {
                                    existing_paths.contains(&item.path)
                                };
                                if !dup {
                                    s.shelf_items.push(item);
                                }
                            }
                        }
                        if s.fullscreen_mode != FullscreenMode::Exclusive
                            && s.expanded
                            && s.active_tab == TAB_SHELF
                        {
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                    Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                        s.shelf_load_rx = None;
                    }
                    _ => {}
                }
                let updater_changed = s.updater.poll();
                if !s.smoke && s.updater.take_auto_install() {
                    match s.updater.install() {
                        Ok(()) => {
                            s.settings_win.hide();
                            PostMessageW(hwnd, 0x0010, 0, 0);
                            return 0;
                        }
                        Err(e) => {
                            s.updater.status = e;
                            if s.settings_win.is_open() {
                                s.settings_win.request_paint();
                            }
                        }
                    }
                }
                s.ticks += 1;
                while let Ok(mut media) = s.receiver.try_recv() {
                    if !s.smoke {
                        let new_track =
                            media.title != s.media.title || media.artist != s.media.artist;
                        let artwork_changed;
                        if media.title == s.media.title
                            && media.artist == s.media.artist
                            && media.album == s.media.album
                            && media.artwork.is_none()
                        {
                            media.artwork = s.media.artwork.take();
                            artwork_changed = false;
                        } else {
                            s.renderer
                                .as_mut()
                                .unwrap()
                                .set_artwork(media.artwork.as_deref());
                            artwork_changed = true;
                            if s.settings.bg_style == 1 {
                                s.backdrop_params_dirty = true;
                            }
                        }
                        let visual_changed = artwork_changed
                            || new_track
                            || media.album != s.media.album
                            || media.playing != s.media.playing
                            || media.app != s.media.app
                            || media.lyrics_allowed != s.media.lyrics_allowed
                            || media.duration != s.media.duration
                            || (media.pos_secs - s.media.pos_secs).abs() > 0.05;
                        s.media = media;
                        // Ease toward each fresh sample instead of jumping, unless it is a new track or a seek.
                        // Some players repeat a stale position while playing; those repeats are ignored so
                        // the local clock keeps running.
                        let sample = s.media.pos_secs;
                        let fresh = (sample - s.last_sample).abs() > 0.01;
                        s.last_sample = sample;
                        if new_track || !s.media.playing {
                            s.play_pos = sample;
                        } else if fresh {
                            if (sample - s.play_pos).abs() > 1.5 {
                                s.play_pos = sample;
                            } else {
                                s.play_pos += (sample - s.play_pos) * 0.35;
                            }
                        }
                        s.request_lyrics();
                        if visual_changed && s.fullscreen_mode != FullscreenMode::Exclusive {
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                }
                let replies: Vec<lyrics::Reply> = s
                    .lyrics_rx
                    .as_ref()
                    .map(|rx| rx.try_iter().collect())
                    .unwrap_or_default();
                for reply in replies {
                    if reply.key == s.lyrics_key {
                        s.lyrics = reply.status;
                        s.reset_lyric_manual();
                        s.lyric_heights.borrow_mut().clear();
                        s.lyric_tops.borrow_mut().clear();
                        if s.fullscreen_mode != FullscreenMode::Exclusive {
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                }
                if !s.smoke && s.expanded && s.active_tab == TAB_MUSIC && !s.vol_drag {
                    let app_changed = !s.volume.app().eq_ignore_ascii_case(&s.media.app);
                    let waiting_first = s.vol_level < 0. && !s.media.app.is_empty();
                    let check_due = app_changed
                        || waiting_first
                        || s.vol_checked.map_or(true, |t| {
                            now.duration_since(t) >= std::time::Duration::from_millis(350)
                        });
                    if check_due {
                        if !waiting_first || s.vol_checked.is_none() || app_changed {
                            s.vol_checked = Some(now);
                        }
                        // Re-check audio sessions every ~2 s (or immediately on player change),
                        // independent of monitor refresh rate.
                        let refresh_due = s.vol_refreshed.map_or(true, |t| {
                            now.duration_since(t) >= std::time::Duration::from_secs(2)
                        });
                        if app_changed
                            || refresh_due
                            || (s.volume.is_supported()
                                && s.vol_level < 0.
                                && !s.media.app.is_empty()
                                && s.vol_refreshed.map_or(true, |t| {
                                    now.duration_since(t) >= std::time::Duration::from_secs(1)
                                }))
                        {
                            s.vol_refreshed = Some(now);
                            let app = s.media.app.clone();
                            s.volume.refresh(&app);
                        }
                        let (level, muted) = s.volume.get().unwrap_or((-1., false));
                        if level != s.vol_level || muted != s.vol_muted {
                            s.vol_level = level;
                            s.vol_muted = muted;
                            s.vol_checked = Some(now);
                            if s.fullscreen_mode != FullscreenMode::Exclusive {
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            }
                        }
                    }
                } else if ((!s.expanded && s.progress < 0.01)
                    || (s.active_tab != TAB_MUSIC && s.tab_t >= 0.99))
                    && !s.volume.app().is_empty()
                {
                    s.volume.disconnect();
                    s.vol_level = -1.;
                    s.vol_checked = None;
                    s.vol_refreshed = None;
                }
                if s.collapsed_lyrics_active() {
                    let key = (s.lyric_target() as i64, s.center_timer_t() > 0.5);
                    if key != s.clyric_key {
                        s.clyric_key = key;
                        let text = match &s.lyrics {
                            lyrics::Status::Synced(lines) => lines
                                .get(key.0 as usize)
                                .map(|l| l.text.clone())
                                .unwrap_or_default(),
                            _ => String::new(),
                        };
                        let text_w = if text.is_empty() {
                            30.
                        } else {
                            text_width(s.dc, s, 7, &text)
                        };
                        // Equal margins on both sides keep the centered line clear of artwork and waveform/timer.
                        let side = s.collapsed_lyric_side();
                        s.lyric_w_target = (2. * side + text_w).clamp(COL_W, MAX_LYRIC_W);
                    }
                }
                if !s.smoke && s.shelf_dirty && s.shelf_load_rx.is_none() {
                    s.shelf_dirty = false;
                    let data = serialize_shelf(&s.shelf_items);
                    if data != s.shelf_saved {
                        tasks::write_data_async("shelf.txt", data.clone());
                        s.shelf_saved = data;
                    }
                }
                if s.pomo.tick(now) {
                    // Like a Live Activity alert: chime, open on the timer page, close again after a few seconds.
                    MessageBeep(0x40);
                    if !s.smoke && s.fullscreen_mode == FullscreenMode::None {
                        s.active_tab = TAB_POMO;
                        if !s.expanded {
                            s.expanded = true;
                            s.layout(hwnd);
                        }
                        s.alert_until = Some(now + std::time::Duration::from_secs(5));
                    }
                    if s.fullscreen_mode != FullscreenMode::Exclusive {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                if let Some(until) = s.alert_until {
                    if now >= until {
                        s.alert_until = None;
                        let mut r = Rect::default();
                        GetWindowRect(hwnd, &mut r);
                        let mut c = Point::default();
                        GetCursorPos(&mut c);
                        if !(c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom)
                            && !s.todo_editing
                            && !s.cal_editing
                            && !s.quick_editing
                            && !s.quick_add_mode
                            && !s.menu_active
                            && !s.modal_dialog_open
                            && s.shelf_alert.is_none()
                        {
                            s.expanded = false;
                            s.layout(hwnd);
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                }
                let pomo_sec = s.pomo.remaining(now).ceil() as i64;
                if pomo_sec != s.last_pomo_sec {
                    s.last_pomo_sec = pomo_sec;
                    if s.fullscreen_mode != FullscreenMode::Exclusive {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                let editing_any =
                    s.todo_editing || s.cal_editing || s.quick_editing || s.quick_add_mode;
                if editing_any {
                    let phase = (now.duration_since(s.clock).as_millis() / 500) as i64;
                    if phase != s.last_caret_phase {
                        s.last_caret_phase = phase;
                        if s.fullscreen_mode != FullscreenMode::Exclusive {
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                } else {
                    s.last_caret_phase = -1;
                }
                s.update_notices(hwnd, now);
                s.update_cover(hwnd, now);
                let backdrop_changed = s
                    .backdrop_ready
                    .swap(false, std::sync::atomic::Ordering::AcqRel);
                if backdrop_changed {
                    let has_frame = s.backdrop.lock().ok().is_some_and(|b| b.is_some());
                    s.backdrop_has_frame = has_frame;
                    s.backdrop_active_until = has_frame
                        .then_some(now + std::time::Duration::from_millis(BACKDROP_ACTIVE_HOLD_MS));
                }
                let prev_p = s.progress;
                let prev_w = s.panel_w;
                let prev_play = s.play_progress;
                let prev_timer = s.timer_t;
                let prev_h = s.panel_h;
                let prev_lw = s.lyric_w;
                let prev_ct = s.clyric_t;
                let prev_nt = s.notice_t;
                let prev_mini = s.mini_t;
                let prev_it = s.island_t;
                let prev_pct = s.pomo_center_t;
                let prev_br = s.bubble_r_t;
                let prev_bl = s.bubble_l_t;
                let prev_tab = s.tab_t;
                let prev_lt = s.lyrics_t;
                let prev_ls = s.lyric_scroll;
                let prev_lvs = s.lyric_view_scroll;
                let prev_lft = s.lyric_follow_t;
                let was_settings_visible = s.settings_win.is_visible();
                let animating = s.advance_with_clock(dt, raw_dt);
                let settings_sw_moving = s.settings_win_moving;
                let settings_dirty = s.settings_win.take_dirty();
                let resized = s.progress != prev_p
                    || s.panel_w != prev_w
                    || s.play_progress != prev_play
                    || s.timer_t != prev_timer
                    || s.panel_h != prev_h
                    || s.lyric_w != prev_lw
                    || s.clyric_t != prev_ct
                    || s.notice_t != prev_nt
                    || s.mini_t != prev_mini
                    || s.island_t != prev_it
                    || s.pomo_center_t != prev_pct
                    || s.bubble_r_t != prev_br
                    || s.bubble_l_t != prev_bl;
                if (animating || backdrop_changed) && s.fullscreen_mode != FullscreenMode::Exclusive
                {
                    // UpdateLayeredWindow inside paint() atomically commits position, size, and
                    // pixels in one DWM frame—skip per-frame SetWindowPos to avoid layered resize tear.
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                if (s.settings_win.is_visible() || was_settings_visible)
                    && (settings_sw_moving
                        || settings_dirty
                        || updater_changed
                        || custom_bg_changed)
                    && s.settings_win.is_visible()
                {
                    settings_win::SettingsWindow::paint(s);
                }
                // How fast the frame thread runs next (see the thread in main): vsync-locked while the notch
                // or lyrics/UI springs move, ~30 Hz while a visible waveform or download bar updates,
                // and 10 Hz (woken immediately on input via `WakeEvent`) when visually steady.
                let exclusive_hidden = s.fullscreen_mode == FullscreenMode::Exclusive;
                let lyrics_moving = s.lyric_scroll != prev_ls
                    || s.lyric_view_scroll != prev_lvs
                    || s.lyric_follow_t != prev_lft;
                let motion = if exclusive_hidden {
                    settings_sw_moving
                } else {
                    s.smoke
                        || resized
                        || settings_sw_moving
                        || s.header_hover_moving
                        || s.ui_animating
                        || lyrics_moving
                        || s.tab_t != prev_tab
                        || s.lyrics_t != prev_lt
                        || s.is_dragging
                        || s.dragging_out
                        || s.quick_drag.is_some_and(|d| d.active)
                        || s.quick_settling.is_some()
                };
                let backdrop_active = !exclusive_hidden
                    && bg_theme_reveal(s.settings.bg_style, s.progress, s.notice_t, s.mini_t)
                        > 0.001
                    && s.backdrop_active_until.is_some_and(|t| now < t);
                s.update_backdrop(hwnd, resized, motion, backdrop_active);
                let backdrop_ambient = backdrop_active && s.backdrop_active_until.is_some();
                let center_timer_t = s.center_timer_t();
                let music_bubble_visible = (s.bubble_r_kind == island::BubbleKind::Music
                    && s.bubble_r_t > 0.05)
                    || (s.bubble_l_kind == island::BubbleKind::Music && s.bubble_l_t > 0.05);
                let visual_ambient = ambient_visual_active(
                    s.expanded,
                    s.active_tab,
                    s.media.playing,
                    s.reduced_motion,
                    s.collapsed_fade(),
                    center_timer_t,
                    music_bubble_visible,
                );
                let downloading_visible =
                    s.settings_win.is_open() && s.updater.phase == updater::Phase::Downloading;
                let ambient = if exclusive_hidden {
                    downloading_visible
                } else {
                    animating
                        || visual_ambient
                        || downloading_visible
                        || backdrop_ambient
                        || s.island_top_bridge_hold
                };
                let pace_target = if motion {
                    PACE_MOTION
                } else if ambient {
                    PACE_AMBIENT
                } else {
                    PACE_IDLE
                };
                s.was_motion = motion;
                s.pace
                    .store(pace_target, std::sync::atomic::Ordering::Relaxed);
                if !s.usable() {
                    s.hover = -1;
                    s.pressed = -1;
                    s.shelf_hover = -1;
                    s.shelf_remove_hover = -1;
                    s.tab_hover = -1;
                    s.add_button_hover = false;
                    s.breadcrumb_hover = false;
                    s.ole_drag_target = None;
                }
                // A card drag survives settling animations; only closing the notch or leaving the shelf ends it.
                if s.drag_source.is_some() && (!s.expanded || s.active_tab != TAB_SHELF) {
                    s.drag_source = None;
                    s.drag_target = None;
                    s.is_dragging = false;
                    ReleaseCapture();
                }
                let minute_changed = if !s.expanded && !s.media.playing {
                    let mut now_time = Time::default();
                    GetLocalTime(&mut now_time);
                    if now_time.minute != s.last_minute {
                        s.last_minute = now_time.minute;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if s.fullscreen_mode != FullscreenMode::Exclusive
                    && (visual_ambient || (!s.expanded && !s.media.playing && minute_changed))
                {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                if s.fullscreen_mode != FullscreenMode::Exclusive {
                    UpdateWindow(hwnd);
                }
                if s.smoke {
                    if s.ticks == 2 {
                        s.media.playing = true;
                    }
                    if !s.verified && s.play_progress == 1. && !s.expanded {
                        s.expanded = true;
                    }
                    if !s.verified && s.progress == 1. {
                        let mut r = Rect::default();
                        GetWindowRect(hwnd, &mut r);
                        let geom_ok = r.top == 0
                            && r.right - r.left == s.px(NP_W)
                            && r.bottom - r.top == s.px(EXP_H);
                        if geom_ok && !s.smoke_shelf_verified {
                            SendMessageW(hwnd, 0x8004, 0, 0);
                            let drag_enter_ok = s.expanded && s.active_tab == TAB_SHELF;
                            SendMessageW(hwnd, 0x8005, 0, 0);
                            let drag_leave_ok = !s.expanded;
                            let test_files = vec!["test_shelf_file.txt".to_string()];
                            SendMessageW(hwnd, 0x8006, &test_files as *const _ as usize, 0);
                            let drag_drop_ok =
                                s.expanded && s.active_tab == TAB_SHELF && s.shelf_items.len() == 1;
                            let test_files2 = vec!["test_shelf_file_2.txt".to_string()];
                            SendMessageW(hwnd, 0x8006, &test_files2 as *const _ as usize, 0);
                            let add2_ok = s.shelf_items.len() == 2;
                            s.merge_items(1, 0);
                            let folder_ok = s.shelf_items.len() == 1
                                && s.shelf_items[0].is_group()
                                && s.shelf_items[0].children.len() == 2;
                            s.active_folder = Some(0);
                            let folder_view_ok = s.current_items().len() == 2;
                            s.remove_folder_child(0, 0);
                            let ungroup_ok = s.active_folder.is_none()
                                && s.shelf_items.len() == 1
                                && !s.shelf_items[0].is_group();
                            if drag_enter_ok
                                && drag_leave_ok
                                && drag_drop_ok
                                && add2_ok
                                && folder_ok
                                && folder_view_ok
                                && ungroup_ok
                            {
                                s.active_tab = TAB_MUSIC;
                                s.shelf_items.clear();
                                s.smoke_shelf_verified = true;
                                s.smoke_drag_verified = true;
                                s.verified = true;
                                s.expanded = false;
                                s.media.playing = false;
                            }
                        }
                    }
                    if (s.verified && s.progress == 0. && s.play_progress == 0.)
                        || s.clock.elapsed().as_secs_f64() > 4.
                    {
                        let mut r = Rect::default();
                        GetWindowRect(hwnd, &mut r);
                        let ok = s.verified
                            && s.smoke_shelf_verified
                            && s.smoke_drag_verified
                            && r.top == 0
                            && r.right - r.left == s.px(CLOCK_W)
                            && r.bottom - r.top == s.px(COL_H)
                            && s.play_progress == 0.;
                        let _ = std::fs::write("smoke-result.txt", format!("{}: layered alpha rendering; expanded {}x{}, collapsed {}x{}; shelf integration & folder grouping verified; mode transition verified; {} compositor ticks in {:.3}s.\n", if ok { "PASS" } else { "FAIL" }, NP_W, EXP_H, CLOCK_W, COL_H, s.ticks, s.clock.elapsed().as_secs_f64()));
                        DestroyWindow(hwnd);
                        return 0;
                    }
                }
                return 0;
            }
            0x200 => {
                if let Some(mut drag) = s.quick_drag {
                    let x = (l as i16) as f64 / s.scale;
                    let y = ((l >> 16) as i16) as f64 / s.scale;
                    drag.active = drag.active || (x - drag.sx).abs().max((y - drag.sy).abs()) >= 6.;
                    s.quick_drag = Some(drag);
                    s.quick_pointer = (x, y);
                    s.quick_drag_hover = if drag.active {
                        quick_drag_drop_target(x, y, s.quick_scroll * 2, s.quick_items.len())
                    } else {
                        None
                    };
                    s.hover = if drag.active { -1 } else { s.quick_hit(x, y) };
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let mut tracking = MouseTracking {
                    size: size_of::<MouseTracking>() as u32,
                    flags: 2,
                    hwnd,
                    hover_time: 0,
                };
                TrackMouseEvent(&mut tracking);
                s.island_top_bridge_hold = false;
                if s.notice_shown() {
                    s.notice_hover = true;
                    return 0;
                }
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                if !s.expanded {
                    let hit = if s.is_island() {
                        island::island_collapsed_hit(
                            x,
                            y,
                            s.island_geometry(),
                            s.bubble_l_t,
                            s.bubble_r_t,
                            s.bubble_l_kind,
                            s.bubble_r_kind,
                        )
                    } else {
                        island::IslandHit::MainPill
                    };
                    let next_bh = match hit {
                        island::IslandHit::LeftBubble(_) => -1,
                        island::IslandHit::RightBubble(_) => 1,
                        _ => 0,
                    };
                    if s.bubble_hovered != next_bh {
                        s.bubble_hovered = next_bh;
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                    let hover_suppressed = s
                        .island_hover_suppress_until
                        .is_some_and(|t| std::time::Instant::now() < t);
                    if !s.smoke
                        && s.settings.open_on_hover
                        && !hover_suppressed
                        && s.fullscreen_mode == FullscreenMode::None
                        && island_hover_should_expand(s.is_island(), hit)
                    {
                        s.expanded = true;
                        if s.active_tab == TAB_NOTIF {
                            s.notif_unread = false;
                        }
                        s.bubble_hovered = 0;
                        s.layout(hwnd);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                } else if s.bubble_hovered != 0 {
                    s.bubble_hovered = 0;
                }
                if let Some(id) = s.dragging_input() {
                    s.input_pointer(id, x, true);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let mut changed = false;
                if s.vol_drag {
                    s.set_volume_x(x);
                    changed = true;
                }
                if s.usable() {
                    let hit = if y < HEADER_H { s.header_hit(x, y) } else { -1 };
                    let bc_hover = hit == 12;
                    if s.breadcrumb_hover != bc_hover {
                        s.breadcrumb_hover = bc_hover;
                        changed = true;
                    }
                    let tab_hover = if hit == 12 { -1 } else { hit };
                    if s.tab_hover != tab_hover {
                        s.tab_hover = tab_hover;
                        changed = true;
                    }
                    if s.active_tab == TAB_MUSIC {
                        let hover = s.music_hit(x, y);
                        if s.hover != hover {
                            s.hover = hover;
                            changed = true;
                        }
                        if s.shelf_hover != -1 || s.shelf_remove_hover != -1 || s.add_button_hover {
                            s.shelf_hover = -1;
                            s.shelf_remove_hover = -1;
                            s.add_button_hover = false;
                            changed = true;
                        }
                    } else if s.active_tab == TAB_CAL
                        || s.active_tab == TAB_TODO
                        || s.active_tab == TAB_POMO
                        || s.active_tab == TAB_QUICK
                        || s.active_tab == TAB_NOTIF
                    {
                        let hover = match s.active_tab {
                            TAB_CAL => s.cal_hit(x, y),
                            TAB_TODO => s.todo_hit(x, y),
                            TAB_POMO => pomo_hit(x, y),
                            TAB_QUICK => s.quick_hit(x, y),
                            _ => s.notif_hit(x, y),
                        };
                        if s.hover != hover {
                            s.hover = hover;
                            changed = true;
                        }
                    } else if s.active_tab == TAB_SHELF {
                        if s.hover != -1 {
                            s.hover = -1;
                            changed = true;
                        }
                        if let Some(src_idx) = s.drag_source {
                            let dx = x - s.drag_start_pos.0;
                            let dy = y - s.drag_start_pos.1;
                            if !s.is_dragging && (dx * dx + dy * dy >= 16.) {
                                s.is_dragging = true;
                            }
                            let outside =
                                x < 0. || y < 0. || x > s.panel_w_now() || y > s.panel_h_now();
                            if s.is_dragging && (outside || s.active_folder.is_some()) {
                                let paths = s.drag_paths(src_idx);
                                s.drag_source = None;
                                s.is_dragging = false;
                                s.drag_target = None;
                                ReleaseCapture();
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                s.dragging_out = true;
                                drag_out(hwnd, &paths);
                                s.dragging_out = false;
                                let mut r = Rect::default();
                                GetWindowRect(hwnd, &mut r);
                                let mut c = Point::default();
                                GetCursorPos(&mut c);
                                if !(c.x >= r.left
                                    && c.x < r.right
                                    && c.y >= r.top
                                    && c.y < r.bottom)
                                {
                                    s.expanded = false;
                                    s.hover = -1;
                                    s.pressed = -1;
                                    s.shelf_hover = -1;
                                    s.shelf_remove_hover = -1;
                                    s.layout(hwnd);
                                }
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                return 0;
                            }
                            if s.is_dragging {
                                s.drag_current_pos = (x, y);
                                let count = s.shelf_items.len();
                                let card_w = CARD_W;
                                let card_h = CARD_H;
                                let card_spacing = CARD_GAP;
                                let total_w = count as f64 * card_w
                                    + (count.saturating_sub(1)) as f64 * card_spacing;
                                let start_x = if count <= 4 {
                                    (EXP_W - total_w) / 2.
                                } else {
                                    24. - s.shelf_scroll
                                };
                                let mut target = None;
                                for idx in 0..count {
                                    if idx == src_idx {
                                        continue;
                                    }
                                    let card_x = start_x + idx as f64 * (card_w + card_spacing);
                                    let card_y = CARD_Y;
                                    if x >= card_x
                                        && x <= card_x + card_w
                                        && y >= card_y
                                        && y <= card_y + card_h
                                    {
                                        target = Some(idx);
                                        break;
                                    }
                                }
                                if s.drag_target != target {
                                    s.drag_target = target;
                                }
                                changed = true;
                            }
                        }

                        if !s.is_dragging {
                            let items = s.current_items();
                            let count = items.len();
                            if count == 0 {
                                let add_btn = in_drop_zone(x, y);
                                if s.add_button_hover != add_btn {
                                    s.add_button_hover = add_btn;
                                    changed = true;
                                }
                                if s.shelf_hover != -1 || s.shelf_remove_hover != -1 {
                                    s.shelf_hover = -1;
                                    s.shelf_remove_hover = -1;
                                    changed = true;
                                }
                            } else {
                                let card_w = CARD_W;
                                let card_h = CARD_H;
                                let card_spacing = CARD_GAP;
                                let total_w = count as f64 * card_w
                                    + (count.saturating_sub(1)) as f64 * card_spacing;
                                let start_x = if count <= 4 {
                                    (EXP_W - total_w) / 2.
                                } else {
                                    24. - s.shelf_scroll
                                };
                                let mut card_hover = -1;
                                let mut rem_hover = -1;
                                for idx in 0..count {
                                    let card_x = start_x + idx as f64 * (card_w + card_spacing);
                                    let card_y = CARD_Y;
                                    let rem_dx = x - (card_x + CLOSE_DX);
                                    let rem_dy = y - (card_y + CLOSE_DY);
                                    if rem_dx * rem_dx + rem_dy * rem_dy <= 100. {
                                        card_hover = idx as i32;
                                        rem_hover = idx as i32;
                                        break;
                                    }
                                    if x >= card_x
                                        && x <= card_x + card_w
                                        && y >= card_y
                                        && y <= card_y + card_h
                                    {
                                        card_hover = idx as i32;
                                        break;
                                    }
                                }
                                if s.shelf_hover != card_hover {
                                    s.shelf_hover = card_hover;
                                    changed = true;
                                }
                                if s.shelf_remove_hover != rem_hover {
                                    s.shelf_remove_hover = rem_hover;
                                    changed = true;
                                }
                            }
                        }
                    }
                } else {
                    if s.hover != -1
                        || s.shelf_hover != -1
                        || s.shelf_remove_hover != -1
                        || s.tab_hover != -1
                        || s.add_button_hover
                        || s.breadcrumb_hover
                    {
                        s.hover = -1;
                        s.shelf_hover = -1;
                        s.shelf_remove_hover = -1;
                        s.tab_hover = -1;
                        s.add_button_hover = false;
                        s.breadcrumb_hover = false;
                        changed = true;
                    }
                }
                if changed {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x201 => {
                if s.notice_shown() {
                    return 0;
                }
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                if s.usable()
                    && s.active_tab == TAB_QUICK
                    && s.quick_input.trim().is_empty()
                    && !s.quick_add_mode
                {
                    let hit = s.quick_hit(x, y);
                    if hit >= 8000 && ((hit - 8000) as usize) < s.quick_items.len() {
                        s.quick_editing = false;
                        s.sync_quick_motion(false);
                        s.quick_drag = Some(QuickDrag {
                            idx: (hit - 8000) as usize,
                            sx: x,
                            sy: y,
                            start_scroll_y: s.quick_scroll_pos * QUICK_ROW_STEP,
                            active: false,
                        });
                        s.quick_pointer = (x, y);
                        s.quick_drag_hover = None;
                        s.quick_settling = None;
                        s.reset_quick_drag_scroll();
                        SetCapture(hwnd);
                        return 0;
                    }
                }
                if s.usable() {
                    let field = match s.active_tab {
                        TAB_TODO if s.todo_hit(x, y) == 1000 => {
                            s.todo_click(hwnd, 1000);
                            Some(0)
                        }
                        TAB_CAL if s.cal_hit(x, y) == 5000 => {
                            if !s.cal_editing {
                                s.start_new_event(hwnd);
                            }
                            SetForegroundWindow(hwnd);
                            SetFocus(hwnd);
                            Some(1)
                        }
                        TAB_QUICK => match s.quick_hit(x, y) {
                            6000 => {
                                s.quick_click(hwnd, 6000);
                                Some(2)
                            }
                            6010 | 6011 => {
                                let hit = s.quick_hit(x, y);
                                s.quick_click(hwnd, hit);
                                Some(if hit == 6010 { 3 } else { 4 })
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(id) = field {
                        s.end_input_drag();
                        s.input_pointer(id, x, GetKeyState(0x10) < 0);
                        s.input_mut(id).1.dragging = true;
                        SetCapture(hwnd);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                    let pressed = if y < HEADER_H {
                        match s.header_hit(x, y) {
                            12 => 120,
                            10 => 110,
                            t if t >= 0 => 100 + t,
                            _ => -1,
                        }
                    } else if s.active_tab == TAB_MUSIC {
                        s.music_hit(x, y)
                    } else if s.active_tab == TAB_CAL {
                        s.cal_hit(x, y)
                    } else if s.active_tab == TAB_TODO {
                        s.todo_hit(x, y)
                    } else if s.active_tab == TAB_POMO {
                        pomo_hit(x, y)
                    } else if s.active_tab == TAB_QUICK {
                        s.quick_hit(x, y)
                    } else if s.active_tab == TAB_NOTIF {
                        s.notif_hit(x, y)
                    } else if s.active_tab != TAB_SHELF {
                        -1
                    } else if s.shelf_items.is_empty() {
                        if in_drop_zone(x, y) {
                            200
                        } else {
                            -1
                        }
                    } else {
                        let items = s.current_items();
                        let count = items.len();
                        let card_w = CARD_W;
                        let card_h = CARD_H;
                        let card_spacing = CARD_GAP;
                        let total_w =
                            count as f64 * card_w + (count.saturating_sub(1)) as f64 * card_spacing;
                        let start_x = if count <= 4 {
                            (EXP_W - total_w) / 2.
                        } else {
                            24. - s.shelf_scroll
                        };
                        let mut clicked_card = None;
                        let mut clicked_rem = false;
                        for idx in 0..count {
                            let card_x = start_x + idx as f64 * (card_w + card_spacing);
                            let card_y = CARD_Y;
                            let rem_dx = x - (card_x + CLOSE_DX);
                            let rem_dy = y - (card_y + CLOSE_DY);
                            if rem_dx * rem_dx + rem_dy * rem_dy <= 100. {
                                clicked_card = Some(idx);
                                clicked_rem = true;
                                break;
                            }
                            if x >= card_x
                                && x <= card_x + card_w
                                && y >= card_y
                                && y <= card_y + card_h
                            {
                                clicked_card = Some(idx);
                                break;
                            }
                        }
                        if let Some(card_idx) = clicked_card {
                            if !clicked_rem {
                                s.drag_source = Some(card_idx);
                                s.drag_start_pos = (x, y);
                                s.drag_current_pos = (x, y);
                                s.is_dragging = false;
                                s.drag_target = None;
                                SetCapture(hwnd);
                            }
                        }
                        -1
                    };
                    if pressed == 7 && s.active_tab == TAB_MUSIC {
                        s.vol_drag = true;
                        SetCapture(hwnd);
                        s.set_volume_x(x);
                    }
                    if s.pressed != pressed {
                        s.pressed = pressed;
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                return 0;
            }
            0x2a3 => {
                if s.notice_hover {
                    // Leaving a notification gives it a moment before it goes.
                    s.notice_hover = false;
                    if let Some(until) = s.notice_until {
                        s.notice_until = Some(until.max(
                            std::time::Instant::now() + std::time::Duration::from_millis(1200),
                        ));
                    }
                    return 0;
                }
                let dragging = s.vol_drag
                    || s.is_dragging
                    || s.drag_source.is_some()
                    || s.quick_drag.is_some()
                    || s.dragging_input().is_some();
                if !dragging {
                    let had_hover = s.hover != -1
                        || s.shelf_hover != -1
                        || s.shelf_remove_hover != -1
                        || s.tab_hover != -1
                        || s.add_button_hover
                        || s.breadcrumb_hover
                        || s.bubble_hovered != 0;
                    s.hover = -1;
                    s.shelf_hover = -1;
                    s.shelf_remove_hover = -1;
                    s.tab_hover = -1;
                    s.add_button_hover = false;
                    s.breadcrumb_hover = false;
                    s.bubble_hovered = 0;
                    if had_hover {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                if !s.smoke
                    && !s.menu_active
                    && !s.modal_dialog_open
                    && s.shelf_alert.is_none()
                    && !s.todo_editing
                    && !s.cal_editing
                    && !s.quick_editing
                    && !s.quick_add_mode
                    && !dragging
                {
                    if s.is_island() && s.expanded {
                        let mut pt = Point::default();
                        if GetCursorPos(&mut pt) != 0 && s.cursor_in_island_top_bridge(pt) {
                            s.island_top_bridge_hold = true;
                            return 0;
                        }
                    }
                    s.island_top_bridge_hold = false;
                    s.expanded = false;
                    s.pressed = -1;
                    s.drag_source = None;
                    s.drag_target = None;
                    s.is_dragging = false;
                    s.ole_drag_target = None;
                    s.layout(hwnd);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x202 => {
                if let Some(drag) = s.quick_drag.take() {
                    ReleaseCapture();
                    s.quick_drag_hover = None;
                    s.reset_quick_drag_scroll();
                    let from = drag.idx;
                    let x = (l as i16) as f64 / s.scale;
                    let y = ((l >> 16) as i16) as f64 / s.scale;
                    let hit = s.quick_hit(x, y);
                    if s.expanded && s.active_tab == TAB_QUICK && s.quick_input.trim().is_empty() {
                        if drag.active {
                            let to = quick_drag_drop_target(
                                x,
                                y,
                                s.quick_scroll * 2,
                                s.quick_items.len(),
                            );
                            if let Some(to) = to.filter(|&i| i < s.quick_items.len()) {
                                if from < s.quick_items.len() && from != to {
                                    let item = s.quick_items.remove(from);
                                    s.quick_items.insert(to, item);
                                    if from < s.quick_motion.len() && to < s.quick_motion.len() {
                                        let m = s.quick_motion.remove(from);
                                        s.quick_motion.insert(to, m);
                                    }
                                    s.quick_settling = Some(to);
                                    if !s.smoke {
                                        tasks::save_quick_items(&s.quick_items);
                                    }
                                } else {
                                    s.quick_settling = Some(from);
                                }
                            } else {
                                s.quick_settling = Some(from);
                            }
                        } else if hit == 8000 + from as i32 {
                            s.quick_click(hwnd, hit);
                        }
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if let Some(id) = s.dragging_input() {
                    s.input_pointer(id, (l as i16) as f64 / s.scale, true);
                    s.end_input_drag();
                    ReleaseCapture();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if s.notice_shown() && s.fullscreen_mode == FullscreenMode::None {
                    s.open_notice(hwnd);
                    return 0;
                }
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                if s.pressed >= 0 {
                    s.pressed = -1;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                if s.vol_drag {
                    s.vol_drag = false;
                    ReleaseCapture();
                    let mut r = Rect::default();
                    GetWindowRect(hwnd, &mut r);
                    let mut c = Point::default();
                    GetCursorPos(&mut c);
                    if !s.smoke
                        && !(c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom)
                    {
                        s.expanded = false;
                        s.hover = -1;
                        s.layout(hwnd);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let had_capture = s.drag_source.is_some();
                if had_capture {
                    ReleaseCapture();
                }
                if s.is_dragging {
                    let src = s.drag_source.take();
                    let tgt = s.drag_target.take();
                    s.is_dragging = false;
                    if let (Some(source_idx), Some(target_idx)) = (src, tgt) {
                        s.merge_items(source_idx, target_idx);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    let mut r = Rect::default();
                    GetWindowRect(hwnd, &mut r);
                    let mut p = Point::default();
                    GetCursorPos(&mut p);
                    if !(p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) {
                        s.expanded = false;
                        s.hover = -1;
                        s.pressed = -1;
                        s.shelf_hover = -1;
                        s.shelf_remove_hover = -1;
                        s.tab_hover = -1;
                        s.add_button_hover = false;
                        s.breadcrumb_hover = false;
                        s.layout(hwnd);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                    return 0;
                }
                s.drag_source = None;
                s.drag_target = None;
                s.is_dragging = false;
                if had_capture {
                    let mut r = Rect::default();
                    GetWindowRect(hwnd, &mut r);
                    let mut p = Point::default();
                    GetCursorPos(&mut p);
                    if !(p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) {
                        s.expanded = false;
                        s.hover = -1;
                        s.pressed = -1;
                        s.shelf_hover = -1;
                        s.shelf_remove_hover = -1;
                        s.tab_hover = -1;
                        s.add_button_hover = false;
                        s.breadcrumb_hover = false;
                        s.layout(hwnd);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                }
                if y < HEADER_H {
                    if s.usable() {
                        match s.header_hit(x, y) {
                            12 => {
                                s.active_folder = None;
                                s.shelf_scroll = 0.;
                                s.shelf_hover = -1;
                                s.shelf_remove_hover = -1;
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                return 0;
                            }
                            HEADER_SETTINGS => {
                                if !s.modal_dialog_open {
                                    settings_win::SettingsWindow::toggle(s);
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                                return 0;
                            }
                            t if (0..TAB_COUNT as i32).contains(&t) => {
                                s.active_tab = t as usize;
                                if s.active_tab == TAB_NOTIF {
                                    s.notif_unread = false;
                                }
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                return 0;
                            }
                            10 => {
                                if s.active_tab == TAB_TODO {
                                    s.todos.retain(|t| !t.done);
                                    s.clamp_todo_scroll();
                                    s.save_todos();
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                    return 0;
                                }
                                if s.active_tab == TAB_NOTIF {
                                    let n = s.notif_history.len();
                                    for k in 0..NOTIF_ROWS {
                                        let i = s.notif_scroll + k;
                                        if i < n {
                                            let y = NOTIF_Y0
                                                + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);
                                            s.dismissing_notifs.push(DismissingNotice {
                                                notice: s.notif_history[i].clone(),
                                                y,
                                                progress: -(k as f64 * 0.08),
                                                velocity: 0.0,
                                            });
                                        }
                                    }
                                    s.notif_history.clear();
                                    s.notif_scroll = 0;
                                    s.notif_scroll_pos = 0.;
                                    s.hover = -1;
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                    return 0;
                                }
                                s.shelf_items.clear();
                                s.shelf_dirty = true;
                                s.active_folder = None;
                                s.shelf_scroll = 0.;
                                s.shelf_hover = -1;
                                s.shelf_remove_hover = -1;
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                return 0;
                            }
                            _ => {}
                        }
                    }
                    if !s.expanded && s.fullscreen_mode == FullscreenMode::None {
                        if s.is_island() {
                            let hit = island::island_collapsed_hit(
                                x,
                                y,
                                s.island_geometry(),
                                s.bubble_l_t,
                                s.bubble_r_t,
                                s.bubble_l_kind,
                                s.bubble_r_kind,
                            );
                            match island_click_action(hit, s.island_slots(), s.active_tab) {
                                IslandClickAction::FocusMusic => {
                                    s.island_center_override =
                                        island::IslandCenterOverride::PreferMusic;
                                    if s.settings.collapsed_lyrics && !s.lyrics_on {
                                        s.lyrics_on = true;
                                        s.request_lyrics();
                                    }
                                    s.island_hover_suppress_until = Some(
                                        std::time::Instant::now()
                                            + std::time::Duration::from_millis(450),
                                    );
                                    s.bubble_hovered = 0;
                                    s.wake_motion();
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                                IslandClickAction::FocusPomo => {
                                    s.island_center_override =
                                        island::IslandCenterOverride::PreferPomo;
                                    s.island_hover_suppress_until = Some(
                                        std::time::Instant::now()
                                            + std::time::Duration::from_millis(450),
                                    );
                                    s.bubble_hovered = 0;
                                    s.wake_motion();
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                                IslandClickAction::OpenTab(target_tab) => {
                                    s.active_tab = target_tab;
                                    s.tab_from = target_tab;
                                    s.tab_to = target_tab;
                                    s.tab_t = 1.;
                                    if target_tab == TAB_NOTIF {
                                        s.notif_unread = false;
                                    }
                                    s.expanded = true;
                                    s.bubble_hovered = 0;
                                    s.layout(hwnd);
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                                IslandClickAction::None => {}
                            }
                        } else {
                            s.expanded = true;
                            s.layout(hwnd);
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                } else if s.usable() {
                    if s.active_tab == TAB_MUSIC {
                        let hit = s.music_hit(x, y);
                        s.music_click(x, hit);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab == TAB_CAL {
                        let hit = s.cal_hit(x, y);
                        s.cal_click(hwnd, hit);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab == TAB_TODO {
                        let hit = s.todo_hit(x, y);
                        s.todo_click(hwnd, hit);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab == TAB_POMO {
                        s.pomo_click(pomo_hit(x, y));
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab == TAB_QUICK {
                        let hit = s.quick_hit(x, y);
                        s.quick_click(hwnd, hit);
                    } else if s.active_tab == TAB_NOTIF {
                        let hit = s.notif_hit(x, y);
                        s.notif_click(hwnd, hit);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab != TAB_SHELF {
                    } else if s.shelf_items.is_empty() {
                        if in_drop_zone(x, y) {
                            let paths = open_file_dialog(hwnd);
                            s.add_shelf_items(&paths, hwnd);
                        }
                    } else if let Some(folder_idx) = s.active_folder {
                        if folder_idx < s.shelf_items.len() && s.shelf_items[folder_idx].is_group()
                        {
                            let count = s.shelf_items[folder_idx].children.len();
                            let card_w = CARD_W;
                            let card_h = CARD_H;
                            let card_spacing = CARD_GAP;
                            let total_w = count as f64 * card_w
                                + (count.saturating_sub(1)) as f64 * card_spacing;
                            let start_x = if count <= 4 {
                                (EXP_W - total_w) / 2.
                            } else {
                                24. - s.shelf_scroll
                            };
                            let mut removed_idx = None;
                            let mut clicked_idx = None;
                            for idx in 0..count {
                                let card_x = start_x + idx as f64 * (card_w + card_spacing);
                                let card_y = CARD_Y;
                                let rem_dx = x - (card_x + CLOSE_DX);
                                let rem_dy = y - (card_y + CLOSE_DY);
                                if rem_dx * rem_dx + rem_dy * rem_dy <= 100. {
                                    removed_idx = Some(idx);
                                    break;
                                }
                                if x >= card_x
                                    && x <= card_x + card_w
                                    && y >= card_y
                                    && y <= card_y + card_h
                                {
                                    clicked_idx = Some(idx);
                                    break;
                                }
                            }
                            if let Some(child_idx) = removed_idx {
                                s.remove_folder_child(folder_idx, child_idx);
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            } else if let Some(child_idx) = clicked_idx {
                                open_file(&s.shelf_items[folder_idx].children[child_idx].path);
                            }
                        } else {
                            s.active_folder = None;
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    } else {
                        let count = s.shelf_items.len();
                        let card_w = CARD_W;
                        let card_h = CARD_H;
                        let card_spacing = CARD_GAP;
                        let total_w =
                            count as f64 * card_w + (count.saturating_sub(1)) as f64 * card_spacing;
                        let start_x = if count <= 4 {
                            (EXP_W - total_w) / 2.
                        } else {
                            24. - s.shelf_scroll
                        };
                        let mut removed_idx = None;
                        let mut clicked_idx = None;
                        for idx in 0..count {
                            let card_x = start_x + idx as f64 * (card_w + card_spacing);
                            let card_y = CARD_Y;
                            let rem_dx = x - (card_x + CLOSE_DX);
                            let rem_dy = y - (card_y + CLOSE_DY);
                            if rem_dx * rem_dx + rem_dy * rem_dy <= 100. {
                                removed_idx = Some(idx);
                                break;
                            }
                            if x >= card_x
                                && x <= card_x + card_w
                                && y >= card_y
                                && y <= card_y + card_h
                            {
                                clicked_idx = Some(idx);
                                break;
                            }
                        }
                        if let Some(idx) = removed_idx {
                            s.shelf_items.remove(idx);
                            s.shelf_dirty = true;
                            if s.shelf_items.len() <= 4 {
                                s.shelf_scroll = 0.;
                            }
                            s.shelf_hover = -1;
                            s.shelf_remove_hover = -1;
                            s.shelf_anim.card_hover.reset();
                            s.shelf_anim.rem_hover_t = 0.;
                            s.shelf_anim.rem_hover_v = 0.;
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        } else if let Some(idx) = clicked_idx {
                            if s.shelf_items[idx].is_group() {
                                s.active_folder = Some(idx);
                                s.shelf_scroll = 0.;
                                s.shelf_hover = -1;
                                s.shelf_remove_hover = -1;
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            } else {
                                open_file(&s.shelf_items[idx].path);
                            }
                        }
                    }
                }
                return 0;
            }
            0x205 => {
                if s.notice_shown() && s.fullscreen_mode == FullscreenMode::None {
                    s.notice_until = None;
                    s.notice_hover = false;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                if s.usable() && s.active_tab == TAB_SHELF && y >= 50. {
                    if let Some(folder_idx) = s.active_folder {
                        if folder_idx < s.shelf_items.len() && s.shelf_items[folder_idx].is_group()
                        {
                            let count = s.shelf_items[folder_idx].children.len();
                            let card_w = CARD_W;
                            let card_h = CARD_H;
                            let card_spacing = CARD_GAP;
                            let total_w = count as f64 * card_w
                                + (count.saturating_sub(1)) as f64 * card_spacing;
                            let start_x = if count <= 4 {
                                (EXP_W - total_w) / 2.
                            } else {
                                24. - s.shelf_scroll
                            };
                            for idx in 0..count {
                                let card_x = start_x + idx as f64 * (card_w + card_spacing);
                                let card_y = CARD_Y;
                                if x >= card_x
                                    && x <= card_x + card_w
                                    && y >= card_y
                                    && y <= card_y + card_h
                                {
                                    open_in_explorer(&s.shelf_items[folder_idx].children[idx].path);
                                    return 0;
                                }
                            }
                        }
                    } else if !s.shelf_items.is_empty() {
                        let count = s.shelf_items.len();
                        let card_w = CARD_W;
                        let card_h = CARD_H;
                        let card_spacing = CARD_GAP;
                        let total_w =
                            count as f64 * card_w + (count.saturating_sub(1)) as f64 * card_spacing;
                        let start_x = if count <= 4 {
                            (EXP_W - total_w) / 2.
                        } else {
                            24. - s.shelf_scroll
                        };
                        for idx in 0..count {
                            let card_x = start_x + idx as f64 * (card_w + card_spacing);
                            let card_y = CARD_Y;
                            if x >= card_x
                                && x <= card_x + card_w
                                && y >= card_y
                                && y <= card_y + card_h
                            {
                                if s.shelf_items[idx].is_group() {
                                    if let Some(first) = s.shelf_items[idx].children.first() {
                                        open_in_explorer(&first.path);
                                    }
                                } else {
                                    open_in_explorer(&s.shelf_items[idx].path);
                                }
                                return 0;
                            }
                        }
                    }
                }
                return 0;
            }
            0x020a | 0x020e => {
                let delta = (w as i32 >> 16) as i16 as f64;
                let mut r = Rect::default();
                GetWindowRect(hwnd, &mut r);
                let y = (((l >> 16) as i16) as i32 - r.top) as f64 / s.scale;
                let count = s.current_items().len();
                // Wheel over the volume control changes the volume.
                if msg == 0x020a && s.usable() && s.active_tab == TAB_MUSIC && s.vol_level >= 0. {
                    let x = (((l as i16) as i32 - r.left) as f64) / s.scale;
                    if x >= SPEAKER_X - 16. && (y - (s.panel_h - 26.)).abs() <= 16. {
                        let level = (s.vol_level + (delta / 120.) as f32 * 0.04).clamp(0., 1.);
                        s.volume.set_level(level);
                        s.vol_level = level;
                        if level > 0. {
                            s.vol_muted = false;
                        }
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                }
                // Wheel inside the expanded synced lyrics viewport scrolls lyrics manually.
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_MUSIC
                    && s.lyrics_t == 1.
                    && (LYRIC_TOP..s.panel_h - LYRIC_BOTTOM_PAD).contains(&y)
                    && s.scroll_lyrics_by(delta, std::time::Instant::now())
                {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let cal_rows = s.agenda_rows().1;
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_CAL
                    && s.calendar.selected_schedule_count() > cal_rows
                {
                    let max_scroll = s
                        .calendar
                        .selected_schedule_count()
                        .saturating_sub(cal_rows);
                    s.cal_scroll = if delta < 0. {
                        (s.cal_scroll + 1).min(max_scroll)
                    } else {
                        s.cal_scroll.saturating_sub(1)
                    };
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_TODO
                    && s.todos.len() > TODO_ROWS
                    && y >= ROW_Y0
                {
                    s.todo_scroll = if delta < 0. {
                        s.todo_scroll + 1
                    } else {
                        s.todo_scroll.saturating_sub(1)
                    };
                    s.clamp_todo_scroll();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_NOTIF
                    && s.notif_history.len() > NOTIF_ROWS
                    && y >= NOTIF_Y0
                {
                    s.notif_scroll = if delta < 0. {
                        s.notif_scroll + 1
                    } else {
                        s.notif_scroll.saturating_sub(1)
                    };
                    s.clamp_notif_scroll();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_SHELF
                    && count > 4
                    && y >= CARD_Y
                {
                    let total_w = count as f64 * CARD_W + (count - 1) as f64 * CARD_GAP;
                    let max_scroll = (total_w - (EXP_W - 48.)).max(0.);
                    s.shelf_scroll = (s.shelf_scroll - delta * 0.5).clamp(0., max_scroll);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if let Some(drag) = s.quick_drag {
                    if msg == 0x020a
                        && drag.active
                        && s.active_tab == TAB_QUICK
                        && !s.quick_add_mode
                    {
                        let max_scroll = quick_max_scroll(s.quick_items.len());
                        if max_scroll > 0 {
                            s.quick_scroll = if delta < 0. {
                                (s.quick_scroll + 1).min(max_scroll)
                            } else {
                                s.quick_scroll.saturating_sub(1)
                            };
                            s.reset_quick_drag_scroll();
                            let (px, py) = s.quick_pointer;
                            s.quick_drag_hover = quick_drag_drop_target(
                                px,
                                py,
                                s.quick_scroll * 2,
                                s.quick_items.len(),
                            );
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                    return 0;
                }
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_QUICK
                    && !s.quick_add_mode
                    && y >= 80.
                {
                    let filtered_len =
                        tasks::filter_quick_items_count(&s.quick_items, &s.quick_input);
                    let max_scroll = quick_max_scroll(filtered_len);
                    if max_scroll > 0 {
                        s.quick_scroll = if delta < 0. {
                            (s.quick_scroll + 1).min(max_scroll)
                        } else {
                            s.quick_scroll.saturating_sub(1)
                        };
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                }
                if s.expanded && s.progress > 0.5 {
                    // Wheel down / swipe right goes to the next page. One page per gesture: input is
                    // dropped while a switch is still landing, and touchpad deltas accumulate to a notch.
                    let step = if msg == 0x020e { delta } else { -delta };
                    let settling = s.tab_to != s.active_tab || s.tab_t < 0.6;
                    if settling || step.signum() != s.wheel_acc.signum() {
                        s.wheel_acc = 0.;
                    }
                    if !settling {
                        s.wheel_acc += step;
                        if s.wheel_acc.abs() >= 120. {
                            let next = if s.wheel_acc > 0. {
                                (s.active_tab + 1).min(TAB_COUNT - 1)
                            } else {
                                s.active_tab.saturating_sub(1)
                            };
                            s.wheel_acc = 0.;
                            if next != s.active_tab {
                                s.active_tab = next;
                                if s.active_tab == TAB_NOTIF {
                                    s.notif_unread = false;
                                }
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            }
                        }
                    }
                    return 0;
                }
            }
            0x0233 => {
                let hdrop = w as Handle;
                let count = DragQueryFileW(hdrop, 0xFFFFFFFF, null_mut(), 0);
                let mut paths = Vec::with_capacity(count as usize);
                for i in 0..count {
                    let len = DragQueryFileW(hdrop, i, null_mut(), 0);
                    let mut buf = vec![0u16; (len + 1) as usize];
                    DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
                    buf.pop();
                    paths.push(String::from_utf16_lossy(&buf));
                }
                DragFinish(hdrop);
                s.add_shelf_items(&paths, hwnd);
                return 0;
            }
            0x8004 => {
                if s.dragging_out || s.fullscreen_mode != FullscreenMode::None {
                    return 0;
                }
                s.expanded = true;
                s.active_tab = TAB_SHELF;
                s.ole_drag_target = None;
                s.layout(hwnd);
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x8005 => {
                if s.dragging_out {
                    return 0;
                }
                s.expanded = false;
                s.hover = -1;
                s.pressed = -1;
                s.shelf_hover = -1;
                s.shelf_remove_hover = -1;
                s.tab_hover = -1;
                s.add_button_hover = false;
                s.breadcrumb_hover = false;
                s.drag_source = None;
                s.drag_target = None;
                s.is_dragging = false;
                s.ole_drag_target = None;
                s.layout(hwnd);
                if s.fullscreen_mode != FullscreenMode::Exclusive {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x8006 => {
                if s.dragging_out {
                    return 0;
                }
                let paths = &*(w as *const Vec<String>);
                s.add_shelf_items(paths, hwnd);
                if s.fullscreen_mode == FullscreenMode::None {
                    s.expanded = true;
                }
                s.active_tab = TAB_SHELF;
                s.ole_drag_target = None;
                s.layout(hwnd);
                if s.fullscreen_mode != FullscreenMode::Exclusive {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x8008 => {
                diagnostics::info("shelf", "Browser image drop received");
                if s.dragging_out {
                    return 0;
                }
                let url = &*(w as *const Option<String>);
                s.web_drop_status.clear();
                if s.web_drop_rx.is_some() {
                    diagnostics::log(
                        "WARN",
                        "shelf",
                        "Browser image drop rejected: another download is active",
                    );
                    s.shelf_alert = Some("An image is already downloading. Please wait.".into());
                } else if let Some(url) = url {
                    s.web_drop_rx = Some(web_drop::start(url.clone()));
                } else {
                    diagnostics::log("WARN","shelf","Browser image drop rejected: no supported HTTPS image source; format details recorded during extraction");
                    s.shelf_alert=Some("This content is not supported. Wisp could not find a direct HTTPS image source. Browser-local or login-protected images may not be accessible.".into());
                }
                if s.fullscreen_mode == FullscreenMode::None {
                    s.expanded = true;
                }
                s.active_tab = TAB_SHELF;
                s.ole_drag_target = None;
                s.layout(hwnd);
                if s.fullscreen_mode != FullscreenMode::Exclusive {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x8007 => {
                if s.dragging_out || s.fullscreen_mode != FullscreenMode::None {
                    return 0;
                }
                let screen_x = w as i32;
                let screen_y = l as i32;
                let mut r = Rect::default();
                GetWindowRect(hwnd, &mut r);
                let x = (screen_x - r.left) as f64 / s.scale;
                let y = (screen_y - r.top) as f64 / s.scale;
                s.update_ole_drag_hover(x, y);
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x215 => {
                // WM_CAPTURECHANGED
                if let Some(drag) = s.quick_drag.take() {
                    if drag.active {
                        s.quick_settling = Some(drag.idx);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                s.quick_drag_hover = None;
                s.reset_quick_drag_scroll();
                s.end_input_drag();
            }
            0x100 if s.active_input().is_some() && w != 27 => {
                if s.dragging_input().is_some() {
                    s.end_input_drag();
                    ReleaseCapture();
                }
                let shift = GetKeyState(0x10) < 0;
                let ctrl = GetKeyState(0x11) < 0;
                let id = s.active_input().unwrap();
                let (text, editor) = s.input_mut(id);
                match w {
                    0x41 if ctrl => {
                        editor.move_to(text, 0, false);
                        editor.move_to(text, text.len(), true);
                    }
                    0x43 | 0x58 if ctrl => {
                        if todo_input::copy(hwnd, &text[editor.selection()]) && w == 0x58 {
                            editor.delete(text, false);
                        }
                    }
                    0x56 if ctrl => {
                        if let Some(value) = todo_input::paste(hwnd) {
                            editor.replace(text, &value);
                        }
                    }
                    0x23..=0x25 | 0x27 => editor.navigate(text, w, shift),
                    0x2e => editor.delete(text, false),
                    _ => {}
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x102 if s.todo_editing && s.active_tab == TAB_TODO => {
                match w as u16 {
                    8 => s.todo_editor.delete(&mut s.todo_input, true),
                    13 => s.commit_todo(),
                    c if (0xd800..=0xdfff).contains(&c) => {
                        s.todo_editor.character(&mut s.todo_input, c)
                    }
                    c if c >= 32 && c != 127 => {
                        s.todo_editor.end_interaction();
                        if let Some(ch) = char::from_u32(c as u32) {
                            s.push_input(ch);
                        }
                    }
                    _ => {}
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x102 if s.active_tab == TAB_CAL && s.cal_editing => {
                match w as u16 {
                    8 => s.input_editors[0].delete(&mut s.cal_input, true),
                    13 => s.commit_cal_schedule(),
                    c => s.input_editors[0].character(&mut s.cal_input, c),
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x102 if s.active_tab == TAB_QUICK && s.quick_editing => {
                let c = w as u16;
                match c {
                    8 => {
                        s.input_editors[1].delete(&mut s.quick_input, true);
                    }
                    13 => {
                        let filtered = tasks::filter_quick_items(&s.quick_items, &s.quick_input);
                        if !filtered.is_empty() {
                            let cmd = filtered[0].command.clone();
                            launch_app(&cmd);
                            s.expanded = false;
                            s.layout(hwnd);
                        } else {
                            let cmd = s.quick_input.trim().to_string();
                            if !cmd.is_empty() {
                                launch_app(&cmd);
                                s.expanded = false;
                                s.layout(hwnd);
                            }
                        }
                    }
                    c => s.input_editors[1].character(&mut s.quick_input, c),
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x102 if s.active_tab == TAB_QUICK && s.quick_add_mode => {
                let c = w as u16;
                match c {
                    8 => {
                        let id = 3 + s.quick_add_field;
                        let (text, editor) = s.input_mut(id);
                        editor.delete(text, true);
                    }
                    9 => {
                        s.end_input_drag();
                        s.quick_add_field = (s.quick_add_field + 1) % 2;
                    }
                    13 => {
                        if s.quick_add_field == 0 && !s.quick_name_input.is_empty() {
                            s.quick_add_field = 1;
                        } else {
                            s.commit_quick_item();
                        }
                    }
                    c => {
                        let id = 3 + s.quick_add_field;
                        let (text, editor) = s.input_mut(id);
                        editor.character(text, c);
                    }
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x0008 => {
                if s.modal_dialog_open {
                    return 0;
                }
                if s.dragging_input().is_some() {
                    ReleaseCapture();
                }
                s.todo_editor.end_interaction();
                s.end_input_drag();
                // Focus moved to another app: stop typing, and close if the cursor is elsewhere.
                if s.todo_editing || s.cal_editing || s.quick_editing || s.quick_add_mode {
                    s.todo_editing = false;
                    s.cal_editing = false;
                    s.quick_editing = false;
                    s.quick_add_mode = false;
                    let mut r = Rect::default();
                    GetWindowRect(hwnd, &mut r);
                    let mut c = Point::default();
                    GetCursorPos(&mut c);
                    if !s.smoke
                        && !(c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom)
                    {
                        s.expanded = false;
                        s.layout(hwnd);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0x100 if w == 27 => {
                if s.dragging_input().is_some() {
                    ReleaseCapture();
                }
                s.end_input_drag();
                if s.active_tab == TAB_QUICK {
                    if let Some(drag) = s.quick_drag.take() {
                        ReleaseCapture();
                        s.quick_drag_hover = None;
                        s.reset_quick_drag_scroll();
                        if drag.active {
                            s.quick_settling = Some(drag.idx);
                        }
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                    if s.quick_add_mode {
                        s.quick_add_mode = false;
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                    if s.quick_editing {
                        s.quick_editing = false;
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                }
                if s.todo_editing {
                    if s.todo_editor.dragging {
                        ReleaseCapture();
                    }
                    s.todo_editor.end_interaction();
                    s.todo_editing = false;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if s.cal_editing {
                    s.close_composer();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if s.active_folder.is_some() {
                    s.active_folder = None;
                    s.shelf_scroll = 0.;
                    s.shelf_hover = -1;
                    s.shelf_remove_hover = -1;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                s.expanded = false;
                s.hover = -1;
                s.pressed = -1;
                s.shelf_hover = -1;
                s.shelf_remove_hover = -1;
                s.tab_hover = -1;
                s.add_button_hover = false;
                s.breadcrumb_hover = false;
                s.drag_source = None;
                s.drag_target = None;
                s.is_dragging = false;
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x1a => {
                s.reduced_motion = s.settings.follow_windows_animations && reduced_motion();
                if let Some(tray) = &mut s.tray {
                    tray.refresh_theme();
                }
                if s.settings_win.is_open() {
                    settings_win::SettingsWindow::paint(s);
                }
                return 0;
            }
            tray::CALLBACK => {
                if s.modal_dialog_open {
                    return 0;
                }
                let chosen = match &s.tray {
                    Some(tray) => {
                        s.menu_active = true;
                        let chosen = tray.handle(l);
                        s.menu_active = false;
                        chosen
                    }
                    None => 0,
                };
                match chosen {
                    tray::item::QUIT => {
                        DestroyWindow(hwnd);
                    }
                    tray::item::SETTINGS => {
                        settings_win::SettingsWindow::open(s);
                    }
                    _ => {}
                }
                return 0;
            }
            0x0010 => {
                if s.modal_dialog_open {
                    return 0;
                }
            }
            m if s.tray.as_ref().is_some_and(|t| t.is_taskbar_created(m)) => {
                if let Some(tray) = &s.tray {
                    tray.add();
                }
                if s.fullscreen_mode == FullscreenMode::None {
                    restore_topmost(hwnd, s.settings_win.hwnd());
                }
                return 0;
            }
            0x7e | 0x2e0 => {
                s.fullscreen_checked = None;
                s.update_fullscreen(hwnd, std::time::Instant::now());
                s.layout(hwnd);
                return 0;
            }
            2 => {
                s.suspend_minimal_hotkey(hwnd);
                if !s.smoke && s.shelf_dirty && s.shelf_load_rx.is_none() {
                    s.shelf_dirty = false;
                    let data = serialize_shelf(&s.shelf_items);
                    if data != s.shelf_saved {
                        tasks::write_data_async("shelf.txt", data.clone());
                        s.shelf_saved = data;
                    }
                }
                s.settings_win.destroy();
                s.tray = None;
                RevokeDragDrop(hwnd);
                OleUninitialize();
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, w, l)
}
