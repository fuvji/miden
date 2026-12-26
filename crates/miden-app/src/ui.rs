//! Miden window: pure black, thin type, rounded shapes, drawn with GDI+ on a
//! double buffer. No timers, no animations, no idle work.

#![allow(non_snake_case, clippy::too_many_arguments)]

use crate::gdiplus::{Gdiplus, RectF, PIXEL_FORMAT_32BPP_PARGB};
use crate::{console, Action, Info, Outcome, WM_APP_DONE};
use miden_core::model::human_bytes;
use miden_core::{harden, install, ops, win};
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
const C_DIM: u32 = 0xFF8A8A8A;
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

const LOGICAL_W: f32 = 468.0;
const LOGICAL_H: f32 = 578.0;
const TITLE_H: f32 = 54.0;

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
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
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
    fn CreateWindowExW(dwExStyle: u32, lpClassName: *const u16, lpWindowName: *const u16, dwStyle: u32, x: i32, y: i32, nWidth: i32, nHeight: i32, hWndParent: Hwnd, hMenu: *mut c_void, hInstance: Hinstance, lpParam: *mut c_void) -> Hwnd;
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
    fn SystemParametersInfoW(uiAction: u32, uiParam: u32, pvParam: *mut c_void, fWinIni: u32) -> i32;
    fn GetDpiForSystem() -> u32;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> Hrgn;
    fn SetWindowRgn(hWnd: Hwnd, hRgn: Hrgn, bRedraw: i32) -> i32;
    fn PostMessageW(hWnd: Hwnd, Msg: u32, wParam: usize, lParam: isize) -> i32;
    fn ScreenToClient(hWnd: Hwnd, lpPoint: *mut Point) -> i32;
    fn SetWindowPos(hWnd: Hwnd, hWndInsertAfter: Hwnd, X: i32, Y: i32, cx: i32, cy: i32, uFlags: u32) -> i32;
    fn GetWindowLongPtrW(hWnd: Hwnd, nIndex: i32) -> isize;
    fn SetWindowLongPtrW(hWnd: Hwnd, nIndex: i32, dwNewLong: isize) -> isize;
    fn SendMessageW(hWnd: Hwnd, Msg: u32, wParam: usize, lParam: isize) -> isize;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(i: i32) -> Hbrush;
}

/// The logo mark (transparent PNG) drawn in place of any app title.
const LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn invalidate(hwnd: Hwnd) {
    unsafe {
        RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_INVALIDATE);
    }
}

fn lparam_point(lparam: isize) -> (f32, f32) {
    let x = (lparam & 0xFFFF) as i16 as f32;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
    (x, y)
}

// ---------- GDI+ resources shared by the process ----------

struct Fonts {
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

static GDIP: OnceLock<Gdiplus> = OnceLock::new();
static FONTS: OnceLock<Fonts> = OnceLock::new();
static LOGO: OnceLock<usize> = OnceLock::new();

/// GDI+ bitmap of the embedded logo, created once from the PNG bytes. The
/// stream stays open for the whole process because the bitmap reads from it;
/// SHCreateMemStream is resolved at runtime so no import library is needed.
fn logo_bitmap(gp: &Gdiplus) -> *mut c_void {
    let cached = *LOGO.get_or_init(|| {
        let Some(dll) = win::DynLib::load("shlwapi.dll") else { return 0 };
        let create: Option<unsafe extern "system" fn(*const u8, u32) -> *mut c_void> = unsafe { dll.sym("SHCreateMemStream") };
        let Some(create) = create else { return 0 };
        unsafe {
            let stream = create(LOGO_PNG.as_ptr(), LOGO_PNG.len() as u32);
            if stream.is_null() {
                return 0;
            }
            let mut bitmap: *mut c_void = ptr::null_mut();
            if (gp.create_bitmap_from_stream)(stream, &mut bitmap) != 0 || bitmap.is_null() {
                return 0;
            }
            bitmap as usize
        }
    });
    cached as *mut c_void
}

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
    let Ok(gp) = Gdiplus::load().ok_or(()) else { return false };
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
            (gp.set_text_hint)(measure_g, 3);
        }
    }
    let fonts = Fonts {
        light: make_family(gp, &["Segoe UI Light", "Segoe UI Variable Display Light", "Segoe UI", "Tahoma", "Arial"]),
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
enum Weight {
    Light,
    SemiLight,
    Regular,
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    #[allow(dead_code)]
    Right,
}

struct Painter<'a> {
    gp: &'a Gdiplus,
    g: *mut c_void,
    fonts: &'a Fonts,
    scale: f32,
}

impl<'a> Painter<'a> {
    fn round_path(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut c_void {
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

    fn fill_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
        unsafe {
            let path = self.round_path(x, y, w, h, r);
            let mut brush: *mut c_void = ptr::null_mut();
            (self.gp.create_solid_fill)(color, &mut brush);
            (self.gp.fill_path)(self.g, brush, path);
            (self.gp.delete_brush)(brush);
            (self.gp.delete_path)(path);
        }
    }

    fn stroke_round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32, width: f32) {
        unsafe {
            let path = self.round_path(x, y, w, h, r);
            let mut pen: *mut c_void = ptr::null_mut();
            (self.gp.create_pen)(color, width, 2, &mut pen);
            (self.gp.draw_path)(self.g, pen, path);
            (self.gp.delete_pen)(pen);
            (self.gp.delete_path)(path);
        }
    }

    fn circle(&self, cx: f32, cy: f32, radius: f32, color: u32) {
        unsafe {
            let mut brush: *mut c_void = ptr::null_mut();
            (self.gp.create_solid_fill)(color, &mut brush);
            (self.gp.fill_ellipse)(self.g, brush, cx - radius, cy - radius, radius * 2.0, radius * 2.0);
            (self.gp.delete_brush)(brush);
        }
    }

    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: u32, width: f32) {
        unsafe {
            let mut pen: *mut c_void = ptr::null_mut();
            (self.gp.create_pen)(color, width, 2, &mut pen);
            (self.gp.draw_line)(self.g, pen, x1, y1, x2, y2);
            (self.gp.delete_pen)(pen);
        }
    }

    fn font(&self, weight: Weight, size_px: f32) -> *mut c_void {
        let family = match weight {
            Weight::Light => self.fonts.light,
            Weight::SemiLight => self.fonts.semilight,
            Weight::Regular => self.fonts.regular,
        };
        let mut font: *mut c_void = ptr::null_mut();
        unsafe {
            (self.gp.create_font)(family, size_px, 0, 2 /* UnitPixel */, &mut font);
        }
        font
    }

    fn text(&self, text: &str, weight: Weight, size: f32, color: u32, x: f32, y: f32, w: f32, h: f32, align: Align) {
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
            (self.gp.draw_string)(self.g, units.as_ptr(), units.len() as i32, font, &rect, fmt, brush);
            (self.gp.delete_brush)(brush);
            (self.gp.delete_font)(font);
        }
    }

    fn image(&self, bitmap: *mut c_void, x: f32, y: f32, w: f32, h: f32) {
        if bitmap.is_null() {
            return;
        }
        unsafe {
            (self.gp.draw_image_rect)(self.g, bitmap, x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32);
        }
    }

    fn measure(&self, text: &str, weight: Weight, size: f32) -> f32 {
        let units: Vec<u16> = text.encode_utf16().collect();
        let font = self.font(weight, size * self.scale);
        let layout = RectF::new(0.0, 0.0, 2000.0 * self.scale, 200.0 * self.scale);
        let mut bounds = RectF::new(0.0, 0.0, 0.0, 0.0);
        unsafe {
            (self.gp.measure_string)(self.g, units.as_ptr(), units.len() as i32, font, &layout, self.fonts.fmt_left, &mut bounds, ptr::null_mut(), ptr::null_mut());
            (self.gp.delete_font)(font);
        }
        bounds.w
    }
}

// ---------- Layout ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hot {
    None,
    Minimize,
    Close,
    Launch,
    Optimize,
    Unlock,
    Uninstall,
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
    card: Box4,
    min: Box4,
    close: Box4,
    launch: Box4,
    optimize: Box4,
    unlock: Box4,
    uninstall: Box4,
    website: Box4,
    github: Box4,
}

impl Layout {
    fn compute(p: &Painter, w: f32, h: f32) -> Self {
        let s = p.scale;
        let lw = w / s;
        let lh = h / s;
        let pad = 26.0;
        let bx = |x: f32, y: f32, w: f32, h: f32| Box4 { x: x * s, y: y * s, w: w * s, h: h * s };

        let site_w = p.measure("Website ↗", Weight::Regular, 11.5) / s + 6.0;
        let gh_w = p.measure("GitHub ↗", Weight::Regular, 11.5) / s + 6.0;
        let un_w = p.measure("Uninstall Miden", Weight::Regular, 11.5) / s + 8.0;
        let bottom_y = lh - 44.0;
        let website_x = lw - pad - site_w;
        let github_x = website_x - 22.0 - gh_w;

        Self {
            card: bx(pad, 190.0, lw - pad * 2.0, 112.0),
            min: bx(lw - 88.0, 10.0, 34.0, 34.0),
            close: bx(lw - 50.0, 10.0, 34.0, 34.0),
            launch: bx(pad, 320.0, lw - pad * 2.0, 54.0),
            optimize: bx(pad, 386.0, (lw - pad * 2.0 - 10.0) / 2.0, 40.0),
            unlock: bx(pad + (lw - pad * 2.0 + 10.0) / 2.0, 386.0, (lw - pad * 2.0 - 10.0) / 2.0, 40.0),
            uninstall: bx(pad - 4.0, bottom_y - 4.0, un_w, 26.0),
            website: bx(website_x - 4.0, bottom_y - 4.0, site_w + 4.0, 26.0),
            github: bx(github_x - 4.0, bottom_y - 4.0, gh_w + 4.0, 26.0),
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
        if self.optimize.contains(x, y) {
            return Hot::Optimize;
        }
        if self.unlock.contains(x, y) {
            return Hot::Unlock;
        }
        if self.uninstall.contains(x, y) {
            return Hot::Uninstall;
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
    toast: String,
    toast_bright: bool,
    tracking: bool,
    cursor_arrow: Hcursor,
    cursor_hand: Hcursor,
    rounded_by_dwm: bool,
}

fn rebuild_layout(app: &mut App) {
    let gp = GDIP.get().expect("gdiplus");
    let fonts = FONTS.get().expect("fonts");
    let painter = Painter { gp, g: fonts.measure_g, fonts, scale: app.scale };
    app.layout = Layout::compute(&painter, app.width as f32, app.height as f32);
}

fn setup_window_chrome(app: &mut App) {
    let w = app.width;
    let h = app.height;
    let mut rounded = false;
    if let Some(dwm) = win::DynLib::load("dwmapi.dll") {
        if let Some(set_attr) = unsafe { dwm.sym::<unsafe extern "system" fn(Hwnd, u32, *const c_void, u32) -> i32>("DwmSetWindowAttribute") } {
            let corner: u32 = 2; // DWMWCP_ROUND
            let hr = unsafe { set_attr(app.hwnd, 33, &corner as *const u32 as *const c_void, 4) };
            let none: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
            unsafe {
                set_attr(app.hwnd, 34, &none as *const u32 as *const c_void, 4);
            }
            let dark: i32 = 1;
            unsafe {
                set_attr(app.hwnd, 20, &dark as *const i32 as *const c_void, 4);
            }
            rounded = hr == 0;
        }
    }
    app.rounded_by_dwm = rounded;
    if !rounded {
        let r = (34.0 * app.scale) as i32;
        let rgn = unsafe { CreateRoundRectRgn(0, 0, w + 1, h + 1, r, r) };
        unsafe {
            SetWindowRgn(app.hwnd, rgn, 1);
        }
    }
}

// ---------- Actions ----------

fn start_action(app: &mut App, action: Action) {
    if app.busy.is_some() {
        return;
    }
    if action == Action::Uninstall {
        trigger_uninstall(app);
        return;
    }
    app.busy = Some(match action {
        Action::Launch => "Launching Roblox…",
        Action::Optimize => "Optimizing…",
        Action::Restore => "Unlocking folders…",
        Action::Uninstall => "Uninstalling…",
    });
    app.toast.clear();
    app.toast_bright = false;
    invalidate(app.hwnd);

    let hwnd = app.hwnd as usize;
    std::thread::spawn(move || {
        let backup = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| ops::backup_dir(&d)));
        let outcome = match action {
            Action::Launch => match ops::launch_latest(backup.as_deref()) {
                Ok((install, _report, status, launched)) => {
                    let info = Info::from_status(&install, &status);
                    if launched.priority_set {
                        Outcome { info, toast: String::new(), bright: false, exit: true }
                    } else if launched.timed_out {
                        Outcome { info, toast: "Roblox started, but the priority lock was not confirmed.".into(), bright: false, exit: false }
                    } else {
                        Outcome { info, toast: format!("Roblox started via {}.", launched.method), bright: false, exit: true }
                    }
                }
                Err(error) => Outcome { info: Info::gather(), toast: error, bright: true, exit: false },
            },
            Action::Optimize => match ops::optimize_latest(backup.as_deref()) {
                Ok((install, report, status)) => Outcome { info: Info::from_status(&install, &status), toast: ops::outcome_line(&report, &status), bright: false, exit: false },
                Err(error) => Outcome { info: Info::gather(), toast: error, bright: true, exit: false },
            },
            Action::Restore => match ops::restore_latest() {
                Ok((install, report)) => {
                    let status = harden::verify(&install);
                    let toast = if report.changed { "Unlocked. Roblox can update again; the next launch re-applies everything.".to_string() } else { "Folders are already unlocked.".to_string() };
                    Outcome { info: Info::from_status(&install, &status), toast, bright: false, exit: false }
                }
                Err(error) => Outcome { info: Info::gather(), toast: error, bright: true, exit: false },
            },
            Action::Uninstall => {
                let _ = install::uninstall();
                Outcome { info: Info::gather(), toast: String::new(), bright: false, exit: true }
            }
        };
        let boxed = Box::into_raw(Box::new(outcome)) as isize;
        unsafe {
            PostMessageW(hwnd as Hwnd, WM_APP_DONE, 0, boxed);
        }
    });
}

fn trigger_uninstall(app: &mut App) {
    let dir = install::install_dir();
    let uninstaller = dir.join(install::UNINSTALL_EXE);
    let current = std::env::current_exe().ok();
    let installed_copy = uninstaller.is_file()
        && current
            .as_ref()
            .map(|c| match (std::fs::canonicalize(c), std::fs::canonicalize(&uninstaller)) {
                (Ok(a), Ok(b)) => a != b,
                _ => true,
            })
            .unwrap_or(true);
    if installed_copy {
        let started = win::shell_execute("open", &uninstaller.to_string_lossy(), Some("--pause"), Some(&dir), 1);
        if started {
            // The uninstaller closes this window (WM_CLOSE) and removes everything.
            unsafe {
                PostMessageW(app.hwnd, WM_CLOSE, 0, 0);
            }
        } else {
            app.toast = "Could not start Uninstall Miden.".to_string();
            app.toast_bright = true;
            invalidate(app.hwnd);
        }
    } else {
        start_action(app, Action::Uninstall);
    }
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
            if app.busy.is_none() && app.info.found {
                start_action(app, Action::Launch);
            }
        }
        Hot::Optimize => start_action(app, Action::Optimize),
        Hot::Unlock => start_action(app, Action::Restore),
        Hot::Uninstall => start_action(app, Action::Uninstall),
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

fn draw_window_buttons(p: &Painter, app: &App) {
    let s = p.scale;
    for (b, hot, kind) in [(app.layout.min, Hot::Minimize, 0u8), (app.layout.close, Hot::Close, 1u8)] {
        let cx = b.x + b.w / 2.0;
        let cy = b.y + b.h / 2.0;
        let active = app.hot == hot;
        if active {
            p.circle(cx, cy, 17.0 * s, 0xFF161616);
        }
        let color = if active { 0xFFF2F2F2 } else { 0xFF9C9C9C };
        let width = 1.35 * s + 0.15;
        if kind == 0 {
            p.line(cx - 5.5 * s, cy, cx + 5.5 * s, cy, color, width);
        } else {
            let d = 4.6 * s;
            p.line(cx - d, cy - d, cx + d, cy + d, color, width);
            p.line(cx - d, cy + d, cx + d, cy - d, color, width);
        }
    }
}

fn draw_ghost(p: &Painter, app: &App, b: Box4, label: &str, hot: Hot, busy: bool) {
    let r = b.h / 2.0;
    let (fill, line, text_color) = if busy {
        (0u32, 0xFF181818u32, 0xFF4E4E4Eu32)
    } else if app.mouse_down && app.pressed == hot {
        (0xFF171717, 0xFF3C3C3C, 0xFFF2F2F2)
    } else if app.hot == hot {
        (0xFF0F0F0F, 0xFF383838, 0xFFF2F2F2)
    } else {
        (0u32, 0xFF252525, 0xFFC6C6C6)
    };
    if fill != 0 {
        p.fill_round(b.x, b.y, b.w, b.h, r, fill);
    }
    p.stroke_round(b.x, b.y, b.w, b.h, r, line, 1.0);
    p.text(label, Weight::Regular, 12.5, text_color, b.x, b.y, b.w, b.h, Align::Center);
}

fn wrap_two(text: &str, max_chars: usize) -> Vec<String> {
    if text.chars().count() <= max_chars {
        return vec![text.to_string()];
    }
    let mut first = String::new();
    let mut rest = String::new();
    for (i, word) in text.split(' ').enumerate() {
        if i == 0 {
            first.push_str(word);
        } else if first.chars().count() + 1 + word.chars().count() <= max_chars {
            first.push(' ');
            first.push_str(word);
        } else {
            if !rest.is_empty() {
                rest.push(' ');
            }
            rest.push_str(word);
        }
    }
    vec![first, rest]
}

fn draw_contents(p: &Painter, app: &App) {
    let s = p.scale;
    let lh = app.height as f32 / s;
    let pad = 26.0;
    let busy = app.busy.is_some();
    let info = &app.info;

    let logo = logo_bitmap(p.gp);

    // Top bar: the logo mark stands in for an app title.
    if logo.is_null() {
        p.text("Miden", Weight::Light, 13.5, C_TEXT, pad * s, 15.0 * s, 140.0 * s, 24.0 * s, Align::Left);
    } else {
        p.image(logo, pad * s - 4.0 * s, 12.0 * s, 28.0 * s, 28.0 * s);
    }
    draw_window_buttons(p, app);

    // Hero: the logo mark.
    if logo.is_null() {
        p.text("Miden", Weight::Light, 54.0, C_TEXT, 0.0, 62.0 * s, app.width as f32, 82.0 * s, Align::Center);
    } else {
        let size = 96.0 * s;
        p.image(logo, (app.width as f32 - size) / 2.0, 54.0 * s, size, size);
    }
    p.text("Roblox, stripped to the metal.", Weight::SemiLight, 13.0, C_DIM, 0.0, 150.0 * s, app.width as f32, 20.0 * s, Align::Center);

    // Status card.
    let c = app.layout.card;
    p.fill_round(c.x, c.y, c.w, c.h, 20.0 * s, C_CARD);
    p.stroke_round(c.x, c.y, c.w, c.h, 20.0 * s, C_CARD_LINE, 1.0);
    let dot_color = if !info.found {
        0xFF5A5A5A
    } else if info.optimized {
        0xFFF2F2F2
    } else {
        0xFF9A9A9A
    };
    p.circle(c.x + 24.0 * s, c.y + 28.0 * s, 3.5 * s, dot_color);
    p.text(info.title(), Weight::SemiLight, 13.5, if info.found { C_TEXT } else { C_TEXT_SOFT }, c.x + 36.0 * s, c.y + 15.0 * s, c.w - 150.0 * s, 26.0 * s, Align::Left);

    // Badge.
    let badge = info.badge();
    let badge_w = p.measure(badge, Weight::Light, 9.0) + 14.0 * s;
    let badge_h = 20.0 * s;
    let badge_x = c.x + c.w - 18.0 * s - badge_w;
    let badge_y = c.y + 17.0 * s;
    p.fill_round(badge_x, badge_y, badge_w, badge_h, 10.0 * s, C_BADGE_BG);
    p.stroke_round(badge_x, badge_y, badge_w, badge_h, 10.0 * s, C_BADGE_LINE, 1.0);
    p.text(badge, Weight::Light, 9.0, C_BADGE_TEXT, badge_x, badge_y, badge_w, badge_h, Align::Center);

    // Detail line.
    p.text(&info.detail(), Weight::Regular, 11.0, C_FAINT, c.x + 20.0 * s, c.y + 41.0 * s, c.w - 40.0 * s, 18.0 * s, Align::Left);

    // Stats.
    let col_x = [c.x + 20.0 * s, c.x + 148.0 * s, c.x + 276.0 * s];
    let labels = ["BLOAT LEFT", "FOLDERS LOCKED", "PRIORITY"];
    let v1 = if !info.found {
        "—".to_string()
    } else if info.bloat_items == 0 {
        "0 B".to_string()
    } else {
        human_bytes(info.bloat_bytes)
    };
    let v2 = if !info.found { "—".to_string() } else { format!("{} / {}", info.locked, info.lock_total) };
    let v3 = "Above normal".to_string();
    let values = [v1, v2, v3];
    for i in 0..3 {
        p.text(labels[i], Weight::Light, 9.0, C_FAINT, col_x[i], c.y + 66.0 * s, 122.0 * s, 14.0 * s, Align::Left);
        p.text(&values[i], Weight::SemiLight, 13.0, C_VALUE, col_x[i], c.y + 82.0 * s, 122.0 * s, 20.0 * s, Align::Left);
    }

    // Launch button.
    let b = app.layout.launch;
    let (fill, line, label_color, label): (u32, u32, u32, &str) = if busy {
        (0xFF161616, 0xFF262626, 0xFF9A9A9A, app.busy.unwrap_or("Working…"))
    } else if !info.found {
        (0xFF121212, 0xFF1E1E1E, 0xFF5E5E5E, "Roblox not found")
    } else if app.mouse_down && app.pressed == Hot::Launch {
        (C_BTN_DOWN, 0, 0xFF0A0A0A, "Launch Roblox")
    } else if app.hot == Hot::Launch {
        (C_BTN_HOVER, 0, 0xFF0A0A0A, "Launch Roblox")
    } else {
        (C_BTN, 0, 0xFF0A0A0A, "Launch Roblox")
    };
    p.fill_round(b.x, b.y, b.w, b.h, b.h / 2.0, fill);
    if line != 0 {
        p.stroke_round(b.x, b.y, b.w, b.h, b.h / 2.0, line, 1.0);
    }
    p.text(label, Weight::SemiLight, 15.0, label_color, b.x, b.y, b.w, b.h, Align::Center);

    // Secondary buttons.
    draw_ghost(p, app, app.layout.optimize, "Re-optimize", Hot::Optimize, busy);
    draw_ghost(p, app, app.layout.unlock, "Unlock folders", Hot::Unlock, busy);

    // Toast.
    if !app.toast.is_empty() {
        let color = if app.toast_bright { 0xFFE2E2E2 } else { 0xFF858585 };
        let lines = wrap_two(&app.toast, 58);
        let ty = 440.0 * s;
        for (i, line) in lines.iter().take(2).enumerate() {
            p.text(line, Weight::Regular, 11.5, color, 34.0 * s, ty + i as f32 * 15.5 * s, app.width as f32 - 68.0 * s, 16.0 * s, Align::Center);
        }
    }

    // Bottom bar.
    let bottom_y = (lh - 44.0) * s;
    let bottom_text = |hot: bool| if hot { 0xFFEDEDED } else { 0xFF737373 };
    let u = app.layout.uninstall;
    p.text("Uninstall Miden", Weight::Regular, 11.5, bottom_text(app.hot == Hot::Uninstall), pad * s, bottom_y, u.w, 18.0 * s, Align::Left);
    let wbox = app.layout.website;
    p.text("Website ↗", Weight::Regular, 11.5, bottom_text(app.hot == Hot::Website), wbox.x + 4.0 * s, bottom_y, wbox.w, 18.0 * s, Align::Left);
    let gbox = app.layout.github;
    p.text("GitHub ↗", Weight::Regular, 11.5, bottom_text(app.hot == Hot::GitHub), gbox.x + 4.0 * s, bottom_y, gbox.w, 18.0 * s, Align::Left);
}

fn paint(app: &App, hdc: *mut c_void) {
    let _ = hdc;
    let gp = match GDIP.get() {
        Some(gp) => gp,
        None => return,
    };
    let fonts = match FONTS.get() {
        Some(f) => f,
        None => return,
    };
    let w = app.width.max(1);
    let h = app.height.max(1);

    // Draw the whole frame into a 32-bit buffer, then blit it in one call.
    let mut bitmap: *mut c_void = ptr::null_mut();
    let status = unsafe { (gp.create_bitmap)(w, h, 0, PIXEL_FORMAT_32BPP_PARGB, ptr::null_mut(), &mut bitmap) };
    if status != 0 || bitmap.is_null() {
        return;
    }
    let mut g: *mut c_void = ptr::null_mut();
    unsafe {
        (gp.get_graphics)(bitmap, &mut g);
        (gp.set_smoothing)(g, 4); // SmoothingModeAntiAlias
        (gp.set_pixel_offset)(g, 2); // PixelOffsetModeHighQuality
        (gp.set_text_hint)(g, 3); // TextRenderingHintAntiAliasGridFit
        (gp.graphics_clear)(g, 0xFF00_0000);
    }
    let painter = Painter { gp, g, fonts, scale: app.scale };
    draw_contents(&painter, app);

    let window_dc = unsafe { GetDC(app.hwnd) };
    if !window_dc.is_null() {
        let mut screen: *mut c_void = ptr::null_mut();
        unsafe {
            (gp.create_from_hdc)(window_dc, &mut screen);
            (gp.set_pixel_offset)(screen, 2);
            (gp.draw_image_rect)(screen, bitmap, 0, 0, w, h);
            (gp.delete_graphics)(screen);
            ReleaseDC(app.hwnd, window_dc);
        }
    }
    unsafe {
        (gp.delete_graphics)(g);
        (gp.dispose_image)(bitmap);
    }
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
            let hot = app.layout.hit(x, y);
            if hot != app.hot {
                app.hot = hot;
                invalidate(hwnd);
            }
            if !app.tracking {
                let mut track = TrackMouse { cb_size: std::mem::size_of::<TrackMouse>() as u32, flags: TME_LEAVE, hwnd_track: hwnd, hover_time: 0 };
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
            let hot = app.layout.hit(x, y);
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
            let hot = app.layout.hit(x, y);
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
                let cursor = if app.hot != Hot::None { app.cursor_hand } else { app.cursor_arrow };
                SetCursor(cursor);
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCHITTEST => {
            let mut pt = Point { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
            ScreenToClient(hwnd, &mut pt);
            let px = pt.x as f32;
            let py = pt.y as f32;
            if py < TITLE_H * app.scale && px < app.width as f32 - 92.0 * app.scale {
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
                SetWindowPos(hwnd, ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            rebuild_layout(app);
            setup_window_chrome(app);
            invalidate(hwnd);
            0
        }
        WM_APP_DONE => {
            let outcome = *Box::from_raw(lparam as *mut Outcome);
            app.busy = None;
            app.info = outcome.info;
            app.toast = outcome.toast;
            app.toast_bright = outcome.bright;
            app.pressed = Hot::None;
            app.mouse_down = false;
            invalidate(hwnd);
            if outcome.exit {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------- Entry ----------

/// Open the Miden window and run its message loop until the window closes.
pub fn run(info: Info) {
    let _ = console::attach; // console is only used by flag driven modes
    if !init_gdiplus() {
        eprintln!("miden: could not start GDI+");
        return;
    }
    let gp = GDIP.get().expect("gdiplus");
    let fonts = FONTS.get().expect("fonts");

    let system_dpi = unsafe { GetDpiForSystem() };
    let scale = if system_dpi >= 72 { system_dpi as f32 / 96.0 } else { 1.0 };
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
        hbr_background: unsafe { GetStockObject(4 /* BLACK_BRUSH */) },
        menu_name: ptr::null(),
        class_name: class_name.as_ptr(),
        h_icon_sm: icon,
    };
    let atom = unsafe { RegisterClassExW(&wc) };
    if atom == 0 {
        eprintln!("miden: RegisterClassExW failed ({})", unsafe { miden_core::win::GetLastError() });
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
        toast: String::new(),
        toast_bright: false,
        tracking: false,
        cursor_arrow,
        cursor_hand,
        rounded_by_dwm: false,
    });
    {
        let painter = Painter { gp, g: fonts.measure_g, fonts, scale };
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
        eprintln!("miden: CreateWindowExW failed ({})", unsafe { miden_core::win::GetLastError() });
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
    }

    let mut msg: Msg = unsafe { std::mem::zeroed() };
    loop {
        let r = unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) };
        if r <= 0 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    drop(app);
}
