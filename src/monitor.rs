//! Connected monitors, and which one the notch lives on.

use crate::{Handle, Point, Rect};
use std::{mem::size_of, ptr::null_mut};

#[repr(C)]
pub(crate) struct MonitorInfo {
    size: u32,
    pub monitor: Rect,
    pub work: Rect,
    flags: u32,
    device: [u16; 32],
}

type EnumProc = unsafe extern "system" fn(Handle, Handle, *mut Rect, isize) -> i32;
#[link(name = "user32")]
extern "system" {
    pub(crate) fn MonitorFromPoint(pt: Point, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn EnumDisplayMonitors(dc: Handle, clip: *const Rect, proc: EnumProc, data: isize) -> i32;
}

pub(crate) unsafe fn info(monitor: Handle) -> Option<MonitorInfo> {
    let mut info: MonitorInfo = std::mem::zeroed();
    info.size = size_of::<MonitorInfo>() as u32;
    (GetMonitorInfoW(monitor, &mut info) != 0).then_some(info)
}

#[derive(Clone, Copy)]
pub(crate) struct Monitor {
    /// N in Windows' device name `\\.\DISPLAYN`.
    pub number: u32,
    pub rect: Rect,
    pub primary: bool,
}

unsafe extern "system" fn collect(monitor: Handle, _: Handle, _: *mut Rect, data: isize) -> i32 {
    if let Some(info) = info(monitor) {
        let name = String::from_utf16_lossy(&info.device);
        let digits = name
            .trim_end_matches('\0')
            .trim_start_matches("\\\\.\\DISPLAY");
        (*(data as *mut Vec<Monitor>)).push(Monitor {
            number: digits.parse().unwrap_or(0),
            rect: info.monitor,
            primary: info.flags & 1 != 0,
        });
    }
    1
}

pub(crate) fn list() -> Vec<Monitor> {
    let mut found: Vec<Monitor> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            std::ptr::null(),
            collect,
            &mut found as *mut _ as isize,
        );
    }
    found.sort_by_key(|m| m.number);
    found
}

/// The monitor for a saved choice (0 is the main display). A disconnected one falls back to the main
/// display, and the choice stays saved so the notch returns when it is plugged back in.
pub(crate) fn resolve(monitors: &[Monitor], choice: u32) -> Option<&Monitor> {
    monitors
        .iter()
        .find(|m| choice != 0 && m.number == choice)
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first())
}

/// The next choice when the Settings button is clicked: the main display, then each other one.
pub(crate) fn next_choice(monitors: &[Monitor], choice: u32) -> u32 {
    let shown = resolve(monitors, choice).filter(|m| !m.primary);
    let mut others = monitors.iter().filter(|m| !m.primary).map(|m| m.number);
    match shown {
        Some(m) => others.find(|&n| n > m.number),
        None => others.next(),
    }
    .unwrap_or(0)
}

pub(crate) fn label(monitors: &[Monitor], choice: u32) -> String {
    match resolve(monitors, choice) {
        Some(m) if !m.primary => format!("Display {}", m.number),
        _ => "Main display".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(number: u32, left: i32, top: i32, primary: bool) -> Monitor {
        Monitor {
            number,
            rect: Rect {
                left,
                top,
                right: left + 1920,
                bottom: top + 1080,
            },
            primary,
        }
    }

    #[test]
    fn choice_cycles_and_falls_back_to_the_main_display() {
        let all = [
            at(1, -1920, 0, false),
            at(2, 0, 0, true),
            at(3, 0, -1080, false),
        ];
        assert_eq!(resolve(&all, 0).unwrap().number, 2);
        assert_eq!(resolve(&all, 1).unwrap().rect.left, -1920);
        assert_eq!(next_choice(&all, 0), 1);
        assert_eq!(next_choice(&all, 1), 3);
        assert_eq!(next_choice(&all, 3), 0);
        assert_eq!(label(&all, 0), "Main display");
        assert_eq!(label(&all, 3), "Display 3");

        // Display 3 unplugged, then only the main one left.
        assert_eq!(resolve(&all[..2], 3).unwrap().number, 2);
        assert_eq!(label(&all[..2], 3), "Main display");
        assert_eq!(next_choice(&all[1..2], 0), 0);
        assert!(resolve(&[], 1).is_none());
    }

    #[test]
    fn lists_connected_monitors_with_one_main_display() {
        let found = list();
        if !found.is_empty() {
            assert_eq!(found.iter().filter(|m| m.primary).count(), 1);
            assert!(found.iter().all(|m| m.rect.right > m.rect.left));
        }
    }
}
