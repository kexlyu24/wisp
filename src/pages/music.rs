//! Now Playing page, waveform indicator, and synced/plain lyrics viewport.

use crate::*;

pub(crate) unsafe fn waveform(
    s: &State,
    x: f64,
    cy: f64,
    max_h: f64,
    color: u32,
    opacity: f64,
    energy: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let t = s.clock.elapsed().as_secs_f64();
    let r = s.renderer.as_ref().unwrap();
    for i in 0..4 {
        let k = if s.reduced_motion {
            [0.55, 1., 0.7, 0.85][i]
        } else {
            0.35 + 0.65 * (0.5 + 0.5 * (t * (3.1 + i as f64 * 0.9) + i as f64 * 1.7).sin())
        };
        let h = (max_h * k * energy).max(3.);
        if opacity >= 0.999 {
            r.round(x + i as f64 * 4.5, cy - h / 2., 2.6, h, 1.3, color);
        } else {
            r.round_alpha(x + i as f64 * 4.5, cy - h / 2., 2.6, h, 1.3, color, opacity);
        }
    }
}
// Apple Now Playing: artwork and track text, optional synced lyrics, scrubber, then
// lyrics button / transport / volume along the bottom. Bottom rows follow the panel height.
pub(crate) unsafe fn music_page(dc: Handle, s: &State, dx: f64, o: f64, tint: u32) {
    let lt = s.lyrics_t;
    let h = s.panel_h;
    let art = ART_SIZE + (LYRIC_ART - ART_SIZE) * lt;
    let tx = MEDIA_X + art + 16. - 2. * lt;
    let wave_w = if s.media.playing { 26. } else { 0. };
    text_opt(
        dc,
        s,
        0,
        &s.media.title,
        WHITE,
        tx,
        46. - 1. * lt,
        MEDIA_R - tx - wave_w,
        22.,
        false,
        o,
        dx,
    );
    text_opt(
        dc,
        s,
        1,
        &s.media.artist,
        SECONDARY,
        tx,
        67. - 3. * lt,
        MEDIA_R - tx - wave_w * lt,
        20.,
        false,
        o,
        dx,
    );
    if !s.media.album.is_empty() {
        text_opt(
            dc,
            s,
            2,
            &s.media.album,
            TERTIARY,
            tx,
            87.,
            MEDIA_R - tx,
            18.,
            false,
            o * (1. - lt).max(0.),
            dx,
        );
    }
    if s.media.playing {
        let (_, oy) = s.offset();
        waveform(s, MEDIA_R - 16. + dx, 57. + oy, 13., tint, o, 1.);
    }
    if lt > 0.001 {
        let k = lt.clamp(0., 1.);
        lyrics_view(
            dc,
            s,
            dx,
            o * k * k * (3. - 2. * k),
            LYRIC_TOP,
            h - LYRIC_BOTTOM_PAD,
        );
    }

    let seek_y = h - 66.;
    let cy = h - 26.;
    let dur = s.media.duration as f64;
    let pos = s.play_pos.clamp(0., dur.max(0.));
    let frac = if dur > 0. { pos / dur } else { 0. };
    let bar_w = MEDIA_R - MEDIA_X;
    let seek_t = s.music_anim.seek_th_t.clamp(0., 1.);
    let bar_h = 4. + 2. * seek_t;
    pill_opt(
        s,
        MEDIA_X,
        seek_y - bar_h / 2.,
        bar_w,
        bar_h,
        rgb(52, 52, 55),
        o,
        dx,
    );
    if frac > 0. {
        pill_opt(
            s,
            MEDIA_X,
            seek_y - bar_h / 2.,
            (bar_w * frac).max(bar_h),
            bar_h,
            blend_color(rgb(230, 230, 234), WHITE, seek_t),
            o,
            dx,
        );
    }
    let time = |n: i64| format!("{}:{:02}", n.max(0) / 60, n.max(0) % 60);
    text_opt(
        dc,
        s,
        3,
        &time(pos as i64),
        TERTIARY,
        MEDIA_X,
        seek_y + 5.,
        60.,
        16.,
        false,
        o,
        dx,
    );
    let remaining = if s.media.duration > 0 {
        format!("-{}", time(s.media.duration - pos as i64))
    } else {
        time(0)
    };
    text_align_opt(
        dc,
        s,
        3,
        &remaining,
        TERTIARY,
        MEDIA_R - 60.,
        seek_y + 5.,
        60.,
        16.,
        2,
        o,
        dx,
    );

    for (index, &cx) in TRANSPORT_X.iter().enumerate() {
        let h = s.music_anim.btn_hover[index].clamp(0., 1.);
        let p = s.music_anim.btn_press[index].clamp(0., 1.);
        let bg_a = (0.12 * h + 0.10 * p).min(0.24) * o;
        if bg_a > 0.001 {
            pill_alpha_opt(s, cx - 20., cy - 20., 40., 40., WHITE, bg_a, dx);
        }
        let scale = 1. + 0.06 * h - 0.12 * p;
        transport_opt(s, cx, cy, index, s.media.playing, WHITE, o, dx, scale);
    }

    // Lyrics toggle: a white disc that morphs in when on, with smooth hover alpha and icon lift.
    let lyr_h = s.music_anim.btn_hover[3].clamp(0., 1.);
    let lyr_p = s.music_anim.btn_press[3].clamp(0., 1.);
    let lyr_on = s.music_anim.lyrics_btn_t.clamp(0., 1.);
    let available = matches!(s.lyrics, lyrics::Status::Synced(_))
        || matches!(&s.lyrics, lyrics::Status::Plain(lines) if !lines.is_empty());
    let off_hover_a = (0.12 * lyr_h + 0.08 * lyr_p) * (1. - lyr_on) * o;
    if off_hover_a > 0.001 {
        pill_alpha_opt(
            s,
            LYRICS_BTN_X - 15.,
            cy - 15.,
            30.,
            30.,
            WHITE,
            off_hover_a,
            dx,
        );
    }
    if lyr_on > 0.001 {
        let disc = 24. + 6. * lyr_on;
        let disc_col = blend_color(WHITE, rgb(214, 214, 218), lyr_h.max(lyr_p));
        pill_alpha_opt(
            s,
            LYRICS_BTN_X - disc / 2.,
            cy - disc / 2.,
            disc,
            disc,
            disc_col,
            lyr_on * o,
            dx,
        );
    }
    let off_glyph = blend_color(
        if available { SECONDARY } else { TERTIARY },
        WHITE,
        lyr_h.max(lyr_p),
    );
    let glyph = blend_color(off_glyph, rgb(0, 0, 0), lyr_on);
    let lyr_lift = lyr_h * (1. - lyr_on);
    icon_opt(s, 9, LYRICS_BTN_X - 9., cy - 9. - lyr_lift, glyph, o, dx);

    let vol_vis = s.music_anim.vol_vis_t.clamp(0., 1.);
    let vol_o = o * vol_vis;
    if vol_o > 0.001 {
        let spk_h = s.music_anim.btn_hover[4].clamp(0., 1.);
        let spk_p = s.music_anim.btn_press[4].clamp(0., 1.);
        let spk_a = (0.12 * spk_h + 0.08 * spk_p).min(0.22) * vol_o;
        if spk_a > 0.001 {
            pill_alpha_opt(s, SPEAKER_X - 14., cy - 14., 28., 28., WHITE, spk_a, dx);
        }
        icon_opt(
            s,
            8,
            SPEAKER_X - 9.,
            cy - 9. - spk_h,
            blend_color(SECONDARY, WHITE, spk_h.max(spk_p)),
            vol_o,
            dx,
        );
        let vol_t = s.music_anim.vol_th_t.clamp(0., 1.);
        let th = 4. + 2. * vol_t;
        let (disp_level, disp_muted) = if s.vol_level >= 0. {
            (s.vol_level, s.vol_muted)
        } else {
            (
                s.music_anim.vol_display_level,
                s.music_anim.vol_display_muted,
            )
        };
        let level = if disp_muted { 0. } else { disp_level as f64 };
        pill_opt(
            s,
            VOL_X0,
            cy - th / 2.,
            VOL_X1 - VOL_X0,
            th,
            rgb(52, 52, 55),
            vol_o,
            dx,
        );
        if level > 0.005 {
            pill_opt(
                s,
                VOL_X0,
                cy - th / 2.,
                ((VOL_X1 - VOL_X0) * level).max(th),
                th,
                blend_color(rgb(230, 230, 234), WHITE, vol_t),
                vol_o,
                dx,
            );
        }
    }
}
/// Apple Music-style lyrics: the sung line is bright, others dim, and the column glides on a spring.
pub(crate) unsafe fn lyrics_view(dc: Handle, s: &State, dx: f64, o: f64, top: f64, bottom: f64) {
    if o <= 0.001 || bottom - top < 4. {
        return;
    }
    let color = if s.lyrics_retryable() && s.hover == 4 {
        SECONDARY
    } else {
        TERTIARY
    };
    let message = |text: &str| {
        text_opt(
            dc,
            s,
            1,
            text,
            color,
            MEDIA_X,
            top,
            MEDIA_R - MEDIA_X,
            (bottom - top).max(20.),
            true,
            o,
            dx,
        )
    };
    enum LyricLines<'a> {
        Synced(&'a [lyrics::Line]),
        Plain(&'a [String]),
    }
    impl<'a> LyricLines<'a> {
        fn len(&self) -> usize {
            match self {
                Self::Synced(v) => v.len(),
                Self::Plain(v) => v.len(),
            }
        }
        fn text(&self, i: usize) -> &str {
            match self {
                Self::Synced(v) => &v[i].text,
                Self::Plain(v) => &v[i],
            }
        }
        fn is_synced(&self) -> bool {
            matches!(self, Self::Synced(_))
        }
    }
    let lines = match &s.lyrics {
        lyrics::Status::Unsupported => return message("Lyrics aren't shown for this site"),
        _ if s.lyrics_key.is_empty() => return message("Play a song on Spotify to see lyrics"),
        lyrics::Status::Loading => return message("Loading lyrics…"),
        lyrics::Status::Busy => return message("LRCLIB is busy · Retrying…"),
        lyrics::Status::Plain(lines) if lines.is_empty() => {
            return message("Lyrics for this song aren't time-synced")
        }
        lyrics::Status::Plain(lines) => LyricLines::Plain(lines),
        lyrics::Status::Instrumental => return message("Instrumental"),
        lyrics::Status::NotFound => return message("No lyrics found on LRCLIB · Click to retry"),
        lyrics::Status::Failed => return message("Couldn't reach LRCLIB · Click to retry"),
        lyrics::Status::Synced(lines) => LyricLines::Synced(lines),
    };
    let is_synced = lines.is_synced();
    let n = lines.len();
    let width = MEDIA_R - MEDIA_X;
    {
        let mut heights = s.lyric_heights.borrow_mut();
        let mut tops = s.lyric_tops.borrow_mut();
        if heights.len() != n || tops.len() != n {
            heights.clear();
            tops.clear();
            SelectObject(dc, s.fonts[6]);
            let mut buf = s.text_buffer.borrow_mut();
            let mut acc = 0.;
            for i in 0..n {
                let line = lines.text(i);
                tops.push(acc);
                let h = if line.is_empty() {
                    22.
                } else {
                    buf.clear();
                    buf.extend(line.encode_utf16());
                    let mut rect = Rect {
                        left: 0,
                        top: 0,
                        right: s.px(width),
                        bottom: 0,
                    };
                    DrawTextW(
                        dc,
                        buf.as_ptr(),
                        buf.len() as i32,
                        &mut rect,
                        0x400 | 0x10 | 0x800,
                    );
                    (rect.bottom as f64 / s.scale).max(24.)
                };
                heights.push(h);
                acc += h + 12.;
            }
        }
    }
    let heights = s.lyric_heights.borrow();
    let tops = s.lyric_tops.borrow();
    let view_sc = s.lyric_view_scroll;
    let active_sc = s.lyric_scroll;
    let base = view_sc.max(0.);
    let i0 = (base.floor() as usize).min(n - 1);
    let frac = base - i0 as f64;
    let next = if i0 + 1 < n { tops[i0 + 1] } else { tops[i0] };
    let off = tops[i0] + (next - tops[i0]) * frac;
    let anchor = top + 34.;
    let (_, oy) = s.offset();
    IntersectClipRect(
        dc,
        s.px(dx),
        s.px(top + oy),
        s.px(dx + NP_W),
        s.px(bottom + oy),
    );
    let ss = |x: f64| {
        let k = x.clamp(0., 1.);
        k * k * (3. - 2. * k)
    };
    let mut hits = s.lyric_hits.borrow_mut();
    hits.clear();
    let t = s.clock.elapsed().as_secs_f64();
    let base_alpha = 0.3 + 0.25 * s.lyric_follow_t;
    let width_px = s.px(width);
    for i in 0..n {
        let line = lines.text(i);
        let y = anchor + tops[i] - off;
        let h = heights[i];
        if y + h < top - 40. || y > bottom + 40. {
            continue;
        }
        let emphasis = (1. - (i as f64 - active_sc).abs()).clamp(0., 1.);
        let edge = ss((y + h - top) / 40.) * ss((bottom - y) / 36.);
        let lo = o * (base_alpha + (1. - base_alpha) * emphasis) * edge;
        if lo <= 0.004 {
            continue;
        }
        if line.is_empty() {
            // Instrumental break: three breathing dots.
            for k in 0..3 {
                let pulse = 0.5 + 0.5 * (t * 3. - k as f64 * 0.6).sin();
                pill_opt(
                    s,
                    MEDIA_X + k as f64 * 13.,
                    y + 7.,
                    8.,
                    8.,
                    WHITE,
                    lo * (0.45 + 0.55 * pulse),
                    dx,
                );
            }
        } else {
            SelectObject(dc, s.fonts[6]);
            SetTextColor(dc, WHITE);
            let mut buf = s.text_buffer.borrow_mut();
            buf.clear();
            buf.extend(line.encode_utf16());
            let left = s.px(MEDIA_X + dx);
            let rect_top = s.px(y + oy);
            let rect = Rect {
                left,
                top: rect_top,
                right: left + width_px,
                bottom: rect_top + s.px(h + 4.),
            };
            cached_text(dc, s, &buf, rect, 0x10 | 0x800, lo);
        }
        if is_synced && y + h > top && y < bottom {
            hits.push((y.max(top), (y + h + 6.).min(bottom), i));
        }
    }
    SelectClipRgn(dc, null_mut());
    if s.lyric_follow_t > 0.01 {
        let (fx, fy, fw, fh) = s.lyric_follow_rect();
        let bg = blend_color(
            rgb(40, 40, 44),
            rgb(58, 58, 62),
            s.music_anim.follow_hover.clamp(0., 1.),
        );
        // Solid on every style: it floats over the lyrics.
        let r = fh / 2.;
        solid_opt(s, fx, fy, fw, fh, r, bg, o * s.lyric_follow_t * 0.92, dx);
        text_opt(
            dc,
            s,
            2,
            "Follow",
            WHITE,
            fx,
            fy,
            fw,
            fh,
            true,
            o * s.lyric_follow_t,
            dx,
        );
    }
}
