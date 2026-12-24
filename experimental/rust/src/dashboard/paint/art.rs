// SPDX-License-Identifier: MPL-2.0
//! Thin GDI+ drawing layer. A window thread owns the cached fonts, logo and
//! formats. Each paint borrows its caller's double-buffered memory DC.
use super::{Area, Handle};
use crate::windows::SystemLibrary as Library;
use std::{cell::RefCell, collections::HashMap, ptr::null_mut};

pub(super) type Color = u32;
pub(super) type Point = [f32; 2];
type Bounds = [f32; 4];
type H = Handle;
const OPAQUE: u32 = 0xff000000;

#[repr(C)]
struct Startup {
    version: u32,
    callback: H,
    no_thread: i32,
    no_external_codecs: i32,
}

// The self-contained GNU toolchain does not ship GDI+ import libraries.
// Resolve the flat GDI+ ABI once, keeping its module alive with the function table.
macro_rules! gdip {
    ($($name:ident($($arg:ty),*) -> $ret:ty;)*)=>{
        #[allow(non_snake_case)]
        struct Api {
            $($name:unsafe extern "system" fn($($arg),*)->$ret,)*
            stream:unsafe extern "system" fn(*const u8,u32)->H,
            _gdiplus:Library,_shlwapi:Library,
        }
        impl Api{
            fn open()->Option<Self>{
                let gdiplus=Library::load(c"gdiplus.dll")?;
                let shlwapi=Library::load(c"shlwapi.dll")?;
                // SAFETY: signatures below match Windows' GDI+ flat API. Resolution
                // fails before initialization if any required entry is missing.
                unsafe {Some(Self {
                    $($name:std::mem::transmute::<H,unsafe extern "system" fn($($arg),*)->$ret>(
                        gdiplus.symbol(std::ffi::CStr::from_bytes_with_nul(concat!(stringify!($name),"\0").as_bytes()).ok()?)?
                    ),)*
                    stream:std::mem::transmute::<H,unsafe extern "system" fn(*const u8,u32)->H>(
                        shlwapi.symbol(c"SHCreateMemStream")?),
                    _gdiplus:gdiplus,_shlwapi:shlwapi
                })}
            }
        }
    }
}
gdip! {
    GdiplusStartup(*mut usize,*const Startup,H)->i32;
    GdiplusShutdown(usize)->();
    GdipCreateFromHDC(H,*mut H)->i32;
    GdipDeleteGraphics(H)->i32;
    GdipGraphicsClear(H,u32)->i32;
    GdipSetSmoothingMode(H,i32)->i32;
    GdipSetPixelOffsetMode(H,i32)->i32;
    GdipSetTextRenderingHint(H,i32)->i32;
    GdipSetInterpolationMode(H,i32)->i32;
    GdipLoadImageFromStream(H,*mut H)->i32;
    GdipDisposeImage(H)->i32;
    GdipDrawImageRectI(H,H,i32,i32,i32,i32)->i32;
    GdipCreateFontFamilyFromName(*const u16,H,*mut H)->i32;
    GdipDeleteFontFamily(H)->i32;
    GdipCreateFont(H,f32,i32,i32,*mut H)->i32;
    GdipDeleteFont(H)->i32;
    GdipStringFormatGetGenericTypographic(*mut H)->i32;
    GdipCloneStringFormat(H,*mut H)->i32;
    GdipSetStringFormatFlags(H,i32)->i32;
    GdipSetStringFormatAlign(H,i32)->i32;
    GdipSetStringFormatLineAlign(H,i32)->i32;
    GdipSetStringFormatTrimming(H,i32)->i32;
    GdipDeleteStringFormat(H)->i32;
    GdipDrawString(H,*const u16,i32,H,*const Bounds,H,H)->i32;
    GdipMeasureString(H,*const u16,i32,H,*const Bounds,H,*mut Bounds,*mut i32,*mut i32)->i32;
    GdipCreateSolidFill(u32,*mut H)->i32;
    GdipSetSolidFillColor(H,u32)->i32;
    GdipCreateLineBrush(*const Point,*const Point,u32,u32,i32,*mut H)->i32;
    GdipCreateLineBrushFromRectWithAngle(*const Bounds,u32,u32,f32,i32,i32,*mut H)->i32;
    GdipDeleteBrush(H)->i32;
    GdipCreatePen1(u32,f32,i32,*mut H)->i32;
    GdipCreatePen2(H,f32,i32,*mut H)->i32;
    GdipSetPenLineCap197819(H,i32,i32,i32)->i32;
    GdipSetPenLineJoin(H,i32)->i32;
    GdipDeletePen(H)->i32;
    GdipCreatePath(i32,*mut H)->i32;
    GdipResetPath(H)->i32;
    GdipAddPathArc(H,f32,f32,f32,f32,f32,f32)->i32;
    GdipClosePathFigure(H)->i32;
    GdipDeletePath(H)->i32;
    GdipFillPath(H,H,H)->i32;
    GdipDrawPath(H,H,H)->i32;
    GdipDrawArc(H,H,f32,f32,f32,f32,f32,f32)->i32;
    GdipDrawEllipse(H,H,f32,f32,f32,f32)->i32;
    GdipFillEllipse(H,H,f32,f32,f32,f32)->i32;
    GdipDrawRectangle(H,H,f32,f32,f32,f32)->i32;
    GdipFillRectangle(H,H,f32,f32,f32,f32)->i32;
    GdipDrawLines(H,H,*const Point,i32)->i32;
    GdipFillPolygon(H,H,*const Point,i32,i32)->i32;
    GdipDrawBezier(H,H,f32,f32,f32,f32,f32,f32,f32,f32)->i32;
}

pub(super) struct Art {
    api: Api,
    token: usize,
    stream: H,
    logo: H,
    brush: H,
    path: H,
    formats: [H; 4],
    fonts: RefCell<HashMap<i32, H>>,
}

impl Art {
    pub fn new() -> Option<Self> {
        let api = Api::open()?;
        let mut token = 0;
        let init = Startup {
            version: 1,
            callback: null_mut(),
            no_thread: 0,
            no_external_codecs: 1,
        };
        // SAFETY: all out parameters point to owned initialized slots. Partial
        // setup is handled by the same Drop implementation as a complete setup.
        unsafe {
            if (api.GdiplusStartup)(&mut token, &init, null_mut()) != 0 {
                return None;
            }
            let mut r = Self {
                api,
                token,
                stream: null_mut(),
                logo: null_mut(),
                brush: null_mut(),
                path: null_mut(),
                formats: [null_mut(); 4],
                fonts: RefCell::default(),
            };
            if (r.api.GdipCreateSolidFill)(OPAQUE, &mut r.brush) != 0
                || (r.api.GdipCreatePath)(0, &mut r.path) != 0
            {
                return None;
            }
            // GenericTypographic is shared by GDI+. Own only the clones,
            // each with independent alignment and wrapping.
            let mut generic = null_mut();
            if (r.api.GdipStringFormatGetGenericTypographic)(&mut generic) != 0 {
                return None;
            }
            for (i, f) in r.formats.iter_mut().enumerate() {
                if (r.api.GdipCloneStringFormat)(generic, f) != 0 {
                    return None;
                }
                if i < 3 {
                    (r.api.GdipSetStringFormatFlags)(*f, 0x1000);
                } // NoWrap
                (r.api.GdipSetStringFormatAlign)(*f, (i % 3) as i32);
                (r.api.GdipSetStringFormatLineAlign)(*f, 1);
                (r.api.GdipSetStringFormatTrimming)(*f, if i == 3 { 4 } else { 3 });
            }
            let bytes = include_bytes!("../../../../../Source/app/assets/CoolerSync-Logo-dark.png");
            r.stream = (r.api.stream)(bytes.as_ptr(), bytes.len() as u32);
            if !r.stream.is_null() {
                (r.api.GdipLoadImageFromStream)(r.stream, &mut r.logo);
            }
            Some(r)
        }
    }
    fn font(&self, px: i32) -> H {
        // Negative sizes select the display face used by the large readings.
        let mut fonts = self.fonts.borrow_mut();
        *fonts.entry(px).or_insert_with(|| {
            let mut font = null_mut();
            let name = if px < 0 {
                "Bahnschrift"
            } else if px >= 15 {
                "Segoe UI Semibold"
            } else {
                "Segoe UI"
            };
            for face in [name, "Segoe UI"] {
                let wide: Vec<_> = face.encode_utf16().chain([0]).collect();
                let mut family = null_mut();
                // SAFETY: GDI+ retains its own copy of the font family.
                unsafe {
                    if (self.api.GdipCreateFontFamilyFromName)(
                        wide.as_ptr(),
                        null_mut(),
                        &mut family,
                    ) != 0
                    {
                        continue;
                    }
                    let ok = (self.api.GdipCreateFont)(
                        family,
                        px.unsigned_abs() as f32,
                        0,
                        2,
                        &mut font,
                    ) == 0;
                    (self.api.GdipDeleteFontFamily)(family);
                    if ok {
                        break;
                    }
                }
            }
            font
        })
    }
    pub fn canvas(&self, dc: H) -> Option<Canvas<'_>> {
        let mut g = null_mut();
        // SAFETY: the memory DC belongs to the current paint and is not used
        // for any other operation until Canvas has been dropped.
        unsafe {
            if (self.api.GdipCreateFromHDC)(dc, &mut g) != 0 {
                return None;
            }
            (self.api.GdipSetSmoothingMode)(g, 4);
            (self.api.GdipSetPixelOffsetMode)(g, 2);
            (self.api.GdipSetTextRenderingHint)(g, 3);
            (self.api.GdipSetInterpolationMode)(g, 7);
            Some(Canvas {
                g,
                art: self,
                api: &self.api,
            })
        }
    }
}

impl Drop for Art {
    fn drop(&mut self) {
        let api = &self.api;
        // SAFETY: each successful creation has one owner; release images before
        // their IStream, then shut down GDI+ before unloading the libraries.
        unsafe {
            for &font in self.fonts.get_mut().values() {
                if !font.is_null() {
                    (api.GdipDeleteFont)(font);
                }
            }
            for f in self.formats {
                if !f.is_null() {
                    (api.GdipDeleteStringFormat)(f);
                }
            }
            if !self.brush.is_null() {
                (api.GdipDeleteBrush)(self.brush);
            }
            if !self.path.is_null() {
                (api.GdipDeletePath)(self.path);
            }
            if !self.logo.is_null() {
                (api.GdipDisposeImage)(self.logo);
            }
            if !self.stream.is_null() {
                // IStream inherits the first three methods of IUnknown.
                #[repr(C)]
                struct Unknown {
                    query: H,
                    add_ref: H,
                    release: unsafe extern "system" fn(H) -> u32,
                }
                let table = *self.stream.cast::<*const Unknown>();
                ((*table).release)(self.stream);
            }
            (api.GdiplusShutdown)(self.token);
        }
    }
}

#[test]
fn windows_renderer_loads_logo_fonts_and_distinct_formats() {
    let art = Art::new().expect("Windows GDI+ initialization");
    assert!(!art.logo.is_null());
    assert!(!art.font(-46).is_null());
    assert!(!art.font(13).is_null());
    for (i, format) in art.formats.iter().enumerate() {
        assert!(!art.formats[..i].contains(format));
    }
}

pub(super) struct Canvas<'a> {
    g: H,
    art: &'a Art,
    api: &'a Api,
}
impl Drop for Canvas<'_> {
    fn drop(&mut self) {
        unsafe {
            (self.api.GdipDeleteGraphics)(self.g);
        }
    }
}

impl Area {
    fn bounds(self) -> Bounds {
        [self.x as f32, self.y as f32, self.w as f32, self.h as f32]
    }
}

impl Canvas<'_> {
    pub fn clear(&self, c: Color) {
        unsafe {
            (self.api.GdipGraphicsClear)(self.g, OPAQUE | c);
        }
    }
    pub fn logo(&self, r: Area) {
        if self.art.logo.is_null() {
            self.text("CoolerSync", r, 18, 0xffffff, 0);
        } else {
            unsafe {
                (self.api.GdipDrawImageRectI)(self.g, self.art.logo, r.x, r.y, r.w, r.h);
            }
        }
    }
    fn brush(&self, c: Color) -> H {
        unsafe {
            (self.api.GdipSetSolidFillColor)(self.art.brush, OPAQUE | c);
        }
        self.art.brush
    }
    pub fn width(&self, s: &str, size: i32) -> f32 {
        let wide: Vec<_> = s.encode_utf16().collect();
        let mut bounds = [0.; 4];
        let font = self.art.font(size);
        if !font.is_null() && !wide.is_empty() {
            unsafe {
                (self.api.GdipMeasureString)(
                    self.g,
                    wide.as_ptr(),
                    wide.len() as i32,
                    font,
                    &[0., 0., 2000., 0.],
                    self.art.formats[0],
                    &mut bounds,
                    null_mut(),
                    null_mut(),
                );
            }
        }
        bounds[2]
    }
    pub fn text(&self, s: &str, r: Area, px: i32, c: Color, align: usize) {
        self.text_f(s, r.bounds(), px, c, align);
    }
    pub fn text_f(&self, s: &str, r: Bounds, px: i32, c: Color, align: usize) {
        if s.is_empty() || r[2] <= 0. || r[3] <= 0. {
            return;
        }
        let font = self.art.font(px);
        if font.is_null() {
            return;
        }
        let wide: Vec<_> = s.encode_utf16().collect();
        // SAFETY: counted UTF-16 string, live font, format and brush.
        unsafe {
            (self.api.GdipDrawString)(
                self.g,
                wide.as_ptr(),
                wide.len() as i32,
                font,
                &r,
                self.art.formats[align],
                self.brush(c),
            );
        }
    }
    fn pen(&self, c: Color, width: f32, rounded: bool, draw: impl FnOnce(H)) {
        let mut p = null_mut();
        unsafe {
            if (self.api.GdipCreatePen1)(OPAQUE | c, width, 0, &mut p) != 0 {
                return;
            }
            if rounded {
                (self.api.GdipSetPenLineCap197819)(p, 2, 2, 0);
            }
            (self.api.GdipSetPenLineJoin)(p, 2);
            draw(p);
            (self.api.GdipDeletePen)(p);
        }
    }
    pub fn rect(&self, r: Bounds, c: Color, width: f32) {
        let [x, y, w, h] = r;
        self.pen(c, width, false, |p| unsafe {
            (self.api.GdipDrawRectangle)(self.g, p, x, y, w, h);
        });
    }
    pub fn fill(&self, r: Area, c: Color) {
        let [x, y, w, h] = r.bounds();
        unsafe {
            (self.api.GdipFillRectangle)(self.g, self.brush(c), x, y, w, h);
        }
    }
    pub fn circle(&self, r: Bounds, c: Color, width: f32) {
        let [x, y, w, h] = r;
        self.pen(c, width, false, |p| unsafe {
            (self.api.GdipDrawEllipse)(self.g, p, x, y, w, h);
        });
    }
    pub fn dot(&self, x: f32, y: f32, r: f32, c: Color) {
        unsafe {
            (self.api.GdipFillEllipse)(self.g, self.brush(c), x - r, y - r, 2. * r, 2. * r);
        }
    }
    pub fn rounded(&self, r: Area, radius: f32, c: Color, edge: Option<Color>) {
        self.rounded_f(r.bounds(), radius, c, edge);
    }
    pub fn rounded_f(&self, r: Bounds, radius: f32, c: Color, edge: Option<Color>) {
        let [x, y, w, h] = r;
        let d = radius * 2.;
        let (x, y, w, h) = (x + 0.5, y + 0.5, w - 1. - d, h - 1. - d);
        let path = self.art.path;
        unsafe {
            (self.api.GdipResetPath)(path);
            for (xx, yy, angle) in [
                (x, y, 180.),
                (x + w, y, 270.),
                (x + w, y + h, 0.),
                (x, y + h, 90.),
            ] {
                (self.api.GdipAddPathArc)(path, xx, yy, d, d, angle, 90.);
            }
            (self.api.GdipClosePathFigure)(path);
            (self.api.GdipFillPath)(self.g, self.brush(c), path);
            if let Some(color) = edge {
                self.pen(color, 1., false, |p| {
                    (self.api.GdipDrawPath)(self.g, p, path);
                });
            }
        }
    }
    pub fn line(&self, x: i32, y: i32, xx: i32, yy: i32, c: Color) {
        self.lines(
            &[[x as f32, y as f32], [xx as f32, yy as f32]],
            c,
            1.,
            false,
        );
    }
    pub fn lines(&self, points: &[Point], c: Color, width: f32, round: bool) {
        if points.len() < 2 {
            return;
        }
        self.pen(c, width, round, |p| unsafe {
            (self.api.GdipDrawLines)(self.g, p, points.as_ptr(), points.len() as i32);
        });
    }
    pub fn bezier(&self, pts: [Point; 4], c: Color, width: f32) {
        let [[x, y], [a, b], [d, e], [f, g]] = pts;
        self.pen(c, width, true, |p| unsafe {
            (self.api.GdipDrawBezier)(self.g, p, x, y, a, b, d, e, f, g);
        });
    }
    pub fn triangle(&self, pts: [Point; 3], c: Color) {
        unsafe {
            (self.api.GdipFillPolygon)(self.g, self.brush(c), pts.as_ptr(), 3, 0);
        }
    }
    pub fn gradient(&self, points: &[Point], top: f32, bottom: f32) {
        let mut b = null_mut();
        unsafe {
            if (self.api.GdipCreateLineBrush)(
                &[0., top - 1.],
                &[0., bottom + 1.],
                0x46008cff,
                0x00008cff,
                0,
                &mut b,
            ) != 0
            {
                return;
            }
            (self.api.GdipFillPolygon)(self.g, b, points.as_ptr(), points.len() as i32, 0);
            (self.api.GdipDeleteBrush)(b);
        }
    }
    pub fn dial(&self, r: Bounds, thickness: f32, fraction: f32) {
        let [x, y, w, h] = r;
        self.pen(super::TRACK, thickness, true, |p| unsafe {
            (self.api.GdipDrawArc)(self.g, p, x, y, w, h, 138., 264.);
        });
        if fraction <= 0. {
            return;
        }
        let mut b = null_mut();
        let mut p = null_mut();
        unsafe {
            if (self.api.GdipCreateLineBrushFromRectWithAngle)(
                &r, 0xff086aff, 0xff34e4ff, 275., 0, 0, &mut b,
            ) != 0
            {
                return;
            }
            if (self.api.GdipCreatePen2)(b, thickness, 0, &mut p) == 0 {
                (self.api.GdipSetPenLineCap197819)(p, 2, 2, 0);
                (self.api.GdipDrawArc)(self.g, p, x, y, w, h, 138., 264. * fraction);
                (self.api.GdipDeletePen)(p);
            }
            (self.api.GdipDeleteBrush)(b);
        }
    }
}
