//! Native CPU Liquid Glass: a thick pane with a rounded bevel, lit from one side.
//!
//! The middle of the pane diffuses what is behind it. The bevel bends it like a real lens, stays
//! clearer than the middle, and carries the light. Kept Win32-free so the optics, geometry and
//! premultiplied-alpha invariants can be unit-tested on any host.

/// Width of the bevel on a large panel, in pt. Small shapes use a narrower one.
const RIM: f32 = 18.0;

/// Exposed silhouette geometry used for exact distances and surface normals.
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
    /// Detached circular Floating Island side bubble (`cx, cy, r` in physical pixels). Only columns
    /// `x0..x1` are lit, so a bubble that slides under the opening panel leaves no ring on it.
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        x0: f64,
        x1: f64,
    },
}

/// The half-resolution, tone-mapped capture that the bevel refracts.
#[derive(Clone, Copy)]
pub(crate) struct GlassBackdrop<'a> {
    /// Size of `raw`, which is half the capture's.
    pub width: usize,
    pub height: usize,
    pub raw: &'a [u32],
    /// Capture column (full resolution) behind the window's left edge.
    pub ox: usize,
}

/// Unit vector pointing from the pane toward the light.
#[derive(Clone, Copy)]
pub(crate) struct Light {
    x: f32,
    y: f32,
    /// `1 / (|x| + |y|)`, so places on the shape map to `-1..=1` along the light.
    reach: f32,
}
impl Light {
    /// Above and to the left, turned by `turn` radians.
    pub(crate) fn new(turn: f64) -> Self {
        let (y, x) = (turn as f32 - 2.19).sin_cos();
        Self {
            x,
            y,
            reach: 1.0 / (x.abs() + y.abs()),
        }
    }
    /// How strongly an edge catches the light: `ox, oy` is its outward normal and `rx, ry` its place
    /// on the shape (-1..=1). Bright toward the light, a weaker reflection on the far side, and
    /// quiet in between, so the edge reads as a curved surface and not as a border.
    #[inline(always)]
    fn on_edge(self, ox: f32, oy: f32, rx: f32, ry: f32) -> f32 {
        let facing = ox * self.x + oy * self.y;
        let along = (rx * self.x + ry * self.y) * self.reach;
        let near = (0.5 + 0.5 * along).clamp(0.0, 1.0);
        if facing > 0.0 {
            facing * near * near
        } else {
            0.62 * -facing * (1.0 - near) * (1.0 - near)
        }
    }
}

/// How much a dark tint hides the backdrop, `0.0..=1.0`, for an Opacity setting of 50..=100%.
/// Too slow to repeat for every pixel, so `tone_map` takes the result.
pub(crate) fn tint_amount(opacity: u32) -> f32 {
    ((opacity.clamp(50, 100) as f32 - 50.0) / 50.0).powf(3.2)
}

/// Dark-glass tone curve (`0.0..=255.0`). Bright backdrops are compressed until white text is
/// readable, dark ones are lifted a little so the pane never disappears, and colour is kept vivid.
/// `edge` (`0.0..=1.0`) is for the bevel, which lets more light through than the middle.
pub(crate) fn tone_map(rgb: [f32; 3], tint: f32, edge: f32) -> [f32; 3] {
    /// Brightest result on a clear pane, and what pure black is lifted to.
    const WHITE: f32 = 0.43;
    const BLACK: f32 = 0.062;
    /// Lifts the midtones, and keeps colours livelier than plain dimming would.
    const CURVE: f32 = 2.0;
    const VIVID: f32 = 1.7;
    let c = rgb.map(|v| v.clamp(0.0, 255.0) / 255.0);
    let luma = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let white = (WHITE * (1.0 - tint) + 0.07 * tint) * (1.0 + 0.28 * edge);
    let slope = (white - BLACK).max(0.0) * (1.0 + CURVE) / (1.0 + CURVE * luma);
    let cool = [-0.004, 0.0, 0.009];
    std::array::from_fn(|k| {
        let grey = BLACK + cool[k] + slope * luma;
        ((grey + (c[k] - luma) * slope * VIVID) * 255.0).clamp(0.0, 255.0)
    })
}

/// Exact distance from the silhouette and unit inward normal `(dist, nx, ny)` for a point inside
/// `shape`, or `None` outside it.
#[inline]
pub(crate) fn shape_sdf(
    shape: RimShape,
    width: f32,
    height: f32,
    px: f32,
    py: f32,
) -> Option<(f32, f32, f32)> {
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
                Some((dist, nx, ny))
            } else {
                let dx = hx - abs_x;
                let dy = hy - abs_y;
                if dx < dy {
                    Some((dx, if sx < 0.0 { 1.0 } else { -1.0 }, 0.0))
                } else {
                    Some((dy, 0.0, if sy < 0.0 { 1.0 } else { -1.0 }))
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
                    Some((db, 0.0, -1.0))
                } else if dl <= dr {
                    let inv = 1.0 / len_l.max(1e-5);
                    Some((dl, px * inv, dy * inv))
                } else {
                    let inv = 1.0 / len_r.max(1e-5);
                    Some((dr, -rx * inv, dy * inv))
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
                    Some(((r - len).max(0.0), nx, ny))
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
                    Some(((r - len).max(0.0), nx, ny))
                } else {
                    let dl = px - sh;
                    let dr = (width - sh) - px;
                    let db = height - py;
                    if db <= dl.min(dr) {
                        Some((db, 0.0, -1.0))
                    } else if dl <= dr {
                        Some((dl, 1.0, 0.0))
                    } else {
                        Some((dr, -1.0, 0.0))
                    }
                }
            }
        }
        RimShape::Circle { cx, cy, r, .. } => {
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
            Some((dist, nx, ny))
        }
    }
}

/// `p` moved toward `q` by `k` (`0..=256`), all four channels at once.
#[inline(always)]
pub(crate) fn mix(p: u32, q: u32, k: u32) -> u32 {
    const LANES: u32 = 0x00ff_00ff;
    const HALF: u32 = 0x0080_0080;
    let rb = (p & LANES) * (256 - k) + (q & LANES) * k + HALF;
    let ag = ((p >> 8) & LANES) * (256 - k) + ((q >> 8) & LANES) * k + HALF;
    ((rb >> 8) & LANES) | (ag & !LANES)
}
#[inline(always)]
fn weight(v: f32) -> u32 {
    (v * 256.0 + 0.5).clamp(0.0, 256.0) as u32
}
#[inline(always)]
pub(crate) fn pack(c: [f32; 3]) -> u32 {
    let ch = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u32;
    0xff00_0000 | ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2])
}

/// One step of the bevel, from the silhouette (`0`) to where it meets the flat middle.
#[derive(Clone, Copy, Default)]
struct BevelStep {
    /// How far inside the refracted light comes from, in physical pixels.
    shift: f32,
    /// Weight (`0..=256`) of the refracted image over the diffuse middle.
    bent: u32,
    /// Slight darkening (`0..=256`) just inside the hairline, which gives the edge its thickness.
    shade: u32,
    /// Light at this depth: a hairline at the very edge and a soft glow behind it. `ambient` is
    /// there on every side, `lit` scales with `Light::on_edge`.
    ambient: f32,
    lit: f32,
}
impl BevelStep {
    /// Shades one pixel. A translucent `base` (no capture) keeps its alpha and is only lit.
    #[inline(always)]
    fn shade(&self, base: u32, bent: Option<u32>, lit: f32, strength: f32) -> u32 {
        let alpha = base >> 24;
        let k = weight(strength);
        let p = match bent {
            Some(q) if alpha == 255 => mix(base, q, self.bent * k >> 8),
            _ => base,
        };
        let p = mix(p, alpha << 24, self.shade * k >> 8);
        let light = (self.ambient + self.lit * lit).min(0.96) * strength;
        mix(p, alpha * 0x0101_0101, weight(light))
    }
}

const BEVEL_STEPS: usize = 192;
struct Bevel {
    steps: [BevelStep; BEVEL_STEPS + 1],
    band: f32,
    to_step: f32,
}
impl Bevel {
    fn new(band_pt: f32, scale: f32) -> Self {
        let band = band_pt * scale;
        let steps = std::array::from_fn(|i| {
            let t = i as f32 / BEVEL_STEPS as f32;
            let d_pt = t * band_pt;
            let k = ((t - 0.12) / 0.88).clamp(0.0, 1.0);
            let line = (1.0 - (d_pt - 0.75).abs() / 0.75).max(0.0);
            let glow = (1.0 - t / 0.62).max(0.0).powi(2);
            BevelStep {
                shift: bend(t) * band,
                bent: weight(1.0 - k * k * (3.0 - 2.0 * k)),
                shade: weight(0.10 * (1.0 - (d_pt - 3.2).abs() / 2.6).max(0.0)),
                ambient: 0.20 * line + 0.035 * glow,
                lit: 0.95 * line + 0.30 * glow,
            }
        });
        Self {
            steps,
            band,
            to_step: BEVEL_STEPS as f32 / band,
        }
    }
    #[inline(always)]
    fn at(&self, dist: f32) -> &BevelStep {
        &self.steps[((dist * self.to_step + 0.5) as usize).min(BEVEL_STEPS)]
    }
}

/// Sideways travel of a ray that enters the bevel straight on at `t` (`0` = edge, `1` = flat middle)
/// and leaves through the flat back, as a fraction of the bevel width. The surface is a convex
/// superellipse, so it meets the middle without a visible crease; the bend follows Snell's law.
fn bend(t: f32) -> f32 {
    /// Refractive index of glass, its height at the middle, and the flat slab below the bevel.
    const INDEX: f32 = 1.5;
    const DEPTH: f32 = 0.9;
    const SLAB: f32 = 0.35;
    let q = (1.0 - t).clamp(0.0, 1.0);
    let k = (1.0 - q.powi(4)).max(1e-4);
    let height = k.powf(0.25);
    let slope = DEPTH * q.powi(3) * k.powf(-0.75);
    let incoming = slope.atan();
    let inside = (incoming.sin() / INDEX).asin();
    (DEPTH * height + SLAB) * (incoming - inside).tan()
}

/// Bilinear sample of the refracted capture at a full-resolution position, clamped to its edges.
#[inline(always)]
fn sample(bg: &GlassBackdrop<'_>, x: f32, y: f32) -> u32 {
    let fx = ((x * 0.5 - 0.5).clamp(0.0, (bg.width - 1) as f32) * 256.0) as usize;
    let fy = ((y * 0.5 - 0.5).clamp(0.0, (bg.height - 1) as f32) * 256.0) as usize;
    let (x0, y0) = (fx >> 8, fy >> 8);
    let x1 = (x0 + 1).min(bg.width - 1);
    let top = &bg.raw[y0 * bg.width..][..bg.width];
    let bottom = &bg.raw[(y0 + 1).min(bg.height - 1) * bg.width..][..bg.width];
    let tx = (fx & 255) as u32;
    mix(
        mix(top[x0], top[x1], tx),
        mix(bottom[x0], bottom[x1], tx),
        (fy & 255) as u32,
    )
}

/// Lights the pane and bends the backdrop around its exposed edges, in place, before page content
/// and the final silhouette clipping. Allocates nothing.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_glass(
    pixels: &mut [u32],
    stride: usize,
    width: usize,
    height: usize,
    scale: f64,
    reveal: f64,
    shape: RimShape,
    light: Light,
    backdrop: Option<GlassBackdrop<'_>>,
) {
    let reveal = (reveal as f32).clamp(0.0, 1.0);
    let scale = scale as f32;
    if reveal <= 0.0 || scale <= 0.0 || width == 0 || height == 0 || width > stride {
        return;
    }
    let bg = backdrop.filter(|b| {
        b.width > 0
            && b.height > 0
            && b.width
                .checked_mul(b.height)
                .is_some_and(|n| n <= b.raw.len())
    });
    let (w, h) = (width as f32, height as f32);
    // Side edges, the rows the shape covers, and its corner radii.
    let (x0, x1, y0, y1, top_r, bot_r) = match shape {
        RimShape::Island {
            x0,
            x1,
            top_r,
            bot_r,
        } => (x0 as f32, x1 as f32, 0.0, h, top_r as f32, bot_r as f32),
        RimShape::ClassicNotch { shoulder, bot_r } => {
            let sh = shoulder as f32;
            (sh, w - sh, 0.0, h, 0.0, bot_r as f32)
        }
        RimShape::Circle { cx, cy, r, .. } => {
            let (cx, cy, r) = (cx as f32, cy as f32, r as f32);
            (cx - r, cx + r, cy - r, cy + r, r, r)
        }
    };
    let (half_w, half_h) = ((x1 - x0) * 0.5, (y1 - y0) * 0.5);
    if half_w <= 1.0 || half_h <= 1.0 {
        return;
    }
    let (mid_x, mid_y) = (x0 + half_w, y0 + half_h);
    // Never wider than the corner radius, or the bevels of two edges would meet in a crease.
    let radius = top_r.max(bot_r).min(half_w).min(half_h);
    let band_pt = RIM
        .min(half_w.min(half_h) * 0.88 / scale)
        .min(radius * 0.97 / scale)
        .max(3.0);
    let bevel = Bevel::new(band_pt, scale);
    let band = bevel.band;
    let classic = matches!(shape, RimShape::ClassicNotch { .. });
    let circle = matches!(shape, RimShape::Circle { .. });
    let shoulder = if classic { x0 } else { 0.0 };
    let ox = bg.map_or(0.0, |b| b.ox as f32);
    let bent = |x: f32, y: f32| bg.as_ref().map(|b| sample(b, ox + x, y));
    let sheen_h = (y1 - y0) * 0.55;
    let sheen = reveal * if classic { 0.033 } else { 0.055 };

    let columns = |from: f32, to: f32| {
        let from = (from.floor().max(0.0) as usize).min(width);
        (from, (to.ceil().max(0.0) as usize).clamp(from, width))
    };
    let (left, right) = match shape {
        RimShape::Circle {
            x0: from, x1: to, ..
        } => columns(x0.max(from as f32), x1.min(to as f32)),
        _ => columns(x0, x1),
    };
    let first = y0.floor().max(0.0) as usize;
    let last = (y1.ceil().max(0.0) as usize).min(height);
    for (y, row) in pixels
        .chunks_exact_mut(stride)
        .enumerate()
        .take(last)
        .skip(first)
    {
        let py = y as f32 + 0.5;
        let ry = (py - mid_y) / half_h;

        // Light from above, fading toward the middle of the pane.
        let fall = (1.0 - (py - y0) / sheen_h).clamp(0.0, 1.0);
        let amount = weight(sheen * fall * fall);
        if amount > 0 {
            for p in &mut row[left..right] {
                *p = mix(*p, (*p >> 24) * 0x0101_0101, amount);
            }
        }

        // Classic Notch: the glass fades in below the bezel it hangs from.
        let strength = if classic {
            let k = (py / (shoulder * 1.5).min(h * 0.28).max(1.0)).clamp(0.0, 1.0);
            reveal * k * k * (3.0 - 2.0 * k)
        } else {
            reveal
        };
        let shoulder_row = classic && py < shoulder;
        let corner = if circle {
            half_w
        } else if !classic && py - y0 < top_r.max(band) {
            top_r.max(band)
        } else if y1 - py < bot_r.max(band) {
            bot_r.max(band)
        } else {
            0.0
        };
        let exact = corner > 0.0 || shoulder_row;
        let reach = corner.max(band);
        let (l0, l1) = columns(if shoulder_row { 0.0 } else { x0 }, x0 + reach);
        let (r0, r1) = columns(x1 - reach, if shoulder_row { w } else { x1 });
        let r0 = r0.max(l1);

        // Both ends of the row: corners need the exact distance, straight sides are plain columns.
        for x in (l0..l1).chain(r0..r1) {
            if circle && !(left..right).contains(&x) {
                continue;
            }
            let px = x as f32 + 0.5;
            let (dist, nx, ny) = if exact {
                match shape_sdf(shape, w, h, px, py) {
                    Some(hit) => hit,
                    None => continue,
                }
            } else if px < mid_x {
                (px - x0, 1.0, 0.0)
            } else {
                (x1 - px, -1.0, 0.0)
            };
            if !(0.0..band).contains(&dist) {
                continue;
            }
            let step = bevel.at(dist);
            let lit = light.on_edge(-nx, -ny, (px - mid_x) / half_w, ry);
            let q = bent(px + nx * step.shift, py + ny * step.shift);
            row[x] = step.shade(row[x], q, lit, strength);
        }

        // Straight top and bottom edges: the whole run bends by the same amount.
        let (dist, ny) = if py < mid_y {
            (py - y0, 1.0)
        } else {
            (y1 - py, -1.0)
        };
        if dist < band && l1 < r0 && !(classic && ny > 0.0) {
            let step = bevel.at(dist);
            let sy = py + ny * step.shift;
            for (x, p) in row.iter_mut().enumerate().take(r0).skip(l1) {
                let px = x as f32 + 0.5;
                let lit = light.on_edge(0.0, -ny, (px - mid_x) / half_w, ry);
                *p = step.shade(*p, bent(px, sy), lit, strength);
            }
        }
    }
}

/// A control resting on the pane: a translucent fill, a little brighter at the top, with a hairline
/// that follows the same light. Glass is not stacked on glass, so nothing is refracted here.
pub(crate) struct Control {
    /// Position, size and corner radius in physical pixels.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    /// `0xffRRGGBB`
    pub tint: u32,
    pub alpha: f32,
    /// Strength of the hairline.
    pub rim: f32,
}

/// Draws `control` onto `pixels`, inside `clip` (`x0, y0, x1, y1`, already within the buffer).
pub(crate) fn draw_control(
    pixels: &mut [u32],
    stride: usize,
    clip: (usize, usize, usize, usize),
    scale: f64,
    light: Light,
    control: &Control,
) {
    let &Control {
        x,
        y,
        w,
        h,
        radius,
        tint,
        alpha,
        rim,
    } = control;
    if !(w > 1.0 && h > 1.0 && x.is_finite() && y.is_finite()) || alpha.max(rim) <= 0.0 {
        return;
    }
    let (half_w, half_h) = (w * 0.5, h * 0.5);
    let (mid_x, mid_y) = (x + half_w, y + half_h);
    let r = radius.clamp(0.0, half_w.min(half_h));
    let line_w = scale.max(1.0) as f32;
    let columns = |from: f32, to: f32| {
        let from = (from.floor().max(0.0) as usize).clamp(clip.0, clip.2.max(clip.0));
        (
            from,
            (to.ceil().max(0.0) as usize).clamp(from, clip.2.max(from)),
        )
    };
    let first = (y.floor().max(0.0) as usize).max(clip.1);
    let last = ((y + h).ceil().max(0.0) as usize).min(clip.3);
    // Fill plus hairline for a pixel `depth` inside an edge whose outward normal is `(ox, oy)`.
    let edge = |p: u32, depth: f32, ox: f32, oy: f32, rx: f32, ry: f32, fill: f32| {
        let cover = (depth + 0.5).clamp(0.0, 1.0);
        let lit = 0.35 + 1.4 * light.on_edge(ox, oy, rx, ry);
        let line = (rim * lit * (1.0 - depth.max(0.0) / line_w).max(0.0)).min(1.0);
        let p = mix(p, tint, weight(fill * cover));
        mix(p, 0xffff_ffff, weight(line * cover))
    };
    for (row_y, row) in pixels
        .chunks_exact_mut(stride)
        .enumerate()
        .take(last)
        .skip(first)
    {
        let py = row_y as f32 + 0.5;
        let ry = (py - mid_y) / half_h;
        let fill = (alpha * (1.0 - 0.22 * ry)).min(1.0);
        let dy = (py - mid_y).abs();
        let oy = ry.signum();
        let qy = dy - (half_h - r);
        // The rounded ends, or just the hairline of a straight side.
        let reach = if qy > 0.0 { r } else { line_w + 1.0 }.min(half_w);
        let (l0, l1) = columns(x, x + reach);
        let (r0, r1) = columns(x + w - reach, x + w);
        let r0 = r0.max(l1);
        for cx in (l0..l1).chain(r0..r1) {
            let px = cx as f32 + 0.5;
            let ox = if px < mid_x { -1.0 } else { 1.0 };
            let qx = (px - mid_x).abs() - (half_w - r);
            let (depth, nx, ny) = if qx > 0.0 && qy > 0.0 {
                let len = (qx * qx + qy * qy).sqrt();
                (r - len, ox * qx / len, oy * qy / len)
            } else if qx > qy {
                (r - qx, ox, 0.0)
            } else {
                (r - qy, 0.0, oy)
            };
            if depth > -0.5 {
                row[cx] = edge(row[cx], depth, nx, ny, (px - mid_x) / half_w, ry, fill);
            }
        }
        // Between them: a plain run, or the straight top or bottom hairline.
        let depth = half_h - dy;
        if depth >= line_w {
            let k = weight(fill);
            for p in &mut row[l1..r0] {
                *p = mix(*p, tint, k);
            }
        } else if depth > -0.5 {
            for (cx, p) in row.iter_mut().enumerate().take(r0).skip(l1) {
                let rx = (cx as f32 + 0.5 - mid_x) / half_w;
                *p = edge(*p, depth, 0.0, oy, rx, ry, fill);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: u32 = 0xff14_1519;

    fn blue(p: u32) -> u32 {
        p & 255
    }
    fn pill(w: f64, r: f64) -> RimShape {
        RimShape::Island {
            x0: 0.0,
            x1: w,
            top_r: r,
            bot_r: r,
        }
    }
    fn glass(
        base: u32,
        w: usize,
        h: usize,
        reveal: f64,
        shape: RimShape,
        bg: Option<GlassBackdrop<'_>>,
    ) -> Vec<u32> {
        let mut px = vec![base; w * h];
        apply_glass(&mut px, w, w, h, 1.0, reveal, shape, Light::new(0.0), bg);
        px
    }

    #[test]
    fn bevel_bends_most_at_the_edge_and_not_at_all_in_the_middle() {
        assert_eq!(bend(1.0), 0.0);
        let steps: Vec<f32> = (0..=100).map(|i| bend(i as f32 / 100.0)).collect();
        assert!(steps
            .iter()
            .all(|b| b.is_finite() && (0.0..2.0).contains(b)));
        assert!(steps.windows(2).skip(1).all(|w| w[0] >= w[1]));
    }

    #[test]
    fn sampling_clamps_to_the_capture() {
        let raw = [0xff10_2030, 0xff40_5060, 0xff70_8090, 0xffa0_b0c0];
        let bg = GlassBackdrop {
            width: 2,
            height: 2,
            raw: &raw,
            ox: 0,
        };
        assert_eq!(sample(&bg, -50.0, -50.0), raw[0]);
        assert_eq!(sample(&bg, 500.0, 500.0), raw[3]);
        // A capture that is too short is ignored instead of read past its end.
        let short = GlassBackdrop { height: 3, ..bg };
        assert_eq!(
            glass(DARK, 80, 60, 1.0, pill(80.0, 20.0), Some(short)),
            glass(DARK, 80, 60, 1.0, pill(80.0, 20.0), None)
        );
    }

    #[test]
    fn edges_refract_and_the_middle_stays_diffuse() {
        // Left half red, right half green behind a pane whose diffuse middle is plain dark.
        let (w, h) = (200usize, 120usize);
        let raw: Vec<u32> = (0..w / 2 * (h / 2))
            .map(|i| {
                if i % (w / 2) < w / 4 {
                    0xff80_0000
                } else {
                    0xff00_8000
                }
            })
            .collect();
        let bg = GlassBackdrop {
            width: w / 2,
            height: h / 2,
            raw: &raw,
            ox: 0,
        };
        let px = glass(DARK, w, h, 1.0, pill(w as f64, 26.0), Some(bg));
        assert_eq!(px[90 * w + 100], DARK);
        let (left, right) = (px[60 * w + 3], px[60 * w + 196]);
        assert!(left >> 16 & 255 > 90 && right >> 8 & 255 > 90);
    }

    #[test]
    fn light_comes_from_the_top_left_and_moves() {
        let shape = pill(120.0, 18.0);
        assert!(glass(DARK, 120, 100, 0.0, shape, None)
            .iter()
            .all(|&p| p == DARK));

        let px = glass(DARK, 120, 100, 1.0, shape, None);
        let at = |x: usize, y: usize| blue(px[y * 120 + x]);
        assert_eq!(at(60, 70), blue(DARK));
        assert!(at(6, 6) > at(113, 6) + 20);
        assert!(at(113, 93) > at(6, 93) + 10);

        let mut turned = vec![DARK; 120 * 100];
        let light = Light::new(1.3);
        apply_glass(&mut turned, 120, 120, 100, 1.0, 1.0, shape, light, None);
        assert!(blue(turned[6 * 120 + 113]) > at(113, 6));
    }

    #[test]
    fn classic_notch_does_not_light_the_bezel() {
        let shape = RimShape::ClassicNotch {
            shoulder: 6.0,
            bot_r: 22.0,
        };
        let px = glass(DARK, 120, 80, 1.0, shape, None);
        assert!(px[..120].iter().all(|&p| blue(p) <= blue(DARK) + 8));
        assert!(blue(px[78 * 120 + 60]) > blue(DARK) + 20);
        assert!(blue(px[40 * 120 + 6]) > blue(DARK) + 20);
    }

    #[test]
    fn circle_is_lit_only_inside() {
        let bubble = |x0, x1| RimShape::Circle {
            cx: 40.0,
            cy: 18.0,
            r: 18.0,
            x0,
            x1,
        };
        let px = glass(DARK, 80, 36, 1.0, bubble(0.0, 80.0), None);
        for (i, &p) in px.iter().enumerate() {
            let (dx, dy) = ((i % 80) as f64 + 0.5 - 40.0, (i / 80) as f64 + 0.5 - 18.0);
            if dx.abs() > 18.0 {
                assert_eq!(p, DARK, "{dx} {dy}");
            }
        }
        assert!(blue(px[6 * 80 + 28]) > blue(px[6 * 80 + 51]) + 20);

        // Half covered by the panel: no ring on the panel.
        let half = glass(DARK, 80, 36, 1.0, bubble(0.0, 40.0), None);
        for (i, &p) in half.iter().enumerate() {
            assert_eq!(p, if i % 80 < 40 { px[i] } else { DARK });
        }
    }

    #[test]
    fn white_text_stays_readable_over_a_white_page() {
        fn luminance(grey: f32) -> f32 {
            ((grey / 255.0 + 0.055) / 1.055).powf(2.4)
        }
        for opacity in [70, 80, 90] {
            let tint = tint_amount(opacity);
            let [r, g, b] = tone_map([255.0; 3], tint, 0.0);
            let contrast = 1.05 / (luminance(r.max(g).max(b)) + 0.05);
            assert!(contrast >= 4.5, "{opacity}%: {contrast}");
            // Dark desktops stay dark but keep the pane visible.
            let [r, ..] = tone_map([0.0; 3], tint, 0.0);
            assert!((8.0..24.0).contains(&r), "{opacity}%: {r}");
        }
    }

    #[test]
    fn translucent_pixels_stay_premultiplied() {
        let valid = |p: &u32| {
            let a = p >> 24;
            p >> 16 & 255 <= a && p >> 8 & 255 <= a && p & 255 <= a
        };
        let base = 0x8040_3020;
        let mut px = glass(base, 90, 60, 1.0, pill(90.0, 20.0), None);
        assert!(px.iter().all(|p| valid(p) && p >> 24 == 0x80));
        assert!(px.iter().any(|&p| p != base));
        let control = Control {
            x: 10.0,
            y: 10.0,
            w: 60.0,
            h: 30.0,
            radius: 15.0,
            tint: 0xffff_ffff,
            alpha: 0.2,
            rim: 0.5,
        };
        draw_control(&mut px, 90, (0, 0, 90, 60), 1.0, Light::new(0.0), &control);
        assert!(px.iter().all(valid));
        assert!(glass(0, 90, 60, 1.0, pill(90.0, 20.0), None)
            .iter()
            .all(|&p| p == 0));
    }

    #[test]
    fn control_respects_its_clip_and_shape() {
        let (w, h) = (100usize, 60usize);
        let control = Control {
            x: 10.0,
            y: 10.0,
            w: 80.0,
            h: 36.0,
            radius: 18.0,
            tint: 0xffff_ffff,
            alpha: 0.1,
            rim: 0.4,
        };
        let draw = |alpha: f32, clip| {
            let mut px = vec![DARK; w * h];
            let control = Control { alpha, ..control };
            draw_control(&mut px, w, clip, 1.0, Light::new(0.0), &control);
            px
        };
        let px = draw(0.1, (0, 0, w, h));
        assert_eq!(px[11 * w + 11], DARK, "outside the rounded corner");
        assert_eq!(px[28 * w + 9], DARK, "outside the side");
        assert!(blue(px[28 * w + 50]) > blue(DARK));
        assert!(blue(px[10 * w + 50]) > blue(px[28 * w + 50]), "lit edge");
        assert!(blue(draw(0.2, (0, 0, w, h))[28 * w + 50]) > blue(px[28 * w + 50]));

        let clipped = draw(0.1, (20, 24, 60, 40));
        for (i, &p) in clipped.iter().enumerate() {
            let inside = (20..60).contains(&(i % w)) && (24..40).contains(&(i / w));
            assert_eq!(p, if inside { px[i] } else { DARK });
        }
    }
}
