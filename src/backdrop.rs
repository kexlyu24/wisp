//! Desktop glass backdrop capture (Magnification API), frost/Liquid Glass blur, and custom background worker.

use crate::*;

/// Background colour of a style: Frost dark glass, Aura tinted by the artwork, Slate charcoal,
/// OLED black (also the fallback for Image).
pub(crate) fn style_rgb(style: u32, tint: u32) -> (u32, u32, u32) {
    match style {
        1 => {
            let mix = |t: u32, base: u32| (t * 22 + base * 78) / 100;
            (
                mix((tint >> 16) & 255, 14),
                mix((tint >> 8) & 255, 15),
                mix(tint & 255, 18),
            )
        }
        0 => (14, 15, 18),
        2 => (26, 27, 30),
        settings::BG_STYLE_LIQUID_GLASS => (19, 20, 24),
        _ => (0, 0, 0),
    }
}
pub(crate) const BACKDROP_ACTIVE_MS: u64 = 28;
pub(crate) const BACKDROP_MOTION_MS: u64 = 66;
pub(crate) const BACKDROP_IDLE_MS: u64 = 250;
pub(crate) const BACKDROP_ACTIVE_HOLD_MS: u64 = 600;
pub(crate) const MW_FILTERMODE_EXCLUDE: u32 = 0;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct MagImageHeader {
    pub(crate) width: u32,
    pub(crate) height: u32,
    #[allow(dead_code)]
    pub(crate) format: Guid,
    pub(crate) stride: u32,
    pub(crate) offset: u32,
    pub(crate) cb_size: usize,
}

pub(crate) type MagImageScalingCallback = Option<
    unsafe extern "system" fn(
        hwnd: Hwnd,
        srcdata: *mut c_void,
        srcheader: MagImageHeader,
        destdata: *mut c_void,
        destheader: MagImageHeader,
        unclipped: Rect,
        clipped: Rect,
        dirty: Handle,
    ) -> i32,
>;

pub(crate) struct MagApi {
    pub(crate) init: unsafe extern "system" fn() -> i32,
    pub(crate) uninit: unsafe extern "system" fn() -> i32,
    pub(crate) set_source: unsafe extern "system" fn(Hwnd, Rect) -> i32,
    pub(crate) set_filter_list: unsafe extern "system" fn(Hwnd, u32, i32, *mut Hwnd) -> i32,
    pub(crate) set_scaling_callback:
        unsafe extern "system" fn(Hwnd, MagImageScalingCallback) -> i32,
}

impl MagApi {
    pub(crate) unsafe fn load() -> Option<Self> {
        let module = LoadLibraryW(wide("Magnification.dll").as_ptr());
        if module.is_null() {
            return None;
        }
        let load = |name: &[u8]| -> Option<*mut c_void> {
            let addr = GetProcAddress(module, name.as_ptr());
            if addr.is_null() {
                None
            } else {
                Some(addr)
            }
        };
        Some(Self {
            init: std::mem::transmute(load(b"MagInitialize\0")?),
            uninit: std::mem::transmute(load(b"MagUninitialize\0")?),
            set_source: std::mem::transmute(load(b"MagSetWindowSource\0")?),
            set_filter_list: std::mem::transmute(load(b"MagSetWindowFilterList\0")?),
            set_scaling_callback: std::mem::transmute(load(b"MagSetImageScalingCallback\0")?),
        })
    }
}

/// Copies top-down 32-bit BGRA rows from a Magnification API callback buffer into `dst` (`dst_w × dst_h`),
/// honoring `stride` and `offset` while clamping edges if the captured region is clipped smaller.
pub(crate) fn copy_mag_frame(
    dst: &mut Vec<u32>,
    dst_w: usize,
    dst_h: usize,
    src: &[u8],
    src_w: usize,
    src_h: usize,
    stride: usize,
    offset: usize,
) -> bool {
    if dst_w == 0 || dst_h == 0 || src_w == 0 || src_h == 0 {
        return false;
    }
    let copy_w = src_w.min(dst_w);
    let copy_h = src_h.min(dst_h);
    let row_bytes = copy_w.saturating_mul(4);
    if stride < row_bytes {
        return false;
    }
    let needed = offset
        .saturating_add((copy_h - 1).saturating_mul(stride))
        .saturating_add(row_bytes);
    if needed > src.len() {
        return false;
    }
    dst.resize(dst_w * dst_h, 0xff00_0000);
    for y in 0..copy_h {
        let row_off = offset + y * stride;
        let row_src = &src[row_off..row_off + row_bytes];
        let row_dst = &mut dst[y * dst_w..y * dst_w + dst_w];
        for (x, chunk) in row_src.chunks_exact(4).enumerate() {
            row_dst[x] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], 0xff]);
        }
        if copy_w < dst_w {
            let edge = row_dst[copy_w - 1];
            row_dst[copy_w..].fill(edge);
        }
    }
    if copy_h < dst_h {
        let (filled, rest) = dst.split_at_mut(copy_h * dst_w);
        let last_row = &filled[(copy_h - 1) * dst_w..copy_h * dst_w];
        for y in 0..(dst_h - copy_h) {
            rest[y * dst_w..(y + 1) * dst_w].copy_from_slice(last_row);
        }
    }
    true
}

pub(crate) struct MagCaptureCtx {
    pub(crate) out: Vec<u32>,
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) got_frame: bool,
}

thread_local! {
    static MAG_CAPTURE_CTX: std::cell::Cell<*mut MagCaptureCtx> = const { std::cell::Cell::new(null_mut()) };
}

pub(crate) struct MagCtxGuard;
impl Drop for MagCtxGuard {
    fn drop(&mut self) {
        MAG_CAPTURE_CTX.with(|c| c.set(null_mut()));
    }
}

unsafe extern "system" fn mag_scaling_callback(
    _hwnd: Hwnd,
    srcdata: *mut c_void,
    srcheader: MagImageHeader,
    _destdata: *mut c_void,
    _destheader: MagImageHeader,
    _unclipped: Rect,
    _clipped: Rect,
    _dirty: Handle,
) -> i32 {
    let ptr = MAG_CAPTURE_CTX.with(|c| c.get());
    if ptr.is_null() || srcdata.is_null() {
        return 0;
    }
    let ctx = &mut *ptr;
    let src_w = srcheader.width as usize;
    let src_h = srcheader.height as usize;
    let stride = srcheader.stride as usize;
    let offset = srcheader.offset as usize;
    let min_len = if src_h == 0 {
        0
    } else {
        offset
            .saturating_add((src_h - 1).saturating_mul(stride))
            .saturating_add(src_w.saturating_mul(4))
    };
    let buf_len = if srcheader.cb_size != 0 {
        srcheader.cb_size
    } else {
        min_len
    };
    if buf_len < min_len || buf_len == 0 {
        return 0;
    }
    let src = std::slice::from_raw_parts(srcdata as *const u8, buf_len);
    if copy_mag_frame(
        &mut ctx.out,
        ctx.w,
        ctx.h,
        src,
        src_w,
        src_h,
        stride,
        offset,
    ) {
        ctx.got_frame = true;
        1
    } else {
        0
    }
}

/// Captures desktop pixels behind Wisp using the Windows Magnification API (`Magnification.dll`)
/// with `MagSetWindowFilterList(MW_FILTERMODE_EXCLUDE)` so Wisp's layered notch window is omitted
/// from the capture (preventing self-capture ghosting while keeping screenshots working).
pub(crate) struct MagnifierGrabber {
    pub(crate) api: Option<MagApi>,
    pub(crate) initialized: bool,
    pub(crate) failed: bool,
    pub(crate) host_hwnd: Hwnd,
    pub(crate) mag_hwnd: Hwnd,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) excluded: Hwnd,
    pub(crate) ctx: MagCaptureCtx,
}

impl MagnifierGrabber {
    pub(crate) fn new() -> Self {
        Self {
            api: None,
            initialized: false,
            failed: false,
            host_hwnd: null_mut(),
            mag_hwnd: null_mut(),
            w: 0,
            h: 0,
            excluded: null_mut(),
            ctx: MagCaptureCtx {
                out: Vec::new(),
                w: 0,
                h: 0,
                got_frame: false,
            },
        }
    }
    pub(crate) unsafe fn ensure_init(&mut self, w: i32, h: i32) -> bool {
        if self.failed {
            return false;
        }
        if !self.mag_hwnd.is_null() {
            if self.w != w || self.h != h {
                SetWindowPos(
                    self.host_hwnd,
                    null_mut(),
                    0,
                    0,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE,
                );
                SetWindowPos(
                    self.mag_hwnd,
                    null_mut(),
                    0,
                    0,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE,
                );
                self.w = w;
                self.h = h;
            }
            return true;
        }
        let Some(api) = MagApi::load() else {
            self.failed = true;
            diagnostics::info(
                "backdrop",
                "Magnification.dll unavailable; using native translucent backdrop",
            );
            return false;
        };
        if (api.init)() == 0 {
            self.failed = true;
            diagnostics::info(
                "backdrop",
                "MagInitialize failed; using native translucent backdrop",
            );
            return false;
        }
        self.initialized = true;
        let instance = GetModuleHandleW(std::ptr::null());
        let host_hwnd = CreateWindowExW(
            0x0800_0000 | 0x80000 | 0x80 | WS_EX_TRANSPARENT,
            wide("STATIC").as_ptr(),
            wide("WispMagHost").as_ptr(),
            0x8000_0000,
            0,
            0,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if host_hwnd.is_null() {
            self.api = Some(api);
            self.fail_and_cleanup("Magnifier host window creation failed");
            return false;
        }
        ShowWindow(host_hwnd, 0);
        let mag_hwnd = CreateWindowExW(
            0,
            wide("Magnifier").as_ptr(),
            wide("WispMag").as_ptr(),
            0x4000_0000 | 0x1000_0000,
            0,
            0,
            w,
            h,
            host_hwnd,
            null_mut(),
            instance,
            null_mut(),
        );
        if mag_hwnd.is_null() {
            self.host_hwnd = host_hwnd;
            self.api = Some(api);
            self.fail_and_cleanup("WC_MAGNIFIER creation failed");
            return false;
        }
        if (api.set_scaling_callback)(mag_hwnd, Some(mag_scaling_callback)) == 0 {
            self.host_hwnd = host_hwnd;
            self.mag_hwnd = mag_hwnd;
            self.api = Some(api);
            self.fail_and_cleanup("MagSetImageScalingCallback failed");
            return false;
        }
        self.api = Some(api);
        self.host_hwnd = host_hwnd;
        self.mag_hwnd = mag_hwnd;
        self.w = w;
        self.h = h;
        true
    }
    pub(crate) unsafe fn fail_and_cleanup(&mut self, reason: &str) {
        self.failed = true;
        diagnostics::info(
            "backdrop",
            &format!("{reason}; using native translucent backdrop"),
        );
        self.cleanup();
    }
    pub(crate) unsafe fn cleanup(&mut self) {
        if !self.mag_hwnd.is_null() {
            DestroyWindow(self.mag_hwnd);
            self.mag_hwnd = null_mut();
        }
        if !self.host_hwnd.is_null() {
            DestroyWindow(self.host_hwnd);
            self.host_hwnd = null_mut();
        }
        if self.initialized {
            if let Some(api) = &self.api {
                (api.uninit)();
            }
            self.initialized = false;
        }
        self.excluded = null_mut();
        self.w = 0;
        self.h = 0;
    }
    pub(crate) unsafe fn grab(&mut self, area: Rect, exclude_hwnd: Hwnd) -> Option<&[u32]> {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        if w <= 0 || h <= 0 || exclude_hwnd.is_null() {
            return None;
        }
        if !self.ensure_init(w, h) {
            return None;
        }
        let api = self.api.as_ref()?;
        if self.excluded != exclude_hwnd {
            let mut list = [exclude_hwnd];
            if (api.set_filter_list)(self.mag_hwnd, MW_FILTERMODE_EXCLUDE, 1, list.as_mut_ptr())
                == 0
            {
                self.fail_and_cleanup("MagSetWindowFilterList failed");
                return None;
            }
            self.excluded = exclude_hwnd;
        }
        self.ctx.w = w as usize;
        self.ctx.h = h as usize;
        self.ctx.got_frame = false;
        let ctx_ptr = &mut self.ctx as *mut MagCaptureCtx;
        MAG_CAPTURE_CTX.with(|c| c.set(ctx_ptr));
        let _guard = MagCtxGuard;
        let ok = (api.set_source)(self.mag_hwnd, area) != 0;
        drop(_guard);
        if ok && self.ctx.got_frame && self.ctx.out.len() == (w * h) as usize {
            Some(&self.ctx.out)
        } else {
            None
        }
    }
}

impl Drop for MagnifierGrabber {
    fn drop(&mut self) {
        unsafe {
            self.cleanup();
        }
    }
}

/// Visual theme reveal (`0.0..=1.0`):
/// - For **Liquid Glass**, applies to the collapsed Classic Notch / Floating Island (plus side
///   bubbles), notification toasts, and expanded panel, fading down smoothly only when shrunk to
///   the 120×6 Minimal sliver (`mini_t -> 1`) so the tiny bezel sliver never glares.
/// - For all other styles, keeps the closed notch pure black and fades in with `progress`.
pub(crate) fn bg_theme_reveal(bg_style: u32, progress: f64, notice_t: f64, mini_t: f64) -> f64 {
    let p = progress.clamp(0., 1.);
    if bg_style == settings::BG_STYLE_LIQUID_GLASS {
        (1.0 - mini_t.clamp(0., 1.))
            .max(p)
            .max(notice_t.clamp(0., 1.))
    } else {
        p
    }
}

/// Physical capture height for `BackdropWorker`: kept fixed at full `DIB_H` so `WC_MAGNIFIER`
/// never resizes mid-expand (resizing the magnifier window makes the first `MagSetWindowSource`
/// drop a frame and flash unblurred glass for 250 ms). Static frames short-circuit before blurring.
pub(crate) fn backdrop_capture_height(_progress: f64, scale: f64) -> usize {
    ((DIB_H * scale).ceil() as usize).max(16)
}

/// Desktop glass styles below full opacity use the real backdrop when capture is available.
pub(crate) fn needs_backdrop_capture(
    smoke: bool,
    bg_style: u32,
    bg_opacity: u32,
    bg_blur: u32,
) -> bool {
    !smoke
        && settings::is_desktop_glass_style(bg_style)
        && bg_opacity < 100
        && settings::effective_bg_blur(bg_style, bg_blur) > 0
}

/// Premultiplied BGRA pixel for native DWM translucency while frosted capture is warming up or unavailable.
/// Closed notch (`progress = 0`) stays opaque pure black (`0xff00_0000`) and smoothly fades in both
/// style tint and translucency.
pub(crate) fn translucent_bg_pixel(bg_rgb: (u32, u32, u32), opacity: u32, progress: f64) -> u32 {
    let k = (progress.clamp(0., 1.) * 256.) as u32;
    let target_a = opacity.clamp(50, 100) * 255 / 100;
    let a = if k >= 256 {
        target_a
    } else {
        255 - (((255 - target_a) * k) >> 8)
    };
    let r_straight = if k >= 256 {
        bg_rgb.0
    } else {
        (bg_rgb.0 * k) >> 8
    };
    let g_straight = if k >= 256 {
        bg_rgb.1
    } else {
        (bg_rgb.1 * k) >> 8
    };
    let b_straight = if k >= 256 {
        bg_rgb.2
    } else {
        (bg_rgb.2 * k) >> 8
    };
    let r = (r_straight * a + 127) / 255;
    let g = (g_straight * a + 127) / 255;
    let b = (b_straight * a + 127) / 255;
    (a << 24) | (r << 16) | (g << 8) | b
}

/// Decides what `BackdropWorker` should do on this tick:
/// - `Some(true)`: capture a fresh screen frame + run `frost_into()`
/// - `Some(false)`: reuse the cached screen capture and only re-run `frost_into()` (zero capture call)
/// - `None`: skip this tick (don't contend with DWM during resize springs or between refresh ticks)
pub(crate) fn backdrop_capture_action(
    has_frame: bool,
    params_dirty: bool,
    resizing: bool,
    in_motion: bool,
    active: bool,
    elapsed_ms: Option<u64>,
) -> Option<bool> {
    if !has_frame {
        if params_dirty || elapsed_ms.map_or(true, |ms| ms >= BACKDROP_IDLE_MS) {
            return Some(true);
        }
        return None;
    }
    let interval = if active {
        BACKDROP_ACTIVE_MS
    } else if in_motion {
        BACKDROP_MOTION_MS
    } else {
        BACKDROP_IDLE_MS
    };
    let stale = elapsed_ms.map_or(true, |ms| ms >= interval);
    if params_dirty {
        return Some(stale && !resizing);
    }
    if resizing || !stale {
        return None;
    }
    Some(true)
}

pub(crate) fn backdrop_capture_origin_changed(last_y0: i32, y0: i32) -> bool {
    last_y0 != y0
}

pub(crate) struct BackdropFrame {
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) glass: Vec<u32>,
    /// Half-size (`w / 2` × `h / 2`), clearer image that the Liquid Glass bevel refracts.
    /// `None` for Frost/Aura/Slate so other themes pay zero extra memory or CPU cost.
    pub(crate) rim_raw: Option<Vec<u32>>,
}
impl BackdropFrame {
    /// Replaces the first rows with newer ones. Returns whether anything changed.
    pub(crate) fn update_top(&mut self, glass: &[u32], rim: &[u32]) -> bool {
        let mut changed = false;
        for (old, new) in [(Some(&mut self.glass), glass), (self.rim_raw.as_mut(), rim)] {
            if let Some(old) = old.and_then(|v| v.get_mut(..new.len())) {
                if old != new {
                    old.copy_from_slice(new);
                    changed = true;
                }
            }
        }
        changed
    }
}

/// The part of a capture that shows on screen now: columns `x0..x1` of rows `0..y1`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BackdropView {
    pub(crate) x0: usize,
    pub(crate) x1: usize,
    pub(crate) y1: usize,
}
impl BackdropView {
    /// Behind a `win_w`×`win_h` window centered on a `w`×`h` capture, and `reach` px around it.
    pub(crate) fn behind(win_w: usize, win_h: usize, reach: usize, w: usize, h: usize) -> Self {
        let half = win_w / 2 + 1 + reach;
        Self {
            x0: (w / 2).saturating_sub(half),
            x1: (w / 2 + half).min(w),
            y1: (win_h + reach).min(h),
        }
    }
    pub(crate) fn contains(self, other: Self) -> bool {
        self.x0 <= other.x0 && self.x1 >= other.x1 && self.y1 >= other.y1
    }
    /// Whether two captures of width `w` differ inside this part.
    pub(crate) fn differs(self, a: &[u32], b: &[u32], w: usize) -> bool {
        a.chunks_exact(w)
            .zip(b.chunks_exact(w))
            .take(self.y1)
            .any(|(a, b)| a[self.x0..self.x1] != b[self.x0..self.x1])
    }
}

pub(crate) type FrostKey = (usize, usize, u32, (u32, u32, u32), u32, bool, u32);

/// Clears stale cached capture and published backdrop after a failed screen capture attempt.
/// Returns `true` if a previously published frame was dropped and the UI should repaint the fallback.
pub(crate) fn clear_stale_backdrop(
    last_shot: &mut Vec<u32>,
    last_dims: &mut (usize, usize),
    last_y0: &mut i32,
    last_frost_key: &mut Option<FrostKey>,
    out: &std::sync::Mutex<Option<BackdropFrame>>,
) -> bool {
    last_shot.clear();
    *last_dims = (0, 0);
    *last_y0 = i32::MIN;
    *last_frost_key = None;
    out.lock().ok().is_some_and(|mut b| b.take().is_some())
}

pub(crate) struct BackdropJob {
    pub(crate) exclude_hwnd: usize,
    pub(crate) x0: i32,
    pub(crate) y0: i32,
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) blur: u32,
    pub(crate) color: (u32, u32, u32),
    pub(crate) alpha: u32,
    pub(crate) opacity: u32,
    pub(crate) liquid_glass: bool,
    pub(crate) seen: BackdropView,
    pub(crate) capture_screen: bool,
    pub(crate) force_output: bool,
    pub(crate) wake_on_ready: bool,
}
pub(crate) struct BackdropWorker {
    pub(crate) tx: std::sync::mpsc::Sender<BackdropJob>,
}
impl BackdropWorker {
    pub(crate) fn start(
        out: std::sync::Arc<std::sync::Mutex<Option<BackdropFrame>>>,
        busy: std::sync::Arc<std::sync::atomic::AtomicBool>,
        ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
        wake: std::sync::Arc<WakeEvent>,
    ) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<BackdropJob>();
        std::thread::Builder::new()
            .name("wisp-backdrop".into())
            .spawn(move || unsafe {
                let mut grabber = MagnifierGrabber::new();
                let mut last_shot: Vec<u32> = Vec::new();
                let mut last_dims: (usize, usize) = (0, 0);
                let mut last_y0: i32 = i32::MIN;
                let mut last_frost_key: Option<FrostKey> = None;
                let mut scratch_glass: Vec<u32> = Vec::new();
                let mut scratch = GlassScratch::default();
                let mut scratch_rim_raw: Vec<u32> = Vec::new();
                let mut scratch_small: Vec<[f32; 3]> = Vec::new();
                let mut scratch_line: Vec<[f32; 3]> = Vec::new();
                let mut scratch_x_lut: Vec<(usize, usize, f32)> = Vec::new();
                let mut logged_no_frame = false;
                let mut consecutive_misses: u8 = 0;
                // The part of the published frame that is current, when the rest is not.
                let mut current: Option<BackdropView> = None;
                while let Ok(mut job) = rx.recv() {
                    let mut need_capture = job.capture_screen;
                    let mut force_output = job.force_output;
                    let mut wake_on_ready = job.wake_on_ready;
                    while let Ok(newer) = rx.try_recv() {
                        need_capture |= newer.capture_screen;
                        force_output |= newer.force_output;
                        wake_on_ready |= newer.wake_on_ready;
                        job = newer;
                    }
                    let dims = (job.w, job.h);
                    let origin_changed = backdrop_capture_origin_changed(last_y0, job.y0);
                    let mut shot_changed = current.is_some_and(|view| !view.contains(job.seen));
                    if need_capture
                        || origin_changed
                        || last_dims != dims
                        || last_shot.len() != job.w * job.h
                    {
                        let area = Rect {
                            left: job.x0,
                            top: job.y0,
                            right: job.x0 + job.w as i32,
                            bottom: job.y0 + job.h as i32,
                        };
                        if let Some(shot) = grabber
                            .grab(area, job.exclude_hwnd as Hwnd)
                            .filter(|s| s.len() == job.w * job.h)
                        {
                            consecutive_misses = 0;
                            if origin_changed || last_dims != dims || last_shot.as_slice() != shot {
                                if origin_changed
                                    || last_dims != dims
                                    || job.seen.differs(&last_shot, shot, job.w)
                                {
                                    shot_changed = true;
                                } else {
                                    current = Some(job.seen);
                                }
                                last_shot.clear();
                                last_shot.extend_from_slice(shot);
                                last_dims = dims;
                                last_y0 = job.y0;
                            }
                        } else {
                            consecutive_misses = consecutive_misses.saturating_add(1);
                            if !grabber.failed && !logged_no_frame && consecutive_misses >= 2 {
                                logged_no_frame = true;
                                diagnostics::info(
                                    "backdrop",
                                    "Magnifier capture returned no frame; using native translucent backdrop",
                                );
                            }
                            if (grabber.failed || consecutive_misses >= 2)
                                && clear_stale_backdrop(
                                    &mut last_shot,
                                    &mut last_dims,
                                    &mut last_y0,
                                    &mut last_frost_key,
                                    &out,
                                )
                            {
                                ready.store(true, std::sync::atomic::Ordering::Release);
                                wake.signal();
                            }
                        }
                    }
                    let frost_key = (
                        job.w,
                        job.h,
                        job.blur,
                        job.color,
                        job.alpha,
                        job.liquid_glass,
                        job.opacity,
                    );
                    if last_dims == dims
                        && last_shot.len() == job.w * job.h
                        && (force_output || shot_changed || last_frost_key != Some(frost_key))
                    {
                        // A closed pill needs only the top of the picture. The rest follows as soon
                        // as the window starts to grow.
                        let top_only = job.liquid_glass
                            && !force_output
                            && out.lock().is_ok_and(|b| {
                                b.as_ref()
                                    .is_some_and(|f| (f.w, f.h) == dims && f.rim_raw.is_some())
                            });
                        let rows = if top_only {
                            (job.seen.y1 + job.h / 8).next_multiple_of(4).min(job.h)
                        } else {
                            job.h
                        };
                        if job.liquid_glass {
                            liquid_glass_into(
                                &last_shot[..job.w * rows],
                                job.w,
                                rows,
                                job.blur,
                                job.opacity,
                                &mut scratch_glass,
                                &mut scratch_rim_raw,
                                &mut scratch,
                            );
                        } else {
                            frost_into(
                                &last_shot,
                                job.w,
                                job.h,
                                job.blur,
                                job.color,
                                job.alpha,
                                &mut scratch_glass,
                                &mut scratch_small,
                                &mut scratch_line,
                                &mut scratch_x_lut,
                            );
                        }
                        last_frost_key = Some(frost_key);
                        current = (rows < job.h).then_some(BackdropView {
                            x0: 0,
                            x1: job.w,
                            y1: job.seen.y1,
                        });
                        let mut changed = false;
                        if let Ok(mut b) = out.lock() {
                            match b.as_mut() {
                                Some(prev) if rows < job.h => {
                                    changed = prev.update_top(&scratch_glass, &scratch_rim_raw);
                                }
                                None if rows < job.h => {}
                                Some(prev) => {
                                    let rim_changed = if job.liquid_glass {
                                        prev.rim_raw.as_deref() != Some(scratch_rim_raw.as_slice())
                                    } else {
                                        prev.rim_raw.is_some()
                                    };
                                    if prev.w != job.w
                                        || prev.h != job.h
                                        || prev.glass != scratch_glass
                                        || rim_changed
                                    {
                                        prev.w = job.w;
                                        prev.h = job.h;
                                        std::mem::swap(&mut prev.glass, &mut scratch_glass);
                                        if job.liquid_glass {
                                            match prev.rim_raw.as_mut() {
                                                Some(prev_rim) => {
                                                    std::mem::swap(prev_rim, &mut scratch_rim_raw);
                                                }
                                                None => {
                                                    prev.rim_raw =
                                                        Some(std::mem::take(&mut scratch_rim_raw));
                                                }
                                            }
                                        } else {
                                            prev.rim_raw = None;
                                        }
                                        changed = true;
                                    }
                                }
                                None => {
                                    *b = Some(BackdropFrame {
                                        w: job.w,
                                        h: job.h,
                                        glass: std::mem::take(&mut scratch_glass),
                                        rim_raw: job
                                            .liquid_glass
                                            .then(|| std::mem::take(&mut scratch_rim_raw)),
                                    });
                                    changed = true;
                                }
                            }
                        }
                        if changed {
                            ready.store(true, std::sync::atomic::Ordering::Release);
                            if wake_on_ready {
                                wake.signal();
                            }
                        }
                    }
                    busy.store(false, std::sync::atomic::Ordering::Release);
                }
            })
            .ok();
        Self { tx }
    }
}
/// Reused buffers for `liquid_glass_into`, so live captures allocate nothing.
#[derive(Default)]
pub(crate) struct GlassScratch {
    half: Vec<u32>,
    small: Vec<[f32; 3]>,
    toned: Vec<u32>,
    line: Vec<[f32; 3]>,
    row: Vec<u32>,
    columns: Vec<(u32, u32, u32)>,
}
/// Halves an image with a 2×2 average.
fn halve(src: &[u32], w: usize, out: &mut Vec<u32>) {
    const LANES: u32 = 0x00ff_00ff;
    let (hw, hh) = (w / 2, src.len() / w / 2);
    out.resize(hw * hh, 0);
    for (y, out) in out.chunks_exact_mut(hw).enumerate() {
        let (a, b) = src[y * 2 * w..][..2 * w].split_at(w);
        for ((px, a), b) in out.iter_mut().zip(a.chunks_exact(2)).zip(b.chunks_exact(2)) {
            let sum = |s: u32| {
                (a[0] >> s & LANES)
                    + (a[1] >> s & LANES)
                    + (b[0] >> s & LANES)
                    + (b[1] >> s & LANES)
            };
            let half = 0x0002_0002;
            *px = ((sum(0) + half) >> 2 & LANES) | ((sum(8) + half) >> 2 & LANES) << 8;
        }
    }
}
/// How far a pixel of the capture spreads in `liquid_glass_into`, in px.
pub(crate) fn liquid_glass_reach(blur: u32) -> usize {
    blur as usize * 13 / 10 + 12
}
/// Prepares one capture `src` (w×h) for Liquid Glass: `body` is the diffuse middle of the pane at
/// full size, blurred by a bit less than `blur / 2` px, and `rim` the clearer half-size image that
/// the bevel refracts. Both are tone-mapped here, off the UI thread.
#[allow(clippy::too_many_arguments)]
pub(crate) fn liquid_glass_into(
    src: &[u32],
    w: usize,
    h: usize,
    blur: u32,
    opacity: u32,
    body: &mut Vec<u32>,
    rim: &mut Vec<u32>,
    scratch: &mut GlassScratch,
) {
    let GlassScratch {
        half,
        small,
        toned,
        line,
        row,
        columns,
    } = scratch;
    let (hw, hh) = (w / 2, h / 2);
    if hw < 4 || hh < 4 || src.len() < w * h {
        body.clear();
        body.resize(w * h, 0xff10_1217);
        rim.clear();
        rim.resize(hw * hh, 0xff10_1217);
        return;
    }
    let rgb = |p: u32| [p >> 16 & 255, p >> 8 & 255, p & 255].map(|v| v as f32);
    let tint = liquid_glass::tint_amount(opacity);
    halve(&src[..w * h], w, half);
    rim.clear();
    rim.extend(
        half.iter()
            .map(|&p| liquid_glass::pack(liquid_glass::tone_map(rgb(p), tint, 1.0))),
    );

    // Wide blurs run on a quarter-size copy, which looks the same at a quarter of the cost.
    let sigma = blur as f32 * 0.42;
    let (sw, sh, factor) = if sigma < 5.0 {
        (hw, hh, 2)
    } else {
        halve(half, hw, toned);
        std::mem::swap(half, toned);
        (hw / 2, hh / 2, 4)
    };
    small.clear();
    small.extend(half[..sw * sh].iter().map(|&p| rgb(p)));
    // Three box passes come close to a gaussian; one of radius `r` has a variance of `r(r + 1) / 3`.
    line.resize(sw.max(sh), [0f32; 3]);
    let mut variance = (sigma / factor as f32).powi(2);
    for passes in [3., 2., 1.] {
        let r = (((1. + 12. * variance.max(0.) / passes).sqrt() - 1.) * 0.5).round();
        if r > 0. {
            box_blur(small, sw, sh, r as usize, line);
        }
        variance -= r * (r + 1.) / 3.;
    }
    toned.clear();
    toned.extend(
        small
            .iter()
            .map(|&c| liquid_glass::pack(liquid_glass::tone_map(c, tint, 0.0))),
    );

    let axis = |v: usize, n: usize| {
        let at = ((2 * v + 1) * 128 / factor).saturating_sub(128);
        let i = (at >> 8).min(n - 1);
        (i as u32, (i + 1).min(n - 1) as u32, (at & 255) as u32)
    };
    columns.clear();
    columns.extend((0..w).map(|x| axis(x, sw)));
    row.resize(sw, 0);
    body.resize(w * h, 0);
    for (y, out) in body.chunks_exact_mut(w).enumerate() {
        let (y0, y1, ty) = axis(y, sh);
        let top = &toned[y0 as usize * sw..][..sw];
        let bottom = &toned[y1 as usize * sw..][..sw];
        for ((l, &a), &b) in row.iter_mut().zip(top).zip(bottom) {
            *l = liquid_glass::mix(a, b, ty);
        }
        for (px, &(x0, x1, tx)) in out.iter_mut().zip(columns.iter()) {
            *px = liquid_glass::mix(row[x0 as usize], row[x1 as usize], tx);
        }
    }
}
/// Frosted glass from a screen capture `src` (w×h) written into caller-owned scratch buffers:
/// blurred by `blur` px on a quarter-size copy (~1/16 the cost), with `tint` overlaid at `alpha`
/// (0..=255). Reuses all buffers across frames so 30 FPS refreshes allocate zero heap memory.
#[allow(clippy::too_many_arguments)]
pub(crate) fn frost_into(
    src: &[u32],
    w: usize,
    h: usize,
    blur: u32,
    tint: (u32, u32, u32),
    alpha: u32,
    out: &mut Vec<u32>,
    small: &mut Vec<[f32; 3]>,
    line: &mut Vec<[f32; 3]>,
    x_lut: &mut Vec<(usize, usize, f32)>,
) {
    let n = w * h;
    let alpha = alpha.min(255);
    if alpha == 255 {
        out.clear();
        out.resize(n, 0xff00_0000 | (tint.0 << 16) | (tint.1 << 8) | tint.2);
        return;
    }
    if blur == 0 || w < 8 || h < 8 {
        let inv_a = 255 - alpha;
        let (tr, tg, tb) = (tint.0 * alpha, tint.1 * alpha, tint.2 * alpha);
        out.clear();
        out.reserve(src.len());
        out.extend(src.iter().map(|&p| {
            let r = (((p >> 16) & 255) * inv_a + tr) / 255;
            let g = (((p >> 8) & 255) * inv_a + tg) / 255;
            let b = ((p & 255) * inv_a + tb) / 255;
            0xff00_0000 | (r << 16) | (g << 8) | b
        }));
        return;
    }
    let (sw, sh) = (w / 4, h / 4);
    small.resize(sw * sh, [0f32; 3]);
    for y in 0..sh {
        let sy = y * 4;
        for x in 0..sw {
            let sx = x * 4;
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for dy in 0..4 {
                for &p in &src[(sy + dy) * w + sx..][..4] {
                    r += (p >> 16) & 255;
                    g += (p >> 8) & 255;
                    b += p & 255;
                }
            }
            small[y * sw + x] = [r as f32 * 0.0625, g as f32 * 0.0625, b as f32 * 0.0625];
        }
    }
    // Three box passes approximate a gaussian, reusing one scratch line buffer across all passes.
    let r = ((blur as f32 / 4.).round() as usize).max(1);
    line.resize(sw.max(sh), [0f32; 3]);
    for _ in 0..3 {
        box_blur(small, sw, sh, r, line);
    }
    // Affine tint commutes with bilinear interpolation, so apply it at 1/16 resolution first.
    if alpha > 0 {
        let inv_a = (255 - alpha) as f32 / 255.;
        let add = [
            (tint.0 * alpha) as f32 / 255.,
            (tint.1 * alpha) as f32 / 255.,
            (tint.2 * alpha) as f32 / 255.,
        ];
        for px in small.iter_mut() {
            px[0] = px[0] * inv_a + add[0];
            px[1] = px[1] * inv_a + add[1];
            px[2] = px[2] * inv_a + add[2];
        }
    }
    let axis = |v: usize, n: usize| {
        let f = ((v as f32 + 0.5) * 0.25 - 0.5).clamp(0., (n - 1) as f32);
        let i = f as usize;
        (i, (i + 1).min(n - 1), f - i as f32)
    };
    x_lut.clear();
    x_lut.extend((0..w).map(|x| axis(x, sw)));
    out.resize(n, 0);
    for y in 0..h {
        let (y0, y1, ty) = axis(y, sh);
        let row0 = &small[y0 * sw..y0 * sw + sw];
        let row1 = &small[y1 * sw..y1 * sw + sw];
        let dst_row = &mut out[y * w..y * w + w];
        for (dst, &(x0, x1, tx)) in dst_row.iter_mut().zip(x_lut.iter()) {
            let (a, b, c, d) = (row0[x0], row0[x1], row1[x0], row1[x1]);
            let r_top = a[0] + (b[0] - a[0]) * tx;
            let g_top = a[1] + (b[1] - a[1]) * tx;
            let b_top = a[2] + (b[2] - a[2]) * tx;
            let r = ((r_top + (c[0] + (d[0] - c[0]) * tx - r_top) * ty).max(0.) as u32).min(255);
            let g = ((g_top + (c[1] + (d[1] - c[1]) * tx - g_top) * ty).max(0.) as u32).min(255);
            let bl = ((b_top + (c[2] + (d[2] - c[2]) * tx - b_top) * ty).max(0.) as u32).min(255);
            *dst = 0xff00_0000 | (r << 16) | (g << 8) | bl;
        }
    }
}
/// Frosted glass from a screen capture `src` (w×h): blurred by `blur` px, on a quarter-size copy
/// that looks the same at ~1/16 the cost, with the style colour laid over at `alpha` (0..=255).
/// Returns opaque pixels.
#[cfg(test)]
pub(crate) fn frost(
    src: &[u32],
    w: usize,
    h: usize,
    blur: u32,
    tint: (u32, u32, u32),
    alpha: u32,
) -> Vec<u32> {
    let mut out = Vec::new();
    let mut small = Vec::new();
    let mut line = Vec::new();
    let mut x_lut = Vec::new();
    frost_into(
        src, w, h, blur, tint, alpha, &mut out, &mut small, &mut line, &mut x_lut,
    );
    out
}
/// One horizontal and one vertical box blur of radius `r`, clamping at the edges.
/// Monomorphized loops avoid per-pixel virtual calls and divide-by-radius overhead.
pub(crate) fn box_blur(buf: &mut [[f32; 3]], w: usize, h: usize, r: usize, line: &mut [[f32; 3]]) {
    let inv_n = 1. / (2 * r + 1) as f32;
    // Horizontal pass
    for y in 0..h {
        let row_off = y * w;
        line[..w].copy_from_slice(&buf[row_off..row_off + w]);
        let mut sum = [0f32; 3];
        for j in 0..=2 * r {
            let c = line[j.saturating_sub(r).min(w - 1)];
            sum[0] += c[0];
            sum[1] += c[1];
            sum[2] += c[2];
        }
        for x in 0..w {
            buf[row_off + x] = [sum[0] * inv_n, sum[1] * inv_n, sum[2] * inv_n];
            let add = line[(x + r + 1).min(w - 1)];
            let sub = line[x.saturating_sub(r)];
            sum[0] += add[0] - sub[0];
            sum[1] += add[1] - sub[1];
            sum[2] += add[2] - sub[2];
        }
    }
    // Vertical pass
    for x in 0..w {
        for y in 0..h {
            line[y] = buf[y * w + x];
        }
        let mut sum = [0f32; 3];
        for j in 0..=2 * r {
            let c = line[j.saturating_sub(r).min(h - 1)];
            sum[0] += c[0];
            sum[1] += c[1];
            sum[2] += c[2];
        }
        for y in 0..h {
            buf[y * w + x] = [sum[0] * inv_n, sum[1] * inv_n, sum[2] * inv_n];
            let add = line[(y + r + 1).min(h - 1)];
            let sub = line[y.saturating_sub(r)];
            sum[0] += add[0] - sub[0];
            sum[1] += add[1] - sub[1];
            sum[2] += add[2] - sub[2];
        }
    }
}
pub(crate) struct CustomBgJob {
    pub(crate) path: String,
    pub(crate) copy_to: Option<std::path::PathBuf>,
    pub(crate) target_w: usize,
    pub(crate) target_h: usize,
    pub(crate) blur: u32,
    pub(crate) pos: u32,
    pub(crate) generation: u64,
    pub(crate) set_style_image: bool,
}
pub(crate) struct CustomBgResult {
    pub(crate) generation: u64,
    pub(crate) set_style_image: bool,
    pub(crate) base: Option<(usize, usize, Vec<u32>)>,
}
pub(crate) struct CustomBgWorker {
    pub(crate) tx: std::sync::mpsc::Sender<CustomBgJob>,
    pub(crate) rx: std::sync::mpsc::Receiver<CustomBgResult>,
}
impl CustomBgWorker {
    pub(crate) fn start(wake: std::sync::Arc<WakeEvent>) -> Self {
        let (job_tx, job_rx) = std::sync::mpsc::channel::<CustomBgJob>();
        let (res_tx, res_rx) = std::sync::mpsc::channel::<CustomBgResult>();
        std::thread::Builder::new()
            .name("wisp-custom-bg".into())
            .spawn(move || {
                while let Ok(mut job) = job_rx.recv() {
                    // Coalesce rapid Framing/Blur changes to the newest queued job.
                    while let Ok(newer) = job_rx.try_recv() {
                        job = newer;
                    }
                    let base = prepare_custom_bg_base(
                        &job.path,
                        job.target_w,
                        job.target_h,
                        job.blur,
                        job.pos,
                    );
                    if base.is_some() {
                        if let Some(dest) = &job.copy_to {
                            let _ = std::fs::copy(&job.path, dest);
                        }
                    }
                    if res_tx
                        .send(CustomBgResult {
                            generation: job.generation,
                            set_style_image: job.set_style_image,
                            base,
                        })
                        .is_err()
                    {
                        break;
                    }
                    wake.signal();
                }
            })
            .ok();
        Self {
            tx: job_tx,
            rx: res_rx,
        }
    }
}
/// Decodes, crops, resizes, blurs, and dark-blends a custom background image at full opacity (100%).
pub(crate) fn prepare_custom_bg_base(
    path: &str,
    target_w: usize,
    target_h: usize,
    blur_level: u32,
    pos: u32,
) -> Option<(usize, usize, Vec<u32>)> {
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let target_w = target_w.max(100) as u32;
    let target_h = target_h.max(100) as u32;

    let (orig_w, orig_h) = (img.width(), img.height());
    let ratio_w = orig_w as f64 / target_w as f64;
    let ratio_h = orig_h as f64 / target_h as f64;

    let cropped = if ratio_h > ratio_w {
        let crop_h = (target_h as f64 * ratio_w).round() as u32;
        let crop_h = crop_h.min(orig_h);
        let crop_y = match pos {
            1 => 0,
            2 => orig_h.saturating_sub(crop_h),
            _ => (orig_h.saturating_sub(crop_h)) / 2,
        };
        img.crop_imm(0, crop_y, orig_w, crop_h)
    } else {
        let crop_w = (target_w as f64 * ratio_h).round() as u32;
        let crop_w = crop_w.min(orig_w);
        let crop_x = match pos {
            1 => 0,
            2 => orig_w.saturating_sub(crop_w),
            _ => (orig_w.saturating_sub(crop_w)) / 2,
        };
        img.crop_imm(crop_x, 0, crop_w, orig_h)
    };

    let resized = cropped.resize_exact(target_w, target_h, image::imageops::FilterType::Triangle);

    let sigma = blur_level as f32;
    let processed = if sigma > 0.5 {
        // Blurring a quarter-size copy looks the same and is ~16x cheaper than full size.
        let (sw, sh) = ((target_w / 4).max(1), (target_h / 4).max(1));
        let filter = image::imageops::FilterType::Triangle;
        let small = image::imageops::resize(&resized.to_rgba8(), sw, sh, filter);
        let blurred = image::imageops::blur(&small, sigma / 4.);
        image::imageops::resize(&blurred, target_w, target_h, filter)
    } else {
        resized.to_rgba8()
    };
    let pixels: Vec<u32> = processed
        .pixels()
        .map(|p| {
            let r = ((p[0] as u32 * 40 + 14 * 60) / 100).min(255);
            let g = ((p[1] as u32 * 40 + 15 * 60) / 100).min(255);
            let b = ((p[2] as u32 * 40 + 18 * 60) / 100).min(255);
            0xff00_0000 | (r << 16) | (g << 8) | b
        })
        .collect();
    Some((target_w as usize, target_h as usize, pixels))
}
/// Scales an un-dimmed custom background base buffer by `opacity` (50–100%) in memory.
pub(crate) fn dim_custom_bg(base: &[u32], opacity: u32) -> Vec<u32> {
    let a = opacity.clamp(50, 100) * 255 / 100;
    if a == 255 {
        return base.to_vec();
    }
    base.iter()
        .map(|&p| {
            let r = ((p >> 16) & 255) * a / 255;
            let g = ((p >> 8) & 255) * a / 255;
            let b = (p & 255) * a / 255;
            0xff00_0000 | (r << 16) | (g << 8) | b
        })
        .collect()
}
#[allow(dead_code)]
pub(crate) fn prepare_custom_bg(
    path: &str,
    target_w: usize,
    target_h: usize,
    blur_level: u32,
    pos: u32,
    opacity: u32,
) -> Option<(usize, usize, Vec<u32>)> {
    let (w, h, base) = prepare_custom_bg_base(path, target_w, target_h, blur_level, pos)?;
    Some((w, h, dim_custom_bg(&base, opacity)))
}
