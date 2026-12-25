use std::{
    collections::HashMap,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Mutex,
    },
    thread,
    time::Duration,
};
use windows::{Media::Control::*, Storage::Streams::DataReader};

#[derive(Default)]
pub struct Media {
    pub title: String,
    pub album: String,
    pub artist: String,
    pub playing: bool,
    pub artwork: Option<Vec<u32>>,
    /// Position in seconds at the moment of sampling, extrapolated from the session's last update.
    pub pos_secs: f64,
    pub duration: i64,
    /// Which player the session belongs to: "spotify", "applemusic", "spotifast", "rustify", "soundcloud", "chrome" or "msedge" (empty when idle).
    pub app: String,
    /// Whether lyrics lookup is allowed for this session (always true for desktop players;
    /// for browsers, true when a visible window matches YouTube or an allowlisted web music site).
    pub lyrics_allowed: bool,
}

pub const IDLE_TITLE: &str = "Not playing";
pub const IDLE_ARTIST: &str = "Play music on Spotify, Apple Music or Spotifast";

/// Supported players, matched against the session's app id (and, for volume, the process name).
pub fn app_key(id: &str) -> Option<&'static str> {
    let id = id.to_lowercase();
    if id.contains("spotifast") {
        Some("spotifast")
    } else if id.contains("spotify") {
        Some("spotify")
    } else if id.contains("rustify") {
        // Rustify's id is its exe name, version included: "Rustify-0.1.8-windows-x86_64.exe".
        Some("rustify")
    } else if id.contains("applemusic") {
        Some("applemusic")
    } else if id.contains("soundcloud") {
        Some("soundcloud")
    } else if id.contains("chrome") {
        Some("chrome")
    } else if id.contains("msedge") || id.contains("microsoft.edge") || id.contains("edge.exe") {
        Some("msedge")
    } else {
        None
    }
}

fn default_media() -> Media {
    Media {
        title: IDLE_TITLE.into(),
        artist: IDLE_ARTIST.into(),
        ..Default::default()
    }
}

const ALLOWED_BRANDS: &[&str] = &[
    "youtube",
    "youtube music",
    "spotify",
    "soundcloud",
    "apple music",
    "deezer",
    "tidal",
    "bandcamp",
    "amazon music",
    "qobuz",
    "audiomack",
    "mixcloud",
    "pandora",
    "joox",
    "netease cloud music",
    "网易云音乐",
    "anghami",
    "napster",
];

const STANDALONE_PLAYER_TITLES: &[&str] = &[
    "youtube music",
    "spotify",
    "spotify – web player",
    "spotify - web player",
    "apple music",
    "soundcloud",
    "deezer",
    "tidal",
    "amazon music",
    "qobuz",
    "pandora",
    "audiomack",
    "mixcloud",
    "joox",
    "netease cloud music",
    "网易云音乐",
    "anghami",
    "napster",
];

const NON_MUSIC_SITES: &[&str] = &[
    "facebook",
    "instagram",
    "tiktok",
    "twitch",
    "netflix",
    "reddit",
    "x",
    "twitter",
];

fn normalize_window_text(s: &str) -> String {
    s.replace(['\u{200b}', '\u{fe0e}', '\u{fe0f}', '\u{feff}'], "")
        .replace(['\u{2018}', '\u{2019}'], "'")
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_edge_profile_segment(seg_norm: &str) -> bool {
    matches!(seg_norm, "personal" | "work" | "guest" | "inprivate")
        || seg_norm
            .strip_prefix("profile ")
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

/// Strips trailing browser/profile suffixes from Chrome and Edge window titles without
/// altering non-profile site suffixes (e.g. " - YouTube").
pub fn strip_browser_suffix(window_title: &str) -> &str {
    let trimmed = window_title.trim();
    let Some((before_browser, browser_seg)) = trimmed.rsplit_once(" - ") else {
        return trimmed;
    };
    let browser_norm = normalize_window_text(browser_seg);
    if browser_norm == "google chrome" {
        return before_browser.trim_end();
    }
    if browser_norm == "microsoft edge" {
        let rest = before_browser.trim_end();
        if let Some((before_profile, profile_seg)) = rest.rsplit_once(" - ") {
            if is_edge_profile_segment(&normalize_window_text(profile_seg)) {
                return before_profile.trim_end();
            }
        }
        return rest;
    }
    trimmed
}

fn strip_sep_suffix<'a>(s: &'a str, sep: &str, tail: &str) -> Option<&'a str> {
    s.strip_suffix(tail)?
        .strip_suffix(' ')?
        .strip_suffix(sep)?
        .strip_suffix(' ')
}

fn strip_on_suffix<'a>(s: &'a str, tail: &str) -> Option<&'a str> {
    s.strip_suffix(tail)?.strip_suffix(" on ")
}

fn ends_with_space_tail(s: &str, tail: &str) -> bool {
    s.strip_suffix(tail).is_some_and(|rest| rest.ends_with(' '))
}

fn matches_brand_title(base: &str, brand: &str) -> bool {
    base == brand
        || strip_on_suffix(base, brand).is_some()
        || ["-", "–", "—", "|", "·", "•"]
            .iter()
            .any(|sep| strip_sep_suffix(base, sep, brand).is_some())
}

fn is_allowlisted_brand_title(page_norm: &str) -> bool {
    let base = strip_notification_count(page_norm);
    if is_standalone_player_title(base) {
        return true;
    }
    ALLOWED_BRANDS
        .iter()
        .any(|brand| matches_brand_title(base, brand))
}

/// True for dedicated web music platforms (SoundCloud, Spotify, YouTube Music, etc. — excluding
/// generic YouTube) whose hub/profile/playlist pages can play a track in a persistent bottom bar
/// without showing that track's title in the page `<title>`.
fn is_dedicated_music_brand_title(page_norm: &str) -> bool {
    let base = strip_notification_count(page_norm);
    if is_standalone_player_title(base) {
        return true;
    }
    ALLOWED_BRANDS
        .iter()
        .filter(|&&brand| brand != "youtube")
        .any(|brand| matches_brand_title(base, brand))
}

fn is_standalone_player_title(page_norm: &str) -> bool {
    STANDALONE_PLAYER_TITLES.contains(&strip_notification_count(page_norm))
}

fn strip_notification_count(s: &str) -> &str {
    if let Some(rest) = s.strip_prefix('(') {
        if let Some((badge, after)) = rest.split_once(") ") {
            let digits = badge.strip_suffix('+').unwrap_or(badge);
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                return after.trim_start();
            }
        }
    }
    s
}

fn is_subreddit_prefix(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("r/") else {
        return false;
    };
    let sub_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    if sub_len < 2 {
        return false;
    }
    matches!(
        rest.as_bytes().get(sub_len).copied(),
        None | Some(b' ' | b':' | b'-' | b'|' | b'/')
    )
}

fn has_explicit_non_music_site(page_norm: &str) -> bool {
    if is_allowlisted_brand_title(page_norm) {
        return false;
    }
    let base = strip_notification_count(page_norm);
    if NON_MUSIC_SITES.contains(&base)
        || matches!(
            base,
            "tiktok - make your day"
                | "tiktok live"
                | "instagram • reels"
                | "facebook watch"
                | "reddit - dive into anything"
                | "reddit - the heart of the internet"
                | "facebook - log in or sign up"
                | "log into facebook"
                | "log in to facebook"
        )
    {
        return true;
    }
    if page_norm.ends_with(" • instagram photos and videos") {
        return true;
    }
    if ["tiktok live", "facebook watch"].iter().any(|label| {
        ["-", "–", "—", "|", "·", "•", "/"]
            .iter()
            .any(|sep| strip_sep_suffix(page_norm, sep, label).is_some())
            || strip_on_suffix(page_norm, label).is_some()
    }) {
        return true;
    }
    NON_MUSIC_SITES.iter().any(|site| {
        let seps: &[&str] = if *site == "x" {
            &["-", "–", "—", "|", "/"]
        } else {
            &["-", "–", "—", "|", "·", "•", "/"]
        };
        seps.iter()
            .any(|sep| strip_sep_suffix(page_norm, sep, site).is_some())
            || strip_on_suffix(page_norm, site).is_some()
            || (*site != "x" && *site != "twitter" && ends_with_space_tail(page_norm, site))
    })
}

fn is_non_music_site_title(page_norm: &str) -> bool {
    if is_allowlisted_brand_title(page_norm) {
        return false;
    }
    if has_explicit_non_music_site(page_norm) {
        return true;
    }
    let base = strip_notification_count(page_norm);
    if is_subreddit_prefix(base)
        || base
            .strip_prefix("reddit ")
            .is_some_and(is_subreddit_prefix)
    {
        return true;
    }
    if ["facebook watch", "tiktok live"].iter().any(|prefix| {
        base.strip_prefix(prefix).is_some_and(|rest| {
            rest.starts_with(" - ")
                || rest.starts_with(" – ")
                || rest.starts_with(" — ")
                || rest.starts_with(" | ")
                || rest.starts_with(" • ")
                || rest.starts_with(" · ")
                || rest.starts_with(": ")
                || rest.starts_with(' ')
        })
    }) {
        return true;
    }
    // Leading site prefixes (e.g. "TikTok - Make Your Day", "Reddit - ...", "Facebook - ...")
    if NON_MUSIC_SITES
        .iter()
        .filter(|&&site| site != "x")
        .any(|site| {
            base.strip_prefix(site).is_some_and(|rest| {
                [" - ", " – ", " — ", " | ", " • ", " · ", ": "]
                    .iter()
                    .any(|sep| rest.starts_with(sep))
            })
        })
    {
        return true;
    }
    // Middle platform markers (e.g. "Creator (@creator) • Instagram photos and videos", "User on X: ...")
    [
        " • instagram ",
        " on instagram:",
        " on tiktok:",
        " on facebook:",
        " on reddit:",
        " on x:",
        " on twitter:",
        " : r/",
        " - r/",
        " | r/",
        " • r/",
        " reddit r/",
        " | tiktok ",
        " | facebook ",
        " | instagram ",
        " | reddit ",
        " | twitch ",
        " | netflix ",
        " - tiktok ",
        " - facebook ",
        " - instagram ",
        " - reddit ",
        " - twitch ",
        " - netflix ",
    ]
    .iter()
    .any(|marker| page_norm.contains(marker))
}

fn strip_platform_for_correlation(page_norm: &str) -> &str {
    if is_standalone_player_title(page_norm) {
        return "";
    }
    let base = strip_notification_count(page_norm);
    if ALLOWED_BRANDS.contains(&base)
        || NON_MUSIC_SITES.contains(&base)
        || matches!(
            base,
            "tiktok - make your day"
                | "tiktok live"
                | "instagram • reels"
                | "facebook watch"
                | "reddit - dive into anything"
                | "reddit - the heart of the internet"
                | "facebook - log in or sign up"
                | "log into facebook"
                | "log in to facebook"
        )
    {
        return "";
    }
    if let Some(stem) = page_norm.strip_suffix(" • instagram photos and videos") {
        return stem.trim_end();
    }
    // Longest-first order avoids stripping only "music" from "youtube music", etc.
    const PLATFORM_SUFFIXES: &[&str] = &[
        "netease cloud music",
        "facebook watch",
        "youtube music",
        "amazon music",
        "apple music",
        "tiktok live",
        "soundcloud",
        "instagram",
        "audiomack",
        "facebook",
        "bandcamp",
        "mixcloud",
        "napster",
        "pandora",
        "anghami",
        "spotify",
        "twitter",
        "youtube",
        "netflix",
        "tiktok",
        "twitch",
        "reddit",
        "deezer",
        "网易云音乐",
        "tidal",
        "qobuz",
        "joox",
        "x",
    ];
    for brand in PLATFORM_SUFFIXES {
        for sep in ["-", "–", "—", "|", "·", "•", "/"] {
            if let Some(stem) = strip_sep_suffix(page_norm, sep, brand) {
                return stem.trim_end();
            }
        }
        if let Some(stem) = strip_on_suffix(page_norm, brand) {
            return stem.trim_end();
        }
    }
    page_norm
}

fn matches_playing_pattern(page_norm: &str, title_norm: &str, artist_norm: &str) -> bool {
    if title_norm.is_empty() || artist_norm.is_empty() || has_explicit_non_music_site(page_norm) {
        return false;
    }
    let candidates = [page_norm, strip_notification_count(page_norm)];
    for cand in candidates {
        for sep in [" • ", " · "] {
            if let Some(rest) = cand
                .strip_prefix(title_norm)
                .and_then(|s| s.strip_prefix(sep))
                .and_then(|s| s.strip_prefix(artist_norm))
            {
                if rest.is_empty()
                    || rest.starts_with(", ")
                    || rest.starts_with(" & ")
                    || rest.starts_with(" feat")
                    || rest.starts_with(" ft.")
                {
                    return true;
                }
            }
        }
        if let Some(rest) = cand
            .strip_prefix("▶ ")
            .and_then(|s| s.strip_prefix(title_norm))
            .and_then(|s| s.strip_prefix(" by "))
            .and_then(|s| s.strip_prefix(artist_norm))
        {
            if rest.is_empty() || rest.chars().next().is_some_and(|c| !c.is_alphanumeric()) {
                return true;
            }
        }
        if let Some(rest) = cand
            .strip_prefix(title_norm)
            .and_then(|s| s.strip_prefix(" by "))
            .and_then(|s| s.strip_prefix(artist_norm))
        {
            if rest.is_empty() || rest.starts_with(" | ") || rest.starts_with(" - ") {
                return true;
            }
        }
        if let Some(rest) = cand
            .strip_prefix("▶ ")
            .and_then(|s| s.strip_prefix(title_norm))
        {
            if (rest.is_empty() || rest.chars().next().is_some_and(|c| !c.is_alphanumeric()))
                && contains_word_bounded(rest, artist_norm)
            {
                return true;
            }
        }
    }
    false
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF
    )
}

fn is_non_cjk_alnum(c: char) -> bool {
    c.is_alphanumeric() && !is_cjk(c)
}

fn is_left_word_boundary(prefix: &str, first_needle: Option<char>) -> bool {
    if first_needle.is_some_and(is_cjk) {
        return true;
    }
    let mut rev = prefix.chars().rev();
    let Some(prev) = rev.next() else {
        return true;
    };
    if is_non_cjk_alnum(prev) {
        return false;
    }
    if prev == '\''
        && first_needle.is_some_and(is_non_cjk_alnum)
        && rev.next().is_some_and(is_non_cjk_alnum)
    {
        return false;
    }
    true
}

fn is_right_word_boundary(suffix: &str, last_needle: Option<char>) -> bool {
    if last_needle.is_some_and(is_cjk) {
        return true;
    }
    let mut chars = suffix.chars();
    let Some(next) = chars.next() else {
        return true;
    };
    if is_non_cjk_alnum(next) {
        return false;
    }
    if next == '\''
        && last_needle.is_some_and(is_non_cjk_alnum)
        && chars.next().is_some_and(is_non_cjk_alnum)
    {
        return false;
    }
    true
}

fn contains_word_bounded(haystack: &str, needle: &str) -> bool {
    let first_needle = needle.chars().next();
    let last_needle = needle.chars().next_back();
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(needle) {
        let start = from + pos;
        let end = start + needle.len();
        if is_left_word_boundary(&haystack[..start], first_needle)
            && is_right_word_boundary(&haystack[end..], last_needle)
        {
            return true;
        }
        from = start + haystack[start..].chars().next().map_or(1, |c| c.len_utf8());
    }
    false
}

fn contains_left_bounded(haystack: &str, needle: &str) -> bool {
    let first_needle = needle.chars().next();
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(needle) {
        let start = from + pos;
        if is_left_word_boundary(&haystack[..start], first_needle) {
            return true;
        }
        from = start + haystack[start..].chars().next().map_or(1, |c| c.len_utf8());
    }
    false
}

fn correlates_with_track(content_norm: &str, title_norm: &str) -> bool {
    if content_norm.is_empty() || title_norm.is_empty() {
        return false;
    }
    if contains_word_bounded(content_norm, title_norm) {
        return true;
    }
    let char_count = title_norm.chars().count();
    if char_count >= 18 {
        let prefix: String = title_norm.chars().take(18).collect();
        return contains_left_bounded(content_norm, &prefix);
    }
    false
}

/// Returns true if visible browser window titles confirm the current SMTC track is playing
/// on YouTube or an allowlisted web music platform.
pub fn browser_lyrics_allowed(title: &str, artist: &str, window_titles: &[String]) -> bool {
    let title_norm = normalize_window_text(title);
    let artist_norm = normalize_window_text(artist);
    let pages: Vec<String> = window_titles
        .iter()
        .map(|w| normalize_window_text(strip_browser_suffix(w)))
        .filter(|p| !p.is_empty())
        .collect();
    if pages.is_empty() {
        return false;
    }

    // Reject immediately if any open non-music site window correlates with the current track,
    // so an unrelated open YouTube/music tab cannot override it.
    for page in &pages {
        if !matches_playing_pattern(page, &title_norm, &artist_norm)
            && is_non_music_site_title(page)
        {
            let content = strip_platform_for_correlation(page);
            if correlates_with_track(content, &title_norm) {
                return false;
            }
        }
    }

    let mut matched_any_correlated = false;
    for page in &pages {
        let content = strip_platform_for_correlation(page);
        let playing_match = matches_playing_pattern(page, &title_norm, &artist_norm);
        if correlates_with_track(content, &title_norm) || playing_match {
            matched_any_correlated = true;
            if is_allowlisted_brand_title(page) || playing_match {
                return true;
            }
        }
    }
    if matched_any_correlated {
        return false;
    }

    let has_music_player = pages
        .iter()
        .any(|p| is_standalone_player_title(p) || is_dedicated_music_brand_title(p));
    let has_non_music_site = pages.iter().any(|p| is_non_music_site_title(p));
    has_music_player && !has_non_music_site
}

/// Allows an already-verified browser music session to continue across automatic track changes
/// while the music tab is in the background, provided no visible window is a social/non-music site
/// and no non-allowlisted window correlates with the new track.
fn can_continue_background_music(title: &str, window_titles: &[String]) -> bool {
    let title_norm = normalize_window_text(title);
    let pages: Vec<String> = window_titles
        .iter()
        .map(|w| normalize_window_text(strip_browser_suffix(w)))
        .filter(|p| !p.is_empty())
        .collect();
    if pages.is_empty() || pages.iter().any(|p| is_non_music_site_title(p)) {
        return false;
    }
    !pages.iter().any(|p| {
        !is_allowlisted_brand_title(p)
            && correlates_with_track(strip_platform_for_correlation(p), &title_norm)
    })
}

/// Evaluates whether lyrics lookup is allowed for `(app, title, artist)`, keeping a sticky
/// positive decision per browser track (and carrying verified sessions across background track
/// changes on neutral non-social tabs) while re-checking disallowed tracks on subsequent polls.
pub fn lyrics_allowed_for(
    app: &str,
    title: &str,
    artist: &str,
    sticky_key: &mut Option<String>,
    window_titles: impl FnOnce() -> Vec<String>,
) -> bool {
    if title.is_empty() || title == IDLE_TITLE {
        *sticky_key = None;
        return false;
    }
    if is_desktop_app(app) {
        *sticky_key = None;
        return true;
    }
    if !matches!(app, "chrome" | "msedge") {
        *sticky_key = None;
        return false;
    }
    let track_key = format!("{app}\0{title}\0{artist}");
    if sticky_key.as_deref() == Some(track_key.as_str()) {
        return true;
    }
    let titles = window_titles();
    let app_prefix = format!("{app}\0");
    let same_browser_session = sticky_key
        .as_deref()
        .is_some_and(|prev| prev.starts_with(&app_prefix));
    let allowed = browser_lyrics_allowed(title, artist, &titles)
        || (same_browser_session && can_continue_background_music(title, &titles));
    if allowed {
        *sticky_key = Some(track_key);
    } else {
        *sticky_key = None;
    }
    allowed
}

fn browser_window_titles(app: &str) -> Vec<String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible,
    };

    let target_exe = match app {
        "chrome" => "chrome.exe",
        "msedge" => "msedge.exe",
        _ => return Vec::new(),
    };
    let mut titles = Vec::new();
    let mut pid_match: HashMap<u32, bool> = HashMap::new();
    unsafe {
        let mut curr =
            FindWindowExW(HWND::default(), HWND::default(), None, None).unwrap_or_default();
        while !curr.is_invalid() {
            if IsWindowVisible(curr).as_bool() {
                let len = GetWindowTextLengthW(curr);
                if len > 0 {
                    let mut pid = 0;
                    let _ = GetWindowThreadProcessId(curr, Some(&mut pid));
                    let matches = pid != 0
                        && *pid_match.entry(pid).or_insert_with(|| {
                            crate::volume::process_name(pid).eq_ignore_ascii_case(target_exe)
                        });
                    if matches {
                        let mut buf = vec![0u16; len as usize + 1];
                        let copied = GetWindowTextW(curr, &mut buf);
                        if copied > 0 {
                            let text = String::from_utf16_lossy(&buf[..copied as usize]);
                            if !text.trim().is_empty() {
                                titles.push(text);
                            }
                        }
                    }
                }
            }
            curr = FindWindowExW(HWND::default(), curr, None, None).unwrap_or_default();
        }
    }
    titles
}

/// Current UTC time as a Windows DateTime (100 ns ticks since 1601).
fn filetime_now() -> i64 {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (unix.as_nanos() / 100) as i64 + 116_444_736_000_000_000
}

/// App id of the session on screen, so the transport buttons control that same player.
static FOLLOWED: Mutex<String> = Mutex::new(String::new());

/// Helper to classify desktop players vs browser sessions.
fn is_desktop(c: &Candidate) -> bool {
    app_key(&c.app_id).is_some_and(is_desktop_app)
}

fn is_desktop_app(app: &str) -> bool {
    matches!(
        app,
        "spotify" | "spotifast" | "rustify" | "applemusic" | "soundcloud"
    )
}

/// A media session as seen when choosing which one to show.
pub struct Candidate {
    pub app_id: String,
    pub playing: bool,
    /// Windows' current session: the one its media overlay shows, i.e. the one used last.
    pub current: bool,
}

/// Which session to show when several players are open.
/// Deterministic automatic selection:
/// 1. Prefer a valid media source actively playing audio.
/// 2. Prefer the most recently started/activated playback source (current && playing).
/// 3. Preserve the current selection while it remains valid and actively playing (followed && playing).
/// 4. Switch automatically when the selected source stops and another supported source becomes active.
/// 5. When idle/paused, prefer desktop players and current session over inactive browser tabs.
pub fn choose(candidates: &[Candidate], followed: &str, only: &str) -> Option<usize> {
    let ok = |c: &Candidate| app_key(&c.app_id).is_some_and(|k| only.is_empty() || k == only);
    let find = |pred: &dyn Fn(&Candidate) -> bool| candidates.iter().position(|c| ok(c) && pred(c));
    let is_followed = |c: &Candidate| !followed.is_empty() && c.app_id == followed;

    // 1 & 2: Actively playing and currently active session
    find(&|c| c.current && c.playing)
        // 3: Actively playing and previously followed session (prevents ping-pong)
        .or_else(|| find(&|c| is_followed(c) && c.playing))
        // 4: Any actively playing desktop player, then any actively playing browser
        .or_else(|| find(&|c| is_desktop(c) && c.playing))
        .or_else(|| find(&|c| c.playing))
        // Paused/idle: prefer active desktop session, then followed desktop, then any current
        .or_else(|| find(&|c| is_desktop(c) && c.current))
        .or_else(|| find(&|c| is_desktop(c) && is_followed(c)))
        .or_else(|| find(&|c| is_desktop(c)))
        .or_else(|| find(&|c| c.current))
        .or_else(|| find(&|c| is_followed(c)))
        .or_else(|| find(&|_| true))
}

fn get_media_session_with_meta(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> windows::core::Result<Option<(GlobalSystemMediaTransportControlsSession, String, bool)>> {
    let current = manager
        .GetCurrentSession()
        .ok()
        .and_then(|s| s.SourceAppUserModelId().ok())
        .map(|id| id.to_string());
    let sessions: Vec<GlobalSystemMediaTransportControlsSession> =
        manager.GetSessions()?.into_iter().collect();
    let candidates: Vec<Candidate> = sessions
        .iter()
        .map(|session| {
            let app_id = session
                .SourceAppUserModelId()
                .map(|id| id.to_string())
                .unwrap_or_default();
            let playing = session
                .GetPlaybackInfo()
                .ok()
                .and_then(|info| info.PlaybackStatus().ok())
                .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                .unwrap_or(false);
            Candidate {
                current: current.as_deref() == Some(app_id.as_str()),
                app_id,
                playing,
            }
        })
        .collect();
    let followed = FOLLOWED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(index) = choose(&candidates, &followed, "") else {
        FOLLOWED.lock().unwrap_or_else(|e| e.into_inner()).clear();
        return Ok(None);
    };
    let app_id = candidates[index].app_id.clone();
    let playing = candidates[index].playing;
    *FOLLOWED.lock().unwrap_or_else(|e| e.into_inner()) = app_id.clone();
    Ok(sessions
        .into_iter()
        .nth(index)
        .map(|s| (s, app_id, playing)))
}

#[allow(dead_code)]
pub fn get_media_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> windows::core::Result<Option<GlobalSystemMediaTransportControlsSession>> {
    Ok(get_media_session_with_meta(manager)?.map(|(s, _, _)| s))
}

/// The session currently on screen, for the transport buttons and the scrubber.
fn followed_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> windows::core::Result<Option<GlobalSystemMediaTransportControlsSession>> {
    let followed = FOLLOWED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if !followed.is_empty() {
        for session in manager.GetSessions()? {
            if session
                .SourceAppUserModelId()
                .map(|id| id.to_string())
                .ok()
                .as_deref()
                == Some(followed.as_str())
            {
                return Ok(Some(session));
            }
        }
    }
    get_media_session(manager)
}

/// Spotify's thumbnail pads the cover onto a canvas with its logo underneath.
/// Keep the first block of non-background rows when that block is roughly square.
fn cover_only(img: image::DynamicImage) -> image::DynamicImage {
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    if w < 16 || h < 16 {
        return img;
    }
    let bg = *rgb.get_pixel(0, h - 1);
    let differs = |x: u32, y: u32| {
        let p = rgb.get_pixel(x, y);
        (0..3)
            .map(|i| (p[i] as i32 - bg[i] as i32).abs())
            .max()
            .unwrap_or(0)
            > 28
    };
    let row_has = |y: u32| (0..w).step_by(2).any(|x| differs(x, y));
    let Some(top) = (0..h).find(|&y| row_has(y)) else {
        return img;
    };
    let bottom = (top..h).find(|&y| !row_has(y)).unwrap_or(h);
    if bottom == h && top == 0 {
        return img;
    }
    let cols: Vec<u32> = (0..w)
        .filter(|&x| (top..bottom).step_by(2).any(|y| differs(x, y)))
        .collect();
    let (left, right) = match (cols.first(), cols.last()) {
        (Some(&l), Some(&r)) => (l, r + 1),
        _ => return img,
    };
    let (cw, ch) = (right - left, bottom - top);
    if cw < w / 3 || (cw as i32 - ch as i32).abs() > (cw.max(ch) / 10) as i32 {
        return img;
    }
    img.crop_imm(left, top, cw, ch)
}

#[derive(PartialEq, Eq, Debug)]
struct MediaDigest {
    title: String,
    album: String,
    artist: String,
    playing: bool,
    app: String,
    lyrics_allowed: bool,
    duration: i64,
    pos_tenths: i64,
}

fn media_digest(m: &Media) -> MediaDigest {
    MediaDigest {
        title: m.title.clone(),
        album: m.album.clone(),
        artist: m.artist.clone(),
        playing: m.playing,
        app: m.app.clone(),
        lyrics_allowed: m.lyrics_allowed,
        duration: m.duration,
        pos_tenths: (m.pos_secs * 10.).round() as i64,
    }
}

fn should_send_snapshot(last_sent: &mut Option<MediaDigest>, media: &Media) -> bool {
    let digest = media_digest(media);
    if media.artwork.is_some() || last_sent.as_ref() != Some(&digest) {
        *last_sent = Some(digest);
        true
    } else {
        false
    }
}

enum Command {
    Seek(i64),
    PlayPause,
    Next,
    Prev,
}

static CMD_TX: Mutex<Option<Sender<Command>>> = Mutex::new(None);

fn run_command(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    cmd: Command,
) -> windows::core::Result<()> {
    if let Some(session) = followed_session(manager)? {
        match cmd {
            Command::Seek(seconds) => {
                session
                    .TryChangePlaybackPositionAsync(seconds.max(0) * 10_000_000)?
                    .get()?;
            }
            Command::PlayPause => {
                session.TryTogglePlayPauseAsync()?.get()?;
            }
            Command::Next => {
                session.TrySkipNextAsync()?.get()?;
            }
            Command::Prev => {
                session.TrySkipPreviousAsync()?.get()?;
            }
        }
    }
    Ok(())
}

pub fn start() -> Receiver<Media> {
    let (tx, rx) = mpsc::channel();
    let (cmd_tx, cmd_rx) = mpsc::channel();
    *CMD_TX.lock().unwrap_or_else(|e| e.into_inner()) = Some(cmd_tx);
    thread::spawn(move || {
        let mut last = String::new();
        let mut art_found = false;
        let mut last_sent: Option<MediaDigest> = None;
        let mut sticky_lyrics_key: Option<String> = None;
        let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
        loop {
            // Reuse one session manager: requesting a new one every poll leaks a little memory each time.
            if manager.is_none() {
                manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    .and_then(|op| op.get())
                    .ok();
            }
            if manager.is_none() {
                crate::diagnostics::limited_error(
                    "media",
                    "Windows media session manager is unavailable; retrying",
                );
            }
            let result = (|| -> windows::core::Result<Media> {
                let Some(manager) = &manager else {
                    return Ok(default_media());
                };
                let (session, app_id, playing) = match get_media_session_with_meta(manager)? {
                    Some(meta) => meta,
                    None => return Ok(default_media()),
                };
                let props = session.TryGetMediaPropertiesAsync()?.get()?;
                let (pos_secs, duration) = if let Ok(timeline) = session.GetTimelineProperties() {
                    let mut pos = timeline
                        .Position()
                        .map(|d| d.Duration as f64 / 1e7)
                        .unwrap_or(0.);
                    let dur = timeline
                        .EndTime()
                        .map(|d| d.Duration / 10_000_000)
                        .unwrap_or(0);
                    // Spotify only refreshes the timeline now and then; advance it by the time since that update.
                    if playing {
                        let updated = timeline
                            .LastUpdatedTime()
                            .map(|t| t.UniversalTime)
                            .unwrap_or(0);
                        if updated > 0 {
                            pos += ((filetime_now() - updated) as f64 / 1e7).clamp(0., 30.);
                        }
                    }
                    (if dur > 0 { pos.min(dur as f64) } else { pos }, dur)
                } else {
                    (0., 0)
                };
                let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
                let album = props
                    .AlbumTitle()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
                let (title, artist) = if title.is_empty() && artist.is_empty() {
                    (IDLE_TITLE.to_string(), IDLE_ARTIST.to_string())
                } else {
                    (title, artist)
                };
                let mut media = Media {
                    title,
                    album,
                    artist,
                    playing,
                    artwork: None,
                    pos_secs,
                    duration,
                    app: app_key(&app_id).unwrap_or_default().to_string(),
                    lyrics_allowed: false,
                };
                let key = format!("{}\0{}\0{}", media.title, media.album, media.artist);
                // Some players (Rustify) publish the title first and the cover moments later, so keep
                // looking on every poll until this track has one.
                if key != last {
                    art_found = false;
                } else if art_found {
                    return Ok(media);
                }
                if let Ok(reference) = props.Thumbnail() {
                    art_found = true;
                    if let Ok(stream) = reference.OpenReadAsync().and_then(|op| op.get()) {
                        if let Ok(size) = stream.Size() {
                            if size > 0 && size <= 10_000_000 {
                                if let Ok(reader) = DataReader::CreateDataReader(&stream) {
                                    if reader
                                        .LoadAsync(size as u32)
                                        .and_then(|op| op.get())
                                        .is_ok()
                                    {
                                        let mut bytes = vec![0; size as usize];
                                        if reader.ReadBytes(&mut bytes).is_ok() {
                                            if let Ok(img) = image::load_from_memory(&bytes) {
                                                let img = cover_only(img);
                                                let img = img
                                                    .resize_to_fill(
                                                        136,
                                                        136,
                                                        image::imageops::FilterType::Triangle,
                                                    )
                                                    .to_rgb8();
                                                media.artwork = Some(
                                                    img.pixels()
                                                        .map(|p| {
                                                            ((p[0] as u32) << 16)
                                                                | ((p[1] as u32) << 8)
                                                                | p[2] as u32
                                                        })
                                                        .collect(),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Ok(media)
            })();
            let mut media = result.unwrap_or_else(|_| {
                manager = None;
                sticky_lyrics_key = None;
                default_media()
            });
            media.lyrics_allowed = lyrics_allowed_for(
                &media.app,
                &media.title,
                &media.artist,
                &mut sticky_lyrics_key,
                || browser_window_titles(&media.app),
            );
            let is_playing = media.playing;
            last = format!("{}\0{}\0{}", media.title, media.album, media.artist);
            if should_send_snapshot(&mut last_sent, &media) && tx.send(media).is_err() {
                break;
            }
            let sleep_dur = if is_playing {
                Duration::from_millis(1000)
            } else {
                Duration::from_millis(2500)
            };
            match cmd_rx.recv_timeout(sleep_dur) {
                Ok(first_cmd) => {
                    if let Some(mgr) = &manager {
                        if run_command(mgr, first_cmd).is_err() {
                            manager = None;
                        }
                        while let Ok(next_cmd) = cmd_rx.try_recv() {
                            if let Some(mgr) = &manager {
                                if run_command(mgr, next_cmd).is_err() {
                                    manager = None;
                                    break;
                                }
                            }
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    rx
}

fn send_command(cmd: Command) {
    if let Some(tx) = CMD_TX.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = tx.send(cmd);
    }
}

pub fn seek(seconds: i64) {
    send_command(Command::Seek(seconds));
}

pub fn play_pause() {
    send_command(Command::PlayPause);
}

pub fn next() {
    send_command(Command::Next);
}

pub fn prev() {
    send_command(Command::Prev);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(app_id: &str, playing: bool, current: bool) -> Candidate {
        Candidate {
            app_id: app_id.into(),
            playing,
            current,
        }
    }

    #[test]
    fn test_app_key_browser_and_player_mapping() {
        assert_eq!(app_key("Spotify.exe"), Some("spotify"));
        assert_eq!(app_key("spotify"), Some("spotify"));
        assert_eq!(app_key("Spotifast.exe"), Some("spotifast"));
        assert_eq!(app_key("Rustify-0.1.8-windows-x86_64.exe"), Some("rustify"));
        assert_eq!(app_key("applemusic"), Some("applemusic"));
        assert_eq!(app_key("AppleMusic.exe"), Some("applemusic"));
        assert_eq!(app_key("SoundCloud.exe"), Some("soundcloud"));
        assert_eq!(
            app_key("SoundCloud.SoundCloud_xxxxxxxxxxxxx!App"),
            Some("soundcloud")
        );
        assert_eq!(app_key("chrome.exe"), Some("chrome"));
        assert_eq!(app_key("Google.Chrome"), Some("chrome"));
        assert_eq!(app_key("msedge.exe"), Some("msedge"));
        assert_eq!(app_key("Microsoft.Edge_8wekyb3d8bbwe!App"), Some("msedge"));
        assert_eq!(app_key("notepad.exe"), None);
        assert_eq!(app_key("vlc.exe"), None);
    }

    #[test]
    fn test_concurrent_spotify_and_browser_scenarios() {
        let spotify = "Spotify.exe";
        let chrome = "chrome.exe";
        let edge = "msedge.exe";

        // 1. Both Spotify and Chrome playing, Chrome is Windows' current active session
        assert_eq!(
            choose(&[c(spotify, true, false), c(chrome, true, true)], "", ""),
            Some(1)
        );

        // 2. Both playing, Spotify is current session
        assert_eq!(
            choose(&[c(spotify, true, true), c(chrome, true, false)], "", ""),
            Some(0)
        );

        // 3. Both playing, neither is current, but Spotify was followed on screen
        assert_eq!(
            choose(
                &[c(spotify, true, false), c(chrome, true, false)],
                spotify,
                ""
            ),
            Some(0)
        );

        // 4. Both playing, neither is current, but Chrome was followed on screen
        assert_eq!(
            choose(
                &[c(spotify, true, false), c(chrome, true, false)],
                chrome,
                ""
            ),
            Some(1)
        );

        // 5. Spotify paused, Chrome playing
        assert_eq!(
            choose(&[c(spotify, false, true), c(chrome, true, false)], "", ""),
            Some(1)
        );

        // 6. Chrome paused, Spotify playing
        assert_eq!(
            choose(&[c(spotify, true, false), c(chrome, false, true)], "", ""),
            Some(0)
        );

        // 7. Edge playing, Spotify playing, Edge current
        assert_eq!(
            choose(&[c(spotify, true, false), c(edge, true, true)], "", ""),
            Some(1)
        );

        // 8. User selected Spotify in tray: Chrome playing is ignored
        assert_eq!(
            choose(
                &[c(spotify, false, false), c(chrome, true, true)],
                "",
                "spotify"
            ),
            Some(0)
        );

        // 9. User selected Chrome in tray: Chrome is chosen even if paused
        assert_eq!(
            choose(
                &[c(spotify, true, true), c(chrome, false, false)],
                "",
                "chrome"
            ),
            Some(1)
        );
    }

    #[test]
    fn test_chrome_media_properties() {
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(manager) = op.get() {
                if let Ok(sessions) = manager.GetSessions() {
                    for s in sessions {
                        let id = s
                            .SourceAppUserModelId()
                            .map(|id| id.to_string())
                            .unwrap_or_default();
                        if id.to_lowercase().contains("chrome") {
                            println!("Testing Chrome session: {}", id);
                            if let Ok(op) = s.TryGetMediaPropertiesAsync() {
                                if let Ok(props) = op.get() {
                                    let title =
                                        props.Title().map(|s| s.to_string()).unwrap_or_default();
                                    let album = props
                                        .AlbumTitle()
                                        .map(|s| s.to_string())
                                        .unwrap_or_default();
                                    let artist =
                                        props.Artist().map(|s| s.to_string()).unwrap_or_default();
                                    println!(
                                        "Chrome: Title='{}', Artist='{}', Album='{}'",
                                        title, artist, album
                                    );
                                    if let Ok(reference) = props.Thumbnail() {
                                        println!("Thumbnail reference exists!");
                                        if let Ok(stream) =
                                            reference.OpenReadAsync().and_then(|op| op.get())
                                        {
                                            println!("Stream opened!");
                                            if let Ok(size) = stream.Size() {
                                                println!("Stream size: {}", size);
                                                if size > 0 && size <= 10_000_000 {
                                                    if let Ok(reader) =
                                                        DataReader::CreateDataReader(&stream)
                                                    {
                                                        println!("DataReader created!");
                                                        if reader
                                                            .LoadAsync(size as u32)
                                                            .and_then(|op| op.get())
                                                            .is_ok()
                                                        {
                                                            println!("Loaded bytes!");
                                                            let mut bytes = vec![0; size as usize];
                                                            if reader.ReadBytes(&mut bytes).is_ok()
                                                            {
                                                                println!(
                                                                    "Read {} bytes",
                                                                    bytes.len()
                                                                );
                                                                match image::load_from_memory(
                                                                    &bytes,
                                                                ) {
                                                                    Ok(img) => {
                                                                        use image::GenericImageView;
                                                                        println!("Loaded image! Dimensions: {:?}", img.dimensions());
                                                                        let cropped =
                                                                            cover_only(img);
                                                                        println!("Cropped! Dimensions: {:?}", cropped.dimensions());
                                                                    }
                                                                    Err(e) => {
                                                                        println!("image::load_from_memory error: {:?}", e);
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_live_get_media_session() {
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(manager) = op.get() {
                if let Ok(Some(s)) = get_media_session(&manager) {
                    let id = s
                        .SourceAppUserModelId()
                        .map(|id| id.to_string())
                        .unwrap_or_default();
                    println!("get_media_session chosen: {}", id);
                }
            }
        }
    }

    #[test]
    fn test_toggle_chrome() {
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(manager) = op.get() {
                if let Ok(sessions) = manager.GetSessions() {
                    for s in sessions {
                        let id = s
                            .SourceAppUserModelId()
                            .map(|id| id.to_string())
                            .unwrap_or_default();
                        if id.to_lowercase().contains("chrome") {
                            println!("Toggling chrome: {}", id);
                            let _ = s.TryTogglePlayPauseAsync().and_then(|op| op.get());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_toggle_spotify() {
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(manager) = op.get() {
                if let Ok(sessions) = manager.GetSessions() {
                    for s in sessions {
                        let id = s
                            .SourceAppUserModelId()
                            .map(|id| id.to_string())
                            .unwrap_or_default();
                        if id.to_lowercase().contains("spotify") {
                            println!("Toggling Spotify session: {}", id);
                            let _ = s.TryTogglePlayPauseAsync().and_then(|op| op.get());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_live_smtc_sessions() {
        if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() {
            if let Ok(manager) = op.get() {
                if let Ok(sessions) = manager.GetSessions() {
                    for s in sessions {
                        let id = s
                            .SourceAppUserModelId()
                            .map(|id| id.to_string())
                            .unwrap_or_default();
                        let status = s
                            .GetPlaybackInfo()
                            .ok()
                            .and_then(|i| i.PlaybackStatus().ok());
                        println!("Live Session: AppId='{}', Status={:?}", id, status);
                        if let Ok(op) = s.TryGetMediaPropertiesAsync() {
                            if let Ok(props) = op.get() {
                                println!(
                                    "  Title='{}', Artist='{}'",
                                    props.Title().unwrap_or_default(),
                                    props.Artist().unwrap_or_default()
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rustify_counts_as_a_desktop_player() {
        let rustify = "Rustify-0.1.8-windows-x86_64.exe";
        assert_eq!(
            choose(
                &[c("chrome.exe", false, true), c(rustify, false, false)],
                "",
                ""
            ),
            Some(1)
        );
        assert!(lyrics_allowed_for(
            "rustify",
            "Yellow",
            "Coldplay",
            &mut None,
            || vec![]
        ));
    }

    #[test]
    fn soundcloud_counts_as_a_desktop_player() {
        let soundcloud = "SoundCloud.exe";
        let chrome = "chrome.exe";
        // Paused everywhere: the desktop app wins over a browser tab Windows calls current.
        assert_eq!(
            choose(
                &[c(chrome, false, true), c(soundcloud, false, false)],
                "",
                ""
            ),
            Some(1)
        );
        // Playing beats paused, and Windows' current session beats the rest.
        assert_eq!(
            choose(&[c(chrome, true, false), c(soundcloud, true, true)], "", ""),
            Some(1)
        );
    }

    #[test]
    fn picks_the_right_player_when_several_are_open() {
        let spotify = "Spotify.exe";
        let spotifast = "Spotifast.exe";
        // Both playing: Windows' current session wins, whatever the list order.
        assert_eq!(
            choose(&[c(spotifast, true, false), c(spotify, true, true)], "", ""),
            Some(1)
        );
        // Neither is current: stay on the one already shown instead of flipping.
        assert_eq!(
            choose(
                &[c(spotify, true, false), c(spotifast, true, false)],
                spotifast,
                ""
            ),
            Some(1)
        );
        // A playing app beats a paused current one.
        assert_eq!(
            choose(
                &[c(spotify, false, true), c(spotifast, true, false)],
                "",
                ""
            ),
            Some(1)
        );
        // Nothing playing: the current session, then the followed one, then the first.
        assert_eq!(
            choose(
                &[c(spotify, false, false), c(spotifast, false, true)],
                "",
                ""
            ),
            Some(1)
        );
        assert_eq!(
            choose(
                &[c(spotify, false, false), c(spotifast, false, false)],
                spotifast,
                ""
            ),
            Some(1)
        );
        // Supported browsers (Chrome, Edge) are chosen when playing; unsupported apps are never chosen.
        assert_eq!(choose(&[c("chrome", true, true)], "", ""), Some(0));
        assert_eq!(choose(&[c("msedge.exe", true, true)], "", ""), Some(0));
        assert_eq!(choose(&[c("notepad", true, true)], "", ""), None);
        // A tray choice limits it to one player.
        assert_eq!(
            choose(
                &[c(spotify, true, true), c(spotifast, false, false)],
                "",
                "spotifast"
            ),
            Some(1)
        );
        assert_eq!(choose(&[c(spotify, true, true)], "", "applemusic"), None);
    }

    #[test]
    fn strips_chrome_and_edge_window_suffixes() {
        assert_eq!(
            strip_browser_suffix("Coldplay - Yellow - YouTube - Google Chrome"),
            "Coldplay - Yellow - YouTube"
        );
        assert_eq!(
            strip_browser_suffix("Coldplay - Yellow - YouTube - Personal - Microsoft\u{200b} Edge"),
            "Coldplay - Yellow - YouTube"
        );
        assert_eq!(
            strip_browser_suffix("Coldplay - Yellow - YouTube - Microsoft\u{200b} Edge"),
            "Coldplay - Yellow - YouTube"
        );
        assert_eq!(
            strip_browser_suffix("Yellow • Coldplay - Work - Microsoft Edge"),
            "Yellow • Coldplay"
        );
        assert_eq!(
            strip_browser_suffix("Yellow - Coldplay - Profile 1 - Microsoft\u{200b} Edge"),
            "Yellow - Coldplay"
        );
        assert_eq!(strip_browser_suffix("YouTube Music"), "YouTube Music");
    }

    #[test]
    fn browser_allowlist_accepts_youtube_and_web_music_platforms() {
        let cases = [
            (
                "Yellow",
                "Coldplay",
                "Coldplay - Yellow (Official Video) - YouTube - Google Chrome",
            ),
            (
                "Yellow",
                "Coldplay",
                "Yellow - YouTube Music - Google Chrome",
            ),
            ("Yellow", "Coldplay", "Yellow • Coldplay - Google Chrome"),
            (
                "Yellow",
                "Coldplay",
                "Yellow · Coldplay - Personal - Microsoft\u{200b} Edge",
            ),
            ("Yellow", "Coldplay", "Spotify – Web Player - Google Chrome"),
            ("Yellow", "Coldplay", "▶ Yellow by Coldplay - Google Chrome"),
            (
                "Yellow",
                "Coldplay",
                "Yellow by Coldplay | Listen online for free on SoundCloud - Google Chrome",
            ),
            ("Yellow", "Coldplay", "Yellow - Apple Music - Google Chrome"),
            (
                "Yellow",
                "Coldplay",
                "Yellow - Coldplay - Deezer - Google Chrome",
            ),
            (
                "Yellow",
                "Coldplay",
                "Yellow - TIDAL - Microsoft\u{200b} Edge",
            ),
            (
                "Yellow",
                "Coldplay",
                "Yellow | Coldplay - Bandcamp - Google Chrome",
            ),
            ("Yellow", "Coldplay", "Amazon Music - Google Chrome"),
            ("Yellow", "Coldplay", "Qobuz - Google Chrome"),
            ("Yellow", "Coldplay", "Yellow - Audiomack - Google Chrome"),
            ("Yellow", "Coldplay", "Mixcloud - Google Chrome"),
            ("Yellow", "Coldplay", "Pandora - Google Chrome"),
            ("Yellow", "Coldplay", "JOOX - Google Chrome"),
            ("Yellow", "Coldplay", "NetEase Cloud Music - Google Chrome"),
            ("Yellow", "Coldplay", "网易云音乐 - Google Chrome"),
            ("Yellow", "Coldplay", "Yellow - Anghami - Google Chrome"),
            ("Yellow", "Coldplay", "Yellow - Napster - Google Chrome"),
            (
                "A Very Long Song Title That Gets Truncated By The Browser Tab",
                "Artist",
                "A Very Long Song Title That... - YouTube - Google Chrome",
            ),
        ];
        for (title, artist, win) in cases {
            assert!(
                browser_lyrics_allowed(title, artist, &[win.to_string()]),
                "expected allow for window '{win}'"
            );
        }
    }

    #[test]
    fn browser_allowlist_blocks_social_non_music_and_multi_window_mismatch() {
        let blocked = [
            (
                "Funny Reel",
                "creator",
                vec!["(2) Facebook - Google Chrome".into()],
            ),
            (
                "Dance clip",
                "@user",
                vec!["Instagram - Google Chrome".into()],
            ),
            (
                "Trend audio",
                "@user",
                vec!["Trend audio | TikTok - Personal - Microsoft\u{200b} Edge".into()],
            ),
            (
                "News clip",
                "Channel",
                vec!["Breaking News / X - Google Chrome".into()],
            ),
            (
                "Clip",
                "Streamer",
                vec!["Streamer - Twitch - Google Chrome".into()],
            ),
            (
                "Episode 1",
                "Netflix",
                vec!["Netflix - Google Chrome".into()],
            ),
            (
                "Random video",
                "Blog",
                vec!["My Blog Post - Google Chrome".into()],
            ),
            ("Some Song", "Artist", vec![]),
            // Short 2-char title must not accidentally correlate inside an unrelated word like "Reddit".
            (
                "It",
                "Artist",
                vec![
                    "Coldplay - Yellow - YouTube - Google Chrome".into(),
                    "Reddit - Dive into anything - Google Chrome".into(),
                ],
            ),
            // Multi-window guard: Window 1 is idle on YouTube, Window 2 explicitly matches the Facebook video.
            (
                "Funny Cat Video",
                "Page",
                vec![
                    "Bohemian Rhapsody - YouTube - Google Chrome".into(),
                    "Funny Cat Video | Facebook - Google Chrome".into(),
                ],
            ),
            // Multi-window guard: Window 1 is idle YouTube, Window 2 is Instagram with title match.
            (
                "Summer Reel",
                "acct",
                vec![
                    "Coldplay - Yellow - YouTube - Google Chrome".into(),
                    "Summer Reel • Instagram - Google Chrome".into(),
                ],
            ),
            // Multi-window guard: Window 1 is a song on YouTube, Window 2 is a generic Facebook/IG window (neither title matches SMTC title).
            (
                "Unrelated Reel Caption",
                "creator",
                vec![
                    "Coldplay - Yellow - YouTube - Google Chrome".into(),
                    "Instagram - Google Chrome".into(),
                ],
            ),
        ];
        for (title, artist, wins) in blocked {
            assert!(
                !browser_lyrics_allowed(title, artist, &wins),
                "expected block for title='{title}' wins={wins:?}"
            );
        }
    }

    #[test]
    fn browser_allowlist_blocks_word_substring_suffixes_and_real_social_titles() {
        let blocked = [
            // Substring inside a different word ("Low" inside "Yellow")
            (
                "Low",
                "SZA",
                vec![
                    "Coldplay - Yellow - YouTube - Google Chrome".into(),
                    "Instagram - Google Chrome".into(),
                ],
            ),
            // Substring inside trailing platform suffixes ("You" in "YouTube", "And" in "Bandcamp", "Music" in "YouTube Music")
            (
                "You",
                "creator",
                vec![
                    "Bohemian Rhapsody - YouTube - Google Chrome".into(),
                    "Instagram - Google Chrome".into(),
                ],
            ),
            (
                "Out",
                "creator",
                vec![
                    "Bohemian Rhapsody - YouTube - Google Chrome".into(),
                    "Out | Facebook - Google Chrome".into(),
                ],
            ),
            (
                "Out",
                "creator",
                vec![
                    "Inside Out - YouTube - Google Chrome".into(),
                    "Out | Facebook - Google Chrome".into(),
                ],
            ),
            (
                "And",
                "creator",
                vec![
                    "Track - Bandcamp - Google Chrome".into(),
                    "TikTok - Google Chrome".into(),
                ],
            ),
            (
                "Music",
                "creator",
                vec![
                    "Yellow - YouTube Music - Google Chrome".into(),
                    "Instagram - Google Chrome".into(),
                ],
            ),
            // Real-world social site titles (leading/middle formats) alongside idle standalone players
            (
                "Funny Dance",
                "@creator",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "TikTok - Make Your Day - Google Chrome".into(),
                ],
            ),
            (
                "Summer Reel",
                "@creator",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "Creator (@creator) • Instagram photos and videos - Google Chrome".into(),
                ],
            ),
            (
                "Viral Post",
                "op",
                vec![
                    "YouTube Music".into(),
                    "Reddit - Dive into anything - Google Chrome".into(),
                ],
            ),
            (
                "Thread",
                "op",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "r/music on Reddit - Google Chrome".into(),
                ],
            ),
            (
                "Post",
                "user",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "User on X: \"hello\" - Google Chrome".into(),
                ],
            ),
            (
                "Sign",
                "user",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "Facebook - log in or sign up - Google Chrome".into(),
                ],
            ),
            (
                "YouTube",
                "op",
                vec!["YouTube - Reddit - Google Chrome".into()],
            ),
        ];
        for (title, artist, wins) in blocked {
            assert!(
                !browser_lyrics_allowed(title, artist, &wins),
                "expected block for title='{title}' wins={wins:?}"
            );
        }

        // Real tracks containing brand/social words on allowlisted platforms must still be allowed.
        let allowed = [
            (
                "Circles",
                "Post Malone",
                vec!["Post Malone - Circles - YouTube - Google Chrome".into()],
            ),
            (
                "Renegades",
                "X Ambassadors",
                vec!["X Ambassadors - Renegades - YouTube - Google Chrome".into()],
            ),
            (
                "Los Angeles",
                "X",
                vec!["X - Los Angeles - YouTube - Google Chrome".into()],
            ),
            (
                "TiK ToK",
                "Kesha",
                vec!["Kesha - TiK ToK - YouTube - Google Chrome".into()],
            ),
            (
                "Music",
                "Madonna",
                vec!["Madonna - Music - YouTube - Google Chrome".into()],
            ),
            (
                "Yellow",
                "Coldplay",
                vec![
                    "Yellow • Coldplay - Google Chrome".into(),
                    "TikTok - Make Your Day - Google Chrome".into(),
                ],
            ),
            (
                "あいうえおかきくけこさしすせそたちつてと",
                "Artist",
                vec![
                    "Artist「あいうえおかきくけこさしすせそたちつ...」 - YouTube - Google Chrome"
                        .into(),
                ],
            ),
            (
                "晴天",
                "周杰伦",
                vec!["周杰伦晴天MV - YouTube - Google Chrome".into()],
            ),
        ];
        for (title, artist, wins) in allowed {
            assert!(
                browser_lyrics_allowed(title, artist, &wins),
                "expected allow for title='{title}' wins={wins:?}"
            );
        }
    }

    #[test]
    fn sticky_allow_preserves_mid_song_and_recovers_on_tab_return() {
        let mut sticky = None;
        // Desktop player is always allowed without consulting browser windows.
        assert!(lyrics_allowed_for(
            "spotify",
            "Yellow",
            "Coldplay",
            &mut sticky,
            || { panic!("desktop player must not scan browser windows") }
        ));
        assert!(lyrics_allowed_for(
            "spotifast",
            "Yellow",
            "Coldplay",
            &mut sticky,
            || vec![]
        ));
        assert!(lyrics_allowed_for(
            "applemusic",
            "Yellow",
            "Coldplay",
            &mut sticky,
            || vec![]
        ));
        assert!(lyrics_allowed_for(
            "soundcloud",
            "Yellow",
            "Coldplay",
            &mut sticky,
            || vec![]
        ));
        // Idle resets sticky key and returns false.
        sticky = Some("chrome\0Yellow\0Coldplay".into());
        assert!(!lyrics_allowed_for(
            "",
            IDLE_TITLE,
            IDLE_ARTIST,
            &mut sticky,
            || vec![]
        ));
        assert!(sticky.is_none());

        // Browser song starts in a background tab while Facebook is foreground -> false.
        assert!(!lyrics_allowed_for(
            "chrome",
            "Yellow",
            "Coldplay",
            &mut sticky,
            || { vec!["Facebook - Google Chrome".into()] }
        ));
        // User focuses the YouTube tab mid-song -> flips to true and records sticky key.
        assert!(lyrics_allowed_for(
            "chrome",
            "Yellow",
            "Coldplay",
            &mut sticky,
            || { vec!["Coldplay - Yellow - YouTube - Google Chrome".into()] }
        ));
        // User switches back to Docs mid-song -> stays true for the same song.
        assert!(lyrics_allowed_for(
            "chrome",
            "Yellow",
            "Coldplay",
            &mut sticky,
            || { vec!["Project Notes - Google Docs - Google Chrome".into()] }
        ));
        // Next video is a Facebook Reel (different track) -> sticky resets, returns false.
        assert!(!lyrics_allowed_for(
            "chrome",
            "Funny Reel",
            "creator",
            &mut sticky,
            || { vec!["Funny Reel | Facebook - Google Chrome".into()] }
        ));
        assert!(sticky.is_none());
    }

    #[test]
    fn soundcloud_hub_pages_and_background_track_changes_stay_allowed_while_social_still_blocks() {
        // SoundCloud non-track pages (Home, Likes, Profile, Discover) allow playback from the
        // persistent bottom player bar when no social/non-music site window is open.
        for win in [
            "Home on SoundCloud - Google Chrome",
            "Your likes on SoundCloud - Google Chrome",
            "Dead Butterflies | Listen to music on SoundCloud - Google Chrome",
            "Discover the top streamed music and songs online on SoundCloud - Google Chrome",
            "▶\u{fe0e} Embers by Dead Butterflies - Google Chrome",
        ] {
            assert!(
                browser_lyrics_allowed("Embers", "Dead Butterflies", &[win.into()]),
                "expected allow for SoundCloud window '{win}'"
            );
        }

        // Still blocked if a non-music/social window is open alongside a non-matching SoundCloud hub.
        assert!(!browser_lyrics_allowed(
            "Funny Reel",
            "@creator",
            &[
                "Home on SoundCloud - Google Chrome".into(),
                "Instagram - Google Chrome".into(),
            ]
        ));

        // Verified SoundCloud session carries across automatic track changes on neutral tabs
        // (e.g. GitHub/Docs or previous SoundCloud track page), but resets on social sites
        // or correlating non-music pages.
        let mut sticky = None;
        assert!(lyrics_allowed_for(
            "chrome",
            "bakmie kasih",
            "Coldy",
            &mut sticky,
            || vec!["bakmie kasih by Coldy - Google Chrome".into()]
        ));
        // Autoplay to next track while user is viewing GitHub or old SoundCloud track tab.
        assert!(lyrics_allowed_for(
            "chrome",
            "Embers",
            "Dead Butterflies",
            &mut sticky,
            || vec!["feat(quick-access): animate Add - GitHub - Google Chrome".into()]
        ));
        assert!(lyrics_allowed_for(
            "chrome",
            "Another Song",
            "Coldy",
            &mut sticky,
            || vec!["bakmie kasih by Coldy - Google Chrome".into()]
        ));
        // Switching to a correlating non-music blog video resets sticky and blocks.
        assert!(!lyrics_allowed_for(
            "chrome",
            "My Blog Video",
            "Author",
            &mut sticky,
            || vec!["My Blog Video - Personal Blog - Google Chrome".into()]
        ));
        assert!(sticky.is_none());

        // Re-verify SoundCloud, then switching to X/Facebook on a new track resets and blocks.
        assert!(lyrics_allowed_for(
            "chrome",
            "bakmie kasih",
            "Coldy",
            &mut sticky,
            || vec!["bakmie kasih by Coldy - Google Chrome".into()]
        ));
        assert!(!lyrics_allowed_for(
            "chrome",
            "Some X Clip",
            "@user",
            &mut sticky,
            || vec!["Home / X - Google Chrome".into()]
        ));
        assert!(sticky.is_none());
    }

    #[test]
    fn browser_allowlist_handles_playing_title_collisions_apostrophes_badges_and_social_variants() {
        let allowed = [
            // Row 5–10: Spotify Web Player / SoundCloud titles containing social markers or " • X"
            (
                "TikTok - Mashup",
                "Band",
                vec!["TikTok - Mashup • Band - Google Chrome".into()],
            ),
            (
                "Live on X: Acoustic",
                "Artist",
                vec!["Live on X: Acoustic • Artist - Google Chrome".into()],
            ),
            (
                "Live on X: Acoustic",
                "Artist",
                vec!["▶ Live on X: Acoustic by Artist - Google Chrome".into()],
            ),
            (
                "Song on TikTok: Remix",
                "Artist",
                vec!["Song on TikTok: Remix • Artist - Google Chrome".into()],
            ),
            (
                "TiK ToK",
                "Kesha",
                vec!["TiK ToK • Kesha - Google Chrome".into()],
            ),
            (
                "Los Angeles",
                "X",
                vec!["Los Angeles • X - Google Chrome".into()],
            ),
            // Row 13: standalone YouTube Music with notification badge
            (
                "Track",
                "Artist",
                vec!["(2) YouTube Music - Google Chrome".into()],
            ),
            // Row 20: straight vs curly apostrophe normalization
            (
                "Don't Stop",
                "Artist",
                vec!["Don’t Stop - YouTube - Google Chrome".into()],
            ),
            // Row 21: outer single quotes remain word boundaries
            (
                "Hello",
                "Artist",
                vec!["He said 'Hello'! - YouTube - Google Chrome".into()],
            ),
            // Row 22: notification prefix preserved in stem for exact and stripped title match
            (
                "(2) Track",
                "Artist",
                vec!["(2) Track - YouTube - Google Chrome".into()],
            ),
            (
                "Track",
                "Artist",
                vec!["(2) Track - YouTube - Google Chrome".into()],
            ),
        ];
        for (title, artist, wins) in allowed {
            assert!(
                browser_lyrics_allowed(title, artist, &wins),
                "expected allow for title='{title}' artist='{artist}' wins={wins:?}"
            );
        }

        let blocked = [
            // Row 1–4, 11–12: non-music titles resembling playing patterns or embedded quotes
            (
                "Summer Reel",
                "@creator",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "Creator (@creator) • Instagram photos and videos - Google Chrome".into(),
                ],
            ),
            (
                "Creator (@creator)",
                "Instagram photos and videos",
                vec!["Creator (@creator) • Instagram photos and videos - Google Chrome".into()],
            ),
            (
                "Instagram",
                "Reels",
                vec!["Instagram • Reels - Google Chrome".into()],
            ),
            (
                "Funny",
                "@user",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "Instagram • Reels - Google Chrome".into(),
                ],
            ),
            (
                "Song",
                "Artist",
                vec!["Song • Artist | TikTok - Google Chrome".into()],
            ),
            (
                "Yellow",
                "Coldplay",
                vec!["User on X: \"Yellow • Coldplay\" - Google Chrome".into()],
            ),
            // Row 14: (99+) notification badges on social sites
            (
                "Dance",
                "User",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "(99+) TikTok - Make Your Day - Google Chrome".into(),
                ],
            ),
            (
                "Post",
                "User",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "(99+) X - Google Chrome".into(),
                ],
            ),
            (
                "Post",
                "User",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "(99+) Reddit - Dive into anything - Google Chrome".into(),
                ],
            ),
            // Row 15–18: subreddit prefixes, Facebook Watch, TikTok LIVE
            (
                "Funny clip",
                "op",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "r/music - Funny clip - Google Chrome".into(),
                ],
            ),
            (
                "Funny clip",
                "op",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "Reddit r/music - Funny clip - Google Chrome".into(),
                ],
            ),
            (
                "Funny",
                "op",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "Reddit r/funny - Google Chrome".into(),
                ],
            ),
            (
                "Funny",
                "op",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "r/funny - Google Chrome".into(),
                ],
            ),
            (
                "Watch Clip",
                "op",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "Facebook Watch - Google Chrome".into(),
                ],
            ),
            (
                "Stream",
                "user",
                vec![
                    "Spotify – Web Player - Google Chrome".into(),
                    "TikTok LIVE - Google Chrome".into(),
                ],
            ),
            // Row 19: intra-word contraction apostrophes must not act as word boundaries
            (
                "You",
                "Artist",
                vec![
                    "You're Beautiful - YouTube - Google Chrome".into(),
                    "Instagram - Google Chrome".into(),
                ],
            ),
            (
                "It",
                "Artist",
                vec![
                    "It's My Life - YouTube - Google Chrome".into(),
                    "TikTok - Google Chrome".into(),
                ],
            ),
            (
                "Don",
                "Artist",
                vec![
                    "Don't Stop - YouTube - Google Chrome".into(),
                    "Instagram - Google Chrome".into(),
                ],
            ),
        ];
        for (title, artist, wins) in blocked {
            assert!(
                !browser_lyrics_allowed(title, artist, &wins),
                "expected block for title='{title}' artist='{artist}' wins={wins:?}"
            );
        }
    }
}

#[cfg(test)]
mod leak {
    use super::*;
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        cb: u32,
        faults: u32,
        peak_ws: usize,
        ws: usize,
        qpp: usize,
        qp: usize,
        qnpp: usize,
        qnp: usize,
        pagefile: usize,
        peak_pagefile: usize,
        private: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn K32GetProcessMemoryInfo(p: *mut std::ffi::c_void, c: *mut Counters, cb: u32) -> i32;
    }
    fn private_mb() -> f64 {
        let mut c = Counters {
            cb: size_of::<Counters>() as u32,
            ..Default::default()
        };
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
        c.private as f64 / 1048576.
    }
    /// `cargo test request_async_memory -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn request_async_memory() {
        let poll = || {
            let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                .unwrap()
                .get()
                .unwrap();
            let _ = get_media_session(&manager);
        };
        for _ in 0..50 {
            poll();
        }
        let before = private_mb();
        for _ in 0..3000 {
            poll();
        }
        let after_new = private_mb();
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .unwrap()
            .get()
            .unwrap();
        for _ in 0..3000 {
            let _ = get_media_session(&manager);
        }
        let after_reuse = private_mb();
        println!(
            "new manager each poll: {:+.1} MB per 3000; reused manager: {:+.1} MB per 3000",
            after_new - before,
            after_reuse - after_new
        );
    }

    #[test]
    fn media_snapshot_dedupes_idle_and_unchanged_polls() {
        let mut last_sent = None;
        let idle = default_media();
        assert!(should_send_snapshot(&mut last_sent, &idle));
        assert!(!should_send_snapshot(&mut last_sent, &idle));

        let mut track = Media {
            title: "Song".into(),
            album: "Album".into(),
            artist: "Artist".into(),
            playing: false,
            artwork: Some(vec![0x112233; 4]),
            pos_secs: 12.0,
            duration: 200,
            app: "spotify".into(),
            lyrics_allowed: true,
        };
        assert!(should_send_snapshot(&mut last_sent, &track));

        // Subsequent poll for the same paused track carries artwork: None and must dedupe.
        track.artwork = None;
        assert!(!should_send_snapshot(&mut last_sent, &track));

        // Playback toggle, position progress, and lyrics_allowed flips must emit.
        track.playing = true;
        assert!(should_send_snapshot(&mut last_sent, &track));
        assert!(!should_send_snapshot(&mut last_sent, &track));

        track.pos_secs = 13.0;
        assert!(should_send_snapshot(&mut last_sent, &track));

        track.lyrics_allowed = false;
        assert!(should_send_snapshot(&mut last_sent, &track));
    }
}
