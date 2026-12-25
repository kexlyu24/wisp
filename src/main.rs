#![windows_subsystem = "windows"]

mod anim;
mod backdrop;
mod cover;
mod diagnostics;
mod draw;
mod island;
mod liquid_glass;
mod lyrics;
mod media;
mod monitor;
mod notify;
mod pacing;
mod pages;
mod paint;
mod render;
mod settings;
mod settings_win;
mod shelf_io;
mod state;
mod tasks;
mod text_cache;
mod todo_input;
mod tray;
mod updater;
mod volume;
mod web_drop;
mod win32;
mod wndproc;
pub(crate) use anim::*;
use backdrop::*;
use cover::*;
use draw::*;
use pacing::*;
use pages::*;
use paint::*;
use shelf_io::*;
pub(crate) use state::*;
use std::{ffi::c_void, mem::size_of, ptr::null_mut};
pub(crate) use text_cache::*;
pub(crate) use win32::*;
pub(crate) use wndproc::*;
// Logical-pixel geometry shared by painting and hit testing.
// Collapsed: narrow while only the clock shows, widening to COL_W as playback brings in artwork and waveform.
// Playback chirp: artwork occupies 12..34 pt, the clock box is a fixed 96 pt centred, and the
// waveform starts at COL_W - 30 pt, so 232 pt still leaves ~44 pt of clearance on each side.
pub(crate) const CLOCK_W: f64 = 140.;
pub(crate) const COL_W: f64 = 232.;
pub(crate) const COL_H: f64 = 36.;
/// Notification pill: the collapsed notch grows to this size while a notification shows.
pub(crate) const NOTICE_W: f64 = 380.;
pub(crate) const NOTICE_H: f64 = 68.;
pub(crate) const NOTICE_ICON: f64 = 38.;
/// Minimal notch: what the closed notch shrinks to while it would cover another window's content.
pub(crate) const MINI_W: f64 = 120.;
pub(crate) const MINI_H: f64 = 6.;
pub(crate) const EXP_W: f64 = 640.;
pub(crate) const EXP_H: f64 = 196.;
// Each page has its own expanded width; the panel springs between them. The DIB leaves room for overshoot.
pub(crate) const NP_W: f64 = 460.;
pub(crate) const CAL_W: f64 = 440.;
pub(crate) const CAL_H: f64 = 260.;
/// Calendar agenda (left pane): field, time row and buttons while composing, then the list.
pub(crate) const AGENDA_X: f64 = 20.;
pub(crate) const AGENDA_W: f64 = 196.;
pub(crate) const AGENDA_FIELD_Y: f64 = 68.;
pub(crate) const AGENDA_FIELD_H: f64 = 30.;
pub(crate) const AGENDA_TIME_Y: f64 = 106.;
pub(crate) const AGENDA_BTN_Y: f64 = 138.;
pub(crate) const AGENDA_ROW_H: f64 = 28.;
/// Steps of the time picker, in minutes.
pub(crate) const AGENDA_STEP: u32 = 15;
pub(crate) const DIB_W: f64 = EXP_W + 96.;
pub(crate) const TODO_W: f64 = 440.;
pub(crate) const POMO_W: f64 = 440.;
pub(crate) const QUICK_W: f64 = 440.;
pub(crate) const QUICK_H: f64 = 250.;
pub(crate) const TAB_MUSIC: usize = 0;
pub(crate) const TAB_CAL: usize = 1;
pub(crate) const TAB_TODO: usize = 2;
pub(crate) const TAB_POMO: usize = 3;
pub(crate) const TAB_SHELF: usize = 4;
pub(crate) const TAB_QUICK: usize = 5;
pub(crate) const TAB_NOTIF: usize = 6;
pub(crate) const TAB_COUNT: usize = 7;
pub(crate) const HEADER_SETTINGS: i32 = 11;
pub(crate) const HEADER_HOVER_SLOTS: usize = TAB_COUNT + 2;
pub(crate) const HEADER_HOVER_CLEAR: usize = TAB_COUNT;
pub(crate) const HEADER_HOVER_GEAR: usize = TAB_COUNT + 1;
pub(crate) const HEADER_HOVER_PILL_ALPHA: f64 = 0.12;
pub(crate) const HEADER_HOVER_LIFT: f64 = 1.5;
pub(crate) fn header_hover_slot(hit: i32) -> Option<usize> {
    if (0..TAB_COUNT as i32).contains(&hit) {
        Some(hit as usize)
    } else if hit == 10 {
        Some(HEADER_HOVER_CLEAR)
    } else if hit == HEADER_SETTINGS {
        Some(HEADER_HOVER_GEAR)
    } else {
        None
    }
}
pub(crate) fn is_right_aligned_header_hit(hit: i32) -> bool {
    hit == TAB_NOTIF as i32 || hit == 10 || hit == HEADER_SETTINGS
}
pub(crate) fn page_w(tab: usize) -> f64 {
    [NP_W, CAL_W, TODO_W, POMO_W, EXP_W, QUICK_W, NOTIF_W][tab.min(TAB_COUNT - 1)]
}
pub(crate) fn gear_rect(panel_w: f64) -> (f64, f64) {
    (panel_w - 24. - 34., 34.)
}
/// Notification Center page geometry: 3 cards visible at a time.
pub(crate) const NOTIF_W: f64 = 440.;
pub(crate) const NOTIF_H: f64 = 246.;
pub(crate) const NOTIF_ROWS: usize = 3;
pub(crate) const NOTIF_Y0: f64 = 46.;
pub(crate) const NOTIF_CARD_H: f64 = 58.;
pub(crate) const NOTIF_CARD_GAP: f64 = 6.;
pub(crate) const NOTIF_GLASS_RADIUS: f64 = 18.;
/// Switch rows in layout order: five in "Notch", three in "General". Ids are `tray::item`s.
pub(crate) const SETTING_ROWS: [(&str, usize); 8] = [
    ("Open on hover", tray::item::OPEN_ON_HOVER),
    ("Minimal mode", tray::item::MINIMAL_MANUAL),
    ("Auto minimal mode", tray::item::MINIMAL),
    ("Lyrics when closed", tray::item::COLLAPSED_LYRICS),
    ("Notifications", tray::item::NOTIFICATIONS),
    ("24-hour clock", tray::item::CLOCK_24H),
    ("Match Windows motion", tray::item::FOLLOW_ANIMATIONS),
    ("Start with Windows", tray::item::AUTOSTART),
];
pub(crate) const ROW_Y0: f64 = 82.;
pub(crate) const ROW_H: f64 = 26.;
pub(crate) const TODO_ROWS: usize = 4;
pub(crate) const HEADER_H: f64 = 40.;
pub(crate) const MEDIA_X: f64 = 24.;
pub(crate) const MEDIA_R: f64 = NP_W - 24.;
pub(crate) const ART_SIZE: f64 = 72.;
// Now Playing is laid out from the panel's bottom edge so it can grow for lyrics: scrubber at h-66, controls at h-26.
pub(crate) const TRANSPORT_X: [f64; 3] = [182., 230., 278.];
pub(crate) const NP_LYRICS_H: f64 = 300.;
pub(crate) const LYRIC_ART: f64 = 44.;
pub(crate) const LYRIC_TOP: f64 = 100.;
pub(crate) const LYRIC_BOTTOM_PAD: f64 = 84.;
pub(crate) const LYRIC_FOLLOW_W: f64 = 64.;
pub(crate) const LYRIC_FOLLOW_H: f64 = 24.;
pub(crate) const LYRIC_FOLLOW_PAD: f64 = 8.;
pub(crate) const LYRIC_SCROLL_STEP: f64 = 1.25;
pub(crate) const LYRIC_MANUAL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(6);
pub(crate) const DIB_H: f64 = NP_LYRICS_H + 60.;
// Collapsed lyric line: the notch widens to fit it, up to MAX_LYRIC_W.
pub(crate) const MAX_LYRIC_W: f64 = 620.;
pub(crate) const LYRICS_BTN_X: f64 = 40.;
pub(crate) const SPEAKER_X: f64 = 330.;
pub(crate) const VOL_X0: f64 = 346.;
pub(crate) const VOL_X1: f64 = 436.;
pub(crate) const CARD_W: f64 = 120.;
pub(crate) const CARD_H: f64 = 118.;
pub(crate) const CARD_GAP: f64 = 12.;
pub(crate) const CARD_Y: f64 = 50.;
pub(crate) const CLOSE_DX: f64 = 16.;
pub(crate) const CLOSE_DY: f64 = 14.;
// Apple dark-mode label and system colors.

const WHITE: u32 = rgb(245, 245, 247);
const SECONDARY: u32 = rgb(152, 152, 158);
const TERTIARY: u32 = rgb(99, 99, 104);
const RED: u32 = rgb(255, 69, 58);
const BLUE: u32 = rgb(10, 132, 255);
const ORANGE: u32 = rgb(255, 159, 10);
const GREEN: u32 = rgb(48, 209, 88);
/// Clear / Clear Done sit just left of the Notification Center / Settings tabs at the header's right edge.
fn clear_rect(panel_w: f64, tab: usize) -> (f64, f64) {
    if tab == TAB_TODO {
        (panel_w - 192., 90.)
    } else {
        (panel_w - 162., 60.)
    }
}
fn in_drop_zone(x: f64, y: f64) -> bool {
    (24. ..EXP_W - 24.).contains(&x) && (CARD_Y..EXP_H - 16.).contains(&y)
}
static INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
static INTER_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
/// Face name per weight: SF Pro Display if installed, else the bundled Inter (its Medium weight is its
/// own family, "Inter Medium"), else Segoe UI if Inter could not be loaded.
unsafe fn font_faces() -> fn(i32) -> &'static str {
    if font_installed("SF Pro Display") {
        return |_| "SF Pro Display";
    }
    let mut loaded = true;
    for data in [INTER_REGULAR, INTER_MEDIUM] {
        let mut count = 0u32;
        // Private to this process: nothing is installed, and the fonts go away when Wisp exits.
        if AddFontMemResourceEx(
            data.as_ptr().cast(),
            data.len() as u32,
            null_mut(),
            &mut count,
        )
        .is_null()
            || count == 0
        {
            loaded = false;
        }
    }
    if loaded && font_installed("Inter") && font_installed("Inter Medium") {
        |weight| {
            if weight >= 500 {
                "Inter Medium"
            } else {
                "Inter"
            }
        }
    } else {
        |_| "Segoe UI"
    }
}
/// True when GDI actually gives `face` (rather than a substitute) for a font of that name.
unsafe fn font_installed(face: &str) -> bool {
    let name = wide(face);
    let font = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, name.as_ptr());
    let dc = CreateCompatibleDC(null_mut());
    let old = SelectObject(dc, font);
    let mut buffer = [0u16; 64];
    let len = GetTextFaceW(dc, buffer.len() as i32, buffer.as_mut_ptr()).max(1) as usize - 1;
    SelectObject(dc, old);
    DeleteObject(font);
    DeleteDC(dc);
    String::from_utf16_lossy(&buffer[..len.min(buffer.len())]).eq_ignore_ascii_case(face)
}
#[repr(C)]
struct ExceptionRecord {
    code: u32,
    flags: u32,
    record: *mut ExceptionRecord,
    address: *mut std::ffi::c_void,
    num_params: u32,
    params: [usize; 15],
}

#[repr(C)]
struct ExceptionPointers {
    record: *mut ExceptionRecord,
    context: *mut std::ffi::c_void,
}

unsafe extern "system" fn seh_filter(ep: *mut ExceptionPointers) -> i32 {
    if !ep.is_null() && !(*ep).record.is_null() {
        let code = (*(*ep).record).code;
        diagnostics::crash(code);
    }
    1
}

extern "system" {
    fn SetUnhandledExceptionFilter(
        handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32,
    ) -> *mut std::ffi::c_void;
}

fn main() {
    diagnostics::init();
    if updater::helper_mode() {
        return;
    }
    let smoke = std::env::args().any(|a| a == "--smoke-test");
    let _single_instance = if should_enforce_single_instance(std::env::args()) {
        match acquire_single_instance() {
            Some(guard) => Some(guard),
            None => return,
        }
    } else {
        None
    };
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
    unsafe {
        OleInitialize(null_mut());
        SetProcessDPIAware();
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("WispNotch");
        let wc = WindowClass {
            size: size_of::<WindowClass>() as u32,
            style: 3,
            proc: procedure,
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: tray::make_window_icon(32),
            cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
            background: null_mut(),
            menu: std::ptr::null(),
            name: class.as_ptr(),
            small_icon: tray::make_window_icon(16),
        };
        if RegisterClassExW(&wc) == 0 {
            diagnostics::failure(
                "window",
                "Register window class",
                &std::io::Error::last_os_error(),
            );
            OleUninitialize();
            return;
        }
        let hwnd = CreateWindowExW(
            0x0800_0000 | 0x80000 | 0x80 | 0x8,
            class.as_ptr(),
            wide("Wisp").as_ptr(),
            0x80000000,
            0,
            0,
            248,
            42,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if hwnd.is_null() {
            diagnostics::failure(
                "window",
                "Create native window",
                &std::io::Error::last_os_error(),
            );
            OleUninitialize();
            return;
        }
        DragAcceptFiles(hwnd, 1);
        ChangeWindowMessageFilter(0x0233, 1);
        ChangeWindowMessageFilter(0x0049, 1);
        ChangeWindowMessageFilter(0x004A, 1);
        let drop_target = Box::into_raw(Box::new(DropTarget {
            lp_vtbl: &DROP_TARGET_VTBL,
            hwnd,
        }));
        RegisterDragDrop(hwnd, drop_target as *mut c_void);
        let mut state = Box::new(State::new(hwnd, smoke, drop_target));
        state.apply_settings();
        state.sync_minimal_hotkey(hwnd);
        state.snap_switches();
        SetWindowLongPtrW(hwnd, -21, (&mut *state) as *mut State as isize);
        state.update_fullscreen(hwnd, std::time::Instant::now());
        if state.fullscreen_mode != FullscreenMode::Exclusive {
            state.layout(hwnd);
            ShowWindow(hwnd, 4);
            ensure_topmost(hwnd);
        }
        updater::health_ready();
        if !smoke {
            settings::sync_installed_version();
        }
        diagnostics::info("app", "Native window initialized successfully");
        let running = state.running.clone();
        let pace = state.pace.clone();
        let wake = state.wake.clone();
        let window = hwnd as usize;
        std::thread::spawn(move || {
            let library = LoadLibraryW(wide("dwmapi.dll").as_ptr());
            let address = GetProcAddress(library, b"DwmFlush\0".as_ptr());
            if address.is_null() {
                return;
            }
            let flush: unsafe extern "system" fn() -> i32 = std::mem::transmute(address);
            let mut last = std::time::Instant::now();
            let mut frame = refresh_interval();
            let mut checked = std::time::Instant::now();
            while running.load(std::sync::atomic::Ordering::Relaxed) {
                if checked.elapsed() > std::time::Duration::from_secs(5) {
                    frame = refresh_interval();
                    checked = std::time::Instant::now();
                }
                match pace.load(std::sync::atomic::Ordering::Relaxed) {
                    PACE_MOTION => {
                        // DwmFlush waits for the next composition, so springs land on every vsync. When the display
                        // is off or the session is locked it returns instantaneously (<1 ms) or fails; only then
                        // fall back to a timed wait so high-refresh monitors (144–360 Hz) never falsely stall on
                        // a 15.6 ms OS timer tick after waking mid-vsync.
                        let waited = flush() >= 0;
                        let elapsed = last.elapsed();
                        if !waited || elapsed < std::time::Duration::from_millis(1) {
                            let rem = frame.saturating_sub(elapsed);
                            if !rem.is_zero() {
                                wake.wait(rem.as_millis().max(1) as u32);
                            }
                        }
                    }
                    PACE_AMBIENT => {
                        // Steady ambient motion (~30 Hz): avoids 144-240 Hz full repaints while waking
                        // immediately on user input via `wake`.
                        let rem = AMBIENT_INTERVAL.saturating_sub(last.elapsed());
                        if !rem.is_zero() {
                            wake.wait(rem.as_millis().max(1) as u32);
                        }
                    }
                    _ => {
                        // Idle: 10 Hz tick, woken in <1 ms on input via `wake`.
                        wake.wait(100);
                    }
                }
                last = std::time::Instant::now();
                if !running.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                SendMessageW(window as Hwnd, 0x8001, 0, 0);
            }
        });
        let mut msg: Message = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    tasks::flush_data_writes();
    diagnostics::info("app", "Wisp stopped normally");
}
#[cfg(test)]
mod tests;
