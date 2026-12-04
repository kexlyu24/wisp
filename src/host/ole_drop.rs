//! COM `IDropTarget` (drag-in files & browser images) and `SHDoDragDrop` (drag-out from Shelf).
//! Extracted cleanly from `src/main.rs` without altering any drag format parsing or privacy rules.
#![allow(dead_code)]

use std::ffi::c_void;
use std::ptr::null_mut;

use crate::{diagnostics, web_drop};

pub(crate) type Hwnd = *mut c_void;
pub(crate) type Handle = *mut c_void;

pub(crate) const WM_OLE_DRAG_ENTER: u32 = 0x8004;
pub(crate) const WM_OLE_DRAG_LEAVE: u32 = 0x8005;
pub(crate) const WM_OLE_DRAG_DROP: u32 = 0x8006;
pub(crate) const WM_OLE_DRAG_OVER: u32 = 0x8007;
pub(crate) const WM_OLE_WEB_DROP: u32 = 0x8008;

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
pub(crate) struct DropTarget {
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

#[link(name = "user32")]
extern "system" {
    fn SendMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize;
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
}

#[link(name = "ole32")]
extern "system" {
    fn OleInitialize(reserved: *mut c_void) -> i32;
    fn OleUninitialize();
    fn RegisterDragDrop(hwnd: Hwnd, target: *mut DropTarget) -> i32;
    fn RevokeDragDrop(hwnd: Hwnd) -> i32;
    fn ReleaseStgMedium(medium: *mut StgMedium);
}

#[link(name = "shell32")]
extern "system" {
    fn DragQueryFileW(hdrop: Handle, ifile: u32, file: *mut u16, cch: u32) -> u32;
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
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalLock(memory: Handle) -> *mut c_void;
    fn GlobalUnlock(memory: Handle) -> i32;
    fn GlobalSize(memory: Handle) -> usize;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Registers a COM `IDropTarget` on `hwnd` and returns the boxed target pointer to keep alive
/// until `revoke_drop_target` is called.
pub(crate) unsafe fn register_drop_target(hwnd: Hwnd) -> Option<Box<DropTarget>> {
    OleInitialize(null_mut());
    let mut target = Box::new(DropTarget {
        lp_vtbl: &DROP_TARGET_VTBL,
        hwnd,
    });
    if RegisterDragDrop(hwnd, target.as_mut() as *mut DropTarget) == 0 {
        Some(target)
    } else {
        None
    }
}

pub(crate) unsafe fn revoke_drop_target(hwnd: Hwnd, target: Option<Box<DropTarget>>) {
    if !hwnd.is_null() {
        let _ = RevokeDragDrop(hwnd);
    }
    drop(target);
    OleUninitialize();
}

/// Starts a standard Explorer-compatible shell file drag (copy/link only) for `paths`.
pub(crate) unsafe fn start_file_drag_out(hwnd: Hwnd, paths: &[String]) {
    let data = file_data_object(paths);
    if data.is_null() {
        return;
    }
    let mut effect = 0;
    SHDoDragDrop(hwnd, data, null_mut(), 1 | 4, &mut effect);
    ((*(*(data as *mut IDataObject)).lp_vtbl).release)(data);
}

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
        SendMessageW((*this).hwnd, WM_OLE_DRAG_ENTER, 0, 0);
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
        SendMessageW((*this).hwnd, WM_OLE_DRAG_OVER, pt.x as usize, pt.y as isize);
    }
    0
}

unsafe extern "system" fn dt_drag_leave(this: *mut DropTarget) -> i32 {
    if !this.is_null() {
        SendMessageW((*this).hwnd, WM_OLE_DRAG_LEAVE, 0, 0);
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
            SendMessageW(
                (*this).hwnd,
                WM_OLE_DRAG_DROP,
                &paths as *const _ as usize,
                0,
            );
        } else {
            let url = extract_browser_image(p_data_obj);
            SendMessageW((*this).hwnd, WM_OLE_WEB_DROP, &url as *const _ as usize, 0);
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
    if p_data_obj.is_null() || (*p_data_obj).lp_vtbl.is_null() {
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
    let get_data = (*(*p_data_obj).lp_vtbl).get_data;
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

unsafe fn extract_browser_image(object: *mut IDataObject) -> Option<String> {
    let html_format = RegisterClipboardFormatW(wide("HTML Format").as_ptr()) as u16;
    if let Some(bytes) = drop_format_bytes(object, html_format) {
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
    diagnostics::log(
        "WARN",
        "shelf",
        "Unsupported browser drop; no accepted image source",
    );
    None
}
