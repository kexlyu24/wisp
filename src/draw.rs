//! Shared layered-DIB drawing helpers, Liquid Glass control capsules, cached glyph icons, and text-input renderer.

use crate::*;

pub(crate) fn is_glass(s: &State) -> bool {
    s.settings.bg_style == settings::BG_STYLE_LIQUID_GLASS
}
/// The light on the glass. It leans while the notch is moving and settles with it, so highlights
/// travel along the edges as the panel opens, resizes or pops a notification.
pub(crate) fn glass_light(s: &State) -> liquid_glass::Light {
    let turn = 0.11 * s.velocity + 0.05 * s.notice_v + 0.05 * s.island_v + 0.0005 * s.panel_vel;
    liquid_glass::Light::new(turn.clamp(-1.3, 1.3))
}
/// Greys are picked for a black panel and turn into muddy slabs and unreadable labels on Liquid
/// Glass. There they become white at a matching strength, like Apple's vibrant labels and fills, so
/// they stand out on any backdrop. Black (shadows) and real colours stay as they are.
fn vibrant(s: &State, color: u32, opacity: f64) -> (u32, f64) {
    if !is_glass(s) {
        return (color, opacity);
    }
    let (color, alpha) = vibrant_grey(color);
    (color, opacity * alpha)
}
pub(crate) fn vibrant_grey(color: u32) -> (u32, f64) {
    let c = [color & 255, (color >> 8) & 255, (color >> 16) & 255].map(|v| v as f64);
    let (lo, hi) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    let ease = |a: f64, b: f64, x: f64| {
        let k = ((x - a) / (b - a)).clamp(0., 1.);
        k * k * (3. - 2. * k)
    };
    // Partly grey colours (a label fading to blue) are converted partly, so blends never jump.
    let grey = (1. - ease(10., 40., hi - lo)) * ease(2., 8., hi);
    const STRENGTH: [(f64, f64); 8] = [
        (8., 0.04),
        (28., 0.08),
        (40., 0.12),
        (52., 0.17),
        (72., 0.26),
        (99., 0.52),
        (152., 0.74),
        (245., 1.),
    ];
    let l = ((c[0] + c[1] + c[2]) / 3.).clamp(8., 245.);
    let k = STRENGTH.windows(2).find(|w| l <= w[1].0).map_or(1., |w| {
        w[0].1 + (w[1].1 - w[0].1) * (l - w[0].0) / (w[1].0 - w[0].0)
    });
    (blend_color(color, WHITE, grey), 1. + (k - 1.) * grey)
}
/// iOS-style shapes on glass: fields and buttons are capsules, larger cards rounder.
pub(crate) fn glass_radius(s: &State, h: f64, radius: f64) -> f64 {
    if !is_glass(s) {
        radius
    } else if h <= 36. {
        h / 2.
    } else {
        radius * 1.5
    }
}
/// A control resting on the glass panel, lit from the same side as its edges.
#[allow(clippy::too_many_arguments)]
unsafe fn control_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radius: f64,
    tint: u32,
    alpha: f64,
    rim: f64,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 || w <= 0. || h <= 0. {
        return;
    }
    let (dx, dy) = s.offset();
    s.renderer.as_ref().unwrap().control(
        glass_light(s),
        x + dx + extra_dx,
        y + dy,
        w,
        h,
        radius,
        tint,
        alpha * opacity,
        rim * opacity,
    );
}

pub(crate) unsafe fn text_opt(
    dc: Handle,
    s: &State,
    font: usize,
    label: &str,
    color: u32,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    center: bool,
    opacity: f64,
    extra_dx: f64,
) {
    text_align_opt(
        dc,
        s,
        font,
        label,
        color,
        x,
        y,
        w,
        h,
        if center { 1 } else { 0 },
        opacity,
        extra_dx,
    );
}
pub(crate) unsafe fn text_align_opt(
    dc: Handle,
    s: &State,
    font: usize,
    label: &str,
    color: u32,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    align: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (color, opacity) = vibrant(s, color, opacity);
    let (dx, dy) = s.offset();
    let (x, y) = (x + dx + extra_dx, y + dy);
    SelectObject(dc, s.fonts[font]);
    SetTextColor(dc, color);
    let left = s.px(x);
    let top = s.px(y);
    let rect = Rect {
        left,
        top,
        right: left + s.px(w),
        bottom: top + s.px(h),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    buffer.extend(label.encode_utf16());
    cached_text(dc, s, &buffer, rect, 0x8824 | align, opacity);
}
pub(crate) unsafe fn round_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    let (color, opacity) = vibrant_fill(s, color, opacity);
    solid_opt(s, x, y, w, h, r, color, opacity, extra_dx);
}
/// Light greys are drawn on something else (a file icon's page), so only darker fills are converted.
fn vibrant_fill(s: &State, color: u32, opacity: f64) -> (u32, f64) {
    if color & 255 < 180 {
        vibrant(s, color, opacity)
    } else {
        (color, opacity)
    }
}
/// `round_opt` that keeps its colour on glass, for surfaces that must cover what is below them.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn solid_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 || w <= 0. || h <= 0. {
        return;
    }
    let (dx, dy) = s.offset();
    let (x, y) = (x + dx + extra_dx, y + dy);
    let r_ref = s.renderer.as_ref().unwrap();
    if opacity >= 0.999 {
        r_ref.round(x, y, w, h, r, color);
    } else {
        r_ref.round_alpha(x, y, w, h, r, color, opacity);
    }
}
pub(crate) unsafe fn polygon_opt<const N: usize>(
    s: &State,
    points: [(f64, f64); N],
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let pts = points.map(|(x, y)| (x + dx + extra_dx, y + dy));
    let r_ref = s.renderer.as_ref().unwrap();
    if opacity >= 0.999 {
        r_ref.polygon(pts, color);
    } else {
        r_ref.polygon_alpha(pts, color, opacity);
    }
}
pub(crate) unsafe fn pill_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    round_opt(s, x, y, w, h, w.min(h) / 2., color, opacity, extra_dx);
}
pub(crate) unsafe fn round_alpha_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 || w <= 0. || h <= 0. {
        return;
    }
    let (color, opacity) = vibrant_fill(s, color, opacity);
    let (dx, dy) = s.offset();
    s.renderer
        .as_ref()
        .unwrap()
        .round_alpha(x + dx + extra_dx, y + dy, w, h, r, color, opacity);
}
pub(crate) unsafe fn stroke_round_alpha_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    width: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 || w <= 0. || h <= 0. {
        return;
    }
    let (dx, dy) = s.offset();
    s.renderer.as_ref().unwrap().stroke_round_alpha(
        x + dx + extra_dx,
        y + dy,
        w,
        h,
        r,
        width,
        color,
        opacity,
    );
}
pub(crate) unsafe fn pill_alpha_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    round_alpha_opt(s, x, y, w, h, w.min(h) / 2., color, opacity, extra_dx);
}
/// A capsule: translucent with a lit edge of strength `rim` on glass, `color` on other styles.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn glass_pill_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: u32,
    glass_alpha: f64,
    rim: f64,
    opacity: f64,
    extra_dx: f64,
) {
    if is_glass(s) {
        let r = w.min(h) / 2.;
        control_opt(s, x, y, w, h, r, WHITE, glass_alpha, rim, opacity, extra_dx);
    } else {
        pill_opt(s, x, y, w, h, color, opacity, extra_dx);
    }
}
/// A coloured button: tinted glass with a white label's contrast on glass, `color` on other styles.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn accent_pill_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if is_glass(s) {
        let (tint, alpha) = vibrant_grey(color);
        let r = w.min(h) / 2.;
        control_opt(s, x, y, w, h, r, tint, 0.86 * alpha, 0.5, opacity, extra_dx);
    } else {
        pill_opt(s, x, y, w, h, color, opacity, extra_dx);
    }
}
/// A field, track or card: translucent with a faint lit edge on glass, `color` on other styles.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn glass_surface_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radius: f64,
    color: u32,
    glass_alpha: f64,
    opacity: f64,
    extra_dx: f64,
) {
    if is_glass(s) {
        let r = glass_radius(s, h, radius);
        control_opt(
            s,
            x,
            y,
            w,
            h,
            r,
            WHITE,
            glass_alpha,
            0.22,
            opacity,
            extra_dx,
        );
    } else {
        round_opt(s, x, y, w, h, radius, color, opacity, extra_dx);
    }
}
pub(crate) unsafe fn ring_alpha_opt(
    s: &State,
    cx: f64,
    cy: f64,
    r: f64,
    w: f64,
    start: f64,
    sweep: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (color, opacity) = vibrant_fill(s, color, opacity);
    let (dx, dy) = s.offset();
    s.renderer.as_ref().unwrap().ring_alpha(
        cx + dx + extra_dx,
        cy + dy,
        r,
        w,
        start,
        sweep,
        color,
        opacity,
    );
}
pub(crate) unsafe fn polygon_alpha_opt<const N: usize>(
    s: &State,
    points: [(f64, f64); N],
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    s.renderer.as_ref().unwrap().polygon_alpha(
        points.map(|(x, y)| (x + dx + extra_dx, y + dy)),
        color,
        opacity,
    );
}
pub(crate) unsafe fn icon_opt(
    s: &State,
    index: usize,
    x: f64,
    y: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (color, opacity) = vibrant(s, color, opacity);
    let (dx, dy) = s.offset();
    let (x, y) = (x + dx + extra_dx, y + dy);
    cached_icon(s, index, x, y, color, opacity);
}
/// Icons as cached coverage masks, like `cached_text`: GDI+'s antialiased strokes cost ~60 µs an icon
/// every frame. Each icon is rendered once per quarter-pixel phase, so moving icons still glide
/// instead of snapping to whole pixels. The speaker's variant (waves or muted) is part of the key.
pub(crate) struct IconCanvas {
    pub(crate) renderer: render::Renderer,
    pub(crate) pixels: Box<[u32]>,
}
pub(crate) const ICON_CANVAS: usize = 96;
pub(crate) const ICON_PAD: f64 = 4.;
#[derive(Default)]
pub(crate) struct IconCache {
    pub(crate) canvas: Option<IconCanvas>,
    pub(crate) masks: std::collections::HashMap<(usize, u8, u8, u8), Mask>,
}
/// A coverage mask cropped to its ink, `left`/`top` relative to where the icon was drawn.
pub(crate) struct Mask {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) cov: Vec<u8>,
}
pub(crate) unsafe fn cached_icon(
    s: &State,
    index: usize,
    x: f64,
    y: f64,
    color: u32,
    opacity: f64,
) {
    let (px, py) = (x * s.scale, y * s.scale);
    let (mut ix, mut iy) = (px.floor(), py.floor());
    let (mut qx, mut qy) = (((px - ix) * 4.).round(), ((py - iy) * 4.).round());
    if qx >= 4. {
        ix += 1.;
        qx = 0.;
    }
    if qy >= 4. {
        iy += 1.;
        qy = 0.;
    }
    let variant = if index == 8 {
        let (l, muted) = if s.vol_level >= 0. {
            (s.vol_level, s.vol_muted)
        } else {
            (
                s.music_anim.vol_display_level,
                s.music_anim.vol_display_muted,
            )
        };
        if muted {
            4
        } else {
            let l = l.max(0.);
            if l <= 0.001 {
                0
            } else if l < 0.34 {
                1
            } else if l < 0.67 {
                2
            } else {
                3
            }
        }
    } else {
        0
    };
    let mut cache = s.icon_cache.borrow_mut();
    let key = (index, variant, qx as u8, qy as u8);
    if !cache.masks.contains_key(&key) {
        let canvas = cache.canvas.get_or_insert_with(|| {
            let mut pixels = vec![0u32; ICON_CANVAS * ICON_CANVAS].into_boxed_slice();
            let renderer = render::Renderer::new(
                pixels.as_mut_ptr(),
                ICON_CANVAS,
                ICON_CANVAS as i32,
                s.scale,
            );
            IconCanvas { renderer, pixels }
        });
        canvas.pixels.fill(0xff000000);
        let at = |q: f64| (ICON_PAD + q / 4.) / s.scale;
        icon_with(s, &canvas.renderer, index, at(qx), at(qy), WHITE);
        canvas.renderer.flush();
        let n = ICON_CANVAS as i32;
        let (mut x0, mut y0, mut x1, mut y1) = (n, n, 0, 0);
        for y in 0..n {
            for x in 0..n {
                if canvas.pixels[(y * n + x) as usize] & 0xff != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        let mask = if x0 >= x1 {
            Mask {
                left: 0,
                top: 0,
                w: 0,
                h: 0,
                cov: Vec::new(),
            }
        } else {
            let cov = (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (y, x)))
                .map(|(y, x)| (canvas.pixels[(y * n + x) as usize] & 0xff) as u8)
                .collect();
            Mask {
                left: x0 - ICON_PAD as i32,
                top: y0 - ICON_PAD as i32,
                w: x1 - x0,
                h: y1 - y0,
                cov,
            }
        };
        cache.masks.insert(key, mask);
    }
    let mask = &cache.masks[&key];
    let clip = Rect {
        left: 0,
        top: 0,
        right: s.stride as i32,
        bottom: s.px(DIB_H),
    };
    blend_mask(
        s,
        &mask.cov,
        mask.w,
        Rect {
            left: ix as i32 + mask.left,
            top: iy as i32 + mask.top,
            right: ix as i32 + mask.left + mask.w,
            bottom: iy as i32 + mask.top + mask.h,
        },
        clip,
        color,
        opacity,
    );
}
pub(crate) unsafe fn transport_opt(
    s: &State,
    cx: f64,
    cy: f64,
    index: usize,
    playing: bool,
    color: u32,
    opacity: f64,
    extra_dx: f64,
    scale: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let (cx, cy) = (cx + dx + extra_dx, cy + dy);
    let sc = scale.clamp(0.75, 1.25);
    let p = |x: f64, y: f64| (cx + x * sc, cy + y * sc);
    let r = s.renderer.as_ref().unwrap();
    let poly3 = |pts: [(f64, f64); 3]| {
        if opacity >= 0.999 {
            r.polygon(pts, color);
        } else {
            r.polygon_alpha(pts, color, opacity);
        }
    };
    let bar = |x: f64, y: f64, w: f64, h: f64, rad: f64| {
        if opacity >= 0.999 {
            r.round(x, y, w, h, rad, color);
        } else {
            r.round_alpha(x, y, w, h, rad, color, opacity);
        }
    };
    match index {
        0 => {
            poly3([p(0., -6.5), p(0., 6.5), p(-10., 0.)]);
            poly3([p(10., -6.5), p(10., 6.5), p(0., 0.)]);
        }
        1 => {
            if playing {
                bar(cx - 6. * sc, cy - 8. * sc, 4. * sc, 16. * sc, 1.2 * sc);
                bar(cx + 2. * sc, cy - 8. * sc, 4. * sc, 16. * sc, 1.2 * sc);
            } else {
                poly3([p(-5., -8.5), p(-5., 8.5), p(9., 0.)]);
            }
        }
        2 => {
            poly3([p(-10., -6.5), p(-10., 6.5), p(0., 0.)]);
            poly3([p(0., -6.5), p(0., 6.5), p(10., 0.)]);
        }
        _ => {}
    }
}
pub(crate) unsafe fn draw_file_icon_opt(
    s: &State,
    kind: FileKind,
    x: f64,
    y: f64,
    color: u32,
    bg_color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let (x, y) = (x + dx + extra_dx, y + dy);
    let r = s.renderer.as_ref().unwrap();
    let rr = |rx: f64, ry: f64, rw: f64, rh: f64, rad: f64, col: u32| {
        if opacity >= 0.999 {
            r.round(rx, ry, rw, rh, rad, col);
        } else {
            r.round_alpha(rx, ry, rw, rh, rad, col, opacity);
        }
    };
    let poly3 = |pts: [(f64, f64); 3], col: u32| {
        if opacity >= 0.999 {
            r.polygon(pts, col);
        } else {
            r.polygon_alpha(pts, col, opacity);
        }
    };
    let poly4 = |pts: [(f64, f64); 4], col: u32| {
        if opacity >= 0.999 {
            r.polygon(pts, col);
        } else {
            r.polygon_alpha(pts, col, opacity);
        }
    };
    let poly6 = |pts: [(f64, f64); 6], col: u32| {
        if opacity >= 0.999 {
            r.polygon(pts, col);
        } else {
            r.polygon_alpha(pts, col, opacity);
        }
    };
    match kind {
        FileKind::Folder => {
            rr(x, y + 2., 6., 3., 1., color);
            rr(x, y + 4., 16., 11., 2., color);
            rr(x + 1.5, y + 6., 13., 8., 1., bg_color);
            poly4(
                [
                    (x + 1., y + 7.5),
                    (x + 15., y + 7.5),
                    (x + 13.5, y + 13.5),
                    (x + 2.5, y + 13.5),
                ],
                color,
            );
        }
        FileKind::Image => {
            rr(x, y + 1., 16., 13., 2., color);
            rr(x + 1.5, y + 2.5, 13., 10., 1., bg_color);
            poly3(
                [(x + 3., y + 11.), (x + 7., y + 6.), (x + 11., y + 11.)],
                color,
            );
            poly3(
                [(x + 9., y + 11.), (x + 12., y + 7.5), (x + 14., y + 11.)],
                color,
            );
            rr(x + 10., y + 3.5, 3., 3., 1.5, color);
        }
        FileKind::Audio => {
            rr(x + 5., y + 2., 2., 9., 0.8, color);
            rr(x + 12., y, 2., 9., 0.8, color);
            poly4(
                [
                    (x + 5., y + 2.),
                    (x + 14., y),
                    (x + 14., y + 3.),
                    (x + 5., y + 5.),
                ],
                color,
            );
            rr(x + 2., y + 8., 5., 4., 2., color);
            rr(x + 9., y + 6., 5., 4., 2., color);
        }
        FileKind::Code => {
            poly6(
                [
                    (x + 4.5, y + 3.),
                    (x + 1.5, y + 7.5),
                    (x + 4.5, y + 12.),
                    (x + 6., y + 10.5),
                    (x + 3.8, y + 7.5),
                    (x + 6., y + 4.5),
                ],
                color,
            );
            poly6(
                [
                    (x + 11.5, y + 3.),
                    (x + 14.5, y + 7.5),
                    (x + 11.5, y + 12.),
                    (x + 10., y + 10.5),
                    (x + 12.2, y + 7.5),
                    (x + 10., y + 4.5),
                ],
                color,
            );
            poly4(
                [
                    (x + 8.5, y + 2.),
                    (x + 10., y + 2.),
                    (x + 7.5, y + 13.),
                    (x + 6., y + 13.),
                ],
                color,
            );
        }
        FileKind::Archive => {
            rr(x + 1., y + 1., 14., 14., 2., color);
            rr(x + 6.5, y + 2., 3., 12., 0.5, bg_color);
            rr(x + 6.5, y + 3., 1.5, 1.5, 0.5, color);
            rr(x + 8., y + 5., 1.5, 1.5, 0.5, color);
            rr(x + 6.5, y + 7., 1.5, 1.5, 0.5, color);
            rr(x + 8., y + 9., 1.5, 1.5, 0.5, color);
            rr(x + 6., y + 11., 4., 3., 1., color);
        }
        FileKind::Document | FileKind::Generic => {
            rr(x + 2., y + 1., 12., 14., 1.5, color);
            poly3(
                [(x + 9., y + 1.), (x + 14., y + 1.), (x + 14., y + 6.)],
                bg_color,
            );
            poly3(
                [(x + 9., y + 1.), (x + 9., y + 6.), (x + 14., y + 6.)],
                color,
            );
            rr(x + 4., y + 6., 4., 1.5, 0.5, bg_color);
            rr(x + 4., y + 9., 7., 1.5, 0.5, bg_color);
            rr(x + 4., y + 11.5, 5., 1.5, 0.5, bg_color);
        }
    }
}
pub(crate) unsafe fn draw_close_button_t(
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
    let x_color = rgb(238, 238, 242);
    if is_glass(s) {
        let (fill, rim) = (0.16 + 0.16 * hover_t, 0.5);
        control_opt(
            s,
            cx - 8.,
            cy - 8.,
            16.,
            16.,
            8.,
            WHITE,
            fill,
            rim,
            opacity,
            extra_dx,
        );
    } else {
        let bg = blend_color(rgb(66, 66, 70), rgb(112, 112, 118), hover_t);
        pill_alpha_opt(s, cx - 8., cy - 8., 16., 16., bg, opacity, extra_dx);
    }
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
pub(crate) unsafe fn draw_close_button_opt(
    s: &State,
    cx: f64,
    cy: f64,
    hovered: bool,
    opacity: f64,
    extra_dx: f64,
) {
    draw_close_button_t(s, cx, cy, if hovered { 1. } else { 0. }, opacity, extra_dx);
}
// Finder-style file tile: a folded page (or blue folder) with the name and size underneath.
pub(crate) unsafe fn ring_opt(
    s: &State,
    cx: f64,
    cy: f64,
    r: f64,
    w: f64,
    start: f64,
    sweep: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (color, opacity) = vibrant_fill(s, color, opacity);
    let (dx, dy) = s.offset();
    let r_ref = s.renderer.as_ref().unwrap();
    if opacity >= 0.999 {
        r_ref.ring(cx + dx + extra_dx, cy + dy, r, w, start, sweep, color);
    } else {
        r_ref.ring_alpha(
            cx + dx + extra_dx,
            cy + dy,
            r,
            w,
            start,
            sweep,
            color,
            opacity,
        );
    }
}
pub(crate) unsafe fn text_width(dc: Handle, s: &State, font: usize, label: &str) -> f64 {
    SelectObject(dc, s.fonts[font]);
    let mut wide = s.text_buffer.borrow_mut();
    wide.clear();
    wide.extend(label.encode_utf16());
    let mut size = Size { x: 0, y: 0 };
    GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut size);
    size.x as f64 / s.scale
}
/// Text in the collapsed notch: no reveal offset, vertically centered in the strip.
pub(crate) unsafe fn collapsed_text(
    dc: Handle,
    s: &State,
    font: usize,
    label: &str,
    color: u32,
    x: f64,
    w: f64,
    align: u32,
    opacity: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (color, opacity) = vibrant(s, color, opacity);
    SelectObject(dc, s.fonts[font]);
    SetTextColor(dc, color);
    let left = s.px(x);
    let rect = Rect {
        left,
        top: 0,
        right: left + s.px(w),
        bottom: s.px(COL_H),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    buffer.extend(label.encode_utf16());
    cached_text(dc, s, &buffer, rect, 0x8824 | align, opacity);
}
/// One lyric line centered in the collapsed notch, offset vertically by `dy`; an empty line shows three dots.
pub(crate) unsafe fn collapsed_line(
    dc: Handle,
    s: &State,
    text: &str,
    x: f64,
    w: f64,
    dy: f64,
    opacity: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    if text.is_empty() {
        let r = s.renderer.as_ref().unwrap();
        for k in 0..3 {
            r.round_alpha(
                x + w / 2. - 12. + k as f64 * 9.,
                COL_H / 2. - 3. + dy,
                6.,
                6.,
                3.,
                WHITE,
                opacity * 0.8,
            );
        }
        return;
    }
    SelectObject(dc, s.fonts[7]);
    SetTextColor(dc, WHITE);
    let left = s.px(x);
    let top = s.px(dy);
    let rect = Rect {
        left,
        top,
        right: left + s.px(w),
        bottom: top + s.px(COL_H),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    buffer.extend(text.encode_utf16());
    cached_text(dc, s, &buffer, rect, 0x8825, opacity);
}

pub(crate) unsafe fn input_text(
    dc: Handle,
    s: &State,
    editor: &todo_input::Editor,
    text: &str,
    placeholder: &str,
    editing: bool,
    font: usize,
    tx: f64,
    fy: f64,
    tw: f64,
    fh: f64,
    dx: f64,
    o: f64,
) {
    let total = text_width(dc, s, font, text);
    let caret = text_width(dc, s, font, &text[..editor.caret]);
    let scroll = editor.viewport(caret, total, tw - 3.);
    let selected = editor.selection();
    if editing && !selected.is_empty() {
        let left = (text_width(dc, s, font, &text[..selected.start]) - scroll).clamp(0., tw);
        let right = (text_width(dc, s, font, &text[..selected.end]) - scroll).clamp(0., tw);
        round_opt(
            s,
            tx + left,
            fy + 5.,
            right - left,
            fh - 10.,
            2.,
            BLUE,
            o,
            dx,
        );
    }
    let saved = SaveDC(dc);
    if saved != 0 {
        let (ox, oy) = s.offset();
        IntersectClipRect(
            dc,
            s.px(tx + ox + dx),
            s.px(fy + oy),
            s.px(tx + tw + ox + dx),
            s.px(fy + fh + oy),
        );
        if text.is_empty() {
            text_opt(
                dc,
                s,
                font,
                placeholder,
                TERTIARY,
                tx,
                fy,
                tw,
                fh,
                false,
                o,
                dx,
            );
        } else {
            let (start, end, prefix_w) =
                todo_input::Editor::visible_range(text, scroll, total, tw, |prefix| {
                    text_width(dc, s, font, prefix)
                });
            let slice = &text[start..end];
            let slice_w = if start == 0 && end == text.len() {
                total
            } else {
                text_width(dc, s, font, slice)
            };
            text_opt(
                dc,
                s,
                font,
                slice,
                WHITE,
                tx - scroll + prefix_w,
                fy,
                slice_w + 4.,
                fh,
                false,
                o,
                dx,
            );
        }
        RestoreDC(dc, saved);
    }
    if editing && (s.clock.elapsed().as_secs_f64() * 2.) as i64 % 2 == 0 {
        round_opt(
            s,
            tx + (caret - scroll).clamp(0., tw - 2.) + 1.,
            fy + 7.,
            1.6,
            fh - 14.,
            0.8,
            BLUE,
            o,
            dx,
        );
    }
}
/// Settings, in the style of iOS / macOS dark mode: inset grouped cards with switches, a segmented
/// control for the music player, and a footer with the version and Quit.
pub(crate) fn update_note_lines(notes: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for line in notes.lines() {
        let mut wrapped = String::new();
        for word in line.split_whitespace() {
            if wrapped.chars().count() + word.chars().count() > 48 && !wrapped.is_empty() {
                lines.push(std::mem::take(&mut wrapped));
            }
            if !wrapped.is_empty() {
                wrapped.push(' ');
            }
            wrapped.extend(word.chars().take(60));
        }
        lines.push(wrapped);
    }
    lines
}

/// One line of text, vertically centered in its box and cut with "…"; `align` 0 left, 1 center, 2 right.
pub(crate) unsafe fn line_text(
    dc: Handle,
    s: &State,
    font: usize,
    label: &str,
    color: u32,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    align: u32,
    opacity: f64,
) {
    if opacity <= 0.001 || w <= 0. {
        return;
    }
    let (color, opacity) = vibrant(s, color, opacity);
    SelectObject(dc, s.fonts[font]);
    SetTextColor(dc, color);
    let left = s.px(x);
    let top = s.px(y);
    let rect = Rect {
        left,
        top,
        right: left + s.px(w),
        bottom: top + s.px(h),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    let mut tmp = [0u16; 2];
    for ch in label.chars().take(400) {
        buffer.extend_from_slice(ch.encode_utf16(&mut tmp));
    }
    cached_text(dc, s, &buffer, rect, 0x8824 | align, opacity);
}
pub(crate) unsafe fn clock(dc: Handle, s: &State, opacity: f64) {
    if opacity <= 0.001 {
        return;
    }
    SelectObject(dc, s.fonts[0]);
    SetTextColor(dc, WHITE);
    let mut now = Time::default();
    GetLocalTime(&mut now);
    let hour = if s.settings.clock_24h {
        now.hour
    } else {
        (now.hour + 11) % 12 + 1
    };
    let time = format!("{}:{:02}", hour, now.minute);
    // Keep a fixed centered box width so expand/collapse width animations hit TextCache 100%.
    let clock_w = 96.;
    let geom = s.island_geometry();
    let left = s.px(geom.main_x + (geom.main_w - clock_w) * 0.5);
    let rect = Rect {
        left,
        top: 0,
        right: left + s.px(clock_w),
        bottom: s.px(COL_H),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    buffer.extend(time.encode_utf16());
    cached_text(dc, s, &buffer, rect, 0x8825, opacity);
}
pub(crate) unsafe fn artwork(s: &State, x: f64, y: f64, size: f64, radius: f64, opacity: f64) {
    if opacity <= 0.001 {
        return;
    }
    let r = s.renderer.as_ref().unwrap();
    if !r.artwork(x, y, size, radius, opacity) {
        if opacity >= 0.999 {
            r.round(x, y, size, size, radius, rgb(36, 36, 40));
        } else {
            r.round_alpha(x, y, size, size, radius, rgb(36, 36, 40), opacity);
        }
        if size >= 30. {
            cached_icon(
                s,
                2,
                x + size / 2. - 9.,
                y + size / 2. - 9.,
                SECONDARY,
                opacity,
            );
        }
    }
}
/// SF Symbols-style line icons on an 18 pt grid (origin at x,y): antialiased 1.6 pt strokes with round caps.
/// 2 music.note, 3 tray.and.arrow.down, 4 the same tray at drop-zone size, 5 calendar, 6 list.bullet, 7 stopwatch.
pub(crate) unsafe fn icon_with(
    s: &State,
    r: &render::Renderer,
    index: usize,
    x: f64,
    y: f64,
    color: u32,
) {
    let k = if index == 4 { 1.35 } else { 1. };
    let p = |px: f64, py: f64| (x + px * k, y + py * k);
    let w = 1.6 * k;
    match index {
        2 => {
            r.ellipse(x + 6. * k, y + 14.1 * k, 3.4 * k, 2.6 * k, color);
            r.stroke(&[p(9., 14.), p(9., 2.)], false, 1.7 * k, color);
            r.stroke_bezier(
                [p(9., 2.), p(11.9, 2.7), p(14.6, 4.3), p(14.1, 8.)],
                1.7 * k,
                color,
            );
        }
        3 | 4 => {
            r.stroke(
                &[
                    p(1.2, 9.6),
                    p(5.6, 9.6),
                    p(6.9, 12.),
                    p(11.1, 12.),
                    p(12.4, 9.6),
                    p(16.8, 9.6),
                    p(16.8, 15.6),
                    p(1.2, 15.6),
                ],
                true,
                w,
                color,
            );
            r.stroke(&[p(9., 1.), p(9., 7.6)], false, w, color);
            r.stroke(&[p(6.1, 4.9), p(9., 7.8), p(11.9, 4.9)], false, w, color);
        }
        5 => {
            r.stroke_round(x + 1.2, y + 2.8, 15.6, 13.8, 3.4, w, color);
            r.stroke(&[p(1.2, 6.9), p(16.8, 6.9)], false, w, color);
            for tx in [5.3, 12.7] {
                r.stroke(&[p(tx, 1.), p(tx, 4.2)], false, w, color);
            }
            for dx in [5.4, 9., 12.6] {
                for dy in [10.2, 13.3] {
                    r.ellipse(x + dx, y + dy, 0.95, 0.95, color);
                }
            }
        }
        6 => {
            for ry in [4., 9., 14.] {
                r.ellipse(x + 2.6, y + ry, 1.3, 1.3, color);
                r.stroke(&[p(6.4, ry), p(16.4, ry)], false, w, color);
            }
        }
        8 => {
            r.polygon(
                [
                    p(1.4, 6.6),
                    p(4.6, 6.6),
                    p(9., 2.8),
                    p(9., 15.2),
                    p(4.6, 11.4),
                    p(1.4, 11.4),
                ],
                color,
            );
            let (vol_l, vol_m) = if s.vol_level >= 0. {
                (s.vol_level, s.vol_muted)
            } else {
                (
                    s.music_anim.vol_display_level,
                    s.music_anim.vol_display_muted,
                )
            };
            if vol_m {
                r.stroke(&[p(12.2, 6.6), p(16.6, 11.4)], false, w, color);
                r.stroke(&[p(16.6, 6.6), p(12.2, 11.4)], false, w, color);
            } else {
                let level = vol_l.max(0.);
                let waves = if level <= 0.001 {
                    0
                } else if level < 0.34 {
                    1
                } else if level < 0.67 {
                    2
                } else {
                    3
                };
                if waves >= 1 {
                    r.stroke_bezier(
                        [p(11., 6.6), p(12.4, 7.7), p(12.4, 10.3), p(11., 11.4)],
                        w,
                        color,
                    );
                }
                if waves >= 2 {
                    r.stroke_bezier(
                        [p(13.2, 4.6), p(15.5, 6.4), p(15.5, 11.6), p(13.2, 13.4)],
                        w,
                        color,
                    );
                }
                if waves >= 3 {
                    r.stroke_bezier(
                        [p(15.4, 2.6), p(18.4, 5.2), p(18.4, 12.8), p(15.4, 15.4)],
                        w,
                        color,
                    );
                }
            }
        }
        9 => {
            r.stroke_round(x + 1., y + 2., 16., 11.4, 4.6, w, color);
            r.stroke(&[p(5., 13.4), p(4.2, 16.4), p(8.6, 13.4)], false, w, color);
            for qx in [6.4, 10.8] {
                r.ellipse(x + qx, y + 7.2, 1.5, 1.5, color);
                r.stroke(&[p(qx + 1.2, 7.4), p(qx + 0.2, 9.8)], false, 1.3, color);
            }
        }
        10 => {
            // gearshape: a ring with eight short teeth and a hub.
            r.stroke_ellipse(x + 9., y + 9., 5.2, 5.2, w, color);
            r.stroke_ellipse(x + 9., y + 9., 2.1, 2.1, w, color);
            for k in 0..8 {
                let a = k as f64 * std::f64::consts::FRAC_PI_4;
                r.stroke(
                    &[
                        p(9. + 5.2 * a.cos(), 9. + 5.2 * a.sin()),
                        p(9. + 7.7 * a.cos(), 9. + 7.7 * a.sin()),
                    ],
                    false,
                    2.3,
                    color,
                );
            }
        }
        7 => {
            r.stroke_ellipse(x + 9., y + 10.4, 6.6, 6.6, w, color);
            r.stroke(&[p(7., 1.2), p(11., 1.2)], false, w, color);
            r.stroke(&[p(9., 1.2), p(9., 3.6)], false, w, color);
            r.stroke(&[p(14.4, 4.8), p(15.6, 3.6)], false, w, color);
            r.stroke(&[p(9., 10.4), p(9., 6.8)], false, w, color);
        }
        11 => {
            // App grid (2x2 rounded squares)
            let s_size = 5.2 * k;
            let rad = 1.4 * k;
            r.stroke_round(x + 2.5 * k, y + 2.5 * k, s_size, s_size, rad, w, color);
            r.stroke_round(x + 10.2 * k, y + 2.5 * k, s_size, s_size, rad, w, color);
            r.stroke_round(x + 2.5 * k, y + 10.2 * k, s_size, s_size, rad, w, color);
            r.stroke_round(x + 10.2 * k, y + 10.2 * k, s_size, s_size, rad, w, color);
        }
        12 => {
            // Search / magnifying glass
            let cx = x + 7.2 * k;
            let cy = y + 7.2 * k;
            let rad = 4.2 * k;
            r.stroke_ellipse(cx, cy, rad, rad, w, color);
            let h_start = (cx + rad * 0.707, cy + rad * 0.707);
            let h_end = (cx + 7.6 * k, cy + 7.6 * k);
            r.stroke(&[h_start, h_end], false, 2.0 * k, color);
        }
        13 => {
            // bell: top dome and flared sides, bottom rim, and clapper.
            r.stroke_bezier(
                [p(9., 3.8), p(5.8, 5.5), p(5.2, 10.5), p(3.5, 13.0)],
                w,
                color,
            );
            r.stroke_bezier(
                [p(9., 3.8), p(12.2, 5.5), p(12.8, 10.5), p(14.5, 13.0)],
                w,
                color,
            );
            r.stroke(&[p(2.8, 13.0), p(15.2, 13.0)], false, w, color);
            r.ellipse(x + 9., y + 2.5, 1.2, 1.2, color);
            r.stroke_bezier(
                [p(7.6, 13.6), p(7.6, 15.6), p(10.4, 15.6), p(10.4, 13.6)],
                w,
                color,
            );
        }
        _ => {}
    }
}
