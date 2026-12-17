use std::ptr::null_mut;

use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::*;

pub const PIXEL_32BPP_PARGB: i32 = 0x000E_200B;
pub const PIXEL_32BPP_ARGB: i32 = 0x0026_200A;

pub fn startup() -> usize {
    let mut token = 0usize;
    let input = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
    unsafe {
        GdiplusStartup(&mut token, &input, null_mut());
    }
    token
}

pub fn shutdown(token: usize) {
    unsafe { GdiplusShutdown(token) }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn with_alpha(c: u32, f: f32) -> u32 {
    let a = ((c >> 24) as f32 * f.clamp(0.0, 1.0)).round() as u32;
    (a << 24) | (c & 0x00FF_FFFF)
}

/// Blends two colours: t = 0 gives a, t = 1 gives b (alpha too).
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let x = ((a >> shift) & 0xFF) as f32;
        let y = ((b >> shift) & 0xFF) as f32;
        ((x + (y - x) * t).round() as u32) << shift
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

/// Mixes a colour toward white by `f` (0..1), keeping its alpha.
pub fn lighten(c: u32, f: f32) -> u32 {
    let f = f.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let v = ((c >> shift) & 0xFF) as f32;
        ((v + (255.0 - v) * f).round() as u32) << shift
    };
    (c & 0xFF00_0000) | ch(16) | ch(8) | ch(0)
}

/// Mixes a colour toward black by `f` (0..1), keeping its alpha.
pub fn darken(c: u32, f: f32) -> u32 {
    let k = 1.0 - f.clamp(0.0, 1.0);
    let ch = |shift: u32| ((((c >> shift) & 0xFF) as f32 * k).round() as u32) << shift;
    (c & 0xFF00_0000) | ch(16) | ch(8) | ch(0)
}

/// A 32-bit top-down DIB section with a GDI+ bitmap sharing its pixels.
pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub hdc: HDC,
    hbmp: HBITMAP,
    old: HGDIOBJ,
    bitmap: *mut GpBitmap,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Surface> {
        unsafe {
            let screen = GetDC(None);
            let hdc = CreateCompatibleDC(screen);
            ReleaseDC(None, screen);
            let (hbmp, bits) = dib(hdc, w, h)?;
            let old = SelectObject(hdc, hbmp);
            let mut bitmap = null_mut();
            GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_32BPP_PARGB, Some(bits as *const u8), &mut bitmap);
            if bitmap.is_null() {
                SelectObject(hdc, old);
                let _ = DeleteObject(hbmp);
                let _ = DeleteDC(hdc);
                return None;
            }
            Some(Surface { w, h, hdc, hbmp, old, bitmap })
        }
    }

    pub fn painter(&self) -> Option<Painter> {
        Painter::from_bitmap(self.bitmap)
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.bitmap as *mut GpImage);
            SelectObject(self.hdc, self.old);
            let _ = DeleteObject(self.hbmp);
            let _ = DeleteDC(self.hdc);
        }
    }
}

pub(crate) unsafe fn dib(hdc: HDC, w: i32, h: i32) -> Option<(HBITMAP, *mut core::ffi::c_void)> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = null_mut();
    let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    if bits.is_null() {
        let _ = DeleteObject(hbmp);
        return None;
    }
    Some((hbmp, bits))
}

pub struct Fonts {
    families: Vec<*mut GpFontFamily>,
    fonts: Vec<*mut GpFont>,
    formats: Vec<*mut GpStringFormat>,
    pub clock: *mut GpFont,
    pub small: *mut GpFont,
    pub title: *mut GpFont,
    pub body: *mut GpFont,
    /// Larger title for the music panel.
    pub big: *mut GpFont,
    /// Smallest text: calendar days and labels in the control centre.
    pub tiny: *mut GpFont,
    /// Large numbers (clock and timer in the control centre).
    pub huge: *mut GpFont,
    pub near: *mut GpStringFormat,
    pub center: *mut GpStringFormat,
    pub far: *mut GpStringFormat,
    /// Left-aligned text that wraps onto more lines (Kapi's speech bubble).
    pub wrap: *mut GpStringFormat,
}

unsafe fn family(name: &str) -> *mut GpFontFamily {
    let w = wide(name);
    let mut fam = null_mut();
    GdipCreateFontFamilyFromName(PCWSTR(w.as_ptr()), null_mut(), &mut fam);
    fam
}

unsafe fn font(fam: *mut GpFontFamily, size: f32, style: i32) -> *mut GpFont {
    let mut f = null_mut();
    GdipCreateFont(fam, size, style, UnitPixel, &mut f);
    f
}

unsafe fn format(align: StringAlignment) -> *mut GpStringFormat {
    let mut f = null_mut();
    GdipCreateStringFormat(StringFormatFlagsNoWrap.0, 0, &mut f);
    GdipSetStringFormatAlign(f, align);
    GdipSetStringFormatLineAlign(f, StringAlignmentCenter);
    GdipSetStringFormatTrimming(f, StringTrimmingEllipsisCharacter);
    f
}

unsafe fn wrap_format() -> *mut GpStringFormat {
    let mut f = null_mut();
    GdipCreateStringFormat(0, 0, &mut f);
    GdipSetStringFormatAlign(f, StringAlignmentNear);
    GdipSetStringFormatLineAlign(f, StringAlignmentNear);
    GdipSetStringFormatTrimming(f, StringTrimmingEllipsisWord);
    f
}

impl Fonts {
    pub fn new(name: &str, size_px: f32) -> Fonts {
        unsafe {
            let mut families = Vec::new();
            let mut base = family(name);
            if base.is_null() {
                base = family("Segoe UI");
            }
            if base.is_null() {
                let mut g = null_mut();
                GdipGetGenericFontFamilySansSerif(&mut g);
                base = g;
            } else {
                families.push(base);
            }
            let mut semi = if name.eq_ignore_ascii_case("Segoe UI") { family("Segoe UI Semibold") } else { null_mut() };
            let semi_style = if semi.is_null() {
                semi = base;
                FontStyleBold.0
            } else {
                families.push(semi);
                FontStyleRegular.0
            };
            let clock = font(semi, size_px, semi_style);
            let small = font(base, size_px * 0.85, FontStyleRegular.0);
            let title = font(semi, size_px, semi_style);
            let body = font(base, size_px * 0.9, FontStyleRegular.0);
            let big = font(semi, size_px * 1.15, semi_style);
            let tiny = font(base, size_px * 0.77, FontStyleRegular.0);
            let huge = font(semi, size_px * 1.85, semi_style);
            let near = format(StringAlignmentNear);
            let center = format(StringAlignmentCenter);
            let far = format(StringAlignmentFar);
            let wrap = wrap_format();
            Fonts {
                families,
                fonts: vec![clock, small, title, body, big, tiny, huge],
                formats: vec![near, center, far, wrap],
                clock,
                small,
                title,
                body,
                big,
                tiny,
                huge,
                near,
                center,
                far,
                wrap,
            }
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            for f in &self.fonts {
                if !f.is_null() {
                    GdipDeleteFont(*f);
                }
            }
            for f in &self.formats {
                if !f.is_null() {
                    GdipDeleteStringFormat(*f);
                }
            }
            for f in &self.families {
                GdipDeleteFontFamily(*f);
            }
        }
    }
}

pub struct Painter {
    g: *mut GpGraphics,
}

impl Painter {
    fn from_bitmap(bitmap: *mut GpBitmap) -> Option<Painter> {
        unsafe {
            let mut g = null_mut();
            GdipGetImageGraphicsContext(bitmap as *mut GpImage, &mut g);
            if g.is_null() {
                return None;
            }
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAlias);
            GdipSetCompositingQuality(g, CompositingQualityHighQuality);
            Some(Painter { g })
        }
    }

    pub fn clear(&self) {
        unsafe {
            GdipGraphicsClear(self.g, 0);
        }
    }

    fn round_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(FillModeAlternate, &mut p);
            let r = r.min(w / 2.0).min(h / 2.0).max(0.5);
            let d = r * 2.0;
            GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(p);
            p
        }
    }

    pub fn fill_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let p = Self::round_path(x, y, w, h, r);
            let mut b = null_mut();
            GdipCreateSolidFill(color, &mut b);
            GdipFillPath(self.g, b as *mut GpBrush, p);
            GdipDeleteBrush(b as *mut GpBrush);
            GdipDeletePath(p);
        }
    }

    pub fn stroke_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32, width: f32) {
        unsafe {
            let p = Self::round_path(x, y, w, h, r);
            let mut pen = null_mut();
            GdipCreatePen1(color, width, UnitPixel, &mut pen);
            GdipDrawPath(self.g, pen, p);
            GdipDeletePen(pen);
            GdipDeletePath(p);
        }
    }

    pub fn clip_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        unsafe {
            let p = Self::round_path(x, y, w, h, r);
            GdipSetClipPath(self.g, p, CombineModeReplace);
            GdipDeletePath(p);
        }
    }

    /// Like fill_round, but shaded from `top` (upper left) to `bottom` (lower right).
    pub fn fill_round_gradient(&self, x: f32, y: f32, w: f32, h: f32, r: f32, top: u32, bottom: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let p = Self::round_path(x, y, w, h, r);
            let rect = RectF { X: x, Y: y, Width: w, Height: h };
            let mut b = null_mut();
            GdipCreateLineBrushFromRect(&rect, top, bottom, LinearGradientModeForwardDiagonal, WrapModeTileFlipXY, &mut b);
            if !b.is_null() {
                GdipFillPath(self.g, b as *mut GpBrush, p);
                GdipDeleteBrush(b as *mut GpBrush);
            }
            GdipDeletePath(p);
        }
    }

    /// Remembers the current clip, then narrows it to a rounded rectangle. Undo with `restore`.
    pub fn save_clip_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> u32 {
        unsafe {
            let mut state = 0u32;
            GdipSaveGraphics(self.g, &mut state);
            let p = Self::round_path(x, y, w, h, r);
            GdipSetClipPath(self.g, p, CombineModeIntersect);
            GdipDeletePath(p);
            state
        }
    }

    pub fn restore(&self, state: u32) {
        unsafe {
            GdipRestoreGraphics(self.g, state);
        }
    }

    pub fn image(&self, img: &Image, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            GdipSetInterpolationMode(self.g, InterpolationModeHighQualityBicubic);
            GdipDrawImageRect(self.g, img.bmp as *mut GpImage, x, y, w, h);
        }
    }

    /// Draws the part (sx, sy, sw, sh) of a picture into the box (x, y, w, h).
    pub fn image_part(&self, img: &Image, x: f32, y: f32, w: f32, h: f32, sx: i32, sy: i32, sw: i32, sh: i32) {
        unsafe {
            GdipSetInterpolationMode(self.g, InterpolationModeHighQualityBicubic);
            GdipDrawImageRectRect(
                self.g,
                img.bmp as *mut GpImage,
                x,
                y,
                w,
                h,
                sx as f32,
                sy as f32,
                sw as f32,
                sh as f32,
                UnitPixel,
                null_mut(),
                0,
                null_mut(),
            );
        }
    }

    /// A soft shadow under a rounded box: a few widening, very faint layers, a little lower than the box.
    /// A soft shadow under a rounded shape, drawn only as rings around it (the opaque shape covers the middle),
    /// so a big panel costs about as little as a small pill.
    pub fn soft_shadow(&self, x: f32, y: f32, w: f32, h: f32, r: f32, spread: f32, strength: f32) {
        let steps = 6;
        // the hole sits a hair inside the shape, so no light seam shows along the edge
        let inset = 1.5;
        for i in 0..steps {
            let k = (i + 1) as f32 / steps as f32;
            let g = spread * k;
            let a = strength * (1.0 - k) * (1.0 - k) * 0.5 + strength * 0.04;
            unsafe {
                let mut p = null_mut();
                GdipCreatePath(FillModeAlternate, &mut p);
                Self::add_round(p, x - g * 0.7, y + g * 0.35, w + g * 1.4, h + g * 0.9, r + g * 0.7);
                Self::add_round(p, x + inset, y + inset, (w - inset * 2.0).max(1.0), (h - inset * 2.0).max(1.0), (r - inset).max(0.5));
                let mut b = null_mut();
                GdipCreateSolidFill(with_alpha(0xFF000000, a), &mut b);
                GdipFillPath(self.g, b as *mut GpBrush, p);
                GdipDeleteBrush(b as *mut GpBrush);
                GdipDeletePath(p);
            }
        }
    }

    /// Adds one closed rounded rectangle to a path.
    unsafe fn add_round(p: *mut GpPath, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.5);
        let d = r * 2.0;
        GdipStartPathFigure(p);
        GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(p);
    }

    /// Kept for callers; blending stays the same while shapes move.
    /// Switching to the fast blend made every see-through part (the cards of the control centre, the shadow)
    /// darker while moving and lighter at rest, which showed as a blink on every drag and drop.
    pub fn fast(&self, _on: bool) {}

    /// Copies a part of another surface 1:1 (no scaling), honouring the current clip.
    pub fn copy_from(&self, src: &Surface, sx: i32, sy: i32, sw: i32, sh: i32, dx: f32, dy: f32) {
        unsafe {
            GdipSetInterpolationMode(self.g, InterpolationModeNearestNeighbor);
            GdipDrawImageRectRect(
                self.g,
                src.bitmap as *mut GpImage,
                dx,
                dy,
                sw as f32,
                sh as f32,
                sx as f32,
                sy as f32,
                sw as f32,
                sh as f32,
                UnitPixel,
                null_mut(),
                0,
                null_mut(),
            );
        }
    }

    /// Like copy_from, but see-through: alpha 0 draws nothing, 1 the picture as it is.
    pub fn copy_from_alpha(&self, src: &Surface, sx: i32, sy: i32, sw: i32, sh: i32, dx: f32, dy: f32, alpha: f32) {
        let a = alpha.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        if a >= 1.0 {
            self.copy_from(src, sx, sy, sw, sh, dx, dy);
            return;
        }
        unsafe {
            let mut attr = null_mut();
            if GdipCreateImageAttributes(&mut attr) != Status(0) || attr.is_null() {
                self.copy_from(src, sx, sy, sw, sh, dx, dy);
                return;
            }
            let mut m = ColorMatrix { m: [0.0; 25] };
            m.m[0] = 1.0;
            m.m[6] = 1.0;
            m.m[12] = 1.0;
            m.m[18] = a;
            m.m[24] = 1.0;
            GdipSetImageAttributesColorMatrix(attr, ColorAdjustTypeDefault, true, &m, null_mut(), ColorMatrixFlagsDefault);
            GdipSetInterpolationMode(self.g, InterpolationModeNearestNeighbor);
            GdipDrawImageRectRect(
                self.g,
                src.bitmap as *mut GpImage,
                dx,
                dy,
                sw as f32,
                sh as f32,
                sx as f32,
                sy as f32,
                sw as f32,
                sh as f32,
                UnitPixel,
                attr,
                0,
                null_mut(),
            );
            GdipDisposeImageAttributes(attr);
        }
    }

    pub fn fill_ellipse(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        unsafe {
            let mut b = null_mut();
            GdipCreateSolidFill(color, &mut b);
            GdipFillEllipse(self.g, b as *mut GpBrush, x, y, w, h);
            GdipDeleteBrush(b as *mut GpBrush);
        }
    }

    pub fn fill_polygon(&self, pts: &[(f32, f32)], color: u32) {
        let pts: Vec<PointF> = pts.iter().map(|&(x, y)| PointF { X: x, Y: y }).collect();
        unsafe {
            let mut b = null_mut();
            GdipCreateSolidFill(color, &mut b);
            GdipFillPolygon(self.g, b as *mut GpBrush, pts.as_ptr(), pts.len() as i32, FillModeAlternate);
            GdipDeleteBrush(b as *mut GpBrush);
        }
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: u32, width: f32) {
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(color, width, UnitPixel, &mut pen);
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            GdipDrawLine(self.g, pen, x1, y1, x2, y2);
            GdipDeletePen(pen);
        }
    }

    pub fn arc(&self, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32, color: u32, width: f32) {
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(color, width, UnitPixel, &mut pen);
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            GdipDrawArc(self.g, pen, x, y, w, h, start, sweep);
            GdipDeletePen(pen);
        }
    }

    /// Rotates everything drawn after this call by `deg` degrees around (cx, cy) and moves it by (dx, dy).
    pub fn transform(&self, cx: f32, cy: f32, deg: f32, dx: f32, dy: f32) {
        unsafe {
            GdipResetWorldTransform(self.g);
            GdipTranslateWorldTransform(self.g, -cx, -cy, MatrixOrderAppend);
            GdipRotateWorldTransform(self.g, deg, MatrixOrderAppend);
            GdipTranslateWorldTransform(self.g, cx + dx, cy + dy, MatrixOrderAppend);
        }
    }

    pub fn reset_transform(&self) {
        unsafe {
            GdipResetWorldTransform(self.g);
        }
    }

    pub fn text(&self, s: &str, font: *mut GpFont, fmt: *mut GpStringFormat, x: f32, y: f32, w: f32, h: f32, color: u32) {
        if s.is_empty() || w <= 1.0 || font.is_null() {
            return;
        }
        let ws: Vec<u16> = s.encode_utf16().collect();
        let rect = RectF { X: x, Y: y, Width: w, Height: h };
        unsafe {
            let mut b = null_mut();
            GdipCreateSolidFill(color, &mut b);
            GdipDrawString(self.g, PCWSTR(ws.as_ptr()), ws.len() as i32, font, &rect, fmt, b as *mut GpBrush);
            GdipDeleteBrush(b as *mut GpBrush);
        }
    }

    /// Height of text wrapped inside `width`.
    pub fn measure_height(&self, s: &str, font: *mut GpFont, fmt: *mut GpStringFormat, width: f32) -> f32 {
        if s.is_empty() || font.is_null() {
            return 0.0;
        }
        let ws: Vec<u16> = s.encode_utf16().collect();
        let layout = RectF { X: 0.0, Y: 0.0, Width: width.max(1.0), Height: 10000.0 };
        let mut out = RectF::default();
        unsafe {
            GdipMeasureString(self.g, PCWSTR(ws.as_ptr()), ws.len() as i32, font, &layout, fmt, &mut out, null_mut(), null_mut());
        }
        out.Height
    }

    pub fn measure(&self, s: &str, font: *mut GpFont, fmt: *mut GpStringFormat) -> f32 {
        if s.is_empty() || font.is_null() {
            return 0.0;
        }
        let ws: Vec<u16> = s.encode_utf16().collect();
        let layout = RectF { X: 0.0, Y: 0.0, Width: 10000.0, Height: 1000.0 };
        let mut out = RectF::default();
        unsafe {
            GdipMeasureString(self.g, PCWSTR(ws.as_ptr()), ws.len() as i32, font, &layout, fmt, &mut out, null_mut(), null_mut());
        }
        out.Width
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
        }
    }
}

/// A picture kept in memory, such as the album art.
pub struct Image {
    bmp: *mut GpBitmap,
    _pixels: Vec<u32>,
}

impl Image {
    pub fn from_pixels(side: i32, pixels: Vec<u32>) -> Option<Image> {
        if pixels.len() < (side * side) as usize {
            return None;
        }
        unsafe {
            let mut bmp = null_mut();
            GdipCreateBitmapFromScan0(side, side, side * 4, PIXEL_32BPP_ARGB, Some(pixels.as_ptr() as *const u8), &mut bmp);
            if bmp.is_null() {
                return None;
            }
            Some(Image { bmp, _pixels: pixels })
        }
    }
}

impl Image {
    pub fn from_raw(w: i32, h: i32, pixels: Vec<u32>) -> Option<Image> {
        if pixels.len() < (w * h) as usize {
            return None;
        }
        unsafe {
            let mut bmp = null_mut();
            GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_32BPP_PARGB, Some(pixels.as_ptr() as *const u8), &mut bmp);
            if bmp.is_null() {
                return None;
            }
            Some(Image { bmp, _pixels: pixels })
        }
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.bmp as *mut GpImage);
        }
    }
}

/// Decodes a picture (PNG, JPEG and so on) and crops it to a centred square of `side` pixels.
pub fn decode_square(stream: &windows::Win32::System::Com::IStream, side: i32) -> Option<Vec<u32>> {
    unsafe {
        let mut src = null_mut();
        GdipCreateBitmapFromStream(stream, &mut src);
        if src.is_null() {
            return None;
        }
        let (mut w, mut h) = (0u32, 0u32);
        GdipGetImageWidth(src as *mut GpImage, &mut w);
        GdipGetImageHeight(src as *mut GpImage, &mut h);
        let mut out = vec![0u32; (side * side) as usize];
        let mut dst = null_mut();
        if w > 0 && h > 0 {
            GdipCreateBitmapFromScan0(side, side, side * 4, PIXEL_32BPP_ARGB, Some(out.as_mut_ptr() as *const u8), &mut dst);
        }
        let mut ok = false;
        if !dst.is_null() {
            let mut g = null_mut();
            GdipGetImageGraphicsContext(dst as *mut GpImage, &mut g);
            if !g.is_null() {
                GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
                let c = w.min(h) as i32;
                let sx = (w as i32 - c) / 2;
                let sy = (h as i32 - c) / 2;
                ok = GdipDrawImageRectRectI(g, src as *mut GpImage, 0, 0, side, side, sx, sy, c, c, UnitPixel, null_mut(), 0, null_mut()).0 == 0;
                GdipDeleteGraphics(g);
            }
            GdipDisposeImage(dst as *mut GpImage);
        }
        GdipDisposeImage(src as *mut GpImage);
        if ok {
            Some(out)
        } else {
            None
        }
    }
}

/// Decodes a picture into a buffer of exactly w x h pixels (the picture is scaled to fit, not cropped).
pub fn decode_fit(stream: &windows::Win32::System::Com::IStream, w: i32, h: i32) -> Option<Vec<u32>> {
    unsafe {
        let mut src = null_mut();
        GdipCreateBitmapFromStream(stream, &mut src);
        if src.is_null() {
            return None;
        }
        let (mut iw, mut ih) = (0u32, 0u32);
        GdipGetImageWidth(src as *mut GpImage, &mut iw);
        GdipGetImageHeight(src as *mut GpImage, &mut ih);
        let mut out = vec![0u32; (w * h) as usize];
        let mut dst = null_mut();
        if iw > 0 && ih > 0 {
            GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_32BPP_PARGB, Some(out.as_mut_ptr() as *const u8), &mut dst);
        }
        let mut ok = false;
        if !dst.is_null() {
            let mut g = null_mut();
            GdipGetImageGraphicsContext(dst as *mut GpImage, &mut g);
            if !g.is_null() {
                GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
                ok = GdipDrawImageRectRectI(g, src as *mut GpImage, 0, 0, w, h, 0, 0, iw as i32, ih as i32, UnitPixel, null_mut(), 0, null_mut()).0 == 0;
                GdipDeleteGraphics(g);
            }
            GdipDisposeImage(dst as *mut GpImage);
        }
        GdipDisposeImage(src as *mut GpImage);
        if ok {
            Some(out)
        } else {
            None
        }
    }
}

/// Small tray icon: a dark pill with a light outline and an accent dot.
pub fn make_icon(size: i32, accent: u32) -> Option<windows::Win32::UI::WindowsAndMessaging::HICON> {
    use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, ICONINFO};
    unsafe {
        let screen = GetDC(None);
        let (color, bits) = dib(screen, size, size)?;
        ReleaseDC(None, screen);
        let mut bitmap = null_mut();
        GdipCreateBitmapFromScan0(size, size, size * 4, PIXEL_32BPP_ARGB, Some(bits as *const u8), &mut bitmap);
        if !bitmap.is_null() {
            if let Some(p) = Painter::from_bitmap(bitmap) {
                p.clear();
                let s = size as f32;
                let h = s * 0.56;
                let y = (s - h) / 2.0;
                p.fill_round(0.5, y, s - 1.0, h, h / 2.0, 0xFF1C1C1E);
                p.stroke_round(0.5, y, s - 1.0, h, h / 2.0, 0xCCFFFFFF, (s / 16.0).max(1.0));
                let d = h * 0.42;
                p.fill_ellipse(s - h / 2.0 - d / 2.0 - s * 0.06, y + (h - d) / 2.0, d, d, accent);
            }
            GdipDisposeImage(bitmap as *mut GpImage);
        }
        let stride = ((size + 15) / 16 * 2) as usize;
        let zeros = vec![0u8; stride * size as usize];
        let mask = CreateBitmap(size, size, 1, 1, Some(zeros.as_ptr() as *const _));
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(mask);
        let _ = DeleteObject(color);
        icon
    }
}
