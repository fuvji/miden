//! Resident game session: Miden stays hidden in the background while Roblox
//! runs. Roblox in a fullscreen game window gets Above Normal priority with
//! power throttling off. In the Roblox menu (a focused but small window),
//! unfocused or minimized, it drops to Idle priority, Efficiency Mode (power
//! throttling on), the lowest memory priority and a trimmed working set at
//! once. That keeps its network threads connected while CPU, GPU and RAM go
//! quiet. Mouse acceleration is turned off for the session (in memory only)
//! and restored on exit. When the last Roblox player process exits, Miden
//! erases Roblox's logs, caches and traces and ends itself.

#![cfg(windows)]

use crate::win;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Hwnd = *mut c_void;
type Handle = *mut c_void;
type Hook = *mut c_void;

const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
const QS_ALLINPUT: u32 = 0x24FF; // QS_ALLINPUT | QS_EVENT
const PROCESS_MEMORY_PRIORITY: u32 = 0;
const MEMORY_PRIORITY_NORMAL: u32 = 5;
const MEMORY_PRIORITY_VERY_LOW: u32 = 1;
const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;
const PM_REMOVE: u32 = 0x0001;
const SYNCHRONIZE: u32 = 0x0010_0000;
const IDLE_PRIORITY_CLASS: u32 = 0x0000_0040;
const PROCESS_POWER_THROTTLING: u32 = 4;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_TIMEOUT: u32 = 0x0000_0102;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
/// Safety-net wakeup: focus changes and process exits wake the loop at once.
const SAFETY_WAKE_MS: u32 = 4_000;
/// A focused Roblox window counts as in game when it is maximized or covers
/// at least this share of its monitor. The small Roblox menu window idles.
const FULLSCREEN_PERCENT: i64 = 60;
const SPI_GETMOUSE: u32 = 0x0003;
const SPI_SETMOUSE: u32 = 0x0004;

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

type WinEventProc = unsafe extern "system" fn(Hook, u32, Hwnd, i32, i32, u32, u32);

#[link(name = "kernel32")]
extern "system" {
    fn CreateJobObjectW(lpJobAttributes: *mut c_void, lpName: *const u16) -> Handle;
    fn SetInformationJobObject(hJob: Handle, infoClass: u32, info: *const c_void, length: u32) -> i32;
    fn AssignProcessToJobObject(hJob: Handle, hProcess: Handle) -> i32;
}

const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: u32 = 9;
const PROCESS_SET_QUOTA: u32 = 0x0100;

#[repr(C)]
struct JobBasicLimitInformation {
    per_process_user_time_limit: i64,
    per_job_user_time_limit: i64,
    limit_flags: u32,
    minimum_working_set_size: usize,
    maximum_working_set_size: usize,
    active_process_limit: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

#[repr(C)]
struct IoCounters {
    read_operation_count: u64,
    write_operation_count: u64,
    other_operation_count: u64,
    read_transfer_count: u64,
    write_transfer_count: u64,
    other_transfer_count: u64,
}

#[repr(C)]
struct JobExtendedLimitInformation {
    basic: JobBasicLimitInformation,
    io: IoCounters,
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory_used: usize,
    peak_job_memory_used: usize,
}

/// Windows Job Object with KILL_ON_JOB_CLOSE. Every Roblox process assigned to
/// it ends the moment Miden exits, crashes or is ended from Task Manager,
/// because the OS closes the job handle with the Miden process.
pub struct KillJob {
    handle: Handle,
    assigned: HashSet<u32>,
}

// SAFETY: the handle is an OS job handle; the process list is only touched
// through &mut self on one thread at a time.
unsafe impl Send for KillJob {}

impl KillJob {
    pub fn new() -> Option<Self> {
        unsafe {
            let handle = CreateJobObjectW(ptr::null_mut(), ptr::null());
            if handle.is_null() {
                return None;
            }
            let mut info: JobExtendedLimitInformation = std::mem::zeroed();
            info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                handle,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                &info as *const JobExtendedLimitInformation as *const c_void,
                std::mem::size_of::<JobExtendedLimitInformation>() as u32,
            ) == 0
            {
                win::CloseHandle(handle);
                return None;
            }
            Some(Self { handle, assigned: HashSet::new() })
        }
    }

    /// Put one process in the job. A failed assignment is not recorded, so
    /// the next call retries it; a child Roblox process inherits the job
    /// automatically.
    pub fn assign(&mut self, pid: u32) {
        if pid == 0 || self.assigned.contains(&pid) {
            return;
        }
        let mut added = false;
        unsafe {
            let process = win::OpenProcess(PROCESS_SET_QUOTA | win::PROCESS_TERMINATE, 0, pid);
            if !process.is_null() {
                added = AssignProcessToJobObject(self.handle, process) != 0;
                win::CloseHandle(process);
            }
        }
        if added {
            self.assigned.insert(pid);
        }
        if self.assigned.len() > 64 {
            // Keep the set small when many short sessions ran in one Miden life.
            self.assigned.retain(|p| !win::processes_named("RobloxPlayerBeta.exe").contains(p));
        }
    }
}

impl Drop for KillJob {
    fn drop(&mut self) {
        unsafe {
            win::CloseHandle(self.handle);
        }
    }
}

fn assign_job(job: &mut Option<KillJob>, pids: &[u32]) {
    if let Some(j) = job.as_mut() {
        for &pid in pids {
            j.assign(pid);
        }
    }
}

#[link(name = "user32")]
extern "system" {
    fn SetWinEventHook(eventMin: u32, eventMax: u32, hmodWinEventProc: *mut c_void, pfnWinEventProc: Option<WinEventProc>, idProcess: u32, idThread: u32, dwFlags: u32) -> Hook;
    fn UnhookWinEvent(hWinEventHook: Hook) -> i32;
    fn MsgWaitForMultipleObjectsEx(nCount: u32, pHandles: *const Handle, dwMilliseconds: u32, dwWakeMask: u32, dwFlags: u32) -> u32;
    fn PeekMessageW(lpMsg: *mut Msg, hWnd: Hwnd, wMsgFilterMin: u32, wMsgFilterMax: u32, wRemoveMsg: u32) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn GetWindowRect(hWnd: Hwnd, lpRect: *mut Rect) -> i32;
    fn IsWindowVisible(hWnd: Hwnd) -> i32;
    fn IsIconic(hWnd: Hwnd) -> i32;
    fn IsZoomed(hWnd: Hwnd) -> i32;
    fn MonitorFromWindow(hWnd: Hwnd, dwFlags: u32) -> Hwnd;
    fn GetMonitorInfoW(hMonitor: Hwnd, lpmi: *mut MonitorInfo) -> i32;
    fn SystemParametersInfoW(uiAction: u32, uiParam: u32, pvParam: *mut c_void, fWinIni: u32) -> i32;
}

static FOREGROUND_CHANGED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn on_foreground(_hook: Hook, _event: u32, _hwnd: Hwnd, _object: i32, _child: i32, _thread: u32, _time: u32) {
    FOREGROUND_CHANGED.store(true, Ordering::Relaxed);
}

/// Result of one resident session.
#[derive(Debug, Default)]
pub struct SessionReport {
    /// Changes made by the final cleanup pass.
    pub cleanup_steps: Vec<String>,
    pub cleanup_bytes: u64,
    pub cleanup_items: u64,
    /// True when Windows mouse acceleration was on and was turned off for the
    /// session (then restored on exit).
    pub pointer_off: bool,
}

/// Mouse acceleration off for the play session: saves the current thresholds
/// and sets them to zero in memory only (no registry write, so nothing sticks
/// even if Miden is killed), then puts the old values back on drop.
struct RawPointer([i32; 3]);

impl RawPointer {
    fn off() -> Option<Self> {
        let mut current = [0i32; 3];
        if unsafe { SystemParametersInfoW(SPI_GETMOUSE, 0, current.as_mut_ptr().cast(), 0) } == 0 {
            return None;
        }
        if current == [0, 0, 0] {
            return None;
        }
        let off = [0i32; 3];
        if unsafe { SystemParametersInfoW(SPI_SETMOUSE, 0, off.as_ptr() as *mut c_void, 0) } == 0 {
            return None;
        }
        Some(Self(current))
    }
}

impl Drop for RawPointer {
    fn drop(&mut self) {
        unsafe {
            SystemParametersInfoW(SPI_SETMOUSE, 0, self.0.as_mut_ptr().cast(), 0);
        }
    }
}

/// Miden itself stays at the bottom of the scheduler while it watches: Idle
/// priority, Efficiency Mode on and the lowest memory priority, so it never
/// takes CPU time, cache or pages from the game. Restored before cleanup.
fn self_low_footprint(on: bool) {
    unsafe {
        let me = win::GetCurrentProcess();
        win::SetPriorityClass(me, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
        let mut state = win::PowerThrottlingState { version: 1, control_mask: 1, state_mask: if on { 1 } else { 0 } };
        win::SetProcessInformation(me, PROCESS_POWER_THROTTLING, &mut state as *mut win::PowerThrottlingState as *mut c_void, std::mem::size_of::<win::PowerThrottlingState>() as u32);
        let memory: u32 = if on { 1 } else { 5 };
        win::SetProcessInformation(me, PROCESS_MEMORY_PRIORITY, &memory as *const u32 as *mut c_void, 4);
    }
}

fn roblox_pids() -> Vec<u32> {
    win::processes_named("RobloxPlayerBeta.exe")
}

/// Share the live Roblox process list with the overlay thread.
fn publish_pids(shared: &Arc<Mutex<Vec<u32>>>, pids: &[u32]) {
    if let Ok(mut guard) = shared.lock() {
        if guard.as_slice() != pids {
            *guard = pids.to_vec();
        }
    }
}

fn foreground_pid() -> u32 {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return 0;
        }
        let mut pid = 0u32;
        win::GetWindowThreadProcessId(hwnd, &mut pid);
        pid
    }
}

/// True only when Roblox owns the foreground and its window covers almost the
/// whole monitor (it is in a game). The Roblox home menu is a smaller window,
/// so it idles like a background process and gives the PC back its resources.
fn in_fullscreen_game(pids: &[u32]) -> bool {
    if !pids.contains(&foreground_pid()) {
        return false;
    }
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return false;
        }
        if IsZoomed(hwnd) != 0 {
            return true;
        }
        let mut wr = Rect::default();
        if GetWindowRect(hwnd, &mut wr) == 0 {
            return false;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() {
            return false;
        }
        let mut info: MonitorInfo = std::mem::zeroed();
        info.cb_size = std::mem::size_of::<MonitorInfo>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        let mw = (info.monitor.right - info.monitor.left) as i64;
        let mh = (info.monitor.bottom - info.monitor.top) as i64;
        let ww = (wr.right - wr.left) as i64;
        let wh = (wr.bottom - wr.top) as i64;
        ww > 0 && wh > 0 && mw > 0 && mh > 0 && ww * wh * 100 >= mw * mh * FULLSCREEN_PERCENT
    }
}

/// Let the system deliver pending WinEvent callbacks. The hook procedure runs
/// inside PeekMessage, so one call drains every queued foreground event.
fn drain_messages() {
    unsafe {
        let mut msg: Msg = std::mem::zeroed();
        while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {}
    }
}

struct Tracked {
    pid: u32,
    handle: Handle,
}

impl Tracked {
    fn open(pid: u32) -> Option<Self> {
        let handle = unsafe { win::OpenProcess(SYNCHRONIZE | win::PROCESS_SET_INFORMATION, 0, pid) };
        if handle.is_null() {
            None
        } else {
            Some(Self { pid, handle })
        }
    }

    /// Active: Above Normal, no power throttling, normal memory priority.
    /// Idle (menu, unfocused or minimized): Idle priority, Efficiency Mode,
    /// the lowest memory priority and a trimmed working set. Both keep every
    /// thread able to run for network I/O.
    fn set_profile(&self, active: bool) {
        unsafe {
            let class = if active { win::ABOVE_NORMAL_PRIORITY_CLASS } else { IDLE_PRIORITY_CLASS };
            win::SetPriorityClass(self.handle, class);
            let mut state = win::PowerThrottlingState { version: 1, control_mask: 1, state_mask: if active { 0 } else { 1 } };
            win::SetProcessInformation(self.handle, PROCESS_POWER_THROTTLING, &mut state as *mut win::PowerThrottlingState as *mut c_void, std::mem::size_of::<win::PowerThrottlingState>() as u32);
            let memory = if active { MEMORY_PRIORITY_NORMAL } else { MEMORY_PRIORITY_VERY_LOW };
            win::SetProcessInformation(self.handle, PROCESS_MEMORY_PRIORITY, &memory as *const u32 as *mut c_void, 4);
            if !active {
                trim(&self.handle);
            }
        }
    }
}

/// Trim a process working set: the OS keeps only the pages in use and loads
/// the rest back from disk when the game comes to the front again.
fn trim(handle: &Handle) {
    unsafe {
        win::SetProcessWorkingSetSize(*handle, usize::MAX, usize::MAX);
    }
}

fn sync_tracked(tracked: &mut Vec<Tracked>, pids: &[u32], active: bool) {
    let mut index = 0;
    while index < tracked.len() {
        if pids.contains(&tracked[index].pid) {
            index += 1;
        } else {
            unsafe {
                win::CloseHandle(tracked[index].handle);
            }
            tracked.remove(index);
        }
    }
    for &pid in pids {
        if tracked.iter().any(|t| t.pid == pid) {
            continue;
        }
        if let Some(t) = Tracked::open(pid) {
            t.set_profile(active);
            tracked.push(t);
        }
    }
}

/// Stay resident until every Roblox player process exits, then clean up.
/// `backup` is the cursor backup folder; `full_cleanup` runs the full
/// optimize pass after the cleanup (needs administrator rights; pass
/// `win::is_elevated()` when the caller may run unelevated). With `overlay`
/// the Performance stats overlay shows over the Roblox window for the whole session.
pub fn watch(backup: Option<&Path>, full_cleanup: bool, overlay: bool) -> SessionReport {
    FOREGROUND_CHANGED.store(false, Ordering::Relaxed);
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            ptr::null_mut(),
            Some(on_foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };

    let pointer = RawPointer::off();
    self_low_footprint(true);
    let shared_pids: Arc<Mutex<Vec<u32>>> = Arc::new(Mutex::new(Vec::new()));
    let overlay = if overlay { crate::overlay::spawn(Arc::clone(&shared_pids)) } else { None };
    let mut job = KillJob::new();
    let mut tracked: Vec<Tracked> = Vec::new();
    let mut active = true;
    let mut seen_foreground = false;
    let mut idle_wakes = 0u32;

    // Wait for the first Roblox process (up to 20 s) and boost it at once.
    let appear_deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let pids = roblox_pids();
        if !pids.is_empty() {
            publish_pids(&shared_pids, &pids);
            assign_job(&mut job, &pids);
            sync_tracked(&mut tracked, &pids, active);
            break;
        }
        if Instant::now() >= appear_deadline {
            break;
        }
        unsafe {
            MsgWaitForMultipleObjectsEx(0, ptr::null(), 15, QS_ALLINPUT, 0);
        }
        drain_messages();
    }

    if !tracked.is_empty() || !roblox_pids().is_empty() {
        loop {
            if FOREGROUND_CHANGED.swap(false, Ordering::Relaxed) {
                let pids = roblox_pids();
                if pids.is_empty() {
                    break;
                }
                publish_pids(&shared_pids, &pids);
                assign_job(&mut job, &pids);
                let focused = pids.contains(&foreground_pid());
                if focused {
                    seen_foreground = true;
                }
                // In game (fullscreen and focused) gets the full budget. The
                // menu, background and minimized windows idle at once.
                let want = if seen_foreground { in_fullscreen_game(&pids) } else { true };
                if want != active {
                    active = want;
                    idle_wakes = 0;
                    for t in &tracked {
                        t.set_profile(active);
                    }
                }
                sync_tracked(&mut tracked, &pids, active);
            }

            if tracked.is_empty() {
                let pids = roblox_pids();
                if pids.is_empty() {
                    break;
                }
                publish_pids(&shared_pids, &pids);
                assign_job(&mut job, &pids);
                sync_tracked(&mut tracked, &pids, active);
                if tracked.is_empty() {
                    // Processes exist but cannot be opened; poll softly.
                    unsafe {
                        MsgWaitForMultipleObjectsEx(0, ptr::null(), 250, QS_ALLINPUT, 0);
                    }
                    continue;
                }
            }

            let handles: Vec<Handle> = tracked.iter().map(|t| t.handle).collect();
            let result = unsafe { MsgWaitForMultipleObjectsEx(handles.len() as u32, handles.as_ptr(), SAFETY_WAKE_MS, QS_ALLINPUT, 0) };
            if result == WAIT_TIMEOUT {
                // Safety check only: pick up newly started player processes
                // and stop when none remain. Profiles already set are left
                // alone, so focus changes stay event-driven. While idle, keep
                // the working sets trimmed and Miden's own pages at a minimum.
                let pids = roblox_pids();
                if pids.is_empty() {
                    break;
                }
                publish_pids(&shared_pids, &pids);
                assign_job(&mut job, &pids);
                if seen_foreground {
                    let want = in_fullscreen_game(&pids);
                    if want != active {
                        active = want;
                        idle_wakes = 0;
                        for t in &tracked {
                            t.set_profile(active);
                        }
                    }
                }
                sync_tracked(&mut tracked, &pids, active);
                if !active {
                    idle_wakes += 1;
                    if idle_wakes % 5 == 0 {
                        for t in &tracked {
                            trim(&t.handle);
                        }
                        win::trim_working_set();
                    }
                }
            } else if result >= WAIT_OBJECT_0 && ((result - WAIT_OBJECT_0) as usize) < handles.len() {
                let index = (result - WAIT_OBJECT_0) as usize;
                unsafe {
                    win::CloseHandle(tracked[index].handle);
                }
                tracked.remove(index);
                let pids = roblox_pids();
                if pids.is_empty() {
                    break;
                }
                publish_pids(&shared_pids, &pids);
                assign_job(&mut job, &pids);
                sync_tracked(&mut tracked, &pids, active);
            }
            // Messages (including WinEvent callbacks) are delivered here; a
            // wakeup without handles means the queue has messages to pump.
            drain_messages();
        }
    }

    if !hook.is_null() {
        unsafe {
            UnhookWinEvent(hook);
        }
    }
    // The overlay closes before cleanup, so it never lingers over the desktop.
    if let Some(handle) = overlay {
        handle.stop();
    }
    for t in tracked.drain(..) {
        unsafe {
            win::CloseHandle(t.handle);
        }
    }

    // The game is gone: put the pointer settings back, erase every trace it
    // left, verify the install one last time (full pass only), then return so
    // the caller can exit.
    let pointer_off = pointer.is_some();
    drop(pointer);
    self_low_footprint(false);
    let report = crate::ops::after_play(backup, full_cleanup);
    SessionReport { cleanup_steps: report.steps, cleanup_bytes: report.removed_bytes, cleanup_items: report.removed_items, pointer_off }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kill_job_ends_assigned_process_when_dropped() {
        let mut job = KillJob::new().expect("create job object");
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >nul"])
            .spawn()
            .expect("spawn helper process");
        job.assign(child.id());
        drop(job);
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut ended = false;
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                ended = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        if !ended {
            let _ = child.kill();
            let _ = child.wait();
        }
        assert!(ended, "the job object must end the process when its handle closes");
    }
}
