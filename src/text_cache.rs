//! Tight-cropped 8-bit GDI text coverage mask cache with zero-allocation borrowed lookups and LRU eviction.

use crate::*;

/// Rendered text, kept as tight-cropped 8-bit coverage masks. GDI text with SF Pro costs ~100 µs
/// a string, which dominated every frame; a cached mask blends in a few µs. Keyed by font, flags,
/// box size and text with zero-allocation borrowed lookup, a persistent scratch DIB, and a byte-
/// budgeted LRU evictor so HiDPI memory stays compact without cache-clear cliffs.
pub(crate) const TEXT_CACHE_MAX_ENTRIES: usize = 512;
pub(crate) const TEXT_CACHE_MAX_BYTES: usize = 4 * 1024 * 1024;

pub(crate) trait TextKeyLike {
    fn key_parts(&self) -> (usize, u32, i32, i32, &[u16]);
}
impl PartialEq for dyn TextKeyLike + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.key_parts() == other.key_parts()
    }
}
impl Eq for dyn TextKeyLike + '_ {}
impl std::hash::Hash for dyn TextKeyLike + '_ {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key_parts().hash(state);
    }
}
pub(crate) struct TextKey {
    pub(crate) font: usize,
    pub(crate) flags: u32,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) text: Box<[u16]>,
}
impl TextKeyLike for TextKey {
    fn key_parts(&self) -> (usize, u32, i32, i32, &[u16]) {
        (self.font, self.flags, self.w, self.h, &self.text)
    }
}
impl PartialEq for TextKey {
    fn eq(&self, other: &Self) -> bool {
        self.key_parts() == other.key_parts()
    }
}
impl Eq for TextKey {}
impl std::hash::Hash for TextKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key_parts().hash(state);
    }
}
impl<'a> std::borrow::Borrow<dyn TextKeyLike + 'a> for TextKey {
    fn borrow(&self) -> &(dyn TextKeyLike + 'a) {
        self
    }
}
pub(crate) struct TextKeyRef<'a> {
    pub(crate) font: usize,
    pub(crate) flags: u32,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) text: &'a [u16],
}
impl TextKeyLike for TextKeyRef<'_> {
    fn key_parts(&self) -> (usize, u32, i32, i32, &[u16]) {
        (self.font, self.flags, self.w, self.h, self.text)
    }
}
pub(crate) struct TextMask {
    pub(crate) ink_x: i32,
    pub(crate) ink_y: i32,
    pub(crate) ink_w: i32,
    pub(crate) ink_h: i32,
    pub(crate) bytes: Vec<u8>,
    pub(crate) used: u32,
}
/// Crops a white-on-black GDI DIB region `(0..w, 0..h)` to its tight non-zero ink bounding box.
pub(crate) fn crop_ink_box(pixels: &[u32], stride: usize, w: i32, h: i32, used: u32) -> TextMask {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, -1i32, -1i32);
    for y in 0..h {
        let row = &pixels[y as usize * stride..y as usize * stride + w as usize];
        for (x, &p) in row.iter().enumerate() {
            if (p & 0x00ff_ffff) != 0 {
                let xi = x as i32;
                min_x = min_x.min(xi);
                max_x = max_x.max(xi);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if max_x < min_x || max_y < min_y {
        return TextMask {
            ink_x: 0,
            ink_y: 0,
            ink_w: 0,
            ink_h: 0,
            bytes: Vec::new(),
            used,
        };
    }
    let ink_w = max_x - min_x + 1;
    let ink_h = max_y - min_y + 1;
    let mut bytes = Vec::with_capacity((ink_w * ink_h) as usize);
    for y in min_y..=max_y {
        let row = &pixels[y as usize * stride..];
        for x in min_x..=max_x {
            let p = row[x as usize];
            bytes.push(((p >> 16) & 255).max((p >> 8) & 255).max(p & 255) as u8);
        }
    }
    TextMask {
        ink_x: min_x,
        ink_y: min_y,
        ink_w,
        ink_h,
        bytes,
        used,
    }
}
/// Persistent scratch DC and 32-bit DIB reused across `TextCache` misses (grows lazily).
pub(crate) struct TextScratch {
    pub(crate) dc: Handle,
    pub(crate) bitmap: Handle,
    pub(crate) original: Handle,
    pub(crate) bits: *mut u32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}
impl Default for TextScratch {
    fn default() -> Self {
        Self {
            dc: null_mut(),
            bitmap: null_mut(),
            original: null_mut(),
            bits: null_mut(),
            w: 0,
            h: 0,
        }
    }
}
impl TextScratch {
    pub(crate) unsafe fn reset_surface(&mut self) {
        if !self.dc.is_null() && !self.bitmap.is_null() {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
        }
        self.bitmap = null_mut();
        self.original = null_mut();
        self.bits = null_mut();
        self.w = 0;
        self.h = 0;
    }
    pub(crate) unsafe fn ensure(&mut self, w: i32, h: i32) -> bool {
        if self.dc.is_null() {
            self.dc = CreateCompatibleDC(null_mut());
            if self.dc.is_null() {
                return false;
            }
            SetBkMode(self.dc, 1);
            SetTextColor(self.dc, 0xffffff);
        }
        if !self.bitmap.is_null() && !self.bits.is_null() && self.w >= w && self.h >= h {
            return true;
        }
        let next_w = self.w.max(w).max(256);
        let next_h = self.h.max(h).max(64);
        self.reset_surface();
        let info = BitmapInfo {
            size: 40,
            width: next_w,
            height: -next_h,
            planes: 1,
            bits: 32,
            compression: 0,
            bytes: 0,
            x: 0,
            y: 0,
            used: 0,
            important: 0,
        };
        let mut raw = null_mut();
        let bitmap = CreateDIBSection(self.dc, &info, 0, &mut raw, null_mut(), 0);
        if bitmap.is_null() || raw.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            return false;
        }
        self.original = SelectObject(self.dc, bitmap);
        self.bitmap = bitmap;
        self.bits = raw as *mut u32;
        self.w = next_w;
        self.h = next_h;
        true
    }
    /// White-on-black rendering of one text box into the persistent scratch DIB, cropped to ink.
    pub(crate) unsafe fn render_mask(
        &mut self,
        font: Handle,
        text: &[u16],
        w: i32,
        h: i32,
        flags: u32,
        used: u32,
    ) -> TextMask {
        if !self.ensure(w, h) {
            return TextMask {
                ink_x: 0,
                ink_y: 0,
                ink_w: 0,
                ink_h: 0,
                bytes: Vec::new(),
                used,
            };
        }
        let stride = self.w as usize;
        for row in 0..h as usize {
            std::slice::from_raw_parts_mut(self.bits.add(row * stride), w as usize).fill(0);
        }
        let old_font = SelectObject(self.dc, font);
        IntersectClipRect(self.dc, 0, 0, w, h);
        let mut box_rect = Rect {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        DrawTextW(
            self.dc,
            text.as_ptr(),
            text.len() as i32,
            &mut box_rect,
            flags,
        );
        SelectClipRgn(self.dc, null_mut());
        SelectObject(self.dc, old_font);
        GdiFlush();
        let pixels = std::slice::from_raw_parts(self.bits as *const u32, stride * h as usize);
        crop_ink_box(pixels, stride, w, h, used)
    }
}
impl Drop for TextScratch {
    fn drop(&mut self) {
        unsafe {
            self.reset_surface();
            if !self.dc.is_null() {
                DeleteDC(self.dc);
                self.dc = null_mut();
            }
        }
    }
}
#[derive(Default)]
pub(crate) struct TextCache {
    pub(crate) masks: std::collections::HashMap<TextKey, TextMask>,
    pub(crate) total_bytes: usize,
    pub(crate) scratch: TextScratch,
}
impl TextCache {
    pub(crate) fn evict_if_needed(&mut self, incoming_bytes: usize, ticks: u32) {
        if self.masks.len() < TEXT_CACHE_MAX_ENTRIES
            && self.total_bytes + incoming_bytes <= TEXT_CACHE_MAX_BYTES
        {
            return;
        }
        // Pass 1: drop entries unused for ~300 ticks.
        self.masks.retain(|_, m| ticks.wrapping_sub(m.used) < 300);
        self.total_bytes = self.masks.values().map(|m| m.bytes.len()).sum();
        if self.masks.len() < TEXT_CACHE_MAX_ENTRIES
            && self.total_bytes + incoming_bytes <= TEXT_CACHE_MAX_BYTES
        {
            return;
        }
        // Pass 2: evict the older half by recency instead of wiping the entire cache at once.
        let mut ages: Vec<u32> = self
            .masks
            .values()
            .map(|m| ticks.wrapping_sub(m.used))
            .collect();
        if !ages.is_empty() {
            let mid = ages.len() / 2;
            let (_, median, _) = ages.select_nth_unstable(mid);
            let cutoff = *median;
            self.masks
                .retain(|_, m| ticks.wrapping_sub(m.used) < cutoff);
            self.total_bytes = self.masks.values().map(|m| m.bytes.len()).sum();
        }
        if self.masks.len() >= TEXT_CACHE_MAX_ENTRIES
            || self.total_bytes + incoming_bytes > TEXT_CACHE_MAX_BYTES
        {
            self.masks.clear();
            self.total_bytes = 0;
        }
    }
}
/// Draws `text` like `DrawTextW(dc, text, rect, flags)` with the DC's current font and text color,
/// honoring the DC's clip box, into an arbitrary premultiplied BGRA surface using a cached grayscale mask.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn cached_text_into(
    dc: Handle,
    pixels: *mut u32,
    stride: usize,
    height: i32,
    text_cache: &std::cell::RefCell<TextCache>,
    ticks: u32,
    text: &[u16],
    rect: Rect,
    flags: u32,
) {
    cached_text_alpha_into(
        dc, pixels, stride, height, text_cache, ticks, text, rect, flags, 1.0,
    );
}
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn cached_text_alpha_into(
    dc: Handle,
    pixels: *mut u32,
    stride: usize,
    height: i32,
    text_cache: &std::cell::RefCell<TextCache>,
    ticks: u32,
    text: &[u16],
    rect: Rect,
    flags: u32,
    opacity: f64,
) {
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if text.is_empty() || w <= 0 || h <= 0 || w > 4096 || h > 2048 || opacity <= 0.001 {
        return;
    }
    let mut clip = Rect::default();
    if GetClipBox(dc, &mut clip) <= 1
        || rect.right <= clip.left
        || rect.left >= clip.right
        || rect.bottom <= clip.top
        || rect.top >= clip.bottom
    {
        return;
    }
    let font = GetCurrentObject(dc, 6);
    let color = GetTextColor(dc);
    let mut cache_guard = text_cache.borrow_mut();
    let cache = &mut *cache_guard;
    let query = TextKeyRef {
        font: font as usize,
        flags,
        w,
        h,
        text,
    };
    if let Some(entry) = cache.masks.get_mut(&query as &dyn TextKeyLike) {
        entry.used = ticks;
        if entry.ink_w > 0 && entry.ink_h > 0 {
            let ink_rect = Rect {
                left: rect.left + entry.ink_x,
                top: rect.top + entry.ink_y,
                right: rect.left + entry.ink_x + entry.ink_w,
                bottom: rect.top + entry.ink_y + entry.ink_h,
            };
            blend_mask_alpha_into(
                pixels,
                stride,
                height,
                &entry.bytes,
                entry.ink_w,
                ink_rect,
                clip,
                color,
                opacity,
            );
        }
        return;
    }
    let mask = cache.scratch.render_mask(font, text, w, h, flags, ticks);
    cache.evict_if_needed(mask.bytes.len(), ticks);
    cache.total_bytes += mask.bytes.len();
    let key = TextKey {
        font: font as usize,
        flags,
        w,
        h,
        text: text.to_vec().into_boxed_slice(),
    };
    if mask.ink_w > 0 && mask.ink_h > 0 {
        let ink_rect = Rect {
            left: rect.left + mask.ink_x,
            top: rect.top + mask.ink_y,
            right: rect.left + mask.ink_x + mask.ink_w,
            bottom: rect.top + mask.ink_y + mask.ink_h,
        };
        blend_mask_alpha_into(
            pixels,
            stride,
            height,
            &mask.bytes,
            mask.ink_w,
            ink_rect,
            clip,
            color,
            opacity,
        );
    }
    cache.masks.insert(key, mask);
}
/// Draws `text` like `DrawTextW(dc, text, rect, flags)` with the DC's current font and text color,
/// honoring the DC's clip box, alpha-blended at `opacity` from a cached grayscale mask.
pub(crate) unsafe fn cached_text(
    dc: Handle,
    s: &State,
    text: &[u16],
    rect: Rect,
    flags: u32,
    opacity: f64,
) {
    cached_text_alpha_into(
        dc,
        s.pixels,
        s.stride,
        (DIB_H * s.scale).ceil() as i32,
        &s.text_cache,
        s.ticks,
        text,
        rect,
        flags,
        opacity,
    );
}
/// Blends a coverage mask (row length `w`, placed at `rect`) into `pixels` in `color` at `opacity`, within `clip`.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn blend_mask_alpha_into(
    pixels: *mut u32,
    stride: usize,
    height: i32,
    mask: &[u8],
    w: i32,
    rect: Rect,
    clip: Rect,
    color: u32,
    opacity: f64,
) {
    if !opacity.is_finite() {
        return;
    }
    let alpha = (opacity.clamp(0., 1.) * 255.).round() as u32;
    if alpha == 0 {
        return;
    }
    let (x0, x1) = (
        rect.left.max(clip.left).max(0),
        rect.right.min(clip.right).min(stride as i32),
    );
    let (y0, y1) = (
        rect.top.max(clip.top).max(0),
        rect.bottom.min(clip.bottom).min(height),
    );
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let (r, g, b) = (color & 255, (color >> 8) & 255, (color >> 16) & 255);
    for y in y0..y1 {
        let row = std::slice::from_raw_parts_mut(pixels.add(y as usize * stride), x1 as usize);
        let src = &mask[((y - rect.top) * w) as usize..];
        for x in x0..x1 {
            let mut c = src[(x - rect.left) as usize] as u32;
            if c == 0 {
                continue;
            }
            if alpha < 255 {
                c = (c * alpha + 127) / 255;
                if c == 0 {
                    continue;
                }
            }
            let d = row[x as usize];
            let da = (d >> 24) & 255;
            let inv = 255 - c;
            let out_a = (c + (da * inv + 127) / 255).min(255);
            let out_r = ((r * c + ((d >> 16) & 255) * inv + 127) / 255).min(out_a);
            let out_g = ((g * c + ((d >> 8) & 255) * inv + 127) / 255).min(out_a);
            let out_b = ((b * c + (d & 255) * inv + 127) / 255).min(out_a);
            row[x as usize] = (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b;
        }
    }
}
/// Blends a coverage mask (row length `w`, placed at `rect`) into the notch frame in `color` at `opacity`, within `clip`.
pub(crate) unsafe fn blend_mask(
    s: &State,
    mask: &[u8],
    w: i32,
    rect: Rect,
    clip: Rect,
    color: u32,
    opacity: f64,
) {
    blend_mask_alpha_into(
        s.pixels,
        s.stride,
        (DIB_H * s.scale).ceil() as i32,
        mask,
        w,
        rect,
        clip,
        color,
        opacity,
    );
}
