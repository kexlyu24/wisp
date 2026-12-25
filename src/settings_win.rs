//! Standalone Settings popup window (`620×420`, Option A macOS System Settings sidebar).
//! Pure geometry, hit-testing, position clamping, and switch springs live alongside the Win32
//! layered-window implementation so every layout boundary is unit-tested without an HWND.

use std::{
    mem::size_of,
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
};

use crate::{
    blend_color, cached_text_into, monitor, render, rgb, settings, tray, update_note_lines,
    updater, wide, BeginPaint, BitmapInfo, Blend, CreateCompatibleDC, CreateDIBSection,
    CreateWindowExW, DefWindowProcW, DeleteDC, DeleteObject, DestroyWindow, EndPaint, GetKeyState,
    GetModuleHandleW, GetWindowLongPtrW, GetWindowRect, Handle, Hwnd, InvalidateRect, LoadCursorW,
    MouseTracking, Paint, Point, PostMessageW, Rect, RegisterClassExW, ReleaseCapture,
    SelectObject, SendMessageW, SetBkMode, SetCapture, SetForegroundWindow, SetTextColor,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, Size, State, SystemParametersInfoW,
    TrackMouseEvent, UpdateLayeredWindow, WindowClass, BLUE, GREEN, SECONDARY, SETTING_ROWS,
    TERTIARY, WHITE, WM_SETTINGS_IMPORT_BG,
};

const WIN_BG: u32 = 0x161414; // rgb(20, 20, 22) (#141416)
const SIDEBAR_BG: u32 = 0x100e0e; // rgb(14, 14, 16) (#0e0e10)
const CARD_BG: u32 = 0x1e1c1c; // rgb(28, 28, 30) (#1c1c1e)
const DIVIDER: u32 = 0x262424; // rgb(36, 36, 38) (#242426)
const ROW_SEP: u32 = 0x2e2c2c; // rgb(44, 44, 46) (#2c2c2e)

const NOTCH_ROWS: [(&str, &str); 5] = [
    (
        "Open on hover",
        "Expand the panel when the pointer reaches the top edge",
    ),
    (
        "Minimal mode",
        "Keep the closed notch shrunk to a thin sliver",
    ),
    (
        "Auto minimal mode",
        "Shrink automatically when covering browser tabs or content",
    ),
    (
        "Lyrics when closed",
        "Show the live lyric line inside the collapsed notch pill",
    ),
    (
        "Notification popups",
        "Briefly spring open for incoming Windows notifications",
    ),
];
const NOTCH_SWITCH_COUNT: usize = NOTCH_ROWS.len();

const GENERAL_ROWS: [(&str, &str); 3] = [
    (
        "24-hour clock",
        "Show 14:25 instead of 2:25 PM in the collapsed notch",
    ),
    (
        "Match Windows motion",
        "Snap animations when Windows animation effects are off",
    ),
    (
        "Start with Windows",
        "Launch Wisp automatically when you sign in",
    ),
];

const NAV_LABELS: [&str; 4] = ["Notch", "General", "Appearance", "Updates"];
const BG_STYLE_NAMES: [&str; 6] = ["Frost", "Aura", "Slate", "OLED", "Image", "Liquid Glass"];
const BG_STYLE_COUNT: usize = BG_STYLE_NAMES.len();
const BG_STYLE_COLS: usize = 3;
const BG_STYLE_ROWS: usize = BG_STYLE_COUNT.div_ceil(BG_STYLE_COLS);
const BG_SWATCH_COLORS: [u32; BG_STYLE_COUNT] = [
    0x342d28, // Frost cool steel
    0x38212a, // Aura subtle plum
    0x2d2927, // Slate charcoal
    0x000000, // OLED pure black
    0x684b26, // Image blue-slate preview
    0x302924, // Liquid Glass deep cool crystal
];

static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);

pub struct SettingsWindow {
    hwnd: Hwnd,
    open: bool,
    section: SettingsSection,
    dc: Handle,
    bitmap: Handle,
    original: Handle,
    pixels: *mut u32,
    stride: usize,
    w_px: i32,
    h_px: i32,
    renderer: Option<render::Renderer>,
    title_icon: Vec<u32>,
    title_icon_px: i32,
    hover: i32,
    pressed: i32,
    blur_drag: bool,
    open_t: f64,
    open_v: f64,
    nav_y: f64,
    nav_v: f64,
    section_t: f64,
    section_v: f64,
    section_dir: f64,
    style_col_t: f64,
    style_col_v: f64,
    style_row_t: f64,
    style_row_v: f64,
    opacity_t: f64,
    opacity_v: f64,
    framing_t: f64,
    framing_v: f64,
    notch_style_t: f64,
    notch_style_v: f64,
    auto_switch_t: f64,
    auto_switch_v: f64,
    nav_hover: crate::HoverBox,
    switch_hover: crate::HoverBox,
    close_hover: f64,
    close_hover_v: f64,
    quit_hover: f64,
    quit_hover_v: f64,
    notch_style_hover: [f64; 2],
    notch_style_hover_v: [f64; 2],
    style_hover: [f64; BG_STYLE_COUNT],
    style_hover_v: [f64; BG_STYLE_COUNT],
    framing_hover: [f64; 3],
    framing_hover_v: [f64; 3],
    opacity_hover: [f64; 4],
    opacity_hover_v: [f64; 4],
    btn_hover: [f64; 7],
    btn_hover_v: [f64; 7],
    blur_th_t: f64,
    blur_th_v: f64,
    recording_hotkey: bool,
    hotkey_error: Option<&'static str>,
    pos: Option<(i32, i32)>,
    dirty: std::cell::Cell<bool>,
    notes_cache: std::cell::RefCell<(String, Vec<String>)>,
}

impl SettingsWindow {
    pub fn new() -> Self {
        Self {
            hwnd: null_mut(),
            open: false,
            section: SettingsSection::Notch,
            dc: null_mut(),
            bitmap: null_mut(),
            original: null_mut(),
            pixels: null_mut(),
            stride: 0,
            w_px: 0,
            h_px: 0,
            renderer: None,
            title_icon: Vec::new(),
            title_icon_px: 0,
            hover: HIT_NONE,
            pressed: HIT_NONE,
            blur_drag: false,
            open_t: 0.,
            open_v: 0.,
            nav_y: NAV_Y0,
            nav_v: 0.,
            section_t: 1.,
            section_v: 0.,
            section_dir: 1.,
            style_col_t: 0.,
            style_col_v: 0.,
            style_row_t: 1.,
            style_row_v: 0.,
            opacity_t: 3.,
            opacity_v: 0.,
            framing_t: 1.,
            framing_v: 0.,
            notch_style_t: 0.,
            notch_style_v: 0.,
            auto_switch_t: 0.,
            auto_switch_v: 0.,
            nav_hover: crate::HoverBox::default(),
            switch_hover: crate::HoverBox::default(),
            close_hover: 0.,
            close_hover_v: 0.,
            quit_hover: 0.,
            quit_hover_v: 0.,
            notch_style_hover: [0.; 2],
            notch_style_hover_v: [0.; 2],
            style_hover: [0.; BG_STYLE_COUNT],
            style_hover_v: [0.; BG_STYLE_COUNT],
            framing_hover: [0.; 3],
            framing_hover_v: [0.; 3],
            opacity_hover: [0.; 4],
            opacity_hover_v: [0.; 4],
            btn_hover: [0.; 7],
            btn_hover_v: [0.; 7],
            blur_th_t: 0.,
            blur_th_v: 0.,
            recording_hotkey: false,
            hotkey_error: None,
            pos: None,
            dirty: std::cell::Cell::new(false),
            notes_cache: std::cell::RefCell::new((String::new(), Vec::new())),
        }
    }

    pub fn request_paint(&self) {
        self.dirty.set(true);
    }

    pub fn take_dirty(&self) -> bool {
        self.dirty.replace(false)
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_visible(&self) -> bool {
        self.open || self.open_t > 0.004
    }

    pub fn hwnd(&self) -> Hwnd {
        self.hwnd
    }

    #[cfg(test)]
    pub fn set_open_for_test(&mut self, open: bool) {
        self.open = open;
    }

    pub fn is_recording_hotkey(&self) -> bool {
        self.recording_hotkey
    }

    #[cfg(test)]
    pub fn section(&self) -> SettingsSection {
        self.section
    }

    pub fn set_section(&mut self, section: SettingsSection) {
        if self.blur_drag {
            self.blur_drag = false;
            if !self.hwnd.is_null() {
                unsafe {
                    ReleaseCapture();
                }
            }
        }
        if section != self.section {
            self.recording_hotkey = false;
            self.hotkey_error = None;
            self.section_dir = if (section as usize) > (self.section as usize) {
                1.
            } else {
                -1.
            };
            self.section_t = 0.;
            self.section_v = 0.;
            self.switch_hover.reset();
        }
        self.section = section;
        self.pressed = HIT_NONE;
    }

    fn reset_hover_springs(&mut self) {
        self.nav_hover.reset();
        self.switch_hover.reset();
        self.close_hover = 0.;
        self.close_hover_v = 0.;
        self.quit_hover = 0.;
        self.quit_hover_v = 0.;
        self.notch_style_hover = [0.; 2];
        self.notch_style_hover_v = [0.; 2];
        self.style_hover = [0.; BG_STYLE_COUNT];
        self.style_hover_v = [0.; BG_STYLE_COUNT];
        self.framing_hover = [0.; 3];
        self.framing_hover_v = [0.; 3];
        self.opacity_hover = [0.; 4];
        self.opacity_hover_v = [0.; 4];
        self.btn_hover = [0.; 7];
        self.btn_hover_v = [0.; 7];
        self.blur_th_t = 0.;
        self.blur_th_v = 0.;
    }

    #[cfg(test)]
    pub fn auto_switch_t(&self) -> f64 {
        self.auto_switch_t
    }

    pub fn snap_auto_switch(&mut self, auto_on: bool) {
        self.auto_switch_t = if auto_on { 1. } else { 0. };
        self.auto_switch_v = 0.;
    }

    fn snap_visuals(&mut self, notch_style: u32, bg_style: u32, bg_opacity: u32, bg_pos: u32) {
        self.nav_y = NAV_Y0 + self.section as usize as f64 * NAV_STEP;
        self.nav_v = 0.;
        self.section_t = 1.;
        self.section_v = 0.;
        self.notch_style_t = notch_style.min(1) as f64;
        self.notch_style_v = 0.;
        let (style_col, style_row) = style_grid_pos(bg_style);
        self.style_col_t = style_col;
        self.style_col_v = 0.;
        self.style_row_t = style_row;
        self.style_row_v = 0.;
        self.opacity_t = opacity_index(bg_opacity);
        self.opacity_v = 0.;
        self.framing_t = framing_index(bg_pos);
        self.framing_v = 0.;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn advance(
        &mut self,
        auto_on: bool,
        notch_style: u32,
        bg_style: u32,
        bg_opacity: u32,
        bg_pos: u32,
        reduced_motion: bool,
        dt: f64,
    ) -> bool {
        let mut moving = advance_switch(
            &mut self.auto_switch_t,
            &mut self.auto_switch_v,
            auto_on,
            reduced_motion,
            dt,
        );
        let open_goal = if self.open { 1. } else { 0. };
        let nav_goal = NAV_Y0 + self.section as usize as f64 * NAV_STEP;
        let notch_style_goal = notch_style.min(1) as f64;
        let (style_col_goal, style_row_goal) = style_grid_pos(bg_style);
        let opacity_goal = opacity_index(bg_opacity);
        let framing_goal = framing_index(bg_pos);

        if reduced_motion {
            if self.open_t != open_goal || self.open_v != 0. {
                self.open_t = open_goal;
                self.open_v = 0.;
                moving = true;
            }
            if self.nav_y != nav_goal || self.nav_v != 0. {
                self.nav_y = nav_goal;
                self.nav_v = 0.;
                moving = true;
            }
            if self.section_t != 1. || self.section_v != 0. {
                self.section_t = 1.;
                self.section_v = 0.;
                moving = true;
            }
            if self.notch_style_t != notch_style_goal || self.notch_style_v != 0. {
                self.notch_style_t = notch_style_goal;
                self.notch_style_v = 0.;
                moving = true;
            }
            if self.style_col_t != style_col_goal || self.style_col_v != 0. {
                self.style_col_t = style_col_goal;
                self.style_col_v = 0.;
                moving = true;
            }
            if self.style_row_t != style_row_goal || self.style_row_v != 0. {
                self.style_row_t = style_row_goal;
                self.style_row_v = 0.;
                moving = true;
            }
            if self.opacity_t != opacity_goal || self.opacity_v != 0. {
                self.opacity_t = opacity_goal;
                self.opacity_v = 0.;
                moving = true;
            }
            if self.framing_t != framing_goal || self.framing_v != 0. {
                self.framing_t = framing_goal;
                self.framing_v = 0.;
                moving = true;
            }
        } else {
            moving |= crate::spring(&mut self.open_t, &mut self.open_v, open_goal, 24., 0.88, dt);
            if self.is_visible() {
                moving |= crate::spring(&mut self.nav_y, &mut self.nav_v, nav_goal, 24., 0.85, dt);
                moving |=
                    crate::spring(&mut self.section_t, &mut self.section_v, 1., 22., 0.88, dt);
                moving |= crate::spring(
                    &mut self.notch_style_t,
                    &mut self.notch_style_v,
                    notch_style_goal,
                    24.,
                    0.85,
                    dt,
                );
                moving |= crate::spring(
                    &mut self.style_col_t,
                    &mut self.style_col_v,
                    style_col_goal,
                    24.,
                    0.85,
                    dt,
                );
                moving |= crate::spring(
                    &mut self.style_row_t,
                    &mut self.style_row_v,
                    style_row_goal,
                    24.,
                    0.85,
                    dt,
                );
                moving |= crate::spring(
                    &mut self.opacity_t,
                    &mut self.opacity_v,
                    opacity_goal,
                    24.,
                    0.85,
                    dt,
                );
                moving |= crate::spring(
                    &mut self.framing_t,
                    &mut self.framing_v,
                    framing_goal,
                    24.,
                    0.85,
                    dt,
                );
            }
        }

        if self.is_visible() {
            let nav_rect = |i: i32| -> Option<(f64, f64, f64, f64)> {
                if !(0..NAV_LABELS.len() as i32).contains(&i) {
                    return None;
                }
                Some((NAV_X, NAV_Y0 + i as f64 * NAV_STEP, NAV_W, NAV_H))
            };
            let nav_hit =
                if (HIT_NAV_BASE..HIT_NAV_BASE + NAV_LABELS.len() as i32).contains(&self.hover) {
                    let i = self.hover - HIT_NAV_BASE;
                    if self.section as i32 != i {
                        nav_rect(i).map(|(x, y, w, h)| (i, x, y, w, h))
                    } else {
                        None
                    }
                } else {
                    None
                };
            let nav_anchor = nav_rect(self.nav_hover.last);
            moving |= self
                .nav_hover
                .advance(nav_hit, nav_anchor, reduced_motion, dt);

            let sw_rect = |hit: i32| -> Option<(f64, f64, f64, f64)> {
                match self.section {
                    SettingsSection::Notch
                        if (HIT_SWITCH_BASE..HIT_SWITCH_BASE + NOTCH_SWITCH_COUNT as i32)
                            .contains(&hit) =>
                    {
                        let k = (hit - HIT_SWITCH_BASE) as f64;
                        Some((
                            CONTENT_X + 4.,
                            NOTCH_SWITCH_CARD_Y + k * NOTCH_SWITCH_ROW_H + 4.,
                            CONTENT_W - 8.,
                            NOTCH_SWITCH_ROW_H - 8.,
                        ))
                    }
                    SettingsSection::General
                        if (HIT_SWITCH_BASE + NOTCH_SWITCH_COUNT as i32
                            ..HIT_SWITCH_BASE + SETTING_ROWS.len() as i32)
                            .contains(&hit) =>
                    {
                        let k = (hit - (HIT_SWITCH_BASE + NOTCH_SWITCH_COUNT as i32)) as f64;
                        Some((
                            CONTENT_X + 4.,
                            SWITCH_CARD_Y + k * SWITCH_ROW_H + 4.,
                            CONTENT_W - 8.,
                            SWITCH_ROW_H - 8.,
                        ))
                    }
                    SettingsSection::Updates if hit == HIT_UPD_AUTO => Some((
                        CONTENT_X + 4.,
                        UPD_CARD_Y + 4.,
                        CONTENT_W - 8.,
                        UPD_AUTO_H - 8.,
                    )),
                    _ => None,
                }
            };
            let sw_active_hit = if sw_rect(self.pressed).is_some() {
                self.pressed
            } else {
                self.hover
            };
            let sw_target = sw_rect(sw_active_hit).map(|(x, y, w, h)| (sw_active_hit, x, y, w, h));
            let sw_anchor = sw_rect(self.switch_hover.last);
            moving |= self
                .switch_hover
                .advance(sw_target, sw_anchor, reduced_motion, dt);

            moving |= crate::spring_to(
                &mut self.close_hover,
                &mut self.close_hover_v,
                if self.hover == HIT_CLOSE || self.pressed == HIT_CLOSE {
                    1.
                } else {
                    0.
                },
                26.,
                0.86,
                reduced_motion,
                dt,
            );
            moving |= crate::spring_to(
                &mut self.quit_hover,
                &mut self.quit_hover_v,
                if self.hover == HIT_QUIT || self.pressed == HIT_QUIT {
                    1.
                } else {
                    0.
                },
                26.,
                0.86,
                reduced_motion,
                dt,
            );
            let on_notch = self.section == SettingsSection::Notch;
            for i in 0..2 {
                let hit = HIT_NOTCH_STYLE_BASE + i as i32;
                let hot = on_notch && (self.hover == hit || self.pressed == hit);
                moving |= crate::spring_to(
                    &mut self.notch_style_hover[i],
                    &mut self.notch_style_hover_v[i],
                    if hot { 1. } else { 0. },
                    26.,
                    0.86,
                    reduced_motion,
                    dt,
                );
            }
            let on_app = self.section == SettingsSection::Appearance;
            for i in 0..BG_STYLE_COUNT {
                let hit = HIT_BG_STYLE_BASE + i as i32;
                let hot = on_app && (self.hover == hit || self.pressed == hit);
                moving |= crate::spring_to(
                    &mut self.style_hover[i],
                    &mut self.style_hover_v[i],
                    if hot { 1. } else { 0. },
                    26.,
                    0.86,
                    reduced_motion,
                    dt,
                );
            }
            for i in 0..3 {
                let hit = HIT_BG_POS_BASE + i as i32;
                let hot = on_app && (self.hover == hit || self.pressed == hit);
                moving |= crate::spring_to(
                    &mut self.framing_hover[i],
                    &mut self.framing_hover_v[i],
                    if hot { 1. } else { 0. },
                    26.,
                    0.86,
                    reduced_motion,
                    dt,
                );
            }
            for i in 0..4 {
                let hit = HIT_BG_OPACITY_BASE + i as i32;
                let hot = on_app && (self.hover == hit || self.pressed == hit);
                moving |= crate::spring_to(
                    &mut self.opacity_hover[i],
                    &mut self.opacity_hover_v[i],
                    if hot { 1. } else { 0. },
                    26.,
                    0.86,
                    reduced_motion,
                    dt,
                );
            }
            let on_general = self.section == SettingsSection::General;
            let btn_hits = [
                (HIT_BG_CHOOSE, on_app),
                (HIT_BG_RESET, on_app),
                (HIT_UPD_ACTION, self.section == SettingsSection::Updates),
                (HIT_UPD_CANCEL, self.section == SettingsSection::Updates),
                (HIT_HOTKEY_MINIMAL, on_general),
                (HIT_HOTKEY_CLEAR, on_general),
                (HIT_DISPLAY, on_general),
            ];
            for (i, &(hit, ok)) in btn_hits.iter().enumerate() {
                moving |= crate::spring_to(
                    &mut self.btn_hover[i],
                    &mut self.btn_hover_v[i],
                    if ok && (self.hover == hit || self.pressed == hit) {
                        1.
                    } else {
                        0.
                    },
                    26.,
                    0.86,
                    reduced_motion,
                    dt,
                );
            }
            moving |= crate::spring_to(
                &mut self.blur_th_t,
                &mut self.blur_th_v,
                if on_app && (self.hover == HIT_BG_BLUR || self.blur_drag) {
                    1.
                } else {
                    0.
                },
                26.,
                0.84,
                reduced_motion,
                dt,
            );
        }

        if !self.open && self.open_t <= 0.004 {
            self.open_t = 0.;
            self.open_v = 0.;
            self.reset_hover_springs();
            if !self.hwnd.is_null() {
                unsafe {
                    ShowWindow(self.hwnd, 0);
                }
            }
        }
        moving
    }

    unsafe fn work_area_for(pt: Option<(i32, i32)>) -> (i32, i32, i32, i32) {
        if let Some((x, y)) = pt {
            if let Some(info) = monitor::info(monitor::MonitorFromPoint(Point { x, y }, 2)) {
                return (
                    info.work.left,
                    info.work.top,
                    info.work.right,
                    info.work.bottom,
                );
            }
        }
        let mut work = Rect::default();
        if SystemParametersInfoW(0x0030, 0, (&mut work as *mut Rect).cast(), 0) != 0 {
            return (work.left, work.top, work.right, work.bottom);
        }
        (0, 0, 1920, 1040)
    }

    unsafe fn ensure_window(state: &mut State) -> bool {
        if !state.settings_win.hwnd.is_null() {
            return true;
        }
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("WispSettings");
        if !CLASS_REGISTERED.swap(true, Ordering::AcqRel) {
            let wc = WindowClass {
                size: size_of::<WindowClass>() as u32,
                style: 3,
                proc: settings_proc,
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: tray::make_window_icon(32),
                cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
                background: null_mut(),
                menu: std::ptr::null(),
                name: class.as_ptr(),
                small_icon: tray::make_window_icon(16),
            };
            if RegisterClassExW(&wc) == 0 {
                CLASS_REGISTERED.store(false, Ordering::Release);
                return false;
            }
        }
        let scale = state.scale;
        let w_px = (SET_WIN_W * scale).round() as i32;
        let h_px = (SET_WIN_H * scale).round() as i32;
        let screen = state.screen;
        let work = Self::work_area_for(Some((
            (screen.left + screen.right) / 2,
            (screen.top + screen.bottom) / 2,
        )));
        let init_x = work.0 + ((work.2 - work.0) - w_px) / 2;
        let init_y = work.1 + ((work.3 - work.1) - h_px) / 2;
        let (x, y) = clamp_window_pos(init_x, init_y, w_px, h_px, work);
        let hwnd = CreateWindowExW(
            0x80000 | 0x80,
            class.as_ptr(),
            wide("Wisp Settings").as_ptr(),
            0x80000000,
            x,
            y,
            w_px,
            h_px,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if hwnd.is_null() {
            return false;
        }
        let dc = CreateCompatibleDC(null_mut());
        let stride = w_px as usize;
        let info = BitmapInfo {
            size: 40,
            width: w_px,
            height: -h_px,
            planes: 1,
            bits: 32,
            compression: 0,
            bytes: 0,
            x: 0,
            y: 0,
            used: 0,
            important: 0,
        };
        let mut pixels = null_mut();
        let bitmap = CreateDIBSection(dc, &info, 0, &mut pixels, null_mut(), 0);
        if bitmap.is_null() || pixels.is_null() {
            DeleteDC(dc);
            DestroyWindow(hwnd);
            return false;
        }
        let original = SelectObject(dc, bitmap);
        let renderer = Some(render::Renderer::new(pixels.cast(), stride, h_px, scale));
        let title_icon_px = (20. * scale).round().max(16.) as i32;
        let title_icon = tray::titlebar_mark_bgra(title_icon_px as u32).unwrap_or_default();
        SetWindowLongPtrW(hwnd, -21, (state as *mut State) as isize);
        let sw = &mut state.settings_win;
        sw.hwnd = hwnd;
        sw.dc = dc;
        sw.bitmap = bitmap;
        sw.original = original;
        sw.pixels = pixels.cast();
        sw.stride = stride;
        sw.w_px = w_px;
        sw.h_px = h_px;
        sw.renderer = renderer;
        sw.title_icon = title_icon;
        sw.title_icon_px = title_icon_px;
        sw.pos = Some((x, y));
        true
    }

    pub unsafe fn open(state: &mut State) {
        if state.smoke {
            state.settings_win.open = true;
            state.settings_win.open_t = 1.;
            state.settings_win.open_v = 0.;
            state.settings_win.snap_auto_switch(state.updater.auto);
            state.settings_win.snap_visuals(
                state.settings.notch_style,
                state.settings.bg_style,
                state.settings.bg_opacity,
                state.settings.bg_pos,
            );
            return;
        }
        let was_visible = state.settings_win.is_visible();
        state.autostart = settings::starts_with_windows();
        state.snap_switches();
        state.settings_win.snap_auto_switch(state.updater.auto);
        state.settings_win.snap_visuals(
            state.settings.notch_style,
            state.settings.bg_style,
            state.settings.bg_opacity,
            state.settings.bg_pos,
        );
        if !Self::ensure_window(state) {
            return;
        }
        let reduced = state.reduced_motion;
        let sw = &mut state.settings_win;
        let work = Self::work_area_for(sw.pos.map(|p| window_anchor_point(p, sw.w_px, sw.h_px)));
        let (x, y) = match sw.pos {
            Some((px, py)) => clamp_window_pos(px, py, sw.w_px, sw.h_px, work),
            None => clamp_window_pos(
                work.0 + ((work.2 - work.0) - sw.w_px) / 2,
                work.1 + ((work.3 - work.1) - sw.h_px) / 2,
                sw.w_px,
                sw.h_px,
                work,
            ),
        };
        sw.pos = Some((x, y));
        sw.open = true;
        if reduced {
            sw.open_t = 1.;
            sw.open_v = 0.;
        } else if !was_visible {
            sw.open_t = 0.01;
            sw.open_v = 0.;
        }
        sw.hover = HIT_NONE;
        sw.pressed = HIT_NONE;
        let win_hwnd = sw.hwnd;
        SetWindowPos(win_hwnd, null_mut(), x, y, sw.w_px, sw.h_px, 0x0004);
        Self::paint(state);
        ShowWindow(win_hwnd, 5);
        SetForegroundWindow(win_hwnd);
        state.wake_motion();
        if !state.main_hwnd.is_null() {
            InvalidateRect(state.main_hwnd, std::ptr::null(), 0);
        }
    }

    pub unsafe fn toggle(state: &mut State) {
        if state.settings_win.open {
            Self::hide_with_motion(state);
            if !state.main_hwnd.is_null() {
                InvalidateRect(state.main_hwnd, std::ptr::null(), 0);
            }
        } else {
            Self::open(state);
        }
    }

    pub unsafe fn cancel_hotkey_recording(state: &mut State) {
        if state.settings_win.recording_hotkey {
            state.settings_win.recording_hotkey = false;
            state.settings_win.hotkey_error = None;
            state.sync_minimal_hotkey(state.main_hwnd);
            state.wake_motion();
            state.settings_win.request_paint();
        }
    }

    pub unsafe fn handle_record_key(state: &mut State, mods: u32, vk: u32) {
        match settings::classify_record_key(mods, vk) {
            settings::RecordKeyResult::IgnoreModifierOnly => {}
            settings::RecordKeyResult::Cancel => {
                Self::cancel_hotkey_recording(state);
            }
            settings::RecordKeyResult::Clear => {
                state.settings_win.recording_hotkey = false;
                state.settings_win.hotkey_error = None;
                state.try_set_minimal_hotkey(state.main_hwnd, None);
                state.wake_motion();
                state.settings_win.request_paint();
            }
            settings::RecordKeyResult::Invalid => {
                if (mods & settings::MOD_ALT) != 0
                    && (mods & (settings::MOD_CONTROL | settings::MOD_WIN)) == 0
                    && vk == 0x73
                {
                    Self::cancel_hotkey_recording(state);
                } else {
                    state.settings_win.hotkey_error =
                        Some("Use Ctrl or Alt with a letter, number, or F-key.");
                    state.wake_motion();
                    state.settings_win.request_paint();
                }
            }
            settings::RecordKeyResult::Accept(hk) => {
                state.settings_win.recording_hotkey = false;
                if state.try_set_minimal_hotkey(state.main_hwnd, Some(hk)) {
                    state.settings_win.hotkey_error = None;
                } else {
                    state.settings_win.hotkey_error =
                        Some("Shortcut is already in use by another app.");
                }
                state.wake_motion();
                state.settings_win.request_paint();
            }
        }
    }

    pub unsafe fn hide_with_motion(state: &mut State) {
        Self::cancel_hotkey_recording(state);
        let reduced = state.reduced_motion || state.smoke;
        if reduced {
            state.settings_win.hide();
        } else {
            state.settings_win.begin_hide();
            state.wake_motion();
        }
    }

    pub unsafe fn begin_hide(&mut self) {
        if self.blur_drag {
            self.blur_drag = false;
            if !self.hwnd.is_null() {
                ReleaseCapture();
            }
        }
        if !self.hwnd.is_null() && self.open_t >= 0.999 {
            let mut r = Rect::default();
            if GetWindowRect(self.hwnd, &mut r) != 0 {
                self.pos = Some((r.left, r.top));
            }
        }
        self.open = false;
        self.hotkey_error = None;
        self.hover = HIT_NONE;
        self.pressed = HIT_NONE;
        if self.hwnd.is_null() {
            self.open_t = 0.;
            self.open_v = 0.;
        }
    }

    pub unsafe fn hide(&mut self) {
        if self.blur_drag {
            self.blur_drag = false;
            if !self.hwnd.is_null() {
                ReleaseCapture();
            }
        }
        if !self.hwnd.is_null() {
            if self.open_t >= 0.999 {
                let mut r = Rect::default();
                if GetWindowRect(self.hwnd, &mut r) != 0 {
                    self.pos = Some((r.left, r.top));
                }
            }
            ShowWindow(self.hwnd, 0);
        }
        self.open = false;
        self.hotkey_error = None;
        self.open_t = 0.;
        self.open_v = 0.;
        self.hover = HIT_NONE;
        self.pressed = HIT_NONE;
        self.reset_hover_springs();
    }

    pub unsafe fn destroy(&mut self) {
        self.open = false;
        self.blur_drag = false;
        self.renderer = None;
        if !self.hwnd.is_null() {
            SetWindowLongPtrW(self.hwnd, -21, 0);
            DestroyWindow(self.hwnd);
            self.hwnd = null_mut();
        }
        if !self.dc.is_null() {
            if !self.original.is_null() {
                SelectObject(self.dc, self.original);
                self.original = null_mut();
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
                self.bitmap = null_mut();
            }
            DeleteDC(self.dc);
            self.dc = null_mut();
        }
        self.pixels = null_mut();
    }

    fn hit_context(state: &State) -> HitContext {
        HitContext {
            section: state.settings_win.section,
            has_custom_image: state.has_custom_image(),
            bg_style: state.settings.bg_style,
            update_action_enabled: state.updater.action_enabled(),
            update_downloading: state.updater.phase == updater::Phase::Downloading,
            has_minimal_hotkey: state.settings.minimal_hotkey.is_some(),
            recording_hotkey: state.settings_win.recording_hotkey,
        }
    }

    pub unsafe fn handle_click(state: &mut State, hit: i32) {
        if state.modal_dialog_open {
            return;
        }
        if state.settings_win.recording_hotkey && hit != HIT_HOTKEY_MINIMAL {
            Self::cancel_hotkey_recording(state);
        }
        let main_hwnd = state.main_hwnd;
        match hit {
            HIT_CLOSE => {
                Self::hide_with_motion(state);
                if !main_hwnd.is_null() {
                    InvalidateRect(main_hwnd, std::ptr::null(), 0);
                }
                return;
            }
            HIT_QUIT => {
                Self::cancel_hotkey_recording(state);
                state.settings_win.hide();
                if !main_hwnd.is_null() {
                    PostMessageW(main_hwnd, 0x0010, 0, 0);
                }
                return;
            }
            HIT_HOTKEY_MINIMAL => {
                if state.settings_win.recording_hotkey {
                    Self::cancel_hotkey_recording(state);
                } else {
                    state.settings_win.recording_hotkey = true;
                    state.settings_win.hotkey_error = None;
                    state.suspend_minimal_hotkey(main_hwnd);
                    state.wake_motion();
                }
            }
            HIT_HOTKEY_CLEAR => {
                state.settings_win.recording_hotkey = false;
                state.settings_win.hotkey_error = None;
                state.try_set_minimal_hotkey(main_hwnd, None);
                state.wake_motion();
            }
            HIT_DISPLAY => {
                if state.monitors.len() > 1 {
                    state.settings.monitor =
                        monitor::next_choice(&state.monitors, state.settings.monitor);
                    if !state.smoke {
                        state.settings.save();
                    }
                    state.refresh_screen(main_hwnd);
                }
            }
            h if (HIT_NAV_BASE..HIT_NAV_BASE + 4).contains(&h) => {
                state
                    .settings_win
                    .set_section(SettingsSection::from_index((h - HIT_NAV_BASE) as usize));
            }
            h if (HIT_SWITCH_BASE..HIT_SWITCH_BASE + SETTING_ROWS.len() as i32).contains(&h) => {
                let item = SETTING_ROWS[(h - HIT_SWITCH_BASE) as usize].1;
                state.change_setting(main_hwnd, item);
            }
            h if (HIT_NOTCH_STYLE_BASE..HIT_NOTCH_STYLE_BASE + 2).contains(&h) => {
                let next = (h - HIT_NOTCH_STYLE_BASE) as u32;
                if state.settings.notch_style != next {
                    state.settings.notch_style = next;
                    state.apply_settings();
                    if !state.smoke {
                        state.settings.save();
                    }
                    state.wake_motion();
                    if !main_hwnd.is_null() {
                        InvalidateRect(main_hwnd, std::ptr::null(), 0);
                    }
                }
            }
            h if (HIT_BG_STYLE_BASE..HIT_BG_STYLE_BASE + BG_STYLE_COUNT as i32).contains(&h) => {
                let style = (h - HIT_BG_STYLE_BASE) as u32;
                if style == 4 && !state.has_custom_image() {
                    if !state.smoke && !main_hwnd.is_null() {
                        PostMessageW(main_hwnd, WM_SETTINGS_IMPORT_BG, 0, 0);
                    }
                } else {
                    state.settings.bg_style = style;
                    state.settings.bg_blur =
                        crate::settings::effective_bg_blur(style, state.settings.bg_blur);
                    if style == 4 {
                        if state.bg_custom_pixels.is_none() && state.bg_custom_exists {
                            state.reload_custom_bg();
                        }
                    } else {
                        state.unload_custom_bg_cache();
                    }
                    state.apply_settings();
                    if !state.smoke {
                        state.settings.save();
                    }
                    if !main_hwnd.is_null() {
                        InvalidateRect(main_hwnd, std::ptr::null(), 0);
                    }
                }
            }
            h if (HIT_BG_OPACITY_BASE..HIT_BG_OPACITY_BASE + 4).contains(&h) => {
                let opacities = [70, 80, 90, 100];
                state.settings.bg_opacity = opacities[(h - HIT_BG_OPACITY_BASE) as usize];
                if state.has_custom_image() && state.settings.bg_style == 4 {
                    state.redim_custom_bg();
                }
                state.apply_settings();
                if !state.smoke {
                    state.settings.save();
                }
                if !main_hwnd.is_null() {
                    InvalidateRect(main_hwnd, std::ptr::null(), 0);
                }
            }
            HIT_BG_CHOOSE => {
                if !state.smoke && !main_hwnd.is_null() {
                    PostMessageW(main_hwnd, WM_SETTINGS_IMPORT_BG, 0, 0);
                }
            }
            HIT_BG_RESET => {
                if !state.smoke {
                    state.reset_custom_bg(main_hwnd);
                }
            }
            h if (HIT_BG_POS_BASE..HIT_BG_POS_BASE + 3).contains(&h) => {
                state.settings.bg_pos = match h - HIT_BG_POS_BASE {
                    0 => 1,
                    1 => 0,
                    _ => 2,
                };
                if state.has_custom_image() && state.settings.bg_style == 4 {
                    state.reload_custom_bg();
                }
                state.apply_settings();
                if !state.smoke {
                    state.settings.save();
                }
                if !main_hwnd.is_null() {
                    InvalidateRect(main_hwnd, std::ptr::null(), 0);
                }
            }
            HIT_UPD_AUTO => {
                if !state.smoke {
                    state.updater.toggle_auto();
                }
            }
            HIT_UPD_CANCEL => {
                state.updater.cancel();
            }
            HIT_UPD_ACTION if !state.smoke && state.updater.action_enabled() => {
                match state.updater.phase {
                    updater::Phase::Ready => match state.updater.install() {
                        Ok(()) => {
                            state.settings_win.hide();
                            if !main_hwnd.is_null() {
                                PostMessageW(main_hwnd, 0x0010, 0, 0);
                            }
                            return;
                        }
                        Err(e) => state.updater.status = e,
                    },
                    updater::Phase::Available => state.updater.download(),
                    updater::Phase::Error if state.updater.release.is_some() => {
                        state.updater.download()
                    }
                    _ => state.updater.check(),
                }
            }
            _ => {}
        }
        state.wake_motion();
        if state.settings_win.is_open() && !state.settings_win.hwnd.is_null() {
            state.settings_win.request_paint();
        }
    }

    pub unsafe fn paint(state: &State) {
        let sw = &state.settings_win;
        sw.dirty.set(false);
        if sw.hwnd.is_null() || sw.pixels.is_null() {
            return;
        }
        let Some(r) = sw.renderer.as_ref() else {
            return;
        };
        let scale = state.scale;
        let px = |v: f64| (v * scale).round() as i32;
        let total = sw.stride * sw.h_px as usize;
        std::ptr::write_bytes(sw.pixels, 0, total);
        SetBkMode(sw.dc, 1);

        let draw_text = |font_idx: usize,
                         text: &str,
                         color: u32,
                         x: f64,
                         y: f64,
                         w: f64,
                         h: f64,
                         center: bool| {
            let mut buf = state.text_buffer.borrow_mut();
            buf.clear();
            buf.extend(text.encode_utf16());
            SelectObject(sw.dc, state.fonts[font_idx]);
            SetTextColor(sw.dc, color);
            let left = px(x);
            let top = px(y);
            let rect = Rect {
                left,
                top,
                right: left + px(w),
                bottom: top + px(h),
            };
            let flags = TEXT_DRAW_FLAGS | if center { 1 } else { 0 };
            cached_text_into(
                sw.dc,
                sw.pixels,
                sw.stride,
                sw.h_px,
                &state.text_cache,
                state.ticks,
                &buf,
                rect,
                flags,
            );
        };

        // 1. Rounded window base (#141416) + top titlebar & left sidebar (#0e0e10)
        r.round(0., 0., SET_WIN_W, SET_WIN_H, 14., WIN_BG);
        // Sidebar rounded bottom-left + titlebar rounded top corners via layered fills
        r.round(0., 0., SET_WIN_W, TITLE_H + 14., 14., SIDEBAR_BG);
        r.round(0., TITLE_H, SET_WIN_W, 14., 0., WIN_BG);
        r.round(0., TITLE_H, SIDEBAR_W, SET_WIN_H - TITLE_H, 14., SIDEBAR_BG);
        r.round(
            SIDEBAR_W - 14.,
            TITLE_H,
            14.,
            SET_WIN_H - TITLE_H,
            0.,
            SIDEBAR_BG,
        );
        r.round(0., TITLE_H, 14., 14., 0., SIDEBAR_BG);
        // Subtle structural hairlines
        r.round(0., TITLE_H - 1., SET_WIN_W, 1., 0., DIVIDER);
        r.round(
            SIDEBAR_W - 1.,
            TITLE_H,
            1.,
            SET_WIN_H - TITLE_H,
            0.,
            DIVIDER,
        );

        // 2. Titlebar: Wisp brand mark, "Wisp Settings", circular Close button
        if !sw.title_icon.is_empty() && sw.title_icon_px > 0 {
            blit_premul_icon(
                sw.pixels,
                sw.stride,
                sw.h_px,
                &sw.title_icon,
                sw.title_icon_px,
                px(14.),
                px(10.),
            );
        }
        draw_text(7, "Wisp Settings", WHITE, 40., 10., 180., 20., false);

        let close_h = sw.close_hover.clamp(0., 1.);
        if close_h > 0.005 {
            let alpha = if sw.pressed == HIT_CLOSE { 0.20 } else { 0.14 } * close_h;
            r.round_alpha(
                CLOSE_X,
                CLOSE_Y,
                CLOSE_SIZE,
                CLOSE_SIZE,
                CLOSE_SIZE / 2.,
                WHITE,
                alpha,
            );
        }
        let cx = CLOSE_X + CLOSE_SIZE / 2.;
        let cy = CLOSE_Y + CLOSE_SIZE / 2.;
        let ccol = blend_color(SECONDARY, WHITE, close_h);
        r.stroke(&[(cx - 4., cy - 4.), (cx + 4., cy + 4.)], false, 1.6, ccol);
        r.stroke(&[(cx + 4., cy - 4.), (cx - 4., cy + 4.)], false, 1.6, ccol);

        // 3. Left sidebar: gliding hover pill, gliding blue active pill, 4 categories + footer
        if sw.nav_hover.a > 0.001 && sw.nav_hover.w > 0. {
            let pressed_nav =
                (HIT_NAV_BASE..HIT_NAV_BASE + NAV_LABELS.len() as i32).contains(&sw.pressed);
            let nav_a = if pressed_nav { 0.14 } else { 0.09 } * sw.nav_hover.a.clamp(0., 1.);
            r.round_alpha(
                sw.nav_hover.x,
                sw.nav_hover.y,
                sw.nav_hover.w,
                sw.nav_hover.h,
                8.,
                WHITE,
                nav_a,
            );
        }
        r.round(NAV_X, sw.nav_y, NAV_W, NAV_H, 8., BLUE);
        for (i, label) in NAV_LABELS.iter().enumerate() {
            let ny = NAV_Y0 + i as f64 * NAV_STEP;
            let active = sw.section as usize == i;
            let proximity = (1. - ((sw.nav_y - ny).abs() / NAV_STEP)).clamp(0., 1.);
            let hover_prox = if sw.nav_hover.a > 0.001 {
                (1. - ((sw.nav_hover.y - ny).abs() / NAV_STEP)).clamp(0., 1.)
                    * sw.nav_hover.a.clamp(0., 1.)
                    * 0.85
            } else {
                0.
            };
            let fg = blend_color(SECONDARY, WHITE, proximity.max(hover_prox));
            draw_sidebar_icon(r, i, NAV_X + 10., ny + 9., fg);
            draw_text(
                if active { 7 } else { 2 },
                label,
                fg,
                NAV_X + 34.,
                ny + 7.,
                NAV_W - 42.,
                20.,
                false,
            );
        }

        // Sidebar footer
        r.round(12., 344., SIDEBAR_W - 24., 1., 0., DIVIDER);
        draw_text(
            3,
            concat!("Wisp ", env!("CARGO_PKG_VERSION")),
            TERTIARY,
            14.,
            352.,
            SIDEBAR_W - 28.,
            18.,
            false,
        );
        let quit_target = if sw.pressed == HIT_QUIT {
            rgb(56, 56, 62)
        } else {
            rgb(46, 46, 50)
        };
        let quit_bg = blend_color(CARD_BG, quit_target, sw.quit_hover.clamp(0., 1.));
        r.round(QUIT_X, QUIT_Y, QUIT_W, QUIT_H, 8., quit_bg);
        draw_text(2, "Quit Wisp", WHITE, QUIT_X, QUIT_Y, QUIT_W, QUIT_H, true);

        // 4. Right content pane (directional slide + fade on section switch, zero extra surfaces)
        let content_a = sw.section_t.clamp(0., 1.);
        let content_dy = (1. - content_a) * 8. * sw.section_dir;
        let cf = |c: u32| blend_color(WIN_BG, c, content_a);
        let cy_off = |y: f64| y + content_dy;
        let draw_c_text = |font_idx: usize,
                           text: &str,
                           color: u32,
                           x: f64,
                           y: f64,
                           w: f64,
                           h: f64,
                           center: bool| {
            draw_text(font_idx, text, cf(color), x, cy_off(y), w, h, center);
        };
        let draw_c_switch = |tx: f64, ty: f64, t_raw: f64| {
            let t = t_raw.clamp(0., 1.);
            let sy = cy_off(ty);
            r.round(
                tx,
                sy,
                36.,
                20.,
                10.,
                cf(blend_color(rgb(57, 57, 61), GREEN, t)),
            );
            r.round(tx + 2. + 16. * t, sy + 2., 16., 16., 8., cf(WHITE));
        };

        match sw.section {
            SettingsSection::Notch => {
                draw_c_text(0, "Notch", WHITE, CONTENT_X, 56., CONTENT_W, 22., false);
                draw_c_text(
                    3,
                    "How the dynamic notch looks, expands, hides, and shows live info.",
                    SECONDARY,
                    CONTENT_X,
                    79.,
                    CONTENT_W,
                    16.,
                    false,
                );
                draw_c_text(3, "STYLE", SECONDARY, CONTENT_X + 4., 98., 160., 14., false);
                r.round(
                    CONTENT_X,
                    cy_off(NOTCH_STYLE_CARD_Y),
                    CONTENT_W,
                    OPT_ROW_H,
                    12.,
                    cf(CARD_BG),
                );
                draw_c_text(
                    7,
                    "Notch shape",
                    WHITE,
                    CONTENT_X + 14.,
                    NOTCH_STYLE_CARD_Y + 12.,
                    140.,
                    20.,
                    false,
                );
                const SHAPES: [(&str, u32); 2] = [("Notch", 0), ("Island", 1)];
                for i in 0..SHAPES.len() {
                    let pr = notch_style_pill_rect(i);
                    let bg = blend_color(
                        WIN_BG,
                        rgb(46, 46, 52),
                        sw.notch_style_hover[i].clamp(0., 1.),
                    );
                    r.round(pr.0, cy_off(pr.1), pr.2, pr.3, 12., cf(bg));
                }
                let sp0 = notch_style_pill_rect(0);
                let sp1 = notch_style_pill_rect(1);
                let sx = sp0.0 + sw.notch_style_t.clamp(0., 1.) * (sp1.0 - sp0.0);
                r.round(sx, cy_off(sp0.1), sp0.2, sp0.3, 12., cf(rgb(62, 62, 68)));
                for (i, &(lbl, val)) in SHAPES.iter().enumerate() {
                    let pr = notch_style_pill_rect(i);
                    let active = state.settings.notch_style == val;
                    let h = sw.notch_style_hover[i].clamp(0., 1.);
                    draw_c_text(
                        3,
                        lbl,
                        blend_color(SECONDARY, WHITE, if active { 1. } else { h }),
                        pr.0,
                        pr.1,
                        pr.2,
                        pr.3,
                        true,
                    );
                }
                draw_c_text(
                    3,
                    "BEHAVIOR",
                    SECONDARY,
                    CONTENT_X + 4.,
                    165.,
                    160.,
                    14.,
                    false,
                );
                r.round(
                    CONTENT_X,
                    cy_off(NOTCH_SWITCH_CARD_Y),
                    CONTENT_W,
                    NOTCH_SWITCH_COUNT as f64 * NOTCH_SWITCH_ROW_H,
                    12.,
                    cf(CARD_BG),
                );
                if sw.switch_hover.a > 0.001 && sw.switch_hover.w > 0. {
                    let sw_pressed = (HIT_SWITCH_BASE..HIT_SWITCH_BASE + NOTCH_SWITCH_COUNT as i32)
                        .contains(&sw.pressed);
                    let a = if sw_pressed { 0.14 } else { 0.08 }
                        * sw.switch_hover.a.clamp(0., 1.)
                        * content_a;
                    r.round_alpha(
                        sw.switch_hover.x,
                        cy_off(sw.switch_hover.y),
                        sw.switch_hover.w,
                        sw.switch_hover.h,
                        8.,
                        WHITE,
                        a,
                    );
                }
                for (k, &(title, sub)) in NOTCH_ROWS.iter().enumerate() {
                    let ry = NOTCH_SWITCH_CARD_Y + k as f64 * NOTCH_SWITCH_ROW_H;
                    draw_c_text(
                        7,
                        title,
                        WHITE,
                        CONTENT_X + 14.,
                        ry + 4.,
                        CONTENT_W - 74.,
                        17.,
                        false,
                    );
                    draw_c_text(
                        3,
                        sub,
                        SECONDARY,
                        CONTENT_X + 14.,
                        ry + 22.,
                        CONTENT_W - 74.,
                        15.,
                        false,
                    );
                    draw_c_switch(
                        CONTENT_X + CONTENT_W - 50.,
                        ry + (NOTCH_SWITCH_ROW_H - 20.) / 2.,
                        state.switch_t[k],
                    );
                    if k + 1 < NOTCH_SWITCH_COUNT {
                        r.round(
                            CONTENT_X + 14.,
                            cy_off(ry + NOTCH_SWITCH_ROW_H - 1.),
                            CONTENT_W - 14.,
                            1.,
                            0.,
                            cf(ROW_SEP),
                        );
                    }
                }
                draw_c_text(
                    3,
                    "Changes save automatically.",
                    TERTIARY,
                    CONTENT_X + 4.,
                    NOTCH_SWITCH_CARD_Y + NOTCH_SWITCH_COUNT as f64 * NOTCH_SWITCH_ROW_H + 8.,
                    CONTENT_W,
                    16.,
                    false,
                );
            }
            SettingsSection::General => {
                draw_c_text(0, "General", WHITE, CONTENT_X, 56., CONTENT_W, 22., false);
                draw_c_text(
                    3,
                    "Clock format, motion preference, startup, and shortcuts.",
                    SECONDARY,
                    CONTENT_X,
                    79.,
                    CONTENT_W,
                    16.,
                    false,
                );
                draw_c_text(
                    3,
                    "SYSTEM & DISPLAY",
                    SECONDARY,
                    CONTENT_X + 4.,
                    102.,
                    180.,
                    14.,
                    false,
                );
                r.round(
                    CONTENT_X,
                    cy_off(SWITCH_CARD_Y),
                    CONTENT_W,
                    4. * SWITCH_ROW_H,
                    12.,
                    cf(CARD_BG),
                );
                if sw.switch_hover.a > 0.001 && sw.switch_hover.w > 0. {
                    let sw_pressed = (HIT_SWITCH_BASE + NOTCH_SWITCH_COUNT as i32
                        ..HIT_SWITCH_BASE + SETTING_ROWS.len() as i32)
                        .contains(&sw.pressed);
                    let a = if sw_pressed { 0.14 } else { 0.08 }
                        * sw.switch_hover.a.clamp(0., 1.)
                        * content_a;
                    r.round_alpha(
                        sw.switch_hover.x,
                        cy_off(sw.switch_hover.y),
                        sw.switch_hover.w,
                        sw.switch_hover.h,
                        8.,
                        WHITE,
                        a,
                    );
                }
                for (k, &(title, sub)) in GENERAL_ROWS.iter().enumerate() {
                    let idx = NOTCH_SWITCH_COUNT + k;
                    let ry = SWITCH_CARD_Y + k as f64 * SWITCH_ROW_H;
                    draw_c_text(
                        7,
                        title,
                        WHITE,
                        CONTENT_X + 14.,
                        ry + 4.,
                        CONTENT_W - 74.,
                        17.,
                        false,
                    );
                    draw_c_text(
                        3,
                        sub,
                        SECONDARY,
                        CONTENT_X + 14.,
                        ry + 22.,
                        CONTENT_W - 74.,
                        15.,
                        false,
                    );
                    draw_c_switch(
                        CONTENT_X + CONTENT_W - 50.,
                        ry + (SWITCH_ROW_H - 20.) / 2.,
                        state.switch_t[idx],
                    );
                    r.round(
                        CONTENT_X + 14.,
                        cy_off(ry + SWITCH_ROW_H - 1.),
                        CONTENT_W - 14.,
                        1.,
                        0.,
                        cf(ROW_SEP),
                    );
                }
                let several = state.monitors.len() > 1;
                let dr = display_pill_rect();
                let text_w = dr.0 - (CONTENT_X + 14.) - 10.;
                draw_c_text(
                    7,
                    "Display",
                    WHITE,
                    CONTENT_X + 14.,
                    DISPLAY_ROW_Y + 4.,
                    text_w,
                    17.,
                    false,
                );
                draw_c_text(
                    3,
                    if several {
                        "Click to move the notch to another monitor"
                    } else {
                        "Connect another monitor to choose"
                    },
                    SECONDARY,
                    CONTENT_X + 14.,
                    DISPLAY_ROW_Y + 22.,
                    text_w,
                    15.,
                    false,
                );
                let d_h = if several {
                    sw.btn_hover[6].clamp(0., 1.)
                } else {
                    0.
                };
                let d_t = if sw.pressed == HIT_DISPLAY {
                    rgb(62, 62, 68)
                } else {
                    rgb(54, 54, 58)
                };
                r.round(
                    dr.0,
                    cy_off(dr.1),
                    dr.2,
                    dr.3,
                    8.,
                    cf(blend_color(rgb(42, 42, 46), d_t, d_h)),
                );
                draw_c_text(
                    3,
                    &monitor::label(&state.monitors, state.settings.monitor),
                    if several { WHITE } else { TERTIARY },
                    dr.0,
                    dr.1,
                    dr.2,
                    dr.3,
                    true,
                );
                draw_c_text(
                    3,
                    "SHORTCUTS",
                    SECONDARY,
                    CONTENT_X + 4.,
                    SHORTCUT_LABEL_Y,
                    160.,
                    14.,
                    false,
                );
                r.round(
                    CONTENT_X,
                    cy_off(SHORTCUT_CARD_Y),
                    CONTENT_W,
                    SHORTCUT_ROW_H,
                    12.,
                    cf(CARD_BG),
                );
                let has_hk = state.settings.minimal_hotkey.is_some();
                let (pill_r, clear_opt) = minimal_hotkey_rects(has_hk, sw.recording_hotkey);
                let text_w = (pill_r.0 - (CONTENT_X + 14.) - 10.).max(120.);
                draw_c_text(
                    7,
                    "Toggle Minimal mode",
                    WHITE,
                    CONTENT_X + 14.,
                    SHORTCUT_CARD_Y + 9.,
                    text_w,
                    18.,
                    false,
                );
                draw_c_text(
                    3,
                    "Global on/off shortcut",
                    SECONDARY,
                    CONTENT_X + 14.,
                    SHORTCUT_CARD_Y + 29.,
                    text_w,
                    16.,
                    false,
                );
                let pill_bg = if sw.recording_hotkey {
                    BLUE
                } else {
                    let p_h = sw.btn_hover[4].clamp(0., 1.);
                    let p_t = if sw.pressed == HIT_HOTKEY_MINIMAL {
                        rgb(62, 62, 68)
                    } else {
                        rgb(54, 54, 58)
                    };
                    blend_color(rgb(42, 42, 46), p_t, p_h)
                };
                r.round(
                    pill_r.0,
                    cy_off(pill_r.1),
                    pill_r.2,
                    pill_r.3,
                    8.,
                    cf(pill_bg),
                );
                let pill_text = if sw.recording_hotkey {
                    "Press keys...".to_string()
                } else if let Some(hk) = state.settings.minimal_hotkey {
                    hk.display_label()
                } else {
                    "Not set".to_string()
                };
                let pill_fg = if sw.recording_hotkey || has_hk {
                    WHITE
                } else {
                    TERTIARY
                };
                draw_c_text(
                    3,
                    &pill_text,
                    pill_fg,
                    pill_r.0 + 6.,
                    pill_r.1,
                    pill_r.2 - 12.,
                    pill_r.3,
                    true,
                );
                if let Some(clr) = clear_opt {
                    let c_h = sw.btn_hover[5].clamp(0., 1.);
                    let c_t = if sw.pressed == HIT_HOTKEY_CLEAR {
                        rgb(62, 62, 68)
                    } else {
                        rgb(54, 54, 58)
                    };
                    let c_bg = blend_color(rgb(42, 42, 46), c_t, c_h);
                    r.round(clr.0, cy_off(clr.1), clr.2, clr.3, 12., cf(c_bg));
                    draw_c_text(
                        3,
                        "×",
                        blend_color(SECONDARY, WHITE, c_h),
                        clr.0,
                        clr.1 - 0.5,
                        clr.2,
                        clr.3,
                        true,
                    );
                }
                let (footer_msg, footer_col) = if let Some(err) = sw.hotkey_error {
                    (err, WHITE)
                } else if sw.recording_hotkey {
                    (
                        "Press Ctrl or Alt + a key · Esc to cancel · Backspace to clear",
                        SECONDARY,
                    )
                } else if state.minimal_hotkey_conflict {
                    ("Shortcut is already in use by another app.", WHITE)
                } else {
                    ("Changes save automatically.", TERTIARY)
                };
                draw_c_text(
                    3,
                    footer_msg,
                    footer_col,
                    CONTENT_X + 4.,
                    SHORTCUT_CARD_Y + SHORTCUT_ROW_H + 10.,
                    CONTENT_W,
                    16.,
                    false,
                );
            }
            SettingsSection::Appearance => {
                draw_c_text(
                    0,
                    "Appearance",
                    WHITE,
                    CONTENT_X,
                    56.,
                    CONTENT_W,
                    22.,
                    false,
                );
                let appearance_sub = if state.settings.bg_style
                    == crate::settings::BG_STYLE_LIQUID_GLASS
                {
                    "Panel backdrop theme, frost blur, and opacity. Liquid Glass also styles the closed pill."
                } else {
                    "Panel backdrop theme, frost blur, and opacity. Closed notch stays pure black."
                };
                draw_c_text(
                    3,
                    appearance_sub,
                    SECONDARY,
                    CONTENT_X,
                    79.,
                    CONTENT_W,
                    16.,
                    false,
                );
                draw_c_text(
                    3,
                    "BACKGROUND STYLE",
                    SECONDARY,
                    CONTENT_X + 4.,
                    98.,
                    180.,
                    14.,
                    false,
                );
                r.round(
                    CONTENT_X,
                    cy_off(STYLE_CARD_Y),
                    CONTENT_W,
                    STYLE_CARD_H,
                    12.,
                    cf(CARD_BG),
                );
                // Smooth hover fills behind the gliding active style tile highlight
                for i in 0..BG_STYLE_COUNT {
                    let tr = style_tile_rect(i);
                    let h = sw.style_hover[i].clamp(0., 1.);
                    if h > 0.005 {
                        r.round_alpha(
                            tr.0,
                            cy_off(tr.1),
                            tr.2,
                            tr.3,
                            8.,
                            WHITE,
                            0.08 * h * content_a,
                        );
                    }
                }
                let tr0 = style_tile_rect(0);
                let tr_col1 = style_tile_rect(1);
                let tr_row1 = style_tile_rect(BG_STYLE_COLS);
                let style_x = tr0.0
                    + sw.style_col_t.clamp(0., (BG_STYLE_COLS - 1) as f64) * (tr_col1.0 - tr0.0);
                let style_y = tr0.1
                    + sw.style_row_t.clamp(0., (BG_STYLE_ROWS - 1) as f64) * (tr_row1.1 - tr0.1);
                r.round(
                    style_x,
                    cy_off(style_y),
                    tr0.2,
                    tr0.3,
                    8.,
                    cf(rgb(44, 44, 48)),
                );
                r.stroke_round(
                    style_x + 0.5,
                    cy_off(style_y) + 0.5,
                    tr0.2 - 1.,
                    tr0.3 - 1.,
                    8.,
                    1.4,
                    cf(BLUE),
                );
                for (i, &name) in BG_STYLE_NAMES.iter().enumerate() {
                    let tr = style_tile_rect(i);
                    let active = state.settings.bg_style == i as u32;
                    let h = sw.style_hover[i].clamp(0., 1.);
                    let sw_x = tr.0 + 7.;
                    let sw_y = cy_off(tr.1 + 7.);
                    r.round(sw_x, sw_y, 26., 22., 5., cf(BG_SWATCH_COLORS[i]));
                    if i as u32 == crate::settings::BG_STYLE_LIQUID_GLASS {
                        r.stroke_round(
                            sw_x + 0.5,
                            sw_y + 0.5,
                            25.,
                            21.,
                            5.,
                            1.1,
                            cf(rgb(170, 178, 192)),
                        );
                    }
                    draw_c_text(
                        3,
                        name,
                        blend_color(SECONDARY, WHITE, if active { 1. } else { h }),
                        tr.0 + 39.,
                        tr.1 + 10.,
                        tr.2 - 44.,
                        16.,
                        false,
                    );
                }

                let has_img = state.has_custom_image();
                let layout = appearance_layout(has_img, state.settings.bg_style);
                r.round(
                    CONTENT_X,
                    cy_off(OPT_CARD_Y),
                    CONTENT_W,
                    layout.total_h,
                    12.,
                    cf(CARD_BG),
                );

                if let Some(ry) = layout.image_row_y {
                    draw_c_text(
                        2,
                        "Custom image",
                        WHITE,
                        CONTENT_X + 14.,
                        ry + 12.,
                        160.,
                        20.,
                        false,
                    );
                    let (choose_r, reset_r) = image_button_rects(ry, has_img);
                    let c_target = if sw.pressed == HIT_BG_CHOOSE {
                        rgb(58, 58, 62)
                    } else {
                        rgb(52, 52, 56)
                    };
                    let c_bg =
                        blend_color(rgb(42, 42, 46), c_target, sw.btn_hover[0].clamp(0., 1.));
                    r.round(
                        choose_r.0,
                        cy_off(choose_r.1),
                        choose_r.2,
                        choose_r.3,
                        12.,
                        cf(c_bg),
                    );
                    draw_c_text(
                        3,
                        if has_img { "Change..." } else { "Choose..." },
                        WHITE,
                        choose_r.0,
                        choose_r.1,
                        choose_r.2,
                        choose_r.3,
                        true,
                    );
                    if let Some(rr) = reset_r {
                        let r_h = sw.btn_hover[1].clamp(0., 1.);
                        let r_target = if sw.pressed == HIT_BG_RESET {
                            rgb(58, 58, 62)
                        } else {
                            rgb(52, 52, 56)
                        };
                        let r_bg = blend_color(rgb(42, 42, 46), r_target, r_h);
                        r.round(rr.0, cy_off(rr.1), rr.2, rr.3, 12., cf(r_bg));
                        draw_c_text(
                            3,
                            "Reset",
                            blend_color(SECONDARY, WHITE, r_h),
                            rr.0,
                            rr.1,
                            rr.2,
                            rr.3,
                            true,
                        );
                    }
                    r.round(
                        CONTENT_X + 14.,
                        cy_off(ry + OPT_ROW_H - 1.),
                        CONTENT_W - 14.,
                        1.,
                        0.,
                        cf(ROW_SEP),
                    );
                }

                if let Some(ry) = layout.framing_row_y {
                    draw_c_text(
                        2,
                        "Framing",
                        WHITE,
                        CONTENT_X + 14.,
                        ry + 12.,
                        120.,
                        20.,
                        false,
                    );
                    const POS: [(&str, u32); 3] = [("Top", 1), ("Center", 0), ("Bottom", 2)];
                    for i in 0..POS.len() {
                        let pr = framing_pill_rect(ry, i);
                        let bg =
                            blend_color(WIN_BG, rgb(46, 46, 52), sw.framing_hover[i].clamp(0., 1.));
                        r.round(pr.0, cy_off(pr.1), pr.2, pr.3, 12., cf(bg));
                    }
                    let fp0 = framing_pill_rect(ry, 0);
                    let fp1 = framing_pill_rect(ry, 1);
                    let fx = fp0.0 + sw.framing_t.clamp(0., 2.) * (fp1.0 - fp0.0);
                    r.round(fx, cy_off(fp0.1), fp0.2, fp0.3, 12., cf(rgb(62, 62, 68)));
                    for (i, &(lbl, val)) in POS.iter().enumerate() {
                        let pr = framing_pill_rect(ry, i);
                        let active = state.settings.bg_pos == val;
                        let h = sw.framing_hover[i].clamp(0., 1.);
                        draw_c_text(
                            3,
                            lbl,
                            blend_color(SECONDARY, WHITE, if active { 1. } else { h }),
                            pr.0,
                            pr.1,
                            pr.2,
                            pr.3,
                            true,
                        );
                    }
                    r.round(
                        CONTENT_X + 14.,
                        cy_off(ry + OPT_ROW_H - 1.),
                        CONTENT_W - 14.,
                        1.,
                        0.,
                        cf(ROW_SEP),
                    );
                }

                if let Some(ry) = layout.blur_row_y {
                    draw_c_text(
                        2,
                        "Blur radius",
                        WHITE,
                        CONTENT_X + 14.,
                        ry + 8.,
                        140.,
                        18.,
                        false,
                    );
                    let min_blur = crate::settings::min_blur_for_style(state.settings.bg_style);
                    let blur_val = crate::settings::effective_bg_blur(
                        state.settings.bg_style,
                        state.settings.bg_blur,
                    );
                    let readout = if blur_val == 0 {
                        "None".to_string()
                    } else {
                        format!("{} px", blur_val)
                    };
                    draw_c_text(
                        3,
                        &readout,
                        SECONDARY,
                        CONTENT_X + CONTENT_W - 74.,
                        ry + 8.,
                        60.,
                        18.,
                        true,
                    );
                    let bt = sw.blur_th_t.clamp(0., 1.);
                    let th = 4. + 2. * bt;
                    let track_y = cy_off(ry + 36.);
                    let frac =
                        ((blur_val - min_blur) as f64 / (30 - min_blur) as f64).clamp(0., 1.);
                    let thumb_x = BLUR_TRACK_X0 + frac * (BLUR_TRACK_X1 - BLUR_TRACK_X0);
                    r.round(
                        BLUR_TRACK_X0,
                        track_y - th / 2.,
                        BLUR_TRACK_X1 - BLUR_TRACK_X0,
                        th,
                        th / 2.,
                        cf(rgb(52, 52, 55)),
                    );
                    if frac > 0.005 {
                        r.round(
                            BLUR_TRACK_X0,
                            track_y - th / 2.,
                            (thumb_x - BLUR_TRACK_X0).max(th),
                            th,
                            th / 2.,
                            cf(BLUE),
                        );
                    }
                    let knob = 14. + 2. * bt;
                    r.round(
                        thumb_x - knob / 2.,
                        track_y - knob / 2.,
                        knob,
                        knob,
                        knob / 2.,
                        cf(WHITE),
                    );
                    r.round(
                        CONTENT_X + 14.,
                        cy_off(ry + BLUR_ROW_H - 1.),
                        CONTENT_W - 14.,
                        1.,
                        0.,
                        cf(ROW_SEP),
                    );
                }

                // Opacity row (always present)
                let oy = layout.opacity_row_y;
                draw_c_text(
                    2,
                    "Opacity",
                    WHITE,
                    CONTENT_X + 14.,
                    oy + 12.,
                    110.,
                    20.,
                    false,
                );
                const OPS: [(u32, &str); 4] =
                    [(70, "70%"), (80, "80%"), (90, "90%"), (100, "100%")];
                for i in 0..OPS.len() {
                    let pr = opacity_pill_rect(oy, i);
                    let bg =
                        blend_color(WIN_BG, rgb(46, 46, 52), sw.opacity_hover[i].clamp(0., 1.));
                    r.round(pr.0, cy_off(pr.1), pr.2, pr.3, 12., cf(bg));
                }
                let op0 = opacity_pill_rect(oy, 0);
                let op1 = opacity_pill_rect(oy, 1);
                let ox = op0.0 + sw.opacity_t.clamp(0., 3.) * (op1.0 - op0.0);
                r.round(ox, cy_off(op0.1), op0.2, op0.3, 12., cf(rgb(62, 62, 68)));
                for (i, &(val, lbl)) in OPS.iter().enumerate() {
                    let pr = opacity_pill_rect(oy, i);
                    let active = state.settings.bg_opacity == val;
                    let h = sw.opacity_hover[i].clamp(0., 1.);
                    draw_c_text(
                        3,
                        lbl,
                        blend_color(SECONDARY, WHITE, if active { 1. } else { h }),
                        pr.0,
                        pr.1,
                        pr.2,
                        pr.3,
                        true,
                    );
                }
            }
            SettingsSection::Updates => {
                let u = &state.updater;
                draw_c_text(0, "Updates", WHITE, CONTENT_X, 56., CONTENT_W, 22., false);
                draw_c_text(
                    3,
                    "Keep Wisp up to date with the latest official releases.",
                    SECONDARY,
                    CONTENT_X,
                    79.,
                    CONTENT_W,
                    16.,
                    false,
                );
                let body_y = UPD_CARD_Y + UPD_AUTO_H;
                let downloading = u.phase == updater::Phase::Downloading;
                let notes_len = if !downloading {
                    if let Some(rel) = u.release.as_ref() {
                        let mut cache = sw.notes_cache.borrow_mut();
                        if cache.0 != rel.notes {
                            cache.0 = rel.notes.clone();
                            cache.1 = update_note_lines(&rel.notes)
                                .into_iter()
                                .take(UPD_NOTE_LINES)
                                .collect();
                        }
                        cache.1.len()
                    } else {
                        0
                    }
                } else {
                    0
                };
                let (card1_h, log_card_y) = updates_card_heights(downloading, notes_len);

                r.round(
                    CONTENT_X,
                    cy_off(UPD_CARD_Y),
                    CONTENT_W,
                    card1_h,
                    12.,
                    cf(CARD_BG),
                );
                if sw.switch_hover.a > 0.001 && sw.switch_hover.w > 0. {
                    let a = if sw.pressed == HIT_UPD_AUTO {
                        0.14
                    } else {
                        0.08
                    } * sw.switch_hover.a.clamp(0., 1.)
                        * content_a;
                    r.round_alpha(
                        sw.switch_hover.x,
                        cy_off(sw.switch_hover.y),
                        sw.switch_hover.w,
                        sw.switch_hover.h,
                        8.,
                        WHITE,
                        a,
                    );
                }
                draw_c_text(
                    7,
                    "Check automatically",
                    WHITE,
                    CONTENT_X + 14.,
                    UPD_CARD_Y + 8.,
                    CONTENT_W - 74.,
                    18.,
                    false,
                );
                draw_c_text(
                    3,
                    "Check once daily on startup (nothing installs automatically)",
                    SECONDARY,
                    CONTENT_X + 14.,
                    UPD_CARD_Y + 28.,
                    CONTENT_W - 74.,
                    16.,
                    false,
                );
                draw_c_switch(
                    CONTENT_X + CONTENT_W - 50.,
                    UPD_CARD_Y + (UPD_AUTO_H - 20.) / 2.,
                    sw.auto_switch_t,
                );
                r.round(
                    CONTENT_X + 14.,
                    cy_off(UPD_CARD_Y + UPD_AUTO_H - 1.),
                    CONTENT_W - 14.,
                    1.,
                    0.,
                    cf(ROW_SEP),
                );

                // Row 2: Status + Current version on left, primary action button on right
                let status_w = UPD_ACTION_X - (CONTENT_X + 14.) - 10.;
                draw_c_text(
                    7,
                    &u.status,
                    WHITE,
                    CONTENT_X + 14.,
                    body_y + 11.,
                    status_w,
                    18.,
                    false,
                );
                draw_c_text(
                    3,
                    concat!("Current version: Wisp ", env!("CARGO_PKG_VERSION")),
                    SECONDARY,
                    CONTENT_X + 14.,
                    body_y + 31.,
                    status_w,
                    16.,
                    false,
                );
                let action_lbl = match u.phase {
                    updater::Phase::Checking => "Checking...",
                    updater::Phase::Downloading => "Downloading...",
                    updater::Phase::Ready => "Restart & update",
                    updater::Phase::Available => "Update now",
                    updater::Phase::Error if u.release.is_some() => "Retry update",
                    _ => "Check for updates",
                };
                let enabled = u.action_enabled();
                let act_h = sw.btn_hover[2].clamp(0., 1.);
                let act_bg = if !enabled {
                    rgb(45, 45, 48)
                } else if sw.pressed == HIT_UPD_ACTION {
                    blend_color(BLUE, rgb(0, 0, 0), 0.18)
                } else {
                    blend_color(BLUE, rgb(32, 150, 255), act_h * 0.7)
                };
                r.round(
                    UPD_ACTION_X,
                    cy_off(UPD_ACTION_Y),
                    UPD_ACTION_W,
                    UPD_ACTION_H,
                    UPD_ACTION_H / 2.,
                    cf(act_bg),
                );
                draw_c_text(
                    2,
                    action_lbl,
                    if enabled { WHITE } else { SECONDARY },
                    UPD_ACTION_X,
                    UPD_ACTION_Y,
                    UPD_ACTION_W,
                    UPD_ACTION_H,
                    true,
                );

                // Optional Row 3: Download progress + Cancel OR release notes
                let extra_y = body_y + UPD_STATUS_H;
                if downloading {
                    r.round(
                        CONTENT_X + 14.,
                        cy_off(extra_y - 1.),
                        CONTENT_W - 14.,
                        1.,
                        0.,
                        cf(ROW_SEP),
                    );
                    let frac = if u.progress.1 > 0 {
                        (u.progress.0 as f64 / u.progress.1 as f64).clamp(0., 1.)
                    } else {
                        0.
                    };
                    let bar_w = UPD_CANCEL_X - (CONTENT_X + 14.) - 58.;
                    r.round(
                        CONTENT_X + 14.,
                        cy_off(extra_y + 19.),
                        bar_w,
                        4.,
                        2.,
                        cf(rgb(44, 44, 48)),
                    );
                    if frac > 0.005 {
                        r.round(
                            CONTENT_X + 14.,
                            cy_off(extra_y + 19.),
                            bar_w * frac,
                            4.,
                            2.,
                            cf(BLUE),
                        );
                    }
                    draw_c_text(
                        3,
                        &format!("{:.0}%", frac * 100.),
                        SECONDARY,
                        CONTENT_X + 14. + bar_w + 6.,
                        extra_y + 13.,
                        44.,
                        16.,
                        true,
                    );
                    let cancel_target = if sw.pressed == HIT_UPD_CANCEL {
                        rgb(56, 56, 62)
                    } else {
                        rgb(46, 46, 52)
                    };
                    let cancel_bg = blend_color(
                        rgb(36, 36, 40),
                        cancel_target,
                        sw.btn_hover[3].clamp(0., 1.),
                    );
                    r.round(
                        UPD_CANCEL_X,
                        cy_off(UPD_CANCEL_Y),
                        UPD_CANCEL_W,
                        UPD_CANCEL_H,
                        UPD_CANCEL_H / 2.,
                        cf(cancel_bg),
                    );
                    draw_c_text(
                        2,
                        "Cancel",
                        WHITE,
                        UPD_CANCEL_X,
                        UPD_CANCEL_Y,
                        UPD_CANCEL_W,
                        UPD_CANCEL_H,
                        true,
                    );
                } else if notes_len > 0 {
                    r.round(
                        CONTENT_X + 14.,
                        cy_off(extra_y - 1.),
                        CONTENT_W - 14.,
                        1.,
                        0.,
                        cf(ROW_SEP),
                    );
                    let cache = sw.notes_cache.borrow();
                    for (i, line) in cache.1.iter().enumerate() {
                        draw_c_text(
                            3,
                            line,
                            SECONDARY,
                            CONTENT_X + 14.,
                            extra_y + 9. + i as f64 * 16.,
                            CONTENT_W - 28.,
                            16.,
                            false,
                        );
                    }
                }

                // Card 2: Troubleshooting log info (non-interactive)
                r.round(
                    CONTENT_X,
                    cy_off(log_card_y),
                    CONTENT_W,
                    UPD_LOG_CARD_H,
                    12.,
                    cf(CARD_BG),
                );
                draw_c_text(
                    7,
                    "Troubleshooting log",
                    WHITE,
                    CONTENT_X + 14.,
                    log_card_y + 9.,
                    260.,
                    18.,
                    false,
                );
                draw_c_text(
                    3,
                    "%APPDATA%\\Wisp\\wisp.log (stays local)",
                    SECONDARY,
                    CONTENT_X + 14.,
                    log_card_y + 29.,
                    300.,
                    16.,
                    false,
                );
                draw_c_text(
                    3,
                    "Local only",
                    TERTIARY,
                    CONTENT_X + CONTENT_W - 80.,
                    log_card_y + 18.,
                    66.,
                    18.,
                    true,
                );
            }
        }

        // Subtle outer border hairline so dark window reads cleanly on dark wallpapers
        r.stroke_round(
            0.5,
            0.5,
            SET_WIN_W - 1.,
            SET_WIN_H - 1.,
            14.,
            1.,
            rgb(42, 42, 46),
        );
        r.flush();

        let open_a = sw.open_t.clamp(0., 1.);
        let slide_px = ((1. - open_a) * 10. * scale).round() as i32;
        let dst = if open_a >= 0.999 {
            let mut wr = Rect::default();
            GetWindowRect(sw.hwnd, &mut wr);
            Point {
                x: wr.left,
                y: wr.top,
            }
        } else if let Some((bx, by)) = sw.pos {
            Point {
                x: bx,
                y: by - slide_px,
            }
        } else {
            let mut wr = Rect::default();
            GetWindowRect(sw.hwnd, &mut wr);
            Point {
                x: wr.left,
                y: wr.top - slide_px,
            }
        };
        let size = Size {
            x: sw.w_px,
            y: sw.h_px,
        };
        let src = Point { x: 0, y: 0 };
        let blend = Blend {
            op: 0,
            flags: 0,
            alpha: (open_a * 255.).round() as u8,
            format: 1,
        };
        UpdateLayeredWindow(sw.hwnd, null_mut(), &dst, &size, sw.dc, &src, 0, &blend, 2);
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        unsafe {
            self.destroy();
        }
    }
}

unsafe fn blit_premul_icon(
    dst: *mut u32,
    dst_stride: usize,
    dst_h: i32,
    icon: &[u32],
    icon_size: i32,
    dst_x: i32,
    dst_y: i32,
) {
    for sy in 0..icon_size {
        let dy = dst_y + sy;
        if dy < 0 || dy >= dst_h {
            continue;
        }
        for sx in 0..icon_size {
            let dx = dst_x + sx;
            if dx < 0 || dx >= dst_stride as i32 {
                continue;
            }
            let src = icon[(sy * icon_size + sx) as usize];
            let sa = src >> 24;
            if sa == 0 {
                continue;
            }
            let idx = dy as usize * dst_stride + dx as usize;
            if sa == 255 {
                *dst.add(idx) = src;
            } else {
                let bg = *dst.add(idx);
                let inv = 255 - sa;
                let out_b = (src & 0xff) + (((bg & 0xff) * inv + 127) / 255);
                let out_g = ((src >> 8) & 0xff) + ((((bg >> 8) & 0xff) * inv + 127) / 255);
                let out_r = ((src >> 16) & 0xff) + ((((bg >> 16) & 0xff) * inv + 127) / 255);
                let out_a = sa + (((bg >> 24) * inv + 127) / 255);
                *dst.add(idx) = (out_a.min(255) << 24)
                    | (out_r.min(255) << 16)
                    | (out_g.min(255) << 8)
                    | out_b.min(255);
            }
        }
    }
}

unsafe fn draw_sidebar_icon(r: &render::Renderer, idx: usize, x: f64, y: f64, color: u32) {
    match idx {
        // 0: Notch pill icon
        0 => {
            r.stroke_round(x + 1., y + 4., 14., 8., 4., 1.5, color);
            r.ellipse(x + 11.5, y + 8., 1.4, 1.4, color);
        }
        // 1: General sliders icon
        1 => {
            r.stroke(&[(x + 2., y + 5.), (x + 14., y + 5.)], false, 1.4, color);
            r.ellipse(x + 6., y + 5., 2., 2., color);
            r.stroke(&[(x + 2., y + 11.), (x + 14., y + 11.)], false, 1.4, color);
            r.ellipse(x + 10., y + 11., 2., 2., color);
        }
        // 2: Appearance half-circle contrast icon
        2 => {
            r.stroke_ellipse(x + 8., y + 8., 6., 6., 1.5, color);
            r.ring(x + 8., y + 8., 5.2, 5.2, -90., 180., color);
        }
        // 3: Updates upward arrow in circle
        _ => {
            r.stroke_ellipse(x + 8., y + 8., 6., 6., 1.4, color);
            r.stroke(&[(x + 8., y + 11.), (x + 8., y + 5.)], false, 1.4, color);
            r.stroke(
                &[(x + 5.5, y + 7.5), (x + 8., y + 5.), (x + 10.5, y + 7.5)],
                false,
                1.4,
                color,
            );
        }
    }
}

unsafe extern "system" fn settings_proc(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize {
    let ptr = GetWindowLongPtrW(hwnd, -21) as *mut State;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let s = &mut *ptr;
    match msg {
        0x0010 => {
            // WM_CLOSE -> hide instead of quitting Wisp
            if s.modal_dialog_open {
                return 0;
            }
            SettingsWindow::hide_with_motion(s);
            if !s.main_hwnd.is_null() {
                InvalidateRect(s.main_hwnd, std::ptr::null(), 0);
            }
            0
        }
        0x000F => {
            let mut ps: Paint = std::mem::zeroed();
            BeginPaint(hwnd, &mut ps);
            SettingsWindow::paint(s);
            EndPaint(hwnd, &ps);
            0
        }
        0x0232 => {
            // WM_EXITSIZEMOVE -> remember dragged position
            let mut r = Rect::default();
            if GetWindowRect(hwnd, &mut r) != 0 {
                s.settings_win.pos = Some((r.left, r.top));
            }
            0
        }
        0x0006 => {
            // WM_ACTIVATE: cancel active hotkey recording when window loses focus
            if (w & 0xffff) == 0 && s.settings_win.recording_hotkey {
                SettingsWindow::cancel_hotkey_recording(s);
            }
            DefWindowProcW(hwnd, msg, w, l)
        }
        0x0106 => {
            // WM_SYSCHAR: custom borderless popup has no Win32 menu bar; suppress default beep
            // and Alt+Space SC_KEYMENU (Alt+F4 uses WM_SYSKEYDOWN, not WM_SYSCHAR).
            0
        }
        0x0105 => {
            // WM_SYSKEYUP: while recording, prevent bare Alt release from entering menu mode.
            if s.settings_win.recording_hotkey {
                0
            } else {
                DefWindowProcW(hwnd, msg, w, l)
            }
        }
        0x0100 | 0x0104 => {
            // WM_KEYDOWN / WM_SYSKEYDOWN: capture shortcut while recording, otherwise Esc hides Settings
            if s.settings_win.recording_hotkey {
                if s.modal_dialog_open {
                    return 0;
                }
                let mut mods = 0u32;
                if GetKeyState(0x11) < 0 {
                    mods |= settings::MOD_CONTROL;
                }
                if GetKeyState(0x12) < 0 {
                    mods |= settings::MOD_ALT;
                }
                if GetKeyState(0x10) < 0 {
                    mods |= settings::MOD_SHIFT;
                }
                if GetKeyState(0x5B) < 0 || GetKeyState(0x5C) < 0 {
                    mods |= settings::MOD_WIN;
                }
                SettingsWindow::handle_record_key(s, mods, w as u32);
                return 0;
            }
            if msg == 0x0100 && w == 0x1B {
                if s.modal_dialog_open {
                    return 0;
                }
                SettingsWindow::hide_with_motion(s);
                if !s.main_hwnd.is_null() {
                    InvalidateRect(s.main_hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, w, l)
        }
        0x0200 => {
            if !s.settings_win.open || s.modal_dialog_open {
                return 0;
            }
            let mut tracking = MouseTracking {
                size: size_of::<MouseTracking>() as u32,
                flags: 2,
                hwnd,
                hover_time: 0,
            };
            TrackMouseEvent(&mut tracking);
            let x = (l as i16) as f64 / s.scale;
            let y = ((l >> 16) as i16) as f64 / s.scale;
            if s.settings_win.blur_drag {
                let next = blur_from_x(x, s.settings.bg_style);
                if s.settings.bg_blur != next {
                    s.settings.bg_blur = next;
                    s.apply_settings();
                    s.wake_motion();
                    if !s.main_hwnd.is_null() {
                        InvalidateRect(s.main_hwnd, std::ptr::null(), 0);
                    }
                    s.settings_win.request_paint();
                }
                return 0;
            }
            let hit = hit_test(SettingsWindow::hit_context(s), x, y);
            if s.settings_win.hover != hit {
                s.settings_win.hover = hit;
                s.wake_motion();
                s.settings_win.request_paint();
            }
            0
        }
        0x02A3 => {
            let mut changed = false;
            if s.settings_win.hover != HIT_NONE {
                s.settings_win.hover = HIT_NONE;
                changed = true;
            }
            if !s.settings_win.blur_drag && s.settings_win.pressed != HIT_NONE {
                s.settings_win.pressed = HIT_NONE;
                changed = true;
            }
            if changed {
                s.wake_motion();
                s.settings_win.request_paint();
            }
            0
        }
        0x0201 => {
            if !s.settings_win.open || s.modal_dialog_open {
                return 0;
            }
            let x = (l as i16) as f64 / s.scale;
            let y = ((l >> 16) as i16) as f64 / s.scale;
            let hit = hit_test(SettingsWindow::hit_context(s), x, y);
            if s.settings_win.recording_hotkey && hit != HIT_HOTKEY_MINIMAL {
                SettingsWindow::cancel_hotkey_recording(s);
            }
            if hit == HIT_TITLEBAR {
                ReleaseCapture();
                SendMessageW(hwnd, 0x00A1, 2, 0);
                return 0;
            }
            if hit == HIT_BG_BLUR {
                s.settings_win.blur_drag = true;
                s.settings_win.pressed = HIT_BG_BLUR;
                SetCapture(hwnd);
                s.settings.bg_blur = blur_from_x(x, s.settings.bg_style);
                s.apply_settings();
                s.wake_motion();
                if !s.main_hwnd.is_null() {
                    InvalidateRect(s.main_hwnd, std::ptr::null(), 0);
                }
                s.settings_win.request_paint();
                return 0;
            }
            s.settings_win.pressed = hit;
            if hit != HIT_NONE {
                SetCapture(hwnd);
                s.wake_motion();
            }
            s.settings_win.request_paint();
            0
        }
        0x0202 => {
            if s.modal_dialog_open {
                if s.settings_win.blur_drag || s.settings_win.pressed != HIT_NONE {
                    s.settings_win.blur_drag = false;
                    s.settings_win.pressed = HIT_NONE;
                    ReleaseCapture();
                    s.wake_motion();
                    if s.settings_win.is_open() {
                        s.settings_win.request_paint();
                    }
                }
                return 0;
            }
            if !s.settings_win.open && !s.settings_win.blur_drag {
                return 0;
            }
            let x = (l as i16) as f64 / s.scale;
            let y = ((l >> 16) as i16) as f64 / s.scale;
            let hit = hit_test(SettingsWindow::hit_context(s), x, y);
            if s.settings_win.blur_drag {
                s.settings_win.blur_drag = false;
                s.settings_win.pressed = HIT_NONE;
                s.settings_win.hover = hit;
                ReleaseCapture();
                if s.has_custom_image() && s.settings.bg_style == 4 {
                    s.reload_custom_bg();
                }
                s.apply_settings();
                if !s.smoke {
                    s.settings.save();
                }
                s.wake_motion();
                if !s.main_hwnd.is_null() {
                    InvalidateRect(s.main_hwnd, std::ptr::null(), 0);
                }
                s.settings_win.request_paint();
                return 0;
            }
            let prev_hover = s.settings_win.hover;
            let pressed = std::mem::replace(&mut s.settings_win.pressed, HIT_NONE);
            s.settings_win.hover = hit;
            if pressed != HIT_NONE {
                ReleaseCapture();
            }
            if pressed != HIT_NONE || prev_hover != hit {
                s.wake_motion();
            }
            if hit != HIT_NONE && hit == pressed {
                SettingsWindow::handle_click(s, hit);
            } else if s.settings_win.is_open() {
                s.settings_win.request_paint();
            }
            0
        }
        0x0215 => {
            // WM_CAPTURECHANGED: clean up blur drag or button press if capture was stolen
            if s.settings_win.blur_drag {
                s.settings_win.blur_drag = false;
                s.settings_win.pressed = HIT_NONE;
                s.settings_win.hover = HIT_NONE;
                if s.has_custom_image() && s.settings.bg_style == 4 {
                    s.reload_custom_bg();
                }
                s.apply_settings();
                if !s.smoke {
                    s.settings.save();
                }
                s.wake_motion();
                if !s.main_hwnd.is_null() {
                    InvalidateRect(s.main_hwnd, std::ptr::null(), 0);
                }
                s.settings_win.request_paint();
            } else if s.settings_win.pressed != HIT_NONE || s.settings_win.hover != HIT_NONE {
                s.settings_win.pressed = HIT_NONE;
                s.settings_win.hover = HIT_NONE;
                s.wake_motion();
                if s.settings_win.is_open() {
                    s.settings_win.request_paint();
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub const SET_WIN_W: f64 = 620.;
pub const SET_WIN_H: f64 = 420.;
pub const TITLE_H: f64 = 40.;
pub const SIDEBAR_W: f64 = 168.;
pub const CONTENT_X: f64 = 188.;
pub const CONTENT_W: f64 = 412.;

pub const CLOSE_X: f64 = 584.;
pub const CLOSE_Y: f64 = 8.;
pub const CLOSE_SIZE: f64 = 24.;

pub const NAV_X: f64 = 10.;
pub const NAV_W: f64 = 148.;
pub const NAV_Y0: f64 = 50.;
pub const NAV_H: f64 = 34.;
pub const NAV_STEP: f64 = 38.;

pub const QUIT_X: f64 = 12.;
pub const QUIT_Y: f64 = 376.;
pub const QUIT_W: f64 = 144.;
pub const QUIT_H: f64 = 30.;

pub const SWITCH_CARD_Y: f64 = 120.;
pub const SWITCH_ROW_H: f64 = 42.;
pub const DISPLAY_ROW_Y: f64 = SWITCH_CARD_Y + 3. * SWITCH_ROW_H;
pub const SHORTCUT_LABEL_Y: f64 = 298.;
pub const SHORTCUT_CARD_Y: f64 = 316.;
pub const SHORTCUT_ROW_H: f64 = 54.;
pub const NOTCH_STYLE_CARD_Y: f64 = 114.;
pub const NOTCH_SWITCH_CARD_Y: f64 = 180.;
pub const NOTCH_SWITCH_ROW_H: f64 = 42.;

pub const STYLE_CARD_Y: f64 = 114.;
pub const STYLE_TILE_PAD: f64 = 8.;
pub const STYLE_TILE_GAP: f64 = 6.;
pub const STYLE_TILE_H: f64 = 36.;
pub const STYLE_CARD_H: f64 = 2. * STYLE_TILE_PAD
    + BG_STYLE_ROWS as f64 * STYLE_TILE_H
    + (BG_STYLE_ROWS - 1) as f64 * STYLE_TILE_GAP;

pub const OPT_CARD_Y: f64 = STYLE_CARD_Y + STYLE_CARD_H + 10.;
pub const OPT_ROW_H: f64 = 44.;
pub const BLUR_ROW_H: f64 = 54.;
pub const BLUR_TRACK_X0: f64 = CONTENT_X + 14.;
pub const BLUR_TRACK_X1: f64 = CONTENT_X + CONTENT_W - 14.;

pub const TEXT_DRAW_FLAGS: u32 = 0x20 | 0x4 | 0x0800 | 0x8000;

pub const UPD_CARD_Y: f64 = 114.;
pub const UPD_AUTO_H: f64 = 52.;
pub const UPD_STATUS_H: f64 = 58.;
pub const UPD_NOTE_LINES: usize = 4;
pub const UPD_ACTION_W: f64 = 142.;
pub const UPD_ACTION_H: f64 = 28.;
pub const UPD_ACTION_X: f64 = CONTENT_X + CONTENT_W - 14. - UPD_ACTION_W;
pub const UPD_ACTION_Y: f64 = UPD_CARD_Y + UPD_AUTO_H + (UPD_STATUS_H - UPD_ACTION_H) / 2.;
pub const UPD_CANCEL_W: f64 = 80.;
pub const UPD_CANCEL_H: f64 = 26.;
pub const UPD_CANCEL_X: f64 = CONTENT_X + CONTENT_W - 14. - UPD_CANCEL_W;
pub const UPD_CANCEL_Y: f64 = UPD_CARD_Y + UPD_AUTO_H + UPD_STATUS_H + 8.;
pub const UPD_LOG_CARD_H: f64 = 54.;

pub fn updates_card_heights(downloading: bool, note_lines: usize) -> (f64, f64) {
    let extra = if downloading {
        42.
    } else if note_lines > 0 {
        18. + (note_lines.min(UPD_NOTE_LINES) as f64) * 16.
    } else {
        0.
    };
    let card1_h = UPD_AUTO_H + UPD_STATUS_H + extra;
    let log_card_y = UPD_CARD_Y + card1_h + 12.;
    (card1_h, log_card_y)
}

pub const HIT_NONE: i32 = -1;
pub const HIT_TITLEBAR: i32 = 1;
pub const HIT_CLOSE: i32 = 2;
pub const HIT_SWITCH_BASE: i32 = 5000;
pub const HIT_NOTCH_STYLE_BASE: i32 = 5050;
pub const HIT_NAV_BASE: i32 = 5100;
pub const HIT_QUIT: i32 = 5200;
pub const HIT_BG_STYLE_BASE: i32 = 5300;
pub const HIT_BG_OPACITY_BASE: i32 = 5310;
pub const HIT_BG_CHOOSE: i32 = 5320;
pub const HIT_BG_RESET: i32 = 5321;
pub const HIT_BG_POS_BASE: i32 = 5330;
pub const HIT_BG_BLUR: i32 = 5340;
pub const HIT_UPD_ACTION: i32 = 5400;
pub const HIT_UPD_AUTO: i32 = 5401;
pub const HIT_UPD_CANCEL: i32 = 5402;
pub const HIT_HOTKEY_MINIMAL: i32 = 5500;
pub const HIT_HOTKEY_CLEAR: i32 = 5501;
pub const HIT_DISPLAY: i32 = 5510;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsSection {
    Notch = 0,
    General = 1,
    Appearance = 2,
    Updates = 3,
}

impl SettingsSection {
    pub fn from_index(i: usize) -> Self {
        match i {
            0 => Self::Notch,
            1 => Self::General,
            2 => Self::Appearance,
            _ => Self::Updates,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HitContext {
    pub section: SettingsSection,
    pub has_custom_image: bool,
    pub bg_style: u32,
    pub update_action_enabled: bool,
    pub update_downloading: bool,
    pub has_minimal_hotkey: bool,
    pub recording_hotkey: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct AppearanceLayout {
    pub image_row_y: Option<f64>,
    pub framing_row_y: Option<f64>,
    pub blur_row_y: Option<f64>,
    pub opacity_row_y: f64,
    pub total_h: f64,
}

pub fn appearance_layout(has_custom_image: bool, bg_style: u32) -> AppearanceLayout {
    let mut y = OPT_CARD_Y;
    let image_row_y = if bg_style == 4 || has_custom_image {
        let cur = y;
        y += OPT_ROW_H;
        Some(cur)
    } else {
        None
    };
    let framing_row_y = if bg_style == 4 {
        let cur = y;
        y += OPT_ROW_H;
        Some(cur)
    } else {
        None
    };
    let blur_row_y = if bg_style != 3 {
        let cur = y;
        y += BLUR_ROW_H;
        Some(cur)
    } else {
        None
    };
    let opacity_row_y = y;
    y += OPT_ROW_H;
    AppearanceLayout {
        image_row_y,
        framing_row_y,
        blur_row_y,
        opacity_row_y,
        total_h: y - OPT_CARD_Y,
    }
}

pub fn style_tile_rect(i: usize) -> (f64, f64, f64, f64) {
    let col = i % BG_STYLE_COLS;
    let row = i / BG_STYLE_COLS;
    let tile_w = (CONTENT_W - 2. * STYLE_TILE_PAD - (BG_STYLE_COLS - 1) as f64 * STYLE_TILE_GAP)
        / BG_STYLE_COLS as f64;
    let x = CONTENT_X + STYLE_TILE_PAD + col as f64 * (tile_w + STYLE_TILE_GAP);
    let y = STYLE_CARD_Y + STYLE_TILE_PAD + row as f64 * (STYLE_TILE_H + STYLE_TILE_GAP);
    (x, y, tile_w, STYLE_TILE_H)
}

pub fn opacity_pill_rect(row_y: f64, i: usize) -> (f64, f64, f64, f64) {
    let start_x = CONTENT_X + CONTENT_W - 14. - 4. * 52. - 3. * 4.;
    (start_x + i as f64 * 56., row_y + 10., 52., 24.)
}

pub fn notch_style_pill_rect(i: usize) -> (f64, f64, f64, f64) {
    let start_x = CONTENT_X + CONTENT_W - 14. - 2. * 66. - 4.;
    (start_x + i as f64 * 70., NOTCH_STYLE_CARD_Y + 10., 66., 24.)
}

pub fn framing_pill_rect(row_y: f64, i: usize) -> (f64, f64, f64, f64) {
    let start_x = CONTENT_X + CONTENT_W - 14. - 3. * 58. - 2. * 4.;
    (start_x + i as f64 * 62., row_y + 10., 58., 24.)
}

pub fn image_button_rects(
    row_y: f64,
    has_custom_image: bool,
) -> ((f64, f64, f64, f64), Option<(f64, f64, f64, f64)>) {
    let right = CONTENT_X + CONTENT_W - 14.;
    if has_custom_image {
        let reset = (right - 56., row_y + 10., 56., 24.);
        let choose = (reset.0 - 6. - 74., row_y + 10., 74., 24.);
        (choose, Some(reset))
    } else {
        let choose = (right - 74., row_y + 10., 74., 24.);
        (choose, None)
    }
}

pub fn display_pill_rect() -> (f64, f64, f64, f64) {
    let right = CONTENT_X + CONTENT_W - 14.;
    (right - 134., DISPLAY_ROW_Y + 8., 134., 26.)
}

pub fn minimal_hotkey_rects(
    has_hotkey: bool,
    recording: bool,
) -> ((f64, f64, f64, f64), Option<(f64, f64, f64, f64)>) {
    let right = CONTENT_X + CONTENT_W - 14.;
    let pill_y = SHORTCUT_CARD_Y + (SHORTCUT_ROW_H - 28.) / 2.;
    let clear_y = SHORTCUT_CARD_Y + (SHORTCUT_ROW_H - 24.) / 2.;
    if has_hotkey && !recording {
        let clear = (right - 24., clear_y, 24., 24.);
        let pill = (clear.0 - 6. - 134., pill_y, 134., 28.);
        (pill, Some(clear))
    } else {
        let pill = (right - 134., pill_y, 134., 28.);
        (pill, None)
    }
}

fn in_rect(x: f64, y: f64, r: (f64, f64, f64, f64)) -> bool {
    (r.0..r.0 + r.2).contains(&x) && (r.1..r.1 + r.3).contains(&y)
}

pub fn hit_test(ctx: HitContext, x: f64, y: f64) -> i32 {
    if !(0. ..SET_WIN_W).contains(&x) || !(0. ..SET_WIN_H).contains(&y) {
        return HIT_NONE;
    }
    // Titlebar
    if y < TITLE_H {
        if in_rect(x, y, (CLOSE_X, CLOSE_Y, CLOSE_SIZE, CLOSE_SIZE)) {
            return HIT_CLOSE;
        }
        return HIT_TITLEBAR;
    }
    // Left sidebar
    if x < SIDEBAR_W {
        for i in 0..4 {
            let ny = NAV_Y0 + i as f64 * NAV_STEP;
            if in_rect(x, y, (NAV_X, ny, NAV_W, NAV_H)) {
                return HIT_NAV_BASE + i as i32;
            }
        }
        if in_rect(x, y, (QUIT_X, QUIT_Y, QUIT_W, QUIT_H)) {
            return HIT_QUIT;
        }
        return HIT_NONE;
    }
    // Right content pane
    match ctx.section {
        SettingsSection::Notch => {
            for i in 0..2 {
                if in_rect(x, y, notch_style_pill_rect(i)) {
                    return HIT_NOTCH_STYLE_BASE + i as i32;
                }
            }
            for k in 0..NOTCH_SWITCH_COUNT {
                let ry = NOTCH_SWITCH_CARD_Y + k as f64 * NOTCH_SWITCH_ROW_H;
                if in_rect(x, y, (CONTENT_X, ry, CONTENT_W, NOTCH_SWITCH_ROW_H)) {
                    return HIT_SWITCH_BASE + k as i32;
                }
            }
            HIT_NONE
        }
        SettingsSection::General => {
            for k in 0..GENERAL_ROWS.len() {
                let ry = SWITCH_CARD_Y + k as f64 * SWITCH_ROW_H;
                if in_rect(x, y, (CONTENT_X, ry, CONTENT_W, SWITCH_ROW_H)) {
                    return HIT_SWITCH_BASE + NOTCH_SWITCH_COUNT as i32 + k as i32;
                }
            }
            if in_rect(x, y, display_pill_rect()) {
                return HIT_DISPLAY;
            }
            let (pill_r, clear_opt) =
                minimal_hotkey_rects(ctx.has_minimal_hotkey, ctx.recording_hotkey);
            if in_rect(x, y, pill_r) {
                return HIT_HOTKEY_MINIMAL;
            }
            if let Some(clr) = clear_opt {
                if in_rect(x, y, clr) {
                    return HIT_HOTKEY_CLEAR;
                }
            }
            HIT_NONE
        }
        SettingsSection::Appearance => {
            for i in 0..BG_STYLE_COUNT {
                if in_rect(x, y, style_tile_rect(i)) {
                    return HIT_BG_STYLE_BASE + i as i32;
                }
            }
            let layout = appearance_layout(ctx.has_custom_image, ctx.bg_style);
            if let Some(ry) = layout.image_row_y {
                let (choose_r, reset_r) = image_button_rects(ry, ctx.has_custom_image);
                if in_rect(x, y, choose_r) {
                    return HIT_BG_CHOOSE;
                }
                if let Some(rr) = reset_r {
                    if in_rect(x, y, rr) {
                        return HIT_BG_RESET;
                    }
                }
            }
            if let Some(ry) = layout.framing_row_y {
                for i in 0..3 {
                    if in_rect(x, y, framing_pill_rect(ry, i)) {
                        return HIT_BG_POS_BASE + i as i32;
                    }
                }
            }
            if let Some(ry) = layout.blur_row_y {
                if (BLUR_TRACK_X0 - 8. ..BLUR_TRACK_X1 + 8.).contains(&x)
                    && (ry + 20. ..ry + BLUR_ROW_H).contains(&y)
                {
                    return HIT_BG_BLUR;
                }
            }
            for i in 0..4 {
                if in_rect(x, y, opacity_pill_rect(layout.opacity_row_y, i)) {
                    return HIT_BG_OPACITY_BASE + i as i32;
                }
            }
            HIT_NONE
        }
        SettingsSection::Updates => {
            if in_rect(x, y, (CONTENT_X, UPD_CARD_Y, CONTENT_W, UPD_AUTO_H)) {
                return HIT_UPD_AUTO;
            }
            if in_rect(
                x,
                y,
                (UPD_ACTION_X, UPD_ACTION_Y, UPD_ACTION_W, UPD_ACTION_H),
            ) {
                return if ctx.update_action_enabled {
                    HIT_UPD_ACTION
                } else {
                    HIT_NONE
                };
            }
            if ctx.update_downloading
                && in_rect(
                    x,
                    y,
                    (UPD_CANCEL_X, UPD_CANCEL_Y, UPD_CANCEL_W, UPD_CANCEL_H),
                )
            {
                return HIT_UPD_CANCEL;
            }
            HIT_NONE
        }
    }
}

pub fn blur_from_x(x: f64, bg_style: u32) -> u32 {
    let min = crate::settings::min_blur_for_style(bg_style);
    let frac = ((x - BLUR_TRACK_X0) / (BLUR_TRACK_X1 - BLUR_TRACK_X0)).clamp(0., 1.);
    min + (frac * (30 - min) as f64).round() as u32
}

pub fn window_anchor_point(pos: (i32, i32), w_px: i32, h_px: i32) -> (i32, i32) {
    (pos.0 + w_px / 2, pos.1 + h_px / 2)
}

pub fn clamp_window_pos(
    x: i32,
    y: i32,
    win_w: i32,
    win_h: i32,
    work: (i32, i32, i32, i32),
) -> (i32, i32) {
    let (left, top, right, bottom) = work;
    let max_x = (right - win_w).max(left);
    let max_y = (bottom - win_h).max(top);
    (x.clamp(left, max_x), y.clamp(top, max_y))
}

fn style_grid_pos(bg_style: u32) -> (f64, f64) {
    let idx = bg_style.min((BG_STYLE_COUNT - 1) as u32) as usize;
    ((idx % BG_STYLE_COLS) as f64, (idx / BG_STYLE_COLS) as f64)
}

fn opacity_index(bg_opacity: u32) -> f64 {
    match bg_opacity {
        70 => 0.,
        80 => 1.,
        90 => 2.,
        _ => 3.,
    }
}

fn framing_index(bg_pos: u32) -> f64 {
    match bg_pos {
        1 => 0.,
        0 => 1.,
        _ => 2.,
    }
}

pub fn advance_switch(
    pos: &mut f64,
    vel: &mut f64,
    target: bool,
    reduced_motion: bool,
    dt: f64,
) -> bool {
    let goal = if target { 1. } else { 0. };
    if reduced_motion {
        let moving = *pos != goal || *vel != 0.;
        *pos = goal;
        *vel = 0.;
        moving
    } else {
        crate::spring(pos, vel, goal, 26., 0.9, dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(section: SettingsSection) -> HitContext {
        HitContext {
            section,
            has_custom_image: false,
            bg_style: 3,
            update_action_enabled: true,
            update_downloading: false,
            has_minimal_hotkey: true,
            recording_hotkey: false,
        }
    }

    #[test]
    fn titlebar_and_sidebar_hit_targets() {
        let c = ctx(SettingsSection::Notch);
        assert_eq!(hit_test(c, 596., 20.), HIT_CLOSE);
        assert_eq!(hit_test(c, 200., 20.), HIT_TITLEBAR);
        for i in 0..4 {
            assert_eq!(
                hit_test(c, 80., NAV_Y0 + i as f64 * NAV_STEP + 16.),
                HIT_NAV_BASE + i as i32
            );
        }
        assert_eq!(hit_test(c, 84., 390.), HIT_QUIT);
        assert_eq!(hit_test(c, -1., 20.), HIT_NONE);
        assert_eq!(hit_test(c, SET_WIN_W + 1., 20.), HIT_NONE);
        assert_eq!(hit_test(c, 84., SET_WIN_H + 1.), HIT_NONE);
    }

    #[test]
    fn notch_and_general_switch_hit_targets() {
        let notch = ctx(SettingsSection::Notch);
        for i in 0..2 {
            let pr = notch_style_pill_rect(i);
            assert_eq!(
                hit_test(notch, pr.0 + pr.2 * 0.5, pr.1 + pr.3 * 0.5),
                HIT_NOTCH_STYLE_BASE + i as i32
            );
        }
        for k in 0..NOTCH_SWITCH_COUNT {
            assert_eq!(
                hit_test(
                    notch,
                    350.,
                    NOTCH_SWITCH_CARD_Y + k as f64 * NOTCH_SWITCH_ROW_H + 20.
                ),
                HIT_SWITCH_BASE + k as i32
            );
        }
        assert_eq!(
            hit_test(
                notch,
                350.,
                NOTCH_SWITCH_CARD_Y + NOTCH_SWITCH_COUNT as f64 * NOTCH_SWITCH_ROW_H + 20.
            ),
            HIT_NONE
        );
        assert!(
            NOTCH_SWITCH_CARD_Y + NOTCH_SWITCH_COUNT as f64 * NOTCH_SWITCH_ROW_H + 24. <= SET_WIN_H
        );

        let general = ctx(SettingsSection::General);
        for k in 0..GENERAL_ROWS.len() {
            assert_eq!(
                hit_test(general, 350., SWITCH_CARD_Y + k as f64 * SWITCH_ROW_H + 20.),
                HIT_SWITCH_BASE + NOTCH_SWITCH_COUNT as i32 + k as i32
            );
        }
        assert_eq!(
            hit_test(general, 350., SWITCH_CARD_Y + 3. * SWITCH_ROW_H + 20.),
            HIT_NONE
        );
    }

    #[test]
    fn liquid_glass_tile_is_clickable() {
        let ctx = HitContext {
            section: SettingsSection::Appearance,
            has_custom_image: false,
            bg_style: 5,
            update_action_enabled: false,
            update_downloading: false,
            has_minimal_hotkey: true,
            recording_hotkey: false,
        };
        let rects: Vec<_> = (0..BG_STYLE_COUNT).map(style_tile_rect).collect();
        for (i, &(x, y, w, h)) in rects.iter().enumerate() {
            assert_eq!(
                hit_test(ctx, x + w / 2., y + h / 2.),
                HIT_BG_STYLE_BASE + i as i32
            );
            assert!(x >= CONTENT_X && x + w <= CONTENT_X + CONTENT_W);
            assert!(y >= STYLE_CARD_Y && y + h <= STYLE_CARD_Y + STYLE_CARD_H);
            // Wide horizontal chip leaves ample room for "Liquid Glass" at 100%–150% DPI.
            assert!(w >= 120.);
            for (j, &(ox, oy, ow, oh)) in rects.iter().enumerate() {
                if i != j {
                    let separated = x + w <= ox || ox + ow <= x || y + h <= oy || oy + oh <= y;
                    assert!(separated, "tiles {i} and {j} must not overlap");
                }
            }
        }
        // Tallest Appearance state (Image + Framing + Blur + Opacity) stays inside SET_WIN_H.
        let image_layout = appearance_layout(true, 4);
        assert!(OPT_CARD_Y + image_layout.total_h <= SET_WIN_H - 12.);
        let layout = appearance_layout(false, 5);
        assert!(layout.blur_row_y.is_some());
        assert!(layout.framing_row_y.is_none());
    }

    #[test]
    fn appearance_conditional_hit_targets_and_blur_slider() {
        // OLED hides Blur and Image/Framing rows; only Opacity row appears in options card
        let oled = HitContext {
            section: SettingsSection::Appearance,
            has_custom_image: false,
            bg_style: 3,
            update_action_enabled: true,
            update_downloading: false,
            has_minimal_hotkey: true,
            recording_hotkey: false,
        };
        let oled_layout = appearance_layout(oled.has_custom_image, oled.bg_style);
        assert!(oled_layout.blur_row_y.is_none());
        assert!(oled_layout.image_row_y.is_none());
        assert!(oled_layout.framing_row_y.is_none());
        // Opacity pills (70, 80, 90, 100) right-aligned in opacity row
        for i in 0..4 {
            let ox = CONTENT_X + CONTENT_W - 14. - 4. * 52. - 3. * 4. + i as f64 * 56. + 26.;
            assert_eq!(
                hit_test(oled, ox, oled_layout.opacity_row_y + 22.),
                HIT_BG_OPACITY_BASE + i as i32
            );
        }
        // No blur slider hit on OLED
        assert_eq!(
            hit_test(oled, 300., oled_layout.opacity_row_y + 50.),
            HIT_NONE
        );

        // Frost/Aura/Slate without custom image hide Image & Framing rows and show Blur slider
        for style in [0u32, 1, 2] {
            let glass = HitContext {
                bg_style: style,
                has_custom_image: false,
                ..oled
            };
            let glass_layout = appearance_layout(glass.has_custom_image, glass.bg_style);
            assert!(glass_layout.image_row_y.is_none());
            assert!(glass_layout.framing_row_y.is_none());
            let blur_y = glass_layout
                .blur_row_y
                .expect("Frost/Aura/Slate show blur slider");
            assert_eq!(hit_test(glass, 300., blur_y + 34.), HIT_BG_BLUR);
            for probe_y in [OPT_CARD_Y + 22., OPT_CARD_Y + 66., OPT_CARD_Y + 110.] {
                for probe_x in [
                    CONTENT_X + CONTENT_W - 140.,
                    CONTENT_X + CONTENT_W - 108.,
                    CONTENT_X + CONTENT_W - 44.,
                ] {
                    let h = hit_test(glass, probe_x, probe_y);
                    assert_ne!(h, HIT_BG_CHOOSE);
                    assert_ne!(h, HIT_BG_RESET);
                    assert!(!(HIT_BG_POS_BASE..HIT_BG_POS_BASE + 3).contains(&h));
                }
            }
        }

        // Image without custom image: Choose visible, Reset hidden, Framing visible, Blur visible
        let img_empty = HitContext {
            bg_style: 4,
            has_custom_image: false,
            ..oled
        };
        let l_empty = appearance_layout(false, 4);
        let img_y = l_empty.image_row_y.expect("Image row shown");
        let frame_y = l_empty.framing_row_y.expect("Framing row shown");
        assert_eq!(
            hit_test(img_empty, CONTENT_X + CONTENT_W - 44., img_y + 22.),
            HIT_BG_CHOOSE
        );
        assert_eq!(
            hit_test(img_empty, CONTENT_X + CONTENT_W - 110., img_y + 22.),
            HIT_NONE
        );
        for i in 0..3 {
            let fx = CONTENT_X + CONTENT_W - 14. - 3. * 58. - 2. * 4. + i as f64 * 62. + 29.;
            assert_eq!(
                hit_test(img_empty, fx, frame_y + 22.),
                HIT_BG_POS_BASE + i as i32
            );
        }

        // Image with custom image: both Choose and Reset visible
        let img_loaded = HitContext {
            bg_style: 4,
            has_custom_image: true,
            ..oled
        };
        assert_eq!(
            hit_test(img_loaded, CONTENT_X + CONTENT_W - 108., img_y + 22.),
            HIT_BG_CHOOSE
        );
        assert_eq!(
            hit_test(img_loaded, CONTENT_X + CONTENT_W - 38., img_y + 22.),
            HIT_BG_RESET
        );

        // Blur mapping bounds: Image allows 0..=30 ("None" to "30 px"), Frost/Aura/Slate enforce 1..=30.
        assert_eq!(blur_from_x(BLUR_TRACK_X0 - 20., 4), 0);
        assert_eq!(blur_from_x(BLUR_TRACK_X0, 4), 0);
        assert_eq!(blur_from_x((BLUR_TRACK_X0 + BLUR_TRACK_X1) * 0.5, 4), 15);
        assert_eq!(blur_from_x(BLUR_TRACK_X1, 4), 30);
        assert_eq!(blur_from_x(BLUR_TRACK_X1 + 20., 4), 30);
        for glass_style in 0..=2 {
            assert_eq!(blur_from_x(BLUR_TRACK_X0 - 20., glass_style), 1);
            assert_eq!(blur_from_x(BLUR_TRACK_X0, glass_style), 1);
            assert_eq!(blur_from_x(BLUR_TRACK_X1, glass_style), 30);
            assert_eq!(blur_from_x(BLUR_TRACK_X1 + 20., glass_style), 30);
        }
    }

    #[test]
    fn updates_conditional_hit_targets() {
        let idle = ctx(SettingsSection::Updates);
        assert_eq!(hit_test(idle, 350., UPD_CARD_Y + 26.), HIT_UPD_AUTO);
        assert_eq!(
            hit_test(idle, UPD_ACTION_X + 60., UPD_ACTION_Y + 14.),
            HIT_UPD_ACTION
        );
        assert_eq!(
            hit_test(idle, UPD_CANCEL_X + 40., UPD_CANCEL_Y + 13.),
            HIT_NONE
        );

        let downloading = HitContext {
            update_action_enabled: false,
            update_downloading: true,
            ..idle
        };
        assert_eq!(
            hit_test(downloading, UPD_ACTION_X + 60., UPD_ACTION_Y + 14.),
            HIT_NONE
        );
        assert_eq!(
            hit_test(downloading, UPD_CANCEL_X + 40., UPD_CANCEL_Y + 13.),
            HIT_UPD_CANCEL
        );
    }

    #[test]
    fn clamp_window_pos_handles_primary_and_negative_secondary_monitors() {
        // Primary monitor (0, 0, 1920, 1040)
        assert_eq!(
            clamp_window_pos(650, 310, 620, 420, (0, 0, 1920, 1040)),
            (650, 310)
        );
        assert_eq!(
            clamp_window_pos(-100, -50, 620, 420, (0, 0, 1920, 1040)),
            (0, 0)
        );
        assert_eq!(
            clamp_window_pos(1800, 900, 620, 420, (0, 0, 1920, 1040)),
            (1300, 620)
        );

        // Secondary monitor to the left (-1920, 0, 0, 1080)
        assert_eq!(
            clamp_window_pos(-1500, 200, 620, 420, (-1920, 0, 0, 1080)),
            (-1500, 200)
        );
        assert_eq!(
            clamp_window_pos(-2100, 900, 620, 420, (-1920, 0, 0, 1080)),
            (-1920, 660)
        );
        assert_eq!(
            clamp_window_pos(-200, -10, 620, 420, (-1920, 0, 0, 1080)),
            (-620, 0)
        );

        // Oversized window falls back cleanly to work area origin
        assert_eq!(
            clamp_window_pos(100, 100, 800, 600, (10, 20, 500, 400)),
            (10, 20)
        );
    }

    #[test]
    fn auto_switch_spring_animates_and_snaps_on_reduced_motion() {
        let (mut pos, mut vel) = (0., 0.);
        assert!(advance_switch(&mut pos, &mut vel, true, false, 0.016));
        assert!(pos > 0. && pos < 1.);

        assert!(advance_switch(&mut pos, &mut vel, true, true, 0.016));
        assert_eq!(pos, 1.);
        assert_eq!(vel, 0.);
        assert!(!advance_switch(&mut pos, &mut vel, true, true, 0.016));
    }

    #[test]
    fn settings_window_section_switch_and_blur_drag_cleanup() {
        let mut w = SettingsWindow::new();
        assert!(!w.is_open());
        assert_eq!(w.section(), SettingsSection::Notch);
        w.open = true;
        w.blur_drag = true;
        w.pressed = HIT_BG_BLUR;
        w.set_section(SettingsSection::Appearance);
        assert_eq!(w.section(), SettingsSection::Appearance);
        assert!(!w.blur_drag);
        assert_eq!(w.pressed, HIT_NONE);

        unsafe { w.hide() };
        assert!(!w.is_open());
        assert_eq!(w.hover, HIT_NONE);
        assert_eq!(w.pressed, HIT_NONE);
        assert!(!w.blur_drag);
    }

    #[test]
    fn settings_window_appearance_style_and_opacity_clicks_update_settings() {
        let mut s = crate::tests::create_test_state();
        s.smoke = true;
        s.expanded = false;
        s.active_tab = 0;
        s.settings_win.open = true;

        unsafe {
            SettingsWindow::handle_click(&mut s, HIT_NAV_BASE + 2);
            assert_eq!(s.settings_win.section(), SettingsSection::Appearance);
            assert!(!s.expanded);

            SettingsWindow::handle_click(&mut s, HIT_BG_STYLE_BASE);
            assert_eq!(s.settings.bg_style, 0);

            SettingsWindow::handle_click(&mut s, HIT_BG_OPACITY_BASE + 1);
            assert_eq!(s.settings.bg_opacity, 80);

            SettingsWindow::handle_click(&mut s, HIT_CLOSE);
            assert!(!s.settings_win.is_open());
            assert_eq!(s.active_tab, 0);
            assert!(!s.expanded);
        }
    }

    #[test]
    fn window_anchor_point_uses_center_for_multimonitor_selection() {
        assert_eq!(window_anchor_point((-10, 200), 620, 420), (300, 410));
        assert_eq!(window_anchor_point((-700, 100), 620, 420), (-390, 310));
    }

    #[test]
    fn text_draw_flags_include_dt_noprefix_and_updates_fits_four_note_lines() {
        assert_ne!(TEXT_DRAW_FLAGS & 0x0800, 0);
        assert_eq!(UPD_NOTE_LINES, 4);
        let (idle_h, idle_log_y) = updates_card_heights(false, 0);
        assert_eq!(idle_h, UPD_AUTO_H + UPD_STATUS_H);
        assert!(UPD_CARD_Y + idle_h < idle_log_y);
        let (notes_h, notes_log_y) = updates_card_heights(false, UPD_NOTE_LINES);
        assert!(UPD_CARD_Y + notes_h < notes_log_y);
        assert!(notes_log_y + UPD_LOG_CARD_H < SET_WIN_H);
        let (dl_h, dl_log_y) = updates_card_heights(true, 0);
        assert!(UPD_CARD_Y + dl_h < dl_log_y);
        assert!(dl_log_y + UPD_LOG_CARD_H < SET_WIN_H);
    }

    #[test]
    fn settings_proc_handles_close_escape_mouseleave_outside_release_and_capture_loss() {
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());

            let mut s = crate::tests::create_test_state();
            s.smoke = true;
            s.scale = 1.0;
            s.settings_win.open = true;
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

            let pack =
                |x: i16, y: i16| -> isize { ((y as u16 as isize) << 16) | (x as u16 as isize) };

            // WM_CLOSE hides popup and returns 0
            assert_eq!(settings_proc(hwnd, 0x0010, 0, 0), 0);
            assert!(!s.settings_win.is_open());

            // Esc hides popup
            s.settings_win.open = true;
            assert_eq!(settings_proc(hwnd, 0x0100, 0x1B, 0), 0);
            assert!(!s.settings_win.is_open());

            // Modal dialog guard blocks WM_CLOSE, Esc, and clicks from hiding/acting on popup
            s.settings_win.open = true;
            s.modal_dialog_open = true;
            assert_eq!(settings_proc(hwnd, 0x0010, 0, 0), 0);
            assert!(s.settings_win.is_open());
            assert_eq!(settings_proc(hwnd, 0x0100, 0x1B, 0), 0);
            assert!(s.settings_win.is_open());
            let modal_close_l = pack(596, 20);
            assert_eq!(settings_proc(hwnd, 0x0201, 0, modal_close_l), 0);
            assert_eq!(settings_proc(hwnd, 0x0202, 0, modal_close_l), 0);
            assert!(s.settings_win.is_open());
            SettingsWindow::handle_click(&mut s, HIT_QUIT);
            assert!(s.settings_win.is_open());
            s.modal_dialog_open = false;

            // WM_LBUTTONDOWN + WM_MOUSELEAVE clears both hover and pressed
            let nav_l = pack(80, (NAV_Y0 + NAV_STEP + 16.) as i16);
            settings_proc(hwnd, 0x0200, 0, nav_l);
            settings_proc(hwnd, 0x0201, 0, nav_l);
            assert_eq!(s.settings_win.pressed, HIT_NAV_BASE + 1);
            settings_proc(hwnd, 0x02A3, 0, 0);
            assert_eq!(s.settings_win.hover, HIT_NONE);
            assert_eq!(s.settings_win.pressed, HIT_NONE);

            // Press close button then release outside: clears pressed & hover without hiding
            let close_l = pack(596, 20);
            settings_proc(hwnd, 0x0200, 0, close_l);
            settings_proc(hwnd, 0x0201, 0, close_l);
            assert_eq!(s.settings_win.pressed, HIT_CLOSE);
            settings_proc(hwnd, 0x0202, 0, pack(-20, -20));
            assert!(s.settings_win.is_open());
            assert_eq!(s.settings_win.pressed, HIT_NONE);
            assert_eq!(s.settings_win.hover, HIT_NONE);

            // Switching from a sharp Image to a desktop glass style enables at least 1 px of blur.
            s.settings.bg_style = 4;
            s.settings.bg_blur = 0;
            for glass_style in [0, 1, 2, crate::settings::BG_STYLE_LIQUID_GLASS] {
                s.settings.bg_blur = 0;
                SettingsWindow::handle_click(&mut s, HIT_BG_STYLE_BASE + glass_style as i32);
                assert_eq!(s.settings.bg_style, glass_style);
                assert_eq!(s.settings.bg_blur, 1);
            }

            // Blur slider drag release outside clears blur_drag, pressed, and hover, keeping blur >= 1 on Frost.
            s.settings_win.set_section(SettingsSection::Appearance);
            s.settings.bg_style = 0;
            let blur_y = appearance_layout(false, 0).blur_row_y.unwrap() + 34.;
            settings_proc(hwnd, 0x0201, 0, pack(300, blur_y as i16));
            assert!(s.settings_win.blur_drag);
            settings_proc(hwnd, 0x0200, 0, pack(-50, blur_y as i16));
            assert_eq!(s.settings.bg_blur, 1);
            settings_proc(hwnd, 0x0202, 0, pack(-50, blur_y as i16));
            assert!(!s.settings_win.blur_drag);
            assert_eq!(s.settings_win.pressed, HIT_NONE);
            assert_eq!(s.settings_win.hover, HIT_NONE);
            assert!((1..=30).contains(&s.settings.bg_blur));

            // WM_CAPTURECHANGED during blur_drag clears blur_drag, pressed, and hover
            settings_proc(hwnd, 0x0201, 0, pack(300, blur_y as i16));
            assert!(s.settings_win.blur_drag);
            settings_proc(hwnd, 0x0215, 0, 0);
            assert!(!s.settings_win.blur_drag);
            assert_eq!(s.settings_win.pressed, HIT_NONE);
            assert_eq!(s.settings_win.hover, HIT_NONE);

            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn settings_window_springs_animate_open_nav_section_and_segmented_controls() {
        let mut w = SettingsWindow::new();
        w.open = true;
        w.open_t = 0.01;
        w.set_section(SettingsSection::Appearance);
        assert_eq!(w.section_t, 0.);
        assert_eq!(w.section_dir, 1.);

        // Springs advance smoothly toward targets when reduced_motion is false (OLED (0,1) -> Slate (2,0))
        assert!(w.advance(true, 1, 2, 80, 2, false, 0.016));
        assert!(w.open_t > 0.01 && w.open_t < 1.);
        assert!(w.nav_y > NAV_Y0 && w.nav_y < NAV_Y0 + 2. * NAV_STEP);
        assert!(w.section_t > 0. && w.section_t < 1.);
        assert!(w.notch_style_t > 0. && w.notch_style_t < 1.);
        assert!(w.style_col_t > 0. && w.style_col_t < 2.);
        assert!(w.style_row_t < 1. && w.style_row_t > 0.);
        assert!(w.opacity_t < 3. && w.opacity_t > 1.);
        assert!(w.framing_t > 1. && w.framing_t < 2.);

        // Reduced motion snaps every spring immediately
        assert!(w.advance(true, 1, 2, 80, 2, true, 0.016));
        assert_eq!(w.open_t, 1.);
        assert_eq!(w.nav_y, NAV_Y0 + 2. * NAV_STEP);
        assert_eq!(w.section_t, 1.);
        assert_eq!(w.notch_style_t, 1.);
        assert_eq!(w.style_col_t, 2.);
        assert_eq!(w.style_row_t, 0.);
        assert_eq!(w.opacity_t, 1.);
        assert_eq!(w.framing_t, 2.);

        // Closing animation glides down until invisible
        w.open = false;
        assert!(w.is_visible());
        for _ in 0..80 {
            w.advance(true, 1, 0, 80, 2, false, 0.016);
        }
        assert!(!w.is_visible());
        assert_eq!(w.open_t, 0.);
    }

    #[test]
    fn settings_hover_and_blur_slider_springs_advance_and_snap() {
        let mut w = SettingsWindow::new();
        w.open = true;
        w.open_t = 1.;
        w.section = SettingsSection::Notch;

        // Sidebar hover glides from General (1) to Updates (3) and switch_hover glides across rows.
        w.hover = HIT_NAV_BASE + 1;
        assert!(w.advance(false, 0, 3, 100, 0, false, 0.016));
        assert_eq!(w.nav_hover.last, 1);
        assert!(w.nav_hover.a > 0.);
        let nav_y1 = w.nav_hover.y;
        for _ in 0..35 {
            w.advance(false, 0, 3, 100, 0, false, 0.016);
        }
        w.hover = HIT_NAV_BASE + 3;
        w.advance(false, 0, 3, 100, 0, false, 0.016);
        assert!(w.nav_hover.y > nav_y1);

        w.hover = HIT_SWITCH_BASE;
        w.advance(false, 0, 3, 100, 0, false, 0.016);
        assert!(w.switch_hover.a > 0.);

        // Switching section resets switch_hover; hovering Blur expands blur_th_t.
        w.set_section(SettingsSection::Appearance);
        assert_eq!(w.switch_hover.a, 0.);
        w.hover = HIT_BG_BLUR;
        w.advance(false, 0, 0, 100, 0, false, 0.016);
        assert!(w.blur_th_t > 0. && w.blur_th_t < 1.);

        // Reduced motion snaps hover and blur springs immediately.
        w.advance(false, 0, 0, 100, 0, true, 0.016);
        assert_eq!(w.blur_th_t, 1.);

        // Closing fully resets hover springs cleanly (both via advance fade-out and direct hide()).
        w.open = false;
        w.open_t = 0.001;
        w.advance(false, 0, 0, 100, 0, false, 0.016);
        assert_eq!(w.blur_th_t, 0.);
        assert_eq!(w.nav_hover.a, 0.);

        w.open = true;
        w.open_t = 1.;
        w.hover = HIT_BG_BLUR;
        w.advance(false, 0, 0, 100, 0, true, 0.016);
        assert_eq!(w.blur_th_t, 1.);
        unsafe {
            w.hide();
        }
        assert_eq!(w.blur_th_t, 0.);
        assert_eq!(w.nav_hover.a, 0.);
    }

    #[test]
    fn general_shortcuts_card_layout_and_hit_testing() {
        assert!(SHORTCUT_CARD_Y + SHORTCUT_ROW_H + 26. <= SET_WIN_H);
        assert!(DISPLAY_ROW_Y + SWITCH_ROW_H <= SHORTCUT_LABEL_Y);
        let d = display_pill_rect();
        assert_eq!(
            hit_test(ctx(SettingsSection::General), d.0 + 5., d.1 + 5.),
            HIT_DISPLAY
        );

        let (pill, clear_opt) = minimal_hotkey_rects(true, false);
        let clear = clear_opt.expect("clear button visible when hotkey set and not recording");
        assert_eq!(pill.2, 134.);
        assert_eq!(clear.2, 24.);
        assert_eq!(clear.3, 24.);
        assert!(pill.0 - (CONTENT_X + 14.) >= 200.);
        assert!(pill.0 + pill.2 < clear.0);
        assert!(clear.0 + clear.2 <= CONTENT_X + CONTENT_W - 14. + 0.01);

        let (pill_empty, clear_empty) = minimal_hotkey_rects(false, false);
        assert!(clear_empty.is_none());
        assert!((pill_empty.0 + pill_empty.2 - (CONTENT_X + CONTENT_W - 14.)).abs() < 0.01);

        let (pill_rec, clear_rec) = minimal_hotkey_rects(true, true);
        assert!(clear_rec.is_none());
        assert!((pill_rec.0 + pill_rec.2 - (CONTENT_X + CONTENT_W - 14.)).abs() < 0.01);

        let mut g = ctx(SettingsSection::General);
        g.has_minimal_hotkey = true;
        g.recording_hotkey = false;
        assert_eq!(
            hit_test(g, pill.0 + pill.2 * 0.5, pill.1 + pill.3 * 0.5),
            HIT_HOTKEY_MINIMAL
        );
        assert_eq!(
            hit_test(g, clear.0 + clear.2 * 0.5, clear.1 + clear.3 * 0.5),
            HIT_HOTKEY_CLEAR
        );
        assert_eq!(
            hit_test(g, 350., SWITCH_CARD_Y + 3. * SWITCH_ROW_H + 20.),
            HIT_NONE
        );

        g.has_minimal_hotkey = false;
        assert_eq!(
            hit_test(
                g,
                pill_empty.0 + pill_empty.2 * 0.5,
                pill_empty.1 + pill_empty.3 * 0.5
            ),
            HIT_HOTKEY_MINIMAL
        );
        assert_eq!(
            hit_test(g, clear.0 + clear.2 * 0.5, clear.1 + clear.3 * 0.5),
            HIT_HOTKEY_MINIMAL
        );
    }

    #[test]
    fn settings_proc_recording_handles_syskeydown_esc_and_deactivate() {
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());

            let mut s = crate::tests::create_test_state();
            s.smoke = true;
            s.scale = 1.0;
            s.settings_win.open = true;
            s.settings_win.set_section(SettingsSection::General);
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

            // Clicking HIT_HOTKEY_MINIMAL enters recording mode.
            SettingsWindow::handle_click(&mut s, HIT_HOTKEY_MINIMAL);
            assert!(s.settings_win.is_recording_hotkey());

            // Esc cancels recording WITHOUT closing the Settings popup.
            assert_eq!(settings_proc(hwnd, 0x0100, 0x1B, 0), 0);
            assert!(!s.settings_win.is_recording_hotkey());
            assert!(s.settings_win.is_open());

            // WM_SYSKEYDOWN with Alt modifier key alone stays in recording mode without beep.
            SettingsWindow::handle_click(&mut s, HIT_HOTKEY_MINIMAL);
            assert!(s.settings_win.is_recording_hotkey());
            assert_eq!(settings_proc(hwnd, 0x0104, 0x12, 0), 0);
            assert!(s.settings_win.is_recording_hotkey());

            // Backspace clears the shortcut and stops recording.
            assert_eq!(settings_proc(hwnd, 0x0100, 0x08, 0), 0);
            assert!(!s.settings_win.is_recording_hotkey());
            assert_eq!(s.settings.minimal_hotkey, None);

            // WM_ACTIVATE (WA_INACTIVE = 0) cancels recording cleanly.
            SettingsWindow::handle_click(&mut s, HIT_HOTKEY_MINIMAL);
            assert!(s.settings_win.is_recording_hotkey());
            assert_eq!(settings_proc(hwnd, 0x0006, 0, 0), 0);
            assert!(!s.settings_win.is_recording_hotkey());

            // Switching tabs cancels recording cleanly.
            SettingsWindow::handle_click(&mut s, HIT_HOTKEY_MINIMAL);
            assert!(s.settings_win.is_recording_hotkey());
            SettingsWindow::handle_click(&mut s, HIT_NAV_BASE);
            assert!(!s.settings_win.is_recording_hotkey());

            // Clicking outside the pill while recording cancels recording cleanly and wakes motion.
            s.settings_win.set_section(SettingsSection::General);
            SettingsWindow::handle_click(&mut s, HIT_HOTKEY_MINIMAL);
            s.pace
                .store(crate::PACE_IDLE, std::sync::atomic::Ordering::Relaxed);
            assert!(s.settings_win.is_recording_hotkey());
            let pack =
                |x: i16, y: i16| -> isize { ((y as u16 as isize) << 16) | (x as u16 as isize) };
            let outside_l = pack(240, 290);
            settings_proc(hwnd, 0x0201, 0, outside_l);
            assert!(!s.settings_win.is_recording_hotkey());
            assert_eq!(
                s.pace.load(std::sync::atomic::Ordering::Relaxed),
                crate::PACE_MOTION
            );

            // Recording Alt+M accepts cleanly, and WM_SYSCHAR / WM_SYSKEYUP return 0 (no beep).
            SettingsWindow::handle_click(&mut s, HIT_HOTKEY_MINIMAL);
            assert_eq!(settings_proc(hwnd, 0x0105, 0x12, 0), 0);
            SettingsWindow::handle_record_key(&mut s, settings::MOD_ALT, b'M' as u32);
            assert!(!s.settings_win.is_recording_hotkey());
            assert!(s.settings_win.hotkey_error.is_none());
            assert_eq!(
                s.settings.minimal_hotkey,
                Some(settings::Hotkey {
                    mods: settings::MOD_ALT,
                    vk: b'M' as u32,
                })
            );
            assert_eq!(settings_proc(hwnd, 0x0106, b'm' as usize, 0), 0);

            // Alt+F4 cancels recording cleanly without pinning a stale error message.
            SettingsWindow::handle_click(&mut s, HIT_HOTKEY_MINIMAL);
            SettingsWindow::handle_record_key(&mut s, settings::MOD_ALT, 0x73);
            assert!(!s.settings_win.is_recording_hotkey());
            assert!(s.settings_win.hotkey_error.is_none());
            assert_eq!(
                s.settings.minimal_hotkey,
                Some(settings::Hotkey {
                    mods: settings::MOD_ALT,
                    vk: b'M' as u32,
                })
            );

            // Win+Ctrl+M is rejected (keeps recording active, sets hint, wakes motion, keeps chord).
            SettingsWindow::handle_click(&mut s, HIT_HOTKEY_MINIMAL);
            s.pace
                .store(crate::PACE_IDLE, std::sync::atomic::Ordering::Relaxed);
            SettingsWindow::handle_record_key(
                &mut s,
                settings::MOD_WIN | settings::MOD_CONTROL,
                b'M' as u32,
            );
            assert!(s.settings_win.is_recording_hotkey());
            assert!(s.settings_win.hotkey_error.is_some());
            assert_eq!(
                s.pace.load(std::sync::atomic::Ordering::Relaxed),
                crate::PACE_MOTION
            );

            // Hiding Settings clears stale hotkey_error.
            s.settings_win.recording_hotkey = false;
            s.settings_win.hotkey_error = Some("Shortcut is already in use by another app.");
            s.settings_win.begin_hide();
            assert!(s.settings_win.hotkey_error.is_none());

            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }
}
