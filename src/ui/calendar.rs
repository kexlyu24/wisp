//! Expanded Calendar & user-typed Schedule tab rendered in `egui`.
//! Strictly shows only events typed by the user; never invents or imports events.
#![allow(dead_code)]

use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Ui};

use crate::state::{local_now, AppState, TextFocusTarget, PAD};
use crate::tasks::{days_in_month, first_weekday_of_month};
use crate::ui::theme::{
    font_medium, font_regular, with_alpha, BLUE, CARD_BG, PILL_BG, RED, SECONDARY, TERTIARY, WHITE,
};
use crate::ui::{styled_text_input, UiActions};

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAY_HEADERS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

fn format_hm(mins: u32) -> String {
    let clamped = mins % (24 * 60);
    format!("{:02}:{:02}", clamped / 60, clamped % 60)
}

fn parse_hm(s: &str) -> Option<u32> {
    let mut parts = s.split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    if h < 24 && m < 60 {
        Some(h * 60 + m)
    } else {
        None
    }
}

/// Draws the Calendar + Agenda/Composer tab inside `content_rect`.
/// Returns `true` if the composer text input holds keyboard focus this frame.
pub(crate) fn draw_calendar_tab(
    ui: &mut Ui,
    state: &mut AppState,
    content_rect: Rect,
    alpha: f32,
    actions: &mut UiActions,
) -> bool {
    if alpha <= 0.01 {
        return false;
    }

    let pad = PAD as f32;
    let today = local_now();
    let left_w = 198.0f32;
    let left_rect = Rect::from_min_max(
        pos2(content_rect.left() + pad, content_rect.top() + 8.0),
        pos2(
            content_rect.left() + pad + left_w,
            content_rect.bottom() - 10.0,
        ),
    );
    let right_rect = Rect::from_min_max(
        pos2(left_rect.right() + 12.0, content_rect.top() + 8.0),
        pos2(content_rect.right() - pad, content_rect.bottom() - 10.0),
    );

    // ── Left: Month grid ─────────────────────────────────────────────────────
    let month_idx = state.calendar.view_month.saturating_sub(1).min(11) as usize;
    let header_y = left_rect.top() + 11.0;
    ui.painter().text(
        pos2(left_rect.left() + 2.0, header_y),
        Align2::LEFT_CENTER,
        format!("{} {}", MONTH_NAMES[month_idx], state.calendar.view_year),
        font_medium(12.5),
        with_alpha(WHITE, alpha),
    );

    let prev_rect =
        Rect::from_center_size(pos2(left_rect.right() - 34.0, header_y), vec2(20.0, 20.0));
    let next_rect =
        Rect::from_center_size(pos2(left_rect.right() - 10.0, header_y), vec2(20.0, 20.0));
    let today_rect =
        Rect::from_center_size(pos2(prev_rect.left() - 24.0, header_y), vec2(38.0, 18.0));
    let today_resp = ui.interact(today_rect, Id::unique("wisp_cal_today"), Sense::click());
    if state.calendar.view_year != today.year as i32
        || state.calendar.view_month != today.month as u32
        || state.calendar.selected_day != today.day as u32
    {
        ui.painter().rect_filled(
            today_rect,
            CornerRadius::same(9),
            with_alpha(
                PILL_BG,
                (if today_resp.hovered() { 1.0 } else { 0.72 }) * alpha,
            ),
        );
        ui.painter().text(
            today_rect.center(),
            Align2::CENTER_CENTER,
            "Today",
            font_medium(9.5),
            with_alpha(if today_resp.hovered() { WHITE } else { RED }, alpha),
        );
        if today_resp.clicked() {
            state
                .calendar
                .select_date(today.year as i32, today.month as u32, today.day as u32);
            state.calendar.view_year = today.year as i32;
            state.calendar.view_month = today.month as u32;
        }
    }
    let prev_resp = ui.interact(prev_rect, Id::unique("wisp_cal_prev"), Sense::click());
    let next_resp = ui.interact(next_rect, Id::unique("wisp_cal_next"), Sense::click());
    for (r, resp, glyph) in [(prev_rect, &prev_resp, "‹"), (next_rect, &next_resp, "›")] {
        if resp.hovered() {
            ui.painter()
                .circle_filled(r.center(), 9.0, with_alpha(WHITE, 0.10 * alpha));
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            glyph,
            font_medium(13.0),
            with_alpha(if resp.hovered() { WHITE } else { SECONDARY }, alpha),
        );
    }
    if prev_resp.clicked() {
        state.calendar.prev_month();
    }
    if next_resp.clicked() {
        state.calendar.next_month();
    }

    // Weekday column headers
    let cell_w = left_w / 7.0;
    let cell_h = 24.0f32;
    let dow_y = left_rect.top() + 30.0;
    for (col, label) in DAY_HEADERS.iter().enumerate() {
        ui.painter().text(
            pos2(left_rect.left() + (col as f32 + 0.5) * cell_w, dow_y),
            Align2::CENTER_CENTER,
            *label,
            font_medium(10.0),
            with_alpha(TERTIARY, alpha),
        );
    }

    let first_dow =
        first_weekday_of_month(state.calendar.view_year, state.calendar.view_month) as usize;
    let dim = days_in_month(state.calendar.view_year, state.calendar.view_month);
    let mask = state
        .calendar
        .month_schedule_mask(state.calendar.view_year, state.calendar.view_month);
    let grid_y0 = dow_y + 12.0;

    for day in 1..=dim {
        let slot = first_dow + (day as usize - 1);
        let col = slot % 7;
        let row = slot / 7;
        let cell_rect = Rect::from_min_size(
            pos2(
                left_rect.left() + col as f32 * cell_w,
                grid_y0 + row as f32 * cell_h,
            ),
            vec2(cell_w, cell_h),
        );
        let resp = ui.interact(cell_rect, Id::unique(("wisp_cal_day", day)), Sense::click());
        let is_today = state.calendar.view_year == today.year as i32
            && state.calendar.view_month == today.month as u32
            && day == today.day as u32;
        let is_selected = state.calendar.view_year == state.calendar.selected_year
            && state.calendar.view_month == state.calendar.selected_month
            && day == state.calendar.selected_day;

        if is_selected {
            ui.painter()
                .circle_filled(cell_rect.center(), 10.0, with_alpha(RED, alpha));
        } else if resp.hovered() {
            ui.painter()
                .circle_filled(cell_rect.center(), 10.0, with_alpha(WHITE, 0.10 * alpha));
        }

        let txt_col = if is_selected {
            WHITE
        } else if is_today {
            RED
        } else {
            SECONDARY
        };
        ui.painter().text(
            cell_rect.center(),
            Align2::CENTER_CENTER,
            format!("{day}"),
            if is_selected || is_today {
                font_medium(11.0)
            } else {
                font_regular(11.0)
            },
            with_alpha(txt_col, alpha),
        );

        // User-typed event indicator dot
        if (mask & (1u32 << (day - 1))) != 0 {
            ui.painter().circle_filled(
                pos2(cell_rect.center().x, cell_rect.bottom() - 2.0),
                1.6,
                with_alpha(if is_selected { WHITE } else { RED }, alpha),
            );
        }

        if resp.clicked() {
            state
                .calendar
                .select_date(state.calendar.view_year, state.calendar.view_month, day);
            state.cal_editing = false;
            state.cal_editing_id = None;
        }
    }

    // ── Right: Agenda list or inline Event Composer ──────────────────────────
    ui.painter().rect_filled(
        right_rect,
        CornerRadius::same(12),
        with_alpha(CARD_BG, 0.70 * alpha),
    );

    let inner = right_rect.shrink(10.0);
    let mut text_focused = false;

    if state.cal_editing {
        ui.painter().text(
            pos2(inner.left(), inner.top() + 8.0),
            Align2::LEFT_CENTER,
            if state.cal_editing_id.is_some() {
                "Edit event"
            } else {
                "New event"
            },
            font_medium(12.0),
            with_alpha(WHITE, alpha),
        );

        let input_rect = Rect::from_min_size(
            pos2(inner.left(), inner.top() + 24.0),
            vec2(inner.width(), 28.0),
        );
        let req_focus = state.request_text_focus == Some(TextFocusTarget::CalTitle);
        if req_focus {
            state.request_text_focus = None;
        }
        let (edit_resp, submitted) = styled_text_input(
            ui,
            Id::unique("wisp_cal_title_input"),
            input_rect,
            &mut state.cal_input,
            "Event title…",
            100,
            alpha,
            req_focus,
        );
        if edit_resp.has_focus() {
            text_focused = true;
            state.text_focus = TextFocusTarget::CalTitle;
        }

        // Time row: All-day toggle + 15-min stepper
        let time_y = input_rect.bottom() + 20.0;
        let allday_rect = Rect::from_min_size(pos2(inner.left(), time_y - 11.0), vec2(54.0, 22.0));
        let allday_resp = ui.interact(allday_rect, Id::unique("wisp_cal_allday"), Sense::click());
        let is_allday = state.cal_time.is_none();
        ui.painter().rect_filled(
            allday_rect,
            CornerRadius::same(11),
            with_alpha(if is_allday { RED } else { PILL_BG }, alpha),
        );
        ui.painter().text(
            allday_rect.center(),
            Align2::CENTER_CENTER,
            "All day",
            font_medium(10.5),
            with_alpha(if is_allday { WHITE } else { SECONDARY }, alpha),
        );
        if allday_resp.clicked() {
            state.cal_time = if is_allday { Some(9 * 60) } else { None };
        }

        if let Some(mins) = state.cal_time {
            let dec_rect = Rect::from_min_size(
                pos2(allday_rect.right() + 8.0, time_y - 11.0),
                vec2(22.0, 22.0),
            );
            let inc_rect =
                Rect::from_min_size(pos2(inner.right() - 22.0, time_y - 11.0), vec2(22.0, 22.0));
            let dec_resp = ui.interact(dec_rect, Id::unique("wisp_cal_time_dec"), Sense::click());
            let inc_resp = ui.interact(inc_rect, Id::unique("wisp_cal_time_inc"), Sense::click());
            for (r, resp, glyph) in [(dec_rect, &dec_resp, "−"), (inc_rect, &inc_resp, "+")] {
                ui.painter().rect_filled(
                    r,
                    CornerRadius::same(11),
                    with_alpha(PILL_BG, (if resp.hovered() { 1.0 } else { 0.75 }) * alpha),
                );
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    glyph,
                    font_medium(12.0),
                    with_alpha(WHITE, alpha),
                );
            }
            ui.painter().text(
                pos2((dec_rect.right() + inc_rect.left()) * 0.5, time_y),
                Align2::CENTER_CENTER,
                format_hm(mins),
                font_medium(12.0),
                with_alpha(WHITE, alpha),
            );
            if dec_resp.clicked() {
                state.cal_time = Some((mins + 24 * 60 - 15) % (24 * 60));
            }
            if inc_resp.clicked() {
                state.cal_time = Some((mins + 15) % (24 * 60));
            }
        }

        // Save / Cancel buttons
        let btn_y = inner.bottom() - 14.0;
        let save_rect =
            Rect::from_min_size(pos2(inner.right() - 56.0, btn_y - 12.0), vec2(56.0, 24.0));
        let cancel_rect = Rect::from_min_size(
            pos2(save_rect.left() - 62.0, btn_y - 12.0),
            vec2(56.0, 24.0),
        );
        let save_resp = ui.interact(save_rect, Id::unique("wisp_cal_save"), Sense::click());
        let cancel_resp = ui.interact(cancel_rect, Id::unique("wisp_cal_cancel"), Sense::click());

        ui.painter().rect_filled(
            cancel_rect,
            CornerRadius::same(12),
            with_alpha(
                PILL_BG,
                (if cancel_resp.hovered() { 1.0 } else { 0.75 }) * alpha,
            ),
        );
        ui.painter().text(
            cancel_rect.center(),
            Align2::CENTER_CENTER,
            "Cancel",
            font_medium(11.0),
            with_alpha(SECONDARY, alpha),
        );
        let can_save = !state.cal_input.trim().is_empty();
        ui.painter().rect_filled(
            save_rect,
            CornerRadius::same(12),
            with_alpha(if can_save { RED } else { PILL_BG }, alpha),
        );
        ui.painter().text(
            save_rect.center(),
            Align2::CENTER_CENTER,
            "Save",
            font_medium(11.0),
            with_alpha(if can_save { WHITE } else { TERTIARY }, alpha),
        );

        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if cancel_resp.clicked() || escape {
            state.cal_editing = false;
            state.cal_editing_id = None;
            state.cal_input.clear();
            text_focused = false;
        } else if (save_resp.clicked() || submitted) && can_save {
            let raw_title = state.cal_input.trim();
            let (parsed_start, parsed_end, rest) = crate::tasks::split_leading_time(raw_title);
            let (start_str, end_str, title) = if let Some(st) = parsed_start {
                (
                    format_hm(st),
                    parsed_end.map(format_hm).unwrap_or_default(),
                    rest,
                )
            } else {
                (
                    state.cal_time.map(format_hm).unwrap_or_default(),
                    state.cal_end.clone(),
                    raw_title.to_string(),
                )
            };
            let changed = if let Some(id) = state.cal_editing_id {
                state
                    .calendar
                    .edit_schedule(id, &start_str, &end_str, &title, "")
            } else {
                state
                    .calendar
                    .add_schedule(&start_str, &end_str, &title, "")
                    .is_some()
            };
            if changed {
                actions.calendar_changed = true;
            }
            state.cal_editing = false;
            state.cal_editing_id = None;
            state.cal_input.clear();
            text_focused = false;
        }
    } else {
        // Agenda header + "+ Add" button
        let date_label = state.calendar.selected_date_str();
        ui.painter().text(
            pos2(inner.left(), inner.top() + 8.0),
            Align2::LEFT_CENTER,
            date_label,
            font_medium(12.0),
            with_alpha(WHITE, alpha),
        );
        let add_rect = Rect::from_min_size(
            pos2(inner.right() - 44.0, inner.top() - 2.0),
            vec2(44.0, 20.0),
        );
        let add_resp = ui.interact(add_rect, Id::unique("wisp_cal_add"), Sense::click());
        ui.painter().rect_filled(
            add_rect,
            CornerRadius::same(10),
            with_alpha(RED, (if add_resp.hovered() { 0.96 } else { 0.84 }) * alpha),
        );
        ui.painter().text(
            add_rect.center(),
            Align2::CENTER_CENTER,
            "+ Add",
            font_medium(10.5),
            with_alpha(WHITE, alpha),
        );
        if add_resp.clicked() {
            state.cal_editing = true;
            state.cal_editing_id = None;
            state.cal_input.clear();
            state.cal_end.clear();
            state.cal_time = Some(9 * 60);
            state.request_text_focus = Some(TextFocusTarget::CalTitle);
        }

        // Scrollable event rows
        let rows: Vec<(u64, String, String, String)> = state
            .calendar
            .selected_schedules()
            .into_iter()
            .map(|s| {
                (
                    s.id,
                    s.start_time.clone(),
                    s.end_time.clone(),
                    s.title.clone(),
                )
            })
            .collect();

        let list_rect = Rect::from_min_max(pos2(inner.left(), inner.top() + 26.0), inner.max);
        if rows.is_empty() {
            ui.painter().text(
                list_rect.center(),
                Align2::CENTER_CENTER,
                "No events",
                font_regular(11.5),
                with_alpha(TERTIARY, alpha),
            );
        } else {
            let mut delete_id: Option<u64> = None;
            let mut edit_row: Option<(u64, String, String, String)> = None;
            ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("wisp_cal_agenda_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (id, start, end, title) in &rows {
                            let (row_rect, row_resp) = ui
                                .allocate_exact_size(vec2(list_rect.width(), 32.0), Sense::click());
                            ui.painter().rect_filled(
                                row_rect,
                                CornerRadius::same(8),
                                with_alpha(
                                    PILL_BG,
                                    (if row_resp.hovered() { 0.90 } else { 0.55 }) * alpha,
                                ),
                            );
                            // Red vertical indicator bar
                            let bar = Rect::from_min_size(
                                pos2(row_rect.left() + 6.0, row_rect.top() + 6.0),
                                vec2(2.5, row_rect.height() - 12.0),
                            );
                            ui.painter().rect_filled(
                                bar,
                                CornerRadius::same(1),
                                with_alpha(RED, alpha),
                            );

                            let del_rect = Rect::from_center_size(
                                pos2(row_rect.right() - 12.0, row_rect.center().y),
                                vec2(18.0, 18.0),
                            );
                            let del_resp = ui.interact(
                                del_rect,
                                Id::unique(("wisp_cal_del", *id)),
                                Sense::click(),
                            );
                            ui.painter().text(
                                del_rect.center(),
                                Align2::CENTER_CENTER,
                                "×",
                                font_medium(12.0),
                                with_alpha(
                                    if del_resp.hovered() { WHITE } else { TERTIARY },
                                    alpha,
                                ),
                            );

                            let time_txt = if start.is_empty() {
                                "All day"
                            } else {
                                start.as_str()
                            };
                            let clip = Rect::from_min_max(
                                pos2(bar.right() + 6.0, row_rect.top()),
                                pos2(del_rect.left() - 4.0, row_rect.bottom()),
                            );
                            let p = ui.painter().with_clip_rect(clip);
                            p.text(
                                pos2(clip.left(), row_rect.top() + 5.0),
                                Align2::LEFT_TOP,
                                title,
                                font_medium(11.5),
                                with_alpha(WHITE, alpha),
                            );
                            p.text(
                                pos2(clip.left(), row_rect.top() + 18.0),
                                Align2::LEFT_TOP,
                                time_txt,
                                font_regular(9.5),
                                with_alpha(TERTIARY, alpha),
                            );

                            if del_resp.clicked() {
                                delete_id = Some(*id);
                            } else if row_resp.clicked() {
                                edit_row = Some((*id, start.clone(), end.clone(), title.clone()));
                            }
                            ui.add_space(4.0);
                        }
                    });
            });

            if let Some(id) = delete_id {
                if state.calendar.delete_schedule(id) {
                    actions.calendar_changed = true;
                }
            } else if let Some((id, start, end, title)) = edit_row {
                state.cal_editing = true;
                state.cal_editing_id = Some(id);
                state.cal_input = title;
                state.cal_time = parse_hm(&start);
                state.cal_end = end;
                state.request_text_focus = Some(TextFocusTarget::CalTitle);
            }
        }
    }

    let _ = BLUE;
    text_focused
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_headers_are_monday_first_matching_tasks() {
        assert_eq!(DAY_HEADERS, ["M", "T", "W", "T", "F", "S", "S"]);
        // 2026-12-01 is a Tuesday -> first_weekday_of_month returns 1 (Monday=0, Tuesday=1)
        let dow = first_weekday_of_month(2026, 12) as usize;
        assert_eq!(dow, 1);
        assert_eq!(DAY_HEADERS[dow], "T");
    }
}
