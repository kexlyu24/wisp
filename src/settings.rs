//! User settings, changed from the tray menu and kept in `%APPDATA%\Wisp\settings.txt`.
//! "Start with Windows" is not stored there: it is the `Wisp` value under the current user's
//! `Run` key, so it stays true to what Windows will actually do.
use crate::wide;
use std::ffi::c_void;
use std::ptr::null_mut;
type Handle = *mut c_void;

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;
const ALLOWED_MODS: u32 = MOD_ALT | MOD_CONTROL | MOD_SHIFT;

/// Global shortcut chord (Win32 modifier flags + virtual key code).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hotkey {
    pub mods: u32,
    pub vk: u32,
}

pub const DEFAULT_MINIMAL_HOTKEY: Hotkey = Hotkey {
    mods: MOD_CONTROL | MOD_ALT,
    vk: b'M' as u32,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RecordKeyResult {
    IgnoreModifierOnly,
    Cancel,
    Clear,
    Invalid,
    Accept(Hotkey),
}

const SPECIAL_KEYS: [(u32, &str, &str); 12] = [
    (0x20, "space", "Space"),
    (0xBD, "-", "-"),
    (0xBB, "=", "="),
    (0xDB, "[", "["),
    (0xDD, "]", "]"),
    (0xDC, "\\", "\\"),
    (0xBA, ";", ";"),
    (0xDE, "'", "'"),
    (0xBC, ",", ","),
    (0xBE, ".", "."),
    (0xBF, "/", "/"),
    (0xC0, "`", "`"),
];

fn vk_to_names(vk: u32) -> Option<(String, String)> {
    if (b'A' as u32..=b'Z' as u32).contains(&vk) {
        let ch = (vk as u8) as char;
        return Some((ch.to_ascii_lowercase().to_string(), ch.to_string()));
    }
    if (b'0' as u32..=b'9' as u32).contains(&vk) {
        let ch = (vk as u8) as char;
        return Some((ch.to_string(), ch.to_string()));
    }
    if (0x70..=0x7B).contains(&vk) {
        let n = vk - 0x70 + 1;
        return Some((format!("f{n}"), format!("F{n}")));
    }
    SPECIAL_KEYS
        .iter()
        .find(|&&(k, _, _)| k == vk)
        .map(|&(_, cfg, disp)| (cfg.to_string(), disp.to_string()))
}

fn parse_key_token(tok: &str) -> Option<u32> {
    let lower = tok.to_ascii_lowercase();
    if lower.len() == 1 {
        let b = lower.as_bytes()[0];
        if b.is_ascii_lowercase() {
            return Some(b.to_ascii_uppercase() as u32);
        }
        if b.is_ascii_digit() {
            return Some(b as u32);
        }
    }
    if let Some(rest) = lower.strip_prefix('f') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=12).contains(&n) {
                return Some(0x70 + n - 1);
            }
        }
    }
    SPECIAL_KEYS
        .iter()
        .find(|&&(_, cfg, _)| cfg == lower)
        .map(|&(vk, _, _)| vk)
}

impl Hotkey {
    pub fn validate(mods: u32, vk: u32) -> Option<Self> {
        if (mods & MOD_WIN) != 0 {
            return None;
        }
        let mods = mods & ALLOWED_MODS;
        if (mods & (MOD_CONTROL | MOD_ALT)) == 0 {
            return None;
        }
        if mods == MOD_ALT && vk == 0x73 {
            // Never capture Alt+F4.
            return None;
        }
        vk_to_names(vk)?;
        Some(Self { mods, vk })
    }

    /// Parses `"none"` as `Some(None)`, a valid chord as `Some(Some(hk))`, or invalid text as `None`.
    pub fn parse(src: &str) -> Option<Option<Self>> {
        let trimmed = src.trim();
        if trimmed.eq_ignore_ascii_case("none") {
            return Some(None);
        }
        if trimmed.is_empty() {
            return None;
        }
        let mut mods = 0u32;
        let mut key: Option<u32> = None;
        for part in trimmed.split('+') {
            let tok = part.trim();
            if tok.is_empty() {
                return None;
            }
            if tok.eq_ignore_ascii_case("ctrl") || tok.eq_ignore_ascii_case("control") {
                mods |= MOD_CONTROL;
            } else if tok.eq_ignore_ascii_case("alt") {
                mods |= MOD_ALT;
            } else if tok.eq_ignore_ascii_case("shift") {
                mods |= MOD_SHIFT;
            } else {
                if key.is_some() {
                    return None;
                }
                key = Some(parse_key_token(tok)?);
            }
        }
        Self::validate(mods, key?).map(Some)
    }

    pub fn format_config(self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(4);
        if (self.mods & MOD_CONTROL) != 0 {
            parts.push("ctrl".into());
        }
        if (self.mods & MOD_ALT) != 0 {
            parts.push("alt".into());
        }
        if (self.mods & MOD_SHIFT) != 0 {
            parts.push("shift".into());
        }
        if let Some((cfg, _)) = vk_to_names(self.vk) {
            parts.push(cfg);
        }
        parts.join("+")
    }

    pub fn display_label(self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(4);
        if (self.mods & MOD_CONTROL) != 0 {
            parts.push("Ctrl".into());
        }
        if (self.mods & MOD_ALT) != 0 {
            parts.push("Alt".into());
        }
        if (self.mods & MOD_SHIFT) != 0 {
            parts.push("Shift".into());
        }
        if let Some((_, disp)) = vk_to_names(self.vk) {
            parts.push(disp);
        }
        parts.join("+")
    }
}

pub fn classify_record_key(mods: u32, vk: u32) -> RecordKeyResult {
    if matches!(vk, 0x10..=0x12 | 0x5B..=0x5C | 0xA0..=0xA5) {
        return RecordKeyResult::IgnoreModifierOnly;
    }
    if (mods & MOD_WIN) != 0 {
        return RecordKeyResult::Invalid;
    }
    let mods = mods & ALLOWED_MODS;
    if vk == 0x1B && (mods & (MOD_CONTROL | MOD_ALT)) == 0 {
        return RecordKeyResult::Cancel;
    }
    if matches!(vk, 0x08 | 0x2E) && mods == 0 {
        return RecordKeyResult::Clear;
    }
    match Hotkey::validate(mods, vk) {
        Some(hk) => RecordKeyResult::Accept(hk),
        None => RecordKeyResult::Invalid,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// Show Windows notifications in the notch.
    pub notifications: bool,
    /// Open the panel when the cursor reaches the notch (otherwise only on click).
    pub open_on_hover: bool,
    /// Show the sung lyric line in the collapsed notch while lyrics are on.
    pub collapsed_lyrics: bool,
    /// 14:25 rather than 2:25.
    pub clock_24h: bool,
    /// Skip animations when Windows' "Animation effects" is off. Off by default: many PCs turn that
    /// off for speed, and Wisp's springs are the point.
    pub follow_windows_animations: bool,
    /// Always keep the closed notch shrunk to a thin sliver until turned off.
    pub minimal_mode: bool,
    /// Shrink the closed notch to a sliver automatically while it would cover another window's content.
    pub minimal_when_covering: bool,
    /// Pomodoro lengths in minutes: focus, short break, long break.
    pub pomo_minutes: [u32; 3],
    /// Background style: Frost (0), Aura (1), Slate (2), OLED (3), Image (4), Liquid Glass (5).
    pub bg_style: u32,
    /// Background opacity percentage: 50..=100 (default 100).
    pub bg_opacity: u32,
    /// Background blur level: 1..=30 px for desktop glass styles, 0..=30 px for Image (default 16).
    pub bg_blur: u32,
    /// Background image framing position: 0 = Center, 1 = Top, 2 = Bottom.
    pub bg_pos: u32,
    /// Notch silhouette mode: 0 = Classic Notch (attached to top edge), 1 = Floating Island pill.
    pub notch_style: u32,
    /// Monitor the notch lives on: 0 = main display, N = Windows' `\\.\DISPLAYN`.
    pub monitor: u32,
    /// Global hotkey to toggle manual `minimal_mode` (`None` when explicitly cleared).
    pub minimal_hotkey: Option<Hotkey>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            notifications: true,
            open_on_hover: true,
            collapsed_lyrics: true,
            clock_24h: true,
            follow_windows_animations: false,
            minimal_mode: false,
            minimal_when_covering: true,
            pomo_minutes: [25, 5, 15],
            bg_style: 3,
            bg_opacity: 100,
            bg_blur: 16,
            bg_pos: 0,
            notch_style: 0,
            monitor: 0,
            minimal_hotkey: Some(DEFAULT_MINIMAL_HOTKEY),
        }
    }
}

const KEYS: [&str; 7] = [
    "notifications",
    "open_on_hover",
    "collapsed_lyrics",
    "clock_24h",
    "follow_windows_animations",
    "minimal_mode",
    "minimal_when_covering",
];

pub(crate) const BG_STYLE_LIQUID_GLASS: u32 = 5;

pub(crate) fn is_desktop_glass_style(bg_style: u32) -> bool {
    matches!(bg_style, 0..=2 | BG_STYLE_LIQUID_GLASS)
}

pub(crate) fn min_blur_for_style(bg_style: u32) -> u32 {
    u32::from(is_desktop_glass_style(bg_style))
}

/// Desktop glass styles keep blur enabled; custom images may stay sharp.
pub(crate) fn effective_bg_blur(bg_style: u32, bg_blur: u32) -> u32 {
    bg_blur.clamp(min_blur_for_style(bg_style), 30)
}

impl Settings {
    fn fields(&mut self) -> [&mut bool; 7] {
        [
            &mut self.notifications,
            &mut self.open_on_hover,
            &mut self.collapsed_lyrics,
            &mut self.clock_24h,
            &mut self.follow_windows_animations,
            &mut self.minimal_mode,
            &mut self.minimal_when_covering,
        ]
    }
    /// `key=0|1` lines; unknown keys and bad lines are ignored, missing keys keep their default.
    pub fn parse(src: &str) -> Self {
        let mut settings = Self::default();
        for line in src.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if let Some(i) = ["focus_minutes", "short_minutes", "long_minutes"]
                .iter()
                .position(|k| *k == key.trim())
            {
                if let Ok(m) = value.trim().parse::<u32>() {
                    settings.pomo_minutes[i] = m;
                }
                continue;
            }
            if key.trim() == "player" {
                // Obsolete manual player setting ignored safely on migration
                continue;
            }
            if key.trim() == "bg_style" {
                if let Ok(v) = value.trim().parse::<u32>() {
                    if v <= BG_STYLE_LIQUID_GLASS {
                        settings.bg_style = v;
                    }
                }
                continue;
            }
            if key.trim() == "bg_opacity" {
                if let Ok(v) = value.trim().parse::<u32>() {
                    if (50..=100).contains(&v) {
                        settings.bg_opacity = v;
                    }
                }
                continue;
            }
            if key.trim() == "bg_blur" {
                if let Ok(v) = value.trim().parse::<u32>() {
                    if v <= 30 {
                        settings.bg_blur = v;
                    }
                }
                continue;
            }
            if key.trim() == "bg_pos" {
                if let Ok(v) = value.trim().parse::<u32>() {
                    if v <= 2 {
                        settings.bg_pos = v;
                    }
                }
                continue;
            }
            if key.trim() == "notch_style" {
                if let Ok(v) = value.trim().parse::<u32>() {
                    if v <= 1 {
                        settings.notch_style = v;
                    }
                }
                continue;
            }
            if key.trim() == "monitor" {
                if let Ok(v) = value.trim().parse::<u32>() {
                    settings.monitor = v;
                }
                continue;
            }
            if key.trim() == "minimal_hotkey" {
                if let Some(parsed) = Hotkey::parse(value) {
                    settings.minimal_hotkey = parsed;
                }
                continue;
            }
            if let Some(i) = KEYS.iter().position(|k| *k == key.trim()) {
                match value.trim() {
                    "1" => *settings.fields()[i] = true,
                    "0" => *settings.fields()[i] = false,
                    _ => {}
                }
            }
        }
        settings.bg_blur = effective_bg_blur(settings.bg_style, settings.bg_blur);
        settings
    }
    pub fn format(mut self) -> String {
        let values: Vec<bool> = self.fields().iter().map(|v| **v).collect();
        let hotkey_str = self
            .minimal_hotkey
            .map(|h| h.format_config())
            .unwrap_or_else(|| "none".into());
        KEYS.iter()
            .zip(values)
            .map(|(k, v)| format!("{k}={}\n", v as u8))
            .collect::<String>()
            + &format!(
                "focus_minutes={}\nshort_minutes={}\nlong_minutes={}\nbg_style={}\nbg_opacity={}\nbg_blur={}\nbg_pos={}\nnotch_style={}\nmonitor={}\nminimal_hotkey={}\n",
                self.pomo_minutes[0],
                self.pomo_minutes[1],
                self.pomo_minutes[2],
                self.bg_style,
                self.bg_opacity,
                self.bg_blur,
                self.bg_pos,
                self.notch_style,
                self.monitor,
                hotkey_str
            )
    }
    pub fn load() -> Self {
        crate::tasks::data_path("settings.txt")
            .and_then(|p| crate::diagnostics::read_text(p))
            .map(|src| Self::parse(&src))
            .unwrap_or_default()
    }
    pub fn save(self) {
        crate::tasks::write_data_async("settings.txt", self.format());
    }
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        key: Handle,
        subkey: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> i32;
    fn RegSetKeyValueW(
        key: Handle,
        subkey: *const u16,
        value: *const u16,
        kind: u32,
        data: *const c_void,
        size: u32,
    ) -> i32;
    fn RegDeleteKeyValueW(key: Handle, subkey: *const u16, value: *const u16) -> i32;
}
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
pub(crate) const UNINSTALL_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\kexlyu24.Wisp_is1";
fn current_user() -> Handle {
    (0x80000001u32 as i32) as isize as Handle
}

fn read_hkcu_string(subkey: &str, value_name: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = (buffer.len() * 2) as u32;
    let ok = unsafe {
        RegGetValueW(
            current_user(),
            wide(subkey).as_ptr(),
            wide(value_name).as_ptr(),
            0x2,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        ) == 0
    };
    if !ok {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]))
}

/// The command line Windows runs at sign-in: this executable, quoted.
fn launch_command() -> Option<String> {
    Some(format!("\"{}\"", std::env::current_exe().ok()?.display()))
}

/// True when the Run value exists and points at this executable.
pub fn starts_with_windows() -> bool {
    let Some(value) = read_hkcu_string(RUN, "Wisp") else {
        return false;
    };
    launch_command().is_some_and(|cmd| value.eq_ignore_ascii_case(&cmd))
}

fn normalize_dir_key(path: &str) -> String {
    let mut s = path.trim().replace('/', "\\");
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest.to_string();
    }
    while s.ends_with('\\') {
        s.pop();
    }
    s.to_lowercase()
}

pub(crate) fn install_location_matches_exe(install_loc: &str, exe_path: &std::path::Path) -> bool {
    let loc = normalize_dir_key(install_loc);
    if loc.is_empty() {
        return false;
    }
    let exe = exe_path.to_string_lossy().replace('/', "\\");
    let Some((parent, _)) = exe.rsplit_once('\\') else {
        return false;
    };
    let parent_key = normalize_dir_key(parent);
    !parent_key.is_empty() && parent_key == loc
}

pub(crate) fn should_sync_display_version(
    install_loc: &str,
    exe_path: &std::path::Path,
    current_display: Option<&str>,
    target_version: &str,
) -> bool {
    !target_version.is_empty()
        && install_location_matches_exe(install_loc, exe_path)
        && current_display != Some(target_version)
}

/// Keeps Windows "Installed apps" `DisplayVersion` in sync after in-app updates when running from
/// an Inno Setup install directory. No-op for portable copies or dev builds.
pub fn sync_installed_version() {
    let Some(install_loc) = read_hkcu_string(UNINSTALL_SUBKEY, "InstallLocation") else {
        return;
    };
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let current_display = read_hkcu_string(UNINSTALL_SUBKEY, "DisplayVersion");
    let target = env!("CARGO_PKG_VERSION");
    if !should_sync_display_version(&install_loc, &exe, current_display.as_deref(), target) {
        return;
    }
    let data = wide(target);
    unsafe {
        RegSetKeyValueW(
            current_user(),
            wide(UNINSTALL_SUBKEY).as_ptr(),
            wide("DisplayVersion").as_ptr(),
            1,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        );
    }
}

pub fn set_start_with_windows(on: bool) {
    unsafe {
        if on {
            let Some(cmd) = launch_command() else { return };
            let data = wide(&cmd);
            RegSetKeyValueW(
                current_user(),
                wide(RUN).as_ptr(),
                wide("Wisp").as_ptr(),
                1,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            );
        } else {
            RegDeleteKeyValueW(current_user(), wide(RUN).as_ptr(), wide("Wisp").as_ptr());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_defaults() {
        let custom = Settings {
            notifications: false,
            open_on_hover: true,
            collapsed_lyrics: false,
            clock_24h: false,
            follow_windows_animations: true,
            minimal_mode: true,
            minimal_when_covering: false,
            pomo_minutes: [50, 10, 20],
            bg_style: 1,
            bg_opacity: 70,
            bg_blur: 20,
            bg_pos: 1,
            notch_style: 1,
            monitor: 2,
            minimal_hotkey: Some(Hotkey {
                mods: MOD_ALT | MOD_SHIFT,
                vk: b'K' as u32,
            }),
        };
        assert_eq!(Settings::parse(&custom.format()), custom);
        assert_eq!(Settings::parse(""), Settings::default());
        let partial = Settings::parse(
            "open_on_hover=0\nbogus=1\nclock_24h=maybe\nbg_style=2\nbg_opacity=90\nbg_blur=12\nbg_pos=2\n",
        );
        assert!(!partial.open_on_hover && partial.notifications && partial.clock_24h);
        assert!(!partial.follow_windows_animations);
        assert_eq!(partial.bg_style, 2);
        assert_eq!(partial.bg_opacity, 90);
        assert_eq!(partial.bg_blur, 12);
        assert_eq!(partial.bg_pos, 2);
        let img_style = Settings::parse("bg_style=4\nbg_blur=0\n");
        assert_eq!(img_style.bg_style, 4);
        assert_eq!(img_style.bg_blur, 0);
        // Frost/Aura/Slate enforce a minimum 1 px blur even when legacy settings saved bg_blur=0.
        for glass_style in 0..=2 {
            let parsed = Settings::parse(&format!("bg_style={glass_style}\nbg_blur=0\n"));
            assert_eq!(parsed.bg_style, glass_style);
            assert_eq!(parsed.bg_blur, 1);
            assert_eq!(min_blur_for_style(glass_style), 1);
            assert_eq!(effective_bg_blur(glass_style, 0), 1);
            assert_eq!(effective_bg_blur(glass_style, 35), 30);
        }
        assert_eq!(min_blur_for_style(4), 0);
        assert_eq!(effective_bg_blur(4, 0), 0);
        // Verify obsolete player setting from earlier versions is ignored safely
        let migrated = Settings::parse("player=spotifast\nnotifications=0\n");
        assert!(!migrated.notifications);
        assert!(!custom.format().contains("player="));
    }

    #[test]
    fn settings_all_seven_toggle_defaults_and_parse_isolation() {
        let def = Settings::default();
        assert!(def.notifications);
        assert!(def.open_on_hover);
        assert!(def.collapsed_lyrics);
        assert!(def.clock_24h);
        assert!(!def.follow_windows_animations);
        assert!(!def.minimal_mode);
        assert!(def.minimal_when_covering);

        for (key, inverted_line) in [
            ("notifications", "notifications=0\n"),
            ("open_on_hover", "open_on_hover=0\n"),
            ("collapsed_lyrics", "collapsed_lyrics=0\n"),
            ("clock_24h", "clock_24h=0\n"),
            ("follow_windows_animations", "follow_windows_animations=1\n"),
            ("minimal_mode", "minimal_mode=1\n"),
            ("minimal_when_covering", "minimal_when_covering=0\n"),
        ] {
            let s = Settings::parse(inverted_line);
            match key {
                "notifications" => assert!(!s.notifications),
                "open_on_hover" => assert!(!s.open_on_hover),
                "collapsed_lyrics" => assert!(!s.collapsed_lyrics),
                "clock_24h" => assert!(!s.clock_24h),
                "follow_windows_animations" => assert!(s.follow_windows_animations),
                "minimal_mode" => assert!(s.minimal_mode),
                "minimal_when_covering" => assert!(!s.minimal_when_covering),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn liquid_glass_style_round_trips_without_renumbering() {
        assert_eq!(Settings::default().bg_style, 3);
        for id in 0..=5 {
            let parsed = Settings::parse(&format!("bg_style={id}\nbg_blur=0\n"));
            assert_eq!(parsed.bg_style, id);
            assert_eq!(Settings::parse(&parsed.format()).bg_style, id);
        }
        assert_eq!(Settings::parse("bg_style=6\n").bg_style, 3);
        assert_eq!(Settings::parse("bg_style=5\nbg_blur=0\n").bg_blur, 1);
    }

    #[test]
    fn notch_style_roundtrip_and_invalid_fallback() {
        assert_eq!(Settings::default().notch_style, 0);
        let mut s = Settings::default();
        s.notch_style = 1;
        let formatted = s.format();
        assert!(formatted.contains("notch_style=1\n"));
        assert_eq!(Settings::parse(&formatted).notch_style, 1);
        assert_eq!(Settings::parse("notch_style=99\n").notch_style, 0);
        assert_eq!(Settings::parse("notch_style=abc\n").notch_style, 0);
    }

    #[test]
    fn settings_minimal_hotkey_round_trip_none_and_default() {
        assert_eq!(
            Settings::default().minimal_hotkey,
            Some(DEFAULT_MINIMAL_HOTKEY)
        );
        assert_eq!(
            Settings::parse("").minimal_hotkey,
            Some(DEFAULT_MINIMAL_HOTKEY)
        );
        assert_eq!(
            Settings::parse("minimal_hotkey=none\n").minimal_hotkey,
            None
        );

        let cleared = Settings {
            minimal_hotkey: None,
            ..Settings::default()
        };
        let formatted_none = cleared.format();
        assert!(formatted_none.contains("minimal_hotkey=none\n"));
        assert_eq!(Settings::parse(&formatted_none).minimal_hotkey, None);

        // Manual minimal_mode defaults to false and persists independently of minimal_when_covering.
        assert!(!Settings::default().minimal_mode);
        assert!(Settings::default().minimal_when_covering);
        let manual_only = Settings::parse("minimal_mode=1\nminimal_when_covering=0\n");
        assert!(manual_only.minimal_mode);
        assert!(!manual_only.minimal_when_covering);
        let manual_rt = Settings::parse(&manual_only.format());
        assert_eq!(manual_rt, manual_only);

        let combo = Hotkey {
            mods: MOD_CONTROL | MOD_ALT | MOD_SHIFT,
            vk: 0x20,
        };
        assert_eq!(combo.format_config(), "ctrl+alt+shift+space");
        assert_eq!(combo.display_label(), "Ctrl+Alt+Shift+Space");
        assert_eq!(
            Hotkey::parse("ALT+CTRL+M"),
            Some(Some(DEFAULT_MINIMAL_HOTKEY))
        );

        let custom = Settings {
            minimal_hotkey: Some(combo),
            ..Settings::default()
        };
        assert_eq!(
            Settings::parse(&custom.format()).minimal_hotkey,
            Some(combo)
        );

        for bad in [
            "minimal_hotkey=m\n",
            "minimal_hotkey=shift+m\n",
            "minimal_hotkey=alt+f4\n",
            "minimal_hotkey=ctrl+alt+bogus\n",
        ] {
            assert_eq!(
                Settings::parse(bad).minimal_hotkey,
                Some(DEFAULT_MINIMAL_HOTKEY),
                "bad input {bad:?} should fall back to default"
            );
        }
    }

    #[test]
    fn hotkey_recording_accepts_valid_and_rejects_unsafe_chords() {
        for vk in [
            0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5,
        ] {
            assert_eq!(
                classify_record_key(MOD_CONTROL, vk),
                RecordKeyResult::IgnoreModifierOnly
            );
        }
        assert_eq!(classify_record_key(0, 0x1B), RecordKeyResult::Cancel);
        assert_eq!(
            classify_record_key(MOD_SHIFT, 0x1B),
            RecordKeyResult::Cancel
        );
        assert_eq!(classify_record_key(0, 0x08), RecordKeyResult::Clear);
        assert_eq!(classify_record_key(0, 0x2E), RecordKeyResult::Clear);
        assert_eq!(
            classify_record_key(MOD_CONTROL | MOD_ALT, 0x2E),
            RecordKeyResult::Invalid
        );
        assert_eq!(classify_record_key(MOD_ALT, 0x73), RecordKeyResult::Invalid);
        assert_eq!(
            classify_record_key(MOD_CONTROL | MOD_ALT, 0x73),
            RecordKeyResult::Accept(Hotkey {
                mods: MOD_CONTROL | MOD_ALT,
                vk: 0x73,
            })
        );
        assert_eq!(
            classify_record_key(0, b'M' as u32),
            RecordKeyResult::Invalid
        );
        assert_eq!(
            classify_record_key(MOD_SHIFT, b'M' as u32),
            RecordKeyResult::Invalid
        );
        assert_eq!(
            classify_record_key(MOD_WIN | MOD_CONTROL, b'M' as u32),
            RecordKeyResult::Invalid
        );
        assert_eq!(Hotkey::validate(MOD_WIN | MOD_CONTROL, b'M' as u32), None);

        let valid_cases = [
            (
                MOD_CONTROL | MOD_ALT,
                b'M' as u32,
                "ctrl+alt+m",
                "Ctrl+Alt+M",
            ),
            (MOD_ALT, 0x20, "alt+space", "Alt+Space"),
            (MOD_CONTROL, b'1' as u32, "ctrl+1", "Ctrl+1"),
            (
                MOD_CONTROL | MOD_SHIFT,
                0x78,
                "ctrl+shift+f9",
                "Ctrl+Shift+F9",
            ),
            (MOD_ALT, 0xBD, "alt+-", "Alt+-"),
            (MOD_ALT, 0xBB, "alt+=", "Alt+="),
            (MOD_ALT, 0xDB, "alt+[", "Alt+["),
            (MOD_ALT, 0xDD, "alt+]", "Alt+]"),
            (MOD_ALT, 0xDC, "alt+\\", "Alt+\\"),
            (MOD_ALT, 0xBA, "alt+;", "Alt+;"),
            (MOD_ALT, 0xDE, "alt+'", "Alt+'"),
            (MOD_ALT, 0xBC, "alt+,", "Alt+,"),
            (MOD_ALT, 0xBE, "alt+.", "Alt+."),
            (MOD_ALT, 0xBF, "alt+/", "Alt+/"),
            (MOD_ALT, 0xC0, "alt+`", "Alt+`"),
        ];
        for (mods, vk, cfg, label) in valid_cases {
            let expected = Hotkey { mods, vk };
            assert_eq!(
                classify_record_key(mods, vk),
                RecordKeyResult::Accept(expected)
            );
            assert_eq!(expected.format_config(), cfg);
            assert_eq!(expected.display_label(), label);
            assert_eq!(Hotkey::parse(cfg), Some(Some(expected)));
        }
    }

    #[test]
    fn install_location_matching_handles_slashes_case_prefix_and_siblings() {
        use std::path::Path;
        assert!(install_location_matches_exe(
            r"C:\Users\Alex\AppData\Local\Wisp\",
            Path::new(r"c:\users\alex\appdata\local\wisp\wisp.exe"),
        ));
        assert!(install_location_matches_exe(
            r"C:\Users\Alex\AppData\Local\Wisp\",
            Path::new(r"\\?\C:\Users\Alex\AppData\Local\Wisp\wisp.exe"),
        ));
        assert!(install_location_matches_exe(
            r"C:\Users\Alex\AppData\Local\Wisp",
            Path::new(r"C:\Users\Alex\AppData\Local\Wisp\wisp.exe"),
        ));
        assert!(!install_location_matches_exe(
            r"C:\Users\Alex\AppData\Local\Wisp\",
            Path::new(r"C:\Users\Alex\AppData\Local\Wisp-portable\wisp.exe"),
        ));
        assert!(!install_location_matches_exe(
            r"C:\Users\Alex\AppData\Local\Wisp\",
            Path::new(r"C:\Users\Alex\AppData\Local\Wisp\sub\wisp.exe"),
        ));
        assert!(!install_location_matches_exe(
            "",
            Path::new(r"C:\Users\Alex\AppData\Local\Wisp\wisp.exe"),
        ));
    }

    #[test]
    fn sync_display_version_predicate_handles_hotfix_and_noop() {
        use std::path::Path;
        let loc = r"C:\Users\Alex\AppData\Local\Wisp\";
        let exe = Path::new(r"C:\Users\Alex\AppData\Local\Wisp\wisp.exe");
        assert!(should_sync_display_version(
            loc,
            exe,
            Some("0.3.0"),
            "0.3.1"
        ));
        assert!(should_sync_display_version(loc, exe, None, "0.3.1"));
        assert!(!should_sync_display_version(
            loc,
            exe,
            Some("0.3.1"),
            "0.3.1"
        ));
        assert!(!should_sync_display_version(
            loc,
            exe,
            Some("0.3.1+hf"),
            "0.3.1+hf"
        ));
        assert!(should_sync_display_version(
            loc,
            exe,
            Some("0.3.1"),
            "0.3.1+hf"
        ));
        assert!(!should_sync_display_version(
            loc,
            Path::new(r"D:\Portable\Wisp\wisp.exe"),
            Some("0.3.0"),
            "0.3.1",
        ));
    }
}
