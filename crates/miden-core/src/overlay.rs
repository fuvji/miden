//! Minimal performance overlay: a small translucent panel in the top-right
//! corner of the Roblox window. It is click-through, never takes focus and is
//! visible only while Roblox owns the foreground. Because Miden's layer makes
//! Roblox's fullscreen a borderless topmost window, the overlay stays on top
//! of the game too.
//!
//! Values:
//!   * FPS, frame time and 1% low: ETW present events of the Roblox process
//!     (see `present.rs`), the same source Intel PresentMon uses.
//!   * CPU: Roblox's own CPU time over all cores.
//!   * RAM: working set of the Roblox processes.
//!   * GPU: Roblox's 3D engine utilization from the GPU Engine counter.
//!
//! Drawing is done straight into a premultiplied 32-bit surface and pushed
//! with UpdateLayeredWindow, so the background is truly translucent while the
//! text stays crisp.

#![cfg(windows)]

use crate::present::{one_percent_low, PresentWatch};
use crate::win;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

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
const TICK_MS: u32 = 100;
const ALL_PROCESSOR_GROUPS: u16 = 0xFFFF;

/// Logical overlay size (scaled by the Roblox window's DPI).
const OW: f32 = 196.0;
const OH: f32 = 68.0;
const BG_ALPHA: f32 = 186.0;
const BG_RGB: (u32, u32, u32) = (9, 11, 15);

type Rgb = (u32, u32, u32);
const C_TEXT: Rgb = (242, 244, 248);
const C_LABEL: Rgb = (140, 147, 158);
const C_DIM: Rgb = (110, 117, 128);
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

fn format_fps(v: Option<f64>) -> String {
    match v {
        Some(v) => format!("{}", v.round() as i64),
        None => "—".to_string(),
    }
}

fn format_ms(fps: Option<f64>) -> String {
    match fps {
        Some(v) if v > 0.0 => format!("{:.1} ms", 1000.0 / v),
        _ => "— ms".to_string(),
    }
}

fn format_low(low: Option<f64>) -> String {
    match low {
        Some(v) => format!("1% {}", (v.round() as i64).max(0)),
        None => "1% —".to_string(),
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
    buffer: Vec<u64>,
    collect: Option<PdhCollectFn>,
    array: Option<PdhArrayFn>,
    close: Option<PdhCloseFn>,
}

impl GpuMeter {
    fn new() -> Self {
        let mut me = Self { query: 0, counter: 0, enabled: false, buffer: Vec::new(), collect: None, array: None, close: None };
        unsafe {
            let dll = win::wide("pdh.dll");
            let lib = win::LoadLibraryW(dll.as_ptr());
            if lib.is_null() {
                return me;
            }
            let open: Option<PdhOpenQueryWFn> = sym(lib, b"PdhOpenQueryW\0");
            let add: Option<PdhAddCounterWFn> = sym(lib, b"PdhAddEnglishCounterW\0");
            me.collect = sym(lib, b"PdhCollectQueryData\0");
            me.array = sym(lib, b"PdhGetFormattedCounterArrayW\0");
            me.close = sym(lib, b"PdhCloseQuery\0");
            let (Some(open), Some(add), Some(collect)) = (open, add, me.collect) else { return me };
            let path = win::wide("\\GPU Engine(*)\\Utilization Percentage");
            if open(ptr::null(), 0, &mut me.query) == 0 {
                if add(me.query, path.as_ptr(), 0, &mut me.counter) == 0 {
                    collect(me.query);
                    me.enabled = true;
                } else if let Some(close) = me.close {
                    close(me.query);
                }
            }
        }
        me
    }

    /// GPU utilization of the given processes' 3D engines, in percent.
    fn sample(&mut self, pids: &[u32]) -> Option<f64> {
        let (Some(collect), Some(array)) = (self.collect, self.array) else { return None };
        if !self.enabled || pids.is_empty() {
            return None;
        }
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
                if item.name.is_null() || item.value.status == 0xC000_0BC6 {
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

// ---------- Process samples ----------

struct ProcSample {
    pid: u32,
    handle: Handle,
    last_cpu: Option<u64>,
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

fn coverage(px: f32, py: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = px + 0.5;
    let cy = py + 0.5;
    let qx = (cx - w / 2.0).abs() - (w / 2.0 - r);
    let qy = (cy - h / 2.0).abs() - (h / 2.0 - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    let dist = outside + inside - r;
    (0.5 - dist).clamp(0.0, 1.0)
}

fn premul_bgra(rgb: Rgb, alpha: f32) -> u32 {
    let a = alpha.clamp(0.0, 1.0);
    let r = (rgb.0 as f32 * a).round() as u32;
    let g = (rgb.1 as f32 * a).round() as u32;
    let b = (rgb.2 as f32 * a).round() as u32;
    let al = (255.0 * a).round() as u32;
    (al << 24) | (r << 16) | (g << 8) | b
}

#[derive(Default, Clone, Copy)]
struct Metrics {
    fps: Option<f64>,
    low: Option<f64>,
    cpu: Option<f64>,
    gpu: Option<f64>,
    ram_mb: Option<f64>,
}

struct Overlay {
    hwnd: Hwnd,
    pids: Arc<Mutex<Vec<u32>>>,
    watch: Option<PresentWatch>,
    mem_dc: Hdc,
    dib: Hbitmap,
    dib_bits: *mut u32,
    mask_dc: Hdc,
    mask_dib: Hbitmap,
    mask_bits: *mut u32,
    big: Hfont,
    mono: Hfont,
    small: Hfont,
    scale: f32,
    w: i32,
    h: i32,
    pixels: Vec<u32>,
    shown: bool,
    procs: Vec<ProcSample>,
    ncpu: f64,
    gpu: GpuMeter,
    last_tick: Instant,
    fps_window: VecDeque<(u64, f64)>,
    low_samples: VecDeque<f64>,
    font_scale: f32,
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

impl Overlay {
    fn make_fonts(&mut self) {
        let s = self.scale;
        let empty = win::wide("");
        unsafe {
            if !self.big.is_null() {
                DeleteObject(self.big);
                DeleteObject(self.mono);
                DeleteObject(self.small);
            }
            // quality 4 = ANTIALIASED (grayscale, composites cleanly on alpha).
            self.big = CreateFontW(-(31.0 * s).round() as i32, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4, 0, win::wide("Segoe UI").as_ptr());
            self.mono = CreateFontW(-(12.0 * s).round() as i32, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 4, 0, win::wide("Consolas").as_ptr());
            self.small = CreateFontW(-(10.0 * s).round() as i32, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, win::wide("Consolas").as_ptr());
            let _ = empty;
        }
        self.font_scale = s;
    }

    fn resize(&mut self, s: f32) -> bool {
        let w = (OW * s).round() as i32;
        let h = (OH * s).round() as i32;
        if w == self.w && h == self.h {
            return false;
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
        true
    }

    fn measure(&self, text: &str, font: Hfont) -> f32 {
        let wide = win::wide(text);
        let mut size = Size::default();
        unsafe {
            let old = SelectObject(self.mask_dc, font);
            GetTextExtentPoint32W(self.mask_dc, wide.as_ptr(), (wide.len() - 1) as i32, &mut size);
            SelectObject(self.mask_dc, old);
        }
        size.w as f32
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
                let nb = db + (fb * c) / 255 + (db * inv) / 255;
                let ng = dg + (fg * c) / 255 + (dg * inv) / 255;
                let nr = dr + (fr * c) / 255 + (dr * inv) / 255;
                let na = da + ((255 - da) * c) / 255;
                self.pixels[idx] = (na.min(255) << 24) | (nr.min(255) << 16) | (ng.min(255) << 8) | nb.min(255);
            }
        }
    }

    fn paint(&mut self, m: &Metrics) {
        let s = self.scale;
        let (w, h) = (self.w, self.h);
        let radius = 10.0 * s;
        let bg_a = BG_ALPHA / 255.0;
        for py in 0..h {
            for px in 0..w {
                let cov = coverage(px as f32, py as f32, w as f32, h as f32, radius);
                self.pixels[(py * w + px) as usize] = if cov > 0.0 { premul_bgra(BG_RGB, bg_a * cov) } else { 0 };
            }
        }

        // FPS number, label, frame time and 1% low.
        let fps_text = format_fps(m.fps);
        let big_color = match m.fps {
            Some(v) => fps_color(v),
            None => C_DIM,
        };
        let big = self.big;
        let fps_w = self.measure(&fps_text, big);
        self.run(&fps_text, big, 11.0 * s, 3.0 * s, 86.0 * s, 42.0 * s, DT_LEFT, big_color);
        let lx = 13.0 * s + fps_w;
        self.run("FPS", self.small, lx, 28.0 * s, 30.0 * s, 14.0 * s, DT_LEFT, C_LABEL);

        let ms_text = format_ms(m.fps);
        self.run(&ms_text, self.mono, 104.0 * s, 7.0 * s, 80.0 * s, 18.0 * s, DT_RIGHT, C_TEXT);
        let low_text = format_low(m.low);
        let low_color = match m.low {
            Some(v) => fps_color(v),
            None => C_DIM,
        };
        self.run(&low_text, self.mono, 104.0 * s, 25.0 * s, 80.0 * s, 18.0 * s, DT_RIGHT, low_color);

        // Bottom row: CPU, GPU, RAM.
        let small = self.small;
        let mono = self.mono;
        let y = 45.0 * s;
        let bh = 16.0 * s;
        for (i, (label, value, color)) in [("CPU", format_percent(m.cpu), C_CPU), ("GPU", format_percent(m.gpu), C_GPU), ("RAM", format_ram(m.ram_mb), C_RAM)].into_iter().enumerate() {
            let x = [12.0f32, 72.0, 132.0][i] * s;
            let lw = self.measure(label, small);
            self.run(label, small, x, y, lw + 4.0, bh, DT_LEFT, C_LABEL);
            let vcolor = if value == "—" { C_DIM } else { color };
            self.run(&value, mono, x + lw + 3.0 * s, y, 52.0 * s, bh, DT_LEFT, vcolor);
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
    }

    fn current_pids(&self) -> Vec<u32> {
        self.pids.lock().map(|p| p.clone()).unwrap_or_default()
    }

    fn sync_procs(&mut self, pids: &[u32]) {
        self.procs.retain(|p| {
            if pids.contains(&p.pid) {
                true
            } else {
                unsafe {
                    CloseHandle(p.handle);
                }
                false
            }
        });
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
        self.fps_window.clear();
        self.low_samples.clear();
        for p in &mut self.procs {
            p.last_cpu = None;
        }
        // Drop presents that arrived while the overlay was hidden, so the first
        // visible sample never inherits a backlog.
        if let Some(watch) = &self.watch {
            watch.set_pids(&[]);
            let _ = watch.take_frames();
        }
        self.last_tick = Instant::now();
    }

    fn sample(&mut self, pids: &[u32]) -> Metrics {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f64();
        self.last_tick = now;
        let mut out = Metrics::default();

        // FPS from ETW presents, over a sliding window of about one second.
        if let Some(watch) = &self.watch {
            watch.set_pids(pids);
            let frames = watch.take_frames();
            if dt > 0.01 && dt < 1.0 {
                self.fps_window.push_back((frames, dt));
                while self.fps_window.len() > 8 {
                    self.fps_window.pop_front();
                }
            }
            let total_frames: u64 = self.fps_window.iter().map(|(f, _)| *f).sum();
            let total_time: f64 = self.fps_window.iter().map(|(_, t)| *t).sum();
            out.fps = crate::present::fps_over(total_frames, total_time);
            if let Some(v) = out.fps {
                self.low_samples.push_back(v);
                while self.low_samples.len() > 50 {
                    self.low_samples.pop_front();
                }
            }
            if self.low_samples.len() >= 5 {
                let samples: Vec<f64> = self.low_samples.iter().copied().collect();
                out.low = one_percent_low(&samples);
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
        out
    }

    fn tick(&mut self) {
        let pids = self.current_pids();
        if pids.is_empty() {
            self.hide();
            self.reset_metrics();
            return;
        }
        // Only on Roblox: visible while a Roblox process owns the foreground.
        let fg = unsafe { GetForegroundWindow() };
        let mut pid = 0u32;
        if fg.is_null() {
            self.hide();
            return;
        }
        unsafe {
            GetWindowThreadProcessId(fg, &mut pid);
        }
        if !pids.contains(&pid) || unsafe { IsWindowVisible(fg) } == 0 || unsafe { IsIconic(fg) } != 0 {
            self.hide();
            self.reset_metrics();
            self.sync_procs(&pids);
            return;
        }

        let mut rect = Rect::default();
        if unsafe { GetWindowRect(fg, &mut rect) } == 0 || rect.right - rect.left <= 0 || rect.bottom - rect.top <= 0 {
            self.hide();
            return;
        }

        let dpi = unsafe { GetDpiForWindow(fg) };
        let scale = if dpi >= 72 { (dpi as f32 / 96.0).clamp(1.0, 2.5) } else { 1.0 };
        if (scale - self.scale).abs() > 0.01 {
            self.scale = scale;
            self.resize(scale);
            self.make_fonts();
        }
        if (self.font_scale - self.scale).abs() > 0.01 {
            self.make_fonts();
        }

        self.sync_procs(&pids);
        let metrics = self.sample(&pids);
        self.paint(&metrics);

        let margin = (12.0 * scale).round() as i32;
        let x = (rect.right - self.w - margin).max(rect.left + margin);
        let y = (rect.top + margin).min((rect.bottom - self.h - margin).max(rect.top));
        if !self.shown {
            unsafe {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.shown = true;
        }
        self.present(x, y);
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
            KillTimer(self.hwnd, TIMER_ID);
            DeleteObject(self.big);
            DeleteObject(self.mono);
            DeleteObject(self.small);
            DeleteObject(self.dib);
            DeleteDC(self.mem_dc);
            DeleteObject(self.mask_dib);
            DeleteDC(self.mask_dc);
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
            OW as i32,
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

    let mut bits: *mut u32 = ptr::null_mut();
    let (dib, mem_dc) = make_dib(ptr::null_mut(), OW as i32, OH as i32, &mut bits);
    let mut mbits: *mut u32 = ptr::null_mut();
    let (mask_dib, mask_dc) = make_dib(ptr::null_mut(), OW as i32, OH as i32, &mut mbits);
    let mut overlay = Box::new(Overlay {
        hwnd,
        pids,
        watch: PresentWatch::start().ok(),
        mem_dc,
        dib,
        dib_bits: bits,
        mask_dc,
        mask_dib,
        mask_bits: mbits,
        big: ptr::null_mut(),
        mono: ptr::null_mut(),
        small: ptr::null_mut(),
        scale: 1.0,
        w: OW as i32,
        h: OH as i32,
        pixels: vec![0u32; (OW as i32 * OH as i32) as usize],
        shown: false,
        procs: Vec::new(),
        ncpu: unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1) as f64,
        gpu: GpuMeter::new(),
        last_tick: Instant::now(),
        fps_window: VecDeque::new(),
        low_samples: VecDeque::new(),
        font_scale: 0.0,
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
    fn colours_follow_the_frame_rate() {
        assert_eq!(fps_color(144.0), C_GOOD);
        assert_eq!(fps_color(90.0), C_GOOD);
        assert_eq!(fps_color(60.0), C_WARN);
        assert_eq!(fps_color(49.9), C_BAD);
    }

    #[test]
    fn values_are_short_and_clean() {
        assert_eq!(format_fps(Some(144.2)), "144");
        assert_eq!(format_fps(None), "—");
        assert_eq!(format_ms(Some(120.0)), "8.3 ms");
        assert_eq!(format_ms(None), "— ms");
        assert_eq!(format_low(Some(96.4)), "1% 96");
        assert_eq!(format_low(None), "1% —");
        assert_eq!(format_percent(Some(12.6)), "13%");
        assert_eq!(format_percent(None), "—");
        assert_eq!(format_ram(Some(1536.0)), "1.5G");
        assert_eq!(format_ram(Some(812.0)), "812M");
        assert_eq!(format_ram(None), "—");
    }

    #[test]
    fn premultiplied_pixels_and_round_corners() {
        let p = premul_bgra((255, 128, 0), 0.5);
        assert_eq!(p >> 24, 128);
        assert_eq!((p >> 16) & 0xFF, 128);
        assert_eq!((p >> 8) & 0xFF, 64);
        assert_eq!(p & 0xFF, 0);
        // Outside the rounded corner, inside the box, and on the edge.
        assert_eq!(coverage(0.0, 0.0, 100.0, 50.0, 10.0), 0.0);
        assert_eq!(coverage(50.0, 25.0, 100.0, 50.0, 10.0), 1.0);
        assert!((0.0..=1.0).contains(&coverage(2.0, 2.0, 100.0, 50.0, 10.0)));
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
}
