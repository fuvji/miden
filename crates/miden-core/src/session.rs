//! Resident game session: Miden stays hidden in the background while Roblox
//! runs. Every Roblox player process gets Above Normal priority, power
//! throttling off and normal memory priority for the whole session. Mouse
//! acceleration is turned off for the session (in memory only) and restored on
//! exit. When the last Roblox player process exits, Miden erases Roblox's logs,
//! caches and traces and ends itself.

#![cfg(windows)]

use crate::win;
use std::collections::HashSet;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Handle = *mut c_void;

const PROCESS_MEMORY_PRIORITY: u32 = 0;
const MEMORY_PRIORITY_NORMAL: u32 = 5;
const SYNCHRONIZE: u32 = 0x0010_0000;
const PROCESS_POWER_THROTTLING: u32 = 4;
const WAIT_TIMEOUT: u32 = 0x0000_0102;
/// Safety wakeup: process exits wake the loop at once, and this picks up any
/// newly started player process or missed exit.
const POLL_MS: u32 = 2_000;
const SPI_GETMOUSE: u32 = 0x0003;
const SPI_SETMOUSE: u32 = 0x0004;

#[link(name = "kernel32")]
extern "system" {
    fn CreateJobObjectW(lpJobAttributes: *mut c_void, lpName: *const u16) -> Handle;
    fn SetInformationJobObject(
        hJob: Handle,
        infoClass: u32,
        info: *const c_void,
        length: u32,
    ) -> i32;
    fn AssignProcessToJobObject(hJob: Handle, hProcess: Handle) -> i32;
    fn WaitForMultipleObjects(
        nCount: u32,
        lpHandles: *const Handle,
        bWaitAll: i32,
        dwMilliseconds: u32,
    ) -> u32;
}

#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(
        uiAction: u32,
        uiParam: u32,
        pvParam: *mut c_void,
        fWinIni: u32,
    ) -> i32;
}

const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
const JOB_OBJECT_LIMIT_BREAKAWAY_OK: u32 = 0x0000_0800;
const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: u32 = 9;

/// One long-lived kill job shared by every launch of this Miden process.
static SHARED_JOB: Mutex<Option<KillJob>> = Mutex::new(None);

/// Put a freshly created suspended Roblox process into the kill job before
/// it runs its first instruction. Called by `win::launch_player`.
pub fn assign_new_launch(pid: u32) {
    if pid == 0 {
        return;
    }
    if let Ok(mut slot) = SHARED_JOB.lock() {
        if slot.is_none() {
            *slot = KillJob::new();
        }
        if let Some(job) = slot.as_mut() {
            job.assign(pid);
        }
    }
}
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
            // BREAKAWAY_OK lets NVIDIA, Game Bar and other capture overlays
            // start their own helper processes. Roblox itself never breaks away.
            info.basic.limit_flags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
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
            Some(Self {
                handle,
                assigned: HashSet::new(),
            })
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
            self.assigned
                .retain(|p| !win::processes_named("RobloxPlayerBeta.exe").contains(p));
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
    let mut slot = SHARED_JOB.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_none() {
        *slot = KillJob::new();
    }
    if let Some(j) = slot.as_mut() {
        for &pid in pids {
            j.assign(pid);
        }
    }
}

/// Make the Roblox game window visible and ownerless so capture overlays
/// (NVIDIA, Game Bar) detect the game. Roblox creates its main window a
/// moment after start, so this retries for up to `wait_ms`.
pub fn reveal_roblox_window(pid: u32, wait_ms: u32) {
    win::reveal_game_window(pid, wait_ms);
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

struct Tracked {
    pid: u32,
    handle: Handle,
}

impl Tracked {
    fn open(pid: u32) -> Option<Self> {
        let handle =
            unsafe { win::OpenProcess(SYNCHRONIZE | win::PROCESS_SET_INFORMATION, 0, pid) };
        if handle.is_null() {
            None
        } else {
            Some(Self { pid, handle })
        }
    }

    /// Above Normal priority, power throttling off, normal memory priority.
    fn boost(&self) {
        unsafe {
            win::SetPriorityClass(self.handle, win::ABOVE_NORMAL_PRIORITY_CLASS);
            let mut state = win::PowerThrottlingState {
                version: 1,
                control_mask: 1,
                state_mask: 0,
            };
            win::SetProcessInformation(
                self.handle,
                PROCESS_POWER_THROTTLING,
                &mut state as *mut win::PowerThrottlingState as *mut c_void,
                std::mem::size_of::<win::PowerThrottlingState>() as u32,
            );
            let memory = MEMORY_PRIORITY_NORMAL;
            win::SetProcessInformation(
                self.handle,
                PROCESS_MEMORY_PRIORITY,
                &memory as *const u32 as *mut c_void,
                4,
            );
        }
    }
}

fn sync_tracked(tracked: &mut Vec<Tracked>, pids: &[u32]) {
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
            t.boost();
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
    let pointer = RawPointer::off();
    let shared_pids: Arc<Mutex<Vec<u32>>> = Arc::new(Mutex::new(Vec::new()));
    let overlay = if overlay {
        crate::overlay::spawn(Arc::clone(&shared_pids))
    } else {
        None
    };
    let mut job = KillJob::new();
    let mut tracked: Vec<Tracked> = Vec::new();

    // Wait for the first Roblox process (up to 20 s) and boost it at once.
    let appear_deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let pids = roblox_pids();
        if !pids.is_empty() {
            publish_pids(&shared_pids, &pids);
            assign_job(&mut job, &pids);
            sync_tracked(&mut tracked, &pids);
            // Show the game window as a normal top-level window so NVIDIA
            // and Game Bar can detect the game. Roblox creates its window a
            // moment after start, so this retries for up to 6 s.
            if let Some(&pid) = pids.first() {
                reveal_roblox_window(pid, 6_000);
            }
            break;
        }
        if Instant::now() >= appear_deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    if !tracked.is_empty() || !roblox_pids().is_empty() {
        loop {
            if tracked.is_empty() {
                let pids = roblox_pids();
                if pids.is_empty() {
                    break;
                }
                publish_pids(&shared_pids, &pids);
                assign_job(&mut job, &pids);
                sync_tracked(&mut tracked, &pids);
                if tracked.is_empty() {
                    // Processes exist but cannot be opened; poll softly.
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
            }

            // WaitForMultipleObjects takes at most 64 handles; extra tracked
            // processes are still checked on every poll.
            let handles: Vec<Handle> = tracked.iter().take(63).map(|t| t.handle).collect();
            let result = unsafe {
                WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, POLL_MS)
            };
            if result == WAIT_TIMEOUT {
                // Pick up newly started player processes and stop when none remain.
                let pids = roblox_pids();
                if pids.is_empty() {
                    break;
                }

                publish_pids(&shared_pids, &pids);
                assign_job(&mut job, &pids);
                sync_tracked(&mut tracked, &pids);
                // Roblox can reset its own priority while it initializes, so
                // keep every tracked process on the session profile.
                for t in &tracked {
                    t.boost();
                }
            } else if (result as usize) < handles.len() {
                let index = result as usize;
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
                sync_tracked(&mut tracked, &pids);
            } else {
                // WAIT_FAILED or an unexpected return: refresh the list and
                // pause briefly so the loop can never spin at full CPU.
                let pids = roblox_pids();
                if pids.is_empty() {
                    break;
                }
                publish_pids(&shared_pids, &pids);
                assign_job(&mut job, &pids);
                sync_tracked(&mut tracked, &pids);
                for t in &tracked {
                    t.boost();
                }
                std::thread::sleep(Duration::from_millis(250));
            }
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
    let report = crate::ops::after_play(backup, full_cleanup);
    SessionReport {
        cleanup_steps: report.steps,
        cleanup_bytes: report.removed_bytes,
        cleanup_items: report.removed_items,
        pointer_off,
    }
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
        assert!(
            ended,
            "the job object must end the process when its handle closes"
        );
    }
}
