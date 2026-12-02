//! Time-synced lyrics from LRCLIB (https://lrclib.net), falling back to NetEase Cloud Music's
//! public web API when LRCLIB has none, fetched on a worker thread.
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{RuntimeType, HSTRING};
use windows::Foundation::{
    AsyncOperationWithProgressCompletedHandler, AsyncStatus, IAsyncOperationWithProgress, Uri,
};
use windows::Web::Http::Filters::{
    HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior, HttpCookieUsageBehavior,
};
use windows::Web::Http::HttpClient;

const HTTP_TIMEOUT: Duration = Duration::from_secs(8);

enum WaitOutcome<T> {
    Done(Option<T>),
    Preempted(Request),
    Disconnected,
}

enum FetchOutcome {
    Done(Status),
    Preempted(Request),
    Disconnected,
}

pub struct Line {
    pub time: f64,
    pub text: String,
}

pub enum Status {
    Loading,
    /// LRCLIB answered "server is busy"; the worker keeps retrying.
    Busy,
    Synced(Vec<Line>),
    /// LRCLIB only has unsynced text for this track.
    Plain(Vec<String>),
    Instrumental,
    NotFound,
    Failed,
    /// Lyrics are intentionally skipped for this source (e.g. excluded browser site).
    Unsupported,
}

pub struct Request {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: i64,
    /// Skip the disk cache (a manual retry).
    pub fresh: bool,
}

pub struct Reply {
    pub key: String,
    pub status: Status,
}

/// Worker that answers lyric requests; only the newest pending request is fetched.
pub fn start() -> (Sender<Request>, Receiver<Reply>) {
    let (req_tx, req_rx) = mpsc::channel::<Request>();
    let (reply_tx, reply_rx) = mpsc::channel();
    thread::spawn(move || {
        let mut client: Option<HttpClient> = None;
        let mut pending = req_rx.recv().ok();
        while let Some(mut req) = pending.take() {
            while let Ok(newer) = req_rx.try_recv() {
                req = newer;
            }
            if !req.fresh {
                if let Some(status) = read_cache(&req) {
                    if reply_tx
                        .send(Reply {
                            key: req.key,
                            status,
                        })
                        .is_err()
                    {
                        break;
                    }
                    pending = req_rx.recv().ok();
                    continue;
                }
            }
            if client.is_none() {
                client = http_client();
            }
            // LRCLIB answers 503 when it is overloaded, sometimes for minutes: retry with growing
            // gaps for about ten minutes, and drop the work as soon as a newer track is requested.
            let mut status = Status::Failed;
            for (attempt, delay) in [0u64, 2, 5, 12, 25, 45, 60, 60, 60, 60, 60, 60, 60, 60, 60]
                .into_iter()
                .enumerate()
            {
                if attempt == 1
                    && reply_tx
                        .send(Reply {
                            key: req.key.clone(),
                            status: Status::Busy,
                        })
                        .is_err()
                {
                    return;
                }
                if delay > 0 {
                    match req_rx.recv_timeout(Duration::from_secs(delay)) {
                        Ok(newer) => {
                            pending = Some(newer);
                            break;
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                status = match &client {
                    Some(client) => match fetch_with(client, &req, Some(&req_rx)) {
                        FetchOutcome::Done(s) => s,
                        FetchOutcome::Preempted(newer) => {
                            pending = Some(newer);
                            break;
                        }
                        FetchOutcome::Disconnected => return,
                    },
                    None => Status::Failed,
                };
                if matches!(status, Status::Failed) {
                    crate::diagnostics::limited_error(
                        "lyrics",
                        "Lyrics lookup failed; retrying with backoff; track metadata omitted",
                    );
                }
                if !matches!(status, Status::Failed) {
                    break;
                }
            }
            if pending.is_some() {
                continue;
            }
            write_cache(&req, &status);
            if reply_tx
                .send(Reply {
                    key: req.key,
                    status,
                })
                .is_err()
            {
                break;
            }
            pending = req_rx.recv().ok();
        }
    });
    (req_tx, reply_rx)
}

/// LRCLIB first; NetEase only when LRCLIB has no synced lyrics or is unreachable. NetEase is an
/// unofficial API, so its errors and misses just keep LRCLIB's answer (and its retries).
fn fetch_with(
    client: &HttpClient,
    req: &Request,
    cancel_rx: Option<&Receiver<Request>>,
) -> FetchOutcome {
    let status = match lrclib_with(client, req, cancel_rx) {
        FetchOutcome::Done(s) => s,
        other => return other,
    };
    match status {
        Status::NotFound | Status::Plain(_) | Status::Failed => {
            match netease_with(client, req, cancel_rx) {
                WaitOutcome::Done(Some(s)) => FetchOutcome::Done(s),
                WaitOutcome::Done(None) => FetchOutcome::Done(status),
                WaitOutcome::Preempted(newer) => FetchOutcome::Preempted(newer),
                WaitOutcome::Disconnected => FetchOutcome::Disconnected,
            }
        }
        _ => FetchOutcome::Done(status),
    }
}

#[cfg(test)]
fn fetch(client: &HttpClient, req: &Request) -> Status {
    match fetch_with(client, req, None) {
        FetchOutcome::Done(s) => s,
        _ => Status::Failed,
    }
}

fn lrclib_urls(req: &Request) -> Vec<String> {
    let mut get = format!(
        "https://lrclib.net/api/get?artist_name={}&track_name={}",
        encode(&req.artist),
        encode(&req.title)
    );
    if !req.album.is_empty() {
        get += &format!("&album_name={}", encode(&req.album));
    }
    if req.duration > 0 {
        get += &format!("&duration={}", req.duration);
    }
    let (title, artist) = (clean_title(&req.title), primary_artist(&req.artist));
    let mut urls = vec![
        get,
        format!(
            "https://lrclib.net/api/search?track_name={}&artist_name={}",
            encode(&req.title),
            encode(&req.artist)
        ),
    ];
    let push_unique = |urls: &mut Vec<String>, u: String| {
        if !urls.contains(&u) {
            urls.push(u);
        }
    };
    // Titles like "Song (feat. X) - Remastered 2011" or "A, B & C" artists rarely match exactly.
    if title != req.title || artist != req.artist {
        push_unique(
            &mut urls,
            format!(
                "https://lrclib.net/api/search?track_name={}&artist_name={}",
                encode(&title),
                encode(&artist)
            ),
        );
    }
    push_unique(
        &mut urls,
        format!(
            "https://lrclib.net/api/search?q={}",
            encode(&format!("{} {}", artist, title))
        ),
    );
    for (parsed_artist, parsed_title) in split_fallback_pairs(&req.title) {
        if parsed_artist != artist || parsed_title != title {
            push_unique(
                &mut urls,
                format!(
                    "https://lrclib.net/api/search?track_name={}&artist_name={}",
                    encode(&parsed_title),
                    encode(&parsed_artist)
                ),
            );
            push_unique(
                &mut urls,
                format!(
                    "https://lrclib.net/api/search?q={}",
                    encode(&format!("{} {}", parsed_artist, parsed_title))
                ),
            );
        }
    }
    urls
}

/// Tries an exact `/get`, then progressively looser artist-matched searches, and finally a strict
/// title+duration fallback for artist rebrands (e.g. `Jace!` <-> `iayze`), stopping at the first
/// synced (or instrumental) answer. An overloaded server is only reported as `Failed`, never as
/// "not found", so the worker keeps retrying.
fn lrclib_with(
    client: &HttpClient,
    req: &Request,
    cancel_rx: Option<&Receiver<Request>>,
) -> FetchOutcome {
    let urls = lrclib_urls(req);

    let (mut plain, mut unreachable): (Option<Vec<String>>, usize) = (None, 0);
    for url in urls {
        let resp = match http_get_with(client, &url, cancel_rx) {
            WaitOutcome::Done(r) => r,
            WaitOutcome::Preempted(newer) => return FetchOutcome::Preempted(newer),
            WaitOutcome::Disconnected => return FetchOutcome::Disconnected,
        };
        match classify_for(resp, req, true) {
            Some(status @ (Status::Synced(_) | Status::Instrumental)) => {
                return FetchOutcome::Done(status);
            }
            Some(Status::Plain(lines)) if plain.is_none() && !lines.is_empty() => {
                plain = Some(lines);
            }
            Some(_) => {}
            // Twice busy means the whole API is overloaded; looser searches would be busy too.
            None if unreachable == 1 => {
                return FetchOutcome::Done(match plain {
                    Some(lines) => Status::Plain(lines),
                    None => Status::Failed,
                });
            }
            None => unreachable += 1,
        }
    }
    if req.duration > 0 {
        let title = clean_title(&req.title);
        if !title.is_empty() {
            let url = format!(
                "https://lrclib.net/api/search?track_name={}",
                encode(&title)
            );
            let resp = match http_get_with(client, &url, cancel_rx) {
                WaitOutcome::Done(r) => r,
                WaitOutcome::Preempted(newer) => return FetchOutcome::Preempted(newer),
                WaitOutcome::Disconnected => return FetchOutcome::Disconnected,
            };
            match classify_for(resp, req, false) {
                Some(status @ (Status::Synced(_) | Status::Instrumental)) => {
                    return FetchOutcome::Done(status);
                }
                Some(Status::Plain(lines)) if plain.is_none() && !lines.is_empty() => {
                    plain = Some(lines);
                }
                Some(_) => {}
                None => unreachable += 1,
            }
        }
    }
    FetchOutcome::Done(if let Some(lines) = plain {
        Status::Plain(lines)
    } else if unreachable > 0 {
        Status::Failed
    } else {
        Status::NotFound
    })
}

/// Searches NetEase for the track and reads its LRC; `None` when nothing matches closely or the
/// API does not answer.
fn netease_with(
    client: &HttpClient,
    req: &Request,
    cancel_rx: Option<&Receiver<Request>>,
) -> WaitOutcome<Status> {
    match netease_search_with(client, req, cancel_rx) {
        WaitOutcome::Done(Some(status)) => return WaitOutcome::Done(Some(status)),
        WaitOutcome::Done(None) => {}
        other => return other,
    }
    let clean = clean_title(&req.title);
    let primary = primary_artist(&req.artist);
    for (parsed_artist, parsed_title) in split_fallback_pairs(&req.title) {
        if parsed_title != clean || parsed_artist != primary {
            let fallback = Request {
                key: req.key.clone(),
                title: parsed_title,
                artist: parsed_artist,
                album: req.album.clone(),
                duration: req.duration,
                fresh: req.fresh,
            };
            match netease_search_with(client, &fallback, cancel_rx) {
                WaitOutcome::Done(Some(status)) => return WaitOutcome::Done(Some(status)),
                WaitOutcome::Done(None) => {}
                other => return other,
            }
        }
    }
    WaitOutcome::Done(None)
}

#[cfg(test)]
fn netease(client: &HttpClient, req: &Request) -> Option<Status> {
    match netease_with(client, req, None) {
        WaitOutcome::Done(s) => s,
        _ => None,
    }
}

fn netease_search_with(
    client: &HttpClient,
    req: &Request,
    cancel_rx: Option<&Receiver<Request>>,
) -> WaitOutcome<Status> {
    let query = format!(
        "{} {}",
        primary_artist(&req.artist),
        clean_title(&req.title)
    );
    let (code, body) = match http_get_with(
        client,
        &format!(
            "https://music.163.com/api/search/get?s={}&type=1&limit=10",
            encode(&query)
        ),
        cancel_rx,
    ) {
        WaitOutcome::Done(Some(r)) => r,
        WaitOutcome::Done(None) => return WaitOutcome::Done(None),
        WaitOutcome::Preempted(newer) => return WaitOutcome::Preempted(newer),
        WaitOutcome::Disconnected => return WaitOutcome::Disconnected,
    };
    let Some(id) = (if code == 200 {
        pick_song(&body, req)
    } else {
        None
    }) else {
        return WaitOutcome::Done(None);
    };
    let (code, body) = match http_get_with(
        client,
        &format!("https://music.163.com/api/song/lyric?id={}&lv=1&tv=-1", id),
        cancel_rx,
    ) {
        WaitOutcome::Done(Some(r)) => r,
        WaitOutcome::Done(None) => return WaitOutcome::Done(None),
        WaitOutcome::Preempted(newer) => return WaitOutcome::Preempted(newer),
        WaitOutcome::Disconnected => return WaitOutcome::Disconnected,
    };
    WaitOutcome::Done(if code == 200 {
        netease_lyrics(&body)
    } else {
        None
    })
}

/// The id of the first search result whose title, artist and length all match the request.
/// Loose matches are rejected: wrong lyrics are worse than none.
fn pick_song(json: &str, req: &Request) -> Option<u64> {
    let doc: serde_json::Value = serde_json::from_str(json).ok()?;
    let titles = [normalize(&req.title), normalize(&clean_title(&req.title))];
    let artist = normalize(&primary_artist(&req.artist));
    if artist.is_empty() {
        return None;
    }
    let songs = doc["result"]["songs"].as_array()?;
    // An exact title beats one that only matches without its "(Live)"/"- Remastered" suffix.
    let matches = |song: &serde_json::Value, exact: bool| {
        let name = song["name"].as_str().unwrap_or("");
        let named = if exact {
            normalize(name) == titles[0]
        } else {
            titles.contains(&normalize(name)) || titles.contains(&normalize(&clean_title(name)))
        };
        let by = song["artists"].as_array().is_some_and(|artists| {
            artists.iter().any(|a| {
                let a = normalize(a["name"].as_str().unwrap_or(""));
                !a.is_empty() && (a.contains(&artist) || artist.contains(&a))
            })
        });
        let ms = song["duration"].as_i64().unwrap_or(0);
        let timed =
            req.duration <= 0 || ms <= 0 || (ms as f64 / 1000. - req.duration as f64).abs() <= 3.;
        named && by && timed
    };
    songs
        .iter()
        .find(|s| matches(s, true))
        .or_else(|| songs.iter().find(|s| matches(s, false)))?["id"]
        .as_u64()
}

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .replace('\u{2019}', "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reads a NetEase `/song/lyric` reply, dropping the credit lines it puts at the top.
fn netease_lyrics(json: &str) -> Option<Status> {
    let doc: serde_json::Value = serde_json::from_str(json).ok()?;
    let text = doc["lrc"]["lyric"].as_str().unwrap_or("");
    if doc["pureMusic"].as_bool() == Some(true)
        || doc["nolyric"].as_bool() == Some(true)
        || text.contains("纯音乐")
    {
        return Some(Status::Instrumental);
    }
    let lines: Vec<Line> = parse_lrc(text)
        .into_iter()
        .filter(|l| !is_credit(&l.text))
        .collect();
    lines
        .iter()
        .any(|l| !l.text.trim().is_empty())
        .then_some(Status::Synced(lines))
}

/// "作词 : Someone", "Composer: Someone" and the like.
fn is_credit(text: &str) -> bool {
    let Some((head, _)) = text.split_once(':').or_else(|| text.split_once('：')) else {
        return false;
    };
    let roles = [
        "作词",
        "作曲",
        "编曲",
        "制作人",
        "混音",
        "母带",
        "lyricist",
        "composer",
        "arranger",
        "producer",
    ];
    roles.contains(&head.trim().to_lowercase().as_str())
}

/// 200 is an answer, 404 is "no match"; anything else (503 overload, 429, no connection) is `None`.
#[cfg_attr(not(test), allow(dead_code))]
fn classify(response: Option<(i32, String)>) -> Option<Status> {
    match response {
        Some((200, body)) => Some(parse_record(&body)),
        Some((404, _)) => Some(Status::NotFound),
        _ => None,
    }
}

fn classify_for(
    response: Option<(i32, String)>,
    req: &Request,
    require_artist: bool,
) -> Option<Status> {
    match response {
        Some((200, body)) => Some(parse_record_for(&body, req, require_artist)),
        Some((404, _)) => Some(Status::NotFound),
        _ => None,
    }
}

fn has_word_token(haystack: &str, token: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(token) {
        let start = from + pos;
        let end = start + token.len();
        let left_ok = haystack[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let right_ok = haystack[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if left_ok && right_ok {
            return true;
        }
        from = start + haystack[start..].chars().next().map_or(1, |c| c.len_utf8());
    }
    false
}

fn has_word_prefix(haystack: &str, prefix: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(prefix) {
        let start = from + pos;
        let left_ok = haystack[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        if left_ok {
            return true;
        }
        from = start + haystack[start..].chars().next().map_or(1, |c| c.len_utf8());
    }
    false
}

fn has_tempo_variant(lower: &str) -> bool {
    ["slowed", "sped up", "nightcore", "8d"]
        .iter()
        .any(|k| has_word_token(lower, k))
}

fn has_noise_keyword(lower: &str) -> bool {
    if ["remaster", "remix"]
        .iter()
        .any(|k| has_word_prefix(lower, k))
    {
        return true;
    }
    [
        "official video",
        "official music video",
        "official audio",
        "official lyric video",
        "official lyrics",
        "official mv",
        "official m/v",
        "official visualizer",
        "official",
        "lyric video",
        "lyrics video",
        "with lyrics",
        "lyrics",
        "music video",
        "visualizer",
        "audio",
        "mv",
        "m/v",
        "4k",
        "hd",
        "hq",
        "full song",
        "full audio",
        "video clip",
        "clip officiel",
        "vidéo officielle",
        "video musik resmi",
        "video musik",
        "musik video",
        "video klip resmi",
        "video klip",
        "video lirik resmi",
        "video lirik",
        "lirik video",
        "lirik lagu",
        "dengan lirik",
        "audio resmi",
        "video resmi",
        "official video klip",
        "official lirik video",
        "official lirik",
        "lirik",
        "video oficial",
        "video musical oficial",
        "video musical",
        "audio oficial",
        "video letra",
        "lyric oficial",
        "letra oficial",
        "letra",
        "offizielles video",
        "offizielles musikvideo",
        "performance video",
        "special clip",
        "live clip",
        "music clip",
        "live",
        "edit",
        "version",
        "mono",
        "stereo",
        "mix",
        "bonus",
        "deluxe",
        "topic",
    ]
    .iter()
    .any(|k| has_word_token(lower, k))
}

fn is_year_token(s: &str) -> bool {
    s.len() == 4
        && s.as_bytes().iter().all(u8::is_ascii_digit)
        && (s.starts_with("19") || s.starts_with("20"))
}

fn is_dash_noise_tail(lower: &str) -> bool {
    let lower = lower.trim();
    if lower.is_empty() {
        return false;
    }
    if has_word_prefix(lower, "remaster") {
        return true;
    }
    if lower == "remix" {
        return true;
    }
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.len() == 2
        && ((words[0] == "remix" && is_year_token(words[1]))
            || (is_year_token(words[0]) && words[1] == "remix"))
    {
        return true;
    }
    if matches!(
        lower,
        "lyrics"
            | "lirik"
            | "letra"
            | "live"
            | "visualizer"
            | "mv"
            | "m/v"
            | "4k"
            | "hd"
            | "hq"
            | "topic"
    ) {
        return true;
    }
    if [
        "live at ",
        "live from ",
        "live in ",
        "live on ",
        "prod.",
        "prod ",
        "produced by ",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
    {
        return true;
    }
    [
        "official video",
        "official music video",
        "official audio",
        "official lyric video",
        "official lyrics",
        "official mv",
        "official m/v",
        "official visualizer",
        "official clip",
        "official live",
        "lyric video",
        "lyrics video",
        "with lyrics",
        "music video",
        "full song",
        "full audio",
        "video clip",
        "clip officiel",
        "vidéo officielle",
        "video musik resmi",
        "video musik",
        "musik video",
        "video klip resmi",
        "video klip",
        "video lirik resmi",
        "video lirik",
        "lirik video",
        "lirik lagu",
        "dengan lirik",
        "audio resmi",
        "video resmi",
        "official video klip",
        "official lirik video",
        "official lirik",
        "video oficial",
        "video musical oficial",
        "video musical",
        "audio oficial",
        "video letra",
        "lyric oficial",
        "letra oficial",
        "offizielles video",
        "offizielles musikvideo",
        "performance video",
        "special clip",
        "live clip",
        "music clip",
        "live session",
        "live performance",
        "live version",
        "live acoustic",
        "radio edit",
        "single edit",
        "album edit",
        "extended edit",
        "clean edit",
        "explicit edit",
        "single version",
        "album version",
        "acoustic version",
        "explicit version",
        "clean version",
        "original version",
        "extended version",
        "instrumental version",
        "studio version",
        "mono mix",
        "stereo mix",
        "mono version",
        "stereo version",
        "extended mix",
        "club mix",
        "radio mix",
        "dub mix",
        "acoustic mix",
        "original mix",
        "club remix",
        "radio remix",
        "extended remix",
        "dj remix",
        "official remix",
        "acoustic remix",
        "dub remix",
        "original remix",
        "instrumental remix",
        "clean remix",
        "explicit remix",
        "single remix",
        "album remix",
        "studio remix",
        "dance remix",
        "live remix",
        "remix version",
        "bonus track",
        "deluxe edition",
        "deluxe version",
        "expanded edition",
        "anniversary edition",
        "special edition",
        "4k video",
        "hd video",
    ]
    .iter()
    .any(|k| has_word_token(lower, k))
}

fn find_matching_close(s: &str, open_idx: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in s[open_idx..].char_indices() {
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(open_idx + offset);
            }
        }
    }
    None
}

fn trim_trailing_separator(s: &mut String) {
    loop {
        s.truncate(s.trim_end().len());
        let cut = [" -", " –", " —", " |"]
            .iter()
            .find_map(|sep| s.strip_suffix(sep).map(|rest| rest.len()));
        match cut {
            Some(new_len) => s.truncate(new_len),
            None => break,
        }
    }
}

fn strip_title_tags(title: &str, strip_tempo: bool) -> String {
    let mut s = title.to_string();
    while let Some(i) = s.rfind(" | ") {
        let tail = s[i + 3..].trim().to_ascii_lowercase();
        let tempo = has_tempo_variant(&tail);
        if (strip_tempo && tempo) || (!tempo && is_dash_noise_tail(&tail)) {
            s.truncate(i);
        } else {
            break;
        }
    }
    let mut removed_bracket = false;
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut from = 0;
        while let Some(start) = s[from..].find(open).map(|i| i + from) {
            let Some(end) = find_matching_close(&s, start, open, close) else {
                break;
            };
            let inner = s[start + open.len_utf8()..end].trim().to_ascii_lowercase();
            let featured = [
                "feat",
                "ft.",
                "ft ",
                "with ",
                "prod.",
                "prod ",
                "produced by ",
            ]
            .iter()
            .any(|k| inner.starts_with(k));
            let tempo = has_tempo_variant(&inner);
            if (strip_tempo && tempo) || (!tempo && (featured || has_noise_keyword(&inner))) {
                s.replace_range(start..end + close.len_utf8(), "");
                removed_bracket = true;
            } else {
                from = end + close.len_utf8();
            }
        }
    }
    if removed_bracket {
        trim_trailing_separator(&mut s);
    }
    loop {
        let cut = [" - ", " – ", " — "]
            .iter()
            .filter_map(|sep| s.rfind(sep).map(|i| (i, sep.len())))
            .max_by_key(|&(i, _)| i);
        let Some((i, sep_len)) = cut else {
            break;
        };
        let tail = s[i + sep_len..].trim().to_ascii_lowercase();
        let tempo = has_tempo_variant(&tail);
        if (strip_tempo && tempo) || (!tempo && is_dash_noise_tail(&tail)) {
            s.truncate(i);
        } else {
            break;
        }
    }
    if removed_bracket {
        trim_trailing_separator(&mut s);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Drops featured artists and edition/YouTube noise suffixes:
/// "Song (feat. X) - Remastered 2011" -> "Song",
/// "Yellow (Official Music Video)" -> "Yellow", while preserving tempo variants like "(slowed + reverb)".
pub fn clean_title(title: &str) -> String {
    let cleaned = strip_title_tags(title, false);
    if cleaned.is_empty() {
        title.to_string()
    } else {
        cleaned
    }
}

/// Strips YouTube channel suffixes like " - Topic", " Official", and "VEVO", as well as trailing
/// SoundCloud/social handle parentheticals like " (@handle)", when an artist stem remains.
pub fn clean_artist(artist: &str) -> String {
    let mut s = artist.trim();
    loop {
        let lower = s.to_ascii_lowercase();
        let stripped_suffix = [" - topic", " - official", " official", " vevo", "vevo"]
            .iter()
            .find_map(|sfx| {
                if lower.ends_with(sfx) {
                    let stem = s[..s.len() - sfx.len()].trim();
                    (!stem.is_empty()).then_some(stem)
                } else {
                    None
                }
            });
        if let Some(next) = stripped_suffix {
            s = next;
            continue;
        }
        let stripped_handle = [('(', ')'), ('[', ']')].iter().find_map(|&(open, close)| {
            let inner_and_before = s.strip_suffix(close)?;
            let open_idx = inner_and_before.rfind(open)?;
            let inner = inner_and_before[open_idx + open.len_utf8()..].trim();
            if inner.starts_with('@') && inner.len() > 1 {
                let stem = s[..open_idx].trim();
                (!stem.is_empty()).then_some(stem)
            } else {
                None
            }
        });
        match stripped_handle {
            Some(next) => s = next,
            None => break,
        }
    }
    s.to_string()
}

/// The first of several credited artists: "A, B & C feat. D" -> "A".
pub fn primary_artist(artist: &str) -> String {
    let cleaned = clean_artist(artist);
    let lower = cleaned.to_ascii_lowercase();
    let cut = [", ", " & ", " feat", " ft.", " x ", "; ", " and "]
        .iter()
        .filter_map(|sep| lower.find(sep))
        .min();
    let first = cut.map_or(cleaned.as_str(), |i| &cleaned[..i]).trim();
    let first = clean_artist(first);
    if first.is_empty() {
        cleaned
    } else {
        first
    }
}

/// Splits a YouTube-style "Artist - Title (Official Video)" into `Some((artist, title))`,
/// rejecting pure edition/video/tempo tails so "Song - Remastered 2011" is never split.
pub fn split_title_artist(title: &str) -> Option<(String, String)> {
    let cleaned = clean_title(title);
    let sep = [" - ", " – ", " — "]
        .iter()
        .filter_map(|s| cleaned.find(s).map(|i| (i, s.len())))
        .min_by_key(|&(i, _)| i)?;
    let raw_left = cleaned[..sep.0].trim();
    let raw_right = cleaned[sep.0 + sep.1..].trim();
    if raw_left.is_empty() || raw_right.is_empty() {
        return None;
    }
    let right_stripped = strip_title_tags(raw_right, true);
    let right_stripped_lower = right_stripped.to_ascii_lowercase();
    if right_stripped_lower.is_empty()
        || has_tempo_variant(&right_stripped_lower)
        || is_dash_noise_tail(&right_stripped_lower)
    {
        return None;
    }
    let artist = primary_artist(raw_left);
    let track = clean_title(raw_right);
    if artist.is_empty() || track.is_empty() {
        return None;
    }
    Some((artist, track))
}

/// Returns ordered `(artist, track)` fallback candidates from a YouTube-style title.
/// Includes the full split first, followed by the leading track segment when a third
/// trailing metadata segment remains (e.g. `"Artist - Song - Album Name"` or `"Artist - Song | Extra"`).
fn split_fallback_pairs(title: &str) -> Vec<(String, String)> {
    let Some((artist, track)) = split_title_artist(title) else {
        return Vec::new();
    };
    let mut pairs = vec![(artist.clone(), track.clone())];
    if !has_tempo_variant(&track.to_ascii_lowercase()) {
        if let Some(i) = [" - ", " – ", " — ", " | "]
            .iter()
            .filter_map(|sep| track.find(sep))
            .min()
        {
            let head = clean_title(track[..i].trim());
            let head_stripped = strip_title_tags(&head, true).to_ascii_lowercase();
            if !head.is_empty()
                && head != track
                && !head_stripped.is_empty()
                && !has_tempo_variant(&head_stripped)
                && !is_dash_noise_tail(&head_stripped)
            {
                pairs.push((artist, head));
            }
        }
    }
    pairs
}

/// `%APPDATA%\Wisp\lyrics\<hash>.lrc`, keyed by title and artist.
fn cache_path(req: &Request) -> Option<std::path::PathBuf> {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in format!(
        "{}\0{}",
        req.title.to_lowercase(),
        req.artist.to_lowercase()
    )
    .bytes()
    {
        hash = (hash ^ b as u64).wrapping_mul(0x100000001b3);
    }
    crate::tasks::data_path("lyrics").map(|dir| dir.join(format!("{:016x}.lrc", hash)))
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// "Not found" is kept for a day so new LRCLIB uploads show up; failures are never cached.
const NOT_FOUND_TTL: u64 = 24 * 60 * 60;

fn encode_cache(status: &Status, now: u64) -> Option<String> {
    Some(match status {
        Status::Synced(lines) => {
            let mut out = String::from("#synced\n");
            for line in lines {
                let (min, sec) = ((line.time / 60.).floor(), line.time % 60.);
                out += &format!("[{:02}:{:05.2}]{}\n", min as u64, sec, line.text);
            }
            out
        }
        Status::Plain(lines) => {
            if lines.is_empty() {
                return None;
            }
            let mut out = String::from("#plain\n");
            for line in lines {
                out += line;
                out.push('\n');
            }
            out
        }
        Status::Instrumental => "#instrumental\n".into(),
        Status::NotFound => format!("#notfound {}\n", now),
        Status::Loading | Status::Busy | Status::Failed | Status::Unsupported => return None,
    })
}

fn decode_cache(src: &str, now: u64) -> Option<Status> {
    let (head, body) = src.split_once('\n').unwrap_or((src, ""));
    match head.trim() {
        "#synced" => Some(Status::Synced(parse_lrc(body)))
            .filter(|s| matches!(s, Status::Synced(l) if !l.is_empty())),
        "#plain" => {
            let lines = parse_plain(body);
            (!lines.is_empty()).then_some(Status::Plain(lines))
        }
        "#instrumental" => Some(Status::Instrumental),
        h => {
            let at: u64 = h.strip_prefix("#notfound ")?.parse().ok()?;
            (now.saturating_sub(at) < NOT_FOUND_TTL).then_some(Status::NotFound)
        }
    }
}

fn read_cache(req: &Request) -> Option<Status> {
    decode_cache(&std::fs::read_to_string(cache_path(req)?).ok()?, now_secs())
}

fn write_cache(req: &Request, status: &Status) {
    let (Some(path), Some(text)) = (cache_path(req), encode_cache(status, now_secs())) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

/// Removes expired `#notfound <timestamp>` cache files in `%APPDATA%\Wisp\lyrics`.
/// Skips larger files without reading them, so real cached lyrics are never touched.
pub fn prune_expired_cache() {
    if let Some(dir) = crate::tasks::data_path("lyrics") {
        prune_expired_cache_in(&dir, now_secs());
    }
}

fn prune_expired_cache_in(dir: &Path, now: u64) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("lrc") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() || meta.len() >= 256 {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let first = text.lines().next().unwrap_or("").trim();
        if let Some(ts) = first
            .strip_prefix("#notfound ")
            .and_then(|s| s.parse::<u64>().ok())
        {
            if now.saturating_sub(ts) >= NOT_FOUND_TTL && std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

/// Without cookies or the shared WinINet cache: once NetEase's `NMTID` cookie is sent back, its
/// search ignores the query and returns unrelated songs. We keep our own disk cache anyway.
fn http_client() -> Option<HttpClient> {
    let filter = HttpBaseProtocolFilter::new().ok()?;
    let _ = filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies);
    if let Ok(cache) = filter.CacheControl() {
        let _ = cache.SetReadBehavior(HttpCacheReadBehavior::NoCache);
        let _ = cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache);
    }
    let client = HttpClient::Create(&filter).ok()?;
    if let Ok(agent) = client.DefaultRequestHeaders().and_then(|h| h.UserAgent()) {
        let _ = agent.TryParseAdd(&HSTRING::from(concat!(
            "Wisp/",
            env!("CARGO_PKG_VERSION"),
            " (Windows notch)"
        )));
    }
    Some(client)
}

fn await_async_op<T, P>(
    op: &IAsyncOperationWithProgress<T, P>,
    deadline: Instant,
    cancel_rx: Option<&Receiver<Request>>,
) -> WaitOutcome<T>
where
    T: RuntimeType + 'static,
    P: RuntimeType + 'static,
{
    let (done_tx, done_rx) = mpsc::channel::<()>();
    if op.Status().ok() == Some(AsyncStatus::Started) {
        if op
            .SetCompleted(&AsyncOperationWithProgressCompletedHandler::new(
                move |_sender, _args| {
                    let _ = done_tx.send(());
                    Ok(())
                },
            ))
            .is_err()
        {
            if op.Status().ok() == Some(AsyncStatus::Completed) {
                return WaitOutcome::Done(op.GetResults().ok());
            }
            let _ = op.Cancel();
            return WaitOutcome::Done(None);
        }
    } else {
        let _ = done_tx.send(());
    }
    loop {
        if done_rx.try_recv().is_ok() || op.Status().ok() != Some(AsyncStatus::Started) {
            return WaitOutcome::Done(op.GetResults().ok());
        }
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            let _ = op.Cancel();
            return WaitOutcome::Done(None);
        }
        if let Some(rx) = cancel_rx {
            match rx.recv_timeout(rem.min(Duration::from_millis(20))) {
                Ok(newer) => {
                    let _ = op.Cancel();
                    return WaitOutcome::Preempted(newer);
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let _ = op.Cancel();
                    return WaitOutcome::Disconnected;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        } else {
            match done_rx.recv_timeout(rem) {
                Ok(()) => return WaitOutcome::Done(op.GetResults().ok()),
                Err(_) => {
                    let _ = op.Cancel();
                    return WaitOutcome::Done(None);
                }
            }
        }
    }
}

fn http_get_with(
    client: &HttpClient,
    url: &str,
    cancel_rx: Option<&Receiver<Request>>,
) -> WaitOutcome<(i32, String)> {
    if let Some(rx) = cancel_rx {
        match rx.try_recv() {
            Ok(newer) => return WaitOutcome::Preempted(newer),
            Err(TryRecvError::Disconnected) => return WaitOutcome::Disconnected,
            Err(TryRecvError::Empty) => {}
        }
    }
    let Ok(uri) = Uri::CreateUri(&HSTRING::from(url)) else {
        return WaitOutcome::Done(None);
    };
    let Ok(get_op) = client.GetAsync(&uri) else {
        return WaitOutcome::Done(None);
    };
    let deadline = Instant::now() + HTTP_TIMEOUT;
    let response = match await_async_op(&get_op, deadline, cancel_rx) {
        WaitOutcome::Done(Some(r)) => r,
        WaitOutcome::Done(None) => return WaitOutcome::Done(None),
        WaitOutcome::Preempted(newer) => return WaitOutcome::Preempted(newer),
        WaitOutcome::Disconnected => return WaitOutcome::Disconnected,
    };
    let Ok(code) = response.StatusCode().map(|c| c.0) else {
        return WaitOutcome::Done(None);
    };
    let Ok(read_op) = response.Content().and_then(|c| c.ReadAsStringAsync()) else {
        return WaitOutcome::Done(None);
    };
    match await_async_op(&read_op, deadline, cancel_rx) {
        WaitOutcome::Done(Some(body)) => WaitOutcome::Done(Some((code, body.to_string()))),
        WaitOutcome::Done(None) => WaitOutcome::Done(None),
        WaitOutcome::Preempted(newer) => WaitOutcome::Preempted(newer),
        WaitOutcome::Disconnected => WaitOutcome::Disconnected,
    }
}

fn parse_entry(item: &serde_json::Value) -> Status {
    if let Some(text) = item["syncedLyrics"]
        .as_str()
        .filter(|t| !t.trim().is_empty())
    {
        let lines = parse_lrc(text);
        if !lines.is_empty() {
            return Status::Synced(lines);
        }
    }
    if item["instrumental"].as_bool() == Some(true) {
        return Status::Instrumental;
    }
    if let Some(text) = item["plainLyrics"]
        .as_str()
        .filter(|t| !t.trim().is_empty())
    {
        let lines = parse_plain(text);
        if !lines.is_empty() {
            return Status::Plain(lines);
        }
    }
    Status::NotFound
}

fn status_tier(status: &Status) -> u8 {
    match status {
        Status::Synced(_) => 0,
        Status::Instrumental => 1,
        Status::Plain(_) => 2,
        _ => 3,
    }
}

fn lrclib_artist_matches(item_artist: &str, target_artist: &str) -> bool {
    if target_artist.is_empty() {
        return true;
    }
    let raw = normalize(item_artist);
    let primary = normalize(&primary_artist(item_artist));
    [raw, primary]
        .iter()
        .any(|a| !a.is_empty() && (a.contains(target_artist) || target_artist.contains(a.as_str())))
}

fn lrclib_title_rank(item_title: &str, raw_target: &str, clean_target: &str) -> Option<u8> {
    let n_raw = normalize(item_title);
    if n_raw.is_empty() {
        return None;
    }
    if n_raw == raw_target || n_raw == clean_target {
        return Some(0);
    }
    let n_clean = normalize(&clean_title(item_title));
    if !n_clean.is_empty() && (n_clean == raw_target || n_clean == clean_target) {
        return Some(1);
    }
    None
}

/// Validates a `/get` object or `/search` array against the requested track so LRCLIB search
/// never picks a wrong sequel/remix (e.g. `Fuck Iayze, Pt. 3` for `Fuck iayze!`).
/// When `require_artist` is `false` (the track-only rebrand fallback), requires an exact title
/// match, duration within ±3 s, and either a matching album or a multi-word title with a single
/// unique matching artist.
pub fn parse_record_for(json: &str, req: &Request, require_artist: bool) -> Status {
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(json) else {
        return Status::NotFound;
    };
    if doc.is_object() {
        return parse_entry(&doc);
    }
    let Some(items) = doc.as_array() else {
        return Status::NotFound;
    };

    let primary_raw = normalize(&req.title);
    let primary_clean = normalize(&clean_title(&req.title));
    let primary_art = normalize(&primary_artist(&req.artist));

    if require_artist {
        let mut targets = vec![(primary_raw, primary_clean, primary_art)];
        for (parsed_artist, parsed_title) in split_fallback_pairs(&req.title) {
            targets.push((
                normalize(&parsed_title),
                normalize(&clean_title(&parsed_title)),
                normalize(&primary_artist(&parsed_artist)),
            ));
        }
        let mut best: Option<((u8, u8, u8, i64), Status)> = None;
        for item in items {
            let item_title = item["trackName"]
                .as_str()
                .or_else(|| item["name"].as_str())
                .unwrap_or("");
            let item_artist = item["artistName"].as_str().unwrap_or("");
            let Some(title_rank) = targets
                .iter()
                .filter(|(_, _, art)| lrclib_artist_matches(item_artist, art))
                .filter_map(|(raw, clean, _)| lrclib_title_rank(item_title, raw, clean))
                .min()
            else {
                continue;
            };
            let status = parse_entry(item);
            let tier = status_tier(&status);
            if tier >= 3 {
                continue;
            }
            let item_dur = item["duration"].as_f64().unwrap_or(0.);
            let dur_diff = if req.duration > 0 && item_dur > 0. {
                (item_dur - req.duration as f64).abs()
            } else {
                0.
            };
            let within_5s = if dur_diff <= 5. { 0u8 } else { 1u8 };
            let key = (
                tier,
                within_5s,
                title_rank,
                (dur_diff * 100.).round() as i64,
            );
            if best.as_ref().is_none_or(|(b, _)| key < *b) {
                best = Some((key, status));
            }
        }
        return best.map_or(Status::NotFound, |(_, s)| s);
    }

    // Strict artist-rebrand fallback (`require_artist == false`): needs duration + exact title.
    if req.duration <= 0 {
        return Status::NotFound;
    }
    let req_album = normalize(&req.album);
    let mut matches: Vec<(String, bool, (u8, i64), Status)> = Vec::new();
    for item in items {
        let item_title = item["trackName"]
            .as_str()
            .or_else(|| item["name"].as_str())
            .unwrap_or("");
        if lrclib_title_rank(item_title, &primary_raw, &primary_clean) != Some(0) {
            continue;
        }
        let item_dur = item["duration"].as_f64().unwrap_or(0.);
        if item_dur <= 0. {
            continue;
        }
        let dur_diff = (item_dur - req.duration as f64).abs();
        if dur_diff > 3. {
            continue;
        }
        let status = parse_entry(item);
        let tier = status_tier(&status);
        if tier >= 3 {
            continue;
        }
        let item_artist = normalize(&primary_artist(item["artistName"].as_str().unwrap_or("")));
        let album_match = !req_album.is_empty()
            && normalize(item["albumName"].as_str().unwrap_or("")) == req_album;
        let key = (tier, (dur_diff * 100.).round() as i64);
        matches.push((item_artist, album_match, key, status));
    }
    if matches.is_empty() {
        return Status::NotFound;
    }
    if matches.iter().any(|(_, album_match, _, _)| *album_match) {
        matches.retain(|(_, album_match, _, _)| *album_match);
    } else {
        let multi_word = primary_raw.split_whitespace().count() >= 2
            || primary_clean.split_whitespace().count() >= 2;
        if !multi_word {
            return Status::NotFound;
        }
        let first_artist = &matches[0].0;
        if first_artist.is_empty() || matches.iter().any(|(a, _, _, _)| a != first_artist) {
            return Status::NotFound;
        }
    }
    matches
        .into_iter()
        .min_by_key(|(_, _, key, _)| *key)
        .map_or(Status::NotFound, |(_, _, _, s)| s)
}

/// Interprets a `/get` object or a `/search` array: synced lyrics win, then instrumental, then plain.
pub fn parse_record(json: &str) -> Status {
    if let Some(text) = json_strings(json, "syncedLyrics")
        .into_iter()
        .find(|t| !t.trim().is_empty())
    {
        let lines = parse_lrc(&text);
        if !lines.is_empty() {
            return Status::Synced(lines);
        }
    }
    if json.contains("\"instrumental\":true") {
        return Status::Instrumental;
    }
    for text in json_strings(json, "plainLyrics") {
        let lines = parse_plain(&text);
        if !lines.is_empty() {
            return Status::Plain(lines);
        }
    }
    Status::NotFound
}

/// Splits unsynced plain lyrics into trimmed non-empty lines.
pub fn parse_plain(src: &str) -> Vec<String> {
    src.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

/// `[mm:ss.xx]text` lines; a line may carry several timestamps. Metadata tags are skipped.
pub fn parse_lrc(src: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for raw in src.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            if let Some(t) = parse_stamp(&stripped[..end]) {
                times.push(t);
            }
            rest = &stripped[end + 1..];
        }
        let text = rest.trim().to_string();
        for time in times {
            lines.push(Line {
                time,
                text: text.clone(),
            });
        }
    }
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    lines
}

fn parse_stamp(tag: &str) -> Option<f64> {
    let (min, sec) = tag.split_once(':')?;
    let min: f64 = min.trim().parse().ok()?;
    let sec: f64 = sec.trim().replace(':', ".").parse().ok()?;
    Some(min * 60. + sec)
}

/// Every string value of `"key":` in the document, in order (null values are skipped).
fn json_strings(json: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{}\":", key);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(pos) = json[from..].find(&needle) {
        let start = from + pos + needle.len();
        from = start;
        let value = json[start..].trim_start();
        if let Some(body) = value.strip_prefix('"') {
            if let Some(s) = unescape(body) {
                out.push(s);
            }
        }
    }
    out
}

/// Decodes a JSON string body up to its closing quote.
fn unescape(body: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = body.chars();
    let mut pending_high: Option<u16> = None;
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'b' | 'f' => {}
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let unit = u16::from_str_radix(&hex, 16).ok()?;
                    if (0xD800..0xDC00).contains(&unit) {
                        pending_high = Some(unit);
                        continue;
                    }
                    let decoded = match pending_high.take() {
                        Some(high) => char::decode_utf16([high, unit]).next()?.ok(),
                        None => char::from_u32(unit as u32),
                    };
                    if let Some(ch) = decoded {
                        out.push(ch);
                    }
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{:02X}", b),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_with_multiple_stamps_and_metadata() {
        let lines =
            parse_lrc("[ar:Someone]\n[00:12.50]Hello\n[01:02.00][00:05.00]Again\n[00:20.00]\n");
        let got: Vec<(f64, &str)> = lines.iter().map(|l| (l.time, l.text.as_str())).collect();
        assert_eq!(
            got,
            [(5., "Again"), (12.5, "Hello"), (20., ""), (62., "Again")]
        );
    }

    #[test]
    fn reads_synced_lyrics_from_json() {
        let json = r#"{"id":1,"instrumental":false,"plainLyrics":"Hi","syncedLyrics":"[00:01.00]Café \"quoted\"\n[00:02.00]Line two"}"#;
        match parse_record(json) {
            Status::Synced(lines) => {
                assert_eq!(lines.len(), 2);
                assert_eq!(lines[0].text, "Café \"quoted\"");
            }
            _ => panic!("expected synced lyrics"),
        }
    }

    #[test]
    fn search_skips_entries_without_synced_lyrics() {
        let json =
            r#"[{"syncedLyrics":null,"plainLyrics":"x"},{"syncedLyrics":"[00:03.00]Found"}]"#;
        assert!(matches!(parse_record(json), Status::Synced(ref l) if l[0].text == "Found"));
        assert!(matches!(
            parse_record(r#"{"instrumental":true,"syncedLyrics":null}"#),
            Status::Instrumental
        ));
        assert!(matches!(
            parse_record(r#"{"plainLyrics":"words\nmore words","syncedLyrics":null}"#),
            Status::Plain(ref l) if l == &["words", "more words"]
        ));
        assert!(matches!(parse_record("[]"), Status::NotFound));
    }

    #[test]
    fn parse_plain_trims_and_skips_blank_lines() {
        assert_eq!(
            parse_plain("  Line 1 \r\n\n\n  Line 2  \r\n   "),
            vec!["Line 1", "Line 2"]
        );
        assert!(parse_plain("   \n\r\n\t ").is_empty());
    }

    #[test]
    fn plain_cache_round_trip_and_legacy_empty_miss() {
        // Legacy `#plain\n` cache files without lyrics text must be treated as a cache miss.
        assert!(decode_cache("#plain\n", 1000).is_none());
        assert!(decode_cache("#plain", 1000).is_none());
        assert!(encode_cache(&Status::Plain(Vec::new()), 1000).is_none());

        let plain = Status::Plain(vec!["First line".into(), "Second line".into()]);
        let encoded = encode_cache(&plain, 1000).unwrap();
        assert!(matches!(
            decode_cache(&encoded, 1000),
            Some(Status::Plain(ref l)) if l == &["First line", "Second line"]
        ));
    }

    #[test]
    fn overload_is_a_failure_not_a_miss() {
        let busy = r#"{"message":"The server is busy","name":"ServerOverloaded","statusCode":503}"#;
        assert!(classify(Some((503, busy.into()))).is_none());
        assert!(classify(None).is_none());
        assert!(matches!(
            classify(Some((404, String::new()))),
            Some(Status::NotFound)
        ));
        assert!(matches!(
            classify(Some((200, "[]".into()))),
            Some(Status::NotFound)
        ));
    }

    #[test]
    fn loosens_titles_and_artists() {
        assert_eq!(clean_title("Blah Blah"), "Blah Blah");
        assert_eq!(
            clean_title("Song (feat. Someone) - Remastered 2011"),
            "Song"
        );
        assert_eq!(clean_title("Track [Live at Wembley]"), "Track");
        assert_eq!(clean_title("Love (Is Strange)"), "Love (Is Strange)");
        assert_eq!(clean_title("Hey - Jude"), "Hey - Jude");
        assert_eq!(primary_artist("Joji"), "Joji");
        assert_eq!(primary_artist("Joji, Diplo"), "Joji");
        assert_eq!(primary_artist("Calvin Harris & Dua Lipa"), "Calvin Harris");
        assert_eq!(primary_artist("A Feat. B"), "A");
    }

    #[test]
    fn cache_round_trip_and_expiry() {
        let synced = Status::Synced(parse_lrc("[00:03.73]Got me feeling crazy\n[01:12.50]Again"));
        let text = encode_cache(&synced, 0).unwrap();
        match decode_cache(&text, 0) {
            Some(Status::Synced(lines)) => {
                assert_eq!(lines.len(), 2);
                assert!((lines[0].time - 3.73).abs() < 0.01 && (lines[1].time - 72.5).abs() < 0.01);
                assert_eq!(lines[0].text, "Got me feeling crazy");
            }
            _ => panic!("expected synced lyrics"),
        }
        let missing = encode_cache(&Status::NotFound, 1000).unwrap();
        assert!(matches!(
            decode_cache(&missing, 1000 + 60),
            Some(Status::NotFound)
        ));
        assert!(decode_cache(&missing, 1000 + NOT_FOUND_TTL).is_none());
        assert!(encode_cache(&Status::Failed, 0).is_none());
        assert!(decode_cache("garbage", 0).is_none());
    }

    /// Hits the real LRCLIB: `cargo test live_lrclib -- --ignored`.
    #[test]
    #[ignore]
    fn live_lrclib() {
        let client = http_client().unwrap();
        let req = Request {
            key: String::new(),
            title: "Blah Blah".into(),
            artist: "Joji".into(),
            album: String::new(),
            duration: 162,
            fresh: true,
        };
        let status = fetch(&client, &req);
        assert!(
            matches!(status, Status::Synced(_) | Status::Failed),
            "a busy server must not read as not found"
        );
        assert!(
            matches!(status, Status::Synced(_)),
            "LRCLIB was unreachable on every attempt"
        );
    }

    fn request(title: &str, artist: &str, duration: i64) -> Request {
        Request {
            key: String::new(),
            title: title.into(),
            artist: artist.into(),
            album: String::new(),
            duration,
            fresh: true,
        }
    }

    #[test]
    fn picks_only_a_close_netease_match() {
        let json = r#"{"result":{"songs":[
            {"id":1,"name":"Yellow","duration":200000,"artists":[{"name":"Coldplay"}]},
            {"id":2,"name":"Yellow","duration":266773,"artists":[{"name":"Someone Else"}]},
            {"id":3,"name":"Yellow (Live)","duration":266773,"artists":[{"name":"Coldplay"}]},
            {"id":4,"name":"Yellow","duration":266773,"artists":[{"name":"Coldplay"}]}]}}"#;
        assert_eq!(
            pick_song(json, &request("Yellow", "Coldplay", 267)),
            Some(4)
        );
        assert_eq!(
            pick_song(json, &request("Yellow [Live]", "Coldplay", 267)),
            Some(3)
        );
        assert_eq!(
            pick_song(
                json,
                &request("Yellow - Remastered 2011", "Coldplay feat. X", 0)
            ),
            Some(1)
        );
        assert_eq!(pick_song(json, &request("Yellow", "Coldplay", 280)), None);
        assert_eq!(pick_song(json, &request("Fix You", "Coldplay", 0)), None);
        assert_eq!(
            pick_song("not json", &request("Yellow", "Coldplay", 0)),
            None
        );
    }

    #[test]
    fn reads_netease_lyrics_without_credits() {
        let json = r#"{"lrc":{"lyric":"[00:00.000] 作词 : A/B\n[00:01.000] 作曲 : A\n[00:33.790]Look at the stars\n[00:36.780]Look how they shine"},"code":200}"#;
        match netease_lyrics(json) {
            Some(Status::Synced(lines)) => {
                assert_eq!(lines.len(), 2);
                assert_eq!(lines[0].text, "Look at the stars");
            }
            _ => panic!("expected synced lyrics"),
        }
        assert!(matches!(
            netease_lyrics(r#"{"pureMusic":true,"lrc":{"lyric":""}}"#),
            Some(Status::Instrumental)
        ));
        assert!(matches!(
            netease_lyrics(r#"{"lrc":{"lyric":"[00:00.00] 纯音乐，请欣赏"}}"#),
            Some(Status::Instrumental)
        ));
        assert!(netease_lyrics(r#"{"uncollected":true,"lrc":{"lyric":""}}"#).is_none());
    }

    /// Hits the real NetEase API: `cargo test live_netease -- --ignored`.
    #[test]
    #[ignore]
    fn live_netease() {
        let client = http_client().unwrap();
        let status = netease(&client, &request("Yellow", "Coldplay", 267));
        assert!(
            matches!(status, Some(Status::Synced(ref l)) if l.iter().any(|l| l.text.contains("stars")))
        );
    }

    #[test]
    fn percent_encodes_queries() {
        assert_eq!(encode("Beyoncé & Co"), "Beyonc%C3%A9%20%26%20Co");
    }

    #[test]
    fn cleans_youtube_titles_and_artists_while_preserving_tempo_variants() {
        assert_eq!(clean_title("Yellow (Official Music Video)"), "Yellow");
        assert_eq!(clean_title("Yellow [Official Audio] [4K]"), "Yellow");
        assert_eq!(clean_title("Yellow | Official Lyric Video"), "Yellow");
        assert_eq!(clean_title("Yellow - Official Video"), "Yellow");
        assert_eq!(clean_title("Nightcall (Official MV)"), "Nightcall");
        assert_eq!(
            clean_title("Coldplay - Yellow - Official Video"),
            "Coldplay - Yellow"
        );
        // Short noise tokens use word boundaries so real words stay intact.
        assert_eq!(clean_title("Song (Shadow)"), "Song (Shadow)");
        assert_eq!(clean_title("Song (Audiophile)"), "Song (Audiophile)");
        // Tempo-changing variants stay intact so synced timestamps don't drift.
        assert_eq!(
            clean_title("Yellow (slowed + reverb)"),
            "Yellow (slowed + reverb)"
        );
        assert_eq!(clean_title("Yellow (Sped Up)"), "Yellow (Sped Up)");
        assert_eq!(clean_title("Yellow (Nightcore)"), "Yellow (Nightcore)");
        assert_eq!(clean_title("Yellow (8D Audio)"), "Yellow (8D Audio)");
        assert_eq!(clean_artist("Coldplay - Topic"), "Coldplay");
        assert_eq!(clean_artist("Coldplay Official"), "Coldplay");
        assert_eq!(clean_artist("Coldplay - Official"), "Coldplay");
        assert_eq!(clean_artist("Coldplay VEVO"), "Coldplay");
        assert_eq!(clean_artist("TaylorSwiftVEVO"), "TaylorSwift");
        assert_eq!(clean_artist("VEVO"), "VEVO");
    }

    #[test]
    fn splits_youtube_artist_dash_title_without_false_splits() {
        assert_eq!(
            split_title_artist("Coldplay - Yellow (Official Music Video)"),
            Some(("Coldplay".into(), "Yellow".into()))
        );
        assert_eq!(
            split_title_artist("Daft Punk – Instant Crush (Official Audio) [HD]"),
            Some(("Daft Punk".into(), "Instant Crush".into()))
        );
        assert_eq!(
            split_title_artist("Artist — Track Name | Lyrics"),
            Some(("Artist".into(), "Track Name".into()))
        );
        assert_eq!(
            split_title_artist("Coldplay - Yellow - Official Video"),
            Some(("Coldplay".into(), "Yellow".into()))
        );
        // Edition / video / tempo suffixes after " - " are NOT split into fake artists.
        assert_eq!(split_title_artist("Yellow - Remastered 2011"), None);
        assert_eq!(split_title_artist("Yellow - Official Video"), None);
        assert_eq!(split_title_artist("Track - Official Audio"), None);
        assert_eq!(split_title_artist("Yellow - Slowed + Reverb"), None);
        assert_eq!(split_title_artist("Yellow"), None);
    }

    #[test]
    fn preserves_real_songs_with_live_stereo_audio_official_and_cleans_dangling_nested() {
        let real_songs = [
            ("Oasis - Live Forever", "Oasis", "Live Forever"),
            (
                "Gym Class Heroes - Stereo Hearts",
                "Gym Class Heroes",
                "Stereo Hearts",
            ),
            ("Madonna - Live to Tell", "Madonna", "Live to Tell"),
            ("Edward Maya - Stereo Love", "Edward Maya", "Stereo Love"),
            ("LSD - Audio", "LSD", "Audio"),
            ("Artist - Official", "Artist", "Official"),
            (
                "A Tribe Called Quest - Lyrics to Go",
                "A Tribe Called Quest",
                "Lyrics to Go",
            ),
            (
                "R. Kelly - Remix to Ignition",
                "R. Kelly",
                "Remix to Ignition",
            ),
        ];
        for (raw, artist, track) in real_songs {
            assert_eq!(clean_title(raw), raw, "clean_title mangled '{raw}'");
            assert_eq!(
                split_title_artist(raw),
                Some((artist.into(), track.into())),
                "split_title_artist failed for '{raw}'"
            );
        }

        // Unambiguous edition / live-venue tails are still stripped.
        assert_eq!(clean_title("Track - Live at Wembley"), "Track");
        assert_eq!(split_title_artist("Track - Live at Wembley"), None);
        assert_eq!(clean_title("Track - Official Audio"), "Track");
        assert_eq!(split_title_artist("Track - Official Audio"), None);

        // Dangling dash before bracketed noise tags and nested parentheses.
        assert_eq!(
            clean_title("Coldplay - Yellow - (Official Video)"),
            "Coldplay - Yellow"
        );
        assert_eq!(
            split_title_artist("Coldplay - Yellow - (Official Video)"),
            Some(("Coldplay".into(), "Yellow".into()))
        );
        assert_eq!(clean_title("Coldplay - Yellow - [4K]"), "Coldplay - Yellow");
        assert_eq!(clean_title("Song (feat. Artist (Remix))"), "Song");
        assert_eq!(clean_title("Song [Live [At Wembley]]"), "Song");
        assert_eq!(clean_title("Love (Is (Strange))"), "Love (Is (Strange))");
    }

    #[test]
    fn lrclib_urls_include_youtube_split_fallback_queries() {
        let req = request("Coldplay - Yellow (Official Music Video)", "7clouds", 267);
        let urls = lrclib_urls(&req);
        assert!(urls
            .iter()
            .any(|u| u.contains("track_name=Yellow") && u.contains("artist_name=Coldplay")));
        assert!(urls.iter().any(|u| u.contains("q=Coldplay%20Yellow")));
    }

    #[test]
    fn unsupported_status_is_never_cached() {
        assert!(encode_cache(&Status::Unsupported, 0).is_none());
    }

    #[test]
    fn netease_pick_song_matches_topic_channel_and_split_youtube_title() {
        let json = r#"{"result":{"songs":[
            {"id":4,"name":"Yellow","duration":266773,"artists":[{"name":"Coldplay"}]}]}}"#;
        assert_eq!(
            pick_song(
                json,
                &request("Yellow (Official Video)", "Coldplay - Topic", 267)
            ),
            Some(4)
        );
        let yt = request("Coldplay - Yellow (Official Music Video)", "7clouds", 267);
        let (artist, title) = split_title_artist(&yt.title).unwrap();
        assert_eq!(
            pick_song(json, &request(&title, &artist, yt.duration)),
            Some(4)
        );
    }

    #[test]
    fn preserves_slowed_splits_and_remix_titles_without_false_positives() {
        // Songs with tempo variants on the right-hand side still split cleanly while keeping the tempo tag.
        let split_cases = [
            (
                "Artist - Song (Slowed + Reverb)",
                "Artist - Song (Slowed + Reverb)",
                Some(("Artist", "Song (Slowed + Reverb)")),
            ),
            (
                "Artist - Song (Sped Up) (Official Video)",
                "Artist - Song (Sped Up)",
                Some(("Artist", "Song (Sped Up)")),
            ),
            (
                "Artist - Song - Slowed + Reverb",
                "Artist - Song - Slowed + Reverb",
                Some(("Artist", "Song - Slowed + Reverb")),
            ),
            // Real tracks whose title ends with "Remix" must not be truncated to the artist name.
            (
                "Dua Lipa - Levitating Remix",
                "Dua Lipa - Levitating Remix",
                Some(("Dua Lipa", "Levitating Remix")),
            ),
            (
                "R. Kelly - Ignition Remix",
                "R. Kelly - Ignition Remix",
                Some(("R. Kelly", "Ignition Remix")),
            ),
            (
                "Usher - DJ Got Us Fallin' in Love Remix",
                "Usher - DJ Got Us Fallin' in Love Remix",
                Some(("Usher", "DJ Got Us Fallin' in Love Remix")),
            ),
            // Explicit qualifier/year dash remixes and bracketed remixes are still stripped.
            (
                "Artist - Track - Club Remix",
                "Artist - Track",
                Some(("Artist", "Track")),
            ),
            (
                "Artist - Track - Official Remix",
                "Artist - Track",
                Some(("Artist", "Track")),
            ),
            (
                "Artist - Track - 2024 Remix",
                "Artist - Track",
                Some(("Artist", "Track")),
            ),
            (
                "Artist - Track - Remix 2024",
                "Artist - Track",
                Some(("Artist", "Track")),
            ),
            (
                "Dua Lipa - Levitating (Remix)",
                "Dua Lipa - Levitating",
                Some(("Dua Lipa", "Levitating")),
            ),
        ];
        for (raw, expected_clean, expected_split) in split_cases {
            assert_eq!(clean_title(raw), expected_clean, "clean_title for '{raw}'");
            assert_eq!(
                split_title_artist(raw),
                expected_split.map(|(a, t)| (a.to_string(), t.to_string())),
                "split_title_artist for '{raw}'"
            );
        }

        // Pure tempo or bare-remix tails never split into fake artists.
        assert_eq!(
            clean_title("Yellow - (Slowed + Reverb)"),
            "Yellow - (Slowed + Reverb)"
        );
        assert_eq!(split_title_artist("Yellow - (Slowed + Reverb)"), None);
        assert_eq!(clean_title("Yellow - 8D Audio"), "Yellow - 8D Audio");
        assert_eq!(split_title_artist("Yellow - 8D Audio"), None);
        assert_eq!(split_title_artist("Yellow (slowed + reverb)"), None);
        assert_eq!(split_title_artist("Yellow (Sped Up)"), None);
        assert_eq!(split_title_artist("Yellow (Nightcore)"), None);
        assert_eq!(split_title_artist("Yellow (8D Audio)"), None);
        assert_eq!(clean_title("Track - Remix"), "Track");
        assert_eq!(split_title_artist("Track - Remix"), None);
    }

    #[test]
    fn cleans_localized_youtube_suffixes_and_multi_segment_fallbacks() {
        let cases = [
            (
                "FSTVLST - JEFFERSON - Video Musik Resmi",
                "FSTVLST - JEFFERSON",
                Some(("FSTVLST", "JEFFERSON")),
            ),
            (
                "Hindia - Evaluasi (Video Musik Resmi)",
                "Hindia - Evaluasi",
                Some(("Hindia", "Evaluasi")),
            ),
            (
                "Tulus - Monokrom | Video Lirik Resmi",
                "Tulus - Monokrom",
                Some(("Tulus", "Monokrom")),
            ),
            (
                "Nadin Amizah - Bertaut [Video Klip]",
                "Nadin Amizah - Bertaut",
                Some(("Nadin Amizah", "Bertaut")),
            ),
            (
                "Pamungkas - To The Bone - Audio Resmi",
                "Pamungkas - To The Bone",
                Some(("Pamungkas", "To The Bone")),
            ),
            (
                "Artist - Song (Video Oficial)",
                "Artist - Song",
                Some(("Artist", "Song")),
            ),
            (
                "Artist - Song - Performance Video",
                "Artist - Song",
                Some(("Artist", "Song")),
            ),
        ];
        for (raw, expected_clean, expected_split) in cases {
            assert_eq!(clean_title(raw), expected_clean, "clean_title for '{raw}'");
            assert_eq!(
                split_title_artist(raw),
                expected_split.map(|(a, t)| (a.to_string(), t.to_string())),
                "split_title_artist for '{raw}'"
            );
        }

        // Two-segment localized video tail must not split into a fake artist.
        assert_eq!(clean_title("JEFFERSON - Video Musik Resmi"), "JEFFERSON");
        assert_eq!(split_title_artist("JEFFERSON - Video Musik Resmi"), None);

        // LRCLIB queries include both clean FSTVLST - JEFFERSON and 3-segment unrecognized metadata fallback.
        let fstvlst = request("FSTVLST - JEFFERSON - Video Musik Resmi", "FSTVLST", 278);
        let urls = lrclib_urls(&fstvlst);
        assert!(
            urls.iter()
                .any(|u| u.contains("track_name=JEFFERSON&artist_name=FSTVLST")),
            "expected clean FSTVLST/JEFFERSON URL in {urls:?}"
        );

        let multi = request("Tulus - Monokrom - Album Monokrom", "Tulus", 214);
        let multi_urls = lrclib_urls(&multi);
        assert!(
            multi_urls
                .iter()
                .any(|u| u.contains("track_name=Monokrom&artist_name=Tulus")),
            "expected 3-segment fallback URL in {multi_urls:?}"
        );

        let pipe_multi = request("Hindia - Evaluasi | Album Menari", "Hindia", 195);
        let pipe_urls = lrclib_urls(&pipe_multi);
        assert!(
            pipe_urls
                .iter()
                .any(|u| u.contains("track_name=Evaluasi&artist_name=Hindia")),
            "expected pipe 3-segment fallback URL in {pipe_urls:?}"
        );

        // Tempo-variant 3-segment titles must never fall back to the normal-speed bare song title.
        let slowed = request("Coldplay - Yellow - Slowed + Reverb", "User", 310);
        let slowed_urls = lrclib_urls(&slowed);
        assert!(
            !slowed_urls
                .iter()
                .any(|u| u.contains("track_name=Yellow&artist_name=Coldplay")),
            "must not strip tempo tail into normal-speed lookup: {slowed_urls:?}"
        );
    }

    #[test]
    fn strips_producer_credits_and_artist_handles_for_soundcloud_uploads() {
        assert_eq!(clean_title("Eye (Prod. Cullen Saintracks)"), "Eye");
        assert_eq!(clean_title("Eye [prod by Cullen]"), "Eye");
        assert_eq!(clean_title("Eye (Produced by Cullen)"), "Eye");
        assert_eq!(clean_title("Eye - Prod. Cullen Saintracks"), "Eye");
        assert_eq!(clean_title("Eye (ft someone)"), "Eye");
        // Tempo variants must still be preserved even alongside producer credits.
        assert_eq!(
            clean_title("Eye (Prod. Cullen) (Slowed + Reverb)"),
            "Eye (Slowed + Reverb)"
        );

        assert_eq!(clean_artist("Jace! (@iayze)"), "Jace!");
        assert_eq!(clean_artist("Artist [@handle]"), "Artist");
        assert_eq!(clean_artist("@iayze"), "@iayze");
        assert_eq!(primary_artist("Jace! (@iayze)"), "Jace!");

        let sc = request("Eye (Prod. Cullen Saintracks)", "Jace! (@iayze)", 118);
        let urls = lrclib_urls(&sc);
        assert!(
            urls.iter()
                .any(|u| u.contains("track_name=Eye&artist_name=Jace%21")),
            "expected cleaned SoundCloud URL in {urls:?}"
        );
    }

    #[test]
    fn lrclib_search_rejects_wrong_sequels_prefers_closest_duration_and_handles_artist_rebrands() {
        // LRCLIB artist search for "Fuck iayze!" by "Jace!" returns Pt. 3 / Pt. 2 / Pt. 4 —
        // all must be rejected instead of returning the wrong sequel's lyrics.
        let wrong_sequels = r#"[
            {"id":12337993,"trackName":"Fuck Iayze, Pt. 3","artistName":"Jace!","duration":132.0,"syncedLyrics":"[00:01.00]Wrong Pt 3"},
            {"id":23263342,"trackName":"Fuck iayze, Pt. 2 (Dear Dad)","artistName":"Jace!","duration":121.0,"syncedLyrics":"[00:01.00]Wrong Pt 2"},
            {"id":10910659,"trackName":"Let\u2019s Diss Jace (Fuck iayze 4)","artistName":"Jace!","duration":119.0,"syncedLyrics":"[00:01.00]Wrong Pt 4"}
        ]"#;
        let req = request("Fuck iayze!", "Jace!", 142);
        assert!(matches!(
            parse_record_for(wrong_sequels, &req, true),
            Status::NotFound
        ));

        // Track-only rebrand fallback finds exact title "Fuck iayze!" under old artist "iayze"
        // (143 s vs 142 s) while still ignoring Pt. 2/3/4.
        let rebrand_results = r#"[
            {"id":14029506,"trackName":"Fuck iayze!","artistName":"iayze","duration":143.0,"syncedLyrics":"[00:01.00]Right track"},
            {"id":12337993,"trackName":"Fuck Iayze, Pt. 3","artistName":"Jace!","duration":132.0,"syncedLyrics":"[00:01.00]Wrong Pt 3"}
        ]"#;
        assert!(matches!(
            parse_record_for(rebrand_results, &req, false),
            Status::Synced(ref l) if l[0].text == "Right track"
        ));

        // Generic single-word titles without matching album must NOT match an unrelated artist.
        let generic_req = request("Home", "Indie Artist", 200);
        let generic_results = r#"[
            {"id":1,"trackName":"Home","artistName":"Other Band","duration":200.0,"syncedLyrics":"[00:01.00]Other song"}
        ]"#;
        assert!(matches!(
            parse_record_for(generic_results, &generic_req, false),
            Status::NotFound
        ));

        // Multiple matching durations with same artist+title pick the closest duration (118 s over 120 s).
        let eye_req = request("Eye", "Jace!", 118);
        let eye_results = r#"[
            {"id":1,"trackName":"Eye","artistName":"Jace!","duration":120.0,"syncedLyrics":"[00:01.00]2:00 version"},
            {"id":2,"trackName":"Eye","artistName":"Jace!","duration":118.0,"syncedLyrics":"[00:01.00]1:58 version"}
        ]"#;
        assert!(matches!(
            parse_record_for(eye_results, &eye_req, true),
            Status::Synced(ref l) if l[0].text == "1:58 version"
        ));
    }

    #[test]
    fn prune_expired_cache_removes_only_expired_notfound() {
        let dir = std::env::temp_dir().join(format!("wisp-lyrics-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let now = 1_700_100_000u64;
        let expired = dir.join("expired.lrc");
        let fresh = dir.join("fresh.lrc");
        let synced = dir.join("synced.lrc");
        let other = dir.join("note.txt");
        std::fs::write(
            &expired,
            format!("#notfound {}\n", now - NOT_FOUND_TTL - 10),
        )
        .unwrap();
        std::fs::write(&fresh, format!("#notfound {}\n", now - 60)).unwrap();
        std::fs::write(&synced, "#synced\n[00:01.00]Hello\n").unwrap();
        std::fs::write(&other, format!("#notfound {}\n", now - NOT_FOUND_TTL - 10)).unwrap();

        let removed = prune_expired_cache_in(&dir, now);
        assert_eq!(removed, 1);
        assert!(!expired.exists());
        assert!(fresh.exists());
        assert!(synced.exists());
        assert!(other.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
