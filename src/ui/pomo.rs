//! Expanded Pomodoro timer tab rendered in `egui`.
#![allow(dead_code)]

use std::time::Instant;

use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Ui};

use crate::state::{format_mmss, AppState, PAD};
use crate::tasks::Phase;
use crate::ui::theme::{
    font_medium, font_regular, with_alpha, GREEN, ORANGE, PILL_BG, SECONDARY, TERTIARY, WHITE,
};
use crate::ui::widgets::progress_ring;
use crate::ui::UiActions;

/// Draws the Pomodoro tab inside `content_rect`.
pub(crate) fn draw_pomo_tab(
    ui: &mut Ui,
    state: &mut AppState,
    content_rect: Rect,
    alpha: f32,
    actions: &mut UiActions,
) {
    if alpha <= 0.01 {
        return;
    }

    let now = Instant::now();
    let pad = PAD as f32;

    // Left: circular progress ring + big MM:SS readout
    let ring_center = pos2(
        content_rect.left() + pad + 56.0,
        content_rect.center().y + 2.0,
    );
    let frac = state.pomo.fraction(now) as f32;
    let ring_color = match state.pomo.phase {
        Phase::Focus => ORANGE,
        Phase::Short | Phase::Long => GREEN,
    };
    progress_ring(
        ui.painter(),
        ring_center,
        46.0,
        5.0,
        frac,
        ring_color,
        alpha,
    );

    let rem_str = format_mmss(state.pomo.remaining(now));
    ui.painter().text(
        pos2(ring_center.x, ring_center.y - 4.0),
        Align2::CENTER_CENTER,
        rem_str,
        font_medium(20.0),
        with_alpha(WHITE, alpha),
    );
    ui.painter().text(
        pos2(ring_center.x, ring_center.y + 16.0),
        Align2::CENTER_CENTER,
        if state.pomo.completed > 0 {
            format!("{} done", state.pomo.completed)
        } else {
            state.pomo.phase.label().to_string()
        },
        font_regular(10.5),
        with_alpha(TERTIARY, alpha),
    );

    // Right column: phase pills, duration stepper (when idle), Start/Pause + Reset
    let right_x = ring_center.x + 68.0;
    let right_w = (content_rect.right() - pad - right_x).max(160.0);

    // 1. Segmented phase selector pills (Focus / Short / Long)
    let seg_y = content_rect.top() + 18.0;
    let seg_w = (right_w - 8.0) / 3.0;
    for (idx, phase) in Phase::ALL.iter().copied().enumerate() {
        let r = Rect::from_min_size(
            pos2(right_x + idx as f32 * (seg_w + 4.0), seg_y),
            vec2(seg_w, 24.0),
        );
        let resp = ui.interact(r, Id::unique(("wisp_pomo_phase", idx)), Sense::click());
        let active = state.pomo.phase == phase;
        let bg = if active {
            with_alpha(WHITE, 0.20 * alpha)
        } else if resp.hovered() {
            with_alpha(PILL_BG, 0.95 * alpha)
        } else {
            with_alpha(PILL_BG, 0.55 * alpha)
        };
        ui.painter().rect_filled(r, CornerRadius::same(12), bg);
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            phase.label(),
            font_medium(11.0),
            with_alpha(if active { WHITE } else { SECONDARY }, alpha),
        );
        if resp.clicked() && !active {
            state.pomo.select(phase);
            state.wake_motion();
        }
    }

    // 2. Duration stepper row (enabled when idle)
    let step_y = seg_y + 42.0;
    let (can_dec, can_inc) = state.pomo.can_adjust();
    let dec_rect = Rect::from_min_size(pos2(right_x, step_y - 12.0), vec2(28.0, 24.0));
    let inc_rect = Rect::from_min_size(
        pos2(right_x + right_w - 28.0, step_y - 12.0),
        vec2(28.0, 24.0),
    );
    let dec_resp = ui.interact(dec_rect, Id::unique("wisp_pomo_dec"), Sense::click());
    let inc_resp = ui.interact(inc_rect, Id::unique("wisp_pomo_inc"), Sense::click());

    ui.painter().rect_filled(
        dec_rect,
        CornerRadius::same(12),
        with_alpha(
            PILL_BG,
            (if can_dec && dec_resp.hovered() {
                0.95
            } else {
                0.60
            }) * alpha,
        ),
    );
    ui.painter().text(
        dec_rect.center(),
        Align2::CENTER_CENTER,
        "−",
        font_medium(14.0),
        with_alpha(if can_dec { WHITE } else { TERTIARY }, alpha),
    );
    ui.painter().rect_filled(
        inc_rect,
        CornerRadius::same(12),
        with_alpha(
            PILL_BG,
            (if can_inc && inc_resp.hovered() {
                0.95
            } else {
                0.60
            }) * alpha,
        ),
    );
    ui.painter().text(
        inc_rect.center(),
        Align2::CENTER_CENTER,
        "+",
        font_medium(14.0),
        with_alpha(if can_inc { WHITE } else { TERTIARY }, alpha),
    );
    ui.painter().text(
        pos2(right_x + right_w * 0.5, step_y),
        Align2::CENTER_CENTER,
        format!("{} min", state.pomo.minutes(state.pomo.phase)),
        font_medium(12.5),
        with_alpha(
            if state.pomo.active() {
                SECONDARY
            } else {
                WHITE
            },
            alpha,
        ),
    );
    if can_dec && dec_resp.clicked() && state.pomo.adjust(-1) {
        state.settings.pomo_minutes = state.pomo.all_minutes();
        actions.settings_changed = true;
    }
    if can_inc && inc_resp.clicked() && state.pomo.adjust(1) {
        state.settings.pomo_minutes = state.pomo.all_minutes();
        actions.settings_changed = true;
    }

    // 3. Action buttons: Start/Pause + Reset
    let btn_y = content_rect.bottom() - 28.0;
    let start_rect =
        Rect::from_center_size(pos2(content_rect.right() - 102.0, btn_y), vec2(96.0, 28.0));
    let reset_rect = Rect::from_center_size(
        pos2(content_rect.right() - pad - 24.0, btn_y),
        vec2(48.0, 28.0),
    );
    let start_resp = ui.interact(start_rect, Id::unique("wisp_pomo_start"), Sense::click());
    let reset_resp = ui.interact(reset_rect, Id::unique("wisp_pomo_reset"), Sense::click());

    ui.painter().rect_filled(
        start_rect,
        CornerRadius::same(14),
        with_alpha(
            ring_color,
            (if start_resp.hovered() { 0.96 } else { 0.84 }) * alpha,
        ),
    );
    ui.painter().text(
        start_rect.center(),
        Align2::CENTER_CENTER,
        if state.pomo.running { "Pause" } else { "Start" },
        font_medium(12.5),
        with_alpha(WHITE, alpha),
    );
    ui.painter().rect_filled(
        reset_rect,
        CornerRadius::same(14),
        with_alpha(
            PILL_BG,
            (if reset_resp.hovered() { 0.95 } else { 0.70 }) * alpha,
        ),
    );
    ui.painter().text(
        reset_rect.center(),
        Align2::CENTER_CENTER,
        "Reset",
        font_medium(11.0),
        with_alpha(SECONDARY, alpha),
    );

    if start_resp.clicked() {
        state.pomo.toggle(now);
        state.wake_motion();
        actions.request_layout_region = true;
    }
    if reset_resp.clicked() {
        state.pomo.reset();
        state.wake_motion();
        actions.request_layout_region = true;
    }
}
