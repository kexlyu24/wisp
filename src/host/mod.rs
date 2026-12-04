//! Fixed-canvas Win32 HWND creation for the `WS_EX_NOREDIRECTIONBITMAP` DirectComposition notch
//! and lazy Settings window, plus DPI and monitor placement helpers.
#![allow(dead_code)]

pub mod input;
pub mod ole_drop;
pub mod region;

use std::ffi::c_void;
use std::ptr::null_mut;

pub(crate) type Hwnd = *mut c_void;
pub(crate) type Handle = *mut c_void;

pub(crate) const CANVAS_W: f64 = 736.0;
pub(crate) const CANVAS_H: f64 = 380.0;
pub(crate) const SETTINGS_W: f64 = 620.0;
pub(crate) const SETTINGS_H: f64 = 420.0;

const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_SHOWWINDOW: u32 = 0x0040;

#[repr(C)]
struct WindowClass {
    size: u32,
    style: u32,
    proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu: *const u16,
    name: *const u16,
    small_icon: Handle,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(cls: *const WindowClass) -> u16;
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
    fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn LoadCursorW(inst: Handle, name: *const u16) -> Handle;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, val: isize) -> isize;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn SetFocus(hwnd: Hwnd) -> Hwnd;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Creates the fixed-canvas `WS_EX_NOREDIRECTIONBITMAP` notch HWND centered at the top edge
/// of the primary monitor.
pub(crate) unsafe fn create_notch_window(
    class_name: &str,
    proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    canvas_w_px: i32,
    canvas_h_px: i32,
) -> Hwnd {
    let inst = GetModuleHandleW(std::ptr::null());
    let cls_w = wide(class_name);
    let wc = WindowClass {
        size: std::mem::size_of::<WindowClass>() as u32,
        style: 0,
        proc,
        cls_extra: 0,
        wnd_extra: 0,
        instance: inst,
        icon: null_mut(),
        cursor: LoadCursorW(null_mut(), 32512 as *const u16),
        background: null_mut(),
        menu: std::ptr::null(),
        name: cls_w.as_ptr(),
        small_icon: null_mut(),
    };
    RegisterClassExW(&wc);
    let screen_w = GetSystemMetrics(0);
    let x = (screen_w - canvas_w_px) / 2;
    CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
        cls_w.as_ptr(),
        wide("Wisp").as_ptr(),
        WS_POPUP,
        x,
        0,
        canvas_w_px,
        canvas_h_px,
        null_mut(),
        null_mut(),
        inst,
        null_mut(),
    )
}

/// Creates the standalone `620×420` `WS_EX_NOREDIRECTIONBITMAP` Settings popup HWND (non-topmost).
pub(crate) unsafe fn create_settings_window(
    class_name: &str,
    proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    x: i32,
    y: i32,
    w_px: i32,
    h_px: i32,
) -> Hwnd {
    let inst = GetModuleHandleW(std::ptr::null());
    let cls_w = wide(class_name);
    let wc = WindowClass {
        size: std::mem::size_of::<WindowClass>() as u32,
        style: 0,
        proc,
        cls_extra: 0,
        wnd_extra: 0,
        instance: inst,
        icon: null_mut(),
        cursor: LoadCursorW(null_mut(), 32512 as *const u16),
        background: null_mut(),
        menu: std::ptr::null(),
        name: cls_w.as_ptr(),
        small_icon: null_mut(),
    };
    RegisterClassExW(&wc);
    CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
        cls_w.as_ptr(),
        wide("Wisp Settings").as_ptr(),
        WS_POPUP,
        x,
        y,
        w_px,
        h_px,
        null_mut(),
        null_mut(),
        inst,
        null_mut(),
    )
}

/// Repositions the fixed-canvas notch HWND only on initial show, `WM_DPICHANGED`, or `WM_DISPLAYCHANGE`.
pub(crate) unsafe fn position_notch_canvas(
    hwnd: Hwnd,
    screen_w: i32,
    canvas_w_px: i32,
    canvas_h_px: i32,
    show: bool,
) {
    if hwnd.is_null() {
        return;
    }
    let x = (screen_w - canvas_w_px) / 2;
    let mut flags = SWP_NOACTIVATE | SWP_NOZORDER;
    if show {
        flags |= SWP_SHOWWINDOW;
    }
    SetWindowPos(hwnd, null_mut(), x, 0, canvas_w_px, canvas_h_px, flags);
}

/// Toggles `WS_EX_NOACTIVATE` for text editing: clears `WS_EX_NOACTIVATE` and grants Win32 focus
/// while an `egui::TextEdit` is active, and restores `WS_EX_NOACTIVATE` when editing ends.
pub(crate) unsafe fn set_notch_text_activation(hwnd: Hwnd, allow_activate: bool) {
    if hwnd.is_null() {
        return;
    }
    let ex = GetWindowLongPtrW(hwnd, -20) as u32;
    if allow_activate {
        if ex & WS_EX_NOACTIVATE != 0 {
            SetWindowLongPtrW(hwnd, -20, (ex & !WS_EX_NOACTIVATE) as isize);
        }
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    } else if ex & WS_EX_NOACTIVATE == 0 {
        SetWindowLongPtrW(hwnd, -20, (ex | WS_EX_NOACTIVATE) as isize);
    }
}

/// Toggles `WS_EX_TRANSPARENT` for passive click-through HUD in `HostFullscreen::Borderless`
/// without clipping the visual DirectComposition output via an empty `SetWindowRgn`.
pub(crate) unsafe fn set_click_through(hwnd: Hwnd, enable: bool) {
    if hwnd.is_null() {
        return;
    }
    let ex = GetWindowLongPtrW(hwnd, -20) as u32;
    if enable {
        if ex & WS_EX_TRANSPARENT == 0 {
            SetWindowLongPtrW(hwnd, -20, (ex | WS_EX_TRANSPARENT) as isize);
        }
    } else if ex & WS_EX_TRANSPARENT != 0 {
        SetWindowLongPtrW(hwnd, -20, (ex & !WS_EX_TRANSPARENT) as isize);
    }
}
