//! Pomodoro timer page, phase helpers, and duration stepper hit testing.

use crate::*;

pub(crate) fn mmss(secs: f64) -> String {
    let t = secs.ceil().max(0.) as i64;
    format!("{}:{:02}", t / 60, t % 60)
}
pub(crate) fn phase_color(phase: tasks::Phase) -> u32 {
    if phase == tasks::Phase::Focus {
        ORANGE
    } else {
        GREEN
    }
}
pub(crate) fn phase_label(phase: tasks::Phase) -> &'static str {
    match phase {
        tasks::Phase::Focus => "Focus",
        tasks::Phase::Short => "Break",
        tasks::Phase::Long => "Long Break",
    }
}

/// Pomodoro length stepper, right of the status line.
pub(crate) const POMO_STEP_X: f64 = 416. - 72.;
pub(crate) const POMO_STEP_Y: f64 = 100.;
pub(crate) const POMO_STEP_W: f64 = 72.;
pub(crate) const POMO_STEP_H: f64 = 26.;
pub(crate) fn pomo_hit(x: f64, y: f64) -> i32 {
    let sw = 224. / 3.;
    if (46. ..74.).contains(&y) && (192. ..416.).contains(&x) {
        return 4000 + ((x - 192.) / sw).floor().min(2.) as i32;
    }
    if (POMO_STEP_Y..POMO_STEP_Y + POMO_STEP_H).contains(&y)
        && (POMO_STEP_X..POMO_STEP_X + POMO_STEP_W).contains(&x)
    {
        return if x < POMO_STEP_X + POMO_STEP_W / 2. {
            4020
        } else {
            4021
        };
    }
    if (136. ..172.).contains(&y) {
        if (192. ..296.).contains(&x) {
            return 4010;
        }
        if (312. ..416.).contains(&x) {
            return 4011;
        }
    }
    -1
}
// Apple Reminders-style list: a rounded input field, then rows with a circular checkbox.

pub(crate) unsafe fn pomo_page(dc: Handle, s: &State, dx: f64, o: f64) {
    let now = std::time::Instant::now();
    let p = &s.pomo;
    let color = blend_color(ORANGE, GREEN, s.pomo_anim.color_t.clamp(0., 1.));
    let (cx, cy, r, w) = (96., 114., 58., 6.);
    ring_opt(s, cx, cy, r, w, 0., 360., rgb(44, 44, 46), o, dx);
    let frac = p.fraction(now);
    if frac > 0.001 {
        ring_opt(s, cx, cy, r, w, -90., 360. * frac, color, o, dx);
        let rm = r - w / 2.;
        for a in [-90f64, -90. + 360. * frac] {
            let t = a.to_radians();
            pill_opt(
                s,
                cx + rm * t.cos() - w / 2.,
                cy + rm * t.sin() - w / 2.,
                w,
                w,
                color,
                o,
                dx,
            );
        }
    }
    text_opt(
        dc,
        s,
        5,
        &mmss(p.remaining(now)),
        WHITE,
        cx - 56.,
        cy - 24.,
        112.,
        36.,
        true,
        o,
        dx,
    );
    text_opt(
        dc,
        s,
        3,
        p.phase.label(),
        color,
        cx - 56.,
        cy + 12.,
        112.,
        16.,
        true,
        o,
        dx,
    );

    let sw = 224. / 3.;
    glass_surface_opt(s, 192., 46., 224., 28., 8., rgb(28, 28, 30), 0.075, o, dx);
    for i in 0..3 {
        let h = s.pomo_anim.seg_hover[i].clamp(0., 1.);
        if h > 0.005 {
            let x = 192. + i as f64 * sw;
            round_alpha_opt(s, x + 2., 48., sw - 4., 24., 6., WHITE, 0.09 * h * o, dx);
        }
    }
    let seg_x = 192. + s.pomo_anim.seg_pos.clamp(0., 2.) * sw;
    glass_surface_opt(
        s,
        seg_x + 2.,
        48.,
        sw - 4.,
        24.,
        6.,
        rgb(62, 62, 66),
        0.18,
        o,
        dx,
    );
    for (i, label) in ["Focus", "Short", "Long"].iter().enumerate() {
        let x = 192. + i as f64 * sw;
        let prox = (1. - (s.pomo_anim.seg_pos - i as f64).abs()).clamp(0., 1.);
        let lit = prox.max(s.pomo_anim.seg_hover[i].clamp(0., 1.) * 0.8);
        text_opt(
            dc,
            s,
            2,
            label,
            blend_color(SECONDARY, WHITE, lit),
            x,
            46.,
            sw,
            28.,
            true,
            o,
            dx,
        );
    }
    let done = p.completed % 4;
    text_opt(
        dc, s, 2, "Sessions", SECONDARY, 192., 84., 120., 18., false, o, dx,
    );
    for i in 0..4u32 {
        pill_opt(
            s,
            373. + i as f64 * 12.,
            89.5,
            7.,
            7.,
            if i < done { ORANGE } else { rgb(58, 58, 62) },
            o,
            dx,
        );
    }
    let status = if p.running {
        let mut t = Time::default();
        GetLocalTime(&mut t);
        let end = t.hour as i64 * 3600
            + t.minute as i64 * 60
            + t.second as i64
            + p.remaining(now).ceil() as i64;
        format!("Ends at {}:{:02}", (end / 3600) % 24, (end / 60) % 60)
    } else if p.active() {
        "Paused".to_string()
    } else {
        format!("{} minutes", p.minutes(p.phase))
    };
    text_opt(
        dc, s, 2, &status, TERTIARY, 192., 104., 224., 18., false, o, dx,
    );
    // Between sessions, an iOS-style stepper fades/slides smoothly out on Start and back on Reset.
    let step_t = s.pomo_anim.step_t.clamp(0., 1.);
    if step_t > 0.005 {
        let so = o * step_t;
        let (can_less, can_more) = p.can_adjust();
        let (sx, sy, half) = (
            POMO_STEP_X,
            POMO_STEP_Y + (1. - step_t) * 6.,
            POMO_STEP_W / 2.,
        );
        if s.settings.bg_style == settings::BG_STYLE_LIQUID_GLASS {
            round_alpha_opt(
                s,
                sx,
                sy,
                POMO_STEP_W,
                POMO_STEP_H,
                8.,
                WHITE,
                0.075 * so,
                dx,
            );
        } else {
            round_alpha_opt(
                s,
                sx,
                sy,
                POMO_STEP_W,
                POMO_STEP_H,
                8.,
                rgb(28, 28, 30),
                so,
                dx,
            );
        }
        for (i, enabled) in [can_less, can_more].into_iter().enumerate() {
            let hx = sx + i as f64 * half;
            let sh = s.pomo_anim.step_hover[i].clamp(0., 1.);
            let sp = s.pomo_anim.step_press[i].clamp(0., 1.);
            let ha = (0.10 * sh + 0.12 * sp).min(0.24) * so;
            if enabled && ha > 0.001 {
                round_alpha_opt(
                    s,
                    hx + 2.,
                    sy + 2.,
                    half - 4.,
                    POMO_STEP_H - 4.,
                    6.,
                    WHITE,
                    ha,
                    dx,
                );
            }
            let color = if enabled { WHITE } else { TERTIARY };
            let (gx, gy) = (hx + half / 2., sy + POMO_STEP_H / 2.);
            round_alpha_opt(s, gx - 5., gy - 0.8, 10., 1.6, 0.8, color, so, dx);
            if i == 1 {
                round_alpha_opt(s, gx - 0.8, gy - 5., 1.6, 10., 0.8, color, so, dx);
            }
        }
        round_alpha_opt(
            s,
            sx + half - 0.5,
            sy + 5.,
            1.,
            POMO_STEP_H - 10.,
            0.,
            rgb(58, 58, 62),
            so,
            dx,
        );
    }

    let reset_h = s.pomo_anim.reset_hover.clamp(0., 1.);
    let reset_bg = blend_color(rgb(48, 48, 50), rgb(66, 66, 70), reset_h);
    glass_pill_opt(
        s,
        192.,
        136.,
        104.,
        36.,
        reset_bg,
        0.11 + 0.06 * reset_h,
        0.16,
        o,
        dx,
    );
    text_opt(
        dc,
        s,
        1,
        "Reset",
        if p.active() { WHITE } else { TERTIARY },
        192.,
        136.,
        104.,
        36.,
        true,
        o,
        dx,
    );
    let run_t = s.pomo_anim.run_t.clamp(0., 1.);
    let start_h = s.pomo_anim.start_hover.clamp(0., 1.);
    let green_bg = blend_color(rgb(16, 58, 28), rgb(26, 80, 42), start_h);
    let orange_bg = blend_color(rgb(70, 44, 4), rgb(90, 60, 10), start_h);
    let bg = blend_color(green_bg, orange_bg, run_t);
    let fg = blend_color(GREEN, ORANGE, run_t);
    let label = if p.running {
        "Pause"
    } else if p.active() {
        "Resume"
    } else {
        "Start"
    };
    pill_opt(s, 312., 136., 104., 36., bg, o, dx);
    text_opt(dc, s, 1, label, fg, 312., 136., 104., 36., true, o, dx);
}
