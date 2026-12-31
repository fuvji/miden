//! Miden window: pure black, thin type, rounded shapes, drawn with GDI+ on a
//! double buffer. No timers, no animations, no idle work.

#![allow(non_snake_case, clippy::too_many_arguments)]

use crate::gdiplus::{Gdiplus, RectF, PIXEL_FORMAT_32BPP_PARGB};
use crate::{
    console, panels, Action, Info, Outcome, Toast, Tone, WM_APP_DONE, WM_APP_PANELS_CHANGED,
    WM_APP_REOPEN,
};
use miden_core::model::human_bytes;
use miden_core::{install, ops, payload, win};
use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;

type Hwnd = *mut c_void;
type Hinstance = *mut c_void;
type Hicon = *mut c_void;
type Hcursor = *mut c_void;
type Hbrush = *mut c_void;
type Hrgn = *mut c_void;
type Wndproc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETCURSOR: u32 = 0x0020;
const WM_NCHITTEST: u32 = 0x0084;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_NCCREATE: u32 = 0x0081;
const WM_SETICON: u32 = 0x0080;
const WM_TIMER: u32 = 0x0113;

/// Timer that clears the temporary status line.
const TOAST_TIMER: usize = 1;
const TOAST_MS: u32 = 6000;
const STATE_TIMER: usize = 2;
const STATE_MS: u32 = 1000;

const WS_POPUP: u32 = 0x8000_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_EX_APPWINDOW: u32 = 0x0004_0000;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const CS_DROPSHADOW: u32 = 0x0002_0000;
const SW_SHOW: i32 = 5;
const SW_MINIMIZE: i32 = 6;
const SW_HIDE: i32 = 0;
const HTCAPTION: isize = 2;
const HTCLIENT: usize = 1;
const GWLP_USERDATA: i32 = -21;
const SPI_GETWORKAREA: u32 = 0x0030;
const TME_LEAVE: u32 = 0x0000_0002;
const RDW_INVALIDATE: u32 = 0x0001;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;

// Palette: pure black, white ink, thin gray lines.
const C_TEXT: u32 = 0xFFF3F3F3;
const C_TEXT_SOFT: u32 = 0xFFB5B5B5;
const C_FAINT: u32 = 0xFF6A6A6A;
const C_CARD: u32 = 0xFF090909;
const C_CARD_LINE: u32 = 0xFF1D1D1D;
const C_BADGE_BG: u32 = 0xFF151515;
const C_BADGE_LINE: u32 = 0xFF282828;
const C_BADGE_TEXT: u32 = 0xFFC9C9C9;
const C_VALUE: u32 = 0xFFECECEC;
const C_BTN: u32 = 0xFFF2F2F2;
const C_BTN_HOVER: u32 = 0xFFFFFFFF;
const C_BTN_DOWN: u32 = 0xFFD4D4D4;
const C_GOOD: u32 = 0xFF5AD98A;
const C_BAD: u32 = 0xFFF26B6B;
const C_INFO: u32 = 0xFF8C8C8C;

const LOGICAL_W: f32 = 300.0;
const LOGICAL_H: f32 = 200.0;
const TITLE_H: f32 = 28.0;
const PAD: f32 = 12.0;

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    wnd_proc: Option<Wndproc>,
    cls_extra: i32,
    wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: Hicon,
    h_cursor: Hcursor,
    hbr_background: Hbrush,
    menu_name: *const u16,
    class_name: *const u16,
    h_icon_sm: Hicon,
}

#[repr(C)]
pub(crate) struct Msg {
    pub(crate) hwnd: Hwnd,
    pub(crate) message: u32,
    pub(crate) w_param: usize,
    pub(crate) l_param: isize,
    pub(crate) time: u32,
    pub(crate) pt: [i32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct PaintStruct {
    hdc: *mut c_void,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    reserved: [u8; 32],
}

#[repr(C)]
struct TrackMouse {
    cb_size: u32,
    flags: u32,
    hwnd_track: Hwnd,
    hover_time: u32,
}

#[repr(C)]
struct CreateStructW {
    create_params: *mut c_void,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpWndClass: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: Hwnd,
        hMenu: *mut c_void,
        hInstance: Hinstance,
        lpParam: *mut c_void,
    ) -> Hwnd;
    fn ShowWindow(hWnd: Hwnd, nCmdShow: i32) -> i32;
    fn UpdateWindow(hWnd: Hwnd) -> i32;
    fn GetMessageW(lpMsg: *mut Msg, hWnd: Hwnd, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
    fn TranslateMessage(lpMsg: *const Msg) -> i32;
    fn DispatchMessageW(lpMsg: *const Msg) -> isize;
    fn PostQuitMessage(nExitCode: i32);
    fn DefWindowProcW(hWnd: Hwnd, Msg: u32, wParam: usize, lParam: isize) -> isize;
    fn DestroyWindow(hWnd: Hwnd) -> i32;
    fn RedrawWindow(hWnd: Hwnd, lprcUpdate: *const Rect, hrgnUpdate: Hrgn, flags: u32) -> i32;
    fn BeginPaint(hWnd: Hwnd, lpPaint: *mut PaintStruct) -> *mut c_void;
    fn EndPaint(hWnd: Hwnd, lpPaint: *const PaintStruct) -> i32;
    fn LoadCursorW(hInstance: Hinstance, lpCursorName: *const u16) -> Hcursor;
    fn LoadIconW(hInstance: Hinstance, lpIconName: *const u16) -> Hicon;
    fn SetCursor(hCursor: Hcursor) -> Hcursor;
    fn TrackMouseEvent(lpEventTrack: *mut TrackMouse) -> i32;
    fn SetCapture(hWnd: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> i32;
    fn GetDC(hWnd: Hwnd) -> *mut c_void;
    fn ReleaseDC(hWnd: Hwnd, hDC: *mut c_void) -> i32;
    fn SetForegroundWindow(hWnd: Hwnd) -> i32;
    fn SystemParametersInfoW(
        uiAction: u32,
        uiParam: u32,
        pvParam: *mut c_void,
        fWinIni: u32,
    ) -> i32;
    fn GetDpiForSystem() -> u32;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> Hrgn;
    fn SetWindowRgn(hWnd: Hwnd, hRgn: Hrgn, bRedraw: i32) -> i32;
    fn PostMessageW(hWnd: Hwnd, Msg: u32, wParam: usize, lParam: isize) -> i32;
    fn ScreenToClient(hWnd: Hwnd, lpPoint: *mut Point) -> i32;
    fn SetWindowPos(
        hWnd: Hwnd,
        hWndInsertAfter: Hwnd,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: u32,
    ) -> i32;
    fn GetWindowLongPtrW(hWnd: Hwnd, nIndex: i32) -> isize;
    fn SetWindowLongPtrW(hWnd: Hwnd, nIndex: i32, dwNewLong: isize) -> isize;
    fn SendMessageW(hWnd: Hwnd, Msg: u32, wParam: usize, lParam: isize) -> isize;
    fn SendMessageTimeoutW(
        hWnd: Hwnd,
        Msg: u32,
        wParam: usize,
        lParam: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
    fn IsWindow(hWnd: Hwnd) -> i32;
    fn SetTimer(hWnd: Hwnd, nIDEvent: usize, uElapse: u32, lpTimerFunc: *mut c_void) -> usize;
    fn KillTimer(hWnd: Hwnd, uIDEvent: usize) -> i32;
    fn GetAsyncKeyState(vKey: i32) -> i16;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(i: i32) -> Hbrush;
}

#[link(name = "ole32")]
extern "system" {
    fn CreateStreamOnHGlobal(
        hGlobal: *mut c_void,
        fDeleteOnRelease: i32,
        ppstm: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> *mut c_void;
    fn GlobalLock(hMem: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(hMem: *mut c_void) -> i32;
    fn GlobalFree(hMem: *mut c_void) -> *mut c_void;
    fn CreateMutexW(
        lpMutexAttributes: *mut c_void,
        bInitialOwner: i32,
        lpName: *const u16,
    ) -> *mut c_void;
}

#[link(name = "user32")]
extern "system" {
    fn IsWindowVisible(hWnd: Hwnd) -> i32;
    fn EnumWindows(cb: unsafe extern "system" fn(Hwnd, isize) -> i32, lparam: isize) -> i32;
    fn GetWindowThreadProcessId(hWnd: Hwnd, pid: *mut u32) -> u32;
    fn GetCurrentProcessId() -> u32;
    fn GetClassNameW(hWnd: Hwnd, name: *mut u16, max: i32) -> i32;
    fn GetWindowTextW(hWnd: Hwnd, text: *mut u16, max: i32) -> i32;
}

/// Pixel size from a PNG header, or (0, 0) when the bytes are not a PNG.
fn png_size(bytes: &[u8]) -> (f32, f32) {
    if bytes.len() >= 24 && bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return (w as f32, h as f32);
    }
    (0.0, 0.0)
}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn invalidate(hwnd: Hwnd) {
    unsafe {
        RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INVALIDATE);
    }
}

pub(crate) fn lparam_point(lparam: isize) -> (f32, f32) {
    let x = (lparam & 0xFFFF) as i16 as f32;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
    (x, y)
}

// ---------- GDI+ resources shared by the process ----------

pub(crate) struct Fonts {
    light: *mut c_void,
    semilight: *mut c_void,
    regular: *mut c_void,
    fmt_left: *mut c_void,
    fmt_center: *mut c_void,
    fmt_right: *mut c_void,
    /// Screen graphics used only for text measurement (GDI+ needs a live
    /// Graphics for MeasureString).
    measure_g: *mut c_void,
}

// SAFETY: GDI+ font objects are immutable after creation and only read here.
unsafe impl Send for Fonts {}
unsafe impl Sync for Fonts {}

pub(crate) static GDIP: OnceLock<Gdiplus> = OnceLock::new();
pub(crate) static FONTS: OnceLock<Fonts> = OnceLock::new();

fn make_family(gp: &Gdiplus, names: &[&str]) -> *mut c_void {
    for name in names {
        let w = wide(name);
        let mut family: *mut c_void = ptr::null_mut();
        let status = unsafe { (gp.create_family)(w.as_ptr(), ptr::null_mut(), &mut family) };
        if status == 0 && !family.is_null() {
            return family;
        }
    }
    ptr::null_mut()
}

fn make_format(gp: &Gdiplus, align: i32) -> *mut c_void {
    let mut fmt: *mut c_void = ptr::null_mut();
    unsafe {
        (gp.create_format)(0, 0, &mut fmt);
        (gp.set_format_align)(fmt, align);
        (gp.set_format_line_align)(fmt, 1); // center vertically
        (gp.set_format_flags)(fmt, 0x1000 | 0x4000); // NoWrap | NoClip
    }
    fmt
}

fn init_gdiplus() -> bool {
    let Ok(gp) = Gdiplus::load().ok_or(()) else {
        return false;
    };
    let _ = GDIP.set(gp);
    let gp = GDIP.get().unwrap();
    let mut measure_g: *mut c_void = ptr::null_mut();
    unsafe {
        let screen = GetDC(ptr::null_mut());
        if !screen.is_null() {
            (gp.create_from_hdc)(screen, &mut measure_g);
            ReleaseDC(ptr::null_mut(), screen);
        }
        if !measure_g.is_null() {
            (gp.set_text_hint)(measure_g, 5); // ClearTypeGridFit: same hint as drawing
        }
    }
    let fonts = Fonts {
        light: make_family(
            gp,
            &[
                "Segoe UI Light",
                "Segoe UI Variable Display Light",
                "Segoe UI",
                "Tahoma",
                "Arial",
            ],
        ),
        semilight: make_family(gp, &["Segoe UI Semilight", "Segoe UI", "Tahoma", "Arial"]),
        regular: make_family(gp, &["Segoe UI", "Tahoma", "Arial"]),
        fmt_left: make_format(gp, 0),
        fmt_center: make_format(gp, 1),
        fmt_right: make_format(gp, 2),
        measure_g,
    };
    let _ = FONTS.set(fonts);
    true
}

#[derive(Clone, Copy)]
pub(crate) enum Weight {
    Light,
    SemiLight,
    Regular,
}

#[derive(Clone, Copy)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

pub(crate) struct Painter<'a> {
    gp: &'a Gdiplus,
    g: *mut c_void,
    fonts: &'a Fonts,
    pub(crate) scale: f32,
}

impl<'a> Painter<'a> {
    pub(crate) fn round_path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut c_void {
        let mut path: *mut c_void = ptr::null_mut();
        unsafe {
            (self.gp.create_path)(0, &mut path);
            let d = (r * 2.0).min(w).min(h).max(0.0);
            (self.gp.add_arc)(path, x, y, d, d, 180.0, 90.0);
            (self.gp.add_arc)(path, x + w - d, y, d, d, 270.0, 90.0);
            (self.gp.add_arc)(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            (self.gp.add_arc)(path, x, y + h - d, d, d, 90.0, 90.0);
            (self.gp.close_figure)(path);
        }
        path
    }

    pub(crate) fn fill_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
        unsafe {
            let path = self.round_path(x, y, w, h, r);
            let mut brush: *mut c_void = ptr::null_mut();
            (self.gp.create_solid_fill)(color, &mut brush);
            (self.gp.fill_path)(self.g, brush, path);
            (self.gp.delete_brush)(brush);
            (self.gp.delete_path)(path);
        }
    }

    pub(crate) fn stroke_round(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        color: u32,
        width: f32,
    ) {
        unsafe {
            let path = self.round_path(x, y, w, h, r);
            let mut pen: *mut c_void = ptr::null_mut();
            (self.gp.create_pen)(color, width, 2, &mut pen);
            (self.gp.draw_path)(self.g, pen, path);
            (self.gp.delete_pen)(pen);
            (self.gp.delete_path)(path);
        }
    }

    pub(crate) fn circle(&self, cx: f32, cy: f32, radius: f32, color: u32) {
        unsafe {
            let mut brush: *mut c_void = ptr::null_mut();
            (self.gp.create_solid_fill)(color, &mut brush);
            (self.gp.fill_ellipse)(
                self.g,
                brush,
                cx - radius,
                cy - radius,
                radius * 2.0,
                radius * 2.0,
            );
            (self.gp.delete_brush)(brush);
        }
    }

    pub(crate) fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: u32, width: f32) {
        unsafe {
            let mut pen: *mut c_void = ptr::null_mut();
            (self.gp.create_pen)(color, width, 2, &mut pen);
            (self.gp.draw_line)(self.g, pen, x1, y1, x2, y2);
            (self.gp.delete_pen)(pen);
        }
    }

    /// Fill a closed polygon (physical coordinates).
    pub(crate) fn fill_poly(&self, pts: &[(f32, f32)], color: u32) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let mut path: *mut c_void = ptr::null_mut();
            (self.gp.create_path)(0, &mut path);
            for pair in pts.windows(2) {
                (self.gp.add_line)(path, pair[0].0, pair[0].1, pair[1].0, pair[1].1);
            }
            (self.gp.add_line)(
                path,
                pts[pts.len() - 1].0,
                pts[pts.len() - 1].1,
                pts[0].0,
                pts[0].1,
            );
            (self.gp.close_figure)(path);
            let mut brush: *mut c_void = ptr::null_mut();
            (self.gp.create_solid_fill)(color, &mut brush);
            (self.gp.fill_path)(self.g, brush, path);
            (self.gp.delete_brush)(brush);
            (self.gp.delete_path)(path);
        }
    }

    /// Fill a closed path written as "M/L/C/Z" points on a 64-unit grid,
    /// centered on (cx, cy) and scaled by u. Every subpath adds its own
    /// figure, so the mark's separate shapes fill as one path.
    pub(crate) fn fill_svg(&self, d: &str, cx: f32, cy: f32, u: f32, color: u32) {
        let tx = |v: f32| cx + (v - 32.0) * u;
        let ty = |v: f32| cy + (v - 32.0) * u;
        let tok: Vec<&str> = d.split_whitespace().collect();
        // Small decimal parser: the mark uses exact one-decimal numbers, and
        // this keeps Rust's full float parser (about 19 KB) out of the exe.
        let num = |s: &str| -> f32 {
            let (mut int, mut frac, mut div, mut dot) = (0.0f32, 0.0f32, 1.0f32, false);
            for b in s.bytes() {
                match b {
                    b'.' => dot = true,
                    b'0'..=b'9' => {
                        let v = (b - b'0') as f32;
                        if dot {
                            div *= 10.0;
                            frac += v / div;
                        } else {
                            int = int * 10.0 + v;
                        }
                    }
                    _ => {}
                }
            }
            if s.starts_with('-') {
                -(int + frac)
            } else {
                int + frac
            }
        };
        let mut path: *mut c_void = ptr::null_mut();
        unsafe {
            (self.gp.create_path)(0, &mut path);
            let mut i = 0usize;
            let mut cur = (0.0f32, 0.0f32);
            while i < tok.len() {
                let cmd = tok[i];
                i += 1;
                let mut take = || {
                    let v = tok.get(i).map(|s| num(s)).unwrap_or(0.0);
                    i += 1;
                    v
                };
                match cmd {
                    "M" => cur = (take(), take()),
                    "L" => {
                        let p = (take(), take());
                        (self.gp.add_line)(path, tx(cur.0), ty(cur.1), tx(p.0), ty(p.1));
                        cur = p;
                    }
                    "C" => {
                        let (c1, c2, p) = ((take(), take()), (take(), take()), (take(), take()));
                        (self.gp.add_bezier)(
                            path,
                            tx(cur.0),
                            ty(cur.1),
                            tx(c1.0),
                            ty(c1.1),
                            tx(c2.0),
                            ty(c2.1),
                            tx(p.0),
                            ty(p.1),
                        );
                        cur = p;
                    }
                    "Z" => {
                        (self.gp.close_figure)(path);
                    }
                    _ => {}
                }
            }
            let mut brush: *mut c_void = ptr::null_mut();
            (self.gp.create_solid_fill)(color, &mut brush);
            (self.gp.fill_path)(self.g, brush, path);
            (self.gp.delete_brush)(brush);
            (self.gp.delete_path)(path);
        }
    }

    /// `size_px` is already in physical pixels (callers multiply by `scale`).
    pub(crate) fn font(&self, weight: Weight, size_px: f32) -> *mut c_void {
        let family = match weight {
            Weight::Light => self.fonts.light,
            Weight::SemiLight => self.fonts.semilight,
            Weight::Regular => self.fonts.regular,
        };
        let mut font: *mut c_void = ptr::null_mut();
        // Whole physical pixels only: fractional sizes blur glyph stems.
        let px = size_px.round().max(1.0);
        unsafe {
            (self.gp.create_font)(family, px, 0, 2 /* UnitPixel */, &mut font);
        }
        font
    }

    pub(crate) fn text(
        &self,
        text: &str,
        weight: Weight,
        size: f32,
        color: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        align: Align,
    ) {
        let units: Vec<u16> = text.encode_utf16().collect();
        let font = self.font(weight, size * self.scale);
        let fmt = match align {
            Align::Left => self.fonts.fmt_left,
            Align::Center => self.fonts.fmt_center,
            Align::Right => self.fonts.fmt_right,
        };
        let rect = RectF::new(x, y, w, h);
        unsafe {
            let mut brush: *mut c_void = ptr::null_mut();
            (self.gp.create_solid_fill)(color, &mut brush);
            (self.gp.draw_string)(
                self.g,
                units.as_ptr(),
                units.len() as i32,
                font,
                &rect,
                fmt,
                brush,
            );
            (self.gp.delete_brush)(brush);
            (self.gp.delete_font)(font);
        }
    }

    pub(crate) fn measure(&self, text: &str, weight: Weight, size: f32) -> f32 {
        let units: Vec<u16> = text.encode_utf16().collect();
        let font = self.font(weight, size * self.scale);
        let layout = RectF::new(0.0, 0.0, 2000.0 * self.scale, 200.0 * self.scale);
        let mut bounds = RectF::new(0.0, 0.0, 0.0, 0.0);
        unsafe {
            (self.gp.measure_string)(
                self.g,
                units.as_ptr(),
                units.len() as i32,
                font,
                &layout,
                self.fonts.fmt_left,
                &mut bounds,
                ptr::null_mut(),
                ptr::null_mut(),
            );
            (self.gp.delete_font)(font);
        }
        bounds.w
    }

    /// Draw text with a font family loaded from private font memory (used by
    /// the font previews). Falls back to nothing when the family is missing.
    pub(crate) fn text_face(
        &self,
        family: *mut c_void,
        text: &str,
        size: f32,
        color: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        align: Align,
    ) {
        if family.is_null() {
            return;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut font: *mut c_void = ptr::null_mut();
        let px = (size * self.scale).round().max(1.0);
        unsafe {
            (self.gp.create_font)(family, px, 0, 2 /* UnitPixel */, &mut font);
            if font.is_null() {
                return;
            }
            let fmt = match align {
                Align::Left => self.fonts.fmt_left,
                Align::Center => self.fonts.fmt_center,
                Align::Right => self.fonts.fmt_right,
            };
            let rect = RectF::new(x, y, w, h);
            let mut brush: *mut c_void = ptr::null_mut();
            (self.gp.create_solid_fill)(color, &mut brush);
            (self.gp.draw_string)(
                self.g,
                units.as_ptr(),
                units.len() as i32,
                font,
                &rect,
                fmt,
                brush,
            );
            (self.gp.delete_brush)(brush);
            (self.gp.delete_font)(font);
        }
    }

    /// Draw a PNG image from memory into a rectangle (physical pixels).
    /// Returns false when the bytes are not a readable image.
    pub(crate) fn draw_png(&self, bytes: &[u8], x: f32, y: f32, w: f32, h: f32) -> bool {
        if bytes.is_empty() {
            return false;
        }
        unsafe {
            // Copy the PNG into an HGLOBAL and wrap it in a COM stream.
            let hmem = GlobalAlloc(0x0002 /* GMEM_MOVEABLE */, bytes.len());
            if hmem.is_null() {
                return false;
            }
            let dst = GlobalLock(hmem) as *mut u8;
            if dst.is_null() {
                GlobalFree(hmem);
                return false;
            }
            ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
            GlobalUnlock(hmem);
            let mut stream: *mut c_void = ptr::null_mut();
            if CreateStreamOnHGlobal(hmem, 1 /* fDeleteOnRelease */, &mut stream) != 0
                || stream.is_null()
            {
                GlobalFree(hmem);
                return false;
            }
            let mut bitmap: *mut c_void = ptr::null_mut();
            let ok =
                (self.gp.create_bitmap_from_stream)(stream, &mut bitmap) == 0 && !bitmap.is_null();
            if ok {
                // Small pixel-art cursors blown up 2x or more stay crisp with
                // nearest neighbour; shrinking uses HighQualityBicubic.
                let (iw, ih) = png_size(bytes);
                let upscaled = iw > 0.0 && w >= iw * 2.0 && h >= ih * 2.0;
                (self.gp.set_interpolation)(self.g, if upscaled { 5 } else { 7 });
                (self.gp.draw_image_rect)(
                    self.g,
                    bitmap,
                    x.round() as i32,
                    y.round() as i32,
                    w.round() as i32,
                    h.round() as i32,
                );
                (self.gp.dispose_image)(bitmap);
            }
            let vtable = *(stream as *const *const *const c_void);
            let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*vtable.add(2));
            release(stream);
            ok
        }
    }
}

/// A font loaded from memory for the font menu previews. The bytes stay alive
/// as long as the family is in use; both are freed when the panel closes.
pub(crate) struct PrivateFont {
    collection: *mut c_void,
    pub(crate) family: *mut c_void,
    _bytes: Vec<u8>,
}

// SAFETY: GDI+ family/collection objects are immutable after creation; they
// are only read from the UI thread and kept alive for the whole session.
unsafe impl Send for PrivateFont {}
unsafe impl Sync for PrivateFont {}

impl PrivateFont {
    pub(crate) fn load(bytes: Vec<u8>) -> Option<PrivateFont> {
        let gp = GDIP.get()?;
        if bytes.is_empty() {
            return None;
        }
        unsafe {
            let mut collection: *mut c_void = ptr::null_mut();
            if (gp.new_private_collection)(&mut collection) != 0 || collection.is_null() {
                return None;
            }
            if (gp.add_memory_font)(
                collection,
                bytes.as_ptr() as *const c_void,
                bytes.len() as i32,
            ) != 0
            {
                (gp.delete_private_collection)(&mut collection);
                return None;
            }
            let mut count = 0i32;
            let mut family: *mut c_void = ptr::null_mut();
            let mut found = 0i32;
            let ok = (gp.collection_count)(collection, &mut count) == 0
                && count > 0
                && (gp.collection_families)(collection, 1, &mut family, &mut found) == 0
                && found > 0
                && !family.is_null();
            if !ok {
                (gp.delete_private_collection)(&mut collection);
                return None;
            }
            Some(PrivateFont {
                collection,
                family,
                _bytes: bytes,
            })
        }
    }
}

impl Drop for PrivateFont {
    fn drop(&mut self) {
        if let Some(gp) = GDIP.get() {
            unsafe {
                (gp.delete_private_collection)(&mut self.collection);
            }
        }
    }
}

// ---------- Layout ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hot {
    None,
    Minimize,
    Close,
    Launch,
    Folder,
    Settings,
    Cursors,
    Fonts,
    Fps,
    App,
    Website,
    GitHub,
}

#[derive(Clone, Copy, Default)]
struct Box4 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Box4 {
    fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, Default)]
struct Layout {
    /// Center y of the mark, in physical pixels.
    mark_cy: f32,
    card: Box4,
    min: Box4,
    close: Box4,
    launch: Box4,
    folder: Box4,
    settings: Box4,
    cursors: Box4,
    fonts: Box4,
    fps: Box4,
    app: Box4,
    website: Box4,
    github: Box4,
}

impl Layout {
    fn compute(p: &Painter, w: f32, h: f32) -> Self {
        let s = p.scale;
        let lw = w / s;
        let lh = h / s;
        let pad = PAD;
        let bx = |x: f32, y: f32, w: f32, h: f32| Box4 {
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
        };

        let site_w = p.measure("Website ↗", Weight::Regular, 10.5) / s + 6.0;
        let gh_w = p.measure("GitHub ↗", Weight::Regular, 10.5) / s + 6.0;
        let bottom_y = lh - 23.0;
        let github_x = pad;
        let website_x = github_x + gh_w + 4.0;

        let row_w = lw - pad * 2.0;
        let launch_w = row_w - 36.0;
        // Center the mark, status card and Launch row as one block above the
        // bottom bar, with a clear gap between the mark and the card.
        let mark_side = 34.0;
        let logo_gap = 12.0;
        let card_h = 56.0;
        let row_gap = 6.0;
        let button_h = 32.0;
        let bar_h = 27.0;
        let block_h = mark_side + logo_gap + card_h + row_gap + button_h;
        let top = ((lh - bar_h - block_h) / 2.0).max(8.0).round();
        let mark_cy = top + mark_side / 2.0;
        let card_y = top + mark_side + logo_gap;
        let row_y = card_y + card_h + row_gap;
        let tool_y = lh - 27.0;
        // Five tool buttons on one 26 px pitch, all 24x24, flush with the
        // right padding.
        let app_x = lw - pad - 24.0;
        let fps_x = app_x - 26.0;
        let fonts_x = fps_x - 26.0;
        let cursors_x = fonts_x - 26.0;
        let settings_x = cursors_x - 26.0;

        Self {
            mark_cy: mark_cy * s,
            card: bx(pad, card_y, row_w, card_h),
            min: bx(lw - 60.0, 1.0, 28.0, 28.0),
            close: bx(lw - 30.0, 1.0, 28.0, 28.0),
            launch: bx(pad, row_y, launch_w, button_h),
            folder: bx(pad + launch_w + 4.0, row_y, 32.0, button_h),
            settings: bx(settings_x, tool_y, 24.0, 24.0),
            cursors: bx(cursors_x, tool_y, 24.0, 24.0),
            fonts: bx(fonts_x, tool_y, 24.0, 24.0),
            fps: bx(fps_x, tool_y, 24.0, 24.0),
            app: bx(app_x, tool_y, 24.0, 24.0),
            website: bx(website_x - 4.0, bottom_y - 4.0, site_w + 4.0, 24.0),
            github: bx(github_x - 4.0, bottom_y - 4.0, gh_w + 4.0, 24.0),
        }
    }

    fn hit(&self, x: f32, y: f32) -> Hot {
        if self.min.contains(x, y) {
            return Hot::Minimize;
        }
        if self.close.contains(x, y) {
            return Hot::Close;
        }
        if self.launch.contains(x, y) {
            return Hot::Launch;
        }
        if self.folder.contains(x, y) {
            return Hot::Folder;
        }
        if self.settings.contains(x, y) {
            return Hot::Settings;
        }
        if self.cursors.contains(x, y) {
            return Hot::Cursors;
        }
        if self.fonts.contains(x, y) {
            return Hot::Fonts;
        }
        if self.fps.contains(x, y) {
            return Hot::Fps;
        }
        if self.app.contains(x, y) {
            return Hot::App;
        }
        if self.website.contains(x, y) {
            return Hot::Website;
        }
        if self.github.contains(x, y) {
            return Hot::GitHub;
        }
        Hot::None
    }
}

// ---------- App state ----------

struct App {
    hwnd: Hwnd,
    scale: f32,
    width: i32,
    height: i32,
    layout: Layout,
    hot: Hot,
    pressed: Hot,
    mouse_down: bool,
    busy: Option<&'static str>,
    info: Info,
    toast: Toast,
    tracking: bool,
    cursor_arrow: Hcursor,
    cursor_hand: Hcursor,
    /// Newest Roblox folder seen by the state timer: a change means Roblox was
    /// deleted, installed or updated while the window is open.
    root_seen: Option<String>,
    /// True after an open-window auto-install started, so a failed download
    /// does not restart every second.
    auto_install: bool,
    /// True while the Launch worker owns the game session and ends Miden
    /// after Roblox exits.
    launch_worker: bool,
    /// True after X hid the window while Roblox was still running.
    hidden_for_game: bool,
    /// True once the background cleanup after a hidden-for-game session began.
    cleanup_started: bool,
    /// Kills every assigned Roblox process when Miden exits or is ended.
    job: Option<miden_core::session::KillJob>,
}

fn rebuild_layout(app: &mut App) {
    let gp = GDIP.get().expect("gdiplus");
    let fonts = FONTS.get().expect("fonts");
    let painter = Painter {
        gp,
        g: fonts.measure_g,
        fonts,
        scale: app.scale,
    };
    app.layout = Layout::compute(&painter, app.width as f32, app.height as f32);
}

/// Rounded, dark, borderless DWM chrome. Returns true when DWM applied the
/// rounding (Windows 11); otherwise the caller clips the corners itself.
pub(crate) fn rounded_chrome(hwnd: Hwnd) -> bool {
    let mut rounded = false;
    if let Some(dwm) = win::DynLib::load("dwmapi.dll") {
        if let Some(set_attr) = unsafe {
            dwm.sym::<unsafe extern "system" fn(Hwnd, u32, *const c_void, u32) -> i32>(
                "DwmSetWindowAttribute",
            )
        } {
            let corner: u32 = 2; // DWMWCP_ROUND
            let hr = unsafe { set_attr(hwnd, 33, &corner as *const u32 as *const c_void, 4) };
            let none: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
            let dark: i32 = 1;
            unsafe {
                set_attr(hwnd, 34, &none as *const u32 as *const c_void, 4);
                set_attr(hwnd, 20, &dark as *const i32 as *const c_void, 4);
            }
            rounded = hr == 0;
        }
    }
    rounded
}

fn setup_window_chrome(app: &mut App) {
    let w = app.width;
    let h = app.height;
    if !rounded_chrome(app.hwnd) {
        let r = (34.0 * app.scale) as i32;
        let rgn = unsafe { CreateRoundRectRgn(0, 0, w + 1, h + 1, r, r) };
        unsafe {
            SetWindowRgn(app.hwnd, rgn, 1);
        }
    }
}

// ---------- Actions ----------

/// Set the status line. A temporary toast with text (re)starts the 6-second
/// timer that clears it; every other toast stays until the next action.
fn set_toast(app: &mut App, toast: Toast) {
    let timed = toast.temporary && !toast.text.is_empty();
    app.toast = toast;
    unsafe {
        if timed {
            SetTimer(app.hwnd, TOAST_TIMER, TOAST_MS, ptr::null_mut());
        } else {
            KillTimer(app.hwnd, TOAST_TIMER);
        }
    }
}

fn show_toast(app: &mut App, toast: Toast) {
    set_toast(app, toast);
    invalidate(app.hwnd);
}

fn result_toast(result: Result<&'static str, String>) -> Toast {
    match result {
        Ok(msg) => Toast::temp(msg, Tone::Good),
        Err(msg) => Toast::temp(&msg, Tone::Bad),
    }
}

fn finish_cursor(app: &mut App, result: Result<&'static str, String>) {
    app.info = Info::gather();
    app.hot = Hot::None;
    show_toast(app, result_toast(result));
}

/// Shift+click on the cursors icon: go back to the default cursor (anonymous
/// 45) and push it into Roblox, rolling the saved state back when Roblox does
/// not take it.
fn restore_cursors(app: &mut App) {
    let result = (|| -> Result<&'static str, String> {
        let snap = payload::cursor_snapshot();
        let def = payload::default_cursor_source();
        let changed = payload::cursor_source() != def || snap.active.is_some();
        payload::select_cursor_default().map_err(|e| format!("Cursors not changed: {e}"))?;
        match ops::apply_payload(ops::exe_backup_dir().as_deref()) {
            Ok(_) if changed => Ok("anonymous 45 restored and locked in."),
            Ok(_) => Ok("anonymous 45 is already active."),
            Err(e) => {
                let _ = payload::restore_cursor_snapshot(&snap);
                Err(format!("Cursors not changed: {e}"))
            }
        }
    })();
    finish_cursor(app, result);
}

fn start_action(app: &mut App, action: Action) {
    if app.busy.is_some() {
        return;
    }
    app.launch_worker = matches!(action, Action::Launch);
    // Open tool panels would hide a running action; close them first.
    panels::close_all();
    app.busy = Some(match action {
        Action::Launch => "Launching…",
        Action::Optimize => "Optimizing…",
        Action::Install => "Installing Roblox…",
    });
    show_toast(app, Toast::none());

    let hwnd = app.hwnd as usize;
    std::thread::spawn(move || {
        let backup = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| ops::backup_dir(&d)));
        let post = move |outcome: Outcome| {
            let boxed = Box::into_raw(Box::new(outcome)) as isize;
            unsafe {
                PostMessageW(hwnd as Hwnd, WM_APP_DONE, 0, boxed);
            }
        };
        match action {
            Action::Launch => match ops::launch_latest(backup.as_deref()) {
                Ok((_install, _report, status, _launched)) => {
                    // Roblox is up: hide the window and stay resident in the
                    // background until the game exits. The last outcome ends
                    // the process after cleanup.
                    post(Outcome {
                        info: Info::from_status(&status),
                        toast: Toast::none(),
                        exit: false,
                        hide: true,
                    });
                    let _session = miden_core::session::watch(
                        backup.as_deref(),
                        true,
                        miden_core::payload::app_overlay()
                            && !miden_core::payload::app_overlays_off(),
                    );
                    post(Outcome {
                        info: Info::gather(),
                        toast: Toast::none(),
                        exit: true,
                        hide: false,
                    });
                }
                Err(error) => post(Outcome {
                    info: Info::gather(),
                    toast: Toast::new(&error, Tone::Bad),
                    exit: false,
                    hide: false,
                }),
            },
            Action::Optimize => {
                let outcome = match ops::optimize_latest(backup.as_deref()) {
                    Ok((_install, report, status)) => Outcome {
                        info: Info::from_status(&status),
                        toast: Toast::new(&ops::outcome_line(&report, &status), Tone::Neutral),
                        exit: false,
                        hide: false,
                    },
                    Err(error) => Outcome {
                        info: Info::gather(),
                        toast: Toast::new(&error, Tone::Bad),
                        exit: false,
                        hide: false,
                    },
                };
                post(outcome);
            }
            Action::Install => {
                let outcome = match ops::ensure_roblox_latest(backup.as_deref()) {
                    Ok((_install, report, status, installed)) => {
                        let info = Info::from_status(&status);
                        let toast = if installed {
                            format!("Roblox installed · {} folders locked", status.locked)
                        } else {
                            ops::outcome_line(&report, &status)
                        };
                        Outcome {
                            info,
                            toast: Toast::new(&toast, Tone::Neutral),
                            exit: false,
                            hide: false,
                        }
                    }
                    Err(error) => Outcome {
                        info: Info::gather(),
                        toast: Toast::new(&error, Tone::Bad),
                        exit: false,
                        hide: false,
                    },
                };
                post(outcome);
            }
        }
    });
}

fn on_click(app: &mut App, hot: Hot) {
    match hot {
        Hot::Minimize => unsafe {
            ShowWindow(app.hwnd, SW_MINIMIZE);
        },
        Hot::Close => unsafe {
            PostMessageW(app.hwnd, WM_CLOSE, 0, 0);
        },
        Hot::Launch => {
            if app.busy.is_some() {
                return;
            }
            // Roblox may have been installed or updated after the window opened.
            app.info = Info::gather();
            if app.info.running {
                // The button shows Quit while Roblox runs: end the game now.
                let ended = ops::quit_roblox();
                app.info = Info::gather();
                app.hot = Hot::None;
                app.pressed = Hot::None;
                app.mouse_down = false;
                if ended > 0 {
                    show_toast(app, Toast::new("Roblox quit.", Tone::Good));
                    if app.info.found && !app.info.optimized {
                        // Roblox just closed: clean and lock the build at once.
                        start_action(app, Action::Optimize);
                    }
                } else {
                    show_toast(app, Toast::new("Roblox is not running.", Tone::Neutral));
                }
                return;
            }
            // The worker skips the optimize pass on a verified install, installs
            // Roblox when it is missing (auto-reinstall), then starts the game.
            start_action(app, Action::Launch);
        }
        Hot::Folder => match ops::latest_root() {
            Some(root) => {
                if !win::shell_execute("open", &root.to_string_lossy(), None, None, 1) {
                    show_toast(
                        app,
                        Toast::new("Could not open the Roblox folder.", Tone::Bad),
                    );
                }
            }
            None => {
                app.info = Info::gather();
                show_toast(app, Toast::new("Roblox is not installed yet.", Tone::Bad));
            }
        },
        Hot::Settings | Hot::Fonts | Hot::Fps | Hot::App => {
            if app.busy.is_some() {
                return;
            }
            // Panels are modeless: the main window stays usable and several
            // panels can be open at once. Clicking the same tool focuses it.
            match hot {
                Hot::Settings => {
                    panels::open_settings(app.hwnd, app.scale);
                }
                Hot::Fonts => {
                    panels::open_fonts(app.hwnd, app.scale);
                }
                Hot::Fps => {
                    panels::open_fps(app.hwnd, app.scale);
                }
                _ => {
                    panels::open_app(app.hwnd, app.scale);
                }
            }
            app.info = Info::gather();
            app.hot = Hot::None;
            invalidate(app.hwnd);
        }
        Hot::Cursors => {
            if app.busy.is_some() {
                return;
            }
            // Shift+click restores the bundled cursors without opening the panel.
            if (unsafe { GetAsyncKeyState(0x10) } as u16 & 0x8000) != 0 {
                restore_cursors(app);
            } else {
                panels::open_cursors(app.hwnd, app.scale);
                app.info = Info::gather();
                app.hot = Hot::None;
                invalidate(app.hwnd);
            }
        }
        Hot::Website => {
            win::shell_execute("open", install::WEBSITE, None, None, 1);
        }
        Hot::GitHub => {
            win::shell_execute("open", "https://github.com/fuvji/Miden", None, None, 1);
        }
        Hot::None => {}
    }
}

// ---------- Painting ----------

/// Miden mark: a feather-light aura crescent holding a crystal spark, on a
/// 64-unit grid. Same path as tools/make-icon.ps1 and docs/logo.svg. Pure
/// vector, so it stays crisp at every DPI and adds no image payload.
const MARK_PATH: &str = "M 39.5 4.5 C 23.5 7.5 7.5 21.5 7.5 37.5 C 7.5 50.5 18.5 59.5 32.5 59.5 C 46.5 59.5 56.5 50.5 56.5 37.5 C 56.5 33.5 55.5 29.5 53.5 26.5 C 53.5 37.5 45.5 46.5 33.5 46.5 C 21.5 46.5 13.5 38.5 13.5 29.5 C 13.5 20.5 25.5 10.5 39.5 4.5 Z M 33.5 19.5 C 34.9 26.3 36.6 28 43 29.5 C 36.6 31 34.9 32.7 33.5 39.5 C 32.1 32.7 30.4 31 24 29.5 C 30.4 28 32.1 26.3 33.5 19.5 Z";

fn draw_mark(p: &Painter, cx: f32, cy: f32, size: f32, color: u32) {
    p.fill_svg(MARK_PATH, cx, cy, size / 64.0, color);
}

fn draw_window_buttons(p: &Painter, app: &App) {
    let s = p.scale;
    for (b, hot, kind) in [
        (app.layout.min, Hot::Minimize, 0u8),
        (app.layout.close, Hot::Close, 1u8),
    ] {
        let cx = b.x + b.w / 2.0;
        let cy = b.y + b.h / 2.0;
        let active = app.hot == hot;
        if active {
            p.circle(cx, cy, 12.5 * s, 0xFF161616);
        }
        let color = if active { 0xFFF2F2F2 } else { 0xFF8A8A8A };
        let width = 1.3 * s + 0.12;
        if kind == 0 {
            p.line(cx - 4.5 * s, cy, cx + 4.5 * s, cy, color, width);
        } else {
            let d = 3.9 * s;
            p.line(cx - d, cy - d, cx + d, cy + d, color, width);
            p.line(cx - d, cy + d, cx + d, cy - d, color, width);
        }
    }
}

/// Wrap text into at most two lines at a word boundary; the first line stays
/// within `max_chars`, the rest goes on line two.
pub(crate) fn wrap_two(text: &str, max_chars: usize) -> Vec<String> {
    if text.chars().count() <= max_chars {
        return vec![text.to_string()];
    }
    let mut first = String::new();
    let mut rest = String::new();
    let mut overflow = false;
    for (i, word) in text.split(' ').enumerate() {
        if i == 0 {
            first.push_str(word);
        } else if !overflow && first.chars().count() + 1 + word.chars().count() <= max_chars {
            first.push(' ');
            first.push_str(word);
        } else {
            overflow = true;
            if !rest.is_empty() {
                rest.push(' ');
            }
            rest.push_str(word);
        }
    }
    vec![first, rest]
}

fn icon_folder(p: &Painter, cx: f32, cy: f32, color: u32) {
    let s = p.scale;
    let at = |x: f32, y: f32| (cx + x * s, cy + y * s);
    let pts = [
        at(-6.6, -4.6),
        at(-1.8, -4.6),
        at(-0.7, -3.0),
        at(6.6, -3.0),
        at(6.6, 5.0),
        at(-6.6, 5.0),
    ];
    p.fill_poly(&pts, color);
}

/// Cursors tool icon: a mouse pointer inside a smooth aura ring, like an osu!
/// cursor skin. Bounds match the other tool icons (about 14 px).
fn icon_aura_cursor(p: &Painter, cx: f32, cy: f32, color: u32) {
    let s = p.scale;
    let r = 6.7 * s;
    unsafe {
        let mut path: *mut c_void = ptr::null_mut();
        (p.gp.create_path)(0, &mut path);
        (p.gp.add_arc)(path, cx - r, cy - r, r * 2.0, r * 2.0, 0.0, 360.0);
        (p.gp.close_figure)(path);
        let mut pen: *mut c_void = ptr::null_mut();
        (p.gp.create_pen)(color, 1.3 * s + 0.1, 2, &mut pen);
        (p.gp.draw_path)(p.g, pen, path);
        (p.gp.delete_pen)(pen);
        (p.gp.delete_path)(path);
    }
    // Classic pointer arrow, centered in the ring.
    let k = 0.6 * s;
    let ox = cx - 2.1 * s;
    let oy = cy - 4.0 * s;
    let shape: [(f32, f32); 7] = [
        (0.0, 0.0),
        (0.0, 11.6),
        (2.9, 9.0),
        (5.0, 13.0),
        (7.2, 12.0),
        (5.1, 8.05),
        (8.8, 8.05),
    ];
    let mut pts = [(0.0f32, 0.0f32); 7];
    for (pt, (x, y)) in pts.iter_mut().zip(shape) {
        *pt = (ox + x * k, oy + y * k);
    }
    p.fill_poly(&pts, color);
}

/// Fonts tool icon: "Aa" in the light UI face, centered in the button.
fn icon_font(p: &Painter, cx: f32, cy: f32, color: u32) {
    let s = p.scale;
    p.text(
        "Aa",
        Weight::SemiLight,
        11.8,
        color,
        cx - 13.0 * s,
        cy - 13.0 * s,
        26.0 * s,
        26.0 * s,
        Align::Center,
    );
}

/// FPS tool icon: a speedometer gauge with an arc dial, a needle and a hub.
fn icon_gauge(p: &Painter, cx: f32, cy: f32, color: u32) {
    let s = p.scale;
    let r = 6.3 * s;
    let gy = cy + 2.0 * s;
    unsafe {
        let mut path: *mut c_void = ptr::null_mut();
        (p.gp.create_path)(0, &mut path);
        (p.gp.add_arc)(path, cx - r, gy - r, r * 2.0, r * 2.0, 180.0, 180.0);
        let mut pen: *mut c_void = ptr::null_mut();
        (p.gp.create_pen)(color, 1.4 * s + 0.1, 2, &mut pen);
        (p.gp.draw_path)(p.g, pen, path);
        (p.gp.delete_pen)(pen);
        (p.gp.delete_path)(path);
    }
    // Needle pointing up-right, hub, and a small left shoulder tick.
    p.line(cx, gy, cx + 3.1 * s, gy - 3.2 * s, color, 1.4 * s + 0.1);
    p.circle(cx, gy, 1.7 * s, color);
    p.line(
        cx - 4.5 * s,
        gy - 3.1 * s,
        cx - 5.1 * s,
        gy - 4.2 * s,
        color,
        1.2 * s + 0.1,
    );
}

/// Miden tool icon: the crystal spark from the mark, on its own.
fn icon_spark(p: &Painter, cx: f32, cy: f32, color: u32) {
    let s = p.scale;
    let r = 6.6 * s;
    let k = r * 0.16;
    let segs = [
        ((0.0, -r), (k, -k), (k, -k), (r, 0.0)),
        ((r, 0.0), (k, k), (k, k), (0.0, r)),
        ((0.0, r), (-k, k), (-k, k), (-r, 0.0)),
        ((-r, 0.0), (-k, -k), (-k, -k), (0.0, -r)),
    ];
    unsafe {
        let mut path: *mut c_void = ptr::null_mut();
        (p.gp.create_path)(0, &mut path);
        for (a, c1, c2, e) in segs {
            (p.gp.add_bezier)(
                path,
                cx + a.0,
                cy + a.1,
                cx + c1.0,
                cy + c1.1,
                cx + c2.0,
                cy + c2.1,
                cx + e.0,
                cy + e.1,
            );
        }
        (p.gp.close_figure)(path);
        let mut brush: *mut c_void = ptr::null_mut();
        (p.gp.create_solid_fill)(color, &mut brush);
        (p.gp.fill_path)(p.g, brush, path);
        (p.gp.delete_brush)(brush);
        (p.gp.delete_path)(path);
    }
}

fn icon_sliders(p: &Painter, cx: f32, cy: f32, color: u32, back: u32) {
    let s = p.scale;
    for (y, knob) in [(-4.5f32, 2.3f32), (0.0, -2.7), (4.5, 1.0)] {
        p.line(
            cx - 6.2 * s,
            cy + y * s,
            cx + 6.2 * s,
            cy + y * s,
            color,
            1.35 * s + 0.1,
        );
        p.circle(cx + knob * s, cy + y * s, 2.3 * s, back);
        p.circle(cx + knob * s, cy + y * s, 1.7 * s, color);
    }
}

fn draw_contents(p: &Painter, app: &App) {
    let s = p.scale;
    let lh = app.height as f32 / s;
    let busy = app.busy.is_some();
    let info = &app.info;

    draw_window_buttons(p, app);

    // The mark, centered above the card. No title and no tagline.
    draw_mark(
        p,
        app.width as f32 / 2.0,
        app.layout.mark_cy,
        34.0 * s,
        C_TEXT,
    );

    // Status card.
    let c = app.layout.card;
    p.fill_round(c.x, c.y, c.w, c.h, 12.0 * s, C_CARD);
    p.stroke_round(c.x, c.y, c.w, c.h, 12.0 * s, C_CARD_LINE, 1.0);
    let dot_color = if !info.found {
        0xFF5A5A5A
    } else if info.optimized {
        0xFFF2F2F2
    } else {
        0xFF9A9A9A
    };
    p.circle(c.x + 11.0 * s, c.y + 14.0 * s, 2.4 * s, dot_color);
    // Title box is centred on y + 14, the same line as the dot and the badge.
    p.text(
        info.title(),
        Weight::SemiLight,
        12.0,
        if info.found { C_TEXT } else { C_TEXT_SOFT },
        c.x + 20.0 * s,
        c.y + 4.5 * s,
        c.w - 104.0 * s,
        19.0 * s,
        Align::Left,
    );

    // Badge.
    let badge = info.badge();
    let badge_w = p.measure(badge, Weight::Light, 7.5) + 12.0 * s;
    let badge_h = 16.0 * s;
    let badge_x = c.x + c.w - 8.0 * s - badge_w;
    let badge_y = c.y + 6.0 * s;
    p.fill_round(badge_x, badge_y, badge_w, badge_h, 8.0 * s, C_BADGE_BG);
    p.stroke_round(
        badge_x,
        badge_y,
        badge_w,
        badge_h,
        8.0 * s,
        C_BADGE_LINE,
        1.0,
    );
    p.text(
        badge,
        Weight::Light,
        7.5,
        C_BADGE_TEXT,
        badge_x,
        badge_y,
        badge_w,
        badge_h,
        Align::Center,
    );

    // Stats.
    let col_x = [c.x + 12.0 * s, c.x + 88.0 * s, c.x + 178.0 * s];
    let col_w = [74.0 * s, 88.0 * s, 90.0 * s];
    let labels = ["BLOAT LEFT", "FOLDERS LOCKED", "PRIORITY"];
    let v1 = if !info.found {
        "—".to_string()
    } else if info.bloat_items == 0 {
        "0 B".to_string()
    } else {
        human_bytes(info.bloat_bytes)
    };
    let v2 = if !info.found {
        "—".to_string()
    } else {
        format!("{} / {}", info.locked, info.lock_total)
    };
    let values = [v1, v2, "Above normal".to_string()];
    for i in 0..3 {
        p.text(
            labels[i],
            Weight::Light,
            7.5,
            C_FAINT,
            col_x[i],
            c.y + 25.5 * s,
            col_w[i],
            10.0 * s,
            Align::Left,
        );
        p.text(
            &values[i],
            Weight::SemiLight,
            10.5,
            C_VALUE,
            col_x[i],
            c.y + 35.5 * s,
            col_w[i],
            15.0 * s,
            Align::Left,
        );
    }

    // Launch button. While Roblox runs it becomes a dark red Quit button that
    // ends the game at once; Launching and Optimizing keep the quiet gray.
    let b = app.layout.launch;
    let running = info.found && info.running;
    let idle_label = if !info.found {
        "Install Roblox"
    } else if running {
        "Quit"
    } else {
        "Launch"
    };
    let (fill, line, label_color, label): (u32, u32, u32, &str) = if busy {
        (
            0xFF161616,
            0xFF262626,
            0xFF9A9A9A,
            app.busy.unwrap_or("Working…"),
        )
    } else if running && app.mouse_down && app.pressed == Hot::Launch {
        (0xFF200A0E, 0xFF651722, 0xFFFFE4E6, idle_label)
    } else if running && app.hot == Hot::Launch {
        (0xFF3A1118, 0xFFA32A3A, 0xFFFFE4E6, idle_label)
    } else if running {
        (0xFF2A0D13, 0xFF7E1D2B, 0xFFF4D6DA, idle_label)
    } else if app.mouse_down && app.pressed == Hot::Launch {
        (C_BTN_DOWN, 0, 0xFF0A0A0A, idle_label)
    } else if app.hot == Hot::Launch {
        (C_BTN_HOVER, 0, 0xFF0A0A0A, idle_label)
    } else {
        (C_BTN, 0, 0xFF0A0A0A, idle_label)
    };
    p.fill_round(b.x, b.y, b.w, b.h, b.h / 2.0, fill);
    if line != 0 {
        p.stroke_round(b.x, b.y, b.w, b.h, b.h / 2.0, line, 1.0);
    }
    p.text(
        label,
        Weight::SemiLight,
        13.0,
        label_color,
        b.x,
        b.y,
        b.w,
        b.h,
        Align::Center,
    );

    // Roblox folder: compact icon button that opens the newest install folder.
    let f = app.layout.folder;
    let f_hot = app.hot == Hot::Folder;
    let f_down = app.mouse_down && app.pressed == Hot::Folder;
    let (f_fill, f_line, f_ic): (u32, u32, u32) = if !info.found {
        (0, 0xFF1A1A1A, 0xFF4A4A4A)
    } else if f_down {
        (0xFF171717, 0xFF3C3C3C, 0xFFF2F2F2)
    } else if f_hot {
        (0xFF101010, 0xFF383838, 0xFFF2F2F2)
    } else {
        (0, 0xFF262626, 0xFFC6C6C6)
    };
    if f_fill != 0 {
        p.fill_round(f.x, f.y, f.w, f.h, f.h / 2.0, f_fill);
    }
    p.stroke_round(f.x, f.y, f.w, f.h, f.h / 2.0, f_line, 1.0);
    icon_folder(p, f.x + f.w / 2.0, f.y + f.h / 2.0, f_ic);

    // Toast: gray info, green success, red failure. One line between the
    // Launch row and the bottom bar; long text shrinks, then trims with "…".
    if !app.toast.text.is_empty() {
        let color = match app.toast.tone {
            Tone::Good => C_GOOD,
            Tone::Bad => C_BAD,
            Tone::Neutral => C_INFO,
        };
        let ty = app.layout.launch.y + app.layout.launch.h + 3.0 * s;
        let max_w = app.width as f32 - 24.0 * s;
        let mut size = 10.0f32;
        while size > 8.0 && p.measure(&app.toast.text, Weight::Regular, size) > max_w {
            size -= 0.5;
        }
        let mut text = app.toast.text.clone();
        if p.measure(&text, Weight::Regular, size) > max_w {
            let chars: Vec<char> = text.chars().collect();
            for n in (1..chars.len()).rev() {
                let mut short: String = chars[..n].iter().collect();
                short.push('…');
                if p.measure(&short, Weight::Regular, size) <= max_w {
                    text = short;
                    break;
                }
            }
        }
        p.text(
            &text,
            Weight::Regular,
            size,
            color,
            12.0 * s,
            ty,
            app.width as f32 - 24.0 * s,
            12.5 * s,
            Align::Center,
        );
    }

    // Bottom bar: links on the left; ClientSettings, Cursors, FPS cap and
    // Miden profile tools on the right.
    let bottom_y = (lh - 23.0) * s;
    let bottom_text = |hot: bool| if hot { 0xFFEDEDED } else { 0xFF737373 };
    let gbox = app.layout.github;
    let wbox = app.layout.website;
    p.text(
        "GitHub ↗",
        Weight::Regular,
        10.5,
        bottom_text(app.hot == Hot::GitHub),
        gbox.x + 4.0 * s,
        bottom_y,
        gbox.w,
        16.0 * s,
        Align::Left,
    );
    p.text(
        "Website ↗",
        Weight::Regular,
        10.5,
        bottom_text(app.hot == Hot::Website),
        wbox.x + 4.0 * s,
        bottom_y,
        wbox.w,
        16.0 * s,
        Align::Left,
    );

    let custom_settings = payload::settings_custom();
    let custom_cursors = payload::has_custom_cursor();
    let custom_fps = payload::app_fps() != payload::FPS_DEFAULT;
    let custom_font = payload::app_font() != payload::FONT_DEFAULT;
    let draw_tool = |hot: Hot, tb: Box4, custom: bool, kind: u8| {
        let is_hot = app.hot == hot;
        let is_down = app.mouse_down && app.pressed == hot;
        let cx = tb.x + tb.w / 2.0;
        let cy = tb.y + tb.h / 2.0;
        let bg = if is_down {
            0xFF171717
        } else if is_hot {
            0xFF101010
        } else {
            0
        };
        if bg != 0 {
            p.fill_round(tb.x, tb.y, tb.w, tb.h, 8.0 * s, bg);
        }
        let color = if is_hot { 0xFFF2F2F2 } else { 0xFFB8B8B8 };
        let back = if bg != 0 { bg } else { 0xFF000000 };
        match kind {
            0 => icon_sliders(p, cx, cy, color, back),
            1 => icon_aura_cursor(p, cx, cy, color),
            2 => icon_font(p, cx, cy, color),
            3 => icon_gauge(p, cx, cy, color),
            _ => icon_spark(p, cx, cy, color),
        }
        // A small dot marks saved custom data on that tool.
        if custom {
            p.circle(tb.x + tb.w - 5.0 * s, tb.y + 5.0 * s, 1.8 * s, 0xFFF2F2F2);
        }
    };
    draw_tool(Hot::Settings, app.layout.settings, custom_settings, 0);
    draw_tool(Hot::Cursors, app.layout.cursors, custom_cursors, 1);
    draw_tool(Hot::Fonts, app.layout.fonts, custom_font, 2);
    draw_tool(Hot::Fps, app.layout.fps, custom_fps, 3);
    draw_tool(
        Hot::App,
        app.layout.app,
        custom_settings || custom_cursors || custom_fps || custom_font,
        4,
    );
}

/// Draw one frame into a 32-bit buffer, then blit it to `hwnd` in one call.
pub(crate) fn render(hwnd: Hwnd, w: i32, h: i32, scale: f32, draw: &dyn Fn(&Painter)) {
    let gp = match GDIP.get() {
        Some(gp) => gp,
        None => return,
    };
    let fonts = match FONTS.get() {
        Some(f) => f,
        None => return,
    };
    let w = w.max(1);
    let h = h.max(1);

    let mut bitmap: *mut c_void = ptr::null_mut();
    let status = unsafe {
        (gp.create_bitmap)(
            w,
            h,
            0,
            PIXEL_FORMAT_32BPP_PARGB,
            ptr::null_mut(),
            &mut bitmap,
        )
    };
    if status != 0 || bitmap.is_null() {
        return;
    }
    let mut g: *mut c_void = ptr::null_mut();
    unsafe {
        (gp.get_graphics)(bitmap, &mut g);
        (gp.set_smoothing)(g, 4); // SmoothingModeAntiAlias
        (gp.set_pixel_offset)(g, 2); // PixelOffsetModeHighQuality
        (gp.set_text_hint)(g, 5); // TextRenderingHintClearTypeGridFit: sharpest hinted text
        (gp.graphics_clear)(g, 0xFF00_0000);
    }
    {
        let painter = Painter {
            gp,
            g,
            fonts,
            scale,
        };
        draw(&painter);
    }

    let window_dc = unsafe { GetDC(hwnd) };
    if !window_dc.is_null() {
        let mut screen: *mut c_void = ptr::null_mut();
        unsafe {
            (gp.create_from_hdc)(window_dc, &mut screen);
            (gp.set_pixel_offset)(screen, 2);
            // 1:1 blit of the offscreen bitmap: nearest neighbour, no resampling.
            (gp.set_interpolation)(screen, 5);
            (gp.draw_image_rect)(screen, bitmap, 0, 0, w, h);
            (gp.delete_graphics)(screen);
            ReleaseDC(hwnd, window_dc);
        }
    }
    unsafe {
        (gp.delete_graphics)(g);
        (gp.dispose_image)(bitmap);
    }
}

fn paint(app: &App, _hdc: *mut c_void) {
    render(app.hwnd, app.width, app.height, app.scale, &|p| {
        draw_contents(p, app)
    });
}

/// Hit test: the Launch button stays clickable while Roblox runs (it is Quit).
fn live_hot(app: &App, x: f32, y: f32) -> Hot {
    app.layout.hit(x, y)
}

// ---------- Window procedure ----------

unsafe extern "system" fn wndproc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CreateStructW;
        let app = (*cs).create_params as *mut App;
        if !app.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, app as isize);
            (*app).hwnd = hwnd;
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let app_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if app_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *app_ptr;

    match msg {
        WM_MOUSEMOVE => {
            let (x, y) = lparam_point(lparam);
            let hot = live_hot(app, x, y);
            if hot != app.hot {
                app.hot = hot;
                invalidate(hwnd);
            }
            if !app.tracking {
                let mut track = TrackMouse {
                    cb_size: std::mem::size_of::<TrackMouse>() as u32,
                    flags: TME_LEAVE,
                    hwnd_track: hwnd,
                    hover_time: 0,
                };
                TrackMouseEvent(&mut track);
                app.tracking = true;
            }
            0
        }
        WM_MOUSELEAVE => {
            app.tracking = false;
            if app.hot != Hot::None {
                app.hot = Hot::None;
                invalidate(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_point(lparam);
            let hot = live_hot(app, x, y);
            if hot != Hot::None {
                app.pressed = hot;
                app.mouse_down = true;
                SetCapture(hwnd);
                invalidate(hwnd);
            }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_point(lparam);
            let hot = live_hot(app, x, y);
            let pressed = app.pressed;
            app.pressed = Hot::None;
            if app.mouse_down {
                app.mouse_down = false;
                ReleaseCapture();
                invalidate(hwnd);
            }
            if pressed != Hot::None && pressed == hot {
                on_click(app, pressed);
            }
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as usize == HTCLIENT {
                let cursor = if app.hot != Hot::None {
                    app.cursor_hand
                } else {
                    app.cursor_arrow
                };
                SetCursor(cursor);
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCHITTEST => {
            let mut pt = Point {
                x: (lparam & 0xFFFF) as i16 as i32,
                y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
            };
            ScreenToClient(hwnd, &mut pt);
            let px = pt.x as f32;
            let py = pt.y as f32;
            if py < TITLE_H * app.scale && px < app.width as f32 - 60.0 * app.scale {
                return HTCAPTION;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_KEYDOWN => match wparam as u32 {
            0x0D => {
                on_click(app, Hot::Launch);
                0
            }
            0x1B => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        },
        WM_PAINT => {
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint(app, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            let w = (lparam & 0xFFFF) as i32;
            let h = ((lparam >> 16) & 0xFFFF) as i32;
            if w > 0 && h > 0 {
                app.width = w;
                app.height = h;
                rebuild_layout(app);
            }
            invalidate(hwnd);
            0
        }
        WM_DPICHANGED => {
            let dpi = (wparam & 0xFFFF) as u32;
            app.scale = dpi as f32 / 96.0;
            let suggested = lparam as *const Rect;
            if !suggested.is_null() {
                let r = *suggested;
                SetWindowPos(
                    hwnd,
                    ptr::null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            rebuild_layout(app);
            setup_window_chrome(app);
            invalidate(hwnd);
            0
        }
        WM_APP_REOPEN => {
            // A second Miden launch brings the resident window back with
            // fresh state and a fresh job.
            app.hidden_for_game = false;
            app.launch_worker = false;
            app.cleanup_started = false;
            app.info = Info::gather();
            app.root_seen = ops::latest_root().map(|p| p.to_string_lossy().to_string());
            if let Some(job) = app.job.as_mut() {
                for pid in win::processes_named("RobloxPlayerBeta.exe") {
                    job.assign(pid);
                }
            }
            app.hot = Hot::None;
            app.pressed = Hot::None;
            app.mouse_down = false;
            // A panel left open on top of the hidden window would hide the
            // window this launch is meant to bring back.
            panels::close_all();
            unsafe {
                SetTimer(hwnd, STATE_TIMER, STATE_MS, ptr::null_mut());
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
            invalidate(hwnd);
            0
        }
        WM_APP_PANELS_CHANGED => {
            invalidate(hwnd);
            0
        }
        WM_APP_DONE => {
            let outcome = *Box::from_raw(lparam as *mut Outcome);
            app.busy = None;
            app.info = outcome.info;
            set_toast(app, outcome.toast);
            app.pressed = Hot::None;
            app.mouse_down = false;
            if outcome.exit && !(app.hidden_for_game || app.launch_worker) {
                // A stale background cleanup finished after the window was
                // reopened: keep the window open and ignore the exit.
                invalidate(hwnd);
                return 0;
            }
            if outcome.hide {
                // Roblox is running: hide the window. It stays resident and
                // does no idle work until the game exits.
                unsafe {
                    KillTimer(hwnd, STATE_TIMER);
                    ShowWindow(hwnd, SW_HIDE);
                }
                return 0;
            }
            if !outcome.exit {
                app.launch_worker = false;
            }
            invalidate(hwnd);
            if outcome.exit {
                // Roblox exited and cleanup finished: end Miden.
                DestroyWindow(hwnd);
                std::process::exit(0);
            }
            0
        }
        WM_TIMER => {
            if wparam == TOAST_TIMER {
                KillTimer(hwnd, TOAST_TIMER);
                if !app.toast.text.is_empty() {
                    app.toast = Toast::none();
                    invalidate(hwnd);
                }
            } else if wparam == STATE_TIMER {
                let mut repaint = false;
                let running = ops::roblox_running();
                if let Some(job) = app.job.as_mut() {
                    for pid in win::processes_named("RobloxPlayerBeta.exe") {
                        job.assign(pid);
                    }
                }
                if app.hidden_for_game {
                    // X was pressed while Roblox ran: stay resident, then
                    // clean up and exit once Roblox stops.
                    if !running && app.busy.is_none() && !app.cleanup_started {
                        app.cleanup_started = true;
                        let hwnd_usize = hwnd as usize;
                        std::thread::spawn(move || {
                            let backup = std::env::current_exe()
                                .ok()
                                .and_then(|p| p.parent().map(|d| ops::backup_dir(&d)));
                            let _ = ops::after_play(backup.as_deref(), true);
                            let boxed = Box::into_raw(Box::new(Outcome {
                                info: Info::gather(),
                                toast: Toast::none(),
                                exit: true,
                                hide: false,
                            })) as isize;
                            unsafe {
                                PostMessageW(hwnd_usize as Hwnd, WM_APP_DONE, 0, boxed);
                            }
                        });
                    }
                    return 0;
                }
                if running != app.info.running {
                    app.info.running = running;
                    repaint = true;
                    if !running && app.info.found && !app.info.optimized && app.busy.is_none() {
                        // Roblox just closed: clean and lock the build at once.
                        start_action(app, Action::Optimize);
                        return 0;
                    }
                }
                // Roblox was removed, installed or updated while the window
                // stayed open: re-read its state and act at once.
                let root = ops::latest_root().map(|p| p.to_string_lossy().to_string());
                if root != app.root_seen {
                    app.root_seen = root;
                    let fresh = Info::gather();
                    if fresh.found {
                        app.auto_install = false;
                    }
                    if fresh.found != app.info.found
                        || fresh.optimized != app.info.optimized
                        || fresh.bloat_items != app.info.bloat_items
                        || fresh.running != app.info.running
                    {
                        app.info = fresh;
                        repaint = true;
                    }
                    if app.busy.is_none() {
                        if !app.info.found && !app.auto_install {
                            // Roblox was deleted: install it again right now.
                            app.auto_install = true;
                            start_action(app, Action::Install);
                            return 0;
                        }
                        if app.info.found && !app.info.optimized && !app.info.running {
                            // Roblox installed a new, bloated build: clean and
                            // lock it at once.
                            start_action(app, Action::Optimize);
                            return 0;
                        }
                    }
                }
                if repaint {
                    invalidate(hwnd);
                }
            }
            0
        }
        WM_CLOSE => {
            // While Roblox runs, the X hides Miden instead of ending the
            // game, even while a background task is busy: the process stays
            // resident, keeps the job and cleans up after Roblox exits. X
            // ends Miden only when Roblox is not running.
            if ops::roblox_running() {
                panels::close_all();
                app.hidden_for_game = true;
                app.cleanup_started = false;
                app.hot = Hot::None;
                app.pressed = Hot::None;
                app.mouse_down = false;
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                return 0;
            }
            // Roblox is not running: closing Miden closes for good.
            if let Some(job) = app.job.take() {
                drop(job);
            }
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            if let Some(job) = app.job.take() {
                drop(job);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------- Entry ----------

/// Search context for `find_window`: the current process, this program's
/// path, and the window found so far.
struct FindCtx {
    me: u32,
    path: *const u16,
    hwnd: Hwnd,
}

/// Pick the first visible top-level window that belongs to this process (its
/// main window only) or runs this program path.
unsafe extern "system" fn find_window(hwnd: Hwnd, lparam: isize) -> i32 {
    let ctx = &mut *(lparam as *mut FindCtx);
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != ctx.me {
        if ctx.path.is_null() {
            return 1;
        }
        let mut buf = [0u16; 1024];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return 1;
        }
        let path = &buf[..n as usize];
        let want = std::slice::from_raw_parts(ctx.path, path.len() + 1);
        if want[..path.len()] != *path || want[path.len()] != 0 {
            return 1;
        }
    } else {
        // Other windows of this process (panel helpers) use other classes.
        let mut cls = [0u16; 64];
        let want = wide("MidenWindow");
        let cn = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
        if cn <= 0 || cls[..cn as usize] != want[..want.len() - 1] {
            return 1;
        }
    }
    ctx.hwnd = hwnd;
    0
}

/// Open the Miden window and run its message loop until the window closes.
pub fn run(info: Info) {
    let _ = console::attach; // console is only used by flag driven modes
                             // One Miden window per user session. A second launch focuses the open
                             // window (even when hidden during a game session) and exits at once.
                             // The lock name comes from this program's folder: the same across silent
                             // self-updates, different between installs and older builds.
    let exe_wide = std::env::current_exe()
        .map(|p| wide(&p.to_string_lossy()))
        .unwrap_or_default();
    let exe_path = exe_wide.as_ptr();
    let mut label = String::new();
    for unit in exe_wide.iter() {
        label.push_str(&format!(
            "{:x}",
            u32::from(*unit).wrapping_mul(2654435761) & 0xFFFF
        ));
    }
    if label.len() > 16 {
        label.truncate(16);
    }
    let mutex_name = wide(&format!(
        "Local\\Miden-{}",
        if label.is_empty() { "0".into() } else { label }
    ));
    let mutex = unsafe { CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr()) };
    // Read the error immediately after CreateMutexW: other Win32 calls can
    // reset the thread's last-error value.
    let already_open = if mutex.is_null() {
        0
    } else {
        unsafe { miden_core::win::GetLastError() }
    } == 183;
    if already_open && std::env::var_os("MIDEN_ALLOW_MULTI").is_none() {
        // The first copy may still be creating its window: retry briefly.
        let me = unsafe { GetCurrentProcessId() };
        let mut ctx = FindCtx {
            me,
            path: exe_path,
            hwnd: ptr::null_mut(),
        };
        for _ in 0..80 {
            unsafe { EnumWindows(find_window, &mut ctx as *mut FindCtx as isize) };
            if !ctx.hwnd.is_null() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let existing = ctx.hwnd;
        if !existing.is_null() {
            // A posted message can be dropped while the window is still
            // starting. Confirm the window took it with a sent message; if
            // not, post the queued reopen again until it does.
            let probe = unsafe {
                SendMessageTimeoutW(existing, WM_APP_REOPEN, 0, 0, 2, 500, ptr::null_mut())
            };
            for _ in 0..20 {
                if probe != 0 || unsafe { IsWindow(existing) } == 0 {
                    break;
                }
                unsafe {
                    PostMessageW(existing, WM_APP_REOPEN, 0, 0);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            unsafe {
                if IsWindowVisible(existing) == 0 {
                    ShowWindow(existing, 5 /* SW_SHOW */);
                }
                SetForegroundWindow(existing);
            }
        }
        return;
    }
    #[cfg(windows)]
    let _ = miden_core::ops::ensure_link_handler();
    // Silent self-update: check GitHub in the background so it never delays
    // the window. Only the installed copy updates; the next start uses it.
    // A failed check or a pending update is retried on every launch.
    std::thread::spawn(|| {
        let _ = miden_core::install::auto_update_on_launch();
    });
    if !init_gdiplus() {
        eprintln!("miden: could not start GDI+");
        return;
    }
    let gp = GDIP.get().expect("gdiplus");
    let fonts = FONTS.get().expect("fonts");

    // MIDEN_SCALE overrides the UI scale (1.0–4.0): sharp previews and
    // screenshots on any monitor, and a manual size choice on odd displays.
    let scale_env = std::env::var("MIDEN_SCALE")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| (1.0..=4.0).contains(v));
    let system_dpi = unsafe { GetDpiForSystem() };
    let scale = scale_env.unwrap_or(if system_dpi >= 72 {
        system_dpi as f32 / 96.0
    } else {
        1.0
    });
    let width = (LOGICAL_W * scale).round() as i32;
    let height = (LOGICAL_H * scale).round() as i32;

    let hinstance = unsafe { miden_core::win::GetModuleHandleW(ptr::null()) };
    let class_name = wide("MidenWindow");
    let window_name = wide("Miden");
    let cursor_arrow = unsafe { LoadCursorW(ptr::null_mut(), 32512usize as *const u16) };
    let cursor_hand = unsafe { LoadCursorW(ptr::null_mut(), 32649usize as *const u16) };
    let mut icon = unsafe { LoadIconW(hinstance, 1usize as *const u16) };
    if icon.is_null() {
        icon = unsafe { LoadIconW(ptr::null_mut(), 32512usize as *const u16) };
    }

    let wc = WndClassExW {
        cb_size: std::mem::size_of::<WndClassExW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
        wnd_proc: Some(wndproc),
        cls_extra: 0,
        wnd_extra: 0,
        h_instance: hinstance,
        h_icon: icon,
        h_cursor: cursor_arrow,
        hbr_background: unsafe {
            GetStockObject(4 /* BLACK_BRUSH */)
        },
        menu_name: ptr::null(),
        class_name: class_name.as_ptr(),
        h_icon_sm: icon,
    };
    let atom = unsafe { RegisterClassExW(&wc) };
    if atom == 0 {
        eprintln!("miden: RegisterClassExW failed ({})", unsafe {
            miden_core::win::GetLastError()
        });
    }

    let mut area = Rect::default();
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut Rect as *mut c_void, 0);
    }
    let x = area.left + ((area.right - area.left) - width) / 2;
    let y = area.top + ((area.bottom - area.top) - height) / 2 - (10.0 * scale) as i32;

    let mut app = Box::new(App {
        hwnd: ptr::null_mut(),
        scale,
        width,
        height,
        layout: Layout::default(),
        hot: Hot::None,
        pressed: Hot::None,
        mouse_down: false,
        busy: None,
        info,
        toast: Toast::none(),
        tracking: false,
        cursor_arrow,
        cursor_hand,
        root_seen: None,
        auto_install: false,
        launch_worker: false,
        hidden_for_game: false,
        cleanup_started: false,
        job: miden_core::session::KillJob::new(),
    });
    if let Some(job) = app.job.as_mut() {
        for pid in win::processes_named("RobloxPlayerBeta.exe") {
            job.assign(pid);
        }
    }
    {
        let painter = Painter {
            gp,
            g: fonts.measure_g,
            fonts,
            scale,
        };
        app.layout = Layout::compute(&painter, width as f32, height as f32);
    }

    let app_ptr = &mut *app as *mut App as *mut c_void;
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name.as_ptr(),
            window_name.as_ptr(),
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            x,
            y,
            width,
            height,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            app_ptr,
        )
    };
    if hwnd.is_null() {
        eprintln!("miden: CreateWindowExW failed ({})", unsafe {
            miden_core::win::GetLastError()
        });
        return;
    }
    unsafe {
        SendMessageW(hwnd, WM_SETICON, 0, icon as isize);
        SendMessageW(hwnd, WM_SETICON, 1, icon as isize);
    }
    setup_window_chrome(&mut app);
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, STATE_TIMER, STATE_MS, ptr::null_mut());
    }
    // There is no Optimize button: the window keeps Roblox locked and
    // optimized by itself. A missing Roblox Player is installed right now,
    // and the state timer does the same when Roblox is deleted while the
    // window is open, or cleans a new build after an update. While Roblox
    // runs the button says so; the timer cleans up after it.
    app.root_seen = ops::latest_root().map(|p| p.to_string_lossy().to_string());
    if !app.info.found {
        app.auto_install = true;
        start_action(&mut app, Action::Install);
    } else if !app.info.optimized && !app.info.running {
        start_action(&mut app, Action::Optimize);
    }

    let mut msg: Msg = unsafe { std::mem::zeroed() };
    loop {
        let r = unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) };
        if r <= 0 {
            break;
        }
        // Esc, Enter in editors and the wheel of any open tool panel.
        if panels::dispatch_extra(&msg) {
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // Owned panels are normally destroyed with the main window; make sure
    // every panel box is freed before the loop ends.
    panels::close_all();
    drop(app);
    let _ = mutex;
}

#[cfg(test)]
mod tests {
    use super::wrap_two;

    #[test]
    fn wrap_two_keeps_the_word_order() {
        let lines = wrap_two(
            "Cloud cursors did not download. Scroll down to try again.",
            31,
        );
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "Cloud cursors did not download.");
        assert_eq!(lines[1], "Scroll down to try again.");
        assert_eq!(wrap_two("short text", 62), vec!["short text".to_string()]);
    }
}
