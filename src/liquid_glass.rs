//! Native CPU Liquid Glass material pass for Wisp.
//!
//! Kept Win32-free so optical math, SDF geometry, bounds clamping, and premultiplied-alpha
//! invariants can be unit-tested on any host.

/// Logical width of the curved glass bevel around exposed edges.
pub(crate) const RIM: f64 = 16.;

/// Peak inward optical refraction displacement at the outer lip (logical pixels).
const MAX_REFRACTION_PT: f32 = 18.0;

/// Tangential radial dome curvature along straight bevel edges (logical pixels),
/// bending horizontal/vertical lines cleanly inward as they cross the curved glass lip.
const DOME_PINCH_PT: f32 = 9.5;

/// Chromatic dispersion spread (+/- fraction of displacement for R and B channels).
const DISPERSION_FRAC: f32 = 0.20;

/// Exposed silhouette geometry used for exact analytical SDF distance & surface normals.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RimShape {
    /// Floating Island pill: all four edges and corners are exposed glass.
    Island {
        x0: f64,
        x1: f64,
        top_r: f64,
        bot_r: f64,
    },
    /// Classic Notch attached flush to the top monitor edge (`y = 0`):
    /// only the left/right concave shoulders, vertical sides, and bottom corners/edge are glass.
    ClassicNotch { shoulder: f64, bot_r: f64 },
}

/// Pre-softened & rim-tone-mapped full-resolution desktop capture slice used for crisp
/// convex-bevel refraction on the UI thread.
#[derive(Clone, Copy)]
pub(crate) struct GlassBackdrop<'a> {
    pub width: usize,
    pub height: usize,
    pub raw: &'a [u32],
}

/// Gentler optical blur for Liquid Glass so background shapes stay alive behind the crystal body
/// while still responding smoothly to the user's Blur slider (1..=30 px).
pub(crate) fn liquid_glass_blur(blur: u32) -> u32 {
    if blur == 0 {
        0
    } else {
        ((blur * 3 + 2) / 5).max(1)
    }
}

/// Maps the user's Opacity percentage (`50..=100`) to the Liquid Glass base dark-tint weight.
/// At 70–90%, Liquid Glass stays noticeably clearer than Frost/Slate while ramping smoothly
/// toward full dark glass at 100%.
pub(crate) fn liquid_glass_base_tint(opacity: u32) -> f32 {
    if opacity >= 100 {
        return 1.0;
    }
    let op = (opacity.clamp(50, 100) as f32) / 100.0;
    let t = ((op - 0.50) / 0.50).clamp(0.0, 1.0);
    // 70% -> ~0.27, 80% -> ~0.40, 90% -> ~0.58
    0.16 + 0.66 * t * t
}

/// Applies Apple-style dark Liquid Glass vibrancy and luminance-adaptive scrim to an RGB triplet
/// (`0.0..=255.0`): boosts chroma so colors behind the glass glow through, keeps dark desktops
/// deep obsidian-clear, and smoothly deepens absorption over bright white windows so white UI text
/// stays readable.
pub(crate) fn tone_map_body(rgb: [f32; 3], opacity: u32) -> [f32; 3] {
    if opacity >= 100 {
        return [18.0, 20.0, 25.0];
    }
    let r0 = rgb[0].clamp(0.0, 255.0);
    let g0 = rgb[1].clamp(0.0, 255.0);
    let b0 = rgb[2].clamp(0.0, 255.0);
    let luma = 0.2126 * r0 + 0.7152 * g0 + 0.0722 * b0;
    let sat = 1.36;
    let vr = (luma + (r0 - luma) * sat).clamp(0.0, 255.0);
    let vg = (luma + (g0 - luma) * sat).clamp(0.0, 255.0);
    let vb = (luma + (b0 - luma) * sat).clamp(0.0, 255.0);

    let base_tint = liquid_glass_base_tint(opacity);
    let luma_n = luma * (1.0 / 255.0);
    // Bright windows behind Wisp receive extra dark glass absorption so white labels stay crisp;
    // dark browser bars stay deep obsidian-clear instead of washing into milky gray.
    let tint_a = (base_tint + 0.36 * luma_n * luma_n).clamp(0.0, 0.84);
    let keep = 1.0 - tint_a;
    let inv_l = 1.0 - luma_n;
    let dark_lift = inv_l * inv_l * (1.0 - base_tint) * 4.0;
    [
        (vr * keep + 14.0 * tint_a + dark_lift).clamp(0.0, 255.0),
        (vg * keep + 15.0 * tint_a + dark_lift * 1.05).clamp(0.0, 255.0),
        (vb * keep + 20.0 * tint_a + dark_lift * 1.15).clamp(0.0, 255.0),
    ]
}

/// Fast 1-pass separable 3-tap soft filter (`[1, 2, 1] / 4`) + Liquid Glass rim vibrancy/scrim
/// run on the background worker thread so refracted text/icons inside the curved glass bevel
/// look silky molten with minimal UI-thread work. Reuses `tmp` and `out` with zero steady-state
/// allocations.
pub(crate) fn prepare_rim_backdrop_into(
    src: &[u32],
    w: usize,
    h: usize,
    opacity: u32,
    tmp: &mut Vec<u32>,
    out: &mut Vec<u32>,
) {
    let n = w.saturating_mul(h);
    let rim_base_tint = liquid_glass_base_tint(opacity) * 0.62;
    let map_px = |r: u32, g: u32, b: u32| -> u32 {
        let [mr, mg, mb] = tone_map_rim_sample(r as f32, g as f32, b as f32, rim_base_tint);
        0xff00_0000
            | (((mr + 0.5) as u32).min(255) << 16)
            | (((mg + 0.5) as u32).min(255) << 8)
            | ((mb + 0.5) as u32).min(255)
    };
    if w < 3 || h < 3 || n > src.len() {
        out.clear();
        out.reserve(n.min(src.len()));
        out.extend(
            src[..n.min(src.len())]
                .iter()
                .map(|&p| map_px((p >> 16) & 255, (p >> 8) & 255, p & 255)),
        );
        return;
    }
    tmp.resize(n, 0);
    out.resize(n, 0);
    // Horizontal [1, 2, 1] / 4 pass
    for y in 0..h {
        let row = &src[y * w..y * w + w];
        let dst = &mut tmp[y * w..y * w + w];
        dst[0] = row[0];
        dst[w - 1] = row[w - 1];
        for x in 1..w - 1 {
            let a = row[x - 1];
            let b = row[x];
            let c = row[x + 1];
            let r = (((a >> 16) & 255) + (((b >> 16) & 255) << 1) + ((c >> 16) & 255) + 2) >> 2;
            let g = (((a >> 8) & 255) + (((b >> 8) & 255) << 1) + ((c >> 8) & 255) + 2) >> 2;
            let bl = ((a & 255) + ((b & 255) << 1) + (c & 255) + 2) >> 2;
            dst[x] = 0xff00_0000 | (r << 16) | (g << 8) | bl;
        }
    }
    // Vertical [1, 2, 1] / 4 pass + rim vibrancy/adaptive scrim
    for (dst, &p) in out[..w].iter_mut().zip(&tmp[..w]) {
        *dst = map_px((p >> 16) & 255, (p >> 8) & 255, p & 255);
    }
    for (dst, &p) in out[(h - 1) * w..h * w]
        .iter_mut()
        .zip(&tmp[(h - 1) * w..h * w])
    {
        *dst = map_px((p >> 16) & 255, (p >> 8) & 255, p & 255);
    }
    for y in 1..h - 1 {
        let prev = &tmp[(y - 1) * w..y * w];
        let curr = &tmp[y * w..(y + 1) * w];
        let next = &tmp[(y + 1) * w..(y + 2) * w];
        let dst = &mut out[y * w..(y + 1) * w];
        for x in 0..w {
            let a = prev[x];
            let b = curr[x];
            let c = next[x];
            let r = (((a >> 16) & 255) + (((b >> 16) & 255) << 1) + ((c >> 16) & 255) + 2) >> 2;
            let g = (((a >> 8) & 255) + (((b >> 8) & 255) << 1) + ((c >> 8) & 255) + 2) >> 2;
            let bl = ((a & 255) + ((b & 255) << 1) + (c & 255) + 2) >> 2;
            dst[x] = map_px(r, g, bl);
        }
    }
}

#[inline(always)]
fn tone_map_rim_sample(r0: f32, g0: f32, b0: f32, rim_base_tint: f32) -> [f32; 3] {
    let luma = 0.2126 * r0 + 0.7152 * g0 + 0.0722 * b0;
    let sat = 1.42;
    let vr = (luma + (r0 - luma) * sat).clamp(0.0, 255.0);
    let vg = (luma + (g0 - luma) * sat).clamp(0.0, 255.0);
    let vb = (luma + (b0 - luma) * sat).clamp(0.0, 255.0);

    let luma_n = luma * (1.0 / 255.0);
    let tint_a = (rim_base_tint + 0.26 * luma_n * luma_n).clamp(0.0, 0.74);
    let keep = 1.0 - tint_a;
    let inv_l = 1.0 - luma_n;
    let lift = inv_l * inv_l * (1.0 - rim_base_tint) * 6.0;
    [
        (vr * keep + 16.0 * tint_a + lift).clamp(0.0, 255.0),
        (vg * keep + 18.0 * tint_a + lift * 1.05).clamp(0.0, 255.0),
        (vb * keep + 24.0 * tint_a + lift * 1.15).clamp(0.0, 255.0),
    ]
}

/// Fast clamped single-channel bilinear sample (`0.0..=255.0`).
/// Caller validates `width > 0 && height > 0 && width * height <= src.len()` up front.
#[inline(always)]
fn sample_bilinear_ch_unchecked(
    src: &[u32],
    width: usize,
    height: usize,
    fx: f32,
    fy: f32,
    shift: u32,
) -> f32 {
    let cx = fx.clamp(0.0, (width - 1) as f32);
    let cy = fy.clamp(0.0, (height - 1) as f32);
    let x0 = cx as usize;
    let y0 = cy as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = cx - x0 as f32;
    let ty = cy - y0 as f32;

    let row0 = y0 * width;
    let row1 = y1 * width;
    let a = ((src[row0 + x0] >> shift) & 255) as f32;
    let b = ((src[row0 + x1] >> shift) & 255) as f32;
    let c = ((src[row1 + x0] >> shift) & 255) as f32;
    let d = ((src[row1 + x1] >> shift) & 255) as f32;
    let top = a + (b - a) * tx;
    let bot = c + (d - c) * tx;
    top + (bot - top) * ty
}

#[cfg(test)]
fn sample_bilinear_ch(
    src: &[u32],
    width: usize,
    height: usize,
    fx: f32,
    fy: f32,
    shift: u32,
) -> Option<f32> {
    if width == 0 || height == 0 || width.checked_mul(height)? > src.len() {
        return None;
    }
    Some(sample_bilinear_ch_unchecked(
        src, width, height, fx, fy, shift,
    ))
}

/// Exact analytical signed inward distance and unit inward normal `(dist, nx, ny, rim_mask)` for a
/// point `(px, py)` inside `shape`. Returns `None` if `(px, py)` lies outside the shape.
/// `rim_mask` fades smoothly to `0.0` at the top bezel attachment of `ClassicNotch`.
#[inline]
pub(crate) fn shape_sdf(
    shape: RimShape,
    width: f32,
    height: f32,
    px: f32,
    py: f32,
) -> Option<(f32, f32, f32, f32)> {
    match shape {
        RimShape::Island {
            x0,
            x1,
            top_r,
            bot_r,
        } => {
            let (x0, x1) = (x0 as f32, x1 as f32);
            if px < x0 || px > x1 || py < 0.0 || py > height {
                return None;
            }
            let hx = (x1 - x0) * 0.5;
            let hy = height * 0.5;
            if hx <= 0.0 || hy <= 0.0 {
                return None;
            }
            let cx = (x0 + x1) * 0.5;
            let cy = hy;
            let sx = px - cx;
            let sy = py - cy;
            let abs_x = sx.abs();
            let abs_y = sy.abs();
            let r = (if sy < 0.0 { top_r as f32 } else { bot_r as f32 })
                .min(hx)
                .min(hy)
                .max(0.0);
            let ix = hx - r;
            let iy = hy - r;
            if abs_x > ix && abs_y > iy {
                let qx = abs_x - ix;
                let qy = abs_y - iy;
                let len2 = qx * qx + qy * qy;
                if len2 > r * r {
                    return None;
                }
                let len = len2.sqrt();
                let dist = (r - len).max(0.0);
                let (nx, ny) = if len > 1e-5 {
                    let inv = 1.0 / len;
                    (
                        if sx < 0.0 { qx * inv } else { -qx * inv },
                        if sy < 0.0 { qy * inv } else { -qy * inv },
                    )
                } else {
                    (0.0, 0.0)
                };
                Some((dist, nx, ny, 1.0))
            } else {
                let dx = hx - abs_x;
                let dy = hy - abs_y;
                if dx < dy {
                    Some((dx, if sx < 0.0 { 1.0 } else { -1.0 }, 0.0, 1.0))
                } else {
                    Some((dy, 0.0, if sy < 0.0 { 1.0 } else { -1.0 }, 1.0))
                }
            }
        }
        RimShape::ClassicNotch { shoulder, bot_r } => {
            if px < 0.0 || px > width || py < 0.0 || py > height {
                return None;
            }
            let sh = (shoulder as f32).clamp(0.0, width * 0.45).min(height);
            let r = (bot_r as f32)
                .clamp(0.0, ((width - 2.0 * sh) * 0.5).max(0.0))
                .min((height - sh).max(0.0));
            // Smooth fade-out right where Classic Notch welds to the top monitor edge (y = 0).
            let fade_h = (sh * 2.4).max(1.0);
            let tf = (py / fade_h).clamp(0.0, 1.0);
            let top_mask = tf * tf * (3.0 - 2.0 * tf);

            if py < sh {
                let dy = py - sh;
                let len_l = (px * px + dy * dy).sqrt();
                let rx = width - px;
                let len_r = (rx * rx + dy * dy).sqrt();
                let dl = len_l - sh;
                let dr = len_r - sh;
                if dl < 0.0 || dr < 0.0 {
                    return None;
                }
                let db = height - py;
                if db <= dl.min(dr) {
                    Some((db, 0.0, -1.0, top_mask))
                } else if dl <= dr {
                    let inv = 1.0 / len_l.max(1e-5);
                    Some((dl, px * inv, dy * inv, top_mask))
                } else {
                    let inv = 1.0 / len_r.max(1e-5);
                    Some((dr, -rx * inv, dy * inv, top_mask))
                }
            } else {
                if px < sh || px > width - sh {
                    return None;
                }
                let left_cx = sh + r;
                let right_cx = width - sh - r;
                let bot_cy = height - r;
                if py > bot_cy && px < left_cx {
                    let qx = left_cx - px;
                    let qy = py - bot_cy;
                    let len2 = qx * qx + qy * qy;
                    if len2 > r * r {
                        return None;
                    }
                    let len = len2.sqrt();
                    let (nx, ny) = if len > 1e-5 {
                        let inv = 1.0 / len;
                        (qx * inv, -qy * inv)
                    } else {
                        (0.0, 0.0)
                    };
                    Some(((r - len).max(0.0), nx, ny, top_mask))
                } else if py > bot_cy && px > right_cx {
                    let qx = px - right_cx;
                    let qy = py - bot_cy;
                    let len2 = qx * qx + qy * qy;
                    if len2 > r * r {
                        return None;
                    }
                    let len = len2.sqrt();
                    let (nx, ny) = if len > 1e-5 {
                        let inv = 1.0 / len;
                        (-qx * inv, -qy * inv)
                    } else {
                        (0.0, 0.0)
                    };
                    Some(((r - len).max(0.0), nx, ny, top_mask))
                } else {
                    let dl = px - sh;
                    let dr = (width - sh) - px;
                    let db = height - py;
                    if db <= dl.min(dr) {
                        Some((db, 0.0, -1.0, top_mask))
                    } else if dl <= dr {
                        Some((dl, 1.0, 0.0, top_mask))
                    } else {
                        Some((dr, -1.0, 0.0, top_mask))
                    }
                }
            }
        }
    }
}

/// Fast smooth bell curve approximating `exp(-x^2)` without transcendental calls.
#[inline(always)]
fn fast_gauss(x: f32) -> f32 {
    let x2 = x * x;
    if x2 >= 8.0 {
        0.0
    } else {
        1.0 / (1.0 + x2 + 0.5 * x2 * x2 + 0.16 * x2 * x2 * x2)
    }
}

/// Computes the directional specular rim lighting factor from the outward normal `(ox, oy)`
/// and logical distance `dist_pt` from the glass boundary using polynomial math (zero `powf`/`exp`).
/// Captures Apple Liquid Glass's signature razor-crisp opposing top-left & bottom-right catch-lights
/// backed by an ultra-thin outer dark glass edge for physical thickness and zero milky inner fog.
#[inline(always)]
pub(crate) fn directional_specular(ox: f32, oy: f32, dist_pt: f32) -> (f32, f32, f32) {
    let key = (ox * -0.58 + oy * -0.815).max(0.0);
    let bounce = (ox * 0.58 + oy * 0.815).max(0.0);
    let k2 = key * key;
    let b2 = bounce * bounce;
    let key_pow = 0.30 * key + 0.70 * k2; // crisp directional specular lobe
    let dir_spec = 0.065 + 0.80 * key_pow + 0.58 * b2;

    // Razor-crisp jewel-like specular edge line (~1.1 pt) inset slightly behind the outer dark contour.
    let edge_d = (dist_pt - 1.25) * (1.0 / 0.50);
    let crisp_rim = fast_gauss(edge_d) * dir_spec * 0.94;

    // Ultra-tight localized caustic glint (~3 pt) strictly behind the bright diagonal arcs (zero ambient fog).
    let glow_t = (1.0 - (dist_pt - 1.2).max(0.0) * (1.0 / 3.2)).clamp(0.0, 1.0);
    let bevel_glow = glow_t * glow_t * (0.052 * k2 + 0.034 * b2);

    // Outer dark glass thickness rim (0..0.8 pt) + subtle dark refractive trough (~5.2 pt).
    let outer_d = (dist_pt - 0.25) * (1.0 / 0.48);
    let outer_dark = fast_gauss(outer_d) * 0.44;
    let trough_d = (dist_pt - 5.2) * (1.0 / 2.1);
    let inner_trough = fast_gauss(trough_d) * 0.09 * (1.0 - 0.45 * key);
    let shade_dark = (outer_dark + inner_trough).min(0.50);

    (crisp_rim, bevel_glow, shade_dark)
}

/// Blends one premultiplied BGRA pixel on the Liquid Glass perimeter with optional refracted
/// RGB channels and directional specular lighting, strictly preserving `base`'s alpha and
/// premultiplied bounds (`R, G, B <= alpha`).
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn shade_rim_pixel(
    base: u32,
    refracted_rgb: Option<[f32; 3]>,
    dist_px: f32,
    nx: f32,
    ny: f32,
    scale: f32,
    reveal: f32,
    rim_mask: f32,
    overhead_sheen: f32,
) -> u32 {
    let alpha = base >> 24;
    let reveal = reveal.clamp(0.0, 1.0);
    if alpha == 0 || reveal <= 0.0 || scale <= 0.0 {
        return base;
    }
    let alpha_f = alpha as f32;
    let inv_scale = 1.0 / scale;
    let dist_pt = dist_px * inv_scale;
    let u = (1.0 - dist_pt * (1.0 / RIM as f32)).clamp(0.0, 1.0);
    let mask = rim_mask.clamp(0.0, 1.0) * reveal;

    let refract_mix = u * u * (3.0 - 2.0 * u) * 0.92 * mask;
    let (crisp_rim, bevel_glow, inner_shade) = directional_specular(-nx, -ny, dist_pt);

    let spec = ((crisp_rim + bevel_glow) * mask + overhead_sheen * reveal).clamp(0.0, 0.94);
    let shade = (1.0 - inner_shade * mask).clamp(0.50, 1.0);

    let mut r = ((base >> 16) & 255) as f32;
    let mut g = ((base >> 8) & 255) as f32;
    let mut b = (base & 255) as f32;
    if let Some(rr) = refracted_rgb {
        let premul = alpha_f * (1.0 / 255.0) * reveal;
        r += (rr[0] * premul - r) * refract_mix;
        g += (rr[1] * premul - g) * refract_mix;
        b += (rr[2] * premul - b) * refract_mix;
    }
    r *= shade;
    g *= shade;
    b *= shade;

    let ro = ((r + (alpha_f * 0.97 - r) * spec + 0.5).max(0.0) as u32).min(alpha);
    let go = ((g + (alpha_f * 0.99 - g) * spec + 0.5).max(0.0) as u32).min(alpha);
    let bo = ((b + (alpha_f - b) * spec + 0.5).max(0.0) as u32).min(alpha);
    (alpha << 24) | (ro << 16) | (go << 8) | bo
}

/// Applies the Liquid Glass surface sheen, convex edge lens refraction (with micro chromatic
/// dispersion), and directional specular rim in-place on `pixels` before page content and final
/// silhouette clipping. Allocates zero heap memory per frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_glass(
    pixels: &mut [u32],
    stride: usize,
    width: usize,
    height: usize,
    scale: f64,
    reveal: f64,
    shape: RimShape,
    backdrop: Option<GlassBackdrop<'_>>,
) {
    let reveal = (reveal as f32).clamp(0.0, 1.0);
    let scale = scale as f32;
    if reveal <= 0.0 || scale <= 0.0 || width == 0 || height == 0 || width > stride {
        return;
    }
    let band = RIM as f32 * scale;
    let inv_band = 1.0 / band;
    let w_f = width as f32;
    let h_f = height as f32;
    let half_h = (h_f * 0.5).max(1.0);
    let inv_half_h = 1.0 / half_h;
    let is_island = matches!(shape, RimShape::Island { .. });
    let (min_x, max_x, cx_f, inv_half_w) = match shape {
        RimShape::Island { x0, x1, .. } => {
            let cx = ((x0 + x1) * 0.5) as f32;
            let hw = ((x1 - x0) * 0.5).max(1.0) as f32;
            (
                (x0.floor().max(0.0) as usize).min(width),
                (x1.ceil().max(0.0) as usize).min(width),
                cx,
                1.0 / hw,
            )
        }
        RimShape::ClassicNotch { .. } => (0, width, w_f * 0.5, 1.0 / (w_f * 0.5).max(1.0)),
    };
    if min_x >= max_x {
        return;
    }
    let valid_bg = backdrop.filter(|b| {
        b.width > 0
            && b.height > 0
            && b.width
                .checked_mul(b.height)
                .is_some_and(|n| n <= b.raw.len())
    });
    let bg_ox = valid_bg.map_or(0.0f32, |b| (b.width.saturating_sub(width) / 2) as f32);
    let max_disp = MAX_REFRACTION_PT * scale;
    let max_pinch = DOME_PINCH_PT * scale;

    for (y, row) in pixels.chunks_exact_mut(stride).take(height).enumerate() {
        let py = y as f32 + 0.5;
        let overhead_sheen = if is_island {
            let t = (1.0 - py / (h_f * 0.28)).clamp(0.0, 1.0);
            t * t * 0.013
        } else {
            let t_top = (py / (18.0 * scale)).clamp(0.0, 1.0);
            let t_bot = (1.0 - py / (h_f * 0.36)).clamp(0.0, 1.0);
            t_top * t_bot * t_bot * 0.010
        };

        let in_top_band = is_island && py < band + 2.0;
        let in_bot_band = (h_f - py) < band + 2.0;
        let full_rim_row = in_top_band || in_bot_band;

        let (left_hi, right_lo) = if full_rim_row {
            (max_x, max_x)
        } else {
            let margin = match shape {
                RimShape::Island { top_r, bot_r, .. } => {
                    let tr = top_r as f32;
                    let br = bot_r as f32;
                    let corner_extra = if py < tr {
                        tr
                    } else if py > h_f - br {
                        br
                    } else {
                        0.0
                    };
                    (corner_extra + band + 2.0).ceil() as usize
                }
                RimShape::ClassicNotch { shoulder, bot_r } => {
                    let sh = shoulder as f32;
                    let br = bot_r as f32;
                    let r = if py > h_f - br - band { br } else { 0.0 };
                    (sh + r + band + 2.0).ceil() as usize
                }
            };
            let lh = (min_x + margin).min(max_x);
            let rl = max_x.saturating_sub(margin).max(lh);
            (lh, rl)
        };

        // Fast-path interior overhead dome sheen without per-pixel SDF evaluation.
        if !full_rim_row && overhead_sheen > 0.001 && left_hi < right_lo {
            let s = overhead_sheen * reveal;
            for px_out in &mut row[left_hi..right_lo] {
                let base = *px_out;
                let alpha = base >> 24;
                if alpha > 0 {
                    let af = alpha as f32;
                    let r = ((base >> 16) & 255) as f32;
                    let g = ((base >> 8) & 255) as f32;
                    let b = (base & 255) as f32;
                    let rr = ((r + (af * 0.97 - r) * s + 0.5) as u32).min(alpha);
                    let gg = ((g + (af * 0.99 - g) * s + 0.5) as u32).min(alpha);
                    let bb = ((b + (af - b) * s + 0.5) as u32).min(alpha);
                    *px_out = (alpha << 24) | (rr << 16) | (gg << 8) | bb;
                }
            }
        }

        let cy_rel = (py - half_h) * inv_half_h;
        let by = y as f32;

        for x in (min_x..left_hi).chain(right_lo..max_x) {
            let px = x as f32 + 0.5;
            let Some((dist, nx, ny, rim_mask)) = shape_sdf(shape, w_f, h_f, px, py) else {
                continue;
            };
            if dist >= band {
                if overhead_sheen > 0.001 {
                    let base = row[x];
                    let alpha = base >> 24;
                    if alpha > 0 {
                        let s = overhead_sheen * reveal;
                        let af = alpha as f32;
                        let r = ((base >> 16) & 255) as f32;
                        let g = ((base >> 8) & 255) as f32;
                        let b = (base & 255) as f32;
                        let rr = ((r + (af * 0.97 - r) * s + 0.5) as u32).min(alpha);
                        let gg = ((g + (af * 0.99 - g) * s + 0.5) as u32).min(alpha);
                        let bb = ((b + (af - b) * s + 0.5) as u32).min(alpha);
                        row[x] = (alpha << 24) | (rr << 16) | (gg << 8) | bb;
                    }
                }
                continue;
            }

            let refracted = valid_bg.map(|bg| {
                let u = (1.0 - dist * inv_band).clamp(0.0, 1.0);
                let lens = u * u * (0.22 + 0.78 * u) * rim_mask;
                let disp = max_disp * lens;
                let cx_rel = (px - cx_f) * inv_half_w;
                let pinch_x = -cx_rel * (1.0 - nx.abs()) * max_pinch * lens;
                let pinch_y = -cy_rel * (1.0 - ny.abs()) * max_pinch * lens;
                let dx_base = nx * disp + pinch_x;
                let dy_base = ny * disp + pinch_y;
                let bx = bg_ox + x as f32;
                let r_scale = 1.0 + DISPERSION_FRAC;
                let b_scale = 1.0 - DISPERSION_FRAC;
                let r = sample_bilinear_ch_unchecked(
                    bg.raw,
                    bg.width,
                    bg.height,
                    bx + dx_base * r_scale,
                    by + dy_base * r_scale,
                    16,
                );
                let g = sample_bilinear_ch_unchecked(
                    bg.raw,
                    bg.width,
                    bg.height,
                    bx + dx_base,
                    by + dy_base,
                    8,
                );
                let b = sample_bilinear_ch_unchecked(
                    bg.raw,
                    bg.width,
                    bg.height,
                    bx + dx_base * b_scale,
                    by + dy_base * b_scale,
                    0,
                );
                [r, g, b]
            });

            row[x] = shade_rim_pixel(
                row[x],
                refracted,
                dist,
                nx,
                ny,
                scale,
                reveal,
                rim_mask,
                overhead_sheen,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liquid_glass_sampling_clamps() {
        let src = [0xff10_2030, 0xff40_5060, 0xff70_8090, 0xffa0_b0c0];
        assert_eq!(
            sample_bilinear_ch(&src, 2, 2, -50.0, -50.0, 16),
            Some(0x10 as f32)
        );
        assert_eq!(
            sample_bilinear_ch(&src, 2, 2, 500.0, 500.0, 0),
            Some(0xc0 as f32)
        );
        assert_eq!(sample_bilinear_ch(&src, 0, 2, 0.0, 0.0, 8), None);
        assert_eq!(sample_bilinear_ch(&src[..3], 2, 2, 0.0, 0.0, 8), None);
    }

    #[test]
    fn liquid_glass_preserves_premultiplied_alpha() {
        let base = (0x80u32 << 24) | (0x40 << 16) | (0x30 << 8) | 0x20;
        for (nx, ny) in [(0.7, 0.7), (-0.7, -0.7), (1.0, 0.0), (0.0, -1.0)] {
            let rim = shade_rim_pixel(base, None, 1.0, nx, ny, 1.0, 1.0, 1.0, 0.03);
            let a = rim >> 24;
            assert_eq!(a, 0x80);
            assert!(((rim >> 16) & 255) <= a);
            assert!(((rim >> 8) & 255) <= a);
            assert!((rim & 255) <= a);
            assert!(rim != base);
        }
        assert_eq!(
            shade_rim_pixel(
                0,
                Some([255.0, 255.0, 255.0]),
                0.5,
                1.0,
                0.0,
                1.0,
                1.0,
                1.0,
                0.03
            ),
            0
        );
    }

    #[test]
    fn liquid_glass_skips_collapsed_and_keeps_interior_unchanged_without_sheen() {
        let base = 0xff14_1519;
        let shape = RimShape::Island {
            x0: 0.0,
            x1: 80.0,
            top_r: 18.0,
            bot_r: 18.0,
        };
        let mut collapsed = vec![base; 80 * 80];
        apply_glass(&mut collapsed, 80, 80, 80, 1.0, 0.0, shape, None);
        assert!(collapsed.iter().all(|&p| p == base));

        let mut expanded = vec![base; 80 * 80];
        apply_glass(&mut expanded, 80, 80, 80, 1.0, 1.0, shape, None);
        // Bottom-center interior is far from rim and below overhead dome sheen.
        assert_eq!(expanded[60 * 80 + 40], base);
        // Top-left corner gets bright directional specular highlight.
        let top_left = expanded[6 * 80 + 6];
        let top_right = expanded[6 * 80 + 73];
        assert!((top_left & 255) > (base & 255));
        assert!(
            (top_left & 255) > (top_right & 255),
            "top-left specular catch should be brighter than quiet top-right corner"
        );
    }

    #[test]
    fn classic_notch_does_not_light_top_bezel_edge() {
        let base = 0xff14_1519;
        let shape = RimShape::ClassicNotch {
            shoulder: 6.0,
            bot_r: 22.0,
        };
        let mut pixels = vec![base; 120 * 80];
        apply_glass(&mut pixels, 120, 120, 80, 1.0, 1.0, shape, None);
        // Row y = 0 center (attached to top monitor bezel) must stay untouched.
        assert_eq!(pixels[60], base);
        // Bottom edge center (exposed glass rim, at the crisp specular peak ~1.25 pt inward) must receive highlight.
        assert!((pixels[78 * 120 + 60] & 255) > (base & 255));
        // Left vertical side (exposed glass rim, ~1.25 pt inside shoulder=6) must receive highlight.
        assert!((pixels[40 * 120 + 7] & 255) > (base & 255));
    }

    #[test]
    fn tone_map_keeps_white_windows_legible_and_dark_windows_clear() {
        let dark_out = tone_map_body([48.0, 50.0, 56.0], 70);
        assert!(dark_out[0] > 30.0 && dark_out[0] < 65.0);
        let white_out = tone_map_body([255.0, 255.0, 255.0], 70);
        assert!(white_out[0] < 130.0 && white_out[0] > 75.0);
    }

    #[test]
    fn prepare_rim_backdrop_preserves_dimensions_and_bounds() {
        let src = vec![0xff80_4020u32; 16 * 12];
        let mut tmp = Vec::new();
        let mut out = Vec::new();
        prepare_rim_backdrop_into(&src, 16, 12, 70, &mut tmp, &mut out);
        assert_eq!(out.len(), 16 * 12);
        assert!(out.iter().all(|&p| (p >> 24) == 0xff));
        // Uniform colored input produces uniform vibrant glass output.
        assert!(out.iter().all(|&p| p == out[0]));
    }
}
