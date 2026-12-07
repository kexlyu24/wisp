//! Native CPU Liquid Glass material pass for Wisp.
//!
//! Kept Win32-free so optical math, SDF geometry, bounds clamping, and premultiplied-alpha
//! invariants can be unit-tested on any host.

/// Logical width of the curved convex glass bevel around exposed edges.
/// Wide enough (~24 pt) that optical Snell refraction stays monotonic without fold-over smearing.
pub(crate) const RIM: f64 = 24.;

/// Peak inward optical refraction displacement at the outer lip (logical pixels).
/// Kept below half of `RIM` so `dist + disp(dist)` compresses smoothly without folding backwards.
const MAX_REFRACTION_PT: f32 = 10.5;

/// Tangential radial dome curvature along straight bevel edges (logical pixels),
/// smoothly curving horizontal/vertical lines inward as they cross the glass lip.
const DOME_PINCH_PT: f32 = 6.5;

/// Chromatic dispersion spread (+/- fraction of displacement for R and B channels).
const DISPERSION_FRAC: f32 = 0.16;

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
    /// Detached circular Floating Island side bubble (`cx, cy, r` in physical pixels).
    Circle { cx: f64, cy: f64, r: f64 },
}

/// Pre-softened, rim-tone-mapped full-resolution desktop capture slice used for crisp
/// convex-bevel refraction on the UI thread.
#[derive(Clone, Copy)]
pub(crate) struct GlassBackdrop<'a> {
    pub width: usize,
    pub height: usize,
    pub raw: &'a [u32],
}

/// Half-resolution box-blur radius for Liquid Glass's crystal-clear interior body.
/// Much clearer than Frost/Slate so shapes & colors remain alive through the glass
/// while still scaling smoothly with the user's Blur slider (1..=30 px).
pub(crate) fn liquid_glass_half_blur_radius(blur: u32) -> usize {
    if blur == 0 {
        0
    } else if blur <= 6 {
        1
    } else {
        ((blur as f32 / 7.5).round() as usize).clamp(1, 5)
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
    // 70% -> ~0.24, 80% -> ~0.38, 90% -> ~0.58
    0.13 + 0.70 * t * t
}

/// Unified Apple dark Liquid Glass vibrancy and luminance-adaptive scrim (`0.0..=255.0`).
/// Shared between the crystal interior and the curved refracting bevel (with only a tiny
/// optical edge boost `rim_boost`) so there is never a harsh brightness seam over white windows,
/// while keeping white, secondary, and tertiary labels legible even over pure `#FFFFFF`.
#[inline(always)]
fn tone_map_glass(rgb: [f32; 3], opacity: u32, rim_boost: f32) -> [f32; 3] {
    if opacity >= 100 {
        return [16.0, 18.0, 23.0];
    }
    let r0 = rgb[0].clamp(0.0, 255.0);
    let g0 = rgb[1].clamp(0.0, 255.0);
    let b0 = rgb[2].clamp(0.0, 255.0);
    let luma = 0.2126 * r0 + 0.7152 * g0 + 0.0722 * b0;
    let sat = 1.38 + 0.06 * rim_boost;
    let vr = (luma + (r0 - luma) * sat).clamp(0.0, 255.0);
    let vg = (luma + (g0 - luma) * sat).clamp(0.0, 255.0);
    let vb = (luma + (b0 - luma) * sat).clamp(0.0, 255.0);

    let base_tint = liquid_glass_base_tint(opacity) * (1.0 - 0.08 * rim_boost);
    let luma_n = luma * (1.0 / 255.0);
    // Smooth luminance-adaptive absorption: dark browser chrome stays gleaming crystal-clear,
    // while bright white windows damp down to ~#565a62 so tertiary timestamps remain readable.
    let bright_damp = (0.48 - 0.04 * rim_boost) * luma_n * luma_n;
    let tint_a = (base_tint + bright_damp).clamp(0.0, 0.86);
    let keep = 1.0 - tint_a;
    let inv_l = 1.0 - luma_n;
    let dark_lift = inv_l * inv_l * (1.0 - base_tint) * (3.5 + 2.5 * rim_boost);
    [
        (vr * keep + 14.0 * tint_a + dark_lift).clamp(0.0, 255.0),
        (vg * keep + 16.0 * tint_a + dark_lift * 1.05).clamp(0.0, 255.0),
        (vb * keep + 21.0 * tint_a + dark_lift * 1.15).clamp(0.0, 255.0),
    ]
}

/// Interior crystal-body tone map used by `frost_liquid_glass_into`.
pub(crate) fn tone_map_body(rgb: [f32; 3], opacity: u32) -> [f32; 3] {
    tone_map_glass(rgb, opacity, 0.0)
}

/// Fast 2-pass separable 3-tap soft filter (`[1, 2, 1] / 4`) + unified Liquid Glass rim tone map
/// run on the background worker thread. Produces a silky ~1.8 px optical buffer that transitions
/// seamlessly into the crystal interior without harsh sharp-vs-blurry bands or per-frame heap allocs.
pub(crate) fn prepare_rim_backdrop_into(
    src: &[u32],
    w: usize,
    h: usize,
    opacity: u32,
    tmp: &mut Vec<u32>,
    out: &mut Vec<u32>,
) {
    let n = w.saturating_mul(h);
    let map_px = |r: u32, g: u32, b: u32| -> u32 {
        let [mr, mg, mb] = tone_map_glass([r as f32, g as f32, b as f32], opacity, 1.0);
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

    let pass_h = |input: &[u32], dst_all: &mut [u32]| {
        for y in 0..h {
            let row = &input[y * w..y * w + w];
            let dst = &mut dst_all[y * w..y * w + w];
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
    };
    let pass_v = |input: &[u32], dst_all: &mut [u32]| {
        dst_all[..w].copy_from_slice(&input[..w]);
        dst_all[(h - 1) * w..h * w].copy_from_slice(&input[(h - 1) * w..h * w]);
        for y in 1..h - 1 {
            let prev = &input[(y - 1) * w..y * w];
            let curr = &input[y * w..(y + 1) * w];
            let next = &input[(y + 1) * w..(y + 2) * w];
            let dst = &mut dst_all[y * w..(y + 1) * w];
            for x in 0..w {
                let a = prev[x];
                let b = curr[x];
                let c = next[x];
                let r = (((a >> 16) & 255) + (((b >> 16) & 255) << 1) + ((c >> 16) & 255) + 2) >> 2;
                let g = (((a >> 8) & 255) + (((b >> 8) & 255) << 1) + ((c >> 8) & 255) + 2) >> 2;
                let bl = ((a & 255) + ((b & 255) << 1) + (c & 255) + 2) >> 2;
                dst[x] = 0xff00_0000 | (r << 16) | (g << 8) | bl;
            }
        }
    };

    // Pass 1: src -> tmp -> out
    pass_h(src, tmp);
    pass_v(tmp, out);
    // Pass 2: out -> tmp -> out (with unified rim tone-map on final vertical write)
    pass_h(out, tmp);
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
            let fade_h = (sh * 1.5).min(height * 0.28).max(1.0);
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
        RimShape::Circle { cx, cy, r } => {
            let r = r as f32;
            if r <= 0.0 {
                return None;
            }
            let dx = px - cx as f32;
            let dy = py - cy as f32;
            let len2 = dx * dx + dy * dy;
            if len2 > r * r {
                return None;
            }
            let len = len2.sqrt();
            let dist = (r - len).max(0.0);
            let (nx, ny) = if len > 1e-5 {
                let inv = 1.0 / len;
                (-dx * inv, -dy * inv)
            } else {
                (0.0, 0.0)
            };
            Some((dist, nx, ny, 1.0))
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
/// with a refined outer glass edge and zero milky inner fog.
#[inline(always)]
pub(crate) fn directional_specular(ox: f32, oy: f32, dist_pt: f32) -> (f32, f32, f32) {
    let key = (ox * -0.58 + oy * -0.815).max(0.0);
    let bounce = (ox * 0.58 + oy * 0.815).max(0.0);
    let k2 = key * key;
    let b2 = bounce * bounce;
    let key_pow = 0.28 * key + 0.72 * k2;
    let dir_spec = 0.11 + 0.82 * key_pow + 0.60 * b2;

    // Razor-crisp jewel-like specular edge line (~1.1 pt) right inside the subtle outer contour.
    let edge_d = (dist_pt - 0.95) * (1.0 / 0.52);
    let crisp_rim = fast_gauss(edge_d) * dir_spec * 0.92;

    // Tight localized caustic glint (~3.2 pt) strictly behind the bright diagonal arcs (zero ambient fog).
    let glow_t = (1.0 - (dist_pt - 0.95).max(0.0) * (1.0 / 3.2)).clamp(0.0, 1.0);
    let bevel_glow = glow_t * glow_t * (0.065 * k2 + 0.042 * b2);

    // Subtle outer dark glass separation (0..0.55 pt) + gentle inner optical depth trough (~5.5 pt).
    let outer_d = (dist_pt - 0.18) * (1.0 / 0.36);
    let outer_dark = fast_gauss(outer_d) * 0.22;
    let trough_d = (dist_pt - 5.5) * (1.0 / 2.4);
    let inner_trough = fast_gauss(trough_d) * 0.065 * (1.0 - 0.45 * key);
    let shade_dark = (outer_dark + inner_trough).min(0.32);

    (crisp_rim, bevel_glow, shade_dark)
}

/// Blends one premultiplied BGRA pixel on the Liquid Glass perimeter with optional refracted
/// RGB channels and directional specular lighting, strictly preserving `base`'s alpha and
/// premultiplied bounds (`R, G, B <= alpha`).
#[cfg(test)]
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
    shade_rim_pixel_with_rim(
        base,
        refracted_rgb,
        dist_px,
        nx,
        ny,
        scale,
        RIM as f32,
        reveal,
        rim_mask,
        overhead_sheen,
    )
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn shade_rim_pixel_with_rim(
    base: u32,
    refracted_rgb: Option<[f32; 3]>,
    dist_px: f32,
    nx: f32,
    ny: f32,
    scale: f32,
    eff_rim_pt: f32,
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
    let u = (1.0 - dist_pt / eff_rim_pt.max(1.0)).clamp(0.0, 1.0);
    let mask = rim_mask.clamp(0.0, 1.0) * reveal;

    // Smooth seamless blend from crystal interior into the refracted curved glass bevel.
    let refract_mix = u * u * (3.0 - 2.0 * u) * 0.94 * mask;
    let (crisp_rim, bevel_glow, inner_shade) = directional_specular(-nx, -ny, dist_pt);

    let spec = ((crisp_rim + bevel_glow) * mask + overhead_sheen * reveal).clamp(0.0, 0.94);
    let shade = (1.0 - inner_shade * mask).clamp(0.65, 1.0);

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

/// Applies the Liquid Glass surface sheen, non-folding convex edge lens refraction (with subtle
/// chromatic dispersion), and directional specular rim in-place on `pixels` before page content
/// and final silhouette clipping. Allocates zero heap memory per frame.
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
    let w_f = width as f32;
    let h_f = height as f32;
    let (min_x, max_x, min_y, max_y, cx_f, cy_f, inv_half_w, inv_half_h, min_dim_pt) = match shape {
        RimShape::Island { x0, x1, .. } => {
            let cx = ((x0 + x1) * 0.5) as f32;
            let hw = ((x1 - x0) * 0.5).max(1.0) as f32;
            let hh = (h_f * 0.5).max(1.0);
            let md = ((x1 - x0) as f32 / scale).min(h_f / scale);
            (
                (x0.floor().max(0.0) as usize).min(width),
                (x1.ceil().max(0.0) as usize).min(width),
                0usize,
                height,
                cx,
                hh,
                1.0 / hw,
                1.0 / hh,
                md,
            )
        }
        RimShape::ClassicNotch { .. } => {
            let hw = (w_f * 0.5).max(1.0);
            let hh = (h_f * 0.5).max(1.0);
            let md = (w_f / scale).min(h_f / scale);
            (0, width, 0usize, height, hw, hh, 1.0 / hw, 1.0 / hh, md)
        }
        RimShape::Circle { cx, cy, r } => {
            let rf = (r as f32).max(0.0);
            if rf <= 0.5 {
                return;
            }
            let cxf = cx as f32;
            let cyf = cy as f32;
            (
                ((cxf - rf).floor().max(0.0) as usize).min(width),
                ((cxf + rf).ceil().max(0.0) as usize).min(width),
                ((cyf - rf).floor().max(0.0) as usize).min(height),
                ((cyf + rf).ceil().max(0.0) as usize).min(height),
                cxf,
                cyf,
                1.0 / rf.max(1.0),
                1.0 / rf.max(1.0),
                (2.0 * rf) / scale,
            )
        }
    };
    if min_x >= max_x || min_y >= max_y {
        return;
    }
    let eff_rim_pt = (RIM as f32).min(min_dim_pt * 0.44).max(4.0);
    let rim_ratio = eff_rim_pt / RIM as f32;
    let band = eff_rim_pt * scale;
    let inv_band = 1.0 / band;
    let is_island = matches!(shape, RimShape::Island { .. });
    let is_circle = matches!(shape, RimShape::Circle { .. });

    let valid_bg = backdrop.filter(|b| {
        b.width > 0
            && b.height > 0
            && b.width
                .checked_mul(b.height)
                .is_some_and(|n| n <= b.raw.len())
    });
    let bg_ox = valid_bg.map_or(0.0f32, |b| (b.width.saturating_sub(width) / 2) as f32);
    let max_disp = MAX_REFRACTION_PT * scale * rim_ratio;
    let max_pinch = DOME_PINCH_PT * scale * rim_ratio;

    for (y, row) in pixels
        .chunks_exact_mut(stride)
        .take(max_y)
        .enumerate()
        .skip(min_y)
    {
        let py = y as f32 + 0.5;
        let overhead_sheen = if is_circle {
            let top_y = (cy_f - 1.0 / inv_half_h).max(0.0);
            let span = (2.0 / inv_half_h).max(1.0);
            let t = (1.0 - (py - top_y) / (span * 0.42)).clamp(0.0, 1.0);
            t * t * 0.025
        } else if is_island {
            let t = (1.0 - py / (h_f * 0.34)).clamp(0.0, 1.0);
            t * t * 0.022
        } else {
            let t_top = (py / (12.0 * scale)).clamp(0.0, 1.0);
            let t_bot = (1.0 - py / (h_f * 0.38)).clamp(0.0, 1.0);
            t_top * t_bot * t_bot * 0.015
        };

        let in_top_band = is_island && py < band + 2.0;
        let in_bot_band = (h_f - py) < band + 2.0;
        let full_rim_row = is_circle || in_top_band || in_bot_band;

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
                RimShape::Circle { .. } => max_x,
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

        let cy_rel = (py - cy_f) * inv_half_h;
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
                let u2 = u * u;
                // Smooth monotonic Snell curve (~u^2.6) that compresses gently without folding over.
                let lens = u2 * (0.40 + 0.60 * u) * rim_mask;
                let disp = max_disp * lens;
                let cx_rel = (px - cx_f) * inv_half_w;
                let pinch = u2 * (0.70 + 0.30 * u) * rim_mask;
                let pinch_x = -cx_rel * (1.0 - nx.abs()) * max_pinch * pinch;
                let pinch_y = -cy_rel * (1.0 - ny.abs()) * max_pinch * pinch;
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

            row[x] = shade_rim_pixel_with_rim(
                row[x],
                refracted,
                dist,
                nx,
                ny,
                scale,
                eff_rim_pt,
                reveal,
                rim_mask,
                overhead_sheen,
            );
        }
    }
}

/// Renders a single iOS 26-style Liquid Glass pill card directly onto `pixels` with analytical
/// rounded-rect SDF anti-aliasing, subtle outer elevation shadow, convex perimeter bevel
/// refraction, luminance-adaptive crystal surface lift, and opposing top-left / bottom-right
/// specular catch-lights. Allocates zero heap memory per frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_glass_card(
    pixels: &mut [u32],
    stride: usize,
    buf_w: usize,
    buf_h: usize,
    x0: f64,
    y0: f64,
    w: f64,
    h: f64,
    radius: f64,
    clip_top: f64,
    clip_bot: f64,
    scale: f64,
    opacity: f64,
    hover_t: f64,
    press_t: f64,
    backdrop: Option<GlassBackdrop<'_>>,
) {
    let opacity = (opacity as f32).clamp(0.0, 1.0);
    let scale = scale as f32;
    if opacity <= 0.001
        || scale <= 0.0
        || buf_w == 0
        || buf_h == 0
        || buf_w > stride
        || w <= 1.0
        || h <= 1.0
    {
        return;
    }
    let max_buf_h = (pixels.len() / stride).min(buf_h);
    if max_buf_h == 0 {
        return;
    }
    let hover = (hover_t as f32).clamp(0.0, 1.0);
    let press = (press_t as f32).clamp(0.0, 1.0);

    let shadow_span = 2.6 * scale;
    let shadow_pad = shadow_span + 1.0;
    let min_x = (x0 - shadow_pad as f64).floor().max(0.0) as usize;
    let max_x = (x0 + w + shadow_pad as f64).ceil().max(0.0) as usize;
    let min_y = (y0 - shadow_pad as f64).max(clip_top).floor().max(0.0) as usize;
    let max_y = (y0 + h + shadow_pad as f64 + 1.0)
        .min(clip_bot)
        .ceil()
        .max(0.0) as usize;
    let min_x = min_x.min(buf_w);
    let max_x = max_x.min(buf_w);
    let min_y = min_y.min(max_buf_h);
    let max_y = max_y.min(max_buf_h);
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let x0_f = x0 as f32;
    let y0_f = y0 as f32;
    let w_f = w as f32;
    let h_f = h as f32;
    let hx = w_f * 0.5;
    let hy = h_f * 0.5;
    let cx = x0_f + hx;
    let cy = y0_f + hy;
    let r = (radius as f32).min(hx).min(hy).max(0.0);
    let ix = hx - r;
    let iy = hy - r;
    let inv_scale = 1.0 / scale;
    let inv_hx = 1.0 / hx.max(1.0);
    let inv_hy = 1.0 / hy.max(1.0);
    let inv_h = 1.0 / h_f.max(1.0);
    let inv_shadow = 1.0 / shadow_span.max(1.0);

    let card_rim_pt = 9.5f32.min((h_f * inv_scale) * 0.34).max(4.0);
    let inv_card_rim_pt = 1.0 / card_rim_pt;
    let max_disp = 3.8 * scale * (card_rim_pt / 9.5);
    let max_pinch = 2.0 * scale * (card_rim_pt / 9.5);

    let valid_bg = backdrop.filter(|b| {
        b.width > 0
            && b.height > 0
            && b.width
                .checked_mul(b.height)
                .is_some_and(|n| n <= b.raw.len())
    });
    let bg_ox = valid_bg.map_or(0.0f32, |b| (b.width.saturating_sub(buf_w) / 2) as f32);

    for (y, row) in pixels
        .chunks_exact_mut(stride)
        .take(max_y)
        .enumerate()
        .skip(min_y)
    {
        let py = y as f32 + 0.5;
        let sy = py - cy;
        let ay = sy.abs();
        let qy = ay - iy;
        let y_frac = ((py - y0_f) * inv_h).clamp(0.0, 1.0);
        let top_t = (1.0 - y_frac / 0.50).clamp(0.0, 1.0);
        let dome_sheen = top_t * top_t * 0.052;
        let bot_t = ((y_frac - 0.74) / 0.26).clamp(0.0, 1.0);
        let bot_glow = bot_t * bot_t * 0.016;
        let cy_rel = sy * inv_hy;
        let shadow_bias = 0.07 + 0.09 * cy_rel.clamp(0.0, 1.0);
        let by = y as f32;

        for x in min_x..max_x {
            let base = row[x];
            let alpha = base >> 24;
            if alpha == 0 {
                continue;
            }
            let px = x as f32 + 0.5;
            let sx = px - cx;
            let ax = sx.abs();
            let qx = ax - ix;

            let in_corner = qx > 0.0 && qy > 0.0;
            let corner_len = if in_corner {
                (qx * qx + qy * qy).sqrt()
            } else {
                0.0
            };
            let sdf = if in_corner {
                corner_len - r
            } else {
                qx.max(qy) - r
            };

            if sdf >= 0.5 {
                let d_out = sdf - 0.5;
                if d_out < shadow_span {
                    let st = 1.0 - d_out * inv_shadow;
                    let dark = 1.0 - st * st * shadow_bias * opacity;
                    let ro = ((((base >> 16) & 255) as f32 * dark + 0.5) as u32).min(alpha);
                    let go = ((((base >> 8) & 255) as f32 * dark + 0.5) as u32).min(alpha);
                    let bo = (((base & 255) as f32 * dark + 0.5) as u32).min(alpha);
                    row[x] = (alpha << 24) | (ro << 16) | (go << 8) | bo;
                }
                continue;
            }

            let cov = (0.5 - sdf).clamp(0.0, 1.0) * opacity;
            let dist_px = (-sdf).max(0.0);
            let dist_pt = dist_px * inv_scale;

            let (nx, ny) = if in_corner {
                if corner_len > 1e-5 {
                    let inv = 1.0 / corner_len;
                    (
                        if sx < 0.0 { qx * inv } else { -qx * inv },
                        if sy < 0.0 { qy * inv } else { -qy * inv },
                    )
                } else {
                    (0.0, 0.0)
                }
            } else if qx > qy {
                (if sx < 0.0 { 1.0 } else { -1.0 }, 0.0)
            } else {
                (0.0, if sy < 0.0 { 1.0 } else { -1.0 })
            };

            let alpha_f = alpha as f32;
            let base_r_pm = ((base >> 16) & 255) as f32;
            let base_g_pm = ((base >> 8) & 255) as f32;
            let base_b_pm = (base & 255) as f32;
            let (base_r, base_g, base_b) = if alpha == 255 {
                (base_r_pm, base_g_pm, base_b_pm)
            } else {
                let inv_a = 255.0 / alpha_f;
                (
                    (base_r_pm * inv_a).min(255.0),
                    (base_g_pm * inv_a).min(255.0),
                    (base_b_pm * inv_a).min(255.0),
                )
            };

            let mut cr = base_r;
            let mut cg = base_g;
            let mut cb = base_b;
            let cx_rel = sx * inv_hx;

            if dist_pt < card_rim_pt {
                if let Some(bg) = valid_bg {
                    let u = (1.0 - dist_pt * inv_card_rim_pt).clamp(0.0, 1.0);
                    let u2 = u * u;
                    let lens = u2 * (0.35 + 0.65 * u);
                    let disp = max_disp * lens;
                    let pinch = u2 * (0.65 + 0.35 * u);
                    let pinch_x = -cx_rel * (1.0 - nx.abs()) * max_pinch * pinch;
                    let pinch_y = -cy_rel * (1.0 - ny.abs()) * max_pinch * pinch;
                    let dx_base = nx * disp + pinch_x;
                    let dy_base = ny * disp + pinch_y;
                    let bx = bg_ox + x as f32;
                    let rr = sample_bilinear_ch_unchecked(
                        bg.raw,
                        bg.width,
                        bg.height,
                        bx + dx_base * 1.12,
                        by + dy_base * 1.12,
                        16,
                    );
                    let rg = sample_bilinear_ch_unchecked(
                        bg.raw,
                        bg.width,
                        bg.height,
                        bx + dx_base,
                        by + dy_base,
                        8,
                    );
                    let rb = sample_bilinear_ch_unchecked(
                        bg.raw,
                        bg.width,
                        bg.height,
                        bx + dx_base * 0.88,
                        by + dy_base * 0.88,
                        0,
                    );
                    let refract_mix = u * u * (3.0 - 2.0 * u) * 0.44;
                    cr += (rr - cr) * refract_mix;
                    cg += (rg - cg) * refract_mix;
                    cb += (rb - cb) * refract_mix;
                }
            }

            // Luminance-adaptive luminous crystal fill so cards lift cleanly over dark backdrops
            // while keeping labels crisp over bright desktop windows.
            let luma_n = (0.2126 * cr + 0.7152 * cg + 0.0722 * cb) * (1.0 / 255.0);
            let luma_damp = (1.0 - 0.44 * luma_n).clamp(0.54, 1.0);
            let body_lift =
                ((0.082 + dome_sheen + bot_glow) * luma_damp + 0.055 * hover + 0.065 * press)
                    .clamp(0.0, 0.34);
            cr += (246.0 - cr) * body_lift;
            cg += (250.0 - cg) * body_lift;
            cb += (255.0 - cb) * body_lift;

            // Refined iOS 26 directional specular hairline: delicate continuous crystal contour
            // along straight spans, concentrating jewel-like glints on opposing top-left &
            // bottom-right curved arcs so stacked cards stay airy and never compete with the panel.
            let mut spec = 0.0f32;
            if dist_pt < 5.5 {
                let ox = -nx;
                let oy = -ny;
                let key = (ox * -0.70 + oy * -0.714).max(0.0);
                let bounce = (ox * 0.70 + oy * 0.714).max(0.0);
                let k2 = key * key;
                let b2 = bounce * bounce;
                let end_focus = 0.58 + 0.42 * (cx_rel * cx_rel).min(1.0);
                let dir_spec = 0.14 + (0.78 * k2 + 0.56 * b2) * end_focus;

                let edge_d = (dist_pt - 0.72) * (1.0 / 0.44);
                let crisp_rim = fast_gauss(edge_d) * dir_spec * (0.66 + 0.16 * hover);

                let glow_t = (1.0 - (dist_pt - 0.72).max(0.0) * (1.0 / 2.8)).clamp(0.0, 1.0);
                let caustic =
                    glow_t * glow_t * (0.095 * k2 + 0.065 * b2) * end_focus * (1.0 + 0.22 * hover);

                let outer_d = (dist_pt - 0.12) * (1.0 / 0.26);
                let outer_dark = fast_gauss(outer_d) * 0.09;
                let shade = 1.0 - outer_dark;
                cr *= shade;
                cg *= shade;
                cb *= shade;

                spec = (crisp_rim + caustic).clamp(0.0, 0.88);
                cr += (247.0 - cr) * spec;
                cg += (252.0 - cg) * spec;
                cb += (255.0 - cb) * spec;
            }

            if alpha == 255 {
                let ro = ((base_r_pm + (cr - base_r_pm) * cov + 0.5).clamp(0.0, 255.0)) as u32;
                let go = ((base_g_pm + (cg - base_g_pm) * cov + 0.5).clamp(0.0, 255.0)) as u32;
                let bo = ((base_b_pm + (cb - base_b_pm) * cov + 0.5).clamp(0.0, 255.0)) as u32;
                row[x] = 0xff00_0000 | (ro << 16) | (go << 8) | bo;
            } else {
                let target_a = (alpha_f + (255.0 - alpha_f) * (0.14 + 0.08 * hover + spec * 0.60))
                    .clamp(alpha_f, 255.0);
                let out_a_f = alpha_f + (target_a - alpha_f) * cov;
                let out_a = (out_a_f + 0.5).clamp(0.0, 255.0) as u32;
                let out_scale = out_a_f * (1.0 / 255.0);
                let target_r = cr * out_scale;
                let target_g = cg * out_scale;
                let target_b = cb * out_scale;
                let ro =
                    ((base_r_pm + (target_r - base_r_pm) * cov + 0.5).max(0.0) as u32).min(out_a);
                let go =
                    ((base_g_pm + (target_g - base_g_pm) * cov + 0.5).max(0.0) as u32).min(out_a);
                let bo =
                    ((base_b_pm + (target_b - base_b_pm) * cov + 0.5).max(0.0) as u32).min(out_a);
                row[x] = (out_a << 24) | (ro << 16) | (go << 8) | bo;
            }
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
            let rim = shade_rim_pixel(base, None, 1.0, nx, ny, 1.0, 1.0, 1.0, 0.02);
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
                0.02
            ),
            0
        );
    }

    #[test]
    fn liquid_glass_skips_collapsed_and_keeps_interior_unchanged_without_sheen() {
        let base = 0xff14_1519;
        let shape = RimShape::Island {
            x0: 0.0,
            x1: 120.0,
            top_r: 18.0,
            bot_r: 18.0,
        };
        let mut collapsed = vec![base; 120 * 100];
        apply_glass(&mut collapsed, 120, 120, 100, 1.0, 0.0, shape, None);
        assert!(collapsed.iter().all(|&p| p == base));

        let mut expanded = vec![base; 120 * 100];
        apply_glass(&mut expanded, 120, 120, 100, 1.0, 1.0, shape, None);
        // Deep center-bottom interior is past RIM (24 pt) and below overhead dome sheen.
        assert_eq!(expanded[65 * 120 + 60], base);
        // Top-left corner gets bright directional specular highlight.
        let top_left = expanded[6 * 120 + 6];
        let top_right = expanded[6 * 120 + 113];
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
        // Bottom edge center (exposed glass rim) must receive highlight.
        assert!((pixels[78 * 120 + 60] & 255) > (base & 255));
        // Left vertical side (exposed glass rim) must receive highlight.
        assert!((pixels[40 * 120 + 7] & 255) > (base & 255));
    }

    #[test]
    fn tone_map_keeps_white_windows_legible_and_seam_free() {
        let dark_out = tone_map_body([48.0, 50.0, 56.0], 70);
        assert!(dark_out[0] > 32.0 && dark_out[0] < 62.0);
        let white_body = tone_map_body([255.0, 255.0, 255.0], 70);
        let white_rim = tone_map_glass([255.0, 255.0, 255.0], 70, 1.0);
        // Pure white behind panel damps below 100 so tertiary timestamps stay readable,
        // and rim stays visually seamless with the body (no bright picture-frame jump).
        assert!(white_body[0] < 100.0 && white_body[0] > 60.0);
        assert!((white_rim[0] - white_body[0]).abs() < 22.0);
    }

    #[test]
    fn circle_bubble_rim_applies_directional_specular_and_stays_inside_circle() {
        let base = 0xff14_1519;
        let shape = RimShape::Circle {
            cx: 40.0,
            cy: 18.0,
            r: 18.0,
        };
        let mut pixels = vec![base; 80 * 36];
        apply_glass(&mut pixels, 80, 80, 36, 1.0, 1.0, shape, None);
        // Pixels outside the bubble circle stay untouched.
        assert_eq!(pixels[0], base);
        assert_eq!(pixels[18 * 80 + 70], base);
        // Top-left rim of circle shines brighter than quiet top-right rim.
        let tl = pixels[6 * 80 + 28];
        let tr = pixels[6 * 80 + 52];
        assert!((tl & 255) > (base & 255));
        assert!((tl & 255) > (tr & 255));
    }

    #[test]
    fn prepare_rim_backdrop_preserves_dimensions_and_bounds() {
        let src = vec![0xff80_4020u32; 16 * 12];
        let mut tmp = Vec::new();
        let mut out = Vec::new();
        prepare_rim_backdrop_into(&src, 16, 12, 70, &mut tmp, &mut out);
        assert_eq!(out.len(), 16 * 12);
        assert!(out.iter().all(|&p| (p >> 24) == 0xff));
        assert!(out.iter().all(|&p| p == out[0]));
    }

    #[test]
    fn glass_card_zero_opacity_is_noop_and_respects_clip_and_specular() {
        let base = 0xff1c_1e24u32;
        let (w, h) = (440usize, 246usize);
        let mut noop = vec![base; w * h];
        apply_glass_card(
            &mut noop, w, w, h, 20.0, 46.0, 400.0, 58.0, 18.0, 38.0, 246.0, 1.0, 0.0, 0.0, 0.0,
            None,
        );
        assert!(noop.iter().all(|&p| p == base));

        let mut img = vec![base; w * h];
        // Card partially scrolled above clip_top = 42.0 must never touch y < 42.
        apply_glass_card(
            &mut img, w, w, h, 20.0, 30.0, 400.0, 58.0, 18.0, 42.0, 246.0, 1.0, 1.0, 0.0, 0.0, None,
        );
        for y in 0..42 {
            assert!(
                img[y * w..(y + 1) * w].iter().all(|&p| p == base),
                "row {y} above clip_top should remain untouched"
            );
        }

        let mut card = vec![base; w * h];
        apply_glass_card(
            &mut card, w, w, h, 20.0, 46.0, 400.0, 58.0, 18.0, 38.0, 246.0, 1.0, 1.0, 0.0, 0.0,
            None,
        );
        // Pixels outside the card & shadow remain untouched.
        assert_eq!(card[10 * w + 10], base);
        assert_eq!(card[200 * w + 220], base);
        // Center of the card is lifted brighter than the dark panel behind it.
        let center = card[75 * w + 220];
        assert!((center & 255) > (base & 255));
        // Top-left corner rim catches stronger directional specular than quiet top-right corner
        // (exact symmetric pixel centers: x=25.5 is 5.5 from x0=20, x=414.5 is 5.5 from x1=420).
        let tl_rim = card[52 * w + 25];
        let tr_rim = card[52 * w + 414];
        assert!(
            (tl_rim & 255) > (tr_rim & 255),
            "top-left card specular ({}) should exceed quiet top-right ({})",
            tl_rim & 255,
            tr_rim & 255
        );
        // Bottom-right opposing bounce rim catches stronger specular than quiet bottom-left corner
        // (exact symmetric pixel centers: y=97.5 is 6.5 from y1=104).
        let br_rim = card[97 * w + 414];
        let bl_rim = card[97 * w + 25];
        assert!(
            (br_rim & 255) > (bl_rim & 255),
            "bottom-right card bounce ({}) should exceed quiet bottom-left ({})",
            br_rim & 255,
            bl_rim & 255
        );
    }

    #[test]
    fn glass_card_preserves_premultiplied_alpha_and_responds_to_hover_press() {
        let base_trans = (0x80u32 << 24) | (0x20 << 16) | (0x22 << 8) | 0x26;
        let (w, h) = (160usize, 80usize);
        let mut buf = vec![base_trans; w * h];
        // Leave top-left corner pixel transparent to verify zero-alpha stays untouched.
        buf[20 * w + 20] = 0;
        apply_glass_card(
            &mut buf, w, w, h, 10.0, 10.0, 140.0, 58.0, 18.0, 0.0, 80.0, 1.0, 1.0, 0.5, 0.0, None,
        );
        assert_eq!(buf[20 * w + 20], 0);
        for &px in &buf {
            let a = px >> 24;
            assert!(((px >> 16) & 255) <= a);
            assert!(((px >> 8) & 255) <= a);
            assert!((px & 255) <= a);
        }

        let base_opaque = 0xff18_1a20u32;
        let mut rest = vec![base_opaque; w * h];
        let mut hovered = vec![base_opaque; w * h];
        let mut pressed = vec![base_opaque; w * h];
        apply_glass_card(
            &mut rest, w, w, h, 10.0, 10.0, 140.0, 58.0, 18.0, 0.0, 80.0, 1.0, 1.0, 0.0, 0.0, None,
        );
        apply_glass_card(
            &mut hovered,
            w,
            w,
            h,
            10.0,
            10.0,
            140.0,
            58.0,
            18.0,
            0.0,
            80.0,
            1.0,
            1.0,
            1.0,
            0.0,
            None,
        );
        apply_glass_card(
            &mut pressed,
            w,
            w,
            h,
            10.0,
            10.0,
            140.0,
            58.0,
            18.0,
            0.0,
            80.0,
            1.0,
            1.0,
            1.0,
            1.0,
            None,
        );
        let c_rest = rest[39 * w + 80] & 255;
        let c_hov = hovered[39 * w + 80] & 255;
        let c_prs = pressed[39 * w + 80] & 255;
        assert!(
            c_hov > c_rest,
            "hover ({c_hov}) should lift over rest ({c_rest})"
        );
        assert!(
            c_prs > c_hov,
            "press ({c_prs}) should lift over hover ({c_hov})"
        );
    }
}
