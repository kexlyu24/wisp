//! Reusable GDI+ paths and brushes render directly into the layered-window DIB.
use std::{ffi::c_void, ptr::null_mut};
type Handle = *mut c_void;
#[repr(C)]
struct Startup {
    version: u32,
    callback: Handle,
    background: i32,
    codecs: i32,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Point {
    x: f32,
    y: f32,
}
// Load the system DLL once; GNU Rust installations need no extra import library.
static MODULE: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| unsafe {
    let name: Vec<u16> = "gdiplus.dll\0".encode_utf16().collect();
    let module = crate::LoadLibraryW(name.as_ptr());
    assert!(!module.is_null(), "GDI+ unavailable");
    module as usize
});
macro_rules! gdiplus {
    ($(fn $name:ident($($arg:ident:$ty:ty),*) $(->$ret:ty)?;)*) => {$(
        #[allow(non_snake_case)]
        unsafe fn $name($($arg:$ty),*) $(->$ret)? {
            static FUNCTION:std::sync::LazyLock<unsafe extern "system" fn($($ty),*) $(->$ret)?>=std::sync::LazyLock::new(|| unsafe {
                let address=crate::GetProcAddress(*MODULE as Handle,concat!(stringify!($name),"\0").as_ptr());
                assert!(!address.is_null(),"Missing GDI+ export");std::mem::transmute(address)
            });
            FUNCTION($($arg),*)
        }
    )*};
}
gdiplus! {
    fn GdiplusStartup(token:*mut usize,input:*const Startup,output:Handle)->i32;
    fn GdiplusShutdown(token:usize);
    fn GdipCreateBitmapFromScan0(w:i32,h:i32,stride:i32,format:i32,pixels:*mut u8,image:*mut Handle)->i32;
    fn GdipGetImageGraphicsContext(image:Handle,graphics:*mut Handle)->i32;
    fn GdipDeleteGraphics(graphics:Handle)->i32;
    fn GdipDisposeImage(image:Handle)->i32;
    fn GdipSetSmoothingMode(graphics:Handle,mode:i32)->i32;
    fn GdipSetPixelOffsetMode(graphics:Handle,mode:i32)->i32;
    fn GdipCreateSolidFill(color:u32,brush:*mut Handle)->i32;
    fn GdipSetSolidFillColor(brush:Handle,color:u32)->i32;
    fn GdipDeleteBrush(brush:Handle)->i32;
    fn GdipCreatePath(mode:i32,path:*mut Handle)->i32;
    fn GdipResetPath(path:Handle)->i32;
    fn GdipDeletePath(path:Handle)->i32;
    fn GdipAddPathArc(path:Handle,x:f32,y:f32,w:f32,h:f32,start:f32,sweep:f32)->i32;
    fn GdipAddPathRectangle(path:Handle,x:f32,y:f32,w:f32,h:f32)->i32;
    fn GdipAddPathPolygon(path:Handle,points:*const Point,count:i32)->i32;
    fn GdipClosePathFigure(path:Handle)->i32;
    fn GdipFillPath(graphics:Handle,brush:Handle,path:Handle)->i32;
    fn GdipCreateTexture(image:Handle,wrap:i32,brush:*mut Handle)->i32;
    fn GdipResetTextureTransform(brush:Handle)->i32;
    fn GdipScaleTextureTransform(brush:Handle,x:f32,y:f32,order:i32)->i32;
    fn GdipTranslateTextureTransform(brush:Handle,x:f32,y:f32,order:i32)->i32;
    fn GdipSetInterpolationMode(graphics:Handle,mode:i32)->i32;
    fn GdipFlush(graphics:Handle,intention:i32)->i32;
    fn GdipCreateImageAttributes(imageattr:*mut Handle)->i32;
    fn GdipSetImageAttributesColorMatrix(imageattr:Handle,colortype:i32,enable:i32,colormatrix:*const f32,graymatrix:*const f32,flags:i32)->i32;
    fn GdipDisposeImageAttributes(imageattr:Handle)->i32;
    fn GdipSetClipPath(graphics:Handle,path:Handle,combineMode:i32)->i32;
    fn GdipSetClipRect(graphics:Handle,x:f32,y:f32,w:f32,h:f32,combineMode:i32)->i32;
    fn GdipResetClip(graphics:Handle)->i32;
    fn GdipCreatePen1(color:u32,width:f32,unit:i32,pen:*mut Handle)->i32;
    fn GdipDeletePen(pen:Handle)->i32;
    fn GdipSetPenColor(pen:Handle,color:u32)->i32;
    fn GdipSetPenWidth(pen:Handle,width:f32)->i32;
    fn GdipSetPenStartCap(pen:Handle,cap:i32)->i32;
    fn GdipSetPenEndCap(pen:Handle,cap:i32)->i32;
    fn GdipSetPenLineJoin(pen:Handle,join:i32)->i32;
    fn GdipDrawPath(graphics:Handle,pen:Handle,path:Handle)->i32;
    fn GdipAddPathLine2(path:Handle,points:*const Point,count:i32)->i32;
    fn GdipAddPathBezier(path:Handle,x1:f32,y1:f32,x2:f32,y2:f32,x3:f32,y3:f32,x4:f32,y4:f32)->i32;
    fn GdipAddPathEllipse(path:Handle,x:f32,y:f32,w:f32,h:f32)->i32;
    fn GdipDrawImageRectRect(graphics:Handle,image:Handle,dstx:f32,dsty:f32,dstwidth:f32,dstheight:f32,srcx:f32,srcy:f32,srcwidth:f32,srcheight:f32,srcUnit:i32,imageAttributes:Handle,callback:Handle,callbackData:Handle)->i32;
}
/// The rounded artwork already scaled to its on-screen pixel size (premultiplied BGRA), reused while
/// the size and sub-pixel phase stay the same: bicubic texture scaling cost up to ~0.4 ms a frame.
struct ArtCache {
    key: (i32, i32, i32, i32),
    n: usize,
    pixels: Vec<u32>,
}
/// Pre-scaled, pre-rounded notification icon (premultiplied BGRA), keyed by its shared `Arc`
/// identity (verified via `Weak::upgrade` + `Arc::ptr_eq` to prevent address reuse) and pixel size.
struct NotifIconCache {
    source: std::sync::Weak<[u32]>,
    key: (usize, i32, i32),
    n: usize,
    pixels: Vec<u32>,
}
pub struct Renderer {
    target: *mut u32,
    target_w: usize,
    target_h: usize,
    clip: std::cell::Cell<Option<(usize, usize, usize, usize)>>,
    art_cache: std::cell::RefCell<Vec<ArtCache>>,
    notif_icon_cache: std::cell::RefCell<Vec<NotifIconCache>>,
    token: usize,
    image: Handle,
    graphics: Handle,
    brush: Handle,
    pen: Handle,
    path: Handle,
    scale: f32,
    art: Handle,
    texture: Handle,
    attr: Handle,
    art_pixels: Vec<u32>,
    tint: Option<u32>,
    icon: Handle,
    icon_pixels: Vec<u32>,
}
impl Renderer {
    pub unsafe fn new(pixels: *mut u32, width: usize, height: i32, scale: f64) -> Self {
        let mut r = Self {
            target: pixels,
            target_w: width,
            target_h: height.unsigned_abs() as usize,
            clip: std::cell::Cell::new(None),
            art_cache: std::cell::RefCell::new(Vec::with_capacity(4)),
            notif_icon_cache: std::cell::RefCell::new(Vec::with_capacity(16)),
            token: 0,
            image: null_mut(),
            graphics: null_mut(),
            brush: null_mut(),
            pen: null_mut(),
            path: null_mut(),
            scale: scale as f32,
            art: null_mut(),
            texture: null_mut(),
            attr: null_mut(),
            art_pixels: Vec::new(),
            tint: None,
            icon: null_mut(),
            icon_pixels: Vec::new(),
        };
        assert_eq!(
            GdiplusStartup(
                &mut r.token,
                &Startup {
                    version: 1,
                    callback: null_mut(),
                    background: 0,
                    codecs: 0
                },
                null_mut()
            ),
            0
        );
        assert_eq!(
            GdipCreateBitmapFromScan0(
                width as i32,
                height,
                width as i32 * 4,
                0xE200B,
                pixels.cast(),
                &mut r.image
            ),
            0
        );
        assert_eq!(GdipGetImageGraphicsContext(r.image, &mut r.graphics), 0);
        // 8x8 antialiasing where GDI+ 1.1 offers it, else the standard 8x4 mode.
        if GdipSetSmoothingMode(r.graphics, 5) != 0 {
            GdipSetSmoothingMode(r.graphics, 4);
        }
        GdipSetPixelOffsetMode(r.graphics, 4);
        GdipSetInterpolationMode(r.graphics, 7);
        // Round caps and joins, like SF Symbols strokes.
        GdipCreatePen1(0xff000000, 1., 0, &mut r.pen);
        GdipSetPenStartCap(r.pen, 2);
        GdipSetPenEndCap(r.pen, 2);
        GdipSetPenLineJoin(r.pen, 2);
        GdipCreateSolidFill(0xff000000, &mut r.brush);
        GdipCreatePath(0, &mut r.path);
        assert_eq!(GdipCreateImageAttributes(&mut r.attr), 0);
        r
    }
    unsafe fn rounded(&self, x: f64, y: f64, w: f64, h: f64, radius: f64) {
        GdipResetPath(self.path);
        let [x, y, w, h, r] =
            [x, y, w, h, radius.min(w / 2.).min(h / 2.)].map(|n| n as f32 * self.scale);
        if r <= 0. {
            GdipAddPathRectangle(self.path, x, y, w, h);
            return;
        }
        let d = 2. * r;
        for (cx, cy, start) in [
            (x, y, 180.),
            (x + w - d, y, 270.),
            (x + w - d, y + h - d, 0.),
            (x, y + h - d, 90.),
        ] {
            GdipAddPathArc(self.path, cx, cy, d, d, start, 90.);
        }
        GdipClosePathFigure(self.path);
    }
    unsafe fn fill(&self, color: u32) {
        GdipSetSolidFillColor(self.brush, argb(color));
        GdipFillPath(self.graphics, self.brush, self.path);
    }
    /// Synchronizes any queued GDI+ commands on this renderer's surface once at frame boundaries.
    pub unsafe fn flush(&self) {
        GdipFlush(self.graphics, 1);
    }
    /// Clips subsequent GDI+ draws to a logical-pixel rectangle; pair with `reset_clip()`.
    pub unsafe fn set_clip(&self, x: f64, y: f64, w: f64, h: f64) {
        if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
            return;
        }
        let sc = self.scale as f64;
        GdipSetClipRect(
            self.graphics,
            (x * sc) as f32,
            (y * sc) as f32,
            (w.max(0.) * sc) as f32,
            (h.max(0.) * sc) as f32,
            0,
        );
        let x0 = ((x * sc).floor() as isize).clamp(0, self.target_w as isize) as usize;
        let y0 = ((y * sc).floor() as isize).clamp(0, self.target_h as isize) as usize;
        let x1 = (((x + w.max(0.)) * sc).ceil() as isize).clamp(0, self.target_w as isize) as usize;
        let y1 = (((y + h.max(0.)) * sc).ceil() as isize).clamp(0, self.target_h as isize) as usize;
        self.clip.set(Some((x0, y0, x1, y1)));
    }
    /// Clears any clip set by `set_clip()`.
    pub unsafe fn reset_clip(&self) {
        GdipResetClip(self.graphics);
        self.clip.set(None);
    }
    pub unsafe fn round(&self, x: f64, y: f64, w: f64, h: f64, r: f64, color: u32) {
        if w <= 0. || h <= 0. {
            return;
        }
        self.rounded(x, y, w, h, r);
        self.fill(color);
    }
    /// Alpha-blended rounded fill using premultiplied PARGB Porter-Duff source-over compositing.
    pub unsafe fn round_alpha(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        color: u32,
        alpha: f64,
    ) {
        if !x.is_finite()
            || !y.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || !alpha.is_finite()
            || w <= 0.
            || h <= 0.
        {
            return;
        }
        let alpha = alpha.clamp(0., 1.);
        if alpha <= 0.001 {
            return;
        }
        self.rounded(x, y, w, h, r);
        GdipSetSolidFillColor(self.brush, argb_alpha(color, alpha));
        GdipFillPath(self.graphics, self.brush, self.path);
    }
    /// Alpha-blended annulus segment using premultiplied PARGB source-over compositing.
    pub unsafe fn ring_alpha(
        &self,
        cx: f64,
        cy: f64,
        r: f64,
        w: f64,
        start: f64,
        sweep: f64,
        color: u32,
        alpha: f64,
    ) {
        if !cx.is_finite()
            || !cy.is_finite()
            || !r.is_finite()
            || !w.is_finite()
            || !start.is_finite()
            || !sweep.is_finite()
            || !alpha.is_finite()
            || sweep.abs() < 0.05
            || w <= 0.
            || r <= 0.
        {
            return;
        }
        let alpha = alpha.clamp(0., 1.);
        if alpha <= 0.001 {
            return;
        }
        let sc = self.scale;
        let (scx, scy, ro, ri) = (
            cx as f32 * sc,
            cy as f32 * sc,
            r as f32 * sc,
            (r - w).max(0.) as f32 * sc,
        );
        GdipResetPath(self.path);
        GdipAddPathArc(
            self.path,
            scx - ro,
            scy - ro,
            2. * ro,
            2. * ro,
            start as f32,
            sweep as f32,
        );
        GdipAddPathArc(
            self.path,
            scx - ri,
            scy - ri,
            2. * ri,
            2. * ri,
            (start + sweep) as f32,
            -sweep as f32,
        );
        GdipClosePathFigure(self.path);
        GdipSetSolidFillColor(self.brush, argb_alpha(color, alpha));
        GdipFillPath(self.graphics, self.brush, self.path);
    }
    /// Filled annulus segment: `sweep` degrees clockwise from `start` (0 = +x, -90 = top).
    pub unsafe fn ring(
        &self,
        cx: f64,
        cy: f64,
        r: f64,
        w: f64,
        start: f64,
        sweep: f64,
        color: u32,
    ) {
        if sweep.abs() < 0.05 || w <= 0. {
            return;
        }
        let sc = self.scale;
        let (cx, cy, ro, ri) = (
            cx as f32 * sc,
            cy as f32 * sc,
            r as f32 * sc,
            (r - w).max(0.) as f32 * sc,
        );
        GdipResetPath(self.path);
        GdipAddPathArc(
            self.path,
            cx - ro,
            cy - ro,
            2. * ro,
            2. * ro,
            start as f32,
            sweep as f32,
        );
        GdipAddPathArc(
            self.path,
            cx - ri,
            cy - ri,
            2. * ri,
            2. * ri,
            (start + sweep) as f32,
            -sweep as f32,
        );
        GdipClosePathFigure(self.path);
        self.fill(color);
    }
    unsafe fn draw(&self, width: f64, color: u32) {
        GdipSetPenColor(self.pen, argb(color));
        GdipSetPenWidth(self.pen, width as f32 * self.scale);
        GdipDrawPath(self.graphics, self.pen, self.path);
    }
    /// Open (or closed) polyline stroke. Uses a stack buffer for ≤16 points to avoid heap allocation.
    pub unsafe fn stroke(&self, points: &[(f64, f64)], closed: bool, width: f64, color: u32) {
        if points.is_empty() {
            return;
        }
        GdipResetPath(self.path);
        if points.len() <= 16 {
            let mut stack = [Point { x: 0., y: 0. }; 16];
            for (dst, &(x, y)) in stack.iter_mut().zip(points.iter()) {
                *dst = Point {
                    x: x as f32 * self.scale,
                    y: y as f32 * self.scale,
                };
            }
            GdipAddPathLine2(self.path, stack.as_ptr(), points.len() as i32);
        } else {
            let pts: Vec<Point> = points
                .iter()
                .map(|&(x, y)| Point {
                    x: x as f32 * self.scale,
                    y: y as f32 * self.scale,
                })
                .collect();
            GdipAddPathLine2(self.path, pts.as_ptr(), pts.len() as i32);
        }
        if closed {
            GdipClosePathFigure(self.path);
        }
        self.draw(width, color);
    }
    pub unsafe fn stroke_bezier(&self, p: [(f64, f64); 4], width: f64, color: u32) {
        let s = self.scale as f64;
        let f = |v: f64| (v * s) as f32;
        GdipResetPath(self.path);
        GdipAddPathBezier(
            self.path,
            f(p[0].0),
            f(p[0].1),
            f(p[1].0),
            f(p[1].1),
            f(p[2].0),
            f(p[2].1),
            f(p[3].0),
            f(p[3].1),
        );
        self.draw(width, color);
    }
    pub unsafe fn stroke_round(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        radius: f64,
        width: f64,
        color: u32,
    ) {
        self.rounded(x, y, w, h, radius);
        self.draw(width, color);
    }
    /// Alpha-blended rounded rectangle outline using premultiplied PARGB source-over compositing.
    pub unsafe fn stroke_round_alpha(
        &self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        radius: f64,
        width: f64,
        color: u32,
        alpha: f64,
    ) {
        if !x.is_finite()
            || !y.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || !radius.is_finite()
            || !width.is_finite()
            || !alpha.is_finite()
            || w <= 0.
            || h <= 0.
            || width <= 0.
        {
            return;
        }
        let alpha = alpha.clamp(0., 1.);
        if alpha <= 0.001 {
            return;
        }
        self.rounded(x, y, w, h, radius);
        GdipSetPenColor(self.pen, argb_alpha(color, alpha));
        GdipSetPenWidth(self.pen, width as f32 * self.scale);
        GdipDrawPath(self.graphics, self.pen, self.path);
    }
    pub unsafe fn stroke_ellipse(
        &self,
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        width: f64,
        color: u32,
    ) {
        let s = self.scale;
        GdipResetPath(self.path);
        GdipAddPathEllipse(
            self.path,
            (cx - rx) as f32 * s,
            (cy - ry) as f32 * s,
            2. * rx as f32 * s,
            2. * ry as f32 * s,
        );
        self.draw(width, color);
    }
    pub unsafe fn ellipse(&self, cx: f64, cy: f64, rx: f64, ry: f64, color: u32) {
        let s = self.scale;
        GdipResetPath(self.path);
        GdipAddPathEllipse(
            self.path,
            (cx - rx) as f32 * s,
            (cy - ry) as f32 * s,
            2. * rx as f32 * s,
            2. * ry as f32 * s,
        );
        self.fill(color);
    }
    pub unsafe fn polygon<const N: usize>(&self, points: [(f64, f64); N], color: u32) {
        let points = points.map(|(x, y)| Point {
            x: x as f32 * self.scale,
            y: y as f32 * self.scale,
        });
        GdipResetPath(self.path);
        GdipAddPathPolygon(self.path, points.as_ptr(), N as i32);
        self.fill(color);
    }
    /// Alpha-blended polygon fill using premultiplied PARGB source-over compositing.
    pub unsafe fn polygon_alpha<const N: usize>(
        &self,
        points: [(f64, f64); N],
        color: u32,
        alpha: f64,
    ) {
        if N == 0 || !alpha.is_finite() {
            return;
        }
        let alpha = alpha.clamp(0., 1.);
        if alpha <= 0.001 {
            return;
        }
        for (x, y) in points {
            if !x.is_finite() || !y.is_finite() {
                return;
            }
        }
        let pts = points.map(|(x, y)| Point {
            x: x as f32 * self.scale,
            y: y as f32 * self.scale,
        });
        GdipResetPath(self.path);
        GdipAddPathPolygon(self.path, pts.as_ptr(), N as i32);
        GdipSetSolidFillColor(self.brush, argb_alpha(color, alpha));
        GdipFillPath(self.graphics, self.brush, self.path);
    }
    /// Draws a Liquid Glass control (logical pixels, COLORREF `tint`) within the current clip.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn control(
        &self,
        light: crate::liquid_glass::Light,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        radius: f64,
        tint: u32,
        alpha: f64,
        rim: f64,
    ) {
        let clip = self
            .clip
            .get()
            .unwrap_or((0, 0, self.target_w, self.target_h));
        let pixels = std::slice::from_raw_parts_mut(self.target, self.target_w * self.target_h);
        crate::liquid_glass::draw_control(
            pixels,
            self.target_w,
            clip,
            self.scale as f64,
            light,
            &crate::liquid_glass::Control {
                x: x as f32 * self.scale,
                y: y as f32 * self.scale,
                w: w as f32 * self.scale,
                h: h as f32 * self.scale,
                radius: radius as f32 * self.scale,
                tint: argb(tint),
                alpha: alpha as f32,
                rim: rim as f32,
            },
        );
    }
    pub unsafe fn set_artwork(&mut self, pixels: Option<&[u32]>) {
        self.clear_art();
        self.art_cache.borrow_mut().clear();
        if let Some(pixels) = pixels {
            self.art_pixels.clear();
            self.art_pixels.extend_from_slice(pixels);
            GdipCreateBitmapFromScan0(
                136,
                136,
                544,
                0x22009,
                self.art_pixels.as_mut_ptr().cast(),
                &mut self.art,
            );
            GdipCreateTexture(self.art, 4, &mut self.texture);
            self.tint = accent(pixels);
        }
    }
    /// Saturation-weighted artwork color, lifted so it reads on black (COLORREF order).
    pub fn tint(&self) -> Option<u32> {
        self.tint
    }
    pub unsafe fn artwork(&self, x: f64, y: f64, size: f64, radius: f64, opacity: f64) -> bool {
        if self.art.is_null() || opacity <= 0. {
            return false;
        }
        if opacity >= 1.0 && !self.texture.is_null() {
            let (px, py, ps) = (
                x * self.scale as f64,
                y * self.scale as f64,
                size * self.scale as f64,
            );
            let (ix, iy) = (px.floor(), py.floor());
            let (qx, qy) = (
                ((px - ix) * 4.).round().min(3.),
                ((py - iy) * 4.).round().min(3.),
            );
            let key = (
                (ps * 4.).round() as i32,
                (radius * self.scale as f64 * 4.).round() as i32,
                qx as i32,
                qy as i32,
            );
            let mut cached = self.art_cache.borrow_mut();
            let hit = if let Some(pos) = cached.iter().position(|c| c.key == key) {
                let last = cached.len() - 1;
                if pos != last {
                    let entry = cached.remove(pos);
                    cached.push(entry);
                }
                true
            } else if let Some(entry) = self.render_art(key, ps, radius, qx / 4., qy / 4.) {
                if cached.len() >= 4 {
                    cached.remove(0);
                }
                cached.push(entry);
                true
            } else {
                false
            };
            if hit {
                if let Some(cache) = cached.last() {
                    self.blit_premultiplied(&cache.pixels, cache.n, ix as i64 - 1, iy as i64 - 1);
                    return true;
                }
            }
        }
        self.rounded(x, y, size, size, radius);
        if opacity >= 1.0 {
            if !self.texture.is_null() {
                GdipResetTextureTransform(self.texture);
                GdipScaleTextureTransform(
                    self.texture,
                    (size as f32 * self.scale) / 136.,
                    (size as f32 * self.scale) / 136.,
                    1,
                );
                GdipTranslateTextureTransform(
                    self.texture,
                    x as f32 * self.scale,
                    y as f32 * self.scale,
                    1,
                );
                GdipFillPath(self.graphics, self.texture, self.path);
            }
        } else if !self.attr.is_null() {
            let matrix: [f32; 25] = [
                1.,
                0.,
                0.,
                0.,
                0.,
                0.,
                1.,
                0.,
                0.,
                0.,
                0.,
                0.,
                1.,
                0.,
                0.,
                0.,
                0.,
                0.,
                opacity as f32,
                0.,
                0.,
                0.,
                0.,
                0.,
                1.,
            ];
            GdipSetImageAttributesColorMatrix(self.attr, 0, 1, matrix.as_ptr(), null_mut(), 0);
            GdipSetClipPath(self.graphics, self.path, 0);
            let (dx, dy, ds) = (
                x as f32 * self.scale,
                y as f32 * self.scale,
                size as f32 * self.scale,
            );
            GdipDrawImageRectRect(
                self.graphics,
                self.art,
                dx,
                dy,
                ds,
                ds,
                0.,
                0.,
                136.,
                136.,
                2,
                self.attr,
                null_mut(),
                null_mut(),
            );
            GdipResetClip(self.graphics);
            return true;
        }
        true
    }
    /// Notification icon: `ICON_PX`² premultiplied BGRA with real transparency.
    pub unsafe fn set_icon(&mut self, pixels: Option<&[u32]>) {
        if !self.icon.is_null() {
            GdipDisposeImage(self.icon);
            self.icon = null_mut();
        }
        let n = crate::notify::ICON_PX;
        if let Some(pixels) = pixels.filter(|p| p.len() == n * n) {
            self.icon_pixels.clear();
            self.icon_pixels.extend_from_slice(pixels);
            GdipCreateBitmapFromScan0(
                n as i32,
                n as i32,
                n as i32 * 4,
                0xE200B,
                self.icon_pixels.as_mut_ptr().cast(),
                &mut self.icon,
            );
        }
    }
    /// Draws the notification icon, clipped to a rounded square (`radius` 0 keeps the icon's own shape).
    pub unsafe fn icon(&self, x: f64, y: f64, size: f64, radius: f64, opacity: f64) -> bool {
        if self.icon.is_null() || self.attr.is_null() || opacity <= 0. {
            return false;
        }
        let matrix: [f32; 25] = [
            1.,
            0.,
            0.,
            0.,
            0.,
            0.,
            1.,
            0.,
            0.,
            0.,
            0.,
            0.,
            1.,
            0.,
            0.,
            0.,
            0.,
            0.,
            opacity.min(1.) as f32,
            0.,
            0.,
            0.,
            0.,
            0.,
            1.,
        ];
        GdipSetImageAttributesColorMatrix(self.attr, 0, 1, matrix.as_ptr(), null_mut(), 0);
        if radius > 0. {
            self.rounded(x, y, size, size, radius);
            GdipSetClipPath(self.graphics, self.path, 0);
        }
        let n = crate::notify::ICON_PX as f32;
        let (dx, dy, ds) = (
            x as f32 * self.scale,
            y as f32 * self.scale,
            size as f32 * self.scale,
        );
        GdipDrawImageRectRect(
            self.graphics,
            self.icon,
            dx,
            dy,
            ds,
            ds,
            0.,
            0.,
            n,
            n,
            2,
            self.attr,
            null_mut(),
            null_mut(),
        );
        if radius > 0. {
            GdipResetClip(self.graphics);
        }
        true
    }
    /// Draws a shared notification icon using a cached pre-scaled, pre-rounded premultiplied bitmap,
    /// avoiding per-frame GDI+ bitmap creation, bicubic scaling, and rounded clipping in Notification Center.
    pub unsafe fn draw_icon_arc(
        &self,
        pixels: &std::sync::Arc<[u32]>,
        x: f64,
        y: f64,
        size: f64,
        radius: f64,
        opacity: f64,
    ) -> bool {
        let src_n = crate::notify::ICON_PX;
        if pixels.len() != src_n * src_n || opacity <= 0.001 || size <= 0. {
            return false;
        }
        let sc = self.scale as f64;
        let (px, py, ps) = (x * sc, y * sc, size * sc);
        if ps <= 0. || ps > 512. {
            return false;
        }
        let key = (
            std::sync::Arc::as_ptr(pixels) as *const u32 as usize,
            (ps * 4.).round() as i32,
            (radius * sc * 4.).round() as i32,
        );
        let mut cache = self.notif_icon_cache.borrow_mut();
        let hit = if let Some(pos) = cache.iter().position(|c| {
            c.key == key
                && c.source
                    .upgrade()
                    .is_some_and(|arc| std::sync::Arc::ptr_eq(&arc, pixels))
        }) {
            let last = cache.len() - 1;
            if pos != last {
                let entry = cache.remove(pos);
                cache.push(entry);
            }
            true
        } else if let Some(entry) = self.render_notif_icon(pixels, key, ps, radius) {
            cache.retain(|c| c.source.strong_count() > 0);
            if cache.len() >= 32 {
                cache.remove(0);
            }
            cache.push(entry);
            true
        } else {
            false
        };
        if hit {
            if let Some(entry) = cache.last() {
                self.blit_premultiplied_alpha(
                    &entry.pixels,
                    entry.n,
                    px.round() as i64 - 1,
                    py.round() as i64 - 1,
                    opacity,
                );
                return true;
            }
        }
        false
    }
    /// Draws an icon directly from a BGRA pixel slice, clipped to a rounded rectangle or circle.
    #[allow(dead_code)]
    pub unsafe fn draw_icon_slice(
        &self,
        pixels: &[u32],
        x: f64,
        y: f64,
        size: f64,
        radius: f64,
        opacity: f64,
    ) -> bool {
        let n = crate::notify::ICON_PX;
        if pixels.len() != n * n || self.attr.is_null() || opacity <= 0. {
            return false;
        }
        let mut bitmap = null_mut();
        if GdipCreateBitmapFromScan0(
            n as i32,
            n as i32,
            n as i32 * 4,
            0xE200B,
            pixels.as_ptr() as *mut _,
            &mut bitmap,
        ) != 0
            || bitmap.is_null()
        {
            return false;
        }
        let matrix: [f32; 25] = [
            1.,
            0.,
            0.,
            0.,
            0.,
            0.,
            1.,
            0.,
            0.,
            0.,
            0.,
            0.,
            1.,
            0.,
            0.,
            0.,
            0.,
            0.,
            opacity.min(1.) as f32,
            0.,
            0.,
            0.,
            0.,
            0.,
            1.,
        ];
        GdipSetImageAttributesColorMatrix(self.attr, 0, 1, matrix.as_ptr(), null_mut(), 0);
        if radius > 0. {
            self.rounded(x, y, size, size, radius);
            GdipSetClipPath(self.graphics, self.path, 0);
        }
        let nf = n as f32;
        let (dx, dy, ds) = (
            x as f32 * self.scale,
            y as f32 * self.scale,
            size as f32 * self.scale,
        );
        GdipDrawImageRectRect(
            self.graphics,
            bitmap,
            dx,
            dy,
            ds,
            ds,
            0.,
            0.,
            nf,
            nf,
            2,
            self.attr,
            null_mut(),
            null_mut(),
        );
        if radius > 0. {
            GdipResetClip(self.graphics);
        }
        GdipDisposeImage(bitmap);
        true
    }
    /// Renders a scaled, optionally rounded notification icon once into its own premultiplied bitmap.
    unsafe fn render_notif_icon(
        &self,
        src: &std::sync::Arc<[u32]>,
        key: (usize, i32, i32),
        ps: f64,
        radius: f64,
    ) -> Option<NotifIconCache> {
        let src_n = crate::notify::ICON_PX;
        let n = ps.ceil() as usize + 3;
        let mut pixels = vec![0u32; n * n];
        let mut src_bmp = null_mut();
        if GdipCreateBitmapFromScan0(
            src_n as i32,
            src_n as i32,
            src_n as i32 * 4,
            0xE200B,
            src.as_ptr() as *mut _,
            &mut src_bmp,
        ) != 0
            || src_bmp.is_null()
        {
            return None;
        }
        let mut dst_bmp = null_mut();
        if GdipCreateBitmapFromScan0(
            n as i32,
            n as i32,
            n as i32 * 4,
            0xE200B,
            pixels.as_mut_ptr().cast(),
            &mut dst_bmp,
        ) != 0
            || dst_bmp.is_null()
        {
            GdipDisposeImage(src_bmp);
            return None;
        }
        let mut graphics = null_mut();
        if GdipGetImageGraphicsContext(dst_bmp, &mut graphics) != 0 || graphics.is_null() {
            GdipDisposeImage(dst_bmp);
            GdipDisposeImage(src_bmp);
            return None;
        }
        if GdipSetSmoothingMode(graphics, 5) != 0 {
            GdipSetSmoothingMode(graphics, 4);
        }
        GdipSetPixelOffsetMode(graphics, 4);
        GdipSetInterpolationMode(graphics, 7);
        let sc = self.scale as f64;
        if radius > 0. {
            self.rounded(1. / sc, 1. / sc, ps / sc, ps / sc, radius);
            GdipSetClipPath(graphics, self.path, 0);
        }
        let nf = src_n as f32;
        GdipDrawImageRectRect(
            graphics,
            src_bmp,
            1.,
            1.,
            ps as f32,
            ps as f32,
            0.,
            0.,
            nf,
            nf,
            2,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        GdipFlush(graphics, 1);
        GdipDeleteGraphics(graphics);
        GdipDisposeImage(dst_bmp);
        GdipDisposeImage(src_bmp);
        Some(NotifIconCache {
            source: std::sync::Arc::downgrade(src),
            key,
            n,
            pixels,
        })
    }
    /// Fills the rounded artwork into its own small premultiplied bitmap at the given sub-pixel phase.
    unsafe fn render_art(
        &self,
        key: (i32, i32, i32, i32),
        ps: f64,
        radius: f64,
        fx: f64,
        fy: f64,
    ) -> Option<ArtCache> {
        if ps <= 0. || ps > 1024. {
            return None;
        }
        let n = ps.ceil() as usize + 3;
        let mut pixels = vec![0u32; n * n];
        let mut bitmap = null_mut();
        if GdipCreateBitmapFromScan0(
            n as i32,
            n as i32,
            n as i32 * 4,
            0xE200B,
            pixels.as_mut_ptr().cast(),
            &mut bitmap,
        ) != 0
            || bitmap.is_null()
        {
            return None;
        }
        let mut graphics = null_mut();
        if GdipGetImageGraphicsContext(bitmap, &mut graphics) != 0 || graphics.is_null() {
            GdipDisposeImage(bitmap);
            return None;
        }
        if GdipSetSmoothingMode(graphics, 5) != 0 {
            GdipSetSmoothingMode(graphics, 4);
        }
        GdipSetPixelOffsetMode(graphics, 4);
        GdipSetInterpolationMode(graphics, 7);
        let sc = self.scale as f64;
        // Drawn one pixel in from the corner, plus the phase, so it lands exactly where a direct fill would.
        let (ox, oy) = (1. + fx, 1. + fy);
        self.rounded(ox / sc, oy / sc, ps / sc, ps / sc, radius);
        GdipResetTextureTransform(self.texture);
        GdipScaleTextureTransform(self.texture, ps as f32 / 136., ps as f32 / 136., 1);
        GdipTranslateTextureTransform(self.texture, ox as f32, oy as f32, 1);
        GdipFillPath(graphics, self.texture, self.path);
        GdipFlush(graphics, 1);
        GdipDeleteGraphics(graphics);
        GdipDisposeImage(bitmap);
        Some(ArtCache { key, n, pixels })
    }
    /// Source-over blend of premultiplied pixels into the frame at (`left`, `top`), clipped to it.
    unsafe fn blit_premultiplied(&self, src: &[u32], n: usize, left: i64, top: i64) {
        self.blit_premultiplied_alpha(src, n, left, top, 1.0);
    }
    /// Source-over blend of premultiplied pixels scaled by `opacity` into the frame at (`left`, `top`),
    /// honoring both target bounds and any active `set_clip()` rectangle.
    unsafe fn blit_premultiplied_alpha(
        &self,
        src: &[u32],
        n: usize,
        left: i64,
        top: i64,
        opacity: f64,
    ) {
        let op = (opacity.clamp(0., 1.) * 255.).round() as u32;
        if op == 0 || self.target.is_null() || self.target_w == 0 || self.target_h == 0 {
            return;
        }
        let (cx0, cy0, cx1, cy1) = self
            .clip
            .get()
            .unwrap_or((0, 0, self.target_w, self.target_h));
        let (cx0, cy0, cx1, cy1) = (cx0 as i64, cy0 as i64, cx1 as i64, cy1 as i64);
        let y0 = top.max(cy0);
        let y1 = (top + n as i64).min(cy1);
        let x0 = left.max(cx0);
        let x1 = (left + n as i64).min(cx1);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let frame = std::slice::from_raw_parts_mut(self.target, self.target_w * self.target_h);
        if op == 255 {
            for y in y0..y1 {
                let srow = (y - top) as usize * n;
                let drow = y as usize * self.target_w;
                for x in x0..x1 {
                    let p = src[srow + (x - left) as usize];
                    let a = p >> 24;
                    if a == 0 {
                        continue;
                    }
                    let d = &mut frame[drow + x as usize];
                    if a == 255 {
                        *d = p;
                        continue;
                    }
                    let k = 255 - a;
                    let out_a = (a + (((*d >> 24) & 255) * k + 127) / 255).min(255);
                    let r = (((p >> 16) & 255) + (((*d >> 16) & 255) * k + 127) / 255).min(out_a);
                    let g = (((p >> 8) & 255) + (((*d >> 8) & 255) * k + 127) / 255).min(out_a);
                    let b = ((p & 255) + ((*d & 255) * k + 127) / 255).min(out_a);
                    *d = (out_a << 24) | (r << 16) | (g << 8) | b;
                }
            }
        } else {
            for y in y0..y1 {
                let srow = (y - top) as usize * n;
                let drow = y as usize * self.target_w;
                for x in x0..x1 {
                    let p = src[srow + (x - left) as usize];
                    let a = p >> 24;
                    if a == 0 {
                        continue;
                    }
                    let alpha = (a * op + 127) / 255;
                    if alpha == 0 {
                        continue;
                    }
                    let d = &mut frame[drow + x as usize];
                    let k = 255 - alpha;
                    let sr = (((p >> 16) & 255) * op + 127) / 255;
                    let sg = (((p >> 8) & 255) * op + 127) / 255;
                    let sb = ((p & 255) * op + 127) / 255;
                    let out_a = (alpha + (((*d >> 24) & 255) * k + 127) / 255).min(255);
                    let r = (sr + (((*d >> 16) & 255) * k + 127) / 255).min(out_a);
                    let g = (sg + (((*d >> 8) & 255) * k + 127) / 255).min(out_a);
                    let b = (sb + ((*d & 255) * k + 127) / 255).min(out_a);
                    *d = (out_a << 24) | (r << 16) | (g << 8) | b;
                }
            }
        }
    }
    unsafe fn clear_art(&mut self) {
        self.tint = None;
        if !self.texture.is_null() {
            GdipDeleteBrush(self.texture);
            self.texture = null_mut();
        }
        if !self.art.is_null() {
            GdipDisposeImage(self.art);
            self.art = null_mut();
        }
    }
}
/// COLORREF (0x00BBGGRR) to opaque GDI+ ARGB.
fn argb(color: u32) -> u32 {
    0xff000000 | ((color & 255) << 16) | (color & 0xff00) | ((color >> 16) & 255)
}
/// COLORREF (0x00BBGGRR) with opacity `alpha` (0..=1) to GDI+ ARGB.
fn argb_alpha(color: u32, alpha: f64) -> u32 {
    let a = (alpha.clamp(0., 1.) * 255.).round() as u32;
    (a << 24) | (argb(color) & 0x00ff_ffff)
}
fn accent(pixels: &[u32]) -> Option<u32> {
    let (mut r, mut g, mut b, mut total) = (0., 0., 0., 0.);
    for &p in pixels {
        let c = [
            ((p >> 16) & 255) as f64,
            ((p >> 8) & 255) as f64,
            (p & 255) as f64,
        ];
        let sat = c.iter().cloned().fold(0., f64::max) - c.iter().cloned().fold(255., f64::min);
        let w = sat * sat + 1.;
        r += c[0] * w;
        g += c[1] * w;
        b += c[2] * w;
        total += w;
    }
    if total == 0. {
        return None;
    }
    let (r, g, b) = (r / total, g / total, b / total);
    let peak = r.max(g).max(b).max(1.);
    let lift = |c: f64| ((c * 225. / peak) * 0.82 + 255. * 0.18).round().min(255.) as u32;
    Some(lift(r) | lift(g) << 8 | lift(b) << 16)
}
impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            if !self.attr.is_null() {
                GdipDisposeImageAttributes(self.attr);
            }
            self.clear_art();
            self.set_icon(None);
            GdipDeletePath(self.path);
            if !self.pen.is_null() {
                GdipDeletePen(self.pen);
            }
            GdipDeleteBrush(self.brush);
            GdipDeleteGraphics(self.graphics);
            GdipDisposeImage(self.image);
            GdiplusShutdown(self.token);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argb_alpha_packs_colorref_and_clamps_alpha() {
        assert_eq!(argb_alpha(0x0033_2211, 1.0), 0xff11_2233);
        assert_eq!(argb_alpha(0x00ff_ffff, 0.0), 0x00ff_ffff);
        assert_eq!(argb_alpha(0x00ff_ffff, 0.5), 0x80ff_ffff);
        assert_eq!(argb_alpha(0x0010_2030, -0.5), 0x0030_2010);
        assert_eq!(argb_alpha(0x0010_2030, 1.5), 0xff30_2010);
    }

    #[test]
    fn round_alpha_ring_polygon_and_clip_preserve_opaque_alpha() {
        let bg = 0xff30_5070u32;
        let mut pixels = vec![bg; 64 * 48];
        unsafe {
            let r = Renderer::new(pixels.as_mut_ptr(), 64, 48, 1.0);
            r.round_alpha(12., 10., 40., 24., 12., 0x00ff_ffff, 0.25);

            let center = pixels[22 * 64 + 32];
            assert_eq!(center >> 24, 0xff);
            let (cr, cg, cb) = ((center >> 16) & 0xff, (center >> 8) & 0xff, center & 0xff);
            assert!(cr > 0x30 && cr < 0xff);
            assert!(cg > 0x50 && cg < 0xff);
            assert!(cb > 0x70 && cb < 0xff);
            assert_eq!(pixels[2 * 64 + 2], bg);
            assert!(pixels.iter().all(|&px| (px >> 24) == 0xff));

            // Clipped fill must not touch pixels outside the clip rect.
            pixels.fill(bg);
            r.set_clip(20., 10., 20., 20.);
            r.round_alpha(0., 0., 64., 48., 0., 0x00ff_ffff, 0.5);
            r.ring_alpha(30., 20., 8., 2., 0., 360., 0x00ff_ffff, 0.5);
            r.stroke_round_alpha(22., 12., 16., 16., 4., 1.5, 0x00ff_ffff, 0.5);
            r.polygon_alpha([(22., 12.), (38., 12.), (30., 28.)], 0x00ff_ffff, 0.5);
            r.reset_clip();
            assert_eq!(pixels[20 * 64 + 5], bg);
            assert_eq!(pixels[20 * 64 + 55], bg);
            assert_ne!(pixels[20 * 64 + 30], bg);
            assert!(pixels.iter().all(|&px| (px >> 24) == 0xff));

            // Zero/NaN alpha and negative/out-of-bounds coordinates stay safe and opaque.
            let before = pixels.clone();
            r.round_alpha(0., 0., 64., 48., 0., 0x00ff_ffff, 0.0);
            r.round_alpha(0., 0., 64., 48., 0., 0x00ff_ffff, f64::NAN);
            r.ring_alpha(10., 10., 8., 2., 0., 360., 0x00ff_ffff, f64::NAN);
            r.ring_alpha(10., 10., 8., 2., 0., f64::NAN, 0x00ff_ffff, 0.5);
            r.stroke_round_alpha(10., 10., 20., 20., 4., 1.5, 0x00ff_ffff, f64::NAN);
            r.polygon_alpha([(0., 0.), (10., 0.), (5., 10.)], 0x00ff_ffff, f64::NAN);
            assert_eq!(pixels, before);
            r.round_alpha(-10., -10., 30., 30., 6., 0x00ff_ffff, 0.2);
            assert!(pixels.iter().all(|&px| (px >> 24) == 0xff));
        }
    }

    #[test]
    fn draw_icon_arc_caches_scaled_icon_and_respects_opacity_and_clip() {
        let bg = 0xff20_2024u32;
        let mut pixels = vec![bg; 64 * 64];
        let src_n = crate::notify::ICON_PX;
        let icon: std::sync::Arc<[u32]> = vec![0xffff_4020u32; src_n * src_n].into();
        unsafe {
            let r = Renderer::new(pixels.as_mut_ptr(), 64, 64, 1.0);
            assert!(r.draw_icon_arc(&icon, 16., 16., 32., 8., 1.0));
            assert_eq!(r.notif_icon_cache.borrow().len(), 1);
            // Center of icon is painted opaque red-orange, background stays untouched.
            assert_eq!(pixels[32 * 64 + 32] >> 24, 0xff);
            assert_ne!(pixels[32 * 64 + 32], bg);
            assert_eq!(pixels[2 * 64 + 2], bg);

            // Second draw at half opacity hits the same cache slot without re-rendering.
            pixels.fill(bg);
            assert!(r.draw_icon_arc(&icon, 16., 16., 32., 8., 0.5));
            assert_eq!(r.notif_icon_cache.borrow().len(), 1);
            let mid = pixels[32 * 64 + 32];
            assert_eq!(mid >> 24, 0xff);
            let r_ch = (mid >> 16) & 0xff;
            assert!(r_ch > 0x20 && r_ch < 0xff);

            // Clip rect prevents writes outside the clipped region.
            pixels.fill(bg);
            r.set_clip(0., 0., 24., 64.);
            assert!(r.draw_icon_arc(&icon, 16., 16., 32., 8., 1.0));
            r.reset_clip();
            assert_eq!(pixels[32 * 64 + 40], bg);
            assert_ne!(pixels[32 * 64 + 20], bg);
            assert!(pixels.iter().all(|&px| (px >> 24) == 0xff));
        }
    }

    #[test]
    fn translucent_pargb_blends_without_opaque_boxes_or_alpha_overflow() {
        // Premultiplied ~80% translucent dark tint (alpha = 0xcc, R=0x0b, G=0x0c, B=0x0e <= 0xcc).
        let bg = 0xcc0b_0c0eu32;
        let mut pixels = vec![bg; 64 * 64];
        let src_n = crate::notify::ICON_PX;
        let icon: std::sync::Arc<[u32]> = vec![0xffff_4020u32; src_n * src_n].into();
        unsafe {
            let r = Renderer::new(pixels.as_mut_ptr(), 64, 64, 1.0);
            r.round_alpha(12., 12., 40., 24., 12., 0x00ff_ffff, 0.25);
            r.stroke_round_alpha(12., 40., 40., 16., 8., 1.5, 0x00ff_ffff, 0.5);
            assert!(r.draw_icon_arc(&icon, 20., 16., 16., 4., 0.5));
            r.flush();

            // Untouched corner of the rounded rect's bounding box must keep translucent alpha 0xcc
            // (no opaque 0xff bounding box stamped around rounded shapes).
            assert_eq!(pixels[12 * 64 + 12], bg);
            assert_eq!(pixels[2 * 64 + 2], bg);
            // Drawn semi-transparent fill smoothly increases alpha above 0xcc without jumping to 0xff.
            let fill_px = pixels[24 * 64 + 44];
            let fill_a = fill_px >> 24;
            assert!(fill_a > 0xcc && fill_a < 0xff);
            // Every pixel must satisfy the UpdateLayeredWindow premultiplied invariant (R,G,B <= A).
            for &px in &pixels {
                let a = (px >> 24) & 0xff;
                let red = (px >> 16) & 0xff;
                let grn = (px >> 8) & 0xff;
                let blu = px & 0xff;
                assert!(red <= a && grn <= a && blu <= a);
            }
        }
    }
}
