//! Apple dark-mode `egui` design tokens, custom vector widgets, and Wisp notch/panel views.
#![allow(dead_code)]

pub mod calendar;
pub mod header;
pub mod music;
pub mod notch;
pub mod notif;
pub mod pomo;
pub mod quick;
pub mod settings;
pub mod shelf;
pub mod todo;

use egui::{pos2, vec2, CornerRadius, Frame, Id, Rect, Response, Stroke, TextEdit, Ui};

use crate::gpu::egui_pass::TextureRegistry;
use crate::state::{
    AppState, TextFocusTarget, HEADER_H, TAB_CAL, TAB_MUSIC, TAB_NOTIF, TAB_POMO, TAB_QUICK,
    TAB_SHELF, TAB_TODO,
};

/// Side-effect intents returned by `egui` views to the Win32 host loop so UI rendering
/// stays pure and headless-testable without invoking Win32 APIs inside `egui` closures.
#[derive(Default, Debug, Clone)]
pub(crate) struct UiActions {
    pub open_settings: bool,
    pub start_shelf_drag: Option<Vec<String>>,
    pub open_shelf_path: Option<String>,
    pub reveal_shelf_path: Option<String>,
    pub add_shelf_files: bool,
    pub open_quick_browse: bool,
    pub open_notice_aumid: Option<String>,
    pub launch_quick_cmd: Option<String>,
    pub media_play_pause: bool,
    pub media_prev: bool,
    pub media_next: bool,
    pub media_seek_secs: Option<i64>,
    pub retry_lyrics: bool,
    pub set_volume: Option<f32>,
    pub toggle_mute: bool,
    pub request_focus_hwnd: Option<bool>,
    pub request_layout_region: bool,
    pub settings_changed: bool,
    pub todos_changed: bool,
    pub calendar_changed: bool,
    pub shelf_changed: bool,
    pub quick_changed: bool,
}

/// Synchronizes native `egui::TextEdit` keyboard focus with Win32 `WS_EX_NOACTIVATE` toggling.
/// Sets `actions.request_focus_hwnd = Some(true)` when a text field is focused while expanded,
/// and `Some(false)` (resetting `state.text_focus = TextFocusTarget::None`) on collapse or blur.
pub(crate) fn sync_text_edit_activation(
    state: &mut AppState,
    prev_focused: bool,
    any_text_focused: bool,
    actions: &mut UiActions,
) {
    let active_now = state.expanded && any_text_focused;
    if !active_now {
        if prev_focused || state.text_focus != TextFocusTarget::None {
            state.text_focus = TextFocusTarget::None;
            actions.request_focus_hwnd = Some(false);
        }
    } else {
        actions.request_focus_hwnd = Some(true);
    }
}

/// Custom-styled borderless Apple dark-mode single-line `egui::TextEdit` pill (`#262629` fill,
/// `BLUE` focus ring, zero default `egui` chrome). Returns `(response, submitted_on_enter)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn styled_text_input(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    buf: &mut String,
    hint: &str,
    char_limit: usize,
    alpha: f32,
    request_focus: bool,
) -> (Response, bool) {
    let focused_before = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(9),
        theme::with_alpha(theme::PILL_BG, 0.92 * alpha),
    );
    if focused_before {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.3, theme::with_alpha(theme::BLUE, alpha)),
            egui::StrokeKind::Inside,
        );
    }
    let inner = rect.shrink2(vec2(9.0, 5.0));
    let mut edit_resp: Option<Response> = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        let resp = ui.add(
            TextEdit::singleline(buf)
                .id(id)
                .frame(Frame::NONE)
                .font(theme::font_regular(12.0))
                .text_color(theme::with_alpha(theme::WHITE, alpha))
                .hint_text(
                    egui::RichText::new(hint)
                        .font(theme::font_regular(12.0))
                        .color(theme::with_alpha(theme::TERTIARY, alpha)),
                )
                .desired_width(inner.width().max(20.0))
                .char_limit(char_limit),
        );
        if request_focus {
            resp.request_focus();
        }
        edit_resp = Some(resp);
    });
    let resp = edit_resp.expect("styled_text_input always adds TextEdit");
    let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let submitted = (resp.lost_focus() && enter_pressed) || (resp.has_focus() && enter_pressed);
    (resp, submitted)
}

/// Top-level `egui` frame entry point for the fixed `CANVAS_W × CANVAS_H` notch canvas.
pub(crate) fn draw_notch_ui(
    ui: &mut Ui,
    state: &mut AppState,
    textures: &TextureRegistry,
) -> UiActions {
    let mut actions = UiActions::default();
    let prev_focused = state.text_focus != TextFocusTarget::None;
    let mut any_text_focused = false;

    // 1. Collapsed Notch / Floating Island + side bubbles + notification toast + Minimal sliver.
    if state.progress < 0.99 {
        notch::draw_collapsed(ui, state, textures, &mut actions);
    }

    // 2. Expanded panel header & active tab content.
    let reveal = state.reveal() as f32;
    if reveal > 0.01 {
        let geom = state.island_geometry();
        let origin_x = state.origin_x() as f32;
        let top_y = state.top_y_now() as f32;
        let panel_rect = Rect::from_min_size(
            pos2(origin_x + geom.main_x as f32, top_y),
            vec2(geom.main_w as f32, state.panel_h_now() as f32),
        );
        header::draw_header(ui, state, panel_rect, reveal, &mut actions);

        let content_rect = Rect::from_min_max(
            pos2(panel_rect.left(), panel_rect.top() + HEADER_H as f32),
            panel_rect.max,
        );
        match state.active_tab {
            TAB_MUSIC => {
                music::draw_music_tab(ui, state, content_rect, reveal, textures, &mut actions)
            }
            TAB_CAL => {
                any_text_focused =
                    calendar::draw_calendar_tab(ui, state, content_rect, reveal, &mut actions)
            }
            TAB_TODO => {
                any_text_focused =
                    todo::draw_todo_tab(ui, state, content_rect, reveal, &mut actions)
            }
            TAB_POMO => pomo::draw_pomo_tab(ui, state, content_rect, reveal, &mut actions),
            TAB_SHELF => {
                shelf::draw_shelf_tab(ui, state, content_rect, reveal, textures, &mut actions)
            }
            TAB_QUICK => {
                any_text_focused =
                    quick::draw_quick_tab(ui, state, content_rect, reveal, textures, &mut actions)
            }
            TAB_NOTIF => {
                notif::draw_notif_tab(ui, state, content_rect, reveal, textures, &mut actions)
            }
            _ => {}
        }
    } else if prev_focused {
        // Release egui keyboard focus when the notch collapses
        ui.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
    }

    sync_text_edit_activation(state, prev_focused, any_text_focused, &mut actions);
    actions
}

pub mod theme {
    use egui::{Color32, Context, FontFamily, FontId, Margin, Stroke, Visuals};

    pub const WHITE: Color32 = Color32::from_rgb(245, 245, 247);
    pub const SECONDARY: Color32 = Color32::from_rgb(152, 152, 157);
    pub const TERTIARY: Color32 = Color32::from_rgb(99, 99, 102);
    pub const RED: Color32 = Color32::from_rgb(255, 69, 58);
    pub const BLUE: Color32 = Color32::from_rgb(10, 132, 255);
    pub const GREEN: Color32 = Color32::from_rgb(48, 209, 88);
    pub const ORANGE: Color32 = Color32::from_rgb(255, 159, 10);
    pub const CARD_BG: Color32 = Color32::from_rgb(28, 28, 30);
    pub const PILL_BG: Color32 = Color32::from_rgb(38, 38, 41);
    pub const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);

    pub fn font_regular(size: f32) -> FontId {
        FontId::new(size, FontFamily::Proportional)
    }

    pub fn font_medium(size: f32) -> FontId {
        FontId::new(size, FontFamily::Name("medium".into()))
    }

    pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
        let a = (c.a() as f32 * alpha.clamp(0.0, 1.0)).round() as u8;
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
    }

    pub fn from_rgb_u32(rgb: u32, alpha: f32) -> Color32 {
        let r = ((rgb >> 16) & 255) as u8;
        let g = ((rgb >> 8) & 255) as u8;
        let b = (rgb & 255) as u8;
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    pub fn apply_apple_dark_style(ctx: &Context) {
        ctx.set_theme(egui::Theme::Dark);
        let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
        let mut v = Visuals::dark();
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = Color32::TRANSPARENT;
        v.window_stroke = Stroke::NONE;
        v.extreme_bg_color = PILL_BG;
        v.selection.bg_fill = with_alpha(BLUE, 0.35);
        v.selection.stroke = Stroke::new(1.0, BLUE);
        v.widgets.noninteractive.bg_stroke = Stroke::NONE;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.active.bg_stroke = Stroke::NONE;
        style.visuals = v;
        style.spacing.window_margin = Margin::ZERO;
        style.spacing.item_spacing = egui::vec2(0.0, 0.0);
        ctx.set_style_of(egui::Theme::Dark, style);
    }
}

pub mod widgets {
    use std::f32::consts::PI;

    use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke};

    use super::theme::{with_alpha, BLUE, GREEN, RED, WHITE};

    /// iOS-style 36×20 pill switch with spring-interpolated `t` (`0.0..=1.0`).
    pub fn ios_switch(painter: &Painter, rect: Rect, t: f32, alpha: f32) {
        let t = t.clamp(0.0, 1.0);
        let r_off = 56.0 + (GREEN.r() as f32 - 56.0) * t;
        let g_off = 56.0 + (GREEN.g() as f32 - 56.0) * t;
        let b_off = 58.0 + (GREEN.b() as f32 - 58.0) * t;
        let track = Color32::from_rgba_unmultiplied(
            r_off.round() as u8,
            g_off.round() as u8,
            b_off.round() as u8,
            (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
        );
        let radius = (rect.height() * 0.5).round() as u8;
        painter.rect_filled(rect, CornerRadius::same(radius), track);

        let pad = 2.0;
        let knob_r = rect.height() * 0.5 - pad;
        let cx = rect.left() + pad + knob_r + t * (rect.width() - 2.0 * (pad + knob_r));
        painter.circle_filled(pos2(cx, rect.center().y), knob_r, with_alpha(WHITE, alpha));
    }

    /// Apple-style horizontal slider track with blue active fill and spring-expanded knob.
    pub fn apple_slider(
        painter: &Painter,
        x0: f32,
        x1: f32,
        cy: f32,
        frac: f32,
        hover_t: f32,
        alpha: f32,
    ) {
        let frac = frac.clamp(0.0, 1.0);
        let ht = hover_t.clamp(0.0, 1.0);
        let th = 4.0 + 2.0 * ht;
        let full = Rect::from_min_max(pos2(x0, cy - th * 0.5), pos2(x1, cy + th * 0.5));
        let r = (th * 0.5).ceil() as u8;
        painter.rect_filled(
            full,
            CornerRadius::same(r),
            with_alpha(Color32::from_rgb(52, 52, 55), alpha),
        );
        let thumb_x = x0 + frac * (x1 - x0);
        if frac > 0.005 {
            let active = Rect::from_min_max(
                pos2(x0, cy - th * 0.5),
                pos2((thumb_x).max(x0 + th), cy + th * 0.5),
            );
            painter.rect_filled(active, CornerRadius::same(r), with_alpha(BLUE, alpha));
        }
        let knob_r = 7.0 + 1.0 * ht;
        painter.circle_filled(pos2(thumb_x, cy), knob_r, with_alpha(WHITE, alpha));
    }

    /// Circular progress ring (background track + clockwise sweep starting at 12 o'clock).
    pub fn progress_ring(
        painter: &Painter,
        center: Pos2,
        radius: f32,
        thickness: f32,
        frac: f32,
        color: Color32,
        alpha: f32,
    ) {
        if alpha <= 0.001 {
            return;
        }
        painter.circle_stroke(
            center,
            radius,
            Stroke::new(thickness, with_alpha(color, alpha * 0.30)),
        );
        let frac = frac.clamp(0.0, 1.0);
        if frac <= 0.001 {
            return;
        }
        let segs = ((frac * 48.0).ceil() as usize).max(4);
        let start = -PI * 0.5;
        let sweep = 2.0 * PI * frac;
        let pts: Vec<Pos2> = (0..=segs)
            .map(|i| {
                let a = start + sweep * (i as f32 / segs as f32);
                pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
            })
            .collect();
        painter.add(Shape::line(
            pts,
            Stroke::new(thickness, with_alpha(color, alpha)),
        ));
    }

    /// 4-bar animated music equalizer waveform.
    pub fn waveform_bars(
        painter: &Painter,
        x0: f32,
        cy: f32,
        max_h: f32,
        color: Color32,
        alpha: f32,
        scale_t: f32,
        phase_s: f64,
    ) {
        if alpha <= 0.001 {
            return;
        }
        let c = with_alpha(color, alpha);
        const SPEEDS: [f64; 4] = [4.2, 5.7, 3.8, 5.1];
        const PHASES: [f64; 4] = [0.0, 1.4, 2.7, 0.8];
        for i in 0..4 {
            let wave = ((phase_s * SPEEDS[i] + PHASES[i]).sin() * 0.5 + 0.5) as f32;
            let h = (max_h * (0.28 + 0.72 * wave) * scale_t).max(2.5);
            let bx = x0 + i as f32 * 4.5;
            let rect = Rect::from_center_size(pos2(bx + 1.25, cy), vec2(2.5, h));
            painter.rect_filled(rect, CornerRadius::same(1), c);
        }
    }

    /// Clean vector bell icon with optional unread red dot (used in Island Notif bubble & header).
    pub fn bell_icon(
        painter: &Painter,
        center: Pos2,
        size: f32,
        color: Color32,
        alpha: f32,
        unread: bool,
    ) {
        if alpha <= 0.001 {
            return;
        }
        let c = with_alpha(color, alpha);
        let s = size / 16.0;
        let stroke = Stroke::new(1.5 * s, c);
        // Bell dome arc + flared base
        let dome_pts = [
            pos2(center.x - 5.2 * s, center.y + 3.2 * s),
            pos2(center.x - 4.0 * s, center.y + 1.0 * s),
            pos2(center.x - 3.6 * s, center.y - 2.6 * s),
            pos2(center.x - 2.0 * s, center.y - 4.6 * s),
            pos2(center.x, center.y - 5.2 * s),
            pos2(center.x + 2.0 * s, center.y - 4.6 * s),
            pos2(center.x + 3.6 * s, center.y - 2.6 * s),
            pos2(center.x + 4.0 * s, center.y + 1.0 * s),
            pos2(center.x + 5.2 * s, center.y + 3.2 * s),
        ];
        painter.add(Shape::line(dome_pts.to_vec(), stroke));
        painter.line_segment(
            [
                pos2(center.x - 5.8 * s, center.y + 3.2 * s),
                pos2(center.x + 5.8 * s, center.y + 3.2 * s),
            ],
            stroke,
        );
        // Clapper
        painter.circle_filled(pos2(center.x, center.y + 5.2 * s), 1.4 * s, c);
        if unread {
            painter.circle_filled(
                pos2(center.x + 5.0 * s, center.y - 4.6 * s),
                2.5 * s,
                with_alpha(RED, alpha),
            );
        }
    }

    /// Clean vector settings gear icon.
    pub fn gear_icon(painter: &Painter, center: Pos2, radius: f32, color: Color32, alpha: f32) {
        if alpha <= 0.001 {
            return;
        }
        let c = with_alpha(color, alpha);
        let r_inner = radius * 0.42;
        let r_mid = radius * 0.72;
        painter.circle_stroke(center, r_mid, Stroke::new(1.5, c));
        painter.circle_stroke(center, r_inner, Stroke::new(1.3, c));
        for i in 0..8 {
            let a = (i as f32) * (PI * 0.25);
            let p0 = pos2(center.x + r_mid * a.cos(), center.y + r_mid * a.sin());
            let p1 = pos2(center.x + radius * a.cos(), center.y + radius * a.sin());
            painter.line_segment([p0, p1], Stroke::new(1.8, c));
        }
    }

    /// Clean vector icons for the 7 header tabs (0 Music, 1 Calendar, 2 To-do, 3 Pomo, 4 Shelf, 5 Quick, 6 Notif).
    pub fn tab_icon(
        painter: &Painter,
        tab: usize,
        center: Pos2,
        color: Color32,
        alpha: f32,
        unread: bool,
    ) {
        if alpha <= 0.001 {
            return;
        }
        let c = with_alpha(color, alpha);
        let stroke = Stroke::new(1.4, c);
        match tab {
            0 => {
                // Music note
                painter.circle_filled(pos2(center.x - 3.0, center.y + 3.5), 2.1, c);
                painter.circle_filled(pos2(center.x + 3.0, center.y + 2.5), 2.1, c);
                painter.line_segment(
                    [
                        pos2(center.x - 1.2, center.y + 3.0),
                        pos2(center.x - 1.2, center.y - 4.5),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        pos2(center.x + 4.8, center.y + 2.0),
                        pos2(center.x + 4.8, center.y - 5.5),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        pos2(center.x - 1.2, center.y - 4.5),
                        pos2(center.x + 4.8, center.y - 5.5),
                    ],
                    Stroke::new(1.8, c),
                );
            }
            1 => {
                // Calendar grid
                let r = Rect::from_center_size(center, vec2(11.0, 10.0));
                painter.rect_stroke(r, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                painter.line_segment(
                    [
                        pos2(r.left(), r.top() + 3.2),
                        pos2(r.right(), r.top() + 3.2),
                    ],
                    stroke,
                );
            }
            2 => {
                // Checklist
                for row in [-3.2f32, 0.0, 3.2] {
                    painter.circle_filled(pos2(center.x - 4.2, center.y + row), 1.1, c);
                    painter.line_segment(
                        [
                            pos2(center.x - 1.5, center.y + row),
                            pos2(center.x + 5.2, center.y + row),
                        ],
                        stroke,
                    );
                }
            }
            3 => {
                // Pomodoro stopwatch
                painter.circle_stroke(pos2(center.x, center.y + 0.8), 5.0, stroke);
                painter.line_segment(
                    [
                        pos2(center.x, center.y + 0.8),
                        pos2(center.x, center.y - 2.2),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        pos2(center.x, center.y + 0.8),
                        pos2(center.x + 2.4, center.y + 0.8),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        pos2(center.x - 2.0, center.y - 5.4),
                        pos2(center.x + 2.0, center.y - 5.4),
                    ],
                    stroke,
                );
            }
            4 => {
                // Shelf tray / folder
                let r = Rect::from_center_size(pos2(center.x, center.y + 0.8), vec2(12.0, 9.0));
                painter.rect_stroke(r, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
                painter.line_segment(
                    [
                        pos2(r.left() + 1.0, r.top() - 1.5),
                        pos2(r.left() + 5.0, r.top() - 1.5),
                    ],
                    stroke,
                );
            }
            5 => {
                // Quick Access lightning bolt
                let pts = [
                    pos2(center.x + 1.0, center.y - 5.5),
                    pos2(center.x - 3.8, center.y + 0.5),
                    pos2(center.x + 0.2, center.y + 0.5),
                    pos2(center.x - 1.2, center.y + 5.5),
                    pos2(center.x + 3.8, center.y - 0.5),
                    pos2(center.x - 0.2, center.y - 0.5),
                ];
                painter.add(Shape::line(pts.to_vec(), stroke));
            }
            _ => {
                bell_icon(painter, center, 13.0, color, alpha, unread);
            }
        }
    }
}
