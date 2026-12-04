const RIM: f64 = 6.;

fn sample_pixel(src: &[u32], width: usize, height: usize, x: i32, y: i32) -> Option<u32> {
    if width == 0 || height == 0 || width.checked_mul(height)? > src.len() {
        return None;
    }
    let x = (x.max(0) as usize).min(width - 1);
    let y = (y.max(0) as usize).min(height - 1);
    Some(src[y * width + x])
}

pub(crate) fn edge_pixel(
    base: u32,
    sample: Option<u32>,
    distance_px: f64,
    scale: f64,
    reveal: f64,
) -> u32 {
    let alpha = base >> 24;
    let strength = (1. - distance_px / (RIM * scale)).clamp(0., 1.) * reveal;
    if alpha == 0 || strength <= 0. {
        return base;
    }
    let sample = sample.unwrap_or(base);
    let channel = |shift| {
        let base = ((base >> shift) & 255u32) as f64;
        let sample = ((sample >> shift) & 255u32) as f64;
        let refracted = base + (sample - base) * (0.85 * strength);
        let raised = refracted + (alpha as f64 - refracted) * (0.10 * strength * strength);
        ((raised.round() as u32).min(alpha)) << shift
    };
    (alpha << 24) | channel(16) | channel(8) | channel(0)
}

/// Add the rim to the background only. `bounds` returns the shape's left/right edges at a pixel y.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_rim(
    pixels: &mut [u32],
    stride: usize,
    width: usize,
    height: usize,
    scale: f64,
    reveal: f64,
    backdrop: Option<(usize, usize, &[u32])>,
    bounds: impl Fn(f64) -> (f64, f64),
) {
    let fade = (reveal.clamp(0., 1.) * 256.) as u32;
    if fade == 0 || scale <= 0. || width == 0 || width > stride {
        return;
    }
    let band = RIM * scale;
    let h = height as f64;
    for (y, row) in pixels.chunks_exact_mut(stride).take(height).enumerate() {
        let py = y as f64 + 0.5;
        let (left, right) = bounds(py);
        let (l0, r0) = bounds(py - 0.5);
        let (l1, r1) = bounds(py + 0.5);
        let (dl, dr) = (l1 - l0, r1 - r0);
        let (nl, nr) = (1f64.hypot(dl), 1f64.hypot(dr));
        let cap = py.min(h - py);
        let x_index = |x: f64| (x.ceil() as usize).min(width);
        let start = x_index(left - 0.5);
        let end = x_index(right - 0.5);
        let left_end = if cap < band {
            end
        } else {
            x_index(left + band * nl).min(end)
        };
        let right_start = x_index(right - band * nr - 0.5).max(left_end);
        for x in (start..left_end).chain(right_start..end) {
            let px = x as f64 + 0.5;
            let ld = (px - left) / nl;
            let rd = (right - px) / nr;
            let (dist, nx, ny) = if cap <= ld.min(rd) {
                (cap, 0., if py < h / 2. { 1. } else { -1. })
            } else if ld < rd {
                (ld, 1. / nl, -dl / nl)
            } else {
                (rd, -1. / nr, dr / nr)
            };
            if dist >= band {
                continue;
            }
            let sample = backdrop.and_then(|(bw, bh, src)| {
                let amount = 2. * scale * (1. - dist / band);
                let sx = ((bw.saturating_sub(width) / 2 + x) as f64 + nx * amount).round() as i32;
                let sy = (y as f64 + ny * amount).round() as i32;
                sample_pixel(src, bw, bh, sx, sy).map(|p| {
                    let channel = |shift| ((((p >> shift) & 255u32) * fade) >> 8) << shift;
                    channel(16) | channel(8) | channel(0)
                })
            });
            row[x] = edge_pixel(row[x], sample, dist, scale, reveal.clamp(0., 1.));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liquid_glass_sampling_clamps() {
        let src = [10, 20, 30, 40];
        assert_eq!(sample_pixel(&src, 2, 2, -100, -999), Some(10));
        assert_eq!(sample_pixel(&src, 2, 2, i32::MAX, i32::MAX), Some(40));
        assert_eq!(sample_pixel(&src, 0, 2, 0, 0), None);
        assert_eq!(sample_pixel(&src[..3], 2, 2, 0, 0), None);
    }

    #[test]
    fn liquid_glass_edge_respects_alpha_and_reveal() {
        let base = 0xff22_2222;
        let sample = Some(0xffaa_4500);
        assert_eq!(edge_pixel(base, sample, 0.5, 1., 0.), base);
        assert_eq!(edge_pixel(base, sample, 12., 2., 1.), base);
        assert_ne!(
            edge_pixel(base, sample, 0.5, 1., 1.),
            edge_pixel(base, None, 0.5, 1., 1.)
        );
        assert_eq!(edge_pixel(0, sample, 0.5, 1., 1.), 0);
        let translucent = edge_pixel(0x8020_4030, None, 0.5, 1., 1.);
        assert_eq!(translucent >> 24, 128);
        assert!([0, 8, 16]
            .into_iter()
            .all(|s| (translucent >> s) & 255 <= 128));
    }

    #[test]
    fn liquid_glass_perimeter_keeps_center_and_row_padding() {
        let base = 0xff22_2222;
        let (width, height, stride) = (40, 40, 42);
        let mut frame = vec![base; stride * height];
        let mut source = vec![base; stride * height];
        for row in source.chunks_exact_mut(stride) {
            row[5] = 0xffee_2210;
        }
        let bounds = |_: f64| (2., 38.);
        let mut fallback = frame.clone();
        apply_rim(&mut fallback, stride, width, height, 1., 1., None, bounds);
        apply_rim(
            &mut frame,
            stride,
            width,
            height,
            1.,
            1.,
            Some((stride, height, &source)),
            bounds,
        );
        assert_ne!(frame[20 * stride + 2], fallback[20 * stride + 2]);
        assert_eq!(frame[20 * stride + 20], base);
        assert!(frame
            .chunks_exact(stride)
            .all(|row| row[width..] == [base; 2]));
        let mut narrow = [base; 4];
        apply_rim(&mut narrow, 2, 1, 2, 3., 1., None, |_| (0., 1.));
        assert_eq!((narrow[1], narrow[3]), (base, base));
    }
}
