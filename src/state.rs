//! Pure application state, spring integrators, GPU-ready raw-buffer workers (`BackdropWorker`,
//! `CoverWorker` via `Magnification.dll`, `CustomBgWorker`, `QuickIconCache`), and layout constants.
#![allow(dead_code)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use crate::host::region::HostFullscreen;
use crate::island::{self, BubbleKind, IslandCenterOverride, IslandGeometry, IslandSlots};
use crate::{lyrics, media, notify, settings, tasks, updater};

pub(crate) type Hwnd = *mut c_void;
pub(crate) type Handle = *mut c_void;

// ── Layout constants (exact parity with `dev`) ───────────────────────────────────────────────────
pub(crate) const CANVAS_W: f64 = 736.0;
pub(crate) const CANVAS_H: f64 = 380.0;
pub(crate) const CLOCK_W: f64 = 140.0;
pub(crate) const COL_W: f64 = 232.0;
pub(crate) const COL_H: f64 = 36.0;
pub(crate) const NOTICE_W: f64 = 380.0;
pub(crate) const NOTICE_H: f64 = 68.0;
pub(crate) const MINI_W: f64 = 120.0;
pub(crate) const MINI_H: f64 = 6.0;
pub(crate) const EXP_W: f64 = 640.0;
pub(crate) const EXP_H: f64 = 196.0;
pub(crate) const NP_W: f64 = 460.0;
pub(crate) const NP_LYRICS_H: f64 = 300.0;
pub(crate) const CAL_W: f64 = 440.0;
pub(crate) const CAL_H: f64 = 260.0;
pub(crate) const TODO_W: f64 = 440.0;
pub(crate) const POMO_W: f64 = 440.0;
pub(crate) const QUICK_W: f64 = 440.0;
pub(crate) const QUICK_H: f64 = 250.0;
pub(crate) const NOTIF_W: f64 = 440.0;
pub(crate) const NOTIF_H: f64 = 246.0;
pub(crate) const MAX_LYRIC_W: f64 = 620.0;
pub(crate) const HEADER_H: f64 = 40.0;
pub(crate) const PAD: f64 = 16.0;

pub(crate) const TAB_MUSIC: usize = 0;
pub(crate) const TAB_CAL: usize = 1;
pub(crate) const TAB_TODO: usize = 2;
pub(crate) const TAB_POMO: usize = 3;
pub(crate) const TAB_SHELF: usize = 4;
pub(crate) const TAB_QUICK: usize = 5;
pub(crate) const TAB_NOTIF: usize = 6;
pub(crate) const TAB_COUNT: usize = 7;

pub(crate) const PACE_IDLE: u32 = 0;
pub(crate) const PACE_AMBIENT: u32 = 1;
pub(crate) const PACE_MOTION: u32 = 2;

pub(crate) const BACKDROP_ACTIVE_MS: u64 = 28;
pub(crate) const BACKDROP_MOTION_MS: u64 = 66;
pub(crate) const BACKDROP_IDLE_MS: u64 = 250;
pub(crate) const BACKDROP_ACTIVE_HOLD_MS: u64 = 600;
pub(crate) const QUICK_CMD_LIMIT: usize = 512;

/// Active `egui::TextEdit` target for coordinating `WS_EX_NOACTIVATE` focus.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum TextFocusTarget {
    #[default]
    None,
    Todo,
    CalTitle,
    QuickSearch,
    QuickName,
    QuickCmd,
}

/// One file or grouped folder on the Shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShelfItem {
    pub path: String,
    pub name: String,
    pub ext: String,
    pub size_str: String,
    pub is_dir: bool,
    pub children: Vec<ShelfItem>,
}

impl ShelfItem {
    pub fn from_path(path_str: &str) -> Self {
        let meta = std::fs::metadata(path_str).ok();
        let p = std::path::Path::new(path_str);
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path_str)
            .to_string();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size_str = if is_dir {
            "Folder".to_string()
        } else if let Some(m) = meta {
            let len = m.len();
            if len < 1024 {
                format!("{len} B")
            } else if len < 1024 * 1024 {
                format!("{:.1} KB", len as f64 / 1024.0)
            } else if len < 1024 * 1024 * 1024 {
                format!("{:.1} MB", len as f64 / (1024.0 * 1024.0))
            } else {
                format!("{:.1} GB", len as f64 / (1024.0 * 1024.0 * 1024.0))
            }
        } else {
            "--".to_string()
        };
        Self {
            path: path_str.to_string(),
            name,
            ext,
            size_str,
            is_dir,
            children: Vec::new(),
        }
    }

    pub fn is_group(&self) -> bool {
        !self.children.is_empty()
    }

    pub fn all_paths(&self) -> Vec<String> {
        if self.is_group() {
            self.children
                .iter()
                .filter(|c| !c.path.is_empty())
                .map(|c| c.path.clone())
                .collect()
        } else if !self.path.is_empty() {
            vec![self.path.clone()]
        } else {
            Vec::new()
        }
    }

    pub fn paths(&self) -> Vec<String> {
        if self.is_group() {
            self.children.iter().map(|c| c.path.clone()).collect()
        } else {
            vec![self.path.clone()]
        }
    }
}

pub(crate) fn serialize_shelf(items: &[ShelfItem]) -> String {
    items
        .iter()
        .map(|item| {
            if item.is_group() {
                format!(
                    "G\t{}\n",
                    item.children
                        .iter()
                        .map(|c| c.path.as_str())
                        .collect::<Vec<_>>()
                        .join("\t")
                )
            } else {
                format!("F\t{}\n", item.path)
            }
        })
        .collect()
}

pub(crate) fn parse_shelf(src: &str) -> Vec<ShelfItem> {
    let mut out = Vec::new();
    for line in src.lines() {
        let mut parts = line.split('\t');
        match parts.next() {
            Some("F") => {
                if let Some(p) = parts.next() {
                    if !p.is_empty() {
                        out.push(ShelfItem::from_path(p));
                    }
                }
            }
            Some("G") => {
                let children: Vec<ShelfItem> = parts
                    .filter(|p| !p.is_empty())
                    .map(ShelfItem::from_path)
                    .collect();
                if children.len() >= 2 {
                    out.push(ShelfItem {
                        path: String::new(),
                        name: format!("{} items", children.len()),
                        ext: String::new(),
                        size_str: "Group".into(),
                        is_dir: true,
                        children,
                    });
                } else if let Some(only) = children.into_iter().next() {
                    out.push(only);
                }
            }
            _ => {}
        }
    }
    out
}

pub(crate) fn load_shelf_items() -> Vec<ShelfItem> {
    let Some(path) = tasks::data_path("shelf.txt") else {
        return Vec::new();
    };
    let Ok(src) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_shelf(&src)
}

pub(crate) fn save_shelf_items(items: &[ShelfItem]) {
    tasks::write_data_async("shelf.txt", serialize_shelf(items));
}

// ── Damped spring integrators (2 ms fixed substeps) ──────────────────────────────────────────────
pub(crate) fn spring(
    pos: &mut f64,
    vel: &mut f64,
    target: f64,
    omega: f64,
    zeta: f64,
    dt: f64,
) -> bool {
    if (*pos - target).abs() < 0.0005 && vel.abs() < 0.005 {
        *pos = target;
        *vel = 0.0;
        return false;
    }
    let dt = dt.min(0.1);
    let steps = ((dt / 0.002).ceil() as usize).max(1);
    let h = dt / steps as f64;
    for _ in 0..steps {
        *vel += (-omega * omega * (*pos - target) - 2.0 * zeta * omega * *vel) * h;
        *pos += *vel * h;
    }
    true
}

pub(crate) fn spring_to(
    pos: &mut f64,
    vel: &mut f64,
    target: f64,
    omega: f64,
    zeta: f64,
    snap: bool,
    dt: f64,
) -> bool {
    if snap {
        let moving = *pos != target || *vel != 0.0;
        *pos = target;
        *vel = 0.0;
        moving
    } else {
        spring(pos, vel, target, omega, zeta, dt)
    }
}

// ── Win32 WakeEvent ──────────────────────────────────────────────────────────────────────────────
#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(attrs: *mut c_void, manual: i32, init: i32, name: *const u16) -> Handle;
    fn SetEvent(event: Handle) -> i32;
    fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
    fn CloseHandle(handle: Handle) -> i32;
}

pub(crate) struct WakeEvent(Handle);
unsafe impl Send for WakeEvent {}
unsafe impl Sync for WakeEvent {}

impl WakeEvent {
    pub fn new() -> Self {
        Self(unsafe { CreateEventW(null_mut(), 0, 0, std::ptr::null()) })
    }
    pub fn signal(&self) {
        if !self.0.is_null() {
            unsafe {
                SetEvent(self.0);
            }
        }
    }
    pub fn wait(&self, ms: u32) {
        if !self.0.is_null() {
            unsafe {
                WaitForSingleObject(self.0, ms);
            }
        } else {
            std::thread::sleep(Duration::from_millis(ms as u64));
        }
    }
    pub fn raw_handle(&self) -> Handle {
        self.0
    }
}

impl Drop for WakeEvent {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

// ── Pure adaptive backdrop capture policy ────────────────────────────────────────────────────────
/// Returns `Some(true)` to capture a fresh screen frame, `Some(false)` to re-blur the cached raw
/// texture on GPU without capturing, or `None` to wait.
pub(crate) fn backdrop_capture_action(
    has_frame: bool,
    params_dirty: bool,
    resizing: bool,
    in_motion: bool,
    active: bool,
    elapsed_ms: Option<u64>,
) -> Option<bool> {
    if !has_frame {
        let retry_due = elapsed_ms.is_none_or(|ms| ms >= BACKDROP_IDLE_MS);
        return if retry_due || params_dirty {
            Some(true)
        } else {
            None
        };
    }
    if resizing {
        return if params_dirty { Some(false) } else { None };
    }
    let interval = if active {
        BACKDROP_ACTIVE_MS
    } else if in_motion {
        BACKDROP_MOTION_MS
    } else {
        BACKDROP_IDLE_MS
    };
    if elapsed_ms.is_none_or(|ms| ms >= interval) {
        Some(true)
    } else if params_dirty {
        Some(false)
    } else {
        None
    }
}

/// True when `Frost`/`Aura`/`Slate` (<100% opacity, effective blur >= 1 px) needs desktop capture.
pub(crate) fn needs_backdrop_capture(
    smoke: bool,
    bg_style: u32,
    bg_opacity: u32,
    bg_blur: u32,
) -> bool {
    !smoke
        && bg_style <= 2
        && bg_opacity < 100
        && settings::effective_bg_blur(bg_style, bg_blur) > 0
}

/// Style base RGB `(r, g, b)` for 0=Frost, 1=Aura, 2=Slate, 3=OLED, 4=Image.
pub(crate) fn style_rgb(bg_style: u32, album_tint: (u32, u32, u32)) -> (u32, u32, u32) {
    match bg_style {
        0 => (14, 15, 18),
        1 => (
            (album_tint.0 / 5).min(48),
            (album_tint.1 / 5).min(48),
            (album_tint.2 / 5).min(48),
        ),
        2 => (26, 27, 30),
        _ => (0, 0, 0),
    }
}

/// Pure BGRA sub-rectangle flatness heuristic (used by `CoverWorker` on raw `Magnification.dll`
/// BGRA frames using Windows Magnification API without GDI surface copies).
pub(crate) fn is_flat_bgra_subrect(
    bgra: &[u8],
    stride_px: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
) -> bool {
    if w == 0 || h == 0 || stride_px == 0 {
        return true;
    }
    let first_idx = (y0 * stride_px + x0) * 4;
    if first_idx + 3 >= bgra.len() {
        return true;
    }
    let (b0, g0, r0) = (
        bgra[first_idx] as i32,
        bgra[first_idx + 1] as i32,
        bgra[first_idx + 2] as i32,
    );
    let mut diff_count = 0usize;
    let total = w * h;
    let limit = (total / 40).max(4);
    for dy in 0..h {
        let row_start = ((y0 + dy) * stride_px + x0) * 4;
        if row_start + w * 4 > bgra.len() {
            break;
        }
        for dx in 0..w {
            let i = row_start + dx * 4;
            let db = (bgra[i] as i32 - b0).abs();
            let dg = (bgra[i + 1] as i32 - g0).abs();
            let dr = (bgra[i + 2] as i32 - r0).abs();
            if db.max(dg).max(dr) > 14 {
                diff_count += 1;
                if diff_count > limit {
                    return false;
                }
            }
        }
    }
    true
}

// ── GPU-ready worker message types ───────────────────────────────────────────────────────────────
pub(crate) struct BackdropFrame {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
    pub changed: bool,
}

pub(crate) struct CustomBgFrame {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

pub(crate) struct QuickIconRgba {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

// ── Magnification.dll self-excluding grabber (shared by BackdropWorker & CoverWorker) ───────────
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
struct MagImageHeader {
    width: u32,
    height: u32,
    format: [u8; 16],
    stride: u32,
    offset: u32,
    cb_size: usize,
}

type MagImageScalingCallback = unsafe extern "system" fn(
    hwnd: Hwnd,
    srcdata: *mut c_void,
    srcheader: MagImageHeader,
    destdata: *mut c_void,
    destheader: MagImageHeader,
    unclipped: ScreenRect,
    clipped: ScreenRect,
    dirty: Handle,
) -> i32;

const MW_FILTERMODE_EXCLUDE: u32 = 0;

struct MagApi {
    init: unsafe extern "system" fn() -> i32,
    uninit: unsafe extern "system" fn() -> i32,
    set_source: unsafe extern "system" fn(Hwnd, ScreenRect) -> i32,
    set_filter_list: unsafe extern "system" fn(Hwnd, u32, i32, *mut Hwnd) -> i32,
    set_scaling_callback: unsafe extern "system" fn(Hwnd, Option<MagImageScalingCallback>) -> i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *const c_void;
    fn GetModuleHandleW(name: *const u16) -> Handle;
}

#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Hwnd,
        menu: Handle,
        inst: Handle,
        param: *mut c_void,
    ) -> Hwnd;
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn InvalidateRect(hwnd: Hwnd, rect: *const ScreenRect, erase: i32) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

impl MagApi {
    unsafe fn load() -> Option<Self> {
        let m = LoadLibraryW(wide("Magnification.dll").as_ptr());
        if m.is_null() {
            return None;
        }
        let init = GetProcAddress(m, b"MagInitialize\0".as_ptr());
        let uninit = GetProcAddress(m, b"MagUninitialize\0".as_ptr());
        let set_source = GetProcAddress(m, b"MagSetWindowSource\0".as_ptr());
        let set_filter_list = GetProcAddress(m, b"MagSetWindowFilterList\0".as_ptr());
        let set_scaling_callback = GetProcAddress(m, b"MagSetImageScalingCallback\0".as_ptr());
        if init.is_null()
            || uninit.is_null()
            || set_source.is_null()
            || set_filter_list.is_null()
            || set_scaling_callback.is_null()
        {
            return None;
        }
        Some(Self {
            init: std::mem::transmute(init),
            uninit: std::mem::transmute(uninit),
            set_source: std::mem::transmute(set_source),
            set_filter_list: std::mem::transmute(set_filter_list),
            set_scaling_callback: std::mem::transmute(set_scaling_callback),
        })
    }
}

struct MagCtx {
    bgra: Vec<u8>,
    w: usize,
    h: usize,
    got_frame: bool,
}

thread_local! {
    static MAG_TLS: std::cell::Cell<*mut MagCtx> = const { std::cell::Cell::new(null_mut()) };
}

unsafe extern "system" fn mag_cb(
    _hwnd: Hwnd,
    srcdata: *mut c_void,
    srcheader: MagImageHeader,
    _destdata: *mut c_void,
    _destheader: MagImageHeader,
    _unclipped: ScreenRect,
    _clipped: ScreenRect,
    _dirty: Handle,
) -> i32 {
    let ptr = MAG_TLS.with(|c| c.get());
    if ptr.is_null() || srcdata.is_null() {
        return 0;
    }
    let ctx = &mut *ptr;
    let sw = srcheader.width as usize;
    let sh = srcheader.height as usize;
    let stride = srcheader.stride as usize;
    let offset = srcheader.offset as usize;
    if sw == 0 || sh == 0 || stride < sw * 4 || ctx.w == 0 || ctx.h == 0 {
        return 0;
    }
    let needed = offset.saturating_add(stride.saturating_mul(sh));
    if srcheader.cb_size < needed {
        return 0;
    }
    let src = std::slice::from_raw_parts(srcdata.cast::<u8>(), srcheader.cb_size);
    ctx.bgra.resize(ctx.w * ctx.h * 4, 0);
    for y in 0..ctx.h {
        let sy = y.min(sh - 1);
        let row_off = offset + sy * stride;
        for x in 0..ctx.w {
            let sx = x.min(sw - 1);
            let si = row_off + sx * 4;
            let di = (y * ctx.w + x) * 4;
            ctx.bgra[di] = src[si];
            ctx.bgra[di + 1] = src[si + 1];
            ctx.bgra[di + 2] = src[si + 2];
            ctx.bgra[di + 3] = 255;
        }
    }
    ctx.got_frame = true;
    1
}

/// Self-excluding screen grabber via `Magnification.dll` (`MagSetWindowFilterList`).
pub(crate) struct MagnifierGrabber {
    api: Option<MagApi>,
    initialized: bool,
    failed: bool,
    host_hwnd: Hwnd,
    mag_hwnd: Hwnd,
    w: i32,
    h: i32,
    excluded: Hwnd,
    ctx: MagCtx,
}

impl MagnifierGrabber {
    pub fn new() -> Self {
        Self {
            api: None,
            initialized: false,
            failed: false,
            host_hwnd: null_mut(),
            mag_hwnd: null_mut(),
            w: 0,
            h: 0,
            excluded: null_mut(),
            ctx: MagCtx {
                bgra: Vec::new(),
                w: 0,
                h: 0,
                got_frame: false,
            },
        }
    }

    unsafe fn ensure_init(&mut self, w: i32, h: i32) -> bool {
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
                    0x0010 | 0x0004 | 0x0002,
                );
                SetWindowPos(
                    self.mag_hwnd,
                    null_mut(),
                    0,
                    0,
                    w,
                    h,
                    0x0010 | 0x0004 | 0x0002,
                );
                self.w = w;
                self.h = h;
            }
            return true;
        }
        let Some(api) = MagApi::load() else {
            self.failed = true;
            return false;
        };
        if (api.init)() == 0 {
            self.failed = true;
            return false;
        }
        self.initialized = true;
        let inst = GetModuleHandleW(std::ptr::null());
        let host_hwnd = CreateWindowExW(
            0x0800_0000 | 0x80000 | 0x80 | 0x20,
            wide("STATIC").as_ptr(),
            wide("WispMagHost").as_ptr(),
            0x8000_0000,
            0,
            0,
            w,
            h,
            null_mut(),
            null_mut(),
            inst,
            null_mut(),
        );
        if host_hwnd.is_null() {
            self.api = Some(api);
            self.failed = true;
            self.cleanup();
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
            inst,
            null_mut(),
        );
        if mag_hwnd.is_null() || (api.set_scaling_callback)(mag_hwnd, Some(mag_cb)) == 0 {
            self.host_hwnd = host_hwnd;
            self.mag_hwnd = mag_hwnd;
            self.api = Some(api);
            self.failed = true;
            self.cleanup();
            return false;
        }
        self.api = Some(api);
        self.host_hwnd = host_hwnd;
        self.mag_hwnd = mag_hwnd;
        self.w = w;
        self.h = h;
        true
    }

    unsafe fn cleanup(&mut self) {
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
    }

    pub unsafe fn grab_bgra(&mut self, area: ScreenRect, exclude_hwnd: Hwnd) -> Option<&[u8]> {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        if w <= 0 || h <= 0 || exclude_hwnd.is_null() || !self.ensure_init(w, h) {
            return None;
        }
        let api = self.api.as_ref()?;
        if self.excluded != exclude_hwnd {
            let mut list = [exclude_hwnd];
            if (api.set_filter_list)(self.mag_hwnd, MW_FILTERMODE_EXCLUDE, 1, list.as_mut_ptr())
                == 0
            {
                self.failed = true;
                self.cleanup();
                return None;
            }
            self.excluded = exclude_hwnd;
        }
        self.ctx.w = w as usize;
        self.ctx.h = h as usize;
        self.ctx.got_frame = false;
        MAG_TLS.with(|c| c.set(&mut self.ctx as *mut MagCtx));
        let ok = (api.set_source)(self.mag_hwnd, area) != 0;
        if ok {
            InvalidateRect(self.mag_hwnd, std::ptr::null(), 0);
            UpdateWindow(self.mag_hwnd);
        }
        MAG_TLS.with(|c| c.set(null_mut()));
        if ok && self.ctx.got_frame {
            Some(&self.ctx.bgra)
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

/// Raw-BGRA background capture worker feeding the GPU Dual Kawase blur pass.
pub(crate) struct BackdropJob {
    pub exclude_hwnd: usize,
    pub x0: i32,
    pub y0: i32,
    pub w: u32,
    pub h: u32,
    pub force_output: bool,
}

pub(crate) struct BackdropWorker {
    pub tx: mpsc::Sender<BackdropJob>,
    pub rx: mpsc::Receiver<BackdropFrame>,
}

impl BackdropWorker {
    pub fn start(wake: Arc<WakeEvent>, busy: Arc<AtomicBool>) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<BackdropJob>();
        let (res_tx, res_rx) = mpsc::channel::<BackdropFrame>();
        let _ = std::thread::Builder::new()
            .name("wisp-backdrop-gpu".into())
            .spawn(move || unsafe {
                let mut grabber = MagnifierGrabber::new();
                let mut last_shot: Vec<u8> = Vec::new();
                let mut last_dims = (0u32, 0u32);
                while let Ok(mut job) = job_rx.recv() {
                    while let Ok(newer) = job_rx.try_recv() {
                        job = newer;
                    }
                    let area = ScreenRect {
                        left: job.x0,
                        top: job.y0,
                        right: job.x0 + job.w as i32,
                        bottom: job.y0 + job.h as i32,
                    };
                    if let Some(raw) = grabber.grab_bgra(area, job.exclude_hwnd as Hwnd) {
                        let changed = last_dims != (job.w, job.h) || last_shot.as_slice() != raw;
                        if changed || job.force_output {
                            last_dims = (job.w, job.h);
                            last_shot.clear();
                            last_shot.extend_from_slice(raw);
                            let _ = res_tx.send(BackdropFrame {
                                w: job.w,
                                h: job.h,
                                bgra: last_shot.clone(),
                                changed,
                            });
                            wake.signal();
                        }
                    }
                    busy.store(false, Ordering::Release);
                }
            });
        Self {
            tx: job_tx,
            rx: res_rx,
        }
    }
}

/// Self-excluding Minimal-mode coverage worker using `MagnifierGrabber`.
pub(crate) struct CoverJob {
    pub own_hwnd: usize,
    pub bbox: ScreenRect,
    pub areas: Vec<ScreenRect>,
    pub generation: u64,
}

pub(crate) struct CoverResult {
    pub generation: u64,
    pub covers: bool,
}

pub(crate) struct CoverWorker {
    pub tx: mpsc::Sender<CoverJob>,
    pub rx: mpsc::Receiver<CoverResult>,
}

impl CoverWorker {
    pub fn start(wake: Arc<WakeEvent>) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<CoverJob>();
        let (res_tx, res_rx) = mpsc::channel::<CoverResult>();
        let _ = std::thread::Builder::new()
            .name("wisp-cover-mag".into())
            .spawn(move || unsafe {
                let mut grabber = MagnifierGrabber::new();
                while let Ok(mut job) = job_rx.recv() {
                    while let Ok(newer) = job_rx.try_recv() {
                        job = newer;
                    }
                    let bw = (job.bbox.right - job.bbox.left).max(0) as usize;
                    let covers =
                        if let Some(buf) = grabber.grab_bgra(job.bbox, job.own_hwnd as Hwnd) {
                            !job.areas.iter().all(|a| {
                                let aw = (a.right - a.left).max(0) as usize;
                                let ah = (a.bottom - a.top).max(0) as usize;
                                let x0 = (a.left - job.bbox.left).max(0) as usize;
                                let y0 = (a.top - job.bbox.top).max(0) as usize;
                                is_flat_bgra_subrect(buf, bw, x0, y0, aw, ah)
                            })
                        } else {
                            false
                        };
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
            });
        Self {
            tx: job_tx,
            rx: res_rx,
        }
    }
}

/// Decodes and crops custom `background.png` into raw BGRA off the UI thread (GPU applies blur & dim).
pub(crate) struct CustomBgJob {
    pub path: String,
    pub copy_to: Option<std::path::PathBuf>,
    pub target_w: u32,
    pub target_h: u32,
    pub pos: u32,
    pub generation: u64,
    pub set_style_image: bool,
}

pub(crate) struct CustomBgReply {
    pub generation: u64,
    pub set_style_image: bool,
    pub frame: Option<CustomBgFrame>,
}

pub(crate) struct CustomBgWorker {
    pub tx: mpsc::Sender<CustomBgJob>,
    pub rx: mpsc::Receiver<CustomBgReply>,
}

impl CustomBgWorker {
    pub fn start(wake: Arc<WakeEvent>) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<CustomBgJob>();
        let (res_tx, res_rx) = mpsc::channel::<CustomBgReply>();
        let _ = std::thread::Builder::new()
            .name("wisp-custom-bg".into())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    let frame =
                        decode_crop_custom_bg(&job.path, job.target_w, job.target_h, job.pos);
                    if frame.is_some() {
                        if let Some(dest) = &job.copy_to {
                            let _ = std::fs::copy(&job.path, dest);
                        }
                    }
                    if res_tx
                        .send(CustomBgReply {
                            generation: job.generation,
                            set_style_image: job.set_style_image,
                            frame,
                        })
                        .is_err()
                    {
                        break;
                    }
                    wake.signal();
                }
            });
        Self {
            tx: job_tx,
            rx: res_rx,
        }
    }
}

pub(crate) fn decode_crop_custom_bg(
    path: &str,
    target_w: u32,
    target_h: u32,
    pos: u32,
) -> Option<CustomBgFrame> {
    if target_w == 0 || target_h == 0 {
        return None;
    }
    let img = image::open(path).ok()?.to_rgba8();
    let (sw, sh) = img.dimensions();
    if sw == 0 || sh == 0 {
        return None;
    }
    let scale = (target_w as f64 / sw as f64).max(target_h as f64 / sh as f64);
    let rw = ((sw as f64 * scale).ceil() as u32).max(target_w);
    let rh = ((sh as f64 * scale).ceil() as u32).max(target_h);
    let resized = image::imageops::resize(&img, rw, rh, image::imageops::FilterType::Triangle);
    let x0 = (rw - target_w) / 2;
    let y0 = match pos {
        1 => 0,
        2 => rh - target_h,
        _ => (rh - target_h) / 2,
    };
    let mut bgra = Vec::with_capacity((target_w * target_h * 4) as usize);
    for y in 0..target_h {
        for x in 0..target_w {
            let p = resized.get_pixel(x0 + x, y0 + y).0;
            bgra.push(p[2]);
            bgra.push(p[1]);
            bgra.push(p[0]);
            bgra.push(255);
        }
    }
    Some(CustomBgFrame {
        w: target_w,
        h: target_h,
        bgra,
    })
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub(crate) struct SystemTime {
    pub year: u16,
    pub month: u16,
    pub weekday: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millisecond: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(time: *mut SystemTime);
}

pub(crate) fn local_now() -> SystemTime {
    let mut t = SystemTime::default();
    unsafe {
        GetLocalTime(&mut t);
    }
    t
}

pub(crate) fn format_clock_str(clock_24h: bool) -> String {
    let t = local_now();
    if clock_24h {
        format!("{:02}:{:02}", t.hour, t.minute)
    } else {
        let h12 = match t.hour % 12 {
            0 => 12,
            h => h,
        };
        let suffix = if t.hour >= 12 { "PM" } else { "AM" };
        format!("{h12}:{:02} {suffix}", t.minute)
    }
}

pub(crate) fn format_mmss(secs: f64) -> String {
    let total = secs.max(0.0).ceil() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}

pub(crate) fn format_media_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

/// Core pure application state for the `egui + wgpu` UI.
pub(crate) struct AppState {
    pub settings: settings::Settings,
    pub scale: f64,
    pub smoke: bool,
    pub reduced_motion: bool,
    pub fullscreen_mode: HostFullscreen,

    // Expansion & tab morph springs
    pub expanded: bool,
    pub progress: f64,
    pub velocity: f64,
    pub active_tab: usize,
    pub tab_from: usize,
    pub tab_to: usize,
    pub tab_t: f64,
    pub tab_v: f64,
    pub panel_w: f64,
    pub panel_wv: f64,
    pub panel_h: f64,
    pub panel_hv: f64,

    // Collapsed / Floating Island springs & state
    pub play_progress: f64,
    pub play_vel: f64,
    pub timer_t: f64,
    pub timer_vel: f64,
    pub mini_t: f64,
    pub mini_v: f64,
    pub covered: bool,
    pub notice_t: f64,
    pub notice_v: f64,
    pub notice_until: Option<Instant>,
    pub notice: Option<notify::Notice>,
    pub island_t: f64,
    pub island_v: f64,
    pub island_center_override: IslandCenterOverride,
    pub pomo_center_t: f64,
    pub pomo_center_v: f64,
    pub bubble_r_t: f64,
    pub bubble_r_v: f64,
    pub bubble_l_t: f64,
    pub bubble_l_v: f64,
    pub bubble_r_kind: BubbleKind,
    pub bubble_l_kind: BubbleKind,
    pub bubble_r_hover: f64,
    pub bubble_r_hover_v: f64,
    pub bubble_l_hover: f64,
    pub bubble_l_hover_v: f64,
    pub bubble_hovered: i8,
    pub island_top_bridge_hold: bool,
    pub island_hover_suppress_until: Option<Instant>,

    // Media & lyrics
    pub media: media::Media,
    pub lyrics: lyrics::Status,
    pub lyrics_on: bool,
    pub lyrics_t: f64,
    pub lyrics_tv: f64,
    pub clyric_t: f64,
    pub clyric_tv: f64,
    pub lyric_w: f64,
    pub lyric_wv: f64,
    pub lyric_w_target: f64,
    pub lyric_scroll: f64,
    pub lyric_scroll_v: f64,
    pub lyric_manual: bool,
    pub lyric_manual_at: Option<Instant>,
    pub play_pos: f64,
    pub album_tint: (u32, u32, u32),
    pub vol_level: f32,
    pub vol_muted: bool,

    // Domain models
    pub pomo: tasks::Pomodoro,
    pub calendar: tasks::CalendarState,
    pub todos: Vec<tasks::Todo>,
    pub shelf_items: Vec<ShelfItem>,
    pub active_folder: Option<usize>,
    pub shelf_drag_over: bool,
    pub quick_items: Vec<tasks::QuickItem>,
    pub quick_add_mode: bool,
    pub quick_add_t: f64,
    pub quick_add_tv: f64,
    pub notif_history: Vec<notify::Notice>,
    pub notif_unread: bool,
    pub updater: updater::Updater,
    pub autostart: bool,

    // Native `egui::TextEdit` buffers & focus tracking (replaces `todo_input.rs`)
    pub todo_input: String,
    pub cal_editing: bool,
    pub cal_input: String,
    pub cal_time: Option<u32>,
    pub cal_editing_id: Option<u64>,
    pub cal_end: String,
    pub quick_search: String,
    pub quick_name_input: String,
    pub quick_cmd_input: String,
    pub text_focus: TextFocusTarget,
    pub request_text_focus: Option<TextFocusTarget>,
    pub modal_dialog_open: bool,

    // Header hover springs & switches
    pub header_hover_x: f64,
    pub header_hover_w: f64,
    pub header_hover_a: f64,
    pub header_hover_xv: f64,
    pub header_hover_wv: f64,
    pub header_hover_av: f64,
    pub switch_t: [f64; 7],
    pub switch_v: [f64; 7],

    // Backdrop & pacing state
    pub backdrop_has_frame: bool,
    pub backdrop_params_dirty: bool,
    pub backdrop_at: Option<Instant>,
    pub backdrop_active_until: Option<Instant>,
    pub bg_custom_exists: bool,
    pub bg_custom_loaded: bool,
    pub settings_open: bool,
    pub clock_start: Instant,
    pub pace: Arc<AtomicU32>,
    pub wake: Arc<WakeEvent>,
    pub ticks: u64,
    pub quick_icons: HashMap<String, QuickIconRgba>,
}

impl AppState {
    pub fn new(loaded_settings: settings::Settings, scale: f64, smoke: bool) -> Self {
        let island_init = if loaded_settings.notch_style == 1 {
            1.0
        } else {
            0.0
        };
        let now = local_now();
        let mut pomo = tasks::Pomodoro::new();
        pomo.set_minutes(loaded_settings.pomo_minutes);
        let schedules = if smoke {
            Vec::new()
        } else {
            tasks::load_schedules()
        };
        let todos = if smoke {
            Vec::new()
        } else {
            tasks::load_todos()
        };
        let quick_items = if smoke {
            tasks::default_quick_items()
        } else {
            tasks::load_quick_items()
        };
        let shelf_items = if smoke {
            Vec::new()
        } else {
            load_shelf_items()
        };
        Self {
            settings: loaded_settings,
            scale: scale.max(0.5),
            smoke,
            reduced_motion: false,
            fullscreen_mode: HostFullscreen::None,
            expanded: false,
            progress: 0.0,
            velocity: 0.0,
            active_tab: TAB_MUSIC,
            tab_from: TAB_MUSIC,
            tab_to: TAB_MUSIC,
            tab_t: 1.0,
            tab_v: 0.0,
            panel_w: NP_W,
            panel_wv: 0.0,
            panel_h: EXP_H,
            panel_hv: 0.0,
            play_progress: 0.0,
            play_vel: 0.0,
            timer_t: 0.0,
            timer_vel: 0.0,
            mini_t: 0.0,
            mini_v: 0.0,
            covered: false,
            notice_t: 0.0,
            notice_v: 0.0,
            notice_until: None,
            notice: None,
            island_t: island_init,
            island_v: 0.0,
            island_center_override: IslandCenterOverride::Auto,
            pomo_center_t: 0.0,
            pomo_center_v: 0.0,
            bubble_r_t: 0.0,
            bubble_r_v: 0.0,
            bubble_l_t: 0.0,
            bubble_l_v: 0.0,
            bubble_r_kind: BubbleKind::None,
            bubble_l_kind: BubbleKind::None,
            bubble_r_hover: 0.0,
            bubble_r_hover_v: 0.0,
            bubble_l_hover: 0.0,
            bubble_l_hover_v: 0.0,
            bubble_hovered: 0,
            island_top_bridge_hold: false,
            island_hover_suppress_until: None,
            media: media::Media::default(),
            lyrics: lyrics::Status::NotFound,
            lyrics_on: false,
            lyrics_t: 0.0,
            lyrics_tv: 0.0,
            clyric_t: 0.0,
            clyric_tv: 0.0,
            lyric_w: COL_W,
            lyric_wv: 0.0,
            lyric_w_target: COL_W,
            lyric_scroll: -1.0,
            lyric_scroll_v: 0.0,
            lyric_manual: false,
            lyric_manual_at: None,
            play_pos: 0.0,
            album_tint: (120, 160, 220),
            vol_level: -1.0,
            vol_muted: false,
            pomo,
            calendar: tasks::CalendarState::new(
                now.year as i32,
                now.month as u32,
                now.day as u32,
                schedules,
            ),
            todos,
            shelf_items,
            active_folder: None,
            shelf_drag_over: false,
            quick_items,
            quick_add_mode: false,
            quick_add_t: 0.0,
            quick_add_tv: 0.0,
            notif_history: Vec::new(),
            notif_unread: false,
            updater: updater::Updater::new(!smoke),
            autostart: false,
            todo_input: String::new(),
            cal_editing: false,
            cal_input: String::new(),
            cal_time: Some(9 * 60),
            cal_editing_id: None,
            cal_end: String::new(),
            quick_search: String::new(),
            quick_name_input: String::new(),
            quick_cmd_input: String::new(),
            text_focus: TextFocusTarget::None,
            request_text_focus: None,
            modal_dialog_open: false,
            header_hover_x: 0.0,
            header_hover_w: 0.0,
            header_hover_a: 0.0,
            header_hover_xv: 0.0,
            header_hover_wv: 0.0,
            header_hover_av: 0.0,
            switch_t: [0.0; 7],
            switch_v: [0.0; 7],
            backdrop_has_frame: false,
            backdrop_params_dirty: false,
            backdrop_at: None,
            backdrop_active_until: None,
            bg_custom_exists: false,
            bg_custom_loaded: false,
            settings_open: false,
            clock_start: Instant::now(),
            pace: Arc::new(AtomicU32::new(PACE_IDLE)),
            wake: Arc::new(WakeEvent::new()),
            ticks: 0,
            quick_icons: HashMap::new(),
        }
    }

    pub fn is_island(&self) -> bool {
        self.settings.notch_style == 1
    }

    pub fn top_y_now(&self) -> f64 {
        island::top_y(self.island_t, self.mini_t, self.progress, self.notice_t)
    }

    pub fn center_timer_t(&self) -> f64 {
        self.timer_t + (self.pomo_center_t - self.timer_t) * self.island_t.clamp(0.0, 1.0)
    }

    pub fn page_w(tab: usize) -> f64 {
        match tab {
            TAB_MUSIC => NP_W,
            TAB_CAL => CAL_W,
            TAB_TODO => TODO_W,
            TAB_POMO => POMO_W,
            TAB_SHELF => EXP_W,
            TAB_QUICK => QUICK_W,
            _ => NOTIF_W,
        }
    }

    pub fn page_h(&self, tab: usize) -> f64 {
        match tab {
            TAB_MUSIC if self.lyrics_on => NP_LYRICS_H,
            TAB_CAL => CAL_H,
            TAB_QUICK => QUICK_H,
            TAB_NOTIF => NOTIF_H,
            _ => EXP_H,
        }
    }

    pub fn notice_shown(&self) -> bool {
        self.notice_until.is_some() && !self.expanded
    }

    pub fn lyric_target(&self) -> f64 {
        if let lyrics::Status::Synced(lines) = &self.lyrics {
            let mut idx = -1.0;
            for (i, l) in lines.iter().enumerate() {
                if self.play_pos >= l.time {
                    idx = i as f64;
                } else {
                    break;
                }
            }
            idx
        } else {
            -1.0
        }
    }

    pub fn island_lyrics_priority(&self) -> bool {
        self.settings.collapsed_lyrics
            && self.lyrics_on
            && self.media.playing
            && matches!(
                self.lyrics,
                lyrics::Status::Synced(_) | lyrics::Status::Loading
            )
    }

    pub fn island_slots(&self) -> IslandSlots {
        let collapsed_clean = !self.expanded
            && !self.notice_shown()
            && !self.covered
            && self.mini_t < 0.05
            && self.progress < 0.05;
        island::resolve_island_slots(
            self.is_island(),
            collapsed_clean,
            self.pomo.active(),
            self.media.playing,
            self.notif_unread && !self.notif_history.is_empty(),
            self.island_lyrics_priority(),
            self.island_center_override,
        )
    }

    pub fn collapsed_lyrics_active(&self) -> bool {
        self.settings.collapsed_lyrics
            && self.lyrics_on
            && self.media.playing
            && !(self.is_island() && self.island_slots().center_pomo)
            && matches!(self.lyrics, lyrics::Status::Synced(_))
            && self.lyric_target() >= 0.0
    }

    pub fn col_base_w(&self) -> f64 {
        let notch_w = CLOCK_W
            + (COL_W - CLOCK_W) * self.play_progress.max(self.timer_t)
            + (self.lyric_w - COL_W).max(0.0) * self.clyric_t;
        let ib = self.island_t.clamp(0.0, 1.0);
        if ib <= 0.001 {
            return notch_w;
        }
        let music_w = CLOCK_W
            + (COL_W - CLOCK_W) * self.play_progress
            + (self.lyric_w - COL_W).max(0.0) * self.clyric_t;
        let island_w = music_w + (island::ISLAND_POMO_W - music_w) * self.pomo_center_t;
        notch_w + (island_w - notch_w) * ib
    }

    pub fn col_w_now(&self) -> f64 {
        let base = self.col_base_w();
        let mini = base + (MINI_W - base) * self.mini_t;
        mini + (NOTICE_W - mini) * self.notice_t.max(0.0)
    }

    pub fn col_h_now(&self) -> f64 {
        let mini = COL_H + (MINI_H - COL_H) * self.mini_t;
        mini + (NOTICE_H - mini) * self.notice_t.max(0.0)
    }

    pub fn main_pill_w_now(&self) -> f64 {
        let c = self.col_w_now();
        c + (self.panel_w - c) * self.progress
    }

    pub fn panel_w_now(&self) -> f64 {
        self.island_geometry().total_w
    }

    pub fn panel_h_now(&self) -> f64 {
        let c = self.col_h_now();
        (c + (self.panel_h - c) * self.progress).min(CANVAS_H)
    }

    pub fn island_geometry(&self) -> IslandGeometry {
        island::compute_island_geometry(
            self.is_island() || self.island_t > 0.001,
            self.main_pill_w_now(),
            self.panel_h_now(),
            self.bubble_l_t,
            self.bubble_r_t,
            self.progress,
            CANVAS_W,
        )
    }

    /// Logical left offset (`pt`) centering `island_geometry().total_w` inside the fixed `CANVAS_W` canvas.
    pub fn origin_x(&self) -> f64 {
        (CANVAS_W - self.island_geometry().total_w) * 0.5
    }

    pub fn reveal(&self) -> f64 {
        let t = ((self.progress - 0.35) / 0.65).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn collapsed_fade(&self) -> f64 {
        (1.0 - self.notice_t.clamp(0.0, 1.0) * 2.5).clamp(0.0, 1.0)
            * (1.0 - self.mini_t.clamp(0.0, 1.0) * 2.5).clamp(0.0, 1.0)
    }

    pub fn wake_motion(&self) {
        self.pace.store(PACE_MOTION, Ordering::Release);
        self.wake.signal();
    }

    pub fn apply_settings(&mut self) {
        self.backdrop_params_dirty = true;
        self.pomo.set_minutes(self.settings.pomo_minutes);
    }

    pub fn apply_quick_browse_path(&mut self, path: &str) {
        let trimmed: String = path.chars().take(QUICK_CMD_LIMIT).collect();
        self.quick_cmd_input = trimmed.clone();
        if self.quick_name_input.trim().is_empty() {
            if let Some(stem) = std::path::Path::new(&trimmed)
                .file_stem()
                .and_then(|s| s.to_str())
            {
                self.quick_name_input = stem.chars().take(64).collect();
            }
        }
    }

    pub fn merge_shelf_items(&mut self, from: usize, into: usize) {
        if from == into || from >= self.shelf_items.len() || into >= self.shelf_items.len() {
            return;
        }
        let moved = self.shelf_items.remove(from);
        let target_idx = if from < into { into - 1 } else { into };
        let target = &mut self.shelf_items[target_idx];
        if !target.is_group() {
            let first = target.clone();
            target.children = vec![first, moved];
            target.path.clear();
            target.is_dir = true;
            target.size_str = "Group".into();
        } else {
            target.children.push(moved);
        }
        target.name = format!("{} items", target.children.len());
    }

    pub fn remove_folder_child(&mut self, folder_idx: usize, child_idx: usize) {
        let Some(folder) = self.shelf_items.get_mut(folder_idx) else {
            return;
        };
        if child_idx >= folder.children.len() {
            return;
        }
        folder.children.remove(child_idx);
        if folder.children.len() <= 1 {
            if let Some(only) = folder.children.pop() {
                self.shelf_items[folder_idx] = only;
            } else {
                self.shelf_items.remove(folder_idx);
            }
            self.active_folder = None;
        } else {
            folder.name = format!("{} items", folder.children.len());
        }
    }

    /// Advances all damped springs by `dt` seconds. Returns `true` if any visual spring is active.
    pub fn advance(&mut self, dt: f64) -> bool {
        let dt = dt.clamp(0.001, 0.1);
        let snap = self.reduced_motion;

        if self.tab_to != self.active_tab {
            self.tab_from = self.tab_to;
            self.tab_to = self.active_tab;
            self.tab_t = 0.0;
            self.tab_v = 0.0;
        }

        let exp_target = if self.expanded { 1.0 } else { 0.0 };
        let mut moving = spring_to(
            &mut self.progress,
            &mut self.velocity,
            exp_target,
            19.0,
            0.9,
            snap,
            dt,
        );
        moving |= spring_to(&mut self.tab_t, &mut self.tab_v, 1.0, 22.0, 0.88, snap, dt);
        moving |= spring_to(
            &mut self.panel_w,
            &mut self.panel_wv,
            Self::page_w(self.active_tab),
            19.0,
            0.78,
            snap,
            dt,
        );
        let target_h = self.page_h(self.active_tab);
        moving |= spring_to(
            &mut self.panel_h,
            &mut self.panel_hv,
            target_h,
            19.0,
            0.85,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.play_progress,
            &mut self.play_vel,
            if self.media.playing { 1.0 } else { 0.0 },
            22.0,
            1.0,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.timer_t,
            &mut self.timer_vel,
            if self.pomo.active() { 1.0 } else { 0.0 },
            20.0,
            0.88,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.lyrics_t,
            &mut self.lyrics_tv,
            if self.lyrics_on { 1.0 } else { 0.0 },
            19.0,
            0.86,
            snap,
            dt,
        );

        if !self.is_island() || !self.pomo.active() || !self.media.playing {
            self.island_center_override = IslandCenterOverride::Auto;
        }

        // Smooth, subtly bouncy Notch <-> Island transition (omega = 16, zeta = 0.68).
        let island_goal = if self.is_island() { 1.0 } else { 0.0 };
        moving |= spring_to(
            &mut self.island_t,
            &mut self.island_v,
            island_goal,
            16.0,
            0.68,
            snap,
            dt,
        );

        let slots = self.island_slots();
        let pomo_center_active = if self.is_island() {
            slots.center_pomo
        } else {
            self.pomo.active()
        };
        moving |= spring_to(
            &mut self.pomo_center_t,
            &mut self.pomo_center_v,
            if pomo_center_active { 1.0 } else { 0.0 },
            20.0,
            0.86,
            snap,
            dt,
        );

        let bubble_count = usize::from(slots.left != BubbleKind::None)
            + usize::from(slots.right != BubbleKind::None);
        let notif_bubble = slots.left == BubbleKind::Notif || slots.right == BubbleKind::Notif;
        let clyric_active = self.collapsed_lyrics_active();
        let lyric_cap = island::effective_lyric_cap(
            self.is_island(),
            bubble_count,
            notif_bubble,
            NOTIF_W,
            MAX_LYRIC_W,
        );
        let lw_goal = if clyric_active {
            self.lyric_w_target.min(lyric_cap)
        } else {
            COL_W
        };
        moving |= spring_to(
            &mut self.clyric_t,
            &mut self.clyric_tv,
            if clyric_active { 1.0 } else { 0.0 },
            19.0,
            0.9,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.lyric_w,
            &mut self.lyric_wv,
            lw_goal,
            16.0,
            0.8,
            snap,
            dt,
        );

        if !self.lyric_manual {
            let lt = self.lyric_target();
            if lt >= 0.0 {
                if self.lyric_scroll < 0.0 {
                    self.lyric_scroll = lt;
                    self.lyric_scroll_v = 0.0;
                } else {
                    moving |= spring_to(
                        &mut self.lyric_scroll,
                        &mut self.lyric_scroll_v,
                        lt,
                        14.0,
                        0.9,
                        snap,
                        dt,
                    );
                }
            }
        }

        moving |= spring_to(
            &mut self.mini_t,
            &mut self.mini_v,
            if self.covered && !self.expanded {
                1.0
            } else {
                0.0
            },
            19.0,
            0.86,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.notice_t,
            &mut self.notice_v,
            if self.notice_until.is_some() {
                1.0
            } else {
                0.0
            },
            17.0,
            0.72,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.quick_add_t,
            &mut self.quick_add_tv,
            if self.quick_add_mode { 1.0 } else { 0.0 },
            22.0,
            0.86,
            snap,
            dt,
        );

        let br_target = if slots.right != BubbleKind::None {
            if slots.left == BubbleKind::None && self.bubble_l_kind == slots.right {
                self.bubble_l_kind = BubbleKind::None;
            }
            self.bubble_r_kind = slots.right;
            1.0
        } else {
            0.0
        };
        let bl_target = if slots.left != BubbleKind::None {
            self.bubble_l_kind = slots.left;
            1.0
        } else {
            0.0
        };
        moving |= spring_to(
            &mut self.bubble_r_t,
            &mut self.bubble_r_v,
            br_target,
            18.0,
            0.85,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.bubble_l_t,
            &mut self.bubble_l_v,
            bl_target,
            18.0,
            0.85,
            snap,
            dt,
        );
        if self.bubble_r_t < 0.005 && slots.right == BubbleKind::None {
            self.bubble_r_kind = BubbleKind::None;
        }
        if self.bubble_l_t < 0.005 && slots.left == BubbleKind::None {
            self.bubble_l_kind = BubbleKind::None;
        }
        moving |= spring_to(
            &mut self.bubble_r_hover,
            &mut self.bubble_r_hover_v,
            if self.bubble_hovered == 1 && self.bubble_r_t > 0.2 {
                1.0
            } else {
                0.0
            },
            24.0,
            0.9,
            snap,
            dt,
        );
        moving |= spring_to(
            &mut self.bubble_l_hover,
            &mut self.bubble_l_hover_v,
            if self.bubble_hovered == -1 && self.bubble_l_t > 0.2 {
                1.0
            } else {
                0.0
            },
            24.0,
            0.9,
            snap,
            dt,
        );

        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_worker_pixel_variance_detects_covered_strip_without_gdi() {
        let (w, h) = (40usize, 12usize);
        // Flat dark desktop wallpaper -> not covered (is_flat == true)
        let flat: Vec<u8> = [24u8, 22, 20, 255].repeat(w * h);
        assert!(is_flat_bgra_subrect(&flat, w, 0, 0, w, h));

        // Window chrome / text pixels in strip -> covered (is_flat == false)
        let mut busy = flat.clone();
        for x in 10..25 {
            let i = (5 * w + x) * 4;
            busy[i] = 240;
            busy[i + 1] = 240;
            busy[i + 2] = 240;
        }
        assert!(!is_flat_bgra_subrect(&busy, w, 0, 0, w, h));
    }

    #[test]
    fn backdrop_worker_skips_unchanged_raw_frames_and_adapts_cadence() {
        assert_eq!(
            backdrop_capture_action(false, false, true, true, false, None),
            Some(true)
        );
        assert_eq!(
            backdrop_capture_action(true, false, true, true, true, Some(500)),
            None
        );
        assert_eq!(
            backdrop_capture_action(true, true, true, true, true, Some(500)),
            Some(false)
        );
        assert_eq!(
            backdrop_capture_action(
                true,
                false,
                false,
                false,
                true,
                Some(BACKDROP_ACTIVE_MS - 1)
            ),
            None
        );
        assert_eq!(
            backdrop_capture_action(true, false, false, false, true, Some(BACKDROP_ACTIVE_MS)),
            Some(true)
        );
        assert_eq!(
            backdrop_capture_action(true, false, false, true, false, Some(BACKDROP_MOTION_MS)),
            Some(true)
        );
        assert_eq!(
            backdrop_capture_action(true, false, false, false, false, Some(BACKDROP_IDLE_MS - 1)),
            None
        );
        assert_eq!(
            backdrop_capture_action(true, false, false, false, false, Some(BACKDROP_IDLE_MS)),
            Some(true)
        );
    }

    #[test]
    fn island_priority_swap_and_bouncy_spring_preserved() {
        let mut s = AppState::new(settings::Settings::default(), 1.0, true);
        // Bouncy Notch -> Island spring overshoots > 1.02 then settles at 1.0
        s.settings.notch_style = 1;
        let mut max_it = 0.0_f64;
        for _ in 0..120 {
            s.advance(0.016);
            max_it = max_it.max(s.island_t);
        }
        assert!(
            max_it > 1.02 && max_it < 1.15,
            "expected gentle bounce overshoot, got {max_it}"
        );
        assert!((s.island_t - 1.0).abs() < 0.01);

        // Lyrics priority over Pomodoro
        s.settings.collapsed_lyrics = true;
        s.lyrics_on = true;
        s.media.playing = true;
        s.play_pos = 1.0;
        s.lyrics = lyrics::Status::Synced(vec![lyrics::Line {
            time: 0.0,
            text: "Amazing grace".into(),
        }]);
        s.pomo.toggle(Instant::now());
        for _ in 0..120 {
            s.advance(0.016);
        }
        assert_eq!(s.bubble_r_kind, BubbleKind::Pomo);
        assert!(s.collapsed_lyrics_active());
        assert!(s.pomo_center_t < 0.01);

        // Clicking Pomo swaps back to Pomodoro in center
        s.island_center_override = IslandCenterOverride::PreferPomo;
        for _ in 0..120 {
            s.advance(0.016);
        }
        assert_eq!(s.bubble_r_kind, BubbleKind::Music);
        assert!(s.pomo_center_t > 0.99);

        // Reduced motion snaps Notch <-> Island immediately
        s.reduced_motion = true;
        s.settings.notch_style = 0;
        s.advance(0.016);
        assert_eq!(s.island_t, 0.0);
    }
}
