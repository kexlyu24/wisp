//! Frame-thread pacing constants, wake event, and display refresh helper.

use crate::*;

/// Frame-thread pace, chosen by the UI thread at the end of each tick.
pub(crate) const PACE_IDLE: u8 = 0;
pub(crate) const PACE_AMBIENT: u8 = 1;
pub(crate) const PACE_MOTION: u8 = 2;
/// Ambient animation cadence (~30 Hz) for steady waveform / scrubber / download bar updates.
pub(crate) const AMBIENT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(33);

/// Clamps raw elapsed frame `dt` so waking from `PACE_IDLE` (100 ms) or `PACE_AMBIENT` (33 ms)
/// starts an expand/collapse spring with a smooth single-frame step instead of leaping forward,
/// while bounding brief OS stalls during active `PACE_MOTION` frames.
pub(crate) fn clamp_frame_dt(raw_dt: f64, was_motion: bool) -> f64 {
    if !raw_dt.is_finite() || raw_dt <= 0.0 {
        return 0.0;
    }
    let cap = if was_motion { 1.0 / 30.0 } else { 1.0 / 60.0 };
    raw_dt.min(cap)
}

/// True when an incoming notification should light up the unread badge/bubble: always when
/// collapsed (even if Notifications was the last opened tab) or when another tab is open.
pub(crate) fn should_mark_notif_unread(expanded: bool, active_tab: usize) -> bool {
    !expanded || active_tab != TAB_NOTIF
}

/// True when a continuous ambient visual (playing waveform, Music scrubber, or Music side bubble)
/// is currently visible and needs steady `PACE_AMBIENT` repaints even after all springs settle.
pub(crate) fn ambient_visual_active(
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
pub(crate) struct WakeEvent(Handle);
unsafe impl Send for WakeEvent {}
unsafe impl Sync for WakeEvent {}
impl WakeEvent {
    pub(crate) unsafe fn new() -> Self {
        Self(CreateEventW(null_mut(), 0, 0, std::ptr::null()))
    }
    #[cfg(test)]
    pub(crate) fn null() -> Self {
        Self(null_mut())
    }
    pub(crate) fn signal(&self) {
        if !self.0.is_null() {
            unsafe {
                SetEvent(self.0);
            }
        }
    }
    pub(crate) fn wait(&self, ms: u32) {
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
    pub(crate) fn GetDC(hwnd: Hwnd) -> Handle;
    pub(crate) fn ReleaseDC(hwnd: Hwnd, dc: Handle) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    pub(crate) fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    pub(crate) fn GetTopWindow(hwnd: Hwnd) -> Hwnd;
    pub(crate) fn GetWindow(hwnd: Hwnd, cmd: u32) -> Hwnd;
    pub(crate) fn IsWindowVisible(hwnd: Hwnd) -> i32;
    pub(crate) fn IsIconic(hwnd: Hwnd) -> i32;
    pub(crate) fn GetClassNameW(hwnd: Hwnd, name: *mut u16, count: i32) -> i32;
}

/// One frame at the primary display's refresh rate (60 Hz if Windows does not say).
pub(crate) fn refresh_interval() -> std::time::Duration {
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
