//! Performance stats overlay: one slim, flat, translucent horizontal strip
//! in the top-right corner of the Roblox window: eight label/value pairs in a
//! single row, Valorant style. It is click-through, never takes focus and is
//! visible only while Roblox is fullscreen in the foreground. A matching Miden
//! mark covers the Roblox top-left menu icon in fullscreen. Because Miden's
//! layer makes Roblox's fullscreen a borderless topmost window, the overlay
//! stays on top of the game too.
//!
//! Values (one straight, scan-friendly list):
//!   * FPS, FRM (frame time) and 1% LOW: ETW present events of the Roblox process
//!     (see `present.rs`), the same source Intel PresentMon uses.
//!   * CPU: Roblox's own CPU time over all cores.
//!   * GPU: Roblox's 3D engine utilization from the GPU Engine counter.
//!   * RAM: working set of the Roblox processes.
//!   * PING and LOSS: a worker thread sends ICMP echo probes (8-byte
//!     payload, 160 ms timeout, 250 ms cadence) to the public Roblox TCP peer
//!     the player is connected to, or to www.roblox.com when no peer is found.
//!     LOSS is the share of failed probes in the last 20 (packet loss). This is the latency and
//!     loss on the network path to Roblox's edge, not the game server's
//!     in-experience UDP ping. Both values show "—" when there is no target
//!     or when the network blocks echo requests (loss needs at least one
//!     answered probe in the window before it reports a number).
//!     The worker idles while the panel is hidden.
//!
//! Drawing is done straight into a premultiplied 32-bit surface and pushed
//! with UpdateLayeredWindow, so the background is truly translucent while the
//! text stays crisp. Nothing here runs while Roblox is not in the foreground:
//! the timer only samples and repaints while a Roblox window owns the screen.

#![cfg(windows)]

use crate::present::PresentWatch;
use crate::win;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

type Hwnd = *mut c_void;
type Hdc = *mut c_void;
type Handle = *mut c_void;
type Hinstance = *mut c_void;
type Hbitmap = *mut c_void;
type Hfont = *mut c_void;
type WndProc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_TIMER: u32 = 0x0113;
const GWLP_USERDATA: i32 = -21;
const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const SW_HIDE: i32 = 0;
const SW_SHOWNOACTIVATE: i32 = 4;
const DIB_RGB_COLORS: u32 = 0;
const BI_RGB: u32 = 0;
const BLACKNESS: u32 = 0x0000_0042;
const ULW_ALPHA: u32 = 2;
const DT_LEFT: u32 = 0x0000;
const DT_RIGHT: u32 = 0x0002;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_NOPREFIX: u32 = 0x0800;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const PDH_MORE_DATA: u32 = 0x8000_07D2;
const TIMER_ID: usize = 1;
/// 20 Hz: values react at once with no visible delay.
const TICK_MS: u32 = 50;
const ALL_PROCESSOR_GROUPS: u16 = 0xFFFF;

/// Logical overlay height (scaled by the Roblox window's DPI): one slim
/// horizontal strip that sits flush in the top-right corner, with no outer
/// margin. The width is measured from the text so no cell has spare room.
const OH: f32 = 18.0;
/// Roblox's in-game top-left menu button in fullscreen: a 44 px circle, 16 px
/// from the left edge and 12 px below the top edge (TopBar constants at
/// 96 DPI). The overlay draws the same 44 px circle at the same spot, with
/// the same opaque dark fill, so it hides the Roblox logo completely.
const ESC_SIZE: f32 = 44.0;
const ESC_INSET_X: f32 = 16.0;
const ESC_INSET_Y: f32 = 12.0;
/// Minimum share of the monitor the Roblox window must cover to count as
/// fullscreen. The stats and the Miden icon stay hidden in every windowed mode.
const FULLSCREEN_PERCENT: i64 = 98;
/// Window width when the window is created, before the text is measured.
const OW_GUESS: f32 = 520.0;
/// Translucent dark strip: flat, no rounded corners, see-through so the game
/// stays readable under it.
const BG_ALPHA: f32 = 92.0;
const BG_RGB: (u32, u32, u32) = (9, 11, 15);
/// Metric labels, left to right. Each cell holds a label on the left and its
/// value on the right, both in the same font and size, on one baseline.
const LABELS: [&str; 8] = ["FPS", "FRM", "1% LOW", "CPU", "GPU", "RAM", "PING", "LOSS"];
/// Longest text each value can show: every cell is measured against its
/// longest value, so a changing number never moves the row.
const MAX_VALUES: [&str; 8] = ["1004", "1000.0 ms", "1004", "100%", "100%", "63.9G", "9999 ms", "100.0%"];
/// One font for labels and values alike: Segoe UI Semilight, 10 px.
/// Weight 350 is a little less bold than regular (400) for a cleaner row.
const TEXT_PX: f32 = 9.5;
const TEXT_WEIGHT: i32 = 350;
const PAD_X: f32 = 6.0;
const COL_GAP: f32 = 6.0;
const CELL_GAP: f32 = 4.0;

type Rgb = (u32, u32, u32);
const C_TEXT: Rgb = (242, 244, 248);
const C_LABEL: Rgb = (172, 180, 192);
const C_DIM: Rgb = (100, 107, 118);
const C_GOOD: Rgb = (90, 217, 138);
const C_WARN: Rgb = (245, 196, 81);
const C_BAD: Rgb = (255, 107, 107);
const C_CPU: Rgb = (140, 200, 255);
const C_GPU: Rgb = (194, 166, 255);
const C_RAM: Rgb = (143, 227, 208);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Size {
    w: i32,
    h: i32,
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
struct MonitorInfo {
    cb_size: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
}

#[repr(C)]
struct BlendFunction {
    blend_op: u8,
    blend_flags: u8,
    source_constant_alpha: u8,
    alpha_format: u8,
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels: i32,
    y_pels: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: [i32; 2],
}

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    wnd_proc: Option<WndProc>,
    cls_extra: i32,
    wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: Handle,
    h_cursor: Handle,
    hbr_background: Handle,
    menu_name: *const u16,
    class_name: *const u16,
    h_icon_sm: Handle,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ProcessMemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PdhValue {
    status: u32,
    value: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PdhItem {
    name: *const u16,
    value: PdhValue,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(wc: *const WndClassExW) -> u16;
    fn CreateWindowExW(ex_style: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Hwnd, menu: *mut c_void, instance: Hinstance, param: *mut c_void) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn UpdateLayeredWindow(hwnd: Hwnd, dst_dc: Hdc, dst_pt: *mut Point, size: *mut Size, src_dc: Hdc, src_pt: *mut Point, key: u32, blend: *mut BlendFunction, flags: u32) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
    fn IsIconic(hwnd: Hwnd) -> i32;
    fn MonitorFromWindow(hwnd: Hwnd, flags: u32) -> Hwnd;
    fn GetMonitorInfoW(monitor: Hwnd, info: *mut MonitorInfo) -> i32;
    fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn SetTimer(hwnd: Hwnd, id: usize, ms: u32, proc: *const c_void) -> usize;
    fn KillTimer(hwnd: Hwnd, id: usize) -> i32;
    fn PostQuitMessage(code: i32);
    fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn DrawTextW(dc: Hdc, text: *const u16, len: i32, rect: *mut Rect, format: u32) -> i32;
    fn GetDpiForWindow(hwnd: Hwnd) -> u32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: Hdc) -> Hdc;
    fn DeleteDC(dc: Hdc) -> i32;
    fn CreateDIBSection(dc: Hdc, bmi: *const BitmapInfo, usage: u32, bits: *mut *mut c_void, section: Handle, offset: u32) -> Hbitmap;
    fn SelectObject(dc: Hdc, obj: Handle) -> Handle;
    fn DeleteObject(obj: Handle) -> i32;
    fn CreateFontW(height: i32, width: i32, escapement: i32, orientation: i32, weight: i32, italic: u32, underline: u32, strike_out: u32, char_set: u32, out_precision: u32, clip_precision: u32, quality: u32, pitch: u32, face: *const u16) -> Hfont;
    fn SetTextColor(dc: Hdc, color: u32) -> u32;
    fn SetBkMode(dc: Hdc, mode: i32) -> i32;
    fn PatBlt(dc: Hdc, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
    fn GetTextExtentPoint32W(dc: Hdc, text: *const u16, len: i32, size: *mut Size) -> i32;
    fn GdiFlush() -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetProcessTimes(handle: Handle, creation: *mut i64, exit: *mut i64, kernel: *mut i64, user: *mut i64) -> i32;
    fn K32GetProcessMemoryInfo(handle: Handle, counters: *mut ProcessMemoryCounters, cb: u32) -> i32;
    fn GetActiveProcessorCount(group: u16) -> u32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn CloseHandle(handle: Handle) -> i32;
}

// ---------- Metric helpers (pure, tested) ----------

/// FPS color: green when smooth, amber when playable, red when slow.
fn fps_color(v: f64) -> Rgb {
    if v >= 90.0 {
        C_GOOD
    } else if v >= 50.0 {
        C_WARN
    } else {
        C_BAD
    }
}

/// Ping color: green up to 60 ms, amber up to 120 ms, red above.
fn ping_color(v: f64) -> Rgb {
    if v <= 60.0 {
        C_GOOD
    } else if v <= 120.0 {
        C_WARN
    } else {
        C_BAD
    }
}

/// Packet loss color: green at 0%, amber up to 2%, red above.
fn loss_color(v: f64) -> Rgb {
    if v < 0.05 {
        C_GOOD
    } else if v <= 2.0 {
        C_WARN
    } else {
        C_BAD
    }
}

fn value_color(v: Option<f64>, f: impl Fn(f64) -> Rgb) -> Rgb {
    match v {
        Some(v) => f(v),
        None => C_DIM,
    }
}

fn format_fps(v: Option<f64>) -> String {
    match v {
        Some(v) => format!("{}", v.round() as i64),
        None => "—".to_string(),
    }
}

fn format_ms(fps: Option<f64>) -> String {
    match fps {
        Some(v) if v > 0.0 => format!("{:.1} ms", 1000.0 / v),
        _ => "—".to_string(),
    }
}

fn format_low(low: Option<f64>) -> String {
    match low {
        Some(v) => format!("{}", (v.round() as i64).max(0)),
        None => "—".to_string(),
    }
}

fn format_percent(v: Option<f64>) -> String {
    match v {
        Some(v) => format!("{}%", v.round().clamp(0.0, 100.0) as i64),
        None => "—".to_string(),
    }
}

fn format_ram(mb: Option<f64>) -> String {
    match mb {
        Some(v) if v >= 1024.0 => format!("{:.1}G", v / 1024.0),
        Some(v) => format!("{}M", v.round().max(0.0) as i64),
        None => "—".to_string(),
    }
}

fn format_ping(ms: Option<f64>) -> String {
    match ms {
        Some(v) if v.is_finite() && v >= 0.0 => format!("{} ms", v.round() as i64),
        _ => "—".to_string(),
    }
}

fn format_loss(pct: Option<f64>) -> String {
    match pct {
        Some(v) if v.is_finite() => format!("{:.1}%", v.clamp(0.0, 100.0)),
        _ => "—".to_string(),
    }
}

// ---------- GPU counter ----------

// pdh.dll is loaded at run time: the Rust GNU toolchain ships no import
// library for it, and the overlay must simply drop the GPU row when the
// counter is missing instead of failing to start.
type PdhOpenQueryWFn = unsafe extern "system" fn(*const u16, usize, *mut isize) -> u32;
type PdhAddCounterWFn = unsafe extern "system" fn(isize, *const u16, usize, *mut isize) -> u32;
type PdhCollectFn = unsafe extern "system" fn(isize) -> u32;
type PdhArrayFn = unsafe extern "system" fn(isize, u32, *mut u32, *mut u32, *mut c_void) -> u32;
type PdhCloseFn = unsafe extern "system" fn(isize) -> u32;

unsafe fn sym<T: Copy>(lib: *mut c_void, name: &[u8]) -> Option<T> {
    let p = win::GetProcAddress(lib, name.as_ptr());
    if p.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy::<*const c_void, T>(&p))
    }
}

struct GpuMeter {
    query: isize,
    counter: isize,
    enabled: bool,
    retry_after: Option<Instant>,
    buffer: Vec<u64>,
    open: Option<PdhOpenQueryWFn>,
    add: Option<PdhAddCounterWFn>,
    collect: Option<PdhCollectFn>,
    array: Option<PdhArrayFn>,
    close: Option<PdhCloseFn>,
}

impl GpuMeter {
    fn new() -> Self {
        let mut me = Self {
            query: 0,
            counter: 0,
            enabled: false,
            retry_after: None,
            buffer: Vec::new(),
            open: None,
            add: None,
            collect: None,
            array: None,
            close: None,
        };
        unsafe {
            let dll = win::wide("pdh.dll");
            let lib = win::LoadLibraryW(dll.as_ptr());
            if lib.is_null() {
                return me;
            }
            me.open = sym(lib, b"PdhOpenQueryW\0");
            me.add = sym(lib, b"PdhAddEnglishCounterW\0");
            me.collect = sym(lib, b"PdhCollectQueryData\0");
            me.array = sym(lib, b"PdhGetFormattedCounterArrayW\0");
            me.close = sym(lib, b"PdhCloseQuery\0");
        }
        if me.open.is_some() && me.add.is_some() && me.collect.is_some() {
            me.init_query();
        }
        me
    }

    /// Build the PDH query and counter with the symbols loaded in `new`.
    fn init_query(&mut self) {
        let (Some(open), Some(add)) = (self.open, self.add) else { return };
        self.query = 0;
        self.counter = 0;
        self.enabled = false;
        let path = win::wide("\\GPU Engine(*)\\Utilization Percentage");
        // SAFETY: open/add are live pdh.dll functions and the wide path is NUL-terminated.
        unsafe {
            if open(ptr::null(), 0, &mut self.query) == 0 {
                if add(self.query, path.as_ptr(), 0, &mut self.counter) == 0 {
                    if let Some(collect) = self.collect {
                        collect(self.query);
                    }
                    self.enabled = true;
                } else {
                    if let Some(close) = self.close {
                        close(self.query);
                    }
                    self.query = 0;
                }
            }
        }
    }

    /// GPU utilization of the given processes' 3D engines, in percent.
    fn sample(&mut self, pids: &[u32]) -> Option<f64> {
        if pids.is_empty() {
            return None;
        }
        if !self.enabled {
            // The GPU Engine counter can fail once while the driver starts.
            // Retry building the query every 5 s with the loaded PDH symbols
            // instead of dropping GPU for the rest of the session.
            let now = Instant::now();
            if self.retry_after.map_or(false, |at| now < at) {
                return None;
            }
            self.retry_after = Some(now + Duration::from_secs(5));
            self.init_query();
            if !self.enabled {
                return None;
            }
        }
        let (Some(collect), Some(array)) = (self.collect, self.array) else { return None };
        unsafe {
            if collect(self.query) != 0 {
                return None;
            }
            let mut bytes: u32 = 0;
            let mut count: u32 = 0;
            let mut status = array(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, ptr::null_mut());
            if status == PDH_MORE_DATA && bytes > 0 {
                self.buffer.clear();
                self.buffer.resize((bytes as usize).div_ceil(8) + 1, 0);
                let mut bytes2 = (self.buffer.len() * 8) as u32;
                status = array(self.counter, PDH_FMT_DOUBLE, &mut bytes2, &mut count, self.buffer.as_mut_ptr().cast());
            }
            if status != 0 {
                return None;
            }
            let mut sum = 0.0f64;
            let base = self.buffer.as_ptr() as *const u8;
            for i in 0..count as usize {
                // SAFETY: PDH wrote `count` PDH_FMT_COUNTERVALUE_ITEM_W entries.
                let item = &*(base.add(i * std::mem::size_of::<PdhItem>()) as *const PdhItem);
                // 0 = valid data, 1 = new data; anything else is a failed read.
                if item.name.is_null() || item.value.status > 1 {
                    continue;
                }
                let mut len = 0usize;
                while *item.name.add(len) != 0 {
                    len += 1;
                }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.name, len)).to_ascii_lowercase();
                let mine = pids.iter().any(|pid| name.starts_with(&format!("pid_{pid}_")));
                if mine && name.contains("engtype_3d") {
                    sum += item.value.value;
                }
            }
            Some(sum.clamp(0.0, 100.0))
        }
    }
}

impl Drop for GpuMeter {
    fn drop(&mut self) {
        if self.enabled {
            if let Some(close) = self.close {
                unsafe {
                    close(self.query);
                }
            }
        }
    }
}

// ---------- Network meter (ping + packet loss) ----------

const AF_INET: u32 = 2;
const SOCK_STREAM: i32 = 1;
const IPPROTO_TCP: i32 = 6;
const TCP_TABLE_OWNER_PID_CONNECTIONS: u32 = 4;
const MIB_TCP_STATE_ESTAB: u32 = 5;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const PROBE_PERIOD_MS: u64 = 250;
const PROBE_TIMEOUT_MS: u32 = 160;
const PROBE_WINDOW: usize = 20;

type GetExtendedTcpTableFn = unsafe extern "system" fn(*mut c_void, *mut u32, i32, u32, u32, u32) -> u32;
type IcmpCreateFileFn = unsafe extern "system" fn() -> Handle;
type IcmpSendEchoFn = unsafe extern "system" fn(Handle, u32, *const c_void, u16, *const c_void, *mut c_void, u32, u32) -> u32;
type IcmpCloseHandleFn = unsafe extern "system" fn(Handle) -> i32;
type WsaStartupFn = unsafe extern "system" fn(u16, *mut Wsadata) -> i32;
type GetAddrInfoFn = unsafe extern "system" fn(*const u8, *const u8, *const AddrInfo, *mut *mut AddrInfo) -> i32;
type FreeAddrInfoFn = unsafe extern "system" fn(*mut AddrInfo);

#[repr(C)]
struct Wsadata {
    version: u16,
    high_version: u16,
    max_sockets: u16,
    max_udp_dg: u16,
    vendor: *mut i8,
    desc: [i8; 257],
    status: [i8; 129],
}

#[repr(C)]
struct AddrInfo {
    flags: i32,
    family: i32,
    socktype: i32,
    protocol: i32,
    addrlen: usize,
    canonname: *mut i8,
    addr: *mut u8,
    next: *mut AddrInfo,
}

/// 128-byte reply buffer, 16-byte aligned (the API wants a 32-bit boundary and
/// enough room for the ICMP header plus the 8-byte payload).
#[repr(align(16))]
struct ReplyBuf([u8; 128]);

/// IPv4 address (network byte order) that is not private, loopback, link-local,
/// carrier-grade NAT, 0/8 or multicast.
fn is_public_v4(addr: u32) -> bool {
    let [a, b, _, _] = addr.to_ne_bytes();
    !(a == 0
        || a == 10
        || a == 127
        || a >= 224
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 169 && b == 254)
        || (a == 100 && (64..=127).contains(&b)))
}

/// Pick the public remote IPv4 peers Roblox's processes are connected to,
/// most-connected first. `table` is a MIB_TCPTABLE_OWNER_PID byte image.
fn roblox_peers(table: &[u8], pids: &[u32]) -> Vec<u32> {
    if table.len() < 4 {
        return Vec::new();
    }
    let count = u32::from_ne_bytes([table[0], table[1], table[2], table[3]]) as usize;
    let mut hits: Vec<(u32, usize)> = Vec::new();
    for i in 0..count {
        let off = 4 + i * 24;
        if off + 24 > table.len() {
            break;
        }
        let state = u32::from_ne_bytes([table[off], table[off + 1], table[off + 2], table[off + 3]]);
        let remote = u32::from_ne_bytes([table[off + 12], table[off + 13], table[off + 14], table[off + 15]]);
        let pid = u32::from_ne_bytes([table[off + 20], table[off + 21], table[off + 22], table[off + 23]]);
        if state != MIB_TCP_STATE_ESTAB || !pids.contains(&pid) || !is_public_v4(remote) {
            continue;
        }
        if let Some(entry) = hits.iter_mut().find(|(addr, _)| *addr == remote) {
            entry.1 += 1;
        } else {
            hits.push((remote, 1));
        }
    }
    hits.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    hits.into_iter().map(|(addr, _)| addr).collect()
}

struct Resolver {
    get: GetAddrInfoFn,
    free: FreeAddrInfoFn,
}

impl Resolver {
    fn load() -> Option<Self> {
        unsafe {
            let lib = win::LoadLibraryW(win::wide("ws2_32.dll").as_ptr());
            if lib.is_null() {
                return None;
            }
            let startup: Option<WsaStartupFn> = sym(lib, b"WSAStartup\0");
            let get: Option<GetAddrInfoFn> = sym(lib, b"getaddrinfo\0");
            let free: Option<FreeAddrInfoFn> = sym(lib, b"freeaddrinfo\0");
            let (Some(startup), Some(get), Some(free)) = (startup, get, free) else { return None };
            let mut data: Wsadata = std::mem::zeroed();
            if startup(0x0202, &mut data) != 0 {
                return None;
            }
            Some(Self { get, free })
        }
    }

    /// First IPv4 address of `host` in network byte order.
    fn resolve(&self, host: &str) -> Option<u32> {
        let name = format!("{host}\0");
        let hints = AddrInfo { flags: 0, family: AF_INET as i32, socktype: SOCK_STREAM, protocol: IPPROTO_TCP, addrlen: 0, canonname: ptr::null_mut(), addr: ptr::null_mut(), next: ptr::null_mut() };
        let mut res: *mut AddrInfo = ptr::null_mut();
        unsafe {
            if (self.get)(name.as_ptr(), ptr::null(), &hints, &mut res) != 0 || res.is_null() {
                return None;
            }
            let mut cur = res;
            let mut found = None;
            while !cur.is_null() {
                let info = &*cur;
                if info.family == AF_INET as i32 && !info.addr.is_null() && info.addrlen >= 8 {
                    // sockaddr_in: sin_family (2), sin_port (2), sin_addr (4, network order).
                    found = Some(ptr::read_unaligned(info.addr.add(4) as *const u32));
                    break;
                }
                cur = info.next;
            }
            (self.free)(res);
            found.filter(|a| *a != 0 && is_public_v4(*a))
        }
    }
}

/// Worker that measures latency and packet loss to Roblox's edge. Runs on its
/// own thread, every 250 ms, and publishes the last RTT (ms, `u32::MAX` =
/// none) and the failed share of the last 20 probes (percent * 100, `u32::MAX`
/// = none).
struct NetMeter {
    ping: Arc<AtomicU32>,
    loss: Arc<AtomicU32>,
    /// True only while the panel is on screen over fullscreen Roblox; the worker sleeps
    /// without probing while it is false.
    active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl NetMeter {
    fn spawn(pids: Arc<Mutex<Vec<u32>>>) -> Self {
        let ping = Arc::new(AtomicU32::new(u32::MAX));
        let loss = Arc::new(AtomicU32::new(u32::MAX));
        let active = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let (p, l, a, s) = (Arc::clone(&ping), Arc::clone(&loss), Arc::clone(&active), Arc::clone(&stop));
        let thread = std::thread::Builder::new().name("miden-netmeter".to_string()).spawn(move || net_worker(pids, p, l, a, s)).ok();
        Self { ping, loss, active, stop, thread }
    }
}

impl NetMeter {
    /// Turn probing on or off. Turning it on wakes the worker from its idle
    /// park; it parks again with zero wakeups while the overlay is hidden.
    fn set_active(&self, on: bool) {
        if self.active.swap(on, Ordering::Relaxed) != on && on {
            self.wake();
        }
    }

    fn wake(&self) {
        if let Some(t) = &self.thread {
            t.thread().unpark();
        }
    }
}

impl Drop for NetMeter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.wake();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn net_worker(pids: Arc<Mutex<Vec<u32>>>, ping: Arc<AtomicU32>, loss: Arc<AtomicU32>, active: Arc<AtomicBool>, stop: Arc<AtomicBool>) {
    unsafe {
        let lib = win::LoadLibraryW(win::wide("iphlpapi.dll").as_ptr());
        if lib.is_null() {
            return;
        }
        let tcp: Option<GetExtendedTcpTableFn> = sym(lib, b"GetExtendedTcpTable\0");
        let icmp_open: Option<IcmpCreateFileFn> = sym(lib, b"IcmpCreateFile\0");
        let send: Option<IcmpSendEchoFn> = sym(lib, b"IcmpSendEcho\0");
        let icmp_close: Option<IcmpCloseHandleFn> = sym(lib, b"IcmpCloseHandle\0");
        let (Some(tcp), Some(icmp_open), Some(send), Some(icmp_close)) = (tcp, icmp_open, send, icmp_close) else { return };
        let handle = icmp_open();
        if handle.is_null() || handle == usize::MAX as Handle {
            return;
        }
        let resolver = Resolver::load();
        let mut table: Vec<u32> = Vec::new();
        let mut target: Option<u32> = None;
        let mut resolved: Option<u32> = None;
        let mut last_resolve: Option<Instant> = None;
        let mut window: VecDeque<bool> = VecDeque::with_capacity(PROBE_WINDOW);
        let payload = [0x4du8; 8];
        let mut reply = ReplyBuf([0u8; 128]);

        while !stop.load(Ordering::Relaxed) {
            // Idle while the panel is hidden: no probes, no TCP table scans
            // and no wakeups. `set_active(true)` or Drop unparks the thread.
            if !active.load(Ordering::Relaxed) {
                if !window.is_empty() {
                    window.clear();
                    ping.store(u32::MAX, Ordering::Relaxed);
                    loss.store(u32::MAX, Ordering::Relaxed);
                }
                while !active.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
                    std::thread::park();
                }
                continue;
            }
            let started = Instant::now();
            let current_pids = pids.lock().map(|p| p.clone()).unwrap_or_default();

            // Roblox's public TCP peers, if it has any.
            let mut peers: Vec<u32> = Vec::new();
            let mut size = 0u32;
            if tcp(ptr::null_mut(), &mut size, 0, AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) == ERROR_INSUFFICIENT_BUFFER && size > 0 {
                table.clear();
                table.resize((size as usize).div_ceil(4) + 1, 0);
                let mut size2 = (table.len() * 4) as u32;
                if tcp(table.as_mut_ptr().cast(), &mut size2, 0, AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) == 0 {
                    let bytes = std::slice::from_raw_parts(table.as_ptr() as *const u8, (size2 as usize).min(table.len() * 4));
                    peers = roblox_peers(bytes, &current_pids);
                }
            }

            let mut next_target: Option<u32> = None;
            if let Some(cur) = target {
                if peers.contains(&cur) {
                    next_target = Some(cur);
                }
            }
            if next_target.is_none() {
                next_target = peers.first().copied();
            }
            if next_target.is_none() && peers.is_empty() {
                // No peer: fall back to Roblox's website. Resolve once a minute,
                // including after a failed lookup, so a DNS outage is not
                // hammered four times a second.
                let need = last_resolve.map_or(true, |t| t.elapsed().as_secs() >= 60);
                if need {
                    last_resolve = Some(Instant::now());
                    if let Some(r) = &resolver {
                        if let Some(ip) = r.resolve("www.roblox.com") {
                            resolved = Some(ip);
                        }
                    }
                }
                next_target = resolved;
            }
            if next_target != target {
                target = next_target;
                window.clear();
                ping.store(u32::MAX, Ordering::Relaxed);
                loss.store(u32::MAX, Ordering::Relaxed);
            }

            if let Some(dest) = target {
                let ret = send(handle, dest, payload.as_ptr().cast(), payload.len() as u16, ptr::null(), reply.0.as_mut_ptr().cast(), reply.0.len() as u32, PROBE_TIMEOUT_MS);
                let ok = if ret != 0 {
                    let status = u32::from_ne_bytes([reply.0[4], reply.0[5], reply.0[6], reply.0[7]]);
                    let rtt = u32::from_ne_bytes([reply.0[8], reply.0[9], reply.0[10], reply.0[11]]);
                    if status == 0 {
                        ping.store(rtt.min(9999), Ordering::Relaxed);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                window.push_back(ok);
                while window.len() > PROBE_WINDOW {
                    window.pop_front();
                }
                // Loss needs at least one answered probe in the window: a
                // network that blocks echo requests shows "—", not 100%.
                if window.iter().any(|ok| *ok) {
                    let failed = window.iter().filter(|ok| !**ok).count() as f64;
                    let pct = (failed / window.len() as f64 * 100.0 * 100.0).round() as u32;
                    loss.store(pct.min(10_000), Ordering::Relaxed);
                } else {
                    loss.store(u32::MAX, Ordering::Relaxed);
                }
                // Three missed probes in a row: no current latency to show.
                if window.len() >= 3 && window.iter().rev().take(3).all(|ok| !*ok) {
                    ping.store(u32::MAX, Ordering::Relaxed);
                }
            }

            // Sleep out the rest of the 250 ms period; Drop wakes us early.
            let period = std::time::Duration::from_millis(PROBE_PERIOD_MS);
            while let Some(left) = period.checked_sub(started.elapsed()) {
                if stop.load(Ordering::Relaxed) || left.is_zero() {
                    break;
                }
                std::thread::park_timeout(left);
            }
        }
        icmp_close(handle);
    }
}

// ---------- Process samples ----------

struct ProcSample {
    pid: u32,
    handle: Handle,
    last_cpu: Option<u64>,
}

impl Drop for ProcSample {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

fn cpu_time(handle: Handle) -> Option<u64> {
    let mut creation = 0i64;
    let mut exit = 0i64;
    let mut kernel = 0i64;
    let mut user = 0i64;
    let ok = unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    Some((kernel + user) as u64)
}

// ---------- Rendering ----------

fn premul_bgra(rgb: Rgb, alpha: f32) -> u32 {
    let a = alpha.clamp(0.0, 1.0);
    let r = (rgb.0 as f32 * a).round() as u32;
    let g = (rgb.1 as f32 * a).round() as u32;
    let b = (rgb.2 as f32 * a).round() as u32;
    let al = (255.0 * a).round() as u32;
    (al << 24) | (r << 16) | (g << 8) | b
}

/// True when a window of `win_w` x `win_h` covers at least 98% of its monitor
/// width and height. Borderless F11 fullscreen covers 100%; a normal window
/// (maximized or not) leaves the taskbar and borders visible and is hidden.
fn covers_fullscreen(win_w: i64, win_h: i64, mon_w: i64, mon_h: i64) -> bool {
    win_w > 0 && win_h > 0 && mon_w > 0 && mon_h > 0 && win_w * 100 >= mon_w * FULLSCREEN_PERCENT && win_h * 100 >= mon_h * FULLSCREEN_PERCENT
}

/// True only for a borderless window that covers the whole monitor. Leaving
/// F11 gives Roblox its caption and thick frame back (or can leave it sized
/// like the monitor for a frame), so the style check hides the overlay at
/// once instead of waiting for the bounds to shrink.
fn is_borderless_fullscreen(style: u32, win_w: i64, win_h: i64, mon_w: i64, mon_h: i64) -> bool {
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_THICKFRAME: u32 = 0x0004_0000;
    style & (WS_CAPTION | WS_THICKFRAME) == 0 && covers_fullscreen(win_w, win_h, mon_w, mon_h)
}

/// Bilinear alpha sample from a straight RGBA logo at normalized (u, v).
fn logo_alpha(img: &crate::png::Image, u: f32, v: f32) -> f32 {
    if img.w == 0 || img.h == 0 {
        return 0.0;
    }
    let fx = (u.clamp(0.0, 1.0) * (img.w - 1) as f32).min((img.w - 1) as f32);
    let fy = (v.clamp(0.0, 1.0) * (img.h - 1) as f32).min((img.h - 1) as f32);
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(img.w - 1);
    let y1 = (y0 + 1).min(img.h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let at = |x: u32, y: u32| img.rgba[((y * img.w + x) * 4 + 3) as usize] as f32 / 255.0;
    let top = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
    let bot = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
    (top * (1.0 - ty) + bot * ty).clamp(0.0, 1.0)
}

/// Draw the Miden mark on the same round button as Roblox's in-game top-left
/// Esc button: a 44 px circle filled with RGB(18, 18, 21) (Roblox's
/// OverMedia_0 colour), fully opaque so the Roblox logo underneath cannot
/// show through. The circle edge, the background and the mark are rendered
/// 8x supersampled and box-filtered down, so the outline is a smooth circle
/// and the mark stays sharp at every DPI. Returns premultiplied BGRA pixels.
fn render_esc_icon(size: i32, logo: Option<&crate::png::Image>) -> Vec<u32> {
    const SS: i32 = 8;
    const BG: (f32, f32, f32) = (18.0, 18.0, 21.0);
    const FG: (f32, f32, f32) = (245.0, 245.0, 245.0);
    let n = size.max(1);
    let hi = n * SS;
    let hf = hi as f32;
    let center = hf / 2.0;
    let radius = hf / 2.0;
    // The mark takes 26 of the 44 logical pixels, centered in the circle.
    let mark_side = hf * (26.0 / ESC_SIZE);
    let mark_origin = (hf - mark_side) / 2.0;
    let inv = 1.0 / (SS * SS) as f32;
    let mut out = vec![0u32; (n * n) as usize];
    for y in 0..n {
        for x in 0..n {
            let (mut sr, mut sg, mut sb, mut sa) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (x * SS + sx) as f32 + 0.5;
                    let py = (y * SS + sy) as f32 + 0.5;
                    let dx = px - center;
                    let dy = py - center;
                    // Analytic pixel coverage of the circle edge.
                    let cov = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                    if cov <= 0.0 {
                        continue;
                    }
                    let mut la = 0.0f32;
                    if let Some(img) = logo {
                        let u = (px - mark_origin) / mark_side;
                        let v = (py - mark_origin) / mark_side;
                        if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                            la = logo_alpha(img, u, v);
                        }
                    }
                    sr += (BG.0 * (1.0 - la) + FG.0 * la) * cov;
                    sg += (BG.1 * (1.0 - la) + FG.1 * la) * cov;
                    sb += (BG.2 * (1.0 - la) + FG.2 * la) * cov;
                    sa += cov;
                }
            }
            let r = sr * inv;
            let g = sg * inv;
            let b = sb * inv;
            let a = sa * inv;
            out[(y * n + x) as usize] = ((a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24
                | ((r.clamp(0.0, 255.0)).round() as u32) << 16
                | ((g.clamp(0.0, 255.0)).round() as u32) << 8
                | (b.clamp(0.0, 255.0)).round() as u32;
        }
    }
    out
}

#[derive(Default, Clone, Copy)]
struct Metrics {
    fps: Option<f64>,
    low: Option<f64>,
    cpu: Option<f64>,
    gpu: Option<f64>,
    ram_mb: Option<f64>,
    ping_ms: Option<f64>,
    loss_pct: Option<f64>,
}

struct Overlay {
    hwnd: Hwnd,
    esc_hwnd: Hwnd,
    esc_dc: Hdc,
    esc_dib: Hbitmap,
    esc_bits: *mut u32,
    esc_pixels: Vec<u32>,
    esc_size: i32,
    esc_shown: bool,
    logo: Option<crate::png::Image>,
    pids: Arc<Mutex<Vec<u32>>>,
    watch: Option<PresentWatch>,
    /// When the current frame trace started, when frames last arrived, when
    /// a missing trace may be retried and which ETW provider to try first.
    watch_started: Instant,
    last_frame_at: Option<Instant>,
    watch_retry_after: Instant,
    prefer_dxgkrnl: bool,
    net: NetMeter,
    mem_dc: Hdc,
    dib: Hbitmap,
    dib_bits: *mut u32,
    mask_dc: Hdc,
    mask_dib: Hbitmap,
    mask_bits: *mut u32,
    font: Hfont,
    col_w: [f32; 8],
    desired_w: f32,
    scale: f32,
    w: i32,
    h: i32,
    pixels: Vec<u32>,
    shown: bool,
    /// True while the overlay is visible and its metrics are live.
    stats_live: bool,
    procs: Vec<ProcSample>,
    ncpu: f64,
    gpu: GpuMeter,
    last_tick: Instant,
    cpu_smooth: Option<f64>,
    gpu_smooth: Option<f64>,
    ram_smooth: Option<f64>,
}

fn make_dib(_dc: Hdc, w: i32, h: i32, bits: &mut *mut u32) -> (Hbitmap, Hdc) {
    let bmi = BitmapInfo {
        header: BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            width: w,
            height: -h,
            planes: 1,
            bit_count: 32,
            compression: BI_RGB,
            size_image: 0,
            x_pels: 0,
            y_pels: 0,
            clr_used: 0,
            clr_important: 0,
        },
        colors: [0],
    };
    let mut raw: *mut c_void = ptr::null_mut();
    let dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
    let dib = unsafe { CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut raw, ptr::null_mut(), 0) };
    unsafe {
        SelectObject(dc, dib);
    }
    *bits = raw as *mut u32;
    (dib, dc)
}

/// Pixel width of `text` in the font selected into `dc`.
fn text_px(dc: Hdc, text: &str) -> f32 {
    let wide = win::wide(text);
    let mut size = Size::default();
    unsafe {
        GetTextExtentPoint32W(dc, wide.as_ptr(), (wide.len() - 1) as i32, &mut size);
    }
    size.w as f32
}

impl Overlay {
    /// Create the single label/value font and measure every cell against it.
    fn make_fonts(&mut self) {
        let s = self.scale;
        unsafe {
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
            // quality 4 = ANTIALIASED (grayscale, composites cleanly on alpha).
            let face = win::wide("Segoe UI");
            self.font = CreateFontW(-(TEXT_PX * s).round().max(1.0) as i32, 0, 0, 0, TEXT_WEIGHT, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());
            let old = SelectObject(self.mask_dc, self.font);
            let mut total = PAD_X * 2.0 + COL_GAP * (LABELS.len() - 1) as f32;
            for i in 0..LABELS.len() {
                // Measured in physical pixels for this DPI, kept in logical px.
                let lw = text_px(self.mask_dc, LABELS[i]) / s;
                let vw = text_px(self.mask_dc, MAX_VALUES[i]) / s;
                let cw = (lw + CELL_GAP + vw).ceil() + 1.0;
                self.col_w[i] = cw;
                total += cw;
            }
            SelectObject(self.mask_dc, old);
            self.desired_w = total.ceil();
        }
        self.resize(s);
    }

    fn resize(&mut self, s: f32) {
        let w = (self.desired_w * s).round().max(1.0) as i32;
        let h = (OH * s).round().max(1.0) as i32;
        if w == self.w && h == self.h {
            return;
        }
        unsafe {
            if !self.dib.is_null() {
                DeleteObject(self.dib);
                DeleteDC(self.mem_dc);
                DeleteObject(self.mask_dib);
                DeleteDC(self.mask_dc);
            }
        }
        let mut bits: *mut u32 = ptr::null_mut();
        let (dib, mem_dc) = make_dib(ptr::null_mut(), w, h, &mut bits);
        let mut mbits: *mut u32 = ptr::null_mut();
        let (mask_dib, mask_dc) = make_dib(ptr::null_mut(), w, h, &mut mbits);
        self.dib = dib;
        self.dib_bits = bits;
        self.mem_dc = mem_dc;
        self.mask_dib = mask_dib;
        self.mask_dc = mask_dc;
        self.mask_bits = mbits;
        self.w = w;
        self.h = h;
        self.pixels = vec![0u32; (w * h) as usize];
    }

    /// Draw one run of text: render it into the mask surface, then blend it
    /// into the premultiplied background in the run's colour.
    fn run(&mut self, text: &str, font: Hfont, x: f32, y: f32, w: f32, h: f32, align: u32, color: Rgb) {
        let x0 = x.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = (x + w).ceil().min(self.w as f32) as i32;
        let y1 = (y + h).ceil().min(self.h as f32) as i32;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let wide = win::wide(text);
        let mut rect = Rect { left: x0, top: y0, right: x1, bottom: y1 };
        let format = align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        unsafe {
            let old = SelectObject(self.mask_dc, font);
            PatBlt(self.mask_dc, x0, y0, x1 - x0, y1 - y0, BLACKNESS);
            SetTextColor(self.mask_dc, 0x00FF_FFFF);
            SetBkMode(self.mask_dc, 1 /* TRANSPARENT */);
            DrawTextW(self.mask_dc, wide.as_ptr(), (wide.len() - 1) as i32, &mut rect, format);
            GdiFlush();
            SelectObject(self.mask_dc, old);
        }
        let (fr, fg, fb) = color;
        for py in y0..y1 {
            for px in x0..x1 {
                let idx = (py * self.w + px) as usize;
                let m = unsafe { *self.mask_bits.add(idx) };
                let cov = m & 0xFF;
                if cov == 0 {
                    continue;
                }
                let c = cov as u32;
                let inv = 255 - c;
                let dst = self.pixels[idx];
                let da = (dst >> 24) & 0xFF;
                let db = dst & 0xFF;
                let dg = (dst >> 8) & 0xFF;
                let dr = (dst >> 16) & 0xFF;
                // Premultiplied source-over: text coverage over the existing pixel.
                let nb = (fb * c) / 255 + (db * inv) / 255;
                let ng = (fg * c) / 255 + (dg * inv) / 255;
                let nr = (fr * c) / 255 + (dr * inv) / 255;
                let na = da + ((255 - da) * c) / 255;
                self.pixels[idx] = (na.min(255) << 24) | (nr.min(255) << 16) | (ng.min(255) << 8) | nb.min(255);
            }
        }
    }

    fn paint(&mut self, m: &Metrics) {
        let s = self.scale;
        let h = self.h as f32;
        // Flat square translucent background: every pixel the same.
        let bg = premul_bgra(BG_RGB, BG_ALPHA / 255.0);
        for p in self.pixels.iter_mut() {
            *p = bg;
        }

        // One horizontal row: label left, value right in each metric cell,
        // every name and value in the same font, size and baseline.
        let values: [String; 8] = [
            format_fps(m.fps),
            format_ms(m.fps),
            format_low(m.low),
            format_percent(m.cpu),
            format_percent(m.gpu),
            format_ram(m.ram_mb),
            format_ping(m.ping_ms),
            format_loss(m.loss_pct),
        ];
        let colors: [Rgb; 8] = [
            value_color(m.fps, fps_color),
            if m.fps.is_some() { C_TEXT } else { C_DIM },
            value_color(m.low, fps_color),
            value_color(m.cpu, |_| C_CPU),
            value_color(m.gpu, |_| C_GPU),
            value_color(m.ram_mb, |_| C_RAM),
            value_color(m.ping_ms, ping_color),
            value_color(m.loss_pct, loss_color),
        ];
        let font = self.font;
        let mut x = PAD_X * s;
        for i in 0..LABELS.len() {
            let cw = self.col_w[i] * s;
            self.run(LABELS[i], font, x, 0.0, cw, h, DT_LEFT, C_LABEL);
            self.run(&values[i], font, x, 0.0, cw, h, DT_RIGHT, colors[i]);
            x += cw + COL_GAP * s;
        }
    }

    fn present(&self, x: i32, y: i32) {
        unsafe {
            ptr::copy_nonoverlapping(self.pixels.as_ptr(), self.dib_bits, self.pixels.len());
            GdiFlush();
            let mut dst = Point { x, y };
            let mut size = Size { w: self.w, h: self.h };
            let mut blend = BlendFunction { blend_op: 0, blend_flags: 0, source_constant_alpha: 255, alpha_format: 1 };
            let mut src = Point { x: 0, y: 0 };
            UpdateLayeredWindow(self.hwnd, ptr::null_mut(), &mut dst, &mut size, self.mem_dc, &mut src, 0, &mut blend, ULW_ALPHA);
        }
    }

    fn hide(&mut self) {
        if self.shown {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            self.shown = false;
        }
        if self.esc_shown && !self.esc_hwnd.is_null() {
            unsafe {
                ShowWindow(self.esc_hwnd, SW_HIDE);
            }
            self.esc_shown = false;
        }
    }

    /// Hide everything and reset once on the transition; later hidden ticks do
    /// no ETW, ping or process work at all.
    fn hide_stats(&mut self, pids: &[u32]) {
        if self.stats_live || self.shown || self.esc_shown {
            self.hide();
            self.reset_metrics();
            self.stats_live = false;
            self.net.set_active(false);
            self.sync_procs(pids);
        }
    }

    /// Build the Miden mark surface at the current DPI so it stays sharp.
    fn ensure_esc(&mut self) {
        let size = (ESC_SIZE * self.scale).round().max(1.0) as i32;
        if size == self.esc_size && !self.esc_pixels.is_empty() {
            return;
        }
        unsafe {
            if !self.esc_dib.is_null() {
                DeleteObject(self.esc_dib);
                DeleteDC(self.esc_dc);
            }
        }
        let mut bits: *mut u32 = ptr::null_mut();
        let (dib, dc) = make_dib(ptr::null_mut(), size, size, &mut bits);
        self.esc_dib = dib;
        self.esc_dc = dc;
        self.esc_bits = bits;
        self.esc_size = size;
        self.esc_pixels = render_esc_icon(size, self.logo.as_ref());
    }

    fn show_esc(&mut self, x: i32, y: i32) {
        if self.esc_hwnd.is_null() {
            return;
        }
        self.ensure_esc();
        unsafe {
            ptr::copy_nonoverlapping(self.esc_pixels.as_ptr(), self.esc_bits, self.esc_pixels.len());
            GdiFlush();
            let mut dst = Point { x, y };
            let mut size = Size { w: self.esc_size, h: self.esc_size };
            let mut blend = BlendFunction { blend_op: 0, blend_flags: 0, source_constant_alpha: 255, alpha_format: 1 };
            let mut src = Point { x: 0, y: 0 };
            UpdateLayeredWindow(self.esc_hwnd, ptr::null_mut(), &mut dst, &mut size, self.esc_dc, &mut src, 0, &mut blend, ULW_ALPHA);
            if !self.esc_shown {
                ShowWindow(self.esc_hwnd, SW_SHOWNOACTIVATE);
                self.esc_shown = true;
            }
        }
    }

    fn current_pids(&self) -> Vec<u32> {
        self.pids.lock().map(|p| p.clone()).unwrap_or_default()
    }

    fn sync_procs(&mut self, pids: &[u32]) {
        self.procs.retain(|p| pids.contains(&p.pid));
        for &pid in pids {
            if self.procs.iter().any(|p| p.pid == pid) {
                continue;
            }
            let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if !handle.is_null() {
                self.procs.push(ProcSample { pid, handle, last_cpu: None });
            }
        }
    }

    fn reset_metrics(&mut self) {
        self.cpu_smooth = None;
        self.gpu_smooth = None;
        self.ram_smooth = None;
        for p in &mut self.procs {
            p.last_cpu = None;
        }
        // Drop presents that arrived while the overlay was hidden. A trace
        // that was never silent gets a fresh grace period, so it is not
        // restarted on show.
        if let Some(watch) = &self.watch {
            watch.set_pids(&[]);
            watch.clear();
        }
        self.watch_started = Instant::now();
        self.last_frame_at = None;
        self.watch_retry_after = Instant::now();
        self.last_tick = Instant::now();
    }

    fn sample(&mut self, pids: &[u32]) -> Metrics {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f64();
        self.last_tick = now;
        let mut out = Metrics::default();

        // FPS, FRM and 1% LOW come from ETW present events with kernel frame
        // timestamps. The trace is created only while the stats are on screen
        // and starts again when Windows refused it, its reader stopped, or it
        // went silent for this game. A silent trace that never produced a
        // frame switches provider on the next try (DXGI <-> DxgKrnl), so a
        // game that omits DXGI Present_Start events still shows frames.
        const WATCH_RETRY: Duration = Duration::from_secs(2);
        const WATCH_SILENT: Duration = Duration::from_secs(3);
        if self.watch.is_none() && now >= self.watch_retry_after {
            self.watch_retry_after = now + WATCH_RETRY;
            let started = if self.prefer_dxgkrnl { PresentWatch::start_fallback() } else { PresentWatch::start() };
            if let Ok(watch) = started {
                self.prefer_dxgkrnl = watch.uses_fallback();
                self.watch = Some(watch);
                self.watch_started = now;
                self.last_frame_at = None;
            }
        }
        if let Some(watch) = &self.watch {
            watch.set_pids(pids);
            let rates = watch.sample();
            if rates.fps.is_some() {
                out.fps = rates.fps;
                out.low = rates.low;
                self.last_frame_at = Some(now);
            }
            // Restart a trace whose reader stopped or that went silent for
            // this game (loading screen, lost real-time buffers).
            let alive = watch.is_alive();
            let source_fallback = watch.uses_fallback();
            let had_frames = self.last_frame_at.is_some();
            let since = self.last_frame_at.unwrap_or(self.watch_started);
            if !alive || now.duration_since(since) >= WATCH_SILENT {
                if !alive || !had_frames {
                    self.prefer_dxgkrnl = !source_fallback;
                }
                if let Some(old) = self.watch.take() {
                    old.stop();
                }
                self.watch_started = now;
                self.watch_retry_after = now + WATCH_RETRY;
                self.last_frame_at = None;
                out.fps = None;
                out.low = None;
            }
        }

        // CPU and RAM from the Roblox processes themselves.
        if dt > 0.001 {
            let mut cpu_delta = 0u64;
            let mut cpu_seen = false;
            let mut ram = 0usize;
            let mut ram_seen = false;
            for p in &mut self.procs {
                let now_cpu = cpu_time(p.handle);
                if let (Some(prev), Some(cur)) = (p.last_cpu, now_cpu) {
                    cpu_delta += cur.saturating_sub(prev);
                    cpu_seen = true;
                }
                p.last_cpu = now_cpu;
                let mut counters = ProcessMemoryCounters { cb: std::mem::size_of::<ProcessMemoryCounters>() as u32, ..Default::default() };
                if unsafe { K32GetProcessMemoryInfo(p.handle, &mut counters, counters.cb) } != 0 {
                    ram += counters.working_set_size;
                    ram_seen = true;
                }
            }
            if cpu_seen && self.ncpu > 0.0 {
                // CPU times are in 100 ns units.
                out.cpu = Some((cpu_delta as f64 / 1e7) / dt / self.ncpu * 100.0);
            }
            if ram_seen {
                out.ram_mb = Some(ram as f64 / (1024.0 * 1024.0));
            }
        }

        out.gpu = self.gpu.sample(pids);
        let p = self.net.ping.load(Ordering::Relaxed);
        out.ping_ms = (p != u32::MAX).then_some(p as f64);
        let l = self.net.loss.load(Ordering::Relaxed);
        out.loss_pct = (l != u32::MAX).then_some(l as f64 / 100.0);
        // Light smoothing (45% new, 55% last sample) removes single-frame CPU,
        // GPU and RAM spikes without adding visible delay at 20 Hz.
        fn smooth(prev: &mut Option<f64>, next: Option<f64>) -> Option<f64> {
            let value = match (*prev, next) {
                (Some(old), Some(new)) => Some(old * 0.55 + new * 0.45),
                (_, Some(new)) => Some(new),
                _ => None,
            };
            *prev = value;
            value
        }
        out.cpu = smooth(&mut self.cpu_smooth, out.cpu);
        out.gpu = smooth(&mut self.gpu_smooth, out.gpu);
        out.ram_mb = smooth(&mut self.ram_smooth, out.ram_mb);
        out
    }

    fn tick(&mut self) {
        // DWM extended frame bounds exclude the invisible resize borders Windows
        // adds around a windowed Roblox client (the gap after leaving F11). Load
        // dwmapi at runtime: the MinGW sysroot has no import library for it.
        fn extended_frame_bounds(hwnd: Hwnd, rect: &mut Rect) -> bool {
            type DwmGetWindowAttributeFn = unsafe extern "system" fn(Hwnd, u32, *mut c_void, u32) -> i32;
            static PROC: std::sync::OnceLock<Option<DwmGetWindowAttributeFn>> = std::sync::OnceLock::new();
            let proc = *PROC.get_or_init(|| unsafe {
                let lib = win::LoadLibraryW(win::wide("dwmapi.dll").as_ptr());
                if lib.is_null() {
                    return None;
                }
                let p = win::GetProcAddress(lib, b"DwmGetWindowAttribute\0".as_ptr());
                if p.is_null() {
                    None
                } else {
                    Some(std::mem::transmute::<*const c_void, DwmGetWindowAttributeFn>(p))
                }
            });
            let Some(f) = proc else { return false };
            const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
            let ok = unsafe { f(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, rect as *mut Rect as *mut c_void, std::mem::size_of::<Rect>() as u32) } == 0;
            ok && rect.right > rect.left && rect.bottom > rect.top
        }
        let pids = self.current_pids();
        if pids.is_empty() {
            self.hide_stats(&pids);
            return;
        }
        // Only on Roblox fullscreen: the stats and the Miden icon hide in the
        // Roblox menu and in every windowed or background state.
        let fg = unsafe { GetForegroundWindow() };
        let mut pid = 0u32;
        if fg.is_null() {
            self.hide_stats(&pids);
            return;
        }
        unsafe {
            GetWindowThreadProcessId(fg, &mut pid);
        }
        if !pids.contains(&pid) || unsafe { IsWindowVisible(fg) } == 0 || unsafe { IsIconic(fg) } != 0 {
            self.hide_stats(&pids);
            return;
        }

        // Fall back to GetWindowRect if DWM has no bounds for this window.
        let mut rect = Rect::default();
        let dwm_ok = extended_frame_bounds(fg, &mut rect);
        if !dwm_ok && (unsafe { GetWindowRect(fg, &mut rect) } == 0 || rect.right - rect.left <= 0 || rect.bottom - rect.top <= 0) {
            self.hide_stats(&pids);
            return;
        }
        let monitor = unsafe { MonitorFromWindow(fg, 2 /* MONITOR_DEFAULTTONEAREST */) };
        let mut info: MonitorInfo = unsafe { std::mem::zeroed() };
        info.cb_size = std::mem::size_of::<MonitorInfo>() as u32;
        const GWL_STYLE: i32 = -16;
        let style = unsafe { GetWindowLongPtrW(fg, GWL_STYLE) } as u32;
        let fullscreen = !monitor.is_null()
            && unsafe { GetMonitorInfoW(monitor, &mut info) } != 0
            && is_borderless_fullscreen(
                style,
                (rect.right - rect.left) as i64,
                (rect.bottom - rect.top) as i64,
                (info.monitor.right - info.monitor.left) as i64,
                (info.monitor.bottom - info.monitor.top) as i64,
            );
        if !fullscreen {
            self.hide_stats(&pids);
            return;
        }

        let dpi = unsafe { GetDpiForWindow(fg) };
        let scale = if dpi >= 72 { (dpi as f32 / 96.0).clamp(1.0, 2.5) } else { 1.0 };
        if (scale - self.scale).abs() > 0.01 {
            self.scale = scale;
            self.make_fonts();
        }

        if !self.stats_live {
            self.stats_live = true;
            // Fresh grace period on show: a trace created or kept while the
            // overlay was hidden is not treated as silent at once.
            self.reset_metrics();
            self.net.set_active(true);
        }
        self.sync_procs(&pids);
        let metrics = self.sample(&pids);
        self.paint(&metrics);

        // Flush with the top-right corner of the game window: no outer margin.
        let x = (rect.right - self.w).max(rect.left);
        let y = rect.top;
        if !self.shown {
            unsafe {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.shown = true;
        }
        self.present(x, y);
        // Miden mark on the round Roblox top-left Esc button, same 44 px
        // circle at 16 px from the left and 12 px from the top.
        self.show_esc(rect.left + (ESC_INSET_X * scale).round() as i32, rect.top + (ESC_INSET_Y * scale).round() as i32);
    }
}

unsafe extern "system" fn wndproc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Overlay;
    match msg {
        WM_TIMER if wparam == TIMER_ID && !ptr.is_null() => {
            // Keep a panic inside the paint path from taking the game session down.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { (*ptr).tick() }));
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

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                KillTimer(self.hwnd, TIMER_ID);
            }
            if !self.esc_hwnd.is_null() {
                DestroyWindow(self.esc_hwnd);
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
            DeleteObject(self.dib);
            DeleteDC(self.mem_dc);
            DeleteObject(self.mask_dib);
            DeleteDC(self.mask_dc);
            if !self.esc_dib.is_null() {
                DeleteObject(self.esc_dib);
                DeleteDC(self.esc_dc);
            }
        }
    }
}

/// Handle to the running overlay thread.
pub struct OverlayHandle {
    hwnd: Arc<AtomicIsize>,
    thread: Option<JoinHandle<()>>,
}

impl OverlayHandle {
    /// Close the overlay and wait for its thread to end.
    pub fn stop(mut self) {
        let h = self.hwnd.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                win::PostMessageW(h as Hwnd, WM_CLOSE, 0, 0);
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for OverlayHandle {
    fn drop(&mut self) {
        let h = self.hwnd.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                win::PostMessageW(h as Hwnd, WM_CLOSE, 0, 0);
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Start the overlay thread. `pids` is the shared list of Roblox player
/// processes, kept up to date by the game session.
pub fn spawn(pids: Arc<Mutex<Vec<u32>>>) -> Option<OverlayHandle> {
    let hwnd_slot = Arc::new(AtomicIsize::new(0));
    let slot = Arc::clone(&hwnd_slot);
    let thread = std::thread::Builder::new().name("miden-overlay".to_string()).spawn(move || run_overlay(pids, slot)).ok()?;
    // Wait briefly for the window so stop() can always reach it.
    for _ in 0..100 {
        if hwnd_slot.load(Ordering::SeqCst) != 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Some(OverlayHandle { hwnd: hwnd_slot, thread: Some(thread) })
}

fn run_overlay(pids: Arc<Mutex<Vec<u32>>>, hwnd_slot: Arc<AtomicIsize>) {
    let hinstance = unsafe { win::GetModuleHandleW(ptr::null()) };
    let class_name = win::wide("MidenOverlay");
    let title = win::wide("");
    let wc = WndClassExW {
        cb_size: std::mem::size_of::<WndClassExW>() as u32,
        style: 0,
        wnd_proc: Some(wndproc),
        cls_extra: 0,
        wnd_extra: 0,
        h_instance: hinstance,
        h_icon: ptr::null_mut(),
        h_cursor: ptr::null_mut(),
        hbr_background: ptr::null_mut(),
        menu_name: ptr::null(),
        class_name: class_name.as_ptr(),
        h_icon_sm: ptr::null_mut(),
    };
    unsafe {
        RegisterClassExW(&wc);
    }
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            OW_GUESS as i32,
            OH as i32,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        )
    };
    if hwnd.is_null() {
        return;
    }
    let esc_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            ESC_SIZE as i32,
            ESC_SIZE as i32,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        )
    };

    let mut bits: *mut u32 = ptr::null_mut();
    let (dib, mem_dc) = make_dib(ptr::null_mut(), OW_GUESS as i32, OH as i32, &mut bits);
    let mut mbits: *mut u32 = ptr::null_mut();
    let (mask_dib, mask_dc) = make_dib(ptr::null_mut(), OW_GUESS as i32, OH as i32, &mut mbits);
    let net = NetMeter::spawn(Arc::clone(&pids));
    let mut overlay = Box::new(Overlay {
        hwnd,
        esc_hwnd,
        esc_dc: ptr::null_mut(),
        esc_dib: ptr::null_mut(),
        esc_bits: ptr::null_mut(),
        esc_pixels: Vec::new(),
        esc_size: 0,
        esc_shown: false,
        logo: crate::png::decode(crate::assets::LOGO_PNG),
        pids,
        watch: None,
        watch_started: Instant::now(),
        last_frame_at: None,
        watch_retry_after: Instant::now(),
        prefer_dxgkrnl: false,
        net,
        mem_dc,
        dib,
        dib_bits: bits,
        mask_dc,
        mask_dib,
        mask_bits: mbits,
        font: ptr::null_mut(),
        col_w: [0.0; 8],
        desired_w: OW_GUESS,
        scale: 1.0,
        w: OW_GUESS as i32,
        h: OH as i32,
        pixels: vec![0u32; (OW_GUESS as i32 * OH as i32) as usize],
        shown: false,
        stats_live: false,
        procs: Vec::new(),
        ncpu: unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1) as f64,
        gpu: GpuMeter::new(),
        last_tick: Instant::now(),
        cpu_smooth: None,
        gpu_smooth: None,
        ram_smooth: None,
    });
    overlay.make_fonts();
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut *overlay as *mut Overlay as isize);
        SetTimer(hwnd, TIMER_ID, TICK_MS, ptr::null());
    }
    hwnd_slot.store(hwnd as isize, Ordering::SeqCst);

    let mut msg: Msg = unsafe { std::mem::zeroed() };
    unsafe {
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }
    // Stop the ETW trace before the surface goes away.
    if let Some(watch) = overlay.watch.take() {
        watch.stop();
    }
    drop(overlay);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_follow_the_metric_quality() {
        assert_eq!(fps_color(144.0), C_GOOD);
        assert_eq!(fps_color(90.0), C_GOOD);
        assert_eq!(fps_color(60.0), C_WARN);
        assert_eq!(fps_color(49.9), C_BAD);
        assert_eq!(ping_color(12.0), C_GOOD);
        assert_eq!(ping_color(60.0), C_GOOD);
        assert_eq!(ping_color(61.0), C_WARN);
        assert_eq!(ping_color(120.0), C_WARN);
        assert_eq!(ping_color(121.0), C_BAD);
        assert_eq!(loss_color(0.0), C_GOOD);
        assert_eq!(loss_color(1.0), C_WARN);
        assert_eq!(loss_color(2.0), C_WARN);
        assert_eq!(loss_color(2.1), C_BAD);
        assert_eq!(value_color(None, fps_color), C_DIM);
        assert_eq!(value_color(Some(144.0), fps_color), C_GOOD);
    }

    #[test]
    fn values_are_short_and_clean() {
        assert_eq!(format_fps(Some(144.2)), "144");
        assert_eq!(format_fps(None), "—");
        assert_eq!(format_ms(Some(120.0)), "8.3 ms");
        assert_eq!(format_ms(None), "—");
        assert_eq!(format_low(Some(96.4)), "96");
        assert_eq!(format_low(None), "—");
        assert_eq!(format_percent(Some(12.6)), "13%");
        assert_eq!(format_percent(None), "—");
        assert_eq!(format_ram(Some(1536.0)), "1.5G");
        assert_eq!(format_ram(Some(812.0)), "812M");
        assert_eq!(format_ram(None), "—");
        assert_eq!(format_ping(Some(23.4)), "23 ms");
        assert_eq!(format_ping(Some(0.0)), "0 ms");
        assert_eq!(format_ping(None), "—");
        assert_eq!(format_loss(Some(0.0)), "0.0%");
        assert_eq!(format_loss(Some(5.26)), "5.3%");
        assert_eq!(format_loss(Some(140.0)), "100.0%");
        assert_eq!(format_loss(None), "—");
        // Strip geometry: one slim row, both text roles share one light font.
        assert!((18.0..=22.0).contains(&OH), "strip stays slim");
        assert!(TEXT_PX <= 10.0 && TEXT_WEIGHT <= 350, "labels and values share one lighter font");
        assert_eq!(LABELS.len(), 8);
        assert_eq!(LABELS[1], "FRM");
        assert_eq!(LABELS[7], "LOSS");
        assert_eq!(MAX_VALUES.len(), LABELS.len());
        assert!(OH <= 18.0 && PAD_X <= 6.0 && COL_GAP <= 6.0 && CELL_GAP <= 4.0, "stats strip stays compact");
    }

    #[test]
    fn fullscreen_needs_full_monitor_cover() {
        assert!(covers_fullscreen(1920, 1080, 1920, 1080));
        assert!(covers_fullscreen(2560, 1440, 2560, 1440));
        assert!(covers_fullscreen(1920, 1080, 1920, 1050));
        assert!(!covers_fullscreen(1600, 900, 1920, 1080), "windowed 1600x900 hides");
        assert!(!covers_fullscreen(1920, 1016, 1920, 1080), "taskbar leaves a strip: hides");
        assert!(!covers_fullscreen(1280, 720, 1920, 1080));
        assert!(!covers_fullscreen(0, 0, 1920, 1080));
    }

    #[test]
    fn only_a_borderless_full_monitor_window_counts_as_fullscreen() {
        const WS_POPUP: u32 = 0x8000_0000;
        const WS_VISIBLE: u32 = 0x1000_0000;
        const WS_CAPTION: u32 = 0x00C0_0000;
        const WS_THICKFRAME: u32 = 0x0004_0000;
        let borderless = WS_POPUP | WS_VISIBLE;
        assert!(is_borderless_fullscreen(borderless, 1920, 1080, 1920, 1080));
        assert!(is_borderless_fullscreen(borderless, 2560, 1440, 2560, 1440));
        // F11 off with a caption or resize frame: hidden even at monitor size.
        assert!(!is_borderless_fullscreen(borderless | WS_CAPTION, 1920, 1080, 1920, 1080));
        assert!(!is_borderless_fullscreen(borderless | WS_THICKFRAME, 1920, 1080, 1920, 1080));
        assert!(!is_borderless_fullscreen(WS_POPUP | WS_VISIBLE | WS_CAPTION | WS_THICKFRAME, 1920, 1032, 1920, 1080));
        // A borderless window that does not cover the monitor: hidden.
        assert!(!is_borderless_fullscreen(borderless, 1280, 720, 1920, 1080));
        assert!(!is_borderless_fullscreen(borderless, 0, 0, 1920, 1080));
    }

    #[test]
    fn esc_mark_is_a_round_opaque_button_like_robloxs() {
        assert_eq!((ESC_SIZE, ESC_INSET_X, ESC_INSET_Y), (44.0, 16.0, 12.0));
        let logo = crate::png::decode(crate::assets::LOGO_PNG);
        let px = render_esc_icon(44, logo.as_ref());
        assert_eq!(px.len(), 44 * 44);
        for (x, y) in [(0usize, 0usize), (43, 0), (0, 43), (43, 43)] {
            assert_eq!(px[y * 44 + x] >> 24, 0, "corner outside the circle is transparent");
        }
        // Left and right edge pixels are the soft anti-aliased circle edge.
        let edge = px[22 * 44];
        let edge_right = px[22 * 44 + 43];
        assert!(edge >> 24 > 0 && edge >> 24 < 255, "round edge is anti-aliased");
        assert!(edge_right >> 24 > 0 && edge_right >> 24 < 255, "right edge is anti-aliased");
        assert_eq!(edge, edge_right, "the circle is symmetric left to right");
        assert_eq!(px[22 * 44 + 1] >> 24, 255, "circle is fully opaque inside the edge");
        assert_eq!(px[22 * 44 + 42] >> 24, 255);
        // Background matches Roblox's OverMedia_0 fill RGB(18, 18, 21).
        let clear = px[3 * 44 + 22];
        assert_eq!(clear >> 24, 255, "background is fully opaque to hide the Roblox logo");
        assert_eq!((clear >> 16) & 0xFF, 18);
        assert_eq!((clear >> 8) & 0xFF, 18);
        assert_eq!(clear & 0xFF, 21);
        let center = px[22 * 44 + 22];
        assert_eq!(center >> 24, 255, "round button is opaque at the center");
        let max_alpha = px.iter().map(|p| p >> 24).max().unwrap_or(0);
        assert_eq!(max_alpha, 255);
        let bright = px.iter().filter(|p| ((*p >> 16) & 0xFF) > 180).count();
        assert!(bright > 60, "Miden mark is visible and sharp");
    }

    #[test]
    fn premultiplied_pixels_are_flat_square() {
        let p = premul_bgra((255, 128, 0), 0.5);
        assert_eq!(p >> 24, 128);
        assert_eq!((p >> 16) & 0xFF, 128);
        assert_eq!((p >> 8) & 0xFF, 64);
        assert_eq!(p & 0xFF, 0);
        // The overlay background is one flat colour and clearly see-through.
        let bg = premul_bgra(BG_RGB, BG_ALPHA / 255.0);
        assert_eq!(bg >> 24, BG_ALPHA.round() as u32, "alpha is the flat background alpha");
        assert!((bg >> 24) < 128, "background stays clearly see-through");
        assert!(BG_ALPHA <= 110.0);
    }

    #[test]
    fn only_public_peers_of_roblox_processes_are_picked() {
        for (octets, public) in [([8u8, 8, 8, 8], true), ([1, 1, 1, 1], true), ([10, 0, 0, 1], false), ([127, 0, 0, 1], false), ([192, 168, 1, 5], false), ([172, 16, 0, 1], false), ([172, 32, 0, 1], true), ([169, 254, 1, 1], false), ([100, 64, 0, 1], false), ([100, 128, 0, 1], true), ([224, 0, 0, 1], false), ([0, 0, 0, 0], false)] {
            assert_eq!(is_public_v4(u32::from_ne_bytes(octets)), public, "{octets:?}");
        }
        // Synthetic MIB_TCPTABLE_OWNER_PID: two connections to 8.8.8.8 (pid 10),
        // one to 1.1.1.1 (pid 10), one to 10.0.0.1 (ignored), one closed (ignored)
        // and one from another process (ignored).
        let row = |state: u32, remote: [u8; 4], pid: u32| -> Vec<u8> {
            let mut r = Vec::new();
            r.extend_from_slice(&state.to_ne_bytes());
            r.extend_from_slice(&0u32.to_ne_bytes()); // local addr
            r.extend_from_slice(&0u32.to_ne_bytes()); // local port
            r.extend_from_slice(&u32::from_ne_bytes(remote).to_ne_bytes());
            r.extend_from_slice(&0u32.to_ne_bytes()); // remote port
            r.extend_from_slice(&pid.to_ne_bytes());
            r
        };
        let mut table = 6u32.to_ne_bytes().to_vec();
        table.extend(row(5, [8, 8, 8, 8], 10));
        table.extend(row(5, [10, 0, 0, 1], 10));
        table.extend(row(5, [1, 1, 1, 1], 10));
        table.extend(row(5, [8, 8, 8, 8], 10));
        table.extend(row(8, [4, 2, 2, 2], 10)); // not ESTABLISHED
        table.extend(row(5, [9, 9, 9, 9], 99)); // other process
        let peers = roblox_peers(&table, &[10]);
        assert_eq!(peers, vec![u32::from_ne_bytes([8, 8, 8, 8]), u32::from_ne_bytes([1, 1, 1, 1])]);
        assert!(roblox_peers(&table, &[]).is_empty());
        assert!(roblox_peers(&[], &[10]).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn gdi_surfaces_and_gpu_meter_start() {
        let mut bits: *mut u32 = ptr::null_mut();
        let (dib, dc) = make_dib(ptr::null_mut(), 16, 8, &mut bits);
        assert!(!dib.is_null() && !dc.is_null() && !bits.is_null());
        unsafe {
            DeleteObject(dib);
            DeleteDC(dc);
        }
        // GPU counter: a value or None on machines without the counter.
        let mut gpu = GpuMeter::new();
        let sample = gpu.sample(&[std::process::id()]);
        if let Some(v) = sample {
            assert!((0.0..=100.0).contains(&v));
        }
    }

    /// Renders the Miden fullscreen icon preview at 2x for visual checks.
    /// Run: MIDEN_ESC_PNG=preview.png cargo test -p miden-core --lib render_esc_preview_png -- --ignored
    #[test]
    #[ignore = "writes the Miden top-left icon preview when MIDEN_ESC_PNG is set"]
    fn render_esc_preview_png() {
        let Some(path) = std::env::var_os("MIDEN_ESC_PNG") else { return };
        let logo = crate::png::decode(crate::assets::LOGO_PNG);
        let size = 72usize;
        let px = render_esc_icon(size as i32, logo.as_ref());
        let w = size * 2;
        let mut rgba = vec![0u8; w * w * 4];
        for y in 0..size {
            for x in 0..size {
                let p = px[y * size + x];
                let a = (p >> 24) & 0xFF;
                let up = |c: u32| if a == 0 { 0 } else { ((c * 255 + a / 2) / a).min(255) };
                let texel = [up((p >> 16) & 0xFF) as u8, up((p >> 8) & 0xFF) as u8, up(p & 0xFF) as u8, a as u8];
                for dy in 0..2 {
                    for dx in 0..2 {
                        let i = ((y * 2 + dy) * w + (x * 2 + dx)) * 4;
                        rgba[i..i + 4].copy_from_slice(&texel);
                    }
                }
            }
        }
        let img = crate::png::Image { w: w as u32, h: w as u32, rgba };
        std::fs::write(&path, crate::png::encode(&img)).expect("write esc preview");
    }

    /// Renders the docs overlay preview with the real paint path at 2x.
    /// Run: MIDEN_OVERLAY_PNG=docs/shots/overlay.png cargo test -p miden-core --lib render_preview_png -- --ignored
    #[test]
    #[ignore = "writes the docs overlay preview when MIDEN_OVERLAY_PNG is set"]
    fn render_preview_png() {
        let Some(path) = std::env::var_os("MIDEN_OVERLAY_PNG") else { return };
        let mut bits: *mut u32 = ptr::null_mut();
        let (dib, mem_dc) = make_dib(ptr::null_mut(), 1, 1, &mut bits);
        let mut mbits: *mut u32 = ptr::null_mut();
        let (mask_dib, mask_dc) = make_dib(ptr::null_mut(), 1, 1, &mut mbits);
        let mut ov = Box::new(Overlay {
            hwnd: ptr::null_mut(),
            esc_hwnd: ptr::null_mut(),
            esc_dc: ptr::null_mut(),
            esc_dib: ptr::null_mut(),
            esc_bits: ptr::null_mut(),
            esc_pixels: Vec::new(),
            esc_size: 0,
            esc_shown: false,
            logo: crate::png::decode(crate::assets::LOGO_PNG),
            pids: Arc::new(Mutex::new(Vec::new())),
            watch: None,
            watch_started: Instant::now(),
            last_frame_at: None,
            watch_retry_after: Instant::now(),
            prefer_dxgkrnl: false,
            net: NetMeter { ping: Arc::new(AtomicU32::new(u32::MAX)), loss: Arc::new(AtomicU32::new(u32::MAX)), active: Arc::new(AtomicBool::new(false)), stop: Arc::new(AtomicBool::new(false)), thread: None },
            mem_dc,
            dib,
            dib_bits: bits,
            mask_dc,
            mask_dib,
            mask_bits: mbits,
            font: ptr::null_mut(),
            col_w: [0.0; 8],
            desired_w: OW_GUESS,
            scale: 1.0,
            w: 1,
            h: 1,
            pixels: Vec::new(),
            shown: false,
            stats_live: false,
            procs: Vec::new(),
            ncpu: 1.0,
            gpu: GpuMeter::new(),
            last_tick: Instant::now(),
            cpu_smooth: None,
            gpu_smooth: None,
            ram_smooth: None,
        });
        ov.scale = 2.0;
        ov.make_fonts();
        let metrics = Metrics { fps: Some(118.0), low: Some(96.0), cpu: Some(24.0), gpu: Some(63.0), ram_mb: Some(1536.0), ping_ms: Some(23.0), loss_pct: Some(0.0) };
        ov.paint(&metrics);
        // Premultiplied BGRA -> straight RGBA for the PNG. The alpha stays
        // translucent, exactly like the panel over the game.
        let mut rgba = Vec::with_capacity(ov.pixels.len() * 4);
        for p in &ov.pixels {
            let a = (p >> 24) & 0xFF;
            let up = |c: u32| if a == 0 { 0 } else { ((c * 255 + a / 2) / a).min(255) };
            rgba.extend_from_slice(&[up((p >> 16) & 0xFF) as u8, up((p >> 8) & 0xFF) as u8, up(p & 0xFF) as u8, a as u8]);
        }
        let img = crate::png::Image { w: ov.w as u32, h: ov.h as u32, rgba };
        std::fs::write(&path, crate::png::encode(&img)).expect("write overlay preview");
    }
}
