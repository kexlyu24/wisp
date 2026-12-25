//! To-do checklist page.

use crate::*;

pub(crate) unsafe fn todo_page(dc: Handle, s: &State, dx: f64, o: f64) {
    let (fx, fy, fw, fh) = (24., 44., TODO_W - 48., 30.);
    let ft = s.todo_anim.focus_t.clamp(0., 1.);
    let todo_hover = s.todo_anim.input_hover.clamp(0., 1.);
    let bg = blend_color(rgb(28, 28, 30), rgb(38, 38, 42), todo_hover);
    let inner_bg = blend_color(bg, rgb(30, 30, 32), ft);
    glass_surface_opt(
        s,
        fx,
        fy,
        fw,
        fh,
        10.,
        inner_bg,
        0.08 + 0.04 * todo_hover + 0.02 * ft,
        o,
        dx,
    );
    if ft > 0.001 {
        stroke_round_alpha_opt(
            s,
            fx + 0.75,
            fy + 0.75,
            fw - 1.5,
            fh - 1.5,
            glass_radius(s, fh, 10.) - 0.75,
            1.5,
            BLUE,
            o * ft,
            dx,
        );
    }
    let plus = blend_color(TERTIARY, BLUE, ft);
    round_opt(s, fx + 10., fy + 14., 10., 2., 1., plus, o, dx);
    round_opt(s, fx + 14., fy + 10., 2., 10., 1., plus, o, dx);
    let (tx, tw) = (fx + 28., fw - 40.);
    input_text(
        dc,
        s,
        &s.todo_editor,
        &s.todo_input,
        "Add a task",
        s.todo_editing,
        1,
        tx,
        fy,
        tw,
        fh,
        dx,
        o,
    );
    let n = s.todos.len();
    if n == 0 {
        text_opt(
            dc,
            s,
            1,
            "No tasks yet",
            TERTIARY,
            0.,
            ROW_Y0 + 20.,
            TODO_W,
            22.,
            true,
            o,
            dx,
        );
        text_opt(
            dc,
            s,
            2,
            "Type above and press Enter",
            rgb(72, 72, 76),
            0.,
            ROW_Y0 + 42.,
            TODO_W,
            18.,
            true,
            o,
            dx,
        );
        return;
    }
    let (ox, oy) = s.offset();
    let list_top = ROW_Y0;
    let list_bot = ROW_Y0 + TODO_ROWS as f64 * ROW_H;
    let r_ref = s.renderer.as_ref().unwrap();
    IntersectClipRect(
        dc,
        s.px(16. + dx + ox),
        s.px(list_top - 2. + oy),
        s.px(TODO_W - 16. + dx + ox),
        s.px(list_bot + 2. + oy),
    );
    r_ref.set_clip(
        16. + dx + ox,
        list_top - 2. + oy,
        TODO_W - 32.,
        list_bot - list_top + 4.,
    );
    if s.todo_anim.row_hover.a > 0.001 && s.todo_anim.row_hover.w > 0. {
        round_alpha_opt(
            s,
            s.todo_anim.row_hover.x,
            s.todo_anim.row_hover.y,
            s.todo_anim.row_hover.w,
            s.todo_anim.row_hover.h,
            8.,
            WHITE,
            0.09 * s.todo_anim.row_hover.a.clamp(0., 1.) * o,
            dx,
        );
    }
    let sp = s.todo_anim.scroll_pos;
    let first_idx = (sp.floor() as isize - 1).max(0) as usize;
    let last_idx = ((sp.ceil() as usize) + TODO_ROWS + 1).min(n);
    for i in first_idx..last_idx {
        let todo = &s.todos[i];
        let y = ROW_Y0 + (i as f64 - sp) * ROW_H;
        let cy = y + ROW_H / 2.;
        let top_fade = ((y - (list_top - ROW_H * 0.5)) / (ROW_H * 0.5)).clamp(0., 1.);
        let bot_fade = ((list_bot - y) / ROW_H).clamp(0., 1.);
        let ro = o * top_fade * bot_fade;
        if ro <= 0.005 || y + ROW_H <= list_top - 2. || y >= list_bot + 2. {
            continue;
        }
        let close_a = if s.todo_anim.row_hover.last == i as i32 {
            s.todo_anim.row_hover.a.clamp(0., 1.)
        } else {
            0.
        };
        let chk_t = s
            .todo_anim
            .checks
            .get(i)
            .map(|&(t, _)| t.clamp(0., 1.))
            .unwrap_or(if todo.done { 1. } else { 0. });
        if chk_t < 0.995 {
            ring_alpha_opt(
                s,
                36.,
                cy,
                9.,
                1.6,
                0.,
                360.,
                blend_color(rgb(92, 92, 96), SECONDARY, close_a),
                ro * (1. - chk_t),
                dx,
            );
        }
        if chk_t > 0.005 {
            let d = 12. + 6. * chk_t;
            pill_alpha_opt(s, 36. - d / 2., cy - d / 2., d, d, BLUE, ro * chk_t, dx);
            let check_o = ((chk_t - 0.35) / 0.65).clamp(0., 1.);
            if check_o > 0.005 {
                polygon_alpha_opt(
                    s,
                    [
                        (31.4, cy + 0.2),
                        (34.4, cy + 3.4),
                        (40.8, cy - 3.),
                        (39.5, cy - 4.3),
                        (34.4, cy + 0.8),
                        (32.7, cy - 1.1),
                    ],
                    WHITE,
                    ro * check_o,
                    dx,
                );
            }
        }
        text_opt(
            dc,
            s,
            1,
            &todo.text,
            blend_color(WHITE, TERTIARY, chk_t),
            54.,
            y,
            TODO_W - 106.,
            ROW_H,
            false,
            ro,
            dx,
        );
        if close_a > 0.01 {
            draw_close_button_t(
                s,
                400.,
                cy,
                s.todo_anim.del_hover_t.clamp(0., 1.),
                ro * close_a,
                dx,
            );
        }
    }
    r_ref.reset_clip();
    SelectClipRgn(dc, null_mut());
    if n > TODO_ROWS {
        let track = ROW_H * TODO_ROWS as f64;
        let h = (track * TODO_ROWS as f64 / n as f64).max(14.);
        let ratio = (s.todo_anim.scroll_pos / (n - TODO_ROWS) as f64).clamp(0., 1.);
        let y = ROW_Y0 + (track - h) * ratio;
        pill_opt(s, TODO_W - 14., y, 3., h, rgb(72, 72, 76), o, dx);
    }
}
