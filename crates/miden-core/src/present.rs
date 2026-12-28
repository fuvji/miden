//! Frame rate measured from outside: ETW present events.
//!
//! On Windows 11 the `Microsoft-Windows-DxgKrnl` provider writes
//! `PresentHistoryDetailed_Start` (event 215) once for each present an
//! application hands to Windows (blit and flip model alike), and on some
//! builds `Present_Info` (event 184). Windows 10 writes the `Microsoft-Windows-DXGI`
//! `Present_Stop` / `Present_Start` events instead (events 43 and 42); the
//! kernel's `Flip_Start` path is covered by the DxgKrnl events as well. Miden
//! enables only the present ids with a kernel-side filter, records the event
//! timestamp of every present of the Roblox player, and keeps every process
//! and event kind separate. Nothing is injected and nothing is hooked.
//!
//! ETW buffers are flushed every 100 ms and the frame times come from the
//! kernel's performance counter, so a batched trace can never turn into a
//! burst of frames or a blank reading. A real-time trace needs administrator
//! rights (Miden.exe requires them), so the frame rate works wherever the
//! overlay is allowed to show.

/// Live frame readings from the present trace.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameRates {
    /// Frames per second over the last second.
    pub fps: Option<f64>,
    /// True 1% low: frames per second from the slowest 1% frame times.
    pub low: Option<f64>,
}

/// Frames per second from `frames` presents over `seconds`. `None` when no
/// frame arrived (loading screen, minimized window): that is no reading, not 0.
pub fn fps_over(frames: u64, seconds: f64) -> Option<f64> {
    (frames > 0 && seconds > 0.0).then_some(frames as f64 / seconds)
}

/// The 1% low from per-sample frame rates: the average of the slowest 1% of
/// the samples (at least one). `None` when there are no samples.
pub fn one_percent_low(samples: &[f64]) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted: Vec<f64> = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let count = (sorted.len() / 100).max(1);
    let slow: f64 = sorted[..count].iter().sum();
    Some(slow / count as f64)
}

/// Frame rate and 1% low from per-frame intervals in milliseconds (oldest
/// first, newest last).
///
/// * FPS is measured over the last second of frames: every frame interval
///   counts once, so a batched ETW flush changes nothing.
/// * 1% low is the average of the slowest 1% of the stored intervals (at
///   least the single slowest frame), converted back to frames per second.
pub fn frame_stats(intervals_ms: &[f64]) -> FrameRates {
    let valid: Vec<f64> = intervals_ms.iter().copied().filter(|ms| ms.is_finite() && *ms > 0.0).collect();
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

    let window = if valid.len() > 2400 { &valid[valid.len() - 2400..] } else { &valid[..] };
    let mut sorted = window.to_vec();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let slow_count = (sorted.len() / 100).max(1);
    let slow_avg = sorted[..slow_count].iter().sum::<f64>() / slow_count as f64;
    let low = (slow_avg > 0.0).then_some(1000.0 / slow_avg);
    FrameRates { fps, low }
}

#[cfg(windows)]
pub use imp::PresentWatch;

/// Other systems have no DXGI present events: the watch never starts there.
#[cfg(not(windows))]
pub struct PresentWatch;

#[cfg(not(windows))]
impl PresentWatch {
    pub fn start() -> Result<Self, String> {
        Err("Frame rate is read on Windows only.".to_owned())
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
    const ERROR_ALREADY_EXISTS: u32 = 183;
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
    /// Flush every 50 ms at most; `sample` also calls ControlTrace(FLUSH) so
    /// events arrive every tick instead of in one-second batches.
    const FLUSH_MS: u32 = 50;
    /// `EVENT_FILTER_TYPE_EVENT_ID` (evntrace.h).
    const EVENT_FILTER_TYPE_EVENT_ID: u32 = 0x8000_0200;
    /// DxgKrnl (Windows 11) and DXGI (Windows 10) providers and events.
    const DXGK: Guid = Guid { data1: 0x802E_C45A, data2: 0x1E99, data3: 0x4B83, data4: [0x99, 0x20, 0x87, 0xC9, 0x82, 0x77, 0xBA, 0x9D] };
    const DXGI: Guid = Guid { data1: 0xCA11_C036, data2: 0x0102, data3: 0x4A2D, data4: [0xA6, 0xAD, 0xF0, 0x3C, 0xFE, 0xD5, 0xD3, 0xC9] };
    /// DxgKrnl `Present_Info`: one per kernel present on some Windows builds.
    const DXGK_PRESENT_INFO_EVENT: u16 = 184;
    /// DxgKrnl `PresentHistoryDetailed_Start`: one per application present
    /// (blit and flip model alike) on Windows 11. On the Windows 11 22H2
    /// build `Present_Info` is not written for redirected presents, so this
    /// event carries the frame rate there.
    const DXGK_PRESENT_HISTORY_EVENT: u16 = 215;
    /// DxgKrnl `Present` keyword (0x0800_0000): only kernel present events,
    /// none of the high-volume GPU work events.
    const DXGK_PRESENT_KEYWORD: u64 = 0x0800_0000;
    /// DXGI `Present_Stop` / `Present_Start` (Windows 10 present path).
    const DXGI_PRESENT_STOP_EVENT: u16 = 43;
    const DXGI_PRESENT_START_EVENT: u16 = 42;
    /// DXGI `Analytic | Events` keywords.
    const DXGI_PRESENT_KEYWORD: u64 = 0x8000_0000_0000_0002;
    /// Keep about 40 seconds of frame intervals at 60 fps for the 1% low.
    const MAX_INTERVALS: usize = 2400;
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
        events: [u16; 2],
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
        fn StartTraceW(trace: *mut u64, name: *const u16, properties: *mut EventTraceProperties) -> u32;
        fn ControlTraceW(trace: u64, name: *const u16, properties: *mut EventTraceProperties, control: u32) -> u32;
        fn EnableTraceEx2(trace: u64, provider: *const Guid, control: u32, level: u8, match_any: u64, match_all: u64, timeout: u32, params: *const c_void) -> u32;
        fn OpenTraceW(logfile: *mut EventTraceLogfileW) -> u64;
        fn ProcessTrace(handles: *const u64, count: u32, start: *const c_void, end: *const c_void) -> u32;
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
            if freq > 0 { freq as f64 } else { 10_000_000.0 }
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
        /// Which present event this log counts: 0 = PresentHistoryDetailed,
        /// 1 = Present_Info, 2 = DXGI Present_Stop, 3 = DXGI Present_Start.
        kind: u8,
        last_ts: i64,
        intervals_ms: VecDeque<f32>,
    }

    struct Shared {
        /// Processes whose presents count: every Roblox player process.
        pids: Mutex<Vec<u32>>,
        logs: Mutex<Vec<PidLog>>,
        freq: f64,
        /// False once the trace reader returned (session stopped or refused).
        alive: AtomicBool,
    }

    impl Shared {
        /// Record one present of `pid` at kernel timestamp `ts` (QPC ticks).
        fn count(&self, pid: u32, kind: u8, ts: i64) {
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
                    logs.push(PidLog { pid, kind, last_ts: 0, intervals_ms: VecDeque::with_capacity(256) });
                    logs.len() - 1
                }
            };
            let log = &mut logs[idx];
            if log.last_ts != 0 && ts > log.last_ts {
                let ms = (ts - log.last_ts) as f64 * 1000.0 / self.freq;
                // Ignore gaps over 5 s (loading screen, tab hidden, sleep) so
                // they never poison FPS or the 1% low.
                if ms >= 0.05 && ms <= 5000.0 {
                    if log.intervals_ms.len() >= MAX_INTERVALS {
                        log.intervals_ms.pop_front();
                    }
                    log.intervals_ms.push_back(ms as f32);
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
                (*props).log_file_mode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_USE_MS_FLUSH_TIMER;
                (*props).flush_timer = FLUSH_MS;
                // Small buffers keep the trace light: explicit flushes deliver
                // each batch, so the trace never needs a megabyte of buffers.
                (*props).buffer_size = 8;
                (*props).minimum_buffers = 8;
                (*props).maximum_buffers = 32;
                (*props).anonymous = 0;
                (*props).logger_name_offset = head as u32;
                std::ptr::copy_nonoverlapping(name.as_ptr(), (buffer.as_mut_ptr() as *mut u8).add(head) as *mut u16, name.len());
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
        // DxgKrnl events (both Windows 11 events and the Windows 10 fallback).
        let dxgk_kind = if header.provider_id == DXGK {
            if d.id == DXGK_PRESENT_HISTORY_EVENT && d.task == 126 && d.opcode == 1 {
                Some(0)
            } else if d.id == DXGK_PRESENT_INFO_EVENT && d.task == 107 && d.opcode == 0 {
                Some(1)
            } else {
                None
            }
        } else if header.provider_id == DXGI {
            if d.id == DXGI_PRESENT_STOP_EVENT && d.task == 2 && d.opcode == 2 {
                Some(2)
            } else if d.id == DXGI_PRESENT_START_EVENT && d.task == 2 && d.opcode == 1 {
                Some(3)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(kind) = dxgk_kind {
            shared.count(header.process_id, kind, header.time_stamp);
        }
    }

    /// Enable one provider for the wanted present event ids. The kernel-side
    /// event-id filter keeps the trace to those ids only; if Windows refuses
    /// the filter, the keyword match still keeps the volume low and the
    /// callback ignores every other event id.
    fn enable_provider(handle: u64, provider: &Guid, keyword: u64, ids: [u16; 2], session_guid: Guid) -> u32 {
        let mut filter = EventFilterEventId { filter_in: 1, reserved: 0, count: 2, events: ids };
        let mut desc = EventFilterDescriptor {
            ptr: &mut filter as *mut _ as u64,
            size: (4 + 2 * ids.len()) as u32,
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
        let code = unsafe { EnableTraceEx2(handle, provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_INFORMATION, keyword, 0, 0, &params as *const _ as *const c_void) };
        if code == ERROR_SUCCESS {
            return 0;
        }
        unsafe { EnableTraceEx2(handle, provider, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_INFORMATION, keyword, 0, 0, std::ptr::null()) }
    }

    /// A running trace of the present events.
    pub struct PresentWatch {
        shared: Arc<Shared>,
        session: Vec<u16>,
        handle: u64,
        last_flush: Mutex<Instant>,
        reader: Option<std::thread::JoinHandle<()>>,
    }

    impl PresentWatch {
        /// Start listening. Fails with a readable reason when Windows refuses
        /// the trace or the provider.
        pub fn start() -> Result<Self, String> {
            let name = wide(&format!("MidenFrames-{}-{}", std::process::id(), SESSIONS.fetch_add(1, Ordering::Relaxed)));
            let session_guid = new_guid();
            let mut props_for_start = Properties::new(&name);
            // A real session GUID is needed by the event-id filter (SourceId).
            // SAFETY: the property block is live and aligned.
            unsafe {
                (*props_for_start.ptr()).wnode.guid = session_guid;
            }
            let mut handle = 0u64;
            // SAFETY: the name is NUL-terminated and the block is sized for it.
            let mut started = unsafe { StartTraceW(&mut handle, name.as_ptr(), props_for_start.ptr()) };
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
                return Err(format!("The frame trace could not start (error {started})."));
            }

            let build = windows_build();
            let win11 = build >= 22000;
            let mut enabled = enable_provider(
                handle,
                &DXGK,
                DXGK_PRESENT_KEYWORD,
                [DXGK_PRESENT_HISTORY_EVENT, DXGK_PRESENT_INFO_EVENT],
                session_guid,
            );
            if !win11 {
                // Windows 10 writes the DXGI present events instead; accept
                // both DXGI and DxgKrnl presents without counting one twice
                // (each event kind keeps its own frame log).
                let dxgi_code = enable_provider(handle, &DXGI, DXGI_PRESENT_KEYWORD, [DXGI_PRESENT_STOP_EVENT, DXGI_PRESENT_START_EVENT], session_guid);
                if enabled != ERROR_SUCCESS && dxgi_code == ERROR_SUCCESS {
                    enabled = 0;
                }
            }
            if enabled != ERROR_SUCCESS {
                stop_session(&name);
                return Err(format!("The frame trace could not listen for presents (error {enabled}, build {build})."));
            }

            let shared = Arc::new(Shared {
                pids: Mutex::new(Vec::new()),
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
                logfile.process_trace_mode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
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
                Ok(Ok(())) => Ok(Self { shared, session: name, handle, last_flush: Mutex::new(Instant::now()), reader: Some(reader) }),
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
                    ControlTraceW(self.handle, std::ptr::null(), props.ptr(), EVENT_TRACE_CONTROL_FLUSH);
                }
                *last = Instant::now();
            }
            drop(last);

            let now = qpc_now();
            let freq = self.shared.freq;
            let Ok(logs) = self.shared.logs.lock() else { return FrameRates::default() };
            // The busiest process is the one with the newest present: helpers
            // and crash handler never present. A process with no frame for
            // three seconds (loading screen, hidden tab) has no reading.
            let Some(best) = logs
                .iter()
                .filter(|l| l.last_ts > 0 && (now - l.last_ts) as f64 <= 3.0 * freq)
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
            assert_eq!(size_of::<EventFilterEventId>(), 8);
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
    use super::{fps_over, frame_stats, one_percent_low, FrameRates};

    #[test]
    fn frames_in_a_second_are_the_frame_rate_and_none_is_no_reading() {
        assert_eq!(fps_over(60, 1.0), Some(60.0));
        assert_eq!(fps_over(90, 1.5), Some(60.0));
        assert_eq!(fps_over(0, 1.0), None);
        assert_eq!(fps_over(10, 0.0), None);
    }

    #[test]
    fn one_percent_low_is_the_slowest_slice() {
        assert_eq!(one_percent_low(&[]), None);
        assert_eq!(one_percent_low(&[120.0]), Some(120.0));
        let samples: Vec<f64> = (1..=200).map(|n| n as f64).collect();
        // Slowest 1% of 200 samples = the two lowest (1 and 2).
        assert_eq!(one_percent_low(&samples), Some(1.5));
    }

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
            }
            Err(why) => assert!(why.contains("administrator"), "{why}"),
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore]
    fn probe_live_presents() {
        let pids: Vec<u32> = std::env::var("PROBE_PIDS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        eprintln!("build={} pids={:?}", super::imp::windows_build(), pids);
        let watch = super::PresentWatch::start().expect("start");
        watch.set_pids(&pids);
        for i in 0..8 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let rates = watch.sample();
            println!("tick {i}: fps={:?} low={:?} alive={}", rates.fps, rates.low, watch.is_alive());
        }
        watch.stop();
    }
}
