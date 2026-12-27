//! ClientSettings and Cursors panels: compact dark popups owned by the main
//! window. ClientSettings edits ClientAppSettings.json as text with a native
//! EDIT control (Save, Import, Export, Reset; Ctrl+S saves). Cursors lets the
//! player pick a PNG for any cursor slot in the Roblox cursors folder.

#![allow(non_snake_case)]

use crate::ui::{invalidate, lparam_point, render, wrap_two, wide, Align, Msg, Painter, Weight};
use miden_core::win::DynLib;
use miden_core::{assets, ops, payload};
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
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_NCCREATE: u32 = 0x0081;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_SETFONT: u32 = 0x0030;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const EM_SETMARGINS: u32 = 0x00D3;
const EM_SETBKGNDCOLOR: u32 = 0x0443;

const WS_POPUP: u32 = 0x8000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const CS_DROPSHADOW: u32 = 0x0002_0000;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_NOHIDESEL: u32 = 0x0100;
const ES_WANTRETURN: u32 = 0x1000;
const SW_SHOW: i32 = 5;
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

// Palette (same as the main window).
const C_TEXT: u32 = 0xFFF3F3F3;
const C_FAINT: u32 = 0xFF6A6A6A;
const C_BTN: u32 = 0xFFF2F2F2;
const C_BTN_HOVER: u32 = 0xFFFFFFFF;
const C_BTN_DOWN: u32 = 0xFFD4D4D4;
const EDIT_BG: u32 = 0x000A_0A0A;
const EDIT_TEXT: u32 = 0x00E8_E8E8;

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
    fn SetWindowLongPtrW(hWnd: Hwnd, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: Hwnd, nIndex: i32) -> isize;
    fn ScreenToClient(hWnd: Hwnd, lpPoint: *mut Point) -> i32;
    fn SetForegroundWindow(hWnd: Hwnd) -> i32;
    fn EnableWindow(hWnd: Hwnd, bEnable: i32) -> i32;
    fn SetFocus(hWnd: Hwnd) -> Hwnd;
    fn GetKeyState(nVirtKey: i32) -> i16;
    fn SetWindowTextW(hWnd: Hwnd, lpString: *const u16) -> i32;
    fn GetWindowTextW(hWnd: Hwnd, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn GetWindowTextLengthW(hWnd: Hwnd) -> i32;
    fn GetWindowRect(hWnd: Hwnd, lpRect: *mut Rect) -> i32;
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

// ---------- State and layout ----------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hot {
    None,
    Close,
    Save,
    Import,
    Export,
    Reset,
    ResetAll,
    Cell(usize),
}

enum Mode {
    Settings { custom: bool },
    Cursors { overrides: [bool; 16] },
}

struct Panel {
    hwnd: Hwnd,
    scale: f32,
    pw: i32,
    ph: i32,
    lw: f32,
    mode: Mode,
    hot: Hot,
    pressed: Hot,
    down: bool,
    tracking: bool,
    edit: Hwnd,
    hfont: Hfont,
    edit_bg: Hbrush,
    arrow: Hcursor,
    hand: Hcursor,
    status: String,
    status_bright: bool,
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

fn close_box(s: f32, lw: f32) -> B {
    bx(s, lw - 38.0, 6.0, 30.0, 30.0)
}

fn settings_btn(s: f32, lw: f32, which: u8) -> B {
    match which {
        0 => bx(s, 16.0, 334.0, 96.0, 32.0),
        1 => bx(s, 118.0, 334.0, 84.0, 32.0),
        2 => bx(s, 208.0, 334.0, 84.0, 32.0),
        _ => bx(s, 298.0, 334.0, lw - 314.0, 32.0),
    }
}

fn cell_box(s: f32, lw: f32, index: usize) -> B {
    let w = (lw - 42.0) / 2.0;
    bx(s, 16.0 + (index % 2) as f32 * (w + 10.0), 56.0 + (index / 2) as f32 * 32.0, w, 28.0)
}

fn hit(panel: &Panel, x: f32, y: f32) -> Hot {
    let s = panel.scale;
    if close_box(s, panel.lw).has(x, y) {
        return Hot::Close;
    }
    match &panel.mode {
        Mode::Settings { .. } => {
            for (i, hot) in [(0u8, Hot::Save), (1, Hot::Import), (2, Hot::Export), (3, Hot::Reset)] {
                if settings_btn(s, panel.lw, i).has(x, y) {
                    return hot;
                }
            }
        }
        Mode::Cursors { overrides } => {
            if bx(s, 16.0, 322.0, 100.0, 30.0).has(x, y) {
                return Hot::ResetAll;
            }
            for i in 0..overrides.len() {
                if cell_box(s, panel.lw, i).has(x, y) {
                    return Hot::Cell(i);
                }
            }
        }
    }
    Hot::None
}

// ---------- Native EDIT ----------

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

// ---------- File dialog ----------

fn pick_file(owner: Hwnd, save: bool, png: bool) -> Option<String> {
    let (label, pattern, title, ext) = if png {
        ("PNG images (*.png)", "*.png", "Pick a cursor PNG", "png")
    } else if save {
        ("JSON files (*.json)", "*.json", "Export ClientSettings", "json")
    } else {
        ("JSON files (*.json)", "*.json", "Import ClientSettings", "json")
    };
    let mut filter: Vec<u16> = label.encode_utf16().collect();
    filter.push(0);
    filter.extend(pattern.encode_utf16());
    filter.extend([0, 0]);
    let title_w = wide(title);
    let ext_w = wide(ext);
    let mut file = [0u16; 1024];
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

// ---------- Actions ----------

fn backup_dir() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(ops::backup_dir(exe.parent()?).to_string_lossy().into_owned())
}

fn apply_payload_to(backup: &Option<String>) -> Result<miden_core::harden::Status, String> {
    ops::apply_payload(backup.as_deref().map(Path::new))
}

fn say(panel: &mut Panel, msg: &str, bright: bool) {
    say_parts(panel, &[msg], bright);
}

fn say_parts(panel: &mut Panel, parts: &[&str], bright: bool) {
    panel.status.clear();
    for part in parts {
        panel.status.push_str(part);
    }
    panel.status_bright = bright;
    invalidate(panel.hwnd);
}

fn apply_change(panel: &mut Panel, done: &str) {
    let backup = backup_dir();
    match apply_payload_to(&backup) {
        Ok(_) => say_parts(panel, &[done, " Applied and locked."], false),
        Err(e) => say_parts(panel, &[done, " ", &e], false),
    }
}

fn save_settings(panel: &mut Panel) {
    let text = edit_text(panel.edit);
    match payload::save_settings(&text) {
        Ok(()) => {
            if let Mode::Settings { custom } = &mut panel.mode {
                *custom = payload::settings_custom();
            }
            let backup = backup_dir();
            match apply_payload_to(&backup) {
                Ok(_) => say(panel, "Saved, applied and locked.", false),
                Err(e) => say_parts(panel, &["Saved. ", &e], false),
            }
        }
        Err(e) => say_parts(panel, &["Not saved. ", e], true),
    }
}

fn import_settings(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, false, false) else { return };
    let Ok(text) = fs::read_to_string(&path) else {
        say(panel, "Could not read file.", true);
        return;
    };
    set_edit_text(panel.edit, &text);
    match payload::validate_settings(&text) {
        Ok(_) => say(panel, "Imported. Save to apply.", false),
        Err(e) => say_parts(panel, &["Imported; fix JSON: ", e], true),
    }
}

fn export_settings(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, true, false) else { return };
    let text = edit_text(panel.edit);
    match fs::write(&path, text.as_bytes()) {
        Ok(()) => say(panel, "Exported.", false),
        Err(_) => say(panel, "Could not export file.", true),
    }
}

fn load_default(panel: &mut Panel) {
    set_edit_text(panel.edit, assets::CLIENT_APP_SETTINGS);
    say(panel, "Loaded tuned default. Save to apply.", false);
}

fn pick_cursor(panel: &mut Panel, index: usize) {
    if index >= assets::CURSORS.len() {
        return;
    }
    let Some(path) = pick_file(panel.hwnd, false, true) else { return };
    let Ok(data) = fs::read(&path) else {
        say(panel, "Could not read file.", true);
        return;
    };
    match payload::save_cursor(assets::CURSORS[index].0, &data) {
        Ok(()) => {
            if let Mode::Cursors { overrides } = &mut panel.mode {
                overrides[index] = true;
            }
            let mut done = String::new();
            done.push_str("Updated ");
            done.push_str(assets::CURSOR_LABELS[index]);
            done.push('.');
            apply_change(panel, &done);
        }
        Err(e) => say(panel, e, true),
    }
}

fn reset_all_cursors(panel: &mut Panel) {
    match payload::reset_cursors() {
        Ok(()) => {
            if let Mode::Cursors { overrides } = &mut panel.mode {
                *overrides = [false; 16];
            }
            apply_change(panel, "Restored the bundled cursors.");
        }
        Err(e) => say(panel, e, true),
    }
}

fn activate(panel: &mut Panel, hot: Hot) {
    match hot {
        Hot::Close => unsafe {
            PostMessageW(panel.hwnd, WM_CLOSE, 0, 0);
        },
        Hot::Save => save_settings(panel),
        Hot::Import => import_settings(panel),
        Hot::Export => export_settings(panel),
        Hot::Reset => load_default(panel),
        Hot::ResetAll => reset_all_cursors(panel),
        Hot::Cell(i) => pick_cursor(panel, i),
        Hot::None => {}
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
        (0, 0xFF262626, 0xFFC6C6C6)
    };
    if fill != 0 {
        p.fill_round(b.x, b.y, b.w, b.h, b.h / 2.0, fill);
    } else {
        p.stroke_round(b.x, b.y, b.w, b.h, b.h / 2.0, line, 1.0);
    }
    p.text(label, if primary { Weight::SemiLight } else { Weight::Regular }, 11.5, color, b.x, b.y, b.w, b.h, Align::Center);
}

fn draw_status(p: &Painter, panel: &Panel, x: f32, y: f32, w: f32) {
    if panel.status.is_empty() {
        return;
    }
    let s = p.scale;
    let color = if panel.status_bright { 0xFFE8E8E8 } else { 0xFF8C8C8C };
    let lines = wrap_two(&panel.status, (w / 4.8) as usize);
    for (i, line) in lines.iter().take(2).enumerate() {
        p.text(line, Weight::Regular, 9.5, color, x * s, y * s + i as f32 * 12.5 * s, w * s, 12.5 * s, Align::Left);
    }
}

fn draw_panel(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    let settings_mode = matches!(panel.mode, Mode::Settings { .. });
    let (title, sub) = if settings_mode { ("ClientSettings", "ClientAppSettings.json") } else { ("Cursors", "content/textures/Cursors") };
    p.text(title, Weight::Light, 17.0, C_TEXT, 18.0 * s, 8.0 * s, 260.0 * s, 24.0 * s, Align::Left);
    p.text(sub, Weight::Regular, 9.5, C_FAINT, 18.0 * s, 32.0 * s, 220.0 * s, 13.0 * s, Align::Left);

    // Close button.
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

    if settings_mode {
        let custom = matches!(panel.mode, Mode::Settings { custom: true });
        let text = edit_text(panel.edit);
        let mut info = payload::key_count(&text).to_string();
        info.push_str(if custom { " keys · custom profile" } else { " keys · tuned default" });
        p.text(&info, Weight::Regular, 9.5, C_FAINT, lw - 214.0 * s, 32.0 * s, 198.0 * s, 13.0 * s, Align::Right);
        // Rounded frame around the native editor (the edit sits inside it).
        let (fx, fy, fw, fh) = (16.0 * s, 53.0 * s, (lw - 32.0) * s, 270.0 * s);
        p.stroke_round(fx, fy, fw, fh, 8.0 * s, 0xFF242424, 1.0);
        draw_button(p, panel, Hot::Save, settings_btn(s, lw, 0), "Save", true);
        draw_button(p, panel, Hot::Import, settings_btn(s, lw, 1), "Import", false);
        draw_button(p, panel, Hot::Export, settings_btn(s, lw, 2), "Export", false);
        draw_button(p, panel, Hot::Reset, settings_btn(s, lw, 3), "Reset", false);
        draw_status(p, panel, 18.0, 374.0, lw - 36.0);
        return;
    }

    p.text("Pick a PNG per slot", Weight::Regular, 9.5, C_FAINT, lw - 214.0 * s, 32.0 * s, 198.0 * s, 13.0 * s, Align::Right);
    let Mode::Cursors { overrides } = &panel.mode else { return };
    for (i, label) in assets::CURSOR_LABELS.iter().enumerate() {
        let label: &str = label;
        let b = cell_box(s, lw, i);
        let hot = panel.hot == Hot::Cell(i);
        let down = panel.down && panel.pressed == Hot::Cell(i);
        let bg = if down { 0xFF151515 } else if hot { 0xFF0F0F0F } else { 0xFF080808 };
        p.fill_round(b.x, b.y, b.w, b.h, 7.0 * s, bg);
        p.stroke_round(b.x, b.y, b.w, b.h, 7.0 * s, if hot { 0xFF363636 } else { 0xFF1C1C1C }, 1.0);
        p.text(label, Weight::Regular, 10.0, if hot { 0xFFF2F2F2 } else { 0xFFC9C9C9 }, b.x + 10.0 * s, b.y, b.w - 48.0 * s, b.h, Align::Left);
        if overrides[i] {
            p.circle(b.x + b.w - 13.0 * s, b.y + b.h / 2.0, 2.3 * s, 0xFFF2F2F2);
        } else {
            p.text("pick", Weight::Regular, 8.5, 0xFF5E5E5E, b.x + b.w - 42.0 * s, b.y, 32.0 * s, b.h, Align::Right);
        }
    }
    draw_button(p, panel, Hot::ResetAll, bx(s, 16.0, 322.0, 100.0, 30.0), "Reset all", false);
    draw_status(p, panel, 126.0, 330.0, lw - 142.0);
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

fn open(owner: Hwnd, scale: f32, settings_mode: bool) {
    let hinstance = ensure_class();
    let (lw, lh) = if settings_mode { (424.0f32, 404.0f32) } else { (424.0f32, 368.0f32) };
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
    let mode = if settings_mode {
        Mode::Settings { custom: payload::settings_custom() }
    } else {
        Mode::Cursors { overrides: std::array::from_fn(|i| payload::cursor_overridden(assets::CURSORS[i].0)) }
    };
    let mut panel = Box::new(Panel {
        hwnd: ptr::null_mut(),
        scale,
        pw,
        ph,
        lw,
        mode,
        hot: Hot::None,
        pressed: Hot::None,
        down: false,
        tracking: false,
        edit: ptr::null_mut(),
        hfont: ptr::null_mut(),
        edit_bg: ptr::null_mut(),
        arrow,
        hand,
        status: String::new(),
        status_bright: false,
    });

    let panel_ptr = &mut *panel as *mut Panel as *mut c_void;
    let class = wide(CLASS_NAME);
    let title = wide(if settings_mode { "Miden — ClientSettings" } else { "Miden — Cursors" });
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
        return;
    }
    crate::ui::rounded_chrome(hwnd);

    if settings_mode {
        let face = wide("Consolas");
        let hfont = unsafe { CreateFontW(-(13.0 * scale).round() as i32, 0, 0, 0, 400, 0, 0, 0, 1 /* DEFAULT_CHARSET */, 0, 0, 5 /* CLEARTYPE_QUALITY */, 0x31 /* FIXED_PITCH|FF_MODERN */, face.as_ptr()) };
        let edit_class = wide("EDIT");
        let edit = unsafe {
            CreateWindowExW(
                0,
                edit_class.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | ES_NOHIDESEL,
                (17.0 * scale).round() as i32,
                (55.0 * scale).round() as i32,
                ((lw - 34.0) * scale).round() as i32,
                (266.0 * scale).round() as i32,
                hwnd,
                ptr::null_mut(),
                hinstance,
                ptr::null_mut(),
            )
        };
        if !edit.is_null() {
            unsafe {
                SendMessageW(edit, WM_SETFONT, hfont as usize, 1);
                SendMessageW(edit, EM_SETLIMITTEXT, 512 * 1024, 0);
                SendMessageW(edit, EM_SETMARGINS, 3 /* EC_LEFTMARGIN|EC_RIGHTMARGIN */, (8 | (8 << 16)) as isize);
                SendMessageW(edit, EM_SETBKGNDCOLOR, 0, EDIT_BG as isize);
                let text = wide(&payload::settings_text());
                SetWindowTextW(edit, text.as_ptr());
            }
            if let Some(uxtheme) = DynLib::load("uxtheme.dll") {
                if let Some(set_theme) = unsafe { uxtheme.sym::<unsafe extern "system" fn(Hwnd, *const u16, *const u16) -> i32>("SetWindowTheme") } {
                    let dark = wide("DarkMode_Explorer");
                    let scrollbar = wide("ScrollBar");
                    unsafe {
                        set_theme(edit, dark.as_ptr(), ptr::null());
                        set_theme(edit, scrollbar.as_ptr(), dark.as_ptr());
                    }
                }
            }
            panel.edit = edit;
            panel.hfont = hfont;
            panel.edit_bg = unsafe { CreateSolidBrush(EDIT_BG) };
        }
    }

    unsafe {
        EnableWindow(owner, 0);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetFocus(if panel.edit.is_null() { hwnd } else { panel.edit });
    }

    let mut msg: Msg = unsafe { std::mem::zeroed() };
    loop {
        let r = unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) };
        if r <= 0 {
            break;
        }
        // Esc closes the panel from anywhere, including the focused editor.
        if msg.message == WM_KEYDOWN && msg.w_param == 0x1B {
            unsafe {
                PostMessageW(panel.hwnd, WM_CLOSE, 0, 0);
            }
            continue;
        }
        // Ctrl+S saves without leaving the editor.
        if settings_mode && msg.message == WM_KEYDOWN && msg.w_param == 0x53 && (unsafe { GetKeyState(0x11) } as u16 & 0x8000) != 0 {
            save_settings(&mut panel);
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
        WM_MOUSEMOVE => {
            let (x, y) = lparam_point(lparam);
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
            let hot = hit(panel, x, y);
            let pressed = panel.pressed;
            panel.pressed = Hot::None;
            if panel.down {
                panel.down = false;
                ReleaseCapture();
                invalidate(hwnd);
            }
            if pressed != Hot::None && pressed == hot {
                activate(panel, pressed);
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
        WM_KEYDOWN => {
            if wparam as u32 == 0x1B {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                0
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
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
            let mut ps: PaintStruct = std::mem::zeroed();
            let _hdc = BeginPaint(hwnd, &mut ps);
            let (pw, ph, scale) = (panel.pw, panel.ph, panel.scale);
            render(hwnd, pw, ph, scale, &|p| draw_panel(p, panel));
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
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

/// ClientSettings editor: edit, import, export, save and reset the profile.
pub fn open_settings(owner: Hwnd, scale: f32) {
    open(owner, scale, true);
}

/// Cursors picker: pick a PNG for any cursor slot, reset to the bundled set.
pub fn open_cursors(owner: Hwnd, scale: f32) {
    open(owner, scale, false);
}
