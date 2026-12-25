//! Main notch/island frame composition (`paint`) and notification toast renderer (`notice_view`).

use crate::*;

/// Computes the physical window width for `paint()`/`UpdateLayeredWindow`:
/// - When settled (`!animating`), returns exact `(logical_w * scale).round()` so final window
///   bounds match `State::px()` at every DPI (including `--smoke-test`).
/// - While horizontally animating, snaps width to match `screen_w`'s parity so `(screen_w - w) / 2`
///   grows and shrinks symmetrically on both left and right edges without asymmetric 1 px wobble.
///   When `round_up` is true (side bubbles visible), rounds up so bubbles never clip by 0.5 px.
pub(crate) fn symmetric_window_width(
    logical_w: f64,
    scale: f64,
    screen_w: i32,
    max_w: i32,
    animating: bool,
    round_up: bool,
) -> i32 {
    let max_w = max_w.max(1);
    let raw = (logical_w * scale).clamp(1.0, max_w as f64);
    if !animating {
        return (raw.round() as i32).clamp(1, max_w);
    }
    let parity = screen_w & 1;
    let snapped = if round_up {
        let c = raw.ceil() as i32;
        if (c & 1) == parity {
            c
        } else {
            c + 1
        }
    } else if parity == 0 {
        ((raw * 0.5).round() as i32) * 2
    } else {
        (((raw - 1.0) * 0.5).round() as i32) * 2 + 1
    };
    let mut w = snapped.clamp(1, max_w);
    if (w & 1) != parity {
        if w > 1 {
            w -= 1;
        } else if w < max_w {
            w += 1;
        }
    }
    w
}

/// Computes the window-local logical X offset for a centered page so every page glyph, icon, and
/// card stays locked to a constant integer screen X (`(screen_w - px(page_w)) / 2`) throughout
/// expand, collapse, and tab-switch width animations — eliminating 1 px horizontal text jitter.
/// The `+ 1e-9` tie-breaker stabilizes IEEE-754 half-pixel `.round()` boundaries at 125%/150% DPI.
pub(crate) fn screen_locked_page_left(screen_w: i32, win_x: i32, page_w: f64, scale: f64) -> f64 {
    let page_px = (page_w * scale).round() as i32;
    let page_screen_x = (screen_w - page_px) / 2;
    (page_screen_x - win_x) as f64 / scale + 1e-9
}

/// Exact horizontal offset of window pixel `x = 0` inside a screen-centered backdrop buffer of
/// width `bg_w`, aligned to the window's screen X `win_x` regardless of width parity.
pub(crate) fn backdrop_src_ox(screen_w: i32, win_x: i32, bg_w: usize, win_w: usize) -> usize {
    let cap_x0 = (screen_w - bg_w as i32) / 2;
    (win_x - cap_x0).clamp(0, bg_w.saturating_sub(win_w) as i32) as usize
}

pub(crate) fn classic_notch_row_inset(y: f64, height: f64, shoulder: f64, radius: f64) -> f64 {
    if y < shoulder {
        (shoulder * shoulder - (y - shoulder).powi(2))
            .max(0.)
            .sqrt()
    } else if y > height - radius {
        shoulder + radius
            - (radius * radius - (y - (height - radius)).powi(2))
                .max(0.)
                .sqrt()
    } else {
        shoulder
    }
}

pub(crate) unsafe fn paint(hwnd: Hwnd, s: &State) {
    let mut ps: Paint = std::mem::zeroed();
    BeginPaint(hwnd, &mut ps);
    let dc = s.dc;
    let tint = s
        .renderer
        .as_ref()
        .and_then(|r| r.tint())
        .unwrap_or(rgb(210, 210, 215));
    let bg_style = s.settings.bg_style;
    let (bg_r, bg_g, bg_b) = style_rgb(bg_style, tint);
    // Other styles keep the closed notch black and fade in as it opens; Liquid Glass also
    // styles the collapsed Classic Notch / Floating Island (+ side bubbles) and toasts.
    let bg_reveal = bg_theme_reveal(bg_style, s.progress, s.notice_t, s.mini_t);
    let k = (bg_reveal * 256.) as u32;
    let dim = |c: u32| -> u32 {
        if k >= 256 {
            return c;
        }
        let ch = |shift: u32| (((c >> shift) & 255) * k >> 8) << shift;
        0xff00_0000 | ch(16) | ch(8) | ch(0)
    };
    let solid = dim(0xff00_0000 | (bg_r << 16) | (bg_g << 8) | bg_b);
    let p = s.progress;
    let mut geom = s.island_geometry();
    let has_bubbles = geom.left.is_some() || geom.right.is_some();
    let anim_w = (p > 0. && p < 1.)
        || (s.panel_w - page_w(s.active_tab)).abs() > 0.01
        || (s.play_progress > 0. && s.play_progress < 1.)
        || (s.timer_t > 0. && s.timer_t < 1.)
        || (s.clyric_t > 0. && s.clyric_t < 1.)
        || (s.notice_t > 0. && s.notice_t < 1.)
        || (s.mini_t > 0. && s.mini_t < 1.)
        || (s.island_t > 0. && s.island_t < 1.)
        || (s.pomo_center_t > 0. && s.pomo_center_t < 1.)
        || (s.bubble_l_t > 0. && s.bubble_l_t < 1.)
        || (s.bubble_r_t > 0. && s.bubble_r_t < 1.);
    let screen_w = GetSystemMetrics(0);
    let max_h = (DIB_H * s.scale).ceil() as i32;
    let w_i32 = symmetric_window_width(
        geom.total_w,
        s.scale,
        screen_w,
        s.stride as i32,
        anim_w,
        has_bubbles,
    );
    let h_i32 = s.px(s.panel_h_now()).clamp(1, max_h);
    let (width, height) = (w_i32 as usize, h_i32 as usize);
    let win_x = (screen_w - w_i32) / 2;
    let cur_w = w_i32 as f64 / s.scale;
    if !has_bubbles {
        geom.total_w = cur_w;
        geom.main_x = 0.0;
        geom.main_w = cur_w;
    } else {
        let shift_x = (cur_w - geom.total_w) * 0.5;
        if shift_x.abs() > 1e-6 {
            geom.main_x += shift_x;
            if let Some(b) = geom.left.as_mut() {
                b.cx += shift_x;
            }
            if let Some(b) = geom.right.as_mut() {
                b.cx += shift_x;
            }
            geom.total_w = cur_w;
        }
    }
    let island_blend = s.island_t.clamp(0., 1.);
    let top_y_px = s.px(s.top_y_now());
    let island_active = s.is_island() || island_blend > 0.001;
    let island_shape = island::use_island_silhouette(island_active, top_y_px);
    let light = glass_light(s);
    let apply_glass_rim = |backdrop: Option<liquid_glass::GlassBackdrop<'_>>| {
        if bg_style != settings::BG_STYLE_LIQUID_GLASS || k == 0 {
            return;
        }
        let w = width.min(s.stride);
        let h = height.min((DIB_H * s.scale).ceil() as usize);
        let pixels = std::slice::from_raw_parts_mut(s.pixels, h * s.stride);
        let hf = h as f64;
        if island_shape {
            let x0 = geom.main_x * s.scale;
            let x1 = (geom.main_x + geom.main_w) * s.scale;
            let (top, bottom) =
                island::island_corner_radii(s.panel_h_now(), p, s.notice_t, s.island_t, s.scale);
            let max_radius = ((x1 - x0) * 0.5).min(hf * 0.5);
            let main_shape = liquid_glass::RimShape::Island {
                x0,
                x1,
                top_r: top.min(max_radius),
                bot_r: bottom.min(max_radius),
            };
            liquid_glass::apply_glass(
                pixels, s.stride, w, h, s.scale, bg_reveal, main_shape, light, backdrop,
            );
            for (bubble, from, to) in [(geom.left, 0., x0), (geom.right, x1, w as f64)] {
                let Some(bubble) = bubble else { continue };
                let br = bubble.r * s.scale;
                if br > 1.5 {
                    let b_shape = liquid_glass::RimShape::Circle {
                        cx: bubble.cx * s.scale,
                        cy: bubble.cy * s.scale,
                        r: br,
                        x0: from,
                        x1: to,
                    };
                    liquid_glass::apply_glass(
                        pixels, s.stride, w, h, s.scale, bg_reveal, b_shape, light, backdrop,
                    );
                }
            }
        } else {
            let shoulder = 6. * s.scale;
            let radius = ((10. + 16. * p) * s.scale).min(hf * 0.5);
            let shape = liquid_glass::RimShape::ClassicNotch {
                shoulder,
                bot_r: radius,
            };
            liquid_glass::apply_glass(
                pixels, s.stride, w, h, s.scale, bg_reveal, shape, light, backdrop,
            );
        }
    };
    let copy_bg_rows = |bw: usize, bh: usize, src: &[u32]| {
        // Align window x = 0 to the exact screen column captured by BackdropWorker.
        let ox = backdrop_src_ox(screen_w, win_x, bw, width);
        for y in 0..height {
            let row = std::slice::from_raw_parts_mut(s.pixels.add(y * s.stride), width);
            let start = y.min(bh - 1) * bw + ox;
            row.copy_from_slice(&src[start..start + width]);
            if k < 256 {
                row.iter_mut().for_each(|px| *px = dim(*px));
            }
        }
    };
    let mut copied_bg = false;
    if bg_style == 4 {
        if let Some((bw, bh, src)) = s.bg_custom_pixels.as_ref() {
            if *bw >= width && *bh > 0 {
                copy_bg_rows(*bw, *bh, src);
                copied_bg = true;
            }
        }
    } else if needs_backdrop_capture(s.smoke, bg_style, s.settings.bg_opacity, s.settings.bg_blur) {
        if let Ok(guard) = s.backdrop.lock() {
            if let Some(frame) = guard.as_ref() {
                if frame.w >= width && frame.h >= height && frame.h > 0 {
                    copy_bg_rows(frame.w, frame.h, &frame.glass);
                    let glass_bg =
                        frame
                            .rim_raw
                            .as_deref()
                            .map(|raw| liquid_glass::GlassBackdrop {
                                width: frame.w / 2,
                                height: frame.h / 2,
                                raw,
                                ox: backdrop_src_ox(screen_w, win_x, frame.w, width),
                            });
                    apply_glass_rim(glass_bg);
                    copied_bg = true;
                }
            }
        }
    }
    if !copied_bg {
        let fill_px = if settings::is_desktop_glass_style(bg_style) && s.settings.bg_opacity < 100 {
            translucent_bg_pixel((bg_r, bg_g, bg_b), s.settings.bg_opacity, bg_reveal)
        } else {
            solid
        };
        for y in 0..height {
            std::slice::from_raw_parts_mut(s.pixels.add(y * s.stride), width).fill(fill_px);
        }
        apply_glass_rim(None);
    }
    SetBkMode(dc, 1);
    let rv = s.reveal();
    let page_left = |tab: usize| screen_locked_page_left(screen_w, win_x, page_w(tab), s.scale);
    if rv > 0. {
        // Header: icon tabs with a capsule that springs between them, overflow menu, Clear actions.
        let mix: [(f64, f64); TAB_COUNT] = std::array::from_fn(|i| s.page_mix(i));
        let (fx, fw) = s.tab_x_for(s.tab_from, cur_w);
        let (tx, tw) = s.tab_x_for(s.tab_to, cur_w);
        let t = s.tab_t;
        if s.header_hover_a > 0.001 && s.header_hover_w > 0. {
            pill_alpha_opt(
                s,
                s.header_hover_x,
                10.,
                s.header_hover_w,
                24.,
                WHITE,
                HEADER_HOVER_PILL_ALPHA * s.header_hover_a.clamp(0., 1.) * rv,
                0.,
            );
        }
        let active_pressed = s.pressed == 100 + s.active_tab as i32;
        glass_pill_opt(
            s,
            fx + (tx - fx) * t,
            10.,
            fw + (tw - fw) * t,
            24.,
            if active_pressed {
                rgb(54, 54, 58)
            } else {
                rgb(40, 40, 43)
            },
            if active_pressed { 0.22 } else { 0.14 },
            0.20,
            rv,
            0.,
        );
        let hover_t = |i: usize| s.header_item_t[i].clamp(0., 1.);
        let lift = |i: usize| hover_t(i) * HEADER_HOVER_LIFT;
        let lit = |i: usize| blend_color(SECONDARY, WHITE, mix[i].0.max(hover_t(i) * 0.85));
        icon_opt(
            s,
            2,
            s.tab_x(TAB_MUSIC).0 + 8.,
            13. - lift(TAB_MUSIC),
            lit(TAB_MUSIC),
            rv,
            0.,
        );
        icon_opt(
            s,
            5,
            s.tab_x(TAB_CAL).0 + 8.,
            13. - lift(TAB_CAL),
            lit(TAB_CAL),
            rv,
            0.,
        );
        icon_opt(
            s,
            6,
            s.tab_x(TAB_TODO).0 + 8.,
            13. - lift(TAB_TODO),
            lit(TAB_TODO),
            rv,
            0.,
        );
        icon_opt(
            s,
            7,
            s.tab_x(TAB_POMO).0 + 8.,
            12.5 - lift(TAB_POMO),
            lit(TAB_POMO),
            rv,
            0.,
        );
        if s.pomo.running {
            pill_opt(
                s,
                s.tab_x(TAB_POMO).0 + 25.,
                25. - lift(TAB_POMO),
                5.,
                5.,
                phase_color(s.pomo.phase),
                rv,
                0.,
            );
        }
        let shelf_lift = lift(TAB_SHELF);
        icon_opt(
            s,
            3,
            s.tab_x(TAB_SHELF).0 + 8.,
            12.5 - shelf_lift,
            lit(TAB_SHELF),
            rv,
            0.,
        );
        let total_count = s.total_items();
        if total_count > 0 {
            let bw = s.shelf_tab_w() - 36.;
            let bx = s.tab_x(TAB_SHELF).0 + 28.;
            glass_pill_opt(
                s,
                bx,
                15. - shelf_lift,
                bw,
                14.,
                rgb(66, 66, 70),
                0.18,
                0.0,
                rv,
                0.,
            );
            text_opt(
                dc,
                s,
                3,
                &total_count.to_string(),
                WHITE,
                bx,
                14. - shelf_lift,
                bw,
                16.,
                true,
                rv,
                0.,
            );
        }
        icon_opt(
            s,
            11,
            s.tab_x(TAB_QUICK).0 + 8.,
            13. - lift(TAB_QUICK),
            lit(TAB_QUICK),
            rv,
            0.,
        );
        let notif_lift = lift(TAB_NOTIF);
        let bell_hop = s.notif_bell_bounce * 2.5;
        let notif_tab_x = s.tab_x_for(TAB_NOTIF, cur_w).0;
        icon_opt(
            s,
            13,
            notif_tab_x + 8.,
            13. - bell_hop - notif_lift,
            lit(TAB_NOTIF),
            rv,
            0.,
        );
        if s.notif_badge_t > 0.001 {
            let bsize = 5. * s.notif_badge_t;
            let bpos = (5. - bsize) / 2.;
            pill_opt(
                s,
                notif_tab_x + 22. + bpos,
                12. + bpos - notif_lift,
                bsize,
                bsize,
                RED,
                rv * s.notif_badge_t,
                0.,
            );
        }
        let (gx, gw) = gear_rect(cur_w);
        let gear_open = s.settings_win.is_open();
        let gear_h = hover_t(HEADER_HOVER_GEAR);
        if gear_open {
            glass_pill_opt(s, gx, 10., gw, 24., rgb(40, 40, 43), 0.14, 0.20, rv, 0.);
        }
        icon_opt(
            s,
            10,
            gx + 8.,
            13. - gear_h * HEADER_HOVER_LIFT,
            blend_color(SECONDARY, WHITE, if gear_open { 1. } else { gear_h }),
            rv,
            0.,
        );
        for (tab, label) in [
            (TAB_SHELF, "Clear"),
            (TAB_TODO, "Clear Done"),
            (TAB_NOTIF, "Clear"),
        ] {
            let o = mix[tab].0 * rv;
            if o <= 0. || !s.has_clear(tab) {
                continue;
            }
            let (cx, cw) = clear_rect(cur_w, tab);
            let clear_h = if s.header_hover_clear_tab == tab {
                hover_t(HEADER_HOVER_CLEAR)
            } else {
                0.
            };
            text_opt(
                dc,
                s,
                2,
                label,
                blend_color(SECONDARY, WHITE, clear_h),
                cx,
                12.,
                cw,
                20.,
                true,
                o,
                0.,
            );
        }
        // Pages sit centered in the panel, so they stay put on screen while its width springs.
        for (tab, &(o, slide)) in mix.iter().enumerate() {
            let o = o * rv;
            if o <= 0.001 {
                continue;
            }
            let dx = page_left(tab) + slide;
            match tab {
                TAB_MUSIC => music_page(dc, s, dx, o, tint),
                TAB_CAL => calendar_page(dc, s, dx, o),
                TAB_TODO => todo_page(dc, s, dx, o),
                TAB_POMO => pomo_page(dc, s, dx, o),
                TAB_SHELF => shelf_page(dc, s, dx, o),
                TAB_QUICK => quick_page(dc, s, dx, o),
                TAB_NOTIF => notif_page(dc, s, dx, o),
                _ => {}
            }
        }
    }
    let play_t = s.play_progress;
    let main_x = geom.main_x;
    let main_w = geom.main_w;
    let center_timer_t = s.center_timer_t();
    let (music_o, music_dx) = s.page_mix(TAB_MUSIC);
    let island_pomo_hide = 1.0 - center_timer_t * island_blend;
    let collapsed_art_opacity = play_t * (1.0 - rv) * s.collapsed_fade() * island_pomo_hide;
    let expanded_art_opacity = music_o * rv;
    let art_opacity = (collapsed_art_opacity + expanded_art_opacity).clamp(0.0, 1.0);
    if art_opacity > 0.001 {
        let col_art_x = main_x + 12.;
        let base_x = col_art_x + (page_left(TAB_MUSIC) + MEDIA_X + music_dx - col_art_x) * p;
        let full_art = ART_SIZE + (LYRIC_ART - ART_SIZE) * s.lyrics_t;
        let base_y = 7. + 37. * p;
        let base_size = 22. + (full_art - 22.) * p;
        let art_scale = if p < 1.0 {
            0.85 + 0.15 * art_opacity
        } else {
            1.0
        };
        let art_size = base_size * art_scale;
        let art_x = base_x + (base_size - art_size) * 0.5;
        let art_y = base_y + (base_size - art_size) * 0.5;
        artwork(
            s,
            art_x,
            art_y,
            art_size,
            6. + (8. - 4. * s.lyrics_t) * p,
            art_opacity,
        );
    }
    let indicator_p = (1. - p / 0.55).clamp(0., 1.);
    let indicator_p = indicator_p * indicator_p * (3. - 2. * indicator_p) * s.collapsed_fade();
    waveform(
        s,
        main_x + main_w - 30.,
        COL_H / 2.,
        12.,
        tint,
        play_t * indicator_p * (1. - center_timer_t),
        0.6 + 0.4 * play_t,
    );
    // Collapsed lyrics: the outgoing line rises and fades as the next rises in, driven by lyric_scroll.
    let lyric_o = s.clyric_t * indicator_p;
    if lyric_o > 0.001 {
        if let lyrics::Status::Synced(lines) = &s.lyrics {
            let side = s.collapsed_lyric_side();
            let w = (main_w - 2. * side).max(20.);
            let sc = s.lyric_scroll.max(0.);
            let i0 = sc.floor() as usize;
            let t = {
                let k = (sc - i0 as f64).clamp(0., 1.);
                k * k * (3. - 2. * k)
            };
            for (idx, dy, o) in [(i0, -12. * t, 1. - t), (i0 + 1, 12. * (1. - t), t)] {
                if o > 0.01 {
                    if let Some(line) = lines.get(idx) {
                        collapsed_line(dc, s, &line.text, main_x + side, w, dy, lyric_o * o);
                    }
                }
            }
        }
    }
    // Live timer: countdown on the right; a small progress ring on the left (plus phase label in Island mode).
    let timer_o = center_timer_t * indicator_p;
    if timer_o > 0.001 {
        let now = std::time::Instant::now();
        let color = phase_color(s.pomo.phase);
        collapsed_text(
            dc,
            s,
            0,
            &mmss(s.pomo.remaining(now)),
            color,
            main_x + main_w - 86.,
            72.,
            2,
            timer_o,
        );
        let ring_o = timer_o * (1. - play_t * (1. - island_blend));
        if ring_o > 0.001 {
            let r = s.renderer.as_ref().unwrap();
            let ring_cx = main_x + 24. - 2. * island_blend;
            r.ring_alpha(ring_cx, COL_H / 2., 7.5, 2.2, 0., 360., color, 0.3 * ring_o);
            let f = s.pomo.fraction(now);
            if f > 0.001 {
                r.ring_alpha(ring_cx, COL_H / 2., 7.5, 2.2, -90., 360. * f, color, ring_o);
            }
        }
        let label_o = timer_o * island_blend;
        if label_o > 0.001 {
            collapsed_text(
                dc,
                s,
                0,
                phase_label(s.pomo.phase),
                WHITE,
                main_x + 38.,
                (main_w - 118.).max(20.),
                0,
                label_o,
            );
        }
    }
    // Detached circular side bubbles in collapsed Island mode (click-only, subtle hover lift).
    if island_active {
        let draw_bubble = |circle: Option<island::BubbleCircle>,
                           t: f64,
                           kind: island::BubbleKind,
                           hover_t: f64| {
            let Some(c) = circle else { return };
            let o = t.clamp(0., 1.) * indicator_p;
            if o <= 0.001 || kind == island::BubbleKind::None {
                return;
            }
            if hover_t > 0.001 {
                if let Some(ren) = s.renderer.as_ref() {
                    ren.round_alpha(
                        c.cx - c.r,
                        c.cy - c.r,
                        c.r * 2.,
                        c.r * 2.,
                        c.r,
                        WHITE,
                        0.10 * hover_t.clamp(0., 1.) * o,
                    );
                }
            }
            match kind {
                island::BubbleKind::Notif => {
                    cached_icon(s, 13, c.cx - 9., c.cy - 9., WHITE, o);
                    if let Some(ren) = s.renderer.as_ref() {
                        ren.round_alpha(c.cx + 4., c.cy - 9., 5., 5., 2.5, RED, o);
                    }
                }
                island::BubbleKind::Music => {
                    waveform(s, c.cx - 8., c.cy, 12., tint, o, 1.0);
                }
                island::BubbleKind::Pomo => {
                    let now = std::time::Instant::now();
                    let color = phase_color(s.pomo.phase);
                    if let Some(ren) = s.renderer.as_ref() {
                        ren.ring_alpha(c.cx, c.cy, 8.5, 2.3, 0., 360., color, 0.3 * o);
                        let f = s.pomo.fraction(now);
                        if f > 0.001 {
                            ren.ring_alpha(c.cx, c.cy, 8.5, 2.3, -90., 360. * f, color, o);
                        }
                    }
                }
                island::BubbleKind::None => {}
            }
        };
        draw_bubble(geom.left, s.bubble_l_t, s.bubble_l_kind, s.bubble_l_hover);
        draw_bubble(geom.right, s.bubble_r_t, s.bubble_r_kind, s.bubble_r_hover);
    }
    // The clock stays centered while music plays; only a collapsed lyric line (or Island Pomodoro) takes its place.
    let clock_opacity = ((1.0 - s.clyric_t) * island_pomo_hide * (1.0 - p / 0.5)).clamp(0.0, 1.0)
        * s.collapsed_fade();
    if clock_opacity > 0. {
        clock(dc, s, clock_opacity);
    }
    notice_view(dc, s, main_x, main_w);
    if s.expanded {
        shelf_alert_view(dc, s);
    }
    if let Some(ren) = s.renderer.as_ref() {
        ren.flush();
    }
    if island_shape {
        let max_h = (DIB_H * s.scale).ceil() as usize;
        let h = height.min(max_h);
        let w = width.min(s.stride);
        let pixels = std::slice::from_raw_parts_mut(s.pixels, h * s.stride);
        let (top_r, bot_r) =
            island::island_corner_radii(s.panel_h_now(), p, s.notice_t, s.island_t, s.scale);
        island::apply_island_silhouette(pixels, s.stride, w, h, s.scale, geom, top_r, bot_r);
    } else {
        // The bottom corners open up as the notch grows, like the hardware notch flowing into a panel.
        let shoulder = 6. * s.scale;
        let radius = ((10. + 16. * p) * s.scale).min(height as f64 / 2.);
        for y in 0..height {
            // Integrate coverage vertically only at the silhouette; no full-surface supersampling.
            let insets: [f64; 8] = std::array::from_fn(|sample| {
                let fy = y as f64 + (sample as f64 + 0.5) / 8.;
                classic_notch_row_inset(fy, height as f64, shoulder, radius)
            });
            let row = std::slice::from_raw_parts_mut(s.pixels.add(y * s.stride), width);
            // Only the silhouette band at each end of the row needs coverage; the interior is already opaque
            // (the frame starts opaque black, GDI+ fills are opaque, and text goes through `cached_text`).
            let band = (insets.iter().cloned().fold(0., f64::max) + 1.).ceil() as usize;
            let band = band.min(width / 2);
            for x in (0..band).chain(width - band..width) {
                let pixel = &mut row[x];
                let edge = (x + 1).min(width - x) as f64;
                let coverage = insets
                    .iter()
                    .map(|inset| (edge - inset).clamp(0., 1.))
                    .sum::<f64>()
                    / 8.;
                let c = *pixel;
                let cur_a = ((c >> 24) & 255) as f64;
                let a = (coverage * cur_a).round() as u32;
                let r_chan = (((c >> 16) & 255) as f64 * coverage).round() as u32;
                let g_chan = (((c >> 8) & 255) as f64 * coverage).round() as u32;
                let b_chan = ((c & 255) as f64 * coverage).round() as u32;
                *pixel = (a << 24) | (r_chan << 16) | (g_chan << 8) | b_chan;
            }
        }
    }
    let position = Point {
        x: win_x,
        y: top_y_px,
    };
    let size = Size { x: w_i32, y: h_i32 };
    UpdateLayeredWindow(
        hwnd,
        null_mut(),
        &position,
        &size,
        dc,
        &Point::default(),
        0,
        &Blend {
            op: 0,
            flags: 0,
            alpha: 255,
            format: 1,
        },
        2,
    );
    EndPaint(hwnd, &ps);
}
/// The notification pill: app icon (or the sender's picture), title, one line of text, app name.
pub(crate) unsafe fn notice_view(dc: Handle, s: &State, main_x: f64, main_w: f64) {
    let Some(notice) = &s.notice else { return };
    let o = ((s.notice_t - 0.35) / 0.65).clamp(0., 1.) * (1. - s.progress);
    if o <= 0.001 {
        return;
    }
    let dy = 6. * (1. - o);
    let icon_x = main_x + 16.;
    let icon_y = (NOTICE_H - NOTICE_ICON) / 2. + dy;
    let radius = if !notice.picture {
        0.
    } else if notice.circle {
        NOTICE_ICON / 2.
    } else {
        10.
    };
    let r = s.renderer.as_ref().unwrap();
    if !r.icon(icon_x, icon_y, NOTICE_ICON, radius, o) {
        if is_glass(s) {
            r.round_alpha(
                icon_x,
                icon_y,
                NOTICE_ICON,
                NOTICE_ICON,
                10.,
                WHITE,
                0.14 * o,
            );
        } else if o >= 0.999 {
            r.round(
                icon_x,
                icon_y,
                NOTICE_ICON,
                NOTICE_ICON,
                10.,
                rgb(44, 44, 48),
            );
        } else {
            r.round_alpha(
                icon_x,
                icon_y,
                NOTICE_ICON,
                NOTICE_ICON,
                10.,
                rgb(44, 44, 48),
                o,
            );
        }
        let initial = notice
            .app
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        line_text(
            dc,
            s,
            0,
            &initial,
            WHITE,
            icon_x,
            icon_y,
            NOTICE_ICON,
            NOTICE_ICON,
            1,
            o,
        );
    }
    let tx = icon_x + NOTICE_ICON + 12.;
    let right = main_x + main_w - 18.;
    let app_w = text_width(dc, s, 3, &notice.app).min(110.);
    line_text(
        dc,
        s,
        3,
        &notice.app,
        TERTIARY,
        right - app_w,
        14. + dy,
        app_w,
        20.,
        2,
        o,
    );
    line_text(
        dc,
        s,
        0,
        &notice.title,
        WHITE,
        tx,
        14. + dy,
        (right - app_w - 8. - tx).max(10.),
        20.,
        0,
        o,
    );
    if !notice.body.is_empty() {
        line_text(
            dc,
            s,
            1,
            &notice.body,
            SECONDARY,
            tx,
            35. + dy,
            right - tx,
            20.,
            0,
            o,
        );
    }
}
