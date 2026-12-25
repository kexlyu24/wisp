//! Quick Access app launcher page and asynchronous Windows Shell icon cache.

use crate::*;

#[repr(C)]
pub(crate) struct QuickShellInfo {
    pub(crate) icon: Handle,
    pub(crate) index: i32,
    pub(crate) attributes: u32,
    pub(crate) display: [u16; 260],
    pub(crate) kind: [u16; 80],
}
#[link(name = "shell32")]
extern "system" {
    pub(crate) fn SHDefExtractIconW(
        path: *const u16,
        index: i32,
        flags: u32,
        large: *mut Handle,
        small: *mut Handle,
        size: u32,
    ) -> i32;
    pub(crate) fn SHGetFileInfoW(
        path: *const u16,
        attrs: u32,
        info: *mut QuickShellInfo,
        size: u32,
        flags: u32,
    ) -> usize;
}
#[link(name = "user32")]
extern "system" {
    pub(crate) fn DestroyIcon(icon: Handle) -> i32;
    pub(crate) fn DrawIconEx(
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
    pub(crate) fn SearchPathW(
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
    pub(crate) fn RegGetValueW(
        key: Handle,
        sub: *const u16,
        val: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> i32;
}
pub(crate) fn quick_icon_target(command: &str) -> String {
    let c = command.trim();
    if let Some(quoted) = c.strip_prefix('"') {
        return quoted.split('"').next().unwrap_or("").into();
    }
    if std::path::Path::new(c).exists() {
        return c.into();
    }
    c.split_whitespace().next().unwrap_or("").into()
}
pub(crate) fn premul_bgra_resize(raw: &[u32], src_w: u32, src_h: u32, dst_size: usize) -> Vec<u32> {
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
pub(crate) unsafe fn hbitmap_to_premul_bgra(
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
pub(crate) unsafe fn resolve_quick_path(target: &str) -> Option<Vec<u16>> {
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
pub(crate) unsafe fn shell_image_factory_icon(path: &[u16], dst_size: usize) -> Option<Vec<u32>> {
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
pub(crate) unsafe fn apps_folder_icon(aumid: &str, dst_size: usize) -> Option<Vec<u32>> {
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
pub(crate) unsafe fn hicon_to_premul_bgra(
    icon: Handle,
    fallback_px: i32,
    dst_size: usize,
) -> Vec<u32> {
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
pub(crate) unsafe fn load_quick_icon(command: &str, size: usize) -> Vec<u32> {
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
pub(crate) enum QuickIconState {
    Loading,
    Ready(Option<std::sync::Arc<[u32]>>),
}
pub(crate) enum QuickIconLookup {
    Loading,
    Ready(Option<std::sync::Arc<[u32]>>),
}
pub(crate) struct QuickIconCache {
    pub(crate) map: std::sync::Arc<
        std::sync::Mutex<std::collections::HashMap<String, (usize, QuickIconState)>>,
    >,
    pub(crate) tx: Option<std::sync::mpsc::Sender<(String, usize)>>,
    pub(crate) ready_rx: Option<std::sync::mpsc::Receiver<()>>,
}
impl QuickIconCache {
    pub(crate) fn disabled() -> Self {
        Self {
            map: Default::default(),
            tx: None,
            ready_rx: None,
        }
    }
    pub(crate) fn start(wake: std::sync::Arc<WakeEvent>) -> Self {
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
    pub(crate) fn prefetch(&self, command: &str, size: usize) {
        let _ = self.get_or_request(command, size);
    }
    pub(crate) fn get_or_request(&self, command: &str, size: usize) -> QuickIconLookup {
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
    pub(crate) fn poll_ready(&self) -> bool {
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
pub(crate) unsafe fn draw_quick_icon(
    s: &State,
    command: &str,
    x: f64,
    y: f64,
    opacity: f64,
    extra_dx: f64,
) {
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
pub(crate) fn quick_add_mix(t: f64) -> (f64, f64, f64, f64) {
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
pub(crate) unsafe fn quick_page(dc: Handle, s: &State, dx: f64, o: f64) {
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
            glass_radius(s, sh, 10.) - 0.75,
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
    accent_pill_opt(s, bx, by, bw, bh, add_bg, o, dx);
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
                            glass_radius(s, QUICK_CARD_H, 10.),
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
                        let r = glass_radius(s, ch.h, 10.);
                        round_alpha_opt(s, ch.x, ch.y + grid_dy, ch.w, ch.h, r, WHITE, ha, dx);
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
                            glass_radius(s, QUICK_CARD_H, 10.),
                            rgb(0, 0, 0),
                            card_o * 0.42 * s.quick_drag_lift,
                            dx,
                        );
                    }
                    if lifted {
                        let bg = blend_color(rgb(44, 44, 50), BLUE, 0.28 * s.quick_drag_lift);
                        solid_opt(
                            s,
                            cx,
                            draw_y,
                            QUICK_CARD_W,
                            QUICK_CARD_H,
                            glass_radius(s, QUICK_CARD_H, 10.),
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
            glass_radius(s, 28., 8.) - 0.75,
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
        accent_pill_opt(s, QUICK_W - 104., 198. + form_dy, 68., 26., save_bg, fo, dx);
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
