//! Win32 message → `egui::RawInput` event bridge (mouse, wheel, keyboard, Windows IME, clipboard,
//! and Win32 cursor icons).
#![allow(dead_code)]

use std::ffi::c_void;
use std::ptr::null_mut;

use egui::{
    pos2, vec2, CursorIcon, Event, ImeEvent, Key, Modifiers, OutputCommand, PlatformOutput,
    PointerButton, RawInput, Rect,
};

type Hwnd = *mut c_void;
type Handle = *mut c_void;

#[link(name = "user32")]
extern "system" {
    fn GetKeyState(vk: i32) -> i16;
    fn OpenClipboard(hwnd: Hwnd) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(format: u32) -> Handle;
    fn SetClipboardData(format: u32, mem: Handle) -> Handle;
    fn LoadCursorW(inst: Handle, name: *const u16) -> Handle;
    fn SetCursor(cursor: Handle) -> Handle;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalFree(mem: Handle) -> Handle;
    fn GlobalLock(mem: Handle) -> *mut c_void;
    fn GlobalUnlock(mem: Handle) -> i32;
}

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

/// Buffers Win32 input messages between frames and produces `egui::RawInput` on render.
#[derive(Default)]
pub(crate) struct Win32InputBridge {
    events: Vec<Event>,
    modifiers: Modifiers,
    focused: bool,
    last_cursor: CursorIcon,
}

impl Win32InputBridge {
    pub fn set_focused(&mut self, focused: bool) {
        if self.focused != focused {
            self.focused = focused;
            self.events.push(Event::WindowFocused(focused));
        }
    }

    pub fn push_mouse_move(&mut self, x_pt: f32, y_pt: f32) {
        self.events.push(Event::PointerMoved(pos2(x_pt, y_pt)));
    }

    pub fn push_mouse_leave(&mut self) {
        self.events.push(Event::PointerGone);
    }

    pub fn push_mouse_button(
        &mut self,
        x_pt: f32,
        y_pt: f32,
        button: PointerButton,
        pressed: bool,
        modifiers: Modifiers,
    ) {
        self.modifiers = modifiers;
        self.events.push(Event::PointerButton {
            pos: pos2(x_pt, y_pt),
            button,
            pressed,
            modifiers,
        });
    }

    pub fn push_wheel(&mut self, dx_lines: f32, dy_lines: f32, modifiers: Modifiers) {
        self.modifiers = modifiers;
        self.events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(dx_lines, dy_lines),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers,
        });
    }

    pub fn push_key(&mut self, vk: u32, pressed: bool, repeat: bool, modifiers: Modifiers) {
        self.modifiers = modifiers;
        if pressed && modifiers.ctrl && !modifiers.alt {
            match vk {
                0x43 => {
                    self.events.push(Event::Copy);
                    return;
                }
                0x58 => {
                    self.events.push(Event::Cut);
                    return;
                }
                0x56 => {
                    if let Some(txt) = read_clipboard_text() {
                        self.events.push(Event::Paste(txt));
                    }
                    return;
                }
                _ => {}
            }
        }
        if let Some(key) = vk_to_egui_key(vk) {
            self.events.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat,
                modifiers,
            });
        }
    }

    pub fn push_char(&mut self, ch: char) {
        // Filter ASCII control characters (handled as Key events instead of text).
        if !ch.is_control() {
            self.events.push(Event::Text(ch.to_string()));
        }
    }

    pub fn push_ime_start(&mut self) {
        self.events.push(Event::Ime(ImeEvent::Preedit {
            text: String::new(),
            active_range_chars: None,
        }));
    }

    pub fn push_ime_preedit(&mut self, text: String) {
        self.events.push(Event::Ime(ImeEvent::Preedit {
            text,
            active_range_chars: None,
        }));
    }

    pub fn push_ime_commit(&mut self, text: String) {
        self.events.push(Event::Ime(ImeEvent::Commit(text)));
    }

    pub fn push_ime_end(&mut self) {
        self.events.push(Event::Ime(ImeEvent::Preedit {
            text: String::new(),
            active_range_chars: None,
        }));
    }

    pub fn has_pending_events(&self) -> bool {
        !self.events.is_empty()
    }

    pub fn take_raw_input(
        &mut self,
        canvas_w: f32,
        canvas_h: f32,
        scale: f32,
        time_s: f64,
    ) -> RawInput {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(canvas_w, canvas_h),
            )),
            time: Some(time_s),
            focused: self.focused,
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        if let Some(vp) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
            vp.native_pixels_per_point = Some(scale.max(0.5));
        }
        raw
    }

    /// Applies `PlatformOutput` commands (clipboard writes and Win32 cursor shape).
    pub fn apply_platform_output(&mut self, hwnd: Hwnd, output: &PlatformOutput) {
        for cmd in &output.commands {
            if let OutputCommand::CopyText(text) = cmd {
                write_clipboard_text(hwnd, text);
            }
        }
        if output.cursor_icon != self.last_cursor {
            self.last_cursor = output.cursor_icon;
            apply_win32_cursor(output.cursor_icon);
        }
    }

    /// Re-applies the current cursor icon on `WM_SETCURSOR` so `DefWindowProcW` does not revert
    /// `PointingHand` / `Text` cursors back to `IDC_ARROW`.
    pub fn reapply_cursor(&self) {
        apply_win32_cursor(self.last_cursor);
    }
}

/// Queries live Win32 keyboard modifiers (`Ctrl`, `Shift`, `Alt`).
pub(crate) fn current_win32_modifiers() -> Modifiers {
    unsafe {
        let ctrl = (GetKeyState(0x11) as u16 & 0x8000) != 0;
        let shift = (GetKeyState(0x10) as u16 & 0x8000) != 0;
        let alt = (GetKeyState(0x12) as u16 & 0x8000) != 0;
        Modifiers {
            alt,
            ctrl,
            shift,
            mac_cmd: false,
            command: ctrl,
        }
    }
}

pub(crate) fn vk_to_egui_key(vk: u32) -> Option<Key> {
    match vk {
        0x08 => Some(Key::Backspace),
        0x09 => Some(Key::Tab),
        0x0D => Some(Key::Enter),
        0x1B => Some(Key::Escape),
        0x20 => Some(Key::Space),
        0x21 => Some(Key::PageUp),
        0x22 => Some(Key::PageDown),
        0x23 => Some(Key::End),
        0x24 => Some(Key::Home),
        0x25 => Some(Key::ArrowLeft),
        0x26 => Some(Key::ArrowUp),
        0x27 => Some(Key::ArrowRight),
        0x28 => Some(Key::ArrowDown),
        0x2D => Some(Key::Insert),
        0x2E => Some(Key::Delete),
        0x30 => Some(Key::Num0),
        0x31 => Some(Key::Num1),
        0x32 => Some(Key::Num2),
        0x33 => Some(Key::Num3),
        0x34 => Some(Key::Num4),
        0x35 => Some(Key::Num5),
        0x36 => Some(Key::Num6),
        0x37 => Some(Key::Num7),
        0x38 => Some(Key::Num8),
        0x39 => Some(Key::Num9),
        0x41 => Some(Key::A),
        0x42 => Some(Key::B),
        0x43 => Some(Key::C),
        0x44 => Some(Key::D),
        0x45 => Some(Key::E),
        0x46 => Some(Key::F),
        0x47 => Some(Key::G),
        0x48 => Some(Key::H),
        0x49 => Some(Key::I),
        0x4A => Some(Key::J),
        0x4B => Some(Key::K),
        0x4C => Some(Key::L),
        0x4D => Some(Key::M),
        0x4E => Some(Key::N),
        0x4F => Some(Key::O),
        0x50 => Some(Key::P),
        0x51 => Some(Key::Q),
        0x52 => Some(Key::R),
        0x53 => Some(Key::S),
        0x54 => Some(Key::T),
        0x55 => Some(Key::U),
        0x56 => Some(Key::V),
        0x57 => Some(Key::W),
        0x58 => Some(Key::X),
        0x59 => Some(Key::Y),
        0x5A => Some(Key::Z),
        _ => None,
    }
}

fn apply_win32_cursor(icon: CursorIcon) {
    let id: usize = match icon {
        CursorIcon::PointingHand => 32649, // IDC_HAND
        CursorIcon::Text => 32513,         // IDC_IBEAM
        CursorIcon::Grab | CursorIcon::Grabbing | CursorIcon::Move => 32646, // IDC_SIZEALL
        CursorIcon::NotAllowed | CursorIcon::NoDrop => 32648, // IDC_NO
        _ => 32512,                        // IDC_ARROW
    };
    unsafe {
        let cur = LoadCursorW(null_mut(), id as *const u16);
        if !cur.is_null() {
            SetCursor(cur);
        }
    }
}

pub(crate) fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let mut out = None;
        let h = GetClipboardData(CF_UNICODETEXT);
        if !h.is_null() {
            let ptr = GlobalLock(h) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 65536 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                out = Some(String::from_utf16_lossy(slice));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

pub(crate) fn write_clipboard_text(hwnd: Hwnd, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let byte_len = wide.len() * 2;
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if !h.is_null() {
            let dst = GlobalLock(h) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                GlobalUnlock(h);
                if SetClipboardData(CF_UNICODETEXT, h).is_null() {
                    GlobalFree(h);
                }
            } else {
                GlobalFree(h);
            }
        }
        CloseClipboard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_bridge_handles_ime_commit_and_cancel() {
        let mut bridge = Win32InputBridge::default();
        bridge.push_ime_start();
        bridge.push_ime_preedit("nihon".into());
        bridge.push_ime_commit("日本".into());
        bridge.push_ime_end();
        bridge.push_mouse_button(50.0, 20.0, PointerButton::Primary, true, Modifiers::NONE);
        bridge.push_wheel(0.0, -3.0, Modifiers::NONE);
        bridge.push_key(0x0D, true, false, Modifiers::NONE); // Enter
        bridge.push_key(0x1B, true, false, Modifiers::NONE); // Escape
        bridge.push_key(0x08, true, false, Modifiers::NONE); // Backspace
        bridge.push_key(0x43, true, false, Modifiers::CTRL); // Ctrl+C
        bridge.push_char('a');
        bridge.push_char('\r'); // control char filtered

        let raw = bridge.take_raw_input(736.0, 380.0, 1.5, 1.0);
        assert!(matches!(
            &raw.events[0],
            Event::Ime(ImeEvent::Preedit { text, .. }) if text.is_empty()
        ));
        assert!(matches!(
            &raw.events[1],
            Event::Ime(ImeEvent::Preedit { text, .. }) if text == "nihon"
        ));
        assert!(matches!(&raw.events[2], Event::Ime(ImeEvent::Commit(s)) if s == "日本"));
        assert!(matches!(
            &raw.events[3],
            Event::Ime(ImeEvent::Preedit { text, .. }) if text.is_empty()
        ));
        assert!(matches!(
            raw.events[4],
            Event::PointerButton {
                button: PointerButton::Primary,
                pressed: true,
                ..
            }
        ));
        assert!(matches!(raw.events[5], Event::MouseWheel { .. }));
        assert!(matches!(
            raw.events[6],
            Event::Key {
                key: Key::Enter,
                pressed: true,
                ..
            }
        ));
        assert!(matches!(
            raw.events[7],
            Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            }
        ));
        assert!(matches!(
            raw.events[8],
            Event::Key {
                key: Key::Backspace,
                pressed: true,
                ..
            }
        ));
        assert!(matches!(raw.events[9], Event::Copy));
        assert!(matches!(&raw.events[10], Event::Text(s) if s == "a"));
        assert_eq!(raw.events.len(), 11);
    }
}
