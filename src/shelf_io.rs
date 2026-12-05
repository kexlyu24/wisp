//! File Shelf persistence, shell drag-out, startup cleanup, and native Windows file dialogs.

use crate::*;

pub(crate) fn create_shelf_item(path_str: &str) -> ShelfItem {
    let meta = std::fs::metadata(path_str).ok();
    create_shelf_item_from_meta(path_str, meta.as_ref())
}
pub(crate) fn create_shelf_item_from_meta(
    path_str: &str,
    meta: Option<&std::fs::Metadata>,
) -> ShelfItem {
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
pub(crate) unsafe fn drag_out(hwnd: Hwnd, paths: &[String]) {
    let data = file_data_object(paths);
    if data.is_null() {
        return;
    }
    let mut effect = 0;
    SHDoDragDrop(hwnd, data, null_mut(), 1 | 4, &mut effect);
    ((*(*(data as *mut IDataObject)).lp_vtbl).release)(data);
}
/// Shell data object (CF_HDROP, Shell IDList, …) for files, as Explorer builds for a drag; null on failure.
pub(crate) unsafe fn file_data_object(paths: &[String]) -> *mut c_void {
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
/// Groups of paths in shelf order; a single-path group is a standalone file.
pub(crate) fn parse_shelf(src: &str) -> Vec<Vec<String>> {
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
pub(crate) fn load_shelf() -> Vec<ShelfItem> {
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
pub(crate) fn collect_shelf_filenames(items: &[ShelfItem]) -> std::collections::HashSet<String> {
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
pub(crate) fn is_entry_stale(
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
pub(crate) fn prune_stale_updates_dir(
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
pub(crate) fn prune_orphaned_web_images(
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
pub(crate) fn run_startup_cleanup(referenced_shelf_names: &std::collections::HashSet<String>) {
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
pub(crate) fn create_folder_item(children: Vec<ShelfItem>) -> ShelfItem {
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
pub(crate) fn classify_file(item: &ShelfItem) -> FileKind {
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
pub(crate) fn file_kind_color(kind: FileKind) -> u32 {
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
pub(crate) fn truncate_filename(name: &str, max_chars: usize) -> String {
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
pub(crate) unsafe fn open_file(path: &str) {
    ShellExecuteW(
        null_mut(),
        wide("open").as_ptr(),
        wide(path).as_ptr(),
        null_mut(),
        null_mut(),
        1,
    );
}
pub(crate) unsafe fn open_in_explorer(path: &str) {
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
pub(crate) unsafe fn launch_app(cmd: &str) {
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
pub(crate) unsafe fn open_file_dialog(hwnd: Hwnd) -> Vec<String> {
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
pub(crate) unsafe fn open_image_dialog(hwnd: Hwnd) -> Option<String> {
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
pub(crate) unsafe fn open_quick_browse_dialog(hwnd: Hwnd) -> Option<String> {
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
