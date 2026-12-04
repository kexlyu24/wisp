//! Standalone `620×420` Apple dark-mode `egui + wgpu` Settings window.
//! Lazily creates its DirectComposition swapchain on `open()` and drops it on `hide()`
//! so zero VRAM is held while Settings is closed.
#![allow(dead_code)]

use std::ptr::null_mut;

use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, Ui};

use crate::gpu::egui_pass::EguiPass;
use crate::gpu::silhouette::{SilhouettePass, SilhouetteUniforms};
use crate::gpu::surface::SurfaceHost;
use crate::gpu::GpuContext;
use crate::host::input::Win32InputBridge;
use crate::host::{create_settings_window, Hwnd, SETTINGS_H, SETTINGS_W};
use crate::settings::{effective_bg_blur, min_blur_for_style};
use crate::state::{spring_to, AppState};
use crate::ui::theme::{
    font_medium, font_regular, with_alpha, BLUE, CARD_BG, HAIRLINE, PILL_BG, SECONDARY, TERTIARY,
    WHITE,
};
use crate::ui::widgets::{apple_slider, ios_switch};
use crate::updater;

const SIDEBAR_W: f32 = 168.0;
const TITLEBAR_H: f32 = 42.0;

#[link(name = "user32")]
extern "system" {
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum SettingsSection {
    Notch = 0,
    General = 1,
    Appearance = 2,
    Updates = 3,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 4] = [
        SettingsSection::Notch,
        SettingsSection::General,
        SettingsSection::Appearance,
        SettingsSection::Updates,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsSection::Notch => "Notch",
            SettingsSection::General => "General",
            SettingsSection::Appearance => "Appearance",
            SettingsSection::Updates => "Updates",
        }
    }
}

/// Side-effect intents returned by the Settings `egui` frame to the Win32 host.
#[derive(Default, Debug, Clone)]
pub(crate) struct SettingsActions {
    pub close: bool,
    pub quit: bool,
    pub settings_changed: bool,
    pub toggle_autostart: Option<bool>,
    pub import_bg: bool,
    pub reset_bg: bool,
    pub update_check: bool,
    pub update_download: bool,
    pub update_install: bool,
    pub update_cancel: bool,
    pub copy_log_path: bool,
    pub open_log_file: bool,
}

/// Maps a normalized `[0.0, 1.0]` slider fraction to the integer blur radius (`px`)
/// for `bg_style`, enforcing `1..=30` on Frost (0), Aura (1), and Slate (2),
/// and `0..=30` on Image (4).
pub(crate) fn blur_slider_value(frac: f32, bg_style: u32) -> u32 {
    let min_b = min_blur_for_style(bg_style);
    let max_b = 30u32;
    let span = (max_b - min_b) as f32;
    let raw = min_b + (frac.clamp(0.0, 1.0) * span).round() as u32;
    effective_bg_blur(bg_style, raw)
}

/// Inverse of `blur_slider_value`: maps `bg_blur` back into `[0.0, 1.0]` for slider display.
pub(crate) fn blur_slider_frac(bg_blur: u32, bg_style: u32) -> f32 {
    let min_b = min_blur_for_style(bg_style);
    let max_b = 30u32;
    let clamped = effective_bg_blur(bg_style, bg_blur);
    ((clamped - min_b) as f32 / (max_b - min_b).max(1) as f32).clamp(0.0, 1.0)
}

/// Animated spring states local to the Settings window.
pub(crate) struct SettingsSprings {
    pub nav_y: f64,
    pub nav_yv: f64,
    pub notch_style_t: f64,
    pub notch_style_v: f64,
    pub style_t: f64,
    pub style_v: f64,
    pub opacity_t: f64,
    pub opacity_v: f64,
    pub framing_t: f64,
    pub framing_v: f64,
    pub auto_switch_t: f64,
    pub auto_switch_v: f64,
    pub blur_th_t: f64,
    pub switch_t: [f64; 7],
    pub switch_v: [f64; 7],
}

impl Default for SettingsSprings {
    fn default() -> Self {
        Self {
            nav_y: 0.0,
            nav_yv: 0.0,
            notch_style_t: 0.0,
            notch_style_v: 0.0,
            style_t: 0.0,
            style_v: 0.0,
            opacity_t: 0.0,
            opacity_v: 0.0,
            framing_t: 0.0,
            framing_v: 0.0,
            auto_switch_t: 0.0,
            auto_switch_v: 0.0,
            blur_th_t: 0.0,
            switch_t: [0.0; 7],
            switch_v: [0.0; 7],
        }
    }
}

impl SettingsSprings {
    pub fn snap_from(&mut self, section: SettingsSection, state: &AppState) {
        self.nav_y = (section as usize) as f64;
        self.notch_style_t = if state.settings.notch_style == 1 {
            1.0
        } else {
            0.0
        };
        self.style_t = state.settings.bg_style as f64;
        self.opacity_t = opacity_index(state.settings.bg_opacity) as f64;
        self.framing_t = state.settings.bg_pos.min(2) as f64;
        self.auto_switch_t = if state.updater.auto { 1.0 } else { 0.0 };
        let bools = switch_targets(state);
        for i in 0..7 {
            self.switch_t[i] = if bools[i] { 1.0 } else { 0.0 };
            self.switch_v[i] = 0.0;
        }
    }

    pub fn advance(&mut self, section: SettingsSection, state: &AppState, dt: f64) -> bool {
        let dt = dt.clamp(0.001, 0.1);
        let snap = state.reduced_motion;
        let mut moving = false;
        moving |= spring_to(
            &mut self.nav_y,
            &mut self.nav_yv,
            (section as usize) as f64,
            24.0,
            0.9,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.notch_style_t,
            &mut self.notch_style_v,
            if state.settings.notch_style == 1 {
                1.0
            } else {
                0.0
            },
            22.0,
            0.88,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.style_t,
            &mut self.style_v,
            state.settings.bg_style as f64,
            22.0,
            0.88,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.opacity_t,
            &mut self.opacity_v,
            opacity_index(state.settings.bg_opacity) as f64,
            22.0,
            0.88,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.framing_t,
            &mut self.framing_v,
            state.settings.bg_pos.min(2) as f64,
            22.0,
            0.88,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.auto_switch_t,
            &mut self.auto_switch_v,
            if state.updater.auto { 1.0 } else { 0.0 },
            24.0,
            0.9,
            snap,
            dt,
        );
        let bools = switch_targets(state);
        for i in 0..7 {
            moving |= spring_to(
                &mut self.switch_t[i],
                &mut self.switch_v[i],
                if bools[i] { 1.0 } else { 0.0 },
                24.0,
                0.9,
                snap,
                dt,
            );
        }
        moving
    }
}

fn switch_targets(state: &AppState) -> [bool; 7] {
    [
        state.settings.open_on_hover,
        state.settings.collapsed_lyrics,
        state.settings.notifications,
        state.settings.minimal_when_covering,
        state.settings.clock_24h,
        state.autostart,
        state.settings.follow_windows_animations,
    ]
}

fn opacity_index(opacity: u32) -> usize {
    match opacity {
        70 => 0,
        80 => 1,
        90 => 2,
        _ => 3,
    }
}

/// Returns `true` when `(x_pt, y_pt)` is inside the Settings titlebar drag strip
/// (excluding the top-right close button).
pub(crate) fn is_titlebar_drag(x_pt: f32, y_pt: f32) -> bool {
    y_pt >= 0.0 && y_pt <= TITLEBAR_H && x_pt >= 0.0 && x_pt < (SETTINGS_W as f32 - 44.0)
}

/// Draws the complete `620×420` Apple dark-mode Settings UI inside `egui`.
pub(crate) fn draw_settings_ui(
    ui: &mut Ui,
    section: &mut SettingsSection,
    state: &mut AppState,
    springs: &mut SettingsSprings,
) -> SettingsActions {
    let mut actions = SettingsActions::default();
    let full = Rect::from_min_size(pos2(0.0, 0.0), vec2(SETTINGS_W as f32, SETTINGS_H as f32));

    // Rounded dark window surface + subtle hairline border
    ui.painter()
        .rect_filled(full, CornerRadius::same(16), Color32::from_rgb(22, 22, 24));
    ui.painter().rect_stroke(
        full,
        CornerRadius::same(16),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
        egui::StrokeKind::Inside,
    );

    // ── Left Sidebar (168 pt) ────────────────────────────────────────────────
    let sidebar = Rect::from_min_size(full.min, vec2(SIDEBAR_W, full.height()));
    ui.painter().rect_filled(
        sidebar,
        CornerRadius {
            nw: 16,
            sw: 16,
            ne: 0,
            se: 0,
        },
        Color32::from_rgb(18, 18, 20),
    );
    ui.painter().line_segment(
        [
            pos2(sidebar.right(), sidebar.top()),
            pos2(sidebar.right(), sidebar.bottom()),
        ],
        Stroke::new(1.0, HAIRLINE),
    );

    ui.painter().text(
        pos2(sidebar.left() + 18.0, 22.0),
        Align2::LEFT_CENTER,
        "Settings",
        font_medium(14.0),
        WHITE,
    );

    // Gliding blue active capsule behind the active sidebar nav row
    let nav_y0 = 54.0f32;
    let nav_h = 32.0f32;
    let nav_gap = 4.0f32;
    let cap_y = nav_y0 + springs.nav_y as f32 * (nav_h + nav_gap);
    let cap_rect = Rect::from_min_size(pos2(12.0, cap_y), vec2(SIDEBAR_W - 24.0, nav_h));
    ui.painter()
        .rect_filled(cap_rect, CornerRadius::same(9), with_alpha(BLUE, 0.90));

    for (idx, sec) in SettingsSection::ALL.iter().copied().enumerate() {
        let r = Rect::from_min_size(
            pos2(12.0, nav_y0 + idx as f32 * (nav_h + nav_gap)),
            vec2(SIDEBAR_W - 24.0, nav_h),
        );
        let resp = ui.interact(r, Id::unique(("wisp_set_nav", idx)), Sense::click());
        let active = *section == sec;
        if !active && resp.hovered() {
            ui.painter()
                .rect_filled(r, CornerRadius::same(9), with_alpha(WHITE, 0.07));
        }
        ui.painter().text(
            pos2(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            sec.label(),
            font_medium(12.5),
            if active { WHITE } else { SECONDARY },
        );
        if resp.clicked() {
            *section = sec;
        }
    }

    // Bottom version footer + neutral Quit Wisp button (guarded by modal_dialog_open)
    let quit_rect = Rect::from_min_size(
        pos2(14.0, sidebar.bottom() - 42.0),
        vec2(SIDEBAR_W - 28.0, 28.0),
    );
    let quit_resp = ui.interact(quit_rect, Id::unique("wisp_set_quit"), Sense::click());
    ui.painter().rect_filled(
        quit_rect,
        CornerRadius::same(9),
        with_alpha(PILL_BG, if quit_resp.hovered() { 1.0 } else { 0.72 }),
    );
    ui.painter().text(
        quit_rect.center(),
        Align2::CENTER_CENTER,
        "Quit Wisp",
        font_medium(11.5),
        if quit_resp.hovered() {
            WHITE
        } else {
            SECONDARY
        },
    );
    if quit_resp.clicked() && !state.modal_dialog_open {
        actions.quit = true;
    }

    ui.painter().text(
        pos2(sidebar.left() + 16.0, quit_rect.top() - 14.0),
        Align2::LEFT_CENTER,
        format!("Wisp {}", env!("CARGO_PKG_VERSION")),
        font_regular(10.5),
        TERTIARY,
    );

    // ── Right Content Pane ───────────────────────────────────────────────────
    let pane = Rect::from_min_max(pos2(sidebar.right(), full.top()), full.max);

    // Close button (top-right, guarded by modal_dialog_open)
    let close_rect = Rect::from_center_size(pos2(pane.right() - 22.0, 21.0), vec2(24.0, 24.0));
    let close_resp = ui.interact(close_rect, Id::unique("wisp_set_close"), Sense::click());
    if close_resp.hovered() {
        ui.painter()
            .circle_filled(close_rect.center(), 11.0, with_alpha(WHITE, 0.12));
    }
    ui.painter().text(
        close_rect.center(),
        Align2::CENTER_CENTER,
        "×",
        font_medium(15.0),
        if close_resp.hovered() {
            WHITE
        } else {
            SECONDARY
        },
    );
    if close_resp.clicked() && !state.modal_dialog_open {
        actions.close = true;
    }

    // Section title
    ui.painter().text(
        pos2(pane.left() + 22.0, 22.0),
        Align2::LEFT_CENTER,
        section.label(),
        font_medium(14.5),
        WHITE,
    );

    let body = Rect::from_min_max(
        pos2(pane.left() + 22.0, TITLEBAR_H + 6.0),
        pos2(pane.right() - 22.0, pane.bottom() - 16.0),
    );

    match *section {
        SettingsSection::Notch => draw_notch_section(ui, body, state, springs, &mut actions),
        SettingsSection::General => draw_general_section(ui, body, state, springs, &mut actions),
        SettingsSection::Appearance => {
            draw_appearance_section(ui, body, state, springs, &mut actions)
        }
        SettingsSection::Updates => draw_updates_section(ui, body, state, springs, &mut actions),
    }

    actions
}

fn draw_switch_row(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    title: &str,
    subtitle: &str,
    switch_t: f32,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(10),
        with_alpha(CARD_BG, if resp.hovered() { 0.96 } else { 0.80 }),
    );
    ui.painter().text(
        pos2(rect.left() + 12.0, rect.center().y - 7.0),
        Align2::LEFT_CENTER,
        title,
        font_medium(12.0),
        WHITE,
    );
    ui.painter().text(
        pos2(rect.left() + 12.0, rect.center().y + 8.0),
        Align2::LEFT_CENTER,
        subtitle,
        font_regular(10.5),
        TERTIARY,
    );
    let sw_rect =
        Rect::from_center_size(pos2(rect.right() - 30.0, rect.center().y), vec2(36.0, 20.0));
    ios_switch(ui.painter(), sw_rect, switch_t, 1.0);
    resp.clicked()
}

fn draw_notch_section(
    ui: &mut Ui,
    body: Rect,
    state: &mut AppState,
    springs: &SettingsSprings,
    actions: &mut SettingsActions,
) {
    // Notch | Island segmented control
    let seg_rect = Rect::from_min_size(body.min, vec2(body.width(), 34.0));
    ui.painter()
        .rect_filled(seg_rect, CornerRadius::same(10), CARD_BG);
    let half = (seg_rect.width() - 6.0) * 0.5;
    let pill_x = seg_rect.left() + 3.0 + (springs.notch_style_t as f32).clamp(0.0, 1.0) * half;
    let pill = Rect::from_min_size(pos2(pill_x, seg_rect.top() + 3.0), vec2(half, 28.0));
    ui.painter()
        .rect_filled(pill, CornerRadius::same(8), with_alpha(BLUE, 0.90));

    for (idx, label) in ["Classic Notch", "Floating Island"].iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(
                seg_rect.left() + 3.0 + idx as f32 * half,
                seg_rect.top() + 3.0,
            ),
            vec2(half, 28.0),
        );
        let resp = ui.interact(r, Id::unique(("wisp_set_notch_style", idx)), Sense::click());
        let active = state.settings.notch_style == idx as u32;
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            *label,
            font_medium(12.0),
            if active { WHITE } else { SECONDARY },
        );
        if resp.clicked() && !active {
            state.settings.notch_style = idx as u32;
            state.apply_settings();
            state.wake_motion();
            actions.settings_changed = true;
        }
    }

    let rows: [(&str, &str, usize); 4] = [
        (
            "Open on hover",
            "Expand automatically when the cursor rests on Wisp",
            0,
        ),
        (
            "Collapsed lyrics",
            "Show live synced lyric line inside the collapsed pill",
            1,
        ),
        (
            "Notifications",
            "Show incoming Windows toast previews in the notch",
            2,
        ),
        (
            "Minimal when covering",
            "Shrink to a thin sliver when covering window controls",
            3,
        ),
    ];

    let mut y = seg_rect.bottom() + 14.0;
    for (title, sub, sw_idx) in rows {
        let r = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 48.0));
        if draw_switch_row(
            ui,
            Id::unique(("wisp_set_notch_sw", sw_idx)),
            r,
            title,
            sub,
            springs.switch_t[sw_idx] as f32,
        ) {
            match sw_idx {
                0 => state.settings.open_on_hover = !state.settings.open_on_hover,
                1 => state.settings.collapsed_lyrics = !state.settings.collapsed_lyrics,
                2 => state.settings.notifications = !state.settings.notifications,
                _ => state.settings.minimal_when_covering = !state.settings.minimal_when_covering,
            }
            state.apply_settings();
            state.wake_motion();
            actions.settings_changed = true;
        }
        y += 56.0;
    }
}

fn draw_general_section(
    ui: &mut Ui,
    body: Rect,
    state: &mut AppState,
    springs: &SettingsSprings,
    actions: &mut SettingsActions,
) {
    let rows: [(&str, &str, usize); 3] = [
        (
            "24-hour clock",
            "Display collapsed clock as 14:30 instead of 2:30 PM",
            4,
        ),
        (
            "Start with Windows",
            "Launch Wisp automatically when you sign in",
            5,
        ),
        (
            "Follow Windows animations",
            "Respect Windows reduced-motion accessibility setting",
            6,
        ),
    ];
    let mut y = body.top();
    for (title, sub, sw_idx) in rows {
        let r = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 52.0));
        if draw_switch_row(
            ui,
            Id::unique(("wisp_set_gen_sw", sw_idx)),
            r,
            title,
            sub,
            springs.switch_t[sw_idx] as f32,
        ) {
            match sw_idx {
                4 => {
                    state.settings.clock_24h = !state.settings.clock_24h;
                    actions.settings_changed = true;
                }
                5 => {
                    state.autostart = !state.autostart;
                    actions.toggle_autostart = Some(state.autostart);
                }
                _ => {
                    state.settings.follow_windows_animations =
                        !state.settings.follow_windows_animations;
                    actions.settings_changed = true;
                }
            }
            state.apply_settings();
            state.wake_motion();
        }
        y += 60.0;
    }
}

fn draw_appearance_section(
    ui: &mut Ui,
    body: Rect,
    state: &mut AppState,
    springs: &mut SettingsSprings,
    actions: &mut SettingsActions,
) {
    // 5 Background style tiles: Frost (0), Aura (1), Slate (2), OLED (3), Image (4)
    ui.painter().text(
        pos2(body.left(), body.top() + 8.0),
        Align2::LEFT_CENTER,
        "Surface style",
        font_medium(12.0),
        SECONDARY,
    );
    let styles: [(&str, Color32); 5] = [
        ("Frost", Color32::from_rgb(38, 42, 52)),
        ("Aura", Color32::from_rgb(44, 52, 74)),
        ("Slate", Color32::from_rgb(34, 34, 38)),
        ("OLED", Color32::from_rgb(8, 8, 10)),
        ("Image", Color32::from_rgb(56, 48, 62)),
    ];
    let gap = 8.0f32;
    let card_w = (body.width() - gap * 4.0) / 5.0;
    let cards_y = body.top() + 24.0;
    for (idx, (label, swatch)) in styles.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(body.left() + idx as f32 * (card_w + gap), cards_y),
            vec2(card_w, 56.0),
        );
        let resp = ui.interact(r, Id::unique(("wisp_set_style", idx)), Sense::click());
        let active = state.settings.bg_style == idx as u32;
        ui.painter().rect_filled(r, CornerRadius::same(10), *swatch);
        if active {
            ui.painter().rect_stroke(
                r,
                CornerRadius::same(10),
                Stroke::new(2.0, BLUE),
                egui::StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter().rect_stroke(
                r,
                CornerRadius::same(10),
                Stroke::new(1.0, with_alpha(WHITE, 0.30)),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().text(
            pos2(r.center().x, r.bottom() - 12.0),
            Align2::CENTER_CENTER,
            *label,
            font_medium(11.0),
            if active { WHITE } else { SECONDARY },
        );
        if resp.clicked() && !active {
            state.settings.bg_style = idx as u32;
            // Enforce min 1 px blur for Frost/Aura/Slate immediately when switching styles.
            state.settings.bg_blur =
                effective_bg_blur(state.settings.bg_style, state.settings.bg_blur);
            state.apply_settings();
            state.wake_motion();
            actions.settings_changed = true;
        }
    }

    let mut y = cards_y + 72.0;

    // Conditional Image controls (Choose / Reset + Center / Top / Bottom framing)
    if state.settings.bg_style == 4 {
        let choose_rect = Rect::from_min_size(pos2(body.left(), y), vec2(96.0, 26.0));
        let reset_rect = Rect::from_min_size(pos2(choose_rect.right() + 8.0, y), vec2(60.0, 26.0));
        let choose_resp = ui.interact(
            choose_rect,
            Id::unique("wisp_set_bg_choose"),
            Sense::click(),
        );
        let reset_resp = ui.interact(reset_rect, Id::unique("wisp_set_bg_reset"), Sense::click());
        ui.painter().rect_filled(
            choose_rect,
            CornerRadius::same(8),
            with_alpha(BLUE, if choose_resp.hovered() { 0.96 } else { 0.85 }),
        );
        ui.painter().text(
            choose_rect.center(),
            Align2::CENTER_CENTER,
            "Choose image",
            font_medium(11.0),
            WHITE,
        );
        ui.painter().rect_filled(
            reset_rect,
            CornerRadius::same(8),
            with_alpha(PILL_BG, if reset_resp.hovered() { 1.0 } else { 0.75 }),
        );
        ui.painter().text(
            reset_rect.center(),
            Align2::CENTER_CENTER,
            "Reset",
            font_medium(11.0),
            SECONDARY,
        );
        if choose_resp.clicked() && !state.modal_dialog_open {
            actions.import_bg = true;
        }
        if reset_resp.clicked() {
            actions.reset_bg = true;
        }

        // Framing segmented pills on the right
        let frame_x0 = reset_rect.right() + 14.0;
        let frame_w = ((body.right() - frame_x0) / 3.0).max(48.0);
        for (idx, lbl) in ["Center", "Top", "Bottom"].iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(frame_x0 + idx as f32 * frame_w, y),
                vec2(frame_w - 4.0, 26.0),
            );
            let resp = ui.interact(r, Id::unique(("wisp_set_bg_pos", idx)), Sense::click());
            let active = state.settings.bg_pos == idx as u32;
            ui.painter().rect_filled(
                r,
                CornerRadius::same(8),
                if active { BLUE } else { PILL_BG },
            );
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                *lbl,
                font_medium(10.5),
                if active { WHITE } else { SECONDARY },
            );
            if resp.clicked() && !active {
                state.settings.bg_pos = idx as u32;
                state.apply_settings();
                actions.settings_changed = true;
            }
        }
        y += 40.0;
    }

    // Blur radius slider (shown for Frost, Aura, Slate, and Image; hidden for OLED)
    if state.settings.bg_style != 3 {
        let min_b = min_blur_for_style(state.settings.bg_style);
        let cur_b = effective_bg_blur(state.settings.bg_style, state.settings.bg_blur);
        ui.painter().text(
            pos2(body.left(), y + 8.0),
            Align2::LEFT_CENTER,
            "Blur radius",
            font_medium(12.0),
            WHITE,
        );
        ui.painter().text(
            pos2(body.right(), y + 8.0),
            Align2::RIGHT_CENTER,
            format!("{cur_b} px (min {min_b} px)"),
            font_regular(11.0),
            SECONDARY,
        );
        let slider_y = y + 28.0;
        let x0 = body.left() + 8.0;
        let x1 = body.right() - 8.0;
        let hit = Rect::from_min_max(pos2(x0, slider_y - 12.0), pos2(x1, slider_y + 12.0));
        let resp = ui.interact(
            hit,
            Id::unique("wisp_set_blur_slider"),
            Sense::click_and_drag(),
        );
        let frac = blur_slider_frac(cur_b, state.settings.bg_style);
        let ht = if resp.hovered() || resp.dragged() {
            1.0
        } else {
            0.0
        };
        springs.blur_th_t = ht as f64;
        apple_slider(ui.painter(), x0, x1, slider_y, frac, ht, 1.0);
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let f = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
                let new_b = blur_slider_value(f, state.settings.bg_style);
                if new_b != state.settings.bg_blur {
                    state.settings.bg_blur = new_b;
                    state.apply_settings();
                    state.wake_motion();
                    actions.settings_changed = true;
                }
            }
        }
        y += 52.0;
    }

    // Opacity pills: 70%, 80%, 90%, 100%
    if state.settings.bg_style != 3 {
        ui.painter().text(
            pos2(body.left(), y + 8.0),
            Align2::LEFT_CENTER,
            "Opacity",
            font_medium(12.0),
            WHITE,
        );
        let op_y = y + 22.0;
        let pill_w = (body.width() - 18.0) / 4.0;
        for (idx, val) in [70u32, 80, 90, 100].iter().copied().enumerate() {
            let r = Rect::from_min_size(
                pos2(body.left() + idx as f32 * (pill_w + 6.0), op_y),
                vec2(pill_w, 28.0),
            );
            let resp = ui.interact(r, Id::unique(("wisp_set_opacity", idx)), Sense::click());
            let active = state.settings.bg_opacity == val;
            ui.painter().rect_filled(
                r,
                CornerRadius::same(9),
                if active {
                    BLUE
                } else if resp.hovered() {
                    PILL_BG
                } else {
                    CARD_BG
                },
            );
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                format!("{val}%"),
                font_medium(11.5),
                if active { WHITE } else { SECONDARY },
            );
            if resp.clicked() && !active {
                state.settings.bg_opacity = val;
                state.apply_settings();
                state.wake_motion();
                actions.settings_changed = true;
            }
        }
    }
}

fn draw_updates_section(
    ui: &mut Ui,
    body: Rect,
    state: &mut AppState,
    springs: &SettingsSprings,
    actions: &mut SettingsActions,
) {
    // Auto-check toggle
    let auto_rect = Rect::from_min_size(body.min, vec2(body.width(), 48.0));
    if draw_switch_row(
        ui,
        Id::unique("wisp_set_upd_auto"),
        auto_rect,
        "Check automatically",
        "Check GitHub Releases over HTTPS + SHA-256 on startup",
        springs.auto_switch_t as f32,
    ) {
        state.updater.toggle_auto();
    }

    // Update status card
    let card = Rect::from_min_size(
        pos2(body.left(), auto_rect.bottom() + 12.0),
        vec2(body.width(), 150.0),
    );
    ui.painter()
        .rect_filled(card, CornerRadius::same(12), CARD_BG);
    let inner = card.shrink(14.0);

    let status_text = if state.updater.status.is_empty() {
        format!("Wisp {} is up to date", env!("CARGO_PKG_VERSION"))
    } else {
        state.updater.status.clone()
    };
    ui.painter().text(
        pos2(inner.left(), inner.top() + 8.0),
        Align2::LEFT_CENTER,
        status_text,
        font_medium(12.5),
        WHITE,
    );

    // Download progress bar
    if state.updater.phase == updater::Phase::Downloading {
        let (done, total) = state.updater.progress;
        let frac = if total > 0 {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bar = Rect::from_min_size(
            pos2(inner.left(), inner.top() + 30.0),
            vec2(inner.width(), 6.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(3), PILL_BG);
        if frac > 0.01 {
            let fill = Rect::from_min_size(bar.min, vec2(bar.width() * frac, bar.height()));
            ui.painter().rect_filled(fill, CornerRadius::same(3), BLUE);
        }
    } else if let Some(rel) = &state.updater.release {
        let notes_clip = Rect::from_min_max(
            pos2(inner.left(), inner.top() + 26.0),
            pos2(inner.right(), inner.bottom() - 36.0),
        );
        let p = ui.painter().with_clip_rect(notes_clip);
        let preview = if rel.notes.is_empty() {
            format!("Release {}", rel.tag)
        } else {
            rel.notes.lines().take(3).collect::<Vec<_>>().join("\n")
        };
        p.text(
            notes_clip.min,
            Align2::LEFT_TOP,
            preview,
            font_regular(11.0),
            SECONDARY,
        );
    }

    // Primary action button + optional Cancel
    let action_label = match state.updater.phase {
        updater::Phase::Available => "Download update",
        updater::Phase::Ready => "Install & restart",
        updater::Phase::Checking => "Checking…",
        updater::Phase::Downloading => "Downloading…",
        _ => "Check for updates",
    };
    let btn_rect =
        Rect::from_min_size(pos2(inner.left(), inner.bottom() - 28.0), vec2(142.0, 28.0));
    let btn_resp = ui.interact(btn_rect, Id::unique("wisp_set_upd_action"), Sense::click());
    let enabled = state.updater.action_enabled();
    ui.painter().rect_filled(
        btn_rect,
        CornerRadius::same(9),
        with_alpha(
            if enabled { BLUE } else { PILL_BG },
            if btn_resp.hovered() && enabled {
                0.96
            } else {
                0.85
            },
        ),
    );
    ui.painter().text(
        btn_rect.center(),
        Align2::CENTER_CENTER,
        action_label,
        font_medium(11.5),
        if enabled { WHITE } else { TERTIARY },
    );
    if enabled && btn_resp.clicked() {
        match state.updater.phase {
            updater::Phase::Available => actions.update_download = true,
            updater::Phase::Ready => actions.update_install = true,
            _ => actions.update_check = true,
        }
    }

    if state.updater.phase == updater::Phase::Downloading {
        let cancel_rect = Rect::from_min_size(
            pos2(btn_rect.right() + 8.0, btn_rect.top()),
            vec2(68.0, 28.0),
        );
        let cancel_resp = ui.interact(
            cancel_rect,
            Id::unique("wisp_set_upd_cancel"),
            Sense::click(),
        );
        ui.painter().rect_filled(
            cancel_rect,
            CornerRadius::same(9),
            with_alpha(PILL_BG, if cancel_resp.hovered() { 1.0 } else { 0.78 }),
        );
        ui.painter().text(
            cancel_rect.center(),
            Align2::CENTER_CENTER,
            "Cancel",
            font_medium(11.5),
            SECONDARY,
        );
        if cancel_resp.clicked() {
            actions.update_cancel = true;
        }
    }

    // Local diagnostics log card
    let log_card = Rect::from_min_size(
        pos2(body.left(), card.bottom() + 12.0),
        vec2(body.width(), 58.0),
    );
    ui.painter()
        .rect_filled(log_card, CornerRadius::same(12), CARD_BG);
    ui.painter().text(
        pos2(log_card.left() + 14.0, log_card.center().y - 7.0),
        Align2::LEFT_CENTER,
        "Local diagnostics log",
        font_medium(12.0),
        WHITE,
    );
    ui.painter().text(
        pos2(log_card.left() + 14.0, log_card.center().y + 9.0),
        Align2::LEFT_CENTER,
        "%APPDATA%\\Wisp\\wisp.log",
        font_regular(10.5),
        TERTIARY,
    );

    let open_rect = Rect::from_center_size(
        pos2(log_card.right() - 44.0, log_card.center().y),
        vec2(66.0, 24.0),
    );
    let copy_rect = Rect::from_center_size(
        pos2(open_rect.left() - 44.0, log_card.center().y),
        vec2(74.0, 24.0),
    );
    let open_resp = ui.interact(open_rect, Id::unique("wisp_set_log_open"), Sense::click());
    let copy_resp = ui.interact(copy_rect, Id::unique("wisp_set_log_copy"), Sense::click());
    for (r, resp, lbl) in [
        (copy_rect, &copy_resp, "Copy path"),
        (open_rect, &open_resp, "Open log"),
    ] {
        ui.painter().rect_filled(
            r,
            CornerRadius::same(8),
            with_alpha(PILL_BG, if resp.hovered() { 1.0 } else { 0.75 }),
        );
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            lbl,
            font_medium(10.5),
            if resp.hovered() { WHITE } else { SECONDARY },
        );
    }
    if copy_resp.clicked() {
        actions.copy_log_path = true;
    }
    if open_resp.clicked() {
        actions.open_log_file = true;
    }
}

/// Standalone `620×420` GPU-accelerated Settings window host sharing `GpuContext`.
/// Drops its `SurfaceHost` swapchain on `hide()` so zero VRAM is held while hidden.
pub(crate) struct SettingsWindowGpu {
    pub hwnd: Hwnd,
    pub visible: bool,
    pub section: SettingsSection,
    pub springs: SettingsSprings,
    pub input: Win32InputBridge,
    surface: Option<SurfaceHost>,
    egui_pass: Option<EguiPass>,
    phys_w: u32,
    phys_h: u32,
    last_pos: Option<(i32, i32)>,
}

impl SettingsWindowGpu {
    pub fn new() -> Self {
        Self {
            hwnd: null_mut(),
            visible: false,
            section: SettingsSection::Notch,
            springs: SettingsSprings::default(),
            input: Win32InputBridge::default(),
            surface: None,
            egui_pass: None,
            phys_w: 0,
            phys_h: 0,
            last_pos: None,
        }
    }

    /// Lazily creates the HWND and GPU swapchain/pass and shows the Settings window.
    pub unsafe fn open(
        &mut self,
        gpu: &GpuContext,
        state: &mut AppState,
        wnd_proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    ) {
        let scale = state.scale.max(0.5);
        let w_px = (SETTINGS_W * scale).round().max(1.0) as u32;
        let h_px = (SETTINGS_H * scale).round().max(1.0) as u32;
        let screen_w = GetSystemMetrics(0);
        let screen_h = GetSystemMetrics(1);
        let (x, y) = self.last_pos.unwrap_or_else(|| {
            (
                ((screen_w - w_px as i32) / 2).max(0),
                ((screen_h - h_px as i32) / 2).max(0),
            )
        });
        let x = x.clamp(0, (screen_w - w_px as i32).max(0));
        let y = y.clamp(0, (screen_h - h_px as i32).max(0));

        if self.hwnd.is_null() {
            self.hwnd = create_settings_window(
                "WispSettingsGpuClass",
                wnd_proc,
                x,
                y,
                w_px as i32,
                h_px as i32,
            );
        } else {
            SetWindowPos(
                self.hwnd,
                null_mut(),
                x,
                y,
                w_px as i32,
                h_px as i32,
                0x0004,
            );
        }

        if self.surface.is_none() || self.phys_w != w_px || self.phys_h != h_px {
            let surf = SurfaceHost::new_for_hwnd(gpu, self.hwnd, w_px, h_px, false)
                .unwrap_or_else(|_| SurfaceHost::new_offscreen(gpu, w_px, h_px));
            let pass = EguiPass::new(gpu, w_px, h_px);
            self.surface = Some(surf);
            self.egui_pass = Some(pass);
            self.phys_w = w_px;
            self.phys_h = h_px;
        }

        self.springs.snap_from(self.section, state);
        self.visible = true;
        state.settings_open = true;
        ShowWindow(self.hwnd, 5); // SW_SHOW
        SetForegroundWindow(self.hwnd);
    }

    /// Saves window position, hides the Settings window, and drops its swapchain/targets to free VRAM.
    pub unsafe fn hide(&mut self, state: &mut AppState) {
        if !self.hwnd.is_null() {
            #[repr(C)]
            #[derive(Default)]
            struct R {
                l: i32,
                t: i32,
                r: i32,
                b: i32,
            }
            #[link(name = "user32")]
            extern "system" {
                fn GetWindowRect(hwnd: Hwnd, rect: *mut R) -> i32;
            }
            let mut wr = R::default();
            if GetWindowRect(self.hwnd, &mut wr) != 0 {
                self.last_pos = Some((wr.l, wr.t));
            }
            ShowWindow(self.hwnd, 0); // SW_HIDE
        }
        self.visible = false;
        state.settings_open = false;
        self.surface = None;
        self.egui_pass = None;
        self.phys_w = 0;
        self.phys_h = 0;
    }

    /// Resizes the Settings window GPU targets when DPI changes while open.
    pub unsafe fn on_dpi_changed(&mut self, gpu: &GpuContext, scale: f64) {
        if !self.visible || self.hwnd.is_null() {
            return;
        }
        let w_px = (SETTINGS_W * scale.max(0.5)).round().max(1.0) as u32;
        let h_px = (SETTINGS_H * scale.max(0.5)).round().max(1.0) as u32;
        if w_px == self.phys_w && h_px == self.phys_h {
            return;
        }
        SetWindowPos(
            self.hwnd,
            null_mut(),
            0,
            0,
            w_px as i32,
            h_px as i32,
            0x0002 | 0x0004, // SWP_NOMOVE | SWP_NOZORDER
        );
        if let Some(s) = &mut self.surface {
            s.resize(gpu, w_px, h_px);
        }
        if let Some(p) = &mut self.egui_pass {
            p.resize(gpu, w_px, h_px);
        }
        self.phys_w = w_px;
        self.phys_h = h_px;
    }

    /// Renders one GPU frame of the Settings window and returns any host actions.
    pub fn render_frame(
        &mut self,
        gpu: &GpuContext,
        silhouette: &SilhouettePass,
        state: &mut AppState,
        dt: f64,
    ) -> (SettingsActions, bool) {
        if !self.visible {
            return (SettingsActions::default(), false);
        }
        let moving = self.springs.advance(self.section, state, dt);
        let (Some(surface), Some(egui_pass)) = (self.surface.as_mut(), self.egui_pass.as_mut())
        else {
            return (SettingsActions::default(), moving);
        };

        // Acquire swapchain frame BEFORE encoding so transient Timeout/Occluded frames waste 0 GPU work.
        let frame = match surface.begin_frame(gpu) {
            Ok(Some(f)) => f,
            _ => return (SettingsActions::default(), moving),
        };

        let scale = state.scale.max(0.5) as f32;
        let time_s = state.clock_start.elapsed().as_secs_f64();
        let raw_input =
            self.input
                .take_raw_input(SETTINGS_W as f32, SETTINGS_H as f32, scale, time_s);

        let mut actions = SettingsActions::default();
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("wisp-settings-encoder"),
            });

        let section = &mut self.section;
        let springs = &mut self.springs;
        let platform_output = egui_pass.render(gpu, &mut encoder, raw_input, scale, |ui, _| {
            actions = draw_settings_ui(ui, section, state, springs);
        });
        self.input
            .apply_platform_output(self.hwnd, &platform_output);

        // Composite rounded 16 pt settings frame via SilhouettePass (island mode, 0 bubbles)
        let w_px = self.phys_w as f32;
        let h_px = self.phys_h as f32;
        let r_px = 16.0 * scale;
        let uniforms = SilhouetteUniforms {
            canvas_scale_mode: [w_px, h_px, scale, 1.0],
            pill_rect: [0.0, 0.0, w_px, h_px],
            pill_radii: [r_px, r_px, 0.0, 1.0],
            bubble_l: [0.0; 4],
            bubble_r: [0.0; 4],
            bg_params: [0.0; 4],
            bg_color_premul: SilhouetteUniforms::premul_from_srgb(22, 22, 24, 1.0),
        };

        silhouette.render(
            gpu,
            &mut encoder,
            frame.view(),
            egui_pass.scene_view(),
            silhouette.dummy_view(),
            &uniforms,
        );
        gpu.queue.submit(Some(encoder.finish()));
        surface.present(gpu, frame);

        (actions, moving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    fn run_settings_frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        section: &mut SettingsSection,
        state: &mut AppState,
        springs: &mut SettingsSprings,
    ) -> SettingsActions {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(SETTINGS_W as f32, SETTINGS_H as f32),
            )),
            time: Some(0.4),
            events,
            ..Default::default()
        };
        let mut actions = SettingsActions::default();
        let mut out = ctx.run_ui(raw.take(), |ui| {
            actions = draw_settings_ui(ui, section, state, springs);
        });
        out.textures_delta.clear();
        actions
    }

    #[test]
    fn settings_blur_slider_enforces_min_1px_for_glass_and_0px_for_image() {
        for glass in [0u32, 1, 2] {
            assert_eq!(blur_slider_value(0.0, glass), 1);
            assert_eq!(blur_slider_value(1.0, glass), 30);
        }
        assert_eq!(blur_slider_value(0.0, 4), 0);
        assert_eq!(blur_slider_value(1.0, 4), 30);

        // Start on Image with 0 px blur, then click Frost card -> must bump bg_blur to 1
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::gpu::egui_pass::load_wisp_fonts());
        let mut s = Settings::default();
        s.bg_style = 4;
        s.bg_blur = 0;
        let mut state = AppState::new(s, 1.0, true);
        let mut section = SettingsSection::Appearance;
        let mut springs = SettingsSprings::default();
        springs.snap_from(section, &state);

        // Frost card is first tile at x = SIDEBAR_W + 22 + 20, y = TITLEBAR_H + 6 + 24 + 28
        let _ = run_settings_frame(&ctx, vec![], &mut section, &mut state, &mut springs);
        let frost_click = pos2(SIDEBAR_W + 42.0, TITLEBAR_H + 58.0);
        run_settings_frame(
            &ctx,
            vec![
                Event::PointerMoved(frost_click),
                Event::PointerButton {
                    pos: frost_click,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            &mut section,
            &mut state,
            &mut springs,
        );
        let actions = run_settings_frame(
            &ctx,
            vec![Event::PointerButton {
                pos: frost_click,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            &mut section,
            &mut state,
            &mut springs,
        );
        assert!(actions.settings_changed);
        assert_eq!(state.settings.bg_style, 0);
        assert_eq!(state.settings.bg_blur, 1);
    }

    #[test]
    fn settings_all_four_sections_render_and_respect_modal_guard() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::gpu::egui_pass::load_wisp_fonts());
        let mut state = AppState::new(Settings::default(), 1.0, true);
        let mut springs = SettingsSprings::default();

        // Render all 4 sections cleanly
        for mut sec in SettingsSection::ALL {
            springs.snap_from(sec, &state);
            let _ = run_settings_frame(&ctx, vec![], &mut sec, &mut state, &mut springs);
        }

        // Click Floating Island pill in Notch section -> updates notch_style & wakes motion
        let mut sec = SettingsSection::Notch;
        let _ = run_settings_frame(&ctx, vec![], &mut sec, &mut state, &mut springs);
        let island_click = pos2(SIDEBAR_W + 22.0 + 300.0, TITLEBAR_H + 22.0);
        run_settings_frame(
            &ctx,
            vec![
                Event::PointerMoved(island_click),
                Event::PointerButton {
                    pos: island_click,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            &mut sec,
            &mut state,
            &mut springs,
        );
        let actions = run_settings_frame(
            &ctx,
            vec![Event::PointerButton {
                pos: island_click,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            &mut sec,
            &mut state,
            &mut springs,
        );
        assert!(actions.settings_changed);
        assert_eq!(state.settings.notch_style, 1);

        // Modal dialog guard blocks close & quit clicks
        state.modal_dialog_open = true;
        let close_pt = pos2(SETTINGS_W as f32 - 22.0, 21.0);
        run_settings_frame(
            &ctx,
            vec![
                Event::PointerMoved(close_pt),
                Event::PointerButton {
                    pos: close_pt,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            &mut sec,
            &mut state,
            &mut springs,
        );
        let blocked = run_settings_frame(
            &ctx,
            vec![Event::PointerButton {
                pos: close_pt,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            &mut sec,
            &mut state,
            &mut springs,
        );
        assert!(!blocked.close);
        assert!(!blocked.quit);
    }
}
