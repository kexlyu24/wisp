//! File Shelf page, card/folder tiles, and web-drop alert view.

use crate::*;

pub(crate) unsafe fn shelf_tile(
    dc: Handle,
    s: &State,
    item: &ShelfItem,
    x: f64,
    y: f64,
    opacity: f64,
    extra_dx: f64,
) {
    let kind = classify_file(item);
    let cx = x + CARD_W / 2.;
    if kind == FileKind::Folder {
        let (fx, fy) = (cx - 25., y + 16.);
        round_opt(
            s,
            fx,
            fy,
            20.,
            10.,
            3.,
            rgb(58, 124, 204),
            opacity,
            extra_dx,
        );
        round_opt(
            s,
            fx,
            fy + 4.,
            50.,
            38.,
            5.,
            rgb(58, 124, 204),
            opacity,
            extra_dx,
        );
        round_opt(
            s,
            fx,
            fy + 10.,
            50.,
            32.,
            5.,
            rgb(98, 168, 240),
            opacity,
            extra_dx,
        );
        if item.is_group() {
            text_opt(
                dc,
                s,
                3,
                &item.children.len().to_string(),
                rgb(232, 242, 255),
                fx,
                fy + 12.,
                50.,
                30.,
                true,
                opacity,
                extra_dx,
            );
        }
    } else {
        let (px, py) = (cx - 19., y + 10.);
        let page = rgb(236, 236, 240);
        let accent = file_kind_color(kind);
        polygon_opt(
            s,
            [
                (px, py),
                (px + 28., py),
                (px + 38., py + 10.),
                (px + 38., py + 48.),
                (px, py + 48.),
            ],
            page,
            opacity,
            extra_dx,
        );
        polygon_opt(
            s,
            [(px + 28., py), (px + 28., py + 10.), (px + 38., py + 10.)],
            rgb(186, 186, 194),
            opacity,
            extra_dx,
        );
        if matches!(kind, FileKind::Document | FileKind::Generic) {
            for (i, w) in [18., 24., 14.].iter().enumerate() {
                round_opt(
                    s,
                    px + 7.,
                    py + 14. + i as f64 * 5.,
                    *w,
                    2.,
                    1.,
                    rgb(196, 196, 204),
                    opacity,
                    extra_dx,
                );
            }
        } else {
            draw_file_icon_opt(s, kind, cx - 8., py + 10., accent, page, opacity, extra_dx);
        }
        let ext: String = item.ext.to_uppercase().chars().take(4).collect();
        if !ext.is_empty() {
            text_opt(
                dc,
                s,
                3,
                &ext,
                accent,
                px,
                py + 31.,
                38.,
                14.,
                true,
                opacity,
                extra_dx,
            );
        }
    }
    text_opt(
        dc,
        s,
        2,
        &truncate_filename(&item.name, 16),
        WHITE,
        x + 4.,
        y + 66.,
        CARD_W - 8.,
        18.,
        true,
        opacity,
        extra_dx,
    );
    text_opt(
        dc,
        s,
        3,
        &item.size_str,
        SECONDARY,
        x + 4.,
        y + 85.,
        CARD_W - 8.,
        16.,
        true,
        opacity,
        extra_dx,
    );
}
// Four rounded bars in the artwork's tint, like the Now Playing activity indicator.

pub(crate) unsafe fn shelf_page(dc: Handle, s: &State, dx: f64, o: f64) {
    if s.web_drop_rx.is_some() {
        text_opt(
            dc,
            s,
            3,
            "Downloading image...",
            SECONDARY,
            24.,
            42.,
            page_w(TAB_SHELF) - 48.,
            18.,
            false,
            o,
            dx,
        );
    }
    if let Some(folder_idx) = s.active_folder {
        if folder_idx < s.shelf_items.len() && s.shelf_items[folder_idx].is_group() {
            let ft = s.shelf_anim.folder_t.clamp(0., 1.);
            let bx = s.breadcrumb_x() - (1. - ft) * 8.;
            let bo = o * ft;
            let bc_h = s.shelf_anim.breadcrumb_hover.clamp(0., 1.);
            if bc_h > 0.005 {
                let alpha = if s.pressed == 120 { 0.16 } else { 0.11 } * bc_h * bo;
                pill_alpha_opt(s, bx, 10., 130., 24., WHITE, alpha, dx);
            }
            let label = format!("‹  Shelf  /  {}", s.shelf_items[folder_idx].name);
            text_opt(
                dc,
                s,
                2,
                &label,
                blend_color(SECONDARY, WHITE, bc_h),
                bx,
                12.,
                130.,
                20.,
                true,
                bo,
                dx,
            );
        }
    }
    let items = s.current_items();
    if items.is_empty() {
        let (zx, zy, zw, zh) = (24., CARD_Y, EXP_W - 48., EXP_H - 16. - CARD_Y);
        let dh = s.shelf_anim.drop_hover.clamp(0., 1.);
        let border = blend_color(rgb(46, 46, 50), rgb(82, 82, 88), dh);
        let fill = if s.pressed == 200 && dh > 0.1 {
            rgb(24, 24, 26)
        } else {
            blend_color(rgb(8, 8, 9), rgb(18, 18, 22), dh)
        };
        if is_glass(s) {
            let press = if s.pressed == 200 { 0.04 } else { 0. };
            let fill = 0.05 + 0.04 * dh + press;
            glass_surface_opt(s, zx, zy, zw, zh, 14., border, fill, o, dx);
        } else {
            round_opt(s, zx, zy, zw, zh, 16., border, o, dx);
            round_opt(s, zx + 1., zy + 1., zw - 2., zh - 2., 15., fill, o, dx);
        }
        icon_opt(
            s,
            4,
            EXP_W / 2. - 12.,
            zy + 30. - dh * 1.5,
            blend_color(SECONDARY, WHITE, dh),
            o,
            dx,
        );
        text_opt(
            dc,
            s,
            0,
            "Drop files here",
            WHITE,
            zx,
            zy + 60.,
            zw,
            22.,
            true,
            o,
            dx,
        );
        text_opt(
            dc,
            s,
            2,
            "or click to choose files",
            SECONDARY,
            zx,
            zy + 82.,
            zw,
            18.,
            true,
            o,
            dx,
        );
        return;
    }
    let count = items.len();
    let total_w = count as f64 * CARD_W + (count.saturating_sub(1)) as f64 * CARD_GAP;
    let start_x = if count <= 4 {
        (EXP_W - total_w) / 2.
    } else {
        24. - s.shelf_anim.scroll_pos
    };
    let ft = s.shelf_anim.folder_t.clamp(0., 1.);
    let folder_o = o * (0.35 + 0.65 * ft);
    let folder_dy = (1. - ft) * 6.;
    let (ox, oy) = s.offset();
    let r_ref = s.renderer.as_ref().unwrap();
    if count > 4 {
        IntersectClipRect(
            dc,
            s.px(16. + dx + ox),
            s.px(CARD_Y - 6. + oy),
            s.px(EXP_W - 16. + dx + ox),
            s.px(CARD_Y + CARD_H + 10. + oy),
        );
        r_ref.set_clip(16. + dx + ox, CARD_Y - 6. + oy, EXP_W - 32., CARD_H + 16.);
    }
    if !s.is_dragging && s.shelf_anim.card_hover.a > 0.001 && s.shelf_anim.card_hover.w > 0. {
        round_alpha_opt(
            s,
            s.shelf_anim.card_hover.x,
            s.shelf_anim.card_hover.y + folder_dy,
            s.shelf_anim.card_hover.w,
            s.shelf_anim.card_hover.h,
            14.,
            WHITE,
            0.10 * s.shelf_anim.card_hover.a.clamp(0., 1.) * folder_o,
            dx,
        );
    }
    for (idx, item) in items.iter().enumerate() {
        let card_x = start_x + idx as f64 * (CARD_W + CARD_GAP);
        let card_y = CARD_Y + folder_dy;
        if card_x + CARD_W < 0. || card_x > EXP_W {
            continue;
        }
        let edge_fade = if count > 4 {
            let left_f = ((card_x - 2.) / 22.).clamp(0., 1.);
            let right_f = ((EXP_W - 2. - (card_x + CARD_W)) / 22.).clamp(0., 1.);
            left_f * right_f
        } else {
            1.
        };
        let is_drag_source =
            s.is_dragging && s.drag_source == Some(idx) && s.active_folder.is_none();
        let co = if is_drag_source {
            folder_o * 0.3 * edge_fade
        } else {
            folder_o * edge_fade
        };
        if co <= 0.005 {
            continue;
        }
        let is_drop_target = s.active_folder.is_none()
            && (s.drag_target == Some(idx) || s.ole_drag_target == Some(idx));
        if is_drop_target {
            round_alpha_opt(s, card_x, card_y, CARD_W, CARD_H, 14., BLUE, 0.22 * co, dx);
            stroke_round_alpha_opt(
                s,
                card_x + 1.,
                card_y + 1.,
                CARD_W - 2.,
                CARD_H - 2.,
                13.,
                2.,
                BLUE,
                co,
                dx,
            );
        }
        shelf_tile(dc, s, item, card_x, card_y, co, dx);
        let close_a = if !s.is_dragging && s.shelf_anim.card_hover.last == idx as i32 {
            s.shelf_anim.card_hover.a.clamp(0., 1.)
        } else {
            0.
        };
        if close_a > 0.01 {
            draw_close_button_t(
                s,
                card_x + CLOSE_DX,
                card_y + CLOSE_DY,
                s.shelf_anim.rem_hover_t.clamp(0., 1.),
                co * close_a,
                dx,
            );
        }
    }
    if count > 4 {
        r_ref.reset_clip();
        SelectClipRgn(dc, null_mut());
    }
    if s.is_dragging && s.active_folder.is_none() {
        if let Some(src_idx) = s.drag_source {
            if src_idx < s.shelf_items.len() {
                let (mx, my) = s.drag_current_pos;
                let (fx, fy) = (mx - CARD_W * 0.5, my - CARD_H * 0.5);
                solid_opt(
                    s,
                    fx,
                    fy,
                    CARD_W,
                    CARD_H,
                    14.,
                    rgb(44, 44, 48),
                    0.96 * o,
                    0.,
                );
                shelf_tile(dc, s, &s.shelf_items[src_idx], fx, fy, 0.96 * o, 0.);
            }
        }
    }
}

pub(crate) fn shelf_alert_button(s: &State) -> (f64, f64, f64, f64) {
    let w = page_w(s.active_tab);
    let h = s.page_h(s.active_tab);
    (w / 2. - 42., h / 2. + 40., 84., 26.)
}
pub(crate) unsafe fn shelf_alert_view(dc: Handle, s: &State) {
    let Some(message) = s.shelf_alert.as_ref() else {
        return;
    };
    let w = page_w(s.active_tab);
    let h = s.page_h(s.active_tab);
    solid_opt(s, 18., 42., w - 36., h - 54., 12., rgb(18, 18, 22), 1., 0.);
    text_opt(
        dc,
        s,
        1,
        "Image drop",
        WHITE,
        36.,
        h / 2. - 50.,
        w - 72.,
        24.,
        false,
        1.,
        0.,
    );
    for (i, line) in update_note_lines(message).iter().take(4).enumerate() {
        text_opt(
            dc,
            s,
            2,
            line,
            SECONDARY,
            36.,
            h / 2. - 26. + i as f64 * 16.,
            w - 72.,
            16.,
            false,
            1.,
            0.,
        );
    }
    let (x, y, bw, bh) = shelf_alert_button(s);
    accent_pill_opt(s, x, y, bw, bh, BLUE, 1., 0.);
    text_opt(dc, s, 2, "Yes", WHITE, x, y, bw, bh, true, 1., 0.);
}
