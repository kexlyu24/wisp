//! Notification Center page and notification card rendering.

use crate::*;

/// Draws a notification card's background.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn draw_notif_card_bg(
    s: &State,
    card_x: f64,
    card_y: f64,
    card_w: f64,
    card_h: f64,
    card_opacity: f64,
    extra_dx: f64,
    hover_t: f64,
    press_t: f64,
) {
    if card_opacity <= 0.001 {
        return;
    }
    let press = press_t.clamp(0., 1.);
    if is_glass(s) {
        let (ox, oy) = s.offset();
        let r = s.renderer.as_ref().unwrap();
        // Cards scrolling out must not run under the header.
        r.set_clip(ox, HEADER_H - 2. + oy, DIB_W, DIB_H);
        r.control(
            glass_light(s),
            card_x + ox + extra_dx,
            card_y + oy,
            card_w,
            card_h,
            NOTIF_GLASS_RADIUS,
            WHITE,
            (0.10 + 0.05 * hover_t.clamp(0., 1.) + 0.06 * press) * card_opacity,
            0.42 * card_opacity,
        );
        r.reset_clip();
    } else {
        let card_bg = blend_color(rgb(26, 26, 28), rgb(46, 46, 52), press);
        round_opt(
            s,
            card_x,
            card_y,
            card_w,
            card_h,
            10.,
            card_bg,
            card_opacity,
            extra_dx,
        );
    }
}
/// Helper to draw a notification card's foreground content (icon, close button, time, app, title, body).
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn draw_notif_card_content(
    dc: Handle,
    s: &State,
    notice: &notify::Notice,
    card_x: f64,
    card_y: f64,
    card_w: f64,
    card_h: f64,
    card_opacity: f64,
    extra_dx: f64,
    del_hover_t: f64,
    close_reveal: f64,
) {
    if card_opacity <= 0.001 {
        return;
    }
    let is_glass = is_glass(s);
    let reveal = close_reveal.clamp(0., 1.);

    // Icon
    let icon_size = 32.;
    let icon_x = if is_glass { card_x + 13. } else { card_x + 12. };
    let icon_y = card_y + (card_h - icon_size) / 2.;
    let radius = if !notice.picture {
        if is_glass {
            8.
        } else {
            6.
        }
    } else if notice.circle {
        icon_size / 2.
    } else {
        8.
    };

    let mut drawn = false;
    if let Some(pixels) = notice.icon.as_ref() {
        if let Some(r) = s.renderer.as_ref() {
            let (ox, oy) = s.offset();
            drawn = r.draw_icon_arc(
                pixels,
                icon_x + ox + extra_dx,
                icon_y + oy,
                icon_size,
                radius,
                card_opacity,
            );
        }
    }
    if !drawn {
        glass_surface_opt(
            s,
            icon_x,
            icon_y,
            icon_size,
            icon_size,
            if is_glass { 9. } else { 8. },
            rgb(44, 44, 48),
            0.14,
            card_opacity,
            extra_dx,
        );
        let initial = notice
            .app
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        text_opt(
            dc,
            s,
            0,
            &initial,
            WHITE,
            icon_x,
            icon_y + 6.,
            icon_size,
            icon_size - 6.,
            true,
            card_opacity,
            extra_dx,
        );
    }

    // Close / dismiss button (x): always visible on standard themes, hover-revealed on Liquid Glass.
    let close_cx = card_x + card_w - 18.;
    let close_cy = card_y + 16.;
    if reveal > 0.01 {
        draw_close_button_t(
            s,
            close_cx,
            close_cy,
            del_hover_t,
            card_opacity * reveal,
            extra_dx,
        );
    }

    // Relative time: sits cleanly flush-right in Liquid Glass when idle and glides left as x reveals.
    let time_str = notify::relative_time(notice.arrival);
    let time_w = text_width(dc, s, 2, &time_str);
    let time_x_hover = close_cx - 16. - time_w;
    let time_x = if is_glass {
        let time_x_rest = card_x + card_w - 15. - time_w;
        time_x_rest + (time_x_hover - time_x_rest) * reveal
    } else {
        time_x_hover
    };
    let meta_color = if is_glass { SECONDARY } else { TERTIARY };
    let time_opacity = if is_glass {
        card_opacity * 0.88
    } else {
        card_opacity
    };
    text_align_opt(
        dc,
        s,
        2,
        &time_str,
        meta_color,
        time_x,
        card_y + 8.,
        time_w,
        16.,
        2,
        time_opacity,
        extra_dx,
    );

    // App Name (keep width fixed to hovered layout so sliding time_x never thrashes TextCache)
    let cx = icon_x + icon_size + 10.;
    let app_w = (time_x_hover - 8. - cx).max(10.);
    let app_opacity = if is_glass {
        card_opacity * 0.82
    } else {
        card_opacity
    };
    text_align_opt(
        dc,
        s,
        3,
        &notice.app,
        meta_color,
        cx,
        card_y + 8.,
        app_w,
        16.,
        0,
        app_opacity,
        extra_dx,
    );

    // Title
    let text_w = (close_cx - 14. - cx).max(10.);
    text_align_opt(
        dc,
        s,
        0,
        &notice.title,
        WHITE,
        cx,
        card_y + 23.,
        text_w,
        18.,
        0,
        card_opacity,
        extra_dx,
    );

    // Body
    if !notice.body.is_empty() {
        let body_w = if is_glass {
            (card_x + card_w - 15. - cx).max(10.)
        } else {
            text_w
        };
        text_align_opt(
            dc,
            s,
            2,
            &notice.body,
            SECONDARY,
            cx,
            card_y + 39.,
            body_w,
            16.,
            0,
            card_opacity,
            extra_dx,
        );
    }
}

/// Notification Center page: recent notifications with app icon, relative arrival time, card dismissal, and app launch.
pub(crate) unsafe fn notif_page(dc: Handle, s: &State, dx: f64, o: f64) {
    let n = s.notif_history.len();
    if n == 0 && s.dismissing_notifs.is_empty() {
        text_opt(
            dc,
            s,
            2,
            "No Notifications",
            TERTIARY,
            0.,
            110.,
            NOTIF_W,
            20.,
            true,
            o,
            dx,
        );
        return;
    }

    let is_glass = is_glass(s);
    let card_x = 20.;
    let card_w = NOTIF_W - 40.;
    let card_h = NOTIF_CARD_H;

    // Render dismissing cards with smooth slide-out to right & fade
    for d in &s.dismissing_notifs {
        let p = d.progress.clamp(0.0, 1.0);
        let dismiss_dx = dx + p * 120.0;
        let dismiss_o = (1.0 - p) * o;
        if dismiss_o > 0.001 {
            draw_notif_card_bg(
                s, card_x, d.y, card_w, card_h, dismiss_o, dismiss_dx, 0., 0.,
            );
            draw_notif_card_content(
                dc, s, &d.notice, card_x, d.y, card_w, card_h, dismiss_o, dismiss_dx, 0., 0.,
            );
        }
    }

    if n == 0 {
        return;
    }

    // Continuous scroll offset based on spring solver
    let scroll_offset =
        (s.notif_scroll as f64 - s.notif_scroll_pos) * (NOTIF_CARD_H + NOTIF_CARD_GAP);

    let notif_edge_fade = |cy: f64| -> f64 {
        if cy < NOTIF_Y0 - 10. {
            ((cy - (NOTIF_Y0 - 24.)) / 14.).clamp(0., 1.)
        } else if cy + card_h > NOTIF_H - 4. {
            ((NOTIF_H - cy) / (card_h + 4.)).clamp(0., 1.)
        } else {
            1.0
        }
    };

    let mut visible: Vec<(usize, f64, f64)> = Vec::with_capacity(NOTIF_ROWS);
    for k in 0..NOTIF_ROWS {
        let i = s.notif_scroll + k;
        if i >= n {
            break;
        }
        let base_y = NOTIF_Y0 + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);

        // Staggered entrance animation: cards slide up slightly and fade in sequentially
        let (enter_dy, enter_o) = if s.reduced_motion {
            (0., 1.)
        } else {
            let delay = k as f64 * 0.12;
            let t = ((s.notif_enter_t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            let smooth_t = t * t * (3.0 - 2.0 * t);
            ((1.0 - smooth_t) * 16.0, smooth_t)
        };

        // Smooth shift animation when a card is removed or inserted
        let shift_y = if i >= s.notif_shift_idx {
            s.notif_shift_y
        } else {
            0.
        };

        let card_y = base_y + scroll_offset + enter_dy + shift_y;
        let card_opacity = o * enter_o * notif_edge_fade(card_y);
        if card_opacity <= 0.001 {
            continue;
        }
        visible.push((i, card_y, card_opacity));
    }

    // Pass 1: card backgrounds
    for &(i, card_y, card_opacity) in &visible {
        let press_t = if s.notif_anim.press_idx == i as i32 {
            s.notif_anim.press_t.clamp(0., 1.)
        } else {
            0.
        };
        let hover_t = s.notif_anim.card_reveal_t(i);
        draw_notif_card_bg(
            s,
            card_x,
            card_y,
            card_w,
            card_h,
            card_opacity,
            dx,
            hover_t,
            press_t,
        );
    }
    if !is_glass {
        // Single gliding hover highlight over card surfaces, under foreground content
        let ch = &s.notif_anim.card_hover;
        if ch.a > 0.001 && ch.w > 0. {
            let enter_scale = if s.reduced_motion {
                1.
            } else {
                s.notif_enter_t.clamp(0., 1.)
            };
            let ha = 0.065 * ch.a.clamp(0., 1.) * notif_edge_fade(ch.y) * enter_scale * o;
            if ha > 0.001 {
                round_alpha_opt(s, ch.x, ch.y, ch.w, ch.h, 10., WHITE, ha, dx);
            }
        }
    }

    // Pass 2: card foreground content (icon, close button with isolated del_idx tint, text)
    for &(i, card_y, card_opacity) in &visible {
        let notice = &s.notif_history[i];
        let del_hover_t = if s.notif_anim.del_idx == i as i32 {
            s.notif_anim.del_hover_t.clamp(0., 1.)
        } else {
            0.
        };
        let close_reveal = if is_glass {
            s.notif_anim.card_reveal_t(i)
        } else {
            1.
        };
        draw_notif_card_content(
            dc,
            s,
            notice,
            card_x,
            card_y,
            card_w,
            card_h,
            card_opacity,
            dx,
            del_hover_t,
            close_reveal,
        );
    }

    // Scrollbar with smooth continuous positioning
    if n > NOTIF_ROWS {
        let track = (NOTIF_CARD_H + NOTIF_CARD_GAP) * NOTIF_ROWS as f64 - NOTIF_CARD_GAP;
        let h = (track * NOTIF_ROWS as f64 / n as f64).max(14.);
        let scroll_ratio = (s.notif_scroll_pos / (n - NOTIF_ROWS) as f64).clamp(0., 1.);
        let y = NOTIF_Y0 + (track - h) * scroll_ratio;
        glass_pill_opt(
            s,
            NOTIF_W - 12.,
            y,
            3.,
            h,
            rgb(72, 72, 76),
            0.26,
            0.0,
            o,
            dx,
        );
    }
}
