//! Game-aware fullscreen detection, topmost maintenance helpers, and Minimal-mode cover worker.

use crate::*;

/// Fullscreen state of the active foreground window on the notch's monitor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FullscreenMode {
    /// Normal desktop or maximized window: notch is visible and interactive.
    None,
    /// Borderless / windowed-fullscreen game or fullscreen browser video on the notch's monitor:
    /// notch stays visible as a passive click-through HUD (`WS_EX_TRANSPARENT`).
    Borderless,
    /// Exclusive Direct3D fullscreen (or DXGI topmost fullscreen) on the notch's monitor:
    /// notch hides completely (`SW_HIDE`) with zero paint, layout, or screen capture work.
    Exclusive,
}
pub(crate) struct ForegroundInfo {
    pub(crate) quns: u32,
    pub(crate) is_own: bool,
    pub(crate) is_desktop_or_shell: bool,
    pub(crate) visible_and_unminimized: bool,
    /// Relative to the top-left corner of the notch's monitor, which is `screen_w` × `screen_h`.
    pub(crate) rect: Rect,
    pub(crate) screen_w: i32,
    pub(crate) screen_h: i32,
    pub(crate) style: u32,
    pub(crate) ex_style: u32,
}
pub(crate) const HWND_TOPMOST: isize = -1;
pub(crate) const HWND_NOTOPMOST: isize = -2;
pub(crate) const SWP_NOSIZE: u32 = 0x0001;
pub(crate) const SWP_NOMOVE: u32 = 0x0002;
pub(crate) const SWP_NOZORDER: u32 = 0x0004;
pub(crate) const SWP_NOACTIVATE: u32 = 0x0010;
pub(crate) const SWP_FRAMECHANGED: u32 = 0x0020;
pub(crate) const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub(crate) const WS_EX_TRANSPARENT: u32 = 0x0000_0020;

pub(crate) fn layout_zorder(mode: FullscreenMode, modal_or_menu: bool) -> (Hwnd, u32) {
    if mode == FullscreenMode::None && !modal_or_menu {
        (HWND_TOPMOST as Hwnd, SWP_NOACTIVATE)
    } else {
        (null_mut(), SWP_NOACTIVATE | SWP_NOZORDER)
    }
}

pub(crate) fn is_desktop_or_shell_class(class: &str) -> bool {
    matches!(
        class,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}
pub(crate) fn is_topmost_ignored_class(class: &str) -> bool {
    is_desktop_or_shell_class(class)
        || matches!(
            class,
            "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "ForegroundStaging"
                | "MultitaskingViewFrame"
                | "TaskListThumbnailWnd"
                | "Shell_InputSwitchTopLevelWindow"
        )
}
pub(crate) fn classify_fullscreen_mode(info: &ForegroundInfo) -> FullscreenMode {
    const QUNS_BUSY: u32 = 2;
    const QUNS_RUNNING_D3D_FULL_SCREEN: u32 = 3;
    const QUNS_PRESENTATION_MODE: u32 = 4;
    const WS_CAPTION: u32 = 0x00C0_0000;

    if info.is_own || info.is_desktop_or_shell || !info.visible_and_unminimized {
        return FullscreenMode::None;
    }
    if info.screen_w <= 0 || info.screen_h <= 0 {
        return FullscreenMode::None;
    }
    let r = info.rect;
    if r.right <= r.left || r.bottom <= r.top {
        return FullscreenMode::None;
    }
    let cx = r.left + (r.right - r.left) / 2;
    let cy = r.top + (r.bottom - r.top) / 2;
    let on_screen = (0..info.screen_w).contains(&cx) && (0..info.screen_h).contains(&cy);
    if !on_screen {
        return FullscreenMode::None;
    }
    if info.quns == QUNS_RUNNING_D3D_FULL_SCREEN {
        return FullscreenMode::Exclusive;
    }
    let covers_screen =
        r.left <= 0 && r.top <= 0 && r.right >= info.screen_w && r.bottom >= info.screen_h;
    if !covers_screen {
        return FullscreenMode::None;
    }
    let has_caption = (info.style & WS_CAPTION) == WS_CAPTION;
    let is_topmost = (info.ex_style & WS_EX_TOPMOST) != 0;
    if !has_caption && is_topmost {
        return FullscreenMode::Exclusive;
    }
    if !has_caption || info.quns == QUNS_BUSY || info.quns == QUNS_PRESENTATION_MODE {
        return FullscreenMode::Borderless;
    }
    FullscreenMode::None
}
pub(crate) unsafe fn dwm_get_window_attribute(
    hwnd: Hwnd,
    attr: u32,
    out: *mut c_void,
    size: u32,
) -> bool {
    static GET: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| unsafe {
        let module = LoadLibraryW(wide("dwmapi.dll").as_ptr());
        if module.is_null() {
            0
        } else {
            GetProcAddress(module, b"DwmGetWindowAttribute\0".as_ptr()) as usize
        }
    });
    if *GET == 0 {
        return false;
    }
    let get: unsafe extern "system" fn(Hwnd, u32, *mut c_void, u32) -> i32 =
        std::mem::transmute(*GET);
    get(hwnd, attr, out, size) == 0
}
/// Visible screen bounds without invisible DWM resize borders; falls back to `GetWindowRect`.
pub(crate) unsafe fn visible_window_rect(hwnd: Hwnd) -> Rect {
    let mut r = Rect::default();
    if dwm_get_window_attribute(
        hwnd,
        9,
        (&mut r as *mut Rect).cast(),
        size_of::<Rect>() as u32,
    ) {
        return r;
    }
    GetWindowRect(hwnd, &mut r);
    r
}
/// Windows hidden by DWM (other virtual desktops, suspended Store apps) still report as visible.
pub(crate) unsafe fn cloaked(hwnd: Hwnd) -> bool {
    let mut value = 0u32;
    dwm_get_window_attribute(hwnd, 14, (&mut value as *mut u32).cast(), 4) && value != 0
}
pub(crate) unsafe fn detect_fullscreen_mode(
    own: Hwnd,
    settings_hwnd: Hwnd,
    screen: Rect,
) -> FullscreenMode {
    let mut quns = 0u32;
    if SHQueryUserNotificationState(&mut quns) != 0 {
        quns = 0;
    }
    let fg = GetForegroundWindow();
    if fg.is_null() {
        return if quns == 3 {
            FullscreenMode::Exclusive
        } else {
            FullscreenMode::None
        };
    }
    let is_own = fg == own || (!settings_hwnd.is_null() && fg == settings_hwnd);
    let visible_and_unminimized = IsWindowVisible(fg) != 0 && IsIconic(fg) == 0 && !cloaked(fg);
    let mut name = [0u16; 64];
    let len = GetClassNameW(fg, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
    let class = String::from_utf16_lossy(&name[..len]);
    let info = ForegroundInfo {
        quns,
        is_own,
        is_desktop_or_shell: is_desktop_or_shell_class(&class),
        visible_and_unminimized,
        rect: visible_window_rect(fg).offset(-screen.left, -screen.top),
        screen_w: screen.right - screen.left,
        screen_h: screen.bottom - screen.top,
        style: GetWindowLongPtrW(fg, -16) as u32,
        ex_style: GetWindowLongPtrW(fg, -20) as u32,
    };
    classify_fullscreen_mode(&info)
}
pub(crate) unsafe fn set_click_through(hwnd: Hwnd, enable: bool) {
    let ex = GetWindowLongPtrW(hwnd, -20) as u32;
    let next = if enable {
        ex | WS_EX_TRANSPARENT
    } else {
        ex & !WS_EX_TRANSPARENT
    };
    if next != ex {
        SetWindowLongPtrW(hwnd, -20, next as isize);
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}
/// Places `hwnd` in the `HWND_TOPMOST` Z-order band without moving, resizing, or stealing focus.
pub(crate) unsafe fn ensure_topmost(hwnd: Hwnd) {
    if !hwnd.is_null() {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST as Hwnd,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}
/// Returns the first visible non-topmost desktop window currently stacked above `hwnd`
/// (`GW_HWNDPREV`), or null if none is found.
pub(crate) unsafe fn topmost_blocker(hwnd: Hwnd, settings_hwnd: Hwnd) -> Hwnd {
    if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
        return null_mut();
    }
    let mut w = GetWindow(hwnd, 3);
    while !w.is_null() {
        if w != settings_hwnd
            && IsWindowVisible(w) != 0
            && IsIconic(w) == 0
            && (GetWindowLongPtrW(w, -20) as u32 & (WS_EX_TOPMOST | WS_EX_TRANSPARENT)) == 0
            && !cloaked(w)
        {
            let mut r = Rect::default();
            GetWindowRect(w, &mut r);
            if r.right > r.left && r.bottom > r.top {
                let mut name = [0u16; 64];
                let len = GetClassNameW(w, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
                let class = String::from_utf16_lossy(&name[..len]);
                if !is_topmost_ignored_class(&class) {
                    return w;
                }
            }
        }
        w = GetWindow(w, 3);
    }
    null_mut()
}
/// Re-asserts `HWND_TOPMOST` without stealing focus. If a visible non-topmost window remains
/// above `hwnd` after a plain `HWND_TOPMOST` call (Windows 11 DWM Z-order desync), cycles
/// `HWND_NOTOPMOST` -> `HWND_TOPMOST` synchronously to force a Z-order refresh.
pub(crate) unsafe fn restore_topmost(hwnd: Hwnd, settings_hwnd: Hwnd) {
    if hwnd.is_null() {
        return;
    }
    ensure_topmost(hwnd);
    if !topmost_blocker(hwnd, settings_hwnd).is_null() {
        SetWindowPos(
            hwnd,
            HWND_NOTOPMOST as Hwnd,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        ensure_topmost(hwnd);
    }
}
pub(crate) fn eq_wide_ascii(wide: &[u16], ascii: &[u8]) -> bool {
    wide.len() == ascii.len() && wide.iter().zip(ascii.iter()).all(|(&w, &a)| w == a as u16)
}
/// True when the topmost real window under `footprint` (screen pixels) is an app window rather than
/// the desktop: something would sit behind the closed notch. Click-through overlays, Wisp's own
/// Settings window, invisible DWM shadows, and transient Windows shell host classes are ignored.
pub(crate) unsafe fn covers_window(own: Hwnd, settings_hwnd: Hwnd, footprint: Rect) -> bool {
    let mut w = GetTopWindow(null_mut());
    while !w.is_null() {
        if w != own
            && (settings_hwnd.is_null() || w != settings_hwnd)
            && IsWindowVisible(w) != 0
            && IsIconic(w) == 0
            && GetWindowLongPtrW(w, -20) as u32 & 0x20 == 0
        {
            let r = visible_window_rect(w);
            if r.right > r.left
                && r.bottom > r.top
                && r.left < footprint.right
                && r.right > footprint.left
                && r.top < footprint.bottom
                && r.bottom > footprint.top
                && !cloaked(w)
            {
                let mut name = [0u16; 64];
                let len = GetClassNameW(w, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
                let class = &name[..len];
                if eq_wide_ascii(class, b"Progman") || eq_wide_ascii(class, b"WorkerW") {
                    return false;
                }
                let class_str = String::from_utf16_lossy(class);
                if is_topmost_ignored_class(&class_str) {
                    w = GetWindow(w, 2);
                    continue;
                }
                return true;
            }
        }
        w = GetWindow(w, 2);
    }
    false
}
#[link(name = "gdi32")]
extern "system" {
    pub(crate) fn BitBlt(
        dst: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: Handle,
        sx: i32,
        sy: i32,
        rop: u32,
    ) -> i32;
}
/// Reusable GDI DIB capture surface for background screen grabs (single allocation across polls).
pub(crate) struct ScreenGrabber {
    pub(crate) dc: Handle,
    pub(crate) bitmap: Handle,
    pub(crate) original: Handle,
    pub(crate) bits: *mut u32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}
impl ScreenGrabber {
    pub(crate) fn new() -> Self {
        Self {
            dc: null_mut(),
            bitmap: null_mut(),
            original: null_mut(),
            bits: null_mut(),
            w: 0,
            h: 0,
        }
    }
    pub(crate) unsafe fn reset_surface(&mut self) {
        if !self.dc.is_null() && !self.bitmap.is_null() {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
        }
        self.bitmap = null_mut();
        self.original = null_mut();
        self.bits = null_mut();
        self.w = 0;
        self.h = 0;
    }
    /// Captures screen rectangle `area` into the reused DIB (BGRX rows, skipping layered windows).
    pub(crate) unsafe fn grab(&mut self, area: Rect) -> Option<&[u32]> {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return None;
        }
        if self.dc.is_null() {
            self.dc = CreateCompatibleDC(screen);
        }
        if self.dc.is_null() {
            ReleaseDC(null_mut(), screen);
            return None;
        }
        if self.w != w || self.h != h || self.bitmap.is_null() {
            self.reset_surface();
            let info = BitmapInfo {
                size: 40,
                width: w,
                height: -h,
                planes: 1,
                bits: 32,
                compression: 0,
                bytes: 0,
                x: 0,
                y: 0,
                used: 0,
                important: 0,
            };
            let mut raw = null_mut();
            let bitmap = CreateDIBSection(self.dc, &info, 0, &mut raw, null_mut(), 0);
            if bitmap.is_null() || raw.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                ReleaseDC(null_mut(), screen);
                return None;
            }
            self.original = SelectObject(self.dc, bitmap);
            self.bitmap = bitmap;
            self.bits = raw as *mut u32;
            self.w = w;
            self.h = h;
        }
        let ok = BitBlt(self.dc, 0, 0, w, h, screen, area.left, area.top, 0x00CC0020) != 0;
        GdiFlush();
        ReleaseDC(null_mut(), screen);
        if !ok {
            return None;
        }
        Some(std::slice::from_raw_parts(self.bits, (w * h) as usize))
    }
}
impl Drop for ScreenGrabber {
    fn drop(&mut self) {
        unsafe {
            self.reset_surface();
            if !self.dc.is_null() {
                DeleteDC(self.dc);
                self.dc = null_mut();
            }
        }
    }
}
pub(crate) struct CoverJob {
    pub(crate) own: usize,
    pub(crate) settings_hwnd: usize,
    pub(crate) footprint: Rect,
    pub(crate) areas: Vec<Rect>,
    pub(crate) generation: u64,
}
pub(crate) struct CoverResult {
    pub(crate) generation: u64,
    pub(crate) covers: bool,
}
pub(crate) struct CoverWorker {
    pub(crate) tx: std::sync::mpsc::Sender<CoverJob>,
    pub(crate) rx: std::sync::mpsc::Receiver<CoverResult>,
}
impl CoverWorker {
    pub(crate) fn start(wake: std::sync::Arc<WakeEvent>) -> Self {
        let (job_tx, job_rx) = std::sync::mpsc::channel::<CoverJob>();
        let (res_tx, res_rx) = std::sync::mpsc::channel::<CoverResult>();
        std::thread::Builder::new()
            .name("wisp-cover-worker".into())
            .spawn(move || unsafe {
                let mut grabber = ScreenGrabber::new();
                while let Ok(job) = job_rx.recv() {
                    let covers =
                        covers_window(job.own as Hwnd, job.settings_hwnd as Hwnd, job.footprint)
                            && !screen_is_flat_with(&mut grabber, &job.areas);
                    if res_tx
                        .send(CoverResult {
                            generation: job.generation,
                            covers,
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
/// Tight bounding box covering all non-empty rects in `areas`.
pub(crate) fn areas_bounding_box(areas: &[Rect]) -> Option<Rect> {
    let mut bbox: Option<Rect> = None;
    for &a in areas {
        if a.right <= a.left || a.bottom <= a.top {
            continue;
        }
        bbox = Some(match bbox {
            None => a,
            Some(b) => Rect {
                left: b.left.min(a.left),
                top: b.top.min(a.top),
                right: b.right.max(a.right),
                bottom: b.bottom.max(a.bottom),
            },
        });
    }
    bbox
}
/// Screen pixels of `a` (BGRX rows). Wisp's own window isn't included: a BitBlt without CAPTUREBLT
/// skips layered windows.
#[allow(dead_code)]
pub(crate) unsafe fn grab_screen(a: &Rect) -> Vec<u32> {
    let mut grabber = ScreenGrabber::new();
    grabber.grab(*a).map(|s| s.to_vec()).unwrap_or_default()
}
/// True when the screen pixels in each area of `areas` are all one flat color, give or take
/// antialiasing noise, using a single bounding-box `BitBlt` into the reused `grabber`.
pub(crate) unsafe fn screen_is_flat_with(grabber: &mut ScreenGrabber, areas: &[Rect]) -> bool {
    let Some(bbox) = areas_bounding_box(areas) else {
        return true;
    };
    let Some(buf) = grabber.grab(bbox) else {
        return true;
    };
    let bbox_w = (bbox.right - bbox.left) as usize;
    // Each area is judged on its own: pooling them would let a few letters in a small strip vanish
    // into a big empty area, so the notch would shrink while normal and grow back once shrunk.
    for &a in areas {
        let (aw, ah) = (a.right - a.left, a.bottom - a.top);
        if aw <= 0 || ah <= 0 {
            continue;
        }
        let x0 = (a.left - bbox.left) as usize;
        let y0 = (a.top - bbox.top) as usize;
        if !is_flat_subrect(buf, bbox_w, x0, y0, aw as usize, ah as usize) {
            return false;
        }
    }
    true
}
/// Minimal-mode decision from one observation. Shrinking needs content seen twice (~0.5 s); growing
/// back needs a clear area eight times in a row (~2 s); and after any switch the opposite one waits
/// 3 s, so nothing near the notch's edge can make it ping-pong.
pub(crate) fn cover_step(
    covered: bool,
    pending: &mut bool,
    count: &mut u8,
    since_switch: f64,
    observed: bool,
) -> bool {
    if observed == *pending {
        *count = count.saturating_add(1);
    } else {
        *pending = observed;
        *count = 1;
    }
    let needed = if observed { 2 } else { 8 };
    if observed != covered && *count >= needed && since_switch >= 3. {
        observed
    } else {
        covered
    }
}
/// At least 97% of the pixels in a subrectangle within a small distance of its most common color.
/// Uses a stack 12-bit quantized table (exact match for `p & 0xf0f0f0`) with zero heap allocation.
pub(crate) fn is_flat_subrect(
    buf: &[u32],
    buf_w: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
) -> bool {
    let total = w.saturating_mul(h);
    if total == 0 || buf_w == 0 {
        return true;
    }
    let mut counts = [0u32; 4096];
    let mut max_count = 0u32;
    let mut common_idx = 0usize;
    for row in y0..y0 + h {
        let start = row * buf_w + x0;
        let Some(slice) = buf.get(start..start + w) else {
            return true;
        };
        for &p in slice {
            let idx = (((p >> 12) & 0xF00) | ((p >> 8) & 0x0F0) | ((p >> 4) & 0x00F)) as usize;
            let c = counts[idx] + 1;
            counts[idx] = c;
            if c > max_count {
                max_count = c;
                common_idx = idx;
            }
        }
    }
    let cr = ((common_idx >> 4) & 0xF0) as u32;
    let cg = (common_idx & 0xF0) as u32;
    let cb = ((common_idx << 4) & 0xF0) as u32;
    let max_bad = total - (total * 97 + 99) / 100;
    let mut bad = 0usize;
    for row in y0..y0 + h {
        let start = row * buf_w + x0;
        let slice = &buf[start..start + w];
        for &p in slice {
            let dr = ((p >> 16) & 0xF0).abs_diff(cr);
            let dg = ((p >> 8) & 0xF0).abs_diff(cg);
            let db = (p & 0xF0).abs_diff(cb);
            if dr + dg + db > 48 {
                bad += 1;
                if bad > max_bad {
                    return false;
                }
            }
        }
    }
    true
}
/// At least 97% of the pixels within a small distance of the most common color.
#[allow(dead_code)]
pub(crate) fn is_flat(pixels: &[u32]) -> bool {
    is_flat_subrect(pixels, pixels.len(), 0, 0, pixels.len(), 1)
}
