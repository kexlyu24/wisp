//! Calendar page: Monday-first month grid, agenda list, and inline event composer.

use crate::*;

pub(crate) unsafe fn draw_calendar_month_grid(
    dc: Handle,
    s: &State,
    now: &Time,
    year: i32,
    month: u32,
    gx: f64,
    col: f64,
    dx: f64,
    o: f64,
) {
    if o <= 0.005 {
        return;
    }
    const DAY_LABELS: [&str; 31] = [
        "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
        "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
    ];
    let days = tasks::days_in_month(year, month) as i32;
    let first = tasks::first_weekday_of_month(year, month) as i32;
    let event_mask = s.calendar.month_schedule_mask(year, month);
    for day in 1..=days {
        let cell = first + day - 1;
        let (c, r) = ((cell % 7) as f64, (cell / 7) as f64);
        let (x, y) = (gx + c * col, 84. + r * 22.);
        let is_today =
            day == now.day as i32 && month == now.month as u32 && year == now.year as i32;
        let is_selected = day == s.calendar.selected_day as i32
            && month == s.calendar.selected_month
            && year == s.calendar.selected_year;
        let has_event = (event_mask & (1u32 << day as u32)) != 0;

        if is_today {
            pill_alpha_opt(s, x + col / 2. - 10., y, 20., 20., RED, o, dx);
        } else if is_selected {
            pill_alpha_opt(s, x + col / 2. - 10., y, 20., 20., rgb(54, 54, 62), o, dx);
        }

        let text_color = if is_today || is_selected {
            WHITE
        } else if c >= 5. {
            TERTIARY
        } else {
            SECONDARY
        };
        text_opt(
            dc,
            s,
            if is_today || is_selected { 3 } else { 2 },
            DAY_LABELS[(day - 1) as usize],
            text_color,
            x,
            y,
            col,
            20.,
            true,
            o,
            dx,
        );

        if has_event {
            let dot_color = if is_today { WHITE } else { SECONDARY };
            pill_alpha_opt(s, x + col / 2. - 1.5, y + 16., 3., 3., dot_color, o, dx);
        }
    }
}
// Interactive Calendar: Selected day & schedule CRUD on left, interactive month grid & navigation on right.
pub(crate) unsafe fn calendar_page(dc: Handle, s: &State, dx: f64, o: f64) {
    let mut now = Time::default();
    GetLocalTime(&mut now);
    let months = [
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
    let short_months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    // 1. Left pane: the agenda of the selected date.
    let weekdays = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    let sel_m = (s.calendar.selected_month as usize).clamp(1, 12);
    let weekday = tasks::weekday_of(
        s.calendar.selected_year,
        s.calendar.selected_month,
        s.calendar.selected_day,
    ) as usize;
    let is_today = s.calendar.selected_year == now.year as i32
        && s.calendar.selected_month == now.month as u32
        && s.calendar.selected_day == now.day as u32;
    let sel_title = format!(
        "{}, {} {}",
        if is_today {
            "Today"
        } else {
            weekdays[weekday % 7]
        },
        short_months[sel_m - 1],
        s.calendar.selected_day
    );
    // `c` unfolds the composer; `p` fades in the selected day's title and events.
    let c = s.compose_t.clamp(0., 1.);
    let p = s.agenda_t.clamp(0., 1.);
    text_opt(
        dc,
        s,
        6,
        &sel_title,
        WHITE,
        AGENDA_X,
        38. + (1. - p) * 4.,
        AGENDA_W,
        26.,
        false,
        o * (0.35 + 0.65 * p),
        dx,
    );

    // The field: "Add an event" until clicked, then the title being typed.
    let (fx, fy, fw, fh) = (AGENDA_X, AGENDA_FIELD_Y, AGENDA_W, AGENDA_FIELD_H);
    let cal_hover = s.cal_anim.input_hover.clamp(0., 1.);
    let bg = blend_color(rgb(28, 28, 30), rgb(38, 38, 42), cal_hover);
    let inner_bg = blend_color(bg, rgb(30, 30, 32), c);
    glass_surface_opt(
        s,
        fx,
        fy,
        fw,
        fh,
        10.,
        inner_bg,
        0.08 + 0.04 * cal_hover + 0.02 * c,
        o,
        dx,
    );
    if c > 0.001 {
        // The focus ring fades in as the composer opens.
        stroke_round_alpha_opt(
            s,
            fx + 0.75,
            fy + 0.75,
            fw - 1.5,
            fh - 1.5,
            glass_radius(s, fh, 10.) - 0.75,
            1.5,
            BLUE,
            o * c,
            dx,
        );
    }
    let plus = blend_color(SECONDARY, BLUE, c);
    round_opt(s, fx + 10., fy + 14., 10., 2., 1., plus, o, dx);
    round_opt(s, fx + 14., fy + 10., 2., 10., 1., plus, o, dx);
    let (tx, tw) = (fx + 28., fw - 36.);
    input_text(
        dc,
        s,
        &s.input_editors[0],
        &s.cal_input,
        if s.cal_editing {
            "Event title"
        } else {
            "Add an event"
        },
        s.cal_editing,
        1,
        tx,
        fy,
        tw,
        fh,
        dx,
        o,
    );

    // While composing: the time picker and the buttons slide out from under the field.
    // They fade over the second half of the motion, so the list sliding up never shows
    // through a half-faded button.
    let oc = o * ((c - 0.5) / 0.5).clamp(0., 1.);
    if oc > 0.005 {
        let ty = AGENDA_TIME_Y - (1. - c) * 30.;
        text_opt(dc, s, 3, "Time", TERTIARY, fx, ty, 36., 24., false, oc, dx);
        for (bi, (x, label)) in [(fx + 38., "\u{2212}"), (fx + 118., "+")]
            .into_iter()
            .enumerate()
        {
            let bg = blend_color(
                rgb(36, 36, 40),
                rgb(54, 54, 58),
                s.cal_anim.btn_hover[bi].clamp(0., 1.),
            );
            pill_alpha_opt(s, x, ty, 26., 24., bg, oc, dx);
            text_opt(dc, s, 1, label, WHITE, x, ty - 1., 26., 24., true, oc, dx);
        }
        let time_label = s
            .cal_time
            .map(tasks::format_time)
            .unwrap_or_else(|| "All day".into());
        text_opt(
            dc,
            s,
            1,
            &time_label,
            WHITE,
            fx + 64.,
            ty,
            54.,
            24.,
            true,
            oc,
            dx,
        );
        let all_day = s.cal_time.is_none();
        let all_day_h = s.cal_anim.btn_hover[2].clamp(0., 1.);
        let chip_bg = if all_day {
            rgb(64, 64, 70)
        } else {
            blend_color(rgb(28, 28, 32), rgb(46, 46, 50), all_day_h)
        };
        pill_alpha_opt(s, fx + 150., ty, 46., 24., chip_bg, oc, dx);
        let chip_fg = if all_day {
            WHITE
        } else {
            blend_color(SECONDARY, WHITE, all_day_h * 0.85)
        };
        text_opt(
            dc,
            s,
            3,
            "All day",
            chip_fg,
            fx + 150.,
            ty,
            46.,
            24.,
            true,
            oc,
            dx,
        );

        let by = AGENDA_BTN_Y - (1. - c) * 30.;
        let cancel_bg = blend_color(
            rgb(36, 36, 40),
            rgb(54, 54, 58),
            s.cal_anim.btn_hover[3].clamp(0., 1.),
        );
        pill_alpha_opt(s, fx, by, 94., 26., cancel_bg, oc, dx);
        text_opt(dc, s, 1, "Cancel", WHITE, fx, by, 94., 26., true, oc, dx);
        let can_save = !tasks::split_leading_time(&s.cal_input).2.trim().is_empty();
        let save_bg = if !can_save {
            rgb(40, 40, 44)
        } else {
            blend_color(
                WHITE,
                rgb(228, 228, 234),
                s.cal_anim.btn_hover[4].clamp(0., 1.),
            )
        };
        pill_alpha_opt(s, fx + 102., by, 94., 26., save_bg, oc, dx);
        let save_label = if s.cal_editing_id.is_some() {
            "Save"
        } else {
            "Add"
        };
        let save_fg = if can_save { rgb(0, 0, 0) } else { TERTIARY };
        text_opt(
            dc,
            s,
            1,
            save_label,
            save_fg,
            fx + 102.,
            by,
            94.,
            26.,
            true,
            oc,
            dx,
        );
    }

    // The list of the day's events. It follows the composer down; rows that no longer fit
    // fade out, and after a date change the rows fade in one after another.
    let schedules = s.calendar.selected_schedules();
    let (closed_y, open_y) = (AGENDA_FIELD_Y + AGENDA_FIELD_H + 8., AGENDA_BTN_Y + 34.);
    let list_y = closed_y + (open_y - closed_y) * c;
    let rows = s.agenda_rows().1;
    if schedules.is_empty() {
        let oe = o * (1. - c) * p;
        if oe > 0.01 {
            let y = list_y + 26. + (1. - p) * 6.;
            text_opt(
                dc,
                s,
                2,
                "No events",
                SECONDARY,
                fx,
                y,
                fw,
                20.,
                true,
                oe,
                dx,
            );
            text_opt(
                dc,
                s,
                3,
                "Use \u{201c}Add an event\u{201d} to plan this day",
                TERTIARY,
                fx,
                y + 22.,
                fw,
                16.,
                true,
                oe,
                dx,
            );
        }
    } else {
        let (ox, oy) = s.offset();
        let clip_top = list_y - 2.;
        let clip_bot = CAL_H - 6.;
        let r_ref = s.renderer.as_ref().unwrap();
        IntersectClipRect(
            dc,
            s.px(fx - 2. + dx + ox),
            s.px(clip_top + oy),
            s.px(fx + fw + 2. + dx + ox),
            s.px(clip_bot + oy),
        );
        r_ref.set_clip(
            fx - 2. + dx + ox,
            clip_top + oy,
            fw + 4.,
            (clip_bot - clip_top).max(0.),
        );
        if s.cal_anim.row_hover.a > 0.001 && s.cal_anim.row_hover.w > 0. {
            round_alpha_opt(
                s,
                s.cal_anim.row_hover.x,
                s.cal_anim.row_hover.y,
                s.cal_anim.row_hover.w,
                s.cal_anim.row_hover.h,
                8.,
                WHITE,
                0.09 * s.cal_anim.row_hover.a.clamp(0., 1.) * o,
                dx,
            );
        }
        let sp = s.cal_anim.scroll_pos;
        let vis_rows = 5. - 3. * c;
        let max_vis_rows = vis_rows.ceil() as usize;
        let first_idx = (sp.floor() as isize - 1).max(0) as usize;
        let last_idx = ((sp.ceil() as usize) + max_vis_rows + 1).min(schedules.len());
        let vis_bot = list_y + vis_rows * AGENDA_ROW_H;
        for idx in first_idx..last_idx {
            let item = &schedules[idx];
            let slot = idx as f64 - sp;
            let appear = ((p - slot.max(0.) * 0.12) / 0.55).clamp(0., 1.);
            let ry = list_y + slot * AGENDA_ROW_H + (1. - appear) * 6.;
            let top_fade =
                ((ry - (list_y - AGENDA_ROW_H * 0.5)) / (AGENDA_ROW_H * 0.5)).clamp(0., 1.);
            let bot_fade = ((vis_bot - ry) / AGENDA_ROW_H).clamp(0., 1.);
            let or = o * appear * top_fade * bot_fade;
            if or < 0.01 || ry + AGENDA_ROW_H <= clip_top || ry >= clip_bot {
                continue;
            }
            let editing_this = s.cal_editing_id == Some(item.id);
            if editing_this {
                round_alpha_opt(
                    s,
                    fx,
                    ry,
                    fw,
                    AGENDA_ROW_H - 2.,
                    8.,
                    rgb(38, 38, 44),
                    or,
                    dx,
                );
            }
            let row_close_a = if s.cal_anim.row_hover.last == idx as i32 {
                s.cal_anim.row_hover.a.clamp(0., 1.)
            } else {
                0.
            };
            let time = if item.start_time.is_empty() {
                "All day"
            } else {
                item.start_time.as_str()
            };
            text_opt(
                dc,
                s,
                3,
                time,
                SECONDARY,
                fx + 8.,
                ry,
                48.,
                AGENDA_ROW_H - 2.,
                false,
                or,
                dx,
            );
            let title_w = if row_close_a > 0.05 {
                fw - 84.
            } else {
                fw - 64.
            };
            text_opt(
                dc,
                s,
                2,
                &item.title,
                WHITE,
                fx + 58.,
                ry,
                title_w,
                AGENDA_ROW_H - 2.,
                false,
                or,
                dx,
            );
            if row_close_a > 0.01 {
                draw_close_button_t(
                    s,
                    fx + fw - 12.,
                    ry + 13.,
                    s.cal_anim.del_hover_t.clamp(0., 1.),
                    or * row_close_a,
                    dx,
                );
            }
        }
        r_ref.reset_clip();
        SelectClipRgn(dc, null_mut());
        let hidden = schedules.len().saturating_sub(s.cal_scroll + rows);
        // Shown once the composer has settled, so it never sits on top of a sliding row.
        if hidden > 0 && (c < 0.02 || c > 0.98) {
            let more = format!("{} more \u{00b7} scroll", hidden);
            let y = list_y + rows as f64 * AGENDA_ROW_H;
            text_opt(dc, s, 3, &more, TERTIARY, fx, y, fw, 16., true, o * p, dx);
        }
    }

    // Vertical separator
    round_opt(s, 222., 42., 1., 206., 0.5, rgb(40, 40, 44), o, dx);

    // 2. Right pane: Month Grid & Navigation (x: 230. .. 420.)
    let (ox, oy) = s.offset();
    let r_ref = s.renderer.as_ref().unwrap();
    let (out_o, out_dx, in_o, in_dx) = cal_month_mix(s.cal_anim.month_t, s.cal_anim.month_dir);

    // Header navigation (y: 40. .. 62.) — clipped month label transitions directionally.
    IntersectClipRect(
        dc,
        s.px(256. + dx + ox),
        s.px(38. + oy),
        s.px(392. + dx + ox),
        s.px(64. + oy),
    );
    if out_o > 0.005 && s.cal_anim.from_month != (s.calendar.view_year, s.calendar.view_month) {
        let (fy, fm) = s.cal_anim.from_month;
        let old_label = format!("{} {}", months[(fm as usize).clamp(1, 12) - 1], fy);
        text_opt(
            dc,
            s,
            0,
            &old_label,
            WHITE,
            258.,
            40.,
            132.,
            22.,
            true,
            o * out_o,
            dx + out_dx,
        );
    }
    if in_o > 0.005 {
        let vm = (s.calendar.view_month as usize).clamp(1, 12);
        let m_label = format!("{} {}", months[vm - 1], s.calendar.view_year);
        text_opt(
            dc,
            s,
            0,
            &m_label,
            WHITE,
            258.,
            40.,
            132.,
            22.,
            true,
            o * in_o,
            dx + in_dx,
        );
    }
    SelectClipRgn(dc, null_mut());

    let prev_h = s.cal_anim.nav_hover[0].clamp(0., 1.);
    if prev_h > 0.005 {
        round_alpha_opt(s, 232., 40., 22., 22., 5., WHITE, 0.13 * prev_h * o, dx);
    }
    text_opt(
        dc,
        s,
        0,
        "‹",
        blend_color(SECONDARY, WHITE, prev_h),
        232. - prev_h,
        38.,
        22.,
        22.,
        true,
        o,
        dx,
    );

    let next_h = s.cal_anim.nav_hover[1].clamp(0., 1.);
    if next_h > 0.005 {
        round_alpha_opt(s, 394., 40., 22., 22., 5., WHITE, 0.13 * next_h * o, dx);
    }
    text_opt(
        dc,
        s,
        0,
        "›",
        blend_color(SECONDARY, WHITE, next_h),
        394. + next_h,
        38.,
        22.,
        22.,
        true,
        o,
        dx,
    );

    // Weekday labels (y: 66.)
    let col = 26.;
    let gx = CAL_W - 24. - col * 7.;
    for (i, label) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
        text_opt(
            dc,
            s,
            3,
            label,
            TERTIARY,
            gx + i as f64 * col,
            66.,
            col,
            16.,
            true,
            o,
            dx,
        );
    }

    // Days grid (y: 84. .. 218.) — dual-clipped GDI + GDI+ directional month transition.
    IntersectClipRect(
        dc,
        s.px(226. + dx + ox),
        s.px(80. + oy),
        s.px(CAL_W - 14. + dx + ox),
        s.px(222. + oy),
    );
    r_ref.set_clip(226. + dx + ox, 80. + oy, CAL_W - 14. - 226., 222. - 80.);
    if s.cal_anim.day_hover.a > 0.001 && in_o > 0.005 {
        pill_alpha_opt(
            s,
            s.cal_anim.day_hover.x,
            s.cal_anim.day_hover.y,
            20.,
            20.,
            WHITE,
            0.13 * s.cal_anim.day_hover.a.clamp(0., 1.) * o * in_o,
            dx + in_dx,
        );
    }
    if out_o > 0.005 && s.cal_anim.from_month != (s.calendar.view_year, s.calendar.view_month) {
        draw_calendar_month_grid(
            dc,
            s,
            &now,
            s.cal_anim.from_month.0,
            s.cal_anim.from_month.1,
            gx,
            col,
            dx + out_dx,
            o * out_o,
        );
    }
    if in_o > 0.005 {
        draw_calendar_month_grid(
            dc,
            s,
            &now,
            s.calendar.view_year,
            s.calendar.view_month,
            gx,
            col,
            dx + in_dx,
            o * in_o,
        );
    }
    r_ref.reset_clip();
    SelectClipRgn(dc, null_mut());

    // "Today" button below calendar grid (y: 224. .. 246.)
    let today_h = s.cal_anim.nav_hover[2].clamp(0., 1.);
    let today_btn_bg = blend_color(rgb(28, 28, 32), rgb(48, 48, 54), today_h);
    pill_opt(s, 350., 224., 66., 22., today_btn_bg, o, dx);
    text_opt(
        dc,
        s,
        3,
        "Today",
        blend_color(SECONDARY, WHITE, today_h),
        350.,
        224.,
        66.,
        22.,
        true,
        o,
        dx,
    );
}
