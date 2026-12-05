#![windows_subsystem = "windows"]

mod diagnostics;
mod island;
mod liquid_glass;
mod lyrics;
mod media;
mod notify;
mod render;
mod settings;
mod settings_win;
mod tasks;
mod todo_input;
mod tray;
mod updater;
mod volume;
mod web_drop;
use std::{ffi::c_void, mem::size_of, ptr::null_mut};
type Handle = *mut c_void;
type Hwnd = Handle;
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct Message {
    hwnd: Hwnd,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
    private: u32,
}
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
#[repr(C)]
struct Paint {
    dc: Handle,
    erase: i32,
    rect: Rect,
    restore: i32,
    update: i32,
    reserved: [u8; 32],
}
#[repr(C)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    bytes: u32,
    x: i32,
    y: i32,
    used: u32,
    important: u32,
}
#[repr(C)]
struct Size {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Blend {
    op: u8,
    flags: u8,
    alpha: u8,
    format: u8,
}
#[repr(C)]
#[derive(Default)]
struct Time {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millis: u16,
}
#[repr(C)]
struct MouseTracking {
    size: u32,
    flags: u32,
    hwnd: Hwnd,
    hover_time: u32,
}
#[link(name = "user32")]
extern "system" {
    fn TrackMouseEvent(event: *mut MouseTracking) -> i32;
    fn MessageBeep(kind: u32) -> i32;
    fn SetFocus(hwnd: Hwnd) -> Hwnd;
    fn GetKeyState(key: i32) -> i16;
    fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, flags: u32) -> i32;
    fn UpdateLayeredWindow(
        hwnd: Hwnd,
        dst: Handle,
        pos: *const Point,
        size: *const Size,
        src: Handle,
        origin: *const Point,
        key: u32,
        blend: *const Blend,
        flags: u32,
    ) -> i32;
    fn SendMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize;
    pub(crate) fn PostMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
    fn RegisterClassExW(class: *const WindowClass) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(msg: *mut Message, hwnd: Hwnd, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Message) -> i32;
    fn DispatchMessageW(msg: *const Message) -> isize;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn GetClientRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn InvalidateRect(hwnd: Hwnd, rect: *const Rect, erase: i32) -> i32;
    fn BeginPaint(hwnd: Hwnd, paint: *mut Paint) -> Handle;
    fn EndPaint(hwnd: Hwnd, paint: *const Paint) -> i32;
    fn DrawTextW(dc: Handle, text: *const u16, len: i32, rect: *mut Rect, flags: u32) -> i32;
    fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Hwnd,
        rect: *const Rect,
    ) -> i32;
    fn DestroyMenu(menu: Handle) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn ChangeWindowMessageFilter(msg: u32, action: u32) -> i32;
    fn SetCapture(hwnd: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateDIBSection(
        dc: Handle,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: Handle,
        offset: u32,
    ) -> Handle;
    fn GdiFlush() -> i32;
    fn SaveDC(dc: Handle) -> i32;
    fn RestoreDC(dc: Handle, saved: i32) -> i32;
    fn IntersectClipRect(dc: Handle, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn SelectClipRgn(dc: Handle, region: Handle) -> i32;
    fn GetTextExtentPoint32W(dc: Handle, text: *const u16, len: i32, size: *mut Size) -> i32;
    fn GetTextFaceW(dc: Handle, count: i32, face: *mut u16) -> i32;
    fn AddFontMemResourceEx(
        data: *const c_void,
        len: u32,
        reserved: *mut c_void,
        count: *mut u32,
    ) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn DeleteDC(dc: Handle) -> i32;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn GetTextColor(dc: Handle) -> u32;
    fn GetCurrentObject(dc: Handle, kind: u32) -> Handle;
    fn GetClipBox(dc: Handle, rect: *mut Rect) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        angle: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        out: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn LoadLibraryW(name: *const u16) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    fn GetLocalTime(time: *mut Time);
    fn CreateEventW(
        security: *mut c_void,
        manual_reset: i32,
        initial_state: i32,
        name: *const u16,
    ) -> Handle;
    fn SetEvent(handle: Handle) -> i32;
    fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
    fn CloseHandle(handle: Handle) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn DragAcceptFiles(hwnd: Hwnd, accept: i32);
    fn DragQueryFileW(hdrop: Handle, ifile: u32, file: *mut u16, cch: u32) -> u32;
    fn DragFinish(hdrop: Handle);
    fn ShellExecuteW(
        hwnd: Hwnd,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> Handle;
    fn SHParseDisplayName(
        name: *const u16,
        bind: *mut c_void,
        pidl: *mut *mut c_void,
        attributes: u32,
        out: *mut u32,
    ) -> i32;
    fn SHCreateDataObject(
        folder: *const c_void,
        count: u32,
        pidls: *const *mut c_void,
        inner: *mut c_void,
        riid: *const Guid,
        out: *mut *mut c_void,
    ) -> i32;
    fn SHDoDragDrop(
        hwnd: Hwnd,
        data: *mut c_void,
        source: *mut c_void,
        effects: u32,
        effect: *mut u32,
    ) -> i32;
    fn ILFree(pidl: *mut c_void);
    fn SHQueryUserNotificationState(state: *mut u32) -> i32;
}
#[repr(C)]
struct OpenFileNameW {
    struct_size: u32,
    hwnd_owner: Hwnd,
    instance: Handle,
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
    cust_data: usize,
    hook: *mut c_void,
    template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}
#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
}
#[link(name = "ole32")]
extern "system" {
    fn OleInitialize(reserved: *mut c_void) -> i32;
    fn OleUninitialize();
    fn RegisterDragDrop(hwnd: Hwnd, drop_target: *mut c_void) -> i32;
    fn RevokeDragDrop(hwnd: Hwnd) -> i32;
    fn ReleaseStgMedium(medium: *mut StgMedium);
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PointL {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}
const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_IDATAOBJECT: Guid = Guid {
    data1: 0x0000010e,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_IDROPTARGET: Guid = Guid {
    data1: 0x00000122,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
#[repr(C)]
struct FormatEtc {
    cf_format: u16,
    _pad: [u8; 6],
    ptd: *mut c_void,
    dw_aspect: u32,
    lindex: i32,
    tymed: u32,
}
#[repr(C)]
struct StgMedium {
    tymed: u32,
    _pad: u32,
    h_global: Handle,
    unk_for_release: *mut c_void,
}
#[repr(C)]
struct IDropTargetVtbl {
    query_interface: unsafe extern "system" fn(
        this: *mut DropTarget,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32,
    add_ref: unsafe extern "system" fn(this: *mut DropTarget) -> u32,
    release: unsafe extern "system" fn(this: *mut DropTarget) -> u32,
    drag_enter: unsafe extern "system" fn(
        this: *mut DropTarget,
        p_data_obj: *mut IDataObject,
        grf_key_state: u32,
        pt: PointL,
        pdw_effect: *mut u32,
    ) -> i32,
    drag_over: unsafe extern "system" fn(
        this: *mut DropTarget,
        grf_key_state: u32,
        pt: PointL,
        pdw_effect: *mut u32,
    ) -> i32,
    drag_leave: unsafe extern "system" fn(this: *mut DropTarget) -> i32,
    drop: unsafe extern "system" fn(
        this: *mut DropTarget,
        p_data_obj: *mut IDataObject,
        grf_key_state: u32,
        pt: PointL,
        pdw_effect: *mut u32,
    ) -> i32,
}
#[repr(C)]
struct DropTarget {
    lp_vtbl: *const IDropTargetVtbl,
    hwnd: Hwnd,
}
#[repr(C)]
struct IDataObjectVtbl {
    query_interface: unsafe extern "system" fn(
        this: *mut c_void,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32,
    add_ref: unsafe extern "system" fn(this: *mut c_void) -> u32,
    release: unsafe extern "system" fn(this: *mut c_void) -> u32,
    get_data: unsafe extern "system" fn(
        this: *mut c_void,
        pformatetc: *const FormatEtc,
        pmedium: *mut StgMedium,
    ) -> i32,
}
#[repr(C)]
struct IDataObject {
    lp_vtbl: *const IDataObjectVtbl,
}
unsafe extern "system" fn dt_query_interface(
    this: *mut DropTarget,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> i32 {
    if ppv.is_null() {
        return 0x80070057u32 as i32;
    }
    if !riid.is_null() && (*riid == IID_IUNKNOWN || *riid == IID_IDROPTARGET) {
        *ppv = this as *mut c_void;
        1;
        return 0;
    }
    *ppv = null_mut();
    0x80004002u32 as i32
}
unsafe extern "system" fn dt_add_ref(_this: *mut DropTarget) -> u32 {
    1
}
unsafe extern "system" fn dt_release(_this: *mut DropTarget) -> u32 {
    1
}
unsafe extern "system" fn dt_drag_enter(
    this: *mut DropTarget,
    _p_data_obj: *mut IDataObject,
    _grf_key_state: u32,
    _pt: PointL,
    pdw_effect: *mut u32,
) -> i32 {
    if !pdw_effect.is_null() {
        *pdw_effect = 1;
    }
    if !this.is_null() {
        SendMessageW((*this).hwnd, 0x8004, 0, 0);
    }
    0
}
unsafe extern "system" fn dt_drag_over(
    this: *mut DropTarget,
    _grf_key_state: u32,
    pt: PointL,
    pdw_effect: *mut u32,
) -> i32 {
    if !pdw_effect.is_null() {
        *pdw_effect = 1;
    }
    if !this.is_null() {
        SendMessageW((*this).hwnd, 0x8007, pt.x as usize, pt.y as isize);
    }
    0
}
unsafe extern "system" fn dt_drag_leave(this: *mut DropTarget) -> i32 {
    if !this.is_null() {
        SendMessageW((*this).hwnd, 0x8005, 0, 0);
    }
    0
}
unsafe extern "system" fn dt_drop(
    this: *mut DropTarget,
    p_data_obj: *mut IDataObject,
    _grf_key_state: u32,
    _pt: PointL,
    pdw_effect: *mut u32,
) -> i32 {
    if !this.is_null() {
        let paths = extract_hdrop_paths(p_data_obj);
        if !paths.is_empty() {
            SendMessageW((*this).hwnd, 0x8006, &paths as *const _ as usize, 0);
        } else {
            let url = extract_browser_image(p_data_obj);
            SendMessageW((*this).hwnd, 0x8008, &url as *const _ as usize, 0);
        }
    }
    if !pdw_effect.is_null() {
        *pdw_effect = 1;
    }
    0
}
static DROP_TARGET_VTBL: IDropTargetVtbl = IDropTargetVtbl {
    query_interface: dt_query_interface,
    add_ref: dt_add_ref,
    release: dt_release,
    drag_enter: dt_drag_enter,
    drag_over: dt_drag_over,
    drag_leave: dt_drag_leave,
    drop: dt_drop,
};
unsafe fn extract_hdrop_paths(p_data_obj: *mut IDataObject) -> Vec<String> {
    if p_data_obj.is_null() {
        return Vec::new();
    }
    let vtbl = (*p_data_obj).lp_vtbl;
    if vtbl.is_null() {
        return Vec::new();
    }
    let format_etc = FormatEtc {
        cf_format: 15,
        _pad: [0; 6],
        ptd: null_mut(),
        dw_aspect: 1,
        lindex: -1,
        tymed: 1,
    };
    let mut medium: StgMedium = std::mem::zeroed();
    let get_data = (*vtbl).get_data;
    if get_data(p_data_obj as *mut c_void, &format_etc, &mut medium) != 0 {
        return Vec::new();
    }
    let mut paths = Vec::new();
    let hdrop = medium.h_global;
    if !hdrop.is_null() {
        let count = DragQueryFileW(hdrop, 0xFFFFFFFF, null_mut(), 0);
        paths.reserve(count as usize);
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, null_mut(), 0);
            let mut buf = vec![0u16; (len + 1) as usize];
            DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
            buf.pop();
            paths.push(String::from_utf16_lossy(&buf));
        }
    }
    ReleaseStgMedium(&mut medium);
    paths
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalLock(memory: Handle) -> *mut c_void;
    fn GlobalUnlock(memory: Handle) -> i32;
    fn GlobalSize(memory: Handle) -> usize;
}
unsafe fn drop_format_bytes(object: *mut IDataObject, format: u16) -> Option<Vec<u8>> {
    if object.is_null() || (*object).lp_vtbl.is_null() {
        return None;
    }
    let format = FormatEtc {
        cf_format: format,
        _pad: [0; 6],
        ptd: null_mut(),
        dw_aspect: 1,
        lindex: -1,
        tymed: 1,
    };
    let mut medium: StgMedium = std::mem::zeroed();
    if ((*(*object).lp_vtbl).get_data)(object.cast(), &format, &mut medium) != 0 {
        return None;
    }
    let mut bytes = None;
    if medium.tymed == 1 && !medium.h_global.is_null() {
        let size = GlobalSize(medium.h_global);
        if size > 0 && size <= 1024 * 1024 {
            let ptr = GlobalLock(medium.h_global);
            if !ptr.is_null() {
                bytes = Some(std::slice::from_raw_parts(ptr.cast::<u8>(), size).to_vec());
                GlobalUnlock(medium.h_global);
            }
        }
    }
    ReleaseStgMedium(&mut medium);
    bytes
}
/// QueryGetData only: inspect availability without reading image/chat contents.
unsafe fn diagnose_browser_formats(object: *mut IDataObject) {
    if object.is_null() || (*object).lp_vtbl.is_null() {
        return;
    }
    // IDataObject slot 5 is QueryGetData (after IUnknown, GetData, GetDataHere).
    let slots = (*object).lp_vtbl.cast::<*const c_void>();
    let query: unsafe extern "system" fn(*mut c_void, *const FormatEtc) -> i32 =
        std::mem::transmute(*slots.add(5));
    let formats = [
        ("CF_BITMAP", 2u16),
        ("CF_DIB", 8),
        ("CF_DIBV5", 17),
        ("PNG", RegisterClipboardFormatW(wide("PNG").as_ptr()) as u16),
        (
            "image/png",
            RegisterClipboardFormatW(wide("image/png").as_ptr()) as u16,
        ),
        (
            "FileGroupDescriptorW",
            RegisterClipboardFormatW(wide("FileGroupDescriptorW").as_ptr()) as u16,
        ),
        (
            "FileGroupDescriptor",
            RegisterClipboardFormatW(wide("FileGroupDescriptor").as_ptr()) as u16,
        ),
        (
            "FileContents",
            RegisterClipboardFormatW(wide("FileContents").as_ptr()) as u16,
        ),
    ];
    let mut probed = 0usize;
    let mut available = Vec::new();
    for (name, id) in formats {
        if id == 0 {
            continue;
        }
        for (medium, tymed) in [("HGLOBAL", 1u32), ("ISTREAM", 4), ("GDI", 16)] {
            // FileContents uses an item index; other formats conventionally use -1.
            let indices: &[i32] = if name == "FileContents" {
                &[-1, 0]
            } else {
                &[-1]
            };
            for index in indices {
                probed += 1;
                let format = FormatEtc {
                    cf_format: id,
                    _pad: [0; 6],
                    ptd: null_mut(),
                    dw_aspect: 1,
                    lindex: *index,
                    tymed,
                };
                if query(object.cast(), &format) == 0 {
                    if *index >= 0 {
                        available.push(format!("{name}/{medium}[{index}]"));
                    } else {
                        available.push(format!("{name}/{medium}"));
                    }
                }
            }
        }
    }
    let summary = if available.is_empty() {
        "none".to_string()
    } else {
        available.join(",")
    };
    diagnostics::info(
        "shelf",
        &format!("Browser drag format probe; probed={probed}; available={summary}"),
    );
}
unsafe fn extract_browser_image(object: *mut IDataObject) -> Option<String> {
    diagnose_browser_formats(object);
    let mut found_html = false;
    let mut found_url = false;
    let html_format = RegisterClipboardFormatW(wide("HTML Format").as_ptr()) as u16;
    if let Some(bytes) = drop_format_bytes(object, html_format) {
        found_html = true;
        diagnostics::info("shelf", "Browser drop offers HTML Format");
        let lower = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
        if lower.contains("blob:") {
            diagnostics::log(
                "WARN",
                "shelf",
                "Browser HTML references browser-local blob data; not accessible over HTTPS",
            );
        }
        if lower.contains("data:image/") {
            diagnostics::log(
                "WARN",
                "shelf",
                "Browser HTML contains an embedded image; data URLs are not supported",
            );
        }
        if let Some(url) = web_drop::image_source(&String::from_utf8_lossy(&bytes)) {
            return Some(url);
        }
    }
    for (name, unicode) in [
        ("UniformResourceLocatorW", true),
        ("UniformResourceLocator", false),
    ] {
        let format = RegisterClipboardFormatW(wide(name).as_ptr()) as u16;
        if let Some(bytes) = drop_format_bytes(object, format) {
            found_url = true;
            diagnostics::info(
                "shelf",
                if unicode {
                    "Browser drop offers Unicode URL format"
                } else {
                    "Browser drop offers ANSI URL format"
                },
            );
            let text = if unicode {
                let units: Vec<_> = bytes
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .take_while(|c| *c != 0)
                    .collect();
                String::from_utf16_lossy(&units)
            } else {
                String::from_utf8_lossy(bytes.split(|b| *b == 0).next().unwrap_or(&[])).into_owned()
            };
            if let Some(url) = web_drop::safe_url(&text) {
                return Some(url);
            }
        }
    }
    diagnostics::log("WARN","shelf",&format!("Unsupported browser drop; HTML={found_html}; URL={found_url}; no accepted image source"));
    None
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}
// Logical-pixel geometry shared by painting and hit testing.
// Collapsed: narrow while only the clock shows, widening to COL_W as playback brings in artwork and waveform.
// Playback chirp: artwork occupies 12..34 pt, the clock box is a fixed 96 pt centred, and the
// waveform starts at COL_W - 30 pt, so 232 pt still leaves ~44 pt of clearance on each side.
const CLOCK_W: f64 = 140.;
const COL_W: f64 = 232.;
const COL_H: f64 = 36.;
/// Notification pill: the collapsed notch grows to this size while a notification shows.
const NOTICE_W: f64 = 380.;
const NOTICE_H: f64 = 68.;
const NOTICE_ICON: f64 = 38.;
/// Minimal notch: what the closed notch shrinks to while it would cover another window's content.
const MINI_W: f64 = 120.;
const MINI_H: f64 = 6.;
const EXP_W: f64 = 640.;
const EXP_H: f64 = 196.;
// Each page has its own expanded width; the panel springs between them. The DIB leaves room for overshoot.
const NP_W: f64 = 460.;
const CAL_W: f64 = 440.;
const CAL_H: f64 = 260.;
/// Calendar agenda (left pane): field, time row and buttons while composing, then the list.
const AGENDA_X: f64 = 20.;
const AGENDA_W: f64 = 196.;
const AGENDA_FIELD_Y: f64 = 68.;
const AGENDA_FIELD_H: f64 = 30.;
const AGENDA_TIME_Y: f64 = 106.;
const AGENDA_BTN_Y: f64 = 138.;
const AGENDA_ROW_H: f64 = 28.;
/// Steps of the time picker, in minutes.
const AGENDA_STEP: u32 = 15;
const DIB_W: f64 = EXP_W + 96.;
const TODO_W: f64 = 440.;
const POMO_W: f64 = 440.;
const QUICK_W: f64 = 440.;
const QUICK_H: f64 = 250.;
const TAB_MUSIC: usize = 0;
const TAB_CAL: usize = 1;
const TAB_TODO: usize = 2;
const TAB_POMO: usize = 3;
const TAB_SHELF: usize = 4;
const TAB_QUICK: usize = 5;
const TAB_NOTIF: usize = 6;
const TAB_COUNT: usize = 7;
pub(crate) const HEADER_SETTINGS: i32 = 11;
const HEADER_HOVER_SLOTS: usize = TAB_COUNT + 2;
const HEADER_HOVER_CLEAR: usize = TAB_COUNT;
const HEADER_HOVER_GEAR: usize = TAB_COUNT + 1;
const HEADER_HOVER_PILL_ALPHA: f64 = 0.12;
const HEADER_HOVER_LIFT: f64 = 1.5;
fn header_hover_slot(hit: i32) -> Option<usize> {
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
fn is_right_aligned_header_hit(hit: i32) -> bool {
    hit == TAB_NOTIF as i32 || hit == 10 || hit == HEADER_SETTINGS
}
fn page_w(tab: usize) -> f64 {
    [NP_W, CAL_W, TODO_W, POMO_W, EXP_W, QUICK_W, NOTIF_W][tab.min(TAB_COUNT - 1)]
}
fn gear_rect(panel_w: f64) -> (f64, f64) {
    (panel_w - 24. - 34., 34.)
}
/// Notification Center page geometry: 3 cards visible at a time.
const NOTIF_W: f64 = 440.;
const NOTIF_H: f64 = 246.;
const NOTIF_ROWS: usize = 3;
const NOTIF_Y0: f64 = 46.;
const NOTIF_CARD_H: f64 = 58.;
const NOTIF_CARD_GAP: f64 = 6.;
/// Switch rows in layout order: four in "Notch", three in "General". Ids are `tray::item`s.
const SETTING_ROWS: [(&str, usize); 7] = [
    ("Open on hover", tray::item::OPEN_ON_HOVER),
    ("Shrink over content", tray::item::MINIMAL),
    ("Lyrics when closed", tray::item::COLLAPSED_LYRICS),
    ("Notifications", tray::item::NOTIFICATIONS),
    ("24-hour clock", tray::item::CLOCK_24H),
    ("Match Windows motion", tray::item::FOLLOW_ANIMATIONS),
    ("Start with Windows", tray::item::AUTOSTART),
];
const ROW_Y0: f64 = 82.;
const ROW_H: f64 = 26.;
const TODO_ROWS: usize = 4;
const HEADER_H: f64 = 40.;
const MEDIA_X: f64 = 24.;
const MEDIA_R: f64 = NP_W - 24.;
const ART_SIZE: f64 = 72.;
// Now Playing is laid out from the panel's bottom edge so it can grow for lyrics: scrubber at h-66, controls at h-26.
const TRANSPORT_X: [f64; 3] = [182., 230., 278.];
const NP_LYRICS_H: f64 = 300.;
const LYRIC_ART: f64 = 44.;
const LYRIC_TOP: f64 = 100.;
const LYRIC_BOTTOM_PAD: f64 = 84.;
const LYRIC_FOLLOW_W: f64 = 64.;
const LYRIC_FOLLOW_H: f64 = 24.;
const LYRIC_FOLLOW_PAD: f64 = 8.;
const LYRIC_SCROLL_STEP: f64 = 1.25;
const LYRIC_MANUAL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(6);
const DIB_H: f64 = NP_LYRICS_H + 60.;
// Collapsed lyric line: the notch widens to fit it, up to MAX_LYRIC_W.
const MAX_LYRIC_W: f64 = 620.;
const LYRICS_BTN_X: f64 = 40.;
const SPEAKER_X: f64 = 330.;
const VOL_X0: f64 = 346.;
const VOL_X1: f64 = 436.;
const CARD_W: f64 = 120.;
const CARD_H: f64 = 118.;
const CARD_GAP: f64 = 12.;
const CARD_Y: f64 = 50.;
const CLOSE_DX: f64 = 16.;
const CLOSE_DY: f64 = 14.;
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
#[derive(Clone, Debug)]
struct ShelfItem {
    path: String,
    name: String,
    ext: String,
    size_str: String,
    is_dir: bool,
    children: Vec<ShelfItem>,
}
impl ShelfItem {
    fn is_group(&self) -> bool {
        !self.children.is_empty()
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FileKind {
    Folder,
    Image,
    Audio,
    Code,
    Archive,
    Document,
    Generic,
}
#[derive(Clone)]
struct DismissingNotice {
    notice: notify::Notice,
    y: f64,
    progress: f64,
    velocity: f64,
}

#[derive(Clone, Copy)]
struct QuickDrag {
    idx: usize,
    sx: f64,
    sy: f64,
    start_scroll_y: f64,
    active: bool,
}
struct QuickCardMotion {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
}
const QUICK_Y0: f64 = 86.;
const QUICK_ROWS: usize = 3;
const QUICK_CARD_W: f64 = 190.;
const QUICK_CARD_H: f64 = 44.;
const QUICK_CARD_GAP_X: f64 = 12.;
const QUICK_CARD_GAP_Y: f64 = 8.;
const QUICK_ROW_STEP: f64 = QUICK_CARD_H + QUICK_CARD_GAP_Y;
const QUICK_CMD_LIMIT: usize = 512;
const QUICK_BROWSE_X: f64 = 36.;
const QUICK_BROWSE_W: f64 = 78.;
const QUICK_DRAG_SCROLL_TOP_Y: f64 = 106.;
const QUICK_DRAG_SCROLL_BOT_Y: f64 = 214.;
const QUICK_DRAG_SCROLL_CARD_TOP_Y: f64 = QUICK_Y0 - 2.;
const QUICK_DRAG_SCROLL_CARD_BOT_Y: f64 = QUICK_Y0 + 2. * QUICK_ROW_STEP + QUICK_CARD_H + 2.;
const QUICK_DRAG_SCROLL_DELAY: f64 = 0.11;
const QUICK_DRAG_SCROLL_SLOW: f64 = 0.19;
const QUICK_DRAG_SCROLL_FAST: f64 = 0.10;
const QUICK_DRAG_OVERSHOOT_X: f64 = 64.;
fn quick_max_scroll(count: usize) -> usize {
    count.div_ceil(2).saturating_sub(QUICK_ROWS)
}
fn quick_card_pos(slot: usize) -> (f64, f64) {
    let col = slot % 2;
    let row = slot / 2;
    (
        24. + col as f64 * (QUICK_CARD_W + QUICK_CARD_GAP_X),
        QUICK_Y0 + row as f64 * QUICK_ROW_STEP,
    )
}
fn quick_preview_slot(idx: usize, from: usize, to: Option<usize>) -> usize {
    match to {
        Some(to) if from < to && idx > from && idx <= to => idx - 1,
        Some(to) if from > to && idx >= to && idx < from => idx + 1,
        _ => idx,
    }
}
fn quick_drop_target(x: f64, y: f64, start_idx: usize, count: usize) -> Option<usize> {
    let visible = count.saturating_sub(start_idx).min(6);
    if visible == 0 {
        return None;
    }
    let rows = visible.div_ceil(2);
    let max_y = 86. + rows as f64 * QUICK_CARD_H + (rows - 1) as f64 * QUICK_CARD_GAP_Y + 8.;
    if !(16. ..QUICK_W - 16.).contains(&x) || !(78. ..max_y).contains(&y) {
        return None;
    }
    let mut best: Option<(usize, f64)> = None;
    for k in 0..visible {
        let idx = start_idx + k;
        let (cx, cy) = quick_card_pos(k);
        let dx = x - (cx + QUICK_CARD_W * 0.5);
        let dy = y - (cy + QUICK_CARD_H * 0.5);
        let d2 = dx * dx + dy * dy;
        if best.is_none_or(|(_, b)| d2 < b) {
            best = Some((idx, d2));
        }
    }
    best.map(|(i, _)| i)
}
/// Returns `Some((dir, repeat_interval_secs))` when a dragged Quick Access pointer
/// or its lifted card edge is in the top (`dir = -1`) or bottom (`dir = 1`) auto-scroll zone.
/// Vertical overshoot has no hard cutoff so pulling further below/above the notch keeps scrolling.
fn quick_drag_scroll_zone(
    x: f64,
    y: f64,
    raw_card_top: f64,
    raw_card_bot: f64,
) -> Option<(i8, f64)> {
    if !(-QUICK_DRAG_OVERSHOOT_X..=QUICK_W + QUICK_DRAG_OVERSHOOT_X).contains(&x) {
        return None;
    }
    let top_depth = (QUICK_DRAG_SCROLL_TOP_Y - y).max(QUICK_DRAG_SCROLL_CARD_TOP_Y - raw_card_top);
    if top_depth >= 0. {
        let t = (top_depth / 44.).clamp(0., 1.);
        let interval =
            QUICK_DRAG_SCROLL_SLOW + (QUICK_DRAG_SCROLL_FAST - QUICK_DRAG_SCROLL_SLOW) * t;
        return Some((-1, interval));
    }
    let bot_depth = (y - QUICK_DRAG_SCROLL_BOT_Y).max(raw_card_bot - QUICK_DRAG_SCROLL_CARD_BOT_Y);
    if bot_depth >= 0. {
        let t = (bot_depth / 44.).clamp(0., 1.);
        let interval =
            QUICK_DRAG_SCROLL_SLOW + (QUICK_DRAG_SCROLL_FAST - QUICK_DRAG_SCROLL_SLOW) * t;
        return Some((1, interval));
    }
    None
}
/// Drop target during an active Quick Access drag: matches `quick_drop_target` inside
/// the grid, and on scrollable lists (`quick_max_scroll > 0`) clamps vertical & slight
/// horizontal overshoot so releasing right after auto-scrolling lands on the previewed slot.
fn quick_drag_drop_target(x: f64, y: f64, start_idx: usize, count: usize) -> Option<usize> {
    if let Some(hit) = quick_drop_target(x, y, start_idx, count) {
        return Some(hit);
    }
    if quick_max_scroll(count) == 0
        || !(-QUICK_DRAG_OVERSHOOT_X..=QUICK_W + QUICK_DRAG_OVERSHOOT_X).contains(&x)
    {
        return None;
    }
    let visible = count.saturating_sub(start_idx).min(6);
    if visible == 0 {
        return None;
    }
    let rows = visible.div_ceil(2);
    let max_y = QUICK_Y0 + rows as f64 * QUICK_CARD_H + (rows - 1) as f64 * QUICK_CARD_GAP_Y + 8.;
    let cx = x.clamp(16., QUICK_W - 17.);
    if y < QUICK_Y0 {
        quick_drop_target(cx, QUICK_Y0, start_idx, count)
    } else if y >= max_y {
        quick_drop_target(cx, (max_y - 1.).max(QUICK_Y0), start_idx, count)
    } else {
        quick_drop_target(cx, y, start_idx, count)
    }
}
/// Edge fade factor for a Quick Access card at screen `cy`. Only the card currently
/// being actively dragged bypasses edge fading; settling cards returning to off-screen
/// rows fade out cleanly instead of painting over the search bar or header tabs.
fn quick_card_edge_fade(
    cy: f64,
    bottom_row_y: f64,
    bottom_clip_y: f64,
    actively_dragged: bool,
) -> f64 {
    if actively_dragged {
        1.0
    } else if cy < QUICK_Y0 {
        let t = ((cy - 74.) / (QUICK_Y0 - 74.)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    } else if cy > bottom_row_y {
        let t = ((bottom_clip_y - cy) / (bottom_clip_y - bottom_row_y)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    } else {
        1.0
    }
}

struct State {
    expanded: bool,
    progress: f64,
    velocity: f64,
    play_progress: f64,
    play_velocity: f64,
    reduced_motion: bool,
    scale: f64,
    fonts: [Handle; 8],
    ticks: u32,
    smoke: bool,
    verified: bool,
    smoke_shelf_verified: bool,
    smoke_drag_verified: bool,
    drop_target: *mut DropTarget,
    media: media::Media,
    receiver: std::sync::mpsc::Receiver<media::Media>,
    hover: i32,
    pressed: i32,
    clock: std::time::Instant,
    last_frame: std::time::Instant,
    dc: Handle,
    bitmap: Handle,
    original: Handle,
    pixels: *mut u32,
    stride: usize,
    text_buffer: std::cell::RefCell<Vec<u16>>,
    text_cache: std::cell::RefCell<TextCache>,
    icon_cache: std::cell::RefCell<IconCache>,
    renderer: Option<render::Renderer>,
    running: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pace: std::sync::Arc<std::sync::atomic::AtomicU8>,
    wake: std::sync::Arc<WakeEvent>,
    menu_active: bool,
    pub(crate) modal_dialog_open: bool,
    last_minute: u16,
    last_caret_phase: i64,
    shelf_items: Vec<ShelfItem>,
    active_tab: usize,
    tab_from: usize,
    tab_to: usize,
    tab_t: f64,
    tab_vel: f64,
    panel_w: f64,
    panel_vel: f64,
    wheel_acc: f64,
    todos: Vec<tasks::Todo>,
    todo_input: String,
    todo_editor: todo_input::Editor,
    input_editors: [todo_input::Editor; 4],
    todo_editing: bool,
    todo_scroll: usize,
    quick_items: Vec<tasks::QuickItem>,
    quick_input: String,
    quick_editing: bool,
    quick_scroll: usize,
    quick_scroll_pos: f64,
    quick_scroll_vel: f64,
    quick_drag: Option<QuickDrag>,
    quick_pointer: (f64, f64),
    quick_drag_hover: Option<usize>,
    quick_settling: Option<usize>,
    quick_drag_lift: f64,
    quick_drag_lift_v: f64,
    quick_drag_scroll_dir: i8,
    quick_drag_scroll_t: f64,
    quick_motion: Vec<QuickCardMotion>,
    quick_add_mode: bool,
    quick_add_t: f64,
    quick_add_tv: f64,
    quick_name_input: String,
    quick_cmd_input: String,
    quick_add_field: usize,
    calendar: tasks::CalendarState,
    cal_input: String,
    cal_editing: bool,
    cal_editing_id: Option<u64>,
    /// The composer's time in minutes after midnight; None is all day.
    cal_time: Option<u32>,
    /// End time of the event being edited, kept unless a new one is typed.
    cal_end: String,
    /// Composer unfold (0 closed, 1 open) and the day's list fade-in after a date change.
    compose_t: f64,
    compose_v: f64,
    agenda_t: f64,
    agenda_v: f64,
    /// The date whose list `agenda_t` animates in.
    agenda_key: (i32, u32, u32),
    cal_scroll: usize,
    pomo: tasks::Pomodoro,
    pomo_anim: PomoAnim,
    music_anim: MusicAnim,
    cal_anim: CalAnim,
    todo_anim: TodoAnim,
    shelf_anim: ShelfAnim,
    quick_anim: QuickAnim,
    notif_anim: NotifAnim,
    ui_animating: bool,
    timer_t: f64,
    timer_vel: f64,
    alert_until: Option<std::time::Instant>,
    last_pomo_sec: i64,
    lyrics_tx: Option<std::sync::mpsc::Sender<lyrics::Request>>,
    lyrics_rx: Option<std::sync::mpsc::Receiver<lyrics::Reply>>,
    lyrics_key: String,
    lyrics: lyrics::Status,
    lyrics_on: bool,
    lyrics_t: f64,
    lyrics_tv: f64,
    lyric_scroll: f64,
    lyric_vel: f64,
    lyric_view_scroll: f64,
    lyric_view_vel: f64,
    lyric_manual_until: Option<std::time::Instant>,
    lyric_manual_target: f64,
    lyric_follow_t: f64,
    lyric_follow_tv: f64,
    lyric_heights: std::cell::RefCell<Vec<f64>>,
    lyric_tops: std::cell::RefCell<Vec<f64>>,
    lyric_hits: std::cell::RefCell<Vec<(f64, f64, usize)>>,
    play_pos: f64,
    panel_h: f64,
    panel_hv: f64,
    volume: volume::Volume,
    vol_level: f32,
    vol_muted: bool,
    vol_drag: bool,
    vol_checked: Option<std::time::Instant>,
    vol_refreshed: Option<std::time::Instant>,
    clyric_t: f64,
    clyric_tv: f64,
    lyric_w: f64,
    lyric_wv: f64,
    lyric_w_target: f64,
    clyric_key: (i64, bool),
    last_sample: f64,
    dragging_out: bool,
    shelf_saved: String,
    shelf_dirty: bool,
    shelf_load_rx: Option<std::sync::mpsc::Receiver<(Vec<ShelfItem>, String)>>,
    tray: Option<tray::Tray>,
    shelf_scroll: f64,
    shelf_hover: i32,
    shelf_remove_hover: i32,
    tab_hover: i32,
    header_hover_last: i32,
    header_hover_clear_tab: usize,
    header_hover_panel_w: f64,
    header_hover_x: f64,
    header_hover_vx: f64,
    header_hover_w: f64,
    header_hover_vw: f64,
    header_hover_a: f64,
    header_hover_va: f64,
    header_item_t: [f64; HEADER_HOVER_SLOTS],
    header_item_v: [f64; HEADER_HOVER_SLOTS],
    header_hover_moving: bool,
    add_button_hover: bool,
    active_folder: Option<usize>,
    breadcrumb_hover: bool,
    drag_source: Option<usize>,
    drag_start_pos: (f64, f64),
    drag_current_pos: (f64, f64),
    is_dragging: bool,
    drag_target: Option<usize>,
    ole_drag_target: Option<usize>,
    notify_rx: Option<std::sync::mpsc::Receiver<notify::Notice>>,
    notify_history_rx: Option<std::sync::mpsc::Receiver<Vec<notify::Notice>>>,
    notify_stop: Option<notify::StopHandle>,
    notices: std::collections::VecDeque<notify::Notice>,
    notice: Option<notify::Notice>,
    notice_until: Option<std::time::Instant>,
    notice_t: f64,
    notice_v: f64,
    notice_hover: bool,
    notif_history: Vec<notify::Notice>,
    notif_scroll: usize,
    notif_scroll_pos: f64,
    notif_scroll_vel: f64,
    notif_unread: bool,
    notif_enter_t: f64,
    notif_enter_v: f64,
    notif_shift_y: f64,
    notif_shift_v: f64,
    notif_shift_idx: usize,
    dismissing_notifs: Vec<DismissingNotice>,
    notif_bell_bounce: f64,
    notif_bell_bounce_v: f64,
    notif_badge_t: f64,
    notif_badge_v: f64,
    settings: settings::Settings,
    pub(crate) main_hwnd: Hwnd,
    pub(crate) settings_win: settings_win::SettingsWindow,
    settings_win_moving: bool,
    updater: updater::Updater,
    web_drop_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    web_drop_status: String,
    shelf_alert: Option<String>,
    quick_icons: QuickIconCache,
    bg_custom_exists: bool,
    bg_custom_base: Option<(usize, usize, Vec<u32>)>,
    bg_custom_pixels: Option<(usize, usize, Vec<u32>)>,
    bg_custom_worker: Option<CustomBgWorker>,
    bg_custom_gen: u64,
    /// Frosted glass: the blurred, tinted capture (`BackdropFrame`) of what is behind the panel
    /// (opaque), captured via Windows Magnification API excluding Wisp's own window so frames never
    /// ghost or stall the UI thread.
    backdrop: std::sync::Arc<std::sync::Mutex<Option<BackdropFrame>>>,
    backdrop_busy: std::sync::Arc<std::sync::atomic::AtomicBool>,
    backdrop_ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    backdrop_worker: Option<BackdropWorker>,
    backdrop_has_frame: bool,
    backdrop_params_dirty: bool,
    backdrop_at: Option<std::time::Instant>,
    backdrop_active_until: Option<std::time::Instant>,
    bubble_r_t: f64,
    bubble_r_v: f64,
    bubble_r_kind: island::BubbleKind,
    bubble_r_hover: f64,
    bubble_r_hover_v: f64,
    bubble_l_t: f64,
    bubble_l_v: f64,
    bubble_l_kind: island::BubbleKind,
    bubble_l_hover: f64,
    bubble_l_hover_v: f64,
    bubble_hovered: i8,
    island_top_bridge_hold: bool,
    island_t: f64,
    island_v: f64,
    island_center_override: island::IslandCenterOverride,
    pomo_center_t: f64,
    pomo_center_v: f64,
    island_hover_suppress_until: Option<std::time::Instant>,
    autostart: bool,
    switch_t: [f64; 7],
    switch_v: [f64; 7],
    mini_t: f64,
    mini_v: f64,
    covered: bool,
    cover_pending: bool,
    cover_count: u8,
    cover_checked: std::time::Instant,
    cover_switched: std::time::Instant,
    cover_w: f64,
    cover_worker: Option<CoverWorker>,
    cover_in_flight: bool,
    cover_gen: u64,
    fullscreen_mode: FullscreenMode,
    fullscreen_checked: Option<std::time::Instant>,
    topmost_blocked_by: Hwnd,
}
impl State {
    unsafe fn new(hwnd: Hwnd, smoke: bool, drop_target: *mut DropTarget) -> Self {
        let scale = GetDpiForWindow(hwnd) as f64 / 96.;
        // SF Pro Display is Apple's and can't be shipped with Wisp, so it is used only when installed.
        // Otherwise Wisp uses Inter, which is bundled (SIL Open Font License) and loaded privately.
        let face_for = font_faces();
        let fonts = [
            (15, 500),
            (14, 400),
            (12, 400),
            (11, 500),
            (40, 400),
            (30, 500),
            (20, 500),
            (13, 500),
        ]
        .map(|(n, weight)| {
            let face = wide(face_for(weight));
            CreateFontW(
                -(n as f64 * scale) as i32,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                4,
                0,
                face.as_ptr(),
            )
        });
        let dc = CreateCompatibleDC(null_mut());
        let stride = (DIB_W * scale).ceil() as usize;
        let info = BitmapInfo {
            size: 40,
            width: stride as i32,
            height: -(DIB_H * scale).ceil() as i32,
            planes: 1,
            bits: 32,
            compression: 0,
            bytes: 0,
            x: 0,
            y: 0,
            used: 0,
            important: 0,
        };
        let mut pixels = null_mut();
        let bitmap = CreateDIBSection(dc, &info, 0, &mut pixels, null_mut(), 0);
        let original = SelectObject(dc, bitmap);
        let renderer = Some(render::Renderer::new(
            pixels.cast(),
            stride,
            -info.height,
            scale,
        ));
        let mut now = Time::default();
        GetLocalTime(&mut now);
        let initial_media_playing = false;
        let (lyrics_tx, lyrics_rx) = if smoke {
            (None, None)
        } else {
            let (tx, rx) = lyrics::start();
            (Some(tx), Some(rx))
        };
        let volume = volume::Volume::none();
        let (vol_level, vol_muted) = volume.get().unwrap_or((-1., false));
        let loaded_settings = if smoke {
            settings::Settings::default()
        } else {
            settings::Settings::load()
        };
        let bg_custom_exists =
            !smoke && tasks::data_path("background.png").is_some_and(|bg_path| bg_path.exists());
        let (notify_rx, notify_history_rx, notify_stop) = if smoke || !loaded_settings.notifications
        {
            (None, None, None)
        } else {
            let (rx, hist_rx, stop) = notify::start_with_history(30);
            (Some(rx), Some(hist_rx), Some(stop))
        };
        let receiver = if smoke {
            std::sync::mpsc::channel().1
        } else {
            media::start()
        };
        let wake = std::sync::Arc::new(WakeEvent::new());
        let shelf_load_rx = if smoke {
            None
        } else {
            let (tx, rx) = std::sync::mpsc::channel();
            let wake_shelf = wake.clone();
            std::thread::Builder::new()
                .name("wisp-shelf-load".into())
                .spawn(move || {
                    let items = load_shelf();
                    let saved = serialize_shelf(&items);
                    let referenced = collect_shelf_filenames(&items);
                    let _ = tx.send((items, saved));
                    wake_shelf.signal();
                    run_startup_cleanup(&referenced);
                })
                .ok();
            Some(rx)
        };
        let cover_worker = if smoke {
            None
        } else {
            Some(CoverWorker::start(wake.clone()))
        };
        let quick_icons = if smoke {
            QuickIconCache::disabled()
        } else {
            QuickIconCache::start(wake.clone())
        };
        let bg_custom_worker = if smoke {
            None
        } else {
            Some(CustomBgWorker::start(wake.clone()))
        };
        let backdrop: std::sync::Arc<std::sync::Mutex<Option<BackdropFrame>>> = Default::default();
        let backdrop_busy: std::sync::Arc<std::sync::atomic::AtomicBool> = Default::default();
        let backdrop_ready: std::sync::Arc<std::sync::atomic::AtomicBool> = Default::default();
        let backdrop_worker = if smoke {
            None
        } else {
            Some(BackdropWorker::start(
                backdrop.clone(),
                backdrop_busy.clone(),
                backdrop_ready.clone(),
                wake.clone(),
            ))
        };
        let mut bg_custom_gen = 0u64;
        if !smoke && bg_custom_exists && loaded_settings.bg_style == 4 {
            if let (Some(worker), Some(bg_path)) =
                (&bg_custom_worker, tasks::data_path("background.png"))
            {
                if let Some(path_str) = bg_path.to_str() {
                    bg_custom_gen = 1;
                    let h = (DIB_H * scale).ceil() as usize;
                    let _ = worker.tx.send(CustomBgJob {
                        path: path_str.to_string(),
                        copy_to: None,
                        target_w: stride,
                        target_h: h,
                        blur: loaded_settings.bg_blur,
                        pos: loaded_settings.bg_pos,
                        generation: bg_custom_gen,
                        set_style_image: false,
                    });
                }
            }
        }
        let quick_items = if smoke {
            tasks::default_quick_items()
        } else {
            tasks::load_quick_items()
        };
        if !smoke {
            let icon_px = (30. * scale).round().max(1.) as usize;
            for item in quick_items.iter().take(6) {
                quick_icons.prefetch(&item.command, icon_px);
            }
        }
        Self {
            expanded: false,
            progress: 0.,
            velocity: 0.,
            play_progress: if initial_media_playing { 1. } else { 0. },
            play_velocity: 0.,
            reduced_motion: reduced_motion(),
            scale,
            fonts,
            ticks: 0,
            smoke,
            verified: false,
            smoke_shelf_verified: false,
            smoke_drag_verified: false,
            drop_target,
            media: media::Media {
                title: "Not playing".into(),
                artist: "Play music on Spotify".into(),
                ..Default::default()
            },
            receiver,
            hover: -1,
            pressed: -1,
            clock: std::time::Instant::now(),
            last_frame: std::time::Instant::now(),
            dc,
            bitmap,
            original,
            pixels: pixels.cast(),
            stride,
            text_buffer: std::cell::RefCell::new(Vec::with_capacity(256)),
            text_cache: Default::default(),
            icon_cache: Default::default(),
            renderer,
            running: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            pace: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(PACE_MOTION)),
            wake,
            menu_active: false,
            modal_dialog_open: false,
            last_minute: now.minute,
            last_caret_phase: -1,
            shelf_items: Vec::new(),
            active_tab: 0,
            tab_from: TAB_MUSIC,
            tab_to: TAB_MUSIC,
            tab_t: 1.,
            tab_vel: 0.,
            panel_w: NP_W,
            panel_vel: 0.,
            wheel_acc: 0.,
            todos: if smoke {
                Vec::new()
            } else {
                tasks::load_todos()
            },
            todo_input: String::new(),
            todo_editor: Default::default(),
            input_editors: [100, 80, 80, QUICK_CMD_LIMIT].map(todo_input::Editor::with_limit),
            todo_editing: false,
            todo_scroll: 0,
            quick_items,
            quick_input: String::new(),
            quick_editing: false,
            quick_scroll: 0,
            quick_scroll_pos: 0.,
            quick_scroll_vel: 0.,
            quick_drag: None,
            quick_pointer: (0., 0.),
            quick_drag_hover: None,
            quick_settling: None,
            quick_drag_lift: 0.,
            quick_drag_lift_v: 0.,
            quick_drag_scroll_dir: 0,
            quick_drag_scroll_t: 0.,
            quick_motion: Vec::new(),
            quick_add_mode: false,
            quick_add_t: 0.,
            quick_add_tv: 0.,
            quick_name_input: String::new(),
            quick_cmd_input: String::new(),
            quick_add_field: 0,
            calendar: tasks::CalendarState::new(
                now.year as i32,
                now.month as u32,
                now.day as u32,
                if smoke {
                    Vec::new()
                } else {
                    tasks::load_schedules()
                },
            ),
            cal_input: String::new(),
            cal_editing: false,
            cal_editing_id: None,
            cal_time: Some(9 * 60),
            cal_end: String::new(),
            compose_t: 0.,
            compose_v: 0.,
            agenda_t: 1.,
            agenda_v: 0.,
            agenda_key: (0, 0, 0),
            cal_scroll: 0,
            pomo: tasks::Pomodoro::new(),
            pomo_anim: PomoAnim::default(),
            music_anim: MusicAnim::default(),
            cal_anim: CalAnim::new(now.year as i32, now.month as u32),
            todo_anim: TodoAnim::default(),
            shelf_anim: ShelfAnim::default(),
            quick_anim: QuickAnim::default(),
            notif_anim: NotifAnim::default(),
            ui_animating: false,
            timer_t: 0.,
            timer_vel: 0.,
            alert_until: None,
            last_pomo_sec: 0,
            lyrics_tx,
            lyrics_rx,
            lyrics_key: String::new(),
            lyrics: lyrics::Status::NotFound,
            lyrics_on: false,
            lyrics_t: 0.,
            lyrics_tv: 0.,
            lyric_scroll: -1.,
            lyric_vel: 0.,
            lyric_view_scroll: -1.,
            lyric_view_vel: 0.,
            lyric_manual_until: None,
            lyric_manual_target: 0.,
            lyric_follow_t: 0.,
            lyric_follow_tv: 0.,
            lyric_heights: std::cell::RefCell::new(Vec::new()),
            lyric_tops: std::cell::RefCell::new(Vec::new()),
            lyric_hits: std::cell::RefCell::new(Vec::new()),
            play_pos: 0.,
            panel_h: EXP_H,
            panel_hv: 0.,
            volume,
            vol_level,
            vol_muted,
            vol_drag: false,
            vol_checked: None,
            vol_refreshed: None,
            clyric_t: 0.,
            clyric_tv: 0.,
            lyric_w: COL_W,
            lyric_wv: 0.,
            lyric_w_target: COL_W,
            clyric_key: (-2, false),
            last_sample: -1.,
            dragging_out: false,
            shelf_saved: String::new(),
            shelf_dirty: false,
            shelf_load_rx,
            tray: if smoke {
                None
            } else {
                Some(tray::Tray::new(hwnd))
            },
            shelf_scroll: 0.,
            shelf_hover: -1,
            shelf_remove_hover: -1,
            tab_hover: -1,
            header_hover_last: -1,
            header_hover_clear_tab: usize::MAX,
            header_hover_panel_w: 0.,
            header_hover_x: 0.,
            header_hover_vx: 0.,
            header_hover_w: 0.,
            header_hover_vw: 0.,
            header_hover_a: 0.,
            header_hover_va: 0.,
            header_item_t: [0.; HEADER_HOVER_SLOTS],
            header_item_v: [0.; HEADER_HOVER_SLOTS],
            header_hover_moving: false,
            add_button_hover: false,
            active_folder: None,
            breadcrumb_hover: false,
            drag_source: None,
            drag_start_pos: (0., 0.),
            drag_current_pos: (0., 0.),
            is_dragging: false,
            drag_target: None,
            ole_drag_target: None,
            notify_rx,
            notify_history_rx,
            notify_stop,
            notices: std::collections::VecDeque::new(),
            notice: None,
            notice_until: None,
            notice_t: 0.,
            notice_v: 0.,
            notice_hover: false,
            notif_history: Vec::new(),
            notif_scroll: 0,
            notif_scroll_pos: 0.,
            notif_scroll_vel: 0.,
            notif_unread: false,
            notif_enter_t: 0.,
            notif_enter_v: 0.,
            notif_shift_y: 0.,
            notif_shift_v: 0.,
            notif_shift_idx: 0,
            dismissing_notifs: Vec::new(),
            notif_bell_bounce: 0.,
            notif_bell_bounce_v: 0.,
            notif_badge_t: 0.,
            notif_badge_v: 0.,
            autostart: !smoke && settings::starts_with_windows(),
            switch_t: [0.; 7],
            switch_v: [0.; 7],
            mini_t: 0.,
            mini_v: 0.,
            covered: false,
            cover_pending: false,
            cover_count: 0,
            cover_checked: std::time::Instant::now(),
            cover_switched: std::time::Instant::now(),
            cover_w: 0.,
            cover_worker,
            cover_in_flight: false,
            cover_gen: 0,
            fullscreen_mode: FullscreenMode::None,
            fullscreen_checked: None,
            topmost_blocked_by: null_mut(),
            settings: loaded_settings,
            main_hwnd: hwnd,
            settings_win: settings_win::SettingsWindow::new(),
            settings_win_moving: false,
            updater: updater::Updater::new(!smoke),
            web_drop_rx: None,
            web_drop_status: String::new(),
            shelf_alert: None,
            quick_icons,
            bg_custom_exists,
            bg_custom_base: None,
            bg_custom_pixels: None,
            bg_custom_worker,
            bg_custom_gen,
            backdrop,
            backdrop_busy,
            backdrop_ready,
            backdrop_worker,
            backdrop_has_frame: false,
            backdrop_params_dirty: false,
            backdrop_at: None,
            backdrop_active_until: None,
            bubble_r_t: 0.,
            bubble_r_v: 0.,
            bubble_r_kind: island::BubbleKind::None,
            bubble_r_hover: 0.,
            bubble_r_hover_v: 0.,
            bubble_l_t: 0.,
            bubble_l_v: 0.,
            bubble_l_kind: island::BubbleKind::None,
            bubble_l_hover: 0.,
            bubble_l_hover_v: 0.,
            bubble_hovered: 0,
            island_top_bridge_hold: false,
            island_t: if loaded_settings.notch_style == 1 {
                1.
            } else {
                0.
            },
            island_v: 0.,
            island_center_override: island::IslandCenterOverride::Auto,
            pomo_center_t: 0.,
            pomo_center_v: 0.,
            island_hover_suppress_until: None,
        }
    }
    fn px(&self, n: f64) -> i32 {
        (n * self.scale).round() as i32
    }
    fn is_island(&self) -> bool {
        self.settings.notch_style == 1
    }
    fn top_y_now(&self) -> f64 {
        island::top_y(self.island_t, self.mini_t, self.progress, self.notice_t)
    }
    fn center_timer_t(&self) -> f64 {
        self.timer_t + (self.pomo_center_t - self.timer_t) * self.island_t.clamp(0., 1.)
    }
    unsafe fn cursor_in_island_top_bridge(&self, pt: Point) -> bool {
        let w = self.px(self.panel_w_now().max(MINI_W));
        let left = (GetSystemMetrics(0) - w) / 2;
        let top_y_px = self.px(self.top_y_now().max(island::ISLAND_TOP_GAP));
        island::cursor_in_top_bridge(pt.x, pt.y, left, left + w, top_y_px, self.px(4.))
    }
    fn reveal(&self) -> f64 {
        let t = ((self.progress - 0.12) / 0.88).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
    fn offset(&self) -> (f64, f64) {
        (0., -18. * (1. - self.reveal()))
    }
    /// Whether page content takes input. Interaction starts once the panel is essentially in place
    /// (within ~1.5 pt and nearly opaque) rather than waiting out every spring's last fraction, which
    /// left quick grabs ignored for about half a second.
    fn usable(&self) -> bool {
        self.expanded
            && self.progress > 0.94
            && self.tab_to == self.active_tab
            && self.tab_t > 0.92
            && (self.panel_w - page_w(self.active_tab)).abs() < 1.5
            && (self.panel_h - self.page_h(self.active_tab)).abs() < 1.5
    }
    /// Expanded height of a page: Now Playing grows while lyrics are shown.
    fn page_h(&self, tab: usize) -> f64 {
        if tab == TAB_MUSIC && self.lyrics_on {
            NP_LYRICS_H
        } else if tab == TAB_NOTIF {
            NOTIF_H
        } else if tab == TAB_CAL {
            CAL_H
        } else if tab == TAB_QUICK {
            QUICK_H
        } else {
            EXP_H
        }
    }
    /// True when synced (or loading) lyrics are enabled and playing, giving Lyrics top center
    /// priority in Island mode over an active Pomodoro timer.
    fn island_lyrics_priority(&self) -> bool {
        self.settings.collapsed_lyrics
            && self.lyrics_on
            && self.media.playing
            && matches!(
                self.lyrics,
                lyrics::Status::Synced(_) | lyrics::Status::Loading
            )
    }
    /// The collapsed notch shows the sung line while lyrics are switched on and a synced line is current.
    /// In Island mode, Lyrics takes priority over Pomodoro unless the user swaps to Pomodoro via the side bubble.
    fn collapsed_lyrics_active(&self) -> bool {
        self.settings.collapsed_lyrics
            && self.lyrics_on
            && self.media.playing
            && !(self.is_island() && self.island_slots().center_pomo)
            && matches!(self.lyrics, lyrics::Status::Synced(_))
            && self.lyric_target() >= 0.
    }
    /// Symmetric inset around the collapsed lyric line, widened for the timer ring/label.
    fn collapsed_lyric_side(&self) -> f64 {
        island::collapsed_lyric_side(
            self.is_island(),
            self.has_side_bubble(),
            self.center_timer_t() > 0.5,
        )
    }
    /// Whether a side bubble is currently occupying space beside the collapsed center pill.
    fn has_side_bubble(&self) -> bool {
        self.island_slots()
            .bubble_kinds()
            .any(|k| k != island::BubbleKind::None)
    }
    fn panel_h_now(&self) -> f64 {
        let c = self.col_h_now();
        (c + (self.panel_h - c) * self.progress).min(DIB_H)
    }
    /// Collapsed height: the 36 pt strip, or the notification pill while one shows.
    fn col_h_now(&self) -> f64 {
        let mini = COL_H + (MINI_H - COL_H) * self.mini_t;
        mini + (NOTICE_H - mini) * self.notice_t.max(0.)
    }
    /// A notification is on screen (or arriving); hover and clicks go to it instead of expanding.
    fn notice_shown(&self) -> bool {
        self.notice_until.is_some() && !self.expanded
    }
    /// Opacity of the regular collapsed content, which makes way for a notification or minimal mode.
    fn collapsed_fade(&self) -> f64 {
        (1. - self.notice_t.clamp(0., 1.) * 2.5).clamp(0., 1.)
            * (1. - self.mini_t.clamp(0., 1.) * 2.5).clamp(0., 1.)
    }
    /// Collapses transient UI, drags, and typing state when entering fullscreen game mode.
    fn collapse_for_fullscreen(&mut self) {
        if self.quick_drag.take().is_some()
            || self.vol_drag
            || self.is_dragging
            || self.drag_source.is_some()
            || self.dragging_input().is_some()
        {
            unsafe {
                ReleaseCapture();
            }
        }
        self.expanded = false;
        self.notice_hover = false;
        self.hover = -1;
        self.pressed = -1;
        self.shelf_hover = -1;
        self.shelf_remove_hover = -1;
        self.tab_hover = -1;
        self.add_button_hover = false;
        self.breadcrumb_hover = false;
        self.drag_source = None;
        self.drag_target = None;
        self.is_dragging = false;
        self.ole_drag_target = None;
        self.vol_drag = false;
        self.quick_drag_hover = None;
        self.quick_settling = None;
        self.reset_quick_drag_scroll();
        self.todo_editing = false;
        self.cal_editing = false;
        self.quick_editing = false;
        self.quick_add_mode = false;
        self.alert_until = None;
        self.todo_editor.end_interaction();
        self.end_input_drag();
    }
    /// Transitions Wisp between normal desktop mode, Borderless click-through HUD mode,
    /// and Exclusive fullscreen hidden mode (`SW_HIDE`).
    unsafe fn apply_fullscreen_mode(&mut self, hwnd: Hwnd, next: FullscreenMode) {
        let prev = self.fullscreen_mode;
        if prev == next {
            return;
        }
        self.fullscreen_mode = next;
        self.topmost_blocked_by = null_mut();
        match next {
            FullscreenMode::Exclusive => {
                self.collapse_for_fullscreen();
                self.progress = 0.;
                self.velocity = 0.;
                self.notice = None;
                self.notice_until = None;
                self.notice_hover = false;
                self.notice_t = 0.;
                self.notice_v = 0.;
                self.notices.clear();
                self.covered = false;
                self.cover_pending = false;
                self.cover_count = 0;
                self.mini_t = 0.;
                self.mini_v = 0.;
                if let Some(r) = self.renderer.as_mut() {
                    r.set_icon(None);
                }
                if !hwnd.is_null() {
                    ShowWindow(hwnd, 0);
                }
            }
            FullscreenMode::Borderless => {
                self.collapse_for_fullscreen();
                self.covered = false;
                self.cover_pending = false;
                self.cover_count = 0;
                if !hwnd.is_null() {
                    set_click_through(hwnd, true);
                    self.layout(hwnd);
                    if prev == FullscreenMode::Exclusive {
                        ShowWindow(hwnd, 4);
                        ensure_topmost(hwnd);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            FullscreenMode::None => {
                if !hwnd.is_null() {
                    set_click_through(hwnd, false);
                    if prev == FullscreenMode::Exclusive {
                        self.layout(hwnd);
                        ShowWindow(hwnd, 4);
                    }
                    restore_topmost(hwnd, self.settings_win.hwnd());
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
        }
    }
    /// Self-heals topmost Z-order on normal desktop if Windows strips `WS_EX_TOPMOST` or
    /// stacks a visible non-topmost window above the notch (e.g. after DWM/shell/fullscreen
    /// transitions). Stops retrying if a higher OS band window cannot be crossed.
    unsafe fn maintain_topmost(&mut self, hwnd: Hwnd) {
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
            self.topmost_blocked_by = null_mut();
            return;
        }
        let lost_flag = (GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TOPMOST) == 0;
        let blocker = topmost_blocker(hwnd, self.settings_win.hwnd());
        if !lost_flag && blocker.is_null() {
            self.topmost_blocked_by = null_mut();
            return;
        }
        if !lost_flag && blocker == self.topmost_blocked_by {
            return;
        }
        restore_topmost(hwnd, self.settings_win.hwnd());
        self.topmost_blocked_by = topmost_blocker(hwnd, self.settings_win.hwnd());
    }
    /// Polls primary-monitor fullscreen state every 250 ms so Exclusive fullscreen games hide Wisp
    /// completely and Windowed/Borderless fullscreen games keep Wisp visible as a click-through HUD.
    unsafe fn update_fullscreen(&mut self, hwnd: Hwnd, now: std::time::Instant) {
        if self.smoke || self.modal_dialog_open || self.menu_active {
            return;
        }
        let due = self.fullscreen_checked.map_or(true, |t| {
            now.duration_since(t) >= std::time::Duration::from_millis(250)
        });
        if !due {
            return;
        }
        self.fullscreen_checked = Some(now);
        let next = detect_fullscreen_mode(hwnd, self.settings_win.hwnd());
        self.apply_fullscreen_mode(hwnd, next);
        if self.fullscreen_mode == FullscreenMode::None {
            self.maintain_topmost(hwnd);
        }
    }
    /// Checks a few times a second on a persistent worker thread whether the closed notch would
    /// cover another window (say, a maximized browser's tabs). A change must be seen twice in a
    /// row, so windows passing by don't make it flicker.
    unsafe fn update_cover(&mut self, hwnd: Hwnd, now: std::time::Instant) {
        if self.smoke
            || !self.settings.minimal_when_covering
            || self.fullscreen_mode != FullscreenMode::None
        {
            self.covered = false;
            self.cover_in_flight = false;
            self.cover_gen = self.cover_gen.wrapping_add(1);
            if let Some(w) = &self.cover_worker {
                while w.rx.try_recv().is_ok() {}
            }
            return;
        }
        // Apply any completed background observation first (discarding stale generations).
        let mut completed = None;
        if let Some(w) = &self.cover_worker {
            while let Ok(res) = w.rx.try_recv() {
                if res.generation == self.cover_gen {
                    self.cover_in_flight = false;
                    completed = Some(res.covers);
                }
            }
        }
        if let Some(covers) = completed {
            if !self.expanded && self.notice.is_none() {
                let since = now.duration_since(self.cover_switched).as_secs_f64();
                let next = cover_step(
                    self.covered,
                    &mut self.cover_pending,
                    &mut self.cover_count,
                    since,
                    covers,
                );
                if next != self.covered {
                    self.covered = next;
                    self.cover_switched = now;
                    if next {
                        self.cover_w = self.col_base_w();
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
        }
        if self.expanded || self.notice.is_some() {
            return;
        }
        if self.cover_in_flight
            || now.duration_since(self.cover_checked) < std::time::Duration::from_millis(250)
        {
            return;
        }
        let Some(worker) = &self.cover_worker else {
            return;
        };
        self.cover_checked = now;
        // While shrunk, check the widest the notch has been since (lyric lines change its width), so a
        // shorter line can't make the notch pop back out.
        if self.covered {
            self.cover_w = self.cover_w.max(self.col_base_w());
        }
        let w = self.px(if self.covered {
            self.cover_w
        } else {
            self.col_base_w()
        });
        let screen = GetSystemMetrics(0);
        let top_off = if self.is_island() {
            self.px(island::ISLAND_TOP_GAP)
        } else {
            0
        };
        let footprint = Rect {
            left: (screen - w) / 2,
            top: top_off,
            right: (screen + w) / 2,
            bottom: top_off + self.px(COL_H),
        };
        // A window behind the notch only counts if something is actually drawn there: an empty title bar
        // or tab strip is one flat color, while tabs, text or icons reaching the notch are not. While the
        // notch is normal only thin strips just beside it are visible; once it is a sliver, the area under
        // it shows too, so it grows back only when that whole area is clear again.
        let (gap, strip, bottom) = (self.px(2.), self.px(14.), footprint.bottom);
        let mut areas = Vec::with_capacity(5);
        areas.push(Rect {
            left: footprint.left - gap - strip,
            top: top_off,
            right: footprint.left - gap,
            bottom,
        });
        areas.push(Rect {
            left: footprint.right + gap,
            top: top_off,
            right: footprint.right + gap + strip,
            bottom,
        });
        if self.covered && self.mini_t > 0.99 {
            let mini = self.px(MINI_W) / 2 + self.px(8.);
            let sliver_bottom = if self.is_island() {
                self.px(island::ISLAND_MINI_TOP_GAP + MINI_H)
            } else {
                self.px(MINI_H)
            };
            areas.push(Rect {
                left: footprint.left,
                top: top_off,
                right: screen / 2 - mini,
                bottom,
            });
            areas.push(Rect {
                left: screen / 2 + mini,
                top: top_off,
                right: footprint.right,
                bottom,
            });
            areas.push(Rect {
                left: screen / 2 - mini,
                top: (sliver_bottom + gap).max(top_off),
                right: screen / 2 + mini,
                bottom,
            });
        }
        self.cover_gen = self.cover_gen.wrapping_add(1);
        let job = CoverJob {
            own: hwnd as usize,
            footprint,
            areas,
            generation: self.cover_gen,
        };
        if worker.tx.send(job).is_ok() {
            self.cover_in_flight = true;
        }
    }
    /// Index of the lyric line being sung (or evenly estimated from `play_pos / duration` for plain lyrics), -1 before the first synced line.
    fn lyric_target(&self) -> f64 {
        match &self.lyrics {
            lyrics::Status::Synced(lines) => {
                let at = self.play_pos + 0.25;
                lines.partition_point(|l| l.time <= at) as f64 - 1.
            }
            lyrics::Status::Plain(lines) => {
                if lines.len() <= 1 || self.media.duration <= 0 {
                    0.
                } else {
                    (self.play_pos / self.media.duration as f64).clamp(0., 1.)
                        * (lines.len() - 1) as f64
                }
            }
            _ => -1.,
        }
    }
    /// Floating "Follow" pill bounds centered at the bottom of the lyrics viewport.
    fn lyric_follow_rect(&self) -> (f64, f64, f64, f64) {
        let bottom = self.panel_h - LYRIC_BOTTOM_PAD;
        let x = (NP_W - LYRIC_FOLLOW_W) * 0.5;
        let y = (bottom - LYRIC_FOLLOW_H - LYRIC_FOLLOW_PAD).max(LYRIC_TOP);
        (x, y, LYRIC_FOLLOW_W, LYRIC_FOLLOW_H)
    }
    /// Returns the expanded lyrics viewport smoothly to live-following the active sung line.
    fn reset_lyric_manual(&mut self) {
        self.lyric_manual_until = None;
    }
    /// Snaps both collapsed and expanded lyric scroll positions (e.g. on track change or clear).
    fn snap_lyric_scroll(&mut self, pos: f64) {
        self.lyric_scroll = pos;
        self.lyric_vel = 0.;
        self.lyric_view_scroll = pos;
        self.lyric_view_vel = 0.;
        self.lyric_manual_until = None;
        self.lyric_manual_target = pos.max(0.);
    }
    /// Scrolls the expanded lyrics viewport manually and arms/refreshes the 6 s auto-follow timer.
    fn scroll_lyrics_by(&mut self, wheel_delta: f64, now: std::time::Instant) -> bool {
        let n = match &self.lyrics {
            lyrics::Status::Synced(lines) if lines.len() > 1 => lines.len(),
            lyrics::Status::Plain(lines) if lines.len() > 1 => lines.len(),
            _ => return false,
        };
        if !wheel_delta.is_finite() || wheel_delta == 0. {
            return false;
        }
        let max_idx = (n - 1) as f64;
        let base = if self.lyric_manual_until.is_some() {
            self.lyric_manual_target
        } else {
            self.lyric_view_scroll.max(0.)
        };
        let step = -(wheel_delta / 120.) * LYRIC_SCROLL_STEP;
        self.lyric_manual_target = (base + step).clamp(0., max_idx);
        self.lyric_manual_until = Some(now + LYRIC_MANUAL_TIMEOUT);
        true
    }
    /// Asks LRCLIB again for the current track, skipping the disk cache.
    fn retry_lyrics(&mut self) {
        self.lyrics_key.clear();
        self.fetch_lyrics(true);
    }
    /// Asks LRCLIB for the current track's lyrics once per track.
    fn request_lyrics(&mut self) {
        self.fetch_lyrics(false);
    }
    fn fetch_lyrics(&mut self, fresh: bool) {
        let playing_something = !(self.media.title == media::IDLE_TITLE
            && self.media.artist == media::IDLE_ARTIST)
            && !self.media.title.is_empty();
        if playing_something && !self.media.lyrics_allowed {
            if !self.lyrics_key.is_empty() || !matches!(self.lyrics, lyrics::Status::Unsupported) {
                self.lyrics_key.clear();
                self.snap_lyric_scroll(-1.);
                self.lyric_heights.borrow_mut().clear();
                self.lyric_tops.borrow_mut().clear();
                self.lyric_hits.borrow_mut().clear();
                self.lyrics = lyrics::Status::Unsupported;
            }
            return;
        }
        if !playing_something {
            if !self.lyrics_key.is_empty() || !matches!(self.lyrics, lyrics::Status::NotFound) {
                self.lyrics_key.clear();
                self.snap_lyric_scroll(-1.);
                self.lyric_heights.borrow_mut().clear();
                self.lyric_tops.borrow_mut().clear();
                self.lyric_hits.borrow_mut().clear();
                self.lyrics = lyrics::Status::NotFound;
            }
            return;
        }
        let key = format!("{}\0{}", self.media.title, self.media.artist);
        if key == self.lyrics_key {
            return;
        }
        self.lyrics_key = key;
        self.snap_lyric_scroll(-1.);
        self.lyric_heights.borrow_mut().clear();
        self.lyric_tops.borrow_mut().clear();
        self.lyric_hits.borrow_mut().clear();
        self.lyrics = lyrics::Status::NotFound;
        if let Some(tx) = &self.lyrics_tx {
            let request = lyrics::Request {
                key: self.lyrics_key.clone(),
                title: self.media.title.clone(),
                artist: self.media.artist.clone(),
                album: self.media.album.clone(),
                duration: self.media.duration,
                fresh,
            };
            if tx.send(request).is_ok() {
                self.lyrics = lyrics::Status::Loading;
            }
        }
    }
    /// The lyrics column shows a "no lyrics" or "couldn't reach" message that can be retried.
    fn lyrics_retryable(&self) -> bool {
        !self.lyrics_key.is_empty()
            && matches!(
                self.lyrics,
                lyrics::Status::NotFound | lyrics::Status::Failed
            )
    }
    /// Now Playing targets: 0..=2 transport, 4 retry lyrics, 5 lyrics, 6 mute, 7 volume slider, 8 scrubber, 9 follow lyrics, 9000+i lyric line.
    fn music_hit(&self, x: f64, y: f64) -> i32 {
        let cy = self.panel_h - 26.;
        for (i, &cx) in TRANSPORT_X.iter().enumerate() {
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= 20. * 20. {
                return i as i32;
            }
        }
        let (dx, dy) = (x - LYRICS_BTN_X, y - cy);
        if dx * dx + dy * dy <= 17. * 17. {
            return 5;
        }
        if self.vol_level >= 0. {
            if (x - SPEAKER_X).abs() <= 13. && (y - cy).abs() <= 13. {
                return 6;
            }
            if (VOL_X0 - 6. ..VOL_X1 + 6.).contains(&x) && (y - cy).abs() <= 11. {
                return 7;
            }
        }
        if (self.panel_h - 76. ..self.panel_h - 54.).contains(&y) && (MEDIA_X..MEDIA_R).contains(&x)
        {
            return 8;
        }
        if self.lyrics_t == 1.
            && self.lyrics_retryable()
            && (MEDIA_X..MEDIA_R).contains(&x)
            && (LYRIC_TOP..self.panel_h - LYRIC_BOTTOM_PAD).contains(&y)
        {
            return 4;
        }
        if self.lyrics_t == 1. && self.lyric_follow_t > 0.2 {
            let (fx, fy, fw, fh) = self.lyric_follow_rect();
            if (fx..fx + fw).contains(&x) && (fy..fy + fh).contains(&y) {
                return 9;
            }
        }
        if self.lyrics_t == 1. && (MEDIA_X - 4. ..MEDIA_R).contains(&x) {
            for &(y0, y1, i) in self.lyric_hits.borrow().iter() {
                if (y0..y1).contains(&y) {
                    return 9000 + i as i32;
                }
            }
        }
        -1
    }
    fn set_volume_x(&mut self, x: f64) {
        if self.vol_level < 0. {
            return;
        }
        let level = ((x - VOL_X0) / (VOL_X1 - VOL_X0)).clamp(0., 1.) as f32;
        self.volume.set_level(level);
        self.vol_level = level;
        if level > 0. {
            self.vol_muted = false;
        }
    }
    fn music_click(&mut self, x: f64, hit: i32) {
        match hit {
            0 => media::prev(),
            1 => media::play_pause(),
            2 => media::next(),
            4 => self.retry_lyrics(),
            5 => {
                self.lyrics_on = !self.lyrics_on;
                self.island_center_override = island::IslandCenterOverride::Auto;
                if !self.lyrics_on {
                    self.reset_lyric_manual();
                }
                // Turning lyrics on after a failed lookup asks LRCLIB again.
                if self.lyrics_on && matches!(self.lyrics, lyrics::Status::Failed) {
                    self.retry_lyrics();
                }
            }
            6 => {
                if self.vol_level >= 0. {
                    self.vol_muted = !self.vol_muted;
                    self.volume.set_muted(self.vol_muted);
                }
            }
            8 if self.media.duration > 0 => {
                let t = ((x - MEDIA_X) / (MEDIA_R - MEDIA_X)).clamp(0., 1.)
                    * self.media.duration as f64;
                media::seek(t as i64);
                self.play_pos = t.floor();
                self.reset_lyric_manual();
            }
            9 => self.reset_lyric_manual(),
            9000..=99999 => {
                if let lyrics::Status::Synced(lines) = &self.lyrics {
                    if let Some(line) = lines.get((hit - 9000) as usize) {
                        let t = line.time.ceil();
                        media::seek(t as i64);
                        self.play_pos = t;
                        self.reset_lyric_manual();
                    }
                }
            }
            _ => {}
        }
    }
    fn island_slots(&self) -> island::IslandSlots {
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
    fn island_geometry(&self) -> island::IslandGeometry {
        island::compute_island_geometry(
            self.is_island() || self.island_t > 0.001,
            self.main_pill_w_now(),
            self.panel_h_now(),
            self.bubble_l_t,
            self.bubble_r_t,
            self.progress,
            DIB_W,
        )
    }
    /// Current window width in logical pixels.
    /// The closed notch's normal width (clock, music, timer, lyric line), before minimal mode or a notification.
    fn col_base_w(&self) -> f64 {
        let notch_w = CLOCK_W
            + (COL_W - CLOCK_W) * self.play_progress.max(self.timer_t)
            + (self.lyric_w - COL_W).max(0.) * self.clyric_t;
        let ib = self.island_t.clamp(0., 1.);
        if ib <= 0.001 {
            return notch_w;
        }
        let music_w = CLOCK_W
            + (COL_W - CLOCK_W) * self.play_progress
            + (self.lyric_w - COL_W).max(0.) * self.clyric_t;
        let island_w = music_w + (island::ISLAND_POMO_W - music_w) * self.pomo_center_t;
        notch_w + (island_w - notch_w) * ib
    }
    fn col_w_now(&self) -> f64 {
        let base = self.col_base_w();
        let mini = base + (MINI_W - base) * self.mini_t;
        mini + (NOTICE_W - mini) * self.notice_t.max(0.)
    }
    fn main_pill_w_now(&self) -> f64 {
        let c = self.col_w_now();
        (c + (self.panel_w - c) * self.progress).min(DIB_W)
    }
    fn panel_w_now(&self) -> f64 {
        self.island_geometry().total_w
    }
    /// Opacity and horizontal slide for a page during a page switch. The outgoing page fades out
    /// early while the incoming one fades in late, so the two never read as a double exposure.
    fn page_mix(&self, page: usize) -> (f64, f64) {
        let ss = |a: f64, b: f64, x: f64| {
            let k = ((x - a) / (b - a)).clamp(0., 1.);
            k * k * (3. - 2. * k)
        };
        let dir = if self.tab_to >= self.tab_from {
            1.
        } else {
            -1.
        };
        let t = self.tab_t;
        if page == self.tab_to {
            (ss(0.3, 1., t), dir * 28. * (1. - t))
        } else if page == self.tab_from {
            (1. - ss(0., 0.35, t), -dir * 28. * t)
        } else {
            (0., 0.)
        }
    }
    fn shelf_tab_w(&self) -> f64 {
        let n = self.total_items();
        if n == 0 {
            34.
        } else if n >= 10 {
            58.
        } else {
            52.
        }
    }
    /// Header tab positions: the pages and Quick Access from the left, Notification Center at the right edge next to the Gear action button.
    fn tab_x(&self, tab: usize) -> (f64, f64) {
        if tab < TAB_SHELF {
            (24. + 35. * tab as f64, 34.)
        } else if tab == TAB_SHELF {
            (164., self.shelf_tab_w())
        } else if tab == TAB_QUICK {
            (164. + self.shelf_tab_w() + 3., 34.)
        } else {
            (gear_rect(self.panel_w_now()).0 - 38., 34.)
        }
    }
    /// Right edge of the header tabs.
    fn tabs_end(&self) -> f64 {
        self.tab_x(TAB_QUICK).0 + 34.
    }
    /// Where the shelf's folder breadcrumb starts: after the tabs.
    fn breadcrumb_x(&self) -> f64 {
        self.tabs_end() + 10.
    }
    fn has_clear(&self, tab: usize) -> bool {
        match tab {
            TAB_SHELF => self.total_items() > 0,
            TAB_TODO => self.todos.iter().any(|t| t.done),
            TAB_NOTIF => !self.notif_history.is_empty(),
            _ => false,
        }
    }
    fn header_target_rect(&self, hit: i32) -> Option<(f64, f64)> {
        if (0..TAB_COUNT as i32).contains(&hit) {
            Some(self.tab_x(hit as usize))
        } else if hit == 10 && self.has_clear(self.active_tab) {
            Some(clear_rect(self.panel_w_now(), self.active_tab))
        } else if hit == HEADER_SETTINGS {
            Some(gear_rect(self.panel_w_now()))
        } else {
            None
        }
    }
    fn advance_header_hover(&mut self, dt: f64) -> bool {
        let cur_w = self.panel_w_now();
        if !self.expanded && self.progress < 0.01 {
            let had = self.header_hover_a != 0.
                || self.header_hover_va != 0.
                || self.header_item_t.iter().any(|&t| t != 0.)
                || self.header_item_v.iter().any(|&v| v != 0.);
            self.header_hover_last = -1;
            self.header_hover_clear_tab = usize::MAX;
            self.header_hover_panel_w = cur_w;
            self.header_hover_a = 0.;
            self.header_hover_va = 0.;
            self.header_hover_vx = 0.;
            self.header_hover_vw = 0.;
            self.header_item_t = [0.; HEADER_HOVER_SLOTS];
            self.header_item_v = [0.; HEADER_HOVER_SLOTS];
            self.header_hover_moving = false;
            return had;
        }
        let active_hit = if self.header_target_rect(self.tab_hover).is_some() {
            self.tab_hover
        } else {
            -1
        };
        let anchor = if active_hit >= 0 {
            active_hit
        } else {
            self.header_hover_last
        };
        if self.header_hover_a > 0.001
            && self.header_hover_panel_w > 0.
            && is_right_aligned_header_hit(anchor)
        {
            self.header_hover_x += cur_w - self.header_hover_panel_w;
        }
        self.header_hover_panel_w = cur_w;
        let mut moving = false;
        let alpha_target = if active_hit >= 0 {
            let (tx, tw) = self.header_target_rect(active_hit).unwrap();
            let fresh = self.header_hover_a < 0.02 || self.header_hover_w <= 0.;
            if self.reduced_motion || fresh {
                moving |= self.header_hover_x != tx
                    || self.header_hover_w != tw
                    || self.header_hover_vx != 0.
                    || self.header_hover_vw != 0.;
                self.header_hover_x = tx;
                self.header_hover_vx = 0.;
                self.header_hover_w = tw;
                self.header_hover_vw = 0.;
            } else {
                moving |= spring(
                    &mut self.header_hover_x,
                    &mut self.header_hover_vx,
                    tx,
                    28.,
                    0.86,
                    dt,
                );
                moving |= spring(
                    &mut self.header_hover_w,
                    &mut self.header_hover_vw,
                    tw,
                    28.,
                    0.86,
                    dt,
                );
            }
            self.header_hover_last = active_hit;
            if active_hit == 10 {
                self.header_hover_clear_tab = self.active_tab;
            }
            1.
        } else {
            if self.header_hover_a > 0.001 {
                if let Some((tx, tw)) = self.header_target_rect(self.header_hover_last) {
                    if self.reduced_motion {
                        self.header_hover_x = tx;
                        self.header_hover_vx = 0.;
                        self.header_hover_w = tw;
                        self.header_hover_vw = 0.;
                    } else {
                        moving |= spring(
                            &mut self.header_hover_x,
                            &mut self.header_hover_vx,
                            tx,
                            28.,
                            0.86,
                            dt,
                        );
                        moving |= spring(
                            &mut self.header_hover_w,
                            &mut self.header_hover_vw,
                            tw,
                            28.,
                            0.86,
                            dt,
                        );
                    }
                }
            }
            0.
        };
        if self.reduced_motion {
            moving |= self.header_hover_a != alpha_target || self.header_hover_va != 0.;
            self.header_hover_a = alpha_target;
            self.header_hover_va = 0.;
        } else {
            moving |= spring(
                &mut self.header_hover_a,
                &mut self.header_hover_va,
                alpha_target,
                24.,
                1.,
                dt,
            );
        }
        if active_hit < 0 && self.header_hover_a <= 0.001 && self.header_hover_va == 0. {
            self.header_hover_last = -1;
            self.header_hover_vx = 0.;
            self.header_hover_vw = 0.;
        }
        let active_slot = header_hover_slot(active_hit);
        for k in 0..HEADER_HOVER_SLOTS {
            let target = if active_slot == Some(k) { 1. } else { 0. };
            if self.reduced_motion {
                moving |= self.header_item_t[k] != target || self.header_item_v[k] != 0.;
                self.header_item_t[k] = target;
                self.header_item_v[k] = 0.;
            } else {
                moving |= spring(
                    &mut self.header_item_t[k],
                    &mut self.header_item_v[k],
                    target,
                    26.,
                    0.82,
                    dt,
                );
            }
        }
        if active_hit != 10
            && self.header_item_t[HEADER_HOVER_CLEAR] <= 0.001
            && self.header_item_v[HEADER_HOVER_CLEAR] == 0.
        {
            self.header_hover_clear_tab = usize::MAX;
        }
        self.header_hover_moving = moving;
        moving
    }
    /// Header targets: 0..TAB_COUNT page tabs, 10 Clear, 11 Settings popup toggle, 12 folder breadcrumb, -1 none.
    fn header_hit(&self, x: f64, y: f64) -> i32 {
        if !(8. ..36.).contains(&y) {
            return -1;
        }
        if self.active_tab == TAB_SHELF && self.active_folder.is_some() {
            let bx = self.breadcrumb_x();
            if (bx..bx + 84.).contains(&x) {
                return 12;
            }
        }
        for tab in 0..TAB_COUNT {
            let (tx, tw) = self.tab_x(tab);
            if (tx..tx + tw).contains(&x) {
                return tab as i32;
            }
        }
        let (gx, gw) = gear_rect(self.panel_w_now());
        if (gx..gx + gw).contains(&x) {
            return HEADER_SETTINGS;
        }
        if self.has_clear(self.active_tab) {
            let (cx, cw) = clear_rect(self.panel_w_now(), self.active_tab);
            if (cx..cx + cw).contains(&x) {
                return 10;
            }
        }
        -1
    }
    /// To-do targets: 1000 input field, 2000+i row, 3000+i row delete, -1 none.
    fn todo_hit(&self, x: f64, y: f64) -> i32 {
        if !(24. ..TODO_W - 24.).contains(&x) {
            return -1;
        }
        if (44. ..74.).contains(&y) {
            return 1000;
        }
        if y < ROW_Y0 {
            return -1;
        }
        let k = ((y - ROW_Y0) / ROW_H).floor() as usize;
        let i = self.todo_scroll + k;
        if k >= TODO_ROWS || i >= self.todos.len() {
            return -1;
        }
        if (388. ..412.).contains(&x) {
            3000 + i as i32
        } else {
            2000 + i as i32
        }
    }
    fn save_todos(&self) {
        if !self.smoke {
            tasks::save_todos(&self.todos);
        }
    }
    fn clamp_todo_scroll(&mut self) {
        self.todo_scroll = self
            .todo_scroll
            .min(self.todos.len().saturating_sub(TODO_ROWS));
    }
    fn push_input(&mut self, ch: char) {
        self.todo_editor
            .replace(&mut self.todo_input, ch.encode_utf8(&mut [0; 4]));
    }
    fn commit_todo(&mut self) {
        let text = self.todo_input.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.todos.push(tasks::Todo { text, done: false });
        self.todo_input.clear();
        self.todo_editor = Default::default();
        self.todo_scroll = self.todos.len().saturating_sub(TODO_ROWS);
        self.save_todos();
    }
    fn active_input(&self) -> Option<usize> {
        match self.active_tab {
            TAB_TODO if self.todo_editing => Some(0),
            TAB_CAL if self.cal_editing => Some(1),
            TAB_QUICK if self.quick_editing => Some(2),
            TAB_QUICK if self.quick_add_mode => Some(3 + self.quick_add_field),
            _ => None,
        }
    }
    fn input_mut(&mut self, id: usize) -> (&mut String, &mut todo_input::Editor) {
        match id {
            0 => (&mut self.todo_input, &mut self.todo_editor),
            1 => (&mut self.cal_input, &mut self.input_editors[0]),
            2 => (&mut self.quick_input, &mut self.input_editors[1]),
            3 => (&mut self.quick_name_input, &mut self.input_editors[2]),
            4 => (&mut self.quick_cmd_input, &mut self.input_editors[3]),
            _ => unreachable!(),
        }
    }
    fn input_geometry(id: usize) -> (usize, f64, f64) {
        match id {
            0 => (1, 52., TODO_W - 88.),
            1 => (1, AGENDA_X + 28., AGENDA_W - 36.),
            2 => (1, 54., QUICK_W - 174.),
            _ => (2, 46., QUICK_W - 92.),
        }
    }
    unsafe fn input_pointer(&mut self, id: usize, x: f64, extend: bool) {
        let (font, left, width) = Self::input_geometry(id);
        let (text, editor) = self.input_mut(id);
        let (text, caret) = (text.clone(), editor.caret);
        let caret_x = text_width(self.dc, self, font, &text[..caret]);
        let total = text_width(self.dc, self, font, &text);
        let scroll = self.input_mut(id).1.viewport(caret_x, total, width - 3.);
        let pos = todo_input::Editor::hit(&text, x - left + scroll, |prefix| {
            text_width(self.dc, self, font, prefix)
        });
        let (text, editor) = self.input_mut(id);
        editor.move_to(text, pos, extend);
    }
    fn end_input_drag(&mut self) {
        self.todo_editor.end_interaction();
        for editor in &mut self.input_editors {
            editor.end_interaction();
        }
    }
    fn dragging_input(&self) -> Option<usize> {
        if self.todo_editor.dragging {
            Some(0)
        } else {
            self.input_editors
                .iter()
                .position(|e| e.dragging)
                .map(|i| i + 1)
        }
    }
    unsafe fn todo_click(&mut self, hwnd: Hwnd, hit: i32) {
        self.todo_editor.end_interaction();
        match hit {
            1000 => {
                self.todo_editing = true;
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            2000..=2999 => {
                let i = (hit - 2000) as usize;
                if let Some(t) = self.todos.get_mut(i) {
                    t.done = !t.done;
                }
                self.todo_editing = false;
                self.save_todos();
            }
            3000..=3999 => {
                let i = (hit - 3000) as usize;
                if i < self.todos.len() {
                    self.todos.remove(i);
                    if i < self.todo_anim.checks.len() {
                        self.todo_anim.checks.remove(i);
                    }
                }
                self.clamp_todo_scroll();
                self.hover = -1;
                self.todo_anim.row_hover.reset();
                self.todo_anim.del_hover_t = 0.;
                self.todo_anim.del_hover_v = 0.;
                self.todo_editing = false;
                self.save_todos();
            }
            _ => {
                self.todo_editing = false;
            }
        }
    }
    /// Quick Access targets: 6000 search field, 6001 clear search, 6002 add button,
    /// 6010 name field, 6011 command field, 6012 save, 6013 cancel, 6014 browse,
    /// 6099 run typed command, 7000+i delete shortcut, 8000+i launch shortcut.
    fn quick_hit(&self, x: f64, y: f64) -> i32 {
        if !(40. ..QUICK_H).contains(&y) {
            return -1;
        }
        let sw = QUICK_W - 48. - 72.;
        if (44. ..76.).contains(&y) {
            let bx = QUICK_W - 24. - 64.;
            if (bx..bx + 64.).contains(&x) {
                return 6002;
            }
            if !self.quick_input.is_empty() && (24. + sw - 24. ..24. + sw - 4.).contains(&x) {
                return 6001;
            }
            if (24. ..24. + sw).contains(&x) {
                return 6000;
            }
        }
        if self.quick_add_mode {
            if (120. ..150.).contains(&y) && (36. ..QUICK_W - 36.).contains(&x) {
                return 6010;
            }
            if (156. ..186.).contains(&y) && (36. ..QUICK_W - 36.).contains(&x) {
                return 6011;
            }
            if (196. ..226.).contains(&y) {
                if (QUICK_BROWSE_X..QUICK_BROWSE_X + QUICK_BROWSE_W).contains(&x) {
                    return 6014;
                }
                if (QUICK_W - 176. ..QUICK_W - 112.).contains(&x) {
                    return 6013;
                }
                if (QUICK_W - 104. ..QUICK_W - 36.).contains(&x) {
                    return 6012;
                }
            }
            return -1;
        }
        let filtered = tasks::filter_quick_items(&self.quick_items, &self.quick_input);
        if filtered.is_empty() {
            if !self.quick_input.trim().is_empty()
                && (140. ..178.).contains(&y)
                && (44. ..QUICK_W - 44.).contains(&x)
            {
                return 6099;
            }
            return -1;
        }
        let start_idx = self.quick_scroll.min(quick_max_scroll(filtered.len())) * 2;
        for k in 0..6 {
            let item_idx = start_idx + k;
            if item_idx >= filtered.len() {
                break;
            }
            let (cx, cy) = quick_card_pos(k);
            if (cx..cx + QUICK_CARD_W).contains(&x) && (cy..cy + QUICK_CARD_H).contains(&y) {
                if (cx + QUICK_CARD_W - 28. ..cx + QUICK_CARD_W - 6.).contains(&x)
                    && (cy + 8. ..cy + 34.).contains(&y)
                {
                    return 7000 + item_idx as i32;
                }
                return 8000 + item_idx as i32;
            }
        }
        -1
    }
    fn clear_quick_add_inputs(&mut self) {
        self.quick_name_input.clear();
        self.input_editors[2] = todo_input::Editor::with_limit(80);
        self.quick_cmd_input.clear();
        self.input_editors[3] = todo_input::Editor::with_limit(QUICK_CMD_LIMIT);
        self.quick_add_field = 0;
    }
    fn apply_quick_browse_path(&mut self, path: &str) {
        let trimmed = path.trim();
        if !trimmed
            .chars()
            .any(|c| !c.is_control() && c != '\u{2028}' && c != '\u{2029}')
        {
            return;
        }
        self.quick_cmd_input.clear();
        self.input_editors[3] = todo_input::Editor::with_limit(QUICK_CMD_LIMIT);
        self.input_editors[3].replace(&mut self.quick_cmd_input, trimmed);
        if self.quick_name_input.trim().is_empty() {
            if let Some(stem) = std::path::Path::new(trimmed)
                .file_stem()
                .and_then(|s| s.to_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                self.quick_name_input.clear();
                self.input_editors[2] = todo_input::Editor::with_limit(80);
                self.input_editors[2].replace(&mut self.quick_name_input, stem);
            }
        }
    }
    fn commit_quick_item(&mut self) {
        let cmd = self.quick_cmd_input.trim().to_string();
        let name = self.quick_name_input.trim().to_string();
        if cmd.is_empty() && name.is_empty() {
            self.quick_add_mode = false;
            return;
        }
        let final_name = if name.is_empty() { cmd.clone() } else { name };
        let final_cmd = if cmd.is_empty() {
            final_name.clone()
        } else {
            cmd
        };
        self.quick_items.push(tasks::QuickItem {
            name: final_name,
            command: final_cmd,
        });
        if !self.smoke {
            tasks::save_quick_items(&self.quick_items);
        }
        self.input_editors[2..]
            .iter_mut()
            .for_each(todo_input::Editor::end_interaction);
        self.quick_add_mode = false;
    }
    unsafe fn quick_click(&mut self, hwnd: Hwnd, hit: i32) {
        self.end_input_drag();
        match hit {
            6000 => {
                self.quick_editing = true;
                self.quick_add_mode = false;
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            6001 => {
                self.quick_input.clear();
                self.input_editors[1] = todo_input::Editor::with_limit(80);
                self.quick_scroll = 0;
                self.quick_scroll_pos = 0.;
                self.quick_scroll_vel = 0.;
            }
            6002 => {
                self.quick_add_mode = !self.quick_add_mode;
                self.quick_editing = false;
                if self.quick_add_mode {
                    self.clear_quick_add_inputs();
                    SetForegroundWindow(hwnd);
                    SetFocus(hwnd);
                } else {
                    self.input_editors[2..]
                        .iter_mut()
                        .for_each(todo_input::Editor::end_interaction);
                }
            }
            6010 => {
                self.quick_add_field = 0;
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            6011 => {
                self.quick_add_field = 1;
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            6012 => {
                self.commit_quick_item();
            }
            6013 => {
                self.quick_add_mode = false;
                self.input_editors[2..]
                    .iter_mut()
                    .for_each(todo_input::Editor::end_interaction);
            }
            6014 => {
                if !self.modal_dialog_open && !self.smoke && self.quick_add_mode {
                    PostMessageW(hwnd, WM_QUICK_BROWSE, 0, 0);
                }
            }
            6099 => {
                let cmd = self.quick_input.trim().to_string();
                if !cmd.is_empty() {
                    launch_app(&cmd);
                    self.expanded = false;
                    self.layout(hwnd);
                }
            }
            h if (7000..8000).contains(&h) => {
                let idx = (h - 7000) as usize;
                let filtered = tasks::filter_quick_items(&self.quick_items, &self.quick_input);
                if idx < filtered.len() {
                    let target_name = filtered[idx].name.clone();
                    let target_cmd = filtered[idx].command.clone();
                    if let Some(pos) = self
                        .quick_items
                        .iter()
                        .position(|it| it.name == target_name && it.command == target_cmd)
                    {
                        self.quick_items.remove(pos);
                        self.clamp_quick_scroll(false);
                        self.sync_quick_motion(true);
                        self.hover = -1;
                        self.quick_anim.card_hover.reset();
                        self.quick_anim.del_hover_t = 0.;
                        self.quick_anim.del_hover_v = 0.;
                        if !self.smoke {
                            tasks::save_quick_items(&self.quick_items);
                        }
                    }
                }
            }
            h if h >= 8000 => {
                let idx = (h - 8000) as usize;
                let filtered = tasks::filter_quick_items(&self.quick_items, &self.quick_input);
                if idx < filtered.len() {
                    let cmd = filtered[idx].command.clone();
                    launch_app(&cmd);
                    self.expanded = false;
                    self.layout(hwnd);
                }
            }
            _ => {}
        }
    }
    /// Calendar hit targets: 5000 add input, 5001 prev month, 5002 next month, 5003 today, 5100+day cell, 5200+i row select/edit, 5300+i row delete, -1 none.
    /// First list row's y and how many rows fit: the composer pushes the list down.
    fn agenda_rows(&self) -> (f64, usize) {
        if self.cal_editing {
            (AGENDA_BTN_Y + 34., 2)
        } else {
            (AGENDA_FIELD_Y + AGENDA_FIELD_H + 8., 5)
        }
    }
    /// Agenda codes: 5000 field, 5004/5005 time −/+, 5006 all day, 5007 Cancel, 5008 Add/Save,
    /// 5200+i edit row i, 5300+i delete it. Month grid: 5001/5002 month −/+, 5003 Today, 5100+day.
    fn cal_hit(&self, x: f64, y: f64) -> i32 {
        if !(16. ..CAL_W - 16.).contains(&x) {
            return -1;
        }
        if x <= AGENDA_X + AGENDA_W + 4. {
            let inside = |x0: f64, w: f64, y0: f64, h: f64| {
                (x0..x0 + w).contains(&x) && (y0..y0 + h).contains(&y)
            };
            if inside(AGENDA_X, AGENDA_W, AGENDA_FIELD_Y, AGENDA_FIELD_H) {
                return 5000;
            }
            if self.cal_editing {
                if inside(AGENDA_X + 38., 26., AGENDA_TIME_Y, 24.) {
                    return 5004;
                }
                if inside(AGENDA_X + 118., 26., AGENDA_TIME_Y, 24.) {
                    return 5005;
                }
                if inside(AGENDA_X + 150., 46., AGENDA_TIME_Y, 24.) {
                    return 5006;
                }
                if inside(AGENDA_X, 94., AGENDA_BTN_Y, 26.) {
                    return 5007;
                }
                if inside(AGENDA_X + 102., 94., AGENDA_BTN_Y, 26.) {
                    return 5008;
                }
            }
            let (list_y, rows) = self.agenda_rows();
            if y >= list_y {
                let row = ((y - list_y) / AGENDA_ROW_H).floor() as usize;
                let idx = self.cal_scroll + row;
                if row < rows && idx < self.calendar.selected_schedule_count() {
                    return if x >= AGENDA_X + AGENDA_W - 24. {
                        5300 + idx as i32
                    } else {
                        5200 + idx as i32
                    };
                }
            }
            return -1;
        }
        if (40. ..64.).contains(&y) {
            if (230. ..258.).contains(&x) {
                return 5001;
            }
            if (388. ..416.).contains(&x) {
                return 5002;
            }
        }
        if (224. ..248.).contains(&y) && (348. ..416.).contains(&x) {
            return 5003;
        }
        let col = 26.;
        let gx = CAL_W - 24. - col * 7.;
        if (gx..gx + col * 7.).contains(&x) && (82. ..218.).contains(&y) {
            let c = ((x - gx) / col).floor() as i32;
            let r = ((y - 82.) / 22.).floor() as i32;
            if (0..7).contains(&c) && (0..6).contains(&r) {
                let first = tasks::first_weekday_of_month(
                    self.calendar.view_year,
                    self.calendar.view_month,
                ) as i32;
                let days =
                    tasks::days_in_month(self.calendar.view_year, self.calendar.view_month) as i32;
                let cell = r * 7 + c;
                let day = cell - first + 1;
                if day >= 1 && day <= days {
                    return 5100 + day;
                }
            }
        }
        -1
    }
    /// Opens the composer for a new event: next full hour today, 09:00 on other days.
    unsafe fn start_new_event(&mut self, hwnd: Hwnd) {
        if !self.cal_editing || self.cal_editing_id.is_some() {
            self.cal_input.clear();
            self.input_editors[0] = todo_input::Editor::with_limit(100);
            self.cal_editing_id = None;
            self.cal_end.clear();
            let mut now = Time::default();
            GetLocalTime(&mut now);
            let today = self.calendar.selected_year == now.year as i32
                && self.calendar.selected_month == now.month as u32
                && self.calendar.selected_day == now.day as u32;
            self.cal_time = Some(if today {
                ((now.hour as u32 + 1) * 60).min(23 * 60)
            } else {
                9 * 60
            });
        }
        self.cal_editing = true;
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    }
    fn close_composer(&mut self) {
        self.cal_editing = false;
        self.cal_editing_id = None;
        self.cal_input.clear();
        self.input_editors[0] = todo_input::Editor::with_limit(100);
        self.cal_end.clear();
    }
    /// Moves the picked time by `steps` × 15 minutes, wrapping around midnight.
    fn step_cal_time(&mut self, steps: i32) {
        let day = 24 * 60;
        let now = self.cal_time.unwrap_or(9 * 60) as i32;
        let snapped = now - now.rem_euclid(AGENDA_STEP as i32);
        let base = if steps > 0 || snapped == now {
            snapped
        } else {
            snapped + AGENDA_STEP as i32
        };
        self.cal_time = Some((base + steps * AGENDA_STEP as i32).rem_euclid(day) as u32);
    }
    /// Saves the composer. A time typed before the title (`9:30 Standup`) wins over the picker.
    fn commit_cal_schedule(&mut self) {
        let (typed_start, typed_end, title) = tasks::split_leading_time(&self.cal_input);
        if title.trim().is_empty() {
            return;
        }
        let start = typed_start.or(self.cal_time);
        let st = start.map(tasks::format_time).unwrap_or_default();
        let et = match (typed_end, start) {
            (Some(end), _) => tasks::format_time(end),
            (None, Some(_)) => self.cal_end.clone(),
            (None, None) => String::new(),
        };
        if let Some(id) = self.cal_editing_id {
            self.calendar.edit_schedule(id, &st, &et, &title, "");
        } else {
            self.calendar.add_schedule(&st, &et, &title, "");
        }
        self.close_composer();
    }
    unsafe fn cal_click(&mut self, hwnd: Hwnd, hit: i32) {
        match hit {
            5000 => self.start_new_event(hwnd),
            5001 => self.calendar.prev_month(),
            5002 => self.calendar.next_month(),
            5003 => {
                let mut now = Time::default();
                GetLocalTime(&mut now);
                self.calendar.view_year = now.year as i32;
                self.calendar.view_month = now.month as u32;
                self.calendar
                    .select_date(now.year as i32, now.month as u32, now.day as u32);
                self.cal_scroll = 0;
            }
            5004 | 5005 => self.step_cal_time(if hit == 5004 { -1 } else { 1 }),
            5006 => {
                self.cal_time = match self.cal_time {
                    Some(_) => None,
                    None => Some(9 * 60),
                }
            }
            5007 => self.close_composer(),
            5008 => self.commit_cal_schedule(),
            // Picking a date keeps an open composer: the event goes to the new date.
            5101..=5131 => {
                let day = (hit - 5100) as u32;
                self.calendar
                    .select_date(self.calendar.view_year, self.calendar.view_month, day);
                self.cal_scroll = 0;
            }
            5200..=5299 => {
                let idx = (hit - 5200) as usize;
                let items = self.calendar.selected_schedules();
                if let Some(item) = items.get(idx) {
                    let (id, title, end) = (item.id, item.title.clone(), item.end_time.clone());
                    let time = tasks::parse_time(&item.start_time);
                    self.cal_editing_id = Some(id);
                    self.cal_input = title;
                    self.input_editors[0] = todo_input::Editor::with_limit(100);
                    self.input_editors[0].move_to(&self.cal_input, self.cal_input.len(), false);
                    self.cal_time = time;
                    self.cal_end = end;
                    self.cal_editing = true;
                    SetForegroundWindow(hwnd);
                    SetFocus(hwnd);
                }
            }
            5300..=5399 => {
                let idx = (hit - 5300) as usize;
                let items = self.calendar.selected_schedules();
                if let Some(item) = items.get(idx) {
                    let id = item.id;
                    if self.cal_editing_id == Some(id) {
                        self.close_composer();
                    }
                    self.calendar.delete_schedule(id);
                    self.hover = -1;
                    self.cal_anim.row_hover.reset();
                    self.cal_anim.del_hover_t = 0.;
                    self.cal_anim.del_hover_v = 0.;
                }
            }
            _ => {}
        }
    }
    fn pomo_click(&mut self, hit: i32) {
        match hit {
            4000..=4002 => self.pomo.select(tasks::Phase::ALL[(hit - 4000) as usize]),
            4010 => self.pomo.reset(),
            4011 => self.pomo.toggle(std::time::Instant::now()),
            4020 | 4021 => {
                if self.pomo.adjust(if hit == 4020 { -1 } else { 1 }) {
                    self.settings.pomo_minutes = self.pomo.all_minutes();
                    if !self.smoke {
                        self.settings.save();
                    }
                }
            }
            _ => {}
        }
    }
    fn advance(&mut self, dt: f64) -> bool {
        let geom_target = if self.expanded { 1. } else { 0. };
        let geom_animating = if self.progress == geom_target && self.velocity == 0. {
            false
        } else if self.reduced_motion {
            self.progress = geom_target;
            self.velocity = 0.;
            true
        } else {
            let omega = 22.;
            let displacement = self.progress - geom_target;
            let c = self.velocity + omega * displacement;
            let decay = (-omega * dt).exp();
            self.progress = (geom_target + (displacement + c * dt) * decay).clamp(0., 1.);
            self.velocity = (self.velocity - omega * c * dt) * decay;
            if (self.progress - geom_target).abs() < 0.0001 && self.velocity.abs() < 0.002 {
                self.progress = geom_target;
                self.velocity = 0.;
            }
            true
        };
        let play_target = if self.media.playing { 1. } else { 0. };
        let play_animating = if self.play_progress == play_target && self.play_velocity == 0. {
            false
        } else if self.reduced_motion {
            self.play_progress = play_target;
            self.play_velocity = 0.;
            true
        } else {
            let omega = 22.;
            let displacement = self.play_progress - play_target;
            let c = self.play_velocity + omega * displacement;
            let decay = (-omega * dt).exp();
            self.play_progress = (play_target + (displacement + c * dt) * decay).clamp(0., 1.);
            self.play_velocity = (self.play_velocity - omega * c * dt) * decay;
            if (self.play_progress - play_target).abs() < 0.0001 && self.play_velocity.abs() < 0.002
            {
                self.play_progress = play_target;
                self.play_velocity = 0.;
            }
            true
        };
        if self.active_tab != self.tab_to {
            if self.active_tab == self.tab_from && self.tab_t < 1. {
                // Reversing mid-switch keeps the current position and momentum.
                self.tab_from = self.tab_to;
                self.tab_t = (1. - self.tab_t).clamp(0., 1.);
                self.tab_vel = -self.tab_vel;
            } else {
                if self.tab_t < 0.5 {
                    self.tab_to = self.tab_from;
                }
                self.tab_from = self.tab_to;
                self.tab_t = 0.;
                self.tab_vel = 0.;
            }
            self.tab_to = self.active_tab;
            if self.active_tab == TAB_NOTIF {
                self.notif_enter_t = 0.;
                self.notif_enter_v = 0.;
            }
        }
        let hidden = !self.expanded && self.progress == 0.;
        let tab_animating = if self.reduced_motion || hidden {
            let moving = self.tab_t != 1. || self.tab_vel != 0.;
            self.tab_t = 1.;
            self.tab_vel = 0.;
            moving
        } else {
            spring(&mut self.tab_t, &mut self.tab_vel, 1., 19., 0.86, dt)
        };
        let width_target = page_w(self.active_tab);
        let width_animating = if self.reduced_motion || hidden {
            let moving = self.panel_w != width_target || self.panel_vel != 0.;
            self.panel_w = width_target;
            self.panel_vel = 0.;
            moving
        } else {
            spring(
                &mut self.panel_w,
                &mut self.panel_vel,
                width_target,
                19.,
                0.78,
                dt,
            )
        };
        let height_target = self.page_h(self.active_tab);
        let height_animating = if self.reduced_motion || hidden {
            let moving = self.panel_h != height_target || self.panel_hv != 0.;
            self.panel_h = height_target;
            self.panel_hv = 0.;
            moving
        } else {
            spring(
                &mut self.panel_h,
                &mut self.panel_hv,
                height_target,
                19.,
                0.78,
                dt,
            )
        };
        let lyrics_target = if self.lyrics_on { 1. } else { 0. };
        let lyrics_animating = if self.reduced_motion || hidden {
            let moving = self.lyrics_t != lyrics_target || self.lyrics_tv != 0.;
            self.lyrics_t = lyrics_target;
            self.lyrics_tv = 0.;
            moving
        } else {
            spring(
                &mut self.lyrics_t,
                &mut self.lyrics_tv,
                lyrics_target,
                19.,
                0.9,
                dt,
            )
        };
        if self.media.playing {
            self.play_pos += dt;
            if self.media.duration > 0 {
                self.play_pos = self.play_pos.min(self.media.duration as f64);
            }
        }
        // Lyrics glide to the sung line on a soft spring, like Apple Music.
        // lyric_scroll always tracks the sung line (for collapsed lyrics & active emphasis);
        // lyric_view_scroll tracks the expanded viewport (manual target while browsing, then back to line_target).
        let line_target = self.lyric_target();
        let has_scrollable_lyrics = matches!(
            &self.lyrics,
            lyrics::Status::Synced(lines) if lines.len() > 1
        ) || matches!(
            &self.lyrics,
            lyrics::Status::Plain(lines) if lines.len() > 1
        );
        if !self.expanded || !self.lyrics_on || !has_scrollable_lyrics {
            self.lyric_manual_until = None;
        } else if let Some(until) = self.lyric_manual_until {
            if std::time::Instant::now() >= until {
                self.lyric_manual_until = None;
            }
        }
        let scroll_animating = if self.reduced_motion {
            let moving = self.lyric_scroll != line_target;
            self.lyric_scroll = line_target;
            self.lyric_vel = 0.;
            moving
        } else {
            spring(
                &mut self.lyric_scroll,
                &mut self.lyric_vel,
                line_target,
                11.,
                0.92,
                dt,
            )
        };
        let view_target = if self.lyric_manual_until.is_some() {
            self.lyric_manual_target
        } else {
            line_target
        };
        let view_scroll_animating = if self.reduced_motion {
            let moving = self.lyric_view_scroll != view_target || self.lyric_view_vel != 0.;
            self.lyric_view_scroll = view_target;
            self.lyric_view_vel = 0.;
            moving
        } else {
            spring(
                &mut self.lyric_view_scroll,
                &mut self.lyric_view_vel,
                view_target,
                if self.lyric_manual_until.is_some() {
                    18.
                } else {
                    11.
                },
                0.92,
                dt,
            )
        };
        let follow_target = if self.lyric_manual_until.is_some() && self.lyrics_t > 0.5 {
            1.
        } else {
            0.
        };
        let follow_animating = if self.reduced_motion {
            let moving = self.lyric_follow_t != follow_target || self.lyric_follow_tv != 0.;
            self.lyric_follow_t = follow_target;
            self.lyric_follow_tv = 0.;
            moving
        } else {
            spring(
                &mut self.lyric_follow_t,
                &mut self.lyric_follow_tv,
                follow_target,
                22.,
                0.86,
                dt,
            )
        };
        if self.dragging_input().is_some()
            && (self.dragging_input() != self.active_input() || !self.expanded)
        {
            unsafe {
                ReleaseCapture();
            }
            self.end_input_drag();
        }
        if self.active_tab != TAB_TODO || !self.expanded {
            if self.todo_editor.dragging {
                unsafe {
                    ReleaseCapture();
                }
            }
            self.todo_editor.end_interaction();
            self.todo_editing = false;
        }
        if self.active_tab != TAB_CAL || !self.expanded {
            self.input_editors[0].end_interaction();
            self.cal_editing = false;
        }
        if self.active_tab != TAB_QUICK || !self.expanded {
            self.input_editors[1..]
                .iter_mut()
                .for_each(todo_input::Editor::end_interaction);
            self.quick_editing = false;
            self.quick_add_mode = false;
            self.quick_add_t = 0.;
            self.quick_add_tv = 0.;
        }
        let timer_target = if self.pomo.active() { 1. } else { 0. };
        let timer_animating = if self.reduced_motion {
            let moving = self.timer_t != timer_target || self.timer_vel != 0.;
            self.timer_t = timer_target;
            self.timer_vel = 0.;
            moving
        } else {
            spring(
                &mut self.timer_t,
                &mut self.timer_vel,
                timer_target,
                22.,
                1.,
                dt,
            )
        };
        if !self.is_island() || !self.pomo.active() || !self.media.playing {
            self.island_center_override = island::IslandCenterOverride::Auto;
        }
        let island_goal = if self.is_island() { 1. } else { 0. };
        let island_animating = spring_to(
            &mut self.island_t,
            &mut self.island_v,
            island_goal,
            16.,
            0.68,
            self.reduced_motion,
            dt,
        );
        let slots = self.island_slots();
        let pomo_center_active = if self.is_island() {
            slots.center_pomo
        } else {
            self.pomo.active()
        };
        let pomo_center_goal = if pomo_center_active { 1. } else { 0. };
        let pomo_center_animating = spring_to(
            &mut self.pomo_center_t,
            &mut self.pomo_center_v,
            pomo_center_goal,
            20.,
            0.86,
            self.reduced_motion,
            dt,
        );
        let bubble_count = slots.bubble_count();
        let notif_bubble = slots.bubble_kinds().any(|k| k == island::BubbleKind::Notif);
        let active = self.collapsed_lyrics_active();
        let clyric_target = if active { 1. } else { 0. };
        let lyric_cap = island::effective_lyric_cap(
            self.is_island(),
            bubble_count,
            notif_bubble,
            NOTIF_W,
            MAX_LYRIC_W,
        );
        let lyric_w_target = if active {
            self.lyric_w_target.min(lyric_cap)
        } else {
            COL_W
        };
        let clyric_animating = if self.reduced_motion {
            let moving = self.clyric_t != clyric_target || self.lyric_w != lyric_w_target;
            self.clyric_t = clyric_target;
            self.clyric_tv = 0.;
            self.lyric_w = lyric_w_target;
            self.lyric_wv = 0.;
            moving
        } else {
            let a = spring(
                &mut self.clyric_t,
                &mut self.clyric_tv,
                clyric_target,
                19.,
                0.9,
                dt,
            );
            let b = spring(
                &mut self.lyric_w,
                &mut self.lyric_wv,
                lyric_w_target,
                16.,
                0.8,
                dt,
            );
            a || b
        };
        // Settings switches glide to their values.
        let mut settings_animating = false;
        for (k, &(_, item)) in SETTING_ROWS.iter().enumerate() {
            let target = if self.setting_on(item) { 1. } else { 0. };
            if self.reduced_motion {
                settings_animating |= self.switch_t[k] != target;
                self.switch_t[k] = target;
                self.switch_v[k] = 0.;
            } else {
                settings_animating |= spring(
                    &mut self.switch_t[k],
                    &mut self.switch_v[k],
                    target,
                    24.,
                    0.82,
                    dt,
                );
            }
        }
        // Calendar agenda: the composer unfolds, and a newly picked date's events fade in.
        let date = (
            self.calendar.selected_year,
            self.calendar.selected_month,
            self.calendar.selected_day,
        );
        if date != self.agenda_key {
            self.agenda_key = date;
            self.agenda_t = 0.;
            self.agenda_v = 0.;
        }
        let compose_target = if self.cal_editing { 1. } else { 0. };
        let agenda_animating = if self.reduced_motion {
            let moving = self.compose_t != compose_target || self.agenda_t != 1.;
            (self.compose_t, self.compose_v) = (compose_target, 0.);
            (self.agenda_t, self.agenda_v) = (1., 0.);
            moving
        } else {
            let a = spring(
                &mut self.compose_t,
                &mut self.compose_v,
                compose_target,
                22.,
                0.86,
                dt,
            );
            let b = spring(&mut self.agenda_t, &mut self.agenda_v, 1., 14., 1., dt);
            a || b
        };
        // Minimal mode: the closed notch shrinks to a sliver at the top edge while it would cover a window.
        let mini_target = if self.covered && !self.expanded {
            1.
        } else {
            0.
        };
        let mini_animating = if self.reduced_motion {
            let moving = self.mini_t != mini_target || self.mini_v != 0.;
            self.mini_t = mini_target;
            self.mini_v = 0.;
            moving
        } else {
            spring(
                &mut self.mini_t,
                &mut self.mini_v,
                mini_target,
                19.,
                0.86,
                dt,
            )
        };
        // The notification pill pops open with a slight overshoot, like the Dynamic Island.
        let notice_target = if self.notice_until.is_some() { 1. } else { 0. };
        let notice_animating = if self.reduced_motion {
            let moving = self.notice_t != notice_target || self.notice_v != 0.;
            self.notice_t = notice_target;
            self.notice_v = 0.;
            moving
        } else {
            spring(
                &mut self.notice_t,
                &mut self.notice_v,
                notice_target,
                17.,
                0.72,
                dt,
            )
        };
        // Notification Center card entrance, smooth scrolling, dismiss cascade, and bell badge animations.
        let notif_enter_target = if self.expanded && self.active_tab == TAB_NOTIF {
            1.
        } else {
            0.
        };
        let notif_enter_animating = if self.reduced_motion {
            let moving = self.notif_enter_t != notif_enter_target || self.notif_enter_v != 0.;
            self.notif_enter_t = notif_enter_target;
            self.notif_enter_v = 0.;
            moving
        } else {
            spring(
                &mut self.notif_enter_t,
                &mut self.notif_enter_v,
                notif_enter_target,
                20.,
                0.82,
                dt,
            )
        };
        let notif_scroll_animating = if self.reduced_motion {
            let moving =
                self.notif_scroll_pos != self.notif_scroll as f64 || self.notif_scroll_vel != 0.;
            self.notif_scroll_pos = self.notif_scroll as f64;
            self.notif_scroll_vel = 0.;
            moving
        } else {
            spring(
                &mut self.notif_scroll_pos,
                &mut self.notif_scroll_vel,
                self.notif_scroll as f64,
                22.,
                0.86,
                dt,
            )
        };
        let notif_shift_animating = if self.reduced_motion {
            let moving = self.notif_shift_y != 0. || self.notif_shift_v != 0.;
            self.notif_shift_y = 0.;
            self.notif_shift_v = 0.;
            moving
        } else {
            spring(
                &mut self.notif_shift_y,
                &mut self.notif_shift_v,
                0.,
                22.,
                0.85,
                dt,
            )
        };
        let mut dismissing_animating = false;
        for d in &mut self.dismissing_notifs {
            if self.reduced_motion {
                d.progress = 1.0;
                dismissing_animating = true;
            } else {
                dismissing_animating |=
                    spring(&mut d.progress, &mut d.velocity, 1.0, 22., 0.82, dt);
            }
        }
        self.dismissing_notifs.retain(|d| d.progress < 0.98);
        let notif_bell_animating = if self.reduced_motion {
            let moving = self.notif_bell_bounce != 0. || self.notif_bell_bounce_v != 0.;
            self.notif_bell_bounce = 0.;
            self.notif_bell_bounce_v = 0.;
            moving
        } else {
            spring(
                &mut self.notif_bell_bounce,
                &mut self.notif_bell_bounce_v,
                0.,
                18.,
                0.72,
                dt,
            )
        };
        let badge_target = if self.notif_unread && !self.notif_history.is_empty() {
            1.
        } else {
            0.
        };
        let notif_badge_animating = if self.reduced_motion {
            let moving = self.notif_badge_t != badge_target || self.notif_badge_v != 0.;
            self.notif_badge_t = badge_target;
            self.notif_badge_v = 0.;
            moving
        } else {
            spring(
                &mut self.notif_badge_t,
                &mut self.notif_badge_v,
                badge_target,
                22.,
                0.75,
                dt,
            )
        };
        let quick_drag_scrolled = self.advance_quick_drag_scroll(dt);
        self.clamp_quick_scroll(false);
        let quick_scroll_animating = if self.reduced_motion {
            let moving =
                self.quick_scroll_pos != self.quick_scroll as f64 || self.quick_scroll_vel != 0.;
            self.quick_scroll_pos = self.quick_scroll as f64;
            self.quick_scroll_vel = 0.;
            moving
        } else {
            spring(
                &mut self.quick_scroll_pos,
                &mut self.quick_scroll_vel,
                self.quick_scroll as f64,
                22.,
                0.86,
                dt,
            )
        };
        let settings_win_animating = self.settings_win.advance(
            self.updater.auto,
            self.settings.notch_style,
            self.settings.bg_style,
            self.settings.bg_opacity,
            self.settings.bg_pos,
            self.reduced_motion,
            dt,
        );
        self.settings_win_moving = settings_animating || settings_win_animating;
        let quick_add_target = if self.quick_add_mode { 1. } else { 0. };
        let quick_add_animating = if self.reduced_motion {
            let moving = self.quick_add_t != quick_add_target || self.quick_add_tv != 0.;
            self.quick_add_t = quick_add_target;
            self.quick_add_tv = 0.;
            moving
        } else {
            spring(
                &mut self.quick_add_t,
                &mut self.quick_add_tv,
                quick_add_target,
                22.,
                0.86,
                dt,
            )
        };
        if !self.quick_add_mode
            && self.quick_add_t <= 0.001
            && (!self.quick_name_input.is_empty()
                || !self.quick_cmd_input.is_empty()
                || self.quick_add_field != 0)
        {
            self.clear_quick_add_inputs();
        }
        let quick_animating = self.advance_quick_motion(dt);
        let header_hover_animating = self.advance_header_hover(dt);
        let pomo_animating = self.advance_pomo_anim(dt);
        let music_animating = self.advance_music_anim(dt);
        let cal_animating = self.advance_cal_anim(dt);
        let todo_animating = self.advance_todo_anim(dt);
        let shelf_animating = self.advance_shelf_anim(dt);
        let quick_ui_animating = self.advance_quick_anim(dt);
        let notif_ui_animating = self.advance_notif_anim(dt);
        let br_target = if slots.right != island::BubbleKind::None {
            if slots.left == island::BubbleKind::None && self.bubble_l_kind == slots.right {
                // Promoting from left to right: clear left icon immediately so two identical
                // bubbles never appear concurrently while the left circle retracts.
                self.bubble_l_kind = island::BubbleKind::None;
            }
            self.bubble_r_kind = slots.right;
            1.
        } else {
            0.
        };
        let bl_target = if slots.left != island::BubbleKind::None {
            self.bubble_l_kind = slots.left;
            1.
        } else {
            0.
        };
        let mut bubble_animating = spring_to(
            &mut self.bubble_r_t,
            &mut self.bubble_r_v,
            br_target,
            18.,
            0.85,
            self.reduced_motion,
            dt,
        );
        bubble_animating |= spring_to(
            &mut self.bubble_l_t,
            &mut self.bubble_l_v,
            bl_target,
            18.,
            0.85,
            self.reduced_motion,
            dt,
        );
        if self.bubble_r_t < 0.005 && slots.right == island::BubbleKind::None {
            self.bubble_r_kind = island::BubbleKind::None;
        }
        if self.bubble_l_t < 0.005 && slots.left == island::BubbleKind::None {
            self.bubble_l_kind = island::BubbleKind::None;
        }
        let mut bubble_hover_animating = spring_to(
            &mut self.bubble_r_hover,
            &mut self.bubble_r_hover_v,
            if self.bubble_hovered == 1 && self.bubble_r_t > 0.2 {
                1.
            } else {
                0.
            },
            24.,
            0.9,
            self.reduced_motion,
            dt,
        );
        bubble_hover_animating |= spring_to(
            &mut self.bubble_l_hover,
            &mut self.bubble_l_hover_v,
            if self.bubble_hovered == -1 && self.bubble_l_t > 0.2 {
                1.
            } else {
                0.
            },
            24.,
            0.9,
            self.reduced_motion,
            dt,
        );
        self.ui_animating = pomo_animating
            || music_animating
            || cal_animating
            || todo_animating
            || shelf_animating
            || quick_ui_animating
            || notif_ui_animating
            || bubble_hover_animating;
        geom_animating
            || play_animating
            || tab_animating
            || width_animating
            || timer_animating
            || height_animating
            || lyrics_animating
            || scroll_animating
            || view_scroll_animating
            || follow_animating
            || clyric_animating
            || notice_animating
            || mini_animating
            || island_animating
            || pomo_center_animating
            || bubble_animating
            || settings_animating
            || settings_win_animating
            || agenda_animating
            || notif_enter_animating
            || notif_scroll_animating
            || notif_shift_animating
            || dismissing_animating
            || notif_bell_animating
            || notif_badge_animating
            || quick_drag_scrolled
            || quick_scroll_animating
            || quick_add_animating
            || quick_animating
            || header_hover_animating
            || self.ui_animating
    }
    fn advance_pomo_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_pomo = self.expanded && self.active_tab == TAB_POMO;
        let phase_idx = tasks::Phase::ALL
            .iter()
            .position(|&p| p == self.pomo.phase)
            .unwrap_or(0);
        let (can_less, can_more) = self.pomo.can_adjust();
        let can_step = [can_less, can_more];
        let mut m = false;
        m |= spring_to(
            &mut self.pomo_anim.seg_pos,
            &mut self.pomo_anim.seg_vel,
            phase_idx as f64,
            26.,
            0.82,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.pomo_anim.color_t,
            &mut self.pomo_anim.color_v,
            if phase_idx == 0 { 0. } else { 1. },
            18.,
            0.90,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.pomo_anim.step_t,
            &mut self.pomo_anim.step_v,
            if self.pomo.active() { 0. } else { 1. },
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.pomo_anim.run_t,
            &mut self.pomo_anim.run_v,
            if self.pomo.running { 1. } else { 0. },
            22.,
            0.86,
            rm,
            dt,
        );
        for i in 0..3 {
            let target = if on_pomo && phase_idx != i && self.hover == 4000 + i as i32 {
                1.
            } else {
                0.
            };
            m |= spring_to(
                &mut self.pomo_anim.seg_hover[i],
                &mut self.pomo_anim.seg_hover_v[i],
                target,
                26.,
                0.86,
                rm,
                dt,
            );
        }
        for i in 0..2 {
            let active = on_pomo && !self.pomo.active() && can_step[i];
            let ht = if active && self.hover == 4020 + i as i32 {
                1.
            } else {
                0.
            };
            let pt = if active && self.pressed == 4020 + i as i32 {
                1.
            } else {
                0.
            };
            m |= spring_to(
                &mut self.pomo_anim.step_hover[i],
                &mut self.pomo_anim.step_hover_v[i],
                ht,
                26.,
                0.86,
                rm,
                dt,
            );
            m |= spring_to(
                &mut self.pomo_anim.step_press[i],
                &mut self.pomo_anim.step_press_v[i],
                pt,
                28.,
                0.86,
                rm,
                dt,
            );
        }
        m |= spring_to(
            &mut self.pomo_anim.reset_hover,
            &mut self.pomo_anim.reset_hover_v,
            if on_pomo && (self.hover == 4010 || self.pressed == 4010) {
                1.
            } else {
                0.
            },
            24.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.pomo_anim.start_hover,
            &mut self.pomo_anim.start_hover_v,
            if on_pomo && (self.hover == 4011 || self.pressed == 4011) {
                1.
            } else {
                0.
            },
            24.,
            0.86,
            rm,
            dt,
        );
        m
    }
    fn advance_music_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_music = self.expanded && self.active_tab == TAB_MUSIC;
        let hits = [0, 1, 2, 5, 6];
        let mut m = false;
        for (i, &code) in hits.iter().enumerate() {
            let ht = if on_music && self.hover == code {
                1.
            } else {
                0.
            };
            let pt = if on_music && self.pressed == code {
                1.
            } else {
                0.
            };
            m |= spring_to(
                &mut self.music_anim.btn_hover[i],
                &mut self.music_anim.btn_hover_v[i],
                ht,
                28.,
                0.82,
                rm,
                dt,
            );
            m |= spring_to(
                &mut self.music_anim.btn_press[i],
                &mut self.music_anim.btn_press_v[i],
                pt,
                30.,
                0.84,
                rm,
                dt,
            );
        }
        m |= spring_to(
            &mut self.music_anim.lyrics_btn_t,
            &mut self.music_anim.lyrics_btn_v,
            if self.lyrics_on { 1. } else { 0. },
            24.,
            0.84,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.music_anim.vol_th_t,
            &mut self.music_anim.vol_th_v,
            if on_music && (self.hover == 7 || self.vol_drag) {
                1.
            } else {
                0.
            },
            26.,
            0.84,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.music_anim.seek_th_t,
            &mut self.music_anim.seek_th_v,
            if on_music && self.hover == 8 { 1. } else { 0. },
            26.,
            0.84,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.music_anim.follow_hover,
            &mut self.music_anim.follow_hover_v,
            if on_music && self.hover == 9 { 1. } else { 0. },
            26.,
            0.86,
            rm,
            dt,
        );
        m
    }
    fn advance_cal_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_cal = self.expanded && self.active_tab == TAB_CAL;
        let cur = (self.calendar.view_year, self.calendar.view_month);
        let mut m = false;
        if cur != self.cal_anim.view_key {
            let old_ym = self.cal_anim.view_key.0 * 12 + self.cal_anim.view_key.1 as i32;
            let new_ym = cur.0 * 12 + cur.1 as i32;
            self.cal_anim.month_dir = if new_ym >= old_ym { 1. } else { -1. };
            self.cal_anim.from_month = self.cal_anim.view_key;
            self.cal_anim.view_key = cur;
            self.cal_anim.month_t = if rm { 1. } else { 0. };
            self.cal_anim.month_v = 0.;
            self.cal_anim.day_hover.reset();
            m = true;
        }
        m |= spring_to(
            &mut self.cal_anim.month_t,
            &mut self.cal_anim.month_v,
            1.,
            20.,
            0.86,
            rm,
            dt,
        );
        let nav_codes = [5001, 5002, 5003];
        for (i, &code) in nav_codes.iter().enumerate() {
            m |= spring_to(
                &mut self.cal_anim.nav_hover[i],
                &mut self.cal_anim.nav_hover_v[i],
                if on_cal && self.hover == code { 1. } else { 0. },
                26.,
                0.86,
                rm,
                dt,
            );
        }
        let col = 26.;
        let gx = CAL_W - 24. - col * 7.;
        let days = tasks::days_in_month(cur.0, cur.1) as i32;
        let first = tasks::first_weekday_of_month(cur.0, cur.1) as i32;
        let day_rect = |day: i32| -> Option<(f64, f64, f64, f64)> {
            if !(1..=days).contains(&day) {
                return None;
            }
            let cell = first + day - 1;
            let (c, r) = ((cell % 7) as f64, (cell / 7) as f64);
            Some((gx + c * col + col / 2. - 10., 84. + r * 22., 20., 20.))
        };
        if !self.expanded && self.progress < 0.01 {
            m |= self.cal_anim.day_hover.reset();
            m |= self.cal_anim.row_hover.reset();
        } else if self.cal_anim.month_t < 0.95 {
            m |= self.cal_anim.day_hover.reset();
        } else {
            let day_target = if on_cal && (5101..=5131).contains(&self.hover) {
                let d = self.hover - 5100;
                day_rect(d).map(|(x, y, w, h)| (d, x, y, w, h))
            } else {
                None
            };
            let day_anchor = if self.cal_anim.day_hover.last >= 1 {
                day_rect(self.cal_anim.day_hover.last)
            } else {
                None
            };
            m |= self
                .cal_anim
                .day_hover
                .advance(day_target, day_anchor, rm, dt);
        }

        // Left-pane agenda scroll, row hover, input hover, and composer buttons.
        let c = self.compose_t.clamp(0., 1.);
        let (closed_y, open_y) = (AGENDA_FIELD_Y + AGENDA_FIELD_H + 8., AGENDA_BTN_Y + 34.);
        let list_y = closed_y + (open_y - closed_y) * c;
        let rows = self.agenda_rows().1;
        let sched_len = self.calendar.selected_schedule_count();
        let max_scroll = sched_len.saturating_sub(rows);
        self.cal_scroll = self.cal_scroll.min(max_scroll);
        m |= spring_to(
            &mut self.cal_anim.scroll_pos,
            &mut self.cal_anim.scroll_vel,
            self.cal_scroll as f64,
            22.,
            0.86,
            rm,
            dt,
        );
        let row_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
            if idx < 0 || idx as usize >= sched_len {
                return None;
            }
            let ry = list_y + (idx as f64 - self.cal_anim.scroll_pos) * AGENDA_ROW_H;
            if ry + AGENDA_ROW_H <= list_y || ry >= CAL_H - 6. {
                return None;
            }
            Some((AGENDA_X, ry, AGENDA_W, AGENDA_ROW_H - 2.))
        };
        let prev_row = self.cal_anim.row_hover.last;
        if self.expanded || self.progress >= 0.01 {
            let hovered_idx = if on_cal && (5200..5400).contains(&self.hover) {
                Some((self.hover - 5200) % 100)
            } else {
                None
            };
            let row_target =
                hovered_idx.and_then(|idx| row_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let row_anchor = row_rect(self.cal_anim.row_hover.last);
            m |= self
                .cal_anim
                .row_hover
                .advance(row_target, row_anchor, rm, dt);
        }
        if self.cal_anim.row_hover.last != prev_row
            && !(on_cal && (5300..5400).contains(&self.hover))
        {
            self.cal_anim.del_hover_t = 0.;
            self.cal_anim.del_hover_v = 0.;
        }
        m |= spring_to(
            &mut self.cal_anim.del_hover_t,
            &mut self.cal_anim.del_hover_v,
            if on_cal && (5300..5400).contains(&self.hover) {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.cal_anim.input_hover,
            &mut self.cal_anim.input_hover_v,
            if on_cal && !self.cal_editing && self.hover == 5000 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        let comp_codes = [5004, 5005, 5006, 5007, 5008];
        for (i, &code) in comp_codes.iter().enumerate() {
            m |= spring_to(
                &mut self.cal_anim.btn_hover[i],
                &mut self.cal_anim.btn_hover_v[i],
                if on_cal && self.cal_editing && self.hover == code {
                    1.
                } else {
                    0.
                },
                26.,
                0.86,
                rm,
                dt,
            );
        }
        m
    }
    fn advance_todo_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_todo = self.expanded && self.active_tab == TAB_TODO;
        let n = self.todos.len();
        self.todo_scroll = self.todo_scroll.min(n.saturating_sub(TODO_ROWS));
        let mut m = false;
        m |= spring_to(
            &mut self.todo_anim.scroll_pos,
            &mut self.todo_anim.scroll_vel,
            self.todo_scroll as f64,
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.todo_anim.focus_t,
            &mut self.todo_anim.focus_v,
            if self.todo_editing { 1. } else { 0. },
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.todo_anim.input_hover,
            &mut self.todo_anim.input_hover_v,
            if on_todo && !self.todo_editing && self.hover == 1000 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        if self.todo_anim.checks.len() != n {
            self.todo_anim.checks = self
                .todos
                .iter()
                .map(|t| (if t.done { 1. } else { 0. }, 0.))
                .collect();
        } else {
            for (i, todo) in self.todos.iter().enumerate() {
                let target = if todo.done { 1. } else { 0. };
                let (ref mut pos, ref mut vel) = self.todo_anim.checks[i];
                m |= spring_to(pos, vel, target, 24., 0.82, rm, dt);
            }
        }
        let sp = self.todo_anim.scroll_pos;
        let row_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
            if idx < 0 || idx as usize >= n {
                return None;
            }
            let y = ROW_Y0 + (idx as f64 - sp) * ROW_H;
            if y + ROW_H <= ROW_Y0 || y >= ROW_Y0 + TODO_ROWS as f64 * ROW_H {
                return None;
            }
            Some((18., y, TODO_W - 36., ROW_H))
        };
        let prev_row = self.todo_anim.row_hover.last;
        if !self.expanded && self.progress < 0.01 {
            m |= self.todo_anim.row_hover.reset();
        } else {
            let hovered = if on_todo && (2000..4000).contains(&self.hover) {
                Some((self.hover - 2000) % 1000)
            } else {
                None
            };
            let target =
                hovered.and_then(|idx| row_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let anchor = row_rect(self.todo_anim.row_hover.last);
            m |= self.todo_anim.row_hover.advance(target, anchor, rm, dt);
        }
        if self.todo_anim.row_hover.last != prev_row
            && !(on_todo && (3000..4000).contains(&self.hover))
        {
            self.todo_anim.del_hover_t = 0.;
            self.todo_anim.del_hover_v = 0.;
        }
        m |= spring_to(
            &mut self.todo_anim.del_hover_t,
            &mut self.todo_anim.del_hover_v,
            if on_todo && (3000..4000).contains(&self.hover) {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m
    }
    fn advance_shelf_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_shelf = self.expanded && self.active_tab == TAB_SHELF;
        let count = self.current_items().len();
        let total_w = count as f64 * CARD_W + (count.saturating_sub(1)) as f64 * CARD_GAP;
        let max_scroll = (total_w - (EXP_W - 48.)).max(0.);
        self.shelf_scroll = self.shelf_scroll.clamp(0., max_scroll);
        let mut m = false;
        if count <= 4 {
            if self.shelf_anim.scroll_pos != 0. || self.shelf_anim.scroll_vel != 0. {
                self.shelf_anim.scroll_pos = 0.;
                self.shelf_anim.scroll_vel = 0.;
                m = true;
            }
        } else {
            m |= spring_to(
                &mut self.shelf_anim.scroll_pos,
                &mut self.shelf_anim.scroll_vel,
                self.shelf_scroll,
                22.,
                0.86,
                rm,
                dt,
            );
        }
        if self.active_folder != self.shelf_anim.folder_key {
            self.shelf_anim.folder_key = self.active_folder;
            self.shelf_anim.folder_t = if rm { 1. } else { 0. };
            self.shelf_anim.folder_v = 0.;
            self.shelf_anim.card_hover.reset();
            m = true;
        }
        m |= spring_to(
            &mut self.shelf_anim.folder_t,
            &mut self.shelf_anim.folder_v,
            1.,
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.shelf_anim.breadcrumb_hover,
            &mut self.shelf_anim.breadcrumb_hover_v,
            if on_shelf
                && self.active_folder.is_some()
                && (self.breadcrumb_hover || self.pressed == 120)
            {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.shelf_anim.drop_hover,
            &mut self.shelf_anim.drop_hover_v,
            if on_shelf && count == 0 && self.add_button_hover {
                1.
            } else {
                0.
            },
            24.,
            0.86,
            rm,
            dt,
        );
        let start_x = if count <= 4 {
            (EXP_W - total_w) / 2.
        } else {
            24. - self.shelf_anim.scroll_pos
        };
        let card_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
            if idx < 0 || idx as usize >= count {
                return None;
            }
            let x = start_x + idx as f64 * (CARD_W + CARD_GAP);
            if x + CARD_W <= 0. || x >= EXP_W {
                return None;
            }
            Some((x, CARD_Y, CARD_W, CARD_H))
        };
        let prev_card = self.shelf_anim.card_hover.last;
        if (!self.expanded && self.progress < 0.01) || self.is_dragging || count == 0 {
            m |= self.shelf_anim.card_hover.reset();
        } else {
            let hovered = if on_shelf && self.shelf_remove_hover >= 0 {
                Some(self.shelf_remove_hover)
            } else if on_shelf && self.shelf_hover >= 0 {
                Some(self.shelf_hover)
            } else {
                None
            };
            let target =
                hovered.and_then(|idx| card_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let anchor = card_rect(self.shelf_anim.card_hover.last);
            m |= self.shelf_anim.card_hover.advance(target, anchor, rm, dt);
        }
        if self.shelf_anim.card_hover.last != prev_card
            && !(on_shelf && !self.is_dragging && self.shelf_remove_hover >= 0)
        {
            self.shelf_anim.rem_hover_t = 0.;
            self.shelf_anim.rem_hover_v = 0.;
        }
        m |= spring_to(
            &mut self.shelf_anim.rem_hover_t,
            &mut self.shelf_anim.rem_hover_v,
            if on_shelf && !self.is_dragging && self.shelf_remove_hover >= 0 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m
    }
    fn advance_quick_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_quick = self.expanded && self.active_tab == TAB_QUICK;
        let mut m = false;
        m |= spring_to(
            &mut self.quick_anim.focus_t,
            &mut self.quick_anim.focus_v,
            if self.quick_editing { 1. } else { 0. },
            22.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.search_hover,
            &mut self.quick_anim.search_hover_v,
            if on_quick && !self.quick_editing && self.hover == 6000 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.clr_hover,
            &mut self.quick_anim.clr_hover_v,
            if on_quick && !self.quick_input.is_empty() && self.hover == 6001 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.run_hover,
            &mut self.quick_anim.run_hover_v,
            if on_quick && self.hover == 6099 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.add_hover,
            &mut self.quick_anim.add_hover_v,
            if on_quick && self.hover == 6002 {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m |= spring_to(
            &mut self.quick_anim.form_field_t,
            &mut self.quick_anim.form_field_v,
            if self.quick_add_field == 1 { 1. } else { 0. },
            24.,
            0.84,
            rm,
            dt,
        );
        for (i, &code) in [6010, 6011].iter().enumerate() {
            m |= spring_to(
                &mut self.quick_anim.form_field_hover[i],
                &mut self.quick_anim.form_field_hover_v[i],
                if on_quick
                    && self.quick_add_mode
                    && self.quick_add_field != i
                    && self.hover == code
                {
                    1.
                } else {
                    0.
                },
                26.,
                0.86,
                rm,
                dt,
            );
        }
        for (i, &code) in [6014, 6013, 6012].iter().enumerate() {
            m |= spring_to(
                &mut self.quick_anim.form_btn_hover[i],
                &mut self.quick_anim.form_btn_hover_v[i],
                if on_quick && self.quick_add_mode && self.hover == code {
                    1.
                } else {
                    0.
                },
                26.,
                0.86,
                rm,
                dt,
            );
        }
        let drag_busy = self.quick_drag.is_some_and(|d| d.active) || self.quick_settling.is_some();
        let prev_card = self.quick_anim.card_hover.last;
        if (!self.expanded && self.progress < 0.01) || self.quick_add_mode || drag_busy {
            m |= self.quick_anim.card_hover.reset();
        } else {
            let filtered_len =
                tasks::filter_quick_items_count(&self.quick_items, &self.quick_input);
            let scroll_offset_y = self.quick_scroll_pos * QUICK_ROW_STEP;
            let unfiltered = self.quick_input.trim().is_empty();
            let card_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
                if idx < 0 || idx as usize >= filtered_len {
                    return None;
                }
                let i = idx as usize;
                let (cx, gy) = if unfiltered && i < self.quick_motion.len() {
                    (self.quick_motion[i].x, self.quick_motion[i].y)
                } else {
                    quick_card_pos(i)
                };
                let cy = gy - scroll_offset_y;
                if cy + QUICK_CARD_H <= QUICK_Y0 - 8. || cy >= QUICK_H {
                    return None;
                }
                Some((cx, cy, QUICK_CARD_W, QUICK_CARD_H))
            };
            let hovered = if on_quick && (8000..9000).contains(&self.hover) {
                Some(self.hover - 8000)
            } else if on_quick && (7000..8000).contains(&self.hover) {
                Some(self.hover - 7000)
            } else {
                None
            };
            let target =
                hovered.and_then(|idx| card_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let anchor = card_rect(self.quick_anim.card_hover.last);
            m |= self.quick_anim.card_hover.advance(target, anchor, rm, dt);
        }
        if self.quick_anim.card_hover.last != prev_card
            && !(on_quick && !drag_busy && (7000..8000).contains(&self.hover))
        {
            self.quick_anim.del_hover_t = 0.;
            self.quick_anim.del_hover_v = 0.;
        }
        m |= spring_to(
            &mut self.quick_anim.del_hover_t,
            &mut self.quick_anim.del_hover_v,
            if on_quick && !drag_busy && (7000..8000).contains(&self.hover) {
                1.
            } else {
                0.
            },
            26.,
            0.86,
            rm,
            dt,
        );
        m
    }
    fn advance_notif_anim(&mut self, dt: f64) -> bool {
        let rm = self.reduced_motion;
        let on_notif = self.expanded && self.active_tab == TAB_NOTIF;
        let n = self.notif_history.len();
        let mut m = false;
        let card_rect = |idx: i32| -> Option<(f64, f64, f64, f64)> {
            if idx < 0 || idx as usize >= n {
                return None;
            }
            let shift_y = if idx as usize >= self.notif_shift_idx {
                self.notif_shift_y
            } else {
                0.
            };
            let y = NOTIF_Y0
                + (idx as f64 - self.notif_scroll_pos) * (NOTIF_CARD_H + NOTIF_CARD_GAP)
                + shift_y;
            if y + NOTIF_CARD_H <= NOTIF_Y0 - 10. || y >= NOTIF_H {
                return None;
            }
            Some((20., y, NOTIF_W - 40., NOTIF_CARD_H))
        };
        if !self.expanded && self.progress < 0.01 {
            m |= self.notif_anim.reset_interaction();
        } else {
            let hovered = if on_notif && (6000..7000).contains(&self.hover) {
                Some(self.hover - 6000)
            } else if on_notif && (7000..8000).contains(&self.hover) {
                Some(self.hover - 7000)
            } else {
                None
            };
            let target =
                hovered.and_then(|idx| card_rect(idx).map(|(x, y, w, h)| (idx, x, y, w, h)));
            let anchor = card_rect(self.notif_anim.card_hover.last);
            m |= self.notif_anim.card_hover.advance(target, anchor, rm, dt);
        }
        let pressing_card =
            on_notif && (6000..7000).contains(&self.pressed) && self.hover == self.pressed;
        if pressing_card {
            self.notif_anim.press_idx = self.pressed - 6000;
        }
        m |= spring_to(
            &mut self.notif_anim.press_t,
            &mut self.notif_anim.press_v,
            if pressing_card { 1. } else { 0. },
            28.,
            0.86,
            rm,
            dt,
        );
        if !pressing_card && self.notif_anim.press_t <= 0.001 && self.notif_anim.press_v == 0. {
            self.notif_anim.press_idx = -1;
        }
        let active_del = if on_notif && (7000..8000).contains(&self.hover) {
            Some(self.hover - 7000)
        } else if on_notif && (7000..8000).contains(&self.pressed) {
            Some(self.pressed - 7000)
        } else {
            None
        };
        if let Some(idx) = active_del {
            if self.notif_anim.del_idx != idx {
                self.notif_anim.del_idx = idx;
            }
        }
        m |= spring_to(
            &mut self.notif_anim.del_hover_t,
            &mut self.notif_anim.del_hover_v,
            if active_del.is_some() { 1. } else { 0. },
            26.,
            0.86,
            rm,
            dt,
        );
        if active_del.is_none()
            && self.notif_anim.del_hover_t <= 0.001
            && self.notif_anim.del_hover_v == 0.
        {
            self.notif_anim.del_idx = -1;
        }
        m
    }
    fn reset_quick_drag_scroll(&mut self) {
        self.quick_drag_scroll_dir = 0;
        self.quick_drag_scroll_t = 0.;
    }
    fn advance_quick_drag_scroll(&mut self, dt: f64) -> bool {
        if self.active_tab != TAB_QUICK
            || !self.expanded
            || self.quick_add_mode
            || !self.quick_input.trim().is_empty()
        {
            self.reset_quick_drag_scroll();
            return false;
        }
        let Some(drag) = self.quick_drag.filter(|d| d.active) else {
            self.reset_quick_drag_scroll();
            return false;
        };
        let max_scroll = quick_max_scroll(self.quick_items.len());
        if max_scroll == 0 {
            self.reset_quick_drag_scroll();
            return false;
        }
        let (px, py) = self.quick_pointer;
        let (_, by) = quick_card_pos(drag.idx);
        let raw_card_top = (by - drag.start_scroll_y) + (py - drag.sy);
        let raw_card_bot = raw_card_top + QUICK_CARD_H;
        let Some((dir, interval)) = quick_drag_scroll_zone(px, py, raw_card_top, raw_card_bot)
        else {
            self.reset_quick_drag_scroll();
            return false;
        };
        let can_step =
            (dir < 0 && self.quick_scroll > 0) || (dir > 0 && self.quick_scroll < max_scroll);
        if !can_step {
            self.reset_quick_drag_scroll();
            return false;
        }
        if self.quick_drag_scroll_dir != dir {
            self.quick_drag_scroll_dir = dir;
            self.quick_drag_scroll_t = QUICK_DRAG_SCROLL_DELAY;
            return false;
        }
        self.quick_drag_scroll_t = (self.quick_drag_scroll_t - dt).min(interval);
        if self.quick_drag_scroll_t <= 0. {
            self.quick_scroll = if dir > 0 {
                (self.quick_scroll + 1).min(max_scroll)
            } else {
                self.quick_scroll.saturating_sub(1)
            };
            self.quick_drag_hover =
                quick_drag_drop_target(px, py, self.quick_scroll * 2, self.quick_items.len());
            let still_can =
                (dir < 0 && self.quick_scroll > 0) || (dir > 0 && self.quick_scroll < max_scroll);
            if still_can {
                self.quick_drag_scroll_t = interval;
            } else {
                self.reset_quick_drag_scroll();
            }
            return true;
        }
        false
    }
    fn clamp_quick_scroll(&mut self, snap: bool) {
        let filtered_len = tasks::filter_quick_items_count(&self.quick_items, &self.quick_input);
        self.quick_scroll = self.quick_scroll.min(quick_max_scroll(filtered_len));
        if snap {
            self.quick_scroll_pos = self.quick_scroll as f64;
            self.quick_scroll_vel = 0.;
        }
    }
    fn sync_quick_motion(&mut self, snap: bool) {
        let len = self.quick_items.len();
        if snap || self.quick_motion.len() != len {
            self.quick_motion = (0..len)
                .map(|i| {
                    let (x, y) = quick_card_pos(i);
                    QuickCardMotion {
                        x,
                        y,
                        vx: 0.,
                        vy: 0.,
                    }
                })
                .collect();
        }
    }
    fn advance_quick_motion(&mut self, dt: f64) -> bool {
        if self.active_tab != TAB_QUICK || !self.expanded || !self.quick_input.trim().is_empty() {
            if self.quick_drag.take().is_some() {
                unsafe {
                    ReleaseCapture();
                }
            }
            self.quick_drag_hover = None;
            self.quick_settling = None;
            self.quick_drag_lift = 0.;
            self.quick_drag_lift_v = 0.;
            self.reset_quick_drag_scroll();
            self.sync_quick_motion(true);
            return false;
        }
        self.sync_quick_motion(false);
        let active_drag = self.quick_drag.filter(|d| d.active);
        let lift_target = if active_drag.is_some() { 1. } else { 0. };
        let lift_moving = if self.reduced_motion {
            let m = self.quick_drag_lift != lift_target || self.quick_drag_lift_v != 0.;
            self.quick_drag_lift = lift_target;
            self.quick_drag_lift_v = 0.;
            m
        } else {
            spring(
                &mut self.quick_drag_lift,
                &mut self.quick_drag_lift_v,
                lift_target,
                24.,
                0.85,
                dt,
            )
        };
        let mut cards_moving = false;
        for i in 0..self.quick_motion.len() {
            let (tx, ty, omega, zeta) = if let Some(drag) = active_drag {
                if i == drag.idx {
                    let (bx, by) = quick_card_pos(drag.idx);
                    let screen_y = ((by - drag.start_scroll_y) + (self.quick_pointer.1 - drag.sy))
                        .clamp(QUICK_Y0 - 8., QUICK_H - QUICK_CARD_H - 2.);
                    (
                        bx + (self.quick_pointer.0 - drag.sx),
                        screen_y + self.quick_scroll_pos * QUICK_ROW_STEP,
                        30.,
                        0.90,
                    )
                } else {
                    let slot = quick_preview_slot(i, drag.idx, self.quick_drag_hover);
                    let (bx, by) = quick_card_pos(slot);
                    (bx, by, 24., 0.85)
                }
            } else {
                let (bx, by) = quick_card_pos(i);
                (bx, by, 24., 0.85)
            };
            let m = &mut self.quick_motion[i];
            if self.reduced_motion {
                cards_moving |= m.x != tx || m.y != ty || m.vx != 0. || m.vy != 0.;
                m.x = tx;
                m.y = ty;
                m.vx = 0.;
                m.vy = 0.;
            } else {
                let mx = spring(&mut m.x, &mut m.vx, tx, omega, zeta, dt);
                let my = spring(&mut m.y, &mut m.vy, ty, omega, zeta, dt);
                cards_moving |= mx || my;
            }
        }
        if active_drag.is_none() && !cards_moving {
            self.quick_settling = None;
        }
        lift_moving || cards_moving
    }
    /// Pulls new notifications, starts the next one when the notch is free, and retires finished ones.
    unsafe fn update_notices(&mut self, hwnd: Hwnd, now: std::time::Instant) {
        let hist_event = self.notify_history_rx.as_ref().map(|rx| rx.try_recv());
        match hist_event {
            Some(Ok(history)) => {
                self.notify_history_rx = None;
                if self.settings.notifications && !history.is_empty() {
                    self.notif_history.extend(history);
                    if self.notif_history.len() > 50 {
                        self.notif_history.truncate(50);
                    }
                    if self.fullscreen_mode != FullscreenMode::Exclusive
                        && self.expanded
                        && self.active_tab == TAB_NOTIF
                    {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
            }
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                self.notify_history_rx = None;
            }
            _ => {}
        }
        if let Some(rx) = &self.notify_rx {
            let mut received = false;
            for notice in rx.try_iter() {
                if !self.settings.notifications {
                    continue;
                }
                received = true;
                self.notif_history.insert(0, notice.clone());
                if self.notif_history.len() > 50 {
                    self.notif_history.pop();
                }
                if should_mark_notif_unread(self.expanded, self.active_tab) {
                    self.notif_unread = true;
                    self.notif_bell_bounce = 1.0;
                } else {
                    self.notif_shift_y = -(NOTIF_CARD_H + NOTIF_CARD_GAP);
                    self.notif_shift_v = 0.0;
                    self.notif_shift_idx = 1;
                }
                if self.fullscreen_mode != FullscreenMode::Exclusive {
                    self.notices.push_back(notice);
                    if self.notices.len() > 4 {
                        self.notices.pop_front();
                    }
                }
            }
            if received && self.fullscreen_mode != FullscreenMode::Exclusive {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        if self.fullscreen_mode == FullscreenMode::Exclusive {
            return;
        }
        if let Some(until) = self.notice_until {
            if self.expanded || (now >= until && !self.notice_hover) {
                self.notice_until = None;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        if self.notice.is_some()
            && self.notice_until.is_none()
            && self.notice_t.abs() < 0.02
            && self.notice_v.abs() < 0.1
        {
            self.notice = None;
            self.notice_t = 0.;
            self.notice_v = 0.;
            if let Some(r) = self.renderer.as_mut() {
                r.set_icon(None);
            }
            self.layout(hwnd);
        }
        if self.notice.is_none() && !self.expanded && self.progress < 0.01 {
            if let Some(notice) = self.notices.pop_front() {
                if let Some(r) = self.renderer.as_mut() {
                    r.set_icon(notice.icon.as_deref());
                }
                // Shorter when more are waiting, so a burst does not queue up for long.
                let secs = if self.notices.is_empty() { 5. } else { 3. };
                self.notice = Some(notice);
                self.notice_until = Some(now + std::time::Duration::from_secs_f64(secs));
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
    }
    /// Whether the switch for `item` (a `tray::item` id) is on.
    fn setting_on(&self, item: usize) -> bool {
        use tray::item::*;
        match item {
            OPEN_ON_HOVER => self.settings.open_on_hover,
            MINIMAL => self.settings.minimal_when_covering,
            COLLAPSED_LYRICS => self.settings.collapsed_lyrics,
            NOTIFICATIONS => self.settings.notifications,
            CLOCK_24H => self.settings.clock_24h,
            FOLLOW_ANIMATIONS => self.settings.follow_windows_animations,
            AUTOSTART => self.autostart,
            _ => false,
        }
    }
    /// Puts the switches at their values without animating (at start-up).
    fn snap_switches(&mut self) {
        for (k, &(_, item)) in SETTING_ROWS.iter().enumerate() {
            self.switch_t[k] = if self.setting_on(item) { 1. } else { 0. };
        }
    }
    /// Flips a switch, then applies and saves.
    unsafe fn change_setting(&mut self, hwnd: Hwnd, item: usize) {
        use tray::item::*;
        match item {
            AUTOSTART => {
                settings::set_start_with_windows(!self.autostart);
                self.autostart = settings::starts_with_windows();
            }
            NOTIFICATIONS => self.settings.notifications = !self.settings.notifications,
            OPEN_ON_HOVER => self.settings.open_on_hover = !self.settings.open_on_hover,
            COLLAPSED_LYRICS => self.settings.collapsed_lyrics = !self.settings.collapsed_lyrics,
            CLOCK_24H => self.settings.clock_24h = !self.settings.clock_24h,
            FOLLOW_ANIMATIONS => {
                self.settings.follow_windows_animations = !self.settings.follow_windows_animations
            }
            MINIMAL => self.settings.minimal_when_covering = !self.settings.minimal_when_covering,
            _ => return,
        }
        self.apply_settings();
        if !self.smoke {
            self.settings.save();
        }
        if !self.settings.notifications {
            self.notify_stop = None;
            self.notify_rx = None;
            self.notify_history_rx = None;
            self.notices.clear();
            self.notice_until = None;
            self.notif_history.clear();
        } else if !self.smoke && self.notify_rx.is_none() {
            let (rx, stop) = notify::start(None);
            self.notify_rx = Some(rx);
            self.notify_stop = Some(stop);
        }
        if !hwnd.is_null() {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }
    pub(crate) fn has_custom_image(&self) -> bool {
        self.bg_custom_exists || self.bg_custom_pixels.is_some()
    }
    pub(crate) unsafe fn apply_imported_custom_bg(&mut self, file_path: &str, main_hwnd: Hwnd) {
        let h = (DIB_H * self.scale).ceil() as usize;
        if let Some(worker) = &self.bg_custom_worker {
            self.bg_custom_gen = self.bg_custom_gen.wrapping_add(1);
            let _ = worker.tx.send(CustomBgJob {
                path: file_path.to_string(),
                copy_to: tasks::data_path("background.png"),
                target_w: self.stride,
                target_h: h,
                blur: self.settings.bg_blur,
                pos: self.settings.bg_pos,
                generation: self.bg_custom_gen,
                set_style_image: true,
            });
            return;
        }
        if let Some((w, h, base)) = prepare_custom_bg_base(
            file_path,
            self.stride,
            h,
            self.settings.bg_blur,
            self.settings.bg_pos,
        ) {
            if let Some(dest) = tasks::data_path("background.png") {
                let _ = std::fs::copy(file_path, dest);
            }
            let dimmed = dim_custom_bg(&base, self.settings.bg_opacity);
            self.bg_custom_exists = true;
            self.bg_custom_base = Some((w, h, base));
            self.bg_custom_pixels = Some((w, h, dimmed));
            self.settings.bg_style = 4;
            self.apply_settings();
            if !self.smoke {
                self.settings.save();
            }
            if !main_hwnd.is_null() {
                InvalidateRect(main_hwnd, std::ptr::null(), 0);
            }
        }
    }
    unsafe fn poll_custom_bg(&mut self, hwnd: Hwnd) -> bool {
        let mut latest = None;
        if let Some(worker) = &self.bg_custom_worker {
            while let Ok(res) = worker.rx.try_recv() {
                if res.generation == self.bg_custom_gen {
                    latest = Some(res);
                }
            }
        }
        let Some(res) = latest else {
            return false;
        };
        let Some((w, h, base)) = res.base else {
            return false;
        };
        if !res.set_style_image && self.settings.bg_style != 4 {
            return false;
        }
        let dimmed = dim_custom_bg(&base, self.settings.bg_opacity);
        self.bg_custom_base = Some((w, h, base));
        self.bg_custom_pixels = Some((w, h, dimmed));
        if res.set_style_image {
            self.bg_custom_exists = true;
            self.settings.bg_style = 4;
            self.apply_settings();
            if !self.smoke {
                self.settings.save();
            }
        }
        if self.fullscreen_mode != FullscreenMode::Exclusive && !hwnd.is_null() {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        true
    }
    fn clamp_notif_scroll(&mut self) {
        self.notif_scroll = self
            .notif_scroll
            .min(self.notif_history.len().saturating_sub(NOTIF_ROWS));
    }
    /// Notification Center targets: 6000+i open app card, 7000+i dismiss card, -1 none.
    fn notif_hit(&self, x: f64, y: f64) -> i32 {
        if self.notif_history.is_empty() {
            return -1;
        }
        let n = self.notif_history.len();
        for k in 0..NOTIF_ROWS {
            let i = self.notif_scroll + k;
            if i >= n {
                break;
            }
            let card_y = NOTIF_Y0 + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);
            if !(card_y..card_y + NOTIF_CARD_H).contains(&y) {
                continue;
            }
            if !(20. ..420.).contains(&x) {
                continue;
            }
            let (cx, cy) = (402., card_y + 16.);
            if (x - cx).hypot(y - cy) <= 12. {
                return 7000 + i as i32;
            }
            return 6000 + i as i32;
        }
        -1
    }
    unsafe fn notif_click(&mut self, hwnd: Hwnd, hit: i32) {
        if (7000..8000).contains(&hit) {
            let i = (hit - 7000) as usize;
            if i < self.notif_history.len() {
                let notice = self.notif_history.remove(i);
                self.clamp_notif_scroll();
                self.hover = -1;
                self.notif_anim.reset_interaction();
                let k = i.saturating_sub(self.notif_scroll);
                let y = NOTIF_Y0 + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);
                self.dismissing_notifs.push(DismissingNotice {
                    notice,
                    y,
                    progress: 0.0,
                    velocity: 0.0,
                });
                self.notif_shift_y = NOTIF_CARD_H + NOTIF_CARD_GAP;
                self.notif_shift_v = 0.0;
                self.notif_shift_idx = i;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        } else if (6000..7000).contains(&hit) {
            let i = (hit - 6000) as usize;
            if i < self.notif_history.len() {
                let notice = self.notif_history.remove(i);
                self.clamp_notif_scroll();
                self.hover = -1;
                self.notif_anim.reset_interaction();
                let k = i.saturating_sub(self.notif_scroll);
                let y = NOTIF_Y0 + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);
                let aumid = notice.aumid.clone();
                self.dismissing_notifs.push(DismissingNotice {
                    notice,
                    y,
                    progress: 0.0,
                    velocity: 0.0,
                });
                self.notif_shift_y = NOTIF_CARD_H + NOTIF_CARD_GAP;
                self.notif_shift_v = 0.0;
                self.notif_shift_idx = i;
                if !aumid.is_empty() {
                    let target = format!("shell:AppsFolder\\{}", aumid);
                    ShellExecuteW(
                        hwnd,
                        wide("open").as_ptr(),
                        wide("explorer.exe").as_ptr(),
                        wide(&target).as_ptr(),
                        std::ptr::null(),
                        1,
                    );
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
    }
    unsafe fn reset_custom_bg(&mut self, hwnd: Hwnd) {
        if let Some(dest) = tasks::data_path("background.png") {
            let _ = std::fs::remove_file(dest);
        }
        self.bg_custom_exists = false;
        self.bg_custom_base = None;
        self.bg_custom_pixels = None;
        self.bg_custom_gen = self.bg_custom_gen.wrapping_add(1);
        if self.settings.bg_style == 4 {
            // Back to the default look, pure black.
            self.settings.bg_style = 3;
        }
        self.apply_settings();
        if !self.smoke {
            self.settings.save();
        }
        if !hwnd.is_null() {
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }
    /// Frosted glass: while the panel shows with a blurred translucent style (`blur > 0`, `opacity < 100`),
    /// captures what is behind the notch via the Windows Magnification API (`MagSetWindowFilterList`
    /// excluding Wisp's own `hwnd`, preventing self-capture ghosting while keeping screenshots working),
    /// adapts refresh rate (~30 FPS while pixels behind the notch are changing, relaxing to 4 Hz once
    /// static for 600 ms), pauses captures during resize springs so expand/collapse never stalls, and
    /// reuses the last shot on Blur/Opacity/Style/Aura tweaks. When `blur == 0` (or capture is
    /// unavailable), `paint()` uses native premultiplied per-pixel alpha instead.
    unsafe fn update_backdrop(
        &mut self,
        hwnd: Hwnd,
        resizing: bool,
        in_motion: bool,
        active: bool,
    ) {
        let style = self.settings.bg_style;
        let wanted = !hwnd.is_null()
            && self.fullscreen_mode == FullscreenMode::None
            && bg_theme_reveal(style, self.progress, self.notice_t) > 0.001
            && needs_backdrop_capture(
                self.smoke,
                style,
                self.settings.bg_opacity,
                self.settings.bg_blur,
            );
        use std::sync::atomic::Ordering;
        if !wanted {
            if self.backdrop_has_frame
                || self.backdrop_at.is_some()
                || self.backdrop_active_until.is_some()
                || self.backdrop_params_dirty
            {
                if let Ok(mut b) = self.backdrop.lock() {
                    *b = None;
                }
                self.backdrop_ready.store(false, Ordering::Release);
                self.backdrop_has_frame = false;
                self.backdrop_params_dirty = false;
                self.backdrop_at = None;
                self.backdrop_active_until = None;
            }
            return;
        }
        let Some(worker) = &self.backdrop_worker else {
            return;
        };
        let now = std::time::Instant::now();
        let elapsed_ms = self
            .backdrop_at
            .map(|t| now.saturating_duration_since(t).as_millis() as u64);
        let Some(capture_screen) = backdrop_capture_action(
            self.backdrop_has_frame,
            self.backdrop_params_dirty,
            resizing,
            in_motion,
            active,
            elapsed_ms,
        ) else {
            return;
        };
        if self.backdrop_busy.swap(true, Ordering::AcqRel) {
            return;
        }
        let force_output = !self.backdrop_has_frame;
        let wake_on_ready = !active || self.backdrop_params_dirty || force_output;
        if capture_screen {
            self.backdrop_at = Some(now);
        }
        self.backdrop_params_dirty = false;
        let w = self.stride;
        let h = ((DIB_H * self.scale).ceil() as usize).max(16);
        let x0 = (GetSystemMetrics(0) - w as i32) / 2;
        let y0 = self.px(self.top_y_now());
        let tint = self
            .renderer
            .as_ref()
            .and_then(|r| r.tint())
            .unwrap_or(rgb(210, 210, 215));
        let is_liquid_glass = style == settings::BG_STYLE_LIQUID_GLASS;
        let (color, blur) = (
            style_rgb(style, tint),
            settings::effective_bg_blur(style, self.settings.bg_blur),
        );
        let opacity = self.settings.bg_opacity.clamp(50, 100);
        let alpha = opacity * 255 / 100;
        if worker
            .tx
            .send(BackdropJob {
                exclude_hwnd: hwnd as usize,
                x0,
                y0,
                w,
                h,
                blur,
                color,
                alpha,
                opacity,
                liquid_glass: is_liquid_glass,
                capture_screen,
                force_output,
                wake_on_ready,
            })
            .is_err()
        {
            self.backdrop_busy.store(false, Ordering::Release);
        }
    }
    fn unload_custom_bg_cache(&mut self) {
        if self.bg_custom_exists {
            self.bg_custom_base = None;
            self.bg_custom_pixels = None;
            self.bg_custom_gen = self.bg_custom_gen.wrapping_add(1);
        }
    }
    fn redim_custom_bg(&mut self) {
        if let Some((w, h, base)) = &self.bg_custom_base {
            let dimmed = dim_custom_bg(base, self.settings.bg_opacity);
            self.bg_custom_pixels = Some((*w, *h, dimmed));
        } else if self.bg_custom_exists && self.settings.bg_style == 4 {
            self.reload_custom_bg();
        }
    }
    fn reload_custom_bg(&mut self) {
        let Some(dest) = tasks::data_path("background.png") else {
            return;
        };
        if !dest.exists() {
            return;
        }
        let Some(path_str) = dest.to_str() else {
            return;
        };
        let h = (DIB_H * self.scale).ceil() as usize;
        if let Some(worker) = &self.bg_custom_worker {
            self.bg_custom_gen = self.bg_custom_gen.wrapping_add(1);
            let _ = worker.tx.send(CustomBgJob {
                path: path_str.to_string(),
                copy_to: None,
                target_w: self.stride,
                target_h: h,
                blur: self.settings.bg_blur,
                pos: self.settings.bg_pos,
                generation: self.bg_custom_gen,
                set_style_image: false,
            });
            return;
        }
        if let Some((w, h, base)) = prepare_custom_bg_base(
            path_str,
            self.stride,
            h,
            self.settings.bg_blur,
            self.settings.bg_pos,
        ) {
            let dimmed = dim_custom_bg(&base, self.settings.bg_opacity);
            self.bg_custom_base = Some((w, h, base));
            self.bg_custom_pixels = Some((w, h, dimmed));
        }
    }
    /// Settings that take effect outside the drawing code: motion and backdrop parameters.
    fn apply_settings(&mut self) {
        self.backdrop_params_dirty = true;
        self.reduced_motion =
            self.settings.follow_windows_animations && unsafe { reduced_motion() };
        self.pomo.set_minutes(self.settings.pomo_minutes);
    }
    /// Opens the app that sent the notification on screen, then dismisses it.
    unsafe fn open_notice(&mut self, hwnd: Hwnd) {
        if let Some(notice) = &self.notice {
            if !notice.aumid.is_empty() {
                let target = format!("shell:AppsFolder\\{}", notice.aumid);
                ShellExecuteW(
                    hwnd,
                    wide("open").as_ptr(),
                    wide("explorer.exe").as_ptr(),
                    wide(&target).as_ptr(),
                    std::ptr::null(),
                    1,
                );
            }
        }
        self.notice_until = None;
        self.notice_hover = false;
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
    /// Files carried by the card at `idx` in the current view (a group carries all its files).
    fn drag_paths(&self, idx: usize) -> Vec<String> {
        match self.current_items().get(idx) {
            Some(item) if item.is_group() => item.children.iter().map(|c| c.path.clone()).collect(),
            Some(item) => vec![item.path.clone()],
            None => Vec::new(),
        }
    }
    fn total_items(&self) -> usize {
        self.shelf_items
            .iter()
            .map(|item| {
                if item.is_group() {
                    item.children.len()
                } else {
                    1
                }
            })
            .sum()
    }
    fn current_items(&self) -> &[ShelfItem] {
        if let Some(idx) = self.active_folder {
            if idx < self.shelf_items.len() && self.shelf_items[idx].is_group() {
                return &self.shelf_items[idx].children;
            }
        }
        &self.shelf_items
    }
    fn find_card_at_client_pos(&self, x: f64, y: f64) -> Option<usize> {
        if self.shelf_items.is_empty() || self.active_tab != TAB_SHELF {
            return None;
        }
        if y < CARD_Y || y > CARD_Y + CARD_H {
            return None;
        }
        let count = self.shelf_items.len();
        let card_w = CARD_W;
        let card_spacing = CARD_GAP;
        let total_w = count as f64 * card_w + (count.saturating_sub(1)) as f64 * card_spacing;
        let start_x = if count <= 4 {
            (EXP_W - total_w) / 2.
        } else {
            24. - self.shelf_scroll
        };
        for idx in 0..count {
            let card_x = start_x + idx as f64 * (card_w + card_spacing);
            if x >= card_x && x <= card_x + card_w {
                return Some(idx);
            }
        }
        None
    }
    fn update_ole_drag_hover(&mut self, x: f64, y: f64) {
        if self.active_folder.is_none() {
            self.ole_drag_target = self.find_card_at_client_pos(x, y);
        } else {
            self.ole_drag_target = None;
        }
    }
    fn merge_items(&mut self, source_idx: usize, target_idx: usize) {
        if source_idx == target_idx
            || source_idx >= self.shelf_items.len()
            || target_idx >= self.shelf_items.len()
        {
            return;
        }
        let source_item = self.shelf_items.remove(source_idx);
        let adj_target = if source_idx < target_idx {
            target_idx - 1
        } else {
            target_idx
        };
        if self.shelf_items[adj_target].is_group() {
            if source_item.is_group() {
                self.shelf_items[adj_target]
                    .children
                    .extend(source_item.children);
            } else {
                self.shelf_items[adj_target].children.push(source_item);
            }
            let count = self.shelf_items[adj_target].children.len();
            self.shelf_items[adj_target].size_str = format!("{} items", count);
        } else {
            let target_item = self.shelf_items.remove(adj_target);
            let folder = if source_item.is_group() {
                let mut f = source_item;
                f.children.insert(0, target_item);
                let count = f.children.len();
                f.size_str = format!("{} items", count);
                f
            } else {
                create_folder_item(vec![target_item, source_item])
            };
            self.shelf_items.insert(adj_target, folder);
        }
        if self.shelf_items.len() <= 4 {
            self.shelf_scroll = 0.;
        }
        self.shelf_dirty = true;
        self.shelf_hover = -1;
        self.shelf_remove_hover = -1;
        self.shelf_anim.card_hover.reset();
        self.shelf_anim.rem_hover_t = 0.;
        self.shelf_anim.rem_hover_v = 0.;
    }
    fn remove_folder_child(&mut self, folder_idx: usize, child_idx: usize) {
        if folder_idx >= self.shelf_items.len() || !self.shelf_items[folder_idx].is_group() {
            return;
        }
        if child_idx >= self.shelf_items[folder_idx].children.len() {
            return;
        }
        self.shelf_items[folder_idx].children.remove(child_idx);
        let remaining = self.shelf_items[folder_idx].children.len();
        if remaining == 0 {
            self.shelf_items.remove(folder_idx);
            self.active_folder = None;
            self.shelf_scroll = 0.;
        } else if remaining == 1 {
            let single = self.shelf_items[folder_idx].children.pop().unwrap();
            self.shelf_items[folder_idx] = single;
            self.active_folder = None;
            self.shelf_scroll = 0.;
        } else {
            self.shelf_items[folder_idx].size_str = format!("{} items", remaining);
        }
        self.shelf_dirty = true;
        self.shelf_hover = -1;
        self.shelf_remove_hover = -1;
        self.shelf_anim.card_hover.reset();
        self.shelf_anim.rem_hover_t = 0.;
        self.shelf_anim.rem_hover_v = 0.;
    }
    fn add_shelf_items(&mut self, paths: &[String], hwnd: Hwnd) {
        diagnostics::info(
            "shelf",
            &format!("Add shelf items requested; count={}", paths.len()),
        );
        let mut added = false;
        if let Some(folder_idx) = self.active_folder {
            if folder_idx < self.shelf_items.len() && self.shelf_items[folder_idx].is_group() {
                for path in paths {
                    let trimmed = path.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if !self.shelf_items[folder_idx]
                        .children
                        .iter()
                        .any(|item| item.path.eq_ignore_ascii_case(trimmed))
                    {
                        self.shelf_items[folder_idx]
                            .children
                            .push(create_shelf_item(trimmed));
                        added = true;
                    }
                }
                let count = self.shelf_items[folder_idx].children.len();
                self.shelf_items[folder_idx].size_str = format!("{} items", count);
            }
        } else {
            let mut pt = Point::default();
            unsafe {
                GetCursorPos(&mut pt);
            }
            let mut r = Rect::default();
            unsafe {
                GetWindowRect(hwnd, &mut r);
            }
            let x = (pt.x - r.left) as f64 / self.scale;
            let y = (pt.y - r.top) as f64 / self.scale;
            let target_card = self.find_card_at_client_pos(x, y);

            if let Some(target_idx) = target_card {
                for path in paths {
                    let trimmed = path.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let new_item = create_shelf_item(trimmed);
                    if self.shelf_items[target_idx].is_group() {
                        if !self.shelf_items[target_idx]
                            .children
                            .iter()
                            .any(|item| item.path.eq_ignore_ascii_case(trimmed))
                        {
                            self.shelf_items[target_idx].children.push(new_item);
                            added = true;
                        }
                        let count = self.shelf_items[target_idx].children.len();
                        self.shelf_items[target_idx].size_str = format!("{} items", count);
                    } else {
                        let target_file = self.shelf_items.remove(target_idx);
                        let folder = create_folder_item(vec![target_file, new_item]);
                        self.shelf_items.insert(target_idx, folder);
                        added = true;
                    }
                }
            } else {
                for path in paths {
                    let trimmed = path.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if !self
                        .shelf_items
                        .iter()
                        .any(|item| item.path.eq_ignore_ascii_case(trimmed))
                    {
                        self.shelf_items.push(create_shelf_item(trimmed));
                        added = true;
                    }
                }
            }
        }
        self.ole_drag_target = None;
        if added {
            self.shelf_dirty = true;
        }
        if added || !paths.is_empty() {
            self.active_tab = TAB_SHELF;
            if !self.expanded && self.fullscreen_mode == FullscreenMode::None {
                self.expanded = true;
                unsafe {
                    self.layout(hwnd);
                }
            }
            if self.fullscreen_mode != FullscreenMode::Exclusive {
                unsafe {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
        }
    }
    pub(crate) fn wake_motion(&self) {
        self.pace
            .store(PACE_MOTION, std::sync::atomic::Ordering::Relaxed);
        self.wake.signal();
    }
    unsafe fn layout(&self, hwnd: Hwnd) {
        if self.fullscreen_mode == FullscreenMode::Exclusive {
            return;
        }
        let w = self.px(self.panel_w_now());
        let h = self.px(self.panel_h_now());
        let (after, flags) = layout_zorder(
            self.fullscreen_mode,
            self.modal_dialog_open || self.menu_active,
        );
        SetWindowPos(
            hwnd,
            after,
            (GetSystemMetrics(0) - w) / 2,
            self.px(self.top_y_now()),
            w,
            h,
            flags,
        );
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if !self.drop_target.is_null() {
            unsafe {
                let _ = Box::from_raw(self.drop_target);
            }
            self.drop_target = null_mut();
        }
        self.running
            .store(false, std::sync::atomic::Ordering::Relaxed);
        self.wake.signal();
        self.notify_stop = None;
        self.renderer.take();
        unsafe {
            for font in self.fonts {
                DeleteObject(font);
            }
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
/// Damped spring (zeta < 1 gives Apple's slight settle) integrated in small fixed substeps.
fn spring(pos: &mut f64, vel: &mut f64, target: f64, omega: f64, zeta: f64, dt: f64) -> bool {
    if *pos == target && *vel == 0. {
        return false;
    }
    let dt = dt.min(0.1);
    let steps = ((dt / 0.002).ceil() as usize).max(1);
    let h = dt / steps as f64;
    for _ in 0..steps {
        *vel += (-omega * omega * (*pos - target) - 2. * zeta * omega * *vel) * h;
        *pos += *vel * h;
    }
    if (*pos - target).abs() < 0.0005 && vel.abs() < 0.005 {
        *pos = target;
        *vel = 0.;
    }
    true
}
pub(crate) fn spring_to(
    pos: &mut f64,
    vel: &mut f64,
    target: f64,
    omega: f64,
    zeta: f64,
    reduced_motion: bool,
    dt: f64,
) -> bool {
    if reduced_motion {
        let moving = *pos != target || *vel != 0.;
        *pos = target;
        *vel = 0.;
        moving
    } else {
        spring(pos, vel, target, omega, zeta, dt)
    }
}
/// Reusable gliding/fading hover highlight shared across notch lists, grids, and Settings.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HoverBox {
    pub last: i32,
    pub x: f64,
    pub vx: f64,
    pub y: f64,
    pub vy: f64,
    pub w: f64,
    pub vw: f64,
    pub h: f64,
    pub vh: f64,
    pub a: f64,
    pub va: f64,
}
impl Default for HoverBox {
    fn default() -> Self {
        Self {
            last: -1,
            x: 0.,
            vx: 0.,
            y: 0.,
            vy: 0.,
            w: 0.,
            vw: 0.,
            h: 0.,
            vh: 0.,
            a: 0.,
            va: 0.,
        }
    }
}
impl HoverBox {
    pub fn reset(&mut self) -> bool {
        let had = self.a != 0. || self.va != 0. || self.last != -1;
        *self = Self::default();
        had
    }
    pub fn advance(
        &mut self,
        target: Option<(i32, f64, f64, f64, f64)>,
        anchor: Option<(f64, f64, f64, f64)>,
        reduced_motion: bool,
        dt: f64,
    ) -> bool {
        let mut moving = false;
        let alpha_target = if let Some((id, tx, ty, tw, th)) = target {
            let fresh = self.a < 0.02 || self.w <= 0. || self.h <= 0.;
            if reduced_motion || fresh {
                moving |= self.x != tx
                    || self.y != ty
                    || self.w != tw
                    || self.h != th
                    || self.vx != 0.
                    || self.vy != 0.
                    || self.vw != 0.
                    || self.vh != 0.;
                self.x = tx;
                self.vx = 0.;
                self.y = ty;
                self.vy = 0.;
                self.w = tw;
                self.vw = 0.;
                self.h = th;
                self.vh = 0.;
            } else {
                moving |= spring(&mut self.x, &mut self.vx, tx, 28., 0.86, dt);
                moving |= spring(&mut self.y, &mut self.vy, ty, 28., 0.86, dt);
                moving |= spring(&mut self.w, &mut self.vw, tw, 28., 0.86, dt);
                moving |= spring(&mut self.h, &mut self.vh, th, 28., 0.86, dt);
            }
            self.last = id;
            1.
        } else {
            if self.a > 0.001 {
                if let Some((ax, ay, aw, ah)) = anchor {
                    moving |=
                        spring_to(&mut self.x, &mut self.vx, ax, 28., 0.86, reduced_motion, dt);
                    moving |=
                        spring_to(&mut self.y, &mut self.vy, ay, 28., 0.86, reduced_motion, dt);
                    moving |=
                        spring_to(&mut self.w, &mut self.vw, aw, 28., 0.86, reduced_motion, dt);
                    moving |=
                        spring_to(&mut self.h, &mut self.vh, ah, 28., 0.86, reduced_motion, dt);
                }
            }
            0.
        };
        moving |= spring_to(
            &mut self.a,
            &mut self.va,
            alpha_target,
            24.,
            1.,
            reduced_motion,
            dt,
        );
        if target.is_none() && self.a <= 0.001 && self.va == 0. {
            self.last = -1;
            self.vx = 0.;
            self.vy = 0.;
            self.vw = 0.;
            self.vh = 0.;
        }
        moving
    }
}
/// Spring state for Pomodoro controls (segmented picker, phase color, stepper, Reset/Start).
struct PomoAnim {
    seg_pos: f64,
    seg_vel: f64,
    seg_hover: [f64; 3],
    seg_hover_v: [f64; 3],
    color_t: f64,
    color_v: f64,
    step_t: f64,
    step_v: f64,
    step_hover: [f64; 2],
    step_hover_v: [f64; 2],
    step_press: [f64; 2],
    step_press_v: [f64; 2],
    reset_hover: f64,
    reset_hover_v: f64,
    start_hover: f64,
    start_hover_v: f64,
    run_t: f64,
    run_v: f64,
}
impl Default for PomoAnim {
    fn default() -> Self {
        Self {
            seg_pos: 0.,
            seg_vel: 0.,
            seg_hover: [0.; 3],
            seg_hover_v: [0.; 3],
            color_t: 0.,
            color_v: 0.,
            step_t: 1.,
            step_v: 0.,
            step_hover: [0.; 2],
            step_hover_v: [0.; 2],
            step_press: [0.; 2],
            step_press_v: [0.; 2],
            reset_hover: 0.,
            reset_hover_v: 0.,
            start_hover: 0.,
            start_hover_v: 0.,
            run_t: 0.,
            run_v: 0.,
        }
    }
}
/// Spring state for Now Playing bottom controls (transport, Lyrics toggle, speaker, sliders, Follow).
#[derive(Default)]
struct MusicAnim {
    btn_hover: [f64; 5],
    btn_hover_v: [f64; 5],
    btn_press: [f64; 5],
    btn_press_v: [f64; 5],
    lyrics_btn_t: f64,
    lyrics_btn_v: f64,
    vol_th_t: f64,
    vol_th_v: f64,
    seek_th_t: f64,
    seek_th_v: f64,
    follow_hover: f64,
    follow_hover_v: f64,
}
/// Non-overlapping directional crossfade for Calendar month transitions (`dir`: +1 next, -1 prev).
fn cal_month_mix(t: f64, dir: f64) -> (f64, f64, f64, f64) {
    let t = t.clamp(0., 1.);
    let out_o = (1. - t / 0.42).clamp(0., 1.);
    let out_dx = -dir * 22. * t;
    let in_o = ((t - 0.24) / 0.76).clamp(0., 1.);
    let in_dx = dir * 22. * (1. - t);
    (out_o, out_dx, in_o, in_dx)
}
/// Spring state for Calendar month slide transitions, right-pane hovers, and left-pane agenda motion.
struct CalAnim {
    view_key: (i32, u32),
    from_month: (i32, u32),
    month_t: f64,
    month_v: f64,
    month_dir: f64,
    nav_hover: [f64; 3],
    nav_hover_v: [f64; 3],
    day_hover: HoverBox,
    scroll_pos: f64,
    scroll_vel: f64,
    row_hover: HoverBox,
    del_hover_t: f64,
    del_hover_v: f64,
    input_hover: f64,
    input_hover_v: f64,
    btn_hover: [f64; 5],
    btn_hover_v: [f64; 5],
}
impl CalAnim {
    fn new(year: i32, month: u32) -> Self {
        Self {
            view_key: (year, month),
            from_month: (year, month),
            month_t: 1.,
            month_v: 0.,
            month_dir: 1.,
            nav_hover: [0.; 3],
            nav_hover_v: [0.; 3],
            day_hover: HoverBox::default(),
            scroll_pos: 0.,
            scroll_vel: 0.,
            row_hover: HoverBox::default(),
            del_hover_t: 0.,
            del_hover_v: 0.,
            input_hover: 0.,
            input_hover_v: 0.,
            btn_hover: [0.; 5],
            btn_hover_v: [0.; 5],
        }
    }
}
/// Spring state for To-do scrolling, focus ring, gliding row hover, and checkbox toggles.
#[derive(Default)]
struct TodoAnim {
    scroll_pos: f64,
    scroll_vel: f64,
    focus_t: f64,
    focus_v: f64,
    input_hover: f64,
    input_hover_v: f64,
    row_hover: HoverBox,
    del_hover_t: f64,
    del_hover_v: f64,
    checks: Vec<(f64, f64)>,
}
/// Spring state for File Shelf horizontal scrolling, folder transitions, card hover, and drop zone.
struct ShelfAnim {
    scroll_pos: f64,
    scroll_vel: f64,
    folder_key: Option<usize>,
    folder_t: f64,
    folder_v: f64,
    breadcrumb_hover: f64,
    breadcrumb_hover_v: f64,
    card_hover: HoverBox,
    rem_hover_t: f64,
    rem_hover_v: f64,
    drop_hover: f64,
    drop_hover_v: f64,
}
impl Default for ShelfAnim {
    fn default() -> Self {
        Self {
            scroll_pos: 0.,
            scroll_vel: 0.,
            folder_key: None,
            folder_t: 1.,
            folder_v: 0.,
            breadcrumb_hover: 0.,
            breadcrumb_hover_v: 0.,
            card_hover: HoverBox::default(),
            rem_hover_t: 0.,
            rem_hover_v: 0.,
            drop_hover: 0.,
            drop_hover_v: 0.,
        }
    }
}
/// Spring state for Quick Access search/form focus rings, button hovers, and card hover highlight.
#[derive(Default)]
struct QuickAnim {
    focus_t: f64,
    focus_v: f64,
    search_hover: f64,
    search_hover_v: f64,
    clr_hover: f64,
    clr_hover_v: f64,
    run_hover: f64,
    run_hover_v: f64,
    add_hover: f64,
    add_hover_v: f64,
    form_field_t: f64,
    form_field_v: f64,
    form_field_hover: [f64; 2],
    form_field_hover_v: [f64; 2],
    form_btn_hover: [f64; 3],
    form_btn_hover_v: [f64; 3],
    card_hover: HoverBox,
    del_hover_t: f64,
    del_hover_v: f64,
}
/// Spring state for Notification Center card hover/press and close button tint.
struct NotifAnim {
    card_hover: HoverBox,
    press_idx: i32,
    press_t: f64,
    press_v: f64,
    del_idx: i32,
    del_hover_t: f64,
    del_hover_v: f64,
}
impl Default for NotifAnim {
    fn default() -> Self {
        Self {
            card_hover: HoverBox::default(),
            press_idx: -1,
            press_t: 0.,
            press_v: 0.,
            del_idx: -1,
            del_hover_t: 0.,
            del_hover_v: 0.,
        }
    }
}
impl NotifAnim {
    fn reset_interaction(&mut self) -> bool {
        let had = self.card_hover.reset()
            || self.press_t != 0.
            || self.press_v != 0.
            || self.press_idx != -1
            || self.del_hover_t != 0.
            || self.del_hover_v != 0.
            || self.del_idx != -1;
        self.press_idx = -1;
        self.press_t = 0.;
        self.press_v = 0.;
        self.del_idx = -1;
        self.del_hover_t = 0.;
        self.del_hover_v = 0.;
        had
    }
}
unsafe fn reduced_motion() -> bool {
    let mut enabled = 1i32;
    SystemParametersInfoW(0x1042, 0, (&mut enabled as *mut i32).cast(), 0) != 0 && enabled == 0
}
fn blend_color(c1: u32, c2: u32, t: f64) -> u32 {
    let t = t.clamp(0., 1.);
    let r1 = (c1 & 255) as f64;
    let g1 = ((c1 >> 8) & 255) as f64;
    let b1 = ((c1 >> 16) & 255) as f64;
    let r2 = (c2 & 255) as f64;
    let g2 = ((c2 >> 8) & 255) as f64;
    let b2 = ((c2 >> 16) & 255) as f64;
    let r = (r1 + (r2 - r1) * t).round() as u32;
    let g = (g1 + (g2 - g1) * t).round() as u32;
    let b = (b1 + (b2 - b1) * t).round() as u32;
    rgb(r, g, b)
}
fn create_shelf_item(path_str: &str) -> ShelfItem {
    let meta = std::fs::metadata(path_str).ok();
    create_shelf_item_from_meta(path_str, meta.as_ref())
}
fn create_shelf_item_from_meta(path_str: &str, meta: Option<&std::fs::Metadata>) -> ShelfItem {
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
    let is_dir = meta.map(|m| m.is_dir()).unwrap_or(false);
    let size_str = if is_dir {
        "Folder".to_string()
    } else if let Some(m) = meta {
        let len = m.len();
        if len < 1024 {
            format!("{} B", len)
        } else if len < 1024 * 1024 {
            format!("{:.1} KB", len as f64 / 1024.)
        } else if len < 1024 * 1024 * 1024 {
            format!("{:.1} MB", len as f64 / (1024. * 1024.))
        } else {
            format!("{:.1} GB", len as f64 / (1024. * 1024. * 1024.))
        }
    } else {
        "--".to_string()
    };
    ShelfItem {
        path: path_str.to_string(),
        name,
        ext,
        size_str,
        is_dir,
        children: Vec::new(),
    }
}
/// Starts a standard shell file drag (as Explorer does) for `paths`; blocks until the drop ends.
/// Only copy and link are offered so a drop into Explorer copies instead of moving the file away.
unsafe fn drag_out(hwnd: Hwnd, paths: &[String]) {
    let data = file_data_object(paths);
    if data.is_null() {
        return;
    }
    let mut effect = 0;
    SHDoDragDrop(hwnd, data, null_mut(), 1 | 4, &mut effect);
    ((*(*(data as *mut IDataObject)).lp_vtbl).release)(data);
}
/// Shell data object (CF_HDROP, Shell IDList, …) for files, as Explorer builds for a drag; null on failure.
unsafe fn file_data_object(paths: &[String]) -> *mut c_void {
    let mut pidls: Vec<*mut c_void> = Vec::new();
    for path in paths {
        let mut pidl = null_mut();
        let mut attributes = 0;
        if SHParseDisplayName(
            wide(path).as_ptr(),
            null_mut(),
            &mut pidl,
            0,
            &mut attributes,
        ) >= 0
            && !pidl.is_null()
        {
            pidls.push(pidl);
        }
    }
    // Absolute ID lists are relative to the Desktop, whose ID list is empty (just the terminator);
    // a null folder yields a data object without CF_HDROP that drop targets reject.
    let desktop: [u16; 1] = [0];
    let mut data = null_mut();
    if !pidls.is_empty()
        && SHCreateDataObject(
            desktop.as_ptr().cast(),
            pidls.len() as u32,
            pidls.as_ptr(),
            null_mut(),
            &IID_IDATAOBJECT,
            &mut data,
        ) < 0
    {
        data = null_mut();
    }
    for pidl in pidls {
        ILFree(pidl);
    }
    data
}
/// `shelf.txt`: `F<TAB>path` for a file, `G<TAB>path<TAB>path…` for a folder group.
fn serialize_shelf(items: &[ShelfItem]) -> String {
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
/// Groups of paths in shelf order; a single-path group is a standalone file.
fn parse_shelf(src: &str) -> Vec<Vec<String>> {
    src.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let kind = parts.next()?;
            let paths: Vec<String> = parts
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect();
            match kind {
                "F" if paths.len() == 1 => Some(paths),
                "G" if !paths.is_empty() => Some(paths),
                _ => None,
            }
        })
        .collect()
}
/// Restores the saved shelf, dropping files that no longer exist (a group of one becomes a file).
fn load_shelf() -> Vec<ShelfItem> {
    let Some(src) = tasks::data_path("shelf.txt").and_then(|p| crate::diagnostics::read_text(p))
    else {
        return Vec::new();
    };
    parse_shelf(&src)
        .into_iter()
        .filter_map(|paths| {
            let mut alive: Vec<ShelfItem> = paths
                .iter()
                .filter_map(|p| {
                    let meta = std::fs::metadata(p).ok()?;
                    Some(create_shelf_item_from_meta(p, Some(&meta)))
                })
                .collect();
            match alive.len() {
                0 => None,
                1 => alive.pop(),
                _ => Some(create_folder_item(alive)),
            }
        })
        .collect()
}
/// Lowercased basenames of every file currently referenced on the shelf (standalone and in folders).
fn collect_shelf_filenames(items: &[ShelfItem]) -> std::collections::HashSet<String> {
    let mut names = std::collections::HashSet::new();
    let mut record = |path: &str| {
        if let Some(name) = std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
        {
            names.insert(name.to_ascii_lowercase());
        }
    };
    for item in items {
        if item.is_group() {
            for child in &item.children {
                record(&child.path);
            }
        } else {
            record(&item.path);
        }
    }
    names
}
fn is_entry_stale(
    meta: &std::fs::Metadata,
    now: std::time::SystemTime,
    max_age: std::time::Duration,
) -> bool {
    meta.modified()
        .ok()
        .and_then(|m| now.duration_since(m).ok())
        .is_some_and(|age| age >= max_age)
}
/// Removes leftover staging folders/files in `%APPDATA%\Wisp\updates` older than `max_age`.
fn prune_stale_updates_dir(
    dir: &std::path::Path,
    now: std::time::SystemTime,
    max_age: std::time::Duration,
) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !is_entry_stale(&meta, now, max_age) {
            continue;
        }
        let path = entry.path();
        let ok = if meta.is_dir() {
            std::fs::remove_dir_all(&path).is_ok()
        } else {
            std::fs::remove_file(&path).is_ok()
        };
        if ok {
            removed += 1;
        }
    }
    removed
}
/// Removes unreferenced downloaded browser images in `%APPDATA%\Wisp\web-images` older than `max_age`.
fn prune_orphaned_web_images(
    dir: &std::path::Path,
    referenced_names: &std::collections::HashSet<String>,
    now: std::time::SystemTime,
    max_age: std::time::Duration,
) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() || !is_entry_stale(&meta, now, max_age) {
            continue;
        }
        let path = entry.path();
        let kept = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| referenced_names.contains(&n.to_ascii_lowercase()));
        if !kept && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}
/// Best-effort off-thread startup housekeeping: removes expired `#notfound` lyrics markers,
/// leftover updater staging directories (>24 h), and orphaned browser-drop images (>24 h).
fn run_startup_cleanup(referenced_shelf_names: &std::collections::HashSet<String>) {
    const STALE_AGE: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);
    let now = std::time::SystemTime::now();
    lyrics::prune_expired_cache();
    if let Some(updates_dir) = tasks::data_path("updates") {
        let _ = prune_stale_updates_dir(&updates_dir, now, STALE_AGE);
    }
    if let Some(web_dir) = tasks::data_path("web-images") {
        let _ = prune_orphaned_web_images(&web_dir, referenced_shelf_names, now, STALE_AGE);
    }
}
fn create_folder_item(children: Vec<ShelfItem>) -> ShelfItem {
    let count = children.len();
    ShelfItem {
        path: String::new(),
        name: "Folder".to_string(),
        ext: String::new(),
        size_str: format!("{} items", count),
        is_dir: true,
        children,
    }
}
fn classify_file(item: &ShelfItem) -> FileKind {
    if item.is_group() || item.is_dir {
        return FileKind::Folder;
    }
    match item.ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tiff" => FileKind::Image,
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "wma" => FileKind::Audio,
        "rs" | "js" | "ts" | "jsx" | "tsx" | "py" | "c" | "cpp" | "h" | "hpp" | "cs" | "go"
        | "html" | "css" | "json" | "toml" | "yaml" | "xml" | "sh" | "bat" | "ps1" | "sql" => {
            FileKind::Code
        }
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" => FileKind::Archive,
        "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "xls" | "xlsx" | "ppt" | "pptx" | "csv" => {
            FileKind::Document
        }
        _ => FileKind::Generic,
    }
}
fn file_kind_color(kind: FileKind) -> u32 {
    match kind {
        FileKind::Folder => rgb(98, 168, 240),
        FileKind::Image => rgb(255, 55, 95),
        FileKind::Audio => rgb(255, 69, 58),
        FileKind::Code => rgb(191, 90, 242),
        FileKind::Archive => rgb(142, 142, 147),
        FileKind::Document => BLUE,
        FileKind::Generic => rgb(142, 142, 147),
    }
}
fn truncate_filename(name: &str, max_chars: usize) -> String {
    let char_count = name.chars().count();
    if char_count <= max_chars {
        return name.to_string();
    }
    if let Some(dot_idx) = name.rfind('.') {
        if dot_idx > 0 && dot_idx < name.len() - 1 {
            let ext = &name[dot_idx..];
            let base = &name[..dot_idx];
            let ext_len = ext.chars().count();
            if ext_len < max_chars.saturating_sub(4) {
                let keep_base = max_chars.saturating_sub(3 + ext_len);
                let truncated_base: String = base.chars().take(keep_base).collect();
                return format!("{}...{}", truncated_base, ext);
            }
        }
    }
    let keep = max_chars.saturating_sub(3);
    let truncated: String = name.chars().take(keep).collect();
    format!("{}...", truncated)
}
unsafe fn open_file(path: &str) {
    ShellExecuteW(
        null_mut(),
        wide("open").as_ptr(),
        wide(path).as_ptr(),
        null_mut(),
        null_mut(),
        1,
    );
}
unsafe fn open_in_explorer(path: &str) {
    let param = wide(&format!("/select,\"{}\"", path));
    ShellExecuteW(
        null_mut(),
        wide("open").as_ptr(),
        wide("explorer.exe").as_ptr(),
        param.as_ptr(),
        null_mut(),
        1,
    );
}
unsafe fn launch_app(cmd: &str) {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return;
    }
    if trimmed.contains("://") || trimmed.starts_with("ms-") {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(trimmed).as_ptr(),
            null_mut(),
            null_mut(),
            1,
        );
        return;
    }
    if std::path::Path::new(trimmed).exists() {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(trimmed).as_ptr(),
            null_mut(),
            null_mut(),
            1,
        );
        return;
    }
    let (exe, args) = if let Some((first, rest)) = trimmed.split_once(' ') {
        (first, rest)
    } else {
        (trimmed, "")
    };
    let w_exe = wide(exe);
    let w_args = if args.is_empty() {
        Vec::new()
    } else {
        wide(args)
    };
    let args_ptr = if args.is_empty() {
        null_mut()
    } else {
        w_args.as_ptr()
    };
    let res = ShellExecuteW(
        null_mut(),
        wide("open").as_ptr(),
        w_exe.as_ptr(),
        args_ptr,
        null_mut(),
        1,
    );
    if (res as usize) <= 32 {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .spawn();
    }
}
unsafe fn open_file_dialog(hwnd: Hwnd) -> Vec<String> {
    let mut buffer = vec![0u16; 8192];
    let filter = wide("All Files (*.*)\0*.*\0");
    let title = wide("Add File to Shelf");
    let mut ofn: OpenFileNameW = std::mem::zeroed();
    ofn.struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
    ofn.hwnd_owner = hwnd;
    ofn.filter = filter.as_ptr();
    ofn.file = buffer.as_mut_ptr();
    ofn.max_file = buffer.len() as u32;
    ofn.title = title.as_ptr();
    ofn.flags = 0x00080000 | 0x00001000 | 0x00000200;
    if GetOpenFileNameW(&mut ofn) != 0 {
        let mut strings = Vec::new();
        let mut start = 0;
        for i in 0..buffer.len() {
            if buffer[i] == 0 {
                if i > start {
                    strings.push(String::from_utf16_lossy(&buffer[start..i]));
                }
                start = i + 1;
                if i + 1 < buffer.len() && buffer[i + 1] == 0 {
                    break;
                }
            }
        }
        if strings.len() == 1 {
            return strings;
        } else if strings.len() > 1 {
            let dir = &strings[0];
            let mut paths = Vec::new();
            for file_name in &strings[1..] {
                let full = std::path::Path::new(dir).join(file_name);
                paths.push(full.to_string_lossy().to_string());
            }
            return paths;
        }
    }
    Vec::new()
}
unsafe fn open_image_dialog(hwnd: Hwnd) -> Option<String> {
    let mut buffer = vec![0u16; 1024];
    let filter = wide("Image Files (*.png;*.jpg;*.jpeg;*.bmp;*.webp)\0*.png;*.jpg;*.jpeg;*.bmp;*.webp\0All Files (*.*)\0*.*\0");
    let title = wide("Choose Background Image");
    let mut ofn: OpenFileNameW = std::mem::zeroed();
    ofn.struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
    ofn.hwnd_owner = hwnd;
    ofn.filter = filter.as_ptr();
    ofn.file = buffer.as_mut_ptr();
    ofn.max_file = buffer.len() as u32;
    ofn.title = title.as_ptr();
    ofn.flags = 0x00080000 | 0x00001000 | 0x00000800;
    if GetOpenFileNameW(&mut ofn) != 0 {
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(0);
        if len > 0 {
            return Some(String::from_utf16_lossy(&buffer[..len]));
        }
    }
    None
}
unsafe fn open_quick_browse_dialog(hwnd: Hwnd) -> Option<String> {
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;
    const OFN_NODEREFERENCELINKS: u32 = 0x0010_0000;
    let mut buffer = vec![0u16; 1024];
    let filter = wide(
        "Apps & Shortcuts (*.exe;*.lnk;*.bat;*.cmd;*.msc)\0*.exe;*.lnk;*.bat;*.cmd;*.msc\0All Files (*.*)\0*.*\0",
    );
    let title = wide("Browse for App or File");
    let mut ofn: OpenFileNameW = std::mem::zeroed();
    ofn.struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
    ofn.hwnd_owner = hwnd;
    ofn.filter = filter.as_ptr();
    ofn.file = buffer.as_mut_ptr();
    ofn.max_file = buffer.len() as u32;
    ofn.title = title.as_ptr();
    ofn.flags = OFN_EXPLORER
        | OFN_FILEMUSTEXIST
        | OFN_PATHMUSTEXIST
        | OFN_NODEREFERENCELINKS
        | OFN_NOCHANGEDIR;
    if GetOpenFileNameW(&mut ofn) != 0 {
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(0);
        if len > 0 {
            return Some(String::from_utf16_lossy(&buffer[..len]));
        }
    }
    None
}
/// Background colour of a style: Frost dark glass, Aura tinted by the artwork, Slate charcoal,
/// OLED black (also the fallback for Image).
fn style_rgb(style: u32, tint: u32) -> (u32, u32, u32) {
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
const BACKDROP_ACTIVE_MS: u64 = 28;
const BACKDROP_MOTION_MS: u64 = 66;
const BACKDROP_IDLE_MS: u64 = 250;
const BACKDROP_ACTIVE_HOLD_MS: u64 = 600;
const MW_FILTERMODE_EXCLUDE: u32 = 0;

#[repr(C)]
#[derive(Clone, Copy)]
struct MagImageHeader {
    width: u32,
    height: u32,
    #[allow(dead_code)]
    format: Guid,
    stride: u32,
    offset: u32,
    cb_size: usize,
}

type MagImageScalingCallback = Option<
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

struct MagApi {
    init: unsafe extern "system" fn() -> i32,
    uninit: unsafe extern "system" fn() -> i32,
    set_source: unsafe extern "system" fn(Hwnd, Rect) -> i32,
    set_filter_list: unsafe extern "system" fn(Hwnd, u32, i32, *mut Hwnd) -> i32,
    set_scaling_callback: unsafe extern "system" fn(Hwnd, MagImageScalingCallback) -> i32,
}

impl MagApi {
    unsafe fn load() -> Option<Self> {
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
fn copy_mag_frame(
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

struct MagCaptureCtx {
    out: Vec<u32>,
    w: usize,
    h: usize,
    got_frame: bool,
}

thread_local! {
    static MAG_CAPTURE_CTX: std::cell::Cell<*mut MagCaptureCtx> = const { std::cell::Cell::new(null_mut()) };
}

struct MagCtxGuard;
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
struct MagnifierGrabber {
    api: Option<MagApi>,
    initialized: bool,
    failed: bool,
    host_hwnd: Hwnd,
    mag_hwnd: Hwnd,
    w: i32,
    h: i32,
    excluded: Hwnd,
    ctx: MagCaptureCtx,
}

impl MagnifierGrabber {
    fn new() -> Self {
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
    unsafe fn fail_and_cleanup(&mut self, reason: &str) {
        self.failed = true;
        diagnostics::info(
            "backdrop",
            &format!("{reason}; using native translucent backdrop"),
        );
        self.cleanup();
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
        self.w = 0;
        self.h = 0;
    }
    unsafe fn grab(&mut self, area: Rect, exclude_hwnd: Hwnd) -> Option<&[u32]> {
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

/// Visual theme reveal (`0.0..=1.0`): fades in as the panel opens (`progress`) and—for
/// Liquid Glass—also while a notification toast is popped open (`notice_t`), while keeping the
/// idle collapsed notch pure black.
fn bg_theme_reveal(bg_style: u32, progress: f64, notice_t: f64) -> f64 {
    let p = progress.clamp(0., 1.);
    if bg_style == settings::BG_STYLE_LIQUID_GLASS {
        p.max(notice_t.clamp(0., 1.))
    } else {
        p
    }
}

/// Desktop glass styles below full opacity use the real backdrop when capture is available.
fn needs_backdrop_capture(smoke: bool, bg_style: u32, bg_opacity: u32, bg_blur: u32) -> bool {
    !smoke
        && settings::is_desktop_glass_style(bg_style)
        && bg_opacity < 100
        && settings::effective_bg_blur(bg_style, bg_blur) > 0
}

/// Premultiplied BGRA pixel for native DWM translucency while frosted capture is warming up or unavailable.
/// Closed notch (`progress = 0`) stays opaque pure black (`0xff00_0000`) and smoothly fades in both
/// style tint and translucency.
fn translucent_bg_pixel(bg_rgb: (u32, u32, u32), opacity: u32, progress: f64) -> u32 {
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
fn backdrop_capture_action(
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

fn backdrop_capture_origin_changed(last_y0: i32, y0: i32) -> bool {
    last_y0 != y0
}

struct BackdropFrame {
    w: usize,
    h: usize,
    glass: Vec<u32>,
    /// Pre-softened, rim-tone-mapped full-res capture for Liquid Glass optical edge refraction.
    /// `None` for Frost/Aura/Slate so other themes pay zero extra memory or CPU cost.
    rim_raw: Option<Vec<u32>>,
}

type FrostKey = (usize, usize, u32, (u32, u32, u32), u32, bool, u32);

/// Clears stale cached capture and published backdrop after a failed screen capture attempt.
/// Returns `true` if a previously published frame was dropped and the UI should repaint the fallback.
fn clear_stale_backdrop(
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

struct BackdropJob {
    exclude_hwnd: usize,
    x0: i32,
    y0: i32,
    w: usize,
    h: usize,
    blur: u32,
    color: (u32, u32, u32),
    alpha: u32,
    opacity: u32,
    liquid_glass: bool,
    capture_screen: bool,
    force_output: bool,
    wake_on_ready: bool,
}
struct BackdropWorker {
    tx: std::sync::mpsc::Sender<BackdropJob>,
}
impl BackdropWorker {
    fn start(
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
                let mut scratch_rim_tmp: Vec<u32> = Vec::new();
                let mut scratch_rim_raw: Vec<u32> = Vec::new();
                let mut scratch_small: Vec<[f32; 3]> = Vec::new();
                let mut scratch_line: Vec<[f32; 3]> = Vec::new();
                let mut scratch_x_lut: Vec<(usize, usize, f32)> = Vec::new();
                let mut logged_no_frame = false;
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
                    let mut shot_changed = false;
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
                            if origin_changed || last_dims != dims || last_shot.as_slice() != shot {
                                last_shot.clear();
                                last_shot.extend_from_slice(shot);
                                last_dims = dims;
                                last_y0 = job.y0;
                                shot_changed = true;
                            }
                        } else {
                            if !grabber.failed && !logged_no_frame {
                                logged_no_frame = true;
                                diagnostics::info(
                                    "backdrop",
                                    "Magnifier capture returned no frame; using native translucent backdrop",
                                );
                            }
                            if clear_stale_backdrop(
                                &mut last_shot,
                                &mut last_dims,
                                &mut last_y0,
                                &mut last_frost_key,
                                &out,
                            ) {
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
                        if job.liquid_glass {
                            frost_liquid_glass_into(
                                &last_shot,
                                job.w,
                                job.h,
                                job.blur,
                                job.opacity,
                                &mut scratch_glass,
                                &mut scratch_small,
                                &mut scratch_line,
                                &mut scratch_x_lut,
                            );
                            liquid_glass::prepare_rim_backdrop_into(
                                &last_shot,
                                job.w,
                                job.h,
                                job.opacity,
                                &mut scratch_rim_tmp,
                                &mut scratch_rim_raw,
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
                        let mut changed = false;
                        if let Ok(mut b) = out.lock() {
                            match b.as_mut() {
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
/// Liquid Glass crystal interior body from a screen capture `src` (w×h): blurs at half resolution
/// (much clearer than Frost/Slate's quarter-res cloud blur so shapes & colors remain alive through
/// the glass) and applies unified vibrancy + luminance-adaptive dark glass scrim. Reuses
/// caller-owned scratch buffers with zero steady-state heap allocations.
#[allow(clippy::too_many_arguments)]
fn frost_liquid_glass_into(
    src: &[u32],
    w: usize,
    h: usize,
    blur: u32,
    opacity: u32,
    out: &mut Vec<u32>,
    small: &mut Vec<[f32; 3]>,
    line: &mut Vec<[f32; 3]>,
    x_lut: &mut Vec<(usize, usize, f32)>,
) {
    let n = w * h;
    if opacity >= 100 {
        out.clear();
        out.resize(n, 0xff10_1217);
        return;
    }
    let radius = liquid_glass::liquid_glass_half_blur_radius(blur);
    if radius == 0 || w < 4 || h < 4 {
        out.clear();
        out.reserve(src.len());
        out.extend(src.iter().map(|&p| {
            let [r, g, b] = liquid_glass::tone_map_body(
                [
                    ((p >> 16) & 255) as f32,
                    ((p >> 8) & 255) as f32,
                    (p & 255) as f32,
                ],
                opacity,
            );
            0xff00_0000
                | (((r + 0.5) as u32).min(255) << 16)
                | (((g + 0.5) as u32).min(255) << 8)
                | ((b + 0.5) as u32).min(255)
        }));
        return;
    }
    let (sw, sh) = (w / 2, h / 2);
    small.resize(sw * sh, [0f32; 3]);
    for y in 0..sh {
        let row0 = &src[y * 2 * w..y * 2 * w + w];
        let row1 = &src[(y * 2 + 1) * w..(y * 2 + 1) * w + w];
        let dst = &mut small[y * sw..y * sw + sw];
        for x in 0..sw {
            let sx = x * 2;
            let (a, b, c, d) = (row0[sx], row0[sx + 1], row1[sx], row1[sx + 1]);
            let r = ((a >> 16) & 255) + ((b >> 16) & 255) + ((c >> 16) & 255) + ((d >> 16) & 255);
            let g = ((a >> 8) & 255) + ((b >> 8) & 255) + ((c >> 8) & 255) + ((d >> 8) & 255);
            let bl = (a & 255) + (b & 255) + (c & 255) + (d & 255);
            dst[x] = [r as f32 * 0.25, g as f32 * 0.25, bl as f32 * 0.25];
        }
    }
    let passes = if blur <= 5 { 1 } else { 2 };
    line.resize(sw.max(sh), [0f32; 3]);
    for _ in 0..passes {
        box_blur(small, sw, sh, radius, line);
    }
    for px in small.iter_mut() {
        *px = liquid_glass::tone_map_body(*px, opacity);
    }
    let axis = |v: usize, n: usize| {
        let f = ((v as f32 + 0.5) * 0.5 - 0.5).clamp(0., (n - 1) as f32);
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
/// Frosted glass from a screen capture `src` (w×h) written into caller-owned scratch buffers:
/// blurred by `blur` px on a quarter-size copy (~1/16 the cost), with `tint` overlaid at `alpha`
/// (0..=255). Reuses all buffers across frames so 30 FPS refreshes allocate zero heap memory.
#[allow(clippy::too_many_arguments)]
fn frost_into(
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
fn frost(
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
fn box_blur(buf: &mut [[f32; 3]], w: usize, h: usize, r: usize, line: &mut [[f32; 3]]) {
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
struct CustomBgJob {
    path: String,
    copy_to: Option<std::path::PathBuf>,
    target_w: usize,
    target_h: usize,
    blur: u32,
    pos: u32,
    generation: u64,
    set_style_image: bool,
}
struct CustomBgResult {
    generation: u64,
    set_style_image: bool,
    base: Option<(usize, usize, Vec<u32>)>,
}
struct CustomBgWorker {
    tx: std::sync::mpsc::Sender<CustomBgJob>,
    rx: std::sync::mpsc::Receiver<CustomBgResult>,
}
impl CustomBgWorker {
    fn start(wake: std::sync::Arc<WakeEvent>) -> Self {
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
fn prepare_custom_bg_base(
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
fn dim_custom_bg(base: &[u32], opacity: u32) -> Vec<u32> {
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
fn prepare_custom_bg(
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
/// Rendered text, kept as tight-cropped 8-bit coverage masks. GDI text with SF Pro costs ~100 µs
/// a string, which dominated every frame; a cached mask blends in a few µs. Keyed by font, flags,
/// box size and text with zero-allocation borrowed lookup, a persistent scratch DIB, and a byte-
/// budgeted LRU evictor so HiDPI memory stays compact without cache-clear cliffs.
const TEXT_CACHE_MAX_ENTRIES: usize = 512;
const TEXT_CACHE_MAX_BYTES: usize = 4 * 1024 * 1024;

trait TextKeyLike {
    fn key_parts(&self) -> (usize, u32, i32, i32, &[u16]);
}
impl PartialEq for dyn TextKeyLike + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.key_parts() == other.key_parts()
    }
}
impl Eq for dyn TextKeyLike + '_ {}
impl std::hash::Hash for dyn TextKeyLike + '_ {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key_parts().hash(state);
    }
}
struct TextKey {
    font: usize,
    flags: u32,
    w: i32,
    h: i32,
    text: Box<[u16]>,
}
impl TextKeyLike for TextKey {
    fn key_parts(&self) -> (usize, u32, i32, i32, &[u16]) {
        (self.font, self.flags, self.w, self.h, &self.text)
    }
}
impl PartialEq for TextKey {
    fn eq(&self, other: &Self) -> bool {
        self.key_parts() == other.key_parts()
    }
}
impl Eq for TextKey {}
impl std::hash::Hash for TextKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key_parts().hash(state);
    }
}
impl<'a> std::borrow::Borrow<dyn TextKeyLike + 'a> for TextKey {
    fn borrow(&self) -> &(dyn TextKeyLike + 'a) {
        self
    }
}
struct TextKeyRef<'a> {
    font: usize,
    flags: u32,
    w: i32,
    h: i32,
    text: &'a [u16],
}
impl TextKeyLike for TextKeyRef<'_> {
    fn key_parts(&self) -> (usize, u32, i32, i32, &[u16]) {
        (self.font, self.flags, self.w, self.h, self.text)
    }
}
struct TextMask {
    ink_x: i32,
    ink_y: i32,
    ink_w: i32,
    ink_h: i32,
    bytes: Vec<u8>,
    used: u32,
}
/// Crops a white-on-black GDI DIB region `(0..w, 0..h)` to its tight non-zero ink bounding box.
fn crop_ink_box(pixels: &[u32], stride: usize, w: i32, h: i32, used: u32) -> TextMask {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, -1i32, -1i32);
    for y in 0..h {
        let row = &pixels[y as usize * stride..y as usize * stride + w as usize];
        for (x, &p) in row.iter().enumerate() {
            if (p & 0x00ff_ffff) != 0 {
                let xi = x as i32;
                min_x = min_x.min(xi);
                max_x = max_x.max(xi);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if max_x < min_x || max_y < min_y {
        return TextMask {
            ink_x: 0,
            ink_y: 0,
            ink_w: 0,
            ink_h: 0,
            bytes: Vec::new(),
            used,
        };
    }
    let ink_w = max_x - min_x + 1;
    let ink_h = max_y - min_y + 1;
    let mut bytes = Vec::with_capacity((ink_w * ink_h) as usize);
    for y in min_y..=max_y {
        let row = &pixels[y as usize * stride..];
        for x in min_x..=max_x {
            let p = row[x as usize];
            bytes.push(((p >> 16) & 255).max((p >> 8) & 255).max(p & 255) as u8);
        }
    }
    TextMask {
        ink_x: min_x,
        ink_y: min_y,
        ink_w,
        ink_h,
        bytes,
        used,
    }
}
/// Persistent scratch DC and 32-bit DIB reused across `TextCache` misses (grows lazily).
struct TextScratch {
    dc: Handle,
    bitmap: Handle,
    original: Handle,
    bits: *mut u32,
    w: i32,
    h: i32,
}
impl Default for TextScratch {
    fn default() -> Self {
        Self {
            dc: null_mut(),
            bitmap: null_mut(),
            original: null_mut(),
            bits: null_mut(),
            w: 0,
            h: 0,
        }
    }
}
impl TextScratch {
    unsafe fn reset_surface(&mut self) {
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
    unsafe fn ensure(&mut self, w: i32, h: i32) -> bool {
        if self.dc.is_null() {
            self.dc = CreateCompatibleDC(null_mut());
            if self.dc.is_null() {
                return false;
            }
            SetBkMode(self.dc, 1);
            SetTextColor(self.dc, 0xffffff);
        }
        if !self.bitmap.is_null() && !self.bits.is_null() && self.w >= w && self.h >= h {
            return true;
        }
        let next_w = self.w.max(w).max(256);
        let next_h = self.h.max(h).max(64);
        self.reset_surface();
        let info = BitmapInfo {
            size: 40,
            width: next_w,
            height: -next_h,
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
            return false;
        }
        self.original = SelectObject(self.dc, bitmap);
        self.bitmap = bitmap;
        self.bits = raw as *mut u32;
        self.w = next_w;
        self.h = next_h;
        true
    }
    /// White-on-black rendering of one text box into the persistent scratch DIB, cropped to ink.
    unsafe fn render_mask(
        &mut self,
        font: Handle,
        text: &[u16],
        w: i32,
        h: i32,
        flags: u32,
        used: u32,
    ) -> TextMask {
        if !self.ensure(w, h) {
            return TextMask {
                ink_x: 0,
                ink_y: 0,
                ink_w: 0,
                ink_h: 0,
                bytes: Vec::new(),
                used,
            };
        }
        let stride = self.w as usize;
        for row in 0..h as usize {
            std::slice::from_raw_parts_mut(self.bits.add(row * stride), w as usize).fill(0);
        }
        let old_font = SelectObject(self.dc, font);
        IntersectClipRect(self.dc, 0, 0, w, h);
        let mut box_rect = Rect {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        DrawTextW(
            self.dc,
            text.as_ptr(),
            text.len() as i32,
            &mut box_rect,
            flags,
        );
        SelectClipRgn(self.dc, null_mut());
        SelectObject(self.dc, old_font);
        GdiFlush();
        let pixels = std::slice::from_raw_parts(self.bits as *const u32, stride * h as usize);
        crop_ink_box(pixels, stride, w, h, used)
    }
}
impl Drop for TextScratch {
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
#[derive(Default)]
struct TextCache {
    masks: std::collections::HashMap<TextKey, TextMask>,
    total_bytes: usize,
    scratch: TextScratch,
}
impl TextCache {
    fn evict_if_needed(&mut self, incoming_bytes: usize, ticks: u32) {
        if self.masks.len() < TEXT_CACHE_MAX_ENTRIES
            && self.total_bytes + incoming_bytes <= TEXT_CACHE_MAX_BYTES
        {
            return;
        }
        // Pass 1: drop entries unused for ~300 ticks.
        self.masks.retain(|_, m| ticks.wrapping_sub(m.used) < 300);
        self.total_bytes = self.masks.values().map(|m| m.bytes.len()).sum();
        if self.masks.len() < TEXT_CACHE_MAX_ENTRIES
            && self.total_bytes + incoming_bytes <= TEXT_CACHE_MAX_BYTES
        {
            return;
        }
        // Pass 2: evict the older half by recency instead of wiping the entire cache at once.
        let mut ages: Vec<u32> = self
            .masks
            .values()
            .map(|m| ticks.wrapping_sub(m.used))
            .collect();
        if !ages.is_empty() {
            let mid = ages.len() / 2;
            let (_, median, _) = ages.select_nth_unstable(mid);
            let cutoff = *median;
            self.masks
                .retain(|_, m| ticks.wrapping_sub(m.used) < cutoff);
            self.total_bytes = self.masks.values().map(|m| m.bytes.len()).sum();
        }
        if self.masks.len() >= TEXT_CACHE_MAX_ENTRIES
            || self.total_bytes + incoming_bytes > TEXT_CACHE_MAX_BYTES
        {
            self.masks.clear();
            self.total_bytes = 0;
        }
    }
}
/// Draws `text` like `DrawTextW(dc, text, rect, flags)` with the DC's current font and text color,
/// honoring the DC's clip box, into an arbitrary premultiplied BGRA surface using a cached grayscale mask.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn cached_text_into(
    dc: Handle,
    pixels: *mut u32,
    stride: usize,
    height: i32,
    text_cache: &std::cell::RefCell<TextCache>,
    ticks: u32,
    text: &[u16],
    rect: Rect,
    flags: u32,
) {
    cached_text_alpha_into(
        dc, pixels, stride, height, text_cache, ticks, text, rect, flags, 1.0,
    );
}
#[allow(clippy::too_many_arguments)]
unsafe fn cached_text_alpha_into(
    dc: Handle,
    pixels: *mut u32,
    stride: usize,
    height: i32,
    text_cache: &std::cell::RefCell<TextCache>,
    ticks: u32,
    text: &[u16],
    rect: Rect,
    flags: u32,
    opacity: f64,
) {
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if text.is_empty() || w <= 0 || h <= 0 || w > 4096 || h > 2048 || opacity <= 0.001 {
        return;
    }
    let mut clip = Rect::default();
    if GetClipBox(dc, &mut clip) <= 1
        || rect.right <= clip.left
        || rect.left >= clip.right
        || rect.bottom <= clip.top
        || rect.top >= clip.bottom
    {
        return;
    }
    let font = GetCurrentObject(dc, 6);
    let color = GetTextColor(dc);
    let mut cache_guard = text_cache.borrow_mut();
    let cache = &mut *cache_guard;
    let query = TextKeyRef {
        font: font as usize,
        flags,
        w,
        h,
        text,
    };
    if let Some(entry) = cache.masks.get_mut(&query as &dyn TextKeyLike) {
        entry.used = ticks;
        if entry.ink_w > 0 && entry.ink_h > 0 {
            let ink_rect = Rect {
                left: rect.left + entry.ink_x,
                top: rect.top + entry.ink_y,
                right: rect.left + entry.ink_x + entry.ink_w,
                bottom: rect.top + entry.ink_y + entry.ink_h,
            };
            blend_mask_alpha_into(
                pixels,
                stride,
                height,
                &entry.bytes,
                entry.ink_w,
                ink_rect,
                clip,
                color,
                opacity,
            );
        }
        return;
    }
    let mask = cache.scratch.render_mask(font, text, w, h, flags, ticks);
    cache.evict_if_needed(mask.bytes.len(), ticks);
    cache.total_bytes += mask.bytes.len();
    let key = TextKey {
        font: font as usize,
        flags,
        w,
        h,
        text: text.to_vec().into_boxed_slice(),
    };
    if mask.ink_w > 0 && mask.ink_h > 0 {
        let ink_rect = Rect {
            left: rect.left + mask.ink_x,
            top: rect.top + mask.ink_y,
            right: rect.left + mask.ink_x + mask.ink_w,
            bottom: rect.top + mask.ink_y + mask.ink_h,
        };
        blend_mask_alpha_into(
            pixels,
            stride,
            height,
            &mask.bytes,
            mask.ink_w,
            ink_rect,
            clip,
            color,
            opacity,
        );
    }
    cache.masks.insert(key, mask);
}
/// Draws `text` like `DrawTextW(dc, text, rect, flags)` with the DC's current font and text color,
/// honoring the DC's clip box, alpha-blended at `opacity` from a cached grayscale mask.
unsafe fn cached_text(dc: Handle, s: &State, text: &[u16], rect: Rect, flags: u32, opacity: f64) {
    cached_text_alpha_into(
        dc,
        s.pixels,
        s.stride,
        (DIB_H * s.scale).ceil() as i32,
        &s.text_cache,
        s.ticks,
        text,
        rect,
        flags,
        opacity,
    );
}
/// Blends a coverage mask (row length `w`, placed at `rect`) into `pixels` in `color` at `opacity`, within `clip`.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn blend_mask_alpha_into(
    pixels: *mut u32,
    stride: usize,
    height: i32,
    mask: &[u8],
    w: i32,
    rect: Rect,
    clip: Rect,
    color: u32,
    opacity: f64,
) {
    if !opacity.is_finite() {
        return;
    }
    let alpha = (opacity.clamp(0., 1.) * 255.).round() as u32;
    if alpha == 0 {
        return;
    }
    let (x0, x1) = (
        rect.left.max(clip.left).max(0),
        rect.right.min(clip.right).min(stride as i32),
    );
    let (y0, y1) = (
        rect.top.max(clip.top).max(0),
        rect.bottom.min(clip.bottom).min(height),
    );
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let (r, g, b) = (color & 255, (color >> 8) & 255, (color >> 16) & 255);
    for y in y0..y1 {
        let row = std::slice::from_raw_parts_mut(pixels.add(y as usize * stride), x1 as usize);
        let src = &mask[((y - rect.top) * w) as usize..];
        for x in x0..x1 {
            let mut c = src[(x - rect.left) as usize] as u32;
            if c == 0 {
                continue;
            }
            if alpha < 255 {
                c = (c * alpha + 127) / 255;
                if c == 0 {
                    continue;
                }
            }
            let d = row[x as usize];
            let da = (d >> 24) & 255;
            let inv = 255 - c;
            let out_a = (c + (da * inv + 127) / 255).min(255);
            let out_r = ((r * c + ((d >> 16) & 255) * inv + 127) / 255).min(out_a);
            let out_g = ((g * c + ((d >> 8) & 255) * inv + 127) / 255).min(out_a);
            let out_b = ((b * c + (d & 255) * inv + 127) / 255).min(out_a);
            row[x as usize] = (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b;
        }
    }
}
/// Blends a coverage mask (row length `w`, placed at `rect`) into the notch frame in `color` at `opacity`, within `clip`.
unsafe fn blend_mask(
    s: &State,
    mask: &[u8],
    w: i32,
    rect: Rect,
    clip: Rect,
    color: u32,
    opacity: f64,
) {
    blend_mask_alpha_into(
        s.pixels,
        s.stride,
        (DIB_H * s.scale).ceil() as i32,
        mask,
        w,
        rect,
        clip,
        color,
        opacity,
    );
}
unsafe fn text_opt(
    dc: Handle,
    s: &State,
    font: usize,
    label: &str,
    color: u32,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    center: bool,
    opacity: f64,
    extra_dx: f64,
) {
    text_align_opt(
        dc,
        s,
        font,
        label,
        color,
        x,
        y,
        w,
        h,
        if center { 1 } else { 0 },
        opacity,
        extra_dx,
    );
}
unsafe fn text_align_opt(
    dc: Handle,
    s: &State,
    font: usize,
    label: &str,
    color: u32,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    align: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let (x, y) = (x + dx + extra_dx, y + dy);
    SelectObject(dc, s.fonts[font]);
    SetTextColor(dc, color);
    let left = s.px(x);
    let top = s.px(y);
    let rect = Rect {
        left,
        top,
        right: left + s.px(w),
        bottom: top + s.px(h),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    buffer.extend(label.encode_utf16());
    cached_text(dc, s, &buffer, rect, 0x8824 | align, opacity);
}
unsafe fn round_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 || w <= 0. || h <= 0. {
        return;
    }
    let (dx, dy) = s.offset();
    let (x, y) = (x + dx + extra_dx, y + dy);
    let r_ref = s.renderer.as_ref().unwrap();
    if opacity >= 0.999 {
        r_ref.round(x, y, w, h, r, color);
    } else {
        r_ref.round_alpha(x, y, w, h, r, color, opacity);
    }
}
unsafe fn polygon_opt<const N: usize>(
    s: &State,
    points: [(f64, f64); N],
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let pts = points.map(|(x, y)| (x + dx + extra_dx, y + dy));
    let r_ref = s.renderer.as_ref().unwrap();
    if opacity >= 0.999 {
        r_ref.polygon(pts, color);
    } else {
        r_ref.polygon_alpha(pts, color, opacity);
    }
}
unsafe fn pill_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    round_opt(s, x, y, w, h, w.min(h) / 2., color, opacity, extra_dx);
}
unsafe fn round_alpha_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 || w <= 0. || h <= 0. {
        return;
    }
    let (dx, dy) = s.offset();
    s.renderer
        .as_ref()
        .unwrap()
        .round_alpha(x + dx + extra_dx, y + dy, w, h, r, color, opacity);
}
unsafe fn stroke_round_alpha_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    width: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 || w <= 0. || h <= 0. {
        return;
    }
    let (dx, dy) = s.offset();
    s.renderer.as_ref().unwrap().stroke_round_alpha(
        x + dx + extra_dx,
        y + dy,
        w,
        h,
        r,
        width,
        color,
        opacity,
    );
}
unsafe fn pill_alpha_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    round_alpha_opt(s, x, y, w, h, w.min(h) / 2., color, opacity, extra_dx);
}
/// Translucent frosted capsule in Liquid Glass mode (with optional subtle specular hairline for
/// segmented pills), falling back to standard solid `pill_opt` on all other appearance styles.
#[allow(clippy::too_many_arguments)]
unsafe fn glass_pill_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    fallback_color: u32,
    glass_alpha: f64,
    rim_alpha: f64,
    opacity: f64,
    extra_dx: f64,
) {
    if s.settings.bg_style == settings::BG_STYLE_LIQUID_GLASS {
        pill_alpha_opt(s, x, y, w, h, WHITE, glass_alpha * opacity, extra_dx);
        if rim_alpha > 0.001 && w > 2. && h > 2. {
            let r = (w.min(h) / 2. - 0.5).max(0.);
            stroke_round_alpha_opt(
                s,
                x + 0.5,
                y + 0.5,
                w - 1.,
                h - 1.,
                r,
                1.,
                WHITE,
                rim_alpha * opacity,
                extra_dx,
            );
        }
    } else {
        pill_opt(s, x, y, w, h, fallback_color, opacity, extra_dx);
    }
}
/// Borderless translucent surface in Liquid Glass mode so inputs, tracks, and cards blend
/// naturally into the glass backdrop; falls back to standard `round_opt` on all other styles.
#[allow(clippy::too_many_arguments)]
unsafe fn glass_surface_opt(
    s: &State,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radius: f64,
    fallback_color: u32,
    glass_alpha: f64,
    opacity: f64,
    extra_dx: f64,
) {
    if s.settings.bg_style == settings::BG_STYLE_LIQUID_GLASS {
        round_alpha_opt(
            s,
            x,
            y,
            w,
            h,
            radius,
            WHITE,
            glass_alpha * opacity,
            extra_dx,
        );
    } else {
        round_opt(s, x, y, w, h, radius, fallback_color, opacity, extra_dx);
    }
}
unsafe fn ring_alpha_opt(
    s: &State,
    cx: f64,
    cy: f64,
    r: f64,
    w: f64,
    start: f64,
    sweep: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    s.renderer.as_ref().unwrap().ring_alpha(
        cx + dx + extra_dx,
        cy + dy,
        r,
        w,
        start,
        sweep,
        color,
        opacity,
    );
}
unsafe fn polygon_alpha_opt<const N: usize>(
    s: &State,
    points: [(f64, f64); N],
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    s.renderer.as_ref().unwrap().polygon_alpha(
        points.map(|(x, y)| (x + dx + extra_dx, y + dy)),
        color,
        opacity,
    );
}
unsafe fn icon_opt(
    s: &State,
    index: usize,
    x: f64,
    y: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let (x, y) = (x + dx + extra_dx, y + dy);
    cached_icon(s, index, x, y, color, opacity);
}
/// Icons as cached coverage masks, like `cached_text`: GDI+'s antialiased strokes cost ~60 µs an icon
/// every frame. Each icon is rendered once per quarter-pixel phase, so moving icons still glide
/// instead of snapping to whole pixels. The speaker's variant (waves or muted) is part of the key.
struct IconCanvas {
    renderer: render::Renderer,
    pixels: Box<[u32]>,
}
const ICON_CANVAS: usize = 96;
const ICON_PAD: f64 = 4.;
#[derive(Default)]
struct IconCache {
    canvas: Option<IconCanvas>,
    masks: std::collections::HashMap<(usize, u8, u8, u8), Mask>,
}
/// A coverage mask cropped to its ink, `left`/`top` relative to where the icon was drawn.
struct Mask {
    left: i32,
    top: i32,
    w: i32,
    h: i32,
    cov: Vec<u8>,
}
unsafe fn cached_icon(s: &State, index: usize, x: f64, y: f64, color: u32, opacity: f64) {
    let (px, py) = (x * s.scale, y * s.scale);
    let (mut ix, mut iy) = (px.floor(), py.floor());
    let (mut qx, mut qy) = (((px - ix) * 4.).round(), ((py - iy) * 4.).round());
    if qx >= 4. {
        ix += 1.;
        qx = 0.;
    }
    if qy >= 4. {
        iy += 1.;
        qy = 0.;
    }
    let variant = if index == 8 {
        if s.vol_muted {
            4
        } else {
            let l = s.vol_level.max(0.);
            if l <= 0.001 {
                0
            } else if l < 0.34 {
                1
            } else if l < 0.67 {
                2
            } else {
                3
            }
        }
    } else {
        0
    };
    let mut cache = s.icon_cache.borrow_mut();
    let key = (index, variant, qx as u8, qy as u8);
    if !cache.masks.contains_key(&key) {
        let canvas = cache.canvas.get_or_insert_with(|| {
            let mut pixels = vec![0u32; ICON_CANVAS * ICON_CANVAS].into_boxed_slice();
            let renderer = render::Renderer::new(
                pixels.as_mut_ptr(),
                ICON_CANVAS,
                ICON_CANVAS as i32,
                s.scale,
            );
            IconCanvas { renderer, pixels }
        });
        canvas.pixels.fill(0xff000000);
        let at = |q: f64| (ICON_PAD + q / 4.) / s.scale;
        icon_with(s, &canvas.renderer, index, at(qx), at(qy), WHITE);
        canvas.renderer.flush();
        let n = ICON_CANVAS as i32;
        let (mut x0, mut y0, mut x1, mut y1) = (n, n, 0, 0);
        for y in 0..n {
            for x in 0..n {
                if canvas.pixels[(y * n + x) as usize] & 0xff != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        let mask = if x0 >= x1 {
            Mask {
                left: 0,
                top: 0,
                w: 0,
                h: 0,
                cov: Vec::new(),
            }
        } else {
            let cov = (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (y, x)))
                .map(|(y, x)| (canvas.pixels[(y * n + x) as usize] & 0xff) as u8)
                .collect();
            Mask {
                left: x0 - ICON_PAD as i32,
                top: y0 - ICON_PAD as i32,
                w: x1 - x0,
                h: y1 - y0,
                cov,
            }
        };
        cache.masks.insert(key, mask);
    }
    let mask = &cache.masks[&key];
    let clip = Rect {
        left: 0,
        top: 0,
        right: s.stride as i32,
        bottom: s.px(DIB_H),
    };
    blend_mask(
        s,
        &mask.cov,
        mask.w,
        Rect {
            left: ix as i32 + mask.left,
            top: iy as i32 + mask.top,
            right: ix as i32 + mask.left + mask.w,
            bottom: iy as i32 + mask.top + mask.h,
        },
        clip,
        color,
        opacity,
    );
}
unsafe fn transport_opt(
    s: &State,
    cx: f64,
    cy: f64,
    index: usize,
    playing: bool,
    color: u32,
    opacity: f64,
    extra_dx: f64,
    scale: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let (cx, cy) = (cx + dx + extra_dx, cy + dy);
    let sc = scale.clamp(0.75, 1.25);
    let p = |x: f64, y: f64| (cx + x * sc, cy + y * sc);
    let r = s.renderer.as_ref().unwrap();
    let poly3 = |pts: [(f64, f64); 3]| {
        if opacity >= 0.999 {
            r.polygon(pts, color);
        } else {
            r.polygon_alpha(pts, color, opacity);
        }
    };
    let bar = |x: f64, y: f64, w: f64, h: f64, rad: f64| {
        if opacity >= 0.999 {
            r.round(x, y, w, h, rad, color);
        } else {
            r.round_alpha(x, y, w, h, rad, color, opacity);
        }
    };
    match index {
        0 => {
            poly3([p(0., -6.5), p(0., 6.5), p(-10., 0.)]);
            poly3([p(10., -6.5), p(10., 6.5), p(0., 0.)]);
        }
        1 => {
            if playing {
                bar(cx - 6. * sc, cy - 8. * sc, 4. * sc, 16. * sc, 1.2 * sc);
                bar(cx + 2. * sc, cy - 8. * sc, 4. * sc, 16. * sc, 1.2 * sc);
            } else {
                poly3([p(-5., -8.5), p(-5., 8.5), p(9., 0.)]);
            }
        }
        2 => {
            poly3([p(-10., -6.5), p(-10., 6.5), p(0., 0.)]);
            poly3([p(0., -6.5), p(0., 6.5), p(10., 0.)]);
        }
        _ => {}
    }
}
unsafe fn draw_file_icon_opt(
    s: &State,
    kind: FileKind,
    x: f64,
    y: f64,
    color: u32,
    bg_color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let (x, y) = (x + dx + extra_dx, y + dy);
    let r = s.renderer.as_ref().unwrap();
    let rr = |rx: f64, ry: f64, rw: f64, rh: f64, rad: f64, col: u32| {
        if opacity >= 0.999 {
            r.round(rx, ry, rw, rh, rad, col);
        } else {
            r.round_alpha(rx, ry, rw, rh, rad, col, opacity);
        }
    };
    let poly3 = |pts: [(f64, f64); 3], col: u32| {
        if opacity >= 0.999 {
            r.polygon(pts, col);
        } else {
            r.polygon_alpha(pts, col, opacity);
        }
    };
    let poly4 = |pts: [(f64, f64); 4], col: u32| {
        if opacity >= 0.999 {
            r.polygon(pts, col);
        } else {
            r.polygon_alpha(pts, col, opacity);
        }
    };
    let poly6 = |pts: [(f64, f64); 6], col: u32| {
        if opacity >= 0.999 {
            r.polygon(pts, col);
        } else {
            r.polygon_alpha(pts, col, opacity);
        }
    };
    match kind {
        FileKind::Folder => {
            rr(x, y + 2., 6., 3., 1., color);
            rr(x, y + 4., 16., 11., 2., color);
            rr(x + 1.5, y + 6., 13., 8., 1., bg_color);
            poly4(
                [
                    (x + 1., y + 7.5),
                    (x + 15., y + 7.5),
                    (x + 13.5, y + 13.5),
                    (x + 2.5, y + 13.5),
                ],
                color,
            );
        }
        FileKind::Image => {
            rr(x, y + 1., 16., 13., 2., color);
            rr(x + 1.5, y + 2.5, 13., 10., 1., bg_color);
            poly3(
                [(x + 3., y + 11.), (x + 7., y + 6.), (x + 11., y + 11.)],
                color,
            );
            poly3(
                [(x + 9., y + 11.), (x + 12., y + 7.5), (x + 14., y + 11.)],
                color,
            );
            rr(x + 10., y + 3.5, 3., 3., 1.5, color);
        }
        FileKind::Audio => {
            rr(x + 5., y + 2., 2., 9., 0.8, color);
            rr(x + 12., y, 2., 9., 0.8, color);
            poly4(
                [
                    (x + 5., y + 2.),
                    (x + 14., y),
                    (x + 14., y + 3.),
                    (x + 5., y + 5.),
                ],
                color,
            );
            rr(x + 2., y + 8., 5., 4., 2., color);
            rr(x + 9., y + 6., 5., 4., 2., color);
        }
        FileKind::Code => {
            poly6(
                [
                    (x + 4.5, y + 3.),
                    (x + 1.5, y + 7.5),
                    (x + 4.5, y + 12.),
                    (x + 6., y + 10.5),
                    (x + 3.8, y + 7.5),
                    (x + 6., y + 4.5),
                ],
                color,
            );
            poly6(
                [
                    (x + 11.5, y + 3.),
                    (x + 14.5, y + 7.5),
                    (x + 11.5, y + 12.),
                    (x + 10., y + 10.5),
                    (x + 12.2, y + 7.5),
                    (x + 10., y + 4.5),
                ],
                color,
            );
            poly4(
                [
                    (x + 8.5, y + 2.),
                    (x + 10., y + 2.),
                    (x + 7.5, y + 13.),
                    (x + 6., y + 13.),
                ],
                color,
            );
        }
        FileKind::Archive => {
            rr(x + 1., y + 1., 14., 14., 2., color);
            rr(x + 6.5, y + 2., 3., 12., 0.5, bg_color);
            rr(x + 6.5, y + 3., 1.5, 1.5, 0.5, color);
            rr(x + 8., y + 5., 1.5, 1.5, 0.5, color);
            rr(x + 6.5, y + 7., 1.5, 1.5, 0.5, color);
            rr(x + 8., y + 9., 1.5, 1.5, 0.5, color);
            rr(x + 6., y + 11., 4., 3., 1., color);
        }
        FileKind::Document | FileKind::Generic => {
            rr(x + 2., y + 1., 12., 14., 1.5, color);
            poly3(
                [(x + 9., y + 1.), (x + 14., y + 1.), (x + 14., y + 6.)],
                bg_color,
            );
            poly3(
                [(x + 9., y + 1.), (x + 9., y + 6.), (x + 14., y + 6.)],
                color,
            );
            rr(x + 4., y + 6., 4., 1.5, 0.5, bg_color);
            rr(x + 4., y + 9., 7., 1.5, 0.5, bg_color);
            rr(x + 4., y + 11.5, 5., 1.5, 0.5, bg_color);
        }
    }
}
unsafe fn draw_close_button_t(
    s: &State,
    cx: f64,
    cy: f64,
    hover_t: f64,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let bg = blend_color(rgb(66, 66, 70), rgb(112, 112, 118), hover_t);
    let x_color = rgb(238, 238, 242);
    pill_alpha_opt(s, cx - 8., cy - 8., 16., 16., bg, opacity, extra_dx);
    polygon_alpha_opt(
        s,
        [
            (cx - 3.2, cy - 2.2),
            (cx + 2.2, cy + 3.2),
            (cx + 3.2, cy + 2.2),
            (cx - 2.2, cy - 3.2),
        ],
        x_color,
        opacity,
        extra_dx,
    );
    polygon_alpha_opt(
        s,
        [
            (cx + 2.2, cy - 3.2),
            (cx - 3.2, cy + 2.2),
            (cx - 2.2, cy + 3.2),
            (cx + 3.2, cy - 2.2),
        ],
        x_color,
        opacity,
        extra_dx,
    );
}
unsafe fn draw_close_button_opt(
    s: &State,
    cx: f64,
    cy: f64,
    hovered: bool,
    opacity: f64,
    extra_dx: f64,
) {
    draw_close_button_t(s, cx, cy, if hovered { 1. } else { 0. }, opacity, extra_dx);
}
// Finder-style file tile: a folded page (or blue folder) with the name and size underneath.
unsafe fn shelf_tile(
    dc: Handle,
    s: &State,
    item: &ShelfItem,
    x: f64,
    y: f64,
    opacity: f64,
    extra_dx: f64,
) {
    let kind = classify_file(item);
    let cx = x + CARD_W / 2.;
    if kind == FileKind::Folder {
        let (fx, fy) = (cx - 25., y + 16.);
        round_opt(
            s,
            fx,
            fy,
            20.,
            10.,
            3.,
            rgb(58, 124, 204),
            opacity,
            extra_dx,
        );
        round_opt(
            s,
            fx,
            fy + 4.,
            50.,
            38.,
            5.,
            rgb(58, 124, 204),
            opacity,
            extra_dx,
        );
        round_opt(
            s,
            fx,
            fy + 10.,
            50.,
            32.,
            5.,
            rgb(98, 168, 240),
            opacity,
            extra_dx,
        );
        if item.is_group() {
            text_opt(
                dc,
                s,
                3,
                &item.children.len().to_string(),
                rgb(232, 242, 255),
                fx,
                fy + 12.,
                50.,
                30.,
                true,
                opacity,
                extra_dx,
            );
        }
    } else {
        let (px, py) = (cx - 19., y + 10.);
        let page = rgb(236, 236, 240);
        let accent = file_kind_color(kind);
        polygon_opt(
            s,
            [
                (px, py),
                (px + 28., py),
                (px + 38., py + 10.),
                (px + 38., py + 48.),
                (px, py + 48.),
            ],
            page,
            opacity,
            extra_dx,
        );
        polygon_opt(
            s,
            [(px + 28., py), (px + 28., py + 10.), (px + 38., py + 10.)],
            rgb(186, 186, 194),
            opacity,
            extra_dx,
        );
        if matches!(kind, FileKind::Document | FileKind::Generic) {
            for (i, w) in [18., 24., 14.].iter().enumerate() {
                round_opt(
                    s,
                    px + 7.,
                    py + 14. + i as f64 * 5.,
                    *w,
                    2.,
                    1.,
                    rgb(196, 196, 204),
                    opacity,
                    extra_dx,
                );
            }
        } else {
            draw_file_icon_opt(s, kind, cx - 8., py + 10., accent, page, opacity, extra_dx);
        }
        let ext: String = item.ext.to_uppercase().chars().take(4).collect();
        if !ext.is_empty() {
            text_opt(
                dc,
                s,
                3,
                &ext,
                accent,
                px,
                py + 31.,
                38.,
                14.,
                true,
                opacity,
                extra_dx,
            );
        }
    }
    text_opt(
        dc,
        s,
        2,
        &truncate_filename(&item.name, 16),
        WHITE,
        x + 4.,
        y + 66.,
        CARD_W - 8.,
        18.,
        true,
        opacity,
        extra_dx,
    );
    text_opt(
        dc,
        s,
        3,
        &item.size_str,
        SECONDARY,
        x + 4.,
        y + 85.,
        CARD_W - 8.,
        16.,
        true,
        opacity,
        extra_dx,
    );
}
// Four rounded bars in the artwork's tint, like the Now Playing activity indicator.
unsafe fn waveform(s: &State, x: f64, cy: f64, max_h: f64, color: u32, opacity: f64, energy: f64) {
    if opacity <= 0.001 {
        return;
    }
    let t = s.clock.elapsed().as_secs_f64();
    let r = s.renderer.as_ref().unwrap();
    for i in 0..4 {
        let k = if s.reduced_motion {
            [0.55, 1., 0.7, 0.85][i]
        } else {
            0.35 + 0.65 * (0.5 + 0.5 * (t * (3.1 + i as f64 * 0.9) + i as f64 * 1.7).sin())
        };
        let h = (max_h * k * energy).max(3.);
        if opacity >= 0.999 {
            r.round(x + i as f64 * 4.5, cy - h / 2., 2.6, h, 1.3, color);
        } else {
            r.round_alpha(x + i as f64 * 4.5, cy - h / 2., 2.6, h, 1.3, color, opacity);
        }
    }
}
// Apple Now Playing: artwork and track text, optional synced lyrics, scrubber, then
// lyrics button / transport / volume along the bottom. Bottom rows follow the panel height.
unsafe fn music_page(dc: Handle, s: &State, dx: f64, o: f64, tint: u32) {
    let lt = s.lyrics_t;
    let h = s.panel_h;
    let art = ART_SIZE + (LYRIC_ART - ART_SIZE) * lt;
    let tx = MEDIA_X + art + 16. - 2. * lt;
    let wave_w = if s.media.playing { 26. } else { 0. };
    text_opt(
        dc,
        s,
        0,
        &s.media.title,
        WHITE,
        tx,
        46. - 1. * lt,
        MEDIA_R - tx - wave_w,
        22.,
        false,
        o,
        dx,
    );
    text_opt(
        dc,
        s,
        1,
        &s.media.artist,
        SECONDARY,
        tx,
        67. - 3. * lt,
        MEDIA_R - tx - wave_w * lt,
        20.,
        false,
        o,
        dx,
    );
    if !s.media.album.is_empty() {
        text_opt(
            dc,
            s,
            2,
            &s.media.album,
            TERTIARY,
            tx,
            87.,
            MEDIA_R - tx,
            18.,
            false,
            o * (1. - lt).max(0.),
            dx,
        );
    }
    if s.media.playing {
        let (_, oy) = s.offset();
        waveform(s, MEDIA_R - 16. + dx, 57. + oy, 13., tint, o, 1.);
    }
    if lt > 0.001 {
        let k = lt.clamp(0., 1.);
        lyrics_view(
            dc,
            s,
            dx,
            o * k * k * (3. - 2. * k),
            LYRIC_TOP,
            h - LYRIC_BOTTOM_PAD,
        );
    }

    let seek_y = h - 66.;
    let cy = h - 26.;
    let dur = s.media.duration as f64;
    let pos = s.play_pos.clamp(0., dur.max(0.));
    let frac = if dur > 0. { pos / dur } else { 0. };
    let bar_w = MEDIA_R - MEDIA_X;
    let seek_t = s.music_anim.seek_th_t.clamp(0., 1.);
    let bar_h = 4. + 2. * seek_t;
    pill_opt(
        s,
        MEDIA_X,
        seek_y - bar_h / 2.,
        bar_w,
        bar_h,
        rgb(52, 52, 55),
        o,
        dx,
    );
    if frac > 0. {
        pill_opt(
            s,
            MEDIA_X,
            seek_y - bar_h / 2.,
            (bar_w * frac).max(bar_h),
            bar_h,
            blend_color(rgb(230, 230, 234), WHITE, seek_t),
            o,
            dx,
        );
    }
    let time = |n: i64| format!("{}:{:02}", n.max(0) / 60, n.max(0) % 60);
    text_opt(
        dc,
        s,
        3,
        &time(pos as i64),
        TERTIARY,
        MEDIA_X,
        seek_y + 5.,
        60.,
        16.,
        false,
        o,
        dx,
    );
    let remaining = if s.media.duration > 0 {
        format!("-{}", time(s.media.duration - pos as i64))
    } else {
        time(0)
    };
    text_align_opt(
        dc,
        s,
        3,
        &remaining,
        TERTIARY,
        MEDIA_R - 60.,
        seek_y + 5.,
        60.,
        16.,
        2,
        o,
        dx,
    );

    for (index, &cx) in TRANSPORT_X.iter().enumerate() {
        let h = s.music_anim.btn_hover[index].clamp(0., 1.);
        let p = s.music_anim.btn_press[index].clamp(0., 1.);
        let bg_a = (0.12 * h + 0.10 * p).min(0.24) * o;
        if bg_a > 0.001 {
            pill_alpha_opt(s, cx - 20., cy - 20., 40., 40., WHITE, bg_a, dx);
        }
        let scale = 1. + 0.06 * h - 0.12 * p;
        transport_opt(s, cx, cy, index, s.media.playing, WHITE, o, dx, scale);
    }

    // Lyrics toggle: a white disc that morphs in when on, with smooth hover alpha and icon lift.
    let lyr_h = s.music_anim.btn_hover[3].clamp(0., 1.);
    let lyr_p = s.music_anim.btn_press[3].clamp(0., 1.);
    let lyr_on = s.music_anim.lyrics_btn_t.clamp(0., 1.);
    let available = matches!(s.lyrics, lyrics::Status::Synced(_))
        || matches!(&s.lyrics, lyrics::Status::Plain(lines) if !lines.is_empty());
    let off_hover_a = (0.12 * lyr_h + 0.08 * lyr_p) * (1. - lyr_on) * o;
    if off_hover_a > 0.001 {
        pill_alpha_opt(
            s,
            LYRICS_BTN_X - 15.,
            cy - 15.,
            30.,
            30.,
            WHITE,
            off_hover_a,
            dx,
        );
    }
    if lyr_on > 0.001 {
        let disc = 24. + 6. * lyr_on;
        let disc_col = blend_color(WHITE, rgb(214, 214, 218), lyr_h.max(lyr_p));
        pill_alpha_opt(
            s,
            LYRICS_BTN_X - disc / 2.,
            cy - disc / 2.,
            disc,
            disc,
            disc_col,
            lyr_on * o,
            dx,
        );
    }
    let off_glyph = blend_color(
        if available { SECONDARY } else { TERTIARY },
        WHITE,
        lyr_h.max(lyr_p),
    );
    let glyph = blend_color(off_glyph, rgb(0, 0, 0), lyr_on);
    let lyr_lift = lyr_h * (1. - lyr_on);
    icon_opt(s, 9, LYRICS_BTN_X - 9., cy - 9. - lyr_lift, glyph, o, dx);

    if s.vol_level >= 0. {
        let spk_h = s.music_anim.btn_hover[4].clamp(0., 1.);
        let spk_p = s.music_anim.btn_press[4].clamp(0., 1.);
        let spk_a = (0.12 * spk_h + 0.08 * spk_p).min(0.22) * o;
        if spk_a > 0.001 {
            pill_alpha_opt(s, SPEAKER_X - 14., cy - 14., 28., 28., WHITE, spk_a, dx);
        }
        icon_opt(
            s,
            8,
            SPEAKER_X - 9.,
            cy - 9. - spk_h,
            blend_color(SECONDARY, WHITE, spk_h.max(spk_p)),
            o,
            dx,
        );
        let vol_t = s.music_anim.vol_th_t.clamp(0., 1.);
        let th = 4. + 2. * vol_t;
        let level = if s.vol_muted { 0. } else { s.vol_level as f64 };
        pill_opt(
            s,
            VOL_X0,
            cy - th / 2.,
            VOL_X1 - VOL_X0,
            th,
            rgb(52, 52, 55),
            o,
            dx,
        );
        if level > 0.005 {
            pill_opt(
                s,
                VOL_X0,
                cy - th / 2.,
                ((VOL_X1 - VOL_X0) * level).max(th),
                th,
                blend_color(rgb(230, 230, 234), WHITE, vol_t),
                o,
                dx,
            );
        }
    }
}
/// Apple Music-style lyrics: the sung line is bright, others dim, and the column glides on a spring.
unsafe fn lyrics_view(dc: Handle, s: &State, dx: f64, o: f64, top: f64, bottom: f64) {
    if o <= 0.001 || bottom - top < 4. {
        return;
    }
    let color = if s.lyrics_retryable() && s.hover == 4 {
        SECONDARY
    } else {
        TERTIARY
    };
    let message = |text: &str| {
        text_opt(
            dc,
            s,
            1,
            text,
            color,
            MEDIA_X,
            top,
            MEDIA_R - MEDIA_X,
            (bottom - top).max(20.),
            true,
            o,
            dx,
        )
    };
    enum LyricLines<'a> {
        Synced(&'a [lyrics::Line]),
        Plain(&'a [String]),
    }
    impl<'a> LyricLines<'a> {
        fn len(&self) -> usize {
            match self {
                Self::Synced(v) => v.len(),
                Self::Plain(v) => v.len(),
            }
        }
        fn text(&self, i: usize) -> &str {
            match self {
                Self::Synced(v) => &v[i].text,
                Self::Plain(v) => &v[i],
            }
        }
        fn is_synced(&self) -> bool {
            matches!(self, Self::Synced(_))
        }
    }
    let lines = match &s.lyrics {
        lyrics::Status::Unsupported => return message("Lyrics aren't shown for this site"),
        _ if s.lyrics_key.is_empty() => return message("Play a song on Spotify to see lyrics"),
        lyrics::Status::Loading => return message("Loading lyrics…"),
        lyrics::Status::Busy => return message("LRCLIB is busy · Retrying…"),
        lyrics::Status::Plain(lines) if lines.is_empty() => {
            return message("Lyrics for this song aren't time-synced")
        }
        lyrics::Status::Plain(lines) => LyricLines::Plain(lines),
        lyrics::Status::Instrumental => return message("Instrumental"),
        lyrics::Status::NotFound => return message("No lyrics found on LRCLIB · Click to retry"),
        lyrics::Status::Failed => return message("Couldn't reach LRCLIB · Click to retry"),
        lyrics::Status::Synced(lines) => LyricLines::Synced(lines),
    };
    let is_synced = lines.is_synced();
    let n = lines.len();
    let width = MEDIA_R - MEDIA_X;
    {
        let mut heights = s.lyric_heights.borrow_mut();
        let mut tops = s.lyric_tops.borrow_mut();
        if heights.len() != n || tops.len() != n {
            heights.clear();
            tops.clear();
            SelectObject(dc, s.fonts[6]);
            let mut buf = s.text_buffer.borrow_mut();
            let mut acc = 0.;
            for i in 0..n {
                let line = lines.text(i);
                tops.push(acc);
                let h = if line.is_empty() {
                    22.
                } else {
                    buf.clear();
                    buf.extend(line.encode_utf16());
                    let mut rect = Rect {
                        left: 0,
                        top: 0,
                        right: s.px(width),
                        bottom: 0,
                    };
                    DrawTextW(
                        dc,
                        buf.as_ptr(),
                        buf.len() as i32,
                        &mut rect,
                        0x400 | 0x10 | 0x800,
                    );
                    (rect.bottom as f64 / s.scale).max(24.)
                };
                heights.push(h);
                acc += h + 12.;
            }
        }
    }
    let heights = s.lyric_heights.borrow();
    let tops = s.lyric_tops.borrow();
    let view_sc = s.lyric_view_scroll;
    let active_sc = s.lyric_scroll;
    let base = view_sc.max(0.);
    let i0 = (base.floor() as usize).min(n - 1);
    let frac = base - i0 as f64;
    let next = if i0 + 1 < n { tops[i0 + 1] } else { tops[i0] };
    let off = tops[i0] + (next - tops[i0]) * frac;
    let anchor = top + 34.;
    let (_, oy) = s.offset();
    IntersectClipRect(
        dc,
        s.px(dx),
        s.px(top + oy),
        s.px(dx + NP_W),
        s.px(bottom + oy),
    );
    let ss = |x: f64| {
        let k = x.clamp(0., 1.);
        k * k * (3. - 2. * k)
    };
    let mut hits = s.lyric_hits.borrow_mut();
    hits.clear();
    let t = s.clock.elapsed().as_secs_f64();
    let base_alpha = 0.3 + 0.25 * s.lyric_follow_t;
    let width_px = s.px(width);
    for i in 0..n {
        let line = lines.text(i);
        let y = anchor + tops[i] - off;
        let h = heights[i];
        if y + h < top - 40. || y > bottom + 40. {
            continue;
        }
        let emphasis = (1. - (i as f64 - active_sc).abs()).clamp(0., 1.);
        let edge = ss((y + h - top) / 40.) * ss((bottom - y) / 36.);
        let lo = o * (base_alpha + (1. - base_alpha) * emphasis) * edge;
        if lo <= 0.004 {
            continue;
        }
        if line.is_empty() {
            // Instrumental break: three breathing dots.
            for k in 0..3 {
                let pulse = 0.5 + 0.5 * (t * 3. - k as f64 * 0.6).sin();
                pill_opt(
                    s,
                    MEDIA_X + k as f64 * 13.,
                    y + 7.,
                    8.,
                    8.,
                    WHITE,
                    lo * (0.45 + 0.55 * pulse),
                    dx,
                );
            }
        } else {
            SelectObject(dc, s.fonts[6]);
            SetTextColor(dc, WHITE);
            let mut buf = s.text_buffer.borrow_mut();
            buf.clear();
            buf.extend(line.encode_utf16());
            let left = s.px(MEDIA_X + dx);
            let rect_top = s.px(y + oy);
            let rect = Rect {
                left,
                top: rect_top,
                right: left + width_px,
                bottom: rect_top + s.px(h + 4.),
            };
            cached_text(dc, s, &buf, rect, 0x10 | 0x800, lo);
        }
        if is_synced && y + h > top && y < bottom {
            hits.push((y.max(top), (y + h + 6.).min(bottom), i));
        }
    }
    SelectClipRgn(dc, null_mut());
    if s.lyric_follow_t > 0.01 {
        let (fx, fy, fw, fh) = s.lyric_follow_rect();
        let bg = blend_color(
            rgb(40, 40, 44),
            rgb(58, 58, 62),
            s.music_anim.follow_hover.clamp(0., 1.),
        );
        pill_alpha_opt(s, fx, fy, fw, fh, bg, o * s.lyric_follow_t * 0.92, dx);
        text_opt(
            dc,
            s,
            2,
            "Follow",
            WHITE,
            fx,
            fy,
            fw,
            fh,
            true,
            o * s.lyric_follow_t,
            dx,
        );
    }
}
unsafe fn draw_calendar_month_grid(
    dc: Handle,
    s: &State,
    now: &Time,
    year: i32,
    month: u32,
    gx: f64,
    col: f64,
    dx: f64,
    o: f64,
) {
    if o <= 0.005 {
        return;
    }
    const DAY_LABELS: [&str; 31] = [
        "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
        "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
    ];
    let days = tasks::days_in_month(year, month) as i32;
    let first = tasks::first_weekday_of_month(year, month) as i32;
    let event_mask = s.calendar.month_schedule_mask(year, month);
    for day in 1..=days {
        let cell = first + day - 1;
        let (c, r) = ((cell % 7) as f64, (cell / 7) as f64);
        let (x, y) = (gx + c * col, 84. + r * 22.);
        let is_today =
            day == now.day as i32 && month == now.month as u32 && year == now.year as i32;
        let is_selected = day == s.calendar.selected_day as i32
            && month == s.calendar.selected_month
            && year == s.calendar.selected_year;
        let has_event = (event_mask & (1u32 << day as u32)) != 0;

        if is_today {
            pill_alpha_opt(s, x + col / 2. - 10., y, 20., 20., RED, o, dx);
        } else if is_selected {
            pill_alpha_opt(s, x + col / 2. - 10., y, 20., 20., rgb(54, 54, 62), o, dx);
        }

        let text_color = if is_today || is_selected {
            WHITE
        } else if c >= 5. {
            TERTIARY
        } else {
            SECONDARY
        };
        text_opt(
            dc,
            s,
            if is_today || is_selected { 3 } else { 2 },
            DAY_LABELS[(day - 1) as usize],
            text_color,
            x,
            y,
            col,
            20.,
            true,
            o,
            dx,
        );

        if has_event {
            let dot_color = if is_today { WHITE } else { SECONDARY };
            pill_alpha_opt(s, x + col / 2. - 1.5, y + 16., 3., 3., dot_color, o, dx);
        }
    }
}
// Interactive Calendar: Selected day & schedule CRUD on left, interactive month grid & navigation on right.
unsafe fn calendar_page(dc: Handle, s: &State, dx: f64, o: f64) {
    let mut now = Time::default();
    GetLocalTime(&mut now);
    let months = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let short_months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    // 1. Left pane: the agenda of the selected date.
    let weekdays = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    let sel_m = (s.calendar.selected_month as usize).clamp(1, 12);
    let weekday = tasks::weekday_of(
        s.calendar.selected_year,
        s.calendar.selected_month,
        s.calendar.selected_day,
    ) as usize;
    let is_today = s.calendar.selected_year == now.year as i32
        && s.calendar.selected_month == now.month as u32
        && s.calendar.selected_day == now.day as u32;
    let sel_title = format!(
        "{}, {} {}",
        if is_today {
            "Today"
        } else {
            weekdays[weekday % 7]
        },
        short_months[sel_m - 1],
        s.calendar.selected_day
    );
    // `c` unfolds the composer; `p` fades in the selected day's title and events.
    let c = s.compose_t.clamp(0., 1.);
    let p = s.agenda_t.clamp(0., 1.);
    text_opt(
        dc,
        s,
        6,
        &sel_title,
        WHITE,
        AGENDA_X,
        38. + (1. - p) * 4.,
        AGENDA_W,
        26.,
        false,
        o * (0.35 + 0.65 * p),
        dx,
    );

    // The field: "Add an event" until clicked, then the title being typed.
    let (fx, fy, fw, fh) = (AGENDA_X, AGENDA_FIELD_Y, AGENDA_W, AGENDA_FIELD_H);
    let cal_hover = s.cal_anim.input_hover.clamp(0., 1.);
    let bg = blend_color(rgb(28, 28, 30), rgb(38, 38, 42), cal_hover);
    let inner_bg = blend_color(bg, rgb(30, 30, 32), c);
    glass_surface_opt(
        s,
        fx,
        fy,
        fw,
        fh,
        10.,
        inner_bg,
        0.08 + 0.04 * cal_hover + 0.02 * c,
        o,
        dx,
    );
    if c > 0.001 {
        // The focus ring fades in as the composer opens.
        stroke_round_alpha_opt(
            s,
            fx + 0.75,
            fy + 0.75,
            fw - 1.5,
            fh - 1.5,
            9.25,
            1.5,
            BLUE,
            o * c,
            dx,
        );
    }
    let plus = blend_color(SECONDARY, BLUE, c);
    round_opt(s, fx + 10., fy + 14., 10., 2., 1., plus, o, dx);
    round_opt(s, fx + 14., fy + 10., 2., 10., 1., plus, o, dx);
    let (tx, tw) = (fx + 28., fw - 36.);
    input_text(
        dc,
        s,
        &s.input_editors[0],
        &s.cal_input,
        if s.cal_editing {
            "Event title"
        } else {
            "Add an event"
        },
        s.cal_editing,
        1,
        tx,
        fy,
        tw,
        fh,
        dx,
        o,
    );

    // While composing: the time picker and the buttons slide out from under the field.
    // They fade over the second half of the motion, so the list sliding up never shows
    // through a half-faded button.
    let oc = o * ((c - 0.5) / 0.5).clamp(0., 1.);
    if oc > 0.005 {
        let ty = AGENDA_TIME_Y - (1. - c) * 30.;
        text_opt(dc, s, 3, "Time", TERTIARY, fx, ty, 36., 24., false, oc, dx);
        for (bi, (x, label)) in [(fx + 38., "\u{2212}"), (fx + 118., "+")]
            .into_iter()
            .enumerate()
        {
            let bg = blend_color(
                rgb(36, 36, 40),
                rgb(54, 54, 58),
                s.cal_anim.btn_hover[bi].clamp(0., 1.),
            );
            pill_alpha_opt(s, x, ty, 26., 24., bg, oc, dx);
            text_opt(dc, s, 1, label, WHITE, x, ty - 1., 26., 24., true, oc, dx);
        }
        let time_label = s
            .cal_time
            .map(tasks::format_time)
            .unwrap_or_else(|| "All day".into());
        text_opt(
            dc,
            s,
            1,
            &time_label,
            WHITE,
            fx + 64.,
            ty,
            54.,
            24.,
            true,
            oc,
            dx,
        );
        let all_day = s.cal_time.is_none();
        let all_day_h = s.cal_anim.btn_hover[2].clamp(0., 1.);
        let chip_bg = if all_day {
            rgb(64, 64, 70)
        } else {
            blend_color(rgb(28, 28, 32), rgb(46, 46, 50), all_day_h)
        };
        pill_alpha_opt(s, fx + 150., ty, 46., 24., chip_bg, oc, dx);
        let chip_fg = if all_day {
            WHITE
        } else {
            blend_color(SECONDARY, WHITE, all_day_h * 0.85)
        };
        text_opt(
            dc,
            s,
            3,
            "All day",
            chip_fg,
            fx + 150.,
            ty,
            46.,
            24.,
            true,
            oc,
            dx,
        );

        let by = AGENDA_BTN_Y - (1. - c) * 30.;
        let cancel_bg = blend_color(
            rgb(36, 36, 40),
            rgb(54, 54, 58),
            s.cal_anim.btn_hover[3].clamp(0., 1.),
        );
        pill_alpha_opt(s, fx, by, 94., 26., cancel_bg, oc, dx);
        text_opt(dc, s, 1, "Cancel", WHITE, fx, by, 94., 26., true, oc, dx);
        let can_save = !tasks::split_leading_time(&s.cal_input).2.trim().is_empty();
        let save_bg = if !can_save {
            rgb(40, 40, 44)
        } else {
            blend_color(
                WHITE,
                rgb(228, 228, 234),
                s.cal_anim.btn_hover[4].clamp(0., 1.),
            )
        };
        pill_alpha_opt(s, fx + 102., by, 94., 26., save_bg, oc, dx);
        let save_label = if s.cal_editing_id.is_some() {
            "Save"
        } else {
            "Add"
        };
        let save_fg = if can_save { rgb(0, 0, 0) } else { TERTIARY };
        text_opt(
            dc,
            s,
            1,
            save_label,
            save_fg,
            fx + 102.,
            by,
            94.,
            26.,
            true,
            oc,
            dx,
        );
    }

    // The list of the day's events. It follows the composer down; rows that no longer fit
    // fade out, and after a date change the rows fade in one after another.
    let schedules = s.calendar.selected_schedules();
    let (closed_y, open_y) = (AGENDA_FIELD_Y + AGENDA_FIELD_H + 8., AGENDA_BTN_Y + 34.);
    let list_y = closed_y + (open_y - closed_y) * c;
    let rows = s.agenda_rows().1;
    if schedules.is_empty() {
        let oe = o * (1. - c) * p;
        if oe > 0.01 {
            let y = list_y + 26. + (1. - p) * 6.;
            text_opt(
                dc,
                s,
                2,
                "No events",
                SECONDARY,
                fx,
                y,
                fw,
                20.,
                true,
                oe,
                dx,
            );
            text_opt(
                dc,
                s,
                3,
                "Use \u{201c}Add an event\u{201d} to plan this day",
                TERTIARY,
                fx,
                y + 22.,
                fw,
                16.,
                true,
                oe,
                dx,
            );
        }
    } else {
        let (ox, oy) = s.offset();
        let clip_top = list_y - 2.;
        let clip_bot = CAL_H - 6.;
        let r_ref = s.renderer.as_ref().unwrap();
        IntersectClipRect(
            dc,
            s.px(fx - 2. + dx + ox),
            s.px(clip_top + oy),
            s.px(fx + fw + 2. + dx + ox),
            s.px(clip_bot + oy),
        );
        r_ref.set_clip(
            fx - 2. + dx + ox,
            clip_top + oy,
            fw + 4.,
            (clip_bot - clip_top).max(0.),
        );
        if s.cal_anim.row_hover.a > 0.001 && s.cal_anim.row_hover.w > 0. {
            round_alpha_opt(
                s,
                s.cal_anim.row_hover.x,
                s.cal_anim.row_hover.y,
                s.cal_anim.row_hover.w,
                s.cal_anim.row_hover.h,
                8.,
                WHITE,
                0.09 * s.cal_anim.row_hover.a.clamp(0., 1.) * o,
                dx,
            );
        }
        let sp = s.cal_anim.scroll_pos;
        let vis_rows = 5. - 3. * c;
        let max_vis_rows = vis_rows.ceil() as usize;
        let first_idx = (sp.floor() as isize - 1).max(0) as usize;
        let last_idx = ((sp.ceil() as usize) + max_vis_rows + 1).min(schedules.len());
        let vis_bot = list_y + vis_rows * AGENDA_ROW_H;
        for idx in first_idx..last_idx {
            let item = &schedules[idx];
            let slot = idx as f64 - sp;
            let appear = ((p - slot.max(0.) * 0.12) / 0.55).clamp(0., 1.);
            let ry = list_y + slot * AGENDA_ROW_H + (1. - appear) * 6.;
            let top_fade =
                ((ry - (list_y - AGENDA_ROW_H * 0.5)) / (AGENDA_ROW_H * 0.5)).clamp(0., 1.);
            let bot_fade = ((vis_bot - ry) / AGENDA_ROW_H).clamp(0., 1.);
            let or = o * appear * top_fade * bot_fade;
            if or < 0.01 || ry + AGENDA_ROW_H <= clip_top || ry >= clip_bot {
                continue;
            }
            let editing_this = s.cal_editing_id == Some(item.id);
            if editing_this {
                round_alpha_opt(
                    s,
                    fx,
                    ry,
                    fw,
                    AGENDA_ROW_H - 2.,
                    8.,
                    rgb(38, 38, 44),
                    or,
                    dx,
                );
            }
            let row_close_a = if s.cal_anim.row_hover.last == idx as i32 {
                s.cal_anim.row_hover.a.clamp(0., 1.)
            } else {
                0.
            };
            let time = if item.start_time.is_empty() {
                "All day"
            } else {
                item.start_time.as_str()
            };
            text_opt(
                dc,
                s,
                3,
                time,
                SECONDARY,
                fx + 8.,
                ry,
                48.,
                AGENDA_ROW_H - 2.,
                false,
                or,
                dx,
            );
            let title_w = if row_close_a > 0.05 {
                fw - 84.
            } else {
                fw - 64.
            };
            text_opt(
                dc,
                s,
                2,
                &item.title,
                WHITE,
                fx + 58.,
                ry,
                title_w,
                AGENDA_ROW_H - 2.,
                false,
                or,
                dx,
            );
            if row_close_a > 0.01 {
                draw_close_button_t(
                    s,
                    fx + fw - 12.,
                    ry + 13.,
                    s.cal_anim.del_hover_t.clamp(0., 1.),
                    or * row_close_a,
                    dx,
                );
            }
        }
        r_ref.reset_clip();
        SelectClipRgn(dc, null_mut());
        let hidden = schedules.len().saturating_sub(s.cal_scroll + rows);
        // Shown once the composer has settled, so it never sits on top of a sliding row.
        if hidden > 0 && (c < 0.02 || c > 0.98) {
            let more = format!("{} more \u{00b7} scroll", hidden);
            let y = list_y + rows as f64 * AGENDA_ROW_H;
            text_opt(dc, s, 3, &more, TERTIARY, fx, y, fw, 16., true, o * p, dx);
        }
    }

    // Vertical separator
    round_opt(s, 222., 42., 1., 206., 0.5, rgb(40, 40, 44), o, dx);

    // 2. Right pane: Month Grid & Navigation (x: 230. .. 420.)
    let (ox, oy) = s.offset();
    let r_ref = s.renderer.as_ref().unwrap();
    let (out_o, out_dx, in_o, in_dx) = cal_month_mix(s.cal_anim.month_t, s.cal_anim.month_dir);

    // Header navigation (y: 40. .. 62.) — clipped month label transitions directionally.
    IntersectClipRect(
        dc,
        s.px(256. + dx + ox),
        s.px(38. + oy),
        s.px(392. + dx + ox),
        s.px(64. + oy),
    );
    if out_o > 0.005 && s.cal_anim.from_month != (s.calendar.view_year, s.calendar.view_month) {
        let (fy, fm) = s.cal_anim.from_month;
        let old_label = format!("{} {}", months[(fm as usize).clamp(1, 12) - 1], fy);
        text_opt(
            dc,
            s,
            0,
            &old_label,
            WHITE,
            258.,
            40.,
            132.,
            22.,
            true,
            o * out_o,
            dx + out_dx,
        );
    }
    if in_o > 0.005 {
        let vm = (s.calendar.view_month as usize).clamp(1, 12);
        let m_label = format!("{} {}", months[vm - 1], s.calendar.view_year);
        text_opt(
            dc,
            s,
            0,
            &m_label,
            WHITE,
            258.,
            40.,
            132.,
            22.,
            true,
            o * in_o,
            dx + in_dx,
        );
    }
    SelectClipRgn(dc, null_mut());

    let prev_h = s.cal_anim.nav_hover[0].clamp(0., 1.);
    if prev_h > 0.005 {
        round_alpha_opt(s, 232., 40., 22., 22., 5., WHITE, 0.13 * prev_h * o, dx);
    }
    text_opt(
        dc,
        s,
        0,
        "‹",
        blend_color(SECONDARY, WHITE, prev_h),
        232. - prev_h,
        38.,
        22.,
        22.,
        true,
        o,
        dx,
    );

    let next_h = s.cal_anim.nav_hover[1].clamp(0., 1.);
    if next_h > 0.005 {
        round_alpha_opt(s, 394., 40., 22., 22., 5., WHITE, 0.13 * next_h * o, dx);
    }
    text_opt(
        dc,
        s,
        0,
        "›",
        blend_color(SECONDARY, WHITE, next_h),
        394. + next_h,
        38.,
        22.,
        22.,
        true,
        o,
        dx,
    );

    // Weekday labels (y: 66.)
    let col = 26.;
    let gx = CAL_W - 24. - col * 7.;
    for (i, label) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
        text_opt(
            dc,
            s,
            3,
            label,
            TERTIARY,
            gx + i as f64 * col,
            66.,
            col,
            16.,
            true,
            o,
            dx,
        );
    }

    // Days grid (y: 84. .. 218.) — dual-clipped GDI + GDI+ directional month transition.
    IntersectClipRect(
        dc,
        s.px(226. + dx + ox),
        s.px(80. + oy),
        s.px(CAL_W - 14. + dx + ox),
        s.px(222. + oy),
    );
    r_ref.set_clip(226. + dx + ox, 80. + oy, CAL_W - 14. - 226., 222. - 80.);
    if s.cal_anim.day_hover.a > 0.001 && in_o > 0.005 {
        pill_alpha_opt(
            s,
            s.cal_anim.day_hover.x,
            s.cal_anim.day_hover.y,
            20.,
            20.,
            WHITE,
            0.13 * s.cal_anim.day_hover.a.clamp(0., 1.) * o * in_o,
            dx + in_dx,
        );
    }
    if out_o > 0.005 && s.cal_anim.from_month != (s.calendar.view_year, s.calendar.view_month) {
        draw_calendar_month_grid(
            dc,
            s,
            &now,
            s.cal_anim.from_month.0,
            s.cal_anim.from_month.1,
            gx,
            col,
            dx + out_dx,
            o * out_o,
        );
    }
    if in_o > 0.005 {
        draw_calendar_month_grid(
            dc,
            s,
            &now,
            s.calendar.view_year,
            s.calendar.view_month,
            gx,
            col,
            dx + in_dx,
            o * in_o,
        );
    }
    r_ref.reset_clip();
    SelectClipRgn(dc, null_mut());

    // "Today" button below calendar grid (y: 224. .. 246.)
    let today_h = s.cal_anim.nav_hover[2].clamp(0., 1.);
    let today_btn_bg = blend_color(rgb(28, 28, 32), rgb(48, 48, 54), today_h);
    pill_opt(s, 350., 224., 66., 22., today_btn_bg, o, dx);
    text_opt(
        dc,
        s,
        3,
        "Today",
        blend_color(SECONDARY, WHITE, today_h),
        350.,
        224.,
        66.,
        22.,
        true,
        o,
        dx,
    );
}
unsafe fn shelf_page(dc: Handle, s: &State, dx: f64, o: f64) {
    if s.web_drop_rx.is_some() {
        text_opt(
            dc,
            s,
            3,
            "Downloading image...",
            SECONDARY,
            24.,
            42.,
            page_w(TAB_SHELF) - 48.,
            18.,
            false,
            o,
            dx,
        );
    }
    if let Some(folder_idx) = s.active_folder {
        if folder_idx < s.shelf_items.len() && s.shelf_items[folder_idx].is_group() {
            let ft = s.shelf_anim.folder_t.clamp(0., 1.);
            let bx = s.breadcrumb_x() - (1. - ft) * 8.;
            let bo = o * ft;
            let bc_h = s.shelf_anim.breadcrumb_hover.clamp(0., 1.);
            if bc_h > 0.005 {
                let alpha = if s.pressed == 120 { 0.16 } else { 0.11 } * bc_h * bo;
                pill_alpha_opt(s, bx, 10., 130., 24., WHITE, alpha, dx);
            }
            let label = format!("‹  Shelf  /  {}", s.shelf_items[folder_idx].name);
            text_opt(
                dc,
                s,
                2,
                &label,
                blend_color(SECONDARY, WHITE, bc_h),
                bx,
                12.,
                130.,
                20.,
                true,
                bo,
                dx,
            );
        }
    }
    let items = s.current_items();
    if items.is_empty() {
        let (zx, zy, zw, zh) = (24., CARD_Y, EXP_W - 48., EXP_H - 16. - CARD_Y);
        let dh = s.shelf_anim.drop_hover.clamp(0., 1.);
        let border = blend_color(rgb(46, 46, 50), rgb(82, 82, 88), dh);
        let fill = if s.pressed == 200 && dh > 0.1 {
            rgb(24, 24, 26)
        } else {
            blend_color(rgb(8, 8, 9), rgb(18, 18, 22), dh)
        };
        round_opt(s, zx, zy, zw, zh, 16., border, o, dx);
        round_opt(s, zx + 1., zy + 1., zw - 2., zh - 2., 15., fill, o, dx);
        icon_opt(
            s,
            4,
            EXP_W / 2. - 12.,
            zy + 30. - dh * 1.5,
            blend_color(SECONDARY, WHITE, dh),
            o,
            dx,
        );
        text_opt(
            dc,
            s,
            0,
            "Drop files here",
            WHITE,
            zx,
            zy + 60.,
            zw,
            22.,
            true,
            o,
            dx,
        );
        text_opt(
            dc,
            s,
            2,
            "or click to choose files",
            SECONDARY,
            zx,
            zy + 82.,
            zw,
            18.,
            true,
            o,
            dx,
        );
        return;
    }
    let count = items.len();
    let total_w = count as f64 * CARD_W + (count.saturating_sub(1)) as f64 * CARD_GAP;
    let start_x = if count <= 4 {
        (EXP_W - total_w) / 2.
    } else {
        24. - s.shelf_anim.scroll_pos
    };
    let ft = s.shelf_anim.folder_t.clamp(0., 1.);
    let folder_o = o * (0.35 + 0.65 * ft);
    let folder_dy = (1. - ft) * 6.;
    let (ox, oy) = s.offset();
    let r_ref = s.renderer.as_ref().unwrap();
    if count > 4 {
        IntersectClipRect(
            dc,
            s.px(16. + dx + ox),
            s.px(CARD_Y - 6. + oy),
            s.px(EXP_W - 16. + dx + ox),
            s.px(CARD_Y + CARD_H + 10. + oy),
        );
        r_ref.set_clip(16. + dx + ox, CARD_Y - 6. + oy, EXP_W - 32., CARD_H + 16.);
    }
    if !s.is_dragging && s.shelf_anim.card_hover.a > 0.001 && s.shelf_anim.card_hover.w > 0. {
        round_alpha_opt(
            s,
            s.shelf_anim.card_hover.x,
            s.shelf_anim.card_hover.y + folder_dy,
            s.shelf_anim.card_hover.w,
            s.shelf_anim.card_hover.h,
            14.,
            WHITE,
            0.10 * s.shelf_anim.card_hover.a.clamp(0., 1.) * folder_o,
            dx,
        );
    }
    for (idx, item) in items.iter().enumerate() {
        let card_x = start_x + idx as f64 * (CARD_W + CARD_GAP);
        let card_y = CARD_Y + folder_dy;
        if card_x + CARD_W < 0. || card_x > EXP_W {
            continue;
        }
        let edge_fade = if count > 4 {
            let left_f = ((card_x - 2.) / 22.).clamp(0., 1.);
            let right_f = ((EXP_W - 2. - (card_x + CARD_W)) / 22.).clamp(0., 1.);
            left_f * right_f
        } else {
            1.
        };
        let is_drag_source =
            s.is_dragging && s.drag_source == Some(idx) && s.active_folder.is_none();
        let co = if is_drag_source {
            folder_o * 0.3 * edge_fade
        } else {
            folder_o * edge_fade
        };
        if co <= 0.005 {
            continue;
        }
        let is_drop_target = s.active_folder.is_none()
            && (s.drag_target == Some(idx) || s.ole_drag_target == Some(idx));
        if is_drop_target {
            round_alpha_opt(s, card_x, card_y, CARD_W, CARD_H, 14., BLUE, 0.22 * co, dx);
            stroke_round_alpha_opt(
                s,
                card_x + 1.,
                card_y + 1.,
                CARD_W - 2.,
                CARD_H - 2.,
                13.,
                2.,
                BLUE,
                co,
                dx,
            );
        }
        shelf_tile(dc, s, item, card_x, card_y, co, dx);
        let close_a = if !s.is_dragging && s.shelf_anim.card_hover.last == idx as i32 {
            s.shelf_anim.card_hover.a.clamp(0., 1.)
        } else {
            0.
        };
        if close_a > 0.01 {
            draw_close_button_t(
                s,
                card_x + CLOSE_DX,
                card_y + CLOSE_DY,
                s.shelf_anim.rem_hover_t.clamp(0., 1.),
                co * close_a,
                dx,
            );
        }
    }
    if count > 4 {
        r_ref.reset_clip();
        SelectClipRgn(dc, null_mut());
    }
    if s.is_dragging && s.active_folder.is_none() {
        if let Some(src_idx) = s.drag_source {
            if src_idx < s.shelf_items.len() {
                let (mx, my) = s.drag_current_pos;
                let (fx, fy) = (mx - CARD_W * 0.5, my - CARD_H * 0.5);
                round_opt(
                    s,
                    fx,
                    fy,
                    CARD_W,
                    CARD_H,
                    14.,
                    rgb(44, 44, 48),
                    0.96 * o,
                    0.,
                );
                shelf_tile(dc, s, &s.shelf_items[src_idx], fx, fy, 0.96 * o, 0.);
            }
        }
    }
}
unsafe fn ring_opt(
    s: &State,
    cx: f64,
    cy: f64,
    r: f64,
    w: f64,
    start: f64,
    sweep: f64,
    color: u32,
    opacity: f64,
    extra_dx: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    let (dx, dy) = s.offset();
    let r_ref = s.renderer.as_ref().unwrap();
    if opacity >= 0.999 {
        r_ref.ring(cx + dx + extra_dx, cy + dy, r, w, start, sweep, color);
    } else {
        r_ref.ring_alpha(
            cx + dx + extra_dx,
            cy + dy,
            r,
            w,
            start,
            sweep,
            color,
            opacity,
        );
    }
}
unsafe fn text_width(dc: Handle, s: &State, font: usize, label: &str) -> f64 {
    SelectObject(dc, s.fonts[font]);
    let mut wide = s.text_buffer.borrow_mut();
    wide.clear();
    wide.extend(label.encode_utf16());
    let mut size = Size { x: 0, y: 0 };
    GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut size);
    size.x as f64 / s.scale
}
/// Text in the collapsed notch: no reveal offset, vertically centered in the strip.
unsafe fn collapsed_text(
    dc: Handle,
    s: &State,
    font: usize,
    label: &str,
    color: u32,
    x: f64,
    w: f64,
    align: u32,
    opacity: f64,
) {
    if opacity <= 0.001 {
        return;
    }
    SelectObject(dc, s.fonts[font]);
    SetTextColor(dc, color);
    let left = s.px(x);
    let rect = Rect {
        left,
        top: 0,
        right: left + s.px(w),
        bottom: s.px(COL_H),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    buffer.extend(label.encode_utf16());
    cached_text(dc, s, &buffer, rect, 0x8824 | align, opacity);
}
/// One lyric line centered in the collapsed notch, offset vertically by `dy`; an empty line shows three dots.
unsafe fn collapsed_line(dc: Handle, s: &State, text: &str, x: f64, w: f64, dy: f64, opacity: f64) {
    if opacity <= 0.001 {
        return;
    }
    if text.is_empty() {
        let r = s.renderer.as_ref().unwrap();
        for k in 0..3 {
            r.round_alpha(
                x + w / 2. - 12. + k as f64 * 9.,
                COL_H / 2. - 3. + dy,
                6.,
                6.,
                3.,
                WHITE,
                opacity * 0.8,
            );
        }
        return;
    }
    SelectObject(dc, s.fonts[7]);
    SetTextColor(dc, WHITE);
    let left = s.px(x);
    let top = s.px(dy);
    let rect = Rect {
        left,
        top,
        right: left + s.px(w),
        bottom: top + s.px(COL_H),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    buffer.extend(text.encode_utf16());
    cached_text(dc, s, &buffer, rect, 0x8825, opacity);
}
fn mmss(secs: f64) -> String {
    let t = secs.ceil().max(0.) as i64;
    format!("{}:{:02}", t / 60, t % 60)
}
fn phase_color(phase: tasks::Phase) -> u32 {
    if phase == tasks::Phase::Focus {
        ORANGE
    } else {
        GREEN
    }
}
fn phase_label(phase: tasks::Phase) -> &'static str {
    match phase {
        tasks::Phase::Focus => "Focus",
        tasks::Phase::Short => "Break",
        tasks::Phase::Long => "Long Break",
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum IslandClickAction {
    None,
    FocusMusic,
    FocusPomo,
    OpenTab(usize),
}
fn island_hover_should_expand(is_island: bool, hit: island::IslandHit) -> bool {
    !is_island || matches!(hit, island::IslandHit::MainPill)
}
fn island_click_action(
    hit: island::IslandHit,
    slots: island::IslandSlots,
    current_tab: usize,
) -> IslandClickAction {
    match hit {
        island::IslandHit::LeftBubble(island::BubbleKind::Notif)
        | island::IslandHit::RightBubble(island::BubbleKind::Notif) => {
            IslandClickAction::OpenTab(TAB_NOTIF)
        }
        island::IslandHit::LeftBubble(island::BubbleKind::Music)
        | island::IslandHit::RightBubble(island::BubbleKind::Music) => {
            IslandClickAction::FocusMusic
        }
        island::IslandHit::LeftBubble(island::BubbleKind::Pomo)
        | island::IslandHit::RightBubble(island::BubbleKind::Pomo) => IslandClickAction::FocusPomo,
        island::IslandHit::LeftBubble(island::BubbleKind::None)
        | island::IslandHit::RightBubble(island::BubbleKind::None)
        | island::IslandHit::Gap => IslandClickAction::None,
        island::IslandHit::MainPill => {
            if slots.center_pomo {
                IslandClickAction::OpenTab(TAB_POMO)
            } else if slots.center_music {
                IslandClickAction::OpenTab(TAB_MUSIC)
            } else {
                IslandClickAction::OpenTab(current_tab)
            }
        }
    }
}
/// Pomodoro length stepper, right of the status line.
const POMO_STEP_X: f64 = 416. - 72.;
const POMO_STEP_Y: f64 = 100.;
const POMO_STEP_W: f64 = 72.;
const POMO_STEP_H: f64 = 26.;
fn pomo_hit(x: f64, y: f64) -> i32 {
    let sw = 224. / 3.;
    if (46. ..74.).contains(&y) && (192. ..416.).contains(&x) {
        return 4000 + ((x - 192.) / sw).floor().min(2.) as i32;
    }
    if (POMO_STEP_Y..POMO_STEP_Y + POMO_STEP_H).contains(&y)
        && (POMO_STEP_X..POMO_STEP_X + POMO_STEP_W).contains(&x)
    {
        return if x < POMO_STEP_X + POMO_STEP_W / 2. {
            4020
        } else {
            4021
        };
    }
    if (136. ..172.).contains(&y) {
        if (192. ..296.).contains(&x) {
            return 4010;
        }
        if (312. ..416.).contains(&x) {
            return 4011;
        }
    }
    -1
}
// Apple Reminders-style list: a rounded input field, then rows with a circular checkbox.
unsafe fn input_text(
    dc: Handle,
    s: &State,
    editor: &todo_input::Editor,
    text: &str,
    placeholder: &str,
    editing: bool,
    font: usize,
    tx: f64,
    fy: f64,
    tw: f64,
    fh: f64,
    dx: f64,
    o: f64,
) {
    let total = text_width(dc, s, font, text);
    let caret = text_width(dc, s, font, &text[..editor.caret]);
    let scroll = editor.viewport(caret, total, tw - 3.);
    let selected = editor.selection();
    if editing && !selected.is_empty() {
        let left = (text_width(dc, s, font, &text[..selected.start]) - scroll).clamp(0., tw);
        let right = (text_width(dc, s, font, &text[..selected.end]) - scroll).clamp(0., tw);
        round_opt(
            s,
            tx + left,
            fy + 5.,
            right - left,
            fh - 10.,
            2.,
            BLUE,
            o,
            dx,
        );
    }
    let saved = SaveDC(dc);
    if saved != 0 {
        let (ox, oy) = s.offset();
        IntersectClipRect(
            dc,
            s.px(tx + ox + dx),
            s.px(fy + oy),
            s.px(tx + tw + ox + dx),
            s.px(fy + fh + oy),
        );
        if text.is_empty() {
            text_opt(
                dc,
                s,
                font,
                placeholder,
                TERTIARY,
                tx,
                fy,
                tw,
                fh,
                false,
                o,
                dx,
            );
        } else {
            let (start, end, prefix_w) =
                todo_input::Editor::visible_range(text, scroll, total, tw, |prefix| {
                    text_width(dc, s, font, prefix)
                });
            let slice = &text[start..end];
            let slice_w = if start == 0 && end == text.len() {
                total
            } else {
                text_width(dc, s, font, slice)
            };
            text_opt(
                dc,
                s,
                font,
                slice,
                WHITE,
                tx - scroll + prefix_w,
                fy,
                slice_w + 4.,
                fh,
                false,
                o,
                dx,
            );
        }
        RestoreDC(dc, saved);
    }
    if editing && (s.clock.elapsed().as_secs_f64() * 2.) as i64 % 2 == 0 {
        round_opt(
            s,
            tx + (caret - scroll).clamp(0., tw - 2.) + 1.,
            fy + 7.,
            1.6,
            fh - 14.,
            0.8,
            BLUE,
            o,
            dx,
        );
    }
}
unsafe fn todo_page(dc: Handle, s: &State, dx: f64, o: f64) {
    let (fx, fy, fw, fh) = (24., 44., TODO_W - 48., 30.);
    let ft = s.todo_anim.focus_t.clamp(0., 1.);
    let todo_hover = s.todo_anim.input_hover.clamp(0., 1.);
    let bg = blend_color(rgb(28, 28, 30), rgb(38, 38, 42), todo_hover);
    let inner_bg = blend_color(bg, rgb(30, 30, 32), ft);
    glass_surface_opt(
        s,
        fx,
        fy,
        fw,
        fh,
        10.,
        inner_bg,
        0.08 + 0.04 * todo_hover + 0.02 * ft,
        o,
        dx,
    );
    if ft > 0.001 {
        stroke_round_alpha_opt(
            s,
            fx + 0.75,
            fy + 0.75,
            fw - 1.5,
            fh - 1.5,
            9.25,
            1.5,
            BLUE,
            o * ft,
            dx,
        );
    }
    let plus = blend_color(TERTIARY, BLUE, ft);
    round_opt(s, fx + 10., fy + 14., 10., 2., 1., plus, o, dx);
    round_opt(s, fx + 14., fy + 10., 2., 10., 1., plus, o, dx);
    let (tx, tw) = (fx + 28., fw - 40.);
    input_text(
        dc,
        s,
        &s.todo_editor,
        &s.todo_input,
        "Add a task",
        s.todo_editing,
        1,
        tx,
        fy,
        tw,
        fh,
        dx,
        o,
    );
    let n = s.todos.len();
    if n == 0 {
        text_opt(
            dc,
            s,
            1,
            "No tasks yet",
            TERTIARY,
            0.,
            ROW_Y0 + 20.,
            TODO_W,
            22.,
            true,
            o,
            dx,
        );
        text_opt(
            dc,
            s,
            2,
            "Type above and press Enter",
            rgb(72, 72, 76),
            0.,
            ROW_Y0 + 42.,
            TODO_W,
            18.,
            true,
            o,
            dx,
        );
        return;
    }
    let (ox, oy) = s.offset();
    let list_top = ROW_Y0;
    let list_bot = ROW_Y0 + TODO_ROWS as f64 * ROW_H;
    let r_ref = s.renderer.as_ref().unwrap();
    IntersectClipRect(
        dc,
        s.px(16. + dx + ox),
        s.px(list_top - 2. + oy),
        s.px(TODO_W - 16. + dx + ox),
        s.px(list_bot + 2. + oy),
    );
    r_ref.set_clip(
        16. + dx + ox,
        list_top - 2. + oy,
        TODO_W - 32.,
        list_bot - list_top + 4.,
    );
    if s.todo_anim.row_hover.a > 0.001 && s.todo_anim.row_hover.w > 0. {
        round_alpha_opt(
            s,
            s.todo_anim.row_hover.x,
            s.todo_anim.row_hover.y,
            s.todo_anim.row_hover.w,
            s.todo_anim.row_hover.h,
            8.,
            WHITE,
            0.09 * s.todo_anim.row_hover.a.clamp(0., 1.) * o,
            dx,
        );
    }
    let sp = s.todo_anim.scroll_pos;
    let first_idx = (sp.floor() as isize - 1).max(0) as usize;
    let last_idx = ((sp.ceil() as usize) + TODO_ROWS + 1).min(n);
    for i in first_idx..last_idx {
        let todo = &s.todos[i];
        let y = ROW_Y0 + (i as f64 - sp) * ROW_H;
        let cy = y + ROW_H / 2.;
        let top_fade = ((y - (list_top - ROW_H * 0.5)) / (ROW_H * 0.5)).clamp(0., 1.);
        let bot_fade = ((list_bot - y) / ROW_H).clamp(0., 1.);
        let ro = o * top_fade * bot_fade;
        if ro <= 0.005 || y + ROW_H <= list_top - 2. || y >= list_bot + 2. {
            continue;
        }
        let close_a = if s.todo_anim.row_hover.last == i as i32 {
            s.todo_anim.row_hover.a.clamp(0., 1.)
        } else {
            0.
        };
        let chk_t = s
            .todo_anim
            .checks
            .get(i)
            .map(|&(t, _)| t.clamp(0., 1.))
            .unwrap_or(if todo.done { 1. } else { 0. });
        if chk_t < 0.995 {
            ring_alpha_opt(
                s,
                36.,
                cy,
                9.,
                1.6,
                0.,
                360.,
                blend_color(rgb(92, 92, 96), SECONDARY, close_a),
                ro * (1. - chk_t),
                dx,
            );
        }
        if chk_t > 0.005 {
            let d = 12. + 6. * chk_t;
            pill_alpha_opt(s, 36. - d / 2., cy - d / 2., d, d, BLUE, ro * chk_t, dx);
            let check_o = ((chk_t - 0.35) / 0.65).clamp(0., 1.);
            if check_o > 0.005 {
                polygon_alpha_opt(
                    s,
                    [
                        (31.4, cy + 0.2),
                        (34.4, cy + 3.4),
                        (40.8, cy - 3.),
                        (39.5, cy - 4.3),
                        (34.4, cy + 0.8),
                        (32.7, cy - 1.1),
                    ],
                    WHITE,
                    ro * check_o,
                    dx,
                );
            }
        }
        text_opt(
            dc,
            s,
            1,
            &todo.text,
            blend_color(WHITE, TERTIARY, chk_t),
            54.,
            y,
            TODO_W - 106.,
            ROW_H,
            false,
            ro,
            dx,
        );
        if close_a > 0.01 {
            draw_close_button_t(
                s,
                400.,
                cy,
                s.todo_anim.del_hover_t.clamp(0., 1.),
                ro * close_a,
                dx,
            );
        }
    }
    r_ref.reset_clip();
    SelectClipRgn(dc, null_mut());
    if n > TODO_ROWS {
        let track = ROW_H * TODO_ROWS as f64;
        let h = (track * TODO_ROWS as f64 / n as f64).max(14.);
        let ratio = (s.todo_anim.scroll_pos / (n - TODO_ROWS) as f64).clamp(0., 1.);
        let y = ROW_Y0 + (track - h) * ratio;
        pill_opt(s, TODO_W - 14., y, 3., h, rgb(72, 72, 76), o, dx);
    }
}
#[repr(C)]
struct QuickShellInfo {
    icon: Handle,
    index: i32,
    attributes: u32,
    display: [u16; 260],
    kind: [u16; 80],
}
#[link(name = "shell32")]
extern "system" {
    fn SHDefExtractIconW(
        path: *const u16,
        index: i32,
        flags: u32,
        large: *mut Handle,
        small: *mut Handle,
        size: u32,
    ) -> i32;
    fn SHGetFileInfoW(
        path: *const u16,
        attrs: u32,
        info: *mut QuickShellInfo,
        size: u32,
        flags: u32,
    ) -> usize;
}
#[link(name = "user32")]
extern "system" {
    fn DestroyIcon(icon: Handle) -> i32;
    fn DrawIconEx(
        dc: Handle,
        x: i32,
        y: i32,
        icon: Handle,
        w: i32,
        h: i32,
        step: u32,
        brush: Handle,
        flags: u32,
    ) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn SearchPathW(
        path: *const u16,
        file: *const u16,
        ext: *const u16,
        size: u32,
        out: *mut u16,
        part: *mut *mut u16,
    ) -> u32;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        key: Handle,
        sub: *const u16,
        val: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> i32;
}
fn quick_icon_target(command: &str) -> String {
    let c = command.trim();
    if let Some(quoted) = c.strip_prefix('"') {
        return quoted.split('"').next().unwrap_or("").into();
    }
    if std::path::Path::new(c).exists() {
        return c.into();
    }
    c.split_whitespace().next().unwrap_or("").into()
}
fn premul_bgra_resize(raw: &[u32], src_w: u32, src_h: u32, dst_size: usize) -> Vec<u32> {
    if src_w == 0 || src_h == 0 || dst_size == 0 || raw.len() < (src_w * src_h) as usize {
        return vec![];
    }
    // Convert straight/legacy pixels to premultiplied RGBA before resizing so transparent neighbors
    // do not cause alpha^2 dark edge halos.
    let straight = raw.iter().any(|&p| {
        let a = p >> 24;
        (p >> 16 & 255) > a || (p >> 8 & 255) > a || (p & 255) > a
    });
    let all_clear = raw.iter().all(|&p| p >> 24 == 0);
    let premul = image::RgbaImage::from_fn(src_w, src_h, |x, y| {
        let p = raw[(y * src_w + x) as usize];
        let a = if all_clear { 255 } else { (p >> 24) as u8 };
        let ch = |c: u32| -> u8 {
            if all_clear {
                c as u8
            } else if straight {
                ((c * a as u32 + 127) / 255) as u8
            } else {
                (c as u8).min(a)
            }
        };
        image::Rgba([ch(p >> 16 & 255), ch(p >> 8 & 255), ch(p & 255), a])
    });
    let resized = if src_w == dst_size as u32 && src_h == dst_size as u32 {
        premul
    } else {
        image::imageops::resize(
            &premul,
            dst_size as u32,
            dst_size as u32,
            image::imageops::FilterType::CatmullRom,
        )
    };
    resized
        .pixels()
        .map(|p| {
            let a = p[3] as u32;
            let r = (p[0] as u32).min(a);
            let g = (p[1] as u32).min(a);
            let b = (p[2] as u32).min(a);
            (a << 24) | (r << 16) | (g << 8) | b
        })
        .collect()
}
unsafe fn hbitmap_to_premul_bgra(
    bitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    dst_size: usize,
) -> Option<Vec<u32>> {
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC as WinCreateDC, DeleteDC as WinDeleteDC, GetDIBits, BITMAPINFO,
        BITMAPINFOHEADER, DIB_RGB_COLORS,
    };
    let dc = WinCreateDC(None);
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    if GetDIBits(dc, bitmap, 0, 0, None, &mut info, DIB_RGB_COLORS) == 0 {
        let _ = WinDeleteDC(dc);
        return None;
    }
    let (w, h) = (info.bmiHeader.biWidth, info.bmiHeader.biHeight.abs());
    if w <= 0 || h <= 0 || w > 1024 || h > 1024 {
        let _ = WinDeleteDC(dc);
        return None;
    }
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = 0;
    info.bmiHeader.biHeight = -h;
    let mut raw = vec![0u32; (w * h) as usize];
    let lines = GetDIBits(
        dc,
        bitmap,
        0,
        h as u32,
        Some(raw.as_mut_ptr().cast()),
        &mut info,
        DIB_RGB_COLORS,
    );
    let _ = WinDeleteDC(dc);
    if lines == 0 {
        return None;
    }
    Some(premul_bgra_resize(&raw, w as u32, h as u32, dst_size))
}
unsafe fn resolve_quick_path(target: &str) -> Option<Vec<u16>> {
    if target.is_empty() {
        return None;
    }
    if std::path::Path::new(target).exists() {
        return Some(wide(target));
    }
    let path = wide(target);
    let mut out = [0u16; 32768];
    let n = SearchPathW(
        std::ptr::null(),
        path.as_ptr(),
        wide(".exe").as_ptr(),
        out.len() as u32,
        out.as_mut_ptr(),
        null_mut(),
    );
    if n > 0 && (n as usize) < out.len() {
        return Some(out[..n as usize + 1].to_vec());
    }
    // Resolve desktop apps registered in App Paths (e.g. chrome.exe, msedge.exe) that aren't on PATH.
    let mut names = vec![target.to_string()];
    if !target.contains('.') {
        names.push(format!("{target}.exe"));
    }
    for root in [0x80000001usize as Handle, 0x80000002usize as Handle] {
        for name in &names {
            let sub = wide(&format!(
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{name}"
            ));
            let mut buf = [0u16; 1024];
            let mut bytes = (buf.len() * 2) as u32;
            if RegGetValueW(
                root,
                sub.as_ptr(),
                std::ptr::null(),
                0x2,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            ) == 0
                && bytes >= 2
            {
                let len = (bytes as usize / 2).saturating_sub(1);
                let found = String::from_utf16_lossy(&buf[..len])
                    .trim_matches('"')
                    .to_string();
                if std::path::Path::new(&found).exists() {
                    return Some(wide(&found));
                }
            }
        }
    }
    None
}
unsafe fn shell_image_factory_icon(path: &[u16], dst_size: usize) -> Option<Vec<u32>> {
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::SIZE,
            Graphics::Gdi::DeleteObject as WinDeleteObject,
            UI::Shell::{
                IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
                SIIGBF_ICONONLY,
            },
        },
    };
    let factory: IShellItemImageFactory =
        SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok()?;
    let req = (dst_size * 2).clamp(96, 256) as i32;
    let bitmap = factory
        .GetImage(
            SIZE { cx: req, cy: req },
            SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
        )
        .ok()?;
    let pixels = hbitmap_to_premul_bgra(bitmap, dst_size);
    let _ = WinDeleteObject(bitmap);
    pixels
}
unsafe fn apps_folder_icon(aumid: &str, dst_size: usize) -> Option<Vec<u32>> {
    use windows::{
        core::{Interface, HSTRING},
        Win32::{
            Foundation::SIZE,
            Graphics::Gdi::DeleteObject as WinDeleteObject,
            UI::Shell::{
                FOLDERID_AppsFolder, IShellItem, IShellItemImageFactory, SHCreateItemInKnownFolder,
                KF_FLAG_DEFAULT, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
            },
        },
    };
    let item: IShellItem =
        SHCreateItemInKnownFolder(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, &HSTRING::from(aumid))
            .ok()?;
    let factory: IShellItemImageFactory = item.cast().ok()?;
    let req = (dst_size * 2).clamp(96, 256) as i32;
    let bitmap = factory
        .GetImage(
            SIZE { cx: req, cy: req },
            SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
        )
        .ok()?;
    let pixels = hbitmap_to_premul_bgra(bitmap, dst_size);
    let _ = WinDeleteObject(bitmap);
    pixels
}
unsafe fn hicon_to_premul_bgra(icon: Handle, fallback_px: i32, dst_size: usize) -> Vec<u32> {
    use windows::Win32::{
        Graphics::Gdi::{
            CreateCompatibleDC as WinCreateDC, DeleteDC as WinDeleteDC,
            DeleteObject as WinDeleteObject, GetDIBits, BITMAPINFO, BITMAPINFOHEADER,
            DIB_RGB_COLORS,
        },
        UI::WindowsAndMessaging::{GetIconInfo, HICON, ICONINFO},
    };
    let mut px = fallback_px.clamp(16, 256);
    let mut ii = ICONINFO::default();
    if GetIconInfo(HICON(icon), &mut ii).is_ok() {
        let bmp = if !ii.hbmColor.is_invalid() {
            ii.hbmColor
        } else {
            ii.hbmMask
        };
        if !bmp.is_invalid() {
            let probe_dc = WinCreateDC(None);
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            if GetDIBits(probe_dc, bmp, 0, 0, None, &mut bi, DIB_RGB_COLORS) != 0 {
                let nat = bi.bmiHeader.biWidth.max(bi.bmiHeader.biHeight.abs());
                if nat >= 16 {
                    px = nat.min(256);
                }
            }
            let _ = WinDeleteDC(probe_dc);
        }
        if !ii.hbmColor.is_invalid() {
            let _ = WinDeleteObject(ii.hbmColor);
        }
        if !ii.hbmMask.is_invalid() {
            let _ = WinDeleteObject(ii.hbmMask);
        }
    }
    let dc = CreateCompatibleDC(null_mut());
    let bitmap_info = BitmapInfo {
        size: 40,
        width: px,
        height: -px,
        planes: 1,
        bits: 32,
        compression: 0,
        bytes: 0,
        x: 0,
        y: 0,
        used: 0,
        important: 0,
    };
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &bitmap_info, 0, &mut bits, null_mut(), 0);
    if bitmap.is_null() || bits.is_null() {
        DeleteDC(dc);
        return vec![];
    }
    let old = SelectObject(dc, bitmap);
    let count = (px as usize) * (px as usize);
    std::ptr::write_bytes(bits, 0, count * 4);
    DrawIconEx(dc, 0, 0, icon, px, px, 0, null_mut(), 3);
    GdiFlush();
    let mut pixels = std::slice::from_raw_parts(bits.cast::<u32>(), count).to_vec();
    if pixels.iter().all(|&p| p >> 24 == 0) {
        // Legacy non-alpha HICON: recover transparency from the 1-bit mask so corners stay clear.
        std::ptr::write_bytes(bits, 0xff, count * 4);
        DrawIconEx(dc, 0, 0, icon, px, px, 0, null_mut(), 1);
        GdiFlush();
        let mask = std::slice::from_raw_parts(bits.cast::<u32>(), count);
        for (p, &m) in pixels.iter_mut().zip(mask.iter()) {
            if (m & 0x00ffffff) == 0 {
                *p |= 0xff000000;
            } else {
                *p = 0;
            }
        }
    }
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    premul_bgra_resize(&pixels, px as u32, px as u32, dst_size)
}
unsafe fn load_quick_icon(command: &str, size: usize) -> Vec<u32> {
    let target = quick_icon_target(command);
    if target.to_ascii_lowercase().starts_with("ms-settings:") {
        if let Some(px) = apps_folder_icon(
            "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            size,
        ) {
            return px;
        }
    }
    if let Some(path) = resolve_quick_path(&target) {
        if let Some(px) = shell_image_factory_icon(&path, size) {
            return px;
        }
        let req = (size * 2).clamp(64, 256) as u32;
        let mut large = null_mut();
        if SHDefExtractIconW(path.as_ptr(), 0, 0, &mut large, null_mut(), req) >= 0
            && !large.is_null()
        {
            let px = hicon_to_premul_bgra(large, req as i32, size);
            DestroyIcon(large);
            if !px.is_empty() {
                return px;
            }
        }
        let mut info: QuickShellInfo = std::mem::zeroed();
        if SHGetFileInfoW(
            path.as_ptr(),
            0,
            &mut info,
            size_of::<QuickShellInfo>() as u32,
            0x100,
        ) != 0
            && !info.icon.is_null()
        {
            let px = hicon_to_premul_bgra(info.icon, 32, size);
            DestroyIcon(info.icon);
            if !px.is_empty() {
                return px;
            }
        }
    }
    let mut info: QuickShellInfo = std::mem::zeroed();
    if SHGetFileInfoW(
        wide("application.exe").as_ptr(),
        0x80,
        &mut info,
        size_of::<QuickShellInfo>() as u32,
        0x110,
    ) != 0
        && !info.icon.is_null()
    {
        let px = hicon_to_premul_bgra(info.icon, 32, size);
        DestroyIcon(info.icon);
        return px;
    }
    vec![]
}
enum QuickIconState {
    Loading,
    Ready(Option<std::sync::Arc<[u32]>>),
}
enum QuickIconLookup {
    Loading,
    Ready(Option<std::sync::Arc<[u32]>>),
}
struct QuickIconCache {
    map: std::sync::Arc<
        std::sync::Mutex<std::collections::HashMap<String, (usize, QuickIconState)>>,
    >,
    tx: Option<std::sync::mpsc::Sender<(String, usize)>>,
    ready_rx: Option<std::sync::mpsc::Receiver<()>>,
}
impl QuickIconCache {
    fn disabled() -> Self {
        Self {
            map: Default::default(),
            tx: None,
            ready_rx: None,
        }
    }
    fn start(wake: std::sync::Arc<WakeEvent>) -> Self {
        let map: std::sync::Arc<
            std::sync::Mutex<std::collections::HashMap<String, (usize, QuickIconState)>>,
        > = Default::default();
        let worker_map = map.clone();
        let (req_tx, req_rx) = std::sync::mpsc::channel::<(String, usize)>();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("wisp-quick-icons".into())
            .spawn(move || unsafe {
                let ole_ok = OleInitialize(null_mut()) >= 0;
                while let Ok((command, size)) = req_rx.recv() {
                    let pixels = load_quick_icon(&command, size);
                    let ready = if pixels.len() == size * size {
                        Some(std::sync::Arc::<[u32]>::from(pixels))
                    } else {
                        None
                    };
                    if let Ok(mut guard) = worker_map.lock() {
                        if let Some(entry) = guard.get_mut(&command) {
                            if entry.0 == size {
                                entry.1 = QuickIconState::Ready(ready);
                            }
                        }
                    }
                    if ready_tx.send(()).is_err() {
                        break;
                    }
                    wake.signal();
                }
                if ole_ok {
                    OleUninitialize();
                }
            })
            .ok();
        Self {
            map,
            tx: Some(req_tx),
            ready_rx: Some(ready_rx),
        }
    }
    fn prefetch(&self, command: &str, size: usize) {
        let _ = self.get_or_request(command, size);
    }
    fn get_or_request(&self, command: &str, size: usize) -> QuickIconLookup {
        let Ok(mut guard) = self.map.lock() else {
            return QuickIconLookup::Ready(None);
        };
        if let Some((cached_size, state)) = guard.get(command) {
            if *cached_size == size {
                return match state {
                    QuickIconState::Loading => QuickIconLookup::Loading,
                    QuickIconState::Ready(px) => QuickIconLookup::Ready(px.clone()),
                };
            }
        }
        let Some(tx) = &self.tx else {
            return QuickIconLookup::Ready(None);
        };
        if guard.len() >= 256 {
            guard.clear();
        }
        let owned = command.to_string();
        guard.insert(owned.clone(), (size, QuickIconState::Loading));
        let _ = tx.send((owned, size));
        QuickIconLookup::Loading
    }
    fn poll_ready(&self) -> bool {
        let Some(rx) = &self.ready_rx else {
            return false;
        };
        let mut any = false;
        while rx.try_recv().is_ok() {
            any = true;
        }
        any
    }
}
unsafe fn draw_quick_icon(s: &State, command: &str, x: f64, y: f64, opacity: f64, extra_dx: f64) {
    let opacity = opacity.clamp(0., 1.);
    if opacity <= 0. {
        return;
    }
    let size = (30. * s.scale).round().max(1.) as usize;
    let pixels = match s.quick_icons.get_or_request(command, size) {
        QuickIconLookup::Ready(Some(px)) => px,
        QuickIconLookup::Ready(None) => return,
        QuickIconLookup::Loading => {
            round_opt(
                s,
                x,
                y,
                30.,
                30.,
                7.,
                rgb(42, 42, 46),
                opacity * 0.7,
                extra_dx,
            );
            return;
        }
    };
    if pixels.len() != size * size {
        return;
    }
    let (ox, oy) = s.offset();
    let left = ((x + ox + extra_dx) * s.scale).round() as i32;
    let top = ((y + oy) * s.scale).round() as i32;
    let op = (opacity * 255.).round() as u32;
    if op == 0 {
        return;
    }
    let max_y = (DIB_H * s.scale).ceil() as i32;
    for dy in 0..size {
        let py = top + dy as i32;
        if py < 0 || py >= max_y {
            continue;
        }
        let row_dst = s.pixels.add(py as usize * s.stride);
        let row_src = dy * size;
        for dx in 0..size {
            let px = left + dx as i32;
            if px < 0 || px as usize >= s.stride {
                continue;
            }
            let src = pixels[row_src + dx];
            let a = src >> 24;
            if a == 0 {
                continue;
            }
            let alpha = (a * op + 127) / 255;
            if alpha == 0 {
                continue;
            }
            let inv = 255 - alpha;
            let dst = row_dst.add(px as usize);
            let d = *dst;
            let sr = (((src >> 16) & 255) * op + 127) / 255;
            let sg = (((src >> 8) & 255) * op + 127) / 255;
            let sb = ((src & 255) * op + 127) / 255;
            let out_a = (alpha + (((d >> 24) & 255) * inv + 127) / 255).min(255);
            let r = (sr + (((d >> 16) & 255) * inv + 127) / 255).min(out_a);
            let g = (sg + (((d >> 8) & 255) * inv + 127) / 255).min(out_a);
            let b = (sb + ((d & 255) * inv + 127) / 255).min(out_a);
            *dst = (out_a << 24) | (r << 16) | (g << 8) | b;
        }
    }
}
/// Non-overlapping fade and subtle vertical slide for the Quick Access grid <-> "+ Add" composer transition.
/// Returns `(grid_opacity, grid_dy, form_opacity, form_dy)` for `t` in `0.0..=1.0`.
fn quick_add_mix(t: f64) -> (f64, f64, f64, f64) {
    let t = t.clamp(0., 1.);
    let ss = |a: f64, b: f64, x: f64| {
        let k = ((x - a) / (b - a)).clamp(0., 1.);
        k * k * (3. - 2. * k)
    };
    let grid_o = 1. - ss(0., 0.38, t);
    let grid_dy = 10. * t;
    let form_o = ss(0.32, 1., t);
    let form_dy = 12. * (1. - t);
    (grid_o, grid_dy, form_o, form_dy)
}
unsafe fn quick_page(dc: Handle, s: &State, dx: f64, o: f64) {
    if o <= 0.001 {
        return;
    }
    let (sx, sy, sw, sh) = (24., 44., QUICK_W - 48. - 72., 30.);
    let (bx, by, bw, bh) = (QUICK_W - 24. - 64., 44., 64., 30.);

    // Search bar background (smooth hover + blue focus ring fade)
    let qft = s.quick_anim.focus_t.clamp(0., 1.);
    let search_hover = s.quick_anim.search_hover.clamp(0., 1.);
    let search_bg = blend_color(rgb(28, 28, 30), rgb(38, 38, 42), search_hover);
    let search_inner_bg = blend_color(search_bg, rgb(30, 30, 32), qft);
    glass_surface_opt(
        s,
        sx,
        sy,
        sw,
        sh,
        10.,
        search_inner_bg,
        0.08 + 0.04 * search_hover + 0.02 * qft,
        o,
        dx,
    );
    if qft > 0.001 {
        stroke_round_alpha_opt(
            s,
            sx + 0.75,
            sy + 0.75,
            sw - 1.5,
            sh - 1.5,
            9.25,
            1.5,
            BLUE,
            o * qft,
            dx,
        );
    }

    // Search icon (icon index 12)
    icon_opt(
        s,
        12,
        sx + 8.,
        sy + 6.,
        blend_color(TERTIARY, BLUE, qft),
        o,
        dx,
    );

    // Search text / placeholder
    let (tx, tw) = (sx + 30., sw - 54.);
    input_text(
        dc,
        s,
        &s.input_editors[1],
        &s.quick_input,
        "Search or run...",
        s.quick_editing,
        1,
        tx,
        sy + 2.,
        tw,
        sh - 4.,
        dx,
        o,
    );
    if !s.quick_input.is_empty() {
        // Clear 'x' button inside search bar
        let clr_h = s.quick_anim.clr_hover.clamp(0., 1.);
        pill_opt(
            s,
            sx + sw - 22.,
            sy + 7.,
            16.,
            16.,
            blend_color(rgb(40, 40, 43), rgb(56, 56, 62), clr_h),
            o,
            dx,
        );
        text_opt(
            dc,
            s,
            3,
            "x",
            blend_color(SECONDARY, WHITE, clr_h),
            sx + sw - 22.,
            sy + 6.,
            16.,
            16.,
            true,
            o,
            dx,
        );
    }

    // "+ Add" or "Cancel" button (smooth color blend, hover, and midpoint label crossfade)
    let add_t = s.quick_add_t.clamp(0., 1.);
    let (grid_o, grid_dy, form_o, form_dy) = quick_add_mix(add_t);
    let add_h = s.quick_anim.add_hover.clamp(0., 1.);
    let add_blue = blend_color(rgb(10, 132, 255), rgb(24, 108, 224), add_h);
    let add_grey = blend_color(rgb(40, 40, 43), rgb(56, 56, 62), add_h);
    let add_bg = blend_color(add_blue, add_grey, add_t);
    pill_opt(s, bx, by, bw, bh, add_bg, o, dx);
    let add_label = if add_t >= 0.5 { "Cancel" } else { "+ Add" };
    let label_o = o * ((add_t - 0.5).abs() * 2.).clamp(0., 1.);
    if label_o > 0.005 {
        text_opt(
            dc,
            s,
            7,
            add_label,
            WHITE,
            bx,
            by + 1.,
            bw,
            bh - 2.,
            true,
            label_o,
            dx,
        );
    }

    // Grid of Quick Access Apps (fades out early while drifting gently down)
    let go = o * grid_o;
    if go > 0.005 {
        let filtered = tasks::filter_quick_items(&s.quick_items, &s.quick_input);
        if filtered.is_empty() {
            glass_surface_opt(
                s,
                24.,
                86. + grid_dy,
                QUICK_W - 48.,
                110.,
                12.,
                rgb(28, 28, 30),
                0.075,
                go,
                dx,
            );
            text_opt(
                dc,
                s,
                0,
                "No matching app found",
                SECONDARY,
                24.,
                108. + grid_dy,
                QUICK_W - 48.,
                24.,
                true,
                go,
                dx,
            );
            let run_hint = format!(
                "Press Enter or click here to run \"{}\"",
                s.quick_input.trim()
            );
            let run_h = s.quick_anim.run_hover.clamp(0., 1.);
            if run_h > 0.005 {
                pill_alpha_opt(
                    s,
                    44.,
                    144. + grid_dy,
                    QUICK_W - 88.,
                    32.,
                    WHITE,
                    0.10 * run_h * go,
                    dx,
                );
            }
            text_opt(
                dc,
                s,
                2,
                &run_hint,
                blend_color(TERTIARY, BLUE, run_h),
                44.,
                146. + grid_dy,
                QUICK_W - 88.,
                28.,
                true,
                go,
                dx,
            );
        } else {
            let start_idx = s.quick_scroll * 2;
            let scroll_offset_y = s.quick_scroll_pos * QUICK_ROW_STEP;
            let unfiltered = s.quick_input.trim().is_empty();
            let dragged = s.quick_drag.filter(|d| d.active).map(|d| d.idx);
            let top_card = dragged.or(s.quick_settling);
            if unfiltered && dragged.is_some() {
                if let Some(slot) = s.quick_drag_hover {
                    if slot >= start_idx && slot < start_idx + 6 {
                        let (tx, gy) = quick_card_pos(slot);
                        let ty = gy - scroll_offset_y + grid_dy;
                        round_opt(
                            s,
                            tx,
                            ty,
                            QUICK_CARD_W,
                            QUICK_CARD_H,
                            10.,
                            rgb(22, 22, 24),
                            go * s.quick_drag_lift,
                            dx,
                        );
                    }
                }
            }
            let total_rows = filtered.len().div_ceil(2);
            let first_row = (s.quick_scroll_pos.floor() as isize - 1).max(0) as usize;
            let last_row = (s.quick_scroll_pos.ceil() as usize + QUICK_ROWS).min(total_rows);
            let vis_start = (first_row * 2).min(filtered.len());
            let vis_end = (last_row * 2).min(filtered.len());
            let mut order: Vec<usize> = (vis_start..vis_end).collect();
            if let Some(tc) = top_card {
                if tc < filtered.len() && !order.contains(&tc) {
                    order.push(tc);
                }
            }
            order.sort_by_key(|idx| Some(*idx) == top_card);
            let bottom_row_y = QUICK_Y0 + (QUICK_ROWS - 1) as f64 * QUICK_ROW_STEP;
            let bottom_clip_y = QUICK_H - QUICK_CARD_H;
            let drag_busy = dragged.is_some() || s.quick_settling.is_some();
            if !drag_busy {
                for &item_idx in &order {
                    let (cx, gy) = if unfiltered && item_idx < s.quick_motion.len() {
                        (s.quick_motion[item_idx].x, s.quick_motion[item_idx].y)
                    } else {
                        quick_card_pos(item_idx)
                    };
                    let cy = gy - scroll_offset_y;
                    let draw_y = cy + grid_dy;
                    let edge_fade = quick_card_edge_fade(cy, bottom_row_y, bottom_clip_y, false);
                    let card_o = go * edge_fade;
                    if card_o <= 0.001 {
                        continue;
                    }
                    glass_surface_opt(
                        s,
                        cx,
                        draw_y,
                        QUICK_CARD_W,
                        QUICK_CARD_H,
                        10.,
                        rgb(28, 28, 30),
                        0.08,
                        card_o,
                        dx,
                    );
                }
                let ch = &s.quick_anim.card_hover;
                if ch.a > 0.001 && ch.w > 0. {
                    let ch_edge = quick_card_edge_fade(ch.y, bottom_row_y, bottom_clip_y, false);
                    let ha = 0.075 * ch.a.clamp(0., 1.) * ch_edge * go;
                    if ha > 0.001 {
                        round_alpha_opt(s, ch.x, ch.y + grid_dy, ch.w, ch.h, 10., WHITE, ha, dx);
                    }
                }
            }
            for item_idx in order {
                let (cx, gy) = if unfiltered && item_idx < s.quick_motion.len() {
                    (s.quick_motion[item_idx].x, s.quick_motion[item_idx].y)
                } else {
                    quick_card_pos(item_idx)
                };
                let cy = gy - scroll_offset_y;
                let draw_y = cy + grid_dy;
                let card_hover_a = if !drag_busy && s.quick_anim.card_hover.last == item_idx as i32
                {
                    s.quick_anim.card_hover.a.clamp(0., 1.)
                } else {
                    0.
                };
                let lifted = Some(item_idx) == top_card && s.quick_drag_lift > 0.01;
                let actively_dragged = dragged == Some(item_idx) && s.quick_drag_lift > 0.01;
                let edge_fade =
                    quick_card_edge_fade(cy, bottom_row_y, bottom_clip_y, actively_dragged);
                let card_o = go * edge_fade;
                if card_o <= 0.001 {
                    continue;
                }
                if drag_busy {
                    if lifted {
                        round_opt(
                            s,
                            cx,
                            draw_y + 3. * s.quick_drag_lift,
                            QUICK_CARD_W,
                            QUICK_CARD_H,
                            10.,
                            rgb(0, 0, 0),
                            card_o * 0.42 * s.quick_drag_lift,
                            dx,
                        );
                    }
                    if lifted {
                        let bg = blend_color(rgb(44, 44, 50), BLUE, 0.28 * s.quick_drag_lift);
                        round_opt(
                            s,
                            cx,
                            draw_y,
                            QUICK_CARD_W,
                            QUICK_CARD_H,
                            10.,
                            bg,
                            card_o,
                            dx,
                        );
                    } else {
                        glass_surface_opt(
                            s,
                            cx,
                            draw_y,
                            QUICK_CARD_W,
                            QUICK_CARD_H,
                            10.,
                            rgb(28, 28, 30),
                            0.08,
                            card_o,
                            dx,
                        );
                    }
                }

                draw_quick_icon(
                    s,
                    &filtered[item_idx].command,
                    cx + 7.,
                    draw_y + 7.,
                    card_o,
                    dx,
                );
                let text_w = if card_hover_a > 0.05 {
                    QUICK_CARD_W - 74.
                } else {
                    QUICK_CARD_W - 52.
                };
                text_opt(
                    dc,
                    s,
                    7,
                    &filtered[item_idx].name,
                    WHITE,
                    cx + 44.,
                    draw_y + 13.,
                    text_w,
                    18.,
                    false,
                    card_o,
                    dx,
                );
                if card_hover_a > 0.01 {
                    let del_bg = blend_color(
                        rgb(44, 44, 48),
                        rgb(255, 69, 58),
                        s.quick_anim.del_hover_t.clamp(0., 1.),
                    );
                    pill_alpha_opt(
                        s,
                        cx + QUICK_CARD_W - 24.,
                        draw_y + 14.,
                        16.,
                        16.,
                        del_bg,
                        card_o * card_hover_a,
                        dx,
                    );
                    text_opt(
                        dc,
                        s,
                        3,
                        "x",
                        WHITE,
                        cx + QUICK_CARD_W - 24.,
                        draw_y + 13.,
                        16.,
                        16.,
                        true,
                        card_o * card_hover_a,
                        dx,
                    );
                }
            }
            if total_rows > QUICK_ROWS {
                let track = QUICK_ROW_STEP * QUICK_ROWS as f64 - QUICK_CARD_GAP_Y;
                let h = (track * QUICK_ROWS as f64 / total_rows as f64).max(14.);
                let scroll_ratio =
                    (s.quick_scroll_pos / (total_rows - QUICK_ROWS) as f64).clamp(0., 1.);
                let y = QUICK_Y0 + (track - h) * scroll_ratio + grid_dy;
                pill_opt(s, QUICK_W - 12., y, 3., h, rgb(72, 72, 76), go, dx);
            }
        }
    }

    // Add Shortcut composer (fades in after grid clears while gliding gently upward)
    let fo = o * form_o;
    if fo > 0.005 {
        glass_surface_opt(
            s,
            24.,
            86. + form_dy,
            QUICK_W - 48.,
            150.,
            12.,
            rgb(28, 28, 30),
            0.075,
            fo,
            dx,
        );
        text_opt(
            dc,
            s,
            0,
            "Add Shortcut",
            WHITE,
            36.,
            94. + form_dy,
            200.,
            20.,
            false,
            fo,
            dx,
        );

        // Field 0: App Name & Field 1: Command / Path (gliding focus ring + smooth field hover)
        let n_sel = s.quick_add_field == 0;
        let c_sel = s.quick_add_field == 1;
        let n_h = s.quick_anim.form_field_hover[0].clamp(0., 1.);
        let c_h = s.quick_anim.form_field_hover[1].clamp(0., 1.);
        let n_bg = blend_color(rgb(36, 36, 40), rgb(46, 46, 52), n_h);
        let c_bg = blend_color(rgb(36, 36, 40), rgb(46, 46, 52), c_h);
        glass_surface_opt(
            s,
            36.,
            122. + form_dy,
            QUICK_W - 72.,
            28.,
            8.,
            n_bg,
            0.09 + 0.04 * n_h,
            fo,
            dx,
        );
        glass_surface_opt(
            s,
            36.,
            158. + form_dy,
            QUICK_W - 72.,
            28.,
            8.,
            c_bg,
            0.09 + 0.04 * c_h,
            fo,
            dx,
        );
        let ring_y = 122. + s.quick_anim.form_field_t.clamp(0., 1.) * 36. + form_dy;
        stroke_round_alpha_opt(
            s,
            36.75,
            ring_y + 0.75,
            QUICK_W - 73.5,
            26.5,
            7.25,
            1.5,
            BLUE,
            fo,
            dx,
        );
        input_text(
            dc,
            s,
            &s.input_editors[2],
            &s.quick_name_input,
            "Name (e.g. Chrome, Discord)",
            n_sel && s.quick_add_mode,
            2,
            46.,
            125.0 + form_dy,
            QUICK_W - 92.,
            22.,
            dx,
            fo,
        );
        input_text(
            dc,
            s,
            &s.input_editors[3],
            &s.quick_cmd_input,
            "Command / Path (e.g. chrome.exe, code, calc)",
            c_sel && s.quick_add_mode,
            2,
            46.,
            161.0 + form_dy,
            QUICK_W - 92.,
            22.,
            dx,
            fo,
        );

        // Browse, Cancel and Save buttons
        let browse_h = s.quick_anim.form_btn_hover[0].clamp(0., 1.);
        pill_opt(
            s,
            QUICK_BROWSE_X,
            198. + form_dy,
            QUICK_BROWSE_W,
            26.,
            blend_color(rgb(36, 36, 40), rgb(48, 48, 54), browse_h),
            fo,
            dx,
        );
        text_opt(
            dc,
            s,
            3,
            "Browse…",
            blend_color(SECONDARY, WHITE, browse_h),
            QUICK_BROWSE_X,
            199. + form_dy,
            QUICK_BROWSE_W,
            24.,
            true,
            fo,
            dx,
        );

        let cancel_h = s.quick_anim.form_btn_hover[1].clamp(0., 1.);
        pill_opt(
            s,
            QUICK_W - 176.,
            198. + form_dy,
            64.,
            26.,
            blend_color(rgb(36, 36, 40), rgb(48, 48, 54), cancel_h),
            fo,
            dx,
        );
        text_opt(
            dc,
            s,
            3,
            "Cancel",
            blend_color(SECONDARY, WHITE, cancel_h),
            QUICK_W - 176.,
            199. + form_dy,
            64.,
            24.,
            true,
            fo,
            dx,
        );

        let save_h = s.quick_anim.form_btn_hover[2].clamp(0., 1.);
        let can_save =
            !s.quick_cmd_input.trim().is_empty() || !s.quick_name_input.trim().is_empty();
        let save_bg = if !can_save {
            rgb(40, 40, 44)
        } else {
            blend_color(rgb(10, 132, 255), rgb(24, 108, 224), save_h)
        };
        pill_opt(s, QUICK_W - 104., 198. + form_dy, 68., 26., save_bg, fo, dx);
        text_opt(
            dc,
            s,
            3,
            "Save",
            if can_save { WHITE } else { TERTIARY },
            QUICK_W - 104.,
            199. + form_dy,
            68.,
            24.,
            true,
            fo,
            dx,
        );
    }
}
// Apple Clock timer layout: progress ring with the countdown, phase picker, and Reset / Start pills.
/// Settings, in the style of iOS / macOS dark mode: inset grouped cards with switches, a segmented
/// control for the music player, and a footer with the version and Quit.
fn update_note_lines(notes: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for line in notes.lines() {
        let mut wrapped = String::new();
        for word in line.split_whitespace() {
            if wrapped.chars().count() + word.chars().count() > 48 && !wrapped.is_empty() {
                lines.push(std::mem::take(&mut wrapped));
            }
            if !wrapped.is_empty() {
                wrapped.push(' ');
            }
            wrapped.extend(word.chars().take(60));
        }
        lines.push(wrapped);
    }
    lines
}
/// Helper to draw a notification card's background rect.
unsafe fn draw_notif_card_bg(
    s: &State,
    card_x: f64,
    card_y: f64,
    card_w: f64,
    card_h: f64,
    card_opacity: f64,
    extra_dx: f64,
    press_t: f64,
) {
    if card_opacity <= 0.001 {
        return;
    }
    let press = press_t.clamp(0., 1.);
    let card_bg = blend_color(rgb(26, 26, 28), rgb(46, 46, 52), press);
    glass_surface_opt(
        s,
        card_x,
        card_y,
        card_w,
        card_h,
        10.,
        card_bg,
        0.075 + 0.08 * press,
        card_opacity,
        extra_dx,
    );
}
/// Helper to draw a notification card's foreground content (icon, close button, time, app, title, body).
unsafe fn draw_notif_card_content(
    dc: Handle,
    s: &State,
    notice: &notify::Notice,
    card_x: f64,
    card_y: f64,
    card_w: f64,
    card_h: f64,
    card_opacity: f64,
    extra_dx: f64,
    del_hover_t: f64,
    show_close: bool,
) {
    if card_opacity <= 0.001 {
        return;
    }

    // Icon
    let icon_size = 32.;
    let icon_x = card_x + 12.;
    let icon_y = card_y + (card_h - icon_size) / 2.;
    let radius = if !notice.picture {
        6.
    } else if notice.circle {
        icon_size / 2.
    } else {
        8.
    };

    let mut drawn = false;
    if let Some(pixels) = notice.icon.as_ref() {
        if let Some(r) = s.renderer.as_ref() {
            let (ox, oy) = s.offset();
            drawn = r.draw_icon_arc(
                pixels,
                icon_x + ox + extra_dx,
                icon_y + oy,
                icon_size,
                radius,
                card_opacity,
            );
        }
    }
    if !drawn {
        round_opt(
            s,
            icon_x,
            icon_y,
            icon_size,
            icon_size,
            8.,
            rgb(44, 44, 48),
            card_opacity,
            extra_dx,
        );
        let initial = notice
            .app
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        text_opt(
            dc,
            s,
            0,
            &initial,
            WHITE,
            icon_x,
            icon_y + 6.,
            icon_size,
            icon_size - 6.,
            true,
            card_opacity,
            extra_dx,
        );
    }

    // Close / dismiss button (x)
    let close_cx = card_x + card_w - 18.;
    let close_cy = card_y + 16.;
    if show_close {
        draw_close_button_t(s, close_cx, close_cy, del_hover_t, card_opacity, extra_dx);
    }

    // Relative time
    let time_str = notify::relative_time(notice.arrival);
    let time_w = text_width(dc, s, 2, &time_str);
    let time_x = close_cx - 16. - time_w;
    text_align_opt(
        dc,
        s,
        2,
        &time_str,
        TERTIARY,
        time_x,
        card_y + 8.,
        time_w,
        16.,
        2,
        card_opacity,
        extra_dx,
    );

    // App Name
    let cx = icon_x + icon_size + 10.;
    let app_w = (time_x - 8. - cx).max(10.);
    text_align_opt(
        dc,
        s,
        3,
        &notice.app,
        TERTIARY,
        cx,
        card_y + 8.,
        app_w,
        16.,
        0,
        card_opacity,
        extra_dx,
    );

    // Title
    let text_w = (close_cx - 14. - cx).max(10.);
    text_align_opt(
        dc,
        s,
        0,
        &notice.title,
        WHITE,
        cx,
        card_y + 23.,
        text_w,
        18.,
        0,
        card_opacity,
        extra_dx,
    );

    // Body
    if !notice.body.is_empty() {
        text_align_opt(
            dc,
            s,
            2,
            &notice.body,
            SECONDARY,
            cx,
            card_y + 39.,
            text_w,
            16.,
            0,
            card_opacity,
            extra_dx,
        );
    }
}

/// Notification Center page: recent notifications with app icon, relative arrival time, card dismissal, and app launch.
unsafe fn notif_page(dc: Handle, s: &State, dx: f64, o: f64) {
    let n = s.notif_history.len();
    if n == 0 && s.dismissing_notifs.is_empty() {
        text_opt(
            dc,
            s,
            2,
            "No Notifications",
            TERTIARY,
            0.,
            110.,
            NOTIF_W,
            20.,
            true,
            o,
            dx,
        );
        return;
    }

    let card_x = 20.;
    let card_w = NOTIF_W - 40.;
    let card_h = NOTIF_CARD_H;

    // Render dismissing cards with smooth slide-out to right & fade
    for d in &s.dismissing_notifs {
        let p = d.progress.clamp(0.0, 1.0);
        let dismiss_dx = p * 120.0;
        let dismiss_o = (1.0 - p) * o;
        if dismiss_o > 0.001 {
            draw_notif_card_bg(
                s,
                card_x,
                d.y,
                card_w,
                card_h,
                dismiss_o,
                dx + dismiss_dx,
                0.,
            );
            draw_notif_card_content(
                dc,
                s,
                &d.notice,
                card_x,
                d.y,
                card_w,
                card_h,
                dismiss_o,
                dx + dismiss_dx,
                0.,
                false,
            );
        }
    }

    if n == 0 {
        return;
    }

    // Continuous scroll offset based on spring solver
    let scroll_offset =
        (s.notif_scroll as f64 - s.notif_scroll_pos) * (NOTIF_CARD_H + NOTIF_CARD_GAP);

    let notif_edge_fade = |cy: f64| -> f64 {
        if cy < NOTIF_Y0 - 10. {
            ((cy - (NOTIF_Y0 - 24.)) / 14.).clamp(0., 1.)
        } else if cy + card_h > NOTIF_H - 4. {
            ((NOTIF_H - cy) / (card_h + 4.)).clamp(0., 1.)
        } else {
            1.0
        }
    };

    let mut visible: Vec<(usize, f64, f64)> = Vec::with_capacity(NOTIF_ROWS);
    for k in 0..NOTIF_ROWS {
        let i = s.notif_scroll + k;
        if i >= n {
            break;
        }
        let base_y = NOTIF_Y0 + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);

        // Staggered entrance animation: cards slide up slightly and fade in sequentially
        let (enter_dy, enter_o) = if s.reduced_motion {
            (0., 1.)
        } else {
            let delay = k as f64 * 0.12;
            let t = ((s.notif_enter_t - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            let smooth_t = t * t * (3.0 - 2.0 * t);
            ((1.0 - smooth_t) * 16.0, smooth_t)
        };

        // Smooth shift animation when a card is removed or inserted
        let shift_y = if i >= s.notif_shift_idx {
            s.notif_shift_y
        } else {
            0.
        };

        let card_y = base_y + scroll_offset + enter_dy + shift_y;
        let card_opacity = o * enter_o * notif_edge_fade(card_y);
        if card_opacity <= 0.001 {
            continue;
        }
        visible.push((i, card_y, card_opacity));
    }

    // Pass 1: base card backgrounds (including isolated active press tint)
    for &(i, card_y, card_opacity) in &visible {
        let press_t = if s.notif_anim.press_idx == i as i32 {
            s.notif_anim.press_t.clamp(0., 1.)
        } else {
            0.
        };
        draw_notif_card_bg(s, card_x, card_y, card_w, card_h, card_opacity, dx, press_t);
    }

    // Single gliding hover highlight over card surfaces, under foreground content
    let ch = &s.notif_anim.card_hover;
    if ch.a > 0.001 && ch.w > 0. {
        let enter_scale = if s.reduced_motion {
            1.
        } else {
            s.notif_enter_t.clamp(0., 1.)
        };
        let ha = 0.065 * ch.a.clamp(0., 1.) * notif_edge_fade(ch.y) * enter_scale * o;
        if ha > 0.001 {
            round_alpha_opt(s, ch.x, ch.y, ch.w, ch.h, 10., WHITE, ha, dx);
        }
    }

    // Pass 2: card foreground content (icon, close button with isolated del_idx tint, text)
    for &(i, card_y, card_opacity) in &visible {
        let notice = &s.notif_history[i];
        let del_hover_t = if s.notif_anim.del_idx == i as i32 {
            s.notif_anim.del_hover_t.clamp(0., 1.)
        } else {
            0.
        };
        draw_notif_card_content(
            dc,
            s,
            notice,
            card_x,
            card_y,
            card_w,
            card_h,
            card_opacity,
            dx,
            del_hover_t,
            true,
        );
    }

    // Scrollbar with smooth continuous positioning
    if n > NOTIF_ROWS {
        let track = (NOTIF_CARD_H + NOTIF_CARD_GAP) * NOTIF_ROWS as f64 - NOTIF_CARD_GAP;
        let h = (track * NOTIF_ROWS as f64 / n as f64).max(14.);
        let scroll_ratio = (s.notif_scroll_pos / (n - NOTIF_ROWS) as f64).clamp(0., 1.);
        let y = NOTIF_Y0 + (track - h) * scroll_ratio;
        pill_opt(s, NOTIF_W - 12., y, 3., h, rgb(72, 72, 76), o, dx);
    }
}
unsafe fn pomo_page(dc: Handle, s: &State, dx: f64, o: f64) {
    let now = std::time::Instant::now();
    let p = &s.pomo;
    let color = blend_color(ORANGE, GREEN, s.pomo_anim.color_t.clamp(0., 1.));
    let (cx, cy, r, w) = (96., 114., 58., 6.);
    ring_opt(s, cx, cy, r, w, 0., 360., rgb(44, 44, 46), o, dx);
    let frac = p.fraction(now);
    if frac > 0.001 {
        ring_opt(s, cx, cy, r, w, -90., 360. * frac, color, o, dx);
        let rm = r - w / 2.;
        for a in [-90f64, -90. + 360. * frac] {
            let t = a.to_radians();
            pill_opt(
                s,
                cx + rm * t.cos() - w / 2.,
                cy + rm * t.sin() - w / 2.,
                w,
                w,
                color,
                o,
                dx,
            );
        }
    }
    text_opt(
        dc,
        s,
        5,
        &mmss(p.remaining(now)),
        WHITE,
        cx - 56.,
        cy - 24.,
        112.,
        36.,
        true,
        o,
        dx,
    );
    text_opt(
        dc,
        s,
        3,
        p.phase.label(),
        color,
        cx - 56.,
        cy + 12.,
        112.,
        16.,
        true,
        o,
        dx,
    );

    let sw = 224. / 3.;
    glass_surface_opt(s, 192., 46., 224., 28., 8., rgb(28, 28, 30), 0.075, o, dx);
    for i in 0..3 {
        let h = s.pomo_anim.seg_hover[i].clamp(0., 1.);
        if h > 0.005 {
            let x = 192. + i as f64 * sw;
            round_alpha_opt(s, x + 2., 48., sw - 4., 24., 6., WHITE, 0.09 * h * o, dx);
        }
    }
    let seg_x = 192. + s.pomo_anim.seg_pos.clamp(0., 2.) * sw;
    glass_surface_opt(
        s,
        seg_x + 2.,
        48.,
        sw - 4.,
        24.,
        6.,
        rgb(62, 62, 66),
        0.18,
        o,
        dx,
    );
    for (i, label) in ["Focus", "Short", "Long"].iter().enumerate() {
        let x = 192. + i as f64 * sw;
        let prox = (1. - (s.pomo_anim.seg_pos - i as f64).abs()).clamp(0., 1.);
        let lit = prox.max(s.pomo_anim.seg_hover[i].clamp(0., 1.) * 0.8);
        text_opt(
            dc,
            s,
            2,
            label,
            blend_color(SECONDARY, WHITE, lit),
            x,
            46.,
            sw,
            28.,
            true,
            o,
            dx,
        );
    }
    let done = p.completed % 4;
    text_opt(
        dc, s, 2, "Sessions", SECONDARY, 192., 84., 120., 18., false, o, dx,
    );
    for i in 0..4u32 {
        pill_opt(
            s,
            373. + i as f64 * 12.,
            89.5,
            7.,
            7.,
            if i < done { ORANGE } else { rgb(58, 58, 62) },
            o,
            dx,
        );
    }
    let status = if p.running {
        let mut t = Time::default();
        GetLocalTime(&mut t);
        let end = t.hour as i64 * 3600
            + t.minute as i64 * 60
            + t.second as i64
            + p.remaining(now).ceil() as i64;
        format!("Ends at {}:{:02}", (end / 3600) % 24, (end / 60) % 60)
    } else if p.active() {
        "Paused".to_string()
    } else {
        format!("{} minutes", p.minutes(p.phase))
    };
    text_opt(
        dc, s, 2, &status, TERTIARY, 192., 104., 224., 18., false, o, dx,
    );
    // Between sessions, an iOS-style stepper fades/slides smoothly out on Start and back on Reset.
    let step_t = s.pomo_anim.step_t.clamp(0., 1.);
    if step_t > 0.005 {
        let so = o * step_t;
        let (can_less, can_more) = p.can_adjust();
        let (sx, sy, half) = (
            POMO_STEP_X,
            POMO_STEP_Y + (1. - step_t) * 6.,
            POMO_STEP_W / 2.,
        );
        if s.settings.bg_style == settings::BG_STYLE_LIQUID_GLASS {
            round_alpha_opt(
                s,
                sx,
                sy,
                POMO_STEP_W,
                POMO_STEP_H,
                8.,
                WHITE,
                0.075 * so,
                dx,
            );
        } else {
            round_alpha_opt(
                s,
                sx,
                sy,
                POMO_STEP_W,
                POMO_STEP_H,
                8.,
                rgb(28, 28, 30),
                so,
                dx,
            );
        }
        for (i, enabled) in [can_less, can_more].into_iter().enumerate() {
            let hx = sx + i as f64 * half;
            let sh = s.pomo_anim.step_hover[i].clamp(0., 1.);
            let sp = s.pomo_anim.step_press[i].clamp(0., 1.);
            let ha = (0.10 * sh + 0.12 * sp).min(0.24) * so;
            if enabled && ha > 0.001 {
                round_alpha_opt(
                    s,
                    hx + 2.,
                    sy + 2.,
                    half - 4.,
                    POMO_STEP_H - 4.,
                    6.,
                    WHITE,
                    ha,
                    dx,
                );
            }
            let color = if enabled { WHITE } else { TERTIARY };
            let (gx, gy) = (hx + half / 2., sy + POMO_STEP_H / 2.);
            round_alpha_opt(s, gx - 5., gy - 0.8, 10., 1.6, 0.8, color, so, dx);
            if i == 1 {
                round_alpha_opt(s, gx - 0.8, gy - 5., 1.6, 10., 0.8, color, so, dx);
            }
        }
        round_alpha_opt(
            s,
            sx + half - 0.5,
            sy + 5.,
            1.,
            POMO_STEP_H - 10.,
            0.,
            rgb(58, 58, 62),
            so,
            dx,
        );
    }

    let reset_h = s.pomo_anim.reset_hover.clamp(0., 1.);
    let reset_bg = blend_color(rgb(48, 48, 50), rgb(66, 66, 70), reset_h);
    glass_pill_opt(
        s,
        192.,
        136.,
        104.,
        36.,
        reset_bg,
        0.11 + 0.06 * reset_h,
        0.16,
        o,
        dx,
    );
    text_opt(
        dc,
        s,
        1,
        "Reset",
        if p.active() { WHITE } else { TERTIARY },
        192.,
        136.,
        104.,
        36.,
        true,
        o,
        dx,
    );
    let run_t = s.pomo_anim.run_t.clamp(0., 1.);
    let start_h = s.pomo_anim.start_hover.clamp(0., 1.);
    let green_bg = blend_color(rgb(16, 58, 28), rgb(26, 80, 42), start_h);
    let orange_bg = blend_color(rgb(70, 44, 4), rgb(90, 60, 10), start_h);
    let bg = blend_color(green_bg, orange_bg, run_t);
    let fg = blend_color(GREEN, ORANGE, run_t);
    let label = if p.running {
        "Pause"
    } else if p.active() {
        "Resume"
    } else {
        "Start"
    };
    pill_opt(s, 312., 136., 104., 36., bg, o, dx);
    text_opt(dc, s, 1, label, fg, 312., 136., 104., 36., true, o, dx);
}
fn shelf_alert_button(s: &State) -> (f64, f64, f64, f64) {
    let w = page_w(s.active_tab);
    let h = s.page_h(s.active_tab);
    (w / 2. - 42., h / 2. + 40., 84., 26.)
}
unsafe fn shelf_alert_view(dc: Handle, s: &State) {
    let Some(message) = s.shelf_alert.as_ref() else {
        return;
    };
    let w = page_w(s.active_tab);
    let h = s.page_h(s.active_tab);
    round_opt(s, 18., 42., w - 36., h - 54., 12., rgb(18, 18, 22), 1., 0.);
    text_opt(
        dc,
        s,
        1,
        "Image drop",
        WHITE,
        36.,
        h / 2. - 64.,
        w - 72.,
        24.,
        false,
        1.,
        0.,
    );
    for (i, line) in update_note_lines(message).iter().take(4).enumerate() {
        text_opt(
            dc,
            s,
            2,
            line,
            SECONDARY,
            36.,
            h / 2. - 34. + i as f64 * 16.,
            w - 72.,
            16.,
            false,
            1.,
            0.,
        );
    }
    let (x, y, bw, bh) = shelf_alert_button(s);
    pill_opt(s, x, y, bw, bh, BLUE, 1., 0.);
    text_opt(dc, s, 2, "Yes", WHITE, x, y, bw, bh, true, 1., 0.);
}
fn classic_notch_row_inset(y: f64, height: f64, shoulder: f64, radius: f64) -> f64 {
    if y < shoulder {
        (shoulder * shoulder - (y - shoulder).powi(2))
            .max(0.)
            .sqrt()
    } else if y > height - radius {
        shoulder + radius
            - (radius * radius - (y - (height - radius)).powi(2))
                .max(0.)
                .sqrt()
    } else {
        shoulder
    }
}

unsafe fn paint(hwnd: Hwnd, s: &State) {
    let mut ps: Paint = std::mem::zeroed();
    BeginPaint(hwnd, &mut ps);
    let mut r = Rect::default();
    GetClientRect(hwnd, &mut r);
    let dc = s.dc;
    let tint = s
        .renderer
        .as_ref()
        .and_then(|r| r.tint())
        .unwrap_or(rgb(210, 210, 215));
    let bg_style = s.settings.bg_style;
    let (bg_r, bg_g, bg_b) = style_rgb(bg_style, tint);
    // The closed notch stays black like the hardware notch; the theme fades in as it opens
    // (and while a notification toast pops open in Liquid Glass mode).
    let bg_reveal = bg_theme_reveal(bg_style, s.progress, s.notice_t);
    let k = (bg_reveal * 256.) as u32;
    let dim = |c: u32| -> u32 {
        if k >= 256 {
            return c;
        }
        let ch = |shift: u32| (((c >> shift) & 255) * k >> 8) << shift;
        0xff00_0000 | ch(16) | ch(8) | ch(0)
    };
    let solid = dim(0xff00_0000 | (bg_r << 16) | (bg_g << 8) | bg_b);
    let (width, height) = (r.right as usize, r.bottom as usize);
    let p = s.progress;
    let geom = s.island_geometry();
    let island_blend = s.island_t.clamp(0., 1.);
    let top_y_px = s.px(s.top_y_now());
    let island_active = s.is_island() || island_blend > 0.001;
    let island_shape = island::use_island_silhouette(island_active, top_y_px);
    let apply_glass_rim = |backdrop: Option<liquid_glass::GlassBackdrop<'_>>| {
        if bg_style != settings::BG_STYLE_LIQUID_GLASS || k == 0 {
            return;
        }
        let w = width.min(s.stride);
        let h = height.min((DIB_H * s.scale).ceil() as usize);
        let pixels = std::slice::from_raw_parts_mut(s.pixels, h * s.stride);
        let hf = h as f64;
        let shape = if island_shape {
            let x0 = geom.main_x * s.scale;
            let x1 = (geom.main_x + geom.main_w) * s.scale;
            let (top, bottom) =
                island::island_corner_radii(s.panel_h_now(), p, s.notice_t, s.island_t, s.scale);
            let max_radius = ((x1 - x0) * 0.5).min(hf * 0.5);
            liquid_glass::RimShape::Island {
                x0,
                x1,
                top_r: top.min(max_radius),
                bot_r: bottom.min(max_radius),
            }
        } else {
            let shoulder = 6. * s.scale;
            let radius = ((10. + 16. * p) * s.scale).min(hf * 0.5);
            liquid_glass::RimShape::ClassicNotch {
                shoulder,
                bot_r: radius,
            }
        };
        liquid_glass::apply_glass(pixels, s.stride, w, h, s.scale, bg_reveal, shape, backdrop);
    };
    let copy_bg_rows = |bw: usize, bh: usize, src: &[u32]| {
        // Both are captured for the centred DIB width; the window is centred too.
        let ox = (bw - width) / 2;
        for y in 0..height {
            let row = std::slice::from_raw_parts_mut(s.pixels.add(y * s.stride), width);
            let start = y.min(bh - 1) * bw + ox;
            row.copy_from_slice(&src[start..start + width]);
            if k < 256 {
                row.iter_mut().for_each(|px| *px = dim(*px));
            }
        }
    };
    let mut copied_bg = false;
    if bg_style == 4 {
        if let Some((bw, bh, src)) = s.bg_custom_pixels.as_ref() {
            if *bw >= width && *bh > 0 {
                copy_bg_rows(*bw, *bh, src);
                copied_bg = true;
            }
        }
    } else if needs_backdrop_capture(s.smoke, bg_style, s.settings.bg_opacity, s.settings.bg_blur) {
        if let Ok(guard) = s.backdrop.lock() {
            if let Some(frame) = guard.as_ref() {
                if frame.w >= width && frame.h > 0 {
                    copy_bg_rows(frame.w, frame.h, &frame.glass);
                    let glass_bg =
                        frame
                            .rim_raw
                            .as_deref()
                            .map(|raw| liquid_glass::GlassBackdrop {
                                width: frame.w,
                                height: frame.h,
                                raw,
                            });
                    apply_glass_rim(glass_bg);
                    copied_bg = true;
                }
            }
        }
    }
    if !copied_bg {
        let fill_px = if settings::is_desktop_glass_style(bg_style) && s.settings.bg_opacity < 100 {
            translucent_bg_pixel((bg_r, bg_g, bg_b), s.settings.bg_opacity, bg_reveal)
        } else {
            solid
        };
        for y in 0..height {
            std::slice::from_raw_parts_mut(s.pixels.add(y * s.stride), width).fill(fill_px);
        }
        apply_glass_rim(None);
    }
    SetBkMode(dc, 1);
    let rv = s.reveal();
    let cur_w = s.panel_w_now();
    let page_left = |tab: usize| (cur_w - page_w(tab)) / 2.;
    if rv > 0. {
        // Header: icon tabs with a capsule that springs between them, overflow menu, Clear actions.
        let mix: [(f64, f64); TAB_COUNT] = std::array::from_fn(|i| s.page_mix(i));
        let (fx, fw) = s.tab_x(s.tab_from);
        let (tx, tw) = s.tab_x(s.tab_to);
        let t = s.tab_t;
        if s.header_hover_a > 0.001 && s.header_hover_w > 0. {
            pill_alpha_opt(
                s,
                s.header_hover_x,
                10.,
                s.header_hover_w,
                24.,
                WHITE,
                HEADER_HOVER_PILL_ALPHA * s.header_hover_a.clamp(0., 1.) * rv,
                0.,
            );
        }
        let active_pressed = s.pressed == 100 + s.active_tab as i32;
        glass_pill_opt(
            s,
            fx + (tx - fx) * t,
            10.,
            fw + (tw - fw) * t,
            24.,
            if active_pressed {
                rgb(54, 54, 58)
            } else {
                rgb(40, 40, 43)
            },
            if active_pressed { 0.22 } else { 0.14 },
            0.20,
            rv,
            0.,
        );
        let hover_t = |i: usize| s.header_item_t[i].clamp(0., 1.);
        let lift = |i: usize| hover_t(i) * HEADER_HOVER_LIFT;
        let lit = |i: usize| blend_color(SECONDARY, WHITE, mix[i].0.max(hover_t(i) * 0.85));
        icon_opt(
            s,
            2,
            s.tab_x(TAB_MUSIC).0 + 8.,
            13. - lift(TAB_MUSIC),
            lit(TAB_MUSIC),
            rv,
            0.,
        );
        icon_opt(
            s,
            5,
            s.tab_x(TAB_CAL).0 + 8.,
            13. - lift(TAB_CAL),
            lit(TAB_CAL),
            rv,
            0.,
        );
        icon_opt(
            s,
            6,
            s.tab_x(TAB_TODO).0 + 8.,
            13. - lift(TAB_TODO),
            lit(TAB_TODO),
            rv,
            0.,
        );
        icon_opt(
            s,
            7,
            s.tab_x(TAB_POMO).0 + 8.,
            12.5 - lift(TAB_POMO),
            lit(TAB_POMO),
            rv,
            0.,
        );
        if s.pomo.running {
            pill_opt(
                s,
                s.tab_x(TAB_POMO).0 + 25.,
                25. - lift(TAB_POMO),
                5.,
                5.,
                phase_color(s.pomo.phase),
                rv,
                0.,
            );
        }
        let shelf_lift = lift(TAB_SHELF);
        icon_opt(
            s,
            3,
            s.tab_x(TAB_SHELF).0 + 8.,
            12.5 - shelf_lift,
            lit(TAB_SHELF),
            rv,
            0.,
        );
        let total_count = s.total_items();
        if total_count > 0 {
            let bw = s.shelf_tab_w() - 36.;
            let bx = s.tab_x(TAB_SHELF).0 + 28.;
            glass_pill_opt(
                s,
                bx,
                15. - shelf_lift,
                bw,
                14.,
                rgb(66, 66, 70),
                0.18,
                0.0,
                rv,
                0.,
            );
            text_opt(
                dc,
                s,
                3,
                &total_count.to_string(),
                WHITE,
                bx,
                14. - shelf_lift,
                bw,
                16.,
                true,
                rv,
                0.,
            );
        }
        icon_opt(
            s,
            11,
            s.tab_x(TAB_QUICK).0 + 8.,
            13. - lift(TAB_QUICK),
            lit(TAB_QUICK),
            rv,
            0.,
        );
        let notif_lift = lift(TAB_NOTIF);
        let bell_hop = s.notif_bell_bounce * 2.5;
        icon_opt(
            s,
            13,
            s.tab_x(TAB_NOTIF).0 + 8.,
            13. - bell_hop - notif_lift,
            lit(TAB_NOTIF),
            rv,
            0.,
        );
        if s.notif_badge_t > 0.001 {
            let bsize = 5. * s.notif_badge_t;
            let bpos = (5. - bsize) / 2.;
            pill_opt(
                s,
                s.tab_x(TAB_NOTIF).0 + 22. + bpos,
                12. + bpos - notif_lift,
                bsize,
                bsize,
                RED,
                rv * s.notif_badge_t,
                0.,
            );
        }
        let (gx, gw) = gear_rect(cur_w);
        let gear_open = s.settings_win.is_open();
        let gear_h = hover_t(HEADER_HOVER_GEAR);
        if gear_open {
            glass_pill_opt(s, gx, 10., gw, 24., rgb(40, 40, 43), 0.14, 0.20, rv, 0.);
        }
        icon_opt(
            s,
            10,
            gx + 8.,
            13. - gear_h * HEADER_HOVER_LIFT,
            blend_color(SECONDARY, WHITE, if gear_open { 1. } else { gear_h }),
            rv,
            0.,
        );
        for (tab, label) in [
            (TAB_SHELF, "Clear"),
            (TAB_TODO, "Clear Done"),
            (TAB_NOTIF, "Clear"),
        ] {
            let o = mix[tab].0 * rv;
            if o <= 0. || !s.has_clear(tab) {
                continue;
            }
            let (cx, cw) = clear_rect(cur_w, tab);
            let clear_h = if s.header_hover_clear_tab == tab {
                hover_t(HEADER_HOVER_CLEAR)
            } else {
                0.
            };
            text_opt(
                dc,
                s,
                2,
                label,
                blend_color(SECONDARY, WHITE, clear_h),
                cx,
                12.,
                cw,
                20.,
                true,
                o,
                0.,
            );
        }
        // Pages sit centered in the panel, so they stay put on screen while its width springs.
        for (tab, &(o, slide)) in mix.iter().enumerate() {
            let o = o * rv;
            if o <= 0.001 {
                continue;
            }
            let dx = page_left(tab) + slide;
            match tab {
                TAB_MUSIC => music_page(dc, s, dx, o, tint),
                TAB_CAL => calendar_page(dc, s, dx, o),
                TAB_TODO => todo_page(dc, s, dx, o),
                TAB_POMO => pomo_page(dc, s, dx, o),
                TAB_SHELF => shelf_page(dc, s, dx, o),
                TAB_QUICK => quick_page(dc, s, dx, o),
                TAB_NOTIF => notif_page(dc, s, dx, o),
                _ => {}
            }
        }
    }
    let play_t = s.play_progress;
    let main_x = geom.main_x;
    let main_w = geom.main_w;
    let center_timer_t = s.center_timer_t();
    let (music_o, music_dx) = s.page_mix(TAB_MUSIC);
    let island_pomo_hide = 1.0 - center_timer_t * island_blend;
    let collapsed_art_opacity = play_t * (1.0 - rv) * s.collapsed_fade() * island_pomo_hide;
    let expanded_art_opacity = music_o * rv;
    let art_opacity = (collapsed_art_opacity + expanded_art_opacity).clamp(0.0, 1.0);
    if art_opacity > 0.001 {
        let col_art_x = main_x + 12.;
        let base_x = col_art_x + (page_left(TAB_MUSIC) + MEDIA_X + music_dx - col_art_x) * p;
        let full_art = ART_SIZE + (LYRIC_ART - ART_SIZE) * s.lyrics_t;
        let base_y = 7. + 37. * p;
        let base_size = 22. + (full_art - 22.) * p;
        let art_scale = if p < 1.0 {
            0.85 + 0.15 * art_opacity
        } else {
            1.0
        };
        let art_size = base_size * art_scale;
        let art_x = base_x + (base_size - art_size) * 0.5;
        let art_y = base_y + (base_size - art_size) * 0.5;
        artwork(
            s,
            art_x,
            art_y,
            art_size,
            6. + (8. - 4. * s.lyrics_t) * p,
            art_opacity,
        );
    }
    let indicator_p = (1. - p / 0.55).clamp(0., 1.);
    let indicator_p = indicator_p * indicator_p * (3. - 2. * indicator_p) * s.collapsed_fade();
    waveform(
        s,
        main_x + main_w - 30.,
        COL_H / 2.,
        12.,
        tint,
        play_t * indicator_p * (1. - center_timer_t),
        0.6 + 0.4 * play_t,
    );
    // Collapsed lyrics: the outgoing line rises and fades as the next rises in, driven by lyric_scroll.
    let lyric_o = s.clyric_t * indicator_p;
    if lyric_o > 0.001 {
        if let lyrics::Status::Synced(lines) = &s.lyrics {
            let side = s.collapsed_lyric_side();
            let w = (main_w - 2. * side).max(20.);
            let sc = s.lyric_scroll.max(0.);
            let i0 = sc.floor() as usize;
            let t = {
                let k = (sc - i0 as f64).clamp(0., 1.);
                k * k * (3. - 2. * k)
            };
            for (idx, dy, o) in [(i0, -12. * t, 1. - t), (i0 + 1, 12. * (1. - t), t)] {
                if o > 0.01 {
                    if let Some(line) = lines.get(idx) {
                        collapsed_line(dc, s, &line.text, main_x + side, w, dy, lyric_o * o);
                    }
                }
            }
        }
    }
    // Live timer: countdown on the right; a small progress ring on the left (plus phase label in Island mode).
    let timer_o = center_timer_t * indicator_p;
    if timer_o > 0.001 {
        let now = std::time::Instant::now();
        let color = phase_color(s.pomo.phase);
        collapsed_text(
            dc,
            s,
            0,
            &mmss(s.pomo.remaining(now)),
            color,
            main_x + main_w - 86.,
            72.,
            2,
            timer_o,
        );
        let ring_o = timer_o * (1. - play_t * (1. - island_blend));
        if ring_o > 0.001 {
            let r = s.renderer.as_ref().unwrap();
            let ring_cx = main_x + 24. - 2. * island_blend;
            r.ring_alpha(ring_cx, COL_H / 2., 7.5, 2.2, 0., 360., color, 0.3 * ring_o);
            let f = s.pomo.fraction(now);
            if f > 0.001 {
                r.ring_alpha(ring_cx, COL_H / 2., 7.5, 2.2, -90., 360. * f, color, ring_o);
            }
        }
        let label_o = timer_o * island_blend;
        if label_o > 0.001 {
            collapsed_text(
                dc,
                s,
                0,
                phase_label(s.pomo.phase),
                WHITE,
                main_x + 38.,
                (main_w - 118.).max(20.),
                0,
                label_o,
            );
        }
    }
    // Detached circular side bubbles in collapsed Island mode (click-only, subtle hover lift).
    if island_active {
        let draw_bubble = |circle: Option<island::BubbleCircle>,
                           t: f64,
                           kind: island::BubbleKind,
                           hover_t: f64| {
            let Some(c) = circle else { return };
            let o = t.clamp(0., 1.) * indicator_p;
            if o <= 0.001 || kind == island::BubbleKind::None {
                return;
            }
            if hover_t > 0.001 {
                if let Some(ren) = s.renderer.as_ref() {
                    ren.round_alpha(
                        c.cx - c.r,
                        c.cy - c.r,
                        c.r * 2.,
                        c.r * 2.,
                        c.r,
                        WHITE,
                        0.10 * hover_t.clamp(0., 1.) * o,
                    );
                }
            }
            match kind {
                island::BubbleKind::Notif => {
                    cached_icon(s, 13, c.cx - 9., c.cy - 9., WHITE, o);
                    if let Some(ren) = s.renderer.as_ref() {
                        ren.round_alpha(c.cx + 4., c.cy - 9., 5., 5., 2.5, RED, o);
                    }
                }
                island::BubbleKind::Music => {
                    waveform(s, c.cx - 8., c.cy, 12., tint, o, 1.0);
                }
                island::BubbleKind::Pomo => {
                    let now = std::time::Instant::now();
                    let color = phase_color(s.pomo.phase);
                    if let Some(ren) = s.renderer.as_ref() {
                        ren.ring_alpha(c.cx, c.cy, 8.5, 2.3, 0., 360., color, 0.3 * o);
                        let f = s.pomo.fraction(now);
                        if f > 0.001 {
                            ren.ring_alpha(c.cx, c.cy, 8.5, 2.3, -90., 360. * f, color, o);
                        }
                    }
                }
                island::BubbleKind::None => {}
            }
        };
        draw_bubble(geom.left, s.bubble_l_t, s.bubble_l_kind, s.bubble_l_hover);
        draw_bubble(geom.right, s.bubble_r_t, s.bubble_r_kind, s.bubble_r_hover);
    }
    // The clock stays centered while music plays; only a collapsed lyric line (or Island Pomodoro) takes its place.
    let clock_opacity = ((1.0 - s.clyric_t) * island_pomo_hide * (1.0 - p / 0.5)).clamp(0.0, 1.0)
        * s.collapsed_fade();
    if clock_opacity > 0. {
        clock(dc, s, clock_opacity);
    }
    notice_view(dc, s, main_x, main_w);
    if s.expanded {
        shelf_alert_view(dc, s);
    }
    if let Some(ren) = s.renderer.as_ref() {
        ren.flush();
    }
    if island_shape {
        let max_h = (DIB_H * s.scale).ceil() as usize;
        let h = height.min(max_h);
        let w = width.min(s.stride);
        let pixels = std::slice::from_raw_parts_mut(s.pixels, h * s.stride);
        let (top_r, bot_r) =
            island::island_corner_radii(s.panel_h_now(), p, s.notice_t, s.island_t, s.scale);
        island::apply_island_silhouette(pixels, s.stride, w, h, s.scale, geom, top_r, bot_r);
    } else {
        // The bottom corners open up as the notch grows, like the hardware notch flowing into a panel.
        let shoulder = 6. * s.scale;
        let radius = ((10. + 16. * p) * s.scale).min(r.bottom as f64 / 2.);
        for y in 0..height {
            // Integrate coverage vertically only at the silhouette; no full-surface supersampling.
            let insets: [f64; 8] = std::array::from_fn(|sample| {
                let fy = y as f64 + (sample as f64 + 0.5) / 8.;
                classic_notch_row_inset(fy, height as f64, shoulder, radius)
            });
            let row = std::slice::from_raw_parts_mut(s.pixels.add(y * s.stride), width);
            // Only the silhouette band at each end of the row needs coverage; the interior is already opaque
            // (the frame starts opaque black, GDI+ fills are opaque, and text goes through `cached_text`).
            let band = (insets.iter().cloned().fold(0., f64::max) + 1.).ceil() as usize;
            let band = band.min(width / 2);
            for x in (0..band).chain(width - band..width) {
                let pixel = &mut row[x];
                let edge = (x + 1).min(width - x) as f64;
                let coverage = insets
                    .iter()
                    .map(|inset| (edge - inset).clamp(0., 1.))
                    .sum::<f64>()
                    / 8.;
                let c = *pixel;
                let cur_a = ((c >> 24) & 255) as f64;
                let a = (coverage * cur_a).round() as u32;
                let r_chan = (((c >> 16) & 255) as f64 * coverage).round() as u32;
                let g_chan = (((c >> 8) & 255) as f64 * coverage).round() as u32;
                let b_chan = ((c & 255) as f64 * coverage).round() as u32;
                *pixel = (a << 24) | (r_chan << 16) | (g_chan << 8) | b_chan;
            }
        }
    }
    let position = Point {
        x: (GetSystemMetrics(0) - r.right) / 2,
        y: top_y_px,
    };
    let size = Size {
        x: r.right,
        y: r.bottom,
    };
    UpdateLayeredWindow(
        hwnd,
        null_mut(),
        &position,
        &size,
        dc,
        &Point::default(),
        0,
        &Blend {
            op: 0,
            flags: 0,
            alpha: 255,
            format: 1,
        },
        2,
    );
    EndPaint(hwnd, &ps);
}
/// The notification pill: app icon (or the sender's picture), title, one line of text, app name.
unsafe fn notice_view(dc: Handle, s: &State, main_x: f64, main_w: f64) {
    let Some(notice) = &s.notice else { return };
    let o = ((s.notice_t - 0.35) / 0.65).clamp(0., 1.) * (1. - s.progress);
    if o <= 0.001 {
        return;
    }
    let dy = 6. * (1. - o);
    let icon_x = main_x + 16.;
    let icon_y = (NOTICE_H - NOTICE_ICON) / 2. + dy;
    let radius = if !notice.picture {
        0.
    } else if notice.circle {
        NOTICE_ICON / 2.
    } else {
        10.
    };
    let r = s.renderer.as_ref().unwrap();
    if !r.icon(icon_x, icon_y, NOTICE_ICON, radius, o) {
        if s.settings.bg_style == settings::BG_STYLE_LIQUID_GLASS {
            r.round_alpha(
                icon_x,
                icon_y,
                NOTICE_ICON,
                NOTICE_ICON,
                10.,
                WHITE,
                0.14 * o,
            );
        } else if o >= 0.999 {
            r.round(
                icon_x,
                icon_y,
                NOTICE_ICON,
                NOTICE_ICON,
                10.,
                rgb(44, 44, 48),
            );
        } else {
            r.round_alpha(
                icon_x,
                icon_y,
                NOTICE_ICON,
                NOTICE_ICON,
                10.,
                rgb(44, 44, 48),
                o,
            );
        }
        let initial = notice
            .app
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        line_text(
            dc,
            s,
            0,
            &initial,
            WHITE,
            icon_x,
            icon_y,
            NOTICE_ICON,
            NOTICE_ICON,
            1,
            o,
        );
    }
    let tx = icon_x + NOTICE_ICON + 12.;
    let right = main_x + main_w - 18.;
    let app_w = text_width(dc, s, 3, &notice.app).min(110.);
    line_text(
        dc,
        s,
        3,
        &notice.app,
        TERTIARY,
        right - app_w,
        14. + dy,
        app_w,
        20.,
        2,
        o,
    );
    line_text(
        dc,
        s,
        0,
        &notice.title,
        WHITE,
        tx,
        14. + dy,
        (right - app_w - 8. - tx).max(10.),
        20.,
        0,
        o,
    );
    if !notice.body.is_empty() {
        line_text(
            dc,
            s,
            1,
            &notice.body,
            SECONDARY,
            tx,
            35. + dy,
            right - tx,
            20.,
            0,
            o,
        );
    }
}
/// One line of text, vertically centered in its box and cut with "…"; `align` 0 left, 1 center, 2 right.
unsafe fn line_text(
    dc: Handle,
    s: &State,
    font: usize,
    label: &str,
    color: u32,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    align: u32,
    opacity: f64,
) {
    if opacity <= 0.001 || w <= 0. {
        return;
    }
    SelectObject(dc, s.fonts[font]);
    SetTextColor(dc, color);
    let left = s.px(x);
    let top = s.px(y);
    let rect = Rect {
        left,
        top,
        right: left + s.px(w),
        bottom: top + s.px(h),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    let mut tmp = [0u16; 2];
    for ch in label.chars().take(400) {
        buffer.extend_from_slice(ch.encode_utf16(&mut tmp));
    }
    cached_text(dc, s, &buffer, rect, 0x8824 | align, opacity);
}
unsafe fn clock(dc: Handle, s: &State, opacity: f64) {
    if opacity <= 0.001 {
        return;
    }
    SelectObject(dc, s.fonts[0]);
    SetTextColor(dc, WHITE);
    let mut now = Time::default();
    GetLocalTime(&mut now);
    let hour = if s.settings.clock_24h {
        now.hour
    } else {
        (now.hour + 11) % 12 + 1
    };
    let time = format!("{}:{:02}", hour, now.minute);
    // Keep a fixed centered box width so expand/collapse width animations hit TextCache 100%.
    let clock_w = 96.;
    let geom = s.island_geometry();
    let left = s.px(geom.main_x + (geom.main_w - clock_w) * 0.5);
    let rect = Rect {
        left,
        top: 0,
        right: left + s.px(clock_w),
        bottom: s.px(COL_H),
    };
    let mut buffer = s.text_buffer.borrow_mut();
    buffer.clear();
    buffer.extend(time.encode_utf16());
    cached_text(dc, s, &buffer, rect, 0x8825, opacity);
}
unsafe fn artwork(s: &State, x: f64, y: f64, size: f64, radius: f64, opacity: f64) {
    if opacity <= 0.001 {
        return;
    }
    let r = s.renderer.as_ref().unwrap();
    if !r.artwork(x, y, size, radius, opacity) {
        if opacity >= 0.999 {
            r.round(x, y, size, size, radius, rgb(36, 36, 40));
        } else {
            r.round_alpha(x, y, size, size, radius, rgb(36, 36, 40), opacity);
        }
        if size >= 30. {
            cached_icon(
                s,
                2,
                x + size / 2. - 9.,
                y + size / 2. - 9.,
                SECONDARY,
                opacity,
            );
        }
    }
}
/// SF Symbols-style line icons on an 18 pt grid (origin at x,y): antialiased 1.6 pt strokes with round caps.
/// 2 music.note, 3 tray.and.arrow.down, 4 the same tray at drop-zone size, 5 calendar, 6 list.bullet, 7 stopwatch.
unsafe fn icon_with(s: &State, r: &render::Renderer, index: usize, x: f64, y: f64, color: u32) {
    let k = if index == 4 { 1.35 } else { 1. };
    let p = |px: f64, py: f64| (x + px * k, y + py * k);
    let w = 1.6 * k;
    match index {
        2 => {
            r.ellipse(x + 6. * k, y + 14.1 * k, 3.4 * k, 2.6 * k, color);
            r.stroke(&[p(9., 14.), p(9., 2.)], false, 1.7 * k, color);
            r.stroke_bezier(
                [p(9., 2.), p(11.9, 2.7), p(14.6, 4.3), p(14.1, 8.)],
                1.7 * k,
                color,
            );
        }
        3 | 4 => {
            r.stroke(
                &[
                    p(1.2, 9.6),
                    p(5.6, 9.6),
                    p(6.9, 12.),
                    p(11.1, 12.),
                    p(12.4, 9.6),
                    p(16.8, 9.6),
                    p(16.8, 15.6),
                    p(1.2, 15.6),
                ],
                true,
                w,
                color,
            );
            r.stroke(&[p(9., 1.), p(9., 7.6)], false, w, color);
            r.stroke(&[p(6.1, 4.9), p(9., 7.8), p(11.9, 4.9)], false, w, color);
        }
        5 => {
            r.stroke_round(x + 1.2, y + 2.8, 15.6, 13.8, 3.4, w, color);
            r.stroke(&[p(1.2, 6.9), p(16.8, 6.9)], false, w, color);
            for tx in [5.3, 12.7] {
                r.stroke(&[p(tx, 1.), p(tx, 4.2)], false, w, color);
            }
            for dx in [5.4, 9., 12.6] {
                for dy in [10.2, 13.3] {
                    r.ellipse(x + dx, y + dy, 0.95, 0.95, color);
                }
            }
        }
        6 => {
            for ry in [4., 9., 14.] {
                r.ellipse(x + 2.6, y + ry, 1.3, 1.3, color);
                r.stroke(&[p(6.4, ry), p(16.4, ry)], false, w, color);
            }
        }
        8 => {
            r.polygon(
                [
                    p(1.4, 6.6),
                    p(4.6, 6.6),
                    p(9., 2.8),
                    p(9., 15.2),
                    p(4.6, 11.4),
                    p(1.4, 11.4),
                ],
                color,
            );
            if s.vol_muted {
                r.stroke(&[p(12.2, 6.6), p(16.6, 11.4)], false, w, color);
                r.stroke(&[p(16.6, 6.6), p(12.2, 11.4)], false, w, color);
            } else {
                let level = s.vol_level.max(0.);
                let waves = if level <= 0.001 {
                    0
                } else if level < 0.34 {
                    1
                } else if level < 0.67 {
                    2
                } else {
                    3
                };
                if waves >= 1 {
                    r.stroke_bezier(
                        [p(11., 6.6), p(12.4, 7.7), p(12.4, 10.3), p(11., 11.4)],
                        w,
                        color,
                    );
                }
                if waves >= 2 {
                    r.stroke_bezier(
                        [p(13.2, 4.6), p(15.5, 6.4), p(15.5, 11.6), p(13.2, 13.4)],
                        w,
                        color,
                    );
                }
                if waves >= 3 {
                    r.stroke_bezier(
                        [p(15.4, 2.6), p(18.4, 5.2), p(18.4, 12.8), p(15.4, 15.4)],
                        w,
                        color,
                    );
                }
            }
        }
        9 => {
            r.stroke_round(x + 1., y + 2., 16., 11.4, 4.6, w, color);
            r.stroke(&[p(5., 13.4), p(4.2, 16.4), p(8.6, 13.4)], false, w, color);
            for qx in [6.4, 10.8] {
                r.ellipse(x + qx, y + 7.2, 1.5, 1.5, color);
                r.stroke(&[p(qx + 1.2, 7.4), p(qx + 0.2, 9.8)], false, 1.3, color);
            }
        }
        10 => {
            // gearshape: a ring with eight short teeth and a hub.
            r.stroke_ellipse(x + 9., y + 9., 5.2, 5.2, w, color);
            r.stroke_ellipse(x + 9., y + 9., 2.1, 2.1, w, color);
            for k in 0..8 {
                let a = k as f64 * std::f64::consts::FRAC_PI_4;
                r.stroke(
                    &[
                        p(9. + 5.2 * a.cos(), 9. + 5.2 * a.sin()),
                        p(9. + 7.7 * a.cos(), 9. + 7.7 * a.sin()),
                    ],
                    false,
                    2.3,
                    color,
                );
            }
        }
        7 => {
            r.stroke_ellipse(x + 9., y + 10.4, 6.6, 6.6, w, color);
            r.stroke(&[p(7., 1.2), p(11., 1.2)], false, w, color);
            r.stroke(&[p(9., 1.2), p(9., 3.6)], false, w, color);
            r.stroke(&[p(14.4, 4.8), p(15.6, 3.6)], false, w, color);
            r.stroke(&[p(9., 10.4), p(9., 6.8)], false, w, color);
        }
        11 => {
            // App grid (2x2 rounded squares)
            let s_size = 5.2 * k;
            let rad = 1.4 * k;
            r.stroke_round(x + 2.5 * k, y + 2.5 * k, s_size, s_size, rad, w, color);
            r.stroke_round(x + 10.2 * k, y + 2.5 * k, s_size, s_size, rad, w, color);
            r.stroke_round(x + 2.5 * k, y + 10.2 * k, s_size, s_size, rad, w, color);
            r.stroke_round(x + 10.2 * k, y + 10.2 * k, s_size, s_size, rad, w, color);
        }
        12 => {
            // Search / magnifying glass
            let cx = x + 7.2 * k;
            let cy = y + 7.2 * k;
            let rad = 4.2 * k;
            r.stroke_ellipse(cx, cy, rad, rad, w, color);
            let h_start = (cx + rad * 0.707, cy + rad * 0.707);
            let h_end = (cx + 7.6 * k, cy + 7.6 * k);
            r.stroke(&[h_start, h_end], false, 2.0 * k, color);
        }
        13 => {
            // bell: top dome and flared sides, bottom rim, and clapper.
            r.stroke_bezier(
                [p(9., 3.8), p(5.8, 5.5), p(5.2, 10.5), p(3.5, 13.0)],
                w,
                color,
            );
            r.stroke_bezier(
                [p(9., 3.8), p(12.2, 5.5), p(12.8, 10.5), p(14.5, 13.0)],
                w,
                color,
            );
            r.stroke(&[p(2.8, 13.0), p(15.2, 13.0)], false, w, color);
            r.ellipse(x + 9., y + 2.5, 1.2, 1.2, color);
            r.stroke_bezier(
                [p(7.6, 13.6), p(7.6, 15.6), p(10.4, 15.6), p(10.4, 13.6)],
                w,
                color,
            );
        }
        _ => {}
    }
}
pub(crate) const WM_SETTINGS_IMPORT_BG: u32 = 0x8009;
const WM_QUICK_BROWSE: u32 = 0x800A;

unsafe extern "system" fn procedure(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize {
    let ptr = GetWindowLongPtrW(hwnd, -21) as *mut State;
    if msg == WM_SETTINGS_IMPORT_BG && !ptr.is_null() {
        let owner = {
            let s = &mut *ptr;
            if s.modal_dialog_open || s.smoke {
                return 0;
            }
            s.modal_dialog_open = true;
            let sw_hwnd = s.settings_win.hwnd();
            if !sw_hwnd.is_null() {
                sw_hwnd
            } else {
                hwnd
            }
        };
        let picked = open_image_dialog(owner);
        {
            let s = &mut *ptr;
            s.modal_dialog_open = false;
            if let Some(path) = picked {
                s.apply_imported_custom_bg(&path, hwnd);
            }
            if s.fullscreen_mode == FullscreenMode::None {
                ensure_topmost(hwnd);
            }
            if s.settings_win.is_open() {
                settings_win::SettingsWindow::paint(s);
            }
        }
        return 0;
    }
    if msg == WM_QUICK_BROWSE && !ptr.is_null() {
        {
            let s = &mut *ptr;
            if s.modal_dialog_open || s.smoke || !s.quick_add_mode {
                return 0;
            }
            s.modal_dialog_open = true;
        }
        let picked = open_quick_browse_dialog(hwnd);
        {
            let s = &mut *ptr;
            s.modal_dialog_open = false;
            if s.quick_add_mode {
                if let Some(path) = picked {
                    s.apply_quick_browse_path(&path);
                }
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
            }
            if s.fullscreen_mode == FullscreenMode::None {
                ensure_topmost(hwnd);
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        return 0;
    }
    if !ptr.is_null() {
        let s = &mut *ptr;
        if s.shelf_alert.is_some() {
            if msg == 0x202 {
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                let (bx, by, bw, bh) = shelf_alert_button(s);
                if (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y) {
                    s.shelf_alert = None;
                    diagnostics::info("shelf", "Image drop alert dismissed");
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            if msg == 0x100 && (w == 13 || w == 32) {
                s.shelf_alert = None;
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            if (0x100..=0x109).contains(&msg) || (0x201..=0x20e).contains(&msg) {
                return 0;
            }
        }
        // Input (keyboard, mouse, mouse leave, OLE drag) wakes the frame thread from its idle pace at once.
        if (0x100..=0x20e).contains(&msg) || msg == 0x2a3 || (0x8004..=0x8007).contains(&msg) {
            s.wake_motion();
        }
        match msg {
            0x0021 => return 3,
            0x14 => return 1,
            0x0f => {
                if s.fullscreen_mode == FullscreenMode::Exclusive {
                    let mut ps: Paint = std::mem::zeroed();
                    BeginPaint(hwnd, &mut ps);
                    EndPaint(hwnd, &ps);
                    return 0;
                }
                paint(hwnd, s);
                return 0;
            }
            0x8001 => {
                let now = std::time::Instant::now();
                let dt = now.duration_since(s.last_frame).as_secs_f64();
                s.last_frame = now;
                s.update_fullscreen(hwnd, now);
                if s.island_top_bridge_hold {
                    if !s.expanded || !s.is_island() || s.fullscreen_mode != FullscreenMode::None {
                        s.island_top_bridge_hold = false;
                    } else {
                        let mut pt = Point::default();
                        let in_bridge =
                            GetCursorPos(&mut pt) != 0 && s.cursor_in_island_top_bridge(pt);
                        if !in_bridge {
                            s.island_top_bridge_hold = false;
                            let dragging = s.vol_drag
                                || s.is_dragging
                                || s.drag_source.is_some()
                                || s.quick_drag.is_some()
                                || s.dragging_input().is_some();
                            if !s.smoke
                                && !s.menu_active
                                && !s.modal_dialog_open
                                && s.shelf_alert.is_none()
                                && !s.todo_editing
                                && !s.cal_editing
                                && !s.quick_editing
                                && !s.quick_add_mode
                                && !dragging
                            {
                                s.expanded = false;
                                s.pressed = -1;
                                s.drag_source = None;
                                s.drag_target = None;
                                s.is_dragging = false;
                                s.ole_drag_target = None;
                                s.layout(hwnd);
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            }
                        }
                    }
                }
                let web_result = s.web_drop_rx.as_ref().and_then(|rx| match rx.try_recv() {
                    Ok(result) => Some(result),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        Some(Err("Image download worker stopped.".into()))
                    }
                    Err(_) => None,
                });
                if let Some(result) = web_result {
                    s.web_drop_rx = None;
                    match result {
                        Ok(path) => {
                            // Complete in the shelf root, never a folder selected after dropping.
                            let folder = s.active_folder.take();
                            s.add_shelf_items(&[path], hwnd);
                            s.active_folder = folder.filter(|i| *i < s.shelf_items.len());
                            diagnostics::info("shelf", "Browser image added to shelf");
                            s.web_drop_status.clear();
                        }
                        Err(e) => {
                            diagnostics::error("shelf", "Browser image download or validation failed; see network and image records");
                            s.shelf_alert = Some(format!("Image download failed: {e}"));
                        }
                    }
                    if s.fullscreen_mode != FullscreenMode::Exclusive {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                if s.shelf_alert.is_some()
                    && !s.expanded
                    && s.fullscreen_mode == FullscreenMode::None
                {
                    s.expanded = true;
                    s.layout(hwnd);
                }
                let custom_bg_changed = s.poll_custom_bg(hwnd);
                if s.quick_icons.poll_ready()
                    && s.fullscreen_mode != FullscreenMode::Exclusive
                    && s.expanded
                    && s.active_tab == TAB_QUICK
                {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                let shelf_event = s.shelf_load_rx.as_ref().map(|rx| rx.try_recv());
                match shelf_event {
                    Some(Ok((loaded, saved))) => {
                        s.shelf_load_rx = None;
                        if s.shelf_items.is_empty() {
                            s.shelf_items = loaded;
                            s.shelf_saved = saved;
                        } else {
                            // User dropped items before startup load completed: keep both and
                            // leave `shelf_saved` at disk state so auto-save persists the merge.
                            s.shelf_saved = saved;
                            s.shelf_dirty = true;
                            let mut existing_paths = std::collections::HashSet::new();
                            for item in &s.shelf_items {
                                if item.is_group() {
                                    for c in &item.children {
                                        existing_paths.insert(c.path.clone());
                                    }
                                } else {
                                    existing_paths.insert(item.path.clone());
                                }
                            }
                            for item in loaded {
                                let dup = if item.is_group() {
                                    item.children
                                        .iter()
                                        .all(|c| existing_paths.contains(&c.path))
                                } else {
                                    existing_paths.contains(&item.path)
                                };
                                if !dup {
                                    s.shelf_items.push(item);
                                }
                            }
                        }
                        if s.fullscreen_mode != FullscreenMode::Exclusive
                            && s.expanded
                            && s.active_tab == TAB_SHELF
                        {
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                    Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                        s.shelf_load_rx = None;
                    }
                    _ => {}
                }
                let updater_changed = s.updater.poll();
                s.ticks += 1;
                while let Ok(mut media) = s.receiver.try_recv() {
                    if !s.smoke {
                        let new_track =
                            media.title != s.media.title || media.artist != s.media.artist;
                        let artwork_changed;
                        if media.title == s.media.title
                            && media.artist == s.media.artist
                            && media.album == s.media.album
                            && media.artwork.is_none()
                        {
                            media.artwork = s.media.artwork.take();
                            artwork_changed = false;
                        } else {
                            s.renderer
                                .as_mut()
                                .unwrap()
                                .set_artwork(media.artwork.as_deref());
                            artwork_changed = true;
                            if s.settings.bg_style == 1 {
                                s.backdrop_params_dirty = true;
                            }
                        }
                        let visual_changed = artwork_changed
                            || new_track
                            || media.album != s.media.album
                            || media.playing != s.media.playing
                            || media.app != s.media.app
                            || media.lyrics_allowed != s.media.lyrics_allowed
                            || media.duration != s.media.duration
                            || (media.pos_secs - s.media.pos_secs).abs() > 0.05;
                        s.media = media;
                        // Ease toward each fresh sample instead of jumping, unless it is a new track or a seek.
                        // Some players repeat a stale position while playing; those repeats are ignored so
                        // the local clock keeps running.
                        let sample = s.media.pos_secs;
                        let fresh = (sample - s.last_sample).abs() > 0.01;
                        s.last_sample = sample;
                        if new_track || !s.media.playing {
                            s.play_pos = sample;
                        } else if fresh {
                            if (sample - s.play_pos).abs() > 1.5 {
                                s.play_pos = sample;
                            } else {
                                s.play_pos += (sample - s.play_pos) * 0.35;
                            }
                        }
                        s.request_lyrics();
                        if visual_changed && s.fullscreen_mode != FullscreenMode::Exclusive {
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                }
                let replies: Vec<lyrics::Reply> = s
                    .lyrics_rx
                    .as_ref()
                    .map(|rx| rx.try_iter().collect())
                    .unwrap_or_default();
                for reply in replies {
                    if reply.key == s.lyrics_key {
                        s.lyrics = reply.status;
                        s.reset_lyric_manual();
                        s.lyric_heights.borrow_mut().clear();
                        s.lyric_tops.borrow_mut().clear();
                        if s.fullscreen_mode != FullscreenMode::Exclusive {
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                }
                if !s.smoke && s.expanded && s.active_tab == TAB_MUSIC && !s.vol_drag {
                    let check_due = s.vol_checked.map_or(true, |t| {
                        now.duration_since(t) >= std::time::Duration::from_millis(350)
                    });
                    if check_due {
                        s.vol_checked = Some(now);
                        // Re-check audio sessions every ~2 s (or immediately on player change),
                        // independent of monitor refresh rate.
                        let refresh_due = s.vol_refreshed.map_or(true, |t| {
                            now.duration_since(t) >= std::time::Duration::from_secs(2)
                        });
                        let app_changed = !s.volume.app().eq_ignore_ascii_case(&s.media.app);
                        if app_changed
                            || refresh_due
                            || (s.volume.is_supported()
                                && s.vol_level < 0.
                                && !s.media.app.is_empty()
                                && s.vol_refreshed.map_or(true, |t| {
                                    now.duration_since(t) >= std::time::Duration::from_secs(1)
                                }))
                        {
                            s.vol_refreshed = Some(now);
                            let app = s.media.app.clone();
                            s.volume.refresh(&app);
                        }
                        let (level, muted) = s.volume.get().unwrap_or((-1., false));
                        if level != s.vol_level || muted != s.vol_muted {
                            s.vol_level = level;
                            s.vol_muted = muted;
                            if s.fullscreen_mode != FullscreenMode::Exclusive {
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            }
                        }
                    }
                } else if (!s.expanded || s.active_tab != TAB_MUSIC) && !s.volume.app().is_empty() {
                    s.volume.disconnect();
                    s.vol_level = -1.;
                    s.vol_checked = None;
                    s.vol_refreshed = None;
                }
                if s.collapsed_lyrics_active() {
                    let key = (s.lyric_target() as i64, s.center_timer_t() > 0.5);
                    if key != s.clyric_key {
                        s.clyric_key = key;
                        let text = match &s.lyrics {
                            lyrics::Status::Synced(lines) => lines
                                .get(key.0 as usize)
                                .map(|l| l.text.clone())
                                .unwrap_or_default(),
                            _ => String::new(),
                        };
                        let text_w = if text.is_empty() {
                            30.
                        } else {
                            text_width(s.dc, s, 7, &text)
                        };
                        // Equal margins on both sides keep the centered line clear of artwork and waveform/timer.
                        let side = s.collapsed_lyric_side();
                        s.lyric_w_target = (2. * side + text_w).clamp(COL_W, MAX_LYRIC_W);
                    }
                }
                if !s.smoke && s.shelf_dirty && s.shelf_load_rx.is_none() {
                    s.shelf_dirty = false;
                    let data = serialize_shelf(&s.shelf_items);
                    if data != s.shelf_saved {
                        tasks::write_data_async("shelf.txt", data.clone());
                        s.shelf_saved = data;
                    }
                }
                if s.pomo.tick(now) {
                    // Like a Live Activity alert: chime, open on the timer page, close again after a few seconds.
                    MessageBeep(0x40);
                    if !s.smoke && s.fullscreen_mode == FullscreenMode::None {
                        s.active_tab = TAB_POMO;
                        if !s.expanded {
                            s.expanded = true;
                            s.layout(hwnd);
                        }
                        s.alert_until = Some(now + std::time::Duration::from_secs(5));
                    }
                    if s.fullscreen_mode != FullscreenMode::Exclusive {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                if let Some(until) = s.alert_until {
                    if now >= until {
                        s.alert_until = None;
                        let mut r = Rect::default();
                        GetWindowRect(hwnd, &mut r);
                        let mut c = Point::default();
                        GetCursorPos(&mut c);
                        if !(c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom)
                            && !s.todo_editing
                            && !s.cal_editing
                            && !s.quick_editing
                            && !s.quick_add_mode
                            && !s.menu_active
                            && !s.modal_dialog_open
                            && s.shelf_alert.is_none()
                        {
                            s.expanded = false;
                            s.layout(hwnd);
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                }
                let pomo_sec = s.pomo.remaining(now).ceil() as i64;
                if pomo_sec != s.last_pomo_sec {
                    s.last_pomo_sec = pomo_sec;
                    if s.fullscreen_mode != FullscreenMode::Exclusive {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                let editing_any =
                    s.todo_editing || s.cal_editing || s.quick_editing || s.quick_add_mode;
                if editing_any {
                    let phase = (now.duration_since(s.clock).as_millis() / 500) as i64;
                    if phase != s.last_caret_phase {
                        s.last_caret_phase = phase;
                        if s.fullscreen_mode != FullscreenMode::Exclusive {
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                } else {
                    s.last_caret_phase = -1;
                }
                s.update_notices(hwnd, now);
                s.update_cover(hwnd, now);
                let backdrop_changed = s
                    .backdrop_ready
                    .swap(false, std::sync::atomic::Ordering::AcqRel);
                if backdrop_changed {
                    let has_frame = s.backdrop.lock().ok().is_some_and(|b| b.is_some());
                    s.backdrop_has_frame = has_frame;
                    s.backdrop_active_until = has_frame
                        .then_some(now + std::time::Duration::from_millis(BACKDROP_ACTIVE_HOLD_MS));
                }
                let prev_p = s.progress;
                let prev_w = s.panel_w;
                let prev_play = s.play_progress;
                let prev_timer = s.timer_t;
                let prev_h = s.panel_h;
                let prev_lw = s.lyric_w;
                let prev_ct = s.clyric_t;
                let prev_nt = s.notice_t;
                let prev_mini = s.mini_t;
                let prev_it = s.island_t;
                let prev_pct = s.pomo_center_t;
                let prev_br = s.bubble_r_t;
                let prev_bl = s.bubble_l_t;
                let prev_tab = s.tab_t;
                let prev_lt = s.lyrics_t;
                let prev_ls = s.lyric_scroll;
                let prev_lvs = s.lyric_view_scroll;
                let prev_lft = s.lyric_follow_t;
                let was_settings_visible = s.settings_win.is_visible();
                let animating = s.advance(dt);
                let settings_sw_moving = s.settings_win_moving;
                let settings_dirty = s.settings_win.take_dirty();
                let resized = s.progress != prev_p
                    || s.panel_w != prev_w
                    || s.play_progress != prev_play
                    || s.timer_t != prev_timer
                    || s.panel_h != prev_h
                    || s.lyric_w != prev_lw
                    || s.clyric_t != prev_ct
                    || s.notice_t != prev_nt
                    || s.mini_t != prev_mini
                    || s.island_t != prev_it
                    || s.pomo_center_t != prev_pct
                    || s.bubble_r_t != prev_br
                    || s.bubble_l_t != prev_bl;
                if (animating || backdrop_changed) && s.fullscreen_mode != FullscreenMode::Exclusive
                {
                    if animating && resized {
                        s.layout(hwnd);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                if (s.settings_win.is_visible() || was_settings_visible)
                    && (settings_sw_moving
                        || settings_dirty
                        || updater_changed
                        || custom_bg_changed)
                    && s.settings_win.is_visible()
                {
                    settings_win::SettingsWindow::paint(s);
                }
                // How fast the frame thread runs next (see the thread in main): vsync-locked while the notch
                // or lyrics/UI springs move, ~30 Hz while a visible waveform or download bar updates,
                // and 10 Hz (woken immediately on input via `WakeEvent`) when visually steady.
                let exclusive_hidden = s.fullscreen_mode == FullscreenMode::Exclusive;
                let lyrics_moving = s.lyric_scroll != prev_ls
                    || s.lyric_view_scroll != prev_lvs
                    || s.lyric_follow_t != prev_lft;
                let motion = if exclusive_hidden {
                    settings_sw_moving
                } else {
                    s.smoke
                        || resized
                        || settings_sw_moving
                        || s.header_hover_moving
                        || s.ui_animating
                        || lyrics_moving
                        || s.tab_t != prev_tab
                        || s.lyrics_t != prev_lt
                        || s.is_dragging
                        || s.dragging_out
                        || s.quick_drag.is_some_and(|d| d.active)
                        || s.quick_settling.is_some()
                };
                let backdrop_active = !exclusive_hidden
                    && bg_theme_reveal(s.settings.bg_style, s.progress, s.notice_t) > 0.001
                    && s.backdrop_active_until.is_some_and(|t| now < t);
                s.update_backdrop(hwnd, resized, motion, backdrop_active);
                let backdrop_ambient = backdrop_active && s.backdrop_active_until.is_some();
                let center_timer_t = s.center_timer_t();
                let music_bubble_visible = (s.bubble_r_kind == island::BubbleKind::Music
                    && s.bubble_r_t > 0.05)
                    || (s.bubble_l_kind == island::BubbleKind::Music && s.bubble_l_t > 0.05);
                let visual_ambient = ambient_visual_active(
                    s.expanded,
                    s.active_tab,
                    s.media.playing,
                    s.reduced_motion,
                    s.collapsed_fade(),
                    center_timer_t,
                    music_bubble_visible,
                );
                let downloading_visible =
                    s.settings_win.is_open() && s.updater.phase == updater::Phase::Downloading;
                let ambient = if exclusive_hidden {
                    downloading_visible
                } else {
                    animating
                        || visual_ambient
                        || downloading_visible
                        || backdrop_ambient
                        || s.island_top_bridge_hold
                };
                let pace_target = if motion {
                    PACE_MOTION
                } else if ambient {
                    PACE_AMBIENT
                } else {
                    PACE_IDLE
                };
                s.pace
                    .store(pace_target, std::sync::atomic::Ordering::Relaxed);
                if !s.usable() {
                    s.hover = -1;
                    s.pressed = -1;
                    s.shelf_hover = -1;
                    s.shelf_remove_hover = -1;
                    s.tab_hover = -1;
                    s.add_button_hover = false;
                    s.breadcrumb_hover = false;
                    s.ole_drag_target = None;
                }
                // A card drag survives settling animations; only closing the notch or leaving the shelf ends it.
                if s.drag_source.is_some() && (!s.expanded || s.active_tab != TAB_SHELF) {
                    s.drag_source = None;
                    s.drag_target = None;
                    s.is_dragging = false;
                    ReleaseCapture();
                }
                let minute_changed = if !s.expanded && !s.media.playing {
                    let mut now_time = Time::default();
                    GetLocalTime(&mut now_time);
                    if now_time.minute != s.last_minute {
                        s.last_minute = now_time.minute;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if s.fullscreen_mode != FullscreenMode::Exclusive
                    && (visual_ambient || (!s.expanded && !s.media.playing && minute_changed))
                {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                if s.smoke {
                    if s.ticks == 2 {
                        s.media.playing = true;
                    }
                    if !s.verified && s.play_progress == 1. && !s.expanded {
                        s.expanded = true;
                    }
                    if !s.verified && s.progress == 1. {
                        let mut r = Rect::default();
                        GetWindowRect(hwnd, &mut r);
                        let geom_ok = r.top == 0
                            && r.right - r.left == s.px(NP_W)
                            && r.bottom - r.top == s.px(EXP_H);
                        if geom_ok && !s.smoke_shelf_verified {
                            SendMessageW(hwnd, 0x8004, 0, 0);
                            let drag_enter_ok = s.expanded && s.active_tab == TAB_SHELF;
                            SendMessageW(hwnd, 0x8005, 0, 0);
                            let drag_leave_ok = !s.expanded;
                            let test_files = vec!["test_shelf_file.txt".to_string()];
                            SendMessageW(hwnd, 0x8006, &test_files as *const _ as usize, 0);
                            let drag_drop_ok =
                                s.expanded && s.active_tab == TAB_SHELF && s.shelf_items.len() == 1;
                            let test_files2 = vec!["test_shelf_file_2.txt".to_string()];
                            SendMessageW(hwnd, 0x8006, &test_files2 as *const _ as usize, 0);
                            let add2_ok = s.shelf_items.len() == 2;
                            s.merge_items(1, 0);
                            let folder_ok = s.shelf_items.len() == 1
                                && s.shelf_items[0].is_group()
                                && s.shelf_items[0].children.len() == 2;
                            s.active_folder = Some(0);
                            let folder_view_ok = s.current_items().len() == 2;
                            s.remove_folder_child(0, 0);
                            let ungroup_ok = s.active_folder.is_none()
                                && s.shelf_items.len() == 1
                                && !s.shelf_items[0].is_group();
                            if drag_enter_ok
                                && drag_leave_ok
                                && drag_drop_ok
                                && add2_ok
                                && folder_ok
                                && folder_view_ok
                                && ungroup_ok
                            {
                                s.active_tab = TAB_MUSIC;
                                s.shelf_items.clear();
                                s.smoke_shelf_verified = true;
                                s.smoke_drag_verified = true;
                                s.verified = true;
                                s.expanded = false;
                                s.media.playing = false;
                            }
                        }
                    }
                    if (s.verified && s.progress == 0. && s.play_progress == 0.)
                        || s.clock.elapsed().as_secs_f64() > 4.
                    {
                        let mut r = Rect::default();
                        GetWindowRect(hwnd, &mut r);
                        let ok = s.verified
                            && s.smoke_shelf_verified
                            && s.smoke_drag_verified
                            && r.top == 0
                            && r.right - r.left == s.px(CLOCK_W)
                            && r.bottom - r.top == s.px(COL_H)
                            && s.play_progress == 0.;
                        let _ = std::fs::write("smoke-result.txt", format!("{}: layered alpha rendering; expanded {}x{}, collapsed {}x{}; shelf integration & folder grouping verified; mode transition verified; {} compositor ticks in {:.3}s.\n", if ok { "PASS" } else { "FAIL" }, NP_W, EXP_H, CLOCK_W, COL_H, s.ticks, s.clock.elapsed().as_secs_f64()));
                        DestroyWindow(hwnd);
                        return 0;
                    }
                }
                if s.fullscreen_mode != FullscreenMode::Exclusive {
                    UpdateWindow(hwnd);
                }
                return 0;
            }
            0x200 => {
                if let Some(mut drag) = s.quick_drag {
                    let x = (l as i16) as f64 / s.scale;
                    let y = ((l >> 16) as i16) as f64 / s.scale;
                    drag.active = drag.active || (x - drag.sx).abs().max((y - drag.sy).abs()) >= 6.;
                    s.quick_drag = Some(drag);
                    s.quick_pointer = (x, y);
                    s.quick_drag_hover = if drag.active {
                        quick_drag_drop_target(x, y, s.quick_scroll * 2, s.quick_items.len())
                    } else {
                        None
                    };
                    s.hover = if drag.active { -1 } else { s.quick_hit(x, y) };
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let mut tracking = MouseTracking {
                    size: size_of::<MouseTracking>() as u32,
                    flags: 2,
                    hwnd,
                    hover_time: 0,
                };
                TrackMouseEvent(&mut tracking);
                s.island_top_bridge_hold = false;
                if s.notice_shown() {
                    s.notice_hover = true;
                    return 0;
                }
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                if !s.expanded {
                    let hit = if s.is_island() {
                        island::island_collapsed_hit(
                            x,
                            y,
                            s.island_geometry(),
                            s.bubble_l_t,
                            s.bubble_r_t,
                            s.bubble_l_kind,
                            s.bubble_r_kind,
                        )
                    } else {
                        island::IslandHit::MainPill
                    };
                    let next_bh = match hit {
                        island::IslandHit::LeftBubble(_) => -1,
                        island::IslandHit::RightBubble(_) => 1,
                        _ => 0,
                    };
                    if s.bubble_hovered != next_bh {
                        s.bubble_hovered = next_bh;
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                    let hover_suppressed = s
                        .island_hover_suppress_until
                        .is_some_and(|t| std::time::Instant::now() < t);
                    if !s.smoke
                        && s.settings.open_on_hover
                        && !hover_suppressed
                        && s.fullscreen_mode == FullscreenMode::None
                        && island_hover_should_expand(s.is_island(), hit)
                    {
                        s.expanded = true;
                        if s.active_tab == TAB_NOTIF {
                            s.notif_unread = false;
                        }
                        s.bubble_hovered = 0;
                        s.layout(hwnd);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                } else if s.bubble_hovered != 0 {
                    s.bubble_hovered = 0;
                }
                if let Some(id) = s.dragging_input() {
                    s.input_pointer(id, x, true);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let mut changed = false;
                if s.vol_drag {
                    s.set_volume_x(x);
                    changed = true;
                }
                if s.usable() {
                    let hit = if y < HEADER_H { s.header_hit(x, y) } else { -1 };
                    let bc_hover = hit == 12;
                    if s.breadcrumb_hover != bc_hover {
                        s.breadcrumb_hover = bc_hover;
                        changed = true;
                    }
                    let tab_hover = if hit == 12 { -1 } else { hit };
                    if s.tab_hover != tab_hover {
                        s.tab_hover = tab_hover;
                        changed = true;
                    }
                    if s.active_tab == TAB_MUSIC {
                        let hover = s.music_hit(x, y);
                        if s.hover != hover {
                            s.hover = hover;
                            changed = true;
                        }
                        if s.shelf_hover != -1 || s.shelf_remove_hover != -1 || s.add_button_hover {
                            s.shelf_hover = -1;
                            s.shelf_remove_hover = -1;
                            s.add_button_hover = false;
                            changed = true;
                        }
                    } else if s.active_tab == TAB_CAL
                        || s.active_tab == TAB_TODO
                        || s.active_tab == TAB_POMO
                        || s.active_tab == TAB_QUICK
                        || s.active_tab == TAB_NOTIF
                    {
                        let hover = match s.active_tab {
                            TAB_CAL => s.cal_hit(x, y),
                            TAB_TODO => s.todo_hit(x, y),
                            TAB_POMO => pomo_hit(x, y),
                            TAB_QUICK => s.quick_hit(x, y),
                            _ => s.notif_hit(x, y),
                        };
                        if s.hover != hover {
                            s.hover = hover;
                            changed = true;
                        }
                    } else if s.active_tab == TAB_SHELF {
                        if s.hover != -1 {
                            s.hover = -1;
                            changed = true;
                        }
                        if let Some(src_idx) = s.drag_source {
                            let dx = x - s.drag_start_pos.0;
                            let dy = y - s.drag_start_pos.1;
                            if !s.is_dragging && (dx * dx + dy * dy >= 16.) {
                                s.is_dragging = true;
                            }
                            let outside =
                                x < 0. || y < 0. || x > s.panel_w_now() || y > s.panel_h_now();
                            if s.is_dragging && (outside || s.active_folder.is_some()) {
                                let paths = s.drag_paths(src_idx);
                                s.drag_source = None;
                                s.is_dragging = false;
                                s.drag_target = None;
                                ReleaseCapture();
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                s.dragging_out = true;
                                drag_out(hwnd, &paths);
                                s.dragging_out = false;
                                let mut r = Rect::default();
                                GetWindowRect(hwnd, &mut r);
                                let mut c = Point::default();
                                GetCursorPos(&mut c);
                                if !(c.x >= r.left
                                    && c.x < r.right
                                    && c.y >= r.top
                                    && c.y < r.bottom)
                                {
                                    s.expanded = false;
                                    s.hover = -1;
                                    s.pressed = -1;
                                    s.shelf_hover = -1;
                                    s.shelf_remove_hover = -1;
                                    s.layout(hwnd);
                                }
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                return 0;
                            }
                            if s.is_dragging {
                                s.drag_current_pos = (x, y);
                                let count = s.shelf_items.len();
                                let card_w = CARD_W;
                                let card_h = CARD_H;
                                let card_spacing = CARD_GAP;
                                let total_w = count as f64 * card_w
                                    + (count.saturating_sub(1)) as f64 * card_spacing;
                                let start_x = if count <= 4 {
                                    (EXP_W - total_w) / 2.
                                } else {
                                    24. - s.shelf_scroll
                                };
                                let mut target = None;
                                for idx in 0..count {
                                    if idx == src_idx {
                                        continue;
                                    }
                                    let card_x = start_x + idx as f64 * (card_w + card_spacing);
                                    let card_y = CARD_Y;
                                    if x >= card_x
                                        && x <= card_x + card_w
                                        && y >= card_y
                                        && y <= card_y + card_h
                                    {
                                        target = Some(idx);
                                        break;
                                    }
                                }
                                if s.drag_target != target {
                                    s.drag_target = target;
                                }
                                changed = true;
                            }
                        }

                        if !s.is_dragging {
                            let items = s.current_items();
                            let count = items.len();
                            if count == 0 {
                                let add_btn = in_drop_zone(x, y);
                                if s.add_button_hover != add_btn {
                                    s.add_button_hover = add_btn;
                                    changed = true;
                                }
                                if s.shelf_hover != -1 || s.shelf_remove_hover != -1 {
                                    s.shelf_hover = -1;
                                    s.shelf_remove_hover = -1;
                                    changed = true;
                                }
                            } else {
                                let card_w = CARD_W;
                                let card_h = CARD_H;
                                let card_spacing = CARD_GAP;
                                let total_w = count as f64 * card_w
                                    + (count.saturating_sub(1)) as f64 * card_spacing;
                                let start_x = if count <= 4 {
                                    (EXP_W - total_w) / 2.
                                } else {
                                    24. - s.shelf_scroll
                                };
                                let mut card_hover = -1;
                                let mut rem_hover = -1;
                                for idx in 0..count {
                                    let card_x = start_x + idx as f64 * (card_w + card_spacing);
                                    let card_y = CARD_Y;
                                    let rem_dx = x - (card_x + CLOSE_DX);
                                    let rem_dy = y - (card_y + CLOSE_DY);
                                    if rem_dx * rem_dx + rem_dy * rem_dy <= 100. {
                                        card_hover = idx as i32;
                                        rem_hover = idx as i32;
                                        break;
                                    }
                                    if x >= card_x
                                        && x <= card_x + card_w
                                        && y >= card_y
                                        && y <= card_y + card_h
                                    {
                                        card_hover = idx as i32;
                                        break;
                                    }
                                }
                                if s.shelf_hover != card_hover {
                                    s.shelf_hover = card_hover;
                                    changed = true;
                                }
                                if s.shelf_remove_hover != rem_hover {
                                    s.shelf_remove_hover = rem_hover;
                                    changed = true;
                                }
                            }
                        }
                    }
                } else {
                    if s.hover != -1
                        || s.shelf_hover != -1
                        || s.shelf_remove_hover != -1
                        || s.tab_hover != -1
                        || s.add_button_hover
                        || s.breadcrumb_hover
                    {
                        s.hover = -1;
                        s.shelf_hover = -1;
                        s.shelf_remove_hover = -1;
                        s.tab_hover = -1;
                        s.add_button_hover = false;
                        s.breadcrumb_hover = false;
                        changed = true;
                    }
                }
                if changed {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x201 => {
                if s.notice_shown() {
                    return 0;
                }
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                if s.usable()
                    && s.active_tab == TAB_QUICK
                    && s.quick_input.trim().is_empty()
                    && !s.quick_add_mode
                {
                    let hit = s.quick_hit(x, y);
                    if hit >= 8000 && ((hit - 8000) as usize) < s.quick_items.len() {
                        s.quick_editing = false;
                        s.sync_quick_motion(false);
                        s.quick_drag = Some(QuickDrag {
                            idx: (hit - 8000) as usize,
                            sx: x,
                            sy: y,
                            start_scroll_y: s.quick_scroll_pos * QUICK_ROW_STEP,
                            active: false,
                        });
                        s.quick_pointer = (x, y);
                        s.quick_drag_hover = None;
                        s.quick_settling = None;
                        s.reset_quick_drag_scroll();
                        SetCapture(hwnd);
                        return 0;
                    }
                }
                if s.usable() {
                    let field = match s.active_tab {
                        TAB_TODO if s.todo_hit(x, y) == 1000 => {
                            s.todo_click(hwnd, 1000);
                            Some(0)
                        }
                        TAB_CAL if s.cal_hit(x, y) == 5000 => {
                            if !s.cal_editing {
                                s.start_new_event(hwnd);
                            }
                            SetForegroundWindow(hwnd);
                            SetFocus(hwnd);
                            Some(1)
                        }
                        TAB_QUICK => match s.quick_hit(x, y) {
                            6000 => {
                                s.quick_click(hwnd, 6000);
                                Some(2)
                            }
                            6010 | 6011 => {
                                let hit = s.quick_hit(x, y);
                                s.quick_click(hwnd, hit);
                                Some(if hit == 6010 { 3 } else { 4 })
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(id) = field {
                        s.end_input_drag();
                        s.input_pointer(id, x, GetKeyState(0x10) < 0);
                        s.input_mut(id).1.dragging = true;
                        SetCapture(hwnd);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                    let pressed = if y < HEADER_H {
                        match s.header_hit(x, y) {
                            12 => 120,
                            10 => 110,
                            t if t >= 0 => 100 + t,
                            _ => -1,
                        }
                    } else if s.active_tab == TAB_MUSIC {
                        s.music_hit(x, y)
                    } else if s.active_tab == TAB_CAL {
                        s.cal_hit(x, y)
                    } else if s.active_tab == TAB_TODO {
                        s.todo_hit(x, y)
                    } else if s.active_tab == TAB_POMO {
                        pomo_hit(x, y)
                    } else if s.active_tab == TAB_QUICK {
                        s.quick_hit(x, y)
                    } else if s.active_tab == TAB_NOTIF {
                        s.notif_hit(x, y)
                    } else if s.active_tab != TAB_SHELF {
                        -1
                    } else if s.shelf_items.is_empty() {
                        if in_drop_zone(x, y) {
                            200
                        } else {
                            -1
                        }
                    } else {
                        let items = s.current_items();
                        let count = items.len();
                        let card_w = CARD_W;
                        let card_h = CARD_H;
                        let card_spacing = CARD_GAP;
                        let total_w =
                            count as f64 * card_w + (count.saturating_sub(1)) as f64 * card_spacing;
                        let start_x = if count <= 4 {
                            (EXP_W - total_w) / 2.
                        } else {
                            24. - s.shelf_scroll
                        };
                        let mut clicked_card = None;
                        let mut clicked_rem = false;
                        for idx in 0..count {
                            let card_x = start_x + idx as f64 * (card_w + card_spacing);
                            let card_y = CARD_Y;
                            let rem_dx = x - (card_x + CLOSE_DX);
                            let rem_dy = y - (card_y + CLOSE_DY);
                            if rem_dx * rem_dx + rem_dy * rem_dy <= 100. {
                                clicked_card = Some(idx);
                                clicked_rem = true;
                                break;
                            }
                            if x >= card_x
                                && x <= card_x + card_w
                                && y >= card_y
                                && y <= card_y + card_h
                            {
                                clicked_card = Some(idx);
                                break;
                            }
                        }
                        if let Some(card_idx) = clicked_card {
                            if !clicked_rem {
                                s.drag_source = Some(card_idx);
                                s.drag_start_pos = (x, y);
                                s.drag_current_pos = (x, y);
                                s.is_dragging = false;
                                s.drag_target = None;
                                SetCapture(hwnd);
                            }
                        }
                        -1
                    };
                    if pressed == 7 && s.active_tab == TAB_MUSIC {
                        s.vol_drag = true;
                        SetCapture(hwnd);
                        s.set_volume_x(x);
                    }
                    if s.pressed != pressed {
                        s.pressed = pressed;
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                return 0;
            }
            0x2a3 => {
                if s.notice_hover {
                    // Leaving a notification gives it a moment before it goes.
                    s.notice_hover = false;
                    if let Some(until) = s.notice_until {
                        s.notice_until = Some(until.max(
                            std::time::Instant::now() + std::time::Duration::from_millis(1200),
                        ));
                    }
                    return 0;
                }
                let dragging = s.vol_drag
                    || s.is_dragging
                    || s.drag_source.is_some()
                    || s.quick_drag.is_some()
                    || s.dragging_input().is_some();
                if !dragging {
                    let had_hover = s.hover != -1
                        || s.shelf_hover != -1
                        || s.shelf_remove_hover != -1
                        || s.tab_hover != -1
                        || s.add_button_hover
                        || s.breadcrumb_hover
                        || s.bubble_hovered != 0;
                    s.hover = -1;
                    s.shelf_hover = -1;
                    s.shelf_remove_hover = -1;
                    s.tab_hover = -1;
                    s.add_button_hover = false;
                    s.breadcrumb_hover = false;
                    s.bubble_hovered = 0;
                    if had_hover {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                if !s.smoke
                    && !s.menu_active
                    && !s.modal_dialog_open
                    && s.shelf_alert.is_none()
                    && !s.todo_editing
                    && !s.cal_editing
                    && !s.quick_editing
                    && !s.quick_add_mode
                    && !dragging
                {
                    if s.is_island() && s.expanded {
                        let mut pt = Point::default();
                        if GetCursorPos(&mut pt) != 0 && s.cursor_in_island_top_bridge(pt) {
                            s.island_top_bridge_hold = true;
                            return 0;
                        }
                    }
                    s.island_top_bridge_hold = false;
                    s.expanded = false;
                    s.pressed = -1;
                    s.drag_source = None;
                    s.drag_target = None;
                    s.is_dragging = false;
                    s.ole_drag_target = None;
                    s.layout(hwnd);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x202 => {
                if let Some(drag) = s.quick_drag.take() {
                    ReleaseCapture();
                    s.quick_drag_hover = None;
                    s.reset_quick_drag_scroll();
                    let from = drag.idx;
                    let x = (l as i16) as f64 / s.scale;
                    let y = ((l >> 16) as i16) as f64 / s.scale;
                    let hit = s.quick_hit(x, y);
                    if s.expanded && s.active_tab == TAB_QUICK && s.quick_input.trim().is_empty() {
                        if drag.active {
                            let to = quick_drag_drop_target(
                                x,
                                y,
                                s.quick_scroll * 2,
                                s.quick_items.len(),
                            );
                            if let Some(to) = to.filter(|&i| i < s.quick_items.len()) {
                                if from < s.quick_items.len() && from != to {
                                    let item = s.quick_items.remove(from);
                                    s.quick_items.insert(to, item);
                                    if from < s.quick_motion.len() && to < s.quick_motion.len() {
                                        let m = s.quick_motion.remove(from);
                                        s.quick_motion.insert(to, m);
                                    }
                                    s.quick_settling = Some(to);
                                    if !s.smoke {
                                        tasks::save_quick_items(&s.quick_items);
                                    }
                                } else {
                                    s.quick_settling = Some(from);
                                }
                            } else {
                                s.quick_settling = Some(from);
                            }
                        } else if hit == 8000 + from as i32 {
                            s.quick_click(hwnd, hit);
                        }
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if let Some(id) = s.dragging_input() {
                    s.input_pointer(id, (l as i16) as f64 / s.scale, true);
                    s.end_input_drag();
                    ReleaseCapture();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if s.notice_shown() && s.fullscreen_mode == FullscreenMode::None {
                    s.open_notice(hwnd);
                    return 0;
                }
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                if s.pressed >= 0 {
                    s.pressed = -1;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                if s.vol_drag {
                    s.vol_drag = false;
                    ReleaseCapture();
                    let mut r = Rect::default();
                    GetWindowRect(hwnd, &mut r);
                    let mut c = Point::default();
                    GetCursorPos(&mut c);
                    if !s.smoke
                        && !(c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom)
                    {
                        s.expanded = false;
                        s.hover = -1;
                        s.layout(hwnd);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let had_capture = s.drag_source.is_some();
                if had_capture {
                    ReleaseCapture();
                }
                if s.is_dragging {
                    let src = s.drag_source.take();
                    let tgt = s.drag_target.take();
                    s.is_dragging = false;
                    if let (Some(source_idx), Some(target_idx)) = (src, tgt) {
                        s.merge_items(source_idx, target_idx);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    let mut r = Rect::default();
                    GetWindowRect(hwnd, &mut r);
                    let mut p = Point::default();
                    GetCursorPos(&mut p);
                    if !(p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) {
                        s.expanded = false;
                        s.hover = -1;
                        s.pressed = -1;
                        s.shelf_hover = -1;
                        s.shelf_remove_hover = -1;
                        s.tab_hover = -1;
                        s.add_button_hover = false;
                        s.breadcrumb_hover = false;
                        s.layout(hwnd);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                    return 0;
                }
                s.drag_source = None;
                s.drag_target = None;
                s.is_dragging = false;
                if had_capture {
                    let mut r = Rect::default();
                    GetWindowRect(hwnd, &mut r);
                    let mut p = Point::default();
                    GetCursorPos(&mut p);
                    if !(p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom) {
                        s.expanded = false;
                        s.hover = -1;
                        s.pressed = -1;
                        s.shelf_hover = -1;
                        s.shelf_remove_hover = -1;
                        s.tab_hover = -1;
                        s.add_button_hover = false;
                        s.breadcrumb_hover = false;
                        s.layout(hwnd);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                }
                if y < HEADER_H {
                    if s.usable() {
                        match s.header_hit(x, y) {
                            12 => {
                                s.active_folder = None;
                                s.shelf_scroll = 0.;
                                s.shelf_hover = -1;
                                s.shelf_remove_hover = -1;
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                return 0;
                            }
                            HEADER_SETTINGS => {
                                if !s.modal_dialog_open {
                                    settings_win::SettingsWindow::toggle(s);
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                                return 0;
                            }
                            t if (0..TAB_COUNT as i32).contains(&t) => {
                                s.active_tab = t as usize;
                                if s.active_tab == TAB_NOTIF {
                                    s.notif_unread = false;
                                }
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                return 0;
                            }
                            10 => {
                                if s.active_tab == TAB_TODO {
                                    s.todos.retain(|t| !t.done);
                                    s.clamp_todo_scroll();
                                    s.save_todos();
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                    return 0;
                                }
                                if s.active_tab == TAB_NOTIF {
                                    let n = s.notif_history.len();
                                    for k in 0..NOTIF_ROWS {
                                        let i = s.notif_scroll + k;
                                        if i < n {
                                            let y = NOTIF_Y0
                                                + k as f64 * (NOTIF_CARD_H + NOTIF_CARD_GAP);
                                            s.dismissing_notifs.push(DismissingNotice {
                                                notice: s.notif_history[i].clone(),
                                                y,
                                                progress: -(k as f64 * 0.08),
                                                velocity: 0.0,
                                            });
                                        }
                                    }
                                    s.notif_history.clear();
                                    s.notif_scroll = 0;
                                    s.notif_scroll_pos = 0.;
                                    s.hover = -1;
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                    return 0;
                                }
                                s.shelf_items.clear();
                                s.shelf_dirty = true;
                                s.active_folder = None;
                                s.shelf_scroll = 0.;
                                s.shelf_hover = -1;
                                s.shelf_remove_hover = -1;
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                                return 0;
                            }
                            _ => {}
                        }
                    }
                    if !s.expanded && s.fullscreen_mode == FullscreenMode::None {
                        if s.is_island() {
                            let hit = island::island_collapsed_hit(
                                x,
                                y,
                                s.island_geometry(),
                                s.bubble_l_t,
                                s.bubble_r_t,
                                s.bubble_l_kind,
                                s.bubble_r_kind,
                            );
                            match island_click_action(hit, s.island_slots(), s.active_tab) {
                                IslandClickAction::FocusMusic => {
                                    s.island_center_override =
                                        island::IslandCenterOverride::PreferMusic;
                                    if s.settings.collapsed_lyrics && !s.lyrics_on {
                                        s.lyrics_on = true;
                                        s.request_lyrics();
                                    }
                                    s.island_hover_suppress_until = Some(
                                        std::time::Instant::now()
                                            + std::time::Duration::from_millis(450),
                                    );
                                    s.bubble_hovered = 0;
                                    s.wake_motion();
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                                IslandClickAction::FocusPomo => {
                                    s.island_center_override =
                                        island::IslandCenterOverride::PreferPomo;
                                    s.island_hover_suppress_until = Some(
                                        std::time::Instant::now()
                                            + std::time::Duration::from_millis(450),
                                    );
                                    s.bubble_hovered = 0;
                                    s.wake_motion();
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                                IslandClickAction::OpenTab(target_tab) => {
                                    s.active_tab = target_tab;
                                    s.tab_from = target_tab;
                                    s.tab_to = target_tab;
                                    s.tab_t = 1.;
                                    if target_tab == TAB_NOTIF {
                                        s.notif_unread = false;
                                    }
                                    s.expanded = true;
                                    s.bubble_hovered = 0;
                                    s.layout(hwnd);
                                    InvalidateRect(hwnd, std::ptr::null(), 0);
                                }
                                IslandClickAction::None => {}
                            }
                        } else {
                            s.expanded = true;
                            s.layout(hwnd);
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                } else if s.usable() {
                    if s.active_tab == TAB_MUSIC {
                        let hit = s.music_hit(x, y);
                        s.music_click(x, hit);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab == TAB_CAL {
                        let hit = s.cal_hit(x, y);
                        s.cal_click(hwnd, hit);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab == TAB_TODO {
                        let hit = s.todo_hit(x, y);
                        s.todo_click(hwnd, hit);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab == TAB_POMO {
                        s.pomo_click(pomo_hit(x, y));
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab == TAB_QUICK {
                        let hit = s.quick_hit(x, y);
                        s.quick_click(hwnd, hit);
                    } else if s.active_tab == TAB_NOTIF {
                        let hit = s.notif_hit(x, y);
                        s.notif_click(hwnd, hit);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    } else if s.active_tab != TAB_SHELF {
                    } else if s.shelf_items.is_empty() {
                        if in_drop_zone(x, y) {
                            let paths = open_file_dialog(hwnd);
                            s.add_shelf_items(&paths, hwnd);
                        }
                    } else if let Some(folder_idx) = s.active_folder {
                        if folder_idx < s.shelf_items.len() && s.shelf_items[folder_idx].is_group()
                        {
                            let count = s.shelf_items[folder_idx].children.len();
                            let card_w = CARD_W;
                            let card_h = CARD_H;
                            let card_spacing = CARD_GAP;
                            let total_w = count as f64 * card_w
                                + (count.saturating_sub(1)) as f64 * card_spacing;
                            let start_x = if count <= 4 {
                                (EXP_W - total_w) / 2.
                            } else {
                                24. - s.shelf_scroll
                            };
                            let mut removed_idx = None;
                            let mut clicked_idx = None;
                            for idx in 0..count {
                                let card_x = start_x + idx as f64 * (card_w + card_spacing);
                                let card_y = CARD_Y;
                                let rem_dx = x - (card_x + CLOSE_DX);
                                let rem_dy = y - (card_y + CLOSE_DY);
                                if rem_dx * rem_dx + rem_dy * rem_dy <= 100. {
                                    removed_idx = Some(idx);
                                    break;
                                }
                                if x >= card_x
                                    && x <= card_x + card_w
                                    && y >= card_y
                                    && y <= card_y + card_h
                                {
                                    clicked_idx = Some(idx);
                                    break;
                                }
                            }
                            if let Some(child_idx) = removed_idx {
                                s.remove_folder_child(folder_idx, child_idx);
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            } else if let Some(child_idx) = clicked_idx {
                                open_file(&s.shelf_items[folder_idx].children[child_idx].path);
                            }
                        } else {
                            s.active_folder = None;
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    } else {
                        let count = s.shelf_items.len();
                        let card_w = CARD_W;
                        let card_h = CARD_H;
                        let card_spacing = CARD_GAP;
                        let total_w =
                            count as f64 * card_w + (count.saturating_sub(1)) as f64 * card_spacing;
                        let start_x = if count <= 4 {
                            (EXP_W - total_w) / 2.
                        } else {
                            24. - s.shelf_scroll
                        };
                        let mut removed_idx = None;
                        let mut clicked_idx = None;
                        for idx in 0..count {
                            let card_x = start_x + idx as f64 * (card_w + card_spacing);
                            let card_y = CARD_Y;
                            let rem_dx = x - (card_x + CLOSE_DX);
                            let rem_dy = y - (card_y + CLOSE_DY);
                            if rem_dx * rem_dx + rem_dy * rem_dy <= 100. {
                                removed_idx = Some(idx);
                                break;
                            }
                            if x >= card_x
                                && x <= card_x + card_w
                                && y >= card_y
                                && y <= card_y + card_h
                            {
                                clicked_idx = Some(idx);
                                break;
                            }
                        }
                        if let Some(idx) = removed_idx {
                            s.shelf_items.remove(idx);
                            s.shelf_dirty = true;
                            if s.shelf_items.len() <= 4 {
                                s.shelf_scroll = 0.;
                            }
                            s.shelf_hover = -1;
                            s.shelf_remove_hover = -1;
                            s.shelf_anim.card_hover.reset();
                            s.shelf_anim.rem_hover_t = 0.;
                            s.shelf_anim.rem_hover_v = 0.;
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        } else if let Some(idx) = clicked_idx {
                            if s.shelf_items[idx].is_group() {
                                s.active_folder = Some(idx);
                                s.shelf_scroll = 0.;
                                s.shelf_hover = -1;
                                s.shelf_remove_hover = -1;
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            } else {
                                open_file(&s.shelf_items[idx].path);
                            }
                        }
                    }
                }
                return 0;
            }
            0x205 => {
                if s.notice_shown() && s.fullscreen_mode == FullscreenMode::None {
                    s.notice_until = None;
                    s.notice_hover = false;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let x = (l as i16) as f64 / s.scale;
                let y = ((l >> 16) as i16) as f64 / s.scale;
                if s.usable() && s.active_tab == TAB_SHELF && y >= 50. {
                    if let Some(folder_idx) = s.active_folder {
                        if folder_idx < s.shelf_items.len() && s.shelf_items[folder_idx].is_group()
                        {
                            let count = s.shelf_items[folder_idx].children.len();
                            let card_w = CARD_W;
                            let card_h = CARD_H;
                            let card_spacing = CARD_GAP;
                            let total_w = count as f64 * card_w
                                + (count.saturating_sub(1)) as f64 * card_spacing;
                            let start_x = if count <= 4 {
                                (EXP_W - total_w) / 2.
                            } else {
                                24. - s.shelf_scroll
                            };
                            for idx in 0..count {
                                let card_x = start_x + idx as f64 * (card_w + card_spacing);
                                let card_y = CARD_Y;
                                if x >= card_x
                                    && x <= card_x + card_w
                                    && y >= card_y
                                    && y <= card_y + card_h
                                {
                                    open_in_explorer(&s.shelf_items[folder_idx].children[idx].path);
                                    return 0;
                                }
                            }
                        }
                    } else if !s.shelf_items.is_empty() {
                        let count = s.shelf_items.len();
                        let card_w = CARD_W;
                        let card_h = CARD_H;
                        let card_spacing = CARD_GAP;
                        let total_w =
                            count as f64 * card_w + (count.saturating_sub(1)) as f64 * card_spacing;
                        let start_x = if count <= 4 {
                            (EXP_W - total_w) / 2.
                        } else {
                            24. - s.shelf_scroll
                        };
                        for idx in 0..count {
                            let card_x = start_x + idx as f64 * (card_w + card_spacing);
                            let card_y = CARD_Y;
                            if x >= card_x
                                && x <= card_x + card_w
                                && y >= card_y
                                && y <= card_y + card_h
                            {
                                if s.shelf_items[idx].is_group() {
                                    if let Some(first) = s.shelf_items[idx].children.first() {
                                        open_in_explorer(&first.path);
                                    }
                                } else {
                                    open_in_explorer(&s.shelf_items[idx].path);
                                }
                                return 0;
                            }
                        }
                    }
                }
                return 0;
            }
            0x020a | 0x020e => {
                let delta = (w as i32 >> 16) as i16 as f64;
                let mut r = Rect::default();
                GetWindowRect(hwnd, &mut r);
                let y = (((l >> 16) as i16) as i32 - r.top) as f64 / s.scale;
                let count = s.current_items().len();
                // Wheel over the volume control changes the volume.
                if msg == 0x020a && s.usable() && s.active_tab == TAB_MUSIC && s.vol_level >= 0. {
                    let x = (((l as i16) as i32 - r.left) as f64) / s.scale;
                    if x >= SPEAKER_X - 16. && (y - (s.panel_h - 26.)).abs() <= 16. {
                        let level = (s.vol_level + (delta / 120.) as f32 * 0.04).clamp(0., 1.);
                        s.volume.set_level(level);
                        s.vol_level = level;
                        if level > 0. {
                            s.vol_muted = false;
                        }
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                }
                // Wheel inside the expanded synced lyrics viewport scrolls lyrics manually.
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_MUSIC
                    && s.lyrics_t == 1.
                    && (LYRIC_TOP..s.panel_h - LYRIC_BOTTOM_PAD).contains(&y)
                    && s.scroll_lyrics_by(delta, std::time::Instant::now())
                {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                let cal_rows = s.agenda_rows().1;
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_CAL
                    && s.calendar.selected_schedule_count() > cal_rows
                {
                    let max_scroll = s
                        .calendar
                        .selected_schedule_count()
                        .saturating_sub(cal_rows);
                    s.cal_scroll = if delta < 0. {
                        (s.cal_scroll + 1).min(max_scroll)
                    } else {
                        s.cal_scroll.saturating_sub(1)
                    };
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_TODO
                    && s.todos.len() > TODO_ROWS
                    && y >= ROW_Y0
                {
                    s.todo_scroll = if delta < 0. {
                        s.todo_scroll + 1
                    } else {
                        s.todo_scroll.saturating_sub(1)
                    };
                    s.clamp_todo_scroll();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_NOTIF
                    && s.notif_history.len() > NOTIF_ROWS
                    && y >= NOTIF_Y0
                {
                    s.notif_scroll = if delta < 0. {
                        s.notif_scroll + 1
                    } else {
                        s.notif_scroll.saturating_sub(1)
                    };
                    s.clamp_notif_scroll();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_SHELF
                    && count > 4
                    && y >= CARD_Y
                {
                    let total_w = count as f64 * CARD_W + (count - 1) as f64 * CARD_GAP;
                    let max_scroll = (total_w - (EXP_W - 48.)).max(0.);
                    s.shelf_scroll = (s.shelf_scroll - delta * 0.5).clamp(0., max_scroll);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if let Some(drag) = s.quick_drag {
                    if msg == 0x020a
                        && drag.active
                        && s.active_tab == TAB_QUICK
                        && !s.quick_add_mode
                    {
                        let max_scroll = quick_max_scroll(s.quick_items.len());
                        if max_scroll > 0 {
                            s.quick_scroll = if delta < 0. {
                                (s.quick_scroll + 1).min(max_scroll)
                            } else {
                                s.quick_scroll.saturating_sub(1)
                            };
                            s.reset_quick_drag_scroll();
                            let (px, py) = s.quick_pointer;
                            s.quick_drag_hover = quick_drag_drop_target(
                                px,
                                py,
                                s.quick_scroll * 2,
                                s.quick_items.len(),
                            );
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                    return 0;
                }
                if msg == 0x020a
                    && s.usable()
                    && s.active_tab == TAB_QUICK
                    && !s.quick_add_mode
                    && y >= 80.
                {
                    let filtered_len =
                        tasks::filter_quick_items_count(&s.quick_items, &s.quick_input);
                    let max_scroll = quick_max_scroll(filtered_len);
                    if max_scroll > 0 {
                        s.quick_scroll = if delta < 0. {
                            (s.quick_scroll + 1).min(max_scroll)
                        } else {
                            s.quick_scroll.saturating_sub(1)
                        };
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                }
                if s.expanded && s.progress > 0.5 {
                    // Wheel down / swipe right goes to the next page. One page per gesture: input is
                    // dropped while a switch is still landing, and touchpad deltas accumulate to a notch.
                    let step = if msg == 0x020e { delta } else { -delta };
                    let settling = s.tab_to != s.active_tab || s.tab_t < 0.6;
                    if settling || step.signum() != s.wheel_acc.signum() {
                        s.wheel_acc = 0.;
                    }
                    if !settling {
                        s.wheel_acc += step;
                        if s.wheel_acc.abs() >= 120. {
                            let next = if s.wheel_acc > 0. {
                                (s.active_tab + 1).min(TAB_COUNT - 1)
                            } else {
                                s.active_tab.saturating_sub(1)
                            };
                            s.wheel_acc = 0.;
                            if next != s.active_tab {
                                s.active_tab = next;
                                if s.active_tab == TAB_NOTIF {
                                    s.notif_unread = false;
                                }
                                InvalidateRect(hwnd, std::ptr::null(), 0);
                            }
                        }
                    }
                    return 0;
                }
            }
            0x0233 => {
                let hdrop = w as Handle;
                let count = DragQueryFileW(hdrop, 0xFFFFFFFF, null_mut(), 0);
                let mut paths = Vec::with_capacity(count as usize);
                for i in 0..count {
                    let len = DragQueryFileW(hdrop, i, null_mut(), 0);
                    let mut buf = vec![0u16; (len + 1) as usize];
                    DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
                    buf.pop();
                    paths.push(String::from_utf16_lossy(&buf));
                }
                DragFinish(hdrop);
                s.add_shelf_items(&paths, hwnd);
                return 0;
            }
            0x8004 => {
                if s.dragging_out || s.fullscreen_mode != FullscreenMode::None {
                    return 0;
                }
                s.expanded = true;
                s.active_tab = TAB_SHELF;
                s.ole_drag_target = None;
                s.layout(hwnd);
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x8005 => {
                if s.dragging_out {
                    return 0;
                }
                s.expanded = false;
                s.hover = -1;
                s.pressed = -1;
                s.shelf_hover = -1;
                s.shelf_remove_hover = -1;
                s.tab_hover = -1;
                s.add_button_hover = false;
                s.breadcrumb_hover = false;
                s.drag_source = None;
                s.drag_target = None;
                s.is_dragging = false;
                s.ole_drag_target = None;
                s.layout(hwnd);
                if s.fullscreen_mode != FullscreenMode::Exclusive {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x8006 => {
                if s.dragging_out {
                    return 0;
                }
                let paths = &*(w as *const Vec<String>);
                s.add_shelf_items(paths, hwnd);
                if s.fullscreen_mode == FullscreenMode::None {
                    s.expanded = true;
                }
                s.active_tab = TAB_SHELF;
                s.ole_drag_target = None;
                s.layout(hwnd);
                if s.fullscreen_mode != FullscreenMode::Exclusive {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x8008 => {
                diagnostics::info("shelf", "Browser image drop received");
                if s.dragging_out {
                    return 0;
                }
                let url = &*(w as *const Option<String>);
                s.web_drop_status.clear();
                if s.web_drop_rx.is_some() {
                    diagnostics::log(
                        "WARN",
                        "shelf",
                        "Browser image drop rejected: another download is active",
                    );
                    s.shelf_alert = Some("An image is already downloading. Please wait.".into());
                } else if let Some(url) = url {
                    s.web_drop_rx = Some(web_drop::start(url.clone()));
                } else {
                    diagnostics::log("WARN","shelf","Browser image drop rejected: no supported HTTPS image source; format details recorded during extraction");
                    s.shelf_alert=Some("This content is not supported. Wisp could not find a direct HTTPS image source. Browser-local or login-protected images may not be accessible.".into());
                }
                if s.fullscreen_mode == FullscreenMode::None {
                    s.expanded = true;
                }
                s.active_tab = TAB_SHELF;
                s.ole_drag_target = None;
                s.layout(hwnd);
                if s.fullscreen_mode != FullscreenMode::Exclusive {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                return 0;
            }
            0x8007 => {
                if s.dragging_out || s.fullscreen_mode != FullscreenMode::None {
                    return 0;
                }
                let screen_x = w as i32;
                let screen_y = l as i32;
                let mut r = Rect::default();
                GetWindowRect(hwnd, &mut r);
                let x = (screen_x - r.left) as f64 / s.scale;
                let y = (screen_y - r.top) as f64 / s.scale;
                s.update_ole_drag_hover(x, y);
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x215 => {
                // WM_CAPTURECHANGED
                if let Some(drag) = s.quick_drag.take() {
                    if drag.active {
                        s.quick_settling = Some(drag.idx);
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                }
                s.quick_drag_hover = None;
                s.reset_quick_drag_scroll();
                s.end_input_drag();
            }
            0x100 if s.active_input().is_some() && w != 27 => {
                if s.dragging_input().is_some() {
                    s.end_input_drag();
                    ReleaseCapture();
                }
                let shift = GetKeyState(0x10) < 0;
                let ctrl = GetKeyState(0x11) < 0;
                let id = s.active_input().unwrap();
                let (text, editor) = s.input_mut(id);
                match w {
                    0x41 if ctrl => {
                        editor.move_to(text, 0, false);
                        editor.move_to(text, text.len(), true);
                    }
                    0x43 | 0x58 if ctrl => {
                        if todo_input::copy(hwnd, &text[editor.selection()]) && w == 0x58 {
                            editor.delete(text, false);
                        }
                    }
                    0x56 if ctrl => {
                        if let Some(value) = todo_input::paste(hwnd) {
                            editor.replace(text, &value);
                        }
                    }
                    0x23..=0x25 | 0x27 => editor.navigate(text, w, shift),
                    0x2e => editor.delete(text, false),
                    _ => {}
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x102 if s.todo_editing && s.active_tab == TAB_TODO => {
                match w as u16 {
                    8 => s.todo_editor.delete(&mut s.todo_input, true),
                    13 => s.commit_todo(),
                    c if (0xd800..=0xdfff).contains(&c) => {
                        s.todo_editor.character(&mut s.todo_input, c)
                    }
                    c if c >= 32 && c != 127 => {
                        s.todo_editor.end_interaction();
                        if let Some(ch) = char::from_u32(c as u32) {
                            s.push_input(ch);
                        }
                    }
                    _ => {}
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x102 if s.active_tab == TAB_CAL && s.cal_editing => {
                match w as u16 {
                    8 => s.input_editors[0].delete(&mut s.cal_input, true),
                    13 => s.commit_cal_schedule(),
                    c => s.input_editors[0].character(&mut s.cal_input, c),
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x102 if s.active_tab == TAB_QUICK && s.quick_editing => {
                let c = w as u16;
                match c {
                    8 => {
                        s.input_editors[1].delete(&mut s.quick_input, true);
                    }
                    13 => {
                        let filtered = tasks::filter_quick_items(&s.quick_items, &s.quick_input);
                        if !filtered.is_empty() {
                            let cmd = filtered[0].command.clone();
                            launch_app(&cmd);
                            s.expanded = false;
                            s.layout(hwnd);
                        } else {
                            let cmd = s.quick_input.trim().to_string();
                            if !cmd.is_empty() {
                                launch_app(&cmd);
                                s.expanded = false;
                                s.layout(hwnd);
                            }
                        }
                    }
                    c => s.input_editors[1].character(&mut s.quick_input, c),
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x102 if s.active_tab == TAB_QUICK && s.quick_add_mode => {
                let c = w as u16;
                match c {
                    8 => {
                        let id = 3 + s.quick_add_field;
                        let (text, editor) = s.input_mut(id);
                        editor.delete(text, true);
                    }
                    9 => {
                        s.end_input_drag();
                        s.quick_add_field = (s.quick_add_field + 1) % 2;
                    }
                    13 => {
                        if s.quick_add_field == 0 && !s.quick_name_input.is_empty() {
                            s.quick_add_field = 1;
                        } else {
                            s.commit_quick_item();
                        }
                    }
                    c => {
                        let id = 3 + s.quick_add_field;
                        let (text, editor) = s.input_mut(id);
                        editor.character(text, c);
                    }
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x0008 => {
                if s.modal_dialog_open {
                    return 0;
                }
                if s.dragging_input().is_some() {
                    ReleaseCapture();
                }
                s.todo_editor.end_interaction();
                s.end_input_drag();
                // Focus moved to another app: stop typing, and close if the cursor is elsewhere.
                if s.todo_editing || s.cal_editing || s.quick_editing || s.quick_add_mode {
                    s.todo_editing = false;
                    s.cal_editing = false;
                    s.quick_editing = false;
                    s.quick_add_mode = false;
                    let mut r = Rect::default();
                    GetWindowRect(hwnd, &mut r);
                    let mut c = Point::default();
                    GetCursorPos(&mut c);
                    if !s.smoke
                        && !(c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom)
                    {
                        s.expanded = false;
                        s.layout(hwnd);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0x100 if w == 27 => {
                if s.dragging_input().is_some() {
                    ReleaseCapture();
                }
                s.end_input_drag();
                if s.active_tab == TAB_QUICK {
                    if let Some(drag) = s.quick_drag.take() {
                        ReleaseCapture();
                        s.quick_drag_hover = None;
                        s.reset_quick_drag_scroll();
                        if drag.active {
                            s.quick_settling = Some(drag.idx);
                        }
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                    if s.quick_add_mode {
                        s.quick_add_mode = false;
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                    if s.quick_editing {
                        s.quick_editing = false;
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        return 0;
                    }
                }
                if s.todo_editing {
                    if s.todo_editor.dragging {
                        ReleaseCapture();
                    }
                    s.todo_editor.end_interaction();
                    s.todo_editing = false;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if s.cal_editing {
                    s.close_composer();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                if s.active_folder.is_some() {
                    s.active_folder = None;
                    s.shelf_scroll = 0.;
                    s.shelf_hover = -1;
                    s.shelf_remove_hover = -1;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
                s.expanded = false;
                s.hover = -1;
                s.pressed = -1;
                s.shelf_hover = -1;
                s.shelf_remove_hover = -1;
                s.tab_hover = -1;
                s.add_button_hover = false;
                s.breadcrumb_hover = false;
                s.drag_source = None;
                s.drag_target = None;
                s.is_dragging = false;
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            0x1a => {
                s.reduced_motion = s.settings.follow_windows_animations && reduced_motion();
                if let Some(tray) = &mut s.tray {
                    tray.refresh_theme();
                }
                if s.settings_win.is_open() {
                    settings_win::SettingsWindow::paint(s);
                }
                return 0;
            }
            tray::CALLBACK => {
                if s.modal_dialog_open {
                    return 0;
                }
                let chosen = match &s.tray {
                    Some(tray) => {
                        s.menu_active = true;
                        let chosen = tray.handle(l);
                        s.menu_active = false;
                        chosen
                    }
                    None => 0,
                };
                match chosen {
                    tray::item::QUIT => {
                        DestroyWindow(hwnd);
                    }
                    tray::item::SETTINGS => {
                        settings_win::SettingsWindow::open(s);
                    }
                    _ => {}
                }
                return 0;
            }
            0x0010 => {
                if s.modal_dialog_open {
                    return 0;
                }
            }
            m if s.tray.as_ref().is_some_and(|t| t.is_taskbar_created(m)) => {
                if let Some(tray) = &s.tray {
                    tray.add();
                }
                if s.fullscreen_mode == FullscreenMode::None {
                    restore_topmost(hwnd, s.settings_win.hwnd());
                }
                return 0;
            }
            0x7e | 0x2e0 => {
                s.fullscreen_checked = None;
                s.update_fullscreen(hwnd, std::time::Instant::now());
                s.layout(hwnd);
                return 0;
            }
            2 => {
                if !s.smoke && s.shelf_dirty && s.shelf_load_rx.is_none() {
                    s.shelf_dirty = false;
                    let data = serialize_shelf(&s.shelf_items);
                    if data != s.shelf_saved {
                        tasks::write_data_async("shelf.txt", data.clone());
                        s.shelf_saved = data;
                    }
                }
                s.settings_win.destroy();
                s.tray = None;
                RevokeDragDrop(hwnd);
                OleUninitialize();
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, w, l)
}
/// Frame-thread pace, chosen by the UI thread at the end of each tick.
const PACE_IDLE: u8 = 0;
const PACE_AMBIENT: u8 = 1;
const PACE_MOTION: u8 = 2;
/// Ambient animation cadence (~30 Hz) for steady waveform / scrubber / download bar updates.
const AMBIENT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(33);

/// True when an incoming notification should light up the unread badge/bubble: always when
/// collapsed (even if Notifications was the last opened tab) or when another tab is open.
fn should_mark_notif_unread(expanded: bool, active_tab: usize) -> bool {
    !expanded || active_tab != TAB_NOTIF
}

/// True when a continuous ambient visual (playing waveform, Music scrubber, or Music side bubble)
/// is currently visible and needs steady `PACE_AMBIENT` repaints even after all springs settle.
fn ambient_visual_active(
    expanded: bool,
    active_tab: usize,
    media_playing: bool,
    reduced_motion: bool,
    collapsed_fade: f64,
    timer_t: f64,
    music_bubble_visible: bool,
) -> bool {
    if !media_playing || reduced_motion {
        return false;
    }
    if expanded {
        active_tab == TAB_MUSIC
    } else {
        collapsed_fade > 0.001 && (timer_t < 0.999 || music_bubble_visible)
    }
}

/// Auto-reset Win32 event used to wake the frame thread immediately on UI input without locks.
struct WakeEvent(Handle);
unsafe impl Send for WakeEvent {}
unsafe impl Sync for WakeEvent {}
impl WakeEvent {
    unsafe fn new() -> Self {
        Self(CreateEventW(null_mut(), 0, 0, std::ptr::null()))
    }
    #[cfg(test)]
    fn null() -> Self {
        Self(null_mut())
    }
    fn signal(&self) {
        if !self.0.is_null() {
            unsafe {
                SetEvent(self.0);
            }
        }
    }
    fn wait(&self, ms: u32) {
        if !self.0.is_null() {
            unsafe {
                WaitForSingleObject(self.0, ms);
            }
        } else {
            std::thread::sleep(std::time::Duration::from_millis(ms as u64));
        }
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
#[link(name = "user32")]
extern "system" {
    fn GetDC(hwnd: Hwnd) -> Handle;
    fn ReleaseDC(hwnd: Hwnd, dc: Handle) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn GetTopWindow(hwnd: Hwnd) -> Hwnd;
    fn GetWindow(hwnd: Hwnd, cmd: u32) -> Hwnd;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
    fn IsIconic(hwnd: Hwnd) -> i32;
    fn GetClassNameW(hwnd: Hwnd, name: *mut u16, count: i32) -> i32;
}
/// Fullscreen state of the active foreground window on the primary display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FullscreenMode {
    /// Normal desktop or maximized window: notch is visible and interactive.
    None,
    /// Borderless / windowed-fullscreen game or fullscreen browser video on primary display:
    /// notch stays visible as a passive click-through HUD (`WS_EX_TRANSPARENT`).
    Borderless,
    /// Exclusive Direct3D fullscreen (or DXGI topmost fullscreen) on primary display:
    /// notch hides completely (`SW_HIDE`) with zero paint, layout, or screen capture work.
    Exclusive,
}
struct ForegroundInfo {
    quns: u32,
    is_own: bool,
    is_desktop_or_shell: bool,
    visible_and_unminimized: bool,
    rect: Rect,
    screen_w: i32,
    screen_h: i32,
    style: u32,
    ex_style: u32,
}
const HWND_TOPMOST: isize = -1;
const HWND_NOTOPMOST: isize = -2;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020;

fn layout_zorder(mode: FullscreenMode, modal_or_menu: bool) -> (Hwnd, u32) {
    if mode == FullscreenMode::None && !modal_or_menu {
        (HWND_TOPMOST as Hwnd, SWP_NOACTIVATE)
    } else {
        (null_mut(), SWP_NOACTIVATE | SWP_NOZORDER)
    }
}

fn is_desktop_or_shell_class(class: &str) -> bool {
    matches!(
        class,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}
fn is_topmost_ignored_class(class: &str) -> bool {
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
fn classify_fullscreen_mode(info: &ForegroundInfo) -> FullscreenMode {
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
    let on_primary = (0..info.screen_w).contains(&cx) && (0..info.screen_h).contains(&cy);
    if !on_primary {
        return FullscreenMode::None;
    }
    if info.quns == QUNS_RUNNING_D3D_FULL_SCREEN {
        return FullscreenMode::Exclusive;
    }
    let covers_primary =
        r.left <= 0 && r.top <= 0 && r.right >= info.screen_w && r.bottom >= info.screen_h;
    if !covers_primary {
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
unsafe fn dwm_get_window_attribute(hwnd: Hwnd, attr: u32, out: *mut c_void, size: u32) -> bool {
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
unsafe fn visible_window_rect(hwnd: Hwnd) -> Rect {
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
unsafe fn cloaked(hwnd: Hwnd) -> bool {
    let mut value = 0u32;
    dwm_get_window_attribute(hwnd, 14, (&mut value as *mut u32).cast(), 4) && value != 0
}
unsafe fn detect_fullscreen_mode(own: Hwnd, settings_hwnd: Hwnd) -> FullscreenMode {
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
        rect: visible_window_rect(fg),
        screen_w: GetSystemMetrics(0),
        screen_h: GetSystemMetrics(1),
        style: GetWindowLongPtrW(fg, -16) as u32,
        ex_style: GetWindowLongPtrW(fg, -20) as u32,
    };
    classify_fullscreen_mode(&info)
}
unsafe fn set_click_through(hwnd: Hwnd, enable: bool) {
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
unsafe fn ensure_topmost(hwnd: Hwnd) {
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
unsafe fn topmost_blocker(hwnd: Hwnd, settings_hwnd: Hwnd) -> Hwnd {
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
unsafe fn restore_topmost(hwnd: Hwnd, settings_hwnd: Hwnd) {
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
fn eq_wide_ascii(wide: &[u16], ascii: &[u8]) -> bool {
    wide.len() == ascii.len() && wide.iter().zip(ascii.iter()).all(|(&w, &a)| w == a as u16)
}
/// True when the topmost real window under `footprint` (screen pixels) is an app window rather than
/// the desktop: something would sit behind the closed notch. Click-through overlays are ignored.
unsafe fn covers_window(own: Hwnd, footprint: Rect) -> bool {
    let mut w = GetTopWindow(null_mut());
    while !w.is_null() {
        if w != own
            && IsWindowVisible(w) != 0
            && IsIconic(w) == 0
            && GetWindowLongPtrW(w, -20) as u32 & 0x20 == 0
        {
            let mut r = Rect::default();
            GetWindowRect(w, &mut r);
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
                return !eq_wide_ascii(class, b"Progman") && !eq_wide_ascii(class, b"WorkerW");
            }
        }
        w = GetWindow(w, 2);
    }
    false
}
#[link(name = "gdi32")]
extern "system" {
    fn BitBlt(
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
struct ScreenGrabber {
    dc: Handle,
    bitmap: Handle,
    original: Handle,
    bits: *mut u32,
    w: i32,
    h: i32,
}
impl ScreenGrabber {
    fn new() -> Self {
        Self {
            dc: null_mut(),
            bitmap: null_mut(),
            original: null_mut(),
            bits: null_mut(),
            w: 0,
            h: 0,
        }
    }
    unsafe fn reset_surface(&mut self) {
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
    unsafe fn grab(&mut self, area: Rect) -> Option<&[u32]> {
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
struct CoverJob {
    own: usize,
    footprint: Rect,
    areas: Vec<Rect>,
    generation: u64,
}
struct CoverResult {
    generation: u64,
    covers: bool,
}
struct CoverWorker {
    tx: std::sync::mpsc::Sender<CoverJob>,
    rx: std::sync::mpsc::Receiver<CoverResult>,
}
impl CoverWorker {
    fn start(wake: std::sync::Arc<WakeEvent>) -> Self {
        let (job_tx, job_rx) = std::sync::mpsc::channel::<CoverJob>();
        let (res_tx, res_rx) = std::sync::mpsc::channel::<CoverResult>();
        std::thread::Builder::new()
            .name("wisp-cover-worker".into())
            .spawn(move || unsafe {
                let mut grabber = ScreenGrabber::new();
                while let Ok(job) = job_rx.recv() {
                    let covers = covers_window(job.own as Hwnd, job.footprint)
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
fn areas_bounding_box(areas: &[Rect]) -> Option<Rect> {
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
unsafe fn grab_screen(a: &Rect) -> Vec<u32> {
    let mut grabber = ScreenGrabber::new();
    grabber.grab(*a).map(|s| s.to_vec()).unwrap_or_default()
}
/// True when the screen pixels in each area of `areas` are all one flat color, give or take
/// antialiasing noise, using a single bounding-box `BitBlt` into the reused `grabber`.
unsafe fn screen_is_flat_with(grabber: &mut ScreenGrabber, areas: &[Rect]) -> bool {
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
fn cover_step(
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
fn is_flat_subrect(buf: &[u32], buf_w: usize, x0: usize, y0: usize, w: usize, h: usize) -> bool {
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
fn is_flat(pixels: &[u32]) -> bool {
    is_flat_subrect(pixels, pixels.len(), 0, 0, pixels.len(), 1)
}
/// One frame at the primary display's refresh rate (60 Hz if Windows does not say).
fn refresh_interval() -> std::time::Duration {
    let hz = unsafe {
        let dc = GetDC(null_mut());
        let hz = GetDeviceCaps(dc, 116);
        ReleaseDC(null_mut(), dc);
        hz
    };
    std::time::Duration::from_secs_f64(
        1. / if (24..=500).contains(&hz) {
            hz as f64
        } else {
            60.
        },
    )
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
        let mut state = Box::new(State::new(
            hwnd,
            std::env::args().any(|a| a == "--smoke-test"),
            drop_target,
        ));
        state.apply_settings();
        state.snap_switches();
        SetWindowLongPtrW(hwnd, -21, (&mut *state) as *mut State as isize);
        state.update_fullscreen(hwnd, std::time::Instant::now());
        if state.fullscreen_mode != FullscreenMode::Exclusive {
            state.layout(hwnd);
            ShowWindow(hwnd, 4);
            ensure_topmost(hwnd);
        }
        updater::health_ready();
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
                        // is off or the session is locked it can return at once (or fail); then fall back to the
                        // timer so the UI thread is never flooded and WM_PAINT is never starved.
                        let waited = flush() >= 0;
                        let elapsed = last.elapsed();
                        if !waited || elapsed < std::time::Duration::from_millis(4) {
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
mod tests {
    use super::*;

    #[test]
    fn test_file_data_object_carries_paths() {
        unsafe {
            OleInitialize(null_mut());
        }
        // The shell hands back long names, while TEMP can be a short 8.3 path (RUNNER~1 on CI),
        // so start from the long form.
        let temp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let temp = temp.to_string_lossy();
        let dir =
            std::path::PathBuf::from(temp.trim_start_matches(r"\\?\")).join("wisp-dragout-test");
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        let a = dir.join("a.txt");
        let b = sub.join("b.txt");
        std::fs::write(&a, "a").unwrap();
        std::fs::write(&b, "b").unwrap();
        let paths = vec![
            a.to_string_lossy().to_string(),
            b.to_string_lossy().to_string(),
        ];
        let data = unsafe { file_data_object(&paths) };
        assert!(!data.is_null(), "SHCreateDataObject failed");
        let got = unsafe { extract_hdrop_paths(data as *mut IDataObject) };
        unsafe {
            ((*(*(data as *mut IDataObject)).lp_vtbl).release)(data);
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(got, paths);
    }

    #[test]
    fn test_cover_step_does_not_ping_pong() {
        let (mut pending, mut count) = (false, 0u8);
        // Content seen twice shrinks it (well after start-up).
        assert!(!cover_step(false, &mut pending, &mut count, 10., true));
        assert!(cover_step(false, &mut pending, &mut count, 10., true));
        // Clear checks only grow it back after eight in a row, and not within 3 s of the last switch.
        let mut covered = true;
        for i in 0..7 {
            covered = cover_step(covered, &mut pending, &mut count, 5. + i as f64, false);
            assert!(covered, "grew back after {} clear checks", i + 1);
        }
        assert!(
            cover_step(true, &mut pending, &mut count, 1., false),
            "cooldown ignored"
        );
        assert!(!cover_step(true, &mut pending, &mut count, 3.5, false));
        // Alternating observations never switch it.
        let (mut pending, mut count, mut covered) = (true, 2u8, true);
        for i in 0..40 {
            covered = cover_step(covered, &mut pending, &mut count, 10., i % 2 == 0);
            assert!(covered);
        }
    }

    #[test]
    fn test_flat_detection() {
        let bar = vec![0xf0f0f0u32; 1000];
        assert!(is_flat(&bar));
        // Antialiasing noise and a faint gradient still count as empty.
        let noisy: Vec<u32> = (0..1000)
            .map(|i| if i % 50 == 0 { 0xe8e8e8 } else { 0xf2f2f2 })
            .collect();
        assert!(is_flat(&noisy));
        // Tab text or icons: a few percent of clearly different pixels.
        let tabs: Vec<u32> = (0..1000)
            .map(|i| if i % 20 < 2 { 0x202020 } else { 0xf0f0f0 })
            .collect();
        assert!(!is_flat(&tabs));
        // One side a tab, the other the empty strip: two different flat colors.
        let split: Vec<u32> = (0..1000)
            .map(|i| if i < 500 { 0x3c3c3c } else { 0xdedede })
            .collect();
        assert!(!is_flat(&split));
    }

    #[test]
    fn test_font_installed_detects_substitution() {
        unsafe {
            assert!(font_installed("Segoe UI"));
            assert!(!font_installed("Definitely Not A Real Font 7f3a"));
        }
    }

    #[test]
    fn test_bundled_inter_loads() {
        unsafe {
            let face = font_faces();
            if !font_installed("SF Pro Display") {
                assert_eq!((face(400), face(500)), ("Inter", "Inter Medium"));
            }
            // Either way the bundled files register privately and resolve by name.
            assert!(font_installed("Inter") && font_installed("Inter Medium"));
        }
    }

    #[test]
    fn test_shelf_round_trip() {
        let items = vec![
            create_shelf_item("C:\\a\\one.txt"),
            create_folder_item(vec![
                create_shelf_item("C:\\b\\two.png"),
                create_shelf_item("D:\\three.zip"),
            ]),
        ];
        let parsed = parse_shelf(&serialize_shelf(&items));
        assert_eq!(
            parsed,
            vec![
                vec!["C:\\a\\one.txt".to_string()],
                vec!["C:\\b\\two.png".to_string(), "D:\\three.zip".to_string()]
            ]
        );
        assert!(parse_shelf("X\tC:\\x\nF\t\nG\n").is_empty());
    }

    #[test]
    fn test_com_struct_layouts() {
        assert_eq!(std::mem::size_of::<PointL>(), 8);
        assert_eq!(std::mem::size_of::<Guid>(), 16);
        assert_eq!(std::mem::size_of::<FormatEtc>(), 32);
        assert_eq!(std::mem::size_of::<StgMedium>(), 24);
        assert_eq!(std::mem::size_of::<DropTarget>(), 16);
    }

    #[test]
    fn test_guid_values() {
        assert_eq!(IID_IUNKNOWN.data1, 0);
        assert_eq!(IID_IUNKNOWN.data4, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
        assert_eq!(IID_IDROPTARGET.data1, 0x00000122);
        assert_eq!(IID_IDROPTARGET.data4, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
    }

    #[test]
    fn test_drop_target_query_interface() {
        let mut target = DropTarget {
            lp_vtbl: &DROP_TARGET_VTBL,
            hwnd: null_mut(),
        };
        let mut ppv = null_mut();
        unsafe {
            let hr = dt_query_interface(&mut target, &IID_IDROPTARGET, &mut ppv);
            assert_eq!(hr, 0);
            assert_eq!(ppv, &mut target as *mut DropTarget as *mut c_void);

            ppv = null_mut();
            let hr2 = dt_query_interface(&mut target, &IID_IUNKNOWN, &mut ppv);
            assert_eq!(hr2, 0);
            assert_eq!(ppv, &mut target as *mut DropTarget as *mut c_void);

            ppv = null_mut();
            let bad_guid = Guid {
                data1: 1,
                data2: 2,
                data3: 3,
                data4: [0; 8],
            };
            let hr3 = dt_query_interface(&mut target, &bad_guid, &mut ppv);
            assert_ne!(hr3, 0);
            assert!(ppv.is_null());
        }
    }

    #[test]
    fn test_drop_target_ref_counting() {
        let mut target = DropTarget {
            lp_vtbl: &DROP_TARGET_VTBL,
            hwnd: null_mut(),
        };
        unsafe {
            assert_eq!(dt_add_ref(&mut target), 1);
            assert_eq!(dt_release(&mut target), 1);
        }
    }

    #[test]
    fn todo_selection_replaces_unicode_in_middle() {
        let mut s = create_test_state();
        s.todo_input = "a😀éz".into();
        s.todo_editor.move_to(&s.todo_input, 1, false);
        s.todo_editor.move_to(&s.todo_input, 7, true);
        s.push_input('中');
        assert_eq!(s.todo_input, "a中z");
        assert_eq!(s.todo_editor.caret, 4);
    }

    #[test]
    fn todo_window_messages_preserve_enter_escape_and_focus_lifecycle() {
        unsafe {
            // Hidden, isolated window: no clipboard, input injection or app startup.
            let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());
            let mut s = create_test_state();
            s.smoke = true;
            s.active_tab = TAB_TODO;
            s.todo_editing = true;
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);
            procedure(hwnd, 0x102, 'a' as usize, 0);
            procedure(hwnd, 0x102, 0xd83d, 0);
            procedure(hwnd, 0x102, 0xde00, 0);
            procedure(hwnd, 0x100, 0x24, 0);
            procedure(hwnd, 0x102, 'b' as usize, 0);
            assert_eq!(s.todo_input, "ba😀");
            procedure(hwnd, 0x100, 0x2e, 0);
            assert_eq!(s.todo_input, "b😀");
            procedure(hwnd, 0x102, 13, 0);
            assert_eq!(s.todos[0].text, "b😀");
            assert!(s.todo_editing);
            assert!(s.todo_input.is_empty());
            procedure(hwnd, 0x102, 'z' as usize, 0);
            procedure(hwnd, 0x100, 27, 0);
            assert!(!s.todo_editing);
            assert_eq!(s.todo_input, "z");
            s.todo_editing = true;
            procedure(hwnd, 0x0008, 0, 0);
            assert!(!s.todo_editing);
            assert_eq!(s.todo_input, "z");
            s.todo_editing = true;
            s.active_tab = TAB_CAL;
            procedure(hwnd, 0x102, 'x' as usize, 0);
            assert_eq!(s.todo_input, "z");
            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn other_input_editors_preserve_limits_and_independent_selections() {
        let mut s = create_test_state();
        for id in 1..=4 {
            let (text, editor) = s.input_mut(id);
            editor.replace(text, "a😀éz");
            editor.move_to(text, 1, false);
            editor.move_to(text, 7, true);
            editor.replace(text, "中");
            assert_eq!(text, "a中z");
            editor.move_to(text, 0, false);
            editor.move_to(text, text.len(), true);
            editor.replace(text, &"x".repeat(600));
            let expected = match id {
                1 => 100,
                4 => QUICK_CMD_LIMIT,
                _ => 80,
            };
            assert_eq!(text.len(), expected);
        }
        assert!(s.todo_input.is_empty());
    }

    #[test]
    fn updater_settings_targets_stay_inside_the_updates_page() {
        let ctx = settings_win::HitContext {
            section: settings_win::SettingsSection::Updates,
            has_custom_image: false,
            bg_style: 3,
            update_action_enabled: true,
            update_downloading: false,
        };
        assert_eq!(
            settings_win::hit_test(ctx, 350., settings_win::UPD_CARD_Y + 26.),
            settings_win::HIT_UPD_AUTO
        );
        assert_eq!(
            settings_win::hit_test(
                ctx,
                settings_win::UPD_ACTION_X + 60.,
                settings_win::UPD_ACTION_Y + 15.
            ),
            settings_win::HIT_UPD_ACTION
        );
        assert_eq!(
            settings_win::hit_test(ctx, settings_win::SET_WIN_W + 10., 75.),
            settings_win::HIT_NONE
        );
        let lines = update_note_lines("one two\nthree");
        assert_eq!(lines, vec!["one two", "three"]);
    }

    #[test]
    fn shelf_alert_yes_button_fits_inside_shelf() {
        let mut s = create_test_state();
        s.active_tab = TAB_SHELF;
        let (x, y, w, h) = shelf_alert_button(&s);
        assert!(x >= 0. && y >= 0.);
        assert!(x + w <= page_w(TAB_SHELF));
        assert!(y + h <= s.page_h(TAB_SHELF));
        assert!(s.shelf_alert.is_none());
    }

    #[test]
    fn quick_icon_target_preserves_quoted_paths_and_strips_arguments() {
        assert_eq!(
            quick_icon_target("\"C:\\Program Files\\App\\app.exe\" --flag"),
            "C:\\Program Files\\App\\app.exe"
        );
        assert_eq!(quick_icon_target("notepad.exe example.txt"), "notepad.exe");
        assert_eq!(quick_icon_target("ms-settings:"), "ms-settings:");
    }

    #[test]
    fn quick_icon_resize_normalizes_straight_premul_and_legacy_alpha() {
        let straight = vec![0x80_FF_00_00u32; 4 * 4];
        let out = premul_bgra_resize(&straight, 4, 4, 2);
        assert_eq!(out.len(), 4);
        let p = out[0];
        assert_eq!(p >> 24, 0x80);
        assert!(((p >> 16) & 255) >= 0x7F && ((p >> 16) & 255) <= 0x81);
        assert_eq!((p >> 8) & 255, 0);
        assert_eq!(p & 255, 0);

        let legacy = vec![0x00_20_40_60u32; 4 * 4];
        let out_legacy = premul_bgra_resize(&legacy, 4, 4, 2);
        assert_eq!(out_legacy[0] >> 24, 255);
        assert_eq!((out_legacy[0] >> 16) & 255, 0x20);

        let premul = vec![0x80_40_20_10u32; 4 * 4];
        let out_premul = premul_bgra_resize(&premul, 4, 4, 2);
        let pm = out_premul[0];
        let a = pm >> 24;
        assert!((pm >> 16 & 255) <= a && (pm >> 8 & 255) <= a && (pm & 255) <= a);
    }

    #[test]
    fn quick_preview_slot_shifts_neighbors_around_drag() {
        assert_eq!(quick_preview_slot(1, 0, Some(3)), 0);
        assert_eq!(quick_preview_slot(2, 0, Some(3)), 1);
        assert_eq!(quick_preview_slot(3, 0, Some(3)), 2);
        assert_eq!(quick_preview_slot(4, 0, Some(3)), 4);
        assert_eq!(quick_preview_slot(0, 3, Some(1)), 0);
        assert_eq!(quick_preview_slot(1, 3, Some(1)), 2);
        assert_eq!(quick_preview_slot(2, 3, Some(1)), 3);
        assert_eq!(quick_preview_slot(2, 0, None), 2);
    }

    #[test]
    fn quick_drop_target_picks_nearest_slot_inside_grid_and_none_outside() {
        let (x1, y1) = quick_card_pos(1);
        assert_eq!(quick_drop_target(x1 + 20., y1 + 20., 0, 6), Some(1));
        assert!(quick_drop_target(24. + QUICK_CARD_W + 6., 86. + 20., 0, 6).is_some());
        assert_eq!(quick_drop_target(100., 50., 0, 6), None);
        assert_eq!(quick_drop_target(100., QUICK_H + 10., 0, 6), None);
        // With only 2 items on row 0, empty space in lower rows must return None.
        assert_eq!(quick_drop_target(100., 220., 0, 2), None);
    }

    #[test]
    fn quick_icon_resize_avoids_alpha_squared_edge_halo() {
        // Left half opaque white, right half transparent black -> 4x4 down to 2x2 or 1x1.
        let mut img = vec![0u32; 4 * 4];
        for y in 0..4 {
            img[y * 4] = 0xFF_FF_FF_FF;
            img[y * 4 + 1] = 0xFF_FF_FF_FF;
        }
        let out = premul_bgra_resize(&img, 4, 4, 1);
        let p = out[0];
        let a = p >> 24;
        let r = (p >> 16) & 255;
        // Premultiplied white at ~50% alpha must have R == A (within 2), not ~A/2 (alpha^2 darkening).
        assert!(a >= 110 && a <= 145, "unexpected alpha {a}");
        assert!(r.abs_diff(a) <= 2, "alpha^2 dark edge halo: r={r}, a={a}");
    }

    #[test]
    fn quick_drag_spring_animates_and_respects_reduced_motion() {
        let mut s = create_test_state();
        s.active_tab = TAB_QUICK;
        s.tab_to = TAB_QUICK;
        s.panel_w = QUICK_W;
        s.panel_h = QUICK_H;
        s.sync_quick_motion(true);
        let (x0, y0) = quick_card_pos(0);
        let (x1, y1) = quick_card_pos(1);
        s.quick_drag = Some(QuickDrag {
            idx: 0,
            sx: x0 + 20.,
            sy: y0 + 20.,
            start_scroll_y: 0.,
            active: true,
        });
        s.quick_pointer = (x1 + 20., y1 + 20.);
        s.quick_drag_hover = Some(1);

        assert!(s.advance(0.016));
        assert!(s.quick_motion[0].x > x0);
        assert!(s.quick_motion[1].x < x1);
        assert!(s.quick_drag_lift > 0.);

        s.reduced_motion = true;
        s.advance(0.016);
        assert!((s.quick_motion[1].x - x0).abs() < 0.01);
        assert_eq!(s.quick_drag_lift, 1.);
    }

    #[test]
    fn quick_scroll_spring_animates_clamps_and_respects_reduced_motion() {
        assert_eq!(quick_max_scroll(0), 0);
        assert_eq!(quick_max_scroll(6), 0);
        assert_eq!(quick_max_scroll(7), 1);
        assert_eq!(quick_max_scroll(8), 1);
        assert_eq!(quick_max_scroll(9), 2);
        assert_eq!(quick_max_scroll(10), 2);

        let mut s = create_test_state();
        s.active_tab = TAB_QUICK;
        s.tab_to = TAB_QUICK;
        s.panel_w = QUICK_W;
        s.panel_h = QUICK_H;
        while s.quick_items.len() < 10 {
            s.quick_items.push(tasks::QuickItem {
                name: format!("App {}", s.quick_items.len()),
                command: "notepad".into(),
            });
        }

        s.quick_scroll = 2;
        s.quick_scroll_pos = 0.;
        s.quick_scroll_vel = 0.;
        assert!(s.advance(0.016));
        assert!(s.quick_scroll_pos > 0. && s.quick_scroll_pos < 2.);

        // Clamping when list shrinks
        s.quick_items.truncate(7);
        s.clamp_quick_scroll(false);
        assert_eq!(s.quick_scroll, 1);

        // Reduced motion snaps immediately
        s.reduced_motion = true;
        s.quick_scroll_pos = 0.;
        s.advance(0.016);
        assert_eq!(s.quick_scroll_pos, 1.);
        assert_eq!(s.quick_scroll_vel, 0.);
    }

    pub(crate) fn create_test_state() -> State {
        State {
            expanded: true,
            progress: 1.,
            velocity: 0.,
            play_progress: 0.,
            play_velocity: 0.,
            reduced_motion: false,
            scale: 1.0,
            fonts: [null_mut(); 8],
            ticks: 0,
            smoke: false,
            verified: false,
            smoke_shelf_verified: false,
            smoke_drag_verified: false,
            drop_target: null_mut(),
            media: media::Media::default(),
            receiver: std::sync::mpsc::channel().1,
            hover: -1,
            pressed: -1,
            clock: std::time::Instant::now(),
            last_frame: std::time::Instant::now(),
            dc: null_mut(),
            bitmap: null_mut(),
            original: null_mut(),
            pixels: null_mut(),
            stride: 720,
            text_buffer: std::cell::RefCell::new(Vec::new()),
            text_cache: Default::default(),
            icon_cache: Default::default(),
            renderer: None,
            running: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            pace: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(PACE_MOTION)),
            wake: std::sync::Arc::new(WakeEvent::null()),
            menu_active: false,
            modal_dialog_open: false,
            last_minute: 0,
            last_caret_phase: -1,
            shelf_items: Vec::new(),
            active_tab: TAB_SHELF,
            tab_from: TAB_SHELF,
            tab_to: TAB_SHELF,
            tab_t: 1.,
            tab_vel: 0.,
            panel_w: EXP_W,
            panel_vel: 0.,
            wheel_acc: 0.,
            todos: Vec::new(),
            todo_input: String::new(),
            todo_editor: Default::default(),
            input_editors: [100, 80, 80, QUICK_CMD_LIMIT].map(todo_input::Editor::with_limit),
            todo_editing: false,
            todo_scroll: 0,
            quick_items: tasks::default_quick_items(),
            quick_input: String::new(),
            quick_editing: false,
            quick_scroll: 0,
            quick_scroll_pos: 0.,
            quick_scroll_vel: 0.,
            quick_drag: None,
            quick_pointer: (0., 0.),
            quick_drag_hover: None,
            quick_settling: None,
            quick_drag_lift: 0.,
            quick_drag_lift_v: 0.,
            quick_drag_scroll_dir: 0,
            quick_drag_scroll_t: 0.,
            quick_motion: Vec::new(),
            quick_add_mode: false,
            quick_add_t: 0.,
            quick_add_tv: 0.,
            quick_name_input: String::new(),
            quick_cmd_input: String::new(),
            quick_add_field: 0,
            calendar: tasks::CalendarState::new(2026, 11, 1, Vec::new()),
            cal_input: String::new(),
            cal_editing: false,
            cal_editing_id: None,
            cal_time: Some(9 * 60),
            cal_end: String::new(),
            compose_t: 0.,
            compose_v: 0.,
            agenda_t: 1.,
            agenda_v: 0.,
            agenda_key: (0, 0, 0),
            cal_scroll: 0,
            pomo: tasks::Pomodoro::new(),
            pomo_anim: PomoAnim::default(),
            music_anim: MusicAnim::default(),
            cal_anim: CalAnim::new(2026, 11),
            todo_anim: TodoAnim::default(),
            shelf_anim: ShelfAnim::default(),
            quick_anim: QuickAnim::default(),
            notif_anim: NotifAnim::default(),
            ui_animating: false,
            timer_t: 0.,
            timer_vel: 0.,
            alert_until: None,
            last_pomo_sec: 0,
            lyrics_tx: None,
            lyrics_rx: None,
            lyrics_key: String::new(),
            lyrics: lyrics::Status::NotFound,
            lyrics_on: false,
            lyrics_t: 0.,
            lyrics_tv: 0.,
            lyric_scroll: -1.,
            lyric_vel: 0.,
            lyric_view_scroll: -1.,
            lyric_view_vel: 0.,
            lyric_manual_until: None,
            lyric_manual_target: 0.,
            lyric_follow_t: 0.,
            lyric_follow_tv: 0.,
            lyric_heights: std::cell::RefCell::new(Vec::new()),
            lyric_tops: std::cell::RefCell::new(Vec::new()),
            lyric_hits: std::cell::RefCell::new(Vec::new()),
            play_pos: 0.,
            panel_h: EXP_H,
            panel_hv: 0.,
            volume: volume::Volume::none(),
            vol_level: -1.,
            vol_muted: false,
            vol_drag: false,
            vol_checked: None,
            vol_refreshed: None,
            clyric_t: 0.,
            clyric_tv: 0.,
            lyric_w: COL_W,
            lyric_wv: 0.,
            lyric_w_target: COL_W,
            clyric_key: (-2, false),
            last_sample: -1.,
            dragging_out: false,
            shelf_saved: String::new(),
            shelf_dirty: false,
            shelf_load_rx: None,
            tray: None,
            shelf_scroll: 0.,
            shelf_hover: -1,
            shelf_remove_hover: -1,
            tab_hover: -1,
            header_hover_last: -1,
            header_hover_clear_tab: usize::MAX,
            header_hover_panel_w: 0.,
            header_hover_x: 0.,
            header_hover_vx: 0.,
            header_hover_w: 0.,
            header_hover_vw: 0.,
            header_hover_a: 0.,
            header_hover_va: 0.,
            header_item_t: [0.; HEADER_HOVER_SLOTS],
            header_item_v: [0.; HEADER_HOVER_SLOTS],
            header_hover_moving: false,
            add_button_hover: false,
            active_folder: None,
            breadcrumb_hover: false,
            drag_source: None,
            drag_start_pos: (0., 0.),
            drag_current_pos: (0., 0.),
            is_dragging: false,
            drag_target: None,
            ole_drag_target: None,
            notify_rx: None,
            notify_history_rx: None,
            notify_stop: None,
            notices: std::collections::VecDeque::new(),
            notice: None,
            notice_until: None,
            notice_t: 0.,
            notice_v: 0.,
            notice_hover: false,
            notif_history: Vec::new(),
            notif_scroll: 0,
            notif_scroll_pos: 0.,
            notif_scroll_vel: 0.,
            notif_unread: false,
            notif_enter_t: 0.,
            notif_enter_v: 0.,
            notif_shift_y: 0.,
            notif_shift_v: 0.,
            notif_shift_idx: 0,
            dismissing_notifs: Vec::new(),
            notif_bell_bounce: 0.,
            notif_bell_bounce_v: 0.,
            notif_badge_t: 0.,
            notif_badge_v: 0.,
            autostart: false,
            switch_t: [0.; 7],
            switch_v: [0.; 7],
            mini_t: 0.,
            mini_v: 0.,
            covered: false,
            cover_pending: false,
            cover_count: 0,
            cover_checked: std::time::Instant::now(),
            cover_switched: std::time::Instant::now(),
            cover_w: 0.,
            cover_worker: None,
            cover_in_flight: false,
            cover_gen: 0,
            fullscreen_mode: FullscreenMode::None,
            fullscreen_checked: None,
            topmost_blocked_by: null_mut(),
            settings: settings::Settings::default(),
            main_hwnd: null_mut(),
            settings_win: settings_win::SettingsWindow::new(),
            settings_win_moving: false,
            updater: updater::Updater::default(),
            web_drop_rx: None,
            web_drop_status: String::new(),
            shelf_alert: None,
            quick_icons: QuickIconCache::disabled(),
            bg_custom_exists: false,
            bg_custom_base: None,
            bg_custom_pixels: None,
            bg_custom_worker: None,
            bg_custom_gen: 0,
            backdrop: Default::default(),
            backdrop_busy: Default::default(),
            backdrop_ready: Default::default(),
            backdrop_worker: None,
            backdrop_has_frame: false,
            backdrop_params_dirty: false,
            backdrop_at: None,
            backdrop_active_until: None,
            bubble_r_t: 0.,
            bubble_r_v: 0.,
            bubble_r_kind: island::BubbleKind::None,
            bubble_r_hover: 0.,
            bubble_r_hover_v: 0.,
            bubble_l_t: 0.,
            bubble_l_v: 0.,
            bubble_l_kind: island::BubbleKind::None,
            bubble_l_hover: 0.,
            bubble_l_hover_v: 0.,
            bubble_hovered: 0,
            island_top_bridge_hold: false,
            island_t: 0.,
            island_v: 0.,
            island_center_override: island::IslandCenterOverride::Auto,
            pomo_center_t: 0.,
            pomo_center_v: 0.,
            island_hover_suppress_until: None,
        }
    }

    #[test]
    fn test_folder_grouping_and_ungrouping() {
        let f1 = create_shelf_item("test_a.txt");
        let f2 = create_shelf_item("test_b.png");
        let f3 = create_shelf_item("test_c.rs");

        let items = vec![f1, f2, f3];
        let mut state = create_test_state();
        state.shelf_items = items;

        // Merge file 1 into file 0 -> creates folder with 2 items
        state.merge_items(1, 0);
        assert_eq!(state.shelf_items.len(), 2);
        assert!(state.shelf_items[0].is_group());
        assert_eq!(state.shelf_items[0].name, "Folder");
        assert_eq!(state.shelf_items[0].size_str, "2 items");
        assert_eq!(state.shelf_items[0].children.len(), 2);
        assert_eq!(classify_file(&state.shelf_items[0]), FileKind::Folder);
        assert_eq!(state.total_items(), 3);

        // Merge 3rd file into existing folder -> folder now has 3 items
        state.merge_items(1, 0);
        assert_eq!(state.shelf_items.len(), 1);
        assert!(state.shelf_items[0].is_group());
        assert_eq!(state.shelf_items[0].children.len(), 3);
        assert_eq!(state.shelf_items[0].size_str, "3 items");

        // Enter folder view
        state.active_folder = Some(0);
        assert_eq!(state.current_items().len(), 3);

        // Remove 1 child from folder -> 2 items remain, stays in folder view
        state.remove_folder_child(0, 0);
        assert_eq!(state.shelf_items[0].children.len(), 2);
        assert_eq!(state.shelf_items[0].size_str, "2 items");
        assert_eq!(state.active_folder, Some(0));

        // Remove 1 more child -> 1 item remains -> ungroups cleanly!
        state.remove_folder_child(0, 0);
        assert_eq!(state.shelf_items.len(), 1);
        assert!(!state.shelf_items[0].is_group());
        assert_eq!(state.active_folder, None);
        assert_eq!(state.shelf_items[0].name, "test_c.rs");

        // Remove final item
        state.shelf_items.clear();
        assert_eq!(state.total_items(), 0);
    }

    #[test]
    fn test_appearance_settings_and_hit_testing() {
        let mut state = create_test_state();
        state.smoke = true;

        // Sidebar Appearance & Quit targets
        let main_ctx = settings_win::HitContext {
            section: settings_win::SettingsSection::Notch,
            has_custom_image: false,
            bg_style: state.settings.bg_style,
            update_action_enabled: true,
            update_downloading: false,
        };
        assert_eq!(
            settings_win::hit_test(
                main_ctx,
                80.,
                settings_win::NAV_Y0 + 2. * settings_win::NAV_STEP + 16.
            ),
            settings_win::HIT_NAV_BASE + 2
        );
        assert_eq!(
            settings_win::hit_test(main_ctx, 80., 390.),
            settings_win::HIT_QUIT
        );
        assert_eq!(
            settings_win::hit_test(main_ctx, -10., 10.),
            settings_win::HIT_NONE
        );

        // Appearance section hit tests & blur mapping
        let bg_ctx = settings_win::HitContext {
            section: settings_win::SettingsSection::Appearance,
            has_custom_image: false,
            bg_style: 4,
            update_action_enabled: true,
            update_downloading: false,
        };
        let layout = settings_win::appearance_layout(false, 4);
        assert_eq!(settings_win::blur_from_x(settings_win::BLUR_TRACK_X0, 4), 0);
        assert_eq!(
            settings_win::blur_from_x(settings_win::BLUR_TRACK_X1, 4),
            30
        );
        assert_eq!(
            settings_win::blur_from_x(
                (settings_win::BLUR_TRACK_X0 + settings_win::BLUR_TRACK_X1) * 0.5,
                4
            ),
            15
        );
        for glass_style in 0..=2 {
            assert_eq!(
                settings_win::blur_from_x(settings_win::BLUR_TRACK_X0, glass_style),
                1
            );
            assert_eq!(
                settings_win::blur_from_x(settings_win::BLUR_TRACK_X1, glass_style),
                30
            );
        }
        for i in 0..4 {
            let r = settings_win::opacity_pill_rect(layout.opacity_row_y, i);
            assert_eq!(
                settings_win::hit_test(bg_ctx, r.0 + r.2 * 0.5, r.1 + r.3 * 0.5),
                settings_win::HIT_BG_OPACITY_BASE + i as i32
            );
        }
    }

    #[test]
    fn test_frost_blurs_and_tints() {
        let (w, h) = (64, 32);
        // A white square in the middle of black.
        let src: Vec<u32> = (0..w * h)
            .map(|i| {
                if (24..40).contains(&(i % w)) && (8..24).contains(&(i / w)) {
                    0xffffff
                } else {
                    0
                }
            })
            .collect();
        let sharp = frost(&src, w, h, 0, (0, 0, 0), 0);
        let soft = frost(&src, w, h, 16, (0, 0, 0), 0);
        assert!(soft.iter().all(|p| p >> 24 == 255));
        // Blur spreads light into the black around the square and softens its inside.
        assert_eq!(sharp[16 * w + 20] & 255, 0);
        assert!(soft[16 * w + 20] & 255 > 20);
        assert!(soft[16 * w + 32] & 255 < 255);
        // Full tint covers the capture.
        assert!(frost(&src, w, h, 16, (10, 20, 30), 255)
            .iter()
            .all(|&p| p == 0xff0a141e));
    }

    #[test]
    fn test_custom_bg_preparation() {
        let temp_dir = std::env::temp_dir();
        let test_img_path = temp_dir.join("wisp_test_bg.png");
        let img = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 4) as u8, 128])
        });
        img.save(&test_img_path).expect("failed to save test image");

        // Test with medium blur (2) and center position (0)
        let prepared = prepare_custom_bg(test_img_path.to_str().unwrap(), 200, 100, 2, 0, 100);
        assert!(prepared.is_some());
        let (w, h, pixels) = prepared.unwrap();
        assert_eq!(w, 200);
        assert_eq!(h, 100);
        assert_eq!(pixels.len(), 200 * 100);

        for p in &pixels {
            let r = (p >> 16) & 255;
            let g = (p >> 8) & 255;
            let b = p & 255;
            assert!(r <= 120);
            assert!(g <= 120);
            assert!(b <= 150);
        }

        // Test with no blur (0) and top position (1)
        let prepared_top = prepare_custom_bg(test_img_path.to_str().unwrap(), 200, 100, 0, 1, 50);
        assert!(prepared_top.is_some());
        // Half opacity: opaque, colours dimmed to at most half.
        for p in &prepared_top.unwrap().2 {
            assert_eq!(p >> 24, 255);
            assert!((p >> 16) & 255 <= 127 && (p >> 8) & 255 <= 127 && p & 255 <= 127);
        }

        // Test with heavy blur (3) and bottom position (2)
        let prepared_bot = prepare_custom_bg(test_img_path.to_str().unwrap(), 200, 100, 30, 2, 100);
        assert!(prepared_bot.is_some());

        let _ = std::fs::remove_file(test_img_path);
    }

    #[test]
    fn test_notification_tab_geometry_and_layout() {
        assert_eq!(TAB_MUSIC, 0);
        assert_eq!(TAB_CAL, 1);
        assert_eq!(TAB_TODO, 2);
        assert_eq!(TAB_POMO, 3);
        assert_eq!(TAB_SHELF, 4);
        assert_eq!(TAB_QUICK, 5);
        assert_eq!(TAB_NOTIF, 6);
        assert_eq!(TAB_COUNT, 7);

        assert_eq!(page_w(TAB_NOTIF), NOTIF_W);

        let state = create_test_state();
        assert_eq!(state.page_h(TAB_NOTIF), NOTIF_H);

        let notif_tab = state.tab_x(TAB_NOTIF);
        let gear_btn = gear_rect(state.panel_w_now());
        assert_eq!(notif_tab.1, 34.);
        assert_eq!(gear_btn.1, 34.);
        // Tab width is 34, plus 4px gap = 38px spacing between Notification Center and Gear button
        assert_eq!(notif_tab.0 + 34. + 4., gear_btn.0);
    }

    #[test]
    fn notch_header_gear_is_action_not_tab() {
        assert_eq!(TAB_COUNT, 7);
        let mut state = create_test_state();
        state.active_tab = TAB_NOTIF;
        state.tab_from = TAB_NOTIF;
        state.tab_to = TAB_NOTIF;
        state.panel_w = NOTIF_W;
        let (gx, gw) = gear_rect(state.panel_w_now());
        assert_eq!(state.header_hit(gx + gw * 0.5, 20.), HEADER_SETTINGS);
        let (nx, nw) = state.tab_x(TAB_NOTIF);
        assert_eq!(nx + nw + 4., gx);
        assert_eq!(state.header_hit(nx + nw * 0.5, 20.), TAB_NOTIF as i32);
    }

    #[test]
    fn settings_popup_leaves_notch_decoupled() {
        let mut s = create_test_state();
        s.smoke = true;
        s.expanded = false;
        s.active_tab = TAB_MUSIC;
        s.updater.auto = true;
        s.settings_win.snap_auto_switch(false);

        unsafe {
            settings_win::SettingsWindow::toggle(&mut s);
        }
        assert!(s.settings_win.is_open());
        assert!(!s.expanded);
        assert_eq!(s.active_tab, TAB_MUSIC);

        // Advance should spring auto_switch_t toward 1.0 when open and return true
        s.settings_win.snap_auto_switch(false);
        assert!(s.advance(0.016));
        assert!(s.settings_win.auto_switch_t() > 0.0);

        // Reduced motion snaps immediately
        s.reduced_motion = true;
        s.advance(0.016);
        assert_eq!(s.settings_win.auto_switch_t(), 1.0);

        // Toggle closes again without disturbing notch state
        unsafe {
            settings_win::SettingsWindow::toggle(&mut s);
        }
        assert!(!s.settings_win.is_open());
        assert!(!s.expanded);
        assert_eq!(s.active_tab, TAB_MUSIC);
    }

    #[test]
    fn notch_wheel_clamps_at_notif_and_gear_click_leaves_notch_decoupled() {
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());

            let mut s = create_test_state();
            s.smoke = true;
            s.scale = 1.0;
            s.expanded = true;
            s.progress = 1.0;
            s.active_tab = TAB_NOTIF;
            s.tab_from = TAB_NOTIF;
            s.tab_to = TAB_NOTIF;
            s.tab_t = 1.0;
            s.panel_w = NOTIF_W;
            s.panel_h = s.page_h(TAB_NOTIF);
            assert!(s.usable());
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

            // Scrolling forward past TAB_NOTIF clamps at TAB_NOTIF (6)
            let wheel_down = ((-120i16 as u16) as usize) << 16;
            procedure(hwnd, 0x020A, wheel_down, 0);
            assert_eq!(s.active_tab, TAB_NOTIF);

            // Clicking Gear header action toggles Settings popup without changing notch tab/expanded
            let (gx, gw) = gear_rect(s.panel_w_now());
            let click_x = (gx + gw * 0.5).round() as i16;
            let click_y = 20i16;
            let lparam = ((click_y as u16 as isize) << 16) | (click_x as u16 as isize);

            procedure(hwnd, 0x0201, 0, lparam);
            procedure(hwnd, 0x0202, 0, lparam);
            assert!(s.settings_win.is_open());
            assert_eq!(s.active_tab, TAB_NOTIF);
            assert!(s.expanded);

            // Second Gear click hides Settings popup
            procedure(hwnd, 0x0201, 0, lparam);
            procedure(hwnd, 0x0202, 0, lparam);
            assert!(!s.settings_win.is_open());
            assert_eq!(s.active_tab, TAB_NOTIF);
            assert!(s.expanded);

            // Modal dialog guard prevents Gear click from toggling Settings popup
            s.modal_dialog_open = true;
            procedure(hwnd, 0x0201, 0, lparam);
            procedure(hwnd, 0x0202, 0, lparam);
            assert!(!s.settings_win.is_open());
            s.modal_dialog_open = false;

            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn test_notification_center_history_and_clear() {
        let mut state = create_test_state();
        assert!(!state.has_clear(TAB_NOTIF));

        state.notif_history.push(notify::Notice {
            aumid: "com.example.app".to_string(),
            app: "Example".to_string(),
            title: "Hello".to_string(),
            body: "World".to_string(),
            icon: None,
            picture: false,
            circle: false,
            arrival: 134383028845235997,
        });

        assert!(state.has_clear(TAB_NOTIF));
        assert_eq!(state.notif_history.len(), 1);

        // Hit card 0: inside card bounds -> 6000
        assert_eq!(state.notif_hit(200., NOTIF_Y0 + 20.), 6000);
        // Hit dismiss "x" of card 0: at (402., NOTIF_Y0 + 16.) -> 7000
        assert_eq!(state.notif_hit(402., NOTIF_Y0 + 16.), 7000);

        // Outside cards -> -1
        assert_eq!(state.notif_hit(10., NOTIF_Y0 + 20.), -1);
        assert_eq!(state.notif_hit(200., 10.), -1);

        // Clamping scroll
        state.notif_scroll = 10;
        state.clamp_notif_scroll();
        assert_eq!(state.notif_scroll, 0);

        // Clearing history
        state.notif_history.clear();
        assert!(!state.has_clear(TAB_NOTIF));
        assert_eq!(state.notif_hit(200., NOTIF_Y0 + 20.), -1);
    }

    #[test]
    fn test_notification_center_animations() {
        let mut state = create_test_state();
        state.active_tab = TAB_NOTIF;
        state.expanded = true;
        state.notif_enter_t = 0.;
        state.notif_enter_v = 0.;

        // 1. Advance should spring notif_enter_t towards 1.0
        let dt = 1.0 / 60.0;
        let animating = state.advance(dt);
        assert!(animating);
        assert!(state.notif_enter_t > 0.0);

        // 2. Smooth scrolling spring
        state.notif_scroll = 2;
        state.notif_scroll_pos = 0.;
        state.advance(dt);
        assert!(state.notif_scroll_pos > 0.0);

        // 3. Dismissing cards spring progress and retain condition
        let dummy_notice = notify::Notice {
            aumid: "test.app".to_string(),
            app: "Test".to_string(),
            title: "T".to_string(),
            body: "B".to_string(),
            icon: None,
            picture: false,
            circle: false,
            arrival: 0,
        };
        state.dismissing_notifs.push(DismissingNotice {
            notice: dummy_notice.clone(),
            y: NOTIF_Y0,
            progress: 0.0,
            velocity: 0.0,
        });
        state.advance(dt);
        assert!(state.dismissing_notifs[0].progress > 0.0);

        // Fast-forward dismissing progress past 0.98 -> should be pruned
        state.dismissing_notifs[0].progress = 0.99;
        state.advance(dt);
        assert!(state.dismissing_notifs.is_empty());

        // 4. Bell bounce and badge pop springs
        state.notif_bell_bounce = 1.0;
        state.notif_bell_bounce_v = 0.0;
        state.notif_unread = true;
        state.notif_history.push(dummy_notice);
        state.advance(dt);
        // Bell bounce moves toward 0.0, badge_t moves toward 1.0
        assert!(state.notif_bell_bounce < 1.0);
        assert!(state.notif_badge_t > 0.0);
    }

    #[test]
    fn browser_lyrics_gate_skips_excluded_sites_and_resumes_when_allowed() {
        let mut s = create_test_state();
        let (tx, rx) = std::sync::mpsc::channel();
        s.lyrics_tx = Some(tx);
        s.lyrics_on = true;
        s.settings.collapsed_lyrics = true;

        // 1. Excluded browser video (e.g. Facebook/IG/TikTok): no request sent, Unsupported set, lyrics_on kept.
        s.media = media::Media {
            title: "Funny Reel".into(),
            artist: "@creator".into(),
            app: "chrome".into(),
            playing: true,
            lyrics_allowed: false,
            ..Default::default()
        };
        s.request_lyrics();
        assert!(
            rx.try_recv().is_err(),
            "must not send lyrics request for excluded site"
        );
        assert!(matches!(s.lyrics, lyrics::Status::Unsupported));
        assert!(s.lyrics_key.is_empty());
        assert!(s.lyrics_on, "lyrics_on preference must be preserved");
        assert!(!s.collapsed_lyrics_active());
        assert!(!s.lyrics_retryable());

        // Even a forced retry must not send a request when disallowed.
        s.retry_lyrics();
        assert!(rx.try_recv().is_err());
        assert!(matches!(s.lyrics, lyrics::Status::Unsupported));

        // 2. Same browser track becomes allowed (e.g. user returns to YouTube tab) -> immediately fetches.
        s.media.lyrics_allowed = true;
        s.request_lyrics();
        let req = rx.try_recv().expect("expected lyrics request once allowed");
        assert_eq!(req.title, "Funny Reel");
        assert!(matches!(s.lyrics, lyrics::Status::Loading));

        // 3. Switch back to an excluded site, then go idle -> Unsupported resets to NotFound when idle.
        s.media = media::Media {
            title: "Another Reel".into(),
            artist: "@creator".into(),
            app: "msedge".into(),
            playing: true,
            lyrics_allowed: false,
            ..Default::default()
        };
        s.request_lyrics();
        assert!(rx.try_recv().is_err());
        assert!(matches!(s.lyrics, lyrics::Status::Unsupported));
        assert!(s.lyrics_on);

        s.media = media::Media {
            title: media::IDLE_TITLE.into(),
            artist: media::IDLE_ARTIST.into(),
            lyrics_allowed: false,
            ..Default::default()
        };
        s.request_lyrics();
        assert!(rx.try_recv().is_err());
        assert!(matches!(s.lyrics, lyrics::Status::NotFound));
        assert!(s.lyrics_key.is_empty());
        assert!(s.lyrics_on);
    }

    fn sample_synced_lyrics(count: usize) -> lyrics::Status {
        lyrics::Status::Synced(
            (0..count)
                .map(|i| lyrics::Line {
                    time: (i * 5) as f64,
                    text: format!("Line {}", i + 1),
                })
                .collect(),
        )
    }

    #[test]
    fn lyric_manual_scroll_clamps_supports_touchpad_deltas_and_isolates_collapsed_scroll() {
        let mut s = create_test_state();
        s.expanded = true;
        s.lyrics_on = true;
        s.lyrics_t = 1.;
        s.panel_h = NP_LYRICS_H;
        s.play_pos = 5.; // lyric_target() == 1.0
        s.lyrics = sample_synced_lyrics(5);
        s.lyric_scroll = 1.;
        s.lyric_view_scroll = 1.;

        let now = std::time::Instant::now();
        // Half-notch touchpad delta (-60) advances by 0.625 lines.
        assert!(s.scroll_lyrics_by(-60., now));
        assert!(s.lyric_manual_until.is_some());
        assert!((s.lyric_manual_target - 1.625).abs() < 1e-6);

        // Repeated scroll down clamps at last line index (4.0).
        for _ in 0..10 {
            assert!(s.scroll_lyrics_by(-120., now));
        }
        assert!((s.lyric_manual_target - 4.).abs() < 1e-6);

        // Advance one frame: view scroll moves toward 4.0 while collapsed lyric_scroll stays at 1.0.
        s.advance(0.016);
        assert!(s.lyric_view_scroll > 1.);
        assert!((s.lyric_scroll - 1.).abs() < 1e-6);
        assert!(s.lyric_follow_t > 0.);

        // Repeated scroll up clamps at 0.0.
        for _ in 0..10 {
            assert!(s.scroll_lyrics_by(120., now));
        }
        assert!((s.lyric_manual_target - 0.).abs() < 1e-6);
    }

    #[test]
    fn lyric_manual_scroll_ignores_single_line_and_non_synced() {
        let mut s = create_test_state();
        let now = std::time::Instant::now();
        for status in [
            lyrics::Status::Plain(Vec::new()),
            lyrics::Status::Plain(vec!["Only one".into()]),
            lyrics::Status::NotFound,
            sample_synced_lyrics(1),
        ] {
            s.lyrics = status;
            assert!(!s.scroll_lyrics_by(-120., now));
            assert!(s.lyric_manual_until.is_none());
        }
    }

    #[test]
    fn plain_lyrics_target_estimates_evenly_handles_zero_duration_and_stays_out_of_collapsed() {
        let mut s = create_test_state();
        s.expanded = true;
        s.lyrics_on = true;
        s.lyrics_t = 1.;
        s.settings.collapsed_lyrics = true;
        s.media.playing = true;
        s.media.duration = 200;
        s.lyrics = lyrics::Status::Plain((1..=5).map(|i| format!("Plain line {i}")).collect());

        s.play_pos = 0.;
        assert!((s.lyric_target() - 0.).abs() < 1e-6);
        s.play_pos = 100.;
        assert!((s.lyric_target() - 2.).abs() < 1e-6);
        s.play_pos = 250.;
        assert!((s.lyric_target() - 4.).abs() < 1e-6);

        // Zero duration must not divide by zero.
        s.media.duration = 0;
        assert_eq!(s.lyric_target(), 0.);

        // Plain lyrics never appear in the collapsed notch pill.
        assert!(!s.collapsed_lyrics_active());

        // Plain lyrics with >1 line support manual wheel scrolling + Follow, but clicking a line never seeks.
        let now = std::time::Instant::now();
        assert!(s.scroll_lyrics_by(-120., now));
        assert!(s.lyric_manual_until.is_some());
        s.play_pos = 42.;
        s.music_click(MEDIA_X + 10., 9002);
        assert_eq!(s.play_pos, 42.);
        assert!(s.lyric_manual_until.is_some());
    }

    #[test]
    fn lyric_manual_auto_follows_on_timeout_collapse_toggle_and_reduced_motion() {
        let mut s = create_test_state();
        s.expanded = true;
        s.lyrics_on = true;
        s.lyrics_t = 1.;
        s.panel_h = NP_LYRICS_H;
        s.play_pos = 5.; // lyric_target() == 1.0
        s.lyrics = sample_synced_lyrics(5);
        s.lyric_scroll = 1.;
        s.lyric_view_scroll = 1.;

        // Expired timeout clears manual mode.
        s.lyric_manual_target = 3.5;
        s.lyric_manual_until =
            Some(std::time::Instant::now() - std::time::Duration::from_millis(1));
        s.advance(0.016);
        assert!(s.lyric_manual_until.is_none());

        // Reduced motion snaps view scroll and follow button immediately.
        let now = std::time::Instant::now();
        s.reduced_motion = true;
        assert!(s.scroll_lyrics_by(-240., now));
        s.advance(0.016);
        assert!((s.lyric_view_scroll - s.lyric_manual_target).abs() < 1e-6);
        assert!((s.lyric_follow_t - 1.).abs() < 1e-6);
        assert_eq!(s.lyric_view_vel, 0.);
        assert_eq!(s.lyric_follow_tv, 0.);

        // Collapsing clears manual mode and snaps back to lyric_target().
        s.expanded = false;
        s.advance(0.016);
        assert!(s.lyric_manual_until.is_none());
        assert!((s.lyric_view_scroll - 1.).abs() < 1e-6);
        assert_eq!(s.lyric_follow_t, 0.);

        // Toggling lyrics off also clears manual mode.
        s.expanded = true;
        assert!(s.scroll_lyrics_by(-120., now));
        s.lyrics_on = false;
        s.advance(0.016);
        assert!(s.lyric_manual_until.is_none());
    }

    #[test]
    fn lyric_follow_button_hit_takes_priority_over_lyric_lines_and_resets_manual_mode() {
        let mut s = create_test_state();
        s.expanded = true;
        s.lyrics_on = true;
        s.lyrics_t = 1.;
        s.panel_h = NP_LYRICS_H;
        s.lyrics = sample_synced_lyrics(5);
        let (fx, fy, fw, fh) = s.lyric_follow_rect();
        s.lyric_hits.borrow_mut().push((fy - 4., fy + fh + 4., 0));
        s.lyric_follow_t = 1.;
        s.lyric_manual_until = Some(std::time::Instant::now() + LYRIC_MANUAL_TIMEOUT);

        // Follow pill wins over underlying lyric line.
        assert_eq!(s.music_hit(fx + fw * 0.5, fy + fh * 0.5), 9);
        s.music_click(fx + fw * 0.5, 9);
        assert!(s.lyric_manual_until.is_none());

        // Once Follow is hidden, the underlying lyric line is clickable again.
        s.lyric_follow_t = 0.;
        assert_eq!(s.music_hit(fx + fw * 0.5, fy + fh * 0.5), 9000);
    }

    #[test]
    fn lyric_line_click_clears_manual_mode() {
        let mut s = create_test_state();
        s.lyrics = sample_synced_lyrics(5);
        s.lyric_manual_until = Some(std::time::Instant::now() + LYRIC_MANUAL_TIMEOUT);
        s.music_click(MEDIA_X + 10., 9002);
        assert!(s.lyric_manual_until.is_none());
        assert!((s.play_pos - 10.).abs() < 1e-6);
    }

    #[test]
    fn lyric_wheel_scrolls_inside_viewport_and_switches_tab_in_header() {
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                NP_W as i32,
                NP_LYRICS_H as i32,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());

            let mut s = create_test_state();
            s.smoke = true;
            s.scale = 1.0;
            s.expanded = true;
            s.progress = 1.0;
            s.active_tab = TAB_MUSIC;
            s.tab_from = TAB_MUSIC;
            s.tab_to = TAB_MUSIC;
            s.tab_t = 1.0;
            s.lyrics_on = true;
            s.lyrics_t = 1.0;
            s.panel_w = NP_W;
            s.panel_h = NP_LYRICS_H;
            s.lyrics = sample_synced_lyrics(5);
            s.lyric_scroll = 0.;
            s.lyric_view_scroll = 0.;
            assert!(s.usable());
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

            let mut r = Rect::default();
            GetWindowRect(hwnd, &mut r);
            let wheel_down = ((-120i16 as u16) as usize) << 16;

            // Inside lyrics viewport -> scrolls lyrics, stays on TAB_MUSIC.
            let y_in_lyrics = ((r.top + (LYRIC_TOP as i32 + 20)) as u16 as isize) << 16;
            let x_mid = (r.left + 100) as u16 as isize;
            procedure(hwnd, 0x020A, wheel_down, y_in_lyrics | x_mid);
            assert_eq!(s.active_tab, TAB_MUSIC);
            assert!(s.lyric_manual_until.is_some());
            assert!(s.lyric_manual_target > 0.);

            // In header -> switches tab away from TAB_MUSIC.
            let y_in_header = ((r.top + 16) as u16 as isize) << 16;
            procedure(hwnd, 0x020A, wheel_down, y_in_header | x_mid);
            assert_eq!(s.active_tab, TAB_MUSIC + 1);

            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn quick_add_spring_animates_snaps_on_reduced_motion_and_resets_on_leave() {
        let (go0, gdy0, fo0, fdy0) = quick_add_mix(0.);
        assert!((go0 - 1.).abs() < 1e-6 && gdy0 == 0. && fo0 == 0. && (fdy0 - 12.).abs() < 1e-6);
        let (go1, gdy1, fo1, fdy1) = quick_add_mix(1.);
        assert!(go1 == 0. && (gdy1 - 10.).abs() < 1e-6 && (fo1 - 1.).abs() < 1e-6 && fdy1 == 0.);
        // Out-of-range spring overshoot clamps cleanly.
        assert_eq!(quick_add_mix(-0.05), quick_add_mix(0.));
        assert_eq!(quick_add_mix(1.05), quick_add_mix(1.));
        // Mid-crossover avoids double-exposure.
        let (gom, _, fom, _) = quick_add_mix(0.35);
        assert!(gom < 0.2 && fom < 0.1);

        let mut s = create_test_state();
        s.smoke = true;
        s.expanded = true;
        s.active_tab = TAB_QUICK;
        s.quick_add_mode = true;

        assert!(s.advance(0.016));
        assert!(s.quick_add_t > 0. && s.quick_add_t < 1.);

        // Reduced motion snaps immediately with zero velocity.
        s.reduced_motion = true;
        s.advance(0.016);
        assert_eq!(s.quick_add_t, 1.);
        assert_eq!(s.quick_add_tv, 0.);

        // Committing keeps typed inputs intact while fading out, then clears once hidden.
        s.reduced_motion = false;
        s.quick_name_input = "Calc".into();
        s.quick_cmd_input = "calc".into();
        s.commit_quick_item();
        assert!(!s.quick_add_mode);
        s.advance(0.016);
        assert!(s.quick_add_t > 0.32);
        assert_eq!(s.quick_name_input, "Calc");
        assert_eq!(s.quick_cmd_input, "calc");
        for _ in 0..80 {
            s.advance(0.016);
        }
        assert_eq!(s.quick_add_t, 0.);
        assert!(s.quick_name_input.is_empty());
        assert!(s.quick_cmd_input.is_empty());

        // Leaving Quick Access or collapsing clears quick_add_mode and snaps quick_add_t to 0.
        s.quick_add_mode = true;
        s.quick_add_t = 1.;
        s.active_tab = TAB_MUSIC;
        s.advance(0.016);
        assert!(!s.quick_add_mode);
        assert_eq!(s.quick_add_t, 0.);
        assert_eq!(s.quick_add_tv, 0.);

        s.active_tab = TAB_QUICK;
        s.quick_add_mode = true;
        s.quick_add_t = 1.;
        s.expanded = false;
        s.advance(0.016);
        assert!(!s.quick_add_mode);
        assert_eq!(s.quick_add_t, 0.);
        assert_eq!(s.quick_add_tv, 0.);
    }

    #[test]
    fn quick_browse_fills_long_path_auto_names_and_preserves_existing_name() {
        let mut s = create_test_state();
        s.active_tab = TAB_QUICK;
        assert_ne!(s.quick_hit(QUICK_BROWSE_X + 10., 210.), 6014);
        s.quick_add_mode = true;
        assert_eq!(s.quick_hit(QUICK_BROWSE_X + 10., 210.), 6014);

        let long_path = r"C:\Users\tester\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Discord Inc\VeryLongFolderName\Discord.lnk";
        assert!(long_path.len() > 100);
        s.apply_quick_browse_path(long_path);
        assert_eq!(s.quick_cmd_input, long_path);
        assert_eq!(s.input_editors[3].caret, long_path.len());
        assert_eq!(s.quick_name_input, "Discord");
        assert_eq!(s.input_editors[2].caret, "Discord".len());

        // Preserves existing custom name when picking another executable.
        s.quick_name_input = "My App".into();
        s.apply_quick_browse_path(r"C:\Program Files\Example\app.exe");
        assert_eq!(s.quick_cmd_input, r"C:\Program Files\Example\app.exe");
        assert_eq!(s.quick_name_input, "My App");

        // Whitespace-only or control-only paths are no-ops.
        s.apply_quick_browse_path("   ");
        assert_eq!(s.quick_cmd_input, r"C:\Program Files\Example\app.exe");
        assert_eq!(s.quick_name_input, "My App");

        // Whitespace-only name is treated as empty and replaced with the file stem.
        s.quick_name_input = "   ".into();
        s.apply_quick_browse_path(r"C:\Tools\Code.exe");
        assert_eq!(s.quick_cmd_input, r"C:\Tools\Code.exe");
        assert_eq!(s.quick_name_input, "Code");

        // Paths longer than QUICK_CMD_LIMIT cap cleanly at QUICK_CMD_LIMIT.
        let huge = format!(r"C:\{}\tool.exe", "a".repeat(600));
        s.apply_quick_browse_path(&huge);
        assert_eq!(s.quick_cmd_input.chars().count(), QUICK_CMD_LIMIT);
    }

    #[test]
    fn modal_dialog_open_preserves_quick_add_mode_on_killfocus() {
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                QUICK_W as i32,
                QUICK_H as i32,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());

            let mut s = create_test_state();
            s.smoke = false;
            s.expanded = true;
            s.active_tab = TAB_QUICK;
            s.quick_add_mode = true;
            s.modal_dialog_open = true;
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

            procedure(hwnd, 0x0008, 0, 0);
            assert!(s.quick_add_mode);
            assert!(s.expanded);

            procedure(hwnd, 0x2a3, 0, 0);
            assert!(s.quick_add_mode);
            assert!(s.expanded);

            // Smoke mode skips opening any real OS dialog on WM_QUICK_BROWSE.
            s.smoke = true;
            s.modal_dialog_open = false;
            procedure(hwnd, WM_QUICK_BROWSE, 0, 0);
            assert!(!s.modal_dialog_open);
            assert!(s.quick_add_mode);

            // Without modal_dialog_open, WM_KILLFOCUS closes quick_add_mode as usual.
            procedure(hwnd, 0x0008, 0, 0);
            assert!(!s.quick_add_mode);

            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn quick_drag_drop_target_clamps_edge_overshoot_for_scrollable_grid() {
        // Edge scroll zone classification (cursor + card edge, unbounded vertical overshoot)
        assert_eq!(
            quick_drag_scroll_zone(100., 20., 0., 44.),
            Some((-1, QUICK_DRAG_SCROLL_FAST))
        );
        let (top_dir, top_int) = quick_drag_scroll_zone(100., 100., 86., 130.).unwrap();
        assert_eq!(top_dir, -1);
        assert!(top_int > QUICK_DRAG_SCROLL_FAST && top_int <= QUICK_DRAG_SCROLL_SLOW);
        // Card top touching top edge triggers scroll up even if cursor is below QUICK_DRAG_SCROLL_TOP_Y
        assert!(quick_drag_scroll_zone(100., 120., 82., 126.).is_some_and(|(d, _)| d == -1));
        // Neutral middle zone
        assert_eq!(quick_drag_scroll_zone(100., 160., 138., 182.), None);
        // Card bottom touching bottom edge triggers scroll down even if cursor is above QUICK_DRAG_SCROLL_BOT_Y
        assert!(quick_drag_scroll_zone(100., 202., 196., 240.).is_some_and(|(d, _)| d == 1));
        let (bot_dir, bot_int) = quick_drag_scroll_zone(100., 225., 205., 249.).unwrap();
        assert_eq!(bot_dir, 1);
        assert!(bot_int > QUICK_DRAG_SCROLL_FAST && bot_int <= QUICK_DRAG_SCROLL_SLOW);
        // Pulling far below the notch keeps scrolling at fast speed instead of stalling
        assert_eq!(
            quick_drag_scroll_zone(100., 500., 480., 524.),
            Some((1, QUICK_DRAG_SCROLL_FAST))
        );
        // Dragging far left/right outside horizontal tolerance stops auto-scroll
        assert_eq!(
            quick_drag_scroll_zone(-QUICK_DRAG_OVERSHOOT_X - 10., 225., 205., 249.),
            None
        );
        assert_eq!(
            quick_drag_scroll_zone(QUICK_W + QUICK_DRAG_OVERSHOOT_X + 10., 225., 205., 249.),
            None
        );

        // Scrollable list (10 items -> max_scroll = 2) clamps vertical & slight horizontal overshoot
        assert_eq!(quick_drag_drop_target(80., 265., 2, 10), Some(6));
        assert_eq!(quick_drag_drop_target(80., 500., 2, 10), Some(6));
        assert_eq!(quick_drag_drop_target(300., 265., 4, 10), Some(9));
        assert_eq!(quick_drag_drop_target(80., 20., 2, 10), Some(2));
        assert_eq!(quick_drag_drop_target(4., 265., 2, 10), Some(6));
        assert_eq!(quick_drag_drop_target(QUICK_W - 4., 265., 2, 10), Some(7));
        assert_eq!(
            quick_drag_drop_target(-QUICK_DRAG_OVERSHOOT_X - 10., 265., 2, 10),
            None
        );
        assert_eq!(
            quick_drag_drop_target(QUICK_W + QUICK_DRAG_OVERSHOOT_X + 10., 265., 2, 10),
            None
        );

        // Odd item counts (7 and 9 items -> partial last row with empty bottom-right slot)
        assert_eq!(quick_drag_drop_target(80., 265., 2, 7), Some(6));
        assert_eq!(quick_drag_drop_target(300., 265., 2, 7), Some(5));
        assert_eq!(quick_drag_drop_target(80., 265., 4, 9), Some(8));
        assert_eq!(quick_drag_drop_target(300., 265., 4, 9), Some(7));

        // Non-scrollable list (6 items -> max_scroll = 0) never accepts out-of-grid overshoot
        assert_eq!(quick_drag_drop_target(80., 265., 0, 6), None);
        assert_eq!(quick_drag_drop_target(80., 20., 0, 6), None);

        // Edge fade: actively dragged cards stay opaque at clamped bounds, while settling
        // off-screen cards fade to 0 before reaching the search bar or panel bottom.
        let bottom_row_y = QUICK_Y0 + (QUICK_ROWS - 1) as f64 * QUICK_ROW_STEP;
        let bottom_clip_y = QUICK_H - QUICK_CARD_H;
        assert_eq!(
            quick_card_edge_fade(QUICK_Y0 - 8., bottom_row_y, bottom_clip_y, true),
            1.0
        );
        assert_eq!(
            quick_card_edge_fade(70., bottom_row_y, bottom_clip_y, false),
            0.0
        );
        assert_eq!(
            quick_card_edge_fade(bottom_clip_y + 4., bottom_row_y, bottom_clip_y, false),
            0.0
        );
        assert_eq!(
            quick_card_edge_fade(QUICK_Y0, bottom_row_y, bottom_clip_y, false),
            1.0
        );
    }

    #[test]
    fn quick_drag_autoscroll_steps_glues_card_and_updates_hover() {
        let mut s = create_test_state();
        s.active_tab = TAB_QUICK;
        s.tab_to = TAB_QUICK;
        s.panel_w = QUICK_W;
        s.panel_h = QUICK_H;
        s.expanded = true;
        while s.quick_items.len() < 10 {
            s.quick_items.push(tasks::QuickItem {
                name: format!("App {}", s.quick_items.len()),
                command: "notepad".into(),
            });
        }
        s.sync_quick_motion(true);

        let (x0, y0) = quick_card_pos(0);
        // Pre-threshold drag (active = false) never auto-scrolls.
        s.quick_drag = Some(QuickDrag {
            idx: 0,
            sx: x0 + 20.,
            sy: y0 + 20.,
            start_scroll_y: 0.,
            active: false,
        });
        s.quick_pointer = (x0 + 20., 225.);
        for _ in 0..20 {
            s.advance(0.05);
        }
        assert_eq!(s.quick_scroll, 0);
        assert_eq!(s.quick_drag_scroll_dir, 0);

        // Active drag in bottom zone dwells ~0.11s before stepping to row 1, then row 2.
        s.quick_drag = Some(QuickDrag {
            idx: 0,
            sx: x0 + 20.,
            sy: y0 + 20.,
            start_scroll_y: 0.,
            active: true,
        });
        s.quick_drag_hover = quick_drag_drop_target(x0 + 20., 225., 0, s.quick_items.len());
        assert_eq!(s.quick_drag_hover, Some(4));

        // First tick arms dwell; next 5 ticks (0.08s < 0.11s) must not scroll yet.
        for _ in 0..6 {
            s.advance(0.016);
        }
        assert_eq!(s.quick_scroll, 0);
        assert_eq!(s.quick_drag_scroll_dir, 1);

        // Passing 0.11s steps quick_scroll 0 -> 1 and updates hover to slot 6 (bottom-left of row 1..3).
        for _ in 0..3 {
            s.advance(0.016);
        }
        assert_eq!(s.quick_scroll, 1);
        assert_eq!(s.quick_drag_hover, Some(6));

        // Pulling far below the notch (y = 420) keeps scrolling cleanly to row 2 (max_scroll).
        s.quick_pointer = (x0 + 20., 420.);
        for _ in 0..10 {
            s.advance(0.016);
        }
        assert_eq!(s.quick_scroll, 2);
        assert_eq!(s.quick_drag_hover, Some(8));
        assert_eq!(s.quick_drag_scroll_dir, 0);

        // Dragged card's screen Y stays glued to pointer (clamped inside viewport) despite scroll=2.
        s.reduced_motion = true;
        s.advance(0.016);
        assert_eq!(s.quick_scroll_pos, 2.);
        let clamped_screen_y = s.quick_motion[0].y - s.quick_scroll_pos * QUICK_ROW_STEP;
        assert!((clamped_screen_y - (QUICK_H - QUICK_CARD_H - 2.)).abs() < 0.01);

        // Moving pointer to middle neutral zone tracks cursor 1:1 on screen despite scroll=2.
        s.quick_pointer = (x0 + 20., 160.);
        s.advance(0.016);
        assert_eq!(s.quick_drag_scroll_dir, 0);
        let mid_screen_y = s.quick_motion[0].y - s.quick_scroll_pos * QUICK_ROW_STEP;
        assert!((mid_screen_y - (y0 + (160. - (y0 + 20.)))).abs() < 0.01);

        // Dragging into top fast zone auto-scrolls back up from 2 -> 1 -> 0.
        s.reduced_motion = false;
        s.quick_pointer = (x0 + 20., 40.);
        for _ in 0..18 {
            s.advance(0.016);
        }
        assert_eq!(s.quick_scroll, 0);
        assert_eq!(s.quick_drag_scroll_dir, 0);
        assert_eq!(s.quick_drag_hover, Some(0));
    }

    #[test]
    fn quick_drag_wheel_scrolls_and_cancel_messages_reset_autoscroll() {
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                QUICK_W as i32,
                QUICK_H as i32,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());

            let mut s = create_test_state();
            s.smoke = true;
            s.scale = 1.0;
            s.expanded = true;
            s.progress = 1.0;
            s.active_tab = TAB_QUICK;
            s.tab_from = TAB_QUICK;
            s.tab_to = TAB_QUICK;
            s.tab_t = 1.0;
            s.panel_w = QUICK_W;
            s.panel_h = QUICK_H;
            s.quick_items = (0..10)
                .map(|i| tasks::QuickItem {
                    name: format!("App {i}"),
                    command: "notepad".into(),
                })
                .collect();
            s.sync_quick_motion(true);
            assert!(s.usable());
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

            let pack =
                |x: i16, y: i16| -> isize { ((y as u16 as isize) << 16) | (x as u16 as isize) };
            let mut r = Rect::default();
            GetWindowRect(hwnd, &mut r);
            let wheel_down = ((-120i16 as u16) as usize) << 16;
            let screen_l =
                (((r.top + 160) as u16 as isize) << 16) | ((r.left + 100) as u16 as isize);

            let (x0, y0) = quick_card_pos(0);
            // Pre-threshold press: vertical wheel is consumed without scrolling or switching tabs.
            procedure(hwnd, 0x201, 0, pack((x0 + 20.) as i16, (y0 + 20.) as i16));
            assert!(s.quick_drag.is_some_and(|d| !d.active && d.idx == 0));
            procedure(hwnd, 0x020A, wheel_down, screen_l);
            assert_eq!(s.quick_scroll, 0);
            assert_eq!(s.active_tab, TAB_QUICK);

            // Active drag + vertical wheel steps quick_scroll, updates hover, resets dwell, keeps tab.
            procedure(hwnd, 0x200, 0, pack((x0 + 20.) as i16, 225));
            assert!(s.quick_drag.is_some_and(|d| d.active));
            assert_eq!(s.quick_drag_hover, Some(4));
            s.quick_drag_scroll_dir = 1;
            s.quick_drag_scroll_t = 0.05;
            procedure(hwnd, 0x020A, wheel_down, screen_l);
            assert_eq!(s.quick_scroll, 1);
            assert_eq!(s.quick_drag_hover, Some(6));
            assert_eq!(s.quick_drag_scroll_dir, 0);
            assert_eq!(s.quick_drag_scroll_t, 0.);
            assert_eq!(s.active_tab, TAB_QUICK);

            // Horizontal wheel during drag is consumed without scrolling or switching tabs.
            procedure(hwnd, 0x020E, wheel_down, screen_l);
            assert_eq!(s.quick_scroll, 1);
            assert_eq!(s.active_tab, TAB_QUICK);

            // Escape cancels active drag, settles dragged item, and resets auto-scroll state.
            s.quick_drag_scroll_dir = 1;
            s.quick_drag_scroll_t = 0.1;
            procedure(hwnd, 0x100, 27, 0);
            assert!(s.quick_drag.is_none());
            assert_eq!(s.quick_settling, Some(0));
            assert!(s.quick_drag_hover.is_none());
            assert_eq!(s.quick_drag_scroll_dir, 0);
            assert_eq!(s.quick_drag_scroll_t, 0.);

            // Dragging while scrolled records start_scroll_y and reorders into scrolled overshoot slot.
            s.quick_scroll = 1;
            s.quick_scroll_pos = 1.;
            let moved_name = s.quick_items[2].name.clone();
            procedure(hwnd, 0x201, 0, pack((x0 + 20.) as i16, (y0 + 20.) as i16));
            let started = s.quick_drag.unwrap();
            assert_eq!(started.idx, 2);
            assert!((started.start_scroll_y - QUICK_ROW_STEP).abs() < 1e-6);
            procedure(hwnd, 0x200, 0, pack(300, 265));
            assert_eq!(s.quick_drag_hover, Some(7));
            procedure(hwnd, 0x202, 0, pack(300, 265));
            assert!(s.quick_drag.is_none());
            assert_eq!(s.quick_items[7].name, moved_name);
            assert_eq!(s.quick_settling, Some(7));

            // WM_CAPTURECHANGED cancels active drag and resets auto-scroll state.
            procedure(hwnd, 0x201, 0, pack((x0 + 20.) as i16, (y0 + 20.) as i16));
            procedure(hwnd, 0x200, 0, pack((x0 + 20.) as i16, 225));
            s.quick_drag_scroll_dir = -1;
            s.quick_drag_scroll_t = 0.1;
            procedure(hwnd, 0x215, 0, 0);
            assert!(s.quick_drag.is_none());
            assert_eq!(s.quick_settling, Some(2));
            assert!(s.quick_drag_hover.is_none());
            assert_eq!(s.quick_drag_scroll_dir, 0);
            assert_eq!(s.quick_drag_scroll_t, 0.);

            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn hover_box_snaps_on_fresh_entry_glides_and_fades_cleanly() {
        let mut hb = HoverBox::default();
        // Fresh entry snaps position/size and starts fading in.
        assert!(hb.advance(Some((1, 40., 80., 20., 20.)), None, false, 0.016));
        assert_eq!((hb.x, hb.y, hb.w, hb.h), (40., 80., 20., 20.));
        assert_eq!(hb.last, 1);
        assert!(hb.a > 0. && hb.a < 1.);
        for _ in 0..40 {
            hb.advance(Some((1, 40., 80., 20., 20.)), None, false, 0.016);
        }
        assert!((hb.a - 1.).abs() < 0.01);

        // Moving to a second target glides x/y/w/h smoothly.
        hb.advance(Some((2, 100., 120., 40., 24.)), None, false, 0.016);
        hb.advance(Some((2, 100., 120., 40., 24.)), None, false, 0.016);
        assert!(hb.x > 40. && hb.x < 100.);
        assert!(hb.y > 80. && hb.y < 120.);
        assert!(hb.w > 20. && hb.w < 40.);
        assert_eq!(hb.last, 2);

        // Leaving fades alpha to 0 while honoring anchor, then clears last.
        for _ in 0..45 {
            hb.advance(None, Some((100., 120., 40., 24.)), false, 0.016);
        }
        assert_eq!(hb.a, 0.);
        assert_eq!(hb.last, -1);

        // Reduced motion snaps immediately.
        hb.advance(Some((3, 12., 18., 30., 22.)), None, true, 0.016);
        assert_eq!((hb.x, hb.y, hb.w, hb.h, hb.a), (12., 18., 30., 22., 1.));
        assert!(hb.reset());
        assert_eq!((hb.a, hb.last), (0., -1));
    }

    #[test]
    fn pomo_music_and_calendar_month_animations_transition_cleanly() {
        // Calendar month mix is directional and non-overlapping at midpoint.
        let (out_o_start, out_dx_next, in_o_start, in_dx_next) = cal_month_mix(0.1, 1.);
        let (_, out_dx_prev, _, in_dx_prev) = cal_month_mix(0.1, -1.);
        assert!(out_o_start > 0.5 && in_o_start == 0.);
        assert!(out_dx_next < 0. && in_dx_next > 0.);
        assert!(out_dx_prev > 0. && in_dx_prev < 0.);
        let (out_o_end, _, in_o_end, in_dx_end) = cal_month_mix(1., 1.);
        assert_eq!((out_o_end, in_o_end, in_dx_end), (0., 1., 0.));

        let mut s = create_test_state();
        s.expanded = true;
        s.progress = 1.;

        // Pomodoro: segmented pill glide, phase color blend, stepper fade on Start, Start->Pause color.
        s.active_tab = TAB_POMO;
        s.pomo.select(tasks::Phase::Short);
        s.hover = 4010;
        s.advance(0.016);
        s.advance(0.016);
        assert!(s.pomo_anim.seg_pos > 0. && s.pomo_anim.seg_pos < 1.);
        assert!(s.pomo_anim.color_t > 0. && s.pomo_anim.color_t < 1.);
        assert!(s.pomo_anim.reset_hover > 0.);
        assert!(s.ui_animating);

        s.pomo.toggle(std::time::Instant::now());
        for _ in 0..45 {
            s.advance(0.016);
        }
        assert!((s.pomo_anim.seg_pos - 1.).abs() < 0.01);
        assert!((s.pomo_anim.color_t - 1.).abs() < 0.01);
        assert!(s.pomo_anim.step_t < 0.01);
        assert!((s.pomo_anim.run_t - 1.).abs() < 0.01);

        // Now Playing: transport hover/press, lyrics disc morph, volume/scrubber/Follow springs.
        s.active_tab = TAB_MUSIC;
        s.lyrics_on = true;
        s.hover = 0;
        s.pressed = 0;
        s.advance(0.016);
        s.advance(0.016);
        assert!(s.music_anim.btn_hover[0] > 0.);
        assert!(s.music_anim.btn_press[0] > 0.);
        assert!(s.music_anim.lyrics_btn_t > 0. && s.music_anim.lyrics_btn_t < 1.);
        s.hover = 7;
        s.advance(0.016);
        assert!(s.music_anim.vol_th_t > 0.);
        s.hover = 8;
        s.advance(0.016);
        assert!(s.music_anim.seek_th_t > 0.);
        s.hover = 9;
        s.advance(0.016);
        assert!(s.music_anim.follow_hover > 0.);

        // Calendar: next/prev month directional slide, gliding day hover, and agenda scroll spring.
        s.active_tab = TAB_CAL;
        s.hover = 5105;
        s.advance(0.016);
        assert!(s.cal_anim.day_hover.a > 0.);
        let prev_day_x = s.cal_anim.day_hover.x;
        s.hover = 5106;
        s.advance(0.016);
        assert!(s.cal_anim.day_hover.x > prev_day_x);

        s.calendar.next_month();
        s.advance(0.016);
        assert_eq!(s.cal_anim.month_dir, 1.);
        assert_eq!(s.cal_anim.from_month, (2026, 11));
        assert!(s.cal_anim.month_t > 0. && s.cal_anim.month_t < 1.);
        assert_eq!(s.cal_anim.day_hover.a, 0.);

        s.calendar.prev_month();
        s.advance(0.016);
        assert_eq!(s.cal_anim.month_dir, -1.);
        assert_eq!(s.cal_anim.from_month, (2026, 12));

        // Reduced motion snaps everything in one tick.
        s.reduced_motion = true;
        s.advance(0.016);
        assert_eq!(s.cal_anim.month_t, 1.);
        assert_eq!(s.music_anim.lyrics_btn_t, 1.);
    }

    #[test]
    fn todo_shelf_quick_and_notif_animations_transition_cleanly() {
        let mut s = create_test_state();
        s.expanded = true;
        s.progress = 1.;

        // To-do: focus ring, checkbox toggle spring, length resync on add/delete, spring scroll.
        s.active_tab = TAB_TODO;
        for i in 0..6 {
            s.todos.push(tasks::Todo {
                text: format!("Task {i}"),
                done: false,
            });
        }
        s.todo_editing = true;
        s.todo_scroll = 2;
        s.hover = 2002;
        s.advance(0.016);
        assert_eq!(s.todo_anim.checks.len(), 6);
        assert!(s.todo_anim.focus_t > 0.);
        assert!(s.todo_anim.scroll_pos > 0. && s.todo_anim.scroll_pos < 2.);
        assert!(s.todo_anim.row_hover.a > 0.);

        s.todos[0].done = true;
        s.advance(0.016);
        assert!(s.todo_anim.checks[0].0 > 0. && s.todo_anim.checks[0].0 < 1.);
        s.todos.pop();
        s.advance(0.016);
        assert_eq!(s.todo_anim.checks.len(), 5);

        // WM_MOUSELEAVE while editing clears hover without collapsing the notch.
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                100,
                40,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);
            procedure(hwnd, 0x2a3, 0, 0);
            assert!(s.expanded);
            assert_eq!(s.hover, -1);
            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }

        // File Shelf: drop zone hover when empty, then horizontal scroll & folder transition.
        s.active_tab = TAB_SHELF;
        s.add_button_hover = true;
        s.advance(0.016);
        assert!(s.shelf_anim.drop_hover > 0.);
        for i in 0..6 {
            s.shelf_items
                .push(create_shelf_item(&format!("C:\\temp\\file_{i}.txt")));
        }
        s.shelf_scroll = 100.;
        s.shelf_hover = 1;
        s.advance(0.016);
        assert!(s.shelf_anim.scroll_pos > 0. && s.shelf_anim.scroll_pos < 100.);
        assert!(s.shelf_anim.card_hover.a > 0.);
        s.merge_items(1, 0);
        s.active_folder = Some(0);
        s.advance(0.016);
        assert!(s.shelf_anim.folder_t > 0. && s.shelf_anim.folder_t < 1.);

        // Quick Access: focus ring, form field focus glide, and card hover reset on drag.
        s.active_tab = TAB_QUICK;
        s.quick_editing = true;
        s.quick_add_mode = true;
        s.quick_add_field = 1;
        s.advance(0.016);
        assert!(s.quick_anim.focus_t > 0.);
        assert!(s.quick_anim.form_field_t > 0. && s.quick_anim.form_field_t < 1.);
        s.quick_add_mode = false;
        s.hover = 8000;
        s.advance(0.016);
        assert!(s.quick_anim.card_hover.a > 0.);

        // Notification Center: gliding card hover, isolated press_idx & del_idx, and clean reset.
        s.active_tab = TAB_NOTIF;
        for title in ["Hi", "Second"] {
            s.notif_history.push(notify::Notice {
                aumid: "App.Test".into(),
                app: "Test".into(),
                title: title.into(),
                body: "Body".into(),
                icon: None,
                picture: false,
                circle: false,
                arrival: 1,
            });
        }
        s.hover = 7000;
        s.advance(0.016);
        assert!(s.notif_anim.card_hover.a > 0.);
        assert!(s.notif_anim.del_hover_t > 0.);
        assert_eq!(s.notif_anim.del_idx, 0);

        // Press on card 0 and drag onto card 1: press_idx stays isolated to 0 and releases cleanly.
        s.pressed = 6000;
        s.hover = 6000;
        s.advance(0.016);
        assert_eq!(s.notif_anim.press_idx, 0);
        assert!(s.notif_anim.press_t > 0.);
        s.hover = 6001;
        s.advance(0.016);
        assert_eq!(s.notif_anim.press_idx, 0);
        assert!(s.notif_anim.reset_interaction());
        assert_eq!(s.notif_anim.press_idx, -1);
        assert_eq!(s.notif_anim.del_idx, -1);
        assert_eq!(s.notif_anim.card_hover.a, 0.);
    }

    #[test]
    fn blend_mask_alpha_into_fades_over_non_black_without_darkening() {
        // Non-black custom theme backdrop (BGR in memory: R=0x40, G=0x70, B=0xa0).
        let bg = 0xff40_70a0u32;
        let mut pixels = vec![bg; 4 * 4];
        let mask = [255u8; 4];
        let rect = Rect {
            left: 1,
            top: 1,
            right: 3,
            bottom: 3,
        };
        let clip = Rect {
            left: 0,
            top: 0,
            right: 4,
            bottom: 4,
        };
        unsafe {
            blend_mask_alpha_into(pixels.as_mut_ptr(), 4, 4, &mask, 2, rect, clip, WHITE, 0.25);
        }
        let px = pixels[1 * 4 + 1];
        assert_eq!(px >> 24, 0xff);
        let (r, g, b) = ((px >> 16) & 0xff, (px >> 8) & 0xff, px & 0xff);
        // True alpha blending white at 25% over a colored background must brighten every channel,
        // never darken it toward black (as scaling RGB by 0.25 would).
        assert!(r > 0x40 && r < 0xff);
        assert!(g > 0x70 && g < 0xff);
        assert!(b > 0xa0 && b < 0xff);
        // Pixels outside rect remain untouched.
        assert_eq!(pixels[0], bg);
    }

    #[test]
    fn header_hover_pill_glides_morphs_width_and_reacts_per_item() {
        for tab in 0..TAB_COUNT {
            assert_eq!(header_hover_slot(tab as i32), Some(tab));
        }
        assert_eq!(header_hover_slot(10), Some(HEADER_HOVER_CLEAR));
        assert_eq!(header_hover_slot(HEADER_SETTINGS), Some(HEADER_HOVER_GEAR));
        assert_eq!(header_hover_slot(-1), None);
        assert_eq!(header_hover_slot(12), None);

        let mut s = create_test_state();
        s.expanded = true;
        s.progress = 1.0;
        s.active_tab = TAB_MUSIC;
        s.tab_from = TAB_MUSIC;
        s.tab_to = TAB_MUSIC;
        s.tab_t = 1.0;
        s.panel_w = NP_W;
        s.shelf_items.push(create_shelf_item("C:\\temp\\a.txt"));

        // Fresh entry snaps x/w immediately to target and fades alpha + per-item hover in.
        let (cal_x, cal_w) = s.tab_x(TAB_CAL);
        s.tab_hover = TAB_CAL as i32;
        s.advance(0.016);
        assert!((s.header_hover_x - cal_x).abs() < 1e-6);
        assert!((s.header_hover_w - cal_w).abs() < 1e-6);
        assert!(s.header_hover_a > 0. && s.header_hover_a < 1.);
        assert!(s.header_item_t[TAB_CAL] > 0.);
        assert!(s.header_hover_moving);

        for _ in 0..40 {
            s.advance(0.016);
        }
        assert!((s.header_hover_a - 1.).abs() < 0.01);
        assert!((s.header_item_t[TAB_CAL] - 1.).abs() < 0.01);
        assert!(!s.header_hover_moving);

        // Sweeping to Shelf (wider due to item count badge) glides x and morphs width smoothly.
        let (shelf_x, shelf_w) = s.tab_x(TAB_SHELF);
        assert!(shelf_w > cal_w);
        s.tab_hover = TAB_SHELF as i32;
        s.advance(0.016);
        s.advance(0.016);
        assert!(s.header_hover_x > cal_x && s.header_hover_x < shelf_x);
        assert!(s.header_hover_w > cal_w && s.header_hover_w < shelf_w);
        assert!(s.header_item_t[TAB_CAL] < 1.);
        assert!(s.header_item_t[TAB_SHELF] > 0.);
        for _ in 0..45 {
            s.advance(0.016);
        }
        assert!((s.header_hover_x - shelf_x).abs() < 0.05);
        assert!((s.header_hover_w - shelf_w).abs() < 0.05);
        assert!(s.header_item_t[TAB_CAL] < 0.01);
        assert!((s.header_item_t[TAB_SHELF] - 1.).abs() < 0.01);

        // Gliding to Gear and Clear (and handling Clear disappearing while hovered).
        s.tab_hover = HEADER_SETTINGS;
        for _ in 0..45 {
            s.advance(0.016);
        }
        let (gx, gw) = gear_rect(s.panel_w_now());
        assert!((s.header_hover_x - gx).abs() < 0.05);
        assert!((s.header_hover_w - gw).abs() < 0.05);
        assert!((s.header_item_t[HEADER_HOVER_GEAR] - 1.).abs() < 0.01);

        s.active_tab = TAB_SHELF;
        s.tab_from = TAB_SHELF;
        s.tab_to = TAB_SHELF;
        s.panel_w = EXP_W;
        s.tab_hover = 10;
        for _ in 0..45 {
            s.advance(0.016);
        }
        let (cx, cw) = clear_rect(EXP_W, TAB_SHELF);
        assert!((s.header_hover_x - cx).abs() < 0.05);
        assert!((s.header_hover_w - cw).abs() < 0.05);
        assert!((s.header_item_t[HEADER_HOVER_CLEAR] - 1.).abs() < 0.01);

        // Removing the last shelf item hides Clear; hover pill fades out cleanly in place.
        s.shelf_items.clear();
        for _ in 0..45 {
            s.advance(0.016);
        }
        assert!(s.header_hover_a < 0.01);
        assert!(s.header_item_t[HEADER_HOVER_CLEAR] < 0.01);
        assert_eq!(s.header_hover_last, -1);

        // Leaving header fades out cleanly; collapsing notch immediately resets hover state.
        s.tab_hover = TAB_QUICK as i32;
        for _ in 0..10 {
            s.advance(0.016);
        }
        assert!(s.header_hover_a > 0.2);
        s.expanded = false;
        s.progress = 0.;
        s.advance(0.016);
        assert_eq!(s.header_hover_a, 0.);
        assert_eq!(s.header_hover_last, -1);
        assert!(s.header_item_t.iter().all(|&t| t == 0.));
        assert!(!s.header_hover_moving);

        // Reduced motion snaps all hover springs in a single tick.
        s.expanded = true;
        s.progress = 1.;
        s.reduced_motion = true;
        s.tab_hover = TAB_NOTIF as i32;
        s.advance(0.016);
        let (nx, nw) = s.tab_x(TAB_NOTIF);
        assert_eq!(s.header_hover_x, nx);
        assert_eq!(s.header_hover_w, nw);
        assert_eq!(s.header_hover_a, 1.);
        assert_eq!(s.header_item_t[TAB_NOTIF], 1.);
        assert_eq!(s.header_hover_va, 0.);

        // Right-aligned hover pill rides with panel_w_now() shrink instead of lagging outside right edge.
        s.reduced_motion = false;
        s.active_tab = TAB_SHELF;
        s.tab_from = TAB_SHELF;
        s.tab_to = TAB_SHELF;
        s.panel_w = EXP_W;
        s.tab_hover = HEADER_SETTINGS;
        for _ in 0..45 {
            s.advance(0.016);
        }
        assert!((s.header_hover_x - gear_rect(s.panel_w_now()).0).abs() < 0.05);
        s.active_tab = TAB_NOTIF;
        s.tab_hover = -1;
        for _ in 0..5 {
            s.advance(0.016);
            let cur_gear_x = gear_rect(s.panel_w_now()).0;
            assert!((s.header_hover_x - cur_gear_x).abs() < 0.5);
        }

        // WM_MOUSELEAVE while editing clears tab_hover without collapsing the notch.
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                100,
                40,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());
            s.expanded = true;
            s.todo_editing = true;
            s.tab_hover = TAB_CAL as i32;
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);
            procedure(hwnd, 0x2a3, 0, 0);
            assert!(s.expanded);
            assert_eq!(s.tab_hover, -1);
            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn fullscreen_mode_classifies_exclusive_borderless_maximized_and_secondary_monitors() {
        const WS_CAPTION: u32 = 0x00C0_0000;
        const WS_EX_TOPMOST: u32 = 0x0000_0008;
        let full = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let base = |rect: Rect, style: u32, ex_style: u32, quns: u32| ForegroundInfo {
            quns,
            is_own: false,
            is_desktop_or_shell: false,
            visible_and_unminimized: true,
            rect,
            screen_w: 1920,
            screen_h: 1080,
            style,
            ex_style,
        };

        // Normal desktop window.
        assert_eq!(
            classify_fullscreen_mode(&base(
                Rect {
                    left: 100,
                    top: 100,
                    right: 1100,
                    bottom: 800,
                },
                WS_CAPTION,
                0,
                5,
            )),
            FullscreenMode::None
        );
        // Normal maximized window with taskbar visible.
        assert_eq!(
            classify_fullscreen_mode(&base(
                Rect {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1040,
                },
                WS_CAPTION,
                0,
                5,
            )),
            FullscreenMode::None
        );
        // Maximized app covering full monitor with auto-hide taskbar still has WS_CAPTION.
        assert_eq!(
            classify_fullscreen_mode(&base(full, WS_CAPTION, 0, 5)),
            FullscreenMode::None
        );
        // Exclusive Direct3D fullscreen (16:9 native).
        assert_eq!(
            classify_fullscreen_mode(&base(full, 0, 0, 3)),
            FullscreenMode::Exclusive
        );
        // Exclusive Direct3D fullscreen at 4:3 stretched resolution (e.g. Valorant 1280x960).
        assert_eq!(
            classify_fullscreen_mode(&base(
                Rect {
                    left: 0,
                    top: 0,
                    right: 1280,
                    bottom: 960,
                },
                0,
                0,
                3,
            )),
            FullscreenMode::Exclusive
        );
        // DXGI / FSO borderless topmost fullscreen (QUNS_BUSY = 2, !WS_CAPTION, WS_EX_TOPMOST).
        assert_eq!(
            classify_fullscreen_mode(&base(full, 0, WS_EX_TOPMOST, 2)),
            FullscreenMode::Exclusive
        );
        // Windowed Fullscreen game (borderless, non-topmost).
        assert_eq!(
            classify_fullscreen_mode(&base(full, 0, 0, 5)),
            FullscreenMode::Borderless
        );
        assert_eq!(
            classify_fullscreen_mode(&base(full, 0, 0, 2)),
            FullscreenMode::Borderless
        );
        // Presentation mode covering primary display.
        assert_eq!(
            classify_fullscreen_mode(&base(full, WS_CAPTION, 0, 4)),
            FullscreenMode::Borderless
        );
        // Fullscreen game on secondary monitor (right or left of primary) stays None.
        assert_eq!(
            classify_fullscreen_mode(&base(
                Rect {
                    left: 1920,
                    top: 0,
                    right: 3840,
                    bottom: 1080,
                },
                0,
                WS_EX_TOPMOST,
                3,
            )),
            FullscreenMode::None
        );
        assert_eq!(
            classify_fullscreen_mode(&base(
                Rect {
                    left: -1920,
                    top: 0,
                    right: 0,
                    bottom: 1080,
                },
                0,
                0,
                3,
            )),
            FullscreenMode::None
        );
        // Desktop / shell classes, own window, minimized/cloaked, and degenerate rects stay None.
        assert!(is_desktop_or_shell_class("Progman"));
        assert!(is_desktop_or_shell_class("WorkerW"));
        assert!(is_desktop_or_shell_class("Shell_TrayWnd"));
        assert!(is_desktop_or_shell_class("Shell_SecondaryTrayWnd"));
        assert!(!is_desktop_or_shell_class("UnrealWindow"));

        let mut shell = base(full, 0, WS_EX_TOPMOST, 3);
        shell.is_desktop_or_shell = true;
        assert_eq!(classify_fullscreen_mode(&shell), FullscreenMode::None);

        let mut own = base(full, 0, WS_EX_TOPMOST, 3);
        own.is_own = true;
        assert_eq!(classify_fullscreen_mode(&own), FullscreenMode::None);

        let mut hidden = base(full, 0, WS_EX_TOPMOST, 3);
        hidden.visible_and_unminimized = false;
        assert_eq!(classify_fullscreen_mode(&hidden), FullscreenMode::None);

        assert_eq!(
            classify_fullscreen_mode(&base(Rect::default(), 0, 0, 3)),
            FullscreenMode::None
        );
    }

    #[test]
    fn mouse_activate_never_steals_focus_and_fullscreen_mode_transitions_cleanly() {
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0x0800_0000 | 0x80,
                class.as_ptr(),
                class.as_ptr(),
                0x8000_0000,
                0,
                0,
                COL_W as i32,
                COL_H as i32,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());
            ShowWindow(hwnd, 4);

            let mut s = create_test_state();
            s.smoke = false;
            s.settings.open_on_hover = true;
            s.settings.notifications = true;
            s.expanded = true;
            s.progress = 1.0;
            s.covered = true;
            s.notice_hover = true;
            s.quick_add_mode = true;
            s.todo_editing = true;
            s.hover = 3;
            SetWindowLongPtrW(hwnd, -21, &mut s as *mut State as isize);

            // WM_MOUSEACTIVATE (0x0021) must always return MA_NOACTIVATE (3).
            assert_eq!(procedure(hwnd, 0x0021, 0, 0), 3);

            // update_fullscreen skips polling while modal_dialog_open, menu_active, or smoke is active.
            let now = std::time::Instant::now();
            s.modal_dialog_open = true;
            s.update_fullscreen(hwnd, now);
            assert!(s.fullscreen_checked.is_none());
            s.modal_dialog_open = false;
            s.menu_active = true;
            s.update_fullscreen(hwnd, now);
            assert!(s.fullscreen_checked.is_none());
            s.menu_active = false;
            s.smoke = true;
            s.update_fullscreen(hwnd, now);
            assert!(s.fullscreen_checked.is_none());
            s.smoke = false;

            // None -> Borderless: collapses UI, clears covered/notice_hover, enables WS_EX_TRANSPARENT, stays visible.
            s.apply_fullscreen_mode(hwnd, FullscreenMode::Borderless);
            assert_eq!(s.fullscreen_mode, FullscreenMode::Borderless);
            assert!(!s.expanded);
            assert!(!s.covered);
            assert!(!s.notice_hover);
            assert!(!s.quick_add_mode);
            assert!(!s.todo_editing);
            assert_eq!(s.hover, -1);
            assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & 0x20, 0);
            assert_ne!(IsWindowVisible(hwnd), 0);

            // Hover, header click-up, and OLE drag-enter must not expand while in Borderless HUD mode.
            procedure(hwnd, 0x200, 0, (10 << 16) | 10);
            assert!(!s.expanded);
            procedure(hwnd, 0x202, 0, (10 << 16) | 10);
            assert!(!s.expanded);
            procedure(hwnd, 0x8004, 0, 0);
            assert!(!s.expanded);

            // Borderless -> Exclusive: hides window, snaps progress/mini/notice, skips WM_PAINT body.
            let sample_notice = notify::Notice {
                aumid: "App.Test".into(),
                app: "TestApp".into(),
                title: "Ping".into(),
                body: "Hello".into(),
                icon: None,
                picture: false,
                circle: false,
                arrival: 1,
            };
            s.notice = Some(sample_notice.clone());
            s.notices.push_back(sample_notice.clone());
            s.mini_t = 0.5;
            s.progress = 0.8;
            s.apply_fullscreen_mode(hwnd, FullscreenMode::Exclusive);
            assert_eq!(s.fullscreen_mode, FullscreenMode::Exclusive);
            assert_eq!(s.progress, 0.);
            assert_eq!(s.mini_t, 0.);
            assert!(s.notice.is_none());
            assert!(s.notices.is_empty());
            assert_eq!(IsWindowVisible(hwnd), 0);
            // WM_PAINT must validate without invoking paint() (renderer is None in test state).
            assert_eq!(procedure(hwnd, 0x0f, 0, 0), 0);

            // Incoming notifications during Exclusive still log to Notification Center history, no popup.
            let (tx, rx) = std::sync::mpsc::channel();
            s.notify_rx = Some(rx);
            tx.send(sample_notice).unwrap();
            s.update_notices(hwnd, std::time::Instant::now());
            assert_eq!(s.notif_history.len(), 1);
            assert!(s.notif_unread);
            assert!(s.notice.is_none());
            assert!(s.notices.is_empty());

            // Exclusive -> Borderless: restores visibility with WS_EX_TRANSPARENT and WS_EX_TOPMOST active.
            s.apply_fullscreen_mode(hwnd, FullscreenMode::Borderless);
            assert_ne!(IsWindowVisible(hwnd), 0);
            assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TRANSPARENT, 0);
            assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TOPMOST, 0);

            // Borderless -> None: strips WS_EX_TRANSPARENT immediately, stays visible and topmost.
            s.apply_fullscreen_mode(hwnd, FullscreenMode::None);
            assert_eq!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TRANSPARENT, 0);
            assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
            assert_ne!(IsWindowVisible(hwnd), 0);

            // None -> Exclusive -> None: hides and restores cleanly without click-through stuck.
            s.apply_fullscreen_mode(hwnd, FullscreenMode::Exclusive);
            assert_eq!(IsWindowVisible(hwnd), 0);
            s.apply_fullscreen_mode(hwnd, FullscreenMode::None);
            assert_ne!(IsWindowVisible(hwnd), 0);
            assert_eq!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TRANSPARENT, 0);
            assert_ne!(GetWindowLongPtrW(hwnd, -20) as u32 & WS_EX_TOPMOST, 0);

            SetWindowLongPtrW(hwnd, -21, 0);
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn ambient_visual_active_gates_paused_hidden_and_inactive_tabs() {
        // Playing music on the active Music page animates the waveform/scrubber.
        assert!(ambient_visual_active(
            true, TAB_MUSIC, true, false, 0., 0., false
        ));
        // Paused music never triggers ambient repaints, even on the Music page.
        assert!(!ambient_visual_active(
            true, TAB_MUSIC, false, false, 1., 0., false
        ));
        // Expanded non-Music tabs do not show the waveform, so they drop to PACE_IDLE once settled.
        for tab in [TAB_CAL, TAB_TODO, TAB_POMO, TAB_SHELF, TAB_QUICK, TAB_NOTIF] {
            assert!(!ambient_visual_active(
                true, tab, true, false, 1., 0., false
            ));
        }
        // Collapsed playing notch only needs ambient repaints while the waveform is visible.
        assert!(ambient_visual_active(
            false, TAB_MUSIC, true, false, 1., 0., false
        ));
        assert!(!ambient_visual_active(
            false, TAB_MUSIC, true, false, 0., 0., false
        ));
        assert!(!ambient_visual_active(
            false, TAB_MUSIC, true, false, 1., 1., false
        ));
        // Island Music side bubble keeps waveform at PACE_AMBIENT even while Pomodoro fills center pill.
        assert!(ambient_visual_active(
            false, TAB_POMO, true, false, 1., 1., true
        ));
        // Reduced motion disables continuous ambient repaints in all states.
        assert!(!ambient_visual_active(
            true, TAB_MUSIC, true, true, 1., 0., false
        ));
        assert!(!ambient_visual_active(
            false, TAB_MUSIC, true, true, 1., 0., true
        ));
    }

    #[test]
    fn areas_bounding_box_computes_tight_union_and_skips_empty() {
        let empty = [
            Rect {
                left: 10,
                top: 0,
                right: 10,
                bottom: 20,
            },
            Rect {
                left: 5,
                top: 10,
                right: 2,
                bottom: 5,
            },
        ];
        assert!(areas_bounding_box(&empty).is_none());

        let rects = [
            Rect {
                left: 100,
                top: 0,
                right: 114,
                bottom: 36,
            },
            Rect {
                left: 200,
                top: 4,
                right: 214,
                bottom: 40,
            },
            Rect {
                left: 50,
                top: 10,
                right: 50,
                bottom: 20,
            },
        ];
        let bbox = areas_bounding_box(&rects).unwrap();
        assert_eq!(
            (bbox.left, bbox.top, bbox.right, bbox.bottom),
            (100, 0, 214, 40)
        );
    }

    #[test]
    fn is_flat_subrect_judges_subrect_independently_and_exact_threshold() {
        // 20x10 pooled buffer: left 10x10 subrect is noisy, right 10x10 subrect is flat.
        let mut buf = vec![0x0020_2020u32; 20 * 10];
        for y in 0..10 {
            for x in 0..10 {
                buf[y * 20 + x] = if (x + y) % 2 == 0 {
                    0x00f0_0000
                } else {
                    0x0000_f000
                };
            }
        }
        assert!(!is_flat_subrect(&buf, 20, 0, 0, 10, 10));
        assert!(is_flat_subrect(&buf, 20, 10, 0, 10, 10));

        // Exact 97% threshold on 100 pixels (10x10): 3 outliers pass, 4 outliers fail.
        let mut exact = vec![0x0020_2020u32; 100];
        for p in exact.iter_mut().take(3) {
            *p = 0x00ff_ffff;
        }
        assert!(is_flat_subrect(&exact, 10, 0, 0, 10, 10));
        exact[3] = 0x00ff_ffff;
        assert!(!is_flat_subrect(&exact, 10, 0, 0, 10, 10));
    }

    #[test]
    fn dim_custom_bg_scales_channels_and_preserves_full_opacity() {
        let base = vec![0xff64_c832u32, 0xffff_ff00u32];
        assert_eq!(dim_custom_bg(&base, 100), base);
        assert_eq!(dim_custom_bg(&base, 150), base);

        let half = dim_custom_bg(&base, 50);
        assert_eq!(half.len(), 2);
        // Opacity 50 -> a = 127; alpha stays 0xff and RGB halves smoothly.
        assert_eq!(half[0] >> 24, 0xff);
        assert_eq!((half[0] >> 16) & 255, 0x64 * 127 / 255);
        assert_eq!((half[0] >> 8) & 255, 0xc8 * 127 / 255);
        assert_eq!(half[0] & 255, 0x32 * 127 / 255);
        // Below 50 clamps to 50.
        assert_eq!(dim_custom_bg(&base, 10), half);
    }

    #[test]
    fn custom_bg_cache_unload_and_redim_respects_disk_flag() {
        let mut s = create_test_state();
        let base = vec![0xff80_4020u32; 4];
        s.settings.bg_style = 4;
        s.settings.bg_opacity = 70;
        s.bg_custom_exists = true;
        s.bg_custom_base = Some((2, 2, base.clone()));
        s.redim_custom_bg();
        assert!(s.has_custom_image());
        assert_eq!(
            s.bg_custom_pixels.as_ref().map(|(_, _, v)| v.clone()),
            Some(dim_custom_bg(&base, 70))
        );

        // Switching away from Image frees cached RAM while remembering the disk file exists.
        s.unload_custom_bg_cache();
        assert!(s.bg_custom_base.is_none());
        assert!(s.bg_custom_pixels.is_none());
        assert!(s.has_custom_image());

        // Test-injected buffers without a backing file are preserved by unload_custom_bg_cache.
        s.bg_custom_exists = false;
        s.bg_custom_pixels = Some((2, 2, base));
        s.unload_custom_bg_cache();
        assert!(s.bg_custom_pixels.is_some());
    }

    #[test]
    fn quick_icon_cache_disabled_never_blocks_or_allocates_worker() {
        let cache = QuickIconCache::disabled();
        assert!(matches!(
            cache.get_or_request("notepad.exe", 30),
            QuickIconLookup::Ready(None)
        ));
        assert!(!cache.poll_ready());
    }

    #[test]
    fn crop_ink_box_tightly_bounds_nonzero_pixels_and_handles_blank() {
        let blank = vec![0u32; 16 * 8];
        let empty = crop_ink_box(&blank, 16, 10, 8, 5);
        assert_eq!(
            (empty.ink_x, empty.ink_y, empty.ink_w, empty.ink_h),
            (0, 0, 0, 0)
        );
        assert!(empty.bytes.is_empty());

        let mut buf = vec![0u32; 16 * 8];
        // Stride 16, logical region 10x8; ink only at (3,2) and (5,4).
        buf[2 * 16 + 3] = 0x0080_4020;
        buf[4 * 16 + 5] = 0x0010_ff30;
        // Outside logical width (col 12) must be ignored.
        buf[0 * 16 + 12] = 0x00ff_ffff;
        let cropped = crop_ink_box(&buf, 16, 10, 8, 7);
        assert_eq!(
            (cropped.ink_x, cropped.ink_y, cropped.ink_w, cropped.ink_h),
            (3, 2, 3, 3)
        );
        assert_eq!(cropped.bytes.len(), 9);
        assert_eq!(cropped.bytes[0], 0x80);
        assert_eq!(cropped.bytes[8], 0xff);
        assert_eq!(cropped.bytes[4], 0);
        assert_eq!(cropped.used, 7);
    }

    #[test]
    fn text_cache_borrowed_lookup_and_lru_eviction() {
        let mut cache = TextCache::default();
        let text: Vec<u16> = "Hello".encode_utf16().collect();
        let key = TextKey {
            font: 1,
            flags: 0x8824,
            w: 100,
            h: 20,
            text: text.clone().into_boxed_slice(),
        };
        cache.total_bytes += 12;
        cache.masks.insert(
            key,
            TextMask {
                ink_x: 0,
                ink_y: 0,
                ink_w: 4,
                ink_h: 3,
                bytes: vec![255; 12],
                used: 10,
            },
        );
        let q = TextKeyRef {
            font: 1,
            flags: 0x8824,
            w: 100,
            h: 20,
            text: &text,
        };
        assert!(cache.masks.contains_key(&q as &dyn TextKeyLike));
        cache.masks.get_mut(&q as &dyn TextKeyLike).unwrap().used = 500;

        // Add an older entry and force stale eviction at tick 600.
        let old_text: Vec<u16> = "Old".encode_utf16().collect();
        cache.masks.insert(
            TextKey {
                font: 1,
                flags: 0x8824,
                w: 50,
                h: 20,
                text: old_text.into_boxed_slice(),
            },
            TextMask {
                ink_x: 0,
                ink_y: 0,
                ink_w: 2,
                ink_h: 2,
                bytes: vec![128; 4],
                used: 100,
            },
        );
        cache.total_bytes += 4;
        cache.evict_if_needed(TEXT_CACHE_MAX_BYTES, 600);
        // After stale pass (600-100 >= 300 drops "Old"), huge incoming still clears to stay in budget.
        assert!(cache.total_bytes <= TEXT_CACHE_MAX_BYTES);

        // Fresh vs stale retention when within budget after stale drop:
        let mut cache2 = TextCache::default();
        for i in 0..=TEXT_CACHE_MAX_ENTRIES {
            let t: Vec<u16> = format!("k{i}").encode_utf16().collect();
            cache2.masks.insert(
                TextKey {
                    font: 1,
                    flags: 0,
                    w: 10,
                    h: 10,
                    text: t.into_boxed_slice(),
                },
                TextMask {
                    ink_x: 0,
                    ink_y: 0,
                    ink_w: 2,
                    ink_h: 2,
                    bytes: vec![1; 4],
                    used: i as u32,
                },
            );
            cache2.total_bytes += 4;
        }
        cache2.evict_if_needed(4, (TEXT_CACHE_MAX_ENTRIES + 10) as u32);
        // Newer entries survived LRU halving while oldest entries were evicted.
        assert!(cache2.masks.len() < TEXT_CACHE_MAX_ENTRIES);
        let newest: Vec<u16> = format!("k{TEXT_CACHE_MAX_ENTRIES}")
            .encode_utf16()
            .collect();
        let newest_q = TextKeyRef {
            font: 1,
            flags: 0,
            w: 10,
            h: 10,
            text: &newest,
        };
        assert!(cache2.masks.contains_key(&newest_q as &dyn TextKeyLike));
    }

    #[test]
    fn frost_partial_tint_commutes_and_stays_opaque() {
        let (w, h) = (32, 32);
        let src = vec![0x00ff_ffffu32; w * h];
        let sharp_half = frost(&src, w, h, 0, (0, 0, 0), 128);
        assert!(sharp_half.iter().all(|&p| (p >> 24) == 0xff));
        let r_sharp = (sharp_half[0] >> 16) & 255;
        assert!((126..=128).contains(&r_sharp));

        let soft_half = frost(&src, w, h, 12, (20, 40, 60), 128);
        assert!(soft_half.iter().all(|&p| (p >> 24) == 0xff));
        let p = soft_half[16 * w + 16];
        let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
        // Roughly 0.5 * 255 + 0.5 * (20, 40, 60) -> ~(137, 147, 157)
        assert!((134..=141).contains(&r));
        assert!((144..=151).contains(&g));
        assert!((154..=161).contains(&b));
    }

    #[test]
    fn prune_stale_updates_and_orphaned_web_images_respects_age_and_refs() {
        let root = std::env::temp_dir().join(format!("wisp-cleanup-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let updates_dir = root.join("updates");
        let stage = updates_dir.join("v0.2.3-123-1000");
        let web_dir = root.join("web-images");
        std::fs::create_dir_all(&stage).unwrap();
        std::fs::create_dir_all(&web_dir).unwrap();
        std::fs::write(stage.join("wisp-update.json"), "{}").unwrap();
        let kept = web_dir.join("Kept-Image.png");
        let orphan = web_dir.join("orphan-image.png");
        std::fs::write(&kept, b"png").unwrap();
        std::fs::write(&orphan, b"png").unwrap();

        let shelf = vec![create_shelf_item(kept.to_str().unwrap())];
        let refs = collect_shelf_filenames(&shelf);
        assert!(refs.contains("kept-image.png"));

        // Recent files/dirs must NOT be deleted when max_age is 2 hours ahead of creation.
        let now = std::time::SystemTime::now();
        assert_eq!(
            prune_stale_updates_dir(&updates_dir, now, std::time::Duration::from_secs(7200)),
            0
        );
        assert_eq!(
            prune_orphaned_web_images(&web_dir, &refs, now, std::time::Duration::from_secs(7200)),
            0
        );
        assert!(stage.exists());
        assert!(orphan.exists());

        // Once older than max_age, stale staging dir and unreferenced image are pruned while kept stays.
        let future = now + std::time::Duration::from_secs(3600);
        let age = std::time::Duration::from_secs(1800);
        assert_eq!(prune_stale_updates_dir(&updates_dir, future, age), 1);
        assert_eq!(prune_orphaned_web_images(&web_dir, &refs, future, age), 1);
        assert!(!stage.exists());
        assert!(!orphan.exists());
        assert!(kept.exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn shelf_dirty_flag_tracks_mutations() {
        let mut s = create_test_state();
        assert!(!s.shelf_dirty);
        s.shelf_items.push(create_shelf_item("a.txt"));
        s.shelf_items.push(create_shelf_item("b.txt"));
        s.merge_items(1, 0);
        assert!(s.shelf_dirty);
        s.shelf_dirty = false;
        s.remove_folder_child(0, 0);
        assert!(s.shelf_dirty);
    }

    #[test]
    fn notch_layout_and_watchdog_keep_topmost_above_normal_windows() {
        // Pure Z-order policy: normal desktop re-asserts HWND_TOPMOST without activating;
        // Borderless/Exclusive and active modal dialogs/tray menus keep SWP_NOZORDER.
        assert_eq!(
            layout_zorder(FullscreenMode::None, false),
            (HWND_TOPMOST as Hwnd, SWP_NOACTIVATE)
        );
        assert_eq!(
            layout_zorder(FullscreenMode::None, true),
            (null_mut(), SWP_NOACTIVATE | SWP_NOZORDER)
        );
        assert_eq!(
            layout_zorder(FullscreenMode::Borderless, false),
            (null_mut(), SWP_NOACTIVATE | SWP_NOZORDER)
        );
        assert_eq!(
            layout_zorder(FullscreenMode::Exclusive, false),
            (null_mut(), SWP_NOACTIVATE | SWP_NOZORDER)
        );

        assert!(is_topmost_ignored_class("Shell_TrayWnd"));
        assert!(is_topmost_ignored_class("Windows.UI.Core.CoreWindow"));
        assert!(is_topmost_ignored_class("XamlExplorerHostIslandWindow"));
        assert!(!is_topmost_ignored_class("Chrome_WidgetWin_1"));
        assert!(!is_topmost_ignored_class("STATIC"));

        unsafe {
            let class = wide("STATIC");
            let normal_hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0x8000_0000,
                0,
                0,
                320,
                200,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            let notch_hwnd = CreateWindowExW(
                0x0800_0000 | 0x80 | WS_EX_TOPMOST,
                class.as_ptr(),
                class.as_ptr(),
                0x8000_0000,
                0,
                0,
                COL_W as i32,
                COL_H as i32,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!normal_hwnd.is_null() && !notch_hwnd.is_null());
            ShowWindow(normal_hwnd, 4);
            ShowWindow(notch_hwnd, 4);
            ensure_topmost(notch_hwnd);

            let mut s = create_test_state();
            s.smoke = false;

            assert_ne!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
            assert!(topmost_blocker(notch_hwnd, null_mut()).is_null());

            // Demote the notch behind a normal non-topmost window.
            let demote = || {
                SetWindowPos(
                    notch_hwnd,
                    HWND_NOTOPMOST as Hwnd,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                SetWindowPos(
                    normal_hwnd,
                    null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            };

            demote();
            assert_eq!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
            assert!(!topmost_blocker(notch_hwnd, null_mut()).is_null());
            assert_ne!(topmost_blocker(notch_hwnd, normal_hwnd), normal_hwnd);

            // Normal desktop layout() re-asserts HWND_TOPMOST immediately without activating.
            s.fullscreen_mode = FullscreenMode::None;
            s.layout(notch_hwnd);
            assert_ne!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
            assert!(topmost_blocker(notch_hwnd, null_mut()).is_null());

            // Borderless mode layout() keeps SWP_NOZORDER so game swapchains are never poked.
            demote();
            s.fullscreen_mode = FullscreenMode::Borderless;
            s.layout(notch_hwnd);
            assert_eq!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);

            // Active modal dialog or tray menu keeps SWP_NOZORDER so the notch won't cover them.
            s.fullscreen_mode = FullscreenMode::None;
            s.modal_dialog_open = true;
            s.layout(notch_hwnd);
            assert_eq!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
            s.modal_dialog_open = false;
            s.menu_active = true;
            s.layout(notch_hwnd);
            assert_eq!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
            s.menu_active = false;

            // Idle watchdog self-heals a demoted notch even without any resize/layout call.
            s.maintain_topmost(notch_hwnd);
            assert_ne!(GetWindowLongPtrW(notch_hwnd, -20) as u32 & WS_EX_TOPMOST, 0);
            assert!(topmost_blocker(notch_hwnd, null_mut()).is_null());
            assert!(s.topmost_blocked_by.is_null());

            DestroyWindow(notch_hwnd);
            DestroyWindow(normal_hwnd);
        }
    }

    #[test]
    fn backdrop_capture_policy_and_translucent_pixel_math() {
        // Frost/Aura/Slate below 100% opacity always keep blur enabled (minimum 1 px, even if 0 is passed).
        assert!(needs_backdrop_capture(false, 0, 80, 16));
        assert!(needs_backdrop_capture(false, 1, 70, 1));
        assert!(needs_backdrop_capture(false, 2, 90, 30));
        assert!(needs_backdrop_capture(false, 0, 80, 0));
        assert!(needs_backdrop_capture(false, 1, 80, 0));
        assert!(needs_backdrop_capture(false, 2, 80, 0));
        assert!(!needs_backdrop_capture(false, 0, 100, 16));
        assert!(!needs_backdrop_capture(false, 3, 80, 16));
        assert!(!needs_backdrop_capture(false, 4, 80, 16));
        assert!(!needs_backdrop_capture(true, 0, 80, 16));
        assert!(needs_backdrop_capture(false, 5, 80, 0));
        assert!(!needs_backdrop_capture(false, 5, 100, 16));
        assert!(!needs_backdrop_capture(true, 5, 80, 16));
        assert_eq!(translucent_bg_pixel(style_rgb(5, 0), 80, 0.0), 0xff00_0000);
        // Idle collapsed stays black; notification toast reveals Liquid Glass only.
        assert_eq!(
            bg_theme_reveal(settings::BG_STYLE_LIQUID_GLASS, 0.0, 0.0),
            0.0
        );
        assert_eq!(
            bg_theme_reveal(settings::BG_STYLE_LIQUID_GLASS, 0.0, 1.0),
            1.0
        );
        assert_eq!(
            bg_theme_reveal(settings::BG_STYLE_LIQUID_GLASS, 0.4, 0.8),
            0.8
        );
        assert_eq!(bg_theme_reveal(0, 0.0, 1.0), 0.0);
        assert_eq!(bg_theme_reveal(3, 0.6, 1.0), 0.6);
        assert_ne!(
            translucent_bg_pixel(style_rgb(5, 0), 80, 1.0) & 0x00ff_ffff,
            0
        );

        // Closed notch (progress = 0) stays opaque pure black; expanded notch is premultiplied.
        assert_eq!(translucent_bg_pixel((14, 15, 18), 80, 0.0), 0xff00_0000);
        let full = translucent_bg_pixel((26, 27, 30), 80, 1.0);
        let (fa, fr, fg, fb) = (
            (full >> 24) & 255,
            (full >> 16) & 255,
            (full >> 8) & 255,
            full & 255,
        );
        assert_eq!(fa, 204);
        assert!(fr <= fa && fg <= fa && fb <= fa);
        assert_eq!((fr, fg, fb), (21, 22, 24));
        let mid = translucent_bg_pixel((26, 27, 30), 70, 0.5);
        let ma = (mid >> 24) & 255;
        assert!(ma > 178 && ma < 255);

        // Adaptive backdrop pacing:
        // - Initial capture runs immediately, retrying at BACKDROP_IDLE_MS if no frame arrived yet.
        // - Resize springs pause captures so expand/collapse animations never contend with DWM.
        // - Active moving background captures at ~30 FPS (BACKDROP_ACTIVE_MS), non-resize UI motion
        //   probes at ~15 FPS (BACKDROP_MOTION_MS), and static idle probes at 4 Hz (BACKDROP_IDLE_MS).
        // - Parameter tweaks reuse the cached shot during resize or between intervals.
        assert_eq!(
            backdrop_capture_action(false, false, true, true, false, None),
            Some(true)
        );
        assert_eq!(
            backdrop_capture_action(false, false, true, true, false, Some(50)),
            None
        );
        assert_eq!(
            backdrop_capture_action(false, true, true, true, false, Some(50)),
            Some(true)
        );
        assert_eq!(
            backdrop_capture_action(true, false, true, true, true, Some(600)),
            None
        );
        assert_eq!(
            backdrop_capture_action(true, true, true, true, true, Some(600)),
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
            backdrop_capture_action(
                true,
                false,
                false,
                true,
                false,
                Some(BACKDROP_MOTION_MS - 1)
            ),
            None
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
        assert_eq!(
            backdrop_capture_action(true, true, false, false, false, Some(100)),
            Some(false)
        );
        assert_eq!(
            backdrop_capture_action(true, true, false, false, false, Some(BACKDROP_IDLE_MS)),
            Some(true)
        );

        // frost_into matches frost() bit-for-bit and reuses buffer capacity across calls.
        let (fw, fh) = (32, 16);
        let src: Vec<u32> = (0..fw * fh)
            .map(|i| 0xff00_0000 | (((i * 7) as u32 & 255) << 16) | ((i as u32 & 255) << 8))
            .collect();
        let expected = frost(&src, fw, fh, 12, (14, 15, 18), 180);
        let (mut out, mut small, mut line, mut x_lut) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        frost_into(
            &src,
            fw,
            fh,
            12,
            (14, 15, 18),
            180,
            &mut out,
            &mut small,
            &mut line,
            &mut x_lut,
        );
        assert_eq!(out, expected);
        let ptr_before = out.as_ptr();
        let cap_before = out.capacity();
        frost_into(
            &src,
            fw,
            fh,
            12,
            (14, 15, 18),
            180,
            &mut out,
            &mut small,
            &mut line,
            &mut x_lut,
        );
        assert_eq!(out, expected);
        assert_eq!(out.as_ptr(), ptr_before);
        assert_eq!(out.capacity(), cap_before);

        // Failed screen capture clears stale backdrop samples so paint() falls back cleanly.
        let mut stale_shot = vec![0xff20_3040u32; 16];
        let mut stale_dims = (4, 4);
        let mut stale_y0 = 10;
        let mut stale_key = Some((4, 4, 16, (19, 20, 24), 178, true, 70));
        let published = std::sync::Mutex::new(Some(BackdropFrame {
            w: 4,
            h: 4,
            glass: vec![0xff11_1215; 16],
            rim_raw: Some(vec![0xff22_2429; 16]),
        }));
        assert!(clear_stale_backdrop(
            &mut stale_shot,
            &mut stale_dims,
            &mut stale_y0,
            &mut stale_key,
            &published,
        ));
        assert!(stale_shot.is_empty());
        assert_eq!(stale_dims, (0, 0));
        assert_eq!(stale_y0, i32::MIN);
        assert!(stale_key.is_none());
        assert!(published.lock().unwrap().is_none());
        // Calling again when already empty returns false (no redundant wake/repaint).
        assert!(!clear_stale_backdrop(
            &mut stale_shot,
            &mut stale_dims,
            &mut stale_y0,
            &mut stale_key,
            &published,
        ));
    }

    #[test]
    fn island_top_y_and_backdrop_origin_invalidation() {
        let mut s = create_test_state();
        s.expanded = false;
        s.progress = 0.0;
        s.settings.notch_style = 0;
        s.island_t = 0.0;
        assert_eq!(s.top_y_now(), 0.0);

        // Switching Notch -> Island drives a smooth, subtly bouncy spring (overshoots > 1.0, then settles).
        s.settings.notch_style = 1;
        let mut max_island_t = 0.0_f64;
        for _ in 0..120 {
            s.advance(0.016);
            max_island_t = max_island_t.max(s.island_t);
        }
        assert!(
            max_island_t > 1.02 && max_island_t < 1.15,
            "expected gentle overshoot in Notch->Island spring, got max {max_island_t}"
        );
        assert!((s.island_t - 1.0).abs() < 0.01);
        assert!((s.top_y_now() - island::ISLAND_TOP_GAP).abs() < 0.1);

        s.mini_t = 1.0;
        assert_eq!(s.top_y_now(), island::ISLAND_MINI_TOP_GAP);
        s.progress = 1.0;
        assert!((s.top_y_now() - island::ISLAND_TOP_GAP).abs() < 0.1);

        // Reduced motion snaps Notch <-> Island immediately without overshoot.
        s.reduced_motion = true;
        s.settings.notch_style = 0;
        s.advance(0.016);
        assert_eq!(s.island_t, 0.0);
        assert_eq!(s.top_y_now(), 0.0);

        assert!(backdrop_capture_origin_changed(0, 10));
        assert!(!backdrop_capture_origin_changed(10, 10));
    }

    #[test]
    fn notif_unread_marks_when_collapsed_even_if_last_tab_was_notif() {
        assert!(should_mark_notif_unread(false, TAB_NOTIF));
        assert!(should_mark_notif_unread(true, TAB_MUSIC));
        assert!(!should_mark_notif_unread(true, TAB_NOTIF));
    }

    #[test]
    fn island_bubble_springs_promote_notif_from_left_to_right_without_duplicates() {
        let mut s = create_test_state();
        s.expanded = false;
        s.progress = 0.0;
        s.settings.notch_style = 1;
        s.island_t = 1.0;
        s.settings.collapsed_lyrics = true;
        s.lyrics_on = true;
        s.lyrics = sample_synced_lyrics(3);
        s.play_pos = 1.0;
        s.pomo.toggle(std::time::Instant::now());
        s.media.playing = true;
        s.notif_unread = true;
        s.notif_history.push(notify::Notice {
            aumid: String::new(),
            app: "Mail".into(),
            title: "Hello".into(),
            body: "World".into(),
            icon: None,
            picture: false,
            circle: false,
            arrival: 0,
        });
        for _ in 0..120 {
            s.advance(0.016);
        }
        // Synced lyrics active -> Lyrics takes priority in the center pill, Pomodoro moves to the right bubble.
        assert_eq!(s.bubble_r_kind, island::BubbleKind::Pomo);
        assert_eq!(s.bubble_l_kind, island::BubbleKind::Notif);
        assert!(s.bubble_r_t > 0.99);
        assert!(s.bubble_l_t > 0.99);
        assert!(s.pomo_center_t < 0.01);
        assert!(s.collapsed_lyrics_active());
        assert!(s.clyric_t > 0.99);

        // Clicking the Pomodoro bubble overrides to Pomodoro in the center pill and Music in the right bubble.
        s.island_center_override = island::IslandCenterOverride::PreferPomo;
        assert!(!s.collapsed_lyrics_active());
        for _ in 0..120 {
            s.advance(0.016);
        }
        assert_eq!(s.bubble_r_kind, island::BubbleKind::Music);
        assert_eq!(s.bubble_l_kind, island::BubbleKind::Notif);
        assert!(s.pomo_center_t > 0.99);
        assert!(s.clyric_t < 0.01);

        // Clicking the Music bubble swaps Lyrics back into the center pill and Pomodoro into the right bubble.
        s.island_center_override = island::IslandCenterOverride::PreferMusic;
        assert!(s.collapsed_lyrics_active());
        for _ in 0..120 {
            s.advance(0.016);
        }
        assert_eq!(s.bubble_r_kind, island::BubbleKind::Pomo);
        assert!(s.pomo_center_t < 0.01);
        assert!(s.clyric_t > 0.99);

        // Stopping music resets override to Auto and promotes Notif cleanly from left to right with no duplicates.
        s.media.playing = false;
        for _ in 0..120 {
            s.advance(0.016);
            assert!(
                !(s.bubble_l_t > 0.01
                    && s.bubble_r_t > 0.01
                    && s.bubble_l_kind != island::BubbleKind::None
                    && s.bubble_l_kind == s.bubble_r_kind),
                "duplicate bubble kind {:?} while left retracting ({:.3}) and right active ({:.3})",
                s.bubble_r_kind,
                s.bubble_l_t,
                s.bubble_r_t
            );
        }
        assert_eq!(s.island_center_override, island::IslandCenterOverride::Auto);
        assert_eq!(s.bubble_r_kind, island::BubbleKind::Notif);
        assert!(s.bubble_r_t > 0.99);
        assert!(s.bubble_l_t < 0.01);
        assert_eq!(s.bubble_l_kind, island::BubbleKind::None);

        // Wide synced lyrics spring smoothly down to ISLAND_BUBBLE_MAX_LYRIC_W (no 1-frame snap) when a bubble activates.
        let mut s2 = create_test_state();
        s2.expanded = false;
        s2.progress = 0.0;
        s2.settings.notch_style = 1;
        s2.island_t = 1.0;
        s2.settings.collapsed_lyrics = true;
        s2.lyrics_on = true;
        s2.media.playing = true;
        s2.play_progress = 1.0;
        s2.play_pos = 1.0;
        s2.clyric_t = 1.0;
        s2.lyrics = sample_synced_lyrics(3);
        s2.lyric_w_target = 600.0;
        s2.lyric_w = 600.0;
        let before_w = s2.col_base_w();
        s2.notif_unread = true;
        s2.notif_history.push(notify::Notice {
            aumid: String::new(),
            app: "Mail".into(),
            title: "Ping".into(),
            body: String::new(),
            icon: None,
            picture: false,
            circle: false,
            arrival: 0,
        });
        s2.advance(0.016);
        let after_one_frame = s2.col_base_w();
        assert!(
            (before_w - after_one_frame) < 40.0,
            "lyric width snapped in 1 frame: {before_w} -> {after_one_frame}"
        );
        for _ in 0..120 {
            s2.advance(0.016);
        }
        assert!(
            (s2.col_base_w() - island::ISLAND_BUBBLE_MAX_LYRIC_W).abs() < 1.5,
            "expected lyric width to settle at {}, got {}",
            island::ISLAND_BUBBLE_MAX_LYRIC_W,
            s2.col_base_w()
        );
    }

    #[test]
    fn island_click_routing_and_click_only_bubble_hover() {
        let slots_pomo = island::resolve_island_slots(
            true,
            true,
            true,
            true,
            true,
            false,
            island::IslandCenterOverride::Auto,
        );
        let slots_music = island::resolve_island_slots(
            true,
            true,
            true,
            true,
            true,
            true,
            island::IslandCenterOverride::Auto,
        );
        assert!(island_hover_should_expand(false, island::IslandHit::Gap));
        assert!(island_hover_should_expand(
            true,
            island::IslandHit::MainPill
        ));
        assert!(!island_hover_should_expand(
            true,
            island::IslandHit::RightBubble(island::BubbleKind::Music)
        ));
        assert!(!island_hover_should_expand(
            true,
            island::IslandHit::RightBubble(island::BubbleKind::Pomo)
        ));
        assert!(!island_hover_should_expand(
            true,
            island::IslandHit::LeftBubble(island::BubbleKind::Notif)
        ));
        assert!(!island_hover_should_expand(true, island::IslandHit::Gap));

        assert_eq!(
            island_click_action(
                island::IslandHit::LeftBubble(island::BubbleKind::Notif),
                slots_pomo,
                TAB_CAL
            ),
            IslandClickAction::OpenTab(TAB_NOTIF)
        );
        assert_eq!(
            island_click_action(
                island::IslandHit::RightBubble(island::BubbleKind::Music),
                slots_pomo,
                TAB_CAL
            ),
            IslandClickAction::FocusMusic
        );
        assert_eq!(
            island_click_action(
                island::IslandHit::RightBubble(island::BubbleKind::Pomo),
                slots_music,
                TAB_CAL
            ),
            IslandClickAction::FocusPomo
        );
        assert_eq!(
            island_click_action(island::IslandHit::MainPill, slots_pomo, TAB_CAL),
            IslandClickAction::OpenTab(TAB_POMO)
        );
        assert_eq!(
            island_click_action(island::IslandHit::MainPill, slots_music, TAB_CAL),
            IslandClickAction::OpenTab(TAB_MUSIC)
        );
        assert_eq!(
            island_click_action(island::IslandHit::Gap, slots_pomo, TAB_CAL),
            IslandClickAction::None
        );
    }

    #[test]
    fn blend_mask_alpha_into_preserves_premultiplied_translucent_destination() {
        // Premultiplied 80% dark tint background (alpha = 0xcc, R=11, G=12, B=14).
        let bg = 0xcc0b_0c0eu32;
        let mut pixels = vec![bg; 4 * 4];
        let mask = [0u8, 128, 255, 64];
        let rect = Rect {
            left: 1,
            top: 1,
            right: 3,
            bottom: 3,
        };
        let clip = Rect {
            left: 0,
            top: 0,
            right: 4,
            bottom: 4,
        };
        unsafe {
            blend_mask_alpha_into(pixels.as_mut_ptr(), 4, 4, &mask, 2, rect, clip, WHITE, 1.0);
        }
        // Zero-coverage and outside pixels keep exact translucent background alpha 0xcc.
        assert_eq!(pixels[0], bg);
        assert_eq!(pixels[1 * 4 + 1], bg);
        // Partial coverage raises alpha smoothly between 0xcc and 0xff.
        let half = pixels[1 * 4 + 2];
        let half_a = (half >> 24) & 255;
        assert!(half_a > 0xcc && half_a < 0xff);
        // Full coverage reaches opaque WHITE (rgb(245, 245, 247) -> 0xfff5_f5f7 in BGRA).
        assert_eq!(pixels[2 * 4 + 1], 0xfff5_f5f7);
        // Premultiplied invariant holds for every pixel.
        for &px in &pixels {
            let (a, r, g, b) = (
                (px >> 24) & 255,
                (px >> 16) & 255,
                (px >> 8) & 255,
                px & 255,
            );
            assert!(r <= a && g <= a && b <= a);
        }
    }

    #[test]
    fn magnifier_grabber_header_layout_frame_copy_and_live_capture() {
        // MAGIMAGEHEADER must match x64 Windows magnification.h layout (40 bytes).
        assert_eq!(std::mem::size_of::<MagImageHeader>(), 40);

        // copy_mag_frame handles offset, padded stride, BGRA -> opaque 0xffRRGGBB, and edge clamping.
        // offset 4, 2 rows of stride 16
        let mut src = vec![0u8; 4 + 2 * 16];
        // Row 0: (B=0x10, G=0x20, R=0x30), (B=0x40, G=0x50, R=0x60)
        src[4..12].copy_from_slice(&[0x10, 0x20, 0x30, 0x00, 0x40, 0x50, 0x60, 0x80]);
        // Row 1: (B=0x70, G=0x80, R=0x90), (B=0xa0, G=0xb0, R=0xc0)
        src[20..28].copy_from_slice(&[0x70, 0x80, 0x90, 0xff, 0xa0, 0xb0, 0xc0, 0x01]);
        let mut dst = Vec::new();
        assert!(copy_mag_frame(&mut dst, 3, 3, &src, 2, 2, 16, 4));
        assert_eq!(dst.len(), 9);
        assert_eq!(dst[0], 0xff30_2010);
        assert_eq!(dst[1], 0xff60_5040);
        assert_eq!(dst[2], 0xff60_5040); // clamped right edge
        assert_eq!(dst[3], 0xff90_8070);
        assert_eq!(dst[4], 0xffc0_b0a0);
        assert_eq!(dst[5], 0xffc0_b0a0);
        assert_eq!(dst[6..9], dst[3..6]); // clamped bottom edge

        // Short buffers or invalid strides are rejected cleanly without panicking.
        assert!(!copy_mag_frame(&mut dst, 2, 2, &src[..10], 2, 2, 16, 4));
        assert!(!copy_mag_frame(&mut dst, 2, 2, &src, 2, 2, 4, 0));
        assert!(!copy_mag_frame(&mut dst, 0, 2, &src, 2, 2, 16, 0));

        // Live Windows exercise: creating a layered window and calling MagnifierGrabber::grab
        // must either return an exact w×h frame or gracefully return None without crashing.
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0x0800_0000 | 0x80000 | 0x80,
                class.as_ptr(),
                class.as_ptr(),
                0x8000_0000,
                0,
                0,
                100,
                40,
                null_mut(),
                null_mut(),
                GetModuleHandleW(std::ptr::null()),
                null_mut(),
            );
            assert!(!hwnd.is_null());
            ShowWindow(hwnd, 4);

            let mut grabber = MagnifierGrabber::new();
            let area = Rect {
                left: 0,
                top: 0,
                right: 64,
                bottom: 32,
            };
            if let Some(frame) = grabber.grab(area, hwnd) {
                assert_eq!(frame.len(), 64 * 32);
                assert!(frame.iter().all(|&px| (px >> 24) == 0xff));
            }
            drop(grabber);
            DestroyWindow(hwnd);
        }
    }
}
