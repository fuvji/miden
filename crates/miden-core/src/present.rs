//! Frame rate measured from outside: ETW present events.
//!
//! The primary source is the `Microsoft-Windows-DXGI` `Present_Start` event
//! (id 42, task 9, opcode 1), written by the runtime for every present call an
//! application makes. It is one event per frame for composed, flip-model and
//! independent-flip presents alike, and it is the per-frame source PresentMon
//! uses. DxgKrnl history events (`PresentHistoryDetailed_Start` 215,
//! `Present_Info` 184, `PresentHistory_Info` 172) are only the fallback when
//! DXGI cannot be enabled: on Windows 11 22H2 a flip-model game in independent
//! flip only writes DxgKrnl history events when DWM composes a frame, so they
//! can read about 1 Hz while the game renders 700 FPS.
//!
//! Miden enables only the present event ids with a kernel-side filter, records
//! the kernel timestamp of every present of the Roblox processes, and keeps
//! every process and event kind separate. Nothing is injected and nothing is
//! hooked.
//!
//! ETW buffers are flushed every 100 ms and the frame times come from the
//! kernel's performance counter, so a batched trace can never turn into a
//! burst of frames or a blank reading. A real-time trace needs administrator
//! rights (Miden.exe requires them), so the frame rate works wherever the
//! overlay is allowed to show.
//!
//! Before a new trace starts, any `MidenFrames-*` session owned by a dead
//! process is stopped, so force-killed runs cannot pile up orphaned sessions
//! until Windows refuses new traces. When DXGI is enabled but produces no
//! frames for a game, the overlay restarts the trace with DxgKrnl first.

/// Live frame readings from the present trace.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameRates {
    /// Frames per second over the last second.
    pub fps: Option<f64>,
    /// True 1% low: frames per second from the slowest 1% frame times.
    pub low: Option<f64>,
}

/// Frame rate and 1% low from per-frame intervals in milliseconds (oldest
/// first, newest last).
///
/// * FPS is measured over the last second of frames: every frame interval
///   counts once, so a batched ETW flush changes nothing.
/// * 1% low is the average of the slowest 1% of the given intervals (at least
///   the single slowest frame), converted back to frames per second. The live
///   watch passes its last 10 seconds of frames. The slowest frames are
///   selected in linear time, so long windows stay cheap.
pub fn frame_stats(intervals_ms: &[f64]) -> FrameRates {
    let mut valid: Vec<f64> = intervals_ms
        .iter()
        .copied()
        .filter(|ms| ms.is_finite() && *ms > 0.0)
        .collect();
    if valid.is_empty() {
        return FrameRates::default();
    }
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for &ms in valid.iter().rev() {
        sum += ms;
        count += 1;
        if sum >= 1000.0 {
            break;
        }
    }
    let fps = (sum > 0.0).then_some(count as f64 * 1000.0 / sum);

    let n = valid.len();
    let slow_count = (n / 100).max(1);
    let cutoff = n - slow_count;
    if cutoff > 0 {
        valid.select_nth_unstable_by(cutoff, |a, b| {
            a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    let slow_avg = valid[cutoff..].iter().sum::<f64>() / slow_count as f64;
    let low = (slow_avg > 0.0).then_some(1000.0 / slow_avg);
    FrameRates { fps, low }
}

#[cfg(windows)]
pub use imp::{cleanup_stale_sessions, PresentWatch};

/// Other systems have no DXGI present events: the watch never starts there.
#[cfg(not(windows))]
pub struct PresentWatch;

#[cfg(not(windows))]
impl PresentWatch {
    pub fn start() -> Result<Self, String> {
        Err("Frame rate is read on Windows only.".to_owned())
    }

    pub fn start_fallback() -> Result<Self, String> {
        Self::start()
    }

    pub fn uses_fallback(&self) -> bool {
        false
    }

    pub fn set_pids(&self, _pids: &[u32]) {}

    pub fn sample(&self) -> FrameRates {
        FrameRates::default()
    }

    pub fn clear(&self) {}

    pub fn is_alive(&self) -> bool {
        false
    }

    pub fn stop(self) {}
}

#[cfg(not(windows))]
pub fn cleanup_stale_sessions() -> usize {
    0
}

#[cfg(windows)]
mod imp {
    use super::FrameRates;
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    const ERROR_SUCCESS: u32 = 0;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const ERROR_MORE_DATA: u32 = 234;
    const SESSION_PREFIX: &str = "MidenFrames-";
    const MAX_SESSION_NAME: usize = 1024;
    const MAX_LOGFILE_PATH: usize = 1024;
    const MAX_QUERY_SESSIONS: usize = 1024;
    const WNODE_FLAG_TRACED_GUID: u32 = 0x0002_0000;
    const EVENT_TRACE_REAL_TIME_MODE: u32 = 0x0000_0100;
    const EVENT_TRACE_CONTROL_STOP: u32 = 1;
    const EVENT_TRACE_CONTROL_FLUSH: u32 = 3;
    const EVENT_CONTROL_CODE_ENABLE_PROVIDER: u32 = 1;
    const TRACE_LEVEL_INFORMATION: u8 = 4;
    const PROCESS_TRACE_MODE_REAL_TIME: u32 = 0x0000_0100;
    const PROCESS_TRACE_MODE_EVENT_RECORD: u32 = 0x1000_0000;
    const PROCESS_TRACE_MODE_RAW_TIMESTAMP: u32 = 0x0000_1000;
    const INVALID_HANDLE: u64 = u64::MAX;
    /// `EVENT_TRACE_USE_MS_FLUSH_TIMER` (ntwmi.h): FlushTimer is in milliseconds.
    const EVENT_TRACE_USE_MS_FLUSH_TIMER: u32 = 0x0000_0010;
    /// Flush every 100 ms at most; `sample` also calls ControlTrace(FLUSH) so
    /// events arrive every tick instead of in one-second batches.
    const FLUSH_MS: u32 = 100;
    /// `EVENT_FILTER_TYPE_EVENT_ID` (evntrace.h).
    const EVENT_FILTER_TYPE_EVENT_ID: u32 = 0x8000_0200;
    /// DxgKrnl (Windows 11) and DXGI (Windows 10) providers and events.
    const DXGK: Guid = Guid {
        data1: 0x802E_C45A,
        data2: 0x1E99,
        data3: 0x4B83,
        data4: [0x99, 0x20, 0x87, 0xC9, 0x82, 0x77, 0xBA, 0x9D],
    };
    const DXGI: Guid = Guid {
        data1: 0xCA11_C036,
        data2: 0x0102,
        data3: 0x4A2D,
        data4: [0xA6, 0xAD, 0xF0, 0x3C, 0xFE, 0xD5, 0xD3, 0xC9],
    };
    /// DxgKrnl fallback events: `PresentHistoryDetailed_Start` (215),
    /// `Present_Info` (184) and `PresentHistory_Info` (172). They only carry
    /// every frame on builds without the DXGI present events.
    const DXGK_PRESENT_INFO_EVENT: u16 = 184;
    const DXGK_PRESENT_HISTORY_INFO_EVENT: u16 = 172;
    const DXGK_PRESENT_HISTORY_EVENT: u16 = 215;
    /// DxgKrnl `Present` keyword (0x0800_0000): only kernel present events,
    /// none of the high-volume GPU work events.
    const DXGK_PRESENT_KEYWORD: u64 = 0x0800_0000;
    /// DXGI `Present_Start` (event 42, task 9, opcode 1): one per present call.
    const DXGI_PRESENT_START_EVENT: u16 = 42;
    /// DXGI `Analytic | Events` keywords.
    const DXGI_PRESENT_KEYWORD: u64 = 0x8000_0000_0000_0002;
    /// The live overlay keeps the last 10 seconds of frames for FPS and the
    /// 1% low (with a hard frame cap so extreme frame rates stay bounded).
    const HISTORY_MS: f64 = 10_000.0;
    const LIVE_HISTORY_CAP: usize = 20_000;
    /// Seconds after the last present before a process is treated as quiet.
    const QUIET_SECONDS: f64 = 3.0;
    static SESSIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    #[repr(C)]
    #[derive(Clone, Copy, Default, PartialEq, Eq)]
    pub(super) struct Guid {
        pub data1: u32,
        pub data2: u16,
        pub data3: u16,
        pub data4: [u8; 8],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct WnodeHeader {
        buffer_size: u32,
        provider_id: u32,
        historical_context: u64,
        time_stamp: i64,
        guid: Guid,
        client_context: u32,
        flags: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventTraceProperties {
        wnode: WnodeHeader,
        buffer_size: u32,
        minimum_buffers: u32,
        maximum_buffers: u32,
        maximum_file_size: u32,
        log_file_mode: u32,
        flush_timer: u32,
        enable_flags: u32,
        anonymous: i32,
        number_of_buffers: u32,
        free_buffers: u32,
        events_lost: u32,
        buffers_written: u32,
        log_buffers_lost: u32,
        real_time_buffers_lost: u32,
        logger_thread_id: usize,
        log_file_name_offset: u32,
        logger_name_offset: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventDescriptor {
        id: u16,
        version: u8,
        channel: u8,
        level: u8,
        opcode: u8,
        task: u16,
        keyword: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventHeader {
        size: u16,
        header_type: u16,
        flags: u16,
        event_property: u16,
        thread_id: u32,
        process_id: u32,
        time_stamp: i64,
        provider_id: Guid,
        event_descriptor: EventDescriptor,
        processor_time: u64,
        activity_id: Guid,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EventRecord {
        event_header: EventHeader,
        buffer_context: u32,
        extended_data_count: u16,
        user_data_length: u16,
        extended_data: *mut c_void,
        user_data: *mut c_void,
        user_context: *mut c_void,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventTraceHeader {
        size: u16,
        field_type_flags: u16,
        version: u32,
        thread_id: u32,
        process_id: u32,
        time_stamp: i64,
        guid: Guid,
        processor_time: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventTrace {
        header: EventTraceHeader,
        instance_id: u32,
        parent_instance_id: u32,
        parent_guid: Guid,
        mof_data: *mut c_void,
        mof_length: u32,
        anonymous: u32,
    }

    /// `TIME_ZONE_INFORMATION`: 172 bytes, 4-byte aligned.
    #[repr(C, align(4))]
    #[derive(Clone, Copy)]
    struct TimeZoneInformation {
        bytes: [u8; 172],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct TraceLogfileHeader {
        buffer_size: u32,
        version: u32,
        provider_version: u32,
        number_of_processors: u32,
        end_time: i64,
        timer_resolution: u32,
        maximum_file_size: u32,
        log_file_mode: u32,
        buffers_written: u32,
        instance_guid: Guid,
        logger_name: *mut u16,
        log_file_name: *mut u16,
        time_zone: TimeZoneInformation,
        boot_time: i64,
        perf_freq: i64,
        start_time: i64,
        reserved_flags: u32,
        buffers_lost: u32,
    }

    /// `EVENT_FILTER_DESCRIPTOR`: points at one event-id filter.
    #[repr(C)]
    struct EventFilterDescriptor {
        ptr: u64,
        size: u32,
        kind: u32,
    }

    /// `EVENT_FILTER_EVENT_ID`: FilterIn = TRUE, then the wanted event ids.
    #[repr(C)]
    struct EventFilterEventId {
        filter_in: u8,
        reserved: u8,
        count: u16,
        events: [u16; 3],
    }

    /// `ENABLE_TRACE_PARAMETERS` version 2: an event-id filter bound to the
    /// session GUID. Only the one present event reaches the trace.
    #[repr(C)]
    struct EnableTraceParameters {
        version: u32,
        enable_property: u32,
        control_flags: u32,
        source_id: Guid,
        enable_filter_desc: *mut EventFilterDescriptor,
        filter_desc_count: u32,
    }

    #[repr(C)]
    struct OsVersionInfoW {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform_id: u32,
        csd: [u16; 128],
    }

    type EventRecordCallback = unsafe extern "system" fn(*mut EventRecord);

    #[repr(C)]
    struct EventTraceLogfileW {
        log_file_name: *mut u16,
        logger_name: *mut u16,
        current_time: i64,
        buffers_read: u32,
        process_trace_mode: u32,
        current_event: EventTrace,
        logfile_header: TraceLogfileHeader,
        buffer_callback: *mut c_void,
        buffer_size: u32,
        filled: u32,
        events_lost: u32,
        event_record_callback: Option<EventRecordCallback>,
        is_kernel_trace: u32,
        context: *mut c_void,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn StartTraceW(
            trace: *mut u64,
            name: *const u16,
            properties: *mut EventTraceProperties,
        ) -> u32;
        fn QueryAllTracesW(
            properties: *const *mut EventTraceProperties,
            property_array_size: u32,
            property_array_instances: *mut u32,
        ) -> u32;
        fn ControlTraceW(
            trace: u64,
            name: *const u16,
            properties: *mut EventTraceProperties,
            control: u32,
        ) -> u32;
        fn EnableTraceEx2(
            trace: u64,
            provider: *const Guid,
            control: u32,
            level: u8,
            match_any: u64,
            match_all: u64,
            timeout: u32,
            params: *const c_void,
        ) -> u32;
        fn OpenTraceW(logfile: *mut EventTraceLogfileW) -> u64;
        fn ProcessTrace(
            handles: *const u64,
            count: u32,
            start: *const c_void,
            end: *const c_void,
        ) -> u32;
        fn CloseTrace(trace: u64) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn QueryPerformanceCounter(value: *mut i64) -> i32;
        fn QueryPerformanceFrequency(value: *mut i64) -> i32;
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfoW) -> i32;
    }

    pub(super) fn windows_build() -> u32 {
        let mut info: OsVersionInfoW = unsafe { std::mem::zeroed() };
        info.size = std::mem::size_of::<OsVersionInfoW>() as u32;
        // SAFETY: RtlGetVersion fills the caller block and never fails on Windows.
        unsafe {
            RtlGetVersion(&mut info);
        }
        info.build
    }

    fn qpc_frequency() -> f64 {
        static FREQ: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
        *FREQ.get_or_init(|| {
            let mut freq = 10_000_000i64;
            unsafe {
                QueryPerformanceFrequency(&mut freq);
            }
            if freq > 0 {
                freq as f64
            } else {
                10_000_000.0
            }
        })
    }

    fn qpc_now() -> i64 {
        let mut now = 0i64;
        unsafe {
            QueryPerformanceCounter(&mut now);
        }
        now
    }

    struct PidLog {
        pid: u32,
        /// 0 = DXGI `Present_Start`, 1 = DxgKrnl present fallback. Only one
        /// provider is enabled per watch, so one frame is never counted twice.
        kind: u8,
        last_ts: i64,
        intervals_ms: VecDeque<f32>,
        /// Sum of the stored intervals, for the live 10-second window trim.
        span_ms: f64,
    }

    struct Shared {
        /// Processes whose presents count: every Roblox player process.
        pids: Mutex<Vec<u32>>,
        /// Fast gate checked on every system-wide present event: when no PID
        /// is tracked (overlay hidden), events leave without taking any lock.
        tracking: AtomicBool,
        logs: Mutex<Vec<PidLog>>,
        freq: f64,
        /// False once the trace reader returned (session stopped or refused).
        alive: AtomicBool,
    }

    impl Shared {
        /// Record one present of `pid` at kernel timestamp `ts` (QPC ticks).
        fn count(&self, pid: u32, kind: u8, ts: i64) {
            if !self.tracking.load(Ordering::Relaxed) {
                return;
            }
            let Ok(pids) = self.pids.lock() else { return };
            if pids.is_empty() || !pids.contains(&pid) {
                return;
            }
            drop(pids);
            let mut logs = match self.logs.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            let idx = match logs.iter().position(|l| l.pid == pid && l.kind == kind) {
                Some(i) => i,
                None => {
                    if logs.len() >= 32 {
                        return;
                    }
                    logs.push(PidLog {
                        pid,
                        kind,
                        last_ts: 0,
                        intervals_ms: VecDeque::with_capacity(256),
                        span_ms: 0.0,
                    });
                    logs.len() - 1
                }
            };
            let log = &mut logs[idx];
            if log.last_ts != 0 && ts > log.last_ts {
                let ms = (ts - log.last_ts) as f64 * 1000.0 / self.freq;
                // Ignore gaps over 5 s (loading screen, tab hidden, sleep) so
                // they never poison FPS or the 1% low.
                if ms >= 0.05 && ms <= 5000.0 {
                    log.intervals_ms.push_back(ms as f32);
                    log.span_ms += ms;
                    while log.intervals_ms.len() > LIVE_HISTORY_CAP
                        || (log.span_ms > HISTORY_MS && log.intervals_ms.len() > 1)
                    {
                        if let Some(old) = log.intervals_ms.pop_front() {
                            log.span_ms -= old as f64;
                        }
                    }
                    if log.span_ms < 0.0 {
                        log.span_ms = 0.0;
                    }
                }
            }
            log.last_ts = ts;
        }

        fn clear(&self) {
            if let Ok(mut logs) = self.logs.lock() {
                logs.clear();
            }
        }
    }

    /// The trace's property block and the session's name behind it.
    struct Properties {
        buffer: Vec<u64>,
    }

    impl Properties {
        fn new(name: &[u16]) -> Self {
            let head = std::mem::size_of::<EventTraceProperties>();
            let bytes = head + name.len() * 2;
            let mut buffer = vec![0u64; bytes.div_ceil(8)];
            let props = buffer.as_mut_ptr().cast::<EventTraceProperties>();
            // SAFETY: the buffer is zeroed, 8-byte aligned and big enough for
            // the property block plus the session name behind it.
            unsafe {
                (*props).wnode.buffer_size = bytes as u32;
                (*props).wnode.flags = WNODE_FLAG_TRACED_GUID;
                // 1: event times are performance counter ticks (fine enough for frames).
                (*props).wnode.client_context = 1;
                (*props).log_file_mode =
                    EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_USE_MS_FLUSH_TIMER;
                (*props).flush_timer = FLUSH_MS;
                // Small buffers keep the trace light: explicit flushes deliver
                // each batch, so the trace never needs a megabyte of buffers.
                (*props).buffer_size = 8;
                (*props).minimum_buffers = 8;
                (*props).maximum_buffers = 32;
                (*props).anonymous = 0;
                (*props).logger_name_offset = head as u32;
                std::ptr::copy_nonoverlapping(
                    name.as_ptr(),
                    (buffer.as_mut_ptr() as *mut u8).add(head) as *mut u16,
                    name.len(),
                );
            }
            Self { buffer }
        }

        fn ptr(&mut self) -> *mut EventTraceProperties {
            self.buffer.as_mut_ptr().cast()
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn stop_session(name: &[u16]) {
        let mut props = Properties::new(name);
        // SAFETY: the name is NUL-terminated and the block is sized for it.
        unsafe {
            ControlTraceW(0, name.as_ptr(), props.ptr(), EVENT_TRACE_CONTROL_STOP);
        }
    }

    /// Owner PID encoded in a frame trace name: `MidenFrames-<pid>-<n>`.
    pub(super) fn session_owner_pid(name: &str) -> Option<u32> {
        name.strip_prefix(SESSION_PREFIX)?
            .split('-')
            .next()?
            .parse::<u32>()
            .ok()
    }

    /// Names of the event tracing sessions this process can see.
    fn running_sessions() -> Vec<String> {
        const HEAD: usize = std::mem::size_of::<EventTraceProperties>();
        const STRIDE: usize = (HEAD + (MAX_SESSION_NAME + MAX_LOGFILE_PATH) * 2 + 7) & !7;
        let mut capacity = 64usize;
        for _ in 0..4 {
            let mut blocks = vec![vec![0u64; STRIDE / 8]; capacity];
            let mut pointers: Vec<*mut EventTraceProperties> = blocks
                .iter_mut()
                .map(|block| {
                    let props = block.as_mut_ptr().cast::<EventTraceProperties>();
                    // SAFETY: every block is zeroed, 8-byte aligned and
                    // STRIDE bytes long; QueryAllTraces only writes inside it.
                    unsafe {
                        (*props).wnode.buffer_size = STRIDE as u32;
                        (*props).logger_name_offset = HEAD as u32;
                        (*props).log_file_name_offset = (HEAD + MAX_SESSION_NAME * 2) as u32;
                    }
                    props
                })
                .collect();
            let mut count = capacity as u32;
            // SAFETY: `pointers` has `capacity` live, initialized property
            // blocks of STRIDE bytes each; QueryAllTracesW fills up to that.
            let status =
                unsafe { QueryAllTracesW(pointers.as_mut_ptr(), capacity as u32, &mut count) };
            if status == ERROR_SUCCESS || status == ERROR_MORE_DATA {
                let returned = (count as usize).min(capacity);
                let mut names = Vec::with_capacity(returned);
                for block in blocks.iter().take(returned) {
                    let base = block.as_ptr().cast::<u8>();
                    // SAFETY: the block was filled by QueryAllTracesW and is
                    // at least HEAD bytes plus the name buffers.
                    let offset =
                        unsafe { (*(base as *const EventTraceProperties)).logger_name_offset }
                            as usize;
                    if offset < HEAD || offset + 2 > STRIDE {
                        continue;
                    }
                    let start = unsafe { base.add(offset) } as *const u16;
                    let max_chars = (STRIDE - offset) / 2;
                    let mut len = 0usize;
                    // SAFETY: start is inside the block and NUL-terminated
                    // at worst at max_chars.
                    while len < max_chars && unsafe { *start.add(len) } != 0 {
                        len += 1;
                    }
                    if len > 0 {
                        // SAFETY: `len` valid UTF-16 code units were scanned.
                        let slice = unsafe { std::slice::from_raw_parts(start, len) };
                        names.push(String::from_utf16_lossy(slice));
                    }
                }
                return names;
            }
            if status == ERROR_INSUFFICIENT_BUFFER {
                let next = ((count as usize) * 2)
                    .max(capacity * 2)
                    .min(MAX_QUERY_SESSIONS);
                if next <= capacity {
                    return Vec::new();
                }
                capacity = next;
                continue;
            }
            return Vec::new();
        }
        Vec::new()
    }

    /// Stop `MidenFrames-*` sessions whose owning Miden process is gone. A
    /// force-killed Miden leaves its real-time ETW session behind; without
    /// this cleanup the sessions pile up until Windows refuses new traces and
    /// Performance stats stay blank. Sessions of other live Miden processes
    /// are kept untouched. With `stop_current_pid`, sessions owned by this
    /// process are also stopped: before a new watch starts, this process has
    /// no live watch, so any `MidenFrames-<me>-*` session is a failed leftover.
    fn cleanup_sessions(stop_current_pid: bool) -> usize {
        let names = running_sessions();
        if names.is_empty() {
            return 0;
        }
        let live = crate::win::processes_named("Miden.exe");
        let me = std::process::id();
        let mut stopped = 0usize;
        for name in names {
            if !name.starts_with(SESSION_PREFIX) {
                continue;
            }
            let Some(pid) = session_owner_pid(&name) else {
                continue;
            };
            if live.contains(&pid) && !(stop_current_pid && pid == me) {
                continue;
            }
            stop_session(&wide(&name));
            stopped += 1;
        }
        stopped
    }

    /// Stop stale `MidenFrames-*` sessions left by dead Miden processes.
    pub fn cleanup_stale_sessions() -> usize {
        cleanup_sessions(false)
    }

    fn new_guid() -> Guid {
        let n = SESSIONS.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        Guid {
            data1: (std::process::id() << 16) ^ (n as u32) ^ 0x4D49_4445,
            data2: (n >> 16) as u16,
            data3: 0x9E37,
            data4: [0x4D, 0x49, 0x44, 0x45, 0x4E, 0x46, 0x52, 0x4D],
        }
    }

    unsafe extern "system" fn on_event(record: *mut EventRecord) {
        // SAFETY: ETW passes a live record; `user_context` is the `Shared`
        // given to OpenTrace, kept alive until the trace thread has ended.
        let (header, shared) = unsafe {
            let rec = &*record;
            (&rec.event_header, &*rec.user_context.cast::<Shared>())
        };
        let d = &header.event_descriptor;
        // DXGI `Present_Start` is the per-frame runtime event. DxgKrnl
        // present events are only used when DXGI could not be enabled.
        let kind = if header.provider_id == DXGI {
            if d.id == DXGI_PRESENT_START_EVENT && d.task == 9 && d.opcode == 1 {
                Some(0)
            } else {
                None
            }
        } else if header.provider_id == DXGK {
            if (d.id == DXGK_PRESENT_HISTORY_EVENT && d.task == 126 && d.opcode == 1)
                || (d.id == DXGK_PRESENT_INFO_EVENT && d.task == 107 && d.opcode == 0)
                || (d.id == DXGK_PRESENT_HISTORY_INFO_EVENT && d.task == 6 && d.opcode == 0)
            {
                Some(1)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(kind) = kind {
            shared.count(header.process_id, kind, header.time_stamp);
        }
    }

    /// Enable one provider for the wanted present event ids. The kernel-side
    /// event-id filter keeps the trace to those ids only; if Windows refuses
    /// the filter, the keyword match still keeps the volume low and the
    /// callback ignores every other event id.
    fn enable_provider(
        handle: u64,
        provider: &Guid,
        keyword: u64,
        ids: &[u16],
        session_guid: Guid,
    ) -> u32 {
        let mut events = [0u16; 3];
        let count = ids.len().min(events.len());
        events[..count].copy_from_slice(&ids[..count]);
        let mut filter = EventFilterEventId {
            filter_in: 1,
            reserved: 0,
            count: count as u16,
            events,
        };
        let mut desc = EventFilterDescriptor {
            ptr: &mut filter as *mut _ as u64,
            size: (4 + 2 * count) as u32,
            kind: EVENT_FILTER_TYPE_EVENT_ID,
        };
        let params = EnableTraceParameters {
            version: 2,
            enable_property: 0,
            control_flags: 0,
            source_id: session_guid,
            enable_filter_desc: &mut desc,
            filter_desc_count: 1,
        };
        // SAFETY: the handle is the running session; the provider, filter and
        // parameter blocks live for the call.
        let code = unsafe {
            EnableTraceEx2(
                handle,
                provider,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                TRACE_LEVEL_INFORMATION,
                keyword,
                0,
                0,
                &params as *const _ as *const c_void,
            )
        };
        if code == ERROR_SUCCESS {
            return 0;
        }
        unsafe {
            EnableTraceEx2(
                handle,
                provider,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                TRACE_LEVEL_INFORMATION,
                keyword,
                0,
                0,
                std::ptr::null(),
            )
        }
    }

    /// A running trace of the present events.
    pub struct PresentWatch {
        shared: Arc<Shared>,
        session: Vec<u16>,
        handle: u64,
        /// 0 = DXGI `Present_Start`, 1 = DxgKrnl present fallback.
        source: u8,
        last_flush: Mutex<Instant>,
        reader: Option<std::thread::JoinHandle<()>>,
    }

    impl PresentWatch {
        /// Start listening for the live overlay with DXGI first, then DxgKrnl.
        /// The last 10 seconds of frames feed the 1% low. Fails with a readable
        /// reason when Windows refuses the trace or both providers.
        pub fn start() -> Result<Self, String> {
            Self::start_inner(false)
        }

        /// Start with DxgKrnl present events first, then DXGI. Used when DXGI
        /// was enabled but produced no frames for the running game.
        pub fn start_fallback() -> Result<Self, String> {
            Self::start_inner(true)
        }

        /// True when this trace listens to DxgKrnl instead of DXGI.
        pub fn uses_fallback(&self) -> bool {
            self.source == 1
        }

        fn start_inner(fallback_first: bool) -> Result<Self, String> {
            // Reclaim sessions of dead runs and any failed leftover of this
            // process (there is no live watch yet) before asking for a new one.
            let _ = cleanup_sessions(true);
            let name = wide(&format!(
                "{SESSION_PREFIX}{}-{}",
                std::process::id(),
                SESSIONS.fetch_add(1, Ordering::Relaxed)
            ));
            let session_guid = new_guid();
            let mut props_for_start = Properties::new(&name);
            // A real session GUID is needed by the event-id filter (SourceId).
            // SAFETY: the property block is live and aligned.
            unsafe {
                (*props_for_start.ptr()).wnode.guid = session_guid;
            }
            let mut handle = 0u64;
            // SAFETY: the name is NUL-terminated and the block is sized for it.
            let mut started =
                unsafe { StartTraceW(&mut handle, name.as_ptr(), props_for_start.ptr()) };
            if started == ERROR_ALREADY_EXISTS {
                // A session an earlier run left behind under this name.
                stop_session(&name);
                let mut props_for_start = Properties::new(&name);
                // SAFETY: as above.
                unsafe {
                    (*props_for_start.ptr()).wnode.guid = session_guid;
                    started = StartTraceW(&mut handle, name.as_ptr(), props_for_start.ptr());
                }
            }
            if started == ERROR_ACCESS_DENIED {
                return Err("Windows needs administrator rights to read the frame rate.".to_owned());
            }
            if started != ERROR_SUCCESS {
                return Err(format!(
                    "The frame trace could not start (error {started})."
                ));
            }

            let build = windows_build();
            // DXGI `Present_Start` is the true per-frame event, composed and
            // independent flip alike. DxgKrnl present events are the fallback
            // when Windows refuses DXGI, or when DXGI was enabled but produced
            // no frames for this game and the overlay retries with DxgKrnl
            // first. Only one provider is enabled per trace.
            let source: u8;
            if fallback_first {
                let dxgk = enable_provider(
                    handle,
                    &DXGK,
                    DXGK_PRESENT_KEYWORD,
                    &[
                        DXGK_PRESENT_HISTORY_EVENT,
                        DXGK_PRESENT_INFO_EVENT,
                        DXGK_PRESENT_HISTORY_INFO_EVENT,
                    ],
                    session_guid,
                );
                if dxgk == ERROR_SUCCESS {
                    source = 1;
                } else {
                    let dxgi = enable_provider(
                        handle,
                        &DXGI,
                        DXGI_PRESENT_KEYWORD,
                        &[DXGI_PRESENT_START_EVENT],
                        session_guid,
                    );
                    if dxgi != ERROR_SUCCESS {
                        stop_session(&name);
                        return Err(format!("The frame trace could not listen for presents (DXGI error {dxgi}, DxgKrnl error {dxgk}, build {build})."));
                    }
                    source = 0;
                }
            } else {
                let dxgi = enable_provider(
                    handle,
                    &DXGI,
                    DXGI_PRESENT_KEYWORD,
                    &[DXGI_PRESENT_START_EVENT],
                    session_guid,
                );
                if dxgi == ERROR_SUCCESS {
                    source = 0;
                } else {
                    let dxgk = enable_provider(
                        handle,
                        &DXGK,
                        DXGK_PRESENT_KEYWORD,
                        &[
                            DXGK_PRESENT_HISTORY_EVENT,
                            DXGK_PRESENT_INFO_EVENT,
                            DXGK_PRESENT_HISTORY_INFO_EVENT,
                        ],
                        session_guid,
                    );
                    if dxgk != ERROR_SUCCESS {
                        stop_session(&name);
                        return Err(format!("The frame trace could not listen for presents (DXGI error {dxgi}, DxgKrnl error {dxgk}, build {build})."));
                    }
                    source = 1;
                }
            }

            let shared = Arc::new(Shared {
                pids: Mutex::new(Vec::new()),
                tracking: AtomicBool::new(false),
                logs: Mutex::new(Vec::new()),
                freq: qpc_frequency(),
                alive: AtomicBool::new(true),
            });
            let for_reader = Arc::clone(&shared);
            let reader_name = name.clone();
            let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
            let reader = std::thread::spawn(move || {
                let mut logfile: EventTraceLogfileW = unsafe { std::mem::zeroed() };
                logfile.logger_name = reader_name.as_ptr().cast_mut();
                logfile.process_trace_mode = PROCESS_TRACE_MODE_REAL_TIME
                    | PROCESS_TRACE_MODE_EVENT_RECORD
                    | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
                logfile.event_record_callback = Some(on_event);
                logfile.context = Arc::as_ptr(&for_reader).cast_mut().cast();
                // SAFETY: the logfile block and the name outlive the call;
                // ProcessTrace blocks here until the session is stopped, and
                // `for_reader` outlives it.
                unsafe {
                    let opened = OpenTraceW(&mut logfile);
                    if opened == INVALID_HANDLE {
                        for_reader.alive.store(false, Ordering::Relaxed);
                        let _ = ready_tx.send(Err("The frame trace could not be opened.".into()));
                        return;
                    }
                    let _ = ready_tx.send(Ok(()));
                    ProcessTrace(&opened, 1, std::ptr::null(), std::ptr::null());
                    CloseTrace(opened);
                    for_reader.alive.store(false, Ordering::Relaxed);
                }
            });
            match ready_rx.recv() {
                Ok(Ok(())) => Ok(Self {
                    shared,
                    session: name,
                    handle,
                    source,
                    last_flush: Mutex::new(Instant::now()),
                    reader: Some(reader),
                }),
                other => {
                    stop_session(&name);
                    let _ = reader.join();
                    Err(match other {
                        Ok(Err(why)) => why,
                        _ => "The frame trace stopped at once.".to_owned(),
                    })
                }
            }
        }

        /// The processes whose presents count (the Roblox player processes).
        pub fn set_pids(&self, pids: &[u32]) {
            if let Ok(mut guard) = self.shared.pids.lock() {
                if guard.as_slice() == pids {
                    return;
                }
                *guard = pids.to_vec();
                self.shared
                    .tracking
                    .store(!pids.is_empty(), Ordering::Relaxed);
                if let Ok(mut logs) = self.shared.logs.lock() {
                    logs.retain(|l| pids.contains(&l.pid));
                }
            }
        }

        /// Discard stored frame times (overlay hidden, game in the menu).
        pub fn clear(&self) {
            self.shared.clear();
        }

        /// True while the trace reader thread is still connected.
        pub fn is_alive(&self) -> bool {
            self.shared.alive.load(Ordering::Relaxed)
        }

        /// Flush the kernel buffers and return the latest frame readings.
        pub fn sample(&self) -> FrameRates {
            // Flush at most every 100 ms: each overlay tick gets fresh events
            // without asking the kernel to drain empty buffers 20 times a second.
            let mut last = match self.last_flush.lock() {
                Ok(g) => g,
                Err(_) => return FrameRates::default(),
            };
            if last.elapsed().as_millis() >= 100 {
                let mut props = Properties::new(&self.session);
                // SAFETY: the session handle belongs to this watch and the
                // property block is sized for the session name.
                unsafe {
                    ControlTraceW(
                        self.handle,
                        std::ptr::null(),
                        props.ptr(),
                        EVENT_TRACE_CONTROL_FLUSH,
                    );
                }
                *last = Instant::now();
            }
            drop(last);

            let now = qpc_now();
            let Ok(logs) = self.shared.logs.lock() else {
                return FrameRates::default();
            };
            // The busiest process is the one with the newest present: helpers
            // and crash handler never present. A process with no frame for
            // three seconds (loading screen, hidden tab) has no reading.
            let Some(best) = logs
                .iter()
                .filter(|l| {
                    l.last_ts > 0 && (now - l.last_ts) as f64 <= QUIET_SECONDS * self.shared.freq
                })
                .max_by_key(|l| (l.last_ts, l.intervals_ms.len()))
            else {
                return FrameRates::default();
            };
            let intervals: Vec<f64> = best.intervals_ms.iter().map(|&ms| ms as f64).collect();
            super::frame_stats(&intervals)
        }

        /// End the trace and wait for its thread.
        pub fn stop(mut self) {
            stop_session(&self.session);
            if let Some(reader) = self.reader.take() {
                let _ = reader.join();
            }
        }
    }

    impl Drop for PresentWatch {
        fn drop(&mut self) {
            // Not stopped by `stop` (an early return or panic): the session
            // must not outlive this process.
            if self.reader.is_some() {
                stop_session(&self.session);
            }
        }
    }

    #[cfg(test)]
    mod session_tests {
        use super::*;

        #[test]
        fn stale_frame_sessions_are_stopped_by_cleanup() {
            let fake = format!(
                "{SESSION_PREFIX}{}-{}",
                u32::MAX,
                SESSIONS.fetch_add(1, Ordering::Relaxed)
            );
            let name = wide(&fake);
            let mut props = Properties::new(&name);
            let mut handle = 0u64;
            // SAFETY: property block and NUL-terminated name are live.
            let started = unsafe { StartTraceW(&mut handle, name.as_ptr(), props.ptr()) };
            if started == ERROR_ACCESS_DENIED {
                // Needs administrator rights; the live-start test covers that
                // case with a readable message.
                return;
            }
            assert_eq!(started, ERROR_SUCCESS, "start fake stale session");
            let _ = cleanup_stale_sessions();
            // Starting the same name again proves the dead owner's session is gone.
            let mut props2 = Properties::new(&name);
            let mut handle2 = 0u64;
            // SAFETY: as above.
            let restarted = unsafe { StartTraceW(&mut handle2, name.as_ptr(), props2.ptr()) };
            if restarted == ERROR_SUCCESS {
                stop_session(&name);
            }
            assert_eq!(
                restarted, ERROR_SUCCESS,
                "stale MidenFrames session was stopped"
            );
        }
    }

    #[cfg(test)]
    mod layout_tests {
        use super::*;
        use std::mem::{offset_of, size_of};

        #[test]
        fn etw_struct_layouts_match_the_windows_headers() {
            // These sizes and offsets are fixed by the Windows ABI (evntrace.h).
            assert_eq!(size_of::<Guid>(), 16);
            assert_eq!(size_of::<EventDescriptor>(), 16);
            assert_eq!(size_of::<EventHeader>(), 80);
            assert_eq!(offset_of!(EventHeader, process_id), 12);
            assert_eq!(offset_of!(EventHeader, event_descriptor), 40);
            assert_eq!(size_of::<EventRecord>(), 112);
            assert_eq!(offset_of!(EventRecord, user_data_length), 86);
            assert_eq!(offset_of!(EventRecord, user_context), 104);
            assert_eq!(size_of::<EventTraceProperties>(), 120);
            assert_eq!(offset_of!(EventTraceProperties, log_file_mode), 64);
            assert_eq!(offset_of!(EventTraceProperties, logger_name_offset), 116);
            assert_eq!(size_of::<EventTrace>(), 88);
            assert_eq!(size_of::<TraceLogfileHeader>(), 280);
            assert_eq!(size_of::<EventTraceLogfileW>(), 448);
            assert_eq!(offset_of!(EventTraceLogfileW, logfile_header), 120);
            assert_eq!(offset_of!(EventTraceLogfileW, event_record_callback), 424);
            assert_eq!(offset_of!(EventTraceLogfileW, context), 440);
            // EnableTraceEx2 parameter blocks (evntrace.h, x64).
            assert_eq!(size_of::<EventFilterDescriptor>(), 16);
            assert_eq!(size_of::<EventFilterEventId>(), 10);
            assert_eq!(offset_of!(EventFilterEventId, events), 4);
            assert_eq!(size_of::<EnableTraceParameters>(), 48);
            assert_eq!(offset_of!(EnableTraceParameters, source_id), 12);
            assert_eq!(offset_of!(EnableTraceParameters, enable_filter_desc), 32);
            assert_eq!(offset_of!(EnableTraceParameters, filter_desc_count), 40);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{frame_stats, FrameRates};

    #[test]
    fn frame_stats_use_frame_intervals_for_fps_and_true_one_percent_low() {
        // 200 frames at a steady 10 ms: 100 fps, 1% low also 100 fps.
        let steady = vec![10.0; 200];
        let s = frame_stats(&steady);
        assert!((s.fps.unwrap() - 100.0).abs() < 0.01, "{s:?}");
        assert!((s.low.unwrap() - 100.0).abs() < 0.01, "{s:?}");
        // Two hitches of 50 ms early in the history drag the 1% low (the two
        // slowest frames) to 20 fps while the last second still reads 100 fps.
        let mut hitches = vec![10.0; 200];
        hitches[10] = 50.0;
        hitches[50] = 50.0;
        let s = frame_stats(&hitches);
        assert!((s.fps.unwrap() - 100.0).abs() < 0.2, "{s:?}");
        assert!((s.low.unwrap() - 20.0).abs() < 0.01, "{s:?}");
        // FPS only uses the last second of frames, not the whole history.
        let mut long = vec![10.0; 600];
        long.push(25.0);
        let s = frame_stats(&long);
        assert!(s.fps.unwrap() > 50.0 && s.fps.unwrap() < 100.0, "{s:?}");
        assert_eq!(frame_stats(&[]), FrameRates::default());
        assert_eq!(frame_stats(&[0.0, -1.0, f64::NAN]), FrameRates::default());
    }

    #[cfg(windows)]
    #[test]
    fn the_trace_starts_and_stops_or_says_what_it_needs() {
        let started = super::PresentWatch::start();
        match started {
            Ok(watch) => {
                watch.set_pids(&[std::process::id()]);
                std::thread::sleep(std::time::Duration::from_millis(250));
                let _ = watch.sample();
                watch.stop();
                // The same name pattern again: a second start works because the first ended.
                super::PresentWatch::start().expect("a second trace").stop();
                // DxgKrnl-first fallback also starts and stops cleanly.
                super::PresentWatch::start_fallback()
                    .expect("fallback trace")
                    .stop();
            }
            Err(why) => assert!(why.contains("administrator"), "{why}"),
        }
    }

    #[test]
    fn frame_session_names_map_to_their_owner_pid() {
        #[cfg(windows)]
        {
            assert_eq!(
                super::imp::session_owner_pid("MidenFrames-4242-7"),
                Some(4242)
            );
            assert_eq!(super::imp::session_owner_pid("MidenFrames-abc-7"), None);
            assert_eq!(super::imp::session_owner_pid("Other-4242-7"), None);
        }
    }
}
