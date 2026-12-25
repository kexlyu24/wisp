//! Settings, backdrop/custom background dispatch, notifications, file shelf actions, and window layout.

use crate::*;

pub(crate) const HOTKEY_ID_MINIMAL: i32 = 1;

/// Whether turning manual Minimal mode OFF should provisionally seed `covered = true`
/// while Auto minimal mode runs an immediate background cover check, preventing a bounce-open
/// flash and ensuring the 3 interior sliver rects are sampled.
pub(crate) fn should_seed_auto_cover_handoff(
    auto_minimal: bool,
    fullscreen_none: bool,
    check_allowed: bool,
    mini_t: f64,
    has_cover_worker: bool,
) -> bool {
    auto_minimal && fullscreen_none && check_allowed && mini_t > 0.5 && has_cover_worker
}

/// Pure resolution of attempting to replace the Minimal mode hotkey (`prev` -> `next`).
pub(crate) fn apply_hotkey_update_result(
    prev: Option<settings::Hotkey>,
    next: Option<settings::Hotkey>,
    register_ok: bool,
) -> (Option<settings::Hotkey>, bool) {
    match next {
        None => (None, true),
        Some(hk) if register_ok => (Some(hk), true),
        Some(_) => (prev, false),
    }
}

impl State {
    /// Whether the switch for `item` (a `tray::item` id) is on.
    pub(crate) fn setting_on(&self, item: usize) -> bool {
        use tray::item::*;
        match item {
            OPEN_ON_HOVER => self.settings.open_on_hover,
            MINIMAL_MANUAL => self.settings.minimal_mode,
            MINIMAL => self.settings.minimal_when_covering,
            COLLAPSED_LYRICS => self.settings.collapsed_lyrics,
            NOTIFICATIONS => self.settings.notifications,
            CLOCK_24H => self.settings.clock_24h,
            FOLLOW_ANIMATIONS => self.settings.follow_windows_animations,
            AUTOSTART => self.autostart,
            _ => false,
        }
    }
    /// Puts the switches at their values without animating (at start-up).
    pub(crate) fn snap_switches(&mut self) {
        for (k, &(_, item)) in SETTING_ROWS.iter().enumerate() {
            self.switch_t[k] = if self.setting_on(item) { 1. } else { 0. };
        }
    }
    /// Flips a switch, then applies and saves.
    pub(crate) unsafe fn change_setting(&mut self, hwnd: Hwnd, item: usize) {
        use tray::item::*;
        match item {
            AUTOSTART => {
                settings::set_start_with_windows(!self.autostart);
                self.autostart = settings::starts_with_windows();
            }
            NOTIFICATIONS => self.settings.notifications = !self.settings.notifications,
            OPEN_ON_HOVER => self.settings.open_on_hover = !self.settings.open_on_hover,
            COLLAPSED_LYRICS => self.settings.collapsed_lyrics = !self.settings.collapsed_lyrics,
            CLOCK_24H => self.settings.clock_24h = !self.settings.clock_24h,
            FOLLOW_ANIMATIONS => {
                self.settings.follow_windows_animations = !self.settings.follow_windows_animations
            }
            MINIMAL_MANUAL => {
                self.settings.minimal_mode = !self.settings.minimal_mode;
                self.cover_pending = false;
                self.cover_count = 0;
                self.cover_in_flight = false;
                self.cover_gen = self.cover_gen.wrapping_add(1);
                if self.settings.minimal_mode {
                    self.covered = false;
                    self.cover_immediate = false;
                } else if self.settings.minimal_when_covering {
                    self.cover_checked = None;
                    self.cover_immediate = true;
                    if should_seed_auto_cover_handoff(
                        self.settings.minimal_when_covering,
                        self.fullscreen_mode == FullscreenMode::None,
                        cover_check_allowed(self.expanded, self.progress, self.notice.is_some()),
                        self.mini_t,
                        self.cover_worker.is_some(),
                    ) {
                        self.covered = true;
                        self.cover_w = self.col_base_w();
                    }
                }
                self.wake_motion();
            }
            MINIMAL => {
                self.settings.minimal_when_covering = !self.settings.minimal_when_covering;
                self.cover_pending = false;
                self.cover_count = 0;
                self.cover_in_flight = false;
                self.cover_gen = self.cover_gen.wrapping_add(1);
                if self.settings.minimal_when_covering {
                    self.cover_checked = None;
                    self.cover_immediate = true;
                } else {
                    self.covered = false;
                    self.cover_immediate = false;
                }
                self.wake_motion();
            }
            _ => return,
        }
        self.apply_settings();
        if !self.smoke && !cfg!(test) {
            self.settings.save();
        }
        if !self.settings.notifications {
            self.notify_stop = None;
            self.notify_rx = None;
            self.notify_history_rx = None;
            self.notices.clear();
            self.notice_until = None;
            self.notif_history.clear();
        } else if !self.smoke && !cfg!(test) && self.notify_rx.is_none() {
            let (rx, stop) = notify::start(None);
            self.notify_rx = Some(rx);
            self.notify_stop = Some(stop);
        }
        if !hwnd.is_null() {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }

    /// Unregisters the Minimal mode global hotkey if currently registered.
    pub(crate) unsafe fn suspend_minimal_hotkey(&mut self, hwnd: Hwnd) {
        if self.minimal_hotkey_registered.take().is_some() && !hwnd.is_null() {
            UnregisterHotKey(hwnd, HOTKEY_ID_MINIMAL);
        }
    }

    /// Synchronizes OS global hotkey registration with `self.settings.minimal_hotkey`.
    /// No-op in smoke mode or without an HWND.
    pub(crate) unsafe fn sync_minimal_hotkey(&mut self, hwnd: Hwnd) -> bool {
        if self.smoke || hwnd.is_null() {
            return true;
        }
        self.suspend_minimal_hotkey(hwnd);
        let Some(hk) = self.settings.minimal_hotkey else {
            self.minimal_hotkey_conflict = false;
            return true;
        };
        let ok = RegisterHotKey(
            hwnd,
            HOTKEY_ID_MINIMAL,
            hk.mods | settings::MOD_NOREPEAT,
            hk.vk,
        ) != 0;
        if ok {
            self.minimal_hotkey_registered = Some(hk);
            self.minimal_hotkey_conflict = false;
            true
        } else {
            self.minimal_hotkey_conflict = true;
            diagnostics::info(
                "hotkey",
                "Minimal mode global hotkey could not be registered (already in use)",
            );
            false
        }
    }

    /// Attempts to change and persist the Minimal mode global hotkey. On OS conflict, keeps and
    /// restores the previously configured hotkey.
    pub(crate) unsafe fn try_set_minimal_hotkey(
        &mut self,
        hwnd: Hwnd,
        next: Option<settings::Hotkey>,
    ) -> bool {
        if self.smoke || hwnd.is_null() {
            self.settings.minimal_hotkey = next;
            self.minimal_hotkey_conflict = false;
            if !self.smoke && !cfg!(test) {
                self.settings.save();
            }
            return true;
        }
        let prev = self.settings.minimal_hotkey;
        self.suspend_minimal_hotkey(hwnd);
        let register_ok = match next {
            None => true,
            Some(hk) => {
                RegisterHotKey(
                    hwnd,
                    HOTKEY_ID_MINIMAL,
                    hk.mods | settings::MOD_NOREPEAT,
                    hk.vk,
                ) != 0
            }
        };
        let (final_hk, accepted) = apply_hotkey_update_result(prev, next, register_ok);
        if accepted {
            self.settings.minimal_hotkey = final_hk;
            self.minimal_hotkey_registered = final_hk;
            self.minimal_hotkey_conflict = false;
            if !self.smoke && !cfg!(test) {
                self.settings.save();
            }
            true
        } else {
            self.settings.minimal_hotkey = prev;
            self.sync_minimal_hotkey(hwnd);
            false
        }
    }

    /// Handles a `WM_HOTKEY` trigger for manual Minimal mode.
    pub(crate) unsafe fn handle_minimal_hotkey(&mut self, hwnd: Hwnd) -> bool {
        if self.smoke
            || self.menu_active
            || self.modal_dialog_open
            || self.settings_win.is_recording_hotkey()
        {
            return false;
        }
        self.change_setting(hwnd, tray::item::MINIMAL_MANUAL);
        if self.settings_win.is_open() {
            self.settings_win.request_paint();
        }
        true
    }
    pub(crate) fn has_custom_image(&self) -> bool {
        self.bg_custom_exists || self.bg_custom_pixels.is_some()
    }
    pub(crate) unsafe fn apply_imported_custom_bg(&mut self, file_path: &str, main_hwnd: Hwnd) {
        let h = (DIB_H * self.scale).ceil() as usize;
        if let Some(worker) = &self.bg_custom_worker {
            self.bg_custom_gen = self.bg_custom_gen.wrapping_add(1);
            let _ = worker.tx.send(CustomBgJob {
                path: file_path.to_string(),
                copy_to: tasks::data_path("background.png"),
                target_w: self.stride,
                target_h: h,
                blur: self.settings.bg_blur,
                pos: self.settings.bg_pos,
                generation: self.bg_custom_gen,
                set_style_image: true,
            });
            return;
        }
        if let Some((w, h, base)) = prepare_custom_bg_base(
            file_path,
            self.stride,
            h,
            self.settings.bg_blur,
            self.settings.bg_pos,
        ) {
            if let Some(dest) = tasks::data_path("background.png") {
                let _ = std::fs::copy(file_path, dest);
            }
            let dimmed = dim_custom_bg(&base, self.settings.bg_opacity);
            self.bg_custom_exists = true;
            self.bg_custom_base = Some((w, h, base));
            self.bg_custom_pixels = Some((w, h, dimmed));
            self.settings.bg_style = 4;
            self.apply_settings();
            if !self.smoke {
                self.settings.save();
            }
            if !main_hwnd.is_null() {
                InvalidateRect(main_hwnd, std::ptr::null(), 0);
            }
        }
    }
    pub(crate) unsafe fn poll_custom_bg(&mut self, hwnd: Hwnd) -> bool {
        let mut latest = None;
        if let Some(worker) = &self.bg_custom_worker {
            while let Ok(res) = worker.rx.try_recv() {
                if res.generation == self.bg_custom_gen {
                    latest = Some(res);
                }
            }
        }
        let Some(res) = latest else {
            return false;
        };
        let Some((w, h, base)) = res.base else {
            return false;
        };
        if !res.set_style_image && self.settings.bg_style != 4 {
            return false;
        }
        let dimmed = dim_custom_bg(&base, self.settings.bg_opacity);
        self.bg_custom_base = Some((w, h, base));
        self.bg_custom_pixels = Some((w, h, dimmed));
        if res.set_style_image {
            self.bg_custom_exists = true;
            self.settings.bg_style = 4;
            self.apply_settings();
            if !self.smoke {
                self.settings.save();
            }
        }
        if self.fullscreen_mode != FullscreenMode::Exclusive && !hwnd.is_null() {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        true
    }
    pub(crate) fn clamp_notif_scroll(&mut self) {
        self.notif_scroll = self
            .notif_scroll
            .min(self.notif_history.len().saturating_sub(NOTIF_ROWS));
    }
    /// Notification Center targets: 6000+i open app card, 7000+i dismiss card, -1 none.
    pub(crate) fn notif_hit(&self, x: f64, y: f64) -> i32 {
        if self.notif_history.is_empty() {
            return -1;
        }
        let n = self.notif_history.len();
        for k in 0..NOTIF_ROWS {
            let i = self.notif_scroll + k;
            if i >= n {
                break;
            }
            let card_y = NOTIF_Y0 + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);
            if !(card_y..card_y + NOTIF_CARD_H).contains(&y) {
                continue;
            }
            if !(20. ..420.).contains(&x) {
                continue;
            }
            let (cx, cy) = (402., card_y + 16.);
            if (x - cx).hypot(y - cy) <= 12. {
                return 7000 + i as i32;
            }
            return 6000 + i as i32;
        }
        -1
    }
    pub(crate) unsafe fn notif_click(&mut self, hwnd: Hwnd, hit: i32) {
        if (7000..8000).contains(&hit) {
            let i = (hit - 7000) as usize;
            if i < self.notif_history.len() {
                let notice = self.notif_history.remove(i);
                self.clamp_notif_scroll();
                self.hover = -1;
                self.notif_anim.reset_interaction();
                let k = i.saturating_sub(self.notif_scroll);
                let y = NOTIF_Y0 + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);
                self.dismissing_notifs.push(DismissingNotice {
                    notice,
                    y,
                    progress: 0.0,
                    velocity: 0.0,
                });
                self.notif_shift_y = NOTIF_CARD_H + NOTIF_CARD_GAP;
                self.notif_shift_v = 0.0;
                self.notif_shift_idx = i;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        } else if (6000..7000).contains(&hit) {
            let i = (hit - 6000) as usize;
            if i < self.notif_history.len() {
                let notice = self.notif_history.remove(i);
                self.clamp_notif_scroll();
                self.hover = -1;
                self.notif_anim.reset_interaction();
                let k = i.saturating_sub(self.notif_scroll);
                let y = NOTIF_Y0 + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);
                let aumid = notice.aumid.clone();
                self.dismissing_notifs.push(DismissingNotice {
                    notice,
                    y,
                    progress: 0.0,
                    velocity: 0.0,
                });
                self.notif_shift_y = NOTIF_CARD_H + NOTIF_CARD_GAP;
                self.notif_shift_v = 0.0;
                self.notif_shift_idx = i;
                if !aumid.is_empty() {
                    let target = format!("shell:AppsFolder\\{}", aumid);
                    ShellExecuteW(
                        hwnd,
                        wide("open").as_ptr(),
                        wide("explorer.exe").as_ptr(),
                        wide(&target).as_ptr(),
                        std::ptr::null(),
                        1,
                    );
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
    }
    pub(crate) unsafe fn reset_custom_bg(&mut self, hwnd: Hwnd) {
        if let Some(dest) = tasks::data_path("background.png") {
            let _ = std::fs::remove_file(dest);
        }
        self.bg_custom_exists = false;
        self.bg_custom_base = None;
        self.bg_custom_pixels = None;
        self.bg_custom_gen = self.bg_custom_gen.wrapping_add(1);
        if self.settings.bg_style == 4 {
            // Back to the default look, pure black.
            self.settings.bg_style = 3;
        }
        self.apply_settings();
        if !self.smoke {
            self.settings.save();
        }
        if !hwnd.is_null() {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }
    /// Frosted glass: while the panel shows with a blurred translucent style (`blur > 0`, `opacity < 100`),
    /// captures what is behind the notch via the Windows Magnification API (`MagSetWindowFilterList`
    /// excluding Wisp's own `hwnd`, preventing self-capture ghosting while keeping screenshots working),
    /// adapts refresh rate (~30 FPS while pixels behind the notch are changing, relaxing to 4 Hz once
    /// static for 600 ms), pauses captures during resize springs so expand/collapse never stalls, and
    /// reuses the last shot on Blur/Opacity/Style/Aura tweaks. When `blur == 0` (or capture is
    /// unavailable), `paint()` uses native premultiplied per-pixel alpha instead.
    pub(crate) unsafe fn update_backdrop(
        &mut self,
        hwnd: Hwnd,
        resizing: bool,
        in_motion: bool,
        active: bool,
    ) {
        let style = self.settings.bg_style;
        let wanted = !hwnd.is_null()
            && self.fullscreen_mode == FullscreenMode::None
            && bg_theme_reveal(style, self.progress, self.notice_t, self.mini_t) > 0.001
            && needs_backdrop_capture(
                self.smoke,
                style,
                self.settings.bg_opacity,
                self.settings.bg_blur,
            );
        use std::sync::atomic::Ordering;
        if !wanted {
            if self.backdrop_has_frame
                || self.backdrop_capture_h != 0
                || self.backdrop_at.is_some()
                || self.backdrop_active_until.is_some()
                || self.backdrop_params_dirty
            {
                if let Ok(mut b) = self.backdrop.lock() {
                    *b = None;
                }
                self.backdrop_ready.store(false, Ordering::Release);
                self.backdrop_has_frame = false;
                self.backdrop_capture_h = 0;
                self.backdrop_params_dirty = false;
                self.backdrop_at = None;
                self.backdrop_active_until = None;
            }
            return;
        }
        let Some(worker) = &self.backdrop_worker else {
            return;
        };
        let is_liquid_glass = style == settings::BG_STYLE_LIQUID_GLASS;
        let blur = settings::effective_bg_blur(style, self.settings.bg_blur);
        // Glass looks equally thick at every scaling, and always diffuses enough to read text on it.
        let blur = if is_liquid_glass {
            ((blur as f64 * 0.8 + 3.2) * self.scale).round() as u32
        } else {
            blur
        };
        let desired_h = backdrop_capture_height(self.progress, self.scale);
        // Only what is right behind a settled pill or panel can show through Liquid Glass. Anything
        // that moves elsewhere waits until the window grows over it.
        let seen = if is_liquid_glass && !resizing {
            BackdropView::behind(
                self.px(self.island_geometry().total_w).max(0) as usize,
                self.px(self.panel_h_now()).max(0) as usize,
                liquid_glass_reach(blur),
                self.stride,
                desired_h,
            )
        } else {
            BackdropView {
                x0: 0,
                x1: self.stride,
                y1: desired_h,
            }
        };
        let need_grow = desired_h > self.backdrop_capture_h;
        let now = std::time::Instant::now();
        let elapsed_ms = self
            .backdrop_at
            .map(|t| now.saturating_duration_since(t).as_millis() as u64);
        let action = if need_grow {
            Some(true)
        } else {
            backdrop_capture_action(
                self.backdrop_has_frame,
                self.backdrop_params_dirty,
                resizing,
                in_motion,
                active,
                elapsed_ms,
            )
        };
        // A growing window is caught up from the last capture, even while captures are paused.
        let uncovered = self.backdrop_has_frame && !self.backdrop_seen.contains(seen);
        let Some(capture_screen) = action.or(uncovered.then_some(false)) else {
            return;
        };
        if self.backdrop_busy.swap(true, Ordering::AcqRel) {
            return;
        }
        let force_output = !self.backdrop_has_frame || need_grow;
        let wake_on_ready = !active || self.backdrop_params_dirty || force_output;
        if capture_screen {
            self.backdrop_at = Some(now);
        }
        self.backdrop_params_dirty = false;
        let w = self.stride;
        let h = desired_h;
        self.backdrop_capture_h = h;
        self.backdrop_seen = seen;
        let x0 = (GetSystemMetrics(0) - w as i32) / 2;
        let y0 = self.px(self.top_y_now());
        let tint = self
            .renderer
            .as_ref()
            .and_then(|r| r.tint())
            .unwrap_or(rgb(210, 210, 215));
        let color = style_rgb(style, tint);
        let opacity = self.settings.bg_opacity.clamp(50, 100);
        let alpha = opacity * 255 / 100;
        if worker
            .tx
            .send(BackdropJob {
                exclude_hwnd: hwnd as usize,
                x0,
                y0,
                w,
                h,
                blur,
                color,
                alpha,
                opacity,
                liquid_glass: is_liquid_glass,
                seen,
                capture_screen,
                force_output,
                wake_on_ready,
            })
            .is_err()
        {
            self.backdrop_busy.store(false, Ordering::Release);
        }
    }
    pub(crate) fn unload_custom_bg_cache(&mut self) {
        if self.bg_custom_exists {
            self.bg_custom_base = None;
            self.bg_custom_pixels = None;
            self.bg_custom_gen = self.bg_custom_gen.wrapping_add(1);
        }
    }
    pub(crate) fn redim_custom_bg(&mut self) {
        if let Some((w, h, base)) = &self.bg_custom_base {
            let dimmed = dim_custom_bg(base, self.settings.bg_opacity);
            self.bg_custom_pixels = Some((*w, *h, dimmed));
        } else if self.bg_custom_exists && self.settings.bg_style == 4 {
            self.reload_custom_bg();
        }
    }
    pub(crate) fn reload_custom_bg(&mut self) {
        let Some(dest) = tasks::data_path("background.png") else {
            return;
        };
        if !dest.exists() {
            return;
        }
        let Some(path_str) = dest.to_str() else {
            return;
        };
        let h = (DIB_H * self.scale).ceil() as usize;
        if let Some(worker) = &self.bg_custom_worker {
            self.bg_custom_gen = self.bg_custom_gen.wrapping_add(1);
            let _ = worker.tx.send(CustomBgJob {
                path: path_str.to_string(),
                copy_to: None,
                target_w: self.stride,
                target_h: h,
                blur: self.settings.bg_blur,
                pos: self.settings.bg_pos,
                generation: self.bg_custom_gen,
                set_style_image: false,
            });
            return;
        }
        if let Some((w, h, base)) = prepare_custom_bg_base(
            path_str,
            self.stride,
            h,
            self.settings.bg_blur,
            self.settings.bg_pos,
        ) {
            let dimmed = dim_custom_bg(&base, self.settings.bg_opacity);
            self.bg_custom_base = Some((w, h, base));
            self.bg_custom_pixels = Some((w, h, dimmed));
        }
    }
    /// Settings that take effect outside the drawing code: motion and backdrop parameters.
    pub(crate) fn apply_settings(&mut self) {
        self.backdrop_params_dirty = true;
        self.reduced_motion =
            self.settings.follow_windows_animations && unsafe { reduced_motion() };
        self.pomo.set_minutes(self.settings.pomo_minutes);
    }
    /// Opens the app that sent the notification on screen, then dismisses it.
    pub(crate) unsafe fn open_notice(&mut self, hwnd: Hwnd) {
        if let Some(notice) = &self.notice {
            if !notice.aumid.is_empty() {
                let target = format!("shell:AppsFolder\\{}", notice.aumid);
                ShellExecuteW(
                    hwnd,
                    wide("open").as_ptr(),
                    wide("explorer.exe").as_ptr(),
                    wide(&target).as_ptr(),
                    std::ptr::null(),
                    1,
                );
            }
        }
        self.notice_until = None;
        self.notice_hover = false;
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
    /// Files carried by the card at `idx` in the current view (a group carries all its files).
    pub(crate) fn drag_paths(&self, idx: usize) -> Vec<String> {
        match self.current_items().get(idx) {
            Some(item) if item.is_group() => item.children.iter().map(|c| c.path.clone()).collect(),
            Some(item) => vec![item.path.clone()],
            None => Vec::new(),
        }
    }
    pub(crate) fn total_items(&self) -> usize {
        self.shelf_items
            .iter()
            .map(|item| {
                if item.is_group() {
                    item.children.len()
                } else {
                    1
                }
            })
            .sum()
    }
    pub(crate) fn current_items(&self) -> &[ShelfItem] {
        if let Some(idx) = self.active_folder {
            if idx < self.shelf_items.len() && self.shelf_items[idx].is_group() {
                return &self.shelf_items[idx].children;
            }
        }
        &self.shelf_items
    }
    pub(crate) fn find_card_at_client_pos(&self, x: f64, y: f64) -> Option<usize> {
        if self.shelf_items.is_empty() || self.active_tab != TAB_SHELF {
            return None;
        }
        if y < CARD_Y || y > CARD_Y + CARD_H {
            return None;
        }
        let count = self.shelf_items.len();
        let card_w = CARD_W;
        let card_spacing = CARD_GAP;
        let total_w = count as f64 * card_w + (count.saturating_sub(1)) as f64 * card_spacing;
        let start_x = if count <= 4 {
            (EXP_W - total_w) / 2.
        } else {
            24. - self.shelf_scroll
        };
        for idx in 0..count {
            let card_x = start_x + idx as f64 * (card_w + card_spacing);
            if x >= card_x && x <= card_x + card_w {
                return Some(idx);
            }
        }
        None
    }
    pub(crate) fn update_ole_drag_hover(&mut self, x: f64, y: f64) {
        if self.active_folder.is_none() {
            self.ole_drag_target = self.find_card_at_client_pos(x, y);
        } else {
            self.ole_drag_target = None;
        }
    }
    pub(crate) fn merge_items(&mut self, source_idx: usize, target_idx: usize) {
        if source_idx == target_idx
            || source_idx >= self.shelf_items.len()
            || target_idx >= self.shelf_items.len()
        {
            return;
        }
        let source_item = self.shelf_items.remove(source_idx);
        let adj_target = if source_idx < target_idx {
            target_idx - 1
        } else {
            target_idx
        };
        if self.shelf_items[adj_target].is_group() {
            if source_item.is_group() {
                self.shelf_items[adj_target]
                    .children
                    .extend(source_item.children);
            } else {
                self.shelf_items[adj_target].children.push(source_item);
            }
            let count = self.shelf_items[adj_target].children.len();
            self.shelf_items[adj_target].size_str = format!("{} items", count);
        } else {
            let target_item = self.shelf_items.remove(adj_target);
            let folder = if source_item.is_group() {
                let mut f = source_item;
                f.children.insert(0, target_item);
                let count = f.children.len();
                f.size_str = format!("{} items", count);
                f
            } else {
                create_folder_item(vec![target_item, source_item])
            };
            self.shelf_items.insert(adj_target, folder);
        }
        if self.shelf_items.len() <= 4 {
            self.shelf_scroll = 0.;
        }
        self.shelf_dirty = true;
        self.shelf_hover = -1;
        self.shelf_remove_hover = -1;
        self.shelf_anim.card_hover.reset();
        self.shelf_anim.rem_hover_t = 0.;
        self.shelf_anim.rem_hover_v = 0.;
    }
    pub(crate) fn remove_folder_child(&mut self, folder_idx: usize, child_idx: usize) {
        if folder_idx >= self.shelf_items.len() || !self.shelf_items[folder_idx].is_group() {
            return;
        }
        if child_idx >= self.shelf_items[folder_idx].children.len() {
            return;
        }
        self.shelf_items[folder_idx].children.remove(child_idx);
        let remaining = self.shelf_items[folder_idx].children.len();
        if remaining == 0 {
            self.shelf_items.remove(folder_idx);
            self.active_folder = None;
            self.shelf_scroll = 0.;
        } else if remaining == 1 {
            let single = self.shelf_items[folder_idx].children.pop().unwrap();
            self.shelf_items[folder_idx] = single;
            self.active_folder = None;
            self.shelf_scroll = 0.;
        } else {
            self.shelf_items[folder_idx].size_str = format!("{} items", remaining);
        }
        self.shelf_dirty = true;
        self.shelf_hover = -1;
        self.shelf_remove_hover = -1;
        self.shelf_anim.card_hover.reset();
        self.shelf_anim.rem_hover_t = 0.;
        self.shelf_anim.rem_hover_v = 0.;
    }
    pub(crate) fn add_shelf_items(&mut self, paths: &[String], hwnd: Hwnd) {
        diagnostics::info(
            "shelf",
            &format!("Add shelf items requested; count={}", paths.len()),
        );
        let mut added = false;
        if let Some(folder_idx) = self.active_folder {
            if folder_idx < self.shelf_items.len() && self.shelf_items[folder_idx].is_group() {
                for path in paths {
                    let trimmed = path.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if !self.shelf_items[folder_idx]
                        .children
                        .iter()
                        .any(|item| item.path.eq_ignore_ascii_case(trimmed))
                    {
                        self.shelf_items[folder_idx]
                            .children
                            .push(create_shelf_item(trimmed));
                        added = true;
                    }
                }
                let count = self.shelf_items[folder_idx].children.len();
                self.shelf_items[folder_idx].size_str = format!("{} items", count);
            }
        } else {
            let mut pt = Point::default();
            unsafe {
                GetCursorPos(&mut pt);
            }
            let mut r = Rect::default();
            unsafe {
                GetWindowRect(hwnd, &mut r);
            }
            let x = (pt.x - r.left) as f64 / self.scale;
            let y = (pt.y - r.top) as f64 / self.scale;
            let target_card = self.find_card_at_client_pos(x, y);

            if let Some(target_idx) = target_card {
                for path in paths {
                    let trimmed = path.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let new_item = create_shelf_item(trimmed);
                    if self.shelf_items[target_idx].is_group() {
                        if !self.shelf_items[target_idx]
                            .children
                            .iter()
                            .any(|item| item.path.eq_ignore_ascii_case(trimmed))
                        {
                            self.shelf_items[target_idx].children.push(new_item);
                            added = true;
                        }
                        let count = self.shelf_items[target_idx].children.len();
                        self.shelf_items[target_idx].size_str = format!("{} items", count);
                    } else {
                        let target_file = self.shelf_items.remove(target_idx);
                        let folder = create_folder_item(vec![target_file, new_item]);
                        self.shelf_items.insert(target_idx, folder);
                        added = true;
                    }
                }
            } else {
                for path in paths {
                    let trimmed = path.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if !self
                        .shelf_items
                        .iter()
                        .any(|item| item.path.eq_ignore_ascii_case(trimmed))
                    {
                        self.shelf_items.push(create_shelf_item(trimmed));
                        added = true;
                    }
                }
            }
        }
        self.ole_drag_target = None;
        if added {
            self.shelf_dirty = true;
        }
        if added || !paths.is_empty() {
            self.active_tab = TAB_SHELF;
            if !self.expanded && self.fullscreen_mode == FullscreenMode::None {
                self.expanded = true;
                unsafe {
                    self.layout(hwnd);
                }
            }
            if self.fullscreen_mode != FullscreenMode::Exclusive {
                unsafe {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
        }
    }
    pub(crate) fn wake_motion(&self) {
        self.pace
            .store(PACE_MOTION, std::sync::atomic::Ordering::Relaxed);
        self.wake.signal();
    }
    pub(crate) unsafe fn layout(&self, hwnd: Hwnd) {
        if self.fullscreen_mode == FullscreenMode::Exclusive {
            return;
        }
        let w = self.px(self.panel_w_now());
        let h = self.px(self.panel_h_now());
        let (after, flags) = layout_zorder(
            self.fullscreen_mode,
            self.modal_dialog_open || self.menu_active,
        );
        SetWindowPos(
            hwnd,
            after,
            (GetSystemMetrics(0) - w) / 2,
            self.px(self.top_y_now()),
            w,
            h,
            flags,
        );
    }
}
