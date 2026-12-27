//! Dark popup panels owned by the main window. One window class serves all
//! five tools:
//!   * ClientSettings: a sorted table of flags with inline editing, and
//!     import, export and reset of the profile (one flag per line).
//!   * Cursors: one preview of the active cursor and a grid of the bundled
//!     cursor variants; a click applies at once.
//!   * Fonts: previews of every Roblox UI font, each row drawn in that font;
//!     a click sets it at once.
//!   * FPS cap: the Roblox frame cap (9999 = uncapped) with a slider, presets
//!     and a typed value, applied to Roblox's own GlobalBasicSettings_13.xml.
//!   * Miden: the whole profile summary, with export, import and reset of one
//!     settings file that carries ClientSettings, cursor, font and FPS cap.
//!
//! Every change saves and applies itself right away: there are no Save
//! buttons. Typed values save after a short debounce, on Enter, or on close.

#![allow(non_snake_case)]

use crate::ui::{invalidate, lparam_point, render, wrap_two, wide, Align, Msg, Painter, PrivateFont, Weight};
use crate::{Tone, Toast};
use miden_core::payload::{self, CursorPart, Flag, FlagsPart, FontPart, Value};
use miden_core::{fps, install, ops};
use std::ffi::c_void;
use std::fs;
use std::path::Path;
use std::ptr;
use std::sync::OnceLock;

type Hwnd = *mut c_void;
type Hinstance = *mut c_void;
type Hbrush = *mut c_void;
type Hfont = *mut c_void;
type Hcursor = *mut c_void;
type Wndproc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETCURSOR: u32 = 0x0020;
const WM_NCHITTEST: u32 = 0x0084;
const WM_KEYDOWN: u32 = 0x0100;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_NCCREATE: u32 = 0x0081;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_SETFONT: u32 = 0x0030;
const EM_SETSEL: u32 = 0x00B1;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const EM_SETMARGINS: u32 = 0x00D3;
const EM_SETBKGNDCOLOR: u32 = 0x0443;
const EN_CHANGE: usize = 0x0300;

/// Auto-save debounce for typed values (ClientSettings rows, FPS value).
const SAVE_TIMER: usize = 1;
const SAVE_MS: u32 = 450;

const WS_POPUP: u32 = 0x8000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const CS_DROPSHADOW: u32 = 0x0002_0000;
const ES_CENTER: u32 = 0x0001;
const ES_AUTOHSCROLL: u32 = 0x0080;
const ES_NOHIDESEL: u32 = 0x0100;
const ES_NUMBER: u32 = 0x2000;
const SW_SHOW: i32 = 5;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const HTCLIENT: usize = 1;
const HTCAPTION: isize = 2;
const GWLP_USERDATA: i32 = -21;
const TME_LEAVE: u32 = 0x0000_0002;
const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
const OFN_HIDEREADONLY: u32 = 0x0000_0004;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
const OFN_EXPLORER: u32 = 0x0008_0000;

// Palette (same as the main window), plus success green and error red.
const C_TEXT: u32 = 0xFFF3F3F3;
const C_SOFT: u32 = 0xFFB5B5B5;
const C_FAINT: u32 = 0xFF6A6A6A;
const C_HINT: u32 = 0xFF666666;
const C_LINE: u32 = 0xFF262626;
const C_GOOD: u32 = 0xFF5AD98A;
const C_BAD: u32 = 0xFFF26B6B;
const C_HINT_BAD: u32 = 0xFFD98A8A;
const C_BTN: u32 = 0xFFF2F2F2;
const C_BTN_HOVER: u32 = 0xFFFFFFFF;
const C_BTN_DOWN: u32 = 0xFFD4D4D4;
/// Row highlight colour: the in-place editors blend into the selected row and
/// keep the same 10.5 px text size as the table, so editing stays clean.
const EDIT_BG: u32 = 0x0012_1212;
const EDIT_TEXT: u32 = 0x00F3_F3F3;

const PANEL_W: f32 = 440.0;

// ClientSettings table geometry (logical pixels).
const ROW_H: f32 = 25.0;
const VISIBLE_ROWS: usize = 10;
const TABLE_X: f32 = 16.0;
const TABLE_Y: f32 = 50.0;
const TABLE_W: f32 = 408.0;
const TABLE_H: f32 = 272.0;
const HEADER_H: f32 = 22.0;
const KEY_X: f32 = 30.0;
const KEY_MAX_W: f32 = 230.0;
const VALUE_X: f32 = 280.0;
const VALUE_MAX_W: f32 = 118.0;
const EDIT_KEY_X: f32 = 26.0;
const EDIT_KEY_W: f32 = 242.0;
const EDIT_VALUE_X: f32 = 274.0;
const EDIT_VALUE_W: f32 = 132.0;

// Cursors grid geometry: 17 variants, 9 per row.
const TILE: f32 = 42.0;
const TILE_GAP: f32 = 3.75;
const TILE_COLS: usize = 9;
const GRID_X: f32 = 16.0;
const GRID_Y: f32 = 158.0;
const GRID_PITCH_Y: f32 = 45.0;

// Fonts list geometry.
const FONT_LIST_Y: f32 = 54.0;
const FONT_ROW_H: f32 = 30.0;

// FPS presets: slider covers 30-240; 9999 is uncapped.
const FPS_SLIDER_MIN: u16 = 30;
const FPS_SLIDER_MAX: u16 = 240;
const FPS_PRESETS: [u16; 5] = [60, 120, 144, 240, payload::FPS_DEFAULT];
const SLIDER_X0: f32 = 24.0;
const SLIDER_X1: f32 = 416.0;

const NOTICE: &str = "Roblox is already optimized for peak performance. Do not add other boosters or flags.";

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    wnd_proc: Option<Wndproc>,
    cls_extra: i32,
    wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: *mut c_void,
    h_cursor: Hcursor,
    hbr_background: Hbrush,
    menu_name: *const u16,
    class_name: *const u16,
    h_icon_sm: *mut c_void,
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

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: Hwnd,
    h_instance: Hinstance,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: *mut c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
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
    fn BeginPaint(hWnd: Hwnd, lpPaint: *mut PaintStruct) -> *mut c_void;
    fn EndPaint(hWnd: Hwnd, lpPaint: *const PaintStruct) -> i32;
    fn LoadCursorW(hInstance: Hinstance, lpCursorName: *const u16) -> Hcursor;
    fn SetCursor(hCursor: Hcursor) -> Hcursor;
    fn TrackMouseEvent(lpEventTrack: *mut TrackMouse) -> i32;
    fn SetCapture(hWnd: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> i32;
    fn SendMessageW(hWnd: Hwnd, Msg: u32, wParam: usize, lParam: isize) -> isize;
    fn PostMessageW(hWnd: Hwnd, Msg: u32, wParam: usize, lParam: isize) -> i32;
    fn SetWindowPos(hWnd: Hwnd, hWndInsertAfter: Hwnd, X: i32, Y: i32, cx: i32, cy: i32, uFlags: u32) -> i32;
    fn SetWindowLongPtrW(hWnd: Hwnd, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: Hwnd, nIndex: i32) -> isize;
    fn ScreenToClient(hWnd: Hwnd, lpPoint: *mut Point) -> i32;
    fn SetForegroundWindow(hWnd: Hwnd) -> i32;
    fn EnableWindow(hWnd: Hwnd, bEnable: i32) -> i32;
    fn SetFocus(hWnd: Hwnd) -> Hwnd;
    fn SetWindowTextW(hWnd: Hwnd, lpString: *const u16) -> i32;
    fn GetWindowTextW(hWnd: Hwnd, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn GetWindowTextLengthW(hWnd: Hwnd) -> i32;
    fn GetWindowRect(hWnd: Hwnd, lpRect: *mut Rect) -> i32;
    fn SetTimer(hWnd: Hwnd, nIDEvent: usize, uElapse: u32, lpTimerFunc: *mut c_void) -> usize;
    fn KillTimer(hWnd: Hwnd, uIDEvent: usize) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> Hbrush;
    fn CreateFontW(height: i32, width: i32, escapement: i32, orientation: i32, weight: i32, italic: u32, underline: u32, strike_out: u32, char_set: u32, out_precision: u32, clip_precision: u32, quality: u32, pitch: u32, face: *const u16) -> Hfont;
    fn DeleteObject(h: *mut c_void) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn SetBkColor(hdc: *mut c_void, color: u32) -> u32;
    fn GetStockObject(i: i32) -> Hbrush;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
    fn GetSaveFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

// ---------- State and geometry ----------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Settings,
    Cursors,
    Fonts,
    Fps,
    App,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hot {
    None,
    Close,
    /// Bottom row buttons (the row no longer holds a Save button).
    B0,
    B1,
    B2,
    Add,
    Remove,
    Slider,
    Preset(usize),
    Row(usize),
    Tile(usize),
    Overlay,
}

#[derive(Clone, Copy)]
struct B {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl B {
    fn has(self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

fn bx(s: f32, x: f32, y: f32, w: f32, h: f32) -> B {
    B { x: x * s, y: y * s, w: w * s, h: h * s }
}

struct Panel {
    hwnd: Hwnd,
    kind: Kind,
    scale: f32,
    pw: i32,
    ph: i32,
    lw: f32,
    hot: Hot,
    pressed: Hot,
    down: bool,
    dragging: bool,
    tracking: bool,
    edit_a: Hwnd,
    edit_b: Hwnd,
    hfont: Hfont,
    edit_bg: Hbrush,
    arrow: Hcursor,
    hand: Hcursor,
    /// True while the code itself writes into an EDIT: EN_CHANGE is ignored.
    syncing: bool,
    status: String,
    tone: Tone,
    last_toast: Option<Toast>,
    // ClientSettings
    flags: Vec<Flag>,
    saved: Vec<Flag>,
    sel: Option<usize>,
    scroll: usize,
    edit_dirty: bool,
    // Fonts
    previews: Vec<Option<PrivateFont>>,
    // FPS cap
    value: u16,
    fps_pending: bool,
    // Miden summary
    sum_flags: String,
    sum_cursor: String,
    sum_font: String,
    sum_fps: String,
    sum_overlay: bool,
}

fn panel_height(kind: Kind) -> f32 {
    match kind {
        Kind::Settings => 412.0,
        Kind::Cursors => 324.0,
        Kind::Fonts => 492.0,
        Kind::Fps => 300.0,
        Kind::App => 296.0,
    }
}

fn panel_title(kind: Kind) -> &'static str {
    match kind {
        Kind::Settings => "Miden — ClientSettings",
        Kind::Cursors => "Miden — Cursors",
        Kind::Fonts => "Miden — Fonts",
        Kind::Fps => "Miden — FPS cap",
        Kind::App => "Miden — Settings",
    }
}

fn close_box(s: f32, lw: f32) -> B {
    bx(s, lw - 38.0, 6.0, 30.0, 30.0)
}

fn row_btn(s: f32, lw: f32, y: f32, which: u8) -> B {
    match which {
        0 => bx(s, 16.0, y, 128.0, 32.0),
        1 => bx(s, 152.0, y, 128.0, 32.0),
        _ => bx(s, 288.0, y, lw - 304.0, 32.0),
    }
}

fn add_box(s: f32) -> B {
    bx(s, 376.0, 52.0, 22.0, 18.0)
}

fn remove_box(s: f32) -> B {
    bx(s, 400.0, 52.0, 22.0, 18.0)
}

fn slider_box(s: f32) -> B {
    bx(s, 16.0, 142.0, 408.0, 36.0)
}

fn preset_box(s: f32, i: usize) -> B {
    let (x, w) = match i {
        0 => (16.0, 62.0),
        1 => (86.0, 66.0),
        2 => (160.0, 66.0),
        3 => (234.0, 66.0),
        _ => (308.0, 112.0),
    };
    bx(s, x, 190.0, w, 28.0)
}

fn tile_box(s: f32, i: usize) -> B {
    let col = (i % TILE_COLS) as f32;
    let row = (i / TILE_COLS) as f32;
    bx(s, GRID_X + col * (TILE + TILE_GAP), GRID_Y + row * GRID_PITCH_Y, TILE, TILE)
}

fn hit(panel: &Panel, x: f32, y: f32) -> Hot {
    let s = panel.scale;
    if close_box(s, panel.lw).has(x, y) {
        return Hot::Close;
    }
    let (lx, ly) = (x / s, y / s);
    match panel.kind {
        Kind::Settings => {
            for (i, hot) in [(0u8, Hot::B0), (1, Hot::B1), (2, Hot::B2)] {
                if row_btn(s, panel.lw, 338.0, i).has(x, y) {
                    return hot;
                }
            }
            if add_box(s).has(x, y) {
                return Hot::Add;
            }
            if remove_box(s).has(x, y) {
                return Hot::Remove;
            }
            if lx >= 20.0 && lx <= 406.0 && ly >= TABLE_Y + HEADER_H && ly < TABLE_Y + TABLE_H {
                let i = panel.scroll + ((ly - TABLE_Y - HEADER_H) / ROW_H) as usize;
                if i < panel.flags.len() {
                    return Hot::Row(i);
                }
            }
            Hot::None
        }
        Kind::Cursors => {
            for (i, hot) in [(0u8, Hot::B0), (1, Hot::B1), (2, Hot::B2)] {
                if row_btn(s, panel.lw, 255.0, i).has(x, y) {
                    return hot;
                }
            }
            for i in 0..payload::CURSOR_VARIANTS.len() {
                if tile_box(s, i).has(x, y) {
                    return Hot::Tile(i);
                }
            }
            Hot::None
        }
        Kind::Fonts => {
            if bx(s, 16.0, 426.0, 110.0, 32.0).has(x, y) {
                return Hot::B0;
            }
            if lx >= 12.0 && lx <= panel.lw - 12.0 && ly >= FONT_LIST_Y && ly < FONT_LIST_Y + FONT_ROW_H * payload::FONTS.len() as f32 {
                let i = ((ly - FONT_LIST_Y) / FONT_ROW_H) as usize;
                if i < payload::FONTS.len() {
                    return Hot::Row(i);
                }
            }
            Hot::None
        }
        Kind::Fps => {
            if bx(s, 16.0, 234.0, 110.0, 32.0).has(x, y) {
                return Hot::B0;
            }
            if slider_box(s).has(x, y) {
                return Hot::Slider;
            }
            for i in 0..FPS_PRESETS.len() {
                if preset_box(s, i).has(x, y) {
                    return Hot::Preset(i);
                }
            }
            Hot::None
        }
        Kind::App => {
            for (b, hot) in [(row_btn(s, panel.lw, 230.0, 0), Hot::B0), (row_btn(s, panel.lw, 230.0, 1), Hot::B1), (row_btn(s, panel.lw, 230.0, 2), Hot::B2)] {
                if b.has(x, y) {
                    return hot;
                }
            }
            if lx >= 14.0 && lx <= panel.lw - 14.0 && ly >= 166.0 && ly <= 194.0 {
                return Hot::Overlay;
            }
            Hot::None
        }
    }
}

// ---------- Native EDIT helpers ----------

fn edit_text(edit: Hwnd) -> String {
    if edit.is_null() {
        return String::new();
    }
    unsafe {
        let len = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let read = GetWindowTextW(edit, buf.as_mut_ptr(), (len + 1) as i32).max(0) as usize;
        buf.truncate(read);
        String::from_utf16_lossy(&buf)
    }
}

fn set_edit_text(edit: Hwnd, text: &str) {
    if edit.is_null() {
        return;
    }
    let units = wide(text);
    unsafe {
        SetWindowTextW(edit, units.as_ptr());
    }
}

/// Set the text only when it differs: writing the same text again would move
/// the caret to the start of a field the user is still typing in.
fn set_edit_text_if_changed(edit: Hwnd, text: &str) {
    if edit.is_null() || edit_text(edit) == text {
        return;
    }
    set_edit_text(edit, text);
}

// ---------- File dialogs ----------

#[derive(Clone, Copy)]
enum FileKind {
    SettingsImport,
    SettingsExport,
    CursorImport,
    CursorExport,
    BundleImport,
    BundleExport,
}

fn pick_file(owner: Hwnd, kind: FileKind) -> Option<String> {
    let (label, pattern, title, ext, save, name) = match kind {
        FileKind::SettingsImport => ("JSON files (*.json)", "*.json", "Import ClientSettings", "json", false, ""),
        FileKind::SettingsExport => ("JSON files (*.json)", "*.json", "Export ClientSettings", "json", true, "ClientAppSettings.json"),
        FileKind::CursorImport => ("PNG image (*.png)", "*.png", "Import cursor", "png", false, ""),
        FileKind::CursorExport => ("PNG image (*.png)", "*.png", "Export cursor", "png", true, "Cursor.png"),
        FileKind::BundleImport => ("Miden settings (*.json)", "*.json", "Import Miden settings", "json", false, ""),
        FileKind::BundleExport => ("Miden settings (*.json)", "*.json", "Export Miden settings", "json", true, "Miden Settings.json"),
    };
    let mut filter: Vec<u16> = label.encode_utf16().collect();
    filter.push(0);
    filter.extend(pattern.encode_utf16());
    filter.extend([0, 0]);
    let title_w = wide(title);
    let ext_w = wide(ext);
    let mut file = [0u16; 1024];
    for (i, c) in name.encode_utf16().enumerate() {
        if i + 1 < file.len() {
            file[i] = c;
        }
    }
    let mut ofn: OpenFileNameW = unsafe { std::mem::zeroed() };
    ofn.l_struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
    ofn.hwnd_owner = owner;
    ofn.lpstr_filter = filter.as_ptr();
    ofn.n_filter_index = 1;
    ofn.lpstr_file = file.as_mut_ptr();
    ofn.n_max_file = file.len() as u32;
    ofn.lpstr_title = title_w.as_ptr();
    ofn.lpstr_def_ext = ext_w.as_ptr();
    ofn.flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
    let ok = unsafe { if save { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) } };
    if ok == 0 {
        return None;
    }
    let end = file.iter().position(|&c| c == 0).unwrap_or(0);
    if end == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&file[..end]))
}

// ---------- Shared panel helpers ----------

fn say(panel: &mut Panel, msg: &str, tone: Tone) {
    say_parts(panel, &[msg], tone);
}

fn say_parts(panel: &mut Panel, parts: &[&str], tone: Tone) {
    panel.status.clear();
    for part in parts {
        panel.status.push_str(part);
    }
    panel.tone = tone;
    invalidate(panel.hwnd);
}

fn arm_save(panel: &Panel) {
    unsafe {
        SetTimer(panel.hwnd, SAVE_TIMER, SAVE_MS, ptr::null_mut());
    }
}

fn disarm_save(panel: &Panel) {
    unsafe {
        KillTimer(panel.hwnd, SAVE_TIMER);
    }
}

fn apply_payload_to(backup: &Option<String>) -> Result<miden_core::harden::Status, String> {
    ops::apply_payload(backup.as_deref().map(Path::new))
}

fn exe_backup() -> Option<String> {
    ops::exe_backup_dir().map(|p| p.to_string_lossy().into_owned())
}

fn flag_label(n: usize) -> String {
    if n == 1 {
        "1 flag".to_string()
    } else {
        format!("{n} flags")
    }
}

fn tone_color(tone: Tone) -> u32 {
    match tone {
        Tone::Neutral => 0xFF9A9A9A,
        Tone::Good => C_GOOD,
        Tone::Bad => C_BAD,
    }
}

fn png_dims(bytes: &[u8]) -> (f32, f32) {
    if bytes.len() >= 24 && bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if w > 0 && h > 0 {
            return (w as f32, h as f32);
        }
    }
    (1.0, 1.0)
}

/// Fit a PNG inside a logical box, centered, keeping its aspect ratio.
fn draw_fit_png(p: &Painter, bytes: &[u8], x: f32, y: f32, w: f32, h: f32) -> bool {
    let s = p.scale;
    let (iw, ih) = png_dims(bytes);
    let k = (w / iw).min(h / ih);
    let dw = iw * k;
    let dh = ih * k;
    p.draw_png(bytes, (x + (w - dw) / 2.0) * s, (y + (h - dh) / 2.0) * s, dw * s, dh * s)
}

fn fit_text(p: &Painter, text: &str, weight: Weight, size: f32, max_logical: f32) -> String {
    if p.measure(text, weight, size) <= max_logical * p.scale {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.len() > 1 {
        chars.pop();
        let mut candidate: String = chars.iter().collect();
        candidate.push('…');
        if p.measure(&candidate, weight, size) <= max_logical * p.scale {
            return candidate;
        }
    }
    "…".to_string()
}

// ---------- ClientSettings actions ----------

fn hide_settings_edits(panel: &mut Panel) {
    unsafe {
        if !panel.edit_a.is_null() {
            ShowWindow(panel.edit_a, 0);
        }
        if !panel.edit_b.is_null() {
            ShowWindow(panel.edit_b, 0);
        }
    }
}

/// Place the two EDIT controls on the selected row, or hide them when the
/// row is not visible.
fn sync_settings_edits(panel: &mut Panel) {
    if panel.kind != Kind::Settings {
        return;
    }
    let Some(i) = panel.sel else {
        hide_settings_edits(panel);
        return;
    };
    if i >= panel.flags.len() || i < panel.scroll || i - panel.scroll >= VISIBLE_ROWS {
        hide_settings_edits(panel);
        return;
    }
    let s = panel.scale;
    let k = (i - panel.scroll) as f32;
    let y = ((TABLE_Y + HEADER_H + k * ROW_H + 2.0) * s) as i32;
    panel.syncing = true;
    set_edit_text_if_changed(panel.edit_a, &panel.flags[i].key);
    set_edit_text_if_changed(panel.edit_b, &panel.flags[i].value.text());
    panel.syncing = false;
    panel.edit_dirty = false;
    unsafe {
        SetWindowPos(panel.edit_a, ptr::null_mut(), (EDIT_KEY_X * s) as i32, y, (EDIT_KEY_W * s) as i32, (21.0 * s) as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        SetWindowPos(panel.edit_b, ptr::null_mut(), (EDIT_VALUE_X * s) as i32, y, (EDIT_VALUE_W * s) as i32, (21.0 * s) as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

fn ensure_visible(panel: &mut Panel, idx: usize) {
    if idx < panel.scroll {
        panel.scroll = idx;
    } else if idx >= panel.scroll + VISIBLE_ROWS {
        panel.scroll = idx + 1 - VISIBLE_ROWS;
    }
    let max_scroll = panel.flags.len().saturating_sub(VISIBLE_ROWS);
    if panel.scroll > max_scroll {
        panel.scroll = max_scroll;
    }
}

/// Merge the text in the two EDIT controls into the selected flag. Sorts the
/// table afterwards and keeps the edited flag selected. Ok(true) when a
/// changed edit was merged, Ok(false) when nothing changed, Err when the name
/// is empty or a duplicate (the reason is shown).
fn apply_settings_edits(panel: &mut Panel) -> Result<bool, ()> {
    if panel.kind != Kind::Settings {
        return Ok(false);
    }
    let Some(i) = panel.sel else {
        panel.edit_dirty = false;
        return Ok(false);
    };
    if i >= panel.flags.len() {
        panel.sel = None;
        panel.edit_dirty = false;
        hide_settings_edits(panel);
        return Ok(false);
    }
    if !panel.edit_dirty {
        return Ok(false);
    }
    let key = edit_text(panel.edit_a).trim().to_string();
    let value = edit_text(panel.edit_b);
    if key.is_empty() {
        say(panel, "Flag name can't be empty.", Tone::Bad);
        panel.syncing = true;
        set_edit_text(panel.edit_a, &panel.flags[i].key);
        panel.syncing = false;
        return Err(());
    }
    if panel.flags.iter().enumerate().any(|(j, f)| j != i && f.key.eq_ignore_ascii_case(&key)) {
        // Keep the typed value, put the old name back, and stay in edit mode.
        panel.flags[i].value = Value::Text(value);
        say(panel, &format!("Duplicate flag: {key}"), Tone::Bad);
        panel.syncing = true;
        set_edit_text(panel.edit_a, &panel.flags[i].key);
        panel.syncing = false;
        return Err(());
    }
    let same = panel.flags[i].key == key && panel.flags[i].value.text() == value;
    panel.flags[i].key = key.clone();
    panel.flags[i].value = Value::Text(value);
    payload::sort_flags(&mut panel.flags);
    panel.sel = panel.flags.iter().position(|f| f.key == key);
    if let Some(idx) = panel.sel {
        ensure_visible(panel, idx);
    }
    panel.edit_dirty = false;
    Ok(!same)
}

/// Write the table, apply it to Roblox and lock it in. No Save button: every
/// edit lands here by itself.
fn settings_save_now(panel: &mut Panel) {
    let sel_key = panel.sel.and_then(|i| panel.flags.get(i).map(|f| f.key.clone()));
    match payload::save_flags(&panel.flags) {
        Ok(()) => {
            panel.saved = payload::effective_flags();
            panel.flags = panel.saved.clone();
            panel.sel = sel_key.and_then(|k| panel.flags.iter().position(|f| f.key == k));
            panel.scroll = panel.scroll.min(panel.flags.len().saturating_sub(VISIBLE_ROWS));
            sync_settings_edits(panel);
            let backup = exe_backup();
            match apply_payload_to(&backup) {
                Ok(_) => {
                    panel.last_toast = None;
                    say(panel, "Saved and applied.", Tone::Good);
                }
                Err(e) => {
                    panel.last_toast = None;
                    say_parts(panel, &["Saved. Not applied: ", &e], Tone::Bad);
                }
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not saved: ", e], Tone::Bad);
        }
    }
}

/// Flush a pending edit and save when the table differs from the saved one.
fn settings_commit(panel: &mut Panel) -> bool {
    if panel.kind != Kind::Settings {
        return false;
    }
    disarm_save(panel);
    match apply_settings_edits(panel) {
        Ok(_) => {}
        Err(()) => return false,
    }
    if panel.flags != panel.saved {
        settings_save_now(panel);
        true
    } else {
        false
    }
}

fn select_row(panel: &mut Panel, row: usize, x_phys: f32) {
    if row >= panel.flags.len() {
        return;
    }
    let value_side = x_phys > VALUE_X * panel.scale;
    if panel.sel == Some(row) {
        unsafe {
            SetFocus(if value_side { panel.edit_b } else { panel.edit_a });
        }
        return;
    }
    let clicked_key = panel.flags[row].key.clone();
    if apply_settings_edits(panel) == Err(()) {
        return;
    }
    if panel.flags != panel.saved {
        settings_save_now(panel);
    }
    panel.sel = panel.flags.iter().position(|f| f.key == clicked_key);
    sync_settings_edits(panel);
    if panel.sel.is_some() {
        unsafe {
            SetFocus(if value_side { panel.edit_b } else { panel.edit_a });
        }
    }
    invalidate(panel.hwnd);
}

fn add_flag(panel: &mut Panel) {
    disarm_save(panel);
    if apply_settings_edits(panel) == Err(()) {
        return;
    }
    let mut n = 1usize;
    let key = loop {
        let k = if n == 1 { "NewFlag".to_string() } else { format!("NewFlag{n}") };
        if !panel.flags.iter().any(|f| f.key.eq_ignore_ascii_case(&k)) {
            break k;
        }
        n += 1;
    };
    panel.flags.push(Flag { key: key.clone(), value: Value::Text("True".to_string()) });
    payload::sort_flags(&mut panel.flags);
    let idx = panel.flags.iter().position(|f| f.key == key).unwrap_or(0);
    panel.sel = Some(idx);
    ensure_visible(panel, idx);
    sync_settings_edits(panel);
    settings_save_now(panel);
    // Keep the new flag selected after the save re-sorts the table.
    if let Some(i) = panel.flags.iter().position(|f| f.key == key) {
        panel.sel = Some(i);
        ensure_visible(panel, i);
        sync_settings_edits(panel);
    }
    unsafe {
        SetFocus(panel.edit_a);
        SendMessageW(panel.edit_a, EM_SETSEL, 0, -1);
    }
}

fn remove_flag(panel: &mut Panel) {
    disarm_save(panel);
    if apply_settings_edits(panel) == Err(()) {
        return;
    }
    let Some(i) = panel.sel else {
        panel.last_toast = None;
        say(panel, "Select a row to remove.", Tone::Neutral);
        return;
    };
    if i >= panel.flags.len() {
        return;
    }
    panel.flags.remove(i);
    panel.sel = None;
    panel.edit_dirty = false;
    hide_settings_edits(panel);
    ensure_visible(panel, panel.scroll);
    settings_save_now(panel);
}

fn settings_reset(panel: &mut Panel) {
    disarm_save(panel);
    match payload::reset_settings() {
        Ok(()) => {
            panel.flags = payload::default_flags();
            panel.saved = panel.flags.clone();
            panel.sel = None;
            panel.scroll = 0;
            panel.edit_dirty = false;
            hide_settings_edits(panel);
            let backup = exe_backup();
            match apply_payload_to(&backup) {
                Ok(_) => {
                    panel.last_toast = Some(Toast::temp("Default ClientSettings restored and locked in.", Tone::Good));
                    say(panel, "Default profile restored, applied and locked.", Tone::Good);
                }
                Err(e) => {
                    panel.last_toast = None;
                    say_parts(panel, &["Reset. Not applied: ", &e], Tone::Bad);
                }
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not reset: ", e], Tone::Bad);
        }
    }
}

fn settings_import(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::SettingsImport) else { return };
    let Ok(text) = fs::read_to_string(&path) else {
        say(panel, "Could not read the file.", Tone::Bad);
        return;
    };
    match payload::parse_flags(&text) {
        Ok(flags) => {
            let n = flags.len();
            disarm_save(panel);
            panel.last_toast = None;
            panel.flags = flags;
            panel.sel = None;
            panel.scroll = 0;
            panel.edit_dirty = false;
            hide_settings_edits(panel);
            settings_save_now(panel);
            if panel.tone == Tone::Good {
                say(panel, &format!("Imported {} · applied and locked.", flag_label(n)), Tone::Good);
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not imported: ", e, "."], Tone::Bad);
        }
    }
}

fn settings_export(panel: &mut Panel) {
    // A pending edit is saved and applied first, then the table is exported.
    let _ = settings_commit(panel);
    let Some(path) = pick_file(panel.hwnd, FileKind::SettingsExport) else { return };
    let text = payload::flags_text(&panel.flags);
    match fs::write(&path, text.as_bytes()) {
        Ok(()) => say(panel, &format!("Exported {} · sorted JSON.", flag_label(panel.flags.len())), Tone::Good),
        Err(_) => say(panel, "Could not write the file.", Tone::Bad),
    }
}

// ---------- Cursors actions ----------

fn cursor_active() -> Vec<u8> {
    if let Some(png) = payload::saved_cursor() {
        return png;
    }
    payload::bundled_cursor(payload::CURSOR_SLOTS[0]).map(|b| b.to_vec()).unwrap_or_default()
}

fn cursor_name() -> String {
    let index = payload::cursor_variant_index();
    match payload::CURSOR_VARIANTS.get(index) {
        Some((name, _)) => (*name).to_string(),
        None => "Custom PNG".to_string(),
    }
}

/// Pick a bundled cursor variant: the click saves, applies and locks it.
fn cursor_pick(panel: &mut Panel, index: usize) {
    let Some(&(name, _)) = payload::CURSOR_VARIANTS.get(index) else { return };
    if payload::cursor_variant_index() == index {
        panel.last_toast = None;
        invalidate(panel.hwnd);
        return;
    }
    let previous = payload::saved_cursor();
    let backup = exe_backup();
    let result: Result<(), String> = (|| {
        payload::select_cursor_variant(index).map_err(|e| e.to_string())?;
        match apply_payload_to(&backup) {
            Ok(_) => Ok(()),
            Err(e) => {
                let _ = payload::restore_cursor(previous.as_deref());
                Err(e)
            }
        }
    })();
    match result {
        Ok(()) => {
            panel.last_toast = Some(Toast::temp(&format!("Cursor set to {name}."), Tone::Good));
            say(panel, &format!("{name} · applied and locked."), Tone::Good);
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not applied: ", &e], Tone::Bad);
        }
    }
}

fn cursor_import(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::CursorImport) else { return };
    let data = match fs::read(&path) {
        Ok(d) => d,
        Err(_) => {
            say(panel, "Could not read the file.", Tone::Bad);
            return;
        }
    };
    if data.len() as u64 > payload::MAX_CURSOR_BYTES {
        say(panel, "PNG is larger than 2 MB.", Tone::Bad);
        return;
    }
    if !payload::is_png(&data) {
        say(panel, "Not a valid PNG image.", Tone::Bad);
        return;
    }
    let previous = payload::saved_cursor();
    let backup = exe_backup();
    let result: Result<(), String> = (|| {
        payload::save_cursor(&data).map_err(|e| e.to_string())?;
        match apply_payload_to(&backup) {
            Ok(_) => Ok(()),
            Err(e) => {
                let _ = payload::restore_cursor(previous.as_deref());
                Err(e)
            }
        }
    })();
    match result {
        Ok(()) => {
            panel.last_toast = Some(Toast::temp("Custom cursor applied and locked in.", Tone::Good));
            say(panel, "Custom PNG · applied and locked.", Tone::Good);
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not applied: ", &e], Tone::Bad);
        }
    }
}

fn cursor_export(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::CursorExport) else { return };
    let bytes = cursor_active();
    match fs::write(&path, &bytes) {
        Ok(()) => say(panel, "Exported the active cursor.", Tone::Good),
        Err(_) => say(panel, "Could not write the file.", Tone::Bad),
    }
}

fn cursor_reset(panel: &mut Panel) {
    let had = payload::saved_cursor().is_some();
    let previous = payload::saved_cursor();
    let backup = exe_backup();
    panel.last_toast = None;
    let result: Result<(), String> = (|| {
        payload::restore_cursor(None).map_err(|e| e.to_string())?;
        match apply_payload_to(&backup) {
            Ok(_) => Ok(()),
            Err(e) => {
                let _ = payload::restore_cursor(previous.as_deref());
                Err(e)
            }
        }
    })();
    match result {
        Ok(()) if had => {
            panel.last_toast = Some(Toast::temp("Miden Aura cursor restored.", Tone::Good));
            say(panel, "Miden Aura · applied and locked.", Tone::Good);
        }
        Ok(()) => {
            say(panel, "Miden Aura is already active.", Tone::Neutral);
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not reset: ", &e], Tone::Bad);
        }
    }
}

// ---------- Fonts actions ----------

/// Load every font preview from memory into private GDI+ collections.
fn load_font_previews() -> Vec<Option<PrivateFont>> {
    let install = miden_core::discover::find_latest();
    let backup = ops::exe_backup_dir();
    payload::FONTS
        .iter()
        .map(|choice| {
            let bytes = payload::font_preview_bytes(choice.name, install.as_ref(), backup.as_deref())?;
            PrivateFont::load(bytes)
        })
        .collect()
}

/// Pick a Roblox UI font: the click saves, applies and locks it.
fn fonts_select(panel: &mut Panel, index: usize) {
    let Some(choice) = payload::FONTS.get(index) else { return };
    let name = choice.name;
    let previous = payload::app_font();
    if previous == name {
        panel.last_toast = None;
        invalidate(panel.hwnd);
        return;
    }
    if let Err(e) = payload::set_app_font(name) {
        panel.last_toast = None;
        say_parts(panel, &["Not saved: ", e], Tone::Bad);
        return;
    }
    let backup = exe_backup();
    match apply_payload_to(&backup) {
        Ok(_) => {
            panel.last_toast = Some(Toast::temp(&format!("Roblox font set to {name}."), Tone::Good));
            say(panel, &format!("{name} · applied and locked."), Tone::Good);
        }
        Err(e) => {
            let _ = payload::set_app_font(&previous);
            let _ = apply_payload_to(&backup);
            panel.last_toast = None;
            say_parts(panel, &["Not applied: ", &e], Tone::Bad);
        }
    }
}

fn fonts_reset(panel: &mut Panel) {
    let previous = payload::app_font();
    if previous == payload::FONT_DEFAULT {
        panel.last_toast = None;
        say(panel, "Minimal is already active.", Tone::Neutral);
        return;
    }
    if let Err(e) = payload::set_app_font(payload::FONT_DEFAULT) {
        panel.last_toast = None;
        say_parts(panel, &["Not saved: ", e], Tone::Bad);
        return;
    }
    let backup = exe_backup();
    match apply_payload_to(&backup) {
        Ok(_) => {
            panel.last_toast = Some(Toast::temp("Roblox font reset to Minimal.", Tone::Good));
            say(panel, "Minimal · applied and locked.", Tone::Good);
        }
        Err(e) => {
            let _ = payload::set_app_font(&previous);
            let _ = apply_payload_to(&backup);
            panel.last_toast = None;
            say_parts(panel, &["Not reset: ", &e], Tone::Bad);
        }
    }
}

// ---------- FPS cap actions ----------

fn fps_value_label(v: u16) -> String {
    if v == payload::FPS_DEFAULT {
        "9999 (uncapped)".to_string()
    } else {
        format!("{v}")
    }
}

fn fps_state(v: u16) -> &'static str {
    if v == payload::FPS_DEFAULT {
        "Uncapped"
    } else if v > FPS_SLIDER_MAX {
        "Custom cap"
    } else {
        "Capped"
    }
}

fn fps_set_value(panel: &mut Panel, v: u16) {
    panel.value = v;
    panel.fps_pending = false;
    disarm_save(panel);
    panel.syncing = true;
    set_edit_text(panel.edit_a, &v.to_string());
    panel.syncing = false;
    panel.last_toast = None;
    invalidate(panel.hwnd);
}

fn slider_ratio(v: u16) -> f32 {
    if v >= FPS_SLIDER_MAX {
        1.0
    } else if v <= FPS_SLIDER_MIN {
        0.0
    } else {
        (v - FPS_SLIDER_MIN) as f32 / (FPS_SLIDER_MAX - FPS_SLIDER_MIN) as f32
    }
}

fn fps_slider_to(panel: &mut Panel, x_phys: f32) {
    let lx = (x_phys / panel.scale).clamp(SLIDER_X0, SLIDER_X1);
    let t = (lx - SLIDER_X0) / (SLIDER_X1 - SLIDER_X0);
    let v = FPS_SLIDER_MIN + (t * (FPS_SLIDER_MAX - FPS_SLIDER_MIN) as f32).round() as u16;
    fps_set_value(panel, v.clamp(FPS_SLIDER_MIN, FPS_SLIDER_MAX));
}

fn fps_apply(panel: &mut Panel, reset: bool) {
    panel.fps_pending = false;
    disarm_save(panel);
    let v = panel.value;
    if let Err(e) = payload::set_app_fps(v) {
        panel.last_toast = None;
        say_parts(panel, &["Not saved: ", e], Tone::Bad);
        return;
    }
    let label = fps_value_label(v);
    match fps::apply() {
        fps::Outcome::Applied | fps::Outcome::Already => {
            let toast = if reset { format!("FPS cap reset to {label}.") } else { format!("FPS cap set to {label}.") };
            let line = if reset { format!("Reset · Roblox FPS cap set to {label}.") } else { format!("Roblox FPS cap set to {label}.") };
            panel.last_toast = Some(Toast::temp(&toast, Tone::Good));
            say(panel, &line, Tone::Good);
        }
        fps::Outcome::NoFile => {
            panel.last_toast = Some(Toast::temp(&format!("FPS cap saved · {label}."), Tone::Good));
            say(panel, "Applied after Roblox's first run.", Tone::Neutral);
        }
        fps::Outcome::RobloxRunning => {
            panel.last_toast = Some(Toast::temp("FPS cap saved · restart Roblox to apply.", Tone::Good));
            say(panel, "Restart Roblox to apply it.", Tone::Neutral);
        }
        fps::Outcome::Failed => {
            panel.last_toast = None;
            say(panel, "Roblox's settings file could not be written.", Tone::Bad);
        }
    }
    invalidate(panel.hwnd);
}

/// Enter or close: apply the typed value, or put the last good value back.
fn fps_from_text(panel: &mut Panel) {
    let text = edit_text(panel.edit_a);
    match text.trim().parse::<u16>() {
        Ok(v) if (payload::FPS_MIN..=payload::FPS_MAX).contains(&v) => {
            panel.value = v;
            fps_apply(panel, false);
        }
        _ => {
            disarm_save(panel);
            panel.fps_pending = false;
            panel.syncing = true;
            set_edit_text(panel.edit_a, &panel.value.to_string());
            panel.syncing = false;
            panel.last_toast = None;
            say(panel, "Enter a number from 10 to 9999.", Tone::Bad);
        }
    }
}

fn fps_reset(panel: &mut Panel) {
    panel.value = payload::FPS_DEFAULT;
    panel.fps_pending = false;
    disarm_save(panel);
    panel.syncing = true;
    set_edit_text(panel.edit_a, &payload::FPS_DEFAULT.to_string());
    panel.syncing = false;
    fps_apply(panel, true);
}

// ---------- Miden settings actions ----------

fn refresh_summary(panel: &mut Panel) {
    let n = payload::effective_flags().len();
    panel.sum_flags = if payload::settings_custom() { format!("Custom · {}", flag_label(n)) } else { format!("Default · {}", flag_label(n)) };
    panel.sum_cursor = cursor_name();
    panel.sum_font = payload::app_font();
    let v = payload::app_fps();
    panel.sum_fps = if v == payload::FPS_DEFAULT { "9999 · Uncapped".to_string() } else { format!("{v} FPS") };
    panel.sum_overlay = payload::app_overlay();
}

fn app_export(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::BundleExport) else { return };
    let text = payload::export_bundle();
    match fs::write(&path, text.as_bytes()) {
        Ok(()) => {
            panel.last_toast = None;
            say(panel, "Exported · ClientSettings, cursor, font and FPS cap in one file.", Tone::Good);
        }
        Err(_) => say(panel, "Could not write the file.", Tone::Bad),
    }
}

fn app_import(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::BundleImport) else { return };
    let Ok(text) = fs::read_to_string(&path) else {
        say(panel, "Could not read the file.", Tone::Bad);
        return;
    };
    match payload::import_bundle(&text) {
        Ok(bundle) => {
            let mut bits: Vec<String> = Vec::new();
            match &bundle.flags {
                FlagsPart::Custom(flags) => bits.push(format!("ClientSettings ({})", flag_label(flags.len()))),
                FlagsPart::Default => bits.push("default ClientSettings".to_string()),
                FlagsPart::Keep => {}
            }
            match &bundle.cursor {
                CursorPart::Png(_) => bits.push("cursor".to_string()),
                CursorPart::Bundled => bits.push("bundled cursors".to_string()),
                CursorPart::Keep => {}
            }
            match &bundle.font {
                FontPart::Named(name) => bits.push(format!("font {name}")),
                FontPart::Default => bits.push("default font".to_string()),
                FontPart::Keep => {}
            }
            if let Some(v) = bundle.fps {
                bits.push(format!("FPS cap {}", fps_value_label(v)));
            }
            if let Some(on) = bundle.overlay {
                bits.push(if on { "metric overlay on".to_string() } else { "metric overlay off".to_string() });
            }
            refresh_summary(panel);
            let backup = exe_backup();
            let applied = apply_payload_to(&backup);
            let fps_out = fps::apply();
            match applied {
                Ok(_) => {
                    if fps_out == fps::Outcome::RobloxRunning {
                        let msg = format!("Imported {} · restart Roblox to apply the FPS cap.", bits.join(", "));
                        panel.last_toast = Some(Toast::temp("Settings imported · restart Roblox for FPS.", Tone::Good));
                        say(panel, &msg, Tone::Good);
                    } else {
                        let msg = format!("Imported {} · applied and locked.", bits.join(", "));
                        panel.last_toast = Some(Toast::temp("Settings imported and applied.", Tone::Good));
                        say(panel, &msg, Tone::Good);
                    }
                }
                Err(e) => {
                    panel.last_toast = None;
                    say_parts(panel, &["Imported. Not applied: ", &e], Tone::Bad);
                }
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not imported: ", e, "."], Tone::Bad);
        }
    }
}

fn app_reset(panel: &mut Panel) {
    match payload::reset_all() {
        Ok(()) => {
            refresh_summary(panel);
            let backup = exe_backup();
            let applied = apply_payload_to(&backup);
            let fps_out = fps::apply();
            match applied {
                Ok(_) if fps_out == fps::Outcome::RobloxRunning => {
                    panel.last_toast = Some(Toast::temp("All settings reset · restart Roblox for FPS.", Tone::Good));
                    say(panel, "Reset · defaults restored, FPS 9999 · restart Roblox to apply it.", Tone::Good);
                }
                Ok(_) => {
                    panel.last_toast = Some(Toast::temp("All settings reset to defaults.", Tone::Good));
                    say(panel, "Reset · default ClientSettings, Miden Aura cursor, Minimal font, FPS 9999.", Tone::Good);
                }
                Err(e) => {
                    panel.last_toast = None;
                    say_parts(panel, &["Reset. Not applied: ", &e], Tone::Bad);
                }
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not reset: ", e], Tone::Bad);
        }
    }
}

// ---------- Activation ----------

fn activate(panel: &mut Panel, hot: Hot, x_phys: f32) {
    if hot == Hot::Close {
        unsafe {
            PostMessageW(panel.hwnd, WM_CLOSE, 0, 0);
        }
        return;
    }
    match panel.kind {
        Kind::Settings => match hot {
            Hot::B0 => settings_import(panel),
            Hot::B1 => settings_export(panel),
            Hot::B2 => settings_reset(panel),
            Hot::Add => add_flag(panel),
            Hot::Remove => remove_flag(panel),
            Hot::Row(i) => select_row(panel, i, x_phys),
            _ => {}
        },
        Kind::Cursors => match hot {
            Hot::B0 => cursor_import(panel),
            Hot::B1 => cursor_export(panel),
            Hot::B2 => cursor_reset(panel),
            Hot::Tile(i) => cursor_pick(panel, i),
            _ => {}
        },
        Kind::Fonts => match hot {
            Hot::B0 => fonts_reset(panel),
            Hot::Row(i) => fonts_select(panel, i),
            _ => {}
        },
        Kind::Fps => match hot {
            Hot::B0 => fps_reset(panel),
            Hot::Preset(i) => {
                if let Some(&v) = FPS_PRESETS.get(i) {
                    if panel.value != v || payload::app_fps() != v {
                        fps_set_value(panel, v);
                        fps_apply(panel, false);
                    }
                }
            }
            _ => {}
        },
        Kind::App => match hot {
            Hot::B0 => app_export(panel),
            Hot::B1 => app_import(panel),
            Hot::B2 => app_reset(panel),
            Hot::Overlay => {
                let next = !panel.sum_overlay;
                match payload::set_app_overlay(next) {
                    Ok(()) => {
                        refresh_summary(panel);
                        if next {
                            say(panel, "Metric overlay on · shows over Roblox while you play.", Tone::Good);
                        } else {
                            say(panel, "Metric overlay off.", Tone::Good);
                        }
                    }
                    Err(e) => say(panel, e, Tone::Bad),
                }
            }
            _ => {}
        },
    }
}

// ---------- Painting ----------

fn draw_button(p: &Painter, panel: &Panel, hot: Hot, b: B, label: &str, primary: bool) {
    let active = panel.hot == hot;
    let down = panel.down && panel.pressed == hot;
    let (fill, line, color): (u32, u32, u32) = if primary {
        if down {
            (C_BTN_DOWN, 0, 0xFF0A0A0A)
        } else if active {
            (C_BTN_HOVER, 0, 0xFF0A0A0A)
        } else {
            (C_BTN, 0, 0xFF0A0A0A)
        }
    } else if down {
        (0xFF171717, 0xFF3C3C3C, 0xFFF2F2F2)
    } else if active {
        (0xFF101010, 0xFF383838, 0xFFF2F2F2)
    } else {
        (0, C_LINE, 0xFFC6C6C6)
    };
    if fill != 0 {
        p.fill_round(b.x, b.y, b.w, b.h, b.h / 2.0, fill);
    } else {
        p.stroke_round(b.x, b.y, b.w, b.h, b.h / 2.0, line, 1.0);
    }
    p.text(label, if primary { Weight::SemiLight } else { Weight::Regular }, 11.5, color, b.x, b.y, b.w, b.h, Align::Center);
}

/// Shared panel header: title, subtitle, right-hand info and the close button.
fn draw_header(p: &Painter, panel: &Panel, title: &str, subtitle: &str, info: &str, info_color: u32) {
    let s = p.scale;
    let lw = panel.lw;
    p.text(title, Weight::Light, 17.0, C_TEXT, 18.0 * s, 8.0 * s, 260.0 * s, 24.0 * s, Align::Left);
    p.text(subtitle, Weight::Regular, 9.5, C_FAINT, 18.0 * s, 32.0 * s, 270.0 * s, 13.0 * s, Align::Left);
    let info = fit_text(p, info, Weight::Regular, 9.5, 150.0);
    p.text(&info, Weight::Regular, 9.5, info_color, (lw - 262.0) * s, 32.0 * s, 244.0 * s, 13.0 * s, Align::Right);
    let cb = close_box(s, lw);
    let c_hot = panel.hot == Hot::Close;
    let ccx = cb.x + cb.w / 2.0;
    let ccy = cb.y + cb.h / 2.0;
    if c_hot {
        p.circle(ccx, ccy, 13.0 * s, 0xFF161616);
    }
    let ccol = if c_hot { 0xFFF2F2F2 } else { 0xFF8A8A8A };
    let d = 4.0 * s;
    p.line(ccx - d, ccy - d, ccx + d, ccy + d, ccol, 1.3 * s + 0.1);
    p.line(ccx - d, ccy + d, ccx + d, ccy - d, ccol, 1.3 * s + 0.1);
}

fn draw_status(p: &Painter, panel: &Panel, y: f32, hint: &str) {
    let s = p.scale;
    let x = 18.0;
    let w = panel.lw - 36.0;
    if panel.status.is_empty() {
        let hint = fit_text(p, hint, Weight::Regular, 9.5, w);
        p.text(&hint, Weight::Regular, 9.5, C_HINT, x * s, y * s, w * s, 12.5 * s, Align::Left);
        return;
    }
    let color = tone_color(panel.tone);
    let lines = wrap_two(&panel.status, (w / 4.9) as usize);
    for (i, line) in lines.iter().take(2).enumerate() {
        p.text(line, Weight::Regular, 9.5, color, x * s, y * s + i as f32 * 13.0 * s, w * s, 13.0 * s, Align::Left);
    }
}

fn draw_settings(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    let dirty = panel.edit_dirty || panel.flags != panel.saved;
    let profile = if dirty {
        "Saving…"
    } else if payload::flags_are_default(&panel.flags) {
        "Default"
    } else {
        "Custom"
    };
    let info = format!("{} · {}", flag_label(panel.flags.len()), profile);
    let info_color = if dirty { 0xFFA8A8A8 } else { C_FAINT };
    draw_header(p, panel, "ClientSettings", "ClientAppSettings.json", &info, info_color);

    // Table frame and column headers.
    p.stroke_round(TABLE_X * s, TABLE_Y * s, TABLE_W * s, TABLE_H * s, 8.0 * s, C_LINE, 1.0);
    let hy = TABLE_Y * s;
    p.text("FLAG", Weight::Light, 8.0, C_HINT, KEY_X * s, hy, 80.0 * s, HEADER_H * s, Align::Left);
    p.text("VALUE", Weight::Light, 8.0, C_HINT, VALUE_X * s, hy, 80.0 * s, HEADER_H * s, Align::Left);
    p.line((TABLE_X + 1.0) * s, (TABLE_Y + HEADER_H) * s, (TABLE_X + TABLE_W - 1.0) * s, (TABLE_Y + HEADER_H) * s, 0xFF1D1D1D, 1.0);

    // Add and remove buttons in the header.
    for (hot, b, plus) in [(Hot::Add, add_box(s), true), (Hot::Remove, remove_box(s), false)] {
        let active = panel.hot == hot;
        if active {
            p.fill_round(b.x, b.y, b.w, b.h, 5.0 * s, 0xFF161616);
        }
        let color = if active { 0xFFF2F2F2 } else { 0xFF8A8A8A };
        let cx = b.x + b.w / 2.0;
        let cy = b.y + b.h / 2.0;
        let r = 4.0 * s;
        p.line(cx - r, cy, cx + r, cy, color, 1.2 * s + 0.1);
        if plus {
            p.line(cx, cy - r, cx, cy + r, color, 1.2 * s + 0.1);
        }
    }

    // Rows.
    let row_top = TABLE_Y + HEADER_H;
    for k in 0..VISIBLE_ROWS {
        let i = panel.scroll + k;
        if i >= panel.flags.len() {
            break;
        }
        let y = (row_top + k as f32 * ROW_H) * s;
        if panel.sel == Some(i) {
            p.fill_round((TABLE_X + 4.0) * s, y + 1.0 * s, (TABLE_W - 8.0) * s, 23.0 * s, 5.0 * s, 0xFF121212);
        } else if panel.hot == Hot::Row(i) {
            p.fill_round((TABLE_X + 4.0) * s, y + 1.0 * s, (TABLE_W - 8.0) * s, 23.0 * s, 5.0 * s, 0xFF0B0B0B);
        }
        let selected = panel.sel == Some(i);
        let key = fit_text(p, &panel.flags[i].key, Weight::Regular, 10.5, KEY_MAX_W);
        p.text(&key, Weight::Regular, 10.5, if selected { C_TEXT } else { 0xFFDCDCDC }, KEY_X * s, y, KEY_MAX_W * s, ROW_H * s, Align::Left);
        let value = fit_text(p, &panel.flags[i].value.text(), Weight::Regular, 10.5, VALUE_MAX_W);
        p.text(&value, Weight::Regular, 10.5, if selected { 0xFFCFCFCF } else { 0xFFA6A6A6 }, VALUE_X * s, y, VALUE_MAX_W * s, ROW_H * s, Align::Left);
    }

    // Thin scrollbar when the list is longer than the table.
    if panel.flags.len() > VISIBLE_ROWS {
        let (x, h) = (412.0, 238.0);
        let track_top = (row_top + 4.0) as f32;
        p.fill_round(x * s, track_top * s, 2.5 * s, h * s, 1.25 * s, 0xFF1A1A1A);
        let total = panel.flags.len() as f32;
        let thumb_h = (h * VISIBLE_ROWS as f32 / total).max(22.0);
        let max_scroll = (panel.flags.len() - VISIBLE_ROWS) as f32;
        let t = if max_scroll > 0.0 { panel.scroll as f32 / max_scroll } else { 0.0 };
        let top = track_top + (h - thumb_h) * t;
        p.fill_round(x * s, top * s, 2.5 * s, thumb_h * s, 1.25 * s, 0xFF3E3E3E);
    }

    draw_button(p, panel, Hot::B0, row_btn(s, lw, 338.0, 0), "Import", false);
    draw_button(p, panel, Hot::B1, row_btn(s, lw, 338.0, 1), "Export", false);
    draw_button(p, panel, Hot::B2, row_btn(s, lw, 338.0, 2), "Reset", false);
    draw_status(p, panel, 382.0, "Click a flag to edit · changes save and apply by themselves · Esc closes");
}

fn draw_cursors(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    let active = cursor_active();
    let index = payload::cursor_variant_index();
    let name = cursor_name();
    let info = if index < payload::CURSOR_VARIANTS.len() {
        format!("{}/{}", index + 1, payload::CURSOR_VARIANTS.len())
    } else {
        "Custom".to_string()
    };
    draw_header(p, panel, "Cursors", "osuskinner-style set · click to apply", &info, C_FAINT);

    // One preview of the cursor that is in use.
    p.fill_round(16.0 * s, 56.0 * s, 92.0 * s, 92.0 * s, 12.0 * s, 0xFF0B0B0B);
    p.stroke_round(16.0 * s, 56.0 * s, 92.0 * s, 92.0 * s, 12.0 * s, 0xFF1F1F1F, 1.0);
    draw_fit_png(p, &active, 22.0, 62.0, 80.0, 80.0);

    let rx = 124.0;
    p.text("IN USE", Weight::Light, 8.0, C_HINT, rx * s, 62.0 * s, 120.0 * s, 11.0 * s, Align::Left);
    p.text(&name, Weight::SemiLight, 16.0, C_TEXT, rx * s, 75.0 * s, 290.0 * s, 22.0 * s, Align::Left);
    p.text("Replaces the 4 KeyboardMouse slots", Weight::Regular, 9.5, C_FAINT, rx * s, 102.0 * s, 290.0 * s, 13.0 * s, Align::Left);
    p.text("One PNG for arrow, drag, far and I-beam", Weight::Regular, 9.5, 0xFF525252, rx * s, 117.0 * s, 290.0 * s, 13.0 * s, Align::Left);

    // Variant grid: every bundled cursor, 9 per row.
    for (i, (_, png)) in payload::CURSOR_VARIANTS.iter().enumerate() {
        let b = tile_box(s, i);
        let selected = index == i;
        let hover = panel.hot == Hot::Tile(i);
        let down = panel.down && panel.pressed == Hot::Tile(i);
        let (fill, line): (u32, u32) = if down {
            (0xFF181818, 0xFF4A4A4A)
        } else if selected {
            (0xFF161616, 0xFFF2F2F2)
        } else if hover {
            (0xFF0E0E0E, 0xFF3A3A3A)
        } else {
            (0xFF0A0A0A, 0xFF222222)
        };
        p.fill_round(b.x, b.y, b.w, b.h, 9.0 * s, fill);
        p.stroke_round(b.x, b.y, b.w, b.h, 9.0 * s, line, 1.0);
        let pad = b.w / 2.0 - 16.0 * s;
        p.draw_png(png, b.x + pad, b.y + pad, 32.0 * s, 32.0 * s);
    }

    draw_button(p, panel, Hot::B0, row_btn(s, lw, 255.0, 0), "Import PNG", false);
    draw_button(p, panel, Hot::B1, row_btn(s, lw, 255.0, 1), "Export", false);
    draw_button(p, panel, Hot::B2, row_btn(s, lw, 255.0, 2), "Reset", false);
    draw_status(p, panel, 296.0, "Click a cursor to apply it instantly · PNG up to 2 MB · Esc closes");
}

fn draw_fonts(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    let current = payload::app_font();
    let info = format!("{} fonts", payload::FONTS.len());
    draw_header(p, panel, "Fonts", "Roblox UI font · click to apply", &info, C_FAINT);

    for (i, choice) in payload::FONTS.iter().enumerate() {
        let y = FONT_LIST_Y + i as f32 * FONT_ROW_H;
        let b = bx(s, 12.0, y, lw - 24.0, FONT_ROW_H - 2.0);
        let is_current = choice.name == current;
        let row_hot = panel.hot == Hot::Row(i);
        if is_current {
            p.fill_round(b.x, b.y, b.w, b.h, 7.0 * s, 0xFF121212);
            p.stroke_round(b.x, b.y, b.w, b.h, 7.0 * s, 0xFF2A2A2A, 1.0);
        } else if row_hot {
            p.fill_round(b.x, b.y, b.w, b.h, 7.0 * s, 0xFF0B0B0B);
        }
        let color = if is_current { C_TEXT } else { 0xFFD2D2D2 };
        let row_h = (FONT_ROW_H - 2.0) * s;
        match panel.previews.get(i).and_then(|p| p.as_ref()) {
            Some(face) => {
                // Each row shows its own name and a sample in that font.
                p.text_face(face.family, choice.name, 14.0, color, 26.0 * s, y * s, 268.0 * s, row_h, Align::Left);
                p.text_face(face.family, "Roblox 0123", 12.5, if is_current { 0xFF9A9A9A } else { 0xFF6F6F6F }, (lw - 150.0) * s, y * s, 112.0 * s, row_h, Align::Right);
            }
            None => {
                p.text(choice.name, Weight::Regular, 11.0, color, 26.0 * s, y * s, 268.0 * s, row_h, Align::Left);
            }
        }
        if is_current {
            p.circle((lw - 27.0) * s, (y + (FONT_ROW_H - 2.0) / 2.0) * s, 2.4 * s, 0xFFF2F2F2);
        }
    }

    draw_button(p, panel, Hot::B0, bx(s, 16.0, 426.0, 110.0, 32.0), "Reset", false);
    draw_status(p, panel, 466.0, "Every row is drawn in its own font · changes save by themselves · Esc closes");
}

fn draw_fps(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let typed = edit_text(panel.edit_a).trim().parse::<u16>().ok().filter(|v| (payload::FPS_MIN..=payload::FPS_MAX).contains(v));
    let (info, info_color) = match typed {
        Some(v) => (fps_state(v), C_FAINT),
        None => ("Enter 10–9999", C_HINT_BAD),
    };
    draw_header(p, panel, "FPS cap", "Roblox Maximum Frame Rate", info, info_color);

    // Big number and its caption.
    let number = panel.value.to_string();
    p.text(&number, Weight::Light, 46.0, C_TEXT, 16.0 * s, 56.0 * s, 200.0 * s, 58.0 * s, Align::Left);
    let nw = p.measure(&number, Weight::Light, 46.0) / s;
    p.text("FPS", Weight::Regular, 10.5, C_FAINT, (18.0 + nw + 8.0) * s, 86.0 * s, 40.0 * s, 16.0 * s, Align::Left);
    let caption = if panel.value == payload::FPS_DEFAULT { "No frame limit".to_string() } else { format!("Frame cap: {} FPS", panel.value) };
    p.text(&caption, Weight::Regular, 10.0, C_SOFT, 18.0 * s, 114.0 * s, 250.0 * s, 14.0 * s, Align::Left);

    // Typed value.
    p.text("VALUE", Weight::Light, 8.0, C_HINT, 300.0 * s, 62.0 * s, 124.0 * s, 12.0 * s, Align::Left);

    // Slider.
    let t = slider_ratio(panel.value);
    let ty = 159.0;
    p.fill_round(SLIDER_X0 * s, ty * s, (SLIDER_X1 - SLIDER_X0) * s, 2.6 * s, 1.3 * s, C_LINE);
    if t > 0.0 {
        p.fill_round(SLIDER_X0 * s, ty * s, (SLIDER_X1 - SLIDER_X0) * t * s, 2.6 * s, 1.3 * s, 0xFFF2F2F2);
    }
    let kx = (SLIDER_X0 + (SLIDER_X1 - SLIDER_X0) * t) * s;
    let ky = (ty + 1.3) * s;
    let hot_slider = panel.hot == Hot::Slider || panel.dragging;
    p.circle(kx, ky, 7.4 * s, 0xFF000000);
    p.circle(kx, ky, if hot_slider { 6.4 * s } else { 5.6 * s }, if hot_slider { 0xFFFFFFFF } else { 0xFFF2F2F2 });

    // Presets.
    for (i, &v) in FPS_PRESETS.iter().enumerate() {
        let b = preset_box(s, i);
        let active = panel.value == v;
        let hover = panel.hot == Hot::Preset(i);
        let label = if v == payload::FPS_DEFAULT { "Uncapped".to_string() } else { v.to_string() };
        let (fill, line, color): (u32, u32, u32) = if active {
            (0xFF161616, 0xFF3C3C3C, C_TEXT)
        } else if hover {
            (0, 0xFF383838, 0xFFEDEDED)
        } else {
            (0, C_LINE, 0xFFB8B8B8)
        };
        if fill != 0 {
            p.fill_round(b.x, b.y, b.w, b.h, b.h / 2.0, fill);
        }
        p.stroke_round(b.x, b.y, b.w, b.h, b.h / 2.0, line, 1.0);
        p.text(&label, Weight::Regular, 10.5, color, b.x, b.y, b.w, b.h, Align::Center);
    }

    draw_button(p, panel, Hot::B0, bx(s, 16.0, 234.0, 110.0, 32.0), "Reset", false);
    let hint = match fps::current_file_cap() {
        Some(9999) => "Roblox file: 9999 (uncapped) · changes apply automatically · Esc closes".to_string(),
        Some(c) => format!("Roblox file: {c} · changes apply automatically · Esc closes"),
        None => "Roblox file not written yet · changes apply automatically · Esc closes".to_string(),
    };
    draw_status(p, panel, 276.0, &hint);
}

fn draw_app(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    draw_header(p, panel, "Miden", "App settings", &format!("v{}", install::VERSION), C_FAINT);

    let overlay_value = if panel.sum_overlay { "On" } else { "Off" };
    let rows = [("ClientSettings", panel.sum_flags.as_str()), ("Cursors", panel.sum_cursor.as_str()), ("Font", panel.sum_font.as_str()), ("FPS cap", panel.sum_fps.as_str()), ("Metric overlay", overlay_value)];
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = 54.0 + i as f32 * 28.0;
        let is_overlay = i == 4;
        if is_overlay && panel.hot == Hot::Overlay {
            p.fill_round(12.0 * s, y * s, (lw - 24.0) * s, 28.0 * s, 7.0 * s, 0xFF101010);
        }
        p.text(label, Weight::Regular, 11.0, C_SOFT, 18.0 * s, y * s, 200.0 * s, 28.0 * s, Align::Left);
        let value = fit_text(p, value, Weight::SemiLight, 11.5, 220.0);
        let value_color = if is_overlay { if panel.sum_overlay { C_GOOD } else { 0xFF8A8A8A } } else { 0xFFF0F0F0 };
        p.text(&value, Weight::SemiLight, 11.5, value_color, (lw - 248.0) * s, y * s, 230.0 * s, 28.0 * s, Align::Right);
        p.line(18.0 * s, (y + 28.0) * s, (lw - 18.0) * s, (y + 28.0) * s, 0xFF1B1B1B, 1.0);
    }

    for (i, line) in wrap_two(NOTICE, 88).iter().take(2).enumerate() {
        p.text(line, Weight::Regular, 9.5, 0xFF8C8C8C, 18.0 * s, (196.0 + i as f32 * 13.5) * s, (lw - 36.0) * s, 13.5 * s, Align::Left);
    }

    draw_button(p, panel, Hot::B0, row_btn(s, lw, 230.0, 0), "Export all", true);
    draw_button(p, panel, Hot::B1, row_btn(s, lw, 230.0, 1), "Import all", false);
    draw_button(p, panel, Hot::B2, row_btn(s, lw, 230.0, 2), "Reset all", false);
    draw_status(p, panel, 270.0, "Click Metric overlay to switch it · one file holds everything · Esc closes");
}

fn draw_panel(p: &Painter, panel: &Panel) {
    match panel.kind {
        Kind::Settings => draw_settings(p, panel),
        Kind::Cursors => draw_cursors(p, panel),
        Kind::Fonts => draw_fonts(p, panel),
        Kind::Fps => draw_fps(p, panel),
        Kind::App => draw_app(p, panel),
    }
}

// ---------- Window ----------

static CLASS_ATOM: OnceLock<u16> = OnceLock::new();
const CLASS_NAME: &str = "MidenPanel";

fn ensure_class() -> Hinstance {
    let hinstance = unsafe { miden_core::win::GetModuleHandleW(ptr::null()) };
    CLASS_ATOM.get_or_init(|| {
        let cursor = unsafe { LoadCursorW(ptr::null_mut(), 32512usize as *const u16) };
        let class = wide(CLASS_NAME);
        let wc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            wnd_proc: Some(wndproc),
            cls_extra: 0,
            wnd_extra: 0,
            h_instance: hinstance,
            h_icon: ptr::null_mut(),
            h_cursor: cursor,
            hbr_background: unsafe { GetStockObject(4 /* BLACK_BRUSH */) },
            menu_name: ptr::null(),
            class_name: class.as_ptr(),
            h_icon_sm: ptr::null_mut(),
        };
        unsafe { RegisterClassExW(&wc) }
    });
    hinstance
}

fn make_edit(parent: Hwnd, hinstance: Hinstance, style: u32, hfont: Hfont, limit: usize, x: f32, y: f32, w: f32, h: f32, s: f32, visible: bool) -> Hwnd {
    let edit_class = wide("EDIT");
    let edit = unsafe {
        CreateWindowExW(
            0,
            edit_class.as_ptr(),
            ptr::null(),
            WS_CHILD | WS_TABSTOP | if visible { WS_VISIBLE } else { 0 } | style,
            (x * s).round() as i32,
            (y * s).round() as i32,
            (w * s).round() as i32,
            (h * s).round() as i32,
            parent,
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        )
    };
    if !edit.is_null() {
        unsafe {
            SendMessageW(edit, WM_SETFONT, hfont as usize, 1);
            SendMessageW(edit, EM_SETLIMITTEXT, limit, 0);
            SendMessageW(edit, EM_SETMARGINS, 3 /* EC_LEFTMARGIN|EC_RIGHTMARGIN */, (6 | (6 << 16)) as isize);
            SendMessageW(edit, EM_SETBKGNDCOLOR, 0, EDIT_BG as isize);
        }
    }
    edit
}

fn open(owner: Hwnd, scale: f32, kind: Kind) -> Option<Toast> {
    let hinstance = ensure_class();
    let lw = PANEL_W;
    let lh = panel_height(kind);
    let pw = (lw * scale).round() as i32;
    let ph = (lh * scale).round() as i32;

    let mut owner_rect = Rect::default();
    let (ox, oy) = unsafe {
        if GetWindowRect(owner, &mut owner_rect) != 0 {
            ((owner_rect.left + owner_rect.right) / 2, (owner_rect.top + owner_rect.bottom) / 2)
        } else {
            (640, 420)
        }
    };

    let arrow = unsafe { LoadCursorW(ptr::null_mut(), 32512usize as *const u16) };
    let hand = unsafe { LoadCursorW(ptr::null_mut(), 32649usize as *const u16) };

    let mut panel = Box::new(Panel {
        hwnd: ptr::null_mut(),
        kind,
        scale,
        pw,
        ph,
        lw,
        hot: Hot::None,
        pressed: Hot::None,
        down: false,
        dragging: false,
        tracking: false,
        edit_a: ptr::null_mut(),
        edit_b: ptr::null_mut(),
        hfont: ptr::null_mut(),
        edit_bg: ptr::null_mut(),
        arrow,
        hand,
        syncing: false,
        status: String::new(),
        tone: Tone::Neutral,
        last_toast: None,
        flags: Vec::new(),
        saved: Vec::new(),
        sel: None,
        scroll: 0,
        edit_dirty: false,
        previews: Vec::new(),
        value: payload::FPS_DEFAULT,
        fps_pending: false,
        sum_flags: String::new(),
        sum_cursor: String::new(),
        sum_font: String::new(),
        sum_fps: String::new(),
        sum_overlay: true,
    });

    let panel_ptr = &mut *panel as *mut Panel as *mut c_void;
    let class = wide(CLASS_NAME);
    let title = wide(panel_title(kind));
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            ox - pw / 2,
            oy - ph / 2,
            pw,
            ph,
            owner,
            ptr::null_mut(),
            hinstance,
            panel_ptr,
        )
    };
    if hwnd.is_null() {
        return None;
    }
    crate::ui::rounded_chrome(hwnd);

    let face = wide("Segoe UI");
    // ClientSettings edits use the table's own 10.5 px text size, so clicking a
    // flag marks the row instead of popping a big box. The FPS box stays 12.5 px.
    let edit_px = if matches!(kind, Kind::Settings) { 10.5 } else { 12.5 };
    let hfont = unsafe { CreateFontW(-(edit_px * scale).round() as i32, 0, 0, 0, 400, 0, 0, 0, 1 /* DEFAULT_CHARSET */, 0, 0, 5 /* CLEARTYPE_QUALITY */, 0, face.as_ptr()) };
    panel.hfont = hfont;
    panel.edit_bg = unsafe { CreateSolidBrush(EDIT_BG) };

    match kind {
        Kind::Settings => {
            panel.flags = payload::effective_flags();
            panel.saved = panel.flags.clone();
            panel.edit_a = make_edit(hwnd, hinstance, ES_AUTOHSCROLL | ES_NOHIDESEL, hfont, 128, EDIT_KEY_X, 0.0, EDIT_KEY_W, 21.0, scale, false);
            panel.edit_b = make_edit(hwnd, hinstance, ES_AUTOHSCROLL | ES_NOHIDESEL, hfont, 4096, EDIT_VALUE_X, 0.0, EDIT_VALUE_W, 21.0, scale, false);
        }
        Kind::Fonts => {
            panel.previews = load_font_previews();
        }
        Kind::Fps => {
            panel.value = payload::app_fps();
            let edit = make_edit(hwnd, hinstance, ES_NUMBER | ES_CENTER | ES_AUTOHSCROLL, hfont, 4, 300.0, 76.0, 124.0, 30.0, scale, true);
            panel.edit_a = edit;
            panel.syncing = true;
            set_edit_text(edit, &panel.value.to_string());
            panel.syncing = false;
        }
        Kind::App => refresh_summary(&mut panel),
        Kind::Cursors => {}
    }

    unsafe {
        EnableWindow(owner, 0);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetFocus(if kind == Kind::Fps && !panel.edit_a.is_null() { panel.edit_a } else { hwnd });
    }

    let mut msg: Msg = unsafe { std::mem::zeroed() };
    loop {
        let r = unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) };
        if r <= 0 {
            break;
        }
        // Esc closes the panel from anywhere; WM_CLOSE saves pending edits.
        if msg.message == WM_KEYDOWN && msg.w_param == 0x1B {
            unsafe {
                PostMessageW(panel.hwnd, WM_CLOSE, 0, 0);
            }
            continue;
        }
        // Enter confirms the edited row (or the FPS value) at once.
        if msg.message == WM_KEYDOWN && msg.w_param == 0x0D && (msg.hwnd == panel.edit_a || msg.hwnd == panel.edit_b) {
            match panel.kind {
                Kind::Settings => {
                    let _ = settings_commit(&mut panel);
                    sync_settings_edits(&mut panel);
                    invalidate(panel.hwnd);
                }
                Kind::Fps => fps_from_text(&mut panel),
                _ => {}
            }
            continue;
        }
        // The table has no scrollbar strip: the wheel scrolls it by rows.
        if msg.message == WM_MOUSEWHEEL && panel.kind == Kind::Settings {
            let delta = (msg.w_param >> 16) as i16;
            if panel.flags.len() > VISIBLE_ROWS && apply_settings_edits(&mut panel) != Err(()) {
                let max_scroll = panel.flags.len() - VISIBLE_ROWS;
                if delta > 0 {
                    panel.scroll = panel.scroll.saturating_sub(3);
                } else {
                    panel.scroll = (panel.scroll + 3).min(max_scroll);
                }
                // Keep the selected row in view, or let it scroll out and hide its editors.
                if let Some(i) = panel.sel {
                    if i < panel.scroll {
                        panel.scroll = i;
                    } else if i >= panel.scroll + VISIBLE_ROWS {
                        panel.scroll = i + 1 - VISIBLE_ROWS;
                    }
                }
                sync_settings_edits(&mut panel);
                invalidate(panel.hwnd);
            }
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    unsafe {
        EnableWindow(owner, 1);
        SetForegroundWindow(owner);
    }
    if !panel.hfont.is_null() {
        unsafe {
            DeleteObject(panel.hfont);
        }
    }
    if !panel.edit_bg.is_null() {
        unsafe {
            DeleteObject(panel.edit_bg);
        }
    }
    panel.last_toast
}

unsafe extern "system" fn wndproc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CreateStructW;
        let panel = (*cs).create_params as *mut Panel;
        if !panel.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, panel as isize);
            (*panel).hwnd = hwnd;
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Panel;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let panel = &mut *ptr;
    match msg {
        WM_COMMAND => {
            if (wparam >> 16) == EN_CHANGE && !panel.syncing && (lparam as Hwnd == panel.edit_a || lparam as Hwnd == panel.edit_b) {
                match panel.kind {
                    Kind::Settings => {
                        panel.edit_dirty = true;
                        panel.last_toast = None;
                        panel.status.clear();
                        arm_save(panel);
                        invalidate(hwnd);
                    }
                    Kind::Fps => {
                        let ok_value = edit_text(panel.edit_a).trim().parse::<u16>().ok().filter(|v| (payload::FPS_MIN..=payload::FPS_MAX).contains(v));
                        if let Some(v) = ok_value {
                            panel.value = v;
                            panel.fps_pending = true;
                            arm_save(panel);
                        } else {
                            panel.fps_pending = false;
                            disarm_save(panel);
                        }
                        panel.last_toast = None;
                        panel.status.clear();
                        invalidate(hwnd);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_TIMER => {
            if wparam == SAVE_TIMER {
                disarm_save(panel);
                match panel.kind {
                    // Debounce elapsed: save the typed edit.
                    Kind::Settings => {
                        let _ = settings_commit(panel);
                    }
                    Kind::Fps => {
                        if panel.fps_pending {
                            fps_apply(panel, false);
                        }
                    }
                    _ => {}
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_point(lparam);
            if panel.dragging && panel.kind == Kind::Fps {
                fps_slider_to(panel, x);
                return 0;
            }
            let hot = hit(panel, x, y);
            if hot != panel.hot {
                panel.hot = hot;
                invalidate(hwnd);
            }
            if !panel.tracking {
                let mut track = TrackMouse { cb_size: std::mem::size_of::<TrackMouse>() as u32, flags: TME_LEAVE, hwnd_track: hwnd, hover_time: 0 };
                TrackMouseEvent(&mut track);
                panel.tracking = true;
            }
            0
        }
        WM_MOUSELEAVE => {
            panel.tracking = false;
            if panel.hot != Hot::None {
                panel.hot = Hot::None;
                invalidate(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_point(lparam);
            let hot = hit(panel, x, y);
            if panel.kind == Kind::Fps && hot == Hot::Slider {
                panel.dragging = true;
                panel.fps_pending = false;
                disarm_save(panel);
                panel.last_toast = None;
                SetCapture(hwnd);
                fps_slider_to(panel, x);
                return 0;
            }
            if hot != Hot::None {
                panel.pressed = hot;
                panel.down = true;
                SetCapture(hwnd);
                invalidate(hwnd);
            }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_point(lparam);
            if panel.dragging {
                panel.dragging = false;
                ReleaseCapture();
                invalidate(hwnd);
                // Slider released: save and apply the new cap at once.
                if panel.value != payload::app_fps() {
                    fps_apply(panel, false);
                }
                return 0;
            }
            let hot = hit(panel, x, y);
            let pressed = panel.pressed;
            panel.pressed = Hot::None;
            if panel.down {
                panel.down = false;
                ReleaseCapture();
                invalidate(hwnd);
            }
            if pressed != Hot::None && pressed == hot {
                activate(panel, pressed, x);
            }
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as usize == HTCLIENT {
                SetCursor(if panel.hot != Hot::None { panel.hand } else { panel.arrow });
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCHITTEST => {
            let mut pt = Point { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
            ScreenToClient(hwnd, &mut pt);
            if (pt.y as f32) < 44.0 * panel.scale && pt.x < panel.pw - (46.0 * panel.scale) as i32 {
                return HTCAPTION;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CTLCOLOREDIT => {
            if !panel.edit_bg.is_null() {
                let hdc = wparam as *mut c_void;
                SetTextColor(hdc, EDIT_TEXT);
                SetBkColor(hdc, EDIT_BG);
                return panel.edit_bg as isize;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            let mut ps: PaintStruct = unsafe { std::mem::zeroed() };
            let _hdc = BeginPaint(hwnd, &mut ps);
            let (pw, ph, scale) = (panel.pw, panel.ph, panel.scale);
            render(hwnd, pw, ph, scale, &|p| draw_panel(p, panel));
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CLOSE => {
            // Closing never loses a pending edit: save it, then close.
            disarm_save(panel);
            match panel.kind {
                Kind::Settings => {
                    let _ = settings_commit(panel);
                }
                Kind::Fps => {
                    if panel.fps_pending {
                        fps_from_text(panel);
                    }
                }
                _ => {}
            }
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

/// ClientSettings table: edit, add, remove, import, export and reset. Every
/// change auto-saves.
pub fn open_settings(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::Settings)
}

/// Cursors: one preview, the bundled variant grid, custom PNG import, export
/// and reset. A click applies at once.
pub fn open_cursors(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::Cursors)
}

/// Fonts: previews of every Roblox UI font, each drawn in that font. A click
/// applies at once.
pub fn open_fonts(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::Fonts)
}

/// FPS cap: slider, presets and typed value for Roblox's frame limit.
pub fn open_fps(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::Fps)
}

/// Miden profile: summary plus export, import and reset of the whole profile.
pub fn open_app(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::App)
}
