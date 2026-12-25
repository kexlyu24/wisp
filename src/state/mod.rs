//! Application `State` struct, constructor, teardown, and domain submodules.

mod advance;
mod layout;
mod music;
mod pages;
mod settings_shelf;

pub(crate) use layout::*;
pub(crate) use settings_shelf::*;

use crate::*;

#[derive(Clone, Debug)]
pub(crate) struct ShelfItem {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) ext: String,
    pub(crate) size_str: String,
    pub(crate) is_dir: bool,
    pub(crate) children: Vec<ShelfItem>,
}
impl ShelfItem {
    pub(crate) fn is_group(&self) -> bool {
        !self.children.is_empty()
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FileKind {
    Folder,
    Image,
    Audio,
    Code,
    Archive,
    Document,
    Generic,
}
#[derive(Clone)]
pub(crate) struct DismissingNotice {
    pub(crate) notice: notify::Notice,
    pub(crate) y: f64,
    pub(crate) progress: f64,
    pub(crate) velocity: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct QuickDrag {
    pub(crate) idx: usize,
    pub(crate) sx: f64,
    pub(crate) sy: f64,
    pub(crate) start_scroll_y: f64,
    pub(crate) active: bool,
}
pub(crate) struct QuickCardMotion {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) vx: f64,
    pub(crate) vy: f64,
}
pub(crate) const QUICK_Y0: f64 = 86.;
pub(crate) const QUICK_ROWS: usize = 3;
pub(crate) const QUICK_CARD_W: f64 = 190.;
pub(crate) const QUICK_CARD_H: f64 = 44.;
pub(crate) const QUICK_CARD_GAP_X: f64 = 12.;
pub(crate) const QUICK_CARD_GAP_Y: f64 = 8.;
pub(crate) const QUICK_ROW_STEP: f64 = QUICK_CARD_H + QUICK_CARD_GAP_Y;
pub(crate) const QUICK_CMD_LIMIT: usize = 512;
pub(crate) const QUICK_BROWSE_X: f64 = 36.;
pub(crate) const QUICK_BROWSE_W: f64 = 78.;
pub(crate) const QUICK_DRAG_SCROLL_TOP_Y: f64 = 106.;
pub(crate) const QUICK_DRAG_SCROLL_BOT_Y: f64 = 214.;
pub(crate) const QUICK_DRAG_SCROLL_CARD_TOP_Y: f64 = QUICK_Y0 - 2.;
pub(crate) const QUICK_DRAG_SCROLL_CARD_BOT_Y: f64 =
    QUICK_Y0 + 2. * QUICK_ROW_STEP + QUICK_CARD_H + 2.;
pub(crate) const QUICK_DRAG_SCROLL_DELAY: f64 = 0.11;
pub(crate) const QUICK_DRAG_SCROLL_SLOW: f64 = 0.19;
pub(crate) const QUICK_DRAG_SCROLL_FAST: f64 = 0.10;
pub(crate) const QUICK_DRAG_OVERSHOOT_X: f64 = 64.;
pub(crate) fn quick_max_scroll(count: usize) -> usize {
    count.div_ceil(2).saturating_sub(QUICK_ROWS)
}
pub(crate) fn quick_card_pos(slot: usize) -> (f64, f64) {
    let col = slot % 2;
    let row = slot / 2;
    (
        24. + col as f64 * (QUICK_CARD_W + QUICK_CARD_GAP_X),
        QUICK_Y0 + row as f64 * QUICK_ROW_STEP,
    )
}
pub(crate) fn quick_preview_slot(idx: usize, from: usize, to: Option<usize>) -> usize {
    match to {
        Some(to) if from < to && idx > from && idx <= to => idx - 1,
        Some(to) if from > to && idx >= to && idx < from => idx + 1,
        _ => idx,
    }
}
pub(crate) fn quick_drop_target(x: f64, y: f64, start_idx: usize, count: usize) -> Option<usize> {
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
pub(crate) fn quick_drag_scroll_zone(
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
pub(crate) fn quick_drag_drop_target(
    x: f64,
    y: f64,
    start_idx: usize,
    count: usize,
) -> Option<usize> {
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
pub(crate) fn quick_card_edge_fade(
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

pub(crate) struct State {
    pub(crate) expanded: bool,
    pub(crate) progress: f64,
    pub(crate) velocity: f64,
    pub(crate) play_progress: f64,
    pub(crate) play_velocity: f64,
    pub(crate) reduced_motion: bool,
    pub(crate) scale: f64,
    pub(crate) monitors: Vec<monitor::Monitor>,
    /// Bounds of the monitor the notch lives on. Layout works relative to its top-left corner.
    pub(crate) screen: Rect,
    pub(crate) fonts: [Handle; 8],
    pub(crate) ticks: u32,
    pub(crate) smoke: bool,
    pub(crate) verified: bool,
    pub(crate) smoke_shelf_verified: bool,
    pub(crate) smoke_drag_verified: bool,
    pub(crate) drop_target: *mut DropTarget,
    pub(crate) media: media::Media,
    pub(crate) receiver: std::sync::mpsc::Receiver<media::Media>,
    pub(crate) hover: i32,
    pub(crate) pressed: i32,
    pub(crate) clock: std::time::Instant,
    pub(crate) last_frame: std::time::Instant,
    pub(crate) dc: Handle,
    pub(crate) bitmap: Handle,
    pub(crate) original: Handle,
    pub(crate) pixels: *mut u32,
    pub(crate) stride: usize,
    pub(crate) text_buffer: std::cell::RefCell<Vec<u16>>,
    pub(crate) text_cache: std::cell::RefCell<TextCache>,
    pub(crate) icon_cache: std::cell::RefCell<IconCache>,
    pub(crate) renderer: Option<render::Renderer>,
    pub(crate) running: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(crate) pace: std::sync::Arc<std::sync::atomic::AtomicU8>,
    pub(crate) wake: std::sync::Arc<WakeEvent>,
    pub(crate) menu_active: bool,
    pub(crate) modal_dialog_open: bool,
    pub(crate) last_minute: u16,
    pub(crate) last_caret_phase: i64,
    pub(crate) shelf_items: Vec<ShelfItem>,
    pub(crate) active_tab: usize,
    pub(crate) tab_from: usize,
    pub(crate) tab_to: usize,
    pub(crate) tab_t: f64,
    pub(crate) tab_vel: f64,
    pub(crate) panel_w: f64,
    pub(crate) panel_vel: f64,
    pub(crate) wheel_acc: f64,
    pub(crate) todos: Vec<tasks::Todo>,
    pub(crate) todo_input: String,
    pub(crate) todo_editor: todo_input::Editor,
    pub(crate) input_editors: [todo_input::Editor; 4],
    pub(crate) todo_editing: bool,
    pub(crate) todo_scroll: usize,
    pub(crate) quick_items: Vec<tasks::QuickItem>,
    pub(crate) quick_input: String,
    pub(crate) quick_editing: bool,
    pub(crate) quick_scroll: usize,
    pub(crate) quick_scroll_pos: f64,
    pub(crate) quick_scroll_vel: f64,
    pub(crate) quick_drag: Option<QuickDrag>,
    pub(crate) quick_pointer: (f64, f64),
    pub(crate) quick_drag_hover: Option<usize>,
    pub(crate) quick_settling: Option<usize>,
    pub(crate) quick_drag_lift: f64,
    pub(crate) quick_drag_lift_v: f64,
    pub(crate) quick_drag_scroll_dir: i8,
    pub(crate) quick_drag_scroll_t: f64,
    pub(crate) quick_motion: Vec<QuickCardMotion>,
    pub(crate) quick_add_mode: bool,
    pub(crate) quick_add_t: f64,
    pub(crate) quick_add_tv: f64,
    pub(crate) quick_name_input: String,
    pub(crate) quick_cmd_input: String,
    pub(crate) quick_add_field: usize,
    pub(crate) calendar: tasks::CalendarState,
    pub(crate) cal_input: String,
    pub(crate) cal_editing: bool,
    pub(crate) cal_editing_id: Option<u64>,
    /// The composer's time in minutes after midnight; None is all day.
    pub(crate) cal_time: Option<u32>,
    /// End time of the event being edited, kept unless a new one is typed.
    pub(crate) cal_end: String,
    /// Composer unfold (0 closed, 1 open) and the day's list fade-in after a date change.
    pub(crate) compose_t: f64,
    pub(crate) compose_v: f64,
    pub(crate) agenda_t: f64,
    pub(crate) agenda_v: f64,
    /// The date whose list `agenda_t` animates in.
    pub(crate) agenda_key: (i32, u32, u32),
    pub(crate) cal_scroll: usize,
    pub(crate) pomo: tasks::Pomodoro,
    pub(crate) pomo_anim: PomoAnim,
    pub(crate) music_anim: MusicAnim,
    pub(crate) cal_anim: CalAnim,
    pub(crate) todo_anim: TodoAnim,
    pub(crate) shelf_anim: ShelfAnim,
    pub(crate) quick_anim: QuickAnim,
    pub(crate) notif_anim: NotifAnim,
    pub(crate) ui_animating: bool,
    pub(crate) timer_t: f64,
    pub(crate) timer_vel: f64,
    pub(crate) alert_until: Option<std::time::Instant>,
    pub(crate) last_pomo_sec: i64,
    pub(crate) lyrics_tx: Option<std::sync::mpsc::Sender<lyrics::Request>>,
    pub(crate) lyrics_rx: Option<std::sync::mpsc::Receiver<lyrics::Reply>>,
    pub(crate) lyrics_key: String,
    pub(crate) lyrics: lyrics::Status,
    pub(crate) lyrics_on: bool,
    pub(crate) lyrics_t: f64,
    pub(crate) lyrics_tv: f64,
    pub(crate) lyric_scroll: f64,
    pub(crate) lyric_vel: f64,
    pub(crate) lyric_view_scroll: f64,
    pub(crate) lyric_view_vel: f64,
    pub(crate) lyric_manual_until: Option<std::time::Instant>,
    pub(crate) lyric_manual_target: f64,
    pub(crate) lyric_follow_t: f64,
    pub(crate) lyric_follow_tv: f64,
    pub(crate) lyric_heights: std::cell::RefCell<Vec<f64>>,
    pub(crate) lyric_tops: std::cell::RefCell<Vec<f64>>,
    pub(crate) lyric_hits: std::cell::RefCell<Vec<(f64, f64, usize)>>,
    pub(crate) play_pos: f64,
    pub(crate) panel_h: f64,
    pub(crate) panel_hv: f64,
    pub(crate) volume: volume::Volume,
    pub(crate) vol_level: f32,
    pub(crate) vol_muted: bool,
    pub(crate) vol_drag: bool,
    pub(crate) vol_checked: Option<std::time::Instant>,
    pub(crate) vol_refreshed: Option<std::time::Instant>,
    pub(crate) clyric_t: f64,
    pub(crate) clyric_tv: f64,
    pub(crate) lyric_w: f64,
    pub(crate) lyric_wv: f64,
    pub(crate) lyric_w_target: f64,
    pub(crate) clyric_key: (i64, bool),
    pub(crate) last_sample: f64,
    pub(crate) dragging_out: bool,
    pub(crate) shelf_saved: String,
    pub(crate) shelf_dirty: bool,
    pub(crate) shelf_load_rx: Option<std::sync::mpsc::Receiver<(Vec<ShelfItem>, String)>>,
    pub(crate) tray: Option<tray::Tray>,
    pub(crate) shelf_scroll: f64,
    pub(crate) shelf_hover: i32,
    pub(crate) shelf_remove_hover: i32,
    pub(crate) tab_hover: i32,
    pub(crate) header_hover_last: i32,
    pub(crate) header_hover_clear_tab: usize,
    pub(crate) header_hover_panel_w: f64,
    pub(crate) header_hover_x: f64,
    pub(crate) header_hover_vx: f64,
    pub(crate) header_hover_w: f64,
    pub(crate) header_hover_vw: f64,
    pub(crate) header_hover_a: f64,
    pub(crate) header_hover_va: f64,
    pub(crate) header_item_t: [f64; HEADER_HOVER_SLOTS],
    pub(crate) header_item_v: [f64; HEADER_HOVER_SLOTS],
    pub(crate) header_hover_moving: bool,
    pub(crate) add_button_hover: bool,
    pub(crate) active_folder: Option<usize>,
    pub(crate) breadcrumb_hover: bool,
    pub(crate) drag_source: Option<usize>,
    pub(crate) drag_start_pos: (f64, f64),
    pub(crate) drag_current_pos: (f64, f64),
    pub(crate) is_dragging: bool,
    pub(crate) drag_target: Option<usize>,
    pub(crate) ole_drag_target: Option<usize>,
    pub(crate) notify_rx: Option<std::sync::mpsc::Receiver<notify::Notice>>,
    pub(crate) notify_history_rx: Option<std::sync::mpsc::Receiver<Vec<notify::Notice>>>,
    pub(crate) notify_stop: Option<notify::StopHandle>,
    pub(crate) notices: std::collections::VecDeque<notify::Notice>,
    pub(crate) notice: Option<notify::Notice>,
    pub(crate) notice_until: Option<std::time::Instant>,
    pub(crate) notice_t: f64,
    pub(crate) notice_v: f64,
    pub(crate) notice_hover: bool,
    pub(crate) notif_history: Vec<notify::Notice>,
    pub(crate) notif_scroll: usize,
    pub(crate) notif_scroll_pos: f64,
    pub(crate) notif_scroll_vel: f64,
    pub(crate) notif_unread: bool,
    pub(crate) notif_enter_t: f64,
    pub(crate) notif_enter_v: f64,
    pub(crate) notif_shift_y: f64,
    pub(crate) notif_shift_v: f64,
    pub(crate) notif_shift_idx: usize,
    pub(crate) dismissing_notifs: Vec<DismissingNotice>,
    pub(crate) notif_bell_bounce: f64,
    pub(crate) notif_bell_bounce_v: f64,
    pub(crate) notif_badge_t: f64,
    pub(crate) notif_badge_v: f64,
    pub(crate) settings: settings::Settings,
    pub(crate) main_hwnd: Hwnd,
    pub(crate) settings_win: settings_win::SettingsWindow,
    pub(crate) settings_win_moving: bool,
    pub(crate) updater: updater::Updater,
    pub(crate) web_drop_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    pub(crate) web_drop_status: String,
    pub(crate) shelf_alert: Option<String>,
    pub(crate) quick_icons: QuickIconCache,
    pub(crate) bg_custom_exists: bool,
    pub(crate) bg_custom_base: Option<(usize, usize, Vec<u32>)>,
    pub(crate) bg_custom_pixels: Option<(usize, usize, Vec<u32>)>,
    pub(crate) bg_custom_worker: Option<CustomBgWorker>,
    pub(crate) bg_custom_gen: u64,
    /// Frosted glass: the blurred, tinted capture (`BackdropFrame`) of what is behind the panel
    /// (opaque), captured via Windows Magnification API excluding Wisp's own window so frames never
    /// ghost or stall the UI thread.
    pub(crate) backdrop: std::sync::Arc<std::sync::Mutex<Option<BackdropFrame>>>,
    pub(crate) backdrop_busy: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(crate) backdrop_ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(crate) backdrop_worker: Option<BackdropWorker>,
    pub(crate) backdrop_has_frame: bool,
    pub(crate) backdrop_capture_h: usize,
    pub(crate) backdrop_params_dirty: bool,
    pub(crate) backdrop_at: Option<std::time::Instant>,
    pub(crate) backdrop_active_until: Option<std::time::Instant>,
    pub(crate) was_motion: bool,
    pub(crate) bubble_r_t: f64,
    pub(crate) bubble_r_v: f64,
    pub(crate) bubble_r_kind: island::BubbleKind,
    pub(crate) bubble_r_hover: f64,
    pub(crate) bubble_r_hover_v: f64,
    pub(crate) bubble_l_t: f64,
    pub(crate) bubble_l_v: f64,
    pub(crate) bubble_l_kind: island::BubbleKind,
    pub(crate) bubble_l_hover: f64,
    pub(crate) bubble_l_hover_v: f64,
    pub(crate) bubble_hovered: i8,
    pub(crate) island_top_bridge_hold: bool,
    pub(crate) island_t: f64,
    pub(crate) island_v: f64,
    pub(crate) island_center_override: island::IslandCenterOverride,
    pub(crate) pomo_center_t: f64,
    pub(crate) pomo_center_v: f64,
    pub(crate) island_hover_suppress_until: Option<std::time::Instant>,
    pub(crate) autostart: bool,
    pub(crate) switch_t: [f64; 8],
    pub(crate) switch_v: [f64; 8],
    pub(crate) mini_t: f64,
    pub(crate) mini_v: f64,
    pub(crate) covered: bool,
    pub(crate) cover_pending: bool,
    pub(crate) cover_count: u8,
    pub(crate) cover_immediate: bool,
    pub(crate) cover_checked: Option<std::time::Instant>,
    pub(crate) cover_switched: std::time::Instant,
    pub(crate) cover_w: f64,
    pub(crate) cover_worker: Option<CoverWorker>,
    pub(crate) cover_in_flight: bool,
    pub(crate) cover_gen: u64,
    pub(crate) fullscreen_mode: FullscreenMode,
    pub(crate) fullscreen_checked: Option<std::time::Instant>,
    pub(crate) topmost_blocked_by: Hwnd,
    pub(crate) minimal_hotkey_registered: Option<settings::Hotkey>,
    pub(crate) minimal_hotkey_conflict: bool,
}
impl State {
    pub(crate) unsafe fn new(hwnd: Hwnd, smoke: bool, drop_target: *mut DropTarget) -> Self {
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
        // Keep the DIB & backdrop capture stride even so centered offsets align across all DPIs.
        let stride = ((DIB_W * scale).ceil() as usize + 1) & !1;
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
        let monitors = monitor::list();
        let screen = screen_rect(&monitors, loaded_settings.monitor);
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
            monitors,
            screen,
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
            switch_t: [0.; 8],
            switch_v: [0.; 8],
            mini_t: 0.,
            mini_v: 0.,
            covered: false,
            cover_pending: false,
            cover_count: 0,
            cover_immediate: false,
            cover_checked: None,
            cover_switched: std::time::Instant::now(),
            cover_w: 0.,
            cover_worker,
            cover_in_flight: false,
            cover_gen: 0,
            fullscreen_mode: FullscreenMode::None,
            fullscreen_checked: None,
            topmost_blocked_by: null_mut(),
            minimal_hotkey_registered: None,
            minimal_hotkey_conflict: false,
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
            backdrop_capture_h: 0,
            backdrop_params_dirty: false,
            backdrop_at: None,
            backdrop_active_until: None,
            was_motion: false,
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
pub(crate) fn screen_rect(monitors: &[monitor::Monitor], choice: u32) -> Rect {
    monitor::resolve(monitors, choice).map_or_else(
        || unsafe {
            Rect {
                left: 0,
                top: 0,
                right: GetSystemMetrics(0),
                bottom: GetSystemMetrics(1),
            }
        },
        |m| m.rect,
    )
}
pub(crate) unsafe fn reduced_motion() -> bool {
    let mut enabled = 1i32;
    SystemParametersInfoW(0x1042, 0, (&mut enabled as *mut i32).cast(), 0) != 0 && enabled == 0
}
pub(crate) fn blend_color(c1: u32, c2: u32, t: f64) -> u32 {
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
