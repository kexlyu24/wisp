//! Pure Floating Island pill layout, adaptive right-first side-bubble state resolution,
//! collapsed hit-testing, and analytical anti-aliased multi-shape silhouette masking.
//! Kept Win32-free so every geometry and premultiplied-alpha invariant is unit-tested directly.

pub(crate) const ISLAND_TOP_GAP: f64 = 10.0;
pub(crate) const ISLAND_MINI_TOP_GAP: f64 = 0.0;
pub(crate) const BUBBLE_GAP: f64 = 8.0;
pub(crate) const BUBBLE_SIZE: f64 = 36.0;
pub(crate) const ISLAND_POMO_W: f64 = 204.0;
/// Tightest symmetric lyric inset while a side bubble is present, measured against the collapsed
/// chrome: artwork occupies `12..34 pt` and the waveform starts at `main_w - 30 pt`, so 44 pt keeps
/// the text clear of both (34 + 10 and 30 + 14 pt of breathing room).
pub(crate) const ISLAND_BUBBLE_SIDE_MARGIN: f64 = 44.0;
/// Widest collapsed lyric pill beside **one** notification bubble that still keeps the bubble's
/// click inside `NOTIF_W` (440 pt) once the panel expands: `main_w + BUBBLE_GAP + BUBBLE_SIZE <= 440`.
/// A second bubble costs another slot; `effective_lyric_cap` derives the real cap from the count.
pub(crate) const ISLAND_BUBBLE_MAX_LYRIC_W: f64 = 396.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BubbleKind {
    None,
    Music,
    Pomo,
    Notif,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum IslandCenterOverride {
    /// Automatic priority: Synced Lyrics > Pomodoro > Music > Clock.
    #[default]
    Auto,
    /// User clicked the Music bubble to swap Music/Lyrics into the center pill.
    PreferMusic,
    /// User clicked the Pomodoro bubble to swap Pomodoro into the center pill.
    PreferPomo,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct IslandSlots {
    pub center_pomo: bool,
    pub center_music: bool,
    pub right: BubbleKind,
    pub left: BubbleKind,
}

impl IslandSlots {
    /// Both bubble kinds in placement order (right first), including `None`.
    pub(crate) fn bubble_kinds(&self) -> impl Iterator<Item = BubbleKind> {
        [self.right, self.left].into_iter()
    }

    /// How many side bubbles are actually shown.
    pub(crate) fn bubble_count(&self) -> usize {
        self.bubble_kinds()
            .filter(|k| *k != BubbleKind::None)
            .count()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct BubbleCircle {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct IslandGeometry {
    pub total_w: f64,
    pub main_x: f64,
    pub main_w: f64,
    pub left: Option<BubbleCircle>,
    pub right: Option<BubbleCircle>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum IslandHit {
    MainPill,
    LeftBubble(BubbleKind),
    RightBubble(BubbleKind),
    Gap,
}

/// True when `paint()` should use the 4-corner floating Island silhouette rather than the
/// top-edge-attached Notch silhouette. Once Minimal mode tucks the Island sliver flush to `y = 0`,
/// it seamlessly adopts Classic Notch's sliver silhouette.
pub(crate) fn use_island_silhouette(is_island: bool, top_y_px: i32) -> bool {
    is_island && top_y_px > 0
}

/// True when a screen-space cursor `(px, py)` sits in the top gap directly above an open
/// Floating Island panel (e.g. right after hovering/clicking a Minimal sliver at `y = 0` as the
/// panel glides down to `ISLAND_TOP_GAP`).
pub(crate) fn cursor_in_top_bridge(
    px: i32,
    py: i32,
    win_left: i32,
    win_right: i32,
    top_y_px: i32,
    pad_px: i32,
) -> bool {
    py >= 0 && py <= top_y_px + pad_px && px >= win_left && px < win_right
}

/// Vertical screen offset (logical pt) from the top edge of the primary monitor.
/// Driven by the underdamped `island_t` spring so switching Notch ↔ Island glides with a subtle
/// overshoot bounce while never clipping above `y = 0`.
pub(crate) fn top_y(island_t: f64, mini_t: f64, progress: f64, notice_t: f64) -> f64 {
    if island_t <= 0.001 {
        return 0.0;
    }
    let mini = mini_t.clamp(0.0, 1.0);
    let open = progress.max(notice_t).clamp(0.0, 1.0);
    let base = ISLAND_TOP_GAP * island_t;
    let col_y = base + (ISLAND_MINI_TOP_GAP - base) * mini;
    (col_y + (base - col_y) * open).max(0.0)
}

/// Resolves which activity occupies the center pill and which secondary activities split into
/// circular side bubbles (always filling the right bubble first, then the left).
/// Default priority in Island mode is **Lyrics > Pomodoro > Music > Clock**: when synced lyrics
/// are active (`lyrics_priority = true`), Music/Lyrics takes the center pill and Pomodoro moves
/// into the right circular bubble; clicking the right bubble swaps via `center_override`.
pub(crate) fn resolve_island_slots(
    is_island: bool,
    collapsed_clean: bool,
    pomo_active: bool,
    media_playing: bool,
    notif_unread: bool,
    lyrics_priority: bool,
    center_override: IslandCenterOverride,
) -> IslandSlots {
    if !is_island {
        return IslandSlots {
            center_pomo: pomo_active,
            center_music: !pomo_active && media_playing,
            right: BubbleKind::None,
            left: BubbleKind::None,
        };
    }
    let prefer_music = match center_override {
        IslandCenterOverride::Auto => lyrics_priority,
        IslandCenterOverride::PreferMusic => true,
        IslandCenterOverride::PreferPomo => false,
    };
    let center_music = media_playing && (!pomo_active || prefer_music);
    let center_pomo = pomo_active && !center_music;
    if !collapsed_clean {
        return IslandSlots {
            center_pomo,
            center_music,
            right: BubbleKind::None,
            left: BubbleKind::None,
        };
    }
    let mut secondary = [BubbleKind::None; 2];
    let mut count = 0usize;
    if pomo_active && media_playing {
        secondary[count] = if center_music {
            BubbleKind::Pomo
        } else {
            BubbleKind::Music
        };
        count += 1;
    }
    if notif_unread {
        secondary[count] = BubbleKind::Notif;
    }
    IslandSlots {
        center_pomo,
        center_music,
        right: secondary[0],
        left: secondary[1],
    }
}

/// Caps collapsed synced-lyric width so that clicking the bubble which opens `TAB_NOTIF`
/// (`notif_w`, 440 pt) keeps the stationary cursor inside the expanded panel footprint. Only an
/// unread-notification bubble opens a panel; Music/Pomodoro bubbles swap the center pill in place,
/// so the pill may use the full lyric width beside them. Every bubble widens the window by
/// `BUBBLE_GAP + BUBBLE_SIZE`, so the cap subtracts the bubbles that are actually shown.
pub(crate) fn effective_lyric_cap(
    is_island: bool,
    bubble_count: usize,
    notif_bubble: bool,
    notif_w: f64,
    max_lyric_w: f64,
) -> f64 {
    if is_island && notif_bubble {
        let slots_w = bubble_count as f64 * (BUBBLE_GAP + BUBBLE_SIZE);
        max_lyric_w.min((notif_w - slots_w).max(0.0))
    } else {
        max_lyric_w
    }
}

/// Symmetric inset used on both sides of a collapsed lyric line. A side bubble lets the line use
/// the full pill, so the inset only has to clear the artwork and the waveform/timer.
pub(crate) fn collapsed_lyric_side(is_island: bool, has_bubble: bool, center_timer: bool) -> f64 {
    if is_island && has_bubble && !center_timer {
        ISLAND_BUBBLE_SIDE_MARGIN
    } else if center_timer {
        100.0
    } else {
        50.0
    }
}

/// Computes the combined Island window width, main pill horizontal bounds, and animated left/right
/// circular bubble centers in logical window coordinates.
pub(crate) fn compute_island_geometry(
    is_island: bool,
    main_w: f64,
    cur_h: f64,
    bubble_l_t: f64,
    bubble_r_t: f64,
    progress: f64,
    max_w: f64,
) -> IslandGeometry {
    if !is_island {
        let w = main_w.min(max_w);
        return IslandGeometry {
            total_w: w,
            main_x: 0.0,
            main_w: w,
            left: None,
            right: None,
        };
    }
    let collapse_scale = (1.0 - progress.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let bl_raw = bubble_l_t.clamp(0.0, 1.0);
    let br_raw = bubble_r_t.clamp(0.0, 1.0);
    let bl = bl_raw * collapse_scale;
    let br = br_raw * collapse_scale;
    let slot_ext = BUBBLE_GAP + BUBBLE_SIZE;
    let ext_l = slot_ext * bl;
    let ext_r = slot_ext * br;
    let clamped_main_w = main_w.min((max_w - ext_l - ext_r).max(0.0));
    let total_w = (ext_l + clamped_main_w + ext_r).min(max_w);
    let main_x = ext_l;
    // Keep retracting bubbles anchored vertically to the top collapsed strip so expanding the panel
    // downward never drops the bubble out from under a stationary cursor on click-to-open.
    let cy = (BUBBLE_SIZE * 0.5).min(cur_h * 0.5);
    let max_r = cy;

    let left = if bl > 0.01 {
        let r = max_r * (0.65 + 0.35 * bl_raw);
        let start_cx = main_x + max_r;
        let end_cx = max_r;
        Some(BubbleCircle {
            cx: start_cx + (end_cx - start_cx) * bl,
            cy,
            r,
        })
    } else {
        None
    };

    let right = if br > 0.01 {
        let r = max_r * (0.65 + 0.35 * br_raw);
        let start_cx = main_x + clamped_main_w - max_r;
        let end_cx = main_x + clamped_main_w + BUBBLE_GAP + max_r;
        Some(BubbleCircle {
            cx: start_cx + (end_cx - start_cx) * br,
            cy,
            r,
        })
    } else {
        None
    };

    IslandGeometry {
        total_w,
        main_x,
        main_w: clamped_main_w,
        left,
        right,
    }
}

/// Classifies a logical window pointer coordinate `(x, y)` in collapsed Island mode.
pub(crate) fn island_collapsed_hit(
    x: f64,
    y: f64,
    geom: IslandGeometry,
    bubble_l_t: f64,
    bubble_r_t: f64,
    left_kind: BubbleKind,
    right_kind: BubbleKind,
) -> IslandHit {
    if bubble_l_t > 0.2 && left_kind != BubbleKind::None {
        if let Some(c) = geom.left {
            if (x - c.cx).hypot(y - c.cy) <= c.r + 1.0 {
                return IslandHit::LeftBubble(left_kind);
            }
        }
    }
    if bubble_r_t > 0.2 && right_kind != BubbleKind::None {
        if let Some(c) = geom.right {
            if (x - c.cx).hypot(y - c.cy) <= c.r + 1.0 {
                return IslandHit::RightBubble(right_kind);
            }
        }
    }
    if x >= geom.main_x && x <= geom.main_x + geom.main_w {
        return IslandHit::MainPill;
    }
    IslandHit::Gap
}

/// Physical-pixel corner radius of the Island main pill across collapsed, notification, and
/// expanded states.
pub(crate) fn island_corner_radius(cur_h: f64, progress: f64, notice_t: f64, scale: f64) -> f64 {
    let p = progress.clamp(0.0, 1.0);
    let n = notice_t.clamp(0.0, 1.0);
    let collapsed_r = cur_h * 0.5;
    let notice_r = collapsed_r + (22.0 - collapsed_r) * n;
    let logical_r = notice_r + (26.0 - notice_r) * p;
    (logical_r * scale).min(cur_h * 0.5 * scale)
}

/// Physical-pixel `(top_radius, bottom_radius)` of the main pill, morphing smoothly from
/// Classic Notch (`island_t = 0`: flat top, `10..26 pt` bottom) to Floating Island
/// (`island_t = 1`: symmetric 4-corner pill/card).
pub(crate) fn island_corner_radii(
    cur_h: f64,
    progress: f64,
    notice_t: f64,
    island_t: f64,
    scale: f64,
) -> (f64, f64) {
    let main_r = island_corner_radius(cur_h, progress, notice_t, scale);
    let t = island_t.clamp(0.0, 1.0);
    let p = progress.clamp(0.0, 1.0);
    let notch_bot_r = ((10.0 + 16.0 * p) * scale).min(cur_h * 0.5 * scale);
    let top_r = main_r * t;
    let bot_r = notch_bot_r + (main_r - notch_bot_r) * t;
    (top_r, bot_r)
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn sdf_rounded_rect(
    px: f64,
    py: f64,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    r_top: f64,
    r_bot: f64,
) -> f64 {
    let hx = (x1 - x0) * 0.5;
    let hy = (y1 - y0) * 0.5;
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let rr = if py < cy { r_top } else { r_bot }.clamp(0.0, hx.min(hy));
    let qx = (px - cx).abs() - (hx - rr);
    let qy = (py - cy).abs() - (hy - rr);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rr
}

/// Horizontal bounds of the main pill at a physical-pixel y, matching the silhouette's arcs.
pub(crate) fn pill_row_inset(y: f64, height: f64, top: f64, bottom: f64) -> f64 {
    let (distance, radius) = if y < height / 2. {
        (y, top)
    } else {
        (height - y, bottom)
    };
    let depth = (radius - distance).max(0.);
    radius - (radius * radius - depth * depth).max(0.).sqrt()
}

/// Applies analytical anti-aliased multi-shape silhouette coverage (rounded main pill with
/// independent top/bottom radii for smooth Notch↔Island morphing, unioned with active circular
/// side bubbles) onto a premultiplied PARGB DIB slice.
/// Interior pixels are untouched; transparent gap pixels are cleared to `0x0000_0000`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_island_silhouette(
    pixels: &mut [u32],
    stride: usize,
    width: usize,
    height: usize,
    scale: f64,
    geom: IslandGeometry,
    top_radius_px: f64,
    bot_radius_px: f64,
) {
    if width == 0 || height == 0 || stride < width {
        return;
    }
    let x0 = geom.main_x * scale;
    let x1 = (geom.main_x + geom.main_w) * scale;
    let h_f = height as f64;
    let max_r = ((x1 - x0) * 0.5).min(h_f * 0.5);
    let r_top = top_radius_px.clamp(0.0, max_r);
    let r_bot = bot_radius_px.clamp(0.0, max_r);
    let r_max = r_top.max(r_bot);
    let left_px = geom.left.map(|c| (c.cx * scale, c.cy * scale, c.r * scale));
    let right_px = geom
        .right
        .map(|c| (c.cx * scale, c.cy * scale, c.r * scale));

    let inner_x0 = (x0 + r_max + 1.0).ceil().clamp(0.0, width as f64) as usize;
    let inner_x1 = (x1 - r_max - 1.0).floor().clamp(0.0, width as f64) as usize;
    let safe_x0 = (x0 + 1.0).ceil().clamp(0.0, width as f64) as usize;
    let safe_x1 = (x1 - 1.0).floor().clamp(0.0, width as f64) as usize;

    for y in 0..height {
        let py = y as f64 + 0.5;
        let row = &mut pixels[y * stride..y * stride + width];
        let in_mid_y = py >= r_top + 1.0 && py <= h_f - r_bot - 1.0;
        let (skip_l, skip_r) = if in_mid_y && safe_x0 < safe_x1 {
            (safe_x0, safe_x1)
        } else if !in_mid_y && inner_x0 < inner_x1 && py >= 1.0 && py <= h_f - 1.0 {
            (inner_x0, inner_x1)
        } else {
            (width, width)
        };

        let mut shade = |x: usize| {
            let px = x as f64 + 0.5;
            let mut d = sdf_rounded_rect(px, py, x0, 0.0, x1, h_f, r_top, r_bot);
            if let Some((cx, cy, cr)) = left_px {
                d = d.min((px - cx).hypot(py - cy) - cr);
            }
            if let Some((cx, cy, cr)) = right_px {
                d = d.min((px - cx).hypot(py - cy) - cr);
            }
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                row[x] = 0;
            } else if cov < 1.0 {
                let c = row[x];
                let a = (((c >> 24) & 255) as f64 * cov).round() as u32;
                let r_ch = ((((c >> 16) & 255) as f64 * cov).round() as u32).min(a);
                let g_ch = ((((c >> 8) & 255) as f64 * cov).round() as u32).min(a);
                let b_ch = (((c & 255) as f64 * cov).round() as u32).min(a);
                row[x] = (a << 24) | (r_ch << 16) | (g_ch << 8) | b_ch;
            }
        };

        if skip_l < skip_r {
            for x in 0..skip_l {
                shade(x);
            }
            for x in skip_r..width {
                shade(x);
            }
        } else {
            for x in 0..width {
                shade(x);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_y_interpolates_notch_island_and_minimal_states() {
        assert_eq!(top_y(0.0, 0.0, 0.0, 0.0), 0.0);
        assert_eq!(top_y(0.0, 1.0, 0.0, 0.0), 0.0);
        assert_eq!(top_y(0.0, 0.5, 1.0, 1.0), 0.0);

        assert!((top_y(1.0, 0.0, 0.0, 0.0) - ISLAND_TOP_GAP).abs() < 1e-9);
        assert!((top_y(0.5, 0.0, 0.0, 0.0) - ISLAND_TOP_GAP * 0.5).abs() < 1e-9);
        // Underdamped overshoot (>1.0) allows gentle bounce; negative clamps to 0.
        assert!((top_y(1.06, 0.0, 0.0, 0.0) - ISLAND_TOP_GAP * 1.06).abs() < 1e-9);
        assert_eq!(top_y(-0.05, 0.0, 0.0, 0.0), 0.0);
        assert!((top_y(1.0, 1.0, 0.0, 0.0) - 0.0).abs() < 1e-9);
        assert!((top_y(1.0, 1.0, 1.0, 0.0) - ISLAND_TOP_GAP).abs() < 1e-9);
        assert!((top_y(1.0, 1.0, 0.0, 1.0) - ISLAND_TOP_GAP).abs() < 1e-9);
        assert!(use_island_silhouette(true, 10));
        assert!(!use_island_silhouette(true, 0));
        assert!(!use_island_silhouette(false, 10));

        // Top-corner radius smoothly morphs 0 -> full pill as island_t goes 0 -> 1.
        let (tr0, br0) = island_corner_radii(36.0, 0.0, 0.0, 0.0, 1.0);
        assert_eq!(tr0, 0.0);
        assert!((br0 - 10.0).abs() < 1e-9);
        let (tr_mid, br_mid) = island_corner_radii(36.0, 0.0, 0.0, 0.5, 1.0);
        assert!((tr_mid - 9.0).abs() < 1e-9);
        assert!((br_mid - 14.0).abs() < 1e-9);
        let (tr1, br1) = island_corner_radii(36.0, 0.0, 0.0, 1.0, 1.0);
        assert!((tr1 - 18.0).abs() < 1e-9);
        assert!((br1 - 18.0).abs() < 1e-9);

        // Top bridge covers the 10 pt gap (+ small pad) directly above an open Island panel.
        assert!(cursor_in_top_bridge(960, 0, 730, 1190, 10, 4));
        assert!(cursor_in_top_bridge(960, 6, 730, 1190, 10, 4));
        assert!(cursor_in_top_bridge(960, 14, 730, 1190, 10, 4));
        assert!(!cursor_in_top_bridge(960, 15, 730, 1190, 10, 4));
        assert!(!cursor_in_top_bridge(729, 2, 730, 1190, 10, 4));
        assert!(!cursor_in_top_bridge(1190, 2, 730, 1190, 10, 4));
        assert!(!cursor_in_top_bridge(960, -1, 730, 1190, 10, 4));
    }

    #[test]
    fn resolve_island_slots_right_first_and_promotion() {
        let auto = IslandCenterOverride::Auto;
        // Classic Notch never spawns side bubbles.
        let notch = resolve_island_slots(false, true, true, true, true, true, auto);
        assert_eq!(notch.right, BubbleKind::None);
        assert_eq!(notch.left, BubbleKind::None);

        // 1) Idle + Unread Notif -> Right bubble = Notif
        let s1 = resolve_island_slots(true, true, false, false, true, false, auto);
        assert!(!s1.center_pomo && !s1.center_music);
        assert_eq!(s1.right, BubbleKind::Notif);
        assert_eq!(s1.left, BubbleKind::None);

        // 2) Music + Unread Notif -> Center Music, Right bubble = Notif
        let s2 = resolve_island_slots(true, true, false, true, true, false, auto);
        assert!(!s2.center_pomo && s2.center_music);
        assert_eq!(s2.right, BubbleKind::Notif);
        assert_eq!(s2.left, BubbleKind::None);

        // 3) Pomodoro (running or paused) + Unread Notif -> Center Pomo, Right bubble = Notif
        let s3 = resolve_island_slots(true, true, true, false, true, false, auto);
        assert!(s3.center_pomo && !s3.center_music);
        assert_eq!(s3.right, BubbleKind::Notif);
        assert_eq!(s3.left, BubbleKind::None);

        // 4) Pomodoro + Music (lyrics off) -> Center Pomo, Right bubble = Music
        let s4 = resolve_island_slots(true, true, true, true, false, false, auto);
        assert!(s4.center_pomo && !s4.center_music);
        assert_eq!(s4.right, BubbleKind::Music);
        assert_eq!(s4.left, BubbleKind::None);

        // 5) Pomodoro + Music (lyrics off) + Unread Notif -> Right = Music, Left = Notif
        let s5 = resolve_island_slots(true, true, true, true, true, false, auto);
        assert!(s5.center_pomo && !s5.center_music);
        assert_eq!(s5.right, BubbleKind::Music);
        assert_eq!(s5.left, BubbleKind::Notif);

        // 6) Pomodoro + Synced Lyrics active -> Lyrics wins center pill, Right = Pomo, Left = Notif
        let lyrics_prio = resolve_island_slots(true, true, true, true, true, true, auto);
        assert!(!lyrics_prio.center_pomo && lyrics_prio.center_music);
        assert_eq!(lyrics_prio.right, BubbleKind::Pomo);
        assert_eq!(lyrics_prio.left, BubbleKind::Notif);

        // 7) Clicking Pomo bubble overrides back to Pomodoro in center & Music in right bubble.
        let force_pomo = resolve_island_slots(
            true,
            true,
            true,
            true,
            true,
            true,
            IslandCenterOverride::PreferPomo,
        );
        assert!(force_pomo.center_pomo && !force_pomo.center_music);
        assert_eq!(force_pomo.right, BubbleKind::Music);
        assert_eq!(force_pomo.left, BubbleKind::Notif);

        // 8) Clicking Music bubble while lyrics off forces Music into center & Pomo into right bubble.
        let force_music = resolve_island_slots(
            true,
            true,
            true,
            true,
            true,
            false,
            IslandCenterOverride::PreferMusic,
        );
        assert!(!force_music.center_pomo && force_music.center_music);
        assert_eq!(force_music.right, BubbleKind::Pomo);
        assert_eq!(force_music.left, BubbleKind::Notif);

        // Promotion: when Music stops, Notif moves cleanly from Left to Right.
        let promoted = resolve_island_slots(
            true,
            true,
            true,
            false,
            true,
            false,
            IslandCenterOverride::PreferMusic,
        );
        assert!(promoted.center_pomo && !promoted.center_music);
        assert_eq!(promoted.right, BubbleKind::Notif);
        assert_eq!(promoted.left, BubbleKind::None);

        // Expanded / notice / minimal suppresses side bubbles.
        let suppressed = resolve_island_slots(true, false, true, true, true, true, auto);
        assert_eq!(suppressed.right, BubbleKind::None);
        assert_eq!(suppressed.left, BubbleKind::None);
    }

    #[test]
    fn geometry_hit_testing_and_lyric_cap() {
        // 0 bubbles
        let g0 = compute_island_geometry(true, 160.0, BUBBLE_SIZE, 0.0, 0.0, 0.0, 736.0);
        assert_eq!(g0.main_x, 0.0);
        assert_eq!(g0.total_w, 160.0);
        assert!(g0.left.is_none() && g0.right.is_none());

        // 1 bubble (right)
        let g1 = compute_island_geometry(true, 160.0, BUBBLE_SIZE, 0.0, 1.0, 0.0, 736.0);
        let cy = BUBBLE_SIZE * 0.5;
        let r_cx = 160.0 + BUBBLE_GAP + cy;
        assert_eq!(g1.main_x, 0.0);
        assert_eq!(g1.total_w, 160.0 + BUBBLE_GAP + BUBBLE_SIZE);
        assert!(g1.left.is_none() && g1.right.is_some());
        assert_eq!(
            island_collapsed_hit(80.0, cy, g1, 0.0, 1.0, BubbleKind::None, BubbleKind::Notif),
            IslandHit::MainPill
        );
        assert_eq!(
            island_collapsed_hit(
                160.0 + BUBBLE_GAP * 0.5,
                cy,
                g1,
                0.0,
                1.0,
                BubbleKind::None,
                BubbleKind::Notif
            ),
            IslandHit::Gap
        );
        assert_eq!(
            island_collapsed_hit(r_cx, cy, g1, 0.0, 1.0, BubbleKind::None, BubbleKind::Notif),
            IslandHit::RightBubble(BubbleKind::Notif)
        );

        // 2 bubbles (left + right)
        let g2 = compute_island_geometry(true, ISLAND_POMO_W, BUBBLE_SIZE, 1.0, 1.0, 0.0, 736.0);
        let slot = BUBBLE_GAP + BUBBLE_SIZE;
        assert_eq!(g2.main_x, slot);
        assert_eq!(g2.total_w, ISLAND_POMO_W + 2.0 * slot);
        assert_eq!(
            island_collapsed_hit(cy, cy, g2, 1.0, 1.0, BubbleKind::Notif, BubbleKind::Music),
            IslandHit::LeftBubble(BubbleKind::Notif)
        );
        assert_eq!(
            island_collapsed_hit(
                BUBBLE_SIZE + BUBBLE_GAP * 0.5,
                cy,
                g2,
                1.0,
                1.0,
                BubbleKind::Notif,
                BubbleKind::Music
            ),
            IslandHit::Gap
        );
        assert_eq!(
            island_collapsed_hit(
                slot + ISLAND_POMO_W * 0.5,
                cy,
                g2,
                1.0,
                1.0,
                BubbleKind::Notif,
                BubbleKind::Music
            ),
            IslandHit::MainPill
        );
        assert_eq!(
            island_collapsed_hit(
                slot + ISLAND_POMO_W + BUBBLE_GAP * 0.5,
                cy,
                g2,
                1.0,
                1.0,
                BubbleKind::Notif,
                BubbleKind::Music
            ),
            IslandHit::Gap
        );
        assert_eq!(
            island_collapsed_hit(
                slot + ISLAND_POMO_W + BUBBLE_GAP + cy,
                cy,
                g2,
                1.0,
                1.0,
                BubbleKind::Notif,
                BubbleKind::Music
            ),
            IslandHit::RightBubble(BubbleKind::Music)
        );

        // Lyric width cap keeps a notification bubble inside NOTIF_W (440 pt)
        assert_eq!(
            effective_lyric_cap(true, 1, true, 440.0, 620.0),
            ISLAND_BUBBLE_MAX_LYRIC_W
        );
        assert!(ISLAND_BUBBLE_MAX_LYRIC_W + BUBBLE_GAP + BUBBLE_SIZE <= 440.0);
        // The cap is the widest value that still fits: one more point would overflow.
        assert!(ISLAND_BUBBLE_MAX_LYRIC_W + 1.0 + BUBBLE_GAP + BUBBLE_SIZE > 440.0);
        // A second bubble costs another slot, so the pill has to give that width back.
        let two_bubbles = effective_lyric_cap(true, 2, true, 440.0, 620.0);
        assert_eq!(two_bubbles, 440.0 - 2.0 * (BUBBLE_GAP + BUBBLE_SIZE));
        assert!(two_bubbles + 2.0 * (BUBBLE_GAP + BUBBLE_SIZE) <= 440.0);
        // Music/Pomodoro bubbles swap the center pill in place and open no panel, so they must not
        // narrow the lyric line at all.
        assert_eq!(effective_lyric_cap(true, 1, false, 440.0, 620.0), 620.0);
        assert_eq!(effective_lyric_cap(true, 2, false, 440.0, 620.0), 620.0);
        assert_eq!(effective_lyric_cap(true, 0, false, 440.0, 620.0), 620.0);
        assert_eq!(effective_lyric_cap(false, 1, true, 440.0, 620.0), 620.0);

        // Collapsed lyric inset: a side bubble tightens the symmetric margin so the pill can use
        // its width, while the timer ring keeps the wide inset.
        assert_eq!(
            collapsed_lyric_side(true, true, false),
            ISLAND_BUBBLE_SIDE_MARGIN
        );
        assert_eq!(collapsed_lyric_side(true, true, true), 100.0);
        assert_eq!(collapsed_lyric_side(true, false, false), 50.0);
        assert_eq!(collapsed_lyric_side(false, true, false), 50.0);
        // The tightened inset must still clear the collapsed artwork (12..34 pt) and the waveform
        // (starting at main_w - 30 pt): CAPTION_ART_RIGHT / CAPTION_WAVE_CLEAR mirror main.rs.
        const CAPTION_ART_RIGHT: f64 = 12.0 + 22.0;
        const CAPTION_WAVE_CLEAR: f64 = 30.0;
        assert!(ISLAND_BUBBLE_SIDE_MARGIN > CAPTION_ART_RIGHT);
        assert!(ISLAND_BUBBLE_SIDE_MARGIN > CAPTION_WAVE_CLEAR);
        // ...and must stay narrower than the default inset it replaces.
        assert!(ISLAND_BUBBLE_SIDE_MARGIN < 50.0);

        // Slots helpers drive the lyric cap: right fills first, so two bubbles is the max.
        let both = resolve_island_slots(
            true,
            true,
            true,
            true,
            true,
            false,
            IslandCenterOverride::Auto,
        );
        assert_eq!(both.bubble_count(), 2);
        assert_eq!(
            both.bubble_kinds().collect::<Vec<_>>(),
            vec![BubbleKind::Music, BubbleKind::Notif]
        );
        assert_eq!(
            resolve_island_slots(
                true,
                true,
                false,
                true,
                false,
                false,
                IslandCenterOverride::Auto
            )
            .bubble_count(),
            0
        );

        // Corner radii: full semicircle collapsed (15 pt), 22 pt notice, 26 pt expanded.
        assert!(
            (island_corner_radius(BUBBLE_SIZE, 0.0, 0.0, 1.0) - BUBBLE_SIZE * 0.5).abs() < 1e-9
        );
        assert!((island_corner_radius(82.0, 0.0, 1.0, 1.0) - 22.0).abs() < 1e-9);
        assert!((island_corner_radius(196.0, 1.0, 0.0, 1.0) - 26.0).abs() < 1e-9);
        assert!((island_corner_radius(6.0, 0.0, 0.0, 1.0) - 3.0).abs() < 1e-9);

        // Expanding collapses side extensions to 0.
        let g_exp = compute_island_geometry(true, 460.0, 196.0, 1.0, 1.0, 1.0, 736.0);
        assert_eq!(g_exp.main_x, 0.0);
        assert_eq!(g_exp.total_w, 460.0);
        assert!(g_exp.left.is_none() && g_exp.right.is_none());
    }

    #[test]
    fn silhouette_preserves_premultiplied_alpha_clears_gaps_and_rounds_four_corners() {
        let g1 = compute_island_geometry(true, 100.0, BUBBLE_SIZE, 0.0, 1.0, 0.0, 736.0);
        let (w, h) = (g1.total_w.round() as usize, BUBBLE_SIZE as usize);
        let cy = h / 2;
        let gap_x = 100 + (BUBBLE_GAP as usize) / 2;
        let b_cx = (100.0 + BUBBLE_GAP + BUBBLE_SIZE * 0.5) as usize;
        let b_left = (100.0 + BUBBLE_GAP) as usize;
        let mut pixels = vec![0xff00_0000u32; w * h];
        pixels[cy * w + gap_x] = crate::liquid_glass::edge_pixel(0xff22_2222, None, 0.5, 1., 1.);
        apply_island_silhouette(
            &mut pixels,
            w,
            w,
            h,
            1.0,
            g1,
            BUBBLE_SIZE * 0.5,
            BUBBLE_SIZE * 0.5,
        );
        // Rounded top corners (no concave shoulders), opaque pill interior, transparent gap, opaque bubble.
        assert_eq!(pixels[0] >> 24, 0);
        assert_eq!(pixels[99] >> 24, 0);
        assert_eq!(pixels[cy * w + 50], 0xff00_0000);
        assert_eq!(pixels[cy * w + gap_x], 0x0000_0000);
        assert_eq!(pixels[cy * w + b_cx], 0xff00_0000);
        assert_eq!(pixels[b_left] >> 24, 0);

        // Expanded translucent Frost (premultiplied 80% alpha) preserves interior alpha & PARGB invariant.
        let g_exp = compute_island_geometry(true, 120.0, 80.0, 0.0, 0.0, 1.0, 736.0);
        let (ew, eh) = (120usize, 80usize);
        let frost_px = 0xcc0b_0c0eu32;
        let mut exp_pixels = vec![frost_px; ew * eh];
        apply_island_silhouette(&mut exp_pixels, ew, ew, eh, 1.0, g_exp, 26.0, 26.0);
        assert_eq!(exp_pixels[40 * ew + 60], frost_px);
        assert_eq!(exp_pixels[0], 0);
        assert_eq!(exp_pixels[ew - 1], 0);
        assert_eq!(exp_pixels[(eh - 1) * ew], 0);
        assert_eq!(exp_pixels[(eh - 1) * ew + ew - 1], 0);
        for &p in &exp_pixels {
            let (a, r, g, b) = ((p >> 24) & 255, (p >> 16) & 255, (p >> 8) & 255, p & 255);
            assert!(r <= a && g <= a && b <= a, "invalid PARGB pixel {p:#010x}");
        }
    }

    #[test]
    fn clicking_right_bubble_beside_lyrics_keeps_cursor_opaque_across_expansion() {
        // Stationary screen cursor at the center of the collapsed right bubble beside 350 pt lyrics:
        // Collapsed: main_w = 350, total_w = 394 -> bubble center at screen_x = +179, y = 18.
        let g0 = compute_island_geometry(
            true,
            ISLAND_BUBBLE_MAX_LYRIC_W,
            BUBBLE_SIZE,
            0.0,
            1.0,
            0.0,
            736.0,
        );
        let b0 = g0.right.expect("right bubble present at progress=0");
        let cursor_screen_x = b0.cx - g0.total_w * 0.5;
        let cursor_y = b0.cy as usize;

        for step in 0..=20 {
            let p = step as f64 / 20.0;
            let main_w = ISLAND_BUBBLE_MAX_LYRIC_W + (440.0 - ISLAND_BUBBLE_MAX_LYRIC_W) * p;
            let cur_h = BUBBLE_SIZE + (246.0 - BUBBLE_SIZE) * p;
            let g = compute_island_geometry(true, main_w, cur_h, 0.0, 1.0, p, 736.0);
            let w = g.total_w.round() as usize;
            let h = cur_h.round() as usize;
            let mut pixels = vec![0xff00_0000u32; w * h];
            let r_px = island_corner_radius(cur_h, p, 0.0, 1.0);
            apply_island_silhouette(&mut pixels, w, w, h, 1.0, g, r_px, r_px);

            let local_x = (cursor_screen_x + g.total_w * 0.5).floor() as isize;
            assert!(
                local_x >= 0 && (local_x as usize) < w,
                "cursor fell outside window width at p={p}: local_x={local_x}, w={w}"
            );
            let alpha = pixels[cursor_y * w + local_x as usize] >> 24;
            assert!(
                alpha > 0,
                "cursor dropped into alpha=0 hole at p={p} (local_x={local_x}, y={cursor_y}, main_w={main_w}, total_w={})",
                g.total_w
            );
        }
    }
}
