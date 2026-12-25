//! Hand-declared Win32 FFI bindings, OLE COM drop target/data object types, and UTF-16 helpers.

use crate::*;

pub(crate) type Handle = *mut c_void;
pub(crate) type Hwnd = Handle;
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub(crate) struct Point {
    pub(crate) x: i32,
    pub(crate) y: i32,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub(crate) struct Rect {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}
impl Rect {
    pub(crate) fn offset(self, dx: i32, dy: i32) -> Self {
        Self {
            left: self.left + dx,
            top: self.top + dy,
            right: self.right + dx,
            bottom: self.bottom + dy,
        }
    }
}
#[repr(C)]
pub(crate) struct Message {
    pub(crate) hwnd: Hwnd,
    pub(crate) message: u32,
    pub(crate) wparam: usize,
    pub(crate) lparam: isize,
    pub(crate) time: u32,
    pub(crate) pt: Point,
    pub(crate) private: u32,
}
#[repr(C)]
pub(crate) struct WindowClass {
    pub(crate) size: u32,
    pub(crate) style: u32,
    pub(crate) proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    pub(crate) cls_extra: i32,
    pub(crate) wnd_extra: i32,
    pub(crate) instance: Handle,
    pub(crate) icon: Handle,
    pub(crate) cursor: Handle,
    pub(crate) background: Handle,
    pub(crate) menu: *const u16,
    pub(crate) name: *const u16,
    pub(crate) small_icon: Handle,
}
#[repr(C)]
pub(crate) struct Paint {
    pub(crate) dc: Handle,
    pub(crate) erase: i32,
    pub(crate) rect: Rect,
    pub(crate) restore: i32,
    pub(crate) update: i32,
    pub(crate) reserved: [u8; 32],
}
#[repr(C)]
pub(crate) struct BitmapInfo {
    pub(crate) size: u32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) planes: u16,
    pub(crate) bits: u16,
    pub(crate) compression: u32,
    pub(crate) bytes: u32,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) used: u32,
    pub(crate) important: u32,
}
#[repr(C)]
pub(crate) struct Size {
    pub(crate) x: i32,
    pub(crate) y: i32,
}
#[repr(C)]
pub(crate) struct Blend {
    pub(crate) op: u8,
    pub(crate) flags: u8,
    pub(crate) alpha: u8,
    pub(crate) format: u8,
}
#[repr(C)]
#[derive(Default)]
pub(crate) struct Time {
    pub(crate) year: u16,
    pub(crate) month: u16,
    pub(crate) weekday: u16,
    pub(crate) day: u16,
    pub(crate) hour: u16,
    pub(crate) minute: u16,
    pub(crate) second: u16,
    pub(crate) millis: u16,
}
#[repr(C)]
pub(crate) struct MouseTracking {
    pub(crate) size: u32,
    pub(crate) flags: u32,
    pub(crate) hwnd: Hwnd,
    pub(crate) hover_time: u32,
}
#[link(name = "user32")]
extern "system" {
    pub(crate) fn TrackMouseEvent(event: *mut MouseTracking) -> i32;
    pub(crate) fn MessageBeep(kind: u32) -> i32;
    pub(crate) fn SetFocus(hwnd: Hwnd) -> Hwnd;
    pub(crate) fn GetKeyState(key: i32) -> i16;
    pub(crate) fn SystemParametersInfoW(
        action: u32,
        param: u32,
        value: *mut c_void,
        flags: u32,
    ) -> i32;
    pub(crate) fn UpdateLayeredWindow(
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
    pub(crate) fn SendMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize;
    pub(crate) fn PostMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> i32;
    pub(crate) fn UpdateWindow(hwnd: Hwnd) -> i32;
    pub(crate) fn RegisterClassExW(class: *const WindowClass) -> u16;
    pub(crate) fn CreateWindowExW(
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
    pub(crate) fn DefWindowProcW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize;
    pub(crate) fn GetMessageW(msg: *mut Message, hwnd: Hwnd, min: u32, max: u32) -> i32;
    pub(crate) fn TranslateMessage(msg: *const Message) -> i32;
    pub(crate) fn DispatchMessageW(msg: *const Message) -> isize;
    pub(crate) fn PostQuitMessage(code: i32);
    pub(crate) fn DestroyWindow(hwnd: Hwnd) -> i32;
    pub(crate) fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    pub(crate) fn SetWindowPos(
        hwnd: Hwnd,
        after: Hwnd,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flags: u32,
    ) -> i32;
    pub(crate) fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    pub(crate) fn InvalidateRect(hwnd: Hwnd, rect: *const Rect, erase: i32) -> i32;
    pub(crate) fn BeginPaint(hwnd: Hwnd, paint: *mut Paint) -> Handle;
    pub(crate) fn EndPaint(hwnd: Hwnd, paint: *const Paint) -> i32;
    pub(crate) fn DrawTextW(
        dc: Handle,
        text: *const u16,
        len: i32,
        rect: *mut Rect,
        flags: u32,
    ) -> i32;
    pub(crate) fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    pub(crate) fn GetSystemMetrics(index: i32) -> i32;
    pub(crate) fn SetProcessDPIAware() -> i32;
    pub(crate) fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    pub(crate) fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    pub(crate) fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    pub(crate) fn CreatePopupMenu() -> Handle;
    pub(crate) fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    pub(crate) fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Hwnd,
        rect: *const Rect,
    ) -> i32;
    pub(crate) fn DestroyMenu(menu: Handle) -> i32;
    pub(crate) fn GetCursorPos(point: *mut Point) -> i32;
    pub(crate) fn GetForegroundWindow() -> Hwnd;
    pub(crate) fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    pub(crate) fn ChangeWindowMessageFilter(msg: u32, action: u32) -> i32;
    pub(crate) fn SetCapture(hwnd: Hwnd) -> Hwnd;
    pub(crate) fn ReleaseCapture() -> i32;
    pub(crate) fn RegisterHotKey(hwnd: Hwnd, id: i32, modifiers: u32, vk: u32) -> i32;
    pub(crate) fn UnregisterHotKey(hwnd: Hwnd, id: i32) -> i32;
    pub(crate) fn FindWindowW(class: *const u16, title: *const u16) -> Hwnd;
}
#[link(name = "gdi32")]
extern "system" {
    pub(crate) fn CreateDIBSection(
        dc: Handle,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: Handle,
        offset: u32,
    ) -> Handle;
    pub(crate) fn GdiFlush() -> i32;
    pub(crate) fn SaveDC(dc: Handle) -> i32;
    pub(crate) fn RestoreDC(dc: Handle, saved: i32) -> i32;
    pub(crate) fn IntersectClipRect(
        dc: Handle,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    ) -> i32;
    pub(crate) fn SelectClipRgn(dc: Handle, region: Handle) -> i32;
    pub(crate) fn GetTextExtentPoint32W(
        dc: Handle,
        text: *const u16,
        len: i32,
        size: *mut Size,
    ) -> i32;
    pub(crate) fn GetTextFaceW(dc: Handle, count: i32, face: *mut u16) -> i32;
    pub(crate) fn AddFontMemResourceEx(
        data: *const c_void,
        len: u32,
        reserved: *mut c_void,
        count: *mut u32,
    ) -> Handle;
    pub(crate) fn DeleteObject(object: Handle) -> i32;
    pub(crate) fn SelectObject(dc: Handle, object: Handle) -> Handle;
    pub(crate) fn CreateCompatibleDC(dc: Handle) -> Handle;
    pub(crate) fn DeleteDC(dc: Handle) -> i32;
    pub(crate) fn SetBkMode(dc: Handle, mode: i32) -> i32;
    pub(crate) fn SetTextColor(dc: Handle, color: u32) -> u32;
    pub(crate) fn GetTextColor(dc: Handle) -> u32;
    pub(crate) fn GetCurrentObject(dc: Handle, kind: u32) -> Handle;
    pub(crate) fn GetClipBox(dc: Handle, rect: *mut Rect) -> i32;
    pub(crate) fn CreateFontW(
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
    pub(crate) fn GetModuleHandleW(name: *const u16) -> Handle;
    pub(crate) fn LoadLibraryW(name: *const u16) -> Handle;
    pub(crate) fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    pub(crate) fn GetLocalTime(time: *mut Time);
    pub(crate) fn CreateEventW(
        security: *mut c_void,
        manual_reset: i32,
        initial_state: i32,
        name: *const u16,
    ) -> Handle;
    pub(crate) fn SetEvent(handle: Handle) -> i32;
    pub(crate) fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
    pub(crate) fn CloseHandle(handle: Handle) -> i32;
    pub(crate) fn CreateMutexW(
        security: *mut c_void,
        initial_owner: i32,
        name: *const u16,
    ) -> Handle;
    pub(crate) fn GetLastError() -> u32;
}

pub(crate) const SINGLE_INSTANCE_MUTEX: &str = "Local\\WispNotchSingleInstance";
const ERROR_ALREADY_EXISTS: u32 = 183;

/// Returns `true` when this launch should enforce the per-session single-instance guard.
/// Skips `--smoke-test` (CI / local testing alongside a live notch) and `--apply-update`.
pub(crate) fn should_enforce_single_instance<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    !args
        .into_iter()
        .skip(1)
        .any(|a| matches!(a.as_ref(), "--smoke-test" | "--apply-update"))
}

/// Holds the named Win32 mutex for the lifetime of the running Wisp process.
pub(crate) struct SingleInstanceGuard(Handle);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

/// Acquires `SINGLE_INSTANCE_MUTEX`. Returns `None` only if another Wisp instance already owns it
/// (after pinging the existing `WispNotch` window with `WM_WISP_ACTIVATE`). Fails open if the OS
/// refuses to create a mutex handle so Wisp never locks the user out.
pub(crate) fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    unsafe {
        let name = wide(SINGLE_INSTANCE_MUTEX);
        let handle = CreateMutexW(null_mut(), 0, name.as_ptr());
        if handle.is_null() {
            diagnostics::error(
                "app",
                &format!(
                    "CreateMutexW failed; continuing without single-instance guard (err={})",
                    GetLastError()
                ),
            );
            return Some(SingleInstanceGuard(null_mut()));
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            let existing = FindWindowW(wide("WispNotch").as_ptr(), std::ptr::null());
            if !existing.is_null() {
                PostMessageW(existing, WM_WISP_ACTIVATE, 0, 0);
            }
            diagnostics::info(
                "app",
                "Another Wisp instance is already running; activated existing window",
            );
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
}
#[link(name = "shell32")]
extern "system" {
    pub(crate) fn DragAcceptFiles(hwnd: Hwnd, accept: i32);
    pub(crate) fn DragQueryFileW(hdrop: Handle, ifile: u32, file: *mut u16, cch: u32) -> u32;
    pub(crate) fn DragFinish(hdrop: Handle);
    pub(crate) fn ShellExecuteW(
        hwnd: Hwnd,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> Handle;
    pub(crate) fn SHParseDisplayName(
        name: *const u16,
        bind: *mut c_void,
        pidl: *mut *mut c_void,
        attributes: u32,
        out: *mut u32,
    ) -> i32;
    pub(crate) fn SHCreateDataObject(
        folder: *const c_void,
        count: u32,
        pidls: *const *mut c_void,
        inner: *mut c_void,
        riid: *const Guid,
        out: *mut *mut c_void,
    ) -> i32;
    pub(crate) fn SHDoDragDrop(
        hwnd: Hwnd,
        data: *mut c_void,
        source: *mut c_void,
        effects: u32,
        effect: *mut u32,
    ) -> i32;
    pub(crate) fn ILFree(pidl: *mut c_void);
    pub(crate) fn SHQueryUserNotificationState(state: *mut u32) -> i32;
}
#[repr(C)]
pub(crate) struct OpenFileNameW {
    pub(crate) struct_size: u32,
    pub(crate) hwnd_owner: Hwnd,
    pub(crate) instance: Handle,
    pub(crate) filter: *const u16,
    pub(crate) custom_filter: *mut u16,
    pub(crate) max_custom_filter: u32,
    pub(crate) filter_index: u32,
    pub(crate) file: *mut u16,
    pub(crate) max_file: u32,
    pub(crate) file_title: *mut u16,
    pub(crate) max_file_title: u32,
    pub(crate) initial_dir: *const u16,
    pub(crate) title: *const u16,
    pub(crate) flags: u32,
    pub(crate) file_offset: u16,
    pub(crate) file_extension: u16,
    pub(crate) def_ext: *const u16,
    pub(crate) cust_data: usize,
    pub(crate) hook: *mut c_void,
    pub(crate) template_name: *const u16,
    pub(crate) pv_reserved: *mut c_void,
    pub(crate) dw_reserved: u32,
    pub(crate) flags_ex: u32,
}
#[link(name = "comdlg32")]
extern "system" {
    pub(crate) fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
}
#[link(name = "ole32")]
extern "system" {
    pub(crate) fn OleInitialize(reserved: *mut c_void) -> i32;
    pub(crate) fn OleUninitialize();
    pub(crate) fn RegisterDragDrop(hwnd: Hwnd, drop_target: *mut c_void) -> i32;
    pub(crate) fn RevokeDragDrop(hwnd: Hwnd) -> i32;
    pub(crate) fn ReleaseStgMedium(medium: *mut StgMedium);
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct PointL {
    pub(crate) x: i32,
    pub(crate) y: i32,
}
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Guid {
    pub(crate) data1: u32,
    pub(crate) data2: u16,
    pub(crate) data3: u16,
    pub(crate) data4: [u8; 8],
}
pub(crate) const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
pub(crate) const IID_IDATAOBJECT: Guid = Guid {
    data1: 0x0000010e,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
pub(crate) const IID_IDROPTARGET: Guid = Guid {
    data1: 0x00000122,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};
#[repr(C)]
pub(crate) struct FormatEtc {
    pub(crate) cf_format: u16,
    pub(crate) _pad: [u8; 6],
    pub(crate) ptd: *mut c_void,
    pub(crate) dw_aspect: u32,
    pub(crate) lindex: i32,
    pub(crate) tymed: u32,
}
#[repr(C)]
pub(crate) struct StgMedium {
    pub(crate) tymed: u32,
    pub(crate) _pad: u32,
    pub(crate) h_global: Handle,
    pub(crate) unk_for_release: *mut c_void,
}
#[repr(C)]
pub(crate) struct IDropTargetVtbl {
    pub(crate) query_interface: unsafe extern "system" fn(
        this: *mut DropTarget,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32,
    pub(crate) add_ref: unsafe extern "system" fn(this: *mut DropTarget) -> u32,
    pub(crate) release: unsafe extern "system" fn(this: *mut DropTarget) -> u32,
    pub(crate) drag_enter: unsafe extern "system" fn(
        this: *mut DropTarget,
        p_data_obj: *mut IDataObject,
        grf_key_state: u32,
        pt: PointL,
        pdw_effect: *mut u32,
    ) -> i32,
    pub(crate) drag_over: unsafe extern "system" fn(
        this: *mut DropTarget,
        grf_key_state: u32,
        pt: PointL,
        pdw_effect: *mut u32,
    ) -> i32,
    pub(crate) drag_leave: unsafe extern "system" fn(this: *mut DropTarget) -> i32,
    pub(crate) drop: unsafe extern "system" fn(
        this: *mut DropTarget,
        p_data_obj: *mut IDataObject,
        grf_key_state: u32,
        pt: PointL,
        pdw_effect: *mut u32,
    ) -> i32,
}
#[repr(C)]
pub(crate) struct DropTarget {
    pub(crate) lp_vtbl: *const IDropTargetVtbl,
    pub(crate) hwnd: Hwnd,
}
#[repr(C)]
pub(crate) struct IDataObjectVtbl {
    pub(crate) query_interface: unsafe extern "system" fn(
        this: *mut c_void,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32,
    pub(crate) add_ref: unsafe extern "system" fn(this: *mut c_void) -> u32,
    pub(crate) release: unsafe extern "system" fn(this: *mut c_void) -> u32,
    pub(crate) get_data: unsafe extern "system" fn(
        this: *mut c_void,
        pformatetc: *const FormatEtc,
        pmedium: *mut StgMedium,
    ) -> i32,
}
#[repr(C)]
pub(crate) struct IDataObject {
    pub(crate) lp_vtbl: *const IDataObjectVtbl,
}
pub(crate) unsafe extern "system" fn dt_query_interface(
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
pub(crate) unsafe extern "system" fn dt_add_ref(_this: *mut DropTarget) -> u32 {
    1
}
pub(crate) unsafe extern "system" fn dt_release(_this: *mut DropTarget) -> u32 {
    1
}
pub(crate) unsafe extern "system" fn dt_drag_enter(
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
pub(crate) unsafe extern "system" fn dt_drag_over(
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
pub(crate) unsafe extern "system" fn dt_drag_leave(this: *mut DropTarget) -> i32 {
    if !this.is_null() {
        SendMessageW((*this).hwnd, 0x8005, 0, 0);
    }
    0
}
pub(crate) unsafe extern "system" fn dt_drop(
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
pub(crate) static DROP_TARGET_VTBL: IDropTargetVtbl = IDropTargetVtbl {
    query_interface: dt_query_interface,
    add_ref: dt_add_ref,
    release: dt_release,
    drag_enter: dt_drag_enter,
    drag_over: dt_drag_over,
    drag_leave: dt_drag_leave,
    drop: dt_drop,
};
pub(crate) unsafe fn extract_hdrop_paths(p_data_obj: *mut IDataObject) -> Vec<String> {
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
    pub(crate) fn RegisterClipboardFormatW(name: *const u16) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    pub(crate) fn GlobalLock(memory: Handle) -> *mut c_void;
    pub(crate) fn GlobalUnlock(memory: Handle) -> i32;
    pub(crate) fn GlobalSize(memory: Handle) -> usize;
}
pub(crate) unsafe fn drop_format_bytes(object: *mut IDataObject, format: u16) -> Option<Vec<u8>> {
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
pub(crate) unsafe fn diagnose_browser_formats(object: *mut IDataObject) {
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
pub(crate) unsafe fn extract_browser_image(object: *mut IDataObject) -> Option<String> {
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
pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub(crate) const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}
