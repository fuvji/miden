//! Dark tool panels owned by the main window. One window class serves all
//! five tools. Panels are modeless: several can stay open at once and the
//! main window keeps working. Esc, Enter in editors and the mouse wheel are
//! routed here by `dispatch_extra` from the main UI message loop.
//!   * ClientSettings: a sorted table of flags with inline editing, one-click
//!     True/False toggles and colour-coded values, plus import, export and
//!     reset of the profile (one flag per line).
//!   * Cursors: the active cursor, a size slider with - / + steps, and one
//!     scrollable grid of bundled, saved and cloud cursors. Scrolling to the
//!     bottom pulls the next cloud page by itself (endless scroll, no Load
//!     more button). A click applies at once, a star marks favorites, and
//!     Remove deletes a saved cursor.
//!   * Fonts: a scrollable list of every Roblox UI font, saved custom fonts
//!     and cloud fonts (endless scroll like Cursors), each row drawn in its
//!     own font, with Add font, Remove (active custom font), Reset, plus a
//!     Text size slider (− / +) for Roblox's own PreferredTextSize.
//!   * FPS cap: the Roblox frame cap (1-1004, 1004 = uncapped) with a slider,
//!     - / + steps, presets and a typed value, applied to Roblox's own
//!     GlobalBasicSettings_13.xml.
//!   * Miden: the whole profile summary. Export writes one settings file
//!     straight into the Downloads folder; Import reads one back; Reset
//!     restores every default.
//!
//! Every change saves and applies itself right away: there are no Save
//! buttons. Typed values save after a short debounce, on Enter, or on close.

#![allow(non_snake_case)]

use crate::ui::{
    invalidate, lparam_point, render, wide, wrap_two, Align, Msg, Painter, PrivateFont, Weight,
};
use crate::{Toast, Tone};
use miden_core::cloud::{self, CloudItem};
use miden_core::payload::{
    self, Bundle, CursorPart, CursorSource, Flag, FlagsPart, FontPart, FontSource, Value,
};
use miden_core::{discover, fps, install, ops, textsize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::fs;
use std::path::Path;
use std::ptr;
use std::sync::{Arc, Mutex, OnceLock};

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
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_NCCREATE: u32 = 0x0081;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_SETFONT: u32 = 0x0030;
/// Posted by the cloud worker threads when a result is ready to collect.
const WM_APP_CLOUD: u32 = 0x8002;
const EM_SETSEL: u32 = 0x00B1;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const EM_SETMARGINS: u32 = 0x00D3;
const EM_SETBKGNDCOLOR: u32 = 0x0443;
const EM_SETCUEBANNER: u32 = 0x1501;
const EN_CHANGE: usize = 0x0300;

/// Auto-save debounce for typed values (ClientSettings rows, FPS value).
const SAVE_TIMER: usize = 1;
const SAVE_MS: u32 = 200;
/// Hold-repeat for the - / + step buttons: delay before the first repeat,
/// then shorter and shorter gaps so the value accelerates smoothly.
const REPEAT_TIMER: usize = 2;
const REPEAT_FIRST_MS: u32 = 380;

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

// Palette (same as the main window), plus success green, error red and a
// calm blue for numeric values.
const C_TEXT: u32 = 0xFFF3F3F3;
const C_SOFT: u32 = 0xFFB5B5B5;
const C_FAINT: u32 = 0xFF6A6A6A;
const C_HINT: u32 = 0xFF666666;
const C_LINE: u32 = 0xFF262626;
const C_GOOD: u32 = 0xFF5AD98A;
const C_BAD: u32 = 0xFFF26B6B;
const C_NUM: u32 = 0xFF7FB6FF;
const C_HINT_BAD: u32 = 0xFFD98A8A;
const C_BTN: u32 = 0xFFF2F2F2;
const C_BTN_HOVER: u32 = 0xFFFFFFFF;
const C_BTN_DOWN: u32 = 0xFFD4D4D4;
/// Row highlight colour: the in-place editors blend into the selected row and
/// keep the same 10.5 px text size as the table, so editing stays clean.
const EDIT_BG: u32 = 0x0012_1212;
const EDIT_TEXT: u32 = 0x00F3_F3F3;
/// Fill of the rounded search and value fields; EDIT controls share it.
const FIELD_BG: u32 = 0xFF12_1212;

const PANEL_W: f32 = 440.0;

// Every panel has one compact header row (title, info, close); there is no
// subtitle line and no hint line.
const HEADER_H_PANEL: f32 = 32.0;
const PANEL_BTN_H: f32 = 28.0;

// ClientSettings table geometry (logical pixels).
const ROW_H: f32 = 25.0;
const VISIBLE_ROWS: usize = 10;
const TABLE_X: f32 = 16.0;
const TABLE_Y: f32 = 36.0;
const TABLE_W: f32 = 408.0;
const TABLE_H: f32 = 270.0;
const HEADER_H: f32 = 20.0;
const KEY_X: f32 = 30.0;
const KEY_MAX_W: f32 = 230.0;
const VALUE_X: f32 = 280.0;
const VALUE_MAX_W: f32 = 118.0;
const EDIT_KEY_X: f32 = 26.0;
const EDIT_KEY_W: f32 = 242.0;
const EDIT_VALUE_X: f32 = 274.0;
const EDIT_VALUE_W: f32 = 132.0;
const SETTINGS_BTN_Y: f32 = 310.0;
const SETTINGS_STATUS_Y: f32 = 344.0;

// Cursors geometry: active preview, size slider and a 9-wide scrollable grid
// of bundled, saved and cloud cursors.
const TILE: f32 = 42.0;
const TILE_GAP: f32 = 3.75;
const TILE_COLS: usize = 9;
const GRID_X: f32 = 16.0;
const GRID_Y: f32 = 118.0;
const GRID_PITCH_Y: f32 = 45.0;
const GRID_ROWS: usize = 3;
const GRID_H: f32 = GRID_ROWS as f32 * GRID_PITCH_Y - TILE_GAP;
const CURSOR_INFO_X: f32 = 88.0;
const CURSOR_PREVIEW_Y: f32 = 36.0;
const CURSOR_PREVIEW: f32 = 62.0;
const CS_Y: f32 = 96.0;
const CS_X0: f32 = 122.0;
const CS_X1: f32 = 390.0;
const CURSOR_BTN_Y: f32 = 256.0;
const CURSOR_STATUS_Y: f32 = 288.0;
/// Search box in the header of the Cursors and Fonts panels.
const SEARCH_X: f32 = 284.0;
const SEARCH_Y: f32 = 5.0;
const SEARCH_W: f32 = 114.0;
const SEARCH_H: f32 = 21.0;
/// The native search EDIT sits inset inside the pill, so its text is centered
/// and its corners never show.
const SEARCH_EDIT_X: f32 = SEARCH_X + 9.0;
const SEARCH_EDIT_Y: f32 = SEARCH_Y + 3.0;
const SEARCH_EDIT_W: f32 = SEARCH_W - 18.0;
const SEARCH_EDIT_H: f32 = SEARCH_H - 6.0;
const FPS_BOX_X: f32 = 300.0;
const FPS_BOX_Y: f32 = 48.0;
const FPS_BOX_W: f32 = 124.0;
const FPS_BOX_H: f32 = 30.0;
const FPS_EDIT_X: f32 = FPS_BOX_X + 9.0;
const FPS_EDIT_Y: f32 = FPS_BOX_Y + 6.0;
const FPS_EDIT_W: f32 = FPS_BOX_W - 18.0;
const FPS_EDIT_H: f32 = FPS_BOX_H - 12.0;
const FPS_RESET_Y: f32 = 190.0;
const FPS_STATUS_Y: f32 = 224.0;

// Fonts list geometry, with the Text size strip under the list.
const FONT_LIST_Y: f32 = 36.0;
const FONT_ROW_H: f32 = 30.0;
const FONT_ROWS: usize = 6;
const FONT_BTN_Y: f32 = 262.0;
const FONT_STATUS_Y: f32 = 294.0;
const TS_X0: f32 = 58.0;
const TS_X1: f32 = 382.0;
const TS_Y: f32 = 244.0;
// Miden summary panel.
const APP_BTN_Y: f32 = 186.0;
const APP_STATUS_Y: f32 = 220.0;

// FPS cap: the slider covers the whole range, 1 to 1004 (1004 = uncapped).
const FPS_SLIDER_MIN: u16 = payload::FPS_MIN;
const FPS_SLIDER_MAX: u16 = payload::FPS_MAX;
const FPS_PRESETS: [u16; 5] = [60, 120, 144, 240, payload::FPS_DEFAULT];
const SLIDER_X0: f32 = 56.0;
const SLIDER_X1: f32 = 384.0;

/// How many cloud items one page adds (the next page loads at the bottom).
const CURSOR_CLOUD_PAGE: usize = 18;
const FONT_CLOUD_PAGE: usize = 12;
/// Search looks at the whole catalog at once and fetches only the previews of
/// the top matches (and more as the user scrolls to them).
const CURSOR_SEARCH_BATCH: usize = 18;
const FONT_SEARCH_BATCH: usize = 8;
/// Loading spinner tick: it runs only while a cloud request is active.
const SPIN_TIMER: usize = 3;
const SPIN_MS: u32 = 70;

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
    fn SetWindowPos(
        hWnd: Hwnd,
        hWndInsertAfter: Hwnd,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: u32,
    ) -> i32;
    fn SetWindowLongPtrW(hWnd: Hwnd, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: Hwnd, nIndex: i32) -> isize;
    fn ScreenToClient(hWnd: Hwnd, lpPoint: *mut Point) -> i32;
    fn SetForegroundWindow(hWnd: Hwnd) -> i32;
    fn SetFocus(hWnd: Hwnd) -> Hwnd;
    fn GetFocus() -> Hwnd;
    fn GetParent(hWnd: Hwnd) -> Hwnd;
    fn IsWindow(hWnd: Hwnd) -> i32;
    fn SetWindowTextW(hWnd: Hwnd, lpString: *const u16) -> i32;
    fn GetWindowTextW(hWnd: Hwnd, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn GetWindowTextLengthW(hWnd: Hwnd) -> i32;
    fn GetWindowRect(hWnd: Hwnd, lpRect: *mut Rect) -> i32;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> *mut c_void;
    fn SetWindowRgn(hWnd: Hwnd, hRgn: *mut c_void, bRedraw: i32) -> i32;
    fn SetTimer(hWnd: Hwnd, nIDEvent: usize, uElapse: u32, lpTimerFunc: *mut c_void) -> usize;
    fn KillTimer(hWnd: Hwnd, uIDEvent: usize) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> Hbrush;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        char_set: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Hfont;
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
    /// Bottom row buttons.
    B0,
    B1,
    B2,
    Add,
    Remove,
    Minus,
    Plus,
    Slider,
    Preset(usize),
    Row(usize),
    Tile(usize),
    /// Star toggle on a cursor tile or font row: saves it as a favorite.
    Fav(usize),
    /// Draggable scrollbar of the Settings, Cursors or Fonts list.
    Scrollbar,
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
    B {
        x: x * s,
        y: y * s,
        w: w * s,
        h: h * s,
    }
}

/// One result sent by a cloud worker thread to the panel window.
enum CloudEvent {
    Cursors(Result<Vec<CloudItem>, String>),
    Fonts(Result<Vec<CloudItem>, String>),
    /// Preview PNGs for catalog indexes `start..end` (only the ones that
    /// passed the PNG check are in `items`); `got` is how many were settled
    /// (valid or permanently invalid). `end` is the new shown count: a page
    /// stops at the first network failure, so that index is retried later.
    CursorPreviews {
        end: usize,
        got: usize,
        items: Vec<(usize, Vec<u8>)>,
    },
    /// Font files for catalog indexes `start..end` that passed the font check.
    FontFiles {
        end: usize,
        got: usize,
        items: Vec<(usize, Vec<u8>)>,
    },
    /// Cursor previews fetched on demand for search matches anywhere in the
    /// catalog. `failed` indexes could not be downloaded and are not retried
    /// until the search text changes.
    CursorMatches {
        items: Vec<(usize, Vec<u8>)>,
        failed: Vec<usize>,
    },
    /// Font files fetched on demand for search matches anywhere in the catalog.
    FontMatches {
        items: Vec<(usize, Vec<u8>)>,
        failed: Vec<usize>,
    },
}

/// One tile in the cursor grid.
#[derive(Clone, PartialEq, Eq)]
enum CursorCell {
    Variant(usize),
    Library(String),
    Cloud(usize),
}

/// One row in the font list.
#[derive(Clone, PartialEq, Eq)]
enum FontRow {
    Builtin(usize),
    Custom(String),
    Cloud(usize),
}

/// Catalog fetch state of one cloud list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CloudState {
    Idle,
    Loading,
    Ready,
    Failed,
}

struct Panel {
    hwnd: Hwnd,
    owner: Hwnd,
    kind: Kind,
    scale: f32,
    pw: i32,
    ph: i32,
    lw: f32,
    hot: Hot,
    pressed: Hot,
    down: bool,
    /// Step button held down: keeps stepping on REPEAT_TIMER until release.
    repeat_hot: Hot,
    repeat_count: u32,
    dragging: bool,
    /// 0 = not dragging a scrollbar; 1 Settings, 2 Cursors, 3 Fonts.
    sb_drag: u8,
    /// Pointer offset inside the scrollbar thumb while dragging (logical px).
    sb_grab: f32,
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
    /// Search text of the Cursors and Fonts panels (empty = show everything).
    search: String,
    // ClientSettings
    flags: Vec<Flag>,
    saved: Vec<Flag>,
    sel: Option<usize>,
    scroll: usize,
    edit_dirty: bool,
    // Cursors
    cursor_png: Vec<u8>,
    /// Visible content box of `cursor_png` as canvas fractions (x0, y0, x1, y1).
    cursor_fit: Option<[f32; 4]>,
    c_size: u16,
    c_dragging: bool,
    c_scroll: usize,
    cells: Vec<(CursorCell, Bytes)>,
    /// Visible content box of each tile PNG, parallel to `cells`.
    cell_fits: Vec<Option<[f32; 4]>>,
    /// Paint cache: favorites, saved item counts and names, the active cursor
    /// source and default size, the active font, the saved text size and
    /// whether that font can be removed. Refreshed when settings or lists
    /// change, so painting never reads disk.
    fav_cursors: Vec<String>,
    fav_fonts: Vec<String>,
    saved_cursors: usize,
    saved_fonts: usize,
    saved_cursor_names: Vec<String>,
    saved_font_names: Vec<String>,
    c_src: CursorSource,
    c_default_px: u16,
    cur_font: String,
    saved_text_size: u8,
    can_remove_font: bool,
    cloud_rx: Arc<Mutex<Vec<CloudEvent>>>,
    cloud_cursors: Vec<CloudItem>,
    cloud_cursors_state: CloudState,
    cloud_cursors_shown: usize,
    cloud_previews: HashMap<usize, Bytes>,
    cursor_loading: bool,
    cursor_failed: HashSet<usize>,
    cursor_pending: Option<usize>,
    /// Search text of the in-flight cursor request, to detect a query change
    /// that landed while the batch was loading.
    cursor_fetch_query: String,
    // Fonts
    t_size: u8,
    t_dragging: bool,
    previews: Vec<Option<Arc<PrivateFont>>>,
    font_rows: Vec<FontRow>,
    f_scroll: usize,
    cloud_fonts: Vec<CloudItem>,
    cloud_fonts_state: CloudState,
    cloud_fonts_shown: usize,
    cloud_font_bytes: HashMap<usize, Bytes>,
    font_loading: bool,
    font_failed: HashSet<usize>,
    font_pending: Option<usize>,
    /// Search text of the in-flight font request, to detect a query change
    /// that landed while the batch was loading.
    font_fetch_query: String,
    // Loading spinner: tick phase and whether SPIN_TIMER is running.
    spin: u8,
    spinner_on: bool,
    // FPS cap
    value: u16,
    fps_pending: bool,
    // Miden summary
    sum_flags: String,
    sum_cursor: String,
    sum_font: String,
    sum_fps: String,
    sum_text: String,
    sum_overlay: bool,
}

fn panel_height(kind: Kind) -> f32 {
    match kind {
        Kind::Settings => 376.0,
        Kind::Cursors => 320.0,
        Kind::Fonts => 326.0,
        Kind::Fps => 256.0,
        Kind::App => 252.0,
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
    bx(s, lw - 34.0, 2.0, 28.0, 28.0)
}

fn row_btn(s: f32, lw: f32, y: f32, which: u8) -> B {
    match which {
        0 => bx(s, 16.0, y, 128.0, PANEL_BTN_H),
        1 => bx(s, 152.0, y, 128.0, PANEL_BTN_H),
        _ => bx(s, 288.0, y, lw - 304.0, PANEL_BTN_H),
    }
}

/// Three compact buttons in one row: Import, Export, Reset.
fn cursor_btn(s: f32, which: u8) -> B {
    match which {
        0 => bx(s, 16.0, CURSOR_BTN_Y, 126.0, PANEL_BTN_H),
        1 => bx(s, 150.0, CURSOR_BTN_Y, 126.0, PANEL_BTN_H),
        _ => bx(s, 284.0, CURSOR_BTN_Y, 140.0, PANEL_BTN_H),
    }
}

/// Three compact buttons in one row: Reset, Add font, Remove.
fn font_btn(s: f32, which: u8) -> B {
    match which {
        0 => bx(s, 16.0, FONT_BTN_Y, 88.0, PANEL_BTN_H),
        1 => bx(s, 112.0, FONT_BTN_Y, 142.0, PANEL_BTN_H),
        _ => bx(s, 262.0, FONT_BTN_Y, 162.0, PANEL_BTN_H),
    }
}

fn add_box(s: f32) -> B {
    bx(s, 376.0, 38.0, 22.0, 18.0)
}

fn remove_box(s: f32) -> B {
    bx(s, 400.0, 38.0, 22.0, 18.0)
}

fn slider_box(s: f32) -> B {
    bx(s, 16.0, 102.0, 408.0, 36.0)
}

/// Slider strip for the FPS cap: [-] track [+] with the knob between.
fn fps_minus_box(s: f32) -> B {
    bx(s, 16.0, 106.0, 30.0, 26.0)
}

fn fps_plus_box(s: f32) -> B {
    bx(s, 394.0, 106.0, 30.0, 26.0)
}

fn preset_box(s: f32, i: usize) -> B {
    let (x, w) = match i {
        0 => (16.0, 62.0),
        1 => (86.0, 66.0),
        2 => (160.0, 66.0),
        3 => (234.0, 66.0),
        _ => (308.0, 112.0),
    };
    bx(s, x, 150.0, w, 28.0)
}

// Cursors: remove button next to the active name and the size slider strip.
fn cursor_remove_box(s: f32) -> B {
    bx(s, 336.0, 40.0, 88.0, 24.0)
}

fn cursor_track_box(s: f32) -> B {
    bx(s, CS_X0 - 6.0, CS_Y - 13.0, CS_X1 - CS_X0 + 12.0, 26.0)
}

fn cursor_minus_box(s: f32) -> B {
    bx(s, 88.0, CS_Y - 11.0, 22.0, 22.0)
}

fn cursor_plus_box(s: f32) -> B {
    bx(s, 402.0, CS_Y - 11.0, 22.0, 22.0)
}

fn tile_box(s: f32, i: usize) -> B {
    let col = (i % TILE_COLS) as f32;
    let row = (i / TILE_COLS) as f32;
    bx(
        s,
        GRID_X + col * (TILE + TILE_GAP),
        GRID_Y + row * GRID_PITCH_Y,
        TILE,
        TILE,
    )
}

/// Text size strip in the Fonts panel: [-] track [+] with the knob between.
fn text_minus_box(s: f32) -> B {
    bx(s, 16.0, 232.0, 24.0, 24.0)
}

fn text_plus_box(s: f32) -> B {
    bx(s, 400.0, 232.0, 24.0, 24.0)
}

fn text_track_box(s: f32) -> B {
    // Symmetric around the rail (TS_X0..TS_X1): 14 px of slack on each side.
    bx(s, TS_X0 - 14.0, TS_Y - 12.0, TS_X1 - TS_X0 + 28.0, 24.0)
}

/// Star corner on cursor tile `k` (visible index): saves it as a favorite.
fn tile_star_box(s: f32, k: usize) -> B {
    let b = tile_box(s, k);
    let size = 18.0 * s;
    B {
        x: b.x + b.w - size - 0.5 * s,
        y: b.y + 0.5 * s,
        w: size,
        h: size,
    }
}

/// Star control on font row `k` (visible index): saves it as a favorite.
fn font_star_box(s: f32, lw: f32, k: usize) -> B {
    bx(
        s,
        lw - 40.0,
        FONT_LIST_Y + k as f32 * FONT_ROW_H + 3.0,
        24.0,
        FONT_ROW_H - 8.0,
    )
}

/// Smart search rank: lower is better. Every query word must appear in the
/// name. Exact name (0), name starts with the query (1), a word starts with it
/// (2), every word starts a word (3), then plain substring matches ordered by
/// where the first word appears. Empty query = 0.
fn search_rank(query: &str, name: &str) -> Option<i32> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let lower = name.to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    if !words.iter().all(|word| lower.contains(word)) {
        return None;
    }
    if lower == q {
        return Some(0);
    }
    if lower.starts_with(&q) {
        return Some(1);
    }
    let parts = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|p| !p.is_empty())
            .map(|p| p.to_string())
            .collect()
    };
    let lower_parts = parts(&lower);
    if lower_parts.iter().any(|p| p.starts_with(&q)) {
        return Some(2);
    }
    if words
        .iter()
        .all(|word| lower_parts.iter().any(|p| p.starts_with(word)))
    {
        return Some(3);
    }
    lower.find(words[0]).map(|pos| 100 + pos.min(900) as i32)
}

/// Geometry of the active list's scrollbar: (top, height, visible, total).
fn scroll_info(panel: &Panel) -> Option<(f32, f32, usize, usize)> {
    match panel.kind {
        Kind::Settings => Some((
            TABLE_Y + HEADER_H + 3.0,
            TABLE_H - HEADER_H - 6.0,
            VISIBLE_ROWS,
            panel.flags.len(),
        )),
        Kind::Cursors => Some((GRID_Y + 1.0, GRID_H - 2.0, GRID_ROWS, cursor_rows(panel))),
        Kind::Fonts => Some((
            FONT_LIST_Y + 1.0,
            FONT_ROW_H * FONT_ROWS as f32 - 4.0,
            FONT_ROWS,
            font_rows_count(panel),
        )),
        _ => None,
    }
}

fn list_scroll(panel: &Panel) -> usize {
    match panel.kind {
        Kind::Settings => panel.scroll,
        Kind::Cursors => panel.c_scroll,
        Kind::Fonts => panel.f_scroll,
        _ => 0,
    }
}

fn set_list_scroll(panel: &mut Panel, v: usize) {
    match panel.kind {
        Kind::Settings => panel.scroll = v,
        Kind::Cursors => panel.c_scroll = v,
        Kind::Fonts => panel.f_scroll = v,
        _ => {}
    }
}

/// Hit area of a list scrollbar: a 12 px strip along the right edge, wide
/// enough to grab with the mouse and drag up or down, and clear of the last
/// cursor tile, the font stars and the table.
fn scrollbar_hit(panel: &Panel) -> Option<B> {
    let (top, h, visible, total) = scroll_info(panel)?;
    if total <= visible {
        return None;
    }
    Some(bx(panel.scale, panel.lw - 12.0, top - 2.0, 12.0, h + 4.0))
}

/// Thumb height and thumb top of a list scrollbar (logical pixels).
fn scrollbar_thumb(top: f32, h: f32, visible: usize, total: usize, scroll: usize) -> (f32, f32) {
    let thumb_h = (h * visible as f32 / total.max(1) as f32).max(24.0).min(h);
    let max_scroll = total.saturating_sub(visible);
    let t = if max_scroll > 0 {
        (scroll as f32 / max_scroll as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (thumb_h, top + (h - thumb_h) * t)
}

/// Move the dragged scrollbar to the pointer position and update the list.
fn scrollbar_to(panel: &mut Panel, y_phys: f32) {
    let Some((top, h, visible, total)) = scroll_info(panel) else {
        return;
    };
    if total <= visible {
        return;
    }
    let s = panel.scale;
    let (thumb_h, _) = scrollbar_thumb(top, h, visible, total, list_scroll(panel));
    let ly = y_phys / s;
    let usable = (h - thumb_h).max(0.0);
    let want = (ly - panel.sb_grab - top).clamp(0.0, usable);
    let max_scroll = total - visible;
    let next = if usable > 0.0 {
        ((want / usable) * max_scroll as f32)
            .round()
            .clamp(0.0, max_scroll as f32) as usize
    } else {
        0
    };
    if next == list_scroll(panel) {
        return;
    }
    set_list_scroll(panel, next);
    match panel.kind {
        Kind::Settings => sync_settings_edits(panel),
        Kind::Cursors => {
            if next + GRID_ROWS >= total {
                cursor_auto_more(panel);
            }
            cursor_visible_more(panel);
        }
        Kind::Fonts => {
            fill_font_previews(panel);
            if next + FONT_ROWS >= total {
                fonts_auto_more(panel);
            }
            fonts_visible_more(panel);
        }
        _ => {}
    }
    invalidate(panel.hwnd);
}

/// Starting a scrollbar drag: remember the pointer offset inside the thumb.
fn scrollbar_grab(panel: &mut Panel, y_phys: f32) {
    let Some((top, h, visible, total)) = scroll_info(panel) else {
        return;
    };
    if total <= visible {
        return;
    }
    panel.sb_drag = match panel.kind {
        Kind::Settings => 1,
        Kind::Cursors => 2,
        Kind::Fonts => 3,
        _ => 0,
    };
    if panel.sb_drag == 0 {
        return;
    }
    if panel.kind == Kind::Settings {
        disarm_save(panel);
        let _ = settings_commit(panel);
    }
    let (thumb_h, thumb_top) = scrollbar_thumb(top, h, visible, total, list_scroll(panel));
    panel.sb_grab = (y_phys / panel.scale - thumb_top).clamp(0.0, thumb_h);
    panel.last_toast = None;
    panel.hot = Hot::Scrollbar;
    unsafe {
        SetCapture(panel.hwnd);
    }
    scrollbar_to(panel, y_phys);
}

/// Stored id of a cursor tile favorite (`aura`, `v:<n>` or `l:<slug>`).
fn cursor_cell_favorite_id(cell: &CursorCell) -> Option<String> {
    match cell {
        CursorCell::Variant(0) => Some("aura".to_string()),
        CursorCell::Variant(i) => Some(format!("v:{i}")),
        CursorCell::Library(slug) => Some(format!("l:{slug}")),
        CursorCell::Cloud(_) => None,
    }
}

fn tile_label(panel: &Panel, cell: &CursorCell) -> String {
    match cell {
        CursorCell::Variant(i) => payload::CURSOR_VARIANTS
            .get(*i)
            .map(|v| v.0.to_string())
            .unwrap_or_else(|| "Cursor".to_string()),
        CursorCell::Library(slug) => payload::cursor_name(slug),
        CursorCell::Cloud(idx) => panel
            .cloud_cursors
            .get(*idx)
            .map(|c| c.name.clone())
            .unwrap_or_default(),
    }
}

fn cursor_rows(panel: &Panel) -> usize {
    panel.cells.len().div_ceil(TILE_COLS)
}

fn font_rows_count(panel: &Panel) -> usize {
    panel.font_rows.len()
}

fn hit(panel: &Panel, x: f32, y: f32) -> Hot {
    let s = panel.scale;
    if close_box(s, panel.lw).has(x, y) {
        return Hot::Close;
    }
    let (lx, ly) = (x / s, y / s);
    match panel.kind {
        Kind::Settings => {
            if scrollbar_hit(panel).map(|b| b.has(x, y)).unwrap_or(false) {
                return Hot::Scrollbar;
            }
            for (i, hot) in [(0u8, Hot::B0), (1, Hot::B1), (2, Hot::B2)] {
                if row_btn(s, panel.lw, SETTINGS_BTN_Y, i).has(x, y) {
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
            if scrollbar_hit(panel).map(|b| b.has(x, y)).unwrap_or(false) {
                return Hot::Scrollbar;
            }
            // Button 0 Import (B0), 1 Export (B1), 2 Reset (B2).
            for (i, hot) in [(0u8, Hot::B0), (1, Hot::B1), (2, Hot::B2)] {
                if cursor_btn(s, i).has(x, y) {
                    return hot;
                }
            }
            if cursor_remove_box(s).has(x, y) {
                return Hot::Remove;
            }
            if cursor_track_box(s).has(x, y) {
                return Hot::Slider;
            }
            if cursor_minus_box(s).has(x, y) {
                return Hot::Minus;
            }
            if cursor_plus_box(s).has(x, y) {
                return Hot::Plus;
            }
            // The star corner on any tile toggles its favorite mark; it wins
            // over the tile pick underneath.
            for k in 0..GRID_ROWS * TILE_COLS {
                let i = panel.c_scroll * TILE_COLS + k;
                if panel.cells.get(i).is_some() && tile_star_box(s, k).has(x, y) {
                    return Hot::Fav(i);
                }
            }
            if lx >= GRID_X - 4.0
                && lx <= GRID_X + TILE_COLS as f32 * (TILE + TILE_GAP)
                && ly >= GRID_Y - 2.0
                && ly < GRID_Y + GRID_H + 2.0
            {
                let col = ((lx - GRID_X) / (TILE + TILE_GAP)) as usize;
                let row = ((ly - GRID_Y) / GRID_PITCH_Y) as usize;
                if col < TILE_COLS && row < GRID_ROWS {
                    let i = (panel.c_scroll + row) * TILE_COLS + col;
                    // Only the tile itself is clickable, not the gap beside it.
                    if i < panel.cells.len()
                        && tile_box(
                            s,
                            i % TILE_COLS + (i / TILE_COLS - panel.c_scroll) * TILE_COLS,
                        )
                        .has(x, y)
                    {
                        return Hot::Tile(i);
                    }
                }
            }
            Hot::None
        }
        Kind::Fonts => {
            if scrollbar_hit(panel).map(|b| b.has(x, y)).unwrap_or(false) {
                return Hot::Scrollbar;
            }
            for (i, hot) in [(0u8, Hot::B0), (1, Hot::B1), (2, Hot::Remove)] {
                if font_btn(s, i).has(x, y) {
                    return hot;
                }
            }
            if text_track_box(s).has(x, y) {
                return Hot::Slider;
            }
            if text_minus_box(s).has(x, y) {
                return Hot::Minus;
            }
            if text_plus_box(s).has(x, y) {
                return Hot::Plus;
            }
            // The star on every row toggles its favorite mark; it wins over
            // the row pick underneath.
            for k in 0..FONT_ROWS {
                let i = panel.f_scroll + k;
                if panel.font_rows.get(i).is_some() && font_star_box(s, panel.lw, k).has(x, y) {
                    return Hot::Fav(i);
                }
            }
            if lx >= 12.0
                && lx <= panel.lw - 12.0
                && ly >= FONT_LIST_Y
                && ly < FONT_LIST_Y + FONT_ROW_H * FONT_ROWS as f32
            {
                let i = panel.f_scroll + ((ly - FONT_LIST_Y) / FONT_ROW_H) as usize;
                if i < font_rows_count(panel) {
                    return Hot::Row(i);
                }
            }
            Hot::None
        }
        Kind::Fps => {
            if bx(s, 16.0, FPS_RESET_Y, 110.0, PANEL_BTN_H).has(x, y) {
                return Hot::B0;
            }
            if fps_minus_box(s).has(x, y) {
                return Hot::Minus;
            }
            if fps_plus_box(s).has(x, y) {
                return Hot::Plus;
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
            for (b, hot) in [
                (row_btn(s, panel.lw, APP_BTN_Y, 0), Hot::B0),
                (row_btn(s, panel.lw, APP_BTN_Y, 1), Hot::B1),
                (row_btn(s, panel.lw, APP_BTN_Y, 2), Hot::B2),
            ] {
                if b.has(x, y) {
                    return hot;
                }
            }
            // The "Performance stats" row (index 5) toggles the overlay.
            if lx >= 14.0 && lx <= panel.lw - 14.0 && ly >= 155.0 && ly <= 181.0 {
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
    FontImport,
    BundleImport,
}

fn pick_file(owner: Hwnd, kind: FileKind) -> Option<String> {
    let (label, pattern, title, ext, save, name) = match kind {
        FileKind::SettingsImport => (
            "JSON files (*.json)",
            "*.json",
            "Import ClientSettings",
            "json",
            false,
            "",
        ),
        FileKind::SettingsExport => (
            "JSON files (*.json)",
            "*.json",
            "Export ClientSettings",
            "json",
            true,
            "ClientAppSettings.json",
        ),
        FileKind::CursorImport => (
            "PNG image (*.png)",
            "*.png",
            "Import cursor",
            "png",
            false,
            "",
        ),
        FileKind::CursorExport => (
            "PNG image (*.png)",
            "*.png",
            "Export cursor",
            "png",
            true,
            "Cursor.png",
        ),
        FileKind::FontImport => (
            "Font files (*.ttf;*.otf)",
            "*.ttf;*.otf",
            "Add font",
            "ttf",
            false,
            "",
        ),
        FileKind::BundleImport => (
            "Miden settings (*.json)",
            "*.json",
            "Import Miden settings",
            "json",
            false,
            "",
        ),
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
    ofn.flags = OFN_EXPLORER
        | OFN_PATHMUSTEXIST
        | OFN_NOCHANGEDIR
        | OFN_HIDEREADONLY
        | if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST
        };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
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

/// Fit the visible content of a PNG (not its transparent canvas padding)
/// inside a logical box, centered, keeping its aspect ratio. A pointer cursor
/// carries a larger canvas around its tip and body, so fitting the canvas
/// would shrink it next to the rings and dots.
fn draw_fit_content(
    p: &Painter,
    bytes: &[u8],
    fit: Option<[f32; 4]>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> bool {
    let s = p.scale;
    let (iw, ih) = png_dims(bytes);
    let [fx0, fy0, fx1, fy1] = fit.unwrap_or([0.0, 0.0, 1.0, 1.0]);
    let cw = ((fx1 - fx0) * iw).max(1.0);
    let ch = ((fy1 - fy0) * ih).max(1.0);
    let k = (w / cw).min(h / ch);
    let cx = (fx0 + fx1) * 0.5 * iw;
    let cy = (fy0 + fy1) * 0.5 * ih;
    p.draw_png(
        bytes,
        (x + w / 2.0 - cx * k) * s,
        (y + h / 2.0 - cy * k) * s,
        iw * k * s,
        ih * k * s,
    )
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

/// Value classes the table colours: booleans (True / False) and numbers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ValTone {
    On,
    Off,
    Num,
    Plain,
}

fn value_tone(v: &Value) -> ValTone {
    let text = v.text();
    let lower = text.trim().to_ascii_lowercase();
    match lower.as_str() {
        "true" => ValTone::On,
        "false" => ValTone::Off,
        _ => {
            if lower.parse::<f64>().is_ok() {
                ValTone::Num
            } else {
                ValTone::Plain
            }
        }
    }
}

/// True/False read green/red, numbers blue; plain text stays neutral.
fn value_color(v: &Value, selected: bool) -> u32 {
    match value_tone(v) {
        ValTone::On => C_GOOD,
        ValTone::Off => C_BAD,
        ValTone::Num => C_NUM,
        ValTone::Plain => {
            if selected {
                0xFFCFCFCF
            } else {
                0xFFA6A6A6
            }
        }
    }
}

/// True when a flag reads as switched on: True, a non-zero number, or any
/// non-empty text.
fn flag_on(v: &Value) -> bool {
    match value_tone(v) {
        ValTone::On => true,
        ValTone::Off => false,
        ValTone::Num => v
            .text()
            .trim()
            .parse::<f64>()
            .map(|n| n != 0.0)
            .unwrap_or(false),
        ValTone::Plain => !v.text().trim().is_empty(),
    }
}

/// The opposite value for a True/False flag; None for anything else.
fn toggled_value(v: &Value) -> Option<Value> {
    match value_tone(v) {
        ValTone::On => Some(Value::Text("False".to_string())),
        ValTone::Off => Some(Value::Text("True".to_string())),
        _ => None,
    }
}

/// Count of flags that read as switched on.
fn flags_on(flags: &[Flag]) -> usize {
    flags.iter().filter(|f| flag_on(&f.value)).count()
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
        SetWindowPos(
            panel.edit_a,
            ptr::null_mut(),
            (EDIT_KEY_X * s) as i32,
            y,
            (EDIT_KEY_W * s) as i32,
            (21.0 * s) as i32,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        SetWindowPos(
            panel.edit_b,
            ptr::null_mut(),
            (EDIT_VALUE_X * s) as i32,
            y,
            (EDIT_VALUE_W * s) as i32,
            (21.0 * s) as i32,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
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
    if panel
        .flags
        .iter()
        .enumerate()
        .any(|(j, f)| j != i && f.key.eq_ignore_ascii_case(&key))
    {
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
    let sel_key = panel
        .sel
        .and_then(|i| panel.flags.get(i).map(|f| f.key.clone()));
    match payload::save_flags(&panel.flags) {
        Ok(()) => {
            panel.saved = payload::effective_flags();
            panel.flags = panel.saved.clone();
            panel.sel = sel_key.and_then(|k| panel.flags.iter().position(|f| f.key == k));
            panel.scroll = panel
                .scroll
                .min(panel.flags.len().saturating_sub(VISIBLE_ROWS));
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
            SetFocus(if value_side {
                panel.edit_b
            } else {
                panel.edit_a
            });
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
            SetFocus(if value_side {
                panel.edit_b
            } else {
                panel.edit_a
            });
        }
    }
    invalidate(panel.hwnd);
}

/// A click on a table row. On the value side of an unselected True/False row
/// it flips the flag at once (no editor needed); any other click opens the
/// row for editing as before.
fn row_click(panel: &mut Panel, row: usize, x_phys: f32) {
    if row >= panel.flags.len() {
        return;
    }
    let logical_x = x_phys / panel.scale;
    if panel.sel != Some(row) && logical_x >= VALUE_X - 8.0 {
        if let Some(next) = toggled_value(&panel.flags[row].value) {
            let key = panel.flags[row].key.clone();
            if apply_settings_edits(panel) == Err(()) {
                return;
            }
            let Some(i) = panel.flags.iter().position(|f| f.key == key) else {
                return;
            };
            if panel.flags[i].value == next {
                return;
            }
            panel.flags[i].value = next.clone();
            panel.sel = None;
            panel.edit_dirty = false;
            hide_settings_edits(panel);
            panel.last_toast = None;
            settings_save_now(panel);
            if panel.tone == Tone::Good {
                let verb = if matches!(value_tone(&next), ValTone::On) {
                    "on"
                } else {
                    "off"
                };
                say(
                    panel,
                    &format!("{key} · {verb} · saved and applied."),
                    Tone::Good,
                );
            }
            return;
        }
    }
    select_row(panel, row, x_phys);
}

fn add_flag(panel: &mut Panel) {
    disarm_save(panel);
    if apply_settings_edits(panel) == Err(()) {
        return;
    }
    let mut n = 1usize;
    let key = loop {
        let k = if n == 1 {
            "NewFlag".to_string()
        } else {
            format!("NewFlag{n}")
        };
        if !panel.flags.iter().any(|f| f.key.eq_ignore_ascii_case(&k)) {
            break k;
        }
        n += 1;
    };
    panel.flags.push(Flag {
        key: key.clone(),
        value: Value::Text("True".to_string()),
    });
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
                    panel.last_toast = Some(Toast::temp(
                        "Default ClientSettings restored and locked in.",
                        Tone::Good,
                    ));
                    say(
                        panel,
                        "Default profile restored, applied and locked.",
                        Tone::Good,
                    );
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
    let Some(path) = pick_file(panel.hwnd, FileKind::SettingsImport) else {
        return;
    };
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
                say(
                    panel,
                    &format!("Imported {} · applied and locked.", flag_label(n)),
                    Tone::Good,
                );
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
    let Some(path) = pick_file(panel.hwnd, FileKind::SettingsExport) else {
        return;
    };
    let text = payload::flags_text(&panel.flags);
    match fs::write(&path, text.as_bytes()) {
        Ok(()) => say(
            panel,
            &format!("Exported {} · sorted JSON.", flag_label(panel.flags.len())),
            Tone::Good,
        ),
        Err(_) => say(panel, "Could not write the file.", Tone::Bad),
    }
}

// ---------- Cursors actions ----------

/// The PNG shown as the active cursor: the saved, fitted PNG when there is
/// one, else the default cursor fitted to its saved size.
fn cursor_active_png() -> Vec<u8> {
    payload::saved_cursor().unwrap_or_else(|| payload::cursor_bytes(payload::CURSOR_SLOTS[0]))
}

fn cursor_active_name() -> String {
    payload::cursor_source().label()
}

fn cursor_cell_active(src: &CursorSource, cell: &CursorCell) -> bool {
    match (src, cell) {
        (CursorSource::Aura, CursorCell::Variant(0)) => true,
        (CursorSource::Variant(a), CursorCell::Variant(b)) => a == b,
        (CursorSource::Library(a), CursorCell::Library(b)) => a == b,
        _ => false,
    }
}

/// Sort key for the cursor tiles and font rows: favorites first in saved
/// order (0), then the active pick (1), then everything else (2), with the
/// search rank breaking ties inside each group.
fn pick_sort_key(fav_pos: i32, is_active: bool, rank: i32) -> (u8, i32, i32) {
    if fav_pos != i32::MAX {
        (0, fav_pos, rank)
    } else if is_active {
        (1, 0, rank)
    } else {
        (2, 0, rank)
    }
}

/// Re-read the active cursor, the saved library and the shown cloud previews
/// into the panel's cached grid, filtered by the search text.
fn refresh_cursor_view(panel: &mut Panel) {
    panel.c_src = payload::cursor_source();
    panel.c_default_px = payload::default_cursor_size();
    panel.cursor_png = cursor_active_png();
    panel.cursor_fit = miden_core::png::content_fit(&panel.cursor_png);
    panel.c_size = payload::cursor_size();
    let query = panel.search.clone();
    // Favorites sort first (0) in their saved order, then the active cursor
    // (1), then every other tile (2), each group by search rank. A cloud
    // favorite is saved to the library first, so it keeps its star and its
    // top place after a restart. Picking a new cursor moves it just below the
    // favorites at once.
    let favorites = payload::cursor_favorites();
    let library = payload::cursor_library();
    panel.fav_cursors = favorites.clone();
    panel.saved_cursors = library.len();
    panel.saved_cursor_names = library
        .iter()
        .map(|e| e.name.to_ascii_lowercase())
        .collect();
    let saved_names = panel.saved_cursor_names.clone();
    let fav_pos = |cell: &CursorCell| -> i32 {
        cursor_cell_favorite_id(cell)
            .and_then(|id| favorites.iter().position(|f| *f == id))
            .map(|i| i as i32)
            .unwrap_or(i32::MAX)
    };
    let active = panel.c_src.clone();
    let sort_key = |cell: &CursorCell, rank: i32| -> (u8, i32, i32) {
        pick_sort_key(fav_pos(cell), cursor_cell_active(&active, cell), rank)
    };
    let mut ranked: Vec<((u8, i32, i32), CursorCell, Bytes)> = Vec::new();
    for (i, (name, png)) in payload::CURSOR_VARIANTS.iter().enumerate() {
        if let Some(rank) = search_rank(&query, name) {
            let cell = CursorCell::Variant(i);
            let key = sort_key(&cell, rank);
            ranked.push((key, cell, Arc::new(png.to_vec())));
        }
    }
    for entry in library {
        let Some(rank) = search_rank(&query, &entry.name) else {
            continue;
        };
        let png = Arc::new(payload::library_cursor_bytes(&entry.slug).unwrap_or_default());
        let cell = CursorCell::Library(entry.slug);
        let key = sort_key(&cell, rank);
        ranked.push((key, cell, png));
    }
    // With a search, match against the whole cloud catalog as soon as it is
    // in memory; only the previews of the best matches are fetched. Without a
    // search, the pages scrolled into view so far make up the cloud tiles.
    let searching = !query.trim().is_empty();
    let shown = panel.cloud_cursors_shown.min(panel.cloud_cursors.len());
    let limit = if searching && panel.cloud_cursors_state == CloudState::Ready {
        panel.cloud_cursors.len()
    } else {
        shown
    };
    for idx in 0..limit {
        let name = panel
            .cloud_cursors
            .get(idx)
            .map(|c| c.name.as_str())
            .unwrap_or("");
        let Some(rank) = search_rank(&query, name) else {
            continue;
        };
        // A cloud cursor already saved in the library shows once, as its
        // library tile, so a starred favorite never appears twice.
        if saved_names.iter().any(|n| *n == name.to_ascii_lowercase()) {
            continue;
        }
        let png = panel.cloud_previews.get(&idx).cloned().unwrap_or_default();
        let cell = CursorCell::Cloud(idx);
        let key = sort_key(&cell, rank);
        ranked.push((key, cell, png));
    }
    ranked.sort_by_key(|item| item.0);
    panel.cells = ranked
        .into_iter()
        .map(|(_, cell, png)| (cell, png))
        .collect();
    panel.cell_fits = panel
        .cells
        .iter()
        .map(|(_, png)| miden_core::png::content_fit(png))
        .collect();
    let max_scroll = cursor_rows(panel).saturating_sub(GRID_ROWS);
    panel.c_scroll = panel.c_scroll.min(max_scroll);
}

/// Toggle the star on a cursor tile. Favorites move to the top of the grid and
/// stay saved in miden.json across restarts. A cloud cursor is first saved to
/// the library so its favorite survives a restart too.
fn cursor_toggle_favorite(panel: &mut Panel, index: usize) {
    let Some((cell, png)) = panel.cells.get(index).cloned() else {
        return;
    };
    if matches!(cell, CursorCell::Variant(i) if i == miden_core::assets::ROBLOX_CURSOR) {
        panel.last_toast = None;
        say(panel, "Roblox Default stays pinned first.", Tone::Neutral);
        return;
    }
    let mut favorites = payload::cursor_favorites();
    let id = match &cell {
        CursorCell::Cloud(idx) => {
            let Some(item) = panel.cloud_cursors.get(*idx).cloned() else {
                return;
            };
            // Saved earlier (starred before, or by hand): toggle that library
            // favorite instead of saving a second copy.
            if let Some(existing) = payload::cursor_library()
                .into_iter()
                .find(|e| e.name.eq_ignore_ascii_case(&item.name))
            {
                format!("l:{}", existing.slug)
            } else {
                if png.is_empty() {
                    panel.last_toast = None;
                    say(panel, "That preview is still downloading.", Tone::Neutral);
                    return;
                }
                match payload::add_cloud_library_cursor(&item.name, &png) {
                    Ok(slug) => format!("l:{slug}"),
                    Err(e) => {
                        panel.last_toast = None;
                        say_parts(panel, &["Not saved: ", e], Tone::Bad);
                        return;
                    }
                }
            }
        }
        other => match cursor_cell_favorite_id(other) {
            Some(id) => id,
            None => return,
        },
    };
    let name = tile_label(panel, &cell);
    let was_fav = favorites.iter().any(|f| f == &id);
    if was_fav {
        favorites.retain(|f| f != &id);
    } else if favorites.len() < 500 {
        favorites.push(id);
    }
    match payload::set_cursor_favorites(&favorites) {
        Ok(()) => {
            refresh_cursor_view(panel);
            // Favorites live at the top: show the top of the grid again.
            panel.c_scroll = 0;
            panel.last_toast = None;
            let msg = if was_fav {
                format!("{name} · removed from favorites.")
            } else {
                format!("{name} · saved as favorite.")
            };
            say(panel, &msg, Tone::Good);
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not saved: ", e], Tone::Bad);
        }
    }
}

/// Matching cloud cursor indexes whose previews are not loaded yet, best
/// search ranks first. `priority` is tried first (a clicked tile).
fn cursor_search_candidates(panel: &Panel, limit: usize, priority: Option<usize>) -> Vec<usize> {
    let q = &panel.search;
    if q.trim().is_empty() || panel.cloud_cursors_state != CloudState::Ready {
        return Vec::new();
    }
    let mut ranked: Vec<(i32, usize)> = panel
        .cloud_cursors
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| {
            if panel.cloud_previews.contains_key(&idx) || panel.cursor_failed.contains(&idx) {
                return None;
            }
            let rank = search_rank(q, &item.name)?;
            if panel
                .saved_cursor_names
                .iter()
                .any(|n| *n == item.name.to_ascii_lowercase())
            {
                return None;
            }
            Some((rank, idx))
        })
        .collect();
    ranked.sort_by_key(|&(rank, idx)| (rank, idx));
    let mut out = Vec::with_capacity(limit);
    if let Some(idx) = priority {
        if idx < panel.cloud_cursors.len() && !out.contains(&idx) {
            out.push(idx);
        }
    }
    for (_, idx) in ranked {
        if out.len() >= limit {
            break;
        }
        if !out.contains(&idx) {
            out.push(idx);
        }
    }
    out
}

/// Fetch previews for the next search-matched cloud cursors. The catalog is
/// already in memory, so a match near the end loads in one request instead of
/// downloading every page before it.
fn cursor_search_more(panel: &mut Panel, priority: Option<usize>) {
    if panel.cursor_loading || panel.search.trim().is_empty() {
        return;
    }
    if matches!(
        panel.cloud_cursors_state,
        CloudState::Idle | CloudState::Failed
    ) {
        start_cursor_catalog(panel);
        sync_spinner(panel);
        return;
    }
    if panel.cloud_cursors_state != CloudState::Ready {
        return;
    }
    let idxs = cursor_search_candidates(panel, CURSOR_SEARCH_BATCH, priority);
    if idxs.is_empty() {
        sync_spinner(panel);
        return;
    }
    let catalog = panel.cloud_cursors.clone();
    panel.cursor_loading = true;
    panel.cursor_fetch_query = panel.search.clone();
    invalidate(panel.hwnd);
    spawn_cloud(panel, move || {
        let mut items = Vec::new();
        let mut failed = Vec::new();
        for chunk in idxs.chunks(6) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|&idx| {
                        let item = catalog.get(idx).cloned();
                        scope.spawn(move || match item {
                            Some(item) => (idx, cloud::download_cursor_preview_checked(&item)),
                            None => (idx, cloud::Downloaded::Invalid),
                        })
                    })
                    .collect();
                for handle in handles {
                    match handle.join() {
                        Ok((idx, cloud::Downloaded::Valid(png))) => items.push((idx, png)),
                        Ok((idx, _)) => failed.push(idx),
                        Err(_) => {}
                    }
                }
            });
        }
        CloudEvent::CursorMatches { items, failed }
    });
    sync_spinner(panel);
}

/// Search text changed in Cursors: refilter the whole catalog at once, go back
/// to the first row and fetch only the previews of the top matches.
fn cursor_search_changed(panel: &mut Panel) {
    panel.c_scroll = 0;
    panel.cursor_failed.clear();
    panel.cursor_pending = None;
    refresh_cursor_view(panel);
    if panel.search.trim().is_empty() {
        if matches!(
            panel.cloud_cursors_state,
            CloudState::Idle | CloudState::Failed
        ) {
            start_cursor_catalog(panel);
        }
        if panel.cloud_cursors_state == CloudState::Ready
            && !panel.cursor_loading
            && panel.cloud_cursors_shown == 0
            && !panel.cloud_cursors.is_empty()
        {
            request_cursor_page(panel);
        }
    } else {
        cursor_search_more(panel, None);
    }
    sync_spinner(panel);
    invalidate(panel.hwnd);
}

/// Make a cursor change, push it to Roblox and lock it in. On any failure
/// the saved cursor state is put back exactly as it was.
fn cursor_commit<F: FnOnce() -> Result<(), &'static str>>(
    panel: &mut Panel,
    label: &str,
    change: F,
) {
    let snap = payload::cursor_snapshot();
    let backup = exe_backup();
    let result: Result<(), String> = (|| {
        change().map_err(|e| e.to_string())?;
        apply_payload_to(&backup).map(|_| ()).map_err(|e| e)
    })();
    match result {
        Ok(()) => {
            refresh_cursor_view(panel);
            // The picked cursor now sits just below the favorites: show the top.
            panel.c_scroll = 0;
            panel.last_toast = Some(Toast::temp(&format!("Cursor set to {label}."), Tone::Good));
            say(panel, &format!("{label} · applied and locked."), Tone::Good);
        }
        Err(e) => {
            let _ = payload::restore_cursor_snapshot(&snap);
            refresh_cursor_view(panel);
            panel.last_toast = None;
            say_parts(panel, &["Not applied: ", &e], Tone::Bad);
        }
    }
}

/// Save a downloaded cloud cursor to the library and make it active.
fn cursor_apply_cloud(panel: &mut Panel, idx: usize, png: &[u8]) {
    let Some(item) = panel.cloud_cursors.get(idx).cloned() else {
        return;
    };
    match payload::add_cloud_library_cursor(&item.name, png) {
        Ok(slug) => {
            let name = item.name.clone();
            cursor_commit(panel, &name, || payload::select_cursor_library(&slug));
            refresh_cursor_view(panel);
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not saved: ", &e], Tone::Bad);
        }
    }
}

/// Pick one tile of the grid: a bundled variant, a saved library cursor or
/// a cloud cursor (its preview is fetched on demand when needed).
fn cursor_pick(panel: &mut Panel, index: usize) {
    let Some((cell, png)) = panel.cells.get(index).cloned() else {
        return;
    };
    let active = payload::cursor_source();
    if cursor_cell_active(&active, &cell) {
        panel.last_toast = None;
        invalidate(panel.hwnd);
        return;
    }
    match cell {
        CursorCell::Variant(i) => {
            let Some((name, _)) = payload::CURSOR_VARIANTS.get(i) else {
                return;
            };
            let name = (*name).to_string();
            cursor_commit(panel, &name, || payload::select_cursor_variant(i));
        }
        CursorCell::Library(slug) => {
            let name = payload::cursor_name(&slug);
            cursor_commit(panel, &name, || payload::select_cursor_library(&slug));
        }
        CursorCell::Cloud(idx) => {
            if png.is_empty() {
                let Some(name) = panel.cloud_cursors.get(idx).map(|c| c.name.clone()) else {
                    return;
                };
                panel.cursor_pending = Some(idx);
                panel.cursor_failed.remove(&idx);
                panel.last_toast = None;
                if matches!(
                    panel.cloud_cursors_state,
                    CloudState::Idle | CloudState::Failed
                ) {
                    start_cursor_catalog(panel);
                } else if panel.cloud_cursors_state == CloudState::Ready {
                    cursor_search_more(panel, Some(idx));
                }
                say(panel, &format!("Loading {name}…"), Tone::Neutral);
                sync_spinner(panel);
                invalidate(panel.hwnd);
                return;
            }
            // The preview bytes were already checked as a real PNG: save them
            // in the library and make the new entry active.
            cursor_apply_cloud(panel, idx, &png);
        }
    }
}

/// Remove the active saved cursor (a library entry or a legacy custom PNG)
/// and bring the default cursor back. Bundled cursors cannot be removed.
fn cursor_remove(panel: &mut Panel) {
    let def_name = payload::default_cursor_source().label();
    match payload::cursor_source() {
        CursorSource::Library(slug) => {
            let name = payload::cursor_name(&slug);
            if payload::library_cursor_is_cloud(&slug) {
                // Cloud cursors only hide for this session: the PNG stays saved
                // and is back in the grid after Miden restarts.
                let snap = payload::cursor_snapshot();
                let backup = exe_backup();
                let result: Result<(), String> = (|| {
                    payload::select_cursor_default().map_err(|e| e.to_string())?;
                    apply_payload_to(&backup).map(|_| ()).map_err(|e| e)
                })();
                match result {
                    Ok(()) => {
                        payload::hide_cursor_this_session(&slug);
                        refresh_cursor_view(panel);
                        panel.last_toast = Some(Toast::temp(
                            &format!("Removed {name} for now · returns on restart."),
                            Tone::Good,
                        ));
                        say(panel, &format!("Removed {name} for now · {def_name} applied · it returns when Miden restarts."), Tone::Good);
                    }
                    Err(e) => {
                        let _ = payload::restore_cursor_snapshot(&snap);
                        let _ = apply_payload_to(&backup);
                        refresh_cursor_view(panel);
                        panel.last_toast = None;
                        say_parts(panel, &["Not removed: ", &e], Tone::Bad);
                    }
                }
                return;
            }
            let raw = payload::library_cursor_bytes(&slug);
            let snap = payload::cursor_snapshot();
            let backup = exe_backup();
            let result: Result<(), String> = (|| {
                payload::remove_library_cursor(&slug).map_err(|e| e.to_string())?;
                // A removed library cursor is no longer a favorite either.
                let id = format!("l:{slug}");
                let favs = payload::cursor_favorites();
                if favs.iter().any(|f| f == &id) {
                    let kept: Vec<String> = favs.into_iter().filter(|f| f != &id).collect();
                    let _ = payload::set_cursor_favorites(&kept);
                }
                apply_payload_to(&backup).map(|_| ()).map_err(|e| e)
            })();
            match result {
                Ok(()) => {
                    refresh_cursor_view(panel);
                    panel.last_toast = Some(Toast::temp(&format!("Removed {name}."), Tone::Good));
                    say(
                        panel,
                        &format!("Removed {name} · {def_name} applied."),
                        Tone::Good,
                    );
                }
                Err(e) => {
                    // Put the cursor back: restore the active state, then the
                    // library file if the apply step was the one that failed.
                    let _ = payload::restore_cursor_snapshot(&snap);
                    if let Some(raw) = raw {
                        let _ = payload::add_library_cursor(&name, &raw);
                        let _ = payload::select_cursor_library(&slug);
                        let _ = apply_payload_to(&backup);
                    }
                    refresh_cursor_view(panel);
                    panel.last_toast = None;
                    say_parts(panel, &["Not removed: ", &e], Tone::Bad);
                }
            }
        }
        CursorSource::Custom => {
            cursor_commit(panel, &def_name, || payload::select_cursor_default())
        }
        _ => {
            panel.last_toast = None;
            say(
                panel,
                "Bundled cursors cannot be removed · pick a saved or cloud cursor first.",
                Tone::Neutral,
            );
        }
    }
}

/// Save a new cursor size and re-fit the active cursor to it right away.
fn cursor_try_size(panel: &mut Panel, px: u16) {
    let px = px.clamp(payload::CURSOR_SIZE_MIN, payload::CURSOR_SIZE_MAX);
    let old = payload::cursor_size();
    if px == old {
        panel.c_size = old;
        invalidate(panel.hwnd);
        return;
    }
    let snap = payload::cursor_snapshot();
    let backup = exe_backup();
    let result: Result<(), String> = (|| {
        payload::set_cursor_size(px).map_err(|e| e.to_string())?;
        apply_payload_to(&backup).map(|_| ()).map_err(|e| e)
    })();
    match result {
        Ok(()) => {
            refresh_cursor_view(panel);
            panel.last_toast = None;
            if px == payload::default_cursor_size() {
                say(
                    panel,
                    &format!("Cursor size {px} px · the default size."),
                    Tone::Good,
                );
            } else {
                say(
                    panel,
                    &format!("Cursor size {px} px · every cursor is fitted to it."),
                    Tone::Good,
                );
            }
        }
        Err(e) => {
            let _ = payload::restore_cursor_snapshot(&snap);
            let _ = payload::set_cursor_size(old);
            refresh_cursor_view(panel);
            panel.last_toast = None;
            say_parts(panel, &["Not applied: ", &e], Tone::Bad);
        }
    }
}

fn cursor_ratio(px: u16) -> f32 {
    let lo = payload::CURSOR_SIZE_MIN as f32;
    let hi = payload::CURSOR_SIZE_MAX as f32;
    ((px as f32).clamp(lo, hi) - lo) / (hi - lo)
}

fn cursor_slider_to(panel: &mut Panel, x_phys: f32) {
    let lx = (x_phys / panel.scale).clamp(CS_X0, CS_X1);
    let t = (lx - CS_X0) / (CS_X1 - CS_X0);
    let span = (payload::CURSOR_SIZE_MAX - payload::CURSOR_SIZE_MIN) as f32;
    let v = (payload::CURSOR_SIZE_MIN as f32 + (t * span).round()) as u16;
    let v = v.clamp(payload::CURSOR_SIZE_MIN, payload::CURSOR_SIZE_MAX);
    if v != panel.c_size {
        panel.c_size = v;
        invalidate(panel.hwnd);
    }
}

fn cursor_import(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::CursorImport) else {
        return;
    };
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
    let hint = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported")
        .to_string();
    match payload::add_library_cursor(&hint, &data) {
        Ok(slug) => {
            let name = payload::cursor_name(&slug);
            cursor_commit(panel, &name, || payload::select_cursor_library(&slug));
            if panel.tone == Tone::Good {
                say(
                    panel,
                    &format!("{name} · imported, fitted and applied."),
                    Tone::Good,
                );
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not imported: ", e], Tone::Bad);
        }
    }
}

fn cursor_export(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::CursorExport) else {
        return;
    };
    let bytes = cursor_active_png();
    match fs::write(&path, &bytes) {
        Ok(()) => say(
            panel,
            "Exported the active cursor at its fitted size.",
            Tone::Good,
        ),
        Err(_) => say(panel, "Could not write the file.", Tone::Bad),
    }
}

/// Reset the cursor to the default (anonymous 45) and the cursor size to its default.
fn cursor_reset(panel: &mut Panel) {
    let old_px = payload::cursor_size();
    let def_px = payload::default_cursor_size();
    let src = payload::cursor_source();
    let def_src = payload::default_cursor_source();
    let def_name = def_src.label();
    if src == def_src && old_px == def_px {
        panel.last_toast = None;
        say(
            panel,
            &format!("{def_name} at {def_px} px is already active."),
            Tone::Neutral,
        );
        return;
    }
    let snap = payload::cursor_snapshot();
    let backup = exe_backup();
    let result: Result<(), String> = (|| {
        if old_px != def_px {
            payload::set_cursor_size(def_px).map_err(|e| e.to_string())?;
        }
        payload::select_cursor_default().map_err(|e| e.to_string())?;
        apply_payload_to(&backup).map(|_| ()).map_err(|e| e)
    })();
    match result {
        Ok(()) => {
            refresh_cursor_view(panel);
            panel.c_scroll = 0;
            panel.last_toast = Some(Toast::temp(
                &format!("Cursor reset · {def_name} · {def_px} px."),
                Tone::Good,
            ));
            say(
                panel,
                &format!("Reset · {def_name} and {def_px} px applied and locked."),
                Tone::Good,
            );
        }
        Err(e) => {
            let _ = payload::restore_cursor_snapshot(&snap);
            if old_px != def_px {
                let _ = payload::set_cursor_size(old_px);
            }
            let _ = apply_payload_to(&backup);
            refresh_cursor_view(panel);
            panel.last_toast = None;
            say_parts(panel, &["Not reset: ", &e], Tone::Bad);
        }
    }
}

// ---------- Cloud library (worker threads) ----------

/// Cloud catalog lists stay in memory for the session, so reopening a panel
/// does not fetch the list again.
/// Shared downloaded bytes: panel maps and session caches hold one copy.
type Bytes = Arc<Vec<u8>>;
static CURSOR_CLOUD_CACHE: Mutex<Option<Vec<CloudItem>>> = Mutex::new(None);
static FONT_CLOUD_CACHE: Mutex<Option<Vec<CloudItem>>> = Mutex::new(None);
/// Cursor previews are tiny PNGs (at most one per catalog cursor) and stay for
/// the session so reopening Cursors is instant.
static CURSOR_PREVIEW_CACHE: Mutex<Option<(usize, HashMap<usize, Bytes>)>> = Mutex::new(None);
/// Only the first font page stays cached for instant reopening. Later font
/// files live in the open Fonts panel and are released when it closes, so
/// scrolling or searching many fonts cannot grow session memory without limit.
static FONT_FILE_CACHE: Mutex<Option<(usize, HashMap<usize, Bytes>)>> = Mutex::new(None);

/// Run a download job on a worker thread and post the result to the panel.
fn spawn_cloud<F: FnOnce() -> CloudEvent + Send + 'static>(panel: &Panel, job: F) {
    let rx = Arc::clone(&panel.cloud_rx);
    let hwnd = panel.hwnd as usize;
    std::thread::spawn(move || {
        let event = job();
        if let Ok(mut queue) = rx.lock() {
            queue.push(event);
        }
        unsafe {
            PostMessageW(hwnd as Hwnd, WM_APP_CLOUD, 0, 0);
        }
    });
}

/// True while the open panel is waiting for a cloud request.
fn cloud_busy(panel: &Panel) -> bool {
    match panel.kind {
        Kind::Cursors => panel.cloud_cursors_state == CloudState::Loading || panel.cursor_loading,
        Kind::Fonts => panel.cloud_fonts_state == CloudState::Loading || panel.font_loading,
        _ => false,
    }
}

/// Start or stop the spinner tick timer so it only runs while work is loading.
fn sync_spinner(panel: &mut Panel) {
    let busy = cloud_busy(panel);
    if busy && !panel.spinner_on {
        panel.spin = 0;
        panel.spinner_on = true;
        unsafe {
            SetTimer(panel.hwnd, SPIN_TIMER, SPIN_MS, ptr::null_mut());
        }
    } else if !busy && panel.spinner_on {
        panel.spinner_on = false;
        unsafe {
            KillTimer(panel.hwnd, SPIN_TIMER);
        }
    }
}

/// Begin loading the cursor catalog (from memory when it is already cached).
fn start_cursor_catalog(panel: &mut Panel) {
    if panel.cloud_cursors_state == CloudState::Loading {
        sync_spinner(panel);
        return;
    }
    if let Ok(cache) = CURSOR_CLOUD_CACHE.lock() {
        if let Some(list) = cache.as_ref() {
            panel.cloud_cursors = list.clone();
            panel.cloud_cursors_state = CloudState::Ready;
            sync_spinner(panel);
            return;
        }
    }
    panel.cloud_cursors_state = CloudState::Loading;
    spawn_cloud(panel, || CloudEvent::Cursors(cloud::fetch_cursors()));
    sync_spinner(panel);
}

/// Download previews for the next page of cloud cursors. The scroll position
/// stays where it is, so scrolling continues straight into the new rows.
fn request_cursor_page(panel: &mut Panel) {
    if panel.cursor_loading {
        return;
    }
    let total = panel.cloud_cursors.len();
    let start = panel.cloud_cursors_shown;
    if start >= total {
        return;
    }
    let end = (start + CURSOR_CLOUD_PAGE).min(total);
    let catalog = panel.cloud_cursors.clone();
    panel.cursor_loading = true;
    invalidate(panel.hwnd);
    spawn_cloud(panel, move || {
        let mut items = Vec::new();
        let mut settled = start;
        for idx in start..end {
            let Some(item) = catalog.get(idx) else {
                settled = idx + 1;
                continue;
            };
            match cloud::download_cursor_preview_checked(item) {
                cloud::Downloaded::Valid(png) => {
                    items.push((idx, png));
                    settled = idx + 1;
                }
                // A real file with bad content: skip it for good.
                cloud::Downloaded::Invalid => settled = idx + 1,
                // Network failure: keep this index for the next try.
                cloud::Downloaded::Unavailable => break,
            }
        }
        CloudEvent::CursorPreviews {
            end: settled,
            got: settled - start,
            items,
        }
    });
    sync_spinner(panel);
}

/// Endless scroll for Cursors: called when a wheel-down reaches the bottom of
/// the grid. Connects the catalog if needed, then either pulls the next cloud
/// page (no search) or fetches previews for the next search matches.
fn cursor_auto_more(panel: &mut Panel) {
    if matches!(
        panel.cloud_cursors_state,
        CloudState::Idle | CloudState::Failed
    ) {
        start_cursor_catalog(panel);
        return;
    }
    if panel.cloud_cursors_state == CloudState::Ready && !panel.cursor_loading {
        if panel.search.trim().is_empty() {
            if panel.cloud_cursors_shown < panel.cloud_cursors.len() {
                request_cursor_page(panel);
            }
        } else {
            cursor_search_more(panel, None);
        }
    }
}

/// While a search is active, fetch previews for the first matching tile that
/// scrolls into view without one, so later matches load as the user scrolls.
fn cursor_visible_more(panel: &mut Panel) {
    if panel.search.trim().is_empty()
        || panel.cloud_cursors_state != CloudState::Ready
        || panel.cursor_loading
    {
        return;
    }
    let start = panel.c_scroll * TILE_COLS;
    let end = (start + GRID_ROWS * TILE_COLS).min(panel.cells.len());
    let priority = (start..end).find_map(|i| match panel.cells.get(i) {
        Some((CursorCell::Cloud(idx), png))
            if png.is_empty() && !panel.cursor_failed.contains(idx) =>
        {
            Some(*idx)
        }
        _ => None,
    });
    if let Some(idx) = priority {
        cursor_search_more(panel, Some(idx));
    }
}

/// Begin loading the font catalog (from memory when it is already cached).
fn start_font_catalog(panel: &mut Panel) {
    if panel.cloud_fonts_state == CloudState::Loading {
        sync_spinner(panel);
        return;
    }
    if let Ok(cache) = FONT_CLOUD_CACHE.lock() {
        if let Some(list) = cache.as_ref() {
            panel.cloud_fonts = list.clone();
            panel.cloud_fonts_state = CloudState::Ready;
            sync_spinner(panel);
            return;
        }
    }
    panel.cloud_fonts_state = CloudState::Loading;
    panel.font_loading = true;
    spawn_cloud(panel, || CloudEvent::Fonts(cloud::fetch_fonts()));
    sync_spinner(panel);
}

/// Download the files for the next page of cloud fonts so their rows can be
/// drawn in their own font. The scroll position stays where it is.
fn request_font_page(panel: &mut Panel) {
    if panel.font_loading {
        return;
    }
    let total = panel.cloud_fonts.len();
    let start = panel.cloud_fonts_shown;
    if start >= total {
        return;
    }
    let end = (start + FONT_CLOUD_PAGE).min(total);
    let catalog = panel.cloud_fonts.clone();
    panel.font_loading = true;
    invalidate(panel.hwnd);
    spawn_cloud(panel, move || {
        let mut items = Vec::new();
        let mut settled = start;
        for idx in start..end {
            let Some(item) = catalog.get(idx) else {
                settled = idx + 1;
                continue;
            };
            match cloud::download_font_checked(item) {
                cloud::Downloaded::Valid(bytes) => {
                    items.push((idx, bytes));
                    settled = idx + 1;
                }
                // A real file with bad content: skip it for good.
                cloud::Downloaded::Invalid => settled = idx + 1,
                // Network failure: keep this index for the next try.
                cloud::Downloaded::Unavailable => break,
            }
        }
        CloudEvent::FontFiles {
            end: settled,
            got: settled - start,
            items,
        }
    });
    sync_spinner(panel);
}

/// Endless scroll for Fonts: called when a wheel-down reaches the bottom of the
/// list. Connects the catalog if needed, then either pulls the next cloud page
/// (no search) or fetches previews for the next search matches.
fn fonts_auto_more(panel: &mut Panel) {
    if matches!(
        panel.cloud_fonts_state,
        CloudState::Idle | CloudState::Failed
    ) {
        start_font_catalog(panel);
        return;
    }
    if panel.cloud_fonts_state == CloudState::Ready && !panel.font_loading {
        if panel.search.trim().is_empty() {
            if !panel.cloud_fonts.is_empty() && panel.cloud_fonts_shown < panel.cloud_fonts.len() {
                request_font_page(panel);
            }
        } else {
            request_font_search(panel, None);
        }
    }
}

/// While a search is active, fetch the file for the first visible matching
/// cloud row whose preview is still missing, so later matches load on scroll.
fn fonts_visible_more(panel: &mut Panel) {
    if panel.search.trim().is_empty()
        || panel.cloud_fonts_state != CloudState::Ready
        || panel.font_loading
    {
        return;
    }
    let start = panel.f_scroll;
    let end = (start + FONT_ROWS).min(panel.font_rows.len());
    let priority = (start..end).find_map(|i| match panel.font_rows.get(i) {
        Some(FontRow::Cloud(idx))
            if !panel.cloud_font_bytes.contains_key(idx) && !panel.font_failed.contains(idx) =>
        {
            Some(*idx)
        }
        _ => None,
    });
    if let Some(idx) = priority {
        request_font_search(panel, Some(idx));
    }
}

/// Collect one result from a worker thread (WM_APP_CLOUD).
fn handle_cloud_event(panel: &mut Panel, ev: CloudEvent) {
    match ev {
        CloudEvent::Cursors(Ok(list)) => {
            if let Ok(mut cache) = CURSOR_CLOUD_CACHE.lock() {
                *cache = Some(list.clone());
            }
            panel.cloud_cursors = list;
            panel.cloud_cursors_state = CloudState::Ready;
            panel.cursor_failed.clear();
            refresh_cursor_view(panel);
            if panel.search.trim().is_empty() {
                if panel.cloud_cursors_shown == 0 && !panel.cloud_cursors.is_empty() {
                    request_cursor_page(panel);
                }
            } else {
                cursor_search_more(panel, panel.cursor_pending);
            }
            invalidate(panel.hwnd);
        }
        CloudEvent::Cursors(Err(e)) => {
            panel.cloud_cursors_state = CloudState::Failed;
            if panel.kind == Kind::Cursors {
                panel.last_toast = None;
                say_parts(panel, &["Cloud cursors unavailable: ", &e, "."], Tone::Bad);
            }
        }
        CloudEvent::CursorPreviews { end, got, items } => {
            panel.cursor_loading = false;
            let ok = items.len();
            if end > panel.cloud_cursors_shown {
                for (idx, png) in items {
                    let png = Arc::new(png);
                    if let Ok(mut cache) = CURSOR_PREVIEW_CACHE.lock() {
                        let entry = cache.get_or_insert_with(|| (0, HashMap::new()));
                        entry.1.insert(idx, png.clone());
                        entry.0 = entry.0.max(end);
                    }
                    panel.cloud_previews.insert(idx, png);
                }
                panel.cloud_cursors_shown = end;
                refresh_cursor_view(panel);
            }
            if !panel.search.trim().is_empty() {
                cursor_search_more(panel, panel.cursor_pending);
            }
            if panel.kind == Kind::Cursors && panel.search.trim().is_empty() {
                panel.last_toast = None;
                if got == 0 {
                    say(
                        panel,
                        "Cloud cursors did not download · scroll to the bottom to retry.",
                        Tone::Bad,
                    );
                } else if ok == got {
                    say(
                        panel,
                        &format!(
                            "Loaded {ok} cloud cursors · {} shown.",
                            panel.cloud_cursors_shown
                        ),
                        Tone::Good,
                    );
                } else {
                    let skipped = got.saturating_sub(ok);
                    say(
                        panel,
                        &format!("Loaded {ok} cloud cursors · {skipped} skipped as invalid."),
                        Tone::Bad,
                    );
                }
            }
            invalidate(panel.hwnd);
        }
        CloudEvent::CursorMatches { items, failed } => {
            panel.cursor_loading = false;
            let query_changed = panel.cursor_fetch_query.trim() != panel.search.trim();
            let ok = items.len();
            let fail_count = failed.len();
            if !items.is_empty() {
                for (idx, png) in items {
                    let png = Arc::new(png);
                    if let Ok(mut cache) = CURSOR_PREVIEW_CACHE.lock() {
                        let entry = cache.get_or_insert_with(|| (0, HashMap::new()));
                        entry.1.insert(idx, png.clone());
                    }
                    panel.cloud_previews.insert(idx, png);
                }
            }
            let pending = panel.cursor_pending;
            let pending_failed = pending.map(|idx| failed.contains(&idx)).unwrap_or(false);
            for idx in failed {
                panel.cursor_failed.insert(idx);
            }
            if let Some(idx) = pending {
                if let Some(png) = panel.cloud_previews.get(&idx).cloned() {
                    panel.cursor_pending = None;
                    cursor_apply_cloud(panel, idx, &png);
                } else if pending_failed {
                    panel.cursor_pending = None;
                    let name = panel
                        .cloud_cursors
                        .get(idx)
                        .map(|c| c.name.clone())
                        .unwrap_or_default();
                    panel.last_toast = None;
                    say(
                        panel,
                        &format!("Could not download {name} · check the connection and try again."),
                        Tone::Bad,
                    );
                } else {
                    cursor_search_more(panel, Some(idx));
                }
            }
            refresh_cursor_view(panel);
            if pending.is_none() && panel.kind == Kind::Cursors {
                panel.last_toast = None;
                if ok > 0 {
                    say(panel, &format!("Loaded {ok} cloud cursors."), Tone::Good);
                } else if fail_count > 0 {
                    say(
                        panel,
                        "Cloud cursors did not download · click a tile to retry.",
                        Tone::Bad,
                    );
                }
            }
            if pending.is_none() && query_changed {
                // The query changed while this batch was loading: resume for
                // the current query (or the normal page list when cleared).
                if panel.search.trim().is_empty() {
                    if panel.cloud_cursors_shown == 0 && !panel.cloud_cursors.is_empty() {
                        request_cursor_page(panel);
                    }
                } else {
                    cursor_search_more(panel, None);
                }
            }
            invalidate(panel.hwnd);
        }
        CloudEvent::Fonts(Ok(list)) => {
            if let Ok(mut cache) = FONT_CLOUD_CACHE.lock() {
                *cache = Some(list.clone());
            }
            panel.cloud_fonts = list;
            panel.cloud_fonts_state = CloudState::Ready;
            panel.font_loading = false;
            panel.font_failed.clear();
            if panel.search.trim().is_empty() {
                if !panel.cloud_fonts.is_empty() {
                    request_font_page(panel);
                } else if panel.kind == Kind::Fonts {
                    say(panel, "The cloud font list is empty.", Tone::Neutral);
                }
            } else {
                rebuild_font_rows(panel);
                request_font_search(panel, panel.font_pending);
            }
            invalidate(panel.hwnd);
        }
        CloudEvent::Fonts(Err(e)) => {
            panel.cloud_fonts_state = CloudState::Failed;
            panel.font_loading = false;
            if panel.kind == Kind::Fonts {
                panel.last_toast = None;
                say_parts(panel, &["Cloud fonts unavailable: ", &e, "."], Tone::Bad);
            }
            invalidate(panel.hwnd);
        }
        CloudEvent::FontFiles { end, got, items } => {
            panel.font_loading = false;
            let ok = items.len();
            if end > panel.cloud_fonts_shown {
                let start = panel.cloud_fonts_shown;
                let mut first_page = Vec::new();
                for (idx, bytes) in items {
                    let bytes = Arc::new(bytes);
                    if idx < FONT_CLOUD_PAGE {
                        first_page.push((idx, bytes.clone()));
                    }
                    panel.cloud_font_bytes.insert(idx, bytes);
                }
                if start < FONT_CLOUD_PAGE && !first_page.is_empty() {
                    if let Ok(mut cache) = FONT_FILE_CACHE.lock() {
                        let entry = cache.get_or_insert_with(|| (0, HashMap::new()));
                        for (idx, bytes) in first_page {
                            entry.1.insert(idx, bytes);
                        }
                        entry.0 = entry.0.max(end.min(FONT_CLOUD_PAGE));
                    }
                }
                panel.cloud_fonts_shown = end;
                rebuild_font_rows(panel);
            }
            if !panel.search.trim().is_empty() {
                request_font_search(panel, panel.font_pending);
            }
            if panel.kind == Kind::Fonts && panel.search.trim().is_empty() {
                panel.last_toast = None;
                if got == 0 {
                    say(
                        panel,
                        "Cloud fonts did not download · scroll to the bottom to retry.",
                        Tone::Bad,
                    );
                } else if ok == got {
                    say(
                        panel,
                        &format!(
                            "Loaded {ok} cloud fonts · {} shown.",
                            panel.cloud_fonts_shown
                        ),
                        Tone::Good,
                    );
                } else {
                    let skipped = got.saturating_sub(ok);
                    say(
                        panel,
                        &format!("Loaded {ok} cloud fonts · {skipped} skipped as invalid."),
                        Tone::Bad,
                    );
                }
            }
            invalidate(panel.hwnd);
        }
        CloudEvent::FontMatches { items, failed } => {
            panel.font_loading = false;
            let query_changed = panel.font_fetch_query.trim() != panel.search.trim();
            let ok = items.len();
            let fail_count = failed.len();
            if !items.is_empty() {
                let mut first_page = Vec::new();
                for (idx, bytes) in items {
                    let bytes = Arc::new(bytes);
                    if idx < FONT_CLOUD_PAGE {
                        first_page.push((idx, bytes.clone()));
                    }
                    panel.cloud_font_bytes.insert(idx, bytes);
                }
                if !first_page.is_empty() {
                    if let Ok(mut cache) = FONT_FILE_CACHE.lock() {
                        let entry = cache.get_or_insert_with(|| (0, HashMap::new()));
                        for (idx, bytes) in first_page {
                            entry.1.insert(idx, bytes);
                        }
                    }
                }
            }
            let pending = panel.font_pending;
            let pending_failed = pending.map(|idx| failed.contains(&idx)).unwrap_or(false);
            for idx in failed {
                panel.font_failed.insert(idx);
            }
            let mut handled_pending = false;
            if let Some(idx) = pending {
                if let Some(bytes) = panel.cloud_font_bytes.get(&idx).cloned() {
                    panel.font_pending = None;
                    fonts_apply_cloud(panel, idx, &bytes);
                    handled_pending = true;
                } else if pending_failed {
                    panel.font_pending = None;
                    let name = panel
                        .cloud_fonts
                        .get(idx)
                        .map(|c| c.name.clone())
                        .unwrap_or_default();
                    panel.last_toast = None;
                    say(
                        panel,
                        &format!("Could not download {name} · check the connection and try again."),
                        Tone::Bad,
                    );
                    handled_pending = true;
                } else {
                    // The clicked row was not in this batch: fetch it in the next one.
                    request_font_search(panel, Some(idx));
                    if !panel.font_loading {
                        panel.font_pending = None;
                    }
                }
            }
            if !handled_pending || panel.font_pending.is_some() {
                rebuild_font_rows(panel);
                if pending.is_none() && panel.kind == Kind::Fonts {
                    panel.last_toast = None;
                    if ok > 0 {
                        say(panel, &format!("Loaded {ok} cloud fonts."), Tone::Good);
                    } else if fail_count > 0 {
                        say(
                            panel,
                            "Cloud fonts did not download · click a row to retry.",
                            Tone::Bad,
                        );
                    }
                }
            }
            if panel.font_pending.is_none() && query_changed {
                // The query changed while this batch was loading: resume for
                // the current query (or the normal page list when cleared).
                if panel.search.trim().is_empty() {
                    if panel.cloud_fonts_shown == 0 && !panel.cloud_fonts.is_empty() {
                        request_font_page(panel);
                    }
                } else {
                    request_font_search(panel, None);
                }
            }
            invalidate(panel.hwnd);
        }
    }
}

// ---------- Fonts actions ----------

/// Rebuild the font list: built-in Roblox fonts, saved custom fonts and the
/// cloud fonts (matched across the whole catalog while searching), filtered by
/// the search text. No preview faces are loaded here, only for visible rows by
/// `fill_font_previews`.
fn rebuild_font_rows(panel: &mut Panel) {
    cache_font_state(panel);
    panel.font_rows.clear();
    panel.previews.clear();
    let query = panel.search.clone();
    let searching = !query.trim().is_empty();
    // Favorites sort first (0) in list order (Roblox Default is pinned at 0),
    // then the active font (1), then every other row (2), each group by search
    // rank. Cloud favorites are saved as custom fonts, so the star and the top
    // place survive a restart. Picking a font moves it just below the favorites.
    let favorites = payload::font_favorites();
    panel.fav_fonts = favorites.clone();
    let fav_pos = |name: &str| -> i32 {
        favorites
            .iter()
            .position(|f| f.eq_ignore_ascii_case(name))
            .map(|i| i as i32)
            .unwrap_or(i32::MAX)
    };
    let active = panel.cur_font.clone();
    let sort_key = |name: &str, rank: i32| -> (u8, i32, i32) {
        pick_sort_key(fav_pos(name), name.eq_ignore_ascii_case(&active), rank)
    };
    let mut ranked: Vec<((u8, i32, i32), FontRow)> = Vec::new();
    for (i, choice) in payload::FONTS.iter().enumerate() {
        let label = font_label(choice.name);
        let rank = match (search_rank(&query, label), search_rank(&query, choice.name)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let Some(rank) = rank else { continue };
        let key = sort_key(choice.name, rank);
        ranked.push((key, FontRow::Builtin(i)));
    }
    let customs = payload::custom_fonts();
    panel.saved_fonts = customs.len();
    panel.saved_font_names = customs
        .iter()
        .map(|f| f.name.to_ascii_lowercase())
        .collect();
    let saved_names = panel.saved_font_names.clone();
    for font in &customs {
        let Some(rank) = search_rank(&query, &font.name) else {
            continue;
        };
        let key = sort_key(&font.name, rank);
        ranked.push((key, FontRow::Custom(font.name.clone())));
    }
    let total = panel.cloud_fonts.len();
    let shown = panel.cloud_fonts_shown.min(total);
    // A search matches the whole catalog as soon as it is in memory; without a
    // search, the pages scrolled into view so far make up the cloud rows.
    let limit = if searching && panel.cloud_fonts_state == CloudState::Ready {
        total
    } else {
        shown
    };
    for idx in 0..limit {
        let name = panel
            .cloud_fonts
            .get(idx)
            .map(|c| c.name.as_str())
            .unwrap_or("");
        let Some(rank) = search_rank(&query, name) else {
            continue;
        };
        // A cloud font already saved as a custom font shows once, as its
        // custom row, so a starred favorite never appears twice.
        if saved_names.iter().any(|n| *n == name.to_ascii_lowercase()) {
            continue;
        }
        let key = sort_key(name, rank);
        ranked.push((key, FontRow::Cloud(idx)));
    }
    ranked.sort_by_key(|item| item.0);
    panel.font_rows = ranked.into_iter().map(|(_, row)| row).collect();
    panel.previews = vec![None; panel.font_rows.len()];
    let max_scroll = font_rows_count(panel).saturating_sub(FONT_ROWS);
    panel.f_scroll = panel.f_scroll.min(max_scroll);
    fill_font_previews(panel);
}

/// Load preview faces only for the font rows currently visible (plus one row
/// above and below). Faces outside that window are released; a small LRU
/// cache keeps recent ones so scrolling stays quick without growing memory.
fn fill_font_previews(panel: &mut Panel) {
    let start = panel.f_scroll.min(panel.font_rows.len());
    let end = (start + FONT_ROWS + 2).min(panel.font_rows.len());
    for (i, slot) in panel.previews.iter_mut().enumerate() {
        if (i < start || i >= end) && slot.is_some() {
            *slot = None;
        }
    }
    if start >= end {
        return;
    }
    let install = discover::find_latest();
    let backup = ops::exe_backup_dir();
    let customs = payload::custom_fonts();
    for i in start..end {
        if panel.previews.get(i).map(|p| p.is_some()).unwrap_or(false) {
            continue;
        }
        let face = match panel.font_rows.get(i) {
            Some(FontRow::Builtin(idx)) => {
                let Some(choice) = payload::FONTS.get(*idx) else {
                    continue;
                };
                preview_font(format!("b:{}", choice.name), || {
                    payload::font_preview_bytes(choice.name, install.as_ref(), backup.as_deref())
                })
            }
            Some(FontRow::Custom(name)) => {
                let Some(font) = customs.iter().find(|f| f.name == *name) else {
                    continue;
                };
                let bytes = fs::read(&font.path)
                    .ok()
                    .map(|b| payload::fit_font_to_default(&b).unwrap_or(b));
                let key = match &bytes {
                    Some(b) => format!("c:{}:{:x}", font.name, bytes_hash(b)),
                    None => format!("c:{}", font.name),
                };
                preview_font(key, || bytes)
            }
            Some(FontRow::Cloud(idx)) => {
                let Some(item) = panel.cloud_fonts.get(*idx) else {
                    continue;
                };
                let Some(bytes) = panel.cloud_font_bytes.get(idx) else {
                    continue;
                };
                preview_font(format!("y:{}", item.name), || {
                    Some(
                        payload::fit_font_to_default(bytes)
                            .unwrap_or_else(|| bytes.as_ref().clone()),
                    )
                })
            }
            None => None,
        };
        if let Some(slot) = panel.previews.get_mut(i) {
            *slot = face;
        }
    }
}

/// Toggle the star on a font row. Favorites move to the top of the list and
/// stay saved in miden.json across restarts. A cloud font is first saved as a
/// custom font so its favorite survives a restart too.
fn fonts_toggle_favorite(panel: &mut Panel, row: usize) {
    let Some(kind) = panel.font_rows.get(row).cloned() else {
        return;
    };
    if matches!(&kind, FontRow::Builtin(i) if payload::FONTS.get(*i).map(|c| c.name == payload::FONT_ORIGINAL).unwrap_or(false))
    {
        panel.last_toast = None;
        say(panel, "Roblox Default stays pinned first.", Tone::Neutral);
        return;
    }
    let name = match &kind {
        FontRow::Builtin(i) => payload::FONTS
            .get(*i)
            .map(|c| c.name.to_string())
            .unwrap_or_default(),
        FontRow::Custom(name) => name.clone(),
        FontRow::Cloud(idx) => {
            let Some(item) = panel.cloud_fonts.get(*idx).cloned() else {
                return;
            };
            // Saved earlier (starred before, or by hand): toggle that saved
            // font's favorite instead of saving a second copy.
            if let Some(existing) = payload::custom_fonts()
                .into_iter()
                .find(|f| f.name.eq_ignore_ascii_case(&item.name))
            {
                existing.name
            } else {
                let Some(bytes) = panel.cloud_font_bytes.get(idx).cloned() else {
                    panel.last_toast = None;
                    say(
                        panel,
                        "That cloud font is still downloading.",
                        Tone::Neutral,
                    );
                    return;
                };
                match payload::add_cloud_custom_font(&bytes, &item.name) {
                    Ok(saved) => saved,
                    Err(e) => {
                        panel.last_toast = None;
                        say_parts(panel, &["Not saved: ", e], Tone::Bad);
                        return;
                    }
                }
            }
        }
    };
    let mut favorites = payload::font_favorites();
    let was_fav = favorites.iter().any(|f| f.eq_ignore_ascii_case(&name));
    if was_fav {
        favorites.retain(|f| !f.eq_ignore_ascii_case(&name));
    } else if favorites.len() < 500 {
        favorites.push(name.clone());
    }
    match payload::set_font_favorites(&favorites) {
        Ok(()) => {
            rebuild_font_rows(panel);
            // Favorites live at the top: show the top of the list again.
            panel.f_scroll = 0;
            panel.last_toast = None;
            let msg = if was_fav {
                format!("{name} · removed from favorites.")
            } else {
                format!("{name} · saved as favorite.")
            };
            say(panel, &msg, Tone::Good);
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not saved: ", e], Tone::Bad);
        }
    }
}

/// Matching cloud font indexes whose files are not loaded yet, best search
/// ranks first. `priority` is tried first (a clicked row).
fn font_search_candidates(panel: &Panel, limit: usize, priority: Option<usize>) -> Vec<usize> {
    let q = &panel.search;
    if q.trim().is_empty() || panel.cloud_fonts_state != CloudState::Ready {
        return Vec::new();
    }
    let mut ranked: Vec<(i32, usize)> = panel
        .cloud_fonts
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| {
            if panel.cloud_font_bytes.contains_key(&idx) || panel.font_failed.contains(&idx) {
                return None;
            }
            let rank = search_rank(q, &item.name)?;
            if panel
                .saved_font_names
                .iter()
                .any(|n| *n == item.name.to_ascii_lowercase())
            {
                return None;
            }
            Some((rank, idx))
        })
        .collect();
    ranked.sort_by_key(|&(rank, idx)| (rank, idx));
    let mut out = Vec::with_capacity(limit);
    if let Some(idx) = priority {
        if idx < panel.cloud_fonts.len() && !out.contains(&idx) {
            out.push(idx);
        }
    }
    for (_, idx) in ranked {
        if out.len() >= limit {
            break;
        }
        if !out.contains(&idx) {
            out.push(idx);
        }
    }
    out
}

/// Fetch the font files of the next search-matched cloud fonts so their rows
/// draw in their own typeface. A clicked row can be fetched first.
fn request_font_search(panel: &mut Panel, priority: Option<usize>) {
    if panel.font_loading || panel.search.trim().is_empty() {
        return;
    }
    if matches!(
        panel.cloud_fonts_state,
        CloudState::Idle | CloudState::Failed
    ) {
        start_font_catalog(panel);
        sync_spinner(panel);
        return;
    }
    if panel.cloud_fonts_state != CloudState::Ready {
        return;
    }
    let idxs = font_search_candidates(panel, FONT_SEARCH_BATCH, priority);
    if idxs.is_empty() {
        sync_spinner(panel);
        return;
    }
    let catalog = panel.cloud_fonts.clone();
    panel.font_loading = true;
    panel.font_fetch_query = panel.search.clone();
    invalidate(panel.hwnd);
    spawn_cloud(panel, move || {
        let mut items = Vec::new();
        let mut failed = Vec::new();
        for chunk in idxs.chunks(4) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|&idx| {
                        let item = catalog.get(idx).cloned();
                        scope.spawn(move || match item {
                            Some(item) => (idx, cloud::download_font_checked(&item)),
                            None => (idx, cloud::Downloaded::Invalid),
                        })
                    })
                    .collect();
                for handle in handles {
                    match handle.join() {
                        Ok((idx, cloud::Downloaded::Valid(bytes))) => items.push((idx, bytes)),
                        Ok((idx, _)) => failed.push(idx),
                        Err(_) => {}
                    }
                }
            });
        }
        CloudEvent::FontMatches { items, failed }
    });
    sync_spinner(panel);
}

/// Search text changed in Fonts: refilter the whole catalog at once, go back
/// to the first row and fetch only the files of the top matches.
fn fonts_search_changed(panel: &mut Panel) {
    panel.f_scroll = 0;
    panel.font_failed.clear();
    panel.font_pending = None;
    rebuild_font_rows(panel);
    if panel.search.trim().is_empty() {
        if matches!(
            panel.cloud_fonts_state,
            CloudState::Idle | CloudState::Failed
        ) {
            start_font_catalog(panel);
        }
        if panel.cloud_fonts_state == CloudState::Ready
            && !panel.font_loading
            && !panel.cloud_fonts.is_empty()
            && panel.cloud_fonts_shown == 0
        {
            request_font_page(panel);
        }
    } else {
        request_font_search(panel, None);
    }
    sync_spinner(panel);
    invalidate(panel.hwnd);
}

fn bytes_hash(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// How many preview faces the shared LRU cache keeps before releasing the
/// least recently used one.
const PREVIEW_CACHE_MAX: usize = 48;

struct PreviewCache {
    map: HashMap<String, Arc<PrivateFont>>,
    order: VecDeque<String>,
}

/// Preview faces are shared and bounded: the cache keeps the most recently
/// used faces (up to `PREVIEW_CACHE_MAX`) and releases the rest, so browsing
/// cloud fonts cannot grow memory without limit. Failed loads are not cached,
/// so a font becomes drawable as soon as its bytes arrive.
fn preview_font(key: String, load: impl FnOnce() -> Option<Vec<u8>>) -> Option<Arc<PrivateFont>> {
    static CACHE: OnceLock<Mutex<PreviewCache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        Mutex::new(PreviewCache {
            map: HashMap::new(),
            order: VecDeque::new(),
        })
    });
    if let Ok(mut guard) = cache.lock() {
        let hit = guard.map.get(&key).map(Arc::clone);
        if let Some(hit) = hit {
            if let Some(pos) = guard.order.iter().position(|k| k == &key) {
                guard.order.remove(pos);
            }
            guard.order.push_back(key.clone());
            return Some(hit);
        }
    }
    let loaded = load().and_then(PrivateFont::load).map(Arc::new)?;
    if let Ok(mut guard) = cache.lock() {
        while guard.order.len() >= PREVIEW_CACHE_MAX {
            if let Some(old) = guard.order.pop_front() {
                guard.map.remove(&old);
            } else {
                break;
            }
        }
        guard.order.push_back(key.clone());
        guard.map.insert(key, Arc::clone(&loaded));
    }
    Some(loaded)
}

fn font_row_name(panel: &Panel, row: usize) -> String {
    match panel.font_rows.get(row) {
        Some(FontRow::Builtin(i)) => payload::FONTS[*i].name.to_string(),
        Some(FontRow::Custom(name)) => name.clone(),
        Some(FontRow::Cloud(idx)) => panel
            .cloud_fonts
            .get(*idx)
            .map(|c| c.name.clone())
            .unwrap_or_default(),
        None => String::new(),
    }
}

/// Name shown in the Fonts list: Roblox's own Builder Sans reads as
/// "Roblox Default" while its stored name stays compatible.
fn font_label(name: &str) -> &str {
    if name.eq_ignore_ascii_case(payload::FONT_ORIGINAL) {
        "Roblox Default"
    } else {
        name
    }
}

/// Refresh the paint-only font state: active font, saved text size and
/// whether the active font can be removed.
fn cache_font_state(panel: &mut Panel) {
    let font = payload::app_font();
    panel.can_remove_font = matches!(payload::font_source(&font), Some(FontSource::Custom(_)));
    panel.cur_font = font;
    panel.saved_text_size = payload::app_text_size();
}

/// Set the Roblox UI font, apply and lock it; rolls back when Roblox does
/// not take the change.
fn font_apply(panel: &mut Panel, name: &str) {
    let previous = payload::app_font();
    if previous == name {
        cache_font_state(panel);
        panel.last_toast = None;
        invalidate(panel.hwnd);
        return;
    }
    if let Err(e) = payload::set_app_font(name) {
        cache_font_state(panel);
        panel.last_toast = None;
        say_parts(panel, &["Not saved: ", e], Tone::Bad);
        return;
    }
    let backup = exe_backup();
    match apply_payload_to(&backup) {
        Ok(_) => {
            // The picked font now sits just below the favorites: show the top.
            panel.f_scroll = 0;
            let label = font_label(name);
            panel.last_toast = Some(Toast::temp(
                &format!("Roblox font set to {label}."),
                Tone::Good,
            ));
            say(panel, &format!("{label} · applied and locked."), Tone::Good);
        }
        Err(e) => {
            let _ = payload::set_app_font(&previous);
            let _ = apply_payload_to(&backup);
            panel.last_toast = None;
            say_parts(panel, &["Not applied: ", &e], Tone::Bad);
        }
    }
    // Refresh the highlight and re-sort at once, so the picked row moves under
    // the favorites without closing and reopening the panel.
    rebuild_font_rows(panel);
    invalidate(panel.hwnd);
}

/// Save a downloaded cloud font into the custom library and apply it.
fn fonts_apply_cloud(panel: &mut Panel, idx: usize, bytes: &[u8]) {
    let Some(item) = panel.cloud_fonts.get(idx).cloned() else {
        return;
    };
    match payload::add_cloud_custom_font(bytes, &item.name) {
        Ok(saved) => {
            font_apply(panel, &saved);
            rebuild_font_rows(panel);
            if panel.tone == Tone::Good {
                say(
                    panel,
                    &format!("{saved} · saved to your fonts and applied."),
                    Tone::Good,
                );
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not saved: ", e], Tone::Bad);
            rebuild_font_rows(panel);
        }
    }
}

/// Pick a font row: a Roblox font, a saved custom font or a cloud font (which
/// is saved into the custom font library and applied once its file arrives).
fn fonts_select(panel: &mut Panel, row: usize) {
    let Some(kind) = panel.font_rows.get(row).cloned() else {
        return;
    };
    match kind {
        FontRow::Builtin(_) | FontRow::Custom(_) => {
            let name = font_row_name(panel, row);
            font_apply(panel, &name);
        }
        FontRow::Cloud(idx) => {
            if let Some(bytes) = panel.cloud_font_bytes.get(&idx).cloned() {
                fonts_apply_cloud(panel, idx, &bytes);
                return;
            }
            let Some(name) = panel.cloud_fonts.get(idx).map(|c| c.name.clone()) else {
                return;
            };
            panel.font_pending = Some(idx);
            panel.font_failed.remove(&idx);
            panel.last_toast = None;
            if matches!(
                panel.cloud_fonts_state,
                CloudState::Idle | CloudState::Failed
            ) {
                start_font_catalog(panel);
            } else if panel.cloud_fonts_state == CloudState::Ready {
                request_font_search(panel, Some(idx));
            }
            say(panel, &format!("Loading {name}…"), Tone::Neutral);
            sync_spinner(panel);
            invalidate(panel.hwnd);
        }
    }
}

/// Add a TTF or OTF file as a custom font and apply it at once.
fn fonts_add(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::FontImport) else {
        return;
    };
    let data = match fs::read(&path) {
        Ok(d) => d,
        Err(_) => {
            say(panel, "Could not read the file.", Tone::Bad);
            return;
        }
    };
    if data.len() as u64 > payload::MAX_FONT_BYTES {
        say(panel, "Font file is larger than 8 MB.", Tone::Bad);
        return;
    }
    let hint = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Font")
        .to_string();
    match payload::add_custom_font(&data, &hint) {
        Ok(name) => {
            font_apply(panel, &name);
            rebuild_font_rows(panel);
            if panel.tone == Tone::Good {
                say(
                    panel,
                    &format!("{name} · added to your fonts and applied."),
                    Tone::Good,
                );
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not added: ", e], Tone::Bad);
        }
    }
}

/// Remove one saved custom font from its row (the small "×"). If it was the
/// active font, Roblox goes back to Outfit; the change is rolled back when
/// Roblox does not take it.
fn fonts_remove_at(panel: &mut Panel, row: usize) {
    let Some(FontRow::Custom(name)) = panel.font_rows.get(row).cloned() else {
        return;
    };
    let Some(bytes) = payload::custom_font_bytes(&name) else {
        rebuild_font_rows(panel);
        panel.last_toast = None;
        say(panel, "That font is already gone.", Tone::Neutral);
        return;
    };
    let was_active = matches!(payload::font_source(&payload::app_font()), Some(FontSource::Custom(n)) if n == name);
    if payload::custom_font_is_cloud(&name) {
        // Cloud fonts only hide for this session: the file stays saved and
        // comes back after Miden restarts.
        if was_active {
            let previous = payload::app_font();
            if let Err(e) = payload::set_app_font(payload::FONT_DEFAULT) {
                panel.last_toast = None;
                say_parts(panel, &["Not removed: ", e], Tone::Bad);
                return;
            }
            let backup = exe_backup();
            match apply_payload_to(&backup) {
                Ok(_) => {
                    payload::hide_font_this_session(&name);
                    rebuild_font_rows(panel);
                    panel.last_toast = Some(Toast::temp(
                        &format!("Removed {name} for now · returns on restart."),
                        Tone::Good,
                    ));
                    say(panel, &format!("Removed {name} for now · Outfit applied · it returns when Miden restarts."), Tone::Good);
                }
                Err(e) => {
                    let _ = payload::set_app_font(&previous);
                    let _ = apply_payload_to(&backup);
                    rebuild_font_rows(panel);
                    panel.last_toast = None;
                    say_parts(panel, &["Not removed: ", &e], Tone::Bad);
                }
            }
        } else {
            payload::hide_font_this_session(&name);
            rebuild_font_rows(panel);
            panel.last_toast = Some(Toast::temp(
                &format!("Removed {name} for now · returns on restart."),
                Tone::Good,
            ));
            say(
                panel,
                &format!("Removed {name} for now · it returns when Miden restarts."),
                Tone::Good,
            );
        }
        return;
    }
    let backup = exe_backup();
    match payload::remove_custom_font(&name) {
        Ok(_) => {
            // A removed font is no longer a favorite either.
            let favs = payload::font_favorites();
            if favs.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
                let kept: Vec<String> = favs
                    .into_iter()
                    .filter(|f| !f.eq_ignore_ascii_case(&name))
                    .collect();
                let _ = payload::set_font_favorites(&kept);
            }
            if was_active {
                match apply_payload_to(&backup) {
                    Ok(_) => {
                        rebuild_font_rows(panel);
                        panel.last_toast =
                            Some(Toast::temp(&format!("Removed {name}."), Tone::Good));
                        say(
                            panel,
                            &format!("Removed {name} · Outfit applied and locked."),
                            Tone::Good,
                        );
                    }
                    Err(e) => {
                        // Put the font back so the library and Roblox stay in step.
                        let _ = payload::add_custom_font(&bytes, &name);
                        let _ = payload::set_app_font(&name);
                        let _ = apply_payload_to(&backup);
                        rebuild_font_rows(panel);
                        panel.last_toast = None;
                        say_parts(panel, &["Not removed: ", &e], Tone::Bad);
                    }
                }
            } else {
                rebuild_font_rows(panel);
                panel.last_toast = Some(Toast::temp(&format!("Removed {name}."), Tone::Good));
                say(panel, &format!("Removed {name}."), Tone::Good);
            }
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not removed: ", e], Tone::Bad);
        }
    }
}

/// Remove the active custom font from the library (and from Roblox) and go
/// back to Outfit. Roblox fonts and built-in fonts cannot be removed.
fn fonts_remove(panel: &mut Panel) {
    if let Some(FontSource::Custom(name)) = payload::font_source(&payload::app_font()) {
        if let Some(row) = panel
            .font_rows
            .iter()
            .position(|r| matches!(r, FontRow::Custom(n) if *n == name))
        {
            fonts_remove_at(panel, row);
            return;
        }
        // The active font is hidden by the search text: clear the search so
        // its row is there to remove.
        if !panel.search.trim().is_empty() {
            panel.syncing = true;
            set_edit_text(panel.edit_a, "");
            panel.syncing = false;
            panel.search.clear();
            // Same path as clearing the box by hand: it also requests the
            // first cloud page when none was shown while the search was active.
            fonts_search_changed(panel);
            if let Some(row) = panel
                .font_rows
                .iter()
                .position(|r| matches!(r, FontRow::Custom(n) if *n == name))
            {
                fonts_remove_at(panel, row);
                return;
            }
        }
    }
    panel.last_toast = None;
    say(
        panel,
        "Only a saved custom font can be removed · pick one first.",
        Tone::Neutral,
    );
}

/// Reset the font to Outfit and the text size to its default (Small).
fn fonts_reset(panel: &mut Panel) {
    let prev_font = payload::app_font();
    let prev_ts = payload::app_text_size();
    let def_ts = payload::TEXT_SIZE_DEFAULT;
    let def_font = payload::FONT_DEFAULT;
    let font_done = prev_font == def_font;
    let ts_done = prev_ts == def_ts;
    if font_done && ts_done {
        panel.last_toast = None;
        say(
            panel,
            &format!("{def_font} and Small are already active."),
            Tone::Neutral,
        );
        return;
    }
    if !font_done {
        if let Err(e) = payload::set_app_font(payload::FONT_DEFAULT) {
            panel.last_toast = None;
            say_parts(panel, &["Not saved: ", e], Tone::Bad);
            return;
        }
    }
    if !ts_done {
        let _ = payload::set_app_text_size(def_ts);
    }
    let backup = exe_backup();
    let applied = apply_payload_to(&backup);
    let ts_out = if ts_done {
        fps::Outcome::Already
    } else {
        textsize::apply()
    };
    let ts_name = payload::text_size_name(def_ts);
    match applied {
        Ok(_) => {
            panel.t_size = def_ts;
            let (toast, msg, tone) = if ts_out == fps::Outcome::RobloxRunning {
                (format!("Font reset to {def_font} · restart Roblox for {ts_name} text size."), format!("Reset · {def_font} applied and locked · restart Roblox to apply {ts_name} text size."), Tone::Good)
            } else if ts_out == fps::Outcome::Failed {
                (format!("Font reset to {def_font} · {ts_name} text size saved."), format!("Reset · {def_font} applied and locked · {ts_name} text size saved; Roblox's settings file could not be written."), Tone::Bad)
            } else {
                (
                    format!("Font reset to {def_font} · {ts_name} text size."),
                    format!("Reset · {def_font} and {ts_name} text size applied and locked."),
                    Tone::Good,
                )
            };
            panel.last_toast = Some(Toast::temp(&toast, tone));
            say(panel, &msg, tone);
        }
        Err(e) => {
            let _ = payload::set_app_font(&prev_font);
            if !ts_done {
                let _ = payload::set_app_text_size(prev_ts);
                let _ = textsize::apply();
            }
            let _ = apply_payload_to(&backup);
            panel.last_toast = None;
            say_parts(panel, &["Not reset: ", &e], Tone::Bad);
        }
    }
    panel.f_scroll = 0;
    rebuild_font_rows(panel);
    invalidate(panel.hwnd);
}

// ---------- FPS cap actions ----------

fn fps_value_label(v: u16) -> String {
    if v == payload::FPS_DEFAULT {
        "1004 (uncapped)".to_string()
    } else {
        format!("{v}")
    }
}

fn fps_state(v: u16) -> &'static str {
    if v == payload::FPS_DEFAULT {
        "Uncapped"
    } else {
        "Capped"
    }
}

// ---------- Text size actions (Roblox PreferredTextSize) ----------

/// The value the Text size slider shows: the saved choice (1 Small .. 4 Largest).
fn text_size_effective() -> u8 {
    payload::app_text_size().clamp(payload::TEXT_SIZE_MIN, payload::TEXT_SIZE_MAX)
}

fn text_size_ratio(v: u8) -> f32 {
    let v = v.clamp(payload::TEXT_SIZE_MIN, payload::TEXT_SIZE_MAX);
    (v - payload::TEXT_SIZE_MIN) as f32 / (payload::TEXT_SIZE_MAX - payload::TEXT_SIZE_MIN) as f32
}

fn text_size_slider_to(panel: &mut Panel, x_phys: f32) {
    let lx = (x_phys / panel.scale).clamp(TS_X0, TS_X1);
    let t = (lx - TS_X0) / (TS_X1 - TS_X0);
    let span = (payload::TEXT_SIZE_MAX - payload::TEXT_SIZE_MIN) as f32;
    let v = payload::TEXT_SIZE_MIN + (t * span).round() as u8;
    let v = v.clamp(payload::TEXT_SIZE_MIN, payload::TEXT_SIZE_MAX);
    if v != panel.t_size {
        panel.t_size = v;
        invalidate(panel.hwnd);
    }
}

/// Save the Text size choice and write it into Roblox's own settings file
/// (GlobalBasicSettings_13.xml, PreferredTextSize token).
fn text_size_apply(panel: &mut Panel, reset: bool) {
    let v = panel.t_size;
    if let Err(e) = payload::set_app_text_size(v) {
        panel.last_toast = None;
        say_parts(panel, &["Not saved: ", e], Tone::Bad);
        return;
    }
    panel.saved_text_size = v;
    let name = payload::text_size_name(v);
    match textsize::apply() {
        fps::Outcome::Applied | fps::Outcome::Already => {
            let toast = if reset {
                format!("Text size reset to {name}.")
            } else {
                format!("Text size set to {name}.")
            };
            panel.last_toast = Some(Toast::temp(&toast, Tone::Good));
            say(
                panel,
                &format!("Roblox text size set to {name}."),
                Tone::Good,
            );
        }
        fps::Outcome::NoFile => {
            panel.last_toast = Some(Toast::temp(
                &format!("Text size saved · {name}."),
                Tone::Good,
            ));
            say(panel, "Applied after Roblox's first run.", Tone::Neutral);
        }
        fps::Outcome::RobloxRunning => {
            panel.last_toast = Some(Toast::temp(
                "Text size saved · restart Roblox to apply.",
                Tone::Good,
            ));
            say(panel, "Restart Roblox to apply it.", Tone::Neutral);
        }
        fps::Outcome::Failed => {
            panel.last_toast = None;
            say(
                panel,
                "Roblox's settings file could not be written.",
                Tone::Bad,
            );
        }
    }
    invalidate(panel.hwnd);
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
            let toast = if reset {
                format!("FPS cap reset to {label}.")
            } else {
                format!("FPS cap set to {label}.")
            };
            let line = if reset {
                format!("Reset · Roblox FPS cap set to {label}.")
            } else {
                format!("Roblox FPS cap set to {label}.")
            };
            panel.last_toast = Some(Toast::temp(&toast, Tone::Good));
            say(panel, &line, Tone::Good);
        }
        fps::Outcome::NoFile => {
            panel.last_toast = Some(Toast::temp(
                &format!("FPS cap saved · {label}."),
                Tone::Good,
            ));
            say(panel, "Applied after Roblox's first run.", Tone::Neutral);
        }
        fps::Outcome::RobloxRunning => {
            panel.last_toast = Some(Toast::temp(
                "FPS cap saved · restart Roblox to apply.",
                Tone::Good,
            ));
            say(panel, "Restart Roblox to apply it.", Tone::Neutral);
        }
        fps::Outcome::Failed => {
            panel.last_toast = None;
            say(
                panel,
                "Roblox's settings file could not be written.",
                Tone::Bad,
            );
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
            say(panel, "Enter a number from 1 to 1004.", Tone::Bad);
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
    let on = flags_on(&payload::effective_flags());
    panel.sum_flags = if payload::settings_custom() {
        format!("Custom · {n} flags · {on} on")
    } else {
        format!("Default · {n} flags · {on} on")
    };
    let size = payload::cursor_size();
    let name = cursor_active_name();
    panel.sum_cursor = if size == payload::default_cursor_size() {
        name
    } else {
        format!("{name} · {size} px")
    };
    panel.sum_font = payload::app_font();
    let v = payload::app_fps();
    panel.sum_fps = if v == payload::FPS_DEFAULT {
        "1004 · Uncapped".to_string()
    } else {
        format!("{v} FPS")
    };
    panel.sum_text = payload::text_size_name(payload::app_text_size()).to_string();
    panel.sum_overlay = payload::app_overlay();
}

/// One-line description of what an imported bundle carried.
fn bundle_summary(bundle: &Bundle) -> String {
    let mut bits: Vec<String> = Vec::new();
    match &bundle.flags {
        FlagsPart::Custom(flags) => bits.push(format!("{} flags", flags.len())),
        FlagsPart::Default => bits.push("default flags".to_string()),
        FlagsPart::Keep => {}
    }
    if !bundle.fonts.is_empty() {
        bits.push(format!("{} saved fonts", bundle.fonts.len()));
    }
    if !bundle.cursor_library.is_empty() {
        bits.push(format!("{} saved cursors", bundle.cursor_library.len()));
    }
    match &bundle.cursor {
        CursorPart::Png(_) => bits.push("cursor".to_string()),
        CursorPart::Bundled => bits.push("default cursor".to_string()),
        CursorPart::Keep => {}
    }
    if let Some(px) = bundle.cursor_size {
        bits.push(format!("cursor {px} px"));
    }
    match &bundle.font {
        FontPart::Named(name) => bits.push(format!("font {name}")),
        FontPart::Default => bits.push("Outfit font".to_string()),
        FontPart::Keep => {}
    }
    if let Some(v) = bundle.fps {
        bits.push(format!("FPS {}", fps_value_label(v)));
    }
    if let Some(on) = bundle.overlay {
        bits.push(if on {
            "stats on".to_string()
        } else {
            "stats off".to_string()
        });
    }
    if let Some(v) = bundle.text_size {
        bits.push(format!("text size {}", payload::text_size_name(v)));
    }
    if bits.is_empty() {
        "profile".to_string()
    } else {
        bits.join(", ")
    }
}

/// Export everything straight into `Downloads\Miden Settings.json` (no file
/// dialog): flags, saved cursors, saved fonts, active picks, sizes, FPS cap,
/// text size and the performance stats switch.
fn app_export(panel: &mut Panel) {
    match payload::export_to_downloads() {
        Ok(path) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Miden Settings.json".to_string());
            panel.last_toast = Some(Toast::temp("Everything exported to Downloads.", Tone::Good));
            say(panel, &format!("Exported to Downloads\\{name} · flags, cursors, fonts, sizes, FPS cap, text size and stats in one file."), Tone::Good);
        }
        Err(e) => {
            panel.last_toast = None;
            say_parts(panel, &["Not exported: ", e], Tone::Bad);
        }
    }
}

fn app_import(panel: &mut Panel) {
    let Some(path) = pick_file(panel.hwnd, FileKind::BundleImport) else {
        return;
    };
    let Ok(text) = fs::read_to_string(&path) else {
        say(panel, "Could not read the file.", Tone::Bad);
        return;
    };
    match payload::import_bundle(&text) {
        Ok(bundle) => {
            let summary = bundle_summary(&bundle);
            refresh_summary(panel);
            let backup = exe_backup();
            let applied = apply_payload_to(&backup);
            let fps_out = fps::apply();
            let ts_out = textsize::apply();
            match applied {
                Ok(_) => {
                    if fps_out == fps::Outcome::RobloxRunning
                        || ts_out == fps::Outcome::RobloxRunning
                    {
                        let msg = format!("Imported {summary} · restart Roblox to apply the FPS cap and text size.");
                        panel.last_toast = Some(Toast::temp(
                            "Settings imported · restart Roblox to apply.",
                            Tone::Good,
                        ));
                        say(panel, &msg, Tone::Good);
                    } else {
                        let msg = format!("Imported {summary} · applied and locked.");
                        panel.last_toast =
                            Some(Toast::temp("Settings imported and applied.", Tone::Good));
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
            // Text size goes back to the Miden default: Small (Roblox's smallest).
            let ts_out = textsize::apply();
            match applied {
                Ok(_)
                    if fps_out == fps::Outcome::RobloxRunning
                        || ts_out == fps::Outcome::RobloxRunning =>
                {
                    panel.last_toast = Some(Toast::temp(
                        "All settings reset · restart Roblox to apply.",
                        Tone::Good,
                    ));
                    say(
                        panel,
                        "Reset · defaults restored · restart Roblox to apply FPS and text size.",
                        Tone::Good,
                    );
                }
                Ok(_) => {
                    panel.last_toast =
                        Some(Toast::temp("All settings reset to defaults.", Tone::Good));
                    say(panel, "Reset · default ClientSettings, anonymous 45 cursor, Outfit font, FPS 1004, Small text size.", Tone::Good);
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

/// True when the - / + button can move the value of this panel's slider.
fn step_enabled(panel: &Panel, hot: Hot) -> bool {
    match (panel.kind, hot) {
        (Kind::Cursors, Hot::Minus) => panel.c_size > payload::CURSOR_SIZE_MIN,
        (Kind::Cursors, Hot::Plus) => panel.c_size < payload::CURSOR_SIZE_MAX,
        (Kind::Fonts, Hot::Minus) => panel.t_size > payload::TEXT_SIZE_MIN,
        (Kind::Fonts, Hot::Plus) => panel.t_size < payload::TEXT_SIZE_MAX,
        (Kind::Fps, Hot::Minus) => panel.value > FPS_SLIDER_MIN,
        (Kind::Fps, Hot::Plus) => panel.value < FPS_SLIDER_MAX,
        _ => false,
    }
}

/// Move the slider value by exactly one step without saving yet. Hold-repeat
/// calls this on every tick; release saves and applies once.
fn step_local(panel: &mut Panel, hot: Hot) -> bool {
    let dir: i32 = if hot == Hot::Minus { -1 } else { 1 };
    match panel.kind {
        Kind::Cursors => {
            let next = (panel.c_size as i32 + dir).clamp(
                payload::CURSOR_SIZE_MIN as i32,
                payload::CURSOR_SIZE_MAX as i32,
            ) as u16;
            if next != panel.c_size {
                panel.c_size = next;
                invalidate(panel.hwnd);
                true
            } else {
                false
            }
        }
        Kind::Fonts => {
            let next = (panel.t_size as i32 + dir)
                .clamp(payload::TEXT_SIZE_MIN as i32, payload::TEXT_SIZE_MAX as i32)
                as u8;
            if next != panel.t_size {
                panel.t_size = next;
                invalidate(panel.hwnd);
                true
            } else {
                false
            }
        }
        Kind::Fps => {
            let next = (panel.value as i32 + dir)
                .clamp(FPS_SLIDER_MIN as i32, FPS_SLIDER_MAX as i32) as u16;
            if next != panel.value {
                fps_set_value(panel, next);
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

/// Save and apply the slider value after a - / + click or hold ends.
fn commit_step(panel: &mut Panel, _hot: Hot) {
    match panel.kind {
        Kind::Cursors => cursor_try_size(panel, panel.c_size),
        Kind::Fonts => {
            if payload::app_text_size() != panel.t_size {
                text_size_apply(panel, false);
            } else {
                invalidate(panel.hwnd);
            }
        }
        Kind::Fps => {
            if panel.value != payload::app_fps() {
                fps_apply(panel, false);
            } else {
                panel.fps_pending = false;
                invalidate(panel.hwnd);
            }
        }
        _ => {}
    }
}

/// Gap before the next hold-repeat step: shortens from 90 ms to 30 ms so a
/// held - / + button eases into a fast, smooth slide.
fn repeat_delay(count: u32) -> u32 {
    match count {
        0..=5 => 90,
        6..=11 => 65,
        12..=19 => 45,
        _ => 30,
    }
}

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
            Hot::Row(i) => row_click(panel, i, x_phys),
            _ => {}
        },
        Kind::Cursors => match hot {
            Hot::B0 => cursor_import(panel),
            Hot::B1 => cursor_export(panel),
            Hot::B2 => cursor_reset(panel),
            Hot::Remove => cursor_remove(panel),
            Hot::Minus | Hot::Plus => {
                if step_local(panel, hot) {
                    commit_step(panel, hot);
                }
            }
            Hot::Tile(i) => cursor_pick(panel, i),
            Hot::Fav(i) => cursor_toggle_favorite(panel, i),
            _ => {}
        },
        Kind::Fonts => match hot {
            Hot::B0 => fonts_reset(panel),
            Hot::B1 => fonts_add(panel),
            Hot::Remove => fonts_remove(panel),
            Hot::Minus | Hot::Plus => {
                if step_local(panel, hot) {
                    commit_step(panel, hot);
                }
            }
            Hot::Row(i) => fonts_select(panel, i),
            Hot::Fav(i) => fonts_toggle_favorite(panel, i),
            _ => {}
        },
        Kind::Fps => match hot {
            Hot::B0 => fps_reset(panel),
            Hot::Minus | Hot::Plus => {
                if step_local(panel, hot) {
                    commit_step(panel, hot);
                }
            }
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
                // Capture overlays (NVIDIA, Game Bar) need exclusive fullscreen
                // when the Performance stats overlay is off, so they can attach.
                match payload::set_app_overlay(next) {
                    Ok(()) => {
                        let _ = payload::set_app_overlays_off(!next);
                        #[cfg(windows)]
                        {
                            let mut r = miden_core::model::Report::default();
                            let _ = miden_core::tweaks::set_overlay_layers(!next, &mut r);
                        }
                        refresh_summary(panel);
                        if next {
                            say(
                                panel,
                                "Performance stats on · shows over Roblox while you play.",
                                Tone::Good,
                            );
                        } else {
                            say(
                                panel,
                                "Performance stats off · NVIDIA and Game Bar can record.",
                                Tone::Good,
                            );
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
    draw_button_enabled(p, panel, hot, b, label, primary, true);
}

fn draw_button_enabled(
    p: &Painter,
    panel: &Panel,
    hot: Hot,
    b: B,
    label: &str,
    primary: bool,
    enabled: bool,
) {
    let active = enabled && panel.hot == hot;
    let down = enabled && panel.down && panel.pressed == hot;
    let (fill, line, color): (u32, u32, u32) = if !enabled {
        (0, 0xFF1E1E1E, 0xFF4E4E4E)
    } else if primary {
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
    p.text(
        label,
        if primary {
            Weight::SemiLight
        } else {
            Weight::Regular
        },
        11.5,
        color,
        b.x,
        b.y,
        b.w,
        b.h,
        Align::Center,
    );
}

/// Compact - / + step button beside a slider.
fn draw_step(p: &Painter, panel: &Panel, hot: Hot, b: B, plus: bool, enabled: bool) {
    let active = enabled && panel.hot == hot;
    let down = enabled && panel.down && panel.pressed == hot;
    let (fill, line): (u32, u32) = if !enabled {
        (0, 0xFF1E1E1E)
    } else if down {
        (0xFF1C1C1C, 0xFF404040)
    } else if active {
        (0xFF151515, 0xFF383838)
    } else {
        (0xFF0A0A0A, 0xFF2A2A2A)
    };
    if fill != 0 {
        p.fill_round(b.x, b.y, b.w, b.h, b.h / 2.0, fill);
    }
    p.stroke_round(b.x, b.y, b.w, b.h, b.h / 2.0, line, 1.0);
    let color = if !enabled {
        0xFF4A4A4A
    } else if active {
        0xFFF2F2F2
    } else {
        0xFFB8B8B8
    };
    let cx = b.x + b.w / 2.0;
    let cy = b.y + b.h / 2.0;
    let r = 4.2 * p.scale;
    p.line(cx - r, cy, cx + r, cy, color, 1.3 * p.scale + 0.1);
    if plus {
        p.line(cx, cy - r, cx, cy + r, color, 1.3 * p.scale + 0.1);
    }
}

/// Rounded search / value field: pill fill with a hairline border. The native
/// EDIT control sits inset inside it with a rounded region of its own.
fn draw_field(p: &Painter, b: B) {
    p.fill_round(b.x, b.y, b.w, b.h, b.h / 2.0, FIELD_BG);
    p.stroke_round(
        b.x + 0.5,
        b.y + 0.5,
        (b.w - 1.0).max(0.0),
        (b.h - 1.0).max(0.0),
        (b.h - 1.0) / 2.0,
        C_LINE,
        1.0,
    );
}

/// Draggable scrollbar on the right edge of the Settings, Cursors and Fonts
/// lists: a slim track with a thumb that can be held and moved up or down.
fn draw_scrollbar(p: &Painter, panel: &Panel) {
    let Some((top, h, visible, total)) = scroll_info(panel) else {
        return;
    };
    if total <= visible || total == 0 {
        return;
    }
    let s = p.scale;
    let lw = panel.lw;
    let dragging = panel.sb_drag != 0;
    let hover = panel.hot == Hot::Scrollbar;
    let (thumb_h, y) = scrollbar_thumb(top, h, visible, total, list_scroll(panel));
    let tx = lw - 10.0;
    p.fill_round(tx * s, top * s, 3.0 * s, h * s, 1.5 * s, 0xFF1C1C1C);
    let w = if dragging || hover { 4.0 } else { 3.0 };
    let color = if dragging {
        0xFFB5B5B5
    } else if hover {
        0xFF8A8A8A
    } else {
        0xFF474747
    };
    p.fill_round(
        (tx - (w - 3.0) / 2.0) * s,
        y * s,
        w * s,
        thumb_h * s,
        w * s / 2.0,
        color,
    );
}

/// Five-point star for the favorite button: filled gold when saved, outline
/// otherwise; hover brightens it. Uses a fixed array so painting allocates
/// nothing for the stars.
fn draw_star(p: &Painter, cx: f32, cy: f32, r: f32, filled: bool, color: u32) {
    let s = p.scale;
    let inner = r * 0.46;
    let mut pts = [(0.0f32, 0.0f32); 10];
    for (i, pt) in pts.iter_mut().enumerate() {
        let angle = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / 5.0;
        let rr = if i % 2 == 0 { r } else { inner };
        *pt = (
            cx + (angle.cos() as f32) * rr * s,
            cy + (angle.sin() as f32) * rr * s,
        );
    }
    if filled {
        p.fill_poly(&pts, color);
    } else {
        for i in 0..10 {
            let a = pts[i];
            let b = pts[(i + 1) % 10];
            p.line(a.0, a.1, b.0, b.1, color, 1.0 * s + 0.08);
        }
    }
}

/// Shared compact panel header: one title row with the right-hand info and
/// the close button. `info_right` is the right edge of the info text (logical
/// px): the panel edge, or the search box edge on Cursors and Fonts.
fn draw_header(
    p: &Painter,
    panel: &Panel,
    title: &str,
    info: &str,
    info_color: u32,
    info_right: f32,
) {
    let s = p.scale;
    let lw = panel.lw;
    p.text(
        title,
        Weight::Light,
        17.0,
        C_TEXT,
        16.0 * s,
        5.0 * s,
        200.0 * s,
        22.0 * s,
        Align::Left,
    );
    let info_x = 84.0;
    let info_w = (info_right - info_x).max(0.0);
    let info = if info_w > 20.0 {
        fit_text(p, info, Weight::Regular, 9.5, info_w - 4.0)
    } else {
        String::new()
    };
    p.text(
        &info,
        Weight::Regular,
        9.5,
        info_color,
        info_x * s,
        6.0 * s,
        info_w * s,
        20.0 * s,
        Align::Right,
    );
    let cb = close_box(s, lw);
    let c_hot = panel.hot == Hot::Close;
    let ccx = cb.x + cb.w / 2.0;
    let ccy = cb.y + cb.h / 2.0;
    if c_hot {
        p.circle(ccx, ccy, 12.0 * s, 0xFF161616);
    }
    let ccol = if c_hot { 0xFFF2F2F2 } else { 0xFF8A8A8A };
    let d = 3.8 * s;
    p.line(ccx - d, ccy - d, ccx + d, ccy + d, ccol, 1.3 * s + 0.1);
    p.line(ccx - d, ccy + d, ccx + d, ccy - d, ccol, 1.3 * s + 0.1);
}

/// Status line under the buttons. Nothing is drawn while there is no message:
/// there are no hint lines.
fn draw_status(p: &Painter, panel: &Panel, y: f32) {
    if panel.status.is_empty() {
        return;
    }
    let s = p.scale;
    let x = 18.0;
    let w = panel.lw - 36.0;
    let color = tone_color(panel.tone);
    let lines = wrap_two(&panel.status, (w / 4.9) as usize);
    for (i, line) in lines.iter().take(2).enumerate() {
        p.text(
            line,
            Weight::Regular,
            9.5,
            color,
            x * s,
            y * s + i as f32 * 13.0 * s,
            w * s,
            13.0 * s,
            Align::Left,
        );
    }
}

/// Rolling dot spinner: eight dots on a ring, the head is brightest. All
/// shades are opaque grays so they composite cleanly on the dark surface.
fn draw_spinner(p: &Painter, panel: &Panel, cx: f32, cy: f32, r: f32) {
    let s = p.scale;
    let head = (panel.spin as usize) % 8;
    for i in 0..8 {
        let angle = i as f32 * std::f32::consts::TAU / 8.0 - std::f32::consts::FRAC_PI_2;
        let age = (head + 8 - i) % 8;
        let shade = match age {
            0 => 0xFFF2F2F2,
            1 => 0xFFC8C8C8,
            2 => 0xFFA0A0A0,
            3 => 0xFF808080,
            4 => 0xFF646464,
            5 => 0xFF4E4E4E,
            6 => 0xFF3C3C3C,
            _ => 0xFF303030,
        };
        p.circle(
            cx * s + angle.cos() * r * s,
            cy * s + angle.sin() * r * s,
            1.15 * s,
            shade,
        );
    }
}

/// Text for the bottom loading pill, or None when nothing is loading.
fn loading_label(panel: &Panel) -> Option<&'static str> {
    match panel.kind {
        Kind::Cursors => {
            if panel.cloud_cursors_state == CloudState::Loading {
                Some("Loading cloud cursors…")
            } else if panel.cursor_loading {
                Some("Loading cursors…")
            } else {
                None
            }
        }
        Kind::Fonts => {
            if panel.cloud_fonts_state == CloudState::Loading {
                Some("Loading cloud fonts…")
            } else if panel.font_loading {
                Some("Loading fonts…")
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Compact loading line, drawn like the status line with no box behind it:
/// the rolling dot spinner sits where the text starts and the label follows
/// on the same 13 px baseline row.
fn draw_loading_line(p: &Painter, panel: &Panel, x: f32, y: f32, label: &str) {
    let s = p.scale;
    draw_spinner(p, panel, x + 4.0, y + 6.5, 4.0);
    p.text(
        label,
        Weight::Regular,
        9.5,
        C_SOFT,
        (x + 12.0) * s,
        y * s,
        (panel.lw - x - 30.0) * s,
        13.0 * s,
        Align::Left,
    );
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
    let info = format!(
        "{} · {} on · {}",
        flag_label(panel.flags.len()),
        flags_on(&panel.flags),
        profile
    );
    let info_color = if dirty { 0xFFA8A8A8 } else { C_FAINT };
    draw_header(p, panel, "ClientSettings", &info, info_color, lw - 44.0);

    // Table frame and column headers.
    p.stroke_round(
        TABLE_X * s,
        TABLE_Y * s,
        TABLE_W * s,
        TABLE_H * s,
        8.0 * s,
        C_LINE,
        1.0,
    );
    let hy = TABLE_Y * s;
    p.text(
        "FLAG",
        Weight::Light,
        8.0,
        C_HINT,
        KEY_X * s,
        hy,
        80.0 * s,
        HEADER_H * s,
        Align::Left,
    );
    p.text(
        "VALUE",
        Weight::Light,
        8.0,
        C_HINT,
        VALUE_X * s,
        hy,
        80.0 * s,
        HEADER_H * s,
        Align::Left,
    );
    p.line(
        (TABLE_X + 1.0) * s,
        (TABLE_Y + HEADER_H) * s,
        (TABLE_X + TABLE_W - 1.0) * s,
        (TABLE_Y + HEADER_H) * s,
        0xFF1D1D1D,
        1.0,
    );

    // Add and remove buttons in the header.
    for (hot, b, plus) in [
        (Hot::Add, add_box(s), true),
        (Hot::Remove, remove_box(s), false),
    ] {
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
        let selected = panel.sel == Some(i);
        if selected {
            p.fill_round(
                (TABLE_X + 4.0) * s,
                y + 1.0 * s,
                (TABLE_W - 8.0) * s,
                23.0 * s,
                5.0 * s,
                0xFF121212,
            );
        } else if panel.hot == Hot::Row(i) {
            p.fill_round(
                (TABLE_X + 4.0) * s,
                y + 1.0 * s,
                (TABLE_W - 8.0) * s,
                23.0 * s,
                5.0 * s,
                0xFF0B0B0B,
            );
        }
        let key = fit_text(p, &panel.flags[i].key, Weight::Regular, 10.5, KEY_MAX_W);
        p.text(
            &key,
            Weight::Regular,
            10.5,
            if selected { C_TEXT } else { 0xFFDCDCDC },
            KEY_X * s,
            y,
            KEY_MAX_W * s,
            ROW_H * s,
            Align::Left,
        );
        let value_text = panel.flags[i].value.text();
        let value = fit_text(p, &value_text, Weight::Regular, 10.5, VALUE_MAX_W);
        p.text(
            &value,
            Weight::Regular,
            10.5,
            value_color(&panel.flags[i].value, selected),
            VALUE_X * s,
            y,
            VALUE_MAX_W * s,
            ROW_H * s,
            Align::Left,
        );
    }

    draw_scrollbar(p, panel);

    draw_button(
        p,
        panel,
        Hot::B0,
        row_btn(s, lw, SETTINGS_BTN_Y, 0),
        "Import",
        false,
    );
    draw_button(
        p,
        panel,
        Hot::B1,
        row_btn(s, lw, SETTINGS_BTN_Y, 1),
        "Export",
        false,
    );
    draw_button(
        p,
        panel,
        Hot::B2,
        row_btn(s, lw, SETTINGS_BTN_Y, 2),
        "Reset",
        false,
    );
    draw_status(p, panel, SETTINGS_STATUS_Y);
}

fn draw_cursors(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    let src = &panel.c_src;
    let name = src.label();
    let saved = panel.saved_cursors;
    let mut info = match src {
        CursorSource::Aura | CursorSource::Variant(_) => {
            let index = match src {
                CursorSource::Variant(i) => *i,
                _ => 0,
            };
            format!("{}/{} bundled", index + 1, payload::CURSOR_VARIANTS.len())
        }
        _ => "your cursor".to_string(),
    };
    if saved > 0 {
        info = format!("{saved} saved · {info}");
    }
    if !panel.search.trim().is_empty() {
        let cloud_total = panel.cloud_cursors.len();
        let known_cloud = if panel.cloud_cursors_state == CloudState::Ready {
            cloud_total
        } else {
            panel.cloud_cursors_shown.min(cloud_total)
        };
        // Cloud cursors already saved in the library show once, as library
        // tiles, so they are not counted twice in the total.
        let duplicates = panel
            .cloud_cursors
            .iter()
            .take(known_cloud)
            .filter(|c| {
                panel
                    .saved_cursor_names
                    .iter()
                    .any(|n| *n == c.name.to_ascii_lowercase())
            })
            .count();
        let total = payload::CURSOR_VARIANTS.len() + saved + known_cloud.saturating_sub(duplicates);
        info = format!("{} of {total} match", panel.cells.len());
    }
    draw_header(p, panel, "Cursors", &info, C_FAINT, SEARCH_X - 8.0);
    draw_field(p, bx(s, SEARCH_X, SEARCH_Y, SEARCH_W, SEARCH_H));

    // Active cursor preview.
    p.fill_round(
        16.0 * s,
        CURSOR_PREVIEW_Y * s,
        CURSOR_PREVIEW * s,
        CURSOR_PREVIEW * s,
        11.0 * s,
        0xFF0B0B0B,
    );
    p.stroke_round(
        16.0 * s,
        CURSOR_PREVIEW_Y * s,
        CURSOR_PREVIEW * s,
        CURSOR_PREVIEW * s,
        11.0 * s,
        0xFF1F1F1F,
        1.0,
    );
    draw_fit_content(
        p,
        &panel.cursor_png,
        panel.cursor_fit,
        20.0,
        40.0,
        54.0,
        54.0,
    );

    // Name and the Remove button for saved cursors.
    p.text(
        "IN USE",
        Weight::Light,
        8.0,
        C_HINT,
        CURSOR_INFO_X * s,
        37.0 * s,
        90.0 * s,
        10.0 * s,
        Align::Left,
    );
    let shown_name = fit_text(p, &name, Weight::SemiLight, 16.5, 236.0);
    p.text(
        &shown_name,
        Weight::SemiLight,
        16.5,
        C_TEXT,
        CURSOR_INFO_X * s,
        46.0 * s,
        236.0 * s,
        21.0 * s,
        Align::Left,
    );
    let can_remove = !matches!(src, CursorSource::Aura | CursorSource::Variant(_));
    draw_button_enabled(
        p,
        panel,
        Hot::Remove,
        cursor_remove_box(s),
        "Remove",
        false,
        can_remove,
    );

    // Cursor size: caption, value, [-] slider [+] strip.
    let default_px = panel.c_default_px;
    p.text(
        "SIZE",
        Weight::Light,
        8.0,
        C_HINT,
        CURSOR_INFO_X * s,
        74.0 * s,
        60.0 * s,
        11.0 * s,
        Align::Left,
    );
    let size_text = format!("{} px", panel.c_size);
    let size_color = if panel.dragging || panel.c_dragging {
        0xFFF2F2F2
    } else if panel.c_size == default_px {
        C_SOFT
    } else {
        C_TEXT
    };
    p.text(
        &size_text,
        Weight::Regular,
        9.5,
        size_color,
        200.0 * s,
        73.0 * s,
        224.0 * s,
        13.0 * s,
        Align::Right,
    );
    draw_step(
        p,
        panel,
        Hot::Minus,
        cursor_minus_box(s),
        false,
        panel.c_size > payload::CURSOR_SIZE_MIN,
    );
    draw_step(
        p,
        panel,
        Hot::Plus,
        cursor_plus_box(s),
        true,
        panel.c_size < payload::CURSOR_SIZE_MAX,
    );
    let t = cursor_ratio(panel.c_size);
    p.fill_round(
        CS_X0 * s,
        (CS_Y - 1.3) * s,
        (CS_X1 - CS_X0) * s,
        2.6 * s,
        1.3 * s,
        C_LINE,
    );
    if t > 0.0 {
        p.fill_round(
            CS_X0 * s,
            (CS_Y - 1.3) * s,
            (CS_X1 - CS_X0) * t * s,
            2.6 * s,
            1.3 * s,
            0xFFF2F2F2,
        );
    }
    let kx = (CS_X0 + (CS_X1 - CS_X0) * t) * s;
    let ky = CS_Y * s;
    let hot_slider = panel.hot == Hot::Slider || panel.c_dragging;
    p.circle(kx, ky, 7.6 * s, 0xFF000000);
    p.circle(
        kx,
        ky,
        if hot_slider { 6.4 * s } else { 5.4 * s },
        if hot_slider { 0xFFFFFFFF } else { 0xFFF2F2F2 },
    );

    p.line(
        16.0 * s,
        112.0 * s,
        (lw - 16.0) * s,
        112.0 * s,
        0xFF1D1D1D,
        1.0,
    );

    // Scrollable grid: bundled variants, saved library cursors, cloud cursors.
    if panel.cells.is_empty() && !panel.search.trim().is_empty() {
        let busy = cloud_busy(panel);
        let text = if busy {
            "Searching cloud cursors…".to_string()
        } else {
            format!("No cursors match \"{}\"", panel.search.trim())
        };
        let msg = fit_text(p, &text, Weight::Regular, 11.0, 380.0);
        p.text(
            &msg,
            Weight::Regular,
            11.0,
            C_SOFT,
            16.0 * s,
            170.0 * s,
            (lw - 32.0) * s,
            18.0 * s,
            Align::Center,
        );
        if busy {
            let tw = p.measure(&msg, Weight::Regular, 11.0) / s;
            draw_spinner(p, panel, (lw - tw) / 2.0 - 10.0, 179.0, 4.0);
        }
    }
    let favorites = &panel.fav_cursors;
    for k in 0..GRID_ROWS * TILE_COLS {
        let i = panel.c_scroll * TILE_COLS + k;
        let Some((cell, png)) = panel.cells.get(i) else {
            break;
        };
        let b = tile_box(s, k);
        let selected = cursor_cell_active(src, cell);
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
        if png.is_empty() {
            p.text(
                "…",
                Weight::Regular,
                11.0,
                C_HINT,
                b.x,
                b.y,
                b.w,
                b.h,
                Align::Center,
            );
        } else {
            let fit = panel.cell_fits.get(i).copied().flatten();
            let lx = GRID_X + (k % TILE_COLS) as f32 * (TILE + TILE_GAP);
            let ly = GRID_Y + (k / TILE_COLS) as f32 * GRID_PITCH_Y;
            draw_fit_content(p, png, fit, lx + 5.0, ly + 5.0, TILE - 10.0, TILE - 10.0);
        }
        // Every tile carries a small star: gold when the cursor is a
        // favorite, outline otherwise. Favorites sit at the top of the grid.
        let rb = tile_star_box(s, k);
        let fav = cursor_cell_favorite_id(cell)
            .map(|id| favorites.contains(&id))
            .unwrap_or(false);
        let hot_fav = panel.hot == Hot::Fav(i);
        let star_color = if fav {
            if hot_fav {
                0xFFFFE08A
            } else {
                0xFFF5C451
            }
        } else if hot_fav {
            0xFFF2F2F2
        } else {
            0xFF7C7C7C
        };
        draw_star(
            p,
            rb.x + rb.w / 2.0,
            rb.y + rb.h / 2.0,
            5.4,
            fav,
            star_color,
        );
    }
    draw_scrollbar(p, panel);

    draw_button(p, panel, Hot::B0, cursor_btn(s, 0), "Import", false);
    draw_button(p, panel, Hot::B1, cursor_btn(s, 1), "Export", false);
    draw_button(p, panel, Hot::B2, cursor_btn(s, 2), "Reset", false);
    if let Some(label) = loading_label(panel) {
        draw_loading_line(p, panel, 18.0, CURSOR_STATUS_Y, label);
    } else {
        draw_status(p, panel, CURSOR_STATUS_Y);
    }
}

fn draw_fonts(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    let current = &panel.cur_font;
    let info = if panel.search.trim().is_empty() {
        format!("{} fonts", font_rows_count(panel))
    } else {
        let cloud_total = panel.cloud_fonts.len();
        let known_cloud = if panel.cloud_fonts_state == CloudState::Ready {
            cloud_total
        } else {
            panel.cloud_fonts_shown.min(cloud_total)
        };
        // Cloud fonts already saved as custom fonts show once, as custom
        // rows, so they are not counted twice in the total.
        let duplicates = panel
            .cloud_fonts
            .iter()
            .take(known_cloud)
            .filter(|c| {
                panel
                    .saved_font_names
                    .iter()
                    .any(|n| *n == c.name.to_ascii_lowercase())
            })
            .count();
        let total =
            payload::FONTS.len() + panel.saved_fonts + known_cloud.saturating_sub(duplicates);
        format!("{} of {total} match", font_rows_count(panel))
    };
    draw_header(p, panel, "Fonts", &info, C_FAINT, SEARCH_X - 8.0);
    draw_field(p, bx(s, SEARCH_X, SEARCH_Y, SEARCH_W, SEARCH_H));

    if panel.font_rows.is_empty() && !panel.search.trim().is_empty() {
        let busy = cloud_busy(panel);
        let text = if busy {
            "Searching cloud fonts…".to_string()
        } else {
            format!("No fonts match \"{}\"", panel.search.trim())
        };
        let msg = fit_text(p, &text, Weight::Regular, 11.0, 380.0);
        p.text(
            &msg,
            Weight::Regular,
            11.0,
            C_SOFT,
            12.0 * s,
            110.0 * s,
            (lw - 24.0) * s,
            18.0 * s,
            Align::Center,
        );
        if busy {
            let tw = p.measure(&msg, Weight::Regular, 11.0) / s;
            draw_spinner(p, panel, (lw - tw) / 2.0 - 10.0, 119.0, 4.0);
        }
    }
    let favorites = &panel.fav_fonts;

    for k in 0..FONT_ROWS {
        let i = panel.f_scroll + k;
        if panel.font_rows.get(i).is_none() {
            break;
        }
        let y = FONT_LIST_Y + k as f32 * FONT_ROW_H;
        let b = bx(s, 12.0, y, lw - 28.0, FONT_ROW_H - 2.0);
        let raw_name = font_row_name(panel, i);
        let name = font_label(&raw_name);
        let is_current = raw_name.as_str() == current.as_str();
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
                p.text_face(
                    face.family,
                    &name,
                    14.0,
                    color,
                    26.0 * s,
                    y * s,
                    240.0 * s,
                    row_h,
                    Align::Left,
                );
                p.text_face(
                    face.family,
                    "Roblox 0123",
                    12.0,
                    if is_current { 0xFF9A9A9A } else { 0xFF6F6F6F },
                    (lw - 194.0) * s,
                    y * s,
                    92.0 * s,
                    row_h,
                    Align::Right,
                );
            }
            None => {
                p.text(
                    &name,
                    Weight::Regular,
                    11.0,
                    color,
                    26.0 * s,
                    y * s,
                    240.0 * s,
                    row_h,
                    Align::Left,
                );
            }
        }
        // The star that replaced the old dot / × control: gold when the font
        // is a favorite, outline otherwise. Favorites sit at the top.
        let rb = font_star_box(s, lw, k);
        let fav = favorites.iter().any(|f| f.eq_ignore_ascii_case(&raw_name));
        let hot_fav = panel.hot == Hot::Fav(i);
        let star_color = if fav {
            if hot_fav {
                0xFFFFE08A
            } else {
                0xFFF5C451
            }
        } else if hot_fav {
            0xFFF2F2F2
        } else {
            0xFF7C7C7C
        };
        draw_star(
            p,
            rb.x + rb.w / 2.0,
            rb.y + rb.h / 2.0,
            5.6,
            fav,
            star_color,
        );
    }
    draw_scrollbar(p, panel);

    // Text size: Roblox's own PreferredTextSize token; Small (1) is the default.
    p.text(
        "TEXT SIZE",
        Weight::Light,
        8.0,
        C_HINT,
        18.0 * s,
        220.0 * s,
        90.0 * s,
        11.0 * s,
        Align::Left,
    );
    let saved_ts = panel.saved_text_size;
    let ts_name = payload::text_size_name(panel.t_size);
    let ts_text = if saved_ts == payload::TEXT_SIZE_DEFAULT {
        format!("{ts_name} · default")
    } else {
        ts_name.to_string()
    };
    let ts_color = if panel.t_dragging {
        0xFFF2F2F2
    } else if saved_ts == payload::TEXT_SIZE_DEFAULT {
        C_SOFT
    } else {
        C_TEXT
    };
    p.text(
        &ts_text,
        Weight::Regular,
        9.5,
        ts_color,
        (lw - 242.0) * s,
        219.0 * s,
        226.0 * s,
        13.0 * s,
        Align::Right,
    );
    draw_step(
        p,
        panel,
        Hot::Minus,
        text_minus_box(s),
        false,
        panel.t_size > payload::TEXT_SIZE_MIN,
    );
    draw_step(
        p,
        panel,
        Hot::Plus,
        text_plus_box(s),
        true,
        panel.t_size < payload::TEXT_SIZE_MAX,
    );
    let tt = text_size_ratio(panel.t_size);
    p.fill_round(
        TS_X0 * s,
        (TS_Y - 1.3) * s,
        (TS_X1 - TS_X0) * s,
        2.6 * s,
        1.3 * s,
        C_LINE,
    );
    if tt > 0.0 {
        p.fill_round(
            TS_X0 * s,
            (TS_Y - 1.3) * s,
            (TS_X1 - TS_X0) * tt * s,
            2.6 * s,
            1.3 * s,
            0xFFF2F2F2,
        );
    }
    let kx = (TS_X0 + (TS_X1 - TS_X0) * tt) * s;
    let ky = TS_Y * s;
    let hot_ts = panel.hot == Hot::Slider || panel.t_dragging;
    p.circle(kx, ky, 7.6 * s, 0xFF000000);
    p.circle(
        kx,
        ky,
        if hot_ts { 6.4 * s } else { 5.4 * s },
        if hot_ts { 0xFFFFFFFF } else { 0xFFF2F2F2 },
    );

    draw_button(p, panel, Hot::B0, font_btn(s, 0), "Reset", false);
    draw_button(p, panel, Hot::B1, font_btn(s, 1), "Add font", false);
    draw_button_enabled(
        p,
        panel,
        Hot::Remove,
        font_btn(s, 2),
        "Remove",
        false,
        panel.can_remove_font,
    );
    if let Some(label) = loading_label(panel) {
        draw_loading_line(p, panel, 18.0, FONT_STATUS_Y, label);
    } else {
        draw_status(p, panel, FONT_STATUS_Y);
    }
}

fn draw_fps(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    let typed = edit_text(panel.edit_a)
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|v| (payload::FPS_MIN..=payload::FPS_MAX).contains(v));
    let (info, info_color) = match typed {
        Some(v) => (fps_state(v), C_FAINT),
        None => ("Enter 1–1004", C_HINT_BAD),
    };
    draw_header(p, panel, "FPS cap", info, info_color, lw - 44.0);

    // Big number and its unit.
    let number = panel.value.to_string();
    p.text(
        &number,
        Weight::Light,
        42.0,
        C_TEXT,
        16.0 * s,
        40.0 * s,
        200.0 * s,
        52.0 * s,
        Align::Left,
    );
    let nw = p.measure(&number, Weight::Light, 42.0) / s;
    p.text(
        "FPS",
        Weight::Regular,
        10.5,
        C_FAINT,
        (18.0 + nw + 7.0) * s,
        66.0 * s,
        40.0 * s,
        16.0 * s,
        Align::Left,
    );

    // Typed value in a rounded pill field.
    p.text(
        "VALUE",
        Weight::Light,
        8.0,
        C_HINT,
        FPS_BOX_X * s,
        37.0 * s,
        FPS_BOX_W * s,
        11.0 * s,
        Align::Left,
    );
    draw_field(p, bx(s, FPS_BOX_X, FPS_BOX_Y, FPS_BOX_W, FPS_BOX_H));

    // Slider with - / + step buttons on both ends.
    let t = slider_ratio(panel.value);
    let ty = 118.0;
    p.fill_round(
        SLIDER_X0 * s,
        ty * s,
        (SLIDER_X1 - SLIDER_X0) * s,
        2.6 * s,
        1.3 * s,
        C_LINE,
    );
    if t > 0.0 {
        p.fill_round(
            SLIDER_X0 * s,
            ty * s,
            (SLIDER_X1 - SLIDER_X0) * t * s,
            2.6 * s,
            1.3 * s,
            0xFFF2F2F2,
        );
    }
    let kx = (SLIDER_X0 + (SLIDER_X1 - SLIDER_X0) * t) * s;
    let ky = (ty + 1.3) * s;
    let hot_slider = panel.hot == Hot::Slider || panel.dragging;
    p.circle(kx, ky, 7.4 * s, 0xFF000000);
    p.circle(
        kx,
        ky,
        if hot_slider { 6.4 * s } else { 5.6 * s },
        if hot_slider { 0xFFFFFFFF } else { 0xFFF2F2F2 },
    );
    draw_step(
        p,
        panel,
        Hot::Minus,
        fps_minus_box(s),
        false,
        panel.value > FPS_SLIDER_MIN,
    );
    draw_step(
        p,
        panel,
        Hot::Plus,
        fps_plus_box(s),
        true,
        panel.value < FPS_SLIDER_MAX,
    );

    // Presets.
    for (i, &v) in FPS_PRESETS.iter().enumerate() {
        let b = preset_box(s, i);
        let active = panel.value == v;
        let hover = panel.hot == Hot::Preset(i);
        let label = if v == payload::FPS_DEFAULT {
            "Uncapped".to_string()
        } else {
            v.to_string()
        };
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
        p.text(
            &label,
            Weight::Regular,
            10.5,
            color,
            b.x,
            b.y,
            b.w,
            b.h,
            Align::Center,
        );
    }

    draw_button(
        p,
        panel,
        Hot::B0,
        bx(s, 16.0, FPS_RESET_Y, 110.0, PANEL_BTN_H),
        "Reset",
        false,
    );
    draw_status(p, panel, FPS_STATUS_Y);
}

fn draw_app(p: &Painter, panel: &Panel) {
    let s = p.scale;
    let lw = panel.lw;
    draw_header(
        p,
        panel,
        "Miden",
        &format!("v{}", install::VERSION),
        C_FAINT,
        lw - 44.0,
    );

    let overlay_value = if panel.sum_overlay { "On" } else { "Off" };
    let rows = [
        ("ClientSettings", panel.sum_flags.as_str()),
        ("Cursors", panel.sum_cursor.as_str()),
        ("Font", panel.sum_font.as_str()),
        ("FPS cap", panel.sum_fps.as_str()),
        ("Text size", panel.sum_text.as_str()),
        ("Performance stats", overlay_value),
    ];
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = 36.0 + i as f32 * 24.0;
        let is_overlay = i == 5;
        if is_overlay && panel.hot == Hot::Overlay {
            p.fill_round(
                12.0 * s,
                y * s,
                (lw - 24.0) * s,
                24.0 * s,
                7.0 * s,
                0xFF101010,
            );
        }
        p.text(
            label,
            Weight::Regular,
            10.5,
            C_SOFT,
            18.0 * s,
            y * s,
            200.0 * s,
            24.0 * s,
            Align::Left,
        );
        let value = fit_text(p, value, Weight::SemiLight, 11.0, 224.0);
        let value_color = if is_overlay {
            if panel.sum_overlay {
                C_GOOD
            } else {
                0xFF8A8A8A
            }
        } else {
            0xFFF0F0F0
        };
        p.text(
            &value,
            Weight::SemiLight,
            11.0,
            value_color,
            (lw - 254.0) * s,
            y * s,
            236.0 * s,
            24.0 * s,
            Align::Right,
        );
        p.line(
            18.0 * s,
            (y + 24.0) * s,
            (lw - 18.0) * s,
            (y + 24.0) * s,
            0xFF1B1B1B,
            1.0,
        );
    }

    draw_button(
        p,
        panel,
        Hot::B0,
        row_btn(s, lw, APP_BTN_Y, 0),
        "Export",
        true,
    );
    draw_button(
        p,
        panel,
        Hot::B1,
        row_btn(s, lw, APP_BTN_Y, 1),
        "Import",
        false,
    );
    draw_button(
        p,
        panel,
        Hot::B2,
        row_btn(s, lw, APP_BTN_Y, 2),
        "Reset",
        false,
    );
    draw_status(p, panel, APP_STATUS_Y);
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
            hbr_background: unsafe {
                GetStockObject(4 /* BLACK_BRUSH */)
            },
            menu_name: ptr::null(),
            class_name: class.as_ptr(),
            h_icon_sm: ptr::null_mut(),
        };
        unsafe { RegisterClassExW(&wc) }
    });
    hinstance
}

/// Clip an EDIT control to a smooth rounded pill so square native corners
/// never show inside a rounded field.
fn round_edit(edit: Hwnd, w_px: i32, h_px: i32, r_px: i32) {
    if edit.is_null() || w_px <= 0 || h_px <= 0 {
        return;
    }
    let r = (r_px * 2).max(1);
    unsafe {
        let rgn = CreateRoundRectRgn(0, 0, w_px + 1, h_px + 1, r, r);
        if !rgn.is_null() {
            SetWindowRgn(edit, rgn, 1);
        }
    }
}

fn make_edit(
    parent: Hwnd,
    hinstance: Hinstance,
    style: u32,
    hfont: Hfont,
    limit: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    s: f32,
    visible: bool,
) -> Hwnd {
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
            SendMessageW(
                edit,
                EM_SETMARGINS,
                3, /* EC_LEFTMARGIN|EC_RIGHTMARGIN */
                (6 | (6 << 16)) as isize,
            );
            SendMessageW(edit, EM_SETBKGNDCOLOR, 0, EDIT_BG as isize);
        }
    }
    edit
}

/// Open panels on the main UI thread: (kind, hwnd). Panels are modeless and
/// several can be open at once; the owner window stays fully usable.
static OPEN_PANELS: Mutex<Vec<(Kind, isize)>> = Mutex::new(Vec::new());

/// True when `kind` already has an open panel; brings it to the front.
fn focus_existing(kind: Kind) -> bool {
    let hwnd = match OPEN_PANELS.lock() {
        Ok(list) => list
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|&(_, h)| h as Hwnd),
        Err(_) => None,
    };
    let Some(hwnd) = hwnd else { return false };
    unsafe {
        if IsWindow(hwnd) != 0 {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            return true;
        }
    }
    if let Ok(mut list) = OPEN_PANELS.lock() {
        list.retain(|&(_, h)| h != hwnd as isize);
    }
    false
}

fn open(owner: Hwnd, scale: f32, kind: Kind) -> Option<Toast> {
    // One panel per tool: clicking the same tool again brings it forward.
    if focus_existing(kind) {
        return None;
    }
    let hinstance = ensure_class();
    let lw = PANEL_W;
    let lh = panel_height(kind);
    let pw = (lw * scale).round() as i32;
    let ph = (lh * scale).round() as i32;

    let mut owner_rect = Rect::default();
    let (cx, cy) = unsafe {
        if GetWindowRect(owner, &mut owner_rect) != 0 {
            (
                (owner_rect.left + owner_rect.right) / 2,
                (owner_rect.top + owner_rect.bottom) / 2,
            )
        } else {
            (640, 420)
        }
    };
    // Cascade extra panels a little so several open panels stay readable.
    let cascade = OPEN_PANELS.lock().map(|l| l.len().min(3)).unwrap_or(0) as i32;
    let step = (24.0 * scale) as i32 * cascade;
    let (ox, oy) = (cx + step, cy + step);

    let arrow = unsafe { LoadCursorW(ptr::null_mut(), 32512usize as *const u16) };
    let hand = unsafe { LoadCursorW(ptr::null_mut(), 32649usize as *const u16) };

    let mut panel = Box::new(Panel {
        hwnd: ptr::null_mut(),
        owner,
        kind,
        scale,
        pw,
        ph,
        lw,
        hot: Hot::None,
        pressed: Hot::None,
        down: false,
        repeat_hot: Hot::None,
        repeat_count: 0,
        dragging: false,
        sb_drag: 0,
        sb_grab: 0.0,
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
        search: String::new(),
        flags: Vec::new(),
        saved: Vec::new(),
        sel: None,
        scroll: 0,
        edit_dirty: false,
        cursor_png: Vec::new(),
        cursor_fit: None,
        c_size: payload::default_cursor_size(),
        c_dragging: false,
        c_scroll: 0,
        cells: Vec::new(),
        cell_fits: Vec::new(),
        fav_cursors: Vec::new(),
        fav_fonts: Vec::new(),
        saved_cursors: 0,
        saved_fonts: 0,
        saved_cursor_names: Vec::new(),
        saved_font_names: Vec::new(),
        c_src: CursorSource::Aura,
        c_default_px: payload::default_cursor_size(),
        cur_font: String::new(),
        saved_text_size: payload::TEXT_SIZE_MIN,
        can_remove_font: false,
        cloud_rx: Arc::new(Mutex::new(Vec::new())),
        cloud_cursors: Vec::new(),
        cloud_cursors_state: CloudState::Idle,
        cloud_cursors_shown: 0,
        cloud_previews: HashMap::new(),
        cursor_loading: false,
        cursor_failed: HashSet::new(),
        cursor_pending: None,
        cursor_fetch_query: String::new(),
        t_size: payload::TEXT_SIZE_MIN,
        t_dragging: false,
        previews: Vec::new(),
        font_rows: Vec::new(),
        f_scroll: 0,
        cloud_fonts: Vec::new(),
        cloud_fonts_state: CloudState::Idle,
        cloud_fonts_shown: 0,
        cloud_font_bytes: HashMap::new(),
        font_loading: false,
        font_failed: HashSet::new(),
        font_pending: None,
        font_fetch_query: String::new(),
        spin: 0,
        spinner_on: false,
        value: payload::FPS_DEFAULT,
        fps_pending: false,
        sum_flags: String::new(),
        sum_cursor: String::new(),
        sum_font: String::new(),
        sum_fps: String::new(),
        sum_text: String::new(),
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
    // flag marks the row instead of popping a big box. The FPS box stays 12.5 px;
    // the Cursors and Fonts search boxes use a small 10 px text.
    let edit_px = match kind {
        Kind::Settings => 10.5,
        Kind::Cursors | Kind::Fonts => 10.0,
        _ => 12.5,
    };
    let hfont = unsafe {
        CreateFontW(
            -(edit_px * scale).round().max(1.0) as i32,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1, /* DEFAULT_CHARSET */
            0,
            0,
            5, /* CLEARTYPE_QUALITY */
            0,
            face.as_ptr(),
        )
    };
    panel.hfont = hfont;
    panel.edit_bg = unsafe { CreateSolidBrush(EDIT_BG) };
    if matches!(kind, Kind::Cursors | Kind::Fonts) {
        let edit = make_edit(
            hwnd,
            hinstance,
            ES_AUTOHSCROLL,
            hfont,
            64,
            SEARCH_EDIT_X,
            SEARCH_EDIT_Y,
            SEARCH_EDIT_W,
            SEARCH_EDIT_H,
            scale,
            true,
        );
        let cue = wide(if kind == Kind::Cursors {
            "Search cursors"
        } else {
            "Search fonts"
        });
        unsafe {
            SendMessageW(
                edit,
                EM_SETMARGINS,
                3, /* EC_LEFTMARGIN|EC_RIGHTMARGIN */
                0,
            );
            SendMessageW(edit, EM_SETCUEBANNER, 0, cue.as_ptr() as isize);
        }
        round_edit(
            edit,
            (SEARCH_EDIT_W * scale).round() as i32,
            (SEARCH_EDIT_H * scale).round() as i32,
            (SEARCH_EDIT_H * scale / 2.0).round() as i32,
        );
        panel.edit_a = edit;
    }

    match kind {
        Kind::Settings => {
            panel.flags = payload::effective_flags();
            panel.saved = panel.flags.clone();
            panel.edit_a = make_edit(
                hwnd,
                hinstance,
                ES_AUTOHSCROLL | ES_NOHIDESEL,
                hfont,
                128,
                EDIT_KEY_X,
                0.0,
                EDIT_KEY_W,
                21.0,
                scale,
                false,
            );
            panel.edit_b = make_edit(
                hwnd,
                hinstance,
                ES_AUTOHSCROLL | ES_NOHIDESEL,
                hfont,
                4096,
                EDIT_VALUE_X,
                0.0,
                EDIT_VALUE_W,
                21.0,
                scale,
                false,
            );
            let r = (5.0 * scale).round() as i32;
            let h = (21.0 * scale).round() as i32;
            round_edit(panel.edit_a, (EDIT_KEY_W * scale).round() as i32, h, r);
            round_edit(panel.edit_b, (EDIT_VALUE_W * scale).round() as i32, h, r);
        }
        Kind::Fonts => {
            if let Ok(cache) = FONT_CLOUD_CACHE.lock() {
                if let Some(list) = cache.as_ref() {
                    panel.cloud_fonts = list.clone();
                    panel.cloud_fonts_state = CloudState::Ready;
                }
            }
            if let Ok(files) = FONT_FILE_CACHE.lock() {
                if let Some((shown, map)) = files.as_ref() {
                    panel.cloud_fonts_shown = (*shown).min(panel.cloud_fonts.len());
                    panel.cloud_font_bytes = map.clone();
                }
            }
            panel.t_size = text_size_effective();
            rebuild_font_rows(&mut panel);
            // The font list scrolls straight into the cloud library: connect
            // at once and show the first page.
            start_font_catalog(&mut panel);
            if panel.cloud_fonts_state == CloudState::Ready
                && !panel.cloud_fonts.is_empty()
                && panel.cloud_fonts_shown == 0
            {
                request_font_page(&mut panel);
            }
        }
        Kind::Fps => {
            panel.value = payload::app_fps();
            let edit = make_edit(
                hwnd,
                hinstance,
                ES_NUMBER | ES_CENTER | ES_AUTOHSCROLL,
                hfont,
                4,
                FPS_EDIT_X,
                FPS_EDIT_Y,
                FPS_EDIT_W,
                FPS_EDIT_H,
                scale,
                true,
            );
            if !edit.is_null() {
                unsafe {
                    SendMessageW(
                        edit,
                        EM_SETMARGINS,
                        3, /* EC_LEFTMARGIN|EC_RIGHTMARGIN */
                        0,
                    );
                }
            }
            round_edit(
                edit,
                (FPS_EDIT_W * scale).round() as i32,
                (FPS_EDIT_H * scale).round() as i32,
                (FPS_EDIT_H * scale / 2.0).round() as i32,
            );
            panel.edit_a = edit;
            panel.syncing = true;
            set_edit_text(edit, &panel.value.to_string());
            panel.syncing = false;
        }
        Kind::App => refresh_summary(&mut panel),
        Kind::Cursors => {
            start_cursor_catalog(&mut panel);
            if panel.cloud_cursors_state == CloudState::Ready {
                // Restore the pages already downloaded in this session.
                if let Ok(cache) = CURSOR_PREVIEW_CACHE.lock() {
                    if let Some((shown, map)) = cache.as_ref() {
                        panel.cloud_cursors_shown = (*shown).min(panel.cloud_cursors.len());
                        panel.cloud_previews = map.clone();
                    }
                }
            }
            refresh_cursor_view(&mut panel);
            if panel.cloud_cursors_state == CloudState::Ready && panel.cloud_cursors_shown == 0 {
                request_cursor_page(&mut panel);
            }
        }
    }

    sync_spinner(&mut panel);
    if let Ok(mut list) = OPEN_PANELS.lock() {
        list.push((kind, hwnd as isize));
    }
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetFocus(if kind == Kind::Fps && !panel.edit_a.is_null() {
            panel.edit_a
        } else {
            hwnd
        });
    }
    // Modeless: ownership of the panel box moves to its window; WM_DESTROY
    // frees it. The main UI loop routes Esc, Enter and wheel to open panels.
    let _ = Box::into_raw(panel);
    None
}

/// Find the open panel that owns `hwnd` (the panel itself or a child such as
/// an EDIT control).
fn registered_panel(hwnd: Hwnd) -> Option<Hwnd> {
    if hwnd.is_null() {
        return None;
    }
    let list = OPEN_PANELS.lock().ok()?;
    let mut cur = hwnd;
    for _ in 0..8 {
        if list.iter().any(|&(_, h)| h == cur as isize) {
            return Some(cur);
        }
        cur = unsafe { GetParent(cur) };
        if cur.is_null() {
            break;
        }
    }
    None
}

/// Route Esc, Enter in editors and the mouse wheel to the open panel that owns
/// the message. The main UI loop calls this before TranslateMessage; true
/// means the message was handled here.
pub fn dispatch_extra(msg: &Msg) -> bool {
    let hwnd = match registered_panel(msg.hwnd) {
        Some(h) => h,
        None => match registered_panel(unsafe { GetFocus() }) {
            Some(h) => h,
            None => return false,
        },
    };
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Panel;
    if ptr.is_null() {
        return false;
    }
    let panel = unsafe { &mut *ptr };
    match msg.message {
        WM_KEYDOWN if msg.w_param == 0x1B => {
            // Esc closes the panel from anywhere; WM_CLOSE saves pending edits.
            unsafe {
                PostMessageW(panel.hwnd, WM_CLOSE, 0, 0);
            }
            true
        }
        WM_KEYDOWN
            if msg.w_param == 0x0D && (msg.hwnd == panel.edit_a || msg.hwnd == panel.edit_b) =>
        {
            // Enter confirms the edited row (or the FPS value) at once.
            match panel.kind {
                Kind::Settings => {
                    let _ = settings_commit(panel);
                    sync_settings_edits(panel);
                    invalidate(panel.hwnd);
                }
                Kind::Fps => fps_from_text(panel),
                _ => {}
            }
            true
        }
        // The lists have no scrollbar strip: the wheel scrolls them by rows.
        WM_MOUSEWHEEL => {
            let delta = (msg.w_param >> 16) as i16;
            match panel.kind {
                Kind::Settings => {
                    if panel.flags.len() > VISIBLE_ROWS && apply_settings_edits(panel) != Err(()) {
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
                        sync_settings_edits(panel);
                        invalidate(panel.hwnd);
                    }
                }
                Kind::Cursors => {
                    let rows = cursor_rows(panel);
                    let max_scroll = rows.saturating_sub(GRID_ROWS);
                    if delta > 0 {
                        panel.c_scroll = panel.c_scroll.saturating_sub(1);
                    } else {
                        panel.c_scroll = (panel.c_scroll + 1).min(max_scroll);
                        // Endless scroll: the last row pulls the next cloud
                        // page; the grid keeps growing as the user scrolls.
                        if panel.c_scroll >= max_scroll {
                            cursor_auto_more(panel);
                        }
                    }
                    cursor_visible_more(panel);
                    invalidate(panel.hwnd);
                }
                Kind::Fonts => {
                    let rows = font_rows_count(panel);
                    let max_scroll = rows.saturating_sub(FONT_ROWS);
                    if delta > 0 {
                        panel.f_scroll = panel.f_scroll.saturating_sub(2);
                    } else {
                        panel.f_scroll = (panel.f_scroll + 2).min(max_scroll);
                        if panel.f_scroll >= max_scroll {
                            fonts_auto_more(panel);
                        }
                    }
                    fill_font_previews(panel);
                    fonts_visible_more(panel);
                    invalidate(panel.hwnd);
                }
                _ => return false,
            }
            true
        }
        _ => false,
    }
}

/// Close every open panel now (before a main-window action and on exit).
/// WM_CLOSE saves pending edits and destroys the window, which frees the box.
pub fn close_all() {
    let hwnds: Vec<isize> = match OPEN_PANELS.lock() {
        Ok(list) => list.iter().map(|&(_, h)| h).collect(),
        Err(_) => Vec::new(),
    };
    for h in hwnds {
        unsafe {
            if IsWindow(h as Hwnd) != 0 {
                SendMessageW(h as Hwnd, WM_CLOSE, 0, 0);
            }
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
        WM_APP_CLOUD => {
            // Collect everything the worker threads finished, then react.
            let events: Vec<CloudEvent> = match panel.cloud_rx.lock() {
                Ok(mut queue) => queue.drain(..).collect(),
                Err(_) => Vec::new(),
            };
            for event in events {
                handle_cloud_event(panel, event);
            }
            sync_spinner(panel);
            invalidate(hwnd);
            0
        }
        WM_COMMAND => {
            if (wparam >> 16) == EN_CHANGE
                && !panel.syncing
                && (lparam as Hwnd == panel.edit_a || lparam as Hwnd == panel.edit_b)
            {
                match panel.kind {
                    Kind::Settings => {
                        panel.edit_dirty = true;
                        panel.last_toast = None;
                        panel.status.clear();
                        arm_save(panel);
                        invalidate(hwnd);
                    }
                    Kind::Fps => {
                        let ok_value = edit_text(panel.edit_a)
                            .trim()
                            .parse::<u16>()
                            .ok()
                            .filter(|v| (payload::FPS_MIN..=payload::FPS_MAX).contains(v));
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
                    Kind::Cursors => {
                        panel.search = edit_text(panel.edit_a);
                        panel.last_toast = None;
                        panel.status.clear();
                        cursor_search_changed(panel);
                    }
                    Kind::Fonts => {
                        panel.search = edit_text(panel.edit_a);
                        panel.last_toast = None;
                        panel.status.clear();
                        fonts_search_changed(panel);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_TIMER => {
            if wparam == SPIN_TIMER {
                if cloud_busy(panel) {
                    panel.spin = panel.spin.wrapping_add(1) % 8;
                    invalidate(hwnd);
                } else {
                    KillTimer(hwnd, SPIN_TIMER);
                    panel.spinner_on = false;
                }
                return 0;
            }
            if wparam == REPEAT_TIMER {
                if panel.down && matches!(panel.repeat_hot, Hot::Minus | Hot::Plus) {
                    if step_local(panel, panel.repeat_hot) {
                        panel.repeat_count = panel.repeat_count.saturating_add(1);
                        let delay = repeat_delay(panel.repeat_count);
                        SetTimer(hwnd, REPEAT_TIMER, delay, ptr::null_mut());
                    } else {
                        KillTimer(hwnd, REPEAT_TIMER);
                    }
                } else {
                    KillTimer(hwnd, REPEAT_TIMER);
                }
                return 0;
            }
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
            if panel.sb_drag != 0 {
                scrollbar_to(panel, y);
                return 0;
            }
            if panel.dragging && panel.kind == Kind::Fps {
                fps_slider_to(panel, x);
                return 0;
            }
            if panel.c_dragging && panel.kind == Kind::Cursors {
                cursor_slider_to(panel, x);
                return 0;
            }
            if panel.t_dragging && panel.kind == Kind::Fonts {
                text_size_slider_to(panel, x);
                return 0;
            }
            let hot = hit(panel, x, y);
            if hot != panel.hot {
                panel.hot = hot;
                invalidate(hwnd);
            }
            if !panel.tracking {
                let mut track = TrackMouse {
                    cb_size: std::mem::size_of::<TrackMouse>() as u32,
                    flags: TME_LEAVE,
                    hwnd_track: hwnd,
                    hover_time: 0,
                };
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
            if hot == Hot::Scrollbar {
                scrollbar_grab(panel, y);
                return 0;
            }
            if panel.kind == Kind::Fps && hot == Hot::Slider {
                panel.dragging = true;
                panel.fps_pending = false;
                disarm_save(panel);
                panel.last_toast = None;
                SetCapture(hwnd);
                fps_slider_to(panel, x);
                return 0;
            }
            if panel.kind == Kind::Cursors && hot == Hot::Slider {
                panel.c_dragging = true;
                panel.last_toast = None;
                SetCapture(hwnd);
                cursor_slider_to(panel, x);
                return 0;
            }
            if panel.kind == Kind::Fonts && hot == Hot::Slider {
                panel.t_dragging = true;
                panel.last_toast = None;
                SetCapture(hwnd);
                text_size_slider_to(panel, x);
                return 0;
            }
            if matches!(hot, Hot::Minus | Hot::Plus) && step_enabled(panel, hot) {
                // Press steps once at once; holding repeats on REPEAT_TIMER and
                // speeds up until release. Nothing is saved until release.
                panel.pressed = hot;
                panel.down = true;
                panel.repeat_hot = hot;
                panel.repeat_count = 0;
                panel.last_toast = None;
                SetCapture(hwnd);
                step_local(panel, hot);
                SetTimer(hwnd, REPEAT_TIMER, REPEAT_FIRST_MS, ptr::null_mut());
                invalidate(hwnd);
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
            if panel.sb_drag != 0 {
                panel.sb_drag = 0;
                ReleaseCapture();
                invalidate(hwnd);
                return 0;
            }
            if panel.t_dragging {
                panel.t_dragging = false;
                ReleaseCapture();
                invalidate(hwnd);
                // Slider released: save and apply the new text size at once.
                if payload::app_text_size() != panel.t_size {
                    text_size_apply(panel, false);
                }
                return 0;
            }
            if panel.c_dragging {
                panel.c_dragging = false;
                ReleaseCapture();
                invalidate(hwnd);
                // Slider released: save and apply the new cursor size at once.
                cursor_try_size(panel, panel.c_size);
                return 0;
            }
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
            if panel.repeat_hot != Hot::None {
                let hot = panel.repeat_hot;
                panel.repeat_hot = Hot::None;
                KillTimer(hwnd, REPEAT_TIMER);
                panel.pressed = Hot::None;
                if panel.down {
                    panel.down = false;
                    ReleaseCapture();
                }
                commit_step(panel, hot);
                invalidate(hwnd);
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
        WM_CAPTURECHANGED => {
            // Capture lost mid-hold (Alt-Tab and the like): stop the repeat and
            // keep the value the user already reached.
            if panel.sb_drag != 0 {
                panel.sb_drag = 0;
                invalidate(hwnd);
            }
            if panel.repeat_hot != Hot::None {
                let hot = panel.repeat_hot;
                panel.repeat_hot = Hot::None;
                KillTimer(hwnd, REPEAT_TIMER);
                panel.pressed = Hot::None;
                panel.down = false;
                commit_step(panel, hot);
                invalidate(hwnd);
            }
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as usize == HTCLIENT {
                SetCursor(if panel.hot != Hot::None {
                    panel.hand
                } else {
                    panel.arrow
                });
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
            if (pt.y as f32) < HEADER_H_PANEL * panel.scale
                && pt.x < panel.pw - (38.0 * panel.scale) as i32
            {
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
            // Detach the box from the window first: WM_NCDESTROY arrives next
            // and must not see a freed Panel pointer.
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if let Ok(mut list) = OPEN_PANELS.lock() {
                list.retain(|&(_, h)| h != hwnd as isize);
            }
            // Free the panel box, its editor font and brush. Never quit the UI
            // loop here: the main window and other panels stay alive.
            let owner = panel.owner;
            unsafe {
                KillTimer(hwnd, REPEAT_TIMER);
                KillTimer(hwnd, SPIN_TIMER);
                let boxed = Box::from_raw(ptr);
                if !boxed.hfont.is_null() {
                    DeleteObject(boxed.hfont);
                }
                if !boxed.edit_bg.is_null() {
                    DeleteObject(boxed.edit_bg);
                }
                PostMessageW(owner, crate::WM_APP_PANELS_CHANGED, 0, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// ClientSettings table: edit, toggle, add, remove, import, export and reset.
/// Every change auto-saves.
pub fn open_settings(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::Settings)
}

/// Cursors: active preview, size slider, the scrollable bundled / saved /
/// cloud grid, import, export, Remove and Reset.
pub fn open_cursors(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::Cursors)
}

/// Fonts: scrollable previews of every Roblox, saved and cloud font, with
/// Add font, Remove and Reset.
pub fn open_fonts(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::Fonts)
}

/// FPS cap: slider with - / + steps, presets and typed value for Roblox's
/// frame limit.
pub fn open_fps(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::Fps)
}

/// Miden profile: summary plus Export (to Downloads), Import and Reset.
pub fn open_app(owner: Hwnd, scale: f32) -> Option<Toast> {
    open(owner, scale, Kind::App)
}

#[cfg(test)]
mod tests {
    use super::{pick_sort_key, search_rank};

    #[test]
    fn picks_sort_after_favorites_and_above_the_rest() {
        // Roblox Default pinned favorite, another favorite, the active pick,
        // then two ordinary items.
        let mut items = vec![
            ("Other A", pick_sort_key(i32::MAX, false, 0)),
            ("Picked", pick_sort_key(i32::MAX, true, 0)),
            ("Favorite 2", pick_sort_key(2, false, 0)),
            ("Roblox Default", pick_sort_key(0, false, 0)),
            ("Other B", pick_sort_key(i32::MAX, false, 1)),
        ];
        items.sort_by_key(|item| item.1);
        let order: Vec<&str> = items.iter().map(|item| item.0).collect();
        assert_eq!(
            order,
            vec![
                "Roblox Default",
                "Favorite 2",
                "Picked",
                "Other A",
                "Other B"
            ]
        );
        // A favorite stays in saved order even when it is also active.
        assert_eq!(pick_sort_key(1, true, 3), (0, 1, 3));
        // Search rank only orders items inside the same group.
        assert!(pick_sort_key(i32::MAX, true, 9) < pick_sort_key(i32::MAX, false, 0));
    }

    #[test]
    fn search_prefers_start_then_word_then_substring() {
        let mut names = vec![
            "Dominant",
            "Montserrat",
            "Minecraft",
            "Roboto Mono",
            "Minimal",
            "Miden Sans",
        ];
        names.sort_by_key(|name| search_rank("M", name).unwrap());
        let rank = |q: &str, n: &str| search_rank(q, n).unwrap();
        assert!(rank("Min", "Minimal") < rank("Min", "Dominant"));
        assert!(rank("Min", "Minecraft") < rank("Min", "Dominant"));
        assert!(
            rank("M", "Montserrat") < rank("M", "Roboto Mono"),
            "names that start with M rank first"
        );
        assert_eq!(
            rank("mono", "Roboto Mono"),
            2,
            "word-prefix matches rank above substrings"
        );
        assert!(
            rank("M", "Roboto Mono") < rank("M", "Dominant"),
            "word starts beat plain substrings"
        );
        assert_eq!(rank("minecraft", "Minecraft"), 0);
        assert_eq!(rank("min", "Minimal"), 1);
        assert_eq!(rank("M", "Miden Sans"), 1);
        assert!(search_rank("zzz", "Minecraft").is_none());
        assert_eq!(
            names.last().copied(),
            Some("Dominant"),
            "plain substrings sort last"
        );
        assert!(names[0].starts_with('M'), "first-letter matches come first");
    }

    #[test]
    fn search_matches_is_case_insensitive_and_needs_every_word() {
        let matched = |q: &str, n: &str| search_rank(q, n).is_some();
        assert!(matched("", "Miden Aura"));
        assert!(matched("   ", "Miden Aura"));
        assert!(matched("aura", "Miden Aura"));
        assert!(matched("MIDEN  aura", "Miden Aura"));
        assert!(matched("glow", "Coral Glow"));
        assert!(!matched("gold", "Coral Glow"));
        assert!(!matched("coral ruby", "Coral Glow"));
        assert!(matched("mono", "Roboto Mono"));
        assert!(matched("SANS", "Source Sans Pro"));
    }
}
