//! Notification Center page and notification card rendering.

use crate::*;

/// Helper to draw a notification card's background rect (non-Liquid-Glass themes).
pub(crate) unsafe fn draw_notif_card_bg(
    s: &State,
    card_x: f64,
    card_y: f64,
    card_w: f64,
    card_h: f64,
    card_opacity: f64,
    extra_dx: f64,
    press_t: f64,
) {
    if card_opacity <= 0.001 {
        return;
    }
    let press = press_t.clamp(0., 1.);
    let card_bg = blend_color(rgb(26, 26, 28), rgb(46, 46, 52), press);
    glass_surface_opt(
        s,
        card_x,
        card_y,
        card_w,
        card_h,
        10.,
        card_bg,
        0.075 + 0.08 * press,
        card_opacity,
        extra_dx,
    );
}
/// Helper to draw a Liquid Glass notification pill card directly onto `s.pixels` with subtle
/// convex bevel refraction, luminous crystal fill, and opposing directional specular catch-lights.
#[allow(clippy::too_many_arguments)]
unsafe fn draw_notif_glass_card(
    s: &State,
    buf_w: usize,
    buf_h: usize,
    card_x: f64,
    card_y: f64,
    card_w: f64,
    card_h: f64,
    card_opacity: f64,
    extra_dx: f64,
    hover_t: f64,
    press_t: f64,
    backdrop: Option<liquid_glass::GlassBackdrop<'_>>,
) {
    if card_opacity <= 0.001 {
        return;
    }
    let w = buf_w.min(s.stride);
    let h = buf_h.min((DIB_H * s.scale).ceil() as usize);
    if w == 0 || h == 0 {
        return;
    }
    let (ox, oy) = s.offset();
    let pixels = std::slice::from_raw_parts_mut(s.pixels, h * s.stride);
    let clip_top = ((HEADER_H - 2.) + oy).max(0.) * s.scale;
    liquid_glass::apply_glass_card(
        pixels,
        s.stride,
        w,
        h,
        (card_x + ox + extra_dx) * s.scale,
        (card_y + oy) * s.scale,
        card_w * s.scale,
        card_h * s.scale,
        NOTIF_GLASS_RADIUS * s.scale,
        clip_top,
        h as f64,
        s.scale,
        card_opacity,
        hover_t,
        press_t,
        backdrop,
    );
}
/// Translucent frosted circular close button used on hover in Liquid Glass notification cards.
unsafe fn draw_glass_close_button(
    s: &State,
    cx: f64,
    cy: f64,
    hover_t: f64,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let h = hover_t.clamp(0., 1.);
    glass_pill_opt(
        s,
        cx - 8.,
        cy - 8.,
        16.,
        16.,
        rgb(66, 66, 70),
        0.16 + 0.16 * h,
        0.24 + 0.14 * h,
        opacity,
        extra_dx,
    );
    let x_color = WHITE;
    polygon_alpha_opt(
        s,
        [
            (cx - 3.2, cy - 2.2),
            (cx + 2.2, cy + 3.2),
            (cx + 3.2, cy + 2.2),
            (cx - 2.2, cy - 3.2),
        ],
        x_color,
        opacity,
        extra_dx,
    );
    polygon_alpha_opt(
        s,
        [
            (cx + 2.2, cy - 3.2),
            (cx - 3.2, cy + 2.2),
            (cx - 2.2, cy + 3.2),
            (cx + 3.2, cy - 2.2),
        ],
        x_color,
        opacity,
        extra_dx,
    );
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
    let is_glass = s.settings.bg_style == settings::BG_STYLE_LIQUID_GLASS;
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
        if is_glass {
            draw_glass_close_button(
                s,
                close_cx,
                close_cy,
                del_hover_t,
                card_opacity * reveal,
                extra_dx,
            );
        } else {
            draw_close_button_t(
                s,
                close_cx,
                close_cy,
                del_hover_t,
                card_opacity * reveal,
                extra_dx,
            );
        }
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
pub(crate) unsafe fn notif_page(
    dc: Handle,
    s: &State,
    dx: f64,
    o: f64,
    buf_w: usize,
    buf_h: usize,
) {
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

    let is_glass = s.settings.bg_style == settings::BG_STYLE_LIQUID_GLASS;
    let want_bg = is_glass
        && needs_backdrop_capture(
            s.smoke,
            s.settings.bg_style,
            s.settings.bg_opacity,
            s.settings.bg_blur,
        );
    let with_glass_backdrop = |f: &mut dyn FnMut(Option<liquid_glass::GlassBackdrop<'_>>)| {
        if let Some(ren) = s.renderer.as_ref() {
            ren.flush();
        }
        if want_bg {
            if let Ok(guard) = s.backdrop.lock() {
                let glass_bg = guard
                    .as_ref()
                    .filter(|frame| frame.w >= buf_w && frame.h >= buf_h && frame.h > 0)
                    .and_then(|frame| {
                        frame
                            .rim_raw
                            .as_deref()
                            .map(|raw| liquid_glass::GlassBackdrop {
                                width: frame.w,
                                height: frame.h,
                                raw,
                            })
                    });
                f(glass_bg);
                return;
            }
        }
        f(None);
    };
    let card_x = 20.;
    let card_w = NOTIF_W - 40.;
    let card_h = NOTIF_CARD_H;

    // Render dismissing cards with smooth slide-out to right & fade
    if !s.dismissing_notifs.is_empty() {
        if is_glass {
            with_glass_backdrop(&mut |glass_bg| {
                for d in &s.dismissing_notifs {
                    let p = d.progress.clamp(0.0, 1.0);
                    let dismiss_o = (1.0 - p) * o;
                    if dismiss_o > 0.001 {
                        draw_notif_glass_card(
                            s,
                            buf_w,
                            buf_h,
                            card_x,
                            d.y,
                            card_w,
                            card_h,
                            dismiss_o,
                            dx + p * 120.0,
                            0.,
                            0.,
                            glass_bg,
                        );
                    }
                }
            });
            for d in &s.dismissing_notifs {
                let p = d.progress.clamp(0.0, 1.0);
                let dismiss_o = (1.0 - p) * o;
                if dismiss_o > 0.001 {
                    draw_notif_card_content(
                        dc,
                        s,
                        &d.notice,
                        card_x,
                        d.y,
                        card_w,
                        card_h,
                        dismiss_o,
                        dx + p * 120.0,
                        0.,
                        0.,
                    );
                }
            }
        } else {
            for d in &s.dismissing_notifs {
                let p = d.progress.clamp(0.0, 1.0);
                let dismiss_dx = p * 120.0;
                let dismiss_o = (1.0 - p) * o;
                if dismiss_o > 0.001 {
                    draw_notif_card_bg(
                        s,
                        card_x,
                        d.y,
                        card_w,
                        card_h,
                        dismiss_o,
                        dx + dismiss_dx,
                        0.,
                    );
                    draw_notif_card_content(
                        dc,
                        s,
                        &d.notice,
                        card_x,
                        d.y,
                        card_w,
                        card_h,
                        dismiss_o,
                        dx + dismiss_dx,
                        0.,
                        0.,
                    );
                }
            }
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

    // Pass 1: base card backgrounds (Liquid Glass pill optics vs standard surfaces)
    if is_glass {
        with_glass_backdrop(&mut |glass_bg| {
            for &(i, card_y, card_opacity) in &visible {
                let press_t = if s.notif_anim.press_idx == i as i32 {
                    s.notif_anim.press_t.clamp(0., 1.)
                } else {
                    0.
                };
                let hover_t = s.notif_anim.card_reveal_t(i);
                draw_notif_glass_card(
                    s,
                    buf_w,
                    buf_h,
                    card_x,
                    card_y,
                    card_w,
                    card_h,
                    card_opacity,
                    dx,
                    hover_t,
                    press_t,
                    glass_bg,
                );
            }
        });
    } else {
        for &(i, card_y, card_opacity) in &visible {
            let press_t = if s.notif_anim.press_idx == i as i32 {
                s.notif_anim.press_t.clamp(0., 1.)
            } else {
                0.
            };
            draw_notif_card_bg(s, card_x, card_y, card_w, card_h, card_opacity, dx, press_t);
        }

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
