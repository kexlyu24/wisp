//! Pure active-shape region computation and `SetWindowRgn` synchronization for the fixed-canvas
//! `WS_EX_NOREDIRECTIONBITMAP` notch HWND. Provides kernel-level cross-process click-through and
//! OLE drag-through for empty canvas margins, the `8 pt` Island bubble gaps, and fullscreen modes
//! without ever calling `SetWindowPos` or reallocating the DXGI swapchain.
#![allow(dead_code)]

use std::ffi::c_void;

use crate::island::IslandGeometry;

type Hwnd = *mut c_void;
type Hrgn = *mut c_void;

#[link(name = "gdi32")]
extern "system" {
    fn CreateRectRgn(left: i32, top: i32, right: i32, bottom: i32) -> Hrgn;
    fn CreateRoundRectRgn(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        w_ellipse: i32,
        h_ellipse: i32,
    ) -> Hrgn;
    fn CreateEllipticRgn(left: i32, top: i32, right: i32, bottom: i32) -> Hrgn;
    fn CombineRgn(dst: Hrgn, src1: Hrgn, src2: Hrgn, mode: i32) -> i32;
    fn DeleteObject(obj: Hrgn) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowRgn(hwnd: Hwnd, hrgn: Hrgn, redraw: i32) -> i32;
}

const RGN_OR: i32 = 2;

/// Fullscreen visibility/click-through state matching `State`'s `FullscreenMode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HostFullscreen {
    None,
    Borderless,
    Exclusive,
}

/// Snapshot of logical geometry used to compute the physical-pixel window region.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RegionInput {
    pub canvas_w: f64,
    pub canvas_h: f64,
    pub scale: f64,
    pub fullscreen: HostFullscreen,
    pub is_island: bool,
    pub expanded: bool,
    pub progress: f64,
    pub notice_shown: bool,
    pub top_y: f64,
    pub panel_h: f64,
    pub geom: IslandGeometry,
    pub bubble_l_t: f64,
    pub bubble_r_t: f64,
    pub top_bridge_hold: bool,
}

/// Quantized physical-pixel union of interactive shapes inside the fixed canvas.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct ActiveRegionShapes {
    pub rects: Vec<[i32; 4]>,
    pub round_rects: Vec<([i32; 4], i32)>,
    pub circles: Vec<[i32; 4]>,
}

impl ActiveRegionShapes {
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty() && self.round_rects.is_empty() && self.circles.is_empty()
    }

    /// Pure point-in-region query (physical pixel coordinates inside the fixed canvas) matching
    /// Win32 `HRGN` bounds.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        for &[l, t, r, b] in &self.rects {
            if x >= l && x < r && y >= t && y < b {
                return true;
            }
        }
        for &([l, t, r, b], rad) in &self.round_rects {
            if x >= l && x < r && y >= t && y < b {
                let rad = rad.min((r - l) / 2).min((b - t) / 2).max(0);
                if rad == 0 {
                    return true;
                }
                let cx = if x < l + rad {
                    l + rad
                } else if x >= r - rad {
                    r - rad - 1
                } else {
                    x
                };
                let cy = if y < t + rad {
                    t + rad
                } else if y >= b - rad {
                    b - rad - 1
                } else {
                    y
                };
                let dx = (x - cx) as i64;
                let dy = (y - cy) as i64;
                if dx * dx + dy * dy <= (rad as i64) * (rad as i64) {
                    return true;
                }
            }
        }
        for &[l, t, r, b] in &self.circles {
            if x >= l && x < r && y >= t && y < b {
                let cx = (l + r) as f64 * 0.5;
                let cy = (t + b) as f64 * 0.5;
                let rx = ((r - l) as f64 * 0.5).max(1.0);
                let ry = ((b - t) as f64 * 0.5).max(1.0);
                let nx = (x as f64 + 0.5 - cx) / rx;
                let ny = (y as f64 + 0.5 - cy) / ry;
                if nx * nx + ny * ny <= 1.0 {
                    return true;
                }
            }
        }
        false
    }
}

/// Computes the exact physical-pixel `HRGN` shape union for the current notch/island state.
/// `HostFullscreen::Exclusive` produces an empty `0×0` region (hidden + click-through);
/// `HostFullscreen::Borderless` keeps the visible collapsed pill region while click-through is
/// provided by `WS_EX_TRANSPARENT` + `WM_NCHITTEST -> HTTRANSPARENT` so DirectComposition is never clipped.
pub(crate) fn compute_active_region_shapes(inp: &RegionInput) -> ActiveRegionShapes {
    let mut out = ActiveRegionShapes::default();
    if inp.fullscreen == HostFullscreen::Exclusive {
        return out;
    }

    let s = inp.scale.max(0.5);
    let cw = (inp.canvas_w * s).ceil() as i32;
    let ch = (inp.canvas_h * s).ceil() as i32;
    let origin_x = (inp.canvas_w - inp.geom.total_w) * 0.5;
    let px = |v: f64| (v * s).round() as i32;
    let clamp_x = |v: i32| v.clamp(0, cw);
    let clamp_y = |v: i32| v.clamp(0, ch);

    let main_l = px(origin_x + inp.geom.main_x);
    let main_r = px(origin_x + inp.geom.main_x + inp.geom.main_w);
    let main_t = px(inp.top_y);
    let main_b = px(inp.top_y + inp.panel_h);

    let open = inp.expanded || inp.progress > 0.01 || inp.notice_shown;
    if open || !inp.is_island {
        // Pad by +2 px so analytical SDF anti-aliased edges are never clipped by the OS HRGN.
        let pad_l = if !inp.is_island { px(6.0) + 2 } else { 2 };
        let pad_r = pad_l;
        let pad_t = if !inp.is_island { 0 } else { 2 };
        let rect = [
            clamp_x(main_l - pad_l),
            clamp_y(main_t - pad_t),
            clamp_x(main_r + pad_r),
            clamp_y(main_b + 2),
        ];
        if inp.is_island {
            let rad = px((inp.panel_h * 0.5).min(26.0));
            out.round_rects.push((rect, rad));
        } else {
            out.rects.push(rect);
        }
        if inp.is_island && inp.top_bridge_hold && main_t > 0 {
            out.rects.push([
                clamp_x(main_l - 2),
                0,
                clamp_x(main_r + 2),
                clamp_y(main_t + px(4.0)),
            ]);
        }
        return out;
    }

    // Collapsed Floating Island: pad outer edges by +2 px, gap-facing edges by +1 px so the
    // 8 pt gap between main pill and circular side bubbles stays strictly excluded.
    let has_l = inp.bubble_l_t > 0.05 && inp.geom.left.is_some();
    let has_r = inp.bubble_r_t > 0.05 && inp.geom.right.is_some();
    let pill_rect = [
        clamp_x(main_l - if has_l { 1 } else { 2 }),
        clamp_y(main_t - 2),
        clamp_x(main_r + if has_r { 1 } else { 2 }),
        clamp_y(main_b + 2),
    ];
    let pill_rad = px(inp.panel_h * 0.5);
    out.round_rects.push((pill_rect, pill_rad));

    if has_l {
        if let Some(c) = inp.geom.left {
            let cx = origin_x + c.cx;
            let cy = inp.top_y + c.cy;
            let r = c.r;
            out.circles.push([
                clamp_x(px(cx - r) - 2),
                clamp_y(px(cy - r) - 2),
                clamp_x(px(cx + r) + 1),
                clamp_y(px(cy + r) + 2),
            ]);
        }
    }
    if has_r {
        if let Some(c) = inp.geom.right {
            let cx = origin_x + c.cx;
            let cy = inp.top_y + c.cy;
            let r = c.r;
            out.circles.push([
                clamp_x(px(cx - r) - 1),
                clamp_y(px(cy - r) - 2),
                clamp_x(px(cx + r) + 2),
                clamp_y(px(cy + r) + 2),
            ]);
        }
    }

    out
}

/// Applies `shapes` to `hwnd` via `SetWindowRgn(hwnd, hrgn, 0)` only when quantized shapes change.
/// Never calls `SetWindowPos` and never triggers a swapchain resize.
pub(crate) unsafe fn apply_window_region(
    hwnd: Hwnd,
    shapes: &ActiveRegionShapes,
    prev: &mut Option<ActiveRegionShapes>,
) {
    if hwnd.is_null() {
        return;
    }
    if prev.as_ref() == Some(shapes) {
        return;
    }
    let acc = CreateRectRgn(0, 0, 0, 0);
    if acc.is_null() {
        return;
    }
    for &[l, t, r, b] in &shapes.rects {
        let part = CreateRectRgn(l, t, r, b);
        if !part.is_null() {
            CombineRgn(acc, acc, part, RGN_OR);
            DeleteObject(part);
        }
    }
    for &([l, t, r, b], rad) in &shapes.round_rects {
        let d = (rad * 2).max(0);
        let part = CreateRoundRectRgn(l, t, r + 1, b + 1, d, d);
        if !part.is_null() {
            CombineRgn(acc, acc, part, RGN_OR);
            DeleteObject(part);
        }
    }
    for &[l, t, r, b] in &shapes.circles {
        let part = CreateEllipticRgn(l, t, r + 1, b + 1);
        if !part.is_null() {
            CombineRgn(acc, acc, part, RGN_OR);
            DeleteObject(part);
        }
    }
    // Windows takes ownership of `acc` upon success; delete only if SetWindowRgn fails.
    if SetWindowRgn(hwnd, acc, 0) == 0 {
        DeleteObject(acc);
    } else {
        *prev = Some(shapes.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::{compute_island_geometry, BUBBLE_GAP, BUBBLE_SIZE, ISLAND_TOP_GAP};

    #[test]
    fn active_region_excludes_empty_canvas_and_island_gap() {
        // 1) Collapsed Classic Notch (140x36 centered inside 736x380)
        let notch_geom = compute_island_geometry(false, 140.0, 36.0, 0.0, 0.0, 0.0, 736.0);
        let notch_shapes = compute_active_region_shapes(&RegionInput {
            canvas_w: 736.0,
            canvas_h: 380.0,
            scale: 1.0,
            fullscreen: HostFullscreen::None,
            is_island: false,
            expanded: false,
            progress: 0.0,
            notice_shown: false,
            top_y: 0.0,
            panel_h: 36.0,
            geom: notch_geom,
            bubble_l_t: 0.0,
            bubble_r_t: 0.0,
            top_bridge_hold: false,
        });
        assert!(notch_shapes.contains(368, 18)); // pill center
        assert!(!notch_shapes.contains(368, 120)); // empty canvas below collapsed pill
        assert!(!notch_shapes.contains(10, 10)); // far left transparent margin

        // 2) Collapsed Floating Island (204x36 pill + right 36x36 bubble with 8 pt gap)
        let isl_geom = compute_island_geometry(true, 204.0, BUBBLE_SIZE, 0.0, 1.0, 0.0, 736.0);
        let isl_shapes = compute_active_region_shapes(&RegionInput {
            canvas_w: 736.0,
            canvas_h: 380.0,
            scale: 1.0,
            fullscreen: HostFullscreen::None,
            is_island: true,
            expanded: false,
            progress: 0.0,
            notice_shown: false,
            top_y: ISLAND_TOP_GAP,
            panel_h: BUBBLE_SIZE,
            geom: isl_geom,
            bubble_l_t: 0.0,
            bubble_r_t: 1.0,
            top_bridge_hold: false,
        });
        let ox = (736.0 - isl_geom.total_w) * 0.5;
        let cy = (ISLAND_TOP_GAP + BUBBLE_SIZE * 0.5) as i32;
        let pill_cx = (ox + isl_geom.main_x + isl_geom.main_w * 0.5) as i32;
        let gap_mid_x = (ox + isl_geom.main_x + isl_geom.main_w + BUBBLE_GAP * 0.5) as i32;
        let bub_cx = (ox + isl_geom.right.unwrap().cx) as i32;

        assert!(isl_shapes.contains(pill_cx, cy));
        assert!(isl_shapes.contains(bub_cx, cy));
        assert!(
            !isl_shapes.contains(gap_mid_x, cy),
            "8 pt Island bubble gap must remain excluded from HRGN"
        );
        assert!(!isl_shapes.contains(368, 120));
    }

    #[test]
    fn active_region_is_empty_in_fullscreen_modes() {
        let geom = compute_island_geometry(true, 460.0, 196.0, 0.0, 0.0, 1.0, 736.0);
        // Exclusive fullscreen hides the notch with an empty 0x0 region.
        let excl = compute_active_region_shapes(&RegionInput {
            canvas_w: 736.0,
            canvas_h: 380.0,
            scale: 1.0,
            fullscreen: HostFullscreen::Exclusive,
            is_island: true,
            expanded: true,
            progress: 1.0,
            notice_shown: false,
            top_y: ISLAND_TOP_GAP,
            panel_h: 196.0,
            geom,
            bubble_l_t: 0.0,
            bubble_r_t: 0.0,
            top_bridge_hold: false,
        });
        assert!(excl.is_empty());
        assert!(!excl.contains(368, 100));

        // Borderless fullscreen keeps the collapsed pill visually unclipped (click-through via WS_EX_TRANSPARENT).
        let col_geom = compute_island_geometry(true, 140.0, 36.0, 0.0, 0.0, 0.0, 736.0);
        let borderless = compute_active_region_shapes(&RegionInput {
            canvas_w: 736.0,
            canvas_h: 380.0,
            scale: 1.0,
            fullscreen: HostFullscreen::Borderless,
            is_island: true,
            expanded: false,
            progress: 0.0,
            notice_shown: false,
            top_y: ISLAND_TOP_GAP,
            panel_h: 36.0,
            geom: col_geom,
            bubble_l_t: 0.0,
            bubble_r_t: 0.0,
            top_bridge_hold: false,
        });
        assert!(!borderless.is_empty());
        assert!(borderless.contains(368, (ISLAND_TOP_GAP + 18.0) as i32));
        assert!(!borderless.contains(368, 120));

        // Top-edge bridge strip is included when expanding from Minimal sliver.
        let bridged = compute_active_region_shapes(&RegionInput {
            canvas_w: 736.0,
            canvas_h: 380.0,
            scale: 1.0,
            fullscreen: HostFullscreen::None,
            is_island: true,
            expanded: true,
            progress: 1.0,
            notice_shown: false,
            top_y: ISLAND_TOP_GAP,
            panel_h: 196.0,
            geom,
            bubble_l_t: 0.0,
            bubble_r_t: 0.0,
            top_bridge_hold: true,
        });
        assert!(bridged.contains(368, 2));
    }

    #[test]
    fn region_shapes_scale_consistently_at_150_percent_dpi() {
        let scale = 1.5;
        let geom = compute_island_geometry(true, 204.0, BUBBLE_SIZE, 0.0, 1.0, 0.0, 736.0);
        let shapes = compute_active_region_shapes(&RegionInput {
            canvas_w: 736.0,
            canvas_h: 380.0,
            scale,
            fullscreen: HostFullscreen::None,
            is_island: true,
            expanded: false,
            progress: 0.0,
            notice_shown: false,
            top_y: ISLAND_TOP_GAP,
            panel_h: BUBBLE_SIZE,
            geom,
            bubble_l_t: 0.0,
            bubble_r_t: 1.0,
            top_bridge_hold: false,
        });
        let ox = (736.0 - geom.total_w) * 0.5;
        let cy = ((ISLAND_TOP_GAP + BUBBLE_SIZE * 0.5) * scale) as i32;
        let pill_cx = ((ox + geom.main_x + geom.main_w * 0.5) * scale) as i32;
        let gap_mid = ((ox + geom.main_x + geom.main_w + BUBBLE_GAP * 0.5) * scale) as i32;
        let bub_cx = ((ox + geom.right.unwrap().cx) * scale) as i32;

        assert!(shapes.contains(pill_cx, cy));
        assert!(shapes.contains(bub_cx, cy));
        assert!(
            !shapes.contains(gap_mid, cy),
            "12 px (8 pt @ 150% DPI) gap must stay excluded"
        );
    }
}
