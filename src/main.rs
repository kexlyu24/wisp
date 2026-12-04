#![windows_subsystem = "windows"]

mod diagnostics;
mod gpu;
mod host;
mod island;
mod lyrics;
mod media;
mod notify;
mod settings;
mod state;
mod tasks;
mod tray;
mod ui;
mod updater;
mod volume;
mod web_drop;

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use egui::PointerButton;

use crate::gpu::backdrop::BackdropGpu;
use crate::gpu::egui_pass::EguiPass;
use crate::gpu::silhouette::{SilhouettePass, SilhouetteUniforms};
use crate::gpu::surface::SurfaceHost;
use crate::gpu::GpuContext;
use crate::host::input::{current_win32_modifiers, Win32InputBridge};
use crate::host::ole_drop::{
    register_drop_target, revoke_drop_target, start_file_drag_out, DropTarget, WM_OLE_DRAG_DROP,
    WM_OLE_DRAG_ENTER, WM_OLE_DRAG_LEAVE, WM_OLE_DRAG_OVER, WM_OLE_WEB_DROP,
};
use crate::host::region::{
    apply_window_region, compute_active_region_shapes, ActiveRegionShapes, HostFullscreen,
    RegionInput,
};
use crate::host::{
    create_notch_window, position_notch_canvas, set_click_through, set_notch_text_activation, Hwnd,
    SETTINGS_W,
};
use crate::island::{BubbleKind, ISLAND_TOP_GAP};
use crate::settings::effective_bg_blur;
use crate::state::{
    backdrop_capture_action, local_now, needs_backdrop_capture, save_shelf_items, style_rgb,
    AppState, BackdropJob, BackdropWorker, CoverJob, CoverWorker, CustomBgJob, CustomBgWorker,
    ScreenRect, ShelfItem, TextFocusTarget, WakeEvent, CANVAS_H, CANVAS_W, CLOCK_W, COL_H, EXP_H,
    NP_W, PACE_AMBIENT, PACE_IDLE, PACE_MOTION, TAB_MUSIC, TAB_POMO, TAB_SHELF,
};
use crate::ui::settings::{is_titlebar_drag, SettingsActions, SettingsWindowGpu};
use crate::ui::UiActions;

const WM_TICK: u32 = 0x8001;
const WM_QUICK_BROWSE: u32 = 0x8009;
const WM_SETTINGS_IMPORT_BG: u32 = 0x800A;
const WM_SHELF_ADD_FILES: u32 = 0x800B;

const WM_DESTROY: u32 = 0x0002;
const WM_ACTIVATE: u32 = 0x0006;
const WM_CLOSE: u32 = 0x0010;
const WM_SETCURSOR: u32 = 0x0020;
const WM_MOUSEACTIVATE: u32 = 0x0021;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_NCHITTEST: u32 = 0x0084;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_CHAR: u32 = 0x0102;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
const WM_IME_COMPOSITION: u32 = 0x010F;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSEHWHEEL: u32 = 0x020E;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_DROPFILES: u32 = 0x0233;

const GCS_COMPSTR: u32 = 0x0008;
const GCS_RESULTSTR: u32 = 0x0800;

pub(crate) type Handle = *mut c_void;

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct WinPoint {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct WinMsg {
    hwnd: Hwnd,
    msg: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: WinPoint,
    lprivate: u32,
}

#[repr(C)]
struct TrackMouseEventStruct {
    size: u32,
    flags: u32,
    hwnd: Hwnd,
    hover_time: u32,
}

#[repr(C)]
struct OpenFileNameW {
    struct_size: u32,
    hwnd_owner: Hwnd,
    h_instance: Handle,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom_filter: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_file_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_extension: u16,
    def_ext: *const u16,
    cust_data: isize,
    hook: *mut c_void,
    template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[repr(C)]
struct ExceptionRecord {
    code: u32,
}

#[repr(C)]
struct ExceptionPointers {
    record: *mut ExceptionRecord,
}

#[link(name = "user32")]
extern "system" {
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn DispatchMessageW(msg: *const WinMsg) -> isize;
    fn GetCursorPos(pt: *mut WinPoint) -> i32;
    fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    fn GetForegroundWindow() -> Hwnd;
    fn GetMessageW(msg: *mut WinMsg, hwnd: Hwnd, min: u32, max: u32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn GetWindowRect(hwnd: Hwnd, rect: *mut WinRect) -> i32;
    fn IsIconic(hwnd: Hwnd) -> i32;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
    fn MessageBeep(kind: u32) -> i32;
    fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> i32;
    fn PostQuitMessage(code: i32);
    fn SetProcessDPIAware() -> i32;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, val: isize) -> isize;
    fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn SystemParametersInfoW(action: u32, param: u32, pv: *mut c_void, flags: u32) -> i32;
    fn TrackMouseEvent(tme: *mut TrackMouseEventStruct) -> i32;
    fn TranslateMessage(msg: *const WinMsg) -> i32;
    fn GetClassNameW(hwnd: Hwnd, buf: *mut u16, max: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attrs: *mut c_void, owner: i32, name: *const u16) -> Handle;
    fn CreateWaitableTimerExW(
        attrs: *mut c_void,
        name: *const u16,
        flags: u32,
        access: u32,
    ) -> Handle;
    fn SetWaitableTimer(
        timer: Handle,
        due_time: *const i64,
        period: i32,
        completion: *mut c_void,
        arg: *mut c_void,
        resume: i32,
    ) -> i32;
    fn WaitForMultipleObjects(count: u32, handles: *const Handle, wait_all: i32, ms: u32) -> u32;
    fn GetLastError() -> u32;
    fn CloseHandle(h: Handle) -> i32;
    pub(crate) fn LoadLibraryW(name: *const u16) -> Handle;
    pub(crate) fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    fn SetUnhandledExceptionFilter(
        handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32,
    ) -> *mut c_void;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(hwnd: Hwnd, attr: u32, pv: *mut c_void, cb: u32) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn OleInitialize(reserved: *mut c_void) -> i32;
    fn OleUninitialize();
}

#[link(name = "shell32")]
extern "system" {
    fn DragAcceptFiles(hwnd: Hwnd, accept: i32);
    fn DragQueryFileW(hdrop: Handle, idx: u32, buf: *mut u16, size: u32) -> u32;
    fn DragFinish(hdrop: Handle);
    fn ShellExecuteW(
        hwnd: Hwnd,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> Handle;
    fn SHQueryUserNotificationState(state: *mut u32) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

#[link(name = "imm32")]
extern "system" {
    fn ImmGetContext(hwnd: Hwnd) -> Handle;
    fn ImmReleaseContext(hwnd: Hwnd, himc: Handle) -> i32;
    fn ImmGetCompositionStringW(himc: Handle, index: u32, buf: *mut c_void, len: u32) -> i32;
}

unsafe extern "system" fn seh_filter(info: *mut ExceptionPointers) -> i32 {
    if !info.is_null() && !(*info).record.is_null() {
        diagnostics::crash((*(*info).record).code);
    }
    0
}

fn loword_i16(lp: isize) -> f32 {
    ((lp & 0xFFFF) as u16 as i16) as f32
}

fn hiword_i16(lp: isize) -> f32 {
    (((lp >> 16) & 0xFFFF) as u16 as i16) as f32
}

fn wheel_lines(wp: usize) -> f32 {
    let delta = ((wp >> 16) & 0xFFFF) as u16 as i16;
    (delta as f32 / 120.0) * 3.0
}

unsafe fn read_imm_string(hwnd: Hwnd, index: u32) -> Option<String> {
    let himc = ImmGetContext(hwnd);
    if himc.is_null() {
        return None;
    }
    let byte_len = ImmGetCompositionStringW(himc, index, null_mut(), 0);
    let result = if byte_len == 0 {
        Some(String::new())
    } else if byte_len > 0 {
        let mut units = vec![0u16; (byte_len as usize) / 2];
        let copied =
            ImmGetCompositionStringW(himc, index, units.as_mut_ptr().cast(), byte_len as u32);
        if copied >= 0 {
            units.truncate((copied as usize) / 2);
            Some(String::from_utf16_lossy(&units))
        } else {
            None
        }
    } else {
        None
    };
    ImmReleaseContext(hwnd, himc);
    result
}

unsafe fn query_reduced_motion(follow: bool) -> bool {
    if !follow {
        return false;
    }
    let mut anim: i32 = 1;
    // SPI_GETCLIENTAREAANIMATION = 0x1042
    if SystemParametersInfoW(0x1042, 0, (&mut anim as *mut i32).cast(), 0) != 0 {
        anim == 0
    } else {
        false
    }
}

unsafe fn detect_fullscreen_mode(own_hwnd: Hwnd, settings_hwnd: Hwnd) -> HostFullscreen {
    let mut quns: u32 = 0;
    // QUNS_RUNNING_D3D_FULL_SCREEN = 3 (covers exclusive & stretched 4:3 DX fullscreen)
    let quns_d3d = SHQueryUserNotificationState(&mut quns) == 0 && quns == 3;

    let fg = GetForegroundWindow();
    if fg.is_null()
        || fg == own_hwnd
        || fg == settings_hwnd
        || IsWindowVisible(fg) == 0
        || IsIconic(fg) != 0
    {
        return if quns_d3d {
            HostFullscreen::Exclusive
        } else {
            HostFullscreen::None
        };
    }
    let mut cloaked: u32 = 0;
    if DwmGetWindowAttribute(fg, 14, (&mut cloaked as *mut u32).cast(), 4) == 0 && cloaked != 0 {
        return HostFullscreen::None;
    }
    let mut cls = [0u16; 64];
    let n = GetClassNameW(fg, cls.as_mut_ptr(), cls.len() as i32);
    if n > 0 {
        let name = String::from_utf16_lossy(&cls[..n as usize]);
        if matches!(
            name.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return HostFullscreen::None;
        }
    }
    let mut r = WinRect::default();
    // Prefer DWMWA_EXTENDED_FRAME_BOUNDS (9) over GetWindowRect to exclude invisible shadow borders.
    if DwmGetWindowAttribute(
        fg,
        9,
        (&mut r as *mut WinRect).cast(),
        size_of::<WinRect>() as u32,
    ) != 0
        && GetWindowRect(fg, &mut r) == 0
    {
        return HostFullscreen::None;
    }
    let sw = GetSystemMetrics(0);
    let sh = GetSystemMetrics(1);
    let cx = (r.left + r.right) / 2;
    let cy = (r.top + r.bottom) / 2;
    let on_primary = cx >= 0 && cx < sw && cy >= 0 && cy < sh;
    if !on_primary {
        return if quns_d3d {
            HostFullscreen::Exclusive
        } else {
            HostFullscreen::None
        };
    }
    if quns_d3d {
        return HostFullscreen::Exclusive;
    }
    if r.left <= 0 && r.top <= 0 && r.right >= sw && r.bottom >= sh {
        let style = GetWindowLongPtrW(fg, -16) as u32; // GWL_STYLE
        let ex = GetWindowLongPtrW(fg, -20) as u32; // GWL_EXSTYLE
        const WS_CAPTION: u32 = 0x00C0_0000;
        const WS_EX_TOPMOST: u32 = 0x0000_0008;
        if (style & WS_CAPTION) == 0 && (ex & WS_EX_TOPMOST) != 0 {
            HostFullscreen::Exclusive
        } else if (style & WS_CAPTION) == 0 {
            HostFullscreen::Borderless
        } else {
            HostFullscreen::None
        }
    } else {
        HostFullscreen::None
    }
}

unsafe fn open_file_dialog(
    owner: Hwnd,
    filter_pairs: &[(&str, &str)],
    title: &str,
) -> Option<String> {
    let mut filter_w: Vec<u16> = Vec::new();
    for (desc, pat) in filter_pairs {
        filter_w.extend(desc.encode_utf16());
        filter_w.push(0);
        filter_w.extend(pat.encode_utf16());
        filter_w.push(0);
    }
    filter_w.push(0);

    let title_w = wide(title);
    let mut file_buf = vec![0u16; 1024];
    let mut ofn: OpenFileNameW = std::mem::zeroed();
    ofn.struct_size = size_of::<OpenFileNameW>() as u32;
    ofn.hwnd_owner = owner;
    ofn.filter = filter_w.as_ptr();
    ofn.filter_index = 1;
    ofn.file = file_buf.as_mut_ptr();
    ofn.max_file = file_buf.len() as u32;
    ofn.title = title_w.as_ptr();
    ofn.flags = 0x0008_0000 | 0x0000_1000 | 0x0000_0008; // EXPLORER | FILEMUSTEXIST | NOCHANGEDIR
    if GetOpenFileNameW(&mut ofn) != 0 {
        let end = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        let s = String::from_utf16_lossy(&file_buf[..end]);
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

unsafe fn shell_open(target: &str) {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return;
    }
    let op = wide("open");
    // Split quoted executable + optional arguments, or unquoted path/URL
    let (exe, params) = if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            (&rest[..end], rest[end + 1..].trim())
        } else {
            (trimmed, "")
        }
    } else if std::path::Path::new(trimmed).exists()
        || trimmed.contains("://")
        || trimmed.starts_with("shell:")
    {
        (trimmed, "")
    } else if let Some((head, tail)) = trimmed.split_once(char::is_whitespace) {
        (head, tail.trim())
    } else {
        (trimmed, "")
    };
    let file_w = wide(exe);
    let params_w = if params.is_empty() {
        None
    } else {
        Some(wide(params))
    };
    let res = ShellExecuteW(
        null_mut(),
        op.as_ptr(),
        file_w.as_ptr(),
        params_w.as_ref().map(|v| v.as_ptr()).unwrap_or(null()),
        null(),
        5,
    );
    if (res as usize) <= 32 {
        let cmd_w = wide("cmd.exe");
        let arg_w = wide(&format!("/C start \"\" {trimmed}"));
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            cmd_w.as_ptr(),
            arg_w.as_ptr(),
            null(),
            0,
        );
    }
}

unsafe fn shell_reveal_in_explorer(path: &str) {
    let op = wide("open");
    let exe = wide("explorer.exe");
    let arg = wide(&format!("/select,\"{path}\""));
    ShellExecuteW(
        null_mut(),
        op.as_ptr(),
        exe.as_ptr(),
        arg.as_ptr(),
        null(),
        5,
    );
}

fn argb_to_rgba_bytes(pixels: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() * 4);
    for &p in pixels {
        let a = ((p >> 24) & 0xFF) as u8;
        let r = ((p >> 16) & 0xFF) as u8;
        let g = ((p >> 8) & 0xFF) as u8;
        let b = (p & 0xFF) as u8;
        out.push(r);
        out.push(g);
        out.push(b);
        out.push(a);
    }
    out
}

fn dominant_tint(pixels: &[u32]) -> (u32, u32, u32) {
    let mut sr = 0u64;
    let mut sg = 0u64;
    let mut sb = 0u64;
    let mut cnt = 0u64;
    for &p in pixels.iter().step_by(8) {
        let r = (p >> 16) & 0xFF;
        let g = (p >> 8) & 0xFF;
        let b = p & 0xFF;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        if max_c > 48 && (max_c - min_c) > 18 {
            sr += r as u64;
            sg += g as u64;
            sb += b as u64;
            cnt += 1;
        }
    }
    if cnt == 0 {
        return (120, 160, 220);
    }
    (
        ((sr / cnt) as u32).clamp(60, 235),
        ((sg / cnt) as u32).clamp(60, 235),
        ((sb / cnt) as u32).clamp(60, 235),
    )
}

fn hash_pixels(pixels: &[u32]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &p in pixels.iter().step_by(17) {
        h ^= p as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^ (pixels.len() as u64)
}

fn build_notch_silhouette(
    state: &AppState,
    has_backdrop: bool,
    phys_w: u32,
    phys_h: u32,
) -> SilhouetteUniforms {
    let scale = state.scale.max(0.5) as f32;
    let geom = state.island_geometry();
    let origin_x = ((CANVAS_W - geom.total_w) * 0.5) as f32;
    let top_y = state.top_y_now() as f32;
    let panel_h = state.panel_h_now() as f32;
    let top_y_px = (top_y * scale).round() as i32;
    let use_island =
        island::use_island_silhouette(state.is_island() || state.island_t > 0.01, top_y_px);

    let pill_x_px = (origin_x + geom.main_x as f32) * scale;
    let pill_y_px = top_y * scale;
    let pill_w_px = geom.main_w as f32 * scale;
    let pill_h_px = panel_h * scale;

    let progress = state.progress as f32;
    let bot_r = ((panel_h * 0.5).min(18.0 + 8.0 * progress)) * scale;
    let top_r = if use_island { bot_r } else { 0.0 };
    let shoulder_r = if use_island { 0.0 } else { 6.0 * scale };

    let bubble_l = if let Some(b) = geom.left {
        [
            (origin_x + b.cx as f32) * scale,
            (top_y + b.cy as f32) * scale,
            b.r as f32 * scale,
            (state.bubble_l_t * (1.0 - state.progress)).clamp(0.0, 1.0) as f32,
        ]
    } else {
        [0.0; 4]
    };

    let bubble_r = if let Some(b) = geom.right {
        [
            (origin_x + b.cx as f32) * scale,
            (top_y + b.cy as f32) * scale,
            b.r as f32 * scale,
            (state.bubble_r_t * (1.0 - state.progress)).clamp(0.0, 1.0) as f32,
        ]
    } else {
        [0.0; 4]
    };

    // OLED (3) and collapsed pill use solid/opaque background; expanded glass/image uses blurred backdrop texture,
    // gracefully degrading glass styles (0/1/2) to premultiplied native DWM translucency while warming up.
    let use_backdrop_tex = has_backdrop && state.settings.bg_style != 3 && state.progress > 0.05;
    let (r, g, b) = style_rgb(state.settings.bg_style, state.album_tint);
    let bg_mode = if use_backdrop_tex { 1.0 } else { 0.0 };
    let fallback_alpha = if state.settings.bg_style <= 2 && !has_backdrop && state.progress > 0.05 {
        let op = (state.settings.bg_opacity.clamp(70, 100) as f32) / 100.0;
        1.0 + (op - 1.0) * progress
    } else {
        1.0
    };

    SilhouetteUniforms {
        canvas_scale_mode: [
            phys_w as f32,
            phys_h as f32,
            scale,
            if use_island { 1.0 } else { 0.0 },
        ],
        pill_rect: [pill_x_px, pill_y_px, pill_w_px, pill_h_px],
        pill_radii: [top_r, bot_r, shoulder_r, progress],
        bubble_l,
        bubble_r,
        bg_params: [
            bg_mode,
            state.bubble_l_hover as f32,
            state.bubble_r_hover as f32,
            0.0,
        ],
        bg_color_premul: SilhouetteUniforms::premul_from_srgb(r, g, b, fallback_alpha),
    }
}

struct AppHost {
    hwnd: Hwnd,
    drop_target: Option<Box<DropTarget>>,
    gpu: GpuContext,
    surface: SurfaceHost,
    backdrop: BackdropGpu,
    egui_pass: EguiPass,
    silhouette: SilhouettePass,
    input: Win32InputBridge,
    settings_win: SettingsWindowGpu,
    state: AppState,
    last_region: Option<ActiveRegionShapes>,
    dirty: bool,
    settings_dirty: bool,
    settings_moving: bool,
    tracking_mouse: bool,
    settings_tracking_mouse: bool,
    dragging_out: bool,
    allow_activate_hwnd: bool,
    last_media_pos_sample: f64,
    last_bg_style: u32,
    last_bg_pos: u32,
    last_tick: Instant,
    last_clock_min: u16,
    last_fullscreen_check: Instant,
    last_cover_check: Instant,
    last_vol_poll: Instant,
    hover_open_since: Option<Instant>,
    hover_close_since: Option<Instant>,
    tray: Option<tray::Tray>,
    media_rx: Option<mpsc::Receiver<media::Media>>,
    lyrics_tx: Option<mpsc::Sender<lyrics::Request>>,
    lyrics_rx: Option<mpsc::Receiver<lyrics::Reply>>,
    lyrics_key: String,
    notify_rx: Option<mpsc::Receiver<notify::Notice>>,
    _notify_stop: Option<notify::StopHandle>,
    volume: volume::Volume,
    backdrop_worker: Option<BackdropWorker>,
    backdrop_busy: Arc<AtomicBool>,
    cover_worker: Option<CoverWorker>,
    cover_gen: u64,
    cover_in_flight: bool,
    custom_bg_worker: Option<CustomBgWorker>,
    custom_bg_gen: u64,
    web_drop_rx: Option<mpsc::Receiver<Result<String, String>>>,
    running: Arc<AtomicBool>,
}

impl AppHost {
    unsafe fn new(hwnd: Hwnd, smoke: bool) -> Result<Self, String> {
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
        let w_px = (CANVAS_W * scale).round().max(1.0) as u32;
        let h_px = (CANVAS_H * scale).round().max(1.0) as u32;

        let loaded_settings = if smoke {
            settings::Settings::default()
        } else {
            settings::Settings::load()
        };
        let mut state = AppState::new(loaded_settings, scale, smoke);
        state.autostart = if smoke {
            false
        } else {
            settings::starts_with_windows()
        };
        state.reduced_motion = query_reduced_motion(state.settings.follow_windows_animations);
        state.bg_custom_exists = tasks::data_path("background.png")
            .map(|p| p.exists())
            .unwrap_or(false);

        let gpu = GpuContext::new()?;
        let surface = if smoke {
            SurfaceHost::new_offscreen(&gpu, w_px, h_px)
        } else {
            SurfaceHost::new_for_hwnd(&gpu, hwnd, w_px, h_px, false).unwrap_or_else(|e| {
                diagnostics::error(
                    "gpu",
                    &format!("DirectComposition surface failed ({e}); using offscreen fallback"),
                );
                SurfaceHost::new_offscreen(&gpu, w_px, h_px)
            })
        };
        let backdrop = BackdropGpu::new(&gpu, w_px, h_px);
        let egui_pass = EguiPass::new(&gpu, w_px, h_px);
        let silhouette = SilhouettePass::new(&gpu, surface.format());

        let (media_rx, lyrics_tx, lyrics_rx, notify_rx, notify_stop, tray_inst) = if smoke {
            (None, None, None, None, None, None)
        } else {
            let mrx = Some(media::start());
            let (ltx, lrx) = lyrics::start();
            let (recent, last_order) = notify::load_recent_with_order(20);
            state.notif_history = recent;
            let (nrx, nstop) = notify::start(if last_order > 0 {
                Some(last_order)
            } else {
                None
            });
            let t = tray::Tray::new(hwnd);
            t.add();
            (mrx, Some(ltx), Some(lrx), Some(nrx), Some(nstop), Some(t))
        };

        let backdrop_busy = Arc::new(AtomicBool::new(false));
        let backdrop_worker = if smoke {
            None
        } else {
            Some(BackdropWorker::start(
                state.wake.clone(),
                backdrop_busy.clone(),
            ))
        };
        let cover_worker = if smoke {
            None
        } else {
            Some(CoverWorker::start(state.wake.clone()))
        };
        let custom_bg_worker = Some(CustomBgWorker::start(state.wake.clone()));

        let drop_target = register_drop_target(hwnd);
        let now_t = local_now();

        let init_bg_style = state.settings.bg_style;
        let init_bg_pos = state.settings.bg_pos;
        let mut host = Self {
            hwnd,
            drop_target,
            gpu,
            surface,
            backdrop,
            egui_pass,
            silhouette,
            input: Win32InputBridge::default(),
            settings_win: SettingsWindowGpu::new(),
            state,
            last_region: None,
            dirty: true,
            settings_dirty: false,
            settings_moving: false,
            tracking_mouse: false,
            settings_tracking_mouse: false,
            dragging_out: false,
            allow_activate_hwnd: false,
            last_media_pos_sample: -1.0,
            last_bg_style: init_bg_style,
            last_bg_pos: init_bg_pos,
            last_tick: Instant::now(),
            last_clock_min: now_t.minute,
            last_fullscreen_check: Instant::now(),
            last_cover_check: Instant::now(),
            last_vol_poll: Instant::now(),
            hover_open_since: None,
            hover_close_since: None,
            tray: tray_inst,
            media_rx,
            lyrics_tx,
            lyrics_rx,
            lyrics_key: String::new(),
            notify_rx,
            _notify_stop: notify_stop,
            volume: volume::Volume::none(),
            backdrop_worker,
            backdrop_busy,
            cover_worker,
            cover_gen: 0,
            cover_in_flight: false,
            custom_bg_worker,
            custom_bg_gen: 0,
            web_drop_rx: None,
            running: Arc::new(AtomicBool::new(true)),
        };

        if !smoke && host.state.settings.bg_style == 4 && host.state.bg_custom_exists {
            if let Some(p) = tasks::data_path("background.png") {
                host.request_custom_bg_load(p.to_string_lossy().into_owned(), None, false);
            }
        }

        host.update_region();
        Ok(host)
    }

    unsafe fn handle_dpi_or_display_change(&mut self) {
        let dpi = GetDpiForWindow(self.hwnd);
        let new_scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
        let w_px = (CANVAS_W * new_scale).round().max(1.0) as u32;
        let h_px = (CANVAS_H * new_scale).round().max(1.0) as u32;
        self.state.scale = new_scale;
        let screen_w = GetSystemMetrics(0);
        position_notch_canvas(self.hwnd, screen_w, w_px as i32, h_px as i32, false);
        self.surface.resize(&self.gpu, w_px, h_px);
        self.backdrop.resize(&self.gpu, w_px, h_px);
        self.egui_pass.resize(&self.gpu, w_px, h_px);
        self.last_region = None;
        self.dirty = true;
        self.state.backdrop_params_dirty = true;
        self.update_region();
        self.state.wake_motion();
    }

    unsafe fn update_region(&mut self) {
        let geom = self.state.island_geometry();
        let inp = RegionInput {
            canvas_w: CANVAS_W,
            canvas_h: CANVAS_H,
            scale: self.state.scale,
            is_island: self.state.is_island() || self.state.island_t > 0.01,
            top_y: self.state.top_y_now(),
            panel_h: self.state.panel_h_now(),
            expanded: self.state.expanded,
            progress: self.state.progress,
            notice_shown: self.state.notice_shown(),
            top_bridge_hold: self.state.island_top_bridge_hold,
            fullscreen: self.state.fullscreen_mode,
            geom,
            bubble_l_t: self.state.bubble_l_t,
            bubble_r_t: self.state.bubble_r_t,
        };
        let shapes = compute_active_region_shapes(&inp);
        apply_window_region(self.hwnd, &shapes, &mut self.last_region);
    }

    fn request_custom_bg_load(
        &mut self,
        path: String,
        copy_to: Option<std::path::PathBuf>,
        set_style_image: bool,
    ) {
        let Some(worker) = &self.custom_bg_worker else {
            return;
        };
        self.custom_bg_gen += 1;
        let (w_px, h_px) = self.surface.size();
        let _ = worker.tx.send(CustomBgJob {
            path,
            copy_to,
            target_w: w_px,
            target_h: h_px,
            pos: self.state.settings.bg_pos,
            generation: self.custom_bg_gen,
            set_style_image,
        });
    }

    fn request_lyrics(&mut self, fresh: bool) {
        let Some(tx) = &self.lyrics_tx else {
            return;
        };
        if self.state.media.title.is_empty() || !self.state.media.lyrics_allowed {
            self.state.lyrics = lyrics::Status::NotFound;
            self.lyrics_key.clear();
            return;
        }
        let key = format!("{}|{}", self.state.media.title, self.state.media.artist);
        if !fresh && key == self.lyrics_key {
            return;
        }
        self.lyrics_key = key.clone();
        self.state.lyrics = lyrics::Status::Loading;
        self.state.lyric_scroll = -1.0;
        self.state.lyric_manual = false;
        let _ = tx.send(lyrics::Request {
            key,
            title: self.state.media.title.clone(),
            artist: self.state.media.artist.clone(),
            album: self.state.media.album.clone(),
            duration: self.state.media.duration,
            fresh,
        });
    }

    unsafe fn poll_workers(&mut self, now: Instant) {
        // 1. Media updates
        let mut new_media: Option<media::Media> = None;
        if let Some(rx) = &self.media_rx {
            while let Ok(m) = rx.try_recv() {
                new_media = Some(m);
            }
        }
        if let Some(m) = new_media {
            let track_changed =
                m.title != self.state.media.title || m.artist != self.state.media.artist;
            if let Some(art) = &m.artwork {
                let side = (art.len() as f64).sqrt() as usize;
                if side * side == art.len() && side > 0 {
                    let key = hash_pixels(art);
                    let rgba = argb_to_rgba_bytes(art);
                    let ctx = self.egui_pass.ctx().clone();
                    self.egui_pass
                        .textures
                        .set_artwork(&ctx, key, side, side, &rgba);
                    let new_tint = dominant_tint(art);
                    if new_tint != self.state.album_tint {
                        self.state.album_tint = new_tint;
                        if self.state.settings.bg_style == 1 {
                            self.state.backdrop_params_dirty = true;
                        }
                    }
                }
            } else if track_changed {
                self.egui_pass.textures.clear_artwork();
            }
            let app_changed = m.app != self.state.media.app;
            self.volume.refresh(&m.app);
            if app_changed || track_changed {
                if self.volume.is_supported() {
                    if let Some((lvl, muted)) = self.volume.get() {
                        self.state.vol_level = lvl;
                        self.state.vol_muted = muted;
                    }
                } else {
                    self.state.vol_level = -1.0;
                }
            }
            // Smooth playback clock: snap on track change or fresh non-stale timeline jump.
            let sample_changed = (m.pos_secs - self.last_media_pos_sample).abs() > 0.05;
            if track_changed
                || !m.playing
                || (sample_changed && (m.pos_secs - self.state.play_pos).abs() > 1.5)
            {
                self.state.play_pos = m.pos_secs;
            } else if sample_changed {
                self.state.play_pos += (m.pos_secs - self.state.play_pos) * 0.35;
            }
            self.last_media_pos_sample = m.pos_secs;
            self.state.media = m;
            if track_changed {
                self.request_lyrics(false);
            }
            self.dirty = true;
            self.state.wake_motion();
        }

        // Advance playback position smoothly when playing
        if self.state.media.playing {
            let dt = now.duration_since(self.last_tick).as_secs_f64().min(0.1);
            self.state.play_pos += dt;
            if self.state.media.duration > 0 {
                self.state.play_pos = self.state.play_pos.min(self.state.media.duration as f64);
            }
        }

        // 2. Lyrics replies
        let mut lyrics_changed = false;
        if let Some(rx) = &self.lyrics_rx {
            while let Ok(rep) = rx.try_recv() {
                if rep.key == self.lyrics_key {
                    self.state.lyrics = rep.status;
                    lyrics_changed = true;
                }
            }
        }
        if lyrics_changed {
            self.dirty = true;
            self.state.wake_motion();
        }

        // 3. Per-app volume polling (every 750 ms when expanded on Music)
        if now.duration_since(self.last_vol_poll) >= Duration::from_millis(750) {
            self.last_vol_poll = now;
            if self.volume.is_supported() {
                if let Some((lvl, muted)) = self.volume.get() {
                    if (self.state.vol_level - lvl).abs() > 0.005 || self.state.vol_muted != muted {
                        self.state.vol_level = lvl;
                        self.state.vol_muted = muted;
                        self.dirty = true;
                    }
                }
            } else if self.state.vol_level >= 0.0 {
                self.state.vol_level = -1.0;
                self.dirty = true;
            }
        }

        // 4. Incoming Windows notifications
        let mut new_notices = Vec::new();
        if let Some(rx) = &self.notify_rx {
            while let Ok(n) = rx.try_recv() {
                new_notices.push(n);
            }
        }
        for n in new_notices {
            if let Some(icon) = &n.icon {
                let side = (icon.len() as f64).sqrt() as usize;
                if side * side == icon.len() && side > 0 {
                    let key = format!("{}#{}", n.aumid, n.arrival);
                    let rgba = argb_to_rgba_bytes(icon);
                    let ctx = self.egui_pass.ctx().clone();
                    self.egui_pass
                        .textures
                        .set_notice_icon(&ctx, &key, side, side, &rgba);
                }
            }
            self.state.notif_history.insert(0, n.clone());
            self.state.notif_history.truncate(30);
            self.state.notif_unread = true;
            if self.state.settings.notifications && !self.state.expanded {
                self.state.notice = Some(n);
                self.state.notice_until = Some(now + Duration::from_secs(4));
            }
            self.dirty = true;
            self.state.wake_motion();
        }
        if let Some(until) = self.state.notice_until {
            if now >= until {
                self.state.notice_until = None;
                self.dirty = true;
                self.state.wake_motion();
            }
        }

        // 5. Updater polling
        if self.state.updater.poll() {
            self.settings_dirty = true;
        }

        // 6. Backdrop worker results + throttled capture dispatch
        if let Some(worker) = &self.backdrop_worker {
            while let Ok(frame) = worker.rx.try_recv() {
                self.backdrop
                    .upload_raw_bgra(&self.gpu, &frame.bgra, frame.w, frame.h);
                self.state.backdrop_has_frame = true;
                self.state.backdrop_params_dirty = true;
                self.state.backdrop_at = Some(now);
                if frame.changed {
                    self.state.backdrop_active_until = Some(now + Duration::from_millis(600));
                }
                self.dirty = true;
            }
        }
        if !self.state.smoke
            && self.state.fullscreen_mode == HostFullscreen::None
            && self.state.progress > 0.05
            && !self.backdrop_busy.load(Ordering::Acquire)
            && needs_backdrop_capture(
                self.state.smoke,
                self.state.settings.bg_style,
                self.state.settings.bg_opacity,
                self.state.settings.bg_blur,
            )
        {
            let active_window = self.state.backdrop_active_until.is_some_and(|u| now < u);
            let elapsed_ms = self
                .state
                .backdrop_at
                .map(|t| now.duration_since(t).as_millis() as u64);
            let resizing = self.state.velocity.abs() > 0.01;
            let in_motion = self.state.pace.load(Ordering::Acquire) == PACE_MOTION;
            if let Some(true) = backdrop_capture_action(
                self.state.backdrop_has_frame,
                self.state.backdrop_params_dirty,
                resizing,
                in_motion,
                active_window,
                elapsed_ms,
            ) {
                if let Some(worker) = &self.backdrop_worker {
                    let mut wr = WinRect::default();
                    if GetWindowRect(self.hwnd, &mut wr) != 0 {
                        let (w_px, h_px) = self.surface.size();
                        self.backdrop_busy.store(true, Ordering::Release);
                        let _ = worker.tx.send(BackdropJob {
                            exclude_hwnd: self.hwnd as usize,
                            x0: wr.left,
                            y0: wr.top,
                            w: w_px,
                            h: h_px,
                            force_output: !self.state.backdrop_has_frame,
                        });
                    }
                }
            }
        }

        // 7. Custom background image decode results
        if let Some(worker) = &self.custom_bg_worker {
            while let Ok(rep) = worker.rx.try_recv() {
                if rep.generation == self.custom_bg_gen {
                    if let Some(frame) = rep.frame {
                        self.backdrop
                            .upload_raw_bgra(&self.gpu, &frame.bgra, frame.w, frame.h);
                        self.state.bg_custom_loaded = true;
                        self.state.bg_custom_exists = true;
                        self.state.backdrop_has_frame = true;
                        self.state.backdrop_params_dirty = true;
                        if rep.set_style_image {
                            self.state.settings.bg_style = 4;
                            self.state.settings.save();
                        }
                        self.dirty = true;
                        self.settings_dirty = true;
                    }
                }
            }
        }

        // 8. Minimal-mode coverage check (MagnifierGrabber worker, zero GDI)
        if let Some(worker) = &self.cover_worker {
            while let Ok(res) = worker.rx.try_recv() {
                if res.generation == self.cover_gen {
                    self.cover_in_flight = false;
                    if self.state.covered != res.covers {
                        self.state.covered = res.covers;
                        self.dirty = true;
                        self.state.wake_motion();
                    }
                }
            }
        }
        if !self.state.smoke
            && self.state.fullscreen_mode == HostFullscreen::None
            && self.state.settings.minimal_when_covering
            && !self.state.expanded
            && !self.cover_in_flight
            && now.duration_since(self.last_cover_check) >= Duration::from_millis(900)
        {
            self.last_cover_check = now;
            if let Some(worker) = &self.cover_worker {
                let mut wr = WinRect::default();
                if GetWindowRect(self.hwnd, &mut wr) != 0 {
                    let s = self.state.scale;
                    let geom = self.state.island_geometry();
                    let ox = self.state.origin_x();
                    let l = wr.left + ((ox + geom.main_x) * s).round() as i32;
                    let t = wr.top + (self.state.top_y_now() * s).round() as i32;
                    let r = l + (geom.main_w * s).round() as i32;
                    let b = t + (COL_H * s).round() as i32;
                    let bbox = ScreenRect {
                        left: l,
                        top: t,
                        right: r,
                        bottom: b,
                    };
                    self.cover_gen += 1;
                    self.cover_in_flight = true;
                    let _ = worker.tx.send(CoverJob {
                        own_hwnd: self.hwnd as usize,
                        bbox,
                        areas: vec![bbox],
                        generation: self.cover_gen,
                    });
                }
            }
        } else if !self.state.settings.minimal_when_covering && self.state.covered {
            self.state.covered = false;
            self.dirty = true;
        }

        // 9. Web-drop downloaded browser image
        let mut finished_web_drop = false;
        if let Some(rx) = &self.web_drop_rx {
            if let Ok(res) = rx.try_recv() {
                finished_web_drop = true;
                if let Ok(path) = res {
                    self.state.shelf_items.push(ShelfItem::from_path(&path));
                    if !self.state.smoke {
                        save_shelf_items(&self.state.shelf_items);
                    }
                    self.dirty = true;
                }
            }
        }
        if finished_web_drop {
            self.web_drop_rx = None;
        }

        // 10. Fullscreen detection (every 350 ms)
        if !self.state.smoke
            && now.duration_since(self.last_fullscreen_check) >= Duration::from_millis(350)
        {
            self.last_fullscreen_check = now;
            let fs = detect_fullscreen_mode(self.hwnd, self.settings_win.hwnd);
            if fs != self.state.fullscreen_mode {
                let prev = self.state.fullscreen_mode;
                self.state.fullscreen_mode = fs;
                match fs {
                    HostFullscreen::Exclusive => {
                        self.state.expanded = false;
                        self.state.notice_until = None;
                        set_click_through(self.hwnd, true);
                        ShowWindow(self.hwnd, 0);
                    }
                    HostFullscreen::Borderless => {
                        // Passive visible click-through HUD: stay collapsed & visible, never steal clicks.
                        self.state.expanded = false;
                        self.state.covered = false;
                        set_click_through(self.hwnd, true);
                        if prev == HostFullscreen::Exclusive {
                            ShowWindow(self.hwnd, 4);
                        }
                    }
                    HostFullscreen::None => {
                        set_click_through(self.hwnd, false);
                        if prev == HostFullscreen::Exclusive {
                            ShowWindow(self.hwnd, 4);
                        }
                        // Restore HWND_TOPMOST cleanly on desktop return
                        SetWindowPos(
                            self.hwnd,
                            (-1isize) as Hwnd,
                            0,
                            0,
                            0,
                            0,
                            0x0001 | 0x0002 | 0x0010, // SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE
                        );
                    }
                }
                self.last_region = None;
                self.update_region();
                self.dirty = true;
            }
        }

        // 11. Clock minute rollover
        let cur_min = local_now().minute;
        if cur_min != self.last_clock_min {
            self.last_clock_min = cur_min;
            self.dirty = true;
        }
    }

    unsafe fn update_hover_policy(&mut self, now: Instant) {
        if self.state.smoke
            || self.state.modal_dialog_open
            || self.state.fullscreen_mode != HostFullscreen::None
            || self.state.text_focus != TextFocusTarget::None
        {
            return;
        }
        let mut pt = WinPoint::default();
        let mut wr = WinRect::default();
        if GetCursorPos(&mut pt) == 0 || GetWindowRect(self.hwnd, &mut wr) == 0 {
            return;
        }
        let s = self.state.scale.max(0.5);
        let cx = (pt.x - wr.left) as f64 / s;
        let cy = (pt.y - wr.top) as f64 / s;
        let geom = self.state.island_geometry();
        let ox = self.state.origin_x();
        let top_y = self.state.top_y_now();
        let main_l = ox + geom.main_x;
        let main_r = main_l + geom.main_w;
        let main_b = top_y + self.state.panel_h_now();

        let in_main = cx >= main_l && cx <= main_r && cy >= top_y && cy <= main_b;
        let in_top_bridge = self.state.is_island()
            && self.state.expanded
            && cx >= main_l
            && cx <= main_r
            && cy >= 0.0
            && cy <= top_y + 4.0;
        self.state.island_top_bridge_hold = in_top_bridge;

        let suppressed = self
            .state
            .island_hover_suppress_until
            .is_some_and(|u| now < u);

        if !self.state.expanded {
            if self.state.settings.open_on_hover && in_main && !suppressed {
                let since = *self.hover_open_since.get_or_insert(now);
                if now.duration_since(since) >= Duration::from_millis(140) {
                    self.state.expanded = true;
                    self.hover_open_since = None;
                    self.dirty = true;
                    self.state.wake_motion();
                }
            } else {
                self.hover_open_since = None;
            }
        } else if !in_main && !in_top_bridge && !self.state.shelf_drag_over {
            let since = *self.hover_close_since.get_or_insert(now);
            if now.duration_since(since) >= Duration::from_millis(260) {
                self.state.expanded = false;
                self.hover_close_since = None;
                self.dirty = true;
                self.state.wake_motion();
            }
        } else {
            self.hover_close_since = None;
        }
    }

    unsafe fn apply_notch_actions(&mut self, actions: UiActions) {
        if actions.open_settings {
            if self.settings_win.visible {
                self.settings_win.hide(&mut self.state);
            } else {
                self.settings_win
                    .open(&self.gpu, &mut self.state, settings_wnd_proc);
                SetWindowLongPtrW(self.settings_win.hwnd, -21, (self as *mut AppHost) as isize);
                self.settings_dirty = true;
            }
        }
        if actions.media_play_pause {
            media::play_pause();
        }
        if actions.media_prev {
            media::prev();
        }
        if actions.media_next {
            media::next();
        }
        if let Some(secs) = actions.media_seek_secs {
            media::seek(secs);
        }
        if actions.retry_lyrics {
            self.request_lyrics(true);
        }
        if let Some(lvl) = actions.set_volume {
            self.volume.set_level(lvl);
        }
        if actions.toggle_mute {
            self.volume.set_muted(self.state.vol_muted);
        }
        if let Some(aumid) = actions.open_notice_aumid {
            shell_open(&format!("shell:AppsFolder\\{aumid}"));
        }
        if let Some(cmd) = actions.launch_quick_cmd {
            shell_open(&cmd);
        }
        if let Some(path) = actions.open_shelf_path {
            shell_open(&path);
        }
        if let Some(path) = actions.reveal_shelf_path {
            shell_reveal_in_explorer(&path);
        }
        if actions.add_shelf_files {
            PostMessageW(self.hwnd, WM_SHELF_ADD_FILES, 0, 0);
        }
        if let Some(paths) = actions.start_shelf_drag {
            self.dragging_out = true;
            start_file_drag_out(self.hwnd, &paths);
            self.dragging_out = false;
            // Release egui pointer state consumed inside SHDoDragDrop's modal loop
            self.input.push_mouse_button(
                0.0,
                0.0,
                PointerButton::Primary,
                false,
                egui::Modifiers::NONE,
            );
            self.input.push_mouse_leave();
            self.dirty = true;
        }
        if actions.open_quick_browse {
            PostMessageW(self.hwnd, WM_QUICK_BROWSE, 0, 0);
        }
        if let Some(want_focus) = actions.request_focus_hwnd {
            if want_focus != self.allow_activate_hwnd {
                self.allow_activate_hwnd = want_focus;
                set_notch_text_activation(self.hwnd, want_focus);
            }
        }
        if !self.state.smoke {
            if actions.settings_changed {
                self.state.settings.save();
            }
            if actions.todos_changed {
                tasks::save_todos(&self.state.todos);
            }
            if actions.calendar_changed {
                tasks::save_schedules(&self.state.calendar.schedules);
            }
            if actions.shelf_changed {
                save_shelf_items(&self.state.shelf_items);
            }
            if actions.quick_changed {
                tasks::save_quick_items(&self.state.quick_items);
            }
        }
        if actions.request_layout_region {
            self.update_region();
        }
    }

    unsafe fn apply_settings_actions(&mut self, actions: SettingsActions) {
        if actions.close {
            self.settings_win.hide(&mut self.state);
        }
        if actions.quit {
            self.running.store(false, Ordering::Release);
            PostQuitMessage(0);
            return;
        }
        if actions.settings_changed {
            if !self.state.smoke {
                self.state.settings.save();
            }
            let cur_style = self.state.settings.bg_style;
            let cur_pos = self.state.settings.bg_pos;
            if cur_style == 4
                && (self.last_bg_style != 4
                    || self.last_bg_pos != cur_pos
                    || !self.state.bg_custom_loaded)
            {
                if let Some(p) = tasks::data_path("background.png") {
                    if p.exists() {
                        self.request_custom_bg_load(p.to_string_lossy().into_owned(), None, false);
                    }
                }
            } else if self.last_bg_style == 4 && cur_style != 4 {
                self.backdrop.clear_frame();
                self.state.backdrop_has_frame = false;
                self.state.bg_custom_loaded = false;
            }
            self.last_bg_style = cur_style;
            self.last_bg_pos = cur_pos;
            self.state.reduced_motion =
                query_reduced_motion(self.state.settings.follow_windows_animations);
            self.state.backdrop_params_dirty = true;
            self.dirty = true;
            self.settings_dirty = true;
            self.update_region();
        }
        if let Some(on) = actions.toggle_autostart {
            if !self.state.smoke {
                settings::set_start_with_windows(on);
            }
            self.settings_dirty = true;
        }
        if actions.import_bg {
            PostMessageW(self.hwnd, WM_SETTINGS_IMPORT_BG, 0, 0);
        }
        if actions.reset_bg {
            if let Some(p) = tasks::data_path("background.png") {
                let _ = std::fs::remove_file(p);
            }
            self.state.bg_custom_exists = false;
            self.state.bg_custom_loaded = false;
            self.backdrop.clear_frame();
            self.state.backdrop_has_frame = false;
            self.dirty = true;
            self.settings_dirty = true;
        }
        if actions.update_check {
            self.state.updater.check();
            self.settings_dirty = true;
        }
        if actions.update_download {
            self.state.updater.download();
            self.settings_dirty = true;
        }
        if actions.update_install {
            let _ = self.state.updater.install();
        }
        if actions.update_cancel {
            self.state.updater.cancel();
            self.settings_dirty = true;
        }
        if actions.copy_log_path {
            if let Some(p) = tasks::data_path("wisp.log") {
                self.settings_win.input.apply_platform_output(
                    self.settings_win.hwnd,
                    &egui::PlatformOutput {
                        commands: vec![egui::OutputCommand::CopyText(
                            p.to_string_lossy().into_owned(),
                        )],
                        ..Default::default()
                    },
                );
            }
        }
        if actions.open_log_file {
            if let Some(p) = tasks::data_path("wisp.log") {
                shell_open(&p.to_string_lossy());
            }
        }
    }

    unsafe fn tick_and_render(&mut self) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_tick)
            .as_secs_f64()
            .clamp(0.001, 0.1);
        self.poll_workers(now);
        self.update_hover_policy(now);
        self.last_tick = now;

        let pomo_finished = self.state.pomo.tick(now);
        if pomo_finished {
            if !self.state.smoke {
                MessageBeep(0x40);
                if self.state.fullscreen_mode == HostFullscreen::None {
                    self.state.active_tab = TAB_POMO;
                    self.state.expanded = true;
                }
            }
            self.dirty = true;
            self.state.wake_motion();
        }

        let moving = self.state.advance(dt);
        self.update_region();

        // Only keep ambient GPU animation alive when an animated visual is actually visible.
        let collapsed_visible = !self.state.expanded && self.state.mini_t < 0.95;
        let music_anim_visible =
            self.state.media.playing && (collapsed_visible || self.state.active_tab == TAB_MUSIC);
        let pomo_anim_visible =
            self.state.pomo.running && (collapsed_visible || self.state.active_tab == TAB_POMO);
        let ambient_anim = music_anim_visible || pomo_anim_visible;
        let has_input = self.input.has_pending_events();
        // Exclusive fullscreen hides and skips GPU rendering; Borderless stays visible as a passive HUD.
        let need_notch_frame = self.state.fullscreen_mode != HostFullscreen::Exclusive
            && (self.dirty || moving || ambient_anim || has_input);

        if need_notch_frame {
            self.render_notch_frame();
            self.dirty = false;
        }

        // Settings popup (if open)
        if self.settings_win.visible
            && (self.settings_dirty
                || self.settings_moving
                || self.settings_win.input.has_pending_events())
        {
            let (s_actions, sm) =
                self.settings_win
                    .render_frame(&self.gpu, &self.silhouette, &mut self.state, dt);
            self.settings_moving = sm;
            self.settings_dirty = false;
            self.apply_settings_actions(s_actions);
        } else if !self.settings_win.visible {
            self.settings_moving = false;
        }

        // Event-driven frame pacing: 0 idle GPU frames when settled!
        let next_pace = if moving
            || self.settings_moving
            || has_input
            || self.settings_win.input.has_pending_events()
        {
            PACE_MOTION
        } else if ambient_anim {
            PACE_AMBIENT
        } else {
            PACE_IDLE
        };
        self.state.pace.store(next_pace, Ordering::Release);
    }

    unsafe fn render_notch_frame(&mut self) {
        // Acquire swapchain target BEFORE encoding so transient Timeout/Occluded frames waste 0 GPU work.
        let frame = match self.surface.begin_frame(&self.gpu) {
            Ok(Some(f)) => f,
            _ => return,
        };

        let scale = self.state.scale.max(0.5) as f32;
        let time_s = self.state.clock_start.elapsed().as_secs_f64();
        let raw_input = self
            .input
            .take_raw_input(CANVAS_W as f32, CANVAS_H as f32, scale, time_s);

        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("wisp-notch-frame"),
            });

        // Pass 1: Dual Kawase GPU backdrop blur (only when expanded glass/image & params/frame dirty)
        if self.backdrop.has_frame()
            && self.state.settings.bg_style != 3
            && self.state.progress > 0.05
            && self.state.backdrop_params_dirty
        {
            let is_image = self.state.settings.bg_style == 4;
            let blur_px =
                effective_bg_blur(self.state.settings.bg_style, self.state.settings.bg_blur);
            let (tr, tg, tb) = style_rgb(self.state.settings.bg_style, self.state.album_tint);
            let opacity = (self.state.settings.bg_opacity.clamp(70, 100) as f32) / 100.0;
            self.backdrop.render_blur(
                &self.gpu,
                &mut encoder,
                blur_px,
                [tr as f32 / 255.0, tg as f32 / 255.0, tb as f32 / 255.0],
                opacity,
                is_image,
            );
            self.state.backdrop_params_dirty = false;
        }

        // Pass 2: `egui-wgpu` offscreen scene render
        let mut actions = UiActions::default();
        let state = &mut self.state;
        let platform_output =
            self.egui_pass
                .render(&self.gpu, &mut encoder, raw_input, scale, |ui, textures| {
                    actions = ui::draw_notch_ui(ui, state, textures);
                });
        self.input
            .apply_platform_output(self.hwnd, &platform_output);

        // Pass 3: Analytical SDF silhouette composite -> DirectComposition / offscreen target
        let (w_px, h_px) = self.surface.size();
        let uniforms = build_notch_silhouette(&self.state, self.backdrop.has_frame(), w_px, h_px);
        let backdrop_view = if self.backdrop.has_frame() {
            self.backdrop.output_view()
        } else {
            self.silhouette.dummy_view()
        };

        self.silhouette.render(
            &self.gpu,
            &mut encoder,
            frame.view(),
            self.egui_pass.scene_view(),
            backdrop_view,
            &uniforms,
        );
        self.gpu.queue.submit(Some(encoder.finish()));
        self.surface.present(&self.gpu, frame);

        self.apply_notch_actions(actions);
    }
}

unsafe extern "system" fn notch_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    let ptr = GetWindowLongPtrW(hwnd, -21) as *mut AppHost;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let host = &mut *ptr;
    let scale = host.state.scale.max(0.5) as f32;

    match msg {
        WM_TICK => {
            host.tick_and_render();
            0
        }
        WM_NCHITTEST => {
            if host.state.fullscreen_mode == HostFullscreen::Borderless {
                return -1; // HTTRANSPARENT: passive HUD click-through without clipping visuals
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEACTIVATE => {
            if !host.allow_activate_hwnd {
                return 3; // MA_NOACTIVATE
            }
            1 // MA_ACTIVATE
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) == 1 {
                host.input.reapply_cursor();
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if !host.tracking_mouse {
                let mut tme = TrackMouseEventStruct {
                    size: size_of::<TrackMouseEventStruct>() as u32,
                    flags: 0x0002, // TME_LEAVE
                    hwnd,
                    hover_time: 0,
                };
                TrackMouseEvent(&mut tme);
                host.tracking_mouse = true;
            }
            host.input
                .push_mouse_move(loword_i16(lparam) / scale, hiword_i16(lparam) / scale);
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_MOUSELEAVE => {
            host.tracking_mouse = false;
            host.input.push_mouse_leave();
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN
        | WM_MBUTTONUP => {
            let (btn, pressed) = match msg {
                WM_LBUTTONDOWN => (PointerButton::Primary, true),
                WM_LBUTTONUP => (PointerButton::Primary, false),
                WM_RBUTTONDOWN => (PointerButton::Secondary, true),
                WM_RBUTTONUP => (PointerButton::Secondary, false),
                WM_MBUTTONDOWN => (PointerButton::Middle, true),
                _ => (PointerButton::Middle, false),
            };
            host.input.push_mouse_button(
                loword_i16(lparam) / scale,
                hiword_i16(lparam) / scale,
                btn,
                pressed,
                current_win32_modifiers(),
            );
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_MOUSEWHEEL => {
            host.input
                .push_wheel(0.0, wheel_lines(wparam), current_win32_modifiers());
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_MOUSEHWHEEL => {
            host.input
                .push_wheel(-wheel_lines(wparam), 0.0, current_win32_modifiers());
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            let pressed = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
            if pressed
                && wparam == 0x1B
                && host.state.expanded
                && host.state.text_focus == TextFocusTarget::None
                && !host.state.cal_editing
                && !host.state.quick_add_mode
                && !host.state.modal_dialog_open
            {
                host.state.expanded = false;
                host.dirty = true;
                host.state.wake_motion();
                return 0;
            }
            let repeat = pressed && ((lparam >> 30) & 1) != 0;
            host.input
                .push_key(wparam as u32, pressed, repeat, current_win32_modifiers());
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam as u32) {
                host.input.push_char(ch);
                host.dirty = true;
                host.state.wake_motion();
            }
            0
        }
        WM_IME_STARTCOMPOSITION => {
            host.input.push_ime_start();
            host.dirty = true;
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_IME_COMPOSITION => {
            let flags = lparam as u32;
            if (flags & GCS_COMPSTR) != 0 {
                if let Some(s) = read_imm_string(hwnd, GCS_COMPSTR) {
                    host.input.push_ime_preedit(s);
                    host.dirty = true;
                }
            }
            if (flags & GCS_RESULTSTR) != 0 {
                if let Some(s) = read_imm_string(hwnd, GCS_RESULTSTR) {
                    host.input.push_ime_commit(s);
                    host.dirty = true;
                }
            }
            host.state.wake_motion();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_IME_ENDCOMPOSITION => {
            host.input.push_ime_end();
            host.dirty = true;
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) != 0;
            host.input.set_focused(active);
            if !active {
                // Explicitly surrender egui widget focus so TextEdit never steals focus back on the next frame.
                host.egui_pass.ctx().memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                if host.state.text_focus != TextFocusTarget::None || host.allow_activate_hwnd {
                    host.state.text_focus = TextFocusTarget::None;
                    host.allow_activate_hwnd = false;
                    set_notch_text_activation(hwnd, false);
                    host.dirty = true;
                }
            }
            0
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            host.handle_dpi_or_display_change();
            0
        }
        WM_SETTINGCHANGE => {
            if let Some(t) = &mut host.tray {
                t.refresh_theme();
            }
            host.state.reduced_motion =
                query_reduced_motion(host.state.settings.follow_windows_animations);
            0
        }
        WM_OLE_DRAG_ENTER | WM_OLE_DRAG_OVER => {
            if host.dragging_out || host.state.fullscreen_mode != HostFullscreen::None {
                return 0;
            }
            host.state.shelf_drag_over = true;
            host.state.active_tab = TAB_SHELF;
            host.state.expanded = true;
            host.dirty = true;
            host.state.wake_motion();
            host.update_region();
            0
        }
        WM_OLE_DRAG_LEAVE => {
            host.state.shelf_drag_over = false;
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_OLE_DRAG_DROP => {
            host.state.shelf_drag_over = false;
            if !host.dragging_out && wparam != 0 {
                // Synchronous SendMessageW contract from `host::ole_drop::dt_drop`:
                // `wparam` holds `&Vec<String>` on the caller's stack (never heap-owned).
                let paths = &*(wparam as *const Vec<String>);
                for p in paths {
                    host.state.shelf_items.push(ShelfItem::from_path(p));
                }
                if !host.state.smoke {
                    save_shelf_items(&host.state.shelf_items);
                }
            }
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_OLE_WEB_DROP => {
            host.state.shelf_drag_over = false;
            if !host.dragging_out && wparam != 0 {
                // Synchronous SendMessageW contract from `host::ole_drop::dt_drop`:
                // `wparam` holds `&Option<String>` on the caller's stack.
                let opt = &*(wparam as *const Option<String>);
                if let Some(url) = opt {
                    host.web_drop_rx = Some(web_drop::start(url.clone()));
                }
            }
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_DROPFILES => {
            let hdrop = wparam as Handle;
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, null_mut(), 0);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, null_mut(), 0);
                let mut buf = vec![0u16; (len + 1) as usize];
                DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
                buf.pop();
                host.state
                    .shelf_items
                    .push(ShelfItem::from_path(&String::from_utf16_lossy(&buf)));
            }
            DragFinish(hdrop);
            if !host.state.smoke {
                save_shelf_items(&host.state.shelf_items);
            }
            host.state.active_tab = TAB_SHELF;
            host.state.expanded = true;
            host.dirty = true;
            host.state.wake_motion();
            0
        }
        WM_QUICK_BROWSE => {
            if !host.state.modal_dialog_open {
                host.state.modal_dialog_open = true;
                if let Some(chosen) = open_file_dialog(
                    hwnd,
                    &[
                        (
                            "Programs & Shortcuts (*.exe;*.lnk;*.bat;*.cmd)",
                            "*.exe;*.lnk;*.bat;*.cmd",
                        ),
                        ("All Files (*.*)", "*.*"),
                    ],
                    "Select application or shortcut",
                ) {
                    host.state.apply_quick_browse_path(&chosen);
                    host.dirty = true;
                }
                host.state.modal_dialog_open = false;
                host.state.wake_motion();
            }
            0
        }
        WM_SETTINGS_IMPORT_BG => {
            if !host.state.modal_dialog_open {
                host.state.modal_dialog_open = true;
                let owner = if !host.settings_win.hwnd.is_null() {
                    host.settings_win.hwnd
                } else {
                    hwnd
                };
                if let Some(chosen) = open_file_dialog(
                    owner,
                    &[(
                        "Images (*.png;*.jpg;*.jpeg;*.webp;*.bmp)",
                        "*.png;*.jpg;*.jpeg;*.webp;*.bmp",
                    )],
                    "Choose notch background image",
                ) {
                    let dest = tasks::data_path("background.png");
                    host.request_custom_bg_load(chosen, dest, true);
                }
                host.state.modal_dialog_open = false;
                host.settings_dirty = true;
                host.state.wake_motion();
            }
            0
        }
        WM_SHELF_ADD_FILES => {
            if !host.state.modal_dialog_open {
                host.state.modal_dialog_open = true;
                if let Some(chosen) =
                    open_file_dialog(hwnd, &[("All Files (*.*)", "*.*")], "Add file to Shelf")
                {
                    host.state.shelf_items.push(ShelfItem::from_path(&chosen));
                    if !host.state.smoke {
                        save_shelf_items(&host.state.shelf_items);
                    }
                    host.dirty = true;
                }
                host.state.modal_dialog_open = false;
                host.state.wake_motion();
            }
            0
        }
        tray::CALLBACK => {
            if let Some(t) = &host.tray {
                match t.handle(lparam) {
                    tray::item::SETTINGS => {
                        host.settings_win
                            .open(&host.gpu, &mut host.state, settings_wnd_proc);
                        SetWindowLongPtrW(
                            host.settings_win.hwnd,
                            -21,
                            (host as *mut AppHost) as isize,
                        );
                        host.settings_dirty = true;
                        host.state.wake_motion();
                    }
                    tray::item::QUIT => {
                        host.running.store(false, Ordering::Release);
                        PostQuitMessage(0);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_DESTROY => {
            host.running.store(false, Ordering::Release);
            PostQuitMessage(0);
            0
        }
        other => {
            if let Some(t) = &host.tray {
                if t.is_taskbar_created(other) {
                    t.add();
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    let ptr = GetWindowLongPtrW(hwnd, -21) as *mut AppHost;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let host = &mut *ptr;
    let scale = host.state.scale.max(0.5) as f32;

    match msg {
        WM_NCHITTEST => {
            let mut wr = WinRect::default();
            if GetWindowRect(hwnd, &mut wr) != 0 {
                let x_pt = (loword_i16(lparam) - wr.left as f32) / scale;
                let y_pt = (hiword_i16(lparam) - wr.top as f32) / scale;
                if is_titlebar_drag(x_pt, y_pt) && x_pt < SETTINGS_W as f32 - 44.0 {
                    return 2; // HTCAPTION
                }
            }
            1 // HTCLIENT
        }
        WM_MOUSEMOVE => {
            if !host.settings_tracking_mouse {
                let mut tme = TrackMouseEventStruct {
                    size: size_of::<TrackMouseEventStruct>() as u32,
                    flags: 0x0002, // TME_LEAVE
                    hwnd,
                    hover_time: 0,
                };
                TrackMouseEvent(&mut tme);
                host.settings_tracking_mouse = true;
            }
            host.settings_win
                .input
                .push_mouse_move(loword_i16(lparam) / scale, hiword_i16(lparam) / scale);
            host.settings_dirty = true;
            host.state.wake_motion();
            0
        }
        WM_MOUSELEAVE => {
            host.settings_tracking_mouse = false;
            host.settings_win.input.push_mouse_leave();
            host.settings_dirty = true;
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) == 1 {
                host.settings_win.input.reapply_cursor();
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DPICHANGED => {
            let dpi = GetDpiForWindow(hwnd);
            let new_scale = if dpi > 0 {
                dpi as f64 / 96.0
            } else {
                host.state.scale
            };
            host.settings_win.on_dpi_changed(&host.gpu, new_scale);
            host.settings_dirty = true;
            0
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP => {
            let (btn, pressed) = match msg {
                WM_LBUTTONDOWN => (PointerButton::Primary, true),
                WM_LBUTTONUP => (PointerButton::Primary, false),
                WM_RBUTTONDOWN => (PointerButton::Secondary, true),
                _ => (PointerButton::Secondary, false),
            };
            host.settings_win.input.push_mouse_button(
                loword_i16(lparam) / scale,
                hiword_i16(lparam) / scale,
                btn,
                pressed,
                current_win32_modifiers(),
            );
            host.settings_dirty = true;
            host.state.wake_motion();
            0
        }
        WM_MOUSEWHEEL => {
            host.settings_win
                .input
                .push_wheel(0.0, wheel_lines(wparam), current_win32_modifiers());
            host.settings_dirty = true;
            host.state.wake_motion();
            0
        }
        WM_KEYDOWN | WM_KEYUP => {
            let pressed = msg == WM_KEYDOWN;
            if pressed && wparam == 0x1B && !host.state.modal_dialog_open {
                host.settings_win.hide(&mut host.state);
                return 0;
            }
            host.settings_win.input.push_key(
                wparam as u32,
                pressed,
                false,
                current_win32_modifiers(),
            );
            host.settings_dirty = true;
            0
        }
        WM_CLOSE => {
            if !host.state.modal_dialog_open {
                host.settings_win.hide(&mut host.state);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Runs the deterministic headless GPU smoke test (WARP offscreen fallback on CI)
/// and writes `PASS: ...` or `FAIL: ...` to `smoke-result.txt`.
unsafe fn run_smoke_test(host: &mut AppHost) {
    let mut errors: Vec<String> = Vec::new();

    // 1. Collapsed initial state (140x36)
    for _ in 0..40 {
        host.state.advance(1.0 / 60.0);
    }
    let col_w = host.state.panel_w_now().round() as i32;
    let col_h = host.state.panel_h_now().round() as i32;
    if col_w != CLOCK_W as i32 || col_h != COL_H as i32 {
        errors.push(format!(
            "collapsed expected {}x{}, got {}x{}",
            CLOCK_W as i32, COL_H as i32, col_w, col_h
        ));
    }

    // 2. Render collapsed frame via full 3-pass wgpu + egui pipeline & read back pixels
    host.dirty = true;
    host.render_notch_frame();
    let (w_px, h_px) = host.surface.size();
    let scale = host.state.scale.max(0.5);
    if let Some(bgra) = host.surface.readback_bgra(&host.gpu) {
        let cx = (w_px / 2) as usize;
        let cy = ((COL_H * 0.5 * scale).round() as usize).min((h_px - 1) as usize);
        let center_a = bgra[(cy * w_px as usize + cx) * 4 + 3];
        let corner_a = bgra[((h_px as usize - 2) * w_px as usize + 2) * 4 + 3];
        if center_a < 200 {
            errors.push(format!(
                "collapsed pill center alpha expected >=200, got {center_a}"
            ));
        }
        if corner_a != 0 {
            errors.push(format!(
                "transparent canvas corner alpha expected 0, got {corner_a}"
            ));
        }
    } else {
        errors.push("offscreen GPU readback returned None".into());
    }

    // 3. Expand to Music tab (460x196)
    host.state.expanded = true;
    for _ in 0..90 {
        host.state.advance(1.0 / 60.0);
    }
    let exp_w = host.state.panel_w_now().round() as i32;
    let exp_h = host.state.panel_h_now().round() as i32;
    if (exp_w - NP_W as i32).abs() > 2 || (exp_h - EXP_H as i32).abs() > 2 {
        errors.push(format!(
            "expanded expected ~{}x{}, got {}x{}",
            NP_W as i32, EXP_H as i32, exp_w, exp_h
        ));
    }
    host.dirty = true;
    host.render_notch_frame();

    // 4. Exercise OLE shelf drag messages (0x8004-0x8006) + folder grouping/ungrouping
    notch_wnd_proc(host.hwnd, WM_OLE_DRAG_ENTER, 0, 0);
    if !host.state.shelf_drag_over || host.state.active_tab != TAB_SHELF {
        errors.push("WM_OLE_DRAG_ENTER did not activate Shelf drop state".into());
    }
    notch_wnd_proc(host.hwnd, WM_OLE_DRAG_LEAVE, 0, 0);
    if host.state.shelf_drag_over {
        errors.push("WM_OLE_DRAG_LEAVE did not clear shelf_drag_over".into());
    }
    let dropped = vec![r"C:\smoke\a.txt".to_string(), r"C:\smoke\b.txt".to_string()];
    notch_wnd_proc(
        host.hwnd,
        WM_OLE_DRAG_DROP,
        (&dropped as *const Vec<String>) as usize,
        0,
    );
    if host.state.shelf_items.len() != 2 {
        errors.push(format!(
            "expected 2 dropped shelf items, got {}",
            host.state.shelf_items.len()
        ));
    } else {
        host.state.merge_shelf_items(0, 1);
        if host.state.shelf_items.len() != 1 || !host.state.shelf_items[0].is_group() {
            errors.push("shelf folder grouping failed".into());
        } else {
            host.state.remove_folder_child(0, 0);
            if host.state.shelf_items.len() != 1 || host.state.shelf_items[0].is_group() {
                errors.push("shelf folder auto-ungroup failed".into());
            }
        }
    }

    // 5. Collapse + switch to Floating Island mode and verify ActiveRegionShapes gap exclusion
    host.state.expanded = false;
    host.state.settings.notch_style = 1;
    host.state.media.playing = true;
    host.state.pomo.toggle(Instant::now());
    for _ in 0..90 {
        host.state.advance(1.0 / 60.0);
    }
    host.update_region();
    let geom = host.state.island_geometry();
    if let Some(shapes) = &host.last_region {
        let ox = host.state.origin_x();
        let top_y = host.state.top_y_now();
        let center_x = ((ox + geom.main_x + geom.main_w * 0.5) * scale).round() as i32;
        let center_y = ((top_y + COL_H * 0.5) * scale).round() as i32;
        if !shapes.contains(center_x, center_y) {
            errors.push("ActiveRegionShapes missing Island pill center".into());
        }
        if shapes.contains(2, (h_px as i32) - 2) {
            errors.push("ActiveRegionShapes failed to exclude transparent outer canvas".into());
        }
        if let Some(rb) = geom.right {
            let gap_x = ((ox + geom.main_x + geom.main_w + 4.0) * scale).round() as i32;
            let gap_y = ((top_y + rb.cy) * scale).round() as i32;
            if shapes.contains(gap_x, gap_y) {
                errors.push("ActiveRegionShapes failed to exclude 8 pt Island bubble gap".into());
            }
        }
    } else {
        errors.push("last_region was None after update_region".into());
    }
    host.render_notch_frame();

    // 6. Return to Classic Notch idle collapsed (140x36)
    host.state.settings.notch_style = 0;
    host.state.media.playing = false;
    host.state.pomo.reset();
    for _ in 0..90 {
        host.state.advance(1.0 / 60.0);
    }
    let final_w = host.state.panel_w_now().round() as i32;
    let final_h = host.state.panel_h_now().round() as i32;
    if (final_w - CLOCK_W as i32).abs() > 1 || (final_h - COL_H as i32).abs() > 1 {
        errors.push(format!(
            "final collapse expected 140x36, got {final_w}x{final_h}"
        ));
    }

    let _ = (ISLAND_TOP_GAP, BubbleKind::None);
    let summary = if errors.is_empty() {
        format!(
            "PASS: gpu egui+wgpu rendering (warp={}); expanded {}x{}, collapsed {}x{}; shelf integration & folder grouping verified; mode transition & region exclusion verified",
            host.gpu.is_warp, exp_w, exp_h, final_w, final_h
        )
    } else {
        format!("FAIL: {}", errors.join("; "))
    };
    let _ = std::fs::write("smoke-result.txt", format!("{summary}\n"));
}

fn spawn_pacer_thread(
    hwnd: Hwnd,
    running: Arc<AtomicBool>,
    pace: Arc<std::sync::atomic::AtomicU32>,
    wake: Arc<WakeEvent>,
) {
    let hwnd_val = hwnd as usize;
    let _ = std::thread::Builder::new()
        .name("wisp-pacer".into())
        .spawn(move || unsafe {
            // CREATE_WAITABLE_TIMER_HIGH_RESOLUTION (0x2) | MANUAL_RESET (0x1)
            let timer = CreateWaitableTimerExW(null_mut(), null(), 0x0000_0003, 0x001F_0003);
            let wake_h = wake.raw_handle();
            while running.load(Ordering::Acquire) {
                let wait_ms = match pace.load(Ordering::Acquire) {
                    PACE_MOTION => 8i64,
                    PACE_AMBIENT => 33i64,
                    _ => 500i64,
                };
                if !timer.is_null() && !wake_h.is_null() {
                    let due = -(wait_ms * 10_000); // relative 100-ns ticks
                    SetWaitableTimer(timer, &due, 0, null_mut(), null_mut(), 0);
                    let handles = [wake_h, timer];
                    WaitForMultipleObjects(2, handles.as_ptr(), 0, 0xFFFF_FFFF);
                } else {
                    wake.wait(wait_ms as u32);
                }
                if !running.load(Ordering::Acquire) {
                    break;
                }
                PostMessageW(hwnd_val as Hwnd, WM_TICK, 0, 0);
            }
            if !timer.is_null() {
                CloseHandle(timer);
            }
        });
}

fn main() {
    diagnostics::init();
    if updater::helper_mode() {
        return;
    }
    unsafe {
        SetUnhandledExceptionFilter(seh_filter);
    }
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        diagnostics::error(
            "panic",
            &format!("Rust panic; location={location}; payload omitted for privacy"),
        );
    }));

    let smoke = std::env::args().any(|a| a == "--smoke-test");

    unsafe {
        // Single-instance guard (skipped in smoke-test so CI/dev runs don't conflict)
        let mutex = if !smoke {
            let m = CreateMutexW(
                null_mut(),
                1,
                wide("Local\\WispNotchSingleInstance").as_ptr(),
            );
            if !m.is_null() && GetLastError() == 183 {
                CloseHandle(m);
                return;
            }
            m
        } else {
            null_mut()
        };

        OleInitialize(null_mut());
        SetProcessDPIAware();

        let init_w = CANVAS_W.round() as i32;
        let init_h = CANVAS_H.round() as i32;
        let hwnd = create_notch_window("WispNotchGpu", notch_wnd_proc, init_w, init_h);
        if hwnd.is_null() {
            diagnostics::error("window", "Failed to create fixed-canvas notch HWND");
            OleUninitialize();
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
            return;
        }
        DragAcceptFiles(hwnd, 1);

        let mut host = match AppHost::new(hwnd, smoke) {
            Ok(h) => Box::new(h),
            Err(e) => {
                diagnostics::error("gpu", &format!("Failed to initialize GPU host: {e}"));
                if smoke {
                    let _ =
                        std::fs::write("smoke-result.txt", format!("FAIL: gpu init error: {e}\n"));
                }
                OleUninitialize();
                if !mutex.is_null() {
                    CloseHandle(mutex);
                }
                return;
            }
        };

        SetWindowLongPtrW(hwnd, -21, (&mut *host) as *mut AppHost as isize);
        let screen_w = GetSystemMetrics(0);
        let (w_px, h_px) = host.surface.size();
        position_notch_canvas(hwnd, screen_w, w_px as i32, h_px as i32, !smoke);

        if smoke {
            run_smoke_test(&mut host);
            revoke_drop_target(hwnd, host.drop_target.take());
            SetWindowLongPtrW(hwnd, -21, 0);
            drop(host);
            OleUninitialize();
            return;
        }

        updater::health_ready();
        diagnostics::info(
            "app",
            &format!(
                "Wisp egui+wgpu host initialized (warp={})",
                host.gpu.is_warp
            ),
        );

        spawn_pacer_thread(
            hwnd,
            host.running.clone(),
            host.state.pace.clone(),
            host.state.wake.clone(),
        );

        let mut msg: WinMsg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        host.running.store(false, Ordering::Release);
        host.state.wake.signal();
        revoke_drop_target(hwnd, host.drop_target.take());
        SetWindowLongPtrW(hwnd, -21, 0);
        tasks::flush_data_writes();
        drop(host);
        OleUninitialize();
        if !mutex.is_null() {
            CloseHandle(mutex);
        }
    }
}
