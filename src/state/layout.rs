//! Geometry, Island slots/bubbles, fullscreen/cover integration, and header hit/hover layout.

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum IslandClickAction {
    None,
    FocusMusic,
    FocusPomo,
    OpenTab(usize),
}
pub(crate) fn island_hover_should_expand(is_island: bool, hit: island::IslandHit) -> bool {
    !is_island || matches!(hit, island::IslandHit::MainPill)
}
pub(crate) fn island_click_action(
    hit: island::IslandHit,
    slots: island::IslandSlots,
    current_tab: usize,
) -> IslandClickAction {
    match hit {
        island::IslandHit::LeftBubble(island::BubbleKind::Notif)
        | island::IslandHit::RightBubble(island::BubbleKind::Notif) => {
            IslandClickAction::OpenTab(TAB_NOTIF)
        }
        island::IslandHit::LeftBubble(island::BubbleKind::Music)
        | island::IslandHit::RightBubble(island::BubbleKind::Music) => {
            IslandClickAction::FocusMusic
        }
        island::IslandHit::LeftBubble(island::BubbleKind::Pomo)
        | island::IslandHit::RightBubble(island::BubbleKind::Pomo) => IslandClickAction::FocusPomo,
        island::IslandHit::LeftBubble(island::BubbleKind::None)
        | island::IslandHit::RightBubble(island::BubbleKind::None)
        | island::IslandHit::Gap => IslandClickAction::None,
        island::IslandHit::MainPill => {
            if slots.center_pomo {
                IslandClickAction::OpenTab(TAB_POMO)
            } else if slots.center_music {
                IslandClickAction::OpenTab(TAB_MUSIC)
            } else {
                IslandClickAction::OpenTab(current_tab)
            }
        }
    }
}

/// Whether Auto minimal mode may dispatch or apply a background cover check.
/// Waits until any expanded panel has settled within the 2 pt outer strip gap (`progress <= 0.005`)
/// and no notification toast is active, so DWM `BitBlt` never self-captures a closing panel.
pub(crate) fn cover_check_allowed(expanded: bool, progress: f64, notice_active: bool) -> bool {
    !expanded && progress <= 0.005 && !notice_active
}

/// Computes the screen-centered collapsed footprint rectangle in physical pixels, matching
/// `island::compute_island_geometry` + `paint()`/`layout()` centering so asymmetric 1-bubble
/// Island states never put the left sample strip inside Wisp's shifted main pill.
/// Returns `(footprint, has_bubbles)`.
pub(crate) fn cover_footprint_rect(
    screen_w: i32,
    is_island: bool,
    base_w: f64,
    bubble_l_t: f64,
    bubble_r_t: f64,
    top_off: i32,
    col_h_px: i32,
    scale: f64,
) -> (Rect, bool) {
    let geom = island::compute_island_geometry(
        is_island, base_w, COL_H, bubble_l_t, bubble_r_t, 0.0, DIB_W,
    );
    let total_px = (geom.total_w * scale).round() as i32;
    let left = (screen_w - total_px) / 2;
    let footprint = Rect {
        left,
        top: top_off,
        right: left + total_px,
        bottom: top_off + col_h_px,
    };
    let has_bubbles = geom.left.is_some() || geom.right.is_some();
    (footprint, has_bubbles)
}

/// Computes the left and right cover-detection sample strips outside `footprint`, offset by any
/// safety halo (`left_extra`, `right_extra`) so DWM `BitBlt` never self-captures Wisp's own UI.
pub(crate) fn cover_strip_bounds(
    footprint: Rect,
    left_extra: i32,
    right_extra: i32,
    gap: i32,
    strip: i32,
) -> (Rect, Rect) {
    let left_edge = footprint.left - left_extra.max(0) - gap;
    let right_edge = footprint.right + right_extra.max(0) + gap;
    (
        Rect {
            left: left_edge - strip,
            top: footprint.top,
            right: left_edge,
            bottom: footprint.bottom,
        },
        Rect {
            left: right_edge,
            top: footprint.top,
            right: right_edge + strip,
            bottom: footprint.bottom,
        },
    )
}

/// Computes the horizontal footprint checked while shrunk in Auto minimal mode.
/// Retains the widest footprint only while fluctuating collapsed lyrics are active so pausing
/// music or turning lyrics off immediately releases a past wide lyric footprint.
pub(crate) fn effective_cover_width(
    prev_cover_w: f64,
    col_base_w: f64,
    lyrics_active: bool,
) -> f64 {
    if lyrics_active {
        prev_cover_w.max(col_base_w)
    } else {
        col_base_w
    }
}

/// Applies one completed background cover observation. Normally delegates to `cover_step`'s
/// anti-flicker hysteresis, except for the single observation immediately following an explicit
/// user toggle of Minimal mode ON (`immediate == true`).
pub(crate) fn apply_cover_observation(
    covered: bool,
    pending: &mut bool,
    count: &mut u8,
    immediate: &mut bool,
    since: f64,
    covers: bool,
) -> bool {
    if *immediate {
        *immediate = false;
        *pending = covers;
        *count = 0;
        return covers;
    }
    cover_step(covered, pending, count, since, covers)
}

impl State {
    pub(crate) fn px(&self, n: f64) -> i32 {
        (n * self.scale).round() as i32
    }
    pub(crate) fn screen_w(&self) -> i32 {
        self.screen.right - self.screen.left
    }
    /// Re-reads the connected monitors and puts the notch on the chosen one: after picking a display
    /// in Settings, and when Windows reports that the displays changed.
    pub(crate) unsafe fn refresh_screen(&mut self, hwnd: Hwnd) {
        self.monitors = monitor::list();
        self.screen = screen_rect(&self.monitors, self.settings.monitor);
        // Drop results still in flight for the old position.
        self.cover_gen = self.cover_gen.wrapping_add(1);
        self.cover_in_flight = false;
        self.cover_checked = None;
        self.backdrop_params_dirty = true;
        self.backdrop_at = None;
        self.fullscreen_checked = None;
        if !hwnd.is_null() {
            self.update_fullscreen(hwnd, std::time::Instant::now());
            self.layout(hwnd);
            if self.fullscreen_mode != FullscreenMode::Exclusive {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        self.settings_win.request_paint();
        self.wake_motion();
    }
    pub(crate) fn is_island(&self) -> bool {
        self.settings.notch_style == 1
    }
    pub(crate) fn top_y_now(&self) -> f64 {
        island::top_y(self.island_t, self.mini_t, self.progress, self.notice_t)
    }
    pub(crate) fn center_timer_t(&self) -> f64 {
        self.timer_t + (self.pomo_center_t - self.timer_t) * self.island_t.clamp(0., 1.)
    }
    pub(crate) unsafe fn cursor_in_island_top_bridge(&self, pt: Point) -> bool {
        let w = self.px(self.panel_w_now().max(MINI_W));
        let left = self.screen.left + (self.screen_w() - w) / 2;
        let top_y_px = self.px(self.top_y_now().max(island::ISLAND_TOP_GAP));
        let py = pt.y - self.screen.top;
        island::cursor_in_top_bridge(pt.x, py, left, left + w, top_y_px, self.px(4.))
    }
    pub(crate) fn reveal(&self) -> f64 {
        let t = ((self.progress - 0.12) / 0.88).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
    pub(crate) fn offset(&self) -> (f64, f64) {
        (0., -18. * (1. - self.reveal()))
    }
    /// Whether page content takes input. Interaction starts once the panel is essentially in place
    /// (within ~1.5 pt and nearly opaque) rather than waiting out every spring's last fraction, which
    /// left quick grabs ignored for about half a second.
    pub(crate) fn usable(&self) -> bool {
        self.expanded
            && self.progress > 0.94
            && self.tab_to == self.active_tab
            && self.tab_t > 0.92
            && (self.panel_w - page_w(self.active_tab)).abs() < 1.5
            && (self.panel_h - self.page_h(self.active_tab)).abs() < 1.5
    }
    /// Expanded height of a page: Now Playing grows while lyrics are shown.
    pub(crate) fn page_h(&self, tab: usize) -> f64 {
        if tab == TAB_MUSIC && self.lyrics_on {
            NP_LYRICS_H
        } else if tab == TAB_NOTIF {
            NOTIF_H
        } else if tab == TAB_CAL {
            CAL_H
        } else if tab == TAB_QUICK {
            QUICK_H
        } else {
            EXP_H
        }
    }
    /// True when synced (or loading) lyrics are enabled and playing, giving Lyrics top center
    /// priority in Island mode over an active Pomodoro timer.
    pub(crate) fn island_lyrics_priority(&self) -> bool {
        self.settings.collapsed_lyrics
            && self.lyrics_on
            && self.media.playing
            && matches!(
                self.lyrics,
                lyrics::Status::Synced(_) | lyrics::Status::Loading
            )
    }
    /// The collapsed notch shows the sung line while lyrics are switched on and a synced line is current.
    /// In Island mode, Lyrics takes priority over Pomodoro unless the user swaps to Pomodoro via the side bubble.
    pub(crate) fn collapsed_lyrics_active(&self) -> bool {
        self.settings.collapsed_lyrics
            && self.lyrics_on
            && self.media.playing
            && !(self.is_island() && self.island_slots().center_pomo)
            && matches!(self.lyrics, lyrics::Status::Synced(_))
            && self.lyric_target() >= 0.
    }
    /// Symmetric inset around the collapsed lyric line, widened for the timer ring/label.
    pub(crate) fn collapsed_lyric_side(&self) -> f64 {
        island::collapsed_lyric_side(
            self.is_island(),
            self.has_side_bubble(),
            self.center_timer_t() > 0.5,
        )
    }
    /// Whether a side bubble is currently occupying space beside the collapsed center pill.
    pub(crate) fn has_side_bubble(&self) -> bool {
        self.island_slots()
            .bubble_kinds()
            .any(|k| k != island::BubbleKind::None)
    }
    pub(crate) fn panel_h_now(&self) -> f64 {
        let c = self.col_h_now();
        (c + (self.panel_h - c) * self.progress).min(DIB_H)
    }
    /// Collapsed height: the 36 pt strip, or the notification pill while one shows.
    pub(crate) fn col_h_now(&self) -> f64 {
        let mini = COL_H + (MINI_H - COL_H) * self.mini_t;
        mini + (NOTICE_H - mini) * self.notice_t.max(0.)
    }
    /// A notification is on screen (or arriving); hover and clicks go to it instead of expanding.
    pub(crate) fn notice_shown(&self) -> bool {
        self.notice_until.is_some() && !self.expanded
    }
    /// Opacity of the regular collapsed content, which makes way for a notification or minimal mode.
    pub(crate) fn collapsed_fade(&self) -> f64 {
        (1. - self.notice_t.clamp(0., 1.) * 2.5).clamp(0., 1.)
            * (1. - self.mini_t.clamp(0., 1.) * 2.5).clamp(0., 1.)
    }
    /// Collapses transient UI, drags, and typing state when entering fullscreen game mode.
    pub(crate) fn collapse_for_fullscreen(&mut self) {
        if self.quick_drag.take().is_some()
            || self.vol_drag
            || self.is_dragging
            || self.drag_source.is_some()
            || self.dragging_input().is_some()
        {
            unsafe {
                ReleaseCapture();
            }
        }
        self.expanded = false;
        self.notice_hover = false;
        self.hover = -1;
        self.pressed = -1;
        self.shelf_hover = -1;
        self.shelf_remove_hover = -1;
        self.tab_hover = -1;
        self.add_button_hover = false;
        self.breadcrumb_hover = false;
        self.drag_source = None;
        self.drag_target = None;
        self.is_dragging = false;
        self.ole_drag_target = None;
        self.vol_drag = false;
        self.quick_drag_hover = None;
        self.quick_settling = None;
        self.reset_quick_drag_scroll();
        self.todo_editing = false;
        self.cal_editing = false;
        self.quick_editing = false;
        self.quick_add_mode = false;
        self.alert_until = None;
        self.todo_editor.end_interaction();
        self.end_input_drag();
    }
    /// Reacts to a second launch of `wisp.exe` by briefly revealing the running notch on normal
    /// desktop. Ignored during fullscreen games; preserves manually expanded panels and longer
    /// alerts without arming a shorter auto-collapse timer.
    pub(crate) unsafe fn handle_second_instance_activate(
        &mut self,
        hwnd: Hwnd,
        now: std::time::Instant,
    ) -> bool {
        if self.fullscreen_mode != FullscreenMode::None
            || self.modal_dialog_open
            || self.menu_active
        {
            return false;
        }
        if !hwnd.is_null() {
            restore_topmost(hwnd, self.settings_win.hwnd());
        }
        if !self.expanded {
            self.expanded = true;
            self.alert_until = Some(now + std::time::Duration::from_secs(3));
            if !hwnd.is_null() {
                self.layout(hwnd);
            }
        }
        self.wake_motion();
        if !hwnd.is_null() {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        true
    }
    /// Transitions Wisp between normal desktop mode, Borderless click-through HUD mode,
    /// and Exclusive fullscreen hidden mode (`SW_HIDE`).
    pub(crate) unsafe fn apply_fullscreen_mode(&mut self, hwnd: Hwnd, next: FullscreenMode) {
        let prev = self.fullscreen_mode;
        if prev == next {
            return;
        }
        self.fullscreen_mode = next;
        self.topmost_blocked_by = null_mut();
        match next {
            FullscreenMode::Exclusive => {
                self.collapse_for_fullscreen();
                self.progress = 0.;
                self.velocity = 0.;
                self.notice = None;
                self.notice_until = None;
                self.notice_hover = false;
                self.notice_t = 0.;
                self.notice_v = 0.;
                self.notices.clear();
                self.covered = false;
                self.cover_pending = false;
                self.cover_count = 0;
                self.mini_t = 0.;
                self.mini_v = 0.;
                if let Some(r) = self.renderer.as_mut() {
                    r.set_icon(None);
                }
                if !hwnd.is_null() {
                    ShowWindow(hwnd, 0);
                }
            }
            FullscreenMode::Borderless => {
                self.collapse_for_fullscreen();
                self.covered = false;
                self.cover_pending = false;
                self.cover_count = 0;
                if !hwnd.is_null() {
                    set_click_through(hwnd, true);
                    self.layout(hwnd);
                    if prev == FullscreenMode::Exclusive {
                        ShowWindow(hwnd, 4);
                        ensure_topmost(hwnd);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            FullscreenMode::None => {
                if !hwnd.is_null() {
                    set_click_through(hwnd, false);
                    if prev == FullscreenMode::Exclusive {
                        self.layout(hwnd);
                        ShowWindow(hwnd, 4);
                    }
                    restore_topmost(hwnd, self.settings_win.hwnd());
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
        }
    }
    /// Self-heals topmost Z-order on normal desktop if Windows strips `WS_EX_TOPMOST` or
    /// stacks a visible non-topmost window above the notch (e.g. after DWM/shell/fullscreen
    /// transitions). Stops retrying if a higher OS band window cannot be crossed.
    pub(crate) unsafe fn maintain_topmost(&mut self, hwnd: Hwnd) {
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
            self.topmost_blocked_by = null_mut();
            return;
        }
        let lost_flag = (GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TOPMOST) == 0;
        let blocker = topmost_blocker(hwnd, self.settings_win.hwnd());
        if !lost_flag && blocker.is_null() {
            self.topmost_blocked_by = null_mut();
            return;
        }
        if !lost_flag && blocker == self.topmost_blocked_by {
            return;
        }
        restore_topmost(hwnd, self.settings_win.hwnd());
        self.topmost_blocked_by = topmost_blocker(hwnd, self.settings_win.hwnd());
    }
    /// Polls the notch monitor's fullscreen state every 250 ms so Exclusive fullscreen games hide Wisp
    /// completely and Windowed/Borderless fullscreen games keep Wisp visible as a click-through HUD.
    pub(crate) unsafe fn update_fullscreen(&mut self, hwnd: Hwnd, now: std::time::Instant) {
        if self.smoke || self.modal_dialog_open || self.menu_active {
            return;
        }
        let due = self.fullscreen_checked.map_or(true, |t| {
            now.duration_since(t) >= std::time::Duration::from_millis(250)
        });
        if !due {
            return;
        }
        self.fullscreen_checked = Some(now);
        let next = detect_fullscreen_mode(hwnd, self.settings_win.hwnd(), self.screen);
        self.apply_fullscreen_mode(hwnd, next);
        if self.fullscreen_mode == FullscreenMode::None {
            self.maintain_topmost(hwnd);
        }
    }
    /// True when the closed notch should shrink to the Minimal sliver (manual Minimal mode or
    /// Auto minimal mode detecting content behind the notch; Exclusive fullscreen hides the notch).
    pub(crate) fn is_minimal_active(&self) -> bool {
        self.fullscreen_mode != FullscreenMode::Exclusive
            && (self.settings.minimal_mode || self.covered)
    }
    /// Island bubble occupancy that would appear if Auto minimal mode un-shrunk right now.
    fn unshrunk_island_bubbles(&self) -> (f64, f64) {
        if !self.is_island() {
            return (0., 0.);
        }
        let slots = island::resolve_island_slots(
            true,
            true,
            self.pomo.active(),
            self.media.playing,
            self.notif_unread && !self.notif_history.is_empty(),
            self.island_lyrics_priority(),
            self.island_center_override,
        );
        (
            if slots.left != island::BubbleKind::None {
                1.
            } else {
                0.
            },
            if slots.right != island::BubbleKind::None {
                1.
            } else {
                0.
            },
        )
    }
    /// Checks a few times a second on a persistent worker thread whether the closed notch would
    /// cover another window (say, a maximized browser's tabs). A change must be seen twice in a
    /// row, so windows passing by don't make it flicker.
    pub(crate) unsafe fn update_cover(&mut self, hwnd: Hwnd, now: std::time::Instant) {
        if self.smoke
            || self.settings.minimal_mode
            || !self.settings.minimal_when_covering
            || self.fullscreen_mode != FullscreenMode::None
        {
            self.covered = false;
            self.cover_pending = false;
            self.cover_count = 0;
            self.cover_immediate = false;
            self.cover_in_flight = false;
            self.cover_gen = self.cover_gen.wrapping_add(1);
            if let Some(w) = &self.cover_worker {
                while w.rx.try_recv().is_ok() {}
            }
            return;
        }
        // Apply any completed background observation first (discarding stale generations).
        let mut completed = None;
        if let Some(w) = &self.cover_worker {
            while let Ok(res) = w.rx.try_recv() {
                if res.generation == self.cover_gen {
                    self.cover_in_flight = false;
                    completed = Some(res.covers);
                }
            }
        }
        let allowed = cover_check_allowed(self.expanded, self.progress, self.notice.is_some());
        if let Some(covers) = completed {
            if allowed {
                let since = now.duration_since(self.cover_switched).as_secs_f64();
                let next = apply_cover_observation(
                    self.covered,
                    &mut self.cover_pending,
                    &mut self.cover_count,
                    &mut self.cover_immediate,
                    since,
                    covers,
                );
                if next != self.covered {
                    self.covered = next;
                    self.cover_switched = now;
                    if next {
                        self.cover_w = self.col_base_w();
                    }
                    self.wake_motion();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
        }
        if !allowed {
            return;
        }
        if self.cover_in_flight
            || self
                .cover_checked
                .is_some_and(|t| now.duration_since(t) < std::time::Duration::from_millis(250))
        {
            return;
        }
        let Some(worker) = &self.cover_worker else {
            return;
        };
        self.cover_checked = Some(now);
        // While shrunk during live lyrics, retain the widest footprint so a shorter lyric line
        // can't make the notch pop back out; when lyrics aren't active, track `col_base_w()` directly.
        if self.covered {
            self.cover_w =
                effective_cover_width(self.cover_w, self.col_base_w(), self.clyric_t > 0.05);
        }
        let base_w = if self.covered {
            self.cover_w
        } else {
            self.col_base_w()
        };
        let screen = self.screen_w();
        let top_off = if self.is_island() {
            self.px(island::ISLAND_TOP_GAP)
        } else {
            0
        };
        let island_active = self.is_island() || self.island_t > 0.001;
        let (bl, br) = if self.covered {
            self.unshrunk_island_bubbles()
        } else {
            (self.bubble_l_t, self.bubble_r_t)
        };
        let (footprint, has_bubbles) = cover_footprint_rect(
            screen,
            island_active,
            base_w,
            bl,
            br,
            top_off,
            self.px(COL_H),
            self.scale,
        );
        // A window behind the notch only counts if something is actually drawn there: an empty title bar
        // or tab strip is one flat color, while tabs, text or icons reaching the notch are not. While the
        // notch is normal only thin strips outside the centered footprint (main pill + any Island side
        // bubbles) are sampled; once it is a sliver, the area under it shows too.
        let (gap, strip, bottom) = (self.px(2.), self.px(14.), footprint.bottom);
        let halo = if has_bubbles { self.px(4.) } else { 0 };
        let (left_strip, right_strip) = cover_strip_bounds(footprint, halo, halo, gap, strip);
        let mut areas = Vec::with_capacity(5);
        areas.push(left_strip);
        areas.push(right_strip);
        if self.covered && self.mini_t > 0.99 {
            let mini = self.px(MINI_W) / 2 + self.px(8.);
            let sliver_bottom = if self.is_island() {
                self.px(island::ISLAND_MINI_TOP_GAP + MINI_H)
            } else {
                self.px(MINI_H)
            };
            areas.push(Rect {
                left: footprint.left,
                top: top_off,
                right: screen / 2 - mini,
                bottom,
            });
            areas.push(Rect {
                left: screen / 2 + mini,
                top: top_off,
                right: footprint.right,
                bottom,
            });
            areas.push(Rect {
                left: screen / 2 - mini,
                top: (sliver_bottom + gap).max(top_off),
                right: screen / 2 + mini,
                bottom,
            });
        }
        // Everything above is relative to the notch's monitor; the worker needs screen coordinates.
        let (dx, dy) = (self.screen.left, self.screen.top);
        areas.iter_mut().for_each(|a| *a = a.offset(dx, dy));
        self.cover_gen = self.cover_gen.wrapping_add(1);
        let job = CoverJob {
            own: hwnd as usize,
            settings_hwnd: self.settings_win.hwnd() as usize,
            footprint: footprint.offset(dx, dy),
            areas,
            generation: self.cover_gen,
        };
        if worker.tx.send(job).is_ok() {
            self.cover_in_flight = true;
        }
    }

    pub(crate) fn island_slots(&self) -> island::IslandSlots {
        let collapsed_clean = !self.expanded
            && !self.notice_shown()
            && !self.is_minimal_active()
            && self.mini_t < 0.05
            && self.progress < 0.05;
        island::resolve_island_slots(
            self.is_island(),
            collapsed_clean,
            self.pomo.active(),
            self.media.playing,
            self.notif_unread && !self.notif_history.is_empty(),
            self.island_lyrics_priority(),
            self.island_center_override,
        )
    }
    pub(crate) fn island_geometry(&self) -> island::IslandGeometry {
        island::compute_island_geometry(
            self.is_island() || self.island_t > 0.001,
            self.main_pill_w_now(),
            self.panel_h_now(),
            self.bubble_l_t,
            self.bubble_r_t,
            self.progress,
            DIB_W,
        )
    }
    /// Current window width in logical pixels.
    /// The closed notch's normal width (clock, music, timer, lyric line), before minimal mode or a notification.
    pub(crate) fn col_base_w(&self) -> f64 {
        let notch_w = CLOCK_W
            + (COL_W - CLOCK_W) * self.play_progress.max(self.timer_t)
            + (self.lyric_w - COL_W).max(0.) * self.clyric_t;
        let ib = self.island_t.clamp(0., 1.);
        if ib <= 0.001 {
            return notch_w;
        }
        let music_w = CLOCK_W
            + (COL_W - CLOCK_W) * self.play_progress
            + (self.lyric_w - COL_W).max(0.) * self.clyric_t;
        let island_w = music_w + (island::ISLAND_POMO_W - music_w) * self.pomo_center_t;
        notch_w + (island_w - notch_w) * ib
    }
    pub(crate) fn col_w_now(&self) -> f64 {
        let base = self.col_base_w();
        let mini = base + (MINI_W - base) * self.mini_t;
        mini + (NOTICE_W - mini) * self.notice_t.max(0.)
    }
    pub(crate) fn main_pill_w_now(&self) -> f64 {
        let c = self.col_w_now();
        (c + (self.panel_w - c) * self.progress).min(DIB_W)
    }
    pub(crate) fn panel_w_now(&self) -> f64 {
        self.island_geometry().total_w
    }
    /// Opacity and horizontal slide for a page during a page switch. The outgoing page fades out
    /// early while the incoming one fades in late, so the two never read as a double exposure.
    pub(crate) fn page_mix(&self, page: usize) -> (f64, f64) {
        let ss = |a: f64, b: f64, x: f64| {
            let k = ((x - a) / (b - a)).clamp(0., 1.);
            k * k * (3. - 2. * k)
        };
        let dir = if self.tab_to >= self.tab_from {
            1.
        } else {
            -1.
        };
        let t = self.tab_t;
        if page == self.tab_to {
            (ss(0.3, 1., t), dir * 28. * (1. - t))
        } else if page == self.tab_from {
            (1. - ss(0., 0.35, t), -dir * 28. * t)
        } else {
            (0., 0.)
        }
    }
    pub(crate) fn shelf_tab_w(&self) -> f64 {
        let n = self.total_items();
        if n == 0 {
            34.
        } else if n >= 10 {
            58.
        } else {
            52.
        }
    }
    /// Header tab positions for a specific panel width: pages and Quick Access from the left,
    /// Notification Center at the right edge next to the Gear action button.
    pub(crate) fn tab_x_for(&self, tab: usize, panel_w: f64) -> (f64, f64) {
        if tab < TAB_SHELF {
            (24. + 35. * tab as f64, 34.)
        } else if tab == TAB_SHELF {
            (164., self.shelf_tab_w())
        } else if tab == TAB_QUICK {
            (164. + self.shelf_tab_w() + 3., 34.)
        } else {
            (gear_rect(panel_w).0 - 38., 34.)
        }
    }
    /// Header tab positions at the current logical panel width.
    pub(crate) fn tab_x(&self, tab: usize) -> (f64, f64) {
        self.tab_x_for(tab, self.panel_w_now())
    }
    /// Right edge of the header tabs.
    pub(crate) fn tabs_end(&self) -> f64 {
        self.tab_x(TAB_QUICK).0 + 34.
    }
    /// Where the shelf's folder breadcrumb starts: after the tabs.
    pub(crate) fn breadcrumb_x(&self) -> f64 {
        self.tabs_end() + 10.
    }
    pub(crate) fn has_clear(&self, tab: usize) -> bool {
        match tab {
            TAB_SHELF => self.total_items() > 0,
            TAB_TODO => self.todos.iter().any(|t| t.done),
            TAB_NOTIF => !self.notif_history.is_empty(),
            _ => false,
        }
    }
    pub(crate) fn header_target_rect(&self, hit: i32) -> Option<(f64, f64)> {
        if (0..TAB_COUNT as i32).contains(&hit) {
            Some(self.tab_x(hit as usize))
        } else if hit == 10 && self.has_clear(self.active_tab) {
            Some(clear_rect(self.panel_w_now(), self.active_tab))
        } else if hit == HEADER_SETTINGS {
            Some(gear_rect(self.panel_w_now()))
        } else {
            None
        }
    }
    pub(crate) fn advance_header_hover(&mut self, dt: f64) -> bool {
        let cur_w = self.panel_w_now();
        if !self.expanded && self.progress < 0.01 {
            let had = self.header_hover_a != 0.
                || self.header_hover_va != 0.
                || self.header_item_t.iter().any(|&t| t != 0.)
                || self.header_item_v.iter().any(|&v| v != 0.);
            self.header_hover_last = -1;
            self.header_hover_clear_tab = usize::MAX;
            self.header_hover_panel_w = cur_w;
            self.header_hover_a = 0.;
            self.header_hover_va = 0.;
            self.header_hover_vx = 0.;
            self.header_hover_vw = 0.;
            self.header_item_t = [0.; HEADER_HOVER_SLOTS];
            self.header_item_v = [0.; HEADER_HOVER_SLOTS];
            self.header_hover_moving = false;
            return had;
        }
        let active_hit = if self.header_target_rect(self.tab_hover).is_some() {
            self.tab_hover
        } else {
            -1
        };
        let anchor = if active_hit >= 0 {
            active_hit
        } else {
            self.header_hover_last
        };
        if self.header_hover_a > 0.001
            && self.header_hover_panel_w > 0.
            && is_right_aligned_header_hit(anchor)
        {
            self.header_hover_x += cur_w - self.header_hover_panel_w;
        }
        self.header_hover_panel_w = cur_w;
        let mut moving = false;
        let alpha_target = if active_hit >= 0 {
            let (tx, tw) = self.header_target_rect(active_hit).unwrap();
            let fresh = self.header_hover_a < 0.02 || self.header_hover_w <= 0.;
            if self.reduced_motion || fresh {
                moving |= self.header_hover_x != tx
                    || self.header_hover_w != tw
                    || self.header_hover_vx != 0.
                    || self.header_hover_vw != 0.;
                self.header_hover_x = tx;
                self.header_hover_vx = 0.;
                self.header_hover_w = tw;
                self.header_hover_vw = 0.;
            } else {
                moving |= spring(
                    &mut self.header_hover_x,
                    &mut self.header_hover_vx,
                    tx,
                    28.,
                    0.86,
                    dt,
                );
                moving |= spring(
                    &mut self.header_hover_w,
                    &mut self.header_hover_vw,
                    tw,
                    28.,
                    0.86,
                    dt,
                );
            }
            self.header_hover_last = active_hit;
            if active_hit == 10 {
                self.header_hover_clear_tab = self.active_tab;
            }
            1.
        } else {
            if self.header_hover_a > 0.001 {
                if let Some((tx, tw)) = self.header_target_rect(self.header_hover_last) {
                    if self.reduced_motion {
                        self.header_hover_x = tx;
                        self.header_hover_vx = 0.;
                        self.header_hover_w = tw;
                        self.header_hover_vw = 0.;
                    } else {
                        moving |= spring(
                            &mut self.header_hover_x,
                            &mut self.header_hover_vx,
                            tx,
                            28.,
                            0.86,
                            dt,
                        );
                        moving |= spring(
                            &mut self.header_hover_w,
                            &mut self.header_hover_vw,
                            tw,
                            28.,
                            0.86,
                            dt,
                        );
                    }
                }
            }
            0.
        };
        if self.reduced_motion {
            moving |= self.header_hover_a != alpha_target || self.header_hover_va != 0.;
            self.header_hover_a = alpha_target;
            self.header_hover_va = 0.;
        } else {
            moving |= spring(
                &mut self.header_hover_a,
                &mut self.header_hover_va,
                alpha_target,
                24.,
                1.,
                dt,
            );
        }
        if active_hit < 0 && self.header_hover_a <= 0.001 && self.header_hover_va == 0. {
            self.header_hover_last = -1;
            self.header_hover_vx = 0.;
            self.header_hover_vw = 0.;
        }
        let active_slot = header_hover_slot(active_hit);
        for k in 0..HEADER_HOVER_SLOTS {
            let target = if active_slot == Some(k) { 1. } else { 0. };
            if self.reduced_motion {
                moving |= self.header_item_t[k] != target || self.header_item_v[k] != 0.;
                self.header_item_t[k] = target;
                self.header_item_v[k] = 0.;
            } else {
                moving |= spring(
                    &mut self.header_item_t[k],
                    &mut self.header_item_v[k],
                    target,
                    26.,
                    0.82,
                    dt,
                );
            }
        }
        if active_hit != 10
            && self.header_item_t[HEADER_HOVER_CLEAR] <= 0.001
            && self.header_item_v[HEADER_HOVER_CLEAR] == 0.
        {
            self.header_hover_clear_tab = usize::MAX;
        }
        self.header_hover_moving = moving;
        moving
    }
    /// Header targets: 0..TAB_COUNT page tabs, 10 Clear, 11 Settings popup toggle, 12 folder breadcrumb, -1 none.
    pub(crate) fn header_hit(&self, x: f64, y: f64) -> i32 {
        if !(8. ..36.).contains(&y) {
            return -1;
        }
        if self.active_tab == TAB_SHELF && self.active_folder.is_some() {
            let bx = self.breadcrumb_x();
            if (bx..bx + 84.).contains(&x) {
                return 12;
            }
        }
        for tab in 0..TAB_COUNT {
            let (tx, tw) = self.tab_x(tab);
            if (tx..tx + tw).contains(&x) {
                return tab as i32;
            }
        }
        let (gx, gw) = gear_rect(self.panel_w_now());
        if (gx..gx + gw).contains(&x) {
            return HEADER_SETTINGS;
        }
        if self.has_clear(self.active_tab) {
            let (cx, cw) = clear_rect(self.panel_w_now(), self.active_tab);
            if (cx..cx + cw).contains(&x) {
                return 10;
            }
        }
        -1
    }
}
