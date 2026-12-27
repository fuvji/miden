//! Minimal GDI+ flat API, loaded from gdiplus.dll at runtime so no import
//! library is needed.

#![allow(non_snake_case, dead_code, clippy::type_complexity)]

use miden_core::win::DynLib;
use std::ffi::c_void;

pub const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

#[repr(C)]
pub struct StartupInput {
    version: u32,
    debug: *const c_void,
    suppress_background: i32,
    suppress_external_codecs: i32,
}

macro_rules! gdiplus_api {
    ($( $field:ident : $name:literal fn($($arg:ty),*) -> $ret:ty; )*) => {
        pub struct Gdiplus {
            $(pub $field: unsafe extern "system" fn($($arg),*) -> $ret,)*
            _dll: DynLib,
        }

        impl Gdiplus {
            pub fn load() -> Option<Self> {
                let dll = DynLib::load("gdiplus.dll")?;
                let api = Self {
                    $( $field: unsafe { dll.sym::<unsafe extern "system" fn($($arg),*) -> $ret>($name) }?, )*
                    _dll: dll,
                };
                let input = StartupInput { version: 1, debug: std::ptr::null(), suppress_background: 0, suppress_external_codecs: 1 };
                let mut token: usize = 0;
                if unsafe { (api.startup)(&mut token, &input, std::ptr::null_mut()) } != 0 {
                    return None;
                }
                Some(api)
            }
        }
    };
}

// SAFETY: GDI+ functions are process-wide and stateless with respect to the
// caller; the wrapper only stores function pointers.
unsafe impl Send for Gdiplus {}
unsafe impl Sync for Gdiplus {}

gdiplus_api! {
    startup: "GdiplusStartup" fn(*mut usize, *const StartupInput, *mut c_void) -> i32;
    shutdown: "GdiplusShutdown" fn(usize) -> ();
    create_bitmap: "GdipCreateBitmapFromScan0" fn(i32, i32, i32, i32, *mut u8, *mut *mut c_void) -> i32;
    create_bitmap_from_stream: "GdipCreateBitmapFromStream" fn(*mut c_void, *mut *mut c_void) -> i32;
    set_interpolation: "GdipSetInterpolationMode" fn(*mut c_void, i32) -> i32;
    dispose_image: "GdipDisposeImage" fn(*mut c_void) -> i32;
    get_graphics: "GdipGetImageGraphicsContext" fn(*mut c_void, *mut *mut c_void) -> i32;
    delete_graphics: "GdipDeleteGraphics" fn(*mut c_void) -> i32;
    graphics_clear: "GdipGraphicsClear" fn(*mut c_void, u32) -> i32;
    set_smoothing: "GdipSetSmoothingMode" fn(*mut c_void, i32) -> i32;
    set_pixel_offset: "GdipSetPixelOffsetMode" fn(*mut c_void, i32) -> i32;
    set_text_hint: "GdipSetTextRenderingHint" fn(*mut c_void, i32) -> i32;
    create_solid_fill: "GdipCreateSolidFill" fn(u32, *mut *mut c_void) -> i32;
    delete_brush: "GdipDeleteBrush" fn(*mut c_void) -> i32;
    create_pen: "GdipCreatePen1" fn(u32, f32, i32, *mut *mut c_void) -> i32;
    delete_pen: "GdipDeletePen" fn(*mut c_void) -> i32;
    create_path: "GdipCreatePath" fn(i32, *mut *mut c_void) -> i32;
    delete_path: "GdipDeletePath" fn(*mut c_void) -> i32;
    add_arc: "GdipAddPathArc" fn(*mut c_void, f32, f32, f32, f32, f32, f32) -> i32;
    add_line: "GdipAddPathLine" fn(*mut c_void, f32, f32, f32, f32) -> i32;
    add_bezier: "GdipAddPathBezier" fn(*mut c_void, f32, f32, f32, f32, f32, f32, f32, f32) -> i32;
    close_figure: "GdipClosePathFigure" fn(*mut c_void) -> i32;
    fill_path: "GdipFillPath" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
    draw_path: "GdipDrawPath" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
    draw_line: "GdipDrawLine" fn(*mut c_void, *mut c_void, f32, f32, f32, f32) -> i32;
    fill_ellipse: "GdipFillEllipse" fn(*mut c_void, *mut c_void, f32, f32, f32, f32) -> i32;
    create_family: "GdipCreateFontFamilyFromName" fn(*const u16, *mut c_void, *mut *mut c_void) -> i32;
    delete_family: "GdipDeleteFontFamily" fn(*mut c_void) -> i32;
    create_font: "GdipCreateFont" fn(*mut c_void, f32, i32, i32, *mut *mut c_void) -> i32;
    delete_font: "GdipDeleteFont" fn(*mut c_void) -> i32;
    create_format: "GdipCreateStringFormat" fn(i32, u16, *mut *mut c_void) -> i32;
    delete_format: "GdipDeleteStringFormat" fn(*mut c_void) -> i32;
    set_format_align: "GdipSetStringFormatAlign" fn(*mut c_void, i32) -> i32;
    set_format_line_align: "GdipSetStringFormatLineAlign" fn(*mut c_void, i32) -> i32;
    set_format_flags: "GdipSetStringFormatFlags" fn(*mut c_void, i32) -> i32;
    draw_string: "GdipDrawString" fn(*mut c_void, *const u16, i32, *mut c_void, *const RectF, *mut c_void, *mut c_void) -> i32;
    measure_string: "GdipMeasureString" fn(*mut c_void, *const u16, i32, *mut c_void, *const RectF, *mut c_void, *mut RectF, *mut i32, *mut i32) -> i32;
    create_from_hdc: "GdipCreateFromHDC" fn(*mut c_void, *mut *mut c_void) -> i32;
    draw_image_rect: "GdipDrawImageRectI" fn(*mut c_void, *mut c_void, i32, i32, i32, i32) -> i32;
    new_private_collection: "GdipNewPrivateFontCollection" fn(*mut *mut c_void) -> i32;
    delete_private_collection: "GdipDeletePrivateFontCollection" fn(*mut *mut c_void) -> i32;
    add_memory_font: "GdipPrivateAddMemoryFont" fn(*mut c_void, *const c_void, i32) -> i32;
    collection_count: "GdipGetFontCollectionFamilyCount" fn(*mut c_void, *mut i32) -> i32;
    collection_families: "GdipGetFontCollectionFamilyList" fn(*mut c_void, i32, *mut *mut c_void, *mut i32) -> i32;
}
